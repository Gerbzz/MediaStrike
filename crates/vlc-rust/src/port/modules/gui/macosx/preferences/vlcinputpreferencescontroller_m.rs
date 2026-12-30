//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/preferences/VLCInputPreferencesController.m`.
//!
//! Copyright (C) 2008-2019 VLC authors and VideoLAN
//!
//! Upstream authors:
//! - Felix Paul Kühne
//! - David Fuhrmann
//! - Serhii Bykov
//!
//! Licensed under the GNU General Public License as published by the Free Software Foundation;
//! either version 2 of the License, or (at your option) any later version (GPL-2.0-or-later),
//! and compatible with MediaStrike's LGPL-2.1-or-later crate provenance.

use std::collections::HashMap;

use crate::prelude::*;

/// Config key for the recording output directory or filename.
pub const CFG_INPUT_RECORD_PATH: &str = "input-record-path";
/// Config key for VideoToolbox hardware-accelerated decoding.
pub const CFG_VIDEOTOOLBOX: &str = "videotoolbox";
/// Config key for fast seek mode.
pub const CFG_INPUT_FAST_SEEK: &str = "input-fast-seek";
/// Config key for AVI index repair behavior.
pub const CFG_AVI_INDEX: &str = "avi-index";
/// Config key for H.264 deblocking loop filter skipping.
pub const CFG_AVCODEC_SKIPLOOPFILTER: &str = "avcodec-skiploopfilter";
/// Config key for local file caching in milliseconds.
pub const CFG_FILE_CACHING: &str = "file-caching";
/// Config key for network stream caching in milliseconds.
pub const CFG_NETWORK_CACHING: &str = "network-caching";
/// Config key for optical disc caching in milliseconds.
pub const CFG_DISC_CACHING: &str = "disc-caching";
/// Config key for live capture caching in milliseconds.
pub const CFG_LIVE_CACHING: &str = "live-caching";

/// Cache level preset tag indicating custom per-module caching values.
pub const CACHE_LEVEL_CUSTOM: i64 = 0;
/// Cache level preset tag for lowest latency (100 ms base).
pub const CACHE_LEVEL_LOWEST_LATENCY: i64 = 100;
/// Cache level preset tag for low latency (200 ms base).
pub const CACHE_LEVEL_LOW_LATENCY: i64 = 200;
/// Cache level preset tag for normal latency (300 ms base).
pub const CACHE_LEVEL_NORMAL: i64 = 300;
/// Cache level preset tag for higher latency (500 ms base).
pub const CACHE_LEVEL_HIGHER_LATENCY: i64 = 500;
/// Cache level preset tag for highest latency (1000 ms base).
pub const CACHE_LEVEL_HIGHEST_LATENCY: i64 = 1000;

/// Ordered list of caching level presets `(tag_ms, display_title)` shown in `_cachelevelPopup`.
pub const CACHE_LEVEL_PRESETS: &[(i64, &str)] = &[
    (CACHE_LEVEL_CUSTOM, "Custom"),
    (CACHE_LEVEL_LOWEST_LATENCY, "Lowest Latency"),
    (CACHE_LEVEL_LOW_LATENCY, "Low Latency"),
    (CACHE_LEVEL_NORMAL, "Normal"),
    (CACHE_LEVEL_HIGHER_LATENCY, "Higher Latency"),
    (CACHE_LEVEL_HIGHEST_LATENCY, "Highest Latency"),
];

/// Network URL schemes exposed in the URL handler sheet.
pub const URL_HANDLER_PROTOCOLS: &[&str] = &[
    "ftp", "mms", "rtmp", "rtp", "rtsp", "sftp", "smb", "udp",
];

/// Icon dimensions (`16x16`) used for URL handler popup menu entries.
pub const URL_HANDLER_ICON_SIZE: (f64, f64) = (16.0, 16.0);

/// Computes the expected `network-caching` value in milliseconds for a given base cache level.
///
/// Mirrors the C macro expansion `i_cache * 10/3` in `VLCInputPreferencesController.m`,
/// where `*` and `/` share left-to-right precedence: `(level_ms * 10) / 3`.
pub const fn network_caching_for_level(level_ms: i64) -> i64 {
    (level_ms.saturating_mul(10)) / 3
}

/// Converts a millisecond caching preset tag into a `VlcTick`.
pub const fn cache_level_to_tick(level_ms: i64) -> VlcTick {
    vlc_tick_from_ms(level_ms)
}

/// Represents an application icon sized for popup menu rows.
#[derive(Debug, Clone, PartialEq)]
pub struct AppIcon {
    pub bundle_identifier: String,
    pub path: String,
    pub width: f64,
    pub height: f64,
}

