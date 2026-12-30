//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/panels/VLCTimeSelectionPanelController.h`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/panels/VLCTimeSelectionPanelController.h`
//! - Copyright (C) 2015-2018 VideoLAN and authors
//! - Author: David Fuhrmann
//! - License: GPL-2.0-or-later (compatible with upstream VLC dual-licensing terms:
//!   LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Declares the pure-Rust state, UI outlet descriptors, modal response types,
//! completion callback contract, and controller interface for the macOS
//! "Jump to Time" (`VLCTimeSelectionPanelController`) panel.

use std::fmt;

use crate::prelude::*;

/// Modal result returned by the time selection panel (`NSModalResponseOK` /
/// `NSModalResponseCancel`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ModalResponse {
    /// User confirmed the jump time (`NSModalResponseOK`).
    Ok,
    /// User cancelled the dialog (`NSModalResponseCancel`).
    Cancel,
}

/// Action button identifier for `buttonPressed:(id)sender`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PanelButton {
    /// `okButton` outlet.
    Ok,
    /// `cancelButton` outlet.
    Cancel,
}

/// Numeric time-component field in the panel.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TimeField {
    /// `hoursValueField` (3600 seconds per unit).
    Hours,
    /// `minsValueField` (60 seconds per unit).
    Mins,
    /// `secsValueField` (1 second per unit).
    Secs,
}

impl TimeField {
    /// Number of seconds represented by one unit of this field.
    pub const fn seconds_per_unit(self) -> i64 {
        match self {
            Self::Hours => 3600,
            Self::Mins => 60,
            Self::Secs => 1,
        }
    }

    /// Next finer time field when navigating on `:` input, if any.
    pub const fn next_field(self) -> Option<Self> {
        match self {
            Self::Hours => Some(Self::Mins),
            Self::Mins => Some(Self::Secs),
            Self::Secs => None,
        }
    }
}

/// Pure-Rust representation of an `NSButton` outlet.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PanelButtonOutlet {
    pub title: String,
    pub enabled: bool,
}

impl Default for PanelButtonOutlet {
    fn default() -> Self {
        Self {
            title: String::new(),
            enabled: true,
        }
    }
}

/// Pure-Rust representation of an `NSTextField` label/value outlet.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PanelTextFieldOutlet {
    pub string_value: String,
    pub integer_value: i64,
}

/// Pure-Rust representation of an `NSSlider` outlet.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelSliderOutlet {
    pub min_value: f64,
    pub max_value: f64,
    pub double_value: f64,
}

impl Default for PanelSliderOutlet {
    fn default() -> Self {
        Self {
            min_value: 0.0,
            max_value: 0.0,
            double_value: 0.0,
        }
    }
}

/// Collection of UI outlets declared on `VLCTimeSelectionPanelController`.
#[derive(Debug, Clone, PartialEq)]
pub struct TimeSelectionPanelOutlets {
    pub cancel_button: PanelButtonOutlet,
    pub go_to_label: PanelTextFieldOutlet,
    pub ok_button: PanelButtonOutlet,
    pub secs_label: PanelTextFieldOutlet,
    pub mins_label: PanelTextFieldOutlet,
    pub hours_label: PanelTextFieldOutlet,
    pub secs_value_field: PanelTextFieldOutlet,
    pub mins_value_field: PanelTextFieldOutlet,
    pub hours_value_field: PanelTextFieldOutlet,
    pub slider: PanelSliderOutlet,
}

