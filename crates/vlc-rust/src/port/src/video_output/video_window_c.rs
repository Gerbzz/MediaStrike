//! Pure-Rust port of `videolan/vlc` `src/video_output/video_window.c`
//! ("vout-specific window management").
//!
//! Upstream provenance:
//! - `videolan/vlc`: `src/video_output/video_window.c` (and `src/video_output/video_window.h`)
//! - Copyright © 2014-2021 Rémi Denis-Courmont
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (`LGPL-2.1-or-later`) / GNU General Public License v2.0 or later
//!   (`GPL-2.0-or-later`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Double-click interval (`DOUBLE_CLICK_TIME = VLC_TICK_FROM_MS(300)`).
pub const DOUBLE_CLICK_TIME: VlcTick = vlc_tick_from_ms(300);

/// Sentinel minimum tick (`VLC_TICK_MIN = INT64_MIN`).
pub const VLC_TICK_MIN: VlcTick = i64::MIN;

/// Mouse button indices matching `enum vlc_mouse_button` (`include/vlc_mouse.h`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMouseButton {
    Left = 0,
    Center = 1,
    Right = 2,
    WheelUp = 3,
    WheelDown = 4,
    WheelLeft = 5,
    WheelRight = 6,
}

pub const MOUSE_BUTTON_LEFT: i32 = VlcMouseButton::Left as i32;
pub const MOUSE_BUTTON_CENTER: i32 = VlcMouseButton::Center as i32;
pub const MOUSE_BUTTON_RIGHT: i32 = VlcMouseButton::Right as i32;
pub const MOUSE_BUTTON_WHEEL_UP: i32 = VlcMouseButton::WheelUp as i32;
pub const MOUSE_BUTTON_WHEEL_DOWN: i32 = VlcMouseButton::WheelDown as i32;
pub const MOUSE_BUTTON_WHEEL_LEFT: i32 = VlcMouseButton::WheelLeft as i32;
pub const MOUSE_BUTTON_WHEEL_RIGHT: i32 = VlcMouseButton::WheelRight as i32;
pub const MOUSE_BUTTON_MAX: i32 = 7;

/// Window stacking state matching `enum vlc_window_state` (`include/vlc_window.h`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowState {
    #[default]
    Normal = 0,
    Above = 1,
    Below = 2,
}

pub const VLC_WINDOW_STATE_NAMES: [&str; 3] = ["normal", "above", "below"];

impl VlcWindowState {
    pub const fn as_str(self) -> &'static str {
        VLC_WINDOW_STATE_NAMES[self as usize]
    }
}

impl TryFrom<u32> for VlcWindowState {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Normal),
            1 => Ok(Self::Above),
            2 => Ok(Self::Below),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid window state: {value}"
            ))),
        }
    }
}

/// Window mouse event types matching `enum vlc_window_mouse_event_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowMouseEventType {
    Moved,
    Pressed,
    Released,
    DoubleClick,
}

/// Window pointer input event matching `vlc_window_mouse_event_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcWindowMouseEvent {
    pub event_type: VlcWindowMouseEventType,
    pub x: i32,
    pub y: i32,
    pub button_mask: i32,
}

/// Pointer state matching `vlc_mouse_t` (`include/vlc_mouse.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMouse {
    pub i_x: i32,
    pub i_y: i32,
    pub i_pressed: i32,
    pub b_double_click: bool,
}

impl VlcMouse {
    pub const fn new() -> Self {
        Self {
            i_x: 0,
            i_y: 0,
            i_pressed: 0,
            b_double_click: false,
        }
    }

    pub fn init(&mut self) {
        *self = Self::new();
    }

    pub fn set_pressed(&mut self, button: i32) {
        if let Some(bit) = button_bit(button) {
            self.i_pressed |= bit;
        }
    }

    pub fn set_released(&mut self, button: i32) {
        if let Some(bit) = button_bit(button) {
            self.i_pressed &= !bit;
        }
    }

    pub fn set_position(&mut self, x: i32, y: i32) {
        self.i_x = x;
        self.i_y = y;
    }

    pub fn is_pressed(&self, button: i32) -> bool {
        button_bit(button).is_some_and(|bit| (self.i_pressed & bit) != 0)
    }

    pub fn is_left_pressed(&self) -> bool {
        self.is_pressed(MOUSE_BUTTON_LEFT)
    }

    pub fn has_moved(&self, other: &Self) -> bool {
        self.i_x != other.i_x || self.i_y != other.i_y
    }

    pub fn has_button(&self, other: &Self) -> bool {
        self.i_pressed != other.i_pressed
    }

    pub fn has_changed(&self, other: &Self) -> bool {
        self.has_moved(other) || self.has_button(other)
    }
}

const fn button_bit(button: i32) -> Option<i32> {
    if button >= 0 && button < 31 {
        Some(1i32 << (button as u32))
    } else {
        None
    }
}

