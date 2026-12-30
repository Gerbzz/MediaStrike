//! Pure-Rust port of `modules/gui/macosx/preferences/VLCInterfacePreferencesController.m`
//! from `videolan/vlc`.
//!
//! Original C/Objective-C file:
//! `modules/gui/macosx/preferences/VLCInterfacePreferencesController.m`
//! Copyright (C) 2008-2019 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne, David Fuhrmann, Serhii Bykov
//!
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (GPL-2.0-or-later).

use std::collections::{BTreeSet, HashMap};

#[allow(unused_imports)]
use crate::prelude::*;

/// UserDefaults key for enabling the end-of-playback view.
pub const VLC_PLAYBACK_END_VIEW_ENABLED_KEY: &str = "VLCPlaybackEndViewEnabled";
/// UserDefaults key for displaying album track numbers in the play queue.
pub const VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_KEY: &str = "VLCDisplayTrackNumberPlayQueue";
/// Notification name emitted when `VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_KEY` changes.
pub const VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_SETTING_CHANGED: &str =
    "VLCDisplayTrackNumberPlayQueueSettingChanged";

/// UserDefaults key storing the selected interface language ISO code.
pub const PREF_LANGUAGE_KEY: &str = "language";
/// macOS UserDefaults key forcing right-to-left writing direction.
pub const PREF_FORCE_RTL_WRITING_DIRECTION_KEY: &str = "NSForceRightToLeftWritingDirection";
/// macOS UserDefaults key controlling Apple text direction.
pub const PREF_APPLE_TEXT_DIRECTION_KEY: &str = "AppleTextDirection";

/// VLC configuration option names managed by this preferences pane.
pub const CFG_CONTINUE_PLAYBACK: &str = "macosx-continue-playback";
pub const CFG_RECENT_ITEMS: &str = "macosx-recentitems";
pub const CFG_STATUS_ICON: &str = "macosx-statusicon";
pub const CFG_CONTROL_ITUNES: &str = "macosx-control-itunes";
pub const CFG_METADATA_NETWORK_ACCESS: &str = "metadata-network-access";
pub const CFG_CONTROL_MODULES: &str = "control";
pub const CFG_EXTRA_INTF_MODULES: &str = "extraintf";
pub const CFG_HTTP_PASSWORD: &str = "http-password";

/// Module names referenced by this preferences pane.
pub const MODULE_GROWL: &str = "growl";
pub const MODULE_HTTP: &str = "http";
pub const MODULE_LUAHTTP: &str = "luahttp";

/// Single entry in the interface language table (`language_map`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LanguageEntry {
    pub iso: &'static str,
    pub name: &'static str,
    pub is_right_to_left: bool,
}

