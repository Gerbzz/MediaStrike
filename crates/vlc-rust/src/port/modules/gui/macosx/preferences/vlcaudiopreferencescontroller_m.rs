//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/preferences/VLCAudioPreferencesController.m`
//! (with interface definitions from `VLCAudioPreferencesController.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/preferences/VLCAudioPreferencesController.m`
//! - Copyright (C) 2008-2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, David Fuhrmann, Serhii Bykov
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (project crate license: LGPL-2.1-or-later)

use std::collections::{HashMap, HashSet};

#[allow(unused_imports)]
use crate::prelude::*;

/// Default audio output software gain (`AOUT_VOLUME_DEFAULT` from `include/vlc_aout.h`).
pub const AOUT_VOLUME_DEFAULT: i32 = 256;

/// Maximum audio output software gain (`AOUT_VOLUME_MAX` from `include/vlc_aout.h`).
pub const AOUT_VOLUME_MAX: i32 = 512;

/// UI volume scale corresponding to `AOUT_VOLUME_MAX` (`200%` in macOS audio preferences).
pub const VOLUME_UI_SCALE: i32 = 200;

/// UI volume value displayed when `"volume-save"` is enabled (`100%`).
pub const VOLUME_DEFAULT_UI_VALUE: i32 = 100;

/// Matrix tag value representing "Always reset audio start level to:".
pub const AUTOSAVE_VOL_RESET_TAG: i32 = 1;

/// Matrix tag value representing "Keep audio level between sessions".
pub const AUTOSAVE_VOL_KEEP_TAG: i32 = 0;

/// Upstream VLC configuration keys and module identifiers used by `VLCAudioPreferencesController`.
pub const OPT_AUDIO: &str = "audio";
pub const OPT_VOLUME_SAVE: &str = "volume-save";
pub const OPT_AUHAL_VOLUME: &str = "auhal-volume";
pub const OPT_AUDIO_LANGUAGE: &str = "audio-language";
pub const OPT_AUDIO_VISUAL: &str = "audio-visual";
pub const OPT_LASTFM_USERNAME: &str = "lastfm-username";
pub const OPT_LASTFM_PASSWORD: &str = "lastfm-password";
pub const MODULE_AUDIOSCROBBLER: &str = "audioscrobbler";

/// Upstream localized control strings set in `-[VLCAudioPreferencesController setupControls]`.
pub const LABEL_EFFECTS_BOX: &str = "Audio Effects";
pub const LABEL_ENABLE_AUDIO: &str = "Enable audio";
pub const LABEL_GENERAL_BOX: &str = "General Audio";
pub const LABEL_PREFERRED_AUDIO_LANG: &str = "Preferred Audio language";
pub const LABEL_ENABLE_LASTFM: &str = "Enable Last.fm submissions";
pub const LABEL_PASSWORD: &str = "Password";
pub const LABEL_USERNAME: &str = "Username";
pub const LABEL_VISUALIZATION: &str = "Visualization";
pub const LABEL_AUTOSAVE_VOL_YES: &str = "Keep audio level between sessions";
pub const LABEL_AUTOSAVE_VOL_NO: &str = "Always reset audio start level to:";

/// Control on/off state mirroring AppKit's `NSControlStateValue`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ControlState {
    #[default]
    Off = 0,
    On = 1,
}

impl ControlState {
    /// Creates a `ControlState` from a boolean.
    pub const fn from_bool(value: bool) -> Self {
        if value { Self::On } else { Self::Off }
    }

    /// Creates a `ControlState` from a VLC integer config value (`0` -> `Off`, non-zero -> `On`).
    pub const fn from_int(value: i64) -> Self {
        if value != 0 { Self::On } else { Self::Off }
    }

    /// Returns `true` when the state is `On`.
    pub const fn is_on(self) -> bool {
        matches!(self, Self::On)
    }

    /// Returns `1` for `On` and `0` for `Off`.
    pub const fn as_int(self) -> i64 {
        match self {
            Self::Off => 0,
            Self::On => 1,
        }
    }
}

/// Pure-Rust representation of an `NSBox` title container.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BoxControl {
    pub title: String,
}

