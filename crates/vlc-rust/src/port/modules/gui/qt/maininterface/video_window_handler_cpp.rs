//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/video_window_handler.cpp`
//! (with declarations from `video_window_handler.hpp` and `include/vlc_window.h`).
//!
//! Upstream provenance:
//! - `modules/gui/qt/maininterface/video_window_handler.cpp` — GPL-2.0-or-later
//!   Copyright (C) 2020 VLC authors and VideoLAN
//! - `include/vlc_window.h` — LGPL-2.1-or-later
//!   Copyright (C) 2008-2009 VideoLAN

use std::collections::{HashMap, VecDeque};

use crate::prelude::*;

/// VLC variable name controlling whether the interface resizes to match the video.
pub const VAR_QT_VIDEO_AUTORESIZE: &str = "qt-video-autoresize";

/// VLC variable name selecting the target screen index for fullscreen video.
pub const VAR_QT_FULLSCREEN_SCREENNUMBER: &str = "qt-fullscreen-screennumber";

/// QML object name of the player specialization loader probed for control compensation.
pub const PLAYER_SPECIALIZATION_LOADER_NAME: &str = "playerSpecializationLoader";

/// Platform name prefix indicating a Wayland display backend.
pub const WAYLAND_PLATFORM_PREFIX: &str = "wayland";

/// Default maximum window dimension in Qt (`QWINDOWSIZE_MAX = (1 << 24) - 1`).
pub const QWINDOWSIZE_MAX: i32 = (1 << 24) - 1;

/// Window stacking state: normal (`VLC_WINDOW_STATE_NORMAL`).
pub const VLC_WINDOW_STATE_NORMAL: u32 = 0;

/// Window stacking state: always on top (`VLC_WINDOW_STATE_ABOVE`).
pub const VLC_WINDOW_STATE_ABOVE: u32 = 1;

/// Window stacking state: below other windows (`VLC_WINDOW_STATE_BELOW`).
pub const VLC_WINDOW_STATE_BELOW: u32 = 2;

/// Bitmask representing Qt window state flags (`Qt::WindowStates`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowStates(pub u32);

impl WindowStates {
    pub const NONE: Self = Self(0);
    pub const MINIMIZED: Self = Self(1 << 0);
    pub const MAXIMIZED: Self = Self(1 << 1);
    pub const FULLSCREEN: Self = Self(1 << 2);
    pub const ACTIVE: Self = Self(1 << 3);

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }

    pub fn set(&mut self, other: Self, enabled: bool) {
        if enabled {
            self.insert(other);
        } else {
            self.remove(other);
        }
    }
}

/// Source requesting a window state hold (`WindowStateHolder::Source`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum WindowStateHolderSource {
    Interface = 1,
    Video = 2,
}

/// Tracks shared fullscreen and always-on-top holds across interface and video sources.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct WindowStateHolder {
    on_top_mask: u32,
    fullscreen_mask: u32,
}

impl WindowStateHolder {
    pub const fn new() -> Self {
        Self {
            on_top_mask: 0,
            fullscreen_mask: 0,
        }
    }

    /// Updates the always-on-top hold for `source` and returns the effective state.
    pub fn hold_on_top(&mut self, source: WindowStateHolderSource, hold: bool) -> bool {
        let bit = source as u32;
        if hold {
            self.on_top_mask |= bit;
        } else {
            self.on_top_mask &= !bit;
        }
        self.is_on_top()
    }

    /// Updates the fullscreen hold for `source` and returns the effective state.
    pub fn hold_fullscreen(&mut self, source: WindowStateHolderSource, hold: bool) -> bool {
        let bit = source as u32;
        if hold {
            self.fullscreen_mask |= bit;
        } else {
            self.fullscreen_mask &= !bit;
        }
        self.is_fullscreen()
    }

    pub const fn is_on_top(&self) -> bool {
        self.on_top_mask != 0
    }

    pub const fn is_fullscreen(&self) -> bool {
        self.fullscreen_mask != 0
    }
}

