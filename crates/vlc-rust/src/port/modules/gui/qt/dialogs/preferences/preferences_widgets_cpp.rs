//! Pure-Rust port of `modules/gui/qt/dialogs/preferences/preferences_widgets.cpp`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/preferences/preferences_widgets.cpp`
//! - Copyright (C) 2006-2011 the VideoLAN team
//! - Authors: Clément Stenac, Antoine Cellerier, Jean-Baptiste Kempf
//! - License: GPL-2.0-or-later (compatible with VLC-Rust LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Provides pure-Rust models, controllers, layout placement descriptors,
//! configuration store integration, module/choice resolution, tooltip HTML
//! formatting, and hotkey selector / conflict resolution logic corresponding
//! to the Qt preferences widgets.

use std::collections::{HashMap, HashSet};

use crate::prelude::*;

/// Minimum width in pixels for preference combo/spin boxes (`#define MINWIDTH_BOX 90`).
pub const MINWIDTH_BOX: i32 = 90;

/// Grid layout target column for right-aligned preference controls (`#define LAST_COLUMN 10`).
pub const LAST_COLUMN: i32 = 10;

/// Minimum spacing width for spacer column 1 in preference grid layouts.
pub const GRID_SPACER_MIN_WIDTH: i32 = 10;

/// Default minimum value for unbounded integer spin controls (`-2000000000`).
pub const INT_CONTROL_MIN: i32 = -2_000_000_000;

/// Default maximum value for unbounded integer spin controls (`2000000000`).
pub const INT_CONTROL_MAX: i32 = 2_000_000_000;

/// Default minimum value for unbounded float spin controls (`-2000000000.0`).
pub const FLOAT_CONTROL_MIN: f64 = -2_000_000_000.0;

/// Default maximum value for unbounded float spin controls (`2000000000.0`).
pub const FLOAT_CONTROL_MAX: f64 = 2_000_000_000.0;

/// Default step size for float spin controls (`0.1`).
pub const FLOAT_CONTROL_STEP: f64 = 0.1;

/// Interface preview widget fixed width (`128`).
pub const INTERFACE_PREVIEW_WIDTH: i32 = 128;

/// Interface preview widget fixed height (`100`).
pub const INTERFACE_PREVIEW_HEIGHT: i32 = 100;

/// Color swatch preview width (`34`).
pub const COLOR_PREVIEW_WIDTH: i32 = 34;

/// Color swatch preview height (`20`).
pub const COLOR_PREVIEW_HEIGHT: i32 = 20;

/// Color button minimum width (`40`).
pub const COLOR_BUTTON_MIN_WIDTH: i32 = 40;

/// Prefix used to distinguish global hotkey config items from application hotkeys.
pub const GLOBAL_KEY_PREFIX: &str = "global-";

/// Dialog result code returned when the user clicks "Unset" in `KeyInputDialog` (`done( 2 )`).
pub const KEY_INPUT_UNSET_RESULT: i32 = 2;

/// Formats a plain-text tooltip string into the Qt rich-text HTML wrapper
/// produced by `formatTooltip()` in `preferences_widgets.cpp`.
pub fn format_tooltip(tooltip: &str) -> String {
    let text = tooltip.replace('\n', "<br/>");
    format!(
        "<html><head><meta name=\"qrichtext\" content=\"1\" />\
         <style type=\"text/css\"> p, li {{ white-space: pre-wrap; }} </style></head>\
         <body style=\" font-family:'Sans Serif'; font-style:normal; text-decoration:none;\">\
         <p style=\" margin-top:0px; margin-bottom:0px; margin-left:0px; \
         margin-right:0px; -qt-block-indent:0; text-indent:0px;\">{text}</p></body></html>"
    )
}

/// Converts a path string to native path separators (`/` on Unix, `\` on Windows).
pub fn to_native_separators(path: &str) -> String {
    let sep = std::path::MAIN_SEPARATOR;
    if sep == '/' {
        path.replace('\\', "/")
    } else {
        path.replace('/', "\\")
    }
}

/// Converts a directory path to native separators and strips trailing separators
/// (mirroring `toNativeSepNoSlash()`).
pub fn to_native_sep_no_slash(path: &str) -> String {
    let native = to_native_separators(path);
    let trimmed = native.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() && !native.is_empty() {
        native[..1].to_string()
    } else {
        trimmed.to_string()
    }
}

/// Configuration item classification matching VLC `CONFIG_ITEM_*` and `CONFIG_SUBCATEGORY`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ConfigItemType {
    Module,
    ModuleCat,
    ModuleList,
    ModuleListCat,
    String,
    Password,
    Rgb,
    Integer,
    LoadFile,
    SaveFile,
    Directory,
    Font,
    Key,
    Bool,
    Float,
    Subcategory,
    Unknown(i32),
}

impl ConfigItemType {
    /// Returns `true` when the item belongs to the string configuration family
    /// (corresponding to `(p_config->i_type & 0xF0) == CONFIG_ITEM_STRING`).
    pub const fn is_string_family(self) -> bool {
        matches!(
            self,
            Self::Module
                | Self::ModuleCat
                | Self::ModuleList
                | Self::ModuleListCat
                | Self::String
                | Self::Password
                | Self::LoadFile
                | Self::SaveFile
                | Self::Directory
                | Self::Font
                | Self::Key
        )
    }

    /// Returns a numeric identifier for `ConfigControl::getType()`.
    pub const fn as_raw(self) -> i32 {
        match self {
            Self::Subcategory => 0x07,
            Self::Float => 0x20,
            Self::Integer => 0x40,
            Self::Rgb => 0x41,
            Self::Bool => 0x60,
            Self::String => 0x80,
            Self::Password => 0x81,
            Self::Key => 0x82,
            Self::Module => 0x84,
            Self::ModuleCat => 0x85,
            Self::ModuleList => 0x86,
            Self::ModuleListCat => 0x87,
            Self::LoadFile => 0x8C,
            Self::SaveFile => 0x8D,
            Self::Directory => 0x8E,
            Self::Font => 0x8F,
            Self::Unknown(v) => v,
        }
    }
}

/// Choice entry for string-list config controls.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct StringChoice {
    pub value: String,
    pub text: String,
}

/// Choice entry for integer-list config controls.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IntChoice {
    pub value: i64,
    pub text: String,
}

/// Pure-Rust representation of VLC `module_config_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleConfigItem {
    pub name: String,
    pub item_type: ConfigItemType,
    pub module_type: Option<String>,
    pub text: Option<String>,
    pub longtext: Option<String>,
    pub value: VlcValue,
    pub orig: VlcValue,
    pub min_int: i64,
    pub max_int: i64,
    pub min_float: f32,
    pub max_float: f32,
    pub string_choices: Vec<StringChoice>,
    pub int_choices: Vec<IntChoice>,
}

impl ModuleConfigItem {
    /// Creates a new configuration item with sensible defaults.
    pub fn new(name: impl Into<String>, item_type: ConfigItemType) -> Self {
        let default_val = match item_type {
            ConfigItemType::Float => VlcValue::Float(0.0),
            ConfigItemType::Integer | ConfigItemType::Rgb | ConfigItemType::Subcategory => {
                VlcValue::Int(0)
            }
            ConfigItemType::Bool => VlcValue::Bool(false),
            _ if item_type.is_string_family() => VlcValue::String(String::new()),
            _ => VlcValue::Void,
        };
        Self {
            name: name.into(),
            item_type,
            module_type: None,
            text: None,
            longtext: None,
            value: default_val.clone(),
            orig: default_val,
            min_int: i64::from(i32::MIN),
            max_int: i64::from(i32::MAX),
            min_float: 0.0,
            max_float: 0.0,
            string_choices: Vec::new(),
            int_choices: Vec::new(),
        }
    }

    pub fn list_count(&self) -> usize {
        if self.item_type.is_string_family() {
            self.string_choices.len()
        } else {
            self.int_choices.len()
        }
    }

    pub fn value_str(&self) -> &str {
        match &self.value {
            VlcValue::String(s) => s.as_str(),
            _ => "",
        }
    }

    pub fn orig_str(&self) -> &str {
        match &self.orig {
            VlcValue::String(s) => s.as_str(),
            _ => "",
        }
    }

    pub fn value_int(&self) -> i64 {
        match self.value {
            VlcValue::Int(v) => v,
            VlcValue::Bool(b) => i64::from(b),
            _ => 0,
        }
    }

    pub fn value_float(&self) -> f32 {
        match self.value {
            VlcValue::Float(v) => v,
            _ => 0.0,
        }
    }
}

/// Pure-Rust representation of a VLC plugin/module (`module_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleDescriptor {
    pub object_name: String,
    pub long_name: String,
    pub help: Option<String>,
    pub capabilities: Vec<String>,
    pub configs: Vec<ModuleConfigItem>,
}

impl ModuleDescriptor {
    pub fn new(object_name: impl Into<String>, long_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            long_name: long_name.into(),
            help: None,
            capabilities: Vec::new(),
            configs: Vec::new(),
        }
    }

    pub fn provides(&self, capability: &str) -> bool {
        self.capabilities.iter().any(|c| c == capability)
    }
}

/// Configuration & module lookup backend mirroring VLC's `config_*` and `module_*` C APIs.
pub trait ConfigBackend {
    fn find_config(&self, name: &str) -> Option<&ModuleConfigItem>;
    fn put_psz(&mut self, name: &str, value: &str) -> VlcResult<()>;
    fn put_int(&mut self, name: &str, value: i64) -> VlcResult<()>;
    fn put_float(&mut self, name: &str, value: f32) -> VlcResult<()>;
    fn get_psz_choices(&self, name: &str) -> Vec<StringChoice>;
    fn get_int_choices(&self, name: &str) -> Vec<IntChoice>;
    fn list_modules(&self) -> Vec<&ModuleDescriptor>;
    fn main_module(&self) -> Option<&ModuleDescriptor>;
    fn home_dir(&self) -> &str;
}

