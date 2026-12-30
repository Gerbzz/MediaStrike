//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/preferences/VLCInputPreferencesController.h`.
//!
//! Upstream source: `modules/gui/macosx/preferences/VLCInputPreferencesController.h`
//! Copyright (C) 2008-2019 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne <fkuehne # videolan dot org>
//!          David Fuhrmann <dfuhrmann # videolan dot org>
//!          Serhii Bykov <esphynox@gmail.com>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later), compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later
//! provenance.

use std::collections::BTreeMap;

use crate::prelude::*;

/// VLC config key for the recording output directory or filename.
pub const OPT_INPUT_RECORD_PATH: &str = "input-record-path";
/// VLC config key for macOS VideoToolbox hardware acceleration.
pub const OPT_VIDEOTOOLBOX: &str = "videotoolbox";
/// VLC config key for fast seeking.
pub const OPT_INPUT_FAST_SEEK: &str = "input-fast-seek";
/// VLC config key for AVI index repair mode.
pub const OPT_AVI_INDEX: &str = "avi-index";
/// VLC config key for H.264 deblocking loop-filter skipping.
pub const OPT_AVCODEC_SKIPLOOPFILTER: &str = "avcodec-skiploopfilter";
/// VLC config key for local file caching duration (ms).
pub const OPT_FILE_CACHING: &str = "file-caching";
/// VLC config key for network stream caching duration (ms).
pub const OPT_NETWORK_CACHING: &str = "network-caching";
/// VLC config key for optical disc caching duration (ms).
pub const OPT_DISC_CACHING: &str = "disc-caching";
/// VLC config key for live capture caching duration (ms).
pub const OPT_LIVE_CACHING: &str = "live-caching";

/// Integer multiplier applied to `file-caching` for `network-caching` in upstream C (`10 / 3`).
pub const NETWORK_CACHING_FACTOR: i64 = 10 / 3;

/// Preset caching levels exposed in `cachelevelPopup`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum CacheLevel {
    Custom = 0,
    LowestLatency = 100,
    LowLatency = 200,
    #[default]
    Normal = 300,
    HigherLatency = 500,
    HighestLatency = 1000,
}

impl CacheLevel {
    /// All menu entries in the exact order populated by `resetControls`.
    pub const ALL: [Self; 6] = [
        Self::Custom,
        Self::LowestLatency,
        Self::LowLatency,
        Self::Normal,
        Self::HigherLatency,
        Self::HighestLatency,
    ];

    /// Returns the integer tag (`0`, `100`, `200`, `300`, `500`, `1000`).
    pub const fn tag(self) -> i64 {
        self as i64
    }

    /// Returns the display title used in `cachelevelPopup`.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Custom => "Custom",
            Self::LowestLatency => "Lowest Latency",
            Self::LowLatency => "Low Latency",
            Self::Normal => "Normal",
            Self::HigherLatency => "Higher Latency",
            Self::HighestLatency => "Highest Latency",
        }
    }

    /// Looks up a preset by its integer tag.
    pub const fn from_tag(tag: i64) -> Option<Self> {
        match tag {
            0 => Some(Self::Custom),
            100 => Some(Self::LowestLatency),
            200 => Some(Self::LowLatency),
            300 => Some(Self::Normal),
            500 => Some(Self::HigherLatency),
            1000 => Some(Self::HighestLatency),
            _ => None,
        }
    }
}

/// Network URL schemes configurable through the URL handler sheet.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum UrlScheme {
    Ftp,
    Mms,
    Rtmp,
    Rtp,
    Rtsp,
    Sftp,
    Smb,
    Udp,
}

impl UrlScheme {
    /// Ordered list of all 8 schemes shown in `urlhandlerWindow`.
    pub const ALL: [Self; 8] = [
        Self::Ftp,
        Self::Mms,
        Self::Rtmp,
        Self::Rtp,
        Self::Rtsp,
        Self::Sftp,
        Self::Smb,
        Self::Udp,
    ];

