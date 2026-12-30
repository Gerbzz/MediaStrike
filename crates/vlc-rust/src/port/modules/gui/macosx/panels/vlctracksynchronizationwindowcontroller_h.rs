//! Pure-Rust port of `modules/gui/macosx/panels/VLCTrackSynchronizationWindowController.h`.
//!
//! Upstream source: `videolan/vlc` — `modules/gui/macosx/panels/VLCTrackSynchronizationWindowController.h`
//! Copyright (C) 2011-2012 VLC authors and VideoLAN
//! Copyright (C) 2011-2019 Felix Paul Kühne
//! Licensed under GPL-2.0-or-later / LGPL-2.1-or-later provenance.

use crate::prelude::*;

/// Default Audio/Video synchronization advance offset in seconds.
pub const DEFAULT_AV_ADVANCE_SEC: f64 = 0.0;
/// Default Subtitles/Video synchronization advance offset in seconds.
pub const DEFAULT_SV_ADVANCE_SEC: f64 = 0.0;
/// Default Subtitles/Video speed factor (`1.0` = nominal speed).
pub const DEFAULT_SV_SPEED_FACTOR: f64 = 1.0;
/// Default Subtitles/Video duration factor (`0.0` = disabled/default duration).
pub const DEFAULT_SV_DURATION_FACTOR: f64 = 0.0;

/// Minimum allowed track advance offset in seconds.
pub const MIN_TRACK_ADVANCE_SEC: f64 = -600.0;
/// Maximum allowed track advance offset in seconds.
pub const MAX_TRACK_ADVANCE_SEC: f64 = 600.0;
/// Default stepper increment for track advance offsets (seconds).
pub const TRACK_ADVANCE_STEP_SEC: f64 = 0.1;

/// Minimum allowed subtitle speed factor.
pub const MIN_SV_SPEED_FACTOR: f64 = 0.1;
/// Maximum allowed subtitle speed factor.
pub const MAX_SV_SPEED_FACTOR: f64 = 100.0;
/// Default stepper increment for subtitle speed factor.
pub const SV_SPEED_STEP: f64 = 0.1;

/// Minimum allowed subtitle duration factor.
pub const MIN_SV_DURATION_FACTOR: f64 = 0.0;
/// Maximum allowed subtitle duration factor.
pub const MAX_SV_DURATION_FACTOR: f64 = 60.0;
/// Default stepper increment for subtitle duration factor.
pub const SV_DURATION_STEP: f64 = 0.1;

/// Pure-Rust representation of an `NSButton` outlet (`@property (readwrite, weak) IBOutlet NSButton *`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsButtonOutlet {
    pub title: String,
    pub enabled: bool,
    pub activations: u64,
}

impl NsButtonOutlet {
    /// Creates a new enabled button outlet with the given title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            enabled: true,
            activations: 0,
        }
    }
}

impl Default for NsButtonOutlet {
    fn default() -> Self {
        Self::new("")
    }
}

/// Pure-Rust representation of an `NSTextField` outlet (`@property (readwrite, weak) IBOutlet NSTextField *`).
#[derive(Debug, Clone, PartialEq)]
pub struct NsTextFieldOutlet {
    pub string_value: String,
    pub double_value: f64,
    pub enabled: bool,
    pub editable: bool,
}

impl NsTextFieldOutlet {
    /// Creates a label-style non-editable `NSTextField` outlet.
    pub fn label(text: impl Into<String>) -> Self {
        Self {
            string_value: text.into(),
            double_value: 0.0,
            enabled: true,
            editable: false,
        }
    }

    /// Creates an editable numeric `NSTextField` outlet initialized to `value`.
    pub fn numeric(value: f64) -> Self {
        Self {
            string_value: format!("{value:.3}"),
            double_value: value,
            enabled: true,
            editable: true,
        }
    }

    /// Updates both the numeric value and formatted text representation.
    pub fn set_numeric_value(&mut self, value: f64) {
        self.double_value = value;
        self.string_value = format!("{value:.3}");
    }
}

impl Default for NsTextFieldOutlet {
    fn default() -> Self {
        Self::label("")
    }
}

