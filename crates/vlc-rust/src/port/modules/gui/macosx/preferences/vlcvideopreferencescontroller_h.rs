//! Pure-Rust port of `modules/gui/macosx/preferences/VLCVideoPreferencesController.h`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/preferences/VLCVideoPreferencesController.h`
//! - Copyright (C) 2008-2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, David Fuhrmann, Serhii Bykov
//! - License: GNU General Public License as published by the Free Software Foundation;
//!   either version 2 of the License, or (at your option) any later version
//!   (`GPL-2.0-or-later`).
//!
//! This module preserves the Cocoa controller interface, outlet layout,
//! `VLCSimplePreferencesPane` lifecycle contract, `NSTextFieldDelegate` hooks,
//! and `videoSettingChanged:` action surface in safe, self-contained pure Rust.

use std::collections::BTreeMap;

use crate::prelude::*;

/// Standard VLC configuration keys bound by `VLCVideoPreferencesController`.
pub mod pref_keys {
    pub const VIDEO_ENABLE: &str = "video";
    pub const EMBEDDED_VIDEO: &str = "embedded-video";
    pub const PAUSE_WHEN_MINIMIZED: &str = "macosx-pause-minimized";
    pub const VIDEO_ON_TOP: &str = "video-on-top";
    pub const VIDEO_DECO: &str = "video-deco";
    pub const RESIZE_TO_NATIVE_SIZE: &str = "macosx-video-autoresize";
    pub const USE_CLASSIC_LAYOUT: &str = "VLCUseClassicVideoPlayerLayout";
    pub const START_IN_FULLSCREEN: &str = "fullscreen";
    pub const BLACK_SCREEN: &str = "macosx-black";
    pub const NATIVE_FULLSCREEN: &str = "macosx-nativefullscreenmode";
    pub const FULLSCREEN_DEVICE: &str = "macosx-vdev";
    pub const DEINTERLACE: &str = "deinterlace";
    pub const DEINTERLACE_MODE: &str = "deinterlace-mode";
    pub const SNAPSHOT_PATH: &str = "snapshot-path";
    pub const SNAPSHOT_FORMAT: &str = "snapshot-format";
    pub const SNAPSHOT_PREFIX: &str = "snapshot-prefix";
    pub const SNAPSHOT_SEQUENTIAL: &str = "snapshot-sequential";
}

/// Cocoa-equivalent three-state toggle value (`NSControlStateValue`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ControlState {
    #[default]
    Off,
    On,
    Mixed,
}

impl ControlState {
    pub const fn from_bool(value: bool) -> Self {
        if value { Self::On } else { Self::Off }
    }

    pub const fn as_bool(self) -> bool {
        matches!(self, Self::On)
    }

    pub const fn as_i64(self) -> i64 {
        match self {
            Self::Off => 0,
            Self::On => 1,
            Self::Mixed => -1,
        }
    }
}

/// Lightweight pure-Rust representation of `NSView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ViewHandle {
    pub identifier: String,
    pub hidden: bool,
    pub width: u32,
    pub height: u32,
}

impl ViewHandle {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            hidden: false,
            width: 0,
            height: 0,
        }
    }
}

impl Default for ViewHandle {
    fn default() -> Self {
        Self::new("VLCVideoPreferencesView")
    }
}

/// Lightweight pure-Rust representation of `NSBox`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct GroupBoxControl {
    pub title: String,
    pub enabled: bool,
}

impl GroupBoxControl {
    pub fn new() -> Self {
        Self {
            title: String::new(),
            enabled: true,
        }
    }
}

/// Lightweight pure-Rust representation of `NSButton` (checkbox / push button).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ButtonControl {
    pub title: String,
    pub state: ControlState,
    pub enabled: bool,
}

impl ButtonControl {
    pub fn new() -> Self {
        Self {
            title: String::new(),
            state: ControlState::Off,
            enabled: true,
        }
    }

    pub fn set_bool(&mut self, value: bool) {
        self.state = ControlState::from_bool(value);
    }

    pub const fn is_on(&self) -> bool {
        self.state.as_bool()
    }
}

/// Lightweight pure-Rust representation of `NSTextField` (label or editable field).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TextFieldControl {
    pub string_value: String,
    pub editable: bool,
    pub enabled: bool,
}

impl TextFieldControl {
    pub fn label() -> Self {
        Self {
            string_value: String::new(),
            editable: false,
            enabled: true,
        }
    }

