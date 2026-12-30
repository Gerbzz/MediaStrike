//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/preferences/preferences_widgets.hpp`.
//!
//! Original C++ header:
//! - File: `modules/gui/qt/dialogs/preferences/preferences_widgets.hpp`
//! - Copyright (C) 2006-2011 the VideoLAN team
//! - Authors: Clément Stenac, Antoine Cellerier, Jean-Baptiste Kempf
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC provenance)
//!
//! Provides pure-Rust models for VLC Qt preferences panel widgets, typed
//! configuration controls (`ConfigControl`, integer/float/string/module/color
//! controls), layout insertion primitives, and hotkey selector/conflict dialogs.

use std::collections::HashSet;

use crate::prelude::*;

// ============================================================================
// Upstream VLC module_config_t item type constants (vlc_plugin.h)
// ============================================================================

pub const CONFIG_ITEM_STRING: i32 = 0x40;
pub const CONFIG_ITEM_FILE: i32 = 0x41;
pub const CONFIG_ITEM_MODULE: i32 = 0x42;
pub const CONFIG_ITEM_PASSWORD: i32 = 0x43;
pub const CONFIG_ITEM_MODULE_LIST: i32 = 0x44;
pub const CONFIG_ITEM_MODULE_LIST_CAT: i32 = 0x45;
pub const CONFIG_ITEM_MODULE_CAT: i32 = 0x46;
pub const CONFIG_ITEM_DIRECTORY: i32 = 0x47;
pub const CONFIG_ITEM_FONT: i32 = 0x48;

pub const CONFIG_ITEM_INTEGER: i32 = 0x60;
pub const CONFIG_ITEM_BOOL: i32 = 0x61;
pub const CONFIG_ITEM_KEY: i32 = 0x62;
pub const CONFIG_ITEM_RGB: i32 = 0x63;

pub const CONFIG_ITEM_FLOAT: i32 = 0x80;

// ============================================================================
// Lightweight pure-Rust widget & layout primitives (Qt forward declarations)
// ============================================================================

/// Pure-Rust representation of a `QLabel`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LabelWidget {
    pub text: String,
    pub tooltip: String,
    pub visible: bool,
    pub buddy_name: Option<String>,
}

impl LabelWidget {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            tooltip: String::new(),
            visible: true,
            buddy_name: None,
        }
    }
}

/// Pure-Rust representation of a `QSpinBox`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpinBoxWidget {
    pub value: i32,
    pub min: i32,
    pub max: i32,
    pub tooltip: String,
    pub visible: bool,
}

impl Default for SpinBoxWidget {
    fn default() -> Self {
        Self {
            value: 0,
            min: i32::MIN,
            max: i32::MAX,
            tooltip: String::new(),
            visible: true,
        }
    }
}

impl SpinBoxWidget {
    pub fn set_range(&mut self, min: i32, max: i32) {
        let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
        self.min = lo;
        self.max = hi;
        self.value = self.value.clamp(lo, hi);
    }

    pub fn set_value(&mut self, val: i32) {
        self.value = val.clamp(self.min, self.max);
    }
}

/// Pure-Rust representation of a `QDoubleSpinBox`.
#[derive(Debug, Clone, PartialEq)]
pub struct DoubleSpinBoxWidget {
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub single_step: f64,
    pub decimals: u32,
    pub tooltip: String,
    pub visible: bool,
}

impl Default for DoubleSpinBoxWidget {
    fn default() -> Self {
        Self {
            value: 0.0,
            min: -1_000_000.0,
            max: 1_000_000.0,
            single_step: 0.1,
            decimals: 2,
            tooltip: String::new(),
            visible: true,
        }
    }
}

impl DoubleSpinBoxWidget {
    pub fn set_range(&mut self, min: f64, max: f64) {
        let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
        self.min = lo;
        self.max = hi;
        self.value = self.value.clamp(lo, hi);
    }

    pub fn set_value(&mut self, val: f64) {
        if val.is_nan() {
            return;
        }
        self.value = val.clamp(self.min, self.max);
    }
}

/// Pure-Rust representation of a `QSlider`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SliderWidget {
    pub value: i32,
    pub min: i32,
    pub max: i32,
    pub tooltip: String,
    pub visible: bool,
}

impl Default for SliderWidget {
    fn default() -> Self {
        Self {
            value: 0,
            min: 0,
            max: 100,
            tooltip: String::new(),
            visible: true,
        }
    }
}

impl SliderWidget {
    pub fn set_range(&mut self, min: i32, max: i32) {
        let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
        self.min = lo;
        self.max = hi;
        self.value = self.value.clamp(lo, hi);
    }

    pub fn set_value(&mut self, val: i32) {
        self.value = val.clamp(self.min, self.max);
    }
}

/// Pure-Rust representation of a `QComboBox`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ComboBoxWidget {
    pub items: Vec<(String, VlcValue)>,
    pub current_index: Option<usize>,
    pub tooltip: String,
    pub visible: bool,
}

impl ComboBoxWidget {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            current_index: None,
            tooltip: String::new(),
            visible: true,
        }
    }

    pub fn add_item(&mut self, label: impl Into<String>, data: VlcValue) {
        self.items.push((label.into(), data));
        if self.current_index.is_none() {
            self.current_index = Some(0);
        }
    }

    pub fn current_data(&self) -> Option<&VlcValue> {
        self.current_index
            .and_then(|idx| self.items.get(idx))
            .map(|(_, v)| v)
    }

    pub fn set_current_index(&mut self, idx: usize) -> bool {
        if idx < self.items.len() {
            self.current_index = Some(idx);
            true
        } else {
            false
        }
    }

    pub fn find_data(&self, target: &VlcValue) -> Option<usize> {
        self.items.iter().position(|(_, v)| v == target)
    }
}

/// Pure-Rust representation of a `QAbstractButton` / `QCheckBox` / `QPushButton`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonWidget {
    pub text: String,
    pub checked: bool,
    pub checkable: bool,
    pub enabled: bool,
    pub tooltip: String,
    pub visible: bool,
}

impl Default for ButtonWidget {
    fn default() -> Self {
        Self {
            text: String::new(),
            checked: false,
            checkable: false,
            enabled: true,
            tooltip: String::new(),
            visible: true,
        }
    }
}

impl ButtonWidget {
    pub fn checkbox(text: impl Into<String>, checked: bool) -> Self {
        Self {
            text: text.into(),
            checked,
            checkable: true,
            enabled: true,
            tooltip: String::new(),
            visible: true,
        }
    }

    pub fn pushbutton(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            checked: false,
            checkable: false,
            enabled: true,
            tooltip: String::new(),
            visible: true,
        }
    }
}

/// Pure-Rust representation of a `QLineEdit` / `SearchLineEdit`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineEditWidget {
    pub text: String,
    pub placeholder: String,
    pub echo_password: bool,
    pub tooltip: String,
    pub visible: bool,
}

impl Default for LineEditWidget {
    fn default() -> Self {
        Self {
            text: String::new(),
            placeholder: String::new(),
            echo_password: false,
            tooltip: String::new(),
            visible: true,
        }
    }
}

/// Pure-Rust representation of a `QFontComboBox`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontComboBoxWidget {
    pub current_font: String,
    pub available_fonts: Vec<String>,
    pub tooltip: String,
    pub visible: bool,
}

impl Default for FontComboBoxWidget {
    fn default() -> Self {
        Self {
            current_font: "Sans Serif".to_owned(),
            available_fonts: vec![
                "Sans Serif".to_owned(),
                "Serif".to_owned(),
                "Monospace".to_owned(),
            ],
            tooltip: String::new(),
            visible: true,
        }
    }
}

/// Pure-Rust representation of a `QGroupBox`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupBoxWidget {
    pub title: String,
    pub tooltip: String,
    pub visible: bool,
}

impl Default for GroupBoxWidget {
    fn default() -> Self {
        Self {
            title: String::new(),
            tooltip: String::new(),
            visible: true,
        }
    }
}

/// Pure-Rust representation of a `QPixmap` swatch used by `ColorConfigControl`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorPixmap {
    pub width: u32,
    pub height: u32,
    pub rgb: u32,
}

impl Default for ColorPixmap {
    fn default() -> Self {
        Self {
            width: 16,
            height: 16,
            rgb: 0,
        }
    }
}

/// Slot descriptor for `GridLayout` (`QGridLayout`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridLayoutSlot {
    pub row: i32,
    pub column: i32,
    pub widget_role: String,
    pub config_name: String,
}

/// Pure-Rust representation of `QGridLayout`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GridLayout {
    pub slots: Vec<GridLayoutSlot>,
}

impl GridLayout {
    pub fn add_widget(&mut self, row: i32, column: i32, role: &str, config_name: &str) {
        self.slots.push(GridLayoutSlot {
            row,
            column,
            widget_role: role.to_owned(),
            config_name: config_name.to_owned(),
        });
    }
}

/// Slot descriptor for `BoxLayout` (`QBoxLayout`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoxLayoutSlot {
    pub index: i32,
    pub widget_role: String,
    pub config_name: String,
}

/// Pure-Rust representation of `QBoxLayout`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoxLayout {
    pub slots: Vec<BoxLayoutSlot>,
}

impl BoxLayout {
    pub fn insert_widget(&mut self, index: i32, role: &str, config_name: &str) {
        self.slots.push(BoxLayoutSlot {
            index,
            widget_role: role.to_owned(),
            config_name: config_name.to_owned(),
        });
    }
}

/// Pure-Rust representation of `module_config_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleConfig {
    pub i_type: i32,
    pub psz_name: String,
    pub psz_text: String,
    pub psz_longtext: String,
    pub psz_type: String,
    pub value: VlcValue,
    pub saved_value: VlcValue,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub int_list: Vec<(i32, String)>,
    pub string_list: Vec<(String, String)>,
    pub available_modules: Vec<ModuleDescriptor>,
}

impl ModuleConfig {
    pub fn new(name: impl Into<String>, i_type: i32, value: VlcValue) -> Self {
        let name = name.into();
        Self {
            i_type,
            psz_text: name.clone(),
            psz_name: name,
            psz_longtext: String::new(),
            psz_type: String::new(),
            saved_value: value.clone(),
            value,
            min: None,
            max: None,
            int_list: Vec::new(),
            string_list: Vec::new(),
            available_modules: Vec::new(),
        }
    }
}

/// Pure-Rust representation of a VLC `module_t` entry for module selectors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleDescriptor {
    pub object_name: String,
    pub long_name: String,
    pub help: String,
    pub capability: String,
    pub is_submodule: bool,
}

// ============================================================================
// Simple widgets
// ============================================================================

/// Style enum for `InterfacePreviewWidget` (`InterfacePreviewWidget::enum_style`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InterfacePreviewStyle {
    /// Aka MPC.
    #[default]
    Complete,
    /// Aka WMP12 minimal.
    Minimal,
    /// Skins2 interface preview.
    Skins,
}

/// Pure-Rust port of `InterfacePreviewWidget` (`QLabel` subclass).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterfacePreviewWidget {
    pub style: InterfacePreviewStyle,
    pub preview_resource: String,
    pub visible: bool,
}

impl Default for InterfacePreviewWidget {
    fn default() -> Self {
        let mut w = Self {
            style: InterfacePreviewStyle::Complete,
            preview_resource: String::new(),
            visible: true,
        };
        w.set_preview(InterfacePreviewStyle::Complete);
        w
    }
}

