//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/preferences/VLCSimplePrefsController.m`
//! (and its companion header `modules/gui/macosx/preferences/VLCSimplePrefsController.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/preferences/VLCSimplePrefsController.m`
//! - Copyright (C) 2008-2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, David Fuhrmann, Serhii Bykov
//! - License: GPL-2.0-or-later (compatible with MediaStrike pure-Rust port)
//!
//! This module models the Simple Preferences window controller, its AppKit-style
//! toolbar item descriptors, pane lifecycle delegation (`VLCSimplePreferencesPane`),
//! category switching, configuration saving/notification flow, and reset-confirmation
//! modal workflow without requiring Objective-C or Cocoa runtime bindings.

use std::fmt;

use crate::prelude::*;

/// Toolbar identifier (`VLCSPrefsToolbarIdentifier`).
pub const VLC_SPREFS_TOOLBAR_IDENTIFIER: &str = "Our Simple Preferences Toolbar Identifier";
/// Interface settings toolbar item identifier (`VLCIntfSettingToolbarIdentifier`).
pub const VLC_INTF_SETTING_TOOLBAR_IDENTIFIER: &str = "Intf Settings Item Identifier";
/// Audio settings toolbar item identifier (`VLCAudioSettingToolbarIdentifier`).
pub const VLC_AUDIO_SETTING_TOOLBAR_IDENTIFIER: &str = "Audio Settings Item Identifier";
/// Video settings toolbar item identifier (`VLCVideoSettingToolbarIdentifier`).
pub const VLC_VIDEO_SETTING_TOOLBAR_IDENTIFIER: &str = "Video Settings Item Identifier";
/// Subtitles / OSD settings toolbar item identifier (`VLCOSDSettingToolbarIdentifier`).
pub const VLC_OSD_SETTING_TOOLBAR_IDENTIFIER: &str = "Subtitles Settings Item Identifier";
/// Input / Codecs settings toolbar item identifier (`VLCInputSettingToolbarIdentifier`).
pub const VLC_INPUT_SETTING_TOOLBAR_IDENTIFIER: &str = "Input Settings Item Identifier";
/// Media Library settings toolbar item identifier (`VLCMediaLibrarySettingToolbarIdentifier`).
pub const VLC_MEDIA_LIBRARY_SETTING_TOOLBAR_IDENTIFIER: &str =
    "Media Library Settings Item Identifier";
/// Hotkeys settings toolbar item identifier (`VLCHotkeysSettingToolbarIdentifier`).
pub const VLC_HOTKEYS_SETTING_TOOLBAR_IDENTIFIER: &str = "Hotkeys Settings Item Identifier";
/// Flexible space toolbar item identifier (`NSToolbarFlexibleSpaceItemIdentifier`).
pub const NS_TOOLBAR_FLEXIBLE_SPACE_ITEM_IDENTIFIER: &str =
    "NSToolbarFlexibleSpaceItemIdentifier";

/// Notification posted after preferences are saved (`VLCConfigurationChangedNotification`).
pub const VLC_CONFIGURATION_CHANGED_NOTIFICATION: &str = "VLCConfigurationChangedNotification";

/// Category titles and tooltips from `include/vlc_config_cat.h`.
pub const INTF_TITLE: &str = "Interface";
pub const INTF_TOOLTIP: &str = "Interface Settings";
pub const AUDIO_TITLE: &str = "Audio";
pub const AUDIO_TOOLTIP: &str = "Audio Settings";
pub const VIDEO_TITLE: &str = "Video";
pub const VIDEO_TOOLTIP: &str = "Video Settings";
pub const SUBPIC_TITLE: &str = "Subtitles / OSD";
pub const SUBPIC_TOOLTIP: &str = "Subtitle & On Screen Display Settings";
pub const INPUT_TITLE: &str = "Input / Codecs";
pub const INPUT_TOOLTIP: &str = "Input & Codec Settings";
pub const ML_TITLE: &str = "Media Library";
pub const ML_TOOLTIP: &str = "Media Library Settings";
pub const HOTKEYS_TITLE: &str = "Hotkeys";
pub const HOTKEYS_TOOLTIP: &str = "Hotkeys Settings";

/// Localized UI string defaults used in `-initStrings` and `-resetPreferences:`.
pub const LABEL_SHOW_ALL: &str = "Show All";
pub const LABEL_CANCEL: &str = "Cancel";
pub const LABEL_RESET_ALL: &str = "Reset All";
pub const LABEL_SAVE: &str = "Save";
pub const LABEL_PREFERENCES_WINDOW_TITLE: &str = "Preferences";
pub const LABEL_RESET_PREFS_TITLE: &str = "Reset Preferences";
pub const LABEL_CONTINUE: &str = "Continue";
pub const LABEL_RESET_PREFS_INFORMATIVE: &str = "This will reset VLC media player's preferences.\n\n\
Note that VLC will restart during the process, so your current play queue will be emptied and eventual playback, streaming or transcoding activities will stop immediately.\n\n\
The Media Library will not be affected.\n\n\
Are you sure you want to continue?";

/// Simple Preferences pane categories.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SimplePrefsCategory {
    Interface,
    Audio,
    Video,
    SubtitlesOsd,
    InputCodecs,
    MediaLibrary,
    Hotkeys,
}

