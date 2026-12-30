//! Pure-Rust port of `modules/gui/macosx/panels/VLCTimeSelectionPanelController.m`
//! (and its paired interface `VLCTimeSelectionPanelController.h`) from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/panels/VLCTimeSelectionPanelController.m`
//! - Copyright (C) 2015-2018 VideoLAN and authors
//! - Author: David Fuhrmann
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use std::fmt;

use crate::prelude::*;

/// Interface builder nib name used by `VLCTimeSelectionPanelController`.
pub const TIME_SELECTION_PANEL_NIB_NAME: &str = "TimeSelectionPanel";

/// AppKit `NSUpArrowFunctionKey` Unicode scalar (`0xF700`).
pub const NS_UP_ARROW_FUNCTION_KEY: char = '\u{F700}';

/// AppKit `NSDownArrowFunctionKey` Unicode scalar (`0xF701`).
pub const NS_DOWN_ARROW_FUNCTION_KEY: char = '\u{F701}';

/// Number of seconds in one minute.
pub const SECS_PER_MINUTE: i64 = 60;

/// Number of seconds in one hour.
pub const SECS_PER_HOUR: i64 = 3600;

/// Modal dialog return code mirroring `NSModalResponseOK` / `NSModalResponseCancel`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ModalResponse {
    Cancel = 0,
    Ok = 1,
}

/// Identifies one of the three numeric time input fields in the panel.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TimeField {
    Hours,
    Mins,
    Secs,
}

/// Identifies which button triggered `button_pressed`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PanelButton {
    Ok,
    Cancel,
    Other,
}

/// Keyboard event passed to `VLCTimeSelectionPanelController::handle_key_event`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct KeyEvent {
    pub characters: String,
}

impl KeyEvent {
    /// Creates a new key event carrying the given character string.
    pub fn new(characters: impl Into<String>) -> Self {
        Self {
            characters: characters.into(),
        }
    }
}

/// Localized labels populated by `window_did_load`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PanelLabels {
    pub cancel_button: String,
    pub ok_button: String,
    pub secs_label: String,
    pub mins_label: String,
    pub hours_label: String,
    pub go_to_label: String,
}

/// Completion callback invoked when the modal sheet finishes.
pub type TimeSelectionCompletionHandler = Box<dyn FnMut(ModalResponse, i64)>;

/// Controller for the macOS "Jump to Time" time selection panel (`VLCTimeSelectionPanelController`).
pub struct VLCTimeSelectionPanelController {
    pub window_nib_name: String,
    pub labels: PanelLabels,
    pub secs_value_field: String,
    pub mins_value_field: String,
    pub hours_value_field: String,
    pub jump_secs_value: i64,
    pub jump_mins_value: i64,
    pub jump_hours_value: i64,
    pub max_time: i64,
    pub slider_value: i64,
    pub focused_field: Option<TimeField>,
    pub sheet_open: bool,
    pub key_monitor_active: bool,
    pub last_modal_result: Option<(ModalResponse, i64)>,
    completion_handler: Option<TimeSelectionCompletionHandler>,
}

impl fmt::Debug for VLCTimeSelectionPanelController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VLCTimeSelectionPanelController")
            .field("window_nib_name", &self.window_nib_name)
            .field("labels", &self.labels)
            .field("secs_value_field", &self.secs_value_field)
            .field("mins_value_field", &self.mins_value_field)
            .field("hours_value_field", &self.hours_value_field)
            .field("jump_secs_value", &self.jump_secs_value)
            .field("jump_mins_value", &self.jump_mins_value)
            .field("jump_hours_value", &self.jump_hours_value)
            .field("max_time", &self.max_time)
            .field("slider_value", &self.slider_value)
            .field("focused_field", &self.focused_field)
            .field("sheet_open", &self.sheet_open)
            .field("key_monitor_active", &self.key_monitor_active)
            .field("last_modal_result", &self.last_modal_result)
            .field("has_completion_handler", &self.completion_handler.is_some())
            .finish()
    }
}

