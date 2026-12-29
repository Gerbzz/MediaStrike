//! Pure-Rust port of `videolan/vlc` `src/video_output/video_window.h`.
//!
//! Window management interface for VLC video output (`vout_display_window_*` and
//! `vout_display_ResizeWindow`).
//!
//! Upstream provenance:
//! - Original file: `src/video_output/video_window.h`
//! - Copyright © 2014 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Window alignment constant: centered (`VLC_VIDEO_ALIGN_CENTER`).
pub const VLC_VIDEO_ALIGN_CENTER: i8 = 0;
/// Window alignment constant: left (`VLC_VIDEO_ALIGN_LEFT`).
pub const VLC_VIDEO_ALIGN_LEFT: i8 = 1;
/// Window alignment constant: right (`VLC_VIDEO_ALIGN_RIGHT`).
pub const VLC_VIDEO_ALIGN_RIGHT: i8 = 2;
/// Window alignment constant: top (`VLC_VIDEO_ALIGN_TOP`).
pub const VLC_VIDEO_ALIGN_TOP: i8 = 1;
/// Window alignment constant: bottom (`VLC_VIDEO_ALIGN_BOTTOM`).
pub const VLC_VIDEO_ALIGN_BOTTOM: i8 = 2;

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    LeftTop,
    LeftBottom,
    RightTop,
    RightBottom,
}

impl VideoOrientation {
    /// Returns `true` when width and height are swapped by the orientation
    /// (`ORIENT_IS_SWAP` in upstream VLC).
    pub const fn is_swap(self) -> bool {
        matches!(
            self,
            Self::LeftTop | Self::LeftBottom | Self::RightTop | Self::RightBottom
        )
    }
}

/// Video pixel/display format subset used for window sizing (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub orientation: VideoOrientation,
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
            sar_num: 1,
            sar_den: 1,
            orientation: VideoOrientation::TopLeft,
        }
    }
}

/// Video crop mode (`enum vout_crop_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VoutCropMode {
    #[default]
    None,
    Ratio,
    Window,
    Border,
}

/// Video crop specification (`struct vout_crop` forward-declared in `video_window.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VoutCrop {
    #[default]
    None,
    Ratio(VlcRational),
    Window {
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    },
    Border {
        left: u32,
        right: u32,
        top: u32,
        bottom: u32,
    },
}

impl VoutCrop {
    /// Returns the active [`VoutCropMode`] corresponding to this crop value.
    pub const fn mode(&self) -> VoutCropMode {
        match self {
            Self::None => VoutCropMode::None,
            Self::Ratio(_) => VoutCropMode::Ratio,
            Self::Window { .. } => VoutCropMode::Window,
            Self::Border { .. } => VoutCropMode::Border,
        }
    }
}

/// Video alignment within the display (`vlc_video_align_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcVideoAlign {
    pub horizontal: i8,
    pub vertical: i8,
}

/// Automatic video scaling/fitting mode (`enum vlc_video_fitting`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVideoFitting {
    None,
    #[default]
    Smaller,
    Larger,
    Width,
    Height,
}

/// Subpicture placement area (`enum vlc_subpicture_area`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcSubpictureArea {
    #[default]
    Video,
    Window,
    VideoCrop,
}

/// Display placement and zoom configuration (`struct vout_display_placement`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VoutDisplayPlacement {
    pub width: u32,
    pub height: u32,
    pub sar: VlcRational,
    pub align: VlcVideoAlign,
    pub fitting: VlcVideoFitting,
    pub zoom: VlcRational,
    pub full_fill: VlcSubpictureArea,
}

impl Default for VoutDisplayPlacement {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            sar: VlcRational::new(1, 1),
            align: VlcVideoAlign::default(),
            fitting: VlcVideoFitting::Smaller,
            zoom: VlcRational::new(1, 1),
            full_fill: VlcSubpictureArea::Video,
        }
    }
}

/// Mouse button indices (`enum vlc_mouse_button`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VlcMouseButton {
    Left = 0,
    Center = 1,
    Right = 2,
    WheelUp = 3,
    WheelDown = 4,
    WheelLeft = 5,
    WheelRight = 6,
}