/// Self-contained in-memory configuration and module registry for pure-Rust usage & tests.
#[derive(Debug, Clone, Default)]
pub struct InMemoryConfigStore {
    pub modules: Vec<ModuleDescriptor>,
    pub items_order: Vec<String>,
    pub items: HashMap<String, ModuleConfigItem>,
    pub home_directory: String,
    pub is_windows_target: bool,
}

impl InMemoryConfigStore {
    pub fn new() -> Self {
        Self {
            modules: Vec::new(),
            items_order: Vec::new(),
            items: HashMap::new(),
            home_directory: "/home/vlc".to_string(),
            is_windows_target: cfg!(windows),
        }
    }

    pub fn register_item(&mut self, item: ModuleConfigItem) {
        let name = item.name.clone();
        if !self.items.contains_key(&name) {
            self.items_order.push(name.clone());
        }
        self.items.insert(name, item);
    }

    pub fn register_module(&mut self, module: ModuleDescriptor) {
        for cfg in &module.configs {
            if cfg.item_type != ConfigItemType::Subcategory {
                self.register_item(cfg.clone());
            }
        }
        self.modules.push(module);
    }
}

impl ConfigBackend for InMemoryConfigStore {
    fn find_config(&self, name: &str) -> Option<&ModuleConfigItem> {
        self.items.get(name)
    }

    fn put_psz(&mut self, name: &str, value: &str) -> VlcResult<()> {
        let item = self
            .items
            .get_mut(name)
            .ok_or_else(|| VlcError::NoVar)?;
        item.value = VlcValue::String(value.to_string());
        Ok(())
    }

    fn put_int(&mut self, name: &str, value: i64) -> VlcResult<()> {
        let item = self
            .items
            .get_mut(name)
            .ok_or_else(|| VlcError::NoVar)?;
        item.value = VlcValue::Int(value);
        Ok(())
    }

    fn put_float(&mut self, name: &str, value: f32) -> VlcResult<()> {
        let item = self
            .items
            .get_mut(name)
            .ok_or_else(|| VlcError::NoVar)?;
        item.value = VlcValue::Float(value);
        Ok(())
    }

    fn get_psz_choices(&self, name: &str) -> Vec<StringChoice> {
        self.items
            .get(name)
            .map(|i| i.string_choices.clone())
            .unwrap_or_default()
    }

    fn get_int_choices(&self, name: &str) -> Vec<IntChoice> {
        self.items
            .get(name)
            .map(|i| i.int_choices.clone())
            .unwrap_or_default()
    }

    fn list_modules(&self) -> Vec<&ModuleDescriptor> {
        self.modules.iter().collect()
    }

    fn main_module(&self) -> Option<&ModuleDescriptor> {
        self.modules.iter().find(|m| m.object_name == "core")
    }

    fn home_dir(&self) -> &str {
        &self.home_directory
    }
}

/// Alignment flags mirroring Qt `Qt::Alignment`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Alignment {
    #[default]
    Default,
    Right,
    Center,
}

/// Text echo mode for `QLineEdit`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EchoMode {
    #[default]
    Normal,
    Password,
}

/// Font weight matching `QFont::Weight`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FontWeight {
    #[default]
    Normal,
    Bold,
}

/// Layout item placed into a grid (`QGridLayout`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GridPlacement {
    pub widget_id: String,
    pub row: i32,
    pub column: i32,
    pub row_span: i32,
    pub col_span: i32,
    pub alignment: Alignment,
}

/// Recorded grid layout mirroring `QGridLayout` placement calls.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct GridLayoutModel {
    pub placements: Vec<GridPlacement>,
    pub column_min_widths: HashMap<i32, i32>,
}

impl GridLayoutModel {
    pub fn add_widget(&mut self, widget_id: impl Into<String>, row: i32, column: i32) {
        self.placements.push(GridPlacement {
            widget_id: widget_id.into(),
            row,
            column,
            row_span: 1,
            col_span: 1,
            alignment: Alignment::Default,
        });
    }

    pub fn add_widget_aligned(
        &mut self,
        widget_id: impl Into<String>,
        row: i32,
        column: i32,
        alignment: Alignment,
    ) {
        self.placements.push(GridPlacement {
            widget_id: widget_id.into(),
            row,
            column,
            row_span: 1,
            col_span: 1,
            alignment,
        });
    }

    pub fn add_widget_span(
        &mut self,
        widget_id: impl Into<String>,
        row: i32,
        column: i32,
        row_span: i32,
        col_span: i32,
    ) {
        self.placements.push(GridPlacement {
            widget_id: widget_id.into(),
            row,
            column,
            row_span,
            col_span,
            alignment: Alignment::Default,
        });
    }

    pub fn set_column_minimum_width(&mut self, column: i32, min_width: i32) {
        self.column_min_widths.insert(column, min_width);
    }
}

/// Recorded box layout mirroring `QBoxLayout` `insertWidget` / `insertLayout`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct BoxLayoutModel {
    pub entries: Vec<String>,
}

impl BoxLayoutModel {
    pub fn insert_widget(&mut self, index: usize, widget_id: impl Into<String>) {
        let idx = index.min(self.entries.len());
        self.entries.insert(idx, widget_id.into());
    }
}

/// Interface preview style (`InterfacePreviewWidget::enum_style`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InterfaceStyle {
    #[default]
    Complete,
    Minimal,
    Skins,
}

/// Pure-Rust model of `InterfacePreviewWidget`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InterfacePreviewWidget {
    pub width: i32,
    pub height: i32,
    pub style: InterfaceStyle,
    pub pixmap_resource: String,
    pub update_count: u64,
}

impl Default for InterfacePreviewWidget {
    fn default() -> Self {
        Self::new()
    }
}

impl InterfacePreviewWidget {
    pub fn new() -> Self {
        let mut w = Self {
            width: INTERFACE_PREVIEW_WIDTH,
            height: INTERFACE_PREVIEW_HEIGHT,
            style: InterfaceStyle::Complete,
            pixmap_resource: String::new(),
            update_count: 0,
        };
        w.set_preview(InterfaceStyle::Complete);
        w.update_count = 0;
        w
    }

    pub fn set_normal_preview(&mut self, minimal: bool) {
        self.set_preview(if minimal {
            InterfaceStyle::Minimal
        } else {
            InterfaceStyle::Complete
        });
    }

    pub fn set_preview(&mut self, style: InterfaceStyle) {
        self.style = style;
        self.pixmap_resource = match style {
            InterfaceStyle::Complete => ":/prefsmenu/sample_complete.png".to_string(),
            InterfaceStyle::Minimal => ":/prefsmenu/sample_minimal.png".to_string(),
            InterfaceStyle::Skins => ":/prefsmenu/sample_skins.png".to_string(),
        };
        self.update_count = self.update_count.saturating_add(1);
    }
}

/// Combo box item storing display text and typed payload.
#[derive(Debug, Clone, PartialEq)]
pub struct ComboItem {
    pub text: String,
    pub data: VlcValue,
}

/// Checkable module entry (`struct checkBoxListItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CheckBoxListItem {
    pub label: String,
    pub tooltip: Option<String>,
    pub module_name: String,
    pub checked: bool,
    pub visible: bool,
}

/// String input widget (`StringConfigControl` and `PasswordConfigControl`).
#[derive(Debug, Clone, PartialEq)]
pub struct StringConfigControl {
    pub item: ModuleConfigItem,
    pub label_text: String,
    pub label_tooltip: Option<String>,
    pub text: String,
    pub text_tooltip: Option<String>,
    pub echo_mode: EchoMode,
    pub visible: bool,
}

impl StringConfigControl {
    pub fn new(item: ModuleConfigItem, password: bool) -> Self {
        let label_text = item.text.clone().unwrap_or_default();
        let tip = item.longtext.as_deref().map(format_tooltip);
        let text = item.value_str().to_string();
        Self {
            item,
            label_text,
            label_tooltip: tip.clone(),
            text,
            text_tooltip: tip,
            echo_mode: if password {
                EchoMode::Password
            } else {
                EchoMode::Normal
            },
            visible: true,
        }
    }

    pub fn get_value(&self) -> &str {
        &self.text
    }

    pub fn set_value(&mut self, value: impl Into<String>) {
        self.text = value.into();
    }

    pub fn change_visibility(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn insert_into_grid(&self, layout: &mut GridLayoutModel, line: i32) {
        layout.add_widget(format!("{}:label", self.item.name), line, 0);
        layout.set_column_minimum_width(1, GRID_SPACER_MIN_WIDTH);
        layout.add_widget_aligned(
            format!("{}:text", self.item.name),
            line,
            LAST_COLUMN,
            Alignment::Right,
        );
    }

    pub fn insert_into_box(&self, layout: &mut BoxLayoutModel, index: usize) {
        layout.insert_widget(index, format!("{}:label", self.item.name));
        layout.insert_widget(index + 1, format!("{}:text", self.item.name));
    }

    pub fn do_apply(&self, backend: &mut dyn ConfigBackend) -> VlcResult<()> {
        backend.put_psz(&self.item.name, self.get_value())
    }

    pub fn store_value(&mut self) {
        self.item.value = VlcValue::String(self.text.clone());
    }
}

/// File or directory selector control (`FileConfigControl` / `DirectoryConfigControl`).
#[derive(Debug, Clone, PartialEq)]
pub struct FileConfigControl {
    pub item: ModuleConfigItem,
    pub label_text: String,
    pub label_tooltip: Option<String>,
    pub text: String,
    pub text_tooltip: Option<String>,
    pub browse_label: String,
    pub is_directory: bool,
    pub visible: bool,
}

impl FileConfigControl {
    pub fn new(item: ModuleConfigItem, is_directory: bool) -> Self {
        let label_text = item.text.clone().unwrap_or_default();
        let tip = item.longtext.as_deref().map(format_tooltip);
        let text = item.value_str().to_string();
        Self {
            item,
            label_text,
            label_tooltip: tip.clone(),
            text,
            text_tooltip: tip,
            browse_label: "Browse...".to_string(),
            is_directory,
            visible: true,
        }
    }

