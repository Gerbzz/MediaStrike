//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/video/VLCMainVideoViewController.m`
//! (and its public interface in `VLCMainVideoViewController.h`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/windows/video/VLCMainVideoViewController.m`
//! - Copyright (C) 2023-2024 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! This module models the macOS main video view controller state machine, layout constraint
//! calculations, glass-effect transport sizing (macOS 26+), autohide controls timer and fade
//! state, audio decorative view / visualization switching, library toolbar adaptation,
//! playback-end overlay lifecycle, and Picture-in-Picture (`PIPViewControllerDelegate`)
//! handoff in self-contained safe Rust.

use std::collections::HashSet;

use crate::prelude::*;

/// User defaults key selecting the classic video player XIB layout.
pub const VLC_USE_CLASSIC_VIDEO_PLAYER_LAYOUT_KEY: &str = "VLCUseClassicVideoPlayerLayoutKey";

/// Nib name for the modern main video view layout.
pub const VLC_MAIN_VIDEO_VIEW_NIB: &str = "VLCMainVideoView";

/// Nib name for the classic main video view layout.
pub const VLC_CLASSIC_MAIN_VIDEO_VIEW_NIB: &str = "VLCClassicMainVideoView";

/// VLC player/window notification identifiers observed or emitted by the controller.
pub const NOTIF_PLAYER_CURRENT_MEDIA_ITEM_CHANGED: &str = "VLCPlayerCurrentMediaItemChanged";
pub const NOTIF_PLAYER_TRACK_LIST_CHANGED: &str = "VLCPlayerTrackListChanged";
pub const NOTIF_PLAYER_BUFFER_CHANGED: &str = "VLCPlayerBufferChanged";
pub const NOTIF_PLAYER_BUFFER_FILL_KEY: &str = "VLCPlayerBufferFill";
pub const NOTIF_WINDOW_FLOAT_ON_TOP_CHANGED: &str = "VLCWindowFloatOnTopChangedNotificationName";
pub const NOTIF_SHOULD_SHOW_FULLSCREEN_CONTROLLER: &str =
    "VLCVideoWindowShouldShowFullscreenController";
pub const NOTIF_PLAYER_PIP_CHANGED: &str = "VLCPlayerPictureInPictureChanged";
pub const NOTIF_VIDEO_WINDOW_DID_ENTER_FULLSCREEN: &str = "VLCVideoWindowDidEnterFullscreen";
pub const NOTIF_PLAYBACK_END_RETURN_TO_LIBRARY: &str =
    "VLCPlaybackEndViewReturnToLibraryNotificationName";
pub const NOTIF_PLAYBACK_END_HIDE: &str = "VLCPlaybackEndViewHideNotificationName";

/// VLC variable names queried by `VLCMainVideoViewController`.
pub const VAR_VIDEO_ON_TOP: &str = "video-on-top";
pub const VAR_VISUAL: &str = "visual";
pub const VAR_MOUSE_HIDE_TIMEOUT: &str = "mouse-hide-timeout";

/// Minimum autohide timeout in seconds enforced by `startAutohideTimer`.
pub const MIN_AUTOHIDE_TIMEOUT_SEC: i64 = 1;

/// 2D point in window/view coordinates.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size in points.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle matching AppKit `NSRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub const ZERO: Self = Self {
        origin: Point { x: 0.0, y: 0.0 },
        size: Size {
            width: 0.0,
            height: 0.0,
        },
    };

    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: Point { x, y },
            size: Size { width, height },
        }
    }

    pub fn is_empty(self) -> bool {
        self.size.width <= 0.0 || self.size.height <= 0.0
    }

    pub fn max_x(self) -> f64 {
        self.origin.x + self.size.width
    }

    pub fn max_y(self) -> f64 {
        self.origin.y + self.size.height
    }

    /// Equivalent to AppKit `NSUnionRect`.
    pub fn union(self, other: Self) -> Self {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        let min_x = self.origin.x.min(other.origin.x);
        let min_y = self.origin.y.min(other.origin.y);
        let max_x = self.max_x().max(other.max_x());
        let max_y = self.max_y().max(other.max_y());
        Self::new(min_x, min_y, max_x - min_x, max_y - min_y)
    }

    /// Equivalent to `[NSView mouse:inRect:]` hit-testing.
    pub fn contains_point(self, pt: Point) -> bool {
        !self.is_empty()
            && pt.x >= self.origin.x
            && pt.x <= self.max_x()
            && pt.y >= self.origin.y
            && pt.y <= self.max_y()
    }
}

/// Edge insets matching `NSEdgeInsets`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct EdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl EdgeInsets {
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }
}

/// UI metric constants matching `VLCUIUnits`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcUiUnits {
    pub small_spacing: f64,
    pub medium_spacing: f64,
    pub large_spacing: f64,
    pub small_playback_control_button_size: f64,
    pub medium_playback_control_button_size: f64,
    pub medium_icon_size: f64,
    pub controls_fade_animation_duration_sec: f64,
}

impl Default for VlcUiUnits {
    fn default() -> Self {
        Self {
            small_spacing: 4.0,
            medium_spacing: 8.0,
            large_spacing: 16.0,
            small_playback_control_button_size: 24.0,
            medium_playback_control_button_size: 32.0,
            medium_icon_size: 16.0,
            controls_fade_animation_duration_sec: 0.25,
        }
    }
}

impl VlcUiUnits {
    /// Mirrors `VLCPlaybackTransportHorizontalPadding()`.
    pub fn playback_transport_horizontal_padding(&self) -> f64 {
        self.medium_playback_control_button_size - self.small_playback_control_button_size
    }
}

/// `NSControlSize` subset used in `updateLibraryControls`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ControlSize {
    #[default]
    Regular,
    Small,
    Mini,
    Large,
}

/// `NSControlStateValue` subset used when resetting recessed button states.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ControlStateValue {
    #[default]
    Off,
    On,
    Mixed,
}

/// `NSWindowToolbarStyle` subset queried in `updateLibraryControls`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum WindowToolbarStyle {
    #[default]
    Automatic,
    Expanded,
    Preference,
    Unified,
    UnifiedCompact,
}

/// `NSVisualEffectMaterial` subset used for `fakeTitleBar` and classic controls backdrop.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VisualEffectMaterial {
    #[default]
    Titlebar,
}

/// `NSVisualEffectBlendingMode` subset.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VisualEffectBlendingMode {
    #[default]
    WithinWindow,
    BehindWindow,
}

/// `NSBezelStyle` subset used for macOS 26+ glass playback controls.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum BezelStyle {
    #[default]
    RoundRect,
    Glass,
}

/// `NSControlBorderShape` subset used for macOS 26+ playback buttons.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum BorderShape {
    #[default]
    Circle,
    Capsule,
}

/// `NSStackViewDistribution` subset.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum StackDistribution {
    #[default]
    Fill,
    GravityAreas,
}

/// `NSStackViewGravity` subset.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum StackGravity {
    #[default]
    Leading,
    Center,
    Trailing,
}

/// `NSGlassEffectViewStyle` subset (macOS 26+).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum GlassEffectStyle {
    #[default]
    Regular,
}

/// `NSLayoutConstraint` priority levels.
pub const LAYOUT_PRIORITY_REQUIRED: f32 = 1000.0;
pub const LAYOUT_PRIORITY_DEFAULT_HIGH: f32 = 750.0;
pub const LAYOUT_PRIORITY_DEFAULT_LOW: f32 = 250.0;

