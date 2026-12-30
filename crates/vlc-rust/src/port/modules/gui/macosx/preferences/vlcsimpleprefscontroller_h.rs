//! Pure-Rust port of `videolan/vlc` upstream header:
//! `modules/gui/macosx/preferences/VLCSimplePrefsController.h`.
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2008-2019 VLC authors and VideoLAN.
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! compatible with VLC's LGPL-2.1-or-later / GPL-2.0-or-later distribution terms.
//!
//! This module provides a self-contained, safe pure-Rust representation of the
//! `VLCSimplePrefsController` window controller interface, its `IBOutlet` UI
//! bindings, `NSToolbar` delegate item queries, presentation methods, action
//! dispatchers, and right-to-left (RTL) language setting evaluation.

use crate::prelude::*;

/// Default macOS normal window level (`NSNormalWindowLevel` equivalent).
pub const DEFAULT_WINDOW_LEVEL: isize = 0;

/// Toolbar item identifier for Interface preferences.
pub const TOOLBAR_ID_INTERFACE: &str = "VLCIntfSettingsToolbarIdentifier";
/// Toolbar item identifier for Audio preferences.
pub const TOOLBAR_ID_AUDIO: &str = "VLCAudioSettingsToolbarIdentifier";
/// Toolbar item identifier for Video preferences.
pub const TOOLBAR_ID_VIDEO: &str = "VLCVideoSettingsToolbarIdentifier";
/// Toolbar item identifier for Subtitles / OSD preferences.
pub const TOOLBAR_ID_SUBTITLES: &str = "VLCSPUSeettingsToolbarIdentifier";
/// Toolbar item identifier for Input / Codecs preferences.
pub const TOOLBAR_ID_INPUT: &str = "VLCInputSettingsToolbarIdentifier";
/// Toolbar item identifier for Hotkeys preferences.
pub const TOOLBAR_ID_HOTKEYS: &str = "VLCHotkeysSettingsToolbarIdentifier";

/// Ordered list of default toolbar item identifiers for the Simple Preferences window.
pub const DEFAULT_TOOLBAR_IDENTIFIERS: [&str; 6] = [
    TOOLBAR_ID_INTERFACE,
    TOOLBAR_ID_AUDIO,
    TOOLBAR_ID_VIDEO,
    TOOLBAR_ID_SUBTITLES,
    TOOLBAR_ID_INPUT,
    TOOLBAR_ID_HOTKEYS,
];

/// Pure-Rust representation of a Cocoa `NSButton` outlet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimplePrefsButton {
    pub title: String,
    pub enabled: bool,
    pub tag: isize,
}

impl SimplePrefsButton {
    /// Creates a new enabled button outlet with the given title and tag.
    pub fn new(title: impl Into<String>, tag: isize) -> Self {
        Self {
            title: title.into(),
            enabled: true,
            tag,
        }
    }
}

/// Pure-Rust representation of a Cocoa `NSScrollView` outlet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SimplePrefsScrollView {
    pub document_width: u32,
    pub document_height: u32,
    pub vertical_scroll_offset: i32,
}

/// Pure-Rust representation of a Cocoa `NSView` content container outlet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SimplePrefsView {
    pub identifier: String,
    pub width: u32,
    pub height: u32,
}

/// Pure-Rust representation of an `NSToolbar` passed to toolbar delegate methods.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimplePrefsToolbar {
    pub identifier: String,
}

impl Default for SimplePrefsToolbar {
    fn default() -> Self {
        Self {
            identifier: "VLCSimplePreferencesToolbar".to_string(),
        }
    }
}

/// Pure-Rust representation of an `NSToolbarItem` returned by
/// `toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimplePrefsToolbarItem {
    pub item_identifier: String,
    pub label: String,
    pub inserted_into_toolbar: bool,
    pub enabled: bool,
}

/// Presentation mode of the preferences controller.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub enum SimplePrefsPresentationMode {
    #[default]
    Simple,
    ShowAll,
}

/// Sender abstraction for `- (IBAction)buttonAction:(id)sender` and
/// `- (IBAction)resetPreferences:(id)sender`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimplePrefsActionSender {
    ShowAllButton,
    CancelButton,
    ResetButton,
    SaveButton,
    ToolbarItem(String),
    Custom(String),
}

/// Result of evaluating `+ (BOOL)updateRightToLeftSettings` for a language code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtlSettingsOutcome {
    /// `true` when a specific language was selected and RTL UI settings were updated.
    pub updated: bool,
    /// `true` if the resolved language uses right-to-left script direction.
    pub is_rtl: bool,
    /// Normalized primary language subtag if a specific language was selected.
    pub normalized_language: Option<String>,
}

