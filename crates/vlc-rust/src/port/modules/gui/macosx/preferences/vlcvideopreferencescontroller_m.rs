//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/preferences/VLCVideoPreferencesController.m`
//! (with interface outlets from `VLCVideoPreferencesController.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/preferences/VLCVideoPreferencesController.m`
//! - Copyright (C) 2008-2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, David Fuhrmann, Serhii Bykov
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (crate license: LGPL-2.1-or-later)

use std::collections::HashMap;

#[allow(unused_imports)]
use crate::prelude::*;

/// `NSUserDefaults` key controlling classic video player layout (`VLCMainVideoViewController.m`).
pub const VLC_USE_CLASSIC_VIDEO_PLAYER_LAYOUT_KEY: &str = "VLCUseClassicVideoPlayerLayoutKey";

/// Upstream VLC configuration keys managed by `VLCVideoPreferencesController`.
pub const CFG_MACOSX_NATIVE_FULLSCREEN_MODE: &str = "macosx-nativefullscreenmode";
pub const CFG_EMBEDDED_VIDEO: &str = "embedded-video";
pub const CFG_VIDEO: &str = "video";
pub const CFG_FULLSCREEN: &str = "fullscreen";
pub const CFG_VIDEO_ON_TOP: &str = "video-on-top";
pub const CFG_MACOSX_BLACK: &str = "macosx-black";
pub const CFG_VIDEO_DECO: &str = "video-deco";
pub const CFG_MACOSX_PAUSE_MINIMIZED: &str = "macosx-pause-minimized";
pub const CFG_MACOSX_VIDEO_AUTORESIZE: &str = "macosx-video-autoresize";
pub const CFG_MACOSX_VDEV: &str = "macosx-vdev";
pub const CFG_SNAPSHOT_PATH: &str = "snapshot-path";
pub const CFG_SNAPSHOT_PREFIX: &str = "snapshot-prefix";
pub const CFG_SNAPSHOT_SEQUENTIAL: &str = "snapshot-sequential";
pub const CFG_SNAPSHOT_FORMAT: &str = "snapshot-format";
pub const CFG_DEINTERLACE: &str = "deinterlace";
pub const CFG_DEINTERLACE_MODE: &str = "deinterlace-mode";

/// Upstream localized control strings set in `-[VLCVideoPreferencesController setupControls]`.
pub const LABEL_ENABLE_VIDEO: &str = "Enable video";
pub const LABEL_DISPLAY_BOX: &str = "Display";
pub const LABEL_EMBEDDED_VIDEO: &str = "Show video within the main window";
pub const LABEL_PAUSE_WHEN_MINIMIZED: &str = "Pause the video playback when minimized";
pub const LABEL_RESIZE_TO_NATIVE_SIZE: &str = "Resize interface to the native video size";
pub const LABEL_ON_TOP: &str = "Float on Top";
pub const LABEL_VIDEO_DECO: &str = "Window decorations";

pub const LABEL_FULLSCREEN_BOX: &str = "Fullscreen settings";
pub const LABEL_START_IN_FULLSCREEN: &str = "Start in fullscreen";
pub const LABEL_BLACK_SCREEN: &str = "Black screens in Fullscreen mode";
pub const LABEL_NATIVE_FULLSCREEN: &str = "Use the native fullscreen mode";
pub const LABEL_DEVICE: &str = "Fullscreen Video Device";

pub const LABEL_SNAP_BOX: &str = "Video snapshots";
pub const LABEL_SNAP_FOLDER_BUTTON: &str = "Browse...";
pub const LABEL_SNAP_FOLDER: &str = "Folder";
pub const LABEL_SNAP_FORMAT: &str = "Format";
pub const LABEL_SNAP_PREFIX: &str = "Prefix";
pub const LABEL_SNAP_SEQNUM: &str = "Sequential numbering";
pub const LABEL_DEINTERLACE: &str = "Deinterlace";
pub const LABEL_DEINTERLACE_MODE: &str = "Deinterlace mode";
pub const LABEL_VIDEO_BOX: &str = "Video";

/// Upstream localized strings used in `resetControls`, `enableLionFullscreenMode:`, and `videoSettingChanged:`.
pub const LABEL_DEFAULT_DEVICE: &str = "Default";
pub const LABEL_SCREEN: &str = "Screen";
pub const TOOLTIP_NATIVE_FULLSCREEN_RESTRICTION: &str =
    "This setting cannot be changed because the native fullscreen mode is enabled.";
pub const PANEL_CHOOSE_FOLDER_MESSAGE: &str =
    "Choose the folder to save your video snapshots to.";
pub const PANEL_CHOOSE_FOLDER_PROMPT: &str = "Choose";

/// Control on/off state mirroring AppKit's `NSControlStateValue`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ControlState {
    #[default]
    Off = 0,
    On = 1,
}

