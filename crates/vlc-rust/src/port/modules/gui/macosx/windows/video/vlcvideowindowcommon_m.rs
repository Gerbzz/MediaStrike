//! Pure-Rust port of `modules/gui/macosx/windows/video/VLCVideoWindowCommon.m`
//! (and its companion interface `VLCVideoWindowCommon.h`) from `videolan/vlc`.
//!
//! Original C/Objective-C file copyright:
//! Copyright (C) 2012-2019 VLC authors and VideoLAN.
//! Authors: Felix Paul Kühne, David Fuhrmann.
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later / LGPL-2.1-or-later provenance preserved).

use std::fmt;

use crate::prelude::*;

/// Minimum window height enforced by `VLCVideoWindowCommon`.
pub const VLC_VIDEO_WINDOW_COMMON_MINIMAL_HEIGHT: f64 = 70.0;

/// Notification posted when the fullscreen controller should become visible.
pub const VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER: &str =
    "VLCVideoWindowShouldShowFullscreenController";

/// Notification posted after entering non-native fullscreen mode.
pub const VLC_VIDEO_WINDOW_DID_ENTER_FULLSCREEN: &str = "VLCVideoWindowDidEnterFullscreen";

/// Notification posted when the standard controller should become visible.
pub const VLC_WINDOW_SHOULD_SHOW_CONTROLLER: &str = "VLCWindowShouldShowController";

/// Observed notification name for metadata changes on the active media item.
pub const VLC_PLAYER_METADATA_CHANGED_FOR_CURRENT_MEDIA: &str =
    "VLCPlayerMetadataChangedForCurrentMedia";

/// Observed notification name for current media item switches.
pub const VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED: &str = "VLCPlayerCurrentMediaItemChanged";

/// Default window title displayed when stopped or when no input item is active.
pub const VLC_DEFAULT_WINDOW_TITLE: &str = "VLC media player";

/// Standard Cocoa normal window level (`NSNormalWindowLevel`).
pub const NS_NORMAL_WINDOW_LEVEL: isize = 0;

/// Floating window level (`NSFloatingWindowLevel`).
pub const NS_FLOATING_WINDOW_LEVEL: isize = 3;

/// Autoresizing mask flags matching AppKit `NSViewWidthSizable` / `NSViewHeightSizable`.
pub const NS_VIEW_WIDTH_SIZABLE: u32 = 1 << 1;
pub const NS_VIEW_HEIGHT_SIZABLE: u32 = 1 << 4;

/// 2D point matching Cocoa `NSPoint`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size matching Cocoa `NSSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Rectangle matching Cocoa `NSRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }
}

/// Cocoa window style mask bitset (`NSWindowStyleMask`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowStyleMask(pub u64);

impl WindowStyleMask {
    pub const BORDERLESS: Self = Self(0);
    pub const TITLED: Self = Self(1 << 0);
    pub const CLOSABLE: Self = Self(1 << 1);
    pub const MINIATURIZABLE: Self = Self(1 << 2);
    pub const RESIZABLE: Self = Self(1 << 3);
    pub const FULL_SCREEN: Self = Self(1 << 14);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn insert(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn remove(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

/// Window backing store mode (`NSBackingStoreType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BackingStoreType {
    Retained,
    Nonretained,
    #[default]
    Buffered,
}

/// Window collection behavior for macOS Spaces/Fullscreen (`NSWindowCollectionBehavior`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowCollectionBehavior {
    #[default]
    Default,
    FullScreenPrimary,
    FullScreenNone,
}

/// Playback state matching `enum vlc_player_state`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// View animation effect matching `NSViewAnimationEffectKey`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AnimationEffect {
    FadeOut,
    FadeIn,
}

/// Animation blocking mode matching `NSAnimationBlockingMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AnimationBlockingMode {
    Blocking,
    #[default]
    Nonblocking,
    NonblockingThreaded,
}

/// Target of a window animation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AnimationTarget {
    MainWindow,
    FullscreenWindow,
}

/// Identifies which fullscreen animation slot completed.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FullscreenAnimationSlot {
    Anim1,
    Anim2,
}

/// Display fade blend mode matching CoreGraphics `CGDisplayBlend*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DisplayBlendMode {
    Normal,
    SolidColor,
}

/// Recorded display fade step performed when `macosx-black` is enabled.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct DisplayFadeCall {
    pub duration: f64,
    pub start_blend: DisplayBlendMode,
    pub end_blend: DisplayBlendMode,
    pub synchronous: bool,
}

/// Media item metadata snapshot matching `VLCInputItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcInputItem {
    pub title: String,
    pub now_playing: Option<String>,
    pub mrl: Option<String>,
}

/// Video output thread variable state (`vout_thread_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct VoutThreadState {
    pub fullscreen: bool,
    pub video_on_top: bool,
}

/// Player controller state matching `VLCPlayerController`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlayerControllerState {
    pub player_state: PlayerState,
    pub current_media_is_audio_only: bool,
    pub video_tracks_enabled: bool,
    pub active_video_playback: bool,
    pub fullscreen: bool,
    pub vout: Option<VoutThreadState>,
    pub pause_invocations: usize,
}

impl PlayerControllerState {
    /// Mirrors `[self.playerController pause]`.
    pub fn pause(&mut self) {
        self.pause_invocations += 1;
        if self.player_state == PlayerState::Playing {
            self.player_state = PlayerState::Paused;
        }
    }
}

