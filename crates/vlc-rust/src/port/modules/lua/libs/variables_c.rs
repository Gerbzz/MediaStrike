//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/variables.c`
//! (and `modules/lua/libs/variables.h`) — Generic Lua <-> VLC variables interface.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `modules/lua/libs/variables.c` (~392 LOC)
//! - Copyright (C) 2007-2010 the VideoLAN team
//! - Authors: Antoine Cellerier <dionoea at videolan tod org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)

use std::collections::BTreeMap;

use crate::prelude::*;

// ============================================================================
// VLC Variable Constants (`include/vlc_variables.h`)
// ============================================================================

/// Mask extracting the full variable type (`VLC_VAR_TYPE`).
pub const VLC_VAR_TYPE: u32 = 0x00ff;
/// Mask extracting the base variable class (`VLC_VAR_CLASS`).
pub const VLC_VAR_CLASS: u32 = 0x00f0;
/// Mask extracting additive variable flags (`VLC_VAR_FLAGS`).
pub const VLC_VAR_FLAGS: u32 = 0xff00;

/// Variable class: void (`VLC_VAR_VOID`).
pub const VLC_VAR_VOID: u32 = 0x0010;
/// Variable class: boolean (`VLC_VAR_BOOL`).
pub const VLC_VAR_BOOL: u32 = 0x0020;
/// Variable class: 64-bit integer (`VLC_VAR_INTEGER`).
pub const VLC_VAR_INTEGER: u32 = 0x0030;
/// Variable class: UTF-8 string (`VLC_VAR_STRING`).
pub const VLC_VAR_STRING: u32 = 0x0040;
/// Variable class: 32-bit float (`VLC_VAR_FLOAT`).
pub const VLC_VAR_FLOAT: u32 = 0x0050;
/// Variable class: raw pointer address (`VLC_VAR_ADDRESS`).
pub const VLC_VAR_ADDRESS: u32 = 0x0070;
/// Variable class: 2D integer coordinates (`VLC_VAR_COORDS`).
pub const VLC_VAR_COORDS: u32 = 0x00a0;

/// Additive flag: variable maintains a choice list (`VLC_VAR_HASCHOICE`).
pub const VLC_VAR_HASCHOICE: u32 = 0x0100;
/// Additive flag: variable is a callable command (`VLC_VAR_ISCOMMAND`).
pub const VLC_VAR_ISCOMMAND: u32 = 0x2000;
/// Creation flag: inherit value from parents/config (`VLC_VAR_DOINHERIT`).
pub const VLC_VAR_DOINHERIT: u32 = 0x8000;

/// Variable action: retrieve choices list (`VLC_VAR_GETCHOICES`).
pub const VLC_VAR_GETCHOICES: u32 = 0x0024;
/// Variable action: retrieve choice count (`VLC_VAR_CHOICESCOUNT`).
pub const VLC_VAR_CHOICESCOUNT: u32 = 0x0026;

/// VLC status code: success (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;
/// VLC status code: generic error (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;
/// VLC status code: object not found (`VLC_ENOOBJ`).
pub const VLC_ENOOBJ: i32 = -3;
/// VLC status code: variable not found (`VLC_ENOVAR`).
pub const VLC_ENOVAR: i32 = -5;
/// VLC status code: invalid variable type (`VLC_EBADVAR`).
pub const VLC_EBADVAR: i32 = -6;

// ============================================================================
// VLC Object / Variable / Config Model
// ============================================================================

/// Opaque handle identifying a `vlc_object_t` within a [`VlcObjectStore`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct VlcObjectId(pub usize);

/// A selectable choice entry on a VLC variable (`VLC_VAR_GETCHOICES`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVarChoice {
    pub value: VlcValue,
    pub text: Option<String>,
}

/// Stored metadata, current value, choices, and callback telemetry for one variable.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVarEntry {
    pub var_type: u32,
    pub value: VlcValue,
    pub choices: Vec<VlcVarChoice>,
    pub callback_count: u64,
    pub last_callback_old: Option<VlcValue>,
    pub last_callback_new: Option<VlcValue>,
}

impl VlcVarEntry {
    fn default_value_for(var_type: u32) -> VlcValue {
        match var_type & VLC_VAR_CLASS {
            VLC_VAR_VOID => VlcValue::Void,
            VLC_VAR_BOOL => VlcValue::Bool(false),
            VLC_VAR_INTEGER => VlcValue::Int(0),
            VLC_VAR_STRING => VlcValue::String(String::new()),
            VLC_VAR_FLOAT => VlcValue::Float(0.0),
            VLC_VAR_COORDS => VlcValue::Coords { x: 0, y: 0 },
            _ => VlcValue::Void,
        }
    }

    fn new(var_type: u32) -> Self {
        Self {
            var_type,
            value: Self::default_value_for(var_type),
            choices: Vec::new(),
            callback_count: 0,
            last_callback_old: None,
            last_callback_new: None,
        }
    }
}

/// In-memory representation of a `vlc_object_t` holding object variables and parent links.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcObject {
    pub id: VlcObjectId,
    pub parent: Option<VlcObjectId>,
    pub is_libvlc: bool,
    pub vars: BTreeMap<String, VlcVarEntry>,
}

/// Configuration item entry used by `config_GetType` and `var_Inherit` fallback.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcConfigItem {
    pub var_type: u32,
    pub value: VlcValue,
}

/// Pure-Rust store backing `vlc_object_t`, `var_*`, and `config_GetType`.
#[derive(Debug, Clone)]
pub struct VlcObjectStore {
    objects: Vec<VlcObject>,
    config: BTreeMap<String, VlcConfigItem>,
}

impl Default for VlcObjectStore {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcObjectStore {
    /// Creates a new object store with a root `libvlc` instance at [`VlcObjectId(0)`].
    pub fn new() -> Self {
        let root = VlcObject {
            id: VlcObjectId(0),
            parent: None,
            is_libvlc: true,
            vars: BTreeMap::new(),
        };
        Self {
            objects: vec![root],
            config: BTreeMap::new(),
        }
    }

