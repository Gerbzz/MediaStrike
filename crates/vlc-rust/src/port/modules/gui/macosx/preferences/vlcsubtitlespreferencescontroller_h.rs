//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/preferences/VLCSubtitlesPreferencesController.h`.
//!
//! Upstream source: `modules/gui/macosx/preferences/VLCSubtitlesPreferencesController.h`
//! Copyright (C) 2008-2019 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne <fkuehne # videolan dot org>
//!          David Fuhrmann <dfuhrmann # videolan dot org>
//!          Serhii Bykov <esphynox@gmail.com>
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!          (compatible with MediaStrike `LGPL-2.1-or-later` / `GPL-2.0-or-later` provenance)
//!
//! Declares the macOS subtitle & OSD preferences pane controller
//! (`VLCSubtitlesPreferencesController`), its AppKit outlet representations,
//! protocol conformances (`VLCSimplePreferencesPane`, `NSTextFieldDelegate`,
//! `NSWindowDelegate`), and the `osdSettingChanged:`, `showFontPicker:`, and
//! `closeFontPanel` action contracts.

use crate::prelude::*;

/// Minimum subtitle text scale percentage (`sub-text-scale`).
pub const SUB_TEXT_SCALE_MIN: i32 = 10;
/// Maximum subtitle text scale percentage (`sub-text-scale`).
pub const SUB_TEXT_SCALE_MAX: i32 = 500;
/// Default subtitle text scale percentage (`sub-text-scale`).
pub const SUB_TEXT_SCALE_DEFAULT: i32 = 100;

/// Maximum FreeType opacity value (`freetype-opacity`, 0..=255).
pub const FREETYPE_OPACITY_MAX_ALPHA: i32 = 255;

/// Standard AppKit control state (`NSControlStateValue`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NSControlStateValue {
    #[default]
    Off = 0,
    On = 1,
    Mixed = -1,
}

impl NSControlStateValue {
    /// Converts a boolean flag into `On` or `Off`.
    pub const fn from_bool(checked: bool) -> Self {
        if checked { Self::On } else { Self::Off }
    }

    /// Returns `true` when the control state is `On`.
    pub const fn is_on(self) -> bool {
        matches!(self, Self::On)
    }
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

/// Pure-Rust representation of an AppKit `NSButton` (push button or checkbox).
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

    pub fn title(&self) -> &str {
        &self.title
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

/// Pure-Rust representation of an AppKit `NSTextField` (label or editable text box).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NSTextField {
    pub string_value: String,
    pub tool_tip: String,
    pub enabled: bool,
}

impl NSTextField {
    pub fn new() -> Self {
        Self {
            string_value: String::new(),
            tool_tip: String::new(),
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

    pub fn set_tool_tip(&mut self, tip: impl Into<String>) {
        self.tool_tip = tip.into();
    }

    pub fn tool_tip(&self) -> &str {
        &self.tool_tip
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}

/// Menu item entry inside an `NSPopUpButton`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PopUpMenuItem {
    pub title: String,
    pub represented_value: String,
    pub tag: i32,
}

impl PopUpMenuItem {
    pub fn from_string(title: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            represented_value: value.into(),
            tag: 0,
        }
    }

    pub fn from_int(title: impl Into<String>, tag: i32) -> Self {
        Self {
            title: title.into(),
            represented_value: tag.to_string(),
            tag,
        }
    }
}

/// Pure-Rust representation of an AppKit `NSPopUpButton`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NSPopUpButton {
    pub items: Vec<PopUpMenuItem>,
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

    /// Populates the popup menu with string-valued entries.
    pub fn set_string_items(&mut self, items: Vec<(&str, &str)>) {
        self.items = items
            .into_iter()
            .map(|(title, value)| PopUpMenuItem::from_string(title, value))
            .collect();
        self.selected_index = if self.items.is_empty() { None } else { Some(0) };
    }

