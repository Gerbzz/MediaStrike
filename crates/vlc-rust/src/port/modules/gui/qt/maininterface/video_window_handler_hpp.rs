//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/video_window_handler.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/maininterface/video_window_handler.hpp`
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with upstream VLC GPL-2.0-or-later / LGPL-2.1-or-later provenance)
//!
//! Declares `VideoWindowHandler`, its `Qt::WindowStates` bitmask, window/screen
//! state models, queued signal definitions (`askVideoToResize`,
//! `askVideoSetFullScreen`, `askVideoOnTop`), and the protected/virtual slot
//! contract (`VideoWindowSlots`) managing video window sizing, fullscreen
//! transitions, and always-on-top stacking from vout threads.

use std::fmt;

use crate::prelude::*;

/// Upstream `enum vlc_window_state` (`include/vlc_window.h`): normal stacking.
pub const VLC_WINDOW_STATE_NORMAL: u32 = 0;

/// Upstream `enum vlc_window_state` (`include/vlc_window.h`): stacking above
/// (always on top).
pub const VLC_WINDOW_STATE_ABOVE: u32 = 1;

/// Upstream `enum vlc_window_state` (`include/vlc_window.h`): stacking below
/// (wallpaper mode).
pub const VLC_WINDOW_STATE_BELOW: u32 = 2;

/// Bitmask mirroring `Qt::WindowStates` passed through `askVideoToResize` and
/// `setVideoSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowStates(pub u32);

impl WindowStates {
    pub const NONE: Self = Self(0);
    pub const MINIMIZED: Self = Self(1 << 0);
    pub const MAXIMIZED: Self = Self(1 << 1);
    pub const FULL_SCREEN: Self = Self(1 << 2);
    pub const ACTIVE: Self = Self(1 << 3);

    /// Returns `true` when all bits in `flag` are set.
    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }

    /// Returns a new `WindowStates` with `flag` set or cleared.
    pub const fn with_flag(self, flag: Self, enabled: bool) -> Self {
        if enabled {
            Self(self.0 | flag.0)
        } else {
            Self(self.0 & !flag.0)
        }
    }

    /// Combines two `WindowStates` bitmasks.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// 2D integer rectangle mirroring `QRect` for screen geometry and available
/// desktop area calculations.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ScreenRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl ScreenRect {
    /// Creates a new `ScreenRect`.
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Mirrors `QRect::contains(QPoint)` using half-open `[x, x + width) x [y, y + height)`.
    pub const fn contains_point(self, px: i32, py: i32) -> bool {
        if self.width == 0 || self.height == 0 {
            return false;
        }
        let x0 = self.x as i64;
        let y0 = self.y as i64;
        let x1 = x0 + self.width as i64;
        let y1 = y0 + self.height as i64;
        let qx = px as i64;
        let qy = py as i64;
        qx >= x0 && qx < x1 && qy >= y0 && qy < y1
    }
}

/// Window frame margins `(left, top, right, bottom)` mirroring `QMargins`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct FrameMargins {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

impl FrameMargins {
    /// Total horizontal margin (`left + right`).
    pub const fn horizontal(self) -> u32 {
        self.left.saturating_add(self.right)
    }

    /// Total vertical margin (`top + bottom`).
    pub const fn vertical(self) -> u32 {
        self.top.saturating_add(self.bottom)
    }
}

/// Screen descriptor mirroring `QScreen*` entries (`m_lastWinScreen`,
/// `QApplication::screens()`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoScreen {
    pub id: usize,
    pub name: String,
    pub geometry: ScreenRect,
    pub available_geometry: ScreenRect,
}

impl VideoScreen {
    /// Creates a new screen descriptor where `available_geometry` defaults to
    /// `geometry`.
    pub fn new(id: usize, name: impl Into<String>, geometry: ScreenRect) -> Self {
        Self {
            id,
            name: name.into(),
            geometry,
            available_geometry: geometry,
        }
    }
}

/// Configuration snapshot mirroring the `qt_intf_t` variables read by
/// `VideoWindowHandler` (`qt-video-autoresize`, `qt-fullscreen-screennumber`,
/// and Wayland platform detection).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QtIntfConfig {
    pub autoresize: bool,
    pub fullscreen_screen_number: Option<i32>,
    pub has_wayland: bool,
}

impl Default for QtIntfConfig {
    fn default() -> Self {
        Self {
            autoresize: false,
            fullscreen_screen_number: None,
            has_wayland: false,
        }
    }
}