/// Simplified Auto Layout constraint state tracked by the controller.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LayoutConstraintState {
    pub active: bool,
    pub constant: f64,
    pub priority: f32,
}

impl LayoutConstraintState {
    pub const fn new(active: bool, constant: f64, priority: f32) -> Self {
        Self {
            active,
            constant,
            priority,
        }
    }
}

/// Glass effect configuration applied by `VLCConfigurePlaybackGlassView`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct GlassViewConfig {
    pub style: GlassEffectStyle,
    pub corner_radius: f64,
    pub effect_is_interactive: bool,
}

impl Default for GlassViewConfig {
    fn default() -> Self {
        Self {
            style: GlassEffectStyle::Regular,
            corner_radius: f64::MAX,
            effect_is_interactive: true,
        }
    }
}

/// Configuration for a styled playback button under macOS 26+ glass mode.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaybackButtonStyle {
    pub name: String,
    pub is_play_button: bool,
    pub bezel_style: BezelStyle,
    pub border_shape: BorderShape,
    pub bordered: bool,
    pub shows_border_only_while_mouse_inside: bool,
    pub fixed_size: Option<Size>,
    pub min_width: Option<f64>,
}

/// Button state for `returnButton` and `playQueueButton`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LibraryButtonState {
    pub hidden: bool,
    pub control_size: ControlSize,
    pub state: ControlStateValue,
    pub frame: Rect,
    pub cell_height: f64,
    pub state_reset_count: u32,
}

/// Player state matching `vlc_player_state` subset used by PiP actions.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum PlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// Video elementary stream descriptor for PiP aspect ratio calculation.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoTrackFormat {
    pub category: EsCategory,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
}

/// Actions dispatched by the controller onto the player or window host.
#[derive(Debug, Clone, PartialEq)]
pub enum ControllerAction {
    UpdateControlsBar,
    StartLoadingAnimation,
    StopLoadingAnimation,
    SetCursorHiddenUntilMouseMoves(bool),
    AnimateControlsAlpha {
        target_alpha: f32,
        duration_sec: f64,
        is_fade_in: bool,
    },
    SetControlsAlphaImmediate(f32),
    OverlayNeedsDisplay,
    TogglePlayQueueSidebar,
    DisableVideoPlaybackAppearance,
    EnableVideoPlaybackAppearance,
    CloseWindow,
    OrderOutWindow(u64),
    MakeWindowKeyAndOrderFront(u64),
    LeaveFullscreenWithoutAnimation(u64),
    PresentPipViewController,
    PlayerStart,
    PlayerResume,
    PlayerPause,
    PlayerJumpByTime(VlcTick),
    InvokeEndViewDismissHandler,
}

/// Kind of window hosting the video view.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum HostWindowKind {
    #[default]
    StandaloneVideoWindow,
    LibraryWindow,
}

/// Snapshot of the host window properties read during layout & PiP transitions.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct WindowContext {
    pub window_id: u64,
    pub kind: HostWindowKind,
    pub titlebar_height: f64,
    pub titlebar_appears_transparent: bool,
    pub is_in_native_fullscreen: bool,
    pub fullscreen: bool,
    pub toolbar_style: WindowToolbarStyle,
    pub close_button_frame: Option<Rect>,
    pub minimize_button_frame: Option<Rect>,
    pub zoom_button_frame: Option<Rect>,
    pub mouse_location: Point,
    pub view_frame: Rect,
}

impl Default for WindowContext {
    fn default() -> Self {
        Self {
            window_id: 1,
            kind: HostWindowKind::StandaloneVideoWindow,
            titlebar_height: 28.0,
            titlebar_appears_transparent: true,
            is_in_native_fullscreen: false,
            fullscreen: false,
            toolbar_style: WindowToolbarStyle::Unified,
            close_button_frame: Some(Rect::new(14.0, 6.0, 12.0, 12.0)),
            minimize_button_frame: Some(Rect::new(34.0, 6.0, 12.0, 12.0)),
            zoom_button_frame: Some(Rect::new(54.0, 6.0, 12.0, 12.0)),
            mouse_location: Point::new(-1.0, -1.0),
            view_frame: Rect::new(0.0, 0.0, 1280.0, 720.0),
        }
    }
}

/// Snapshot of player controller properties used by `VLCMainVideoViewController`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlayerContext {
    pub current_media_is_audio_only: bool,
    pub visual_plugin: Option<String>,
    pub video_on_top: bool,
    pub mouse_hide_timeout_ms: i64,
    pub player_state: PlayerState,
    pub seekable: bool,
    pub video_tracks: Vec<VideoTrackFormat>,
    pub window_title: String,
}

/// Active Picture-in-Picture session state.
#[derive(Debug, Clone, PartialEq)]
pub struct PipSessionState {
    pub title: String,
    pub aspect_ratio: Option<Size>,
    pub user_can_resize: bool,
    pub bounds_change_handler_installed: bool,
    pub presented: bool,
    pub replacement_window_id: Option<u64>,
    pub replacement_rect: Rect,
}

impl Default for PipSessionState {
    fn default() -> Self {
        Self {
            title: String::new(),
            aspect_ratio: None,
            user_can_resize: true,
            bounds_change_handler_installed: false,
            presented: false,
            replacement_window_id: None,
            replacement_rect: Rect::ZERO,
        }
    }
}

/// State of the `VLCPlaybackEndViewController` overlay.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlaybackEndViewState {
    pub instantiated: bool,
    pub attached_to_superview: bool,
    pub hide_library_controls: bool,
    pub countdown_active: bool,
}

/// State of the autohide timer.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct AutohideTimerState {
    pub valid: bool,
    pub interval_sec: i64,
}

/// Pure-Rust representation of `VLCMainVideoViewController`.
#[derive(Debug, Clone)]
pub struct VlcMainVideoViewController {
    pub units: VlcUiUnits,
    pub classic: bool,
    pub nib_name: &'static str,

    // View & control visibility state
    pub view_loaded: bool,
    pub vout_view_attached_to_containing_view: bool,
    pub vout_containing_view_attached_to_root: bool,
    pub audio_decorative_view_attached: bool,
    pub audio_decorative_cover_constraints_active: bool,
    pub loading_indicator_hidden: bool,
    pub loading_indicator_animating: bool,
    pub float_on_top_indicator_hidden: bool,
    pub float_on_top_indicator_alpha: f32,
    pub main_controls_alpha: f32,
    pub playing_item_display_field_hidden: bool,
    pub titles_and_chapters_host_hidden: bool,
    pub playback_rate_host_hidden: bool,
    pub overlay_draw_gradient_for_top_controls: bool,

    // Autohide / animation / vout ownership
    pub autohide_controls: bool,
    pub display_library_controls: bool,
    pub playback_settings_shown: bool,
    pub is_fading_in: bool,
    pub vout_taken: bool,
    pub hide_controls_timer: AutohideTimerState,

    // Layout & geometry
    pub fake_title_bar_material: VisualEffectMaterial,
    pub fake_title_bar_corner_radius: f64,
    pub fake_title_bar_height: f64,
    pub bottom_bar_bounds: Rect,
    pub bottom_bar_frame_in_window: Rect,
    pub seek_controls_edge_insets: EdgeInsets,
    pub lyrics_content_insets: EdgeInsets,
    pub lyrics_scroller_insets: EdgeInsets,

