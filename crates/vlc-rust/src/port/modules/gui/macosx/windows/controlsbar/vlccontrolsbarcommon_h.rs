//! Pure-Rust port of `modules/gui/macosx/windows/controlsbar/VLCControlsBarCommon.h`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/windows/controlsbar/VLCControlsBarCommon.h`
//! - Copyright (C) 2012-2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, David Fuhrmann
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Holds all outlets, actions, and shared interface contracts for the macOS
//! controls bar used in both the detached video window and the main window.

use crate::prelude::*;
use std::collections::VecDeque;

/// CoreGraphics floating-point coordinate/dimension type (`CGFloat`).
pub type CgFloat = f64;

/// Default height of the shared controls bar in points.
pub const VLC_CONTROLS_BAR_DEFAULT_HEIGHT: CgFloat = 44.0;
/// Default width for standard control bar buttons in points.
pub const VLC_CONTROLS_BAR_BUTTON_DEFAULT_WIDTH: CgFloat = 28.0;
/// Default spacing between jump buttons in points.
pub const VLC_CONTROLS_BAR_JUMP_DEFAULT_SPACING: CgFloat = 4.0;
/// Default normalized volume level (`1.0` = 100%).
pub const VLC_VOLUME_DEFAULT: f64 = 1.0;
/// Maximum normalized volume level (`2.0` = 200%, matching VLC audio amplification).
pub const VLC_VOLUME_MAX: f64 = 2.0;

/// Pure-Rust representation of AppKit's `NSButton` outlet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsButton {
    pub title: String,
    pub tool_tip: String,
    pub image_name: String,
    pub alternate_image_name: String,
    pub enabled: bool,
    pub hidden: bool,
    pub state: bool,
}

impl Default for NsButton {
    fn default() -> Self {
        Self {
            title: String::new(),
            tool_tip: String::new(),
            image_name: String::new(),
            alternate_image_name: String::new(),
            enabled: true,
            hidden: false,
            state: false,
        }
    }
}

impl NsButton {
    /// Creates a new enabled button with the given default icon name and tooltip.
    pub fn with_icon(image_name: impl Into<String>, tool_tip: impl Into<String>) -> Self {
        Self {
            image_name: image_name.into(),
            tool_tip: tool_tip.into(),
            ..Self::default()
        }
    }
}

/// Pure-Rust representation of AppKit's `NSLayoutConstraint` outlet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NsLayoutConstraint {
    pub constant: CgFloat,
    pub active: bool,
}

impl Default for NsLayoutConstraint {
    fn default() -> Self {
        Self {
            constant: 0.0,
            active: true,
        }
    }
}

impl NsLayoutConstraint {
    /// Creates an active layout constraint with the given constant value.
    pub const fn new(constant: CgFloat) -> Self {
        Self {
            constant,
            active: true,
        }
    }

    /// Updates the constraint constant, clamping non-finite values to `0.0`.
    pub fn set_constant(&mut self, value: CgFloat) {
        self.constant = if value.is_finite() { value } else { 0.0 };
    }
}

/// Pure-Rust representation of AppKit's `NSTextField` outlet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsTextField {
    pub string_value: String,
    pub placeholder_string: String,
    pub tool_tip: String,
    pub enabled: bool,
    pub hidden: bool,
}

impl Default for NsTextField {
    fn default() -> Self {
        Self {
            string_value: String::new(),
            placeholder_string: String::new(),
            tool_tip: String::new(),
            enabled: true,
            hidden: false,
        }
    }
}

/// Forward-declared `@class VLCDragDropView` representation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcDragDropView {
    pub drop_zone_indicator_hidden: bool,
    pub accepted_types: Vec<String>,
    pub enabled: bool,
}

impl Default for VlcDragDropView {
    fn default() -> Self {
        Self {
            drop_zone_indicator_hidden: true,
            accepted_types: Vec::new(),
            enabled: true,
        }
    }
}

/// Forward-declared `@class VLCPlaybackProgressSlider` representation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VlcPlaybackProgressSlider {
    pub float_value: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub enabled: bool,
    pub hidden: bool,
    pub indeterminate: bool,
    pub is_being_dragged: bool,
}

impl Default for VlcPlaybackProgressSlider {
    fn default() -> Self {
        Self {
            float_value: 0.0,
            min_value: 0.0,
            max_value: 1.0,
            enabled: false,
            hidden: false,
            indeterminate: false,
            is_being_dragged: false,
        }
    }
}