    /// Populates the popup menu with integer-tagged entries.
    pub fn set_int_items(&mut self, items: Vec<(&str, i32)>) {
        self.items = items
            .into_iter()
            .map(|(title, tag)| PopUpMenuItem::from_int(title, tag))
            .collect();
        self.selected_index = if self.items.is_empty() { None } else { Some(0) };
    }

    /// Mirrors Cocoa `-[NSPopUpButton indexOfSelectedItem]` (`-1` when none selected).
    pub fn index_of_selected_item(&self) -> isize {
        self.selected_index.map_or(-1, |idx| idx as isize)
    }

    /// Clears the current selection.
    pub fn clear_selection(&mut self) {
        self.selected_index = None;
    }

    /// Selects the item whose represented string value or title matches `value`.
    pub fn select_by_string_value(&mut self, value: &str) -> bool {
        if let Some(idx) = self
            .items
            .iter()
            .position(|item| item.represented_value == value || item.title == value)
        {
            self.selected_index = Some(idx);
            true
        } else {
            false
        }
    }

    /// Selects the item matching `tag`.
    pub fn select_item_with_tag(&mut self, tag: i32) -> bool {
        if let Some(idx) = self.items.iter().position(|item| item.tag == tag) {
            self.selected_index = Some(idx);
            true
        } else {
            false
        }
    }

    /// Returns the currently selected item, if any.
    pub fn selected_item(&self) -> Option<&PopUpMenuItem> {
        self.selected_index.and_then(|idx| self.items.get(idx))
    }

    /// Returns the represented string value of the selected item.
    pub fn selected_string_value(&self) -> Option<&str> {
        self.selected_item()
            .map(|item| item.represented_value.as_str())
    }

    /// Returns the integer tag of the selected item.
    pub fn selected_tag(&self) -> Option<i32> {
        self.selected_item().map(|item| item.tag)
    }
}

/// Pure-Rust representation of an AppKit `NSSlider`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NSSlider {
    pub int_value: i32,
    pub min_value: i32,
    pub max_value: i32,
    pub tool_tip: String,
    pub enabled: bool,
}

