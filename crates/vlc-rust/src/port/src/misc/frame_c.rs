//! Pure-Rust port of `videolan/vlc` `src/misc/frame.c` (frames management functions).
//!
//! Upstream source: `src/misc/frame.c` (and frame/ancillary definitions from
//! `include/vlc_frame.h` / `include/vlc_ancillary.h`).
//!
//! Original C copyright:
//! - Copyright (C) 2003-2004 VLC authors and VideoLAN
//! - Copyright (C) 2007-2009 Rémi Denis-Courmont
//! - Authors: Laurent Aimar <fenrir@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream `videolan/vlc`
//! provenance.

use std::any::Any;
use std::fs::File;
use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Arc;

use crate::prelude::*;

/// Initial memory alignment of data frame (`VLC_FRAME_ALIGN`).
///
/// Must be a power of two and at least 32 bytes for SIMD/AVX compatibility.
pub const VLC_FRAME_ALIGN: usize = 32;

/// Initial reserved header and footer size (`VLC_FRAME_PADDING`).
///
/// Avoids small reallocations when prepending headers or appending trailers.
pub const VLC_FRAME_PADDING: usize = 32;

/// Exclusive upper bound on `vlc_frame_alloc` byte size (`size >> 28 != 0`).
pub const VLC_FRAME_MAX_ALLOC_SIZE: usize = 1 << 28;

const _: () = assert!(VLC_FRAME_ALIGN.is_power_of_two());
const _: () = assert!((VLC_FRAME_PADDING % VLC_FRAME_ALIGN) == 0);

/// The content doesn't follow the last frame; some frames in between may have been lost.
pub const VLC_FRAME_FLAG_DISCONTINUITY: u32 = 0x0001;
/// Intra frame.
pub const VLC_FRAME_FLAG_TYPE_I: u32 = 0x0002;
/// Inter frame with backward reference only.
pub const VLC_FRAME_FLAG_TYPE_P: u32 = 0x0004;
/// Inter frame with backward and forward reference.
pub const VLC_FRAME_FLAG_TYPE_B: u32 = 0x0008;
/// Inter frame when the exact type is unknown.
pub const VLC_FRAME_FLAG_TYPE_PB: u32 = 0x0010;
/// Header frame.
pub const VLC_FRAME_FLAG_HEADER: u32 = 0x0020;
/// Last part of a sequence.
pub const VLC_FRAME_FLAG_END_OF_SEQUENCE: u32 = 0x0040;
/// Scrambled frame.
pub const VLC_FRAME_FLAG_SCRAMBLED: u32 = 0x0100;
/// Frame must be decoded but not displayed.
pub const VLC_FRAME_FLAG_PREROLL: u32 = 0x0200;
/// Corrupted frame and/or data loss.
pub const VLC_FRAME_FLAG_CORRUPTED: u32 = 0x0400;
/// Last frame of its access unit.
pub const VLC_FRAME_FLAG_AU_END: u32 = 0x0800;
/// Interlaced picture with top field stored first.
pub const VLC_FRAME_FLAG_TOP_FIELD_FIRST: u32 = 0x1000;
/// Interlaced picture with bottom field stored first.
pub const VLC_FRAME_FLAG_BOTTOM_FIELD_FIRST: u32 = 0x2000;
/// Single field from an interlaced picture.
pub const VLC_FRAME_FLAG_SINGLE_FIELD: u32 = 0x4000;

/// Mask of all interlaced picture flags.
pub const VLC_FRAME_FLAG_INTERLACED_MASK: u32 =
    VLC_FRAME_FLAG_TOP_FIELD_FIRST | VLC_FRAME_FLAG_BOTTOM_FIELD_FIRST | VLC_FRAME_FLAG_SINGLE_FIELD;

/// Mask of all frame coding type flags.
pub const VLC_FRAME_FLAG_TYPE_MASK: u32 =
    VLC_FRAME_FLAG_TYPE_I | VLC_FRAME_FLAG_TYPE_P | VLC_FRAME_FLAG_TYPE_B | VLC_FRAME_FLAG_TYPE_PB;

/// Input core private flags mask and bit shift.
pub const VLC_FRAME_FLAG_CORE_PRIVATE_MASK: u32 = 0x00ff_0000;
pub const VLC_FRAME_FLAG_CORE_PRIVATE_SHIFT: u32 = 16;

/// Module private flags mask and bit shift.
pub const VLC_FRAME_FLAG_PRIVATE_MASK: u32 = 0xff00_0000;
pub const VLC_FRAME_FLAG_PRIVATE_SHIFT: u32 = 24;

/// Unique identifier for a frame ancillary (`vlc_ancillary_id`).
pub type VlcAncillaryId = VlcFourcc;

