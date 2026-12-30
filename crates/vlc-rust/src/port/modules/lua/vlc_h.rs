//! Pure-Rust port of `videolan/vlc` `modules/lua/vlc.h` (`VLC_LUA_H`).
//!
//! Upstream provenance:
//! - File: `modules/lua/vlc.h` (VLC specific Lua library functions)
//! - Copyright (C) 2007-2008 the VideoLAN team
//! - Authors: Antoine Cellerier, Pierre d'Herbemont
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC headers & crate)
//!
//! This module provides a 100% self-contained safe pure-Rust port of the types,
//! constants, Lua 5.2+ stack compatibility helpers, object/playlist registry bridges,
//! batch script execution context, playlist/metadata table readers, and cooperative
//! interrupt / file-descriptor tracking table defined in `modules/lua/vlc.h`.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use crate::prelude::*;

/// Default TCP port for the VLC Lua telnet interface (`TELNETPORT_DEFAULT`).
pub const TELNETPORT_DEFAULT: u16 = 4212;

/// Minimum Lua version baseline targeted by upstream compat macros (`LUA_VERSION_NUM >= 502`).
pub const LUA_VERSION_NUM_COMPAT: u32 = 502;

/// Registry key storing the active VLC object (`vlclua_set_this` / `vlclua_get_this`).
pub const LUA_REGISTRY_THIS_KEY: &str = "__vlc_this";

/// Registry key storing the internal playlist handle (`vlclua_set_playlist_internal`).
pub const LUA_REGISTRY_PLAYLIST_KEY: &str = "__vlc_playlist_internal";

/// Registry key storing the cooperative interrupt handle (`vlclua_set_interrupt`).
pub const LUA_REGISTRY_INTERRUPT_KEY: &str = "__vlc_interrupt";

/// Registry key marking an initialized descriptor table (`vlclua_fd_init`).
pub const LUA_REGISTRY_DTABLE_KEY: &str = "__vlc_dtable";

/// Standard metadata field keys read by `vlclua_read_meta_data`.
const STANDARD_META_KEYS: &[&str] = &[
    "title",
    "artist",
    "genre",
    "copyright",
    "album",
    "tracknum",
    "description",
    "rating",
    "date",
    "setting",
    "url",
    "language",
    "nowplaying",
    "publisher",
    "encodedby",
    "arturl",
    "trackid",
    "director",
    "season",
    "episode",
    "show_name",
    "actors",
    "album_artist",
    "disc_number",
];

/// Cooperative interrupt signal mirroring `struct vlc_interrupt`.
#[derive(Debug, Default)]
pub struct VlcInterrupt {
    interrupted: AtomicBool,
    trigger_count: AtomicUsize,
}

impl VlcInterrupt {
    /// Creates a new non-interrupted cooperative cancellation signal.
    pub fn new() -> Self {
        Self::default()
    }

    /// Triggers the interrupt flag (`vlc_interrupt_raise` semantics).
    pub fn trigger(&self) {
        self.interrupted.store(true, Ordering::Release);
        self.trigger_count.fetch_add(1, Ordering::AcqRel);
    }

    /// Clears the interrupt flag.
    pub fn reset(&self) {
        self.interrupted.store(false, Ordering::Release);
    }

    /// Returns `true` if an interrupt has been raised.
    pub fn is_interrupted(&self) -> bool {
        self.interrupted.load(Ordering::Acquire)
    }

    /// Returns the total number of times this interrupt was raised.
    pub fn trigger_count(&self) -> usize {
        self.trigger_count.load(Ordering::Acquire)
    }
}

/// Minimal pure-Rust representation of `vlc_object_t` for Lua modules.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LuaObject {
    pub name: String,
    pub vars: HashMap<String, VlcValue>,
    pub debug_logs: Vec<String>,
}

impl LuaObject {
    /// Creates a new named VLC object context.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            vars: HashMap::new(),
            debug_logs: Vec::new(),
        }
    }

    /// Sets or updates an object variable.
    pub fn set_var(&mut self, key: impl Into<String>, value: VlcValue) {
        self.vars.insert(key.into(), value);
    }

    /// Reads an inherited boolean variable (`var_InheritBool`).
    ///
    /// Returns `false` if the variable is unset or non-boolean.
    pub fn var_inherit_bool(&self, key: &str) -> bool {
        match self.vars.get(key) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => false,
        }
    }

    /// Reads an inherited string variable (`var_InheritString`).
    pub fn var_inherit_string(&self, key: &str) -> Option<&str> {
        match self.vars.get(key) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Reads an inherited integer variable (`var_InheritInteger`).
    pub fn var_inherit_integer(&self, key: &str) -> Option<i64> {
        match self.vars.get(key) {
            Some(VlcValue::Int(i)) => Some(*i),
            _ => None,
        }
    }

    /// Appends a debug log message (`msg_GenericVa(..., VLC_MSG_DBG, ...)`).
    pub fn log_dbg(&mut self, message: impl Into<String>) {
        self.debug_logs.push(message.into());
    }
}

/// Pure-Rust representation of a Lua stack value.
#[derive(Debug, Clone, PartialEq)]
pub enum LuaValue {
    Nil,
    Boolean(bool),
    Integer(i64),
    Number(f64),
    String(String),
    Table(BTreeMap<String, LuaValue>),
    Function(String),
    UserData(usize),
}

impl LuaValue {
    /// Returns `true` if the value is `Nil`.
    pub fn is_nil(&self) -> bool {
        matches!(self, Self::Nil)
    }

    /// Returns `true` if the value is `Boolean`.
    pub fn is_boolean(&self) -> bool {
        matches!(self, Self::Boolean(_))
    }

    /// Returns `true` if the value is `String`.
    pub fn is_string(&self) -> bool {
        matches!(self, Self::String(_))
    }

    /// Returns `true` if the value is an integer or floating-point number.
    pub fn is_number(&self) -> bool {
        matches!(self, Self::Integer(_) | Self::Number(_))
    }

    /// Returns `true` if the value is a table.
    pub fn is_table(&self) -> bool {
        matches!(self, Self::Table(_))
    }