/// Video orientation matching `video_orientation_t` (`include/vlc_es.h`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    LeftBottom = 5,
    RightTop = 6,
    RightBottom = 7,
}

impl VideoOrientation {
    /// Mirrors `ORIENT_IS_SWAP(orient)`.
    pub const fn is_swap(self) -> bool {
        ((self as u32) & 4) != 0
    }
}

/// Video format description (`video_format_t`) fields used by window sizing and
/// coordinate translation.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub orientation: VideoOrientation,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self::init(VlcFourcc::default())
    }
}

impl VideoFormat {
    /// Mirrors `video_format_Init`.
    pub const fn init(chroma: VlcFourcc) -> Self {
        Self {
            i_chroma: chroma,
            i_width: 0,
            i_height: 0,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: 0,
            i_visible_height: 0,
            i_sar_num: 1,
            i_sar_den: 1,
            orientation: VideoOrientation::TopLeft,
        }
    }

    /// Mirrors `video_format_Clean`.
    pub fn clean(&mut self) {
        *self = Self::init(VlcFourcc::default());
    }
}

/// Video alignment within the display (`vlc_video_align_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcVideoAlign {
    pub horizontal: i8,
    pub vertical: i8,
}

/// Automatic scaling/fitting mode (`enum vlc_video_fitting`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVideoFitting {
    #[default]
    None,
    Smaller,
    Larger,
    Width,
    Height,
}

/// Subpicture placement area (`enum vlc_subpicture_area`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcSubpictureArea {
    #[default]
    Video = 0,
    Window = 1,
    VideoCrop = 2,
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
            fitting: VlcVideoFitting::None,
            zoom: VlcRational::new(1, 1),
            full_fill: VlcSubpictureArea::Video,
        }
    }
}

/// Crop mode (`enum vout_crop_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VoutCropMode {
    #[default]
    None,
    Ratio,
    Window,
    Border,
}

/// Crop configuration (`struct vout_crop`).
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
    pub const fn mode(&self) -> VoutCropMode {
        match self {
            Self::None => VoutCropMode::None,
            Self::Ratio(_) => VoutCropMode::Ratio,
            Self::Window { .. } => VoutCropMode::Window,
            Self::Border { .. } => VoutCropMode::Border,
        }
    }
}

/// ICC color profile payload (`vlc_icc_profile_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcIccProfile {
    pub data: Vec<u8>,
}

impl VlcIccProfile {
    pub fn size(&self) -> usize {
        self.data.len()
    }
}

/// Window initial configuration (`vlc_window_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Default for VlcWindowCfg {
    fn default() -> Self {
        Self {
            is_fullscreen: false,
            is_decorated: true,
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        }
    }
}

/// Window capability metadata (`vlc_window_t::info`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowInfo {
    pub has_double_click: bool,
}

/// Acknowledgement callback invoked after resize notification completes.
pub type WindowAckCallback = Box<dyn FnOnce(u32, u32) + Send>;

/// Mouse event callback registered via `vout_display_window_set_mouse_handler`.
/// Passed `None` when the handler is invalidated/replaced, or `Some(&VlcMouse)`
/// for translated video coordinates.
pub type MouseEventCallback = Box<dyn FnMut(Option<&VlcMouse>) + Send>;

/// Fraction reduction matching `vlc_ureduce` (`src/extras/libc.c`).
///
/// Reduces `nom / den` such that both numerator and denominator fit within
/// `max` (defaulting to `u32::MAX` when `max == 0 || max > u32::MAX as u64`),
/// returning `(reduced_nom, reduced_den, is_exact)`.
pub fn vlc_ureduce(mut nom: u64, mut den: u64, mut max: u64) -> (u32, u32, bool) {
    if den == 0 {
        return (0, 1, true);
    }

    let mut gcd = nom;
    let mut b = den;
    while b != 0 {
        let r = gcd % b;
        gcd = b;
        b = r;
    }
    nom /= gcd;
    den /= gcd;

    let mut exact = true;
    let u32_max = u32::MAX as u64;
    if max == 0 || max > u32_max {
        max = u32_max;
    }

    if nom > max || den > max {
        let mut a0_num = 0u64;
        let mut a0_den = 1u64;
        let mut a1_num = 1u64;
        let mut a1_den = 0u64;
        exact = false;

        loop {
            let x = nom / den;
            if x > max {
                break;
            }
            let Some(prod_n) = x.checked_mul(a1_num) else {
                break;
            };
            let Some(a2n) = prod_n.checked_add(a0_num) else {
                break;
            };
            let Some(prod_d) = x.checked_mul(a1_den) else {
                break;
            };
            let Some(a2d) = prod_d.checked_add(a0_den) else {
                break;
            };

            if a2n > max || a2d > max {
                break;
            }

            nom %= den;
            a0_num = a1_num;
            a0_den = a1_den;
            a1_num = a2n;
            a1_den = a2d;
            if nom == 0 {
                break;
            }
            std::mem::swap(&mut nom, &mut den);
        }

        nom = a1_num;
        den = a1_den;

        if den == 0 {
            nom = max;
            den = 1;
        }
    }

    (nom as u32, den as u32, exact)
}

