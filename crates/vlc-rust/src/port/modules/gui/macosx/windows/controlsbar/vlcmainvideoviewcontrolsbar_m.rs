//! Pure-Rust port of `modules/gui/macosx/windows/controlsbar/VLCMainVideoViewControlsBar.m`.
//!
//! Upstream provenance:
//! - Source file: `videolan/vlc` — `modules/gui/macosx/windows/controlsbar/VLCMainVideoViewControlsBar.m`
//! - Copyright (C) 2023 VLC authors and VideoLAN (Author: Claudio Cambra)
//! - License: GPL-2.0-or-later (and compatible with LGPL-2.1-or-later project distribution)
//!
//! This module models the main video view controls bar state machine, button and
//! accessibility synchronization, playback-settings and overflow popovers,
//! 3-column overflow grid layout, smoothstep popover resize animation, and
//! vout `video-on-top` variable interaction in safe, self-contained pure Rust.

use std::collections::HashMap;

use crate::prelude::{CLOCK_FREQ, VlcError, VlcResult, VlcTick, VlcValue};

/// Timer interval for animated overflow popover resizing (`VLCOverflowResizeFrameInterval = 1.0 / 60.0`).
pub const VLC_OVERFLOW_RESIZE_FRAME_INTERVAL: f64 = 1.0 / 60.0;

/// Equivalent frame interval expressed as a `VlcTick` (~16,666 us at 60 Hz).
pub const VLC_OVERFLOW_RESIZE_FRAME_TICK: VlcTick = CLOCK_FREQ / 60;

/// Fixed column count in `VLCPlaybackOverflowGrid`.
pub const OVERFLOW_GRID_COLUMN_COUNT: usize = 3;

/// `VLCUIUnits` spacing and control sizing constants referenced by `VLCMainVideoViewControlsBar.m`.
pub const LARGE_SPACING: f64 = 16.0;
pub const MEDIUM_SPACING: f64 = 8.0;
pub const SMALL_SPACING: f64 = 4.0;
pub const SMALL_ICON_SIZE: f64 = LARGE_SPACING;
pub const LARGE_PLAYBACK_CONTROL_BUTTON_SIZE: f64 = 64.0;
pub const MEDIUM_PLAYBACK_CONTROL_BUTTON_SIZE: f64 = 48.0;
pub const SMALL_PLAYBACK_CONTROL_BUTTON_SIZE: f64 = 32.0;
pub const CONTROLS_FADE_ANIMATION_DURATION: f64 = 0.4;

/// Video output variable name toggled by float-on-top controls.
pub const VAR_VIDEO_ON_TOP: &str = "video-on-top";

/// Notification names observed by `VLCMainVideoViewControlsBar`.
pub const VLC_WINDOW_FLOAT_ON_TOP_CHANGED_NOTIFICATION: &str = "VLCWindowFloatOnTopChangedNotificationName";
pub const VLC_PLAYER_RATE_CHANGED_NOTIFICATION: &str = "VLCPlayerRateChanged";
pub const VLC_PLAYER_CAPABILITIES_CHANGED_NOTIFICATION: &str = "VLCPlayerCapabilitiesChanged";
pub const VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED_NOTIFICATION: &str = "VLCPlayerCurrentMediaItemChanged";
pub const VLC_PLAYER_SHOW_LYRICS_CHANGED_NOTIFICATION: &str = "VLCPlayerShowLyricsChanged";
pub const VLC_PLAYER_LYRICS_AVAILABLE_CHANGED_NOTIFICATION: &str = "VLCPlayerLyricsAvailableChanged";
pub const VLC_PLAYER_TRACK_LIST_CHANGED_NOTIFICATION: &str = "VLCPlayerTrackListChanged";
pub const VLC_PLAYER_TITLE_LIST_CHANGED_NOTIFICATION: &str = "VLCPlayerTitleListChanged";
pub const VLC_PLAYER_TITLE_SELECTION_CHANGED_NOTIFICATION: &str = "VLCPlayerTitleSelectionChanged";
pub const VLC_PLAYER_FULLSCREEN_CHANGED_NOTIFICATION: &str = "VLCPlayerFullscreenChanged";

/// Standard AppKit template image names used as fallbacks.
pub const NS_IMAGE_NAME_LIST_VIEW_TEMPLATE: &str = "NSListViewTemplate";
pub const NS_IMAGE_NAME_ACTION_TEMPLATE: &str = "NSActionTemplate";
pub const NS_IMAGE_NAME_SLIDESHOW_TEMPLATE: &str = "NSSlideshowTemplate";
pub const NS_IMAGE_NAME_BOOKMARKS_TEMPLATE: &str = "NSBookmarksTemplate";
pub const NS_IMAGE_NAME_GO_LEFT_TEMPLATE: &str = "NSGoLeftTemplate";
pub const NS_IMAGE_NAME_GO_RIGHT_TEMPLATE: &str = "NSGoRightTemplate";

/// macOS availability tier used to model `@available(macOS 26.0, *)` and `@available(macOS 10.14, *)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Default)]
pub enum MacOsAvailability {
    Legacy,
    MacOs10_14,
    MacOs11_0,
    #[default]
    MacOs26_0,
}

/// Player playback state matching `enum vlc_player_state`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum PlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// Layout direction (`NSUserInterfaceLayoutDirection`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum LayoutDirection {
    #[default]
    LeftToRight,
    RightToLeft,
}

/// Popover preferred attachment edge (`NSRectEdge`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RectEdge {
    MinY,
    MaxY,
}

/// Button interaction mode (`NSButtonType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ButtonType {
    #[default]
    MomentaryPushIn,
    PushOnPushOff,
}

/// Button bezel style (`NSBezelStyle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum BezelStyle {
    #[default]
    Default,
    RoundRect,
    RegularSquare,
    Glass,
}

/// Button border shape (`NSControlBorderShape`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum BorderShape {
    #[default]
    Default,
    Capsule,
    RoundedRectangle,
}

/// Control size (`NSControlSize`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ControlSize {
    #[default]
    Regular,
    Small,
}

/// Image placement relative to title (`NSCellImagePosition`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ImagePosition {
    #[default]
    Default,
    ImageAbove,
}

/// Logical color tokens used by `VLCMainVideoViewControlsBar.m`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ControlColor {
    White,
    Black,
    ControlAccent,
}

/// Symbol weight (`NSFontWeight`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SymbolWeight {
    Regular,
    Medium,
    Semibold,
}

/// Symbol rendering configuration (`NSImageSymbolConfiguration`).
#[derive(Debug, Clone, PartialEq)]
pub struct SymbolConfiguration {
    pub point_size: Option<f64>,
    pub weight: Option<SymbolWeight>,
    pub palette_colors: Vec<ControlColor>,
}

impl SymbolConfiguration {
    pub fn with_palette(colors: Vec<ControlColor>) -> Self {
        Self {
            point_size: None,
            weight: None,
            palette_colors: colors,
        }
    }

    pub fn with_point_size(point_size: f64, weight: SymbolWeight) -> Self {
        Self {
            point_size: Some(point_size),
            weight: Some(weight),
            palette_colors: Vec::new(),
        }
    }

    /// Mirrors `[palette configurationByApplyingConfiguration:size]`.
    pub fn applying(&self, other: &Self) -> Self {
        Self {
            point_size: other.point_size.or(self.point_size),
            weight: other.weight.or(self.weight),
            palette_colors: if other.palette_colors.is_empty() {
                self.palette_colors.clone()
            } else {
                other.palette_colors.clone()
            },
        }
    }
}

/// 2D point/size types mirroring `NSPoint` / `NSSize` / `NSEdgeInsets`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    pub fn approx_eq(self, other: Self, eps: f64) -> bool {
        (self.width - other.width).abs() <= eps && (self.height - other.height).abs() <= eps
    }
}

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

/// Identifiers for every outlet button on `VLCMainVideoViewControlsBar` and `VLCControlsBarCommon`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ControlButtonId {
    Play,
    Backward,
    Forward,
    JumpBackward,
    JumpForward,
    Bookmarks,
    Subtitles,
    Audio,
    TitlesAndChapters,
    Video,
    Lyrics,
    Fullscreen,
    FloatOnTop,
    PlaybackRate,
    Pip,
    MuteVolume,
    Overflow,
}