impl InterfacePreviewWidget {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_preview(&mut self, style: InterfacePreviewStyle) {
        self.style = style;
        self.preview_resource = match style {
            InterfacePreviewStyle::Complete => ":/prefs/spc_complete.png".to_owned(),
            InterfacePreviewStyle::Minimal => ":/prefs/spc_minimal.png".to_owned(),
            InterfacePreviewStyle::Skins => ":/prefs/spc_skins.png".to_owned(),
        };
    }

    pub fn set_normal_preview(&mut self, b_minimal: bool) {
        self.set_preview(if b_minimal {
            InterfacePreviewStyle::Minimal
        } else {
            InterfacePreviewStyle::Complete
        });
    }
}

// ============================================================================
// Variable controls base contract
// ============================================================================

/// Common contract mirroring C++ `ConfigControl`.
pub trait ConfigControl {
    fn config_item(&self) -> Option<&ModuleConfig>;
    fn config_item_mut(&mut self) -> Option<&mut ModuleConfig>;

    fn get_type(&self) -> i32 {
        self.config_item().map_or(-1, |item| item.i_type)
    }

    fn get_name(&self) -> &str {
        self.config_item()
            .map_or("", |item| item.psz_name.as_str())
    }

    fn hide(&mut self) {
        self.change_visibility(false);
    }

    fn show(&mut self) {
        self.change_visibility(true);
    }

    fn insert_into_grid(&mut self, _layout: &mut GridLayout, _row: i32) {}
    fn insert_into_box(&mut self, _layout: &mut BoxLayout, _index: i32) {}
    fn do_apply(&mut self);
    fn store_value(&mut self);
    fn change_visibility(&mut self, _visible: bool) {}
    fn is_changed(&self) -> bool;
}

/// Polymorphic enum returned by `ConfigControlFactory::create_control`.
#[derive(Debug, Clone, PartialEq)]
pub enum AnyConfigControl {
    Integer(IntegerConfigControl),
    IntegerRange(IntegerRangeConfigControl),
    IntegerRangeSlider(IntegerRangeSliderConfigControl),
    IntegerList(IntegerListConfigControl),
    Bool(BoolConfigControl),
    Color(ColorConfigControl),
    Float(FloatConfigControl),
    FloatRange(FloatRangeConfigControl),
    String(StringConfigControl),
    Password(PasswordConfigControl),
    File(FileConfigControl),
    Directory(DirectoryConfigControl),
    Font(FontConfigControl),
    Module(ModuleConfigControl),
    ModuleList(ModuleListConfigControl),
    StringList(StringListConfigControl),
}

impl AnyConfigControl {
    /// Mirrors `ConfigControl::createControl(module_config_t*, QWidget*)`.
    pub fn create_control(item: ModuleConfig) -> Option<Self> {
        match item.i_type {
            CONFIG_ITEM_INTEGER => {
                if !item.int_list.is_empty() {
                    Some(Self::IntegerList(IntegerListConfigControl::new(item)))
                } else if item.min.is_some() || item.max.is_some() {
                    Some(Self::IntegerRange(IntegerRangeConfigControl::new(item)))
                } else {
                    Some(Self::Integer(IntegerConfigControl::new(item)))
                }
            }
            CONFIG_ITEM_BOOL => Some(Self::Bool(BoolConfigControl::new(item))),
            CONFIG_ITEM_RGB => Some(Self::Color(ColorConfigControl::new(item))),
            CONFIG_ITEM_FLOAT => {
                if item.min.is_some() || item.max.is_some() {
                    Some(Self::FloatRange(FloatRangeConfigControl::new(item)))
                } else {
                    Some(Self::Float(FloatConfigControl::new(item)))
                }
            }
            CONFIG_ITEM_STRING => {
                if !item.string_list.is_empty() {
                    Some(Self::StringList(StringListConfigControl::new(item)))
                } else {
                    Some(Self::String(StringConfigControl::new(item)))
                }
            }
            CONFIG_ITEM_PASSWORD => Some(Self::Password(PasswordConfigControl::new(item))),
            CONFIG_ITEM_FILE => Some(Self::File(FileConfigControl::new(item))),
            CONFIG_ITEM_DIRECTORY => Some(Self::Directory(DirectoryConfigControl::new(item))),
            CONFIG_ITEM_FONT => Some(Self::Font(FontConfigControl::new(item))),
            CONFIG_ITEM_MODULE => Some(Self::Module(ModuleConfigControl::new(item))),
            CONFIG_ITEM_MODULE_LIST => {
                Some(Self::ModuleList(ModuleListConfigControl::new(item, false)))
            }
            CONFIG_ITEM_MODULE_LIST_CAT => {
                Some(Self::ModuleList(ModuleListConfigControl::new(item, true)))
            }
            _ => None,
        }
    }

    /// Mirrors `ConfigControl::createControl(module_config_t*, QWidget*, QGridLayout*, int)`.
    pub fn create_control_in_grid(
        item: ModuleConfig,
        layout: &mut GridLayout,
        line: i32,
    ) -> Option<Self> {
        let mut ctrl = Self::create_control(item)?;
        ctrl.insert_into_grid(layout, line);
        Some(ctrl)
    }

    /// Mirrors `ConfigControl::createControl(module_config_t*, QWidget*, QBoxLayout*, int)`.
    pub fn create_control_in_box(
        item: ModuleConfig,
        layout: &mut BoxLayout,
        line: i32,
    ) -> Option<Self> {
        let mut ctrl = Self::create_control(item)?;
        ctrl.insert_into_box(layout, line);
        Some(ctrl)
    }
}

impl ConfigControl for AnyConfigControl {
    fn config_item(&self) -> Option<&ModuleConfig> {
        match self {
            Self::Integer(c) => c.config_item(),
            Self::IntegerRange(c) => c.config_item(),
            Self::IntegerRangeSlider(c) => c.config_item(),
            Self::IntegerList(c) => c.config_item(),
            Self::Bool(c) => c.config_item(),
            Self::Color(c) => c.config_item(),
            Self::Float(c) => c.config_item(),
            Self::FloatRange(c) => c.config_item(),
            Self::String(c) => c.config_item(),
            Self::Password(c) => c.config_item(),
            Self::File(c) => c.config_item(),
            Self::Directory(c) => c.config_item(),
            Self::Font(c) => c.config_item(),
            Self::Module(c) => c.config_item(),
            Self::ModuleList(c) => c.config_item(),
            Self::StringList(c) => c.config_item(),
        }
    }

    fn config_item_mut(&mut self) -> Option<&mut ModuleConfig> {
        match self {
            Self::Integer(c) => c.config_item_mut(),
            Self::IntegerRange(c) => c.config_item_mut(),
            Self::IntegerRangeSlider(c) => c.config_item_mut(),
            Self::IntegerList(c) => c.config_item_mut(),
            Self::Bool(c) => c.config_item_mut(),
            Self::Color(c) => c.config_item_mut(),
            Self::Float(c) => c.config_item_mut(),
            Self::FloatRange(c) => c.config_item_mut(),
            Self::String(c) => c.config_item_mut(),
            Self::Password(c) => c.config_item_mut(),
            Self::File(c) => c.config_item_mut(),
            Self::Directory(c) => c.config_item_mut(),
            Self::Font(c) => c.config_item_mut(),
            Self::Module(c) => c.config_item_mut(),
            Self::ModuleList(c) => c.config_item_mut(),
            Self::StringList(c) => c.config_item_mut(),
        }
    }

    fn insert_into_grid(&mut self, layout: &mut GridLayout, row: i32) {
        match self {
            Self::Integer(c) => c.insert_into_grid(layout, row),
            Self::IntegerRange(c) => c.insert_into_grid(layout, row),
            Self::IntegerRangeSlider(c) => c.insert_into_grid(layout, row),
            Self::IntegerList(c) => c.insert_into_grid(layout, row),
            Self::Bool(c) => c.insert_into_grid(layout, row),
            Self::Color(c) => c.insert_into_grid(layout, row),
            Self::Float(c) => c.insert_into_grid(layout, row),
            Self::FloatRange(c) => c.insert_into_grid(layout, row),
            Self::String(c) => c.insert_into_grid(layout, row),
            Self::Password(c) => c.insert_into_grid(layout, row),
            Self::File(c) => c.insert_into_grid(layout, row),
            Self::Directory(c) => c.insert_into_grid(layout, row),
            Self::Font(c) => c.insert_into_grid(layout, row),
            Self::Module(c) => c.insert_into_grid(layout, row),
            Self::ModuleList(c) => c.insert_into_grid(layout, row),
            Self::StringList(c) => c.insert_into_grid(layout, row),
        }
    }

    fn insert_into_box(&mut self, layout: &mut BoxLayout, index: i32) {
        match self {
            Self::Integer(c) => c.insert_into_box(layout, index),
            Self::IntegerRange(c) => c.insert_into_box(layout, index),
            Self::IntegerRangeSlider(c) => c.insert_into_box(layout, index),
            Self::IntegerList(c) => c.insert_into_box(layout, index),
            Self::Bool(c) => c.insert_into_box(layout, index),
            Self::Color(c) => c.insert_into_box(layout, index),
            Self::Float(c) => c.insert_into_box(layout, index),
            Self::FloatRange(c) => c.insert_into_box(layout, index),
            Self::String(c) => c.insert_into_box(layout, index),
            Self::Password(c) => c.insert_into_box(layout, index),
            Self::File(c) => c.insert_into_box(layout, index),
            Self::Directory(c) => c.insert_into_box(layout, index),
            Self::Font(c) => c.insert_into_box(layout, index),
            Self::Module(c) => c.insert_into_box(layout, index),
            Self::ModuleList(c) => c.insert_into_box(layout, index),
            Self::StringList(c) => c.insert_into_box(layout, index),
        }
    }

    fn do_apply(&mut self) {
        match self {
            Self::Integer(c) => c.do_apply(),
            Self::IntegerRange(c) => c.do_apply(),
            Self::IntegerRangeSlider(c) => c.do_apply(),
            Self::IntegerList(c) => c.do_apply(),
            Self::Bool(c) => c.do_apply(),
            Self::Color(c) => c.do_apply(),
            Self::Float(c) => c.do_apply(),
            Self::FloatRange(c) => c.do_apply(),
            Self::String(c) => c.do_apply(),
            Self::Password(c) => c.do_apply(),
            Self::File(c) => c.do_apply(),
            Self::Directory(c) => c.do_apply(),
            Self::Font(c) => c.do_apply(),
            Self::Module(c) => c.do_apply(),
            Self::ModuleList(c) => c.do_apply(),
            Self::StringList(c) => c.do_apply(),
        }
    }

    fn store_value(&mut self) {
        match self {
            Self::Integer(c) => c.store_value(),
            Self::IntegerRange(c) => c.store_value(),
            Self::IntegerRangeSlider(c) => c.store_value(),
            Self::IntegerList(c) => c.store_value(),
            Self::Bool(c) => c.store_value(),
            Self::Color(c) => c.store_value(),
            Self::Float(c) => c.store_value(),
            Self::FloatRange(c) => c.store_value(),
            Self::String(c) => c.store_value(),
            Self::Password(c) => c.store_value(),
            Self::File(c) => c.store_value(),
            Self::Directory(c) => c.store_value(),
            Self::Font(c) => c.store_value(),
            Self::Module(c) => c.store_value(),
            Self::ModuleList(c) => c.store_value(),
            Self::StringList(c) => c.store_value(),
        }
    }

