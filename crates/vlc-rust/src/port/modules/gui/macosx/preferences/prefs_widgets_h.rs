//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/preferences/prefs_widgets.h`.
//!
//! Upstream file: `modules/gui/macosx/preferences/prefs_widgets.h`
//! Copyright (C) 2002-2012 VLC authors and VideoLAN
//! Authors: Derk-Jan Hartman, Felix Paul Kühne
//! License: GPL-2.0-or-later (compatible with MediaStrike upstream VLC provenance,
//! LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! Declares the macOS Preferences widget hierarchy (`VLCConfigControl` and its
//! 12 concrete subclasses), their geometry/layout interfaces, config item
//! binding, factory dispatch (`newControl:withView:`), vertical margin layout
//! matrix (`calcVerticalMargin:lastItem:`), and key-menu storage (`o_keys_menu`).

use std::fmt;
use std::sync::{Mutex, OnceLock};

use crate::prelude::*;

/// Configuration hint: start of a new section (`CONFIG_SECTION`).
pub const CONFIG_SECTION: i32 = 0x08;

/// Configuration item type: float (`CONFIG_ITEM_FLOAT`).
pub const CONFIG_ITEM_FLOAT: i32 = 1 << 5;
/// Configuration item type: integer (`CONFIG_ITEM_INTEGER`).
pub const CONFIG_ITEM_INTEGER: i32 = 2 << 5;
/// Configuration item type: boolean (`CONFIG_ITEM_BOOL`).
pub const CONFIG_ITEM_BOOL: i32 = 3 << 5;
/// Configuration item type: string (`CONFIG_ITEM_STRING`).
pub const CONFIG_ITEM_STRING: i32 = 4 << 5;
/// Configuration item type: password string (`CONFIG_ITEM_PASSWORD`).
pub const CONFIG_ITEM_PASSWORD: i32 = CONFIG_ITEM_STRING | 0x01;
/// Configuration item type: hotkey (`CONFIG_ITEM_KEY`).
pub const CONFIG_ITEM_KEY: i32 = CONFIG_ITEM_STRING | 0x02;
/// Configuration item type: single module (`CONFIG_ITEM_MODULE`).
pub const CONFIG_ITEM_MODULE: i32 = CONFIG_ITEM_STRING | 0x04;
/// Configuration item type: module by category (`CONFIG_ITEM_MODULE_CAT`).
pub const CONFIG_ITEM_MODULE_CAT: i32 = CONFIG_ITEM_STRING | 0x05;
/// Configuration item type: module list (`CONFIG_ITEM_MODULE_LIST`).
pub const CONFIG_ITEM_MODULE_LIST: i32 = CONFIG_ITEM_STRING | 0x06;
/// Configuration item type: module list by category (`CONFIG_ITEM_MODULE_LIST_CAT`).
pub const CONFIG_ITEM_MODULE_LIST_CAT: i32 = CONFIG_ITEM_STRING | 0x07;
/// Configuration item type: load file path (`CONFIG_ITEM_LOADFILE`).
pub const CONFIG_ITEM_LOADFILE: i32 = CONFIG_ITEM_STRING | 0x0C;
/// Configuration item type: save file path (`CONFIG_ITEM_SAVEFILE`).
pub const CONFIG_ITEM_SAVEFILE: i32 = CONFIG_ITEM_STRING | 0x0D;
/// Configuration item type: directory path (`CONFIG_ITEM_DIRECTORY`).
pub const CONFIG_ITEM_DIRECTORY: i32 = CONFIG_ITEM_STRING | 0x0E;
/// Configuration item type: font name (`CONFIG_ITEM_FONT`).
pub const CONFIG_ITEM_FONT: i32 = CONFIG_ITEM_STRING | 0x0F;

/// Widget-level view type for string list controls (`CONFIG_ITEM_STRING_LIST`).
pub const CONFIG_ITEM_STRING_LIST: i32 = CONFIG_ITEM_STRING + 10;
/// Widget-level view type for ranged integer sliders (`CONFIG_ITEM_RANGED_INTEGER`).
pub const CONFIG_ITEM_RANGED_INTEGER: i32 = CONFIG_ITEM_INTEGER + 10;

/// Minimum signed 32-bit bound used by upstream VLC to detect unbounded integer items.
pub const UNBOUNDED_INT_MIN: i64 = i32::MIN as i64;
/// Maximum signed 32-bit bound used by upstream VLC to detect unbounded integer items.
pub const UNBOUNDED_INT_MAX: i64 = i32::MAX as i64;

/// 2D rectangle matching AppKit `NSRect`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PrefsRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl PrefsRect {
    /// Creates a rectangle with origin `(x, y)` and size `(width, height)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Pure-Rust representation of an AppKit `NSView` container frame.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PrefsView {
    pub frame: PrefsRect,
}

impl PrefsView {
    /// Creates a view with the given frame rectangle.
    pub const fn new(frame: PrefsRect) -> Self {
        Self { frame }
    }
}

/// Pure-Rust representation of an AppKit `NSTextField` label.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PrefsTextField {
    pub frame: PrefsRect,
    pub text: String,
    pub tooltip: String,
    pub selectable: bool,
}

impl PrefsTextField {
    /// Creates a non-selectable label with text and inferred width.
    pub fn new(text: impl Into<String>, frame: PrefsRect) -> Self {
        Self {
            frame,
            text: text.into(),
            tooltip: String::new(),
            selectable: false,
        }
    }

    /// Returns the label's integer frame width, matching `self.label.frame.size.width`.
    pub fn width_px(&self) -> i32 {
        self.frame.width.round() as i32
    }
}

/// Menu item entry within `o_keys_menu` (`NSMenu`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeysMenuItem {
    pub title: String,
    pub key_code: i32,
}

/// Shared key-binding menu mirroring `static NSMenu *o_keys_menu`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KeysMenu {
    pub items: Vec<KeysMenuItem>,
}

impl KeysMenu {
    /// Creates an empty keys menu.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a hotkey menu entry.
    pub fn add_item(&mut self, title: impl Into<String>, key_code: i32) {
        self.items.push(KeysMenuItem {
            title: title.into(),
            key_code,
        });
    }
}

static O_KEYS_MENU: OnceLock<Mutex<Option<KeysMenu>>> = OnceLock::new();

/// Returns a reference to the global shared `o_keys_menu` slot.
pub fn global_keys_menu() -> &'static Mutex<Option<KeysMenu>> {
    O_KEYS_MENU.get_or_init(|| Mutex::new(None))
}

/// Pure-Rust representation of VLC `module_config_t` fields accessed by `prefs_widgets`.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleConfigItem {
    pub item_type: i32,
    pub psz_type: Option<String>,
    pub name: String,
    pub text: String,
    pub long_text: String,
    pub value: VlcValue,
    pub orig: VlcValue,
    pub min_int: i64,
    pub max_int: i64,
    pub min_float: f32,
    pub max_float: f32,
    pub string_list: Vec<String>,
    pub int_list: Vec<i64>,
    pub list_text: Vec<String>,
}

impl ModuleConfigItem {
    /// Creates a new `ModuleConfigItem` with unbounded scalar ranges and empty lists.
    pub fn new(item_type: i32, name: impl Into<String>, value: VlcValue) -> Self {
        Self {
            item_type,
            psz_type: None,
            name: name.into(),
            text: String::new(),
            long_text: String::new(),
            orig: value.clone(),
            value,
            min_int: UNBOUNDED_INT_MIN,
            max_int: UNBOUNDED_INT_MAX,
            min_float: -f32::MAX,
            max_float: f32::MAX,
            string_list: Vec::new(),
            int_list: Vec::new(),
            list_text: Vec::new(),
        }
    }