impl VlcPlaybackProgressSlider {
    /// Sets the slider value clamped within `[min_value, max_value]`.
    pub fn set_clamped_value(&mut self, value: f64) {
        if !value.is_finite() {
            return;
        }
        let low = self.min_value.min(self.max_value);
        let high = self.min_value.max(self.max_value);
        self.float_value = value.clamp(low, high);
    }

    /// Returns the normalized progress ratio in `[0.0, 1.0]`.
    pub fn normalized_position(&self) -> f64 {
        let span = self.max_value - self.min_value;
        if span <= 0.0 || !span.is_finite() {
            0.0
        } else {
            ((self.float_value - self.min_value) / span).clamp(0.0, 1.0)
        }
    }
}

/// Forward-declared `@class VLCVolumeSlider` representation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VlcVolumeSlider {
    pub float_value: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub enabled: bool,
    pub muted: bool,
}

impl Default for VlcVolumeSlider {
    fn default() -> Self {
        Self {
            float_value: VLC_VOLUME_DEFAULT,
            min_value: 0.0,
            max_value: VLC_VOLUME_MAX,
            enabled: true,
            muted: false,
        }
    }
}

impl VlcVolumeSlider {
    /// Sets the volume slider value clamped to `[min_value, max_value]`.
    pub fn set_clamped_value(&mut self, value: f64) {
        if !value.is_finite() {
            return;
        }
        let low = self.min_value.min(self.max_value);
        let high = self.min_value.max(self.max_value);
        self.float_value = value.clamp(low, high);
    }
}

/// Forward-declared `@class VLCTimeField` representation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcTimeField {
    pub string_value: String,
    pub remaining_mode: bool,
    pub time_ticks: VlcTick,
    pub duration_ticks: VlcTick,
    pub hidden: bool,
}

impl Default for VlcTimeField {
    fn default() -> Self {
        Self {
            string_value: "--:--".to_string(),
            remaining_mode: false,
            time_ticks: VLC_TICK_INVALID,
            duration_ticks: VLC_TICK_INVALID,
            hidden: false,
        }
    }
}

impl VlcTimeField {
    /// Formats a `VlcTick` duration as `MM:SS` or `HH:MM:SS`, optionally prefixed with `-`.
    pub fn format_time_string(ticks: VlcTick, negative: bool) -> String {
        if ticks <= VLC_TICK_INVALID {
            return "--:--".to_string();
        }
        let total_secs = sec_from_vlc_tick(ticks).max(0);
        let hours = total_secs / 3600;
        let minutes = (total_secs % 3600) / 60;
        let seconds = total_secs % 60;
        let sign = if negative { "-" } else { "" };
        if hours > 0 {
            format!("{sign}{hours:02}:{minutes:02}:{seconds:02}")
        } else {
            format!("{sign}{minutes:02}:{seconds:02}")
        }
    }

    /// Updates the stored ticks and formatted display string according to `remaining_mode`.
    pub fn update_display(&mut self, time: VlcTick, duration: VlcTick) {
        self.time_ticks = time;
        self.duration_ticks = duration;
        if time <= VLC_TICK_INVALID {
            self.string_value = "--:--".to_string();
            return;
        }
        if self.remaining_mode && duration > VLC_TICK_INVALID {
            let remaining = (duration - time).max(VLC_TICK_0);
            self.string_value = Self::format_time_string(remaining, true);
        } else {
            self.string_value = Self::format_time_string(time, false);
        }
    }
}

/// Forward-declared `@class VLCImageView` representation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcImageView {
    pub image_name: Option<String>,
    pub image_bytes_len: usize,
    pub hidden: bool,
    pub tool_tip: String,
}

impl Default for VlcImageView {
    fn default() -> Self {
        Self {
            image_name: None,
            image_bytes_len: 0,
            hidden: false,
            tool_tip: String::new(),
        }
    }
}

/// Forward-declared `@class VLCBottomBarView` representation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VlcBottomBarView {
    pub is_dark: bool,
    pub height: CgFloat,
    pub hidden: bool,
}

impl Default for VlcBottomBarView {
    fn default() -> Self {
        Self {
            is_dark: false,
            height: VLC_CONTROLS_BAR_DEFAULT_HEIGHT,
            hidden: false,
        }
    }
}

/// High-level player state tracked by the controls bar.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaybackState {
    #[default]
    Stopped,
    Opening,
    Playing,
    Paused,
    Error,
}

