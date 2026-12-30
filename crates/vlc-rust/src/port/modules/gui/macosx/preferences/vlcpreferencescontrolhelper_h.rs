//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/preferences/VLCPreferencesControlHelper.h`.
//!
//! Upstream file: `modules/gui/macosx/preferences/VLCPreferencesControlHelper.h`
//! Copyright (C) 2008-2019 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne, David Fuhrmann, Serhii Bykov
//! License: GPL-2.0-or-later (preserving upstream VLC macOS GUI provenance).
//!
//! Provides the pure-Rust control-setup and persistence contract for Cocoa-style
//! preference controls (`NSPopUpButton`, `NSButton`, `NSTextField`) backed by VLC
//! module configuration options (`module_config_t` / `config_*` APIs).

use std::collections::HashMap;

use crate::prelude::*;

/// Value stored in a Cocoa menu item's `representedObject` for preference pop-up buttons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuRepresentedObject {
    /// String option value (for string-list and module-list preferences).
    String(String),
    /// Integer option value (for integer-list preferences).
    Int(i64),
}

/// Entry inside a pop-up button's menu (`NSMenuItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PopUpMenuItem {
    /// Standard selectable item with display title and associated represented value.
    Item {
        title: String,
        represented_object: MenuRepresentedObject,
    },
    /// Visual separator (`[NSMenuItem separatorItem]`), emitted when a string choice text is `""`.
    Separator,
}

impl PopUpMenuItem {
    /// Returns the item's represented object if this is a standard selectable item.
    pub fn represented_object(&self) -> Option<&MenuRepresentedObject> {
        match self {
            Self::Item { represented_object, .. } => Some(represented_object),
            Self::Separator => None,
        }
    }

    /// Returns the item's display title if this is a standard selectable item.
    pub fn title(&self) -> Option<&str> {
        match self {
            Self::Item { title, .. } => Some(title.as_str()),
            Self::Separator => None,
        }
    }
}

/// Pure-Rust representation of an `NSPopUpButton` preferences control.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PopUpButton {
    items: Vec<PopUpMenuItem>,
    selected_index: Option<usize>,
    tool_tip: Option<String>,
}

impl PopUpButton {
    /// Creates an empty pop-up button control.
    pub fn new() -> Self {
        Self::default()
    }

    /// Removes all items and clears selection (`[object removeAllItems]`).
    pub fn remove_all_items(&mut self) {
        self.items.clear();
        self.selected_index = None;
    }

    /// Appends a menu item and returns its index.
    pub fn add_item(&mut self, item: PopUpMenuItem) -> usize {
        self.items.push(item);
        self.items.len() - 1
    }

    /// Appends a separator item (`[NSMenuItem separatorItem]`).
    pub fn add_separator(&mut self) -> usize {
        self.add_item(PopUpMenuItem::Separator)
    }

    /// Selects the item at `index` if valid and non-separator.
    pub fn select_index(&mut self, index: usize) -> VlcResult<()> {
        match self.items.get(index) {
            Some(PopUpMenuItem::Item { .. }) => {
                self.selected_index = Some(index);
                Ok(())
            }
            Some(PopUpMenuItem::Separator) => Err(VlcError::InvalidArg(
                "cannot select a separator menu item".to_string(),
            )),
            None => Err(VlcError::InvalidArg(format!(
                "menu index {index} out of bounds"
            ))),
        }
    }

    /// Selects the most recently appended item if it is selectable (`[object selectItem:[object lastItem]]`).
    pub fn select_last_item(&mut self) -> VlcResult<()> {
        if self.items.is_empty() {
            return Err(VlcError::NotFound("pop-up menu has no items".to_string()));
        }
        self.select_index(self.items.len() - 1)
    }

    /// Returns the currently selected item, if any (`object.selectedItem`).
    pub fn selected_item(&self) -> Option<&PopUpMenuItem> {
        self.selected_index.and_then(|idx| self.items.get(idx))
    }

    /// Returns the index of the currently selected item.
    pub fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    /// Returns all menu items.
    pub fn items(&self) -> &[PopUpMenuItem] {
        &self.items
    }

    /// Sets the control tooltip (`[object setToolTip:...]`).
    pub fn set_tool_tip(&mut self, tool_tip: Option<String>) {
        self.tool_tip = tool_tip;
    }

    /// Returns the control tooltip, if set.
    pub fn tool_tip(&self) -> Option<&str> {
        self.tool_tip.as_deref()
    }
}

/// Pure-Rust representation of an `NSButton` checkbox/toggle control.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToggleButton {
    state: bool,
    tool_tip: Option<String>,
}