/// Pure-Rust representation of an `NSButton` checkbox control.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CheckboxControl {
    pub title: String,
    pub state: ControlState,
    pub enabled: bool,
}

impl Default for CheckboxControl {
    fn default() -> Self {
        Self {
            title: String::new(),
            state: ControlState::Off,
            enabled: true,
        }
    }
}

/// Pure-Rust representation of an `NSButtonCell` inside an `NSMatrix`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ButtonCellControl {
    pub title: String,
    pub state: ControlState,
}

/// Pure-Rust representation of a static label `NSTextField`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LabelControl {
    pub string_value: String,
}

/// Pure-Rust representation of an editable `NSTextField` or `NSSecureTextField`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TextFieldControl {
    pub string_value: String,
    pub enabled: bool,
}

impl Default for TextFieldControl {
    fn default() -> Self {
        Self {
            string_value: String::new(),
            enabled: true,
        }
    }
}

/// Pure-Rust representation of an integer-valued numeric `NSTextField` or `NSSlider`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct IntValueControl {
    pub int_value: i32,
    pub enabled: bool,
}

impl Default for IntValueControl {
    fn default() -> Self {
        Self {
            int_value: 0,
            enabled: true,
        }
    }
}

/// An entry in an `NSPopUpButton` backed by a VLC module/string list.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PopUpOptionItem {
    pub title: String,
    pub value: String,
}

impl PopUpOptionItem {
    pub fn new(title: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            value: value.into(),
        }
    }
}

/// Pure-Rust representation of an `NSPopUpButton`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PopUpButtonControl {
    pub items: Vec<PopUpOptionItem>,
    pub selected_index: Option<usize>,
    pub enabled: bool,
}

impl Default for PopUpButtonControl {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            selected_index: None,
            enabled: true,
        }
    }
}

impl PopUpButtonControl {
    /// Returns the currently selected item value, if any.
    pub fn selected_value(&self) -> Option<&str> {
        self.selected_index
            .and_then(|idx| self.items.get(idx))
            .map(|item| item.value.as_str())
    }

    /// Selects the first item whose `value` matches `target`.
    pub fn select_by_value(&mut self, target: &str) -> bool {
        if let Some(pos) = self.items.iter().position(|item| item.value == target) {
            self.selected_index = Some(pos);
            true
        } else {
            false
        }
    }
}

/// Pure-Rust representation of the `_autosavevolMatrix` radio group (`NSMatrix`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AutosaveVolumeMatrix {
    pub selected_tag: i32,
}

impl Default for AutosaveVolumeMatrix {
    fn default() -> Self {
        Self {
            selected_tag: AUTOSAVE_VOL_KEEP_TAG,
        }
    }
}

/// Identifies the UI control that triggered `audio_setting_changed`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AudioControlSender {
    EnableCheckbox,
    LangTextField,
    VisualPopup,
    VolSlider,
    VolTextField,
    LastCheckbox,
    AutosaveVolMatrix,
    Other,
}

/// Lifecycle contract matching Objective-C `@protocol VLCSimplePreferencesPane`.
pub trait VlcSimplePreferencesPane {
    fn setup_controls(&mut self);
    fn reset_controls(&mut self, backend: &dyn AudioPreferencesBackend);
    fn save_changed_settings(&mut self, backend: &mut dyn AudioPreferencesBackend);
}