impl ControlState {
    /// Creates a `ControlState` from a boolean (`false` -> `Off`, `true` -> `On`).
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

/// Pure-Rust representation of an `NSBox` container.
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
    pub tool_tip: Option<String>,
}

impl Default for CheckboxControl {
    fn default() -> Self {
        Self {
            title: String::new(),
            state: ControlState::Off,
            enabled: true,
            tool_tip: None,
        }
    }
}

/// Pure-Rust representation of an `NSButton` push button control.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ButtonControl {
    pub title: String,
    pub enabled: bool,
}

impl Default for ButtonControl {
    fn default() -> Self {
        Self {
            title: String::new(),
            enabled: true,
        }
    }
}

/// Pure-Rust representation of a static label `NSTextField`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LabelControl {
    pub string_value: String,
}

/// Pure-Rust representation of an editable `NSTextField`.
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

/// Single item in an `NSPopUpButton` menu (`NSMenuItem`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PopUpItem {
    pub title: String,
    pub tag: i64,
    pub value: Option<String>,
}

impl PopUpItem {
    pub fn with_tag(title: impl Into<String>, tag: i64) -> Self {
        Self {
            title: title.into(),
            tag,
            value: None,
        }
    }

    pub fn with_value(title: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            tag: 0,
            value: Some(value.into()),
        }
    }
}

/// Pure-Rust representation of an `NSPopUpButton`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PopUpControl {
    pub items: Vec<PopUpItem>,
    pub selected_index: Option<usize>,
    pub enabled: bool,
    pub tool_tip: Option<String>,
}

impl Default for PopUpControl {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            selected_index: None,
            enabled: true,
            tool_tip: None,
        }
    }
}

impl PopUpControl {
    /// Removes all menu items and clears the selection.
    pub fn remove_all_items(&mut self) {
        self.items.clear();
        self.selected_index = None;
    }

    /// Appends a menu item with the given title and integer tag.
    pub fn add_item_with_tag(&mut self, title: impl Into<String>, tag: i64) {
        self.items.push(PopUpItem::with_tag(title, tag));
        if self.selected_index.is_none() {
            self.selected_index = Some(0);
        }
    }

    /// Appends a menu item with the given title and string value (`representedObject`).
    pub fn add_item_with_value(&mut self, title: impl Into<String>, value: impl Into<String>) {
        self.items.push(PopUpItem::with_value(title, value));
        if self.selected_index.is_none() {
            self.selected_index = Some(0);
        }
    }

    /// Selects the item at `index` if it is in bounds.
    pub fn select_item_at_index(&mut self, index: usize) -> bool {
        if index < self.items.len() {
            self.selected_index = Some(index);
            true
        } else {
            false
        }
    }

    /// Selects the first item whose `tag` equals `target`.
    pub fn select_item_with_tag(&mut self, target: i64) -> bool {
        if let Some(pos) = self.items.iter().position(|item| item.tag == target) {
            self.selected_index = Some(pos);
            true
        } else {
            false
        }
    }

    /// Selects the first item whose `value` matches `target`.
    pub fn select_item_with_value(&mut self, target: &str) -> bool {
        if let Some(pos) = self
            .items
            .iter()
            .position(|item| item.value.as_deref() == Some(target))
        {
            self.selected_index = Some(pos);
            true
        } else {
            false
        }
    }

    /// Returns the tag of the currently selected item, if any.
    pub fn selected_tag(&self) -> Option<i64> {
        self.selected_index
            .and_then(|idx| self.items.get(idx))
            .map(|item| item.tag)
    }

    /// Returns the string value of the currently selected item, if any.
    pub fn selected_value(&self) -> Option<&str> {
        self.selected_index
            .and_then(|idx| self.items.get(idx))
            .and_then(|item| item.value.as_deref())
    }
}

/// Screen descriptor mirroring `NSScreen` + `NSScreen+VLCAdditions` (`frame.size` and `displayID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ScreenInfo {
    pub width: i32,
    pub height: i32,
    pub display_id: u32,
}

impl ScreenInfo {
    pub const fn new(width: i32, height: i32, display_id: u32) -> Self {
        Self {
            width,
            height,
            display_id,
        }
    }
}

/// Configuration of the macOS `NSOpenPanel` presented when browsing for a snapshot folder.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FolderSelectionPanel {
    pub can_choose_directories: bool,
    pub can_choose_files: bool,
    pub resolves_aliases: bool,
    pub allows_multiple_selection: bool,
    pub message: String,
    pub can_create_directories: bool,
    pub prompt: String,
}

impl Default for FolderSelectionPanel {
    fn default() -> Self {
        Self {
            can_choose_directories: true,
            can_choose_files: false,
            resolves_aliases: true,
            allows_multiple_selection: false,
            message: PANEL_CHOOSE_FOLDER_MESSAGE.to_string(),
            can_create_directories: true,
            prompt: PANEL_CHOOSE_FOLDER_PROMPT.to_string(),
        }
    }
}

