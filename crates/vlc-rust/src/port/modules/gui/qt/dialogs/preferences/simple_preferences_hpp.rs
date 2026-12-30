//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/preferences/simple_preferences.hpp`.
//!
//! Upstream copyright & license:
//! Copyright (C) 2006 the VideoLAN team
//! Authors: Clément Stenac <zorglub@videolan.org>
//! License: GPL-2.0-or-later (upstream `simple_preferences.hpp`).
//!
//! Models the Qt Simple Preferences category enumeration, caching presets,
//! category selector (`SPrefsCatList`), audio control grouping (`AudioControlGroup`),
//! immediate-property rollback (`PropertyResetter`), and panel state machine
//! (`SPrefsPanel`) without FFI, `unsafe`, or Qt widget dependencies.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Simple Preferences category indices (`enum { SPrefsInterface = 0, ... }`).
pub const SPREFS_INTERFACE: usize = 0;
pub const SPREFS_AUDIO: usize = 1;
pub const SPREFS_VIDEO: usize = 2;
pub const SPREFS_SUBTITLES: usize = 3;
pub const SPREFS_INPUT_AND_CODECS: usize = 4;
pub const SPREFS_HOTKEYS: usize = 5;
pub const SPREFS_MEDIA_LIBRARY: usize = 6;
pub const SPREFS_MAX: usize = 7;

/// Default Simple Preferences category (`#define SPrefsDefaultCat SPrefsInterface`).
pub const SPREFS_DEFAULT_CAT: SPrefsCategory = SPrefsCategory::Interface;

/// Caching latency presets in milliseconds (`enum { CachingCustom = 0, ... }`).
pub const CACHING_CUSTOM: i32 = 0;
pub const CACHING_LOWEST: i32 = 100;
pub const CACHING_LOW: i32 = 200;
pub const CACHING_NORMAL: i32 = 300;
pub const CACHING_HIGH: i32 = 500;
pub const CACHING_HIGHER: i32 = 1000;

/// Typed representation of the Simple Preferences categories.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(usize)]
pub enum SPrefsCategory {
    #[default]
    Interface = SPREFS_INTERFACE,
    Audio = SPREFS_AUDIO,
    Video = SPREFS_VIDEO,
    Subtitles = SPREFS_SUBTITLES,
    InputAndCodecs = SPREFS_INPUT_AND_CODECS,
    Hotkeys = SPREFS_HOTKEYS,
    MediaLibrary = SPREFS_MEDIA_LIBRARY,
}

impl SPrefsCategory {
    /// Converts a raw category index into [`SPrefsCategory`].
    pub fn from_index(index: usize) -> VlcResult<Self> {
        match index {
            SPREFS_INTERFACE => Ok(Self::Interface),
            SPREFS_AUDIO => Ok(Self::Audio),
            SPREFS_VIDEO => Ok(Self::Video),
            SPREFS_SUBTITLES => Ok(Self::Subtitles),
            SPREFS_INPUT_AND_CODECS => Ok(Self::InputAndCodecs),
            SPREFS_HOTKEYS => Ok(Self::Hotkeys),
            SPREFS_MEDIA_LIBRARY => Ok(Self::MediaLibrary),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid SPrefs category index: {index} (max {})",
                SPREFS_MAX - 1
            ))),
        }
    }

    /// Returns the numeric index matching upstream enum order.
    pub const fn as_index(self) -> usize {
        self as usize
    }

    /// Returns the human-readable category label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Interface => "Interface",
            Self::Audio => "Audio",
            Self::Video => "Video",
            Self::Subtitles => "Subtitles / OSD",
            Self::InputAndCodecs => "Input / Codecs",
            Self::Hotkeys => "Hotkeys",
            Self::MediaLibrary => "Media Library",
        }
    }
}

impl TryFrom<usize> for SPrefsCategory {
    type Error = VlcError;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        Self::from_index(value)
    }
}

impl fmt::Display for SPrefsCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Typed representation of the input caching presets (`CachingCustom`..`CachingHigher`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(i32)]
pub enum CachingPreset {
    Custom = CACHING_CUSTOM,
    Lowest = CACHING_LOWEST,
    Low = CACHING_LOW,
    #[default]
    Normal = CACHING_NORMAL,
    High = CACHING_HIGH,
    Higher = CACHING_HIGHER,
}

