//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/varchoicemodel.cpp`
//! (and its companion interface `modules/gui/qt/util/varchoicemodel.hpp`).
//!
//! Copyright (C) 2019 VLC authors and VideoLAN
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/util/varchoicemodel.cpp`
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   with core variable definitions from `include/vlc_variables.h`
//!   (`LGPL-2.1-or-later`).
//!
//! This module provides `VlcVarChoiceModel`, a safe pure-Rust list model
//! observing a VLC object variable that has the `VLC_VAR_HASCHOICE` flag
//! and a scalar type (`VLC_VAR_BOOL`, `VLC_VAR_INTEGER`, `VLC_VAR_FLOAT`,
//! or `VLC_VAR_STRING`).

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

// ============================================================================
// Upstream VLC return / variable constants (`include/vlc_common.h`,
// `include/vlc_variables.h`)
// ============================================================================

/// Generic success status (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;
/// Generic error status (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;

/// Mask for variable type bits (`VLC_VAR_TYPE`).
pub const VLC_VAR_TYPE: i32 = 0x00ff;
/// Mask for variable class bits (`VLC_VAR_CLASS`).
pub const VLC_VAR_CLASS: i32 = 0x00f0;
/// Mask for variable flags (`VLC_VAR_FLAGS`).
pub const VLC_VAR_FLAGS: i32 = 0xff00;

/// Void variable class (`VLC_VAR_VOID`).
pub const VLC_VAR_VOID: i32 = 0x0010;
/// Boolean variable class (`VLC_VAR_BOOL`).
pub const VLC_VAR_BOOL: i32 = 0x0020;
/// Integer variable class (`VLC_VAR_INTEGER`).
pub const VLC_VAR_INTEGER: i32 = 0x0030;
/// String variable class (`VLC_VAR_STRING`).
pub const VLC_VAR_STRING: i32 = 0x0040;
/// Float variable class (`VLC_VAR_FLOAT`).
pub const VLC_VAR_FLOAT: i32 = 0x0050;
/// Address variable class (`VLC_VAR_ADDRESS`).
pub const VLC_VAR_ADDRESS: i32 = 0x0070;
/// Coordinates variable class (`VLC_VAR_COORDS`).
pub const VLC_VAR_COORDS: i32 = 0x00a0;

/// Variable has an associated list of choices (`VLC_VAR_HASCHOICE`).
pub const VLC_VAR_HASCHOICE: i32 = 0x0100;

/// Variable list action: add choice (`VLC_VAR_ADDCHOICE`).
pub const VLC_VAR_ADDCHOICE: i32 = 0x0020;
/// Variable list action: delete choice (`VLC_VAR_DELCHOICE`).
pub const VLC_VAR_DELCHOICE: i32 = 0x0021;
/// Variable list action: clear all choices (`VLC_VAR_CLEARCHOICES`).
pub const VLC_VAR_CLEARCHOICES: i32 = 0x0022;
/// Variable list action: get choices (`VLC_VAR_GETCHOICES`).
pub const VLC_VAR_GETCHOICES: i32 = 0x0024;

// ============================================================================
// Qt Item Model Primitives (`Qt::ItemFlags`, `Qt::ItemDataRole`, `QModelIndex`)
// ============================================================================

/// Qt item flags (`Qt::ItemFlags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QtItemFlags(pub u32);

impl QtItemFlags {
    pub const NO_ITEM_FLAGS: Self = Self(0);
    pub const ITEM_IS_SELECTABLE: Self = Self(1 << 0);
    pub const ITEM_IS_EDITABLE: Self = Self(1 << 1);
    pub const ITEM_IS_DRAG_ENABLED: Self = Self(1 << 2);
    pub const ITEM_IS_DROP_ENABLED: Self = Self(1 << 3);
    pub const ITEM_IS_USER_CHECKABLE: Self = Self(1 << 4);
    pub const ITEM_IS_ENABLED: Self = Self(1 << 5);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Standard Qt item data roles (`Qt::ItemDataRole`).
pub const QT_DISPLAY_ROLE: i32 = 0;
pub const QT_DECORATION_ROLE: i32 = 1;
pub const QT_EDIT_ROLE: i32 = 2;
pub const QT_TOOL_TIP_ROLE: i32 = 3;
pub const QT_STATUS_TIP_ROLE: i32 = 4;
pub const QT_WHATS_THIS_ROLE: i32 = 5;
pub const QT_CHECK_STATE_ROLE: i32 = 10;

/// Model index (`QModelIndex`) addressing a row and column in a list model.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct QModelIndex {
    pub row: isize,
    pub column: isize,
}

impl Default for QModelIndex {
    fn default() -> Self {
        Self::invalid()
    }
}

impl QModelIndex {
    pub const fn invalid() -> Self {
        Self {
            row: -1,
            column: -1,
        }
    }

    pub const fn new(row: isize, column: isize) -> Self {
        Self { row, column }
    }

    pub const fn is_valid(self) -> bool {
        self.row >= 0 && self.column >= 0
    }
}

// ============================================================================
// Variant & Choice Types (`QVariant` subset used by `VLCVarChoiceModel`)
// ============================================================================

