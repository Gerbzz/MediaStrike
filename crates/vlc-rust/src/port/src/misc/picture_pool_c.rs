//! Pure-Rust port of `videolan/vlc` `src/misc/picture_pool.c` (and `include/vlc_picture_pool.h`).
//!
//! Copyright (C) 2009 VLC authors and VideoLAN
//! Copyright (C) 2009 Laurent Aimar <fenrir _AT_ videolan _DOT_ org>
//! Copyright (C) 2013-2015 Rémi Denis-Courmont
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::prelude::*;

/// Maximum number of pictures supported in a single [`PicturePool`] (`POOL_MAX`).
pub const POOL_MAX: usize = 256;

/// Maximum number of planes per picture (`PICTURE_PLANE_MAX` / `VOUT_MAX_PLANES`).
pub const PICTURE_PLANE_MAX: usize = 5;

static NEXT_PICTURE_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_POOL_ID: AtomicU64 = AtomicU64::new(1);

/// Description of a planar graphic field (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plane {
    /// Byte offset into the shared picture buffer.
    pub offset: usize,
    /// Number of bytes allocated for this plane.
    pub size: usize,
    /// Number of lines, including margins (`i_lines`).
    pub i_lines: usize,
    /// Number of bytes in a line, including margins (`i_pitch`).
    pub i_pitch: usize,
    /// Size of a macropixel, defaults to 1 (`i_pixel_pitch`).
    pub i_pixel_pitch: usize,
    /// How many visible lines are there (`i_visible_lines`).
    pub i_visible_lines: usize,
    /// How many bytes for visible pixels are there (`i_visible_pitch`).
    pub i_visible_pitch: usize,
}

pub type plane_t = Plane;

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
}

pub type video_format_t = VideoFormat;

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            i_chroma: VlcFourcc::default(),
            i_width: 0,
            i_height: 0,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: 0,
            i_visible_height: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::default(),
        }
    }
}

impl VideoFormat {
    /// Creates a new video format with visible dimensions equal to coded dimensions.
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            i_chroma: chroma,
            i_width: width,
            i_height: height,
            i_visible_width: width,
            i_visible_height: height,
            ..Self::default()
        }
    }
}

/// Dynamic properties of a picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureProperties {
    pub date: VlcTick,
    pub b_force: bool,
    pub b_still: bool,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub b_multiview_left_eye: bool,
    pub i_nb_fields: u32,
}

impl Default for PictureProperties {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            b_force: false,
            b_still: false,
            b_progressive: false,
            b_top_field_first: false,
            b_multiview_left_eye: true,
            i_nb_fields: 2,
        }
    }
}

struct CloneReleaseHook {
    pool: Arc<PicturePool>,
    original: Picture,
}

struct PictureInner {
    id: u64,
    format: VideoFormat,
    planes: Vec<Plane>,
    buffer: Arc<Mutex<Vec<u8>>>,
    props: Mutex<PictureProperties>,
    has_chained_pics: AtomicBool,
    pool_id: Mutex<Option<u64>>,
    clone_hook: Mutex<Option<CloneReleaseHook>>,
}

impl Drop for PictureInner {
    fn drop(&mut self) {
        if let Some(hook) = self.clone_hook.get_mut().ok().and_then(Option::take) {
            hook.pool.release_clone(hook.original);
        }
    }
}

/// Reference-counted video picture (`picture_t` / `picture_priv_t`).
///
/// Cloning a [`Picture`] increments its reference count (`picture_Hold`).
/// Dropping the last reference to a pooled clone invokes `picture_pool_ReleaseClone`,
/// returning the underlying original picture back to the pool if the pool has not
/// yet been released.
#[derive(Clone)]
pub struct Picture {
    inner: Arc<PictureInner>,
}

pub type picture_t = Picture;

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Picture")
            .field("id", &self.inner.id)
            .field("chroma", &self.inner.format.i_chroma)
            .field("width", &self.inner.format.i_width)
            .field("height", &self.inner.format.i_height)
            .field("planes", &self.inner.planes.len())
            .field("refs", &Arc::strong_count(&self.inner))
            .finish()
    }
}