/// Notification categories corresponding to `NSNotification` observers registered by `VLCControlsBarCommon`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum ControlsBarNotificationKind {
    TimeAndPositionChanged,
    VolumeChanged,
    MuteChanged,
    PlayerStateChanged,
    CurrentMediaItemChanged,
    CurrentMediaItemMetadataChanged,
    PipAvailabilityChanged,
    FullscreenModeChanged,
    Custom(String),
}

/// Typed `NSNotification` payload passed to controls bar observer methods.
#[derive(Debug, Clone, PartialEq)]
pub struct ControlsBarNotification {
    pub kind: ControlsBarNotificationKind,
    pub time: VlcTick,
    pub duration: VlcTick,
    pub position: f64,
    pub volume: f64,
    pub muted: bool,
    pub state: PlaybackState,
    pub seekable: bool,
    pub has_media: bool,
    pub pip_supported: bool,
    pub native_fullscreen_mode: bool,
    pub meta: VlcMeta,
    pub user_info: Option<VlcValue>,
}

impl Default for ControlsBarNotification {
    fn default() -> Self {
        Self {
            kind: ControlsBarNotificationKind::PlayerStateChanged,
            time: VLC_TICK_INVALID,
            duration: VLC_TICK_INVALID,
            position: 0.0,
            volume: VLC_VOLUME_DEFAULT,
            muted: false,
            state: PlaybackState::Stopped,
            seekable: false,
            has_media: false,
            pip_supported: false,
            native_fullscreen_mode: false,
            meta: VlcMeta::new(),
            user_info: None,
        }
    }
}

/// Sender metadata passed to `IBAction` handlers (`(id)sender`).
#[derive(Debug, Clone, PartialEq)]
pub struct ControlsBarSender {
    pub tag: i64,
    pub float_value: Option<f64>,
    pub bool_value: Option<bool>,
    pub source_name: String,
}

impl ControlsBarSender {
    /// Creates a sender representing a slider or numeric control.
    pub fn with_float(source_name: impl Into<String>, value: f64) -> Self {
        Self {
            tag: 0,
            float_value: Some(value),
            bool_value: None,
            source_name: source_name.into(),
        }
    }

    /// Creates a sender representing a button click.
    pub fn button(source_name: impl Into<String>) -> Self {
        Self {
            tag: 0,
            float_value: None,
            bool_value: Some(true),
            source_name: source_name.into(),
        }
    }
}

/// Semantic user actions emitted by the controls bar `IBAction` methods.
#[derive(Debug, Clone, PartialEq)]
pub enum ControlsBarActionEvent {
    PlayToggle,
    Backward,
    Forward,
    JumpBackward,
    JumpForward,
    SeekToPosition(f64),
    SetVolume(f64),
    ToggleFullscreen,
    TogglePip,
}

/// Rust trait mirroring the Objective-C `@interface VLCControlsBarCommon` contract.
pub trait VlcControlsBarCommonInterface {
    /// `- (CGFloat)height;`
    fn height(&self) -> CgFloat;

    /// `@property (readonly) BOOL nativeFullscreenMode;`
    fn native_fullscreen_mode(&self) -> bool;

    /// `- (IBAction)play:(id)sender;`
    fn play(&mut self, sender: Option<&ControlsBarSender>);
    /// `- (IBAction)bwd:(id)sender;`
    fn bwd(&mut self, sender: Option<&ControlsBarSender>);
    /// `- (IBAction)fwd:(id)sender;`
    fn fwd(&mut self, sender: Option<&ControlsBarSender>);
    /// `- (IBAction)jumpBackward:(id)sender;`
    fn jump_backward(&mut self, sender: Option<&ControlsBarSender>);
    /// `- (IBAction)jumpForward:(id)sender;`
    fn jump_forward(&mut self, sender: Option<&ControlsBarSender>);

    /// `- (IBAction)timeSliderAction:(id)sender;`
    fn time_slider_action(&mut self, sender: Option<&ControlsBarSender>);
    /// `- (IBAction)volumeAction:(id)sender;`
    fn volume_action(&mut self, sender: Option<&ControlsBarSender>);
    /// `- (IBAction)fullscreen:(id)sender;`
    fn fullscreen(&mut self, sender: Option<&ControlsBarSender>);
    /// `- (IBAction)onPipButtonClick:(id)sender;`
    fn on_pip_button_click(&mut self, sender: Option<&ControlsBarSender>);

    /// `- (void)update;`
    fn update(&mut self);
    /// `- (void)updateMuteVolumeButtonImage;`
    fn update_mute_volume_button_image(&mut self);

