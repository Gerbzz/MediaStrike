//! Pure-Rust port of `videolan/vlc` header
//! `modules/gui/macosx/preferences/VLCInterfacePreferencesController.h`.
//!
//! Copyright (C) 2008-2019 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne, David Fuhrmann, Serhii Bykov
//!
//! SPDX-License-Identifier: GPL-2.0-or-later
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.

use std::collections::BTreeMap;

use crate::prelude::*;

/// Pure-Rust representation of an AppKit `NSView` outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsViewOutlet {
    pub identifier: String,
    pub hidden: bool,
}

/// Pure-Rust representation of an AppKit `NSBox` container outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsBoxOutlet {
    pub title: String,
    pub enabled: bool,
}

impl NsBoxOutlet {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            enabled: true,
        }
    }
}

/// Pure-Rust representation of an AppKit `NSTextField` label or input outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsTextFieldOutlet {
    pub string_value: String,
    pub placeholder: String,
    pub enabled: bool,
    pub editable: bool,
}

impl NsTextFieldOutlet {
    pub fn label(text: impl Into<String>) -> Self {
        Self {
            string_value: text.into(),
            placeholder: String::new(),
            enabled: true,
            editable: false,
        }
    }

    pub fn editable(value: impl Into<String>) -> Self {
        Self {
            string_value: value.into(),
            placeholder: String::new(),
            enabled: true,
            editable: true,
        }
    }
}

/// Pure-Rust representation of an AppKit `NSButton` checkbox outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsCheckBoxOutlet {
    pub title: String,
    pub checked: bool,
    pub enabled: bool,
}

impl NsCheckBoxOutlet {
    pub fn new(title: impl Into<String>, checked: bool) -> Self {
        Self {
            title: title.into(),
            checked,
            enabled: true,
        }
    }
}

/// Pure-Rust representation of an AppKit `NSPopUpButton` selector outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsPopUpButtonOutlet {
    pub items: Vec<String>,
    pub selected_index: Option<usize>,
    pub enabled: bool,
}

impl NsPopUpButtonOutlet {
    pub fn new(items: Vec<String>, selected_index: Option<usize>) -> Self {
        let valid_index = selected_index.filter(|&idx| idx < items.len());
        Self {
            items,
            selected_index: valid_index,
            enabled: true,
        }
    }

    pub fn selected_title(&self) -> Option<&str> {
        self.selected_index
            .and_then(|idx| self.items.get(idx))
            .map(String::as_str)
    }

    pub fn select_index(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "popup index {index} out of bounds (len {})",
                self.items.len()
            )));
        }
        self.selected_index = Some(index);
        Ok(())
    }
}

/// Identifies which control triggered `interface_setting_changed`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InterfaceSettingSender {
    LanguagePopup,
    StatusIconCheckbox,
    DisplayTrackNumberPlayQueueCheckbox,
    ContinuePlaybackPopup,
    DisplayEndOfPlaybackViewCheckbox,
    EnableNotificationsCheckbox,
    PauseItunesPopup,
    ArtCheckbox,
    UpdateCheckbox,
    EnableLuaHttpCheckbox,
    LuaHttpPwdTextField,
    Unknown,
}

/// Protocol equivalent of `@protocol VLCSimplePreferencesPane`.
pub trait VlcSimplePreferencesPane {
    fn setup_controls(&mut self) -> VlcResult<()>;
    fn reset_controls(&mut self) -> VlcResult<()>;
    fn save_changed_settings(&mut self) -> VlcResult<()>;
}

/// Protocol equivalent of `NSTextFieldDelegate` hooks used by the controller.
pub trait NsTextFieldDelegate {
    fn control_text_did_change(&mut self, sender: InterfaceSettingSender) -> VlcResult<()>;
}