impl ControlButtonId {
    /// Ordered list of the 16 main bar buttons styled when `overflowButton == nil` on macOS 26+.
    pub const MAIN_BUTTON_OUTLETS: [ControlButtonId; 16] = [
        Self::Play,
        Self::Backward,
        Self::Forward,
        Self::JumpBackward,
        Self::JumpForward,
        Self::Bookmarks,
        Self::Subtitles,
        Self::Audio,
        Self::TitlesAndChapters,
        Self::Video,
        Self::Lyrics,
        Self::Fullscreen,
        Self::FloatOnTop,
        Self::PlaybackRate,
        Self::Pip,
        Self::MuteVolume,
    ];
}

/// Action selectors triggered by control bar and overflow buttons.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ControlAction {
    Play,
    Backward,
    Forward,
    JumpBackward,
    JumpForward,
    OpenPlaybackRate,
    OpenBookmarks,
    OpenSubtitlesMenu,
    OpenAudioMenu,
    OpenTitlesAndChapters,
    OpenVideoMenu,
    ShowOverflowPopover,
    BackToOverflowControls,
    ToggleFloatOnTop,
    ToggleLyrics,
    ToggleOverflowMute,
    VolumeAction,
    Fullscreen,
    OnPipButtonClick,
}

/// State of an individual `NSButton` outlet or dynamically constructed overflow button.
#[derive(Debug, Clone, PartialEq)]
pub struct ButtonState {
    pub id: Option<ControlButtonId>,
    pub present: bool,
    pub in_window: bool,
    pub hidden: bool,
    pub has_hidden_ancestor: bool,
    pub enabled: bool,
    pub state_on: bool,
    pub highlighted: bool,
    pub is_flipped: bool,
    pub layout_direction: LayoutDirection,
    pub title: String,
    pub attributed_title_color: Option<ControlColor>,
    pub tool_tip: String,
    pub accessibility_label: String,
    pub image_name: Option<String>,
    pub alternate_image_name: Option<String>,
    pub symbol_config: Option<SymbolConfiguration>,
    pub alternate_symbol_config: Option<SymbolConfiguration>,
    pub bordered: bool,
    pub border_shape: BorderShape,
    pub bezel_style: BezelStyle,
    pub control_size: ControlSize,
    pub shows_border_only_while_mouse_inside: bool,
    pub image_position: ImagePosition,
    pub image_hugs_title: bool,
    pub bezel_color: Option<ControlColor>,
    pub content_tint_color: Option<ControlColor>,
    pub has_layer: bool,
    pub fitting_width: f64,
    pub button_type: ButtonType,
    pub action: Option<ControlAction>,
    pub target_is_self: bool,
}

impl ButtonState {
    pub fn outlet(id: ControlButtonId, action: ControlAction) -> Self {
        Self {
            id: Some(id),
            present: true,
            in_window: true,
            hidden: false,
            has_hidden_ancestor: false,
            enabled: true,
            state_on: false,
            highlighted: false,
            is_flipped: false,
            layout_direction: LayoutDirection::LeftToRight,
            title: String::new(),
            attributed_title_color: None,
            tool_tip: String::new(),
            accessibility_label: String::new(),
            image_name: None,
            alternate_image_name: None,
            symbol_config: None,
            alternate_symbol_config: None,
            bordered: false,
            border_shape: BorderShape::Default,
            bezel_style: BezelStyle::Default,
            control_size: ControlSize::Regular,
            shows_border_only_while_mouse_inside: false,
            image_position: ImagePosition::Default,
            image_hugs_title: false,
            bezel_color: None,
            content_tint_color: None,
            has_layer: false,
            fitting_width: MEDIUM_PLAYBACK_CONTROL_BUTTON_SIZE,
            button_type: ButtonType::MomentaryPushIn,
            action: Some(action),
            target_is_self: true,
        }
    }

    pub fn is_hidden_or_has_hidden_ancestor(&self) -> bool {
        self.hidden || self.has_hidden_ancestor
    }
}

/// State of `self.volumeSlider` (`VLCVolumeSlider`).
#[derive(Debug, Clone, PartialEq)]
pub struct VolumeSliderState {
    pub present: bool,
    pub in_window: bool,
    pub enabled: bool,
    pub value: f64,
    pub min_value: f64,
    pub max_value: f64,
}

impl Default for VolumeSliderState {
    fn default() -> Self {
        Self {
            present: true,
            in_window: true,
            enabled: true,
            value: 1.0,
            min_value: 0.0,
            max_value: 1.25,
        }
    }
}

/// Overflow volume slider constructed when the main `volumeSlider` has no window.
#[derive(Debug, Clone, PartialEq)]
pub struct OverflowVolumeSlider {
    pub value: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub continuous: bool,
    pub enabled: bool,
    pub accessibility_label: String,
    pub label: String,
    pub spacing: f64,
    pub edge_insets: EdgeInsets,
}

/// Playback settings popover controller kinds corresponding to the concrete subclasses.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlaybackSettingsKind {
    PlaybackRate,
    Bookmarks,
    Subtitles,
    Audio,
    TitlesAndChapters,
    Video,
}

/// Content rendered inside `_overflowPopover`.
#[derive(Debug, Clone, PartialEq)]
pub enum OverflowContent {
    Empty {
        size: Size,
    },
    ControlsPage(OverflowControlsPage),
    SettingsPage {
        kind: PlaybackSettingsKind,
        title: String,
        back_button: ButtonState,
        header: OverflowHeaderModel,
        fitting_size: Size,
    },
}

/// Header section constructed by `VLCPlaybackOverflowPage(title, backButton)`.
#[derive(Debug, Clone, PartialEq)]
pub struct OverflowHeaderModel {
    pub title: String,
    pub has_back_button: bool,
    pub spacing: f64,
    pub edge_insets: EdgeInsets,
    pub min_height: f64,
}

/// 3-column grid layout computed by `VLCPlaybackOverflowGrid(buttons)`.
#[derive(Debug, Clone, PartialEq)]
pub struct OverflowGridModel {
    pub rows: Vec<Vec<ButtonState>>,
    pub column_count: usize,
    pub tile_width: f64,
    pub row_height: f64,
    pub column_spacing: f64,
    pub row_spacing: f64,
    pub content_inset: f64,
    pub fitting_size: Size,
}

impl OverflowGridModel {
    /// Mirrors `VLCPlaybackOverflowGrid(NSArray<NSButton *> *buttons)`.
    pub fn from_buttons(buttons: Vec<ButtonState>) -> Self {
        let mut rows = Vec::new();
        for chunk in buttons.chunks(OVERFLOW_GRID_COLUMN_COUNT) {
            rows.push(chunk.to_vec());
        }

        let mut tile_width = LARGE_PLAYBACK_CONTROL_BUTTON_SIZE;
        for row in &rows {
            for button in row {
                let candidate = button.fitting_width.ceil() + SMALL_SPACING;
                if candidate > tile_width {
                    tile_width = candidate;
                }
            }
        }

        let actual_cols = if rows.is_empty() {
            0
        } else {
            rows[0].len().min(OVERFLOW_GRID_COLUMN_COUNT)
        };
        let num_rows = rows.len();
        let row_height = MEDIUM_PLAYBACK_CONTROL_BUTTON_SIZE;
        let column_spacing = SMALL_SPACING;
        let row_spacing = SMALL_SPACING;
        let content_inset = MEDIUM_SPACING;

        let grid_width = if actual_cols == 0 {
            0.0
        } else {
            (actual_cols as f64) * tile_width + ((actual_cols - 1) as f64) * column_spacing
        };
        let grid_height = if num_rows == 0 {
            0.0
        } else {
            (num_rows as f64) * row_height + ((num_rows - 1) as f64) * row_spacing
        };

        let fitting_size = Size::new(
            grid_width + 2.0 * content_inset,
            grid_height + 2.0 * content_inset,
        );

        Self {
            rows,
            column_count: actual_cols,
            tile_width,
            row_height,
            column_spacing,
            row_spacing,
            content_inset,
            fitting_size,
        }
    }
}

/// Complete overflow controls root page built by `showOverflowControls`.
#[derive(Debug, Clone, PartialEq)]
pub struct OverflowControlsPage {
    pub title: String,
    pub header: OverflowHeaderModel,
    pub grid: OverflowGridModel,
    pub volume_slider: Option<OverflowVolumeSlider>,
    pub fitting_size: Size,
}

/// Active resize animation state (`_overflowResizeTimer`) for `_overflowPopover`.
#[derive(Debug, Clone, PartialEq)]
pub struct OverflowResizeAnimation {
    pub start_size: Size,
    pub target_size: Size,
    pub duration: f64,
    pub start_uptime: f64,
    pub pending_content: OverflowContent,
    pub active: bool,
}

