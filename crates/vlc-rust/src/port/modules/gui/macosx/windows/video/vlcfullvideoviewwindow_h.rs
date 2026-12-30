//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/windows/video/VLCFullVideoViewWindow.h`
//!
//! Upstream provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later version.
//!
//! Defines the `VLCFullVideoViewWindow` interface (extending `VLCVideoWindowCommon`)
//! and its deterministic pure-Rust titlebar visibility and autohide timer state machine.

use crate::prelude::*;

/// Minimum autohide timeout enforced for the full-video-view titlebar (1 second).
pub const MIN_TITLEBAR_AUTOHIDE_TIMEOUT: VlcTick = vlc_tick_from_sec(1);

/// Default `mouse-hide-timeout` in milliseconds when not explicitly configured.
pub const DEFAULT_MOUSE_HIDE_TIMEOUT_MS: i64 = 1_000;

/// Notification name mirroring `VLCVideoWindowShouldShowFullscreenController`.
pub const VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER: &str =
    "VLCVideoWindowShouldShowFullscreenController";

/// Window title visibility mode mirroring Cocoa `NSWindowTitleVisibility`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TitleVisibility {
    Visible,
    #[default]
    Hidden,
}

/// Window interaction and style flags initialized during `VLCFullVideoViewWindow` setup.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FullVideoWindowFlags {
    pub title_visibility: TitleVisibility,
    pub full_size_content_view: bool,
    pub ignores_mouse_events: bool,
    pub accepts_mouse_moved_events: bool,
    pub toolbar_visible: bool,
    pub titlebar_appears_transparent: bool,
}

impl Default for FullVideoWindowFlags {
    fn default() -> Self {
        Self {
            title_visibility: TitleVisibility::Hidden,
            full_size_content_view: true,
            ignores_mouse_events: false,
            accepts_mouse_moved_events: true,
            toolbar_visible: true,
            titlebar_appears_transparent: false,
        }
    }
}

/// Deterministic state of the non-repeating titlebar autohide timer.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TitlebarAutohideTimer {
    pub active: bool,
    pub duration: VlcTick,
    pub remaining: VlcTick,
}

impl TitlebarAutohideTimer {
    /// Starts the one-shot timer if it is not already active, clamping `timeout`
    /// to at least [`MIN_TITLEBAR_AUTOHIDE_TIMEOUT`].
    pub fn start(&mut self, timeout: VlcTick) -> bool {
        if self.active {
            return false;
        }
        let clamped = if timeout < MIN_TITLEBAR_AUTOHIDE_TIMEOUT {
            MIN_TITLEBAR_AUTOHIDE_TIMEOUT
        } else {
            timeout
        };
        self.active = true;
        self.duration = clamped;
        self.remaining = clamped;
        true
    }

    /// Invalidates and clears the autohide timer.
    pub fn stop(&mut self) {
        self.active = false;
        self.remaining = 0;
    }

    /// Advances the timer by `elapsed` ticks; returns `true` when it fires.
    pub fn advance(&mut self, elapsed: VlcTick) -> bool {
        if !self.active || elapsed <= 0 {
            return false;
        }
        if elapsed >= self.remaining {
            self.stop();
            true
        } else {
            self.remaining -= elapsed;
            false
        }
    }
}

/// External video-view and fullscreen context consulted before hiding the titlebar.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoWindowCommonState {
    pub mouse_on_controls: bool,
    pub is_in_native_fullscreen: bool,
    pub video_view_hidden: bool,
    pub autohide_controls: bool,
    pub mouse_hide_timeout: VlcTick,
}

impl Default for VideoWindowCommonState {
    fn default() -> Self {
        Self {
            mouse_on_controls: false,
            is_in_native_fullscreen: false,
            video_view_hidden: false,
            autohide_controls: true,
            mouse_hide_timeout: vlc_tick_from_ms(DEFAULT_MOUSE_HIDE_TIMEOUT_MS),
        }
    }
}

/// Pure-Rust trait matching the Objective-C interface declared in `VLCFullVideoViewWindow.h`:
///
/// - `- (void)stopTitlebarAutohideTimer;`
/// - `- (void)startTitlebarAutohideTimer;`
/// - `- (void)showTitleBar;`
/// - `- (void)hideTitleBar:(id)sender;`
/// - `- (void)enableVideoTitleBarMode;`
/// - `- (void)disableVideoTitleBarMode;`
pub trait VlcFullVideoViewWindowOps {
    fn stop_titlebar_autohide_timer(&mut self);
    fn start_titlebar_autohide_timer(&mut self);
    fn show_title_bar(&mut self);
    fn hide_title_bar(&mut self, sender: Option<&str>);
    fn enable_video_title_bar_mode(&mut self);
    fn disable_video_title_bar_mode(&mut self);
}

