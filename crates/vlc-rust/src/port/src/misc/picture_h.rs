//! Pure-Rust port of `videolan/vlc` `src/misc/picture.h` (picture internals).
//!
//! Upstream provenance:
//! - File: `src/misc/picture.h`
//! - Copyright (C) 2015 Remi Denis-Courmont (VLC authors and VideoLAN)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Defines the private picture wrapper (`PicturePriv` / `picture_priv_t`) containing
//! the public `Picture` (`picture_t`), garbage-collection callback & opaque payload (`gc`),
//! picture-pool membership hook (`pool`, `pool_node`), and attached ancillaries
//! (`ancillaries`), as well as 64-byte-aligned picture buffer allocation/deallocation
//! (`picture_allocate`, `picture_deallocate`) and internal shallow cloning
//! (`picture_internal_clone`).

use std::any::Any;
use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use crate::prelude::*;

/// Maximum number of planes in a picture (`PICTURE_PLANE_MAX` / `VOUT_MAX_PLANES`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// Required byte alignment for software picture allocations (`picture_Allocate` / `picture_Deallocate`).
pub const PICTURE_ALIGN_BYTES: usize = 64;

/// Maximum software picture allocation size (256 MiB: `8K * 8K * 4`).
pub const PICTURE_SW_SIZE_MAX: usize = 1 << 28;

/// Standard YUV/A plane indices (`Y_PLANE`, `U_PLANE`, `V_PLANE`, `A_PLANE`).
pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;
pub const A_PLANE: usize = 3;

/// Construct a 4-byte ancillary identifier (`VLC_ANCILLARY_ID`).
pub const fn vlc_ancillary_id(a: u8, b: u8, c: u8, d: u8) -> VlcAncillaryId {
    u32::from_le_bytes([a, b, c, d])
}

/// Identifier of an ancillary attachment (`vlc_ancillary_id`).
pub type VlcAncillaryId = u32;

/// 64-byte aligned chunk used to guarantee 64-byte alignment in safe Rust.
#[repr(C, align(64))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Align64Chunk(pub [u8; PICTURE_ALIGN_BYTES]);

impl Default for Align64Chunk {
    fn default() -> Self {
        Self([0u8; PICTURE_ALIGN_BYTES])
    }
}

/// 64-byte aligned pixel buffer allocated by [`picture_allocate`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlignedPictureBuffer {
    chunks: Vec<Align64Chunk>,
    byte_len: usize,
}

impl AlignedPictureBuffer {
    /// Allocate a zero-initialized 64-byte-aligned buffer of `size` bytes.
    ///
    /// `size` must be a multiple of [`PICTURE_ALIGN_BYTES`] (64).
    pub fn new(size: usize) -> VlcResult<Self> {
        if size % PICTURE_ALIGN_BYTES != 0 {
            return Err(VlcError::InvalidArg(format!(
                "picture buffer size {size} is not a multiple of {PICTURE_ALIGN_BYTES}"
            )));
        }
        let num_chunks = size / PICTURE_ALIGN_BYTES;
        let mut chunks = Vec::new();
        chunks
            .try_reserve_exact(num_chunks)
            .map_err(|_| VlcError::NoMem)?;
        chunks.resize(num_chunks, Align64Chunk::default());
        Ok(Self {
            chunks,
            byte_len: size,
        })
    }

    /// Total size in bytes.
    pub const fn len(&self) -> usize {
        self.byte_len
    }

    /// Returns `true` if the buffer has zero bytes.
    pub const fn is_empty(&self) -> bool {
        self.byte_len == 0
    }

    /// Base alignment in bytes (always at least 64 when non-empty).
    pub fn alignment(&self) -> usize {
        if self.chunks.is_empty() {
            PICTURE_ALIGN_BYTES
        } else {
            let addr = self.chunks.as_ptr() as usize;
            1usize << addr.trailing_zeros().min(16)
        }
    }

    /// Read a byte at `index`, if in bounds.
    pub fn get_byte(&self, index: usize) -> Option<u8> {
        if index >= self.byte_len {
            return None;
        }
        Some(self.chunks[index / PICTURE_ALIGN_BYTES].0[index % PICTURE_ALIGN_BYTES])
    }

    /// Write a byte at `index`, returning `false` if out of bounds.
    pub fn set_byte(&mut self, index: usize, value: u8) -> bool {
        if index >= self.byte_len {
            return false;
        }
        self.chunks[index / PICTURE_ALIGN_BYTES].0[index % PICTURE_ALIGN_BYTES] = value;
        true
    }