impl CachingPreset {
    /// Maps a caching duration in milliseconds to a preset (falling back to [`Self::Custom`]).
    pub const fn from_ms(ms: i32) -> Self {
        match ms {
            CACHING_LOWEST => Self::Lowest,
            CACHING_LOW => Self::Low,
            CACHING_NORMAL => Self::Normal,
            CACHING_HIGH => Self::High,
            CACHING_HIGHER => Self::Higher,
            _ => Self::Custom,
        }
    }

    /// Returns the caching duration in milliseconds (`0` for [`Self::Custom`]).
    pub const fn as_ms(self) -> i32 {
        self as i32
    }

    /// Returns the caching duration as a microsecond [`VlcTick`].
    pub const fn as_vlc_tick(self) -> VlcTick {
        vlc_tick_from_ms(self as i64)
    }
}

/// Lightweight handle modeling a Qt widget reference (`QLabel*`, `QWidget*`, `QPushButton*`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct WidgetHandle {
    pub name: String,
    pub visible: bool,
    pub enabled: bool,
}

impl WidgetHandle {
    /// Creates an enabled, visible widget handle.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            visible: true,
            enabled: true,
        }
    }
}

/// Kind of bound preference control (`ConfigControl` subclasses).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ConfigControlKind {
    Bool,
    Integer,
    Float,
    String,
    File,
    Directory,
    ModuleList,
}

/// Pure-Rust representation of `ConfigControl` bound to a VLC option.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigControl {
    pub option: String,
    pub kind: ConfigControlKind,
    pub value: VlcValue,
    pub dirty: bool,
    pub has_ui: bool,
    pub label: Option<WidgetHandle>,
    pub widget: Option<WidgetHandle>,
    pub button: Option<WidgetHandle>,
}

impl ConfigControl {
    /// Creates a new configuration control bound to `option`.
    pub fn new(
        option: impl Into<String>,
        kind: ConfigControlKind,
        value: VlcValue,
        has_ui: bool,
    ) -> Self {
        Self {
            option: option.into(),
            kind,
            value,
            dirty: false,
            has_ui,
            label: None,
            widget: None,
            button: None,
        }
    }

    /// Updates the control's staged value and marks it dirty.
    pub fn set_value(&mut self, value: VlcValue) {
        if self.value != value {
            self.value = value;
            self.dirty = true;
        }
    }

    /// Commits the staged value into `store` and clears the dirty flag.
    pub fn apply(&mut self, store: &mut PrefsStore) {
        store.set(&self.option, self.value.clone());
        self.dirty = false;
    }
}

/// Key-value preference backing store used by [`SPrefsPanel`] and [`PropertyResetter`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PrefsStore {
    values: HashMap<String, VlcValue>,
}

impl PrefsStore {
    /// Creates an empty preference store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or updates a preference option value.
    pub fn set(&mut self, option: impl Into<String>, value: VlcValue) {
        self.values.insert(option.into(), value);
    }

    /// Retrieves a preference option value, if present.
    pub fn get(&self, option: &str) -> Option<&VlcValue> {
        self.values.get(option)
    }

    /// Removes a preference option value.
    pub fn remove(&mut self, option: &str) -> Option<VlcValue> {
        self.values.remove(option)
    }
}

/// Category selector list (`SPrefsCatList`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SPrefsCatList {
    current_category: SPrefsCategory,
    selection_history: Vec<SPrefsCategory>,
}

impl Default for SPrefsCatList {
    fn default() -> Self {
        Self::new()
    }
}

impl SPrefsCatList {
    /// Creates a new category list initialized to [`SPREFS_DEFAULT_CAT`].
    pub fn new() -> Self {
        Self {
            current_category: SPREFS_DEFAULT_CAT,
            selection_history: vec![SPREFS_DEFAULT_CAT],
        }
    }

    /// Returns the currently selected category.
    pub const fn current_category(&self) -> SPrefsCategory {
        self.current_category
    }

    /// Returns the sequence of category transitions emitted via `currentItemChanged`.
    pub fn selection_history(&self) -> &[SPrefsCategory] {
        &self.selection_history
    }