/// Single entry inside an `NSPopUpButton` model.
#[derive(Debug, Clone, PartialEq)]
pub struct PopUpMenuItem {
    pub title: String,
    pub tag: i64,
    pub image: Option<AppIcon>,
}

/// State model for an `NSPopUpButton`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PopUpButtonState {
    pub items: Vec<PopUpMenuItem>,
    pub selected_index: Option<usize>,
}

impl PopUpButtonState {
    /// Removes all items and clears the selection.
    pub fn remove_all_items(&mut self) {
        self.items.clear();
        self.selected_index = None;
    }

    /// Appends an item with `title` and tag `0`, selecting it if it is the first item.
    pub fn add_item_with_title(&mut self, title: impl Into<String>) {
        self.add_item_with_title_and_tag(title, 0);
    }

    /// Appends an item with `title` and `tag`.
    pub fn add_item_with_title_and_tag(&mut self, title: impl Into<String>, tag: i64) {
        self.items.push(PopUpMenuItem {
            title: title.into(),
            tag,
            image: None,
        });
        if self.selected_index.is_none() {
            self.selected_index = Some(0);
        }
    }

    /// Attaches an icon to the most recently added menu item.
    pub fn set_last_item_image(&mut self, image: Option<AppIcon>) {
        if let Some(last) = self.items.last_mut() {
            last.image = image;
        }
    }

    /// Returns the currently selected item, if any.
    pub fn selected_item(&self) -> Option<&PopUpMenuItem> {
        self.selected_index.and_then(|idx| self.items.get(idx))
    }

    /// Returns the tag of the currently selected item, if any.
    pub fn selected_tag(&self) -> Option<i64> {
        self.selected_item().map(|item| item.tag)
    }

    /// Returns the title of the currently selected item, if any.
    pub fn selected_title(&self) -> Option<&str> {
        self.selected_item().map(|item| item.title.as_str())
    }

    /// Selects the first item whose `tag` equals `target_tag`.
    pub fn select_item_with_tag(&mut self, target_tag: i64) -> bool {
        if let Some(idx) = self.items.iter().position(|item| item.tag == target_tag) {
            self.selected_index = Some(idx);
            true
        } else {
            false
        }
    }

    /// Selects the first item whose `title` equals `target_title`.
    pub fn select_item_with_title(&mut self, target_title: &str) -> bool {
        if let Some(idx) = self.items.iter().position(|item| item.title == target_title) {
            self.selected_index = Some(idx);
            true
        } else {
            false
        }
    }

    /// Selects an item by index, or clears the selection when `index` is out of bounds or `None`.
    pub fn select_item_at_index(&mut self, index: Option<usize>) {
        self.selected_index = index.filter(|&i| i < self.items.len());
    }
}

/// State model for an `NSTextField` label or input box.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextFieldState {
    pub string_value: String,
    pub hidden: bool,
}

impl TextFieldState {
    pub fn set_string_value(&mut self, value: impl Into<String>) {
        self.string_value = value.into();
    }

    pub fn set_hidden(&mut self, hidden: bool) {
        self.hidden = hidden;
    }
}

/// State model for an `NSBox`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoxState {
    pub title: String,
}

/// State model for an `NSButton` (push button or checkbox).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ButtonState {
    pub title: String,
    pub tool_tip: String,
    pub state: bool,
}

/// Configuration for the `NSOpenPanel` used to choose the recording path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectFolderPanelConfig {
    pub can_choose_directories: bool,
    pub can_choose_files: bool,
    pub resolves_aliases: bool,
    pub allows_multiple_selection: bool,
    pub message: String,
    pub can_create_directories: bool,
    pub prompt: String,
}

/// Result returned by completing the recording folder/file selection modal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModalResponse {
    Ok(String),
    Cancel,
}

/// Identifies the control triggering `inputSettingChanged:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum InputSettingSender {
    CacheLevelPopup,
    RecordButton,
    RecordTextField,
    HardwareAccelerationCheckbox,
    FastSeekCheckbox,
    AviPopup,
    SkipLoopPopup,
    Other,
}

/// Identifies the button triggering `urlHandlerAction:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum UrlHandlerSender {
    OpenButton,
    SaveButton,
    CancelButton,
}

/// Abstraction over VLC configuration read/write operations (`config_GetInt`, `config_PutInt`, `config_PutPsz`).
pub trait VlcConfigBackend {
    fn get_int(&self, name: &str) -> i64;
    fn put_int(&mut self, name: &str, value: i64);
    fn get_psz(&self, name: &str) -> String;
    fn put_psz(&mut self, name: &str, value: &str);
    fn get_int_list(&self, name: &str) -> Vec<(i64, String)>;
    fn log_debug(&mut self, message: &str);
}

