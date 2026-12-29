//! Pure-Rust port of `videolan/vlc` `src/test/picture_pool.c`.
//!
//! Upstream provenance:
//! - Original file: `src/test/picture_pool.c` (Copyright (C) 2014 Rémi Denis-Courmont)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::time::Duration;

use crate::prelude::*;

/// Number of pictures allocated in the test pool (`#define PICTURES 10`).
pub const PICTURES: usize = 10;

/// Module name exported by the upstream test (`const char vlc_module_name[]`).
pub const VLC_MODULE_NAME: &str = "test_picture_pool";

/// I420 planar YUV 4:2:0 fourcc (`VLC_CODEC_I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

/// Video elementary stream format description (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub x_offset: u32,
    pub y_offset: u32,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self::new(VlcFourcc::default())
    }
}

impl VideoFormat {
    /// Initializes a `VideoFormat` for a given chroma (`video_format_Init`).
    pub fn new(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            sar: VlcRational::new(1, 1),
            x_offset: 0,
            y_offset: 0,
        }
    }

    /// Configures dimensions and sample aspect ratio (`video_format_Setup`).
    #[allow(clippy::too_many_arguments)]
    pub fn setup(
        &mut self,
        chroma: VlcFourcc,
        width: u32,
        height: u32,
        visible_width: u32,
        visible_height: u32,
        sar_num: u32,
        sar_den: u32,
    ) {
        self.chroma = chroma;
        self.width = width;
        self.height = height;
        self.visible_width = visible_width;
        self.visible_height = visible_height;
        self.sar = VlcRational::new(sar_num, sar_den.max(1));
    }
}

/// Initializes a `VideoFormat` in place (`video_format_Init`).
pub fn video_format_init(fmt: &mut VideoFormat, chroma: VlcFourcc) {
    *fmt = VideoFormat::new(chroma);
}

/// Sets up a `VideoFormat` in place (`video_format_Setup`).
#[allow(clippy::too_many_arguments)]
pub fn video_format_setup(
    fmt: &mut VideoFormat,
    chroma: VlcFourcc,
    width: u32,
    height: u32,
    visible_width: u32,
    visible_height: u32,
    sar_num: u32,
    sar_den: u32,
) {
    fmt.setup(
        chroma,
        width,
        height,
        visible_width,
        visible_height,
        sar_num,
        sar_den,
    );
}

/// Single image plane (`plane_t`) backed by a shared byte buffer.
#[derive(Debug, Clone)]
pub struct Plane {
    pub lines: u32,
    pub pitch: usize,
    pub visible_lines: u32,
    pub visible_pitch: usize,
    pub pixels: Arc<Vec<u8>>,
}

impl Plane {
    /// Returns a stable identifier for the underlying plane pixel buffer (`p_pixels`).
    pub fn pixels_addr(&self) -> usize {
        Arc::as_ptr(&self.pixels) as usize
    }

    /// Returns the number of allocated bytes in this plane.
    pub fn byte_len(&self) -> usize {
        self.pixels.len()
    }
}

/// Backing storage for one picture slot inside a pool.
#[derive(Debug)]
struct PictureBacking {
    slot_index: usize,
    format: VideoFormat,
    planes: Vec<Plane>,
}

impl PictureBacking {
    fn from_format(slot_index: usize, fmt: &VideoFormat) -> VlcResult<Self> {
        if fmt.width == 0 || fmt.height == 0 {
            return Err(VlcError::InvalidArg(
                "video format width and height must be non-zero".to_string(),
            ));
        }

        let planes = if fmt.chroma == VLC_CODEC_I420 {
            let w = fmt.width as usize;
            let h = fmt.height as usize;
            let uv_w = w.div_ceil(2);
            let uv_h = h.div_ceil(2);
            let vis_w = fmt.visible_width as usize;
            let vis_h = fmt.visible_height;
            let vis_uv_w = vis_w.div_ceil(2);
            let vis_uv_h = vis_h.div_ceil(2);

            vec![
                Plane {
                    lines: fmt.height,
                    pitch: w,
                    visible_lines: vis_h,
                    visible_pitch: vis_w,
                    pixels: Arc::new(vec![0u8; w * h]),
                },
                Plane {
                    lines: uv_h as u32,
                    pitch: uv_w,
                    visible_lines: vis_uv_h,
                    visible_pitch: vis_uv_w,
                    pixels: Arc::new(vec![0u8; uv_w * uv_h]),
                },
                Plane {
                    lines: uv_h as u32,
                    pitch: uv_w,
                    visible_lines: vis_uv_h,
                    visible_pitch: vis_uv_w,
                    pixels: Arc::new(vec![0u8; uv_w * uv_h]),
                },
            ]
        } else {
            let pitch = (fmt.width as usize) * 4;
            let len = pitch * (fmt.height as usize);
            vec![Plane {
                lines: fmt.height,
                pitch,
                visible_lines: fmt.visible_height,
                visible_pitch: (fmt.visible_width as usize) * 4,
                pixels: Arc::new(vec![0u8; len]),
            }]
        };

        Ok(Self {
            slot_index,
            format: fmt.clone(),
            planes,
        })
    }
}

