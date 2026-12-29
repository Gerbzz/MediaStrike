//! Pure-Rust port of `videolan/vlc` `include/vlc_picture_pool.h` (and pool semantics
//! from `src/misc/picture_pool.c`).
//!
//! Upstream provenance:
//! - Source: `include/vlc_picture_pool.h` (`videolan/vlc`)
//! - Copyright (C) 2009 VLC authors and VideoLAN
//! - Authors: Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Defines a thread-safe pool of preallocated video pictures (`PicturePool` /
//! `picture_pool_t`). Free pictures are leased from the pool via non-blocking
//! [`PicturePool::get`] (`picture_pool_Get`) or blocking [`PicturePool::wait`]
//! (`picture_pool_Wait`), reference-counted across clones (`PooledPicture`), and
//! automatically returned to the pool when all references are dropped—unless the
//! pool has already been released, in which case late pictures remain valid until
//! their final reference drops.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::prelude::*;

/// Maximum number of pictures permitted in a single pool (`POOL_MAX` in upstream `picture_pool.c`).
pub const POOL_MAX: usize = 256;

/// C-compatible opaque pool handle alias (`typedef struct picture_pool_t picture_pool_t`).
pub type picture_pool_t = PicturePool;

/// C-compatible video format alias (`video_format_t`).
pub type video_format_t = VideoFormat;

/// C-compatible picture alias (`picture_t`).
pub type picture_t = Picture;

/// Minimal self-contained video frame format descriptor (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_bits_per_pixel: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
}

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
            i_bits_per_pixel: 0,
            i_sar_num: 1,
            i_sar_den: 1,
            i_frame_rate: 0,
            i_frame_rate_base: 1,
        }
    }
}

impl VideoFormat {
    /// Creates a new `VideoFormat` with full visible dimensions and 1:1 SAR.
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

/// A single contiguous pixel plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PicturePlane {
    pub data: Vec<u8>,
    pub i_lines: usize,
    pub i_pitch: usize,
    pub i_pixel_pitch: usize,
    pub i_visible_lines: usize,
    pub i_visible_pitch: usize,
}

impl PicturePlane {
    /// Allocates a zero-initialized plane buffer with overflow checking.
    pub fn allocate(
        lines: usize,
        pitch: usize,
        pixel_pitch: usize,
        visible_lines: usize,
        visible_pitch: usize,
    ) -> VlcResult<Self> {
        let byte_len = lines
            .checked_mul(pitch)
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            data: vec![0u8; byte_len],
            i_lines: lines,
            i_pitch: pitch,
            i_pixel_pitch: pixel_pitch,
            i_visible_lines: visible_lines,
            i_visible_pitch: visible_pitch,
        })
    }
}

/// Optional destruction callback matching `picture_resource_t.pf_destroy`.
pub type PictureDestroyFn = Arc<dyn Fn(&Picture) + Send + Sync>;

/// Preallocated video picture (`picture_t`).
#[derive(Clone)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<PicturePlane>,
    pub date: VlcTick,
    pub b_force: bool,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub i_nb_fields: u8,
    pf_destroy: Option<PictureDestroyFn>,
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Picture")
            .field("format", &self.format)
            .field("planes_count", &self.planes.len())
            .field("date", &self.date)
            .field("b_force", &self.b_force)
            .field("b_progressive", &self.b_progressive)
            .field("b_top_field_first", &self.b_top_field_first)
            .field("i_nb_fields", &self.i_nb_fields)
            .field("has_destroy_cb", &self.pf_destroy.is_some())
            .finish()
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        if let Some(cb) = self.pf_destroy.take() {
            cb(self);
        }
    }
}