    // Constraints
    pub return_button_top_constraint: LayoutConstraintState,
    pub return_button_leading_constraint: LayoutConstraintState,
    pub return_button_bottom_constraint: LayoutConstraintState,
    pub play_queue_button_top_constraint: LayoutConstraintState,
    pub play_queue_button_trailing_constraint: LayoutConstraintState,
    pub play_queue_button_bottom_constraint: LayoutConstraintState,
    pub fake_title_bar_height_constraint: LayoutConstraintState,
    pub playback_title_left_constraint: LayoutConstraintState,
    pub playback_title_button_constraints: [LayoutConstraintState; 2],
    pub video_view_bottom_constraint: LayoutConstraintState,
    pub video_view_bottom_to_view_constraint: LayoutConstraintState,

    // Transport & glass layout (macOS 26+)
    pub transport_button_names: Vec<String>,
    pub detached_transport_buttons: HashSet<String>,
    pub transport_stack_spacing: f64,
    pub transport_stack_distribution: StackDistribution,
    pub play_button_width_constraint: LayoutConstraintState,
    pub transport_height_constraint: LayoutConstraintState,
    pub transport_preferred_width_constraint: LayoutConstraintState,
    pub transport_width_with_edge_controls_constraint: LayoutConstraintState,
    pub transport_glass_width_constraint: LayoutConstraintState,
    pub jump_icon_symbol_point_size: Option<f64>,
    pub styled_buttons: Vec<PlaybackButtonStyle>,
    pub glass_views: Vec<GlassViewConfig>,

    // Library header buttons
    pub return_button: LibraryButtonState,
    pub play_queue_button: LibraryButtonState,

    // Picture-in-Picture & Playback end overlay
    pub retained_window_id: Option<u64>,
    pub vout_view_controller_active: bool,
    pub pip: PipSessionState,
    pub playback_end_view: PlaybackEndViewState,
    pub has_end_view_dismiss_handler: bool,

    // Registered notifications & emitted side-effect actions
    pub observed_notifications: Vec<&'static str>,
    pub pending_actions: Vec<ControllerAction>,
}

impl VlcMainVideoViewController {
    /// Mirrors `-[VLCMainVideoViewController init]`.
    pub fn new(use_classic_layout: bool) -> Self {
        let nib_name = if use_classic_layout {
            VLC_CLASSIC_MAIN_VIDEO_VIEW_NIB
        } else {
            VLC_MAIN_VIDEO_VIEW_NIB
        };

        let observed_notifications = vec![
            NOTIF_PLAYER_CURRENT_MEDIA_ITEM_CHANGED,
            NOTIF_PLAYER_TRACK_LIST_CHANGED,
            NOTIF_PLAYER_BUFFER_CHANGED,
            NOTIF_WINDOW_FLOAT_ON_TOP_CHANGED,
            NOTIF_SHOULD_SHOW_FULLSCREEN_CONTROLLER,
            NOTIF_PLAYER_PIP_CHANGED,
        ];

        Self {
            units: VlcUiUnits::default(),
            classic: use_classic_layout,
            nib_name,
            view_loaded: false,
            vout_view_attached_to_containing_view: false,
            vout_containing_view_attached_to_root: true,
            audio_decorative_view_attached: false,
            audio_decorative_cover_constraints_active: false,
            loading_indicator_hidden: false,
            loading_indicator_animating: false,
            float_on_top_indicator_hidden: true,
            float_on_top_indicator_alpha: 1.0,
            main_controls_alpha: 1.0,
            playing_item_display_field_hidden: false,
            titles_and_chapters_host_hidden: false,
            playback_rate_host_hidden: false,
            overlay_draw_gradient_for_top_controls: false,
            autohide_controls: false,
            display_library_controls: false,
            playback_settings_shown: false,
            is_fading_in: false,
            vout_taken: false,
            hide_controls_timer: AutohideTimerState::default(),
            fake_title_bar_material: VisualEffectMaterial::Titlebar,
            fake_title_bar_corner_radius: 0.0,
            fake_title_bar_height: 28.0,
            bottom_bar_bounds: Rect::new(0.0, 0.0, 600.0, 64.0),
            bottom_bar_frame_in_window: Rect::new(0.0, 0.0, 600.0, 64.0),
            seek_controls_edge_insets: EdgeInsets::default(),
            lyrics_content_insets: EdgeInsets::default(),
            lyrics_scroller_insets: EdgeInsets::default(),
            return_button_top_constraint: LayoutConstraintState::new(true, 0.0, LAYOUT_PRIORITY_REQUIRED),
            return_button_leading_constraint: LayoutConstraintState::new(true, 0.0, LAYOUT_PRIORITY_REQUIRED),
            return_button_bottom_constraint: LayoutConstraintState::new(false, 0.0, LAYOUT_PRIORITY_REQUIRED),
            play_queue_button_top_constraint: LayoutConstraintState::new(true, 0.0, LAYOUT_PRIORITY_REQUIRED),
            play_queue_button_trailing_constraint: LayoutConstraintState::new(true, 0.0, LAYOUT_PRIORITY_REQUIRED),
            play_queue_button_bottom_constraint: LayoutConstraintState::new(false, 0.0, LAYOUT_PRIORITY_REQUIRED),
            fake_title_bar_height_constraint: LayoutConstraintState::new(true, 28.0, LAYOUT_PRIORITY_REQUIRED),
            playback_title_left_constraint: LayoutConstraintState::new(true, 0.0, LAYOUT_PRIORITY_DEFAULT_HIGH),
            playback_title_button_constraints: [
                LayoutConstraintState::new(false, 0.0, LAYOUT_PRIORITY_DEFAULT_HIGH),
                LayoutConstraintState::new(false, 0.0, LAYOUT_PRIORITY_DEFAULT_HIGH),
            ],
            video_view_bottom_constraint: LayoutConstraintState::new(true, 0.0, LAYOUT_PRIORITY_REQUIRED),
            video_view_bottom_to_view_constraint: LayoutConstraintState::new(false, 0.0, LAYOUT_PRIORITY_REQUIRED),
            transport_button_names: vec![
                "backwardButton".to_string(),
                "jumpBackwardButton".to_string(),
                "playButton".to_string(),
                "jumpForwardButton".to_string(),
                "forwardButton".to_string(),
            ],
            detached_transport_buttons: HashSet::new(),
            transport_stack_spacing: 6.0,
            transport_stack_distribution: StackDistribution::Fill,
            play_button_width_constraint: LayoutConstraintState::new(true, 0.0, LAYOUT_PRIORITY_REQUIRED),
            transport_height_constraint: LayoutConstraintState::new(true, 0.0, LAYOUT_PRIORITY_REQUIRED),
            transport_preferred_width_constraint: LayoutConstraintState::new(true, 0.0, LAYOUT_PRIORITY_REQUIRED),
            transport_width_with_edge_controls_constraint: LayoutConstraintState::new(
                true,
                0.0,
                LAYOUT_PRIORITY_REQUIRED,
            ),
            transport_glass_width_constraint: LayoutConstraintState::new(
                true,
                0.0,
                LAYOUT_PRIORITY_DEFAULT_HIGH,
            ),
            jump_icon_symbol_point_size: None,
            styled_buttons: Vec::new(),
            glass_views: Vec::new(),
            return_button: LibraryButtonState {
                hidden: true,
                cell_height: 18.0,
                ..LibraryButtonState::default()
            },
            play_queue_button: LibraryButtonState {
                hidden: true,
                cell_height: 18.0,
                ..LibraryButtonState::default()
            },
            retained_window_id: None,
            vout_view_controller_active: false,
            pip: PipSessionState::default(),
            playback_end_view: PlaybackEndViewState::default(),
            has_end_view_dismiss_handler: false,
            observed_notifications,
            pending_actions: Vec::new(),
        }
    }