    /// Slot corresponding to `SPrefsCatList::switchPanel(int)`.
    pub fn switch_panel(&mut self, index: usize) -> VlcResult<SPrefsCategory> {
        let cat = SPrefsCategory::from_index(index)?;
        if cat != self.current_category {
            self.current_category = cat;
            self.selection_history.push(cat);
        }
        Ok(cat)
    }
}

/// Grouped audio output controls (`SPrefsPanel::AudioControlGroup`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioControlGroup {
    pub label: Option<WidgetHandle>,
    pub widget: Option<WidgetHandle>,
    pub button: Option<WidgetHandle>,
}

impl AudioControlGroup {
    /// Constructs a new `AudioControlGroup` from optional label, control widget, and button.
    pub fn new(
        label: Option<WidgetHandle>,
        widget: Option<WidgetHandle>,
        button: Option<WidgetHandle>,
    ) -> Self {
        Self {
            label,
            widget,
            button,
        }
    }

    /// Sets visibility on all attached widgets in this group.
    pub fn set_visible(&mut self, visible: bool) {
        if let Some(label) = &mut self.label {
            label.visible = visible;
        }
        if let Some(widget) = &mut self.widget {
            widget.visible = visible;
        }
        if let Some(button) = &mut self.button {
            button.visible = visible;
        }
    }

    /// Returns `true` if any attached widget in this group is visible.
    pub fn is_visible(&self) -> bool {
        self.label.as_ref().is_some_and(|w| w.visible)
            || self.widget.as_ref().is_some_and(|w| w.visible)
            || self.button.as_ref().is_some_and(|w| w.visible)
    }
}

/// Immediate-apply rollback record (`class PropertyResetter`).
#[derive(Debug, Clone, PartialEq)]
pub struct PropertyResetter {
    pub option: String,
    pub previous_value: Option<VlcValue>,
    pub reverted: bool,
}

impl PropertyResetter {
    /// Captures the prior value of `option` so it can be restored if preferences are cancelled.
    pub fn capture(option: impl Into<String>, store: &PrefsStore) -> Self {
        let option = option.into();
        let previous_value = store.get(&option).cloned();
        Self {
            option,
            previous_value,
            reverted: false,
        }
    }

    /// Restores the captured property value into `store`.
    pub fn revert(&mut self, store: &mut PrefsStore) {
        if self.reverted {
            return;
        }
        match &self.previous_value {
            Some(prev) => store.set(self.option.clone(), prev.clone()),
            None => {
                store.remove(&self.option);
            }
        }
        self.reverted = true;
    }
}

/// Windows file-association tree item state (`listAsso` / `addType` / `updateCheckBoxes`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FileAssociationItem {
    pub extension: String,
    pub category: String,
    pub checked: bool,
}

/// Generated UI state placeholder for `Ui::SPrefsInterface`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SPrefsInterfaceUi {
    pub style_name: String,
    pub lang_code: String,
    pub layout_index: i32,
    pub image_layout_id: usize,
    pub playlist_embedded: bool,
}

/// Generated UI state placeholder for `Ui::SPrefsVideo`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SPrefsVideoUi {
    pub enabled: bool,
    pub output_module: String,
    pub hardware_decoding: bool,
}

/// Generated UI state placeholder for `Ui::SPrefsAudio`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SPrefsAudioUi {
    pub enabled: bool,
    pub output_module: String,
    pub volume: i32,
    pub lastfm_enabled: bool,
    pub lastfm_username: String,
}

impl Default for SPrefsAudioUi {
    fn default() -> Self {
        Self {
            enabled: true,
            output_module: String::from("any"),
            volume: 100,
            lastfm_enabled: false,
            lastfm_username: String::new(),
        }
    }
}

/// Generated UI state placeholder for `Ui::SPrefsInputAndCodecs`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SPrefsInputAndCodecsUi {
    pub caching_preset: CachingPreset,
    pub custom_caching_ms: i32,
    pub record_dir: String,
}

/// Generated UI state placeholder for `Ui::SPrefsSubtitles`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SPrefsSubtitlesUi {
    pub osd_enabled: bool,
    pub font_family: String,
    pub encoding: String,
}

/// Generated UI state placeholder for `Ui::SPrefsMediaLibrary`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SPrefsMediaLibraryUi {
    pub enabled: bool,
    pub indexed_folders: Vec<String>,
    pub banned_folders: Vec<String>,
}

