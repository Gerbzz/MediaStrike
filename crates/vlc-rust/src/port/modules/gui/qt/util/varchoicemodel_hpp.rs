//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/varchoicemodel.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/util/varchoicemodel.hpp` (and paired implementation semantics
//!   from `modules/gui/qt/util/varchoicemodel.cpp` and `varcommon_p.hpp`)
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides `VlcVarChoiceModel`, an abstract list model backed by a VLC object variable
//! carrying the `VLC_VAR_HASCHOICE` flag and one of the supported value classes
//! (`VLC_VAR_BOOL`, `VLC_VAR_INTEGER`, `VLC_VAR_STRING`, `VLC_VAR_FLOAT`).

#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

// ---------------------------------------------------------------------------
// VLC variable flags, classes, and list actions (`vlc_variables.h`)
// ---------------------------------------------------------------------------

/// Mask for the base variable type (`VLC_VAR_TYPE`).
pub const VLC_VAR_TYPE: u32 = 0x00ff;
/// Mask for the variable value class (`VLC_VAR_CLASS`).
pub const VLC_VAR_CLASS: u32 = 0x00f0;
/// Mask for variable additive flags (`VLC_VAR_FLAGS`).
pub const VLC_VAR_FLAGS: u32 = 0xff00;

/// Boolean variable class (`VLC_VAR_BOOL`).
pub const VLC_VAR_BOOL: u32 = 0x0020;
/// 64-bit integer variable class (`VLC_VAR_INTEGER`).
pub const VLC_VAR_INTEGER: u32 = 0x0030;
/// UTF-8 string variable class (`VLC_VAR_STRING`).
pub const VLC_VAR_STRING: u32 = 0x0040;
/// Single-precision float variable class (`VLC_VAR_FLOAT`).
pub const VLC_VAR_FLOAT: u32 = 0x0050;

/// Flag indicating the variable maintains a choice list (`VLC_VAR_HASCHOICE`).
pub const VLC_VAR_HASCHOICE: u32 = 0x0100;

/// Variable change action: add a choice entry (`VLC_VAR_ADDCHOICE`).
pub const VLC_VAR_ADDCHOICE: i32 = 0x0020;
/// Variable change action: delete a choice entry (`VLC_VAR_DELCHOICE`).
pub const VLC_VAR_DELCHOICE: i32 = 0x0021;
/// Variable change action: clear all choice entries (`VLC_VAR_CLEARCHOICES`).
pub const VLC_VAR_CLEARCHOICES: i32 = 0x0022;
/// Variable change action: query all choice entries (`VLC_VAR_GETCHOICES`).
pub const VLC_VAR_GETCHOICES: i32 = 0x0024;

// ---------------------------------------------------------------------------
// Qt list model roles, item flags, and signals
// ---------------------------------------------------------------------------

/// Item data roles exposed by `VlcVarChoiceModel` (mirroring `Qt::ItemDataRole`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum ItemRole {
    /// Textual title for display (`Qt::DisplayRole = 0`).
    DisplayRole = 0,
    /// Editable value role (`Qt::EditRole = 2`).
    EditRole = 2,
    /// Boolean selection/checked state (`Qt::CheckStateRole = 10`).
    CheckStateRole = 10,
}

impl ItemRole {
    /// Converts a raw integer role identifier to an `ItemRole`.
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::DisplayRole),
            2 => Some(Self::EditRole),
            10 => Some(Self::CheckStateRole),
            _ => None,
        }
    }
}

/// Bitflag wrapper mirroring `Qt::ItemFlags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ItemFlags(pub u32);

impl ItemFlags {
    /// Empty item flags (`Qt::NoItemFlags`).
    pub const NO_ITEM_FLAGS: Self = Self(0);
    /// Item can be checked/unchecked by the user (`Qt::ItemIsUserCheckable`).
    pub const ITEM_IS_USER_CHECKABLE: Self = Self(0x0010);

    /// Returns `true` if `flag` is set.
    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }
}

/// Variable list callback actions (`VLC_VAR_*CHOICE*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VarListAction {
    AddChoice,
    DelChoice,
    ClearChoices,
    Other(i32),
}

impl VarListAction {
    /// Converts a raw `int action` into a `VarListAction`.
    pub const fn from_raw(raw: i32) -> Self {
        match raw {
            VLC_VAR_ADDCHOICE => Self::AddChoice,
            VLC_VAR_DELCHOICE => Self::DelChoice,
            VLC_VAR_CLEARCHOICES => Self::ClearChoices,
            other => Self::Other(other),
        }
    }