/// Typed variant mirroring the `QVariant` subset handled by `VLCVarChoiceModel`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ChoiceVariant {
    #[default]
    Invalid,
    Bool(bool),
    Int(i64),
    Float(f32),
    String(String),
}

impl ChoiceVariant {
    pub fn is_valid(&self) -> bool {
        !matches!(self, Self::Invalid)
    }

    pub fn to_bool(&self) -> bool {
        match self {
            Self::Invalid => false,
            Self::Bool(b) => *b,
            Self::Int(i) => *i != 0,
            Self::Float(f) => *f != 0.0,
            Self::String(s) => {
                let lower = s.trim().to_ascii_lowercase();
                !(lower.is_empty() || lower == "0" || lower == "false")
            }
        }
    }

    pub fn to_int(&self) -> i64 {
        match self {
            Self::Invalid => 0,
            Self::Bool(b) => i64::from(*b),
            Self::Int(i) => *i,
            Self::Float(f) => *f as i64,
            Self::String(s) => s.trim().parse::<i64>().unwrap_or(0),
        }
    }

    pub fn to_float(&self) -> f32 {
        match self {
            Self::Invalid => 0.0,
            Self::Bool(b) => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Int(i) => *i as f32,
            Self::Float(f) => *f,
            Self::String(s) => s.trim().parse::<f32>().unwrap_or(0.0),
        }
    }

    pub fn to_string_lossy(&self) -> String {
        match self {
            Self::Invalid => String::new(),
            Self::Bool(b) => b.to_string(),
            Self::Int(i) => i.to_string(),
            Self::Float(f) => format!("{f}"),
            Self::String(s) => s.clone(),
        }
    }
}

impl fmt::Display for ChoiceVariant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_string_lossy())
    }
}

/// Signals emitted by `VlcVarChoiceModel` (equivalent to Qt signals).
#[derive(Debug, Clone, PartialEq)]
pub enum ModelSignal {
    BeginResetModel,
    EndResetModel,
    BeginInsertRows {
        first: usize,
        last: usize,
    },
    EndInsertRows,
    BeginRemoveRows {
        first: usize,
        last: usize,
    },
    EndRemoveRows,
    DataChanged {
        top_left: QModelIndex,
        bottom_right: QModelIndex,
        roles: Vec<i32>,
    },
    HasCurrentChanged(bool),
    DataUpdated {
        object_id: u64,
        old_value: ChoiceVariant,
        new_value: ChoiceVariant,
    },
    ListUpdated {
        object_id: u64,
        action: i32,
        new_value: ChoiceVariant,
    },
}

// ============================================================================
// VLC Variable Host Abstraction & Reference Store
// ============================================================================

/// A single choice entry returned by `VLC_VAR_GETCHOICES`.
#[derive(Debug, Clone, PartialEq)]
pub struct VarChoice {
    pub value: VlcValue,
    pub title: Option<String>,
}

impl VarChoice {
    pub fn new(value: VlcValue, title: Option<String>) -> Self {
        Self { value, title }
    }
}

/// Trait abstracting a `vlc_object_t` variable store for `VlcVarChoiceModel`.
pub trait VlcVariableHost {
    /// Unique object identity (replaces raw `vlc_object_t *` pointer comparison).
    fn object_id(&self) -> u64;

    /// Returns variable type + flags (`var_Type`), or `0` if not found.
    fn var_type(&self, name: &str) -> i32;

    /// Increments refcount or creates variable (`var_Create`).
    fn var_create(&mut self, name: &str, var_type: i32) -> i32;

    /// Decrements refcount / destroys variable (`var_Destroy`).
    fn var_destroy(&mut self, name: &str);

    /// Returns all choices (`var_Change(..., VLC_VAR_GETCHOICES, ...)`).
    fn var_get_choices(&self, name: &str) -> VlcResult<Vec<VarChoice>>;

    /// Reads the current value (`var_Get`).
    fn var_get(&self, name: &str) -> VlcResult<VlcValue>;

    /// Sets a string variable (`var_SetString`).
    fn var_set_string(&mut self, name: &str, value: &str) -> i32;

    /// Sets an integer variable (`var_SetInteger`).
    fn var_set_integer(&mut self, name: &str, value: i64) -> i32;

    /// Sets a float variable (`var_SetFloat`).
    fn var_set_float(&mut self, name: &str, value: f32) -> i32;

    /// Sets a boolean variable (`var_SetBool`).
    fn var_set_bool(&mut self, name: &str, value: bool) -> i32;

    /// Registers a value callback (`var_AddCallback`), returning a token.
    fn var_add_callback(&mut self, name: &str, model_id: u64) -> u64;

    /// Unregisters a value callback (`var_DelCallback`).
    fn var_del_callback(&mut self, name: &str, token: u64);

    /// Registers a list callback (`var_AddListCallback`), returning a token.
    fn var_add_list_callback(&mut self, name: &str, model_id: u64) -> u64;

    /// Unregisters a list callback (`var_DelListCallback`).
    fn var_del_list_callback(&mut self, name: &str, token: u64);
}