    /// Returns the number of configured choice entries (`list_count`).
    pub fn list_count(&self) -> usize {
        self.string_list.len().max(self.int_list.len())
    }

    /// Returns `true` if integer bounds are narrower than `[INT32_MIN, INT32_MAX]`.
    pub fn has_int_range(&self) -> bool {
        self.min_int > UNBOUNDED_INT_MIN && self.max_int < UNBOUNDED_INT_MAX
    }

    /// Returns `true` if float bounds are narrower than `[-FLT_MAX, FLT_MAX]`.
    pub fn has_float_range(&self) -> bool {
        self.min_float > -f32::MAX && self.max_float < f32::MAX
    }
}

/// Common interface matching `@interface VLCConfigControl : NSView`.
pub trait ConfigControl {
    /// Returns the underlying `module_config_t` item (`p_item`).
    fn item(&self) -> &ModuleConfigItem;

    /// Returns a mutable reference to the underlying `module_config_t` item.
    fn item_mut(&mut self) -> &mut ModuleConfigItem;

    /// Returns the label text field (`label`).
    fn label(&self) -> &PrefsTextField;

    /// Returns a mutable reference to the label text field (`label`).
    fn label_mut(&mut self) -> &mut PrefsTextField;

    /// Returns the option name (`name`).
    fn name(&self) -> &str;

    /// Returns the VLC config type (`type`).
    fn item_type(&self) -> i32;

    /// Returns the widget view type (`viewType`).
    fn view_type(&self) -> i32;

    /// Updates the widget view type (`viewType`).
    fn set_view_type(&mut self, view_type: i32);

    /// Returns the current integer value (`intValue`).
    fn int_value(&self) -> i32;

    /// Returns the current float value (`floatValue`).
    fn float_value(&self) -> f32;

    /// Returns the current string value (`stringValue`), if applicable.
    fn string_value(&self) -> Option<&str>;

    /// Returns the rendered label width (`labelSize`).
    fn label_size(&self) -> i32 {
        self.label().width_px()
    }

    /// Returns the control frame rectangle.
    fn frame(&self) -> PrefsRect;

    /// Updates the vertical origin (`setYPos:`).
    fn set_y_pos(&mut self, y_pos: i32);

    /// Aligns the control horizontally (`alignWithXPosition:`).
    fn align_with_x_position(&mut self, x_pos: i32);

    /// Commits widget edits back into the `ModuleConfigItem` (`applyChanges`).
    fn apply_changes(&mut self) -> VlcResult<VlcValue>;

    /// Resets the widget back to the item's stored/default value (`resetValues`).
    fn reset_values(&mut self);
}

/// Shared state for all `VLCConfigControl` subclasses.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcConfigControlBase {
    pub p_item: ModuleConfigItem,
    pub label: PrefsTextField,
    pub view_type: i32,
    pub frame: PrefsRect,
}

impl VlcConfigControlBase {
    /// Mirrors `-[VLCConfigControl initWithFrame:item:]`.
    pub fn init_with_frame(frame: PrefsRect, item: ModuleConfigItem) -> Self {
        let label_width = (item.text.chars().count() as f64) * 7.0;
        let label = PrefsTextField::new(
            item.text.clone(),
            PrefsRect::new(frame.x, frame.y, label_width, 17.0),
        );
        let view_type = item.item_type;
        Self {
            p_item: item,
            label,
            view_type,
            frame,
        }
    }

    /// Updates `frame.y` (`setYPos:`).
    pub fn set_y_pos(&mut self, y_pos: i32) {
        self.frame.y = f64::from(y_pos);
    }

    /// Updates `frame.x` (`alignWithXPosition:`).
    pub fn align_with_x_position(&mut self, x_pos: i32) {
        self.frame.x = f64::from(x_pos);
    }
}

fn default_item_frame(parent_view: &PrefsView, height: f64) -> PrefsRect {
    const LARGE_SPACING: f64 = 20.0;
    let width = (parent_view.frame.width - (2.0 * LARGE_SPACING)).max(0.0);
    PrefsRect::new(LARGE_SPACING, 0.0, width, height)
}

fn item_int_or(item: &ModuleConfigItem, fallback: i64) -> i64 {
    match &item.value {
        VlcValue::Int(v) => *v,
        VlcValue::Bool(b) => i64::from(*b),
        _ => fallback,
    }
}

fn item_float_or(item: &ModuleConfigItem, fallback: f32) -> f32 {
    match &item.value {
        VlcValue::Float(v) => *v,
        VlcValue::Int(v) => *v as f32,
        _ => fallback,
    }
}

fn item_string_or<'a>(item: &'a ModuleConfigItem, fallback: &'a str) -> &'a str {
    match &item.value {
        VlcValue::String(s) => s.as_str(),
        _ => fallback,
    }
}

/// `StringConfigControl` (`CONFIG_ITEM_STRING` / `CONFIG_ITEM_PASSWORD` without list).
#[derive(Debug, Clone, PartialEq)]
pub struct StringConfigControl {
    pub base: VlcConfigControlBase,
    pub value: String,
    pub is_password: bool,
}

impl StringConfigControl {
    /// Mirrors `-[StringConfigControl initWithItem:withView:]`.
    pub fn init_with_item(item: ModuleConfigItem, parent_view: &PrefsView) -> Self {
        let frame = default_item_frame(parent_view, 22.0);
        let is_password = item.item_type == CONFIG_ITEM_PASSWORD;
        let value = item_string_or(&item, "").to_owned();
        let mut base = VlcConfigControlBase::init_with_frame(frame, item);
        if is_password {
            base.view_type = CONFIG_ITEM_PASSWORD;
        }
        Self {
            base,
            value,
            is_password,
        }
    }
}

impl ConfigControl for StringConfigControl {
    fn item(&self) -> &ModuleConfigItem {
        &self.base.p_item
    }
    fn item_mut(&mut self) -> &mut ModuleConfigItem {
        &mut self.base.p_item
    }
    fn label(&self) -> &PrefsTextField {
        &self.base.label
    }
    fn label_mut(&mut self) -> &mut PrefsTextField {
        &mut self.base.label
    }
    fn name(&self) -> &str {
        &self.base.p_item.name
    }
    fn item_type(&self) -> i32 {
        self.base.p_item.item_type
    }
    fn view_type(&self) -> i32 {
        self.base.view_type
    }
    fn set_view_type(&mut self, view_type: i32) {
        self.base.view_type = view_type;
    }
    fn int_value(&self) -> i32 {
        0
    }
    fn float_value(&self) -> f32 {
        0.0
    }
    fn string_value(&self) -> Option<&str> {
        Some(&self.value)
    }
    fn frame(&self) -> PrefsRect {
        self.base.frame
    }
    fn set_y_pos(&mut self, y_pos: i32) {
        self.base.set_y_pos(y_pos);
    }
    fn align_with_x_position(&mut self, x_pos: i32) {
        self.base.align_with_x_position(x_pos);
    }
    fn apply_changes(&mut self) -> VlcResult<VlcValue> {
        let val = VlcValue::String(self.value.clone());
        self.base.p_item.value = val.clone();
        Ok(val)
    }
    fn reset_values(&mut self) {
        self.value = item_string_or(&self.base.p_item, "").to_owned();
    }
}

/// `StringListConfigControl` (`CONFIG_ITEM_STRING` with list or `CONFIG_ITEM_MODULE`).
#[derive(Debug, Clone, PartialEq)]
pub struct StringListConfigControl {
    pub base: VlcConfigControlBase,
    pub selected_value: String,
}