    /// Returns Lua's type name for diagnostics.
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Nil => "nil",
            Self::Boolean(_) => "boolean",
            Self::Integer(_) | Self::Number(_) => "number",
            Self::String(_) => "string",
            Self::Table(_) => "table",
            Self::Function(_) => "function",
            Self::UserData(_) => "userdata",
        }
    }

    /// Ports Lua 5.2+ `lua_objlen` / `lua_strlen` (`lua_rawlen`).
    pub fn raw_len(&self) -> usize {
        match self {
            Self::String(s) => s.len(),
            Self::Table(map) => {
                let mut seq_len = 0usize;
                loop {
                    let next = (seq_len + 1).to_string();
                    if map.contains_key(&next) {
                        seq_len += 1;
                    } else {
                        break;
                    }
                }
                if seq_len > 0 { seq_len } else { map.len() }
            }
            _ => 0,
        }
    }

    /// Ports `lua_equal` (`lua_compare(..., LUA_OPEQ)`).
    pub fn lua_eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Nil, Self::Nil) => true,
            (Self::Boolean(a), Self::Boolean(b)) => a == b,
            (Self::Integer(a), Self::Integer(b)) => a == b,
            (Self::Number(a), Self::Number(b)) => a == b,
            (Self::Integer(a), Self::Number(b)) => (*a as f64) == *b,
            (Self::Number(a), Self::Integer(b)) => *a == (*b as f64),
            (Self::String(a), Self::String(b)) => a == b,
            (Self::Table(a), Self::Table(b)) => a == b,
            (Self::Function(a), Self::Function(b)) => a == b,
            (Self::UserData(a), Self::UserData(b)) => a == b,
            _ => false,
        }
    }
}

/// Entry in a Lua function registration table (`luaL_Reg`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LuaReg {
    pub name: String,
    pub symbol: String,
}

impl LuaReg {
    /// Creates a new function registration record.
    pub fn new(name: impl Into<String>, symbol: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            symbol: symbol.into(),
        }
    }
}

/// Internal playlist context associated with a `LuaState` (`vlc_playlist_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LuaPlaylist {
    pub id: u64,
    pub name: String,
    pub items: Vec<LuaInputItem>,
}

impl LuaPlaylist {
    /// Creates a new playlist context.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            items: Vec::new(),
        }
    }
}

/// Pure-Rust representation of `input_item_t` fields manipulated by Lua helpers.
#[derive(Debug, Clone, PartialEq)]
pub struct LuaInputItem {
    pub uri: String,
    pub name: Option<String>,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub custom_meta: HashMap<String, String>,
    pub options: Vec<String>,
}

impl LuaInputItem {
    /// Creates a new input item with the specified URI/path.
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: None,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            custom_meta: HashMap::new(),
            options: Vec::new(),
        }
    }

    /// Sets a standard metadata field.
    pub fn set_meta(&mut self, key: impl Into<String>, val: impl Into<String>) {
        self.meta.set(key, val);
    }

    /// Sets a custom metadata field.
    pub fn set_custom_meta(&mut self, key: impl Into<String>, val: impl Into<String>) {
        self.custom_meta.insert(key.into(), val.into());
    }

    /// Appends a playback/demux option (`input_item_AddOption`).
    pub fn add_option(&mut self, option: impl Into<String>) {
        self.options.push(option.into());
    }
}

/// Metadata fetcher scope (`meta_fetcher_scope_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MetaFetcherScope {
    Local = 0x01,
    Network = 0x02,
    #[default]
    Any = 0x03,
}

impl MetaFetcherScope {
    /// Returns `true` if `self` covers the requested `required` scope.
    pub const fn covers(self, required: Self) -> bool {
        (self as u8 & required as u8) != 0
    }
}

/// Context passed to `demux_meta_t` module entry points (`ReadMeta`).
#[derive(Debug, Clone, PartialEq)]
pub struct DemuxMeta {
    pub obj: LuaObject,
    pub item: LuaInputItem,
}

/// Context passed to `meta_fetcher_t` module entry points (`FetchMeta` / `FindArt`).
#[derive(Debug, Clone, PartialEq)]
pub struct MetaFetcher {
    pub obj: LuaObject,
    pub item: LuaInputItem,
    pub scope: MetaFetcherScope,
}

/// Identifiers for all Lua module entry points declared in `modules/lua/vlc.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LuaModuleKind {
    ReadMeta,
    FetchMeta,
    FindArt,
    Playlist,
    Interface,
    Http,
    Telnet,
    Extension,
    ServicesDiscovery,
}

/// Trait covering all VLC Lua module entry points declared in `modules/lua/vlc.h`.
pub trait LuaModuleHandler {
    fn read_meta(&mut self, demux_meta: &mut DemuxMeta) -> VlcResult<()>;
    fn fetch_meta(&mut self, fetcher: &mut MetaFetcher) -> VlcResult<()>;
    fn find_art(&mut self, fetcher: &mut MetaFetcher) -> VlcResult<()>;
    fn import_lua_playlist(&mut self, obj: &mut LuaObject) -> VlcResult<()>;
    fn close_lua_playlist(&mut self, obj: &mut LuaObject);
    fn open_lua_intf(&mut self, obj: &mut LuaObject) -> VlcResult<()>;
    fn close_lua_intf(&mut self, obj: &mut LuaObject);
    fn open_lua_http(&mut self, obj: &mut LuaObject) -> VlcResult<()>;
    fn open_lua_telnet(&mut self, obj: &mut LuaObject) -> VlcResult<()>;
    fn open_extension(&mut self, obj: &mut LuaObject) -> VlcResult<()>;
    fn close_extension(&mut self, obj: &mut LuaObject);
    fn open_lua_sd(&mut self, obj: &mut LuaObject) -> VlcResult<()>;
    fn close_lua_sd(&mut self, obj: &mut LuaObject);
    fn probe_sd(&mut self, obj: &mut LuaObject, name: &str) -> VlcResult<bool>;
}