/// Modal response from presenting `FolderSelectionPanel`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum FolderPanelResponse {
    /// Mirrors `NSModalResponseOK` with the selected directory path.
    Ok(String),
    /// Mirrors `NSModalResponseCancel`.
    Cancel,
}

/// Descriptor for a VLC string-list config option (`config_GetPszChoices`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct StringListOption {
    /// `(value, display_title)` pairs.
    pub choices: Vec<(String, String)>,
    pub value: Option<String>,
}

/// Descriptor for a VLC int-list config option (`config_GetIntChoices`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct IntListOption {
    /// `(value, display_title)` pairs.
    pub choices: Vec<(i64, String)>,
    pub value: i64,
}

/// Identifies the UI control that triggered `video_setting_changed`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoControlSender {
    EnableCheckbox,
    EmbeddedCheckbox,
    PauseWhenMinimizedCheckbox,
    OnTopCheckbox,
    VideoDecoCheckbox,
    ResizeToNativeSizeCheckbox,
    UseClassicLayoutCheckbox,
    StartInFullscreenCheckbox,
    BlackScreenCheckbox,
    NativeFullscreenCheckbox,
    DevicePopup,
    DeinterlacePopup,
    DeinterlaceModePopup,
    SnapFolderButton,
    SnapFolderTextField,
    SnapFormatPopup,
    SnapPrefixTextField,
    SnapSeqnumCheckbox,
    Other,
}

/// Lifecycle contract matching Objective-C `@protocol VLCSimplePreferencesPane`.
pub trait VlcSimplePreferencesPane {
    fn setup_controls(&mut self);
    fn reset_controls(&mut self, backend: &dyn VideoPreferencesBackend);
    fn save_changed_settings(&mut self, backend: &mut dyn VideoPreferencesBackend);
}

/// Abstraction over VLC config, `NSUserDefaults`, `NSScreen`, and `NSOpenPanel`
/// used by `VLCVideoPreferencesController`.
pub trait VideoPreferencesBackend {
    /// Mirrors `config_GetInt(name)`.
    fn config_get_int(&self, name: &str) -> i64;
    /// Mirrors `config_PutInt(name, val)`.
    fn config_put_int(&mut self, name: &str, value: i64);
    /// Mirrors `config_GetPsz(name)`.
    fn config_get_psz(&self, name: &str) -> Option<String>;
    /// Mirrors `config_PutPsz(name, val)`.
    fn config_put_psz(&mut self, name: &str, value: &str);
    /// Mirrors `config_GetPszChoices(name, ...)` + current value for `VLCPreferencesControlHelper`.
    fn config_get_string_list(&self, name: &str) -> StringListOption;
    /// Mirrors `config_GetIntChoices(name, ...)` + current value for `VLCPreferencesControlHelper`.
    fn config_get_int_list(&self, name: &str) -> IntListOption;

    /// Mirrors `[[NSUserDefaults standardUserDefaults] boolForKey:key]`.
    fn user_defaults_bool(&self, key: &str) -> bool;
    /// Mirrors `[[NSUserDefaults standardUserDefaults] setBool:val forKey:key]`.
    fn set_user_defaults_bool(&mut self, key: &str, value: bool);

    /// Mirrors `[NSScreen screens]` with `frame` and `displayID`.
    fn screens(&self) -> Vec<ScreenInfo>;

    /// Presents `_selectFolderPanel` as a sheet modal and returns the user's choice.
    fn present_folder_panel(&self, panel: &FolderSelectionPanel) -> FolderPanelResponse;
}

/// In-memory `VideoPreferencesBackend` suitable for standalone use and deterministic unit testing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InMemoryVideoPreferencesBackend {
    pub ints: HashMap<String, i64>,
    pub strings: HashMap<String, String>,
    pub string_lists: HashMap<String, StringListOption>,
    pub int_lists: HashMap<String, IntListOption>,
    pub user_defaults_bools: HashMap<String, bool>,
    pub available_screens: Vec<ScreenInfo>,
    pub folder_panel_response: Option<String>,
}

impl InMemoryVideoPreferencesBackend {
    pub fn new() -> Self {
        Self::default()
    }
}

impl VideoPreferencesBackend for InMemoryVideoPreferencesBackend {
    fn config_get_int(&self, name: &str) -> i64 {
        self.ints.get(name).copied().unwrap_or(0)
    }

    fn config_put_int(&mut self, name: &str, value: i64) {
        self.ints.insert(name.to_string(), value);
        if let Some(list) = self.int_lists.get_mut(name) {
            list.value = value;
        }
    }

    fn config_get_psz(&self, name: &str) -> Option<String> {
        self.strings.get(name).cloned()
    }