/// Target window state mirroring `QPointer<QWindow>` (`m_window`) manipulated
/// by `VideoWindowHandler`.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoWindow {
    pub id: u64,
    pub window_states: WindowStates,
    pub size: (u32, u32),
    pub position: (i32, i32),
    pub minimum_size: (u32, u32),
    pub maximum_size: (u32, u32),
    pub device_pixel_ratio: f64,
    pub screen_index: Option<usize>,
    pub frame_margins: FrameMargins,
    pub controls_size: (u32, u32),
    pub held_on_top: bool,
    pub held_fullscreen: bool,
}

impl Default for VideoWindow {
    fn default() -> Self {
        Self {
            id: 1,
            window_states: WindowStates::NONE,
            size: (640, 480),
            position: (0, 0),
            minimum_size: (0, 0),
            maximum_size: (u32::MAX, u32::MAX),
            device_pixel_ratio: 1.0,
            screen_index: Some(0),
            frame_margins: FrameMargins::default(),
            controls_size: (0, 0),
            held_on_top: false,
            held_fullscreen: false,
        }
    }
}

impl VideoWindow {
    /// Validates window invariants such as `device_pixel_ratio > 0` and
    /// `minimum_size <= maximum_size`.
    pub fn validate(&self) -> VlcResult<()> {
        if !self.device_pixel_ratio.is_finite() || self.device_pixel_ratio <= 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid device_pixel_ratio: {}",
                self.device_pixel_ratio
            )));
        }
        if self.minimum_size.0 > self.maximum_size.0 || self.minimum_size.1 > self.maximum_size.1 {
            return Err(VlcError::InvalidArg(
                "window minimum_size exceeds maximum_size".to_owned(),
            ));
        }
        Ok(())
    }
}

/// Signals declared in `VideoWindowHandler`:
/// - `askVideoToResize(unsigned int, unsigned int, Qt::WindowStates)`
/// - `askVideoSetFullScreen(bool)`
/// - `askVideoOnTop(bool)`
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VideoWindowSignal {
    AskVideoToResize {
        width: u32,
        height: u32,
        states: WindowStates,
    },
    AskVideoSetFullScreen(bool),
    AskVideoOnTop(bool),
}

/// Protected/virtual slot contract declared on `VideoWindowHandler`.
pub trait VideoWindowSlots {
    fn set_video_size(&mut self, w: u32, h: u32, states: WindowStates);
    fn set_video_full_screen(&mut self, fs: bool);
    fn set_video_on_top(&mut self, on_top: bool);
}

/// Scales `(w, h)` proportionally to fit inside `(max_w, max_h)`
/// (`QSize::scale(..., Qt::KeepAspectRatio)`).
fn scale_keep_aspect_ratio(w: u32, h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    if w == 0 || h == 0 || max_w == 0 || max_h == 0 {
        return (0, 0);
    }
    let scale_w = max_w as f64 / w as f64;
    let scale_h = max_h as f64 / h as f64;
    let scale = scale_w.min(scale_h);
    let rw = ((w as f64) * scale).round().max(1.0) as u32;
    let rh = ((h as f64) * scale).round().max(1.0) as u32;
    (rw.min(max_w), rh.min(max_h))
}

/// Pure-Rust port of `class VideoWindowHandler`.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoWindowHandler {
    intf: Option<QtIntfConfig>,
    window: Option<VideoWindow>,
    screens: Vec<VideoScreen>,

    video_full_screen: bool,
    autoresize: bool,
    last_win_screen: Option<usize>,
    has_wayland: bool,

    emitted_signals: Vec<VideoWindowSignal>,
}

impl VideoWindowHandler {
    /// Constructs a `VideoWindowHandler` mirroring
    /// `VideoWindowHandler::VideoWindowHandler(qt_intf_t *intf, QObject *parent)`.
    pub fn new(intf: Option<QtIntfConfig>) -> Self {
        let autoresize = intf.as_ref().is_some_and(|c| c.autoresize);
        let has_wayland = intf.as_ref().is_some_and(|c| c.has_wayland);
        Self {
            intf,
            window: None,
            screens: Vec::new(),
            video_full_screen: false,
            autoresize,
            last_win_screen: None,
            has_wayland,
            emitted_signals: Vec::new(),
        }
    }

    /// Constructs a `VideoWindowHandler` with an attached screen list.
    pub fn with_screens(intf: Option<QtIntfConfig>, screens: Vec<VideoScreen>) -> Self {
        let mut handler = Self::new(intf);
        handler.screens = screens;
        handler
    }

    /// Replaces the screen list available for fullscreen placement and bounds clamping.
    pub fn set_screens(&mut self, screens: Vec<VideoScreen>) {
        self.screens = screens;
    }

