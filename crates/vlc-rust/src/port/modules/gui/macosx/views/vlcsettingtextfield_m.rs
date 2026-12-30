//! Pure-Rust port of `modules/gui/macosx/views/VLCSettingTextField.m` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCSettingTextField.m` (interface in `VLCSettingTextField.h`)
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later
//!
//! Models an `NSTextField` subclass that tracks whether its current text value
//! differs from an original baseline setting string (`originalStateString`).

use crate::prelude::*;

/// Lightweight pure-Rust representation of Cocoa's `NSNotification` passed to
/// `-[VLCSettingTextField textDidChange:]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcTextNotification {
    /// Notification name (e.g., `"NSControlTextDidChangeNotification"`).
    pub name: String,
    /// Optional notification `userInfo` key-value metadata.
    pub user_info: VlcMeta,
}

impl Default for VlcTextNotification {
    fn default() -> Self {
        Self {
            name: "NSControlTextDidChangeNotification".to_owned(),
            user_info: VlcMeta::new(),
        }
    }
}

impl VlcTextNotification {
    /// Creates a notification with the given name and empty metadata.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            user_info: VlcMeta::new(),
        }
    }

    /// Creates a notification with the given name and `userInfo` metadata.
    pub fn with_user_info(name: impl Into<String>, user_info: VlcMeta) -> Self {
        Self {
            name: name.into(),
            user_info,
        }
    }
}

/// Pure-Rust port of `VLCSettingTextField` (`NSTextField` subclass).
///
/// Tracks an original setting baseline string (`original_state_string`), the
/// current text field value (`string_value`), and whether the setting has been
/// modified (`setting_changed`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcSettingTextField {
    string_value: String,
    original_state_string: Option<String>,
    setting_changed: bool,
    super_text_did_change_calls: usize,
    last_notification: Option<VlcTextNotification>,
}

impl VlcSettingTextField {
    /// Creates a new `VlcSettingTextField` with an empty `string_value`,
    /// unset `original_state_string` (`nil` in Objective-C), and
    /// `setting_changed == false`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a `VlcSettingTextField` initialized with `state_string` as both
    /// the baseline `original_state_string` and current `string_value`.
    pub fn with_original_state(state_string: impl Into<String>) -> Self {
        let mut field = Self::new();
        field.set_original_state_string(state_string);
        field
    }

    /// Returns `true` if `string_value` differed from `original_state_string`
    /// on the most recent `text_did_change` event.
    ///
    /// Mirrors `@property (readonly) BOOL settingChanged`.
    pub fn setting_changed(&self) -> bool {
        self.setting_changed
    }

    /// Returns the baseline original state string, or `""` if not yet set.
    ///
    /// Mirrors `@property (readwrite, nonatomic, strong) NSString *originalStateString`.
    pub fn original_state_string(&self) -> &str {
        self.original_state_string.as_deref().unwrap_or("")
    }

    /// Returns the optional baseline state (`None` prior to the first call to
    /// `set_original_state_string`, matching Objective-C `nil` ivar semantics).
    pub fn original_state_opt(&self) -> Option<&str> {
        self.original_state_string.as_deref()
    }

    /// Returns the current text field value (`self.stringValue`).
    pub fn string_value(&self) -> &str {
        &self.string_value
    }

    /// Sets the current text field value (`self.stringValue`) directly without
    /// triggering `text_did_change`.
    pub fn set_string_value(&mut self, value: impl Into<String>) {
        self.string_value = value.into();
    }

    /// Sets the original state baseline string.
    ///
    /// Mirrors `-[VLCSettingTextField setOriginalStateString:]`:
    /// - If `state_string` equals the existing `original_state_string`, returns
    ///   early without altering `string_value` or `setting_changed`.
    /// - Otherwise stores `original_state_string`, clears `setting_changed` to
    ///   `false`, and updates `string_value` to `state_string`.
    pub fn set_original_state_string(&mut self, state_string: impl Into<String>) {
        let state_string = state_string.into();
        if self.original_state_string.as_deref() == Some(state_string.as_str()) {
            return;
        }

        self.original_state_string = Some(state_string.clone());
        self.setting_changed = false;
        self.string_value = state_string;
    }