/// In-memory implementation of [`VlcConfigBackend`] backed by `VlcValue`.
#[derive(Debug, Clone, Default)]
pub struct InMemoryVlcConfig {
    pub values: HashMap<String, VlcValue>,
    pub int_lists: HashMap<String, Vec<(i64, String)>>,
    pub debug_logs: Vec<String>,
}

impl InMemoryVlcConfig {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an integer option list (mirroring `vlc_module_config` int list items).
    pub fn register_int_list(&mut self, name: impl Into<String>, items: Vec<(i64, String)>) {
        self.int_lists.insert(name.into(), items);
    }
}

impl VlcConfigBackend for InMemoryVlcConfig {
    fn get_int(&self, name: &str) -> i64 {
        match self.values.get(name) {
            Some(VlcValue::Int(v)) => *v,
            Some(VlcValue::Bool(b)) => i64::from(*b),
            _ => 0,
        }
    }

    fn put_int(&mut self, name: &str, value: i64) {
        self.values.insert(name.to_string(), VlcValue::Int(value));
    }

    fn get_psz(&self, name: &str) -> String {
        match self.values.get(name) {
            Some(VlcValue::String(s)) => s.clone(),
            _ => String::new(),
        }
    }

    fn put_psz(&mut self, name: &str, value: &str) {
        self.values
            .insert(name.to_string(), VlcValue::String(value.to_string()));
    }

    fn get_int_list(&self, name: &str) -> Vec<(i64, String)> {
        self.int_lists.get(name).cloned().unwrap_or_default()
    }

    fn log_debug(&mut self, message: &str) {
        self.debug_logs.push(message.to_string());
    }
}

/// Abstraction over macOS `NSWorkspace`, `NSBundle`, `NSFileManager`, and LaunchServices URL scheme APIs.
pub trait MacOsWorkspaceBackend {
    fn full_path_for_application(&self, app_name: &str) -> Option<String>;
    fn bundle_identifier_at_path(&self, app_path: &str) -> Option<String>;
    fn absolute_path_for_app_bundle_with_identifier(&self, bundle_id: &str) -> Option<String>;
    fn display_name_without_extension_at_path(&self, path: &str) -> Option<String>;
    fn all_handlers_for_url_scheme(&self, scheme: &str) -> Vec<String>;
    fn default_handler_for_url_scheme(&self, scheme: &str) -> Option<String>;
    fn set_default_handler_for_url_scheme(&mut self, scheme: &str, bundle_id: &str) -> VlcResult<()>;
}

/// Metadata for a registered macOS application bundle in [`InMemoryMacOsWorkspace`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppBundleRecord {
    pub app_name: String,
    pub display_name: String,
    pub bundle_identifier: String,
    pub bundle_path: String,
}

/// Deterministic in-memory implementation of [`MacOsWorkspaceBackend`].
#[derive(Debug, Clone, Default)]
pub struct InMemoryMacOsWorkspace {
    pub apps: Vec<AppBundleRecord>,
    pub scheme_handlers: HashMap<String, Vec<String>>,
    pub default_handlers: HashMap<String, String>,
}

impl InMemoryMacOsWorkspace {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_app(&mut self, record: AppBundleRecord) {
        self.apps.push(record);
    }

    pub fn register_scheme_handlers(
        &mut self,
        scheme: impl Into<String>,
        handlers: Vec<String>,
        default_handler: Option<String>,
    ) {
        let key = scheme.into();
        self.scheme_handlers.insert(key.clone(), handlers);
        if let Some(def) = default_handler {
            self.default_handlers.insert(key, def);
        }
    }
}

impl MacOsWorkspaceBackend for InMemoryMacOsWorkspace {
    fn full_path_for_application(&self, app_name: &str) -> Option<String> {
        self.apps
            .iter()
            .find(|a| a.app_name == app_name || a.display_name == app_name)
            .map(|a| a.bundle_path.clone())
    }

    fn bundle_identifier_at_path(&self, app_path: &str) -> Option<String> {
        self.apps
            .iter()
            .find(|a| a.bundle_path == app_path)
            .map(|a| a.bundle_identifier.clone())
    }

    fn absolute_path_for_app_bundle_with_identifier(&self, bundle_id: &str) -> Option<String> {
        self.apps
            .iter()
            .find(|a| a.bundle_identifier == bundle_id)
            .map(|a| a.bundle_path.clone())
    }

    fn display_name_without_extension_at_path(&self, path: &str) -> Option<String> {
        self.apps
            .iter()
            .find(|a| a.bundle_path == path)
            .map(|a| a.display_name.clone())
    }