    /// Copy bytes from `src` starting at byte `offset`.
    pub fn write_slice(&mut self, offset: usize, src: &[u8]) -> VlcResult<()> {
        let end = offset
            .checked_add(src.len())
            .ok_or_else(|| VlcError::InvalidArg("offset overflow".to_string()))?;
        if end > self.byte_len {
            return Err(VlcError::InvalidArg(format!(
                "write range {offset}..{end} exceeds buffer len {}",
                self.byte_len
            )));
        }
        for (i, &b) in src.iter().enumerate() {
            let pos = offset + i;
            self.chunks[pos / PICTURE_ALIGN_BYTES].0[pos % PICTURE_ALIGN_BYTES] = b;
        }
        Ok(())
    }

    /// Copy `len` bytes starting at `offset` into a newly allocated `Vec<u8>`.
    pub fn read_vec(&self, offset: usize, len: usize) -> VlcResult<Vec<u8>> {
        let end = offset
            .checked_add(len)
            .ok_or_else(|| VlcError::InvalidArg("offset overflow".to_string()))?;
        if end > self.byte_len {
            return Err(VlcError::InvalidArg(format!(
                "read range {offset}..{end} exceeds buffer len {}",
                self.byte_len
            )));
        }
        let mut out = Vec::with_capacity(len);
        for pos in offset..end {
            out.push(self.chunks[pos / PICTURE_ALIGN_BYTES].0[pos % PICTURE_ALIGN_BYTES]);
        }
        Ok(out)
    }
}

/// Allocate a 64-byte-aligned software picture buffer (`picture_Allocate`).
///
/// Mirrors VLC's weak `picture_Allocate(int *fdp, size_t size)` contract:
/// verifies `(size % 64) == 0`, sets `*fdp = -1`, and allocates a 64-byte aligned buffer.
pub fn picture_allocate(fdp: &mut i32, size: usize) -> VlcResult<AlignedPictureBuffer> {
    if size % PICTURE_ALIGN_BYTES != 0 {
        return Err(VlcError::InvalidArg(format!(
            "picture_allocate requires size divisible by {PICTURE_ALIGN_BYTES}, got {size}"
        )));
    }
    *fdp = -1;
    AlignedPictureBuffer::new(size)
}

/// Deallocate a software picture buffer (`picture_Deallocate`).
///
/// Mirrors VLC's weak `picture_Deallocate(int fd, void *base, size_t size)` contract:
/// verifies `fd == -1`, `(size % 64) == 0`, and matching buffer size before dropping.
pub fn picture_deallocate(
    fd: i32,
    base: Option<AlignedPictureBuffer>,
    size: usize,
) -> VlcResult<()> {
    if fd != -1 {
        return Err(VlcError::InvalidArg(format!(
            "picture_deallocate expected fd == -1, got {fd}"
        )));
    }
    if size % PICTURE_ALIGN_BYTES != 0 {
        return Err(VlcError::InvalidArg(format!(
            "picture_deallocate requires size divisible by {PICTURE_ALIGN_BYTES}, got {size}"
        )));
    }
    if let Some(buf) = base {
        if buf.len() != size {
            return Err(VlcError::InvalidArg(format!(
                "picture_deallocate size mismatch: buffer has {}, expected {size}",
                buf.len()
            )));
        }
        drop(buf);
    }
    Ok(())
}

/// Description of a planar graphic field (`plane_t`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plane {
    /// Backing pixel storage (shared across clones via `Arc`).
    pub pixels: Option<Arc<AlignedPictureBuffer>>,
    /// Byte offset into `pixels` where this plane begins.
    pub offset: usize,
    /// Number of lines, including margins (`i_lines`).
    pub lines: i32,
    /// Number of bytes in a line, including margins (`i_pitch`).
    pub pitch: i32,
    /// Size of a macropixel, defaults to 1 (`i_pixel_pitch`).
    pub pixel_pitch: i32,
    /// Number of visible lines (`i_visible_lines`).
    pub visible_lines: i32,
    /// Number of bytes for visible pixels (`i_visible_pitch`).
    pub visible_pitch: i32,
}

/// Video format description (`video_format_t`) attached to a [`Picture`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::new(0, 1),
        }
    }
}