/// Pure-Rust port of `VLCInterfacePreferencesController`.
///
/// Manages all interface preference outlets (general, playback control,
/// playback behaviour, network, and Lua HTTP interface boxes) and tracks
/// modified settings before committing them.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcInterfacePreferencesController {
    // intf pane - general box
    pub view: NsViewOutlet,
    pub general_settings_box: NsBoxOutlet,
    pub language_popup: NsPopUpButtonOutlet,
    pub language_label: NsTextFieldOutlet,
    pub status_icon_checkbox: NsCheckBoxOutlet,
    pub display_track_number_play_queue_checkbox: NsCheckBoxOutlet,

    // intf pane - control box
    pub playback_control_box: NsBoxOutlet,
    pub continueplayback_label: NsTextFieldOutlet,
    pub continueplayback_popup: NsPopUpButtonOutlet,
    pub display_end_of_playback_view_checkbox: NsCheckBoxOutlet,

    // intf pane - behaviour box
    pub playback_behaviour_box: NsBoxOutlet,
    pub enable_notifications_checkbox: NsCheckBoxOutlet,
    pub pauseitunes_label: NsTextFieldOutlet,
    pub pauseitunes_popup: NsPopUpButtonOutlet,

    // intf pane - network box
    pub network_box: NsBoxOutlet,
    pub art_checkbox: NsCheckBoxOutlet,
    pub update_checkbox: NsCheckBoxOutlet,
    pub last_update_label: NsTextFieldOutlet,

    // intf pane - http interface box
    pub luahttp_box: NsBoxOutlet,
    pub enableluahttp_checkbox: NsCheckBoxOutlet,
    pub luahttppwd_label: NsTextFieldOutlet,
    pub luahttppwd_textfield: NsTextFieldOutlet,

    // Pending/committed state mirroring controller lifecycle
    pub has_unsaved_changes: bool,
    pub saved_settings: BTreeMap<String, VlcValue>,
}

impl Default for VlcInterfacePreferencesController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcInterfacePreferencesController {
    /// Creates a new `VlcInterfacePreferencesController` with default outlets.
    pub fn new() -> Self {
        let mut controller = Self {
            view: NsViewOutlet {
                identifier: "VLCInterfacePreferencesView".to_owned(),
                hidden: false,
            },
            general_settings_box: NsBoxOutlet::new("General"),
            language_popup: NsPopUpButtonOutlet::new(
                vec![
                    "Auto".to_owned(),
                    "en".to_owned(),
                    "de".to_owned(),
                    "fr".to_owned(),
                    "ar".to_owned(),
                    "he".to_owned(),
                ],
                Some(0),
            ),
            language_label: NsTextFieldOutlet::label("Language:"),
            status_icon_checkbox: NsCheckBoxOutlet::new("Display status icon", true),
            display_track_number_play_queue_checkbox: NsCheckBoxOutlet::new(
                "Display track number in play queue",
                false,
            ),

            playback_control_box: NsBoxOutlet::new("Playback Control"),
            continueplayback_label: NsTextFieldOutlet::label("Continue playback:"),
            continueplayback_popup: NsPopUpButtonOutlet::new(
                vec!["Ask".to_owned(), "Always".to_owned(), "Never".to_owned()],
                Some(0),
            ),
            display_end_of_playback_view_checkbox: NsCheckBoxOutlet::new(
                "Display end of playback view",
                true,
            ),

            playback_behaviour_box: NsBoxOutlet::new("Playback Behaviour"),
            enable_notifications_checkbox: NsCheckBoxOutlet::new("Enable notifications", true),
            pauseitunes_label: NsTextFieldOutlet::label("Control external music players:"),
            pauseitunes_popup: NsPopUpButtonOutlet::new(
                vec![
                    "Do nothing".to_owned(),
                    "Pause".to_owned(),
                    "Pause and resume".to_owned(),
                ],
                Some(2),
            ),

            network_box: NsBoxOutlet::new("Network"),
            art_checkbox: NsCheckBoxOutlet::new("Allow metadata network access", false),
            update_checkbox: NsCheckBoxOutlet::new("Automatically check for updates", true),
            last_update_label: NsTextFieldOutlet::label("Last check: Never"),

            luahttp_box: NsBoxOutlet::new("HTTP Web Interface"),
            enableluahttp_checkbox: NsCheckBoxOutlet::new("Enable HTTP web interface", false),
            luahttppwd_label: NsTextFieldOutlet::label("Password:"),
            luahttppwd_textfield: NsTextFieldOutlet::editable(""),

            has_unsaved_changes: false,
            saved_settings: BTreeMap::new(),
        };
        controller.sync_dependent_controls();
        controller.snapshot_to_saved_settings();
        controller
    }