    pub fn input() -> Self {
        Self {
            string_value: String::new(),
            editable: true,
            enabled: true,
        }
    }
}

/// Entry inside an `NSPopUpButton` menu.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PopupMenuItem {
    pub title: String,
    pub tag: i64,
    pub represented_value: Option<String>,
}

impl PopupMenuItem {
    pub fn new(title: impl Into<String>, tag: i64) -> Self {
        Self {
            title: title.into(),
            tag,
            represented_value: None,
        }
    }

    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        self.represented_value = Some(value.into());
        self
    }
}

/// Lightweight pure-Rust representation of `NSPopUpButton`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PopupButtonControl {
    items: Vec<PopupMenuItem>,
    selected_index: Option<usize>,
    pub enabled: bool,
}

impl PopupButtonControl {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            selected_index: None,
            enabled: true,
        }
    }

    pub fn remove_all_items(&mut self) {
        self.items.clear();
        self.selected_index = None;
    }

    pub fn add_item(&mut self, item: PopupMenuItem) {
        self.items.push(item);
        if self.selected_index.is_none() {
            self.selected_index = Some(0);
        }
    }

    pub fn items(&self) -> &[PopupMenuItem] {
        &self.items
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    pub fn selected_item(&self) -> Option<&PopupMenuItem> {
        self.selected_index.and_then(|idx| self.items.get(idx))
    }

    pub fn select_item_at_index(&mut self, index: usize) -> bool {
        if index < self.items.len() {
            self.selected_index = Some(index);
            true
        } else {
            false
        }
    }

    pub fn select_item_with_tag(&mut self, tag: i64) -> bool {
        if let Some(idx) = self.items.iter().position(|item| item.tag == tag) {
            self.selected_index = Some(idx);
            true
        } else {
            false
        }
    }

    pub fn select_item_with_value(&mut self, value: &str) -> bool {
        if let Some(idx) = self
            .items
            .iter()
            .position(|item| item.represented_value.as_deref() == Some(value) || item.title == value)
        {
            self.selected_index = Some(idx);
            true
        } else {
            false
        }
    }

    pub fn selected_tag(&self) -> Option<i64> {
        self.selected_item().map(|item| item.tag)
    }

    pub fn selected_value(&self) -> Option<&str> {
        self.selected_item()
            .map(|item| item.represented_value.as_deref().unwrap_or(item.title.as_str()))
    }
}

/// Screen descriptor used to populate `devicePopup` in the fullscreen box.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DisplayScreenInfo {
    pub display_id: i64,
    pub width: u32,
    pub height: u32,
}

/// Identifiers for every IBOutlet property declared in `VLCVideoPreferencesController.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoControlId {
    View,
    EnableCheckbox,
    DisplayBox,
    EmbeddedCheckbox,
    PauseWhenMinimizedCheckbox,
    OnTopCheckbox,
    VideodecoCheckbox,
    ResizeToNativeSizeCheckbox,
    UseClassicLayoutCheckbox,
    FullscreenBox,
    StartInFullscreenCheckbox,
    BlackScreenCheckbox,
    NativeFullscreenCheckbox,
    DeviceLabel,
    DevicePopup,
    VideoBox,
    DeinterlaceLabel,
    DeinterlacePopup,
    DeinterlaceModeLabel,
    DeinterlaceModePopup,
    SnapBox,
    SnapFolderButton,
    SnapFolderTextField,
    SnapFolderLabel,
    SnapFormatPopup,
    SnapFormatLabel,
    SnapPrefixTextField,
    SnapPrefixLabel,
    SnapSeqnumCheckbox,
}

/// Port of `@protocol VLCSimplePreferencesPane <NSObject>`.
pub trait VlcSimplePreferencesPane {
    /// Initializes localized titles and static control properties (`setupControls`).
    fn setup_controls(&mut self);

    /// Synchronizes all controls from backing configuration (`resetControls`).
    fn reset_controls(&mut self);

    /// Commits pending changes back to backing configuration (`saveChangedSettings`).
    fn save_changed_settings(&mut self) -> VlcResult<()>;
}

/// Port of the `NSTextFieldDelegate` callbacks relevant to text outlets.
pub trait TextFieldDelegate {
    /// Called when an editable `NSTextField` changes its value.
    fn control_text_did_change(&mut self, control: VideoControlId, new_value: &str) -> VlcResult<()>;