/// Supported interface languages matching `language_map` in
/// `VLCInterfacePreferencesController.m`.
pub const LANGUAGE_MAP: &[LanguageEntry] = &[
    LanguageEntry { iso: "auto", name: "Auto", is_right_to_left: false },
    LanguageEntry { iso: "en", name: "American English", is_right_to_left: false },
    LanguageEntry { iso: "ar", name: "عربي", is_right_to_left: true },
    LanguageEntry { iso: "an", name: "Aragonés", is_right_to_left: false },
    LanguageEntry { iso: "as_IN", name: "অসমীয়া", is_right_to_left: false },
    LanguageEntry { iso: "ast", name: "Asturianu", is_right_to_left: false },
    LanguageEntry { iso: "be", name: "беларуская мова", is_right_to_left: false },
    LanguageEntry { iso: "brx", name: "बर'/बड़", is_right_to_left: false },
    LanguageEntry { iso: "bn", name: "বাংলা", is_right_to_left: false },
    LanguageEntry { iso: "pt_BR", name: "Português Brasileiro", is_right_to_left: false },
    LanguageEntry { iso: "en_GB", name: "British English", is_right_to_left: false },
    LanguageEntry { iso: "el", name: "Νέα Ελληνικά", is_right_to_left: false },
    LanguageEntry { iso: "bg", name: "български език", is_right_to_left: false },
    LanguageEntry { iso: "ca", name: "Català", is_right_to_left: false },
    LanguageEntry { iso: "zh_TW", name: "正體中文", is_right_to_left: false },
    LanguageEntry { iso: "cs", name: "Čeština", is_right_to_left: false },
    LanguageEntry { iso: "cy", name: "Cymraeg", is_right_to_left: false },
    LanguageEntry { iso: "da", name: "Dansk", is_right_to_left: false },
    LanguageEntry { iso: "nl", name: "Nederlands", is_right_to_left: false },
    LanguageEntry { iso: "fi", name: "Suomi", is_right_to_left: false },
    LanguageEntry { iso: "et", name: "eesti keel", is_right_to_left: false },
    LanguageEntry { iso: "eu", name: "Euskara", is_right_to_left: false },
    LanguageEntry { iso: "fr", name: "Français", is_right_to_left: false },
    LanguageEntry { iso: "ga", name: "Gaeilge", is_right_to_left: false },
    LanguageEntry { iso: "gd", name: "Gàidhlig", is_right_to_left: false },
    LanguageEntry { iso: "gl", name: "Galego", is_right_to_left: false },
    LanguageEntry { iso: "gu", name: "ગુજરાતી", is_right_to_left: false },
    LanguageEntry { iso: "de", name: "Deutsch", is_right_to_left: false },
    LanguageEntry { iso: "he", name: "עברית", is_right_to_left: true },
    LanguageEntry { iso: "hr", name: "hrvatski", is_right_to_left: false },
    LanguageEntry { iso: "kn", name: "ಕನ್ನಡ", is_right_to_left: false },
    LanguageEntry { iso: "lv", name: "Latviešu valoda", is_right_to_left: false },
    LanguageEntry { iso: "hu", name: "Magyar", is_right_to_left: false },
    LanguageEntry { iso: "mr", name: "मराठी", is_right_to_left: false },
    LanguageEntry { iso: "is", name: "íslenska", is_right_to_left: false },
    LanguageEntry { iso: "id", name: "Bahasa Indonesia", is_right_to_left: false },
    LanguageEntry { iso: "it", name: "Italiano", is_right_to_left: false },
    LanguageEntry { iso: "ja", name: "日本語", is_right_to_left: false },
    LanguageEntry { iso: "ko", name: "한국어", is_right_to_left: false },
    LanguageEntry { iso: "lt", name: "lietuvių", is_right_to_left: false },
    LanguageEntry { iso: "ms", name: "Melayu", is_right_to_left: false },
    LanguageEntry { iso: "nb", name: "Bokmål", is_right_to_left: false },
    LanguageEntry { iso: "nn", name: "Nynorsk", is_right_to_left: false },
    LanguageEntry { iso: "kk", name: "Қазақ тілі", is_right_to_left: false },
    LanguageEntry { iso: "km", name: "ភាសាខ្មែរ", is_right_to_left: false },
    LanguageEntry { iso: "ne", name: "नेपाली", is_right_to_left: false },
    LanguageEntry { iso: "oc", name: "Occitan", is_right_to_left: false },
    LanguageEntry { iso: "pl", name: "Polski", is_right_to_left: false },
    LanguageEntry { iso: "pt_PT", name: "Português", is_right_to_left: false },
    LanguageEntry { iso: "pa", name: "ਪੰਜਾਬੀ", is_right_to_left: false },
    LanguageEntry { iso: "ro", name: "Română", is_right_to_left: false },
    LanguageEntry { iso: "ru", name: "Русский", is_right_to_left: false },
    LanguageEntry { iso: "zh_CN", name: "简体中文", is_right_to_left: false },
    LanguageEntry { iso: "si", name: "සිංහල", is_right_to_left: false },
    LanguageEntry { iso: "sr", name: "српски", is_right_to_left: false },
    LanguageEntry { iso: "sk", name: "Slovensky", is_right_to_left: false },
    LanguageEntry { iso: "sl", name: "slovenščina", is_right_to_left: false },
    LanguageEntry { iso: "es", name: "Español", is_right_to_left: false },
    LanguageEntry { iso: "es_MX", name: "Español Mexicano", is_right_to_left: false },
    LanguageEntry { iso: "sv", name: "Svenska", is_right_to_left: false },
    LanguageEntry { iso: "th", name: "ภาษาไทย", is_right_to_left: false },
    LanguageEntry { iso: "tr", name: "Türkçe", is_right_to_left: false },
    LanguageEntry { iso: "uk", name: "украї́нська мо́ва", is_right_to_left: false },
    LanguageEntry { iso: "vi", name: "tiếng Việt", is_right_to_left: false },
    LanguageEntry { iso: "wa", name: "Walon", is_right_to_left: false },
];