impl Default for TimeSelectionPanelOutlets {
    fn default() -> Self {
        Self {
            cancel_button: PanelButtonOutlet {
                title: "Cancel".to_string(),
                enabled: true,
            },
            go_to_label: PanelTextFieldOutlet {
                string_value: "Jump to Time".to_string(),
                integer_value: 0,
            },
            ok_button: PanelButtonOutlet {
                title: "OK".to_string(),
                enabled: true,
            },
            secs_label: PanelTextFieldOutlet {
                string_value: "sec".to_string(),
                integer_value: 0,
            },
            mins_label: PanelTextFieldOutlet {
                string_value: "min".to_string(),
                integer_value: 0,
            },
            hours_label: PanelTextFieldOutlet {
                string_value: "hr".to_string(),
                integer_value: 0,
            },
            secs_value_field: PanelTextFieldOutlet::default(),
            mins_value_field: PanelTextFieldOutlet::default(),
            hours_value_field: PanelTextFieldOutlet::default(),
            slider: PanelSliderOutlet::default(),
        }
    }
}

/// Completion handler invoked when the time selection panel finishes.
///
/// Mirrors `typedef void (^TimeSelectionCompletionHandler)(NSInteger returnCode, int64_t returnTime);`
/// where `return_time` is in seconds.
pub type TimeSelectionCompletionHandler = Box<dyn FnMut(ModalResponse, i64)>;

/// Public contract corresponding to `@interface VLCTimeSelectionPanelController`.
pub trait TimeSelectionPanelController {
    /// Returns the total jump time in seconds (`-(NSInteger)jumpTotalSecs`).
    fn jump_total_secs(&self) -> i64;

    /// Updates `jumpHoursValue`, `jumpMinsValue`, and `jumpSecsValue` from a
    /// total position in seconds (`-(void)setJumpTotalSecs:(NSInteger)secsPos`).
    fn set_jump_total_secs(&mut self, secs_pos: i64);

    /// Handles an `OK` or `Cancel` button press (`-(IBAction)buttonPressed:(id)sender`).
    fn button_pressed(&mut self, sender: PanelButton) -> (ModalResponse, i64);

    /// Presents the panel modally for `owner_window_id` and registers `handler`
    /// (`-(void)runModalForWindow:(NSWindow *)window completionHandler:(TimeSelectionCompletionHandler)handler`).
    fn run_modal_for_window(
        &mut self,
        owner_window_id: u64,
        handler: TimeSelectionCompletionHandler,
    );
}

/// Pure-Rust controller state and logic for `VLCTimeSelectionPanelController`.
pub struct VlcTimeSelectionPanelController {
    pub outlets: TimeSelectionPanelOutlets,
    pub jump_secs_value: i64,
    pub jump_mins_value: i64,
    pub jump_hours_value: i64,
    /// Maximum allowed time in seconds; `VLC_TICK_INVALID` (`0`) disables clamping.
    pub max_time: i64,
    active_owner_window_id: Option<u64>,
    is_modal_active: bool,
    completion_handler: Option<TimeSelectionCompletionHandler>,
}

impl Default for VlcTimeSelectionPanelController {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VlcTimeSelectionPanelController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcTimeSelectionPanelController")
            .field("outlets", &self.outlets)
            .field("jump_secs_value", &self.jump_secs_value)
            .field("jump_mins_value", &self.jump_mins_value)
            .field("jump_hours_value", &self.jump_hours_value)
            .field("max_time", &self.max_time)
            .field("active_owner_window_id", &self.active_owner_window_id)
            .field("is_modal_active", &self.is_modal_active)
            .field("has_completion_handler", &self.completion_handler.is_some())
            .finish()
    }
}

impl VlcTimeSelectionPanelController {
    /// Creates a new controller with default localized labels and zeroed time fields.
    pub fn new() -> Self {
        Self {
            outlets: TimeSelectionPanelOutlets::default(),
            jump_secs_value: 0,
            jump_mins_value: 0,
            jump_hours_value: 0,
            max_time: VLC_TICK_INVALID,
            active_owner_window_id: None,
            is_modal_active: false,
            completion_handler: None,
        }
    }

    /// Returns whether a modal session is currently active.
    pub fn is_modal_active(&self) -> bool {
        self.is_modal_active
    }

    /// Returns the owner window identifier for the active modal session, if any.
    pub fn active_owner_window_id(&self) -> Option<u64> {
        self.active_owner_window_id
    }

