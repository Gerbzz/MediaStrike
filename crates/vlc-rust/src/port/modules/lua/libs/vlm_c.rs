//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/vlm.c`.
//!
//! Upstream provenance:
//! - Source: `modules/lua/libs/vlm.c` (~133 LOC)
//! - Copyright (C) 2007-2008 the VideoLAN team
//! - Authors: Antoine Cellerier <dionoea at videolan tod org>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Generic Lua VLM (VideoLAN Manager) wrapper exposing `vlc.vlm()`:
//! - `vlclua_vlm_new` creates a VLM userdata with metatable `"vlm"`, `__index`
//!   populated from `vlclua_vlm_reg` (`execute_command`), and `__gc` bound to
//!   `vlclua_vlm_delete` (or raises an error if VLM is disabled at compile/runtime).
//! - `vlclua_vlm_execute_command` runs `vlm_ExecuteCommand`, converts the
//!   hierarchical `vlm_message_t` tree into nested Lua tables via `push_message`,
//!   and pushes `(message_table, err_code, err_str)` (`1 + vlclua_push_ret`).
//! - `luaopen_vlm` registers `"vlm"` on the parent Lua library table.

use std::collections::BTreeMap;
use std::fmt;

use crate::prelude::*;

/// Field name registered on the parent Lua table (`lua_setfield(L, -2, "vlm")`).
pub const LUA_VLM_FIELD: &str = "vlm";

/// Lua metatable identifier for VLM userdata (`luaL_newmetatable(L, "vlm")`).
pub const VLM_METATABLE_NAME: &str = "vlm";

/// Error raised by `vlclua_vlm_new` when `vlm_New` returns `NULL`.
pub const VLM_START_ERROR: &str = "Cannot start VLM.";

/// Error raised by `vlclua_vlm_new` when VLM support is disabled (`#ifndef ENABLE_VLM`).
pub const VLM_DISABLED_ERROR: &str =
    "Cannot start VLM because it was disabled when compiling VLC.";

/// VLC success status code (`VLC_SUCCESS`).
pub const VLC_SUCCESS_CODE: i32 = 0;

/// VLC generic failure status code (`VLC_EGENERIC`).
pub const VLC_EGENERIC_CODE: i32 = -1;

/// Hierarchical VLM command response node mirroring `struct vlm_message_t`.
///
/// Upstream invariant from `include/vlc_vlm.h`:
/// - Parent node is `(name_of_the_command, None)` on success, or
///   `(name_of_the_command, Some(error_message))` on error.
/// - Nodes with children should normally have `value == None`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlmMessage {
    pub name: String,
    pub value: Option<String>,
    pub children: Vec<VlmMessage>,
}

impl VlmMessage {
    /// Creates a VLM message node with no value and no children (`vlm_MessageSimpleNew`).
    pub fn simple(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: None,
            children: Vec::new(),
        }
    }

    /// Creates a VLM message node with a string value (`vlm_MessageNew`).
    pub fn with_value(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: Some(value.into()),
            children: Vec::new(),
        }
    }

    /// Appends a child message node (`vlm_MessageAdd`).
    pub fn add_child(&mut self, child: VlmMessage) {
        self.children.push(child);
    }
}

/// Function pointer signature mirroring `int (*lua_CFunction)(lua_State *L)`.
pub type LuaVlmFn = fn(&mut LuaVlmState<'_>) -> VlcResult<usize>;

/// Named Lua C-function wrapper avoiding direct function-pointer equality comparisons.
#[derive(Copy, Clone)]
pub struct LuaCFunction {
    pub name: &'static str,
    pub func: LuaVlmFn,
}

impl LuaCFunction {
    pub const fn new(name: &'static str, func: LuaVlmFn) -> Self {
        Self { name, func }
    }

    pub fn call(self, state: &mut LuaVlmState<'_>) -> VlcResult<usize> {
        (self.func)(state)
    }
}

impl fmt::Debug for LuaCFunction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LuaCFunction")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl PartialEq for LuaCFunction {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for LuaCFunction {}

/// Entry in `vlclua_vlm_reg[]` (`luaL_Reg`).
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct LuaVlmRegEntry {
    pub name: &'static str,
    pub func: LuaCFunction,
}

/// Static method registration table mirroring `vlclua_vlm_reg[]` in `vlm.c`.
pub const VLCLUA_VLM_REG: &[LuaVlmRegEntry] = &[LuaVlmRegEntry {
    name: "execute_command",
    func: LuaCFunction::new("vlclua_vlm_execute_command", vlclua_vlm_execute_command),
}];

/// Userdata payload stored on the Lua stack for an open `vlm_t *` handle.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LuaVlmUserdata {
    pub handle: u64,
    pub metatable: String,
}