/// Active checkout lease for a pooled `Picture`.
///
/// When the last `Picture` clone referencing this lease drops, the slot is
/// returned to `pool` if the pool is still alive; otherwise the picture
/// behaves as a detached "zombie" picture and simply frees its backing data.
#[derive(Debug)]
struct PictureLease {
    backing: Option<PictureBacking>,
    pool: Weak<PoolShared>,
}

impl Drop for PictureLease {
    fn drop(&mut self) {
        if let Some(backing) = self.backing.take()
            && let Some(pool) = self.pool.upgrade()
        {
            let mut inner = match pool.state.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            if !inner.canceled {
                inner.free_slots.push_back(backing);
                pool.available.notify_one();
            }
        }
    }
}

/// Reference-counted handle to a pooled video picture (`picture_t *`).
#[derive(Debug, Clone)]
pub struct Picture {
    lease: Arc<PictureLease>,
}

impl Picture {
    /// Increments the reference count (`picture_Hold`).
    pub fn hold(&self) -> Self {
        Self {
            lease: Arc::clone(&self.lease),
        }
    }

    /// Returns the picture's video format.
    pub fn format(&self) -> &VideoFormat {
        &self
            .lease
            .backing
            .as_ref()
            .expect("picture backing active while lease exists")
            .format
    }

    /// Returns the slice of planes (`p[0..]`).
    pub fn planes(&self) -> &[Plane] {
        &self
            .lease
            .backing
            .as_ref()
            .expect("picture backing active while lease exists")
            .planes
    }

    /// Returns the pool slot index of this picture.
    pub fn slot_index(&self) -> usize {
        self.lease
            .backing
            .as_ref()
            .expect("picture backing active while lease exists")
            .slot_index
    }

    /// Returns the current strong reference count of this picture lease.
    pub fn ref_count(&self) -> usize {
        Arc::strong_count(&self.lease)
    }
}

/// Holds a picture reference (`picture_Hold`).
pub fn picture_hold(pic: &Picture) -> Picture {
    pic.hold()
}

/// Releases a picture reference (`picture_Release`).
pub fn picture_release(pic: Picture) {
    drop(pic);
}

#[derive(Debug)]
struct PoolState {
    free_slots: VecDeque<PictureBacking>,
    capacity: usize,
    canceled: bool,
}

#[derive(Debug)]
struct PoolShared {
    state: Mutex<PoolState>,
    available: Condvar,
}

/// Fixed-capacity pool of pre-allocated pictures (`picture_pool_t`).
#[derive(Debug)]
pub struct PicturePool {
    shared: Arc<PoolShared>,
}

impl PicturePool {
    /// Creates a new pool pre-allocated for `count` pictures matching `fmt`
    /// (`picture_pool_NewFromFormat`).
    pub fn new_from_format(fmt: &VideoFormat, count: usize) -> VlcResult<Self> {
        if count == 0 {
            return Err(VlcError::InvalidArg(
                "picture pool count must be greater than zero".to_string(),
            ));
        }

        let mut free_slots = VecDeque::with_capacity(count);
        for idx in 0..count {
            free_slots.push_back(PictureBacking::from_format(idx, fmt)?);
        }

        Ok(Self {
            shared: Arc::new(PoolShared {
                state: Mutex::new(PoolState {
                    free_slots,
                    capacity: count,
                    canceled: false,
                }),
                available: Condvar::new(),
            }),
        })
    }

    /// Returns the total capacity of the pool.
    pub fn capacity(&self) -> usize {
        let guard = match self.shared.state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        guard.capacity
    }

    /// Returns the number of pictures currently available in the pool.
    pub fn available_count(&self) -> usize {
        let guard = match self.shared.state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        guard.free_slots.len()
    }