/// Module entry point dispatcher corresponding to `ReadMeta(demux_meta_t *)`.
pub fn read_meta(handler: &mut dyn LuaModuleHandler, demux_meta: &mut DemuxMeta) -> VlcResult<()> {
    handler.read_meta(demux_meta)
}

/// Module entry point dispatcher corresponding to `FetchMeta(meta_fetcher_t *)`.
pub fn fetch_meta(handler: &mut dyn LuaModuleHandler, fetcher: &mut MetaFetcher) -> VlcResult<()> {
    handler.fetch_meta(fetcher)
}

/// Module entry point dispatcher corresponding to `FindArt(meta_fetcher_t *)`.
pub fn find_art(handler: &mut dyn LuaModuleHandler, fetcher: &mut MetaFetcher) -> VlcResult<()> {
    handler.find_art(fetcher)
}

/// Module entry point dispatcher corresponding to `Import_LuaPlaylist(vlc_object_t *)`.
pub fn import_lua_playlist(handler: &mut dyn LuaModuleHandler, obj: &mut LuaObject) -> VlcResult<()> {
    handler.import_lua_playlist(obj)
}

/// Module entry point dispatcher corresponding to `Close_LuaPlaylist(vlc_object_t *)`.
pub fn close_lua_playlist(handler: &mut dyn LuaModuleHandler, obj: &mut LuaObject) {
    handler.close_lua_playlist(obj);
}

/// Module entry point dispatcher corresponding to `Open_LuaIntf(vlc_object_t *)`.
pub fn open_lua_intf(handler: &mut dyn LuaModuleHandler, obj: &mut LuaObject) -> VlcResult<()> {
    handler.open_lua_intf(obj)
}

/// Module entry point dispatcher corresponding to `Close_LuaIntf(vlc_object_t *)`.
pub fn close_lua_intf(handler: &mut dyn LuaModuleHandler, obj: &mut LuaObject) {
    handler.close_lua_intf(obj);
}

/// Module entry point dispatcher corresponding to `Open_LuaHTTP(vlc_object_t *)`.
pub fn open_lua_http(handler: &mut dyn LuaModuleHandler, obj: &mut LuaObject) -> VlcResult<()> {
    handler.open_lua_http(obj)
}

/// Module entry point dispatcher corresponding to `Open_LuaTelnet(vlc_object_t *)`.
pub fn open_lua_telnet(handler: &mut dyn LuaModuleHandler, obj: &mut LuaObject) -> VlcResult<()> {
    handler.open_lua_telnet(obj)
}

/// Module entry point dispatcher corresponding to `Open_Extension(vlc_object_t *)`.
pub fn open_extension(handler: &mut dyn LuaModuleHandler, obj: &mut LuaObject) -> VlcResult<()> {
    handler.open_extension(obj)
}

/// Module entry point dispatcher corresponding to `Close_Extension(vlc_object_t *)`.
pub fn close_extension(handler: &mut dyn LuaModuleHandler, obj: &mut LuaObject) {
    handler.close_extension(obj);
}

/// Module entry point dispatcher corresponding to `Open_LuaSD(vlc_object_t *)`.
pub fn open_lua_sd(handler: &mut dyn LuaModuleHandler, obj: &mut LuaObject) -> VlcResult<()> {
    handler.open_lua_sd(obj)
}

/// Module entry point dispatcher corresponding to `Close_LuaSD(vlc_object_t *)`.
pub fn close_lua_sd(handler: &mut dyn LuaModuleHandler, obj: &mut LuaObject) {
    handler.close_lua_sd(obj);
}

/// Script probe dispatcher corresponding to `vlclua_probe_sd(vlc_object_t *, const char *name)`.
pub fn vlclua_probe_sd(
    handler: &mut dyn LuaModuleHandler,
    obj: &mut LuaObject,
    name: &str,
) -> VlcResult<bool> {
    handler.probe_sd(obj, name)
}

/// Pure-Rust representation of `lua_State` supporting the stack, globals,
/// registry slots, and VLC context bindings required by `modules/lua/vlc.h`.
#[derive(Debug, Default)]
pub struct LuaState {
    stack: Vec<LuaValue>,
    pub globals: BTreeMap<String, LuaValue>,
    pub registry: BTreeMap<String, LuaValue>,
    pub package_paths: Vec<String>,
    this_obj: Option<LuaObject>,
    playlist_internal: Option<LuaPlaylist>,
    interrupt: Option<Arc<VlcInterrupt>>,
    pub last_error: Option<String>,
}

impl LuaState {
    /// Creates an empty Lua VM state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of elements on the stack (`lua_gettop`).
    pub fn top(&self) -> usize {
        self.stack.len()
    }

    /// Resolves a 1-based positive or negative Lua stack index into a 0-based `Vec` index.
    fn resolve_index(&self, idx: i32) -> VlcResult<usize> {
        let len = self.stack.len();
        if idx > 0 {
            let zero = (idx as usize).checked_sub(1).ok_or_else(|| {
                VlcError::InvalidArg(format!("invalid Lua stack index {idx}"))
            })?;
            if zero < len {
                Ok(zero)
            } else {
                Err(VlcError::InvalidArg(format!(
                    "Lua stack index {idx} out of bounds (top={len})"
                )))
            }
        } else if idx < 0 {
            let back = idx.unsigned_abs() as usize;
            if back <= len {
                Ok(len - back)
            } else {
                Err(VlcError::InvalidArg(format!(
                    "Lua stack index {idx} out of bounds (top={len})"
                )))
            }
        } else {
            Err(VlcError::InvalidArg("Lua stack index 0 is invalid".into()))
        }
    }

    /// Pushes a value onto the top of the Lua stack.
    pub fn push(&mut self, value: LuaValue) {
        self.stack.push(value);
    }

    /// Pushes `nil` onto the stack.
    pub fn push_nil(&mut self) {
        self.push(LuaValue::Nil);
    }

    /// Pushes a boolean onto the stack.
    pub fn push_boolean(&mut self, b: bool) {
        self.push(LuaValue::Boolean(b));
    }