impl Picture {
    /// Allocates a new picture from `fmt` (equivalent to `picture_NewFromFormat`).
    pub fn new_from_format(fmt: &VideoFormat) -> VlcResult<Self> {
        if fmt.i_width == 0 || fmt.i_height == 0 {
            return Err(VlcError::InvalidArg(
                "video format width and height must be non-zero".to_string(),
            ));
        }

        let w = fmt.i_width as usize;
        let h = fmt.i_height as usize;
        let vis_w = if fmt.i_visible_width > 0 {
            fmt.i_visible_width as usize
        } else {
            w
        };
        let vis_h = if fmt.i_visible_height > 0 {
            fmt.i_visible_height as usize
        } else {
            h
        };

        let planes = allocate_planes_for_chroma(fmt.i_chroma, fmt.i_bits_per_pixel, w, h, vis_w, vis_h)?;

        Ok(Self {
            format: fmt.clone(),
            planes,
            date: VLC_TICK_INVALID,
            b_force: false,
            b_progressive: false,
            b_top_field_first: false,
            i_nb_fields: 2,
            pf_destroy: None,
        })
    }

    /// Attaches a `picture_resource_t.pf_destroy`-style callback invoked when the
    /// underlying picture is finally destroyed.
    pub fn with_destroy_callback<F>(mut self, cb: F) -> Self
    where
        F: Fn(&Picture) + Send + Sync + 'static,
    {
        self.pf_destroy = Some(Arc::new(cb));
        self
    }
}

fn allocate_planes_for_chroma(
    chroma: VlcFourcc,
    bits_per_pixel: u32,
    w: usize,
    h: usize,
    vis_w: usize,
    vis_h: usize,
) -> VlcResult<Vec<PicturePlane>> {
    let bytes = chroma.to_bytes();
    match &bytes {
        b"I420" | b"YV12" | b"J420" | b"IYUV" => {
            let cw = w.div_ceil(2);
            let ch = h.div_ceil(2);
            let cvis_w = vis_w.div_ceil(2);
            let cvis_h = vis_h.div_ceil(2);
            Ok(vec![
                PicturePlane::allocate(h, w, 1, vis_h, vis_w)?,
                PicturePlane::allocate(ch, cw, 1, cvis_h, cvis_w)?,
                PicturePlane::allocate(ch, cw, 1, cvis_h, cvis_w)?,
            ])
        }
        b"NV12" | b"NV21" => {
            let ch = h.div_ceil(2);
            let cvis_h = vis_h.div_ceil(2);
            let cw_bytes = w.div_ceil(2).checked_mul(2).ok_or(VlcError::NoMem)?;
            let cvis_bytes = vis_w.div_ceil(2).checked_mul(2).ok_or(VlcError::NoMem)?;
            Ok(vec![
                PicturePlane::allocate(h, w, 1, vis_h, vis_w)?,
                PicturePlane::allocate(ch, cw_bytes, 2, cvis_h, cvis_bytes)?,
            ])
        }
        b"I422" | b"J422" => {
            let cw = w.div_ceil(2);
            let cvis_w = vis_w.div_ceil(2);
            Ok(vec![
                PicturePlane::allocate(h, w, 1, vis_h, vis_w)?,
                PicturePlane::allocate(h, cw, 1, vis_h, cvis_w)?,
                PicturePlane::allocate(h, cw, 1, vis_h, cvis_w)?,
            ])
        }
        b"I444" | b"J444" => Ok(vec![
            PicturePlane::allocate(h, w, 1, vis_h, vis_w)?,
            PicturePlane::allocate(h, w, 1, vis_h, vis_w)?,
            PicturePlane::allocate(h, w, 1, vis_h, vis_w)?,
        ]),
        b"YUY2" | b"UYVY" | b"YVYU" | b"VYUY" | b"RV16" => {
            let pitch = w.checked_mul(2).ok_or(VlcError::NoMem)?;
            let vis_pitch = vis_w.checked_mul(2).ok_or(VlcError::NoMem)?;
            Ok(vec![PicturePlane::allocate(h, pitch, 2, vis_h, vis_pitch)?])
        }
        b"RV24" | b"RGB3" => {
            let pitch = w.checked_mul(3).ok_or(VlcError::NoMem)?;
            let vis_pitch = vis_w.checked_mul(3).ok_or(VlcError::NoMem)?;
            Ok(vec![PicturePlane::allocate(h, pitch, 3, vis_h, vis_pitch)?])
        }
        b"RV32" | b"RGBA" | b"BGRA" | b"ARGB" | b"ABGR" | b"RGBX" | b"BGRX" => {
            let pitch = w.checked_mul(4).ok_or(VlcError::NoMem)?;
            let vis_pitch = vis_w.checked_mul(4).ok_or(VlcError::NoMem)?;
            Ok(vec![PicturePlane::allocate(h, pitch, 4, vis_h, vis_pitch)?])
        }
        b"GREY" | b"Y800" => Ok(vec![PicturePlane::allocate(h, w, 1, vis_h, vis_w)?]),
        _ => {
            let bpp = if bits_per_pixel == 0 {
                4usize
            } else {
                (bits_per_pixel as usize).div_ceil(8).max(1)
            };
            let pitch = w.checked_mul(bpp).ok_or(VlcError::NoMem)?;
            let vis_pitch = vis_w.checked_mul(bpp).ok_or(VlcError::NoMem)?;
            Ok(vec![PicturePlane::allocate(h, pitch, bpp, vis_h, vis_pitch)?])
        }
    }
}

