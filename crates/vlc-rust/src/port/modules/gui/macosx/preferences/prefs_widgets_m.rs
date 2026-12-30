//! Pure-Rust port of VLC's macOS preferences control widgets.
//!
//! Upstream source: `videolan/vlc` — `modules/gui/macosx/preferences/prefs_widgets.m`
//! (and declarations in `modules/gui/macosx/preferences/prefs_widgets.h`).
//!
//! # License / Provenance
//! Ported from `modules/gui/macosx/preferences/prefs_widgets.m`, originally
//! Copyright (C) 2002-2012 VLC authors and VideoLAN, licensed under
//! GPL-2.0-or-later / LGPL-2.1-or-later.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Pasteboard drag type identifier used when reordering module rows.
pub const VLC_PREFS_WIDGET_MODULE_DRAG_TYPE: &str = "VLC media player module";

// ---------------------------------------------------------------------------
// Configuration item type constants (from `vlc_plugin.h` & `prefs_widgets.m`)
// ---------------------------------------------------------------------------

pub const CONFIG_HINT_CATEGORY: u8 = 0x02;
pub const CONFIG_SUBCATEGORY: u8 = 0x07;
pub const CONFIG_SECTION: u8 = 0x08;

pub const CONFIG_ITEM_FLOAT: u8 = 1 << 5;
pub const CONFIG_ITEM_INTEGER: u8 = 2 << 5;
pub const CONFIG_ITEM_RGB: u8 = CONFIG_ITEM_INTEGER | 0x01;
pub const CONFIG_ITEM_BOOL: u8 = 3 << 5;
pub const CONFIG_ITEM_STRING: u8 = 4 << 5;
pub const CONFIG_ITEM_PASSWORD: u8 = CONFIG_ITEM_STRING | 0x01;
pub const CONFIG_ITEM_KEY: u8 = CONFIG_ITEM_STRING | 0x02;
pub const CONFIG_ITEM_MODULE: u8 = CONFIG_ITEM_STRING | 0x04;
pub const CONFIG_ITEM_MODULE_CAT: u8 = CONFIG_ITEM_STRING | 0x05;
pub const CONFIG_ITEM_MODULE_LIST: u8 = CONFIG_ITEM_STRING | 0x06;
pub const CONFIG_ITEM_MODULE_LIST_CAT: u8 = CONFIG_ITEM_STRING | 0x07;
pub const CONFIG_ITEM_LOADFILE: u8 = CONFIG_ITEM_STRING | 0x0C;
pub const CONFIG_ITEM_SAVEFILE: u8 = CONFIG_ITEM_STRING | 0x0D;
pub const CONFIG_ITEM_DIRECTORY: u8 = CONFIG_ITEM_STRING | 0x0E;
pub const CONFIG_ITEM_FONT: u8 = CONFIG_ITEM_STRING | 0x0F;

/// Virtual view-type identifiers defined locally in `prefs_widgets.m`.
pub const CONFIG_ITEM_STRING_LIST: u8 = CONFIG_ITEM_STRING + 10;
pub const CONFIG_ITEM_RANGED_INTEGER: u8 = CONFIG_ITEM_INTEGER + 10;

// ---------------------------------------------------------------------------
// Layout & glyph constants
// ---------------------------------------------------------------------------

pub const PREFS_WRAP: usize = 300;
pub const OFFSET_RIGHT: i32 = 20;
pub const OFFSET_BETWEEN: i32 = 2;

/// `VLCUIUnits.largeSpacing` (16 pt).
pub const LARGE_SPACING: f64 = 16.0;

pub const UPWARDS_WHITE_ARROW: &str = "\u{21E7}";
pub const OPTION_KEY: &str = "\u{2325}";
pub const UP_ARROWHEAD: &str = "\u{2303}";
pub const PLACE_OF_INTEREST_SIGN: &str = "\u{2318}";

// ---------------------------------------------------------------------------
// AppKit-equivalent geometry and widget descriptors
// ---------------------------------------------------------------------------

/// 2D rectangle equivalent to Cocoa `NSRect` / `CGRect`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Text alignment equivalent to `NSTextAlignment`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlignment {
    #[default]
    Left,
    Right,
    Center,
}

/// View autoresizing mask flags equivalent to `NSAutoresizingMaskOptions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AutoresizingMask(pub u32);

impl AutoresizingMask {
    pub const NOT_SIZABLE: Self = Self(0);
    pub const VIEW_MIN_X_MARGIN: Self = Self(1 << 0);
    pub const VIEW_WIDTH_SIZABLE: Self = Self(1 << 1);
    pub const VIEW_MAX_X_MARGIN: Self = Self(1 << 2);
    pub const VIEW_MIN_Y_MARGIN: Self = Self(1 << 3);
    pub const VIEW_HEIGHT_SIZABLE: Self = Self(1 << 4);
    pub const VIEW_MAX_Y_MARGIN: Self = Self(1 << 5);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Image position relative to button title (`NSCellImagePosition`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ImagePosition {
    #[default]
    Left,
    Right,
}

/// Table drop operation (`NSTableViewDropOperation`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableDropOperation {
    On,
    Above,
}

/// Drag operation flags (`NSDragOperation`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragOperation {
    None,
    Generic,
}

/// Label control state (`NSTextField` configured as a non-selectable label).
#[derive(Debug, Clone, PartialEq)]
pub struct LabelWidget {
    pub frame: Rect,
    pub text: String,
    pub tooltip: String,
    pub selectable: bool,
    pub bold: bool,
    pub alignment: TextAlignment,
    pub autoresizing_mask: AutoresizingMask,
}

impl LabelWidget {
    /// Mirrors `ADD_LABEL(o_label, superFrame, x_offset, my_y_offset, label, tooltip)`.
    pub fn add_label(
        super_frame: Rect,
        x_offset: f64,
        my_y_offset: f64,
        label: impl Into<String>,
        tooltip: impl Into<String>,
    ) -> Self {
        let text = label.into();
        let approx_width = estimate_label_width(&text, false);
        let frame = Rect::new(
            x_offset - 3.0,
            super_frame.height - 17.0 + my_y_offset,
            approx_width,
            17.0,
        );
        Self {
            frame,
            text,
            tooltip: tooltip.into(),
            selectable: false,
            bold: false,
            alignment: TextAlignment::Left,
            autoresizing_mask: AutoresizingMask::NOT_SIZABLE,
        }
    }

    pub fn set_int_value(&mut self, val: i64) {
        self.text = val.to_string();
        self.size_to_fit();
    }

    pub fn set_integer_value(&mut self, val: i64) {
        self.set_int_value(val);
    }

    pub fn set_float_value(&mut self, val: f32) {
        self.text = format_float_compact(val);
        self.size_to_fit();
    }

    pub fn size_to_fit(&mut self) {
        self.frame.width = estimate_label_width(&self.text, self.bold);
    }
}

/// Editable text field state (`NSTextField` / `NSSecureTextField`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextFieldWidget {
    pub frame: Rect,
    pub string_value: String,
    pub tooltip: String,
    pub secure: bool,
    pub autoresizing_mask: AutoresizingMask,
}

impl TextFieldWidget {
    /// Mirrors `ADD_TEXTFIELD` and `ADD_SECURETEXTFIELD`.
    pub fn add_textfield(
        _super_frame: Rect,
        x_offset: f64,
        my_y_offset: f64,
        width: f64,
        tooltip: impl Into<String>,
        init_value: impl Into<String>,
        secure: bool,
    ) -> Self {
        Self {
            frame: Rect::new(x_offset, my_y_offset, width, 22.0),
            string_value: init_value.into(),
            tooltip: tooltip.into(),
            secure,
            autoresizing_mask: AutoresizingMask::NOT_SIZABLE,
        }
    }

    pub fn int_value(&self) -> i32 {
        parse_c_int(&self.string_value)
    }

    pub fn set_int_value(&mut self, val: i32) {
        self.string_value = val.to_string();
    }

    pub fn set_integer_value(&mut self, val: i64) {
        self.string_value = val.to_string();
    }

    pub fn float_value(&self) -> f32 {
        parse_c_float(&self.string_value)
    }

    pub fn set_float_value(&mut self, val: f32) {
        self.string_value = format_float_compact(val);
    }
}

/// Combo box state (`NSComboBox`).
#[derive(Debug, Clone, PartialEq)]
pub struct ComboBoxWidget {
    pub frame: Rect,
    pub tooltip: String,
    pub uses_data_source: bool,
    pub number_of_visible_items: usize,
    pub completes: bool,
}

impl ComboBoxWidget {
    /// Mirrors `ADD_COMBO`.
    pub fn add_combo(
        super_frame: Rect,
        x_offset: f64,
        my_y_offset: f64,
        x2_offset: f64,
        tooltip: impl Into<String>,
    ) -> Self {
        let x = x_offset + 2.0;
        let width = super_frame.width + 2.0 - x - x2_offset;
        Self {
            frame: Rect::new(x, my_y_offset, width, 26.0),
            tooltip: tooltip.into(),
            uses_data_source: true,
            number_of_visible_items: 10,
            completes: true,
        }
    }
}

/// Push button state (`NSButton` configured via `ADD_RIGHT_BUTTON`).
#[derive(Debug, Clone, PartialEq)]
pub struct ButtonWidget {
    pub frame: Rect,
    pub title: String,
    pub tooltip: String,
    pub autoresizing_mask: AutoresizingMask,
}