    /// Converts back to the upstream C integer action code.
    pub const fn to_raw(self) -> i32 {
        match self {
            Self::AddChoice => VLC_VAR_ADDCHOICE,
            Self::DelChoice => VLC_VAR_DELCHOICE,
            Self::ClearChoices => VLC_VAR_CLEARCHOICES,
            Self::Other(code) => code,
        }
    }
}

/// Supported VLC variable classes for choice models.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VarClass {
    Bool,
    Integer,
    String,
    Float,
}

impl VarClass {
    /// Extracts the `VLC_VAR_CLASS` from a `var_Type()` bitmask if supported.
    pub const fn from_var_type(var_type: u32) -> Option<Self> {
        match var_type & VLC_VAR_CLASS {
            VLC_VAR_BOOL => Some(Self::Bool),
            VLC_VAR_INTEGER => Some(Self::Integer),
            VLC_VAR_STRING => Some(Self::String),
            VLC_VAR_FLOAT => Some(Self::Float),
            _ => None,
        }
    }
}

/// Data returned by [`VlcVarChoiceModel::data`].
#[derive(Debug, Clone, PartialEq)]
pub enum ModelData {
    /// Display string (`DisplayRole`).
    Display(String),
    /// Check state boolean (`CheckStateRole`).
    Checked(bool),
}

impl ModelData {
    /// Extracts the boolean check state if this datum represents a check state or bool.
    pub const fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Checked(b) => Some(*b),
            Self::Display(_) => None,
        }
    }

    /// Extracts the display string if present.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Display(s) => Some(s.as_str()),
            Self::Checked(_) => None,
        }
    }
}

/// Model change signals emitted by `VlcVarChoiceModel` (mirroring `QAbstractListModel`
/// and `VLCVarChoiceModel` signals).
#[derive(Debug, Clone, PartialEq)]
pub enum ModelSignal {
    ModelAboutToBeReset,
    ModelReset,
    RowsAboutToBeInserted { first: usize, last: usize },
    RowsInserted { first: usize, last: usize },
    RowsAboutToBeRemoved { first: usize, last: usize },
    RowsRemoved { first: usize, last: usize },
    DataChanged {
        top_left: usize,
        bottom_right: usize,
        roles: Vec<ItemRole>,
    },
    HasCurrentChanged(bool),
    DataUpdated {
        object_id: u64,
        old_value: Option<VlcValue>,
        new_value: Option<VlcValue>,
    },
    ListUpdated {
        object_id: u64,
        action: VarListAction,
        value: Option<VlcValue>,
    },
}

/// A single choice entry returned by `var_get_choices` (`VLC_VAR_GETCHOICES`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVarChoice {
    pub value: VlcValue,
    pub title: Option<String>,
}

impl VlcVarChoice {
    pub fn new(value: VlcValue, title: Option<String>) -> Self {
        Self { value, title }
    }
}

/// Callback handle identifier returned upon registering variable/list callbacks.
pub type CallbackToken = u64;

/// Trait abstracting a held VLC object and its variable store (pure-Rust equivalent
/// of `VLCObjectHolder` + `var_*` C APIs).
pub trait VarChoiceObject: Send + Sync {
    /// Unique object identity (mirrors `vlc_object_t *` pointer identity).
    fn object_id(&self) -> u64;

    /// Returns the variable type and flags (`var_Type`).
    fn var_type(&self, var_name: &str) -> Option<u32>;

    /// Reads the current variable value (`var_Get`).
    fn var_get(&self, var_name: &str) -> VlcResult<VlcValue>;

    /// Writes a new variable value (`var_Set*`).
    fn var_set(&self, var_name: &str, value: VlcValue) -> VlcResult<()>;

    /// Retrieves the choice list (`var_Change(..., VLC_VAR_GETCHOICES, ...)`).
    fn var_get_choices(&self, var_name: &str) -> VlcResult<Vec<VlcVarChoice>>;

    /// Increments the variable reference count (`var_Create`).
    fn var_create(&self, var_name: &str, var_type: u32) -> VlcResult<()>;

    /// Decrements the variable reference count (`var_Destroy`).
    fn var_destroy(&self, var_name: &str);

