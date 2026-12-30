//! Pure-Rust port of `modules/gui/macosx/preferences/VLCHotkeyPreferencesController.m`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/preferences/VLCHotkeyPreferencesController.m`
//! - Copyright (C) 2008-2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with MediaStrike pure-Rust port)

use crate::prelude::{VlcError, VlcResult};

/// Configuration key storing whether macOS media keys control playback.
pub const CONFIG_KEY_MACOSX_MEDIAKEYS: &str = "macosx-mediakeys";

/// Prefix for global hotkeys excluded from the local hotkey preferences table.
pub const GLOBAL_HOTKEY_PREFIX: &str = "global-";

/// Table column identifier for the hotkey action description.
pub const TABLE_COLUMN_ACTION: &str = "action";

/// Table column identifier for the formatted shortcut string.
pub const TABLE_COLUMN_SHORTCUT: &str = "shortcut";

/// Reserved macOS / menu shortcuts that cannot be assigned as VLC hotkeys.
pub const HOTKEYS_NON_USEABLE_KEYS: &[&str] = &[
    "Command-c",
    "Command-x",
    "Command-v",
    "Command-a",
    "Command-,",
    "Command-h",
    "Command-Alt-h",
    "Command-Shift-o",
    "Command-o",
    "Command-d",
    "Command-n",
    "Command-s",
    "Command-l",
    "Command-r",
    "Command-3",
    "Command-m",
    "Command-w",
    "Command-Shift-w",
    "Command-Shift-c",
    "Command-Shift-p",
    "Command-i",
    "Command-e",
    "Command-Shift-e",
    "Command-b",
    "Command-Shift-m",
    "Command-Ctrl-m",
    "Command-?",
    "Command-Alt-?",
    "Command-Shift-f",
];

/// Localized UI strings used by `VLCHotkeyPreferencesController`.
pub mod ui_strings {
    pub const CHANGE_HOTKEY: &str = "Change Hotkey";
    pub const CANCEL: &str = "Cancel";
    pub const OK: &str = "OK";
    pub const CLEAR: &str = "Clear";
    pub const DESCRIPTION_PROMPT: &str =
        "Double-click an action to change the associated hotkey:";
    pub const COLUMN_ACTION: &str = "Action";
    pub const COLUMN_SHORTCUT: &str = "Shortcut";
    pub const MEDIA_KEYS_CHECKBOX: &str = "Control playback with media keys";
    pub const INVALID_COMBINATION: &str = "Invalid combination";
    pub const INVALID_COMBINATION_REASON: &str =
        "Regrettably, these keys cannot be assigned as hotkey shortcuts.";
    pub const NOT_SET: &str = "Not Set";
}

/// Subset of `module_config_t` item types relevant to hotkey discovery.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ConfigItemType {
    /// `CONFIG_ITEM_KEY`
    Key,
    /// Any other configuration item type code.
    Other(u32),
}

/// Representation of a VLC `module_config_t` entry read from the main module.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HotkeyConfigItem {
    pub item_type: ConfigItemType,
    pub name: String,
    pub text: Option<String>,
    pub value: Option<String>,
}

impl HotkeyConfigItem {
    pub fn new_key(
        name: impl Into<String>,
        text: Option<impl Into<String>>,
        value: Option<impl Into<String>>,
    ) -> Self {
        Self {
            item_type: ConfigItemType::Key,
            name: name.into(),
            text: text.map(Into::into),
            value: value.map(Into::into),
        }
    }
}

/// Configuration backend abstracting `module_config_get` and `config_Get*`/`config_Put*`.
pub trait HotkeyConfigBackend {
    fn main_module_config_items(&self) -> Vec<HotkeyConfigItem>;
    fn config_get_int(&self, key: &str) -> i64;
    fn config_get_label(&self, key: &str) -> Option<String>;
    fn config_put_psz(&mut self, key: &str, value: &str);
    fn config_put_int(&mut self, key: &str, value: i64);
}

/// In-memory configuration store for standalone usage and testing.
#[derive(Debug, Clone, Default)]
pub struct InMemoryHotkeyConfig {
    pub items: Vec<HotkeyConfigItem>,
    pub int_values: std::collections::HashMap<String, i64>,
    pub str_values: std::collections::HashMap<String, String>,
    pub labels: std::collections::HashMap<String, String>,
}