impl ButtonWidget {
    /// Mirrors `ADD_RIGHT_BUTTON`.
    pub fn add_right_button(
        super_frame: Rect,
        _x_offset: f64,
        my_y_offset: f64,
        tooltip: impl Into<String>,
        title: impl Into<String>,
    ) -> Self {
        let title = title.into();
        let fitted_width = estimate_label_width(&title, false) + 16.0;
        let x = super_frame.width - fitted_width - 6.0;
        let y = my_y_offset - 6.0;
        Self {
            frame: Rect::new(x, y, fitted_width + 12.0, 32.0),
            title,
            tooltip: tooltip.into(),
            autoresizing_mask: AutoresizingMask::VIEW_MIN_X_MARGIN,
        }
    }
}

/// Item stored inside an `NSPopUpButton` menu.
#[derive(Debug, Clone, PartialEq)]
pub struct PopUpItem {
    pub title: String,
    pub represented_string: Option<String>,
    pub represented_int: Option<i64>,
    pub tag: isize,
}

/// Pop-up button state (`NSPopUpButton`).
#[derive(Debug, Clone, PartialEq)]
pub struct PopUpButtonWidget {
    pub frame: Rect,
    pub tooltip: String,
    pub items: Vec<PopUpItem>,
    pub selected_index: Option<usize>,
    pub autoresizing_mask: AutoresizingMask,
}

impl PopUpButtonWidget {
    /// Mirrors `ADD_POPUP`.
    pub fn add_popup(
        super_frame: Rect,
        x_offset: f64,
        my_y_offset: f64,
        x2_offset: f64,
        tooltip: impl Into<String>,
    ) -> Self {
        let x = x_offset - 1.0;
        let width = super_frame.width + 2.0 - x - x2_offset;
        Self {
            frame: Rect::new(x, my_y_offset, width, 26.0),
            tooltip: tooltip.into(),
            items: Vec::new(),
            selected_index: None,
            autoresizing_mask: AutoresizingMask::VIEW_WIDTH_SIZABLE,
        }
    }

    pub fn remove_all_items(&mut self) {
        self.items.clear();
        self.selected_index = None;
    }

    pub fn add_item_with_title(&mut self, title: impl Into<String>) -> usize {
        self.items.push(PopUpItem {
            title: title.into(),
            represented_string: None,
            represented_int: None,
            tag: 0,
        });
        let idx = self.items.len() - 1;
        if self.selected_index.is_none() {
            self.selected_index = Some(idx);
        }
        idx
    }

    pub fn select_last_item(&mut self) {
        if !self.items.is_empty() {
            self.selected_index = Some(self.items.len() - 1);
        }
    }

    pub fn select_item(&mut self, index: usize) {
        if index < self.items.len() {
            self.selected_index = Some(index);
        }
    }

    pub fn selected_item(&self) -> Option<&PopUpItem> {
        self.selected_index.and_then(|idx| self.items.get(idx))
    }

    pub fn title_of_selected_item(&self) -> Option<&str> {
        self.selected_item().map(|item| item.title.as_str())
    }
}

/// Stepper control state (`NSStepper`).
#[derive(Debug, Clone, PartialEq)]
pub struct StepperWidget {
    pub frame: Rect,
    pub tooltip: String,
    pub min_value: f64,
    pub max_value: f64,
    pub value: f64,
    pub autoresizing_mask: AutoresizingMask,
}

impl StepperWidget {
    /// Mirrors `ADD_STEPPER`.
    pub fn add_stepper(
        _super_frame: Rect,
        x_offset: f64,
        my_y_offset: f64,
        tooltip: impl Into<String>,
        lower: f64,
        higher: f64,
    ) -> Self {
        Self {
            frame: Rect::new(x_offset, my_y_offset, 23.0, 24.0),
            tooltip: tooltip.into(),
            min_value: lower,
            max_value: higher,
            value: 0.0,
            autoresizing_mask: AutoresizingMask::VIEW_MAX_X_MARGIN,
        }
    }

    pub fn set_int_value(&mut self, val: i32) {
        self.value = (val as f64).clamp(self.min_value, self.max_value);
    }

    pub fn set_integer_value(&mut self, val: i64) {
        self.value = (val as f64).clamp(self.min_value, self.max_value);
    }

    pub fn int_value(&self) -> i32 {
        self.value.trunc() as i32
    }

    pub fn set_float_value(&mut self, val: f32) {
        self.value = (val as f64).clamp(self.min_value, self.max_value);
    }

    pub fn float_value(&self) -> f32 {
        self.value as f32
    }
}

/// Slider control state (`NSSlider`).
#[derive(Debug, Clone, PartialEq)]
pub struct SliderWidget {
    pub frame: Rect,
    pub tooltip: String,
    pub min_value: f64,
    pub max_value: f64,
    pub value: f64,
    pub autoresizing_mask: AutoresizingMask,
}

impl SliderWidget {
    /// Mirrors `ADD_SLIDER`.
    pub fn add_slider(
        _super_frame: Rect,
        x_offset: f64,
        my_y_offset: f64,
        width: f64,
        tooltip: impl Into<String>,
        lower: f64,
        higher: f64,
    ) -> Self {
        Self {
            frame: Rect::new(x_offset, my_y_offset, width.max(0.0), 21.0),
            tooltip: tooltip.into(),
            min_value: lower,
            max_value: higher,
            value: lower,
            autoresizing_mask: AutoresizingMask::VIEW_WIDTH_SIZABLE,
        }
    }

    pub fn set_int_value(&mut self, val: i32) {
        self.value = (val as f64).clamp(self.min_value, self.max_value);
    }

    pub fn set_integer_value(&mut self, val: i64) {
        self.value = (val as f64).clamp(self.min_value, self.max_value);
    }

    pub fn int_value(&self) -> i32 {
        self.value.round() as i32
    }

    pub fn set_float_value(&mut self, val: f32) {
        self.value = (val as f64).clamp(self.min_value, self.max_value);
    }

    pub fn float_value(&self) -> f32 {
        self.value as f32
    }
}

/// Checkbox control state (`NSButton` with `NSSwitchButton`).
#[derive(Debug, Clone, PartialEq)]
pub struct CheckboxWidget {
    pub frame: Rect,
    pub title: String,
    pub tooltip: String,
    pub checked: bool,
    pub image_position: ImagePosition,
    pub autoresizing_mask: AutoresizingMask,
}

impl CheckboxWidget {
    /// Mirrors `ADD_CHECKBOX`.
    pub fn add_checkbox(
        super_frame: Rect,
        x_offset: f64,
        my_y_offset: f64,
        label: impl Into<String>,
        tooltip: impl Into<String>,
        init_value: i32,
        position: ImagePosition,
    ) -> Self {
        let title = label.into();
        let width = estimate_label_width(&title, false) + 22.0;
        Self {
            frame: Rect::new(
                x_offset - 2.0,
                super_frame.height - 18.0 + my_y_offset,
                width,
                18.0,
            ),
            title,
            tooltip: tooltip.into(),
            checked: init_value != 0,
            image_position: position,
            autoresizing_mask: AutoresizingMask::NOT_SIZABLE,
        }
    }

    pub fn int_value(&self) -> i32 {
        i32::from(self.checked)
    }

    pub fn set_state(&mut self, state: i64) {
        self.checked = state != 0;
    }
}

/// Row entry in `ModuleListConfigControl`'s `o_modulearray`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleListEntry {
    pub module_name: String,
    pub module_long_name: String,
    pub enabled: bool,
}

/// Column definition inside `NSTableView`.
#[derive(Debug, Clone, PartialEq)]
pub struct TableColumn {
    pub identifier: String,
    pub header_title: String,
    pub width: f64,
}

/// Table cell value returned by `tableView:objectValueForTableColumn:row:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableCellValue {
    Bool(bool),
    Text(String),
}

/// Table state for `ModuleListConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct TableViewWidget {
    pub frame: Rect,
    pub uses_alternating_row_background_colors: bool,
    pub columns: Vec<TableColumn>,
    pub registered_drag_types: Vec<String>,
    pub drop_row: Option<usize>,
    pub drop_operation: Option<TableDropOperation>,
    pub needs_display: bool,
    pub autoresizing_mask: AutoresizingMask,
}

// ---------------------------------------------------------------------------
// VLC configuration item & module registry abstractions
// ---------------------------------------------------------------------------

/// Typed value inside `module_value_t`.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigValue {
    String(Option<String>),
    Int(i64),
    Float(f32),
}

impl Default for ConfigValue {
    fn default() -> Self {
        Self::Int(0)
    }
}

impl ConfigValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(Some(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_int(&self) -> i64 {
        match self {
            Self::Int(v) => *v,
            Self::Float(v) => *v as i64,
            Self::String(_) => 0,
        }
    }

    pub fn as_float(&self) -> f32 {
        match self {
            Self::Float(v) => *v,
            Self::Int(v) => *v as f32,
            Self::String(_) => 0.0,
        }
    }
}

/// Rust representation of `module_config_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleConfigItem {
    pub config_type: u8,
    pub psz_type: Option<String>,
    pub name: String,
    pub text: String,
    pub longtext: String,
    pub value: ConfigValue,
    pub orig: ConfigValue,
    pub min: ConfigValue,
    pub max: ConfigValue,
    pub list_count: u16,
    pub str_choices: Vec<(String, String)>,
    pub int_choices: Vec<(i64, String)>,
}

impl ModuleConfigItem {
    pub fn new(config_type: u8, name: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            config_type,
            psz_type: None,
            name: name.into(),
            text: text.into(),
            longtext: String::new(),
            value: ConfigValue::default(),
            orig: ConfigValue::default(),
            min: ConfigValue::default(),
            max: ConfigValue::default(),
            list_count: 0,
            str_choices: Vec::new(),
            int_choices: Vec::new(),
        }
    }
}

