//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/video/VLCFullVideoViewWindow.m`.
//!
//! Upstream provenance:
//! - Source path: `modules/gui/macosx/windows/video/VLCFullVideoViewWindow.m` (and `VLCFullVideoViewWindow.h`)
//! - Upstream copyright: (C) 2023 VLC authors and VideoLAN (Author: Claudio Cambra)
//! - Upstream license: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Implements the macOS full-video-view window controller state machine:
//! full-size content view setup, titlebar autohide timer management clamped to
//! at least 1 second, fade-in/fade-out animation transitions, video titlebar
//! mode toggling, fullscreen controller notification handling, and mouse-exit
//! autohiding for both the window titlebar and video controls.

use crate::prelude::*;

/// Notification name posted when the video window should reveal fullscreen controls
/// (`VLCVideoWindowShouldShowFullscreenController`).
pub const VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER: &str =
    "VLCVideoWindowShouldShowFullscreenController";

/// VLC configuration variable name controlling cursor/titlebar autohide delay in ms.
pub const MOUSE_HIDE_TIMEOUT_VAR: &str = "mouse-hide-timeout";

/// Minimum titlebar autohide timeout enforced in seconds (`MAX(..., 1)`).
pub const MIN_AUTOHIDE_TIMEOUT_SEC: i64 = 1;

/// Default `"mouse-hide-timeout"` value in milliseconds when unconfigured.
pub const DEFAULT_MOUSE_HIDE_TIMEOUT_MS: i64 = 1_000;

/// Fade animation duration matching `VLCUIUnits.controlsFadeAnimationDuration` (`0.4f`).
pub const CONTROLS_FADE_ANIMATION_DURATION_SEC: f64 = 0.4;

/// Window style mask flag mirroring AppKit's `NSWindowStyleMaskFullSizeContentView` (`1 << 15`).
pub const WINDOW_STYLE_MASK_FULL_SIZE_CONTENT_VIEW: u32 = 1 << 15;

/// Selector label attached to the non-repeating autohide `NSTimer`.
pub const HIDE_TITLEBAR_TIMER_SELECTOR: &str = "hideTitleBar:";

/// Mirrors AppKit's `NSWindowTitleVisibility` states used by `VLCFullVideoViewWindow`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowTitleVisibility {
    #[default]
    Visible,
    Hidden,
}

/// 2D point in window coordinates (`NSPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct WindowPoint {
    pub x: f64,
    pub y: f64,
}

