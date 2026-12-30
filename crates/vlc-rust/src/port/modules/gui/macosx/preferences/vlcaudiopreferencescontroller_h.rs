//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/preferences/VLCAudioPreferencesController.h`.
//!
//! Upstream file: `modules/gui/macosx/preferences/VLCAudioPreferencesController.h`
//! Copyright (C) 2008-2019 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne, David Fuhrmann, Serhii Bykov
//! License: GPL-2.0-or-later
//!
//! Declares the macOS audio preferences pane controller (`VLCAudioPreferencesController`),
//! its AppKit outlet representations, protocol conformances (`VLCSimplePreferencesPane`,
//! `NSTextFieldDelegate`), and the `audioSettingChanged:` action contract.

use crate::prelude::*;

/// Standard AppKit control state (`NSControlStateValue`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NSControlStateValue {
    #[default]
    Off = 0,
    On = 1,
    Mixed = -1,
}

/// Pure-Rust representation of an AppKit `NSView` root container.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NSView {
    pub identifier: String,
    pub hidden: bool,
}

impl NSView {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            hidden: false,
        }
    }
}

/// Pure-Rust representation of an AppKit `NSBox` group container.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NSBox {
    pub title: String,
}

impl NSBox {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
        }
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    pub fn title(&self) -> &str {
        &self.title
    }
}

/// Pure-Rust representation of an AppKit `NSButton` (e.g. checkbox).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NSButton {
    pub title: String,
    pub state: NSControlStateValue,
    pub enabled: bool,
}

impl NSButton {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            state: NSControlStateValue::Off,
            enabled: true,
        }
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    pub fn set_state(&mut self, state: NSControlStateValue) {
        self.state = state;
    }

    pub fn state(&self) -> NSControlStateValue {
        self.state
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}

/// Pure-Rust representation of an AppKit `NSButtonCell` inside an `NSMatrix`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NSButtonCell {
    pub title: String,
    pub state: NSControlStateValue,
    pub tag: isize,
}

impl NSButtonCell {
    pub fn new(title: impl Into<String>, tag: isize) -> Self {
        Self {
            title: title.into(),
            state: NSControlStateValue::Off,
            tag,
        }
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    pub fn set_state(&mut self, state: NSControlStateValue) {
        self.state = state;
    }

    pub fn state(&self) -> NSControlStateValue {
        self.state
    }
}

/// Pure-Rust representation of an AppKit `NSTextField` (label or editable text box).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NSTextField {
    pub string_value: String,
    pub enabled: bool,
}

impl NSTextField {
    pub fn new() -> Self {
        Self {
            string_value: String::new(),
            enabled: true,
        }
    }

    pub fn set_string_value(&mut self, value: impl Into<String>) {
        self.string_value = value.into();
    }

    pub fn string_value(&self) -> &str {
        &self.string_value
    }

    pub fn set_int_value(&mut self, value: i32) {
        self.string_value = value.to_string();
    }

    pub fn int_value(&self) -> i32 {
        self.string_value.trim().parse::<i32>().unwrap_or(0)
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}

/// Pure-Rust representation of an AppKit `NSSecureTextField`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NSSecureTextField {
    pub string_value: String,
    pub enabled: bool,
}

impl NSSecureTextField {
    pub fn new() -> Self {
        Self {
            string_value: String::new(),
            enabled: true,
        }
    }

    pub fn set_string_value(&mut self, value: impl Into<String>) {
        self.string_value = value.into();
    }

    pub fn string_value(&self) -> &str {
        &self.string_value
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}

/// Pure-Rust representation of an AppKit `NSPopUpButton`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NSPopUpButton {
    pub items: Vec<String>,
    pub selected_index: Option<usize>,
    pub enabled: bool,
}

impl NSPopUpButton {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            selected_index: None,
            enabled: true,
        }
    }

    pub fn set_items(&mut self, items: Vec<String>) {
        self.selected_index = if items.is_empty() { None } else { Some(0) };
        self.items = items;
    }

    pub fn select_item(&mut self, title: &str) -> bool {
        if let Some(idx) = self.items.iter().position(|item| item == title) {
            self.selected_index = Some(idx);
            true
        } else {
            false
        }
    }

    pub fn selected_title(&self) -> Option<&str> {
        self.selected_index
            .and_then(|idx| self.items.get(idx))
            .map(String::as_str)
    }
}