/// Screen descriptor matching `NSScreen` + `NSScreen+VLCAdditions`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenInfo {
    pub display_id: u32,
    pub frame: NsRect,
    pub is_deepest: bool,
    pub blackout_other_screens_active: bool,
    pub fullscreen_presentation_options: bool,
}

impl ScreenInfo {
    pub const fn new(display_id: u32, frame: NsRect, is_deepest: bool) -> Self {
        Self {
            display_id,
            frame,
            is_deepest,
            blackout_other_screens_active: false,
            fullscreen_presentation_options: false,
        }
    }
}

/// View state matching `NSView` properties manipulated by `VLCVideoWindowCommon`.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewState {
    pub frame: NsRect,
    /// Frame relative to the window's content coordinate space (result of `convertRect:toView:nil`).
    pub window_relative_origin: NsPoint,
    pub hidden: bool,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub autoresizing_mask: u32,
    pub has_subviews: bool,
    pub reshape_calls: usize,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            frame: NsRect::default(),
            window_relative_origin: NsPoint::default(),
            hidden: false,
            translates_autoresizing_mask_into_constraints: false,
            autoresizing_mask: 0,
            has_subviews: false,
            reshape_calls: 0,
        }
    }
}

/// State of `VLCMainVideoViewController` managed by `VLCVideoWindowCommon`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VideoViewControllerState {
    pub view: ViewState,
    pub display_library_controls: bool,
    /// Tracks whether `videoView` is currently hosted in `o_fullscreen_window` rather than main window.
    pub hosted_in_fullscreen_window: bool,
}

/// Animation descriptor matching `NSViewAnimation` configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowAnimation {
    pub target: AnimationTarget,
    pub effect: Option<AnimationEffect>,
    pub start_frame: Option<NsRect>,
    pub end_frame: Option<NsRect>,
    pub duration: f64,
    pub frame_rate: f64,
    pub blocking_mode: AnimationBlockingMode,
    pub current_value: f64,
    pub running: bool,
    pub start_when_other_reaches_progress: Option<f64>,
}

/// Native Lion animation record for `startCustomAnimationToEnter/ExitFullScreen`.
#[derive(Debug, Clone, PartialEq)]
pub struct LionFullscreenAnimation {
    pub duration: f64,
    pub target_frame: NsRect,
    pub animate_flag: bool,
}

/// State of the borderless `VLCWindow` (`o_fullscreen_window`) created for non-native fullscreen.
#[derive(Debug, Clone, PartialEq)]
pub struct FullscreenWindowState {
    pub frame: NsRect,
    pub style_mask: WindowStyleMask,
    pub backing: BackingStoreType,
    pub defer: bool,
    pub background_color: &'static str,
    pub can_become_key_window: bool,
    pub can_become_main_window: bool,
    pub has_active_video: bool,
    pub fullscreen: bool,
    pub accepts_mouse_moved_events: bool,
    pub level: isize,
    pub is_key_window: bool,
    pub is_visible: bool,
    pub first_responder_is_video_subview: bool,
    pub screen_display_id: u32,
}

/// Runtime environment & VLC preferences queried by `VLCVideoWindowCommon`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVideoWindowEnvironment {
    pub native_fullscreen_mode: bool,
    pub video_wallpaper: bool,
    pub blackout_other_displays: bool,
    pub vdev_display_id: Option<u32>,
    pub macosx_opaqueness: f64,
    pub current_screen_id: u32,
    pub screens: Vec<ScreenInfo>,
    pub current_input_item: Option<VlcInputItem>,
    pub player_controller: PlayerControllerState,
    pub posted_notifications: Vec<String>,
    pub helper_window_levels: Vec<isize>,
    pub cursor_hidden_until_mouse_moves: bool,
    pub app_activated_ignoring_other_apps: bool,
    pub display_fade_calls: Vec<DisplayFadeCall>,
    pub fade_reservation_balance: i32,
    pub debug_messages: Vec<String>,
}

impl Default for VlcVideoWindowEnvironment {
    fn default() -> Self {
        Self {
            native_fullscreen_mode: true,
            video_wallpaper: false,
            blackout_other_displays: false,
            vdev_display_id: None,
            macosx_opaqueness: 1.0,
            current_screen_id: 1,
            screens: vec![ScreenInfo::new(
                1,
                NsRect::new(0.0, 0.0, 1920.0, 1080.0),
                true,
            )],
            current_input_item: None,
            player_controller: PlayerControllerState::default(),
            posted_notifications: Vec::new(),
            helper_window_levels: Vec::new(),
            cursor_hidden_until_mouse_moves: false,
            app_activated_ignoring_other_apps: false,
            display_fade_calls: Vec::new(),
            fade_reservation_balance: 0,
            debug_messages: Vec::new(),
        }
    }
}