#[derive(Debug, Clone)]
struct VarEntry {
    var_type: i32,
    refcount: usize,
    value: VlcValue,
    choices: Vec<VarChoice>,
    value_callbacks: Vec<(u64, u64)>,
    list_callbacks: Vec<(u64, u64)>,
}

/// Safe in-memory `vlc_object_t` variable container for standalone usage and tests.
#[derive(Debug)]
pub struct InMemoryVlcObject {
    id: u64,
    next_token: u64,
    vars: HashMap<String, VarEntry>,
}

impl InMemoryVlcObject {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            next_token: 1,
            vars: HashMap::new(),
        }
    }

    /// Inserts or replaces a variable with initial value and choices.
    pub fn define_choice_var(
        &mut self,
        name: impl Into<String>,
        var_class: i32,
        initial: VlcValue,
        choices: Vec<VarChoice>,
    ) {
        self.vars.insert(
            name.into(),
            VarEntry {
                var_type: (var_class & VLC_VAR_CLASS) | VLC_VAR_HASCHOICE,
                refcount: 1,
                value: initial,
                choices,
                value_callbacks: Vec::new(),
                list_callbacks: Vec::new(),
            },
        );
    }

    /// Inserts a variable without `VLC_VAR_HASCHOICE` (useful for negative tests).
    pub fn define_plain_var(
        &mut self,
        name: impl Into<String>,
        var_type: i32,
        initial: VlcValue,
    ) {
        self.vars.insert(
            name.into(),
            VarEntry {
                var_type,
                refcount: 1,
                value: initial,
                choices: Vec::new(),
                value_callbacks: Vec::new(),
                list_callbacks: Vec::new(),
            },
        );
    }

    pub fn active_value_callback_count(&self, name: &str) -> usize {
        self.vars
            .get(name)
            .map_or(0, |entry| entry.value_callbacks.len())
    }

    pub fn active_list_callback_count(&self, name: &str) -> usize {
        self.vars
            .get(name)
            .map_or(0, |entry| entry.list_callbacks.len())
    }

    pub fn refcount(&self, name: &str) -> usize {
        self.vars.get(name).map_or(0, |entry| entry.refcount)
    }

    fn alloc_token(&mut self) -> u64 {
        let token = self.next_token;
        self.next_token = self.next_token.saturating_add(1);
        token
    }
}

impl VlcVariableHost for InMemoryVlcObject {
    fn object_id(&self) -> u64 {
        self.id
    }

    fn var_type(&self, name: &str) -> i32 {
        self.vars.get(name).map_or(0, |v| v.var_type)
    }

    fn var_create(&mut self, name: &str, var_type: i32) -> i32 {
        if let Some(entry) = self.vars.get_mut(name) {
            entry.refcount = entry.refcount.saturating_add(1);
            return VLC_SUCCESS;
        }
        let default_val = match var_type & VLC_VAR_CLASS {
            VLC_VAR_BOOL => VlcValue::Bool(false),
            VLC_VAR_INTEGER => VlcValue::Int(0),
            VLC_VAR_FLOAT => VlcValue::Float(0.0),
            VLC_VAR_STRING => VlcValue::String(String::new()),
            _ => VlcValue::Void,
        };
        self.vars.insert(
            name.to_owned(),
            VarEntry {
                var_type,
                refcount: 1,
                value: default_val,
                choices: Vec::new(),
                value_callbacks: Vec::new(),
                list_callbacks: Vec::new(),
            },
        );
        VLC_SUCCESS
    }

    fn var_destroy(&mut self, name: &str) {
        if let Some(entry) = self.vars.get_mut(name) {
            if entry.refcount > 1 {
                entry.refcount -= 1;
            } else {
                self.vars.remove(name);
            }
        }
    }

    fn var_get_choices(&self, name: &str) -> VlcResult<Vec<VarChoice>> {
        self.vars
            .get(name)
            .map(|entry| entry.choices.clone())
            .ok_or(VlcError::NoVar)
    }

    fn var_get(&self, name: &str) -> VlcResult<VlcValue> {
        self.vars
            .get(name)
            .map(|entry| entry.value.clone())
            .ok_or(VlcError::NoVar)
    }

    fn var_set_string(&mut self, name: &str, value: &str) -> i32 {
        match self.vars.get_mut(name) {
            Some(entry) if (entry.var_type & VLC_VAR_CLASS) == VLC_VAR_STRING => {
                entry.value = VlcValue::String(value.to_owned());
                VLC_SUCCESS
            }
            _ => VLC_EGENERIC,
        }
    }

    fn var_set_integer(&mut self, name: &str, value: i64) -> i32 {
        match self.vars.get_mut(name) {
            Some(entry) if (entry.var_type & VLC_VAR_CLASS) == VLC_VAR_INTEGER => {
                entry.value = VlcValue::Int(value);
                VLC_SUCCESS
            }
            _ => VLC_EGENERIC,
        }
    }