impl HotkeyConfigBackend for InMemoryHotkeyConfig {
    fn main_module_config_items(&self) -> Vec<HotkeyConfigItem> {
        self.items.clone()
    }

    fn config_get_int(&self, key: &str) -> i64 {
        self.int_values.get(key).copied().unwrap_or(0)
    }

    fn config_get_label(&self, key: &str) -> Option<String> {
        self.labels.get(key).cloned()
    }

    fn config_put_psz(&mut self, key: &str, value: &str) {
        self.str_values.insert(key.to_string(), value.to_string());
    }

    fn config_put_int(&mut self, key: &str, value: i64) {
        self.int_values.insert(key.to_string(), value);
    }
}

/// Control identifiers wired to `hotkeySettingChanged:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HotkeyControlSender {
    Listbox,
    ChangeCancelButton,
    ChangeOkButton,
    ChangeClearButton,
    MediaKeysCheckbox,
}

/// UI outlet state corresponding to `VLCHotkeyPreferencesController` IBOutlets.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct HotkeyPreferencesUiState {
    pub change_window_title: String,
    pub change_window_open: bool,
    pub change_cancel_button_title: String,
    pub change_ok_button_title: String,
    pub change_ok_button_enabled: bool,
    pub change_clear_button_title: String,
    pub description_label: String,
    pub action_column_header: String,
    pub shortcut_column_header: String,
    pub media_keys_checkbox_title: String,
    pub media_keys_checkbox_state: i64,
    pub media_keys_checkbox_tooltip: String,
    pub change_label: String,
    pub change_keys_label: String,
    pub change_taken_label: String,
    pub selected_row: Option<usize>,
    pub reload_count: usize,
}

/// Capitalizes words similarly to Cocoa's `-[NSString capitalizedString]`.
fn capitalize_words(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut start_of_word = true;
    for ch in input.chars() {
        if ch.is_alphabetic() {
            if start_of_word {
                for upper in ch.to_uppercase() {
                    out.push(upper);
                }
                start_of_word = false;
            } else {
                for lower in ch.to_lowercase() {
                    out.push(lower);
                }
            }
        } else {
            out.push(ch);
            start_of_word = !ch.is_numeric();
        }
    }
    out
}

/// Converts a VLC key string into a prettified macOS menu/preference display string.
///
/// Mirrors `OSXStringKeyToString` in `modules/gui/macosx/extensions/NSString+Helpers.m`.
pub fn osx_string_key_to_string(key: &str) -> String {
    if key.is_empty() {
        return ui_strings::NOT_SET.to_string();
    }

    let mut s = key.to_string();

    if s.ends_with('+') {
        s = s.replace('+', "");
        s.push('+');
    } else {
        s = s.replace('+', "");
    }

    if s.ends_with('-') {
        s = s.replace('-', "");
        s.push('-');
    } else {
        s = s.replace('-', "");
    }

    // Modifiers
    s = s.replace("Command", "\u{2318}");
    s = s.replace("Alt", "\u{2325}");
    s = s.replace("Shift", "\u{21E7}");
    s = s.replace("Ctrl", "\u{2303}");

    // Non-character keys (Page Up/Down before Up/Down to avoid partial replacement)
    s = s.replace("Right", "\u{2192}");
    s = s.replace("Left", "\u{2190}");
    s = s.replace("Page Up", "\u{21DE}");
    s = s.replace("Page Down", "\u{21DF}");
    s = s.replace("Up", "\u{2191}");
    s = s.replace("Down", "\u{2193}");
    s = s.replace("Enter", "\u{21B5}");
    s = s.replace("Tab", "\u{21E5}");
    s = s.replace("Delete", "\u{232B}");

    capitalize_words(&s)
}

/// Pure-Rust controller state machine mirroring `VLCHotkeyPreferencesController`.
#[derive(Debug, Clone)]
pub struct VlcHotkeyPreferencesController {
    hotkey_changed: bool,
    hotkey_descriptions: Vec<String>,
    hotkey_names: Vec<String>,
    hotkeys_non_useable_keys: Vec<String>,
    hotkey_settings: Vec<String>,
    key_in_transition: Option<String>,
    pub ui: HotkeyPreferencesUiState,
}