/// Lua table representation supporting both named fields and 1-based array entries.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct LuaTable {
    pub fields: BTreeMap<String, LuaValue>,
    pub array: BTreeMap<usize, LuaValue>,
}

impl LuaTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_field(&mut self, key: impl Into<String>, value: LuaValue) {
        self.fields.insert(key.into(), value);
    }

    pub fn get_field(&self, key: &str) -> Option<&LuaValue> {
        self.fields.get(key)
    }

    pub fn set_index(&mut self, index: usize, value: LuaValue) {
        self.array.insert(index, value);
    }

    pub fn get_index(&self, index: usize) -> Option<&LuaValue> {
        self.array.get(&index)
    }
}

/// Safe Rust representation of a Lua stack/table value for `vlm.c`.
#[derive(Debug, Clone, PartialEq)]
pub enum LuaValue {
    Nil,
    Integer(i64),
    String(String),
    Table(LuaTable),
    Userdata(LuaVlmUserdata),
    Function(LuaCFunction),
}

impl LuaValue {
    pub fn as_table(&self) -> Option<&LuaTable> {
        match self {
            Self::Table(t) => Some(t),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_integer(&self) -> Option<i64> {
        match self {
            Self::Integer(n) => Some(*n),
            _ => None,
        }
    }
}

/// Backend interface abstracting `vlm_New`, `vlm_Delete`, and `vlm_ExecuteCommand`.
pub trait VlmBackend {
    /// Returns `true` if VLM support is enabled (`#ifdef ENABLE_VLM`).
    fn is_enabled(&self) -> bool {
        true
    }

    /// Creates a new VLM instance (`vlm_New`) and returns an opaque handle ID.
    fn vlm_new(&mut self, object_name: &str) -> VlcResult<u64>;

    /// Destroys a VLM instance (`vlm_Delete`).
    fn vlm_delete(&mut self, handle: u64) -> VlcResult<()>;

    /// Executes a VLM command (`vlm_ExecuteCommand`) returning `(i_ret, message)`.
    fn vlm_execute_command(&mut self, handle: u64, command: &str) -> (i32, Option<VlmMessage>);
}

/// Per-instance state maintained by [`MemoryVlmBackend`].
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlmInstanceData {
    pub owner: String,
    pub media: BTreeMap<String, String>,
    pub command_history: Vec<String>,
}

/// Deterministic in-memory VLM backend for tests and embedded pure-Rust hosts.
#[derive(Debug, Clone)]
pub struct MemoryVlmBackend {
    pub enabled: bool,
    pub fail_start: bool,
    next_handle: u64,
    pub active: BTreeMap<u64, VlmInstanceData>,
    pub deleted: Vec<u64>,
}

impl Default for MemoryVlmBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryVlmBackend {
    /// Creates an enabled in-memory VLM backend.
    pub fn new() -> Self {
        Self {
            enabled: true,
            fail_start: false,
            next_handle: 1,
            active: BTreeMap::new(),
            deleted: Vec::new(),
        }
    }

    /// Creates a disabled VLM backend mirroring builds without `ENABLE_VLM`.
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            ..Self::new()
        }
    }

    /// Creates an enabled VLM backend whose `vlm_New` fails (`NULL`).
    pub fn failing_start() -> Self {
        Self {
            fail_start: true,
            ..Self::new()
        }
    }
}

impl VlmBackend for MemoryVlmBackend {
    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn vlm_new(&mut self, object_name: &str) -> VlcResult<u64> {
        if !self.enabled {
            return Err(VlcError::Unsupported(VLM_DISABLED_ERROR.to_owned()));
        }
        if self.fail_start {
            return Err(VlcError::Generic(VLM_START_ERROR.to_owned()));
        }
        let handle = self.next_handle;
        self.next_handle = self.next_handle.saturating_add(1);
        self.active.insert(
            handle,
            VlmInstanceData {
                owner: object_name.to_owned(),
                media: BTreeMap::new(),
                command_history: Vec::new(),
            },
        );
        Ok(handle)
    }