    fn config_put_psz(&mut self, name: &str, value: &str) {
        self.strings.insert(name.to_string(), value.to_string());
        if let Some(list) = self.string_lists.get_mut(name) {
            list.value = Some(value.to_string());
        }
    }

    fn config_get_string_list(&self, name: &str) -> StringListOption {
        self.string_lists.get(name).cloned().unwrap_or_default()
    }

    fn config_get_int_list(&self, name: &str) -> IntListOption {
        self.int_lists.get(name).cloned().unwrap_or_default()
    }

    fn user_defaults_bool(&self, key: &str) -> bool {
        self.user_defaults_bools.get(key).copied().unwrap_or(false)
    }

    fn set_user_defaults_bool(&mut self, key: &str, value: bool) {
        self.user_defaults_bools.insert(key.to_string(), value);
    }

    fn screens(&self) -> Vec<ScreenInfo> {
        self.available_screens.clone()
    }

    fn present_folder_panel(&self, _panel: &FolderSelectionPanel) -> FolderPanelResponse {
        match &self.folder_panel_response {
            Some(path) => FolderPanelResponse::Ok(path.clone()),
            None => FolderPanelResponse::Cancel,
        }
    }
}

/// Pure-Rust port of `VLCVideoPreferencesController`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcVideoPreferencesController {
    // Enable checkbox
    pub enable_checkbox: CheckboxControl,

    // Video pane - display box
    pub display_box: BoxControl,
    pub embedded_checkbox: CheckboxControl,
    pub pause_when_minimized_checkbox: CheckboxControl,
    pub on_top_checkbox: CheckboxControl,
    pub videodeco_checkbox: CheckboxControl,
    pub resize_to_native_size_checkbox: CheckboxControl,
    pub use_classic_layout_checkbox: CheckboxControl,

    // Video pane - fullscreen box
    pub fullscreen_box: BoxControl,
    pub start_in_fullscreen_checkbox: CheckboxControl,
    pub black_screen_checkbox: CheckboxControl,
    pub native_fullscreen_checkbox: CheckboxControl,
    pub device_label: LabelControl,
    pub device_popup: PopUpControl,

    // Video pane - video box
    pub video_box: BoxControl,
    pub deinterlace_label: LabelControl,
    pub deinterlace_popup: PopUpControl,
    pub deinterlace_mode_label: LabelControl,
    pub deinterlace_mode_popup: PopUpControl,

    // Video pane - snapshot box
    pub snap_box: BoxControl,
    pub snap_folder_button: ButtonControl,
    pub snap_folder_text_field: TextFieldControl,
    pub snap_folder_label: LabelControl,
    pub snap_format_popup: PopUpControl,
    pub snap_format_label: LabelControl,
    pub snap_prefix_text_field: TextFieldControl,
    pub snap_prefix_label: LabelControl,
    pub snap_seqnum_checkbox: CheckboxControl,

    // Private ivars from VLCVideoPreferencesController.m
    video_setting_changed: bool,
    select_folder_panel: Option<FolderSelectionPanel>,
}

impl VlcVideoPreferencesController {
    /// Creates a new controller with default uninitialized controls.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns whether any video preference has been modified since the last save.
    pub fn is_video_setting_changed(&self) -> bool {
        self.video_setting_changed
    }

    /// Returns the most recently configured folder selection panel, if any.
    pub fn last_folder_panel(&self) -> Option<&FolderSelectionPanel> {
        self.select_folder_panel.as_ref()
    }

    /// Mirrors `-[VLCVideoPreferencesController setupControls]`.
    pub fn setup_controls(&mut self) {
        self.enable_checkbox.title = LABEL_ENABLE_VIDEO.to_string();
        self.display_box.title = LABEL_DISPLAY_BOX.to_string();
        self.embedded_checkbox.title = LABEL_EMBEDDED_VIDEO.to_string();
        self.pause_when_minimized_checkbox.title = LABEL_PAUSE_WHEN_MINIMIZED.to_string();
        self.resize_to_native_size_checkbox.title = LABEL_RESIZE_TO_NATIVE_SIZE.to_string();
        self.on_top_checkbox.title = LABEL_ON_TOP.to_string();
        self.videodeco_checkbox.title = LABEL_VIDEO_DECO.to_string();

        self.fullscreen_box.title = LABEL_FULLSCREEN_BOX.to_string();
        self.start_in_fullscreen_checkbox.title = LABEL_START_IN_FULLSCREEN.to_string();
        self.black_screen_checkbox.title = LABEL_BLACK_SCREEN.to_string();
        self.native_fullscreen_checkbox.title = LABEL_NATIVE_FULLSCREEN.to_string();
        self.device_label.string_value = LABEL_DEVICE.to_string();

        self.snap_box.title = LABEL_SNAP_BOX.to_string();
        self.snap_folder_button.title = LABEL_SNAP_FOLDER_BUTTON.to_string();
        self.snap_folder_label.string_value = LABEL_SNAP_FOLDER.to_string();
        self.snap_format_label.string_value = LABEL_SNAP_FORMAT.to_string();
        self.snap_prefix_label.string_value = LABEL_SNAP_PREFIX.to_string();
        self.snap_seqnum_checkbox.title = LABEL_SNAP_SEQNUM.to_string();
        self.deinterlace_label.string_value = LABEL_DEINTERLACE.to_string();
        self.deinterlace_mode_label.string_value = LABEL_DEINTERLACE_MODE.to_string();
        self.video_box.title = LABEL_VIDEO_BOX.to_string();
    }

