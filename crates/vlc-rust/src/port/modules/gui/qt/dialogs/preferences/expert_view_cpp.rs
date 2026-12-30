//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/preferences/expert_view.cpp`
//! (and matching declarations from `expert_view.hpp`).
//!
//! Original C++ work:
//! - Copyright (C) 2019-2022 VLC authors and VideoLAN
//! - Authors: Lyndon Brown <jnqnfe@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module preserves the behavior, constants, filtering, context-menu
//! construction, clipboard copy, boolean toggle, RGB color packing, and edit
//! dialog lifecycle of `ExpertPrefsTable` and `ExpertPrefsEditDialog` using
//! self-contained pure-Rust abstractions.

use std::fmt;

use crate::prelude::*;

/// Number of columns in `ExpertPrefsTable` (`#define COLUMN_COUNT 4`).
pub const COLUMN_COUNT: usize = 4;

/// Configuration item type constants from `include/vlc_plugin.h`.
pub const CONFIG_ITEM_FLOAT: u8 = 1 << 5;
pub const CONFIG_ITEM_INTEGER: u8 = 2 << 5;
pub const CONFIG_ITEM_RGB: u8 = CONFIG_ITEM_INTEGER | 0x01;
pub const CONFIG_ITEM_BOOL: u8 = 3 << 5;
pub const CONFIG_ITEM_STRING: u8 = 4 << 5;
pub const CONFIG_ITEM_PASSWORD: u8 = CONFIG_ITEM_STRING | 0x01;

/// Reduces a specific `CONFIG_ITEM_*` type to its base class (`CONFIG_CLASS(x)`).
pub const fn config_class(item_type: u8) -> u8 {
    item_type & !0x1F
}

/// Default stylesheet applied to `ExpertPrefsTable`.
pub const EXPERT_TABLE_STYLE_SHEET: &str = "QTreeView::item { padding: 9px 0; }";

/// Default window title for `ExpertPrefsEditDialog`.
pub const EDIT_DIALOG_TITLE: &str = "Set option value";
/// Default window role for `ExpertPrefsEditDialog`.
pub const EDIT_DIALOG_WINDOW_ROLE: &str = "vlc-preferences";
/// Minimum width for `ExpertPrefsEditDialog`.
pub const EDIT_DIALOG_MIN_WIDTH: u32 = 380;
/// Minimum height for `ExpertPrefsEditDialog`.
pub const EDIT_DIALOG_MIN_HEIGHT: u32 = 110;

/// Context-menu and dialog action labels matching upstream `qtr(...)` strings.
pub const ACTION_LABEL_RESET: &str = "&Reset";
pub const ACTION_LABEL_TOGGLE: &str = "&Toggle";
pub const ACTION_LABEL_MODIFY: &str = "&Modify";
pub const ACTION_LABEL_COPY_NAME: &str = "Copy &name";
pub const ACTION_LABEL_COPY_VALUE: &str = "Copy &value";
pub const DIALOG_BUTTON_OK: &str = "&Ok";
pub const DIALOG_BUTTON_CANCEL: &str = "&Cancel";

/// Selection behavior matching `QAbstractItemView::SelectRows`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SelectionBehavior {
    SelectItems,
    SelectRows,
    SelectColumns,
}

/// Selection mode matching `QAbstractItemView::SingleSelection`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SelectionMode {
    NoSelection,
    SingleSelection,
    MultiSelection,
}

/// Window modality matching `Qt::WindowModal`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum WindowModality {
    NonModal,
    WindowModal,
    ApplicationModal,
}

/// Table column fields matching `ExpertPrefsTableModel::ItemField`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(usize)]
pub enum ItemField {
    NameField = 0,
    StateField = 1,
    TypeField = 2,
    ValueField = 3,
}

/// Model index identifying a cell in `ExpertPrefsTableModel`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ModelIndex {
    pub row: usize,
    pub column: usize,
    pub valid: bool,
}

impl ModelIndex {
    pub const fn new(row: usize, column: usize) -> Self {
        Self {
            row,
            column,
            valid: true,
        }
    }

    pub const fn invalid() -> Self {
        Self {
            row: 0,
            column: 0,
            valid: false,
        }
    }

    pub const fn is_valid(&self) -> bool {
        self.valid
    }
}

/// RGB color representation mirroring `QColor` packing in `modifyItemPrivate`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct RgbColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub valid: bool,
}

