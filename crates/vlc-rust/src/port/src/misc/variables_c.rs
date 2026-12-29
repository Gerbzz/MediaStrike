//! Pure-Rust port of VideoLAN VLC `src/misc/variables.c`.
//!
//! Original C source: `src/misc/variables.c` (and public/internal declarations
//! in `include/vlc_variables.h` and `src/misc/variables.h`).
//!
//! Copyright (C) 2002-2009 VLC authors and VideoLAN
//! Authors: Samuel Hocevar <sam@zoy.org>
//!
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
use std::sync::{Arc, Condvar, Mutex};

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Variable type & flag bitmasks (from vlc_variables.h)
// ---------------------------------------------------------------------------

pub const VLC_VAR_TYPE: u32 = 0x00ff;
pub const VLC_VAR_CLASS: u32 = 0x00f0;
pub const VLC_VAR_FLAGS: u32 = 0xff00;

pub const VLC_VAR_VOID: u32 = 0x0010;
pub const VLC_VAR_BOOL: u32 = 0x0020;
pub const VLC_VAR_INTEGER: u32 = 0x0030;
pub const VLC_VAR_STRING: u32 = 0x0040;
pub const VLC_VAR_FLOAT: u32 = 0x0050;
pub const VLC_VAR_ADDRESS: u32 = 0x0070;
pub const VLC_VAR_COORDS: u32 = 0x00A0;

pub const VLC_VAR_HASCHOICE: u32 = 0x0100;
pub const VLC_VAR_ISCOMMAND: u32 = 0x2000;
pub const VLC_VAR_DOINHERIT: u32 = 0x8000;

// ---------------------------------------------------------------------------
// Variable change actions (from vlc_variables.h)
// ---------------------------------------------------------------------------

pub const VLC_VAR_SETSTEP: u32 = 0x0012;
pub const VLC_VAR_SETVALUE: u32 = 0x0013;
pub const VLC_VAR_SETTEXT: u32 = 0x0014;
pub const VLC_VAR_GETTEXT: u32 = 0x0015;
pub const VLC_VAR_GETMIN: u32 = 0x0016;
pub const VLC_VAR_GETMAX: u32 = 0x0017;
pub const VLC_VAR_GETSTEP: u32 = 0x0018;
pub const VLC_VAR_ADDCHOICE: u32 = 0x0020;
pub const VLC_VAR_DELCHOICE: u32 = 0x0021;
pub const VLC_VAR_CLEARCHOICES: u32 = 0x0022;
pub const VLC_VAR_GETCHOICES: u32 = 0x0024;
pub const VLC_VAR_CHOICESCOUNT: u32 = 0x0026;
pub const VLC_VAR_SETMINMAX: u32 = 0x0027;

/// Atomic read-modify-write operations for `var_get_and_set` (`enum vlc_var_atomic_op`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcVarAtomicOp {
    BoolToggle,
    IntegerAdd,
    IntegerOr,
    IntegerNAnd,
}

// ---------------------------------------------------------------------------
// Dynamic variable value (extends crate::prelude::VlcValue with Address)
// ---------------------------------------------------------------------------

/// Variable value union (`vlc_value_t`), covering all VLC variable classes.
#[derive(Debug, Clone, PartialEq)]
pub enum VarValue {
    Bool(bool),
    Int(i64),
    Float(f32),
    String(String),
    Coords { x: i32, y: i32 },
    Address(usize),
    Void,
}

impl VarValue {
    /// Returns the `VLC_VAR_*` class constant matching this value variant.
    pub const fn var_class(&self) -> u32 {
        match self {
            Self::Void => VLC_VAR_VOID,
            Self::Bool(_) => VLC_VAR_BOOL,
            Self::Int(_) => VLC_VAR_INTEGER,
            Self::String(_) => VLC_VAR_STRING,
            Self::Float(_) => VLC_VAR_FLOAT,
            Self::Address(_) => VLC_VAR_ADDRESS,
            Self::Coords { .. } => VLC_VAR_COORDS,
        }
    }

    /// Converts to `crate::prelude::VlcValue` (`Address` maps to `Int` or `Void`).
    pub fn to_vlc_value(&self) -> VlcValue {
        match self {
            Self::Bool(b) => VlcValue::Bool(*b),
            Self::Int(i) => VlcValue::Int(*i),
            Self::Float(f) => VlcValue::Float(*f),
            Self::String(s) => VlcValue::String(s.clone()),
            Self::Coords { x, y } => VlcValue::Coords { x: *x, y: *y },
            Self::Address(p) => VlcValue::Int(*p as i64),
            Self::Void => VlcValue::Void,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int(i) => Some(*i),
            _ => None,
        }
    }

    pub fn as_float(&self) -> Option<f32> {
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

    pub fn as_coords(&self) -> Option<(i32, i32)> {
        match self {
            Self::Coords { x, y } => Some((*x, *y)),
            _ => None,
        }
    }

    pub fn as_address(&self) -> Option<usize> {
        match self {
            Self::Address(a) => Some(*a),
            _ => None,
        }
    }
}

impl From<VlcValue> for VarValue {
    fn from(v: VlcValue) -> Self {
        match v {
            VlcValue::Bool(b) => Self::Bool(b),
            VlcValue::Int(i) => Self::Int(i),
            VlcValue::Float(f) => Self::Float(f),
            VlcValue::String(s) => Self::String(s),
            VlcValue::Coords { x, y } => Self::Coords { x, y },
            VlcValue::Void => Self::Void,
        }
    }
}

impl From<bool> for VarValue {
    fn from(b: bool) -> Self {
        Self::Bool(b)
    }
}

impl From<i64> for VarValue {
    fn from(i: i64) -> Self {
        Self::Int(i)
    }
}

impl From<f32> for VarValue {
    fn from(f: f32) -> Self {
        Self::Float(f)
    }
}

impl From<String> for VarValue {
    fn from(s: String) -> Self {
        Self::String(s)
    }
}

impl From<&str> for VarValue {
    fn from(s: &str) -> Self {
        Self::String(s.to_owned())
    }
}

// ---------------------------------------------------------------------------
// Config provider abstraction (mirrors config_Get* / config_IsSafe)
// ---------------------------------------------------------------------------

/// Configuration lookup interface used by `var_inherit` and `var_option_parse`.
pub trait VarConfigProvider: Send + Sync {
    /// Returns the `VLC_VAR_*` type of a configuration option, or `0` if unknown.
    fn get_type(&self, name: &str) -> u32;
    /// Returns whether a configuration option is safe for untrusted inputs.
    fn is_safe(&self, name: &str) -> bool;
    /// Reads a string config value (`config_GetPsz`).
    fn get_psz(&self, name: &str) -> Option<String>;
    /// Reads an integer config value (`config_GetInt`).
    fn get_int(&self, name: &str) -> i64;
    /// Reads a float config value (`config_GetFloat`).
    fn get_float(&self, name: &str) -> f32;
}

/// Default empty configuration provider when no config store is attached.
#[derive(Debug, Default)]
pub struct EmptyConfigProvider;

impl VarConfigProvider for EmptyConfigProvider {
    fn get_type(&self, _name: &str) -> u32 {
        0
    }
    fn is_safe(&self, _name: &str) -> bool {
        false
    }
    fn get_psz(&self, _name: &str) -> Option<String> {
        None
    }
    fn get_int(&self, _name: &str) -> i64 {
        0
    }
    fn get_float(&self, _name: &str) -> f32 {
        0.0
    }
}

/// In-memory configuration store useful for tests and standalone objects.
#[derive(Debug, Default)]
pub struct MemoryConfigProvider {
    entries: Mutex<BTreeMap<String, ConfigEntry>>,
}

#[derive(Debug, Clone)]
struct ConfigEntry {
    var_type: u32,
    safe: bool,
    value: VarValue,
}

impl MemoryConfigProvider {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&self, name: impl Into<String>, var_type: u32, safe: bool, value: VarValue) {
        let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        guard.insert(
            name.into(),
            ConfigEntry {
                var_type: var_type & VLC_VAR_CLASS,
                safe,
                value,
            },
        );
    }
}