    fn change_visibility(&mut self, visible: bool) {
        match self {
            Self::Integer(c) => c.change_visibility(visible),
            Self::IntegerRange(c) => c.change_visibility(visible),
            Self::IntegerRangeSlider(c) => c.change_visibility(visible),
            Self::IntegerList(c) => c.change_visibility(visible),
            Self::Bool(c) => c.change_visibility(visible),
            Self::Color(c) => c.change_visibility(visible),
            Self::Float(c) => c.change_visibility(visible),
            Self::FloatRange(c) => c.change_visibility(visible),
            Self::String(c) => c.change_visibility(visible),
            Self::Password(c) => c.change_visibility(visible),
            Self::File(c) => c.change_visibility(visible),
            Self::Directory(c) => c.change_visibility(visible),
            Self::Font(c) => c.change_visibility(visible),
            Self::Module(c) => c.change_visibility(visible),
            Self::ModuleList(c) => c.change_visibility(visible),
            Self::StringList(c) => c.change_visibility(visible),
        }
    }

    fn is_changed(&self) -> bool {
        match self {
            Self::Integer(c) => c.is_changed(),
            Self::IntegerRange(c) => c.is_changed(),
            Self::IntegerRangeSlider(c) => c.is_changed(),
            Self::IntegerList(c) => c.is_changed(),
            Self::Bool(c) => c.is_changed(),
            Self::Color(c) => c.is_changed(),
            Self::Float(c) => c.is_changed(),
            Self::FloatRange(c) => c.is_changed(),
            Self::String(c) => c.is_changed(),
            Self::Password(c) => c.is_changed(),
            Self::File(c) => c.is_changed(),
            Self::Directory(c) => c.is_changed(),
            Self::Font(c) => c.is_changed(),
            Self::Module(c) => c.is_changed(),
            Self::ModuleList(c) => c.is_changed(),
            Self::StringList(c) => c.is_changed(),
        }
    }
}

fn value_as_i32(val: &VlcValue) -> i32 {
    match val {
        VlcValue::Int(i) => (*i).clamp(i32::MIN as i64, i32::MAX as i64) as i32,
        VlcValue::Bool(b) => i32::from(*b),
        VlcValue::Float(f) => *f as i32,
        VlcValue::String(s) => s.trim().parse::<i32>().unwrap_or(0),
        _ => 0,
    }
}

fn value_as_f32(val: &VlcValue) -> f32 {
    match val {
        VlcValue::Float(f) => *f,
        VlcValue::Int(i) => *i as f32,
        VlcValue::Bool(b) => if *b { 1.0 } else { 0.0 },
        VlcValue::String(s) => s.trim().parse::<f32>().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn value_as_string(val: &VlcValue) -> String {
    match val {
        VlcValue::String(s) => s.clone(),
        VlcValue::Int(i) => i.to_string(),
        VlcValue::Float(f) => f.to_string(),
        VlcValue::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

fn apply_int_to_item(item: &mut ModuleConfig, val: i32) {
    if item.i_type == CONFIG_ITEM_BOOL {
        item.value = VlcValue::Bool(val != 0);
    } else {
        item.value = VlcValue::Int(val as i64);
    }
    item.saved_value = item.value.clone();
}

fn store_int_to_item(item: &mut ModuleConfig, val: i32) {
    if item.i_type == CONFIG_ITEM_BOOL {
        item.value = VlcValue::Bool(val != 0);
    } else {
        item.value = VlcValue::Int(val as i64);
    }
}

// ============================================================================
// Integer-based controls
// ============================================================================

/// Base trait mirroring `VIntConfigControl`.
pub trait VIntConfigControl: ConfigControl {
    fn get_value(&self) -> i32;
}

/// Pure-Rust port of `IntegerConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct IntegerConfigControl {
    pub p_item: ModuleConfig,
    pub spin: SpinBoxWidget,
    pub label: LabelWidget,
    pub changed: bool,
}

impl IntegerConfigControl {
    pub fn new(item: ModuleConfig) -> Self {
        let label = LabelWidget::new(item.psz_text.clone());
        let spin = SpinBoxWidget::default();
        Self::with_widgets(item, label, spin)
    }

    pub fn with_widgets(item: ModuleConfig, label: LabelWidget, spin: SpinBoxWidget) -> Self {
        let mut ctrl = Self {
            p_item: item,
            spin,
            label,
            changed: false,
        };
        ctrl.finish();
        ctrl
    }

    fn finish(&mut self) {
        self.spin.set_range(i32::MIN, i32::MAX);
        self.spin.set_value(value_as_i32(&self.p_item.value));
        self.spin.tooltip = self.p_item.psz_longtext.clone();
        self.label.tooltip = self.p_item.psz_longtext.clone();
        self.label.buddy_name = Some(self.p_item.psz_name.clone());
    }
}

impl ConfigControl for IntegerConfigControl {
    fn config_item(&self) -> Option<&ModuleConfig> {
        Some(&self.p_item)
    }

    fn config_item_mut(&mut self) -> Option<&mut ModuleConfig> {
        Some(&mut self.p_item)
    }

    fn insert_into_grid(&mut self, layout: &mut GridLayout, row: i32) {
        layout.add_widget(row, 0, "label", &self.p_item.psz_name);
        layout.add_widget(row, 1, "spin", &self.p_item.psz_name);
    }

    fn insert_into_box(&mut self, layout: &mut BoxLayout, index: i32) {
        layout.insert_widget(index, "label", &self.p_item.psz_name);
        layout.insert_widget(index + 1, "spin", &self.p_item.psz_name);
    }

    fn do_apply(&mut self) {
        let val = self.get_value();
        apply_int_to_item(&mut self.p_item, val);
        self.changed = false;
    }

    fn store_value(&mut self) {
        let val = self.get_value();
        store_int_to_item(&mut self.p_item, val);
        self.changed = true;
    }

    fn change_visibility(&mut self, visible: bool) {
        self.spin.visible = visible;
        self.label.visible = visible;
    }

    fn is_changed(&self) -> bool {
        self.changed || value_as_i32(&self.p_item.saved_value) != self.get_value()
    }
}

impl VIntConfigControl for IntegerConfigControl {
    fn get_value(&self) -> i32 {
        self.spin.value
    }
}

/// Pure-Rust port of `IntegerRangeConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct IntegerRangeConfigControl {
    pub inner: IntegerConfigControl,
}

impl IntegerRangeConfigControl {
    pub fn new(item: ModuleConfig) -> Self {
        let label = LabelWidget::new(item.psz_text.clone());
        let spin = SpinBoxWidget::default();
        Self::with_spin(item, label, spin)
    }

    pub fn with_spin(item: ModuleConfig, label: LabelWidget, spin: SpinBoxWidget) -> Self {
        let mut ctrl = Self {
            inner: IntegerConfigControl::with_widgets(item, label, spin),
        };
        ctrl.finish();
        ctrl
    }

    fn finish(&mut self) {
        let min = self
            .inner
            .p_item
            .min
            .map(|v| v.clamp(i32::MIN as f64, i32::MAX as f64) as i32)
            .unwrap_or(i32::MIN);
        let max = self
            .inner
            .p_item
            .max
            .map(|v| v.clamp(i32::MIN as f64, i32::MAX as f64) as i32)
            .unwrap_or(i32::MAX);
        self.inner.spin.set_range(min, max);
        self.inner
            .spin
            .set_value(value_as_i32(&self.inner.p_item.value));
    }
}

impl ConfigControl for IntegerRangeConfigControl {
    fn config_item(&self) -> Option<&ModuleConfig> {
        self.inner.config_item()
    }

    fn config_item_mut(&mut self) -> Option<&mut ModuleConfig> {
        self.inner.config_item_mut()
    }

    fn insert_into_grid(&mut self, layout: &mut GridLayout, row: i32) {
        self.inner.insert_into_grid(layout, row);
    }

    fn insert_into_box(&mut self, layout: &mut BoxLayout, index: i32) {
        self.inner.insert_into_box(layout, index);
    }

    fn do_apply(&mut self) {
        self.inner.do_apply();
    }

    fn store_value(&mut self) {
        self.inner.store_value();
    }

    fn change_visibility(&mut self, visible: bool) {
        self.inner.change_visibility(visible);
    }

    fn is_changed(&self) -> bool {
        self.inner.is_changed()
    }
}

impl VIntConfigControl for IntegerRangeConfigControl {
    fn get_value(&self) -> i32 {
        self.inner.get_value()
    }
}

/// Pure-Rust port of `IntegerRangeSliderConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct IntegerRangeSliderConfigControl {
    pub p_item: ModuleConfig,
    pub slider: SliderWidget,
    pub label: LabelWidget,
    pub changed: bool,
}

impl IntegerRangeSliderConfigControl {
    pub fn new(item: ModuleConfig, label: LabelWidget, slider: SliderWidget) -> Self {
        let mut ctrl = Self {
            p_item: item,
            slider,
            label,
            changed: false,
        };
        ctrl.finish();
        ctrl
    }

    fn finish(&mut self) {
        let min = self
            .p_item
            .min
            .map(|v| v.clamp(i32::MIN as f64, i32::MAX as f64) as i32)
            .unwrap_or(0);
        let max = self
            .p_item
            .max
            .map(|v| v.clamp(i32::MIN as f64, i32::MAX as f64) as i32)
            .unwrap_or(100);
        self.slider.set_range(min, max);
        self.slider.set_value(value_as_i32(&self.p_item.value));
        self.slider.tooltip = self.p_item.psz_longtext.clone();
        self.label.tooltip = self.p_item.psz_longtext.clone();
    }
}

impl ConfigControl for IntegerRangeSliderConfigControl {
    fn config_item(&self) -> Option<&ModuleConfig> {
        Some(&self.p_item)
    }

    fn config_item_mut(&mut self) -> Option<&mut ModuleConfig> {
        Some(&mut self.p_item)
    }

    fn do_apply(&mut self) {
        let val = self.get_value();
        apply_int_to_item(&mut self.p_item, val);
        self.changed = false;
    }

    fn store_value(&mut self) {
        let val = self.get_value();
        store_int_to_item(&mut self.p_item, val);
        self.changed = true;
    }

    fn change_visibility(&mut self, visible: bool) {
        self.slider.visible = visible;
        self.label.visible = visible;
    }

    fn is_changed(&self) -> bool {
        self.changed || value_as_i32(&self.p_item.saved_value) != self.get_value()
    }
}

impl VIntConfigControl for IntegerRangeSliderConfigControl {
    fn get_value(&self) -> i32 {
        self.slider.value
    }
}

/// Pure-Rust port of `IntegerListConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct IntegerListConfigControl {
    pub p_item: ModuleConfig,
    pub label: LabelWidget,
    pub combo: ComboBoxWidget,
    pub changed: bool,
}

impl IntegerListConfigControl {
    pub fn new(item: ModuleConfig) -> Self {
        let label = LabelWidget::new(item.psz_text.clone());
        let combo = ComboBoxWidget::new();
        Self::with_widgets(item, label, combo)
    }

    pub fn with_widgets(item: ModuleConfig, label: LabelWidget, combo: ComboBoxWidget) -> Self {
        let mut ctrl = Self {
            p_item: item,
            label,
            combo,
            changed: false,
        };
        ctrl.finish();
        ctrl
    }

    fn finish(&mut self) {
        self.combo.items.clear();
        self.combo.current_index = None;
        let current = value_as_i32(&self.p_item.value);
        for &(val, ref text) in &self.p_item.int_list {
            self.combo.add_item(text.clone(), VlcValue::Int(val as i64));
        }
        if let Some(idx) = self.combo.find_data(&VlcValue::Int(current as i64)) {
            self.combo.set_current_index(idx);
        }
        self.combo.tooltip = self.p_item.psz_longtext.clone();
        self.label.tooltip = self.p_item.psz_longtext.clone();
    }
}