impl StringListConfigControl {
    /// Mirrors `-[StringListConfigControl initWithItem:withView:]`.
    pub fn init_with_item(item: ModuleConfigItem, parent_view: &PrefsView) -> Self {
        let frame = default_item_frame(parent_view, 26.0);
        let selected_value = item_string_or(&item, "").to_owned();
        let mut base = VlcConfigControlBase::init_with_frame(frame, item);
        if base.p_item.item_type != CONFIG_ITEM_MODULE {
            base.view_type = CONFIG_ITEM_STRING_LIST;
        }
        Self {
            base,
            selected_value,
        }
    }
}

impl ConfigControl for StringListConfigControl {
    fn item(&self) -> &ModuleConfigItem {
        &self.base.p_item
    }
    fn item_mut(&mut self) -> &mut ModuleConfigItem {
        &mut self.base.p_item
    }
    fn label(&self) -> &PrefsTextField {
        &self.base.label
    }
    fn label_mut(&mut self) -> &mut PrefsTextField {
        &mut self.base.label
    }
    fn name(&self) -> &str {
        &self.base.p_item.name
    }
    fn item_type(&self) -> i32 {
        self.base.p_item.item_type
    }
    fn view_type(&self) -> i32 {
        self.base.view_type
    }
    fn set_view_type(&mut self, view_type: i32) {
        self.base.view_type = view_type;
    }
    fn int_value(&self) -> i32 {
        0
    }
    fn float_value(&self) -> f32 {
        0.0
    }
    fn string_value(&self) -> Option<&str> {
        Some(&self.selected_value)
    }
    fn frame(&self) -> PrefsRect {
        self.base.frame
    }
    fn set_y_pos(&mut self, y_pos: i32) {
        self.base.set_y_pos(y_pos);
    }
    fn align_with_x_position(&mut self, x_pos: i32) {
        self.base.align_with_x_position(x_pos);
    }
    fn apply_changes(&mut self) -> VlcResult<VlcValue> {
        let val = VlcValue::String(self.selected_value.clone());
        self.base.p_item.value = val.clone();
        Ok(val)
    }
    fn reset_values(&mut self) {
        self.selected_value = item_string_or(&self.base.p_item, "").to_owned();
    }
}

/// `FileConfigControl` (`CONFIG_ITEM_LOADFILE`, `CONFIG_ITEM_SAVEFILE`, `CONFIG_ITEM_DIRECTORY`).
#[derive(Debug, Clone, PartialEq)]
pub struct FileConfigControl {
    pub base: VlcConfigControlBase,
    pub path: String,
    pub is_directory: bool,
    pub is_save_dialog: bool,
}

impl FileConfigControl {
    /// Mirrors `-[FileConfigControl initWithItem:withView:]`.
    pub fn init_with_item(item: ModuleConfigItem, parent_view: &PrefsView) -> Self {
        let frame = default_item_frame(parent_view, 22.0);
        let is_directory = item.item_type == CONFIG_ITEM_DIRECTORY;
        let is_save_dialog = item.item_type == CONFIG_ITEM_SAVEFILE;
        let path = item_string_or(&item, "").to_owned();
        let base = VlcConfigControlBase::init_with_frame(frame, item);
        Self {
            base,
            path,
            is_directory,
            is_save_dialog,
        }
    }

    /// Mirrors `-[FileConfigControl openFileDialog:]` with a selected path result.
    pub fn open_file_dialog(&mut self, chosen_path: Option<&str>) {
        if let Some(p) = chosen_path {
            self.path = p.to_owned();
        }
    }
}

impl ConfigControl for FileConfigControl {
    fn item(&self) -> &ModuleConfigItem {
        &self.base.p_item
    }
    fn item_mut(&mut self) -> &mut ModuleConfigItem {
        &mut self.base.p_item
    }
    fn label(&self) -> &PrefsTextField {
        &self.base.label
    }
    fn label_mut(&mut self) -> &mut PrefsTextField {
        &mut self.base.label
    }
    fn name(&self) -> &str {
        &self.base.p_item.name
    }
    fn item_type(&self) -> i32 {
        self.base.p_item.item_type
    }
    fn view_type(&self) -> i32 {
        self.base.view_type
    }
    fn set_view_type(&mut self, view_type: i32) {
        self.base.view_type = view_type;
    }
    fn int_value(&self) -> i32 {
        0
    }
    fn float_value(&self) -> f32 {
        0.0
    }
    fn string_value(&self) -> Option<&str> {
        Some(&self.path)
    }
    fn frame(&self) -> PrefsRect {
        self.base.frame
    }
    fn set_y_pos(&mut self, y_pos: i32) {
        self.base.set_y_pos(y_pos);
    }
    fn align_with_x_position(&mut self, x_pos: i32) {
        self.base.align_with_x_position(x_pos);
    }
    fn apply_changes(&mut self) -> VlcResult<VlcValue> {
        let val = VlcValue::String(self.path.clone());
        self.base.p_item.value = val.clone();
        Ok(val)
    }
    fn reset_values(&mut self) {
        self.path = item_string_or(&self.base.p_item, "").to_owned();
    }
}

/// `ModuleConfigControl` (`CONFIG_ITEM_MODULE_CAT`).
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleConfigControl {
    pub base: VlcConfigControlBase,
    pub selected_module: String,
}

impl ModuleConfigControl {
    /// Mirrors `-[ModuleConfigControl initWithItem:withView:]`.
    pub fn init_with_item(item: ModuleConfigItem, parent_view: &PrefsView) -> Self {
        let frame = default_item_frame(parent_view, 26.0);
        let selected_module = item_string_or(&item, "").to_owned();
        let base = VlcConfigControlBase::init_with_frame(frame, item);
        Self {
            base,
            selected_module,
        }
    }
}

impl ConfigControl for ModuleConfigControl {
    fn item(&self) -> &ModuleConfigItem {
        &self.base.p_item
    }
    fn item_mut(&mut self) -> &mut ModuleConfigItem {
        &mut self.base.p_item
    }
    fn label(&self) -> &PrefsTextField {
        &self.base.label
    }
    fn label_mut(&mut self) -> &mut PrefsTextField {
        &mut self.base.label
    }
    fn name(&self) -> &str {
        &self.base.p_item.name
    }
    fn item_type(&self) -> i32 {
        self.base.p_item.item_type
    }
    fn view_type(&self) -> i32 {
        self.base.view_type
    }
    fn set_view_type(&mut self, view_type: i32) {
        self.base.view_type = view_type;
    }
    fn int_value(&self) -> i32 {
        0
    }
    fn float_value(&self) -> f32 {
        0.0
    }
    fn string_value(&self) -> Option<&str> {
        Some(&self.selected_module)
    }
    fn frame(&self) -> PrefsRect {
        self.base.frame
    }
    fn set_y_pos(&mut self, y_pos: i32) {
        self.base.set_y_pos(y_pos);
    }
    fn align_with_x_position(&mut self, x_pos: i32) {
        self.base.align_with_x_position(x_pos);
    }
    fn apply_changes(&mut self) -> VlcResult<VlcValue> {
        let val = VlcValue::String(self.selected_module.clone());
        self.base.p_item.value = val.clone();
        Ok(val)
    }
    fn reset_values(&mut self) {
        self.selected_module = item_string_or(&self.base.p_item, "").to_owned();
    }
}

