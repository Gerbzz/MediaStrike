//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/preferences/VLCSubtitlesPreferencesController.m`
//! (with interface declarations from `VLCSubtitlesPreferencesController.h` and
//! control-helper semantics from `VLCPreferencesControlHelper.m`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/preferences/VLCSubtitlesPreferencesController.m`
//! - Copyright (C) 2008-2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, David Fuhrmann, Serhii Bykov
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (project crate license: LGPL-2.1-or-later)

use std::collections::HashMap;

#[allow(unused_imports)]
use crate::prelude::*;

/// Upstream VLC configuration keys used by `VLCSubtitlesPreferencesController`.
pub const OPT_OSD: &str = "osd";
pub const OPT_SUBSDEC_ENCODING: &str = "subsdec-encoding";
pub const OPT_SUB_LANGUAGE: &str = "sub-language";
pub const OPT_FREETYPE_FONT: &str = "freetype-font";
pub const OPT_FREETYPE_COLOR: &str = "freetype-color";
pub const OPT_SUB_TEXT_SCALE: &str = "sub-text-scale";
pub const OPT_FREETYPE_OPACITY: &str = "freetype-opacity";
pub const OPT_FREETYPE_BOLD: &str = "freetype-bold";
pub const OPT_FREETYPE_OUTLINE_COLOR: &str = "freetype-outline-color";
pub const OPT_FREETYPE_OUTLINE_THICKNESS: &str = "freetype-outline-thickness";

/// Upstream localized control strings set in `-[VLCSubtitlesPreferencesController setupControls]`.
pub const LABEL_ENCODING: &str = "Default Encoding";
pub const LABEL_FONT_BOX: &str = "Display Settings";
pub const LABEL_FONT_BUTTON: &str = "Choose...";
pub const LABEL_FONT_COLOR: &str = "Font color";
pub const LABEL_FONT_SIZE: &str = "Font size";
pub const LABEL_FONT: &str = "Font";
pub const LABEL_LANG_BOX: &str = "Subtitle languages";
pub const LABEL_LANG: &str = "Preferred subtitle language";
pub const LABEL_OSD_BOX: &str = "On Screen Display";
pub const LABEL_OSD_CHECKBOX: &str = "Enable OSD";
pub const LABEL_OPACITY: &str = "Opacity";
pub const LABEL_FORCE_BOLD: &str = "Force bold";
pub const LABEL_OUTLINE_COLOR: &str = "Outline color";
pub const LABEL_OUTLINE_THICKNESS: &str = "Outline thickness";

/// Maximum raw freetype opacity value (`0..=255`).
pub const OPACITY_MAX_RAW: f64 = 255.0;

/// Maximum UI opacity percentage (`0..=100`).
pub const OPACITY_MAX_PERCENT: f64 = 100.0;

/// Divisor applied to `sub-text-scale` integer values (`100` -> `1.00x`).
pub const FONT_SCALE_DIVISOR: f64 = 100.0;

/// Base system font size used when converting fonts in `changeFont:`.
pub const DEFAULT_SYSTEM_FONT_SIZE: f64 = 12.0;

/// AppKit `NSFontPanelFaceModeMask` bit (`1 << 0`).
pub const FONT_PANEL_FACE_MODE_MASK: u32 = 1 << 0;

/// AppKit `NSFontPanelCollectionModeMask` bit (`1 << 2`).
pub const FONT_PANEL_COLLECTION_MODE_MASK: u32 = 1 << 2;

/// Bitmask mirroring `NSFontPanelModeMask`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct FontPanelModeMask(pub u32);

impl FontPanelModeMask {
    /// Creates a new `FontPanelModeMask` from raw mode bits.
    pub const fn new(bits: u32) -> Self {
        Self(bits)
    }

    /// Returns the underlying mode mask bits.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if all bits in `other` are set.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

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

/// Pure-Rust representation of a push `NSButton`.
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

/// Pure-Rust representation of an `NSButton` checkbox control.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CheckboxControl {
    pub title: String,
    pub state: ControlState,
    pub tool_tip: Option<String>,
    pub enabled: bool,
}

impl Default for CheckboxControl {
    fn default() -> Self {
        Self {
            title: String::new(),
            state: ControlState::Off,
            tool_tip: None,
            enabled: true,
        }
    }
}

/// Pure-Rust representation of a static label `NSTextField`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LabelControl {
    pub string_value: String,
}

/// Pure-Rust representation of an editable or formatted `NSTextField`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TextFieldControl {
    pub string_value: String,
    pub tool_tip: Option<String>,
    pub enabled: bool,
}

impl Default for TextFieldControl {
    fn default() -> Self {
        Self {
            string_value: String::new(),
            tool_tip: None,
            enabled: true,
        }
    }
}