impl RgbColor {
    pub const fn new(red: u8, green: u8, blue: u8) -> Self {
        Self {
            red,
            green,
            blue,
            valid: true,
        }
    }

    pub const fn invalid() -> Self {
        Self {
            red: 0,
            green: 0,
            blue: 0,
            valid: false,
        }
    }

    /// Unpacks a 24-bit `0x00RRGGBB` integer value into an `RgbColor`.
    pub const fn from_packed_i64(packed: i64) -> Self {
        let v = packed as u32;
        Self {
            red: ((v >> 16) & 0xFF) as u8,
            green: ((v >> 8) & 0xFF) as u8,
            blue: (v & 0xFF) as u8,
            valid: true,
        }
    }

    /// Packs RGB channels as `(red << 16) + (green << 8) + blue`.
    pub const fn to_packed_i64(&self) -> i64 {
        ((self.red as i64) << 16) + ((self.green as i64) << 8) + (self.blue as i64)
    }

    pub const fn is_valid(&self) -> bool {
        self.valid
    }
}

/// Configuration item value mirroring `module_value_t`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModuleValue {
    pub psz: Option<String>,
    pub i: i64,
    pub f: f32,
}

impl ModuleValue {
    pub fn from_bool(b: bool) -> Self {
        Self {
            psz: None,
            i: if b { 1 } else { 0 },
            f: 0.0,
        }
    }

    pub fn from_int(i: i64) -> Self {
        Self {
            psz: None,
            i,
            f: 0.0,
        }
    }

    pub fn from_float(f: f32) -> Self {
        Self {
            psz: None,
            i: 0,
            f,
        }
    }

    pub fn from_string(s: impl Into<String>) -> Self {
        Self {
            psz: Some(s.into()),
            i: 0,
            f: 0.0,
        }
    }

    /// Converts this module value into a `VlcValue` according to `item_type`.
    pub fn to_vlc_value(&self, item_type: u8) -> VlcValue {
        match config_class(item_type) {
            CONFIG_ITEM_BOOL => VlcValue::Bool(self.i != 0),
            CONFIG_ITEM_INTEGER => VlcValue::Int(self.i),
            CONFIG_ITEM_FLOAT => VlcValue::Float(self.f),
            CONFIG_ITEM_STRING => VlcValue::String(self.psz.clone().unwrap_or_default()),
            _ => VlcValue::Void,
        }
    }

    /// Updates this module value from a `VlcValue` matching `item_type`.
    pub fn apply_vlc_value(&mut self, item_type: u8, val: &VlcValue) -> VlcResult<()> {
        match (config_class(item_type), val) {
            (CONFIG_ITEM_BOOL, VlcValue::Bool(b)) => {
                self.i = if *b { 1 } else { 0 };
                Ok(())
            }
            (CONFIG_ITEM_INTEGER, VlcValue::Int(i)) => {
                self.i = *i;
                Ok(())
            }
            (CONFIG_ITEM_FLOAT, VlcValue::Float(f)) => {
                self.f = *f;
                Ok(())
            }
            (CONFIG_ITEM_STRING, VlcValue::String(s)) => {
                self.psz = Some(s.clone());
                Ok(())
            }
            _ => Err(VlcError::BadVar),
        }
    }
}

/// Pure-Rust representation of `module_config_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleConfig {
    pub i_type: u8,
    pub psz_name: String,
    pub psz_text: String,
    pub psz_longtext: String,
    pub value: ModuleValue,
    pub orig: ModuleValue,
}

impl ModuleConfig {
    pub fn new(
        i_type: u8,
        name: impl Into<String>,
        text: impl Into<String>,
        longtext: impl Into<String>,
        orig: ModuleValue,
    ) -> Self {
        Self {
            i_type,
            psz_name: name.into(),
            psz_text: text.into(),
            psz_longtext: longtext.into(),
            value: orig.clone(),
            orig,
        }
    }
}

/// A single row item in `ExpertPrefsTableModel`.
#[derive(Debug, Clone, PartialEq)]
pub struct ExpertPrefsTableItem {
    pub name: String,
    pub displayed_value: String,
    pub title: String,
    pub description: String,
    pub cfg_item: ModuleConfig,
    pub matches_default: bool,
}