/// `IntegerConfigControl` (`CONFIG_ITEM_INTEGER` without list or bounded range).
#[derive(Debug, Clone, PartialEq)]
pub struct IntegerConfigControl {
    pub base: VlcConfigControlBase,
    pub value: i32,
}

impl IntegerConfigControl {
    /// Mirrors `-[IntegerConfigControl initWithItem:withView:]`.
    pub fn init_with_item(item: ModuleConfigItem, parent_view: &PrefsView) -> Self {
        let frame = default_item_frame(parent_view, 24.0);
        let value = item_int_or(&item, 0) as i32;
        let base = VlcConfigControlBase::init_with_frame(frame, item);
        Self { base, value }
    }

    /// Mirrors `-[IntegerConfigControl stepperChanged:]`.
    pub fn stepper_changed(&mut self, new_value: i32) {
        let min = self.base.p_item.min_int.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        let max = self.base.p_item.max_int.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        self.value = if min <= max {
            new_value.clamp(min, max)
        } else {
            new_value
        };
    }
}

impl ConfigControl for IntegerConfigControl {
    fn item(&self) -> &ModuleConfigItem {
        &self.base.p_item
    }
    fn item_mut(&mut self) -> &mut ModuleConfigItem {
        &mut self.base.p_item
    }
    fn label(&self) -> &PrefsTextField {
        &self.base.label
    }
    fn label_mut(&mut self) -> &mut PrefsTextField {
        &mut self.base.label
    }
    fn name(&self) -> &str {
        &self.base.p_item.name
    }
    fn item_type(&self) -> i32 {
        self.base.p_item.item_type
    }
    fn view_type(&self) -> i32 {
        self.base.view_type
    }
    fn set_view_type(&mut self, view_type: i32) {
        self.base.view_type = view_type;
    }
    fn int_value(&self) -> i32 {
        self.value
    }
    fn float_value(&self) -> f32 {
        self.value as f32
    }
    fn string_value(&self) -> Option<&str> {
        None
    }
    fn frame(&self) -> PrefsRect {
        self.base.frame
    }
    fn set_y_pos(&mut self, y_pos: i32) {
        self.base.set_y_pos(y_pos);
    }
    fn align_with_x_position(&mut self, x_pos: i32) {
        self.base.align_with_x_position(x_pos);
    }
    fn apply_changes(&mut self) -> VlcResult<VlcValue> {
        let val = VlcValue::Int(i64::from(self.value));
        self.base.p_item.value = val.clone();
        Ok(val)
    }
    fn reset_values(&mut self) {
        self.value = item_int_or(&self.base.p_item, 0) as i32;
    }
}

/// `IntegerListConfigControl` (`CONFIG_ITEM_INTEGER` with choice list).
#[derive(Debug, Clone, PartialEq)]
pub struct IntegerListConfigControl {
    pub base: VlcConfigControlBase,
    pub selected_value: i32,
}

impl IntegerListConfigControl {
    /// Mirrors `-[IntegerListConfigControl initWithItem:withView:]`.
    pub fn init_with_item(item: ModuleConfigItem, parent_view: &PrefsView) -> Self {
        let frame = default_item_frame(parent_view, 26.0);
        let selected_value = item_int_or(&item, 0) as i32;
        let base = VlcConfigControlBase::init_with_frame(frame, item);
        Self {
            base,
            selected_value,
        }
    }
}

impl ConfigControl for IntegerListConfigControl {
    fn item(&self) -> &ModuleConfigItem {
        &self.base.p_item
    }
    fn item_mut(&mut self) -> &mut ModuleConfigItem {
        &mut self.base.p_item
    }
    fn label(&self) -> &PrefsTextField {
        &self.base.label
    }
    fn label_mut(&mut self) -> &mut PrefsTextField {
        &mut self.base.label
    }
    fn name(&self) -> &str {
        &self.base.p_item.name
    }
    fn item_type(&self) -> i32 {
        self.base.p_item.item_type
    }
    fn view_type(&self) -> i32 {
        self.base.view_type
    }
    fn set_view_type(&mut self, view_type: i32) {
        self.base.view_type = view_type;
    }
    fn int_value(&self) -> i32 {
        self.selected_value
    }
    fn float_value(&self) -> f32 {
        self.selected_value as f32
    }
    fn string_value(&self) -> Option<&str> {
        None
    }
    fn frame(&self) -> PrefsRect {
        self.base.frame
    }
    fn set_y_pos(&mut self, y_pos: i32) {
        self.base.set_y_pos(y_pos);
    }
    fn align_with_x_position(&mut self, x_pos: i32) {
        self.base.align_with_x_position(x_pos);
    }
    fn apply_changes(&mut self) -> VlcResult<VlcValue> {
        let val = VlcValue::Int(i64::from(self.selected_value));
        self.base.p_item.value = val.clone();
        Ok(val)
    }
    fn reset_values(&mut self) {
        self.selected_value = item_int_or(&self.base.p_item, 0) as i32;
    }
}

/// `RangedIntegerConfigControl` (`CONFIG_ITEM_INTEGER` with bounded `[min, max]`).
#[derive(Debug, Clone, PartialEq)]
pub struct RangedIntegerConfigControl {
    pub base: VlcConfigControlBase,
    pub value: i32,
}

impl RangedIntegerConfigControl {
    /// Mirrors `-[RangedIntegerConfigControl initWithItem:withView:]`.
    pub fn init_with_item(item: ModuleConfigItem, parent_view: &PrefsView) -> Self {
        let frame = default_item_frame(parent_view, 21.0);
        let value = item_int_or(&item, 0) as i32;
        let mut base = VlcConfigControlBase::init_with_frame(frame, item);
        base.view_type = CONFIG_ITEM_RANGED_INTEGER;
        Self { base, value }
    }

    /// Mirrors `-[RangedIntegerConfigControl sliderChanged:]`.
    pub fn slider_changed(&mut self, new_value: i32) {
        let min = self.base.p_item.min_int.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        let max = self.base.p_item.max_int.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        self.value = if min <= max {
            new_value.clamp(min, max)
        } else {
            new_value
        };
    }
}

impl ConfigControl for RangedIntegerConfigControl {
    fn item(&self) -> &ModuleConfigItem {
        &self.base.p_item
    }
    fn item_mut(&mut self) -> &mut ModuleConfigItem {
        &mut self.base.p_item
    }
    fn label(&self) -> &PrefsTextField {
        &self.base.label
    }
    fn label_mut(&mut self) -> &mut PrefsTextField {
        &mut self.base.label
    }
    fn name(&self) -> &str {
        &self.base.p_item.name
    }
    fn item_type(&self) -> i32 {
        self.base.p_item.item_type
    }
    fn view_type(&self) -> i32 {
        self.base.view_type
    }
    fn set_view_type(&mut self, view_type: i32) {
        self.base.view_type = view_type;
    }
    fn int_value(&self) -> i32 {
        self.value
    }
    fn float_value(&self) -> f32 {
        self.value as f32
    }
    fn string_value(&self) -> Option<&str> {
        None
    }
    fn frame(&self) -> PrefsRect {
        self.base.frame
    }
    fn set_y_pos(&mut self, y_pos: i32) {
        self.base.set_y_pos(y_pos);
    }
    fn align_with_x_position(&mut self, x_pos: i32) {
        self.base.align_with_x_position(x_pos);
    }
    fn apply_changes(&mut self) -> VlcResult<VlcValue> {
        let val = VlcValue::Int(i64::from(self.value));
        self.base.p_item.value = val.clone();
        Ok(val)
    }
    fn reset_values(&mut self) {
        self.value = item_int_or(&self.base.p_item, 0) as i32;
    }
}