    /// Drains and returns pending side-effect actions emitted since the last drain.
    pub fn take_actions(&mut self) -> Vec<ControllerAction> {
        std::mem::take(&mut self.pending_actions)
    }

    /// Mirrors `-[VLCMainVideoViewController viewDidLoad]`.
    pub fn view_did_load(
        &mut self,
        window: &WindowContext,
        player: &PlayerContext,
        macos_26_glass_available: bool,
        macos_11_symbols_available: bool,
    ) {
        self.loading_indicator_hidden = true;
        self.fake_title_bar_material = VisualEffectMaterial::Titlebar;
        self.fake_title_bar_corner_radius = 0.0;

        if !self.classic {
            self.setup_playback_title();
            self.setup_seek_controls_padding();
            self.setup_transport_button_stack(macos_11_symbols_available);
            if macos_26_glass_available {
                self.setup_playback_controls_glass();
            }
            self.setup_standalone_playback_buttons(0.0, 0.0);
        }

        self.float_on_top_indicator_hidden = !player.video_on_top;
        self.autohide_controls = true;

        self.set_display_library_controls(false);
        self.update_library_controls(window);

        self.return_button_bottom_constraint.active = false;
        self.play_queue_button_bottom_constraint.active = false;

        self.update_decorative_view_visibility_on_controller_change(player);
        self.pending_actions.push(ControllerAction::UpdateControlsBar);
        self.update_float_on_top_indicator(player.video_on_top);
        self.update_lyrics_insets();

        if self.classic {
            self.video_view_bottom_to_view_constraint.active = false;
            if macos_26_glass_available {
                self.glass_views.push(GlassViewConfig::default());
            }
        }

        self.view_loaded = true;
    }

    /// Mirrors `-[VLCMainVideoViewController setupSeekControlsPadding]`.
    pub fn setup_seek_controls_padding(&mut self) {
        let horizontal = self.units.medium_spacing + self.units.small_spacing;
        let vertical = self.units.small_spacing;
        self.seek_controls_edge_insets =
            EdgeInsets::new(vertical, horizontal, vertical, horizontal);
    }

    /// Mirrors `-[VLCMainVideoViewController setupPlaybackTitle]`.
    pub fn setup_playback_title(&mut self) {
        self.playback_title_left_constraint.priority = LAYOUT_PRIORITY_DEFAULT_HIGH;
        for constraint in &mut self.playback_title_button_constraints {
            constraint.priority = LAYOUT_PRIORITY_DEFAULT_HIGH;
        }
    }

    /// Mirrors `-[VLCMainVideoViewController setupTransportButtonStack]`.
    pub fn setup_transport_button_stack(&mut self, macos_11_symbols_available: bool) {
        if macos_11_symbols_available {
            self.jump_icon_symbol_point_size = Some(self.units.medium_icon_size);
        }
        self.transport_stack_distribution = StackDistribution::GravityAreas;
    }

    /// Mirrors `-[VLCMainVideoViewController setupPlaybackControlsGlass]` (macOS 26+).
    pub fn setup_playback_controls_glass(&mut self) {
        let button_names = [
            "backwardButton",
            "jumpBackwardButton",
            "playButton",
            "jumpForwardButton",
            "forwardButton",
            "muteVolumeButton",
            "audioButton",
            "lyricsButton",
            "subtitlesButton",
            "pipButton",
            "fullscreenButton",
            "overflowButton",
        ];

        let control_size = self.units.small_playback_control_button_size;
        self.styled_buttons.clear();
        for name in button_names {
            let is_play = name == "playButton";
            self.styled_buttons.push(PlaybackButtonStyle {
                name: name.to_string(),
                is_play_button: is_play,
                bezel_style: BezelStyle::RoundRect,
                border_shape: BorderShape::Circle,
                bordered: true,
                shows_border_only_while_mouse_inside: true,
                fixed_size: if is_play {
                    None
                } else {
                    Some(Size::new(control_size, control_size))
                },
                min_width: if is_play { Some(control_size) } else { None },
            });
        }

        let play_button_size = self.units.medium_playback_control_button_size;
        self.play_button_width_constraint.constant = play_button_size;
        self.transport_height_constraint.constant = play_button_size;

        let button_count = self.transport_button_names.len().max(1);
        self.transport_preferred_width_constraint.constant = play_button_size
            + (button_count - 1) as f64 * (control_size + self.transport_stack_spacing)
            + self.units.playback_transport_horizontal_padding();

        let minimum_side_width = control_size + 2.0 * self.units.small_spacing;
        self.transport_width_with_edge_controls_constraint.constant = -2.0 * minimum_side_width;

        // Leading controls glass, trailing controls glass, transport glass, seek controls glass
        self.glass_views.clear();
        for _ in 0..4 {
            self.glass_views.push(GlassViewConfig::default());
        }
        self.update_transport_glass_width_excluding_views(&[]);

        // Titles & chapters button + playback rate capsule button
        self.styled_buttons.push(PlaybackButtonStyle {
            name: "titlesAndChaptersButton".to_string(),
            is_play_button: false,
            bezel_style: BezelStyle::Glass,
            border_shape: BorderShape::Circle,
            bordered: true,
            shows_border_only_while_mouse_inside: false,
            fixed_size: None,
            min_width: None,
        });
        self.styled_buttons.push(PlaybackButtonStyle {
            name: "playbackRateButton".to_string(),
            is_play_button: false,
            bezel_style: BezelStyle::Glass,
            border_shape: BorderShape::Capsule,
            bordered: true,
            shows_border_only_while_mouse_inside: false,
            fixed_size: None,
            min_width: None,
        });
    }

    /// Mirrors `-[VLCMainVideoViewController updateTransportGlassWidthExcludingViews:]`.
    pub fn update_transport_glass_width_excluding_views(&mut self, newly_detached: &[&str]) {
        let mut combined_detached: HashSet<&str> = self
            .detached_transport_buttons
            .iter()
            .map(String::as_str)
            .collect();
        for name in newly_detached {
            combined_detached.insert(*name);
        }

        let total = self.transport_button_names.len() as isize;
        let detached = combined_detached.len() as isize;
        let visible_count = (total - detached).max(1) as usize;
        let horizontal_padding = if visible_count > 1 {
            self.units.playback_transport_horizontal_padding()
        } else {
            0.0
        };

        self.transport_glass_width_constraint.constant =
            self.units.medium_playback_control_button_size
                + (visible_count - 1) as f64
                    * (self.units.small_playback_control_button_size + self.transport_stack_spacing)
                + horizontal_padding;
    }

    /// Mirrors `stackView:willDetachViews:`.
    pub fn stack_view_will_detach_views(&mut self, views: &[&str]) {
        for v in views {
            self.detached_transport_buttons.insert((*v).to_string());
        }
        self.update_transport_glass_width_excluding_views(views);
    }