/// Abstraction over VLC config, object variables, modules, and interface management
/// (`vlc_configuration.h`, `vlc_variables.h`, `vlc_modules.h`, `vlc_interface.h`,
/// and `VLCPreferencesControlHelper`).
pub trait AudioPreferencesBackend {
    /// Mirrors `config_GetInt(name)`.
    fn config_get_int(&self, name: &str) -> i64;
    /// Mirrors `config_PutInt(name, val)`.
    fn config_put_int(&mut self, name: &str, val: i64);
    /// Mirrors `config_GetPsz(name)`.
    fn config_get_psz(&self, name: &str) -> Option<String>;
    /// Mirrors `config_PutPsz(name, val)`.
    fn config_put_psz(&mut self, name: &str, val: &str);
    /// Mirrors `var_InheritInteger(getIntf(), name)`.
    fn var_inherit_integer(&self, name: &str) -> i64;
    /// Mirrors `var_SetBool(getIntf(), name, val)`.
    fn var_set_bool(&mut self, name: &str, val: bool);
    /// Mirrors `module_exists(name)`.
    fn module_exists(&self, name: &str) -> bool;
    /// Mirrors `config_ExistIntf(name)`.
    fn config_exist_intf(&self, name: &str) -> bool;
    /// Mirrors `config_AddIntf(name)`.
    fn config_add_intf(&mut self, name: &str);
    /// Mirrors `config_RemoveIntf(name)`.
    fn config_remove_intf(&mut self, name: &str);
    /// Mirrors module-list enumeration for `+[VLCPreferencesControlHelper setupButton:forModuleList:]`.
    fn list_modules_for_option(&self, name: &str) -> Vec<PopUpOptionItem>;

    /// Translates localization keys (`_NS(...)`). Defaults to returning the key verbatim.
    fn localized(&self, key: &str) -> String {
        key.to_owned()
    }
}

/// Deterministic in-memory implementation of [`AudioPreferencesBackend`] for
/// headless execution and unit verification.
#[derive(Debug, Clone, Default)]
pub struct InMemoryAudioPreferencesStore {
    pub configs: HashMap<String, VlcValue>,
    pub intf_vars: HashMap<String, VlcValue>,
    pub available_modules: HashSet<String>,
    pub active_intfs: HashSet<String>,
    pub module_lists: HashMap<String, Vec<PopUpOptionItem>>,
}

impl InMemoryAudioPreferencesStore {
    /// Creates an empty store with standard VLC audio defaults.
    pub fn with_vlc_defaults() -> Self {
        let mut store = Self::default();
        store.configs.insert(OPT_AUDIO.to_owned(), VlcValue::Int(1));
        store.configs.insert(OPT_VOLUME_SAVE.to_owned(), VlcValue::Int(1));
        store.configs.insert(
            OPT_AUHAL_VOLUME.to_owned(),
            VlcValue::Int(i64::from(AOUT_VOLUME_DEFAULT)),
        );
        store
            .configs
            .insert(OPT_AUDIO_LANGUAGE.to_owned(), VlcValue::String(String::new()));
        store
            .configs
            .insert(OPT_AUDIO_VISUAL.to_owned(), VlcValue::String("none".to_owned()));
        store
            .intf_vars
            .insert(OPT_AUHAL_VOLUME.to_owned(), VlcValue::Int(i64::from(AOUT_VOLUME_DEFAULT)));
        store.intf_vars.insert(OPT_VOLUME_SAVE.to_owned(), VlcValue::Bool(true));
        store.module_lists.insert(
            OPT_AUDIO_VISUAL.to_owned(),
            vec![
                PopUpOptionItem::new("Default", "none"),
                PopUpOptionItem::new("Spectrometer", "spectrometer"),
                PopUpOptionItem::new("Scope", "scope"),
            ],
        );
        store
    }

    /// Reads a typed config value if present, returning [`VlcError::NoVar`] otherwise.
    pub fn get_config_value(&self, name: &str) -> VlcResult<&VlcValue> {
        self.configs.get(name).ok_or(VlcError::NoVar)
    }
}

impl AudioPreferencesBackend for InMemoryAudioPreferencesStore {
    fn config_get_int(&self, name: &str) -> i64 {
        match self.configs.get(name) {
            Some(VlcValue::Int(v)) => *v,
            Some(VlcValue::Bool(b)) => i64::from(*b),
            _ => 0,
        }
    }

    fn config_put_int(&mut self, name: &str, val: i64) {
        self.configs.insert(name.to_owned(), VlcValue::Int(val));
    }

    fn config_get_psz(&self, name: &str) -> Option<String> {
        match self.configs.get(name) {
            Some(VlcValue::String(s)) => Some(s.clone()),
            _ => None,
        }
    }

    fn config_put_psz(&mut self, name: &str, val: &str) {
        self.configs
            .insert(name.to_owned(), VlcValue::String(val.to_owned()));
    }