    /// Action handler equivalent to `- (IBAction)interfaceSettingChanged:(id)sender;`.
    pub fn interface_setting_changed(&mut self, sender: InterfaceSettingSender) -> VlcResult<()> {
        if matches!(sender, InterfaceSettingSender::Unknown) {
            return Err(VlcError::InvalidArg(
                "unknown interface setting sender".to_owned(),
            ));
        }

        if matches!(sender, InterfaceSettingSender::EnableLuaHttpCheckbox) {
            self.sync_dependent_controls();
        }
        self.has_unsaved_changes = true;
        Ok(())
    }

    /// Class method equivalent to `+ (BOOL)updateRightToLeftSettings;`.
    ///
    /// Evaluates common environment locale variables (`LC_ALL`, `LC_MESSAGES`,
    /// `LANG`) to determine whether a right-to-left interface direction applies.
    pub fn update_right_to_left_settings() -> bool {
        for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(val) = std::env::var(var) {
                let trimmed = val.trim();
                if !trimmed.is_empty() && trimmed != "C" && trimmed != "POSIX" {
                    return Self::is_rtl_language_code(trimmed);
                }
            }
        }
        false
    }

    /// Checks whether an explicit language/locale tag (e.g., `"ar"`, `"he_IL"`,
    /// `"fa-IR"`) requires right-to-left layout.
    pub fn is_rtl_language_code(locale: &str) -> bool {
        let primary = locale
            .split(['_', '-', '.'])
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        matches!(
            primary.as_str(),
            "ar" | "he" | "iw" | "fa" | "ur" | "ps" | "sd" | "ug" | "yi" | "ckb" | "dv"
        )
    }

    /// Synchronizes dependent UI states (e.g., Lua HTTP password field enablement).
    fn sync_dependent_controls(&mut self) {
        let http_enabled = self.enableluahttp_checkbox.checked;
        self.luahttppwd_label.enabled = http_enabled;
        self.luahttppwd_textfield.enabled = http_enabled;
    }

    fn snapshot_to_saved_settings(&mut self) {
        self.saved_settings.clear();
        self.saved_settings.insert(
            "language".to_owned(),
            VlcValue::String(
                self.language_popup
                    .selected_title()
                    .unwrap_or("Auto")
                    .to_owned(),
            ),
        );
        self.saved_settings.insert(
            "macosx-statusicon".to_owned(),
            VlcValue::Bool(self.status_icon_checkbox.checked),
        );
        self.saved_settings.insert(
            "macosx-display-track-number".to_owned(),
            VlcValue::Bool(self.display_track_number_play_queue_checkbox.checked),
        );
        self.saved_settings.insert(
            "macosx-continue-playback".to_owned(),
            VlcValue::Int(self.continueplayback_popup.selected_index.unwrap_or(0) as i64),
        );
        self.saved_settings.insert(
            "macosx-display-end-of-playback".to_owned(),
            VlcValue::Bool(self.display_end_of_playback_view_checkbox.checked),
        );
        self.saved_settings.insert(
            "macosx-show-notifications".to_owned(),
            VlcValue::Bool(self.enable_notifications_checkbox.checked),
        );
        self.saved_settings.insert(
            "macosx-control-itunes".to_owned(),
            VlcValue::Int(self.pauseitunes_popup.selected_index.unwrap_or(0) as i64),
        );
        self.saved_settings.insert(
            "metadata-network-access".to_owned(),
            VlcValue::Bool(self.art_checkbox.checked),
        );
        self.saved_settings.insert(
            "macosx-update-check".to_owned(),
            VlcValue::Bool(self.update_checkbox.checked),
        );
        self.saved_settings.insert(
            "http-enable".to_owned(),
            VlcValue::Bool(self.enableluahttp_checkbox.checked),
        );
        self.saved_settings.insert(
            "http-password".to_owned(),
            VlcValue::String(self.luahttppwd_textfield.string_value.clone()),
        );
    }
}