/// Identifiers for UI controls that can trigger `interface_setting_changed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InterfaceControlId {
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
}

/// Model of an `NSBox` group container.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoxControl {
    pub title: String,
}

/// Model of an `NSTextField` label or editable text field.
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// Model of an `NSButton` checkbox control.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckboxControl {
    pub title: String,
    pub state: bool,
    pub enabled: bool,
    pub bound_key_path: Option<String>,
}

impl Default for CheckboxControl {
    fn default() -> Self {
        Self {
            title: String::new(),
            state: false,
            enabled: true,
            bound_key_path: None,
        }
    }
}

/// Single option item in an `NSPopUpButton` int-list control.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PopUpItem {
    pub title: String,
    pub tag: i64,
}

/// Model of an `NSPopUpButton` dropdown control.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PopUpControl {
    pub items: Vec<PopUpItem>,
    pub selected_index: usize,
    pub enabled: bool,
    pub tool_tip: Option<String>,
}

impl Default for PopUpControl {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            selected_index: 0,
            enabled: true,
            tool_tip: None,
        }
    }
}

impl PopUpControl {
    pub fn clear(&mut self) {
        self.items.clear();
        self.selected_index = 0;
    }

    pub fn add_item_with_title(&mut self, title: impl Into<String>, tag: i64) {
        self.items.push(PopUpItem {
            title: title.into(),
            tag,
        });
    }

    pub fn select_item_at_index(&mut self, index: usize) {
        if index < self.items.len() {
            self.selected_index = index;
        }
    }

    pub fn selected_tag(&self) -> Option<i64> {
        self.items.get(self.selected_index).map(|item| item.tag)
    }

    pub fn select_by_tag(&mut self, tag: i64) {
        if let Some(pos) = self.items.iter().position(|item| item.tag == tag) {
            self.selected_index = pos;
        }
    }
}

/// Represents an int-list VLC config option descriptor (`config_GetIntChoices`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntListOption {
    pub choices: Vec<(i64, String)>,
    pub value: i64,
}

/// In-memory abstraction over macOS `NSUserDefaults`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UserDefaultsStore {
    values: HashMap<String, VlcValue>,
}

impl UserDefaultsStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_string(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.values.insert(key.into(), VlcValue::String(value.into()));
    }

    pub fn string_for_key(&self, key: &str) -> Option<&str> {
        match self.values.get(key) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn set_bool(&mut self, key: impl Into<String>, value: bool) {
        self.values.insert(key.into(), VlcValue::Bool(value));
    }

    pub fn bool_for_key(&self, key: &str) -> bool {
        match self.values.get(key) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => false,
        }
    }

    pub fn remove_object_for_key(&mut self, key: &str) {
        self.values.remove(key);
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }
}

/// In-memory abstraction over VLC's configuration database, module registry,
/// Sparkle updater metadata, and notification center.
#[derive(Debug, Clone, Default)]
pub struct PreferencesEnvironment {
    pub defaults: UserDefaultsStore,
    pub psz_configs: HashMap<String, String>,
    pub int_configs: HashMap<String, i64>,
    pub bool_vars: HashMap<String, bool>,
    pub int_lists: HashMap<String, IntListOption>,
    pub available_modules: BTreeSet<String>,
    pub have_sparkle: bool,
    pub sparkle_last_update_check_description: Option<String>,
    pub posted_notifications: Vec<String>,
}