    /// Registers a variable value-change callback (`var_AddCallback`).
    fn var_add_callback(&self, var_name: &str) -> CallbackToken;

    /// Removes a variable value-change callback (`var_DelCallback`).
    fn var_del_callback(&self, var_name: &str, token: CallbackToken);

    /// Registers a choice-list change callback (`var_AddListCallback`).
    fn var_add_list_callback(&self, var_name: &str) -> CallbackToken;

    /// Removes a choice-list change callback (`var_DelListCallback`).
    fn var_del_list_callback(&self, var_name: &str, token: CallbackToken);
}

// ---------------------------------------------------------------------------
// Reference in-memory VLC object holder for standalone/pure-Rust usage
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct VarRecord {
    var_type: u32,
    value: VlcValue,
    choices: Vec<VlcVarChoice>,
    refcount: usize,
    value_callbacks: Vec<CallbackToken>,
    list_callbacks: Vec<CallbackToken>,
}

/// Safe, thread-safe pure-Rust implementation of a VLC variable-bearing object.
#[derive(Debug)]
pub struct InMemoryVarObject {
    id: u64,
    vars: Mutex<HashMap<String, VarRecord>>,
    next_token: AtomicU64,
}

static NEXT_OBJECT_ID: AtomicU64 = AtomicU64::new(1);

impl Default for InMemoryVarObject {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryVarObject {
    /// Creates a new variable-bearing object with a unique identity.
    pub fn new() -> Self {
        Self {
            id: NEXT_OBJECT_ID.fetch_add(1, Ordering::Relaxed),
            vars: Mutex::new(HashMap::new()),
            next_token: AtomicU64::new(1),
        }
    }

    /// Defines or replaces a variable with initial value and choice list.
    pub fn define_var(
        &self,
        var_name: impl Into<String>,
        var_type: u32,
        initial_value: VlcValue,
        choices: Vec<VlcVarChoice>,
    ) {
        let mut guard = self.vars.lock().unwrap_or_else(|e| e.into_inner());
        guard.insert(
            var_name.into(),
            VarRecord {
                var_type,
                value: initial_value,
                choices,
                refcount: 1,
                value_callbacks: Vec::new(),
                list_callbacks: Vec::new(),
            },
        );
    }

    /// Returns the current reference count of `var_name`, if present.
    pub fn var_refcount(&self, var_name: &str) -> Option<usize> {
        let guard = self.vars.lock().unwrap_or_else(|e| e.into_inner());
        guard.get(var_name).map(|r| r.refcount)
    }

    /// Returns `(value_cb_count, list_cb_count)` registered on `var_name`.
    pub fn callback_counts(&self, var_name: &str) -> (usize, usize) {
        let guard = self.vars.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .get(var_name)
            .map(|r| (r.value_callbacks.len(), r.list_callbacks.len()))
            .unwrap_or((0, 0))
    }
}

impl VarChoiceObject for InMemoryVarObject {
    fn object_id(&self) -> u64 {
        self.id
    }

    fn var_type(&self, var_name: &str) -> Option<u32> {
        let guard = self.vars.lock().unwrap_or_else(|e| e.into_inner());
        guard.get(var_name).map(|r| r.var_type)
    }

    fn var_get(&self, var_name: &str) -> VlcResult<VlcValue> {
        let guard = self.vars.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .get(var_name)
            .map(|r| r.value.clone())
            .ok_or(VlcError::NoVar)
    }

    fn var_set(&self, var_name: &str, value: VlcValue) -> VlcResult<()> {
        let mut guard = self.vars.lock().unwrap_or_else(|e| e.into_inner());
        let record = guard.get_mut(var_name).ok_or(VlcError::NoVar)?;
        match (VarClass::from_var_type(record.var_type), &value) {
            (Some(VarClass::Bool), VlcValue::Bool(_))
            | (Some(VarClass::Integer), VlcValue::Int(_))
            | (Some(VarClass::String), VlcValue::String(_))
            | (Some(VarClass::Float), VlcValue::Float(_)) => {
                record.value = value;
                Ok(())
            }
            _ => Err(VlcError::BadVar),
        }
    }

    fn var_get_choices(&self, var_name: &str) -> VlcResult<Vec<VlcVarChoice>> {
        let guard = self.vars.lock().unwrap_or_else(|e| e.into_inner());
        let record = guard.get(var_name).ok_or(VlcError::NoVar)?;
        if (record.var_type & VLC_VAR_HASCHOICE) == 0 {
            return Err(VlcError::BadVar);
        }
        Ok(record.choices.clone())
    }

