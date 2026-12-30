//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/video/VLCVideoWindowCommon.h`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/windows/video/VLCVideoWindowCommon.h`
//! - Copyright (C) 2012-2014 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, David Fuhrmann
//! - License: GPL-2.0-or-later
//!
//! Common window interface, notification identifiers, geometry primitives, and
//! fullscreen / window-level state contracts shared by the macOS main window,
//! detached video window, and extra video windows.

use std::collections::VecDeque;

use crate::prelude::{VlcError, VlcResult};

/// Notification posted when the video window should reveal its fullscreen controller.
///
/// Mirrors `extern NSString *VLCVideoWindowShouldShowFullscreenController;`.
pub const VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER: &str =
    "VLCVideoWindowShouldShowFullscreenController";

/// Notification posted after the video window completes entering fullscreen.
///
/// Mirrors `extern NSString *VLCVideoWindowDidEnterFullscreen;`.
pub const VLC_VIDEO_WINDOW_DID_ENTER_FULLSCREEN: &str = "VLCVideoWindowDidEnterFullscreen";

/// Notification posted when the window should show its inline playback controller.
///
/// Mirrors `extern NSString *VLCWindowShouldShowController;`.
pub const VLC_WINDOW_SHOULD_SHOW_CONTROLLER: &str = "VLCWindowShouldShowController";

/// Minimal height (in points) enforced for `VLCVideoWindowCommon` instances.
///
/// Mirrors `extern const CGFloat VLCVideoWindowCommonMinimalHeight;` (70.0 pt).
pub const VLC_VIDEO_WINDOW_COMMON_MINIMAL_HEIGHT: f64 = 70.0;

/// Standard AppKit-compatible window level type (`NSInteger`).
pub type WindowLevel = isize;

/// Normal desktop window level (`NSNormalWindowLevel = 0`).
pub const NORMAL_WINDOW_LEVEL: WindowLevel = 0;

/// Floating / always-on-top window level (`NSFloatingWindowLevel = 3`).
pub const FLOATING_WINDOW_LEVEL: WindowLevel = 3;

/// Window collection behavior for native macOS fullscreen support.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FullscreenCollectionBehavior {
    /// Native fullscreen disabled (`NSWindowCollectionBehaviorFullScreenNone`).
    #[default]
    FullScreenNone,
    /// Native fullscreen primary window (`NSWindowCollectionBehaviorFullScreenPrimary`).
    FullScreenPrimary,
}

/// Pure-Rust representation of an AppKit `NSRect` (`origin` + `size`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WindowRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl WindowRect {
    /// Creates a new `WindowRect`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` if either dimension is non-positive or non-finite.
    pub fn is_empty(&self) -> bool {
        !self.width.is_finite()
            || !self.height.is_finite()
            || self.width <= 0.0
            || self.height <= 0.0
    }

    /// Returns a copy of this rect whose height is at least `VLC_VIDEO_WINDOW_COMMON_MINIMAL_HEIGHT`.
    pub fn clamped_to_minimal_height(self) -> Self {
        let clamped_height = if self.height.is_finite() {
            self.height.max(VLC_VIDEO_WINDOW_COMMON_MINIMAL_HEIGHT)
        } else {
            VLC_VIDEO_WINDOW_COMMON_MINIMAL_HEIGHT
        };
        Self {
            height: clamped_height,
            ..self
        }
    }
}

/// Pure-Rust representation of an `NSNotification` dispatched to or from the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowNotification {
    pub name: String,
    pub object_id: Option<u64>,
}

impl WindowNotification {
    /// Creates a new notification with an optional sender identifier.
    pub fn new(name: impl Into<String>, object_id: Option<u64>) -> Self {
        Self {
            name: name.into(),
            object_id,
        }
    }
}

/// Pure-Rust projection of `@class VLCMainVideoViewController` referenced by the header.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoViewControllerState {
    pub view_hidden: bool,
    pub display_library_controls: bool,
    pub reshape_count: usize,
}

/// Pure-Rust projection of `@class VLCPlayerController` referenced by the header.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlayerControllerState {
    pub active_video_playback: bool,
    pub fullscreen: bool,
    pub video_on_top: bool,
    pub video_tracks_enabled: bool,
    pub current_media_is_audio_only: bool,
}