struct PoolState {
    released: bool,
    available: VecDeque<Picture>,
    in_use: usize,
    total_capacity: usize,
}

struct PoolInner {
    state: Mutex<PoolState>,
    cond: Condvar,
    outstanding_refs: AtomicUsize,
}

struct LeasedPictureInner {
    pool: Arc<PoolInner>,
    picture: Mutex<Option<Picture>>,
}

impl Drop for LeasedPictureInner {
    fn drop(&mut self) {
        let taken = match self.picture.lock() {
            Ok(mut guard) => guard.take(),
            Err(poisoned) => poisoned.into_inner().take(),
        };

        if let Some(pic) = taken {
            let mut state = match self.pool.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            state.in_use = state.in_use.saturating_sub(1);
            if !state.released {
                state.available.push_back(pic);
                self.pool.cond.notify_one();
            }
            // If `state.released` is true, `pic` is dropped at the end of this scope
            // after all external clones of this leased picture have been released.
        }
        self.pool.outstanding_refs.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Reference-counted picture handle leased from a [`PicturePool`].
///
/// Cloning corresponds to `picture_Hold()`; dropping the final clone corresponds
/// to `picture_Release()`, returning the picture to the pool (or destroying it
/// if the pool has already been released).
#[derive(Clone)]
pub struct PooledPicture {
    inner: Arc<LeasedPictureInner>,
}

impl std::fmt::Debug for PooledPicture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PooledPicture")
            .field("ref_count", &Arc::strong_count(&self.inner))
            .finish()
    }
}

impl PooledPicture {
    /// Increments the reference count (`picture_Hold`).
    pub fn hold(&self) -> Self {
        self.clone()
    }

    /// Returns the strong reference count of this leased picture handle.
    pub fn ref_count(&self) -> usize {
        Arc::strong_count(&self.inner)
    }

    /// Runs a closure with shared access to the underlying [`Picture`].
    pub fn with_picture<R>(&self, f: impl FnOnce(&Picture) -> R) -> R {
        let guard = match self.inner.picture.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        let pic = guard
            .as_ref()
            .expect("pooled picture must remain present until Drop");
        f(pic)
    }

    /// Runs a closure with mutable access to the underlying [`Picture`].
    pub fn with_picture_mut<R>(&self, f: impl FnOnce(&mut Picture) -> R) -> R {
        let mut guard = match self.inner.picture.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        let pic = guard
            .as_mut()
            .expect("pooled picture must remain present until Drop");
        f(pic)
    }

    /// Returns a copy of the picture's [`VideoFormat`].
    pub fn format(&self) -> VideoFormat {
        self.with_picture(|p| p.format.clone())
    }