impl VlcVideoWindowEnvironment {
    /// Resolves screen using `macosx-vdev`, then current window screen, then deepest screen.
    pub fn resolve_fullscreen_screen(&self) -> Option<(usize, Vec<&'static str>)> {
        let mut logs = Vec::new();
        if let Some(vdev_id) = self.vdev_display_id {
            if let Some(idx) = self.screens.iter().position(|s| s.display_id == vdev_id) {
                return Some((idx, logs));
            }
        }
        logs.push("chosen screen isn't present, using current screen for fullscreen mode");
        if let Some(idx) = self
            .screens
            .iter()
            .position(|s| s.display_id == self.current_screen_id)
        {
            return Some((idx, logs));
        }
        logs.push("Using deepest screen");
        self.screens
            .iter()
            .position(|s| s.is_deepest)
            .or_else(|| if self.screens.is_empty() { None } else { Some(0) })
            .map(|idx| (idx, logs))
    }

    fn unblackout_all_screens(&mut self) {
        for screen in &mut self.screens {
            screen.blackout_other_screens_active = false;
        }
    }
}

/// Pure-Rust port of `VLCVideoWindowCommon`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVideoWindowCommon {
    pub window_id: u64,
    pub frame: NsRect,
    pub style_mask: WindowStyleMask,
    pub backing: BackingStoreType,
    pub defer: bool,

    pub title: String,
    pub represented_url: Option<String>,
    pub level: isize,
    pub alpha_value: f64,
    pub is_visible: bool,
    pub is_key_window: bool,
    pub movable_by_window_background: bool,
    pub can_become_key_window: bool,
    pub collection_behavior: WindowCollectionBehavior,

    pub has_active_video: bool,
    pub fullscreen: bool,
    pub in_fullscreen_transition: bool,
    pub window_should_exit_fullscreen_when_finished: bool,
    pub previous_saved_frame: NsRect,

    pub video_view_controller: Option<VideoViewControllerState>,
    pub temp_view: Option<ViewState>,
    pub fullscreen_window: Option<FullscreenWindowState>,
    pub fullscreen_anim1: Option<WindowAnimation>,
    pub fullscreen_anim2: Option<WindowAnimation>,
    pub lion_animations: Vec<LionFullscreenAnimation>,

    pub observed_notifications: Vec<&'static str>,
    pub first_responder_is_video_subview: bool,

    original_level: isize,
    video_view_was_hidden: bool,
    frame_before_lion_fullscreen: NsRect,
    pre_fullscreen_video_view_library_controls_displayed: bool,
    was_float_on_top_before_fullscreen: bool,
}

impl fmt::Display for VlcVideoWindowCommon {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VlcVideoWindowCommon(id={}, title={:?}, fullscreen={}, transitioning={})",
            self.window_id, self.title, self.fullscreen, self.in_fullscreen_transition
        )
    }
}

impl VlcVideoWindowCommon {
    /// Mirrors `initWithContentRect:styleMask:backing:defer:`.
    pub fn new(
        window_id: u64,
        content_rect: NsRect,
        style_mask: WindowStyleMask,
        backing: BackingStoreType,
        defer: bool,
        env: &mut VlcVideoWindowEnvironment,
    ) -> Self {
        let mut win = Self {
            window_id,
            frame: content_rect,
            style_mask,
            backing,
            defer,
            title: String::new(),
            represented_url: None,
            level: NS_NORMAL_WINDOW_LEVEL,
            alpha_value: 1.0,
            is_visible: false,
            is_key_window: false,
            movable_by_window_background: false,
            can_become_key_window: false,
            collection_behavior: WindowCollectionBehavior::Default,
            has_active_video: false,
            fullscreen: false,
            in_fullscreen_transition: false,
            window_should_exit_fullscreen_when_finished: false,
            previous_saved_frame: NsRect::default(),
            video_view_controller: None,
            temp_view: None,
            fullscreen_window: None,
            fullscreen_anim1: None,
            fullscreen_anim2: None,
            lion_animations: Vec::new(),
            observed_notifications: Vec::new(),
            first_responder_is_video_subview: false,
            original_level: NS_NORMAL_WINDOW_LEVEL,
            video_view_was_hidden: false,
            frame_before_lion_fullscreen: NsRect::default(),
            pre_fullscreen_video_view_library_controls_displayed: false,
            was_float_on_top_before_fullscreen: false,
        };
        win.setup(env);
        win
    }

    /// Mirrors `awakeFromNib`.
    pub fn awake_from_nib(&mut self, env: &mut VlcVideoWindowEnvironment) {
        self.setup(env);
    }

    /// Mirrors `dealloc` notification unregistration.
    pub fn dealloc(&mut self) {
        self.observed_notifications.clear();
    }

    /// Mirrors `setup`.
    pub fn setup(&mut self, env: &mut VlcVideoWindowEnvironment) {
        if self.video_view_controller.is_none() {
            self.video_view_controller = Some(VideoViewControllerState::default());
        }

        for notif in [
            VLC_PLAYER_METADATA_CHANGED_FOR_CURRENT_MEDIA,
            VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED,
        ] {
            if !self.observed_notifications.contains(&notif) {
                self.observed_notifications.push(notif);
            }
        }

        self.movable_by_window_background = true;
        self.can_become_key_window = true;

        self.temp_view = Some(ViewState {
            autoresizing_mask: NS_VIEW_HEIGHT_SIZABLE | NS_VIEW_WIDTH_SIZABLE,
            ..ViewState::default()
        });

        self.media_metadata_changed(env);

        self.collection_behavior = if env.native_fullscreen_mode {
            WindowCollectionBehavior::FullScreenPrimary
        } else {
            WindowCollectionBehavior::FullScreenNone
        };
    }