    /// Pushes an integer onto the stack.
    pub fn push_integer(&mut self, n: i64) {
        self.push(LuaValue::Integer(n));
    }

    /// Pushes a floating-point number onto the stack.
    pub fn push_number(&mut self, n: f64) {
        self.push(LuaValue::Number(n));
    }

    /// Pushes a string onto the stack.
    pub fn push_string(&mut self, s: impl Into<String>) {
        self.push(LuaValue::String(s.into()));
    }

    /// Pushes a new empty table onto the stack (`lua_newtable`).
    pub fn new_table(&mut self) {
        self.push(LuaValue::Table(BTreeMap::new()));
    }

    /// Pops `count` elements from the top of the stack (`lua_pop`).
    pub fn pop(&mut self, count: usize) {
        let new_len = self.stack.len().saturating_sub(count);
        self.stack.truncate(new_len);
    }

    /// Pushes a copy of the element at `idx` onto the stack (`lua_pushvalue`).
    pub fn push_value(&mut self, idx: i32) -> VlcResult<()> {
        let pos = self.resolve_index(idx)?;
        let cloned = self.stack[pos].clone();
        self.stack.push(cloned);
        Ok(())
    }

    /// Returns a reference to the value at stack index `idx`.
    pub fn get(&self, idx: i32) -> VlcResult<&LuaValue> {
        let pos = self.resolve_index(idx)?;
        Ok(&self.stack[pos])
    }

    /// Returns a mutable reference to the value at stack index `idx`.
    pub fn get_mut(&mut self, idx: i32) -> VlcResult<&mut LuaValue> {
        let pos = self.resolve_index(idx)?;
        Ok(&mut self.stack[pos])
    }

    /// Returns `true` if stack index `idx` exists and is `Nil` (`lua_isnil`).
    pub fn is_nil(&self, idx: i32) -> bool {
        self.get(idx).map(|v| v.is_nil()).unwrap_or(false)
    }

    /// Returns `true` if stack index `idx` exists and is `Boolean` (`lua_isboolean`).
    pub fn is_boolean(&self, idx: i32) -> bool {
        self.get(idx).map(|v| v.is_boolean()).unwrap_or(false)
    }

    /// Returns `true` if stack index `idx` exists and is `String` (`lua_isstring`).
    pub fn is_string(&self, idx: i32) -> bool {
        self.get(idx).map(|v| v.is_string()).unwrap_or(false)
    }

    /// Returns `true` if stack index `idx` exists and is `Table` (`lua_istable`).
    pub fn is_table(&self, idx: i32) -> bool {
        self.get(idx).map(|v| v.is_table()).unwrap_or(false)
    }

    /// Pushes the global `name` onto the stack (or `Nil` if unset) (`lua_getglobal`).
    pub fn get_global(&mut self, name: &str) {
        let val = self.globals.get(name).cloned().unwrap_or(LuaValue::Nil);
        self.stack.push(val);
    }

    /// Pops the top value and assigns it to global `name` (`lua_setglobal`).
    pub fn set_global(&mut self, name: impl Into<String>) -> VlcResult<()> {
        let val = self
            .stack
            .pop()
            .ok_or_else(|| VlcError::InvalidArg("Lua stack underflow in set_global".into()))?;
        self.globals.insert(name.into(), val);
        Ok(())
    }

    /// Compares two stack values for equality (`lua_equal` / `lua_compare(..., LUA_OPEQ)`).
    pub fn lua_equal(&self, idx1: i32, idx2: i32) -> bool {
        match (self.get(idx1), self.get(idx2)) {
            (Ok(a), Ok(b)) => a.lua_eq(b),
            _ => false,
        }
    }

    /// Returns the raw length of the value at `idx` (`lua_objlen` / `lua_strlen`).
    pub fn lua_objlen(&self, idx: i32) -> usize {
        self.get(idx).map(LuaValue::raw_len).unwrap_or(0)
    }

    /// Alias of [`Self::lua_objlen`] matching `#define lua_strlen(L,idx) lua_rawlen(L,idx)`.
    pub fn lua_strlen(&self, idx: i32) -> usize {
        self.lua_objlen(idx)
    }

    /// Registers functions into the table currently at the top of the stack (`luaL_setfuncs`).
    pub fn lua_l_setfuncs(&mut self, regs: &[LuaReg]) -> VlcResult<()> {
        let top_val = self.get_mut(-1)?;
        match top_val {
            LuaValue::Table(map) => {
                for reg in regs {
                    map.insert(reg.name.clone(), LuaValue::Function(reg.symbol.clone()));
                }
                Ok(())
            }
            other => Err(VlcError::InvalidArg(format!(
                "expected table on Lua stack, got {}",
                other.type_name()
            ))),
        }
    }

    /// Registers functions into a global namespace table (`luaL_register_namespace`),
    /// creating the table if absent and leaving the namespace table on top of the stack.
    pub fn lua_l_register_namespace(&mut self, namespace: &str, regs: &[LuaReg]) -> VlcResult<()> {
        self.get_global(namespace);
        if self.is_nil(-1) {
            self.pop(1);
            self.new_table();
        }
        self.lua_l_setfuncs(regs)?;
        self.push_value(-1)?;
        self.set_global(namespace)?;
        Ok(())
    }
}

/// Logs a Lua debug message on `p_this` (`lua_Dbg`).
pub fn lua_dbg(p_this: &mut LuaObject, msg: impl Into<String>) {
    p_this.log_dbg(msg);
}

/// Returns `true` when Lua modules are disabled via the `"lua"` boolean variable (`lua_Disabled`).
pub fn lua_disabled(p_this: &LuaObject) -> bool {
    !p_this.var_inherit_bool("lua")
}

/// Checks that argument `narg` on the stack is a Lua boolean and returns it (`luaL_checkboolean`).
pub fn lua_l_checkboolean(state: &LuaState, narg: i32) -> VlcResult<bool> {
    match state.get(narg)? {
        LuaValue::Boolean(b) => Ok(*b),
        other => Err(VlcError::InvalidArg(format!(
            "bad argument #{narg} (boolean expected, got {})",
            other.type_name()
        ))),
    }
}