impl Picture {
    /// Allocates a new picture for `fmt` (`picture_NewFromFormat`).
    pub fn from_format(fmt: &VideoFormat) -> VlcResult<Self> {
        if fmt.i_width == 0 || fmt.i_height == 0 {
            return Err(VlcError::InvalidArg(
                "picture dimensions must be non-zero".to_string(),
            ));
        }

        let (planes, total_bytes) = compute_planes(fmt)?;
        let id = NEXT_PICTURE_ID.fetch_add(1, Ordering::Relaxed);

        Ok(Self {
            inner: Arc::new(PictureInner {
                id,
                format: fmt.clone(),
                planes,
                buffer: Arc::new(Mutex::new(vec![0u8; total_bytes])),
                props: Mutex::new(PictureProperties::default()),
                has_chained_pics: AtomicBool::new(false),
                pool_id: Mutex::new(None),
                clone_hook: Mutex::new(None),
            }),
        })
    }

    /// Increments the reference count (`picture_Hold`).
    pub fn hold(&self) -> Self {
        self.clone()
    }

    /// Explicitly drops this picture reference (`picture_Release`).
    pub fn release(self) {
        drop(self);
    }

    /// Returns the unique picture ID.
    pub fn id(&self) -> u64 {
        self.inner.id
    }

    /// Returns the picture's video format.
    pub fn format(&self) -> &VideoFormat {
        &self.inner.format
    }

    /// Returns plane descriptors.
    pub fn planes(&self) -> &[Plane] {
        &self.inner.planes
    }

    /// Returns the shared backing buffer handle.
    pub fn buffer(&self) -> &Arc<Mutex<Vec<u8>>> {
        &self.inner.buffer
    }

    /// Returns whether this picture has chained pictures (`picture_HasChainedPics`).
    pub fn has_chained_pics(&self) -> bool {
        self.inner.has_chained_pics.load(Ordering::Acquire)
    }

    /// Sets the chained-picture flag.
    pub fn set_has_chained_pics(&self, chained: bool) {
        self.inner.has_chained_pics.store(chained, Ordering::Release);
    }