impl VarConfigProvider for MemoryConfigProvider {
    fn get_type(&self, name: &str) -> u32 {
        let guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        guard.get(name).map_or(0, |e| e.var_type)
    }

    fn is_safe(&self, name: &str) -> bool {
        let guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        guard.get(name).is_some_and(|e| e.safe)
    }

    fn get_psz(&self, name: &str) -> Option<String> {
        let guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        match guard.get(name).map(|e| &e.value) {
            Some(VarValue::String(s)) => Some(s.clone()),
            _ => None,
        }
    }

    fn get_int(&self, name: &str) -> i64 {
        let guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        match guard.get(name).map(|e| &e.value) {
            Some(VarValue::Int(i)) => *i,
            Some(VarValue::Bool(b)) => i64::from(*b),
            _ => 0,
        }
    }

    fn get_float(&self, name: &str) -> f32 {
        let guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        match guard.get(name).map(|e| &e.value) {
            Some(VarValue::Float(f)) => *f,
            _ => 0.0,
        }
    }
}

// ---------------------------------------------------------------------------
// Callbacks
// ---------------------------------------------------------------------------

/// Unique token returned when registering a value or list callback.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct CallbackToken(u64);

static NEXT_CALLBACK_ID: AtomicU64 = AtomicU64::new(1);

pub type ValueCallbackFn =
    Arc<dyn Fn(&VlcObject, &str, &VarValue, &VarValue) -> i32 + Send + Sync>;

pub type ListCallbackFn =
    Arc<dyn Fn(&VlcObject, &str, u32, Option<&VarValue>) -> i32 + Send + Sync>;

#[derive(Clone)]
struct ValueCallbackEntry {
    id: CallbackToken,
    tag: usize,
    cb: ValueCallbackFn,
}

#[derive(Clone)]
struct ListCallbackEntry {
    id: CallbackToken,
    tag: usize,
    cb: ListCallbackFn,
}

// ---------------------------------------------------------------------------
// Variable comparison & ops (CmpBool, CmpInt, CmpString, CmpFloat, CmpAddress)
// ---------------------------------------------------------------------------

fn cmp_var_values(var_class: u32, a: &VarValue, b: &VarValue) -> Option<Ordering> {
    match var_class {
        VLC_VAR_BOOL => match (a, b) {
            (VarValue::Bool(va), VarValue::Bool(vb)) => Some(va.cmp(vb)),
            _ => None,
        },
        VLC_VAR_INTEGER => match (a, b) {
            (VarValue::Int(va), VarValue::Int(vb)) => Some(va.cmp(vb)),
            _ => None,
        },
        VLC_VAR_STRING => match (a, b) {
            (VarValue::String(va), VarValue::String(vb)) => Some(va.cmp(vb)),
            _ => None,
        },
        VLC_VAR_FLOAT => match (a, b) {
            (VarValue::Float(va), VarValue::Float(vb)) => {
                if *va == *vb {
                    Some(Ordering::Equal)
                } else if *va > *vb {
                    Some(Ordering::Greater)
                } else {
                    Some(Ordering::Less)
                }
            }
            _ => None,
        },
        VLC_VAR_ADDRESS => match (a, b) {
            (VarValue::Address(va), VarValue::Address(vb)) => Some(va.cmp(vb)),
            _ => None,
        },
        // `void_ops` and `coords_ops` have `pf_cmp = NULL` in VLC.
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Variable & Object internals
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct ChoiceItem {
    value: VarValue,
    text: Option<String>,
}

struct Variable {
    name: String,
    val: VarValue,
    text: Option<String>,
    var_type: u32,
    usage: u32,
    min: VarValue,
    max: VarValue,
    step: VarValue,
    choices: Vec<ChoiceItem>,
    in_callback: bool,
    value_callbacks: Vec<ValueCallbackEntry>,
    list_callbacks: Vec<ListCallbackEntry>,
    wait: Arc<Condvar>,
}

impl Variable {
    fn check_value(&self, val: &mut VarValue) {
        match self.var_type & VLC_VAR_TYPE {
            VLC_VAR_INTEGER => {
                if let (
                    VarValue::Int(v),
                    VarValue::Int(min),
                    VarValue::Int(max),
                    VarValue::Int(step),
                ) = (val, &self.min, &self.max, &self.step)
                {
                    if *v < *min {
                        *v = *min;
                    } else if *v > *max {
                        *v = *max;
                    }
                    if *step != 0 && (*v % *step) != 0 {
                        let v128 = *v as i128;
                        let s128 = *step as i128;
                        let rounded = if v128 > 0 {
                            (v128 + (s128 / 2)) / s128 * s128
                        } else {
                            (v128 - (s128 / 2)) / s128 * s128
                        };
                        *v = rounded.clamp(i64::MIN as i128, i64::MAX as i128) as i64;
                    }
                }
            }
            VLC_VAR_FLOAT => {
                if let (
                    VarValue::Float(v),
                    VarValue::Float(min),
                    VarValue::Float(max),
                    VarValue::Float(step),
                ) = (val, &self.min, &self.max, &self.step)
                {
                    if *v < *min {
                        *v = *min;
                    } else if *v > *max {
                        *v = *max;
                    }
                    if *step != 0.0 {
                        *v = *step * (*v / *step).round();
                    }
                }
            }
            _ => {}
        }
    }
}

struct ObjectInternals {
    var_root: BTreeMap<String, Variable>,
}

/// VLC object owning a thread-safe variable tree (`vlc_object_t` / `vlc_object_internals_t`).
pub struct VlcObject {
    parent: Option<Arc<VlcObject>>,
    typename: String,
    config: Arc<dyn VarConfigProvider>,
    internals: Mutex<ObjectInternals>,
}

impl std::fmt::Debug for VlcObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcObject")
            .field("typename", &self.typename)
            .field("has_parent", &self.parent.is_some())
            .finish()
    }
}

impl VlcObject {
    /// Creates a root `VlcObject` with an empty configuration provider.
    pub fn new(typename: impl Into<String>) -> Arc<Self> {
        Arc::new(Self {
            parent: None,
            typename: typename.into(),
            config: Arc::new(EmptyConfigProvider),
            internals: Mutex::new(ObjectInternals {
                var_root: BTreeMap::new(),
            }),
        })
    }

    /// Creates a root `VlcObject` backed by a custom configuration provider.
    pub fn with_config(
        typename: impl Into<String>,
        config: Arc<dyn VarConfigProvider>,
    ) -> Arc<Self> {
        Arc::new(Self {
            parent: None,
            typename: typename.into(),
            config,
            internals: Mutex::new(ObjectInternals {
                var_root: BTreeMap::new(),
            }),
        })
    }

    /// Creates a child `VlcObject` inheriting from `parent` (and sharing its config provider).
    pub fn new_child(parent: Arc<VlcObject>, typename: impl Into<String>) -> Arc<Self> {
        let config = Arc::clone(&parent.config);
        Arc::new(Self {
            parent: Some(parent),
            typename: typename.into(),
            config,
            internals: Mutex::new(ObjectInternals {
                var_root: BTreeMap::new(),
            }),
        })
    }

