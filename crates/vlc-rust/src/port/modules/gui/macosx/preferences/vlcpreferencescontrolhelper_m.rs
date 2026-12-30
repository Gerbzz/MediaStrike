//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/preferences/VLCPreferencesControlHelper.m`
//! (and its interface `VLCPreferencesControlHelper.h`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2008-2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, David Fuhrmann, Serhii Bykov
//! - Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later),
//!   consistent with VLC's LGPL-2.1-or-later / GPL-2.0-or-later codebase.
//!
//! This module provides preference UI control setup and persistence helpers
//! (`setupButton:forStringList:`, `setupButton:forModuleList:`,
//! `setupButton:forBoolValue:`, `setupField:forOption:`,
//! `setupButton:forIntList:`, `saveIntList:forOption:`, and
//! `saveStringList:forOption:`) decoupled from AppKit via pure-Rust control and
//! configuration store abstractions.

use std::collections::HashMap;

use crate::prelude::*;

/// Value attached as the represented object of a preference menu item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepresentedValue {
    String(String),
    Int(i64),
}

/// An entry in a popup button menu (`NSMenuItem` or separator item).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PopUpMenuItem {
    /// Regular selectable menu item with display title and represented value.
    Item {
        title: String,
        represented: Option<RepresentedValue>,
    },
    /// Visual separator (`[NSMenuItem separatorItem]`) produced when choice text is `""`.
    Separator,
}

impl PopUpMenuItem {
    /// Creates a new regular menu item with a title and represented value.
    pub fn new(title: impl Into<String>, represented: Option<RepresentedValue>) -> Self {
        Self::Item {
            title: title.into(),
            represented,
        }
    }

    /// Returns the represented value if this is a regular item.
    pub fn represented_object(&self) -> Option<&RepresentedValue> {
        match self {
            Self::Item { represented, .. } => represented.as_ref(),
            Self::Separator => None,
        }
    }

    /// Returns the item title if this is a regular item.
    pub fn title(&self) -> Option<&str> {
        match self {
            Self::Item { title, .. } => Some(title.as_str()),
            Self::Separator => None,
        }
    }
}

/// Pure-Rust representation of an `NSPopUpButton` preference control.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PopUpButton {
    items: Vec<PopUpMenuItem>,
    selected_index: Option<usize>,
    tool_tip: Option<String>,
}

impl PopUpButton {
    /// Creates an empty popup button control.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns all menu items currently in the popup button.
    pub fn items(&self) -> &[PopUpMenuItem] {
        &self.items
    }

    /// Returns the index of the currently selected item, if any.
    pub fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    /// Returns the currently selected menu item, if any.
    pub fn selected_item(&self) -> Option<&PopUpMenuItem> {
        self.selected_index.and_then(|idx| self.items.get(idx))
    }

    /// Returns the tooltip assigned to this control, if any.
    pub fn tool_tip(&self) -> Option<&str> {
        self.tool_tip.as_deref()
    }
}

/// Pure-Rust representation of a boolean `NSButton` preference control.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoolButton {
    state: i64,
    tool_tip: Option<String>,
}

impl BoolButton {
    /// Creates a boolean button initialized to the off (`0`) state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the raw integer control state (`0` for off, non-zero for on).
    pub fn state(&self) -> i64 {
        self.state
    }

    /// Returns `true` when the button state is non-zero.
    pub fn is_checked(&self) -> bool {
        self.state != 0
    }

    /// Returns the tooltip assigned to this control, if any.
    pub fn tool_tip(&self) -> Option<&str> {
        self.tool_tip.as_deref()
    }
}

/// Pure-Rust representation of an `NSTextField` preference control.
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

    /// Returns the current text value.
    pub fn string_value(&self) -> &str {
        &self.string_value
    }

    /// Returns the tooltip assigned to this control, if any.
    pub fn tool_tip(&self) -> Option<&str> {
        self.tool_tip.as_deref()
    }
}

/// Abstraction over a popup menu button (`NSPopUpButton`).
pub trait PopUpControl {
    fn remove_all_items(&mut self);
    fn add_item(&mut self, item: PopUpMenuItem);
    fn select_last_item(&mut self);
    fn selected_represented_object(&self) -> Option<&RepresentedValue>;
    fn set_tool_tip(&mut self, tool_tip: &str);
}