    /// Returns a snapshot of dynamic picture properties.
    pub fn properties(&self) -> PictureProperties {
        self.inner
            .props
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Updates dynamic picture properties.
    pub fn set_properties(&self, props: PictureProperties) {
        *self.inner.props.lock().unwrap_or_else(|e| e.into_inner()) = props;
    }

    /// Returns the strong reference count on this `Picture` instance.
    pub fn ref_count(&self) -> usize {
        Arc::strong_count(&self.inner)
    }

    /// Returns the ID of the owning pool, if attached.
    fn pool_id(&self) -> Option<u64> {
        *self.inner.pool_id.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Attaches or detaches this picture from a pool (`priv->pool`).
    fn set_pool_id(&self, id: Option<u64>) {
        *self.inner.pool_id.lock().unwrap_or_else(|e| e.into_inner()) = id;
    }

    /// Creates an internal clone sharing the backing buffer (`picture_InternalClone`),
    /// running `picture_pool_ReleaseClone` when the clone's last reference drops.
    fn internal_clone_for_pool(&self, pool: Arc<PicturePool>) -> Self {
        let id = NEXT_PICTURE_ID.fetch_add(1, Ordering::Relaxed);
        let props = self.properties();
        let hook = CloneReleaseHook {
            pool,
            original: self.hold(),
        };

        Self {
            inner: Arc::new(PictureInner {
                id,
                format: self.inner.format.clone(),
                planes: self.inner.planes.clone(),
                buffer: Arc::clone(&self.inner.buffer),
                props: Mutex::new(props),
                has_chained_pics: AtomicBool::new(false),
                pool_id: Mutex::new(None),
                clone_hook: Mutex::new(Some(hook)),
            }),
        }
    }
}

fn compute_planes(fmt: &VideoFormat) -> VlcResult<(Vec<Plane>, usize)> {
    let w = usize::try_from(fmt.i_width)
        .map_err(|_| VlcError::InvalidArg("width overflow".to_string()))?;
    let h = usize::try_from(fmt.i_height)
        .map_or_else(|_| Err(VlcError::InvalidArg("height overflow".to_string())), Ok)?;
    let vw = usize::try_from(fmt.i_visible_width).unwrap_or(w).min(w);
    let vh = usize::try_from(fmt.i_visible_height).unwrap_or(h).min(h);

    let fourcc = fmt.i_chroma.to_bytes();
    let mut planes = Vec::new();
    let mut offset = 0usize;

    let mut push_plane = |lines: usize, pitch: usize, pixel_pitch: usize, v_lines: usize, v_pitch: usize| -> VlcResult<()> {
        let size = lines
            .checked_mul(pitch)
            .ok_or(VlcError::NoMem)?;
        let next_offset = offset.checked_add(size).ok_or(VlcError::NoMem)?;
        planes.push(Plane {
            offset,
            size,
            i_lines: lines,
            i_pitch: pitch,
            i_pixel_pitch: pixel_pitch,
            i_visible_lines: v_lines,
            i_visible_pitch: v_pitch,
        });
        offset = next_offset;
        Ok(())
    };

    match &fourcc {
        // Planar 4:2:0 (Y + U + V)
        b"I420" | b"YV12" | b"J420" => {
            let cw = w.div_ceil(2);
            let ch = h.div_ceil(2);
            let cvw = vw.div_ceil(2);
            let cvh = vh.div_ceil(2);
            push_plane(h, w, 1, vh, vw)?;
            push_plane(ch, cw, 1, cvh, cvw)?;
            push_plane(ch, cw, 1, cvh, cvw)?;
        }
        // Semi-planar 4:2:0 (Y + interleaved UV)
        b"NV12" | b"NV21" => {
            let ch = h.div_ceil(2);
            let cw = w.div_ceil(2).saturating_mul(2);
            let cvh = vh.div_ceil(2);
            let cvw = vw.div_ceil(2).saturating_mul(2);
            push_plane(h, w, 1, vh, vw)?;
            push_plane(ch, cw, 2, cvh, cvw)?;
        }
        // Packed 4:2:2 (16 bpp)
        b"YUY2" | b"UYVY" | b"YVYU" => {
            let pitch = w.checked_mul(2).ok_or(VlcError::NoMem)?;
            let v_pitch = vw.saturating_mul(2);
            push_plane(h, pitch, 2, vh, v_pitch)?;
        }
        // Packed 24-bit RGB
        b"RV24" | b"RGB3" => {
            let pitch = w.checked_mul(3).ok_or(VlcError::NoMem)?;
            let v_pitch = vw.saturating_mul(3);
            push_plane(h, pitch, 3, vh, v_pitch)?;
        }
        // Packed 32-bit RGBA/BGRA/ARGB or default fallback
        _ => {
            let pitch = w.checked_mul(4).ok_or(VlcError::NoMem)?;
            let v_pitch = vw.saturating_mul(4);
            push_plane(h, pitch, 4, vh, v_pitch)?;
        }
    }

    Ok((planes, offset))
}

struct PoolState {
    released: bool,
    inuse_list: Vec<Picture>,
    available_list: VecDeque<Picture>,
}

/// Thread-safe pool of preallocated [`Picture`] instances (`picture_pool_t`).
///
/// Matches the lifecycle and reference-counting contract of `src/misc/picture_pool.c`:
/// - Available pictures are dispensed in FIFO order from `available_list` and moved
///   to `inuse_list`.
/// - Dispensed pictures are clones referencing both the original picture and the pool.
/// - Dropping a clone returns its original picture to `available_list` and wakes a
///   waiting caller, unless the pool has already been released (`released == true`).
/// - Calling [`PicturePool::release`] detaches all pictures from both lists and drops
///   the pool's own reference while keeping any in-flight late clones valid until
///   their callers drop them.
pub struct PicturePool {
    id: u64,
    state: Mutex<PoolState>,
    wait: Condvar,
    refs: AtomicUsize,
}

pub type picture_pool_t = PicturePool;

impl std::fmt::Debug for PicturePool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (released, available, inuse) = {
            let s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (s.released, s.available_list.len(), s.inuse_list.len())
        };
        f.debug_struct("PicturePool")
            .field("id", &self.id)
            .field("refs", &self.refs.load(Ordering::Acquire))
            .field("released", &released)
            .field("available", &available)
            .field("inuse", &inuse)
            .finish()
    }
}

impl Drop for PicturePool {
    fn drop(&mut self) {
        let state = self.state.get_mut().unwrap_or_else(|e| e.into_inner());
        for pic in state.available_list.drain(..) {
            pic.set_pool_id(None);
        }
        for pic in state.inuse_list.drain(..) {
            pic.set_pool_id(None);
        }
        state.released = true;
    }
}

impl PicturePool {
    /// Allocates and initializes an empty [`PicturePool`] (`picture_pool_NewCommon`).
    fn new_common() -> Arc<Self> {
        Arc::new(Self {
            id: NEXT_POOL_ID.fetch_add(1, Ordering::Relaxed),
            state: Mutex::new(PoolState {
                released: false,
                inuse_list: Vec::new(),
                available_list: VecDeque::new(),
            }),
            wait: Condvar::new(),
            refs: AtomicUsize::new(1),
        })
    }