    /// Called when editing ends on an `NSTextField`.
    fn control_text_did_end_editing(&mut self, control: VideoControlId, final_value: &str) -> VlcResult<()>;
}

/// Backing store for preferences values used during `reset_controls` and
/// `save_changed_settings`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VideoPreferencesStore {
    values: BTreeMap<String, VlcValue>,
    pub screens: Vec<DisplayScreenInfo>,
}

impl VideoPreferencesStore {
    pub fn with_defaults() -> Self {
        let mut store = Self::default();
        store.set(pref_keys::VIDEO_ENABLE, VlcValue::Bool(true));
        store.set(pref_keys::EMBEDDED_VIDEO, VlcValue::Bool(true));
        store.set(pref_keys::PAUSE_WHEN_MINIMIZED, VlcValue::Bool(false));
        store.set(pref_keys::VIDEO_ON_TOP, VlcValue::Bool(false));
        store.set(pref_keys::VIDEO_DECO, VlcValue::Bool(true));
        store.set(pref_keys::RESIZE_TO_NATIVE_SIZE, VlcValue::Bool(true));
        store.set(pref_keys::USE_CLASSIC_LAYOUT, VlcValue::Bool(false));
        store.set(pref_keys::START_IN_FULLSCREEN, VlcValue::Bool(false));
        store.set(pref_keys::BLACK_SCREEN, VlcValue::Bool(false));
        store.set(pref_keys::NATIVE_FULLSCREEN, VlcValue::Bool(true));
        store.set(pref_keys::FULLSCREEN_DEVICE, VlcValue::Int(0));
        store.set(pref_keys::DEINTERLACE, VlcValue::Int(-1));
        store.set(pref_keys::DEINTERLACE_MODE, VlcValue::String("auto".to_owned()));
        store.set(pref_keys::SNAPSHOT_PATH, VlcValue::String(String::new()));
        store.set(pref_keys::SNAPSHOT_FORMAT, VlcValue::String("png".to_owned()));
        store.set(pref_keys::SNAPSHOT_PREFIX, VlcValue::String("vlcsnap-".to_owned()));
        store.set(pref_keys::SNAPSHOT_SEQUENTIAL, VlcValue::Bool(false));
        store
    }

    pub fn set(&mut self, key: impl Into<String>, value: VlcValue) {
        self.values.insert(key.into(), value);
    }

    pub fn get(&self, key: &str) -> Option<&VlcValue> {
        self.values.get(key)
    }

    pub fn get_bool(&self, key: &str) -> bool {
        match self.values.get(key) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => false,
        }
    }

    pub fn get_int(&self, key: &str) -> i64 {
        match self.values.get(key) {
            Some(VlcValue::Int(i)) => *i,
            Some(VlcValue::Bool(b)) => i64::from(*b),
            _ => 0,
        }
    }

    pub fn get_str(&self, key: &str) -> &str {
        match self.values.get(key) {
            Some(VlcValue::String(s)) => s.as_str(),
            _ => "",
        }
    }
}

/// Pure-Rust port of `@interface VLCVideoPreferencesController : NSObject <VLCSimplePreferencesPane, NSTextFieldDelegate>`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCVideoPreferencesController {
    pub view: ViewHandle,
    pub enable_checkbox: ButtonControl,

    // video pane - display box
    pub display_box: GroupBoxControl,
    pub embedded_checkbox: ButtonControl,
    pub pause_when_minimized_checkbox: ButtonControl,
    pub on_top_checkbox: ButtonControl,
    pub videodeco_checkbox: ButtonControl,
    pub resize_to_native_size_checkbox: ButtonControl,
    pub use_classic_layout_checkbox: ButtonControl,

    // video pane - fullscreen box
    pub fullscreen_box: GroupBoxControl,
    pub start_in_fullscreen_checkbox: ButtonControl,
    pub black_screen_checkbox: ButtonControl,
    pub native_fullscreen_checkbox: ButtonControl,
    pub device_label: TextFieldControl,
    pub device_popup: PopupButtonControl,

    // video pane - video box
    pub video_box: GroupBoxControl,
    pub deinterlace_label: TextFieldControl,
    pub deinterlace_popup: PopupButtonControl,
    pub deinterlace_mode_label: TextFieldControl,
    pub deinterlace_mode_popup: PopupButtonControl,

    // video pane - snapshot box
    pub snap_box: GroupBoxControl,
    pub snap_folder_button: ButtonControl,
    pub snap_folder_text_field: TextFieldControl,
    pub snap_folder_label: TextFieldControl,
    pub snap_format_popup: PopupButtonControl,
    pub snap_format_label: TextFieldControl,
    pub snap_prefix_text_field: TextFieldControl,
    pub snap_prefix_label: TextFieldControl,
    pub snap_seqnum_checkbox: ButtonControl,

    video_setting_changed: bool,
    store: VideoPreferencesStore,
}