    /// Canonical lowercase URL scheme string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ftp => "ftp",
            Self::Mms => "mms",
            Self::Rtmp => "rtmp",
            Self::Rtp => "rtp",
            Self::Rtsp => "rtsp",
            Self::Sftp => "sftp",
            Self::Smb => "smb",
            Self::Udp => "udp",
        }
    }

    /// Parses a URL scheme string case-insensitively.
    pub fn parse(scheme: &str) -> Option<Self> {
        match scheme.trim().to_ascii_lowercase().as_str() {
            "ftp" => Some(Self::Ftp),
            "mms" => Some(Self::Mms),
            "rtmp" => Some(Self::Rtmp),
            "rtp" => Some(Self::Rtp),
            "rtsp" => Some(Self::Rtsp),
            "sftp" => Some(Self::Sftp),
            "smb" => Some(Self::Smb),
            "udp" => Some(Self::Udp),
            _ => None,
        }
    }
}

/// Pure-Rust representation of a Cocoa `NSView`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NsView {
    pub hidden: bool,
    pub tool_tip: String,
}

/// Pure-Rust representation of a Cocoa `NSBox`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NsBox {
    pub title: String,
    pub hidden: bool,
}

/// Pure-Rust representation of a Cocoa `NSTextField`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NsTextField {
    pub string_value: String,
    pub hidden: bool,
    pub editable: bool,
}

impl NsTextField {
    pub fn new(string_value: impl Into<String>, editable: bool) -> Self {
        Self {
            string_value: string_value.into(),
            hidden: false,
            editable,
        }
    }
}

/// Pure-Rust representation of a Cocoa `NSButton` (push button or checkbox).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NsButton {
    pub title: String,
    pub tool_tip: String,
    pub state: bool,
    pub enabled: bool,
}

impl NsButton {
    pub fn new() -> Self {
        Self {
            title: String::new(),
            tool_tip: String::new(),
            state: false,
            enabled: true,
        }
    }
}

/// Menu item inside a Cocoa `NSPopUpButton`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NsMenuItem {
    pub title: String,
    pub tag: i64,
    pub represented_id: String,
}

impl NsMenuItem {
    pub fn new(title: impl Into<String>, tag: i64) -> Self {
        Self {
            title: title.into(),
            tag,
            represented_id: String::new(),
        }
    }
}

/// Pure-Rust representation of a Cocoa `NSPopUpButton`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NsPopUpButton {
    pub items: Vec<NsMenuItem>,
    pub selected_index: Option<usize>,
}

impl NsPopUpButton {
    pub fn remove_all_items(&mut self) {
        self.items.clear();
        self.selected_index = None;
    }

    pub fn add_item(&mut self, item: NsMenuItem) {
        self.items.push(item);
        if self.selected_index.is_none() {
            self.selected_index = Some(0);
        }
    }

    pub fn selected_item(&self) -> Option<&NsMenuItem> {
        self.selected_index.and_then(|idx| self.items.get(idx))
    }

    pub fn select_item_with_tag(&mut self, tag: i64) -> bool {
        if let Some(idx) = self.items.iter().position(|item| item.tag == tag) {
            self.selected_index = Some(idx);
            true
        } else {
            false
        }
    }

    pub fn select_item_with_title(&mut self, title: &str) -> bool {
        if let Some(idx) = self.items.iter().position(|item| item.title == title) {
            self.selected_index = Some(idx);
            true
        } else {
            false
        }
    }

    pub fn select_item_at_index(&mut self, index: usize) -> bool {
        if index < self.items.len() {
            self.selected_index = Some(index);
            true
        } else {
            false
        }
    }
}

/// Pure-Rust representation of a Cocoa `NSWindow` sheet.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NsWindow {
    pub visible: bool,
    pub sheet_active: bool,
}