/// Hardware/decoder video format-specific context attached to a picture (`picture_context_t`).
pub trait PictureContext: Send + Sync {
    /// Duplicate this context for a shallow picture clone (`context->copy`).
    fn copy_context(&self) -> Box<dyn PictureContext>;

    /// Optional video context identifier (`vctx`).
    fn video_context_id(&self) -> Option<u64> {
        None
    }
}

/// Video picture (`picture_t`).
pub struct Picture {
    /// Format properties of the picture.
    pub format: VideoFormat,
    /// Planar descriptions (`p[PICTURE_PLANE_MAX]`).
    pub planes: [Plane; PICTURE_PLANE_MAX],
    /// Number of allocated planes (`i_planes`).
    pub i_planes: usize,

    /// Display date (`date`).
    pub date: VlcTick,
    pub b_force: bool,
    pub b_still: bool,

    /// Dynamic properties set by decoder.
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub b_multiview_left_eye: bool,
    pub i_nb_fields: u32,
    pub context: Option<Box<dyn PictureContext>>,

    /// Private data for video output or buffer resource (`p_sys`).
    pub sys: Option<Arc<dyn Any + Send + Sync>>,
    /// Next picture in a FIFO/chain (`p_next`).
    pub next: Option<Box<Picture>>,
    /// Atomic reference counter (`vlc_atomic_rc_t refs`).
    pub refs: Arc<AtomicUsize>,
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            format: VideoFormat::default(),
            planes: std::array::from_fn(|_| Plane::default()),
            i_planes: 0,
            date: VLC_TICK_INVALID,
            b_force: false,
            b_still: false,
            b_progressive: false,
            b_top_field_first: false,
            b_multiview_left_eye: false,
            i_nb_fields: 2,
            context: None,
            sys: None,
            next: None,
            refs: Arc::new(AtomicUsize::new(1)),
        }
    }
}

impl fmt::Debug for Picture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Picture")
            .field("format", &self.format)
            .field("i_planes", &self.i_planes)
            .field("date", &self.date)
            .field("b_force", &self.b_force)
            .field("b_still", &self.b_still)
            .field("b_progressive", &self.b_progressive)
            .field("b_top_field_first", &self.b_top_field_first)
            .field("b_multiview_left_eye", &self.b_multiview_left_eye)
            .field("i_nb_fields", &self.i_nb_fields)
            .field("has_context", &self.context.is_some())
            .field("has_sys", &self.sys.is_some())
            .field("has_next", &self.next.is_some())
            .field("refs", &self.refs.load(Ordering::Relaxed))
            .finish()
    }
}

impl Picture {
    /// Create a new [`Picture`] with the given format and reference count initialized to 1.
    pub fn new(format: VideoFormat) -> Self {
        Self {
            format,
            ..Self::default()
        }
    }

    /// Increment the reference count (`picture_Hold`) and return the new count.
    pub fn hold(&self) -> usize {
        self.refs.fetch_add(1, Ordering::AcqRel) + 1
    }

    /// Read the current reference count.
    pub fn ref_count(&self) -> usize {
        self.refs.load(Ordering::Acquire)
    }

    /// Check whether this picture has chained pictures (`picture_HasChainedPics`).
    pub fn has_chained_pics(&self) -> bool {
        self.next.is_some()
    }

    /// Swap the U and V planes of a 3-plane picture (`picture_SwapUV`).
    pub fn swap_uv(&mut self) -> VlcResult<()> {
        if self.i_planes != 3 {
            return Err(VlcError::InvalidArg(format!(
                "picture_swap_uv requires 3 planes, got {}",
                self.i_planes
            )));
        }
        self.planes.swap(U_PLANE, V_PLANE);
        Ok(())
    }
}

/// Refcounted ancillary attachment (`struct vlc_ancillary`).
#[derive(Clone)]
pub struct VlcAncillary {
    pub id: VlcAncillaryId,
    data: Arc<dyn Any + Send + Sync>,
}

impl fmt::Debug for VlcAncillary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcAncillary")
            .field("id", &format_args!("0x{:08x}", self.id))
            .finish()
    }
}

impl VlcAncillary {
    /// Create a new ancillary with the given identifier and payload (`vlc_ancillary_Create`).
    pub fn new<T: Any + Send + Sync>(id: VlcAncillaryId, data: T) -> Self {
        Self {
            id,
            data: Arc::new(data),
        }
    }

