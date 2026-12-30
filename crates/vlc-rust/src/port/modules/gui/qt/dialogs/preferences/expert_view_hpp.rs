//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/preferences/expert_view.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/preferences/expert_view.hpp`
//! - Copyright (C) 2019-2022 VLC authors and VideoLAN
//! - Authors: Lyndon Brown <jnqnfe@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Detailed preferences overview view (`ExpertPrefsTable`) and option editor
//! dialog (`ExpertPrefsEditDialog`), ported to self-contained safe pure Rust.

use std::fmt;

use crate::prelude::*;

/// Number of columns exposed by `ExpertPrefsTableModel`.
pub const EXPERT_PREFS_COLUMN_COUNT: usize = 4;

/// Minimum dimensions of `ExpertPrefsEditDialog` (in pixels), matching upstream.
pub const EXPERT_EDIT_DIALOG_MIN_WIDTH: u32 = 380;
pub const EXPERT_EDIT_DIALOG_MIN_HEIGHT: u32 = 110;

/// Window metadata constants for `ExpertPrefsEditDialog`.
pub const EXPERT_EDIT_DIALOG_TITLE: &str = "Set option value";
pub const EXPERT_EDIT_DIALOG_ROLE: &str = "vlc-preferences";

/// Configuration option item types handled by the expert preferences view.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ConfigItemType {
    Bool,
    Int,
    Float,
    Rgb,
    String,
    Password,
    Module,
    ModuleList,
    File,
    Directory,
    Font,
    Unknown,
}

impl ConfigItemType {
    /// Returns the human-readable type name shown in the `TypeField` column.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Bool => "Boolean",
            Self::Int => "Integer",
            Self::Float => "Float",
            Self::Rgb => "Color",
            Self::String => "String",
            Self::Password => "Password",
            Self::Module => "Module",
            Self::ModuleList => "Module list",
            Self::File => "File",
            Self::Directory => "Directory",
            Self::Font => "Font",
            Self::Unknown => "Unknown",
        }
    }

    /// Returns whether this item type is boolean (`CONFIG_ITEM_BOOL`).
    pub const fn is_bool(self) -> bool {
        matches!(self, Self::Bool)
    }
}

/// Column identifiers matching `ExpertPrefsTableModel::ItemField`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ExpertPrefsField {
    NameField = 0,
    StateField = 1,
    TypeField = 2,
    ValueField = 3,
}

/// Row/column coordinate mirroring `QModelIndex`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ModelIndex {
    pub row: usize,
    pub column: usize,
    pub valid: bool,
}

impl ModelIndex {
    /// Creates a valid model index at `(row, column)`.
    pub const fn new(row: usize, column: usize) -> Self {
        Self {
            row,
            column,
            valid: true,
        }
    }

    /// Creates an invalid model index (`QModelIndex()`).
    pub const fn invalid() -> Self {
        Self {
            row: 0,
            column: 0,
            valid: false,
        }
    }

    /// Returns whether the index is valid.
    pub const fn is_valid(self) -> bool {
        self.valid
    }
}

/// Local copy of a VLC configuration option (`module_config_t`) backing an expert row.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleConfig {
    pub option_name: String,
    pub item_type: ConfigItemType,
    pub value: VlcValue,
    pub default_value: VlcValue,
}

impl ModuleConfig {
    /// Creates a new configuration entry with explicit current and default values.
    pub fn new(
        option_name: impl Into<String>,
        item_type: ConfigItemType,
        value: VlcValue,
        default_value: VlcValue,
    ) -> Self {
        Self {
            option_name: option_name.into(),
            item_type,
            value,
            default_value,
        }
    }
}

/// Row entry mirroring `ExpertPrefsTableItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct ExpertPrefsTableItem {
    name: String,
    displayed_value: String,
    title: String,
    description: String,
    cfg_item: ModuleConfig,
    matches_default: bool,
}