/// Pure-Rust representation of an integer-valued `NSTextField` or `NSSlider`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IntValueControl {
    pub int_value: i32,
    pub tool_tip: Option<String>,
    pub enabled: bool,
}

impl Default for IntValueControl {
    fn default() -> Self {
        Self {
            int_value: 0,
            tool_tip: None,
            enabled: true,
        }
    }
}

/// An entry in a string-list `NSPopUpButton` (including separator entries).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct StringPopUpItem {
    pub title: String,
    pub value: Option<String>,
    pub is_separator: bool,
}

impl StringPopUpItem {
    /// Creates a selectable string-list item.
    pub fn option(title: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            value: Some(value.into()),
            is_separator: false,
        }
    }

    /// Creates a menu separator item matching `+[NSMenuItem separatorItem]`.
    pub fn separator() -> Self {
        Self {
            title: String::new(),
            value: None,
            is_separator: true,
        }
    }
}

/// Pure-Rust representation of an `NSPopUpButton` backed by a VLC string list.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct StringPopUpButtonControl {
    pub items: Vec<StringPopUpItem>,
    pub selected_index: Option<usize>,
    pub tool_tip: Option<String>,
    pub enabled: bool,
}

impl Default for StringPopUpButtonControl {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            selected_index: None,
            tool_tip: None,
            enabled: true,
        }
    }
}

impl StringPopUpButtonControl {
    /// Returns the represented string value of the currently selected item, if any.
    pub fn selected_value(&self) -> Option<&str> {
        self.selected_index
            .and_then(|idx| self.items.get(idx))
            .filter(|item| !item.is_separator)
            .and_then(|item| item.value.as_deref())
    }

    /// Selects the first non-separator item whose `value` equals `target`.
    pub fn select_by_value(&mut self, target: &str) -> bool {
        if let Some(pos) = self
            .items
            .iter()
            .position(|item| !item.is_separator && item.value.as_deref() == Some(target))
        {
            self.selected_index = Some(pos);
            true
        } else {
            false
        }
    }
}

/// An entry in an integer-list `NSPopUpButton`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct IntPopUpItem {
    pub title: String,
    pub value: i64,
}

impl IntPopUpItem {
    /// Creates an integer-list popup item.
    pub fn new(title: impl Into<String>, value: i64) -> Self {
        Self {
            title: title.into(),
            value,
        }
    }
}

/// Pure-Rust representation of an `NSPopUpButton` backed by a VLC integer list.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IntPopUpButtonControl {
    pub items: Vec<IntPopUpItem>,
    pub selected_index: Option<usize>,
    pub tool_tip: Option<String>,
    pub enabled: bool,
}

impl Default for IntPopUpButtonControl {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            selected_index: None,
            tool_tip: None,
            enabled: true,
        }
    }
}

impl IntPopUpButtonControl {
    /// Returns the represented integer value of the currently selected item, if any.
    pub fn selected_value(&self) -> Option<i64> {
        self.selected_index
            .and_then(|idx| self.items.get(idx))
            .map(|item| item.value)
    }

    /// Selects the first item whose `value` matches `target`.
    pub fn select_by_value(&mut self, target: i64) -> bool {
        if let Some(pos) = self.items.iter().position(|item| item.value == target) {
            self.selected_index = Some(pos);
            true
        } else {
            false
        }
    }
}

/// Font description mirroring `NSFont` name + point size.
#[derive(Debug, Clone, PartialEq)]
pub struct FontDescriptor {
    pub name: String,
    pub size: f64,
}

impl FontDescriptor {
    /// Creates a font descriptor with the specified name and point size.
    pub fn new(name: impl Into<String>, size: f64) -> Self {
        Self {
            name: name.into(),
            size,
        }
    }
}

/// Pure-Rust state tracking `NSFontManager` / `NSFontPanel` interactions.
#[derive(Debug, Clone, PartialEq)]
pub struct FontPanelState {
    pub is_open: bool,
    pub selected_font: Option<FontDescriptor>,
    pub is_multiple: bool,
    pub target_assigned: bool,
    pub delegate_assigned: bool,
    pub valid_modes: FontPanelModeMask,
}

impl Default for FontPanelState {
    fn default() -> Self {
        Self {
            is_open: false,
            selected_font: None,
            is_multiple: false,
            target_assigned: false,
            delegate_assigned: false,
            valid_modes: FontPanelModeMask::new(
                FONT_PANEL_FACE_MODE_MASK | FONT_PANEL_COLLECTION_MODE_MASK,
            ),
        }
    }
}

/// Identifies the control that triggered `osd_setting_changed`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SubtitlesControlSender {
    EncodingPopup,
    FontButton,
    FontColorPopup,
    FontTextField,
    FontSizeSlider,
    LangTextField,
    OpacityTextField,
    OpacitySlider,
    OutlineColorPopup,
    OutlineThicknessPopup,
    ForceBoldCheckbox,
    OsdCheckbox,
    FontChange,
    Other,
}