/// State of an `NSPopover` managed by `VLCMainVideoViewControlsBar`.
#[derive(Debug, Clone, PartialEq)]
pub struct PopoverState {
    pub shown: bool,
    pub animates: bool,
    pub transient: bool,
    pub content_size: Size,
    pub alpha_value: f64,
    pub preferred_edge: Option<RectEdge>,
    pub settings_kind: Option<PlaybackSettingsKind>,
    pub overflow_content: Option<OverflowContent>,
}

impl Default for PopoverState {
    fn default() -> Self {
        Self {
            shown: false,
            animates: true,
            transient: true,
            content_size: Size::default(),
            alpha_value: 1.0,
            preferred_edge: None,
            settings_kind: None,
            overflow_content: None,
        }
    }
}

/// Identifies which popover is currently anchored (`_anchoredPopover`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AnchoredPopoverKind {
    PlaybackSettings,
    Overflow,
}

/// Model of a `vout_thread_t` with typed VLC variables (`var_GetBool` / `var_ToggleBool`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VoutThreadState {
    pub id: u64,
    pub variables: HashMap<String, VlcValue>,
}

impl VoutThreadState {
    pub fn new(id: u64, video_on_top: bool) -> Self {
        let mut variables = HashMap::new();
        variables.insert(VAR_VIDEO_ON_TOP.to_string(), VlcValue::Bool(video_on_top));
        Self { id, variables }
    }

    pub fn get_bool(&self, name: &str) -> VlcResult<bool> {
        match self.variables.get(name) {
            Some(VlcValue::Bool(v)) => Ok(*v),
            Some(_) => Err(VlcError::BadVar),
            None => Err(VlcError::NoVar),
        }
    }

    pub fn toggle_bool(&mut self, name: &str) -> VlcResult<bool> {
        let next = !self.get_bool(name)?;
        self.variables.insert(name.to_string(), VlcValue::Bool(next));
        Ok(next)
    }
}

/// Snapshot of `VLCPlayerController` properties consumed by `VLCMainVideoViewControlsBar`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerControllerState {
    pub playback_rate: f32,
    pub rate_changable: bool,
    pub number_of_titles_of_current_media: usize,
    pub number_of_chapters_for_current_title: usize,
    pub current_media_is_audio_only: bool,
    pub lyrics_available: bool,
    pub show_lyrics: bool,
    pub fullscreen: bool,
    pub player_state: PlayerState,
    pub volume: f32,
}

impl Default for PlayerControllerState {
    fn default() -> Self {
        Self {
            playback_rate: 1.0,
            rate_changable: true,
            number_of_titles_of_current_media: 0,
            number_of_chapters_for_current_title: 0,
            current_media_is_audio_only: false,
            lyrics_available: false,
            show_lyrics: false,
            fullscreen: false,
            player_state: PlayerState::Stopped,
            volume: 1.0,
        }
    }
}

/// Snapshot of `VLCLibraryController` capabilities.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct LibraryControllerState {
    pub should_use_media_library: bool,
    pub has_library_model: bool,
}

impl LibraryControllerState {
    pub fn bookmarks_available(self) -> bool {
        self.should_use_media_library && self.has_library_model
    }
}

/// Recorded notification subscription (`NSNotificationCenter`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NotificationObserverEntry {
    pub name: &'static str,
    pub scoped_to_player_controller: bool,
}

/// Builds the header model matching `VLCPlaybackOverflowPage(NSString *title, NSButton *backButton)`.
pub fn build_playback_overflow_page_header(title: &str, has_back_button: bool) -> OverflowHeaderModel {
    OverflowHeaderModel {
        title: title.to_string(),
        has_back_button,
        spacing: SMALL_SPACING,
        edge_insets: EdgeInsets::new(SMALL_SPACING, MEDIUM_SPACING, SMALL_SPACING, MEDIUM_SPACING),
        min_height: SMALL_PLAYBACK_CONTROL_BUTTON_SIZE,
    }
}

/// Formats playback rate like `[VLCPlaybackRatePopoverController displayStringForRate:]`
/// (`@"%g×"`, rounded to hundredths).
pub fn display_string_for_rate(rate: f32) -> String {
    let hundredths_per_unit = 100.0_f64;
    let rounded = ((rate as f64) * hundredths_per_unit).round() / hundredths_per_unit;
    let normalized = if rounded == 0.0 { 0.0 } else { rounded };
    if (normalized.fract()).abs() < 1e-9 {
        format!("{}×", normalized as i64)
    } else {
        let s = format!("{normalized:.2}");
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        format!("{trimmed}×")
    }
}

/// Computes one step of the smoothstep popover resize interpolation:
/// `fraction = progress * progress * (3.0 - 2.0 * progress)`.
pub fn compute_overflow_resize_step(
    start_size: Size,
    target_size: Size,
    elapsed: f64,
    duration: f64,
) -> (Size, f64, bool) {
    let progress = if duration <= 0.0 {
        1.0
    } else {
        (elapsed / duration).clamp(0.0, 1.0)
    };
    let finished = progress >= 1.0;
    let fraction = progress * progress * (3.0 - 2.0 * progress);
    let width = start_size.width + fraction * (target_size.width - start_size.width);
    let height = start_size.height + fraction * (target_size.height - start_size.height);
    let size = if finished {
        target_size
    } else {
        Size::new(width, height)
    };
    (size, progress, finished)
}

/// Pure-Rust representation of `VLCMainVideoViewControlsBar`.
#[derive(Debug, Clone)]
pub struct VlcMainVideoViewControlsBar {
    pub availability: MacOsAvailability,
    pub reduce_motion: bool,
    pub buttons: HashMap<ControlButtonId, ButtonState>,
    pub volume_slider: VolumeSliderState,
    pub overflow_volume_slider: Option<OverflowVolumeSlider>,
    pub main_buttons_symbol_config: Option<SymbolConfiguration>,
    pub player_controller: PlayerControllerState,
    pub library_controller: LibraryControllerState,
    pub window_vout: Option<VoutThreadState>,
    pub main_vout: Option<VoutThreadState>,
    pub playback_settings_popover: PopoverState,
    pub overflow_popover: PopoverState,
    pub overflow_resize_animation: Option<OverflowResizeAnimation>,
    pub anchored_popover: Option<AnchoredPopoverKind>,
    pub popover_anchor: Option<ControlButtonId>,
    pub observers: Vec<NotificationObserverEntry>,
    pub super_update_count: usize,
    pub super_update_volume_slider_count: usize,
    pub super_player_state_updated_count: usize,
    pub super_update_current_item_display_controls_count: usize,
    pub super_update_mute_volume_button_image_count: usize,
    pub volume_action_calls: usize,
    pub last_settings_popover_anchor: Option<ControlButtonId>,
}

impl Default for VlcMainVideoViewControlsBar {
    fn default() -> Self {
        Self::new(MacOsAvailability::MacOs26_0)
    }
}

impl VlcMainVideoViewControlsBar {
    /// Creates a new controls bar instance with default outlets matching `VLCMainVideoViewControlsBar.h` and `VLCControlsBarCommon.h`.
    pub fn new(availability: MacOsAvailability) -> Self {
        let mut buttons = HashMap::new();
        let outlet_specs = [
            (ControlButtonId::Play, ControlAction::Play),
            (ControlButtonId::Backward, ControlAction::Backward),
            (ControlButtonId::Forward, ControlAction::Forward),
            (ControlButtonId::JumpBackward, ControlAction::JumpBackward),
            (ControlButtonId::JumpForward, ControlAction::JumpForward),
            (ControlButtonId::Bookmarks, ControlAction::OpenBookmarks),
            (ControlButtonId::Subtitles, ControlAction::OpenSubtitlesMenu),
            (ControlButtonId::Audio, ControlAction::OpenAudioMenu),
            (
                ControlButtonId::TitlesAndChapters,
                ControlAction::OpenTitlesAndChapters,
            ),
            (ControlButtonId::Video, ControlAction::OpenVideoMenu),
            (ControlButtonId::Lyrics, ControlAction::ToggleLyrics),
            (ControlButtonId::Fullscreen, ControlAction::Fullscreen),
            (ControlButtonId::FloatOnTop, ControlAction::ToggleFloatOnTop),
            (ControlButtonId::PlaybackRate, ControlAction::OpenPlaybackRate),
            (ControlButtonId::Pip, ControlAction::OnPipButtonClick),
            (ControlButtonId::MuteVolume, ControlAction::VolumeAction),
            (ControlButtonId::Overflow, ControlAction::ShowOverflowPopover),
        ];

        for (id, action) in outlet_specs {
            let mut btn = ButtonState::outlet(id, action);
            if id == ControlButtonId::Lyrics {
                btn.button_type = ButtonType::PushOnPushOff;
            }
            if id == ControlButtonId::Play {
                btn.image_name = Some("play.fill".to_string());
                btn.alternate_image_name = Some("pause.fill".to_string());
            }
            buttons.insert(id, btn);
        }

        Self {
            availability,
            reduce_motion: false,
            buttons,
            volume_slider: VolumeSliderState::default(),
            overflow_volume_slider: None,
            main_buttons_symbol_config: None,
            player_controller: PlayerControllerState::default(),
            library_controller: LibraryControllerState {
                should_use_media_library: true,
                has_library_model: true,
            },
            window_vout: Some(VoutThreadState::new(1, false)),
            main_vout: None,
            playback_settings_popover: PopoverState::default(),
            overflow_popover: PopoverState::default(),
            overflow_resize_animation: None,
            anchored_popover: None,
            popover_anchor: None,
            observers: Vec::new(),
            super_update_count: 0,
            super_update_volume_slider_count: 0,
            super_player_state_updated_count: 0,
            super_update_current_item_display_controls_count: 0,
            super_update_mute_volume_button_image_count: 0,
            volume_action_calls: 0,
            last_settings_popover_anchor: None,
        }
    }

