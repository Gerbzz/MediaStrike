//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/windows/controlsbar/VLCMainWindowControlsBar.h`
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2012-2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, David Fuhrmann
//! - Licensed under GPL-2.0-or-later (and compatible with MediaStrike's
//!   LGPL-2.1-or-later / GPL-2.0-or-later pure-Rust port provenance).
//!
//! Holds all specific outlets, actions, and state contracts for the macOS
//! main window controls bar (`VLCMainWindowControlsBar : VLCControlsBarCommon`).

use std::fmt;

use crate::prelude::*;

/// Upstream Objective-C class name.
pub const UPSTREAM_CLASS_NAME: &str = "VLCMainWindowControlsBar";

/// Upstream superclass name (`VLCControlsBarCommon`).
pub const UPSTREAM_SUPERCLASS_NAME: &str = "VLCControlsBarCommon";

/// Upstream macOS XIB outlet names declared on `VLCMainWindowControlsBar`.
pub const MAIN_WINDOW_CONTROLS_BAR_OUTLETS: &[&str] = &[
    "stopButton",
    "prevButton",
    "nextButton",
    "volumeUpButton",
    "favoriteButton",
    "thumbnailTrackingView",
    "openMainVideoViewButtonOverlay",
    "visualEffectView",
];

/// Upstream Objective-C `IBAction` selectors declared on `VLCMainWindowControlsBar`.
pub const MAIN_WINDOW_CONTROLS_BAR_ACTIONS: &[&str] = &["stop:", "toggleFavorite:"];

/// Default corner radius used by the visual effect surface when pre-macOS-26 styling is active.
pub const DEFAULT_VISUAL_EFFECT_CORNER_RADIUS: f64 = 6.0;

/// Default border thickness used by the visual effect surface.
pub const DEFAULT_VISUAL_EFFECT_BORDER_WIDTH: f64 = 1.0;

/// Portable representation of AppKit's `NSControlStateValue`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ControlStateValue {
    #[default]
    Off,
    On,
    Mixed,
}

impl ControlStateValue {
    /// Returns the integer value matching AppKit's `NSControlStateValue` (`0`, `1`, `-1`).
    pub const fn as_raw(self) -> i64 {
        match self {
            Self::Off => 0,
            Self::On => 1,
            Self::Mixed => -1,
        }
    }

    /// Toggles `Off` <-> `On` (`Mixed` transitions to `On`).
    pub const fn toggled(self) -> Self {
        match self {
            Self::Off | Self::Mixed => Self::On,
            Self::On => Self::Off,
        }
    }
}

/// Pure-Rust model of an AppKit `NSButton` outlet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlButtonOutlet {
    pub identifier: String,
    pub enabled: bool,
    pub hidden: bool,
    pub state: ControlStateValue,
    pub tool_tip: String,
    pub accessibility_label: String,
    pub image_symbol: Option<String>,
    pub alternate_image_symbol: Option<String>,
}

impl ControlButtonOutlet {
    /// Creates a new visible, enabled button outlet with the given identifier.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            enabled: true,
            hidden: false,
            state: ControlStateValue::Off,
            tool_tip: String::new(),
            accessibility_label: String::new(),
            image_symbol: None,
            alternate_image_symbol: None,
        }
    }

    /// Sets the tooltip and mirrors it to the accessibility label, matching VLC macOS setup.
    pub fn set_tool_tip_and_label(&mut self, text: impl Into<String>) {
        let label = text.into();
        self.tool_tip = label.clone();
        self.accessibility_label = label;
    }
}

/// Forward-declared `@class VLCVolumeSlider` placeholder model for main controls bar state.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVolumeSlider {
    pub value: f32,
    pub max_value: f32,
    pub enabled: bool,
}

impl Default for VlcVolumeSlider {
    fn default() -> Self {
        Self {
            value: 1.0,
            max_value: 2.0,
            enabled: true,
        }
    }
}