    /// Returns the presentation timestamp (`date`).
    pub fn date(&self) -> VlcTick {
        self.with_picture(|p| p.date)
    }

    /// Sets the presentation timestamp (`date`).
    pub fn set_date(&self, date: VlcTick) {
        self.with_picture_mut(|p| p.date = date);
    }

    /// Returns the number of pixel planes in this picture.
    pub fn plane_count(&self) -> usize {
        self.with_picture(|p| p.planes.len())
    }
}

/// Thread-safe pool of preallocated pictures (`picture_pool_t`).
///
/// Created via [`PicturePool::new`] (`picture_pool_New`) or
/// [`PicturePool::new_from_format`] (`picture_pool_NewFromFormat`).
pub struct PicturePool {
    inner: Arc<PoolInner>,
}

impl std::fmt::Debug for PicturePool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let state = match self.inner.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        f.debug_struct("PicturePool")
            .field("released", &state.released)
            .field("available", &state.available.len())
            .field("in_use", &state.in_use)
            .field("total_capacity", &state.total_capacity)
            .finish()
    }
}

impl Drop for PicturePool {
    fn drop(&mut self) {
        self.release();
    }
}

impl PicturePool {
    /// Creates a pool from preallocated pictures (`picture_pool_New`).
    ///
    /// Returns `Err(VlcError::InvalidArg)` if `pictures.len() > POOL_MAX`.
    pub fn new(pictures: Vec<Picture>) -> VlcResult<Self> {
        if pictures.len() > POOL_MAX {
            return Err(VlcError::InvalidArg(format!(
                "picture pool count {} exceeds POOL_MAX ({POOL_MAX})",
                pictures.len()
            )));
        }
        let total = pictures.len();
        Ok(Self {
            inner: Arc::new(PoolInner {
                state: Mutex::new(PoolState {
                    released: false,
                    available: VecDeque::from(pictures),
                    in_use: 0,
                    total_capacity: total,
                }),
                cond: Condvar::new(),
                outstanding_refs: AtomicUsize::new(1),
            }),
        })
    }

    /// Allocates `count` pictures from `fmt` and creates a pool (`picture_pool_NewFromFormat`).
    ///
    /// Returns `Err(VlcError::InvalidArg)` if `count == 0` or `count > POOL_MAX`, or
    /// propagates allocation/format errors from [`Picture::new_from_format`].
    pub fn new_from_format(fmt: &VideoFormat, count: usize) -> VlcResult<Self> {
        if count == 0 {
            return Err(VlcError::InvalidArg(
                "picture_pool_NewFromFormat requires count >= 1".to_string(),
            ));
        }
        if count > POOL_MAX {
            return Err(VlcError::InvalidArg(format!(
                "picture pool count {count} exceeds POOL_MAX ({POOL_MAX})"
            )));
        }

        let mut pictures = Vec::with_capacity(count);
        for _ in 0..count {
            pictures.push(Picture::new_from_format(fmt)?);
        }
        Self::new(pictures)
    }

    /// Marks the pool as released and drops all idle available pictures (`picture_pool_Release`).
    ///
    /// Any pictures currently leased out remain valid until their last [`PooledPicture`]
    /// reference is dropped, at which point they are destroyed instead of returned to the pool.
    pub fn release(&self) {
        let idle_pics = {
            let mut state = match self.inner.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            if state.released {
                return;
            }
            state.released = true;
            let drained: Vec<Picture> = state.available.drain(..).collect();
            self.inner.cond.notify_all();
            drained
        };
        drop(idle_pics);
    }

    /// Obtains a picture from the pool if one is immediately available (`picture_pool_Get`).
    ///
    /// Returns `None` if all pictures are currently leased out or if the pool has been released.
    pub fn get(&self) -> Option<PooledPicture> {
        let mut state = match self.inner.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if state.released {
            return None;
        }
        let pic = state.available.pop_front()?;
        state.in_use += 1;
        drop(state);

        Some(self.wrap_leased(pic))
    }