/// Pure-Rust representation of `VLCFullVideoViewWindow : VLCVideoWindowCommon`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCFullVideoViewWindow {
    pub common: VideoWindowCommonState,
    pub flags: FullVideoWindowFlags,
    pub autohide_titlebar: bool,
    pub hide_titlebar_timer: TitlebarAutohideTimer,
    pub is_fading_in: bool,
    pub titlebar_alpha: f32,
    pub last_hide_sender: Option<String>,
    pub controls_hidden: bool,
}

impl Default for VLCFullVideoViewWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCFullVideoViewWindow {
    /// Creates a new `VLCFullVideoViewWindow` initialized as in `setup`.
    pub fn new() -> Self {
        Self {
            common: VideoWindowCommonState::default(),
            flags: FullVideoWindowFlags::default(),
            autohide_titlebar: false,
            hide_titlebar_timer: TitlebarAutohideTimer::default(),
            is_fading_in: false,
            titlebar_alpha: 1.0,
            last_hide_sender: None,
            controls_hidden: false,
        }
    }

    /// Re-applies initial window setup defaults (`- (void)setup`).
    pub fn setup(&mut self) {
        self.autohide_titlebar = false;
        self.hide_titlebar_timer.stop();
        self.is_fading_in = false;
        self.titlebar_alpha = 1.0;
        self.flags.title_visibility = TitleVisibility::Hidden;
        self.flags.full_size_content_view = true;
        self.flags.ignores_mouse_events = false;
        self.flags.accepts_mouse_moved_events = true;
    }

    /// Updates the configured `mouse-hide-timeout` in milliseconds.
    pub fn set_mouse_hide_timeout_ms(&mut self, timeout_ms: i64) {
        self.common.mouse_hide_timeout = vlc_tick_from_ms(timeout_ms.max(0));
    }

    /// Invalidates the titlebar autohide timer (`stopTitlebarAutohideTimer`).
    pub fn stop_titlebar_autohide_timer(&mut self) {
        self.hide_titlebar_timer.stop();
    }

    /// Starts the titlebar autohide timer (`startTitlebarAutohideTimer`).
    pub fn start_titlebar_autohide_timer(&mut self) {
        self.hide_titlebar_timer.start(self.common.mouse_hide_timeout);
    }

    /// Shows the titlebar and arms the autohide timer when video-titlebar mode is active
    /// (`showTitleBar`).
    pub fn show_title_bar(&mut self) {
        self.stop_titlebar_autohide_timer();

        if !self.autohide_titlebar {
            self.is_fading_in = false;
            self.titlebar_alpha = 1.0;
            return;
        }

        self.is_fading_in = true;
        self.titlebar_alpha = 1.0;
        self.is_fading_in = false;
        self.start_titlebar_autohide_timer();
    }

    /// Hides the titlebar unless guard conditions require keeping it visible
    /// (`hideTitleBar:`).
    pub fn hide_title_bar(&mut self, sender: Option<&str>) {
        self.stop_titlebar_autohide_timer();
        self.last_hide_sender = sender.map(str::to_owned);

        if self.common.mouse_on_controls
            || !self.autohide_titlebar
            || self.common.is_in_native_fullscreen
            || self.common.video_view_hidden
            || !self.common.autohide_controls
        {
            self.show_title_bar();
            return;
        }

        self.is_fading_in = false;
        self.titlebar_alpha = 0.0;
    }

    /// Enables transparent autohiding video-titlebar mode (`enableVideoTitleBarMode`).
    pub fn enable_video_title_bar_mode(&mut self) {
        self.flags.toolbar_visible = false;
        self.flags.titlebar_appears_transparent = true;
        self.autohide_titlebar = true;
        self.show_title_bar();
    }

    /// Restores standard toolbar and permanently visible titlebar (`disableVideoTitleBarMode`).
    pub fn disable_video_title_bar_mode(&mut self) {
        self.flags.toolbar_visible = true;
        self.flags.titlebar_appears_transparent = false;
        self.autohide_titlebar = false;
        self.show_title_bar();
    }

    /// Advances the autohide timer and triggers `hide_title_bar` if it expires.
    pub fn advance_autohide_timer(&mut self, elapsed: VlcTick) -> bool {
        if self.hide_titlebar_timer.advance(elapsed) {
            self.hide_title_bar(Some("NSTimer"));
            true
        } else {
            false
        }
    }

    /// Handles pointer motion leaving the window bounds (`mouseMoved:`).
    pub fn handle_mouse_moved(&mut self, mouse_outside_window: bool) {
        if self.autohide_titlebar && mouse_outside_window {
            self.hide_title_bar(Some("mouseMoved"));
        }
        if self.common.autohide_controls && mouse_outside_window {
            self.controls_hidden = true;
        } else if !mouse_outside_window {
            self.controls_hidden = false;
        }
    }