/// Descriptor for a VLC module (`module_t`) used by `ModuleConfigControl`
/// and `ModuleListConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcModuleInfo {
    pub object_name: String,
    pub long_name: String,
    pub is_main: bool,
    pub provides: Vec<String>,
    pub configs: Vec<ModuleConfigItem>,
}

impl VlcModuleInfo {
    pub fn provides_capability(&self, cap: Option<&str>) -> bool {
        match cap {
            Some(c) => self.provides.iter().any(|p| p == c),
            None => false,
        }
    }
}

/// Abstraction over VLC's global `config_*`, `var_Set`, and `module_list_*` APIs.
pub trait ConfigStore {
    fn get_int(&self, name: &str) -> i64;
    fn put_int(&mut self, name: &str, val: i64);
    fn get_float(&self, name: &str) -> f32;
    fn put_float(&mut self, name: &str, val: f32);
    fn get_psz(&self, name: &str) -> Option<String>;
    fn put_psz(&mut self, name: &str, val: Option<&str>);
    fn get_int_choices(&self, name: &str) -> Vec<(i64, String)>;
    fn get_psz_choices(&self, name: &str) -> Vec<(String, String)>;
    fn var_set(&mut self, name: &str, val: VlcValue);
    fn modules(&self) -> &[VlcModuleInfo];
}

/// In-memory implementation of [`ConfigStore`] for standalone use and testing.
#[derive(Debug, Clone, Default)]
pub struct MemoryConfigStore {
    pub ints: HashMap<String, i64>,
    pub floats: HashMap<String, f32>,
    pub strings: HashMap<String, Option<String>>,
    pub int_choices: HashMap<String, Vec<(i64, String)>>,
    pub psz_choices: HashMap<String, Vec<(String, String)>>,
    pub vars: HashMap<String, VlcValue>,
    pub module_list: Vec<VlcModuleInfo>,
}

impl ConfigStore for MemoryConfigStore {
    fn get_int(&self, name: &str) -> i64 {
        self.ints.get(name).copied().unwrap_or(0)
    }

    fn put_int(&mut self, name: &str, val: i64) {
        self.ints.insert(name.to_string(), val);
    }

    fn get_float(&self, name: &str) -> f32 {
        self.floats.get(name).copied().unwrap_or(0.0)
    }

    fn put_float(&mut self, name: &str, val: f32) {
        self.floats.insert(name.to_string(), val);
    }

    fn get_psz(&self, name: &str) -> Option<String> {
        self.strings.get(name).cloned().flatten()
    }

    fn put_psz(&mut self, name: &str, val: Option<&str>) {
        self.strings
            .insert(name.to_string(), val.map(|s| s.to_string()));
    }

    fn get_int_choices(&self, name: &str) -> Vec<(i64, String)> {
        self.int_choices.get(name).cloned().unwrap_or_default()
    }

    fn get_psz_choices(&self, name: &str) -> Vec<(String, String)> {
        self.psz_choices.get(name).cloned().unwrap_or_default()
    }

    fn var_set(&mut self, name: &str, val: VlcValue) {
        self.vars.insert(name.to_string(), val);
    }

    fn modules(&self) -> &[VlcModuleInfo] {
        &self.module_list
    }
}

// ---------------------------------------------------------------------------
// Base control state (`VLCConfigControl`)
// ---------------------------------------------------------------------------

/// Shared base fields matching `VLCConfigControl` in `prefs_widgets.h` / `.m`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcConfigControlBase {
    pub frame: Rect,
    pub item: ModuleConfigItem,
    pub control_type: u8,
    pub view_type: u8,
    pub label: Option<LabelWidget>,
    pub autoresizing_mask: AutoresizingMask,
}

impl VlcConfigControlBase {
    pub fn new(frame: Rect, item: ModuleConfigItem) -> Self {
        let control_type = item.config_type;
        Self {
            frame,
            item,
            control_type,
            view_type: 0,
            label: None,
            autoresizing_mask: AutoresizingMask::VIEW_WIDTH_SIZABLE
                .union(AutoresizingMask::VIEW_MIN_Y_MARGIN),
        }
    }

    pub fn name(&self) -> &str {
        &self.item.name
    }

    pub fn set_y_pos(&mut self, y_pos: i32) {
        self.frame.y = y_pos as f64;
    }

    pub fn label_size(&self) -> i32 {
        self.label
            .as_ref()
            .map(|l| l.frame.width as i32)
            .unwrap_or(0)
    }
}

// ---------------------------------------------------------------------------
// Concrete control structs
// ---------------------------------------------------------------------------

/// Port of `StringConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct StringConfigControl {
    pub base: VlcConfigControlBase,
    pub textfield: TextFieldWidget,
}

impl StringConfigControl {
    pub fn new(item: &ModuleConfigItem, parent_frame: Rect) -> Self {
        let left_margin = LARGE_SPACING;
        let right_margin = LARGE_SPACING;
        let main_frame = Rect::new(
            left_margin,
            0.0,
            parent_frame.width - left_margin - right_margin,
            22.0,
        );

        let mut base = VlcConfigControlBase::new(main_frame, item.clone());
        base.view_type = if item.config_type == CONFIG_ITEM_PASSWORD {
            CONFIG_ITEM_PASSWORD
        } else {
            CONFIG_ITEM_STRING
        };

        let tooltip = wrap_string_to_width(&item.longtext, PREFS_WRAP);
        let label = LabelWidget::add_label(main_frame, 0.0, -3.0, &item.text, &tooltip);
        let label_width = label.frame.width;
        base.label = Some(label);

        let init_val = item.value.as_str().unwrap_or("");
        let mut textfield = TextFieldWidget::add_textfield(
            main_frame,
            label_width + 2.0,
            0.0,
            main_frame.width - label_width - 2.0,
            tooltip,
            init_val,
            item.config_type == CONFIG_ITEM_PASSWORD,
        );
        textfield.autoresizing_mask = AutoresizingMask::VIEW_WIDTH_SIZABLE;

        Self { base, textfield }
    }

    pub fn align_with_x_position(&mut self, x_pos: i32) {
        let x = x_pos as f64;
        if let Some(label) = &mut self.base.label {
            label.frame.x = x - label.frame.width - 3.0;
        }
        self.textfield.frame.x = x + 2.0;
        self.textfield.frame.width = self.base.frame.width - self.textfield.frame.x - 1.0;
    }

    pub fn string_value(&self) -> Option<String> {
        Some(self.textfield.string_value.clone())
    }

    pub fn reset_values(&mut self, store: &dyn ConfigStore) {
        self.textfield.string_value = store.get_psz(&self.base.item.name).unwrap_or_default();
    }
}

/// Port of `StringListConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct StringListConfigControl {
    pub base: VlcConfigControlBase,
    pub popup: PopUpButtonWidget,
}

impl StringListConfigControl {
    pub fn new(item: &ModuleConfigItem, parent_frame: Rect, store: &dyn ConfigStore) -> Self {
        let left_margin = LARGE_SPACING;
        let right_margin = LARGE_SPACING;
        let main_frame = Rect::new(
            left_margin,
            0.0,
            parent_frame.width - left_margin - right_margin + 1.0,
            22.0,
        );

        let mut base = VlcConfigControlBase::new(main_frame, item.clone());
        base.view_type = if item.config_type == CONFIG_ITEM_STRING {
            CONFIG_ITEM_STRING_LIST
        } else {
            CONFIG_ITEM_MODULE
        };

        let tooltip = wrap_string_to_width(&item.longtext, PREFS_WRAP);
        let label = LabelWidget::add_label(main_frame, 0.0, -3.0, &item.text, &tooltip);
        let label_width = label.frame.width;
        base.label = Some(label);

        let popup = PopUpButtonWidget::add_popup(main_frame, label_width, -2.0, 0.0, tooltip);
        let mut ctrl = Self { base, popup };
        ctrl.reset_values(store);
        ctrl
    }

    pub fn align_with_x_position(&mut self, x_pos: i32) {
        let x = x_pos as f64;
        if let Some(label) = &mut self.base.label {
            label.frame.x = x - label.frame.width - 3.0;
        }
        self.popup.frame.x = x + 2.0;
        self.popup.frame.width = self.base.frame.width - self.popup.frame.x + 2.0;
    }

    pub fn string_value(&self) -> Option<String> {
        self.popup
            .selected_item()
            .and_then(|item| item.represented_string.clone())
    }

    pub fn reset_values(&mut self, store: &dyn ConfigStore) {
        self.popup.remove_all_items();
        let current = store.get_psz(&self.base.item.name);
        let current_cmp = current.as_deref().unwrap_or("");
        let choices = store.get_psz_choices(&self.base.item.name);

        for (val, text) in choices {
            let idx = self.popup.add_item_with_title(text);
            self.popup.items[idx].represented_string = Some(val.clone());
            if current_cmp == val {
                self.popup.select_last_item();
            }
        }
    }
}

/// Port of `FileConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct FileConfigControl {
    pub base: VlcConfigControlBase,
    pub textfield: TextFieldWidget,
    pub button: ButtonWidget,
    pub is_directory: bool,
}