    fn vlm_delete(&mut self, handle: u64) -> VlcResult<()> {
        if self.active.remove(&handle).is_some() {
            self.deleted.push(handle);
            Ok(())
        } else {
            Err(VlcError::NoObj)
        }
    }

    fn vlm_execute_command(&mut self, handle: u64, command: &str) -> (i32, Option<VlmMessage>) {
        let Some(instance) = self.active.get_mut(&handle) else {
            return (
                VLC_EGENERIC_CODE,
                Some(VlmMessage::with_value("vlm", "invalid VLM handle")),
            );
        };
        instance.command_history.push(command.to_owned());

        let tokens: Vec<&str> = command.split_whitespace().collect();
        let Some((&cmd, rest)) = tokens.split_first() else {
            return (
                VLC_EGENERIC_CODE,
                Some(VlmMessage::with_value("", "empty command")),
            );
        };

        match cmd {
            "new" => {
                if rest.len() >= 2 {
                    let name = rest[0];
                    let kind = rest[1];
                    instance.media.insert(name.to_owned(), kind.to_owned());
                    (VLC_SUCCESS_CODE, Some(VlmMessage::simple("new")))
                } else {
                    (
                        VLC_EGENERIC_CODE,
                        Some(VlmMessage::with_value("new", "Wrong command syntax")),
                    )
                }
            }
            "del" => {
                if let Some(&name) = rest.first() {
                    if instance.media.remove(name).is_some() {
                        (VLC_SUCCESS_CODE, Some(VlmMessage::simple("del")))
                    } else {
                        (
                            VLC_EGENERIC_CODE,
                            Some(VlmMessage::with_value(
                                "del",
                                format!("{name}: media unknown"),
                            )),
                        )
                    }
                } else {
                    (
                        VLC_EGENERIC_CODE,
                        Some(VlmMessage::with_value("del", "Wrong command syntax")),
                    )
                }
            }
            "show" => {
                let mut root = VlmMessage::simple("show");
                let mut media_node = VlmMessage::simple("media");
                for (name, kind) in &instance.media {
                    let mut item = VlmMessage::simple(name.clone());
                    item.add_child(VlmMessage::with_value("type", kind.clone()));
                    media_node.add_child(item);
                }
                root.add_child(media_node);
                (VLC_SUCCESS_CODE, Some(root))
            }
            "help" => {
                let mut root = VlmMessage::simple("help");
                root.add_child(VlmMessage::with_value("new", "new <name> <type>"));
                root.add_child(VlmMessage::with_value("del", "del <name>"));
                root.add_child(VlmMessage::with_value("show", "show"));
                (VLC_SUCCESS_CODE, Some(root))
            }
            other => (
                VLC_EGENERIC_CODE,
                Some(VlmMessage::with_value(
                    other,
                    format!("{other} : Unknown command"),
                )),
            ),
        }
    }
}

/// Safe representation of `lua_State *L` for `modules/lua/libs/vlm.c`.
pub struct LuaVlmState<'a> {
    object_name: String,
    stack: Vec<LuaValue>,
    metatables: BTreeMap<String, LuaTable>,
    backend: &'a mut dyn VlmBackend,
}

impl<'a> LuaVlmState<'a> {
    /// Creates a new Lua VLM state bound to an owning VLC object name and backend.
    pub fn new(object_name: impl Into<String>, backend: &'a mut dyn VlmBackend) -> Self {
        Self {
            object_name: object_name.into(),
            stack: Vec::new(),
            metatables: BTreeMap::new(),
            backend,
        }
    }

    /// Returns the owning VLC object identifier (`vlclua_get_this(L)`).
    pub fn get_this(&self) -> &str {
        &self.object_name
    }

    /// Returns the number of elements currently on the Lua stack (`lua_gettop(L)`).
    pub fn get_top(&self) -> usize {
        self.stack.len()
    }

    /// Resizes the Lua stack (`lua_settop(L, index)` for non-negative `index`).
    pub fn set_top(&mut self, index: usize) {
        if index <= self.stack.len() {
            self.stack.truncate(index);
        } else {
            self.stack.resize(index, LuaValue::Nil);
        }
    }