impl NSSlider {
    pub fn new(min_value: i32, max_value: i32) -> Self {
        Self {
            int_value: min_value,
            min_value,
            max_value,
            tool_tip: String::new(),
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

    pub fn set_tool_tip(&mut self, tip: impl Into<String>) {
        self.tool_tip = tip.into();
    }

    pub fn tool_tip(&self) -> &str {
        &self.tool_tip
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}

/// Bitmask mirroring AppKit `NSFontPanelModeMask`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct NSFontPanelModeMask(pub u32);

impl NSFontPanelModeMask {
    pub const FACE_MODE: Self = Self(1 << 0);
    pub const SIZE_MODE: Self = Self(1 << 1);
    pub const COLLECTION_MODE: Self = Self(1 << 2);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// State of the shared `NSFontPanel` / `NSFontManager` session controlled by
/// `VLCSubtitlesPreferencesController`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FontPanelState {
    pub is_open: bool,
    pub selected_font_name: Option<String>,
    pub valid_modes: NSFontPanelModeMask,
}

/// Protocol mirroring `VLCSimplePreferencesPane` (`VLCSimplePreferencesPane.h`).
pub trait VLCSimplePreferencesPane {
    /// Initializes static labels, boxes, and button titles (`- (void)setupControls`).
    fn setup_controls(&mut self);
    /// Reloads UI controls from stored VLC config (`- (void)resetControls`).
    fn reset_controls(&mut self);
    /// Persists modified UI controls back into VLC config (`- (void)saveChangedSettings`).
    fn save_changed_settings(&mut self);
}

/// Protocol mirroring AppKit `NSTextFieldDelegate` text-change notification.
pub trait NSTextFieldDelegate {
    /// Mirrors `- (void)controlTextDidChange:(NSNotification *)notification`.
    fn control_text_did_change(&mut self, sender: SubtitlePreferenceSender);
}

/// Protocol mirroring AppKit `NSWindowDelegate` close lifecycle callbacks.
pub trait NSWindowDelegate {
    /// Mirrors `- (void)windowWillClose:(NSNotification *)notification`.
    fn window_will_close(&mut self);
}

/// Identifies the UI control passed as `sender` to `osdSettingChanged:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SubtitlePreferenceSender {
    OsdCheckbox,
    EncodingPopup,
    FontButton,
    FontColorPopup,
    FontTextField,
    FontSizeSlider,
    FontSizeTextField,
    LangTextField,
    OpacityTextField,
    OpacitySlider,
    OutlineColorPopup,
    OutlineThicknessPopup,
    ForceboldCheckbox,
    FontPanel,
    Other,
}

/// Persistent subtitle and OSD preferences managed by `VLCSubtitlesPreferencesController`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtitlesPreferencesSnapshot {
    /// `"osd"` boolean option.
    pub osd: bool,
    /// `"subsdec-encoding"` string option.
    pub subsdec_encoding: String,
    /// `"sub-language"` string option.
    pub sub_language: String,
    /// `"freetype-font"` font family / file name.
    pub freetype_font: String,
    /// `"freetype-color"` RGB integer color.
    pub freetype_color: i32,
    /// `"sub-text-scale"` percentage (typically `10..=500`, default `100`).
    pub sub_text_scale: i32,
    /// `"freetype-opacity"` alpha value (`0..=255`).
    pub freetype_opacity: i32,
    /// `"freetype-bold"` boolean option.
    pub freetype_bold: bool,
    /// `"freetype-outline-color"` RGB integer color.
    pub freetype_outline_color: i32,
    /// `"freetype-outline-thickness"` integer thickness preset.
    pub freetype_outline_thickness: i32,
}

impl Default for SubtitlesPreferencesSnapshot {
    fn default() -> Self {
        Self {
            osd: true,
            subsdec_encoding: String::new(),
            sub_language: String::new(),
            freetype_font: "Arial".to_string(),
            freetype_color: 0x00FF_FFFF,
            sub_text_scale: SUB_TEXT_SCALE_DEFAULT,
            freetype_opacity: FREETYPE_OPACITY_MAX_ALPHA,
            freetype_bold: false,
            freetype_outline_color: 0x0000_0000,
            freetype_outline_thickness: 4,
        }
    }
}

/// Converts a `freetype-opacity` alpha (`0..=255`) into an integer UI percentage (`0..=100`)
/// using the exact rounding formula from upstream VLC (`alpha * 100.0 / 255.0 + 0.5`).
pub fn opacity_percent_from_alpha(alpha: i32) -> i32 {
    let clamped = alpha.clamp(0, FREETYPE_OPACITY_MAX_ALPHA);
    (clamped as f64 * 100.0 / FREETYPE_OPACITY_MAX_ALPHA as f64 + 0.5) as i32
}

/// Converts a UI opacity percentage (`0..=100`) into a `freetype-opacity` alpha (`0..=255`)
/// using the exact rounding formula from upstream VLC (`percent * 255.0 / 100.0 + 0.5`).
pub fn alpha_from_opacity_percent(percent: i32) -> i32 {
    let clamped = percent.clamp(0, 100);
    (clamped as f64 * FREETYPE_OPACITY_MAX_ALPHA as f64 / 100.0 + 0.5) as i32
}

/// Formats `sub-text-scale` as a multiplier string (e.g. `100` -> `"1.00x"`).
pub fn format_font_size_scale(scale_percent: i32) -> String {
    format!("{:.2}x", scale_percent as f64 / 100.0)
}

/// Pure-Rust port of
/// `@interface VLCSubtitlesPreferencesController : NSObject <VLCSimplePreferencesPane, NSTextFieldDelegate, NSWindowDelegate>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCSubtitlesPreferencesController {
    pub view: Option<NSView>,
    pub encoding_popup: NSPopUpButton,
    pub encoding_label: NSTextField,
    pub font_box: NSBox,
    pub font_button: NSButton,
    pub font_color_popup: NSPopUpButton,
    pub font_color_label: NSTextField,
    pub font_text_field: NSTextField,
    pub font_size_slider: NSSlider,
    pub font_size_text_field: NSTextField,
    pub font_size_label: NSTextField,
    pub font_label: NSTextField,
    pub lang_box: NSBox,
    pub lang_text_field: NSTextField,
    pub lang_label: NSTextField,
    pub opacity_label: NSTextField,
    pub opacity_text_field: NSTextField,
    pub opacity_slider: NSSlider,
    pub outline_color_popup: NSPopUpButton,
    pub outline_color_label: NSTextField,
    pub outline_thickness_popup: NSPopUpButton,
    pub outline_thickness_label: NSTextField,
    pub forcebold_checkbox: NSButton,
    pub osd_box: NSBox,
    pub osd_checkbox: NSButton,
    osd_setting_changed: bool,
    font_panel: FontPanelState,
    preferences: SubtitlesPreferencesSnapshot,
}