/// Computes the requested window pixel size `(width, height)` for a video
/// format, display aspect ratio override, crop specification, and display
/// placement.
///
/// Mirrors `vout_display_SizeWindow` in `src/video_output/video_window.c`.
pub fn vout_display_size_window(
    original: &VideoFormat,
    dar: VlcRational,
    crop: &VoutCrop,
    dp: &VoutDisplayPlacement,
) -> VlcResult<(u32, u32)> {
    let mut w = original.i_visible_width;
    let mut h = original.i_visible_height;
    let mut sar_num = original.i_sar_num;
    let mut sar_den = original.i_sar_den;

    if dar.num > 0 && dar.den > 0 {
        let num = (dar.num as u64).saturating_mul(h as u64);
        let den = (dar.den as u64).saturating_mul(w as u64);
        let (r_num, r_den, _) = vlc_ureduce(num, den, 0);
        sar_num = r_num;
        sar_den = r_den;
    }

    match *crop {
        VoutCrop::None => {}
        VoutCrop::Ratio(ratio) => {
            if ratio.num == 0 || ratio.den == 0 {
                return Err(VlcError::InvalidArg(
                    "crop ratio must have non-zero numerator and denominator".to_string(),
                ));
            }
            let num = ratio.num as u64;
            let den = ratio.den as u64;
            if (w as u64).saturating_mul(den) > (h as u64).saturating_mul(num) {
                w = ((h as u64).saturating_mul(num) / den) as u32;
            } else {
                h = ((w as u64).saturating_mul(den) / num) as u32;
            }
        }
        VoutCrop::Window { width, height, .. } => {
            w = width;
            h = height;
        }
        VoutCrop::Border {
            left,
            right,
            top,
            bottom,
        } => {
            w = right.saturating_sub(left);
            h = bottom.saturating_sub(top);
        }
    }

    let mut width = dp.width;
    let mut height = dp.height;

    // If both width and height are forced, keep them as is.
    if width != 0 && height != 0 {
        return Ok((width, height));
    }

    // Compute intended video resolution from source.
    if sar_num == 0 || sar_den == 0 {
        return Err(VlcError::InvalidArg(
            "source SAR numerator and denominator must be positive".to_string(),
        ));
    }
    w = ((w as u64).saturating_mul(sar_num as u64) / (sar_den as u64)) as u32;

    // Adjust video size for orientation and pixel A/R.
    if original.orientation.is_swap() {
        std::mem::swap(&mut w, &mut h);
    }

    if dp.sar.num > 0 && dp.sar.den > 0 {
        w = ((w as u64).saturating_mul(dp.sar.den as u64) / (dp.sar.num as u64)) as u32;
    }

    // If width is forced, adjust height according to the aspect ratio.
    if width != 0 {
        if w == 0 {
            return Err(VlcError::InvalidArg(
                "computed video width is zero when computing forced-width height".to_string(),
            ));
        }
        height = ((width as u64).saturating_mul(h as u64) / (w as u64)) as u32;
        return Ok((width, height));
    }

    // If height is forced, adjust width according to the aspect ratio.
    if height != 0 {
        if h == 0 {
            return Err(VlcError::InvalidArg(
                "computed video height is zero when computing forced-height width".to_string(),
            ));
        }
        width = ((height as u64).saturating_mul(w as u64) / (h as u64)) as u32;
        return Ok((width, height));
    }

    // If neither width nor height are forced, use the requested zoom.
    if dp.zoom.den == 0 {
        return Err(VlcError::InvalidArg(
            "display zoom denominator must be positive".to_string(),
        ));
    }
    width = ((w as u64).saturating_mul(dp.zoom.num as u64) / (dp.zoom.den as u64)) as u32;
    height = ((h as u64).saturating_mul(dp.zoom.num as u64) / (dp.zoom.den as u64)) as u32;
    Ok((width, height))
}

/// Host abstraction for `vout_thread_t` and `vlc_window_t` interactions invoked
/// by `video_window.c`.
pub trait VoutWindowHost: Send {
    fn var_create(&mut self, name: &str, default: VlcValue);
    fn var_destroy(&mut self, name: &str);
    fn var_set(&mut self, name: &str, value: VlcValue);
    fn var_get(&self, name: &str) -> Option<&VlcValue>;
    fn var_toggle_bool(&mut self, name: &str) -> bool;

    fn change_display_size(
        &mut self,
        width: u32,
        height: u32,
        ack: Option<WindowAckCallback>,
    );
    fn set_window_size(&mut self, width: u32, height: u32);
    fn filter_mouse(&mut self, mouse: &mut VlcMouse) -> bool;
    fn translate_coordinates(
        &self,
        x: &mut i32,
        y: &mut i32,
        fmt: &VideoFormat,
        dp: &VoutDisplayPlacement,
    );
    fn change_icc_profile(&mut self, profile: Option<VlcIccProfile>);
    fn log_debug(&mut self, msg: &str);
    fn log_error(&mut self, msg: &str);
}