/// Identifier of a sender control passed to `urlHandlerAction:` or `inputSettingChanged:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputControlId {
    RecordTextField,
    RecordButton,
    AviPopup,
    CacheLevelPopup,
    HardwareAccelerationCheckbox,
    SkipLoopPopup,
    FastSeekCheckbox,
    UrlHandlerButton,
    UrlHandlerSaveButton,
    UrlHandlerCancelButton,
}

/// Port of `@protocol VLCSimplePreferencesPane <NSObject>`.
pub trait VLCSimplePreferencesPane {
    fn setup_controls(&mut self);
    fn reset_controls(&mut self);
    fn save_changed_settings(&mut self);
}

/// Port of the `NSTextFieldDelegate` callback used by `VLCInputPreferencesController`.
pub trait NSTextFieldDelegate {
    fn control_text_did_change(&mut self, control: InputControlId);
}

/// Registered application descriptor for a URL scheme handler.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UrlHandlerEntry {
    pub display_name: String,
    pub bundle_identifier: String,
}

impl UrlHandlerEntry {
    pub fn new(display_name: impl Into<String>, bundle_identifier: impl Into<String>) -> Self {
        Self {
            display_name: display_name.into(),
            bundle_identifier: bundle_identifier.into(),
        }
    }
}

/// Pure-Rust port of `@interface VLCInputPreferencesController : NSObject <VLCSimplePreferencesPane, NSTextFieldDelegate>`
/// declared in `modules/gui/macosx/preferences/VLCInputPreferencesController.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCInputPreferencesController {
    pub view: NsView,

    pub record_box: NsBox,
    pub record_text_field: NsTextField,
    pub record_button: NsButton,
    pub avi_popup: NsPopUpButton,
    pub avi_label: NsTextField,
    pub cachelevel_popup: NsPopUpButton,
    pub cachelevel_label: NsTextField,
    pub cachelevel_custom_label: NsTextField,
    pub caching_box: NsBox,
    pub mux_box: NsBox,
    pub net_box: NsBox,
    pub hardware_acceleration_checkbox: NsButton,
    pub skip_loop_label: NsTextField,
    pub skip_loop_popup: NsPopUpButton,
    pub urlhandler_button: NsButton,
    pub fast_seek_checkbox: NsButton,

    // URL handler popup window
    pub urlhandler_window: NsWindow,
    pub urlhandler_title_label: NsTextField,
    pub urlhandler_subtitle_label: NsTextField,
    pub urlhandler_save_button: NsButton,
    pub urlhandler_cancel_button: NsButton,
    pub urlhandler_ftp_popup: NsPopUpButton,
    pub urlhandler_mms_popup: NsPopUpButton,
    pub urlhandler_rtmp_popup: NsPopUpButton,
    pub urlhandler_rtp_popup: NsPopUpButton,
    pub urlhandler_rtsp_popup: NsPopUpButton,
    pub urlhandler_sftp_popup: NsPopUpButton,
    pub urlhandler_smb_popup: NsPopUpButton,
    pub urlhandler_udp_popup: NsPopUpButton,

    input_setting_changed: bool,
    config: BTreeMap<String, VlcValue>,
    available_url_handlers: BTreeMap<String, Vec<UrlHandlerEntry>>,
    default_url_handlers: BTreeMap<String, String>,
}