impl ExpertPrefsTableItem {
    /// Constructs a new expert preferences table item and computes derived display/default state.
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
            matches_default: false,
        };
        item.update_matches_default();
        item.update_value_display_string();
        item
    }

    /// Returns the configuration item type (`getType()`).
    pub const fn get_type(&self) -> ConfigItemType {
        self.cfg_item.item_type
    }

    /// Returns the table entry name (`NameField`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the pretty title for the info panel (`getTitle()`).
    pub fn get_title(&self) -> &str {
        &self.title
    }

    /// Returns the description for the info panel (`getDescription()`).
    pub fn get_description(&self) -> &str {
        &self.description
    }

    /// Returns an immutable reference to the underlying config item (`getConfig()`).
    pub const fn get_config(&self) -> &ModuleConfig {
        &self.cfg_item
    }

    /// Returns a mutable reference to the underlying config item.
    pub fn get_config_mut(&mut self) -> &mut ModuleConfig {
        &mut self.cfg_item
    }

    /// Returns the formatted value string shown in `ValueField`.
    pub fn displayed_value(&self) -> &str {
        &self.displayed_value
    }

    /// Returns the copyable value string (`CopyValueRole`), masked/omitted for passwords.
    pub fn copyable_value(&self) -> Option<String> {
        if self.cfg_item.item_type == ConfigItemType::Password {
            None
        } else {
            Some(format_vlc_value(&self.cfg_item.value, self.cfg_item.item_type))
        }
    }

    /// Returns whether the item currently matches its default value (`matchesDefault()`).
    pub const fn matches_default(&self) -> bool {
        self.matches_default
    }

    /// Recomputes `matches_default` from `cfg_item.value` and `cfg_item.default_value`.
    pub fn update_matches_default(&mut self) {
        self.matches_default = values_equal(&self.cfg_item.value, &self.cfg_item.default_value);
    }

    /// Recomputes `displayed_value` from `cfg_item.value`.
    pub fn update_value_display_string(&mut self) {
        self.displayed_value = if self.cfg_item.item_type == ConfigItemType::Password {
            match &self.cfg_item.value {
                VlcValue::String(s) if !s.is_empty() => "********".to_string(),
                _ => String::new(),
            }
        } else {
            format_vlc_value(&self.cfg_item.value, self.cfg_item.item_type)
        };
    }

    /// Case-insensitive or case-sensitive substring search across name, title, description, and value.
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

    /// Resets the item value back to `default_value`.
    pub fn set_to_default(&mut self) {
        self.cfg_item.value = self.cfg_item.default_value.clone();
        self.update_matches_default();
        self.update_value_display_string();
    }

    /// Toggles a boolean item's value.
    pub fn toggle_boolean(&mut self) -> VlcResult<()> {
        if self.cfg_item.item_type != ConfigItemType::Bool {
            return Err(VlcError::BadVar);
        }
        match self.cfg_item.value {
            VlcValue::Bool(b) => {
                self.cfg_item.value = VlcValue::Bool(!b);
                self.update_matches_default();
                self.update_value_display_string();
                Ok(())
            }
            _ => Err(VlcError::BadVar),
        }
    }
}

/// Table model mirroring `ExpertPrefsTableModel`.
#[derive(Debug, Clone, Default)]
pub struct ExpertPrefsTableModel {
    items: Vec<ExpertPrefsTableItem>,
    updated_rows: Vec<usize>,
    submitted_count: usize,
}

impl ExpertPrefsTableModel {
    /// Creates a table model from an initial list of expert preference items.
    pub fn new(items: Vec<ExpertPrefsTableItem>) -> Self {
        Self {
            items,
            updated_rows: Vec::new(),
            submitted_count: 0,
        }
    }

    /// Returns the number of rows in the model.
    pub fn row_count(&self) -> usize {
        self.items.len()
    }

    /// Returns the fixed column count (`EXPERT_PREFS_COLUMN_COUNT`).
    pub const fn column_count(&self) -> usize {
        EXPERT_PREFS_COLUMN_COUNT
    }

    /// Returns an immutable reference to the item at `row`.
    pub fn item_at(&self, row: usize) -> Option<&ExpertPrefsTableItem> {
        self.items.get(row)
    }

    /// Returns a mutable reference to the item at `row`.
    pub fn item_at_mut(&mut self, row: usize) -> Option<&mut ExpertPrefsTableItem> {
        self.items.get_mut(row)
    }

    /// Toggles a boolean item at `index` and records the row update.
    pub fn toggle_boolean(&mut self, index: ModelIndex) -> VlcResult<()> {
        if !index.is_valid() {
            return Err(VlcError::InvalidArg("invalid model index".into()));
        }
        let item = self
            .items
            .get_mut(index.row)
            .ok_or_else(|| VlcError::NotFound(format!("row {}", index.row)))?;
        item.toggle_boolean()?;
        self.notify_updated_row(index.row);
        Ok(())
    }