    fn var_create(&self, var_name: &str, var_type: u32) -> VlcResult<()> {
        let mut guard = self.vars.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(record) = guard.get_mut(var_name) {
            record.refcount = record.refcount.saturating_add(1);
            return Ok(());
        }
        let default_val = match VarClass::from_var_type(var_type) {
            Some(VarClass::Bool) => VlcValue::Bool(false),
            Some(VarClass::Integer) => VlcValue::Int(0),
            Some(VarClass::String) => VlcValue::String(String::new()),
            Some(VarClass::Float) => VlcValue::Float(0.0),
            None => VlcValue::Void,
        };
        guard.insert(
            var_name.to_string(),
            VarRecord {
                var_type,
                value: default_val,
                choices: Vec::new(),
                refcount: 1,
                value_callbacks: Vec::new(),
                list_callbacks: Vec::new(),
            },
        );
        Ok(())
    }

    fn var_destroy(&self, var_name: &str) {
        let mut guard = self.vars.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(record) = guard.get_mut(var_name) {
            record.refcount = record.refcount.saturating_sub(1);
            if record.refcount == 0 {
                guard.remove(var_name);
            }
        }
    }

    fn var_add_callback(&self, var_name: &str) -> CallbackToken {
        let token = self.next_token.fetch_add(1, Ordering::Relaxed);
        let mut guard = self.vars.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(record) = guard.get_mut(var_name) {
            record.value_callbacks.push(token);
        }
        token
    }

    fn var_del_callback(&self, var_name: &str, token: CallbackToken) {
        let mut guard = self.vars.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(record) = guard.get_mut(var_name) {
            record.value_callbacks.retain(|&t| t != token);
        }
    }

    fn var_add_list_callback(&self, var_name: &str) -> CallbackToken {
        let token = self.next_token.fetch_add(1, Ordering::Relaxed);
        let mut guard = self.vars.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(record) = guard.get_mut(var_name) {
            record.list_callbacks.push(token);
        }
        token
    }

    fn var_del_list_callback(&self, var_name: &str, token: CallbackToken) {
        let mut guard = self.vars.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(record) = guard.get_mut(var_name) {
            record.list_callbacks.retain(|&t| t != token);
        }
    }
}

// ---------------------------------------------------------------------------
// VlcVarChoiceModel
// ---------------------------------------------------------------------------

/// Constructs an abstract list model from a VLC variable carrying `VLC_VAR_HASCHOICE`
/// and a value class among `bool`, `int`, `float`, or `string`.
///
/// Available roles are [`ItemRole::DisplayRole`] and [`ItemRole::CheckStateRole`].
pub struct VlcVarChoiceModel {
    object: Option<Arc<dyn VarChoiceObject>>,
    var_type: u32,
    var_name: String,

    values: Vec<VlcValue>,
    titles: Vec<String>,
    current: isize,

    value_cb_token: Option<CallbackToken>,
    list_cb_token: Option<CallbackToken>,

    signals: Vec<ModelSignal>,
}

impl VlcVarChoiceModel {
    /// Creates a new `VlcVarChoiceModel` observing `var_name` on `object` (which may be `None`).
    pub fn new(object: Option<Arc<dyn VarChoiceObject>>, var_name: impl Into<String>) -> Self {
        let mut model = Self {
            object: None,
            var_type: 0,
            var_name: var_name.into(),
            values: Vec::new(),
            titles: Vec::new(),
            current: -1,
            value_cb_token: None,
            list_cb_token: None,
            signals: Vec::new(),
        };
        let _ = model.reset_object(object);
        model
    }

    /// Returns the observed variable name.
    pub fn var_name(&self) -> &str {
        &self.var_name
    }

    /// Returns the raw VLC variable type and flags of the active variable.
    pub const fn var_type(&self) -> u32 {
        self.var_type
    }

    /// Returns the currently attached object ID, if any.
    pub fn object_id(&self) -> Option<u64> {
        self.object.as_ref().map(|obj| obj.object_id())
    }

    /// Drains and returns accumulated model signals since the previous drain.
    pub fn drain_signals(&mut self) -> Vec<ModelSignal> {
        std::mem::take(&mut self.signals)
    }

    /// Returns a read-only view of accumulated signals.
    pub fn signals(&self) -> &[ModelSignal] {
        &self.signals
    }