    fn var_inherit_integer(&self, name: &str) -> i64 {
        match self.intf_vars.get(name) {
            Some(VlcValue::Int(v)) => *v,
            Some(VlcValue::Bool(b)) => i64::from(*b),
            _ => self.config_get_int(name),
        }
    }

    fn var_set_bool(&mut self, name: &str, val: bool) {
        self.intf_vars.insert(name.to_owned(), VlcValue::Bool(val));
    }

    fn module_exists(&self, name: &str) -> bool {
        self.available_modules.contains(name)
    }

    fn config_exist_intf(&self, name: &str) -> bool {
        self.active_intfs.contains(name)
    }

    fn config_add_intf(&mut self, name: &str) {
        self.active_intfs.insert(name.to_owned());
    }

    fn config_remove_intf(&mut self, name: &str) {
        self.active_intfs.remove(name);
    }

    fn list_modules_for_option(&self, name: &str) -> Vec<PopUpOptionItem> {
        self.module_lists.get(name).cloned().unwrap_or_default()
    }
}

/// Converts a raw `auhal-volume` integer (`0..=AOUT_VOLUME_MAX`) to the macOS
/// preferences UI scale (`0..=VOLUME_UI_SCALE`), matching:
/// `i = i * 200. / AOUT_VOLUME_MAX;`.
pub fn auhal_volume_to_ui(auhal_volume: i64) -> i32 {
    ((auhal_volume as f64) * (VOLUME_UI_SCALE as f64) / (AOUT_VOLUME_MAX as f64)) as i32
}

/// Converts a macOS preferences UI volume value (`0..=VOLUME_UI_SCALE`) back to
/// `auhal-volume` units, matching:
/// `([_volTextField intValue] * AOUT_VOLUME_MAX) / 200`.
pub const fn ui_volume_to_auhal(ui_volume: i32) -> i64 {
    (ui_volume as i64 * AOUT_VOLUME_MAX as i64) / VOLUME_UI_SCALE as i64
}

/// Controller for the macOS Audio simple preferences pane
/// (`VLCAudioPreferencesController`).
#[derive(Debug, Clone, Default)]
pub struct VlcAudioPreferencesController {
    pub effects_box: BoxControl,
    pub enable_checkbox: CheckboxControl,
    pub general_box: BoxControl,
    pub lang_text_field: TextFieldControl,
    pub lang_label: LabelControl,
    pub last_box: BoxControl,
    pub last_checkbox: CheckboxControl,
    pub lastpwd_secure_text_field: TextFieldControl,
    pub lastpwd_label: LabelControl,
    pub lastuser_text_field: TextFieldControl,
    pub lastuser_label: LabelControl,
    pub visual_popup: PopUpButtonControl,
    pub visual_label: LabelControl,
    pub vol_text_field: IntValueControl,
    pub vol_slider: IntValueControl,
    pub autosavevol_matrix: AutosaveVolumeMatrix,
    pub autosavevol_yes_button_cell: ButtonCellControl,
    pub autosavevol_no_button_cell: ButtonCellControl,
    audio_setting_changed: bool,
}

impl VlcAudioPreferencesController {
    /// Creates a new `VlcAudioPreferencesController` with default control states.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` if any setting has been modified since the last reset or save.
    pub const fn is_dirty(&self) -> bool {
        self.audio_setting_changed
    }

    /// Updates control titles using the backend's localization function (mirrors `setupControls`).
    pub fn setup_controls_with_backend(&mut self, backend: &dyn AudioPreferencesBackend) {
        self.effects_box.title = backend.localized(LABEL_EFFECTS_BOX);
        self.enable_checkbox.title = backend.localized(LABEL_ENABLE_AUDIO);
        self.general_box.title = backend.localized(LABEL_GENERAL_BOX);
        self.lang_label.string_value = backend.localized(LABEL_PREFERRED_AUDIO_LANG);
        self.last_checkbox.title = backend.localized(LABEL_ENABLE_LASTFM);
        self.lastpwd_label.string_value = backend.localized(LABEL_PASSWORD);
        self.lastuser_label.string_value = backend.localized(LABEL_USERNAME);
        self.visual_label.string_value = backend.localized(LABEL_VISUALIZATION);
        self.autosavevol_yes_button_cell.title = backend.localized(LABEL_AUTOSAVE_VOL_YES);
        self.autosavevol_no_button_cell.title = backend.localized(LABEL_AUTOSAVE_VOL_NO);
    }