    /// Sets `max_time` in seconds and re-clamps the current jump position if needed.
    pub fn set_max_time(&mut self, max_time_secs: i64) {
        self.max_time = max_time_secs;
        let current = self.jump_total_secs();
        self.set_jump_total_secs(current);
    }

    /// Sets `max_time` from a `VlcTick` duration.
    pub fn set_max_tick(&mut self, max_tick: VlcTick) {
        if max_tick <= VLC_TICK_INVALID {
            self.max_time = VLC_TICK_INVALID;
        } else {
            self.set_max_time(sec_from_vlc_tick(max_tick));
        }
    }

    /// Returns the selected jump target as a `VlcTick`.
    pub fn jump_total_tick(&self) -> VlcTick {
        vlc_tick_from_sec(self.jump_total_secs())
    }

    /// Sets the jump position from a `VlcTick`.
    pub fn set_jump_total_tick(&mut self, tick: VlcTick) {
        if tick <= VLC_TICK_INVALID {
            self.set_jump_total_secs(0);
        } else {
            self.set_jump_total_secs(sec_from_vlc_tick(tick));
        }
    }

    /// Adjusts the total jump time by `delta_steps` units of `field`.
    pub fn step_field(&mut self, field: TimeField, delta_steps: i64) {
        let delta_secs = delta_steps.saturating_mul(field.seconds_per_unit());
        let next = self.jump_total_secs().saturating_add(delta_secs);
        self.set_jump_total_secs(next);
    }

    /// Parses colon-separated time components (e.g. `"1:23:45"` or `"12:30"`)
    /// starting at `starting_field` and updates the controller state.
    pub fn apply_colon_separated_dimensions(
        &mut self,
        text: &str,
        starting_field: TimeField,
    ) -> VlcResult<()> {
        let max_parts = match starting_field {
            TimeField::Hours => 3,
            TimeField::Mins => 2,
            TimeField::Secs => 1,
        };

        let mut new_position: i64 = 0;
        let mut unit_secs = starting_field.seconds_per_unit();

        for part in text.split(':').take(max_parts) {
            let trimmed = part.trim();
            let val: i64 = if trimmed.is_empty() {
                0
            } else {
                trimmed.parse::<i64>().map_err(|_| {
                    VlcError::InvalidArg(format!("invalid time component: {trimmed:?}"))
                })?
            };
            new_position = new_position.saturating_add(unit_secs.saturating_mul(val));
            unit_secs /= 60;
        }

        self.set_jump_total_secs(new_position);
        Ok(())
    }

    fn sync_outlets_from_properties(&mut self) {
        self.outlets.hours_value_field.integer_value = self.jump_hours_value;
        self.outlets.hours_value_field.string_value = self.jump_hours_value.to_string();

        self.outlets.mins_value_field.integer_value = self.jump_mins_value;
        self.outlets.mins_value_field.string_value = self.jump_mins_value.to_string();

        self.outlets.secs_value_field.integer_value = self.jump_secs_value;
        self.outlets.secs_value_field.string_value = self.jump_secs_value.to_string();

        let total = self.jump_total_secs();
        self.outlets.slider.min_value = 0.0;
        if self.max_time != VLC_TICK_INVALID {
            self.outlets.slider.max_value = self.max_time.max(0) as f64;
        }
        self.outlets.slider.double_value = total as f64;
    }
}

impl TimeSelectionPanelController for VlcTimeSelectionPanelController {
    fn jump_total_secs(&self) -> i64 {
        self.jump_secs_value
            .saturating_add(self.jump_mins_value.saturating_mul(60))
            .saturating_add(self.jump_hours_value.saturating_mul(3600))
    }

    fn set_jump_total_secs(&mut self, mut secs_pos: i64) {
        if self.max_time != VLC_TICK_INVALID {
            secs_pos = secs_pos.min(self.max_time).max(0);
        }

        let mut mins_pos = secs_pos / 60;
        secs_pos %= 60;
        let hours_pos = mins_pos / 60;
        mins_pos %= 60;

        self.jump_secs_value = secs_pos;
        self.jump_mins_value = mins_pos;
        self.jump_hours_value = hours_pos;
        self.sync_outlets_from_properties();
    }