/// Forward-declared `@class VLCTrackingView` model (`thumbnailTrackingView` outlet).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcTrackingView {
    pub identifier: String,
    pub view_to_hide_id: Option<String>,
    pub mouse_inside: bool,
    pub tracking_enabled: bool,
}

impl VlcTrackingView {
    /// Creates a new tracking view outlet.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            view_to_hide_id: None,
            mouse_inside: false,
            tracking_enabled: true,
        }
    }

    /// Associates a target view whose visibility tracks hover state (`setViewToHide:`).
    pub fn set_view_to_hide(&mut self, target_id: impl Into<String>) {
        self.view_to_hide_id = Some(target_id.into());
    }

    /// Returns whether the managed overlay view should currently be hidden.
    pub const fn should_hide_target(&self) -> bool {
        self.tracking_enabled && !self.mouse_inside
    }
}

/// Pure-Rust model of an AppKit `NSView` outlet (`openMainVideoViewButtonOverlay`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewOverlayOutlet {
    pub identifier: String,
    pub hidden: bool,
}

impl ViewOverlayOutlet {
    /// Creates a new view overlay outlet.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            hidden: true,
        }
    }
}

/// Pure-Rust model of an AppKit `NSVisualEffectView` outlet (`visualEffectView`).
#[derive(Debug, Clone, PartialEq)]
pub struct VisualEffectViewOutlet {
    pub identifier: String,
    pub wants_layer: bool,
    pub corner_radius: f64,
    pub masks_to_bounds: bool,
    pub border_width: f64,
    pub dark_appearance: bool,
}

impl VisualEffectViewOutlet {
    /// Creates a visual effect view outlet with default VLC macOS styling.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            wants_layer: true,
            corner_radius: DEFAULT_VISUAL_EFFECT_CORNER_RADIUS,
            masks_to_bounds: true,
            border_width: DEFAULT_VISUAL_EFFECT_BORDER_WIDTH,
            dark_appearance: false,
        }
    }

    /// Updates effective appearance (`observeValueForKeyPath:@"effectiveAppearance"`).
    pub fn set_dark_appearance(&mut self, is_dark: bool) {
        self.dark_appearance = is_dark;
    }
}

/// Self-contained representation of inherited `VLCControlsBarCommon` state.
#[derive(Debug, Clone, PartialEq)]
pub struct ControlsBarCommonState {
    pub native_fullscreen_mode: bool,
    pub height: f64,
    pub volume_slider: VlcVolumeSlider,
    pub muted: bool,
    pub playing: bool,
    pub seekable: bool,
    pub has_previous_item: bool,
    pub has_next_item: bool,
    pub last_update_tick: VlcTick,
}

impl Default for ControlsBarCommonState {
    fn default() -> Self {
        Self {
            native_fullscreen_mode: false,
            height: 64.0,
            volume_slider: VlcVolumeSlider::default(),
            muted: false,
            playing: false,
            seekable: false,
            has_previous_item: false,
            has_next_item: false,
            last_update_tick: VLC_TICK_INVALID,
        }
    }
}

/// Action messages defined by `VLCMainWindowControlsBar.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MainWindowControlsBarAction {
    /// `- (IBAction)stop:(id)sender;`
    Stop,
    /// `- (IBAction)toggleFavorite:(id)sender;`
    ToggleFavorite,
}

/// Trait capturing the `IBAction` interface declared in `VLCMainWindowControlsBar.h`.
pub trait MainWindowControlsBarActions {
    /// Stops active playback (`- (IBAction)stop:(id)sender;`).
    fn stop(&mut self, sender: Option<&str>) -> VlcResult<()>;

    /// Toggles the favorite state of the current media item (`- (IBAction)toggleFavorite:(id)sender;`).
    fn toggle_favorite(&mut self, sender: Option<&str>) -> VlcResult<ControlStateValue>;
}