    /// Replaces the entire Lua argument stack (`1..=top`).
    pub fn set_args(&mut self, args: Vec<LuaValue>) {
        self.stack = args;
    }

    /// Pushes a value onto the top of the Lua stack.
    pub fn push(&mut self, value: LuaValue) {
        self.stack.push(value);
    }

    /// Pops the top value from the Lua stack.
    pub fn pop(&mut self) -> Option<LuaValue> {
        self.stack.pop()
    }

    /// Returns an immutable slice of the current Lua stack (index 0 corresponds to Lua slot 1).
    pub fn stack(&self) -> &[LuaValue] {
        &self.stack
    }

    /// Retrieves a registered metatable by name (e.g., `"vlm"`).
    pub fn metatable(&self, name: &str) -> Option<&LuaTable> {
        self.metatables.get(name)
    }

    /// Mirrors `luaL_newmetatable(L, tname)`: returns `true` if newly created, `false` if existing.
    pub fn new_metatable(&mut self, name: &str) -> bool {
        if self.metatables.contains_key(name) {
            false
        } else {
            self.metatables.insert(name.to_owned(), LuaTable::new());
            true
        }
    }

    /// Mirrors `luaL_checkudata(L, index, tname)` using 1-based Lua stack indexing.
    pub fn check_udata(&self, index: usize, tname: &str) -> VlcResult<u64> {
        if index == 0 || index > self.stack.len() {
            return Err(VlcError::InvalidArg(format!(
                "bad argument #{index} ({tname} expected, got no value)"
            )));
        }
        match &self.stack[index - 1] {
            LuaValue::Userdata(ud) if ud.metatable == tname => Ok(ud.handle),
            LuaValue::Userdata(ud) => Err(VlcError::InvalidArg(format!(
                "bad argument #{index} ({tname} expected, got {})",
                ud.metatable
            ))),
            _ => Err(VlcError::InvalidArg(format!(
                "bad argument #{index} ({tname} expected)"
            ))),
        }
    }

    /// Mirrors `luaL_checkstring(L, index)` using 1-based Lua stack indexing.
    pub fn check_string(&self, index: usize) -> VlcResult<String> {
        if index == 0 || index > self.stack.len() {
            return Err(VlcError::InvalidArg(format!(
                "bad argument #{index} (string expected, got no value)"
            )));
        }
        match &self.stack[index - 1] {
            LuaValue::String(s) => Ok(s.clone()),
            LuaValue::Integer(n) => Ok(n.to_string()),
            _ => Err(VlcError::InvalidArg(format!(
                "bad argument #{index} (string expected)"
            ))),
        }
    }
}

/// Translates a VLC integer return code to its descriptive message (`vlclua_push_ret`).
pub fn vlc_error_description(err_code: i32) -> &'static str {
    match err_code {
        VLC_SUCCESS_CODE => "Success",
        VLC_EGENERIC_CODE => "Generic error",
        -12 => "Out of memory",
        -22 => "Invalid argument",
        _ => "Unknown error",
    }
}

/// Pushes `(err_code, err_str)` onto the Lua stack (`vlclua_push_ret`), returning `2`.
pub fn vlclua_push_ret(state: &mut LuaVlmState<'_>, err_code: i32) -> usize {
    state.push(LuaValue::Integer(i64::from(err_code)));
    state.push(LuaValue::String(vlc_error_description(err_code).to_owned()));
    2
}

/// Converts a `VlmMessage` tree into a Lua table (`push_message` in `vlm.c`).
///
/// Mirrors:
/// - `table["name"] = message.name`
/// - if `!message.children.is_empty()`: `table["children"] = { [1] = ..., ... }`
/// - if `let Some(v) = message.value`: `table["value"] = v`
pub fn push_message(message: &VlmMessage) -> LuaTable {
    let mut table = LuaTable::new();
    table.set_field("name", LuaValue::String(message.name.clone()));

    if !message.children.is_empty() {
        let mut children_table = LuaTable::new();
        for (idx, child) in message.children.iter().enumerate() {
            children_table.set_index(idx + 1, LuaValue::Table(push_message(child)));
        }
        table.set_field("children", LuaValue::Table(children_table));
    }

    if let Some(value) = &message.value {
        table.set_field("value", LuaValue::String(value.clone()));
    }

    table
}