impl ToggleButton {
    /// Creates a new toggle button with `state = false`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the button's boolean state (`[object setState:...]`).
    pub fn set_state(&mut self, state: bool) {
        self.state = state;
    }

    /// Returns the button's boolean state.
    pub fn state(&self) -> bool {
        self.state
    }

    /// Sets the control tooltip (`[object setToolTip:...]`).
    pub fn set_tool_tip(&mut self, tool_tip: Option<String>) {
        self.tool_tip = tool_tip;
    }

    /// Returns the control tooltip, if set.
    pub fn tool_tip(&self) -> Option<&str> {
        self.tool_tip.as_deref()
    }
}

/// Pure-Rust representation of an `NSTextField` preferences control.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextField {
    string_value: String,
    tool_tip: Option<String>,
}

impl TextField {
    /// Creates an empty text field control.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the field's string value (`[object setStringValue:...]`).
    pub fn set_string_value(&mut self, value: impl Into<String>) {
        self.string_value = value.into();
    }

    /// Returns the field's current string value.
    pub fn string_value(&self) -> &str {
        &self.string_value
    }

    /// Sets the control tooltip (`[object setToolTip:...]`).
    pub fn set_tool_tip(&mut self, tool_tip: Option<String>) {
        self.tool_tip = tool_tip;
    }

    /// Returns the control tooltip, if set.
    pub fn tool_tip(&self) -> Option<&str> {
        self.tool_tip.as_deref()
    }
}

/// String-choice entry returned by `config_GetPszChoices`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringChoice {
    pub value: String,
    pub text: String,
}

/// Integer-choice entry returned by `config_GetIntChoices`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntChoice {
    pub value: i64,
    pub text: String,
}

/// Typed option entry mirroring VLC's `module_config_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigOption {
    pub name: String,
    pub value: VlcValue,
    pub label: Option<String>,
    pub long_text: Option<String>,
    pub string_choices: Vec<StringChoice>,
    pub int_choices: Vec<IntChoice>,
}

impl ConfigOption {
    /// Creates a string or module-list option.
    pub fn string_option(
        name: impl Into<String>,
        value: impl Into<String>,
        choices: Vec<StringChoice>,
    ) -> Self {
        Self {
            name: name.into(),
            value: VlcValue::String(value.into()),
            label: None,
            long_text: None,
            string_choices: choices,
            int_choices: Vec::new(),
        }
    }

    /// Creates an integer-list option.
    pub fn int_option(
        name: impl Into<String>,
        value: i64,
        choices: Vec<IntChoice>,
    ) -> Self {
        Self {
            name: name.into(),
            value: VlcValue::Int(value),
            label: None,
            long_text: None,
            string_choices: Vec::new(),
            int_choices: choices,
        }
    }

    /// Creates a boolean option (stored as bool or integer in VLC config).
    pub fn bool_option(name: impl Into<String>, value: bool) -> Self {
        Self {
            name: name.into(),
            value: VlcValue::Bool(value),
            label: None,
            long_text: None,
            string_choices: Vec::new(),
            int_choices: Vec::new(),
        }
    }

    /// Attaches short label text (`config_GetLabel`).
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Attaches descriptive tooltip text (`psz_longtext`).
    pub fn with_long_text(mut self, long_text: impl Into<String>) -> Self {
        self.long_text = Some(long_text.into());
        self
    }
}

/// Abstract configuration store mirroring VLC's `vlc_configuration.h` option APIs.
pub trait ConfigStore {
    /// Looks up a configuration item by name (`config_FindConfig`).
    fn find_config(&self, name: &str) -> Option<&ConfigOption>;

    /// Returns string choices for `name` (`config_GetPszChoices`).
    fn get_string_choices(&self, name: &str) -> VlcResult<Vec<StringChoice>>;

    /// Returns integer choices for `name` (`config_GetIntChoices`).
    fn get_int_choices(&self, name: &str) -> VlcResult<Vec<IntChoice>>;

    /// Reads an integer or boolean option (`config_GetInt`).
    fn get_int(&self, name: &str) -> VlcResult<i64>;

    /// Reads a string option (`config_GetPsz`).
    fn get_string(&self, name: &str) -> VlcResult<Option<String>>;

    /// Returns the human-readable tooltip/label for `name` (`config_GetLabel`).
    fn get_label(&self, name: &str) -> Option<&str>;

    /// Persists an integer option value (`config_PutInt`).
    fn put_int(&mut self, name: &str, value: i64) -> VlcResult<()>;

    /// Persists a string option value (`config_PutPsz`).
    fn put_string(&mut self, name: &str, value: &str) -> VlcResult<()>;
}

