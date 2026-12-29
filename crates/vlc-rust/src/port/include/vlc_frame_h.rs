//! Pure-Rust port of `videolan/vlc` `include/vlc_frame.h`.
//!
//! Upstream provenance:
//! - Source: `include/vlc_frame.h` (Copyright (C) 2003 VLC authors and VideoLAN,
//!   author Laurent Aimar).
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).
//!
//! Provides `VlcFrameT` (the full `vlc_frame_t` buffer/slice/chain/ancillary
//! representation), `VLC_FRAME_FLAG_*` constants, ancillary attachments, frame
//! chain helpers (`vlc_frame_chain_*`), and the thread-safe `VlcFifo` queue
//! (`vlc_fifo_*`), implemented in 100% safe pure Rust.

use std::any::Any;
use std::collections::VecDeque;
use std::fmt;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, ThreadId};

use crate::prelude::*;

/// Initial reserved header and footer padding in bytes (`VLC_FRAME_PADDING`).
pub const VLC_FRAME_PADDING: usize = 32;

/// Initial alignment target in bytes (`VLC_FRAME_ALIGN`).
pub const VLC_FRAME_ALIGN: usize = 32;

/// Maximum single allocation accepted by [`vlc_frame_alloc`] (`(1 << 28) - 1`).
pub const VLC_FRAME_MAX_ALLOC_SIZE: usize = (1 << 28) - 1;

// ---------------------------------------------------------------------------
// Frame flags (`VLC_FRAME_FLAG_*`)
// ---------------------------------------------------------------------------

/// The content doesn't follow the last frame; some frames in between may have been lost.
pub const VLC_FRAME_FLAG_DISCONTINUITY: u32 = 0x0001;
/// Intra frame.
pub const VLC_FRAME_FLAG_TYPE_I: u32 = 0x0002;
/// Inter frame with backward reference only.
pub const VLC_FRAME_FLAG_TYPE_P: u32 = 0x0004;
/// Inter frame with backward and forward reference.
pub const VLC_FRAME_FLAG_TYPE_B: u32 = 0x0008;
/// Inter frame when the exact type (P/B) is unknown.
pub const VLC_FRAME_FLAG_TYPE_PB: u32 = 0x0010;
/// Warn that this frame is a header frame.
pub const VLC_FRAME_FLAG_HEADER: u32 = 0x0020;
/// This frame contains the last part of a sequence.
pub const VLC_FRAME_FLAG_END_OF_SEQUENCE: u32 = 0x0040;
/// This frame is scrambled.
pub const VLC_FRAME_FLAG_SCRAMBLED: u32 = 0x0100;
/// This frame has to be decoded but not displayed.
pub const VLC_FRAME_FLAG_PREROLL: u32 = 0x0200;
/// This frame is corrupted and/or there is data loss.
pub const VLC_FRAME_FLAG_CORRUPTED: u32 = 0x0400;
/// This frame is the last of its access unit.
pub const VLC_FRAME_FLAG_AU_END: u32 = 0x0800;
/// This frame contains an interlaced picture with top field stored first.
pub const VLC_FRAME_FLAG_TOP_FIELD_FIRST: u32 = 0x1000;
/// This frame contains an interlaced picture with bottom field stored first.
pub const VLC_FRAME_FLAG_BOTTOM_FIELD_FIRST: u32 = 0x2000;
/// This frame contains a single field from an interlaced picture.
pub const VLC_FRAME_FLAG_SINGLE_FIELD: u32 = 0x4000;

/// Mask covering all interlaced field flags.
pub const VLC_FRAME_FLAG_INTERLACED_MASK: u32 = VLC_FRAME_FLAG_TOP_FIELD_FIRST
    | VLC_FRAME_FLAG_BOTTOM_FIELD_FIRST
    | VLC_FRAME_FLAG_SINGLE_FIELD;

/// Mask covering frame coding type flags (`I`, `P`, `B`, `PB`).
pub const VLC_FRAME_FLAG_TYPE_MASK: u32 = VLC_FRAME_FLAG_TYPE_I
    | VLC_FRAME_FLAG_TYPE_P
    | VLC_FRAME_FLAG_TYPE_B
    | VLC_FRAME_FLAG_TYPE_PB;

/// Input core private flags mask.
pub const VLC_FRAME_FLAG_CORE_PRIVATE_MASK: u32 = 0x00ff_0000;
/// Bit shift for input core private flags.
pub const VLC_FRAME_FLAG_CORE_PRIVATE_SHIFT: u32 = 16;

/// Module private flags mask.
pub const VLC_FRAME_FLAG_PRIVATE_MASK: u32 = 0xff00_0000;
/// Bit shift for module private flags.
pub const VLC_FRAME_FLAG_PRIVATE_SHIFT: u32 = 24;

// ---------------------------------------------------------------------------
// Ancillary attachments (self-contained mirror of `vlc_ancillary.h` surface)
// ---------------------------------------------------------------------------

/// Identifier for frame ancillary metadata (`vlc_ancillary_id`).
pub type VlcAncillaryId = u32;

/// Reference-counted ancillary attachment (`struct vlc_ancillary`).
#[derive(Clone)]
pub struct VlcAncillary {
    id: VlcAncillaryId,
    data: Arc<dyn Any + Send + Sync>,
}

impl fmt::Debug for VlcAncillary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcAncillary")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl VlcAncillary {
    /// Creates a new refcounted ancillary attachment for `id` and `data`.
    pub fn new<T: Any + Send + Sync>(id: VlcAncillaryId, data: T) -> Self {
        Self {
            id,
            data: Arc::new(data),
        }
    }

    /// Creates an ancillary attachment from an existing `Arc`.
    pub fn from_arc<T: Any + Send + Sync>(id: VlcAncillaryId, data: Arc<T>) -> Self {
        Self { id, data }
    }

    /// Returns the ancillary identifier.
    pub const fn id(&self) -> VlcAncillaryId {
        self.id
    }

    /// Downcasts the refcounted payload to `&T` if the type matches.
    pub fn data<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.data.downcast_ref::<T>()
    }

    /// Returns the underlying `Arc<dyn Any + Send + Sync>`.
    pub fn as_any_arc(&self) -> &Arc<dyn Any + Send + Sync> {
        &self.data
    }

    /// Returns the current strong reference count.
    pub fn ref_count(&self) -> usize {
        Arc::strong_count(&self.data)
    }
}