    /// Decrements `refs` (`picture_pool_Destroy`), verifying lists are empty when reaching 0.
    fn destroy(&self) {
        let prev = self.refs.fetch_sub(1, Ordering::AcqRel);
        debug_assert!(prev > 0, "picture_pool_Destroy underflow");
        if prev == 1 {
            let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            debug_assert!(state.inuse_list.is_empty());
            debug_assert!(state.available_list.is_empty());
        }
    }

    /// Attaches a picture to `available_list` (`picture_pool_AppendPic`).
    fn append_pic(&self, pic: &Picture) -> VlcResult<()> {
        if pic.pool_id().is_some() {
            return Err(VlcError::InvalidArg(
                "picture is already attached to a pool".to_string(),
            ));
        }
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        pic.set_pool_id(Some(self.id));
        state.available_list.push_back(pic.hold());
        Ok(())
    }

    /// Creates a pool from a slice of preallocated pictures (`picture_pool_New`).
    ///
    /// On error, none of the caller's pictures are attached or released.
    pub fn new(pics: &[Picture]) -> VlcResult<Arc<Self>> {
        if pics.len() > POOL_MAX {
            return Err(VlcError::InvalidArg(format!(
                "picture pool count {} exceeds POOL_MAX ({POOL_MAX})",
                pics.len()
            )));
        }

        // Validate ownership up front so on error no pictures are modified.
        for pic in pics {
            if pic.pool_id().is_some() {
                return Err(VlcError::InvalidArg(
                    "picture already belongs to a pool".to_string(),
                ));
            }
        }

        let pool = Self::new_common();
        for pic in pics {
            if let Err(err) = pool.append_pic(pic) {
                pool.release();
                return Err(err);
            }
        }
        Ok(pool)
    }

    /// Allocates `count` pictures matching `fmt` and creates a pool (`picture_pool_NewFromFormat`).
    pub fn from_format(fmt: &VideoFormat, count: usize) -> VlcResult<Arc<Self>> {
        if count == 0 {
            return Err(VlcError::InvalidArg(
                "picture pool count must be greater than 0".to_string(),
            ));
        }
        if count > POOL_MAX {
            return Err(VlcError::InvalidArg(format!(
                "picture pool count {count} exceeds POOL_MAX ({POOL_MAX})"
            )));
        }

        let pool = Self::new_common();
        for _ in 0..count {
            match Picture::from_format(fmt) {
                Ok(pic) => {
                    if let Err(err) = pool.append_pic(&pic) {
                        pool.release();
                        return Err(err);
                    }
                }
                Err(err) => {
                    pool.release();
                    return Err(err);
                }
            }
        }
        Ok(pool)
    }

    /// Releases the pool's references to all pictures (`picture_pool_Release`).
    ///
    /// Pending ("late") clones obtained prior to release remain valid until dropped,
    /// at which point they will not be returned to the pool.
    pub fn release(&self) {
        let mut drained = Vec::new();
        let should_destroy = {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if state.released {
                false
            } else {
                for pic in state.available_list.drain(..) {
                    debug_assert_eq!(pic.pool_id(), Some(self.id));
                    pic.set_pool_id(None);
                    drained.push(pic);
                }
                for pic in state.inuse_list.drain(..) {
                    debug_assert_eq!(pic.pool_id(), Some(self.id));
                    pic.set_pool_id(None);
                    drained.push(pic);
                }
                state.released = true;
                self.wait.notify_all();
                true
            }
        };

        drop(drained);

        if should_destroy {
            self.destroy();
        }
    }

    /// Returns a picture back from `inuse_list` to `available_list` when a clone is dropped
    /// (`picture_pool_ReleaseClone`).
    fn release_clone(&self, original: Picture) {
        {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if !state.released {
                if let Some(pos) = state
                    .inuse_list
                    .iter()
                    .position(|p| p.id() == original.id())
                {
                    let pic = state.inuse_list.swap_remove(pos);
                    state.available_list.push_back(pic);
                    self.wait.notify_one();
                }
            }
        }

        // Drop the clone's reference to the original picture, then the pool ref.
        drop(original);
        self.destroy();
    }

