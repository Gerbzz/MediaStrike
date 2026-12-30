//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCSettingTextField.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCSettingTextField.h`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later
//!   version (GPL-2.0-or-later).

use crate::prelude::*;

/// Pure-Rust representation of `VLCSettingTextField` (`NSTextField` subclass)
/// from `modules/gui/macosx/views/VLCSettingTextField.h`.
///
/// Tracks an original setting string value and reports whether the current
/// text field value has diverged from that baseline.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcSettingTextField {
    setting_changed: bool,
    original_state_string: String,
    string_value: String,
    has_original_state: bool,
}

/// Upstream Objective-C symbol alias for [`VlcSettingTextField`].
pub type VLCSettingTextField = VlcSettingTextField;

impl VlcSettingTextField {
    /// Creates a new `VlcSettingTextField` with empty text and `setting_changed == false`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new `VlcSettingTextField` initialized with `original_state_string`.
    pub fn with_original_state(state_string: impl Into<String>) -> Self {
        let state = state_string.into();
        Self {
            setting_changed: false,
            original_state_string: state.clone(),
            string_value: state,
            has_original_state: true,
        }
    }

    /// Mirrors `@property (readonly) BOOL settingChanged;`.
    ///
    /// Returns `true` when the text value differs from `original_state_string`
    /// after text editing notifications.
    pub fn setting_changed(&self) -> bool {
        self.setting_changed
    }

    /// Mirrors `@property (readwrite, nonatomic, strong) NSString *originalStateString;` (getter).
    pub fn original_state_string(&self) -> &str {
        &self.original_state_string
    }

    /// Mirrors `@property (readwrite, nonatomic, strong) NSString *originalStateString;` (setter).
    ///
    /// If `state_string` matches the already-configured `original_state_string`,
    /// this is a no-op. Otherwise it stores the new baseline, clears
    /// `setting_changed`, and synchronizes `string_value` to `state_string`.
    pub fn set_original_state_string(&mut self, state_string: impl Into<String>) {
        let state = state_string.into();
        if self.has_original_state && state == self.original_state_string {
            return;
        }

        self.original_state_string = state.clone();
        self.has_original_state = true;
        self.setting_changed = false;
        self.string_value = state;
    }

    /// Returns the current text field value (`NSTextField.stringValue`).
    pub fn string_value(&self) -> &str {
        &self.string_value
    }

    /// Sets the current text field value (`NSTextField.stringValue`) directly.
    pub fn set_string_value(&mut self, value: impl Into<String>) {
        self.string_value = value.into();
    }

    /// Updates `setting_changed` when the field text changes (`textDidChange:`).
    pub fn text_did_change(&mut self) {
        self.setting_changed = self.string_value != self.original_state_string;
    }

    /// Convenience helper that updates `string_value` and triggers `text_did_change`.
    pub fn update_text(&mut self, value: impl Into<String>) {
        self.set_string_value(value);
        self.text_did_change();
    }

    /// Resets `string_value` back to `original_state_string` and clears `setting_changed`.
    pub fn reset(&mut self) {
        self.string_value = self.original_state_string.clone();
        self.setting_changed = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_and_with_original_state_defaults() {
        let empty = VlcSettingTextField::new();
        assert!(!empty.setting_changed());
        assert_eq!(empty.original_state_string(), "");
        assert_eq!(empty.string_value(), "");

        let field = VLCSettingTextField::with_original_state("1920x1080");
        assert!(!field.setting_changed());
        assert_eq!(field.original_state_string(), "1920x1080");
        assert_eq!(field.string_value(), "1920x1080");
    }

    #[test]
    fn text_did_change_tracks_divergence_and_restoration() {
        let mut field = VlcSettingTextField::with_original_state("default-device");
        assert!(!field.setting_changed());

        field.update_text("custom-device");
        assert!(field.setting_changed());
        assert_eq!(field.string_value(), "custom-device");
        assert_eq!(field.original_state_string(), "default-device");

        field.update_text("default-device");
        assert!(!field.setting_changed());
    }

    #[test]
    fn set_original_state_string_noop_when_unchanged_and_resets_when_changed() {
        let mut field = VlcSettingTextField::with_original_state("alpha");
        field.update_text("beta");
        assert!(field.setting_changed());

        // Setting the same original state string is a no-op.
        field.set_original_state_string("alpha");
        assert!(field.setting_changed());
        assert_eq!(field.string_value(), "beta");

        // Setting a new original state string resets setting_changed and string_value.
        field.set_original_state_string("gamma");
        assert!(!field.setting_changed());
        assert_eq!(field.original_state_string(), "gamma");
        assert_eq!(field.string_value(), "gamma");
    }

    #[test]
    fn first_original_state_assignment_initializes_even_if_empty() {
        let mut field = VlcSettingTextField::new();
        field.update_text("modified");
        assert!(field.setting_changed());

        field.set_original_state_string("");
        assert!(!field.setting_changed());
        assert_eq!(field.string_value(), "");

        field.update_text("modified-again");
        assert!(field.setting_changed());
        field.reset();
        assert!(!field.setting_changed());
        assert_eq!(field.string_value(), "");
    }
}