/// Returns boolean argument `narg`, or `def` if the argument is absent or `nil` (`luaL_optboolean`).
pub fn lua_l_optboolean(state: &LuaState, narg: i32, def: bool) -> VlcResult<bool> {
    match state.get(narg) {
        Ok(LuaValue::Nil) | Err(_) => Ok(def),
        Ok(_) => lua_l_checkboolean(state, narg),
    }
}

/// Returns `None` if argument `narg` is `nil`, or checks and returns the string slice (`luaL_nilorcheckstring`).
pub fn lua_l_nilorcheckstring(state: &LuaState, narg: i32) -> VlcResult<Option<&str>> {
    match state.get(narg)? {
        LuaValue::Nil => Ok(None),
        LuaValue::String(s) => Ok(Some(s.as_str())),
        other => Err(VlcError::InvalidArg(format!(
            "bad argument #{narg} (string or nil expected, got {})",
            other.type_name()
        ))),
    }
}

/// Duplicates string argument `narg`, or returns `None` if not a string (`luaL_strdupornull`).
pub fn lua_l_strdupornull(state: &LuaState, narg: i32) -> Option<String> {
    match state.get(narg) {
        Ok(LuaValue::String(s)) => Some(s.clone()),
        _ => None,
    }
}

/// Associates `p_this` (`vlc_object_t *`) with the `LuaState` (`vlclua_set_this`).
pub fn vlclua_set_this(state: &mut LuaState, p_this: LuaObject) {
    state.registry.insert(
        LUA_REGISTRY_THIS_KEY.to_string(),
        LuaValue::String(p_this.name.clone()),
    );
    state.this_obj = Some(p_this);
}

/// Retrieves the associated `LuaObject` from `LuaState` (`vlclua_get_this`).
pub fn vlclua_get_this(state: &LuaState) -> Option<&LuaObject> {
    state.this_obj.as_ref()
}

/// Retrieves a mutable reference to the associated `LuaObject` from `LuaState`.
pub fn vlclua_get_this_mut(state: &mut LuaState) -> Option<&mut LuaObject> {
    state.this_obj.as_mut()
}

/// Associates an internal playlist handle with `LuaState` (`vlclua_set_playlist_internal`).
pub fn vlclua_set_playlist_internal(state: &mut LuaState, playlist: LuaPlaylist) {
    state.registry.insert(
        LUA_REGISTRY_PLAYLIST_KEY.to_string(),
        LuaValue::Integer(playlist.id as i64),
    );
    state.playlist_internal = Some(playlist);
}

/// Retrieves the associated internal playlist handle (`vlclua_get_playlist_internal`).
pub fn vlclua_get_playlist_internal(state: &LuaState) -> Option<&LuaPlaylist> {
    state.playlist_internal.as_ref()
}

/// Retrieves a mutable reference to the associated internal playlist handle.
pub fn vlclua_get_playlist_internal_mut(state: &mut LuaState) -> Option<&mut LuaPlaylist> {
    state.playlist_internal.as_mut()
}

/// Formats the standard `vlclua_error` diagnostic message.
pub fn vlclua_format_error(file: &str, line: u32, func: &str) -> VlcError {
    VlcError::Generic(format!(
        "VLC lua error in file {file} line {line} (function {func})"
    ))
}

/// Records and returns a formatted `vlclua_error` on `LuaState`.
pub fn vlclua_error(state: &mut LuaState, file: &str, line: u32, func: &str) -> VlcError {
    let err = vlclua_format_error(file, line, func);
    state.last_error = Some(err.to_string());
    err
}

/// Pushes a VLC return code onto the Lua stack (`vlclua_push_ret`), returning the count of pushed values.
pub fn vlclua_push_ret(state: &mut LuaState, i_error: i32) -> i32 {
    state.push_integer(i_error as i64);
    1
}

/// Batch execution context (`luabatch_context_t`).
#[derive(Debug, Clone)]
pub struct LuaBatchContext {
    pub p_item: Option<LuaInputItem>,
    pub e_scope: MetaFetcherScope,
    pub pf_validator: Option<fn(&LuaBatchContext, MetaFetcherScope) -> bool>,
}

impl Default for LuaBatchContext {
    fn default() -> Self {
        Self {
            p_item: None,
            e_scope: MetaFetcherScope::Any,
            pf_validator: None,
        }
    }
}

impl LuaBatchContext {
    /// Creates a new batch context with an optional input item and scope.
    pub fn new(p_item: Option<LuaInputItem>, e_scope: MetaFetcherScope) -> Self {
        Self {
            p_item,
            e_scope,
            pf_validator: None,
        }
    }

    /// Evaluates the configured validator callback (if any) against `target_scope`.
    pub fn validate(&self, target_scope: MetaFetcherScope) -> bool {
        match self.pf_validator {
            Some(cb) => cb(self, target_scope),
            None => self.e_scope.covers(target_scope),
        }
    }
}

/// Lists candidate Lua directories/scripts for `luadirname` (`vlclua_dir_list`).
///
/// Checks `VLC_LUA_DIR` and `VLC_DATA_DIR` environment overrides if set, as well as
/// relative `lua/<luadirname>` if present on disk.
pub fn vlclua_dir_list(luadirname: &str) -> VlcResult<Vec<PathBuf>> {
    if luadirname.is_empty() {
        return Err(VlcError::InvalidArg("luadirname must not be empty".into()));
    }

    let mut dirs = Vec::new();
    let mut candidates = Vec::new();

    if let Ok(lua_root) = std::env::var("VLC_LUA_DIR") {
        candidates.push(PathBuf::from(lua_root).join(luadirname));
    }
    if let Ok(data_root) = std::env::var("VLC_DATA_DIR") {
        candidates.push(PathBuf::from(data_root).join("lua").join(luadirname));
    }
    candidates.push(PathBuf::from("lua").join(luadirname));

    for candidate in candidates {
        if candidate.is_dir() && !dirs.contains(&candidate) {
            dirs.push(candidate);
        }
    }
    Ok(dirs)
}