impl Default for VLCInputPreferencesController {
    fn default() -> Self {
        let mut config = BTreeMap::new();
        config.insert(OPT_INPUT_RECORD_PATH.to_string(), VlcValue::String(String::new()));
        config.insert(OPT_VIDEOTOOLBOX.to_string(), VlcValue::Bool(true));
        config.insert(OPT_INPUT_FAST_SEEK.to_string(), VlcValue::Bool(false));
        config.insert(OPT_AVI_INDEX.to_string(), VlcValue::Int(0));
        config.insert(OPT_AVCODEC_SKIPLOOPFILTER.to_string(), VlcValue::Int(0));
        config.insert(OPT_FILE_CACHING.to_string(), VlcValue::Int(CacheLevel::Normal.tag()));
        config.insert(
            OPT_NETWORK_CACHING.to_string(),
            VlcValue::Int(CacheLevel::Normal.tag() * NETWORK_CACHING_FACTOR),
        );
        config.insert(OPT_DISC_CACHING.to_string(), VlcValue::Int(CacheLevel::Normal.tag()));
        config.insert(OPT_LIVE_CACHING.to_string(), VlcValue::Int(CacheLevel::Normal.tag()));

        let mut controller = Self {
            view: NsView::default(),
            record_box: NsBox::default(),
            record_text_field: NsTextField::new("", true),
            record_button: NsButton::new(),
            avi_popup: NsPopUpButton::default(),
            avi_label: NsTextField::default(),
            cachelevel_popup: NsPopUpButton::default(),
            cachelevel_label: NsTextField::default(),
            cachelevel_custom_label: NsTextField::default(),
            caching_box: NsBox::default(),
            mux_box: NsBox::default(),
            net_box: NsBox::default(),
            hardware_acceleration_checkbox: NsButton::new(),
            skip_loop_label: NsTextField::default(),
            skip_loop_popup: NsPopUpButton::default(),
            urlhandler_button: NsButton::new(),
            fast_seek_checkbox: NsButton::new(),
            urlhandler_window: NsWindow::default(),
            urlhandler_title_label: NsTextField::default(),
            urlhandler_subtitle_label: NsTextField::default(),
            urlhandler_save_button: NsButton::new(),
            urlhandler_cancel_button: NsButton::new(),
            urlhandler_ftp_popup: NsPopUpButton::default(),
            urlhandler_mms_popup: NsPopUpButton::default(),
            urlhandler_rtmp_popup: NsPopUpButton::default(),
            urlhandler_rtp_popup: NsPopUpButton::default(),
            urlhandler_rtsp_popup: NsPopUpButton::default(),
            urlhandler_sftp_popup: NsPopUpButton::default(),
            urlhandler_smb_popup: NsPopUpButton::default(),
            urlhandler_udp_popup: NsPopUpButton::default(),
            input_setting_changed: false,
            config,
            available_url_handlers: BTreeMap::new(),
            default_url_handlers: BTreeMap::new(),
        };
        controller.setup_controls();
        controller.reset_controls();
        controller
    }
}

impl VLCInputPreferencesController {
    /// Creates a new initialized `VLCInputPreferencesController`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns whether any input preference has been modified since the last save or reset.
    pub fn has_unsaved_changes(&self) -> bool {
        self.input_setting_changed
    }

    /// Reads a configuration entry from the controller's backing preference store.
    pub fn config_value(&self, key: &str) -> Option<&VlcValue> {
        self.config.get(key)
    }

    /// Sets a configuration entry in the controller's backing preference store.
    pub fn set_config_value(&mut self, key: impl Into<String>, value: VlcValue) {
        self.config.insert(key.into(), value);
    }

    /// Updates the recording path text field and marks preferences dirty.
    pub fn set_record_path(&mut self, path: impl Into<String>) {
        self.record_text_field.string_value = path.into();
        self.input_setting_changed = true;
    }

    /// Registers available applications and optional default bundle ID for a URL scheme.
    pub fn register_url_handlers(
        &mut self,
        scheme: UrlScheme,
        handlers: Vec<UrlHandlerEntry>,
        default_bundle_id: Option<&str>,
    ) {
        let key = scheme.as_str().to_string();
        self.available_url_handlers.insert(key.clone(), handlers);
        if let Some(bundle_id) = default_bundle_id {
            self.default_url_handlers.insert(key, bundle_id.to_string());
        }
    }

    /// Returns the configured default bundle identifier for `scheme` (including `"mmsh"`).
    pub fn default_url_handler(&self, scheme: &str) -> Option<&str> {
        self.default_url_handlers
            .get(&scheme.to_ascii_lowercase())
            .map(String::as_str)
    }