impl ConfigControl for IntegerListConfigControl {
    fn config_item(&self) -> Option<&ModuleConfig> {
        Some(&self.p_item)
    }

    fn config_item_mut(&mut self) -> Option<&mut ModuleConfig> {
        Some(&mut self.p_item)
    }

    fn insert_into_grid(&mut self, layout: &mut GridLayout, row: i32) {
        layout.add_widget(row, 0, "label", &self.p_item.psz_name);
        layout.add_widget(row, 1, "combo", &self.p_item.psz_name);
    }

    fn insert_into_box(&mut self, layout: &mut BoxLayout, index: i32) {
        layout.insert_widget(index, "label", &self.p_item.psz_name);
        layout.insert_widget(index + 1, "combo", &self.p_item.psz_name);
    }

    fn do_apply(&mut self) {
        let val = self.get_value();
        apply_int_to_item(&mut self.p_item, val);
        self.changed = false;
    }

    fn store_value(&mut self) {
        let val = self.get_value();
        store_int_to_item(&mut self.p_item, val);
        self.changed = true;
    }

    fn change_visibility(&mut self, visible: bool) {
        self.combo.visible = visible;
        self.label.visible = visible;
    }

    fn is_changed(&self) -> bool {
        self.changed || value_as_i32(&self.p_item.saved_value) != self.get_value()
    }
}

impl VIntConfigControl for IntegerListConfigControl {
    fn get_value(&self) -> i32 {
        self.combo.current_data().map_or(0, value_as_i32)
    }
}

/// Pure-Rust port of `BoolConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct BoolConfigControl {
    pub p_item: ModuleConfig,
    pub checkbox: ButtonWidget,
    pub changed: bool,
}

impl BoolConfigControl {
    pub fn new(item: ModuleConfig) -> Self {
        let checkbox = ButtonWidget::checkbox(item.psz_text.clone(), false);
        Self::with_checkbox(item, checkbox)
    }

    pub fn with_checkbox(item: ModuleConfig, checkbox: ButtonWidget) -> Self {
        let mut ctrl = Self {
            p_item: item,
            checkbox,
            changed: false,
        };
        ctrl.finish();
        ctrl
    }

    fn finish(&mut self) {
        self.checkbox.checked = value_as_i32(&self.p_item.value) != 0;
        self.checkbox.checkable = true;
        self.checkbox.tooltip = self.p_item.psz_longtext.clone();
    }
}

impl ConfigControl for BoolConfigControl {
    fn config_item(&self) -> Option<&ModuleConfig> {
        Some(&self.p_item)
    }

    fn config_item_mut(&mut self) -> Option<&mut ModuleConfig> {
        Some(&mut self.p_item)
    }

    fn insert_into_grid(&mut self, layout: &mut GridLayout, row: i32) {
        layout.add_widget(row, 0, "checkbox", &self.p_item.psz_name);
    }

    fn insert_into_box(&mut self, layout: &mut BoxLayout, index: i32) {
        layout.insert_widget(index, "checkbox", &self.p_item.psz_name);
    }

    fn do_apply(&mut self) {
        let val = self.get_value();
        apply_int_to_item(&mut self.p_item, val);
        self.changed = false;
    }

    fn store_value(&mut self) {
        let val = self.get_value();
        store_int_to_item(&mut self.p_item, val);
        self.changed = true;
    }

    fn change_visibility(&mut self, visible: bool) {
        self.checkbox.visible = visible;
    }

    fn is_changed(&self) -> bool {
        self.changed || (value_as_i32(&self.p_item.saved_value) != 0) != (self.get_value() != 0)
    }
}

impl VIntConfigControl for BoolConfigControl {
    fn get_value(&self) -> i32 {
        i32::from(self.checkbox.checked)
    }
}

/// Pure-Rust port of `ColorConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct ColorConfigControl {
    pub p_item: ModuleConfig,
    pub label: LabelWidget,
    pub color_but: ButtonWidget,
    pub color_px: ColorPixmap,
    pub i_color: i32,
    pub changed: bool,
}

impl ColorConfigControl {
    pub fn new(item: ModuleConfig) -> Self {
        let label = LabelWidget::new(item.psz_text.clone());
        let color_but = ButtonWidget::pushbutton("");
        Self::with_widgets(item, label, color_but)
    }

    pub fn with_widgets(item: ModuleConfig, label: LabelWidget, color_but: ButtonWidget) -> Self {
        let mut ctrl = Self {
            p_item: item,
            label,
            color_but,
            color_px: ColorPixmap::default(),
            i_color: 0,
            changed: false,
        };
        ctrl.finish();
        ctrl
    }

    fn finish(&mut self) {
        self.i_color = value_as_i32(&self.p_item.value) & 0x00FF_FFFF;
        self.color_px.rgb = self.i_color as u32;
        self.color_but.text = format!("#{:06X}", self.i_color & 0x00FF_FFFF);
        self.color_but.tooltip = self.p_item.psz_longtext.clone();
        self.label.tooltip = self.p_item.psz_longtext.clone();
    }

    /// Mirrors `ColorConfigControl::selectColor()`.
    pub fn select_color(&mut self, selected_rgb: i32) {
        self.i_color = selected_rgb & 0x00FF_FFFF;
        self.color_px.rgb = self.i_color as u32;
        self.color_but.text = format!("#{:06X}", self.i_color);
        self.changed = true;
    }
}

impl ConfigControl for ColorConfigControl {
    fn config_item(&self) -> Option<&ModuleConfig> {
        Some(&self.p_item)
    }

    fn config_item_mut(&mut self) -> Option<&mut ModuleConfig> {
        Some(&mut self.p_item)
    }

    fn insert_into_grid(&mut self, layout: &mut GridLayout, row: i32) {
        layout.add_widget(row, 0, "label", &self.p_item.psz_name);
        layout.add_widget(row, 1, "color_button", &self.p_item.psz_name);
    }

    fn insert_into_box(&mut self, layout: &mut BoxLayout, index: i32) {
        layout.insert_widget(index, "label", &self.p_item.psz_name);
        layout.insert_widget(index + 1, "color_button", &self.p_item.psz_name);
    }

    fn do_apply(&mut self) {
        let val = self.get_value();
        apply_int_to_item(&mut self.p_item, val);
        self.changed = false;
    }

    fn store_value(&mut self) {
        let val = self.get_value();
        store_int_to_item(&mut self.p_item, val);
        self.changed = true;
    }

    fn change_visibility(&mut self, visible: bool) {
        self.color_but.visible = visible;
        self.label.visible = visible;
    }

    fn is_changed(&self) -> bool {
        self.changed || (value_as_i32(&self.p_item.saved_value) & 0x00FF_FFFF) != self.get_value()
    }
}

impl VIntConfigControl for ColorConfigControl {
    fn get_value(&self) -> i32 {
        self.i_color
    }
}

// ============================================================================
// Float-based controls
// ============================================================================

/// Base trait mirroring `VFloatConfigControl`.
pub trait VFloatConfigControl: ConfigControl {
    fn get_value(&self) -> f32;
}

/// Pure-Rust port of `FloatConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct FloatConfigControl {
    pub p_item: ModuleConfig,
    pub spin: DoubleSpinBoxWidget,
    pub label: LabelWidget,
    pub changed: bool,
}

impl FloatConfigControl {
    pub fn new(item: ModuleConfig) -> Self {
        let label = LabelWidget::new(item.psz_text.clone());
        let spin = DoubleSpinBoxWidget::default();
        Self::with_widgets(item, label, spin)
    }

    pub fn with_widgets(
        item: ModuleConfig,
        label: LabelWidget,
        spin: DoubleSpinBoxWidget,
    ) -> Self {
        let mut ctrl = Self {
            p_item: item,
            spin,
            label,
            changed: false,
        };
        ctrl.finish();
        ctrl
    }

    fn finish(&mut self) {
        self.spin.set_range(-1_000_000.0, 1_000_000.0);
        self.spin
            .set_value(value_as_f32(&self.p_item.value) as f64);
        self.spin.tooltip = self.p_item.psz_longtext.clone();
        self.label.tooltip = self.p_item.psz_longtext.clone();
    }
}

impl ConfigControl for FloatConfigControl {
    fn config_item(&self) -> Option<&ModuleConfig> {
        Some(&self.p_item)
    }

    fn config_item_mut(&mut self) -> Option<&mut ModuleConfig> {
        Some(&mut self.p_item)
    }

    fn insert_into_grid(&mut self, layout: &mut GridLayout, row: i32) {
        layout.add_widget(row, 0, "label", &self.p_item.psz_name);
        layout.add_widget(row, 1, "double_spin", &self.p_item.psz_name);
    }

    fn insert_into_box(&mut self, layout: &mut BoxLayout, index: i32) {
        layout.insert_widget(index, "label", &self.p_item.psz_name);
        layout.insert_widget(index + 1, "double_spin", &self.p_item.psz_name);
    }

    fn do_apply(&mut self) {
        let val = self.get_value();
        self.p_item.value = VlcValue::Float(val);
        self.p_item.saved_value = self.p_item.value.clone();
        self.changed = false;
    }

    fn store_value(&mut self) {
        let val = self.get_value();
        self.p_item.value = VlcValue::Float(val);
        self.changed = true;
    }

    fn change_visibility(&mut self, visible: bool) {
        self.spin.visible = visible;
        self.label.visible = visible;
    }

    fn is_changed(&self) -> bool {
        self.changed
            || (value_as_f32(&self.p_item.saved_value) - self.get_value()).abs() > f32::EPSILON
    }
}

impl VFloatConfigControl for FloatConfigControl {
    fn get_value(&self) -> f32 {
        self.spin.value as f32
    }
}

/// Pure-Rust port of `FloatRangeConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct FloatRangeConfigControl {
    pub inner: FloatConfigControl,
}

impl FloatRangeConfigControl {
    pub fn new(item: ModuleConfig) -> Self {
        let label = LabelWidget::new(item.psz_text.clone());
        let spin = DoubleSpinBoxWidget::default();
        Self::with_widgets(item, label, spin)
    }

    pub fn with_widgets(
        item: ModuleConfig,
        label: LabelWidget,
        spin: DoubleSpinBoxWidget,
    ) -> Self {
        let mut ctrl = Self {
            inner: FloatConfigControl::with_widgets(item, label, spin),
        };
        ctrl.finish();
        ctrl
    }

    fn finish(&mut self) {
        let min = self.inner.p_item.min.unwrap_or(-1_000_000.0);
        let max = self.inner.p_item.max.unwrap_or(1_000_000.0);
        self.inner.spin.set_range(min, max);
        self.inner
            .spin
            .set_value(value_as_f32(&self.inner.p_item.value) as f64);
    }
}

impl ConfigControl for FloatRangeConfigControl {
    fn config_item(&self) -> Option<&ModuleConfig> {
        self.inner.config_item()
    }

    fn config_item_mut(&mut self) -> Option<&mut ModuleConfig> {
        self.inner.config_item_mut()
    }

    fn insert_into_grid(&mut self, layout: &mut GridLayout, row: i32) {
        self.inner.insert_into_grid(layout, row);
    }

    fn insert_into_box(&mut self, layout: &mut BoxLayout, index: i32) {
        self.inner.insert_into_box(layout, index);
    }

    fn do_apply(&mut self) {
        self.inner.do_apply();
    }