    /// Updates the autosave volume radio matrix selection (`AUTOSAVE_VOL_KEEP_TAG` or
    /// `AUTOSAVE_VOL_RESET_TAG`) and fires `audio_setting_changed(AudioControlSender::AutosaveVolMatrix)`.
    pub fn select_autosave_volume_tag(&mut self, tag: i32) {
        self.autosavevol_matrix.selected_tag = tag;
        let keep = tag != AUTOSAVE_VOL_RESET_TAG;
        self.autosavevol_yes_button_cell.state = ControlState::from_bool(keep);
        self.autosavevol_no_button_cell.state = ControlState::from_bool(!keep);
        self.audio_setting_changed(AudioControlSender::AutosaveVolMatrix);
    }

    /// Mirrors `- (IBAction)audioSettingChanged:(id)sender`.
    pub fn audio_setting_changed(&mut self, sender: AudioControlSender) {
        match sender {
            AudioControlSender::VolSlider => {
                self.vol_text_field.int_value = self.vol_slider.int_value;
            }
            AudioControlSender::VolTextField => {
                self.vol_slider.int_value = self.vol_text_field.int_value;
            }
            AudioControlSender::LastCheckbox => {
                let enabled = self.last_checkbox.state == ControlState::On;
                self.lastpwd_secure_text_field.enabled = enabled;
                self.lastuser_text_field.enabled = enabled;
            }
            AudioControlSender::AutosaveVolMatrix => {
                let enable_volume_slider =
                    self.autosavevol_matrix.selected_tag == AUTOSAVE_VOL_RESET_TAG;
                self.vol_text_field.enabled = enable_volume_slider;
                self.vol_slider.enabled = enable_volume_slider;
            }
            AudioControlSender::EnableCheckbox
            | AudioControlSender::LangTextField
            | AudioControlSender::VisualPopup
            | AudioControlSender::Other => {}
        }

        self.audio_setting_changed = true;
    }

    /// Mirrors `- (void)controlTextDidChange:(NSNotification *)notification`.
    pub fn control_text_did_change(&mut self) {
        self.audio_setting_changed = true;
    }

    fn setup_button_for_bool(
        button: &mut CheckboxControl,
        backend: &dyn AudioPreferencesBackend,
        option: &str,
    ) {
        button.state = ControlState::from_int(backend.config_get_int(option));
    }

    fn setup_field_for_option(
        field: &mut TextFieldControl,
        backend: &dyn AudioPreferencesBackend,
        option: &str,
    ) {
        field.string_value = backend.config_get_psz(option).unwrap_or_default();
    }

    fn setup_button_for_module_list(
        popup: &mut PopUpButtonControl,
        backend: &dyn AudioPreferencesBackend,
        option: &str,
    ) {
        popup.items = backend.list_modules_for_option(option);
        popup.selected_index = None;
        if let Some(current) = backend.config_get_psz(option) {
            if !popup.select_by_value(&current) && !popup.items.is_empty() {
                popup.selected_index = Some(0);
            }
        } else if !popup.items.is_empty() {
            popup.selected_index = Some(0);
        }
    }

    fn save_string_list(
        popup: &PopUpButtonControl,
        backend: &mut dyn AudioPreferencesBackend,
        option: &str,
    ) {
        let val = popup.selected_value().unwrap_or("");
        backend.config_put_psz(option, val);
    }
}