    /// Returns item flags for the list entries (`ItemIsUserCheckable`).
    pub const fn flags(&self, _row: usize) -> ItemFlags {
        ItemFlags::ITEM_IS_USER_CHECKABLE
    }

    /// Returns the role name mapping exposed to QML/UI bindings.
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut roles = HashMap::new();
        roles.insert(ItemRole::DisplayRole as i32, "display");
        roles.insert(ItemRole::CheckStateRole as i32, "checked");
        roles
    }

    /// Returns the number of choices in the model (0 when detached).
    pub fn row_count(&self) -> usize {
        if self.object.is_none() {
            return 0;
        }
        self.values.len()
    }

    /// Queries item data for `row` and `role`.
    pub fn data(&self, row: usize, role: ItemRole) -> Option<ModelData> {
        self.object.as_ref()?;
        if row >= self.values.len() {
            return None;
        }
        match role {
            ItemRole::DisplayRole => Some(ModelData::Display(self.titles[row].clone())),
            ItemRole::CheckStateRole => Some(ModelData::Checked(row as isize == self.current)),
            ItemRole::EditRole => None,
        }
    }

    /// Sets item data for `row` and `role`. Only `CheckStateRole` with `true` updates
    /// the underlying VLC variable.
    pub fn set_data(&mut self, row: usize, checked: bool, role: ItemRole) -> bool {
        let Some(object) = self.object.as_ref() else {
            return false;
        };
        if role != ItemRole::CheckStateRole || row >= self.values.len() {
            return false;
        }
        // Only update the variable when selecting an entry.
        if !checked {
            return false;
        }

        let Some(var_class) = VarClass::from_var_type(self.var_type) else {
            return false;
        };
        let value = match (var_class, &self.values[row]) {
            (VarClass::String, VlcValue::String(s)) => VlcValue::String(s.clone()),
            (VarClass::Integer, VlcValue::Int(i)) => VlcValue::Int(*i),
            (VarClass::Float, VlcValue::Float(f)) => VlcValue::Float(*f),
            (VarClass::Bool, VlcValue::Bool(b)) => VlcValue::Bool(*b),
            _ => return false,
        };

        object.var_set(&self.var_name, value).is_ok()
    }

    /// Convenience helper matching `Q_INVOKABLE void toggleIndex(int index)`.
    pub fn toggle_index(&mut self, index: isize) -> bool {
        if index < 0 {
            return false;
        }
        self.set_data(index as usize, true, ItemRole::CheckStateRole)
    }

    /// Changes the observed object.
    ///
    /// Returns `Ok(true)` if `object` is `None` or has the observed variable with
    /// `VLC_VAR_HASCHOICE` and a supported type, `Ok(false)` if the variable is missing
    /// or unsupported, or `Err` if querying the variable choices/value fails.
    pub fn reset_object(&mut self, object: Option<Arc<dyn VarChoiceObject>>) -> VlcResult<bool> {
        self.signals.push(ModelSignal::ModelAboutToBeReset);

        self.detach_current_object();

        self.values.clear();
        self.titles.clear();

        let Some(obj) = object else {
            self.finish_empty_reset(true);
            return Ok(true);
        };

        let Some(var_type) = obj.var_type(&self.var_name) else {
            self.finish_empty_reset(true);
            return Ok(false);
        };
        self.var_type = var_type;

        // We only handle variables with choice here.
        if (self.var_type & VLC_VAR_HASCHOICE) == 0 {
            self.finish_empty_reset(false);
            return Ok(false);
        }

        if VarClass::from_var_type(self.var_type).is_none() {
            self.finish_empty_reset(false);
            return Ok(false);
        }

        let choices = match obj.var_get_choices(&self.var_name) {
            Ok(c) => c,
            Err(err) => {
                self.finish_empty_reset(false);
                return Err(err);
            }
        };

        let current_raw = match obj.var_get(&self.var_name) {
            Ok(v) => v,
            Err(err) => {
                self.finish_empty_reset(false);
                return Err(err);
            }
        };
        let current_var = self.vlc_val_to_variant(&current_raw);

        let mut new_current: isize = -1;
        for choice in choices {
            let Some(var) = self.vlc_val_to_variant(&choice.value) else {
                continue;
            };
            let idx = self.values.len() as isize;
            if current_var.as_ref() == Some(&var) {
                new_current = idx;
            }
            let title = match choice.title {
                Some(t) => t,
                None => self.vlc_val_to_string(&choice.value),
            };
            self.values.push(var);
            self.titles.push(title);
        }

        if self.current != new_current {
            self.current = new_current;
            self.signals
                .push(ModelSignal::HasCurrentChanged(new_current != -1));
        }

        obj.var_create(&self.var_name, self.var_type)?;
        let value_token = obj.var_add_callback(&self.var_name);
        let list_token = obj.var_add_list_callback(&self.var_name);
        self.value_cb_token = Some(value_token);
        self.list_cb_token = Some(list_token);
        self.object = Some(obj);

        self.signals.push(ModelSignal::ModelReset);
        Ok(true)
    }