/// Lifecycle contract matching Objective-C `@protocol VLCSimplePreferencesPane`.
pub trait VlcSimplePreferencesPane {
    fn setup_controls(&mut self);
    fn reset_controls(&mut self, backend: &dyn SubtitlesPreferencesBackend);
    fn save_changed_settings(&mut self, backend: &mut dyn SubtitlesPreferencesBackend);
}

/// Abstraction over VLC configuration queries/mutations and choice lists
/// (`vlc_configuration.h` and `VLCPreferencesControlHelper`).
pub trait SubtitlesPreferencesBackend {
    /// Mirrors `config_GetInt(name)`.
    fn config_get_int(&self, name: &str) -> i64;
    /// Mirrors `config_PutInt(name, val)`.
    fn config_put_int(&mut self, name: &str, val: i64);
    /// Mirrors `config_GetPsz(name)`.
    fn config_get_psz(&self, name: &str) -> Option<String>;
    /// Mirrors `config_PutPsz(name, val)`.
    fn config_put_psz(&mut self, name: &str, val: &str);
    /// Mirrors `config_GetLabel(name)`.
    fn config_get_label(&self, name: &str) -> Option<String>;
    /// Mirrors `p_item->psz_longtext` from `config_FindConfig(name)`.
    fn config_get_longtext(&self, name: &str) -> Option<String>;
    /// Mirrors `config_GetPszChoices(name, &values, &texts)`.
    fn config_get_psz_choices(&self, name: &str) -> Option<Vec<StringPopUpItem>>;
    /// Mirrors `config_GetIntChoices(name, &values, &texts)`.
    fn config_get_int_choices(&self, name: &str) -> Option<Vec<IntPopUpItem>>;

    /// Translates localization keys (`_NS(...)`). Defaults to returning the key verbatim.
    fn localized(&self, key: &str) -> String {
        key.to_owned()
    }
}

/// Deterministic in-memory implementation of [`SubtitlesPreferencesBackend`] for
/// headless execution and unit tests.
#[derive(Debug, Clone, Default)]
pub struct InMemorySubtitlesPreferencesStore {
    pub configs: HashMap<String, VlcValue>,
    pub labels: HashMap<String, String>,
    pub longtexts: HashMap<String, String>,
    pub psz_choices: HashMap<String, Vec<StringPopUpItem>>,
    pub int_choices: HashMap<String, Vec<IntPopUpItem>>,
}

impl InMemorySubtitlesPreferencesStore {
    /// Creates an in-memory store populated with standard VLC subtitle/OSD defaults.
    pub fn with_vlc_defaults() -> Self {
        let mut store = Self::default();
        store.configs.insert(OPT_OSD.to_owned(), VlcValue::Int(1));
        store
            .configs
            .insert(OPT_SUBSDEC_ENCODING.to_owned(), VlcValue::String(String::new()));
        store
            .configs
            .insert(OPT_SUB_LANGUAGE.to_owned(), VlcValue::String(String::new()));
        store
            .configs
            .insert(OPT_FREETYPE_FONT.to_owned(), VlcValue::String("Arial".to_owned()));
        store
            .configs
            .insert(OPT_FREETYPE_COLOR.to_owned(), VlcValue::Int(0x00FF_FFFF));
        store
            .configs
            .insert(OPT_SUB_TEXT_SCALE.to_owned(), VlcValue::Int(100));
        store
            .configs
            .insert(OPT_FREETYPE_OPACITY.to_owned(), VlcValue::Int(255));
        store
            .configs
            .insert(OPT_FREETYPE_BOLD.to_owned(), VlcValue::Int(0));
        store
            .configs
            .insert(OPT_FREETYPE_OUTLINE_COLOR.to_owned(), VlcValue::Int(0x0000_0000));
        store
            .configs
            .insert(OPT_FREETYPE_OUTLINE_THICKNESS.to_owned(), VlcValue::Int(4));

        store
            .labels
            .insert(OPT_FREETYPE_OPACITY.to_owned(), "Opacity".to_owned());
        store
            .labels
            .insert(OPT_OSD.to_owned(), "On Screen Display".to_owned());
        store
            .labels
            .insert(OPT_SUB_LANGUAGE.to_owned(), "Subtitle language".to_owned());
        store
            .labels
            .insert(OPT_FREETYPE_FONT.to_owned(), "Font".to_owned());
        store
            .labels
            .insert(OPT_FREETYPE_BOLD.to_owned(), "Force bold".to_owned());

        store.psz_choices.insert(
            OPT_SUBSDEC_ENCODING.to_owned(),
            vec![
                StringPopUpItem::option("Default (Windows-1252)", ""),
                StringPopUpItem::separator(),
                StringPopUpItem::option("Universal (UTF-8)", "UTF-8"),
                StringPopUpItem::option("Western European (ISO-8859-1)", "ISO-8859-1"),
            ],
        );

        let colors = vec![
            IntPopUpItem::new("Black", 0x0000_0000),
            IntPopUpItem::new("White", 0x00FF_FFFF),
            IntPopUpItem::new("Yellow", 0x00FF_FF00),
        ];
        store
            .int_choices
            .insert(OPT_FREETYPE_COLOR.to_owned(), colors.clone());
        store
            .int_choices
            .insert(OPT_FREETYPE_OUTLINE_COLOR.to_owned(), colors);

        store.int_choices.insert(
            OPT_FREETYPE_OUTLINE_THICKNESS.to_owned(),
            vec![
                IntPopUpItem::new("None", 0),
                IntPopUpItem::new("Thin", 2),
                IntPopUpItem::new("Normal", 4),
                IntPopUpItem::new("Thick", 6),
            ],
        );

        store
    }