/// Mouse state (`vlc_mouse_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMouse {
    pub i_x: i32,
    pub i_y: i32,
    pub i_pressed: u32,
    pub b_double_click: bool,
}

impl VlcMouse {
    /// Marks `button` as pressed in the bitmask.
    pub fn set_pressed(&mut self, button: VlcMouseButton) {
        self.i_pressed |= 1 << (button as u32);
    }

    /// Clears `button` from the pressed bitmask.
    pub fn set_released(&mut self, button: VlcMouseButton) {
        self.i_pressed &= !(1 << (button as u32));
    }

    /// Checks whether `button` is currently pressed.
    pub const fn is_pressed(&self, button: VlcMouseButton) -> bool {
        (self.i_pressed & (1 << (button as u32))) != 0
    }
}

/// Mouse event callback (`vlc_mouse_event` in C).
///
/// In C, `vlc_mouse_event` takes `(const vlc_mouse_t *mouse, void *user_data)`
/// where `mouse == NULL` signals invalidation when replacing or detaching the
/// handler. In safe Rust, state is captured by the closure and `Option<&VlcMouse>`
/// represents the nullable pointer (`None` on invalidation).
pub type VlcMouseEvent = Box<dyn FnMut(Option<&VlcMouse>) + Send>;

/// Window state (`enum vlc_window_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowState {
    #[default]
    Normal = 0,
    Above = 1,
    Below = 2,
}

/// Video output thread context passed to [`vout_display_window_New`] (`vout_thread_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VoutThread {
    pub window_module_list: String,
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub video_x: i32,
    pub video_y: i32,
    pub window_state: VlcWindowState,
    pub window_fullscreen: bool,
    pub window_fullscreen_output: String,
    pub active_windows: usize,
}

impl Default for VoutThread {
    fn default() -> Self {
        Self {
            window_module_list: String::new(),
            is_fullscreen: false,
            is_decorated: true,
            video_x: 0,
            video_y: 0,
            window_state: VlcWindowState::Normal,
            window_fullscreen: false,
            window_fullscreen_output: String::new(),
            active_windows: 0,
        }
    }
}

/// Managed video output window (`vlc_window_t`).
pub struct VlcWindow {
    pub module_list: String,
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub x: i32,
    pub y: i32,
    pub format: VideoFormat,
    pub display: VoutDisplayPlacement,
    pub requested_width: u32,
    pub requested_height: u32,
    pub mouse_window: VlcMouse,
    pub mouse_video: VlcMouse,
    pub mouse_last_left_press: VlcTick,
    mouse_handler: Option<VlcMouseEvent>,
    vout_shared: Option<Arc<Mutex<VoutThread>>>,
    resize_count: u64,
}

impl VlcWindow {
    /// Returns the number of [`vout_display_ResizeWindow`] calls processed.
    pub const fn resize_count(&self) -> u64 {
        self.resize_count
    }

    /// Returns `true` if a mouse event handler is currently registered.
    pub fn has_mouse_handler(&self) -> bool {
        self.mouse_handler.is_some()
    }

    /// Dispatches a mouse state update to the currently registered handler, if any.
    pub fn dispatch_mouse_event(&mut self, mouse: &VlcMouse) {
        self.mouse_video = *mouse;
        if let Some(handler) = self.mouse_handler.as_mut() {
            handler(Some(mouse));
        }
    }
}

/// C-compatible type aliases matching `src/video_output/video_window.h`.
pub type vlc_window_t = VlcWindow;
pub type vout_thread_t = VoutThread;
pub type video_format_t = VideoFormat;
pub type vlc_rational_t = VlcRational;
pub type vout_crop = VoutCrop;
pub type vout_display_placement = VoutDisplayPlacement;
pub type vlc_mouse_t = VlcMouse;
pub type vlc_mouse_event = VlcMouseEvent;

