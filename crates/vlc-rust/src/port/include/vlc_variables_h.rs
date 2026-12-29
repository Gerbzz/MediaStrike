//! Pure-Rust port of `videolan/vlc` `include/vlc_variables.h`.
//!
//! Upstream provenance:
//! - Source: `include/vlc_variables.h` (VLC object variables and callbacks)
//! - Copyright (C) 2002-2004 VLC authors and VideoLAN
//! - Authors: Samuel Hocevar, Gildas Bazin
//! - License: LGPL-2.1-or-later (and GPL-2.0-or-later)

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use crate::prelude::*;

/// Bitmask for the variable base type (`VLC_VAR_TYPE`).
pub const VLC_VAR_TYPE: u32 = 0x00ff;
/// Bitmask for the variable class (`VLC_VAR_CLASS`).
pub const VLC_VAR_CLASS: u32 = 0x00f0;
/// Bitmask for additive variable flags (`VLC_VAR_FLAGS`).
pub const VLC_VAR_FLAGS: u32 = 0xff00;

/// Void variable type (`VLC_VAR_VOID`).
pub const VLC_VAR_VOID: u32 = 0x0010;
/// Boolean variable type (`VLC_VAR_BOOL`).
pub const VLC_VAR_BOOL: u32 = 0x0020;
/// Integer (`i64`) variable type (`VLC_VAR_INTEGER`).
pub const VLC_VAR_INTEGER: u32 = 0x0030;
/// String variable type (`VLC_VAR_STRING`).
pub const VLC_VAR_STRING: u32 = 0x0040;
/// Float (`f32`) variable type (`VLC_VAR_FLOAT`).
pub const VLC_VAR_FLOAT: u32 = 0x0050;
/// Opaque address / handle variable type (`VLC_VAR_ADDRESS`).
pub const VLC_VAR_ADDRESS: u32 = 0x0070;
/// 2D integer coordinate pair variable type (`VLC_VAR_COORDS`).
pub const VLC_VAR_COORDS: u32 = 0x00A0;

/// Additive flag indicating the variable carries a list of choices (`VLC_VAR_HASCHOICE`).
pub const VLC_VAR_HASCHOICE: u32 = 0x0100;
/// Additive flag indicating the variable is a user/control command (`VLC_VAR_ISCOMMAND`).
pub const VLC_VAR_ISCOMMAND: u32 = 0x2000;
/// Creation flag: inherit initial value from parent objects or config (`VLC_VAR_DOINHERIT`).
pub const VLC_VAR_DOINHERIT: u32 = 0x8000;

/// `var_Change` action: set variable step (`VLC_VAR_SETSTEP`).
pub const VLC_VAR_SETSTEP: u32 = 0x0012;
/// `var_Change` action: set variable value without triggering callbacks (`VLC_VAR_SETVALUE`).
pub const VLC_VAR_SETVALUE: u32 = 0x0013;
/// `var_Change` action: set variable descriptive text (`VLC_VAR_SETTEXT`).
pub const VLC_VAR_SETTEXT: u32 = 0x0014;
/// `var_Change` action: get variable descriptive text (`VLC_VAR_GETTEXT`).
pub const VLC_VAR_GETTEXT: u32 = 0x0015;
/// `var_Change` action: get variable minimum bound (`VLC_VAR_GETMIN`).
pub const VLC_VAR_GETMIN: u32 = 0x0016;
/// `var_Change` action: get variable maximum bound (`VLC_VAR_GETMAX`).
pub const VLC_VAR_GETMAX: u32 = 0x0017;
/// `var_Change` action: get variable step (`VLC_VAR_GETSTEP`).
pub const VLC_VAR_GETSTEP: u32 = 0x0018;
/// `var_Change` action: append a choice entry (`VLC_VAR_ADDCHOICE`).
pub const VLC_VAR_ADDCHOICE: u32 = 0x0020;
/// `var_Change` action: delete a choice entry (`VLC_VAR_DELCHOICE`).
pub const VLC_VAR_DELCHOICE: u32 = 0x0021;
/// `var_Change` action: remove all choices (`VLC_VAR_CLEARCHOICES`).
pub const VLC_VAR_CLEARCHOICES: u32 = 0x0022;
/// `var_Change` action: get all choices (`VLC_VAR_GETCHOICES`).
pub const VLC_VAR_GETCHOICES: u32 = 0x0024;
/// `var_Change` action: get number of choices (`VLC_VAR_CHOICESCOUNT`).
pub const VLC_VAR_CHOICESCOUNT: u32 = 0x0026;
/// `var_Change` action: set minimum and maximum bounds (`VLC_VAR_SETMINMAX`).
pub const VLC_VAR_SETMINMAX: u32 = 0x0027;

/// Strongly-typed representation of VLC variable types (`VLC_VAR_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VlcVarType {
    Void = VLC_VAR_VOID,
    Bool = VLC_VAR_BOOL,
    Integer = VLC_VAR_INTEGER,
    String = VLC_VAR_STRING,
    Float = VLC_VAR_FLOAT,
    Address = VLC_VAR_ADDRESS,
    Coords = VLC_VAR_COORDS,
}

impl VlcVarType {
    /// Parses a raw `VLC_VAR_*` type/flags bitfield into a base [`VlcVarType`].
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw & VLC_VAR_TYPE {
            VLC_VAR_VOID => Some(Self::Void),
            VLC_VAR_BOOL => Some(Self::Bool),
            VLC_VAR_INTEGER => Some(Self::Integer),
            VLC_VAR_STRING => Some(Self::String),
            VLC_VAR_FLOAT => Some(Self::Float),
            VLC_VAR_ADDRESS => Some(Self::Address),
            VLC_VAR_COORDS => Some(Self::Coords),
            _ => None,
        }
    }

    /// Returns the raw `VLC_VAR_*` bitmask value.
    pub const fn as_raw(self) -> u32 {
        self as u32
    }

    /// Returns the default zero/empty value for this variable type.
    pub fn default_value(self) -> VlcVarValue {
        match self {
            Self::Void => VlcVarValue::Void,
            Self::Bool => VlcVarValue::Bool(false),
            Self::Integer => VlcVarValue::Int(0),
            Self::String => VlcVarValue::String(String::new()),
            Self::Float => VlcVarValue::Float(0.0),
            Self::Address => VlcVarValue::Address(0),
            Self::Coords => VlcVarValue::Coords(VlcCoords::default()),
        }
    }
}

impl fmt::Display for VlcVarType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Void => f.write_str("void"),
            Self::Bool => f.write_str("bool"),
            Self::Integer => f.write_str("integer"),
            Self::String => f.write_str("string"),
            Self::Float => f.write_str("float"),
            Self::Address => f.write_str("address"),
            Self::Coords => f.write_str("coords"),
        }
    }
}