/// Simple Preferences panel (`SPrefsPanel`).
#[derive(Debug, Clone, PartialEq)]
pub struct SPrefsPanel {
    number: SPrefsCategory,
    controls: Vec<ConfigControl>,
    audio_control_groups: HashMap<String, AudioControlGroup>,
    qs_filter: Vec<String>,
    radio_group_selected: Option<usize>,
    layout_images_selected: Option<usize>,
    lang: Option<String>,
    ml_folders_editor: Vec<String>,
    ml_banned_folders_editor: Vec<String>,
    list_asso: Vec<FileAssociationItem>,
    is_applied: bool,
    resetters: Vec<PropertyResetter>,
    pub interface_ui: SPrefsInterfaceUi,
    pub video_ui: SPrefsVideoUi,
    pub audio_ui: SPrefsAudioUi,
    pub input_codec_ui: SPrefsInputAndCodecsUi,
    pub subtitles_ui: SPrefsSubtitlesUi,
    pub medialib_ui: SPrefsMediaLibraryUi,
}

impl SPrefsPanel {
    /// Creates a panel for the given Simple Preferences category (`SPrefsPanel(qt_intf_t*, QWidget*, int)`).
    pub fn new(category: SPrefsCategory) -> Self {
        Self {
            number: category,
            controls: Vec::new(),
            audio_control_groups: HashMap::new(),
            qs_filter: Vec::new(),
            radio_group_selected: None,
            layout_images_selected: None,
            lang: None,
            ml_folders_editor: Vec::new(),
            ml_banned_folders_editor: Vec::new(),
            list_asso: Vec::new(),
            is_applied: false,
            resetters: Vec::new(),
            interface_ui: SPrefsInterfaceUi::default(),
            video_ui: SPrefsVideoUi::default(),
            audio_ui: SPrefsAudioUi::default(),
            input_codec_ui: SPrefsInputAndCodecsUi::default(),
            subtitles_ui: SPrefsSubtitlesUi::default(),
            medialib_ui: SPrefsMediaLibraryUi::default(),
        }
    }

    /// Returns the category index associated with this panel.
    pub const fn category(&self) -> SPrefsCategory {
        self.number
    }

    /// Returns whether `apply()` has been committed.
    pub const fn is_applied(&self) -> bool {
        self.is_applied
    }

    /// Returns the bound preference controls.
    pub fn controls(&self) -> &[ConfigControl] {
        &self.controls
    }

    /// Registers a generic UI-backed preference control (`configGeneric`).
    pub fn config_generic(
        &mut self,
        option: impl Into<String>,
        kind: ConfigControlKind,
        label: Option<WidgetHandle>,
        widget: Option<WidgetHandle>,
        initial: VlcValue,
    ) {
        let mut ctrl = ConfigControl::new(option, kind, initial, true);
        ctrl.label = label;
        ctrl.widget = widget;
        self.controls.push(ctrl);
    }

    /// Registers a generic non-UI preference control (`configGenericNoUi`).
    pub fn config_generic_no_ui(
        &mut self,
        option: impl Into<String>,
        kind: ConfigControlKind,
        label: Option<WidgetHandle>,
        widget: Option<WidgetHandle>,
        initial: VlcValue,
    ) {
        let mut ctrl = ConfigControl::new(option, kind, initial, false);
        ctrl.label = label;
        ctrl.widget = widget;
        self.controls.push(ctrl);
    }

    /// Registers a boolean checkbox/button control (`configBool`).
    pub fn config_bool(
        &mut self,
        option: impl Into<String>,
        widget: Option<WidgetHandle>,
        initial: bool,
    ) {
        self.config_generic(
            option,
            ConfigControlKind::Bool,
            None,
            widget,
            VlcValue::Bool(initial),
        );
    }

    /// Registers a file picker preference control (`configGenericFile`).
    pub fn config_generic_file(
        &mut self,
        option: impl Into<String>,
        label: Option<WidgetHandle>,
        widget: Option<WidgetHandle>,
        button: Option<WidgetHandle>,
        initial: impl Into<String>,
    ) {
        let mut ctrl = ConfigControl::new(
            option,
            ConfigControlKind::File,
            VlcValue::String(initial.into()),
            true,
        );
        ctrl.label = label;
        ctrl.widget = widget;
        ctrl.button = button;
        self.controls.push(ctrl);
    }