    fn store_value(&mut self) {
        self.inner.store_value();
    }

    fn change_visibility(&mut self, visible: bool) {
        self.inner.change_visibility(visible);
    }

    fn is_changed(&self) -> bool {
        self.inner.is_changed()
    }
}

impl VFloatConfigControl for FloatRangeConfigControl {
    fn get_value(&self) -> f32 {
        self.inner.get_value()
    }
}

// ============================================================================
// String-based controls
// ============================================================================

/// Base trait mirroring `VStringConfigControl`.
pub trait VStringConfigControl: ConfigControl {
    fn get_value(&self) -> String;
}

/// Pure-Rust port of `StringConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct StringConfigControl {
    pub p_item: ModuleConfig,
    pub text: LineEditWidget,
    pub label: LabelWidget,
    pub changed: bool,
}

impl StringConfigControl {
    pub fn new(item: ModuleConfig) -> Self {
        let label = LabelWidget::new(item.psz_text.clone());
        let text = LineEditWidget::default();
        Self::with_widgets(item, label, text)
    }

    pub fn with_widgets(item: ModuleConfig, label: LabelWidget, text: LineEditWidget) -> Self {
        let mut ctrl = Self {
            p_item: item,
            text,
            label,
            changed: false,
        };
        ctrl.finish();
        ctrl
    }

    fn finish(&mut self) {
        self.text.text = value_as_string(&self.p_item.value);
        self.text.tooltip = self.p_item.psz_longtext.clone();
        self.label.tooltip = self.p_item.psz_longtext.clone();
    }
}

impl ConfigControl for StringConfigControl {
    fn config_item(&self) -> Option<&ModuleConfig> {
        Some(&self.p_item)
    }

    fn config_item_mut(&mut self) -> Option<&mut ModuleConfig> {
        Some(&mut self.p_item)
    }

    fn insert_into_grid(&mut self, layout: &mut GridLayout, row: i32) {
        layout.add_widget(row, 0, "label", &self.p_item.psz_name);
        layout.add_widget(row, 1, "line_edit", &self.p_item.psz_name);
    }

    fn insert_into_box(&mut self, layout: &mut BoxLayout, index: i32) {
        layout.insert_widget(index, "label", &self.p_item.psz_name);
        layout.insert_widget(index + 1, "line_edit", &self.p_item.psz_name);
    }

    fn do_apply(&mut self) {
        let val = self.get_value();
        self.p_item.value = VlcValue::String(val);
        self.p_item.saved_value = self.p_item.value.clone();
        self.changed = false;
    }

    fn store_value(&mut self) {
        let val = self.get_value();
        self.p_item.value = VlcValue::String(val);
        self.changed = true;
    }

    fn change_visibility(&mut self, visible: bool) {
        self.text.visible = visible;
        self.label.visible = visible;
    }

    fn is_changed(&self) -> bool {
        self.changed || value_as_string(&self.p_item.saved_value) != self.get_value()
    }
}

impl VStringConfigControl for StringConfigControl {
    fn get_value(&self) -> String {
        self.text.text.clone()
    }
}

/// Pure-Rust port of `PasswordConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct PasswordConfigControl {
    pub inner: StringConfigControl,
}

impl PasswordConfigControl {
    pub fn new(item: ModuleConfig) -> Self {
        let label = LabelWidget::new(item.psz_text.clone());
        let text = LineEditWidget::default();
        Self::with_widgets(item, label, text)
    }

    pub fn with_widgets(item: ModuleConfig, label: LabelWidget, text: LineEditWidget) -> Self {
        let mut ctrl = Self {
            inner: StringConfigControl::with_widgets(item, label, text),
        };
        ctrl.finish();
        ctrl
    }

    fn finish(&mut self) {
        self.inner.text.echo_password = true;
    }
}

impl ConfigControl for PasswordConfigControl {
    fn config_item(&self) -> Option<&ModuleConfig> {
        self.inner.config_item()
    }

    fn config_item_mut(&mut self) -> Option<&mut ModuleConfig> {
        self.inner.config_item_mut()
    }

    fn insert_into_grid(&mut self, layout: &mut GridLayout, row: i32) {
        self.inner.insert_into_grid(layout, row);
    }

    fn insert_into_box(&mut self, layout: &mut BoxLayout, index: i32) {
        self.inner.insert_into_box(layout, index);
    }

    fn do_apply(&mut self) {
        self.inner.do_apply();
    }

    fn store_value(&mut self) {
        self.inner.store_value();
    }

    fn change_visibility(&mut self, visible: bool) {
        self.inner.change_visibility(visible);
    }

    fn is_changed(&self) -> bool {
        self.inner.is_changed()
    }
}

impl VStringConfigControl for PasswordConfigControl {
    fn get_value(&self) -> String {
        self.inner.get_value()
    }
}

/// Pure-Rust port of `FileConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct FileConfigControl {
    pub p_item: ModuleConfig,
    pub text: LineEditWidget,
    pub label: LabelWidget,
    pub browse: ButtonWidget,
    pub changed: bool,
}

impl FileConfigControl {
    pub fn new(item: ModuleConfig) -> Self {
        let label = LabelWidget::new(item.psz_text.clone());
        let text = LineEditWidget::default();
        let browse = ButtonWidget::pushbutton("Browse...");
        Self::with_widgets(item, label, text, browse)
    }

    pub fn with_widgets(
        item: ModuleConfig,
        label: LabelWidget,
        text: LineEditWidget,
        browse: ButtonWidget,
    ) -> Self {
        let mut ctrl = Self {
            p_item: item,
            text,
            label,
            browse,
            changed: false,
        };
        ctrl.finish();
        ctrl
    }

    fn finish(&mut self) {
        self.text.text = value_as_string(&self.p_item.value);
        self.text.tooltip = self.p_item.psz_longtext.clone();
        self.label.tooltip = self.p_item.psz_longtext.clone();
    }

    /// Mirrors `FileConfigControl::updateField()`.
    pub fn update_field(&mut self, chosen_path: impl Into<String>) {
        let chosen = chosen_path.into();
        if !chosen.is_empty() {
            self.text.text = chosen;
            self.changed = true;
        }
    }
}

impl ConfigControl for FileConfigControl {
    fn config_item(&self) -> Option<&ModuleConfig> {
        Some(&self.p_item)
    }

    fn config_item_mut(&mut self) -> Option<&mut ModuleConfig> {
        Some(&mut self.p_item)
    }

    fn insert_into_grid(&mut self, layout: &mut GridLayout, row: i32) {
        layout.add_widget(row, 0, "label", &self.p_item.psz_name);
        layout.add_widget(row, 1, "file_edit", &self.p_item.psz_name);
        layout.add_widget(row, 2, "browse", &self.p_item.psz_name);
    }

    fn insert_into_box(&mut self, layout: &mut BoxLayout, index: i32) {
        layout.insert_widget(index, "label", &self.p_item.psz_name);
        layout.insert_widget(index + 1, "file_edit", &self.p_item.psz_name);
        layout.insert_widget(index + 2, "browse", &self.p_item.psz_name);
    }

    fn do_apply(&mut self) {
        let val = self.get_value();
        self.p_item.value = VlcValue::String(val);
        self.p_item.saved_value = self.p_item.value.clone();
        self.changed = false;
    }

    fn store_value(&mut self) {
        let val = self.get_value();
        self.p_item.value = VlcValue::String(val);
        self.changed = true;
    }

    fn change_visibility(&mut self, visible: bool) {
        self.text.visible = visible;
        self.label.visible = visible;
        self.browse.visible = visible;
    }

    fn is_changed(&self) -> bool {
        self.changed || value_as_string(&self.p_item.saved_value) != self.get_value()
    }
}

impl VStringConfigControl for FileConfigControl {
    fn get_value(&self) -> String {
        self.text.text.clone()
    }
}

/// Pure-Rust port of `DirectoryConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct DirectoryConfigControl {
    pub inner: FileConfigControl,
}

impl DirectoryConfigControl {
    pub fn new(item: ModuleConfig) -> Self {
        Self {
            inner: FileConfigControl::new(item),
        }
    }

    pub fn with_widgets(
        item: ModuleConfig,
        label: LabelWidget,
        text: LineEditWidget,
        browse: ButtonWidget,
    ) -> Self {
        Self {
            inner: FileConfigControl::with_widgets(item, label, text, browse),
        }
    }

    /// Mirrors `DirectoryConfigControl::updateField()`.
    pub fn update_field(&mut self, chosen_dir: impl Into<String>) {
        let dir = chosen_dir.into();
        if !dir.is_empty() {
            self.inner.text.text = dir;
            self.inner.changed = true;
        }
    }
}

impl ConfigControl for DirectoryConfigControl {
    fn config_item(&self) -> Option<&ModuleConfig> {
        self.inner.config_item()
    }

    fn config_item_mut(&mut self) -> Option<&mut ModuleConfig> {
        self.inner.config_item_mut()
    }

    fn insert_into_grid(&mut self, layout: &mut GridLayout, row: i32) {
        self.inner.insert_into_grid(layout, row);
    }

    fn insert_into_box(&mut self, layout: &mut BoxLayout, index: i32) {
        self.inner.insert_into_box(layout, index);
    }

    fn do_apply(&mut self) {
        self.inner.do_apply();
    }

    fn store_value(&mut self) {
        self.inner.store_value();
    }

    fn change_visibility(&mut self, visible: bool) {
        self.inner.change_visibility(visible);
    }

    fn is_changed(&self) -> bool {
        self.inner.is_changed()
    }
}

impl VStringConfigControl for DirectoryConfigControl {
    fn get_value(&self) -> String {
        self.inner.get_value()
    }
}

/// Pure-Rust port of `FontConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct FontConfigControl {
    pub p_item: ModuleConfig,
    pub label: LabelWidget,
    pub font: FontComboBoxWidget,
    pub changed: bool,
}

impl FontConfigControl {
    pub fn new(item: ModuleConfig) -> Self {
        let label = LabelWidget::new(item.psz_text.clone());
        let mut font = FontComboBoxWidget::default();
        let initial = value_as_string(&item.value);
        if !initial.is_empty() {
            font.current_font = initial;
        }
        Self {
            p_item: item,
            label,
            font,
            changed: false,
        }
    }

    pub fn with_widgets(
        item: ModuleConfig,
        label: LabelWidget,
        mut font: FontComboBoxWidget,
    ) -> Self {
        let initial = value_as_string(&item.value);
        if !initial.is_empty() {
            font.current_font = initial;
        }
        Self {
            p_item: item,
            label,
            font,
            changed: false,
        }
    }
}

impl ConfigControl for FontConfigControl {
    fn config_item(&self) -> Option<&ModuleConfig> {
        Some(&self.p_item)
    }

    fn config_item_mut(&mut self) -> Option<&mut ModuleConfig> {
        Some(&mut self.p_item)
    }

    fn insert_into_grid(&mut self, layout: &mut GridLayout, row: i32) {
        layout.add_widget(row, 0, "label", &self.p_item.psz_name);
        layout.add_widget(row, 1, "font_combo", &self.p_item.psz_name);
    }

    fn insert_into_box(&mut self, layout: &mut BoxLayout, index: i32) {
        layout.insert_widget(index, "label", &self.p_item.psz_name);
        layout.insert_widget(index + 1, "font_combo", &self.p_item.psz_name);
    }

    fn do_apply(&mut self) {
        let val = self.get_value();
        self.p_item.value = VlcValue::String(val);
        self.p_item.saved_value = self.p_item.value.clone();
        self.changed = false;
    }