/// Atomic read-modify-write operations for `var_GetAndSet` (`enum vlc_var_atomic_op`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcVarAtomicOp {
    /// Invert a boolean value (`VLC_VAR_BOOL_TOGGLE`).
    BoolToggle,
    /// Add parameter to an integer value (`VLC_VAR_INTEGER_ADD`).
    IntegerAdd,
    /// Binary OR over an integer bitfield (`VLC_VAR_INTEGER_OR`).
    IntegerOr,
    /// Binary AND-NOT (clear bits) over an integer bitfield (`VLC_VAR_INTEGER_NAND`).
    IntegerNand,
}

/// 2D integer coordinate pair (`vlc_value_t::coords`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcCoords {
    pub x: i32,
    pub y: i32,
}

impl VlcCoords {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

impl fmt::Display for VlcCoords {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}

/// Safe pure-Rust representation of `vlc_value_t`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcVarValue {
    Void,
    Bool(bool),
    Int(i64),
    Float(f32),
    String(String),
    Address(usize),
    Coords(VlcCoords),
}

impl VlcVarValue {
    /// Returns the [`VlcVarType`] corresponding to this value variant.
    pub const fn var_type(&self) -> VlcVarType {
        match self {
            Self::Void => VlcVarType::Void,
            Self::Bool(_) => VlcVarType::Bool,
            Self::Int(_) => VlcVarType::Integer,
            Self::Float(_) => VlcVarType::Float,
            Self::String(_) => VlcVarType::String,
            Self::Address(_) => VlcVarType::Address,
            Self::Coords(_) => VlcVarType::Coords,
        }
    }

    pub const fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub const fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int(i) => Some(*i),
            _ => None,
        }
    }

    pub const fn as_float(&self) -> Option<f32> {
        match self {
            Self::Float(f) => Some(*f),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub const fn as_address(&self) -> Option<usize> {
        match self {
            Self::Address(a) => Some(*a),
            _ => None,
        }
    }

    pub const fn as_coords(&self) -> Option<VlcCoords> {
        match self {
            Self::Coords(c) => Some(*c),
            _ => None,
        }
    }
}

impl fmt::Display for VlcVarValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Void => f.write_str("<void>"),
            Self::Bool(b) => write!(f, "{b}"),
            Self::Int(i) => write!(f, "{i}"),
            Self::Float(v) => write!(f, "{v}"),
            Self::String(s) => f.write_str(s),
            Self::Address(a) => write!(f, "0x{a:x}"),
            Self::Coords(c) => write!(f, "{c}"),
        }
    }
}

impl From<VlcValue> for VlcVarValue {
    fn from(v: VlcValue) -> Self {
        match v {
            VlcValue::Bool(b) => Self::Bool(b),
            VlcValue::Int(i) => Self::Int(i),
            VlcValue::Float(fl) => Self::Float(fl),
            VlcValue::String(s) => Self::String(s),
            VlcValue::Coords { x, y } => Self::Coords(VlcCoords { x, y }),
            VlcValue::Void => Self::Void,
        }
    }
}

impl TryFrom<VlcVarValue> for VlcValue {
    type Error = VlcError;

    fn try_from(v: VlcVarValue) -> Result<Self, Self::Error> {
        match v {
            VlcVarValue::Void => Ok(Self::Void),
            VlcVarValue::Bool(b) => Ok(Self::Bool(b)),
            VlcVarValue::Int(i) => Ok(Self::Int(i)),
            VlcVarValue::Float(fl) => Ok(Self::Float(fl)),
            VlcVarValue::String(s) => Ok(Self::String(s)),
            VlcVarValue::Coords(c) => Ok(Self::Coords { x: c.x, y: c.y }),
            VlcVarValue::Address(_) => Err(VlcError::BadVar),
        }
    }
}

/// A choice entry attached to a variable via `VLC_VAR_ADDCHOICE`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVarChoice {
    pub value: VlcVarValue,
    pub text: Option<String>,
}

/// Structured operations accepted by `VlcObjectVars::var_change` (`var_Change`).
#[derive(Debug, Clone, PartialEq)]
pub enum VlcVarAction {
    SetStep(VlcVarValue),
    SetValue(VlcVarValue),
    SetText(Option<String>),
    GetText,
    GetMin,
    GetMax,
    GetStep,
    AddChoice {
        value: VlcVarValue,
        text: Option<String>,
    },
    DelChoice(VlcVarValue),
    ClearChoices,
    GetChoices,
    ChoicesCount,
    SetMinMax {
        min: VlcVarValue,
        max: VlcVarValue,
    },
}

/// Result returned by `VlcObjectVars::var_change`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcVarChangeResult {
    Ack,
    Value(VlcVarValue),
    Text(Option<String>),
    Choices(Vec<VlcVarChoice>),
    Count(usize),
}

/// Value-change callback signature mirroring `vlc_callback_t`.
///
/// Arguments: `(var_name, old_value, new_value)`.
pub type VlcCallbackFn =
    Arc<dyn Fn(&str, &VlcVarValue, &VlcVarValue) -> VlcResult<()> + Send + Sync>;

/// List-change callback signature mirroring `vlc_list_callback_t`.
///
/// Arguments: `(var_name, action_code, optional_value)`.
pub type VlcListCallbackFn =
    Arc<dyn Fn(&str, u32, Option<&VlcVarValue>) -> VlcResult<()> + Send + Sync>;

#[derive(Clone)]
struct CallbackEntry {
    id: u64,
    opaque_tag: usize,
    func: VlcCallbackFn,
}

#[derive(Clone)]
struct ListCallbackEntry {
    id: u64,
    opaque_tag: usize,
    func: VlcListCallbackFn,
}

struct VariableEntry {
    var_type: VlcVarType,
    flags: u32,
    usage: usize,
    value: VlcVarValue,
    text: Option<String>,
    min: Option<VlcVarValue>,
    max: Option<VlcVarValue>,
    step: Option<VlcVarValue>,
    choices: Vec<VlcVarChoice>,
    callbacks: Vec<CallbackEntry>,
    list_callbacks: Vec<ListCallbackEntry>,
}