    /// Updates a staged control value by option name.
    pub fn set_control_value(&mut self, option: &str, value: VlcValue) -> VlcResult<()> {
        let ctrl = self
            .controls
            .iter_mut()
            .find(|c| c.option == option)
            .ok_or_else(|| VlcError::NoVar)?;
        ctrl.set_value(value);
        Ok(())
    }

    /// Registers an audio output `AudioControlGroup` under `module_name`.
    pub fn register_audio_control_group(
        &mut self,
        module_name: impl Into<String>,
        group: AudioControlGroup,
    ) {
        self.audio_control_groups.insert(module_name.into(), group);
    }

    /// Applies all staged controls and persists language/media-library changes (`SPrefsPanel::apply`).
    pub fn apply(&mut self, store: &mut PrefsStore) -> usize {
        let mut applied_count = 0usize;
        for ctrl in &mut self.controls {
            if ctrl.dirty {
                ctrl.apply(store);
                applied_count += 1;
            }
        }
        if self.number == SPrefsCategory::Interface {
            self.save_lang(store);
        }
        if self.number == SPrefsCategory::MediaLibrary {
            self.config_ml(store);
        }
        self.is_applied = true;
        applied_count
    }

    /// Records a property resetter before an immediate change (`m_resetters`).
    pub fn record_resetter(&mut self, option: impl Into<String>, store: &PrefsStore) {
        self.resetters.push(PropertyResetter::capture(option, store));
    }

    /// Reverts immediate-apply properties on cancel when `!is_applied` (`SPrefsPanel::clean`).
    pub fn clean(&mut self, store: &mut PrefsStore) -> usize {
        if self.is_applied {
            return 0;
        }
        let mut reverted = 0usize;
        for resetter in self.resetters.iter_mut().rev() {
            if !resetter.reverted {
                resetter.revert(store);
                reverted += 1;
            }
        }
        reverted
    }

    /// Clears pending language override (`SPrefsPanel::cleanLang`).
    pub fn clean_lang(&mut self) {
        self.lang = None;
    }

    /// Persists the selected UI language if changed (`SPrefsPanel::saveLang`).
    pub fn save_lang(&mut self, store: &mut PrefsStore) {
        if let Some(lang) = &self.lang {
            store.set("language", VlcValue::String(lang.clone()));
            self.interface_ui.lang_code = lang.clone();
        }
    }

    /// Slot `lastfm_Changed(int)`: toggles Last.fm scrobbler filter state.
    pub fn lastfm_changed(&mut self, state: i32) {
        self.audio_ui.lastfm_enabled = state != 0;
        if self.audio_ui.lastfm_enabled {
            if !self.qs_filter.iter().any(|f| f == "audioscrobbler") {
                self.qs_filter.push(String::from("audioscrobbler"));
            }
        } else {
            self.qs_filter.retain(|f| f != "audioscrobbler");
        }
    }

    /// Slot `updateAudioOptions(int)`: displays only controls for the selected audio output.
    pub fn update_audio_options(&mut self, selected_output: &str) {
        self.audio_ui.output_module = selected_output.to_string();
        for (name, group) in &mut self.audio_control_groups {
            group.set_visible(name == selected_output);
        }
    }

    /// Returns an immutable reference to an audio control group by module name.
    pub fn audio_control_group(&self, module_name: &str) -> Option<&AudioControlGroup> {
        self.audio_control_groups.get(module_name)
    }

    /// Slot `updateAudioVolume(int)`: clamps and stores the default audio volume (0..=200%).
    pub fn update_audio_volume(&mut self, volume: i32) {
        self.audio_ui.volume = volume.clamp(0, 200);
    }

    /// Slot `langChanged(int)`: stages a language code change.
    pub fn lang_changed(&mut self, lang_code: Option<&str>) {
        self.lang = lang_code.map(ToOwned::to_owned);
    }

    /// Slot `imageLayoutClick(QAbstractButton*)`: selects an image-based layout option.
    pub fn image_layout_click(&mut self, layout_id: usize) {
        self.layout_images_selected = Some(layout_id);
        self.interface_ui.image_layout_id = layout_id;
    }