    /// Returns the attached screen list.
    pub fn screens(&self) -> &[VideoScreen] {
        &self.screens
    }

    /// Returns a reference to the attached window (`m_window`), if any.
    pub fn window(&self) -> Option<&VideoWindow> {
        self.window.as_ref()
    }

    /// Returns a mutable reference to the attached window (`m_window`), if any.
    pub fn window_mut(&mut self) -> Option<&mut VideoWindow> {
        self.window.as_mut()
    }

    /// Returns whether video fullscreen mode is currently active (`m_videoFullScreen`).
    pub const fn is_video_full_screen(&self) -> bool {
        self.video_full_screen
    }

    /// Returns whether auto-resize is enabled (`m_autoresize`).
    pub const fn is_autoresize(&self) -> bool {
        self.autoresize
    }

    /// Returns the saved screen index from before fullscreen (`m_lastWinScreen`).
    pub const fn last_win_screen(&self) -> Option<usize> {
        self.last_win_screen
    }

    /// Returns whether Wayland platform behavior is active (`m_hasWayland`).
    pub const fn has_wayland(&self) -> bool {
        self.has_wayland
    }

    /// Returns a read-only slice of queued signals not yet drained.
    pub fn signals(&self) -> &[VideoWindowSignal] {
        &self.emitted_signals
    }

    /// Drains all queued signals emitted since the last drain.
    pub fn drain_signals(&mut self) -> Vec<VideoWindowSignal> {
        std::mem::take(&mut self.emitted_signals)
    }

    /// Dispatches all currently queued signals into their connected slots
    /// (`Qt::QueuedConnection` delivery model).
    pub fn process_queued_signals(&mut self) {
        let queued = self.drain_signals();
        for signal in queued {
            match signal {
                VideoWindowSignal::AskVideoToResize {
                    width,
                    height,
                    states,
                } => self.set_video_size(width, height, states),
                VideoWindowSignal::AskVideoSetFullScreen(fs) => self.set_video_full_screen(fs),
                VideoWindowSignal::AskVideoOnTop(on_top) => self.set_video_on_top(on_top),
            }
        }
    }

    /// Mirrors `VideoWindowHandler::setWindow(QWindow* window)`.
    ///
    /// Releases `VIDEO` on-top and fullscreen holds on any previous window
    /// before binding the new window; returns the previous window (with holds
    /// released) if one was replaced.
    pub fn set_window(&mut self, window: Option<VideoWindow>) -> Option<VideoWindow> {
        if let (Some(cur), Some(next)) = (&self.window, &window) {
            if cur.id == next.id && cur == next {
                return None;
            }
        }
        let mut previous = self.window.take();
        if let Some(prev) = previous.as_mut() {
            prev.held_on_top = false;
            prev.held_fullscreen = false;
        }
        self.window = window;
        previous
    }

    /// Validated variant of [`Self::set_window`].
    pub fn try_set_window(&mut self, window: Option<VideoWindow>) -> VlcResult<Option<VideoWindow>> {
        if let Some(ref win) = window {
            win.validate()?;
        }
        Ok(self.set_window(window))
    }

    /// Mirrors `VideoWindowHandler::disable()`.
    pub fn disable(&mut self) {
        self.emitted_signals
            .push(VideoWindowSignal::AskVideoSetFullScreen(false));
        self.emitted_signals
            .push(VideoWindowSignal::AskVideoOnTop(false));
    }

    /// Mirrors `VideoWindowHandler::requestResizeVideo(unsigned, unsigned)`.
    pub fn request_resize_video(&mut self, width: u32, height: u32) {
        let Some(ref win) = self.window else {
            return;
        };
        self.emitted_signals.push(VideoWindowSignal::AskVideoToResize {
            width,
            height,
            states: win.window_states,
        });
    }

    /// Mirrors `VideoWindowHandler::requestVideoState(unsigned)`.
    pub fn request_video_state(&mut self, state: u32) {
        let on_top = (state & VLC_WINDOW_STATE_ABOVE) != 0;
        self.emitted_signals
            .push(VideoWindowSignal::AskVideoOnTop(on_top));
    }

    /// Mirrors `VideoWindowHandler::requestVideoWindowed()`.
    pub fn request_video_windowed(&mut self) {
        self.emitted_signals
            .push(VideoWindowSignal::AskVideoSetFullScreen(false));
    }