/// 2D integer point (`QPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// 2D integer size (`QSize`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Size {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    pub const fn add(self, other: Self) -> Self {
        Self {
            width: self.width.saturating_add(other.width),
            height: self.height.saturating_add(other.height),
        }
    }

    pub const fn sub(self, other: Self) -> Self {
        Self {
            width: self.width.saturating_sub(other.width),
            height: self.height.saturating_sub(other.height),
        }
    }

    pub const fn expanded_to(self, other: Self) -> Self {
        Self {
            width: if self.width >= other.width {
                self.width
            } else {
                other.width
            },
            height: if self.height >= other.height {
                self.height
            } else {
                other.height
            },
        }
    }

    pub const fn bounded_to(self, other: Self) -> Self {
        Self {
            width: if self.width <= other.width {
                self.width
            } else {
                other.width
            },
            height: if self.height <= other.height {
                self.height
            } else {
                other.height
            },
        }
    }

    /// Scales the size to fit inside `target` while preserving aspect ratio
    /// (`QSize::scale(..., Qt::KeepAspectRatio)`).
    pub fn scale_keep_aspect_ratio(self, target: Self) -> Self {
        if self.width <= 0 || self.height <= 0 || target.width <= 0 || target.height <= 0 {
            return self;
        }
        let w = i64::from(self.width);
        let h = i64::from(self.height);
        let tw = i64::from(target.width);
        let th = i64::from(target.height);

        if th * w <= tw * h {
            let scaled_w = ((th * w + h / 2) / h).min(tw);
            Self::new(scaled_w as i32, target.height)
        } else {
            let scaled_h = ((tw * h + w / 2) / w).min(th);
            Self::new(target.width, scaled_h as i32)
        }
    }
}

/// Window frame margins (`QMargins`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Margins {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Margins {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }
}

/// 2D integer rectangle (`QRect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn size(self) -> Size {
        Size::new(self.width, self.height)
    }

    pub const fn contains(self, pt: Point) -> bool {
        if self.width <= 0 || self.height <= 0 {
            return false;
        }
        let x_end = self.x.saturating_add(self.width);
        let y_end = self.y.saturating_add(self.height);
        pt.x >= self.x && pt.x < x_end && pt.y >= self.y && pt.y < y_end
    }

    pub const fn subtract_margins(self, margins: Margins) -> Self {
        Self {
            x: self.x.saturating_add(margins.left),
            y: self.y.saturating_add(margins.top),
            width: self
                .width
                .saturating_sub(margins.left)
                .saturating_sub(margins.right),
            height: self
                .height
                .saturating_sub(margins.top)
                .saturating_sub(margins.bottom),
        }
    }
}

/// Display monitor geometry (`QScreen`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ScreenInfo {
    pub id: usize,
    pub geometry: Rect,
    pub available_geometry: Rect,
}

impl ScreenInfo {
    pub const fn new(id: usize, geometry: Rect, available_geometry: Rect) -> Self {
        Self {
            id,
            geometry,
            available_geometry,
        }
    }
}

/// Managed Qt window target (`QWindow` + compositor content item loader state).
#[derive(Debug, Clone, PartialEq)]
pub struct VideoWindowTarget {
    pub id: u64,
    pub window_states: WindowStates,
    pub size: Size,
    pub minimum_size: Size,
    pub maximum_size: Size,
    pub device_pixel_ratio: f64,
    pub frame_margins: Margins,
    pub position: Point,
    pub screen_index: Option<usize>,
    pub player_specialization_loader_size: Option<Size>,
    pub state_holder: WindowStateHolder,
}

impl VideoWindowTarget {
    pub fn new(id: u64, size: Size) -> Self {
        Self {
            id,
            window_states: WindowStates::NONE,
            size,
            minimum_size: Size::new(0, 0),
            maximum_size: Size::new(QWINDOWSIZE_MAX, QWINDOWSIZE_MAX),
            device_pixel_ratio: 1.0,
            frame_margins: Margins::default(),
            position: Point::default(),
            screen_index: Some(0),
            player_specialization_loader_size: None,
            state_holder: WindowStateHolder::new(),
        }
    }

    pub fn is_on_top(&self) -> bool {
        self.state_holder.is_on_top()
    }

