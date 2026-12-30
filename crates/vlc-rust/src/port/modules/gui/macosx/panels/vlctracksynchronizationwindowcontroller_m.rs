//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/panels/VLCTrackSynchronizationWindowController.m`
//! (with outlet definitions from `VLCTrackSynchronizationWindowController.h`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2011-2019 VLC authors and VideoLAN (Felix Paul Kühne)
//! - Licensed under GPL-2.0-or-later (and compatible with videolan/vlc
//!   LGPL-2.1-or-later / GPL-2.0-or-later dual/module licensing).
//!
//! Manages the macOS Track Synchronization panel state: audio/video delay,
//! subtitle/video delay, subtitle speed (FPS), subtitle duration factor
//! (`subsdelay-mode` / `subsdelay-factor`), window visibility/level updates,
//! and bidirectional stepper/text-field synchronization.

use std::collections::{HashMap, HashSet};

use crate::prelude::*;

/// Upstream nib resource name (`initWithWindowNibName:@"SyncTracks"`).
pub const TRACK_SYNC_NIB_NAME: &str = "SyncTracks";

/// Variable name for subtitle delay mode (`#define SUBSDELAY_CFG_MODE`).
pub const SUBSDELAY_CFG_MODE: &str = "subsdelay-mode";

/// Variable name for subtitle delay factor (`#define SUBSDELAY_CFG_FACTOR`).
pub const SUBSDELAY_CFG_FACTOR: &str = "subsdelay-factor";

/// Video filter module name toggled when `subsdelay-factor > 0`.
pub const SUBSDELAY_FILTER_NAME: &str = "subsdelay";

/// Subtitle delay mode constants (`SUBSDELAY_MODE_*`).
pub const SUBSDELAY_MODE_ABSOLUTE: i32 = 0;
pub const SUBSDELAY_MODE_RELATIVE_SOURCE_DELAY: i32 = 1;
pub const SUBSDELAY_MODE_RELATIVE_SOURCE_CONTENT: i32 = 2;

/// Notification identifiers observed by `VLCTrackSynchronizationWindowController`.
pub const VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED: &str = "VLCPlayerCurrentMediaItemChanged";
pub const VLC_PLAYER_AUDIO_DELAY_CHANGED: &str = "VLCPlayerAudioDelayChanged";
pub const VLC_PLAYER_SUBTITLES_DELAY_CHANGED: &str = "VLCPlayerSubtitlesDelayChanged";
pub const VLC_PLAYER_SUBTITLES_FPS_CHANGED: &str = "VLCPlayerSubtitlesFPSChanged";
pub const VLC_WINDOW_SHOULD_UPDATE_LEVEL: &str = "VLCWindowShouldUpdateLevel";
pub const VLC_WINDOW_LEVEL_KEY: &str = "VLCWindowLevelKey";

/// Converts a `VlcTick` (microseconds) to floating-point seconds (`secf_from_vlc_tick`).
#[inline]
pub fn secf_from_vlc_tick(tick: VlcTick) -> f64 {
    tick as f64 / CLOCK_FREQ as f64
}

/// Converts floating-point seconds to a `VlcTick` (`vlc_tick_from_sec` float overload).
/// Non-finite inputs return `VLC_TICK_INVALID` (0); out-of-range values saturate to `i64`.
#[inline]
pub fn vlc_tick_from_sec_f64(sec: f64) -> VlcTick {
    if !sec.is_finite() {
        return VLC_TICK_INVALID;
    }
    let scaled = sec * CLOCK_FREQ as f64;
    if scaled >= i64::MAX as f64 {
        i64::MAX
    } else if scaled <= i64::MIN as f64 {
        i64::MIN
    } else {
        scaled.round() as VlcTick
    }
}

/// Subtitle duration calculation mode corresponding to `SUBSDELAY_MODE_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum SubsdelayMode {
    #[default]
    Absolute = SUBSDELAY_MODE_ABSOLUTE,
    RelativeSourceDelay = SUBSDELAY_MODE_RELATIVE_SOURCE_DELAY,
    RelativeSourceContent = SUBSDELAY_MODE_RELATIVE_SOURCE_CONTENT,
}