/// Pure-Rust representation of an `NSStepper` outlet (`@property (readwrite, weak) IBOutlet NSStepper *`).
#[derive(Debug, Clone, PartialEq)]
pub struct NsStepperOutlet {
    pub double_value: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub increment: f64,
    pub enabled: bool,
}

impl NsStepperOutlet {
    /// Creates a bounded `NSStepper` outlet.
    pub fn new(double_value: f64, min_value: f64, max_value: f64, increment: f64) -> Self {
        let mut stepper = Self {
            double_value,
            min_value,
            max_value,
            increment,
            enabled: true,
        };
        stepper.double_value = stepper.clamp(double_value);
        stepper
    }

    /// Clamps `value` to `[self.min_value, self.max_value]`.
    pub fn clamp(&self, value: f64) -> f64 {
        value.clamp(self.min_value, self.max_value)
    }

    /// Steps the stepper value by `steps * self.increment`, clamped to valid bounds.
    pub fn step_by(&mut self, steps: i32) -> f64 {
        let next = self.double_value + (steps as f64) * self.increment;
        self.double_value = self.clamp(next);
        self.double_value
    }
}

impl Default for NsStepperOutlet {
    fn default() -> Self {
        Self::new(0.0, MIN_TRACK_ADVANCE_SEC, MAX_TRACK_ADVANCE_SEC, TRACK_ADVANCE_STEP_SEC)
    }
}

/// Identifies the UI sender passed to an `IBAction` (`(id)sender`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TrackSyncSender {
    /// Triggered by a button (e.g., `resetButton` or menu item).
    Button,
    /// Triggered by editing an `NSTextField`.
    TextField,
    /// Triggered by clicking an `NSStepper`.
    Stepper,
    /// Triggered programmatically.
    #[default]
    Programmatic,
}

/// Mirrors all `IBOutlet` properties declared on `VLCTrackSynchronizationWindowController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcTrackSynchronizationOutlets {
    /* generic */
    pub reset_button: NsButtonOutlet,

    /* Audio / Video */
    pub av_label: NsTextFieldOutlet,
    pub av_advance_label: NsTextFieldOutlet,
    pub av_advance_text_field: NsTextFieldOutlet,
    pub av_stepper: NsStepperOutlet,

    /* Subtitles / Video */
    pub sv_label: NsTextFieldOutlet,
    pub sv_advance_label: NsTextFieldOutlet,
    pub sv_advance_text_field: NsTextFieldOutlet,
    pub sv_advance_stepper: NsStepperOutlet,
    pub sv_speed_label: NsTextFieldOutlet,
    pub sv_speed_text_field: NsTextFieldOutlet,
    pub sv_speed_stepper: NsStepperOutlet,
    pub sv_dur_label: NsTextFieldOutlet,
    pub sv_dur_text_field: NsTextFieldOutlet,
    pub sv_dur_stepper: NsStepperOutlet,
}

impl Default for VlcTrackSynchronizationOutlets {
    fn default() -> Self {
        Self {
            reset_button: NsButtonOutlet::new("Reset"),
            av_label: NsTextFieldOutlet::label("Audio / Video"),
            av_advance_label: NsTextFieldOutlet::label("Audio track synchronization:"),
            av_advance_text_field: NsTextFieldOutlet::numeric(DEFAULT_AV_ADVANCE_SEC),
            av_stepper: NsStepperOutlet::new(
                DEFAULT_AV_ADVANCE_SEC,
                MIN_TRACK_ADVANCE_SEC,
                MAX_TRACK_ADVANCE_SEC,
                TRACK_ADVANCE_STEP_SEC,
            ),
            sv_label: NsTextFieldOutlet::label("Subtitles / Video"),
            sv_advance_label: NsTextFieldOutlet::label("Subtitle track synchronization:"),
            sv_advance_text_field: NsTextFieldOutlet::numeric(DEFAULT_SV_ADVANCE_SEC),
            sv_advance_stepper: NsStepperOutlet::new(
                DEFAULT_SV_ADVANCE_SEC,
                MIN_TRACK_ADVANCE_SEC,
                MAX_TRACK_ADVANCE_SEC,
                TRACK_ADVANCE_STEP_SEC,
            ),
            sv_speed_label: NsTextFieldOutlet::label("Subtitle speed:"),
            sv_speed_text_field: NsTextFieldOutlet::numeric(DEFAULT_SV_SPEED_FACTOR),
            sv_speed_stepper: NsStepperOutlet::new(
                DEFAULT_SV_SPEED_FACTOR,
                MIN_SV_SPEED_FACTOR,
                MAX_SV_SPEED_FACTOR,
                SV_SPEED_STEP,
            ),
            sv_dur_label: NsTextFieldOutlet::label("Subtitle duration factor:"),
            sv_dur_text_field: NsTextFieldOutlet::numeric(DEFAULT_SV_DURATION_FACTOR),
            sv_dur_stepper: NsStepperOutlet::new(
                DEFAULT_SV_DURATION_FACTOR,
                MIN_SV_DURATION_FACTOR,
                MAX_SV_DURATION_FACTOR,
                SV_DURATION_STEP,
            ),
        }
    }
}