/// Rust representation of `@interface VLCMainWindowControlsBar : VLCControlsBarCommon`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCMainWindowControlsBar {
    /// Inherited `VLCControlsBarCommon` state.
    pub common: ControlsBarCommonState,

    /// `@property (readwrite, weak) IBOutlet NSButton *stopButton;`
    pub stop_button: ControlButtonOutlet,
    /// `@property (readwrite, weak) IBOutlet NSButton *prevButton;`
    pub prev_button: ControlButtonOutlet,
    /// `@property (readwrite, weak) IBOutlet NSButton *nextButton;`
    pub next_button: ControlButtonOutlet,
    /// `@property (readwrite, weak) IBOutlet NSButton *volumeUpButton;`
    pub volume_up_button: ControlButtonOutlet,
    /// `@property (readwrite, weak) IBOutlet NSButton *favoriteButton;`
    pub favorite_button: ControlButtonOutlet,

    /// `@property (readwrite, weak) IBOutlet VLCTrackingView *thumbnailTrackingView;`
    pub thumbnail_tracking_view: VlcTrackingView,
    /// `@property (readwrite, weak) IBOutlet NSView *openMainVideoViewButtonOverlay;`
    pub open_main_video_view_button_overlay: ViewOverlayOutlet,
    /// `@property (readwrite, weak) IBOutlet NSVisualEffectView *visualEffectView;`
    pub visual_effect_view: VisualEffectViewOutlet,

    /// Tracks whether a current media library item exists for favorite toggling.
    pub has_media_library_item: bool,
    /// Optional callback hook result override to model `toggleFavorite` failure rollback.
    pub favorite_toggle_allowed: bool,
}

impl Default for VLCMainWindowControlsBar {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCMainWindowControlsBar {
    /// Constructs a new `VLCMainWindowControlsBar` with defaults matching `awakeFromNib`.
    pub fn new() -> Self {
        let mut stop_button = ControlButtonOutlet::new("stopButton");
        stop_button.set_tool_tip_and_label("Stop");
        stop_button.image_symbol = Some("stop.fill".to_string());
        stop_button.enabled = false;
        stop_button.hidden = true;

        let mut prev_button = ControlButtonOutlet::new("prevButton");
        prev_button.enabled = false;

        let mut next_button = ControlButtonOutlet::new("nextButton");
        next_button.enabled = false;

        let mut volume_up_button = ControlButtonOutlet::new("volumeUpButton");
        volume_up_button.set_tool_tip_and_label("Full Volume");
        volume_up_button.image_symbol = Some("speaker.plus.fill".to_string());

        let mut favorite_button = ControlButtonOutlet::new("favoriteButton");
        favorite_button.hidden = true;
        favorite_button.set_tool_tip_and_label("Mark as Favorite");

        let mut thumbnail_tracking_view = VlcTrackingView::new("thumbnailTrackingView");
        thumbnail_tracking_view.set_view_to_hide("openMainVideoViewButtonOverlay");

        let open_main_video_view_button_overlay =
            ViewOverlayOutlet::new("openMainVideoViewButtonOverlay");
        let visual_effect_view = VisualEffectViewOutlet::new("visualEffectView");

        Self {
            common: ControlsBarCommonState::default(),
            stop_button,
            prev_button,
            next_button,
            volume_up_button,
            favorite_button,
            thumbnail_tracking_view,
            open_main_video_view_button_overlay,
            visual_effect_view,
            has_media_library_item: false,
            favorite_toggle_allowed: true,
        }
    }

    /// Dispatches one of the declared `IBAction` selectors by enum variant.
    pub fn dispatch_action(
        &mut self,
        action: MainWindowControlsBarAction,
        sender: Option<&str>,
    ) -> VlcResult<VlcValue> {
        match action {
            MainWindowControlsBarAction::Stop => {
                self.stop(sender)?;
                Ok(VlcValue::Void)
            }
            MainWindowControlsBarAction::ToggleFavorite => {
                let state = self.toggle_favorite(sender)?;
                Ok(VlcValue::Int(state.as_raw()))
            }
        }
    }