/// `BoolConfigControl` (`CONFIG_ITEM_BOOL`).
#[derive(Debug, Clone, PartialEq)]
pub struct BoolConfigControl {
    pub base: VlcConfigControlBase,
    pub checked: bool,
}

impl BoolConfigControl {
    /// Mirrors `-[BoolConfigControl initWithItem:withView:]`.
    pub fn init_with_item(item: ModuleConfigItem, parent_view: &PrefsView) -> Self {
        let frame = default_item_frame(parent_view, 18.0);
        let checked = item_int_or(&item, 0) != 0;
        let base = VlcConfigControlBase::init_with_frame(frame, item);
        Self { base, checked }
    }
}

impl ConfigControl for BoolConfigControl {
    fn item(&self) -> &ModuleConfigItem {
        &self.base.p_item
    }
    fn item_mut(&mut self) -> &mut ModuleConfigItem {
        &mut self.base.p_item
    }
    fn label(&self) -> &PrefsTextField {
        &self.base.label
    }
    fn label_mut(&mut self) -> &mut PrefsTextField {
        &mut self.base.label
    }
    fn name(&self) -> &str {
        &self.base.p_item.name
    }
    fn item_type(&self) -> i32 {
        self.base.p_item.item_type
    }
    fn view_type(&self) -> i32 {
        self.base.view_type
    }
    fn set_view_type(&mut self, view_type: i32) {
        self.base.view_type = view_type;
    }
    fn int_value(&self) -> i32 {
        i32::from(self.checked)
    }
    fn float_value(&self) -> f32 {
        if self.checked { 1.0 } else { 0.0 }
    }
    fn string_value(&self) -> Option<&str> {
        None
    }
    fn frame(&self) -> PrefsRect {
        self.base.frame
    }
    fn set_y_pos(&mut self, y_pos: i32) {
        self.base.set_y_pos(y_pos);
    }
    fn align_with_x_position(&mut self, x_pos: i32) {
        self.base.align_with_x_position(x_pos);
    }
    fn apply_changes(&mut self) -> VlcResult<VlcValue> {
        let val = VlcValue::Bool(self.checked);
        self.base.p_item.value = val.clone();
        Ok(val)
    }
    fn reset_values(&mut self) {
        self.checked = item_int_or(&self.base.p_item, 0) != 0;
    }
}

/// `FloatConfigControl` (`CONFIG_ITEM_FLOAT` without bounded range).
#[derive(Debug, Clone, PartialEq)]
pub struct FloatConfigControl {
    pub base: VlcConfigControlBase,
    pub value: f32,
}

impl FloatConfigControl {
    /// Mirrors `-[FloatConfigControl initWithItem:withView:]`.
    pub fn init_with_item(item: ModuleConfigItem, parent_view: &PrefsView) -> Self {
        let frame = default_item_frame(parent_view, 24.0);
        let value = item_float_or(&item, 0.0);
        let base = VlcConfigControlBase::init_with_frame(frame, item);
        Self { base, value }
    }

    /// Mirrors `-[FloatConfigControl stepperChanged:]`.
    pub fn stepper_changed(&mut self, new_value: f32) {
        let min = self.base.p_item.min_float;
        let max = self.base.p_item.max_float;
        self.value = if min <= max && new_value.is_finite() {
            new_value.clamp(min, max)
        } else {
            new_value
        };
    }
}

impl ConfigControl for FloatConfigControl {
    fn item(&self) -> &ModuleConfigItem {
        &self.base.p_item
    }
    fn item_mut(&mut self) -> &mut ModuleConfigItem {
        &mut self.base.p_item
    }
    fn label(&self) -> &PrefsTextField {
        &self.base.label
    }
    fn label_mut(&mut self) -> &mut PrefsTextField {
        &mut self.base.label
    }
    fn name(&self) -> &str {
        &self.base.p_item.name
    }
    fn item_type(&self) -> i32 {
        self.base.p_item.item_type
    }
    fn view_type(&self) -> i32 {
        self.base.view_type
    }
    fn set_view_type(&mut self, view_type: i32) {
        self.base.view_type = view_type;
    }
    fn int_value(&self) -> i32 {
        self.value.round() as i32
    }
    fn float_value(&self) -> f32 {
        self.value
    }
    fn string_value(&self) -> Option<&str> {
        None
    }
    fn frame(&self) -> PrefsRect {
        self.base.frame
    }
    fn set_y_pos(&mut self, y_pos: i32) {
        self.base.set_y_pos(y_pos);
    }
    fn align_with_x_position(&mut self, x_pos: i32) {
        self.base.align_with_x_position(x_pos);
    }
    fn apply_changes(&mut self) -> VlcResult<VlcValue> {
        let val = VlcValue::Float(self.value);
        self.base.p_item.value = val.clone();
        Ok(val)
    }
    fn reset_values(&mut self) {
        self.value = item_float_or(&self.base.p_item, 0.0);
    }
}

/// `RangedFloatConfigControl` (`CONFIG_ITEM_FLOAT` with bounded `[min, max]`).
#[derive(Debug, Clone, PartialEq)]
pub struct RangedFloatConfigControl {
    pub base: VlcConfigControlBase,
    pub value: f32,
}

impl RangedFloatConfigControl {
    /// Mirrors `-[RangedFloatConfigControl initWithItem:withView:]`.
    pub fn init_with_item(item: ModuleConfigItem, parent_view: &PrefsView) -> Self {
        let frame = default_item_frame(parent_view, 21.0);
        let value = item_float_or(&item, 0.0);
        let base = VlcConfigControlBase::init_with_frame(frame, item);
        Self { base, value }
    }

    /// Mirrors `-[RangedFloatConfigControl sliderChanged:]`.
    pub fn slider_changed(&mut self, new_value: f32) {
        let min = self.base.p_item.min_float;
        let max = self.base.p_item.max_float;
        self.value = if min <= max && new_value.is_finite() {
            new_value.clamp(min, max)
        } else {
            new_value
        };
    }
}

impl ConfigControl for RangedFloatConfigControl {
    fn item(&self) -> &ModuleConfigItem {
        &self.base.p_item
    }
    fn item_mut(&mut self) -> &mut ModuleConfigItem {
        &mut self.base.p_item
    }
    fn label(&self) -> &PrefsTextField {
        &self.base.label
    }
    fn label_mut(&mut self) -> &mut PrefsTextField {
        &mut self.base.label
    }
    fn name(&self) -> &str {
        &self.base.p_item.name
    }
    fn item_type(&self) -> i32 {
        self.base.p_item.item_type
    }
    fn view_type(&self) -> i32 {
        self.base.view_type
    }
    fn set_view_type(&mut self, view_type: i32) {
        self.base.view_type = view_type;
    }
    fn int_value(&self) -> i32 {
        self.value.round() as i32
    }
    fn float_value(&self) -> f32 {
        self.value
    }
    fn string_value(&self) -> Option<&str> {
        None
    }
    fn frame(&self) -> PrefsRect {
        self.base.frame
    }
    fn set_y_pos(&mut self, y_pos: i32) {
        self.base.set_y_pos(y_pos);
    }
    fn align_with_x_position(&mut self, x_pos: i32) {
        self.base.align_with_x_position(x_pos);
    }
    fn apply_changes(&mut self) -> VlcResult<VlcValue> {
        let val = VlcValue::Float(self.value);
        self.base.p_item.value = val.clone();
        Ok(val)
    }
    fn reset_values(&mut self) {
        self.value = item_float_or(&self.base.p_item, 0.0);
    }
}