    fn wrap_backing(&self, backing: PictureBacking) -> Picture {
        Picture {
            lease: Arc::new(PictureLease {
                backing: Some(backing),
                pool: Arc::downgrade(&self.shared),
            }),
        }
    }

    /// Non-blocking acquisition of a picture from the pool (`picture_pool_Get`).
    pub fn get(&self) -> Option<Picture> {
        let mut guard = match self.shared.state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if guard.canceled {
            return None;
        }
        guard.free_slots.pop_front().map(|b| self.wrap_backing(b))
    }

    /// Blocking acquisition of a picture from the pool (`picture_pool_Wait`).
    pub fn wait(&self) -> VlcResult<Picture> {
        let mut guard = match self.shared.state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        loop {
            if guard.canceled {
                return Err(VlcError::Eof);
            }
            if let Some(backing) = guard.free_slots.pop_front() {
                return Ok(self.wrap_backing(backing));
            }
            guard = match self.shared.available.wait(guard) {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
        }
    }

    /// Bounded-wait acquisition of a picture from the pool.
    pub fn wait_timeout(&self, timeout: Duration) -> VlcResult<Picture> {
        let mut guard = match self.shared.state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if guard.canceled {
            return Err(VlcError::Eof);
        }
        if let Some(backing) = guard.free_slots.pop_front() {
            return Ok(self.wrap_backing(backing));
        }
        if timeout.is_zero() {
            return Err(VlcError::Timeout);
        }
        let (mut guard, result) = match self.shared.available.wait_timeout(guard, timeout) {
            Ok(pair) => pair,
            Err(p) => p.into_inner(),
        };
        if guard.canceled {
            return Err(VlcError::Eof);
        }
        if let Some(backing) = guard.free_slots.pop_front() {
            return Ok(self.wrap_backing(backing));
        }
        if result.timed_out() {
            Err(VlcError::Timeout)
        } else {
            Err(VlcError::Generic("picture pool wait interrupted".to_string()))
        }
    }

    /// Cancels waiters (`picture_pool_Cancel`).
    pub fn cancel(&self) {
        let mut guard = match self.shared.state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        guard.canceled = true;
        self.shared.available.notify_all();
    }
}

impl Drop for PicturePool {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// Creates a picture pool from a video format (`picture_pool_NewFromFormat`).
pub fn picture_pool_new_from_format(fmt: &VideoFormat, count: usize) -> VlcResult<PicturePool> {
    PicturePool::new_from_format(fmt, count)
}

/// Gets a picture from the pool without blocking (`picture_pool_Get`).
pub fn picture_pool_get(pool: &PicturePool) -> Option<Picture> {
    pool.get()
}

/// Waits for a picture from the pool (`picture_pool_Wait`).
pub fn picture_pool_wait(pool: &PicturePool) -> VlcResult<Picture> {
    pool.wait()
}

/// Releases a picture pool (`picture_pool_Release`).
pub fn picture_pool_release(pool: PicturePool) {
    drop(pool);
}

/// Executes the upstream `test(bool zombie)` scenario from `src/test/picture_pool.c`.
pub fn run_picture_pool_test(fmt: &VideoFormat, zombie: bool) -> VlcResult<()> {
    let pool = picture_pool_new_from_format(fmt, PICTURES)?;
    let mut pics: Vec<Option<Picture>> = Vec::with_capacity(PICTURES);

    for _ in 0..PICTURES {
        let pic = picture_pool_get(&pool).ok_or_else(|| {
            VlcError::Generic("expected picture from freshly allocated pool".to_string())
        })?;
        pics.push(Some(pic));
    }

    for _ in 0..PICTURES {
        if picture_pool_get(&pool).is_some() {
            return Err(VlcError::Generic(
                "expected exhausted pool to return None".to_string(),
            ));
        }
    }

    let mut held = Vec::with_capacity(PICTURES / 2);
    for slot in pics.iter().take(PICTURES / 2) {
        let pic = slot.as_ref().expect("picture present");
        held.push(picture_hold(pic));
    }
    for pic in held {
        picture_release(pic);
    }

    for slot in &mut pics {
        let plane_addr = {
            let pic = slot.as_ref().expect("picture present");
            let addr = pic.planes()[0].pixels_addr();
            if addr == 0 || pic.planes()[0].byte_len() == 0 {
                return Err(VlcError::Generic("plane pixel buffer was empty".to_string()));
            }
            addr
        };

        let old_pic = slot.take().expect("picture present");
        picture_release(old_pic);

        let reacquired = picture_pool_get(&pool).ok_or_else(|| {
            VlcError::Generic("expected released picture slot to be immediately reusable".to_string())
        })?;
        if reacquired.planes()[0].pixels_addr() != plane_addr {
            return Err(VlcError::Generic(
                "reacquired picture did not reuse released plane buffer".to_string(),
            ));
        }
        *slot = Some(reacquired);
    }

    for slot in &mut pics {
        if let Some(pic) = slot.take() {
            picture_release(pic);
        }
    }
    pics.clear();

    for _ in 0..PICTURES {
        let pic = picture_pool_wait(&pool)?;
        pics.push(Some(pic));
    }

    if !zombie {
        for slot in &mut pics {
            if let Some(pic) = slot.take() {
                picture_release(pic);
            }
        }
        pics.clear();
    }

    picture_pool_release(pool);

    if zombie {
        for slot in &mut pics {
            if let Some(pic) = slot.take() {
                picture_release(pic);
            }
        }
    }

    Ok(())
}

/// Runs the full `main()` sequence from `src/test/picture_pool.c`.
pub fn run_main() -> VlcResult<()> {
    let mut fmt = VideoFormat::default();
    video_format_init(&mut fmt, VLC_CODEC_I420);
    video_format_setup(&mut fmt, VLC_CODEC_I420, 320, 200, 320, 200, 1, 1);

    let pool = picture_pool_new_from_format(&fmt, PICTURES)?;
    picture_pool_release(pool);

    run_picture_pool_test(&fmt, false)?;
    run_picture_pool_test(&fmt, true)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_upstream_main_suite() {
        assert_eq!(VLC_MODULE_NAME, "test_picture_pool");
        assert_eq!(PICTURES, 10);
        assert_eq!(VLC_CODEC_I420, VlcFourcc::from_bytes(*b"I420"));
        run_main().expect("upstream picture_pool test suite should pass");
    }

    #[test]
    fn test_i420_format_and_plane_geometry() {
        let mut fmt = VideoFormat::default();
        video_format_init(&mut fmt, VLC_CODEC_I420);
        video_format_setup(&mut fmt, VLC_CODEC_I420, 320, 200, 320, 200, 1, 1);

        let pool = picture_pool_new_from_format(&fmt, 2).expect("pool creation");
        assert_eq!(pool.capacity(), 2);
        assert_eq!(pool.available_count(), 2);

        let pic = picture_pool_get(&pool).expect("first picture");
        assert_eq!(pic.planes().len(), 3);
        assert_eq!(pic.planes()[0].byte_len(), 320 * 200);
        assert_eq!(pic.planes()[1].byte_len(), 160 * 100);
        assert_eq!(pic.planes()[2].byte_len(), 160 * 100);
        assert_eq!(pool.available_count(), 1);

        let held = picture_hold(&pic);
        assert_eq!(pic.ref_count(), 2);
        picture_release(pic);
        assert_eq!(pool.available_count(), 1);
        picture_release(held);
        assert_eq!(pool.available_count(), 2);
    }

    #[test]
    fn test_zombie_picture_survives_pool_release() {
        let mut fmt = VideoFormat::default();
        video_format_setup(&mut fmt, VLC_CODEC_I420, 64, 48, 64, 48, 1, 1);

        let pool = picture_pool_new_from_format(&fmt, 1).expect("pool creation");
        let pic = picture_pool_get(&pool).expect("picture checkout");
        let plane_addr = pic.planes()[0].pixels_addr();

        picture_pool_release(pool);
        assert_eq!(pic.planes()[0].pixels_addr(), plane_addr);
        assert_eq!(pic.planes()[0].byte_len(), 64 * 48);
        picture_release(pic);
    }

    #[test]
    fn test_exhausted_wait_timeout_and_invalid_args() {
        let mut fmt = VideoFormat::default();
        assert!(matches!(
            picture_pool_new_from_format(&fmt, PICTURES),
            Err(VlcError::InvalidArg(_))
        ));

        video_format_setup(&mut fmt, VLC_CODEC_I420, 16, 16, 16, 16, 1, 1);
        assert!(matches!(
            picture_pool_new_from_format(&fmt, 0),
            Err(VlcError::InvalidArg(_))
        ));

        let pool = picture_pool_new_from_format(&fmt, 1).expect("pool creation");
        let _held = picture_pool_get(&pool).expect("picture checkout");
        assert!(matches!(
            pool.wait_timeout(Duration::ZERO),
            Err(VlcError::Timeout)
        ));
    }
}