/// Releases a directory list returned by [`vlclua_dir_list`] (`vlclua_dir_list_free`).
pub fn vlclua_dir_list_free(dir_list: Vec<PathBuf>) {
    drop(dir_list);
}

/// Finds a named file inside the directories returned by [`vlclua_dir_list`] (`vlclua_find_file`).
pub fn vlclua_find_file(luadirname: &str, name: &str) -> Option<PathBuf> {
    if name.is_empty() {
        return None;
    }
    let dirs = vlclua_dir_list(luadirname).ok()?;
    for dir in dirs {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Executes `func` on all scripts in `luadirname` and stops once `func` returns `Ok(())`
/// (`vlclua_scripts_batch_execute`).
pub fn vlclua_scripts_batch_execute<F>(
    p_this: &mut LuaObject,
    luadirname: &str,
    mut func: F,
    user_data: &LuaBatchContext,
) -> VlcResult<()>
where
    F: FnMut(&mut LuaObject, &Path, &LuaBatchContext) -> VlcResult<()>,
{
    let dirs = vlclua_dir_list(luadirname)?;
    let mut scripts = Vec::new();
    for dir in &dirs {
        let entries = fs::read_dir(dir).map_err(|e| VlcError::Io(e.to_string()))?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
                if ext == "lua" || ext == "luac" {
                    scripts.push(path);
                }
            }
        }
    }
    scripts.sort();
    vlclua_dir_list_free(dirs);

    for script in scripts {
        if func(p_this, &script, user_data).is_ok() {
            return Ok(());
        }
    }

    Err(VlcError::NotFound(format!(
        "no Lua script succeeded in '{luadirname}'"
    )))
}

/// Loads/validates a Lua script from `url` into `state` (`vlclua_dofile`).
///
/// Supports local filesystem paths and `file://` URLs; rejects remote or unsupported
/// schemes explicitly rather than silently succeeding.
pub fn vlclua_dofile(p_this: &mut LuaObject, state: &mut LuaState, url: &str) -> VlcResult<()> {
    if url.is_empty() {
        return Err(VlcError::InvalidArg("empty script URL".into()));
    }
    let path_str = if let Some(stripped) = url.strip_prefix("file://") {
        stripped
    } else if url.contains("://") {
        return Err(VlcError::Unsupported(format!(
            "unsupported Lua script stream scheme in '{url}'"
        )));
    } else {
        url
    };

    let bytes = fs::read(path_str).map_err(|e| VlcError::Io(format!("{path_str}: {e}")))?;
    p_this.log_dbg(format!("loaded Lua script '{path_str}' ({} bytes)", bytes.len()));
    state.registry.insert(
        "__last_dofile".to_string(),
        LuaValue::String(path_str.to_string()),
    );
    Ok(())
}

/// Reads an `"options"` list from the Lua table at the top of the stack (`vlclua_read_options`).
pub fn vlclua_read_options(p_this: &mut LuaObject, state: &LuaState) -> VlcResult<Vec<String>> {
    let table = match state.get(-1)? {
        LuaValue::Table(map) => map,
        other => {
            return Err(VlcError::InvalidArg(format!(
                "expected table on Lua stack, got {}",
                other.type_name()
            )));
        }
    };

    let mut options = Vec::new();
    match table.get("options") {
        None | Some(LuaValue::Nil) => Ok(options),
        Some(LuaValue::String(single)) => {
            options.push(single.clone());
            Ok(options)
        }
        Some(LuaValue::Table(opt_map)) => {
            // Read sequential 1..N integer keys first, matching Lua ipairs semantics.
            let mut idx = 1usize;
            while let Some(val) = opt_map.get(&idx.to_string()) {
                match val {
                    LuaValue::String(s) => options.push(s.clone()),
                    other => p_this.log_dbg(format!(
                        "ignoring non-string option at index {idx} ({})",
                        other.type_name()
                    )),
                }
                idx += 1;
            }
            Ok(options)
        }
        Some(other) => {
            p_this.log_dbg(format!(
                "ignoring invalid 'options' field of type {}",
                other.type_name()
            ));
            Ok(options)
        }
    }
}

/// Reads standard VLC metadata fields from the Lua table at stack top into `item`
/// (`vlclua_read_meta_data`).
pub fn vlclua_read_meta_data(
    p_this: &mut LuaObject,
    state: &LuaState,
    item: &mut LuaInputItem,
) -> VlcResult<()> {
    let table = match state.get(-1)? {
        LuaValue::Table(map) => map,
        other => {
            return Err(VlcError::InvalidArg(format!(
                "expected table on Lua stack, got {}",
                other.type_name()
            )));
        }
    };

    for &key in STANDARD_META_KEYS {
        if let Some(val) = table.get(key) {
            match val {
                LuaValue::String(s) => item.set_meta(key, s.clone()),
                LuaValue::Integer(n) => item.set_meta(key, n.to_string()),
                LuaValue::Number(n) => item.set_meta(key, n.to_string()),
                LuaValue::Nil => {}
                other => p_this.log_dbg(format!(
                    "ignoring non-scalar meta '{key}' ({})",
                    other.type_name()
                )),
            }
        }
    }

    Ok(())
}

/// Reads custom metadata fields from the `"meta"` sub-table at stack top into `item`
/// (`vlclua_read_custom_meta_data`).
pub fn vlclua_read_custom_meta_data(
    p_this: &mut LuaObject,
    state: &LuaState,
    item: &mut LuaInputItem,
) -> VlcResult<()> {
    let table = match state.get(-1)? {
        LuaValue::Table(map) => map,
        other => {
            return Err(VlcError::InvalidArg(format!(
                "expected table on Lua stack, got {}",
                other.type_name()
            )));
        }
    };

    match table.get("meta") {
        None | Some(LuaValue::Nil) => Ok(()),
        Some(LuaValue::Table(meta_map)) => {
            for (k, v) in meta_map {
                match v {
                    LuaValue::String(s) => item.set_custom_meta(k.clone(), s.clone()),
                    LuaValue::Integer(n) => item.set_custom_meta(k.clone(), n.to_string()),
                    LuaValue::Number(n) => item.set_custom_meta(k.clone(), n.to_string()),
                    other => p_this.log_dbg(format!(
                        "ignoring custom meta '{k}' of type {}",
                        other.type_name()
                    )),
                }
            }
            Ok(())
        }
        Some(other) => {
            p_this.log_dbg(format!(
                "ignoring non-table 'meta' field ({})",
                other.type_name()
            ));
            Ok(())
        }
    }
}