/// Array of refcounted ancillary items attached to a frame (`vlc_ancillary_array`).
#[derive(Debug, Clone, Default)]
pub struct VlcAncillaryArray {
    items: Vec<VlcAncillary>,
}

impl VlcAncillaryArray {
    /// Creates an empty ancillary array.
    pub const fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Returns `true` if no ancillaries are attached.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns the number of attached ancillaries.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Inserts an ancillary; if an entry with the same ID already exists, the new one replaces it.
    pub fn insert(&mut self, ancillary: VlcAncillary) -> VlcResult<()> {
        if let Some(existing) = self.items.iter_mut().find(|a| a.id == ancillary.id) {
            *existing = ancillary;
        } else {
            self.items.push(ancillary);
        }
        Ok(())
    }

    /// Looks up an ancillary by ID.
    pub fn get(&self, id: VlcAncillaryId) -> Option<&VlcAncillary> {
        self.items.iter().find(|a| a.id == id)
    }

    /// Merges refcounted ancillaries from `src` into `self` (`vlc_ancillary_array_Merge`).
    pub fn merge(&mut self, src: &VlcAncillaryArray) -> VlcResult<()> {
        for item in &src.items {
            self.insert(item.clone())?;
        }
        Ok(())
    }

    /// Moves all ancillaries from `src` into `self`, leaving `src` empty.
    pub fn merge_and_clear(&mut self, src: &mut VlcAncillaryArray) -> VlcResult<()> {
        for item in src.items.drain(..) {
            self.insert(item)?;
        }
        Ok(())
    }

    /// Removes all ancillaries from the array.
    pub fn clear(&mut self) {
        self.items.clear();
    }
}

// ---------------------------------------------------------------------------
// Custom frame callbacks (`struct vlc_frame_callbacks`)
// ---------------------------------------------------------------------------

/// Custom release callback invoked when a frame is released (`struct vlc_frame_callbacks`).
pub struct VlcFrameCallbacks {
    free: Option<Box<dyn FnOnce(Vec<u8>) + Send + Sync>>,
}

impl VlcFrameCallbacks {
    /// Creates callbacks with a custom `free` handler that receives the frame's backing buffer.
    pub fn new<F>(free: F) -> Self
    where
        F: FnOnce(Vec<u8>) + Send + Sync + 'static,
    {
        Self {
            free: Some(Box::new(free)),
        }
    }
}

impl fmt::Debug for VlcFrameCallbacks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcFrameCallbacks")
            .field("has_free", &self.free.is_some())
            .finish()
    }
}

// ---------------------------------------------------------------------------
// `VlcFrameT` (`struct vlc_frame_t`)
// ---------------------------------------------------------------------------

/// Full VLC frame/block buffer (`vlc_frame_t`), supporting zero-copy pre/post
/// slicing, linked frame chains (`next`), ancillary attachments, and custom
/// deallocation callbacks.
pub struct VlcFrameT {
    /// Next frame in a chain (`p_next`).
    pub next: Option<Box<VlcFrameT>>,
    /// Backing allocation (`p_start`..`p_start + i_size`).
    storage: Vec<u8>,
    /// Offset of `p_buffer` relative to `p_start`.
    offset: usize,
    /// Valid payload byte count (`i_buffer`).
    len: usize,
    /// Frame flags (`VLC_FRAME_FLAG_*`).
    pub flags: u32,
    /// Number of audio samples (`i_nb_samples`).
    pub nb_samples: u32,
    /// Presentation timestamp (`i_pts`).
    pub pts: VlcTick,
    /// Decoding timestamp (`i_dts`).
    pub dts: VlcTick,
    /// Duration of the frame in ticks (`i_length`).
    pub length: VlcTick,
    /// Attached ancillaries.
    pub ancillaries: VlcAncillaryArray,
    /// Optional custom release callback (`cbs`).
    callbacks: Option<VlcFrameCallbacks>,
}

impl fmt::Debug for VlcFrameT {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcFrameT")
            .field("offset", &self.offset)
            .field("len", &self.len)
            .field("capacity", &self.storage.len())
            .field("flags", &format_args!("0x{:08x}", self.flags))
            .field("nb_samples", &self.nb_samples)
            .field("pts", &self.pts)
            .field("dts", &self.dts)
            .field("length", &self.length)
            .field("ancillaries", &self.ancillaries.len())
            .field("has_next", &self.next.is_some())
            .field("has_callbacks", &self.callbacks.is_some())
            .finish()
    }
}

impl PartialEq for VlcFrameT {
    fn eq(&self, other: &Self) -> bool {
        self.payload() == other.payload()
            && self.flags == other.flags
            && self.nb_samples == other.nb_samples
            && self.pts == other.pts
            && self.dts == other.dts
            && self.length == other.length
            && self.next == other.next
    }
}

impl Drop for VlcFrameT {
    fn drop(&mut self) {
        self.ancillaries.clear();
        if let Some(mut cbs) = self.callbacks.take() {
            if let Some(free_fn) = cbs.free.take() {
                let buf = std::mem::take(&mut self.storage);
                free_fn(buf);
            }
        }
        // Iteratively drop any chained tail frames to prevent stack overflow on long chains.
        let mut next = self.next.take();
        while let Some(mut node) = next {
            next = node.next.take();
        }
    }
}

impl VlcFrameT {
    fn check_invariants(&self) {
        debug_assert!(self.offset <= self.storage.len());
        debug_assert!(self.offset + self.len <= self.storage.len());
    }