    /// `- (void)updateTimeSlider:(NSNotification *)aNotification;`
    fn update_time_slider(&mut self, notification: Option<&ControlsBarNotification>);
    /// `- (void)updateVolumeSlider:(NSNotification *)aNotification;`
    fn update_volume_slider(&mut self, notification: Option<&ControlsBarNotification>);
    /// `- (void)updateMuteVolumeButton:(NSNotification *)aNotification;`
    fn update_mute_volume_button(&mut self, notification: Option<&ControlsBarNotification>);

    /// `- (void)playerStateUpdated:(NSNotification *)notification;`
    fn player_state_updated(&mut self, notification: Option<&ControlsBarNotification>);
    /// `- (void)updateCurrentItemDisplayControls:(NSNotification *)notification;`
    fn update_current_item_display_controls(&mut self, notification: Option<&ControlsBarNotification>);
}

/// Pure-Rust representation of `VLCControlsBarCommon`, holding all outlets and
/// shared controls bar state for main and detached playback windows.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcControlsBarCommon {
    pub drop_view: VlcDragDropView,

    pub play_button: NsButton,
    pub backward_button: NsButton,
    pub forward_button: NsButton,
    pub jump_backward_button: NsButton,
    pub jump_forward_button: NsButton,

    pub jump_backward_button_width_constraint: NsLayoutConstraint,
    pub jump_forward_button_width_constraint: NsLayoutConstraint,
    pub jump_backward_button_spacing_constraint: NsLayoutConstraint,
    pub jump_forward_button_spacing_constraint: NsLayoutConstraint,

    pub time_slider: VlcPlaybackProgressSlider,
    pub volume_slider: VlcVolumeSlider,
    pub mute_volume_button: NsButton,

    pub artwork_image_view: VlcImageView,
    pub artwork_button: NsButton,
    pub playing_item_display_field: NsTextField,
    pub detail_label: NsTextField,
    pub time_field: VlcTimeField,
    pub trailing_time_field: VlcTimeField,

    pub fullscreen_button: NsButton,
    pub fullscreen_button_width_constraint: NsLayoutConstraint,

    pub pip_button: NsButton,
    pub pip_button_width_constraint: NsLayoutConstraint,

    pub bottom_bar_view: VlcBottomBarView,

    native_fullscreen_mode: bool,
    playback_state: PlaybackState,
    current_time: VlcTick,
    current_duration: VlcTick,
    current_position: f64,
    current_volume: f64,
    is_muted: bool,
    has_active_media: bool,
    is_seekable: bool,
    pip_supported: bool,
    jump_buttons_hidden: bool,
    jump_backward_original_width: CgFloat,
    jump_forward_original_width: CgFloat,
    jump_backward_original_spacing: CgFloat,
    jump_forward_original_spacing: CgFloat,
    fullscreen_original_width: CgFloat,
    pip_original_width: CgFloat,
    action_queue: VecDeque<ControlsBarActionEvent>,
}