    pub fn parent(&self) -> Option<&Arc<VlcObject>> {
        self.parent.as_ref()
    }

    pub fn typename(&self) -> &str {
        &self.typename
    }
}

/// Action payload for `var_change`.
#[derive(Debug, Clone)]
pub enum VarChangeAction<'a> {
    SetStep(VarValue),
    SetValue(VarValue),
    SetText(Option<&'a str>),
    GetText,
    GetMin,
    GetMax,
    GetStep,
    AddChoice {
        value: VarValue,
        text: Option<&'a str>,
    },
    DelChoice(VarValue),
    ClearChoices,
    GetChoices,
    ChoicesCount,
    SetMinMax {
        min: VarValue,
        max: VarValue,
    },
}

/// Result returned by `var_change`.
#[derive(Debug, Clone, PartialEq)]
pub enum VarChangeResult {
    Ok,
    Value(VarValue),
    Text(Option<String>),
    Choices(Vec<(VarValue, Option<String>)>),
    Count(usize),
}

// ---------------------------------------------------------------------------
// Internal locking & callback dispatch helpers
// ---------------------------------------------------------------------------

struct CallbackGuard<'a> {
    obj: &'a VlcObject,
    name: &'a str,
    wait: Arc<Condvar>,
    active: bool,
}

impl<'a> CallbackGuard<'a> {
    fn new(obj: &'a VlcObject, name: &'a str, wait: Arc<Condvar>) -> Self {
        Self {
            obj,
            name,
            wait,
            active: true,
        }
    }

    fn finish(mut self) {
        self.clear_flag();
        self.active = false;
    }

    fn clear_flag(&self) {
        let mut guard = self.obj.internals.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(var) = guard.var_root.get_mut(self.name) {
            var.in_callback = false;
        }
        self.wait.notify_all();
    }
}

impl Drop for CallbackGuard<'_> {
    fn drop(&mut self) {
        if self.active {
            self.clear_flag();
        }
    }
}

fn lock_and_wait_unused<'a>(
    obj: &'a VlcObject,
    name: &str,
) -> std::sync::MutexGuard<'a, ObjectInternals> {
    let mut guard = obj.internals.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        let wait_cond = match guard.var_root.get(name) {
            Some(v) if v.in_callback => Arc::clone(&v.wait),
            _ => break,
        };
        guard = wait_cond.wait(guard).unwrap_or_else(|e| e.into_inner());
    }
    guard
}

fn trigger_value_callbacks(
    obj: &VlcObject,
    name: &str,
    prev: &VarValue,
    mut guard: std::sync::MutexGuard<'_, ObjectInternals>,
) {
    let (callbacks, new_val, wait_cond) = match guard.var_root.get_mut(name) {
        Some(var) if !var.value_callbacks.is_empty() => {
            var.in_callback = true;
            (
                var.value_callbacks.clone(),
                var.val.clone(),
                Arc::clone(&var.wait),
            )
        }
        _ => return,
    };

    drop(guard);
    let cb_guard = CallbackGuard::new(obj, name, wait_cond);
    for entry in &callbacks {
        let _ = (entry.cb)(obj, name, prev, &new_val);
    }
    cb_guard.finish();
}

fn trigger_list_callbacks(
    obj: &VlcObject,
    name: &str,
    action: u32,
    val: Option<&VarValue>,
    mut guard: std::sync::MutexGuard<'_, ObjectInternals>,
) {
    let (callbacks, wait_cond) = match guard.var_root.get_mut(name) {
        Some(var) if !var.list_callbacks.is_empty() => {
            var.in_callback = true;
            (var.list_callbacks.clone(), Arc::clone(&var.wait))
        }
        _ => return,
    };

    drop(guard);
    let cb_guard = CallbackGuard::new(obj, name, wait_cond);
    for entry in &callbacks {
        let _ = (entry.cb)(obj, name, action, val);
    }
    cb_guard.finish();
}

// ---------------------------------------------------------------------------
// Core variable API (port of src/misc/variables.c)
// ---------------------------------------------------------------------------

/// Creates a VLC object variable (`var_Create`).
pub fn var_create(obj: &VlcObject, name: &str, var_type: u32) -> VlcResult<()> {
    let stored_type = var_type & !VLC_VAR_DOINHERIT;
    let var_class = var_type & VLC_VAR_CLASS;

    let (mut val, min, max, step) = match var_class {
        VLC_VAR_BOOL => (
            VarValue::Bool(false),
            VarValue::Void,
            VarValue::Void,
            VarValue::Void,
        ),
        VLC_VAR_INTEGER => (
            VarValue::Int(0),
            VarValue::Int(i64::MIN),
            VarValue::Int(i64::MAX),
            VarValue::Int(0),
        ),
        VLC_VAR_STRING => (
            VarValue::String(String::new()),
            VarValue::Void,
            VarValue::Void,
            VarValue::Void,
        ),
        VLC_VAR_FLOAT => (
            VarValue::Float(0.0),
            VarValue::Float(-f32::MAX),
            VarValue::Float(f32::MAX),
            VarValue::Float(0.0),
        ),
        VLC_VAR_COORDS => (
            VarValue::Coords { x: 0, y: 0 },
            VarValue::Void,
            VarValue::Void,
            VarValue::Void,
        ),
        VLC_VAR_ADDRESS => (
            VarValue::Address(0),
            VarValue::Void,
            VarValue::Void,
            VarValue::Void,
        ),
        VLC_VAR_VOID => (
            VarValue::Void,
            VarValue::Void,
            VarValue::Void,
            VarValue::Void,
        ),
        _ => return Err(VlcError::BadVar),
    };

    if (var_type & VLC_VAR_DOINHERIT) != 0 {
        if let Ok(inherited) = var_inherit(obj, name, var_type) {
            val = inherited;
        }
    }

    let mut guard = obj.internals.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(existing) = guard.var_root.get_mut(name) {
        if ((var_type ^ existing.var_type) & VLC_VAR_CLASS) != 0 {
            return Err(VlcError::BadVar);
        }
        existing.usage = existing.usage.saturating_add(1);
        existing.var_type |= var_type & VLC_VAR_ISCOMMAND;
        return Ok(());
    }

    guard.var_root.insert(
        name.to_owned(),
        Variable {
            name: name.to_owned(),
            val,
            text: None,
            var_type: stored_type,
            usage: 1,
            min,
            max,
            step,
            choices: Vec::new(),
            in_callback: false,
            value_callbacks: Vec::new(),
            list_callbacks: Vec::new(),
            wait: Arc::new(Condvar::new()),
        },
    );
    Ok(())
}

/// Decrements a variable's reference count and destroys it when zero (`var_Destroy`).
pub fn var_destroy(obj: &VlcObject, name: &str) {
    let mut guard = obj.internals.lock().unwrap_or_else(|e| e.into_inner());
    let should_remove = match guard.var_root.get_mut(name) {
        Some(var) => {
            var.usage = var.usage.saturating_sub(1);
            var.usage == 0
        }
        None => false,
    };
    if should_remove {
        guard.var_root.remove(name);
    }
}

/// Destroys all variables on an object (`var_DestroyAll`).
pub fn var_destroy_all(obj: &VlcObject) {
    let mut guard = obj.internals.lock().unwrap_or_else(|e| e.into_inner());
    guard.var_root.clear();
}