/// Pure-Rust representation of an AppKit `NSSlider`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NSSlider {
    pub int_value: i32,
    pub min_value: i32,
    pub max_value: i32,
    pub enabled: bool,
}

impl NSSlider {
    pub fn new(min_value: i32, max_value: i32) -> Self {
        Self {
            int_value: min_value,
            min_value,
            max_value,
            enabled: true,
        }
    }

    pub fn set_int_value(&mut self, value: i32) {
        let lo = self.min_value.min(self.max_value);
        let hi = self.min_value.max(self.max_value);
        self.int_value = value.clamp(lo, hi);
    }

    pub fn int_value(&self) -> i32 {
        self.int_value
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}

/// Pure-Rust representation of an AppKit `NSMatrix` radio group.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NSMatrix {
    pub selected_tag: isize,
}

impl NSMatrix {
    pub fn new(selected_tag: isize) -> Self {
        Self { selected_tag }
    }

    pub fn selected_tag(&self) -> isize {
        self.selected_tag
    }

    pub fn select_cell_with_tag(&mut self, tag: isize) {
        self.selected_tag = tag;
    }
}

/// Protocol mirroring `VLCSimplePreferencesPane` (`VLCSimplePreferencesPane.h`).
pub trait VLCSimplePreferencesPane {
    fn setup_controls(&mut self);
    fn reset_controls(&mut self);
    fn save_changed_settings(&mut self);
}

/// Protocol mirroring AppKit `NSTextFieldDelegate` text-change notification.
pub trait NSTextFieldDelegate {
    fn control_text_did_change(&mut self, sender: AudioPreferenceSender);
}

/// Identifies the UI control passed as `sender` to `audioSettingChanged:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AudioPreferenceSender {
    EnableCheckbox,
    VolSlider,
    VolTextField,
    LastCheckbox,
    AutosaveVolMatrix,
    VisualPopup,
    LangTextField,
    LastUserTextField,
    LastPwdSecureTextField,
    Other,
}

/// Snapshot of the persistent audio preferences managed by `VLCAudioPreferencesController`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioPreferencesSnapshot {
    pub audio_enabled: bool,
    pub volume_save: bool,
    pub start_volume_percent: i32,
    pub audio_language: String,
    pub audio_visual: String,
    pub audioscrobbler_available: bool,
    pub audioscrobbler_enabled: bool,
    pub lastfm_username: String,
    pub lastfm_password: String,
}

impl Default for AudioPreferencesSnapshot {
    fn default() -> Self {
        Self {
            audio_enabled: true,
            volume_save: true,
            start_volume_percent: 100,
            audio_language: String::new(),
            audio_visual: "none".to_string(),
            audioscrobbler_available: false,
            audioscrobbler_enabled: false,
            lastfm_username: String::new(),
            lastfm_password: String::new(),
        }
    }
}

/// Pure-Rust port of `@interface VLCAudioPreferencesController : NSObject <VLCSimplePreferencesPane, NSTextFieldDelegate>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCAudioPreferencesController {
    pub view: Option<NSView>,
    pub effects_box: NSBox,
    pub enable_checkbox: NSButton,
    pub general_box: NSBox,
    pub lang_text_field: NSTextField,
    pub lang_label: NSTextField,
    pub last_box: NSBox,
    pub last_checkbox: NSButton,
    pub lastpwd_secure_text_field: NSSecureTextField,
    pub lastpwd_label: NSTextField,
    pub lastuser_text_field: NSTextField,
    pub lastuser_label: NSTextField,
    pub visual_popup: NSPopUpButton,
    pub visual_label: NSTextField,
    pub vol_text_field: NSTextField,
    pub vol_slider: NSSlider,
    pub autosavevol_matrix: NSMatrix,
    pub autosavevol_yes_button_cell: NSButtonCell,
    pub autosavevol_no_button_cell: NSButtonCell,
    audio_setting_changed: bool,
    preferences: AudioPreferencesSnapshot,
}