impl ExpertPrefsTableItem {
    pub fn new(
        cfg_item: ModuleConfig,
        name: impl Into<String>,
        title: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        let mut item = Self {
            name: name.into(),
            displayed_value: String::new(),
            title: title.into(),
            description: description.into(),
            cfg_item,
            matches_default: true,
        };
        item.update_matches_default();
        item.update_value_display_string();
        item
    }

    pub const fn get_type(&self) -> u8 {
        self.cfg_item.i_type
    }

    pub fn get_title(&self) -> &str {
        &self.title
    }

    pub fn get_description(&self) -> &str {
        &self.description
    }

    pub fn get_config(&self) -> &ModuleConfig {
        &self.cfg_item
    }

    pub fn get_config_mut(&mut self) -> &mut ModuleConfig {
        &mut self.cfg_item
    }

    pub const fn matches_default(&self) -> bool {
        self.matches_default
    }

    pub fn update_matches_default(&mut self) {
        self.matches_default = match config_class(self.cfg_item.i_type) {
            CONFIG_ITEM_BOOL | CONFIG_ITEM_INTEGER => self.cfg_item.value.i == self.cfg_item.orig.i,
            CONFIG_ITEM_FLOAT => {
                (self.cfg_item.value.f - self.cfg_item.orig.f).abs() < f32::EPSILON
            }
            CONFIG_ITEM_STRING => self.cfg_item.value.psz == self.cfg_item.orig.psz,
            _ => true,
        };
    }

    pub fn update_value_display_string(&mut self) {
        self.displayed_value = match self.cfg_item.i_type {
            CONFIG_ITEM_PASSWORD => "******".to_string(),
            CONFIG_ITEM_RGB => format!("#{:06X}", self.cfg_item.value.i & 0x00FF_FFFF),
            _ => match config_class(self.cfg_item.i_type) {
                CONFIG_ITEM_BOOL => {
                    if self.cfg_item.value.i != 0 {
                        "true".to_string()
                    } else {
                        "false".to_string()
                    }
                }
                CONFIG_ITEM_INTEGER => self.cfg_item.value.i.to_string(),
                CONFIG_ITEM_FLOAT => format!("{}", self.cfg_item.value.f),
                CONFIG_ITEM_STRING => self.cfg_item.value.psz.clone().unwrap_or_default(),
                _ => String::new(),
            },
        };
    }