impl VariableEntry {
    fn clamp_value(&self, val: VlcVarValue) -> VlcResult<VlcVarValue> {
        if val.var_type() != self.var_type {
            return Err(VlcError::BadVar);
        }
        match val {
            VlcVarValue::Int(mut i) => {
                if let Some(VlcVarValue::Int(min)) = self.min {
                    i = i.max(min);
                }
                if let Some(VlcVarValue::Int(max)) = self.max {
                    i = i.min(max);
                }
                if let Some(VlcVarValue::Int(step)) = self.step {
                    if step > 0 && (i % step) != 0 {
                        let half = if i >= 0 { step / 2 } else { -(step / 2) };
                        i = (i.saturating_add(half) / step).saturating_mul(step);
                        if let Some(VlcVarValue::Int(min)) = self.min {
                            i = i.max(min);
                        }
                        if let Some(VlcVarValue::Int(max)) = self.max {
                            i = i.min(max);
                        }
                    }
                }
                Ok(VlcVarValue::Int(i))
            }
            VlcVarValue::Float(mut f) => {
                if let Some(VlcVarValue::Float(min)) = self.min {
                    if f < min {
                        f = min;
                    }
                }
                if let Some(VlcVarValue::Float(max)) = self.max {
                    if f > max {
                        f = max;
                    }
                }
                if let Some(VlcVarValue::Float(step)) = self.step {
                    if step > 0.0 && f.is_finite() {
                        f = (f / step).round() * step;
                        if let Some(VlcVarValue::Float(min)) = self.min {
                            if f < min {
                                f = min;
                            }
                        }
                        if let Some(VlcVarValue::Float(max)) = self.max {
                            if f > max {
                                f = max;
                            }
                        }
                    }
                }
                Ok(VlcVarValue::Float(f))
            }
            other => Ok(other),
        }
    }
}

struct ObjectVarsInner {
    vars: HashMap<String, VariableEntry>,
    config_defaults: HashMap<String, VlcVarValue>,
}

/// Thread-safe variable table for a VLC object (`vlc_object_t`), supporting
/// reference-counted creation, parent/config inheritance, bounds/step clamping,
/// choice lists, atomic operations, callbacks, and MRL option parsing.
pub struct VlcObjectVars {
    parent: Option<Arc<VlcObjectVars>>,
    inner: RwLock<ObjectVarsInner>,
    next_cb_id: AtomicU64,
}

impl Default for VlcObjectVars {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcObjectVars {
    /// Creates a root variable store with no parent object.
    pub fn new() -> Self {
        Self {
            parent: None,
            inner: RwLock::new(ObjectVarsInner {
                vars: HashMap::new(),
                config_defaults: HashMap::new(),
            }),
            next_cb_id: AtomicU64::new(1),
        }
    }

    /// Creates a child variable store inheriting from `parent`.
    pub fn with_parent(parent: Arc<VlcObjectVars>) -> Self {
        Self {
            parent: Some(parent),
            inner: RwLock::new(ObjectVarsInner {
                vars: HashMap::new(),
                config_defaults: HashMap::new(),
            }),
            next_cb_id: AtomicU64::new(1),
        }
    }

    /// Registers a module/configuration fallback default used when `var_Inherit`
    /// reaches the top of the object tree without finding a live variable.
    pub fn set_config_default(&self, name: &str, value: VlcVarValue) -> VlcResult<()> {
        let mut guard = self
            .inner
            .write()
            .map_err(|_| VlcError::Generic("variable lock poisoned".into()))?;
        guard.config_defaults.insert(name.to_string(), value);
        Ok(())
    }

    fn allocate_cb_id(&self) -> u64 {
        self.next_cb_id.fetch_add(1, Ordering::Relaxed)
    }

    /// Creates a VLC object variable (`var_Create`).
    ///
    /// If the variable already exists on this object with a matching base type,
    /// its reference count is incremented. If `VLC_VAR_DOINHERIT` is set, the
    /// initial value is inherited from parent objects or config defaults.
    pub fn var_create(&self, name: &str, type_and_flags: u32) -> VlcResult<()> {
        let base_type = VlcVarType::from_raw(type_and_flags).ok_or(VlcError::BadVar)?;
        let flags = type_and_flags & VLC_VAR_FLAGS;

        let inherited = if (flags & VLC_VAR_DOINHERIT) != 0 {
            self.var_inherit(name, base_type.as_raw()).ok()
        } else {
            None
        };

        let mut guard = self
            .inner
            .write()
            .map_err(|_| VlcError::Generic("variable lock poisoned".into()))?;

        if let Some(existing) = guard.vars.get_mut(name) {
            if existing.var_type != base_type {
                return Err(VlcError::BadVar);
            }
            existing.usage = existing.usage.saturating_add(1);
            existing.flags |= flags & VLC_VAR_ISCOMMAND;
            return Ok(());
        }

        let initial_value = match inherited {
            Some(v) if v.var_type() == base_type => v,
            _ => base_type.default_value(),
        };

        guard.vars.insert(
            name.to_string(),
            VariableEntry {
                var_type: base_type,
                flags: flags & !VLC_VAR_DOINHERIT,
                usage: 1,
                value: initial_value,
                text: None,
                min: None,
                max: None,
                step: None,
                choices: Vec::new(),
                callbacks: Vec::new(),
                list_callbacks: Vec::new(),
            },
        );
        Ok(())
    }

    /// Decrements a variable's reference count and destroys it when it reaches zero (`var_Destroy`).
    pub fn var_destroy(&self, name: &str) {
        if let Ok(mut guard) = self.inner.write() {
            if let Some(entry) = guard.vars.get_mut(name) {
                entry.usage = entry.usage.saturating_sub(1);
                if entry.usage == 0 {
                    guard.vars.remove(name);
                }
            }
        }
    }

    /// Returns the raw `VLC_VAR_*` type and flags of `name`, or `0` if not found (`var_Type`).
    pub fn var_type(&self, name: &str) -> u32 {
        let Ok(guard) = self.inner.read() else {
            return 0;
        };
        guard
            .vars
            .get(name)
            .map(|e| e.var_type.as_raw() | e.flags)
            .unwrap_or(0)
    }