    fn var_set_float(&mut self, name: &str, value: f32) -> i32 {
        match self.vars.get_mut(name) {
            Some(entry) if (entry.var_type & VLC_VAR_CLASS) == VLC_VAR_FLOAT => {
                entry.value = VlcValue::Float(value);
                VLC_SUCCESS
            }
            _ => VLC_EGENERIC,
        }
    }

    fn var_set_bool(&mut self, name: &str, value: bool) -> i32 {
        match self.vars.get_mut(name) {
            Some(entry) if (entry.var_type & VLC_VAR_CLASS) == VLC_VAR_BOOL => {
                entry.value = VlcValue::Bool(value);
                VLC_SUCCESS
            }
            _ => VLC_EGENERIC,
        }
    }

    fn var_add_callback(&mut self, name: &str, model_id: u64) -> u64 {
        let token = self.alloc_token();
        if let Some(entry) = self.vars.get_mut(name) {
            entry.value_callbacks.push((token, model_id));
        }
        token
    }

    fn var_del_callback(&mut self, name: &str, token: u64) {
        if let Some(entry) = self.vars.get_mut(name) {
            entry.value_callbacks.retain(|&(t, _)| t != token);
        }
    }

    fn var_add_list_callback(&mut self, name: &str, model_id: u64) -> u64 {
        let token = self.alloc_token();
        if let Some(entry) = self.vars.get_mut(name) {
            entry.list_callbacks.push((token, model_id));
        }
        token
    }

    fn var_del_list_callback(&mut self, name: &str, token: u64) {
        if let Some(entry) = self.vars.get_mut(name) {
            entry.list_callbacks.retain(|&(t, _)| t != token);
        }
    }
}

// ============================================================================
// VlcVarChoiceModel (`VLCVarChoiceModel`)
// ============================================================================

/// Pure-Rust port of `VLCVarChoiceModel` from `modules/gui/qt/util/varchoicemodel.cpp`.
pub struct VlcVarChoiceModel {
    model_id: u64,
    object: Option<Arc<Mutex<dyn VlcVariableHost + Send>>>,
    var_type: i32,
    varname: String,
    values: Vec<ChoiceVariant>,
    titles: Vec<String>,
    current: isize,
    value_cb_token: Option<u64>,
    list_cb_token: Option<u64>,
    signals: Vec<ModelSignal>,
}

impl VlcVarChoiceModel {
    /// Constructs a new `VlcVarChoiceModel` observing `var_name` on `object`.
    pub fn new(
        object: Option<Arc<Mutex<dyn VlcVariableHost + Send>>>,
        var_name: impl Into<String>,
    ) -> Self {
        let mut model = Self {
            model_id: 1,
            object: None,
            var_type: 0,
            varname: var_name.into(),
            values: Vec::new(),
            titles: Vec::new(),
            current: -1,
            value_cb_token: None,
            list_cb_token: None,
            signals: Vec::new(),
        };
        model.reset_object(object);
        model
    }

    /// Assigns a custom model identifier for host callback registration.
    pub fn set_model_id(&mut self, id: u64) {
        self.model_id = id;
    }

    /// Static callback trampoline matching `VLCVarChoiceModel::on_variable_callback`.
    pub fn on_variable_callback(
        model: &mut Self,
        object_id: u64,
        _name: &str,
        oldvalue: &VlcValue,
        newvalue: &VlcValue,
    ) -> i32 {
        model.update_data(object_id, oldvalue, newvalue)
    }

    /// Static callback trampoline matching `VLCVarChoiceModel::on_variable_list_callback`.
    pub fn on_variable_list_callback(
        model: &mut Self,
        object_id: u64,
        _name: &str,
        action: i32,
        value: Option<&VlcValue>,
    ) -> i32 {
        model.update_list(object_id, action, value)
    }