impl Default for VLCTimeSelectionPanelController {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCTimeSelectionPanelController {
    /// Initializes a controller configured with `TimeSelectionPanel`.
    pub fn new() -> Self {
        Self {
            window_nib_name: TIME_SELECTION_PANEL_NIB_NAME.to_owned(),
            labels: PanelLabels::default(),
            secs_value_field: "0".to_owned(),
            mins_value_field: "0".to_owned(),
            hours_value_field: "0".to_owned(),
            jump_secs_value: 0,
            jump_mins_value: 0,
            jump_hours_value: 0,
            max_time: VLC_TICK_INVALID,
            slider_value: 0,
            focused_field: None,
            sheet_open: false,
            key_monitor_active: false,
            last_modal_result: None,
            completion_handler: None,
        }
    }

    /// Populates localized control titles and labels (`windowDidLoad`).
    pub fn window_did_load(&mut self) {
        self.labels.cancel_button = "Cancel".to_owned();
        self.labels.ok_button = "OK".to_owned();
        self.labels.secs_label = "sec".to_owned();
        self.labels.mins_label = "min".to_owned();
        self.labels.hours_label = "hr".to_owned();
        self.labels.go_to_label = "Jump to Time".to_owned();
    }

    /// Handles live text changes in one of the numeric time fields (`controlTextDidChange:`).
    pub fn control_text_did_change(&mut self, sender: TimeField, string_value: &str) {
        self.set_field_string_value(sender, string_value);

        if string_value.contains(':') {
            self.apply_colon_separated_dimensions(string_value, sender);
            let total = self.jump_total_secs();
            self.set_jump_total_secs(total);
            return;
        }

        let parsed = parse_ns_integer(string_value);
        match sender {
            TimeField::Hours => self.jump_hours_value = parsed,
            TimeField::Mins => self.jump_mins_value = parsed,
            TimeField::Secs => self.jump_secs_value = parsed,
        }

        let total = self.jump_total_secs();
        self.set_jump_total_secs(total);
    }

    /// Splits a total second position into hours, minutes, and seconds, clamping to
    /// `[0, max_time]` when `max_time != VLC_TICK_INVALID` (`setJumpTotalSecs:`).
    pub fn set_jump_total_secs(&mut self, mut secs_pos: i64) {
        if self.max_time != VLC_TICK_INVALID {
            secs_pos = secs_pos.min(self.max_time).max(0);
        }

        let mut mins_pos = secs_pos / SECS_PER_MINUTE;
        secs_pos %= SECS_PER_MINUTE;
        let hours_pos = mins_pos / SECS_PER_MINUTE;
        mins_pos %= SECS_PER_MINUTE;

        self.jump_secs_value = secs_pos;
        self.jump_mins_value = mins_pos;
        self.jump_hours_value = hours_pos;

        self.secs_value_field = secs_pos.to_string();
        self.mins_value_field = mins_pos.to_string();
        self.hours_value_field = hours_pos.to_string();
        self.slider_value = self.jump_total_secs();
    }

    /// Returns the total time in seconds represented by hours, minutes, and seconds (`jumpTotalSecs`).
    pub fn jump_total_secs(&self) -> i64 {
        let mins_secs = self.jump_mins_value.saturating_mul(SECS_PER_MINUTE);
        let hours_secs = self.jump_hours_value.saturating_mul(SECS_PER_HOUR);
        self.jump_secs_value
            .saturating_add(mins_secs)
            .saturating_add(hours_secs)
    }

    /// Dismisses the panel sheet and invokes the completion handler (`buttonPressed:`).
    pub fn button_pressed(&mut self, sender: PanelButton) -> (ModalResponse, i64) {
        self.end_sheet();
        let time_in_sec = self.jump_total_secs();
        let response = match sender {
            PanelButton::Ok => ModalResponse::Ok,
            PanelButton::Cancel | PanelButton::Other => ModalResponse::Cancel,
        };

        self.last_modal_result = Some((response, time_in_sec));
        if let Some(mut handler) = self.completion_handler.take() {
            handler(response, time_in_sec);
        }
        (response, time_in_sec)
    }