    /// Initializes a custom frame from a backing buffer and optional callbacks (`vlc_frame_Init`).
    pub fn init(callbacks: Option<VlcFrameCallbacks>, base: Vec<u8>) -> Self {
        let len = base.len();
        Self {
            next: None,
            storage: base,
            offset: 0,
            len,
            flags: 0,
            nb_samples: 0,
            pts: VLC_TICK_INVALID,
            dts: VLC_TICK_INVALID,
            length: 0,
            ancillaries: VlcAncillaryArray::new(),
            callbacks,
        }
    }

    /// Creates a new custom frame (`vlc_frame_New`).
    pub fn new_with_callbacks(callbacks: Option<VlcFrameCallbacks>, base: Vec<u8>) -> VlcResult<Self> {
        Ok(Self::init(callbacks, base))
    }

    /// Allocates a new zero-initialized frame with `VLC_FRAME_PADDING` headroom (`vlc_frame_Alloc`).
    pub fn alloc(size: usize) -> VlcResult<Self> {
        if size > VLC_FRAME_MAX_ALLOC_SIZE {
            return Err(VlcError::NoMem);
        }
        let total = 2usize
            .saturating_mul(VLC_FRAME_PADDING)
            .checked_add(size)
            .ok_or(VlcError::NoMem)?;
        let storage = vec![0u8; total];
        Ok(Self {
            next: None,
            storage,
            offset: VLC_FRAME_PADDING,
            len: size,
            flags: 0,
            nb_samples: 0,
            pts: VLC_TICK_INVALID,
            dts: VLC_TICK_INVALID,
            length: 0,
            ancillaries: VlcAncillaryArray::new(),
            callbacks: None,
        })
    }

    /// Wraps an existing `Vec<u8>` directly without copying (`vlc_frame_heap_Alloc`).
    pub fn from_vec(data: Vec<u8>) -> Self {
        Self::init(None, data)
    }

    /// Allocates a frame and copies `bytes` into the payload.
    pub fn from_slice(bytes: &[u8]) -> VlcResult<Self> {
        let mut frame = Self::alloc(bytes.len())?;
        frame.payload_mut().copy_from_slice(bytes);
        Ok(frame)
    }

    /// Reads an entire [`File`] into a frame (`vlc_frame_File`).
    pub fn from_file(file: &mut File, _write: bool) -> VlcResult<Self> {
        let mut buf = Vec::new();
        file.read_to_end(&mut buf)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        if buf.len() > VLC_FRAME_MAX_ALLOC_SIZE {
            return Err(VlcError::NoMem);
        }
        Ok(Self::from_vec(buf))
    }

    /// Reads a file from `path` into a frame (`vlc_frame_FilePath`).
    pub fn from_file_path(path: impl AsRef<Path>, write: bool) -> VlcResult<Self> {
        let mut file = File::open(path.as_ref()).map_err(|e| VlcError::Io(e.to_string()))?;
        Self::from_file(&mut file, write)
    }

    /// Returns the valid payload slice (`p_buffer[..i_buffer]`).
    pub fn payload(&self) -> &[u8] {
        self.check_invariants();
        &self.storage[self.offset..self.offset + self.len]
    }

    /// Returns the mutable valid payload slice.
    pub fn payload_mut(&mut self) -> &mut [u8] {
        self.check_invariants();
        let start = self.offset;
        let end = start + self.len;
        &mut self.storage[start..end]
    }

    /// Returns the valid payload length in bytes (`i_buffer`).
    pub const fn buffer_len(&self) -> usize {
        self.len
    }

    /// Returns the total backing buffer capacity (`i_size`).
    pub fn total_size(&self) -> usize {
        self.storage.len()
    }

    /// Returns the available pre-header spare bytes before `p_buffer`.
    pub const fn pre_headroom(&self) -> usize {
        self.offset
    }

    /// Returns the available post-data spare bytes after `p_buffer + i_buffer`.
    pub fn post_headroom(&self) -> usize {
        self.storage.len().saturating_sub(self.offset + self.len)
    }

    /// Advances the payload start by `count` bytes, shrinking `buffer_len()` accordingly.
    pub fn skip_leading(&mut self, count: usize) -> VlcResult<()> {
        if count > self.len {
            return Err(VlcError::InvalidArg(format!(
                "cannot skip {count} leading bytes from payload of length {}",
                self.len
            )));
        }
        self.offset += count;
        self.len -= count;
        Ok(())
    }

    /// Shrinks the payload length to `new_len` bytes (`new_len <= buffer_len()`).
    pub fn trim_to(&mut self, new_len: usize) -> VlcResult<()> {
        if new_len > self.len {
            return Err(VlcError::InvalidArg(format!(
                "cannot trim payload of length {} to {new_len}",
                self.len
            )));
        }
        self.len = new_len;
        Ok(())
    }

    /// Discards `count` trailing bytes from the payload.
    pub fn trim_trailing(&mut self, count: usize) -> VlcResult<()> {
        if count > self.len {
            return Err(VlcError::InvalidArg(format!(
                "cannot trim {count} trailing bytes from payload of length {}",
                self.len
            )));
        }
        self.len -= count;
        Ok(())
    }

    /// Expands, shrinks, or moves the frame in place when possible (`vlc_frame_TryRealloc`).
    ///
    /// On allocation failure, `self` remains untouched and unmodified.
    pub fn try_realloc(&mut self, mut pre: isize, mut body: usize) -> VlcResult<()> {
        self.check_invariants();

        // Corner case: empty frame requested.
        if pre <= 0 {
            let neg_pre = pre.unsigned_abs();
            if body <= neg_pre {
                self.len = 0;
                return Ok(());
            }
        }

        // Compute the effective new layout before mutating `self` so failures leave `self` intact.
        let mut next_offset = self.offset;
        let mut next_len = self.len;

        // First, shrink payload if `pre < 0`.
        if pre < 0 {
            let discard = pre.unsigned_abs();
            if next_len >= discard {
                next_offset += discard;
                next_len -= discard;
            } else {
                next_len = 0;
            }
            body -= discard;
            pre = 0;
        }

        // Trim payload end if needed.
        if next_len > body {
            next_len = body;
        }

        let pre_usize = pre as usize;
        let requested = pre_usize.checked_add(body).ok_or(VlcError::NoMem)?;

        if next_len == 0 {
            // Corner case: nothing to preserve.
            if requested <= self.storage.len() {
                let extra = self.storage.len() - requested;
                self.offset = extra / 2;
                self.len = requested;
                return Ok(());
            }

            let mut replacement = Self::alloc(requested)?;
            replacement.copy_properties(self)?;
            replacement.next = self.next.take();
            *self = replacement;
            return Ok(());
        }

        let tail_avail = self.storage.len() - next_offset;
        if next_offset < pre_usize || tail_avail < body {
            // Not enough spare space: allocate a fresh frame and preserve payload + metadata.
            let mut replacement = Self::alloc(requested)?;
            replacement.payload_mut()[pre_usize..pre_usize + next_len]
                .copy_from_slice(&self.storage[next_offset..next_offset + next_len]);
            replacement.copy_properties(self)?;
            replacement.next = self.next.take();
            *self = replacement;
            return Ok(());
        }

        // Fits in existing backing buffer without reallocation.
        if pre_usize > 0 {
            next_offset -= pre_usize;
            body += pre_usize;
        }
        self.offset = next_offset;
        self.len = body;
        self.check_invariants();
        Ok(())
    }