    /// Mirrors `stackView:didReattachViews:`.
    pub fn stack_view_did_reattach_views(&mut self, views: &[&str]) {
        for v in views {
            self.detached_transport_buttons.remove(*v);
        }
        self.update_transport_glass_width_excluding_views(&[]);
    }

    /// Mirrors `setupStandalonePlaybackButtons` initial update.
    pub fn setup_standalone_playback_buttons(
        &mut self,
        leading_spacer_width: f64,
        trailing_spacer_width: f64,
    ) {
        self.update_standalone_playback_button_visibility(
            leading_spacer_width,
            self.units.small_playback_control_button_size,
            trailing_spacer_width,
            self.units.small_playback_control_button_size,
        );
    }

    /// Mirrors `updateStandalonePlaybackButtonVisibility:`.
    pub fn update_standalone_playback_button_visibility(
        &mut self,
        leading_spacer_width: f64,
        titles_and_chapters_width: f64,
        trailing_spacer_width: f64,
        playback_rate_width: f64,
    ) {
        let spacing = self.units.small_spacing;
        self.titles_and_chapters_host_hidden =
            leading_spacer_width < titles_and_chapters_width + spacing;
        self.playback_rate_host_hidden = trailing_spacer_width < playback_rate_width + spacing;
    }

    /// Mirrors `-[VLCMainVideoViewController updateLyricsInsets]`.
    pub fn update_lyrics_insets(&mut self) {
        let top_inset = self.fake_title_bar_height + self.units.large_spacing * 3.0;
        let bottom_inset = self.bottom_bar_frame_in_window.size.height + self.units.large_spacing;
        self.lyrics_content_insets = EdgeInsets::new(top_inset, 0.0, bottom_inset, 0.0);
        self.lyrics_scroller_insets = EdgeInsets::new(top_inset, 0.0, 0.0, 0.0);
    }

    /// Mirrors `-[VLCMainVideoViewController isVisualizationActive]`.
    pub fn is_visualization_active(visual_plugin: Option<&str>) -> bool {
        matches!(visual_plugin, Some(s) if !s.is_empty())
    }

    /// Mirrors `-[VLCMainVideoViewController updateDecorativeViewVisibilityOnControllerChange:]`.
    pub fn update_decorative_view_visibility_on_controller_change(
        &mut self,
        player: &PlayerContext,
    ) {
        let is_audio_only = player.current_media_is_audio_only;
        let is_visual_active = Self::is_visualization_active(player.visual_plugin.as_deref());
        let decorative_view_visible = is_audio_only && !is_visual_active;

        // Keep voutView mounted inside voutContainingView so WindowEnable never races
        // against a detached view when an audio item later exposes a video track.
        self.vout_view_attached_to_containing_view = true;
        self.audio_decorative_view_attached = decorative_view_visible;

        if decorative_view_visible {
            self.set_autohide_controls(false, &WindowContext::default(), player);
            self.apply_audio_decorative_view_foreground_cover_art_view_constraints();
        } else {
            self.audio_decorative_cover_constraints_active = false;
            let autohide = !self.classic;
            self.set_autohide_controls(autohide, &WindowContext::default(), player);
        }
    }

    /// Mirrors `-[VLCMainVideoViewController applyAudioDecorativeViewForegroundCoverArtViewConstraints]`.
    pub fn apply_audio_decorative_view_foreground_cover_art_view_constraints(&mut self) {
        if self.classic {
            return;
        }
        if !self.vout_containing_view_attached_to_root || !self.audio_decorative_view_attached {
            return;
        }
        self.audio_decorative_cover_constraints_active = true;
    }

    /// Mirrors `-[VLCMainVideoViewController playerCurrentMediaItemChanged:]`.
    pub fn player_current_media_item_changed(&mut self, player: &PlayerContext) {
        self.update_decorative_view_visibility_on_controller_change(player);
        self.playback_end_view.countdown_active = false;
        self.playback_end_view.attached_to_superview = false;
    }

    /// Mirrors `-[VLCMainVideoViewController playerCurrentItemTrackListChanged:]`.
    pub fn player_current_item_track_list_changed(&mut self, player: &PlayerContext) {
        self.update_decorative_view_visibility_on_controller_change(player);
    }

    /// Mirrors `-[VLCMainVideoViewController playerBufferChanged:]`.
    pub fn player_buffer_changed(&mut self, buffer_fill: f32) -> VlcResult<()> {
        if !buffer_fill.is_finite() {
            return Err(VlcError::InvalidArg(
                "buffer fill must be finite".to_string(),
            ));
        }
        self.loading_indicator_hidden = buffer_fill == 1.0;
        if self.loading_indicator_hidden {
            self.loading_indicator_animating = false;
            self.pending_actions
                .push(ControllerAction::StopLoadingAnimation);
        } else {
            self.loading_indicator_animating = true;
            self.pending_actions
                .push(ControllerAction::StartLoadingAnimation);
        }
        Ok(())
    }

    /// Mirrors `-[VLCMainVideoViewController floatOnTopChanged:]`.
    pub fn float_on_top_changed(
        &mut self,
        notification_window_id: u64,
        self_window_id: u64,
        video_on_top: bool,
    ) {
        if notification_window_id != self_window_id {
            return;
        }
        self.update_float_on_top_indicator(video_on_top);
    }

    /// Mirrors `-[VLCMainVideoViewController updateFloatOnTopIndicator]`.
    pub fn update_float_on_top_indicator(&mut self, video_on_top: bool) {
        self.float_on_top_indicator_hidden = !video_on_top;
    }

    /// Mirrors `-[VLCMainVideoViewController mouseOnControls]`.
    pub fn mouse_on_controls(&self, window: &WindowContext) -> bool {
        let mouse_pos = window.mouse_location;
        // Convert window coordinates into bottomBar bounds coordinates.
        let bottom_bar_point = Point::new(
            mouse_pos.x - self.bottom_bar_frame_in_window.origin.x,
            mouse_pos.y - self.bottom_bar_frame_in_window.origin.y,
        );
        self.bottom_bar_bounds.contains_point(bottom_bar_point)
            || self.return_button.frame.contains_point(mouse_pos)
            || self.play_queue_button.frame.contains_point(mouse_pos)
    }

    /// Computes autohide timeout in seconds (`MAX(timeout_ms / 1000, 1)`).
    pub const fn compute_autohide_timeout_sec(mouse_hide_timeout_ms: i64) -> i64 {
        let sec = mouse_hide_timeout_ms / 1000;
        if sec > MIN_AUTOHIDE_TIMEOUT_SEC {
            sec
        } else {
            MIN_AUTOHIDE_TIMEOUT_SEC
        }
    }

    /// Mirrors `-[VLCMainVideoViewController stopAutohideTimer]`.
    pub fn stop_autohide_timer(&mut self) {
        self.hide_controls_timer.valid = false;
    }

    /// Mirrors `-[VLCMainVideoViewController startAutohideTimer]`.
    pub fn start_autohide_timer(&mut self, mouse_hide_timeout_ms: i64) {
        if self.hide_controls_timer.valid {
            return;
        }
        self.hide_controls_timer = AutohideTimerState {
            valid: true,
            interval_sec: Self::compute_autohide_timeout_sec(mouse_hide_timeout_ms),
        };
    }