    /// Returns `true` if a choice matching the variable's current value is selected.
    pub const fn has_current(&self) -> bool {
        self.current != -1
    }

    /// Returns the index of the currently selected row, or `-1` when none matches.
    pub const fn current_row(&self) -> isize {
        self.current
    }

    /// Entry point mirroring `VLCVarChoiceModel::on_variable_callback`.
    pub fn on_variable_callback(
        &mut self,
        object_id: u64,
        _var_name: &str,
        old_value: VlcValue,
        new_value: VlcValue,
    ) -> VlcResult<()> {
        self.update_data(object_id, &old_value, &new_value)
    }

    /// Entry point mirroring `VLCVarChoiceModel::on_variable_list_callback`.
    pub fn on_variable_list_callback(
        &mut self,
        object_id: u64,
        _var_name: &str,
        action: i32,
        value: Option<&VlcValue>,
    ) -> VlcResult<()> {
        self.update_list(object_id, action, value)
    }

    fn finish_empty_reset(&mut self, clear_type: bool) {
        if self.current != -1 {
            self.current = -1;
            self.signals.push(ModelSignal::HasCurrentChanged(false));
        }
        if clear_type {
            self.var_type = 0;
        }
        self.signals.push(ModelSignal::ModelReset);
    }

    fn detach_current_object(&mut self) {
        if let Some(prev) = self.object.take() {
            if let Some(token) = self.value_cb_token.take() {
                prev.var_del_callback(&self.var_name, token);
            }
            if let Some(token) = self.list_cb_token.take() {
                prev.var_del_list_callback(&self.var_name, token);
            }
            prev.var_destroy(&self.var_name);
        }
    }

    /// Converts and dispatches a variable value update (`updateData`).
    fn update_data(
        &mut self,
        object_id: u64,
        old_value: &VlcValue,
        new_value: &VlcValue,
    ) -> VlcResult<()> {
        let old_variant = self.vlc_val_to_variant(old_value);
        let new_variant = self.vlc_val_to_variant(new_value);

        self.signals.push(ModelSignal::DataUpdated {
            object_id,
            old_value: old_variant.clone(),
            new_value: new_variant.clone(),
        });
        self.on_data_updated(object_id, old_variant, new_variant);
        Ok(())
    }

    /// Converts and dispatches a variable choice-list update (`updateList`).
    fn update_list(
        &mut self,
        object_id: u64,
        action: i32,
        new_value: Option<&VlcValue>,
    ) -> VlcResult<()> {
        let action = VarListAction::from_raw(action);
        let variant = new_value.and_then(|v| self.vlc_val_to_variant(v));

        self.signals.push(ModelSignal::ListUpdated {
            object_id,
            action,
            value: variant.clone(),
        });
        self.on_list_updated(object_id, action, variant);
        Ok(())
    }

    /// Updates `current` in response to a variable change (`onDataUpdated`).
    fn on_data_updated(
        &mut self,
        object_id: u64,
        _old_value: Option<VlcValue>,
        new_value: Option<VlcValue>,
    ) {
        if self.object.as_ref().map(|o| o.object_id()) != Some(object_id) {
            return;
        }

        let old_current = self.current;
        self.current = -1;
        if let Some(target) = new_value {
            for (i, val) in self.values.iter().enumerate() {
                if *val == target {
                    self.current = i as isize;
                    break;
                }
            }
        }

        if self.current != old_current {
            self.signals
                .push(ModelSignal::HasCurrentChanged(self.current != -1));
        }
        if self.current != -1 {
            let row = self.current as usize;
            self.signals.push(ModelSignal::DataChanged {
                top_left: row,
                bottom_right: row,
                roles: vec![ItemRole::CheckStateRole],
            });
        }
        if old_current != -1 {
            let row = old_current as usize;
            self.signals.push(ModelSignal::DataChanged {
                top_left: row,
                bottom_right: row,
                roles: vec![ItemRole::CheckStateRole],
            });
        }
    }