    pub fn button(&self, id: ControlButtonId) -> Option<&ButtonState> {
        self.buttons.get(&id).filter(|b| b.present)
    }

    pub fn button_mut(&mut self, id: ControlButtonId) -> Option<&mut ButtonState> {
        self.buttons.get_mut(&id).filter(|b| b.present)
    }

    fn set_tooltip_and_a11y(&mut self, id: ControlButtonId, label: &str) {
        if let Some(btn) = self.button_mut(id) {
            btn.tool_tip = label.to_string();
            btn.accessibility_label = label.to_string();
        }
    }

    fn overflow_button_present(&self) -> bool {
        self.button(ControlButtonId::Overflow).is_some()
    }

    /// Ports `- (void)awakeFromNib`.
    pub fn awake_from_nib(&mut self) {
        self.set_tooltip_and_a11y(ControlButtonId::Bookmarks, "Bookmarks");
        self.set_tooltip_and_a11y(ControlButtonId::Subtitles, "Subtitles");
        self.set_tooltip_and_a11y(ControlButtonId::Audio, "Audio");

        if let Some(btn) = self.button_mut(ControlButtonId::TitlesAndChapters) {
            if btn.image_name.is_none() {
                btn.image_name = Some(NS_IMAGE_NAME_LIST_VIEW_TEMPLATE.to_string());
            }
        }

        self.set_tooltip_and_a11y(ControlButtonId::Video, "Video");
        self.set_tooltip_and_a11y(ControlButtonId::Lyrics, "Lyrics");
        self.set_tooltip_and_a11y(ControlButtonId::PlaybackRate, "Playback Speed");
        self.set_tooltip_and_a11y(ControlButtonId::FloatOnTop, "Float on Top");
        self.set_tooltip_and_a11y(ControlButtonId::Pip, "Picture in Picture");
        self.set_tooltip_and_a11y(ControlButtonId::Overflow, "More Controls");

        if let Some(btn) = self.button_mut(ControlButtonId::Overflow) {
            if btn.image_name.is_none() {
                btn.image_name = Some(NS_IMAGE_NAME_ACTION_TEMPLATE.to_string());
            }
        }

        if self.availability >= MacOsAvailability::MacOs26_0 && !self.overflow_button_present() {
            let config = SymbolConfiguration::with_palette(vec![ControlColor::White]);
            self.main_buttons_symbol_config = Some(config.clone());

            for id in ControlButtonId::MAIN_BUTTON_OUTLETS {
                if let Some(btn) = self.button_mut(id) {
                    btn.bordered = true;
                    btn.border_shape = BorderShape::Capsule;
                    btn.bezel_style = BezelStyle::Glass;
                    btn.has_layer = true;
                    if btn.image_name.is_some() {
                        btn.symbol_config = Some(config.clone());
                    }
                    if btn.alternate_image_name.is_some() {
                        btn.alternate_symbol_config = Some(config.clone());
                    }
                }
            }
        }

        let bookmarks_enabled = self.library_controller.bookmarks_available();
        if let Some(btn) = self.button_mut(ControlButtonId::Bookmarks) {
            btn.enabled = bookmarks_enabled;
        }

        self.observers = vec![
            NotificationObserverEntry {
                name: VLC_WINDOW_FLOAT_ON_TOP_CHANGED_NOTIFICATION,
                scoped_to_player_controller: false,
            },
            NotificationObserverEntry {
                name: VLC_PLAYER_RATE_CHANGED_NOTIFICATION,
                scoped_to_player_controller: false,
            },
            NotificationObserverEntry {
                name: VLC_PLAYER_CAPABILITIES_CHANGED_NOTIFICATION,
                scoped_to_player_controller: false,
            },
            NotificationObserverEntry {
                name: VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED_NOTIFICATION,
                scoped_to_player_controller: false,
            },
            NotificationObserverEntry {
                name: VLC_PLAYER_SHOW_LYRICS_CHANGED_NOTIFICATION,
                scoped_to_player_controller: false,
            },
            NotificationObserverEntry {
                name: VLC_PLAYER_LYRICS_AVAILABLE_CHANGED_NOTIFICATION,
                scoped_to_player_controller: false,
            },
            NotificationObserverEntry {
                name: VLC_PLAYER_TRACK_LIST_CHANGED_NOTIFICATION,
                scoped_to_player_controller: true,
            },
            NotificationObserverEntry {
                name: VLC_PLAYER_TITLE_LIST_CHANGED_NOTIFICATION,
                scoped_to_player_controller: true,
            },
            NotificationObserverEntry {
                name: VLC_PLAYER_TITLE_SELECTION_CHANGED_NOTIFICATION,
                scoped_to_player_controller: true,
            },
            NotificationObserverEntry {
                name: VLC_PLAYER_FULLSCREEN_CHANGED_NOTIFICATION,
                scoped_to_player_controller: false,
            },
        ];

        self.update();
    }

    /// Ports `- (void)update`.
    pub fn update(&mut self) {
        self.super_update_count += 1;
        self.update_float_on_top_button();
        self.update_playback_rate_button();
        self.update_titles_and_chapters_button();
        self.update_audio_only_buttons();
    }

    /// Dispatches a received notification name matching the selectors registered in `awakeFromNib`.
    pub fn handle_notification(&mut self, notification_name: &str) {
        match notification_name {
            VLC_WINDOW_FLOAT_ON_TOP_CHANGED_NOTIFICATION => self.float_on_top_changed(),
            VLC_PLAYER_RATE_CHANGED_NOTIFICATION | VLC_PLAYER_CAPABILITIES_CHANGED_NOTIFICATION => {
                self.playback_rate_changed();
            }
            VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED_NOTIFICATION => self.update_available_buttons(),
            VLC_PLAYER_SHOW_LYRICS_CHANGED_NOTIFICATION
            | VLC_PLAYER_LYRICS_AVAILABLE_CHANGED_NOTIFICATION
            | VLC_PLAYER_TRACK_LIST_CHANGED_NOTIFICATION => self.update_audio_only_buttons(),
            VLC_PLAYER_TITLE_LIST_CHANGED_NOTIFICATION
            | VLC_PLAYER_TITLE_SELECTION_CHANGED_NOTIFICATION => {
                self.update_titles_and_chapters_button();
            }
            VLC_PLAYER_FULLSCREEN_CHANGED_NOTIFICATION => self.fullscreen_changed(),
            _ => {}
        }
    }

    /// Ports `- (void)floatOnTopChanged:`.
    pub fn float_on_top_changed(&mut self) {
        self.update_float_on_top_button();
    }

    /// Ports `- (void)fullscreenChanged:`.
    pub fn fullscreen_changed(&mut self) {
        self.update_float_on_top_button();
    }

    /// Ports `- (void)updateTitlesAndChaptersButton:`.
    pub fn update_titles_and_chapters_button(&mut self) {
        let has_titles = self.player_controller.number_of_titles_of_current_media > 1;
        let has_chapters = self.player_controller.number_of_chapters_for_current_title > 0;
        let tooltip = if has_titles && has_chapters {
            "Titles and Chapters"
        } else if has_titles {
            "Titles"
        } else {
            "Chapters"
        };

        if let Some(btn) = self.button_mut(ControlButtonId::TitlesAndChapters) {
            btn.hidden = !has_titles && !has_chapters;
            btn.tool_tip = tooltip.to_string();
            btn.accessibility_label = tooltip.to_string();
        }
    }