impl SimplePrefsCategory {
    /// Returns the toolbar identifier corresponding to this category.
    pub const fn toolbar_identifier(self) -> &'static str {
        match self {
            Self::Interface => VLC_INTF_SETTING_TOOLBAR_IDENTIFIER,
            Self::Audio => VLC_AUDIO_SETTING_TOOLBAR_IDENTIFIER,
            Self::Video => VLC_VIDEO_SETTING_TOOLBAR_IDENTIFIER,
            Self::SubtitlesOsd => VLC_OSD_SETTING_TOOLBAR_IDENTIFIER,
            Self::InputCodecs => VLC_INPUT_SETTING_TOOLBAR_IDENTIFIER,
            Self::MediaLibrary => VLC_MEDIA_LIBRARY_SETTING_TOOLBAR_IDENTIFIER,
            Self::Hotkeys => VLC_HOTKEYS_SETTING_TOOLBAR_IDENTIFIER,
        }
    }

    /// Returns the category title (`INTF_TITLE`, `AUDIO_TITLE`, etc.).
    pub const fn title(self) -> &'static str {
        match self {
            Self::Interface => INTF_TITLE,
            Self::Audio => AUDIO_TITLE,
            Self::Video => VIDEO_TITLE,
            Self::SubtitlesOsd => SUBPIC_TITLE,
            Self::InputCodecs => INPUT_TITLE,
            Self::MediaLibrary => ML_TITLE,
            Self::Hotkeys => HOTKEYS_TITLE,
        }
    }

    /// Returns the category tooltip (`INTF_TOOLTIP`, `AUDIO_TOOLTIP`, etc.).
    pub const fn tooltip(self) -> &'static str {
        match self {
            Self::Interface => INTF_TOOLTIP,
            Self::Audio => AUDIO_TOOLTIP,
            Self::Video => VIDEO_TOOLTIP,
            Self::SubtitlesOsd => SUBPIC_TOOLTIP,
            Self::InputCodecs => INPUT_TOOLTIP,
            Self::MediaLibrary => ML_TOOLTIP,
            Self::Hotkeys => HOTKEYS_TOOLTIP,
        }
    }

    /// Maps a toolbar item identifier back to a category.
    pub fn from_toolbar_identifier(ident: &str) -> Option<Self> {
        match ident {
            VLC_INTF_SETTING_TOOLBAR_IDENTIFIER => Some(Self::Interface),
            VLC_AUDIO_SETTING_TOOLBAR_IDENTIFIER => Some(Self::Audio),
            VLC_VIDEO_SETTING_TOOLBAR_IDENTIFIER => Some(Self::Video),
            VLC_OSD_SETTING_TOOLBAR_IDENTIFIER => Some(Self::SubtitlesOsd),
            VLC_INPUT_SETTING_TOOLBAR_IDENTIFIER => Some(Self::InputCodecs),
            VLC_MEDIA_LIBRARY_SETTING_TOOLBAR_IDENTIFIER => Some(Self::MediaLibrary),
            VLC_HOTKEYS_SETTING_TOOLBAR_IDENTIFIER => Some(Self::Hotkeys),
            _ => None,
        }
    }
}

/// Action triggered by clicking a Simple Preferences toolbar item.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SimplePrefsToolbarAction {
    ShowInterfaceSettings,
    ShowAudioSettings,
    ShowVideoSettings,
    ShowOsdSettings,
    ShowInputSettings,
    ShowMediaLibrarySettings,
    ShowHotkeySettings,
}

/// Toolbar item descriptor mirroring `create_toolbar_item(...)` in `VLCSimplePrefsController.m`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ToolbarItem {
    pub item_identifier: String,
    pub label: String,
    pub palette_label: String,
    pub tool_tip: String,
    pub system_symbol_name: String,
    pub fallback_image_name: String,
    pub accessibility_description: String,
    pub action: SimplePrefsToolbarAction,
    pub enabled: bool,
    pub autovalidates: bool,
}

impl ToolbarItem {
    /// Mirrors `create_toolbar_item(...)` from `VLCSimplePrefsController.m`.
    pub fn create(
        item_ident: impl Into<String>,
        name: impl Into<String>,
        desc: impl Into<String>,
        symbol: impl Into<String>,
        fallback: impl Into<String>,
        action: SimplePrefsToolbarAction,
    ) -> Self {
        let name_str = name.into();
        let desc_str = desc.into();
        Self {
            item_identifier: item_ident.into(),
            label: name_str.clone(),
            palette_label: desc_str.clone(),
            tool_tip: desc_str,
            system_symbol_name: symbol.into(),
            fallback_image_name: fallback.into(),
            accessibility_description: name_str,
            action,
            enabled: true,
            autovalidates: true,
        }
    }
}

/// AppKit `NSToolbarDisplayMode` subset used by `VLCSimplePrefsController`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ToolbarDisplayMode {
    Default,
    #[default]
    IconAndLabel,
    IconOnly,
    LabelOnly,
}

/// AppKit `NSToolbarSizeMode` subset used by `VLCSimplePrefsController`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ToolbarSizeMode {
    Default,
    #[default]
    Regular,
    Small,
}

/// AppKit `NSWindowToolbarStyle` subset used on macOS 11+.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum WindowToolbarStyle {
    #[default]
    Automatic,
    Expanded,
    Preference,
    Unified,
    UnifiedCompact,
}

/// AppKit `NSWindowCollectionBehavior` flags used by the preferences window.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum WindowCollectionBehavior {
    #[default]
    Default,
    FullScreenAuxiliary,
}

/// Configuration state of the Simple Preferences window toolbar.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ToolbarConfig {
    pub identifier: String,
    pub allows_user_customization: bool,
    pub autosaves_configuration: bool,
    pub display_mode: ToolbarDisplayMode,
    pub size_mode: ToolbarSizeMode,
    pub selected_item_identifier: Option<String>,
}

