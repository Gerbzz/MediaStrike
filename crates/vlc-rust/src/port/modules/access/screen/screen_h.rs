//! Pure-Rust port of `videolan/vlc` `modules/access/screen/screen.h`.
//!
//! Screen capture module shared definitions, capture operation interface,
//! subscreen region tracking, and demuxer state.
//!
//! Upstream provenance: `modules/access/screen/screen.h` (videolan/vlc),
//! Copyright (C) 2004-2008 VLC authors and VideoLAN,
//! licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

use std::any::Any;

use crate::prelude::*;

/// Compile-time feature flag mirroring `#define SCREEN_SUBSCREEN` in `screen.h`.
pub const SCREEN_SUBSCREEN: bool = true;

/// Compile-time feature flag mirroring `#ifdef _WIN32 / #define SCREEN_MOUSE` in `screen.h`.
pub const SCREEN_MOUSE: bool = cfg!(target_os = "windows");

/// Default screen capture frame rate on Windows (`SCREEN_FPS`).
pub const SCREEN_FPS_WINDOWS: f32 = 1.0;

/// Default screen capture frame rate on non-Windows platforms (`SCREEN_FPS`).
pub const SCREEN_FPS_DEFAULT: f32 = 5.0;

/// Default screen capture frame rate for the current target OS.
pub const SCREEN_FPS: f32 = if cfg!(target_os = "windows") {
    SCREEN_FPS_WINDOWS
} else {
    SCREEN_FPS_DEFAULT
};

/// Opaque elementary stream output identifier (`es_out_id_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ScreenEsOutId(pub u64);

/// Video format subset used by screen capture (`video_format_t` inside `es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScreenVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
    pub bits_per_pixel: u32,
}

impl ScreenVideoFormat {
    /// Creates a new video format initialized with the given chroma and dimensions.
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::default(),
            bits_per_pixel: 0,
        }
    }
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: ScreenVideoFormat,
    pub extra: Vec<u8>,
}

impl Default for ScreenEsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VlcFourcc::default(),
            video: ScreenVideoFormat::default(),
            extra: Vec::new(),
        }
    }
}

impl ScreenEsFormat {
    /// Initializes a video ES format with the specified codec/chroma fourcc.
    pub fn new_video(codec: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            category: EsCategory::Video,
            codec,
            video: ScreenVideoFormat::new(codec, width, height),
            extra: Vec::new(),
        }
    }
}

/// Single pixel plane inside a `ScreenPicture` (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScreenPlane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

/// Picture buffer representation (`picture_t`) used for mouse cursor overlay and staging.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScreenPicture {
    pub format: ScreenVideoFormat,
    pub planes: Vec<ScreenPlane>,
    pub date: VlcTick,
}

impl ScreenPicture {
    /// Allocates a single-plane packed picture buffer for the given format and bytes-per-pixel.
    pub fn new_packed(format: ScreenVideoFormat, bytes_per_pixel: usize) -> Self {
        let pitch = (format.width as usize).saturating_mul(bytes_per_pixel);
        let lines = format.height as usize;
        let visible_pitch = (format.visible_width as usize).saturating_mul(bytes_per_pixel);
        let visible_lines = format.visible_height as usize;
        let plane = ScreenPlane {
            pixels: vec![0u8; pitch.saturating_mul(lines)],
            lines,
            pitch,
            pixel_pitch: bytes_per_pixel,
            visible_lines,
            visible_pitch,
        };
        Self {
            format,
            planes: vec![plane],
            date: VLC_TICK_INVALID,
        }
    }
}

/// Screen capture backend operations (`struct screen_capture_operations`).
///
/// Mirrors:
/// ```c
/// struct screen_capture_operations {
///     block_t* (*capture)( demux_t * );
///     void (*close)( void * );
/// };
/// ```
pub trait ScreenCaptureOperations: Send {
    /// Captures the next video frame for the active demuxer state.
    fn capture(&mut self, sys: &mut DemuxSys) -> VlcResult<Option<VlcFrame>>;

    /// Releases backend-specific state (`p_data`).
    fn close(&mut self, data: Option<Box<dyn Any + Send>>);
}

/// Screen capture backend initialization contract mirroring
/// `screen_InitCapture` and `screen_InitCaptureGDI`.
pub trait ScreenCaptureInitializer {
    /// Initializes platform screen capture (`screen_InitCapture`).
    fn init_capture(&mut self, sys: &mut DemuxSys) -> VlcResult<()>;

    /// Initializes Windows GDI screen capture (`screen_InitCaptureGDI`).
    fn init_capture_gdi(&mut self, sys: &mut DemuxSys) -> VlcResult<()> {
        let _ = sys;
        Err(VlcError::Unsupported(
            "GDI screen capture is only supported on Windows targets".to_string(),
        ))
    }
}

/// Screen capture demuxer instance state (`demux_sys_t` in `modules/access/screen/screen.h`).
pub struct DemuxSys {
    pub fmt: ScreenEsFormat,
    pub es: Option<ScreenEsOutId>,

    pub f_fps: f32,
    pub i_next_date: VlcTick,
    pub i_incr: VlcTick,
    pub i_start: VlcTick,