/// Performs a metadata, bounds, choice-list, or silent-value change (`var_Change`).
pub fn var_change(
    obj: &VlcObject,
    name: &str,
    action: VarChangeAction<'_>,
) -> VlcResult<VarChangeResult> {
    let mut guard = obj.internals.lock().unwrap_or_else(|e| e.into_inner());
    let var = guard.var_root.get_mut(name).ok_or(VlcError::NoVar)?;

    match action {
        VarChangeAction::GetMin => Ok(VarChangeResult::Value(var.min.clone())),
        VarChangeAction::GetMax => Ok(VarChangeResult::Value(var.max.clone())),
        VarChangeAction::SetMinMax { min, max } => {
            if (var.var_type & VLC_VAR_CLASS) == VLC_VAR_STRING {
                return Err(VlcError::BadVar);
            }
            var.min = min;
            var.max = max;
            Ok(VarChangeResult::Ok)
        }
        VarChangeAction::SetStep(step) => {
            if (var.var_type & VLC_VAR_CLASS) == VLC_VAR_STRING {
                return Err(VlcError::BadVar);
            }
            var.step = step;
            let mut clamped = var.val.clone();
            var.check_value(&mut clamped);
            var.val = clamped;
            Ok(VarChangeResult::Ok)
        }
        VarChangeAction::GetStep => match var.var_type & VLC_VAR_TYPE {
            VLC_VAR_INTEGER => match var.step {
                VarValue::Int(0) => Err(VlcError::Generic("no integer step configured".into())),
                _ => Ok(VarChangeResult::Value(var.step.clone())),
            },
            VLC_VAR_FLOAT => match var.step {
                VarValue::Float(f) if f == 0.0 => {
                    Err(VlcError::Generic("no float step configured".into()))
                }
                _ => Ok(VarChangeResult::Value(var.step.clone())),
            },
            _ => Err(VlcError::Generic("step unsupported for variable type".into())),
        },
        VarChangeAction::AddChoice { value, text } => {
            var.choices.push(ChoiceItem {
                value: value.clone(),
                text: text.map(str::to_owned),
            });
            trigger_list_callbacks(obj, name, VLC_VAR_ADDCHOICE, Some(&value), guard);
            Ok(VarChangeResult::Ok)
        }
        VarChangeAction::DelChoice(value) => {
            let var_class = var.var_type & VLC_VAR_CLASS;
            let pos = var
                .choices
                .iter()
                .position(|c| cmp_var_values(var_class, &c.value, &value) == Some(Ordering::Equal));
            match pos {
                Some(idx) => {
                    var.choices.remove(idx);
                    trigger_list_callbacks(obj, name, VLC_VAR_DELCHOICE, Some(&value), guard);
                    Ok(VarChangeResult::Ok)
                }
                None => Err(VlcError::Generic("choice not found".into())),
            }
        }
        VarChangeAction::ChoicesCount => Ok(VarChangeResult::Count(var.choices.len())),
        VarChangeAction::ClearChoices => {
            var.choices.clear();
            trigger_list_callbacks(obj, name, VLC_VAR_CLEARCHOICES, None, guard);
            Ok(VarChangeResult::Ok)
        }
        VarChangeAction::SetValue(mut new_val) => {
            var.check_value(&mut new_val);
            var.val = new_val;
            Ok(VarChangeResult::Ok)
        }
        VarChangeAction::GetChoices => {
            let list = var
                .choices
                .iter()
                .map(|c| (c.value.clone(), c.text.clone()))
                .collect();
            Ok(VarChangeResult::Choices(list))
        }
        VarChangeAction::SetText(text) => {
            var.text = text.map(str::to_owned);
            Ok(VarChangeResult::Ok)
        }
        VarChangeAction::GetText => Ok(VarChangeResult::Text(var.text.clone())),
    }
}

/// Performs an atomic read-modify-write on a boolean or integer variable (`var_GetAndSet`).
pub fn var_get_and_set(
    obj: &VlcObject,
    name: &str,
    op: VlcVarAtomicOp,
    val: &mut VarValue,
) -> VlcResult<()> {
    let mut guard = lock_and_wait_unused(obj, name);
    let var = guard.var_root.get_mut(name).ok_or(VlcError::NoVar)?;
    let old_val = var.val.clone();

    match op {
        VlcVarAtomicOp::BoolToggle => {
            if (var.var_type & VLC_VAR_CLASS) != VLC_VAR_BOOL {
                return Err(VlcError::BadVar);
            }
            if let VarValue::Bool(ref mut b) = var.val {
                *b = !*b;
            }
        }
        VlcVarAtomicOp::IntegerAdd => {
            if (var.var_type & VLC_VAR_CLASS) != VLC_VAR_INTEGER {
                return Err(VlcError::BadVar);
            }
            let delta = val.as_int().ok_or(VlcError::BadVar)?;
            if let VarValue::Int(ref mut i) = var.val {
                *i = i.wrapping_add(delta);
            }
        }
        VlcVarAtomicOp::IntegerOr => {
            if (var.var_type & VLC_VAR_CLASS) != VLC_VAR_INTEGER {
                return Err(VlcError::BadVar);
            }
            let mask = val.as_int().ok_or(VlcError::BadVar)?;
            if let VarValue::Int(ref mut i) = var.val {
                *i |= mask;
            }
        }
        VlcVarAtomicOp::IntegerNAnd => {
            if (var.var_type & VLC_VAR_CLASS) != VLC_VAR_INTEGER {
                return Err(VlcError::BadVar);
            }
            let mask = val.as_int().ok_or(VlcError::BadVar)?;
            if let VarValue::Int(ref mut i) = var.val {
                *i &= !mask;
            }
        }
    }

    let mut checked = var.val.clone();
    var.check_value(&mut checked);
    var.val = checked.clone();
    *val = checked;

    trigger_value_callbacks(obj, name, &old_val, guard);
    Ok(())
}

/// Returns the variable's type and flags (`var_Type`), or `0` if absent.
pub fn var_type(obj: &VlcObject, name: &str) -> u32 {
    let guard = obj.internals.lock().unwrap_or_else(|e| e.into_inner());
    match guard.var_root.get(name) {
        Some(var) => {
            let mut t = var.var_type;
            if !var.choices.is_empty() {
                t |= VLC_VAR_HASCHOICE;
            }
            t
        }
        None => 0,
    }
}

/// Sets a variable after checking `expected_type` (0 skips type check) (`var_SetChecked`).
pub fn var_set_checked(
    obj: &VlcObject,
    name: &str,
    expected_type: u32,
    mut val: VarValue,
) -> VlcResult<()> {
    let mut guard = lock_and_wait_unused(obj, name);
    let var = guard.var_root.get_mut(name).ok_or(VlcError::NoVar)?;

    let var_class = var.var_type & VLC_VAR_CLASS;
    if (expected_type != 0 && var_class != expected_type) || var_class == VLC_VAR_VOID {
        return Err(VlcError::BadVar);
    }

    let old_val = var.val.clone();
    var.check_value(&mut val);
    var.val = val;

    trigger_value_callbacks(obj, name, &old_val, guard);
    Ok(())
}

/// Sets a variable without an explicit expected-type filter (`var_Set`).
pub fn var_set(obj: &VlcObject, name: &str, val: VarValue) -> VlcResult<()> {
    var_set_checked(obj, name, 0, val)
}