/// Pure-Rust projection of the `VLCWindow` base class inherited by `VLCVideoWindowCommon`.
#[derive(Debug, Clone, PartialEq)]
pub struct BaseVideoWindowState {
    pub window_id: u64,
    pub title: String,
    pub frame: WindowRect,
    pub level: WindowLevel,
    pub can_become_key_window: bool,
    pub can_become_main_window: bool,
    pub has_active_video: bool,
    pub fullscreen: bool,
    pub is_in_native_fullscreen: bool,
    pub movable_by_window_background: bool,
    pub visible: bool,
    pub collection_behavior: FullscreenCollectionBehavior,
}

impl Default for BaseVideoWindowState {
    fn default() -> Self {
        Self {
            window_id: 1,
            title: String::from("VLC media player"),
            frame: WindowRect::new(0.0, 0.0, 640.0, 360.0),
            level: NORMAL_WINDOW_LEVEL,
            can_become_key_window: false,
            can_become_main_window: false,
            has_active_video: false,
            fullscreen: false,
            is_in_native_fullscreen: false,
            movable_by_window_background: false,
            visible: false,
            collection_behavior: FullscreenCollectionBehavior::FullScreenNone,
        }
    }
}

/// Interface contract mirroring `@interface VLCVideoWindowCommon : VLCWindow <NSWindowDelegate, NSAnimationDelegate>`.
pub trait VlcVideoWindowCommonApi {
    /// Initializes window observers, controller bindings, and collection behavior.
    fn setup(&mut self);

    /// Updates the desired window level (e.g., normal vs. floating) while preserving
    /// restoration state across fullscreen and miniaturized transitions.
    fn set_window_level(&mut self, state: WindowLevel);

    /// Enters fullscreen mode, optionally animating the transition.
    fn enter_fullscreen_with_animation(&mut self, animation: bool) -> VlcResult<()>;

    /// Exits fullscreen mode, optionally animating the transition.
    fn leave_fullscreen_with_animation(&mut self, animation: bool) -> VlcResult<()>;

    /// `NSWindowDelegate` hook invoked immediately before native fullscreen entry begins.
    fn window_will_enter_full_screen(&mut self, notification: &WindowNotification);

    /// `NSWindowDelegate` hook invoked immediately after native fullscreen entry completes.
    fn window_did_enter_full_screen(&mut self, notification: &WindowNotification);

    /// `NSWindowDelegate` hook invoked immediately before native fullscreen exit begins.
    fn window_will_exit_full_screen(&mut self, notification: &WindowNotification);
}

/// Common video window state and lifecycle implementation for main, detached, and extra
/// macOS video windows.
///
/// Mirrors `@interface VLCVideoWindowCommon : VLCWindow <NSWindowDelegate, NSAnimationDelegate>`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVideoWindowCommon {
    /// Base `VLCWindow` state.
    pub base: BaseVideoWindowState,
    /// `@property (nonatomic, strong) IBOutlet VLCMainVideoViewController* videoViewController;`
    pub video_view_controller: Option<VideoViewControllerState>,
    /// `@property (readonly) BOOL inFullscreenTransition;`
    in_fullscreen_transition: bool,
    /// `@property (readonly) BOOL windowShouldExitFullscreenWhenFinished;`
    window_should_exit_fullscreen_when_finished: bool,
    /// `@property (readwrite, assign) NSRect previousSavedFrame;`
    pub previous_saved_frame: WindowRect,
    /// `@property (readonly) VLCPlayerController *playerController;`
    player_controller: PlayerControllerState,
    /// Saved window level restored when exiting fullscreen or deminiaturizing.
    original_level: WindowLevel,
    /// Frame captured prior to entering native Lion fullscreen.
    frame_before_native_fullscreen: WindowRect,
    /// Whether `video-on-top` was enabled prior to fullscreen entry.
    was_float_on_top_before_fullscreen: bool,
    /// Whether `macosx-nativefullscreenmode` is enabled for `setup`.
    native_fullscreen_mode: bool,
    /// Whether `video-wallpaper` mode suppresses level changes.
    video_wallpaper_mode: bool,
    /// Whether `setup` has already initialized the window.
    is_setup: bool,
    /// Notifications emitted during state transitions.
    emitted_notifications: VecDeque<WindowNotification>,
}