    /// Changes the observed object (`VLCVarChoiceModel::resetObject`).
    ///
    /// Returns `true` if `object` is `None`, or if `object` holds the observed
    /// variable with `VLC_VAR_HASCHOICE` and a supported scalar type.
    pub fn reset_object(
        &mut self,
        new_object: Option<Arc<Mutex<dyn VlcVariableHost + Send>>>,
    ) -> bool {
        self.emit(ModelSignal::BeginResetModel);

        // Clear the old model.
        self.detach_current_object();
        self.object = new_object;
        self.values.clear();
        self.titles.clear();

        let Some(obj_arc) = self.object.clone() else {
            self.clear_current();
            self.emit(ModelSignal::EndResetModel);
            return true;
        };

        let Ok(mut obj) = obj_arc.lock() else {
            self.object = None;
            self.clear_current();
            self.emit(ModelSignal::EndResetModel);
            return false;
        };

        self.var_type = obj.var_type(&self.varname);
        // We only handle variables with choice here.
        if (self.var_type & VLC_VAR_HASCHOICE) == 0 {
            drop(obj);
            self.object = None;
            self.clear_current();
            self.emit(ModelSignal::EndResetModel);
            return false;
        }

        match self.var_type & VLC_VAR_CLASS {
            VLC_VAR_BOOL | VLC_VAR_STRING | VLC_VAR_INTEGER | VLC_VAR_FLOAT => {}
            _ => {
                // Variable doesn't exist or isn't handled.
                drop(obj);
                self.object = None;
                self.clear_current();
                self.emit(ModelSignal::EndResetModel);
                return false;
            }
        }

        let Ok(choices) = obj.var_get_choices(&self.varname) else {
            drop(obj);
            self.object = None;
            self.clear_current();
            self.emit(ModelSignal::EndResetModel);
            return false;
        };

        let Ok(current_val) = obj.var_get(&self.varname) else {
            drop(obj);
            self.object = None;
            self.clear_current();
            self.emit(ModelSignal::EndResetModel);
            return false;
        };

        let current_var = self.vlc_val_to_variant(&current_val);
        let mut new_current: isize = -1;

        for (i, choice) in choices.iter().enumerate() {
            let var = self.vlc_val_to_variant(&choice.value);
            if current_var == var {
                new_current = i as isize;
            }
            self.values.push(var);
            if let Some(title) = &choice.title {
                self.titles.push(title.clone());
            } else {
                self.titles.push(self.vlc_val_to_string(&choice.value));
            }
        }

        if self.current != new_current {
            self.current = new_current;
            self.emit(ModelSignal::HasCurrentChanged(new_current != -1));
        }

        obj.var_create(&self.varname, self.var_type);
        let val_token = obj.var_add_callback(&self.varname, self.model_id);
        let list_token = obj.var_add_list_callback(&self.varname, self.model_id);
        self.value_cb_token = Some(val_token);
        self.list_cb_token = Some(list_token);

        drop(obj);
        self.emit(ModelSignal::EndResetModel);
        true
    }

    /// `VLCVarChoiceModel::flags`.
    pub fn flags(&self, _index: QModelIndex) -> QtItemFlags {
        QtItemFlags::ITEM_IS_USER_CHECKABLE
    }

    /// `VLCVarChoiceModel::roleNames`.
    pub fn role_names(&self) -> HashMap<i32, String> {
        let mut roles = HashMap::new();
        roles.insert(QT_DISPLAY_ROLE, "display".to_owned());
        roles.insert(QT_DECORATION_ROLE, "decoration".to_owned());
        roles.insert(QT_EDIT_ROLE, "edit".to_owned());
        roles.insert(QT_TOOL_TIP_ROLE, "toolTip".to_owned());
        roles.insert(QT_STATUS_TIP_ROLE, "statusTip".to_owned());
        roles.insert(QT_WHATS_THIS_ROLE, "whatsThis".to_owned());
        roles.insert(QT_CHECK_STATE_ROLE, "checked".to_owned());
        roles
    }

    /// `VLCVarChoiceModel::rowCount`.
    pub fn row_count(&self, _parent: QModelIndex) -> usize {
        if self.object.is_none() {
            return 0;
        }
        self.values.len()
    }

    /// `VLCVarChoiceModel::data`.
    pub fn data(&self, index: QModelIndex, role: i32) -> ChoiceVariant {
        if self.object.is_none() {
            return ChoiceVariant::Invalid;
        }

        let row = index.row;
        if row < 0 || (row as usize) >= self.values.len() {
            return ChoiceVariant::Invalid;
        }
        let row_idx = row as usize;

        if role == QT_DISPLAY_ROLE {
            ChoiceVariant::String(self.titles[row_idx].clone())
        } else if role == QT_CHECK_STATE_ROLE {
            ChoiceVariant::Bool(row == self.current)
        } else {
            ChoiceVariant::Invalid
        }
    }

    /// `VLCVarChoiceModel::setData`.
    pub fn set_data(&mut self, index: QModelIndex, value: &ChoiceVariant, role: i32) -> bool {
        let Some(obj_arc) = self.object.as_ref() else {
            return false;
        };

        let row = index.row;
        if role == QT_CHECK_STATE_ROLE && row >= 0 && (row as usize) < self.values.len() {
            // Only update the variable when we select an entry.
            if !value.to_bool() {
                return false;
            }

            let row_idx = row as usize;
            let Ok(mut obj) = obj_arc.lock() else {
                return false;
            };

            let ret = match self.var_type & VLC_VAR_CLASS {
                VLC_VAR_STRING => {
                    let s = self.values[row_idx].to_string_lossy();
                    obj.var_set_string(&self.varname, &s)
                }
                VLC_VAR_INTEGER => obj.var_set_integer(&self.varname, self.values[row_idx].to_int()),
                VLC_VAR_FLOAT => obj.var_set_float(&self.varname, self.values[row_idx].to_float()),
                VLC_VAR_BOOL => obj.var_set_bool(&self.varname, self.values[row_idx].to_bool()),
                _ => VLC_EGENERIC,
            };
            return ret == VLC_SUCCESS;
        }
        false
    }

    /// Update the current value notification from the variable thread (`updateData`).
    pub fn update_data(
        &mut self,
        object_id: u64,
        oldvalue: &VlcValue,
        newvalue: &VlcValue,
    ) -> i32 {
        let oldvalue_variant = self.vlc_val_to_variant(oldvalue);
        let newvalue_variant = self.vlc_val_to_variant(newvalue);

        self.emit(ModelSignal::DataUpdated {
            object_id,
            old_value: oldvalue_variant,
            new_value: newvalue_variant,
        });
        VLC_SUCCESS
    }