    /// Port of `- (IBAction)urlHandlerAction:(id)sender;`.
    pub fn url_handler_action(&mut self, sender: InputControlId) -> VlcResult<()> {
        match sender {
            InputControlId::UrlHandlerButton => {
                for scheme in UrlScheme::ALL {
                    self.populate_url_handler_popup(scheme);
                }
                self.urlhandler_window.visible = true;
                self.urlhandler_window.sheet_active = true;
                Ok(())
            }
            InputControlId::UrlHandlerSaveButton => {
                self.urlhandler_window.visible = false;
                self.urlhandler_window.sheet_active = false;
                for scheme in UrlScheme::ALL {
                    let selected_bundle = self
                        .url_handler_popup(scheme)
                        .selected_item()
                        .map(|item| item.represented_id.clone())
                        .filter(|id| !id.is_empty());
                    if let Some(bundle_id) = selected_bundle {
                        self.default_url_handlers
                            .insert(scheme.as_str().to_string(), bundle_id.clone());
                        if scheme == UrlScheme::Mms {
                            self.default_url_handlers.insert("mmsh".to_string(), bundle_id);
                        }
                    }
                }
                Ok(())
            }
            InputControlId::UrlHandlerCancelButton => {
                self.urlhandler_window.visible = false;
                self.urlhandler_window.sheet_active = false;
                Ok(())
            }
            _ => Err(VlcError::InvalidArg(
                "url_handler_action expects a URL handler button sender".to_string(),
            )),
        }
    }

    /// Port of `- (IBAction)inputSettingChanged:(id)sender;`.
    pub fn input_setting_changed(&mut self, sender: InputControlId) -> VlcResult<()> {
        match sender {
            InputControlId::CacheLevelPopup => {
                let is_custom = self
                    .cachelevel_popup
                    .selected_item()
                    .is_some_and(|item| item.title == "Custom");
                self.cachelevel_custom_label.hidden = !is_custom;
                self.input_setting_changed = true;
                Ok(())
            }
            InputControlId::RecordButton => Ok(()),
            InputControlId::RecordTextField
            | InputControlId::AviPopup
            | InputControlId::HardwareAccelerationCheckbox
            | InputControlId::SkipLoopPopup
            | InputControlId::FastSeekCheckbox => {
                self.input_setting_changed = true;
                Ok(())
            }
            InputControlId::UrlHandlerButton
            | InputControlId::UrlHandlerSaveButton
            | InputControlId::UrlHandlerCancelButton => Err(VlcError::InvalidArg(
                "URL handler buttons must be routed to url_handler_action".to_string(),
            )),
        }
    }

    fn config_int(&self, key: &str) -> i64 {
        match self.config.get(key) {
            Some(VlcValue::Int(v)) => *v,
            Some(VlcValue::Bool(b)) => i64::from(*b),
            _ => 0,
        }
    }