    /// Mirrors `-[VLCMainVideoViewController shouldHideControls:]`.
    pub fn should_hide_controls(&mut self, window: &WindowContext, player: &PlayerContext) {
        if self.playback_settings_shown {
            self.stop_autohide_timer();
            self.start_autohide_timer(player.mouse_hide_timeout_ms);
            return;
        }
        self.hide_controls(window, player);
        self.pending_actions
            .push(ControllerAction::SetCursorHiddenUntilMouseMoves(true));
    }

    /// Mirrors `-[VLCMainVideoViewController hideControls]`.
    pub fn hide_controls(&mut self, window: &WindowContext, player: &PlayerContext) {
        if self.vout_taken {
            return;
        }

        self.stop_autohide_timer();

        if self.mouse_on_controls(window) {
            self.show_controls(window, player);
            return;
        }

        if self.classic {
            self.video_view_bottom_constraint.active = false;
            self.video_view_bottom_to_view_constraint.active = true;
        }

        self.main_controls_alpha = 0.0;
        self.float_on_top_indicator_alpha = 0.0;
        self.pending_actions
            .push(ControllerAction::AnimateControlsAlpha {
                target_alpha: 0.0,
                duration_sec: self.units.controls_fade_animation_duration_sec,
                is_fade_in: false,
            });
    }

    /// Mirrors `-[VLCMainVideoViewController setAutohideControls:]`.
    pub fn set_autohide_controls(
        &mut self,
        autohide: bool,
        window: &WindowContext,
        player: &PlayerContext,
    ) {
        if self.autohide_controls == autohide {
            return;
        }
        self.autohide_controls = autohide;
        if autohide {
            self.start_autohide_timer(player.mouse_hide_timeout_ms);
        } else {
            self.show_controls(window, player);
        }
    }

    /// Mirrors `-[VLCMainVideoViewController shouldShowControls:]`.
    pub fn should_show_controls(&mut self, window: &WindowContext, player: &PlayerContext) {
        self.show_controls(window, player);
    }

    /// Mirrors `-[VLCMainVideoViewController showControls]`.
    pub fn show_controls(&mut self, window: &WindowContext, player: &PlayerContext) {
        if self.vout_taken {
            return;
        }

        self.stop_autohide_timer();
        self.update_library_controls(window);

        if self.classic {
            self.video_view_bottom_to_view_constraint.active = false;
            self.video_view_bottom_constraint.active = true;
        }

        if !self.autohide_controls {
            self.main_controls_alpha = 1.0;
            self.pending_actions
                .push(ControllerAction::SetControlsAlphaImmediate(1.0));
            return;
        }

        self.is_fading_in = true;
        self.main_controls_alpha = 1.0;
        self.float_on_top_indicator_alpha = 1.0;
        self.pending_actions
            .push(ControllerAction::AnimateControlsAlpha {
                target_alpha: 1.0,
                duration_sec: self.units.controls_fade_animation_duration_sec,
                is_fade_in: true,
            });
        // Complete fade-in and arm autohide timer.
        self.is_fading_in = false;
        self.start_autohide_timer(player.mouse_hide_timeout_ms);
    }

    /// Mirrors `-[VLCMainVideoViewController setDisplayLibraryControls:]`.
    pub fn set_display_library_controls(&mut self, display_library_controls: bool) {
        self.display_library_controls = display_library_controls;
        self.return_button.hidden = !display_library_controls;
        self.play_queue_button.hidden = !display_library_controls;
        for constraint in &mut self.playback_title_button_constraints {
            constraint.active = display_library_controls;
        }
    }

    /// Mirrors `-[VLCMainVideoViewController windowButtonsRect]`.
    pub fn window_buttons_rect(window: &WindowContext) -> Rect {
        let mut button_box = Rect::ZERO;
        if let Some(close) = window.close_button_frame {
            button_box = button_box.union(close);
        }
        if let Some(minimize) = window.minimize_button_frame {
            button_box = button_box.union(minimize);
        }
        if let Some(zoom) = window.zoom_button_frame {
            button_box = button_box.union(zoom);
        }
        button_box
    }

    /// Mirrors `-[VLCMainVideoViewController updateLibraryControls]` on macOS 11+ (with fallback flag).
    pub fn update_library_controls(&mut self, window: &WindowContext) {
        self.update_library_controls_with_os(window, true);
    }

    /// Parameterized version of `updateLibraryControls` supporting pre-macOS 11 layout logic.
    pub fn update_library_controls_with_os(&mut self, window: &WindowContext, macos_11_or_later: bool) {
        let window_titlebar_height = window.titlebar_height;
        let window_fullscreen = window.is_in_native_fullscreen || window.fullscreen;
        let place_in_fake_toolbar = window.titlebar_appears_transparent && !window_fullscreen;

        let button_top_space = if place_in_fake_toolbar {
            0.0
        } else {
            self.units.large_spacing
        };

        let fake_height = if window_fullscreen {
            0.0
        } else {
            window_titlebar_height
        };
        self.fake_title_bar_height = fake_height;
        self.fake_title_bar_height_constraint.constant = fake_height;

        let window_button_box = Self::window_buttons_rect(window);
        self.playback_title_left_constraint.constant =
            window_button_box.max_x() + self.units.medium_spacing;
        self.playing_item_display_field_hidden =
            !place_in_fake_toolbar || window_titlebar_height <= 0.0;

        if !self.display_library_controls {
            return;
        }

        if !self
            .observed_notifications
            .contains(&NOTIF_VIDEO_WINDOW_DID_ENTER_FULLSCREEN)
        {
            self.observed_notifications
                .push(NOTIF_VIDEO_WINDOW_DID_ENTER_FULLSCREEN);
        }

        self.return_button_top_constraint.constant = button_top_space;
        self.play_queue_button_top_constraint.constant = button_top_space;
        self.return_button_bottom_constraint.active = place_in_fake_toolbar;
        self.play_queue_button_bottom_constraint.active = place_in_fake_toolbar;

        let mut button_size = ControlSize::Regular;
        if macos_11_or_later {
            if !place_in_fake_toolbar {
                button_size = ControlSize::Large;
            } else if window.toolbar_style != WindowToolbarStyle::Unified {
                button_size = ControlSize::Mini;
            }
        } else if place_in_fake_toolbar {
            button_size = ControlSize::Mini;
        }

        let previous_button_size = self.play_queue_button.control_size;
        self.return_button.control_size = button_size;
        self.play_queue_button.control_size = button_size;

        // Reset and restore button state when size changes so recessed toggle highlight updates.
        if previous_button_size != button_size {
            let saved_return_state = self.return_button.state;
            let saved_queue_state = self.play_queue_button.state;
            self.return_button.state = ControlStateValue::Off;
            self.play_queue_button.state = ControlStateValue::Off;
            self.return_button.state = saved_return_state;
            self.play_queue_button.state = saved_queue_state;
            self.return_button.state_reset_count += 1;
            self.play_queue_button.state_reset_count += 1;
        }

        let real_button_space = (window_titlebar_height - self.play_queue_button.cell_height) / 2.0;
        self.return_button_leading_constraint.constant = if place_in_fake_toolbar {
            window_button_box.size.width + self.units.medium_spacing + real_button_space
        } else {
            self.units.large_spacing
        };
        self.play_queue_button_trailing_constraint.constant = if place_in_fake_toolbar {
            real_button_space
        } else {
            self.units.large_spacing
        };

        self.overlay_draw_gradient_for_top_controls = !place_in_fake_toolbar;
        self.pending_actions
            .push(ControllerAction::OverlayNeedsDisplay);
    }