    /// Raw value string used for `CopyValueRole`.
    pub fn copy_value_string(&self) -> String {
        match config_class(self.cfg_item.i_type) {
            CONFIG_ITEM_BOOL => {
                if self.cfg_item.value.i != 0 {
                    "true".to_string()
                } else {
                    "false".to_string()
                }
            }
            CONFIG_ITEM_INTEGER => {
                if self.cfg_item.i_type == CONFIG_ITEM_RGB {
                    format!("#{:06X}", self.cfg_item.value.i & 0x00FF_FFFF)
                } else {
                    self.cfg_item.value.i.to_string()
                }
            }
            CONFIG_ITEM_FLOAT => format!("{}", self.cfg_item.value.f),
            CONFIG_ITEM_STRING => self.cfg_item.value.psz.clone().unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// Search filter helper (`contains(const QString &text, Qt::CaseSensitivity cs)`).
    pub fn contains(&self, text: &str, case_sensitive: bool) -> bool {
        if text.is_empty() {
            return true;
        }
        if case_sensitive {
            self.name.contains(text)
                || self.title.contains(text)
                || self.description.contains(text)
                || self.displayed_value.contains(text)
        } else {
            let needle = text.to_lowercase();
            self.name.to_lowercase().contains(&needle)
                || self.title.to_lowercase().contains(&needle)
                || self.description.to_lowercase().contains(&needle)
                || self.displayed_value.to_lowercase().contains(&needle)
        }
    }

    pub fn set_to_default(&mut self) {
        self.cfg_item.value = self.cfg_item.orig.clone();
        self.update_matches_default();
        self.update_value_display_string();
    }

    pub fn toggle_boolean(&mut self) {
        if config_class(self.cfg_item.i_type) == CONFIG_ITEM_BOOL {
            self.cfg_item.value.i = if self.cfg_item.value.i == 0 { 1 } else { 0 };
            self.update_matches_default();
            self.update_value_display_string();
        }
    }
}

/// Model backing `ExpertPrefsTable`.
#[derive(Debug, Clone, Default)]
pub struct ExpertPrefsTableModel {
    items: Vec<ExpertPrefsTableItem>,
    pub submitted: bool,
    pub updated_rows: Vec<usize>,
}

impl ExpertPrefsTableModel {
    pub fn new(items: Vec<ExpertPrefsTableItem>) -> Self {
        Self {
            items,
            submitted: false,
            updated_rows: Vec::new(),
        }
    }

    pub fn row_count(&self) -> usize {
        self.items.len()
    }

    pub const fn column_count(&self) -> usize {
        COLUMN_COUNT
    }

    pub fn index(&self, row: usize, field: ItemField) -> ModelIndex {
        let col = field as usize;
        if row < self.items.len() && col < COLUMN_COUNT {
            ModelIndex::new(row, col)
        } else {
            ModelIndex::invalid()
        }
    }

    pub fn item_at(&self, row: usize) -> Option<&ExpertPrefsTableItem> {
        self.items.get(row)
    }

    pub fn item_at_mut(&mut self, row: usize) -> Option<&mut ExpertPrefsTableItem> {
        self.items.get_mut(row)
    }

    pub fn toggle_boolean(&mut self, index: ModelIndex) {
        if !index.is_valid() {
            return;
        }
        if let Some(item) = self.items.get_mut(index.row) {
            item.toggle_boolean();
            self.notify_updated_row(index.row);
        }
    }

    pub fn set_item_to_default(&mut self, index: ModelIndex) {
        if !index.is_valid() {
            return;
        }
        if let Some(item) = self.items.get_mut(index.row) {
            item.set_to_default();
            self.notify_updated_row(index.row);
        }
    }

    pub fn notify_updated_row(&mut self, row: usize) {
        if row < self.items.len() {
            self.updated_rows.push(row);
        }
    }

    pub fn submit(&mut self) -> bool {
        self.submitted = true;
        true
    }

    pub fn display_data(&self, index: ModelIndex) -> Option<String> {
        if !index.is_valid() {
            return None;
        }
        let item = self.items.get(index.row)?;
        match index.column {
            0 => Some(item.name.clone()),
            1 => Some(if item.matches_default {
                "default".to_string()
            } else {
                "modified".to_string()
            }),
            2 => Some(type_label(item.get_type()).to_string()),
            3 => Some(item.displayed_value.clone()),
            _ => None,
        }
    }

    pub fn copy_value_data(&self, index: ModelIndex) -> Option<String> {
        if !index.is_valid() {
            return None;
        }
        self.items.get(index.row).map(|item| item.copy_value_string())
    }

    pub fn type_class_data(&self, index: ModelIndex) -> Option<u8> {
        if !index.is_valid() {
            return None;
        }
        self.items
            .get(index.row)
            .map(|item| config_class(item.get_type()))
    }
}

fn type_label(item_type: u8) -> &'static str {
    match item_type {
        CONFIG_ITEM_BOOL => "boolean",
        CONFIG_ITEM_FLOAT => "float",
        CONFIG_ITEM_INTEGER => "integer",
        CONFIG_ITEM_RGB => "color",
        CONFIG_ITEM_PASSWORD => "password",
        _ => match config_class(item_type) {
            CONFIG_ITEM_STRING => "string",
            _ => "unknown",
        },
    }
}

/// UI action mirroring `QAction`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TableAction {
    pub label: &'static str,
    pub enabled: bool,
}

impl TableAction {
    pub const fn new(label: &'static str) -> Self {
        Self {
            label,
            enabled: true,
        }
    }
}

/// Reason a context menu was requested (`QContextMenuEvent::Reason`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ContextMenuReason {
    Mouse,
    Keyboard,
    Other,
}

/// Entries inside the context menu constructed by `ExpertPrefsTable::contextMenuEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ContextMenuEntry {
    Toggle { enabled: bool },
    Modify { enabled: bool },
    Separator,
    CopyName { enabled: bool },
    CopyValue { enabled: bool },
    Reset { enabled: bool },
}

/// Result of invoking `ExpertPrefsTable::context_menu_event`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ContextMenuPopup {
    pub global_pos: (i32, i32),
    pub entries: Vec<ContextMenuEntry>,
}

/// Abstraction over `ConfigControl` used by `ExpertPrefsEditDialog`.
pub trait ConfigControl: fmt::Debug {
    /// Writes the edited value from the control back into `cfg_item`.
    fn store_value(&self, cfg_item: &mut ModuleConfig);