    fn all_handlers_for_url_scheme(&self, scheme: &str) -> Vec<String> {
        self.scheme_handlers
            .get(scheme)
            .cloned()
            .unwrap_or_default()
    }

    fn default_handler_for_url_scheme(&self, scheme: &str) -> Option<String> {
        self.default_handlers.get(scheme).cloned()
    }

    fn set_default_handler_for_url_scheme(
        &mut self,
        scheme: &str,
        bundle_id: &str,
    ) -> VlcResult<()> {
        if bundle_id.is_empty() {
            return Err(VlcError::InvalidArg(format!(
                "empty bundle identifier for scheme {scheme}"
            )));
        }
        self.default_handlers
            .insert(scheme.to_string(), bundle_id.to_string());
        Ok(())
    }
}

/// Pure-Rust model and controller corresponding to `VLCInputPreferencesController`.
#[derive(Debug, Clone, Default)]
pub struct VLCInputPreferencesController {
    input_setting_changed: bool,
    select_folder_panel: Option<SelectFolderPanelConfig>,

    pub record_box: BoxState,
    pub record_text_field: TextFieldState,
    pub record_button: ButtonState,
    pub avi_popup: PopUpButtonState,
    pub avi_label: TextFieldState,
    pub cachelevel_popup: PopUpButtonState,
    pub cachelevel_label: TextFieldState,
    pub cachelevel_custom_label: TextFieldState,
    pub caching_box: BoxState,
    pub mux_box: BoxState,
    pub net_box: BoxState,
    pub hardware_acceleration_checkbox: ButtonState,
    pub skip_loop_label: TextFieldState,
    pub skip_loop_popup: PopUpButtonState,
    pub urlhandler_button: ButtonState,
    pub fast_seek_checkbox: ButtonState,

    pub urlhandler_window_open: bool,
    pub urlhandler_title_label: TextFieldState,
    pub urlhandler_subtitle_label: TextFieldState,
    pub urlhandler_save_button: ButtonState,
    pub urlhandler_cancel_button: ButtonState,
    pub urlhandler_ftp_popup: PopUpButtonState,
    pub urlhandler_mms_popup: PopUpButtonState,
    pub urlhandler_rtmp_popup: PopUpButtonState,
    pub urlhandler_rtp_popup: PopUpButtonState,
    pub urlhandler_rtsp_popup: PopUpButtonState,
    pub urlhandler_sftp_popup: PopUpButtonState,
    pub urlhandler_smb_popup: PopUpButtonState,
    pub urlhandler_udp_popup: PopUpButtonState,
}

impl VLCInputPreferencesController {
    /// Creates a new `VLCInputPreferencesController` with default control states.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns whether any input preference has been modified since the last reset or save.
    pub fn is_input_setting_changed(&self) -> bool {
        self.input_setting_changed
    }

    /// Returns the currently configured folder selection panel, if opened via `RecordButton`.
    pub fn select_folder_panel(&self) -> Option<&SelectFolderPanelConfig> {
        self.select_folder_panel.as_ref()
    }

    /// Initializes localized control titles, tooltips, and labels (`- (void)setupControls`).
    pub fn setup_controls(&mut self) {
        /* input */
        self.record_box.title = "Record directory or filename".to_string();
        self.record_button.title = "Browse...".to_string();
        self.record_button.tool_tip =
            "Directory or filename where the records will be stored".to_string();
        self.avi_label
            .set_string_value("Repair AVI Files");
        self.cachelevel_label
            .set_string_value("Default Caching Level");
        self.caching_box.title = "Caching".to_string();
        self.cachelevel_custom_label.set_string_value(
            "Use the complete preferences to configure custom caching values for each access module.",
        );
        self.mux_box.title = "Codecs / Muxers".to_string();
        self.net_box.title = "Network".to_string();
        self.hardware_acceleration_checkbox.title = "Enable hardware acceleration".to_string();
        self.skip_loop_label
            .set_string_value("Skip the loop filter for H.264 decoding");
        self.urlhandler_button.title =
            "Edit default application settings for network protocols".to_string();
        self.fast_seek_checkbox.title = "Fast seek".to_string();

        /* url handler */
        self.urlhandler_title_label
            .set_string_value("Open network streams using the following protocols");
        self.urlhandler_subtitle_label
            .set_string_value("Note that these are system-wide settings.");
        self.urlhandler_save_button.title = "Save".to_string();
        self.urlhandler_cancel_button.title = "Cancel".to_string();
    }