impl Default for ToolbarConfig {
    fn default() -> Self {
        Self {
            identifier: VLC_SPREFS_TOOLBAR_IDENTIFIER.to_string(),
            allows_user_customization: false,
            autosaves_configuration: false,
            display_mode: ToolbarDisplayMode::IconAndLabel,
            size_mode: ToolbarSizeMode::Regular,
            selected_item_identifier: None,
        }
    }
}

/// Protocol `VLCSimplePreferencesPane` from `VLCSimplePreferencesPane.h`.
pub trait SimplePreferencesPane {
    fn setup_controls(&mut self);
    fn reset_controls(&mut self);
    fn save_changed_settings(&mut self);
}

/// Generic state tracker for a preference pane controller.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PreferencePaneState {
    pub view_name: String,
    pub setup_count: u64,
    pub reset_count: u64,
    pub save_count: u64,
    pub dirty: bool,
}

impl PreferencePaneState {
    pub fn new(view_name: impl Into<String>) -> Self {
        Self {
            view_name: view_name.into(),
            setup_count: 0,
            reset_count: 0,
            save_count: 0,
            dirty: false,
        }
    }
}

impl SimplePreferencesPane for PreferencePaneState {
    fn setup_controls(&mut self) {
        self.setup_count += 1;
    }

    fn reset_controls(&mut self) {
        self.reset_count += 1;
        self.dirty = false;
    }

    fn save_changed_settings(&mut self) {
        self.save_count += 1;
        self.dirty = false;
    }
}

/// Subtitles pane state extending `PreferencePaneState` with font-panel lifecycle.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubtitlesPaneState {
    pub pane: PreferencePaneState,
    pub font_panel_open: bool,
    pub font_panel_close_count: u64,
}

impl SubtitlesPaneState {
    pub fn new() -> Self {
        Self {
            pane: PreferencePaneState::new("SubtitlesPreferencesView"),
            font_panel_open: false,
            font_panel_close_count: 0,
        }
    }

    /// Mirrors `-[VLCSubtitlesPreferencesController closeFontPanel]`.
    pub fn close_font_panel(&mut self) {
        self.font_panel_open = false;
        self.font_panel_close_count += 1;
    }
}

impl Default for SubtitlesPaneState {
    fn default() -> Self {
        Self::new()
    }
}

impl SimplePreferencesPane for SubtitlesPaneState {
    fn setup_controls(&mut self) {
        self.pane.setup_controls();
    }

    fn reset_controls(&mut self) {
        self.pane.reset_controls();
    }

    fn save_changed_settings(&mut self) {
        self.pane.save_changed_settings();
    }
}

/// Action buttons in the Simple Preferences window footer.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SimplePrefsButton {
    Cancel,
    Save,
    ShowAll,
    ResetAll,
    Unknown,
}

/// Alert modal style matching `NSAlertStyle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AlertStyle {
    Informational,
    Warning,
    Critical,
}

/// Modal response for the reset-preferences confirmation sheet.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AlertResponse {
    /// First button (`Cancel`).
    FirstButtonReturn,
    /// Second button (`Continue`, `NSAlertSecondButtonReturn`).
    SecondButtonReturn,
}

/// Descriptor for the `resetPreferences:` confirmation alert sheet.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ResetPreferencesAlert {
    pub style: AlertStyle,
    pub message_text: String,
    pub informative_text: String,
    pub buttons: Vec<String>,
}

impl ResetPreferencesAlert {
    pub fn new() -> Self {
        Self {
            style: AlertStyle::Informational,
            message_text: LABEL_RESET_PREFS_TITLE.to_string(),
            informative_text: LABEL_RESET_PREFS_INFORMATIVE.to_string(),
            buttons: vec![LABEL_CANCEL.to_string(), LABEL_CONTINUE.to_string()],
        }
    }
}

impl Default for ResetPreferencesAlert {
    fn default() -> Self {
        Self::new()
    }
}

/// Host abstraction bridging `VLCMain`, `config_SaveConfigFile`, `fixIntfSettings`,
/// and `NSNotificationCenter` calls in `VLCSimplePrefsController.m`.
pub trait SimplePrefsHost {
    /// Mirrors `VLCMain.sharedInstance.libraryController.shouldUseMediaLibrary`.
    fn should_use_media_library(&self) -> bool;

    /// Mirrors `VLCMain.sharedInstance.libraryController.libraryModel != nil`.
    fn has_library_model(&self) -> bool;

    /// Mirrors `fixIntfSettings()`.
    fn fix_intf_settings(&mut self);

    /// Mirrors `config_SaveConfigFile(p_intf)`.
    fn save_config_file(&mut self) -> VlcResult<()>;

    /// Mirrors `[NSNotificationCenter.defaultCenter postNotificationName:VLCConfigurationChangedNotification object:nil]`.
    fn post_notification(&mut self, name: &str);

    /// Mirrors `[VLCMain.sharedInstance.preferences showPrefsWithLevel:level]`.
    fn show_advanced_prefs_with_level(&mut self, window_level: i64);

    /// Mirrors `[VLCMain.sharedInstance resetPreferences]`.
    fn reset_preferences(&mut self);

    /// Mirrors `[VLCInterfacePreferencesController updateRightToLeftSettings]`.
    fn update_right_to_left_settings(&self) -> bool;

    /// Mirrors `msg_Warn(p_intf, ...)`.
    fn log_warn(&mut self, message: &str);
}

/// Pure-Rust default host implementation suitable for headless execution and unit tests.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DefaultSimplePrefsHost {
    pub use_media_library: bool,
    pub library_model_loaded: bool,
    pub rtl_language_selected: bool,
    pub fix_intf_settings_calls: u64,
    pub save_config_calls: u64,
    pub posted_notifications: Vec<String>,
    pub advanced_prefs_shown_levels: Vec<i64>,
    pub reset_preferences_calls: u64,
    pub warnings: Vec<String>,
    pub fail_on_save: bool,
}