    pub fn is_fullscreen(&self) -> bool {
        self.state_holder.is_fullscreen()
    }
}

impl Default for VideoWindowTarget {
    fn default() -> Self {
        Self::new(1, Size::new(640, 480))
    }
}

/// Queued signal payload corresponding to `Qt::QueuedConnection` connections
/// in `VideoWindowHandler::VideoWindowHandler`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VideoWindowCommand {
    Resize {
        width: u32,
        height: u32,
        captured_states: WindowStates,
    },
    SetFullScreen(bool),
    SetOnTop(bool),
}

/// Pure-Rust representation of `qt_intf_t` and `QGuiApplication` environment state.
#[derive(Debug, Clone, Default)]
pub struct QtIntfContext {
    pub vars: HashMap<String, VlcValue>,
    pub screens: Vec<ScreenInfo>,
    pub platform_name: String,
    pub debug_messages: Vec<String>,
}

impl QtIntfContext {
    pub fn new(platform_name: impl Into<String>) -> Self {
        Self {
            vars: HashMap::new(),
            screens: Vec::new(),
            platform_name: platform_name.into(),
            debug_messages: Vec::new(),
        }
    }

    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Mirrors `var_InheritBool(m_intf, name)`.
    pub fn var_inherit_bool(&self, name: &str, default: bool) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(v)) => *v,
            Some(VlcValue::Int(v)) => *v != 0,
            _ => default,
        }
    }

    /// Mirrors `var_InheritInteger(m_intf, name)`.
    pub fn var_inherit_integer(&self, name: &str, default: i64) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => *v,
            Some(VlcValue::Bool(v)) => i64::from(*v),
            _ => default,
        }
    }

    pub fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.debug_messages.push(msg.into());
    }
}

/// Manages video window resize, fullscreen, and always-on-top transitions
/// for the Qt interface (`VideoWindowHandler`).
#[derive(Debug, Clone)]
pub struct VideoWindowHandler {
    window: Option<VideoWindowTarget>,
    video_fullscreen: bool,
    autoresize: bool,
    last_win_screen: Option<usize>,
    has_wayland: bool,
    pending_commands: VecDeque<VideoWindowCommand>,
}

impl VideoWindowHandler {
    /// Constructs a `VideoWindowHandler` from `intf`, inheriting
    /// `"qt-video-autoresize"` and detecting Wayland from `platform_name`.
    pub fn new(intf: &QtIntfContext) -> Self {
        let autoresize = intf.var_inherit_bool(VAR_QT_VIDEO_AUTORESIZE, false);
        let has_wayland = intf.platform_name.starts_with(WAYLAND_PLATFORM_PREFIX);
        Self {
            window: None,
            video_fullscreen: false,
            autoresize,
            last_win_screen: None,
            has_wayland,
            pending_commands: VecDeque::new(),
        }
    }

    pub fn window(&self) -> Option<&VideoWindowTarget> {
        self.window.as_ref()
    }

    pub fn window_mut(&mut self) -> Option<&mut VideoWindowTarget> {
        self.window.as_mut()
    }

    pub const fn is_video_fullscreen(&self) -> bool {
        self.video_fullscreen
    }

    pub const fn is_autoresize(&self) -> bool {
        self.autoresize
    }

    pub const fn has_wayland(&self) -> bool {
        self.has_wayland
    }

    pub const fn last_win_screen(&self) -> Option<usize> {
        self.last_win_screen
    }

    pub fn pending_commands(&self) -> &VecDeque<VideoWindowCommand> {
        &self.pending_commands
    }

    /// Binds a new window target, releasing video always-on-top and fullscreen
    /// holds on any previously bound window (`VideoWindowHandler::setWindow`).
    /// Returns the previous window (if replaced).
    pub fn set_window(&mut self, window: Option<VideoWindowTarget>) -> Option<VideoWindowTarget> {
        if let (Some(current), Some(next)) = (self.window.as_ref(), window.as_ref()) {
            if current.id == next.id {
                return None;
            }
        }

        let mut previous = self.window.take();
        if let Some(prev) = previous.as_mut() {
            let on_top = prev
                .state_holder
                .hold_on_top(WindowStateHolderSource::Video, false);
            let fs = prev
                .state_holder
                .hold_fullscreen(WindowStateHolderSource::Video, false);
            let _ = on_top;
            prev.window_states.set(WindowStates::FULLSCREEN, fs);
        }

        self.window = window;
        previous
    }