    /// Populates all controls from `config` and synchronizes the caching level popup (`- (void)resetControls`).
    pub fn reset_controls<C: VlcConfigBackend>(&mut self, config: &C) {
        self.record_text_field
            .set_string_value(config.get_psz(CFG_INPUT_RECORD_PATH));

        self.hardware_acceleration_checkbox.state = config.get_int(CFG_VIDEOTOOLBOX) != 0;
        self.fast_seek_checkbox.state = config.get_int(CFG_INPUT_FAST_SEEK) != 0;

        Self::setup_int_list_popup(&mut self.avi_popup, config, CFG_AVI_INDEX);
        Self::setup_int_list_popup(&mut self.skip_loop_popup, config, CFG_AVCODEC_SKIPLOOPFILTER);

        self.cachelevel_popup.remove_all_items();
        for &(tag, title) in CACHE_LEVEL_PRESETS {
            self.cachelevel_popup
                .add_item_with_title_and_tag(title, tag);
        }

        let i_cache = config.get_int(CFG_FILE_CACHING);
        let cache_equal = network_caching_for_level(i_cache) == config.get_int(CFG_NETWORK_CACHING)
            && i_cache == config.get_int(CFG_DISC_CACHING)
            && i_cache == config.get_int(CFG_LIVE_CACHING);

        if cache_equal {
            self.cachelevel_popup.select_item_with_tag(i_cache);
            self.cachelevel_custom_label.set_hidden(true);
        } else {
            self.cachelevel_popup.select_item_with_title("Custom");
            self.cachelevel_custom_label.set_hidden(false);
        }
    }

    /// Persists modified controls back to `config` (`- (void)saveChangedSettings`).
    pub fn save_changed_settings<C: VlcConfigBackend>(&mut self, config: &mut C) {
        if !self.input_setting_changed {
            return;
        }

        config.put_psz(CFG_INPUT_RECORD_PATH, &self.record_text_field.string_value);
        config.put_int(
            CFG_VIDEOTOOLBOX,
            i64::from(self.hardware_acceleration_checkbox.state),
        );
        config.put_int(
            CFG_INPUT_FAST_SEEK,
            i64::from(self.fast_seek_checkbox.state),
        );

        if let Some(tag) = self.avi_popup.selected_tag() {
            config.put_int(CFG_AVI_INDEX, tag);
        }
        if let Some(tag) = self.skip_loop_popup.selected_tag() {
            config.put_int(CFG_AVCODEC_SKIPLOOPFILTER, tag);
        }

        let cache_tag = self.cachelevel_popup.selected_tag().unwrap_or(0);
        if cache_tag == CACHE_LEVEL_CUSTOM {
            config.log_debug("Custom chosen, not adjusting cache values");
        } else {
            config.log_debug(&format!("Adjusting all cache values to: {cache_tag}"));
            config.put_int(CFG_FILE_CACHING, cache_tag);
            config.put_int(CFG_NETWORK_CACHING, network_caching_for_level(cache_tag));
            config.put_int(CFG_DISC_CACHING, cache_tag);
            config.put_int(CFG_LIVE_CACHING, cache_tag);
        }

        self.input_setting_changed = false;
    }

    /// Handles changes from input preference controls (`- (IBAction)inputSettingChanged:(id)sender`).
    pub fn input_setting_changed_action(&mut self, sender: InputSettingSender) {
        match sender {
            InputSettingSender::CacheLevelPopup => {
                let is_custom = self.cachelevel_popup.selected_title() == Some("Custom");
                self.cachelevel_custom_label.set_hidden(!is_custom);
                self.input_setting_changed = true;
            }
            InputSettingSender::RecordButton => {
                self.select_folder_panel = Some(SelectFolderPanelConfig {
                    can_choose_directories: true,
                    can_choose_files: true,
                    resolves_aliases: true,
                    allows_multiple_selection: false,
                    message: "Choose the directory or filename where the records will be stored."
                        .to_string(),
                    can_create_directories: true,
                    prompt: "Choose".to_string(),
                });
                // Returns early before setting `_inputSettingChanged = YES`;
                // the completion handler updates it only when `NSModalResponseOK` arrives.
            }
            InputSettingSender::RecordTextField
            | InputSettingSender::HardwareAccelerationCheckbox
            | InputSettingSender::FastSeekCheckbox
            | InputSettingSender::AviPopup
            | InputSettingSender::SkipLoopPopup
            | InputSettingSender::Other => {
                self.input_setting_changed = true;
            }
        }
    }

    /// Completes the folder/file open panel sheet launched by `RecordButton`.
    pub fn complete_record_panel(&mut self, response: ModalResponse) {
        if let ModalResponse::Ok(path) = response {
            self.record_text_field.set_string_value(path);
            self.input_setting_changed = true;
        }
        self.select_folder_panel = None;
    }

    /// Delegate hook invoked when text changes inside the record path field (`- (void)controlTextDidChange:`).
    pub fn control_text_did_change(&mut self) {
        self.input_setting_changed = true;
    }