    fn config_bool(&self, key: &str) -> bool {
        match self.config.get(key) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(v)) => *v != 0,
            _ => false,
        }
    }

    fn config_string(&self, key: &str) -> String {
        match self.config.get(key) {
            Some(VlcValue::String(s)) => s.clone(),
            _ => String::new(),
        }
    }

    fn populate_url_handler_popup(&mut self, scheme: UrlScheme) {
        let key = scheme.as_str();
        let handlers = self
            .available_url_handlers
            .get(key)
            .cloned()
            .unwrap_or_default();
        let default_bundle = self.default_url_handlers.get(key).cloned();

        let popup = self.url_handler_popup_mut(scheme);
        popup.remove_all_items();

        let mut default_idx = None;
        for entry in handlers {
            if entry.display_name.is_empty() {
                continue;
            }
            let idx = popup.items.len();
            if default_bundle.as_deref() == Some(entry.bundle_identifier.as_str()) {
                default_idx = Some(idx);
            }
            popup.add_item(NsMenuItem {
                title: entry.display_name,
                tag: idx as i64,
                represented_id: entry.bundle_identifier,
            });
        }
        if let Some(idx) = default_idx {
            popup.select_item_at_index(idx);
        }
    }

    fn url_handler_popup(&self, scheme: UrlScheme) -> &NsPopUpButton {
        match scheme {
            UrlScheme::Ftp => &self.urlhandler_ftp_popup,
            UrlScheme::Mms => &self.urlhandler_mms_popup,
            UrlScheme::Rtmp => &self.urlhandler_rtmp_popup,
            UrlScheme::Rtp => &self.urlhandler_rtp_popup,
            UrlScheme::Rtsp => &self.urlhandler_rtsp_popup,
            UrlScheme::Sftp => &self.urlhandler_sftp_popup,
            UrlScheme::Smb => &self.urlhandler_smb_popup,
            UrlScheme::Udp => &self.urlhandler_udp_popup,
        }
    }

    fn url_handler_popup_mut(&mut self, scheme: UrlScheme) -> &mut NsPopUpButton {
        match scheme {
            UrlScheme::Ftp => &mut self.urlhandler_ftp_popup,
            UrlScheme::Mms => &mut self.urlhandler_mms_popup,
            UrlScheme::Rtmp => &mut self.urlhandler_rtmp_popup,
            UrlScheme::Rtp => &mut self.urlhandler_rtp_popup,
            UrlScheme::Rtsp => &mut self.urlhandler_rtsp_popup,
            UrlScheme::Sftp => &mut self.urlhandler_sftp_popup,
            UrlScheme::Smb => &mut self.urlhandler_smb_popup,
            UrlScheme::Udp => &mut self.urlhandler_udp_popup,
        }
    }
}

impl VLCSimplePreferencesPane for VLCInputPreferencesController {
    fn setup_controls(&mut self) {
        self.record_box.title = "Record directory or filename".to_string();
        self.record_button.title = "Browse...".to_string();
        self.record_button.tool_tip =
            "Directory or filename where the records will be stored".to_string();
        self.avi_label.string_value = "Repair AVI Files".to_string();
        self.cachelevel_label.string_value = "Default Caching Level".to_string();
        self.caching_box.title = "Caching".to_string();
        self.cachelevel_custom_label.string_value =
            "Use the complete preferences to configure custom caching values for each access module."
                .to_string();
        self.mux_box.title = "Codecs / Muxers".to_string();
        self.net_box.title = "Network".to_string();
        self.hardware_acceleration_checkbox.title = "Enable hardware acceleration".to_string();
        self.skip_loop_label.string_value = "Skip the loop filter for H.264 decoding".to_string();
        self.urlhandler_button.title =
            "Edit default application settings for network protocols".to_string();
        self.fast_seek_checkbox.title = "Fast seek".to_string();

        self.urlhandler_title_label.string_value =
            "Open network streams using the following protocols".to_string();
        self.urlhandler_subtitle_label.string_value =
            "Note that these are system-wide settings.".to_string();
        self.urlhandler_save_button.title = "Save".to_string();
        self.urlhandler_cancel_button.title = "Cancel".to_string();
    }