/// Instantiates a VLM userdata and attaches the `"vlm"` metatable (`vlclua_vlm_new`).
pub fn vlclua_vlm_new(state: &mut LuaVlmState<'_>) -> VlcResult<usize> {
    if !state.backend.is_enabled() {
        return Err(VlcError::Unsupported(VLM_DISABLED_ERROR.to_owned()));
    }

    let owner = state.object_name.clone();
    let handle = state
        .backend
        .vlm_new(&owner)
        .map_err(|_| VlcError::Generic(VLM_START_ERROR.to_owned()))?;

    if state.new_metatable(VLM_METATABLE_NAME) {
        let mut index_table = LuaTable::new();
        for entry in VLCLUA_VLM_REG {
            index_table.set_field(entry.name, LuaValue::Function(entry.func));
        }
        if let Some(mt) = state.metatables.get_mut(VLM_METATABLE_NAME) {
            mt.set_field("__index", LuaValue::Table(index_table));
            mt.set_field(
                "__gc",
                LuaValue::Function(LuaCFunction::new("vlclua_vlm_delete", vlclua_vlm_delete)),
            );
        }
    }

    state.push(LuaValue::Userdata(LuaVlmUserdata {
        handle,
        metatable: VLM_METATABLE_NAME.to_owned(),
    }));
    Ok(1)
}

/// Garbage-collection / explicit destructor for a VLM userdata (`vlclua_vlm_delete`).
pub fn vlclua_vlm_delete(state: &mut LuaVlmState<'_>) -> VlcResult<usize> {
    let handle = state.check_udata(1, VLM_METATABLE_NAME)?;
    state.backend.vlm_delete(handle)?;
    Ok(0)
}

/// Executes a command on a VLM userdata (`vlclua_vlm_execute_command`).
///
/// Stack args: `(vlm_userdata, command_string)`.
/// Clears the stack, pushes `(message_table, err_code, err_str)`, and returns `Ok(3)`.
pub fn vlclua_vlm_execute_command(state: &mut LuaVlmState<'_>) -> VlcResult<usize> {
    let handle = state.check_udata(1, VLM_METATABLE_NAME)?;
    let command = state.check_string(2)?;

    let (ret, message) = state.backend.vlm_execute_command(handle, &command);
    state.set_top(0);

    match message {
        Some(msg) => state.push(LuaValue::Table(push_message(&msg))),
        None => state.push(LuaValue::Nil),
    }

    let ret_count = vlclua_push_ret(state, ret);
    Ok(1 + ret_count)
}