impl Default for VlcVideoWindowCommon {
    fn default() -> Self {
        let base = BaseVideoWindowState::default();
        let initial_frame = base.frame;
        Self {
            base,
            video_view_controller: None,
            in_fullscreen_transition: false,
            window_should_exit_fullscreen_when_finished: false,
            previous_saved_frame: initial_frame,
            player_controller: PlayerControllerState::default(),
            original_level: NORMAL_WINDOW_LEVEL,
            frame_before_native_fullscreen: initial_frame,
            was_float_on_top_before_fullscreen: false,
            native_fullscreen_mode: true,
            video_wallpaper_mode: false,
            is_setup: false,
            emitted_notifications: VecDeque::new(),
        }
    }
}

impl VlcVideoWindowCommon {
    /// Creates a new `VlcVideoWindowCommon` with the given window identifier and initial frame.
    ///
    /// Enforces `VLC_VIDEO_WINDOW_COMMON_MINIMAL_HEIGHT` on the initial frame.
    pub fn new(window_id: u64, initial_frame: WindowRect) -> Self {
        let clamped_frame = initial_frame.clamped_to_minimal_height();
        let mut window = Self::default();
        window.base.window_id = window_id;
        window.base.frame = clamped_frame;
        window.previous_saved_frame = clamped_frame;
        window.frame_before_native_fullscreen = clamped_frame;
        window
    }

    /// Returns `@property (readonly) BOOL inFullscreenTransition;`.
    pub const fn in_fullscreen_transition(&self) -> bool {
        self.in_fullscreen_transition
    }

    /// Returns `@property (readonly) BOOL windowShouldExitFullscreenWhenFinished;`.
    pub const fn window_should_exit_fullscreen_when_finished(&self) -> bool {
        self.window_should_exit_fullscreen_when_finished
    }

    /// Returns a shared reference to `@property (readonly) VLCPlayerController *playerController;`.
    pub const fn player_controller(&self) -> &PlayerControllerState {
        &self.player_controller
    }

    /// Updates player controller state for testing or host synchronization.
    pub fn player_controller_mut(&mut self) -> &mut PlayerControllerState {
        &mut self.player_controller
    }

    /// Configures whether native macOS fullscreen mode is active during `setup`.
    pub fn set_native_fullscreen_mode(&mut self, enabled: bool) {
        self.native_fullscreen_mode = enabled;
    }

    /// Configures whether video-wallpaper mode suppresses window-level updates.
    pub fn set_video_wallpaper_mode(&mut self, enabled: bool) {
        self.video_wallpaper_mode = enabled;
    }

    /// Returns `true` if `setup` has been executed.
    pub const fn is_setup(&self) -> bool {
        self.is_setup
    }

    /// Returns the saved pre-fullscreen/pre-miniaturize window level.
    pub const fn original_level(&self) -> WindowLevel {
        self.original_level
    }

    /// Drains all notifications emitted by the window in FIFO order.
    pub fn drain_notifications(&mut self) -> Vec<WindowNotification> {
        self.emitted_notifications.drain(..).collect()
    }

    /// Completes native fullscreen exit (`windowDidExitFullScreen:`), restoring window level.
    pub fn window_did_exit_full_screen(&mut self, _notification: &WindowNotification) {
        self.in_fullscreen_transition = false;
        self.base.is_in_native_fullscreen = false;
        self.base.level = self.original_level;
    }

    fn post_notification(&mut self, name: &str) {
        self.emitted_notifications
            .push_back(WindowNotification::new(name, Some(self.base.window_id)));
    }
}

impl VlcVideoWindowCommonApi for VlcVideoWindowCommon {
    fn setup(&mut self) {
        if self.video_view_controller.is_none() {
            self.video_view_controller = Some(VideoViewControllerState::default());
        }

        self.base.movable_by_window_background = true;
        self.base.can_become_key_window = true;
        self.base.frame = self.base.frame.clamped_to_minimal_height();
        self.base.collection_behavior = if self.native_fullscreen_mode {
            FullscreenCollectionBehavior::FullScreenPrimary
        } else {
            FullscreenCollectionBehavior::FullScreenNone
        };
        self.is_setup = true;
    }

