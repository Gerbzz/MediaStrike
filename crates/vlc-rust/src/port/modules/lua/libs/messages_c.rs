//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/messages.c`.
//!
//! Upstream provenance:
//! - Source: `modules/lua/libs/messages.c` (~101 LOC)
//! - Copyright (C) 2007-2008 the VideoLAN team
//! - Authors: Antoine Cellerier, Pierre d'Herbemont
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Provides the `vlc.msg` Lua messaging library (`dbg`, `warn`, `err`, `info`),
//! forwarding each positional string argument on the Lua stack to the owning
//! VLC object's logger (`msg_Dbg`, `msg_Warn`, `msg_Err`, `msg_Info`).

use std::collections::BTreeMap;
use std::fmt;

use crate::prelude::*;

/// Namespace field name registered on the parent Lua table (`lua_setfield(L, -2, "msg")`).
pub const LUA_MSG_NAMESPACE: &str = "msg";

/// VLC message severity levels matching `msg_Dbg`, `msg_Warn`, `msg_Err`, and `msg_Info`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum MsgLevel {
    /// Debug diagnostic (`msg_Dbg`).
    Dbg,
    /// Warning diagnostic (`msg_Warn`).
    Warn,
    /// Error diagnostic (`msg_Err`).
    Err,
    /// Informational diagnostic (`msg_Info`).
    Info,
}

impl MsgLevel {
    /// Returns the short uppercase tag used in formatted log output.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dbg => "dbg",
            Self::Warn => "warning",
            Self::Err => "error",
            Self::Info => "info",
        }
    }
}

impl fmt::Display for MsgLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A single emitted VLC log message associated with a `vlc_object_t` owner.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogMessage {
    pub object_name: String,
    pub level: MsgLevel,
    pub text: String,
    pub timestamp: VlcTick,
}

/// Sink receiving messages emitted by `vlclua_msg_*`.
pub trait MsgSink {
    fn log(&mut self, object_name: &str, level: MsgLevel, text: &str);
}

/// Deterministic in-memory message sink for testing and embedded Lua hosts.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct MemoryMsgSink {
    pub entries: Vec<LogMessage>,
    pub default_timestamp: VlcTick,
}