impl Default for VLCVideoPreferencesController {
    fn default() -> Self {
        Self::new(VideoPreferencesStore::with_defaults())
    }
}

impl VLCVideoPreferencesController {
    /// Creates a controller bound to the supplied preference store.
    pub fn new(store: VideoPreferencesStore) -> Self {
        let mut controller = Self {
            view: ViewHandle::default(),
            enable_checkbox: ButtonControl::new(),
            display_box: GroupBoxControl::new(),
            embedded_checkbox: ButtonControl::new(),
            pause_when_minimized_checkbox: ButtonControl::new(),
            on_top_checkbox: ButtonControl::new(),
            videodeco_checkbox: ButtonControl::new(),
            resize_to_native_size_checkbox: ButtonControl::new(),
            use_classic_layout_checkbox: ButtonControl::new(),
            fullscreen_box: GroupBoxControl::new(),
            start_in_fullscreen_checkbox: ButtonControl::new(),
            black_screen_checkbox: ButtonControl::new(),
            native_fullscreen_checkbox: ButtonControl::new(),
            device_label: TextFieldControl::label(),
            device_popup: PopupButtonControl::new(),
            video_box: GroupBoxControl::new(),
            deinterlace_label: TextFieldControl::label(),
            deinterlace_popup: PopupButtonControl::new(),
            deinterlace_mode_label: TextFieldControl::label(),
            deinterlace_mode_popup: PopupButtonControl::new(),
            snap_box: GroupBoxControl::new(),
            snap_folder_button: ButtonControl::new(),
            snap_folder_text_field: TextFieldControl::input(),
            snap_folder_label: TextFieldControl::label(),
            snap_format_popup: PopupButtonControl::new(),
            snap_format_label: TextFieldControl::label(),
            snap_prefix_text_field: TextFieldControl::input(),
            snap_prefix_label: TextFieldControl::label(),
            snap_seqnum_checkbox: ButtonControl::new(),
            video_setting_changed: false,
            store,
        };
        controller.setup_controls();
        controller.reset_controls();
        controller
    }

    /// Returns a shared view of the underlying preferences store.
    pub fn store(&self) -> &VideoPreferencesStore {
        &self.store
    }

    /// Replaces the backing preferences store and refreshes controls cleanly.
    pub fn replace_store(&mut self, store: VideoPreferencesStore) {
        self.store = store;
        self.reset_controls();
    }

    /// Returns `true` if `video_setting_changed` was triggered since the last reset/save.
    pub const fn has_pending_changes(&self) -> bool {
        self.video_setting_changed
    }

    /// Port of `- (IBAction)videoSettingChanged:(id)sender;`.
    pub fn video_setting_changed(&mut self, sender: VideoControlId) {
        self.video_setting_changed = true;
        if sender == VideoControlId::NativeFullscreenCheckbox {
            self.apply_native_fullscreen_constraints();
        }
    }

    /// Applies macOS native fullscreen UI restrictions: when native fullscreen mode
    /// is enabled, legacy black-screen & fullscreen display selection controls are
    /// disabled because macOS Spaces manages displays natively.
    fn apply_native_fullscreen_constraints(&mut self) {
        let legacy_controls_enabled = !self.native_fullscreen_checkbox.is_on();
        self.black_screen_checkbox.enabled = legacy_controls_enabled;
        self.device_label.enabled = legacy_controls_enabled;
        self.device_popup.enabled = legacy_controls_enabled;
    }