/// Constructs a `VlcAncillaryId` from four ASCII bytes (`VLC_ANCILLARY_ID`).
pub const fn vlc_ancillary_id(a: u8, b: u8, c: u8, d: u8) -> VlcAncillaryId {
    VlcFourcc::from_bytes([a, b, c, d])
}

/// Refcounted opaque ancillary attachment (`struct vlc_ancillary`).
#[derive(Clone, Debug)]
pub struct VlcAncillary {
    id: VlcAncillaryId,
    data: Arc<dyn Any + Send + Sync>,
}

impl VlcAncillary {
    /// Creates a refcounted ancillary holding `value` under `id`.
    pub fn new<T: Any + Send + Sync>(id: VlcAncillaryId, value: T) -> Self {
        Self {
            id,
            data: Arc::new(value),
        }
    }

    /// Returns the ancillary identifier.
    pub const fn id(&self) -> VlcAncillaryId {
        self.id
    }

    /// Downcasts the ancillary payload to `T` (`vlc_ancillary_GetData`).
    pub fn data<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.data.downcast_ref::<T>()
    }

    /// Returns the underlying type-erased payload reference.
    pub fn as_any(&self) -> &(dyn Any + Send + Sync) {
        self.data.as_ref()
    }
}

/// Vector of ancillary items attached to a frame (`vlc_ancillary_array`).
#[derive(Clone, Debug, Default)]
pub struct VlcAncillaryArray {
    items: Vec<VlcAncillary>,
}

impl VlcAncillaryArray {
    /// Initializes an empty ancillary array (`vlc_ancillary_array_Init`).
    pub const fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Clears all ancillaries, dropping references (`vlc_ancillary_array_Clear`).
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Inserts or replaces an ancillary with the same ID (`vlc_ancillary_array_Insert`).
    pub fn insert(&mut self, ancillary: VlcAncillary) {
        if let Some(existing) = self.items.iter_mut().find(|item| item.id == ancillary.id) {
            *existing = ancillary;
        } else {
            self.items.push(ancillary);
        }
    }

    /// Looks up an ancillary by ID (`vlc_ancillary_array_Get`).
    pub fn get(&self, id: VlcAncillaryId) -> Option<&VlcAncillary> {
        self.items.iter().find(|item| item.id == id)
    }

    /// Merges all ancillaries from `src` into `self` (`vlc_ancillary_array_Merge`).
    pub fn merge(&mut self, src: &Self) {
        for item in &src.items {
            self.insert(item.clone());
        }
    }

    /// Merges all ancillaries from `src` into `self` and clears `src`.
    pub fn merge_and_clear(&mut self, src: &mut Self) {
        for item in src.items.drain(..) {
            self.insert(item);
        }
    }

    /// Returns the number of attached ancillaries.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` if no ancillaries are attached.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Callback table for releasing custom-backed frames (`struct vlc_frame_callbacks`).
#[derive(Copy, Clone, Debug)]
pub struct VlcFrameCallbacks {
    pub free: fn(&mut VlcFrameData),
}

/// Safe pure-Rust representation of VLC's `vlc_frame_t`.
///
/// Maintains a backing allocation (`p_start`..`p_start + i_size`) and an active
/// payload window (`p_buffer`..`p_buffer + i_buffer`) defined by `payload_offset`
/// and `payload_len`, plus optional chaining (`next`) and ancillary metadata.
#[derive(Debug)]
pub struct VlcFrameData {
    /// Next frame in a chain (`p_next`).
    pub next: Option<Box<VlcFrameData>>,
    backing: Vec<u8>,
    payload_offset: usize,
    payload_len: usize,
    /// Frame bitmask flags (`i_flags`).
    pub flags: u32,
    /// Number of audio samples (`i_nb_samples`).
    pub nb_samples: u32,
    /// Presentation timestamp (`i_pts`).
    pub pts: VlcTick,
    /// Decoding timestamp (`i_dts`).
    pub dts: VlcTick,
    /// Duration of the frame (`i_length`).
    pub length: VlcTick,
    /// Attached ancillaries (`ancillaries`).
    pub ancillaries: VlcAncillaryArray,
    /// Optional custom release callbacks (`cbs`).
    pub cbs: Option<VlcFrameCallbacks>,
    released: bool,
}

/// Alias matching upstream C type name `vlc_frame_t`.
pub type VlcFrameT = VlcFrameData;

impl VlcFrameData {
    /// Returns an immutable slice of the active payload (`p_buffer[..i_buffer]`).
    pub fn payload(&self) -> &[u8] {
        &self.backing[self.payload_offset..self.payload_offset + self.payload_len]
    }