    // SCREEN_SUBSCREEN fields
    pub b_follow_mouse: bool,
    pub i_screen_height: u32,
    pub i_screen_width: u32,
    pub i_top: u32,
    pub i_left: u32,
    pub i_height: u32,
    pub i_width: u32,

    // SCREEN_MOUSE fields (always present in safe Rust; active when SCREEN_MOUSE is used)
    pub p_mouse: Option<ScreenPicture>,
    pub dst: ScreenPicture,

    /// Opaque backend state (`void *p_data`).
    pub p_data: Option<Box<dyn Any + Send>>,

    /// Active capture operations vtable (`const struct screen_capture_operations *ops`).
    pub ops: Option<Box<dyn ScreenCaptureOperations>>,
}

impl Default for DemuxSys {
    fn default() -> Self {
        Self::new(SCREEN_FPS)
    }
}

impl DemuxSys {
    /// Constructs a new `DemuxSys` with the specified frame rate (`f_fps`).
    pub fn new(fps: f32) -> Self {
        Self {
            fmt: ScreenEsFormat::default(),
            es: None,
            f_fps: fps,
            i_next_date: VLC_TICK_INVALID,
            i_incr: tick_duration_from_fps(fps),
            i_start: VLC_TICK_INVALID,
            b_follow_mouse: false,
            i_screen_height: 0,
            i_screen_width: 0,
            i_top: 0,
            i_left: 0,
            i_height: 0,
            i_width: 0,
            p_mouse: None,
            dst: ScreenPicture::default(),
            p_data: None,
            ops: None,
        }
    }

    /// Invokes `ops->capture` safely while allowing the backend to inspect/update `self`.
    pub fn capture(&mut self) -> VlcResult<Option<VlcFrame>> {
        let mut ops = self.ops.take().ok_or_else(|| {
            VlcError::InvalidArg("screen capture operations not initialized".to_string())
        })?;
        let result = ops.capture(self);
        if self.ops.is_none() {
            self.ops = Some(ops);
        }
        result
    }

    /// Closes the capture backend (`ops->close(p_data)`) and clears `p_mouse`.
    pub fn close(&mut self) {
        let data = self.p_data.take();
        if let Some(mut ops) = self.ops.take() {
            ops.close(data);
        }
        self.p_mouse = None;
    }

    /// Centers the capture subscreen around `(x, y)` clamped within the full screen bounds.
    ///
    /// Mirrors `FollowMouse( demux_sys_t *, int, int )`.
    pub fn follow_mouse(&mut self, x: i32, y: i32) {
        follow_mouse(self, x, y);
    }

    /// Validates and normalizes `i_top`, `i_left`, `i_width`, and `i_height`
    /// against the initialized full-screen dimensions in `fmt.video`.
    pub fn configure_subscreen(&mut self) -> VlcResult<()> {
        let screen_w = self.fmt.video.width;
        let screen_h = self.fmt.video.height;

        if self.i_left >= screen_w || self.i_top >= screen_h {
            return Err(VlcError::InvalidArg(
                "subscreen left/top out of range".to_string(),
            ));
        }

        if self.i_width == 0 {
            self.i_width = screen_w - self.i_left;
        }
        if self.i_height == 0 {
            self.i_height = screen_h - self.i_top;
        }

        let end_x = self.i_left.checked_add(self.i_width);
        let end_y = self.i_top.checked_add(self.i_height);
        if end_x.is_none_or(|x| x > screen_w) || end_y.is_none_or(|y| y > screen_h) {
            return Err(VlcError::InvalidArg(
                "subscreen region overflows the screen".to_string(),
            ));
        }

        self.i_screen_width = screen_w;
        self.i_screen_height = screen_h;
        self.fmt.video.width = self.i_width;
        self.fmt.video.visible_width = self.i_width;
        self.fmt.video.height = self.i_height;
        self.fmt.video.visible_height = self.i_height;
        Ok(())
    }

    /// Downcasts the opaque `p_data` payload to a concrete type.
    pub fn data_ref<T: Any + Send>(&self) -> Option<&T> {
        self.p_data.as_deref()?.downcast_ref::<T>()
    }

    /// Mutably downcasts the opaque `p_data` payload to a concrete type.
    pub fn data_mut<T: Any + Send>(&mut self) -> Option<&mut T> {
        self.p_data.as_deref_mut()?.downcast_mut::<T>()
    }
}

impl Drop for DemuxSys {
    fn drop(&mut self) {
        self.close();
    }
}

/// Centers `sys`'s subscreen region around pointer coordinates `(x, y)`,
/// clamping to `[0, i_screen_width - i_width]` and `[0, i_screen_height - i_height]`.
///
/// Direct pure-Rust counterpart to `void FollowMouse( demux_sys_t *, int, int );`.
pub fn follow_mouse(sys: &mut DemuxSys, x: i32, y: i32) {
    let half_w = (sys.i_width / 2) as i64;
    let clamped_x = (i64::from(x) - half_w).max(0) as u64;
    let max_left = u64::from(sys.i_screen_width.saturating_sub(sys.i_width));
    sys.i_left = clamped_x.min(max_left) as u32;

    let half_h = (sys.i_height / 2) as i64;
    let clamped_y = (i64::from(y) - half_h).max(0) as u64;
    let max_top = u64::from(sys.i_screen_height.saturating_sub(sys.i_height));
    sys.i_top = clamped_y.min(max_top) as u32;
}