impl FileConfigControl {
    pub fn new(item: &ModuleConfigItem, parent_frame: Rect) -> Self {
        let left_margin = LARGE_SPACING;
        let right_margin = LARGE_SPACING;
        let main_frame = Rect::new(
            left_margin,
            0.0,
            parent_frame.width - left_margin - right_margin,
            46.0,
        );

        let mut base = VlcConfigControlBase::new(main_frame, item.clone());
        base.view_type = CONFIG_ITEM_LOADFILE;

        let is_directory = base.control_type == CONFIG_ITEM_DIRECTORY;
        let tooltip = wrap_string_to_width(&item.longtext, PREFS_WRAP);

        let label = LabelWidget::add_label(main_frame, 0.0, 3.0, &item.text, &tooltip);
        base.label = Some(label);

        let button = ButtonWidget::add_right_button(main_frame, 0.0, 0.0, &tooltip, "Browse...");
        let init_val = item.value.as_str().unwrap_or("");
        let mut textfield = TextFieldWidget::add_textfield(
            main_frame,
            12.0,
            2.0,
            main_frame.width - 8.0 - button.frame.width,
            tooltip,
            init_val,
            false,
        );
        textfield.autoresizing_mask = AutoresizingMask::VIEW_WIDTH_SIZABLE;

        Self {
            base,
            textfield,
            button,
            is_directory,
        }
    }

    pub fn align_with_x_position(&mut self, _x_pos: i32) {
        // Intentional no-op matching upstream `FileConfigControl`.
    }

    /// Returns the dialog prompt title used by `openFileDialog:`.
    pub fn dialog_title(&self) -> &'static str {
        if self.is_directory {
            "Select a directory"
        } else {
            "Select a file"
        }
    }

    /// Applies the path selected in the modal file panel (`NSModalResponseOK`).
    pub fn complete_file_dialog(&mut self, selected_path: Option<&str>) {
        if let Some(path) = selected_path {
            self.textfield.string_value = path.to_string();
        }
    }

    pub fn string_value(&self) -> Option<String> {
        if self.textfield.string_value.is_empty() {
            None
        } else {
            Some(self.textfield.string_value.clone())
        }
    }

    pub fn reset_values(&mut self, store: &dyn ConfigStore) {
        self.textfield.string_value = store.get_psz(&self.base.item.name).unwrap_or_default();
    }
}

/// Port of `ModuleConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleConfigControl {
    pub base: VlcConfigControlBase,
    pub popup: PopUpButtonWidget,
}

impl ModuleConfigControl {
    pub fn new(item: &ModuleConfigItem, parent_frame: Rect, store: &dyn ConfigStore) -> Self {
        let left_margin = LARGE_SPACING;
        let right_margin = LARGE_SPACING;
        let main_frame = Rect::new(
            left_margin,
            0.0,
            parent_frame.width - left_margin - right_margin + 1.0,
            22.0,
        );

        let mut base = VlcConfigControlBase::new(main_frame, item.clone());
        base.view_type = CONFIG_ITEM_MODULE;

        let tooltip = wrap_string_to_width(&item.longtext, PREFS_WRAP);
        let label = LabelWidget::add_label(main_frame, 0.0, -1.0, &item.text, &tooltip);
        let label_width = label.frame.width;
        base.label = Some(label);

        let mut popup = PopUpButtonWidget::add_popup(main_frame, label_width, -2.0, 0.0, tooltip);
        let idx = popup.add_item_with_title("Default");
        popup.items[idx].tag = -1;
        popup.select_last_item();

        let mut ctrl = Self { base, popup };
        ctrl.reset_values(store);
        ctrl
    }

    pub fn align_with_x_position(&mut self, x_pos: i32) {
        let x = x_pos as f64;
        if let Some(label) = &mut self.base.label {
            label.frame.x = x - label.frame.width - 3.0;
        }
        self.popup.frame.x = x - 1.0;
        self.popup.frame.width = self.base.frame.width - self.popup.frame.x + 2.0;
    }

    pub fn string_value(&self, store: &dyn ConfigStore) -> Option<String> {
        let newval = self.popup.title_of_selected_item()?;
        let mut returnval: Option<String> = None;
        let required_subcat = self.base.item.min.as_int();

        for module in store.modules() {
            if module.is_main {
                continue;
            }
            for cfg in &module.configs {
                if cfg.config_type == CONFIG_SUBCATEGORY && cfg.value.as_int() == required_subcat {
                    if newval == module.long_name {
                        returnval = Some(module.object_name.clone());
                        break;
                    }
                }
            }
        }

        if returnval.is_none() && newval == "Default" {
            if let Some(orig) = self.base.item.orig.as_str() {
                returnval = Some(orig.to_string());
            }
        }
        returnval
    }

    pub fn reset_values(&mut self, store: &dyn ConfigStore) {
        let required_subcat = self.base.item.min.as_int();
        let current_val = self.base.item.value.as_str();

        for module in store.modules() {
            if module.is_main {
                continue;
            }
            for cfg in &module.configs {
                if cfg.config_type == CONFIG_SUBCATEGORY && cfg.value.as_int() == required_subcat {
                    self.popup.add_item_with_title(&module.long_name);
                    if current_val.is_some_and(|v| v == module.object_name) {
                        self.popup.select_last_item();
                    }
                }
            }
        }
    }
}

/// Port of `IntegerConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct IntegerConfigControl {
    pub base: VlcConfigControlBase,
    pub textfield: TextFieldWidget,
    pub stepper: StepperWidget,
}

impl IntegerConfigControl {
    pub fn new(item: &ModuleConfigItem, parent_frame: Rect) -> Self {
        let left_margin = LARGE_SPACING;
        let right_margin = LARGE_SPACING;
        let main_frame = Rect::new(
            left_margin,
            0.0,
            parent_frame.width - left_margin - right_margin + 1.0,
            24.0,
        );

        let mut base = VlcConfigControlBase::new(main_frame, item.clone());
        base.view_type = CONFIG_ITEM_INTEGER;

        let tooltip = wrap_string_to_width(&item.longtext, PREFS_WRAP);
        let label = LabelWidget::add_label(main_frame, 0.0, -3.0, &item.text, &tooltip);
        base.label = Some(label);

        let init_int = item.value.as_int();
        let mut stepper = StepperWidget::add_stepper(
            main_frame,
            main_frame.width - 19.0,
            0.0,
            &tooltip,
            -100_000.0,
            100_000.0,
        );
        stepper.set_integer_value(init_int);

        let mut textfield = TextFieldWidget::add_textfield(
            main_frame,
            main_frame.width - 19.0 - 52.0,
            1.0,
            49.0,
            tooltip,
            "",
            false,
        );
        textfield.set_integer_value(init_int);
        textfield.autoresizing_mask = AutoresizingMask::VIEW_MAX_X_MARGIN;

        Self {
            base,
            textfield,
            stepper,
        }
    }

    pub fn align_with_x_position(&mut self, x_pos: i32) {
        let x = x_pos as f64;
        if let Some(label) = &mut self.base.label {
            label.frame.x = x - label.frame.width - 3.0;
        }
        self.textfield.frame.x = x + 2.0;
        self.stepper.frame.x = x + self.textfield.frame.width + 5.0;
    }

    pub fn stepper_changed(&mut self) {
        self.textfield.set_int_value(self.stepper.int_value());
    }

    pub fn textfield_changed(&mut self) {
        self.stepper.set_int_value(self.textfield.int_value());
    }

    pub fn int_value(&self) -> i32 {
        self.textfield.int_value()
    }

    pub fn reset_values(&mut self, store: &dyn ConfigStore) {
        let val = store.get_int(&self.base.item.name);
        self.textfield.set_integer_value(val);
    }
}

/// Port of `IntegerListConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct IntegerListConfigControl {
    pub base: VlcConfigControlBase,
    pub popup: PopUpButtonWidget,
}

impl IntegerListConfigControl {
    pub fn new(item: &ModuleConfigItem, parent_frame: Rect, store: &dyn ConfigStore) -> Self {
        let left_margin = LARGE_SPACING;
        let right_margin = LARGE_SPACING;
        let main_frame = Rect::new(
            left_margin,
            0.0,
            parent_frame.width - left_margin - right_margin + 1.0,
            22.0,
        );

        let mut base = VlcConfigControlBase::new(main_frame, item.clone());
        base.view_type = CONFIG_ITEM_STRING_LIST;

        let tooltip = wrap_string_to_width(&item.longtext, PREFS_WRAP);
        let label = LabelWidget::add_label(main_frame, 0.0, -3.0, &item.text, &tooltip);
        let label_width = label.frame.width;
        base.label = Some(label);

        let popup = PopUpButtonWidget::add_popup(main_frame, label_width, -2.0, 0.0, tooltip);
        let mut ctrl = Self { base, popup };
        ctrl.reset_values(store);
        ctrl
    }

    pub fn align_with_x_position(&mut self, x_pos: i32) {
        let x = x_pos as f64;
        if let Some(label) = &mut self.base.label {
            label.frame.x = x - label.frame.width - 3.0;
        }
        self.popup.frame.x = x + 2.0;
        self.popup.frame.width = self.base.frame.width - self.popup.frame.x + 2.0;
    }

    pub fn int_value(&self) -> i32 {
        self.popup
            .selected_item()
            .and_then(|item| item.represented_int)
            .map(|v| v as i32)
            .unwrap_or(0)
    }

    pub fn reset_values(&mut self, store: &dyn ConfigStore) {
        self.popup.remove_all_items();
        let current_selection = store.get_int(&self.base.item.name);
        let choices = store.get_int_choices(&self.base.item.name);
        for (val, text) in choices {
            let idx = self.popup.add_item_with_title(text);
            self.popup.items[idx].represented_int = Some(val);
            if current_selection == val {
                self.popup.select_last_item();
            }
        }
    }
}