    /// Blocks until a picture is available from the pool (`picture_pool_Wait`).
    ///
    /// Returns `None` if the pool is released before a picture becomes available.
    pub fn wait(&self) -> Option<PooledPicture> {
        let mut state = match self.inner.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };

        while !state.released && state.available.is_empty() {
            state = match self.inner.cond.wait(state) {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
        }

        if state.released {
            return None;
        }

        let pic = state.available.pop_front()?;
        state.in_use += 1;
        drop(state);

        Some(self.wrap_leased(pic))
    }

    /// Blocks until a picture becomes available or `timeout` elapses.
    pub fn wait_timeout(&self, timeout: Duration) -> Option<PooledPicture> {
        let mut state = match self.inner.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };

        let deadline = std::time::Instant::now() + timeout;
        while !state.released && state.available.is_empty() {
            let now = std::time::Instant::now();
            if now >= deadline {
                return None;
            }
            let remaining = deadline.saturating_duration_since(now);
            let (next_state, wait_res) = match self.inner.cond.wait_timeout(state, remaining) {
                Ok(pair) => pair,
                Err(poisoned) => poisoned.into_inner(),
            };
            state = next_state;
            if wait_res.timed_out() && state.available.is_empty() {
                return None;
            }
        }

        if state.released {
            return None;
        }

        let pic = state.available.pop_front()?;
        state.in_use += 1;
        drop(state);

        Some(self.wrap_leased(pic))
    }

    /// Returns the number of currently available (idle) pictures in the pool.
    pub fn available_count(&self) -> usize {
        let state = match self.inner.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        state.available.len()
    }

    /// Returns the number of pictures currently leased out.
    pub fn in_use_count(&self) -> usize {
        let state = match self.inner.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        state.in_use
    }

    /// Returns the initial capacity of the pool.
    pub fn total_count(&self) -> usize {
        let state = match self.inner.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        state.total_capacity
    }

    /// Returns whether [`PicturePool::release`] has been called.
    pub fn is_released(&self) -> bool {
        let state = match self.inner.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        state.released
    }

    /// Returns the number of active leased picture handles plus the pool handle itself.
    pub fn outstanding_refs(&self) -> usize {
        self.inner.outstanding_refs.load(Ordering::Acquire)
    }

    fn wrap_leased(&self, pic: Picture) -> PooledPicture {
        self.inner.outstanding_refs.fetch_add(1, Ordering::AcqRel);
        PooledPicture {
            inner: Arc::new(LeasedPictureInner {
                pool: Arc::clone(&self.inner),
                picture: Mutex::new(Some(pic)),
            }),
        }
    }
}

/// C-API wrapper for `picture_pool_New`.
pub fn picture_pool_New(count: usize, tab: Vec<Picture>) -> VlcResult<PicturePool> {
    if tab.len() != count {
        return Err(VlcError::InvalidArg(format!(
            "count ({count}) does not match picture slice length ({})",
            tab.len()
        )));
    }
    PicturePool::new(tab)
}

/// C-API wrapper for `picture_pool_NewFromFormat`.
pub fn picture_pool_NewFromFormat(fmt: &VideoFormat, count: usize) -> VlcResult<PicturePool> {
    PicturePool::new_from_format(fmt, count)
}

/// C-API wrapper for `picture_pool_Release`.
pub fn picture_pool_Release(pool: PicturePool) {
    pool.release();
}

/// C-API wrapper for `picture_pool_Get`.
pub fn picture_pool_Get(pool: &PicturePool) -> Option<PooledPicture> {
    pool.get()
}

/// C-API wrapper for `picture_pool_Wait`.
pub fn picture_pool_Wait(pool: &PicturePool) -> Option<PooledPicture> {
    pool.wait()
}

/// C-API wrapper for `picture_Hold`.
pub fn picture_Hold(pic: &PooledPicture) -> PooledPicture {
    pic.hold()
}