/// In-memory [`ConfigStore`] implementation for pure-Rust preference panels and tests.
#[derive(Debug, Clone, Default)]
pub struct InMemoryConfigStore {
    options: HashMap<String, ConfigOption>,
}

impl InMemoryConfigStore {
    /// Creates an empty configuration store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers or replaces an option definition.
    pub fn insert(&mut self, option: ConfigOption) {
        self.options.insert(option.name.clone(), option);
    }
}

impl ConfigStore for InMemoryConfigStore {
    fn find_config(&self, name: &str) -> Option<&ConfigOption> {
        self.options.get(name)
    }

    fn get_string_choices(&self, name: &str) -> VlcResult<Vec<StringChoice>> {
        let opt = self
            .options
            .get(name)
            .ok_or_else(|| VlcError::NotFound(format!("config option '{name}' not found")))?;
        Ok(opt.string_choices.clone())
    }

    fn get_int_choices(&self, name: &str) -> VlcResult<Vec<IntChoice>> {
        let opt = self
            .options
            .get(name)
            .ok_or_else(|| VlcError::NotFound(format!("config option '{name}' not found")))?;
        Ok(opt.int_choices.clone())
    }

    fn get_int(&self, name: &str) -> VlcResult<i64> {
        let opt = self
            .options
            .get(name)
            .ok_or_else(|| VlcError::NotFound(format!("config option '{name}' not found")))?;
        match opt.value {
            VlcValue::Int(v) => Ok(v),
            VlcValue::Bool(b) => Ok(i64::from(b)),
            _ => Err(VlcError::BadVar),
        }
    }

    fn get_string(&self, name: &str) -> VlcResult<Option<String>> {
        let opt = self
            .options
            .get(name)
            .ok_or_else(|| VlcError::NotFound(format!("config option '{name}' not found")))?;
        match &opt.value {
            VlcValue::String(s) => Ok(Some(s.clone())),
            VlcValue::Void => Ok(None),
            _ => Err(VlcError::BadVar),
        }
    }

    fn get_label(&self, name: &str) -> Option<&str> {
        let opt = self.options.get(name)?;
        opt.long_text
            .as_deref()
            .or(opt.label.as_deref())
    }

    fn put_int(&mut self, name: &str, value: i64) -> VlcResult<()> {
        let opt = self
            .options
            .get_mut(name)
            .ok_or_else(|| VlcError::NotFound(format!("config option '{name}' not found")))?;
        match opt.value {
            VlcValue::Int(_) | VlcValue::Bool(_) => {
                opt.value = VlcValue::Int(value);
                Ok(())
            }
            _ => Err(VlcError::BadVar),
        }
    }

    fn put_string(&mut self, name: &str, value: &str) -> VlcResult<()> {
        let opt = self
            .options
            .get_mut(name)
            .ok_or_else(|| VlcError::NotFound(format!("config option '{name}' not found")))?;
        match opt.value {
            VlcValue::String(_) | VlcValue::Void => {
                opt.value = VlcValue::String(value.to_string());
                Ok(())
            }
            _ => Err(VlcError::BadVar),
        }
    }
}

/// Pure-Rust port of `@interface VLCPreferencesControlHelper`.
///
/// Mirrors every class method declared in `VLCPreferencesControlHelper.h`:
/// - `setupButton:forStringList:`
/// - `setupButton:forModuleList:`
/// - `setupButton:forIntList:`
/// - `setupButton:forBoolValue:`
/// - `setupField:forOption:`
/// - `saveIntList:forOption:`
/// - `saveStringList:forOption:`
#[derive(Debug, Default, Copy, Clone)]
pub struct VlcPreferencesControlHelper;

impl VlcPreferencesControlHelper {
    /// Port of `+ (void)setupButton:(NSPopUpButton *)object forStringList:(const char *)name;`.
    pub fn setup_button_for_string_list<C: ConfigStore>(
        config: &C,
        object: &mut PopUpButton,
        name: &str,
    ) -> VlcResult<()> {
        if name.is_empty() {
            return Err(VlcError::InvalidArg("option name must not be empty".to_string()));
        }

        object.remove_all_items();

        let item = config
            .find_config(name)
            .ok_or_else(|| VlcError::NotFound(format!("config option '{name}' not found")))?;
        let current_value = match &item.value {
            VlcValue::String(s) => Some(s.as_str()),
            VlcValue::Void => None,
            _ => return Err(VlcError::BadVar),
        };
        let long_text = item.long_text.clone();

        let choices = config.get_string_choices(name)?;
        for choice in choices {
            if choice.text.is_empty() {
                object.add_separator();
            } else {
                let is_selected = current_value == Some(choice.value.as_str());
                object.add_item(PopUpMenuItem::Item {
                    title: choice.text,
                    represented_object: MenuRepresentedObject::String(choice.value),
                });
                if is_selected {
                    object.select_last_item()?;
                }
            }
        }

        if let Some(tip) = long_text {
            object.set_tool_tip(Some(tip));
        }

        Ok(())
    }