impl Default for VLCSubtitlesPreferencesController {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCSubtitlesPreferencesController {
    /// Creates a new `VLCSubtitlesPreferencesController` with default outlet states.
    pub fn new() -> Self {
        Self {
            view: Some(NSView::new("SubtitlesPreferencesView")),
            encoding_popup: NSPopUpButton::new(),
            encoding_label: NSTextField::new(),
            font_box: NSBox::default(),
            font_button: NSButton::default(),
            font_color_popup: NSPopUpButton::new(),
            font_color_label: NSTextField::new(),
            font_text_field: NSTextField::new(),
            font_size_slider: NSSlider::new(SUB_TEXT_SCALE_MIN, SUB_TEXT_SCALE_MAX),
            font_size_text_field: NSTextField::new(),
            font_size_label: NSTextField::new(),
            font_label: NSTextField::new(),
            lang_box: NSBox::default(),
            lang_text_field: NSTextField::new(),
            lang_label: NSTextField::new(),
            opacity_label: NSTextField::new(),
            opacity_text_field: NSTextField::new(),
            opacity_slider: NSSlider::new(0, 100),
            outline_color_popup: NSPopUpButton::new(),
            outline_color_label: NSTextField::new(),
            outline_thickness_popup: NSPopUpButton::new(),
            outline_thickness_label: NSTextField::new(),
            forcebold_checkbox: NSButton::default(),
            osd_box: NSBox::default(),
            osd_checkbox: NSButton::default(),
            osd_setting_changed: false,
            font_panel: FontPanelState::default(),
            preferences: SubtitlesPreferencesSnapshot::default(),
        }
    }

    /// Creates a controller preloaded with an explicit `SubtitlesPreferencesSnapshot`.
    pub fn with_preferences(preferences: SubtitlesPreferencesSnapshot) -> Self {
        let mut controller = Self::new();
        controller.preferences = preferences;
        controller
    }

    /// Returns whether any subtitle or OSD control has unsaved changes.
    pub fn has_unsaved_changes(&self) -> bool {
        self.osd_setting_changed
    }

    /// Returns the currently stored preference snapshot.
    pub fn preferences(&self) -> &SubtitlesPreferencesSnapshot {
        &self.preferences
    }

    /// Returns the current font panel state.
    pub fn font_panel_state(&self) -> &FontPanelState {
        &self.font_panel
    }