    /// Reports the control's label/summary for inspection.
    fn summary(&self) -> String;
}

/// Concrete `ConfigControl` implementation for scalar/string preference edits.
#[derive(Debug, Clone, PartialEq)]
pub struct ValueConfigControl {
    pub pending_value: ModuleValue,
}

impl ValueConfigControl {
    pub fn new(pending_value: ModuleValue) -> Self {
        Self { pending_value }
    }
}

impl ConfigControl for ValueConfigControl {
    fn store_value(&self, cfg_item: &mut ModuleConfig) {
        cfg_item.value = self.pending_value.clone();
    }

    fn summary(&self) -> String {
        format!("{:?}", self.pending_value)
    }
}

/// Dialog completion result (`QDialog::Accepted` / `QDialog::Rejected`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DialogResult {
    Accepted,
    Rejected,
}

/// Pure-Rust port of `ExpertPrefsEditDialog`.
#[derive(Debug)]
pub struct ExpertPrefsEditDialog {
    pub window_title: &'static str,
    pub window_role: &'static str,
    pub window_modality: WindowModality,
    pub min_width: u32,
    pub min_height: u32,
    pub ok_button_label: &'static str,
    pub cancel_button_label: &'static str,
    pub target_row: Option<usize>,
    pub control: Option<Box<dyn ConfigControl>>,
    pub has_control_widget: bool,
}

impl Default for ExpertPrefsEditDialog {
    fn default() -> Self {
        Self::new()
    }
}

impl ExpertPrefsEditDialog {
    pub fn new() -> Self {
        Self {
            window_title: EDIT_DIALOG_TITLE,
            window_role: EDIT_DIALOG_WINDOW_ROLE,
            window_modality: WindowModality::WindowModal,
            min_width: EDIT_DIALOG_MIN_WIDTH,
            min_height: EDIT_DIALOG_MIN_HEIGHT,
            ok_button_label: DIALOG_BUTTON_OK,
            cancel_button_label: DIALOG_BUTTON_CANCEL,
            target_row: None,
            control: None,
            has_control_widget: false,
        }
    }

    /// Ports `ExpertPrefsEditDialog::setControl`.
    pub fn set_control(&mut self, control: Box<dyn ConfigControl>, target_row: usize) {
        self.target_row = Some(target_row);
        self.control = Some(control);
        self.has_control_widget = true;
    }

    /// Ports `ExpertPrefsEditDialog::clearControl`.
    pub fn clear_control(&mut self) {
        self.control = None;
        self.has_control_widget = false;
        self.target_row = None;
    }

    /// Ports `ExpertPrefsEditDialog::accept`.
    pub fn accept(&mut self, model: &mut ExpertPrefsTableModel) -> DialogResult {
        if let (Some(control), Some(row)) = (self.control.as_ref(), self.target_row) {
            if let Some(item) = model.item_at_mut(row) {
                control.store_value(item.get_config_mut());
                item.update_matches_default();
                item.update_value_display_string();
            }
        }
        self.clear_control();
        DialogResult::Accepted
    }

    /// Ports `ExpertPrefsEditDialog::reject`.
    pub fn reject(&mut self) -> DialogResult {
        self.clear_control();
        DialogResult::Rejected
    }
}

/// Action outcome produced when modifying or double-clicking a row.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ModifyOutcome {
    None,
    ToggledBoolean { row: usize },
    UpdatedRgb { row: usize, packed_rgb: i64 },
    CancelledRgb { row: usize },
    OpenedEditDialog { row: usize },
}

/// Pure-Rust port of `ExpertPrefsTable`.
#[derive(Debug)]
pub struct ExpertPrefsTable {
    pub selection_behavior: SelectionBehavior,
    pub selection_mode: SelectionMode,
    pub alternating_row_colors: bool,
    pub style_sheet: &'static str,
    pub model: ExpertPrefsTableModel,
    pub row_hidden: Vec<bool>,
    pub current_index: ModelIndex,
    pub clipboard_text: String,
    pub expert_edit: ExpertPrefsEditDialog,
    pub reset_action: TableAction,
    pub toggle_action: TableAction,
    pub modify_action: TableAction,
    pub copy_name_action: TableAction,
    pub copy_value_action: TableAction,
}