    /// Ports `- (void)updateAudioOnlyButtons:`.
    pub fn update_audio_only_buttons(&mut self) {
        let audio_only = self.player_controller.current_media_is_audio_only;
        let lyrics_available = audio_only && self.player_controller.lyrics_available;
        let showing_lyrics = lyrics_available && self.player_controller.show_lyrics;
        let availability = self.availability;

        if let Some(subtitles) = self.button_mut(ControlButtonId::Subtitles) {
            subtitles.hidden = audio_only;
        }
        if let Some(lyrics) = self.button_mut(ControlButtonId::Lyrics) {
            lyrics.hidden = !audio_only;
            lyrics.enabled = lyrics_available;
            lyrics.state_on = showing_lyrics;
            let accent = if showing_lyrics {
                Some(ControlColor::ControlAccent)
            } else {
                None
            };
            if availability >= MacOsAvailability::MacOs26_0 {
                lyrics.bezel_color = accent;
            } else if availability >= MacOsAvailability::MacOs10_14 {
                lyrics.content_tint_color = accent;
            }
        }
    }

    /// Ports `- (vout_thread_t *)windowVoutThread`.
    pub fn window_vout_thread(&self) -> Option<&VoutThreadState> {
        let anchor_in_window = self
            .button(ControlButtonId::FloatOnTop)
            .or_else(|| self.button(ControlButtonId::Overflow))
            .map(|b| b.in_window)
            .unwrap_or(false);

        if anchor_in_window {
            if let Some(vout) = self.window_vout.as_ref() {
                return Some(vout);
            }
        }
        self.main_vout.as_ref()
    }

    fn window_vout_thread_mut(&mut self) -> Option<&mut VoutThreadState> {
        let anchor_in_window = self
            .button(ControlButtonId::FloatOnTop)
            .or_else(|| self.button(ControlButtonId::Overflow))
            .map(|b| b.in_window)
            .unwrap_or(false);

        if anchor_in_window && self.window_vout.is_some() {
            return self.window_vout.as_mut();
        }
        self.main_vout.as_mut()
    }

    /// Ports `- (void)updateFloatOnTopButton`.
    pub fn update_float_on_top_button(&mut self) {
        if self.button(ControlButtonId::FloatOnTop).is_none() {
            return;
        }

        let Some(vout) = self.window_vout_thread() else {
            return;
        };
        let float_on_top_enabled = vout.get_bool(VAR_VIDEO_ON_TOP).unwrap_or(false);
        let is_fullscreen = self.player_controller.fullscreen;
        let availability = self.availability;

        if let Some(btn) = self.button_mut(ControlButtonId::FloatOnTop) {
            btn.enabled = !is_fullscreen;
            let accent = if float_on_top_enabled && !is_fullscreen {
                Some(ControlColor::ControlAccent)
            } else {
                None
            };
            if availability >= MacOsAvailability::MacOs26_0 {
                btn.bezel_color = accent;
            } else if availability >= MacOsAvailability::MacOs10_14 {
                btn.content_tint_color = accent;
            }
        }
    }

    /// Ports `- (void)playbackRateChanged:`.
    pub fn playback_rate_changed(&mut self) {
        self.update_playback_rate_button();
    }

    /// Ports `- (void)updatePlaybackRateButton`.
    pub fn update_playback_rate_button(&mut self) {
        let title = display_string_for_rate(self.player_controller.playback_rate);
        let rate_changable = self.player_controller.rate_changable;
        let has_overflow = self.overflow_button_present();
        let availability = self.availability;

        if let Some(btn) = self.button_mut(ControlButtonId::PlaybackRate) {
            btn.title = title;
            btn.enabled = rate_changable;
            if has_overflow {
                return;
            }
            if availability >= MacOsAvailability::MacOs26_0 {
                btn.attributed_title_color = Some(ControlColor::White);
            }
        }
    }

    /// Ports `- (IBAction)openPlaybackRate:`.
    pub fn open_playback_rate(&mut self, from_overflow: bool) {
        if self.show_overflow_settings_for_sender(
            from_overflow,
            PlaybackSettingsKind::PlaybackRate,
            "Playback Speed",
        ) {
            return;
        }
        self.toggle_playback_settings_for_button(
            Some(ControlButtonId::PlaybackRate),
            PlaybackSettingsKind::PlaybackRate,
        );
    }

    /// Ports `- (IBAction)openBookmarks:`.
    pub fn open_bookmarks(&mut self, from_overflow: bool) {
        if self.show_overflow_settings_for_sender(
            from_overflow,
            PlaybackSettingsKind::Bookmarks,
            "Bookmarks",
        ) {
            return;
        }
        let anchor = if self.button(ControlButtonId::Bookmarks).is_some() {
            Some(ControlButtonId::Bookmarks)
        } else if self.button(ControlButtonId::Overflow).is_some() {
            Some(ControlButtonId::Overflow)
        } else {
            None
        };
        self.toggle_playback_settings_for_button(anchor, PlaybackSettingsKind::Bookmarks);
    }

    /// Ports `- (IBAction)openSubtitlesMenu:`.
    pub fn open_subtitles_menu(&mut self, from_overflow: bool) {
        if self.show_overflow_settings_for_sender(
            from_overflow,
            PlaybackSettingsKind::Subtitles,
            "Subtitles",
        ) {
            return;
        }
        self.toggle_playback_settings_for_button(
            Some(ControlButtonId::Subtitles),
            PlaybackSettingsKind::Subtitles,
        );
    }

    /// Ports `- (IBAction)openAudioMenu:`.
    pub fn open_audio_menu(&mut self, from_overflow: bool) {
        if self.show_overflow_settings_for_sender(
            from_overflow,
            PlaybackSettingsKind::Audio,
            "Audio",
        ) {
            return;
        }
        self.toggle_playback_settings_for_button(
            Some(ControlButtonId::Audio),
            PlaybackSettingsKind::Audio,
        );
    }

    /// Ports `- (IBAction)openTitlesAndChapters:`.
    pub fn open_titles_and_chapters(&mut self, from_overflow: bool) {
        let title = self
            .button(ControlButtonId::TitlesAndChapters)
            .map(|b| b.tool_tip.clone())
            .unwrap_or_default();
        if self.show_overflow_settings_for_sender(
            from_overflow,
            PlaybackSettingsKind::TitlesAndChapters,
            &title,
        ) {
            return;
        }
        self.toggle_playback_settings_for_button(
            Some(ControlButtonId::TitlesAndChapters),
            PlaybackSettingsKind::TitlesAndChapters,
        );
    }

    /// Ports `- (IBAction)openVideoMenu:`.
    pub fn open_video_menu(&mut self, from_overflow: bool) {
        if self.show_overflow_settings_for_sender(
            from_overflow,
            PlaybackSettingsKind::Video,
            "Video",
        ) {
            return;
        }
        let anchor = if self.button(ControlButtonId::Video).is_some() {
            Some(ControlButtonId::Video)
        } else if self.button(ControlButtonId::Overflow).is_some() {
            Some(ControlButtonId::Overflow)
        } else {
            None
        };
        self.toggle_playback_settings_for_button(anchor, PlaybackSettingsKind::Video);
    }

    /// Ports `- (void)togglePlaybackSettingsForButton:controllerClass:`.
    pub fn toggle_playback_settings_for_button(
        &mut self,
        button_id: Option<ControlButtonId>,
        kind: PlaybackSettingsKind,
    ) {
        let Some(anchor_id) = button_id else {
            return;
        };
        let in_window = self.button(anchor_id).map(|b| b.in_window).unwrap_or(false);
        if !in_window {
            return;
        }

        self.close_overflow_popover();

        let same_settings = self.playback_settings_popover.settings_kind == Some(kind);
        if self.playback_settings_popover.shown {
            if !same_settings {
                self.playback_settings_popover.animates = false;
            }
            self.close_playback_settings_popover();
            if same_settings {
                return;
            }
        }

        if !same_settings {
            self.playback_settings_popover = PopoverState {
                shown: false,
                animates: true,
                transient: true,
                content_size: Size::new(300.0, 220.0),
                alpha_value: 1.0,
                preferred_edge: None,
                settings_kind: Some(kind),
                overflow_content: None,
            };
        }

        self.playback_settings_popover.animates = !self.reduce_motion;
        self.track_popover(AnchoredPopoverKind::PlaybackSettings, anchor_id);
        self.playback_settings_popover.shown = true;
        self.last_settings_popover_anchor = Some(anchor_id);
    }

    fn close_playback_settings_popover(&mut self) {
        if self.playback_settings_popover.shown {
            self.playback_settings_popover.shown = false;
            self.popover_will_close(AnchoredPopoverKind::PlaybackSettings);
        }
    }