impl VlcSimplePreferencesPane for VlcInterfacePreferencesController {
    fn setup_controls(&mut self) -> VlcResult<()> {
        self.sync_dependent_controls();
        self.has_unsaved_changes = false;
        Ok(())
    }

    fn reset_controls(&mut self) -> VlcResult<()> {
        *self = Self::new();
        Ok(())
    }

    fn save_changed_settings(&mut self) -> VlcResult<()> {
        if self.enableluahttp_checkbox.checked && self.luahttppwd_textfield.string_value.is_empty()
        {
            return Err(VlcError::InvalidArg(
                "HTTP interface enabled without a password".to_owned(),
            ));
        }
        self.snapshot_to_saved_settings();
        self.has_unsaved_changes = false;
        Ok(())
    }
}

impl NsTextFieldDelegate for VlcInterfacePreferencesController {
    fn control_text_did_change(&mut self, sender: InterfaceSettingSender) -> VlcResult<()> {
        self.interface_setting_changed(sender)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_controller_initializes_all_boxes_and_dependent_http_controls() {
        let ctrl = VlcInterfacePreferencesController::new();
        assert!(!ctrl.has_unsaved_changes);
        assert!(!ctrl.enableluahttp_checkbox.checked);
        assert!(!ctrl.luahttppwd_textfield.enabled);
        assert!(!ctrl.luahttppwd_label.enabled);
        assert_eq!(ctrl.language_popup.selected_title(), Some("Auto"));
    }

    #[test]
    fn enabling_lua_http_updates_dependent_controls_and_requires_password_on_save() {
        let mut ctrl = VlcInterfacePreferencesController::new();
        ctrl.enableluahttp_checkbox.checked = true;
        ctrl.interface_setting_changed(InterfaceSettingSender::EnableLuaHttpCheckbox)
            .unwrap();

        assert!(ctrl.has_unsaved_changes);
        assert!(ctrl.luahttppwd_textfield.enabled);
        assert!(ctrl.luahttppwd_label.enabled);

        let err = ctrl.save_changed_settings().unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        ctrl.luahttppwd_textfield.string_value = "secret".to_owned();
        ctrl.control_text_did_change(InterfaceSettingSender::LuaHttpPwdTextField)
            .unwrap();
        ctrl.save_changed_settings().unwrap();
        assert!(!ctrl.has_unsaved_changes);
        assert_eq!(
            ctrl.saved_settings.get("http-password"),
            Some(&VlcValue::String("secret".to_owned()))
        );
    }

    #[test]
    fn rtl_language_detection_handles_rtl_and_ltr_locales() {
        assert!(VlcInterfacePreferencesController::is_rtl_language_code("ar"));
        assert!(VlcInterfacePreferencesController::is_rtl_language_code("he_IL.UTF-8"));
        assert!(VlcInterfacePreferencesController::is_rtl_language_code("fa-IR"));
        assert!(!VlcInterfacePreferencesController::is_rtl_language_code("en_US.UTF-8"));
        assert!(!VlcInterfacePreferencesController::is_rtl_language_code("fr"));
    }

    #[test]
    fn reset_controls_restores_defaults_and_rejects_unknown_sender() {
        let mut ctrl = VlcInterfacePreferencesController::new();
        ctrl.status_icon_checkbox.checked = false;
        ctrl.interface_setting_changed(InterfaceSettingSender::StatusIconCheckbox)
            .unwrap();
        assert!(ctrl.has_unsaved_changes);

        assert!(matches!(
            ctrl.interface_setting_changed(InterfaceSettingSender::Unknown),
            Err(VlcError::InvalidArg(_))
        ));

        ctrl.reset_controls().unwrap();
        assert!(!ctrl.has_unsaved_changes);
        assert!(ctrl.status_icon_checkbox.checked);
    }
}