impl Default for DefaultSimplePrefsHost {
    fn default() -> Self {
        Self {
            use_media_library: true,
            library_model_loaded: true,
            rtl_language_selected: false,
            fix_intf_settings_calls: 0,
            save_config_calls: 0,
            posted_notifications: Vec::new(),
            advanced_prefs_shown_levels: Vec::new(),
            reset_preferences_calls: 0,
            warnings: Vec::new(),
            fail_on_save: false,
        }
    }
}

impl SimplePrefsHost for DefaultSimplePrefsHost {
    fn should_use_media_library(&self) -> bool {
        self.use_media_library
    }

    fn has_library_model(&self) -> bool {
        self.library_model_loaded
    }

    fn fix_intf_settings(&mut self) {
        self.fix_intf_settings_calls += 1;
    }

    fn save_config_file(&mut self) -> VlcResult<()> {
        if self.fail_on_save {
            return Err(VlcError::Io("failed to save vlcrc configuration".to_string()));
        }
        self.save_config_calls += 1;
        Ok(())
    }

    fn post_notification(&mut self, name: &str) {
        self.posted_notifications.push(name.to_string());
    }

    fn show_advanced_prefs_with_level(&mut self, window_level: i64) {
        self.advanced_prefs_shown_levels.push(window_level);
    }

    fn reset_preferences(&mut self) {
        self.reset_preferences_calls += 1;
    }

    fn update_right_to_left_settings(&self) -> bool {
        self.rtl_language_selected
    }

    fn log_warn(&mut self, message: &str) {
        self.warnings.push(message.to_string());
    }
}

/// Controller mirroring `VLCSimplePrefsController` in `VLCSimplePrefsController.m`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCSimplePrefsController {
    pub window_nib_name: String,
    pub has_intf: bool,
    pub window_loaded: bool,
    pub window_visible: bool,
    pub window_level: i64,
    pub window_title: String,
    pub toolbar_style: WindowToolbarStyle,
    pub collection_behavior: WindowCollectionBehavior,
    pub hides_on_deactivate: bool,
    pub toolbar: ToolbarConfig,

    // Footer button titles initialized in `-initStrings`
    pub show_all_button_title: String,
    pub cancel_button_title: String,
    pub reset_button_title: String,
    pub save_button_title: String,

    // Sub-pane controllers
    pub interface_preferences_controller: PreferencePaneState,
    pub audio_preferences_controller: PreferencePaneState,
    pub video_preferences_controller: PreferencePaneState,
    pub input_preferences_controller: PreferencePaneState,
    pub subtitles_preferences_controller: SubtitlesPaneState,
    pub hotkey_preferences_controller: PreferencePaneState,
    pub media_library_management_controller: PreferencePaneState,

    // Active category view & scroll/layout state
    pub active_category: Option<SimplePrefsCategory>,
    pub active_content_view: Option<String>,
    pub content_clip_constraints: Vec<String>,
    pub scroll_layout_passes: u64,
    pub scrollers_flashed_count: u64,
    pub pending_reset_alert: Option<ResetPreferencesAlert>,

    // Cached toolbar identifiers (mirrors `dispatch_once` in `-toolbarIdentifiers`)
    cached_toolbar_identifiers: Option<Vec<String>>,
}

impl Default for VLCSimplePrefsController {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for VLCSimplePrefsController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCSimplePrefsController(window={}, loaded={}, visible={}, category={:?})",
            self.window_title, self.window_loaded, self.window_visible, self.active_category
        )
    }
}

impl VLCSimplePrefsController {
    /// Mirrors `-[VLCSimplePrefsController init]`.
    pub fn new() -> Self {
        Self {
            window_nib_name: "SimplePreferences".to_string(),
            has_intf: true,
            window_loaded: false,
            window_visible: false,
            window_level: 0,
            window_title: String::new(),
            toolbar_style: WindowToolbarStyle::Automatic,
            collection_behavior: WindowCollectionBehavior::Default,
            hides_on_deactivate: false,
            toolbar: ToolbarConfig::default(),
            show_all_button_title: String::new(),
            cancel_button_title: String::new(),
            reset_button_title: String::new(),
            save_button_title: String::new(),
            interface_preferences_controller: PreferencePaneState::new("InterfacePreferencesView"),
            audio_preferences_controller: PreferencePaneState::new("AudioPreferencesView"),
            video_preferences_controller: PreferencePaneState::new("VideoPreferencesView"),
            input_preferences_controller: PreferencePaneState::new("InputPreferencesView"),
            subtitles_preferences_controller: SubtitlesPaneState::new(),
            hotkey_preferences_controller: PreferencePaneState::new("HotkeyPreferencesView"),
            media_library_management_controller: PreferencePaneState::new(
                "MediaLibraryManagementView",
            ),
            active_category: None,
            active_content_view: None,
            content_clip_constraints: Vec::new(),
            scroll_layout_passes: 0,
            scrollers_flashed_count: 0,
            pending_reset_alert: None,
            cached_toolbar_identifiers: None,
        }
    }

    /// Mirrors `-[VLCSimplePrefsController windowDidLoad]`.
    pub fn window_did_load(&mut self) {
        self.init_strings();

        self.toolbar = ToolbarConfig {
            identifier: VLC_SPREFS_TOOLBAR_IDENTIFIER.to_string(),
            allows_user_customization: false,
            autosaves_configuration: false,
            display_mode: ToolbarDisplayMode::IconAndLabel,
            size_mode: ToolbarSizeMode::Regular,
            selected_item_identifier: self.toolbar.selected_item_identifier.clone(),
        };

        self.toolbar_style = WindowToolbarStyle::Preference;
        self.collection_behavior = WindowCollectionBehavior::FullScreenAuxiliary;
        self.hides_on_deactivate = true;

        self.setup_preference_panes();

        // Mirrors horizontal constraint `|[view]|` added to `_contentView.superview`.
        self.content_clip_constraints = vec!["|[view]|".to_string()];

        self.media_library_management_controller.setup_controls();
        self.window_loaded = true;
    }