/// Trait mirroring the Objective-C `@interface VLCSimplePrefsController` contract.
pub trait SimplePrefsControllerInterface {
    /// Mirrors `- (NSToolbarItem *)toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:`.
    fn toolbar_item_for_identifier(
        &self,
        toolbar: &SimplePrefsToolbar,
        item_ident: &str,
        will_be_inserted: bool,
    ) -> Option<SimplePrefsToolbarItem>;

    /// Mirrors `- (NSArray<NSString *> *)toolbarDefaultItemIdentifiers:`.
    fn toolbar_default_item_identifiers(&self, toolbar: &SimplePrefsToolbar) -> Vec<String>;

    /// Mirrors `- (NSArray<NSString *> *)toolbarAllowedItemIdentifiers:`.
    fn toolbar_allowed_item_identifiers(&self, toolbar: &SimplePrefsToolbar) -> Vec<String>;

    /// Mirrors `- (void)showSimplePrefs`.
    fn show_simple_prefs(&mut self);

    /// Mirrors `- (void)showSimplePrefsWithLevel:(NSInteger)i_window_level`.
    fn show_simple_prefs_with_level(&mut self, window_level: isize);

    /// Mirrors `- (IBAction)buttonAction:(id)sender`.
    fn button_action(&mut self, sender: SimplePrefsActionSender) -> VlcResult<()>;

    /// Mirrors `- (IBAction)resetPreferences:(id)sender`.
    fn reset_preferences(&mut self, sender: SimplePrefsActionSender) -> VlcResult<()>;
}

/// Pure-Rust port of `VLCSimplePrefsController : NSWindowController`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcSimplePrefsController {
    // Overall window IBOutlet properties
    pub show_all_button: Option<SimplePrefsButton>,
    pub cancel_button: Option<SimplePrefsButton>,
    pub scroll_view: Option<SimplePrefsScrollView>,
    pub content_view: Option<SimplePrefsView>,
    pub reset_button: Option<SimplePrefsButton>,
    pub save_button: Option<SimplePrefsButton>,

    // Window & preferences state
    pub is_visible: bool,
    pub window_level: isize,
    pub presentation_mode: SimplePrefsPresentationMode,
    pub selected_pane_identifier: String,
    pub has_unsaved_changes: bool,
    pub save_count: usize,
    pub reset_count: usize,
    pub language_code: Option<String>,
    pub rtl_enabled: bool,
}

impl Default for VlcSimplePrefsController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcSimplePrefsController {
    /// Creates a new `VlcSimplePrefsController` with standard window button outlets wired.
    pub fn new() -> Self {
        Self {
            show_all_button: Some(SimplePrefsButton::new("Show All", 1)),
            cancel_button: Some(SimplePrefsButton::new("Cancel", 2)),
            scroll_view: Some(SimplePrefsScrollView::default()),
            content_view: Some(SimplePrefsView {
                identifier: TOOLBAR_ID_INTERFACE.to_string(),
                width: 640,
                height: 480,
            }),
            reset_button: Some(SimplePrefsButton::new("Reset All", 3)),
            save_button: Some(SimplePrefsButton::new("Save", 4)),
            is_visible: false,
            window_level: DEFAULT_WINDOW_LEVEL,
            presentation_mode: SimplePrefsPresentationMode::Simple,
            selected_pane_identifier: TOOLBAR_ID_INTERFACE.to_string(),
            has_unsaved_changes: false,
            save_count: 0,
            reset_count: 0,
            language_code: None,
            rtl_enabled: false,
        }
    }