impl SubsdelayMode {
    /// Converts an inherited integer variable value into a `SubsdelayMode`.
    /// Unknown values fall back to `SubsdelayMode::Absolute`, matching the
    /// `default: case SUBSDELAY_MODE_ABSOLUTE:` branch in upstream.
    pub const fn from_i64(value: i64) -> Self {
        match value {
            1 => Self::RelativeSourceDelay,
            2 => Self::RelativeSourceContent,
            _ => Self::Absolute,
        }
    }

    /// Returns the numeric mode constant (`SUBSDELAY_MODE_*`).
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Returns the tooltip text for `_sv_durTextField` for this mode.
    pub const fn duration_tooltip(self) -> &'static str {
        match self {
            Self::Absolute => "Extend subtitle duration by this value.\nSet 0 to disable.",
            Self::RelativeSourceDelay => {
                "Multiply subtitle duration by this value.\nSet 0 to disable."
            }
            Self::RelativeSourceContent => {
                "Recalculate subtitle duration according\nto their content and this value.\nSet 0 to disable."
            }
        }
    }

    /// Returns the unit suffix appended to `"#,##0.000"` for `_sv_durTextField`.
    pub const fn format_suffix(self) -> &'static str {
        match self {
            Self::Absolute => " s",
            Self::RelativeSourceDelay | Self::RelativeSourceContent => "",
        }
    }

    /// Builds the Cocoa number-formatter pattern (`#,##0.000<suffix>`).
    pub fn formatter_pattern(self) -> String {
        format!("#,##0.000{}", self.format_suffix())
    }
}

/// Identifies the UI control that initiated an `IBAction` callback.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TrackSyncSender {
    ResetButton,
    AvAdvanceTextField,
    AvStepper,
    SvAdvanceTextField,
    SvAdvanceStepper,
    SvSpeedTextField,
    SvSpeedStepper,
    SvDurTextField,
    SvDurStepper,
    #[default]
    External,
}

/// Notifications handled by `VLCTrackSynchronizationWindowController`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TrackSyncNotification {
    CurrentMediaItemChanged,
    AudioDelayChanged,
    SubtitlesDelayChanged,
    SubtitlesFpsChanged,
    WindowShouldUpdateLevel(i64),
}

impl TrackSyncNotification {
    /// Returns the upstream `NSNotificationName` string.
    pub const fn name(self) -> &'static str {
        match self {
            Self::CurrentMediaItemChanged => VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED,
            Self::AudioDelayChanged => VLC_PLAYER_AUDIO_DELAY_CHANGED,
            Self::SubtitlesDelayChanged => VLC_PLAYER_SUBTITLES_DELAY_CHANGED,
            Self::SubtitlesFpsChanged => VLC_PLAYER_SUBTITLES_FPS_CHANGED,
            Self::WindowShouldUpdateLevel(_) => VLC_WINDOW_SHOULD_UPDATE_LEVEL,
        }
    }
}

/// Numeric text-field control state (`NSTextField` + formatter + tooltip).
#[derive(Debug, Clone, PartialEq)]
pub struct NumericFieldState {
    pub value: f64,
    pub format: String,
    pub tooltip: String,
}

impl Default for NumericFieldState {
    fn default() -> Self {
        Self {
            value: 0.0,
            format: String::new(),
            tooltip: String::new(),
        }
    }
}

impl NumericFieldState {
    pub fn set_double_value(&mut self, value: f64) {
        self.value = value;
    }

    pub fn set_float_value(&mut self, value: f32) {
        self.value = value as f64;
    }

    pub fn double_value(&self) -> f64 {
        self.value
    }

    pub fn float_value(&self) -> f32 {
        self.value as f32
    }
}

/// Numeric stepper control state (`NSStepper`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct StepperState {
    pub value: f64,
}

impl StepperState {
    pub fn set_double_value(&mut self, value: f64) {
        self.value = value;
    }

    pub fn set_float_value(&mut self, value: f32) {
        self.value = value as f64;
    }

    pub fn double_value(&self) -> f64 {
        self.value
    }