/// Synchronization model state managed by `VLCTrackSynchronizationWindowController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcTrackSynchronizationState {
    pub window_visible: bool,
    pub av_advance_sec: f64,
    pub sv_advance_sec: f64,
    pub sv_speed_factor: f64,
    pub sv_duration_factor: f64,
}

impl Default for VlcTrackSynchronizationState {
    fn default() -> Self {
        Self {
            window_visible: false,
            av_advance_sec: DEFAULT_AV_ADVANCE_SEC,
            sv_advance_sec: DEFAULT_SV_ADVANCE_SEC,
            sv_speed_factor: DEFAULT_SV_SPEED_FACTOR,
            sv_duration_factor: DEFAULT_SV_DURATION_FACTOR,
        }
    }
}

impl VlcTrackSynchronizationState {
    /// Converts `av_advance_sec` into a VLC microsecond tick offset (`VlcTick`).
    pub fn av_advance_ticks(&self) -> VlcTick {
        seconds_to_vlc_tick(self.av_advance_sec)
    }

    /// Converts `sv_advance_sec` into a VLC microsecond tick offset (`VlcTick`).
    pub fn sv_advance_ticks(&self) -> VlcTick {
        seconds_to_vlc_tick(self.sv_advance_sec)
    }

    /// Resets all track synchronization values back to defaults while preserving window visibility.
    pub fn reset_defaults(&mut self) {
        self.av_advance_sec = DEFAULT_AV_ADVANCE_SEC;
        self.sv_advance_sec = DEFAULT_SV_ADVANCE_SEC;
        self.sv_speed_factor = DEFAULT_SV_SPEED_FACTOR;
        self.sv_duration_factor = DEFAULT_SV_DURATION_FACTOR;
    }
}

/// Converts a floating-point second offset into `VlcTick` microseconds.
pub fn seconds_to_vlc_tick(seconds: f64) -> VlcTick {
    if !seconds.is_finite() {
        return VLC_TICK_INVALID;
    }
    let scaled = seconds * (CLOCK_FREQ as f64);
    if scaled >= (i64::MAX as f64) {
        i64::MAX
    } else if scaled <= (i64::MIN as f64) {
        i64::MIN
    } else {
        scaled.round() as VlcTick
    }
}

/// Action contract matching the `IBAction` methods of `VLCTrackSynchronizationWindowController`.
pub trait VlcTrackSynchronizationActions {
    /// `- (IBAction)toggleWindow:(id)sender;`
    fn toggle_window(&mut self, sender: TrackSyncSender) -> VlcResult<bool>;

    /// `- (IBAction)resetValues:(id)sender;`
    fn reset_values(&mut self, sender: TrackSyncSender) -> VlcResult<()>;

    /// `- (IBAction)avValueChanged:(id)sender;`
    fn av_value_changed(&mut self, sender: TrackSyncSender) -> VlcResult<VlcTick>;