impl PreferencesEnvironment {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn config_get_psz(&self, name: &str) -> Option<&str> {
        self.psz_configs.get(name).map(|s| s.as_str())
    }

    pub fn config_put_psz(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.psz_configs.insert(name.into(), value.into());
    }

    pub fn config_get_int(&self, name: &str) -> i64 {
        self.int_configs.get(name).copied().unwrap_or(0)
    }

    pub fn config_put_int(&mut self, name: impl Into<String>, value: i64) {
        self.int_configs.insert(name.into(), value);
    }

    pub fn var_inherit_bool(&self, name: &str) -> bool {
        self.bool_vars.get(name).copied().unwrap_or(false)
    }

    pub fn module_exists(&self, module_name: &str) -> bool {
        self.available_modules.contains(module_name)
    }

    pub fn post_notification(&mut self, name: impl Into<String>) {
        self.posted_notifications.push(name.into());
    }

    /// Mirrors `[VLCPreferencesControlHelper setupButton:forIntList:]`.
    pub fn setup_popup_for_int_list(&self, popup: &mut PopUpControl, option: &str) {
        popup.clear();
        if let Some(opt) = self.int_lists.get(option) {
            for (tag, label) in &opt.choices {
                popup.add_item_with_title(label.clone(), *tag);
            }
            popup.select_by_tag(opt.value);
        } else {
            let current = self.config_get_int(option);
            popup.add_item_with_title(current.to_string(), current);
            popup.select_item_at_index(0);
        }
    }

    /// Mirrors `[VLCPreferencesControlHelper saveIntList:forOption:]`.
    pub fn save_int_list(&mut self, popup: &PopUpControl, option: &str) -> VlcResult<()> {
        let Some(tag) = popup.selected_tag() else {
            return Err(VlcError::InvalidArg(format!(
                "no selection available for option {option}"
            )));
        };
        if let Some(opt) = self.int_lists.get_mut(option) {
            opt.value = tag;
        }
        self.config_put_int(option, tag);
        Ok(())
    }

    /// Mirrors `[VLCPreferencesControlHelper setupButton:forBoolValue:]`.
    pub fn setup_checkbox_for_bool(&self, checkbox: &mut CheckboxControl, option: &str) {
        checkbox.state = self.config_get_int(option) != 0;
    }

    /// Mirrors `[VLCPreferencesControlHelper setupField:forOption:]`.
    pub fn setup_field_for_option(&self, field: &mut TextFieldControl, option: &str) {
        field.string_value = self.config_get_psz(option).unwrap_or("").to_string();
    }
}

/// Rust port of `VLCInterfacePreferencesController`.
#[derive(Debug, Clone, Default)]
pub struct VlcInterfacePreferencesController {
    intf_setting_changed: bool,

    // General box
    pub general_settings_box: BoxControl,
    pub language_popup: PopUpControl,
    pub language_label: TextFieldControl,
    pub status_icon_checkbox: CheckboxControl,
    pub display_track_number_play_queue_checkbox: CheckboxControl,

    // Playback control box
    pub playback_control_box: BoxControl,
    pub continue_playback_label: TextFieldControl,
    pub continue_playback_popup: PopUpControl,
    pub display_end_of_playback_view_checkbox: CheckboxControl,

    // Playback behaviour box
    pub playback_behaviour_box: BoxControl,
    pub enable_notifications_checkbox: CheckboxControl,
    pub pause_itunes_label: TextFieldControl,
    pub pause_itunes_popup: PopUpControl,

    // Privacy / Network box
    pub network_box: BoxControl,
    pub art_checkbox: CheckboxControl,
    pub update_checkbox: CheckboxControl,
    pub last_update_label: TextFieldControl,

    // HTTP web interface box
    pub luahttp_box: BoxControl,
    pub enable_luahttp_checkbox: CheckboxControl,
    pub luahttp_pwd_label: TextFieldControl,
    pub luahttp_pwd_text_field: TextFieldControl,
}

impl VlcInterfacePreferencesController {
    /// Creates a new `VlcInterfacePreferencesController` with default controls.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns whether pending unsaved interface preference edits exist.
    pub fn is_dirty(&self) -> bool {
        self.intf_setting_changed
    }