impl Default for VlcHotkeyPreferencesController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcHotkeyPreferencesController {
    /// Creates a new `VlcHotkeyPreferencesController`.
    pub fn new() -> Self {
        Self {
            hotkey_changed: false,
            hotkey_descriptions: Vec::new(),
            hotkey_names: Vec::new(),
            hotkeys_non_useable_keys: Vec::new(),
            hotkey_settings: Vec::new(),
            key_in_transition: None,
            ui: HotkeyPreferencesUiState::default(),
        }
    }

    /// Initializes UI labels, table headers, and reserved non-usable key combinations.
    ///
    /// Mirrors `-[VLCHotkeyPreferencesController setupControls]`.
    pub fn setup_controls(&mut self) {
        self.ui.change_window_title = ui_strings::CHANGE_HOTKEY.to_string();
        self.ui.change_cancel_button_title = ui_strings::CANCEL.to_string();
        self.ui.change_ok_button_title = ui_strings::OK.to_string();
        self.ui.change_clear_button_title = ui_strings::CLEAR.to_string();
        self.ui.description_label = ui_strings::DESCRIPTION_PROMPT.to_string();
        self.ui.action_column_header = ui_strings::COLUMN_ACTION.to_string();
        self.ui.shortcut_column_header = ui_strings::COLUMN_SHORTCUT.to_string();
        self.ui.media_keys_checkbox_title = ui_strings::MEDIA_KEYS_CHECKBOX.to_string();

        self.hotkeys_non_useable_keys = HOTKEYS_NON_USEABLE_KEYS
            .iter()
            .map(|&s| s.to_string())
            .collect();
    }

    /// Populates hotkey lists and media-key checkbox state from the VLC main module config.
    ///
    /// Mirrors `-[VLCHotkeyPreferencesController resetControls]`.
    pub fn reset_controls<B: HotkeyConfigBackend>(&mut self, backend: &B) {
        self.hotkey_settings.clear();
        let mut temp_desc = Vec::new();
        let mut temp_names = Vec::new();

        for item in backend.main_module_config_items() {
            let text_non_empty = item
                .text
                .as_deref()
                .is_some_and(|t| !t.is_empty());

            if item.item_type == ConfigItemType::Key
                && !item.name.starts_with(GLOBAL_HOTKEY_PREFIX)
                && text_non_empty
            {
                temp_desc.push(item.text.unwrap_or_default());
                temp_names.push(item.name);
                self.hotkey_settings.push(item.value.unwrap_or_default());
            }
        }

        self.hotkey_descriptions = temp_desc;
        self.hotkey_names = temp_names;

        self.ui.reload_count += 1;
        self.ui.media_keys_checkbox_state = backend.config_get_int(CONFIG_KEY_MACOSX_MEDIAKEYS);
        self.ui.media_keys_checkbox_tooltip = backend
            .config_get_label(CONFIG_KEY_MACOSX_MEDIAKEYS)
            .unwrap_or_default();
    }

    /// Writes modified hotkey bindings and media key state back to VLC configuration.
    ///
    /// Mirrors `-[VLCHotkeyPreferencesController saveChangedSettings]`.
    pub fn save_changed_settings<B: HotkeyConfigBackend>(&mut self, backend: &mut B) {
        if self.hotkey_changed {
            for (name, setting) in self.hotkey_names.iter().zip(self.hotkey_settings.iter()) {
                backend.config_put_psz(name, setting);
            }
            self.hotkey_changed = false;

            backend.config_put_int(
                CONFIG_KEY_MACOSX_MEDIAKEYS,
                self.ui.media_keys_checkbox_state,
            );
        }
    }

    /// Handles double-clicking a row in the hotkey table (`-1` denotes table header).
    ///
    /// Mirrors `-[VLCHotkeyPreferencesController hotkeyTableDoubleClick:]`.
    pub fn hotkey_table_double_click(&mut self, clicked_row: isize) -> VlcResult<()> {
        if clicked_row >= 0 {
            self.ui.selected_row = Some(clicked_row as usize);
            self.hotkey_setting_changed(HotkeyControlSender::Listbox)?;
        }
        Ok(())
    }