    /// Returns a mutable slice of the active payload (`p_buffer[..i_buffer]`).
    pub fn payload_mut(&mut self) -> &mut [u8] {
        let start = self.payload_offset;
        let end = start + self.payload_len;
        &mut self.backing[start..end]
    }

    /// Returns the active payload byte length (`i_buffer`).
    pub const fn len(&self) -> usize {
        self.payload_len
    }

    /// Returns `true` if the active payload length is zero.
    pub const fn is_empty(&self) -> bool {
        self.payload_len == 0
    }

    /// Returns the total backing buffer byte size (`i_size`).
    pub fn capacity(&self) -> usize {
        self.backing.len()
    }

    /// Returns the reserved headroom before the payload (`p_buffer - p_start`).
    pub const fn headroom(&self) -> usize {
        self.payload_offset
    }

    /// Returns the trailing spare bytes after the payload.
    pub fn tailroom(&self) -> usize {
        self.backing.len() - (self.payload_offset + self.payload_len)
    }

    /// Returns the byte offset of the payload within the backing buffer.
    pub const fn payload_offset(&self) -> usize {
        self.payload_offset
    }

    /// Skips `count` leading bytes of payload in place (equivalent to advancing `p_buffer`).
    pub fn skip_leading(&mut self, count: usize) -> VlcResult<()> {
        if count > self.payload_len {
            return Err(VlcError::InvalidArg(
                "cannot skip more bytes than payload length".into(),
            ));
        }
        self.payload_offset += count;
        self.payload_len -= count;
        Ok(())
    }

    /// Shrinks the active payload length to `new_len` in place.
    pub fn trim(&mut self, new_len: usize) -> VlcResult<()> {
        if new_len > self.payload_len {
            return Err(VlcError::InvalidArg(
                "cannot trim payload to a larger length".into(),
            ));
        }
        self.payload_len = new_len;
        Ok(())
    }

    /// Attaches an ancillary item to this frame (`vlc_frame_AttachAncillary`).
    pub fn attach_ancillary(&mut self, ancillary: VlcAncillary) {
        self.ancillaries.insert(ancillary);
    }

    /// Retrieves an attached ancillary item by ID (`vlc_frame_GetAncillary`).
    pub fn ancillary(&self, id: VlcAncillaryId) -> Option<&VlcAncillary> {
        self.ancillaries.get(id)
    }

    /// Copies metadata properties and merges ancillaries from `src` (`vlc_frame_CopyProperties`).
    pub fn copy_properties_from(&mut self, src: &Self) {
        vlc_frame_copy_properties(self, src);
    }

    /// Duplicates this frame (`vlc_frame_Duplicate`).
    pub fn duplicate(&self) -> VlcResult<Self> {
        vlc_frame_duplicate(self)
    }

    /// Converts this frame into `crate::prelude::VlcFrame`, cloning its payload bytes.
    pub fn to_prelude_frame(&self) -> VlcFrame {
        VlcFrame {
            data: self.payload().to_vec(),
            pts: self.pts,
            dts: self.dts,
            length: self.length,
            flags: self.flags,
            nb_samples: self.nb_samples,
        }
    }