impl VlcSimplePreferencesPane for VlcAudioPreferencesController {
    /// Mirrors `- (void)setupControls`.
    fn setup_controls(&mut self) {
        self.effects_box.title = LABEL_EFFECTS_BOX.to_owned();
        self.enable_checkbox.title = LABEL_ENABLE_AUDIO.to_owned();
        self.general_box.title = LABEL_GENERAL_BOX.to_owned();
        self.lang_label.string_value = LABEL_PREFERRED_AUDIO_LANG.to_owned();
        self.last_checkbox.title = LABEL_ENABLE_LASTFM.to_owned();
        self.lastpwd_label.string_value = LABEL_PASSWORD.to_owned();
        self.lastuser_label.string_value = LABEL_USERNAME.to_owned();
        self.visual_label.string_value = LABEL_VISUALIZATION.to_owned();
        self.autosavevol_yes_button_cell.title = LABEL_AUTOSAVE_VOL_YES.to_owned();
        self.autosavevol_no_button_cell.title = LABEL_AUTOSAVE_VOL_NO.to_owned();
    }

    /// Mirrors `- (void)resetControls`.
    fn reset_controls(&mut self, backend: &dyn AudioPreferencesBackend) {
        Self::setup_button_for_bool(&mut self.enable_checkbox, backend, OPT_AUDIO);

        if backend.config_get_int(OPT_VOLUME_SAVE) != 0 {
            self.autosavevol_yes_button_cell.state = ControlState::On;
            self.autosavevol_no_button_cell.state = ControlState::Off;
            self.autosavevol_matrix.selected_tag = AUTOSAVE_VOL_KEEP_TAG;
            self.vol_text_field.enabled = false;
            self.vol_slider.enabled = false;

            self.vol_slider.int_value = VOLUME_DEFAULT_UI_VALUE;
            self.vol_text_field.int_value = VOLUME_DEFAULT_UI_VALUE;
        } else {
            self.autosavevol_yes_button_cell.state = ControlState::Off;
            self.autosavevol_no_button_cell.state = ControlState::On;
            self.autosavevol_matrix.selected_tag = AUTOSAVE_VOL_RESET_TAG;
            self.vol_text_field.enabled = true;
            self.vol_slider.enabled = true;

            let vol = auhal_volume_to_ui(backend.var_inherit_integer(OPT_AUHAL_VOLUME));
            self.vol_slider.int_value = vol;
            self.vol_text_field.int_value = vol;
        }

        Self::setup_field_for_option(&mut self.lang_text_field, backend, OPT_AUDIO_LANGUAGE);
        Self::setup_button_for_module_list(&mut self.visual_popup, backend, OPT_AUDIO_VISUAL);

        /* Last.FM is optional */
        if backend.module_exists(MODULE_AUDIOSCROBBLER) {
            Self::setup_field_for_option(
                &mut self.lastuser_text_field,
                backend,
                OPT_LASTFM_USERNAME,
            );
            Self::setup_field_for_option(
                &mut self.lastpwd_secure_text_field,
                backend,
                OPT_LASTFM_PASSWORD,
            );

            if backend.config_exist_intf(MODULE_AUDIOSCROBBLER) {
                self.last_checkbox.state = ControlState::On;
                self.lastuser_text_field.enabled = true;
                self.lastpwd_secure_text_field.enabled = true;
            } else {
                self.last_checkbox.state = ControlState::Off;
                self.lastuser_text_field.enabled = false;
                self.lastpwd_secure_text_field.enabled = false;
            }
        } else {
            self.last_checkbox.enabled = false;
        }

        self.audio_setting_changed = false;
    }