/// `ModuleListConfigControl` (`CONFIG_ITEM_MODULE_LIST` / `CONFIG_ITEM_MODULE_LIST_CAT`).
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleListConfigControl {
    pub base: VlcConfigControlBase,
    pub selected_modules: String,
}

impl ModuleListConfigControl {
    /// Mirrors `-[ModuleListConfigControl initWithItem:withView:]`.
    pub fn init_with_item(item: ModuleConfigItem, parent_view: &PrefsView) -> Self {
        let frame = default_item_frame(parent_view, 80.0);
        let selected_modules = item_string_or(&item, "").to_owned();
        let base = VlcConfigControlBase::init_with_frame(frame, item);
        Self {
            base,
            selected_modules,
        }
    }
}

impl ConfigControl for ModuleListConfigControl {
    fn item(&self) -> &ModuleConfigItem {
        &self.base.p_item
    }
    fn item_mut(&mut self) -> &mut ModuleConfigItem {
        &mut self.base.p_item
    }
    fn label(&self) -> &PrefsTextField {
        &self.base.label
    }
    fn label_mut(&mut self) -> &mut PrefsTextField {
        &mut self.base.label
    }
    fn name(&self) -> &str {
        &self.base.p_item.name
    }
    fn item_type(&self) -> i32 {
        self.base.p_item.item_type
    }
    fn view_type(&self) -> i32 {
        self.base.view_type
    }
    fn set_view_type(&mut self, view_type: i32) {
        self.base.view_type = view_type;
    }
    fn int_value(&self) -> i32 {
        0
    }
    fn float_value(&self) -> f32 {
        0.0
    }
    fn string_value(&self) -> Option<&str> {
        Some(&self.selected_modules)
    }
    fn frame(&self) -> PrefsRect {
        self.base.frame
    }
    fn set_y_pos(&mut self, y_pos: i32) {
        self.base.set_y_pos(y_pos);
    }
    fn align_with_x_position(&mut self, x_pos: i32) {
        self.base.align_with_x_position(x_pos);
    }
    fn apply_changes(&mut self) -> VlcResult<VlcValue> {
        let val = VlcValue::String(self.selected_modules.clone());
        self.base.p_item.value = val.clone();
        Ok(val)
    }
    fn reset_values(&mut self) {
        self.selected_modules = item_string_or(&self.base.p_item, "").to_owned();
    }
}

/// `SectionControl` (`CONFIG_SECTION`).
#[derive(Debug, Clone, PartialEq)]
pub struct SectionControl {
    pub base: VlcConfigControlBase,
}

impl SectionControl {
    /// Mirrors `-[SectionControl initWithItem:withView:]`.
    pub fn init_with_item(item: ModuleConfigItem, parent_view: &PrefsView) -> Self {
        let frame = default_item_frame(parent_view, 22.0);
        let base = VlcConfigControlBase::init_with_frame(frame, item);
        Self { base }
    }
}

impl ConfigControl for SectionControl {
    fn item(&self) -> &ModuleConfigItem {
        &self.base.p_item
    }
    fn item_mut(&mut self) -> &mut ModuleConfigItem {
        &mut self.base.p_item
    }
    fn label(&self) -> &PrefsTextField {
        &self.base.label
    }
    fn label_mut(&mut self) -> &mut PrefsTextField {
        &mut self.base.label
    }
    fn name(&self) -> &str {
        &self.base.p_item.name
    }
    fn item_type(&self) -> i32 {
        self.base.p_item.item_type
    }
    fn view_type(&self) -> i32 {
        self.base.view_type
    }
    fn set_view_type(&mut self, view_type: i32) {
        self.base.view_type = view_type;
    }
    fn int_value(&self) -> i32 {
        0
    }
    fn float_value(&self) -> f32 {
        0.0
    }
    fn string_value(&self) -> Option<&str> {
        None
    }
    fn frame(&self) -> PrefsRect {
        self.base.frame
    }
    fn set_y_pos(&mut self, y_pos: i32) {
        self.base.set_y_pos(y_pos);
    }
    fn align_with_x_position(&mut self, x_pos: i32) {
        self.base.align_with_x_position(x_pos);
    }
    fn apply_changes(&mut self) -> VlcResult<VlcValue> {
        Ok(VlcValue::Void)
    }
    fn reset_values(&mut self) {}
}

/// Polymorphic wrapper over all 12 concrete `VLCConfigControl` subclasses.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcConfigControl {
    String(StringConfigControl),
    StringList(StringListConfigControl),
    File(FileConfigControl),
    Module(ModuleConfigControl),
    Integer(IntegerConfigControl),
    IntegerList(IntegerListConfigControl),
    RangedInteger(RangedIntegerConfigControl),
    Bool(BoolConfigControl),
    Float(FloatConfigControl),
    RangedFloat(RangedFloatConfigControl),
    ModuleList(ModuleListConfigControl),
    Section(SectionControl),
}

impl fmt::Display for VlcConfigControl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VlcConfigControl({})", self.name())
    }
}

impl VlcConfigControl {
    /// Mirrors `+[VLCConfigControl newControl:withView:]`.
    /// Returns `None` for unsupported item types (such as `CONFIG_ITEM_KEY`).
    pub fn new_control(item: ModuleConfigItem, parent_view: &PrefsView) -> Option<Self> {
        match item.item_type {
            CONFIG_ITEM_STRING | CONFIG_ITEM_PASSWORD => {
                if item.list_count() == 0 {
                    Some(Self::String(StringConfigControl::init_with_item(
                        item,
                        parent_view,
                    )))
                } else {
                    Some(Self::StringList(StringListConfigControl::init_with_item(
                        item,
                        parent_view,
                    )))
                }
            }
            CONFIG_ITEM_LOADFILE | CONFIG_ITEM_SAVEFILE | CONFIG_ITEM_DIRECTORY => Some(
                Self::File(FileConfigControl::init_with_item(item, parent_view)),
            ),
            CONFIG_ITEM_MODULE => Some(Self::StringList(StringListConfigControl::init_with_item(
                item,
                parent_view,
            ))),
            CONFIG_ITEM_MODULE_CAT => Some(Self::Module(ModuleConfigControl::init_with_item(
                item,
                parent_view,
            ))),
            CONFIG_ITEM_INTEGER => {
                if item.list_count() > 0 {
                    Some(Self::IntegerList(IntegerListConfigControl::init_with_item(
                        item,
                        parent_view,
                    )))
                } else if item.has_int_range() {
                    Some(Self::RangedInteger(
                        RangedIntegerConfigControl::init_with_item(item, parent_view),
                    ))
                } else {
                    Some(Self::Integer(IntegerConfigControl::init_with_item(
                        item,
                        parent_view,
                    )))
                }
            }
            CONFIG_ITEM_BOOL => Some(Self::Bool(BoolConfigControl::init_with_item(
                item,
                parent_view,
            ))),
            CONFIG_ITEM_FLOAT => {
                if item.has_float_range() {
                    Some(Self::RangedFloat(RangedFloatConfigControl::init_with_item(
                        item,
                        parent_view,
                    )))
                } else {
                    Some(Self::Float(FloatConfigControl::init_with_item(
                        item,
                        parent_view,
                    )))
                }
            }
            CONFIG_ITEM_MODULE_LIST | CONFIG_ITEM_MODULE_LIST_CAT => Some(Self::ModuleList(
                ModuleListConfigControl::init_with_item(item, parent_view),
            )),
            CONFIG_SECTION => Some(Self::Section(SectionControl::init_with_item(
                item,
                parent_view,
            ))),
            _ => None,
        }
    }