    /// Exports the persisted preferences into a `VlcMeta` key-value map.
    pub fn export_meta(&self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        meta.set("osd", if self.preferences.osd { "1" } else { "0" });
        meta.set("subsdec-encoding", self.preferences.subsdec_encoding.clone());
        meta.set("sub-language", self.preferences.sub_language.clone());
        meta.set("freetype-font", self.preferences.freetype_font.clone());
        meta.set("freetype-color", self.preferences.freetype_color.to_string());
        meta.set("sub-text-scale", self.preferences.sub_text_scale.to_string());
        meta.set(
            "freetype-opacity",
            self.preferences.freetype_opacity.to_string(),
        );
        meta.set(
            "freetype-bold",
            if self.preferences.freetype_bold { "1" } else { "0" },
        );
        meta.set(
            "freetype-outline-color",
            self.preferences.freetype_outline_color.to_string(),
        );
        meta.set(
            "freetype-outline-thickness",
            self.preferences.freetype_outline_thickness.to_string(),
        );
        meta
    }

    /// Action mirroring `- (IBAction)osdSettingChanged:(id)sender;`.
    pub fn osd_setting_changed(&mut self, sender: SubtitlePreferenceSender) {
        match sender {
            SubtitlePreferenceSender::OpacityTextField => {
                let opacity = self.opacity_text_field.int_value();
                self.opacity_slider.set_int_value(opacity);
                self.opacity_text_field
                    .set_int_value(self.opacity_slider.int_value());
            }
            SubtitlePreferenceSender::OpacitySlider => {
                let opacity = self.opacity_slider.int_value();
                self.opacity_text_field.set_int_value(opacity);
            }
            SubtitlePreferenceSender::FontSizeSlider => {
                let scale = self.font_size_slider.int_value();
                self.font_size_text_field
                    .set_string_value(format_font_size_scale(scale));
            }
            SubtitlePreferenceSender::OsdCheckbox
            | SubtitlePreferenceSender::EncodingPopup
            | SubtitlePreferenceSender::FontButton
            | SubtitlePreferenceSender::FontColorPopup
            | SubtitlePreferenceSender::FontTextField
            | SubtitlePreferenceSender::FontSizeTextField
            | SubtitlePreferenceSender::LangTextField
            | SubtitlePreferenceSender::OutlineColorPopup
            | SubtitlePreferenceSender::OutlineThicknessPopup
            | SubtitlePreferenceSender::ForceboldCheckbox
            | SubtitlePreferenceSender::FontPanel
            | SubtitlePreferenceSender::Other => {}
        }

        self.osd_setting_changed = true;
    }

    /// Action mirroring `- (IBAction)showFontPicker:(id)sender;`.
    pub fn show_font_picker(&mut self) {
        let font = self.preferences.freetype_font.trim();
        self.font_panel.selected_font_name = if font.is_empty() {
            None
        } else {
            Some(font.to_string())
        };
        self.font_panel.valid_modes = self.valid_modes_for_font_panel();
        self.font_panel.is_open = true;
    }

    /// Applies a font selection from the macOS font panel (`- (void)changeFont:(id)sender`).
    pub fn change_font(&mut self, font_name: &str) {
        self.font_panel.selected_font_name = Some(font_name.to_string());
        self.font_text_field.set_string_value(font_name);
        self.osd_setting_changed(SubtitlePreferenceSender::FontPanel);
    }

    /// Mirrors `- (NSFontPanelModeMask)validModesForFontPanel:(NSFontPanel *)fontPanel`.
    pub const fn valid_modes_for_font_panel(&self) -> NSFontPanelModeMask {
        NSFontPanelModeMask::FACE_MODE.union(NSFontPanelModeMask::COLLECTION_MODE)
    }

    /// Mirrors `- (void)closeFontPanel;`.
    pub fn close_font_panel(&mut self) {
        self.font_panel.is_open = false;
    }