    /// Mirrors `mediaMetadataChanged:`.
    pub fn media_metadata_changed(&mut self, env: &VlcVideoWindowEnvironment) {
        let input_item = env.current_input_item.as_ref();
        if input_item.is_none() || env.player_controller.player_state == PlayerState::Stopped {
            self.set_title(VLC_DEFAULT_WINDOW_TITLE);
            self.represented_url = None;
            return;
        }

        let item = match input_item {
            Some(item) => item,
            None => return,
        };

        if let Some(ref now_playing) = item.now_playing {
            let formatted = format!("{} \u{2014} {}", item.title, now_playing);
            self.set_title(&formatted);
        } else {
            self.set_title(&item.title);
        }

        self.represented_url = item.mrl.clone();

        if self.has_active_video
            && !self.is_visible
            && !env.player_controller.current_media_is_audio_only
            && env.player_controller.video_tracks_enabled
        {
            self.make_key_and_order_front();
        }
    }

    /// Mirrors `setTitle:` — ignores nil/empty titles.
    pub fn set_title(&mut self, title: &str) {
        if title.is_empty() {
            return;
        }
        self.title = title.to_string();
    }

    /// Mirrors `makeKeyAndOrderFront:`.
    pub fn make_key_and_order_front(&mut self) {
        self.is_visible = true;
        self.is_key_window = true;
    }

    /// Mirrors `orderFront:`.
    pub fn order_front(&mut self) {
        self.is_visible = true;
    }

    /// Mirrors `orderOut:`.
    pub fn order_out(&mut self) {
        self.is_visible = false;
        self.is_key_window = false;
    }

    /// Mirrors `setWindowLevel:`.
    pub fn set_window_level(&mut self, state: isize, video_wallpaper: bool) {
        if video_wallpaper || self.level < NS_NORMAL_WINDOW_LEVEL {
            return;
        }

        if !self.fullscreen && !self.in_fullscreen_transition {
            self.level = state;
        }

        self.original_level = state;
    }

    /// Mirrors `windowWillMiniaturize:`.
    pub fn window_will_miniaturize(&mut self) {
        // Workaround for Mavericks bug causing window to vanish from screen (radar://15473716).
        self.original_level = self.level;
        self.level = NS_NORMAL_WINDOW_LEVEL;
    }

    /// Mirrors `windowDidDeminiaturize:`.
    pub fn window_did_deminiaturize(&mut self) {
        self.level = self.original_level;
    }

    /// Mirrors `customWindowsToEnterFullScreenForWindow:`.
    pub fn custom_windows_to_enter_full_screen(&self, window_id: u64) -> Option<Vec<u64>> {
        if window_id == self.window_id {
            Some(vec![window_id])
        } else {
            None
        }
    }

    /// Mirrors `customWindowsToExitFullScreenForWindow:`.
    pub fn custom_windows_to_exit_full_screen(&self, window_id: u64) -> Option<Vec<u64>> {
        if window_id == self.window_id {
            Some(vec![window_id])
        } else {
            None
        }
    }

    /// Mirrors `window:startCustomAnimationToEnterFullScreenWithDuration:`.
    pub fn start_custom_animation_to_enter_full_screen(
        &mut self,
        duration: f64,
        screen_frame: NsRect,
    ) {
        self.style_mask = self.style_mask.insert(WindowStyleMask::FULL_SCREEN);
        self.frame = screen_frame;
        self.lion_animations.push(LionFullscreenAnimation {
            duration: 0.5 * duration,
            target_frame: screen_frame,
            animate_flag: true,
        });
    }

    /// Mirrors `window:startCustomAnimationToExitFullScreenWithDuration:`.
    pub fn start_custom_animation_to_exit_full_screen(&mut self, duration: f64) {
        self.style_mask = self.style_mask.remove(WindowStyleMask::FULL_SCREEN);
        self.frame = self.frame_before_lion_fullscreen;
        self.lion_animations.push(LionFullscreenAnimation {
            duration: 0.5 * duration,
            target_frame: self.frame_before_lion_fullscreen,
            animate_flag: true,
        });
    }

    /// Mirrors `windowWillEnterFullScreen:`.
    pub fn window_will_enter_full_screen(&mut self, env: &mut VlcVideoWindowEnvironment) {
        self.window_should_exit_fullscreen_when_finished =
            env.player_controller.active_video_playback;

        let curr_level = self.level;
        env.helper_window_levels.push(NS_NORMAL_WINDOW_LEVEL);
        self.level = NS_NORMAL_WINDOW_LEVEL;
        self.original_level = curr_level;

        self.in_fullscreen_transition = true;
        env.player_controller.fullscreen = true;
        self.frame_before_lion_fullscreen = self.frame;

        if self.has_active_video {
            if let Some(ref mut vout) = env.player_controller.vout {
                self.was_float_on_top_before_fullscreen = vout.video_on_top;
                vout.video_on_top = false;
                vout.fullscreen = true;
            }
        }

        self.movable_by_window_background = false;
    }