/// Port of `RangedIntegerConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct RangedIntegerConfigControl {
    pub base: VlcConfigControlBase,
    pub slider: SliderWidget,
    pub textfield: TextFieldWidget,
    pub textfield_min: LabelWidget,
    pub textfield_max: LabelWidget,
}

impl RangedIntegerConfigControl {
    pub fn new(item: &ModuleConfigItem, parent_frame: Rect) -> Self {
        let left_margin = LARGE_SPACING;
        let right_margin = LARGE_SPACING;
        let main_frame = Rect::new(
            left_margin,
            0.0,
            parent_frame.width - left_margin - right_margin,
            50.0,
        );

        let mut base = VlcConfigControlBase::new(main_frame, item.clone());
        base.view_type = CONFIG_ITEM_RANGED_INTEGER;

        let tooltip = wrap_string_to_width(&item.longtext, PREFS_WRAP);
        let label = LabelWidget::add_label(main_frame, 0.0, -3.0, &item.text, &tooltip);
        let label_width = label.frame.width;
        base.label = Some(label);

        let init_val = item.value.as_int();
        let min_val = item.min.as_int();
        let max_val = item.max.as_int();

        let mut textfield = TextFieldWidget::add_textfield(
            main_frame,
            label_width + 2.0,
            28.0,
            70.0,
            &tooltip,
            "",
            false,
        );
        textfield.set_integer_value(init_val);
        textfield.autoresizing_mask = AutoresizingMask::VIEW_MAX_X_MARGIN;

        let mut textfield_min = LabelWidget::add_label(main_frame, 12.0, -30.0, "-88888", "");
        textfield_min.set_integer_value(min_val);
        textfield_min.autoresizing_mask = AutoresizingMask::VIEW_MAX_X_MARGIN;
        textfield_min.alignment = TextAlignment::Right;

        let mut textfield_max = LabelWidget::add_label(
            main_frame,
            main_frame.width - 50.0,
            -30.0,
            "88888",
            "",
        );
        textfield_max.set_integer_value(max_val);
        textfield_max.autoresizing_mask = AutoresizingMask::VIEW_MIN_X_MARGIN;

        textfield_max.size_to_fit();
        textfield_min.size_to_fit();

        let slider_x = textfield_min.frame.x + textfield_min.frame.width + 6.0;
        let slider_width = textfield_max.frame.x - slider_x - 8.0;
        let mut slider = SliderWidget::add_slider(
            main_frame,
            slider_x,
            -1.0,
            slider_width,
            tooltip,
            min_val as f64,
            max_val as f64,
        );
        slider.set_integer_value(init_val);

        Self {
            base,
            slider,
            textfield,
            textfield_min,
            textfield_max,
        }
    }

    pub fn align_with_x_position(&mut self, x_pos: i32) {
        let x = x_pos as f64;
        if let Some(label) = &mut self.base.label {
            label.frame.x = x - label.frame.width - 3.0;
        }
        self.textfield.frame.x = x + 2.0;
    }

    pub fn slider_changed(&mut self) {
        self.textfield.set_int_value(self.slider.int_value());
    }

    pub fn textfield_changed(&mut self) {
        self.slider.set_int_value(self.textfield.int_value());
    }

    pub fn int_value(&self) -> i32 {
        self.slider.int_value()
    }

    pub fn reset_values(&mut self, store: &dyn ConfigStore) {
        let val = store.get_int(&self.base.item.name);
        self.textfield.set_integer_value(val);
        self.slider.set_integer_value(val);
    }
}

/// Port of `FloatConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct FloatConfigControl {
    pub base: VlcConfigControlBase,
    pub textfield: TextFieldWidget,
    pub stepper: StepperWidget,
}

impl FloatConfigControl {
    pub fn new(item: &ModuleConfigItem, parent_frame: Rect) -> Self {
        let left_margin = LARGE_SPACING;
        let right_margin = LARGE_SPACING;
        let main_frame = Rect::new(
            left_margin,
            0.0,
            parent_frame.width - left_margin - right_margin + 1.0,
            24.0,
        );

        let mut base = VlcConfigControlBase::new(main_frame, item.clone());
        // Upstream `prefs_widgets.m` line 1459 sets `self.viewType = CONFIG_ITEM_INTEGER`.
        base.view_type = CONFIG_ITEM_INTEGER;

        let tooltip = wrap_string_to_width(&item.longtext, PREFS_WRAP);
        let label = LabelWidget::add_label(main_frame, 0.0, -2.0, &item.text, &tooltip);
        base.label = Some(label);

        let init_float = item.value.as_float();
        let mut stepper = StepperWidget::add_stepper(
            main_frame,
            main_frame.width - 19.0,
            0.0,
            &tooltip,
            -100_000.0,
            100_000.0,
        );
        stepper.set_float_value(init_float);

        let mut textfield = TextFieldWidget::add_textfield(
            main_frame,
            main_frame.width - 19.0 - 52.0,
            1.0,
            49.0,
            tooltip,
            "",
            false,
        );
        textfield.set_float_value(init_float);
        textfield.autoresizing_mask = AutoresizingMask::VIEW_MAX_X_MARGIN;

        Self {
            base,
            textfield,
            stepper,
        }
    }

    pub fn align_with_x_position(&mut self, x_pos: i32) {
        let x = x_pos as f64;
        if let Some(label) = &mut self.base.label {
            label.frame.x = x - label.frame.width - 3.0;
        }
        self.textfield.frame.x = x + 2.0;
        self.stepper.frame.x = x + self.textfield.frame.width + 5.0;
    }

    pub fn stepper_changed(&mut self) {
        self.textfield.set_float_value(self.stepper.float_value());
    }

    pub fn textfield_changed(&mut self) {
        self.stepper.set_float_value(self.textfield.float_value());
    }

    pub fn float_value(&self) -> f32 {
        self.stepper.float_value()
    }

    pub fn reset_values(&mut self, store: &dyn ConfigStore) {
        let val = store.get_float(&self.base.item.name);
        self.textfield.set_float_value(val);
    }
}

/// Port of `RangedFloatConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct RangedFloatConfigControl {
    pub base: VlcConfigControlBase,
    pub slider: SliderWidget,
    pub textfield: TextFieldWidget,
    pub textfield_min: LabelWidget,
    pub textfield_max: LabelWidget,
}

impl RangedFloatConfigControl {
    pub fn new(item: &ModuleConfigItem, parent_frame: Rect) -> Self {
        let left_margin = LARGE_SPACING;
        let right_margin = LARGE_SPACING;
        let main_frame = Rect::new(
            left_margin,
            0.0,
            parent_frame.width - left_margin - right_margin,
            50.0,
        );

        let mut base = VlcConfigControlBase::new(main_frame, item.clone());
        // Upstream `prefs_widgets.m` line 1553 sets `self.viewType = CONFIG_ITEM_RANGED_INTEGER`.
        base.view_type = CONFIG_ITEM_RANGED_INTEGER;

        let tooltip = wrap_string_to_width(&item.longtext, PREFS_WRAP);
        let label = LabelWidget::add_label(main_frame, 0.0, -3.0, &item.text, &tooltip);
        let label_width = label.frame.width;
        base.label = Some(label);

        let init_val = item.value.as_float();
        let min_val = item.min.as_float();
        let max_val = item.max.as_float();

        let mut textfield = TextFieldWidget::add_textfield(
            main_frame,
            label_width + 2.0,
            28.0,
            49.0,
            &tooltip,
            "",
            false,
        );
        textfield.set_float_value(init_val);
        textfield.autoresizing_mask = AutoresizingMask::VIEW_MAX_X_MARGIN;

        let mut textfield_min = LabelWidget::add_label(main_frame, 12.0, -30.0, "-8888", "");
        textfield_min.set_float_value(min_val);
        textfield_min.autoresizing_mask = AutoresizingMask::VIEW_MAX_X_MARGIN;
        textfield_min.alignment = TextAlignment::Right;

        let mut textfield_max = LabelWidget::add_label(
            main_frame,
            main_frame.width - 31.0,
            -30.0,
            "8888",
            "",
        );
        textfield_max.set_float_value(max_val);
        textfield_max.autoresizing_mask = AutoresizingMask::VIEW_MIN_X_MARGIN;

        let slider_x = textfield_min.frame.x + textfield_min.frame.width + 6.0;
        let slider_width = main_frame.width
            - textfield_max.frame.width
            - textfield_max.frame.width
            - 14.0
            - textfield_min.frame.x;
        let mut slider = SliderWidget::add_slider(
            main_frame,
            slider_x,
            -1.0,
            slider_width,
            tooltip,
            min_val as f64,
            max_val as f64,
        );
        slider.set_float_value(init_val);

        Self {
            base,
            slider,
            textfield,
            textfield_min,
            textfield_max,
        }
    }

    pub fn align_with_x_position(&mut self, x_pos: i32) {
        let x = x_pos as f64;
        if let Some(label) = &mut self.base.label {
            label.frame.x = x - label.frame.width - 3.0;
        }
        self.textfield.frame.x = x + 2.0;
    }

    pub fn slider_changed(&mut self) {
        self.textfield.set_float_value(self.slider.float_value());
    }

    pub fn textfield_changed(&mut self) {
        self.slider.set_float_value(self.textfield.float_value());
    }

    pub fn float_value(&self) -> f32 {
        self.slider.float_value()
    }

    pub fn reset_values(&mut self, store: &dyn ConfigStore) {
        let val = store.get_float(&self.base.item.name);
        self.textfield.set_float_value(val);
        self.slider.set_float_value(val);
    }
}