    fn populate_device_popup(&mut self) {
        self.device_popup.remove_all_items();
        self.device_popup.add_item(PopupMenuItem::new("Default", 0));

        for (index, screen) in self.store.screens.iter().enumerate() {
            let label = format!(
                "Screen {} ({}x{})",
                index + 1,
                screen.width,
                screen.height
            );
            self.device_popup
                .add_item(PopupMenuItem::new(label, screen.display_id));
        }

        self.device_popup.select_item_at_index(0);
        let configured_id = self.store.get_int(pref_keys::FULLSCREEN_DEVICE);
        self.device_popup.select_item_with_tag(configured_id);
    }

    fn populate_video_and_snapshot_popups(&mut self) {
        self.deinterlace_popup.remove_all_items();
        self.deinterlace_popup
            .add_item(PopupMenuItem::new("Off", 0));
        self.deinterlace_popup
            .add_item(PopupMenuItem::new("Automatic", -1));
        self.deinterlace_popup
            .add_item(PopupMenuItem::new("On", 1));
        let deinterlace = self.store.get_int(pref_keys::DEINTERLACE);
        if !self.deinterlace_popup.select_item_with_tag(deinterlace) {
            self.deinterlace_popup.select_item_with_tag(-1);
        }

        self.deinterlace_mode_popup.remove_all_items();
        for (idx, mode) in ["auto", "discard", "blend", "mean", "bob", "linear", "x", "yadif", "yadif2x", "phosphor", "ivtc"]
            .iter()
            .enumerate()
        {
            self.deinterlace_mode_popup
                .add_item(PopupMenuItem::new(*mode, idx as i64).with_value(*mode));
        }
        let configured_mode = self.store.get_str(pref_keys::DEINTERLACE_MODE).to_owned();
        if !self.deinterlace_mode_popup.select_item_with_value(&configured_mode) {
            self.deinterlace_mode_popup.select_item_at_index(0);
        }

        self.snap_format_popup.remove_all_items();
        for (idx, fmt_name) in ["png", "jpg", "tiff"].iter().enumerate() {
            self.snap_format_popup
                .add_item(PopupMenuItem::new(*fmt_name, idx as i64).with_value(*fmt_name));
        }
        let configured_fmt = self.store.get_str(pref_keys::SNAPSHOT_FORMAT).to_owned();
        if !self.snap_format_popup.select_item_with_value(&configured_fmt) {
            self.snap_format_popup.select_item_at_index(0);
        }
    }
}

impl VlcSimplePreferencesPane for VLCVideoPreferencesController {
    fn setup_controls(&mut self) {
        self.enable_checkbox.title = "Enable video".to_owned();
        self.display_box.title = "Display".to_owned();
        self.embedded_checkbox.title = "Show video within the main window".to_owned();
        self.pause_when_minimized_checkbox.title = "Pause the video playback when minimized".to_owned();
        self.resize_to_native_size_checkbox.title = "Resize interface to the native video size".to_owned();
        self.use_classic_layout_checkbox.title = "Use classic video player layout".to_owned();
        self.on_top_checkbox.title = "Float on Top".to_owned();
        self.videodeco_checkbox.title = "Window decorations".to_owned();

        self.fullscreen_box.title = "Fullscreen settings".to_owned();
        self.start_in_fullscreen_checkbox.title = "Start in fullscreen".to_owned();
        self.black_screen_checkbox.title = "Black screens in Fullscreen mode".to_owned();
        self.native_fullscreen_checkbox.title = "Use the native fullscreen mode".to_owned();
        self.device_label.string_value = "Fullscreen Video Device".to_owned();

        self.snap_box.title = "Video snapshots".to_owned();
        self.snap_folder_button.title = "Browse...".to_owned();
        self.snap_folder_label.string_value = "Folder".to_owned();
        self.snap_format_label.string_value = "Format".to_owned();
        self.snap_prefix_label.string_value = "Prefix".to_owned();
        self.snap_seqnum_checkbox.title = "Sequential numbering".to_owned();

        self.deinterlace_label.string_value = "Deinterlace".to_owned();
        self.deinterlace_mode_label.string_value = "Deinterlace mode".to_owned();
        self.video_box.title = "Video".to_owned();
    }