    /// Performs a metadata, bounds, value, or choice-list action (`var_Change`).
    pub fn var_change(&self, name: &str, action: VlcVarAction) -> VlcResult<VlcVarChangeResult> {
        let mut list_cbs: Vec<ListCallbackEntry> = Vec::new();
        let mut list_action_code: u32 = 0;
        let mut list_cb_val: Option<VlcVarValue> = None;

        let result = {
            let mut guard = self
                .inner
                .write()
                .map_err(|_| VlcError::Generic("variable lock poisoned".into()))?;
            let entry = guard.vars.get_mut(name).ok_or(VlcError::NoVar)?;

            match action {
                VlcVarAction::SetStep(step) => {
                    if step.var_type() != entry.var_type {
                        return Err(VlcError::BadVar);
                    }
                    entry.step = Some(step);
                    VlcVarChangeResult::Ack
                }
                VlcVarAction::SetValue(val) => {
                    entry.value = entry.clamp_value(val)?;
                    VlcVarChangeResult::Ack
                }
                VlcVarAction::SetText(text) => {
                    entry.text = text;
                    VlcVarChangeResult::Ack
                }
                VlcVarAction::GetText => VlcVarChangeResult::Text(entry.text.clone()),
                VlcVarAction::GetMin => match &entry.min {
                    Some(v) => VlcVarChangeResult::Value(v.clone()),
                    None => return Err(VlcError::NoVar),
                },
                VlcVarAction::GetMax => match &entry.max {
                    Some(v) => VlcVarChangeResult::Value(v.clone()),
                    None => return Err(VlcError::NoVar),
                },
                VlcVarAction::GetStep => match &entry.step {
                    Some(v) => VlcVarChangeResult::Value(v.clone()),
                    None => return Err(VlcError::NoVar),
                },
                VlcVarAction::SetMinMax { min, max } => {
                    if min.var_type() != entry.var_type || max.var_type() != entry.var_type {
                        return Err(VlcError::BadVar);
                    }
                    entry.min = Some(min);
                    entry.max = Some(max);
                    VlcVarChangeResult::Ack
                }
                VlcVarAction::AddChoice { value, text } => {
                    if value.var_type() != entry.var_type {
                        return Err(VlcError::BadVar);
                    }
                    entry.flags |= VLC_VAR_HASCHOICE;
                    list_cbs = entry.list_callbacks.clone();
                    list_action_code = VLC_VAR_ADDCHOICE;
                    list_cb_val = Some(value.clone());
                    entry.choices.push(VlcVarChoice { value, text });
                    VlcVarChangeResult::Ack
                }
                VlcVarAction::DelChoice(value) => {
                    if value.var_type() != entry.var_type {
                        return Err(VlcError::BadVar);
                    }
                    if let Some(pos) = entry.choices.iter().position(|c| c.value == value) {
                        let removed = entry.choices.remove(pos);
                        if entry.choices.is_empty() {
                            entry.flags &= !VLC_VAR_HASCHOICE;
                        }
                        list_cbs = entry.list_callbacks.clone();
                        list_action_code = VLC_VAR_DELCHOICE;
                        list_cb_val = Some(removed.value);
                    }
                    VlcVarChangeResult::Ack
                }
                VlcVarAction::ClearChoices => {
                    entry.choices.clear();
                    entry.flags &= !VLC_VAR_HASCHOICE;
                    list_cbs = entry.list_callbacks.clone();
                    list_action_code = VLC_VAR_CLEARCHOICES;
                    list_cb_val = None;
                    VlcVarChangeResult::Ack
                }
                VlcVarAction::GetChoices => VlcVarChangeResult::Choices(entry.choices.clone()),
                VlcVarAction::ChoicesCount => VlcVarChangeResult::Count(entry.choices.len()),
            }
        };

        for cb in &list_cbs {
            let _ = (cb.func)(name, list_action_code, list_cb_val.as_ref());
        }

        Ok(result)
    }

    /// Sets a variable value without an explicit expected type (`var_Set`).
    pub fn var_set(&self, name: &str, val: VlcVarValue) -> VlcResult<()> {
        let expected = val.var_type().as_raw();
        self.var_set_checked(name, expected, val)
    }

    /// Gets a variable value without an explicit expected type (`var_Get`).
    pub fn var_get(&self, name: &str) -> VlcResult<VlcVarValue> {
        self.var_get_checked(name, 0)
    }

    /// Sets a variable value after verifying its type (`var_SetChecked`).
    pub fn var_set_checked(
        &self,
        name: &str,
        expected_type: u32,
        val: VlcVarValue,
    ) -> VlcResult<()> {
        let (old_val, new_val, cbs) = {
            let mut guard = self
                .inner
                .write()
                .map_err(|_| VlcError::Generic("variable lock poisoned".into()))?;
            let entry = guard.vars.get_mut(name).ok_or(VlcError::NoVar)?;

            if expected_type != 0 && entry.var_type.as_raw() != (expected_type & VLC_VAR_TYPE) {
                return Err(VlcError::BadVar);
            }

            let clamped = entry.clamp_value(val)?;
            let old = std::mem::replace(&mut entry.value, clamped.clone());
            (old, clamped, entry.callbacks.clone())
        };

        for cb in &cbs {
            let _ = (cb.func)(name, &old_val, &new_val);
        }
        Ok(())
    }

    /// Gets a variable value after verifying its type (`var_GetChecked`).
    pub fn var_get_checked(&self, name: &str, expected_type: u32) -> VlcResult<VlcVarValue> {
        let guard = self
            .inner
            .read()
            .map_err(|_| VlcError::Generic("variable lock poisoned".into()))?;
        let entry = guard.vars.get(name).ok_or(VlcError::NoVar)?;

        if expected_type != 0 && entry.var_type.as_raw() != (expected_type & VLC_VAR_TYPE) {
            return Err(VlcError::BadVar);
        }
        Ok(entry.value.clone())
    }

    /// Atomically performs a read-modify-write operation (`var_GetAndSet`).
    ///
    /// Returns the modified value (matching upstream VLC semantics).
    pub fn var_get_and_set(
        &self,
        name: &str,
        op: VlcVarAtomicOp,
        arg: VlcVarValue,
    ) -> VlcResult<VlcVarValue> {
        let (old_val, new_val, cbs) = {
            let mut guard = self
                .inner
                .write()
                .map_err(|_| VlcError::Generic("variable lock poisoned".into()))?;
            let entry = guard.vars.get_mut(name).ok_or(VlcError::NoVar)?;

            let next = match (op, &entry.value, &arg) {
                (VlcVarAtomicOp::BoolToggle, VlcVarValue::Bool(b), _) => VlcVarValue::Bool(!*b),
                (VlcVarAtomicOp::IntegerAdd, VlcVarValue::Int(cur), VlcVarValue::Int(delta)) => {
                    VlcVarValue::Int(cur.wrapping_add(*delta))
                }
                (VlcVarAtomicOp::IntegerOr, VlcVarValue::Int(cur), VlcVarValue::Int(bits)) => {
                    VlcVarValue::Int(*cur | *bits)
                }
                (VlcVarAtomicOp::IntegerNand, VlcVarValue::Int(cur), VlcVarValue::Int(bits)) => {
                    VlcVarValue::Int(*cur & !*bits)
                }
                _ => return Err(VlcError::BadVar),
            };

            let clamped = entry.clamp_value(next)?;
            let old = std::mem::replace(&mut entry.value, clamped.clone());
            (old, clamped, entry.callbacks.clone())
        };

        for cb in &cbs {
            let _ = (cb.func)(name, &old_val, &new_val);
        }
        Ok(new_val)
    }