    pub fn float_value(&self) -> f32 {
        self.value as f32
    }
}

/// Button metadata (`NSButton`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ButtonState {
    pub image_name: String,
    pub tooltip: String,
    pub accessibility_label: String,
}

/// Window metadata mirroring the `NSWindow` owned by `NSWindowController`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncWindowState {
    pub nib_name: String,
    pub title: String,
    pub is_loaded: bool,
    pub is_visible: bool,
    pub is_key_window: bool,
    pub level: i64,
    pub full_screen_auxiliary: bool,
}

impl Default for SyncWindowState {
    fn default() -> Self {
        Self {
            nib_name: TRACK_SYNC_NIB_NAME.to_string(),
            title: String::new(),
            is_loaded: false,
            is_visible: false,
            is_key_window: false,
            level: 0,
            full_screen_auxiliary: false,
        }
    }
}

/// Backend interface abstracting `VLCPlayerController`, `VLCVideoOutputProvider`,
/// `VLCVideoFilterHelper`, and VLC core variable inheritance.
pub trait TrackSyncBackend {
    fn audio_delay(&self) -> VlcTick;
    fn set_audio_delay(&mut self, delay: VlcTick);

    fn subtitles_delay(&self) -> VlcTick;
    fn set_subtitles_delay(&mut self, delay: VlcTick);

    fn subtitles_fps(&self) -> f32;
    fn set_subtitles_fps(&mut self, fps: f32);

    fn subsdelay_mode(&self) -> SubsdelayMode;
    fn current_status_window_level(&self) -> i64;

    /// Applies `SUBSDELAY_CFG_FACTOR` across all active video output threads
    /// and returns the number of vouts updated.
    fn set_vouts_subsdelay_factor(&mut self, factor: f32) -> usize;

    /// Enables or disables a named video filter (`VLCVideoFilterHelper`).
    fn set_video_filter(&mut self, filter_name: &str, enabled: bool);
}

/// Self-contained in-memory representation of a video output thread's variables.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VoutVariables {
    pub vars: HashMap<String, VlcValue>,
}

/// In-memory `TrackSyncBackend` implementation suitable for headless control,
/// integration with other ported modules, and deterministic testing.
#[derive(Debug, Clone, PartialEq)]
pub struct InMemoryTrackSyncBackend {
    pub audio_delay: VlcTick,
    pub subtitles_delay: VlcTick,
    pub subtitles_fps: f32,
    pub subsdelay_mode: SubsdelayMode,
    pub status_window_level: i64,
    pub vouts: Vec<VoutVariables>,
    pub enabled_filters: HashSet<String>,
}

impl Default for InMemoryTrackSyncBackend {
    fn default() -> Self {
        Self {
            audio_delay: 0,
            subtitles_delay: 0,
            subtitles_fps: 1.0,
            subsdelay_mode: SubsdelayMode::Absolute,
            status_window_level: 0,
            vouts: Vec::new(),
            enabled_filters: HashSet::new(),
        }
    }
}

impl InMemoryTrackSyncBackend {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_vout(&mut self) -> usize {
        self.vouts.push(VoutVariables::default());
        self.vouts.len() - 1
    }

    pub fn is_filter_enabled(&self, filter_name: &str) -> bool {
        self.enabled_filters.contains(filter_name)
    }

    pub fn vout_factor(&self, index: usize) -> Option<f32> {
        self.vouts.get(index).and_then(|v| match v.vars.get(SUBSDELAY_CFG_FACTOR) {
            Some(VlcValue::Float(f)) => Some(*f),
            _ => None,
        })
    }
}

impl TrackSyncBackend for InMemoryTrackSyncBackend {
    fn audio_delay(&self) -> VlcTick {
        self.audio_delay
    }

    fn set_audio_delay(&mut self, delay: VlcTick) {
        self.audio_delay = delay;
    }

    fn subtitles_delay(&self) -> VlcTick {
        self.subtitles_delay
    }

    fn set_subtitles_delay(&mut self, delay: VlcTick) {
        self.subtitles_delay = delay;
    }

    fn subtitles_fps(&self) -> f32 {
        self.subtitles_fps
    }