    /// Moves the head of `available_list` into `inuse_list` (`picture_pool_GetAvailableLocked`).
    fn get_available_locked(&self, state: &mut PoolState) -> Option<Picture> {
        let pic = state.available_list.pop_front()?;
        debug_assert_eq!(pic.pool_id(), Some(self.id));
        state.inuse_list.push(pic.hold());
        Some(pic)
    }

    /// Wraps an original picture in a pooled clone (`picture_pool_ClonePicture`).
    fn clone_picture(self: &Arc<Self>, pic: Picture) -> Picture {
        let clone = pic.internal_clone_for_pool(Arc::clone(self));
        debug_assert!(!clone.has_chained_pics());
        self.refs.fetch_add(1, Ordering::Relaxed);
        clone
    }

    /// Obtains an immediately available picture from the pool (`picture_pool_Get`).
    pub fn get(self: &Arc<Self>) -> Option<Picture> {
        let pic = {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if state.released || self.refs.load(Ordering::Acquire) == 0 {
                return None;
            }
            self.get_available_locked(&mut state)
        }?;

        Some(self.clone_picture(pic))
    }

    /// Waits until a picture becomes available in the pool (`picture_pool_Wait`).
    ///
    /// Returns `None` if the pool is released while waiting.
    pub fn wait(self: &Arc<Self>) -> Option<Picture> {
        let pic = {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if state.released || self.refs.load(Ordering::Acquire) == 0 {
                return None;
            }

            while state.available_list.is_empty() {
                if state.released {
                    return None;
                }
                state = self.wait.wait(state).unwrap_or_else(|e| e.into_inner());
            }

            if state.released {
                return None;
            }

            self.get_available_locked(&mut state)
        }?;

        Some(self.clone_picture(pic))
    }

    /// Waits up to `timeout` for a picture to become available.
    pub fn wait_timeout(self: &Arc<Self>, timeout: Duration) -> Option<Picture> {
        let pic = {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if state.released || self.refs.load(Ordering::Acquire) == 0 {
                return None;
            }

            let deadline = std::time::Instant::now() + timeout;
            while state.available_list.is_empty() {
                if state.released {
                    return None;
                }
                let remaining = deadline.saturating_duration_since(std::time::Instant::now());
                if remaining.is_zero() {
                    return None;
                }
                let (next_state, wait_res) = self
                    .wait
                    .wait_timeout(state, remaining)
                    .unwrap_or_else(|e| e.into_inner());
                state = next_state;
                if wait_res.timed_out() && state.available_list.is_empty() {
                    return None;
                }
            }

            if state.released {
                return None;
            }

            self.get_available_locked(&mut state)
        }?;

        Some(self.clone_picture(pic))
    }

    /// Returns the number of pictures currently available in the pool.
    pub fn available_count(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .available_list
            .len()
    }

    /// Returns the number of pictures currently checked out (`inuse_list`).
    pub fn inuse_count(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .inuse_list
            .len()
    }

    /// Returns the active VLC pool reference count (`refs`).
    pub fn ref_count(&self) -> usize {
        self.refs.load(Ordering::Acquire)
    }

    /// Returns whether [`PicturePool::release`] has been called.
    pub fn is_released(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .released
    }
}

/// C-compatible wrapper for `picture_pool_New`.
pub fn picture_pool_New(pics: &[Picture]) -> VlcResult<Arc<PicturePool>> {
    PicturePool::new(pics)
}

/// C-compatible wrapper for `picture_pool_NewFromFormat`.
pub fn picture_pool_NewFromFormat(fmt: &VideoFormat, count: usize) -> VlcResult<Arc<PicturePool>> {
    PicturePool::from_format(fmt, count)
}

/// C-compatible wrapper for `picture_pool_Release`.
pub fn picture_pool_Release(pool: &PicturePool) {
    pool.release();
}

/// C-compatible wrapper for `picture_pool_Get`.
pub fn picture_pool_Get(pool: &Arc<PicturePool>) -> Option<Picture> {
    pool.get()
}