    fn store_value(&mut self) {
        let val = self.get_value();
        self.p_item.value = VlcValue::String(val);
        self.changed = true;
    }

    fn change_visibility(&mut self, visible: bool) {
        self.font.visible = visible;
        self.label.visible = visible;
    }

    fn is_changed(&self) -> bool {
        self.changed || value_as_string(&self.p_item.saved_value) != self.get_value()
    }
}

impl VStringConfigControl for FontConfigControl {
    fn get_value(&self) -> String {
        self.font.current_font.clone()
    }
}

/// Pure-Rust port of `ModuleConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleConfigControl {
    pub p_item: ModuleConfig,
    pub label: LabelWidget,
    pub combo: ComboBoxWidget,
    pub changed: bool,
}

impl ModuleConfigControl {
    pub fn new(item: ModuleConfig) -> Self {
        let label = LabelWidget::new(item.psz_text.clone());
        let combo = ComboBoxWidget::new();
        Self::with_widgets(item, label, combo)
    }

    pub fn with_widgets(item: ModuleConfig, label: LabelWidget, combo: ComboBoxWidget) -> Self {
        let mut ctrl = Self {
            p_item: item,
            label,
            combo,
            changed: false,
        };
        ctrl.finish();
        ctrl
    }

    fn finish(&mut self) {
        self.combo.items.clear();
        self.combo.current_index = None;
        self.combo
            .add_item("Default", VlcValue::String(String::new()));
        for module in &self.p_item.available_modules {
            if self.p_item.psz_type.is_empty() || module.capability == self.p_item.psz_type {
                self.combo.add_item(
                    module.long_name.clone(),
                    VlcValue::String(module.object_name.clone()),
                );
            }
        }
        let current = value_as_string(&self.p_item.value);
        if let Some(idx) = self.combo.find_data(&VlcValue::String(current)) {
            self.combo.set_current_index(idx);
        }
        self.combo.tooltip = self.p_item.psz_longtext.clone();
        self.label.tooltip = self.p_item.psz_longtext.clone();
    }
}

impl ConfigControl for ModuleConfigControl {
    fn config_item(&self) -> Option<&ModuleConfig> {
        Some(&self.p_item)
    }

    fn config_item_mut(&mut self) -> Option<&mut ModuleConfig> {
        Some(&mut self.p_item)
    }

    fn insert_into_grid(&mut self, layout: &mut GridLayout, row: i32) {
        layout.add_widget(row, 0, "label", &self.p_item.psz_name);
        layout.add_widget(row, 1, "module_combo", &self.p_item.psz_name);
    }

    fn insert_into_box(&mut self, layout: &mut BoxLayout, index: i32) {
        layout.insert_widget(index, "label", &self.p_item.psz_name);
        layout.insert_widget(index + 1, "module_combo", &self.p_item.psz_name);
    }

    fn do_apply(&mut self) {
        let val = self.get_value();
        self.p_item.value = VlcValue::String(val);
        self.p_item.saved_value = self.p_item.value.clone();
        self.changed = false;
    }

    fn store_value(&mut self) {
        let val = self.get_value();
        self.p_item.value = VlcValue::String(val);
        self.changed = true;
    }

    fn change_visibility(&mut self, visible: bool) {
        self.combo.visible = visible;
        self.label.visible = visible;
    }

    fn is_changed(&self) -> bool {
        self.changed || value_as_string(&self.p_item.saved_value) != self.get_value()
    }
}

impl VStringConfigControl for ModuleConfigControl {
    fn get_value(&self) -> String {
        self.combo
            .current_data()
            .map_or_else(String::new, value_as_string)
    }
}

/// Pure-Rust port of `struct checkBoxListItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckBoxListItem {
    pub check_box: ButtonWidget,
    pub psz_module: String,
}

/// Pure-Rust port of `ModuleListConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleListConfigControl {
    pub p_item: ModuleConfig,
    pub modules: Vec<CheckBoxListItem>,
    pub group_box: GroupBoxWidget,
    pub text: LineEditWidget,
    pub by_cat: bool,
    pub changed: bool,
}

impl ModuleListConfigControl {
    pub fn new(item: ModuleConfig, by_cat: bool) -> Self {
        let mut ctrl = Self {
            p_item: item,
            modules: Vec::new(),
            group_box: GroupBoxWidget::default(),
            text: LineEditWidget::default(),
            by_cat,
            changed: false,
        };
        ctrl.finish(by_cat);
        ctrl
    }

    fn finish(&mut self, by_cat: bool) {
        self.by_cat = by_cat;
        self.group_box.title = self.p_item.psz_text.clone();
        self.group_box.tooltip = self.p_item.psz_longtext.clone();
        let initial = value_as_string(&self.p_item.value);
        self.text.text = initial;
        self.text.tooltip = self.p_item.psz_longtext.clone();

        let available = self.p_item.available_modules.clone();
        for module in &available {
            self.checkbox_lists_from_module(module);
        }
    }

    fn checkbox_lists_from_module(&mut self, module: &ModuleDescriptor) {
        if module.is_submodule {
            return;
        }
        if !self.by_cat && module.capability != self.p_item.psz_type {
            return;
        }
        self.checkbox_lists(
            module.long_name.clone(),
            module.help.clone(),
            &module.object_name,
        );
    }

    fn checkbox_lists(&mut self, label: String, help: String, psz_module: &str) {
        let selected = self
            .text
            .text
            .split(':')
            .any(|part| part.trim() == psz_module);
        let mut check_box = ButtonWidget::checkbox(label, selected);
        check_box.tooltip = help;
        self.modules.push(CheckBoxListItem {
            check_box,
            psz_module: psz_module.to_owned(),
        });
    }

    /// Mirrors `ModuleListConfigControl::onUpdate()`.
    pub fn on_update(&mut self) {
        let selected: Vec<&str> = self
            .modules
            .iter()
            .filter(|entry| entry.check_box.checked)
            .map(|entry| entry.psz_module.as_str())
            .collect();
        self.text.text = selected.join(":");
        self.changed = true;
    }
}

impl ConfigControl for ModuleListConfigControl {
    fn config_item(&self) -> Option<&ModuleConfig> {
        Some(&self.p_item)
    }

    fn config_item_mut(&mut self) -> Option<&mut ModuleConfig> {
        Some(&mut self.p_item)
    }

    fn insert_into_grid(&mut self, layout: &mut GridLayout, row: i32) {
        layout.add_widget(row, 0, "group_box", &self.p_item.psz_name);
        layout.add_widget(row + 1, 0, "module_list_edit", &self.p_item.psz_name);
    }

    fn insert_into_box(&mut self, layout: &mut BoxLayout, index: i32) {
        layout.insert_widget(index, "group_box", &self.p_item.psz_name);
        layout.insert_widget(index + 1, "module_list_edit", &self.p_item.psz_name);
    }

    fn do_apply(&mut self) {
        let val = self.get_value();
        self.p_item.value = VlcValue::String(val);
        self.p_item.saved_value = self.p_item.value.clone();
        self.changed = false;
    }

    fn store_value(&mut self) {
        let val = self.get_value();
        self.p_item.value = VlcValue::String(val);
        self.changed = true;
    }

    fn change_visibility(&mut self, visible: bool) {
        self.group_box.visible = visible;
        self.text.visible = visible;
        for item in &mut self.modules {
            item.check_box.visible = visible;
        }
    }

    fn is_changed(&self) -> bool {
        self.changed || value_as_string(&self.p_item.saved_value) != self.get_value()
    }
}

impl VStringConfigControl for ModuleListConfigControl {
    fn get_value(&self) -> String {
        self.text.text.clone()
    }
}

/// Pure-Rust port of `StringListConfigControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct StringListConfigControl {
    pub p_item: ModuleConfig,
    pub combo: ComboBoxWidget,
    pub label: LabelWidget,
    pub changed: bool,
}

impl StringListConfigControl {
    pub fn new(item: ModuleConfig) -> Self {
        let label = LabelWidget::new(item.psz_text.clone());
        let combo = ComboBoxWidget::new();
        Self::with_widgets(item, label, combo)
    }

    pub fn with_widgets(item: ModuleConfig, label: LabelWidget, combo: ComboBoxWidget) -> Self {
        let mut ctrl = Self {
            p_item: item,
            combo,
            label,
            changed: false,
        };
        ctrl.finish();
        ctrl
    }

    fn finish(&mut self) {
        self.combo.items.clear();
        self.combo.current_index = None;
        for (val, text) in &self.p_item.string_list {
            self.combo
                .add_item(text.clone(), VlcValue::String(val.clone()));
        }
        let current = value_as_string(&self.p_item.value);
        if let Some(idx) = self.combo.find_data(&VlcValue::String(current)) {
            self.combo.set_current_index(idx);
        }
        self.combo.tooltip = self.p_item.psz_longtext.clone();
        self.label.tooltip = self.p_item.psz_longtext.clone();
    }

    /// Mirrors `StringListConfigControl::comboIndexChanged(int)`.
    pub fn combo_index_changed(&mut self, index: usize) {
        if self.combo.set_current_index(index) {
            self.changed = true;
        }
    }
}

impl ConfigControl for StringListConfigControl {
    fn config_item(&self) -> Option<&ModuleConfig> {
        Some(&self.p_item)
    }

    fn config_item_mut(&mut self) -> Option<&mut ModuleConfig> {
        Some(&mut self.p_item)
    }

    fn insert_into_grid(&mut self, layout: &mut GridLayout, row: i32) {
        layout.add_widget(row, 0, "label", &self.p_item.psz_name);
        layout.add_widget(row, 1, "string_combo", &self.p_item.psz_name);
    }

    fn insert_into_box(&mut self, layout: &mut BoxLayout, index: i32) {
        layout.insert_widget(index, "label", &self.p_item.psz_name);
        layout.insert_widget(index + 1, "string_combo", &self.p_item.psz_name);
    }

    fn do_apply(&mut self) {
        let val = self.get_value();
        self.p_item.value = VlcValue::String(val);
        self.p_item.saved_value = self.p_item.value.clone();
        self.changed = false;
    }

    fn store_value(&mut self) {
        let val = self.get_value();
        self.p_item.value = VlcValue::String(val);
        self.changed = true;
    }

    fn change_visibility(&mut self, visible: bool) {
        self.combo.visible = visible;
        self.label.visible = visible;
    }

    fn is_changed(&self) -> bool {
        self.changed || value_as_string(&self.p_item.saved_value) != self.get_value()
    }
}

impl VStringConfigControl for StringListConfigControl {
    fn get_value(&self) -> String {
        self.combo
            .current_data()
            .map_or_else(String::new, value_as_string)
    }
}

/// Pure-Rust port of `setfillVLCConfigCombo(const char *configname, QComboBox *combo)`.
pub fn set_fill_vlc_config_combo(
    config: &ModuleConfig,
    combo: &mut ComboBoxWidget,
) -> VlcResult<()> {
    combo.items.clear();
    combo.current_index = None;

    match config.i_type {
        CONFIG_ITEM_INTEGER => {
            for &(val, ref label) in &config.int_list {
                combo.add_item(label.clone(), VlcValue::Int(val as i64));
            }
            let current = VlcValue::Int(value_as_i32(&config.value) as i64);
            if let Some(idx) = combo.find_data(&current) {
                combo.set_current_index(idx);
            }
            Ok(())
        }
        CONFIG_ITEM_STRING => {
            for (val, label) in &config.string_list {
                combo.add_item(label.clone(), VlcValue::String(val.clone()));
            }
            let current = VlcValue::String(value_as_string(&config.value));
            if let Some(idx) = combo.find_data(&current) {
                combo.set_current_index(idx);
            }
            Ok(())
        }
        _ => Err(VlcError::BadVar),
    }
}