    /// Handles control actions from the hotkey table or change-shortcut modal dialog.
    ///
    /// Mirrors `-[VLCHotkeyPreferencesController hotkeySettingChanged:]`.
    pub fn hotkey_setting_changed(&mut self, sender: HotkeyControlSender) -> VlcResult<()> {
        match sender {
            HotkeyControlSender::Listbox => {
                let row = self.selected_valid_row()?;
                self.ui.change_label = format!(
                    "Press new keys for\n\"{}\"",
                    self.hotkey_descriptions[row]
                );
                self.ui.change_keys_label =
                    osx_string_key_to_string(&self.hotkey_settings[row]);
                self.ui.change_taken_label.clear();
                self.ui.change_window_open = true;
            }
            HotkeyControlSender::ChangeCancelButton => {
                self.ui.change_window_open = false;
            }
            HotkeyControlSender::ChangeOkButton => {
                let Some(new_key) = self.key_in_transition.clone() else {
                    self.ui.change_window_open = false;
                    return Err(VlcError::Generic(
                        "internal error prevented the hotkey switch".to_string(),
                    ));
                };

                let row = self.selected_valid_row()?;
                self.hotkey_changed = true;

                if let Some(existing_idx) =
                    self.hotkey_settings.iter().position(|s| s == &new_key)
                {
                    self.hotkey_settings[existing_idx].clear();
                }

                let plus_variant = new_key.replace('-', "+");
                if let Some(existing_idx) =
                    self.hotkey_settings.iter().position(|s| s == &plus_variant)
                {
                    self.hotkey_settings[existing_idx].clear();
                }

                self.hotkey_settings[row] = new_key;
                self.ui.change_window_open = false;
                self.ui.reload_count += 1;
            }
            HotkeyControlSender::ChangeClearButton => {
                let row = self.selected_valid_row()?;
                self.hotkey_settings[row].clear();
                self.hotkey_changed = true;
                self.ui.change_window_open = false;
                self.ui.reload_count += 1;
            }
            HotkeyControlSender::MediaKeysCheckbox => {}
        }
        Ok(())
    }

    /// Returns the number of rows in the hotkey preferences table.
    ///
    /// Mirrors `-[VLCHotkeyPreferencesController numberOfRowsInTableView:]`.
    pub fn number_of_rows_in_table_view(&self) -> usize {
        self.hotkey_settings.len()
    }

    /// Returns the cell display value for the given table column identifier and row index.
    ///
    /// Mirrors `-[VLCHotkeyPreferencesController tableView:objectValueForTableColumn:row:]`.
    pub fn table_view_object_value(
        &self,
        column_identifier: &str,
        row_index: usize,
    ) -> VlcResult<String> {
        if row_index >= self.hotkey_settings.len() {
            return Err(VlcError::InvalidArg(format!(
                "hotkey table row index {row_index} out of bounds (len {})",
                self.hotkey_settings.len()
            )));
        }

        match column_identifier {
            TABLE_COLUMN_ACTION => Ok(self.hotkey_descriptions[row_index].clone()),
            TABLE_COLUMN_SHORTCUT => {
                Ok(osx_string_key_to_string(&self.hotkey_settings[row_index]))
            }
            other => Err(VlcError::InvalidArg(format!(
                "unknown TableColumn identifier ({other})!"
            ))),
        }
    }