impl Default for VlcControlsBarCommon {
    fn default() -> Self {
        let mut trailing_time_field = VlcTimeField::default();
        trailing_time_field.remaining_mode = true;

        Self {
            drop_view: VlcDragDropView::default(),
            play_button: NsButton::with_icon("VLCPlayTemplate", "Play"),
            backward_button: NsButton::with_icon("VLCBackwardTemplate", "Previous"),
            forward_button: NsButton::with_icon("VLCForwardTemplate", "Next"),
            jump_backward_button: NsButton::with_icon("VLCJumpBackwardTemplate", "Jump Backward"),
            jump_forward_button: NsButton::with_icon("VLCJumpForwardTemplate", "Jump Forward"),
            jump_backward_button_width_constraint: NsLayoutConstraint::new(
                VLC_CONTROLS_BAR_BUTTON_DEFAULT_WIDTH,
            ),
            jump_forward_button_width_constraint: NsLayoutConstraint::new(
                VLC_CONTROLS_BAR_BUTTON_DEFAULT_WIDTH,
            ),
            jump_backward_button_spacing_constraint: NsLayoutConstraint::new(
                VLC_CONTROLS_BAR_JUMP_DEFAULT_SPACING,
            ),
            jump_forward_button_spacing_constraint: NsLayoutConstraint::new(
                VLC_CONTROLS_BAR_JUMP_DEFAULT_SPACING,
            ),
            time_slider: VlcPlaybackProgressSlider::default(),
            volume_slider: VlcVolumeSlider::default(),
            mute_volume_button: NsButton::with_icon("VLCVolumeOnTemplate", "Mute"),
            artwork_image_view: VlcImageView::default(),
            artwork_button: NsButton::with_icon("noart", "Open Media Info"),
            playing_item_display_field: NsTextField::default(),
            detail_label: NsTextField::default(),
            time_field: VlcTimeField::default(),
            trailing_time_field,
            fullscreen_button: NsButton::with_icon("VLCFullscreenOnTemplate", "Toggle Fullscreen"),
            fullscreen_button_width_constraint: NsLayoutConstraint::new(
                VLC_CONTROLS_BAR_BUTTON_DEFAULT_WIDTH,
            ),
            pip_button: NsButton::with_icon("pip.enter", "Picture in Picture"),
            pip_button_width_constraint: NsLayoutConstraint::new(
                VLC_CONTROLS_BAR_BUTTON_DEFAULT_WIDTH,
            ),
            bottom_bar_view: VlcBottomBarView::default(),
            native_fullscreen_mode: false,
            playback_state: PlaybackState::Stopped,
            current_time: VLC_TICK_INVALID,
            current_duration: VLC_TICK_INVALID,
            current_position: 0.0,
            current_volume: VLC_VOLUME_DEFAULT,
            is_muted: false,
            has_active_media: false,
            is_seekable: false,
            pip_supported: false,
            jump_buttons_hidden: false,
            jump_backward_original_width: VLC_CONTROLS_BAR_BUTTON_DEFAULT_WIDTH,
            jump_forward_original_width: VLC_CONTROLS_BAR_BUTTON_DEFAULT_WIDTH,
            jump_backward_original_spacing: VLC_CONTROLS_BAR_JUMP_DEFAULT_SPACING,
            jump_forward_original_spacing: VLC_CONTROLS_BAR_JUMP_DEFAULT_SPACING,
            fullscreen_original_width: VLC_CONTROLS_BAR_BUTTON_DEFAULT_WIDTH,
            pip_original_width: VLC_CONTROLS_BAR_BUTTON_DEFAULT_WIDTH,
            action_queue: VecDeque::new(),
        }
    }
}

impl VlcControlsBarCommon {
    /// Creates a new `VlcControlsBarCommon` instance initialized with default outlets.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the current playback state tracked by the controls bar.
    pub const fn playback_state(&self) -> PlaybackState {
        self.playback_state
    }

    /// Returns whether audio output is currently muted.
    pub const fn is_muted(&self) -> bool {
        self.is_muted
    }

    /// Returns the current normalized volume level.
    pub const fn current_volume(&self) -> f64 {
        self.current_volume
    }

    /// Updates `nativeFullscreenMode` and refreshes fullscreen button visibility.
    pub fn set_native_fullscreen_mode(&mut self, enabled: bool) {
        self.native_fullscreen_mode = enabled;
        self.fullscreen_button.state = enabled;
        self.fullscreen_button.image_name = if enabled {
            "VLCFullscreenOffTemplate".to_string()
        } else {
            "VLCFullscreenOnTemplate".to_string()
        };
    }

    /// Shows or hides the jump-backward/jump-forward buttons and collapses their
    /// width and spacing layout constraints accordingly.
    pub fn set_jump_buttons_hidden(&mut self, hidden: bool) {
        if self.jump_buttons_hidden == hidden {
            return;
        }
        self.jump_buttons_hidden = hidden;
        self.jump_backward_button.hidden = hidden;
        self.jump_forward_button.hidden = hidden;

        if hidden {
            self.jump_backward_original_width = self.jump_backward_button_width_constraint.constant;
            self.jump_forward_original_width = self.jump_forward_button_width_constraint.constant;
            self.jump_backward_original_spacing =
                self.jump_backward_button_spacing_constraint.constant;
            self.jump_forward_original_spacing =
                self.jump_forward_button_spacing_constraint.constant;

            self.jump_backward_button_width_constraint.set_constant(0.0);
            self.jump_forward_button_width_constraint.set_constant(0.0);
            self.jump_backward_button_spacing_constraint.set_constant(0.0);
            self.jump_forward_button_spacing_constraint.set_constant(0.0);
        } else {
            self.jump_backward_button_width_constraint
                .set_constant(self.jump_backward_original_width);
            self.jump_forward_button_width_constraint
                .set_constant(self.jump_forward_original_width);
            self.jump_backward_button_spacing_constraint
                .set_constant(self.jump_backward_original_spacing);
            self.jump_forward_button_spacing_constraint
                .set_constant(self.jump_forward_original_spacing);
        }
    }