    /// Port of `+ (void)setupButton:(NSPopUpButton *)object forModuleList:(const char *)name;`.
    ///
    /// Upstream delegates directly to `setupButton:forStringList:` to clarify module-list intent.
    pub fn setup_button_for_module_list<C: ConfigStore>(
        config: &C,
        object: &mut PopUpButton,
        name: &str,
    ) -> VlcResult<()> {
        Self::setup_button_for_string_list(config, object, name)
    }

    /// Port of `+ (void)setupButton:(NSPopUpButton *)object forIntList:(const char *)name;`.
    pub fn setup_button_for_int_list<C: ConfigStore>(
        config: &C,
        object: &mut PopUpButton,
        name: &str,
    ) -> VlcResult<()> {
        if name.is_empty() {
            return Err(VlcError::InvalidArg("option name must not be empty".to_string()));
        }

        object.remove_all_items();

        let item = config
            .find_config(name)
            .ok_or_else(|| VlcError::NotFound(format!("config option '{name}' not found")))?;
        let current_value = match item.value {
            VlcValue::Int(v) => v,
            VlcValue::Bool(b) => i64::from(b),
            _ => return Err(VlcError::BadVar),
        };
        let long_text = item.long_text.clone();

        let choices = config.get_int_choices(name)?;
        for choice in choices {
            let is_selected = current_value == choice.value;
            object.add_item(PopUpMenuItem::Item {
                title: choice.text,
                represented_object: MenuRepresentedObject::Int(choice.value),
            });
            if is_selected {
                object.select_last_item()?;
            }
        }

        if let Some(tip) = long_text {
            object.set_tool_tip(Some(tip));
        }

        Ok(())
    }

    /// Port of `+ (void)setupButton:(NSButton *)object forBoolValue:(const char *)name;`.
    pub fn setup_button_for_bool_value<C: ConfigStore>(
        config: &C,
        object: &mut ToggleButton,
        name: &str,
    ) -> VlcResult<()> {
        if name.is_empty() {
            return Err(VlcError::InvalidArg("option name must not be empty".to_string()));
        }

        let state = config.get_int(name)? != 0;
        object.set_state(state);
        object.set_tool_tip(config.get_label(name).map(str::to_string));
        Ok(())
    }

    /// Port of `+ (void)setupField:(NSTextField *)object forOption:(const char *)name;`.
    pub fn setup_field_for_option<C: ConfigStore>(
        config: &C,
        object: &mut TextField,
        name: &str,
    ) -> VlcResult<()> {
        if name.is_empty() {
            return Err(VlcError::InvalidArg("option name must not be empty".to_string()));
        }

        let val = config.get_string(name)?.unwrap_or_default();
        object.set_string_value(val);
        object.set_tool_tip(config.get_label(name).map(str::to_string));
        Ok(())
    }

    /// Port of `+ (void)saveIntList:(NSPopUpButton *)object forOption:(const char *)name;`.
    pub fn save_int_list_for_option<C: ConfigStore>(
        config: &mut C,
        object: &PopUpButton,
        name: &str,
    ) -> VlcResult<()> {
        if name.is_empty() {
            return Err(VlcError::InvalidArg("option name must not be empty".to_string()));
        }

        let Some(selected) = object.selected_item() else {
            return Ok(());
        };
        match selected.represented_object() {
            Some(MenuRepresentedObject::Int(value)) => config.put_int(name, *value),
            Some(MenuRepresentedObject::String(_)) => Err(VlcError::BadVar),
            None => Ok(()),
        }
    }