// ============================================================================
// Key selector widget & dialogs
// ============================================================================

/// Mirrors `KeySelectorControl::ColumnIndex`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum ColumnIndex {
    ActionCol = 0,
    HotkeyCol = 1,
    GlobalHotkeyCol = 2,
    AnyCol = 3,
}

impl ColumnIndex {
    pub const fn from_usize(col: usize) -> Option<Self> {
        match col {
            0 => Some(Self::ActionCol),
            1 => Some(Self::HotkeyCol),
            2 => Some(Self::GlobalHotkeyCol),
            3 => Some(Self::AnyCol),
            _ => None,
        }
    }
}

/// Pure-Rust port of `struct KeyItemAttr`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KeyItemAttr {
    pub config_name: String,
    pub default_keys: String,
    pub keys: String,
    pub matches_default: bool,
}

/// Pure-Rust port of `class KeyTableItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KeyTableItem {
    pub action_label: String,
    pub visible: bool,
    pub normal: KeyItemAttr,
    pub global: KeyItemAttr,
}

impl KeyTableItem {
    pub fn new(
        action_label: impl Into<String>,
        normal_config: impl Into<String>,
        normal_default: impl Into<String>,
        global_config: impl Into<String>,
        global_default: impl Into<String>,
    ) -> Self {
        let normal_default = normal_default.into();
        let global_default = global_default.into();
        Self {
            action_label: action_label.into(),
            visible: true,
            normal: KeyItemAttr {
                config_name: normal_config.into(),
                keys: normal_default.clone(),
                default_keys: normal_default,
                matches_default: true,
            },
            global: KeyItemAttr {
                config_name: global_config.into(),
                keys: global_default.clone(),
                default_keys: global_default,
                matches_default: true,
            },
        }
    }

    /// Mirrors `KeyTableItem::get_keys(enum ColumnIndex)`.
    pub fn get_keys(&self, column: ColumnIndex) -> &str {
        match column {
            ColumnIndex::GlobalHotkeyCol => &self.global.keys,
            ColumnIndex::HotkeyCol => &self.normal.keys,
            ColumnIndex::ActionCol | ColumnIndex::AnyCol => &self.normal.keys,
        }
    }

    /// Mirrors `KeyTableItem::get_default_keys(enum ColumnIndex)`.
    pub fn get_default_keys(&self, column: ColumnIndex) -> &str {
        match column {
            ColumnIndex::GlobalHotkeyCol => &self.global.default_keys,
            ColumnIndex::HotkeyCol => &self.normal.default_keys,
            ColumnIndex::ActionCol | ColumnIndex::AnyCol => &self.normal.default_keys,
        }
    }

    /// Mirrors `KeyTableItem::set_keys(QString, enum ColumnIndex)`.
    pub fn set_keys(&mut self, keys: impl Into<String>, column: ColumnIndex) {
        let keys = keys.into();
        match column {
            ColumnIndex::HotkeyCol => {
                self.normal.matches_default = keys == self.normal.default_keys;
                self.normal.keys = keys;
            }
            ColumnIndex::GlobalHotkeyCol => {
                self.global.matches_default = keys == self.global.default_keys;
                self.global.keys = keys;
            }
            ColumnIndex::AnyCol => {
                self.normal.matches_default = keys == self.normal.default_keys;
                self.normal.keys = keys.clone();
                self.global.matches_default = keys == self.global.default_keys;
                self.global.keys = keys;
            }
            ColumnIndex::ActionCol => {}
        }
    }

    /// Mirrors `KeyTableItem::set_keys(const char *keys, enum ColumnIndex)` (handles `NULL` as `""`).
    pub fn set_keys_opt(&mut self, keys: Option<&str>, column: ColumnIndex) {
        self.set_keys(keys.unwrap_or(""), column);
    }

    /// Mirrors `KeyTableItem::contains_key(const QString&, enum ColumnIndex)`.
    pub fn contains_key(&self, key: &str, column: ColumnIndex) -> bool {
        if key.is_empty() {
            return false;
        }
        let has_in = |s: &str| s.split('\t').any(|part| !part.is_empty() && part == key);
        match column {
            ColumnIndex::HotkeyCol => has_in(&self.normal.keys),
            ColumnIndex::GlobalHotkeyCol => has_in(&self.global.keys),
            ColumnIndex::AnyCol => has_in(&self.normal.keys) || has_in(&self.global.keys),
            ColumnIndex::ActionCol => false,
        }
    }

    /// Mirrors `KeyTableItem::remove_key(const QString&, enum ColumnIndex)`.
    pub fn remove_key(&mut self, key: &str, column: ColumnIndex) {
        if key.is_empty() {
            return;
        }
        let strip = |existing: &str| -> String {
            existing
                .split('\t')
                .filter(|part| !part.is_empty() && *part != key)
                .collect::<Vec<_>>()
                .join("\t")
        };
        match column {
            ColumnIndex::HotkeyCol => {
                let updated = strip(&self.normal.keys);
                self.set_keys(updated, ColumnIndex::HotkeyCol);
            }
            ColumnIndex::GlobalHotkeyCol => {
                let updated = strip(&self.global.keys);
                self.set_keys(updated, ColumnIndex::GlobalHotkeyCol);
            }
            ColumnIndex::AnyCol => {
                let updated_n = strip(&self.normal.keys);
                self.set_keys(updated_n, ColumnIndex::HotkeyCol);
                let updated_g = strip(&self.global.keys);
                self.set_keys(updated_g, ColumnIndex::GlobalHotkeyCol);
            }
            ColumnIndex::ActionCol => {}
        }
    }
}

/// Pure-Rust port of `KeySelectorControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct KeySelectorControl {
    pub label: LabelWidget,
    pub search_label: LabelWidget,
    pub action_search: LineEditWidget,
    pub search_option: ComboBoxWidget,
    pub search_option_label: LabelWidget,
    pub table: Vec<KeyTableItem>,
    pub existing_keys: HashSet<String>,
    pub clipboard_value: String,
    pub changed: bool,
}

impl Default for KeySelectorControl {
    fn default() -> Self {
        Self::new()
    }
}

impl KeySelectorControl {
    pub fn new() -> Self {
        let mut ctrl = Self {
            label: LabelWidget::new("Hotkeys"),
            search_label: LabelWidget::new("Action"),
            action_search: LineEditWidget::default(),
            search_option: ComboBoxWidget::new(),
            search_option_label: LabelWidget::new("Search in"),
            table: Vec::new(),
            existing_keys: HashSet::new(),
            clipboard_value: String::new(),
            changed: false,
        };
        ctrl.finish();
        ctrl
    }

    fn finish(&mut self) {
        self.search_option.items.clear();
        self.search_option
            .add_item("Action", VlcValue::Int(ColumnIndex::ActionCol as i64));
        self.search_option
            .add_item("Hotkey", VlcValue::Int(ColumnIndex::HotkeyCol as i64));
        self.search_option.add_item(
            "Global",
            VlcValue::Int(ColumnIndex::GlobalHotkeyCol as i64),
        );
        self.search_option
            .add_item("All", VlcValue::Int(ColumnIndex::AnyCol as i64));
    }

    /// Mirrors `KeySelectorControl::find_conflict`.
    pub fn find_conflict(
        table: &[KeyTableItem],
        key: &str,
        ignore_index: Option<usize>,
        column: ColumnIndex,
    ) -> Option<usize> {
        if key.is_empty() {
            return None;
        }
        table.iter().enumerate().find_map(|(idx, item)| {
            if Some(idx) == ignore_index {
                return None;
            }
            if item.contains_key(key, column) {
                Some(idx)
            } else {
                None
            }
        })
    }

    /// Mirrors `KeySelectorControl::buildAppHotkeysList`.
    pub fn build_app_hotkeys_list(&mut self, app_shortcuts: &[String]) {
        for shortcut in app_shortcuts {
            if !shortcut.is_empty() {
                self.existing_keys.insert(shortcut.clone());
            }
        }
    }

    /// Mirrors `KeySelectorControl::unset(KeyTableItem*, ColumnIndex)`.
    pub fn unset(&mut self, item_idx: usize, column: ColumnIndex) {
        if let Some(item) = self.table.get_mut(item_idx) {
            item.set_keys("", column);
            self.changed = true;
        }
    }

    /// Mirrors `KeySelectorControl::unset(QTreeWidgetItem*, int)`.
    pub fn unset_col(&mut self, item_idx: usize, column: usize) {
        if let Some(col) = ColumnIndex::from_usize(column) {
            self.unset(item_idx, col);
        }
    }

    /// Mirrors `KeySelectorControl::reset(KeyTableItem*, ColumnIndex)`.
    pub fn reset(&mut self, item_idx: usize, column: ColumnIndex) {
        if let Some(item) = self.table.get_mut(item_idx) {
            match column {
                ColumnIndex::HotkeyCol => {
                    let def = item.normal.default_keys.clone();
                    item.set_keys(def, ColumnIndex::HotkeyCol);
                }
                ColumnIndex::GlobalHotkeyCol => {
                    let def = item.global.default_keys.clone();
                    item.set_keys(def, ColumnIndex::GlobalHotkeyCol);
                }
                ColumnIndex::AnyCol => {
                    let def_n = item.normal.default_keys.clone();
                    let def_g = item.global.default_keys.clone();
                    item.set_keys(def_n, ColumnIndex::HotkeyCol);
                    item.set_keys(def_g, ColumnIndex::GlobalHotkeyCol);
                }
                ColumnIndex::ActionCol => {}
            }
            self.changed = true;
        }
    }

    /// Mirrors `KeySelectorControl::reset_all(ColumnIndex)`.
    pub fn reset_all(&mut self, column: ColumnIndex) {
        for idx in 0..self.table.len() {
            self.reset(idx, column);
        }
    }

    /// Mirrors `KeySelectorControl::reassign_key`.
    pub fn reassign_key(&mut self, item_idx: usize, keys: &str, column: ColumnIndex) {
        for token in keys.split('\t').filter(|t| !t.is_empty()) {
            for (idx, other) in self.table.iter_mut().enumerate() {
                if idx != item_idx {
                    other.remove_key(token, column);
                }
            }
        }
        if let Some(item) = self.table.get_mut(item_idx) {
            item.set_keys(keys, column);
            self.changed = true;
        }
    }

    /// Mirrors `KeySelectorControl::copy_value`.
    pub fn copy_value(&mut self, item_idx: usize, column: ColumnIndex) -> Option<String> {
        let item = self.table.get(item_idx)?;
        let val = item.get_keys(column).to_owned();
        self.clipboard_value = val.clone();
        Some(val)
    }

    /// Mirrors `KeySelectorControl::filter()`.
    pub fn filter(&mut self) {
        let needle = self.action_search.text.to_lowercase();
        let search_col = self
            .search_option
            .current_data()
            .and_then(|v| ColumnIndex::from_usize(value_as_i32(v).max(0) as usize))
            .unwrap_or(ColumnIndex::AnyCol);

        for item in &mut self.table {
            if needle.is_empty() {
                item.visible = true;
                continue;
            }
            let action_hit = item.action_label.to_lowercase().contains(&needle);
            let normal_hit = item.normal.keys.to_lowercase().contains(&needle);
            let global_hit = item.global.keys.to_lowercase().contains(&needle);
            item.visible = match search_col {
                ColumnIndex::ActionCol => action_hit,
                ColumnIndex::HotkeyCol => normal_hit,
                ColumnIndex::GlobalHotkeyCol => global_hit,
                ColumnIndex::AnyCol => action_hit || normal_hit || global_hit,
            };
        }
    }