    /// Initializes static control titles, labels, and update-checker bindings.
    /// Mirrors `-(void)setupControls`.
    pub fn setup_controls(&mut self, have_sparkle: bool) {
        self.general_settings_box.title = "General settings".to_string();
        self.language_label.string_value = "Language".to_string();

        self.playback_control_box.title = "Playback control".to_string();
        self.continue_playback_label.string_value = "Continue playback".to_string();
        self.display_end_of_playback_view_checkbox.title =
            "Display end of playback view".to_string();
        self.status_icon_checkbox.title = "Display VLC status menu icon".to_string();
        self.display_track_number_play_queue_checkbox.title =
            "Display album track numbers in play queue".to_string();

        self.playback_behaviour_box.title = "Playback behaviour".to_string();
        self.enable_notifications_checkbox.title =
            "Enable notifications on play queue item change".to_string();
        self.pause_itunes_label.string_value = "Control external music players".to_string();

        self.network_box.title = "Privacy / Network Interaction".to_string();
        self.art_checkbox.title = "Allow metadata network access".to_string();
        self.update_checkbox.title = "Automatically check for updates".to_string();
        self.last_update_label.string_value.clear();

        self.luahttp_box.title = "HTTP web interface".to_string();
        self.enable_luahttp_checkbox.title = "Enable HTTP web interface".to_string();
        self.luahttp_pwd_label.string_value = "Password".to_string();

        if have_sparkle {
            self.update_checkbox.bound_key_path =
                Some("automaticallyChecksForUpdates".to_string());
        } else {
            self.update_checkbox.state = false;
            self.update_checkbox.enabled = false;
            self.update_checkbox.bound_key_path = None;
        }
    }

    /// Checks whether `module_name` is listed in the colon-separated config
    /// string `config`. Mirrors `-(BOOL)hasModule:inConfig:`.
    pub fn has_module(
        env: &PreferencesEnvironment,
        module_name: &str,
        config: &str,
    ) -> bool {
        let Some(modules) = env.config_get_psz(config) else {
            return false;
        };
        modules.split(':').any(|entry| entry == module_name)
    }

    /// Enables or disables `module_name` inside the colon-separated config
    /// string `config`, trimming empty segments.
    /// Mirrors `-(void)changeModule:inConfig:enable:`.
    pub fn change_module(
        env: &mut PreferencesEnvironment,
        module_name: &str,
        config: &str,
        enable: bool,
    ) {
        let existing = env.config_get_psz(config).unwrap_or("");
        let mut components: Vec<String> = existing
            .split(':')
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();

        if enable {
            if !components.iter().any(|c| c == module_name) {
                components.push(module_name.to_string());
            }
        } else {
            components.retain(|c| c != module_name);
        }

        env.config_put_psz(config, components.join(":"));
    }