    /// Mirrors `-[VLCVideoPreferencesController resetControls]`.
    pub fn reset_controls(&mut self, backend: &dyn VideoPreferencesBackend) {
        Self::setup_checkbox_for_bool(&mut self.native_fullscreen_checkbox, CFG_MACOSX_NATIVE_FULLSCREEN_MODE, backend);
        Self::setup_checkbox_for_bool(&mut self.embedded_checkbox, CFG_EMBEDDED_VIDEO, backend);

        Self::setup_checkbox_for_bool(&mut self.enable_checkbox, CFG_VIDEO, backend);
        Self::setup_checkbox_for_bool(&mut self.start_in_fullscreen_checkbox, CFG_FULLSCREEN, backend);
        Self::setup_checkbox_for_bool(&mut self.on_top_checkbox, CFG_VIDEO_ON_TOP, backend);
        Self::setup_checkbox_for_bool(&mut self.black_screen_checkbox, CFG_MACOSX_BLACK, backend);
        Self::setup_checkbox_for_bool(&mut self.videodeco_checkbox, CFG_VIDEO_DECO, backend);
        Self::setup_checkbox_for_bool(&mut self.pause_when_minimized_checkbox, CFG_MACOSX_PAUSE_MINIMIZED, backend);
        Self::setup_checkbox_for_bool(&mut self.resize_to_native_size_checkbox, CFG_MACOSX_VIDEO_AUTORESIZE, backend);

        self.use_classic_layout_checkbox.state = ControlState::from_bool(
            backend.user_defaults_bool(VLC_USE_CLASSIC_VIDEO_PLAYER_LAYOUT_KEY),
        );

        self.device_popup.remove_all_items();
        self.device_popup.add_item_with_tag(LABEL_DEFAULT_DEVICE, 0);
        for (i, screen) in backend.screens().into_iter().enumerate() {
            let title = format!(
                "{} {} ({}x{})",
                LABEL_SCREEN,
                i + 1,
                screen.width,
                screen.height
            );
            // Upstream casts displayID to `(int)` when setting NSMenuItem tag.
            self.device_popup
                .add_item_with_tag(title, (screen.display_id as i32) as i64);
        }
        self.device_popup.select_item_at_index(0);
        self.device_popup
            .select_item_with_tag(backend.config_get_int(CFG_MACOSX_VDEV));

        Self::setup_field_for_option(&mut self.snap_folder_text_field, CFG_SNAPSHOT_PATH, backend);
        Self::setup_field_for_option(&mut self.snap_prefix_text_field, CFG_SNAPSHOT_PREFIX, backend);
        Self::setup_checkbox_for_bool(&mut self.snap_seqnum_checkbox, CFG_SNAPSHOT_SEQUENTIAL, backend);
        Self::setup_popup_for_string_list(&mut self.snap_format_popup, CFG_SNAPSHOT_FORMAT, backend);
        Self::setup_popup_for_int_list(&mut self.deinterlace_popup, CFG_DEINTERLACE, backend);
        Self::setup_popup_for_string_list(&mut self.deinterlace_mode_popup, CFG_DEINTERLACE_MODE, backend);

        // Set Lion / native fullscreen mode restrictions.
        let native_fs = self.native_fullscreen_checkbox.state.is_on();
        self.enable_lion_fullscreen_mode(native_fs, backend);
    }