impl ExpertPrefsTable {
    pub fn new(model: ExpertPrefsTableModel) -> Self {
        let row_hidden = vec![false; model.row_count()];
        Self {
            selection_behavior: SelectionBehavior::SelectRows,
            selection_mode: SelectionMode::SingleSelection,
            alternating_row_colors: true,
            style_sheet: EXPERT_TABLE_STYLE_SHEET,
            model,
            row_hidden,
            current_index: ModelIndex::invalid(),
            clipboard_text: String::new(),
            expert_edit: ExpertPrefsEditDialog::new(),
            reset_action: TableAction::new(ACTION_LABEL_RESET),
            toggle_action: TableAction::new(ACTION_LABEL_TOGGLE),
            modify_action: TableAction::new(ACTION_LABEL_MODIFY),
            copy_name_action: TableAction::new(ACTION_LABEL_COPY_NAME),
            copy_value_action: TableAction::new(ACTION_LABEL_COPY_VALUE),
        }
    }

    pub fn my_model(&self) -> &ExpertPrefsTableModel {
        &self.model
    }

    pub fn my_model_mut(&mut self) -> &mut ExpertPrefsTableModel {
        &mut self.model
    }

    pub fn set_current_index(&mut self, index: ModelIndex) {
        self.current_index = index;
    }

    pub fn is_row_hidden(&self, row: usize) -> bool {
        self.row_hidden.get(row).copied().unwrap_or(false)
    }

    /// Ports `ExpertPrefsTable::applyAll`.
    pub fn apply_all(&mut self) -> bool {
        self.model.submit()
    }

    /// Ports `ExpertPrefsTable::filter`.
    pub fn filter(&mut self, text: &str, modified_only: bool) {
        let text_nonempty = !text.is_empty();
        if self.row_hidden.len() != self.model.row_count() {
            self.row_hidden.resize(self.model.row_count(), false);
        }
        for i in 0..self.model.row_count() {
            if let Some(item) = self.model.item_at(i) {
                let hide = (modified_only && item.matches_default())
                    || (text_nonempty && !item.contains(text, false));
                self.row_hidden[i] = hide;
            }
        }
    }

    /// Ports `ExpertPrefsTable::contextMenuEvent`.
    pub fn context_menu_event(
        &mut self,
        reason: ContextMenuReason,
        index_at_cursor: Option<ModelIndex>,
        global_pos: (i32, i32),
    ) -> Option<ContextMenuPopup> {
        let index = self.current_index;
        if !index.is_valid() || self.is_row_hidden(index.row) {
            return None;
        }
        if reason == ContextMenuReason::Mouse && !index_at_cursor.is_some_and(|i| i.is_valid()) {
            return None;
        }

        let item = self.model.item_at(index.row)?;
        let item_type = item.get_type();
        let is_bool = config_class(item_type) == CONFIG_ITEM_BOOL;
        self.copy_value_action.enabled = item_type != CONFIG_ITEM_PASSWORD;
        self.reset_action.enabled = !item.matches_default();

        let primary = if is_bool {
            ContextMenuEntry::Toggle {
                enabled: self.toggle_action.enabled,
            }
        } else {
            ContextMenuEntry::Modify {
                enabled: self.modify_action.enabled,
            }
        };

        let entries = vec![
            primary,
            ContextMenuEntry::Separator,
            ContextMenuEntry::CopyName {
                enabled: self.copy_name_action.enabled,
            },
            ContextMenuEntry::CopyValue {
                enabled: self.copy_value_action.enabled,
            },
            ContextMenuEntry::Separator,
            ContextMenuEntry::Reset {
                enabled: self.reset_action.enabled,
            },
        ];

        Some(ContextMenuPopup {
            global_pos,
            entries,
        })
    }

    /// Ports `ExpertPrefsTable::resetItem`.
    pub fn reset_item(&mut self) {
        let index = self.current_index;
        if !index.is_valid() {
            return;
        }
        self.model.set_item_to_default(index);
    }

    /// Ports `ExpertPrefsTable::toggleItem`.
    pub fn toggle_item(&mut self) {
        self.toggle_item_private(self.current_index);
    }

    /// Ports `ExpertPrefsTable::toggleItemPrivate`.
    fn toggle_item_private(&mut self, index: ModelIndex) {
        if !index.is_valid() {
            return;
        }
        self.model.toggle_boolean(index);
    }