impl Default for VLCAudioPreferencesController {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCAudioPreferencesController {
    /// Creates a new `VLCAudioPreferencesController` with default outlet states.
    pub fn new() -> Self {
        Self {
            view: Some(NSView::new("AudioPreferencesView")),
            effects_box: NSBox::default(),
            enable_checkbox: NSButton::default(),
            general_box: NSBox::default(),
            lang_text_field: NSTextField::new(),
            lang_label: NSTextField::new(),
            last_box: NSBox::default(),
            last_checkbox: NSButton::default(),
            lastpwd_secure_text_field: NSSecureTextField::new(),
            lastpwd_label: NSTextField::new(),
            lastuser_text_field: NSTextField::new(),
            lastuser_label: NSTextField::new(),
            visual_popup: NSPopUpButton::new(),
            visual_label: NSTextField::new(),
            vol_text_field: NSTextField::new(),
            vol_slider: NSSlider::new(0, 200),
            autosavevol_matrix: NSMatrix::new(0),
            autosavevol_yes_button_cell: NSButtonCell::new("", 0),
            autosavevol_no_button_cell: NSButtonCell::new("", 1),
            audio_setting_changed: false,
            preferences: AudioPreferencesSnapshot::default(),
        }
    }

    /// Creates a controller preloaded with a preference snapshot.
    pub fn with_preferences(preferences: AudioPreferencesSnapshot) -> Self {
        let mut controller = Self::new();
        controller.preferences = preferences;
        controller
    }

    /// Returns whether any audio preference control has unsaved modifications.
    pub fn has_unsaved_changes(&self) -> bool {
        self.audio_setting_changed
    }

    /// Returns the currently stored preference snapshot.
    pub fn preferences(&self) -> &AudioPreferencesSnapshot {
        &self.preferences
    }

    /// Exports the controller's saved settings into a `VlcMeta` key-value map.
    pub fn export_meta(&self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        meta.set("audio", if self.preferences.audio_enabled { "1" } else { "0" });
        meta.set("volume-save", if self.preferences.volume_save { "1" } else { "0" });
        meta.set("start-volume", self.preferences.start_volume_percent.to_string());
        meta.set("audio-language", self.preferences.audio_language.clone());
        meta.set("audio-visual", self.preferences.audio_visual.clone());
        meta.set(
            "audioscrobbler",
            if self.preferences.audioscrobbler_enabled { "1" } else { "0" },
        );
        meta
    }

    /// Action mirroring `- (IBAction)audioSettingChanged:(id)sender;`.
    pub fn audio_setting_changed(&mut self, sender: AudioPreferenceSender) {
        match sender {
            AudioPreferenceSender::VolSlider => {
                let vol = self.vol_slider.int_value();
                self.vol_text_field.set_int_value(vol);
            }
            AudioPreferenceSender::VolTextField => {
                let vol = self.vol_text_field.int_value();
                self.vol_slider.set_int_value(vol);
                self.vol_text_field.set_int_value(self.vol_slider.int_value());
            }
            AudioPreferenceSender::LastCheckbox => {
                let enabled = self.last_checkbox.state() == NSControlStateValue::On;
                self.lastpwd_secure_text_field.set_enabled(enabled);
                self.lastuser_text_field.set_enabled(enabled);
            }
            AudioPreferenceSender::AutosaveVolMatrix => {
                let enable_volume_slider = self.autosavevol_matrix.selected_tag() == 1;
                self.autosavevol_yes_button_cell.set_state(if enable_volume_slider {
                    NSControlStateValue::Off
                } else {
                    NSControlStateValue::On
                });
                self.autosavevol_no_button_cell.set_state(if enable_volume_slider {
                    NSControlStateValue::On
                } else {
                    NSControlStateValue::Off
                });
                self.vol_text_field.set_enabled(enable_volume_slider);
                self.vol_slider.set_enabled(enable_volume_slider);
            }
            AudioPreferenceSender::EnableCheckbox
            | AudioPreferenceSender::VisualPopup
            | AudioPreferenceSender::LangTextField
            | AudioPreferenceSender::LastUserTextField
            | AudioPreferenceSender::LastPwdSecureTextField
            | AudioPreferenceSender::Other => {}
        }

        self.audio_setting_changed = true;
    }
}

impl VLCSimplePreferencesPane for VLCAudioPreferencesController {
    fn setup_controls(&mut self) {
        self.effects_box.set_title("Audio Effects");
        self.enable_checkbox.set_title("Enable audio");
        self.general_box.set_title("General Audio");
        self.lang_label.set_string_value("Preferred Audio language");
        self.last_checkbox.set_title("Enable Last.fm submissions");
        self.lastpwd_label.set_string_value("Password");
        self.lastuser_label.set_string_value("Username");
        self.visual_label.set_string_value("Visualization");
        self.autosavevol_yes_button_cell
            .set_title("Keep audio level between sessions");
        self.autosavevol_no_button_cell
            .set_title("Always reset audio start level to:");
    }