/// Default self-contained in-memory host implementing `VoutWindowHost` for
/// standalone usage and testing.
#[derive(Debug, Default)]
pub struct DefaultVoutWindowHost {
    pub vars: HashMap<String, VlcValue>,
    pub inherited_window: Option<String>,
    pub initial_fullscreen: bool,
    pub initial_decorated: bool,
    pub initial_x: i32,
    pub initial_y: i32,
    pub window_created: bool,
    pub window_deleted: bool,
    pub last_requested_window_size: Option<(u32, u32)>,
    pub display_size_history: Vec<(u32, u32)>,
    pub icc_profile: Option<Option<VlcIccProfile>>,
    pub consume_mouse_in_filter: bool,
    pub debug_logs: Vec<String>,
    pub error_logs: Vec<String>,
}

impl DefaultVoutWindowHost {
    pub fn new() -> Self {
        Self {
            initial_decorated: true,
            ..Self::default()
        }
    }
}

impl VoutWindowHost for DefaultVoutWindowHost {
    fn var_create(&mut self, name: &str, default: VlcValue) {
        self.vars.insert(name.to_string(), default);
    }

    fn var_destroy(&mut self, name: &str) {
        self.vars.remove(name);
    }

    fn var_set(&mut self, name: &str, value: VlcValue) {
        self.vars.insert(name.to_string(), value);
    }

    fn var_get(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name)
    }

    fn var_toggle_bool(&mut self, name: &str) -> bool {
        let next = match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => !b,
            _ => true,
        };
        self.vars.insert(name.to_string(), VlcValue::Bool(next));
        next
    }

    fn change_display_size(
        &mut self,
        width: u32,
        height: u32,
        ack: Option<WindowAckCallback>,
    ) {
        self.display_size_history.push((width, height));
        if let Some(cb) = ack {
            cb(width, height);
        }
    }

    fn set_window_size(&mut self, width: u32, height: u32) {
        self.last_requested_window_size = Some((width, height));
    }

    fn filter_mouse(&mut self, _mouse: &mut VlcMouse) -> bool {
        self.consume_mouse_in_filter
    }

    fn translate_coordinates(
        &self,
        x: &mut i32,
        y: &mut i32,
        fmt: &VideoFormat,
        dp: &VoutDisplayPlacement,
    ) {
        // Linear scaling from window coordinates to visible video coordinates
        // when explicit display and visible video bounds are non-zero.
        if dp.width > 0 && dp.height > 0 && fmt.i_visible_width > 0 && fmt.i_visible_height > 0 {
            let scaled_x = ((*x as i64) * (fmt.i_visible_width as i64)) / (dp.width as i64);
            let scaled_y = ((*y as i64) * (fmt.i_visible_height as i64)) / (dp.height as i64);
            *x = (scaled_x as i32).saturating_add(fmt.i_x_offset as i32);
            *y = (scaled_y as i32).saturating_add(fmt.i_y_offset as i32);
        }
    }

    fn change_icc_profile(&mut self, profile: Option<VlcIccProfile>) {
        self.icc_profile = Some(profile);
    }

    fn log_debug(&mut self, msg: &str) {
        self.debug_logs.push(msg.to_string());
    }

    fn log_error(&mut self, msg: &str) {
        self.error_logs.push(msg.to_string());
    }
}

struct ProtectedState {
    format: VideoFormat,
    display: VoutDisplayPlacement,
    mouse_event: Option<MouseEventCallback>,
}

struct MouseState {
    window: VlcMouse,
    video: VlcMouse,
    last_left_press: VlcTick,
}

/// Safe Rust equivalent of `vout_display_window_t` together with its bound
/// `vlc_window_t` metadata and host interface.
pub struct VoutDisplayWindow<H: VoutWindowHost = DefaultVoutWindowHost> {
    pub info: VlcWindowInfo,
    pub cfg: VlcWindowCfg,
    pub modlist: Option<String>,
    lock: Mutex<ProtectedState>,
    mouse: MouseState,
    host: H,
}

impl<H: VoutWindowHost> VoutDisplayWindow<H> {
    /// Returns a shared reference to the underlying host.
    pub fn host(&self) -> &H {
        &self.host
    }