    fn ensure_default_popup_items(&mut self) {
        if self.encoding_popup.items.is_empty() {
            self.encoding_popup.set_string_items(vec![
                ("Default (Windows-1252)", ""),
                ("Universal (UTF-8)", "UTF-8"),
                ("Universal (UTF-16)", "UTF-16"),
                ("Western European (ISO-8859-1)", "ISO-8859-1"),
            ]);
        }
        if self.font_color_popup.items.is_empty() {
            self.font_color_popup.set_int_items(vec![
                ("White", 0x00FF_FFFF),
                ("Black", 0x0000_0000),
                ("Yellow", 0x00FF_FF00),
                ("Red", 0x00FF_0000),
                ("Green", 0x0000_FF00),
                ("Blue", 0x0000_00FF),
            ]);
        }
        if self.outline_color_popup.items.is_empty() {
            self.outline_color_popup.set_int_items(vec![
                ("Black", 0x0000_0000),
                ("White", 0x00FF_FFFF),
                ("Gray", 0x0080_8080),
            ]);
        }
        if self.outline_thickness_popup.items.is_empty() {
            self.outline_thickness_popup.set_int_items(vec![
                ("None", 0),
                ("Thin", 2),
                ("Normal", 4),
                ("Thick", 6),
            ]);
        }
    }
}

impl VLCSimplePreferencesPane for VLCSubtitlesPreferencesController {
    fn setup_controls(&mut self) {
        self.encoding_label.set_string_value("Default Encoding");
        self.font_box.set_title("Display Settings");
        self.font_button.set_title("Choose...");
        self.font_color_label.set_string_value("Font color");
        self.font_size_label.set_string_value("Font size");
        self.font_label.set_string_value("Font");
        self.lang_box.set_title("Subtitle languages");
        self.lang_label
            .set_string_value("Preferred subtitle language");
        self.osd_box.set_title("On Screen Display");
        self.osd_checkbox.set_title("Enable OSD");
        self.opacity_label.set_string_value("Opacity");
        self.forcebold_checkbox.set_title("Force bold");
        self.outline_color_label.set_string_value("Outline color");
        self.outline_thickness_label
            .set_string_value("Outline thickness");
    }

    fn reset_controls(&mut self) {
        self.ensure_default_popup_items();

        self.osd_checkbox
            .set_state(NSControlStateValue::from_bool(self.preferences.osd));

        if !self
            .encoding_popup
            .select_by_string_value(&self.preferences.subsdec_encoding)
        {
            self.encoding_popup.clear_selection();
        }
        self.lang_text_field
            .set_string_value(self.preferences.sub_language.clone());

        self.font_text_field
            .set_string_value(self.preferences.freetype_font.clone());
        self.font_color_popup
            .select_item_with_tag(self.preferences.freetype_color);

        self.font_size_slider
            .set_int_value(self.preferences.sub_text_scale);
        self.font_size_text_field
            .set_string_value(format_font_size_scale(self.font_size_slider.int_value()));

        let opacity_pct = opacity_percent_from_alpha(self.preferences.freetype_opacity);
        self.opacity_text_field.set_int_value(opacity_pct);
        self.opacity_slider.set_int_value(opacity_pct);
        let opacity_tooltip =
            "Opacity (inverse of transparency) of overlay text. 0 = transparent, 255 = totally opaque.";
        self.opacity_slider.set_tool_tip(opacity_tooltip);
        self.opacity_text_field.set_tool_tip(opacity_tooltip);

        self.forcebold_checkbox
            .set_state(NSControlStateValue::from_bool(self.preferences.freetype_bold));
        self.outline_color_popup
            .select_item_with_tag(self.preferences.freetype_outline_color);
        self.outline_thickness_popup
            .select_item_with_tag(self.preferences.freetype_outline_thickness);

        self.osd_setting_changed = false;
    }