    /// Mirrors `-[VLCVideoPreferencesController saveChangedSettings]`.
    pub fn save_changed_settings(&mut self, backend: &mut dyn VideoPreferencesBackend) {
        if !self.video_setting_changed {
            return;
        }

        backend.config_put_int(CFG_VIDEO, self.enable_checkbox.state.as_int());
        backend.config_put_int(CFG_FULLSCREEN, self.start_in_fullscreen_checkbox.state.as_int());
        backend.config_put_int(CFG_VIDEO_DECO, self.videodeco_checkbox.state.as_int());
        backend.config_put_int(CFG_VIDEO_ON_TOP, self.on_top_checkbox.state.as_int());
        backend.config_put_int(CFG_MACOSX_BLACK, self.black_screen_checkbox.state.as_int());

        backend.config_put_int(
            CFG_MACOSX_PAUSE_MINIMIZED,
            self.pause_when_minimized_checkbox.state.as_int(),
        );
        backend.config_put_int(
            CFG_MACOSX_VIDEO_AUTORESIZE,
            self.resize_to_native_size_checkbox.state.as_int(),
        );

        backend.set_user_defaults_bool(
            VLC_USE_CLASSIC_VIDEO_PLAYER_LAYOUT_KEY,
            self.use_classic_layout_checkbox.state == ControlState::On,
        );

        backend.config_put_int(CFG_EMBEDDED_VIDEO, self.embedded_checkbox.state.as_int());
        backend.config_put_int(
            CFG_MACOSX_NATIVE_FULLSCREEN_MODE,
            self.native_fullscreen_checkbox.state.as_int(),
        );
        backend.config_put_int(
            CFG_MACOSX_VDEV,
            self.device_popup.selected_tag().unwrap_or(0),
        );

        backend.config_put_psz(CFG_SNAPSHOT_PATH, &self.snap_folder_text_field.string_value);
        backend.config_put_psz(
            CFG_SNAPSHOT_PREFIX,
            &self.snap_prefix_text_field.string_value,
        );
        backend.config_put_int(
            CFG_SNAPSHOT_SEQUENTIAL,
            self.snap_seqnum_checkbox.state.as_int(),
        );
        Self::save_string_list(&self.snap_format_popup, CFG_SNAPSHOT_FORMAT, backend);
        Self::save_int_list(&self.deinterlace_popup, CFG_DEINTERLACE, backend);
        Self::save_string_list(&self.deinterlace_mode_popup, CFG_DEINTERLACE_MODE, backend);

        self.video_setting_changed = false;
    }

    /// Mirrors `-[VLCVideoPreferencesController enableLionFullscreenMode:]`.
    /// Disables video settings that do not work in Lion native fullscreen mode.
    pub fn enable_lion_fullscreen_mode(
        &mut self,
        enabled: bool,
        backend: &dyn VideoPreferencesBackend,
    ) {
        self.videodeco_checkbox.enabled = !enabled;
        self.black_screen_checkbox.enabled = !enabled;
        self.device_popup.enabled = !enabled;

        if enabled {
            self.videodeco_checkbox.state = ControlState::On;
            self.black_screen_checkbox.state = ControlState::Off;

            let tip = Some(TOOLTIP_NATIVE_FULLSCREEN_RESTRICTION.to_string());
            self.videodeco_checkbox.tool_tip = tip.clone();
            self.black_screen_checkbox.tool_tip = tip.clone();
            self.device_popup.tool_tip = tip;
        } else {
            Self::setup_checkbox_for_bool(&mut self.videodeco_checkbox, CFG_VIDEO_DECO, backend);
            Self::setup_checkbox_for_bool(&mut self.black_screen_checkbox, CFG_MACOSX_BLACK, backend);

            self.device_popup.tool_tip = Some(String::new());
        }
    }

    /// Mirrors `-[VLCVideoPreferencesController videoSettingChanged:]`.
    pub fn video_setting_changed(
        &mut self,
        sender: VideoControlSender,
        backend: &dyn VideoPreferencesBackend,
    ) {
        match sender {
            VideoControlSender::NativeFullscreenCheckbox => {
                let state = self.native_fullscreen_checkbox.state.is_on();
                self.enable_lion_fullscreen_mode(state, backend);
            }
            VideoControlSender::SnapFolderButton => {
                let panel = FolderSelectionPanel::default();
                let response = backend.present_folder_panel(&panel);
                self.select_folder_panel = Some(panel);
                if let FolderPanelResponse::Ok(path) = response {
                    self.snap_folder_text_field.string_value = path;
                }
            }
            _ => {}
        }

        self.video_setting_changed = true;
    }

    /// Mirrors `-[VLCVideoPreferencesController controlTextDidChange:]`.
    pub fn control_text_did_change(&mut self) {
        self.video_setting_changed = true;
    }

    fn setup_checkbox_for_bool(
        checkbox: &mut CheckboxControl,
        option: &str,
        backend: &dyn VideoPreferencesBackend,
    ) {
        checkbox.state = ControlState::from_int(backend.config_get_int(option));
    }

    fn setup_field_for_option(
        field: &mut TextFieldControl,
        option: &str,
        backend: &dyn VideoPreferencesBackend,
    ) {
        field.string_value = backend.config_get_psz(option).unwrap_or_default();
    }

    fn setup_popup_for_string_list(
        popup: &mut PopUpControl,
        option: &str,
        backend: &dyn VideoPreferencesBackend,
    ) {
        let desc = backend.config_get_string_list(option);
        popup.remove_all_items();
        for (value, title) in desc.choices {
            popup.add_item_with_value(title, value);
        }
        if let Some(current) = desc.value.as_deref() {
            popup.select_item_with_value(current);
        }
    }