    /// Resets the item at `index` to its default value and records the row update.
    pub fn set_item_to_default(&mut self, index: ModelIndex) -> VlcResult<()> {
        if !index.is_valid() {
            return Err(VlcError::InvalidArg("invalid model index".into()));
        }
        let item = self
            .items
            .get_mut(index.row)
            .ok_or_else(|| VlcError::NotFound(format!("row {}", index.row)))?;
        item.set_to_default();
        self.notify_updated_row(index.row);
        Ok(())
    }

    /// Records a row notification (`notifyUpdatedRow`).
    pub fn notify_updated_row(&mut self, row: usize) {
        if row < self.items.len() {
            self.updated_rows.push(row);
        }
    }

    /// Returns the log of notified row indices.
    pub fn updated_rows(&self) -> &[usize] {
        &self.updated_rows
    }

    /// Commits pending model changes (`submit()`), returning the count of modified items.
    pub fn submit(&mut self) -> usize {
        let modified = self.items.iter().filter(|item| !item.matches_default()).count();
        self.submitted_count = self.submitted_count.saturating_add(1);
        modified
    }

    /// Returns how many times `submit()` has been invoked.
    pub const fn submit_count(&self) -> usize {
        self.submitted_count
    }

    /// Formats the display string for a specific cell `(row, field)`.
    pub fn display_data(&self, row: usize, field: ExpertPrefsField) -> Option<String> {
        let item = self.items.get(row)?;
        Some(match field {
            ExpertPrefsField::NameField => item.name().to_string(),
            ExpertPrefsField::StateField => {
                if item.matches_default() {
                    "default".to_string()
                } else {
                    "modified".to_string()
                }
            }
            ExpertPrefsField::TypeField => item.get_type().display_name().to_string(),
            ExpertPrefsField::ValueField => item.displayed_value().to_string(),
        })
    }
}

/// UI action descriptor mirroring `QAction` instances owned by `ExpertPrefsTable`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExpertPrefsAction {
    pub text: &'static str,
    pub enabled: bool,
}

impl ExpertPrefsAction {
    const fn new(text: &'static str) -> Self {
        Self {
            text,
            enabled: true,
        }
    }
}

/// Reason a context menu was requested (`QContextMenuEvent::Reason`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ContextMenuReason {
    Mouse,
    Keyboard,
    Other,
}

/// Event input for `ExpertPrefsTable::context_menu_event`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ContextMenuEvent {
    pub reason: ContextMenuReason,
    pub index_at_pos_valid: bool,
    pub global_x: i32,
    pub global_y: i32,
}

/// Context menu item entry produced by `ExpertPrefsTable::context_menu_event`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ContextMenuEntry {
    Action {
        id: ContextActionId,
        text: &'static str,
        enabled: bool,
    },
    Separator,
}

/// Identifier of each context menu action owned by `ExpertPrefsTable`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ContextActionId {
    Reset,
    Toggle,
    Modify,
    CopyName,
    CopyValue,
}

/// Snapshot of the context menu built for a valid row.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ContextMenuDescriptor {
    pub global_x: i32,
    pub global_y: i32,
    pub entries: Vec<ContextMenuEntry>,
}

/// Pending edit payload passed when interactively modifying an option.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigControl {
    pub option_name: String,
    pub item_type: ConfigItemType,
    pub pending_value: VlcValue,
}

impl ConfigControl {
    /// Creates a new control initialized with the item's current value.
    pub fn from_config(cfg: &ModuleConfig) -> Self {
        Self {
            option_name: cfg.option_name.clone(),
            item_type: cfg.item_type,
            pending_value: cfg.value.clone(),
        }
    }

    /// Updates the pending value held by the dialog control.
    pub fn set_pending_value(&mut self, value: VlcValue) -> VlcResult<()> {
        if !value_matches_type(&value, self.item_type) {
            return Err(VlcError::BadVar);
        }
        self.pending_value = value;
        Ok(())
    }