    /// Reallocates `frame`, consuming it even on error (`vlc_frame_Realloc`).
    pub fn realloc(mut self, pre: isize, body: usize) -> VlcResult<Self> {
        self.try_realloc(pre, body)?;
        Ok(self)
    }

    /// Detaches and returns `self.next`, releasing only this single frame (`vlc_frame_Release`).
    pub fn release_single(mut self) -> Option<Box<VlcFrameT>> {
        self.next.take()
    }

    /// Merges `src_array` into this frame's ancillaries (`vlc_frame_MergeAncillaries`).
    pub fn merge_ancillaries(&mut self, src_array: &VlcAncillaryArray) -> VlcResult<()> {
        self.ancillaries.merge(src_array)
    }

    /// Merges and clears `src_array` into this frame's ancillaries (`vlc_frame_MergeAndClearAncillaries`).
    pub fn merge_and_clear_ancillaries(&mut self, src_array: &mut VlcAncillaryArray) -> VlcResult<()> {
        self.ancillaries.merge_and_clear(src_array)
    }

    /// Attaches an ancillary item to this frame (`vlc_frame_AttachAncillary`).
    pub fn attach_ancillary(&mut self, ancillary: VlcAncillary) -> VlcResult<()> {
        self.ancillaries.insert(ancillary)
    }

    /// Retrieves an ancillary item by ID (`vlc_frame_GetAncillary`).
    pub fn get_ancillary(&self, id: VlcAncillaryId) -> Option<&VlcAncillary> {
        self.ancillaries.get(id)
    }

    /// Copies frame properties and refcounted ancillaries from `src` into `self`
    /// (`vlc_frame_CopyProperties`).
    pub fn copy_properties(&mut self, src: &VlcFrameT) -> VlcResult<()> {
        self.ancillaries.merge(&src.ancillaries)?;
        self.flags = src.flags;
        self.nb_samples = src.nb_samples;
        self.dts = src.dts;
        self.pts = src.pts;
        self.length = src.length;
        Ok(())
    }

    /// Creates a writable duplicate of this frame (`vlc_frame_Duplicate`).
    pub fn duplicate(&self) -> VlcResult<Self> {
        let mut dup = Self::alloc(self.len)?;
        dup.copy_properties(self)?;
        dup.payload_mut().copy_from_slice(self.payload());
        Ok(dup)
    }

    /// Converts this full frame into the lightweight `crate::prelude::VlcFrame`.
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

    /// Creates a `VlcFrameT` from a `crate::prelude::VlcFrame`.
    pub fn from_prelude_frame(frame: VlcFrame) -> Self {
        let mut out = Self::from_vec(frame.data);
        out.pts = frame.pts;
        out.dts = frame.dts;
        out.length = frame.length;
        out.flags = frame.flags;
        out.nb_samples = frame.nb_samples;
        out
    }
}

impl From<VlcFrame> for VlcFrameT {
    fn from(frame: VlcFrame) -> Self {
        Self::from_prelude_frame(frame)
    }
}

impl From<VlcFrameT> for VlcFrame {
    fn from(frame: VlcFrameT) -> Self {
        frame.to_prelude_frame()
    }
}

// ---------------------------------------------------------------------------
// Free-function equivalents for `vlc_frame_*`
// ---------------------------------------------------------------------------

/// Initializes a custom frame (`vlc_frame_Init`).
pub fn vlc_frame_init(callbacks: Option<VlcFrameCallbacks>, base: Vec<u8>) -> VlcFrameT {
    VlcFrameT::init(callbacks, base)
}

/// Creates a custom frame (`vlc_frame_New`).
pub fn vlc_frame_new(callbacks: Option<VlcFrameCallbacks>, base: Vec<u8>) -> VlcResult<VlcFrameT> {
    VlcFrameT::new_with_callbacks(callbacks, base)
}

/// Allocates a frame with `size` payload bytes (`vlc_frame_Alloc`).
pub fn vlc_frame_alloc(size: usize) -> VlcResult<VlcFrameT> {
    VlcFrameT::alloc(size)
}

/// Attempts to reallocate `frame` in place or with a new buffer (`vlc_frame_TryRealloc`).
pub fn vlc_frame_try_realloc(frame: &mut VlcFrameT, pre: isize, body: usize) -> VlcResult<()> {
    frame.try_realloc(pre, body)
}

/// Reallocates `frame`, consuming it on error (`vlc_frame_Realloc`).
pub fn vlc_frame_realloc(frame: VlcFrameT, pre: isize, body: usize) -> VlcResult<VlcFrameT> {
    frame.realloc(pre, body)
}

/// Releases a single frame, detaching and returning any chained successor (`vlc_frame_Release`).
pub fn vlc_frame_release(frame: VlcFrameT) -> Option<Box<VlcFrameT>> {
    frame.release_single()
}