    /// Returns a mutable reference to the underlying host.
    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }

    /// Returns a snapshot of the current video format and display placement.
    pub fn state_snapshot(&self) -> VlcResult<(VideoFormat, VoutDisplayPlacement)> {
        let guard = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("window state mutex poisoned".to_string()))?;
        Ok((guard.format, guard.display))
    }

    /// Returns the current window-space and video-space mouse states.
    pub fn mouse_snapshot(&self) -> (VlcMouse, VlcMouse) {
        (self.mouse.window, self.mouse.video)
    }

    /// Mirrors `vout_display_window_ResizeNotify`.
    pub fn resize_notify(
        &mut self,
        width: u32,
        height: u32,
        ack: Option<WindowAckCallback>,
    ) -> VlcResult<()> {
        {
            let mut guard = self
                .lock
                .lock()
                .map_err(|_| VlcError::Generic("window state mutex poisoned".to_string()))?;
            guard.display.width = width;
            guard.display.height = height;
        }

        self.host
            .log_debug(&format!("resized to {width}x{height}"));
        self.host.change_display_size(width, height, ack);
        Ok(())
    }

    /// Mirrors `vout_display_window_CloseNotify`.
    pub fn close_notify(&mut self) {
        self.host.log_error("window closed");
    }

    /// Mirrors `vout_display_window_StateNotify`.
    pub fn state_notify(&mut self, window_state: u32) -> VlcResult<()> {
        let state = VlcWindowState::try_from(window_state)?;
        self.host
            .log_debug(&format!("window state changed: {}", state.as_str()));
        self.host
            .var_set("window-state", VlcValue::Int(window_state as i64));
        Ok(())
    }

    /// Mirrors `vout_display_window_FullscreenNotify`.
    pub fn fullscreen_notify(&mut self, id: Option<&str>) {
        match id {
            Some(output) => self
                .host
                .log_debug(&format!("window set to fullscreen on {output}")),
            None => self.host.log_debug("window set to fullscreen"),
        }
        self.host.var_set(
            "window-fullscreen-output",
            VlcValue::String(id.unwrap_or("").to_string()),
        );
        self.host
            .var_set("window-fullscreen", VlcValue::Bool(true));
    }

    /// Mirrors `vout_display_window_WindowingNotify`.
    pub fn windowing_notify(&mut self) {
        self.host.log_debug("window set windowed");
        self.host
            .var_set("window-fullscreen", VlcValue::Bool(false));
    }

    /// Mirrors `vout_display_window_MouseEvent` using the system monotonic
    /// tick clock.
    pub fn mouse_event(&mut self, ev: VlcWindowMouseEvent) -> VlcResult<()> {
        self.mouse_event_at(ev, current_vlc_tick())
    }

    /// Deterministic variant of `vout_display_window_MouseEvent` accepting an
    /// explicit `now` timestamp for double-click detection.
    pub fn mouse_event_at(&mut self, ev: VlcWindowMouseEvent, now: VlcTick) -> VlcResult<()> {
        let m = &mut self.mouse.window;
        m.b_double_click = false;

        match ev.event_type {
            VlcWindowMouseEventType::Moved => {
                m.set_position(ev.x, ev.y);
                self.mouse.last_left_press = VLC_TICK_MIN;
            }
            VlcWindowMouseEventType::Pressed => {
                if !self.info.has_double_click
                    && ev.button_mask == MOUSE_BUTTON_LEFT
                    && !m.is_left_pressed()
                {
                    if self.mouse.last_left_press != VLC_TICK_MIN
                        && now.saturating_sub(self.mouse.last_left_press) < DOUBLE_CLICK_TIME
                    {
                        m.b_double_click = true;
                        self.mouse.last_left_press = VLC_TICK_MIN;
                    } else {
                        self.mouse.last_left_press = now;
                    }
                }
                m.set_pressed(ev.button_mask);
            }
            VlcWindowMouseEventType::Released => {
                m.set_released(ev.button_mask);
            }
            VlcWindowMouseEventType::DoubleClick => {
                if !self.info.has_double_click {
                    return Err(VlcError::InvalidArg(
                        "received hardware double-click when info.has_double_click is false"
                            .to_string(),
                    ));
                }
                m.b_double_click = true;
                m.set_pressed(ev.button_mask);
            }
        }

        let window_mouse = *m;
        let mut video_mouse = window_mouse;

        {
            let guard = self
                .lock
                .lock()
                .map_err(|_| VlcError::Generic("window state mutex poisoned".to_string()))?;
            if guard.format.i_visible_width != 0
                && guard.format.i_visible_height != 0
                && guard.display.width != 0
                && guard.display.height != 0
            {
                self.host.translate_coordinates(
                    &mut video_mouse.i_x,
                    &mut video_mouse.i_y,
                    &guard.format,
                    &guard.display,
                );
            }
        }

        if video_mouse.b_double_click && video_mouse.is_left_pressed() {
            self.host.var_toggle_bool("fullscreen");
        }

        // Stop propagation if the event was consumed by a video filter.
        if self.host.filter_mouse(&mut video_mouse) {
            return Ok(());
        }

        // Check if the mouse state actually changed and emit events.
        if self.mouse.video.has_moved(&video_mouse) {
            self.host.var_set(
                "mouse-moved",
                VlcValue::Coords {
                    x: window_mouse.i_x,
                    y: window_mouse.i_y,
                },
            );
        }
        if self.mouse.video.has_button(&video_mouse) {
            self.host.var_set(
                "mouse-button-down",
                VlcValue::Int(video_mouse.i_pressed as i64),
            );
        }

        self.mouse.video = video_mouse;

        let mut guard = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("window state mutex poisoned".to_string()))?;
        if let Some(cb) = guard.mouse_event.as_mut() {
            cb(Some(&video_mouse));
        }

        Ok(())
    }

    /// Mirrors `vout_display_window_KeyboardEvent`.
    pub fn keyboard_event(&mut self, key: u32) {
        self.host
            .var_set("key-pressed", VlcValue::Int(key as i64));
    }

    /// Mirrors `vout_display_window_OutputEvent`.
    pub fn output_event(&mut self, name: &str, desc: Option<&str>) {
        match desc {
            Some(d) => self
                .host
                .log_debug(&format!("fullscreen output {name} ({d}) added")),
            None => self
                .host
                .log_debug(&format!("fullscreen output {name} removed")),
        }
    }

    /// Mirrors `vout_display_window_IccEvent`.
    pub fn icc_event(&mut self, profile: Option<VlcIccProfile>) {
        match &profile {
            Some(p) => self
                .host
                .log_debug(&format!("window got ICC profile ({} bytes)", p.size())),
            None => self.host.log_debug("window ICC profile cleared"),
        }
        self.host.change_icc_profile(profile);
    }
}