    /// Stores the pending value into `cfg` (`control->storeValue()`).
    pub fn store_value(&self, cfg: &mut ModuleConfig) -> VlcResult<()> {
        if !value_matches_type(&self.pending_value, cfg.item_type) {
            return Err(VlcError::BadVar);
        }
        cfg.value = self.pending_value.clone();
        Ok(())
    }
}

/// Sub-dialog state mirroring `ExpertPrefsEditDialog`.
#[derive(Debug, Clone, PartialEq)]
pub struct ExpertPrefsEditDialog {
    table_row: Option<usize>,
    control: Option<ConfigControl>,
    window_title: &'static str,
    window_role: &'static str,
    min_width: u32,
    min_height: u32,
    last_accepted: Option<bool>,
}

impl Default for ExpertPrefsEditDialog {
    fn default() -> Self {
        Self::new()
    }
}

impl ExpertPrefsEditDialog {
    /// Constructs a new reusable `ExpertPrefsEditDialog` with upstream window properties.
    pub const fn new() -> Self {
        Self {
            table_row: None,
            control: None,
            window_title: EXPERT_EDIT_DIALOG_TITLE,
            window_role: EXPERT_EDIT_DIALOG_ROLE,
            min_width: EXPERT_EDIT_DIALOG_MIN_WIDTH,
            min_height: EXPERT_EDIT_DIALOG_MIN_HEIGHT,
            last_accepted: None,
        }
    }

    /// Returns the window title (`"Set option value"`).
    pub const fn window_title(&self) -> &'static str {
        self.window_title
    }

    /// Returns the window role (`"vlc-preferences"`).
    pub const fn window_role(&self) -> &'static str {
        self.window_role
    }

    /// Returns `(min_width, min_height)` (`(380, 110)`).
    pub const fn minimum_size(&self) -> (u32, u32) {
        (self.min_width, self.min_height)
    }

    /// Attaches a `ConfigControl` and target row index (`setControl()`).
    pub fn set_control(&mut self, control: ConfigControl, table_row: usize) {
        self.table_row = Some(table_row);
        self.control = Some(control);
    }

    /// Returns a mutable reference to the active `ConfigControl`, if any.
    pub fn control_mut(&mut self) -> Option<&mut ConfigControl> {
        self.control.as_mut()
    }

    /// Returns whether a control is currently attached.
    pub const fn has_control(&self) -> bool {
        self.control.is_some()
    }

    /// Clears the active control and item reference (`clearControl()`).
    pub fn clear_control(&mut self) {
        self.control = None;
        self.table_row = None;
    }

    /// Commits the active control value to the table model and clears state (`accept()`).
    pub fn accept(&mut self, model: &mut ExpertPrefsTableModel) -> VlcResult<()> {
        let row = self
            .table_row
            .ok_or_else(|| VlcError::InvalidArg("no table item attached to dialog".into()))?;
        let control = self
            .control
            .take()
            .ok_or_else(|| VlcError::InvalidArg("no control attached to dialog".into()))?;

        let item = model
            .item_at_mut(row)
            .ok_or_else(|| VlcError::NotFound(format!("row {row}")))?;
        control.store_value(item.get_config_mut())?;
        item.update_matches_default();
        item.update_value_display_string();
        model.notify_updated_row(row);

        self.clear_control();
        self.last_accepted = Some(true);
        Ok(())
    }

    /// Discards the pending edit and clears state (`reject()`).
    pub fn reject(&mut self) {
        self.clear_control();
        self.last_accepted = Some(false);
    }

    /// Returns the result of the most recent `accept` (`Some(true)`) or `reject` (`Some(false)`).
    pub const fn last_accepted(&self) -> Option<bool> {
        self.last_accepted
    }
}

/// Interactive result supplied when modifying a non-boolean option.
#[derive(Debug, Clone, PartialEq)]
pub enum EditInput {
    /// Selected 24-bit RGB color (`0xRRGGBB`) from a color picker dialog.
    ColorRgb { r: u8, g: u8, b: u8 },
    /// Value entered via `ExpertPrefsEditDialog`.
    DialogAccept(VlcValue),
    /// User cancelled the color picker or `ExpertPrefsEditDialog`.
    Cancel,
}