    fn set_subtitles_fps(&mut self, fps: f32) {
        self.subtitles_fps = fps;
    }

    fn subsdelay_mode(&self) -> SubsdelayMode {
        self.subsdelay_mode
    }

    fn current_status_window_level(&self) -> i64 {
        self.status_window_level
    }

    fn set_vouts_subsdelay_factor(&mut self, factor: f32) -> usize {
        for vout in &mut self.vouts {
            vout.vars
                .insert(SUBSDELAY_CFG_FACTOR.to_string(), VlcValue::Float(factor));
        }
        self.vouts.len()
    }

    fn set_video_filter(&mut self, filter_name: &str, enabled: bool) {
        if enabled {
            self.enabled_filters.insert(filter_name.to_string());
        } else {
            self.enabled_filters.remove(filter_name);
        }
    }
}

/// Pure-Rust port of `VLCTrackSynchronizationWindowController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcTrackSynchronizationWindowController {
    pub window: SyncWindowState,
    pub observed_notifications: Vec<&'static str>,

    /* generic */
    pub reset_button: ButtonState,

    /* Audio / Video */
    pub av_label: String,
    pub av_advance_label: String,
    pub av_advance_text_field: NumericFieldState,
    pub av_stepper: StepperState,

    /* Subtitles / Video */
    pub sv_label: String,
    pub sv_advance_label: String,
    pub sv_advance_text_field: NumericFieldState,
    pub sv_advance_stepper: StepperState,
    pub sv_speed_label: String,
    pub sv_speed_text_field: NumericFieldState,
    pub sv_speed_stepper: StepperState,
    pub sv_dur_label: String,
    pub sv_dur_text_field: NumericFieldState,
    pub sv_dur_stepper: StepperState,
}

impl Default for VlcTrackSynchronizationWindowController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcTrackSynchronizationWindowController {
    /// Mirrors `- (id)init` (`[super initWithWindowNibName:@"SyncTracks"]`).
    pub fn new() -> Self {
        Self {
            window: SyncWindowState::default(),
            observed_notifications: Vec::new(),
            reset_button: ButtonState::default(),
            av_label: String::new(),
            av_advance_label: String::new(),
            av_advance_text_field: NumericFieldState::default(),
            av_stepper: StepperState::default(),
            sv_label: String::new(),
            sv_advance_label: String::new(),
            sv_advance_text_field: NumericFieldState::default(),
            sv_advance_stepper: StepperState::default(),
            sv_speed_label: String::new(),
            sv_speed_text_field: NumericFieldState::default(),
            sv_speed_stepper: StepperState::default(),
            sv_dur_label: String::new(),
            sv_dur_text_field: NumericFieldState::default(),
            sv_dur_stepper: StepperState::default(),
        }
    }

    /// Mirrors `- (void)dealloc` (`removeObserver:self`).
    pub fn teardown(&mut self) {
        self.observed_notifications.clear();
        self.window.is_visible = false;
        self.window.is_key_window = false;
    }

    /// Mirrors `- (void)windowDidLoad`.
    pub fn window_did_load<B: TrackSyncBackend>(&mut self, backend: &mut B) {
        self.observed_notifications = vec![
            VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED,
            VLC_PLAYER_AUDIO_DELAY_CHANGED,
            VLC_PLAYER_SUBTITLES_DELAY_CHANGED,
            VLC_PLAYER_SUBTITLES_FPS_CHANGED,
            VLC_WINDOW_SHOULD_UPDATE_LEVEL,
        ];

        self.window.title = "Track Synchronization".to_string();
        self.window.is_loaded = true;

        self.reset_button.image_name = "VLCResetTemplateImage".to_string();
        self.reset_button.tooltip = "Reset".to_string();
        self.reset_button.accessibility_label = "Reset".to_string();

        self.av_label = "Audio/Video".to_string();
        self.av_advance_label = "Audio track synchronization:".to_string();
        self.av_advance_text_field.format = "#,##0.000 s".to_string();
        self.av_advance_text_field.tooltip =
            "A positive value means that the audio is ahead of the video".to_string();

        self.sv_label = "Subtitles/Video".to_string();
        self.sv_advance_label = "Subtitle track synchronization:".to_string();
        self.sv_advance_text_field.format = "#,##0.000 s".to_string();
        self.sv_advance_text_field.tooltip =
            "A positive value means that the subtitles are ahead of the video".to_string();

        self.sv_speed_label = "Subtitle speed:".to_string();
        self.sv_speed_text_field.format = "#,##0.000 fps".to_string();

        self.sv_dur_label = "Subtitle duration factor:".to_string();

        let mode = backend.subsdelay_mode();
        self.sv_dur_text_field.format = mode.formatter_pattern();
        self.sv_dur_text_field.tooltip = mode.duration_tooltip().to_string();

        self.window.full_screen_auxiliary = true;

        self.reset_values(backend);
    }