    /// Returns the root `libvlc` instance handle (`vlc_object_instance`).
    pub const fn libvlc_id(&self) -> VlcObjectId {
        VlcObjectId(0)
    }

    /// Allocates a new child `vlc_object_t` attached to `parent` (or `libvlc` if `None`).
    pub fn create_object(&mut self, parent: Option<VlcObjectId>) -> VlcObjectId {
        let id = VlcObjectId(self.objects.len());
        self.objects.push(VlcObject {
            id,
            parent: Some(parent.unwrap_or(VlcObjectId(0))),
            is_libvlc: false,
            vars: BTreeMap::new(),
        });
        id
    }

    /// Walks up the object hierarchy to find the owning `libvlc` root (`vlc_object_instance`).
    pub fn vlc_object_instance(&self, obj: VlcObjectId) -> VlcObjectId {
        let mut cur = obj;
        let mut steps = 0usize;
        while let Some(o) = self.objects.get(cur.0) {
            if o.is_libvlc {
                return o.id;
            }
            match o.parent {
                Some(p) if p.0 != cur.0 && steps < self.objects.len() => {
                    cur = p;
                    steps += 1;
                }
                _ => break,
            }
        }
        VlcObjectId(0)
    }

    /// Registers or updates a module configuration option for `config_GetType` / `var_Inherit`.
    pub fn config_set(&mut self, name: impl Into<String>, var_type: u32, value: VlcValue) {
        self.config
            .insert(name.into(), VlcConfigItem { var_type, value });
    }

    /// Returns the configuration type (`config_GetType`), or `0` if unknown.
    pub fn config_get_type(&self, name: &str) -> u32 {
        self.config.get(name).map_or(0, |item| item.var_type)
    }

    /// Looks up a variable entry on `obj` immutably.
    pub fn get_entry(&self, obj: VlcObjectId, name: &str) -> Option<&VlcVarEntry> {
        self.objects.get(obj.0)?.vars.get(name)
    }

    /// Creates a variable on `obj` (`var_Create`).
    ///
    /// If `VLC_VAR_DOINHERIT` is set in `var_type`, inherits its initial value from parents/config.
    pub fn var_create(&mut self, obj: VlcObjectId, name: &str, var_type: u32) -> i32 {
        let Some(target) = self.objects.get(obj.0) else {
            return VLC_ENOOBJ;
        };
        if target.vars.contains_key(name) {
            return VLC_SUCCESS;
        }
        let mut entry = VlcVarEntry::new(var_type);
        if (var_type & VLC_VAR_DOINHERIT) != 0 {
            if let Ok(inherited) = self.var_inherit(obj, name, var_type) {
                entry.value = inherited;
            }
        }
        if let Some(target_mut) = self.objects.get_mut(obj.0) {
            target_mut.vars.insert(name.to_string(), entry);
            VLC_SUCCESS
        } else {
            VLC_ENOOBJ
        }
    }

    /// Returns the variable's type and flags bitmask (`var_Type`), or `0` if absent.
    pub fn var_type(&self, obj: VlcObjectId, name: &str) -> u32 {
        self.get_entry(obj, name).map_or(0, |e| e.var_type)
    }

    /// Reads the current value of `name` on `obj` (`var_Get`).
    pub fn var_get(&self, obj: VlcObjectId, name: &str) -> VlcResult<VlcValue> {
        let o = self.objects.get(obj.0).ok_or(VlcError::NoObj)?;
        let entry = o.vars.get(name).ok_or(VlcError::NoVar)?;
        Ok(entry.value.clone())
    }

    /// Sets `name` on `obj` (`var_Set`), recording callback invocation telemetry.
    pub fn var_set(&mut self, obj: VlcObjectId, name: &str, val: VlcValue) -> i32 {
        let Some(o) = self.objects.get_mut(obj.0) else {
            return VLC_ENOOBJ;
        };
        let Some(entry) = o.vars.get_mut(name) else {
            return VLC_ENOVAR;
        };
        if !value_matches_class(entry.var_type, &val) {
            return VLC_EBADVAR;
        }
        let old = entry.value.clone();
        entry.value = val.clone();
        entry.callback_count = entry.callback_count.saturating_add(1);
        entry.last_callback_old = Some(old);
        entry.last_callback_new = Some(val);
        VLC_SUCCESS
    }

    /// Inherits a variable value from `obj`, its ancestors, or the global config (`var_Inherit`).
    pub fn var_inherit(&self, obj: VlcObjectId, name: &str, var_type: u32) -> VlcResult<VlcValue> {
        let want_class = var_type & VLC_VAR_CLASS;
        if want_class == 0 {
            return Err(VlcError::BadVar);
        }

        let mut cur = Some(obj);
        let mut steps = 0usize;
        while let Some(id) = cur {
            if steps > self.objects.len() {
                break;
            }
            let Some(o) = self.objects.get(id.0) else {
                return Err(VlcError::NoObj);
            };
            if let Some(entry) = o.vars.get(name) {
                if (entry.var_type & VLC_VAR_CLASS) == want_class {
                    return Ok(entry.value.clone());
                }
            }
            cur = o.parent;
            steps += 1;
        }

        if let Some(cfg) = self.config.get(name) {
            if (cfg.var_type & VLC_VAR_CLASS) == want_class {
                return Ok(cfg.value.clone());
            }
        }
        Err(VlcError::NoVar)
    }

    /// Adds a choice value and optional display label to `name` (`VLC_VAR_ADDCHOICE`).
    pub fn var_add_choice(
        &mut self,
        obj: VlcObjectId,
        name: &str,
        value: VlcValue,
        text: Option<String>,
    ) -> i32 {
        let Some(o) = self.objects.get_mut(obj.0) else {
            return VLC_ENOOBJ;
        };
        let Some(entry) = o.vars.get_mut(name) else {
            return VLC_ENOVAR;
        };
        entry.var_type |= VLC_VAR_HASCHOICE;
        entry.choices.push(VlcVarChoice { value, text });
        VLC_SUCCESS
    }