    /// Mirrors `- (void)saveChangedSettings`.
    fn save_changed_settings(&mut self, backend: &mut dyn AudioPreferencesBackend) {
        if !self.audio_setting_changed {
            return;
        }

        backend.config_put_int(OPT_AUDIO, self.enable_checkbox.state.as_int());
        backend.config_put_int(OPT_VOLUME_SAVE, self.autosavevol_yes_button_cell.state.as_int());
        backend.var_set_bool(OPT_VOLUME_SAVE, self.autosavevol_yes_button_cell.state.is_on());

        if self.vol_text_field.enabled {
            backend.config_put_int(
                OPT_AUHAL_VOLUME,
                ui_volume_to_auhal(self.vol_text_field.int_value),
            );
        }

        backend.config_put_psz(OPT_AUDIO_LANGUAGE, &self.lang_text_field.string_value);
        Self::save_string_list(&self.visual_popup, backend, OPT_AUDIO_VISUAL);

        /* Last.FM is optional */
        if backend.module_exists(MODULE_AUDIOSCROBBLER) {
            self.last_checkbox.enabled = true;
            if self.last_checkbox.state == ControlState::On {
                backend.config_add_intf(MODULE_AUDIOSCROBBLER);
            } else {
                backend.config_remove_intf(MODULE_AUDIOSCROBBLER);
            }

            backend.config_put_psz(
                OPT_LASTFM_USERNAME,
                &self.lastuser_text_field.string_value,
            );
            backend.config_put_psz(
                OPT_LASTFM_PASSWORD,
                &self.lastpwd_secure_text_field.string_value,
            );
        } else {
            self.last_checkbox.enabled = false;
        }

        self.audio_setting_changed = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_setup_controls_sets_upstream_labels() {
        let mut ctrl = VlcAudioPreferencesController::new();
        ctrl.setup_controls();

        assert_eq!(ctrl.effects_box.title, "Audio Effects");
        assert_eq!(ctrl.enable_checkbox.title, "Enable audio");
        assert_eq!(ctrl.general_box.title, "General Audio");
        assert_eq!(ctrl.lang_label.string_value, "Preferred Audio language");
        assert_eq!(ctrl.last_checkbox.title, "Enable Last.fm submissions");
        assert_eq!(ctrl.lastpwd_label.string_value, "Password");
        assert_eq!(ctrl.lastuser_label.string_value, "Username");
        assert_eq!(ctrl.visual_label.string_value, "Visualization");
        assert_eq!(
            ctrl.autosavevol_yes_button_cell.title,
            "Keep audio level between sessions"
        );
        assert_eq!(
            ctrl.autosavevol_no_button_cell.title,
            "Always reset audio start level to:"
        );
    }

    #[test]
    fn test_reset_controls_volume_save_and_lastfm_branches() {
        let mut store = InMemoryAudioPreferencesStore::with_vlc_defaults();
        let mut ctrl = VlcAudioPreferencesController::new();
        ctrl.setup_controls();
        ctrl.reset_controls(&store);

        assert_eq!(ctrl.enable_checkbox.state, ControlState::On);
        assert_eq!(ctrl.autosavevol_yes_button_cell.state, ControlState::On);
        assert_eq!(ctrl.autosavevol_no_button_cell.state, ControlState::Off);
        assert!(!ctrl.vol_text_field.enabled);
        assert!(!ctrl.vol_slider.enabled);
        assert_eq!(ctrl.vol_slider.int_value, 100);
        assert_eq!(ctrl.vol_text_field.int_value, 100);
        assert!(!ctrl.last_checkbox.enabled);

        store.config_put_int(OPT_VOLUME_SAVE, 0);
        store
            .intf_vars
            .insert(OPT_AUHAL_VOLUME.to_owned(), VlcValue::Int(i64::from(AOUT_VOLUME_MAX)));
        store
            .available_modules
            .insert(MODULE_AUDIOSCROBBLER.to_owned());
        store.active_intfs.insert(MODULE_AUDIOSCROBBLER.to_owned());
        store.config_put_psz(OPT_LASTFM_USERNAME, "alice");
        store.config_put_psz(OPT_LASTFM_PASSWORD, "secret");

        ctrl.last_checkbox.enabled = true;
        ctrl.reset_controls(&store);

        assert_eq!(ctrl.autosavevol_yes_button_cell.state, ControlState::Off);
        assert_eq!(ctrl.autosavevol_no_button_cell.state, ControlState::On);
        assert!(ctrl.vol_text_field.enabled);
        assert!(ctrl.vol_slider.enabled);
        assert_eq!(ctrl.vol_slider.int_value, 200);
        assert_eq!(ctrl.vol_text_field.int_value, 200);
        assert_eq!(ctrl.last_checkbox.state, ControlState::On);
        assert!(ctrl.lastuser_text_field.enabled);
        assert!(ctrl.lastpwd_secure_text_field.enabled);
        assert_eq!(ctrl.lastuser_text_field.string_value, "alice");
        assert_eq!(ctrl.lastpwd_secure_text_field.string_value, "secret");
    }

    #[test]
    fn test_audio_setting_changed_and_save_roundtrip() {
        let mut store = InMemoryAudioPreferencesStore::with_vlc_defaults();
        store
            .available_modules
            .insert(MODULE_AUDIOSCROBBLER.to_owned());

        let mut ctrl = VlcAudioPreferencesController::new();
        ctrl.setup_controls();
        ctrl.reset_controls(&store);
        assert!(!ctrl.is_dirty());

        ctrl.select_autosave_volume_tag(AUTOSAVE_VOL_RESET_TAG);
        assert!(ctrl.vol_text_field.enabled);
        assert!(ctrl.vol_slider.enabled);

        ctrl.vol_slider.int_value = 150;
        ctrl.audio_setting_changed(AudioControlSender::VolSlider);
        assert_eq!(ctrl.vol_text_field.int_value, 150);

        ctrl.vol_text_field.int_value = 125;
        ctrl.audio_setting_changed(AudioControlSender::VolTextField);
        assert_eq!(ctrl.vol_slider.int_value, 125);

        ctrl.lang_text_field.string_value = "eng,jpn".to_owned();
        ctrl.control_text_did_change();
        assert!(ctrl.visual_popup.select_by_value("spectrometer"));
        ctrl.audio_setting_changed(AudioControlSender::VisualPopup);

        ctrl.last_checkbox.state = ControlState::On;
        ctrl.audio_setting_changed(AudioControlSender::LastCheckbox);
        assert!(ctrl.lastuser_text_field.enabled);
        assert!(ctrl.lastpwd_secure_text_field.enabled);
        ctrl.lastuser_text_field.string_value = "bob".to_owned();
        ctrl.lastpwd_secure_text_field.string_value = "hunter2".to_owned();

        assert!(ctrl.is_dirty());
        ctrl.save_changed_settings(&mut store);
        assert!(!ctrl.is_dirty());

        assert_eq!(store.config_get_int(OPT_VOLUME_SAVE), 0);
        assert_eq!(
            store.intf_vars.get(OPT_VOLUME_SAVE),
            Some(&VlcValue::Bool(false))
        );
        assert_eq!(store.config_get_int(OPT_AUHAL_VOLUME), (125 * 512) / 200);
        assert_eq!(
            store.config_get_psz(OPT_AUDIO_LANGUAGE).as_deref(),
            Some("eng,jpn")
        );
        assert_eq!(
            store.config_get_psz(OPT_AUDIO_VISUAL).as_deref(),
            Some("spectrometer")
        );
        assert!(store.config_exist_intf(MODULE_AUDIOSCROBBLER));
        assert_eq!(
            store.config_get_psz(OPT_LASTFM_USERNAME).as_deref(),
            Some("bob")
        );
        assert_eq!(
            store.config_get_psz(OPT_LASTFM_PASSWORD).as_deref(),
            Some("hunter2")
        );
    }

    #[test]
    fn test_save_noop_when_clean_and_skips_disabled_volume() {
        let mut store = InMemoryAudioPreferencesStore::with_vlc_defaults();
        store.config_put_int(OPT_AUHAL_VOLUME, 300);

        let mut ctrl = VlcAudioPreferencesController::new();
        ctrl.setup_controls();
        ctrl.reset_controls(&store);

        // Clean state: saveChangedSettings must be a no-op.
        ctrl.lang_text_field.string_value = "fra".to_owned();
        ctrl.save_changed_settings(&mut store);
        assert_eq!(store.config_get_psz(OPT_AUDIO_LANGUAGE).as_deref(), Some(""));

        // Dirty state with volume-save enabled: vol_text_field is disabled, so auhal-volume stays 300.
        ctrl.enable_checkbox.state = ControlState::Off;
        ctrl.audio_setting_changed(AudioControlSender::EnableCheckbox);
        ctrl.save_changed_settings(&mut store);

        assert_eq!(store.config_get_int(OPT_AUDIO), 0);
        assert_eq!(store.config_get_int(OPT_AUHAL_VOLUME), 300);
        assert_eq!(
            store.config_get_psz(OPT_AUDIO_LANGUAGE).as_deref(),
            Some("fra")
        );
    }
}