    /// Mirrors `- (void)updateCocoaWindowLevel:(NSNotification *)aNotification`.
    pub fn update_cocoa_window_level(&mut self, level: i64) {
        if self.window.is_loaded && self.window.is_visible && self.window.level != level {
            self.window.level = level;
        }
    }

    /// Dispatches a received notification if the controller is currently observing it.
    pub fn handle_notification<B: TrackSyncBackend>(
        &mut self,
        notification: TrackSyncNotification,
        backend: &B,
    ) -> bool {
        if !self.observed_notifications.contains(&notification.name()) {
            return false;
        }
        match notification {
            TrackSyncNotification::CurrentMediaItemChanged
            | TrackSyncNotification::AudioDelayChanged
            | TrackSyncNotification::SubtitlesDelayChanged
            | TrackSyncNotification::SubtitlesFpsChanged => self.update_values(backend),
            TrackSyncNotification::WindowShouldUpdateLevel(level) => {
                self.update_cocoa_window_level(level);
            }
        }
        true
    }

    /// Mirrors `- (IBAction)toggleWindow:(id)sender`.
    pub fn toggle_window<B: TrackSyncBackend>(&mut self, backend: &B) {
        if self.window.is_visible {
            self.window.is_visible = false;
            self.window.is_key_window = false;
        } else {
            self.window.level = backend.current_status_window_level();
            self.window.is_visible = true;
            self.window.is_key_window = true;
            self.update_values(backend);
        }
    }

    /// Mirrors `- (IBAction)resetValues:(id)sender`.
    pub fn reset_values<B: TrackSyncBackend>(&mut self, backend: &mut B) {
        self.av_advance_text_field.set_float_value(0.0);
        self.sv_advance_text_field.set_float_value(0.0);
        self.sv_speed_text_field.set_float_value(1.0);
        self.sv_dur_text_field.set_float_value(0.0);

        self.av_stepper.set_float_value(0.0);
        self.sv_advance_stepper.set_float_value(0.0);
        self.sv_speed_stepper.set_float_value(1.0);
        self.sv_dur_stepper.set_float_value(0.0);

        backend.set_audio_delay(0);
        backend.set_subtitles_delay(0);
        backend.set_subtitles_fps(1.0);

        self.sv_duration_value_changed(TrackSyncSender::External, backend);
    }

    /// Mirrors `- (void)updateValues:(NSNotification *)aNotification`.
    pub fn update_values<B: TrackSyncBackend>(&mut self, backend: &B) {
        self.av_advance_text_field
            .set_double_value(secf_from_vlc_tick(backend.audio_delay()));
        self.sv_advance_text_field
            .set_double_value(secf_from_vlc_tick(backend.subtitles_delay()));
        self.sv_speed_text_field
            .set_float_value(backend.subtitles_fps());

        self.av_stepper
            .set_double_value(self.av_advance_text_field.double_value());
        self.sv_advance_stepper
            .set_double_value(self.sv_advance_text_field.double_value());
        self.sv_speed_stepper
            .set_double_value(self.sv_speed_text_field.double_value());
    }