    /// Updates the choice list in response to a list callback (`onListUpdated`).
    fn on_list_updated(
        &mut self,
        object_id: u64,
        action: VarListAction,
        new_value: Option<VlcValue>,
    ) {
        if self.object.as_ref().map(|o| o.object_id()) != Some(object_id) {
            return;
        }

        match action {
            VarListAction::AddChoice => {
                if let Some(val) = new_value {
                    let row = self.values.len();
                    let title = match &val {
                        VlcValue::Bool(b) => b.to_string(),
                        _ => self.vlc_val_to_string(&val),
                    };
                    self.signals
                        .push(ModelSignal::RowsAboutToBeInserted { first: row, last: row });
                    self.values.push(val);
                    self.titles.push(title);
                    self.signals
                        .push(ModelSignal::RowsInserted { first: row, last: row });
                }
            }
            VarListAction::DelChoice => {
                if let Some(target) = new_value {
                    if let Some(pos) = self.values.iter().position(|v| *v == target) {
                        self.signals
                            .push(ModelSignal::RowsAboutToBeRemoved { first: pos, last: pos });
                        self.values.remove(pos);
                        self.titles.remove(pos);
                        if self.current == pos as isize {
                            self.current = -1;
                            self.signals.push(ModelSignal::HasCurrentChanged(false));
                        } else if self.current > pos as isize {
                            self.current -= 1;
                        }
                        self.signals
                            .push(ModelSignal::RowsRemoved { first: pos, last: pos });
                    }
                }
            }
            VarListAction::ClearChoices => {
                self.signals.push(ModelSignal::ModelAboutToBeReset);
                self.values.clear();
                self.titles.clear();
                if self.current != -1 {
                    self.current = -1;
                    self.signals.push(ModelSignal::HasCurrentChanged(false));
                }
                self.signals.push(ModelSignal::ModelReset);
            }
            VarListAction::Other(_) => {}
        }
    }

    /// Formats a `VlcValue` as a fallback display string (`vlcValToString`).
    pub fn vlc_val_to_string(&self, value: &VlcValue) -> String {
        match (VarClass::from_var_type(self.var_type), value) {
            (Some(VarClass::Integer), VlcValue::Int(i)) => i.to_string(),
            (Some(VarClass::String), VlcValue::String(s)) => s.clone(),
            (Some(VarClass::Float), VlcValue::Float(f)) => f.to_string(),
            _ => String::new(),
        }
    }

    /// Validates and normalizes a `VlcValue` against the active `var_type` (`vlcValToVariant`).
    pub fn vlc_val_to_variant(&self, value: &VlcValue) -> Option<VlcValue> {
        match (VarClass::from_var_type(self.var_type), value) {
            (Some(VarClass::Integer), VlcValue::Int(i)) => Some(VlcValue::Int(*i)),
            (Some(VarClass::String), VlcValue::String(s)) => Some(VlcValue::String(s.clone())),
            (Some(VarClass::Float), VlcValue::Float(f)) => Some(VlcValue::Float(*f)),
            (Some(VarClass::Bool), VlcValue::Bool(b)) => Some(VlcValue::Bool(*b)),
            _ => None,
        }
    }
}