    /// Mirrors `-[VLCMainVideoViewController pipIsActive]`.
    pub fn pip_is_active(&self) -> bool {
        self.vout_view_controller_active
    }

    /// Computes PiP aspect ratio from the first `EsCategory::Video` elementary stream,
    /// applying sample aspect ratio scaling matching `pictureInPictureChanged:`.
    pub fn compute_pip_aspect_ratio(video_tracks: &[VideoTrackFormat]) -> Option<Size> {
        for track in video_tracks {
            if track.category != EsCategory::Video {
                continue;
            }
            let width = track.visible_width;
            let mut height = track.visible_height;
            if track.sar.num != 0 && track.sar.den != 0 {
                height = (height.saturating_mul(track.sar.den)) / track.sar.num;
            }
            return Some(Size::new(width as f64, height as f64));
        }
        None
    }

    /// Mirrors `-[VLCMainVideoViewController pictureInPictureChanged:]`.
    pub fn picture_in_picture_changed(&mut self, window: &WindowContext, player: &PlayerContext) {
        if self.pip_is_active() {
            return;
        }

        if window.fullscreen && !window.is_in_native_fullscreen {
            self.pending_actions
                .push(ControllerAction::LeaveFullscreenWithoutAnimation(
                    window.window_id,
                ));
        }

        self.pending_actions
            .push(ControllerAction::OrderOutWindow(window.window_id));
        self.retained_window_id = Some(window.window_id);

        self.vout_view_controller_active = true;
        let _acquired = self.acquire_video_view();

        self.pip.aspect_ratio = Self::compute_pip_aspect_ratio(&player.video_tracks);
        self.pip.title = player.window_title.clone();
        self.pip.user_can_resize = true;
        self.pip.bounds_change_handler_installed = !player.current_media_is_audio_only;
        self.pip.presented = true;
        self.pending_actions
            .push(ControllerAction::PresentPipViewController);

        if window.kind == HostWindowKind::LibraryWindow {
            self.return_to_library(window);
        }
    }

    /// Mirrors `-[VLCMainVideoViewController togglePlayQueue:]`.
    pub fn toggle_play_queue(&mut self, window: &WindowContext) {
        if window.kind == HostWindowKind::LibraryWindow {
            self.pending_actions
                .push(ControllerAction::TogglePlayQueueSidebar);
        }
    }

    /// Mirrors `-[VLCMainVideoViewController returnToLibrary:]`.
    pub fn return_to_library(&mut self, window: &WindowContext) {
        if self.playback_end_view.instantiated {
            self.playback_end_view.countdown_active = false;
            self.playback_end_view.attached_to_superview = false;
        }
        match window.kind {
            HostWindowKind::LibraryWindow => {
                self.pending_actions
                    .push(ControllerAction::DisableVideoPlaybackAppearance);
            }
            HostWindowKind::StandaloneVideoWindow => {
                self.pending_actions.push(ControllerAction::CloseWindow);
            }
        }
    }

    /// Mirrors `-[VLCMainVideoViewController acquireVideoView]`.
    pub fn acquire_video_view(&mut self) -> Option<()> {
        if self.vout_taken {
            return None;
        }
        self.vout_taken = true;
        self.vout_containing_view_attached_to_root = false;
        Some(())
    }

    /// Mirrors `-[VLCMainVideoViewController returnVideoView:]`.
    pub fn return_video_view(&mut self) {
        self.vout_containing_view_attached_to_root = true;
        if self.classic {
            self.video_view_bottom_constraint.active = true;
            self.video_view_bottom_to_view_constraint.active = false;
        }
        self.apply_audio_decorative_view_foreground_cover_art_view_constraints();
        self.vout_taken = false;
    }

    /// Mirrors `-[VLCMainVideoViewController displayPlaybackEndView]`.
    pub fn display_playback_end_view(&mut self) {
        if !self.playback_end_view.instantiated {
            self.playback_end_view.instantiated = true;
            for notif in [
                NOTIF_PLAYBACK_END_RETURN_TO_LIBRARY,
                NOTIF_PLAYBACK_END_HIDE,
            ] {
                if !self.observed_notifications.contains(&notif) {
                    self.observed_notifications.push(notif);
                }
            }
        }
        self.playback_end_view.hide_library_controls = !self.display_library_controls;
        self.playback_end_view.attached_to_superview = true;
        self.playback_end_view.countdown_active = true;
    }

    /// Mirrors `-[VLCMainVideoViewController playbackEndViewReturnToLibrary:]`.
    pub fn playback_end_view_return_to_library(&mut self, window: &WindowContext) {
        if self.has_end_view_dismiss_handler {
            self.pending_actions
                .push(ControllerAction::InvokeEndViewDismissHandler);
        } else {
            self.return_to_library(window);
        }
    }

    /// Mirrors `-[VLCMainVideoViewController playbackEndViewHide:]`.
    pub fn playback_end_view_hide(&mut self) {
        self.playback_end_view.attached_to_superview = false;
        if self.has_end_view_dismiss_handler {
            self.pending_actions
                .push(ControllerAction::InvokeEndViewDismissHandler);
        }
    }

    /// Mirrors `PIPViewControllerDelegate` `pipShouldClose:`.
    pub fn pip_should_close(&self) -> bool {
        true
    }

    /// Mirrors `PIPViewControllerDelegate` `pipWillClose:`.
    pub fn pip_will_close(&mut self, window: &WindowContext) {
        if let Some(window_id) = self.retained_window_id.take() {
            self.pip.replacement_window_id = Some(window_id);
            self.pip.replacement_rect = window.view_frame;
            if window.kind == HostWindowKind::LibraryWindow {
                self.pending_actions
                    .push(ControllerAction::EnableVideoPlaybackAppearance);
            }
            self.pending_actions
                .push(ControllerAction::MakeWindowKeyAndOrderFront(window_id));
        } else {
            self.pip.replacement_window_id = None;
            self.pip.replacement_rect = window.view_frame;
        }
    }

    /// Mirrors `PIPViewControllerDelegate` `pipDidClose:`.
    pub fn pip_did_close(&mut self) {
        self.return_video_view();
        self.vout_view_controller_active = false;
        self.pip.presented = false;
    }

    /// Mirrors `PIPViewControllerDelegate` `pipActionPlay:`.
    pub fn pip_action_play(&mut self, player: &PlayerContext) {
        if player.player_state == PlayerState::Paused {
            self.pending_actions.push(ControllerAction::PlayerResume);
        } else {
            self.pending_actions.push(ControllerAction::PlayerStart);
        }
    }

    /// Mirrors `PIPViewControllerDelegate` `pipAction:skipInterval:`.
    pub fn pip_action_skip_interval(&mut self, player: &PlayerContext, interval_sec: f64) {
        if player.seekable && interval_sec.is_finite() {
            let ticks = (interval_sec * CLOCK_FREQ as f64).round() as VlcTick;
            self.pending_actions
                .push(ControllerAction::PlayerJumpByTime(ticks));
        }
    }

    /// Mirrors `PIPViewControllerDelegate` `pipActionStop:`.
    pub fn pip_action_stop(&mut self) {
        self.pending_actions.push(ControllerAction::PlayerPause);
    }