/// Port of `BoolConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct BoolConfigControl {
    pub base: VlcConfigControlBase,
    pub checkbox: CheckboxWidget,
}

impl BoolConfigControl {
    pub fn new(item: &ModuleConfigItem, parent_frame: Rect) -> Self {
        let left_margin = LARGE_SPACING;
        let right_margin = LARGE_SPACING;
        let main_frame = Rect::new(
            left_margin,
            0.0,
            parent_frame.width - left_margin - right_margin,
            17.0,
        );

        let mut base = VlcConfigControlBase::new(main_frame, item.clone());
        base.view_type = CONFIG_ITEM_BOOL;

        let tooltip = wrap_string_to_width(&item.longtext, PREFS_WRAP);
        let checkbox = CheckboxWidget::add_checkbox(
            main_frame,
            0.0,
            0.0,
            &item.text,
            tooltip,
            item.value.as_int() as i32,
            ImagePosition::Left,
        );

        Self { base, checkbox }
    }

    pub fn int_value(&self) -> i32 {
        self.checkbox.int_value()
    }

    pub fn reset_values(&mut self, store: &dyn ConfigStore) {
        let val = store.get_int(&self.base.item.name);
        self.checkbox.set_state(val);
    }
}

/// Port of `ModuleListConfigControl` (including `NSTableViewDataSource` drag-and-drop).
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleListConfigControl {
    pub base: VlcConfigControlBase,
    pub textfield: TextFieldWidget,
    pub tableview: TableViewWidget,
    pub module_array: Vec<ModuleListEntry>,
}

impl ModuleListConfigControl {
    pub fn new(item: &ModuleConfigItem, parent_frame: Rect, store: &dyn ConfigStore) -> Self {
        let mut base = VlcConfigControlBase::new(Rect::ZERO, item.clone());
        base.view_type = CONFIG_ITEM_MODULE_LIST;

        let by_cat = item.config_type == CONFIG_ITEM_MODULE_LIST_CAT;
        let mut module_array = Vec::with_capacity(10);
        let selected_list = item.value.as_str().unwrap_or("");

        for module in store.modules() {
            if module.is_main {
                continue;
            }
            if by_cat {
                let required_subcat = item.min.as_int();
                for cfg in &module.configs {
                    if cfg.config_type == CONFIG_SUBCATEGORY
                        && cfg.value.as_int() == required_subcat
                    {
                        let enabled = selected_list.contains(module.object_name.as_str());
                        module_array.push(ModuleListEntry {
                            module_name: module.object_name.clone(),
                            module_long_name: module.long_name.clone(),
                            enabled,
                        });
                    }

                    // Parental Advisory HACK from `prefs_widgets.m` lines 1758-1777:
                    // Selecting HTTP, RC and Telnet interfaces through the lua module.
                    if cfg.config_type == CONFIG_SUBCATEGORY
                        && module.object_name == "lua"
                        && item.name == "extraintf"
                        && cfg.value.as_int() == required_subcat
                    {
                        for (shortname, longname) in
                            [("http", "Web"), ("telnet", "Telnet"), ("cli", "Console")]
                        {
                            module_array.push(ModuleListEntry {
                                module_name: shortname.to_string(),
                                module_long_name: longname.to_string(),
                                enabled: selected_list.contains(shortname),
                            });
                        }
                    }
                }
            } else if module.provides_capability(item.psz_type.as_deref()) {
                let enabled = selected_list.contains(module.object_name.as_str());
                module_array.push(ModuleListEntry {
                    module_name: module.object_name.clone(),
                    module_long_name: module.long_name.clone(),
                    enabled,
                });
            }
        }

        let left_margin = LARGE_SPACING;
        let right_margin = LARGE_SPACING;
        let table_rect = Rect::new(
            12.0,
            10.0,
            parent_frame.width - left_margin - right_margin + 18.0,
            50.0,
        );
        // Estimate row height (17px per row + 2px intercell spacing) when non-empty.
        let estimated_table_height = if module_array.is_empty() {
            table_rect.height
        } else {
            (module_array.len() as f64 * 19.0).max(table_rect.height)
        };

        let tableview = TableViewWidget {
            frame: Rect::new(
                table_rect.x,
                table_rect.y,
                table_rect.width,
                estimated_table_height,
            ),
            uses_alternating_row_background_colors: true,
            columns: vec![
                TableColumn {
                    identifier: "Enabled".to_string(),
                    header_title: "Enabled".to_string(),
                    width: 17.0,
                },
                TableColumn {
                    identifier: "Module".to_string(),
                    header_title: "Module Name".to_string(),
                    width: table_rect.width - 34.0,
                },
            ],
            registered_drag_types: vec![VLC_PREFS_WIDGET_MODULE_DRAG_TYPE.to_string()],
            drop_row: None,
            drop_operation: None,
            needs_display: false,
            autoresizing_mask: AutoresizingMask::VIEW_WIDTH_SIZABLE,
        };

        let main_frame = Rect::new(
            left_margin,
            0.0,
            parent_frame.width - left_margin - right_margin,
            40.0 + estimated_table_height,
        );
        base.frame = main_frame;

        let tooltip = wrap_string_to_width(&item.longtext, PREFS_WRAP);
        let label = LabelWidget::add_label(main_frame, 0.0, -3.0, &item.text, &tooltip);
        let label_width = label.frame.width;
        base.label = Some(label);

        let mut textfield = TextFieldWidget::add_textfield(
            main_frame,
            label_width + 2.0,
            main_frame.height - 22.0,
            main_frame.width - label_width - 2.0,
            tooltip,
            selected_list,
            false,
        );
        textfield.autoresizing_mask = AutoresizingMask::VIEW_WIDTH_SIZABLE;

        Self {
            base,
            textfield,
            tableview,
            module_array,
        }
    }

    pub fn align_with_x_position(&mut self, _x_pos: i32) {
        // Intentional no-op matching upstream `ModuleListConfigControl`.
    }

    /// Rebuilds the colon-separated module list string from enabled rows (`tableChanged:`).
    pub fn table_changed(&mut self) {
        let joined: String = self
            .module_array
            .iter()
            .filter(|entry| entry.enabled)
            .map(|entry| entry.module_name.as_str())
            .collect::<Vec<_>>()
            .join(":");
        self.textfield.string_value = joined;
    }

    pub fn string_value(&self) -> Option<String> {
        Some(self.textfield.string_value.clone())
    }

    /// Mirrors upstream `resetValues` note: module list reset is intentionally
    /// incomplete in `prefs_widgets.m` ("don't forget about modulelistconfig").
    pub fn reset_values(&mut self) {
        // Preserves upstream behavior (super resetValues is a no-op).
    }

    // --- NSTableViewDataSource equivalents ---

    /// Mirrors `tableView:writeRowsWithIndexes:toPasteboard:`.
    pub fn write_rows_with_indexes(&self, first_row_index: Option<usize>) -> Option<Vec<usize>> {
        first_row_index.map(|idx| vec![idx])
    }

    /// Mirrors `tableView:validateDrop:proposedRow:proposedDropOperation:`.
    pub fn validate_drop(&mut self, row: isize, op: TableDropOperation) -> DragOperation {
        let mut target_row = if row == -1 {
            self.tableview.drop_operation = Some(TableDropOperation::Above);
            self.module_array.len()
        } else {
            row.max(0) as usize
        };

        let mut target_op = if row == -1 {
            TableDropOperation::Above
        } else {
            op
        };

        if target_op == TableDropOperation::On {
            target_row += 1;
            target_op = TableDropOperation::Above;
        }

        self.tableview.drop_row = Some(target_row);
        self.tableview.drop_operation = Some(target_op);
        DragOperation::Generic
    }

    /// Mirrors `tableView:acceptDrop:row:dropOperation:`.
    pub fn accept_drop(
        &mut self,
        drag_type: &str,
        dragged_rows: &[usize],
        mut drop_row: usize,
        _op: TableDropOperation,
    ) -> bool {
        if drag_type != VLC_PREFS_WIDGET_MODULE_DRAG_TYPE {
            return false;
        }

        let mut accepted = false;
        for &src_idx in dragged_rows {
            if src_idx >= self.module_array.len() {
                continue;
            }
            let entry = self.module_array.remove(src_idx);
            let insert_idx = if drop_row > src_idx {
                drop_row - 1
            } else {
                drop_row
            }
            .min(self.module_array.len());
            self.module_array.insert(insert_idx, entry);
            drop_row += 1;
            accepted = true;
        }

        if accepted {
            self.table_changed();
        }
        self.tableview.needs_display = true;
        accepted
    }

    pub fn number_of_rows(&self) -> usize {
        self.module_array.len()
    }

    pub fn object_value_for_column(&self, column_id: &str, row: usize) -> Option<TableCellValue> {
        let entry = self.module_array.get(row)?;
        match column_id {
            "Enabled" => Some(TableCellValue::Bool(entry.enabled)),
            "Module" => Some(TableCellValue::Text(entry.module_long_name.clone())),
            _ => None,
        }
    }

    pub fn set_object_value_for_column(&mut self, row: usize, enabled: bool) -> bool {
        if let Some(entry) = self.module_array.get_mut(row) {
            entry.enabled = enabled;
            true
        } else {
            false
        }
    }
}

/// Port of `SectionControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionControl {
    pub base: VlcConfigControlBase,
}