    /// Begins presenting the panel as a modal sheet and installs the local key monitor
    /// (`runModalForWindow:completionHandler:`).
    pub fn run_modal_for_window(&mut self, handler: Option<TimeSelectionCompletionHandler>) {
        self.key_monitor_active = true;
        self.completion_handler = handler;
        self.sheet_open = true;
    }

    /// Ends the active sheet and removes the local key monitor if installed.
    pub fn end_sheet(&mut self) {
        self.sheet_open = false;
        self.key_monitor_active = false;
    }

    /// Intercepts `:` (advancing to the next field) and Up/Down arrows (stepping by the
    /// active field's unit in seconds). Returns `None` when consumed, or `Some(event)`
    /// when passed through (`handleKeyEvent:`).
    pub fn handle_key_event(&mut self, event: KeyEvent) -> Option<KeyEvent> {
        if event.characters.is_empty() {
            return Some(event);
        }

        if event.characters == ":" {
            if self.move_to_next_field() {
                return None;
            }
            return Some(event);
        }

        let Some(key) = event.characters.chars().next() else {
            return Some(event);
        };

        if key != NS_UP_ARROW_FUNCTION_KEY && key != NS_DOWN_ARROW_FUNCTION_KEY {
            return Some(event);
        }

        let time_difference = self.get_time_difference(self.focused_field);
        if time_difference == 0 {
            return Some(event);
        }

        let current = self.jump_total_secs();
        if key == NS_UP_ARROW_FUNCTION_KEY {
            self.set_jump_total_secs(current.saturating_add(time_difference));
        } else if key == NS_DOWN_ARROW_FUNCTION_KEY {
            self.set_jump_total_secs(current.saturating_sub(time_difference));
        }
        None
    }

    /// Returns the step in seconds corresponding to `text_field` (`getTimeDifference:`).
    pub fn get_time_difference(&self, text_field: Option<TimeField>) -> i64 {
        match text_field {
            Some(TimeField::Hours) => SECS_PER_HOUR,
            Some(TimeField::Mins) => SECS_PER_MINUTE,
            Some(TimeField::Secs) => 1,
            None => 0,
        }
    }

    /// Moves focus from Hours -> Mins -> Secs (`moveToNextField`).
    pub fn move_to_next_field(&mut self) -> bool {
        match self.focused_field {
            Some(TimeField::Hours) => {
                self.focused_field = Some(TimeField::Mins);
                true
            }
            Some(TimeField::Mins) => {
                self.focused_field = Some(TimeField::Secs);
                true
            }
            Some(TimeField::Secs) => true,
            None => false,
        }
    }

    /// Parses colon-separated `hh:mm:ss` / `mm:ss` dimensions starting at `field`
    /// (`applyColonSeparatedDimensions:startingAtField:`).
    pub fn apply_colon_separated_dimensions(&mut self, text: &str, field: TimeField) {
        let parts: Vec<&str> = text.split(':').collect();

        let current_field_secs = self.get_time_difference(Some(field));
        let starting_field: usize = match current_field_secs {
            SECS_PER_HOUR => 0,
            SECS_PER_MINUTE => 1,
            1 => 2,
            _ => return,
        };

        let count = parts.len().min(3 - starting_field);

        let mut new_position: i64 = 0;
        let mut time_difference = current_field_secs;
        for part in parts.iter().take(count) {
            let trimmed = part.trim();
            let val = parse_ns_integer(trimmed);
            new_position = new_position.saturating_add(time_difference.saturating_mul(val));
            time_difference /= SECS_PER_MINUTE;
        }

        self.set_jump_total_secs(new_position);
        let current_field_value = self.jump_total_secs() / current_field_secs;
        self.set_field_string_value(field, current_field_value.to_string());
    }