    /// Returns a human-readable label for a known toolbar identifier.
    pub fn label_for_toolbar_identifier(item_ident: &str) -> Option<&'static str> {
        match item_ident {
            TOOLBAR_ID_INTERFACE => Some("Interface"),
            TOOLBAR_ID_AUDIO => Some("Audio"),
            TOOLBAR_ID_VIDEO => Some("Video"),
            TOOLBAR_ID_SUBTITLES => Some("Subtitles / OSD"),
            TOOLBAR_ID_INPUT => Some("Input / Codecs"),
            TOOLBAR_ID_HOTKEYS => Some("Hotkeys"),
            _ => None,
        }
    }

    /// Returns `true` if the given BCP-47 / POSIX language code selects an RTL script.
    pub fn is_rtl_language_code(code: &str) -> bool {
        let primary = normalize_primary_language(code);
        matches!(
            primary.as_str(),
            "ar" | "ckb" | "dv" | "fa" | "he" | "iw" | "ks" | "ps" | "sd" | "syr" | "ug" | "ur"
                | "yi"
        )
    }

    /// Updates right-to-left UI settings according to the supplied language code.
    ///
    /// Mirrors `+ (BOOL)updateRightToLeftSettings`:
    /// Returns `updated = true` if a specific language (not empty / `"auto"`) was
    /// selected and RTL UI settings were updated; otherwise `updated = false`.
    pub fn update_right_to_left_settings_for_language(
        language_code: Option<&str>,
    ) -> RtlSettingsOutcome {
        let Some(raw) = language_code.map(str::trim) else {
            return RtlSettingsOutcome {
                updated: false,
                is_rtl: false,
                normalized_language: None,
            };
        };

        if raw.is_empty() || raw.eq_ignore_ascii_case("auto") {
            return RtlSettingsOutcome {
                updated: false,
                is_rtl: false,
                normalized_language: None,
            };
        }

        let normalized = normalize_primary_language(raw);
        let is_rtl = Self::is_rtl_language_code(&normalized);
        RtlSettingsOutcome {
            updated: true,
            is_rtl,
            normalized_language: Some(normalized),
        }
    }

    /// Class-method counterpart to `+ (BOOL)updateRightToLeftSettings` reading
    /// the standard `VLC_LANG` or `LANG` environment variable if set.
    pub fn update_right_to_left_settings() -> bool {
        let env_lang = std::env::var("VLC_LANG")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| std::env::var("LANG").ok());
        Self::update_right_to_left_settings_for_language(env_lang.as_deref()).updated
    }

    /// Applies the RTL evaluation to this controller's stored language and RTL state.
    pub fn apply_right_to_left_settings(&mut self, language_code: Option<&str>) -> bool {
        let outcome = Self::update_right_to_left_settings_for_language(language_code);
        if outcome.updated {
            self.language_code = outcome.normalized_language;
            self.rtl_enabled = outcome.is_rtl;
        }
        outcome.updated
    }
}

impl SimplePrefsControllerInterface for VlcSimplePrefsController {
    fn toolbar_item_for_identifier(
        &self,
        _toolbar: &SimplePrefsToolbar,
        item_ident: &str,
        will_be_inserted: bool,
    ) -> Option<SimplePrefsToolbarItem> {
        let label = Self::label_for_toolbar_identifier(item_ident)?;
        Some(SimplePrefsToolbarItem {
            item_identifier: item_ident.to_string(),
            label: label.to_string(),
            inserted_into_toolbar: will_be_inserted,
            enabled: true,
        })
    }

    fn toolbar_default_item_identifiers(&self, _toolbar: &SimplePrefsToolbar) -> Vec<String> {
        DEFAULT_TOOLBAR_IDENTIFIERS
            .iter()
            .map(|id| (*id).to_string())
            .collect()
    }

    fn toolbar_allowed_item_identifiers(&self, toolbar: &SimplePrefsToolbar) -> Vec<String> {
        self.toolbar_default_item_identifiers(toolbar)
    }

    fn show_simple_prefs(&mut self) {
        self.show_simple_prefs_with_level(DEFAULT_WINDOW_LEVEL);
    }

    fn show_simple_prefs_with_level(&mut self, window_level: isize) {
        self.window_level = window_level;
        self.presentation_mode = SimplePrefsPresentationMode::Simple;
        self.is_visible = true;
    }

    fn button_action(&mut self, sender: SimplePrefsActionSender) -> VlcResult<()> {
        match sender {
            SimplePrefsActionSender::ShowAllButton => {
                self.presentation_mode = SimplePrefsPresentationMode::ShowAll;
                Ok(())
            }
            SimplePrefsActionSender::CancelButton => {
                self.has_unsaved_changes = false;
                self.is_visible = false;
                Ok(())
            }
            SimplePrefsActionSender::SaveButton => {
                self.has_unsaved_changes = false;
                self.save_count += 1;
                self.is_visible = false;
                Ok(())
            }
            SimplePrefsActionSender::ResetButton => {
                self.reset_preferences(SimplePrefsActionSender::ResetButton)
            }
            SimplePrefsActionSender::ToolbarItem(ident) => {
                if Self::label_for_toolbar_identifier(&ident).is_none() {
                    return Err(VlcError::NotFound(format!(
                        "unknown simple prefs toolbar identifier: {ident}"
                    )));
                }
                self.selected_pane_identifier = ident.clone();
                if let Some(view) = self.content_view.as_mut() {
                    view.identifier = ident;
                }
                Ok(())
            }
            SimplePrefsActionSender::Custom(name) => {
                if name.trim().is_empty() {
                    return Err(VlcError::InvalidArg(
                        "custom buttonAction sender must not be empty".to_string(),
                    ));
                }
                self.has_unsaved_changes = true;
                Ok(())
            }
        }
    }

    fn reset_preferences(&mut self, sender: SimplePrefsActionSender) -> VlcResult<()> {
        if let SimplePrefsActionSender::Custom(ref name) = sender {
            if name.trim().is_empty() {
                return Err(VlcError::InvalidArg(
                    "resetPreferences sender must not be empty".to_string(),
                ));
            }
        }

        self.has_unsaved_changes = false;
        self.reset_count += 1;
        self.selected_pane_identifier = TOOLBAR_ID_INTERFACE.to_string();
        if let Some(view) = self.content_view.as_mut() {
            view.identifier = TOOLBAR_ID_INTERFACE.to_string();
        }
        Ok(())
    }
}