impl SectionControl {
    pub fn new(item: &ModuleConfigItem, parent_frame: Rect) -> Self {
        let left_margin = LARGE_SPACING;
        let right_margin = LARGE_SPACING;
        let main_frame = Rect::new(
            left_margin,
            0.0,
            parent_frame.width - left_margin - right_margin,
            17.0,
        );

        let mut base = VlcConfigControlBase::new(main_frame, item.clone());
        let mut label = LabelWidget::add_label(main_frame, 1.0, 0.0, "", "");
        label.text = item.text.clone();
        label.bold = true;
        label.size_to_fit();
        label.autoresizing_mask = AutoresizingMask::NOT_SIZABLE;
        base.label = Some(label);

        Self { base }
    }
}

// ---------------------------------------------------------------------------
// Unified polymorphic `VlcConfigControl`
// ---------------------------------------------------------------------------

/// Polymorphic wrapper over every `VLCConfigControl` subclass from `prefs_widgets.h`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcConfigControl {
    String(StringConfigControl),
    StringList(StringListConfigControl),
    File(FileConfigControl),
    Module(ModuleConfigControl),
    Integer(IntegerConfigControl),
    IntegerList(IntegerListConfigControl),
    RangedInteger(RangedIntegerConfigControl),
    Float(FloatConfigControl),
    RangedFloat(RangedFloatConfigControl),
    Bool(BoolConfigControl),
    ModuleList(ModuleListConfigControl),
    Section(SectionControl),
}

impl VlcConfigControl {
    /// Factory method mirroring `+[VLCConfigControl newControl:withView:]`.
    pub fn new_control(
        item: &ModuleConfigItem,
        parent_frame: Rect,
        store: &dyn ConfigStore,
    ) -> Option<Self> {
        match item.config_type {
            CONFIG_ITEM_STRING | CONFIG_ITEM_PASSWORD => {
                if item.list_count == 0 {
                    Some(Self::String(StringConfigControl::new(item, parent_frame)))
                } else {
                    Some(Self::StringList(StringListConfigControl::new(
                        item,
                        parent_frame,
                        store,
                    )))
                }
            }
            CONFIG_ITEM_LOADFILE | CONFIG_ITEM_SAVEFILE | CONFIG_ITEM_DIRECTORY => {
                Some(Self::File(FileConfigControl::new(item, parent_frame)))
            }
            CONFIG_ITEM_MODULE => Some(Self::StringList(StringListConfigControl::new(
                item,
                parent_frame,
                store,
            ))),
            CONFIG_ITEM_MODULE_CAT => Some(Self::Module(ModuleConfigControl::new(
                item,
                parent_frame,
                store,
            ))),
            CONFIG_ITEM_INTEGER => {
                if item.list_count != 0 {
                    Some(Self::IntegerList(IntegerListConfigControl::new(
                        item,
                        parent_frame,
                        store,
                    )))
                } else if item.min.as_int() > i32::MIN as i64
                    && item.max.as_int() < i32::MAX as i64
                {
                    Some(Self::RangedInteger(RangedIntegerConfigControl::new(
                        item,
                        parent_frame,
                    )))
                } else {
                    Some(Self::Integer(IntegerConfigControl::new(item, parent_frame)))
                }
            }
            CONFIG_ITEM_BOOL => Some(Self::Bool(BoolConfigControl::new(item, parent_frame))),
            CONFIG_ITEM_FLOAT => {
                if item.min.as_float() > -f32::MAX && item.max.as_float() < f32::MAX {
                    Some(Self::RangedFloat(RangedFloatConfigControl::new(
                        item,
                        parent_frame,
                    )))
                } else {
                    Some(Self::Float(FloatConfigControl::new(item, parent_frame)))
                }
            }
            // CONFIG_ITEM_KEY intentionally omitted in advanced preferences (see upstream comment).
            CONFIG_ITEM_MODULE_LIST | CONFIG_ITEM_MODULE_LIST_CAT => Some(Self::ModuleList(
                ModuleListConfigControl::new(item, parent_frame, store),
            )),
            CONFIG_SECTION => Some(Self::Section(SectionControl::new(item, parent_frame))),
            _ => None,
        }
    }