    /// Port of `+ (void)saveStringList:(NSPopUpButton *)object forOption:(const char *)name;`.
    pub fn save_string_list_for_option<C: ConfigStore>(
        config: &mut C,
        object: &PopUpButton,
        name: &str,
    ) -> VlcResult<()> {
        if name.is_empty() {
            return Err(VlcError::InvalidArg("option name must not be empty".to_string()));
        }

        let Some(selected) = object.selected_item() else {
            return Ok(());
        };
        match selected.represented_object() {
            Some(MenuRepresentedObject::String(value)) => config.put_string(name, value),
            Some(MenuRepresentedObject::Int(_)) => Err(VlcError::BadVar),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_and_save_string_and_module_list_preserves_separators_and_selection() {
        let mut store = InMemoryConfigStore::new();
        store.insert(
            ConfigOption::string_option(
                "vout",
                "caopengllayer",
                vec![
                    StringChoice {
                        value: "any".to_string(),
                        text: "Automatic".to_string(),
                    },
                    StringChoice {
                        value: "".to_string(),
                        text: "".to_string(),
                    },
                    StringChoice {
                        value: "caopengllayer".to_string(),
                        text: "CoreAnimation OpenGL".to_string(),
                    },
                ],
            )
            .with_long_text("Video output module"),
        );

        let mut popup = PopUpButton::new();
        popup.add_item(PopUpMenuItem::Item {
            title: "stale".to_string(),
            represented_object: MenuRepresentedObject::String("stale".to_string()),
        });

        VlcPreferencesControlHelper::setup_button_for_module_list(&store, &mut popup, "vout")
            .unwrap();

        assert_eq!(popup.items().len(), 3);
        assert_eq!(popup.items()[1], PopUpMenuItem::Separator);
        assert_eq!(popup.selected_index(), Some(2));
        assert_eq!(popup.tool_tip(), Some("Video output module"));

        popup.select_index(0).unwrap();
        VlcPreferencesControlHelper::save_string_list_for_option(&mut store, &popup, "vout")
            .unwrap();
        assert_eq!(store.get_string("vout").unwrap().as_deref(), Some("any"));
    }

    #[test]
    fn setup_and_save_int_list_round_trips_selection() {
        let mut store = InMemoryConfigStore::new();
        store.insert(
            ConfigOption::int_option(
                "deinterlace",
                -1,
                vec![
                    IntChoice {
                        value: 0,
                        text: "Off".to_string(),
                    },
                    IntChoice {
                        value: -1,
                        text: "Automatic".to_string(),
                    },
                    IntChoice {
                        value: 1,
                        text: "On".to_string(),
                    },
                ],
            )
            .with_long_text("Deinterlacing mode"),
        );

        let mut popup = PopUpButton::new();
        VlcPreferencesControlHelper::setup_button_for_int_list(&store, &mut popup, "deinterlace")
            .unwrap();

        assert_eq!(popup.selected_index(), Some(1));
        assert_eq!(
            popup.selected_item().and_then(PopUpMenuItem::represented_object),
            Some(&MenuRepresentedObject::Int(-1))
        );

        popup.select_index(2).unwrap();
        VlcPreferencesControlHelper::save_int_list_for_option(&mut store, &popup, "deinterlace")
            .unwrap();
        assert_eq!(store.get_int("deinterlace").unwrap(), 1);
    }

    #[test]
    fn setup_bool_button_and_text_field_apply_value_and_label() {
        let mut store = InMemoryConfigStore::new();
        store.insert(
            ConfigOption::bool_option("fullscreen", true)
                .with_label("Start video in fullscreen mode"),
        );
        store.insert(
            ConfigOption::string_option("snapshot-path", "/tmp/snaps", Vec::new())
                .with_label("Directory where snapshots are saved"),
        );

        let mut toggle = ToggleButton::new();
        VlcPreferencesControlHelper::setup_button_for_bool_value(
            &store,
            &mut toggle,
            "fullscreen",
        )
        .unwrap();
        assert!(toggle.state());
        assert_eq!(toggle.tool_tip(), Some("Start video in fullscreen mode"));

        let mut field = TextField::new();
        VlcPreferencesControlHelper::setup_field_for_option(&store, &mut field, "snapshot-path")
            .unwrap();
        assert_eq!(field.string_value(), "/tmp/snaps");
        assert_eq!(
            field.tool_tip(),
            Some("Directory where snapshots are saved")
        );
    }

    #[test]
    fn error_handling_on_missing_or_mismatched_options() {
        let mut store = InMemoryConfigStore::new();
        store.insert(ConfigOption::int_option("num", 42, Vec::new()));

        let mut popup = PopUpButton::new();
        assert!(matches!(
            VlcPreferencesControlHelper::setup_button_for_string_list(&store, &mut popup, "missing"),
            Err(VlcError::NotFound(_))
        ));
        assert!(matches!(
            VlcPreferencesControlHelper::setup_button_for_string_list(&store, &mut popup, "num"),
            Err(VlcError::BadVar)
        ));

        // Saving with no selected item is a safe no-op matching upstream `if (value)`.
        assert_eq!(
            VlcPreferencesControlHelper::save_int_list_for_option(&mut store, &popup, "num"),
            Ok(())
        );
    }
}