    /// Calls `setupControls` on all 6 panes returned by `-preferencePanes`.
    fn setup_preference_panes(&mut self) {
        self.interface_preferences_controller.setup_controls();
        self.audio_preferences_controller.setup_controls();
        self.video_preferences_controller.setup_controls();
        self.input_preferences_controller.setup_controls();
        self.subtitles_preferences_controller.setup_controls();
        self.hotkey_preferences_controller.setup_controls();
    }

    /// Mirrors `create_toolbar_item(...)`.
    pub fn create_toolbar_item(
        item_ident: &str,
        name: &str,
        desc: &str,
        symbol: &str,
        fallback: &str,
        action: SimplePrefsToolbarAction,
    ) -> ToolbarItem {
        ToolbarItem::create(item_ident, name, desc, symbol, fallback, action)
    }

    /// Mirrors `-[VLCSimplePrefsController toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:]`.
    pub fn toolbar_item_for_identifier(
        &self,
        item_ident: &str,
        _will_be_inserted: bool,
    ) -> Option<ToolbarItem> {
        match item_ident {
            VLC_INTF_SETTING_TOOLBAR_IDENTIFIER => Some(Self::create_toolbar_item(
                item_ident,
                INTF_TITLE,
                INTF_TOOLTIP,
                "macwindow",
                "VLCInterfaceCone",
                SimplePrefsToolbarAction::ShowInterfaceSettings,
            )),
            VLC_AUDIO_SETTING_TOOLBAR_IDENTIFIER => Some(Self::create_toolbar_item(
                item_ident,
                AUDIO_TITLE,
                AUDIO_TOOLTIP,
                "speaker.wave.2",
                "VLCAudioCone",
                SimplePrefsToolbarAction::ShowAudioSettings,
            )),
            VLC_VIDEO_SETTING_TOOLBAR_IDENTIFIER => Some(Self::create_toolbar_item(
                item_ident,
                VIDEO_TITLE,
                VIDEO_TOOLTIP,
                "film",
                "VLCVideoCone",
                SimplePrefsToolbarAction::ShowVideoSettings,
            )),
            VLC_OSD_SETTING_TOOLBAR_IDENTIFIER => Some(Self::create_toolbar_item(
                item_ident,
                SUBPIC_TITLE,
                SUBPIC_TOOLTIP,
                "captions.bubble",
                "VLCSubtitleCone",
                SimplePrefsToolbarAction::ShowOsdSettings,
            )),
            VLC_INPUT_SETTING_TOOLBAR_IDENTIFIER => Some(Self::create_toolbar_item(
                item_ident,
                INPUT_TITLE,
                INPUT_TOOLTIP,
                "cable.connector",
                "VLCInputCone",
                SimplePrefsToolbarAction::ShowInputSettings,
            )),
            VLC_MEDIA_LIBRARY_SETTING_TOOLBAR_IDENTIFIER => Some(Self::create_toolbar_item(
                item_ident,
                ML_TITLE,
                ML_TOOLTIP,
                "books.vertical",
                "NSFolderSmart",
                SimplePrefsToolbarAction::ShowMediaLibrarySettings,
            )),
            VLC_HOTKEYS_SETTING_TOOLBAR_IDENTIFIER => Some(Self::create_toolbar_item(
                item_ident,
                HOTKEYS_TITLE,
                HOTKEYS_TOOLTIP,
                "keyboard",
                "VLCHotkeysCone",
                SimplePrefsToolbarAction::ShowHotkeySettings,
            )),
            _ => None,
        }
    }

    /// Mirrors `-[VLCSimplePrefsController toolbarIdentifiers]` (once-initialized list
    /// conditional on `shouldUseMediaLibrary`).
    pub fn toolbar_identifiers(&mut self, host: &dyn SimplePrefsHost) -> &[String] {
        if self.cached_toolbar_identifiers.is_none() {
            let mut ids = vec![
                VLC_INTF_SETTING_TOOLBAR_IDENTIFIER.to_string(),
                VLC_AUDIO_SETTING_TOOLBAR_IDENTIFIER.to_string(),
                VLC_VIDEO_SETTING_TOOLBAR_IDENTIFIER.to_string(),
                VLC_OSD_SETTING_TOOLBAR_IDENTIFIER.to_string(),
                VLC_INPUT_SETTING_TOOLBAR_IDENTIFIER.to_string(),
            ];
            if host.should_use_media_library() {
                ids.push(VLC_MEDIA_LIBRARY_SETTING_TOOLBAR_IDENTIFIER.to_string());
            }
            ids.push(VLC_HOTKEYS_SETTING_TOOLBAR_IDENTIFIER.to_string());
            ids.push(NS_TOOLBAR_FLEXIBLE_SPACE_ITEM_IDENTIFIER.to_string());
            self.cached_toolbar_identifiers = Some(ids);
        }
        self.cached_toolbar_identifiers.as_deref().unwrap_or(&[])
    }

    /// Mirrors `-[VLCSimplePrefsController toolbarDefaultItemIdentifiers:]`.
    pub fn toolbar_default_item_identifiers(&mut self, host: &dyn SimplePrefsHost) -> &[String] {
        self.toolbar_identifiers(host)
    }