    /// Reads a typed config value if present, returning [`VlcError::NoVar`] otherwise.
    pub fn get_config_value(&self, name: &str) -> VlcResult<&VlcValue> {
        self.configs.get(name).ok_or(VlcError::NoVar)
    }
}

impl SubtitlesPreferencesBackend for InMemorySubtitlesPreferencesStore {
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

    fn config_get_label(&self, name: &str) -> Option<String> {
        self.labels.get(name).cloned()
    }

    fn config_get_longtext(&self, name: &str) -> Option<String> {
        self.longtexts.get(name).cloned()
    }

    fn config_get_psz_choices(&self, name: &str) -> Option<Vec<StringPopUpItem>> {
        self.psz_choices.get(name).cloned()
    }

    fn config_get_int_choices(&self, name: &str) -> Option<Vec<IntPopUpItem>> {
        self.int_choices.get(name).cloned()
    }
}

/// Converts raw `freetype-opacity` (`0..=255`) into UI percentage (`0..=100`),
/// matching `config_GetInt("freetype-opacity") * 100.0 / 255.0 + 0.5`.
pub fn opacity_raw_to_percent(raw: i64) -> i32 {
    ((raw as f64) * OPACITY_MAX_PERCENT / OPACITY_MAX_RAW + 0.5) as i32
}

/// Converts UI opacity percentage (`0..=100`) into raw `freetype-opacity` (`0..=255`),
/// matching `[_opacityTextField intValue] * 255.0 / 100.0 + 0.5`.
pub fn opacity_percent_to_raw(percent: i32) -> i64 {
    ((percent as f64) * OPACITY_MAX_RAW / OPACITY_MAX_PERCENT + 0.5) as i64
}

/// Formats `sub-text-scale` integer value into display text (e.g. `100` -> `"1.00x"`),
/// matching `[NSString stringWithFormat:@"%.2fx", _fontSizeSlider.intValue / 100.]`.
pub fn format_font_scale(scale: i32) -> String {
    format!("{:.2}x", (scale as f64) / FONT_SCALE_DIVISOR)
}

/// Controller for the macOS Subtitles & OSD simple preferences pane
/// (`VLCSubtitlesPreferencesController`).
#[derive(Debug, Clone, Default)]
pub struct VlcSubtitlesPreferencesController {
    pub encoding_popup: StringPopUpButtonControl,
    pub encoding_label: LabelControl,
    pub font_box: BoxControl,
    pub font_button: ButtonControl,
    pub font_color_popup: IntPopUpButtonControl,
    pub font_color_label: LabelControl,
    pub font_text_field: TextFieldControl,
    pub font_size_slider: IntValueControl,
    pub font_size_text_field: TextFieldControl,
    pub font_size_label: LabelControl,
    pub font_label: LabelControl,
    pub lang_box: BoxControl,
    pub lang_text_field: TextFieldControl,
    pub lang_label: LabelControl,
    pub opacity_label: LabelControl,
    pub opacity_text_field: IntValueControl,
    pub opacity_slider: IntValueControl,
    pub outline_color_popup: IntPopUpButtonControl,
    pub outline_color_label: LabelControl,
    pub outline_thickness_popup: IntPopUpButtonControl,
    pub outline_thickness_label: LabelControl,
    pub forcebold_checkbox: CheckboxControl,
    pub osd_box: BoxControl,
    pub osd_checkbox: CheckboxControl,
    pub font_panel: FontPanelState,
    osd_setting_changed: bool,
}

impl VlcSubtitlesPreferencesController {
    /// Creates a new `VlcSubtitlesPreferencesController` with default control states.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` if any OSD/subtitle setting was modified since the last save.
    pub const fn is_dirty(&self) -> bool {
        self.osd_setting_changed
    }