    /// Implements `var_Change(..., VLC_VAR_GETCHOICES, ...)` returning `(values, texts)`.
    pub fn var_get_choices(
        &self,
        obj: VlcObjectId,
        name: &str,
    ) -> Result<(Vec<VlcValue>, Vec<String>), i32> {
        let Some(o) = self.objects.get(obj.0) else {
            return Err(VLC_ENOOBJ);
        };
        let Some(entry) = o.vars.get(name) else {
            return Err(VLC_ENOVAR);
        };
        let mut values = Vec::with_capacity(entry.choices.len());
        let mut texts = Vec::with_capacity(entry.choices.len());
        for choice in &entry.choices {
            values.push(choice.value.clone());
            texts.push(choice.text.clone().unwrap_or_default());
        }
        Ok((values, texts))
    }

    /// Returns the number of choices (`var_CountChoices`).
    pub fn var_count_choices(&self, obj: VlcObjectId, name: &str) -> usize {
        self.get_entry(obj, name)
            .map_or(0, |entry| entry.choices.len())
    }

    /// Triggers variable callbacks without changing the value (`var_TriggerCallback`).
    pub fn var_trigger_callback(&mut self, obj: VlcObjectId, name: &str) -> i32 {
        let Some(o) = self.objects.get_mut(obj.0) else {
            return VLC_ENOOBJ;
        };
        let Some(entry) = o.vars.get_mut(name) else {
            return VLC_ENOVAR;
        };
        let val = entry.value.clone();
        entry.callback_count = entry.callback_count.saturating_add(1);
        entry.last_callback_old = Some(val.clone());
        entry.last_callback_new = Some(val);
        VLC_SUCCESS
    }

    /// Reads a boolean variable (`var_GetBool`), defaulting to `false` if absent/mismatched.
    pub fn var_get_bool(&self, obj: VlcObjectId, name: &str) -> bool {
        match self.var_get(obj, name) {
            Ok(VlcValue::Bool(b)) => b,
            _ => false,
        }
    }

    /// Sets a boolean variable (`var_SetBool`).
    pub fn var_set_bool(&mut self, obj: VlcObjectId, name: &str, value: bool) -> i32 {
        self.var_set(obj, name, VlcValue::Bool(value))
    }

    /// Atomically toggles a boolean variable (`var_ToggleBool`) and returns its new value.
    pub fn var_toggle_bool(&mut self, obj: VlcObjectId, name: &str) -> bool {
        let Some(o) = self.objects.get_mut(obj.0) else {
            return false;
        };
        let Some(entry) = o.vars.get_mut(name) else {
            return false;
        };
        if (entry.var_type & VLC_VAR_CLASS) != VLC_VAR_BOOL {
            return false;
        }
        let old = match entry.value {
            VlcValue::Bool(b) => b,
            _ => false,
        };
        let new_val = !old;
        entry.value = VlcValue::Bool(new_val);
        entry.callback_count = entry.callback_count.saturating_add(1);
        entry.last_callback_old = Some(VlcValue::Bool(old));
        entry.last_callback_new = Some(VlcValue::Bool(new_val));
        new_val
    }

    /// Increments an integer variable by 1 (`var_IncInteger`) and returns the new value.
    pub fn var_inc_integer(&mut self, obj: VlcObjectId, name: &str) -> i64 {
        self.var_add_integer(obj, name, 1)
    }

    /// Decrements an integer variable by 1 (`var_DecInteger`) and returns the new value.
    pub fn var_dec_integer(&mut self, obj: VlcObjectId, name: &str) -> i64 {
        self.var_add_integer(obj, name, -1)
    }

    fn var_add_integer(&mut self, obj: VlcObjectId, name: &str, delta: i64) -> i64 {
        let Some(o) = self.objects.get_mut(obj.0) else {
            return 0;
        };
        let Some(entry) = o.vars.get_mut(name) else {
            return 0;
        };
        if (entry.var_type & VLC_VAR_CLASS) != VLC_VAR_INTEGER {
            return 0;
        }
        let old = match entry.value {
            VlcValue::Int(i) => i,
            _ => 0,
        };
        let new_val = old.wrapping_add(delta);
        entry.value = VlcValue::Int(new_val);
        entry.callback_count = entry.callback_count.saturating_add(1);
        entry.last_callback_old = Some(VlcValue::Int(old));
        entry.last_callback_new = Some(VlcValue::Int(new_val));
        new_val
    }
}

fn value_matches_class(var_type: u32, val: &VlcValue) -> bool {
    match (var_type & VLC_VAR_CLASS, val) {
        (VLC_VAR_VOID, VlcValue::Void) => true,
        (VLC_VAR_BOOL, VlcValue::Bool(_)) => true,
        (VLC_VAR_INTEGER, VlcValue::Int(_)) => true,
        (VLC_VAR_STRING, VlcValue::String(_)) => true,
        (VLC_VAR_FLOAT, VlcValue::Float(_)) => true,
        (VLC_VAR_COORDS, VlcValue::Coords { .. }) => true,
        _ => false,
    }
}

// ============================================================================
// Pure-Rust Lua VM Stack & Table Model
// ============================================================================

/// Lua primitive type tag (`LUA_T*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LuaType {
    None,
    Nil,
    Boolean,
    Number,
    String,
    Table,
    UserData,
    Function,
}

/// Lua table supporting 1-based array indexing (`lua_pushinteger(L, i+1)`) and named fields.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LuaTable {
    pub array: BTreeMap<i64, LuaValue>,
    pub fields: BTreeMap<String, LuaValue>,
}

impl LuaTable {
    /// Creates an empty Lua table.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads a 1-based integer key from the array portion.
    pub fn get_index(&self, idx: i64) -> Option<&LuaValue> {
        self.array.get(&idx)
    }

    /// Reads a named string field from the hash portion.
    pub fn get_field(&self, key: &str) -> Option<&LuaValue> {
        self.fields.get(key)
    }
}

/// Dynamic value stored on the Lua stack.
#[derive(Debug, Clone, PartialEq)]
pub enum LuaValue {
    Nil,
    Boolean(bool),
    Integer(i64),
    Number(f64),
    String(String),
    Table(LuaTable),
    VlcObject(VlcObjectId),
    Function(String),
}

