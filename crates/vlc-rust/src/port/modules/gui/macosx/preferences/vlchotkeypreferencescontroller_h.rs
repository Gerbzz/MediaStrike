//! Pure-Rust port of `modules/gui/macosx/preferences/VLCHotkeyPreferencesController.h` from `videolan/vlc`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2008-2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, David Fuhrmann, Serhii Bykov
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!
//! Declares the macOS hotkey preferences pane controller (`VLCHotkeyPreferencesController`),
//! its AppKit UI outlet properties (`view`, `changeWindow`, labels, buttons, `listbox`,
//! `mediaKeysCheckbox`), and its protocol contracts (`VLCSimplePreferencesPane`,
//! `NSTableViewDataSource`, `VLCHotkeyChangeWindowDelegate`).

use crate::prelude::*;

/// Reserved macOS system/menu shortcuts that cannot be assigned as custom VLC hotkeys
/// (matching `_hotkeysNonUseableKeys` in `VLCHotkeyPreferencesController`).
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

/// Table column identifier for the hotkey action description column.
pub const HOTKEY_COLUMN_ACTION: &str = "action";
/// Table column identifier for the hotkey shortcut column.
pub const HOTKEY_COLUMN_SHORTCUT: &str = "shortcut";

/// Pure-Rust representation of an `NSView` outlet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ViewOutlet {
    pub identifier: String,
    pub visible: bool,
}

/// Pure-Rust representation of an `NSTextField` outlet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextFieldOutlet {
    pub string_value: String,
}

impl TextFieldOutlet {
    pub fn set_string_value(&mut self, value: impl Into<String>) {
        self.string_value = value.into();
    }

    pub fn string_value(&self) -> &str {
        &self.string_value
    }
}

/// Pure-Rust representation of an `NSButton` outlet (push button or checkbox).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonOutlet {
    pub title: String,
    pub tool_tip: String,
    pub enabled: bool,
    pub state: i64,
}

impl Default for ButtonOutlet {
    fn default() -> Self {
        Self {
            title: String::new(),
            tool_tip: String::new(),
            enabled: true,
            state: 0,
        }
    }
}

impl ButtonOutlet {
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn set_state(&mut self, state: i64) {
        self.state = state;
    }
}

/// Pure-Rust representation of `VLCHotkeyChangeWindow` outlet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HotkeyChangeWindowOutlet {
    pub title: String,
    pub is_open: bool,
    pub is_modal: bool,
}

impl HotkeyChangeWindowOutlet {
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    pub fn run_modal(&mut self) {
        self.is_open = true;
        self.is_modal = true;
    }

    pub fn close_modal(&mut self) {
        self.is_modal = false;
        self.is_open = false;
    }
}

/// Pure-Rust representation of an `NSTableView` outlet (`listbox`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableViewOutlet {
    pub action_column_header: String,
    pub shortcut_column_header: String,
    pub selected_row: Option<usize>,
    pub clicked_row: isize,
    pub reload_count: usize,
}

impl TableViewOutlet {
    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }
}

/// A single configurable VLC hotkey row managed by the preferences controller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyEntry {
    pub name: String,
    pub description: String,
    pub shortcut: String,
}

impl HotkeyEntry {
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        shortcut: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            shortcut: shortcut.into(),
        }
    }
}

/// Protocol contract mirroring `VLCSimplePreferencesPane`.
pub trait VlcSimplePreferencesPane {
    fn setup_controls(&mut self);
    fn reset_controls(&mut self);
    fn save_changed_settings(&mut self) -> VlcResult<()>;
}

/// Protocol contract mirroring `NSTableViewDataSource` methods used by the hotkey table.
pub trait TableViewDataSource {
    fn number_of_rows_in_table_view(&self) -> usize;
    fn table_view_object_value_for_column(
        &self,
        column_identifier: &str,
        row_index: usize,
    ) -> VlcResult<String>;
}

/// Protocol contract mirroring `VLCHotkeyChangeWindowDelegate`.
pub trait VlcHotkeyChangeWindowDelegate {
    fn change_hotkey_to(&mut self, key: &str) -> bool;
}