/// Registers (or clears) the display's mouse event handler on the video window.
///
/// Mirrors `vout_display_window_SetMouseHandler`.
pub fn vout_display_window_set_mouse_handler<H: VoutWindowHost>(
    window: &mut VoutDisplayWindow<H>,
    event: Option<MouseEventCallback>,
) -> VlcResult<()> {
    let mut guard = window
        .lock
        .lock()
        .map_err(|_| VlcError::Generic("window state mutex poisoned".to_string()))?;
    if let Some(old_cb) = guard.mouse_event.as_mut() {
        old_cb(None);
    }
    guard.mouse_event = event;
    Ok(())
}

/// Updates stored format/placement state and requests a matching window size.
///
/// Mirrors `vout_display_ResizeWindow`.
pub fn vout_display_resize_window<H: VoutWindowHost>(
    window: &mut VoutDisplayWindow<H>,
    original: &VideoFormat,
    dar: VlcRational,
    crop: &VoutCrop,
    dp: &VoutDisplayPlacement,
) -> VlcResult<(u32, u32)> {
    {
        let mut guard = window
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("window state mutex poisoned".to_string()))?;
        guard.format.clean();
        guard.format = *original;
        let width = guard.display.width;
        let height = guard.display.height;
        guard.display = *dp;
        guard.display.width = width;
        guard.display.height = height;
    }

    let (width, height) = vout_display_size_window(original, dar, crop, dp)?;
    window
        .host
        .log_debug(&format!("requested window size: {width}x{height}"));
    window.host.set_window_size(width, height);
    Ok((width, height))
}

/// Creates a video window, initially without any attached display.
///
/// Mirrors `vout_display_window_New`.
pub fn vout_display_window_new(
    mut host: DefaultVoutWindowHost,
    info: VlcWindowInfo,
) -> VoutDisplayWindow<DefaultVoutWindowHost> {
    let is_fullscreen = match host.var_get("fullscreen") {
        Some(VlcValue::Bool(b)) => *b,
        _ => host.initial_fullscreen,
    };
    let is_decorated = match host.var_get("video-deco") {
        Some(VlcValue::Bool(b)) => *b,
        _ => host.initial_decorated,
    };
    let x = match host.var_get("video-x") {
        Some(VlcValue::Int(v)) => *v as i32,
        _ => host.initial_x,
    };
    let y = match host.var_get("video-y") {
        Some(VlcValue::Int(v)) => *v as i32,
        _ => host.initial_y,
    };

    let cfg = VlcWindowCfg {
        is_fullscreen,
        is_decorated,
        x,
        y,
        width: 0,
        height: 0,
    };
    let modlist = host.inherited_window.clone();

    host.var_create("window-state", VlcValue::Int(0));
    host.var_create("window-fullscreen", VlcValue::Bool(false));
    host.var_create("window-fullscreen-output", VlcValue::String(String::new()));
    host.window_created = true;

    vout_display_window_new_with_host(host, info, cfg, modlist)
}

/// Generic constructor allowing any [`VoutWindowHost`] implementation after
/// variable creation.
pub fn vout_display_window_new_with_host<H: VoutWindowHost>(
    host: H,
    info: VlcWindowInfo,
    cfg: VlcWindowCfg,
    modlist: Option<String>,
) -> VoutDisplayWindow<H> {
    VoutDisplayWindow {
        info,
        cfg,
        modlist,
        lock: Mutex::new(ProtectedState {
            format: VideoFormat::init(VlcFourcc::default()),
            display: VoutDisplayPlacement::default(),
            mouse_event: None,
        }),
        mouse: MouseState {
            window: VlcMouse::new(),
            video: VlcMouse::new(),
            last_left_press: VLC_TICK_MIN,
        },
        host,
    }
}