    /// Updates control titles using the backend's localization function (mirrors `setupControls`).
    pub fn setup_controls_with_backend(&mut self, backend: &dyn SubtitlesPreferencesBackend) {
        self.encoding_label.string_value = backend.localized(LABEL_ENCODING);
        self.font_box.title = backend.localized(LABEL_FONT_BOX);
        self.font_button.title = backend.localized(LABEL_FONT_BUTTON);
        self.font_color_label.string_value = backend.localized(LABEL_FONT_COLOR);
        self.font_size_label.string_value = backend.localized(LABEL_FONT_SIZE);
        self.font_label.string_value = backend.localized(LABEL_FONT);
        self.lang_box.title = backend.localized(LABEL_LANG_BOX);
        self.lang_label.string_value = backend.localized(LABEL_LANG);
        self.osd_box.title = backend.localized(LABEL_OSD_BOX);
        self.osd_checkbox.title = backend.localized(LABEL_OSD_CHECKBOX);
        self.opacity_label.string_value = backend.localized(LABEL_OPACITY);
        self.forcebold_checkbox.title = backend.localized(LABEL_FORCE_BOLD);
        self.outline_color_label.string_value = backend.localized(LABEL_OUTLINE_COLOR);
        self.outline_thickness_label.string_value = backend.localized(LABEL_OUTLINE_THICKNESS);
    }

    /// Mirrors `- (IBAction)osdSettingChanged:(id)sender`.
    pub fn osd_setting_changed(&mut self, sender: SubtitlesControlSender) {
        match sender {
            SubtitlesControlSender::OpacityTextField => {
                self.opacity_slider.int_value = self.opacity_text_field.int_value;
            }
            SubtitlesControlSender::OpacitySlider => {
                self.opacity_text_field.int_value = self.opacity_slider.int_value;
            }
            SubtitlesControlSender::FontSizeSlider => {
                self.font_size_text_field.string_value =
                    format_font_scale(self.font_size_slider.int_value);
            }
            SubtitlesControlSender::EncodingPopup
            | SubtitlesControlSender::FontButton
            | SubtitlesControlSender::FontColorPopup
            | SubtitlesControlSender::FontTextField
            | SubtitlesControlSender::LangTextField
            | SubtitlesControlSender::OutlineColorPopup
            | SubtitlesControlSender::OutlineThicknessPopup
            | SubtitlesControlSender::ForceBoldCheckbox
            | SubtitlesControlSender::OsdCheckbox
            | SubtitlesControlSender::FontChange
            | SubtitlesControlSender::Other => {}
        }

        self.osd_setting_changed = true;
    }

    /// Mirrors `- (void)controlTextDidChange:(NSNotification *)notification`.
    pub fn control_text_did_change(&mut self) {
        self.osd_setting_changed = true;
    }

    /// Mirrors `- (IBAction)showFontPicker:(id)sender`.
    pub fn show_font_picker(&mut self, backend: &dyn SubtitlesPreferencesBackend) {
        if let Some(font_name) = backend.config_get_psz(OPT_FREETYPE_FONT) {
            self.font_panel.selected_font = Some(FontDescriptor::new(font_name, 0.0));
            self.font_panel.is_multiple = false;
        }
        self.font_panel.target_assigned = true;
        self.font_panel.delegate_assigned = true;
        self.font_panel.valid_modes = self.valid_modes_for_font_panel();
        self.font_panel.is_open = true;
    }

    /// Mirrors `- (void)changeFont:(id)sender`.
    ///
    /// Converts the base `systemFontOfSize(12.0)` to `converted_font_name`, updates
    /// `font_text_field`, and marks settings dirty via `osd_setting_changed`.
    pub fn change_font(&mut self, converted_font_name: &str) {
        let base_font = FontDescriptor::new("System", DEFAULT_SYSTEM_FONT_SIZE);
        let selected_font = FontDescriptor::new(converted_font_name, base_font.size);
        self.font_text_field.string_value = selected_font.name.clone();
        self.font_panel.selected_font = Some(selected_font);
        self.osd_setting_changed(SubtitlesControlSender::FontChange);
    }

    /// Mirrors `- (NSFontPanelModeMask)validModesForFontPanel:(NSFontPanel *)fontPanel`.
    pub const fn valid_modes_for_font_panel(&self) -> FontPanelModeMask {
        FontPanelModeMask::new(FONT_PANEL_FACE_MODE_MASK | FONT_PANEL_COLLECTION_MODE_MASK)
    }

    /// Mirrors `- (void)closeFontPanel`.
    pub fn close_font_panel(&mut self) {
        self.font_panel.is_open = false;
    }

    fn setup_button_for_bool(
        button: &mut CheckboxControl,
        backend: &dyn SubtitlesPreferencesBackend,
        option: &str,
    ) {
        button.state = ControlState::from_int(backend.config_get_int(option));
        button.tool_tip = backend.config_get_label(option);
    }