    fn set_window_level(&mut self, state: WindowLevel) {
        if self.video_wallpaper_mode || self.base.level < NORMAL_WINDOW_LEVEL {
            return;
        }

        if !self.base.fullscreen && !self.in_fullscreen_transition {
            self.base.level = state;
        }

        self.original_level = state;
    }

    fn enter_fullscreen_with_animation(&mut self, _animation: bool) -> VlcResult<()> {
        if !self.is_setup {
            return Err(VlcError::InvalidArg(String::from(
                "VlcVideoWindowCommon::setup must be called before entering fullscreen",
            )));
        }

        if self.base.fullscreen {
            self.base.visible = false;
            return Ok(());
        }

        let current_level = self.base.level;
        self.base.level = NORMAL_WINDOW_LEVEL;
        self.original_level = current_level;
        self.previous_saved_frame = self.base.frame;

        if let Some(controller) = self.video_view_controller.as_mut() {
            controller.view_hidden = false;
            controller.display_library_controls = false;
        }

        self.in_fullscreen_transition = false;
        self.base.fullscreen = true;
        self.base.can_become_key_window = true;
        self.base.can_become_main_window = true;
        self.player_controller.fullscreen = true;
        self.post_notification(VLC_VIDEO_WINDOW_DID_ENTER_FULLSCREEN);

        if self.base.has_active_video {
            let view_hidden = self
                .video_view_controller
                .as_ref()
                .is_some_and(|c| c.view_hidden);
            if !view_hidden {
                self.post_notification(VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER);
            }
        }

        Ok(())
    }

    fn leave_fullscreen_with_animation(&mut self, _animation: bool) -> VlcResult<()> {
        if !self.base.fullscreen && !self.in_fullscreen_transition {
            return Ok(());
        }

        self.base.fullscreen = false;
        self.in_fullscreen_transition = false;
        self.base.is_in_native_fullscreen = false;
        self.player_controller.fullscreen = false;
        self.base.frame = self.previous_saved_frame.clamped_to_minimal_height();
        self.base.level = self.original_level;
        self.base.movable_by_window_background = true;
        self.base.visible = true;

        Ok(())
    }

    fn window_will_enter_full_screen(&mut self, _notification: &WindowNotification) {
        self.window_should_exit_fullscreen_when_finished =
            self.player_controller.active_video_playback;

        let current_level = self.base.level;
        self.base.level = NORMAL_WINDOW_LEVEL;
        self.original_level = current_level;

        self.in_fullscreen_transition = true;
        self.player_controller.fullscreen = true;
        self.frame_before_native_fullscreen = self.base.frame;
        self.previous_saved_frame = self.base.frame;

        if self.base.has_active_video {
            self.was_float_on_top_before_fullscreen = self.player_controller.video_on_top;
            self.player_controller.video_on_top = false;
        }

        self.base.movable_by_window_background = false;
    }

    fn window_did_enter_full_screen(&mut self, _notification: &WindowNotification) {
        self.base.fullscreen = true;
        self.base.is_in_native_fullscreen = true;
        self.in_fullscreen_transition = false;

        if self.base.has_active_video {
            let view_hidden = self
                .video_view_controller
                .as_ref()
                .is_some_and(|c| c.view_hidden);
            if !view_hidden {
                self.post_notification(VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER);
            }
        }

        if let Some(controller) = self.video_view_controller.as_mut() {
            controller.reshape_count += 1;
        }

        self.post_notification(VLC_VIDEO_WINDOW_DID_ENTER_FULLSCREEN);
    }