    /// Checked factory returning `VlcError::Unsupported` when an item type has no control.
    pub fn try_new_control(item: ModuleConfigItem, parent_view: &PrefsView) -> VlcResult<Self> {
        let item_type = item.item_type;
        Self::new_control(item, parent_view).ok_or_else(|| {
            VlcError::Unsupported(format!("unsupported config item type: 0x{item_type:x}"))
        })
    }

    /// Mirrors `+[VLCConfigControl calcVerticalMargin:lastItem:]`.
    pub const fn calc_vertical_margin(cur_item: i32, last_item: i32) -> i32 {
        match cur_item {
            CONFIG_ITEM_STRING | CONFIG_ITEM_PASSWORD => match last_item {
                CONFIG_ITEM_STRING | CONFIG_ITEM_PASSWORD => 8,
                CONFIG_ITEM_STRING_LIST => 7,
                CONFIG_ITEM_LOADFILE | CONFIG_ITEM_SAVEFILE => 8,
                CONFIG_ITEM_MODULE => 4,
                CONFIG_ITEM_INTEGER => 7,
                CONFIG_ITEM_RANGED_INTEGER => 5,
                CONFIG_ITEM_BOOL => 7,
                CONFIG_ITEM_KEY => 6,
                CONFIG_ITEM_MODULE_LIST => 8,
                _ => 20,
            },
            CONFIG_ITEM_STRING_LIST => match last_item {
                CONFIG_ITEM_STRING | CONFIG_ITEM_PASSWORD => 8,
                CONFIG_ITEM_STRING_LIST => 7,
                CONFIG_ITEM_LOADFILE | CONFIG_ITEM_SAVEFILE => 6,
                CONFIG_ITEM_MODULE => 4,
                CONFIG_ITEM_INTEGER => 7,
                CONFIG_ITEM_RANGED_INTEGER => 5,
                CONFIG_ITEM_BOOL => 7,
                CONFIG_ITEM_KEY => 6,
                CONFIG_ITEM_MODULE_LIST => 8,
                _ => 20,
            },
            CONFIG_ITEM_LOADFILE | CONFIG_ITEM_SAVEFILE => match last_item {
                CONFIG_ITEM_STRING | CONFIG_ITEM_PASSWORD => 13,
                CONFIG_ITEM_STRING_LIST => 10,
                CONFIG_ITEM_LOADFILE | CONFIG_ITEM_SAVEFILE => 9,
                CONFIG_ITEM_MODULE => 9,
                CONFIG_ITEM_INTEGER => 10,
                CONFIG_ITEM_RANGED_INTEGER => 8,
                CONFIG_ITEM_BOOL => 10,
                CONFIG_ITEM_KEY => 9,
                CONFIG_ITEM_MODULE_LIST => 11,
                _ => 23,
            },
            CONFIG_ITEM_MODULE => match last_item {
                CONFIG_ITEM_STRING | CONFIG_ITEM_PASSWORD => 8,
                CONFIG_ITEM_STRING_LIST => 7,
                CONFIG_ITEM_LOADFILE | CONFIG_ITEM_SAVEFILE => 6,
                CONFIG_ITEM_MODULE => 5,
                CONFIG_ITEM_INTEGER => 7,
                CONFIG_ITEM_RANGED_INTEGER => 6,
                CONFIG_ITEM_BOOL => 8,
                CONFIG_ITEM_KEY => 7,
                CONFIG_ITEM_MODULE_LIST => 9,
                _ => 20,
            },
            CONFIG_ITEM_INTEGER => match last_item {
                CONFIG_ITEM_STRING | CONFIG_ITEM_PASSWORD => 8,
                CONFIG_ITEM_STRING_LIST => 7,
                CONFIG_ITEM_LOADFILE | CONFIG_ITEM_SAVEFILE => 6,
                CONFIG_ITEM_MODULE => 4,
                CONFIG_ITEM_INTEGER => 7,
                CONFIG_ITEM_RANGED_INTEGER => 5,
                CONFIG_ITEM_BOOL => 7,
                CONFIG_ITEM_KEY => 6,
                CONFIG_ITEM_MODULE_LIST => 8,
                _ => 20,
            },
            CONFIG_ITEM_RANGED_INTEGER => match last_item {
                CONFIG_ITEM_STRING | CONFIG_ITEM_PASSWORD => 8,
                CONFIG_ITEM_STRING_LIST => 7,
                CONFIG_ITEM_LOADFILE | CONFIG_ITEM_SAVEFILE => 8,
                CONFIG_ITEM_MODULE => 4,
                CONFIG_ITEM_INTEGER => 7,
                CONFIG_ITEM_RANGED_INTEGER => 5,
                CONFIG_ITEM_BOOL => 7,
                CONFIG_ITEM_KEY => 6,
                CONFIG_ITEM_MODULE_LIST => 8,
                _ => 20,
            },
            CONFIG_ITEM_BOOL => match last_item {
                CONFIG_ITEM_STRING | CONFIG_ITEM_PASSWORD => 10,
                CONFIG_ITEM_STRING_LIST => 9,
                CONFIG_ITEM_LOADFILE | CONFIG_ITEM_SAVEFILE => 8,
                CONFIG_ITEM_MODULE => 6,
                CONFIG_ITEM_INTEGER => 9,
                CONFIG_ITEM_RANGED_INTEGER => 7,
                CONFIG_ITEM_BOOL => 7,
                CONFIG_ITEM_KEY => 5,
                CONFIG_ITEM_MODULE_LIST => 10,
                _ => 20,
            },
            CONFIG_ITEM_KEY => match last_item {
                CONFIG_ITEM_STRING | CONFIG_ITEM_PASSWORD => 8,
                CONFIG_ITEM_STRING_LIST => 7,
                CONFIG_ITEM_LOADFILE | CONFIG_ITEM_SAVEFILE => 6,
                CONFIG_ITEM_MODULE => 6,
                CONFIG_ITEM_INTEGER => 7,
                CONFIG_ITEM_RANGED_INTEGER => 5,
                CONFIG_ITEM_BOOL => 7,
                CONFIG_ITEM_KEY => 8,
                CONFIG_ITEM_MODULE_LIST => 10,
                _ => 20,
            },
            CONFIG_ITEM_MODULE_LIST => match last_item {
                CONFIG_ITEM_STRING | CONFIG_ITEM_PASSWORD => 10,
                CONFIG_ITEM_STRING_LIST => 7,
                CONFIG_ITEM_LOADFILE | CONFIG_ITEM_SAVEFILE => 6,
                CONFIG_ITEM_MODULE => 6,
                CONFIG_ITEM_INTEGER => 9,
                CONFIG_ITEM_RANGED_INTEGER => 5,
                CONFIG_ITEM_BOOL => 7,
                CONFIG_ITEM_KEY => 5,
                CONFIG_ITEM_MODULE_LIST => 8,
                _ => 20,
            },
            _ => 20,
        }
    }

    fn as_control(&self) -> &dyn ConfigControl {
        match self {
            Self::String(c) => c,
            Self::StringList(c) => c,
            Self::File(c) => c,
            Self::Module(c) => c,
            Self::Integer(c) => c,
            Self::IntegerList(c) => c,
            Self::RangedInteger(c) => c,
            Self::Bool(c) => c,
            Self::Float(c) => c,
            Self::RangedFloat(c) => c,
            Self::ModuleList(c) => c,
            Self::Section(c) => c,
        }
    }