    /// Validates a candidate key combination and updates the change-hotkey dialog state.
    ///
    /// Returns `true` if the key combination is valid and staged in `key_in_transition`,
    /// or `false` if it is empty or reserved in `hotkeys_non_useable_keys`.
    ///
    /// Mirrors `-[VLCHotkeyPreferencesController changeHotkeyTo:]`.
    pub fn change_hotkey_to(&mut self, the_key: &str) -> bool {
        let is_non_useable = self.hotkeys_non_useable_keys.iter().any(|k| k == the_key);

        if is_non_useable || the_key.is_empty() {
            self.ui.change_keys_label = ui_strings::INVALID_COMBINATION.to_string();
            self.ui.change_taken_label = ui_strings::INVALID_COMBINATION_REASON.to_string();
            self.ui.change_ok_button_enabled = false;
            false
        } else {
            self.ui.change_keys_label = osx_string_key_to_string(the_key);

            let plus_variant = the_key.replace('-', "+");
            let exact_match = self.hotkey_settings.iter().position(|s| s == the_key);
            let plus_match = self
                .hotkey_settings
                .iter()
                .position(|s| s == &plus_variant);

            if let Some(idx) = exact_match {
                self.ui.change_taken_label = format!(
                    "This combination is already taken by \"{}\".",
                    self.hotkey_descriptions[idx]
                );
            } else if let Some(idx) = plus_match {
                self.ui.change_taken_label = format!(
                    "This combination is already taken by \"{}\".",
                    self.hotkey_descriptions[idx]
                );
            } else {
                self.ui.change_taken_label.clear();
            }

            self.ui.change_ok_button_enabled = true;
            self.key_in_transition = Some(the_key.to_string());
            true
        }
    }

    /// Returns whether any hotkey changes are pending save.
    pub fn is_hotkey_changed(&self) -> bool {
        self.hotkey_changed
    }

    /// Returns the loaded hotkey action names.
    pub fn hotkey_names(&self) -> &[String] {
        &self.hotkey_names
    }

    /// Returns the loaded hotkey descriptions.
    pub fn hotkey_descriptions(&self) -> &[String] {
        &self.hotkey_descriptions
    }

    /// Returns the current hotkey binding strings.
    pub fn hotkey_settings(&self) -> &[String] {
        &self.hotkey_settings
    }

    /// Returns the pending key combination staged by `change_hotkey_to`, if any.
    pub fn key_in_transition(&self) -> Option<&str> {
        self.key_in_transition.as_deref()
    }