    /// Finds the value of a variable by walking this object, its parent chain,
    /// and finally configuration defaults (`var_Inherit`).
    pub fn var_inherit(&self, name: &str, expected_type: u32) -> VlcResult<VlcVarValue> {
        let expected_base = if expected_type != 0 {
            Some(VlcVarType::from_raw(expected_type).ok_or(VlcError::BadVar)?)
        } else {
            None
        };

        if let Ok(guard) = self.inner.read() {
            if let Some(entry) = guard.vars.get(name) {
                if let Some(exp) = expected_base {
                    if entry.var_type != exp {
                        return Err(VlcError::BadVar);
                    }
                }
                return Ok(entry.value.clone());
            }
        }

        if let Some(parent) = &self.parent {
            match parent.var_inherit(name, expected_type) {
                Ok(v) => return Ok(v),
                Err(VlcError::NoVar) => {}
                Err(e) => return Err(e),
            }
        }

        let guard = self
            .inner
            .read()
            .map_err(|_| VlcError::Generic("variable lock poisoned".into()))?;
        if let Some(cfg) = guard.config_defaults.get(name) {
            if let Some(exp) = expected_base {
                if cfg.var_type() != exp {
                    return Err(VlcError::BadVar);
                }
            }
            return Ok(cfg.clone());
        }

        Err(VlcError::NoVar)
    }

    /// Registers a value callback on `name` (`var_AddCallback`), returning its handle ID.
    pub fn var_add_callback(
        &self,
        name: &str,
        callback: VlcCallbackFn,
        opaque_tag: usize,
    ) -> VlcResult<u64> {
        let id = self.allocate_cb_id();
        let mut guard = self
            .inner
            .write()
            .map_err(|_| VlcError::Generic("variable lock poisoned".into()))?;
        let entry = guard.vars.get_mut(name).ok_or(VlcError::NoVar)?;
        entry.callbacks.push(CallbackEntry {
            id,
            opaque_tag,
            func: callback,
        });
        Ok(id)
    }

    /// Deregisters a value callback matching `(callback, opaque_tag)` (`var_DelCallback`).
    pub fn var_del_callback(
        &self,
        name: &str,
        callback: &VlcCallbackFn,
        opaque_tag: usize,
    ) -> VlcResult<()> {
        let mut guard = self
            .inner
            .write()
            .map_err(|_| VlcError::Generic("variable lock poisoned".into()))?;
        let entry = guard.vars.get_mut(name).ok_or(VlcError::NoVar)?;
        if let Some(pos) = entry
            .callbacks
            .iter()
            .position(|c| c.opaque_tag == opaque_tag && Arc::ptr_eq(&c.func, callback))
        {
            entry.callbacks.remove(pos);
        }
        Ok(())
    }

    /// Deregisters a value callback by its registration handle ID.
    pub fn var_del_callback_by_id(&self, name: &str, id: u64) -> VlcResult<()> {
        let mut guard = self
            .inner
            .write()
            .map_err(|_| VlcError::Generic("variable lock poisoned".into()))?;
        let entry = guard.vars.get_mut(name).ok_or(VlcError::NoVar)?;
        entry.callbacks.retain(|c| c.id != id);
        Ok(())
    }

    /// Triggers all value callbacks registered on `name` without modifying its value (`var_TriggerCallback`).
    pub fn var_trigger_callback(&self, name: &str) -> VlcResult<()> {
        let (val, cbs) = {
            let guard = self
                .inner
                .read()
                .map_err(|_| VlcError::Generic("variable lock poisoned".into()))?;
            let entry = guard.vars.get(name).ok_or(VlcError::NoVar)?;
            (entry.value.clone(), entry.callbacks.clone())
        };

        for cb in &cbs {
            let _ = (cb.func)(name, &val, &val);
        }
        Ok(())
    }

    /// Registers a list callback on `name` (`var_AddListCallback`), returning its handle ID.
    pub fn var_add_list_callback(
        &self,
        name: &str,
        callback: VlcListCallbackFn,
        opaque_tag: usize,
    ) -> VlcResult<u64> {
        let id = self.allocate_cb_id();
        let mut guard = self
            .inner
            .write()
            .map_err(|_| VlcError::Generic("variable lock poisoned".into()))?;
        let entry = guard.vars.get_mut(name).ok_or(VlcError::NoVar)?;
        entry.list_callbacks.push(ListCallbackEntry {
            id,
            opaque_tag,
            func: callback,
        });
        Ok(id)
    }

    /// Deregisters a list callback matching `(callback, opaque_tag)` (`var_DelListCallback`).
    pub fn var_del_list_callback(
        &self,
        name: &str,
        callback: &VlcListCallbackFn,
        opaque_tag: usize,
    ) -> VlcResult<()> {
        let mut guard = self
            .inner
            .write()
            .map_err(|_| VlcError::Generic("variable lock poisoned".into()))?;
        let entry = guard.vars.get_mut(name).ok_or(VlcError::NoVar)?;
        if let Some(pos) = entry
            .list_callbacks
            .iter()
            .position(|c| c.opaque_tag == opaque_tag && Arc::ptr_eq(&c.func, callback))
        {
            entry.list_callbacks.remove(pos);
        }
        Ok(())
    }

    pub fn var_set_integer(&self, name: &str, i: i64) -> VlcResult<()> {
        self.var_set_checked(name, VLC_VAR_INTEGER, VlcVarValue::Int(i))
    }

    pub fn var_set_bool(&self, name: &str, b: bool) -> VlcResult<()> {
        self.var_set_checked(name, VLC_VAR_BOOL, VlcVarValue::Bool(b))
    }

    pub fn var_set_coords(&self, name: &str, x: i32, y: i32) -> VlcResult<()> {
        self.var_set_checked(name, VLC_VAR_COORDS, VlcVarValue::Coords(VlcCoords::new(x, y)))
    }

    pub fn var_set_float(&self, name: &str, f: f32) -> VlcResult<()> {
        self.var_set_checked(name, VLC_VAR_FLOAT, VlcVarValue::Float(f))
    }

    pub fn var_set_string(&self, name: &str, s: &str) -> VlcResult<()> {
        self.var_set_checked(name, VLC_VAR_STRING, VlcVarValue::String(s.to_string()))
    }

    pub fn var_set_address(&self, name: &str, addr: usize) -> VlcResult<()> {
        self.var_set_checked(name, VLC_VAR_ADDRESS, VlcVarValue::Address(addr))
    }