    /// Ports `ExpertPrefsTable::modifyItem` for the current selection.
    pub fn modify_item(
        &mut self,
        picked_color: Option<RgbColor>,
        control: Option<Box<dyn ConfigControl>>,
    ) -> ModifyOutcome {
        let index = self.current_index;
        if !index.is_valid() {
            return ModifyOutcome::None;
        }
        self.modify_item_private(index, picked_color, control)
    }

    /// Ports `ExpertPrefsTable::modifyItemPrivate`.
    fn modify_item_private(
        &mut self,
        index: ModelIndex,
        picked_color: Option<RgbColor>,
        control: Option<Box<dyn ConfigControl>>,
    ) -> ModifyOutcome {
        if !index.is_valid() {
            return ModifyOutcome::None;
        }
        let Some(item) = self.model.item_at_mut(index.row) else {
            return ModifyOutcome::None;
        };

        if item.get_type() == CONFIG_ITEM_RGB {
            match picked_color {
                Some(color) if color.is_valid() => {
                    let packed = color.to_packed_i64();
                    item.get_config_mut().value.i = packed;
                    item.update_matches_default();
                    item.update_value_display_string();
                    self.model.notify_updated_row(index.row);
                    ModifyOutcome::UpdatedRgb {
                        row: index.row,
                        packed_rgb: packed,
                    }
                }
                _ => ModifyOutcome::CancelledRgb { row: index.row },
            }
        } else {
            let ctrl = control.unwrap_or_else(|| {
                Box::new(ValueConfigControl::new(item.get_config().value.clone()))
            });
            self.expert_edit.set_control(ctrl, index.row);
            ModifyOutcome::OpenedEditDialog { row: index.row }
        }
    }

    /// Ports `ExpertPrefsTable::copyItemName`.
    pub fn copy_item_name(&mut self) {
        let index = self.current_index;
        if !index.is_valid() {
            return;
        }
        let name_index = self.model.index(index.row, ItemField::NameField);
        if let Some(name) = self.model.display_data(name_index) {
            self.clipboard_text = name;
        }
    }

    /// Ports `ExpertPrefsTable::copyItemValue`.
    pub fn copy_item_value(&mut self) {
        let index = self.current_index;
        if !index.is_valid() {
            return;
        }
        if let Some(val) = self.model.copy_value_data(index) {
            self.clipboard_text = val;
        }
    }