/// Pure-Rust port of `@interface VLCHotkeyPreferencesController`.
///
/// Mirrors the 11 `IBOutlet` properties declared in `VLCHotkeyPreferencesController.h`
/// along with the backing hotkey table model and modal key-capture state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcHotkeyPreferencesController {
    /// `@property (readwrite, strong) IBOutlet NSView *view;`
    pub view: ViewOutlet,
    /// `@property (readwrite, strong) IBOutlet VLCHotkeyChangeWindow *changeWindow;`
    pub change_window: HotkeyChangeWindowOutlet,
    /// `@property (readwrite, weak) IBOutlet NSTextField *changeLabel;`
    pub change_label: TextFieldOutlet,
    /// `@property (readwrite, weak) IBOutlet NSTextField *changeKeysLabel;`
    pub change_keys_label: TextFieldOutlet,
    /// `@property (readwrite, weak) IBOutlet NSTextField *changeTakenLabel;`
    pub change_taken_label: TextFieldOutlet,
    /// `@property (readwrite, weak) IBOutlet NSTextField *descriptionLabel;`
    pub description_label: TextFieldOutlet,
    /// `@property (readwrite, weak) IBOutlet NSButton *changeCancelButton;`
    pub change_cancel_button: ButtonOutlet,
    /// `@property (readwrite, weak) IBOutlet NSButton *changeOKButton;`
    pub change_ok_button: ButtonOutlet,
    /// `@property (readwrite, weak) IBOutlet NSButton *changeClearButton;`
    pub change_clear_button: ButtonOutlet,
    /// `@property (readwrite, weak) IBOutlet NSTableView *listbox;`
    pub listbox: TableViewOutlet,
    /// `@property (readwrite, weak) IBOutlet NSButton *mediaKeysCheckbox;`
    pub media_keys_checkbox: ButtonOutlet,

    entries: Vec<HotkeyEntry>,
    saved_entries: Vec<HotkeyEntry>,
    saved_media_keys_state: i64,
    hotkey_changed: bool,
    key_in_transition: Option<String>,
}

/// Exact Objective-C type alias for callers referencing `VLCHotkeyPreferencesController`.
pub type VLCHotkeyPreferencesController = VlcHotkeyPreferencesController;

impl VlcHotkeyPreferencesController {
    /// Creates a new uninitialized controller with default outlets.
    pub fn new() -> Self {
        Self::default()
    }

    /// Populates the controller's baseline hotkey list and media-keys preference state.
    pub fn load_entries(&mut self, entries: Vec<HotkeyEntry>, media_keys_state: i64) {
        self.saved_entries = entries.clone();
        self.entries = entries;
        self.saved_media_keys_state = media_keys_state;
        self.media_keys_checkbox.set_state(media_keys_state);
        self.hotkey_changed = false;
        self.key_in_transition = None;
        self.listbox.selected_row = None;
        self.listbox.clicked_row = -1;
        self.listbox.reload_data();
    }

    /// Returns the current hotkey entries.
    pub fn entries(&self) -> &[HotkeyEntry] {
        &self.entries
    }

    /// Returns the last saved/committed hotkey entries.
    pub fn saved_entries(&self) -> &[HotkeyEntry] {
        &self.saved_entries
    }

    /// Returns `true` when unsaved hotkey or media-key edits are pending.
    pub fn has_unsaved_changes(&self) -> bool {
        self.hotkey_changed
    }

    /// Returns the pending key combination captured in the modal sheet, if any.
    pub fn key_in_transition(&self) -> Option<&str> {
        self.key_in_transition.as_deref()
    }

    /// Opens the modal change-hotkey dialog for `row_index` (mirrors `hotkeyTableDoubleClick:`).
    pub fn begin_change_for_row(&mut self, row_index: usize) -> VlcResult<()> {
        let entry = self
            .entries
            .get(row_index)
            .ok_or_else(|| VlcError::InvalidArg(format!("row index {row_index} out of bounds")))?;

        self.listbox.selected_row = Some(row_index);
        self.listbox.clicked_row = row_index as isize;
        self.key_in_transition = None;
        self.change_label
            .set_string_value(format!("Press new keys for\n\"{}\"", entry.description));
        self.change_keys_label
            .set_string_value(format_osx_key_string(&entry.shortcut));
        self.change_taken_label.set_string_value("");
        self.change_window.run_modal();
        Ok(())
    }

    /// Commits `key_in_transition` to the selected row and clears any conflicting shortcut
    /// (mirrors `_changeOKButton` handling in `hotkeySettingChanged:`).
    pub fn confirm_hotkey_change(&mut self) -> VlcResult<()> {
        let Some(new_key) = self.key_in_transition.take() else {
            self.change_window.close_modal();
            return Err(VlcError::InvalidArg(
                "internal error prevented the hotkey switch: no key in transition".to_string(),
            ));
        };

        let row = self
            .listbox
            .selected_row
            .ok_or_else(|| VlcError::InvalidArg("no hotkey row selected".to_string()))?;
        if row >= self.entries.len() {
            self.change_window.close_modal();
            return Err(VlcError::InvalidArg(format!("row index {row} out of bounds")));
        }

        let alt_key = new_key.replace('-', "+");
        for entry in &mut self.entries {
            if entry.shortcut == new_key || entry.shortcut == alt_key {
                entry.shortcut.clear();
            }
        }
        self.entries[row].shortcut = new_key;
        self.hotkey_changed = true;
        self.change_window.close_modal();
        self.listbox.reload_data();
        Ok(())
    }