impl WindowPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D rectangle in window coordinates (`NSRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct WindowRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl WindowRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Mirrors `-[NSView mouse:inRect:]` / `NSPointInRect` bounds checking.
    pub fn contains_point(self, point: WindowPoint) -> bool {
        if self.width <= 0.0 || self.height <= 0.0 {
            return false;
        }
        point.x >= self.x
            && point.x < self.x + self.width
            && point.y >= self.y
            && point.y < self.y + self.height
    }
}

/// Direction of a titlebar alpha fade animation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TitlebarFadeTarget {
    Show,
    Hide,
}

/// Represents a scheduled `NSAnimationContext` fade transition on the titlebar view.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct TitlebarFadeAnimation {
    pub target: TitlebarFadeTarget,
    pub duration_sec: f64,
    pub target_alpha: f64,
}

/// Represents the non-repeating `_hideTitlebarTimer` (`NSTimer`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TitlebarAutohideTimer {
    pub valid: bool,
    pub interval_sec: i64,
    pub interval_tick: VlcTick,
    pub target_selector: &'static str,
    pub repeats: bool,
    pub generation: u64,
}

/// State and action sink representing `self.videoViewController` (`VLCMainVideoViewController`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoViewControllerState {
    pub mouse_on_controls: bool,
    pub view_hidden: bool,
    pub autohide_controls: bool,
    pub hide_controls_calls: u64,
}

impl VideoViewControllerState {
    /// Mirrors `[self.videoViewController hideControls]`.
    pub fn hide_controls(&mut self) {
        self.hide_controls_calls = self.hide_controls_calls.saturating_add(1);
    }
}

/// Computes `MAX(var_CreateGetInteger(getIntf(), "mouse-hide-timeout") / 1000, 1)`.
pub const fn compute_autohide_timeout_sec(mouse_hide_timeout_ms: i64) -> i64 {
    let sec = mouse_hide_timeout_ms / 1_000;
    if sec > MIN_AUTOHIDE_TIMEOUT_SEC {
        sec
    } else {
        MIN_AUTOHIDE_TIMEOUT_SEC
    }
}

/// Converts the clamped autohide timeout into a `VlcTick` duration.
pub const fn compute_autohide_timeout_tick(mouse_hide_timeout_ms: i64) -> VlcTick {
    vlc_tick_from_sec(compute_autohide_timeout_sec(mouse_hide_timeout_ms))
}

/// Pure-Rust model of `VLCFullVideoViewWindow` (`VLCVideoWindowCommon` subclass).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcFullVideoViewWindow {
    autohide_titlebar: bool,
    hide_titlebar_timer: Option<TitlebarAutohideTimer>,
    timer_generation: u64,
    is_fading_in: bool,
    pub title_visibility: WindowTitleVisibility,
    pub style_mask: u32,
    pub ignores_mouse_events: bool,
    pub accepts_mouse_moved_events: bool,
    pub toolbar_visible: bool,
    pub titlebar_appears_transparent: bool,
    pub titlebar_alpha: f64,
    pub is_in_native_fullscreen: bool,
    pub content_view_frame: WindowRect,
    pub mouse_hide_timeout_ms: i64,
    pub video_view_controller: VideoViewControllerState,
    pub registered_notifications: Vec<String>,
    pub base_setup_called: bool,
    pub super_mouse_exited_calls: u64,
    pub auto_complete_animations: bool,
    pub pending_animation: Option<TitlebarFadeAnimation>,
}

impl Default for VlcFullVideoViewWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcFullVideoViewWindow {
    /// Creates a new unconfigured `VlcFullVideoViewWindow` instance.
    pub fn new() -> Self {
        Self {
            autohide_titlebar: false,
            hide_titlebar_timer: None,
            timer_generation: 0,
            is_fading_in: false,
            title_visibility: WindowTitleVisibility::Visible,
            style_mask: 0,
            ignores_mouse_events: false,
            accepts_mouse_moved_events: false,
            toolbar_visible: true,
            titlebar_appears_transparent: false,
            titlebar_alpha: 1.0,
            is_in_native_fullscreen: false,
            content_view_frame: WindowRect::new(0.0, 0.0, 1280.0, 720.0),
            mouse_hide_timeout_ms: DEFAULT_MOUSE_HIDE_TIMEOUT_MS,
            video_view_controller: VideoViewControllerState::default(),
            registered_notifications: Vec::new(),
            base_setup_called: false,
            super_mouse_exited_calls: 0,
            auto_complete_animations: true,
            pending_animation: None,
        }
    }

    /// Returns whether titlebar autohiding (`_autohideTitlebar`) is enabled.
    pub const fn autohide_titlebar(&self) -> bool {
        self.autohide_titlebar
    }

    /// Returns whether the titlebar is currently fading in (`_isFadingIn`).
    pub const fn is_fading_in(&self) -> bool {
        self.is_fading_in
    }

    /// Returns the current autohide timer record, if any.
    pub fn hide_titlebar_timer(&self) -> Option<&TitlebarAutohideTimer> {
        self.hide_titlebar_timer.as_ref()
    }

    /// Returns `true` if `_hideTitlebarTimer` exists and is currently valid.
    pub fn has_valid_autohide_timer(&self) -> bool {
        self.hide_titlebar_timer
            .as_ref()
            .is_some_and(|timer| timer.valid)
    }

    /// Controls whether `NSAnimationContext` fade animations complete synchronously
    /// (`true`, default) or remain in-flight until [`Self::complete_pending_animation`].
    pub fn set_auto_complete_animations(&mut self, auto_complete: bool) {
        self.auto_complete_animations = auto_complete;
    }

    /// Mirrors `- (void)setup`.
    pub fn setup(&mut self) {
        self.base_setup_called = true;
        self.autohide_titlebar = false;

        if !self
            .registered_notifications
            .iter()
            .any(|name| name == VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER)
        {
            self.registered_notifications
                .push(VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER.to_owned());
        }

        self.title_visibility = WindowTitleVisibility::Hidden;
        self.style_mask |= WINDOW_STYLE_MASK_FULL_SIZE_CONTENT_VIEW;
        self.ignores_mouse_events = false;
        self.accepts_mouse_moved_events = true;
    }

    /// Mirrors `- (void)stopTitlebarAutohideTimer`.
    pub fn stop_titlebar_autohide_timer(&mut self) {
        if let Some(timer) = self.hide_titlebar_timer.as_mut() {
            timer.valid = false;
        }
    }

    /// Mirrors `- (void)startTitlebarAutohideTimer`.
    pub fn start_titlebar_autohide_timer(&mut self) {
        if self.has_valid_autohide_timer() {
            return;
        }

        let interval_sec = compute_autohide_timeout_sec(self.mouse_hide_timeout_ms);
        let interval_tick = compute_autohide_timeout_tick(self.mouse_hide_timeout_ms);
        self.timer_generation = self.timer_generation.saturating_add(1);

        self.hide_titlebar_timer = Some(TitlebarAutohideTimer {
            valid: true,
            interval_sec,
            interval_tick,
            target_selector: HIDE_TITLEBAR_TIMER_SELECTOR,
            repeats: false,
            generation: self.timer_generation,
        });
    }

    /// Mirrors `- (void)showTitleBar`.
    pub fn show_title_bar(&mut self) {
        self.stop_titlebar_autohide_timer();

        if !self.autohide_titlebar {
            self.pending_animation = None;
            self.is_fading_in = false;
            self.titlebar_alpha = 1.0;
            return;
        }

        self.is_fading_in = true;
        self.pending_animation = Some(TitlebarFadeAnimation {
            target: TitlebarFadeTarget::Show,
            duration_sec: CONTROLS_FADE_ANIMATION_DURATION_SEC,
            target_alpha: 1.0,
        });

        if self.auto_complete_animations {
            let _ = self.complete_pending_animation();
        }
    }

    /// Mirrors `- (void)hideTitleBar:(id)sender`.
    pub fn hide_title_bar(&mut self) {
        self.stop_titlebar_autohide_timer();

        if self.video_view_controller.mouse_on_controls
            || !self.autohide_titlebar
            || self.is_in_native_fullscreen
            || self.video_view_controller.view_hidden
            || !self.video_view_controller.autohide_controls
        {
            self.show_title_bar();
            return;
        }

        self.pending_animation = Some(TitlebarFadeAnimation {
            target: TitlebarFadeTarget::Hide,
            duration_sec: CONTROLS_FADE_ANIMATION_DURATION_SEC,
            target_alpha: 0.0,
        });

        if self.auto_complete_animations {
            let _ = self.complete_pending_animation();
        }
    }

    /// Completes any pending fade-in or fade-out animation and invokes its completion handler.
    pub fn complete_pending_animation(&mut self) -> bool {
        let Some(animation) = self.pending_animation.take() else {
            return false;
        };

        self.titlebar_alpha = animation.target_alpha;
        if animation.target == TitlebarFadeTarget::Show {
            self.is_fading_in = false;
            self.start_titlebar_autohide_timer();
        }
        true
    }

    /// Fires the active `_hideTitlebarTimer` if valid, invoking [`Self::hide_title_bar`].
    pub fn fire_autohide_timer(&mut self) -> bool {
        if !self.has_valid_autohide_timer() {
            return false;
        }
        self.hide_title_bar();
        true
    }

    /// Mirrors `- (void)enableVideoTitleBarMode`.
    pub fn enable_video_title_bar_mode(&mut self) {
        self.toolbar_visible = false;
        self.titlebar_appears_transparent = true;
        self.autohide_titlebar = true;
        self.show_title_bar();
    }

    /// Mirrors `- (void)disableVideoTitleBarMode`.
    pub fn disable_video_title_bar_mode(&mut self) {
        self.toolbar_visible = true;
        self.titlebar_appears_transparent = false;
        self.autohide_titlebar = false;
        self.show_title_bar();
    }

    /// Mirrors `- (void)shouldShowFullscreenController:(NSNotification *)aNotification`.
    pub fn should_show_fullscreen_controller(&mut self) {
        self.show_title_bar();
    }

    /// Dispatches a named notification if this window is observing it.
    pub fn dispatch_notification(&mut self, notification_name: &str) -> VlcResult<bool> {
        if notification_name.is_empty() {
            return Err(VlcError::InvalidArg(
                "notification name must not be empty".to_owned(),
            ));
        }

        if notification_name == VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER
            && self
                .registered_notifications
                .iter()
                .any(|n| n == notification_name)
        {
            self.should_show_fullscreen_controller();
            return Ok(true);
        }

        Ok(false)
    }

    /// Mirrors `- (void)mouseMoved:(NSEvent *)event`.
    pub fn mouse_moved(&mut self, location_in_window: WindowPoint) {
        // Upstream calls `[super mouseExited:event]` before checking window bounds.
        self.super_mouse_exited_calls = self.super_mouse_exited_calls.saturating_add(1);

        let mouse_outside_window = !self.content_view_frame.contains_point(location_in_window);

        if self.autohide_titlebar && mouse_outside_window {
            self.hide_title_bar();
        }

        if self.video_view_controller.autohide_controls && mouse_outside_window {
            self.video_view_controller.hide_controls();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_configures_window_flags_and_notification_observer() {
        let mut window = VlcFullVideoViewWindow::new();
        window.setup();

        assert!(window.base_setup_called);
        assert!(!window.autohide_titlebar());
        assert_eq!(window.title_visibility, WindowTitleVisibility::Hidden);
        assert_ne!(
            window.style_mask & WINDOW_STYLE_MASK_FULL_SIZE_CONTENT_VIEW,
            0
        );
        assert!(!window.ignores_mouse_events);
        assert!(window.accepts_mouse_moved_events);
        assert_eq!(
            window.registered_notifications,
            vec![VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER.to_owned()]
        );
    }

    #[test]
    fn autohide_timer_clamps_minimum_one_second_and_prevents_duplicates() {
        assert_eq!(compute_autohide_timeout_sec(-500), 1);
        assert_eq!(compute_autohide_timeout_sec(0), 1);
        assert_eq!(compute_autohide_timeout_sec(999), 1);
        assert_eq!(compute_autohide_timeout_sec(2_500), 2);
        assert_eq!(compute_autohide_timeout_tick(2_500), 2_000_000);

        let mut window = VlcFullVideoViewWindow::new();
        window.mouse_hide_timeout_ms = 250;
        window.start_titlebar_autohide_timer();

        let first = window.hide_titlebar_timer().expect("timer created").clone();
        assert!(first.valid);
        assert_eq!(first.interval_sec, 1);
        assert_eq!(first.interval_tick, CLOCK_FREQ);
        assert!(!first.repeats);

        // Calling start again while valid must be a no-op.
        window.mouse_hide_timeout_ms = 5_000;
        window.start_titlebar_autohide_timer();
        assert_eq!(window.hide_titlebar_timer(), Some(&first));

        window.stop_titlebar_autohide_timer();
        assert!(!window.has_valid_autohide_timer());
    }

    #[test]
    fn video_titlebar_mode_transitions_and_deferred_fade_completion() {
        let mut window = VlcFullVideoViewWindow::new();
        window.setup();
        window.set_auto_complete_animations(false);
        window.video_view_controller.autohide_controls = true;

        window.enable_video_title_bar_mode();
        assert!(!window.toolbar_visible);
        assert!(window.titlebar_appears_transparent);
        assert!(window.autohide_titlebar());
        assert!(window.is_fading_in());
        assert!(!window.has_valid_autohide_timer());

        assert!(window.complete_pending_animation());
        assert!(!window.is_fading_in());
        assert_eq!(window.titlebar_alpha, 1.0);
        assert!(window.has_valid_autohide_timer());

        // Firing the timer hides the titlebar since controls can autohide and mouse isn't on them.
        assert!(window.fire_autohide_timer());
        assert!(window.complete_pending_animation());
        assert_eq!(window.titlebar_alpha, 0.0);

        window.disable_video_title_bar_mode();
        assert!(window.toolbar_visible);
        assert!(!window.titlebar_appears_transparent);
        assert!(!window.autohide_titlebar());
        assert_eq!(window.titlebar_alpha, 1.0);
        assert!(!window.has_valid_autohide_timer());
    }

    #[test]
    fn hide_title_bar_guard_keeps_visible_and_mouse_moved_outside_hides() {
        let mut window = VlcFullVideoViewWindow::new();
        window.setup();
        window.content_view_frame = WindowRect::new(0.0, 0.0, 800.0, 600.0);
        window.video_view_controller.autohide_controls = true;
        window.video_view_controller.mouse_on_controls = true;
        window.enable_video_title_bar_mode();

        // Guard blocks hiding when mouse is on controls and re-shows titlebar.
        window.hide_title_bar();
        assert_eq!(window.titlebar_alpha, 1.0);
        assert!(window.has_valid_autohide_timer());

        // Move mouse inside window: no hide triggered, super mouseExited still recorded.
        window.video_view_controller.mouse_on_controls = false;
        window.mouse_moved(WindowPoint::new(100.0, 100.0));
        assert_eq!(window.super_mouse_exited_calls, 1);
        assert_eq!(window.titlebar_alpha, 1.0);
        assert_eq!(window.video_view_controller.hide_controls_calls, 0);

        // Move mouse outside window: hides both titlebar and video controls.
        window.mouse_moved(WindowPoint::new(800.0, 100.0));
        assert_eq!(window.super_mouse_exited_calls, 2);
        assert_eq!(window.titlebar_alpha, 0.0);
        assert_eq!(window.video_view_controller.hide_controls_calls, 1);

        // Fullscreen notification brings titlebar back.
        assert_eq!(
            window.dispatch_notification(VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER),
            Ok(true)
        );
        assert_eq!(window.titlebar_alpha, 1.0);
    }
}