    /// `- (IBAction)svAdvanceValueChanged:(id)sender;`
    fn sv_advance_value_changed(&mut self, sender: TrackSyncSender) -> VlcResult<VlcTick>;

    /// `- (IBAction)svSpeedValueChanged:(id)sender;`
    fn sv_speed_value_changed(&mut self, sender: TrackSyncSender) -> VlcResult<f64>;

    /// `- (IBAction)svDurationValueChanged:(id)sender;`
    fn sv_duration_value_changed(&mut self, sender: TrackSyncSender) -> VlcResult<f64>;
}

/// Pure-Rust equivalent of `VLCTrackSynchronizationWindowController : NSWindowController`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcTrackSynchronizationWindowController {
    pub outlets: VlcTrackSynchronizationOutlets,
    pub state: VlcTrackSynchronizationState,
}

impl VlcTrackSynchronizationWindowController {
    /// Creates a new controller with default outlet bindings and synchronization state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Synchronizes all outlet fields and steppers from `self.state`.
    pub fn sync_outlets_from_state(&mut self) {
        sync_pair(
            &mut self.outlets.av_advance_text_field,
            &mut self.outlets.av_stepper,
            self.state.av_advance_sec,
        );
        sync_pair(
            &mut self.outlets.sv_advance_text_field,
            &mut self.outlets.sv_advance_stepper,
            self.state.sv_advance_sec,
        );
        sync_pair(
            &mut self.outlets.sv_speed_text_field,
            &mut self.outlets.sv_speed_stepper,
            self.state.sv_speed_factor,
        );
        sync_pair(
            &mut self.outlets.sv_dur_text_field,
            &mut self.outlets.sv_dur_stepper,
            self.state.sv_duration_factor,
        );
    }

    /// Returns whether the panel window is currently visible.
    pub fn is_window_visible(&self) -> bool {
        self.state.window_visible
    }
}

impl VlcTrackSynchronizationActions for VlcTrackSynchronizationWindowController {
    fn toggle_window(&mut self, _sender: TrackSyncSender) -> VlcResult<bool> {
        self.state.window_visible = !self.state.window_visible;
        if self.state.window_visible {
            self.sync_outlets_from_state();
        }
        Ok(self.state.window_visible)
    }

    fn reset_values(&mut self, sender: TrackSyncSender) -> VlcResult<()> {
        if sender == TrackSyncSender::Button {
            self.outlets.reset_button.activations =
                self.outlets.reset_button.activations.saturating_add(1);
        }
        self.state.reset_defaults();
        self.sync_outlets_from_state();
        Ok(())
    }

    fn av_value_changed(&mut self, sender: TrackSyncSender) -> VlcResult<VlcTick> {
        let clamped = resolve_and_sync_pair(
            &mut self.outlets.av_advance_text_field,
            &mut self.outlets.av_stepper,
            self.state.av_advance_sec,
            sender,
        )?;
        self.state.av_advance_sec = clamped;
        Ok(self.state.av_advance_ticks())
    }

    fn sv_advance_value_changed(&mut self, sender: TrackSyncSender) -> VlcResult<VlcTick> {
        let clamped = resolve_and_sync_pair(
            &mut self.outlets.sv_advance_text_field,
            &mut self.outlets.sv_advance_stepper,
            self.state.sv_advance_sec,
            sender,
        )?;
        self.state.sv_advance_sec = clamped;
        Ok(self.state.sv_advance_ticks())
    }

    fn sv_speed_value_changed(&mut self, sender: TrackSyncSender) -> VlcResult<f64> {
        let clamped = resolve_and_sync_pair(
            &mut self.outlets.sv_speed_text_field,
            &mut self.outlets.sv_speed_stepper,
            self.state.sv_speed_factor,
            sender,
        )?;
        self.state.sv_speed_factor = clamped;
        Ok(clamped)
    }

    fn sv_duration_value_changed(&mut self, sender: TrackSyncSender) -> VlcResult<f64> {
        let clamped = resolve_and_sync_pair(
            &mut self.outlets.sv_dur_text_field,
            &mut self.outlets.sv_dur_stepper,
            self.state.sv_duration_factor,
            sender,
        )?;
        self.state.sv_duration_factor = clamped;
        Ok(clamped)
    }
}