    /// Handles `VLCVideoWindowShouldShowFullscreenController` notification.
    pub fn should_show_fullscreen_controller(&mut self) {
        self.show_title_bar();
    }
}

impl VlcFullVideoViewWindowOps for VLCFullVideoViewWindow {
    fn stop_titlebar_autohide_timer(&mut self) {
        VLCFullVideoViewWindow::stop_titlebar_autohide_timer(self);
    }

    fn start_titlebar_autohide_timer(&mut self) {
        VLCFullVideoViewWindow::start_titlebar_autohide_timer(self);
    }

    fn show_title_bar(&mut self) {
        VLCFullVideoViewWindow::show_title_bar(self);
    }

    fn hide_title_bar(&mut self, sender: Option<&str>) {
        VLCFullVideoViewWindow::hide_title_bar(self, sender);
    }

    fn enable_video_title_bar_mode(&mut self) {
        VLCFullVideoViewWindow::enable_video_title_bar_mode(self);
    }

    fn disable_video_title_bar_mode(&mut self) {
        VLCFullVideoViewWindow::disable_video_title_bar_mode(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_defaults_and_mode_toggle() {
        let mut win = VLCFullVideoViewWindow::new();
        assert!(!win.autohide_titlebar);
        assert_eq!(win.flags.title_visibility, TitleVisibility::Hidden);
        assert!(win.flags.full_size_content_view);
        assert!(win.flags.accepts_mouse_moved_events);
        assert!(!win.flags.ignores_mouse_events);
        assert_eq!(win.titlebar_alpha, 1.0);

        win.enable_video_title_bar_mode();
        assert!(win.autohide_titlebar);
        assert!(!win.flags.toolbar_visible);
        assert!(win.flags.titlebar_appears_transparent);
        assert!(win.hide_titlebar_timer.active);
        assert_eq!(win.titlebar_alpha, 1.0);

        win.disable_video_title_bar_mode();
        assert!(!win.autohide_titlebar);
        assert!(win.flags.toolbar_visible);
        assert!(!win.flags.titlebar_appears_transparent);
        assert!(!win.hide_titlebar_timer.active);
        assert_eq!(win.titlebar_alpha, 1.0);
    }

    #[test]
    fn autohide_timer_clamps_minimum_one_second_and_fires() {
        let mut win = VLCFullVideoViewWindow::new();
        win.set_mouse_hide_timeout_ms(250);
        win.enable_video_title_bar_mode();

        assert!(win.hide_titlebar_timer.active);
        assert_eq!(win.hide_titlebar_timer.duration, MIN_TITLEBAR_AUTOHIDE_TIMEOUT);

        // Starting again while active must be a no-op.
        assert!(!win.hide_titlebar_timer.start(vlc_tick_from_sec(5)));
        assert_eq!(win.hide_titlebar_timer.duration, MIN_TITLEBAR_AUTOHIDE_TIMEOUT);

        assert!(!win.advance_autohide_timer(vlc_tick_from_ms(400)));
        assert_eq!(win.titlebar_alpha, 1.0);

        assert!(win.advance_autohide_timer(vlc_tick_from_ms(600)));
        assert!(!win.hide_titlebar_timer.active);
        assert_eq!(win.titlebar_alpha, 0.0);
        assert_eq!(win.last_hide_sender.as_deref(), Some("NSTimer"));
    }

    #[test]
    fn hide_title_bar_respects_guard_conditions() {
        let mut win = VLCFullVideoViewWindow::new();
        win.enable_video_title_bar_mode();

        win.common.mouse_on_controls = true;
        win.hide_title_bar(Some("timer"));
        assert_eq!(win.titlebar_alpha, 1.0);
        assert!(win.hide_titlebar_timer.active);

        win.common.mouse_on_controls = false;
        win.common.is_in_native_fullscreen = true;
        win.hide_title_bar(Some("timer"));
        assert_eq!(win.titlebar_alpha, 1.0);

        win.common.is_in_native_fullscreen = false;
        win.hide_title_bar(Some("timer"));
        assert_eq!(win.titlebar_alpha, 0.0);
        assert!(!win.hide_titlebar_timer.active);
    }

    #[test]
    fn trait_dispatch_and_mouse_outside_window_behave_consistently() {
        let mut win = VLCFullVideoViewWindow::new();
        let ops: &mut dyn VlcFullVideoViewWindowOps = &mut win;
        ops.enable_video_title_bar_mode();
        ops.stop_titlebar_autohide_timer();
        assert!(!win.hide_titlebar_timer.active);

        win.handle_mouse_moved(true);
        assert_eq!(win.titlebar_alpha, 0.0);
        assert!(win.controls_hidden);

        win.should_show_fullscreen_controller();
        assert_eq!(win.titlebar_alpha, 1.0);
        assert!(win.hide_titlebar_timer.active);
    }
}