/// Detailed preferences tree view mirroring `ExpertPrefsTable`.
#[derive(Debug, Clone)]
pub struct ExpertPrefsTable {
    model: ExpertPrefsTableModel,
    hidden_rows: Vec<bool>,
    current_index: Option<ModelIndex>,
    reset_action: ExpertPrefsAction,
    toggle_action: ExpertPrefsAction,
    modify_action: ExpertPrefsAction,
    copy_name_action: ExpertPrefsAction,
    copy_value_action: ExpertPrefsAction,
    expert_edit: ExpertPrefsEditDialog,
    clipboard: Option<String>,
}

impl ExpertPrefsTable {
    /// Constructs an `ExpertPrefsTable` bound to `model`.
    pub fn new(model: ExpertPrefsTableModel) -> Self {
        let row_count = model.row_count();
        Self {
            model,
            hidden_rows: vec![false; row_count],
            current_index: None,
            reset_action: ExpertPrefsAction::new("&Reset"),
            toggle_action: ExpertPrefsAction::new("&Toggle"),
            modify_action: ExpertPrefsAction::new("&Modify"),
            copy_name_action: ExpertPrefsAction::new("Copy &name"),
            copy_value_action: ExpertPrefsAction::new("Copy &value"),
            expert_edit: ExpertPrefsEditDialog::new(),
            clipboard: None,
        }
    }

    /// Returns an immutable reference to the underlying model (`myModel()`).
    pub const fn my_model(&self) -> &ExpertPrefsTableModel {
        &self.model
    }

    /// Returns a mutable reference to the underlying model (`myModel()`).
    pub fn my_model_mut(&mut self) -> &mut ExpertPrefsTableModel {
        &mut self.model
    }

    /// Returns an immutable reference to the reusable edit sub-dialog.
    pub const fn edit_dialog(&self) -> &ExpertPrefsEditDialog {
        &self.expert_edit
    }

    /// Applies all changes in the model (`applyAll()`).
    pub fn apply_all(&mut self) -> usize {
        self.model.submit()
    }

    /// Filters table rows by case-insensitive text and/or modified-only state (`filter()`).
    pub fn filter(&mut self, text: &str, modified_only: bool) {
        let text_nonempty = !text.is_empty();
        let row_count = self.model.row_count();
        if self.hidden_rows.len() != row_count {
            self.hidden_rows.resize(row_count, false);
        }

        for i in 0..row_count {
            if let Some(item) = self.model.item_at(i) {
                let hide = (modified_only && item.matches_default())
                    || (text_nonempty && !item.contains(text, false));
                self.hidden_rows[i] = hide;
            }
        }
    }

    /// Returns whether `row` is currently hidden by `filter()`.
    pub fn is_row_hidden(&self, row: usize) -> bool {
        self.hidden_rows.get(row).copied().unwrap_or(false)
    }

    /// Sets the currently selected model index.
    pub fn set_current_index(&mut self, index: Option<ModelIndex>) {
        self.current_index = index;
    }

    /// Returns the currently selected model index.
    pub const fn current_index(&self) -> Option<ModelIndex> {
        self.current_index
    }

    /// Returns the last text copied via `copy_item_name()` or `copy_item_value()`.
    pub fn clipboard_text(&self) -> Option<&str> {
        self.clipboard.as_deref()
    }

    /// Builds the context menu for `event` (`contextMenuEvent()`).
    ///
    /// Returns `None` if there is no valid non-hidden selection or if a mouse click
    /// occurred on empty space below the last item.
    pub fn context_menu_event(&mut self, event: &ContextMenuEvent) -> Option<ContextMenuDescriptor> {
        let index = self.current_index?;
        if !index.is_valid() || self.is_row_hidden(index.row) {
            return None;
        }
        if event.reason == ContextMenuReason::Mouse && !event.index_at_pos_valid {
            return None;
        }

        let item = self.model.item_at(index.row)?;
        let is_bool = item.get_type().is_bool();
        let is_password = item.get_type() == ConfigItemType::Password;
        let is_default = item.matches_default();

        self.copy_value_action.enabled = !is_password;
        self.reset_action.enabled = !is_default;

        let mut entries = Vec::with_capacity(7);
        if is_bool {
            entries.push(ContextMenuEntry::Action {
                id: ContextActionId::Toggle,
                text: self.toggle_action.text,
                enabled: self.toggle_action.enabled,
            });
        } else {
            entries.push(ContextMenuEntry::Action {
                id: ContextActionId::Modify,
                text: self.modify_action.text,
                enabled: self.modify_action.enabled,
            });
        }
        entries.push(ContextMenuEntry::Separator);
        entries.push(ContextMenuEntry::Action {
            id: ContextActionId::CopyName,
            text: self.copy_name_action.text,
            enabled: self.copy_name_action.enabled,
        });
        entries.push(ContextMenuEntry::Action {
            id: ContextActionId::CopyValue,
            text: self.copy_value_action.text,
            enabled: self.copy_value_action.enabled,
        });
        entries.push(ContextMenuEntry::Separator);
        entries.push(ContextMenuEntry::Action {
            id: ContextActionId::Reset,
            text: self.reset_action.text,
            enabled: self.reset_action.enabled,
        });

        Some(ContextMenuDescriptor {
            global_x: event.global_x,
            global_y: event.global_y,
            entries,
        })
    }