    /// Creates a `VlcFrameData` from a `crate::prelude::VlcFrame`.
    pub fn from_prelude_frame(frame: VlcFrame) -> Self {
        let mut out = vlc_frame_heap_alloc(frame.data);
        out.pts = frame.pts;
        out.dts = frame.dts;
        out.length = frame.length;
        out.flags = frame.flags;
        out.nb_samples = frame.nb_samples;
        out
    }
}

impl From<VlcFrame> for VlcFrameData {
    fn from(frame: VlcFrame) -> Self {
        Self::from_prelude_frame(frame)
    }
}

impl From<VlcFrameData> for VlcFrame {
    fn from(frame: VlcFrameData) -> Self {
        frame.to_prelude_frame()
    }
}

impl Drop for VlcFrameData {
    fn drop(&mut self) {
        if !self.released {
            self.released = true;
            self.ancillaries.clear();
            if let Some(cbs) = self.cbs {
                (cbs.free)(self);
            }
        }
    }
}

/// Validates internal invariants across a frame chain (`vlc_frame_Check`).
pub fn vlc_frame_check(frame: &VlcFrameData) {
    let mut cur = Some(frame);
    while let Some(node) = cur {
        let total = node.backing.len();
        assert!(node.payload_offset <= total);
        assert!(
            node.payload_offset
                .checked_add(node.payload_len)
                .is_some_and(|end| end <= total)
        );
        cur = node.next.as_deref();
    }
}

/// Copies properties and merges ancillaries from `src` into `dst` (`vlc_frame_CopyProperties`).
pub fn vlc_frame_copy_properties(dst: &mut VlcFrameData, src: &VlcFrameData) {
    dst.ancillaries.merge(&src.ancillaries);
    dst.flags = src.flags;
    dst.nb_samples = src.nb_samples;
    dst.dts = src.dts;
    dst.pts = src.pts;
    dst.length = src.length;
}

/// Initializes an existing frame structure with a buffer and callbacks (`vlc_frame_Init`).
pub fn vlc_frame_init(
    frame: &mut VlcFrameData,
    cbs: Option<VlcFrameCallbacks>,
    buf: Vec<u8>,
) {
    let size = buf.len();
    frame.next = None;
    frame.backing = buf;
    frame.payload_offset = 0;
    frame.payload_len = size;
    frame.flags = 0;
    frame.nb_samples = 0;
    frame.pts = VLC_TICK_INVALID;
    frame.dts = VLC_TICK_INVALID;
    frame.length = 0;
    frame.ancillaries.clear();
    frame.cbs = cbs;
    frame.released = false;
}

/// Creates a custom frame wrapping `buf` with `cbs` (`vlc_frame_New`).
pub fn vlc_frame_new(cbs: Option<VlcFrameCallbacks>, buf: Vec<u8>) -> VlcFrameData {
    let size = buf.len();
    VlcFrameData {
        next: None,
        backing: buf,
        payload_offset: 0,
        payload_len: size,
        flags: 0,
        nb_samples: 0,
        pts: VLC_TICK_INVALID,
        dts: VLC_TICK_INVALID,
        length: 0,
        ancillaries: VlcAncillaryArray::new(),
        cbs,
        released: false,
    }
}

fn vlc_frame_heap_release(frame: &mut VlcFrameData) {
    frame.backing = Vec::new();
    frame.payload_offset = 0;
    frame.payload_len = 0;
}

static VLC_FRAME_HEAP_CBS: VlcFrameCallbacks = VlcFrameCallbacks {
    free: vlc_frame_heap_release,
};

/// Wraps a heap `Vec<u8>` allocation in a frame (`vlc_frame_heap_Alloc`).
pub fn vlc_frame_heap_alloc(buf: Vec<u8>) -> VlcFrameData {
    vlc_frame_new(Some(VLC_FRAME_HEAP_CBS), buf)
}

/// Allocates a new frame with `size` payload bytes, 32-byte alignment, and
/// `VLC_FRAME_PADDING` header/footer reserve (`vlc_frame_Alloc`).
///
/// Returns `Err(VlcError::NoMem)` if `size >= VLC_FRAME_MAX_ALLOC_SIZE` (`size >> 28 != 0`)
/// or capacity arithmetic overflows.
pub fn vlc_frame_alloc(size: usize) -> VlcResult<VlcFrameData> {
    if (size >> 28) != 0 {
        return Err(VlcError::NoMem);
    }

    // 2 * VLC_FRAME_PADDING: pre + post padding, plus VLC_FRAME_ALIGN for manual alignment.
    let capacity = (2 * VLC_FRAME_PADDING)
        .checked_add(size)
        .and_then(|c| c.checked_add(VLC_FRAME_ALIGN))
        .ok_or(VlcError::NoMem)?;

    let buf = vec![0u8; capacity];
    let base_addr = buf.as_ptr() as usize;
    let align_offset = (VLC_FRAME_ALIGN - (base_addr % VLC_FRAME_ALIGN)) % VLC_FRAME_ALIGN;
    let payload_offset = align_offset + VLC_FRAME_PADDING;

    let mut frame = vlc_frame_heap_alloc(buf);
    frame.payload_offset = payload_offset;
    frame.payload_len = size;
    Ok(frame)
}

/// Releases a single frame (`vlc_frame_Release`).
///
/// If the frame has a `next` chain, only the head frame is released (matching upstream).
pub fn vlc_frame_release(mut frame: VlcFrameData) {
    #[cfg(debug_assertions)]
    {
        frame.next = None;
        vlc_frame_check(&frame);
    }
    frame.next = None;
    if !frame.released {
        frame.released = true;
        frame.ancillaries.clear();
        if let Some(cbs) = frame.cbs {
            (cbs.free)(&mut frame);
        }
    }
}

fn realloc_dup(
    mut frame: VlcFrameData,
    prebody: usize,
    requested: usize,
) -> Result<VlcFrameData, (VlcError, VlcFrameData)> {
    let mut rea = match vlc_frame_alloc(requested) {
        Ok(f) => f,
        Err(err) => return Err((err, frame)),
    };

    if frame.payload_len > 0 {
        let src = &frame.backing[frame.payload_offset..frame.payload_offset + frame.payload_len];
        let dst_start = rea.payload_offset + prebody;
        let dst_end = dst_start + frame.payload_len;
        rea.backing[dst_start..dst_end].copy_from_slice(src);
    }

    rea.next = frame.next.take();
    vlc_frame_copy_properties(&mut rea, &frame);
    vlc_frame_release(frame);
    Ok(rea)
}

/// Attempts to resize/shift a frame (`vlc_frame_TryRealloc`).
///
/// On error, returns `Err((err, frame))` without releasing the original `frame`.
pub fn vlc_frame_try_realloc(
    mut frame: VlcFrameData,
    mut prebody: isize,
    mut body: usize,
) -> Result<VlcFrameData, (VlcError, VlcFrameData)> {
    vlc_frame_check(&frame);

    // Corner case: empty frame requested.
    if prebody <= 0 && body <= prebody.unsigned_abs() {
        prebody = 0;
        body = 0;
    }

    // First, shrink payload.
    // Pull payload start when prebody < 0.
    if prebody < 0 {
        let skip = prebody.unsigned_abs();
        if frame.payload_len >= skip {
            frame.payload_offset += skip;
            frame.payload_len -= skip;
        } else {
            // Discard current payload entirely.
            frame.payload_len = 0;
        }
        body -= skip;
        prebody = 0;
    }

    // Trim payload end.
    if frame.payload_len > body {
        frame.payload_len = body;
    }

    let pre = prebody as usize;
    let requested = match pre.checked_add(body) {
        Some(r) => r,
        None => return Err((VlcError::NoMem, frame)),
    };

    if frame.payload_len == 0 {
        // Corner case: nothing to preserve.
        if requested <= frame.backing.len() {
            // Enough room: recycle buffer centered.
            let extra = frame.backing.len() - requested;
            frame.payload_offset = extra / 2;
            frame.payload_len = requested;
            return Ok(frame);
        }
        // Not enough room: allocate a new buffer.
        return realloc_dup(frame, pre, requested);
    }

    // Second, reallocate the buffer if we lack headroom or tailroom.
    let tail_avail = frame.backing.len() - frame.payload_offset;
    if frame.payload_offset < pre || tail_avail < body {
        return realloc_dup(frame, pre, requested);
    }

    // Third, expand payload in place.
    if pre > 0 {
        frame.payload_offset -= pre;
    }

    frame.payload_len = requested;
    Ok(frame)
}

/// Resizes/shifts a frame (`vlc_frame_Realloc`), releasing `frame` on failure.
pub fn vlc_frame_realloc(
    frame: VlcFrameData,
    prebody: isize,
    body: usize,
) -> VlcResult<VlcFrameData> {
    match vlc_frame_try_realloc(frame, prebody, body) {
        Ok(reallocated) => Ok(reallocated),
        Err((err, old_frame)) => {
            vlc_frame_release(old_frame);
            Err(err)
        }
    }
}

/// Safe counterpart to `vlc_frame_mmap_Alloc`.
///
/// Raw OS `mmap` pointers are unsupported in safe pure Rust (`Err(VlcError::Unsupported)`).
pub fn vlc_frame_mmap_alloc(_len_hint: usize) -> VlcResult<VlcFrameData> {
    Err(VlcError::Unsupported(
        "raw mmap frame wrapping is unsupported in safe pure Rust".into(),
    ))
}

/// Safe counterpart to `vlc_frame_shm_Alloc`.
///
/// Raw SysV shared-memory pointers are unsupported in safe pure Rust (`Err(VlcError::Unsupported)`).
pub fn vlc_frame_shm_alloc(_len_hint: usize) -> VlcResult<VlcFrameData> {
    Err(VlcError::Unsupported(
        "raw SysV shm frame wrapping is unsupported in safe pure Rust".into(),
    ))
}

/// Loads an open regular file handle into a newly allocated frame (`vlc_frame_File`).
///
/// Reads from offset 0 while preserving and restoring the file cursor position
/// (matching upstream Windows/POSIX `vlc_frame_File` semantics).
pub fn vlc_frame_file(file: &mut File, _write: bool) -> VlcResult<VlcFrameData> {
    let meta = file
        .metadata()
        .map_err(|e| VlcError::Io(format!("fstat/metadata failed: {e}")))?;

    if meta.is_dir() {
        return Err(VlcError::Io("cannot load directory into frame (EISDIR)".into()));
    }
    if !meta.is_file() {
        return Err(VlcError::Io(
            "cannot load non-regular file into frame (ESPIPE)".into(),
        ));
    }

    let file_len = meta.len();
    let length = usize::try_from(file_len).map_err(|_| VlcError::NoMem)?;
    if length == usize::MAX {
        return Err(VlcError::NoMem);
    }

    let mut frame = vlc_frame_alloc(length)?;
    if length == 0 {
        return Ok(frame);
    }

    let saved_pos = file
        .stream_position()
        .map_err(|e| VlcError::Io(format!("seek query failed: {e}")))?;
    file.seek(SeekFrom::Start(0))
        .map_err(|e| VlcError::Io(format!("seek to start failed: {e}")))?;

    let read_result = read_exact_interrupt_safe(file, frame.payload_mut());
    let restore_result = file.seek(SeekFrom::Start(saved_pos));

    if let Err(err) = read_result {
        vlc_frame_release(frame);
        return Err(err);
    }
    restore_result.map_err(|e| VlcError::Io(format!("failed to restore file cursor: {e}")))?;

    Ok(frame)
}

fn read_exact_interrupt_safe(file: &mut File, mut dst: &mut [u8]) -> VlcResult<()> {
    while !dst.is_empty() {
        match file.read(dst) {
            Ok(0) => {
                return Err(VlcError::Io(
                    "unexpected EOF while reading file into frame".into(),
                ));
            }
            Ok(n) => {
                let (_, rest) = dst.split_at_mut(n);
                dst = rest;
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(VlcError::Io(format!("file read failed: {e}"))),
        }
    }
    Ok(())
}

/// Loads a file at `path` into a newly allocated frame (`vlc_frame_FilePath`).
pub fn vlc_frame_file_path<P: AsRef<Path>>(path: P, write: bool) -> VlcResult<VlcFrameData> {
    let mut file = File::open(path.as_ref())
        .map_err(|e| VlcError::Io(format!("failed to open {}: {e}", path.as_ref().display())))?;
    vlc_frame_file(&mut file, write)
}

/// Creates a writable duplicate of a single frame (`vlc_frame_Duplicate`).
pub fn vlc_frame_duplicate(frame: &VlcFrameData) -> VlcResult<VlcFrameData> {
    let mut dup = vlc_frame_alloc(frame.payload_len)?;
    vlc_frame_copy_properties(&mut dup, frame);
    dup.payload_mut().copy_from_slice(frame.payload());
    Ok(dup)
}

/// Appends `frame` to the end of the chain headed by `list` (`vlc_frame_ChainAppend`).
pub fn vlc_frame_chain_append(list: &mut Option<Box<VlcFrameData>>, frame: Option<Box<VlcFrameData>>) {
    let Some(frame) = frame else {
        return;
    };
    match list {
        None => *list = Some(frame),
        Some(head) => {
            let mut cur = head.as_mut();
            while cur.next.is_some() {
                cur = cur.next.as_deref_mut().expect("checked is_some");
            }
            cur.next = Some(frame);
        }
    }
}

/// Releases every frame in a chain (`vlc_frame_ChainRelease`).
pub fn vlc_frame_chain_release(mut list: Option<Box<VlcFrameData>>) {
    while let Some(mut node) = list {
        list = node.next.take();
        vlc_frame_release(*node);
    }
}

/// Copies up to `out.len()` bytes from a frame chain into `out`, returning bytes copied (`vlc_frame_ChainExtract`).
pub fn vlc_frame_chain_extract(mut list: Option<&VlcFrameData>, out: &mut [u8]) -> usize {
    let mut copied = 0usize;
    while let Some(node) = list {
        if copied >= out.len() {
            break;
        }
        let avail = out.len() - copied;
        let n = avail.min(node.payload_len);
        out[copied..copied + n].copy_from_slice(&node.payload()[..n]);
        copied += n;
        list = node.next.as_deref();
    }
    copied
}

/// Returns `(count, total_bytes, total_length)` for a frame chain (`vlc_frame_ChainProperties`).
pub fn vlc_frame_chain_properties(mut list: Option<&VlcFrameData>) -> (usize, usize, VlcTick) {
    let mut count = 0usize;
    let mut total_size = 0usize;
    let mut total_length: VlcTick = 0;

    while let Some(node) = list {
        count += 1;
        total_size = total_size.saturating_add(node.payload_len);
        total_length = total_length.saturating_add(node.length);
        list = node.next.as_deref();
    }

    (count, total_size, total_length)
}

/// Gathers a multi-frame chain into a single contiguous frame (`vlc_frame_ChainGather`).
///
/// If allocation fails, returns `Err((err, list))` without releasing `list`.
pub fn vlc_frame_chain_gather(
    mut list: Box<VlcFrameData>,
) -> Result<Box<VlcFrameData>, (VlcError, Box<VlcFrameData>)> {
    if list.next.is_none() {
        return Ok(list);
    }

    let (_, total_size, total_length) = vlc_frame_chain_properties(Some(&list));
    let mut gathered = match vlc_frame_alloc(total_size) {
        Ok(f) => f,
        Err(err) => return Err((err, list)),
    };

    vlc_frame_chain_extract(Some(&list), gathered.payload_mut());
    gathered.flags = list.flags;
    gathered.pts = list.pts;
    gathered.dts = list.dts;
    gathered.length = total_length;
    gathered.ancillaries.merge(&list.ancillaries);

    vlc_frame_chain_release(Some(list));
    Ok(Box::new(gathered))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn alloc_alignment_and_padding_invariants() {
        for size in [0usize, 1, 31, 32, 63, 1024] {
            let frame = vlc_frame_alloc(size).expect("alloc should succeed");
            vlc_frame_check(&frame);
            assert_eq!(frame.len(), size);
            assert!(frame.headroom() >= VLC_FRAME_PADDING);
            assert!(frame.tailroom() >= VLC_FRAME_PADDING);
            assert_eq!(
                (frame.payload().as_ptr() as usize) % VLC_FRAME_ALIGN,
                0,
                "payload must be {VLC_FRAME_ALIGN}-byte aligned for size {size}"
            );
            assert_eq!(frame.pts, VLC_TICK_INVALID);
            assert_eq!(frame.dts, VLC_TICK_INVALID);
            assert_eq!(frame.length, 0);
            vlc_frame_release(frame);
        }

        assert_eq!(
            vlc_frame_alloc(VLC_FRAME_MAX_ALLOC_SIZE).unwrap_err(),
            VlcError::NoMem
        );
    }

    #[test]
    fn try_realloc_shrink_prepend_and_empty_recycling() {
        let mut frame = vlc_frame_alloc(10).expect("alloc");
        frame.payload_mut().copy_from_slice(b"0123456789");

        // Pull start by 2 bytes and trim total length to 6 ("234567").
        frame = vlc_frame_try_realloc(frame, -2, 8).expect("shrink");
        assert_eq!(frame.payload(), b"234567");

        // Prepend 4 bytes in-place using reserved headroom.
        frame = vlc_frame_try_realloc(frame, 4, 6).expect("prepend");
        assert_eq!(frame.len(), 10);
        assert_eq!(&frame.payload()[4..], b"234567");
        frame.payload_mut()[..4].copy_from_slice(b"HDR!");
        assert_eq!(frame.payload(), b"HDR!234567");

        // Empty corner case: prebody <= 0 && body <= -prebody resets to 0.
        frame = vlc_frame_try_realloc(frame, -5, 3).expect("empty corner case");
        assert_eq!(frame.len(), 0);

        // Recycle empty buffer within existing capacity.
        let cap_before = frame.capacity();
        frame = vlc_frame_try_realloc(frame, 8, 16).expect("recycle");
        assert_eq!(frame.capacity(), cap_before);
        assert_eq!(frame.len(), 24);
    }

    #[test]
    fn realloc_dup_preserves_metadata_chain_and_error_contracts() {
        let mut tail = vlc_frame_alloc(2).expect("tail");
        tail.payload_mut().copy_from_slice(b"XY");

        let mut head = vlc_frame_alloc(4).expect("head");
        head.payload_mut().copy_from_slice(b"ABCD");
        head.flags = VLC_FRAME_FLAG_TYPE_I | VLC_FRAME_FLAG_HEADER;
        head.nb_samples = 42;
        head.pts = 10_000;
        head.dts = 9_000;
        head.length = 500;
        head.attach_ancillary(VlcAncillary::new(
            vlc_ancillary_id(b'T', b'E', b'S', b'T'),
            1234u32,
        ));
        head.next = Some(Box::new(tail));

        // Force reallocation beyond initial capacity while prepending 64 bytes.
        let reallocated = vlc_frame_realloc(head, 64, 512).expect("realloc_dup");
        assert_eq!(reallocated.len(), 576);
        assert_eq!(&reallocated.payload()[64..68], b"ABCD");
        assert_eq!(reallocated.flags, VLC_FRAME_FLAG_TYPE_I | VLC_FRAME_FLAG_HEADER);
        assert_eq!(reallocated.nb_samples, 42);
        assert_eq!(reallocated.pts, 10_000);
        assert_eq!(reallocated.dts, 9_000);
        assert_eq!(reallocated.length, 500);
        assert_eq!(
            reallocated
                .ancillary(vlc_ancillary_id(b'T', b'E', b'S', b'T'))
                .and_then(|a| a.data::<u32>()),
            Some(&1234)
        );
        assert_eq!(
            reallocated.next.as_deref().map(|n| n.payload()),
            Some(&b"XY"[..])
        );

        // Overflow returns Err((NoMem, original_frame)) from try_realloc.
        let (err, recovered) = vlc_frame_try_realloc(reallocated, isize::MAX, usize::MAX)
            .expect_err("overflow must fail");
        assert_eq!(err, VlcError::NoMem);
        assert_eq!(&recovered.payload()[64..68], b"ABCD");
        vlc_frame_chain_release(Some(Box::new(recovered)));
    }

    #[test]
    fn ancillary_merge_and_prelude_conversion() {
        let id_a = vlc_ancillary_id(b'A', b'N', b'C', b'A');
        let id_b = vlc_ancillary_id(b'A', b'N', b'C', b'B');

        let mut src = vlc_frame_alloc(3).expect("src");
        src.payload_mut().copy_from_slice(b"abc");
        src.pts = vlc_tick_from_ms(250);
        src.flags = VLC_FRAME_FLAG_TYPE_I;
        src.attach_ancillary(VlcAncillary::new(id_a, "from_src".to_string()));
        src.attach_ancillary(VlcAncillary::new(id_b, 99i32));

        let mut dst = vlc_frame_alloc(3).expect("dst");
        dst.attach_ancillary(VlcAncillary::new(id_a, "old".to_string()));
        vlc_frame_copy_properties(&mut dst, &src);

        assert_eq!(
            dst.ancillary(id_a).and_then(|a| a.data::<String>()).map(|s| s.as_str()),
            Some("from_src")
        );
        assert_eq!(dst.ancillary(id_b).and_then(|a| a.data::<i32>()), Some(&99));
        assert_eq!(dst.pts, vlc_tick_from_ms(250));

        let prelude = src.to_prelude_frame();
        assert_eq!(prelude.data, b"abc");
        assert_eq!(prelude.pts, vlc_tick_from_ms(250));
        let roundtrip = VlcFrameData::from(prelude);
        assert_eq!(roundtrip.payload(), b"abc");
        assert_eq!(roundtrip.flags, VLC_FRAME_FLAG_TYPE_I);
    }

    #[test]
    fn file_loading_and_chain_gather() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let temp_path = std::env::temp_dir().join(format!(
            "mediastrike_frame_c_test_{}_{}.bin",
            std::process::id(),
            unique
        ));

        {
            let mut f = File::create(&temp_path).expect("create temp file");
            f.write_all(b"MediaStrikeFramePayload").expect("write temp file");
        }

        // Verify vlc_frame_file preserves file cursor position.
        {
            let mut f = File::open(&temp_path).expect("open temp file");
            f.seek(SeekFrom::Start(5)).expect("seek");
            let frame = vlc_frame_file(&mut f, false).expect("load via file");
            assert_eq!(frame.payload(), b"MediaStrikeFramePayload");
            assert_eq!(f.stream_position().expect("pos"), 5);
        }

        // Verify vlc_frame_file_path and directory rejection.
        let loaded = vlc_frame_file_path(&temp_path, true).expect("load via path");
        assert_eq!(loaded.payload(), b"MediaStrikeFramePayload");
        let _ = std::fs::remove_file(&temp_path);

        let dir_err = vlc_frame_file_path(std::env::temp_dir(), false).unwrap_err();
        assert!(matches!(dir_err, VlcError::Io(_)));

        // Verify chain properties, extract, and gather.
        let mut f1 = vlc_frame_alloc(5).expect("f1");
        f1.payload_mut().copy_from_slice(b"Hello");
        f1.length = 100;
        f1.flags = VLC_FRAME_FLAG_DISCONTINUITY;

        let mut f2 = vlc_frame_alloc(6).expect("f2");
        f2.payload_mut().copy_from_slice(b"World!");
        f2.length = 250;

        let mut chain = None;
        vlc_frame_chain_append(&mut chain, Some(Box::new(f1)));
        vlc_frame_chain_append(&mut chain, Some(Box::new(f2)));

        let (count, bytes, duration) = vlc_frame_chain_properties(chain.as_deref());
        assert_eq!((count, bytes, duration), (2, 11, 350));

        let mut partial = [0u8; 7];
        assert_eq!(vlc_frame_chain_extract(chain.as_deref(), &mut partial), 7);
        assert_eq!(&partial, b"HelloWo");

        let gathered = vlc_frame_chain_gather(chain.expect("non-empty")).expect("gather");
        assert_eq!(gathered.payload(), b"HelloWorld!");
        assert_eq!(gathered.length, 350);
        assert_eq!(gathered.flags, VLC_FRAME_FLAG_DISCONTINUITY);
        assert!(gathered.next.is_none());
    }
}