    pub fn var_get_integer(&self, name: &str) -> i64 {
        self.var_get_checked(name, VLC_VAR_INTEGER)
            .ok()
            .and_then(|v| v.as_int())
            .unwrap_or(0)
    }

    pub fn var_get_bool(&self, name: &str) -> bool {
        self.var_get_checked(name, VLC_VAR_BOOL)
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }

    pub fn var_get_coords(&self, name: &str) -> (i32, i32) {
        self.var_get_checked(name, VLC_VAR_COORDS)
            .ok()
            .and_then(|v| v.as_coords())
            .map(|c| (c.x, c.y))
            .unwrap_or((0, 0))
    }

    pub fn var_get_float(&self, name: &str) -> f32 {
        self.var_get_checked(name, VLC_VAR_FLOAT)
            .ok()
            .and_then(|v| v.as_float())
            .unwrap_or(0.0)
    }

    pub fn var_get_string(&self, name: &str) -> Option<String> {
        match self.var_get_checked(name, VLC_VAR_STRING) {
            Ok(VlcVarValue::String(s)) => Some(s),
            _ => None,
        }
    }

    pub fn var_get_non_empty_string(&self, name: &str) -> Option<String> {
        self.var_get_string(name).filter(|s| !s.is_empty())
    }

    pub fn var_get_address(&self, name: &str) -> Option<usize> {
        self.var_get_checked(name, VLC_VAR_ADDRESS)
            .ok()
            .and_then(|v| v.as_address())
    }

    pub fn var_inc_integer(&self, name: &str) -> i64 {
        self.var_get_and_set(name, VlcVarAtomicOp::IntegerAdd, VlcVarValue::Int(1))
            .ok()
            .and_then(|v| v.as_int())
            .unwrap_or(0)
    }

    pub fn var_dec_integer(&self, name: &str) -> i64 {
        self.var_get_and_set(name, VlcVarAtomicOp::IntegerAdd, VlcVarValue::Int(-1))
            .ok()
            .and_then(|v| v.as_int())
            .unwrap_or(0)
    }

    pub fn var_or_integer(&self, name: &str, v: u32) -> u64 {
        self.var_get_and_set(name, VlcVarAtomicOp::IntegerOr, VlcVarValue::Int(i64::from(v)))
            .ok()
            .and_then(|val| val.as_int())
            .map(|i| i as u64)
            .unwrap_or(0)
    }

    pub fn var_nand_integer(&self, name: &str, v: u32) -> u64 {
        self.var_get_and_set(
            name,
            VlcVarAtomicOp::IntegerNand,
            VlcVarValue::Int(i64::from(v)),
        )
        .ok()
        .and_then(|val| val.as_int())
        .map(|i| i as u64)
        .unwrap_or(0)
    }

    pub fn var_count_choices(&self, name: &str) -> usize {
        match self.var_change(name, VlcVarAction::ChoicesCount) {
            Ok(VlcVarChangeResult::Count(n)) => n,
            _ => 0,
        }
    }

    pub fn var_toggle_bool(&self, name: &str) -> bool {
        self.var_get_and_set(name, VlcVarAtomicOp::BoolToggle, VlcVarValue::Void)
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }

    pub fn var_create_get_integer(&self, name: &str) -> i64 {
        let _ = self.var_create(name, VLC_VAR_INTEGER | VLC_VAR_DOINHERIT);
        self.var_get_integer(name)
    }

    pub fn var_create_get_bool(&self, name: &str) -> bool {
        let _ = self.var_create(name, VLC_VAR_BOOL | VLC_VAR_DOINHERIT);
        self.var_get_bool(name)
    }

    pub fn var_create_get_float(&self, name: &str) -> f32 {
        let _ = self.var_create(name, VLC_VAR_FLOAT | VLC_VAR_DOINHERIT);
        self.var_get_float(name)
    }

    pub fn var_create_get_string(&self, name: &str) -> Option<String> {
        let _ = self.var_create(name, VLC_VAR_STRING | VLC_VAR_DOINHERIT);
        self.var_get_string(name)
    }

    pub fn var_create_get_non_empty_string(&self, name: &str) -> Option<String> {
        let _ = self.var_create(name, VLC_VAR_STRING | VLC_VAR_DOINHERIT);
        self.var_get_non_empty_string(name)
    }

    pub fn var_create_get_address(&self, name: &str) -> Option<usize> {
        let _ = self.var_create(name, VLC_VAR_ADDRESS | VLC_VAR_DOINHERIT);
        self.var_get_address(name)
    }

    pub fn var_create_get_integer_command(&self, name: &str) -> i64 {
        let _ = self.var_create(
            name,
            VLC_VAR_INTEGER | VLC_VAR_DOINHERIT | VLC_VAR_ISCOMMAND,
        );
        self.var_get_integer(name)
    }

    pub fn var_create_get_bool_command(&self, name: &str) -> bool {
        let _ = self.var_create(name, VLC_VAR_BOOL | VLC_VAR_DOINHERIT | VLC_VAR_ISCOMMAND);
        self.var_get_bool(name)
    }

    pub fn var_create_get_float_command(&self, name: &str) -> f32 {
        let _ = self.var_create(name, VLC_VAR_FLOAT | VLC_VAR_DOINHERIT | VLC_VAR_ISCOMMAND);
        self.var_get_float(name)
    }

    pub fn var_create_get_string_command(&self, name: &str) -> Option<String> {
        let _ = self.var_create(
            name,
            VLC_VAR_STRING | VLC_VAR_DOINHERIT | VLC_VAR_ISCOMMAND,
        );
        self.var_get_string(name)
    }

    pub fn var_create_get_non_empty_string_command(&self, name: &str) -> Option<String> {
        let _ = self.var_create(
            name,
            VLC_VAR_STRING | VLC_VAR_DOINHERIT | VLC_VAR_ISCOMMAND,
        );
        self.var_get_non_empty_string(name)
    }

    pub fn var_inherit_bool(&self, name: &str) -> bool {
        self.var_inherit(name, VLC_VAR_BOOL)
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }

    pub fn var_inherit_integer(&self, name: &str) -> i64 {
        self.var_inherit(name, VLC_VAR_INTEGER)
            .ok()
            .and_then(|v| v.as_int())
            .unwrap_or(0)
    }

    pub fn var_inherit_float(&self, name: &str) -> f32 {
        self.var_inherit(name, VLC_VAR_FLOAT)
            .ok()
            .and_then(|v| v.as_float())
            .unwrap_or(0.0)
    }