    /// Update the choices notification from the variable thread (`updateList`).
    pub fn update_list(
        &mut self,
        object_id: u64,
        action: i32,
        value: Option<&VlcValue>,
    ) -> i32 {
        let value_variant = match value {
            Some(v) => self.vlc_val_to_variant(v),
            None => ChoiceVariant::Invalid,
        };
        self.emit(ModelSignal::ListUpdated {
            object_id,
            action,
            new_value: value_variant,
        });
        VLC_SUCCESS
    }

    /// Update the current value of the variable on the UI thread (`onDataUpdated`).
    pub fn on_data_updated(
        &mut self,
        object_id: u64,
        _oldvalue: ChoiceVariant,
        newvalue: ChoiceVariant,
    ) {
        if self.bound_object_id() != Some(object_id) {
            return;
        }

        let old_current = self.current;
        self.current = -1;
        for (i, val) in self.values.iter().enumerate() {
            if &newvalue == val {
                self.current = i as isize;
                break;
            }
        }

        if self.current != old_current {
            self.emit(ModelSignal::HasCurrentChanged(self.current != -1));
        }
        if self.current != -1 {
            let idx = QModelIndex::new(self.current, 0);
            self.emit(ModelSignal::DataChanged {
                top_left: idx,
                bottom_right: idx,
                roles: vec![QT_CHECK_STATE_ROLE],
            });
        }
        if old_current != -1 {
            let idx = QModelIndex::new(old_current, 0);
            self.emit(ModelSignal::DataChanged {
                top_left: idx,
                bottom_right: idx,
                roles: vec![QT_CHECK_STATE_ROLE],
            });
        }
    }

    /// Update the choices of the variable on the UI thread (`onListUpdated`).
    pub fn on_list_updated(
        &mut self,
        object_id: u64,
        action: i32,
        newvalue: ChoiceVariant,
    ) {
        if self.bound_object_id() != Some(object_id) {
            return;
        }

        match action {
            VLC_VAR_ADDCHOICE => {
                let pos = self.values.len();
                self.emit(ModelSignal::BeginInsertRows {
                    first: pos,
                    last: pos,
                });
                let title = newvalue.to_string_lossy();
                self.values.push(newvalue);
                // Match upstream: falls back to value string until choices list text is fetched.
                self.titles.push(title);
                self.emit(ModelSignal::EndInsertRows);
            }
            VLC_VAR_DELCHOICE => {
                if let Some(i) = self.values.iter().position(|v| v == &newvalue) {
                    self.emit(ModelSignal::BeginRemoveRows { first: i, last: i });
                    self.values.remove(i);
                    self.titles.remove(i);
                    self.emit(ModelSignal::EndRemoveRows);
                }
            }
            VLC_VAR_CLEARCHOICES => {
                self.emit(ModelSignal::BeginResetModel);
                self.values.clear();
                self.titles.clear();
                self.emit(ModelSignal::EndResetModel);
            }
            _ => {
                // N/A
            }
        }
    }

    /// Drains any pending `DataUpdated` / `ListUpdated` signals and dispatches
    /// them to `on_data_updated` / `on_list_updated`, mimicking Qt's queued
    /// signal-slot delivery to the UI thread.
    pub fn dispatch_queued_updates(&mut self) {
        let queued: Vec<ModelSignal> = self
            .signals
            .iter()
            .filter(|s| {
                matches!(
                    s,
                    ModelSignal::DataUpdated { .. } | ModelSignal::ListUpdated { .. }
                )
            })
            .cloned()
            .collect();
        self.signals.retain(|s| {
            !matches!(
                s,
                ModelSignal::DataUpdated { .. } | ModelSignal::ListUpdated { .. }
            )
        });
        for sig in queued {
            match sig {
                ModelSignal::DataUpdated {
                    object_id,
                    old_value,
                    new_value,
                } => self.on_data_updated(object_id, old_value, new_value),
                ModelSignal::ListUpdated {
                    object_id,
                    action,
                    new_value,
                } => self.on_list_updated(object_id, action, new_value),
                _ => {}
            }
        }
    }

    /// Formats a `VlcValue` according to `m_type & VLC_VAR_CLASS` (`vlcValToString`).
    pub fn vlc_val_to_string(&self, value: &VlcValue) -> String {
        match self.var_type & VLC_VAR_CLASS {
            VLC_VAR_INTEGER => match value {
                VlcValue::Int(i) => i.to_string(),
                _ => String::new(),
            },
            VLC_VAR_STRING => match value {
                VlcValue::String(s) => s.clone(),
                _ => String::new(),
            },
            VLC_VAR_FLOAT => match value {
                VlcValue::Float(f) => format!("{f}"),
                _ => String::new(),
            },
            _ => String::new(),
        }
    }