    /// Mirrors `-[VLCSimplePrefsController toolbarAllowedItemIdentifiers:]`.
    pub fn toolbar_allowed_item_identifiers(&mut self, host: &dyn SimplePrefsHost) -> &[String] {
        self.toolbar_identifiers(host)
    }

    /// Mirrors `-[VLCSimplePrefsController toolbarSelectableItemIdentifiers:]`.
    pub fn toolbar_selectable_item_identifiers(
        &mut self,
        host: &dyn SimplePrefsHost,
    ) -> &[String] {
        self.toolbar_identifiers(host)
    }

    /// Mirrors `-[VLCSimplePrefsController validateToolbarItem:]`.
    pub fn validate_toolbar_item(&self, item_ident: &str, host: &dyn SimplePrefsHost) -> bool {
        if item_ident == VLC_MEDIA_LIBRARY_SETTING_TOOLBAR_IDENTIFIER {
            return host.has_library_model();
        }
        true
    }

    /// Mirrors `-[VLCSimplePrefsController initStrings]`.
    pub fn init_strings(&mut self) {
        self.show_all_button_title = LABEL_SHOW_ALL.to_string();
        self.cancel_button_title = LABEL_CANCEL.to_string();
        self.reset_button_title = LABEL_RESET_ALL.to_string();
        self.save_button_title = LABEL_SAVE.to_string();
        self.window_title = LABEL_PREFERENCES_WINDOW_TITLE.to_string();
    }

    /// Returns references to the 6 panes in `-preferencePanes` order.
    pub fn preference_panes(&self) -> [&dyn SimplePreferencesPane; 6] {
        [
            &self.interface_preferences_controller,
            &self.audio_preferences_controller,
            &self.video_preferences_controller,
            &self.input_preferences_controller,
            &self.subtitles_preferences_controller,
            &self.hotkey_preferences_controller,
        ]
    }

    /// Mirrors `-[VLCSimplePrefsController resetControls]`.
    pub fn reset_controls(&mut self) {
        self.interface_preferences_controller.reset_controls();
        self.audio_preferences_controller.reset_controls();
        self.video_preferences_controller.reset_controls();
        self.input_preferences_controller.reset_controls();
        self.subtitles_preferences_controller.reset_controls();
        self.hotkey_preferences_controller.reset_controls();
    }

    /// Mirrors `-[VLCSimplePrefsController showSimplePrefs]`.
    pub fn show_simple_prefs(&mut self) {
        if self.toolbar.selected_item_identifier.is_none() {
            self.toolbar.selected_item_identifier =
                Some(VLC_INTF_SETTING_TOOLBAR_IDENTIFIER.to_string());
            self.show_interface_settings();
        }

        self.reset_controls();
        self.window_visible = true;
    }

    /// Mirrors `-[VLCSimplePrefsController showSimplePrefsWithLevel:]`.
    pub fn show_simple_prefs_with_level(&mut self, window_level: i64) {
        self.window_level = window_level;
        self.show_simple_prefs();
    }

    /// Selects a toolbar item and triggers its corresponding category view action.
    pub fn select_toolbar_item(
        &mut self,
        item_ident: &str,
        host: &dyn SimplePrefsHost,
    ) -> VlcResult<()> {
        let valid_ids = self.toolbar_identifiers(host);
        if !valid_ids.iter().any(|id| id == item_ident) {
            return Err(VlcError::NotFound(format!(
                "unknown toolbar identifier: {item_ident}"
            )));
        }
        let item = self
            .toolbar_item_for_identifier(item_ident, true)
            .ok_or_else(|| {
                VlcError::Unsupported(format!(
                    "toolbar item is not selectable: {item_ident}"
                ))
            })?;
        if !self.validate_toolbar_item(item_ident, host) {
            return Err(VlcError::Unsupported(format!(
                "toolbar item disabled: {item_ident}"
            )));
        }

        self.toolbar.selected_item_identifier = Some(item_ident.to_string());
        match item.action {
            SimplePrefsToolbarAction::ShowInterfaceSettings => self.show_interface_settings(),
            SimplePrefsToolbarAction::ShowAudioSettings => self.show_audio_settings(),
            SimplePrefsToolbarAction::ShowVideoSettings => self.show_video_settings(),
            SimplePrefsToolbarAction::ShowOsdSettings => self.show_osd_settings(),
            SimplePrefsToolbarAction::ShowInputSettings => self.show_input_settings(),
            SimplePrefsToolbarAction::ShowMediaLibrarySettings => {
                self.show_media_library_settings()
            }
            SimplePrefsToolbarAction::ShowHotkeySettings => self.show_hotkey_settings(),
        }
        Ok(())
    }

    /// Mirrors `-[VLCSimplePrefsController buttonAction:]`.
    pub fn button_action(
        &mut self,
        sender: SimplePrefsButton,
        host: &mut dyn SimplePrefsHost,
    ) -> VlcResult<()> {
        match sender {
            SimplePrefsButton::Cancel => {
                self.subtitles_preferences_controller.close_font_panel();
                self.window_visible = false;
                Ok(())
            }
            SimplePrefsButton::Save => {
                self.save_changed_settings(host)?;
                self.subtitles_preferences_controller.close_font_panel();
                self.window_visible = false;
                Ok(())
            }
            SimplePrefsButton::ShowAll => {
                self.window_visible = false;
                host.show_advanced_prefs_with_level(self.window_level);
                Ok(())
            }
            SimplePrefsButton::ResetAll => {
                let _ = self.reset_preferences();
                Ok(())
            }
            SimplePrefsButton::Unknown => {
                host.log_warn("unknown buttonAction sender");
                Ok(())
            }
        }
    }