/// Reduces `(num, den)` by their greatest common divisor (`vlc_ureduce`).
pub fn vlc_ureduce(num: u32, den: u32, max: u32) -> VlcRational {
    if num == 0 && den == 0 {
        return VlcRational::new(0, 0);
    }
    if num == 0 {
        return VlcRational::new(0, 1);
    }
    if den == 0 {
        return VlcRational::new(1, 0);
    }

    let mut a = num;
    let mut b = den;
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }

    let mut r_num = num / a;
    let mut r_den = den / a;

    if max > 0 && (r_num > max || r_den > max) {
        if r_num > r_den {
            r_den = ((r_den as u64 * max as u64) / r_num as u64) as u32;
            r_num = max;
        } else {
            r_num = ((r_num as u64 * max as u64) / r_den as u64) as u32;
            r_den = max;
        }
    }

    VlcRational::new(r_num, r_den)
}

/// Computes the target window pixel dimensions from `original`, `dar`, `crop`, and `dp`
/// (equivalent to `vout_display_SizeWindow` in upstream `video_window.c`).
pub fn vout_display_compute_window_size(
    original: &VideoFormat,
    dar: &VlcRational,
    crop: &VoutCrop,
    dp: &VoutDisplayPlacement,
) -> VlcResult<(u32, u32)> {
    let mut w = original.visible_width as u64;
    let mut h = original.visible_height as u64;
    let mut sar_num = original.sar_num;
    let mut sar_den = original.sar_den;

    if dar.num > 0 && dar.den > 0 {
        if w == 0 || h == 0 {
            return Err(VlcError::InvalidArg(
                "visible video dimensions must be non-zero when DAR is specified".to_string(),
            ));
        }
        let num = (dar.num as u64)
            .checked_mul(h)
            .ok_or_else(|| VlcError::InvalidArg("DAR numerator overflow".to_string()))?;
        let den = (dar.den as u64)
            .checked_mul(w)
            .ok_or_else(|| VlcError::InvalidArg("DAR denominator overflow".to_string()))?;
        let reduced = vlc_ureduce(
            u32::try_from(num).unwrap_or(u32::MAX),
            u32::try_from(den).unwrap_or(u32::MAX),
            0,
        );
        sar_num = reduced.num;
        sar_den = reduced.den;
    }

    match *crop {
        VoutCrop::None => {}
        VoutCrop::Ratio(ratio) => {
            if ratio.num == 0 || ratio.den == 0 {
                return Err(VlcError::InvalidArg(
                    "crop ratio numerator and denominator must be non-zero".to_string(),
                ));
            }
            let num = ratio.num as u64;
            let den = ratio.den as u64;
            if w * den > h * num {
                w = (h * num) / den;
            } else {
                h = (w * den) / num;
            }
        }
        VoutCrop::Window { width, height, .. } => {
            w = width as u64;
            h = height as u64;
        }
        VoutCrop::Border {
            left,
            right,
            top,
            bottom,
        } => {
            w = right.saturating_sub(left) as u64;
            h = bottom.saturating_sub(top) as u64;
        }
    }

    let mut out_w = dp.width as u64;
    let mut out_h = dp.height as u64;

    // If both width and height are forced, keep them as is.
    if out_w != 0 && out_h != 0 {
        return Ok((out_w as u32, out_h as u32));
    }

    if sar_num == 0 || sar_den == 0 {
        return Err(VlcError::InvalidArg(
            "sample aspect ratio must be non-zero".to_string(),
        ));
    }

    w = (w * sar_num as u64) / sar_den as u64;

    if original.orientation.is_swap() {
        std::mem::swap(&mut w, &mut h);
    }

    if dp.sar.num > 0 && dp.sar.den > 0 {
        w = (w * dp.sar.den as u64) / dp.sar.num as u64;
    }

    // If width is forced, adjust height according to the aspect ratio.
    if out_w != 0 {
        if w == 0 {
            return Err(VlcError::InvalidArg(
                "computed video width is zero".to_string(),
            ));
        }
        out_h = (out_w * h) / w;
        return Ok((out_w as u32, out_h as u32));
    }

    // If height is forced, adjust width according to the aspect ratio.
    if out_h != 0 {
        if h == 0 {
            return Err(VlcError::InvalidArg(
                "computed video height is zero".to_string(),
            ));
        }
        out_w = (out_h * w) / h;
        return Ok((out_w as u32, out_h as u32));
    }

    if dp.zoom.den == 0 {
        return Err(VlcError::InvalidArg(
            "display placement zoom denominator must be non-zero".to_string(),
        ));
    }

    out_w = (w * dp.zoom.num as u64) / dp.zoom.den as u64;
    out_h = (h * dp.zoom.num as u64) / dp.zoom.den as u64;
    Ok((out_w as u32, out_h as u32))
}