    /// Updates controls for playback stopped/stopping vs active state.
    pub fn set_playback_stopped(&mut self, stopped_or_stopping: bool, at_tick: VlcTick) {
        self.common.playing = !stopped_or_stopping;
        self.stop_button.enabled = !stopped_or_stopping;
        self.common.last_update_tick = at_tick;
    }

    /// Updates mute state and reflects it on `volumeUpButton`.
    pub fn set_muted(&mut self, muted: bool) {
        self.common.muted = muted;
        self.volume_up_button.enabled = !muted;
    }

    /// Synchronizes playback navigation and favorite outlets for the current media item.
    pub fn update_playback_controls(
        &mut self,
        seekable: bool,
        has_previous_item: bool,
        has_next_item: bool,
        has_media_library_item: bool,
        favorited: bool,
    ) {
        self.common.seekable = seekable;
        self.common.has_previous_item = has_previous_item;
        self.common.has_next_item = has_next_item;
        self.prev_button.enabled = seekable || has_previous_item;
        self.next_button.enabled = seekable || has_next_item;

        self.has_media_library_item = has_media_library_item;
        self.favorite_button.hidden = !has_media_library_item;
        self.favorite_button.state = if favorited {
            ControlStateValue::On
        } else {
            ControlStateValue::Off
        };
        let tip = if favorited {
            "Unmark as Favorite"
        } else {
            "Mark as Favorite"
        };
        self.favorite_button.set_tool_tip_and_label(tip);
    }

    /// Updates hover tracking state on `thumbnailTrackingView` and synchronizes overlay visibility.
    pub fn set_thumbnail_hovered(&mut self, hovered: bool) {
        self.thumbnail_tracking_view.mouse_inside = hovered;
        self.open_main_video_view_button_overlay.hidden =
            self.thumbnail_tracking_view.should_hide_target();
    }

    /// Queries an outlet property summary as a `VlcValue`.
    pub fn query_outlet_value(&self, outlet_name: &str) -> VlcResult<VlcValue> {
        match outlet_name {
            "stopButton" => Ok(VlcValue::Bool(self.stop_button.enabled)),
            "prevButton" => Ok(VlcValue::Bool(self.prev_button.enabled)),
            "nextButton" => Ok(VlcValue::Bool(self.next_button.enabled)),
            "volumeUpButton" => Ok(VlcValue::Bool(self.volume_up_button.enabled)),
            "favoriteButton" => Ok(VlcValue::Int(self.favorite_button.state.as_raw())),
            "thumbnailTrackingView" => Ok(VlcValue::Bool(self.thumbnail_tracking_view.mouse_inside)),
            "openMainVideoViewButtonOverlay" => {
                Ok(VlcValue::Bool(!self.open_main_video_view_button_overlay.hidden))
            }
            "visualEffectView" => Ok(VlcValue::Bool(self.visual_effect_view.dark_appearance)),
            _ => Err(VlcError::NotFound(format!(
                "unknown outlet '{outlet_name}' on {UPSTREAM_CLASS_NAME}"
            ))),
        }
    }
}

impl MainWindowControlsBarActions for VLCMainWindowControlsBar {
    fn stop(&mut self, _sender: Option<&str>) -> VlcResult<()> {
        self.common.playing = false;
        self.stop_button.enabled = false;
        Ok(())
    }