/// Constructs a [`LuaInputItem`] from the Lua item table at the top of `state`'s stack
/// (`vlclua_read_input_item`).
pub fn vlclua_read_input_item(
    p_this: &mut LuaObject,
    state: &LuaState,
) -> VlcResult<LuaInputItem> {
    let table = match state.get(-1)? {
        LuaValue::Table(map) => map,
        other => {
            return Err(VlcError::InvalidArg(format!(
                "expected playlist item table on stack, got {}",
                other.type_name()
            )));
        }
    };

    let uri = match table.get("path") {
        Some(LuaValue::String(s)) if !s.is_empty() => s.clone(),
        _ => {
            return Err(VlcError::InvalidArg(
                "playlist item table missing non-empty 'path' string".into(),
            ));
        }
    };

    let mut item = LuaInputItem::new(uri);
    if let Some(LuaValue::String(name)) = table.get("name").or_else(|| table.get("title")) {
        item.name = Some(name.clone());
    }

    if let Some(dur_val) = table.get("duration") {
        let secs = match dur_val {
            LuaValue::Number(f) => *f,
            LuaValue::Integer(i) => *i as f64,
            _ => -1.0,
        };
        if secs > 0.0 && secs.is_finite() {
            item.duration = (secs * CLOCK_FREQ as f64).round() as VlcTick;
        }
    }

    for opt in vlclua_read_options(p_this, state)? {
        item.add_option(opt);
    }
    vlclua_read_meta_data(p_this, state, &mut item)?;
    vlclua_read_custom_meta_data(p_this, state, &mut item)?;

    Ok(item)
}

/// Appends the Lua modules search path derived from `psz_filename` to `state`
/// (`vlclua_add_modules_path`).
pub fn vlclua_add_modules_path(state: &mut LuaState, filename: &str) -> VlcResult<()> {
    if filename.is_empty() {
        return Err(VlcError::InvalidArg("filename must not be empty".into()));
    }

    let path = Path::new(filename);
    let base_dir = path
        .parent()
        .and_then(|p| p.parent())
        .or_else(|| path.parent())
        .unwrap_or_else(|| Path::new("."));

    let modules_dir = base_dir.join("modules");
    let lua_pattern = modules_dir.join("?.lua").to_string_lossy().into_owned();
    let luac_pattern = modules_dir.join("?.luac").to_string_lossy().into_owned();

    if !state.package_paths.contains(&lua_pattern) {
        state.package_paths.push(lua_pattern);
    }
    if !state.package_paths.contains(&luac_pattern) {
        state.package_paths.push(luac_pattern);
    }

    let joined = state.package_paths.join(";");
    let mut package_tbl = match state.globals.get("package") {
        Some(LuaValue::Table(t)) => t.clone(),
        _ => BTreeMap::new(),
    };
    package_tbl.insert("path".to_string(), LuaValue::String(joined));
    state
        .globals
        .insert("package".to_string(), LuaValue::Table(package_tbl));

    Ok(())
}

/// File descriptors table (`vlclua_dtable_t`).
#[derive(Debug, Default)]
pub struct LuaDTable {
    pub interrupt: Option<Arc<VlcInterrupt>>,
    pub fdv: Vec<i32>,
}

impl LuaDTable {
    /// Creates an empty, uninitialized descriptor table.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of tracked file descriptors (`fdc`).
    pub fn fdc(&self) -> usize {
        self.fdv.len()
    }

    /// Registers a file descriptor if not already present.
    pub fn register_fd(&mut self, fd: i32) -> VlcResult<()> {
        if fd < 0 {
            return Err(VlcError::InvalidArg(format!("negative file descriptor {fd}")));
        }
        if !self.fdv.contains(&fd) {
            self.fdv.push(fd);
        }
        Ok(())
    }

    /// Unregisters a file descriptor, returning `true` if it was present.
    pub fn unregister_fd(&mut self, fd: i32) -> bool {
        if let Some(pos) = self.fdv.iter().position(|&x| x == fd) {
            self.fdv.swap_remove(pos);
            true
        } else {
            false
        }
    }

    /// Returns `true` if `fd` is tracked in `fdv`.
    pub fn contains_fd(&self, fd: i32) -> bool {
        self.fdv.contains(&fd)
    }
}

/// Initializes a [`LuaDTable`] and binds it to `state`'s interrupt context (`vlclua_fd_init`).
pub fn vlclua_fd_init(state: &mut LuaState, dtable: &mut LuaDTable) -> VlcResult<()> {
    let interrupt = vlclua_set_interrupt(state);
    dtable.interrupt = Some(interrupt);
    dtable.fdv.clear();
    state
        .registry
        .insert(LUA_REGISTRY_DTABLE_KEY.to_string(), LuaValue::Boolean(true));
    Ok(())
}

/// Signals the interrupt associated with `dtable` (`vlclua_fd_interrupt`).
pub fn vlclua_fd_interrupt(dtable: &LuaDTable) {
    if let Some(interrupt) = &dtable.interrupt {
        interrupt.trigger();
    }
}

/// Releases tracked descriptors and clears the interrupt handle from `dtable` (`vlclua_fd_cleanup`).
pub fn vlclua_fd_cleanup(dtable: &mut LuaDTable) {
    dtable.fdv.clear();
    dtable.interrupt = None;
}