    /// Mirrors `-[VLCSimplePrefsController resetPreferences:]` by creating and staging
    /// the confirmation sheet alert.
    pub fn reset_preferences(&mut self) -> ResetPreferencesAlert {
        let alert = ResetPreferencesAlert::new();
        self.pending_reset_alert = Some(alert.clone());
        alert
    }

    /// Completes the modal sheet callback for `resetPreferences:`.
    pub fn complete_reset_preferences(
        &mut self,
        return_code: AlertResponse,
        host: &mut dyn SimplePrefsHost,
    ) {
        self.pending_reset_alert = None;
        if return_code == AlertResponse::SecondButtonReturn {
            host.reset_preferences();
        }
    }

    /// Mirrors `+[VLCSimplePrefsController updateRightToLeftSettings]`.
    pub fn update_right_to_left_settings(host: &dyn SimplePrefsHost) -> bool {
        host.update_right_to_left_settings()
    }

    /// Mirrors `-[VLCSimplePrefsController saveChangedSettings]`.
    pub fn save_changed_settings(&mut self, host: &mut dyn SimplePrefsHost) -> VlcResult<()> {
        self.interface_preferences_controller.save_changed_settings();
        self.audio_preferences_controller.save_changed_settings();
        self.video_preferences_controller.save_changed_settings();
        self.input_preferences_controller.save_changed_settings();
        self.subtitles_preferences_controller.save_changed_settings();
        self.hotkey_preferences_controller.save_changed_settings();

        host.fix_intf_settings();
        host.save_config_file()?;
        host.post_notification(VLC_CONFIGURATION_CHANGED_NOTIFICATION);
        Ok(())
    }

    /// Mirrors `-[VLCSimplePrefsController showSettingsForCategory:title:]`.
    pub fn show_settings_for_category(&mut self, category_view: &str, title: &str) {
        self.window_title = title.to_string();
        self.active_content_view = Some(category_view.to_string());
        self.active_category = match category_view {
            v if v == self.interface_preferences_controller.view_name => {
                Some(SimplePrefsCategory::Interface)
            }
            v if v == self.audio_preferences_controller.view_name => {
                Some(SimplePrefsCategory::Audio)
            }
            v if v == self.video_preferences_controller.view_name => {
                Some(SimplePrefsCategory::Video)
            }
            v if v == self.subtitles_preferences_controller.pane.view_name => {
                Some(SimplePrefsCategory::SubtitlesOsd)
            }
            v if v == self.input_preferences_controller.view_name => {
                Some(SimplePrefsCategory::InputCodecs)
            }
            v if v == self.hotkey_preferences_controller.view_name => {
                Some(SimplePrefsCategory::Hotkeys)
            }
            v if v == self.media_library_management_controller.view_name => {
                Some(SimplePrefsCategory::MediaLibrary)
            }
            _ => None,
        };
        self.content_clip_constraints = vec!["|[view]|".to_string(), "V:|[view]|".to_string()];
        self.scroll_layout_passes += 1;
        self.scrollers_flashed_count += 1;
    }

    /// Mirrors `-[VLCSimplePrefsController showInterfaceSettings]`.
    pub fn show_interface_settings(&mut self) {
        let view_name = self.interface_preferences_controller.view_name.clone();
        self.show_settings_for_category(&view_name, INTF_TITLE);
    }

    /// Mirrors `-[VLCSimplePrefsController showAudioSettings]`.
    pub fn show_audio_settings(&mut self) {
        let view_name = self.audio_preferences_controller.view_name.clone();
        self.show_settings_for_category(&view_name, AUDIO_TITLE);
    }

    /// Mirrors `-[VLCSimplePrefsController showVideoSettings]`.
    pub fn show_video_settings(&mut self) {
        let view_name = self.video_preferences_controller.view_name.clone();
        self.show_settings_for_category(&view_name, VIDEO_TITLE);
    }

    /// Mirrors `-[VLCSimplePrefsController showOSDSettings]`.
    pub fn show_osd_settings(&mut self) {
        let view_name = self.subtitles_preferences_controller.pane.view_name.clone();
        self.show_settings_for_category(&view_name, SUBPIC_TITLE);
    }

    /// Mirrors `-[VLCSimplePrefsController showInputSettings]`.
    pub fn show_input_settings(&mut self) {
        let view_name = self.input_preferences_controller.view_name.clone();
        self.show_settings_for_category(&view_name, INPUT_TITLE);
    }

    /// Mirrors `-[VLCSimplePrefsController showHotkeySettings]`.
    pub fn show_hotkey_settings(&mut self) {
        let view_name = self.hotkey_preferences_controller.view_name.clone();
        self.show_settings_for_category(&view_name, HOTKEYS_TITLE);
    }