    fn reset_controls(&mut self) {
        self.enable_checkbox.set_state(if self.preferences.audio_enabled {
            NSControlStateValue::On
        } else {
            NSControlStateValue::Off
        });

        if self.preferences.volume_save {
            self.autosavevol_matrix.select_cell_with_tag(0);
            self.autosavevol_yes_button_cell
                .set_state(NSControlStateValue::On);
            self.autosavevol_no_button_cell
                .set_state(NSControlStateValue::Off);
            self.vol_text_field.set_enabled(false);
            self.vol_slider.set_enabled(false);
            self.vol_slider.set_int_value(100);
            self.vol_text_field.set_int_value(100);
        } else {
            self.autosavevol_matrix.select_cell_with_tag(1);
            self.autosavevol_yes_button_cell
                .set_state(NSControlStateValue::Off);
            self.autosavevol_no_button_cell
                .set_state(NSControlStateValue::On);
            self.vol_text_field.set_enabled(true);
            self.vol_slider.set_enabled(true);
            self.vol_slider
                .set_int_value(self.preferences.start_volume_percent);
            self.vol_text_field
                .set_int_value(self.vol_slider.int_value());
        }

        self.lang_text_field
            .set_string_value(self.preferences.audio_language.clone());
        if self.visual_popup.items.is_empty() {
            self.visual_popup
                .set_items(vec!["none".to_string(), "goom".to_string(), "visual".to_string()]);
        }
        self.visual_popup
            .select_item(&self.preferences.audio_visual);

        if self.preferences.audioscrobbler_available {
            self.last_checkbox.set_enabled(true);
            self.lastuser_text_field
                .set_string_value(self.preferences.lastfm_username.clone());
            self.lastpwd_secure_text_field
                .set_string_value(self.preferences.lastfm_password.clone());

            let active = self.preferences.audioscrobbler_enabled;
            self.last_checkbox.set_state(if active {
                NSControlStateValue::On
            } else {
                NSControlStateValue::Off
            });
            self.lastuser_text_field.set_enabled(active);
            self.lastpwd_secure_text_field.set_enabled(active);
        } else {
            self.last_checkbox.set_enabled(false);
            self.last_checkbox.set_state(NSControlStateValue::Off);
            self.lastuser_text_field.set_enabled(false);
            self.lastpwd_secure_text_field.set_enabled(false);
        }

        self.audio_setting_changed = false;
    }