    /// Returns the string currently stored in the specified time field.
    pub fn field_string_value(&self, field: TimeField) -> &str {
        match field {
            TimeField::Hours => &self.hours_value_field,
            TimeField::Mins => &self.mins_value_field,
            TimeField::Secs => &self.secs_value_field,
        }
    }

    /// Updates the string stored in the specified time field.
    pub fn set_field_string_value(&mut self, field: TimeField, value: impl Into<String>) {
        let value = value.into();
        match field {
            TimeField::Hours => self.hours_value_field = value,
            TimeField::Mins => self.mins_value_field = value,
            TimeField::Secs => self.secs_value_field = value,
        }
    }

    /// Sets `max_time` from a `VlcTick` duration, preserving `VLC_TICK_INVALID`.
    pub fn set_max_time_tick(&mut self, max_tick: VlcTick) {
        self.max_time = if max_tick == VLC_TICK_INVALID {
            VLC_TICK_INVALID
        } else {
            sec_from_vlc_tick(max_tick)
        };
    }

    /// Returns the currently selected jump position as a `VlcTick`.
    pub fn jump_total_tick(&self) -> VlcTick {
        vlc_tick_from_sec(self.jump_total_secs())
    }
}

/// Parses an integer following Foundation's `-[NSString integerValue]` rules:
/// skips leading whitespace, reads an optional `+`/`-` sign and decimal digits,
/// stops at the first non-digit, returns `0` if no digits are present, and
/// saturates on `i64` overflow.
fn parse_ns_integer(s: &str) -> i64 {
    let trimmed = s.trim_start();
    if trimmed.is_empty() {
        return 0;
    }

    let mut chars = trimmed.chars().peekable();
    let negative = match chars.peek().copied() {
        Some('-') => {
            chars.next();
            true
        }
        Some('+') => {
            chars.next();
            false
        }
        _ => false,
    };

    let mut has_digits = false;
    let mut acc: i64 = 0;

    for ch in chars {
        let Some(digit) = ch.to_digit(10) else {
            break;
        };
        has_digits = true;
        let d = i64::from(digit);
        acc = if negative {
            acc.saturating_mul(10).saturating_sub(d)
        } else {
            acc.saturating_mul(10).saturating_add(d)
        };
    }

    if !has_digits {
        0
    } else {
        acc
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[test]
    fn test_window_did_load_and_total_secs_decomposition() {
        let mut ctrl = VLCTimeSelectionPanelController::new();
        assert_eq!(ctrl.window_nib_name, "TimeSelectionPanel");
        assert_eq!(ctrl.max_time, VLC_TICK_INVALID);

        ctrl.window_did_load();
        assert_eq!(ctrl.labels.cancel_button, "Cancel");
        assert_eq!(ctrl.labels.ok_button, "OK");
        assert_eq!(ctrl.labels.secs_label, "sec");
        assert_eq!(ctrl.labels.mins_label, "min");
        assert_eq!(ctrl.labels.hours_label, "hr");
        assert_eq!(ctrl.labels.go_to_label, "Jump to Time");

        ctrl.set_jump_total_secs(3665);
        assert_eq!(ctrl.jump_hours_value, 1);
        assert_eq!(ctrl.jump_mins_value, 1);
        assert_eq!(ctrl.jump_secs_value, 5);
        assert_eq!(ctrl.jump_total_secs(), 3665);
        assert_eq!(ctrl.jump_total_tick(), vlc_tick_from_sec(3665));

        ctrl.max_time = 120;
        ctrl.set_jump_total_secs(500);
        assert_eq!(ctrl.jump_total_secs(), 120);
        assert_eq!(ctrl.jump_mins_value, 2);
        assert_eq!(ctrl.jump_secs_value, 0);

        ctrl.set_jump_total_secs(-42);
        assert_eq!(ctrl.jump_total_secs(), 0);
    }

    #[test]
    fn test_colon_separated_dimensions_and_text_change() {
        let mut ctrl = VLCTimeSelectionPanelController::new();
        ctrl.control_text_did_change(TimeField::Hours, "1:02:03");
        assert_eq!(ctrl.jump_hours_value, 1);
        assert_eq!(ctrl.jump_mins_value, 2);
        assert_eq!(ctrl.jump_secs_value, 3);
        assert_eq!(ctrl.jump_total_secs(), 3723);

        ctrl.control_text_did_change(TimeField::Mins, "1:30");
        assert_eq!(ctrl.jump_hours_value, 0);
        assert_eq!(ctrl.jump_mins_value, 1);
        assert_eq!(ctrl.jump_secs_value, 30);
        assert_eq!(ctrl.jump_total_secs(), 90);

        // Changing secs preserves existing mins (1m + 125s = 185s -> 3m 5s).
        ctrl.control_text_did_change(TimeField::Secs, "125");
        assert_eq!(ctrl.jump_hours_value, 0);
        assert_eq!(ctrl.jump_mins_value, 3);
        assert_eq!(ctrl.jump_secs_value, 5);
        assert_eq!(ctrl.jump_total_secs(), 185);

        // From zeroed fields, 125 seconds normalizes to 2m 5s.
        ctrl.set_jump_total_secs(0);
        ctrl.control_text_did_change(TimeField::Secs, "125");
        assert_eq!(ctrl.jump_mins_value, 2);
        assert_eq!(ctrl.jump_secs_value, 5);
        assert_eq!(ctrl.jump_total_secs(), 125);
    }

    #[test]
    fn test_key_events_navigation_and_stepping() {
        let mut ctrl = VLCTimeSelectionPanelController::new();
        ctrl.focused_field = Some(TimeField::Hours);

        // Colon advances focus Hours -> Mins -> Secs -> Secs (consumed)
        assert_eq!(ctrl.handle_key_event(KeyEvent::new(":")), None);
        assert_eq!(ctrl.focused_field, Some(TimeField::Mins));
        assert_eq!(ctrl.handle_key_event(KeyEvent::new(":")), None);
        assert_eq!(ctrl.focused_field, Some(TimeField::Secs));
        assert_eq!(ctrl.handle_key_event(KeyEvent::new(":")), None);
        assert_eq!(ctrl.focused_field, Some(TimeField::Secs));

        // Up/Down arrows step by active field's unit
        ctrl.focused_field = Some(TimeField::Mins);
        assert_eq!(
            ctrl.handle_key_event(KeyEvent::new(NS_UP_ARROW_FUNCTION_KEY.to_string())),
            None
        );
        assert_eq!(ctrl.jump_total_secs(), 60);

        ctrl.focused_field = Some(TimeField::Secs);
        assert_eq!(
            ctrl.handle_key_event(KeyEvent::new(NS_DOWN_ARROW_FUNCTION_KEY.to_string())),
            None
        );
        assert_eq!(ctrl.jump_total_secs(), 59);

        // Unrelated or empty key events pass through
        let alpha = KeyEvent::new("a");
        assert_eq!(ctrl.handle_key_event(alpha.clone()), Some(alpha));
        let empty = KeyEvent::new("");
        assert_eq!(ctrl.handle_key_event(empty.clone()), Some(empty));
    }

    #[test]
    fn test_modal_sheet_and_completion_handler() {
        let mut ctrl = VLCTimeSelectionPanelController::new();
        ctrl.set_jump_total_secs(245);

        let captured = Arc::new(Mutex::new(None));
        let captured_clone = Arc::clone(&captured);

        ctrl.run_modal_for_window(Some(Box::new(move |resp, secs| {
            *captured_clone.lock().unwrap() = Some((resp, secs));
        })));
        assert!(ctrl.sheet_open);
        assert!(ctrl.key_monitor_active);

        let (resp, secs) = ctrl.button_pressed(PanelButton::Ok);
        assert_eq!(resp, ModalResponse::Ok);
        assert_eq!(secs, 245);
        assert!(!ctrl.sheet_open);
        assert!(!ctrl.key_monitor_active);
        assert_eq!(*captured.lock().unwrap(), Some((ModalResponse::Ok, 245)));
    }
}