    /// Mirrors `-[VLCSimplePrefsController showMediaLibrarySettings]`.
    pub fn show_media_library_settings(&mut self) {
        let view_name = self.media_library_management_controller.view_name.clone();
        self.show_settings_for_category(&view_name, ML_TITLE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolbar_identifiers_and_validation_respect_media_library_flags() {
        let mut host = DefaultSimplePrefsHost {
            use_media_library: true,
            library_model_loaded: false,
            ..Default::default()
        };
        let mut ctrl = VLCSimplePrefsController::new();

        let ids = ctrl.toolbar_identifiers(&host);
        assert_eq!(ids.len(), 8);
        assert!(ids.contains(&VLC_MEDIA_LIBRARY_SETTING_TOOLBAR_IDENTIFIER.to_string()));
        assert_eq!(
            ids.last().map(String::as_str),
            Some(NS_TOOLBAR_FLEXIBLE_SPACE_ITEM_IDENTIFIER)
        );

        assert!(!ctrl.validate_toolbar_item(VLC_MEDIA_LIBRARY_SETTING_TOOLBAR_IDENTIFIER, &host));
        assert!(ctrl.validate_toolbar_item(VLC_AUDIO_SETTING_TOOLBAR_IDENTIFIER, &host));

        host.library_model_loaded = true;
        assert!(ctrl.validate_toolbar_item(VLC_MEDIA_LIBRARY_SETTING_TOOLBAR_IDENTIFIER, &host));

        let mut ctrl_no_ml = VLCSimplePrefsController::new();
        host.use_media_library = false;
        let ids_no_ml = ctrl_no_ml.toolbar_identifiers(&host);
        assert_eq!(ids_no_ml.len(), 7);
        assert!(!ids_no_ml.contains(&VLC_MEDIA_LIBRARY_SETTING_TOOLBAR_IDENTIFIER.to_string()));
    }

    #[test]
    fn window_did_load_and_show_simple_prefs_selects_interface_default() {
        let mut ctrl = VLCSimplePrefsController::new();
        ctrl.window_did_load();

        assert!(ctrl.window_loaded);
        assert_eq!(ctrl.show_all_button_title, LABEL_SHOW_ALL);
        assert_eq!(ctrl.cancel_button_title, LABEL_CANCEL);
        assert_eq!(ctrl.reset_button_title, LABEL_RESET_ALL);
        assert_eq!(ctrl.save_button_title, LABEL_SAVE);
        assert_eq!(ctrl.toolbar_style, WindowToolbarStyle::Preference);
        assert_eq!(
            ctrl.collection_behavior,
            WindowCollectionBehavior::FullScreenAuxiliary
        );
        assert!(ctrl.hides_on_deactivate);
        assert_eq!(ctrl.media_library_management_controller.setup_count, 1);

        ctrl.show_simple_prefs_with_level(42);
        assert!(ctrl.window_visible);
        assert_eq!(ctrl.window_level, 42);
        assert_eq!(
            ctrl.toolbar.selected_item_identifier.as_deref(),
            Some(VLC_INTF_SETTING_TOOLBAR_IDENTIFIER)
        );
        assert_eq!(ctrl.active_category, Some(SimplePrefsCategory::Interface));
        assert_eq!(ctrl.window_title, INTF_TITLE);
        assert_eq!(ctrl.interface_preferences_controller.reset_count, 1);
        assert_eq!(ctrl.hotkey_preferences_controller.reset_count, 1);
    }

    #[test]
    fn button_actions_save_cancel_and_show_all() {
        let mut ctrl = VLCSimplePrefsController::new();
        let mut host = DefaultSimplePrefsHost::default();
        ctrl.window_did_load();
        ctrl.show_simple_prefs_with_level(7);
        ctrl.subtitles_preferences_controller.font_panel_open = true;

        ctrl.button_action(SimplePrefsButton::Save, &mut host)
            .expect("save should succeed");
        assert!(!ctrl.window_visible);
        assert!(!ctrl.subtitles_preferences_controller.font_panel_open);
        assert_eq!(ctrl.subtitles_preferences_controller.font_panel_close_count, 1);
        assert_eq!(ctrl.audio_preferences_controller.save_count, 1);
        assert_eq!(host.fix_intf_settings_calls, 1);
        assert_eq!(host.save_config_calls, 1);
        assert_eq!(
            host.posted_notifications,
            vec![VLC_CONFIGURATION_CHANGED_NOTIFICATION.to_string()]
        );

        ctrl.show_simple_prefs();
        ctrl.subtitles_preferences_controller.font_panel_open = true;
        ctrl.button_action(SimplePrefsButton::Cancel, &mut host)
            .expect("cancel should succeed");
        assert!(!ctrl.window_visible);
        assert!(!ctrl.subtitles_preferences_controller.font_panel_open);

        ctrl.show_simple_prefs();
        ctrl.button_action(SimplePrefsButton::ShowAll, &mut host)
            .expect("show all should succeed");
        assert!(!ctrl.window_visible);
        assert_eq!(host.advanced_prefs_shown_levels, vec![7]);

        ctrl.button_action(SimplePrefsButton::Unknown, &mut host)
            .expect("unknown logs warning");
        assert_eq!(host.warnings.len(), 1);
    }

    #[test]
    fn reset_preferences_sheet_and_category_switching() {
        let mut ctrl = VLCSimplePrefsController::new();
        let mut host = DefaultSimplePrefsHost::default();

        let alert = ctrl.reset_preferences();
        assert_eq!(alert.style, AlertStyle::Informational);
        assert_eq!(alert.message_text, LABEL_RESET_PREFS_TITLE);
        assert_eq!(alert.buttons, vec![LABEL_CANCEL, LABEL_CONTINUE]);

        ctrl.complete_reset_preferences(AlertResponse::FirstButtonReturn, &mut host);
        assert_eq!(host.reset_preferences_calls, 0);

        ctrl.reset_preferences();
        ctrl.complete_reset_preferences(AlertResponse::SecondButtonReturn, &mut host);
        assert_eq!(host.reset_preferences_calls, 1);

        ctrl.select_toolbar_item(VLC_OSD_SETTING_TOOLBAR_IDENTIFIER, &host)
            .expect("OSD toolbar selection should succeed");
        assert_eq!(
            ctrl.active_category,
            Some(SimplePrefsCategory::SubtitlesOsd)
        );
        assert_eq!(ctrl.window_title, SUBPIC_TITLE);
        assert_eq!(
            ctrl.content_clip_constraints,
            vec!["|[view]|".to_string(), "V:|[view]|".to_string()]
        );
        assert!(VLCSimplePrefsController::update_right_to_left_settings(&host) == false);
    }
}