    fn reset_controls(&mut self) {
        self.native_fullscreen_checkbox
            .set_bool(self.store.get_bool(pref_keys::NATIVE_FULLSCREEN));
        self.embedded_checkbox
            .set_bool(self.store.get_bool(pref_keys::EMBEDDED_VIDEO));
        self.enable_checkbox
            .set_bool(self.store.get_bool(pref_keys::VIDEO_ENABLE));
        self.start_in_fullscreen_checkbox
            .set_bool(self.store.get_bool(pref_keys::START_IN_FULLSCREEN));
        self.on_top_checkbox
            .set_bool(self.store.get_bool(pref_keys::VIDEO_ON_TOP));
        self.black_screen_checkbox
            .set_bool(self.store.get_bool(pref_keys::BLACK_SCREEN));
        self.videodeco_checkbox
            .set_bool(self.store.get_bool(pref_keys::VIDEO_DECO));
        self.pause_when_minimized_checkbox
            .set_bool(self.store.get_bool(pref_keys::PAUSE_WHEN_MINIMIZED));
        self.resize_to_native_size_checkbox
            .set_bool(self.store.get_bool(pref_keys::RESIZE_TO_NATIVE_SIZE));
        self.use_classic_layout_checkbox
            .set_bool(self.store.get_bool(pref_keys::USE_CLASSIC_LAYOUT));

        self.populate_device_popup();

        self.snap_folder_text_field.string_value =
            self.store.get_str(pref_keys::SNAPSHOT_PATH).to_owned();
        self.snap_prefix_text_field.string_value =
            self.store.get_str(pref_keys::SNAPSHOT_PREFIX).to_owned();
        self.snap_seqnum_checkbox
            .set_bool(self.store.get_bool(pref_keys::SNAPSHOT_SEQUENTIAL));

        self.populate_video_and_snapshot_popups();
        self.apply_native_fullscreen_constraints();
        self.video_setting_changed = false;
    }

    fn save_changed_settings(&mut self) -> VlcResult<()> {
        if !self.video_setting_changed {
            return Ok(());
        }

        self.store
            .set(pref_keys::VIDEO_ENABLE, VlcValue::Bool(self.enable_checkbox.is_on()));
        self.store.set(
            pref_keys::START_IN_FULLSCREEN,
            VlcValue::Bool(self.start_in_fullscreen_checkbox.is_on()),
        );
        self.store
            .set(pref_keys::VIDEO_DECO, VlcValue::Bool(self.videodeco_checkbox.is_on()));
        self.store
            .set(pref_keys::VIDEO_ON_TOP, VlcValue::Bool(self.on_top_checkbox.is_on()));
        self.store.set(
            pref_keys::EMBEDDED_VIDEO,
            VlcValue::Bool(self.embedded_checkbox.is_on()),
        );
        self.store.set(
            pref_keys::NATIVE_FULLSCREEN,
            VlcValue::Bool(self.native_fullscreen_checkbox.is_on()),
        );
        self.store.set(
            pref_keys::BLACK_SCREEN,
            VlcValue::Bool(self.black_screen_checkbox.is_on()),
        );
        self.store.set(
            pref_keys::PAUSE_WHEN_MINIMIZED,
            VlcValue::Bool(self.pause_when_minimized_checkbox.is_on()),
        );
        self.store.set(
            pref_keys::RESIZE_TO_NATIVE_SIZE,
            VlcValue::Bool(self.resize_to_native_size_checkbox.is_on()),
        );
        self.store.set(
            pref_keys::USE_CLASSIC_LAYOUT,
            VlcValue::Bool(self.use_classic_layout_checkbox.is_on()),
        );

        let selected_device = self.device_popup.selected_tag().unwrap_or(0);
        self.store
            .set(pref_keys::FULLSCREEN_DEVICE, VlcValue::Int(selected_device));

        let deinterlace = self.deinterlace_popup.selected_tag().unwrap_or(-1);
        self.store
            .set(pref_keys::DEINTERLACE, VlcValue::Int(deinterlace));

        let deinterlace_mode = self
            .deinterlace_mode_popup
            .selected_value()
            .unwrap_or("auto")
            .to_owned();
        self.store
            .set(pref_keys::DEINTERLACE_MODE, VlcValue::String(deinterlace_mode));

        self.store.set(
            pref_keys::SNAPSHOT_PATH,
            VlcValue::String(self.snap_folder_text_field.string_value.clone()),
        );
        self.store.set(
            pref_keys::SNAPSHOT_PREFIX,
            VlcValue::String(self.snap_prefix_text_field.string_value.clone()),
        );
        self.store.set(
            pref_keys::SNAPSHOT_SEQUENTIAL,
            VlcValue::Bool(self.snap_seqnum_checkbox.is_on()),
        );
        let snap_format = self
            .snap_format_popup
            .selected_value()
            .unwrap_or("png")
            .to_owned();
        self.store
            .set(pref_keys::SNAPSHOT_FORMAT, VlcValue::String(snap_format));

        self.video_setting_changed = false;
        Ok(())
    }
}