/// C-compatible wrapper for `picture_pool_Wait`.
pub fn picture_pool_Wait(pool: &Arc<PicturePool>) -> Option<Picture> {
    pool.wait()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_format() -> VideoFormat {
        VideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 16, 16)
    }

    #[test]
    fn pool_new_limits_and_unique_attachment() {
        assert_eq!(POOL_MAX, 256);

        let fmt = test_format();
        let too_many: Vec<Picture> = (0..=POOL_MAX)
            .map(|_| Picture::from_format(&fmt).unwrap())
            .collect();
        assert!(matches!(
            picture_pool_New(&too_many),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(too_many[0].pool_id().is_none());

        let empty_pool = picture_pool_New(&[]).unwrap();
        assert_eq!(empty_pool.available_count(), 0);
        assert!(picture_pool_Get(&empty_pool).is_none());
        picture_pool_Release(&empty_pool);

        let pics = vec![
            Picture::from_format(&fmt).unwrap(),
            Picture::from_format(&fmt).unwrap(),
        ];
        let pool1 = picture_pool_New(&pics).unwrap();
        assert!(matches!(
            picture_pool_New(&pics),
            Err(VlcError::InvalidArg(_))
        ));

        picture_pool_Release(&pool1);
        assert!(pics[0].pool_id().is_none());
        let pool2 = picture_pool_New(&pics).unwrap();
        assert_eq!(pool2.available_count(), 2);
        picture_pool_Release(&pool2);
    }

    #[test]
    fn pool_new_from_format_and_fifo_recycling() {
        let fmt = test_format();
        assert!(matches!(
            picture_pool_NewFromFormat(&fmt, 0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            picture_pool_NewFromFormat(&fmt, POOL_MAX + 1),
            Err(VlcError::InvalidArg(_))
        ));

        let pool = picture_pool_NewFromFormat(&fmt, 3).unwrap();
        assert_eq!(pool.available_count(), 3);
        assert_eq!(pool.inuse_count(), 0);
        assert_eq!(pool.ref_count(), 1);

        let c1 = picture_pool_Get(&pool).unwrap();
        let c2 = picture_pool_Get(&pool).unwrap();
        let c3 = picture_pool_Get(&pool).unwrap();
        assert!(picture_pool_Get(&pool).is_none());
        assert_eq!(pool.available_count(), 0);
        assert_eq!(pool.inuse_count(), 3);
        assert_eq!(pool.ref_count(), 4);

        // Tag c1's shared buffer so we can verify FIFO reuse once released.
        {
            let mut buf = c1.buffer().lock().unwrap();
            buf[0] = 0x5A;
        }
        drop(c1);

        assert_eq!(pool.available_count(), 1);
        assert_eq!(pool.inuse_count(), 2);
        assert_eq!(pool.ref_count(), 3);

        let c4 = picture_pool_Get(&pool).unwrap();
        assert_eq!(c4.buffer().lock().unwrap()[0], 0x5A);

        drop(c2);
        drop(c3);
        drop(c4);
        assert_eq!(pool.available_count(), 3);
        assert_eq!(pool.ref_count(), 1);
        picture_pool_Release(&pool);
        assert_eq!(pool.ref_count(), 0);
    }

    #[test]
    fn release_with_late_pictures_in_flight() {
        let fmt = test_format();
        let pool = picture_pool_NewFromFormat(&fmt, 2).unwrap();

        let late = picture_pool_Get(&pool).unwrap();
        let held = late.hold();
        assert_eq!(pool.inuse_count(), 1);
        assert_eq!(pool.available_count(), 1);
        assert_eq!(pool.ref_count(), 2);

        picture_pool_Release(&pool);
        assert!(pool.is_released());
        assert_eq!(pool.available_count(), 0);
        assert_eq!(pool.inuse_count(), 0);
        assert_eq!(pool.ref_count(), 1);
        assert!(picture_pool_Get(&pool).is_none());

        // Dropping one ref keeps the clone (and pool ref) alive.
        drop(late);
        assert_eq!(pool.ref_count(), 1);

        // Dropping final ref finishes destroying the pool without re-queueing.
        drop(held);
        assert_eq!(pool.ref_count(), 0);
        assert_eq!(pool.available_count(), 0);
        assert_eq!(pool.inuse_count(), 0);
    }

    #[test]
    fn wait_receives_released_picture_and_aborts_on_pool_release() {
        let fmt = test_format();
        let pool = picture_pool_NewFromFormat(&fmt, 1).unwrap();

        let checked_out = picture_pool_Get(&pool).unwrap();
        assert!(picture_pool_Get(&pool).is_none());
        assert!(pool.wait_timeout(Duration::from_millis(0)).is_none());

        let releaser = std::thread::spawn(move || {
            std::thread::yield_now();
            drop(checked_out);
        });

        let reacquired = picture_pool_Wait(&pool).expect("wait should receive recycled picture");
        releaser.join().unwrap();
        drop(reacquired);

        picture_pool_Release(&pool);
        assert!(picture_pool_Wait(&pool).is_none());
    }
}