    fn setup_field_for_option(
        field: &mut TextFieldControl,
        backend: &dyn SubtitlesPreferencesBackend,
        option: &str,
    ) {
        field.string_value = backend.config_get_psz(option).unwrap_or_default();
        field.tool_tip = backend.config_get_label(option);
    }

    fn setup_button_for_string_list(
        popup: &mut StringPopUpButtonControl,
        backend: &dyn SubtitlesPreferencesBackend,
        option: &str,
    ) {
        popup.items.clear();
        popup.selected_index = None;

        if let Some(choices) = backend.config_get_psz_choices(option) {
            for item in choices {
                if item.is_separator || item.title.is_empty() {
                    popup.items.push(StringPopUpItem::separator());
                } else {
                    popup.items.push(item);
                }
            }
            if let Some(current) = backend.config_get_psz(option) {
                popup.select_by_value(&current);
            }
        }

        popup.tool_tip = backend.config_get_longtext(option);
    }

    fn setup_button_for_int_list(
        popup: &mut IntPopUpButtonControl,
        backend: &dyn SubtitlesPreferencesBackend,
        option: &str,
    ) {
        popup.items.clear();
        popup.selected_index = None;

        if let Some(choices) = backend.config_get_int_choices(option) {
            popup.items = choices;
            let current = backend.config_get_int(option);
            popup.select_by_value(current);
        }

        popup.tool_tip = backend.config_get_longtext(option);
    }

    fn save_string_list(
        popup: &StringPopUpButtonControl,
        backend: &mut dyn SubtitlesPreferencesBackend,
        option: &str,
    ) {
        if let Some(val) = popup.selected_value() {
            backend.config_put_psz(option, val);
        }
    }

    fn save_int_list(
        popup: &IntPopUpButtonControl,
        backend: &mut dyn SubtitlesPreferencesBackend,
        option: &str,
    ) {
        if let Some(val) = popup.selected_value() {
            backend.config_put_int(option, val);
        }
    }
}

impl VlcSimplePreferencesPane for VlcSubtitlesPreferencesController {
    /// Mirrors `- (void)setupControls`.
    fn setup_controls(&mut self) {
        self.encoding_label.string_value = LABEL_ENCODING.to_owned();
        self.font_box.title = LABEL_FONT_BOX.to_owned();
        self.font_button.title = LABEL_FONT_BUTTON.to_owned();
        self.font_color_label.string_value = LABEL_FONT_COLOR.to_owned();
        self.font_size_label.string_value = LABEL_FONT_SIZE.to_owned();
        self.font_label.string_value = LABEL_FONT.to_owned();
        self.lang_box.title = LABEL_LANG_BOX.to_owned();
        self.lang_label.string_value = LABEL_LANG.to_owned();
        self.osd_box.title = LABEL_OSD_BOX.to_owned();
        self.osd_checkbox.title = LABEL_OSD_CHECKBOX.to_owned();
        self.opacity_label.string_value = LABEL_OPACITY.to_owned();
        self.forcebold_checkbox.title = LABEL_FORCE_BOLD.to_owned();
        self.outline_color_label.string_value = LABEL_OUTLINE_COLOR.to_owned();
        self.outline_thickness_label.string_value = LABEL_OUTLINE_THICKNESS.to_owned();
    }

    /// Mirrors `- (void)resetControls`.
    fn reset_controls(&mut self, backend: &dyn SubtitlesPreferencesBackend) {
        Self::setup_button_for_bool(&mut self.osd_checkbox, backend, OPT_OSD);

        Self::setup_button_for_string_list(
            &mut self.encoding_popup,
            backend,
            OPT_SUBSDEC_ENCODING,
        );
        Self::setup_field_for_option(&mut self.lang_text_field, backend, OPT_SUB_LANGUAGE);

        Self::setup_field_for_option(&mut self.font_text_field, backend, OPT_FREETYPE_FONT);
        Self::setup_button_for_int_list(&mut self.font_color_popup, backend, OPT_FREETYPE_COLOR);
        self.font_size_slider.int_value = backend.config_get_int(OPT_SUB_TEXT_SCALE) as i32;
        self.font_size_text_field.string_value =
            format_font_scale(self.font_size_slider.int_value);

        let opacity_pct = opacity_raw_to_percent(backend.config_get_int(OPT_FREETYPE_OPACITY));
        self.opacity_text_field.int_value = opacity_pct;
        self.opacity_slider.int_value = opacity_pct;
        let opacity_tooltip = backend.config_get_label(OPT_FREETYPE_OPACITY);
        self.opacity_slider.tool_tip = opacity_tooltip.clone();
        self.opacity_text_field.tool_tip = opacity_tooltip;

        Self::setup_button_for_bool(&mut self.forcebold_checkbox, backend, OPT_FREETYPE_BOLD);
        Self::setup_button_for_int_list(
            &mut self.outline_color_popup,
            backend,
            OPT_FREETYPE_OUTLINE_COLOR,
        );
        Self::setup_button_for_int_list(
            &mut self.outline_thickness_popup,
            backend,
            OPT_FREETYPE_OUTLINE_THICKNESS,
        );
    }