    fn save_changed_settings(&mut self) {
        if !self.audio_setting_changed {
            return;
        }

        self.preferences.audio_enabled =
            self.enable_checkbox.state() == NSControlStateValue::On;
        self.preferences.volume_save =
            self.autosavevol_yes_button_cell.state() == NSControlStateValue::On;
        if self.vol_text_field.is_enabled() {
            self.preferences.start_volume_percent =
                self.vol_text_field.int_value().clamp(0, 200);
        }
        self.preferences.audio_language = self.lang_text_field.string_value().to_string();
        if let Some(vis) = self.visual_popup.selected_title() {
            self.preferences.audio_visual = vis.to_string();
        }

        if self.preferences.audioscrobbler_available {
            self.last_checkbox.set_enabled(true);
            self.preferences.audioscrobbler_enabled =
                self.last_checkbox.state() == NSControlStateValue::On;
            self.preferences.lastfm_username =
                self.lastuser_text_field.string_value().to_string();
            self.preferences.lastfm_password =
                self.lastpwd_secure_text_field.string_value().to_string();
        } else {
            self.last_checkbox.set_enabled(false);
            self.preferences.audioscrobbler_enabled = false;
        }

        self.audio_setting_changed = false;
    }
}

impl NSTextFieldDelegate for VLCAudioPreferencesController {
    fn control_text_did_change(&mut self, sender: AudioPreferenceSender) {
        if sender == AudioPreferenceSender::VolTextField {
            let vol = self.vol_text_field.int_value();
            self.vol_slider.set_int_value(vol);
        }
        self.audio_setting_changed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_and_reset_controls_populate_labels_and_states() {
        let mut ctrl = VLCAudioPreferencesController::new();
        ctrl.setup_controls();
        assert_eq!(ctrl.effects_box.title(), "Audio Effects");
        assert_eq!(ctrl.enable_checkbox.title, "Enable audio");
        assert_eq!(ctrl.general_box.title(), "General Audio");
        assert_eq!(ctrl.visual_label.string_value(), "Visualization");

        ctrl.reset_controls();
        assert_eq!(ctrl.enable_checkbox.state(), NSControlStateValue::On);
        assert_eq!(
            ctrl.autosavevol_yes_button_cell.state(),
            NSControlStateValue::On
        );
        assert!(!ctrl.vol_slider.is_enabled());
        assert!(!ctrl.vol_text_field.is_enabled());
        assert_eq!(ctrl.vol_text_field.int_value(), 100);
        assert!(!ctrl.has_unsaved_changes());
    }

    #[test]
    fn audio_setting_changed_syncs_volume_and_lastfm_fields() {
        let mut prefs = AudioPreferencesSnapshot::default();
        prefs.audioscrobbler_available = true;
        let mut ctrl = VLCAudioPreferencesController::with_preferences(prefs);
        ctrl.reset_controls();

        ctrl.autosavevol_matrix.select_cell_with_tag(1);
        ctrl.audio_setting_changed(AudioPreferenceSender::AutosaveVolMatrix);
        assert!(ctrl.vol_slider.is_enabled());
        assert!(ctrl.vol_text_field.is_enabled());
        assert!(ctrl.has_unsaved_changes());

        ctrl.vol_slider.set_int_value(145);
        ctrl.audio_setting_changed(AudioPreferenceSender::VolSlider);
        assert_eq!(ctrl.vol_text_field.int_value(), 145);

        ctrl.last_checkbox.set_state(NSControlStateValue::On);
        ctrl.audio_setting_changed(AudioPreferenceSender::LastCheckbox);
        assert!(ctrl.lastuser_text_field.is_enabled());
        assert!(ctrl.lastpwd_secure_text_field.is_enabled());
    }

    #[test]
    fn save_changed_settings_persists_and_clears_dirty_flag() {
        let mut prefs = AudioPreferencesSnapshot::default();
        prefs.audioscrobbler_available = true;
        let mut ctrl = VLCAudioPreferencesController::with_preferences(prefs);
        ctrl.setup_controls();
        ctrl.reset_controls();

        ctrl.autosavevol_matrix.select_cell_with_tag(1);
        ctrl.audio_setting_changed(AudioPreferenceSender::AutosaveVolMatrix);
        ctrl.vol_text_field.set_int_value(180);
        ctrl.audio_setting_changed(AudioPreferenceSender::VolTextField);
        ctrl.lang_text_field.set_string_value("eng");
        ctrl.control_text_did_change(AudioPreferenceSender::LangTextField);
        ctrl.last_checkbox.set_state(NSControlStateValue::On);
        ctrl.audio_setting_changed(AudioPreferenceSender::LastCheckbox);
        ctrl.lastuser_text_field.set_string_value("alice");
        ctrl.lastpwd_secure_text_field.set_string_value("secret");

        ctrl.save_changed_settings();
        assert!(!ctrl.has_unsaved_changes());
        assert!(!ctrl.preferences().volume_save);
        assert_eq!(ctrl.preferences().start_volume_percent, 180);
        assert_eq!(ctrl.preferences().audio_language, "eng");
        assert!(ctrl.preferences().audioscrobbler_enabled);
        assert_eq!(ctrl.preferences().lastfm_username, "alice");
        assert_eq!(ctrl.preferences().lastfm_password, "secret");

        let meta = ctrl.export_meta();
        assert_eq!(meta.get("start-volume"), Some("180"));
        assert_eq!(meta.get("audio-language"), Some("eng"));
    }
}