/// Computes the per-frame tick increment (`vlc_tick_rate_duration(f_fps)`) in `VlcTick`.
pub fn tick_duration_from_fps(fps: f32) -> VlcTick {
    if !fps.is_finite() || fps <= 0.0 {
        return VLC_TICK_INVALID;
    }
    let ticks = (CLOCK_FREQ as f64) / f64::from(fps);
    if ticks >= 1.0 {
        ticks.round() as VlcTick
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct MockBackend {
        closed: Arc<AtomicBool>,
    }

    struct MockData {
        counter: u32,
    }

    impl ScreenCaptureOperations for MockBackend {
        fn capture(&mut self, sys: &mut DemuxSys) -> VlcResult<Option<VlcFrame>> {
            let data = sys
                .data_mut::<MockData>()
                .ok_or_else(|| VlcError::Generic("missing mock data".to_string()))?;
            data.counter += 1;
            let mut frame = VlcFrame::new(vec![0xAA; 4]);
            frame.pts = VLC_TICK_0 + i64::from(data.counter) * sys.i_incr;
            Ok(Some(frame))
        }

        fn close(&mut self, _data: Option<Box<dyn Any + Send>>) {
            self.closed.store(true, Ordering::SeqCst);
        }
    }

    #[test]
    fn follow_mouse_centers_and_clamps_to_screen_bounds() {
        let mut sys = DemuxSys::new(5.0);
        sys.i_screen_width = 1920;
        sys.i_screen_height = 1080;
        sys.i_width = 640;
        sys.i_height = 480;

        follow_mouse(&mut sys, 960, 540);
        assert_eq!(sys.i_left, 640);
        assert_eq!(sys.i_top, 300);

        // Near top-left origin clamps to 0.
        follow_mouse(&mut sys, 10, 20);
        assert_eq!(sys.i_left, 0);
        assert_eq!(sys.i_top, 0);

        // Near bottom-right corner clamps to screen_dim - region_dim.
        follow_mouse(&mut sys, 5000, 5000);
        assert_eq!(sys.i_left, 1920 - 640);
        assert_eq!(sys.i_top, 1080 - 480);
    }

    #[test]
    fn configure_subscreen_validates_and_defaults_dimensions() {
        let mut sys = DemuxSys::new(10.0);
        sys.fmt = ScreenEsFormat::new_video(VlcFourcc::from_bytes(*b"RV32"), 1280, 720);
        sys.i_left = 280;
        sys.i_top = 120;
        sys.i_width = 0;
        sys.i_height = 0;

        sys.configure_subscreen().expect("valid subscreen");
        assert_eq!(sys.i_screen_width, 1280);
        assert_eq!(sys.i_screen_height, 720);
        assert_eq!(sys.i_width, 1000);
        assert_eq!(sys.i_height, 600);
        assert_eq!(sys.fmt.video.visible_width, 1000);
        assert_eq!(sys.fmt.video.visible_height, 600);

        let mut overflow = DemuxSys::new(10.0);
        overflow.fmt = ScreenEsFormat::new_video(VlcFourcc::from_bytes(*b"RV32"), 800, 600);
        overflow.i_left = 500;
        overflow.i_width = 400;
        overflow.i_height = 200;
        assert!(matches!(
            overflow.configure_subscreen(),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn capture_and_close_dispatch_operations_cleanly() {
        let closed = Arc::new(AtomicBool::new(false));
        let mut sys = DemuxSys::new(25.0);
        assert_eq!(sys.i_incr, 40_000);

        sys.p_data = Some(Box::new(MockData { counter: 0 }));
        sys.ops = Some(Box::new(MockBackend {
            closed: Arc::clone(&closed),
        }));

        let frame = sys.capture().expect("capture ok").expect("frame produced");
        assert_eq!(frame.data, vec![0xAA; 4]);
        assert_eq!(frame.pts, VLC_TICK_0 + 40_000);
        assert_eq!(sys.data_ref::<MockData>().map(|d| d.counter), Some(1));

        sys.close();
        assert!(closed.load(Ordering::SeqCst));
        assert!(sys.ops.is_none());
        assert!(sys.p_data.is_none());
    }

    #[test]
    fn tick_duration_handles_invalid_and_valid_fps() {
        assert_eq!(tick_duration_from_fps(0.0), VLC_TICK_INVALID);
        assert_eq!(tick_duration_from_fps(-5.0), VLC_TICK_INVALID);
        assert_eq!(tick_duration_from_fps(f32::NAN), VLC_TICK_INVALID);
        assert_eq!(tick_duration_from_fps(5.0), vlc_tick_from_ms(200));
        assert_eq!(tick_duration_from_fps(1.0), CLOCK_FREQ);
    }
}