impl LuaValue {
    /// Returns the Lua type tag corresponding to this value.
    pub const fn lua_type(&self) -> LuaType {
        match self {
            Self::Nil => LuaType::Nil,
            Self::Boolean(_) => LuaType::Boolean,
            Self::Integer(_) | Self::Number(_) => LuaType::Number,
            Self::String(_) => LuaType::String,
            Self::Table(_) => LuaType::Table,
            Self::VlcObject(_) => LuaType::UserData,
            Self::Function(_) => LuaType::Function,
        }
    }
}

/// Pure-Rust representation of `lua_State` paired with VLC object state.
#[derive(Debug, Clone)]
pub struct LuaState {
    stack: Vec<LuaValue>,
    this_obj: VlcObjectId,
    pub store: VlcObjectStore,
    /// Simulates Lua builds where `sizeof(lua_Integer) < sizeof(int64_t)` (32-bit `lua_Integer`).
    pub lua_integer_is_32bit: bool,
}

impl LuaState {
    /// Initializes a new Lua state bound to a `VlcObjectStore` and `this` object.
    pub fn new(store: VlcObjectStore, this_obj: VlcObjectId) -> Self {
        Self {
            stack: Vec::new(),
            this_obj,
            store,
            lua_integer_is_32bit: false,
        }
    }

    /// Returns the active VLC object (`vlclua_get_this`).
    pub const fn get_this(&self) -> VlcObjectId {
        self.this_obj
    }

    /// Sets the active VLC object (`vlclua_set_this`).
    pub fn set_this(&mut self, obj: VlcObjectId) {
        self.this_obj = obj;
    }

    /// Returns the number of elements on the stack (`lua_gettop`).
    pub fn get_top(&self) -> usize {
        self.stack.len()
    }

    /// Returns a slice of the current stack for inspection in callers/tests.
    pub fn stack(&self) -> &[LuaValue] {
        &self.stack
    }

    /// Resolves a 1-based positive or negative Lua stack index into a 0-based `Vec` index.
    fn resolve_index(&self, idx: isize) -> Option<usize> {
        let len = self.stack.len() as isize;
        let resolved = if idx > 0 {
            idx - 1
        } else if idx < 0 {
            len + idx
        } else {
            return None;
        };
        if resolved >= 0 && resolved < len {
            Some(resolved as usize)
        } else {
            None
        }
    }

    /// Returns the value at `idx` (`1`-based or negative from top).
    pub fn get(&self, idx: isize) -> Option<&LuaValue> {
        self.resolve_index(idx).and_then(|i| self.stack.get(i))
    }

    /// Returns the `LuaType` at `idx` (`lua_type`).
    pub fn lua_type(&self, idx: isize) -> LuaType {
        self.get(idx).map_or(LuaType::None, LuaValue::lua_type)
    }

    /// Pops `n` elements from the top of the stack (`lua_pop`).
    pub fn pop(&mut self, n: usize) {
        let new_len = self.stack.len().saturating_sub(n);
        self.stack.truncate(new_len);
    }

    /// Pushes `nil` onto the stack (`lua_pushnil`).
    pub fn push_nil(&mut self) {
        self.stack.push(LuaValue::Nil);
    }

    /// Pushes a boolean onto the stack (`lua_pushboolean`).
    pub fn push_boolean(&mut self, b: bool) {
        self.stack.push(LuaValue::Boolean(b));
    }

    /// Pushes an integer onto the stack (`lua_pushinteger`).
    pub fn push_integer(&mut self, i: i64) {
        self.stack.push(LuaValue::Integer(i));
    }

    /// Pushes a floating-point number onto the stack (`lua_pushnumber`).
    pub fn push_number(&mut self, n: f64) {
        self.stack.push(LuaValue::Number(n));
    }

    /// Pushes a string onto the stack (`lua_pushstring`).
    pub fn push_string(&mut self, s: impl Into<String>) {
        self.stack.push(LuaValue::String(s.into()));
    }

    /// Pushes a `vlc_object` userdata handle onto the stack.
    pub fn push_object(&mut self, obj: VlcObjectId) {
        self.stack.push(LuaValue::VlcObject(obj));
    }

    /// Pushes an empty table onto the stack (`lua_newtable` / `lua_createtable`).
    pub fn new_table(&mut self) {
        self.stack.push(LuaValue::Table(LuaTable::new()));
    }

    /// Pops a `(key, value)` pair and inserts it into the table at `table_idx` (`lua_settable`).
    pub fn set_table(&mut self, table_idx: isize) -> VlcResult<()> {
        if self.stack.len() < 2 {
            return Err(VlcError::InvalidArg("lua stack underflow on set_table".into()));
        }
        let resolved = self
            .resolve_index(table_idx)
            .ok_or_else(|| VlcError::InvalidArg("invalid table index".into()))?;
        if resolved >= self.stack.len() - 2 {
            return Err(VlcError::InvalidArg("invalid table index".into()));
        }
        if !matches!(self.stack.get(resolved), Some(LuaValue::Table(_))) {
            return Err(VlcError::InvalidArg("target stack slot is not a table".into()));
        }
        let value = self
            .stack
            .pop()
            .ok_or_else(|| VlcError::InvalidArg("lua stack underflow on value".into()))?;
        let key = self
            .stack
            .pop()
            .ok_or_else(|| VlcError::InvalidArg("lua stack underflow on key".into()))?;
        let Some(LuaValue::Table(table)) = self.stack.get_mut(resolved) else {
            return Err(VlcError::InvalidArg("target stack slot is not a table".into()));
        };
        match key {
            LuaValue::Integer(i) => {
                table.array.insert(i, value);
            }
            LuaValue::Number(n) => {
                table.array.insert(n as i64, value);
            }
            LuaValue::String(s) => {
                table.fields.insert(s, value);
            }
            _ => {
                return Err(VlcError::InvalidArg("unsupported table key type".into()));
            }
        }
        Ok(())
    }