    /// Access the underlying typed payload (`vlc_ancillary_GetData`).
    pub fn downcast_ref<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.data.downcast_ref::<T>()
    }

    /// Access the raw type-erased payload `Arc`.
    pub fn data(&self) -> &Arc<dyn Any + Send + Sync> {
        &self.data
    }
}

/// Array of ancillaries attached to a picture (`vlc_ancillary_array`).
#[derive(Clone, Debug, Default)]
pub struct VlcAncillaryArray {
    items: Vec<VlcAncillary>,
}

impl VlcAncillaryArray {
    /// Initialize an empty ancillary array (`vlc_ancillary_array_Init`).
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Number of ancillaries stored.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` if no ancillaries are stored.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Clear all ancillaries (`vlc_ancillary_array_Clear`).
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Insert or replace an ancillary by ID (`vlc_ancillary_array_Insert`).
    ///
    /// Per upstream `vlc_ancillary.h`, if two ancillaries share the same ID,
    /// the last inserted one takes precedence.
    pub fn insert(&mut self, ancillary: VlcAncillary) {
        if let Some(existing) = self.items.iter_mut().find(|a| a.id == ancillary.id) {
            *existing = ancillary;
        } else {
            self.items.push(ancillary);
        }
    }

    /// Retrieve an ancillary by ID (`vlc_ancillary_array_Get`).
    pub fn get(&self, id: VlcAncillaryId) -> Option<&VlcAncillary> {
        self.items.iter().find(|a| a.id == id)
    }

    /// Merge all ancillaries from `src` into `self` (`vlc_ancillary_array_Merge`).
    ///
    /// Preserves existing entries; entries from `src` override on ID conflict.
    pub fn merge(&mut self, src: &VlcAncillaryArray) {
        for item in &src.items {
            self.insert(item.clone());
        }
    }

    /// Merge all ancillaries from `src` into `self` and clear `src` (`vlc_ancillary_array_MergeAndClear`).
    pub fn merge_and_clear(&mut self, src: &mut VlcAncillaryArray) {
        if self.items.is_empty() {
            std::mem::swap(&mut self.items, &mut src.items);
        } else {
            self.merge(src);
            src.clear();
        }
    }
}

/// Intrusive list membership state for `picture_priv_t.pool_node` (`struct vlc_list`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum PoolListState {
    #[default]
    Unlinked,
    Available,
    InUse,
}

/// Intrusive pool-list hook (`struct vlc_list pool_node` in `picture_priv_t`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct PoolNode {
    pub state: PoolListState,
    pub prev: Option<usize>,
    pub next: Option<usize>,
}

impl PoolNode {
    /// Returns `true` if this node is currently linked into a pool list.
    pub const fn is_linked(&self) -> bool {
        !matches!(self.state, PoolListState::Unlinked)
    }

    /// Detach the node from any pool list (`vlc_list_remove`).
    pub fn unlink(&mut self) {
        self.state = PoolListState::Unlinked;
        self.prev = None;
        self.next = None;
    }
}

/// Garbage-collection destruction callback type for `picture_priv_t.gc.destroy`.
pub type PictureDestroyFn =
    Arc<dyn Fn(&mut Picture, Option<&Arc<dyn Any + Send + Sync>>) + Send + Sync>;

/// Garbage-collection state embedded in `picture_priv_t` (`gc` struct).
#[derive(Clone, Default)]
pub struct PictureGc {
    pub destroy: Option<PictureDestroyFn>,
    pub opaque: Option<Arc<dyn Any + Send + Sync>>,
}

impl fmt::Debug for PictureGc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PictureGc")
            .field("has_destroy", &self.destroy.is_some())
            .field("has_opaque", &self.opaque.is_some())
            .finish()
    }
}

/// Private picture structure (`picture_priv_t` from `src/misc/picture.h`).
///
/// Wraps the public [`Picture`] (`picture_t`) along with its garbage-collection
/// callback/opaque pointer (`gc`), picture-pool hook (`pool`, `pool_node`), and
/// ancillary metadata array (`ancillaries`).
pub struct PicturePriv {
    pub picture: Picture,
    pub gc: PictureGc,
    /// Opaque pool reference (`void *pool; /* Only used by picture_pool.c */`).
    pub pool: Option<Arc<dyn Any + Send + Sync>>,
    /// Intrusive pool list node (`struct vlc_list pool_node; /* Only used by picture_pool.c */`).
    pub pool_node: PoolNode,
    /// Ancillaries attached to this picture (`vlc_ancillary_array ancillaries;`).
    pub ancillaries: VlcAncillaryArray,
}

impl Default for PicturePriv {
    fn default() -> Self {
        Self {
            picture: Picture::default(),
            gc: PictureGc::default(),
            pool: None,
            pool_node: PoolNode::default(),
            ancillaries: VlcAncillaryArray::new(),
        }
    }
}

impl fmt::Debug for PicturePriv {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PicturePriv")
            .field("picture", &self.picture)
            .field("gc", &self.gc)
            .field("has_pool", &self.pool.is_some())
            .field("pool_node", &self.pool_node)
            .field("ancillaries", &self.ancillaries)
            .finish()
    }
}

impl PicturePriv {
    /// Construct a new [`PicturePriv`] with the given [`VideoFormat`], optional destructor,
    /// and optional opaque GC payload.
    pub fn new(
        format: VideoFormat,
        destroy: Option<PictureDestroyFn>,
        opaque: Option<Arc<dyn Any + Send + Sync>>,
    ) -> Self {
        Self {
            picture: Picture::new(format),
            gc: PictureGc { destroy, opaque },
            pool: None,
            pool_node: PoolNode::default(),
            ancillaries: VlcAncillaryArray::new(),
        }
    }

    /// Decrement the picture's reference count (`picture_Release`).
    ///
    /// When the reference count transitions from `1` to `0`, releases any attached
    /// [`PictureContext`], invokes `gc.destroy` (if set), clears `ancillaries`,
    /// unlinks `pool_node`, and returns `Ok(true)`. Returns `Ok(false)` if references
    /// remain, or `Err` if the reference count was already zero.
    pub fn release(&mut self) -> VlcResult<bool> {
        let prev = self
            .picture
            .refs
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |c| {
                if c == 0 { None } else { Some(c - 1) }
            })
            .map_err(|_| {
                VlcError::InvalidArg("picture_release called on zero-ref picture".to_string())
            })?;

        if prev == 1 {
            self.picture.context = None;
            if let Some(destroy) = self.gc.destroy.clone() {
                let opaque = self.gc.opaque.clone();
                destroy(&mut self.picture, opaque.as_ref());
            }
            self.ancillaries.clear();
            self.pool_node.unlink();
            Ok(true)
        } else {
            Ok(false)
        }
    }
}

/// Create an internal shallow clone of `picture` (`picture_InternalClone`).
///
/// Mirrors `picture_t *picture_InternalClone(picture_t *, void (*pf_destroy)(picture_t *), void *)`:
/// - Copies `format` and `sys` (`p_sys`),
/// - Shares the `i_planes` plane descriptors (`pixels`, `offset`, `lines`, `pitch`, etc.),
/// - Clones `context` via [`PictureContext::copy_context`] if present,
/// - Configures `gc.destroy` and `gc.opaque` on the returned [`PicturePriv`],
/// - Increments the source picture's reference count (`picture_Hold(picture)`).
pub fn picture_internal_clone(
    picture: &Picture,
    pf_destroy: Option<PictureDestroyFn>,
    opaque: Option<Arc<dyn Any + Send + Sync>>,
) -> VlcResult<Box<PicturePriv>> {
    if picture.i_planes > PICTURE_PLANE_MAX {
        return Err(VlcError::InvalidArg(format!(
            "picture plane count {} exceeds PICTURE_PLANE_MAX ({PICTURE_PLANE_MAX})",
            picture.i_planes
        )));
    }

    let mut clone = Box::new(PicturePriv::new(
        picture.format.clone(),
        pf_destroy,
        opaque,
    ));
    clone.picture.sys = picture.sys.clone();
    clone.picture.i_planes = picture.i_planes;

    for i in 0..picture.i_planes {
        clone.picture.planes[i] = picture.planes[i].clone();
    }

    if let Some(ref ctx) = picture.context {
        clone.picture.context = Some(ctx.copy_context());
    }

    picture.hold();
    Ok(clone)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[derive(Clone)]
    struct TestContext {
        id: u64,
    }

    impl PictureContext for TestContext {
        fn copy_context(&self) -> Box<dyn PictureContext> {
            Box::new(self.clone())
        }

        fn video_context_id(&self) -> Option<u64> {
            Some(self.id)
        }
    }

    #[test]
    fn allocate_and_deallocate_enforce_64_byte_alignment() {
        let mut fd = 0;
        assert!(picture_allocate(&mut fd, 65).is_err());

        let mut buf = picture_allocate(&mut fd, 256).expect("256 is 64-byte aligned");
        assert_eq!(fd, -1);
        assert_eq!(buf.len(), 256);
        assert!(buf.alignment() >= PICTURE_ALIGN_BYTES);

        buf.write_slice(64, &[0xAB, 0xCD]).expect("in bounds");
        assert_eq!(buf.read_vec(64, 2).unwrap(), vec![0xAB, 0xCD]);

        assert!(picture_deallocate(0, None, 256).is_err());
        assert!(picture_deallocate(-1, Some(buf), 256).is_ok());
    }

    #[test]
    fn internal_clone_shares_planes_copies_context_and_runs_gc_destroy() {
        let mut fd = 0;
        let mut buf = picture_allocate(&mut fd, 128).unwrap();
        buf.write_slice(0, &[1, 2, 3, 4]).unwrap();
        let shared = Arc::new(buf);

        let mut orig = PicturePriv::new(
            VideoFormat {
                chroma: VlcFourcc::from_bytes(*b"I420"),
                width: 16,
                height: 8,
                ..VideoFormat::default()
            },
            None,
            None,
        );
        orig.picture.i_planes = 1;
        orig.picture.planes[0] = Plane {
            pixels: Some(Arc::clone(&shared)),
            offset: 0,
            lines: 8,
            pitch: 16,
            pixel_pitch: 1,
            visible_lines: 8,
            visible_pitch: 16,
        };
        orig.picture.context = Some(Box::new(TestContext { id: 42 }));
        assert_eq!(orig.picture.ref_count(), 1);

        let destroyed = Arc::new(AtomicBool::new(false));
        let destroyed_flag = Arc::clone(&destroyed);
        let orig_refs = Arc::clone(&orig.picture.refs);

        let destroy_cb: PictureDestroyFn = Arc::new(move |_pic, opaque| {
            let flag = opaque
                .and_then(|o| o.downcast_ref::<Arc<AtomicBool>>())
                .expect("opaque flag present");
            flag.store(true, Ordering::SeqCst);
        });

        let mut clone =
            picture_internal_clone(&orig.picture, Some(destroy_cb), Some(Arc::new(destroyed_flag)))
                .expect("clone succeeds");

        assert_eq!(orig_refs.load(Ordering::Acquire), 2);
        assert_eq!(clone.picture.ref_count(), 1);
        assert_eq!(
            clone
                .picture
                .context
                .as_ref()
                .and_then(|c| c.video_context_id()),
            Some(42)
        );
        assert_eq!(
            clone.picture.planes[0]
                .pixels
                .as_ref()
                .unwrap()
                .read_vec(0, 4)
                .unwrap(),
            vec![1, 2, 3, 4]
        );

        assert!(clone.release().unwrap());
        assert!(destroyed.load(Ordering::SeqCst));
        assert!(clone.picture.context.is_none());
    }

    #[test]
    fn ancillaries_and_pool_node_behave_per_contract() {
        let mut priv_pic = PicturePriv::default();
        let hdr_id = vlc_ancillary_id(b'H', b'D', b'R', b'1');
        priv_pic.ancillaries.insert(VlcAncillary::new(hdr_id, 100u32));
        priv_pic.ancillaries.insert(VlcAncillary::new(hdr_id, 200u32));

        assert_eq!(priv_pic.ancillaries.len(), 1);
        assert_eq!(
            priv_pic
                .ancillaries
                .get(hdr_id)
                .and_then(|a| a.downcast_ref::<u32>()),
            Some(&200u32)
        );

        priv_pic.pool_node.state = PoolListState::Available;
        assert!(priv_pic.pool_node.is_linked());
        assert!(priv_pic.release().unwrap());
        assert!(priv_pic.ancillaries.is_empty());
        assert!(!priv_pic.pool_node.is_linked());
    }

    #[test]
    fn swap_uv_and_chained_pics() {
        let mut pic = Picture::default();
        assert!(!pic.has_chained_pics());
        assert!(pic.swap_uv().is_err());

        pic.i_planes = 3;
        pic.planes[U_PLANE].pitch = 128;
        pic.planes[V_PLANE].pitch = 256;
        pic.swap_uv().unwrap();
        assert_eq!(pic.planes[U_PLANE].pitch, 256);
        assert_eq!(pic.planes[V_PLANE].pitch, 128);

        pic.next = Some(Box::new(Picture::default()));
        assert!(pic.has_chained_pics());
    }
}