    /// Resolves the bundle identifier for a macOS application name (`- (NSString *)bundleIdentifierForApplicationName:`).
    pub fn bundle_identifier_for_application_name<W: MacOsWorkspaceBackend>(
        &self,
        workspace: &W,
        app_name: &str,
    ) -> Option<String> {
        let app_path = workspace.full_path_for_application(app_name)?;
        workspace.bundle_identifier_at_path(&app_path)
    }

    /// Resolves the display name (without extension) for a bundle identifier (`- (NSString *)applicationNameForBundleIdentifier:`).
    pub fn application_name_for_bundle_identifier<W: MacOsWorkspaceBackend>(
        &self,
        workspace: &W,
        bundle_identifier: &str,
    ) -> Option<String> {
        let path = workspace.absolute_path_for_app_bundle_with_identifier(bundle_identifier)?;
        workspace.display_name_without_extension_at_path(&path)
    }

    /// Builds a 16x16 icon descriptor for a bundle identifier (`- (NSImage *)iconForBundleIdentifier:`).
    pub fn icon_for_bundle_identifier<W: MacOsWorkspaceBackend>(
        &self,
        workspace: &W,
        bundle_identifier: &str,
    ) -> Option<AppIcon> {
        let path = workspace.absolute_path_for_app_bundle_with_identifier(bundle_identifier)?;
        Some(AppIcon {
            bundle_identifier: bundle_identifier.to_string(),
            path,
            width: URL_HANDLER_ICON_SIZE.0,
            height: URL_HANDLER_ICON_SIZE.1,
        })
    }