/// Reads a variable after checking `expected_type` (0 skips type check) (`var_GetChecked`).
pub fn var_get_checked(obj: &VlcObject, name: &str, expected_type: u32) -> VlcResult<VarValue> {
    let guard = obj.internals.lock().unwrap_or_else(|e| e.into_inner());
    let var = guard.var_root.get(name).ok_or(VlcError::NoVar)?;
    let var_class = var.var_type & VLC_VAR_CLASS;
    if (expected_type != 0 && var_class != expected_type) || var_class == VLC_VAR_VOID {
        return Err(VlcError::BadVar);
    }
    Ok(var.val.clone())
}

/// Reads a variable without an explicit expected-type filter (`var_Get`).
pub fn var_get(obj: &VlcObject, name: &str) -> VlcResult<VarValue> {
    var_get_checked(obj, name, 0)
}

/// Registers a value-change callback (`var_AddCallback`).
///
/// Callbacks execute in LIFO order matching VLC's prepended callback list.
/// Returns `None` if the variable does not exist.
pub fn var_add_callback(
    obj: &VlcObject,
    name: &str,
    tag: usize,
    cb: ValueCallbackFn,
) -> Option<CallbackToken> {
    let mut guard = lock_and_wait_unused(obj, name);
    let var = guard.var_root.get_mut(name)?;
    let id = CallbackToken(NEXT_CALLBACK_ID.fetch_add(1, AtomicOrdering::Relaxed));
    var.value_callbacks.insert(
        0,
        ValueCallbackEntry { id, tag, cb },
    );
    Some(id)
}

/// Deregisters a value-change callback by token (`var_DelCallback`).
pub fn var_del_callback(obj: &VlcObject, name: &str, token: CallbackToken) -> bool {
    let mut guard = lock_and_wait_unused(obj, name);
    let Some(var) = guard.var_root.get_mut(name) else {
        return false;
    };
    if let Some(pos) = var.value_callbacks.iter().position(|e| e.id == token) {
        var.value_callbacks.remove(pos);
        true
    } else {
        false
    }
}

/// Deregisters the most recently added value callback matching `tag` (`var_DelCallback` tag match).
pub fn var_del_callback_by_tag(obj: &VlcObject, name: &str, tag: usize) -> bool {
    let mut guard = lock_and_wait_unused(obj, name);
    let Some(var) = guard.var_root.get_mut(name) else {
        return false;
    };
    if let Some(pos) = var.value_callbacks.iter().position(|e| e.tag == tag) {
        var.value_callbacks.remove(pos);
        true
    } else {
        false
    }
}

/// Fires all value callbacks without altering the variable's value (`var_TriggerCallback`).
pub fn var_trigger_callback(obj: &VlcObject, name: &str) {
    let guard = lock_and_wait_unused(obj, name);
    let current = match guard.var_root.get(name) {
        Some(v) => v.val.clone(),
        None => return,
    };
    trigger_value_callbacks(obj, name, &current, guard);
}

/// Registers a choice-list callback (`var_AddListCallback`).
pub fn var_add_list_callback(
    obj: &VlcObject,
    name: &str,
    tag: usize,
    cb: ListCallbackFn,
) -> Option<CallbackToken> {
    let mut guard = lock_and_wait_unused(obj, name);
    let var = guard.var_root.get_mut(name)?;
    let id = CallbackToken(NEXT_CALLBACK_ID.fetch_add(1, AtomicOrdering::Relaxed));
    var.list_callbacks.insert(
        0,
        ListCallbackEntry { id, tag, cb },
    );
    Some(id)
}

/// Deregisters a choice-list callback by token (`var_DelListCallback`).
pub fn var_del_list_callback(obj: &VlcObject, name: &str, token: CallbackToken) -> bool {
    let mut guard = lock_and_wait_unused(obj, name);
    let Some(var) = guard.var_root.get_mut(name) else {
        return false;
    };
    if let Some(pos) = var.list_callbacks.iter().position(|e| e.id == token) {
        var.list_callbacks.remove(pos);
        true
    } else {
        false
    }
}

/// Deregisters the most recently added list callback matching `tag`.
pub fn var_del_list_callback_by_tag(obj: &VlcObject, name: &str, tag: usize) -> bool {
    let mut guard = lock_and_wait_unused(obj, name);
    let Some(var) = guard.var_root.get_mut(name) else {
        return false;
    };
    if let Some(pos) = var.list_callbacks.iter().position(|e| e.tag == tag) {
        var.list_callbacks.remove(pos);
        true
    } else {
        false
    }
}

// ---------------------------------------------------------------------------
// Parsing helpers (var_OptionParse, var_LocationParse)
// ---------------------------------------------------------------------------

/// Parses a C `strtoll(..., 0)` integer prefix: optional whitespace, optional sign,
/// `0x`/`0X` hex, `0` octal, or decimal. Returns `(value, remainder)` if at least
/// one digit was consumed.
fn parse_c_strtoll_auto(input: &str) -> Option<(i64, &str)> {
    let s = input.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let (negative, s) = if let Some(rest) = s.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = s.strip_prefix('+') {
        (false, rest)
    } else {
        (false, s)
    };

    let (radix, digits) = if let Some(rest) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"))
    {
        if rest.as_bytes().first().is_some_and(u8::is_ascii_hexdigit) {
            (16u32, rest)
        } else {
            (8u32, s)
        }
    } else if s.starts_with('0') {
        (8u32, s)
    } else {
        (10u32, s)
    };

    let bytes = digits.as_bytes();
    let mut idx = 0usize;
    let mut acc: u64 = 0;
    let mut overflow = false;
    while idx < bytes.len() {
        let ch = bytes[idx] as char;
        let Some(d) = ch.to_digit(radix) else {
            break;
        };
        if let Some(next) = acc
            .checked_mul(radix as u64)
            .and_then(|v| v.checked_add(d as u64))
        {
            acc = next;
        } else {
            overflow = true;
        }
        idx += 1;
    }

    if idx == 0 {
        return None;
    }

    let val = if overflow {
        if negative { i64::MIN } else { i64::MAX }
    } else if negative {
        if acc >= (i64::MAX as u64) + 1 {
            i64::MIN
        } else {
            -(acc as i64)
        }
    } else if acc > i64::MAX as u64 {
        i64::MAX
    } else {
        acc as i64
    };

    Some((val, &digits[idx..]))
}

/// Parses a C `strtoul(..., 10)` unsigned base-10 integer prefix.
fn parse_c_strtoul_dec(input: &str) -> (u32, &str) {
    let s = input.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let bytes = s.as_bytes();
    let mut idx = 0usize;
    let mut acc: u64 = 0;
    while idx < bytes.len() {
        let b = bytes[idx];
        if !b.is_ascii_digit() {
            break;
        }
        acc = acc
            .saturating_mul(10)
            .saturating_add((b - b'0') as u64)
            .min(u32::MAX as u64);
        idx += 1;
    }
    (acc as u32, &s[idx..])
}

/// Parses a C-locale float prefix (`vlc_atof_c`).
fn parse_c_atof(input: &str) -> f32 {
    let s = input.trim_start_matches(|c: char| c.is_ascii_whitespace());
    if let Ok(v) = s.parse::<f32>() {
        return v;
    }
    // Fall back to longest valid float prefix (matching strtof behavior).
    let mut end = s.len();
    while end > 0 {
        if let Ok(v) = s[..end].parse::<f32>() {
            return v;
        }
        end -= 1;
    }
    0.0
}