    /// Queues disabling fullscreen and always-on-top (`VideoWindowHandler::disable`).
    pub fn disable(&mut self) {
        self.pending_commands
            .push_back(VideoWindowCommand::SetFullScreen(false));
        self.pending_commands
            .push_back(VideoWindowCommand::SetOnTop(false));
    }

    /// Queues a video resize capturing the window's current `WindowStates`
    /// (`VideoWindowHandler::requestResizeVideo`).
    pub fn request_resize_video(&mut self, width: u32, height: u32) {
        let Some(window) = self.window.as_ref() else {
            return;
        };
        self.pending_commands.push_back(VideoWindowCommand::Resize {
            width,
            height,
            captured_states: window.window_states,
        });
    }

    /// Queues leaving fullscreen (`VideoWindowHandler::requestVideoWindowed`).
    pub fn request_video_windowed(&mut self) {
        self.pending_commands
            .push_back(VideoWindowCommand::SetFullScreen(false));
    }

    /// Queues entering fullscreen (`VideoWindowHandler::requestVideoFullScreen`).
    pub fn request_video_fullscreen(&mut self, _output_name: Option<&str>) {
        self.pending_commands
            .push_back(VideoWindowCommand::SetFullScreen(true));
    }

    /// Queues always-on-top state derived from `VLC_WINDOW_STATE_ABOVE`
    /// (`VideoWindowHandler::requestVideoState`).
    pub fn request_video_state(&mut self, state_arg: u32) {
        let on_top = (state_arg & VLC_WINDOW_STATE_ABOVE) != 0;
        self.pending_commands
            .push_back(VideoWindowCommand::SetOnTop(on_top));
    }

    /// Processes all queued commands in FIFO order (simulating Qt's queued event loop).
    pub fn flush_pending(&mut self, intf: &mut QtIntfContext) -> VlcResult<usize> {
        let mut processed = 0usize;
        while let Some(cmd) = self.pending_commands.pop_front() {
            match cmd {
                VideoWindowCommand::Resize {
                    width,
                    height,
                    captured_states,
                } => {
                    self.set_video_size(intf, width, height, captured_states)?;
                }
                VideoWindowCommand::SetFullScreen(fs) => {
                    self.set_video_fullscreen(intf, fs);
                }
                VideoWindowCommand::SetOnTop(on_top) => {
                    self.set_video_on_top(on_top);
                }
            }
            processed += 1;
        }
        Ok(processed)
    }

    /// Applies a queued resize (`VideoWindowHandler::setVideoSize`).
    pub fn set_video_size(
        &mut self,
        intf: &mut QtIntfContext,
        w: u32,
        h: u32,
        current_states: WindowStates,
    ) -> VlcResult<()> {
        let Some(window) = self.window.as_mut() else {
            return Ok(());
        };
        let states = window.window_states;

        // Do not resize when transitioning between states.
        if current_states != states {
            return Ok(());
        }

        if !states.intersects(WindowStates::FULLSCREEN | WindowStates::MAXIMIZED)
            && self.autoresize
        {
            let factor = if window.device_pixel_ratio > 0.0 && window.device_pixel_ratio.is_finite()
            {
                window.device_pixel_ratio
            } else {
                1.0
            };
            let video_w = (f64::from(w) / factor)
                .round()
                .clamp(0.0, f64::from(i32::MAX)) as i32;
            let video_h = (f64::from(h) / factor)
                .round()
                .clamp(0.0, f64::from(i32::MAX)) as i32;
            let mut video = Size::new(video_w, video_h);
            let mut controls = Size::new(0, 0);

            if let Some(psl_size) = window.player_specialization_loader_size {
                let d_w = window.size.width.saturating_sub(psl_size.width);
                let d_h = window.size.height.saturating_sub(psl_size.height);
                if d_w < 0 || d_h < 0 {
                    return Err(VlcError::InvalidArg(format!(
                        "{PLAYER_SPECIALIZATION_LOADER_NAME} size ({}x{}) cannot exceed window size ({}x{})",
                        psl_size.width, psl_size.height, window.size.width, window.size.height
                    )));
                }
                intf.msg_dbg(format!(
                    "Autoresize interface window size compensation: {d_w}x{d_h}"
                ));
                controls = Size::new(d_w, d_h);
            }

            if let Some(screen) = window.screen_index.and_then(|idx| intf.screens.get(idx)) {
                let available = screen
                    .available_geometry
                    .subtract_margins(window.frame_margins)
                    .size()
                    .sub(controls);
                if !available.is_empty()
                    && (video.width > available.width || video.height > available.height)
                {
                    video = video.scale_keep_aspect_ratio(available);
                }
            }

            window.size = video
                .add(controls)
                .expanded_to(window.minimum_size)
                .bounded_to(window.maximum_size);
        }

        Ok(())
    }