    /// Mirrors `PIPViewControllerDelegate` `pipActionPause:`.
    pub fn pip_action_pause(&mut self) {
        self.pending_actions.push(ControllerAction::PlayerPause);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_insets_and_glass_transport_width() {
        let mut ctrl = VlcMainVideoViewController::new(false);
        assert_eq!(ctrl.nib_name, VLC_MAIN_VIDEO_VIEW_NIB);
        assert!(!ctrl.classic);

        ctrl.setup_seek_controls_padding();
        assert_eq!(
            ctrl.seek_controls_edge_insets,
            EdgeInsets::new(4.0, 12.0, 4.0, 12.0)
        );

        ctrl.setup_playback_controls_glass();
        // 5 transport buttons: 32 + 4 * (24 + 6) + (32 - 24) = 32 + 120 + 8 = 160
        assert_eq!(ctrl.transport_glass_width_constraint.constant, 160.0);

        // Detaching 4 buttons leaves 1 visible button -> no extra horizontal padding
        ctrl.stack_view_will_detach_views(&[
            "backwardButton",
            "jumpBackwardButton",
            "jumpForwardButton",
            "forwardButton",
        ]);
        assert_eq!(ctrl.transport_glass_width_constraint.constant, 32.0);

        ctrl.stack_view_did_reattach_views(&["backwardButton", "forwardButton"]);
        // 3 visible buttons -> 32 + 2*(24+6) + 8 = 100
        assert_eq!(ctrl.transport_glass_width_constraint.constant, 100.0);
    }

    #[test]
    fn autohide_controls_and_mouse_hit_testing() {
        let mut ctrl = VlcMainVideoViewController::new(true);
        assert_eq!(ctrl.nib_name, VLC_CLASSIC_MAIN_VIDEO_VIEW_NIB);

        let mut window = WindowContext::default();
        let mut player = PlayerContext {
            mouse_hide_timeout_ms: 400, // < 1000ms clamps to 1s
            ..PlayerContext::default()
        };

        ctrl.view_did_load(&window, &player, false, true);
        assert!(ctrl.loading_indicator_hidden);
        assert_eq!(
            VlcMainVideoViewController::compute_autohide_timeout_sec(player.mouse_hide_timeout_ms),
            1
        );

        // Mouse over bottom bar keeps controls visible instead of hiding
        window.mouse_location = Point::new(100.0, 20.0);
        assert!(ctrl.mouse_on_controls(&window));
        ctrl.hide_controls(&window, &player);
        assert_eq!(ctrl.main_controls_alpha, 1.0);

        // Move mouse outside controls and hide -> classic bottom constraint switches
        window.mouse_location = Point::new(200.0, 300.0);
        ctrl.playback_settings_shown = true;
        ctrl.should_hide_controls(&window, &player);
        assert_eq!(ctrl.main_controls_alpha, 1.0);
        assert!(ctrl.hide_controls_timer.valid);

        ctrl.playback_settings_shown = false;
        ctrl.should_hide_controls(&window, &player);
        assert_eq!(ctrl.main_controls_alpha, 0.0);
        assert!(!ctrl.video_view_bottom_constraint.active);
        assert!(ctrl.video_view_bottom_to_view_constraint.active);
        assert!(ctrl
            .take_actions()
            .contains(&ControllerAction::SetCursorHiddenUntilMouseMoves(true)));

        // Buffer state drives loading indicator
        player.visual_plugin = Some("spectrometer".to_string());
        assert!(VlcMainVideoViewController::is_visualization_active(
            player.visual_plugin.as_deref()
        ));
        ctrl.player_buffer_changed(0.5).unwrap();
        assert!(!ctrl.loading_indicator_hidden);
        assert!(ctrl.loading_indicator_animating);
        ctrl.player_buffer_changed(1.0).unwrap();
        assert!(ctrl.loading_indicator_hidden);
        assert!(!ctrl.loading_indicator_animating);
    }

    #[test]
    fn library_controls_toolbar_and_button_sizes() {
        let mut ctrl = VlcMainVideoViewController::new(false);
        ctrl.set_display_library_controls(true);
        assert!(!ctrl.return_button.hidden);
        assert!(!ctrl.play_queue_button.hidden);

        let mut window = WindowContext::default();
        ctrl.update_library_controls(&window);
        // Unified toolbar + non-fullscreen -> placed in fake toolbar with Regular size
        assert_eq!(ctrl.return_button.control_size, ControlSize::Regular);
        assert!(ctrl.return_button_bottom_constraint.active);
        assert!(!ctrl.overlay_draw_gradient_for_top_controls);

        // Fullscreen disables fake toolbar placement and promotes buttons to Large
        window.fullscreen = true;
        ctrl.update_library_controls(&window);
        assert_eq!(ctrl.fake_title_bar_height, 0.0);
        assert_eq!(ctrl.return_button.control_size, ControlSize::Large);
        assert!(!ctrl.return_button_bottom_constraint.active);
        assert!(ctrl.overlay_draw_gradient_for_top_controls);
        assert_eq!(ctrl.return_button.state_reset_count, 1);
    }

    #[test]
    fn pip_lifecycle_aspect_ratio_and_actions() {
        let mut ctrl = VlcMainVideoViewController::new(false);
        let window = WindowContext {
            window_id: 42,
            kind: HostWindowKind::LibraryWindow,
            fullscreen: true,
            is_in_native_fullscreen: false,
            view_frame: Rect::new(0.0, 0.0, 1920.0, 1080.0),
            ..WindowContext::default()
        };
        let player = PlayerContext {
            current_media_is_audio_only: false,
            player_state: PlayerState::Paused,
            seekable: true,
            window_title: "Sample Clip".to_string(),
            video_tracks: vec![
                VideoTrackFormat {
                    category: EsCategory::Audio,
                    visible_width: 0,
                    visible_height: 0,
                    sar: VlcRational::new(1, 1),
                },
                VideoTrackFormat {
                    category: EsCategory::Video,
                    visible_width: 1920,
                    visible_height: 1080,
                    sar: VlcRational::new(4, 3),
                },
            ],
            ..PlayerContext::default()
        };

        ctrl.picture_in_picture_changed(&window, &player);
        assert!(ctrl.pip_is_active());
        assert!(ctrl.vout_taken);
        assert_eq!(ctrl.retained_window_id, Some(42));
        // 1080 * 3 / 4 = 810
        assert_eq!(ctrl.pip.aspect_ratio, Some(Size::new(1920.0, 810.0)));
        assert!(ctrl.acquire_video_view().is_none());

        ctrl.pip_action_play(&player);
        ctrl.pip_action_skip_interval(&player, 15.0);
        ctrl.pip_action_pause();
        let actions = ctrl.take_actions();
        assert!(actions.contains(&ControllerAction::PlayerResume));
        assert!(actions.contains(&ControllerAction::PlayerJumpByTime(vlc_tick_from_sec(15))));
        assert!(actions.contains(&ControllerAction::PlayerPause));

        assert!(ctrl.pip_should_close());
        ctrl.pip_will_close(&window);
        assert_eq!(ctrl.pip.replacement_window_id, Some(42));
        ctrl.pip_did_close();
        assert!(!ctrl.pip_is_active());
        assert!(!ctrl.vout_taken);
    }
}