    /// Clears the shortcut for the currently selected row (mirrors `_changeClearButton`).
    pub fn clear_selected_hotkey(&mut self) -> VlcResult<()> {
        let row = self
            .listbox
            .selected_row
            .ok_or_else(|| VlcError::InvalidArg("no hotkey row selected".to_string()))?;
        let entry = self
            .entries
            .get_mut(row)
            .ok_or_else(|| VlcError::InvalidArg(format!("row index {row} out of bounds")))?;

        entry.shortcut.clear();
        self.hotkey_changed = true;
        self.key_in_transition = None;
        self.change_window.close_modal();
        self.listbox.reload_data();
        Ok(())
    }

    /// Cancels the modal change-hotkey dialog without modifying entries (mirrors `_changeCancelButton`).
    pub fn cancel_hotkey_change(&mut self) {
        self.key_in_transition = None;
        self.change_window.close_modal();
    }

    /// Updates the media-keys checkbox state and marks preferences dirty if changed.
    pub fn set_media_keys_state(&mut self, state: i64) {
        if self.media_keys_checkbox.state != state {
            self.media_keys_checkbox.set_state(state);
            self.hotkey_changed = true;
        }
    }

    /// Checks whether `key` is forbidden by macOS system shortcuts or empty.
    pub fn is_non_useable_key(key: &str) -> bool {
        key.is_empty() || HOTKEYS_NON_USEABLE_KEYS.contains(&key)
    }

    fn find_conflict_description(&self, key: &str) -> Option<&str> {
        let alt_key = key.replace('-', "+");
        self.entries
            .iter()
            .find(|entry| entry.shortcut == key || entry.shortcut == alt_key)
            .map(|entry| entry.description.as_str())
    }
}

impl VlcSimplePreferencesPane for VlcHotkeyPreferencesController {
    fn setup_controls(&mut self) {
        self.change_window.set_title("Change Hotkey");
        self.change_cancel_button.set_title("Cancel");
        self.change_ok_button.set_title("OK");
        self.change_clear_button.set_title("Clear");
        self.description_label
            .set_string_value("Double-click an action to change the associated hotkey:");
        self.listbox.action_column_header = "Action".to_string();
        self.listbox.shortcut_column_header = "Shortcut".to_string();
        self.media_keys_checkbox
            .set_title("Control playback with media keys");
    }

    fn reset_controls(&mut self) {
        self.entries = self.saved_entries.clone();
        self.media_keys_checkbox
            .set_state(self.saved_media_keys_state);
        self.hotkey_changed = false;
        self.key_in_transition = None;
        self.change_window.close_modal();
        self.listbox.reload_data();
    }

    fn save_changed_settings(&mut self) -> VlcResult<()> {
        if self.hotkey_changed {
            self.saved_entries = self.entries.clone();
            self.saved_media_keys_state = self.media_keys_checkbox.state;
            self.hotkey_changed = false;
        }
        Ok(())
    }
}

impl TableViewDataSource for VlcHotkeyPreferencesController {
    fn number_of_rows_in_table_view(&self) -> usize {
        self.entries.len()
    }

    fn table_view_object_value_for_column(
        &self,
        column_identifier: &str,
        row_index: usize,
    ) -> VlcResult<String> {
        let entry = self
            .entries
            .get(row_index)
            .ok_or_else(|| VlcError::InvalidArg(format!("row index {row_index} out of bounds")))?;

        match column_identifier {
            HOTKEY_COLUMN_ACTION => Ok(entry.description.clone()),
            HOTKEY_COLUMN_SHORTCUT => Ok(format_osx_key_string(&entry.shortcut)),
            other => Err(VlcError::InvalidArg(format!(
                "unknown TableColumn identifier ({other})"
            ))),
        }
    }
}

impl VlcHotkeyChangeWindowDelegate for VlcHotkeyPreferencesController {
    fn change_hotkey_to(&mut self, key: &str) -> bool {
        if Self::is_non_useable_key(key) {
            self.change_keys_label.set_string_value("Invalid combination");
            self.change_taken_label.set_string_value(
                "Regrettably, these keys cannot be assigned as hotkey shortcuts.",
            );
            self.change_ok_button.set_enabled(false);
            return false;
        }

        self.change_keys_label
            .set_string_value(format_osx_key_string(key));
        if let Some(taken_by) = self.find_conflict_description(key) {
            self.change_taken_label.set_string_value(format!(
                "This combination is already taken by \"{taken_by}\"."
            ));
        } else {
            self.change_taken_label.set_string_value("");
        }
        self.change_ok_button.set_enabled(true);
        self.key_in_transition = Some(key.to_string());
        true
    }
}