    fn window_will_exit_full_screen(&mut self, _notification: &WindowNotification) {
        self.in_fullscreen_transition = true;
        self.base.fullscreen = false;

        if self.base.has_active_video {
            self.player_controller.fullscreen = false;
            if self.was_float_on_top_before_fullscreen {
                self.player_controller.video_on_top = true;
            }
        }

        self.base.frame = self
            .frame_before_native_fullscreen
            .clamped_to_minimal_height();
        self.base.movable_by_window_background = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_minimal_height_clamp() {
        assert_eq!(
            VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER,
            "VLCVideoWindowShouldShowFullscreenController"
        );
        assert_eq!(
            VLC_VIDEO_WINDOW_DID_ENTER_FULLSCREEN,
            "VLCVideoWindowDidEnterFullscreen"
        );
        assert_eq!(
            VLC_WINDOW_SHOULD_SHOW_CONTROLLER,
            "VLCWindowShouldShowController"
        );
        assert_eq!(VLC_VIDEO_WINDOW_COMMON_MINIMAL_HEIGHT, 70.0);

        let tiny = WindowRect::new(10.0, 20.0, 320.0, 24.0);
        let clamped = tiny.clamped_to_minimal_height();
        assert_eq!(clamped.height, 70.0);
        assert_eq!(clamped.width, 320.0);
    }

    #[test]
    fn setup_initializes_controller_and_collection_behavior() {
        let mut win = VlcVideoWindowCommon::new(42, WindowRect::new(0.0, 0.0, 800.0, 40.0));
        win.set_native_fullscreen_mode(false);
        win.setup();

        assert!(win.is_setup());
        assert!(win.video_view_controller.is_some());
        assert!(win.base.movable_by_window_background);
        assert!(win.base.can_become_key_window);
        assert_eq!(win.base.frame.height, VLC_VIDEO_WINDOW_COMMON_MINIMAL_HEIGHT);
        assert_eq!(
            win.base.collection_behavior,
            FullscreenCollectionBehavior::FullScreenNone
        );
    }

    #[test]
    fn window_level_is_preserved_across_native_fullscreen_cycle() {
        let mut win = VlcVideoWindowCommon::new(7, WindowRect::new(50.0, 50.0, 1280.0, 720.0));
        win.setup();
        win.base.has_active_video = true;
        win.player_controller_mut().active_video_playback = true;
        win.player_controller_mut().video_on_top = true;
        win.set_window_level(FLOATING_WINDOW_LEVEL);
        assert_eq!(win.base.level, FLOATING_WINDOW_LEVEL);

        let notif = WindowNotification::new("NSWindowWillEnterFullScreenNotification", Some(7));
        win.window_will_enter_full_screen(&notif);
        assert!(win.in_fullscreen_transition());
        assert!(win.window_should_exit_fullscreen_when_finished());
        assert_eq!(win.base.level, NORMAL_WINDOW_LEVEL);
        assert!(!win.base.movable_by_window_background);
        assert!(!win.player_controller().video_on_top);

        // Changing level while transitioning updates saved original_level without breaking fullscreen level.
        win.set_window_level(FLOATING_WINDOW_LEVEL + 1);
        assert_eq!(win.base.level, NORMAL_WINDOW_LEVEL);
        assert_eq!(win.original_level(), FLOATING_WINDOW_LEVEL + 1);

        win.window_did_enter_full_screen(&notif);
        assert!(!win.in_fullscreen_transition());
        assert!(win.base.fullscreen);
        assert!(win.base.is_in_native_fullscreen);
        let events = win.drain_notifications();
        assert_eq!(events.len(), 2);
        assert_eq!(
            events[0].name,
            VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER
        );
        assert_eq!(events[1].name, VLC_VIDEO_WINDOW_DID_ENTER_FULLSCREEN);

        win.window_will_exit_full_screen(&notif);
        assert!(win.in_fullscreen_transition());
        assert!(!win.base.fullscreen);
        assert!(win.player_controller().video_on_top);
        assert!(win.base.movable_by_window_background);

        win.window_did_exit_full_screen(&notif);
        assert!(!win.in_fullscreen_transition());
        assert_eq!(win.base.level, FLOATING_WINDOW_LEVEL + 1);
    }

    #[test]
    fn non_native_fullscreen_requires_setup_and_restores_on_leave() {
        let mut win = VlcVideoWindowCommon::new(9, WindowRect::new(0.0, 0.0, 640.0, 480.0));
        assert!(win.enter_fullscreen_with_animation(false).is_err());

        win.setup();
        win.base.has_active_video = true;
        win.enter_fullscreen_with_animation(true)
            .expect("setup completed");
        assert!(win.base.fullscreen);
        assert!(win.player_controller().fullscreen);

        win.leave_fullscreen_with_animation(false)
            .expect("leave fullscreen succeeds");
        assert!(!win.base.fullscreen);
        assert!(!win.player_controller().fullscreen);
        assert_eq!(win.base.frame.height, 480.0);
    }
}