impl Drop for VlcVarChoiceModel {
    fn drop(&mut self) {
        self.detach_current_object();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_object_populates_choices_titles_and_current() {
        let obj = Arc::new(InMemoryVarObject::new());
        obj.define_var(
            "audio-track",
            VLC_VAR_INTEGER | VLC_VAR_HASCHOICE,
            VlcValue::Int(2),
            vec![
                VlcVarChoice::new(VlcValue::Int(1), Some("English".to_string())),
                VlcVarChoice::new(VlcValue::Int(2), None),
                VlcVarChoice::new(VlcValue::Int(3), Some("French".to_string())),
            ],
        );

        let mut model = VlcVarChoiceModel::new(Some(obj.clone()), "audio-track");
        assert_eq!(model.row_count(), 3);
        assert!(model.has_current());
        assert_eq!(model.current_row(), 1);
        assert_eq!(obj.var_refcount("audio-track"), Some(2));
        assert_eq!(obj.callback_counts("audio-track"), (1, 1));

        assert_eq!(
            model.data(0, ItemRole::DisplayRole),
            Some(ModelData::Display("English".to_string()))
        );
        assert_eq!(
            model.data(1, ItemRole::DisplayRole),
            Some(ModelData::Display("2".to_string()))
        );
        assert_eq!(
            model.data(1, ItemRole::CheckStateRole),
            Some(ModelData::Checked(true))
        );
        assert_eq!(
            model.data(0, ItemRole::CheckStateRole),
            Some(ModelData::Checked(false))
        );
        assert!(model.flags(0).contains(ItemFlags::ITEM_IS_USER_CHECKABLE));

        drop(model);
        assert_eq!(obj.var_refcount("audio-track"), Some(1));
        assert_eq!(obj.callback_counts("audio-track"), (0, 0));
    }

    #[test]
    fn set_data_toggle_and_variable_callback_update_current() {
        let obj = Arc::new(InMemoryVarObject::new());
        obj.define_var(
            "aspect-ratio",
            VLC_VAR_STRING | VLC_VAR_HASCHOICE,
            VlcValue::String("16:9".to_string()),
            vec![
                VlcVarChoice::new(VlcValue::String("4:3".to_string()), Some("4:3".to_string())),
                VlcVarChoice::new(VlcValue::String("16:9".to_string()), Some("16:9".to_string())),
            ],
        );

        let mut model = VlcVarChoiceModel::new(Some(obj.clone()), "aspect-ratio");
        assert_eq!(model.current_row(), 1);
        // Unchecking via set_data(false) is ignored per upstream semantics.
        assert!(!model.set_data(1, false, ItemRole::CheckStateRole));
        // Selecting index 0 updates the underlying variable.
        assert!(model.toggle_index(0));
        assert_eq!(
            obj.var_get("aspect-ratio"),
            Ok(VlcValue::String("4:3".to_string()))
        );

        model.drain_signals();
        model
            .on_variable_callback(
                obj.object_id(),
                "aspect-ratio",
                VlcValue::String("16:9".to_string()),
                VlcValue::String("4:3".to_string()),
            )
            .unwrap();
        assert_eq!(model.current_row(), 0);
        let signals = model.drain_signals();
        assert!(signals.iter().any(|s| matches!(
            s,
            ModelSignal::DataChanged {
                top_left: 0,
                bottom_right: 0,
                ..
            }
        )));
    }

    #[test]
    fn list_callbacks_add_delete_and_clear_choices() {
        let obj = Arc::new(InMemoryVarObject::new());
        obj.define_var(
            "rate",
            VLC_VAR_FLOAT | VLC_VAR_HASCHOICE,
            VlcValue::Float(1.0),
            vec![VlcVarChoice::new(VlcValue::Float(1.0), Some("1.0x".to_string()))],
        );

        let mut model = VlcVarChoiceModel::new(Some(obj.clone()), "rate");
        assert_eq!(model.row_count(), 1);

        model
            .on_variable_list_callback(
                obj.object_id(),
                "rate",
                VLC_VAR_ADDCHOICE,
                Some(&VlcValue::Float(1.5)),
            )
            .unwrap();
        assert_eq!(model.row_count(), 2);
        assert_eq!(
            model.data(1, ItemRole::DisplayRole),
            Some(ModelData::Display("1.5".to_string()))
        );

        model
            .on_variable_list_callback(
                obj.object_id(),
                "rate",
                VLC_VAR_DELCHOICE,
                Some(&VlcValue::Float(1.0)),
            )
            .unwrap();
        assert_eq!(model.row_count(), 1);
        assert!(!model.has_current());

        model
            .on_variable_list_callback(obj.object_id(), "rate", VLC_VAR_CLEARCHOICES, None)
            .unwrap();
        assert_eq!(model.row_count(), 0);
    }

    #[test]
    fn rejects_variable_without_haschoice_flag() {
        let obj = Arc::new(InMemoryVarObject::new());
        obj.define_var("mute", VLC_VAR_BOOL, VlcValue::Bool(false), Vec::new());

        let mut model = VlcVarChoiceModel::new(None, "mute");
        assert_eq!(model.row_count(), 0);
        assert_eq!(model.reset_object(Some(obj)), Ok(false));
        assert_eq!(model.row_count(), 0);
        assert!(!model.has_current());
    }
}