    fn close_overflow_popover(&mut self) {
        if self.overflow_popover.shown {
            self.overflow_popover.shown = false;
            self.popover_will_close(AnchoredPopoverKind::Overflow);
        }
    }

    /// Ports `- (void)trackPopover:anchoredToButton:`.
    pub fn track_popover(&mut self, kind: AnchoredPopoverKind, button_id: ControlButtonId) {
        if !self.overflow_button_present() {
            return;
        }
        if let Some(prev_anchor) = self.popover_anchor {
            if let Some(btn) = self.button_mut(prev_anchor) {
                btn.highlighted = false;
            }
        }
        self.anchored_popover = Some(kind);
        self.popover_anchor = Some(button_id);
    }

    /// Ports `- (void)popoverDidShow:`.
    pub fn popover_did_show(&mut self, kind: AnchoredPopoverKind) {
        if self.anchored_popover == Some(kind) {
            if let Some(anchor) = self.popover_anchor {
                if let Some(btn) = self.button_mut(anchor) {
                    btn.highlighted = true;
                }
            }
        }
    }

    /// Ports `- (void)popoverWillClose:`.
    pub fn popover_will_close(&mut self, kind: AnchoredPopoverKind) {
        if kind == AnchoredPopoverKind::Overflow {
            self.overflow_resize_animation = None;
        }
        if self.anchored_popover == Some(kind) {
            if let Some(anchor) = self.popover_anchor {
                if let Some(btn) = self.button_mut(anchor) {
                    btn.highlighted = false;
                }
            }
            self.anchored_popover = None;
            self.popover_anchor = None;
        }
    }

    /// Ports `@property (readonly) BOOL playbackSettingsShown`.
    pub fn playback_settings_shown(&self) -> bool {
        self.playback_settings_popover.shown || self.overflow_popover.shown
    }

    /// Ports `- (BOOL)showOverflowSettingsForSender:controllerClass:title:`.
    pub fn show_overflow_settings_for_sender(
        &mut self,
        sender_is_descendant_of_overflow: bool,
        kind: PlaybackSettingsKind,
        title: &str,
    ) -> bool {
        let Some(anchor) = self.button(ControlButtonId::Overflow) else {
            return false;
        };
        if !self.overflow_popover.shown || !anchor.in_window || !sender_is_descendant_of_overflow {
            return false;
        }

        let image_name = if self.availability >= MacOsAvailability::MacOs11_0 {
            "chevron.backward".to_string()
        } else if anchor.layout_direction == LayoutDirection::RightToLeft {
            NS_IMAGE_NAME_GO_RIGHT_TEMPLATE.to_string()
        } else {
            NS_IMAGE_NAME_GO_LEFT_TEMPLATE.to_string()
        };

        let mut back_button = ButtonState::outlet(
            ControlButtonId::Overflow,
            ControlAction::BackToOverflowControls,
        );
        back_button.id = None;
        back_button.image_name = Some(image_name);
        back_button.bezel_style = BezelStyle::RoundRect;
        back_button.bordered = true;
        back_button.control_size = ControlSize::Small;
        back_button.shows_border_only_while_mouse_inside = true;
        back_button.tool_tip = "Back".to_string();
        back_button.accessibility_label = "Back".to_string();

        let header = build_playback_overflow_page_header(title, true);
        let fitting_size = Size::new(300.0, 220.0);
        let content = OverflowContent::SettingsPage {
            kind,
            title: title.to_string(),
            back_button,
            header,
            fitting_size,
        };
        self.set_overflow_content_view_controller(content, fitting_size, 0.0);
        true
    }

    /// Ports `- (void)backToOverflowControls:`.
    pub fn back_to_overflow_controls(&mut self, uptime: f64) {
        if self.overflow_popover.shown {
            self.show_overflow_controls(uptime);
        }
    }

    /// Ports `- (NSButton *)overflowButtonWithTitle:symbol:fallbackImage:buttonType:action:`.
    pub fn build_overflow_button(
        &self,
        title: &str,
        symbol: &str,
        fallback_image: &str,
        button_type: ButtonType,
        action: ControlAction,
    ) -> ButtonState {
        let mut button = ButtonState {
            id: None,
            present: true,
            in_window: true,
            hidden: false,
            has_hidden_ancestor: false,
            enabled: true,
            state_on: false,
            highlighted: false,
            is_flipped: false,
            layout_direction: LayoutDirection::LeftToRight,
            title: title.to_string(),
            attributed_title_color: None,
            tool_tip: title.to_string(),
            accessibility_label: title.to_string(),
            image_name: None,
            alternate_image_name: None,
            symbol_config: None,
            alternate_symbol_config: None,
            bordered: true,
            border_shape: if self.availability >= MacOsAvailability::MacOs26_0 {
                BorderShape::RoundedRectangle
            } else {
                BorderShape::Default
            },
            bezel_style: BezelStyle::RegularSquare,
            control_size: ControlSize::Small,
            shows_border_only_while_mouse_inside: true,
            image_position: ImagePosition::ImageAbove,
            image_hugs_title: true,
            bezel_color: None,
            content_tint_color: None,
            has_layer: false,
            fitting_width: MEDIUM_PLAYBACK_CONTROL_BUTTON_SIZE,
            button_type,
            action: Some(action),
            target_is_self: true,
        };

        if self.availability >= MacOsAvailability::MacOs11_0 && !symbol.is_empty() {
            button.image_name = Some(symbol.to_string());
            button.symbol_config = Some(SymbolConfiguration::with_point_size(
                SMALL_ICON_SIZE,
                SymbolWeight::Regular,
            ));
        } else {
            button.image_name = Some(fallback_image.to_string());
        }

        button
    }

    /// Ports `- (IBAction)showOverflowPopover:`.
    pub fn show_overflow_popover(&mut self, uptime: f64) {
        let Some(button) = self.button(ControlButtonId::Overflow).cloned() else {
            return;
        };
        if !button.in_window {
            return;
        }
        if self.overflow_popover.shown {
            self.close_overflow_popover();
            return;
        }

        self.close_playback_settings_popover();
        self.overflow_popover = PopoverState {
            shown: false,
            animates: !self.reduce_motion,
            transient: true,
            content_size: Size::default(),
            alpha_value: 1.0,
            preferred_edge: None,
            settings_kind: None,
            overflow_content: None,
        };
        self.show_overflow_controls(uptime);
        let edge = if button.is_flipped {
            RectEdge::MinY
        } else {
            RectEdge::MaxY
        };
        self.overflow_popover.preferred_edge = Some(edge);
        self.track_popover(AnchoredPopoverKind::Overflow, ControlButtonId::Overflow);
        self.overflow_popover.shown = true;
    }

    /// Ports `- (void)addOverflowButtonForControl:title:toButtons:`.
    pub fn add_overflow_button_for_control(
        &self,
        control_id: ControlButtonId,
        title: &str,
        buttons: &mut Vec<ButtonState>,
    ) {
        let Some(control) = self.button(control_id) else {
            return;
        };

        let is_jump = control_id == ControlButtonId::JumpBackward
            || control_id == ControlButtonId::JumpForward;
        let is_speed = control_id == ControlButtonId::PlaybackRate;
        let standalone = is_speed || control_id == ControlButtonId::TitlesAndChapters;
        let hidden_host = standalone && control.is_hidden_or_has_hidden_ancestor();
        let hidden_for_space = if control.hidden {
            is_jump
        } else {
            !control.in_window || hidden_host
        };

        if !hidden_for_space {
            return;
        }

        let is_mute = control_id == ControlButtonId::MuteVolume;
        let button_type = if control_id == ControlButtonId::Lyrics {
            ButtonType::PushOnPushOff
        } else {
            ButtonType::MomentaryPushIn
        };
        let action = if is_mute {
            ControlAction::ToggleOverflowMute
        } else {
            control.action.unwrap_or(ControlAction::ShowOverflowPopover)
        };

        let mut button = self.build_overflow_button(
            title,
            if is_speed { "speedometer" } else { "" },
            NS_IMAGE_NAME_ACTION_TEMPLATE,
            button_type,
            action,
        );
        button.id = Some(control_id);
        button.target_is_self = is_mute || control.target_is_self;
        if control.image_name.is_some() {
            button.image_name = control.image_name.clone();
        }
        button.enabled = control.enabled;
        button.state_on = control.state_on;
        button.fitting_width = control.fitting_width;
        buttons.push(button);
    }

    /// Ports `- (void)toggleOverflowMute:`.
    pub fn toggle_overflow_mute(&mut self) {
        self.volume_action_calls += 1;
    }