    fn reset_controls(&mut self) {
        self.record_text_field.string_value = self.config_string(OPT_INPUT_RECORD_PATH);
        self.hardware_acceleration_checkbox.state = self.config_bool(OPT_VIDEOTOOLBOX);
        self.fast_seek_checkbox.state = self.config_bool(OPT_INPUT_FAST_SEEK);

        let avi_index = self.config_int(OPT_AVI_INDEX);
        self.avi_popup.remove_all_items();
        self.avi_popup.add_item(NsMenuItem::new("Ask", 0));
        self.avi_popup.add_item(NsMenuItem::new("Always fix", 1));
        self.avi_popup.add_item(NsMenuItem::new("Never fix", 2));
        if !self.avi_popup.select_item_with_tag(avi_index) {
            self.avi_popup.select_item_at_index(0);
        }

        let skip_loop = self.config_int(OPT_AVCODEC_SKIPLOOPFILTER);
        self.skip_loop_popup.remove_all_items();
        self.skip_loop_popup.add_item(NsMenuItem::new("None", 0));
        self.skip_loop_popup.add_item(NsMenuItem::new("Non-ref", 1));
        self.skip_loop_popup.add_item(NsMenuItem::new("Bidir", 2));
        self.skip_loop_popup.add_item(NsMenuItem::new("Non-key", 3));
        self.skip_loop_popup.add_item(NsMenuItem::new("All", 4));
        if !self.skip_loop_popup.select_item_with_tag(skip_loop) {
            self.skip_loop_popup.select_item_at_index(0);
        }

        self.cachelevel_popup.remove_all_items();
        for level in CacheLevel::ALL {
            self.cachelevel_popup
                .add_item(NsMenuItem::new(level.title(), level.tag()));
        }

        let file_cache = self.config_int(OPT_FILE_CACHING);
        let cache_equal = (file_cache * NETWORK_CACHING_FACTOR)
            == self.config_int(OPT_NETWORK_CACHING)
            && file_cache == self.config_int(OPT_DISC_CACHING)
            && file_cache == self.config_int(OPT_LIVE_CACHING);

        if cache_equal && self.cachelevel_popup.select_item_with_tag(file_cache) {
            self.cachelevel_custom_label.hidden = true;
        } else {
            self.cachelevel_popup
                .select_item_with_title(CacheLevel::Custom.title());
            self.cachelevel_custom_label.hidden = false;
        }

        self.input_setting_changed = false;
    }

    fn save_changed_settings(&mut self) {
        if !self.input_setting_changed {
            return;
        }

        let record_path = self.record_text_field.string_value.clone();
        self.config
            .insert(OPT_INPUT_RECORD_PATH.to_string(), VlcValue::String(record_path));
        self.config.insert(
            OPT_VIDEOTOOLBOX.to_string(),
            VlcValue::Bool(self.hardware_acceleration_checkbox.state),
        );
        self.config.insert(
            OPT_INPUT_FAST_SEEK.to_string(),
            VlcValue::Bool(self.fast_seek_checkbox.state),
        );

        if let Some(avi_item) = self.avi_popup.selected_item() {
            self.config
                .insert(OPT_AVI_INDEX.to_string(), VlcValue::Int(avi_item.tag));
        }
        if let Some(skip_item) = self.skip_loop_popup.selected_item() {
            self.config.insert(
                OPT_AVCODEC_SKIPLOOPFILTER.to_string(),
                VlcValue::Int(skip_item.tag),
            );
        }

        let cache_tag = self
            .cachelevel_popup
            .selected_item()
            .map_or(0, |item| item.tag);
        if cache_tag != 0 {
            self.config
                .insert(OPT_FILE_CACHING.to_string(), VlcValue::Int(cache_tag));
            self.config.insert(
                OPT_NETWORK_CACHING.to_string(),
                VlcValue::Int(cache_tag * NETWORK_CACHING_FACTOR),
            );
            self.config
                .insert(OPT_DISC_CACHING.to_string(), VlcValue::Int(cache_tag));
            self.config
                .insert(OPT_LIVE_CACHING.to_string(), VlcValue::Int(cache_tag));
        }

        self.input_setting_changed = false;
    }
}