    /// Mirrors `FileConfigControl::updateField()` and `DirectoryConfigControl::updateField()`.
    pub fn update_field(&mut self, selected: Option<&str>) {
        if let Some(path) = selected {
            if self.is_directory {
                self.text = to_native_sep_no_slash(path);
            } else {
                self.text = to_native_separators(path);
            }
        }
    }

    /// Computes initial directory passed to `QFileDialog::getExistingDirectory` for directories,
    /// or `getSaveFileName` / `getOpenFileName` for files.
    pub fn initial_dialog_dir<'a>(&'a self, backend: &'a dyn ConfigBackend) -> &'a str {
        if self.is_directory && !self.text.is_empty() {
            &self.text
        } else {
            backend.home_dir()
        }
    }

    pub fn is_save_file(&self) -> bool {
        self.item.item_type == ConfigItemType::SaveFile
    }

    pub fn get_value(&self) -> &str {
        &self.text
    }

    pub fn change_visibility(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn insert_into_grid(&self, layout: &mut GridLayoutModel, line: i32) {
        layout.add_widget(format!("{}:label", self.item.name), line, 0);
        layout.set_column_minimum_width(1, GRID_SPACER_MIN_WIDTH);
        layout.add_widget(format!("{}:text+browse", self.item.name), line, LAST_COLUMN);
    }

    pub fn insert_into_box(&self, layout: &mut BoxLayoutModel, index: usize) {
        layout.insert_widget(index, format!("{}:label", self.item.name));
        layout.insert_widget(index + 1, format!("{}:text+browse", self.item.name));
    }

    pub fn do_apply(&self, backend: &mut dyn ConfigBackend) -> VlcResult<()> {
        backend.put_psz(&self.item.name, self.get_value())
    }

    pub fn store_value(&mut self) {
        self.item.value = VlcValue::String(self.text.clone());
    }
}

/// Font family selector control (`FontConfigControl`).
#[derive(Debug, Clone, PartialEq)]
pub struct FontConfigControl {
    pub item: ModuleConfigItem,
    pub label_text: String,
    pub label_tooltip: Option<String>,
    pub font_family: String,
    pub visible: bool,
}

impl FontConfigControl {
    pub fn new(item: ModuleConfigItem) -> Self {
        let label_text = item.text.clone().unwrap_or_default();
        let label_tooltip = item.longtext.as_deref().map(format_tooltip);
        let font_family = item.value_str().to_string();
        Self {
            item,
            label_text,
            label_tooltip,
            font_family,
            visible: true,
        }
    }

    pub fn get_value(&self) -> &str {
        &self.font_family
    }

    pub fn change_visibility(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn insert_into_grid(&self, layout: &mut GridLayoutModel, line: i32) {
        layout.add_widget(format!("{}:label", self.item.name), line, 0);
        layout.add_widget_span(format!("{}:font", self.item.name), line, 1, 1, -1);
    }

    pub fn insert_into_box(&self, layout: &mut BoxLayoutModel, index: usize) {
        layout.insert_widget(index, format!("{}:label", self.item.name));
        layout.insert_widget(index + 1, format!("{}:font", self.item.name));
    }

    pub fn do_apply(&self, backend: &mut dyn ConfigBackend) -> VlcResult<()> {
        backend.put_psz(&self.item.name, self.get_value())
    }

    pub fn store_value(&mut self) {
        self.item.value = VlcValue::String(self.font_family.clone());
    }
}

/// String choice list combo box control (`StringListConfigControl`).
#[derive(Debug, Clone, PartialEq)]
pub struct StringListConfigControl {
    pub item: ModuleConfigItem,
    pub label_text: String,
    pub label_tooltip: Option<String>,
    pub combo_tooltip: Option<String>,
    pub combo_items: Vec<ComboItem>,
    pub current_index: Option<usize>,
    pub changed_count: u64,
    pub visible: bool,
}

impl StringListConfigControl {
    pub fn new(item: ModuleConfigItem, backend: &dyn ConfigBackend) -> Self {
        let label_text = item.text.clone().unwrap_or_default();
        let mut ctrl = Self {
            item,
            label_text,
            label_tooltip: None,
            combo_tooltip: None,
            combo_items: Vec::new(),
            current_index: None,
            changed_count: 0,
            visible: true,
        };
        ctrl.finish(backend);
        ctrl
    }

    fn finish(&mut self, backend: &dyn ConfigBackend) {
        let Some(module_cfg) = backend.find_config(&self.item.name).cloned() else {
            return;
        };
        let choices = backend.get_psz_choices(&self.item.name);
        let current = self.item.value_str();
        for ch in choices {
            self.combo_items.push(ComboItem {
                text: ch.text,
                data: VlcValue::String(ch.value.clone()),
            });
            if current == ch.value {
                self.current_index = Some(self.combo_items.len() - 1);
            }
        }
        if let Some(longtext) = module_cfg.longtext.as_deref() {
            let tip = format_tooltip(longtext);
            self.combo_tooltip = Some(tip.clone());
            self.label_tooltip = Some(tip);
        }
    }

    pub fn set_current_index(&mut self, index: usize) {
        if index < self.combo_items.len() {
            self.current_index = Some(index);
            self.changed_count = self.changed_count.saturating_add(1);
        }
    }

    pub fn get_value(&self) -> &str {
        self.current_index
            .and_then(|idx| self.combo_items.get(idx))
            .and_then(|item| match &item.data {
                VlcValue::String(s) => Some(s.as_str()),
                _ => None,
            })
            .unwrap_or("")
    }

    pub fn change_visibility(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn insert_into_grid(&self, layout: &mut GridLayoutModel, line: i32) {
        layout.add_widget(format!("{}:label", self.item.name), line, 0);
        layout.add_widget_aligned(
            format!("{}:combo", self.item.name),
            line,
            LAST_COLUMN,
            Alignment::Right,
        );
    }

    pub fn insert_into_box(&self, layout: &mut BoxLayoutModel, index: usize) {
        layout.insert_widget(index, format!("{}:label", self.item.name));
        layout.insert_widget(index + 1, format!("{}:combo", self.item.name));
    }

    pub fn do_apply(&self, backend: &mut dyn ConfigBackend) -> VlcResult<()> {
        backend.put_psz(&self.item.name, self.get_value())
    }

    pub fn store_value(&mut self) {
        self.item.value = VlcValue::String(self.get_value().to_string());
    }
}

/// Populates a standalone combo-box model from a VLC config option
/// (mirroring `setfillVLCConfigCombo(const char *configname, QComboBox *combo)`).
pub fn fill_vlc_config_combo(
    config_name: &str,
    backend: &dyn ConfigBackend,
) -> Option<(Vec<ComboItem>, Option<usize>, Option<String>)> {
    let cfg = backend.find_config(config_name)?;
    let mut items = Vec::new();
    let mut current_index = None;

    if cfg.item_type.is_string_family() {
        let choices = backend.get_psz_choices(config_name);
        let cur = cfg.value_str();
        for (i, ch) in choices.into_iter().enumerate() {
            if !cur.is_empty() && cur == ch.value {
                current_index = Some(i);
            }
            items.push(ComboItem {
                text: ch.text,
                data: VlcValue::String(ch.value),
            });
        }
    } else {
        let choices = backend.get_int_choices(config_name);
        let cur = cfg.value_int();
        for (i, ch) in choices.into_iter().enumerate() {
            if cur == ch.value {
                current_index = Some(i);
            }
            items.push(ComboItem {
                text: ch.text,
                data: VlcValue::Int(ch.value),
            });
        }
    }

    let tooltip = cfg.longtext.clone();
    Some((items, current_index, tooltip))
}

/// Single-module selector combo control (`ModuleConfigControl`).
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleConfigControl {
    pub item: ModuleConfigItem,
    pub label_text: String,
    pub label_tooltip: Option<String>,
    pub combo_tooltip: Option<String>,
    pub combo_items: Vec<ComboItem>,
    pub current_index: usize,
    pub visible: bool,
}

impl ModuleConfigControl {
    pub fn new(item: ModuleConfigItem, backend: &dyn ConfigBackend) -> Self {
        let label_text = item.text.clone().unwrap_or_default();
        let mut ctrl = Self {
            item,
            label_text,
            label_tooltip: None,
            combo_tooltip: None,
            combo_items: Vec::new(),
            current_index: 0,
            visible: true,
        };
        ctrl.finish(backend);
        ctrl
    }

    fn finish(&mut self, backend: &dyn ConfigBackend) {
        self.combo_items.push(ComboItem {
            text: "Default".to_string(),
            data: VlcValue::Void,
        });
        let cur = self.item.value_str();
        for module in backend.list_modules() {
            if module.object_name == "core" {
                continue;
            }
            for cfg in &module.configs {
                if cfg.item_type == ConfigItemType::Subcategory
                    && cfg.value_int() == self.item.min_int
                {
                    self.combo_items.push(ComboItem {
                        text: module.long_name.clone(),
                        data: VlcValue::String(module.object_name.clone()),
                    });
                    if !cur.is_empty() && cur == module.object_name {
                        self.current_index = self.combo_items.len() - 1;
                    }
                    break;
                }
            }
        }

        if let Some(longtext) = self.item.longtext.as_deref() {
            let tip = format_tooltip(longtext);
            self.combo_tooltip = Some(tip.clone());
            self.label_tooltip = Some(tip);
        }
    }

    pub fn get_value(&self) -> &str {
        self.combo_items
            .get(self.current_index)
            .and_then(|c| match &c.data {
                VlcValue::String(s) => Some(s.as_str()),
                _ => None,
            })
            .unwrap_or("")
    }