impl PopUpControl for PopUpButton {
    fn remove_all_items(&mut self) {
        self.items.clear();
        self.selected_index = None;
    }

    fn add_item(&mut self, item: PopUpMenuItem) {
        self.items.push(item);
    }

    fn select_last_item(&mut self) {
        if let Some(last_idx) = self.items.len().checked_sub(1) {
            if !matches!(self.items[last_idx], PopUpMenuItem::Separator) {
                self.selected_index = Some(last_idx);
            }
        }
    }

    fn selected_represented_object(&self) -> Option<&RepresentedValue> {
        self.selected_item()
            .and_then(PopUpMenuItem::represented_object)
    }

    fn set_tool_tip(&mut self, tool_tip: &str) {
        self.tool_tip = Some(tool_tip.to_owned());
    }
}

/// Abstraction over a boolean toggle button (`NSButton`).
pub trait BoolButtonControl {
    fn set_state(&mut self, state: i64);
    fn set_tool_tip(&mut self, tool_tip: &str);
}

impl BoolButtonControl for BoolButton {
    fn set_state(&mut self, state: i64) {
        self.state = state;
    }

    fn set_tool_tip(&mut self, tool_tip: &str) {
        self.tool_tip = Some(tool_tip.to_owned());
    }
}

/// Abstraction over a text input field (`NSTextField`).
pub trait TextFieldControl {
    fn set_string_value(&mut self, value: &str);
    fn set_tool_tip(&mut self, tool_tip: &str);
}

impl TextFieldControl for TextField {
    fn set_string_value(&mut self, value: &str) {
        self.string_value = value.to_owned();
    }

    fn set_tool_tip(&mut self, tool_tip: &str) {
        self.tool_tip = Some(tool_tip.to_owned());
    }
}

/// A single string-list or module-list choice entry returned by `config_GetPszChoices`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringChoice {
    pub value: Option<String>,
    pub text: Option<String>,
}

/// A single integer-list choice entry returned by `config_GetIntChoices`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntChoice {
    pub value: i64,
    pub text: Option<String>,
}

/// Snapshot of a `module_config_t` option descriptor and its current value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModuleConfigItem {
    pub name: String,
    pub label: Option<String>,
    pub longtext: Option<String>,
    pub string_value: Option<String>,
    pub int_value: i64,
    pub string_choices: Vec<StringChoice>,
    pub int_choices: Vec<IntChoice>,
}

/// Interface mirroring VLC's `vlc_configuration.h` / `vlc_plugin.h` functions
/// consumed by `VLCPreferencesControlHelper`.
pub trait PreferencesConfigBackend {
    /// Mirrors `config_FindConfig(name)`.
    fn find_config(&self, name: &str) -> Option<&ModuleConfigItem>;

    /// Mirrors `config_GetPszChoices(name, &values, &texts)`.
    fn get_psz_choices(&self, name: &str) -> VlcResult<Vec<StringChoice>>;

    /// Mirrors `config_GetIntChoices(name, &values, &texts)`.
    fn get_int_choices(&self, name: &str) -> VlcResult<Vec<IntChoice>>;

    /// Mirrors `config_GetInt(name)`.
    fn get_int(&self, name: &str) -> i64;

    /// Mirrors `config_GetPsz(name)`.
    fn get_psz(&self, name: &str) -> Option<String>;

    /// Mirrors `config_GetLabel(name)`.
    fn get_label(&self, name: &str) -> Option<String>;

    /// Mirrors `config_PutInt(name, val)`.
    fn put_int(&mut self, name: &str, value: i64);

    /// Mirrors `config_PutPsz(name, val)`.
    fn put_psz(&mut self, name: &str, value: &str);
}

/// Self-contained in-memory configuration store implementing [`PreferencesConfigBackend`].
#[derive(Debug, Clone, Default)]
pub struct MemoryPreferencesConfig {
    items: HashMap<String, ModuleConfigItem>,
    fail_choices_for: Vec<String>,
}

impl MemoryPreferencesConfig {
    /// Creates an empty in-memory configuration store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or replaces a configuration item definition.
    pub fn insert(&mut self, item: ModuleConfigItem) {
        self.items.insert(item.name.clone(), item);
    }