    /// Ports `- (void)updateVolumeSlider:`.
    pub fn update_volume_slider(&mut self) {
        self.super_update_volume_slider_count += 1;
        if let Some(overflow_slider) = self.overflow_volume_slider.as_mut() {
            overflow_slider.value = self.volume_slider.value;
            overflow_slider.enabled = self.volume_slider.enabled;
        }
    }

    /// Ports `- (void)setOverflowVolume:`.
    pub fn set_overflow_volume(&mut self, value: f32) {
        self.player_controller.volume = value;
    }

    /// Ports `- (void)showOverflowControls`.
    pub fn show_overflow_controls(&mut self, uptime: f64) {
        let mut buttons = Vec::new();
        let audio_only = self.player_controller.current_media_is_audio_only;

        if !audio_only {
            buttons.push(self.build_overflow_button(
                "Video",
                "video",
                NS_IMAGE_NAME_SLIDESHOW_TEMPLATE,
                ButtonType::MomentaryPushIn,
                ControlAction::OpenVideoMenu,
            ));
        }

        let mut bookmarks = self.build_overflow_button(
            "Bookmarks",
            "bookmark",
            NS_IMAGE_NAME_BOOKMARKS_TEMPLATE,
            ButtonType::MomentaryPushIn,
            ControlAction::OpenBookmarks,
        );
        bookmarks.enabled = self.library_controller.bookmarks_available();
        buttons.push(bookmarks);

        let mut float_on_top = self.build_overflow_button(
            "Float on Top",
            "pin",
            NS_IMAGE_NAME_ACTION_TEMPLATE,
            ButtonType::PushOnPushOff,
            ControlAction::ToggleFloatOnTop,
        );
        let vout_state = self
            .window_vout_thread()
            .and_then(|v| v.get_bool(VAR_VIDEO_ON_TOP).ok());
        float_on_top.enabled = vout_state.is_some() && !self.player_controller.fullscreen;
        if let Some(on_top) = vout_state {
            float_on_top.state_on = on_top;
        }
        buttons.push(float_on_top);

        let titles_tip = self
            .button(ControlButtonId::TitlesAndChapters)
            .map(|b| b.tool_tip.clone())
            .unwrap_or_default();

        let overflow_candidates = [
            (ControlButtonId::PlaybackRate, "Playback Speed".to_string()),
            (ControlButtonId::Audio, "Audio".to_string()),
            (ControlButtonId::Subtitles, "Subtitles".to_string()),
            (ControlButtonId::TitlesAndChapters, titles_tip),
            (ControlButtonId::Lyrics, "Lyrics".to_string()),
            (ControlButtonId::MuteVolume, "Mute".to_string()),
            (ControlButtonId::Backward, "Previous".to_string()),
            (ControlButtonId::JumpBackward, "Jump Backward".to_string()),
            (ControlButtonId::JumpForward, "Jump Forward".to_string()),
            (ControlButtonId::Forward, "Next".to_string()),
            (ControlButtonId::Pip, "Picture in Picture".to_string()),
            (ControlButtonId::Fullscreen, "Fullscreen".to_string()),
        ];

        for (control_id, label) in overflow_candidates {
            self.add_overflow_button_for_control(control_id, &label, &mut buttons);
        }

        let title = "More Controls".to_string();
        let header = build_playback_overflow_page_header(&title, false);
        let grid = OverflowGridModel::from_buttons(buttons);

        let overflow_slider = if self.volume_slider.present && !self.volume_slider.in_window {
            let slider = OverflowVolumeSlider {
                value: self.volume_slider.value,
                min_value: self.volume_slider.min_value,
                max_value: self.volume_slider.max_value,
                continuous: true,
                enabled: self.volume_slider.enabled,
                accessibility_label: "Volume".to_string(),
                label: "Volume".to_string(),
                spacing: SMALL_SPACING,
                edge_insets: EdgeInsets::new(0.0, MEDIUM_SPACING, MEDIUM_SPACING, MEDIUM_SPACING),
            };
            self.overflow_volume_slider = Some(slider.clone());
            Some(slider)
        } else {
            self.overflow_volume_slider = None;
            None
        };

        let slider_extra_height = if overflow_slider.is_some() {
            24.0 + MEDIUM_SPACING
        } else {
            0.0
        };
        let total_size = Size::new(
            grid.fitting_size.width,
            header.min_height + 2.0 * SMALL_SPACING + 1.0 + grid.fitting_size.height + slider_extra_height,
        );

        let page = OverflowControlsPage {
            title,
            header,
            grid,
            volume_slider: overflow_slider,
            fitting_size: total_size,
        };
        self.set_overflow_content_view_controller(
            OverflowContent::ControlsPage(page),
            total_size,
            uptime,
        );
    }

    /// Ports `- (void)setOverflowContentViewController:`.
    pub fn set_overflow_content_view_controller(
        &mut self,
        content: OverflowContent,
        target_size: Size,
        uptime: f64,
    ) {
        self.overflow_resize_animation = None;

        let start_size = self.overflow_popover.content_size;
        let animates = self.overflow_popover.animates;
        let fades_in = self.overflow_popover.shown && animates && !self.reduce_motion;
        let resizes = fades_in && !start_size.approx_eq(target_size, 1e-6);

        if !resizes {
            self.overflow_popover.overflow_content = Some(content);
            self.overflow_popover.content_size = target_size;
            self.overflow_popover.animates = animates;
            self.overflow_popover.alpha_value = if fades_in { 1.0 } else { 1.0 };
            return;
        }

        // Resize an empty placeholder first so neither page is laid out at intermediate sizes.
        self.overflow_popover.overflow_content = Some(OverflowContent::Empty { size: start_size });
        self.overflow_popover.content_size = start_size;
        self.overflow_popover.alpha_value = 0.0;
        self.overflow_popover.animates = animates;

        self.overflow_resize_animation = Some(OverflowResizeAnimation {
            start_size,
            target_size,
            duration: CONTROLS_FADE_ANIMATION_DURATION / 2.0,
            start_uptime: uptime,
            pending_content: content,
            active: true,
        });
    }

    /// Advances the `_overflowResizeTimer` tick at `uptime`. Returns `true` if animation finished.
    pub fn step_overflow_resize_animation(&mut self, uptime: f64) -> bool {
        let Some(anim) = self.overflow_resize_animation.take() else {
            return false;
        };
        if !anim.active || !self.overflow_popover.shown {
            return false;
        }
        if !matches!(
            self.overflow_popover.overflow_content,
            Some(OverflowContent::Empty { .. })
        ) {
            return false;
        }

        let elapsed = uptime - anim.start_uptime;
        let (next_size, _progress, finished) =
            compute_overflow_resize_step(anim.start_size, anim.target_size, elapsed, anim.duration);

        self.overflow_popover.content_size = next_size;
        if finished {
            self.overflow_popover.overflow_content = Some(anim.pending_content);
            self.overflow_popover.alpha_value = 1.0;
            true
        } else {
            self.overflow_resize_animation = Some(anim);
            false
        }
    }

    /// Ports `- (IBAction)toggleFloatOnTop:`.
    pub fn toggle_float_on_top(&mut self) -> VlcResult<bool> {
        let Some(vout) = self.window_vout_thread_mut() else {
            return Err(VlcError::NoObj);
        };
        vout.toggle_bool(VAR_VIDEO_ON_TOP)
    }

    /// Ports `- (IBAction)toggleLyrics:`.
    pub fn toggle_lyrics(&mut self) {
        self.player_controller.show_lyrics = !self.player_controller.show_lyrics;
    }

    /// Ports `- (void)updateAvailableButtons:`.
    pub fn update_available_buttons(&mut self) {
        self.close_overflow_popover();
        let current_item_is_audio = self.player_controller.current_media_is_audio_only;
        if let Some(video_btn) = self.button_mut(ControlButtonId::Video) {
            video_btn.hidden = current_item_is_audio;
        }

        let bookmarks_enabled = self.library_controller.bookmarks_available();
        if let Some(bookmarks_btn) = self.button_mut(ControlButtonId::Bookmarks) {
            bookmarks_btn.enabled = bookmarks_enabled;
        }

        self.update_audio_only_buttons();
    }