    /// Exact port of `+[VLCConfigControl calcVerticalMargin:lastItem:]`.
    pub fn calc_vertical_margin(cur_item: u8, last_item: u8) -> i32 {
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

    pub fn base(&self) -> &VlcConfigControlBase {
        match self {
            Self::String(c) => &c.base,
            Self::StringList(c) => &c.base,
            Self::File(c) => &c.base,
            Self::Module(c) => &c.base,
            Self::Integer(c) => &c.base,
            Self::IntegerList(c) => &c.base,
            Self::RangedInteger(c) => &c.base,
            Self::Float(c) => &c.base,
            Self::RangedFloat(c) => &c.base,
            Self::Bool(c) => &c.base,
            Self::ModuleList(c) => &c.base,
            Self::Section(c) => &c.base,
        }
    }

    pub fn base_mut(&mut self) -> &mut VlcConfigControlBase {
        match self {
            Self::String(c) => &mut c.base,
            Self::StringList(c) => &mut c.base,
            Self::File(c) => &mut c.base,
            Self::Module(c) => &mut c.base,
            Self::Integer(c) => &mut c.base,
            Self::IntegerList(c) => &mut c.base,
            Self::RangedInteger(c) => &mut c.base,
            Self::Float(c) => &mut c.base,
            Self::RangedFloat(c) => &mut c.base,
            Self::Bool(c) => &mut c.base,
            Self::ModuleList(c) => &mut c.base,
            Self::Section(c) => &mut c.base,
        }
    }

    pub fn name(&self) -> &str {
        self.base().name()
    }

    pub fn set_y_pos(&mut self, y_pos: i32) {
        self.base_mut().set_y_pos(y_pos);
    }

    pub fn label_size(&self) -> i32 {
        self.base().label_size()
    }

    pub fn int_value(&self) -> i32 {
        match self {
            Self::Integer(c) => c.int_value(),
            Self::IntegerList(c) => c.int_value(),
            Self::RangedInteger(c) => c.int_value(),
            Self::Bool(c) => c.int_value(),
            _ => 0,
        }
    }

    pub fn float_value(&self) -> f32 {
        match self {
            Self::Float(c) => c.float_value(),
            Self::RangedFloat(c) => c.float_value(),
            _ => 0.0,
        }
    }

    pub fn string_value(&self, store: &dyn ConfigStore) -> Option<String> {
        match self {
            Self::String(c) => c.string_value(),
            Self::StringList(c) => c.string_value(),
            Self::File(c) => c.string_value(),
            Self::Module(c) => c.string_value(store),
            Self::ModuleList(c) => c.string_value(),
            _ => None,
        }
    }

    pub fn align_with_x_position(&mut self, x_pos: i32) {
        match self {
            Self::String(c) => c.align_with_x_position(x_pos),
            Self::StringList(c) => c.align_with_x_position(x_pos),
            Self::File(c) => c.align_with_x_position(x_pos),
            Self::Module(c) => c.align_with_x_position(x_pos),
            Self::Integer(c) => c.align_with_x_position(x_pos),
            Self::IntegerList(c) => c.align_with_x_position(x_pos),
            Self::RangedInteger(c) => c.align_with_x_position(x_pos),
            Self::Float(c) => c.align_with_x_position(x_pos),
            Self::RangedFloat(c) => c.align_with_x_position(x_pos),
            Self::ModuleList(c) => c.align_with_x_position(x_pos),
            Self::Bool(_) | Self::Section(_) => {}
        }
    }

    /// Mirrors `-[VLCConfigControl applyChanges]`.
    pub fn apply_changes(&self, store: &mut dyn ConfigStore) {
        let name = self.base().item.name.clone();
        match self.base().item.config_type {
            CONFIG_ITEM_STRING
            | CONFIG_ITEM_PASSWORD
            | CONFIG_ITEM_LOADFILE
            | CONFIG_ITEM_SAVEFILE
            | CONFIG_ITEM_DIRECTORY
            | CONFIG_ITEM_MODULE
            | CONFIG_ITEM_MODULE_LIST
            | CONFIG_ITEM_MODULE_LIST_CAT => {
                let val = self.string_value(store);
                store.put_psz(&name, val.as_deref());
            }
            CONFIG_ITEM_KEY => {
                // Upstream sets the runtime variable AND falls through to `config_PutInt`.
                let int_val = self.int_value() as i64;
                store.var_set(&name, VlcValue::Int(int_val));
                store.put_int(&name, int_val);
            }
            CONFIG_ITEM_INTEGER | CONFIG_ITEM_BOOL => {
                store.put_int(&name, self.int_value() as i64);
            }
            CONFIG_ITEM_FLOAT => {
                store.put_float(&name, self.float_value());
            }
            _ => {}
        }
    }

    /// Mirrors `-[VLCConfigControl resetValues]`.
    pub fn reset_values(&mut self, store: &dyn ConfigStore) {
        match self {
            Self::String(c) => c.reset_values(store),
            Self::StringList(c) => c.reset_values(store),
            Self::File(c) => c.reset_values(store),
            Self::Module(c) => c.reset_values(store),
            Self::Integer(c) => c.reset_values(store),
            Self::IntegerList(c) => c.reset_values(store),
            Self::RangedInteger(c) => c.reset_values(store),
            Self::Float(c) => c.reset_values(store),
            Self::RangedFloat(c) => c.reset_values(store),
            Self::Bool(c) => c.reset_values(store),
            Self::ModuleList(c) => c.reset_values(),
            Self::Section(_) => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers (wrapping, width estimation, C-style numeric parsing)
// ---------------------------------------------------------------------------

/// Word-wraps tooltip strings at `max_width` characters (analogous to
/// `-[NSString stringWrappedToWidth:PREFS_WRAP]`).
pub fn wrap_string_to_width(input: &str, max_width: usize) -> String {
    if input.is_empty() || max_width == 0 {
        return input.to_string();
    }

    // In AppKit `stringWrappedToWidth:300` wraps by pixel width (~7px/char ≈ 42-48 chars),
    // while keeping explicit line breaks intact. Here we wrap strictly at `max_width` runes
    // per line when lines exceed `max_width`.
    let mut out = Vec::new();
    for raw_line in input.lines() {
        let mut current = String::new();
        for word in raw_line.split_whitespace() {
            if current.is_empty() {
                current.push_str(word);
            } else if current.chars().count() + 1 + word.chars().count() <= max_width {
                current.push(' ');
                current.push_str(word);
            } else {
                out.push(current);
                current = word.to_string();
            }
        }
        out.push(current);
    }
    out.join("\n")
}

fn estimate_label_width(text: &str, bold: bool) -> f64 {
    if text.is_empty() {
        return 0.0;
    }
    let char_width = if bold { 7.5 } else { 7.0 };
    (text.chars().count() as f64) * char_width + 4.0
}

fn format_float_compact(val: f32) -> String {
    if (val - val.trunc()).abs() < f32::EPSILON {
        format!("{}", val as i64)
    } else {
        let s = format!("{val:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn parse_c_int(s: &str) -> i32 {
    let trimmed = s.trim_start();
    let mut end = 0;
    for (idx, ch) in trimmed.char_indices() {
        if idx == 0 && (ch == '+' || ch == '-') {
            end = idx + ch.len_utf8();
        } else if ch.is_ascii_digit() {
            end = idx + ch.len_utf8();
        } else {
            break;
        }
    }
    trimmed[..end].parse::<i32>().unwrap_or(0)
}

fn parse_c_float(s: &str) -> f32 {
    let trimmed = s.trim_start();
    let mut end = 0;
    let mut seen_dot = false;
    for (idx, ch) in trimmed.char_indices() {
        if idx == 0 && (ch == '+' || ch == '-') {
            end = idx + ch.len_utf8();
        } else if ch.is_ascii_digit() {
            end = idx + ch.len_utf8();
        } else if ch == '.' && !seen_dot {
            seen_dot = true;
            end = idx + ch.len_utf8();
        } else {
            break;
        }
    }
    trimmed[..end].parse::<f32>().unwrap_or(0.0)
}

impl fmt::Display for ModuleListEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} ({}) [{}]",
            self.module_long_name,
            self.module_name,
            if self.enabled { "enabled" } else { "disabled" }
        )
    }
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertical_margin_matrix_matches_upstream() {
        assert_eq!(
            VlcConfigControl::calc_vertical_margin(CONFIG_ITEM_STRING, CONFIG_ITEM_STRING),
            8
        );
        assert_eq!(
            VlcConfigControl::calc_vertical_margin(CONFIG_ITEM_LOADFILE, CONFIG_ITEM_PASSWORD),
            13
        );
        assert_eq!(
            VlcConfigControl::calc_vertical_margin(CONFIG_ITEM_LOADFILE, 255),
            23
        );
        assert_eq!(
            VlcConfigControl::calc_vertical_margin(CONFIG_ITEM_BOOL, CONFIG_ITEM_KEY),
            5
        );
        assert_eq!(
            VlcConfigControl::calc_vertical_margin(CONFIG_ITEM_MODULE_LIST, CONFIG_ITEM_INTEGER),
            9
        );
        assert_eq!(VlcConfigControl::calc_vertical_margin(0, 0), 20);
    }

    #[test]
    fn factory_selects_expected_control_variants_and_applies_changes() {
        let mut store = MemoryConfigStore::default();
        store
            .psz_choices
            .insert("vout".into(), vec![("metal".into(), "Metal".into())]);
        store.put_psz("vout", Some("metal"));

        let parent = Rect::new(0.0, 0.0, 500.0, 400.0);

        let mut str_item = ModuleConfigItem::new(CONFIG_ITEM_STRING, "snapshot-prefix", "Prefix");
        str_item.value = ConfigValue::String(Some("vlc-snap".into()));
        let mut str_ctrl = VlcConfigControl::new_control(&str_item, parent, &store).unwrap();
        assert_eq!(str_ctrl.base().view_type, CONFIG_ITEM_STRING);
        if let VlcConfigControl::String(ref mut c) = str_ctrl {
            c.textfield.string_value = "custom-snap".into();
        }
        str_ctrl.apply_changes(&mut store);
        assert_eq!(store.get_psz("snapshot-prefix").as_deref(), Some("custom-snap"));

        let mut ranged_int = ModuleConfigItem::new(CONFIG_ITEM_INTEGER, "volume", "Volume");
        ranged_int.min = ConfigValue::Int(0);
        ranged_int.max = ConfigValue::Int(200);
        ranged_int.value = ConfigValue::Int(100);
        let mut int_ctrl = VlcConfigControl::new_control(&ranged_int, parent, &store).unwrap();
        assert_eq!(int_ctrl.base().view_type, CONFIG_ITEM_RANGED_INTEGER);
        if let VlcConfigControl::RangedInteger(ref mut c) = int_ctrl {
            assert_eq!(c.textfield_min.text, "0");
            assert_eq!(c.textfield_max.text, "200");
            c.textfield.set_int_value(150);
            c.textfield_changed();
        }
        int_ctrl.apply_changes(&mut store);
        assert_eq!(store.get_int("volume"), 150);

        // CONFIG_ITEM_KEY returns None from factory per upstream.
        let key_item = ModuleConfigItem::new(CONFIG_ITEM_KEY, "key-play", "Play");
        assert!(VlcConfigControl::new_control(&key_item, parent, &store).is_none());
    }

    #[test]
    fn module_list_lua_extraintf_and_drag_reorder_work() {
        let mut store = MemoryConfigStore::default();
        store.module_list.push(VlcModuleInfo {
            object_name: "lua".into(),
            long_name: "Lua interpreter".into(),
            is_main: false,
            provides: vec!["interface".into()],
            configs: vec![ModuleConfigItem {
                config_type: CONFIG_SUBCATEGORY,
                value: ConfigValue::Int(103),
                ..ModuleConfigItem::new(CONFIG_SUBCATEGORY, "", "")
            }],
        });

        let mut item =
            ModuleConfigItem::new(CONFIG_ITEM_MODULE_LIST_CAT, "extraintf", "Extra interfaces");
        item.min = ConfigValue::Int(103);
        item.value = ConfigValue::String(Some("http:cli".into()));

        let parent = Rect::new(0.0, 0.0, 500.0, 400.0);
        let ctrl = VlcConfigControl::new_control(&item, parent, &store).unwrap();
        let VlcConfigControl::ModuleList(mut mod_ctrl) = ctrl else {
            panic!("expected ModuleListConfigControl");
        };

        // lua + http + telnet + cli = 4 rows
        assert_eq!(mod_ctrl.number_of_rows(), 4);
        assert_eq!(
            mod_ctrl.object_value_for_column("Enabled", 1),
            Some(TableCellValue::Bool(true))
        );
        assert_eq!(
            mod_ctrl.object_value_for_column("Module", 2),
            Some(TableCellValue::Text("Telnet".into()))
        );

        let op = mod_ctrl.validate_drop(-1, TableDropOperation::On);
        assert_eq!(op, DragOperation::Generic);
        assert_eq!(mod_ctrl.tableview.drop_row, Some(4));

        // Move "cli" (index 3) before "http" (index 1)
        assert!(mod_ctrl.accept_drop(
            VLC_PREFS_WIDGET_MODULE_DRAG_TYPE,
            &[3],
            1,
            TableDropOperation::Above
        ));
        assert_eq!(
            mod_ctrl.string_value().as_deref(),
            Some("cli:http")
        );
    }

    #[test]
    fn file_control_and_module_control_resolve_values() {
        let mut store = MemoryConfigStore::default();
        store.module_list.push(VlcModuleInfo {
            object_name: "coreaudio".into(),
            long_name: "CoreAudio output".into(),
            is_main: false,
            provides: vec![],
            configs: vec![ModuleConfigItem {
                config_type: CONFIG_SUBCATEGORY,
                value: ConfigValue::Int(202),
                ..ModuleConfigItem::new(CONFIG_SUBCATEGORY, "", "")
            }],
        });

        let parent = Rect::new(0.0, 0.0, 480.0, 300.0);

        let dir_item = ModuleConfigItem::new(CONFIG_ITEM_DIRECTORY, "snapshot-path", "Directory");
        let mut file_ctrl = FileConfigControl::new(&dir_item, parent);
        assert!(file_ctrl.is_directory);
        assert_eq!(file_ctrl.dialog_title(), "Select a directory");
        assert_eq!(file_ctrl.string_value(), None);
        file_ctrl.complete_file_dialog(Some("/Users/vlc/Movies"));
        assert_eq!(
            file_ctrl.string_value().as_deref(),
            Some("/Users/vlc/Movies")
        );

        let mut mod_item = ModuleConfigItem::new(CONFIG_ITEM_MODULE_CAT, "aout", "Audio output");
        mod_item.min = ConfigValue::Int(202);
        mod_item.orig = ConfigValue::String(Some("any".into()));
        let mut mod_ctrl = ModuleConfigControl::new(&mod_item, parent, &store);
        assert_eq!(mod_ctrl.string_value(&store).as_deref(), Some("any"));
        mod_ctrl.popup.select_item(1);
        assert_eq!(mod_ctrl.string_value(&store).as_deref(), Some("coreaudio"));
    }
}