fn normalize_primary_language(code: &str) -> String {
    let trimmed = code.trim();
    let without_encoding = trimmed.split('.').next().unwrap_or(trimmed);
    let primary = without_encoding
        .split(['-', '_'])
        .next()
        .unwrap_or(without_encoding);
    primary.to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn show_simple_prefs_sets_visibility_and_window_level() {
        let mut controller = VlcSimplePrefsController::new();
        assert!(!controller.is_visible);
        assert_eq!(controller.window_level, DEFAULT_WINDOW_LEVEL);
        assert!(controller.save_button.is_some());
        assert!(controller.reset_button.is_some());

        controller.show_simple_prefs_with_level(5);
        assert!(controller.is_visible);
        assert_eq!(controller.window_level, 5);
        assert_eq!(
            controller.presentation_mode,
            SimplePrefsPresentationMode::Simple
        );

        controller.show_simple_prefs();
        assert!(controller.is_visible);
        assert_eq!(controller.window_level, DEFAULT_WINDOW_LEVEL);
    }

    #[test]
    fn toolbar_identifiers_and_item_construction() {
        let controller = VlcSimplePrefsController::new();
        let toolbar = SimplePrefsToolbar::default();

        let defaults = controller.toolbar_default_item_identifiers(&toolbar);
        let allowed = controller.toolbar_allowed_item_identifiers(&toolbar);
        assert_eq!(defaults.len(), 6);
        assert_eq!(defaults, allowed);

        let audio_item = controller
            .toolbar_item_for_identifier(&toolbar, TOOLBAR_ID_AUDIO, true)
            .expect("known toolbar identifier should produce an item");
        assert_eq!(audio_item.label, "Audio");
        assert!(audio_item.inserted_into_toolbar);

        assert!(
            controller
                .toolbar_item_for_identifier(&toolbar, "UnknownIdentifier", false)
                .is_none()
        );
    }

    #[test]
    fn button_action_and_reset_preferences_state_transitions() {
        let mut controller = VlcSimplePrefsController::new();
        controller.show_simple_prefs();

        controller
            .button_action(SimplePrefsActionSender::ToolbarItem(
                TOOLBAR_ID_VIDEO.to_string(),
            ))
            .expect("valid toolbar selection succeeds");
        assert_eq!(controller.selected_pane_identifier, TOOLBAR_ID_VIDEO);

        controller
            .button_action(SimplePrefsActionSender::Custom("toggle_osd".to_string()))
            .expect("non-empty custom action marks dirty");
        assert!(controller.has_unsaved_changes);

        controller
            .button_action(SimplePrefsActionSender::ShowAllButton)
            .expect("show all switches mode");
        assert_eq!(
            controller.presentation_mode,
            SimplePrefsPresentationMode::ShowAll
        );

        controller
            .reset_preferences(SimplePrefsActionSender::ResetButton)
            .expect("reset succeeds");
        assert_eq!(controller.reset_count, 1);
        assert!(!controller.has_unsaved_changes);
        assert_eq!(controller.selected_pane_identifier, TOOLBAR_ID_INTERFACE);

        controller
            .button_action(SimplePrefsActionSender::SaveButton)
            .expect("save succeeds");
        assert_eq!(controller.save_count, 1);
        assert!(!controller.is_visible);

        let err = controller
            .button_action(SimplePrefsActionSender::ToolbarItem("Bogus".to_string()))
            .unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));
    }

    #[test]
    fn right_to_left_language_detection_and_update_flag() {
        let auto_outcome =
            VlcSimplePrefsController::update_right_to_left_settings_for_language(Some("auto"));
        assert!(!auto_outcome.updated);
        assert!(!auto_outcome.is_rtl);

        let none_outcome =
            VlcSimplePrefsController::update_right_to_left_settings_for_language(None);
        assert!(!none_outcome.updated);

        let arabic =
            VlcSimplePrefsController::update_right_to_left_settings_for_language(Some("ar_EG.UTF-8"));
        assert!(arabic.updated);
        assert!(arabic.is_rtl);
        assert_eq!(arabic.normalized_language.as_deref(), Some("ar"));

        let english =
            VlcSimplePrefsController::update_right_to_left_settings_for_language(Some("en-US"));
        assert!(english.updated);
        assert!(!english.is_rtl);
        assert_eq!(english.normalized_language.as_deref(), Some("en"));

        let mut controller = VlcSimplePrefsController::new();
        assert!(controller.apply_right_to_left_settings(Some("he-IL")));
        assert!(controller.rtl_enabled);
        assert_eq!(controller.language_code.as_deref(), Some("he"));
    }
}