/// Merges `src_array` into `frame.ancillaries` (`vlc_frame_MergeAncillaries`).
pub fn vlc_frame_merge_ancillaries(
    frame: &mut VlcFrameT,
    src_array: &VlcAncillaryArray,
) -> VlcResult<()> {
    frame.merge_ancillaries(src_array)
}

/// Merges and clears `src_array` into `frame.ancillaries` (`vlc_frame_MergeAndClearAncillaries`).
pub fn vlc_frame_merge_and_clear_ancillaries(
    frame: &mut VlcFrameT,
    src_array: &mut VlcAncillaryArray,
) -> VlcResult<()> {
    frame.merge_and_clear_ancillaries(src_array)
}

/// Attaches an ancillary to `frame` (`vlc_frame_AttachAncillary`).
pub fn vlc_frame_attach_ancillary(
    frame: &mut VlcFrameT,
    ancillary: VlcAncillary,
) -> VlcResult<()> {
    frame.attach_ancillary(ancillary)
}

/// Gets an ancillary by ID from `frame` (`vlc_frame_GetAncillary`).
pub fn vlc_frame_get_ancillary(
    frame: &VlcFrameT,
    id: VlcAncillaryId,
) -> Option<&VlcAncillary> {
    frame.get_ancillary(id)
}

/// Copies properties and refcounted ancillaries from `src` to `dst` (`vlc_frame_CopyProperties`).
pub fn vlc_frame_copy_properties(dst: &mut VlcFrameT, src: &VlcFrameT) -> VlcResult<()> {
    dst.copy_properties(src)
}

/// Duplicates `frame` (`vlc_frame_Duplicate`).
pub fn vlc_frame_duplicate(frame: &VlcFrameT) -> VlcResult<VlcFrameT> {
    frame.duplicate()
}

/// Wraps heap bytes in a frame (`vlc_frame_heap_Alloc`).
pub fn vlc_frame_heap_alloc(data: Vec<u8>) -> VlcResult<VlcFrameT> {
    Ok(VlcFrameT::from_vec(data))
}

/// Wraps a memory-mapped or externally managed buffer in a frame (`vlc_frame_mmap_Alloc`).
pub fn vlc_frame_mmap_alloc(
    data: Vec<u8>,
    callbacks: Option<VlcFrameCallbacks>,
) -> VlcResult<VlcFrameT> {
    VlcFrameT::new_with_callbacks(callbacks, data)
}

/// Wraps a shared-memory buffer in a frame (`vlc_frame_shm_Alloc`).
pub fn vlc_frame_shm_alloc(
    data: Vec<u8>,
    callbacks: Option<VlcFrameCallbacks>,
) -> VlcResult<VlcFrameT> {
    VlcFrameT::new_with_callbacks(callbacks, data)
}

/// Loads an open file handle into a frame (`vlc_frame_File`).
pub fn vlc_frame_file(file: &mut File, write: bool) -> VlcResult<VlcFrameT> {
    VlcFrameT::from_file(file, write)
}

/// Loads a file at `path` into a frame (`vlc_frame_FilePath`).
pub fn vlc_frame_file_path(path: impl AsRef<Path>, write: bool) -> VlcResult<VlcFrameT> {
    VlcFrameT::from_file_path(path, write)
}

// ---------------------------------------------------------------------------
// Frame chains (`vlc_frame_chain`)
// ---------------------------------------------------------------------------

/// Summary properties of a frame chain returned by [`vlc_frame_chain_properties`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FrameChainProperties {
    /// Number of frames in the chain.
    pub count: usize,
    /// Total payload bytes across all frames in the chain.
    pub size: usize,
    /// Total duration across all frames in the chain.
    pub length: VlcTick,
}

/// Appends `frame` to the end of `list` (`vlc_frame_ChainAppend`).
pub fn vlc_frame_chain_append(
    list: &mut Option<Box<VlcFrameT>>,
    frame: Option<Box<VlcFrameT>>,
) {
    let Some(frame) = frame else {
        return;
    };
    match list {
        None => *list = Some(frame),
        Some(head) => {
            let mut cur: &mut VlcFrameT = head.as_mut();
            while cur.next.is_some() {
                cur = cur.next.as_deref_mut().expect("checked is_some");
            }
            cur.next = Some(frame);
        }
    }
}

/// Appends `frame` at `last` and returns a mutable reference to the new tail's `next` slot
/// (`vlc_frame_ChainLastAppend`).
pub fn vlc_frame_chain_last_append(
    last: &mut Option<Box<VlcFrameT>>,
    frame: Box<VlcFrameT>,
) -> &mut Option<Box<VlcFrameT>> {
    *last = Some(frame);
    let mut cur: &mut VlcFrameT = last.as_deref_mut().expect("just inserted frame");
    while cur.next.is_some() {
        cur = cur.next.as_deref_mut().expect("checked is_some");
    }
    &mut cur.next
}

/// Releases every frame in a chain iteratively (`vlc_frame_ChainRelease`).
pub fn vlc_frame_chain_release(mut head: Option<Box<VlcFrameT>>) {
    while let Some(mut frame) = head {
        head = frame.next.take();
    }
}

/// Extracts up to `dst.len()` bytes from the frame chain into `dst`, returning the number of
/// bytes actually copied (`vlc_frame_ChainExtract`).
pub fn vlc_frame_chain_extract(mut list: Option<&VlcFrameT>, dst: &mut [u8]) -> usize {
    let mut total = 0usize;
    let mut remaining = dst.len();

    while let Some(node) = list {
        if remaining == 0 {
            break;
        }
        let payload = node.payload();
        let to_copy = remaining.min(payload.len());
        dst[total..total + to_copy].copy_from_slice(&payload[..to_copy]);
        total += to_copy;
        remaining -= to_copy;
        list = node.next.as_deref();
    }

    total
}

/// Computes frame count, total byte size, and total duration of a chain (`vlc_frame_ChainProperties`).
pub fn vlc_frame_chain_properties(mut list: Option<&VlcFrameT>) -> FrameChainProperties {
    let mut props = FrameChainProperties::default();
    while let Some(node) = list {
        props.size = props.size.saturating_add(node.buffer_len());
        props.length = props.length.saturating_add(node.length);
        props.count += 1;
        list = node.next.as_deref();
    }
    props
}