    /// Mirrors `- (IBAction)avValueChanged:(id)sender`.
    pub fn av_value_changed<B: TrackSyncBackend>(
        &mut self,
        sender: TrackSyncSender,
        backend: &mut B,
    ) {
        if sender == TrackSyncSender::AvStepper {
            self.av_advance_text_field
                .set_double_value(self.av_stepper.double_value());
        } else {
            self.av_stepper
                .set_double_value(self.av_advance_text_field.double_value());
        }

        let delay = vlc_tick_from_sec_f64(self.av_advance_text_field.double_value());
        backend.set_audio_delay(delay);
    }

    /// Mirrors `- (IBAction)svAdvanceValueChanged:(id)sender`.
    pub fn sv_advance_value_changed<B: TrackSyncBackend>(
        &mut self,
        sender: TrackSyncSender,
        backend: &mut B,
    ) {
        if sender == TrackSyncSender::SvAdvanceStepper {
            self.sv_advance_text_field
                .set_double_value(self.sv_advance_stepper.double_value());
        } else {
            self.sv_advance_stepper
                .set_double_value(self.sv_advance_text_field.double_value());
        }

        let delay = vlc_tick_from_sec_f64(self.sv_advance_text_field.double_value());
        backend.set_subtitles_delay(delay);
    }

    /// Mirrors `- (IBAction)svSpeedValueChanged:(id)sender`.
    pub fn sv_speed_value_changed<B: TrackSyncBackend>(
        &mut self,
        sender: TrackSyncSender,
        backend: &mut B,
    ) {
        if sender == TrackSyncSender::SvSpeedStepper {
            self.sv_speed_text_field
                .set_float_value(self.sv_speed_stepper.float_value());
        } else {
            self.sv_speed_stepper
                .set_float_value(self.sv_speed_text_field.float_value());
        }

        backend.set_subtitles_fps(self.sv_speed_text_field.float_value());
    }