    /// Exports modified key bindings as `(config_name, keys)` pairs for `do_apply`.
    pub fn collect_applied_bindings(&self) -> Vec<(String, String)> {
        let mut out = Vec::with_capacity(self.table.len() * 2);
        for item in &self.table {
            if !item.normal.config_name.is_empty() {
                out.push((item.normal.config_name.clone(), item.normal.keys.clone()));
            }
            if !item.global.config_name.is_empty() {
                out.push((item.global.config_name.clone(), item.global.keys.clone()));
            }
        }
        out
    }
}

impl ConfigControl for KeySelectorControl {
    fn config_item(&self) -> Option<&ModuleConfig> {
        None
    }

    fn config_item_mut(&mut self) -> Option<&mut ModuleConfig> {
        None
    }

    fn insert_into_grid(&mut self, layout: &mut GridLayout, row: i32) {
        layout.add_widget(row, 0, "hotkey_label", "hotkeys");
        layout.add_widget(row + 1, 0, "hotkey_search", "hotkeys");
        layout.add_widget(row + 2, 0, "hotkey_table", "hotkeys");
    }

    fn do_apply(&mut self) {
        self.changed = false;
    }

    fn store_value(&mut self) {}

    fn change_visibility(&mut self, visible: bool) {
        self.label.visible = visible;
        self.search_label.visible = visible;
        self.action_search.visible = visible;
        self.search_option.visible = visible;
        self.search_option_label.visible = visible;
    }

    fn is_changed(&self) -> bool {
        self.changed
    }
}

/// Pure-Rust port of `KeyInputDialog`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyInputDialog {
    pub conflicts: bool,
    pub vlckey: String,
    pub vlckey_tr: String,
    pub selected: LabelWidget,
    pub warning: LabelWidget,
    pub ok: ButtonWidget,
    pub unset: ButtonWidget,
    pub key_item_index: usize,
    pub column: ColumnIndex,
    pub existing_keys: HashSet<String>,
    pub accepted: bool,
}

impl KeyInputDialog {
    pub fn new(
        table: &[KeyTableItem],
        key_item_index: usize,
        column: ColumnIndex,
    ) -> Self {
        let current = table
            .get(key_item_index)
            .map(|item| item.get_keys(column).to_owned())
            .unwrap_or_default();
        Self {
            conflicts: false,
            vlckey: current.clone(),
            vlckey_tr: current.clone(),
            selected: LabelWidget::new(current),
            warning: LabelWidget::new(""),
            ok: ButtonWidget::pushbutton("OK"),
            unset: ButtonWidget::pushbutton("Unset"),
            key_item_index,
            column,
            existing_keys: HashSet::new(),
            accepted: false,
        }
    }

    /// Mirrors `KeyInputDialog::setExistingkeysSet(const QSet<QString>*)`.
    pub fn set_existing_keys_set(&mut self, keyset: Option<&HashSet<String>>) {
        self.existing_keys = keyset.cloned().unwrap_or_default();
    }

    /// Mirrors `KeyInputDialog::checkForConflicts(const QString&)`.
    pub fn check_for_conflicts(&mut self, table: &[KeyTableItem], sequence: &str) {
        self.conflicts = false;
        self.warning.text.clear();

        if sequence.is_empty() {
            return;
        }

        if let Some(conflict_idx) =
            KeySelectorControl::find_conflict(table, sequence, Some(self.key_item_index), self.column)
        {
            self.conflicts = true;
            let action = &table[conflict_idx].action_label;
            self.warning.text = format!("Key already assigned to: {action}");
        } else if self.existing_keys.contains(sequence) {
            self.conflicts = true;
            self.warning.text = format!("Key conflicts with application shortcut: {sequence}");
        }
    }

    /// Mirrors `KeyInputDialog::keyPressEvent(QKeyEvent*)`.
    pub fn key_press_event(
        &mut self,
        table: &[KeyTableItem],
        vlc_sequence: impl Into<String>,
        translated_sequence: impl Into<String>,
    ) {
        let seq = vlc_sequence.into();
        let tr = translated_sequence.into();
        self.vlckey = seq.clone();
        self.vlckey_tr = tr.clone();
        self.selected.text = tr;
        self.check_for_conflicts(table, &seq);
    }

    /// Mirrors `KeyInputDialog::wheelEvent(QWheelEvent*)`.
    pub fn wheel_event(&mut self, table: &[KeyTableItem], delta_y: i32) {
        let key = if delta_y >= 0 {
            "Mouse Wheel Up"
        } else {
            "Mouse Wheel Down"
        };
        self.key_press_event(table, key, key);
    }

    /// Mirrors `KeyInputDialog::unsetAction()`.
    pub fn unset_action(&mut self) {
        self.vlckey.clear();
        self.vlckey_tr.clear();
        self.selected.text = "Unset".to_owned();
        self.warning.text.clear();
        self.conflicts = false;
        self.accepted = true;
    }
}

/// Pure-Rust port of `KeyConflictDialog`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyConflictDialog {
    pub key_item_index: usize,
    pub column: ColumnIndex,
    pub conflicting_action: String,
    pub reassign_chosen: bool,
}

impl KeyConflictDialog {
    pub fn new(
        table: &[KeyTableItem],
        key_item_index: usize,
        column: ColumnIndex,
    ) -> Self {
        let conflicting_action = table
            .get(key_item_index)
            .map(|item| item.action_label.clone())
            .unwrap_or_default();
        Self {
            key_item_index,
            column,
            conflicting_action,
            reassign_chosen: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_interface_preview_and_config_control_factory() {
        let mut preview = InterfacePreviewWidget::new();
        assert_eq!(preview.style, InterfacePreviewStyle::Complete);
        preview.set_normal_preview(true);
        assert_eq!(preview.style, InterfacePreviewStyle::Minimal);
        preview.set_preview(InterfacePreviewStyle::Skins);
        assert_eq!(preview.style, InterfacePreviewStyle::Skins);

        let mut int_cfg = ModuleConfig::new("cache-ms", CONFIG_ITEM_INTEGER, VlcValue::Int(300));
        int_cfg.min = Some(0.0);
        int_cfg.max = Some(60_000.0);
        let mut ctrl = AnyConfigControl::create_control(int_cfg).expect("range control");
        assert_eq!(ctrl.get_type(), CONFIG_ITEM_INTEGER);
        assert_eq!(ctrl.get_name(), "cache-ms");

        if let AnyConfigControl::IntegerRange(ref mut range) = ctrl {
            range.inner.spin.set_value(99_999);
            assert_eq!(range.get_value(), 60_000);
        } else {
            panic!("expected IntegerRange");
        }
        ctrl.do_apply();
        assert_eq!(
            ctrl.config_item().map(|c| &c.value),
            Some(&VlcValue::Int(60_000))
        );
    }

    #[test]
    fn test_module_list_and_color_controls() {
        let mut mod_cfg = ModuleConfig::new(
            "video-filter",
            CONFIG_ITEM_MODULE_LIST,
            VlcValue::String("sharpen".to_owned()),
        );
        mod_cfg.psz_type = "video filter".to_owned();
        mod_cfg.available_modules = vec![
            ModuleDescriptor {
                object_name: "sharpen".to_owned(),
                long_name: "Sharpen filter".to_owned(),
                help: String::new(),
                capability: "video filter".to_owned(),
                is_submodule: false,
            },
            ModuleDescriptor {
                object_name: "adjust".to_owned(),
                long_name: "Image adjust".to_owned(),
                help: String::new(),
                capability: "video filter".to_owned(),
                is_submodule: false,
            },
        ];

        let mut mod_list = ModuleListConfigControl::new(mod_cfg, false);
        assert_eq!(mod_list.modules.len(), 2);
        assert!(mod_list.modules[0].check_box.checked);
        assert!(!mod_list.modules[1].check_box.checked);
        mod_list.modules[1].check_box.checked = true;
        mod_list.on_update();
        assert_eq!(mod_list.get_value(), "sharpen:adjust");

        let color_cfg = ModuleConfig::new("osd-color", CONFIG_ITEM_RGB, VlcValue::Int(0x112233));
        let mut color = ColorConfigControl::new(color_cfg);
        assert_eq!(color.get_value(), 0x112233);
        color.select_color(0xFF00AA55u32 as i32);
        assert_eq!(color.get_value(), 0x00AA55);
        assert_eq!(color.color_but.text, "#00AA55");
    }

    #[test]
    fn test_key_table_item_and_conflict_detection() {
        let mut selector = KeySelectorControl::new();
        selector.table.push(KeyTableItem::new(
            "Play/Pause",
            "key-play-pause",
            "Space\tMedia Play Pause",
            "global-key-play-pause",
            "",
        ));
        selector.table.push(KeyTableItem::new(
            "Fullscreen",
            "key-fullscreen",
            "f",
            "global-key-fullscreen",
            "",
        ));

        assert!(selector.table[0].contains_key("Space", ColumnIndex::HotkeyCol));
        assert!(!selector.table[0].contains_key("Spa", ColumnIndex::HotkeyCol));

        let mut dlg = KeyInputDialog::new(&selector.table, 1, ColumnIndex::HotkeyCol);
        let mut app_keys = HashSet::new();
        app_keys.insert("Ctrl+Q".to_owned());
        dlg.set_existing_keys_set(Some(&app_keys));

        dlg.key_press_event(&selector.table, "Space", "Space");
        assert!(dlg.conflicts);
        assert!(dlg.warning.text.contains("Play/Pause"));

        dlg.key_press_event(&selector.table, "Ctrl+Q", "Ctrl+Q");
        assert!(dlg.conflicts);

        dlg.unset_action();
        assert!(!dlg.conflicts);
        assert_eq!(dlg.vlckey, "");

        selector.reassign_key(1, "Space", ColumnIndex::HotkeyCol);
        assert!(!selector.table[0].contains_key("Space", ColumnIndex::HotkeyCol));
        assert!(selector.table[1].contains_key("Space", ColumnIndex::HotkeyCol));

        selector.reset_all(ColumnIndex::HotkeyCol);
        assert!(selector.table[0].contains_key("Space", ColumnIndex::HotkeyCol));
        assert!(selector.table[1].contains_key("f", ColumnIndex::HotkeyCol));
    }

    #[test]
    fn test_set_fill_vlc_config_combo_and_layouts() {
        let mut cfg = ModuleConfig::new("deinterlace", CONFIG_ITEM_INTEGER, VlcValue::Int(1));
        cfg.int_list = vec![
            (0, "Off".to_owned()),
            (1, "Automatic".to_owned()),
            (-1, "On".to_owned()),
        ];
        let mut combo = ComboBoxWidget::new();
        assert!(set_fill_vlc_config_combo(&cfg, &mut combo).is_ok());
        assert_eq!(combo.current_index, Some(1));
        assert_eq!(combo.current_data(), Some(&VlcValue::Int(1)));

        let mut grid = GridLayout::default();
        let mut ctrl = AnyConfigControl::create_control_in_grid(cfg, &mut grid, 4)
            .expect("combo integer list");
        ctrl.hide();
        assert_eq!(grid.slots.len(), 2);
        assert_eq!(grid.slots[0].row, 4);
    }
}