    /// Mirrors `VideoWindowHandler::requestVideoFullScreen(const char *)`.
    pub fn request_video_full_screen(&mut self, _display: Option<&str>) {
        self.emitted_signals
            .push(VideoWindowSignal::AskVideoSetFullScreen(true));
    }

    /// Mirrors protected slot `VideoWindowHandler::setVideoSize(unsigned int w, unsigned int h, Qt::WindowStates states)`.
    pub fn set_video_size(&mut self, w: u32, h: u32, current_states: WindowStates) {
        let Some(ref mut win) = self.window else {
            return;
        };
        let states = win.window_states;
        if current_states != states {
            return;
        }
        if states.contains(WindowStates::FULL_SCREEN) || states.contains(WindowStates::MAXIMIZED) {
            return;
        }
        if !self.autoresize {
            return;
        }

        let factor = if win.device_pixel_ratio.is_finite() && win.device_pixel_ratio > 0.0 {
            win.device_pixel_ratio
        } else {
            1.0
        };
        let mut video_w = ((w as f64) / factor).round().max(0.0) as u32;
        let mut video_h = ((h as f64) / factor).round().max(0.0) as u32;
        let controls = win.controls_size;

        if let Some(screen) = win.screen_index.and_then(|idx| self.screens.get(idx)) {
            let avail_w = screen
                .available_geometry
                .width
                .saturating_sub(win.frame_margins.horizontal())
                .saturating_sub(controls.0);
            let avail_h = screen
                .available_geometry
                .height
                .saturating_sub(win.frame_margins.vertical())
                .saturating_sub(controls.1);
            if avail_w > 0 && avail_h > 0 && (video_w > avail_w || video_h > avail_h) {
                (video_w, video_h) = scale_keep_aspect_ratio(video_w, video_h, avail_w, avail_h);
            }
        }

        let target_w = video_w
            .saturating_add(controls.0)
            .max(win.minimum_size.0)
            .min(win.maximum_size.0);
        let target_h = video_h
            .saturating_add(controls.1)
            .max(win.minimum_size.1)
            .min(win.maximum_size.1);
        win.size = (target_w, target_h);
    }

    /// Mirrors virtual protected slot `VideoWindowHandler::setVideoFullScreen(bool)`.
    pub fn set_video_full_screen(&mut self, fs: bool) {
        let Some(ref mut win) = self.window else {
            return;
        };
        self.video_full_screen = fs;

        if fs {
            let num_screen = self
                .intf
                .as_ref()
                .and_then(|c| c.fullscreen_screen_number);
            if let Some(num) = num_screen {
                if num >= 0 {
                    if let Some(screen) = self.screens.get(num as usize) {
                        let idx = num as usize;
                        self.last_win_screen = win.screen_index;
                        if !self.has_wayland {
                            win.screen_index = Some(idx);
                        }
                        if !screen
                            .geometry
                            .contains_point(win.position.0, win.position.1)
                        {
                            win.position = (screen.geometry.x, screen.geometry.y);
                        }
                    }
                }
            }
            win.held_fullscreen = true;
            win.window_states = win.window_states.with_flag(WindowStates::FULL_SCREEN, true);
        } else {
            win.held_fullscreen = false;
            win.window_states = win.window_states.with_flag(WindowStates::FULL_SCREEN, false);
            if !self.has_wayland {
                if let Some(prev_screen) = self.last_win_screen {
                    win.screen_index = Some(prev_screen);
                }
            }
        }
    }

    /// Mirrors protected slot `VideoWindowHandler::setVideoOnTop(bool)`.
    pub fn set_video_on_top(&mut self, on_top: bool) {
        let Some(ref mut win) = self.window else {
            return;
        };
        win.held_on_top = on_top;
    }
}

impl VideoWindowSlots for VideoWindowHandler {
    fn set_video_size(&mut self, w: u32, h: u32, states: WindowStates) {
        VideoWindowHandler::set_video_size(self, w, h, states);
    }

    fn set_video_full_screen(&mut self, fs: bool) {
        VideoWindowHandler::set_video_full_screen(self, fs);
    }

    fn set_video_on_top(&mut self, on_top: bool) {
        VideoWindowHandler::set_video_on_top(self, on_top);
    }
}