    /// Shows or hides the fullscreen button and updates its width constraint.
    pub fn set_fullscreen_button_hidden(&mut self, hidden: bool) {
        self.fullscreen_button.hidden = hidden;
        if hidden {
            if self.fullscreen_button_width_constraint.constant > 0.0 {
                self.fullscreen_original_width = self.fullscreen_button_width_constraint.constant;
            }
            self.fullscreen_button_width_constraint.set_constant(0.0);
        } else {
            self.fullscreen_button_width_constraint
                .set_constant(self.fullscreen_original_width);
        }
    }

    /// Shows or hides the Picture-in-Picture button and updates its width constraint.
    pub fn set_pip_button_hidden(&mut self, hidden: bool) {
        self.pip_supported = !hidden;
        self.pip_button.hidden = hidden;
        self.pip_button.enabled = !hidden;
        if hidden {
            if self.pip_button_width_constraint.constant > 0.0 {
                self.pip_original_width = self.pip_button_width_constraint.constant;
            }
            self.pip_button_width_constraint.set_constant(0.0);
        } else {
            self.pip_button_width_constraint
                .set_constant(self.pip_original_width);
        }
    }

    /// Drains pending `IBAction` events emitted by user interaction.
    pub fn drain_actions(&mut self) -> Vec<ControlsBarActionEvent> {
        self.action_queue.drain(..).collect()
    }

    fn apply_play_button_appearance(&mut self) {
        let is_playing = self.playback_state == PlaybackState::Playing;
        self.play_button.state = is_playing;
        if is_playing {
            self.play_button.image_name = "VLCPauseTemplate".to_string();
            self.play_button.tool_tip = "Pause".to_string();
        } else {
            self.play_button.image_name = "VLCPlayTemplate".to_string();
            self.play_button.tool_tip = "Play".to_string();
        }
    }
}

impl VlcControlsBarCommonInterface for VlcControlsBarCommon {
    fn height(&self) -> CgFloat {
        self.bottom_bar_view.height
    }

    fn native_fullscreen_mode(&self) -> bool {
        self.native_fullscreen_mode
    }

    fn play(&mut self, _sender: Option<&ControlsBarSender>) {
        self.action_queue.push_back(ControlsBarActionEvent::PlayToggle);
    }

    fn bwd(&mut self, _sender: Option<&ControlsBarSender>) {
        self.action_queue.push_back(ControlsBarActionEvent::Backward);
    }

    fn fwd(&mut self, _sender: Option<&ControlsBarSender>) {
        self.action_queue.push_back(ControlsBarActionEvent::Forward);
    }

    fn jump_backward(&mut self, _sender: Option<&ControlsBarSender>) {
        self.action_queue.push_back(ControlsBarActionEvent::JumpBackward);
    }

    fn jump_forward(&mut self, _sender: Option<&ControlsBarSender>) {
        self.action_queue.push_back(ControlsBarActionEvent::JumpForward);
    }

    fn time_slider_action(&mut self, sender: Option<&ControlsBarSender>) {
        if let Some(val) = sender.and_then(|s| s.float_value) {
            self.time_slider.set_clamped_value(val);
        }
        let pos = self.time_slider.normalized_position();
        self.current_position = pos;
        if self.current_duration > VLC_TICK_INVALID {
            let new_time = ((self.current_duration as f64) * pos).round() as VlcTick;
            self.current_time = new_time.max(VLC_TICK_0);
            self.time_field.update_display(self.current_time, self.current_duration);
            self.trailing_time_field
                .update_display(self.current_time, self.current_duration);
        }
        self.action_queue
            .push_back(ControlsBarActionEvent::SeekToPosition(pos));
    }

    fn volume_action(&mut self, sender: Option<&ControlsBarSender>) {
        let target = sender
            .and_then(|s| s.float_value)
            .unwrap_or(self.volume_slider.float_value);
        self.volume_slider.set_clamped_value(target);
        self.current_volume = self.volume_slider.float_value;
        if self.current_volume > 0.0 && self.is_muted {
            self.is_muted = false;
            self.volume_slider.muted = false;
        }
        self.update_mute_volume_button_image();
        self.action_queue
            .push_back(ControlsBarActionEvent::SetVolume(self.current_volume));
    }

    fn fullscreen(&mut self, _sender: Option<&ControlsBarSender>) {
        self.action_queue
            .push_back(ControlsBarActionEvent::ToggleFullscreen);
    }