/// Gathers all frames in `list` into a single contiguous `VlcFrameT` (`vlc_frame_ChainGather`).
///
/// If `list` already contains a single frame, it is returned without allocation.
pub fn vlc_frame_chain_gather(list: Box<VlcFrameT>) -> VlcResult<Box<VlcFrameT>> {
    if list.next.is_none() {
        return Ok(list);
    }

    let props = vlc_frame_chain_properties(Some(list.as_ref()));
    let mut gathered = Box::new(VlcFrameT::alloc(props.size)?);
    let copied = vlc_frame_chain_extract(Some(list.as_ref()), gathered.payload_mut());
    debug_assert_eq!(copied, props.size);

    gathered.flags = list.flags;
    gathered.pts = list.pts;
    gathered.dts = list.dts;
    gathered.length = props.length;

    vlc_frame_chain_release(Some(list));
    Ok(gathered)
}

// ---------------------------------------------------------------------------
// Thread-safe block FIFO (`vlc_fifo_t` / `VlcFifo`)
// ---------------------------------------------------------------------------

#[derive(Default)]
struct VlcFifoInner {
    queue: VecDeque<VlcFrameT>,
    total_bytes: usize,
}

/// Thread-safe FIFO queue of `VlcFrameT` frames (`vlc_fifo_t`).
pub struct VlcFifo {
    inner: Mutex<VlcFifoInner>,
    cond: Condvar,
    /// Tracked separately from `inner` so [`VlcFifo::is_held`] never deadlocks.
    holder: Mutex<Option<ThreadId>>,
}

impl Default for VlcFifo {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VlcFifo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcFifo")
            .field("held_by_current_thread", &self.is_held())
            .finish_non_exhaustive()
    }
}

/// RAII lock guard for a [`VlcFifo`] (`vlc_fifo_Lock` / `vlc_fifo_Unlock`).
pub struct VlcFifoGuard<'a> {
    fifo: &'a VlcFifo,
    guard: Option<MutexGuard<'a, VlcFifoInner>>,
}

impl Drop for VlcFifoGuard<'_> {
    fn drop(&mut self) {
        if self.guard.is_some() {
            let mut h = self.fifo.holder.lock().unwrap_or_else(|e| e.into_inner());
            *h = None;
            drop(h);
            self.guard.take();
        }
    }
}

impl<'a> VlcFifoGuard<'a> {
    fn inner(&self) -> &VlcFifoInner {
        self.guard.as_ref().expect("fifo guard active")
    }

    fn inner_mut(&mut self) -> &mut VlcFifoInner {
        self.guard.as_mut().expect("fifo guard active")
    }

    /// Wakes one thread waiting on the FIFO (`vlc_fifo_Signal`).
    pub fn signal(&self) {
        self.fifo.cond.notify_one();
    }

    /// Atomically unlocks the FIFO, waits for a signal, and re-acquires the lock (`vlc_fifo_Wait`).
    pub fn wait(mut self) -> Self {
        let g = self.guard.take().expect("fifo guard active");
        {
            let mut h = self.fifo.holder.lock().unwrap_or_else(|e| e.into_inner());
            *h = None;
        }
        let g = self.fifo.cond.wait(g).unwrap_or_else(|e| e.into_inner());
        {
            let mut h = self.fifo.holder.lock().unwrap_or_else(|e| e.into_inner());
            *h = Some(thread::current().id());
        }
        self.guard = Some(g);
        self
    }

    /// Atomically unlocks the FIFO, waits on `condvar`, and re-acquires the lock (`vlc_fifo_WaitCond`).
    pub fn wait_cond(mut self, condvar: &Condvar) -> Self {
        let g = self.guard.take().expect("fifo guard active");
        {
            let mut h = self.fifo.holder.lock().unwrap_or_else(|e| e.into_inner());
            *h = None;
        }
        let g = condvar.wait(g).unwrap_or_else(|e| e.into_inner());
        {
            let mut h = self.fifo.holder.lock().unwrap_or_else(|e| e.into_inner());
            *h = Some(thread::current().id());
        }
        self.guard = Some(g);
        self
    }

    /// Queues a frame (and any chained successors) into the locked FIFO (`vlc_fifo_QueueUnlocked`).
    pub fn queue_unlocked(&mut self, mut frame: VlcFrameT) {
        let mut added = 0usize;
        loop {
            let next = frame.next.take();
            let inner = self.inner_mut();
            inner.total_bytes = inner.total_bytes.saturating_add(frame.buffer_len());
            inner.queue.push_back(frame);
            added += 1;
            match next {
                Some(n) => frame = *n,
                None => break,
            }
        }
        if added > 0 {
            self.fifo.cond.notify_one();
        }
    }

    /// Queues an optional boxed frame or chain (`vlc_fifo_QueueUnlocked`).
    pub fn queue_opt_unlocked(&mut self, frame: Option<Box<VlcFrameT>>) {
        if let Some(f) = frame {
            self.queue_unlocked(*f);
        }
    }

    /// Dequeues the first frame from the locked FIFO (`vlc_fifo_DequeueUnlocked`).
    pub fn dequeue_unlocked(&mut self) -> Option<VlcFrameT> {
        let inner = self.inner_mut();
        let frame = inner.queue.pop_front()?;
        inner.total_bytes = inner.total_bytes.saturating_sub(frame.buffer_len());
        Some(frame)
    }

    /// Dequeues all frames from the locked FIFO as a linked chain (`vlc_fifo_DequeueAllUnlocked`).
    pub fn dequeue_all_unlocked(&mut self) -> Option<Box<VlcFrameT>> {
        let inner = self.inner_mut();
        inner.total_bytes = 0;
        let mut head: Option<Box<VlcFrameT>> = None;
        let mut tail = &mut head;
        while let Some(frame) = inner.queue.pop_front() {
            tail = vlc_frame_chain_last_append(tail, Box::new(frame));
        }
        head
    }