impl NSTextFieldDelegate for VLCInputPreferencesController {
    fn control_text_did_change(&mut self, _control: InputControlId) {
        self.input_setting_changed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_and_reset_controls_populate_labels_and_normal_cache() {
        let ctrl = VLCInputPreferencesController::new();
        assert_eq!(ctrl.record_box.title, "Record directory or filename");
        assert_eq!(ctrl.urlhandler_save_button.title, "Save");
        assert_eq!(
            ctrl.cachelevel_popup.selected_item().map(|i| i.tag),
            Some(CacheLevel::Normal.tag())
        );
        assert!(ctrl.cachelevel_custom_label.hidden);
        assert!(!ctrl.has_unsaved_changes());
    }

    #[test]
    fn custom_cache_detection_and_saving_behavior() {
        let mut ctrl = VLCInputPreferencesController::new();
        ctrl.set_config_value(OPT_NETWORK_CACHING, VlcValue::Int(1234));
        ctrl.reset_controls();

        assert_eq!(
            ctrl.cachelevel_popup.selected_item().map(|i| i.title.as_str()),
            Some("Custom")
        );
        assert!(!ctrl.cachelevel_custom_label.hidden);

        // Selecting a preset updates all four cache keys when saved.
        assert!(ctrl.cachelevel_popup.select_item_with_tag(CacheLevel::LowLatency.tag()));
        ctrl.input_setting_changed(InputControlId::CacheLevelPopup)
            .expect("cache popup change succeeds");
        assert!(ctrl.cachelevel_custom_label.hidden);
        assert!(ctrl.has_unsaved_changes());

        ctrl.save_changed_settings();
        assert!(!ctrl.has_unsaved_changes());
        assert_eq!(ctrl.config_value(OPT_FILE_CACHING), Some(&VlcValue::Int(200)));
        assert_eq!(
            ctrl.config_value(OPT_NETWORK_CACHING),
            Some(&VlcValue::Int(200 * NETWORK_CACHING_FACTOR))
        );
        assert_eq!(ctrl.config_value(OPT_DISC_CACHING), Some(&VlcValue::Int(200)));
        assert_eq!(ctrl.config_value(OPT_LIVE_CACHING), Some(&VlcValue::Int(200)));
    }

    #[test]
    fn text_field_delegate_and_record_path_save() {
        let mut ctrl = VLCInputPreferencesController::new();
        ctrl.record_text_field.string_value = "/tmp/vlc-recordings".to_string();
        ctrl.control_text_did_change(InputControlId::RecordTextField);
        assert!(ctrl.has_unsaved_changes());

        ctrl.hardware_acceleration_checkbox.state = false;
        ctrl.fast_seek_checkbox.state = true;
        ctrl.save_changed_settings();

        assert_eq!(
            ctrl.config_value(OPT_INPUT_RECORD_PATH),
            Some(&VlcValue::String("/tmp/vlc-recordings".to_string()))
        );
        assert_eq!(ctrl.config_value(OPT_VIDEOTOOLBOX), Some(&VlcValue::Bool(false)));
        assert_eq!(ctrl.config_value(OPT_INPUT_FAST_SEEK), Some(&VlcValue::Bool(true)));
    }

    #[test]
    fn url_handler_sheet_populates_and_saves_mms_and_mmsh() {
        let mut ctrl = VLCInputPreferencesController::new();
        ctrl.register_url_handlers(
            UrlScheme::Mms,
            vec![
                UrlHandlerEntry::new("QuickTime Player", "com.apple.QuickTimePlayerX"),
                UrlHandlerEntry::new("VLC", "org.videolan.vlc"),
            ],
            Some("com.apple.QuickTimePlayerX"),
        );

        ctrl.url_handler_action(InputControlId::UrlHandlerButton)
            .expect("open url handler sheet");
        assert!(ctrl.urlhandler_window.visible);
        assert!(ctrl.urlhandler_window.sheet_active);
        assert_eq!(
            ctrl.urlhandler_mms_popup
                .selected_item()
                .map(|i| i.represented_id.as_str()),
            Some("com.apple.QuickTimePlayerX")
        );

        assert!(ctrl.urlhandler_mms_popup.select_item_with_title("VLC"));
        ctrl.url_handler_action(InputControlId::UrlHandlerSaveButton)
            .expect("save url handler sheet");

        assert!(!ctrl.urlhandler_window.visible);
        assert_eq!(ctrl.default_url_handler("mms"), Some("org.videolan.vlc"));
        assert_eq!(ctrl.default_url_handler("mmsh"), Some("org.videolan.vlc"));
    }
}