    fn button_pressed(&mut self, sender: PanelButton) -> (ModalResponse, i64) {
        self.is_modal_active = false;
        self.active_owner_window_id = None;

        let response = match sender {
            PanelButton::Ok => ModalResponse::Ok,
            PanelButton::Cancel => ModalResponse::Cancel,
        };
        let time_in_sec = self.jump_total_secs();

        if let Some(mut handler) = self.completion_handler.take() {
            handler(response, time_in_sec);
        }

        (response, time_in_sec)
    }

    fn run_modal_for_window(
        &mut self,
        owner_window_id: u64,
        handler: TimeSelectionCompletionHandler,
    ) {
        self.active_owner_window_id = Some(owner_window_id);
        self.is_modal_active = true;
        self.completion_handler = Some(handler);
        self.sync_outlets_from_properties();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn decompose_and_recompose_total_seconds() {
        let mut ctrl = VlcTimeSelectionPanelController::new();
        ctrl.set_jump_total_secs(3725);
        assert_eq!(ctrl.jump_hours_value, 1);
        assert_eq!(ctrl.jump_mins_value, 2);
        assert_eq!(ctrl.jump_secs_value, 5);
        assert_eq!(ctrl.jump_total_secs(), 3725);
        assert_eq!(ctrl.jump_total_tick(), vlc_tick_from_sec(3725));
        assert_eq!(ctrl.outlets.hours_value_field.string_value, "1");
        assert_eq!(ctrl.outlets.mins_value_field.string_value, "2");
        assert_eq!(ctrl.outlets.secs_value_field.string_value, "5");
    }

    #[test]
    fn max_time_clamps_bounds() {
        let mut ctrl = VlcTimeSelectionPanelController::new();
        ctrl.set_max_time(120);
        ctrl.set_jump_total_secs(500);
        assert_eq!(ctrl.jump_total_secs(), 120);
        assert_eq!(ctrl.jump_mins_value, 2);
        assert_eq!(ctrl.jump_secs_value, 0);

        ctrl.set_jump_total_secs(-42);
        assert_eq!(ctrl.jump_total_secs(), 0);
    }

    #[test]
    fn modal_completion_handler_invoked_with_response_and_time() {
        let mut ctrl = VlcTimeSelectionPanelController::new();
        ctrl.set_jump_total_secs(95);

        let recorded = Arc::new(Mutex::new(None));
        let recorded_clone = Arc::clone(&recorded);

        ctrl.run_modal_for_window(
            42,
            Box::new(move |code, secs| {
                if let Ok(mut slot) = recorded_clone.lock() {
                    *slot = Some((code, secs));
                }
            }),
        );
        assert!(ctrl.is_modal_active());
        assert_eq!(ctrl.active_owner_window_id(), Some(42));

        let (resp, secs) = ctrl.button_pressed(PanelButton::Ok);
        assert_eq!(resp, ModalResponse::Ok);
        assert_eq!(secs, 95);
        assert!(!ctrl.is_modal_active());
        assert_eq!(ctrl.active_owner_window_id(), None);
        assert_eq!(*recorded.lock().unwrap(), Some((ModalResponse::Ok, 95)));
    }

    #[test]
    fn colon_separated_parsing_and_step_field() {
        let mut ctrl = VlcTimeSelectionPanelController::new();
        ctrl.apply_colon_separated_dimensions("1:05:09", TimeField::Hours)
            .unwrap();
        assert_eq!(ctrl.jump_total_secs(), 3909);

        ctrl.step_field(TimeField::Mins, 2);
        assert_eq!(ctrl.jump_total_secs(), 4029);

        let err = ctrl.apply_colon_separated_dimensions("1:xx", TimeField::Mins);
        assert!(err.is_err());
    }
}