    /// Populates all controls from persisted defaults and VLC configuration.
    /// Mirrors `-(void)resetControls`.
    pub fn reset_controls(&mut self, env: &PreferencesEnvironment) {
        self.language_popup.clear();
        let pref = env.defaults.string_for_key(PREF_LANGUAGE_KEY);
        let mut sel = 0usize;
        for (idx, entry) in LANGUAGE_MAP.iter().enumerate() {
            self.language_popup
                .add_item_with_title(entry.name, idx as i64);
            if pref == Some(entry.iso) {
                sel = idx;
            }
        }
        self.language_popup.select_item_at_index(sel);

        env.setup_popup_for_int_list(&mut self.continue_playback_popup, CFG_CONTINUE_PLAYBACK);
        if !env.var_inherit_bool(CFG_RECENT_ITEMS) {
            self.continue_playback_popup.enabled = false;
            self.continue_playback_popup.tool_tip = Some(
                "Media files cannot be resumed because keeping recent media items is disabled."
                    .to_string(),
            );
        } else {
            self.continue_playback_popup.enabled = true;
            self.continue_playback_popup.tool_tip = None;
        }

        self.display_end_of_playback_view_checkbox.state = env
            .defaults
            .bool_for_key(VLC_PLAYBACK_END_VIEW_ENABLED_KEY);
        self.display_track_number_play_queue_checkbox.state = env
            .defaults
            .bool_for_key(VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_KEY);

        env.setup_checkbox_for_bool(&mut self.status_icon_checkbox, CFG_STATUS_ICON);
        env.setup_popup_for_int_list(&mut self.pause_itunes_popup, CFG_CONTROL_ITUNES);
        env.setup_checkbox_for_bool(&mut self.art_checkbox, CFG_METADATA_NETWORK_ACCESS);

        if env.have_sparkle {
            if let Some(date_desc) = &env.sparkle_last_update_check_description {
                self.last_update_label.string_value = format!("Last check on: {date_desc}");
            } else {
                self.last_update_label.string_value =
                    "No check was performed yet.".to_string();
            }
        }

        let growl_enabled = Self::has_module(env, MODULE_GROWL, CFG_CONTROL_MODULES);
        self.enable_notifications_checkbox.state = growl_enabled;

        let http_enabled = Self::has_module(env, MODULE_HTTP, CFG_EXTRA_INTF_MODULES);
        self.enable_luahttp_checkbox.state = http_enabled;

        // Check if the lua http interface exists, as querying a non-existing
        // option would assert in VLC.
        if env.module_exists(MODULE_LUAHTTP) {
            self.enable_luahttp_checkbox.enabled = true;
            self.luahttp_pwd_text_field.enabled = http_enabled;
            env.setup_field_for_option(&mut self.luahttp_pwd_text_field, CFG_HTTP_PASSWORD);
        } else {
            self.enable_luahttp_checkbox.enabled = false;
            self.luahttp_pwd_text_field.enabled = false;
        }

        self.intf_setting_changed = false;
    }

    /// Synchronizes macOS RTL defaults from the `"language"` user default.
    /// Returns `true` if a non-auto language entry was matched in `LANGUAGE_MAP`.
    /// Mirrors `+(BOOL)updateRightToLeftSettings`.
    pub fn update_right_to_left_settings(defaults: &mut UserDefaultsStore) -> bool {
        let Some(iso_code) = defaults.string_for_key(PREF_LANGUAGE_KEY).map(str::to_owned) else {
            defaults.remove_object_for_key(PREF_FORCE_RTL_WRITING_DIRECTION_KEY);
            defaults.remove_object_for_key(PREF_APPLE_TEXT_DIRECTION_KEY);
            return false;
        };

        if iso_code == "auto" {
            defaults.remove_object_for_key(PREF_FORCE_RTL_WRITING_DIRECTION_KEY);
            defaults.remove_object_for_key(PREF_APPLE_TEXT_DIRECTION_KEY);
            return false;
        }

        for entry in LANGUAGE_MAP {
            if entry.iso == iso_code {
                defaults.set_bool(PREF_FORCE_RTL_WRITING_DIRECTION_KEY, entry.is_right_to_left);
                defaults.set_bool(PREF_APPLE_TEXT_DIRECTION_KEY, entry.is_right_to_left);
                return true;
            }
        }

        false
    }