    pub fn change_visibility(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn insert_into_grid(&self, layout: &mut GridLayoutModel, line: i32) {
        layout.add_widget(format!("{}:label", self.item.name), line, 0);
        layout.add_widget(format!("{}:combo", self.item.name), line, LAST_COLUMN);
    }

    pub fn insert_into_box(&self, layout: &mut BoxLayoutModel, index: usize) {
        layout.insert_widget(index, format!("{}:label", self.item.name));
        layout.insert_widget(index + 1, format!("{}:combo", self.item.name));
    }

    pub fn do_apply(&self, backend: &mut dyn ConfigBackend) -> VlcResult<()> {
        backend.put_psz(&self.item.name, self.get_value())
    }

    pub fn store_value(&mut self) {
        self.item.value = VlcValue::String(self.get_value().to_string());
    }
}

/// Multi-module checkbox list control (`ModuleListConfigControl`).
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleListConfigControl {
    pub item: ModuleConfigItem,
    pub group_title: Option<String>,
    pub modules: Vec<CheckBoxListItem>,
    pub text: String,
    pub text_tooltip: Option<String>,
    pub visible: bool,
}

impl ModuleListConfigControl {
    pub fn new(
        item: ModuleConfigItem,
        backend: &dyn ConfigBackend,
        by_category: bool,
        is_windows: bool,
    ) -> Self {
        let group_title = item.text.clone();
        let text_tooltip = item.longtext.as_deref().map(format_tooltip);
        let mut ctrl = Self {
            item,
            group_title: group_title.clone(),
            modules: Vec::new(),
            text: String::new(),
            text_tooltip,
            visible: true,
        };
        if group_title.is_some() {
            ctrl.finish(backend, by_category, is_windows);
            ctrl.on_update();
        }
        ctrl
    }

    fn push_checkbox(&mut self, label: &str, help: Option<&str>, module_name: &str) {
        let checked = self.item.value_str().contains(module_name);
        let tooltip = help.filter(|h| !h.is_empty()).map(format_tooltip);
        self.modules.push(CheckBoxListItem {
            label: label.to_string(),
            tooltip,
            module_name: module_name.to_string(),
            checked,
            visible: true,
        });
    }

    fn finish(&mut self, backend: &dyn ConfigBackend, by_category: bool, is_windows: bool) {
        for module in backend.list_modules() {
            if by_category {
                if module.object_name == "core" {
                    continue;
                }
                for cfg in &module.configs {
                    if cfg.item_type == ConfigItemType::Subcategory
                        && cfg.value_int() == self.item.min_int
                    {
                        self.push_checkbox(
                            &module.long_name,
                            module.help.as_deref(),
                            &module.object_name,
                        );
                    }
                    if cfg.item_type == ConfigItemType::Subcategory
                        && module.object_name == "lua"
                        && self.item.name == "extraintf"
                        && cfg.value_int() == self.item.min_int
                    {
                        self.push_checkbox("Web", Some("Lua HTTP"), "http");
                        self.push_checkbox("Telnet", Some("Lua Telnet"), "telnet");
                        if !is_windows {
                            self.push_checkbox("Console", Some("Lua CLI"), "cli");
                        }
                    }
                }
            } else if let Some(req_type) = self.item.module_type.as_deref() {
                if module.provides(req_type) {
                    self.push_checkbox(
                        &module.long_name,
                        module.help.as_deref(),
                        &module.object_name,
                    );
                }
            }
        }
    }

    /// Rebuilds the colon-delimited module list string from checked checkboxes (`onUpdate`).
    pub fn on_update(&mut self) {
        self.text.clear();
        let mut first = true;
        for cb in &self.modules {
            if cb.checked {
                if first {
                    self.text.push_str(&cb.module_name);
                    first = false;
                } else {
                    self.text.push(':');
                    self.text.push_str(&cb.module_name);
                }
            }
        }
    }

    pub fn set_module_checked(&mut self, module_name: &str, checked: bool) {
        for cb in &mut self.modules {
            if cb.module_name == module_name {
                cb.checked = checked;
            }
        }
        self.on_update();
    }

    pub fn get_value(&self) -> &str {
        &self.text
    }

    pub fn change_visibility(&mut self, visible: bool) {
        for cb in &mut self.modules {
            cb.visible = visible;
        }
        self.visible = visible;
    }

    pub fn insert_into_grid(&self, layout: &mut GridLayoutModel, line: i32) {
        layout.add_widget_span(format!("{}:groupBox", self.item.name), line, 0, 1, -1);
    }

    pub fn insert_into_box(&self, layout: &mut BoxLayoutModel, index: usize) {
        layout.insert_widget(index, format!("{}:groupBox", self.item.name));
    }

    pub fn do_apply(&self, backend: &mut dyn ConfigBackend) -> VlcResult<()> {
        backend.put_psz(&self.item.name, self.get_value())
    }

    pub fn store_value(&mut self) {
        self.item.value = VlcValue::String(self.text.clone());
    }
}

/// Integer spin-box control (`IntegerConfigControl` and `IntegerRangeConfigControl`).
#[derive(Debug, Clone, PartialEq)]
pub struct IntegerConfigControl {
    pub item: ModuleConfigItem,
    pub label_text: String,
    pub label_tooltip: Option<String>,
    pub spin_tooltip: Option<String>,
    pub minimum: i32,
    pub maximum: i32,
    pub value: i32,
    pub visible: bool,
}

impl IntegerConfigControl {
    pub fn new(item: ModuleConfigItem, ranged: bool) -> Self {
        let label_text = item.text.clone().unwrap_or_default();
        let tip = item.longtext.as_deref().map(format_tooltip);
        let (minimum, maximum) = if ranged {
            (
                item.min_int.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
                item.max_int.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
            )
        } else {
            (INT_CONTROL_MIN, INT_CONTROL_MAX)
        };
        let raw_val = item.value_int().clamp(i64::from(minimum), i64::from(maximum)) as i32;
        Self {
            item,
            label_text,
            label_tooltip: tip.clone(),
            spin_tooltip: tip,
            minimum,
            maximum,
            value: raw_val,
            visible: true,
        }
    }

    pub fn set_value(&mut self, value: i32) {
        self.value = value.clamp(self.minimum, self.maximum);
    }

    pub fn get_value(&self) -> i32 {
        self.value
    }

    pub fn change_visibility(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn insert_into_grid(&self, layout: &mut GridLayoutModel, line: i32) {
        layout.add_widget(format!("{}:label", self.item.name), line, 0);
        layout.add_widget_aligned(
            format!("{}:spin", self.item.name),
            line,
            LAST_COLUMN,
            Alignment::Right,
        );
    }

    pub fn insert_into_box(&self, layout: &mut BoxLayoutModel, index: usize) {
        layout.insert_widget(index, format!("{}:label", self.item.name));
        layout.insert_widget(index + 1, format!("{}:spin", self.item.name));
    }

    pub fn do_apply(&self, backend: &mut dyn ConfigBackend) -> VlcResult<()> {
        backend.put_int(&self.item.name, i64::from(self.get_value()))
    }

    pub fn store_value(&mut self) {
        self.item.value = VlcValue::Int(i64::from(self.get_value()));
    }
}

/// Integer slider control (`IntegerRangeSliderConfigControl`).
#[derive(Debug, Clone, PartialEq)]
pub struct IntegerRangeSliderConfigControl {
    pub item: ModuleConfigItem,
    pub label_text: String,
    pub label_tooltip: Option<String>,
    pub slider_tooltip: Option<String>,
    pub minimum: i32,
    pub maximum: i32,
    pub value: i32,
    pub visible: bool,
}

impl IntegerRangeSliderConfigControl {
    pub fn new(item: ModuleConfigItem) -> Self {
        let label_text = item.text.clone().unwrap_or_default();
        let tip = item.longtext.as_deref().map(format_tooltip);
        let minimum = item.min_int.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        let maximum = item.max_int.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        let value = item.value_int().clamp(i64::from(minimum), i64::from(maximum)) as i32;
        Self {
            item,
            label_text,
            label_tooltip: tip.clone(),
            slider_tooltip: tip,
            minimum,
            maximum,
            value,
            visible: true,
        }
    }

    pub fn set_value(&mut self, value: i32) {
        self.value = value.clamp(self.minimum, self.maximum);
    }

    pub fn get_value(&self) -> i32 {
        self.value
    }

    pub fn change_visibility(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn do_apply(&self, backend: &mut dyn ConfigBackend) -> VlcResult<()> {
        backend.put_int(&self.item.name, i64::from(self.get_value()))
    }

    pub fn store_value(&mut self) {
        self.item.value = VlcValue::Int(i64::from(self.get_value()));
    }
}

/// Integer choice combo box control (`IntegerListConfigControl`).
#[derive(Debug, Clone, PartialEq)]
pub struct IntegerListConfigControl {
    pub item: ModuleConfigItem,
    pub label_text: String,
    pub label_tooltip: Option<String>,
    pub combo_tooltip: Option<String>,
    pub combo_items: Vec<ComboItem>,
    pub current_index: Option<usize>,
    pub visible: bool,
}

impl IntegerListConfigControl {
    pub fn new(item: ModuleConfigItem, backend: &dyn ConfigBackend) -> Self {
        let label_text = item.text.clone().unwrap_or_default();
        let mut ctrl = Self {
            item,
            label_text,
            label_tooltip: None,
            combo_tooltip: None,
            combo_items: Vec::new(),
            current_index: None,
            visible: true,
        };
        ctrl.finish(backend);
        ctrl
    }

    fn finish(&mut self, backend: &dyn ConfigBackend) {
        let Some(module_cfg) = backend.find_config(&self.item.name).cloned() else {
            return;
        };
        let choices = backend.get_int_choices(&self.item.name);
        let cur = module_cfg.value_int();
        for ch in choices {
            self.combo_items.push(ComboItem {
                text: ch.text,
                data: VlcValue::Int(ch.value),
            });
            if cur == ch.value {
                self.current_index = Some(self.combo_items.len() - 1);
            }
        }
        if let Some(longtext) = self.item.longtext.as_deref() {
            let tip = format_tooltip(longtext);
            self.combo_tooltip = Some(tip.clone());
            self.label_tooltip = Some(tip);
        }
    }