    /// Mirrors `windowDidEnterFullScreen:`.
    pub fn window_did_enter_full_screen(&mut self, env: &mut VlcVideoWindowEnvironment) {
        env.app_activated_ignoring_other_apps = true;
        self.fullscreen = true;
        self.in_fullscreen_transition = false;

        if self.has_active_video {
            let is_hidden = self
                .video_view_controller
                .as_ref()
                .map(|c| c.view.hidden)
                .unwrap_or(true);
            if !is_hidden {
                env.posted_notifications
                    .push(VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER.to_string());
            }
        }

        if let Some(ref mut vc) = self.video_view_controller {
            if vc.view.has_subviews {
                vc.view.reshape_calls += 1;
            }
        }
    }

    /// Mirrors `windowWillExitFullScreen:`.
    pub fn window_will_exit_full_screen(&mut self, env: &mut VlcVideoWindowEnvironment) {
        self.in_fullscreen_transition = true;
        self.fullscreen = false;

        if self.has_active_video {
            env.player_controller.fullscreen = false;
            if let Some(ref mut vout) = env.player_controller.vout {
                vout.fullscreen = false;
                if self.was_float_on_top_before_fullscreen {
                    vout.video_on_top = true;
                }
            }
        }

        env.cursor_hidden_until_mouse_moves = false;
        self.movable_by_window_background = true;
    }

    /// Mirrors `windowDidExitFullScreen:`.
    pub fn window_did_exit_full_screen(&mut self, env: &mut VlcVideoWindowEnvironment) {
        self.in_fullscreen_transition = false;
        env.helper_window_levels.push(self.original_level);
        self.level = self.original_level;
    }

    /// Mirrors `enterFullscreenWithAnimation:`.
    pub fn enter_fullscreen_with_animation(
        &mut self,
        animation: bool,
        env: &mut VlcVideoWindowEnvironment,
    ) -> VlcResult<()> {
        let (screen_idx, debug_logs) = env
            .resolve_fullscreen_screen()
            .ok_or_else(|| VlcError::NotFound("no available display screen".to_string()))?;

        for msg in debug_logs {
            env.debug_messages.push(msg.to_string());
        }

        let screen_rect = env.screens[screen_idx].frame;
        let screen_display_id = env.screens[screen_idx].display_id;

        if env.blackout_other_displays {
            env.screens[screen_idx].blackout_other_screens_active = true;
        }

        let curr_level = self.level;
        env.helper_window_levels.push(NS_NORMAL_WINDOW_LEVEL);
        self.level = NS_NORMAL_WINDOW_LEVEL;
        self.original_level = curr_level;

        if self.fullscreen_window.is_none() {
            let (win_x, win_y, view_w, view_h, view_frame) = {
                let vc = self.video_view_controller.as_ref().ok_or_else(|| {
                    VlcError::InvalidArg("videoViewController is not initialized".to_string())
                })?;
                (
                    vc.view.window_relative_origin.x + self.frame.origin.x,
                    vc.view.window_relative_origin.y + self.frame.origin.y,
                    vc.view.frame.size.width,
                    vc.view.frame.size.height,
                    vc.view.frame,
                )
            };

            let rect = NsRect::new(win_x, win_y, view_w, view_h);
            let mut fs_win = FullscreenWindowState {
                frame: rect,
                style_mask: WindowStyleMask::BORDERLESS,
                backing: BackingStoreType::Buffered,
                defer: true,
                background_color: "black",
                can_become_key_window: true,
                can_become_main_window: true,
                has_active_video: true,
                fullscreen: true,
                accepts_mouse_moved_events: true,
                level: self.level,
                is_key_window: false,
                is_visible: false,
                first_responder_is_video_subview: false,
                screen_display_id,
            };

            if let Some(ref mut vc) = self.video_view_controller {
                self.video_view_was_hidden = vc.view.hidden;
                vc.view.hidden = false;
                vc.view.translates_autoresizing_mask_into_constraints = true;
                self.pre_fullscreen_video_view_library_controls_displayed =
                    vc.display_library_controls;
                vc.display_library_controls = false;

                if let Some(ref mut temp) = self.temp_view {
                    temp.frame = view_frame;
                }
                vc.hosted_in_fullscreen_window = true;
                vc.view.frame = NsRect::new(0.0, 0.0, rect.size.width, rect.size.height);
                vc.view.autoresizing_mask = NS_VIEW_WIDTH_SIZABLE | NS_VIEW_HEIGHT_SIZABLE;
            }

            if !animation {
                if env.blackout_other_displays {
                    env.fade_reservation_balance += 1;
                    env.display_fade_calls.push(DisplayFadeCall {
                        duration: 0.5,
                        start_blend: DisplayBlendMode::Normal,
                        end_blend: DisplayBlendMode::SolidColor,
                        synchronous: true,
                    });
                }

                env.screens[screen_idx].fullscreen_presentation_options = true;
                fs_win.frame = screen_rect;
                fs_win.is_visible = true;
                fs_win.level = NS_NORMAL_WINDOW_LEVEL;
                if let Some(ref mut vc) = self.video_view_controller {
                    vc.view.frame = NsRect::new(
                        0.0,
                        0.0,
                        screen_rect.size.width,
                        screen_rect.size.height,
                    );
                }
                self.fullscreen_window = Some(fs_win);

                if env.blackout_other_displays {
                    env.display_fade_calls.push(DisplayFadeCall {
                        duration: 0.3,
                        start_blend: DisplayBlendMode::SolidColor,
                        end_blend: DisplayBlendMode::Normal,
                        synchronous: false,
                    });
                    env.fade_reservation_balance -= 1;
                }

                self.has_become_fullscreen(env);
                return Ok(());
            }

            fs_win.is_visible = true;
            fs_win.is_key_window = true;
            self.fullscreen_window = Some(fs_win);
        }

        if self.fullscreen {
            self.order_out();
            return Ok(());
        }

        if let Some(ref mut anim1) = self.fullscreen_anim1 {
            anim1.running = false;
        }
        if let Some(ref mut anim2) = self.fullscreen_anim2 {
            anim2.running = false;
        }

        env.screens[screen_idx].fullscreen_presentation_options = true;

        let fs_start_frame = self
            .fullscreen_window
            .as_ref()
            .map(|w| w.frame)
            .unwrap_or_default();

        self.fullscreen_anim1 = Some(WindowAnimation {
            target: AnimationTarget::MainWindow,
            effect: Some(AnimationEffect::FadeOut),
            start_frame: None,
            end_frame: None,
            duration: 0.3,
            frame_rate: 30.0,
            blocking_mode: AnimationBlockingMode::Nonblocking,
            current_value: 0.0,
            running: true,
            start_when_other_reaches_progress: None,
        });

        self.fullscreen_anim2 = Some(WindowAnimation {
            target: AnimationTarget::FullscreenWindow,
            effect: None,
            start_frame: Some(fs_start_frame),
            end_frame: Some(screen_rect),
            duration: 0.2,
            frame_rate: 30.0,
            blocking_mode: AnimationBlockingMode::Nonblocking,
            current_value: 0.0,
            running: false,
            start_when_other_reaches_progress: Some(1.0),
        });

        self.in_fullscreen_transition = true;
        Ok(())
    }