    /// Persists modified controls into `UserDefaultsStore` and VLC config.
    /// Mirrors `-(void)saveChangedSettings`.
    pub fn save_changed_settings(&mut self, env: &mut PreferencesEnvironment) -> VlcResult<()> {
        if !self.intf_setting_changed {
            return Ok(());
        }

        let index = self.language_popup.selected_index;
        let iso = LANGUAGE_MAP
            .get(index)
            .ok_or_else(|| {
                VlcError::InvalidArg(format!("selected language index {index} out of bounds"))
            })?
            .iso;
        env.defaults.set_string(PREF_LANGUAGE_KEY, iso);
        Self::update_right_to_left_settings(&mut env.defaults);

        let original_display_track_number = env
            .defaults
            .bool_for_key(VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_KEY);

        env.defaults.set_bool(
            VLC_PLAYBACK_END_VIEW_ENABLED_KEY,
            self.display_end_of_playback_view_checkbox.state,
        );
        env.defaults.set_bool(
            VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_KEY,
            self.display_track_number_play_queue_checkbox.state,
        );

        if original_display_track_number
            != env
                .defaults
                .bool_for_key(VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_KEY)
        {
            env.post_notification(VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_SETTING_CHANGED);
        }

        env.config_put_int(
            CFG_METADATA_NETWORK_ACCESS,
            i64::from(self.art_checkbox.state),
        );
        env.config_put_int(
            CFG_STATUS_ICON,
            i64::from(self.status_icon_checkbox.state),
        );

        Self::change_module(
            env,
            MODULE_GROWL,
            CFG_CONTROL_MODULES,
            self.enable_notifications_checkbox.state,
        );
        Self::change_module(
            env,
            MODULE_HTTP,
            CFG_EXTRA_INTF_MODULES,
            self.enable_luahttp_checkbox.state,
        );
        env.config_put_psz(
            CFG_HTTP_PASSWORD,
            self.luahttp_pwd_text_field.string_value.clone(),
        );

        env.save_int_list(&self.pause_itunes_popup, CFG_CONTROL_ITUNES)?;
        env.save_int_list(&self.continue_playback_popup, CFG_CONTINUE_PLAYBACK)?;

        self.intf_setting_changed = false;
        Ok(())
    }

    /// Marks the pane dirty and updates dependent control enablement.
    /// Mirrors `-(IBAction)interfaceSettingChanged:(id)sender`.
    pub fn interface_setting_changed(&mut self, sender: InterfaceControlId) {
        if sender == InterfaceControlId::EnableLuaHttpCheckbox {
            self.luahttp_pwd_text_field.enabled = self.enable_luahttp_checkbox.state;
        }
        self.intf_setting_changed = true;
    }