    fn as_control_mut(&mut self) -> &mut dyn ConfigControl {
        match self {
            Self::String(c) => c,
            Self::StringList(c) => c,
            Self::File(c) => c,
            Self::Module(c) => c,
            Self::Integer(c) => c,
            Self::IntegerList(c) => c,
            Self::RangedInteger(c) => c,
            Self::Bool(c) => c,
            Self::Float(c) => c,
            Self::RangedFloat(c) => c,
            Self::ModuleList(c) => c,
            Self::Section(c) => c,
        }
    }
}

impl ConfigControl for VlcConfigControl {
    fn item(&self) -> &ModuleConfigItem {
        self.as_control().item()
    }
    fn item_mut(&mut self) -> &mut ModuleConfigItem {
        self.as_control_mut().item_mut()
    }
    fn label(&self) -> &PrefsTextField {
        self.as_control().label()
    }
    fn label_mut(&mut self) -> &mut PrefsTextField {
        self.as_control_mut().label_mut()
    }
    fn name(&self) -> &str {
        self.as_control().name()
    }
    fn item_type(&self) -> i32 {
        self.as_control().item_type()
    }
    fn view_type(&self) -> i32 {
        self.as_control().view_type()
    }
    fn set_view_type(&mut self, view_type: i32) {
        self.as_control_mut().set_view_type(view_type);
    }
    fn int_value(&self) -> i32 {
        self.as_control().int_value()
    }
    fn float_value(&self) -> f32 {
        self.as_control().float_value()
    }
    fn string_value(&self) -> Option<&str> {
        self.as_control().string_value()
    }
    fn frame(&self) -> PrefsRect {
        self.as_control().frame()
    }
    fn set_y_pos(&mut self, y_pos: i32) {
        self.as_control_mut().set_y_pos(y_pos);
    }
    fn align_with_x_position(&mut self, x_pos: i32) {
        self.as_control_mut().align_with_x_position(x_pos);
    }
    fn apply_changes(&mut self) -> VlcResult<VlcValue> {
        self.as_control_mut().apply_changes()
    }
    fn reset_values(&mut self) {
        self.as_control_mut().reset_values();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parent() -> PrefsView {
        PrefsView::new(PrefsRect::new(0.0, 0.0, 480.0, 320.0))
    }

    #[test]
    fn new_control_dispatches_all_widget_subclasses() {
        let p = parent();

        let str_item = ModuleConfigItem::new(
            CONFIG_ITEM_STRING,
            "audio-device",
            VlcValue::String("default".into()),
        );
        assert!(matches!(
            VlcConfigControl::new_control(str_item, &p),
            Some(VlcConfigControl::String(_))
        ));

        let mut str_list_item = ModuleConfigItem::new(
            CONFIG_ITEM_STRING,
            "deinterlace-mode",
            VlcValue::String("auto".into()),
        );
        str_list_item.string_list = vec!["auto".into(), "yadif".into()];
        let str_list_ctrl = VlcConfigControl::new_control(str_list_item, &p).unwrap();
        assert!(matches!(str_list_ctrl, VlcConfigControl::StringList(_)));
        assert_eq!(str_list_ctrl.view_type(), CONFIG_ITEM_STRING_LIST);

        let mut ranged_int =
            ModuleConfigItem::new(CONFIG_ITEM_INTEGER, "volume", VlcValue::Int(100));
        ranged_int.min_int = 0;
        ranged_int.max_int = 200;
        let ranged_ctrl = VlcConfigControl::new_control(ranged_int, &p).unwrap();
        assert!(matches!(ranged_ctrl, VlcConfigControl::RangedInteger(_)));
        assert_eq!(ranged_ctrl.view_type(), CONFIG_ITEM_RANGED_INTEGER);

        let mut ranged_float =
            ModuleConfigItem::new(CONFIG_ITEM_FLOAT, "rate", VlcValue::Float(1.0));
        ranged_float.min_float = 0.25;
        ranged_float.max_float = 4.0;
        assert!(matches!(
            VlcConfigControl::new_control(ranged_float, &p),
            Some(VlcConfigControl::RangedFloat(_))
        ));

        let section = ModuleConfigItem::new(CONFIG_SECTION, "general", VlcValue::Void);
        assert!(matches!(
            VlcConfigControl::new_control(section, &p),
            Some(VlcConfigControl::Section(_))
        ));

        let key = ModuleConfigItem::new(CONFIG_ITEM_KEY, "key-play", VlcValue::Int(32));
        assert!(VlcConfigControl::try_new_control(key, &p).is_err());
    }

    #[test]
    fn calc_vertical_margin_matches_upstream_matrix() {
        assert_eq!(
            VlcConfigControl::calc_vertical_margin(CONFIG_ITEM_STRING, CONFIG_ITEM_MODULE),
            4
        );
        assert_eq!(
            VlcConfigControl::calc_vertical_margin(CONFIG_ITEM_LOADFILE, CONFIG_ITEM_STRING),
            13
        );
        assert_eq!(
            VlcConfigControl::calc_vertical_margin(CONFIG_ITEM_LOADFILE, CONFIG_SECTION),
            23
        );
        assert_eq!(
            VlcConfigControl::calc_vertical_margin(CONFIG_ITEM_BOOL, CONFIG_ITEM_KEY),
            5
        );
        assert_eq!(
            VlcConfigControl::calc_vertical_margin(CONFIG_SECTION, CONFIG_ITEM_STRING),
            20
        );
    }

    #[test]
    fn control_actions_clamp_apply_and_reset() {
        let p = parent();

        let mut ranged_int =
            ModuleConfigItem::new(CONFIG_ITEM_INTEGER, "threads", VlcValue::Int(4));
        ranged_int.min_int = 1;
        ranged_int.max_int = 16;
        let mut slider = RangedIntegerConfigControl::init_with_item(ranged_int, &p);
        slider.slider_changed(99);
        assert_eq!(slider.int_value(), 16);
        assert_eq!(slider.apply_changes().unwrap(), VlcValue::Int(16));
        slider.slider_changed(-3);
        assert_eq!(slider.int_value(), 1);
        slider.reset_values();
        assert_eq!(slider.int_value(), 16);

        let file_item = ModuleConfigItem::new(
            CONFIG_ITEM_LOADFILE,
            "input-record-path",
            VlcValue::String("/tmp/a.ts".into()),
        );
        let mut file_ctrl = FileConfigControl::init_with_item(file_item, &p);
        file_ctrl.open_file_dialog(Some("/tmp/b.ts"));
        assert_eq!(file_ctrl.string_value(), Some("/tmp/b.ts"));
        assert_eq!(
            file_ctrl.apply_changes().unwrap(),
            VlcValue::String("/tmp/b.ts".into())
        );
    }

    #[test]
    fn geometry_and_keys_menu_work_cleanly() {
        let p = parent();
        let mut item = ModuleConfigItem::new(CONFIG_ITEM_BOOL, "fullscreen", VlcValue::Bool(true));
        item.text = "Fullscreen".into();

        let mut ctrl = VlcConfigControl::new_control(item, &p).unwrap();
        assert_eq!(ctrl.int_value(), 1);
        assert!(ctrl.label_size() > 0);

        ctrl.set_y_pos(42);
        ctrl.align_with_x_position(120);
        assert_eq!(ctrl.frame().x, 120.0);
        assert_eq!(ctrl.frame().y, 42.0);

        let mut guard = global_keys_menu().lock().unwrap();
        let menu = guard.get_or_insert_with(KeysMenu::new);
        menu.add_item("Play/Pause", 32);
        assert!(!menu.items.is_empty());
    }
}