    pub fn get_value(&self) -> i32 {
        self.current_index
            .and_then(|idx| self.combo_items.get(idx))
            .and_then(|item| match item.data {
                VlcValue::Int(v) => Some(v as i32),
                _ => None,
            })
            .unwrap_or(0)
    }

    pub fn change_visibility(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn insert_into_grid(&self, layout: &mut GridLayoutModel, line: i32) {
        layout.add_widget(format!("{}:label", self.item.name), line, 0);
        layout.add_widget_aligned(
            format!("{}:combo", self.item.name),
            line,
            LAST_COLUMN,
            Alignment::Right,
        );
    }

    pub fn insert_into_box(&self, layout: &mut BoxLayoutModel, index: usize) {
        layout.insert_widget(index, format!("{}:label", self.item.name));
        layout.insert_widget(index + 1, format!("{}:combo", self.item.name));
    }

    pub fn do_apply(&self, backend: &mut dyn ConfigBackend) -> VlcResult<()> {
        backend.put_int(&self.item.name, i64::from(self.get_value()))
    }

    pub fn store_value(&mut self) {
        self.item.value = VlcValue::Int(i64::from(self.get_value()));
    }
}

/// Boolean checkbox control (`BoolConfigControl`).
#[derive(Debug, Clone, PartialEq)]
pub struct BoolConfigControl {
    pub item: ModuleConfigItem,
    pub label_text: String,
    pub tooltip: Option<String>,
    pub checked: bool,
    pub visible: bool,
}

impl BoolConfigControl {
    pub fn new(item: ModuleConfigItem) -> Self {
        let label_text = item.text.clone().unwrap_or_default();
        let tooltip = item.longtext.as_deref().map(format_tooltip);
        let checked = match item.value {
            VlcValue::Bool(b) => b,
            VlcValue::Int(i) => i != 0,
            _ => false,
        };
        Self {
            item,
            label_text,
            tooltip,
            checked,
            visible: true,
        }
    }

    pub fn get_value(&self) -> i32 {
        i32::from(self.checked)
    }

    pub fn change_visibility(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn insert_into_grid(&self, layout: &mut GridLayoutModel, line: i32) {
        layout.add_widget_span(format!("{}:checkbox", self.item.name), line, 0, 1, -1);
    }

    pub fn insert_into_box(&self, layout: &mut BoxLayoutModel, index: usize) {
        layout.insert_widget(index, format!("{}:checkbox", self.item.name));
    }

    pub fn do_apply(&self, backend: &mut dyn ConfigBackend) -> VlcResult<()> {
        backend.put_int(&self.item.name, i64::from(self.get_value()))
    }

    pub fn store_value(&mut self) {
        self.item.value = VlcValue::Int(i64::from(self.get_value()));
    }
}

/// RGB color picker control (`ColorConfigControl`).
#[derive(Debug, Clone, PartialEq)]
pub struct ColorConfigControl {
    pub item: ModuleConfigItem,
    pub label_text: String,
    pub label_tooltip: Option<String>,
    pub button_tooltip: Option<String>,
    pub preview_width: i32,
    pub preview_height: i32,
    pub button_min_width: i32,
    pub color: i32,
    pub visible: bool,
}

impl ColorConfigControl {
    pub fn new(item: ModuleConfigItem) -> Self {
        let label_text = item.text.clone().unwrap_or_default();
        let tip = item.longtext.as_deref().map(format_tooltip);
        let color = item.value_int() as i32;
        Self {
            item,
            label_text,
            label_tooltip: tip.clone(),
            button_tooltip: tip,
            preview_width: COLOR_PREVIEW_WIDTH,
            preview_height: COLOR_PREVIEW_HEIGHT,
            button_min_width: COLOR_BUTTON_MIN_WIDTH,
            color,
            visible: true,
        }
    }

    /// Packs RGB components identically to `ColorConfigControl::selectColor()`:
    /// `(red << 16) + (green << 8) + blue`.
    pub fn select_color(&mut self, r: u8, g: u8, b: u8) {
        self.color = (i32::from(r) << 16) + (i32::from(g) << 8) + i32::from(b);
    }

    pub fn rgb_components(&self) -> (u8, u8, u8) {
        let r = ((self.color >> 16) & 0xFF) as u8;
        let g = ((self.color >> 8) & 0xFF) as u8;
        let b = (self.color & 0xFF) as u8;
        (r, g, b)
    }

    pub fn get_value(&self) -> i32 {
        self.color
    }

    pub fn change_visibility(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn insert_into_grid(&self, layout: &mut GridLayoutModel, line: i32) {
        layout.add_widget(format!("{}:label", self.item.name), line, 0);
        layout.add_widget_aligned(
            format!("{}:colorButton", self.item.name),
            line,
            LAST_COLUMN,
            Alignment::Right,
        );
    }

    pub fn insert_into_box(&self, layout: &mut BoxLayoutModel, index: usize) {
        layout.insert_widget(index, format!("{}:label", self.item.name));
        layout.insert_widget(index + 1, format!("{}:colorButton", self.item.name));
    }

    pub fn do_apply(&self, backend: &mut dyn ConfigBackend) -> VlcResult<()> {
        backend.put_int(&self.item.name, i64::from(self.get_value()))
    }

    pub fn store_value(&mut self) {
        self.item.value = VlcValue::Int(i64::from(self.get_value()));
    }
}

/// Floating-point spin-box control (`FloatConfigControl` and `FloatRangeConfigControl`).
#[derive(Debug, Clone, PartialEq)]
pub struct FloatConfigControl {
    pub item: ModuleConfigItem,
    pub label_text: String,
    pub label_tooltip: Option<String>,
    pub spin_tooltip: Option<String>,
    pub minimum: f64,
    pub maximum: f64,
    pub single_step: f64,
    pub value: f64,
    pub visible: bool,
}

impl FloatConfigControl {
    pub fn new(item: ModuleConfigItem, ranged: bool) -> Self {
        let label_text = item.text.clone().unwrap_or_default();
        let tip = item.longtext.as_deref().map(format_tooltip);
        let (minimum, maximum) = if ranged {
            (f64::from(item.min_float), f64::from(item.max_float))
        } else {
            (FLOAT_CONTROL_MIN, FLOAT_CONTROL_MAX)
        };
        let value = f64::from(item.value_float()).clamp(minimum, maximum);
        Self {
            item,
            label_text,
            label_tooltip: tip.clone(),
            spin_tooltip: tip,
            minimum,
            maximum,
            single_step: FLOAT_CONTROL_STEP,
            value,
            visible: true,
        }
    }

    pub fn set_value(&mut self, value: f64) {
        self.value = value.clamp(self.minimum, self.maximum);
    }

    pub fn get_value(&self) -> f32 {
        self.value as f32
    }

    pub fn change_visibility(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn insert_into_grid(&self, layout: &mut GridLayoutModel, line: i32) {
        layout.add_widget(format!("{}:label", self.item.name), line, 0);
        layout.add_widget_aligned(
            format!("{}:spin", self.item.name),
            line,
            LAST_COLUMN,
            Alignment::Right,
        );
    }

    pub fn insert_into_box(&self, layout: &mut BoxLayoutModel, index: usize) {
        layout.insert_widget(index, format!("{}:label", self.item.name));
        layout.insert_widget(index + 1, format!("{}:spin", self.item.name));
    }

    pub fn do_apply(&self, backend: &mut dyn ConfigBackend) -> VlcResult<()> {
        backend.put_float(&self.item.name, self.get_value())
    }

    pub fn store_value(&mut self) {
        self.item.value = VlcValue::Float(self.get_value());
    }
}

/// Column indices in `KeySelectorControl` (`enum ColumnIndex`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum KeyColumn {
    #[default]
    ActionCol = 0,
    HotkeyCol = 1,
    GlobalHotkeyCol = 2,
    AnyCol = 3,
}

/// Key binding attributes for either application or global hotkeys (`struct KeyItemAttr`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct KeyItemAttr {
    pub config_name: Option<String>,
    pub default_keys: String,
    pub keys: String,
    pub matches_default: bool,
}

/// Single row in the hotkey table (`class KeyTableItem`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct KeyTableItem {
    pub action_text: String,
    pub action_tooltip: Option<String>,
    pub hotkey_text: String,
    pub hotkey_tooltip: String,
    pub global_text: String,
    pub global_tooltip: String,
    pub action_weight: FontWeight,
    pub hotkey_weight: FontWeight,
    pub global_weight: FontWeight,
    pub hidden: bool,
    pub normal: KeyItemAttr,
    pub global: KeyItemAttr,
}

impl KeyTableItem {
    pub fn get_keys(&self, column: KeyColumn) -> &str {
        if column == KeyColumn::GlobalHotkeyCol {
            &self.global.keys
        } else {
            &self.normal.keys
        }
    }

    pub fn get_default_keys(&self, column: KeyColumn) -> &str {
        if column == KeyColumn::GlobalHotkeyCol {
            &self.global.default_keys
        } else {
            &self.normal.default_keys
        }
    }

    pub fn set_keys(&mut self, keys: &str, column: KeyColumn) {
        let matches_default = if column == KeyColumn::GlobalHotkeyCol {
            self.global.keys = keys.to_string();
            self.global.matches_default = keys == self.global.default_keys;
            self.global.matches_default
        } else {
            self.normal.keys = keys.to_string();
            self.normal.matches_default = keys == self.normal.default_keys;
            self.normal.matches_default
        };

        let display = keys.replace('\t', ", ");
        let weight = if matches_default {
            FontWeight::Normal
        } else {
            FontWeight::Bold
        };
        if column == KeyColumn::GlobalHotkeyCol {
            self.global_text = display;
            self.global_weight = weight;
        } else {
            self.hotkey_text = display;
            self.hotkey_weight = weight;
        }

        let all_default = self.normal.matches_default && self.global.matches_default;
        self.action_weight = if all_default {
            FontWeight::Normal
        } else {
            FontWeight::Bold
        };
    }