    fn setup_popup_for_int_list(
        popup: &mut PopUpControl,
        option: &str,
        backend: &dyn VideoPreferencesBackend,
    ) {
        let desc = backend.config_get_int_list(option);
        popup.remove_all_items();
        for (value, title) in desc.choices {
            popup.add_item_with_tag(title, value);
        }
        popup.select_item_with_tag(desc.value);
    }

    fn save_string_list(
        popup: &PopUpControl,
        option: &str,
        backend: &mut dyn VideoPreferencesBackend,
    ) {
        let val = popup.selected_value().unwrap_or("");
        backend.config_put_psz(option, val);
    }

    fn save_int_list(
        popup: &PopUpControl,
        option: &str,
        backend: &mut dyn VideoPreferencesBackend,
    ) {
        let val = popup.selected_tag().unwrap_or(0);
        backend.config_put_int(option, val);
    }
}

impl VlcSimplePreferencesPane for VlcVideoPreferencesController {
    fn setup_controls(&mut self) {
        self.setup_controls();
    }

    fn reset_controls(&mut self, backend: &dyn VideoPreferencesBackend) {
        self.reset_controls(backend);
    }

    fn save_changed_settings(&mut self, backend: &mut dyn VideoPreferencesBackend) {
        self.save_changed_settings(backend);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_backend() -> InMemoryVideoPreferencesBackend {
        let mut backend = InMemoryVideoPreferencesBackend::new();
        backend.ints.insert(CFG_VIDEO.to_string(), 1);
        backend.ints.insert(CFG_EMBEDDED_VIDEO.to_string(), 1);
        backend.ints.insert(CFG_FULLSCREEN.to_string(), 0);
        backend.ints.insert(CFG_VIDEO_ON_TOP.to_string(), 0);
        backend.ints.insert(CFG_MACOSX_BLACK.to_string(), 1);
        backend.ints.insert(CFG_VIDEO_DECO.to_string(), 0);
        backend.ints.insert(CFG_MACOSX_PAUSE_MINIMIZED.to_string(), 1);
        backend.ints.insert(CFG_MACOSX_VIDEO_AUTORESIZE.to_string(), 1);
        backend.ints.insert(CFG_MACOSX_NATIVE_FULLSCREEN_MODE.to_string(), 0);
        backend.ints.insert(CFG_MACOSX_VDEV.to_string(), 202);
        backend.ints.insert(CFG_SNAPSHOT_SEQUENTIAL.to_string(), 1);

        backend
            .strings
            .insert(CFG_SNAPSHOT_PATH.to_string(), "/tmp/snaps".to_string());
        backend
            .strings
            .insert(CFG_SNAPSHOT_PREFIX.to_string(), "vlcsnap-".to_string());

        backend.string_lists.insert(
            CFG_SNAPSHOT_FORMAT.to_string(),
            StringListOption {
                choices: vec![
                    ("png".to_string(), "png".to_string()),
                    ("jpg".to_string(), "jpg".to_string()),
                    ("tiff".to_string(), "tiff".to_string()),
                ],
                value: Some("jpg".to_string()),
            },
        );
        backend.int_lists.insert(
            CFG_DEINTERLACE.to_string(),
            IntListOption {
                choices: vec![
                    (0, "Off".to_string()),
                    (-1, "Automatic".to_string()),
                    (1, "On".to_string()),
                ],
                value: -1,
            },
        );
        backend.string_lists.insert(
            CFG_DEINTERLACE_MODE.to_string(),
            StringListOption {
                choices: vec![
                    ("auto".to_string(), "Auto".to_string()),
                    ("yadif".to_string(), "Yadif".to_string()),
                ],
                value: Some("yadif".to_string()),
            },
        );
        backend
            .user_defaults_bools
            .insert(VLC_USE_CLASSIC_VIDEO_PLAYER_LAYOUT_KEY.to_string(), true);

        backend.available_screens = vec![
            ScreenInfo::new(1920, 1080, 101),
            ScreenInfo::new(2560, 1440, 202),
        ];
        backend.folder_panel_response = Some("/Users/test/Pictures".to_string());
        backend
    }

    #[test]
    fn setup_and_reset_controls_populate_labels_screens_and_options() {
        let backend = make_backend();
        let mut ctrl = VlcVideoPreferencesController::new();
        ctrl.setup_controls();
        assert_eq!(ctrl.enable_checkbox.title, "Enable video");
        assert_eq!(ctrl.snap_folder_button.title, "Browse...");
        assert_eq!(ctrl.video_box.title, "Video");

        ctrl.reset_controls(&backend);
        assert_eq!(ctrl.enable_checkbox.state, ControlState::On);
        assert_eq!(ctrl.videodeco_checkbox.state, ControlState::Off);
        assert_eq!(ctrl.black_screen_checkbox.state, ControlState::On);
        assert_eq!(ctrl.use_classic_layout_checkbox.state, ControlState::On);

        assert_eq!(ctrl.device_popup.items.len(), 3);
        assert_eq!(ctrl.device_popup.items[0].title, "Default");
        assert_eq!(ctrl.device_popup.items[1].title, "Screen 1 (1920x1080)");
        assert_eq!(ctrl.device_popup.items[2].title, "Screen 2 (2560x1440)");
        assert_eq!(ctrl.device_popup.selected_tag(), Some(202));

        assert_eq!(ctrl.snap_format_popup.selected_value(), Some("jpg"));
        assert_eq!(ctrl.deinterlace_popup.selected_tag(), Some(-1));
        assert_eq!(ctrl.deinterlace_mode_popup.selected_value(), Some("yadif"));
        assert!(ctrl.videodeco_checkbox.enabled);
        assert!(ctrl.black_screen_checkbox.enabled);
        assert!(ctrl.device_popup.enabled);
    }

    #[test]
    fn lion_fullscreen_mode_restricts_and_restores_controls() {
        let backend = make_backend();
        let mut ctrl = VlcVideoPreferencesController::new();
        ctrl.reset_controls(&backend);

        ctrl.native_fullscreen_checkbox.state = ControlState::On;
        ctrl.video_setting_changed(VideoControlSender::NativeFullscreenCheckbox, &backend);

        assert!(ctrl.is_video_setting_changed());
        assert!(!ctrl.videodeco_checkbox.enabled);
        assert!(!ctrl.black_screen_checkbox.enabled);
        assert!(!ctrl.device_popup.enabled);
        assert_eq!(ctrl.videodeco_checkbox.state, ControlState::On);
        assert_eq!(ctrl.black_screen_checkbox.state, ControlState::Off);
        assert_eq!(
            ctrl.device_popup.tool_tip.as_deref(),
            Some(TOOLTIP_NATIVE_FULLSCREEN_RESTRICTION)
        );

        // Disabling Lion fullscreen restores config-backed checkbox states and clears device tooltip.
        ctrl.native_fullscreen_checkbox.state = ControlState::Off;
        ctrl.video_setting_changed(VideoControlSender::NativeFullscreenCheckbox, &backend);

        assert!(ctrl.videodeco_checkbox.enabled);
        assert!(ctrl.black_screen_checkbox.enabled);
        assert!(ctrl.device_popup.enabled);
        assert_eq!(ctrl.videodeco_checkbox.state, ControlState::Off);
        assert_eq!(ctrl.black_screen_checkbox.state, ControlState::On);
        assert_eq!(ctrl.device_popup.tool_tip.as_deref(), Some(""));
    }

    #[test]
    fn folder_picker_and_save_changed_settings_persist_only_when_dirty() {
        let mut backend = make_backend();
        let mut ctrl = VlcVideoPreferencesController::new();
        ctrl.reset_controls(&backend);

        // Saving while clean must not overwrite backend state.
        ctrl.enable_checkbox.state = ControlState::Off;
        ctrl.save_changed_settings(&mut backend);
        assert_eq!(backend.config_get_int(CFG_VIDEO), 1);

        // Browsing folder updates text field and marks settings dirty.
        ctrl.video_setting_changed(VideoControlSender::SnapFolderButton, &backend);
        assert_eq!(ctrl.snap_folder_text_field.string_value, "/Users/test/Pictures");
        assert!(ctrl.last_folder_panel().is_some());
        assert!(ctrl.is_video_setting_changed());

        ctrl.snap_prefix_text_field.string_value = "shot-".to_string();
        ctrl.control_text_did_change();
        ctrl.snap_format_popup.select_item_with_value("png");
        ctrl.deinterlace_popup.select_item_with_tag(1);
        ctrl.use_classic_layout_checkbox.state = ControlState::Off;

        ctrl.save_changed_settings(&mut backend);
        assert!(!ctrl.is_video_setting_changed());
        assert_eq!(backend.config_get_int(CFG_VIDEO), 0);
        assert_eq!(
            backend.config_get_psz(CFG_SNAPSHOT_PATH).as_deref(),
            Some("/Users/test/Pictures")
        );
        assert_eq!(
            backend.config_get_psz(CFG_SNAPSHOT_PREFIX).as_deref(),
            Some("shot-")
        );
        assert_eq!(
            backend.config_get_psz(CFG_SNAPSHOT_FORMAT).as_deref(),
            Some("png")
        );
        assert_eq!(backend.config_get_int(CFG_DEINTERLACE), 1);
        assert!(!backend.user_defaults_bool(VLC_USE_CLASSIC_VIDEO_PLAYER_LAYOUT_KEY));
    }
}