    /// Slot `handleLayoutChange(int)`: updates the active interface layout index.
    pub fn handle_layout_change(&mut self, layout_index: i32) {
        self.interface_ui.layout_index = layout_index;
        self.radio_group_selected = usize::try_from(layout_index).ok();
    }

    /// Slot `updateLayoutSelection()`: synchronizes radio and image layout selection indices.
    pub fn update_layout_selection(&mut self) {
        if let Ok(idx) = usize::try_from(self.interface_ui.layout_index) {
            self.radio_group_selected = Some(idx);
            self.layout_images_selected = Some(idx);
            self.interface_ui.image_layout_id = idx;
        }
    }

    /// Adds a file-association entry (`addType`), returning `false` on empty extension or duplicate.
    pub fn add_type(&mut self, ext: &str, category: &str, checked: bool) -> bool {
        let normalized = ext.trim();
        if normalized.is_empty()
            || self
                .list_asso
                .iter()
                .any(|item| item.extension.eq_ignore_ascii_case(normalized))
        {
            return false;
        }
        self.list_asso.push(FileAssociationItem {
            extension: normalized.to_string(),
            category: category.to_string(),
            checked,
        });
        true
    }

    /// Slot `assoDialog()`: returns the current file-association entries for presentation.
    pub fn asso_dialog(&self) -> &[FileAssociationItem] {
        &self.list_asso
    }

    /// Slot `updateCheckBoxes(QTreeWidgetItem*, int)`: updates checked state for all entries in `category`.
    pub fn update_check_boxes(&mut self, category: &str, checked: bool) {
        for item in &mut self.list_asso {
            if item.category == category {
                item.checked = checked;
            }
        }
    }

    /// Slot `saveAsso()`: persists checked file extensions into `store`.
    pub fn save_asso(&self, store: &mut PrefsStore) {
        let enabled: Vec<&str> = self
            .list_asso
            .iter()
            .filter(|item| item.checked)
            .map(|item| item.extension.as_str())
            .collect();
        store.set(
            "qt-file-associations",
            VlcValue::String(enabled.join(",")),
        );
    }

    /// Slot `MLaddNewFolder()`: appends a folder to the indexed media-library list if not present.
    pub fn ml_add_new_folder(&mut self, folder: impl Into<String>) -> bool {
        let folder = folder.into();
        if folder.is_empty() || self.ml_folders_editor.contains(&folder) {
            return false;
        }
        self.ml_folders_editor.push(folder.clone());
        self.medialib_ui.indexed_folders.push(folder);
        true
    }

    /// Slot `MLBanFolder()`: appends a folder to the banned media-library list if not present.
    pub fn ml_ban_folder(&mut self, folder: impl Into<String>) -> bool {
        let folder = folder.into();
        if folder.is_empty() || self.ml_banned_folders_editor.contains(&folder) {
            return false;
        }
        self.ml_banned_folders_editor.push(folder.clone());
        self.medialib_ui.banned_folders.push(folder);
        true
    }

    /// Slot `configML()`: persists media-library folder configuration into `store`.
    pub fn config_ml(&mut self, store: &mut PrefsStore) {
        store.set("ml-folders", VlcValue::String(self.ml_folders_editor.join(";")));
        store.set(
            "ml-banned-folders",
            VlcValue::String(self.ml_banned_folders_editor.join(";")),
        );
    }