    pub fn var_inherit_string(&self, name: &str) -> Option<String> {
        match self.var_inherit(name, VLC_VAR_STRING) {
            Ok(VlcVarValue::String(s)) if !s.is_empty() => Some(s),
            _ => None,
        }
    }

    pub fn var_inherit_address(&self, name: &str) -> Option<usize> {
        self.var_inherit(name, VLC_VAR_ADDRESS)
            .ok()
            .and_then(|v| v.as_address())
    }

    /// Inherits a string variable and interprets it as a reduced unsigned rational (`var_InheritURational`).
    ///
    /// Accepts `num/den`, `num:den`, integers, and unsigned decimal numbers.
    /// Zero-by-zero (`0/0`) is preserved as valid per upstream contract.
    pub fn var_inherit_urational(&self, name: &str) -> VlcResult<VlcRational> {
        let s = self
            .var_inherit_string(name)
            .ok_or_else(|| VlcError::NotFound(name.to_string()))?;
        parse_urational(&s)
    }

    /// Parses colon- or semicolon-separated `name=value` pairs from an MRL and updates
    /// matching existing variables on this object (`var_LocationParse`).
    ///
    /// Only safe scalar variable types (`Bool`, `Integer`, `Float`, `String`) are updated.
    pub fn var_location_parse(&self, mrl: &str, prefix: &str) -> VlcResult<()> {
        for (raw_name, maybe_val) in parse_location_options(mrl, "") {
            let full_name = format!("{prefix}{raw_name}");
            let target_type = self.var_type(&full_name) & VLC_VAR_TYPE;

            if target_type == 0 && maybe_val.is_none() {
                if let Some(stripped) = raw_name.strip_prefix("no-") {
                    let negated_name = format!("{prefix}{stripped}");
                    if (self.var_type(&negated_name) & VLC_VAR_TYPE) == VLC_VAR_BOOL {
                        let _ = self.var_set_bool(&negated_name, false);
                    }
                }
                continue;
            }

            match target_type {
                VLC_VAR_BOOL => {
                    let b = match maybe_val.as_deref() {
                        None => true,
                        Some(v) => parse_bool_str(v)?,
                    };
                    self.var_set_bool(&full_name, b)?;
                }
                VLC_VAR_INTEGER => {
                    if let Some(v) = maybe_val {
                        let parsed = parse_int_str(&v)?;
                        self.var_set_integer(&full_name, parsed)?;
                    }
                }
                VLC_VAR_FLOAT => {
                    if let Some(v) = maybe_val {
                        let parsed = v
                            .trim()
                            .parse::<f32>()
                            .map_err(|_| VlcError::InvalidArg(format!("invalid float: {v}")))?;
                        self.var_set_float(&full_name, parsed)?;
                    }
                }
                VLC_VAR_STRING => {
                    if let Some(v) = maybe_val {
                        self.var_set_string(&full_name, &v)?;
                    }
                }
                _ => {
                    // Unknown or non-option types (Void, Address, Coords) are ignored safely.
                }
            }
        }
        Ok(())
    }
}

const fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Parses an unsigned rational string (`"num/den"`, `"num:den"`, integer, or decimal)
/// and reduces it to co-prime `VlcRational`.
pub fn parse_urational(input: &str) -> VlcResult<VlcRational> {
    let s = input.trim();
    if s.is_empty() || s.starts_with('-') {
        return Err(VlcError::InvalidArg(format!("invalid urational: {input:?}")));
    }

    if let Some((num_s, den_s)) = s.split_once('/').or_else(|| s.split_once(':')) {
        let num = num_s
            .trim()
            .parse::<u32>()
            .map_err(|_| VlcError::InvalidArg(format!("invalid numerator: {num_s:?}")))?;
        let den = den_s
            .trim()
            .parse::<u32>()
            .map_err(|_| VlcError::InvalidArg(format!("invalid denominator: {den_s:?}")))?;
        if num == 0 && den == 0 {
            return Ok(VlcRational::new(0, 0));
        }
        let g = gcd_u64(u64::from(num), u64::from(den)) as u32;
        return Ok(VlcRational::new(num / g, den / g));
    }

    if let Some((int_s, frac_s)) = s.split_once('.') {
        if frac_s.is_empty() || !frac_s.bytes().all(|b| b.is_ascii_digit()) {
            return Err(VlcError::InvalidArg(format!("invalid decimal: {input:?}")));
        }
        let int_part: u64 = if int_s.is_empty() {
            0
        } else {
            int_s
                .parse()
                .map_err(|_| VlcError::InvalidArg(format!("invalid integer part: {int_s:?}")))?
        };
        let frac_part: u64 = frac_s
            .parse()
            .map_err(|_| VlcError::InvalidArg(format!("invalid fractional part: {frac_s:?}")))?;
        let scale = 10_u64
            .checked_pow(frac_s.len() as u32)
            .ok_or_else(|| VlcError::InvalidArg("decimal precision overflow".into()))?;
        let num = int_part
            .checked_mul(scale)
            .and_then(|v| v.checked_add(frac_part))
            .ok_or_else(|| VlcError::InvalidArg("rational numerator overflow".into()))?;
        let g = gcd_u64(num, scale);
        let red_num = u32::try_from(num / g)
            .map_err(|_| VlcError::InvalidArg("reduced numerator exceeds u32".into()))?;
        let red_den = u32::try_from(scale / g)
            .map_err(|_| VlcError::InvalidArg("reduced denominator exceeds u32".into()))?;
        return Ok(VlcRational::new(red_num, red_den));
    }

    let n = s
        .parse::<u32>()
        .map_err(|_| VlcError::InvalidArg(format!("invalid unsigned integer: {input:?}")))?;
    Ok(VlcRational::new(n, 1))
}

/// Splits an MRL option string on unquoted `:` or `;` separators into `(prefixed_name, optional_value)`.
pub fn parse_location_options(mrl: &str, prefix: &str) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;

    for ch in mrl.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else {
                current.push(ch);
            }
            continue;
        }
        if ch == '\'' || ch == '"' {
            quote = Some(ch);
            continue;
        }
        if ch == ':' || ch == ';' {
            if !current.is_empty() {
                push_location_token(&mut out, &current, prefix);
                current.clear();
            }
            continue;
        }
        current.push(ch);
    }

    if !current.is_empty() {
        push_location_token(&mut out, &current, prefix);
    }
    out
}

fn push_location_token(out: &mut Vec<(String, Option<String>)>, token: &str, prefix: &str) {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return;
    }
    if let Some((k, v)) = trimmed.split_once('=') {
        let key = k.trim();
        if !key.is_empty() {
            out.push((format!("{prefix}{key}"), Some(v.to_string())));
        }
    } else {
        out.push((format!("{prefix}{trimmed}"), None));
    }
}