    /// Resets the currently selected item to its default value (`resetItem()`).
    pub fn reset_item(&mut self) -> VlcResult<()> {
        let Some(index) = self.current_index else {
            return Ok(());
        };
        if !index.is_valid() {
            return Ok(());
        }
        self.model.set_item_to_default(index)
    }

    /// Toggles the currently selected boolean item (`toggleItem()`).
    pub fn toggle_item(&mut self) -> VlcResult<()> {
        let Some(index) = self.current_index else {
            return Ok(());
        };
        self.toggle_item_private(index)
    }

    /// Toggles a boolean item at `index` (`toggleItemPrivate()`).
    pub fn toggle_item_private(&mut self, index: ModelIndex) -> VlcResult<()> {
        if !index.is_valid() {
            return Ok(());
        }
        self.model.toggle_boolean(index)
    }

    /// Modifies the currently selected item using `input` (`modifyItem()`).
    pub fn modify_item(&mut self, input: EditInput) -> VlcResult<()> {
        let Some(index) = self.current_index else {
            return Ok(());
        };
        if !index.is_valid() {
            return Ok(());
        }
        self.modify_item_private(index, input)
    }

    /// Modifies the item at `index` (`modifyItemPrivate()`).
    ///
    /// For `ConfigItemType::Rgb`, applies the selected 24-bit RGB integer directly
    /// without opening `ExpertPrefsEditDialog`, matching upstream behavior.
    /// For all other types, routes through `ExpertPrefsEditDialog`.
    pub fn modify_item_private(&mut self, index: ModelIndex, input: EditInput) -> VlcResult<()> {
        if !index.is_valid() {
            return Err(VlcError::InvalidArg("invalid model index".into()));
        }
        let item_type = self
            .model
            .item_at(index.row)
            .ok_or_else(|| VlcError::NotFound(format!("row {}", index.row)))?
            .get_type();

        if item_type == ConfigItemType::Rgb {
            if let EditInput::ColorRgb { r, g, b } = input {
                let rgb = ((r as i64) << 16) + ((g as i64) << 8) + (b as i64);
                let item = self
                    .model
                    .item_at_mut(index.row)
                    .ok_or_else(|| VlcError::NotFound(format!("row {}", index.row)))?;
                item.get_config_mut().value = VlcValue::Int(rgb);
                item.update_matches_default();
                item.update_value_display_string();
                self.model.notify_updated_row(index.row);
            }
            return Ok(());
        }

        let control = {
            let item = self
                .model
                .item_at(index.row)
                .ok_or_else(|| VlcError::NotFound(format!("row {}", index.row)))?;
            ConfigControl::from_config(item.get_config())
        };
        self.expert_edit.set_control(control, index.row);

        match input {
            EditInput::DialogAccept(value) => {
                if let Some(ctrl) = self.expert_edit.control_mut() {
                    if let Err(err) = ctrl.set_pending_value(value) {
                        self.expert_edit.reject();
                        return Err(err);
                    }
                }
                self.expert_edit.accept(&mut self.model)
            }
            EditInput::Cancel => {
                self.expert_edit.reject();
                Ok(())
            }
            EditInput::ColorRgb { .. } => {
                self.expert_edit.reject();
                Err(VlcError::BadVar)
            }
        }
    }

    /// Copies the currently selected item's name into the clipboard (`copyItemName()`).
    pub fn copy_item_name(&mut self) -> Option<&str> {
        let index = self.current_index?;
        if !index.is_valid() {
            return None;
        }
        let name = self
            .model
            .display_data(index.row, ExpertPrefsField::NameField)?;
        self.clipboard = Some(name);
        self.clipboard.as_deref()
    }