    /// Handles opening, cancelling, or saving the URL protocol handler sheet (`- (IBAction)urlHandlerAction:`).
    pub fn url_handler_action<W: MacOsWorkspaceBackend>(
        &mut self,
        workspace: &mut W,
        sender: UrlHandlerSender,
    ) -> VlcResult<()> {
        match sender {
            UrlHandlerSender::OpenButton => {
                let mut ftp_popup = std::mem::take(&mut self.urlhandler_ftp_popup);
                let mut mms_popup = std::mem::take(&mut self.urlhandler_mms_popup);
                let mut rtmp_popup = std::mem::take(&mut self.urlhandler_rtmp_popup);
                let mut rtp_popup = std::mem::take(&mut self.urlhandler_rtp_popup);
                let mut rtsp_popup = std::mem::take(&mut self.urlhandler_rtsp_popup);
                let mut sftp_popup = std::mem::take(&mut self.urlhandler_sftp_popup);
                let mut smb_popup = std::mem::take(&mut self.urlhandler_smb_popup);
                let mut udp_popup = std::mem::take(&mut self.urlhandler_udp_popup);

                self.fill_url_handler_popup(workspace, "ftp", &mut ftp_popup);
                self.fill_url_handler_popup(workspace, "mms", &mut mms_popup);
                self.fill_url_handler_popup(workspace, "rtmp", &mut rtmp_popup);
                self.fill_url_handler_popup(workspace, "rtp", &mut rtp_popup);
                self.fill_url_handler_popup(workspace, "rtsp", &mut rtsp_popup);
                self.fill_url_handler_popup(workspace, "sftp", &mut sftp_popup);
                self.fill_url_handler_popup(workspace, "smb", &mut smb_popup);
                self.fill_url_handler_popup(workspace, "udp", &mut udp_popup);

                self.urlhandler_ftp_popup = ftp_popup;
                self.urlhandler_mms_popup = mms_popup;
                self.urlhandler_rtmp_popup = rtmp_popup;
                self.urlhandler_rtp_popup = rtp_popup;
                self.urlhandler_rtsp_popup = rtsp_popup;
                self.urlhandler_sftp_popup = sftp_popup;
                self.urlhandler_smb_popup = smb_popup;
                self.urlhandler_udp_popup = udp_popup;

                self.urlhandler_window_open = true;
            }
            UrlHandlerSender::CancelButton => {
                self.urlhandler_window_open = false;
            }
            UrlHandlerSender::SaveButton => {
                self.urlhandler_window_open = false;

                let scheme_titles: [(&str, Option<&str>); 9] = [
                    ("ftp", self.urlhandler_ftp_popup.selected_title()),
                    ("mms", self.urlhandler_mms_popup.selected_title()),
                    ("mmsh", self.urlhandler_mms_popup.selected_title()),
                    ("rtmp", self.urlhandler_rtmp_popup.selected_title()),
                    ("rtp", self.urlhandler_rtp_popup.selected_title()),
                    ("rtsp", self.urlhandler_rtsp_popup.selected_title()),
                    ("sftp", self.urlhandler_sftp_popup.selected_title()),
                    ("smb", self.urlhandler_smb_popup.selected_title()),
                    ("udp", self.urlhandler_udp_popup.selected_title()),
                ];

                for (scheme, selected_title) in scheme_titles {
                    if let Some(title) = selected_title {
                        if let Some(bundle_id) =
                            self.bundle_identifier_for_application_name(workspace, title)
                        {
                            workspace.set_default_handler_for_url_scheme(scheme, &bundle_id)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn setup_int_list_popup<C: VlcConfigBackend>(
        popup: &mut PopUpButtonState,
        config: &C,
        option_name: &str,
    ) {
        popup.remove_all_items();
        for (value, label) in config.get_int_list(option_name) {
            popup.add_item_with_title_and_tag(label, value);
        }
        let current = config.get_int(option_name);
        popup.select_item_with_tag(current);
    }

    fn fill_url_handler_popup<W: MacOsWorkspaceBackend>(
        &self,
        workspace: &W,
        protocol: &str,
        popup: &mut PopUpButtonState,
    ) {
        let handlers = workspace.all_handlers_for_url_scheme(protocol);
        let mut raw_handlers = Vec::with_capacity(handlers.len());
        popup.remove_all_items();

        for raw_handler in handlers {
            if let Some(handler_name) =
                self.application_name_for_bundle_identifier(workspace, &raw_handler)
            {
                if !handler_name.is_empty() {
                    popup.add_item_with_title(handler_name);
                    let icon = self.icon_for_bundle_identifier(workspace, &raw_handler);
                    popup.set_last_item_image(icon);
                    raw_handlers.push(raw_handler);
                }
            }
        }

        let default_handler = workspace.default_handler_for_url_scheme(protocol);
        let selected_idx = default_handler
            .as_deref()
            .and_then(|def| raw_handlers.iter().position(|raw| raw == def));
        popup.select_item_at_index(selected_idx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_config() -> InMemoryVlcConfig {
        let mut cfg = InMemoryVlcConfig::new();
        cfg.put_psz(CFG_INPUT_RECORD_PATH, "/Users/test/Movies");
        cfg.put_int(CFG_VIDEOTOOLBOX, 1);
        cfg.put_int(CFG_INPUT_FAST_SEEK, 0);
        cfg.register_int_list(
            CFG_AVI_INDEX,
            vec![
                (0, "Ask for action".to_string()),
                (1, "Always fix".to_string()),
                (2, "Never fix".to_string()),
            ],
        );
        cfg.put_int(CFG_AVI_INDEX, 1);
        cfg.register_int_list(
            CFG_AVCODEC_SKIPLOOPFILTER,
            vec![(0, "None".to_string()), (4, "All".to_string())],
        );
        cfg.put_int(CFG_AVCODEC_SKIPLOOPFILTER, 0);
        cfg.put_int(CFG_FILE_CACHING, 300);
        cfg.put_int(CFG_NETWORK_CACHING, 1000);
        cfg.put_int(CFG_DISC_CACHING, 300);
        cfg.put_int(CFG_LIVE_CACHING, 300);
        cfg
    }

    #[test]
    fn setup_and_reset_selects_matching_preset_and_custom_state() {
        let mut ctrl = VLCInputPreferencesController::new();
        ctrl.setup_controls();
        assert_eq!(ctrl.record_box.title, "Record directory or filename");
        assert_eq!(ctrl.urlhandler_save_button.title, "Save");

        let mut cfg = sample_config();
        ctrl.reset_controls(&cfg);
        assert_eq!(ctrl.record_text_field.string_value, "/Users/test/Movies");
        assert!(ctrl.hardware_acceleration_checkbox.state);
        assert!(!ctrl.fast_seek_checkbox.state);
        assert_eq!(ctrl.cachelevel_popup.selected_tag(), Some(CACHE_LEVEL_NORMAL));
        assert!(ctrl.cachelevel_custom_label.hidden);
        assert_eq!(cache_level_to_tick(CACHE_LEVEL_NORMAL), vlc_tick_from_ms(300));

        // Mismatched network caching switches selection to Custom and reveals notice.
        cfg.put_int(CFG_NETWORK_CACHING, 1500);
        ctrl.reset_controls(&cfg);
        assert_eq!(ctrl.cachelevel_popup.selected_title(), Some("Custom"));
        assert!(!ctrl.cachelevel_custom_label.hidden);
    }

    #[test]
    fn save_changed_settings_respects_dirty_flag_and_custom_preset() {
        let mut ctrl = VLCInputPreferencesController::new();
        let mut cfg = sample_config();
        ctrl.setup_controls();
        ctrl.reset_controls(&cfg);

        // No dirty flag -> saving is a no-op.
        ctrl.cachelevel_popup.select_item_with_tag(CACHE_LEVEL_HIGHEST_LATENCY);
        ctrl.save_changed_settings(&mut cfg);
        assert_eq!(cfg.get_int(CFG_FILE_CACHING), 300);

        // Select Highest Latency with dirty notification -> updates all 4 caches.
        ctrl.input_setting_changed_action(InputSettingSender::CacheLevelPopup);
        assert!(ctrl.cachelevel_custom_label.hidden);
        ctrl.save_changed_settings(&mut cfg);
        assert!(!ctrl.is_input_setting_changed());
        assert_eq!(cfg.get_int(CFG_FILE_CACHING), 1000);
        assert_eq!(cfg.get_int(CFG_NETWORK_CACHING), 3333);
        assert_eq!(cfg.get_int(CFG_DISC_CACHING), 1000);
        assert_eq!(cfg.get_int(CFG_LIVE_CACHING), 1000);

        // Choosing Custom preserves existing caching values in config.
        ctrl.cachelevel_popup.select_item_with_title("Custom");
        ctrl.input_setting_changed_action(InputSettingSender::CacheLevelPopup);
        assert!(!ctrl.cachelevel_custom_label.hidden);
        ctrl.save_changed_settings(&mut cfg);
        assert_eq!(cfg.get_int(CFG_FILE_CACHING), 1000);
        assert_eq!(cfg.get_int(CFG_NETWORK_CACHING), 3333);
    }

    #[test]
    fn record_panel_defers_dirty_flag_until_ok_modal_response() {
        let mut ctrl = VLCInputPreferencesController::new();
        ctrl.setup_controls();

        ctrl.input_setting_changed_action(InputSettingSender::RecordButton);
        assert!(!ctrl.is_input_setting_changed());
        let panel = ctrl.select_folder_panel().expect("panel should be prepared");
        assert!(panel.can_choose_directories);
        assert!(panel.can_choose_files);
        assert!(!panel.allows_multiple_selection);

        ctrl.complete_record_panel(ModalResponse::Cancel);
        assert!(!ctrl.is_input_setting_changed());
        assert!(ctrl.select_folder_panel().is_none());

        ctrl.input_setting_changed_action(InputSettingSender::RecordButton);
        ctrl.complete_record_panel(ModalResponse::Ok("/tmp/records".to_string()));
        assert!(ctrl.is_input_setting_changed());
        assert_eq!(ctrl.record_text_field.string_value, "/tmp/records");
    }

    #[test]
    fn url_handler_sheet_populates_and_saves_mms_and_mmsh() {
        let mut ctrl = VLCInputPreferencesController::new();
        let mut ws = InMemoryMacOsWorkspace::new();
        ws.register_app(AppBundleRecord {
            app_name: "VLC".to_string(),
            display_name: "VLC".to_string(),
            bundle_identifier: "org.videolan.vlc".to_string(),
            bundle_path: "/Applications/VLC.app".to_string(),
        });
        ws.register_app(AppBundleRecord {
            app_name: "OtherPlayer".to_string(),
            display_name: "OtherPlayer".to_string(),
            bundle_identifier: "com.example.player".to_string(),
            bundle_path: "/Applications/OtherPlayer.app".to_string(),
        });

        for &scheme in URL_HANDLER_PROTOCOLS {
            ws.register_scheme_handlers(
                scheme,
                vec![
                    "com.example.player".to_string(),
                    "org.videolan.vlc".to_string(),
                ],
                Some("com.example.player".to_string()),
            );
        }

        ctrl.url_handler_action(&mut ws, UrlHandlerSender::OpenButton)
            .expect("open url handler sheet");
        assert!(ctrl.urlhandler_window_open);
        assert_eq!(ctrl.urlhandler_mms_popup.selected_title(), Some("OtherPlayer"));
        assert_eq!(
            ctrl.urlhandler_mms_popup
                .selected_item()
                .and_then(|i| i.image.as_ref())
                .map(|img| (img.width, img.height)),
            Some(URL_HANDLER_ICON_SIZE)
        );

        ctrl.urlhandler_mms_popup.select_item_with_title("VLC");
        ctrl.url_handler_action(&mut ws, UrlHandlerSender::SaveButton)
            .expect("save url handlers");
        assert!(!ctrl.urlhandler_window_open);
        assert_eq!(
            ws.default_handler_for_url_scheme("mms").as_deref(),
            Some("org.videolan.vlc")
        );
        assert_eq!(
            ws.default_handler_for_url_scheme("mmsh").as_deref(),
            Some("org.videolan.vlc")
        );
        assert_eq!(
            ws.default_handler_for_url_scheme("ftp").as_deref(),
            Some("com.example.player")
        );
    }
}