    /// Slot `changeStyle()`: updates the active Qt/interface style name.
    pub fn change_style(&mut self, style: impl Into<String>) {
        self.interface_ui.style_name = style.into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_and_caching_constants_match_upstream() {
        assert_eq!(SPREFS_DEFAULT_CAT, SPrefsCategory::Interface);
        assert_eq!(SPREFS_MAX, 7);
        assert_eq!(SPrefsCategory::from_index(4).unwrap(), SPrefsCategory::InputAndCodecs);
        assert!(SPrefsCategory::from_index(SPREFS_MAX).is_err());

        assert_eq!(CachingPreset::from_ms(300), CachingPreset::Normal);
        assert_eq!(CachingPreset::from_ms(750), CachingPreset::Custom);
        assert_eq!(CachingPreset::High.as_vlc_tick(), vlc_tick_from_ms(500));
    }

    #[test]
    fn cat_list_tracks_valid_panel_switches() {
        let mut list = SPrefsCatList::new();
        assert_eq!(list.current_category(), SPrefsCategory::Interface);
        assert_eq!(list.switch_panel(SPREFS_AUDIO).unwrap(), SPrefsCategory::Audio);
        // Switching to the same panel does not emit a duplicate transition.
        assert_eq!(list.switch_panel(SPREFS_AUDIO).unwrap(), SPrefsCategory::Audio);
        assert_eq!(
            list.selection_history(),
            &[SPrefsCategory::Interface, SPrefsCategory::Audio]
        );
        assert!(list.switch_panel(99).is_err());
    }

    #[test]
    fn audio_control_groups_toggle_visibility_exclusively() {
        let mut panel = SPrefsPanel::new(SPrefsCategory::Audio);
        panel.register_audio_control_group(
            "alsa",
            AudioControlGroup::new(
                Some(WidgetHandle::new("alsaLabel")),
                Some(WidgetHandle::new("alsaDevice")),
                None,
            ),
        );
        panel.register_audio_control_group(
            "pulse",
            AudioControlGroup::new(
                Some(WidgetHandle::new("pulseLabel")),
                Some(WidgetHandle::new("pulseSink")),
                Some(WidgetHandle::new("pulseReset")),
            ),
        );

        panel.update_audio_options("pulse");
        assert!(!panel.audio_control_group("alsa").unwrap().is_visible());
        assert!(panel.audio_control_group("pulse").unwrap().is_visible());

        panel.update_audio_volume(350);
        assert_eq!(panel.audio_ui.volume, 200);
    }

    #[test]
    fn immediate_property_resetter_reverts_on_cancel_but_not_after_apply() {
        let mut store = PrefsStore::new();
        store.set("qt-bgcone", VlcValue::Bool(true));

        let mut panel = SPrefsPanel::new(SPrefsCategory::Interface);
        panel.record_resetter("qt-bgcone", &store);
        store.set("qt-bgcone", VlcValue::Bool(false));
        panel.record_resetter("qt-new-opt", &store);
        store.set("qt-new-opt", VlcValue::Int(42));

        assert_eq!(panel.clean(&mut store), 2);
        assert_eq!(store.get("qt-bgcone"), Some(&VlcValue::Bool(true)));
        assert_eq!(store.get("qt-new-opt"), None);

        let mut applied_panel = SPrefsPanel::new(SPrefsCategory::Interface);
        applied_panel.config_bool("qt-bgcone", None, true);
        applied_panel.set_control_value("qt-bgcone", VlcValue::Bool(false)).unwrap();
        applied_panel.lang_changed(Some("fr"));
        applied_panel.record_resetter("qt-bgcone", &store);
        assert_eq!(applied_panel.apply(&mut store), 1);
        assert_eq!(applied_panel.clean(&mut store), 0);
        assert_eq!(store.get("qt-bgcone"), Some(&VlcValue::Bool(false)));
        assert_eq!(store.get("language"), Some(&VlcValue::String("fr".into())));
    }

    #[test]
    fn file_associations_and_media_library_folders_work() {
        let mut panel = SPrefsPanel::new(SPrefsCategory::MediaLibrary);
        assert!(panel.ml_add_new_folder("/media/music"));
        assert!(!panel.ml_add_new_folder("/media/music"));
        assert!(panel.ml_ban_folder("/media/tmp"));

        assert!(panel.add_type(".mkv", "Video", false));
        assert!(panel.add_type(".mp4", "Video", false));
        assert!(!panel.add_type(".MKV", "Video", true));
        panel.update_check_boxes("Video", true);

        let mut store = PrefsStore::new();
        panel.apply(&mut store);
        panel.save_asso(&mut store);

        assert_eq!(
            store.get("ml-folders"),
            Some(&VlcValue::String("/media/music".into()))
        );
        assert_eq!(
            store.get("ml-banned-folders"),
            Some(&VlcValue::String("/media/tmp".into()))
        );
        assert_eq!(
            store.get("qt-file-associations"),
            Some(&VlcValue::String(".mkv,.mp4".into()))
        );
    }
}