    pub fn contains_key(&self, key: &str, column: KeyColumn) -> bool {
        self.get_keys(column).split('\t').any(|k| k == key)
    }

    pub fn remove_key(&mut self, key: &str, column: KeyColumn) {
        let mut parts: Vec<&str> = self.get_keys(column).split('\t').collect();
        let before = parts.len();
        parts.retain(|&k| k != key);
        if parts.len() != before {
            let joined = parts.join("\t");
            self.set_keys(&joined, column);
        }
    }

    pub fn column_text(&self, column: KeyColumn) -> &str {
        match column {
            KeyColumn::ActionCol => &self.action_text,
            KeyColumn::HotkeyCol => &self.hotkey_text,
            KeyColumn::GlobalHotkeyCol => &self.global_text,
            KeyColumn::AnyCol => "",
        }
    }
}

/// Logical key press symbols handled by `KeySelectorControl::eventFilter` and `KeyInputDialog`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum UiKey {
    Escape,
    Return,
    Enter,
    Delete,
    Tab,
    Shift,
    Control,
    Meta,
    Alt,
    AltGr,
    Other,
}

/// Action availability computed by `KeySelectorControl::tableContextMenuEvent`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct KeyContextMenuState {
    pub modify_enabled: bool,
    pub copy_visible: bool,
    pub copy_enabled: bool,
    pub unset_enabled: bool,
    pub reset_enabled: bool,
    pub reset_all_label: &'static str,
}

/// Dialog outcome mirroring `QDialog::DialogCode` + `KeyInputDialog::unsetAction` (`done(2)`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum KeyDialogResult {
    Pending,
    Accepted,
    Rejected,
    Unset,
}

/// Pure-Rust state machine for `KeyInputDialog`.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyInputDialogState {
    pub column: KeyColumn,
    pub target_index: usize,
    pub window_title: String,
    pub selected_text: String,
    pub warning_text: Option<String>,
    pub warning_visible: bool,
    pub ok_visible: bool,
    pub unset_visible: bool,
    pub conflicts: bool,
    pub vlckey: String,
    pub vlckey_tr: String,
    pub existing_keys: HashSet<String>,
    pub result: KeyDialogResult,
}

impl KeyInputDialogState {
    pub fn new(
        table: &[KeyTableItem],
        target_index: usize,
        column: KeyColumn,
        existing_keys: HashSet<String>,
    ) -> Self {
        let global = column == KeyColumn::GlobalHotkeyCol;
        let window_title = if global {
            "Global Hotkey change".to_string()
        } else {
            "Hotkey change".to_string()
        };
        let action = table
            .get(target_index)
            .map(|i| i.action_text.as_str())
            .unwrap_or("");
        Self {
            column,
            target_index,
            window_title,
            selected_text: format!("Press the new key or combination for <b>{action}</b>"),
            warning_text: None,
            warning_visible: false,
            ok_visible: false,
            unset_visible: true,
            conflicts: false,
            vlckey: String::new(),
            vlckey_tr: String::new(),
            existing_keys,
            result: KeyDialogResult::Pending,
        }
    }

    pub fn handle_key_press(
        &mut self,
        key: UiKey,
        vlckey: &str,
        vlckey_tr: &str,
        sequence: &str,
        table: &[KeyTableItem],
    ) {
        if matches!(
            key,
            UiKey::Tab | UiKey::Shift | UiKey::Control | UiKey::Meta | UiKey::Alt | UiKey::AltGr
        ) {
            return;
        }
        self.vlckey = vlckey.to_string();
        self.vlckey_tr = vlckey_tr.to_string();
        self.selected_text = format!("Key or combination: <b>{vlckey_tr}</b>");
        self.check_for_conflicts(sequence, table);
    }

    pub fn handle_wheel_key(&mut self, vlckey: &str, vlckey_tr: &str, table: &[KeyTableItem]) {
        self.vlckey = vlckey.to_string();
        self.vlckey_tr = vlckey_tr.to_string();
        self.selected_text = format!("Key: <b>{vlckey_tr}</b>");
        self.check_for_conflicts("", table);
    }

    pub fn check_for_conflicts(&mut self, sequence: &str, table: &[KeyTableItem]) {
        self.conflicts = false;
        if self.vlckey.is_empty() {
            self.result = KeyDialogResult::Accepted;
            return;
        }

        if let Some(conflict_idx) = KeySelectorControl::find_conflict(
            table,
            &self.vlckey,
            Some(self.target_index),
            self.column,
        ) {
            let action = &table[conflict_idx].action_text;
            self.warning_text = Some(format!(
                "Warning: this key or combination is already assigned to \"<b>{action}</b>\""
            ));
            self.warning_visible = true;
            self.ok_visible = true;
            self.unset_visible = false;
            self.conflicts = true;
            return;
        }

        if !sequence.is_empty() && self.existing_keys.contains(sequence) {
            self.warning_text = Some(format!(
                "Warning: <b>{sequence}</b> is already an application menu shortcut"
            ));
            self.warning_visible = true;
            self.ok_visible = true;
            self.unset_visible = false;
            self.conflicts = true;
        } else {
            self.result = KeyDialogResult::Accepted;
        }
    }

    pub fn accept(&mut self) {
        self.result = KeyDialogResult::Accepted;
    }

    pub fn reject(&mut self) {
        self.result = KeyDialogResult::Rejected;
    }

    pub fn unset_action(&mut self) {
        self.result = KeyDialogResult::Unset;
    }
}

/// Pure-Rust representation of `KeyConflictDialog`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct KeyConflictDialogState {
    pub window_title: String,
    pub warning_text: String,
}

impl KeyConflictDialogState {
    pub fn new(conflict_item: &KeyTableItem, column: KeyColumn) -> Self {
        let global = column == KeyColumn::GlobalHotkeyCol;
        Self {
            window_title: if global {
                "Global Hotkey assignment conflict".to_string()
            } else {
                "Hotkey assignment conflict".to_string()
            },
            warning_text: format!(
                "Warning: this key or combination is already assigned to \"<b>{}</b>\"",
                conflict_item.action_text
            ),
        }
    }
}

/// Hotkey table preference editor (`KeySelectorControl`).
#[derive(Debug, Clone, PartialEq)]
pub struct KeySelectorControl {
    pub label_text: String,
    pub search_text: String,
    pub search_column: KeyColumn,
    pub table: Vec<KeyTableItem>,
    pub existing_keys: HashSet<String>,
    pub current_row: Option<usize>,
    pub current_column: KeyColumn,
    pub clipboard: String,
    pub has_focus: bool,
    pub visible: bool,
}

impl KeySelectorControl {
    pub fn new(backend: &dyn ConfigBackend, existing_keys: HashSet<String>) -> Self {
        let mut ctrl = Self {
            label_text: "Action hotkey mappings.".to_string(),
            search_text: String::new(),
            search_column: KeyColumn::AnyCol,
            table: Vec::new(),
            existing_keys,
            current_row: None,
            current_column: KeyColumn::ActionCol,
            clipboard: String::new(),
            has_focus: true,
            visible: true,
        };
        ctrl.finish(backend);
        ctrl
    }

    fn finish(&mut self, backend: &dyn ConfigBackend) {
        let Some(main_mod) = backend.main_module() else {
            return;
        };

        let mut global_keys: Vec<&ModuleConfigItem> = Vec::new();
        for cfg in &main_mod.configs {
            if cfg.item_type != ConfigItemType::Key {
                continue;
            }
            if cfg.name.starts_with(GLOBAL_KEY_PREFIX) {
                global_keys.push(cfg);
                continue;
            }

            let mut row = KeyTableItem {
                action_text: cfg.text.clone().unwrap_or_default(),
                action_tooltip: cfg.longtext.clone(),
                hotkey_tooltip: "Double click to change.\nDelete key to remove.".to_string(),
                global_tooltip: "Double click to change.\nDelete key to remove.".to_string(),
                normal: KeyItemAttr {
                    config_name: Some(cfg.name.clone()),
                    default_keys: cfg.orig_str().to_string(),
                    keys: String::new(),
                    matches_default: true,
                },
                global: KeyItemAttr {
                    config_name: None,
                    default_keys: String::new(),
                    keys: String::new(),
                    matches_default: true,
                },
                ..KeyTableItem::default()
            };
            row.set_keys(cfg.value_str(), KeyColumn::HotkeyCol);
            self.table.push(row);
        }

        for gcfg in global_keys {
            let suffix = &gcfg.name[GLOBAL_KEY_PREFIX.len()..];
            for item in &mut self.table {
                if item.normal.config_name.as_deref() == Some(suffix) {
                    item.global.config_name = Some(gcfg.name.clone());
                    item.global.default_keys = gcfg.orig_str().to_string();
                    item.set_keys(gcfg.value_str(), KeyColumn::GlobalHotkeyCol);
                    break;
                }
            }
        }
    }

    pub fn filter(&mut self) {
        let needle = self.search_text.to_lowercase();
        let (start_col, col_count) = if self.search_column == KeyColumn::AnyCol {
            (0usize, KeyColumn::AnyCol as usize)
        } else {
            (self.search_column as usize, 1usize)
        };

        for item in &mut self.table {
            let mut found = false;
            for idx in start_col..(start_col + col_count) {
                let col = match idx {
                    0 => KeyColumn::ActionCol,
                    1 => KeyColumn::HotkeyCol,
                    _ => KeyColumn::GlobalHotkeyCol,
                };
                if item.column_text(col).to_lowercase().contains(&needle) {
                    found = true;
                    break;
                }
            }
            item.hidden = !found;
        }
    }

    pub fn find_conflict(
        table: &[KeyTableItem],
        key: &str,
        ignore_index: Option<usize>,
        column: KeyColumn,
    ) -> Option<usize> {
        if key.is_empty() {
            return None;
        }
        for (idx, item) in table.iter().enumerate() {
            if Some(idx) == ignore_index {
                continue;
            }
            if item.contains_key(key, column) {
                return Some(idx);
            }
        }
        None
    }