    /// Marks an option name so `get_psz_choices` / `get_int_choices` returns an error,
    /// mirroring negative return values from `config_GetPszChoices` / `config_GetIntChoices`.
    pub fn simulate_choices_error(&mut self, name: impl Into<String>) {
        self.fail_choices_for.push(name.into());
    }
}

impl PreferencesConfigBackend for MemoryPreferencesConfig {
    fn find_config(&self, name: &str) -> Option<&ModuleConfigItem> {
        self.items.get(name)
    }

    fn get_psz_choices(&self, name: &str) -> VlcResult<Vec<StringChoice>> {
        if self.fail_choices_for.iter().any(|n| n == name) {
            return Err(VlcError::Generic(format!(
                "Cannot get choices for {name}"
            )));
        }
        let item = self
            .items
            .get(name)
            .ok_or_else(|| VlcError::NotFound(format!("config option {name} not found")))?;
        Ok(item.string_choices.clone())
    }

    fn get_int_choices(&self, name: &str) -> VlcResult<Vec<IntChoice>> {
        if self.fail_choices_for.iter().any(|n| n == name) {
            return Err(VlcError::Generic(format!(
                "Cannot get choices for {name}"
            )));
        }
        let item = self
            .items
            .get(name)
            .ok_or_else(|| VlcError::NotFound(format!("config option {name} not found")))?;
        Ok(item.int_choices.clone())
    }

    fn get_int(&self, name: &str) -> i64 {
        self.items.get(name).map_or(0, |item| item.int_value)
    }

    fn get_psz(&self, name: &str) -> Option<String> {
        self.items
            .get(name)
            .and_then(|item| item.string_value.clone())
    }

    fn get_label(&self, name: &str) -> Option<String> {
        self.items.get(name).and_then(|item| item.label.clone())
    }

    fn put_int(&mut self, name: &str, value: i64) {
        let entry = self
            .items
            .entry(name.to_owned())
            .or_insert_with(|| ModuleConfigItem {
                name: name.to_owned(),
                ..ModuleConfigItem::default()
            });
        entry.int_value = value;
    }

    fn put_psz(&mut self, name: &str, value: &str) {
        let entry = self
            .items
            .entry(name.to_owned())
            .or_insert_with(|| ModuleConfigItem {
                name: name.to_owned(),
                ..ModuleConfigItem::default()
            });
        entry.string_value = Some(value.to_owned());
    }
}

/// Pure-Rust equivalent of the Objective-C `VLCPreferencesControlHelper` class.
pub struct VlcPreferencesControlHelper;

impl VlcPreferencesControlHelper {
    /// Port of `+ (void)setupButton:(NSPopUpButton *)object forStringList:(const char *)name`.
    pub fn setup_button_for_string_list<P, C>(
        object: &mut P,
        config: &C,
        name: &str,
    ) -> VlcResult<()>
    where
        P: PopUpControl,
        C: PreferencesConfigBackend,
    {
        object.remove_all_items();

        let p_item = config
            .find_config(name)
            .ok_or_else(|| VlcError::NotFound(format!("missing config item: {name}")))?;

        let choices = config.get_psz_choices(name)?;

        for choice in choices {
            let (Some(text), Some(value)) = (choice.text, choice.value) else {
                continue;
            };

            if !text.is_empty() {
                let is_selected = p_item.string_value.as_deref() == Some(value.as_str());
                object.add_item(PopUpMenuItem::new(
                    text,
                    Some(RepresentedValue::String(value)),
                ));
                if is_selected {
                    object.select_last_item();
                }
            } else {
                object.add_item(PopUpMenuItem::Separator);
            }
        }

        if let Some(longtext) = p_item.longtext.as_deref() {
            object.set_tool_tip(longtext);
        }

        Ok(())
    }

    /// Port of `+ (void)setupButton:(NSPopUpButton *)object forModuleList:(const char *)name`.
    ///
    /// Just for clarification that the option represents a module list; delegates
    /// directly to [`Self::setup_button_for_string_list`].
    pub fn setup_button_for_module_list<P, C>(
        object: &mut P,
        config: &C,
        name: &str,
    ) -> VlcResult<()>
    where
        P: PopUpControl,
        C: PreferencesConfigBackend,
    {
        Self::setup_button_for_string_list(object, config, name)
    }