/// Parses a stringified option of the form `[no[-]]foo[=bar]` and creates/sets
/// the corresponding variable on `obj` (`var_OptionParse`).
pub fn var_option_parse(obj: &VlcObject, option: &str, trusted: bool) {
    let opt = option.strip_prefix(':').unwrap_or(option);
    if opt.is_empty() {
        return;
    }

    let (mut name, value) = match opt.split_once('=') {
        Some((n, v)) => (n, Some(v)),
        None => (opt, None),
    };

    let mut is_no = false;
    let mut var_type = obj.config.get_type(name);
    if var_type == 0 && value.is_none() {
        if let Some(stripped) = name.strip_prefix("no-") {
            name = stripped;
        } else if let Some(stripped) = name.strip_prefix("no") {
            name = stripped;
        } else {
            return;
        }
        is_no = true;
        var_type = obj.config.get_type(name);
    }

    if var_type == 0 {
        return;
    }

    if var_type != VLC_VAR_BOOL && value.is_none_or(str::is_empty) {
        return;
    }

    if !trusted && !obj.config.is_safe(name) {
        return;
    }

    if var_create(obj, name, var_type).is_err() {
        return;
    }

    let val = match var_type {
        VLC_VAR_BOOL => {
            let b = if let Some(v) = value {
                match parse_c_strtoll_auto(v) {
                    Some((num, _)) => num != 0,
                    None => v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("yes"),
                }
            } else {
                !is_no
            };
            VarValue::Bool(b)
        }
        VLC_VAR_INTEGER => {
            let i = value
                .and_then(parse_c_strtoll_auto)
                .map_or(0, |(num, _)| num);
            VarValue::Int(i)
        }
        VLC_VAR_FLOAT => {
            let f = value.map_or(0.0, parse_c_atof);
            VarValue::Float(f)
        }
        VLC_VAR_STRING => VarValue::String(value.unwrap_or("").to_owned()),
        _ => return,
    };

    let _ = var_set(obj, name, val);
}