    /// Ports `ExpertPrefsTable::doubleClicked`.
    pub fn double_clicked(
        &mut self,
        index: ModelIndex,
        picked_color: Option<RgbColor>,
        control: Option<Box<dyn ConfigControl>>,
    ) -> ModifyOutcome {
        if self.model.type_class_data(index) == Some(CONFIG_ITEM_BOOL) {
            self.toggle_item_private(index);
            self.model.notify_updated_row(index.row);
            ModifyOutcome::ToggledBoolean { row: index.row }
        } else {
            self.modify_item_private(index, picked_color, control)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_table() -> ExpertPrefsTable {
        let items = vec![
            ExpertPrefsTableItem::new(
                ModuleConfig::new(
                    CONFIG_ITEM_BOOL,
                    "fullscreen",
                    "Fullscreen",
                    "Start video in fullscreen",
                    ModuleValue::from_bool(false),
                ),
                "core/fullscreen",
                "Fullscreen",
                "Start video in fullscreen",
            ),
            ExpertPrefsTableItem::new(
                ModuleConfig::new(
                    CONFIG_ITEM_RGB,
                    "osd-color",
                    "OSD Color",
                    "Color of on-screen display",
                    ModuleValue::from_int(0xFFFFFF),
                ),
                "core/osd-color",
                "OSD Color",
                "Color of on-screen display",
            ),
            ExpertPrefsTableItem::new(
                ModuleConfig::new(
                    CONFIG_ITEM_PASSWORD,
                    "http-password",
                    "HTTP Password",
                    "Remote access password",
                    ModuleValue::from_string("secret"),
                ),
                "http/password",
                "HTTP Password",
                "Remote access password",
            ),
            ExpertPrefsTableItem::new(
                ModuleConfig::new(
                    CONFIG_ITEM_INTEGER,
                    "network-caching",
                    "Network caching",
                    "Caching value in ms",
                    ModuleValue::from_int(1000),
                ),
                "core/network-caching",
                "Network caching",
                "Caching value in ms",
            ),
        ];
        ExpertPrefsTable::new(ExpertPrefsTableModel::new(items))
    }

    #[test]
    fn filter_by_text_and_modified_only() {
        let mut table = sample_table();
        table.filter("OSD", false);
        assert!(table.is_row_hidden(0));
        assert!(!table.is_row_hidden(1));
        assert!(table.is_row_hidden(2));
        assert!(table.is_row_hidden(3));

        // Toggle boolean row 0 so it becomes modified, then filter modified_only.
        table.double_clicked(ModelIndex::new(0, 0), None, None);
        table.filter("", true);
        assert!(!table.is_row_hidden(0));
        assert!(table.is_row_hidden(1));
        assert!(table.is_row_hidden(2));
        assert!(table.is_row_hidden(3));
    }

    #[test]
    fn context_menu_rules_and_password_guard() {
        let mut table = sample_table();

        // Empty-space mouse click returns None.
        table.set_current_index(ModelIndex::new(2, 0));
        assert!(
            table
                .context_menu_event(ContextMenuReason::Mouse, None, (10, 20))
                .is_none()
        );

        // Password item disables copy_value; unmodified item disables reset.
        let popup = table
            .context_menu_event(
                ContextMenuReason::Mouse,
                Some(ModelIndex::new(2, 0)),
                (10, 20),
            )
            .expect("popup should open for valid row");
        assert_eq!(popup.global_pos, (10, 20));
        assert_eq!(
            popup.entries,
            vec![
                ContextMenuEntry::Modify { enabled: true },
                ContextMenuEntry::Separator,
                ContextMenuEntry::CopyName { enabled: true },
                ContextMenuEntry::CopyValue { enabled: false },
                ContextMenuEntry::Separator,
                ContextMenuEntry::Reset { enabled: false },
            ]
        );

        // Hidden row must suppress context menu even with valid index.
        table.filter("fullscreen", false);
        assert!(
            table
                .context_menu_event(ContextMenuReason::Keyboard, None, (0, 0))
                .is_none()
        );
    }

    #[test]
    fn rgb_modify_and_edit_dialog_accept_reject() {
        let mut table = sample_table();
        table.set_current_index(ModelIndex::new(1, 0));
        let outcome = table.modify_item(Some(RgbColor::new(0x12, 0x34, 0x56)), None);
        assert_eq!(
            outcome,
            ModifyOutcome::UpdatedRgb {
                row: 1,
                packed_rgb: 0x123456
            }
        );
        assert!(!table.my_model().item_at(1).unwrap().matches_default());
        assert_eq!(table.my_model().item_at(1).unwrap().displayed_value, "#123456");

        // Edit integer item via ExpertPrefsEditDialog accept & reject.
        table.set_current_index(ModelIndex::new(3, 0));
        let dlg_outcome = table.modify_item(
            None,
            Some(Box::new(ValueConfigControl::new(ModuleValue::from_int(2500)))),
        );
        assert_eq!(dlg_outcome, ModifyOutcome::OpenedEditDialog { row: 3 });
        assert_eq!(
            table.expert_edit.accept(&mut table.model),
            DialogResult::Accepted
        );
        assert_eq!(table.my_model().item_at(3).unwrap().get_config().value.i, 2500);
        assert!(!table.my_model().item_at(3).unwrap().matches_default());

        // Reject clears control without changing stored value.
        table.modify_item(
            None,
            Some(Box::new(ValueConfigControl::new(ModuleValue::from_int(9999)))),
        );
        assert_eq!(table.expert_edit.reject(), DialogResult::Rejected);
        assert!(table.expert_edit.control.is_none());
        assert_eq!(table.my_model().item_at(3).unwrap().get_config().value.i, 2500);
    }

    #[test]
    fn copy_reset_and_apply_all() {
        let mut table = sample_table();
        table.set_current_index(ModelIndex::new(0, 1));
        table.toggle_item();
        table.copy_item_name();
        assert_eq!(table.clipboard_text, "core/fullscreen");
        table.copy_item_value();
        assert_eq!(table.clipboard_text, "true");

        table.reset_item();
        assert!(table.my_model().item_at(0).unwrap().matches_default());
        assert_eq!(table.my_model().item_at(0).unwrap().displayed_value, "false");
        assert!(table.apply_all());
        assert!(table.my_model().submitted);
    }
}