    /// Port of `+ (void)setupButton:(NSButton *)object forBoolValue:(const char *)name`.
    pub fn setup_button_for_bool_value<B, C>(object: &mut B, config: &C, name: &str)
    where
        B: BoolButtonControl,
        C: PreferencesConfigBackend,
    {
        object.set_state(config.get_int(name));
        if let Some(label) = config.get_label(name) {
            object.set_tool_tip(&label);
        }
    }

    /// Port of `+ (void)setupField:(NSTextField *)object forOption:(const char *)psz_option`.
    pub fn setup_field_for_option<F, C>(object: &mut F, config: &C, option: &str)
    where
        F: TextFieldControl,
        C: PreferencesConfigBackend,
    {
        let tmp = config.get_psz(option).unwrap_or_default();
        object.set_string_value(&tmp);
        if let Some(label) = config.get_label(option) {
            object.set_tool_tip(&label);
        }
    }

    /// Port of `+ (void)setupButton:(NSPopUpButton *)object forIntList:(const char *)name`.
    pub fn setup_button_for_int_list<P, C>(
        object: &mut P,
        config: &C,
        name: &str,
    ) -> VlcResult<()>
    where
        P: PopUpControl,
        C: PreferencesConfigBackend,
    {
        object.remove_all_items();

        let p_item = config
            .find_config(name)
            .ok_or_else(|| VlcError::NotFound(format!("missing config item: {name}")))?;

        let choices = config.get_int_choices(name)?;

        for choice in choices {
            let title = choice.text.unwrap_or_default();
            let is_selected = p_item.int_value == choice.value;
            object.add_item(PopUpMenuItem::new(
                title,
                Some(RepresentedValue::Int(choice.value)),
            ));
            if is_selected {
                object.select_last_item();
            }
        }

        if let Some(longtext) = p_item.longtext.as_deref() {
            object.set_tool_tip(longtext);
        }

        Ok(())
    }

    /// Port of `+ (void)saveIntList:(NSPopUpButton *)object forOption:(const char *)name`.
    pub fn save_int_list<P, C>(object: &P, config: &mut C, name: &str)
    where
        P: PopUpControl,
        C: PreferencesConfigBackend,
    {
        if let Some(RepresentedValue::Int(value)) = object.selected_represented_object() {
            config.put_int(name, *value);
        }
    }