    /// Pops the top value and assigns it to `table[field]` (`lua_setfield`).
    pub fn set_field(&mut self, table_idx: isize, field: &str) -> VlcResult<()> {
        if self.stack.is_empty() {
            return Err(VlcError::InvalidArg("lua stack underflow on set_field".into()));
        }
        let resolved = self
            .resolve_index(table_idx)
            .ok_or_else(|| VlcError::InvalidArg("invalid table index".into()))?;
        if resolved >= self.stack.len() - 1 {
            return Err(VlcError::InvalidArg("invalid table index".into()));
        }
        if !matches!(self.stack.get(resolved), Some(LuaValue::Table(_))) {
            return Err(VlcError::InvalidArg("target stack slot is not a table".into()));
        }
        let value = self
            .stack
            .pop()
            .ok_or_else(|| VlcError::InvalidArg("lua stack underflow on set_field".into()))?;
        let Some(LuaValue::Table(table)) = self.stack.get_mut(resolved) else {
            return Err(VlcError::InvalidArg("target stack slot is not a table".into()));
        };
        table.fields.insert(field.to_string(), value);
        Ok(())
    }

    /// Checks and extracts a `"vlc_object"` userdata at `idx` (`luaL_checkudata(..., "vlc_object")`).
    pub fn check_vlc_object(&self, idx: isize) -> VlcResult<VlcObjectId> {
        match self.get(idx) {
            Some(LuaValue::VlcObject(id)) => Ok(*id),
            _ => Err(VlcError::InvalidArg(format!(
                "expected vlc_object userdata at stack index {idx}"
            ))),
        }
    }

    /// Checks and extracts a string at `idx` (`luaL_checkstring`).
    pub fn check_string(&self, idx: isize) -> VlcResult<String> {
        match self.get(idx) {
            Some(LuaValue::String(s)) => Ok(s.clone()),
            Some(LuaValue::Integer(i)) => Ok(i.to_string()),
            Some(LuaValue::Number(n)) => Ok(n.to_string()),
            _ => Err(VlcError::InvalidArg(format!(
                "expected string at stack index {idx}"
            ))),
        }
    }

    /// Extracts an optional string at `idx`, returning `default` when absent or `nil` (`luaL_optstring`).
    pub fn opt_string(&self, idx: isize, default: &str) -> VlcResult<String> {
        match self.lua_type(idx) {
            LuaType::None | LuaType::Nil => Ok(default.to_string()),
            _ => self.check_string(idx),
        }
    }

    /// Checks and extracts a boolean at `idx` (`luaL_checkboolean`).
    pub fn check_boolean(&self, idx: isize) -> VlcResult<bool> {
        match self.get(idx) {
            Some(LuaValue::Boolean(b)) => Ok(*b),
            _ => Err(VlcError::InvalidArg(format!(
                "expected boolean at stack index {idx}"
            ))),
        }
    }

    /// Checks and extracts an integer at `idx` (`luaL_checkinteger`).
    pub fn check_integer(&self, idx: isize) -> VlcResult<i64> {
        match self.get(idx) {
            Some(LuaValue::Integer(i)) => Ok(*i),
            Some(LuaValue::Number(n)) if n.is_finite() => Ok(*n as i64),
            _ => Err(VlcError::InvalidArg(format!(
                "expected integer at stack index {idx}"
            ))),
        }
    }

    /// Checks and extracts a floating-point number at `idx` (`luaL_checknumber`).
    pub fn check_number(&self, idx: isize) -> VlcResult<f64> {
        match self.get(idx) {
            Some(LuaValue::Number(n)) => Ok(*n),
            Some(LuaValue::Integer(i)) => Ok(*i as f64),
            _ => Err(VlcError::InvalidArg(format!(
                "expected number at stack index {idx}"
            ))),
        }
    }
}

// ============================================================================
// Ported `modules/lua/libs/variables.c` Functions
// ============================================================================

/// Pushes a VLC return code onto the Lua stack (`vlclua_push_ret`).
pub fn vlclua_push_ret(state: &mut LuaState, err: i32) -> i32 {
    state.push_integer(err as i64);
    1
}

/// Pushes a typed `vlc_value_t` onto the Lua stack (`vlclua_pushvalue`).
pub fn vlclua_pushvalue(state: &mut LuaState, var_type: u32, val: &VlcValue) -> VlcResult<i32> {
    match var_type & VLC_VAR_CLASS {
        VLC_VAR_BOOL => {
            let b = match val {
                VlcValue::Bool(b) => *b,
                _ => return Err(VlcError::BadVar),
            };
            state.push_boolean(b);
        }
        VLC_VAR_INTEGER => {
            let i = match val {
                VlcValue::Int(i) => *i,
                _ => return Err(VlcError::BadVar),
            };
            // Mirror upstream 32-bit lua_Integer overflow fallback:
            // push as float if outside [INT32_MIN, INT32_MAX] when lua_Integer is 32-bit.
            if state.lua_integer_is_32bit && (i < i32::MIN as i64 || i > i32::MAX as i64) {
                state.push_number(i as f64);
            } else {
                state.push_integer(i);
            }
        }
        VLC_VAR_STRING => {
            let s = match val {
                VlcValue::String(s) => s.as_str(),
                _ => "",
            };
            state.push_string(s);
        }
        VLC_VAR_FLOAT => {
            let f = match val {
                VlcValue::Float(f) => *f as f64,
                _ => return Err(VlcError::BadVar),
            };
            state.push_number(f);
        }
        // VLC_VAR_ADDRESS, VLC_VAR_VOID, and any unknown class
        _ => {
            return Err(VlcError::BadVar);
        }
    }
    Ok(1)
}

/// Converts the value at the top of the Lua stack (`-1`) into a `VlcValue` (`vlclua_tovalue`).
pub fn vlclua_tovalue(state: &LuaState, var_type: u32) -> VlcResult<VlcValue> {
    match var_type & VLC_VAR_CLASS {
        VLC_VAR_VOID => Ok(VlcValue::Void),
        VLC_VAR_BOOL => Ok(VlcValue::Bool(state.check_boolean(-1)?)),
        VLC_VAR_INTEGER => {
            if state.lua_integer_is_32bit {
                let f = state.check_number(-1)?;
                // `f64::round` rounds halfway cases away from zero, matching C `llround(f)`.
                let rounded = f.round() as i64;
                if (i32::MIN as i64) < rounded && rounded < (i32::MAX as i64) {
                    Ok(VlcValue::Int(state.check_integer(-1)?))
                } else {
                    Ok(VlcValue::Int(rounded))
                }
            } else {
                Ok(VlcValue::Int(state.check_integer(-1)?))
            }
        }
        VLC_VAR_STRING => Ok(VlcValue::String(state.check_string(-1)?)),
        VLC_VAR_FLOAT => Ok(VlcValue::Float(state.check_number(-1)? as f32)),
        // VLC_VAR_ADDRESS and any unknown class
        _ => Err(VlcError::BadVar),
    }
}