impl fmt::Display for VideoWindowHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VideoWindowHandler(has_window={}, video_full_screen={}, autoresize={}, has_wayland={})",
            self.window.is_some(),
            self.video_full_screen,
            self.autoresize,
            self.has_wayland
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_methods_and_disable_emit_expected_signals() {
        let mut handler = VideoWindowHandler::new(Some(QtIntfConfig::default()));
        handler.request_resize_video(1920, 1080);
        assert!(handler.signals().is_empty());

        let win = VideoWindow {
            window_states: WindowStates::ACTIVE,
            ..VideoWindow::default()
        };
        handler.try_set_window(Some(win)).expect("valid window");

        handler.request_resize_video(1280, 720);
        handler.request_video_state(VLC_WINDOW_STATE_ABOVE);
        handler.request_video_state(VLC_WINDOW_STATE_NORMAL);
        handler.request_video_full_screen(Some("HDMI-1"));
        handler.request_video_windowed();
        handler.disable();

        assert_eq!(
            handler.drain_signals(),
            vec![
                VideoWindowSignal::AskVideoToResize {
                    width: 1280,
                    height: 720,
                    states: WindowStates::ACTIVE,
                },
                VideoWindowSignal::AskVideoOnTop(true),
                VideoWindowSignal::AskVideoOnTop(false),
                VideoWindowSignal::AskVideoSetFullScreen(true),
                VideoWindowSignal::AskVideoSetFullScreen(false),
                VideoWindowSignal::AskVideoSetFullScreen(false),
                VideoWindowSignal::AskVideoOnTop(false),
            ]
        );
    }

    #[test]
    fn set_video_size_respects_state_transition_dpr_and_screen_bounds() {
        let screens = vec![VideoScreen::new(
            0,
            "Primary",
            ScreenRect::new(0, 0, 1920, 1080),
        )];
        let intf = QtIntfConfig {
            autoresize: true,
            ..QtIntfConfig::default()
        };
        let mut handler = VideoWindowHandler::with_screens(Some(intf), screens);
        let win = VideoWindow {
            device_pixel_ratio: 2.0,
            controls_size: (0, 80),
            minimum_size: (320, 240),
            window_states: WindowStates::NONE,
            ..VideoWindow::default()
        };
        handler.set_window(Some(win));

        // Mismatched states (state transition in progress) must be ignored.
        handler.set_video_size(3840, 2160, WindowStates::FULL_SCREEN);
        assert_eq!(handler.window().unwrap().size, (640, 480));

        // 3840x2160 at DPR 2.0 -> logical 1920x1080; available height is 1080 - 80 = 1000.
        // Preserving 16:9 within 1920x1000 -> 1778x1000, plus 80 controls -> (1778, 1080).
        handler.set_video_size(3840, 2160, WindowStates::NONE);
        assert_eq!(handler.window().unwrap().size, (1778, 1080));
    }

    #[test]
    fn fullscreen_screen_routing_and_window_replacement_release_holds() {
        let screens = vec![
            VideoScreen::new(0, "Left", ScreenRect::new(0, 0, 1920, 1080)),
            VideoScreen::new(1, "Right", ScreenRect::new(1920, 0, 1920, 1080)),
        ];
        let intf = QtIntfConfig {
            autoresize: false,
            fullscreen_screen_number: Some(1),
            has_wayland: false,
        };
        let mut handler = VideoWindowHandler::with_screens(Some(intf), screens);
        let win = VideoWindow {
            id: 42,
            position: (100, 100),
            screen_index: Some(0),
            ..VideoWindow::default()
        };
        handler.set_window(Some(win));

        handler.request_video_full_screen(None);
        handler.request_video_state(VLC_WINDOW_STATE_ABOVE);
        handler.process_queued_signals();

        let active = handler.window().unwrap();
        assert!(handler.is_video_full_screen());
        assert!(active.held_fullscreen);
        assert!(active.held_on_top);
        assert_eq!(active.screen_index, Some(1));
        assert_eq!(active.position, (1920, 0));
        assert_eq!(handler.last_win_screen(), Some(0));

        // Exiting fullscreen restores m_lastWinScreen on non-Wayland platforms.
        handler.set_video_full_screen(false);
        assert!(!handler.is_video_full_screen());
        assert!(!handler.window().unwrap().held_fullscreen);
        assert_eq!(handler.window().unwrap().screen_index, Some(0));

        // Replacing the window releases holds on the old window.
        let prev = handler
            .set_window(Some(VideoWindow {
                id: 99,
                ..VideoWindow::default()
            }))
            .expect("previous window returned");
        assert!(!prev.held_on_top);
        assert!(!prev.held_fullscreen);
    }

    #[test]
    fn invalid_window_device_pixel_ratio_returns_error() {
        let mut handler = VideoWindowHandler::new(None);
        let bad = VideoWindow {
            device_pixel_ratio: 0.0,
            ..VideoWindow::default()
        };
        assert!(matches!(
            handler.try_set_window(Some(bad)),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