/// Formats an internal VLC macOS key string (e.g. `"Command-Shift-p"`) for display.
pub fn format_osx_key_string(key: &str) -> String {
    if key.is_empty() {
        return String::new();
    }
    key.replace("Command-", "⌘")
        .replace("Shift-", "⇧")
        .replace("Alt-", "⌥")
        .replace("Ctrl-", "⌃")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_controller() -> VlcHotkeyPreferencesController {
        let mut ctrl = VlcHotkeyPreferencesController::new();
        ctrl.setup_controls();
        ctrl.load_entries(
            vec![
                HotkeyEntry::new("key-play-pause", "Play/Pause", "Space"),
                HotkeyEntry::new("key-stop", "Stop", "s"),
                HotkeyEntry::new("key-fullscreen", "Fullscreen", "Command-f"),
            ],
            1,
        );
        ctrl
    }

    #[test]
    fn setup_and_table_data_source_match_outlets() {
        let ctrl = sample_controller();
        assert_eq!(ctrl.change_window.title, "Change Hotkey");
        assert_eq!(ctrl.change_cancel_button.title, "Cancel");
        assert_eq!(ctrl.change_ok_button.title, "OK");
        assert_eq!(ctrl.change_clear_button.title, "Clear");
        assert_eq!(ctrl.listbox.action_column_header, "Action");
        assert_eq!(ctrl.listbox.shortcut_column_header, "Shortcut");
        assert_eq!(ctrl.number_of_rows_in_table_view(), 3);
        assert_eq!(
            ctrl.table_view_object_value_for_column(HOTKEY_COLUMN_ACTION, 0)
                .unwrap(),
            "Play/Pause"
        );
        assert_eq!(
            ctrl.table_view_object_value_for_column(HOTKEY_COLUMN_SHORTCUT, 2)
                .unwrap(),
            "⌘f"
        );
        assert!(
            ctrl.table_view_object_value_for_column("unknown", 0)
                .is_err()
        );
    }

    #[test]
    fn rejects_non_useable_mac_shortcuts() {
        let mut ctrl = sample_controller();
        ctrl.begin_change_for_row(0).unwrap();
        assert!(ctrl.change_window.is_modal);

        assert!(!ctrl.change_hotkey_to("Command-c"));
        assert!(!ctrl.change_ok_button.enabled);
        assert_eq!(ctrl.change_keys_label.string_value(), "Invalid combination");

        assert!(!ctrl.change_hotkey_to(""));
        assert!(!ctrl.change_ok_button.enabled);
    }

    #[test]
    fn reassigns_conflicting_shortcut_and_saves_or_resets() {
        let mut ctrl = sample_controller();
        ctrl.begin_change_for_row(0).unwrap();

        assert!(ctrl.change_hotkey_to("s"));
        assert!(ctrl.change_ok_button.enabled);
        assert_eq!(
            ctrl.change_taken_label.string_value(),
            "This combination is already taken by \"Stop\"."
        );

        ctrl.confirm_hotkey_change().unwrap();
        assert!(!ctrl.change_window.is_modal);
        assert!(ctrl.has_unsaved_changes());
        assert_eq!(ctrl.entries()[0].shortcut, "s");
        assert_eq!(ctrl.entries()[1].shortcut, "");

        // Reset restores saved entries; then re-apply and save.
        ctrl.reset_controls();
        assert!(!ctrl.has_unsaved_changes());
        assert_eq!(ctrl.entries()[0].shortcut, "Space");
        assert_eq!(ctrl.entries()[1].shortcut, "s");

        ctrl.begin_change_for_row(1).unwrap();
        assert!(ctrl.change_hotkey_to("Command-k"));
        ctrl.confirm_hotkey_change().unwrap();
        ctrl.set_media_keys_state(0);
        ctrl.save_changed_settings().unwrap();
        assert!(!ctrl.has_unsaved_changes());
        assert_eq!(ctrl.saved_entries()[1].shortcut, "Command-k");
        assert_eq!(ctrl.media_keys_checkbox.state, 0);
    }

    #[test]
    fn clear_and_cancel_modal_flows() {
        let mut ctrl = sample_controller();
        ctrl.begin_change_for_row(2).unwrap();
        ctrl.cancel_hotkey_change();
        assert!(!ctrl.change_window.is_open);
        assert_eq!(ctrl.entries()[2].shortcut, "Command-f");

        ctrl.begin_change_for_row(2).unwrap();
        ctrl.clear_selected_hotkey().unwrap();
        assert_eq!(ctrl.entries()[2].shortcut, "");
        assert!(ctrl.has_unsaved_changes());
    }
}