/// Creates a video window, initially without any attached display
/// (`vout_display_window_New` in `src/video_output/video_window.h`).
pub fn vout_display_window_New(vout: &mut VoutThread) -> VlcResult<Box<VlcWindow>> {
    vout.window_state = VlcWindowState::Normal;
    vout.window_fullscreen = vout.is_fullscreen;
    vout.window_fullscreen_output.clear();
    vout.active_windows = vout.active_windows.saturating_add(1);

    let shared = Arc::new(Mutex::new(vout.clone()));

    Ok(Box::new(VlcWindow {
        module_list: vout.window_module_list.clone(),
        is_fullscreen: vout.is_fullscreen,
        is_decorated: vout.is_decorated,
        x: vout.video_x,
        y: vout.video_y,
        format: VideoFormat::default(),
        display: VoutDisplayPlacement {
            width: 0,
            height: 0,
            ..VoutDisplayPlacement::default()
        },
        requested_width: 0,
        requested_height: 0,
        mouse_window: VlcMouse::default(),
        mouse_video: VlcMouse::default(),
        mouse_last_left_press: VLC_TICK_INVALID,
        mouse_handler: None,
        vout_shared: Some(shared),
        resize_count: 0,
    }))
}

/// Destroys a video window (`vout_display_window_Delete` in `src/video_output/video_window.h`).
///
/// Any active mouse handler is notified with `None` before the window is dropped.
pub fn vout_display_window_Delete(mut window: Box<VlcWindow>) {
    if let Some(mut handler) = window.mouse_handler.take() {
        handler(None);
    }
    if let Some(shared) = window.vout_shared.take() {
        if let Ok(mut guard) = shared.lock() {
            guard.active_windows = guard.active_windows.saturating_sub(1);
        }
    }
}

/// Updates the stored display/format configuration and computes/requests the new window size
/// (`vout_display_ResizeWindow` in `src/video_output/video_window.h`).
pub fn vout_display_ResizeWindow(
    window: &mut VlcWindow,
    original: &VideoFormat,
    dar: &VlcRational,
    crop: &VoutCrop,
    dp: &VoutDisplayPlacement,
) -> VlcResult<(u32, u32)> {
    let prev_width = window.display.width;
    let prev_height = window.display.height;
    window.format = *original;
    window.display = *dp;
    window.display.width = prev_width;
    window.display.height = prev_height;

    let (width, height) = vout_display_compute_window_size(original, dar, crop, dp)?;
    window.requested_width = width;
    window.requested_height = height;
    window.resize_count = window.resize_count.saturating_add(1);
    Ok((width, height))
}