    fn toggle_favorite(&mut self, _sender: Option<&str>) -> VlcResult<ControlStateValue> {
        let start_state = self.favorite_button.state;
        if !self.has_media_library_item {
            self.favorite_button.state = start_state;
            return Err(VlcError::NoObj);
        }
        if !self.favorite_toggle_allowed {
            self.favorite_button.state = start_state;
            return Err(VlcError::Generic("toggleFavorite rejected".to_string()));
        }
        let next_state = start_state.toggled();
        self.favorite_button.state = next_state;
        let tip = match next_state {
            ControlStateValue::On => "Unmark as Favorite",
            ControlStateValue::Off | ControlStateValue::Mixed => "Mark as Favorite",
        };
        self.favorite_button.set_tool_tip_and_label(tip);
        Ok(next_state)
    }
}

impl fmt::Display for VLCMainWindowControlsBar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{UPSTREAM_CLASS_NAME}({UPSTREAM_SUPERCLASS_NAME}, playing={}, favorite={}, muted={})",
            self.common.playing,
            self.favorite_button.state == ControlStateValue::On,
            self.common.muted
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_outlets_and_actions_match_header_contract() {
        assert_eq!(UPSTREAM_CLASS_NAME, "VLCMainWindowControlsBar");
        assert_eq!(UPSTREAM_SUPERCLASS_NAME, "VLCControlsBarCommon");
        assert_eq!(MAIN_WINDOW_CONTROLS_BAR_OUTLETS.len(), 8);
        assert_eq!(MAIN_WINDOW_CONTROLS_BAR_ACTIONS, &["stop:", "toggleFavorite:"]);

        let bar = VLCMainWindowControlsBar::new();
        for &outlet in MAIN_WINDOW_CONTROLS_BAR_OUTLETS {
            assert!(bar.query_outlet_value(outlet).is_ok());
        }
        assert!(matches!(
            bar.query_outlet_value("nonExistentOutlet"),
            Err(VlcError::NotFound(_))
        ));
    }

    #[test]
    fn stop_action_disables_stop_button_and_clears_playing() {
        let mut bar = VLCMainWindowControlsBar::new();
        bar.set_playback_stopped(false, vlc_tick_from_sec(12));
        assert!(bar.common.playing);
        assert!(bar.stop_button.enabled);

        let res = bar.dispatch_action(MainWindowControlsBarAction::Stop, Some("stopButton"));
        assert_eq!(res, Ok(VlcValue::Void));
        assert!(!bar.common.playing);
        assert!(!bar.stop_button.enabled);
    }

    #[test]
    fn toggle_favorite_requires_media_item_and_rolls_back_on_error() {
        let mut bar = VLCMainWindowControlsBar::new();
        assert!(bar.favorite_button.hidden);
        assert_eq!(bar.toggle_favorite(None), Err(VlcError::NoObj));
        assert_eq!(bar.favorite_button.state, ControlStateValue::Off);

        bar.update_playback_controls(true, false, true, true, false);
        assert!(!bar.favorite_button.hidden);
        assert_eq!(bar.favorite_button.tool_tip, "Mark as Favorite");

        let next = bar
            .dispatch_action(MainWindowControlsBarAction::ToggleFavorite, None)
            .expect("toggle should succeed");
        assert_eq!(next, VlcValue::Int(1));
        assert_eq!(bar.favorite_button.state, ControlStateValue::On);
        assert_eq!(bar.favorite_button.tool_tip, "Unmark as Favorite");

        bar.favorite_toggle_allowed = false;
        assert!(bar.toggle_favorite(None).is_err());
        assert_eq!(bar.favorite_button.state, ControlStateValue::On);
    }

    #[test]
    fn hover_tracking_and_playback_navigation_outlets_sync() {
        let mut bar = VLCMainWindowControlsBar::new();
        assert!(bar.open_main_video_view_button_overlay.hidden);

        bar.set_thumbnail_hovered(true);
        assert!(!bar.open_main_video_view_button_overlay.hidden);
        bar.set_thumbnail_hovered(false);
        assert!(bar.open_main_video_view_button_overlay.hidden);

        bar.update_playback_controls(false, true, false, false, false);
        assert!(bar.prev_button.enabled);
        assert!(!bar.next_button.enabled);

        bar.set_muted(true);
        assert!(!bar.volume_up_button.enabled);
        bar.set_muted(false);
        assert!(bar.volume_up_button.enabled);
    }
}