    /// Applies fullscreen state (`VideoWindowHandler::setVideoFullScreen`).
    pub fn set_video_fullscreen(&mut self, intf: &QtIntfContext, fs: bool) {
        let Some(window) = self.window.as_mut() else {
            return;
        };
        self.video_fullscreen = fs;
        if fs {
            let numscreen = intf.var_inherit_integer(VAR_QT_FULLSCREEN_SCREENNUMBER, -1);
            if numscreen >= 0 {
                let screen_idx = numscreen as usize;
                if let Some(target_screen) = intf.screens.get(screen_idx) {
                    let screenres = target_screen.geometry;
                    self.last_win_screen = window.screen_index;
                    if !self.has_wayland {
                        window.screen_index = Some(screen_idx);
                    }
                    if !screenres.contains(window.position) {
                        window.position = Point::new(screenres.x, screenres.y);
                    }
                }
            }
            let effective_fs = window
                .state_holder
                .hold_fullscreen(WindowStateHolderSource::Video, true);
            window
                .window_states
                .set(WindowStates::FULLSCREEN, effective_fs);
        } else {
            let effective_fs = window
                .state_holder
                .hold_fullscreen(WindowStateHolderSource::Video, false);
            window
                .window_states
                .set(WindowStates::FULLSCREEN, effective_fs);

            if let Some(last_screen) = self.last_win_screen {
                if !self.has_wayland {
                    window.screen_index = Some(last_screen);
                }
            }
        }
    }

    /// Applies the always-on-top flag (`VideoWindowHandler::setVideoOnTop`).
    pub fn set_video_on_top(&mut self, on_top: bool) {
        let Some(window) = self.window.as_mut() else {
            return;
        };
        window
            .state_holder
            .hold_on_top(WindowStateHolderSource::Video, on_top);
    }
}

impl std::ops::BitOr for WindowStates {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_context(autoresize: bool, platform: &str) -> QtIntfContext {
        let mut ctx = QtIntfContext::new(platform);
        ctx.set_var(VAR_QT_VIDEO_AUTORESIZE, VlcValue::Bool(autoresize));
        ctx.screens.push(ScreenInfo::new(
            0,
            Rect::new(0, 0, 1920, 1080),
            Rect::new(0, 0, 1920, 1040),
        ));
        ctx.screens.push(ScreenInfo::new(
            1,
            Rect::new(1920, 0, 1280, 720),
            Rect::new(1920, 0, 1280, 680),
        ));
        ctx
    }

    #[test]
    fn autoresize_compensates_controls_dpr_and_screen_bounds() {
        let mut ctx = sample_context(true, "xcb");
        let mut handler = VideoWindowHandler::new(&ctx);

        let mut win = VideoWindowTarget::new(1, Size::new(800, 600));
        win.device_pixel_ratio = 2.0;
        win.frame_margins = Margins::new(0, 20, 0, 20);
        win.player_specialization_loader_size = Some(Size::new(800, 500));
        handler.set_window(Some(win));

        // 3840x2160 physical -> 1920x1080 logical; available is 1920x(1040-40-100) = 1920x900.
        // Scaled video keeping 16:9 within 1920x900 becomes 1600x900, plus 0x100 controls = 1600x1000.
        handler.request_resize_video(3840, 2160);
        let count = handler.flush_pending(&mut ctx).expect("resize succeeds");
        assert_eq!(count, 1);

        let w = handler.window().unwrap();
        assert_eq!(w.size, Size::new(1600, 1000));
        assert!(
            ctx.debug_messages
                .iter()
                .any(|m| m.contains("compensation: 0x100"))
        );
    }