    fn selected_valid_row(&self) -> VlcResult<usize> {
        let Some(row) = self.ui.selected_row else {
            return Err(VlcError::InvalidArg("no hotkey row selected".to_string()));
        };
        if row >= self.hotkey_settings.len() {
            return Err(VlcError::InvalidArg(format!(
                "selected row {row} out of bounds (len {})",
                self.hotkey_settings.len()
            )));
        }
        Ok(row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_backend() -> InMemoryHotkeyConfig {
        let mut cfg = InMemoryHotkeyConfig::default();
        cfg.items = vec![
            HotkeyConfigItem::new_key("key-play-pause", Some("Play/Pause"), Some("Space")),
            HotkeyConfigItem::new_key(
                "global-key-play-pause",
                Some("Global Play/Pause"),
                Some("Command-Space"),
            ),
            HotkeyConfigItem::new_key("key-jump+short", Some("Short forward jump"), Some("Command-Alt-Right")),
            HotkeyConfigItem::new_key("key-empty-text", Some(""), Some("a")),
            HotkeyConfigItem {
                item_type: ConfigItemType::Other(0x20),
                name: "some-int-option".to_string(),
                text: Some("Not a hotkey".to_string()),
                value: Some("1".to_string()),
            },
            HotkeyConfigItem::new_key("key-unassigned", Some("Mute"), None::<&str>),
        ];
        cfg.int_values
            .insert(CONFIG_KEY_MACOSX_MEDIAKEYS.to_string(), 1);
        cfg.labels.insert(
            CONFIG_KEY_MACOSX_MEDIAKEYS.to_string(),
            "Use media keys".to_string(),
        );
        cfg
    }

    #[test]
    fn setup_and_reset_filters_global_non_key_and_empty_text() {
        let backend = sample_backend();
        let mut ctrl = VlcHotkeyPreferencesController::new();
        ctrl.setup_controls();
        ctrl.reset_controls(&backend);

        assert_eq!(ctrl.ui.change_window_title, "Change Hotkey");
        assert_eq!(ctrl.number_of_rows_in_table_view(), 3);
        assert_eq!(
            ctrl.hotkey_names(),
            &["key-play-pause", "key-jump+short", "key-unassigned"]
        );
        assert_eq!(
            ctrl.table_view_object_value(TABLE_COLUMN_ACTION, 0).unwrap(),
            "Play/Pause"
        );
        assert_eq!(
            ctrl.table_view_object_value(TABLE_COLUMN_SHORTCUT, 1).unwrap(),
            "\u{2318}\u{2325}\u{2192}"
        );
        assert_eq!(
            ctrl.table_view_object_value(TABLE_COLUMN_SHORTCUT, 2).unwrap(),
            "Not Set"
        );
        assert_eq!(ctrl.ui.media_keys_checkbox_state, 1);
        assert_eq!(ctrl.ui.media_keys_checkbox_tooltip, "Use media keys");
        assert!(ctrl.table_view_object_value("bad-col", 0).is_err());
    }

    #[test]
    fn change_hotkey_rejects_reserved_and_empty_keys() {
        let backend = sample_backend();
        let mut ctrl = VlcHotkeyPreferencesController::new();
        ctrl.setup_controls();
        ctrl.reset_controls(&backend);

        assert!(!ctrl.change_hotkey_to("Command-c"));
        assert_eq!(ctrl.ui.change_keys_label, "Invalid combination");
        assert!(!ctrl.ui.change_ok_button_enabled);
        assert_eq!(ctrl.key_in_transition(), None);

        assert!(!ctrl.change_hotkey_to(""));
        assert_eq!(ctrl.ui.change_keys_label, "Invalid combination");
        assert!(!ctrl.ui.change_ok_button_enabled);
    }

    #[test]
    fn conflict_detection_reassign_clear_and_save() {
        let mut backend = sample_backend();
        let mut ctrl = VlcHotkeyPreferencesController::new();
        ctrl.setup_controls();
        ctrl.reset_controls(&backend);

        // Header double-click (-1) is ignored.
        ctrl.hotkey_table_double_click(-1).unwrap();
        assert!(!ctrl.ui.change_window_open);

        // Double-click row 2 ("Mute", currently unset).
        ctrl.hotkey_table_double_click(2).unwrap();
        assert!(ctrl.ui.change_window_open);
        assert_eq!(ctrl.ui.change_label, "Press new keys for\n\"Mute\"");
        assert_eq!(ctrl.ui.change_keys_label, "Not Set");

        // Reassign using '+' vs '-' normalization check ("Command-Alt-Right" matches row 1).
        assert!(ctrl.change_hotkey_to("Command-Alt-Right"));
        assert_eq!(
            ctrl.ui.change_taken_label,
            "This combination is already taken by \"Short forward jump\"."
        );
        assert!(ctrl.ui.change_ok_button_enabled);

        ctrl.hotkey_setting_changed(HotkeyControlSender::ChangeOkButton)
            .unwrap();
        assert!(!ctrl.ui.change_window_open);
        assert!(ctrl.is_hotkey_changed());
        assert_eq!(ctrl.hotkey_settings()[1], "");
        assert_eq!(ctrl.hotkey_settings()[2], "Command-Alt-Right");

        // Save changes to backend.
        ctrl.save_changed_settings(&mut backend);
        assert!(!ctrl.is_hotkey_changed());
        assert_eq!(
            backend.str_values.get("key-jump+short").map(String::as_str),
            Some("")
        );
        assert_eq!(
            backend.str_values.get("key-unassigned").map(String::as_str),
            Some("Command-Alt-Right")
        );
        assert_eq!(backend.config_get_int(CONFIG_KEY_MACOSX_MEDIAKEYS), 1);

        // Clear row 0.
        ctrl.ui.selected_row = Some(0);
        ctrl.hotkey_setting_changed(HotkeyControlSender::ChangeClearButton)
            .unwrap();
        assert_eq!(ctrl.hotkey_settings()[0], "");
        assert!(ctrl.is_hotkey_changed());
    }

    #[test]
    fn osx_string_key_formatting_preserves_trailing_plus_and_minus() {
        assert_eq!(osx_string_key_to_string(""), "Not Set");
        assert_eq!(osx_string_key_to_string("Command-+"), "\u{2318}+");
        assert_eq!(osx_string_key_to_string("Command--"), "\u{2318}-");
        assert_eq!(
            osx_string_key_to_string("Command-Shift-a"),
            "\u{2318}\u{21E7}A"
        );
        assert_eq!(osx_string_key_to_string("Page Down"), "\u{21DF}");
    }
}