/// Ensures `state` has an associated [`VlcInterrupt`] and returns a shared handle to it
/// (`vlclua_set_interrupt`).
pub fn vlclua_set_interrupt(state: &mut LuaState) -> Arc<VlcInterrupt> {
    if let Some(existing) = &state.interrupt {
        return Arc::clone(existing);
    }
    let interrupt = Arc::new(VlcInterrupt::new());
    state.interrupt = Some(Arc::clone(&interrupt));
    state.registry.insert(
        LUA_REGISTRY_INTERRUPT_KEY.to_string(),
        LuaValue::Boolean(true),
    );
    interrupt
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lua_compat_and_argument_helpers() {
        let mut state = LuaState::new();
        state.push_boolean(true);
        state.push_nil();
        state.push_string("vlc://test");
        state.push_integer(42);

        assert_eq!(lua_l_checkboolean(&state, 1), Ok(true));
        assert_eq!(lua_l_optboolean(&state, 2, false), Ok(false));
        assert!(lua_l_checkboolean(&state, 3).is_err());

        assert_eq!(lua_l_nilorcheckstring(&state, 2), Ok(None));
        assert_eq!(lua_l_nilorcheckstring(&state, 3), Ok(Some("vlc://test")));
        assert!(lua_l_nilorcheckstring(&state, 4).is_err());

        assert_eq!(lua_l_strdupornull(&state, 3), Some("vlc://test".to_string()));
        assert_eq!(lua_l_strdupornull(&state, 2), None);
        assert_eq!(state.lua_strlen(3), 10);

        state.push_number(42.0);
        assert!(state.lua_equal(4, -1));

        let regs = [LuaReg::new("sleep", "vlclua_misc_sleep")];
        state.lua_l_register_namespace("vlc", &regs).unwrap();
        assert!(state.is_table(-1));
        assert!(matches!(
            state.globals.get("vlc"),
            Some(LuaValue::Table(tbl)) if tbl.contains_key("sleep")
        ));
    }

    #[test]
    fn test_object_disabled_and_registry_bindings() {
        let mut obj = LuaObject::new("lua-intf");
        assert!(lua_disabled(&obj));
        obj.set_var("lua", VlcValue::Bool(true));
        assert!(!lua_disabled(&obj));
        lua_dbg(&mut obj, "initialized");
        assert_eq!(obj.debug_logs, vec!["initialized".to_string()]);

        let mut state = LuaState::new();
        vlclua_set_this(&mut state, obj);
        assert_eq!(vlclua_get_this(&state).map(|o| o.name.as_str()), Some("lua-intf"));

        let playlist = LuaPlaylist::new(7, "Main Playlist");
        vlclua_set_playlist_internal(&mut state, playlist);
        assert_eq!(
            vlclua_get_playlist_internal(&state).map(|p| (p.id, p.name.as_str())),
            Some((7, "Main Playlist"))
        );

        assert_eq!(vlclua_push_ret(&mut state, 0), 1);
        assert_eq!(state.get(-1), Ok(&LuaValue::Integer(0)));
        let err = vlclua_error(&mut state, "vlc.h", 150, "test_fn");
        assert!(err.to_string().contains("function test_fn"));
    }

    #[test]
    fn test_read_input_item_meta_and_options() {
        let mut obj = LuaObject::new("playlist");
        let mut state = LuaState::new();

        let mut custom_meta = BTreeMap::new();
        custom_meta.insert("quality".to_string(), LuaValue::String("1080p".into()));

        let mut opts = BTreeMap::new();
        opts.insert("1".to_string(), LuaValue::String("http-referrer=https://example.org".into()));
        opts.insert("2".to_string(), LuaValue::String("network-caching=1000".into()));

        let mut item_tbl = BTreeMap::new();
        item_tbl.insert("path".to_string(), LuaValue::String("https://example.org/video.mp4".into()));
        item_tbl.insert("name".to_string(), LuaValue::String("Demo Stream".into()));
        item_tbl.insert("duration".to_string(), LuaValue::Number(12.5));
        item_tbl.insert("artist".to_string(), LuaValue::String("VideoLAN".into()));
        item_tbl.insert("options".to_string(), LuaValue::Table(opts));
        item_tbl.insert("meta".to_string(), LuaValue::Table(custom_meta));

        state.push(LuaValue::Table(item_tbl));

        let item = vlclua_read_input_item(&mut obj, &state).unwrap();
        assert_eq!(item.uri, "https://example.org/video.mp4");
        assert_eq!(item.name.as_deref(), Some("Demo Stream"));
        assert_eq!(item.duration, 12_500_000);
        assert_eq!(item.meta.get("artist"), Some("VideoLAN"));
        assert_eq!(item.custom_meta.get("quality").map(String::as_str), Some("1080p"));
        assert_eq!(item.options.len(), 2);
    }

    #[test]
    fn test_fd_dtable_interrupt_and_modules_path() {
        assert_eq!(TELNETPORT_DEFAULT, 4212);

        let mut state = LuaState::new();
        let mut dtable = LuaDTable::new();
        vlclua_fd_init(&mut state, &mut dtable).unwrap();

        dtable.register_fd(10).unwrap();
        dtable.register_fd(10).unwrap();
        dtable.register_fd(11).unwrap();
        assert_eq!(dtable.fdc(), 2);
        assert!(dtable.contains_fd(10));
        assert!(dtable.unregister_fd(10));
        assert_eq!(dtable.fdc(), 1);

        let interrupt = dtable.interrupt.as_ref().unwrap().clone();
        assert!(!interrupt.is_interrupted());
        vlclua_fd_interrupt(&dtable);
        assert!(interrupt.is_interrupted());
        assert_eq!(interrupt.trigger_count(), 1);

        vlclua_fd_cleanup(&mut dtable);
        assert_eq!(dtable.fdc(), 0);
        assert!(dtable.interrupt.is_none());

        vlclua_add_modules_path(&mut state, "/usr/lib/vlc/lua/intf/cli.lua").unwrap();
        assert_eq!(state.package_paths.len(), 2);
        assert!(matches!(
            state.globals.get("package"),
            Some(LuaValue::Table(tbl)) if tbl.contains_key("path")
        ));
    }
}