    fn save_changed_settings(&mut self) {
        if !self.osd_setting_changed {
            return;
        }

        self.preferences.osd = self.osd_checkbox.state().is_on();

        self.preferences.subsdec_encoding = if self.encoding_popup.index_of_selected_item() >= 0 {
            self.encoding_popup
                .selected_string_value()
                .unwrap_or("")
                .to_string()
        } else {
            String::new()
        };

        self.preferences.sub_language = self.lang_text_field.string_value().to_string();
        self.preferences.freetype_font = self.font_text_field.string_value().to_string();

        if let Some(color) = self.font_color_popup.selected_tag() {
            self.preferences.freetype_color = color;
        }
        self.preferences.sub_text_scale = self.font_size_slider.int_value();
        self.preferences.freetype_opacity =
            alpha_from_opacity_percent(self.opacity_text_field.int_value());
        self.preferences.freetype_bold = self.forcebold_checkbox.state().is_on();
        if let Some(outline_color) = self.outline_color_popup.selected_tag() {
            self.preferences.freetype_outline_color = outline_color;
        }
        if let Some(outline_thickness) = self.outline_thickness_popup.selected_tag() {
            self.preferences.freetype_outline_thickness = outline_thickness;
        }

        self.osd_setting_changed = false;
    }
}

impl NSTextFieldDelegate for VLCSubtitlesPreferencesController {
    fn control_text_did_change(&mut self, _sender: SubtitlePreferenceSender) {
        self.osd_setting_changed = true;
    }
}

impl NSWindowDelegate for VLCSubtitlesPreferencesController {
    fn window_will_close(&mut self) {
        self.close_font_panel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_and_reset_controls_populate_outlets() {
        let prefs = SubtitlesPreferencesSnapshot {
            osd: true,
            subsdec_encoding: "UTF-8".to_string(),
            sub_language: "eng,jpn".to_string(),
            freetype_font: "Helvetica".to_string(),
            freetype_color: 0x00FF_FF00,
            sub_text_scale: 150,
            freetype_opacity: 128,
            freetype_bold: true,
            freetype_outline_color: 0x0080_8080,
            freetype_outline_thickness: 2,
        };
        let mut ctrl = VLCSubtitlesPreferencesController::with_preferences(prefs);
        ctrl.setup_controls();
        ctrl.reset_controls();

        assert_eq!(ctrl.encoding_label.string_value(), "Default Encoding");
        assert_eq!(ctrl.font_box.title(), "Display Settings");
        assert_eq!(ctrl.font_button.title(), "Choose...");
        assert_eq!(ctrl.lang_box.title(), "Subtitle languages");
        assert_eq!(ctrl.osd_box.title(), "On Screen Display");
        assert_eq!(ctrl.osd_checkbox.title(), "Enable OSD");
        assert_eq!(ctrl.forcebold_checkbox.title(), "Force bold");

        assert_eq!(ctrl.osd_checkbox.state(), NSControlStateValue::On);
        assert_eq!(ctrl.encoding_popup.selected_string_value(), Some("UTF-8"));
        assert_eq!(ctrl.lang_text_field.string_value(), "eng,jpn");
        assert_eq!(ctrl.font_text_field.string_value(), "Helvetica");
        assert_eq!(ctrl.font_color_popup.selected_tag(), Some(0x00FF_FF00));
        assert_eq!(ctrl.font_size_slider.int_value(), 150);
        assert_eq!(ctrl.font_size_text_field.string_value(), "1.50x");
        assert_eq!(ctrl.opacity_slider.int_value(), 50);
        assert_eq!(ctrl.opacity_text_field.int_value(), 50);
        assert_eq!(ctrl.opacity_slider.tool_tip(), ctrl.opacity_text_field.tool_tip());
        assert_eq!(ctrl.forcebold_checkbox.state(), NSControlStateValue::On);
        assert_eq!(ctrl.outline_color_popup.selected_tag(), Some(0x0080_8080));
        assert_eq!(ctrl.outline_thickness_popup.selected_tag(), Some(2));
        assert!(!ctrl.has_unsaved_changes());
    }

    #[test]
    fn osd_setting_changed_syncs_opacity_and_font_scale() {
        let mut ctrl = VLCSubtitlesPreferencesController::new();
        ctrl.setup_controls();
        ctrl.reset_controls();

        ctrl.opacity_text_field.set_int_value(75);
        ctrl.osd_setting_changed(SubtitlePreferenceSender::OpacityTextField);
        assert_eq!(ctrl.opacity_slider.int_value(), 75);
        assert!(ctrl.has_unsaved_changes());

        ctrl.opacity_slider.set_int_value(40);
        ctrl.osd_setting_changed(SubtitlePreferenceSender::OpacitySlider);
        assert_eq!(ctrl.opacity_text_field.int_value(), 40);

        ctrl.font_size_slider.set_int_value(225);
        ctrl.osd_setting_changed(SubtitlePreferenceSender::FontSizeSlider);
        assert_eq!(ctrl.font_size_text_field.string_value(), "2.25x");
    }

    #[test]
    fn save_changed_settings_persists_only_when_dirty_and_exports_meta() {
        let mut ctrl = VLCSubtitlesPreferencesController::new();
        ctrl.setup_controls();
        ctrl.reset_controls();

        // Mutate control without marking dirty: save must be a no-op.
        ctrl.lang_text_field.set_string_value("fra");
        ctrl.save_changed_settings();
        assert_eq!(ctrl.preferences().sub_language, "");

        // Mark dirty via NSTextFieldDelegate and adjust other fields.
        ctrl.control_text_did_change(SubtitlePreferenceSender::LangTextField);
        ctrl.osd_checkbox.set_state(NSControlStateValue::Off);
        ctrl.encoding_popup.clear_selection();
        ctrl.opacity_slider.set_int_value(50);
        ctrl.osd_setting_changed(SubtitlePreferenceSender::OpacitySlider);
        ctrl.outline_thickness_popup.select_item_with_tag(6);

        ctrl.save_changed_settings();
        assert!(!ctrl.has_unsaved_changes());
        assert!(!ctrl.preferences().osd);
        assert_eq!(ctrl.preferences().subsdec_encoding, "");
        assert_eq!(ctrl.preferences().sub_language, "fra");
        assert_eq!(ctrl.preferences().freetype_opacity, 128);
        assert_eq!(ctrl.preferences().freetype_outline_thickness, 6);

        let meta = ctrl.export_meta();
        assert_eq!(meta.get("osd"), Some("0"));
        assert_eq!(meta.get("sub-language"), Some("fra"));
        assert_eq!(meta.get("freetype-opacity"), Some("128"));
    }

    #[test]
    fn font_picker_and_window_close_lifecycle() {
        let mut ctrl = VLCSubtitlesPreferencesController::new();
        ctrl.setup_controls();
        ctrl.reset_controls();

        ctrl.show_font_picker();
        assert!(ctrl.font_panel_state().is_open);
        assert_eq!(
            ctrl.font_panel_state().selected_font_name.as_deref(),
            Some("Arial")
        );
        assert!(ctrl
            .valid_modes_for_font_panel()
            .contains(NSFontPanelModeMask::FACE_MODE));
        assert!(ctrl
            .valid_modes_for_font_panel()
            .contains(NSFontPanelModeMask::COLLECTION_MODE));

        ctrl.change_font("Menlo-Bold");
        assert_eq!(ctrl.font_text_field.string_value(), "Menlo-Bold");
        assert!(ctrl.has_unsaved_changes());

        ctrl.window_will_close();
        assert!(!ctrl.font_panel_state().is_open);
    }

    #[test]
    fn opacity_conversion_round_trips_endpoints() {
        assert_eq!(opacity_percent_from_alpha(0), 0);
        assert_eq!(opacity_percent_from_alpha(255), 100);
        assert_eq!(alpha_from_opacity_percent(0), 0);
        assert_eq!(alpha_from_opacity_percent(100), 255);
        assert_eq!(alpha_from_opacity_percent(150), 255);
        assert_eq!(opacity_percent_from_alpha(-10), 0);
    }
}