    /// Mirrors private `hasBecomeFullscreen`.
    pub fn has_become_fullscreen(&mut self, env: &mut VlcVideoWindowEnvironment) {
        let has_subviews = self
            .video_view_controller
            .as_ref()
            .map(|vc| vc.view.has_subviews)
            .unwrap_or(false);

        if let Some(ref mut fs_win) = self.fullscreen_window {
            if has_subviews {
                fs_win.first_responder_is_video_subview = true;
            }
            fs_win.is_key_window = true;
            fs_win.accepts_mouse_moved_events = true;
        }

        env.posted_notifications
            .push(VLC_VIDEO_WINDOW_DID_ENTER_FULLSCREEN.to_string());
        env.posted_notifications
            .push(VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER.to_string());

        if self.is_visible {
            self.order_out();
        }

        self.in_fullscreen_transition = false;

        if self.has_active_video {
            if let Some(ref mut vout) = env.player_controller.vout {
                self.was_float_on_top_before_fullscreen = vout.video_on_top;
                vout.video_on_top = false;
                vout.fullscreen = true;
            }
        }

        self.fullscreen = true;
    }

    /// Mirrors `leaveFullscreenWithAnimation:`.
    pub fn leave_fullscreen_with_animation(
        &mut self,
        animation: bool,
        env: &mut VlcVideoWindowEnvironment,
    ) {
        env.unblackout_all_screens();
        self.make_key_and_order_front();

        let fs_screen_id = match self.fullscreen_window.as_ref() {
            Some(w) => w.screen_display_id,
            None => return,
        };

        if let Some(screen) = env.screens.iter_mut().find(|s| s.display_id == fs_screen_id) {
            screen.fullscreen_presentation_options = false;
        }

        if let Some(ref mut anim1) = self.fullscreen_anim1 {
            anim1.running = false;
        }
        self.fullscreen_anim1 = None;

        if let Some(ref mut anim2) = self.fullscreen_anim2 {
            anim2.running = false;
        }
        self.fullscreen_anim2 = None;

        self.in_fullscreen_transition = true;
        self.fullscreen = false;

        if !animation {
            if env.blackout_other_displays {
                env.fade_reservation_balance += 1;
                env.display_fade_calls.push(DisplayFadeCall {
                    duration: 0.3,
                    start_blend: DisplayBlendMode::Normal,
                    end_blend: DisplayBlendMode::SolidColor,
                    synchronous: true,
                });
            }

            self.alpha_value = 1.0;
            self.order_front();
            self.has_ended_fullscreen(env);

            if env.blackout_other_displays {
                env.display_fade_calls.push(DisplayFadeCall {
                    duration: 0.5,
                    start_blend: DisplayBlendMode::SolidColor,
                    end_blend: DisplayBlendMode::Normal,
                    synchronous: false,
                });
                env.fade_reservation_balance -= 1;
            }

            return;
        }

        self.alpha_value = 0.0;
        self.order_front();

        let target_frame = self
            .temp_view
            .as_ref()
            .map(|t| {
                NsRect::new(
                    t.window_relative_origin.x + self.frame.origin.x,
                    t.window_relative_origin.y + self.frame.origin.y,
                    t.frame.size.width,
                    t.frame.size.height,
                )
            })
            .unwrap_or_default();

        self.fullscreen_anim2 = Some(WindowAnimation {
            target: AnimationTarget::MainWindow,
            effect: Some(AnimationEffect::FadeIn),
            start_frame: None,
            end_frame: None,
            duration: 0.3,
            frame_rate: 30.0,
            blocking_mode: AnimationBlockingMode::Nonblocking,
            current_value: 0.0,
            running: false,
            start_when_other_reaches_progress: Some(1.0),
        });

        let fs_start_frame = self
            .fullscreen_window
            .as_ref()
            .map(|w| w.frame)
            .unwrap_or_default();

        self.fullscreen_anim1 = Some(WindowAnimation {
            target: AnimationTarget::FullscreenWindow,
            effect: None,
            start_frame: Some(fs_start_frame),
            end_frame: Some(target_frame),
            duration: 0.2,
            frame_rate: 30.0,
            blocking_mode: AnimationBlockingMode::Nonblocking,
            current_value: 0.0,
            running: true,
            start_when_other_reaches_progress: None,
        });

        if let Some(ref mut fs_win) = self.fullscreen_window {
            fs_win.is_visible = true;
        }
    }