impl TextFieldDelegate for VLCVideoPreferencesController {
    fn control_text_did_change(&mut self, control: VideoControlId, new_value: &str) -> VlcResult<()> {
        match control {
            VideoControlId::SnapFolderTextField => {
                self.snap_folder_text_field.string_value = new_value.to_owned();
                self.video_setting_changed(control);
                Ok(())
            }
            VideoControlId::SnapPrefixTextField => {
                self.snap_prefix_text_field.string_value = new_value.to_owned();
                self.video_setting_changed(control);
                Ok(())
            }
            _ => Err(VlcError::InvalidArg(format!(
                "control {control:?} is not an editable text field"
            ))),
        }
    }

    fn control_text_did_end_editing(
        &mut self,
        control: VideoControlId,
        final_value: &str,
    ) -> VlcResult<()> {
        self.control_text_did_change(control, final_value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_and_reset_populate_titles_and_screens() {
        let mut store = VideoPreferencesStore::with_defaults();
        store.screens = vec![
            DisplayScreenInfo {
                display_id: 101,
                width: 2560,
                height: 1440,
            },
            DisplayScreenInfo {
                display_id: 202,
                width: 3840,
                height: 2160,
            },
        ];
        store.set(pref_keys::FULLSCREEN_DEVICE, VlcValue::Int(202));

        let ctrl = VLCVideoPreferencesController::new(store);
        assert_eq!(ctrl.enable_checkbox.title, "Enable video");
        assert_eq!(ctrl.display_box.title, "Display");
        assert_eq!(ctrl.fullscreen_box.title, "Fullscreen settings");
        assert_eq!(ctrl.video_box.title, "Video");
        assert_eq!(ctrl.snap_box.title, "Video snapshots");
        assert_eq!(ctrl.device_popup.items().len(), 3);
        assert_eq!(ctrl.device_popup.selected_tag(), Some(202));
        assert!(!ctrl.has_pending_changes());
    }

    #[test]
    fn native_fullscreen_toggles_legacy_fullscreen_controls() {
        let mut ctrl = VLCVideoPreferencesController::default();
        // Defaults have native_fullscreen = true, so legacy controls start disabled.
        assert!(!ctrl.black_screen_checkbox.enabled);
        assert!(!ctrl.device_popup.enabled);

        ctrl.native_fullscreen_checkbox.set_bool(false);
        ctrl.video_setting_changed(VideoControlId::NativeFullscreenCheckbox);

        assert!(ctrl.has_pending_changes());
        assert!(ctrl.black_screen_checkbox.enabled);
        assert!(ctrl.device_label.enabled);
        assert!(ctrl.device_popup.enabled);
    }

    #[test]
    fn save_changed_settings_commits_edits_and_clears_dirty_flag() {
        let mut ctrl = VLCVideoPreferencesController::default();
        ctrl.on_top_checkbox.set_bool(true);
        ctrl.video_setting_changed(VideoControlId::OnTopCheckbox);
        ctrl.control_text_did_change(VideoControlId::SnapPrefixTextField, "clip-")
            .expect("prefix field is editable");
        ctrl.snap_format_popup.select_item_with_value("jpg");
        ctrl.video_setting_changed(VideoControlId::SnapFormatPopup);

        assert!(ctrl.has_pending_changes());
        ctrl.save_changed_settings().expect("save succeeds");
        assert!(!ctrl.has_pending_changes());

        assert!(ctrl.store().get_bool(pref_keys::VIDEO_ON_TOP));
        assert_eq!(ctrl.store().get_str(pref_keys::SNAPSHOT_PREFIX), "clip-");
        assert_eq!(ctrl.store().get_str(pref_keys::SNAPSHOT_FORMAT), "jpg");
    }

    #[test]
    fn text_delegate_rejects_non_editable_controls() {
        let mut ctrl = VLCVideoPreferencesController::default();
        let err = ctrl
            .control_text_did_end_editing(VideoControlId::DeviceLabel, "Screen")
            .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert!(!ctrl.has_pending_changes());
    }
}