/// `vlc.var.inherit(obj, name)` (`vlclua_var_inherit`).
///
/// If argument 1 is `nil`, uses `vlclua_get_this(L)`. Looks up the variable type via
/// `config_GetType` and inherits the value from `obj`, its ancestors, or config.
pub fn vlclua_var_inherit(state: &mut LuaState) -> VlcResult<i32> {
    let obj = if state.lua_type(1) == LuaType::Nil {
        state.get_this()
    } else {
        state.check_vlc_object(1)?
    };
    let var_name = state.check_string(2)?;
    let var_type = state.store.config_get_type(&var_name);

    let Ok(val) = state.store.var_inherit(obj, &var_name, var_type) else {
        return Ok(0);
    };

    state.pop(2);
    vlclua_pushvalue(state, var_type, &val)
}

/// `vlc.var.get(obj, name)` (`vlclua_var_get`).
pub fn vlclua_var_get(state: &mut LuaState) -> VlcResult<i32> {
    let obj = state.check_vlc_object(1)?;
    let var_name = state.check_string(2)?;

    let var_type = state.store.var_type(obj, &var_name);
    let Ok(val) = state.store.var_get(obj, &var_name) else {
        return Ok(0);
    };

    state.pop(2);
    vlclua_pushvalue(state, var_type, &val)
}

/// `vlc.var.set(obj, name, value)` (`vlclua_var_set`).
pub fn vlclua_var_set(state: &mut LuaState) -> VlcResult<i32> {
    let obj = state.check_vlc_object(1)?;
    let var_name = state.check_string(2)?;

    let var_type = state.store.var_type(obj, &var_name);
    let val = vlclua_tovalue(state, var_type)?;

    let ret = state.store.var_set(obj, &var_name, val);
    state.pop(3);
    Ok(vlclua_push_ret(state, ret))
}

/// `vlc.var.create(obj, name, initial_value)` (`vlclua_var_create`).
///
/// Infers the VLC variable class from the Lua type of argument 3 (`number` -> float,
/// `boolean` -> bool, `string` -> string, `nil` -> void).
pub fn vlclua_var_create(state: &mut LuaState) -> VlcResult<i32> {
    let obj = state.check_vlc_object(1)?;
    let var_name = state.check_string(2)?;

    let var_type = match state.lua_type(3) {
        LuaType::Number => VLC_VAR_FLOAT,
        LuaType::Boolean => VLC_VAR_BOOL,
        LuaType::String => VLC_VAR_STRING,
        LuaType::Nil => VLC_VAR_VOID,
        _ => return Ok(0),
    };

    let ret = state.store.var_create(obj, &var_name, var_type);
    if ret != VLC_SUCCESS {
        return Ok(vlclua_push_ret(state, ret));
    }

    // Special case for void variables
    if var_type == VLC_VAR_VOID {
        return Ok(0);
    }

    let val = vlclua_tovalue(state, var_type)?;
    let set_ret = state.store.var_set(obj, &var_name, val);
    Ok(vlclua_push_ret(state, set_ret))
}

/// `vlc.var.get_list(obj, name)` (`vlclua_var_get_list`).
///
/// Pushes two 1-indexed Lua tables: `(values, texts)`.
pub fn vlclua_var_get_list(state: &mut LuaState) -> VlcResult<i32> {
    let obj = state.check_vlc_object(1)?;
    let var_name = state.check_string(2)?;

    let (values, texts) = match state.store.var_get_choices(obj, &var_name) {
        Ok(pair) => pair,
        Err(ret) => return Ok(vlclua_push_ret(state, ret)),
    };
    let var_type = state.store.var_type(obj, &var_name);

    // Table 1: values
    state.new_table();
    for (i, val) in values.iter().enumerate() {
        state.push_integer((i + 1) as i64);
        if vlclua_pushvalue(state, var_type, val).is_err() {
            state.push_nil();
        }
        state.set_table(-3)?;
    }

    // Table 2: texts
    state.new_table();
    for (i, text) in texts.iter().enumerate() {
        state.push_integer((i + 1) as i64);
        state.push_string(text.as_str());
        state.set_table(-3)?;
    }

    Ok(2)
}

/// `vlc.var.libvlc_command(cmd [, arg])` (`vlclua_libvlc_command`).
pub fn vlclua_libvlc_command(state: &mut LuaState) -> VlcResult<i32> {
    let this_obj = state.get_this();
    let vlc = state.store.vlc_object_instance(this_obj);

    let cmd = state.check_string(1)?;
    let arg = state.opt_string(2, "")?;

    let var_type = state.store.var_type(vlc, &cmd);
    if (var_type & VLC_VAR_ISCOMMAND) == 0 {
        return Err(VlcError::BadVar);
    }

    let ret = state.store.var_set(vlc, &cmd, VlcValue::String(arg));
    state.pop(2);
    Ok(vlclua_push_ret(state, ret))
}