    /// Mirrors private `hasEndedFullscreen`.
    pub fn has_ended_fullscreen(&mut self, env: &mut VlcVideoWindowEnvironment) {
        self.in_fullscreen_transition = false;

        let temp_frame = self
            .temp_view
            .as_ref()
            .map(|t| t.frame)
            .unwrap_or_default();

        let has_subviews = if let Some(ref mut vc) = self.video_view_controller {
            vc.hosted_in_fullscreen_window = false;
            vc.view.frame = temp_frame;
            vc.view.hidden = self.video_view_was_hidden;
            vc.display_library_controls = self.pre_fullscreen_video_view_library_controls_displayed;
            vc.view.has_subviews
        } else {
            false
        };

        if has_subviews {
            self.first_responder_is_video_subview = true;
        }

        self.make_key_and_order_front();

        if let Some(ref mut fs_win) = self.fullscreen_window {
            fs_win.is_visible = false;
            fs_win.is_key_window = false;
        }
        self.fullscreen_window = None;

        env.helper_window_levels.push(self.original_level);
        self.level = self.original_level;
        self.alpha_value = env.macosx_opaqueness;

        if self.has_active_video {
            if let Some(ref mut vout) = env.player_controller.vout {
                vout.fullscreen = false;
                if self.was_float_on_top_before_fullscreen {
                    vout.video_on_top = true;
                }
            }
        }
    }

    /// Mirrors `animationDidEnd:`.
    pub fn animation_did_end(
        &mut self,
        slot: FullscreenAnimationSlot,
        current_value: f64,
        env: &mut VlcVideoWindowEnvironment,
    ) {
        if current_value < 1.0 {
            return;
        }

        if let Some(ref mut anim) = match slot {
            FullscreenAnimationSlot::Anim1 => self.fullscreen_anim1.as_mut(),
            FullscreenAnimationSlot::Anim2 => self.fullscreen_anim2.as_mut(),
        } {
            anim.current_value = current_value;
            anim.running = false;
        }

        let is_fade_in = self
            .fullscreen_anim2
            .as_ref()
            .and_then(|anim| anim.effect)
            == Some(AnimationEffect::FadeIn);

        if is_fade_in {
            self.has_ended_fullscreen(env);
        } else {
            self.has_become_fullscreen(env);
        }
    }