impl MemoryMsgSink {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            default_timestamp: VLC_TICK_INVALID,
        }
    }

    pub fn with_timestamp(timestamp: VlcTick) -> Self {
        Self {
            entries: Vec::new(),
            default_timestamp: timestamp,
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

impl MsgSink for MemoryMsgSink {
    fn log(&mut self, object_name: &str, level: MsgLevel, text: &str) {
        self.entries.push(LogMessage {
            object_name: object_name.to_owned(),
            level,
            text: text.to_owned(),
            timestamp: self.default_timestamp,
        });
    }
}

/// Function pointer signature mirroring `int (*lua_CFunction)(lua_State *L)`.
pub type LuaMsgFn = fn(&mut LuaMsgState<'_>) -> VlcResult<usize>;

/// Entry in `vlclua_msg_reg[]` (`luaL_Reg`).
#[derive(Copy, Clone)]
pub struct LuaMsgRegEntry {
    pub name: &'static str,
    pub func: LuaMsgFn,
}

impl fmt::Debug for LuaMsgRegEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LuaMsgRegEntry")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// Static registration table mirroring `vlclua_msg_reg[]` in `messages.c`.
pub const VLCLUA_MSG_REG: &[LuaMsgRegEntry] = &[
    LuaMsgRegEntry {
        name: "dbg",
        func: vlclua_msg_dbg,
    },
    LuaMsgRegEntry {
        name: "warn",
        func: vlclua_msg_warn,
    },
    LuaMsgRegEntry {
        name: "err",
        func: vlclua_msg_err,
    },
    LuaMsgRegEntry {
        name: "info",
        func: vlclua_msg_info,
    },
];

/// Registered Lua table mapping method names (`"dbg"`, `"warn"`, `"err"`, `"info"`) to handlers.
pub type LuaMsgTable = BTreeMap<String, LuaMsgFn>;

/// Parent Lua module table onto which `luaopen_msg` sets the `"msg"` field.
#[derive(Debug, Default, Clone)]
pub struct LuaParentTable {
    pub fields: BTreeMap<String, LuaMsgTable>,
}

impl LuaParentTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the registered `"msg"` subtable if `luaopen_msg` has been called.
    pub fn msg_table(&self) -> Option<&LuaMsgTable> {
        self.fields.get(LUA_MSG_NAMESPACE)
    }
}

/// Minimal safe representation of `lua_State *L` for `vlclua_msg_*` calls.
///
/// Mirrors `lua_gettop(L)`, `luaL_checkstring(L, i)` (1-based stack indices),
/// and `vlclua_get_this(L)` (`vlc_object_t *p_this`).
pub struct LuaMsgState<'a> {
    object_name: String,
    stack: Vec<VlcValue>,
    sink: &'a mut dyn MsgSink,
}

impl<'a> LuaMsgState<'a> {
    /// Creates a new Lua messaging state bound to an owning VLC object name and sink.
    pub fn new(object_name: impl Into<String>, sink: &'a mut dyn MsgSink) -> Self {
        Self {
            object_name: object_name.into(),
            stack: Vec::new(),
            sink,
        }
    }

    /// Returns the owning VLC object identifier (`vlclua_get_this(L)`).
    pub fn get_this(&self) -> &str {
        &self.object_name
    }

    /// Replaces the Lua argument stack (`1..=top`).
    pub fn set_args(&mut self, args: Vec<VlcValue>) {
        self.stack = args;
    }

    /// Pushes a single argument onto the Lua stack.
    pub fn push(&mut self, value: VlcValue) {
        self.stack.push(value);
    }

    /// Clears the Lua stack.
    pub fn clear_stack(&mut self) {
        self.stack.clear();
    }

    /// Returns the number of elements on the Lua stack (`lua_gettop(L)`).
    pub fn get_top(&self) -> usize {
        self.stack.len()
    }

    /// Mirrors `luaL_checkstring(L, index)` using 1-based Lua stack indexing.
    ///
    /// In Lua, strings and numeric values (`Int`, `Float`) convert to string,
    /// whereas `Bool`, `Coords`, and `Void` (`nil`) fail with an argument error.
    pub fn check_string(&self, index: usize) -> VlcResult<String> {
        if index == 0 || index > self.stack.len() {
            return Err(VlcError::InvalidArg(format!(
                "bad argument #{index} (string expected, got no value)"
            )));
        }
        match &self.stack[index - 1] {
            VlcValue::String(s) => Ok(s.clone()),
            VlcValue::Int(n) => Ok(n.to_string()),
            VlcValue::Float(f) => Ok(f.to_string()),
            VlcValue::Bool(_) => Err(VlcError::InvalidArg(format!(
                "bad argument #{index} (string expected, got boolean)"
            ))),
            VlcValue::Coords { .. } => Err(VlcError::InvalidArg(format!(
                "bad argument #{index} (string expected, got coords)"
            ))),
            VlcValue::Void => Err(VlcError::InvalidArg(format!(
                "bad argument #{index} (string expected, got nil)"
            ))),
        }
    }

    fn emit_all(&mut self, level: MsgLevel) -> VlcResult<usize> {
        let top = self.get_top();
        let mut messages = Vec::with_capacity(top);
        for i in 1..=top {
            messages.push(self.check_string(i)?);
        }
        for msg in messages {
            self.sink.log(&self.object_name, level, &msg);
        }
        Ok(0)
    }
}

/// Logs all Lua string arguments at debug level (`vlclua_msg_dbg`).
///
/// Always returns `Ok(0)` (zero Lua return values) on success.
pub fn vlclua_msg_dbg(state: &mut LuaMsgState<'_>) -> VlcResult<usize> {
    state.emit_all(MsgLevel::Dbg)
}

/// Logs all Lua string arguments at warning level (`vlclua_msg_warn`).
///
/// Always returns `Ok(0)` (zero Lua return values) on success.
pub fn vlclua_msg_warn(state: &mut LuaMsgState<'_>) -> VlcResult<usize> {
    state.emit_all(MsgLevel::Warn)
}

/// Logs all Lua string arguments at error level (`vlclua_msg_err`).
///
/// Always returns `Ok(0)` (zero Lua return values) on success.
pub fn vlclua_msg_err(state: &mut LuaMsgState<'_>) -> VlcResult<usize> {
    state.emit_all(MsgLevel::Err)
}

/// Logs all Lua string arguments at info level (`vlclua_msg_info`).
///
/// Always returns `Ok(0)` (zero Lua return values) on success.
pub fn vlclua_msg_info(state: &mut LuaMsgState<'_>) -> VlcResult<usize> {
    state.emit_all(MsgLevel::Info)
}

/// Registers the `vlc.msg` table onto `parent` (`luaopen_msg`).
///
/// Equivalent to:
/// ```c
/// lua_newtable( L );
/// luaL_register( L, NULL, vlclua_msg_reg );
/// lua_setfield( L, -2, "msg" );
/// ```
pub fn luaopen_msg(parent: &mut LuaParentTable) {
    let mut table = LuaMsgTable::new();
    for entry in VLCLUA_MSG_REG {
        table.insert(entry.name.to_owned(), entry.func);
    }
    parent.fields.insert(LUA_MSG_NAMESPACE.to_owned(), table);
}

/// Looks up and invokes a registered `vlc.msg.<name>` function on `state`.
pub fn call_msg_method(
    parent: &LuaParentTable,
    method: &str,
    state: &mut LuaMsgState<'_>,
) -> VlcResult<usize> {
    let table = parent
        .msg_table()
        .ok_or_else(|| VlcError::NotFound("lua msg table not registered".to_owned()))?;
    let func = table
        .get(method)
        .ok_or_else(|| VlcError::NotFound(format!("unknown vlc.msg method '{method}'")))?;
    func(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luaopen_msg_registers_all_four_methods() {
        let mut parent = LuaParentTable::new();
        luaopen_msg(&mut parent);

        let table = parent.msg_table().expect("msg table should be registered");
        assert_eq!(table.len(), 4);
        assert!(table.contains_key("dbg"));
        assert!(table.contains_key("warn"));
        assert!(table.contains_key("err"));
        assert!(table.contains_key("info"));
    }

    #[test]
    fn msg_functions_emit_each_argument_in_order() {
        let mut parent = LuaParentTable::new();
        luaopen_msg(&mut parent);

        let mut sink = MemoryMsgSink::with_timestamp(VLC_TICK_0);
        let mut state = LuaMsgState::new("lua_intf", &mut sink);
        state.set_args(vec![
            VlcValue::String("first".to_owned()),
            VlcValue::Int(42),
            VlcValue::String("third".to_owned()),
        ]);

        assert_eq!(call_msg_method(&parent, "dbg", &mut state), Ok(0));
        assert_eq!(call_msg_method(&parent, "warn", &mut state), Ok(0));
        assert_eq!(call_msg_method(&parent, "err", &mut state), Ok(0));
        assert_eq!(call_msg_method(&parent, "info", &mut state), Ok(0));

        assert_eq!(sink.len(), 12);
        assert_eq!(
            sink.entries[0],
            LogMessage {
                object_name: "lua_intf".to_owned(),
                level: MsgLevel::Dbg,
                text: "first".to_owned(),
                timestamp: VLC_TICK_0,
            }
        );
        assert_eq!(sink.entries[4].level, MsgLevel::Warn);
        assert_eq!(sink.entries[4].text, "42");
        assert_eq!(sink.entries[7].level, MsgLevel::Err);
        assert_eq!(sink.entries[11].level, MsgLevel::Info);
        assert_eq!(sink.entries[11].text, "third");
    }

    #[test]
    fn zero_args_emits_nothing_and_returns_zero() {
        let mut sink = MemoryMsgSink::new();
        let mut state = LuaMsgState::new("lua_sd", &mut sink);

        assert_eq!(vlclua_msg_info(&mut state), Ok(0));
        assert!(sink.is_empty());
    }

    #[test]
    fn non_string_argument_rejects_without_partial_logging() {
        let mut sink = MemoryMsgSink::new();
        let mut state = LuaMsgState::new("lua_art", &mut sink);
        state.set_args(vec![
            VlcValue::String("ok".to_owned()),
            VlcValue::Bool(true),
        ]);

        let err = vlclua_msg_err(&mut state).expect_err("boolean should fail check_string");
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert!(sink.is_empty());
    }
}