/// Replaces or clears the window mouse event handler
/// (`vout_display_window_SetMouseHandler` in `src/video_output/video_window.h`).
///
/// If a previous handler was installed, it is called once with `None` to invalidate
/// its state before installing `event`.
pub fn vout_display_window_SetMouseHandler(
    window: &mut VlcWindow,
    event: Option<VlcMouseEvent>,
) {
    if let Some(mut prev) = window.mouse_handler.take() {
        prev(None);
    }
    window.mouse_handler = event;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn window_new_and_delete_lifecycle() {
        let mut vout = VoutThread {
            window_module_list: "qt,any".to_string(),
            is_fullscreen: true,
            is_decorated: false,
            video_x: 100,
            video_y: 50,
            ..VoutThread::default()
        };

        let win = vout_display_window_New(&mut vout).expect("window creation succeeds");
        assert_eq!(win.module_list, "qt,any");
        assert!(win.is_fullscreen);
        assert!(!win.is_decorated);
        assert_eq!((win.x, win.y), (100, 50));
        assert_eq!(vout.active_windows, 1);

        vout_display_window_Delete(win);
    }

    #[test]
    fn resize_window_handles_sar_orientation_crop_and_zoom() {
        let mut vout = VoutThread::default();
        let mut win = vout_display_window_New(&mut vout).expect("window creation succeeds");

        let fmt = VideoFormat {
            visible_width: 1920,
            visible_height: 1080,
            sar_num: 1,
            sar_den: 1,
            orientation: VideoOrientation::TopLeft,
            ..VideoFormat::default()
        };
        let dar = VlcRational::new(0, 0);
        let dp = VoutDisplayPlacement {
            width: 0,
            height: 0,
            zoom: VlcRational::new(1, 2),
            ..VoutDisplayPlacement::default()
        };

        let size = vout_display_ResizeWindow(&mut win, &fmt, &dar, &VoutCrop::None, &dp)
            .expect("resize succeeds");
        assert_eq!(size, (960, 540));
        assert_eq!(win.resize_count(), 1);

        // Swapped orientation + forced width + 4:3 crop ratio
        let rotated_fmt = VideoFormat {
            orientation: VideoOrientation::LeftTop,
            ..fmt
        };
        let crop = VoutCrop::Ratio(VlcRational::new(4, 3));
        let forced_w_dp = VoutDisplayPlacement {
            width: 720,
            height: 0,
            ..VoutDisplayPlacement::default()
        };
        let rotated_size =
            vout_display_ResizeWindow(&mut win, &rotated_fmt, &dar, &crop, &forced_w_dp)
                .expect("rotated resize succeeds");
        // 1920x1080 cropped to 4:3 -> 1440x1080; swapped -> 1080x1440; width=720 -> height=960
        assert_eq!(rotated_size, (720, 960));
        assert_eq!(win.resize_count(), 2);

        vout_display_window_Delete(win);
    }

    #[test]
    fn resize_window_rejects_zero_zoom_denominator() {
        let mut vout = VoutThread::default();
        let mut win = vout_display_window_New(&mut vout).expect("window creation succeeds");
        let fmt = VideoFormat {
            visible_width: 640,
            visible_height: 480,
            ..VideoFormat::default()
        };
        let dp = VoutDisplayPlacement {
            zoom: VlcRational::new(1, 0),
            ..VoutDisplayPlacement::default()
        };

        let err = vout_display_ResizeWindow(
            &mut win,
            &fmt,
            &VlcRational::new(0, 0),
            &VoutCrop::None,
            &dp,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        vout_display_window_Delete(win);
    }

    #[test]
    fn mouse_handler_replacement_and_delete_invalidate_previous() {
        let mut vout = VoutThread::default();
        let mut win = vout_display_window_New(&mut vout).expect("window creation succeeds");

        let events = Arc::new(AtomicUsize::new(0));
        let invalidations = Arc::new(AtomicUsize::new(0));

        let ev_clone = Arc::clone(&events);
        let inv_clone = Arc::clone(&invalidations);
        vout_display_window_SetMouseHandler(
            &mut win,
            Some(Box::new(move |mouse| match mouse {
                Some(_) => {
                    ev_clone.fetch_add(1, Ordering::SeqCst);
                }
                None => {
                    inv_clone.fetch_add(1, Ordering::SeqCst);
                }
            })),
        );
        assert!(win.has_mouse_handler());

        let mut click = VlcMouse {
            i_x: 120,
            i_y: 80,
            ..VlcMouse::default()
        };
        click.set_pressed(VlcMouseButton::Left);
        assert!(click.is_pressed(VlcMouseButton::Left));
        win.dispatch_mouse_event(&click);
        assert_eq!(events.load(Ordering::SeqCst), 1);
        assert_eq!(invalidations.load(Ordering::SeqCst), 0);

        // Replacing handler must invalidate the old handler with None.
        let inv_clone2 = Arc::clone(&invalidations);
        vout_display_window_SetMouseHandler(
            &mut win,
            Some(Box::new(move |mouse| {
                if mouse.is_none() {
                    inv_clone2.fetch_add(1, Ordering::SeqCst);
                }
            })),
        );
        assert_eq!(invalidations.load(Ordering::SeqCst), 1);

        // Deleting the window must invalidate the active handler as well.
        vout_display_window_Delete(win);
        assert_eq!(invalidations.load(Ordering::SeqCst), 2);
    }
}