/// C-API wrapper for `picture_Release`.
pub fn picture_Release(pic: PooledPicture) {
    drop(pic);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::thread;

    #[test]
    fn new_from_format_allocates_and_recycles_pictures() {
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 64, 48);
        let pool = picture_pool_NewFromFormat(&fmt, 2).expect("pool creation should succeed");

        assert_eq!(pool.total_count(), 2);
        assert_eq!(pool.available_count(), 2);
        assert_eq!(pool.in_use_count(), 0);

        let p1 = picture_pool_Get(&pool).expect("first picture available");
        assert_eq!(p1.plane_count(), 3);
        p1.set_date(vlc_tick_from_ms(33));
        assert_eq!(p1.date(), vlc_tick_from_ms(33));

        let p2 = picture_pool_Get(&pool).expect("second picture available");
        assert!(picture_pool_Get(&pool).is_none(), "pool should now be exhausted");
        assert_eq!(pool.available_count(), 0);
        assert_eq!(pool.in_use_count(), 2);

        // Holding a clone keeps the slot in use until both references are dropped.
        let p1_clone = picture_Hold(&p1);
        assert_eq!(p1.ref_count(), 2);
        picture_Release(p1);
        assert_eq!(pool.in_use_count(), 2);
        assert!(picture_pool_Get(&pool).is_none());

        picture_Release(p1_clone);
        assert_eq!(pool.available_count(), 1);
        assert_eq!(pool.in_use_count(), 1);

        picture_Release(p2);
        assert_eq!(pool.available_count(), 2);
        assert_eq!(pool.in_use_count(), 0);
    }

    #[test]
    fn rejects_invalid_counts_and_dimensions() {
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"RGBA"), 16, 16);
        assert!(matches!(
            picture_pool_NewFromFormat(&fmt, 0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            picture_pool_NewFromFormat(&fmt, POOL_MAX + 1),
            Err(VlcError::InvalidArg(_))
        ));

        let zero_fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"RGBA"), 0, 16);
        assert!(matches!(
            picture_pool_NewFromFormat(&zero_fmt, 1),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn late_pictures_remain_valid_after_pool_release_and_fire_destroy_cb() {
        let destroyed = Arc::new(AtomicUsize::new(0));
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"RV32"), 8, 8);

        let mut pics = Vec::new();
        for _ in 0..2 {
            let counter = Arc::clone(&destroyed);
            let pic = Picture::new_from_format(&fmt)
                .unwrap()
                .with_destroy_callback(move |_| {
                    counter.fetch_add(1, Ordering::SeqCst);
                });
            pics.push(pic);
        }

        let pool = picture_pool_New(2, pics).expect("pool creation should succeed");
        let leased = picture_pool_Get(&pool).expect("picture should be available");
        let leased_clone = picture_Hold(&leased);

        // Releasing the pool destroys only the idle picture immediately; the leased
        // picture remains valid until all clones are dropped.
        picture_pool_Release(pool);
        assert_eq!(destroyed.load(Ordering::SeqCst), 1);
        assert_eq!(leased_clone.format().i_width, 8);

        picture_Release(leased);
        assert_eq!(destroyed.load(Ordering::SeqCst), 1);

        picture_Release(leased_clone);
        assert_eq!(destroyed.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn wait_blocks_until_picture_is_returned() {
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"NV12"), 32, 32);
        let pool = Arc::new(picture_pool_NewFromFormat(&fmt, 1).unwrap());

        let held = picture_pool_Get(&pool).expect("single picture available");
        let pool_waiter = Arc::clone(&pool);

        let handle = thread::spawn(move || {
            let waited = picture_pool_Wait(&pool_waiter).expect("wait should receive recycled pic");
            assert_eq!(waited.plane_count(), 2);
            waited.format().i_width
        });

        thread::sleep(Duration::from_millis(20));
        assert!(pool.wait_timeout(Duration::from_millis(1)).is_none());

        picture_Release(held);
        let width = handle.join().expect("waiter thread should finish");
        assert_eq!(width, 32);
        assert_eq!(pool.available_count(), 1);
    }
}