    fn on_pip_button_click(&mut self, _sender: Option<&ControlsBarSender>) {
        if self.pip_supported {
            self.action_queue.push_back(ControlsBarActionEvent::TogglePip);
        }
    }

    fn update(&mut self) {
        self.update_time_slider(None);
        self.update_volume_slider(None);
        self.update_mute_volume_button(None);
        self.player_state_updated(None);
        self.update_current_item_display_controls(None);
    }

    fn update_mute_volume_button_image(&mut self) {
        self.mute_volume_button.state = self.is_muted;
        if self.is_muted || self.current_volume <= 0.0 {
            self.mute_volume_button.image_name = "VLCVolumeOffTemplate".to_string();
            self.mute_volume_button.tool_tip = "Unmute".to_string();
        } else {
            self.mute_volume_button.image_name = "VLCVolumeOnTemplate".to_string();
            self.mute_volume_button.tool_tip = "Mute".to_string();
        }
    }

    fn update_time_slider(&mut self, notification: Option<&ControlsBarNotification>) {
        if let Some(note) = notification {
            self.current_time = note.time;
            self.current_duration = note.duration;
            self.current_position = note.position.clamp(0.0, 1.0);
            self.is_seekable = note.seekable;
            self.has_active_media = note.has_media;
        }

        let interactive = self.has_active_media && self.is_seekable;
        self.time_slider.enabled = interactive;
        self.time_slider.hidden = false;

        if !self.time_slider.is_being_dragged {
            let span = self.time_slider.max_value - self.time_slider.min_value;
            let slider_val = self.time_slider.min_value + span * self.current_position;
            self.time_slider.set_clamped_value(slider_val);
        }

        self.time_field
            .update_display(self.current_time, self.current_duration);
        self.trailing_time_field
            .update_display(self.current_time, self.current_duration);
    }

    fn update_volume_slider(&mut self, notification: Option<&ControlsBarNotification>) {
        if let Some(note) = notification {
            self.current_volume = note.volume.clamp(0.0, VLC_VOLUME_MAX);
            self.is_muted = note.muted;
        }
        self.volume_slider.muted = self.is_muted;
        let displayed = if self.is_muted { 0.0 } else { self.current_volume };
        self.volume_slider.set_clamped_value(displayed);
    }

    fn update_mute_volume_button(&mut self, notification: Option<&ControlsBarNotification>) {
        if let Some(note) = notification {
            self.is_muted = note.muted;
            self.current_volume = note.volume.clamp(0.0, VLC_VOLUME_MAX);
        }
        self.update_mute_volume_button_image();
    }

    fn player_state_updated(&mut self, notification: Option<&ControlsBarNotification>) {
        if let Some(note) = notification {
            self.playback_state = note.state;
            self.has_active_media = note.has_media;
            self.is_seekable = note.seekable;
            self.native_fullscreen_mode = note.native_fullscreen_mode;
            self.set_pip_button_hidden(!note.pip_supported);
        }

        self.apply_play_button_appearance();
        let active = self.has_active_media || self.playback_state != PlaybackState::Stopped;
        self.backward_button.enabled = active;
        self.forward_button.enabled = active;
        self.jump_backward_button.enabled = active && self.is_seekable;
        self.jump_forward_button.enabled = active && self.is_seekable;
        self.fullscreen_button.enabled = active;
    }