    /// Peeks the first frame in the locked FIFO (`vlc_fifo_Show`).
    pub fn show(&self) -> Option<&VlcFrameT> {
        self.inner().queue.front()
    }

    /// Returns the number of frames queued in the locked FIFO (`vlc_fifo_GetCount`).
    pub fn count(&self) -> usize {
        self.inner().queue.len()
    }

    /// Returns the total payload bytes queued in the locked FIFO (`vlc_fifo_GetBytes`).
    pub fn bytes(&self) -> usize {
        self.inner().total_bytes
    }

    /// Returns `true` if the locked FIFO contains no frames (`vlc_fifo_IsEmpty`).
    pub fn is_empty(&self) -> bool {
        self.inner().queue.is_empty()
    }
}

impl VlcFifo {
    /// Creates an empty thread-safe frame FIFO (`vlc_fifo_New`).
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(VlcFifoInner::default()),
            cond: Condvar::new(),
            holder: Mutex::new(None),
        }
    }

    /// Locks the FIFO (`vlc_fifo_Lock`).
    pub fn lock(&self) -> VlcFifoGuard<'_> {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        {
            let mut h = self.holder.lock().unwrap_or_else(|e| e.into_inner());
            *h = Some(thread::current().id());
        }
        VlcFifoGuard {
            fifo: self,
            guard: Some(g),
        }
    }

    /// Wakes one thread waiting on the FIFO (`vlc_fifo_Signal`).
    pub fn signal(&self) {
        self.cond.notify_one();
    }

    /// Returns `true` if the current thread currently holds the FIFO lock (`vlc_fifo_Held`).
    pub fn is_held(&self) -> bool {
        let h = self.holder.lock().unwrap_or_else(|e| e.into_inner());
        *h == Some(thread::current().id())
    }

    /// Asserts that the current thread holds the FIFO lock (`vlc_fifo_Assert`).
    pub fn assert_held(&self) {
        assert!(self.is_held(), "vlc_fifo_t is not locked by current thread");
    }

    /// Immediately queues a frame (or chain) at the end of the FIFO (`vlc_fifo_Put`).
    pub fn put(&self, frame: VlcFrameT) {
        let mut guard = self.lock();
        guard.queue_unlocked(frame);
    }

    /// Dequeues the first frame, blocking until one is available (`vlc_fifo_Get`).
    pub fn get(&self) -> VlcFrameT {
        let mut guard = self.lock();
        loop {
            if let Some(frame) = guard.dequeue_unlocked() {
                return frame;
            }
            guard = guard.wait();
        }
    }

    /// Attempts to dequeue the first frame without blocking.
    pub fn try_get(&self) -> Option<VlcFrameT> {
        let mut guard = self.lock();
        guard.dequeue_unlocked()
    }

    /// Clears all frames in the FIFO and releases them outside the lock (`vlc_fifo_Empty`).
    pub fn empty(&self) {
        let chain = {
            let mut guard = self.lock();
            guard.dequeue_all_unlocked()
        };
        vlc_frame_chain_release(chain);
    }

    /// Returns the total queued byte size (`vlc_fifo_Size`).
    pub fn size(&self) -> usize {
        self.lock().bytes()
    }

    /// Returns the total queued frame count (`vlc_fifo_Count`).
    pub fn count(&self) -> usize {
        self.lock().count()
    }

    /// Returns `true` if the FIFO is currently empty.
    pub fn is_empty(&self) -> bool {
        self.lock().is_empty()
    }
}