    pub fn unset(&mut self, index: Option<usize>, mut column: KeyColumn) {
        let Some(idx) = index.filter(|&i| i < self.table.len()) else {
            return;
        };
        if column == KeyColumn::ActionCol {
            column = KeyColumn::HotkeyCol;
        }
        self.table[idx].set_keys("", column);
    }

    pub fn reassign_key(&mut self, index: usize, key: &str, column: KeyColumn) {
        if index >= self.table.len() {
            return;
        }
        for (idx, item) in self.table.iter_mut().enumerate() {
            if idx != index {
                item.remove_key(key, column);
            }
        }
        self.table[index].set_keys(key, column);
    }

    /// Resets `index` to its default keys in `column`, returning `Some(conflict_index)`
    /// without mutating if a conflict exists and `force_on_conflict` is `false`.
    pub fn reset(
        &mut self,
        index: usize,
        column: KeyColumn,
        force_on_conflict: bool,
    ) -> Option<usize> {
        if index >= self.table.len() {
            return None;
        }
        let item_default = self.table[index].get_default_keys(column).to_string();
        if let Some(conflict) =
            Self::find_conflict(&self.table, &item_default, Some(index), column)
        {
            if force_on_conflict {
                self.reassign_key(index, &item_default, column);
                None
            } else {
                Some(conflict)
            }
        } else {
            self.table[index].set_keys(&item_default, column);
            None
        }
    }

    pub fn reset_all(&mut self, column: KeyColumn) {
        for item in &mut self.table {
            if column != KeyColumn::GlobalHotkeyCol {
                let d = item.get_default_keys(KeyColumn::HotkeyCol).to_string();
                item.set_keys(&d, KeyColumn::HotkeyCol);
            }
            if column != KeyColumn::HotkeyCol {
                let d = item.get_default_keys(KeyColumn::GlobalHotkeyCol).to_string();
                item.set_keys(&d, KeyColumn::GlobalHotkeyCol);
            }
        }
    }

    pub fn copy_value(&mut self, index: usize, column: KeyColumn) {
        if let Some(item) = self.table.get(index) {
            self.clipboard = item.get_keys(column).to_string();
        }
    }

    /// Applies the outcome of a `KeyInputDialogState` to `table`.
    pub fn apply_dialog_result(&mut self, dialog: &KeyInputDialogState) {
        let mut col = dialog.column;
        if col == KeyColumn::ActionCol {
            col = KeyColumn::HotkeyCol;
        }
        match dialog.result {
            KeyDialogResult::Accepted => {
                if dialog.conflicts {
                    self.reassign_key(dialog.target_index, &dialog.vlckey, col);
                } else if let Some(item) = self.table.get_mut(dialog.target_index) {
                    item.set_keys(&dialog.vlckey, col);
                }
            }
            KeyDialogResult::Unset => {
                self.unset(Some(dialog.target_index), col);
            }
            KeyDialogResult::Rejected | KeyDialogResult::Pending => {}
        }
    }

    pub fn context_menu_state(
        &self,
        index: usize,
        column: KeyColumn,
    ) -> Option<KeyContextMenuState> {
        let item = self.table.get(index)?;
        if item.hidden {
            return None;
        }
        let (empty, matches_default) = match column {
            KeyColumn::ActionCol => (
                item.normal.keys.is_empty() && item.global.keys.is_empty(),
                item.normal.matches_default && item.global.matches_default,
            ),
            KeyColumn::HotkeyCol => (item.normal.keys.is_empty(), item.normal.matches_default),
            KeyColumn::GlobalHotkeyCol => {
                (item.global.keys.is_empty(), item.global.matches_default)
            }
            KeyColumn::AnyCol => return None,
        };
        Some(KeyContextMenuState {
            modify_enabled: true,
            copy_visible: column != KeyColumn::ActionCol,
            copy_enabled: column != KeyColumn::ActionCol && !empty,
            unset_enabled: !empty,
            reset_enabled: !matches_default,
            reset_all_label: if column == KeyColumn::ActionCol {
                "Reset &all"
            } else {
                "Reset &all (column)"
            },
        })
    }

    /// Handles table keyboard navigation (`Escape`, `Return`/`Enter`, `Delete`).
    /// Returns `true` if a `selectKey` dialog should be opened.
    pub fn handle_key_press(&mut self, key: UiKey) -> bool {
        match key {
            UiKey::Escape => {
                self.has_focus = false;
                false
            }
            UiKey::Return | UiKey::Enter => true,
            UiKey::Delete => {
                if self.current_column != KeyColumn::ActionCol {
                    self.unset(self.current_row, self.current_column);
                }
                false
            }
            _ => false,
        }
    }

    pub fn change_visibility(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn insert_into_grid(&self, layout: &mut GridLayoutModel, line: i32) {
        layout.add_widget_span("keyselector:gLayout", line, 0, 1, -1);
    }

    pub fn do_apply(&self, backend: &mut dyn ConfigBackend) -> VlcResult<()> {
        for item in &self.table {
            if let Some(name) = item.normal.config_name.as_deref() {
                backend.put_psz(name, &item.normal.keys)?;
            }
            if let Some(name) = item.global.config_name.as_deref() {
                backend.put_psz(name, &item.global.keys)?;
            }
        }
        Ok(())
    }
}

/// Polymorphic preference control corresponding to `ConfigControl` hierarchy.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigControl {
    String(StringConfigControl),
    Password(StringConfigControl),
    File(FileConfigControl),
    Directory(FileConfigControl),
    Font(FontConfigControl),
    StringList(StringListConfigControl),
    Module(ModuleConfigControl),
    ModuleList(ModuleListConfigControl),
    Integer(IntegerConfigControl),
    IntegerRange(IntegerConfigControl),
    IntegerRangeSlider(IntegerRangeSliderConfigControl),
    IntegerList(IntegerListConfigControl),
    Bool(BoolConfigControl),
    Color(ColorConfigControl),
    Float(FloatConfigControl),
    FloatRange(FloatConfigControl),
    KeySelector(KeySelectorControl),
}

impl ConfigControl {
    /// Factory corresponding to `ConfigControl::createControl(module_config_t *, QWidget *)`.
    pub fn create_control(
        item: ModuleConfigItem,
        backend: &dyn ConfigBackend,
        existing_keys: Option<HashSet<String>>,
        is_windows: bool,
    ) -> Option<Self> {
        match item.item_type {
            ConfigItemType::Module => {
                Some(Self::StringList(StringListConfigControl::new(item, backend)))
            }
            ConfigItemType::ModuleCat => {
                Some(Self::Module(ModuleConfigControl::new(item, backend)))
            }
            ConfigItemType::ModuleList => Some(Self::ModuleList(ModuleListConfigControl::new(
                item, backend, false, is_windows,
            ))),
            ConfigItemType::ModuleListCat => Some(Self::ModuleList(ModuleListConfigControl::new(
                item, backend, true, is_windows,
            ))),
            ConfigItemType::String => {
                if item.list_count() > 0 {
                    Some(Self::StringList(StringListConfigControl::new(item, backend)))
                } else {
                    Some(Self::String(StringConfigControl::new(item, false)))
                }
            }
            ConfigItemType::Password => {
                Some(Self::Password(StringConfigControl::new(item, true)))
            }
            ConfigItemType::Rgb => Some(Self::Color(ColorConfigControl::new(item))),
            ConfigItemType::Integer => {
                if item.list_count() > 0 {
                    Some(Self::IntegerList(IntegerListConfigControl::new(
                        item, backend,
                    )))
                } else {
                    Some(Self::IntegerRange(IntegerConfigControl::new(item, true)))
                }
            }
            ConfigItemType::LoadFile | ConfigItemType::SaveFile => {
                Some(Self::File(FileConfigControl::new(item, false)))
            }
            ConfigItemType::Directory => {
                Some(Self::Directory(FileConfigControl::new(item, true)))
            }
            ConfigItemType::Font => Some(Self::Font(FontConfigControl::new(item))),
            ConfigItemType::Key => Some(Self::KeySelector(KeySelectorControl::new(
                backend,
                existing_keys.unwrap_or_default(),
            ))),
            ConfigItemType::Bool => Some(Self::Bool(BoolConfigControl::new(item))),
            ConfigItemType::Float => Some(Self::FloatRange(FloatConfigControl::new(item, true))),
            ConfigItemType::Subcategory | ConfigItemType::Unknown(_) => None,
        }
    }

    pub fn create_control_in_grid(
        item: ModuleConfigItem,
        backend: &dyn ConfigBackend,
        layout: &mut GridLayoutModel,
        line: i32,
        is_windows: bool,
    ) -> Option<Self> {
        let ctrl = Self::create_control(item, backend, None, is_windows)?;
        ctrl.insert_into_grid(layout, line);
        Some(ctrl)
    }

    pub fn create_control_in_box(
        item: ModuleConfigItem,
        backend: &dyn ConfigBackend,
        layout: &mut BoxLayoutModel,
        index: usize,
        is_windows: bool,
    ) -> Option<Self> {
        let ctrl = Self::create_control(item, backend, None, is_windows)?;
        ctrl.insert_into_box(layout, index);
        Some(ctrl)
    }

    pub fn item_type_raw(&self) -> i32 {
        match self {
            Self::String(c) | Self::Password(c) => c.item.item_type.as_raw(),
            Self::File(c) | Self::Directory(c) => c.item.item_type.as_raw(),
            Self::Font(c) => c.item.item_type.as_raw(),
            Self::StringList(c) => c.item.item_type.as_raw(),
            Self::Module(c) => c.item.item_type.as_raw(),
            Self::ModuleList(c) => c.item.item_type.as_raw(),
            Self::Integer(c) | Self::IntegerRange(c) => c.item.item_type.as_raw(),
            Self::IntegerRangeSlider(c) => c.item.item_type.as_raw(),
            Self::IntegerList(c) => c.item.item_type.as_raw(),
            Self::Bool(c) => c.item.item_type.as_raw(),
            Self::Color(c) => c.item.item_type.as_raw(),
            Self::Float(c) | Self::FloatRange(c) => c.item.item_type.as_raw(),
            Self::KeySelector(_) => -1,
        }
    }