    /// Mirrors `- (IBAction)svDurationValueChanged:(id)sender`.
    pub fn sv_duration_value_changed<B: TrackSyncBackend>(
        &mut self,
        sender: TrackSyncSender,
        backend: &mut B,
    ) {
        if sender == TrackSyncSender::SvDurStepper {
            self.sv_dur_text_field
                .set_float_value(self.sv_dur_stepper.float_value());
        } else {
            self.sv_dur_stepper
                .set_float_value(self.sv_dur_text_field.float_value());
        }

        let factor = self.sv_dur_text_field.float_value();
        backend.set_vouts_subsdelay_factor(factor);
        backend.set_video_filter(SUBSDELAY_FILTER_NAME, factor > 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_seconds_round_trip_and_edge_cases() {
        assert_eq!(vlc_tick_from_sec_f64(0.0), 0);
        assert_eq!(vlc_tick_from_sec_f64(1.25), 1_250_000);
        assert_eq!(vlc_tick_from_sec_f64(-0.5), -500_000);
        assert!((secf_from_vlc_tick(1_250_000) - 1.25).abs() < 1e-9);
        assert_eq!(vlc_tick_from_sec_f64(f64::NAN), VLC_TICK_INVALID);
        assert_eq!(vlc_tick_from_sec_f64(f64::INFINITY), VLC_TICK_INVALID);
    }

    #[test]
    fn subsdelay_mode_formats_and_tooltips() {
        assert_eq!(SubsdelayMode::from_i64(0), SubsdelayMode::Absolute);
        assert_eq!(SubsdelayMode::from_i64(1), SubsdelayMode::RelativeSourceDelay);
        assert_eq!(
            SubsdelayMode::from_i64(2),
            SubsdelayMode::RelativeSourceContent
        );
        assert_eq!(SubsdelayMode::from_i64(99), SubsdelayMode::Absolute);

        assert_eq!(SubsdelayMode::Absolute.formatter_pattern(), "#,##0.000 s");
        assert_eq!(
            SubsdelayMode::RelativeSourceDelay.formatter_pattern(),
            "#,##0.000"
        );
        assert_eq!(
            SubsdelayMode::RelativeSourceContent.formatter_pattern(),
            "#,##0.000"
        );
    }

    #[test]
    fn window_load_reset_and_duration_filter_toggle() {
        let mut backend = InMemoryTrackSyncBackend::new();
        backend.subsdelay_mode = SubsdelayMode::RelativeSourceDelay;
        backend.audio_delay = vlc_tick_from_sec_f64(2.0);
        backend.subtitles_delay = vlc_tick_from_sec_f64(-1.0);
        backend.subtitles_fps = 25.0;
        let v0 = backend.add_vout();
        let v1 = backend.add_vout();

        let mut controller = VlcTrackSynchronizationWindowController::new();
        assert_eq!(controller.window.nib_name, TRACK_SYNC_NIB_NAME);

        controller.window_did_load(&mut backend);
        assert!(controller.window.is_loaded);
        assert!(controller.window.full_screen_auxiliary);
        assert_eq!(controller.window.title, "Track Synchronization");
        assert_eq!(controller.sv_dur_text_field.format, "#,##0.000");
        assert_eq!(backend.audio_delay(), 0);
        assert_eq!(backend.subtitles_delay(), 0);
        assert_eq!(backend.subtitles_fps(), 1.0);
        assert!(!backend.is_filter_enabled(SUBSDELAY_FILTER_NAME));
        assert_eq!(backend.vout_factor(v0), Some(0.0));
        assert_eq!(backend.vout_factor(v1), Some(0.0));

        controller.sv_dur_stepper.set_float_value(1.5);
        controller.sv_duration_value_changed(TrackSyncSender::SvDurStepper, &mut backend);
        assert_eq!(controller.sv_dur_text_field.float_value(), 1.5);
        assert_eq!(backend.vout_factor(v0), Some(1.5));
        assert_eq!(backend.vout_factor(v1), Some(1.5));
        assert!(backend.is_filter_enabled(SUBSDELAY_FILTER_NAME));

        controller.reset_values(&mut backend);
        assert_eq!(controller.sv_dur_text_field.float_value(), 0.0);
        assert!(!backend.is_filter_enabled(SUBSDELAY_FILTER_NAME));
    }

    #[test]
    fn bidirectional_sync_toggle_and_notifications() {
        let mut backend = InMemoryTrackSyncBackend::new();
        backend.status_window_level = 42;

        let mut controller = VlcTrackSynchronizationWindowController::new();
        controller.window_did_load(&mut backend);

        // Changing avStepper syncs text field and player audioDelay.
        controller.av_stepper.set_double_value(0.35);
        controller.av_value_changed(TrackSyncSender::AvStepper, &mut backend);
        assert!((controller.av_advance_text_field.double_value() - 0.35).abs() < 1e-9);
        assert_eq!(backend.audio_delay(), 350_000);

        // Changing svAdvanceTextField syncs stepper and player subtitlesDelay.
        controller.sv_advance_text_field.set_double_value(-0.75);
        controller.sv_advance_value_changed(TrackSyncSender::SvAdvanceTextField, &mut backend);
        assert!((controller.sv_advance_stepper.double_value() + 0.75).abs() < 1e-9);
        assert_eq!(backend.subtitles_delay(), -750_000);

        // Changing svSpeedStepper syncs text field and subtitlesFPS.
        controller.sv_speed_stepper.set_float_value(23.976);
        controller.sv_speed_value_changed(TrackSyncSender::SvSpeedStepper, &mut backend);
        assert!((controller.sv_speed_text_field.float_value() - 23.976).abs() < 1e-4);
        assert!((backend.subtitles_fps() - 23.976).abs() < 1e-4);

        // Window level notification ignored while hidden, applied when visible.
        assert!(controller.handle_notification(
            TrackSyncNotification::WindowShouldUpdateLevel(99),
            &backend,
        ));
        assert_eq!(controller.window.level, 0);

        controller.toggle_window(&backend);
        assert!(controller.window.is_visible);
        assert_eq!(controller.window.level, 42);

        controller.handle_notification(
            TrackSyncNotification::WindowShouldUpdateLevel(99),
            &backend,
        );
        assert_eq!(controller.window.level, 99);

        controller.toggle_window(&backend);
        assert!(!controller.window.is_visible);

        controller.teardown();
        assert!(!controller.handle_notification(
            TrackSyncNotification::AudioDelayChanged,
            &backend,
        ));
    }
}