    /// Converts a `VlcValue` into a `ChoiceVariant` according to `m_type & VLC_VAR_CLASS`
    /// (`vlcValToVariant`).
    pub fn vlc_val_to_variant(&self, value: &VlcValue) -> ChoiceVariant {
        match self.var_type & VLC_VAR_CLASS {
            VLC_VAR_INTEGER => match value {
                VlcValue::Int(i) => ChoiceVariant::Int(*i),
                _ => ChoiceVariant::Invalid,
            },
            VLC_VAR_STRING => match value {
                VlcValue::String(s) => ChoiceVariant::String(s.clone()),
                _ => ChoiceVariant::Invalid,
            },
            VLC_VAR_FLOAT => match value {
                VlcValue::Float(f) => ChoiceVariant::Float(*f),
                _ => ChoiceVariant::Invalid,
            },
            VLC_VAR_BOOL => match value {
                VlcValue::Bool(b) => ChoiceVariant::Bool(*b),
                _ => ChoiceVariant::Invalid,
            },
            _ => ChoiceVariant::Invalid,
        }
    }

    /// `VLCVarChoiceModel::hasCurrent`.
    pub fn has_current(&self) -> bool {
        self.current != -1
    }

    /// `VLCVarChoiceModel::currentRow`.
    pub fn current_row(&self) -> isize {
        self.current
    }

    /// `VLCVarChoiceModel::toggleIndex`.
    pub fn toggle_index(&mut self, index: isize) {
        self.set_data(
            QModelIndex::new(index, 0),
            &ChoiceVariant::Bool(true),
            QT_CHECK_STATE_ROLE,
        );
    }

    /// Takes and clears all accumulated `ModelSignal` events.
    pub fn take_signals(&mut self) -> Vec<ModelSignal> {
        std::mem::take(&mut self.signals)
    }

    /// Read-only view of accumulated `ModelSignal` events.
    pub fn signals(&self) -> &[ModelSignal] {
        &self.signals
    }

    fn bound_object_id(&self) -> Option<u64> {
        self.object
            .as_ref()
            .and_then(|arc| arc.lock().ok().map(|obj| obj.object_id()))
    }

    fn emit(&mut self, signal: ModelSignal) {
        self.signals.push(signal);
    }

    fn clear_current(&mut self) {
        if self.current != -1 {
            self.current = -1;
            self.emit(ModelSignal::HasCurrentChanged(false));
        }
    }

    fn detach_current_object(&mut self) {
        if let Some(obj_arc) = self.object.take() {
            if let Ok(mut obj) = obj_arc.lock() {
                if let Some(token) = self.value_cb_token.take() {
                    obj.var_del_callback(&self.varname, token);
                }
                if let Some(token) = self.list_cb_token.take() {
                    obj.var_del_list_callback(&self.varname, token);
                }
                obj.var_destroy(&self.varname);
            }
        }
        self.value_cb_token = None;
        self.list_cb_token = None;
    }
}