    #[test]
    fn queued_resize_ignored_when_window_state_changed_before_dispatch() {
        let mut ctx = sample_context(true, "xcb");
        let mut handler = VideoWindowHandler::new(&ctx);

        let win = VideoWindowTarget::new(1, Size::new(640, 480));
        handler.set_window(Some(win));

        handler.request_resize_video(1280, 720);
        // State changes before queued slot runs (simulating fullscreen transition).
        handler
            .window_mut()
            .unwrap()
            .window_states
            .insert(WindowStates::FULLSCREEN);

        handler.flush_pending(&mut ctx).expect("flush succeeds");
        assert_eq!(handler.window().unwrap().size, Size::new(640, 480));
    }

    #[test]
    fn fullscreen_screen_routing_and_wayland_guard() {
        let mut ctx = sample_context(false, "xcb");
        ctx.set_var(VAR_QT_FULLSCREEN_SCREENNUMBER, VlcValue::Int(1));
        let mut handler = VideoWindowHandler::new(&ctx);

        let mut win = VideoWindowTarget::new(1, Size::new(800, 600));
        win.position = Point::new(100, 100);
        win.screen_index = Some(0);
        handler.set_window(Some(win));

        handler.request_video_fullscreen(None);
        handler.flush_pending(&mut ctx).unwrap();

        let w = handler.window().unwrap();
        assert!(handler.is_video_fullscreen());
        assert!(w.is_fullscreen());
        assert_eq!(w.screen_index, Some(1));
        assert_eq!(w.position, Point::new(1920, 0));

        handler.request_video_windowed();
        handler.flush_pending(&mut ctx).unwrap();
        let w = handler.window().unwrap();
        assert!(!handler.is_video_fullscreen());
        assert!(!w.is_fullscreen());
        assert_eq!(w.screen_index, Some(0));

        // On Wayland, setScreen must not be called even if target screen differs.
        let mut wl_ctx = sample_context(false, "wayland-egl");
        wl_ctx.set_var(VAR_QT_FULLSCREEN_SCREENNUMBER, VlcValue::Int(1));
        let mut wl_handler = VideoWindowHandler::new(&wl_ctx);
        assert!(wl_handler.has_wayland());
        wl_handler.set_window(Some(VideoWindowTarget::new(2, Size::new(800, 600))));
        wl_handler.set_video_fullscreen(&wl_ctx, true);
        assert_eq!(wl_handler.window().unwrap().screen_index, Some(0));
    }

    #[test]
    fn window_state_holder_on_top_and_set_window_release() {
        let mut ctx = sample_context(false, "xcb");
        let mut handler = VideoWindowHandler::new(&ctx);

        let mut win = VideoWindowTarget::new(1, Size::new(640, 480));
        win.state_holder
            .hold_on_top(WindowStateHolderSource::Interface, true);
        handler.set_window(Some(win));

        handler.request_video_state(VLC_WINDOW_STATE_ABOVE);
        handler.flush_pending(&mut ctx).unwrap();
        assert!(handler.window().unwrap().is_on_top());

        // Replacing the window releases VIDEO holds while preserving INTERFACE hold.
        let prev = handler
            .set_window(Some(VideoWindowTarget::new(2, Size::new(320, 240))))
            .expect("previous window returned");
        assert!(prev.is_on_top());
        assert!(!prev.is_fullscreen());

        handler.disable();
        handler.flush_pending(&mut ctx).unwrap();
        assert!(!handler.window().unwrap().is_on_top());
        assert!(!handler.window().unwrap().is_fullscreen());
    }
}