/// Helper exported in `variables.h` (`vlclua_var_toggle_or_set`).
///
/// With 0 stack arguments, toggles `name` on `obj`. With 1 string argument:
/// `"on"` sets `true` if currently `false`; `"off"` sets `false` if currently `true`;
/// any other string leaves the variable unchanged and returns its current value.
pub fn vlclua_var_toggle_or_set(
    state: &mut LuaState,
    obj: VlcObjectId,
    name: &str,
) -> VlcResult<i32> {
    if state.get_top() > 1 {
        return Err(VlcError::InvalidArg(
            "expected at most 1 argument for toggle_or_set".into(),
        ));
    }

    let b_bool = if state.get_top() == 0 {
        state.store.var_toggle_bool(obj, name)
    } else {
        let s = state.check_string(-1)?;
        state.pop(1);
        match s.as_str() {
            "on" => {
                if !state.store.var_get_bool(obj, name) {
                    state.store.var_set_bool(obj, name, true);
                }
                true
            }
            "off" => {
                if state.store.var_get_bool(obj, name) {
                    state.store.var_set_bool(obj, name, false);
                }
                false
            }
            _ => state.store.var_get_bool(obj, name),
        }
    };

    state.push_boolean(b_bool);
    Ok(1)
}

/// `vlc.var.trigger_callback(obj, name)` (`vlclua_trigger_callback`).
pub fn vlclua_trigger_callback(state: &mut LuaState) -> VlcResult<i32> {
    let obj = state.check_vlc_object(1)?;
    let var_name = state.check_string(2)?;

    state.store.var_trigger_callback(obj, &var_name);
    Ok(vlclua_push_ret(state, VLC_SUCCESS))
}

/// `vlc.var.inc_integer(obj, name)` (`vlclua_inc_integer`).
pub fn vlclua_inc_integer(state: &mut LuaState) -> VlcResult<i32> {
    let obj = state.check_vlc_object(1)?;
    let var_name = state.check_string(2)?;

    let val = state.store.var_inc_integer(obj, &var_name);
    state.push_integer(val);
    Ok(1)
}

/// `vlc.var.dec_integer(obj, name)` (`vlclua_dec_integer`).
pub fn vlclua_dec_integer(state: &mut LuaState) -> VlcResult<i32> {
    let obj = state.check_vlc_object(1)?;
    let var_name = state.check_string(2)?;

    let val = state.store.var_dec_integer(obj, &var_name);
    state.push_integer(val);
    Ok(1)
}

/// `vlc.var.count_choices(obj, name)` (`vlclua_countchoices`).
pub fn vlclua_countchoices(state: &mut LuaState) -> VlcResult<i32> {
    let obj = state.check_vlc_object(1)?;
    let var_name = state.check_string(2)?;

    let count = state.store.var_count_choices(obj, &var_name);
    state.push_integer(count as i64);
    Ok(1)
}

/// `vlc.var.toggle_bool(obj, name)` (`vlclua_togglebool`).
pub fn vlclua_togglebool(state: &mut LuaState) -> VlcResult<i32> {
    let obj = state.check_vlc_object(1)?;
    let var_name = state.check_string(2)?;

    let val = state.store.var_toggle_bool(obj, &var_name);
    state.push_boolean(val);
    Ok(1)
}

// ============================================================================
// Lua Module Registration (`vlclua_var_reg` & `luaopen_variables`)
// ============================================================================

/// Entry in `vlclua_var_reg[]`.
pub struct LuaRegEntry {
    pub name: &'static str,
    pub func: fn(&mut LuaState) -> VlcResult<i32>,
}

/// Function table registered under `vlc.var` (`vlclua_var_reg`).
pub const VLCLUA_VAR_REG: &[LuaRegEntry] = &[
    LuaRegEntry {
        name: "inherit",
        func: vlclua_var_inherit,
    },
    LuaRegEntry {
        name: "get",
        func: vlclua_var_get,
    },
    LuaRegEntry {
        name: "get_list",
        func: vlclua_var_get_list,
    },
    LuaRegEntry {
        name: "set",
        func: vlclua_var_set,
    },
    LuaRegEntry {
        name: "create",
        func: vlclua_var_create,
    },
    LuaRegEntry {
        name: "trigger_callback",
        func: vlclua_trigger_callback,
    },
    LuaRegEntry {
        name: "libvlc_command",
        func: vlclua_libvlc_command,
    },
    LuaRegEntry {
        name: "inc_integer",
        func: vlclua_inc_integer,
    },
    LuaRegEntry {
        name: "dec_integer",
        func: vlclua_dec_integer,
    },
    LuaRegEntry {
        name: "count_choices",
        func: vlclua_countchoices,
    },
    LuaRegEntry {
        name: "toggle_bool",
        func: vlclua_togglebool,
    },
];