    pub fn insert_into_grid(&self, layout: &mut GridLayoutModel, line: i32) {
        match self {
            Self::String(c) | Self::Password(c) => c.insert_into_grid(layout, line),
            Self::File(c) | Self::Directory(c) => c.insert_into_grid(layout, line),
            Self::Font(c) => c.insert_into_grid(layout, line),
            Self::StringList(c) => c.insert_into_grid(layout, line),
            Self::Module(c) => c.insert_into_grid(layout, line),
            Self::ModuleList(c) => c.insert_into_grid(layout, line),
            Self::Integer(c) | Self::IntegerRange(c) => c.insert_into_grid(layout, line),
            Self::IntegerRangeSlider(_) => {}
            Self::IntegerList(c) => c.insert_into_grid(layout, line),
            Self::Bool(c) => c.insert_into_grid(layout, line),
            Self::Color(c) => c.insert_into_grid(layout, line),
            Self::Float(c) | Self::FloatRange(c) => c.insert_into_grid(layout, line),
            Self::KeySelector(c) => c.insert_into_grid(layout, line),
        }
    }

    pub fn insert_into_box(&self, layout: &mut BoxLayoutModel, index: usize) {
        match self {
            Self::String(c) | Self::Password(c) => c.insert_into_box(layout, index),
            Self::File(c) | Self::Directory(c) => c.insert_into_box(layout, index),
            Self::Font(c) => c.insert_into_box(layout, index),
            Self::StringList(c) => c.insert_into_box(layout, index),
            Self::Module(c) => c.insert_into_box(layout, index),
            Self::ModuleList(c) => c.insert_into_box(layout, index),
            Self::Integer(c) | Self::IntegerRange(c) => c.insert_into_box(layout, index),
            Self::IntegerRangeSlider(_) => {}
            Self::IntegerList(c) => c.insert_into_box(layout, index),
            Self::Bool(c) => c.insert_into_box(layout, index),
            Self::Color(c) => c.insert_into_box(layout, index),
            Self::Float(c) | Self::FloatRange(c) => c.insert_into_box(layout, index),
            Self::KeySelector(_) => {}
        }
    }

    pub fn change_visibility(&mut self, visible: bool) {
        match self {
            Self::String(c) | Self::Password(c) => c.change_visibility(visible),
            Self::File(c) | Self::Directory(c) => c.change_visibility(visible),
            Self::Font(c) => c.change_visibility(visible),
            Self::StringList(c) => c.change_visibility(visible),
            Self::Module(c) => c.change_visibility(visible),
            Self::ModuleList(c) => c.change_visibility(visible),
            Self::Integer(c) | Self::IntegerRange(c) => c.change_visibility(visible),
            Self::IntegerRangeSlider(c) => c.change_visibility(visible),
            Self::IntegerList(c) => c.change_visibility(visible),
            Self::Bool(c) => c.change_visibility(visible),
            Self::Color(c) => c.change_visibility(visible),
            Self::Float(c) | Self::FloatRange(c) => c.change_visibility(visible),
            Self::KeySelector(c) => c.change_visibility(visible),
        }
    }

    pub fn do_apply(&self, backend: &mut dyn ConfigBackend) -> VlcResult<()> {
        match self {
            Self::String(c) | Self::Password(c) => c.do_apply(backend),
            Self::File(c) | Self::Directory(c) => c.do_apply(backend),
            Self::Font(c) => c.do_apply(backend),
            Self::StringList(c) => c.do_apply(backend),
            Self::Module(c) => c.do_apply(backend),
            Self::ModuleList(c) => c.do_apply(backend),
            Self::Integer(c) | Self::IntegerRange(c) => c.do_apply(backend),
            Self::IntegerRangeSlider(c) => c.do_apply(backend),
            Self::IntegerList(c) => c.do_apply(backend),
            Self::Bool(c) => c.do_apply(backend),
            Self::Color(c) => c.do_apply(backend),
            Self::Float(c) | Self::FloatRange(c) => c.do_apply(backend),
            Self::KeySelector(c) => c.do_apply(backend),
        }
    }

    pub fn store_value(&mut self) {
        match self {
            Self::String(c) | Self::Password(c) => c.store_value(),
            Self::File(c) | Self::Directory(c) => c.store_value(),
            Self::Font(c) => c.store_value(),
            Self::StringList(c) => c.store_value(),
            Self::Module(c) => c.store_value(),
            Self::ModuleList(c) => c.store_value(),
            Self::Integer(c) | Self::IntegerRange(c) => c.store_value(),
            Self::IntegerRangeSlider(c) => c.store_value(),
            Self::IntegerList(c) => c.store_value(),
            Self::Bool(c) => c.store_value(),
            Self::Color(c) => c.store_value(),
            Self::Float(c) | Self::FloatRange(c) => c.store_value(),
            Self::KeySelector(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltip_and_preview_formatting() {
        let html = format_tooltip("Line 1\nLine 2");
        assert!(html.contains("Line 1<br/>Line 2"));
        assert!(html.starts_with("<html><head>"));

        let mut preview = InterfacePreviewWidget::new();
        assert_eq!(preview.pixmap_resource, ":/prefsmenu/sample_complete.png");
        preview.set_normal_preview(true);
        assert_eq!(preview.style, InterfaceStyle::Minimal);
        assert_eq!(preview.pixmap_resource, ":/prefsmenu/sample_minimal.png");
        preview.set_preview(InterfaceStyle::Skins);
        assert_eq!(preview.pixmap_resource, ":/prefsmenu/sample_skins.png");
    }

    #[test]
    fn factory_dispatch_and_color_packing() {
        let mut store = InMemoryConfigStore::new();
        let mut color_item = ModuleConfigItem::new("osd-color", ConfigItemType::Rgb);
        color_item.text = Some("Color".to_string());
        color_item.value = VlcValue::Int(0x112233);
        store.register_item(color_item.clone());

        let mut ctrl = ConfigControl::create_control(color_item, &store, None, false)
            .expect("rgb control");
        if let ConfigControl::Color(ref mut cc) = ctrl {
            assert_eq!(cc.rgb_components(), (0x11, 0x22, 0x33));
            cc.select_color(0xAA, 0xBB, 0xCC);
            assert_eq!(cc.get_value(), 0xAABBCC);
        } else {
            panic!("expected Color variant");
        }
        ctrl.do_apply(&mut store).expect("apply color");
        assert_eq!(store.find_config("osd-color").unwrap().value_int(), 0xAABBCC);
    }

    #[test]
    fn module_list_lua_extraintf_and_update() {
        let mut store = InMemoryConfigStore::new();

        let mut lua = ModuleDescriptor::new("lua", "Lua interpreter");
        let mut subcat = ModuleConfigItem::new("subcat", ConfigItemType::Subcategory);
        subcat.value = VlcValue::Int(5);
        lua.configs.push(subcat);
        store.register_module(lua);

        let mut item = ModuleConfigItem::new("extraintf", ConfigItemType::ModuleListCat);
        item.text = Some("Extra interface modules".to_string());
        item.min_int = 5;
        item.value = VlcValue::String("http".to_string());
        store.register_item(item.clone());

        let mut ml = ModuleListConfigControl::new(item, &store, true, false);
        assert_eq!(ml.get_value(), "http");
        ml.set_module_checked("cli", true);
        assert_eq!(ml.get_value(), "http:cli");
        ml.do_apply(&mut store).expect("apply extraintf");
        assert_eq!(store.find_config("extraintf").unwrap().value_str(), "http:cli");
    }

    #[test]
    fn key_selector_global_merge_conflict_and_apply() {
        let mut store = InMemoryConfigStore::new();
        let mut core = ModuleDescriptor::new("core", "Core");

        let mut play = ModuleConfigItem::new("key-play-pause", ConfigItemType::Key);
        play.text = Some("Play/Pause".to_string());
        play.orig = VlcValue::String("Space".to_string());
        play.value = VlcValue::String("Space".to_string());

        let mut gplay = ModuleConfigItem::new("global-key-play-pause", ConfigItemType::Key);
        gplay.orig = VlcValue::String("".to_string());
        gplay.value = VlcValue::String("Media Play Pause".to_string());

        let mut stop = ModuleConfigItem::new("key-stop", ConfigItemType::Key);
        stop.text = Some("Stop".to_string());
        stop.orig = VlcValue::String("s".to_string());
        stop.value = VlcValue::String("s".to_string());

        core.configs.push(play);
        core.configs.push(gplay);
        core.configs.push(stop);
        store.register_module(core);

        let mut ks = KeySelectorControl::new(&store, HashSet::from(["Ctrl+Q".to_string()]));
        assert_eq!(ks.table.len(), 2);
        assert_eq!(ks.table[0].global.keys, "Media Play Pause");
        assert_eq!(ks.table[0].action_weight, FontWeight::Bold);

        let mut dlg = KeyInputDialogState::new(
            &ks.table,
            1,
            KeyColumn::HotkeyCol,
            ks.existing_keys.clone(),
        );
        dlg.handle_key_press(UiKey::Other, "Space", "Space", "Space", &ks.table);
        assert!(dlg.conflicts);
        assert_eq!(dlg.result, KeyDialogResult::Pending);
        dlg.accept();
        ks.apply_dialog_result(&dlg);

        assert_eq!(ks.table[0].normal.keys, "");
        assert_eq!(ks.table[1].normal.keys, "Space");

        ks.do_apply(&mut store).expect("apply hotkeys");
        assert_eq!(store.find_config("key-play-pause").unwrap().value_str(), "");
        assert_eq!(store.find_config("key-stop").unwrap().value_str(), "Space");
    }
}