    /// Handles a text-change notification.
    ///
    /// Mirrors `-[VLCSettingTextField textDidChange:]`: updates
    /// `setting_changed` to `self.string_value != self.original_state_string`
    /// and forwards the notification to `[super textDidChange:]`.
    pub fn text_did_change(&mut self, notification: Option<&VlcTextNotification>) {
        self.setting_changed =
            self.original_state_string.as_deref() != Some(self.string_value.as_str());
        self.super_text_did_change(notification);
    }

    /// Convenience helper that updates `string_value` and dispatches
    /// `text_did_change` with a default `NSControlTextDidChangeNotification`.
    pub fn edit_text(&mut self, new_value: impl Into<String>) {
        self.string_value = new_value.into();
        let notif = VlcTextNotification::default();
        self.text_did_change(Some(&notif));
    }

    /// Number of times `[super textDidChange:]` was forwarded.
    pub fn super_text_did_change_calls(&self) -> usize {
        self.super_text_did_change_calls
    }

    /// Most recent notification forwarded to `[super textDidChange:]`, if any.
    pub fn last_notification(&self) -> Option<&VlcTextNotification> {
        self.last_notification.as_ref()
    }

    fn super_text_did_change(&mut self, notification: Option<&VlcTextNotification>) {
        self.super_text_did_change_calls += 1;
        self.last_notification = notification.cloned();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_original_state_resets_value_and_ignores_duplicate() {
        let mut field = VlcSettingTextField::new();
        field.set_original_state_string("http://example.org");
        assert_eq!(field.original_state_string(), "http://example.org");
        assert_eq!(field.string_value(), "http://example.org");
        assert!(!field.setting_changed());

        field.edit_text("http://modified.org");
        assert!(field.setting_changed());
        assert_eq!(field.super_text_did_change_calls(), 1);

        // Re-applying the identical baseline string must early-return without
        // overwriting in-progress edits or clearing `setting_changed`.
        field.set_original_state_string("http://example.org");
        assert_eq!(field.string_value(), "http://modified.org");
        assert!(field.setting_changed());

        // Applying a genuinely new baseline resets both value and flag.
        field.set_original_state_string("http://next.org");
        assert_eq!(field.original_state_string(), "http://next.org");
        assert_eq!(field.string_value(), "http://next.org");
        assert!(!field.setting_changed());
    }

    #[test]
    fn text_did_change_tracks_revert_and_forwards_notification() {
        let mut field = VlcSettingTextField::with_original_state("42");
        let mut meta = VlcMeta::new();
        meta.set("source", "user_input");
        let notif = VlcTextNotification::with_user_info("NSControlTextDidChangeNotification", meta);

        field.set_string_value("99");
        field.text_did_change(Some(&notif));
        assert!(field.setting_changed());
        assert_eq!(field.super_text_did_change_calls(), 1);
        assert_eq!(field.last_notification(), Some(&notif));

        // Editing back to the original string clears `setting_changed`.
        field.set_string_value("42");
        field.text_did_change(None);
        assert!(!field.setting_changed());
        assert_eq!(field.super_text_did_change_calls(), 2);
        assert!(field.last_notification().is_none());
    }

    #[test]
    fn unset_original_state_matches_objc_nil_semantics() {
        let mut field = VlcSettingTextField::new();
        assert_eq!(field.original_state_opt(), None);
        assert_eq!(field.original_state_string(), "");
        assert!(!field.setting_changed());

        // In Objective-C, `![@"" isEqualToString:nil]` evaluates to YES.
        field.text_did_change(None);
        assert!(field.setting_changed());

        // Explicitly setting `""` initializes the baseline and clears the flag.
        field.set_string_value("dirty");
        field.set_original_state_string("");
        assert_eq!(field.original_state_opt(), Some(""));
        assert_eq!(field.string_value(), "");
        assert!(!field.setting_changed());
    }
}