fn sync_pair(text_field: &mut NsTextFieldOutlet, stepper: &mut NsStepperOutlet, value: f64) -> f64 {
    let clamped = stepper.clamp(value);
    stepper.double_value = clamped;
    text_field.set_numeric_value(clamped);
    clamped
}

fn resolve_and_sync_pair(
    text_field: &mut NsTextFieldOutlet,
    stepper: &mut NsStepperOutlet,
    state_value: f64,
    sender: TrackSyncSender,
) -> VlcResult<f64> {
    let raw = match sender {
        TrackSyncSender::Stepper => stepper.double_value,
        TrackSyncSender::TextField => {
            if text_field.double_value.is_finite() {
                text_field.double_value
            } else {
                text_field
                    .string_value
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| VlcError::InvalidArg("non-numeric track sync field".to_owned()))?
            }
        }
        TrackSyncSender::Button | TrackSyncSender::Programmatic => state_value,
    };

    if !raw.is_finite() {
        return Err(VlcError::InvalidArg(
            "track synchronization value must be finite".to_owned(),
        ));
    }

    Ok(sync_pair(text_field, stepper, raw))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_outlets_and_toggle_window() {
        let mut controller = VlcTrackSynchronizationWindowController::new();
        assert!(!controller.is_window_visible());
        assert_eq!(controller.outlets.reset_button.title, "Reset");
        assert_eq!(controller.outlets.sv_speed_stepper.double_value, 1.0);

        assert!(controller.toggle_window(TrackSyncSender::Programmatic).unwrap());
        assert!(controller.is_window_visible());
        assert!(!controller.toggle_window(TrackSyncSender::Programmatic).unwrap());
        assert!(!controller.is_window_visible());
    }

    #[test]
    fn av_and_sv_advance_updates_sync_ticks_and_clamps() {
        let mut controller = VlcTrackSynchronizationWindowController::new();
        controller.outlets.av_stepper.step_by(5);
        let av_ticks = controller.av_value_changed(TrackSyncSender::Stepper).unwrap();
        assert_eq!(av_ticks, 500_000);
        assert_eq!(controller.outlets.av_advance_text_field.string_value, "0.500");

        controller.outlets.sv_advance_text_field.double_value = -1000.0;
        let sv_ticks = controller
            .sv_advance_value_changed(TrackSyncSender::TextField)
            .unwrap();
        assert_eq!(sv_ticks, vlc_tick_from_sec(-600));
        assert_eq!(controller.outlets.sv_advance_stepper.double_value, -600.0);
    }

    #[test]
    fn speed_duration_and_reset_values() {
        let mut controller = VlcTrackSynchronizationWindowController::new();
        controller.outlets.sv_speed_text_field.double_value = 2.5;
        let speed = controller
            .sv_speed_value_changed(TrackSyncSender::TextField)
            .unwrap();
        assert!((speed - 2.5).abs() < f64::EPSILON);

        controller.outlets.sv_dur_stepper.step_by(12);
        let dur = controller
            .sv_duration_value_changed(TrackSyncSender::Stepper)
            .unwrap();
        assert!((dur - 1.2).abs() < 1e-9);

        controller.reset_values(TrackSyncSender::Button).unwrap();
        assert_eq!(controller.outlets.reset_button.activations, 1);
        assert_eq!(controller.state.av_advance_sec, 0.0);
        assert_eq!(controller.state.sv_advance_sec, 0.0);
        assert_eq!(controller.state.sv_speed_factor, 1.0);
        assert_eq!(controller.state.sv_duration_factor, 0.0);
        assert_eq!(controller.outlets.sv_speed_text_field.string_value, "1.000");
    }

    #[test]
    fn rejects_non_finite_input() {
        let mut controller = VlcTrackSynchronizationWindowController::new();
        controller.outlets.av_advance_text_field.double_value = f64::NAN;
        controller.outlets.av_advance_text_field.string_value = "NaN".to_owned();
        let err = controller.av_value_changed(TrackSyncSender::TextField).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