/// Registers the `var` sub-table on the Lua table at the top of the stack (`luaopen_variables`).
pub fn luaopen_variables(state: &mut LuaState) -> VlcResult<()> {
    state.new_table();
    for entry in VLCLUA_VAR_REG {
        state.stack.push(LuaValue::Function(entry.name.to_string()));
        state.set_field(-2, entry.name)?;
    }
    state.set_field(-2, "var")
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_get_set_and_inherit_variables() {
        let mut store = VlcObjectStore::new();
        let libvlc = store.libvlc_id();
        let parent = store.create_object(Some(libvlc));
        let child = store.create_object(Some(parent));

        store.config_set(
            "http-port",
            VLC_VAR_INTEGER,
            VlcValue::Int(8080),
        );
        store.var_create(parent, "http-port", VLC_VAR_INTEGER);
        assert_eq!(store.var_set(parent, "http-port", VlcValue::Int(9090)), VLC_SUCCESS);

        let mut lua = LuaState::new(store, child);

        // Inherit using `nil` (falls back to `this_obj` -> finds `parent`'s override).
        lua.push_nil();
        lua.push_string("http-port");
        assert_eq!(vlclua_var_inherit(&mut lua).unwrap(), 1);
        assert_eq!(lua.stack(), &[LuaValue::Integer(9090)]);
        lua.pop(1);

        // Create a float variable via `vlc.var.create`, then read it back via `get`.
        lua.push_object(child);
        lua.push_string("gain");
        lua.push_number(1.25);
        assert_eq!(vlclua_var_create(&mut lua).unwrap(), 1);
        assert_eq!(lua.stack().last(), Some(&LuaValue::Integer(VLC_SUCCESS as i64)));
        lua.pop(lua.get_top());

        lua.push_object(child);
        lua.push_string("gain");
        assert_eq!(vlclua_var_get(&mut lua).unwrap(), 1);
        assert_eq!(lua.stack(), &[LuaValue::Number(1.25)]);
    }

    #[test]
    fn choices_inc_dec_toggle_and_callback_telemetry() {
        let mut store = VlcObjectStore::new();
        let obj = store.create_object(None);
        store.var_create(obj, "aspect-ratio", VLC_VAR_STRING);
        store.var_add_choice(
            obj,
            "aspect-ratio",
            VlcValue::String("16:9".into()),
            Some("Widescreen".into()),
        );
        store.var_add_choice(
            obj,
            "aspect-ratio",
            VlcValue::String("4:3".into()),
            Some("Standard".into()),
        );
        store.var_create(obj, "chapter", VLC_VAR_INTEGER);
        store.var_set(obj, "chapter", VlcValue::Int(3));
        store.var_create(obj, "fullscreen", VLC_VAR_BOOL);

        let mut lua = LuaState::new(store, obj);

        // count_choices and get_list
        lua.push_object(obj);
        lua.push_string("aspect-ratio");
        assert_eq!(vlclua_countchoices(&mut lua).unwrap(), 1);
        assert_eq!(lua.stack().last(), Some(&LuaValue::Integer(2)));
        lua.pop(lua.get_top());

        lua.push_object(obj);
        lua.push_string("aspect-ratio");
        assert_eq!(vlclua_var_get_list(&mut lua).unwrap(), 2);
        let LuaValue::Table(texts) = lua.get(-1).unwrap().clone() else {
            panic!("expected texts table");
        };
        let LuaValue::Table(vals) = lua.get(-2).unwrap().clone() else {
            panic!("expected values table");
        };
        assert_eq!(vals.get_index(1), Some(&LuaValue::String("16:9".into())));
        assert_eq!(texts.get_index(2), Some(&LuaValue::String("Standard".into())));
        lua.pop(lua.get_top());

        // inc_integer / dec_integer / trigger_callback
        lua.push_object(obj);
        lua.push_string("chapter");
        assert_eq!(vlclua_inc_integer(&mut lua).unwrap(), 1);
        assert_eq!(lua.stack().last(), Some(&LuaValue::Integer(4)));
        lua.pop(lua.get_top());

        lua.push_object(obj);
        lua.push_string("chapter");
        assert_eq!(vlclua_dec_integer(&mut lua).unwrap(), 1);
        assert_eq!(lua.stack().last(), Some(&LuaValue::Integer(3)));
        lua.pop(lua.get_top());

        let before_cb = lua.store.get_entry(obj, "chapter").unwrap().callback_count;
        lua.push_object(obj);
        lua.push_string("chapter");
        assert_eq!(vlclua_trigger_callback(&mut lua).unwrap(), 1);
        lua.pop(lua.get_top());
        assert_eq!(
            lua.store.get_entry(obj, "chapter").unwrap().callback_count,
            before_cb + 1
        );

        // toggle_or_set & toggle_bool
        assert_eq!(vlclua_var_toggle_or_set(&mut lua, obj, "fullscreen").unwrap(), 1);
        assert_eq!(lua.stack(), &[LuaValue::Boolean(true)]);
        lua.pop(1);

        lua.push_string("off");
        assert_eq!(vlclua_var_toggle_or_set(&mut lua, obj, "fullscreen").unwrap(), 1);
        assert_eq!(lua.stack(), &[LuaValue::Boolean(false)]);
        lua.pop(1);

        lua.push_object(obj);
        lua.push_string("fullscreen");
        assert_eq!(vlclua_togglebool(&mut lua).unwrap(), 1);
        assert_eq!(lua.stack().last(), Some(&LuaValue::Boolean(true)));
    }

    #[test]
    fn libvlc_command_and_32bit_lua_integer_fallback() {
        let mut store = VlcObjectStore::new();
        let libvlc = store.libvlc_id();
        let child = store.create_object(Some(libvlc));
        store.var_create(libvlc, "key-action", VLC_VAR_STRING | VLC_VAR_ISCOMMAND);
        store.var_create(child, "not-a-cmd", VLC_VAR_STRING);

        let mut lua = LuaState::new(store, child);
        lua.lua_integer_is_32bit = true;

        // 64-bit integer outside i32 range pushes as Lua number (float fallback).
        let big_val = (i32::MAX as i64) + 100;
        assert_eq!(
            vlclua_pushvalue(&mut lua, VLC_VAR_INTEGER, &VlcValue::Int(big_val)).unwrap(),
            1
        );
        assert_eq!(lua.stack(), &[LuaValue::Number(big_val as f64)]);
        assert_eq!(
            vlclua_tovalue(&lua, VLC_VAR_INTEGER).unwrap(),
            VlcValue::Int(big_val)
        );
        lua.pop(1);

        // Valid libvlc command succeeds; non-command fails.
        lua.push_string("key-action");
        lua.push_string("play-pause");
        assert_eq!(vlclua_libvlc_command(&mut lua).unwrap(), 1);
        assert_eq!(lua.stack(), &[LuaValue::Integer(VLC_SUCCESS as i64)]);
        assert_eq!(
            lua.store.var_get(libvlc, "key-action").unwrap(),
            VlcValue::String("play-pause".into())
        );
        lua.pop(1);

        lua.push_string("not-a-cmd");
        assert!(vlclua_libvlc_command(&mut lua).is_err());
    }

    #[test]
    fn luaopen_registers_all_var_functions() {
        let store = VlcObjectStore::new();
        let obj = store.libvlc_id();
        let mut lua = LuaState::new(store, obj);

        lua.new_table(); // parent `vlc` table
        luaopen_variables(&mut lua).unwrap();

        let Some(LuaValue::Table(vlc_tbl)) = lua.get(-1) else {
            panic!("expected parent vlc table");
        };
        let Some(LuaValue::Table(var_tbl)) = vlc_tbl.get_field("var") else {
            panic!("expected var subtable");
        };
        assert_eq!(var_tbl.fields.len(), VLCLUA_VAR_REG.len());
        for entry in VLCLUA_VAR_REG {
            assert_eq!(
                var_tbl.get_field(entry.name),
                Some(&LuaValue::Function(entry.name.to_string()))
            );
        }
    }
}