/// Registers the `"vlm"` constructor function on the parent Lua table (`luaopen_vlm`).
pub fn luaopen_vlm(parent: &mut LuaTable) {
    parent.set_field(
        LUA_VLM_FIELD,
        LuaValue::Function(LuaCFunction::new("vlclua_vlm_new", vlclua_vlm_new)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luaopen_vlm_registers_constructor_and_new_builds_metatable() {
        let mut parent = LuaTable::new();
        luaopen_vlm(&mut parent);

        let ctor = match parent.get_field("vlm") {
            Some(LuaValue::Function(f)) => *f,
            other => panic!("expected vlm constructor function, got {other:?}"),
        };

        let mut backend = MemoryVlmBackend::new();
        let mut state = LuaVlmState::new("lua_http", &mut backend);
        assert_eq!(ctor.call(&mut state), Ok(1));
        assert_eq!(state.get_top(), 1);

        let mt = state
            .metatable(VLM_METATABLE_NAME)
            .expect("vlm metatable should be initialized");
        let index_tbl = mt
            .get_field("__index")
            .and_then(LuaValue::as_table)
            .expect("__index table should exist");
        assert!(matches!(
            index_tbl.get_field("execute_command"),
            Some(LuaValue::Function(_))
        ));
        assert!(matches!(
            mt.get_field("__gc"),
            Some(LuaValue::Function(_))
        ));
    }

    #[test]
    fn execute_command_pushes_message_tree_and_status() {
        let mut backend = MemoryVlmBackend::new();
        let mut state = LuaVlmState::new("lua_telnet", &mut backend);

        assert_eq!(vlclua_vlm_new(&mut state), Ok(1));
        let vlm_ud = state.pop().expect("userdata should be on stack");

        state.set_args(vec![
            vlm_ud.clone(),
            LuaValue::String("new cam1 broadcast".to_owned()),
        ]);
        assert_eq!(vlclua_vlm_execute_command(&mut state), Ok(3));
        assert_eq!(state.get_top(), 3);
        assert_eq!(state.stack()[1].as_integer(), Some(0));
        assert_eq!(state.stack()[2].as_str(), Some("Success"));
        let new_msg = state.stack()[0].as_table().expect("message table expected");
        assert_eq!(new_msg.get_field("name").and_then(LuaValue::as_str), Some("new"));
        assert!(new_msg.get_field("value").is_none());

        state.set_args(vec![vlm_ud.clone(), LuaValue::String("show".to_owned())]);
        assert_eq!(vlclua_vlm_execute_command(&mut state), Ok(3));
        let show_msg = state.stack()[0].as_table().expect("show table expected");
        let children = show_msg
            .get_field("children")
            .and_then(LuaValue::as_table)
            .expect("children table expected");
        let media_tbl = children
            .get_index(1)
            .and_then(LuaValue::as_table)
            .expect("1-based child #1 expected");
        assert_eq!(
            media_tbl.get_field("name").and_then(LuaValue::as_str),
            Some("media")
        );
        let cam1_tbl = media_tbl
            .get_field("children")
            .and_then(LuaValue::as_table)
            .and_then(|c| c.get_index(1))
            .and_then(LuaValue::as_table)
            .expect("cam1 child expected");
        assert_eq!(
            cam1_tbl.get_field("name").and_then(LuaValue::as_str),
            Some("cam1")
        );
        let type_tbl = cam1_tbl
            .get_field("children")
            .and_then(LuaValue::as_table)
            .and_then(|c| c.get_index(1))
            .and_then(LuaValue::as_table)
            .expect("type child expected");
        assert_eq!(
            type_tbl.get_field("value").and_then(LuaValue::as_str),
            Some("broadcast")
        );

        state.set_args(vec![vlm_ud]);
        assert_eq!(vlclua_vlm_delete(&mut state), Ok(0));
        assert!(backend.active.is_empty());
        assert_eq!(backend.deleted, vec![1]);
    }

    #[test]
    fn disabled_or_failed_vlm_returns_expected_errors() {
        let mut disabled = MemoryVlmBackend::disabled();
        let mut state_disabled = LuaVlmState::new("lua_intf", &mut disabled);
        let err = vlclua_vlm_new(&mut state_disabled).expect_err("disabled VLM must error");
        assert_eq!(err, VlcError::Unsupported(VLM_DISABLED_ERROR.to_owned()));

        let mut failing = MemoryVlmBackend::failing_start();
        let mut state_failing = LuaVlmState::new("lua_intf", &mut failing);
        let err = vlclua_vlm_new(&mut state_failing).expect_err("failing vlm_New must error");
        assert_eq!(err, VlcError::Generic(VLM_START_ERROR.to_owned()));
    }

    #[test]
    fn unknown_command_and_invalid_args_are_handled_cleanly() {
        let mut backend = MemoryVlmBackend::new();
        let mut state = LuaVlmState::new("lua_cli", &mut backend);
        assert_eq!(vlclua_vlm_new(&mut state), Ok(1));
        let vlm_ud = state.pop().expect("userdata expected");

        state.set_args(vec![
            vlm_ud,
            LuaValue::String("bogus_cmd".to_owned()),
        ]);
        assert_eq!(vlclua_vlm_execute_command(&mut state), Ok(3));
        assert_eq!(state.stack()[1].as_integer(), Some(-1));
        assert_eq!(state.stack()[2].as_str(), Some("Generic error"));
        let msg = state.stack()[0].as_table().expect("error table expected");
        assert_eq!(
            msg.get_field("name").and_then(LuaValue::as_str),
            Some("bogus_cmd")
        );
        assert_eq!(
            msg.get_field("value").and_then(LuaValue::as_str),
            Some("bogus_cmd : Unknown command")
        );

        state.set_args(vec![LuaValue::Integer(123), LuaValue::String("show".to_owned())]);
        assert!(matches!(
            vlclua_vlm_execute_command(&mut state),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