    /// Copies the currently selected item's value into the clipboard (`copyItemValue()`).
    pub fn copy_item_value(&mut self) -> Option<&str> {
        let index = self.current_index?;
        if !index.is_valid() {
            return None;
        }
        let value = self.model.item_at(index.row)?.copyable_value()?;
        self.clipboard = Some(value);
        self.clipboard.as_deref()
    }

    /// Handles double-click on `index` (`doubleClicked()`).
    ///
    /// Boolean options toggle immediately; non-boolean options invoke `modify_item_private`.
    pub fn double_clicked(
        &mut self,
        index: ModelIndex,
        input: Option<EditInput>,
    ) -> VlcResult<()> {
        if !index.is_valid() {
            return Err(VlcError::InvalidArg("invalid model index".into()));
        }
        let is_bool = self
            .model
            .item_at(index.row)
            .ok_or_else(|| VlcError::NotFound(format!("row {}", index.row)))?
            .get_type()
            .is_bool();

        if is_bool {
            self.toggle_item_private(index)
        } else {
            self.modify_item_private(index, input.unwrap_or(EditInput::Cancel))
        }
    }
}

impl fmt::Display for ConfigItemType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

fn values_equal(a: &VlcValue, b: &VlcValue) -> bool {
    match (a, b) {
        (VlcValue::Float(x), VlcValue::Float(y)) => (x - y).abs() <= f32::EPSILON,
        _ => a == b,
    }
}

fn value_matches_type(value: &VlcValue, item_type: ConfigItemType) -> bool {
    match item_type {
        ConfigItemType::Bool => matches!(value, VlcValue::Bool(_)),
        ConfigItemType::Int | ConfigItemType::Rgb => matches!(value, VlcValue::Int(_)),
        ConfigItemType::Float => matches!(value, VlcValue::Float(_)),
        ConfigItemType::String
        | ConfigItemType::Password
        | ConfigItemType::Module
        | ConfigItemType::ModuleList
        | ConfigItemType::File
        | ConfigItemType::Directory
        | ConfigItemType::Font => matches!(value, VlcValue::String(_)),
        ConfigItemType::Unknown => true,
    }
}