    /// Mirrors `windowShouldClose:`.
    pub fn window_should_close(&self, env: &mut VlcVideoWindowEnvironment) -> bool {
        if !env.player_controller.current_media_is_audio_only
            && env.player_controller.player_state == PlayerState::Playing
        {
            env.player_controller.pause();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_and_title_handling_match_upstream() {
        let mut env = VlcVideoWindowEnvironment::default();
        let mut win = VlcVideoWindowCommon::new(
            1,
            NsRect::new(100.0, 100.0, 800.0, 450.0),
            WindowStyleMask::TITLED.insert(WindowStyleMask::RESIZABLE),
            BackingStoreType::Buffered,
            false,
            &mut env,
        );

        assert_eq!(win.title, VLC_DEFAULT_WINDOW_TITLE);
        assert_eq!(win.collection_behavior, WindowCollectionBehavior::FullScreenPrimary);
        assert_eq!(VLC_VIDEO_WINDOW_COMMON_MINIMAL_HEIGHT, 70.0);

        // Empty title must be ignored.
        win.set_title("");
        assert_eq!(win.title, VLC_DEFAULT_WINDOW_TITLE);

        // Active video + playing metadata updates title with em-dash and shows hidden window.
        win.has_active_video = true;
        env.player_controller.player_state = PlayerState::Playing;
        env.player_controller.video_tracks_enabled = true;
        env.current_input_item = Some(VlcInputItem {
            title: "Big Buck Bunny".to_string(),
            now_playing: Some("Chapter 1".to_string()),
            mrl: Some("file:///movie.mkv".to_string()),
        });
        win.media_metadata_changed(&env);

        assert_eq!(win.title, "Big Buck Bunny \u{2014} Chapter 1");
        assert_eq!(win.represented_url.as_deref(), Some("file:///movie.mkv"));
        assert!(win.is_visible);
        assert!(win.is_key_window);
    }

    #[test]
    fn window_level_and_miniaturize_restore() {
        let mut env = VlcVideoWindowEnvironment::default();
        let mut win = VlcVideoWindowCommon::new(
            2,
            NsRect::new(0.0, 0.0, 640.0, 360.0),
            WindowStyleMask::TITLED,
            BackingStoreType::Buffered,
            false,
            &mut env,
        );

        // video-wallpaper blocks level changes.
        win.set_window_level(NS_FLOATING_WINDOW_LEVEL, true);
        assert_eq!(win.level, NS_NORMAL_WINDOW_LEVEL);

        // Normal set + Mavericks miniaturize workaround.
        win.set_window_level(NS_FLOATING_WINDOW_LEVEL, false);
        assert_eq!(win.level, NS_FLOATING_WINDOW_LEVEL);

        win.window_will_miniaturize();
        assert_eq!(win.level, NS_NORMAL_WINDOW_LEVEL);

        win.window_did_deminiaturize();
        assert_eq!(win.level, NS_FLOATING_WINDOW_LEVEL);
    }

    #[test]
    fn non_native_fullscreen_enter_and_leave_animated_lifecycle() {
        let mut env = VlcVideoWindowEnvironment {
            native_fullscreen_mode: false,
            macosx_opaqueness: 0.92,
            ..Default::default()
        };
        env.player_controller.vout = Some(VoutThreadState {
            fullscreen: false,
            video_on_top: true,
        });

        let mut win = VlcVideoWindowCommon::new(
            3,
            NsRect::new(50.0, 50.0, 800.0, 600.0),
            WindowStyleMask::TITLED,
            BackingStoreType::Buffered,
            false,
            &mut env,
        );
        win.has_active_video = true;
        win.is_visible = true;
        win.set_window_level(NS_FLOATING_WINDOW_LEVEL, false);
        if let Some(ref mut vc) = win.video_view_controller {
            vc.display_library_controls = true;
            vc.view.has_subviews = true;
            vc.view.frame = NsRect::new(0.0, 0.0, 800.0, 600.0);
        }

        win.enter_fullscreen_with_animation(true, &mut env)
            .expect("screen should resolve");
        assert!(win.in_fullscreen_transition);
        assert!(win.fullscreen_window.is_some());
        assert_eq!(
            win.fullscreen_anim1.as_ref().and_then(|a| a.effect),
            Some(AnimationEffect::FadeOut)
        );

        // Incomplete animation does not transition.
        win.animation_did_end(FullscreenAnimationSlot::Anim2, 0.5, &mut env);
        assert!(win.in_fullscreen_transition);

        // Completing animation triggers hasBecomeFullscreen.
        win.animation_did_end(FullscreenAnimationSlot::Anim2, 1.0, &mut env);
        assert!(win.fullscreen);
        assert!(!win.in_fullscreen_transition);
        assert!(!win.is_visible);
        assert_eq!(
            env.player_controller.vout,
            Some(VoutThreadState {
                fullscreen: true,
                video_on_top: false,
            })
        );
        assert_eq!(
            env.posted_notifications,
            vec![
                VLC_VIDEO_WINDOW_DID_ENTER_FULLSCREEN.to_string(),
                VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER.to_string(),
            ]
        );

        // Leave fullscreen without animation restores state immediately.
        win.leave_fullscreen_with_animation(false, &mut env);
        assert!(!win.fullscreen);
        assert!(!win.in_fullscreen_transition);
        assert!(win.fullscreen_window.is_none());
        assert_eq!(win.level, NS_FLOATING_WINDOW_LEVEL);
        assert!((win.alpha_value - 0.92).abs() < f64::EPSILON);
        assert_eq!(
            env.player_controller.vout,
            Some(VoutThreadState {
                fullscreen: false,
                video_on_top: true,
            })
        );
        assert!(
            win.video_view_controller
                .as_ref()
                .map(|vc| vc.display_library_controls)
                .unwrap_or(false)
        );
    }

    #[test]
    fn lion_fullscreen_and_window_should_close_behavior() {
        let mut env = VlcVideoWindowEnvironment::default();
        env.player_controller.player_state = PlayerState::Playing;
        env.player_controller.active_video_playback = true;
        env.player_controller.vout = Some(VoutThreadState {
            fullscreen: false,
            video_on_top: true,
        });

        let mut win = VlcVideoWindowCommon::new(
            4,
            NsRect::new(10.0, 20.0, 1280.0, 720.0),
            WindowStyleMask::TITLED,
            BackingStoreType::Buffered,
            false,
            &mut env,
        );
        win.has_active_video = true;

        assert_eq!(win.custom_windows_to_enter_full_screen(4), Some(vec![4]));
        assert_eq!(win.custom_windows_to_enter_full_screen(99), None);

        win.window_will_enter_full_screen(&mut env);
        assert!(win.window_should_exit_fullscreen_when_finished);
        assert!(win.in_fullscreen_transition);
        assert!(!win.movable_by_window_background);

        win.start_custom_animation_to_enter_full_screen(0.4, NsRect::new(0.0, 0.0, 1920.0, 1080.0));
        assert!(win.style_mask.contains(WindowStyleMask::FULL_SCREEN));

        win.window_did_enter_full_screen(&mut env);
        assert!(win.fullscreen);
        assert!(!win.in_fullscreen_transition);
        assert!(env.app_activated_ignoring_other_apps);

        assert!(win.window_should_close(&mut env));
        assert_eq!(env.player_controller.pause_invocations, 1);
        assert_eq!(env.player_controller.player_state, PlayerState::Paused);
    }
}