/// Creates a new `VlcFifo` (`vlc_fifo_New`).
pub fn vlc_fifo_new() -> VlcFifo {
    VlcFifo::new()
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn test_frame_flags_and_alloc_limits() {
        assert_eq!(VLC_FRAME_FLAG_TYPE_MASK, 0x001E);
        assert_eq!(VLC_FRAME_FLAG_INTERLACED_MASK, 0x7000);
        assert_eq!(
            (0xABu32 << VLC_FRAME_FLAG_PRIVATE_SHIFT) & VLC_FRAME_FLAG_PRIVATE_MASK,
            0xAB00_0000
        );

        let mut f = vlc_frame_alloc(16).expect("alloc 16");
        assert_eq!(f.buffer_len(), 16);
        assert_eq!(f.pre_headroom(), VLC_FRAME_PADDING);
        assert_eq!(f.post_headroom(), VLC_FRAME_PADDING);
        assert_eq!(f.pts, VLC_TICK_INVALID);
        assert_eq!(f.dts, VLC_TICK_INVALID);

        f.payload_mut().copy_from_slice(b"0123456789abcdef");
        f.skip_leading(4).expect("skip 4");
        f.trim_trailing(4).expect("trim 4");
        assert_eq!(f.payload(), b"456789ab");

        assert_eq!(vlc_frame_alloc(1 << 28).unwrap_err(), VlcError::NoMem);
    }

    #[test]
    fn test_frame_realloc_and_custom_callbacks() {
        let freed = Arc::new(AtomicBool::new(false));
        let freed_clone = Arc::clone(&freed);

        let cbs = VlcFrameCallbacks::new(move |_buf| {
            freed_clone.store(true, Ordering::SeqCst);
        });
        let mut frame = vlc_frame_new(Some(cbs), b"hello world".to_vec()).expect("new");
        frame.pts = vlc_tick_from_ms(42);
        frame.flags = VLC_FRAME_FLAG_TYPE_I;

        // Growing with pre-bytes triggers a fresh allocation and fires the old callback.
        frame = vlc_frame_realloc(frame, 4, 11).expect("realloc");
        assert!(freed.load(Ordering::SeqCst));
        assert_eq!(frame.buffer_len(), 15);
        assert_eq!(&frame.payload()[4..], b"hello world");
        assert_eq!(frame.pts, vlc_tick_from_ms(42));
        assert_eq!(frame.flags, VLC_FRAME_FLAG_TYPE_I);

        // Prepending within VLC_FRAME_PADDING reuses spare headroom without reallocating.
        let cap_before = frame.total_size();
        frame.payload_mut()[..4].copy_from_slice(b"HDR!");
        frame.try_realloc(-4, 15).expect("discard 4");
        assert_eq!(frame.payload(), b"hello world");
        assert_eq!(frame.total_size(), cap_before);

        frame.try_realloc(2, 11).expect("prepend 2");
        assert_eq!(frame.buffer_len(), 13);
        assert_eq!(&frame.payload()[2..], b"hello world");
        assert_eq!(frame.total_size(), cap_before);

        // Corner case: empty frame when pre <= 0 && body <= -pre.
        frame.try_realloc(-5, 3).expect("empty corner case");
        assert_eq!(frame.buffer_len(), 0);
    }

    #[test]
    fn test_ancillaries_and_duplicate() {
        let mut src = vlc_frame_alloc(4).expect("alloc");
        src.payload_mut().copy_from_slice(&[1, 2, 3, 4]);
        src.flags = VLC_FRAME_FLAG_HEADER;
        src.nb_samples = 1024;
        src.pts = vlc_tick_from_sec(1);
        src.dts = vlc_tick_from_ms(950);
        src.length = vlc_tick_from_ms(20);

        vlc_frame_attach_ancillary(&mut src, VlcAncillary::new(7, String::from("first"))).unwrap();
        vlc_frame_attach_ancillary(&mut src, VlcAncillary::new(7, String::from("second"))).unwrap();

        let dup = vlc_frame_duplicate(&src).expect("duplicate");
        assert_eq!(dup.payload(), &[1, 2, 3, 4]);
        assert_eq!(dup.flags, VLC_FRAME_FLAG_HEADER);
        assert_eq!(dup.nb_samples, 1024);
        assert_eq!(dup.pts, src.pts);
        assert_eq!(dup.dts, src.dts);
        assert_eq!(dup.length, src.length);

        let anc = vlc_frame_get_ancillary(&dup, 7).expect("ancillary 7");
        assert_eq!(anc.data::<String>().map(String::as_str), Some("second"));
        assert_eq!(anc.ref_count(), 2);

        let mut extra = VlcAncillaryArray::new();
        extra.insert(VlcAncillary::new(9, 99u32)).unwrap();
        let mut dst = vlc_frame_alloc(0).expect("alloc");
        vlc_frame_merge_and_clear_ancillaries(&mut dst, &mut extra).unwrap();
        assert!(extra.is_empty());
        assert_eq!(
            vlc_frame_get_ancillary(&dst, 9).and_then(|a| a.data::<u32>()),
            Some(&99)
        );
    }

    #[test]
    fn test_frame_chain_operations() {
        let mut f1 = vlc_frame_alloc(3).unwrap();
        f1.payload_mut().copy_from_slice(b"abc");
        f1.flags = VLC_FRAME_FLAG_TYPE_I;
        f1.pts = vlc_tick_from_ms(10);
        f1.length = vlc_tick_from_ms(5);

        let mut f2 = vlc_frame_alloc(4).unwrap();
        f2.payload_mut().copy_from_slice(b"defg");
        f2.length = vlc_tick_from_ms(7);

        let mut chain: Option<Box<VlcFrameT>> = None;
        let tail = vlc_frame_chain_last_append(&mut chain, Box::new(f1));
        vlc_frame_chain_last_append(tail, Box::new(f2));

        let mut f3 = vlc_frame_alloc(2).unwrap();
        f3.payload_mut().copy_from_slice(b"hi");
        f3.length = vlc_tick_from_ms(3);
        vlc_frame_chain_append(&mut chain, Some(Box::new(f3)));

        let props = vlc_frame_chain_properties(chain.as_deref());
        assert_eq!(props.count, 3);
        assert_eq!(props.size, 9);
        assert_eq!(props.length, vlc_tick_from_ms(15));

        let mut extract_buf = [b'?'; 12];
        let copied = vlc_frame_chain_extract(chain.as_deref(), &mut extract_buf[..6]);
        assert_eq!(copied, 6);
        assert_eq!(&extract_buf[..6], b"abcdef");

        let gathered = vlc_frame_chain_gather(chain.expect("non-empty chain")).expect("gather");
        assert_eq!(gathered.payload(), b"abcdefghi");
        assert_eq!(gathered.flags, VLC_FRAME_FLAG_TYPE_I);
        assert_eq!(gathered.pts, vlc_tick_from_ms(10));
        assert_eq!(gathered.length, vlc_tick_from_ms(15));
        assert!(gathered.next.is_none());
    }

    #[test]
    fn test_fifo_and_prelude_conversion() {
        let fifo = Arc::new(vlc_fifo_new());
        assert!(fifo.is_empty());
        assert!(!fifo.is_held());

        {
            let mut guard = fifo.lock();
            assert!(fifo.is_held());
            let mut frame = VlcFrameT::from_slice(b"packet1").unwrap();
            frame.pts = vlc_tick_from_ms(100);
            guard.queue_unlocked(frame);
            assert_eq!(guard.count(), 1);
            assert_eq!(guard.bytes(), 7);
            assert_eq!(guard.show().map(VlcFrameT::payload), Some(b"packet1".as_slice()));
        }
        assert!(!fifo.is_held());
        assert_eq!(fifo.size(), 7);
        assert_eq!(fifo.count(), 1);

        let popped = fifo.get();
        assert_eq!(popped.payload(), b"packet1");
        let prelude: VlcFrame = popped.into();
        assert_eq!(prelude.data, b"packet1");
        assert_eq!(prelude.pts, vlc_tick_from_ms(100));

        let roundtrip: VlcFrameT = prelude.into();
        assert_eq!(roundtrip.payload(), b"packet1");

        // Cross-thread wake-up via put/get.
        let fifo_producer = Arc::clone(&fifo);
        let handle = thread::spawn(move || {
            let pkt = VlcFrameT::from_slice(b"async").unwrap();
            fifo_producer.put(pkt);
        });
        let received = fifo.get();
        handle.join().expect("producer join");
        assert_eq!(received.payload(), b"async");

        fifo.put(VlcFrameT::from_slice(b"x").unwrap());
        fifo.empty();
        assert!(fifo.is_empty());
    }
}