    /// Mirrors `- (void)saveChangedSettings`.
    fn save_changed_settings(&mut self, backend: &mut dyn SubtitlesPreferencesBackend) {
        if !self.osd_setting_changed {
            return;
        }

        backend.config_put_int(OPT_OSD, self.osd_checkbox.state.as_int());

        if self.encoding_popup.selected_index.is_some() {
            Self::save_string_list(&self.encoding_popup, backend, OPT_SUBSDEC_ENCODING);
        } else {
            backend.config_put_psz(OPT_SUBSDEC_ENCODING, "");
        }

        backend.config_put_psz(OPT_SUB_LANGUAGE, &self.lang_text_field.string_value);

        backend.config_put_psz(OPT_FREETYPE_FONT, &self.font_text_field.string_value);
        Self::save_int_list(&self.font_color_popup, backend, OPT_FREETYPE_COLOR);
        backend.config_put_int(
            OPT_SUB_TEXT_SCALE,
            i64::from(self.font_size_slider.int_value),
        );
        backend.config_put_int(
            OPT_FREETYPE_OPACITY,
            opacity_percent_to_raw(self.opacity_text_field.int_value),
        );
        backend.config_put_int(OPT_FREETYPE_BOLD, self.forcebold_checkbox.state.as_int());
        Self::save_int_list(
            &self.outline_color_popup,
            backend,
            OPT_FREETYPE_OUTLINE_COLOR,
        );
        Self::save_int_list(
            &self.outline_thickness_popup,
            backend,
            OPT_FREETYPE_OUTLINE_THICKNESS,
        );

        self.osd_setting_changed = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_setup_controls_sets_upstream_labels() {
        let mut ctrl = VlcSubtitlesPreferencesController::new();
        ctrl.setup_controls();

        assert_eq!(ctrl.encoding_label.string_value, "Default Encoding");
        assert_eq!(ctrl.font_box.title, "Display Settings");
        assert_eq!(ctrl.font_button.title, "Choose...");
        assert_eq!(ctrl.font_color_label.string_value, "Font color");
        assert_eq!(ctrl.font_size_label.string_value, "Font size");
        assert_eq!(ctrl.font_label.string_value, "Font");
        assert_eq!(ctrl.lang_box.title, "Subtitle languages");
        assert_eq!(ctrl.lang_label.string_value, "Preferred subtitle language");
        assert_eq!(ctrl.osd_box.title, "On Screen Display");
        assert_eq!(ctrl.osd_checkbox.title, "Enable OSD");
        assert_eq!(ctrl.opacity_label.string_value, "Opacity");
        assert_eq!(ctrl.forcebold_checkbox.title, "Force bold");
        assert_eq!(ctrl.outline_color_label.string_value, "Outline color");
        assert_eq!(ctrl.outline_thickness_label.string_value, "Outline thickness");
    }

    #[test]
    fn test_reset_controls_populates_values_and_opacity_scale() {
        let mut store = InMemorySubtitlesPreferencesStore::with_vlc_defaults();
        store.config_put_int(OPT_SUB_TEXT_SCALE, 150);
        store.config_put_int(OPT_FREETYPE_OPACITY, 128);
        store.config_put_psz(OPT_SUBSDEC_ENCODING, "UTF-8");
        store.config_put_psz(OPT_SUB_LANGUAGE, "eng");

        let mut ctrl = VlcSubtitlesPreferencesController::new();
        ctrl.setup_controls();
        ctrl.reset_controls(&store);

        assert_eq!(ctrl.osd_checkbox.state, ControlState::On);
        assert_eq!(ctrl.encoding_popup.selected_value(), Some("UTF-8"));
        assert_eq!(ctrl.lang_text_field.string_value, "eng");
        assert_eq!(ctrl.font_text_field.string_value, "Arial");
        assert_eq!(ctrl.font_color_popup.selected_value(), Some(0x00FF_FFFF));
        assert_eq!(ctrl.font_size_slider.int_value, 150);
        assert_eq!(ctrl.font_size_text_field.string_value, "1.50x");
        assert_eq!(ctrl.opacity_text_field.int_value, 50);
        assert_eq!(ctrl.opacity_slider.int_value, 50);
        assert_eq!(ctrl.opacity_slider.tool_tip.as_deref(), Some("Opacity"));
        assert_eq!(ctrl.opacity_text_field.tool_tip.as_deref(), Some("Opacity"));
        assert_eq!(ctrl.forcebold_checkbox.state, ControlState::Off);
        assert_eq!(ctrl.outline_color_popup.selected_value(), Some(0x0000_0000));
        assert_eq!(ctrl.outline_thickness_popup.selected_value(), Some(4));
    }

    #[test]
    fn test_osd_setting_changed_and_save_roundtrip() {
        let mut store = InMemorySubtitlesPreferencesStore::with_vlc_defaults();
        let mut ctrl = VlcSubtitlesPreferencesController::new();
        ctrl.setup_controls();
        ctrl.reset_controls(&store);

        // Clean state: saveChangedSettings must be a no-op.
        ctrl.lang_text_field.string_value = "fra".to_owned();
        ctrl.save_changed_settings(&mut store);
        assert_eq!(store.config_get_psz(OPT_SUB_LANGUAGE).as_deref(), Some(""));

        ctrl.opacity_slider.int_value = 80;
        ctrl.osd_setting_changed(SubtitlesControlSender::OpacitySlider);
        assert_eq!(ctrl.opacity_text_field.int_value, 80);

        ctrl.opacity_text_field.int_value = 50;
        ctrl.osd_setting_changed(SubtitlesControlSender::OpacityTextField);
        assert_eq!(ctrl.opacity_slider.int_value, 50);

        ctrl.font_size_slider.int_value = 125;
        ctrl.osd_setting_changed(SubtitlesControlSender::FontSizeSlider);
        assert_eq!(ctrl.font_size_text_field.string_value, "1.25x");

        ctrl.osd_checkbox.state = ControlState::Off;
        ctrl.forcebold_checkbox.state = ControlState::On;
        assert!(ctrl.encoding_popup.select_by_value("ISO-8859-1"));
        assert!(ctrl.font_color_popup.select_by_value(0x00FF_FF00));
        assert!(ctrl.outline_thickness_popup.select_by_value(6));
        ctrl.control_text_did_change();

        assert!(ctrl.is_dirty());
        ctrl.save_changed_settings(&mut store);
        assert!(!ctrl.is_dirty());

        assert_eq!(store.config_get_int(OPT_OSD), 0);
        assert_eq!(
            store.config_get_psz(OPT_SUBSDEC_ENCODING).as_deref(),
            Some("ISO-8859-1")
        );
        assert_eq!(
            store.config_get_psz(OPT_SUB_LANGUAGE).as_deref(),
            Some("fra")
        );
        assert_eq!(store.config_get_int(OPT_FREETYPE_COLOR), 0x00FF_FF00);
        assert_eq!(store.config_get_int(OPT_SUB_TEXT_SCALE), 125);
        assert_eq!(store.config_get_int(OPT_FREETYPE_OPACITY), 128);
        assert_eq!(store.config_get_int(OPT_FREETYPE_BOLD), 1);
        assert_eq!(store.config_get_int(OPT_FREETYPE_OUTLINE_THICKNESS), 6);
    }

    #[test]
    fn test_unselected_encoding_saves_empty_string_and_font_panel_lifecycle() {
        let mut store = InMemorySubtitlesPreferencesStore::with_vlc_defaults();
        store.config_put_psz(OPT_SUBSDEC_ENCODING, "UNKNOWN-CHARSET");

        let mut ctrl = VlcSubtitlesPreferencesController::new();
        ctrl.setup_controls();
        ctrl.reset_controls(&store);
        assert_eq!(ctrl.encoding_popup.selected_index, None);

        ctrl.show_font_picker(&store);
        assert!(ctrl.font_panel.is_open);
        assert!(ctrl.font_panel.target_assigned);
        assert!(ctrl.font_panel.delegate_assigned);
        assert!(!ctrl.font_panel.is_multiple);
        assert_eq!(
            ctrl.font_panel.selected_font,
            Some(FontDescriptor::new("Arial", 0.0))
        );
        assert_eq!(
            ctrl.valid_modes_for_font_panel(),
            FontPanelModeMask::new(FONT_PANEL_FACE_MODE_MASK | FONT_PANEL_COLLECTION_MODE_MASK)
        );

        ctrl.change_font("Helvetica-Bold");
        assert_eq!(ctrl.font_text_field.string_value, "Helvetica-Bold");
        assert!(ctrl.is_dirty());

        ctrl.close_font_panel();
        assert!(!ctrl.font_panel.is_open);

        ctrl.save_changed_settings(&mut store);
        assert_eq!(
            store.config_get_psz(OPT_SUBSDEC_ENCODING).as_deref(),
            Some("")
        );
        assert_eq!(
            store.config_get_psz(OPT_FREETYPE_FONT).as_deref(),
            Some("Helvetica-Bold")
        );
    }
}