    /// Marks the pane dirty when an observed text field changes.
    /// Mirrors `-(void)controlTextDidChange:(NSNotification *)notification`.
    pub fn control_text_did_change(&mut self) {
        self.intf_setting_changed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_map_and_rtl_settings() {
        assert_eq!(LANGUAGE_MAP.len(), 65);
        assert_eq!(LANGUAGE_MAP[0].iso, "auto");

        let mut defaults = UserDefaultsStore::new();
        assert!(!VlcInterfacePreferencesController::update_right_to_left_settings(&mut defaults));
        assert!(!defaults.contains_key(PREF_FORCE_RTL_WRITING_DIRECTION_KEY));

        defaults.set_string(PREF_LANGUAGE_KEY, "ar");
        assert!(VlcInterfacePreferencesController::update_right_to_left_settings(&mut defaults));
        assert!(defaults.bool_for_key(PREF_FORCE_RTL_WRITING_DIRECTION_KEY));
        assert!(defaults.bool_for_key(PREF_APPLE_TEXT_DIRECTION_KEY));

        defaults.set_string(PREF_LANGUAGE_KEY, "fr");
        assert!(VlcInterfacePreferencesController::update_right_to_left_settings(&mut defaults));
        assert!(!defaults.bool_for_key(PREF_FORCE_RTL_WRITING_DIRECTION_KEY));
        assert!(!defaults.bool_for_key(PREF_APPLE_TEXT_DIRECTION_KEY));

        defaults.set_string(PREF_LANGUAGE_KEY, "auto");
        assert!(!VlcInterfacePreferencesController::update_right_to_left_settings(&mut defaults));
        assert!(!defaults.contains_key(PREF_FORCE_RTL_WRITING_DIRECTION_KEY));
        assert!(!defaults.contains_key(PREF_APPLE_TEXT_DIRECTION_KEY));
    }

    #[test]
    fn module_list_toggle_and_trimming() {
        let mut env = PreferencesEnvironment::new();
        env.config_put_psz(CFG_EXTRA_INTF_MODULES, ":rc::http:");
        assert!(VlcInterfacePreferencesController::has_module(
            &env,
            MODULE_HTTP,
            CFG_EXTRA_INTF_MODULES
        ));

        VlcInterfacePreferencesController::change_module(
            &mut env,
            MODULE_HTTP,
            CFG_EXTRA_INTF_MODULES,
            false,
        );
        assert_eq!(env.config_get_psz(CFG_EXTRA_INTF_MODULES), Some("rc"));
        assert!(!VlcInterfacePreferencesController::has_module(
            &env,
            MODULE_HTTP,
            CFG_EXTRA_INTF_MODULES
        ));

        // Adding twice should not duplicate.
        VlcInterfacePreferencesController::change_module(
            &mut env,
            MODULE_HTTP,
            CFG_EXTRA_INTF_MODULES,
            true,
        );
        VlcInterfacePreferencesController::change_module(
            &mut env,
            MODULE_HTTP,
            CFG_EXTRA_INTF_MODULES,
            true,
        );
        assert_eq!(env.config_get_psz(CFG_EXTRA_INTF_MODULES), Some("rc:http"));
    }

    #[test]
    fn reset_and_save_changed_settings_roundtrip() {
        let mut env = PreferencesEnvironment::new();
        env.defaults.set_string(PREF_LANGUAGE_KEY, "he");
        env.defaults
            .set_bool(VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_KEY, false);
        env.bool_vars.insert(CFG_RECENT_ITEMS.to_string(), false);
        env.available_modules.insert(MODULE_LUAHTTP.to_string());
        env.config_put_psz(CFG_HTTP_PASSWORD, "secret");
        env.int_lists.insert(
            CFG_CONTINUE_PLAYBACK.to_string(),
            IntListOption {
                choices: vec![(0, "Never".into()), (1, "Ask".into()), (2, "Always".into())],
                value: 1,
            },
        );
        env.int_lists.insert(
            CFG_CONTROL_ITUNES.to_string(),
            IntListOption {
                choices: vec![(0, "Do nothing".into()), (1, "Pause".into())],
                value: 1,
            },
        );

        let mut ctrl = VlcInterfacePreferencesController::new();
        ctrl.setup_controls(false);
        assert!(!ctrl.update_checkbox.enabled);

        ctrl.reset_controls(&env);
        assert!(!ctrl.is_dirty());
        assert!(!ctrl.continue_playback_popup.enabled);
        assert!(ctrl.continue_playback_popup.tool_tip.is_some());
        assert_eq!(ctrl.luahttp_pwd_text_field.string_value, "secret");
        assert!(!ctrl.luahttp_pwd_text_field.enabled);

        // Toggle http interface, track numbers, and password.
        ctrl.enable_luahttp_checkbox.state = true;
        ctrl.interface_setting_changed(InterfaceControlId::EnableLuaHttpCheckbox);
        assert!(ctrl.luahttp_pwd_text_field.enabled);

        ctrl.luahttp_pwd_text_field.string_value = "newpass".to_string();
        ctrl.control_text_did_change();
        ctrl.display_track_number_play_queue_checkbox.state = true;
        ctrl.art_checkbox.state = true;
        ctrl.continue_playback_popup.select_by_tag(2);

        ctrl.save_changed_settings(&mut env).expect("save succeeds");
        assert!(!ctrl.is_dirty());
        assert_eq!(env.config_get_psz(CFG_HTTP_PASSWORD), Some("newpass"));
        assert_eq!(env.config_get_int(CFG_METADATA_NETWORK_ACCESS), 1);
        assert_eq!(env.config_get_int(CFG_CONTINUE_PLAYBACK), 2);
        assert_eq!(
            env.posted_notifications,
            vec![VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_SETTING_CHANGED.to_string()]
        );
        assert!(VlcInterfacePreferencesController::has_module(
            &env,
            MODULE_HTTP,
            CFG_EXTRA_INTF_MODULES
        ));
        assert!(env.defaults.bool_for_key(PREF_FORCE_RTL_WRITING_DIRECTION_KEY));
    }

    #[test]
    fn missing_luahttp_disables_http_controls() {
        let env = PreferencesEnvironment::new();
        let mut ctrl = VlcInterfacePreferencesController::new();
        ctrl.reset_controls(&env);
        assert!(!ctrl.enable_luahttp_checkbox.enabled);
        assert!(!ctrl.luahttp_pwd_text_field.enabled);
    }
}