    /// Ports `- (void)playerStateUpdated:`.
    pub fn player_state_updated(&mut self) {
        self.super_player_state_updated_count += 1;
        if self.availability < MacOsAvailability::MacOs26_0 {
            return;
        }

        if self.overflow_button_present() {
            let playing = self.player_controller.player_state == PlayerState::Playing;
            let name = if playing {
                "pause.circle.fill"
            } else {
                "play.circle.fill"
            };
            let symbol_size = MEDIUM_PLAYBACK_CONTROL_BUTTON_SIZE - MEDIUM_SPACING;
            let size = SymbolConfiguration::with_point_size(symbol_size, SymbolWeight::Regular);
            let palette = SymbolConfiguration::with_palette(vec![
                ControlColor::Black,
                ControlColor::White,
            ]);
            let configuration = palette.applying(&size);

            if let Some(play_btn) = self.button_mut(ControlButtonId::Play) {
                play_btn.image_name = Some(name.to_string());
                play_btn.alternate_image_name = Some(name.to_string());
                play_btn.symbol_config = Some(configuration.clone());
                play_btn.alternate_symbol_config = Some(configuration);
            }
            return;
        }

        let Some(cfg) = self.main_buttons_symbol_config.clone() else {
            return;
        };
        if let Some(play_btn) = self.button_mut(ControlButtonId::Play) {
            play_btn.symbol_config = Some(cfg.clone());
            play_btn.alternate_symbol_config = Some(cfg);
        }
    }

    /// Ports `- (void)updateCurrentItemDisplayControls:`.
    pub fn update_current_item_display_controls(&mut self) {
        self.super_update_current_item_display_controls_count += 1;
        if self.availability < MacOsAvailability::MacOs26_0 {
            return;
        }
        let Some(cfg) = self.main_buttons_symbol_config.clone() else {
            return;
        };

        for id in [
            ControlButtonId::Forward,
            ControlButtonId::Backward,
            ControlButtonId::JumpForward,
            ControlButtonId::JumpBackward,
        ] {
            if let Some(btn) = self.button_mut(id) {
                btn.symbol_config = Some(cfg.clone());
                btn.alternate_symbol_config = Some(cfg.clone());
            }
        }
    }

    /// Ports `- (void)updateMuteVolumeButtonImage`.
    pub fn update_mute_volume_button_image(&mut self) {
        self.super_update_mute_volume_button_image_count += 1;
        if self.availability < MacOsAvailability::MacOs26_0 {
            return;
        }
        let Some(cfg) = self.main_buttons_symbol_config.clone() else {
            return;
        };
        if let Some(mute_btn) = self.button_mut(ControlButtonId::MuteVolume) {
            mute_btn.symbol_config = Some(cfg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awake_from_nib_configures_outlets_observers_and_glass_style() {
        let mut bar = VlcMainVideoViewControlsBar::new(MacOsAvailability::MacOs26_0);
        // Simulate modern bar without overflowButton outlet (`overflowButton == nil`).
        bar.buttons.get_mut(&ControlButtonId::Overflow).unwrap().present = false;
        bar.player_controller.number_of_titles_of_current_media = 3;
        bar.player_controller.number_of_chapters_for_current_title = 5;
        bar.player_controller.playback_rate = 1.25;

        bar.awake_from_nib();

        assert_eq!(bar.observers.len(), 10);
        assert_eq!(bar.super_update_count, 1);
        assert_eq!(
            bar.button(ControlButtonId::Bookmarks).unwrap().tool_tip,
            "Bookmarks"
        );
        assert_eq!(
            bar.button(ControlButtonId::TitlesAndChapters).unwrap().tool_tip,
            "Titles and Chapters"
        );
        assert!(!bar.button(ControlButtonId::TitlesAndChapters).unwrap().hidden);
        assert_eq!(
            bar.button(ControlButtonId::PlaybackRate).unwrap().title,
            "1.25×"
        );
        assert_eq!(
            bar.button(ControlButtonId::PlaybackRate)
                .unwrap()
                .attributed_title_color,
            Some(ControlColor::White)
        );
        assert_eq!(
            bar.button(ControlButtonId::Play).unwrap().bezel_style,
            BezelStyle::Glass
        );
        assert_eq!(
            bar.button(ControlButtonId::Play).unwrap().border_shape,
            BorderShape::Capsule
        );
    }

    #[test]
    fn overflow_popover_grid_and_smoothstep_resize_work() {
        let mut bar = VlcMainVideoViewControlsBar::new(MacOsAvailability::MacOs26_0);
        bar.awake_from_nib();

        // Hide JumpForward so it gets included in overflow; keep PlaybackRate out of window so it overflows.
        bar.button_mut(ControlButtonId::JumpForward).unwrap().hidden = true;
        bar.button_mut(ControlButtonId::PlaybackRate).unwrap().in_window = false;
        bar.volume_slider.in_window = false;

        bar.show_overflow_popover(10.0);
        assert!(bar.overflow_popover.shown);
        assert!(bar.playback_settings_shown());
        assert!(bar.overflow_volume_slider.is_some());

        let page = match bar.overflow_popover.overflow_content.as_ref() {
            Some(OverflowContent::ControlsPage(p)) => p,
            other => panic!("expected ControlsPage, got {other:?}"),
        };
        assert_eq!(page.grid.column_count, OVERFLOW_GRID_COLUMN_COUNT);
        assert!(page.grid.tile_width >= LARGE_PLAYBACK_CONTROL_BUTTON_SIZE);
        assert_eq!(page.grid.row_height, MEDIUM_PLAYBACK_CONTROL_BUTTON_SIZE);

        let initial_size = bar.overflow_popover.content_size;
        assert!(bar.show_overflow_settings_for_sender(
            true,
            PlaybackSettingsKind::Video,
            "Video"
        ));

        // Ensure smoothstep animation transitions from start_size to target_size (300x220).
        if !initial_size.approx_eq(Size::new(300.0, 220.0), 1e-6) {
            assert!(bar.overflow_resize_animation.is_some());
            assert!(!bar.step_overflow_resize_animation(0.1));
            let mid_size = bar.overflow_popover.content_size;
            assert_ne!(mid_size, initial_size);
            assert!(bar.step_overflow_resize_animation(0.25));
            assert_eq!(bar.overflow_popover.content_size, Size::new(300.0, 220.0));
        }
    }

    #[test]
    fn toggle_float_on_top_and_audio_only_lyrics_state() {
        let mut bar = VlcMainVideoViewControlsBar::new(MacOsAvailability::MacOs10_14);
        bar.awake_from_nib();

        assert_eq!(bar.toggle_float_on_top(), Ok(true));
        bar.handle_notification(VLC_WINDOW_FLOAT_ON_TOP_CHANGED_NOTIFICATION);
        assert_eq!(
            bar.button(ControlButtonId::FloatOnTop)
                .unwrap()
                .content_tint_color,
            Some(ControlColor::ControlAccent)
        );

        // Fullscreen disables float-on-top button and clears accent tint.
        bar.player_controller.fullscreen = true;
        bar.handle_notification(VLC_PLAYER_FULLSCREEN_CHANGED_NOTIFICATION);
        assert!(!bar.button(ControlButtonId::FloatOnTop).unwrap().enabled);
        assert_eq!(
            bar.button(ControlButtonId::FloatOnTop)
                .unwrap()
                .content_tint_color,
            None
        );

        // Audio-only media hides subtitles and enables lyrics toggle.
        bar.player_controller.current_media_is_audio_only = true;
        bar.player_controller.lyrics_available = true;
        bar.toggle_lyrics();
        bar.handle_notification(VLC_PLAYER_SHOW_LYRICS_CHANGED_NOTIFICATION);

        assert!(bar.button(ControlButtonId::Subtitles).unwrap().hidden);
        let lyrics = bar.button(ControlButtonId::Lyrics).unwrap();
        assert!(!lyrics.hidden);
        assert!(lyrics.enabled);
        assert!(lyrics.state_on);
        assert_eq!(lyrics.content_tint_color, Some(ControlColor::ControlAccent));
    }

    #[test]
    fn player_state_updated_sets_play_pause_symbol_on_macos26_with_overflow() {
        let mut bar = VlcMainVideoViewControlsBar::new(MacOsAvailability::MacOs26_0);
        bar.awake_from_nib();

        bar.player_controller.player_state = PlayerState::Playing;
        bar.player_state_updated();

        let play_btn = bar.button(ControlButtonId::Play).unwrap();
        assert_eq!(play_btn.image_name.as_deref(), Some("pause.circle.fill"));
        let cfg = play_btn.symbol_config.as_ref().unwrap();
        assert_eq!(
            cfg.point_size,
            Some(MEDIUM_PLAYBACK_CONTROL_BUTTON_SIZE - MEDIUM_SPACING)
        );
        assert_eq!(
            cfg.palette_colors,
            vec![ControlColor::Black, ControlColor::White]
        );
    }
}