/// Destroys a video window and tears down its window state variables.
///
/// Mirrors `vout_display_window_Delete`.
pub fn vout_display_window_delete(mut window: VoutDisplayWindow<DefaultVoutWindowHost>) -> DefaultVoutWindowHost {
    window.host.window_deleted = true;
    window.host.var_destroy("window-fullscreen-output");
    window.host.var_destroy("window-fullscreen");
    window.host.var_destroy("window-state");
    if let Ok(mut guard) = window.lock.lock() {
        guard.format.clean();
        guard.mouse_event = None;
    }
    window.host
}

/// Helper to create an acknowledgement callback backed by an `Arc<Mutex<...>>`.
pub fn make_ack_flag() -> (Arc<Mutex<Option<(u32, u32)>>>, WindowAckCallback) {
    let slot = Arc::new(Mutex::new(None));
    let slot_cb = Arc::clone(&slot);
    let cb: WindowAckCallback = Box::new(move |w, h| {
        if let Ok(mut guard) = slot_cb.lock() {
            *guard = Some((w, h));
        }
    });
    (slot, cb)
}

fn current_vlc_tick() -> VlcTick {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let micros = dur.as_micros().min(i64::MAX as u128) as i64;
    VLC_TICK_0.saturating_add(micros)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_format(w: u32, h: u32) -> VideoFormat {
        VideoFormat {
            i_chroma: VlcFourcc::from_bytes(*b"I420"),
            i_width: w,
            i_height: h,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: w,
            i_visible_height: h,
            i_sar_num: 1,
            i_sar_den: 1,
            orientation: VideoOrientation::TopLeft,
        }
    }

    #[test]
    fn size_window_handles_forced_dimensions_dar_crop_and_orientation() {
        let mut fmt = sample_format(1920, 1080);
        let mut dp = VoutDisplayPlacement::default();

        // Unforced with 1:1 zoom -> 1920x1080.
        assert_eq!(
            vout_display_size_window(&fmt, VlcRational::new(0, 0), &VoutCrop::None, &dp).unwrap(),
            (1920, 1080)
        );

        // Both forced -> preserved verbatim.
        dp.width = 800;
        dp.height = 600;
        assert_eq!(
            vout_display_size_window(&fmt, VlcRational::new(16, 9), &VoutCrop::None, &dp).unwrap(),
            (800, 600)
        );

        // Forced width only + 4:3 DAR override -> 800x600.
        dp.width = 800;
        dp.height = 0;
        assert_eq!(
            vout_display_size_window(&fmt, VlcRational::new(4, 3), &VoutCrop::None, &dp).unwrap(),
            (800, 600)
        );

        // Transposed orientation swaps width & height.
        fmt.orientation = VideoOrientation::RightTop;
        dp.width = 0;
        dp.height = 0;
        dp.zoom = VlcRational::new(1, 2);
        assert_eq!(
            vout_display_size_window(&fmt, VlcRational::new(0, 0), &VoutCrop::None, &dp).unwrap(),
            (540, 960)
        );

        // Ratio crop 1:1 on 1920x1080 -> 1080x1080 before zoom.
        fmt.orientation = VideoOrientation::TopLeft;
        dp.zoom = VlcRational::new(1, 1);
        assert_eq!(
            vout_display_size_window(
                &fmt,
                VlcRational::new(0, 0),
                &VoutCrop::Ratio(VlcRational::new(1, 1)),
                &dp
            )
            .unwrap(),
            (1080, 1080)
        );
    }

    #[test]
    fn resize_notify_and_resize_window_update_state_and_ack() {
        let host = DefaultVoutWindowHost::new();
        let mut win = vout_display_window_new(host, VlcWindowInfo::default());
        let (ack_slot, ack_cb) = make_ack_flag();

        win.resize_notify(1280, 720, Some(ack_cb)).unwrap();
        assert_eq!(*ack_slot.lock().unwrap(), Some((1280, 720)));
        assert_eq!(win.host().display_size_history, vec![(1280, 720)]);

        let fmt = sample_format(1920, 1080);
        let dp = VoutDisplayPlacement {
            width: 0,
            height: 720,
            ..Default::default()
        };
        let requested =
            vout_display_resize_window(&mut win, &fmt, VlcRational::new(0, 0), &VoutCrop::None, &dp)
                .unwrap();
        assert_eq!(requested, (1280, 720));
        assert_eq!(win.host().last_requested_window_size, Some((1280, 720)));

        // Preserves current display width/height while adopting other dp fields.
        let (stored_fmt, stored_dp) = win.state_snapshot().unwrap();
        assert_eq!(stored_fmt.i_visible_width, 1920);
        assert_eq!(stored_dp.width, 1280);
        assert_eq!(stored_dp.height, 720);
    }

    #[test]
    fn mouse_double_click_emulation_filter_and_handler_lifecycle() {
        let host = DefaultVoutWindowHost::new();
        let mut win = vout_display_window_new(host, VlcWindowInfo { has_double_click: false });
        win.resize_notify(1000, 500, None).unwrap();
        let fmt = sample_format(2000, 1000);
        vout_display_resize_window(
            &mut win,
            &fmt,
            VlcRational::new(0, 0),
            &VoutCrop::None,
            &VoutDisplayPlacement::default(),
        )
        .unwrap();

        let delivered: Arc<Mutex<Vec<Option<VlcMouse>>>> = Arc::new(Mutex::new(Vec::new()));
        let delivered_cb = Arc::clone(&delivered);
        vout_display_window_set_mouse_handler(
            &mut win,
            Some(Box::new(move |m| {
                delivered_cb.lock().unwrap().push(m.copied());
            })),
        )
        .unwrap();

        let t0 = VLC_TICK_0 + vlc_tick_from_ms(1000);
        win.mouse_event_at(
            VlcWindowMouseEvent {
                event_type: VlcWindowMouseEventType::Moved,
                x: 250,
                y: 125,
                button_mask: 0,
            },
            t0,
        )
        .unwrap();
        assert_eq!(
            win.host().var_get("mouse-moved"),
            Some(&VlcValue::Coords { x: 250, y: 125 })
        );

        // First press + release + second press within DOUBLE_CLICK_TIME -> double click toggles fullscreen.
        win.mouse_event_at(
            VlcWindowMouseEvent {
                event_type: VlcWindowMouseEventType::Pressed,
                x: 0,
                y: 0,
                button_mask: MOUSE_BUTTON_LEFT,
            },
            t0 + vlc_tick_from_ms(10),
        )
        .unwrap();
        win.mouse_event_at(
            VlcWindowMouseEvent {
                event_type: VlcWindowMouseEventType::Released,
                x: 0,
                y: 0,
                button_mask: MOUSE_BUTTON_LEFT,
            },
            t0 + vlc_tick_from_ms(50),
        )
        .unwrap();
        win.mouse_event_at(
            VlcWindowMouseEvent {
                event_type: VlcWindowMouseEventType::Pressed,
                x: 0,
                y: 0,
                button_mask: MOUSE_BUTTON_LEFT,
            },
            t0 + vlc_tick_from_ms(150),
        )
        .unwrap();

        assert_eq!(win.host().var_get("fullscreen"), Some(&VlcValue::Bool(true)));
        let events = delivered.lock().unwrap();
        let last = events.last().copied().flatten().unwrap();
        assert_eq!(last.i_x, 500);
        assert_eq!(last.i_y, 250);
        assert!(last.b_double_click);
        drop(events);

        // Replacing handler sends None invalidation to previous handler.
        vout_display_window_set_mouse_handler(&mut win, None).unwrap();
        assert_eq!(delivered.lock().unwrap().last(), Some(&None));
    }

    #[test]
    fn notifications_and_delete_manage_window_variables() {
        let mut host = DefaultVoutWindowHost::new();
        host.inherited_window = Some("qt".to_string());
        let mut win = vout_display_window_new(host, VlcWindowInfo::default());
        assert_eq!(win.modlist.as_deref(), Some("qt"));

        win.state_notify(VlcWindowState::Above as u32).unwrap();
        assert_eq!(win.host().var_get("window-state"), Some(&VlcValue::Int(1)));
        assert!(win.state_notify(99).is_err());

        win.fullscreen_notify(Some("DP-1"));
        assert_eq!(
            win.host().var_get("window-fullscreen-output"),
            Some(&VlcValue::String("DP-1".to_string()))
        );
        assert_eq!(
            win.host().var_get("window-fullscreen"),
            Some(&VlcValue::Bool(true))
        );

        win.windowing_notify();
        assert_eq!(
            win.host().var_get("window-fullscreen"),
            Some(&VlcValue::Bool(false))
        );

        win.keyboard_event(0x0020);
        assert_eq!(
            win.host().var_get("key-pressed"),
            Some(&VlcValue::Int(0x0020))
        );

        win.icc_event(Some(VlcIccProfile {
            data: vec![1, 2, 3, 4],
        }));
        assert_eq!(
            win.host().icc_profile,
            Some(Some(VlcIccProfile {
                data: vec![1, 2, 3, 4]
            }))
        );

        let host_after_delete = vout_display_window_delete(win);
        assert!(host_after_delete.window_deleted);
        assert!(host_after_delete.var_get("window-state").is_none());
        assert!(host_after_delete.var_get("window-fullscreen").is_none());
        assert!(host_after_delete.var_get("window-fullscreen-output").is_none());
    }
}