fn format_vlc_value(value: &VlcValue, item_type: ConfigItemType) -> String {
    match (value, item_type) {
        (VlcValue::Bool(b), _) => if *b { "true" } else { "false" }.to_string(),
        (VlcValue::Int(i), ConfigItemType::Rgb) => format!("#{:06X}", (*i as u32) & 0x00FF_FFFF),
        (VlcValue::Int(i), _) => i.to_string(),
        (VlcValue::Float(f), _) => format!("{f}"),
        (VlcValue::String(s), _) => s.clone(),
        (VlcValue::Coords { x, y }, _) => format!("{x},{y}"),
        (VlcValue::Void, _) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_table() -> ExpertPrefsTable {
        let items = vec![
            ExpertPrefsTableItem::new(
                ModuleConfig::new(
                    "fullscreen",
                    ConfigItemType::Bool,
                    VlcValue::Bool(false),
                    VlcValue::Bool(false),
                ),
                "core/fullscreen",
                "Fullscreen video output",
                "Start video in fullscreen",
            ),
            ExpertPrefsTableItem::new(
                ModuleConfig::new(
                    "osd-color",
                    ConfigItemType::Rgb,
                    VlcValue::Int(0xFFFFFF),
                    VlcValue::Int(0xFFFFFF),
                ),
                "osd/osd-color",
                "OSD color",
                "Color for on-screen display",
            ),
            ExpertPrefsTableItem::new(
                ModuleConfig::new(
                    "http-pwd",
                    ConfigItemType::Password,
                    VlcValue::String("secret".into()),
                    VlcValue::String(String::new()),
                ),
                "http/http-pwd",
                "HTTP password",
                "Authentication secret",
            ),
            ExpertPrefsTableItem::new(
                ModuleConfig::new(
                    "network-caching",
                    ConfigItemType::Int,
                    VlcValue::Int(1000),
                    VlcValue::Int(1000),
                ),
                "core/network-caching",
                "Network caching (ms)",
                "Caching value for network streams",
            ),
        ];
        ExpertPrefsTable::new(ExpertPrefsTableModel::new(items))
    }

    #[test]
    fn filter_by_text_and_modified_only() {
        let mut table = sample_table();
        table.filter("", true);
        assert!(table.is_row_hidden(0));
        assert!(table.is_row_hidden(1));
        assert!(!table.is_row_hidden(2));
        assert!(table.is_row_hidden(3));

        table.filter("caching", false);
        assert!(table.is_row_hidden(0));
        assert!(table.is_row_hidden(1));
        assert!(table.is_row_hidden(2));
        assert!(!table.is_row_hidden(3));
    }

    #[test]
    fn double_click_toggle_copy_and_reset() {
        let mut table = sample_table();
        let idx0 = ModelIndex::new(0, 0);
        table.set_current_index(Some(idx0));

        table.double_clicked(idx0, None).unwrap();
        assert!(!table.my_model().item_at(0).unwrap().matches_default());
        assert_eq!(table.copy_item_name(), Some("core/fullscreen"));
        assert_eq!(table.copy_item_value(), Some("true"));

        table.reset_item().unwrap();
        assert!(table.my_model().item_at(0).unwrap().matches_default());
        assert_eq!(table.apply_all(), 1); // only http-pwd remains modified
    }

    #[test]
    fn modify_rgb_and_edit_dialog_accept_reject() {
        let mut table = sample_table();

        // RGB direct edit bypasses dialog and packs (r<<16)+(g<<8)+b
        let rgb_idx = ModelIndex::new(1, 0);
        table
            .modify_item_private(rgb_idx, EditInput::ColorRgb { r: 0x12, g: 0x34, b: 0x56 })
            .unwrap();
        let rgb_item = table.my_model().item_at(1).unwrap();
        assert_eq!(rgb_item.get_config().value, VlcValue::Int(0x123456));
        assert_eq!(rgb_item.displayed_value(), "#123456");
        assert!(!rgb_item.matches_default());

        // Int edit via ExpertPrefsEditDialog accept & reject
        let int_idx = ModelIndex::new(3, 0);
        table
            .modify_item_private(int_idx, EditInput::Cancel)
            .unwrap();
        assert_eq!(table.edit_dialog().last_accepted(), Some(false));
        assert!(table.my_model().item_at(3).unwrap().matches_default());

        table
            .modify_item_private(int_idx, EditInput::DialogAccept(VlcValue::Int(2500)))
            .unwrap();
        assert_eq!(table.edit_dialog().last_accepted(), Some(true));
        assert_eq!(
            table.my_model().item_at(3).unwrap().get_config().value,
            VlcValue::Int(2500)
        );
        assert_eq!(table.edit_dialog().window_title(), EXPERT_EDIT_DIALOG_TITLE);
        assert_eq!(table.edit_dialog().minimum_size(), (380, 110));
    }

    #[test]
    fn context_menu_respects_bool_password_and_empty_space() {
        let mut table = sample_table();

        // Mouse click on empty space below items yields None
        table.set_current_index(Some(ModelIndex::new(0, 0)));
        assert!(
            table
                .context_menu_event(&ContextMenuEvent {
                    reason: ContextMenuReason::Mouse,
                    index_at_pos_valid: false,
                    global_x: 10,
                    global_y: 20,
                })
                .is_none()
        );

        // Password row disables copy_value and enables reset (since modified)
        table.set_current_index(Some(ModelIndex::new(2, 0)));
        let menu = table
            .context_menu_event(&ContextMenuEvent {
                reason: ContextMenuReason::Keyboard,
                index_at_pos_valid: false,
                global_x: 50,
                global_y: 60,
            })
            .expect("keyboard context menu on valid row");

        assert!(menu.entries.contains(&ContextMenuEntry::Action {
            id: ContextActionId::Modify,
            text: "&Modify",
            enabled: true,
        }));
        assert!(menu.entries.contains(&ContextMenuEntry::Action {
            id: ContextActionId::CopyValue,
            text: "Copy &value",
            enabled: false,
        }));
        assert!(menu.entries.contains(&ContextMenuEntry::Action {
            id: ContextActionId::Reset,
            text: "&Reset",
            enabled: true,
        }));
        assert_eq!(table.copy_item_value(), None);
    }
}