    /// Port of `+ (void)saveStringList:(NSPopUpButton *)object forOption:(const char *)name`.
    pub fn save_string_list<P, C>(object: &P, config: &mut C, name: &str)
    where
        P: PopUpControl,
        C: PreferencesConfigBackend,
    {
        if let Some(RepresentedValue::String(value)) = object.selected_represented_object() {
            config.put_psz(name, value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_config() -> MemoryPreferencesConfig {
        let mut cfg = MemoryPreferencesConfig::new();
        cfg.insert(ModuleConfigItem {
            name: "aout".to_owned(),
            label: Some("Audio output module".to_owned()),
            longtext: Some("Selects the audio output plugin".to_owned()),
            string_value: Some("auhal".to_owned()),
            string_choices: vec![
                StringChoice {
                    value: Some("any".to_owned()),
                    text: Some("Automatic".to_owned()),
                },
                StringChoice {
                    value: Some("".to_owned()),
                    text: Some("".to_owned()),
                },
                StringChoice {
                    value: None,
                    text: Some("Skipped".to_owned()),
                },
                StringChoice {
                    value: Some("auhal".to_owned()),
                    text: Some("CoreAudio (auhal)".to_owned()),
                },
            ],
            ..ModuleConfigItem::default()
        });
        cfg.insert(ModuleConfigItem {
            name: "verbose".to_owned(),
            label: Some("Verbosity".to_owned()),
            longtext: Some("Logging verbosity level".to_owned()),
            int_value: 2,
            int_choices: vec![
                IntChoice {
                    value: 0,
                    text: Some("Errors".to_owned()),
                },
                IntChoice {
                    value: 1,
                    text: Some("Warnings".to_owned()),
                },
                IntChoice {
                    value: 2,
                    text: Some("Debug".to_owned()),
                },
            ],
            ..ModuleConfigItem::default()
        });
        cfg.insert(ModuleConfigItem {
            name: "fullscreen".to_owned(),
            label: Some("Fullscreen video output".to_owned()),
            int_value: 1,
            ..ModuleConfigItem::default()
        });
        cfg.insert(ModuleConfigItem {
            name: "snapshot-path".to_owned(),
            label: Some("Video snapshot directory".to_owned()),
            string_value: Some("/tmp/snapshots".to_owned()),
            ..ModuleConfigItem::default()
        });
        cfg
    }

    #[test]
    fn setup_and_save_string_and_module_list() {
        let mut cfg = sample_config();
        let mut popup = PopUpButton::new();
        popup.add_item(PopUpMenuItem::new("stale", None));

        VlcPreferencesControlHelper::setup_button_for_module_list(&mut popup, &cfg, "aout")
            .expect("setup_button_for_module_list should succeed");

        assert_eq!(popup.items().len(), 3);
        assert_eq!(popup.items()[1], PopUpMenuItem::Separator);
        assert_eq!(popup.selected_index(), Some(2));
        assert_eq!(
            popup.selected_item().and_then(PopUpMenuItem::title),
            Some("CoreAudio (auhal)")
        );
        assert_eq!(popup.tool_tip(), Some("Selects the audio output plugin"));

        popup.selected_index = Some(0);
        VlcPreferencesControlHelper::save_string_list(&popup, &mut cfg, "aout");
        assert_eq!(cfg.get_psz("aout").as_deref(), Some("any"));

        // Selecting a separator must not overwrite the configuration value.
        popup.selected_index = Some(1);
        VlcPreferencesControlHelper::save_string_list(&popup, &mut cfg, "aout");
        assert_eq!(cfg.get_psz("aout").as_deref(), Some("any"));
    }

    #[test]
    fn setup_and_save_int_list() {
        let mut cfg = sample_config();
        let mut popup = PopUpButton::new();

        VlcPreferencesControlHelper::setup_button_for_int_list(&mut popup, &cfg, "verbose")
            .expect("setup_button_for_int_list should succeed");

        assert_eq!(popup.items().len(), 3);
        assert_eq!(popup.selected_index(), Some(2));
        assert_eq!(popup.tool_tip(), Some("Logging verbosity level"));

        popup.selected_index = Some(0);
        VlcPreferencesControlHelper::save_int_list(&popup, &mut cfg, "verbose");
        assert_eq!(cfg.get_int("verbose"), 0);
    }

    #[test]
    fn setup_bool_button_and_text_field() {
        let cfg = sample_config();
        let mut check = BoolButton::new();
        VlcPreferencesControlHelper::setup_button_for_bool_value(&mut check, &cfg, "fullscreen");
        assert!(check.is_checked());
        assert_eq!(check.state(), 1);
        assert_eq!(check.tool_tip(), Some("Fullscreen video output"));

        let mut field = TextField::new();
        VlcPreferencesControlHelper::setup_field_for_option(&mut field, &cfg, "snapshot-path");
        assert_eq!(field.string_value(), "/tmp/snapshots");
        assert_eq!(field.tool_tip(), Some("Video snapshot directory"));

        let mut missing_field = TextField::new();
        missing_field.set_string_value("old");
        VlcPreferencesControlHelper::setup_field_for_option(&mut missing_field, &cfg, "unset");
        assert_eq!(missing_field.string_value(), "");
    }

    #[test]
    fn error_handling_for_missing_option_and_failed_choices() {
        let mut cfg = sample_config();
        cfg.simulate_choices_error("aout");
        let mut popup = PopUpButton::new();

        let err_missing =
            VlcPreferencesControlHelper::setup_button_for_string_list(&mut popup, &cfg, "unknown")
                .unwrap_err();
        assert!(matches!(err_missing, VlcError::NotFound(_)));

        let err_choices =
            VlcPreferencesControlHelper::setup_button_for_string_list(&mut popup, &cfg, "aout")
                .unwrap_err();
        assert!(matches!(err_choices, VlcError::Generic(_)));
    }
}