fn parse_bool_str(s: &str) -> VlcResult<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => Err(VlcError::InvalidArg(format!("invalid boolean: {s:?}"))),
    }
}

fn parse_int_str(s: &str) -> VlcResult<i64> {
    let t = s.trim();
    if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        i64::from_str_radix(hex, 16)
            .map_err(|_| VlcError::InvalidArg(format!("invalid hex integer: {s:?}")))
    } else {
        t.parse::<i64>()
            .map_err(|_| VlcError::InvalidArg(format!("invalid integer: {s:?}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn test_type_masks_and_refcounted_lifecycle() {
        let vars = VlcObjectVars::new();
        assert_eq!(vars.var_type("volume"), 0);

        vars.var_create("volume", VLC_VAR_INTEGER | VLC_VAR_ISCOMMAND)
            .unwrap();
        vars.var_create("volume", VLC_VAR_INTEGER).unwrap();
        assert_eq!(
            vars.var_type("volume"),
            VLC_VAR_INTEGER | VLC_VAR_ISCOMMAND
        );
        assert_eq!(
            vars.var_create("volume", VLC_VAR_STRING),
            Err(VlcError::BadVar)
        );

        vars.var_set_integer("volume", 128).unwrap();
        assert_eq!(vars.var_get_integer("volume"), 128);

        vars.var_destroy("volume");
        assert_ne!(vars.var_type("volume"), 0);
        vars.var_destroy("volume");
        assert_eq!(vars.var_type("volume"), 0);
    }

    #[test]
    fn test_atomic_ops_clamping_and_callbacks() {
        let vars = VlcObjectVars::new();
        vars.var_create("rate", VLC_VAR_INTEGER).unwrap();
        vars.var_change(
            "rate",
            VlcVarAction::SetMinMax {
                min: VlcVarValue::Int(0),
                max: VlcVarValue::Int(10),
            },
        )
        .unwrap();
        vars.var_change("rate", VlcVarAction::SetStep(VlcVarValue::Int(2)))
            .unwrap();

        let log: Arc<Mutex<Vec<(i64, i64)>>> = Arc::new(Mutex::new(Vec::new()));
        let log_clone = Arc::clone(&log);
        let cb: VlcCallbackFn = Arc::new(move |_name, old, new| {
            log_clone
                .lock()
                .unwrap()
                .push((old.as_int().unwrap(), new.as_int().unwrap()));
            Ok(())
        });
        vars.var_add_callback("rate", Arc::clone(&cb), 42).unwrap();

        // SetValue bypasses callbacks; clamping snaps 3 -> 4 and caps 99 -> 10.
        vars.var_change("rate", VlcVarAction::SetValue(VlcVarValue::Int(3)))
            .unwrap();
        assert_eq!(vars.var_get_integer("rate"), 4);
        assert!(log.lock().unwrap().is_empty());

        // 4 | 0b0010 = 6 (already aligned to step 2).
        assert_eq!(vars.var_or_integer("rate", 0b0010), 6);
        vars.var_set_integer("rate", 99).unwrap();
        assert_eq!(vars.var_get_integer("rate"), 10);

        // NAND clears bits: 10 (0b1010) & !2 (0b0010) = 8 (0b1000).
        assert_eq!(vars.var_nand_integer("rate", 0b0010), 8);
        assert_eq!(log.lock().unwrap().len(), 3);

        vars.var_del_callback("rate", &cb, 42).unwrap();
        vars.var_change("rate", VlcVarAction::SetStep(VlcVarValue::Int(1)))
            .unwrap();
        assert_eq!(vars.var_inc_integer("rate"), 9);
        assert_eq!(vars.var_dec_integer("rate"), 8);
        assert_eq!(log.lock().unwrap().len(), 3);
    }

    #[test]
    fn test_inheritance_choices_and_urational() {
        let root = Arc::new(VlcObjectVars::new());
        root.set_config_default("fps", VlcVarValue::String("29.97".into()))
            .unwrap();
        root.var_create("aspect", VLC_VAR_STRING).unwrap();
        root.var_set_string("aspect", "16:9").unwrap();

        let child = VlcObjectVars::with_parent(Arc::clone(&root));
        assert_eq!(child.var_inherit_string("aspect").as_deref(), Some("16:9"));
        assert_eq!(
            child.var_inherit_urational("aspect").unwrap(),
            VlcRational::new(16, 9)
        );
        assert_eq!(
            child.var_inherit_urational("fps").unwrap(),
            VlcRational::new(2997, 100)
        );
        assert_eq!(parse_urational("0/0").unwrap(), VlcRational::new(0, 0));
        assert_eq!(parse_urational("30000/1000").unwrap(), VlcRational::new(30, 1));

        child.var_create("track", VLC_VAR_INTEGER).unwrap();
        child
            .var_change(
                "track",
                VlcVarAction::AddChoice {
                    value: VlcVarValue::Int(1),
                    text: Some("English".into()),
                },
            )
            .unwrap();
        assert_eq!(child.var_count_choices("track"), 1);
        assert_ne!(child.var_type("track") & VLC_VAR_HASCHOICE, 0);
        child.var_change("track", VlcVarAction::ClearChoices).unwrap();
        assert_eq!(child.var_count_choices("track"), 0);
        assert_eq!(child.var_type("track") & VLC_VAR_HASCHOICE, 0);
    }

    #[test]
    fn test_location_parse_and_value_conversion() {
        let vars = VlcObjectVars::new();
        vars.var_create("demux-fps", VLC_VAR_FLOAT).unwrap();
        vars.var_create("demux-loop", VLC_VAR_BOOL).unwrap();
        vars.var_set_bool("demux-loop", true).unwrap();
        vars.var_create("demux-title", VLC_VAR_STRING).unwrap();

        vars.var_location_parse("fps=23.976:no-loop;title='Hello:World'", "demux-")
            .unwrap();

        assert!((vars.var_get_float("demux-fps") - 23.976).abs() < 1e-4);
        assert!(!vars.var_get_bool("demux-loop"));
        assert_eq!(
            vars.var_get_string("demux-title").as_deref(),
            Some("Hello:World")
        );

        let prelude_val = VlcValue::try_from(VlcVarValue::Coords(VlcCoords::new(10, 20))).unwrap();
        assert_eq!(prelude_val, VlcValue::Coords { x: 10, y: 20 });
        assert_eq!(
            VlcValue::try_from(VlcVarValue::Address(0x1234)),
            Err(VlcError::BadVar)
        );
    }
}