impl Drop for VlcVarChoiceModel {
    fn drop(&mut self) {
        self.detach_current_object();
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_string_object() -> Arc<Mutex<InMemoryVlcObject>> {
        let mut obj = InMemoryVlcObject::new(42);
        obj.define_choice_var(
            "deinterlace",
            VLC_VAR_STRING,
            VlcValue::String("blend".to_owned()),
            vec![
                VarChoice::new(VlcValue::String("discard".to_owned()), Some("Discard".to_owned())),
                VarChoice::new(VlcValue::String("blend".to_owned()), Some("Blend".to_owned())),
                VarChoice::new(VlcValue::String("yadif".to_owned()), None),
            ],
        );
        Arc::new(Mutex::new(obj))
    }

    #[test]
    fn initialization_roles_flags_and_data() {
        let obj = sample_string_object();
        let model = VlcVarChoiceModel::new(Some(obj.clone()), "deinterlace");

        assert_eq!(model.row_count(QModelIndex::invalid()), 3);
        assert!(model.has_current());
        assert_eq!(model.current_row(), 1);
        assert_eq!(
            model.flags(QModelIndex::new(0, 0)),
            QtItemFlags::ITEM_IS_USER_CHECKABLE
        );
        assert_eq!(
            model.role_names().get(&QT_CHECK_STATE_ROLE).map(String::as_str),
            Some("checked")
        );

        assert_eq!(
            model.data(QModelIndex::new(0, 0), QT_DISPLAY_ROLE),
            ChoiceVariant::String("Discard".to_owned())
        );
        assert_eq!(
            model.data(QModelIndex::new(2, 0), QT_DISPLAY_ROLE),
            ChoiceVariant::String("yadif".to_owned())
        );
        assert_eq!(
            model.data(QModelIndex::new(1, 0), QT_CHECK_STATE_ROLE),
            ChoiceVariant::Bool(true)
        );
        assert_eq!(
            model.data(QModelIndex::new(0, 0), QT_CHECK_STATE_ROLE),
            ChoiceVariant::Bool(false)
        );
        assert_eq!(
            model.data(QModelIndex::new(99, 0), QT_DISPLAY_ROLE),
            ChoiceVariant::Invalid
        );

        {
            let guard = obj.lock().expect("lock obj");
            assert_eq!(guard.active_value_callback_count("deinterlace"), 1);
            assert_eq!(guard.active_list_callback_count("deinterlace"), 1);
            assert_eq!(guard.refcount("deinterlace"), 2);
        }

        drop(model);
        let guard = obj.lock().expect("lock obj");
        assert_eq!(guard.active_value_callback_count("deinterlace"), 0);
        assert_eq!(guard.active_list_callback_count("deinterlace"), 0);
        assert_eq!(guard.refcount("deinterlace"), 1);
    }

    #[test]
    fn set_data_toggle_index_and_data_updated_callbacks() {
        let mut raw = InMemoryVlcObject::new(7);
        raw.define_choice_var(
            "aspect-ratio",
            VLC_VAR_INTEGER,
            VlcValue::Int(0),
            vec![
                VarChoice::new(VlcValue::Int(0), Some("Default".to_owned())),
                VarChoice::new(VlcValue::Int(16), Some("16:9".to_owned())),
            ],
        );
        let obj: Arc<Mutex<InMemoryVlcObject>> = Arc::new(Mutex::new(raw));
        let mut model = VlcVarChoiceModel::new(Some(obj.clone()), "aspect-ratio");
        model.take_signals();

        // Unchecking (false) must be rejected per upstream comment.
        assert!(!model.set_data(
            QModelIndex::new(0, 0),
            &ChoiceVariant::Bool(false),
            QT_CHECK_STATE_ROLE
        ));

        // Selecting index 1 via toggle_index updates the underlying VLC variable.
        model.toggle_index(1);
        assert_eq!(
            obj.lock().expect("lock").var_get("aspect-ratio"),
            Ok(VlcValue::Int(16))
        );

        // Simulate callback trampoline from variable thread -> queued UI delivery.
        let rc = VlcVarChoiceModel::on_variable_callback(
            &mut model,
            7,
            "aspect-ratio",
            &VlcValue::Int(0),
            &VlcValue::Int(16),
        );
        assert_eq!(rc, VLC_SUCCESS);
        model.dispatch_queued_updates();

        assert_eq!(model.current_row(), 1);
        let sigs = model.take_signals();
        assert!(sigs.contains(&ModelSignal::DataChanged {
            top_left: QModelIndex::new(1, 0),
            bottom_right: QModelIndex::new(1, 0),
            roles: vec![QT_CHECK_STATE_ROLE],
        }));
        assert!(sigs.contains(&ModelSignal::DataChanged {
            top_left: QModelIndex::new(0, 0),
            bottom_right: QModelIndex::new(0, 0),
            roles: vec![QT_CHECK_STATE_ROLE],
        }));
    }

    #[test]
    fn list_updates_add_del_clear_and_conversions() {
        let mut raw = InMemoryVlcObject::new(99);
        raw.define_choice_var(
            "rate",
            VLC_VAR_FLOAT,
            VlcValue::Float(1.0),
            vec![VarChoice::new(VlcValue::Float(1.0), None)],
        );
        let obj = Arc::new(Mutex::new(raw));
        let mut model = VlcVarChoiceModel::new(Some(obj), "rate");

        assert_eq!(model.vlc_val_to_string(&VlcValue::Float(1.5)), "1.5");
        assert_eq!(
            model.vlc_val_to_variant(&VlcValue::Float(1.5)),
            ChoiceVariant::Float(1.5)
        );
        assert_eq!(model.vlc_val_to_string(&VlcValue::Bool(true)), "");

        assert_eq!(
            VlcVarChoiceModel::on_variable_list_callback(
                &mut model,
                99,
                "rate",
                VLC_VAR_ADDCHOICE,
                Some(&VlcValue::Float(2.0)),
            ),
            VLC_SUCCESS
        );
        model.dispatch_queued_updates();
        assert_eq!(model.row_count(QModelIndex::invalid()), 2);
        assert_eq!(
            model.data(QModelIndex::new(1, 0), QT_DISPLAY_ROLE),
            ChoiceVariant::String("2".to_owned())
        );

        VlcVarChoiceModel::on_variable_list_callback(
            &mut model,
            99,
            "rate",
            VLC_VAR_DELCHOICE,
            Some(&VlcValue::Float(1.0)),
        );
        model.dispatch_queued_updates();
        assert_eq!(model.row_count(QModelIndex::invalid()), 1);

        VlcVarChoiceModel::on_variable_list_callback(
            &mut model,
            99,
            "rate",
            VLC_VAR_CLEARCHOICES,
            None,
        );
        model.dispatch_queued_updates();
        assert_eq!(model.row_count(QModelIndex::invalid()), 0);
    }

    #[test]
    fn rejects_non_choice_variable_and_clears_on_none() {
        let mut raw = InMemoryVlcObject::new(5);
        raw.define_plain_var("plain", VLC_VAR_BOOL, VlcValue::Bool(true));
        let obj = Arc::new(Mutex::new(raw));

        let mut model = VlcVarChoiceModel::new(Some(obj), "plain");
        assert_eq!(model.row_count(QModelIndex::invalid()), 0);
        assert!(!model.has_current());
        assert_eq!(model.current_row(), -1);
        assert!(model.reset_object(None));
    }
}