    fn update_current_item_display_controls(&mut self, notification: Option<&ControlsBarNotification>) {
        if let Some(note) = notification {
            self.has_active_media = note.has_media;
            let title = note.meta.get("title").unwrap_or("");
            let artist = note.meta.get("artist").unwrap_or("");
            let album = note.meta.get("album").unwrap_or("");
            let artwork = note.meta.get("artwork_url");

            self.playing_item_display_field.string_value = if title.is_empty() {
                "VLC media player".to_string()
            } else {
                title.to_string()
            };

            let detail = match (artist.is_empty(), album.is_empty()) {
                (false, false) => format!("{artist} — {album}"),
                (false, true) => artist.to_string(),
                (true, false) => album.to_string(),
                (true, true) => String::new(),
            };
            self.detail_label.string_value = detail;
            self.detail_label.hidden = self.detail_label.string_value.is_empty();

            self.artwork_image_view.image_name = artwork.map(|s| s.to_string());
            self.artwork_button.enabled = self.has_active_media;
        } else if !self.has_active_media {
            self.playing_item_display_field.string_value = "VLC media player".to_string();
            self.detail_label.string_value.clear();
            self.detail_label.hidden = true;
            self.artwork_image_view.image_name = None;
            self.artwork_button.enabled = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_layout_and_height() {
        let bar = VlcControlsBarCommon::new();
        assert_eq!(bar.height(), VLC_CONTROLS_BAR_DEFAULT_HEIGHT);
        assert!(!bar.native_fullscreen_mode());
        assert_eq!(bar.playback_state(), PlaybackState::Stopped);
        assert_eq!(
            bar.jump_backward_button_width_constraint.constant,
            VLC_CONTROLS_BAR_BUTTON_DEFAULT_WIDTH
        );
        assert!(bar.trailing_time_field.remaining_mode);
    }

    #[test]
    fn jump_button_visibility_collapses_and_restores_constraints() {
        let mut bar = VlcControlsBarCommon::new();
        bar.set_jump_buttons_hidden(true);
        assert!(bar.jump_backward_button.hidden);
        assert!(bar.jump_forward_button.hidden);
        assert_eq!(bar.jump_backward_button_width_constraint.constant, 0.0);
        assert_eq!(bar.jump_forward_button_spacing_constraint.constant, 0.0);

        bar.set_jump_buttons_hidden(false);
        assert!(!bar.jump_backward_button.hidden);
        assert_eq!(
            bar.jump_backward_button_width_constraint.constant,
            VLC_CONTROLS_BAR_BUTTON_DEFAULT_WIDTH
        );
        assert_eq!(
            bar.jump_forward_button_spacing_constraint.constant,
            VLC_CONTROLS_BAR_JUMP_DEFAULT_SPACING
        );
    }

    #[test]
    fn time_and_volume_notifications_update_outlets() {
        let mut bar = VlcControlsBarCommon::new();
        let time_note = ControlsBarNotification {
            kind: ControlsBarNotificationKind::TimeAndPositionChanged,
            time: vlc_tick_from_sec(30),
            duration: vlc_tick_from_sec(120),
            position: 0.25,
            seekable: true,
            has_media: true,
            ..ControlsBarNotification::default()
        };
        bar.update_time_slider(Some(&time_note));
        assert!(bar.time_slider.enabled);
        assert!((bar.time_slider.float_value - 0.25).abs() < 1e-9);
        assert_eq!(bar.time_field.string_value, "00:30");
        assert_eq!(bar.trailing_time_field.string_value, "-01:30");

        let vol_note = ControlsBarNotification {
            kind: ControlsBarNotificationKind::MuteChanged,
            volume: 1.5,
            muted: true,
            ..ControlsBarNotification::default()
        };
        bar.update_volume_slider(Some(&vol_note));
        bar.update_mute_volume_button(Some(&vol_note));
        assert!(bar.is_muted());
        assert_eq!(bar.volume_slider.float_value, 0.0);
        assert_eq!(bar.mute_volume_button.image_name, "VLCVolumeOffTemplate");
    }

    #[test]
    fn actions_and_player_state_metadata_flow() {
        let mut bar = VlcControlsBarCommon::new();
        let mut meta = VlcMeta::new();
        meta.set("title", "Big Buck Bunny");
        meta.set("artist", "Blender Foundation");
        meta.set("album", "Open Movies");

        let state_note = ControlsBarNotification {
            kind: ControlsBarNotificationKind::PlayerStateChanged,
            state: PlaybackState::Playing,
            has_media: true,
            seekable: true,
            pip_supported: true,
            meta,
            ..ControlsBarNotification::default()
        };

        bar.player_state_updated(Some(&state_note));
        bar.update_current_item_display_controls(Some(&state_note));
        assert_eq!(bar.play_button.image_name, "VLCPauseTemplate");
        assert_eq!(bar.playing_item_display_field.string_value, "Big Buck Bunny");
        assert_eq!(
            bar.detail_label.string_value,
            "Blender Foundation — Open Movies"
        );
        assert!(!bar.pip_button.hidden);

        let seek_sender = ControlsBarSender::with_float("timeSlider", 0.5);
        bar.play(None);
        bar.time_slider_action(Some(&seek_sender));
        bar.on_pip_button_click(None);

        let actions = bar.drain_actions();
        assert_eq!(
            actions,
            vec![
                ControlsBarActionEvent::PlayToggle,
                ControlsBarActionEvent::SeekToPosition(0.5),
                ControlsBarActionEvent::TogglePip,
            ]
        );
    }
}