/// Parses colon- or semicolon-separated MRL options with a prefix (`var_LocationParse`).
///
/// Always passes `trusted = false`, matching VLC's security policy for MRL options.
pub fn var_location_parse(obj: &VlcObject, mrl: &str, prefix: &str) -> VlcResult<()> {
    let mut rest = mrl;
    while !rest.is_empty() {
        rest = rest.trim_start_matches([':', ';']);
        let len = rest.find([':', ';']).unwrap_or(rest.len());
        let segment = &rest[..len];
        let mut buf = String::with_capacity(prefix.len() + segment.len());
        buf.push_str(prefix);
        buf.push_str(segment);
        var_option_parse(obj, &buf, false);
        rest = &rest[len..];
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Inheritance & Rational parsing (var_Inherit, var_InheritURational, var_GetAllNames)
// ---------------------------------------------------------------------------

/// Walks the object hierarchy and falls back to config (`var_Inherit`).
pub fn var_inherit(obj: &VlcObject, name: &str, var_type: u32) -> VlcResult<VarValue> {
    let var_class = var_type & VLC_VAR_CLASS;

    let mut cur = Some(obj);
    while let Some(o) = cur {
        if let Ok(val) = var_get_checked(o, name, var_class) {
            return Ok(val);
        }
        cur = o.parent().map(Arc::as_ref);
    }

    match var_class {
        VLC_VAR_STRING => Ok(VarValue::String(obj.config.get_psz(name).unwrap_or_default())),
        VLC_VAR_FLOAT => Ok(VarValue::Float(obj.config.get_float(name))),
        VLC_VAR_INTEGER => Ok(VarValue::Int(obj.config.get_int(name))),
        VLC_VAR_BOOL => Ok(VarValue::Bool(obj.config.get_int(name) > 0)),
        VLC_VAR_ADDRESS => Err(VlcError::NoVar),
        _ => Err(VlcError::BadVar),
    }
}

/// Reduces an unsigned fraction `(num, den)` by its GCD (`vlc_ureduce`).
pub fn vlc_ureduce(num: u32, den: u32) -> VlcRational {
    let mut a = num;
    let mut b = den;
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    if a == 0 {
        VlcRational::new(0, 0)
    } else {
        VlcRational::new(num / a, den / a)
    }
}

/// Inherits a string variable and parses it as a reduced unsigned rational (`var_InheritURational`).
///
/// Accepts integers (`"30"`), fractions (`"30000:1001"` or `"30000/1001"`),
/// and decimal floats (`"29.97"`). Fractions with zero denominator (`"1/0"`, `"0/0"`)
/// are preserved as valid in VLC.
pub fn var_inherit_urational(obj: &VlcObject, var_name: &str) -> VlcResult<VlcRational> {
    let Some(s) = var_inherit_string(obj, var_name) else {
        return Err(VlcError::Generic("missing rational variable".into()));
    };

    let (mut n, sep) = parse_c_strtoul_dec(&s);
    let mut d: u32;

    if sep.is_empty() {
        d = 1;
    } else if let Some(after_sep) = sep.strip_prefix(':').or_else(|| sep.strip_prefix('/')) {
        let (parsed_d, rem) = parse_c_strtoul_dec(after_sep);
        if !rem.is_empty() {
            return Err(VlcError::Generic("trailing characters in fraction".into()));
        }
        d = parsed_d;
    } else if let Some(after_dot) = sep.strip_prefix('.') {
        d = 1;
        for b in after_dot.bytes() {
            if !b.is_ascii_digit() {
                return Err(VlcError::Generic("invalid decimal digit".into()));
            }
            n = n.saturating_mul(10).saturating_add((b - b'0') as u32);
            d = d.saturating_mul(10);
        }
    } else {
        return Err(VlcError::Generic("invalid rational separator".into()));
    }

    if n == 0 {
        Ok(VlcRational::new(0, if d != 0 { 1 } else { 0 }))
    } else if d == 0 {
        Ok(VlcRational::new(1, 0))
    } else {
        Ok(vlc_ureduce(n, d))
    }
}

/// Returns a sorted list of all variable names on `obj` (`var_GetAllNames`).
pub fn var_get_all_names(obj: &VlcObject) -> Vec<String> {
    let guard = obj.internals.lock().unwrap_or_else(|e| e.into_inner());
    guard.var_root.values().map(|v| v.name.clone()).collect()
}

// ---------------------------------------------------------------------------
// Typed inline helpers (from include/vlc_variables.h)
// ---------------------------------------------------------------------------

pub fn var_set_integer(obj: &VlcObject, name: &str, i: i64) -> VlcResult<()> {
    var_set_checked(obj, name, VLC_VAR_INTEGER, VarValue::Int(i))
}

pub fn var_set_bool(obj: &VlcObject, name: &str, b: bool) -> VlcResult<()> {
    var_set_checked(obj, name, VLC_VAR_BOOL, VarValue::Bool(b))
}

pub fn var_set_coords(obj: &VlcObject, name: &str, x: i32, y: i32) -> VlcResult<()> {
    var_set_checked(obj, name, VLC_VAR_COORDS, VarValue::Coords { x, y })
}

pub fn var_set_float(obj: &VlcObject, name: &str, f: f32) -> VlcResult<()> {
    var_set_checked(obj, name, VLC_VAR_FLOAT, VarValue::Float(f))
}

pub fn var_set_string(obj: &VlcObject, name: &str, s: &str) -> VlcResult<()> {
    var_set_checked(obj, name, VLC_VAR_STRING, VarValue::String(s.to_owned()))
}

pub fn var_set_address(obj: &VlcObject, name: &str, addr: usize) -> VlcResult<()> {
    var_set_checked(obj, name, VLC_VAR_ADDRESS, VarValue::Address(addr))
}

pub fn var_get_integer(obj: &VlcObject, name: &str) -> i64 {
    var_get_checked(obj, name, VLC_VAR_INTEGER)
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or(0)
}

pub fn var_get_bool(obj: &VlcObject, name: &str) -> bool {
    var_get_checked(obj, name, VLC_VAR_BOOL)
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

pub fn var_get_coords(obj: &VlcObject, name: &str) -> (i32, i32) {
    var_get_checked(obj, name, VLC_VAR_COORDS)
        .ok()
        .and_then(|v| v.as_coords())
        .unwrap_or((0, 0))
}

pub fn var_get_float(obj: &VlcObject, name: &str) -> f32 {
    var_get_checked(obj, name, VLC_VAR_FLOAT)
        .ok()
        .and_then(|v| v.as_float())
        .unwrap_or(0.0)
}

pub fn var_get_string(obj: &VlcObject, name: &str) -> Option<String> {
    var_get_checked(obj, name, VLC_VAR_STRING)
        .ok()
        .and_then(|v| match v {
            VarValue::String(s) => Some(s),
            _ => None,
        })
}

pub fn var_get_non_empty_string(obj: &VlcObject, name: &str) -> Option<String> {
    var_get_string(obj, name).filter(|s| !s.is_empty())
}

pub fn var_get_address(obj: &VlcObject, name: &str) -> Option<usize> {
    var_get_checked(obj, name, VLC_VAR_ADDRESS)
        .ok()
        .and_then(|v| v.as_address())
}

pub fn var_inc_integer(obj: &VlcObject, name: &str) -> i64 {
    let mut val = VarValue::Int(1);
    if var_get_and_set(obj, name, VlcVarAtomicOp::IntegerAdd, &mut val).is_ok() {
        val.as_int().unwrap_or(0)
    } else {
        0
    }
}

pub fn var_dec_integer(obj: &VlcObject, name: &str) -> i64 {
    let mut val = VarValue::Int(-1);
    if var_get_and_set(obj, name, VlcVarAtomicOp::IntegerAdd, &mut val).is_ok() {
        val.as_int().unwrap_or(0)
    } else {
        0
    }
}

pub fn var_or_integer(obj: &VlcObject, name: &str, v: u32) -> u64 {
    let mut val = VarValue::Int(v as i64);
    if var_get_and_set(obj, name, VlcVarAtomicOp::IntegerOr, &mut val).is_ok() {
        val.as_int().unwrap_or(0) as u64
    } else {
        0
    }
}

pub fn var_nand_integer(obj: &VlcObject, name: &str, v: u32) -> u64 {
    let mut val = VarValue::Int(v as i64);
    if var_get_and_set(obj, name, VlcVarAtomicOp::IntegerNAnd, &mut val).is_ok() {
        val.as_int().unwrap_or(0) as u64
    } else {
        0
    }
}

pub fn var_toggle_bool(obj: &VlcObject, name: &str) -> bool {
    let mut val = VarValue::Bool(false);
    if var_get_and_set(obj, name, VlcVarAtomicOp::BoolToggle, &mut val).is_ok() {
        val.as_bool().unwrap_or(false)
    } else {
        false
    }
}

pub fn var_count_choices(obj: &VlcObject, name: &str) -> usize {
    match var_change(obj, name, VarChangeAction::ChoicesCount) {
        Ok(VarChangeResult::Count(c)) => c,
        _ => 0,
    }
}

pub fn var_create_get_integer(obj: &VlcObject, name: &str) -> i64 {
    let _ = var_create(obj, name, VLC_VAR_INTEGER | VLC_VAR_DOINHERIT);
    var_get_integer(obj, name)
}

pub fn var_create_get_bool(obj: &VlcObject, name: &str) -> bool {
    let _ = var_create(obj, name, VLC_VAR_BOOL | VLC_VAR_DOINHERIT);
    var_get_bool(obj, name)
}

pub fn var_create_get_float(obj: &VlcObject, name: &str) -> f32 {
    let _ = var_create(obj, name, VLC_VAR_FLOAT | VLC_VAR_DOINHERIT);
    var_get_float(obj, name)
}

pub fn var_create_get_string(obj: &VlcObject, name: &str) -> Option<String> {
    let _ = var_create(obj, name, VLC_VAR_STRING | VLC_VAR_DOINHERIT);
    var_get_string(obj, name)
}

pub fn var_create_get_non_empty_string(obj: &VlcObject, name: &str) -> Option<String> {
    let _ = var_create(obj, name, VLC_VAR_STRING | VLC_VAR_DOINHERIT);
    var_get_non_empty_string(obj, name)
}

pub fn var_create_get_address(obj: &VlcObject, name: &str) -> Option<usize> {
    let _ = var_create(obj, name, VLC_VAR_ADDRESS | VLC_VAR_DOINHERIT);
    var_get_address(obj, name)
}

pub fn var_create_get_integer_command(obj: &VlcObject, name: &str) -> i64 {
    let _ = var_create(
        obj,
        name,
        VLC_VAR_INTEGER | VLC_VAR_DOINHERIT | VLC_VAR_ISCOMMAND,
    );
    var_get_integer(obj, name)
}

pub fn var_create_get_bool_command(obj: &VlcObject, name: &str) -> bool {
    let _ = var_create(
        obj,
        name,
        VLC_VAR_BOOL | VLC_VAR_DOINHERIT | VLC_VAR_ISCOMMAND,
    );
    var_get_bool(obj, name)
}

pub fn var_create_get_float_command(obj: &VlcObject, name: &str) -> f32 {
    let _ = var_create(
        obj,
        name,
        VLC_VAR_FLOAT | VLC_VAR_DOINHERIT | VLC_VAR_ISCOMMAND,
    );
    var_get_float(obj, name)
}

pub fn var_create_get_string_command(obj: &VlcObject, name: &str) -> Option<String> {
    let _ = var_create(
        obj,
        name,
        VLC_VAR_STRING | VLC_VAR_DOINHERIT | VLC_VAR_ISCOMMAND,
    );
    var_get_string(obj, name)
}

pub fn var_create_get_non_empty_string_command(obj: &VlcObject, name: &str) -> Option<String> {
    let _ = var_create(
        obj,
        name,
        VLC_VAR_STRING | VLC_VAR_DOINHERIT | VLC_VAR_ISCOMMAND,
    );
    var_get_non_empty_string(obj, name)
}

pub fn var_inherit_bool(obj: &VlcObject, name: &str) -> bool {
    var_inherit(obj, name, VLC_VAR_BOOL)
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

pub fn var_inherit_integer(obj: &VlcObject, name: &str) -> i64 {
    var_inherit(obj, name, VLC_VAR_INTEGER)
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or(0)
}

pub fn var_inherit_float(obj: &VlcObject, name: &str) -> f32 {
    var_inherit(obj, name, VLC_VAR_FLOAT)
        .ok()
        .and_then(|v| v.as_float())
        .unwrap_or(0.0)
}

pub fn var_inherit_string(obj: &VlcObject, name: &str) -> Option<String> {
    match var_inherit(obj, name, VLC_VAR_STRING) {
        Ok(VarValue::String(s)) if !s.is_empty() => Some(s),
        _ => None,
    }
}

pub fn var_inherit_address(obj: &VlcObject, name: &str) -> Option<usize> {
    var_inherit(obj, name, VLC_VAR_ADDRESS)
        .ok()
        .and_then(|v| v.as_address())
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI64, AtomicUsize};

    #[test]
    fn create_bounds_step_and_atomic_ops() {
        let obj = VlcObject::new("test");
        var_create(&obj, "vol", VLC_VAR_INTEGER).unwrap();
        var_change(
            &obj,
            "vol",
            VarChangeAction::SetMinMax {
                min: VarValue::Int(0),
                max: VarValue::Int(100),
            },
        )
        .unwrap();
        var_change(&obj, "vol", VarChangeAction::SetStep(VarValue::Int(5))).unwrap();

        // 13 rounds to nearest step 15; 250 clamps to 100.
        var_set_integer(&obj, "vol", 13).unwrap();
        assert_eq!(var_get_integer(&obj, "vol"), 15);
        var_set_integer(&obj, "vol", 250).unwrap();
        assert_eq!(var_get_integer(&obj, "vol"), 100);

        // Atomic bit/add operations and refcounted destruction.
        var_create(&obj, "flags", VLC_VAR_INTEGER).unwrap();
        var_create(&obj, "flags", VLC_VAR_INTEGER | VLC_VAR_ISCOMMAND).unwrap();
        assert_eq!(var_type(&obj, "flags") & VLC_VAR_ISCOMMAND, VLC_VAR_ISCOMMAND);
        assert_eq!(var_or_integer(&obj, "flags", 0b1010), 0b1010);
        assert_eq!(var_nand_integer(&obj, "flags", 0b0010), 0b1000);
        assert_eq!(var_inc_integer(&obj, "flags"), 9);
        assert_eq!(var_dec_integer(&obj, "flags"), 8);

        var_destroy(&obj, "flags");
        assert_ne!(var_type(&obj, "flags"), 0);
        var_destroy(&obj, "flags");
        assert_eq!(var_type(&obj, "flags"), 0);
    }

    #[test]
    fn choices_and_callbacks_lifo() {
        let obj = VlcObject::new("test");
        var_create(&obj, "mode", VLC_VAR_STRING).unwrap();

        let list_events = Arc::new(AtomicUsize::new(0));
        let le_clone = Arc::clone(&list_events);
        let ltok = var_add_list_callback(
            &obj,
            "mode",
            1,
            Arc::new(move |_, _, action, _| {
                if action == VLC_VAR_ADDCHOICE || action == VLC_VAR_DELCHOICE {
                    le_clone.fetch_add(1, AtomicOrdering::SeqCst);
                }
                0
            }),
        )
        .unwrap();

        var_change(
            &obj,
            "mode",
            VarChangeAction::AddChoice {
                value: VarValue::String("fast".into()),
                text: Some("Fast"),
            },
        )
        .unwrap();
        var_change(
            &obj,
            "mode",
            VarChangeAction::AddChoice {
                value: VarValue::String("hq".into()),
                text: Some("High Quality"),
            },
        )
        .unwrap();
        assert_eq!(var_count_choices(&obj, "mode"), 2);
        assert_eq!(var_type(&obj, "mode") & VLC_VAR_HASCHOICE, VLC_VAR_HASCHOICE);

        var_change(
            &obj,
            "mode",
            VarChangeAction::DelChoice(VarValue::String("fast".into())),
        )
        .unwrap();
        assert_eq!(var_count_choices(&obj, "mode"), 1);
        assert_eq!(list_events.load(AtomicOrdering::SeqCst), 3);
        assert!(var_del_list_callback(&obj, "mode", ltok));

        // Value callbacks fire in LIFO order and can be deleted cleanly.
        let order = Arc::new(Mutex::new(Vec::new()));
        let o1 = Arc::clone(&order);
        let t1 = var_add_callback(
            &obj,
            "mode",
            10,
            Arc::new(move |_, _, _, _| {
                o1.lock().unwrap().push(1);
                0
            }),
        )
        .unwrap();
        let o2 = Arc::clone(&order);
        let t2 = var_add_callback(
            &obj,
            "mode",
            20,
            Arc::new(move |_, _, _, _| {
                o2.lock().unwrap().push(2);
                0
            }),
        )
        .unwrap();

        var_set_string(&obj, "mode", "hq").unwrap();
        assert_eq!(*order.lock().unwrap(), vec![2, 1]);
        assert!(var_del_callback(&obj, "mode", t2));
        assert!(var_del_callback_by_tag(&obj, "mode", 10));
        let _ = t1;
    }

    #[test]
    fn inheritance_option_parse_and_location_parse() {
        let cfg = Arc::new(MemoryConfigProvider::new());
        cfg.insert("deinterlace", VLC_VAR_BOOL, true, VarValue::Bool(false));
        cfg.insert("caching", VLC_VAR_INTEGER, true, VarValue::Int(300));
        cfg.insert("secret-exec", VLC_VAR_STRING, false, VarValue::String(String::new()));
        cfg.insert("rate", VLC_VAR_FLOAT, true, VarValue::Float(1.0));

        let parent = VlcObject::with_config("parent", cfg);
        var_create(&parent, "shared-id", VLC_VAR_INTEGER).unwrap();
        var_set_integer(&parent, "shared-id", 42).unwrap();

        let child = VlcObject::new_child(Arc::clone(&parent), "child");
        assert_eq!(var_inherit_integer(&child, "shared-id"), 42);
        assert_eq!(var_inherit_integer(&child, "caching"), 300);

        // Untrusted MRL parsing sets safe options and ignores unsafe ones.
        var_location_parse(&child, ":deinterlace:caching=0x100:secret-exec=bad:rate=1.5", "")
            .unwrap();
        assert!(var_get_bool(&child, "deinterlace"));
        assert_eq!(var_get_integer(&child, "caching"), 256);
        assert!((var_get_float(&child, "rate") - 1.5).abs() < 1e-6);
        assert_eq!(var_type(&child, "secret-exec"), 0);

        // "no-" boolean negation.
        var_option_parse(&child, "no-deinterlace", false);
        assert!(!var_get_bool(&child, "deinterlace"));

        // Names are sorted.
        let names = var_get_all_names(&child);
        assert_eq!(names, vec!["caching", "deinterlace", "rate"]);
    }

    #[test]
    fn inherit_urational_formats() {
        let obj = VlcObject::new("rational");
        var_create(&obj, "fps", VLC_VAR_STRING).unwrap();

        var_set_string(&obj, "fps", "30000/1001").unwrap();
        assert_eq!(var_inherit_urational(&obj, "fps").unwrap(), VlcRational::new(30000, 1001));

        var_set_string(&obj, "fps", "60:2").unwrap();
        assert_eq!(var_inherit_urational(&obj, "fps").unwrap(), VlcRational::new(30, 1));

        var_set_string(&obj, "fps", "29.97").unwrap();
        assert_eq!(var_inherit_urational(&obj, "fps").unwrap(), VlcRational::new(2997, 100));

        var_set_string(&obj, "fps", "0/0").unwrap();
        assert_eq!(var_inherit_urational(&obj, "fps").unwrap(), VlcRational::new(0, 0));

        var_set_string(&obj, "fps", "bad").unwrap();
        assert!(var_inherit_urational(&obj, "fps").is_err());

        // Trigger callback preserves value while invoking handler.
        let seen = Arc::new(AtomicI64::new(0));
        let seen_cb = Arc::clone(&seen);
        var_create(&obj, "ping", VLC_VAR_INTEGER).unwrap();
        var_set_integer(&obj, "ping", 77).unwrap();
        var_add_callback(
            &obj,
            "ping",
            1,
            Arc::new(move |_, _, old_v, new_v| {
                if old_v == new_v {
                    seen_cb.store(new_v.as_int().unwrap_or(0), AtomicOrdering::SeqCst);
                }
                0
            }),
        );
        var_trigger_callback(&obj, "ping");
        assert_eq!(seen.load(AtomicOrdering::SeqCst), 77);
    }
}
