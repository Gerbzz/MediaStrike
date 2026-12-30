//! Pure-Rust port of `videolan/vlc` `modules/lua/meta.c`.
//!
//! Upstream source: `videolan/vlc` (`modules/lua/meta.c`).
//! Original copyright (C) 2007-2008 the VideoLAN team (Antoine Cellerier,
//! Pierre d'Herbemont).
//! Original license: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! LGPL-2.1-or-later as part of the `vlc-rust` crate.
//!
//! Implements the Lua metadata reader, metadata fetcher, and artwork finder
//! bridge (`ReadMeta`, `FetchMeta`, `FindArt`), script initialization (`init`),
//! descriptor scope validation (`validate_scope`), entry-point execution (`run`),
//! and per-script callbacks (`fetch_art`, `read_meta`, `fetch_meta`).

use std::collections::HashMap;

use crate::prelude::*;

/// Subdirectory under the Lua scripts root containing metadata reader scripts
/// (`"meta" DIR_SEP "reader"` in `modules/lua/meta.c`).
pub const META_READER_DIR: &str = "meta/reader";

/// Subdirectory under the Lua scripts root containing metadata fetcher scripts
/// (`"meta" DIR_SEP "fetcher"` in `modules/lua/meta.c`).
pub const META_FETCHER_DIR: &str = "meta/fetcher";

/// Subdirectory under the Lua scripts root containing art finder scripts
/// (`"meta" DIR_SEP "art"` in `modules/lua/meta.c`).
pub const META_ART_DIR: &str = "meta/art";

/// Namespace registered in the Lua state before opening VLC submodules.
pub const VLC_NAMESPACE: &str = "vlc";

/// Lua script descriptor entry-point name.
pub const FN_DESCRIPTOR: &str = "descriptor";

/// Lua entry-point function name for artwork fetching (`FindArt`).
pub const FN_FETCH_ART: &str = "fetch_art";

/// Lua entry-point function name for metadata reading (`ReadMeta`).
pub const FN_READ_META: &str = "read_meta";

/// Lua entry-point function name for metadata fetching (`FetchMeta`).
pub const FN_FETCH_META: &str = "fetch_meta";

/// Ordered list of VLC Lua submodules opened by `init` in `modules/lua/meta.c`.
pub const LUA_META_SUBMODULES: &[&str] = &[
    "msg",
    "stream",
    "strings",
    "variables",
    "object",
    "xml",
    "input_item",
];

/// Metadata fetcher scope (`meta_fetcher_scope_t` in `include/vlc_meta_fetcher.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum MetaFetcherScope {
    /// Local-only scripts (`FETCHER_SCOPE_LOCAL = 0x01`).
    Local = 0x01,
    /// Network scripts (`FETCHER_SCOPE_NETWORK = 0x02`, restricted default).
    #[default]
    Network = 0x02,
    /// Matches both local and network scripts (`FETCHER_SCOPE_ANY = 0x03`).
    Any = 0x03,
}

impl MetaFetcherScope {
    /// Parses a descriptor `"scope"` string (`"local"` -> `Local`, otherwise `Network`),
    /// matching `run()` in `modules/lua/meta.c`.
    pub fn from_descriptor_str(scope: Option<&str>) -> Self {
        match scope {
            Some("local") => Self::Local,
            _ => Self::Network,
        }
    }
}

/// Log severity corresponding to `msg_Err`, `msg_Warn`, and `msg_Dbg` / `lua_Dbg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    Error,
    Warning,
    Debug,
}

/// Recorded log message emitted by `meta.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Minimal pure-Rust model of VLC's `input_item_t` used by `meta.c`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: Option<String>,
    pub meta: VlcMeta,
    pub art_url: Option<String>,
}

impl InputItem {
    /// Creates a new input item with the given URI.
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: None,
            meta: VlcMeta::new(),
            art_url: None,
        }
    }

    /// Sets the item's artwork URL (`input_item_SetArtURL`), syncing `VlcMeta` `"arturl"`.
    pub fn set_art_url(&mut self, url: impl Into<String>) {
        let url = url.into();
        self.meta.set("arturl", url.clone());
        self.art_url = Some(url);
    }

    /// Returns the item's artwork URL, if set.
    pub fn art_url(&self) -> Option<&str> {
        self.art_url.as_deref()
    }
}

/// Object context for `ReadMeta` (`demux_meta_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DemuxMeta {
    /// Reflects `lua_Disabled(p_this)` (`!var_InheritBool(p_this, "lua")`).
    pub lua_disabled: bool,
    pub item: InputItem,
    pub logs: Vec<LogEntry>,
}

impl DemuxMeta {
    /// Creates an enabled `DemuxMeta` context for the given input item.
    pub fn new(item: InputItem) -> Self {
        Self {
            lua_disabled: false,
            item,
            logs: Vec::new(),
        }
    }

    fn log(&mut self, level: LogLevel, message: impl Into<String>) {
        self.logs.push(LogEntry {
            level,
            message: message.into(),
        });
    }
}

/// Object context for `FetchMeta` and `FindArt` (`meta_fetcher_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MetaFetcher {
    /// Reflects `lua_Disabled(p_finder)` (`!var_InheritBool(p_finder, "lua")`).
    pub lua_disabled: bool,
    pub item: InputItem,
    pub scope: MetaFetcherScope,
    pub logs: Vec<LogEntry>,
}

impl MetaFetcher {
    /// Creates an enabled `MetaFetcher` context for the given input item and scope.
    pub fn new(item: InputItem, scope: MetaFetcherScope) -> Self {
        Self {
            lua_disabled: false,
            item,
            scope,
            logs: Vec::new(),
        }
    }

    fn log(&mut self, level: LogLevel, message: impl Into<String>) {
        self.logs.push(LogEntry {
            level,
            message: message.into(),
        });
    }
}

/// Scope-validation function pointer type (`luabatch_context_t::pf_validator`).
pub type ScopeValidatorFn = fn(&LuaBatchContext<'_>, MetaFetcherScope) -> bool;

/// Context passed through `vlclua_scripts_batch_execute` (`luabatch_context_t`).
pub struct LuaBatchContext<'a> {
    pub item: &'a mut InputItem,
    pub scope: MetaFetcherScope,
    pub validator: Option<ScopeValidatorFn>,
    pub logs: &'a mut Vec<LogEntry>,
}

impl<'a> LuaBatchContext<'a> {
    /// Records a log entry on the underlying VLC object's log buffer.
    pub fn log(&mut self, level: LogLevel, message: impl Into<String>) {
        self.logs.push(LogEntry {
            level,
            message: message.into(),
        });
    }
}

/// Lua stack value representation for pure-Rust `meta.c` execution.
#[derive(Debug, Clone, PartialEq)]
pub enum LuaValue {
    Nil,
    Boolean(bool),
    Number(f64),
    String(String),
    Table(HashMap<String, LuaValue>),
    Function(String),
}

impl LuaValue {
    pub fn is_nil(&self) -> bool {
        matches!(self, Self::Nil)
    }

    pub fn is_string(&self) -> bool {
        matches!(self, Self::String(_))
    }

    pub fn is_function(&self) -> bool {
        matches!(self, Self::Function(_))
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// Outcome of executing a registered Lua function in [`LuaState`].
pub type LuaCallHandler = fn(&mut LuaState, &mut InputItem) -> Result<Vec<LuaValue>, String>;

/// Script descriptor and entry points registered in a [`MemoryLuaHost`].
#[derive(Clone)]
pub struct LuaScriptEntry {
    pub filename: String,
    pub load_error: Option<String>,
    pub add_modules_path_error: bool,
    pub descriptor_scope: Option<String>,
    pub descriptor_error: Option<String>,
    pub functions: HashMap<String, LuaCallHandler>,
}

impl LuaScriptEntry {
    /// Creates a new valid script entry with no pre-populated functions.
    pub fn new(filename: impl Into<String>) -> Self {
        Self {
            filename: filename.into(),
            load_error: None,
            add_modules_path_error: false,
            descriptor_scope: None,
            descriptor_error: None,
            functions: HashMap::new(),
        }
    }

    /// Sets the `descriptor().scope` string (e.g. `"local"` or `"network"`).
    pub fn with_scope(mut self, scope: impl Into<String>) -> Self {
        self.descriptor_scope = Some(scope.into());
        self
    }

    /// Registers a callable Lua function on this script.
    pub fn with_function(mut self, name: impl Into<String>, handler: LuaCallHandler) -> Self {
        self.functions.insert(name.into(), handler);
        self
    }
}

/// Abstract host/loader interface used by `meta.c` to locate and execute Lua scripts.
pub trait LuaScriptHost {
    /// Lists script filenames present under `lua_dir` (e.g., `"meta/art"`).
    fn list_scripts(&self, lua_dir: &str) -> Vec<String>;

    /// Configures module search paths for `filename` (`vlclua_add_modules_path`).
    fn add_modules_path(&self, state: &mut LuaState, filename: &str) -> VlcResult<()>;

    /// Loads and evaluates `filename` into `state` (`vlclua_dofile`).
    fn dofile(&self, state: &mut LuaState, filename: &str) -> VlcResult<()>;
}

/// In-memory [`LuaScriptHost`] suitable for deterministic execution and unit tests.
#[derive(Default)]
pub struct MemoryLuaHost {
    scripts_by_dir: HashMap<String, Vec<LuaScriptEntry>>,
}

impl MemoryLuaHost {
    /// Creates an empty in-memory script host.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a script under a Lua directory (`"meta/reader"`, `"meta/fetcher"`, `"meta/art"`).
    pub fn register_script(&mut self, lua_dir: impl Into<String>, script: LuaScriptEntry) {
        self.scripts_by_dir
            .entry(lua_dir.into())
            .or_default()
            .push(script);
    }

    fn find_script(&self, filename: &str) -> Option<&LuaScriptEntry> {
        self.scripts_by_dir
            .values()
            .flatten()
            .find(|s| s.filename == filename)
    }
}

impl LuaScriptHost for MemoryLuaHost {
    fn list_scripts(&self, lua_dir: &str) -> Vec<String> {
        self.scripts_by_dir
            .get(lua_dir)
            .map(|entries| entries.iter().map(|e| e.filename.clone()).collect())
            .unwrap_or_default()
    }

    fn add_modules_path(&self, state: &mut LuaState, filename: &str) -> VlcResult<()> {
        if let Some(script) = self.find_script(filename) {
            if script.add_modules_path_error {
                return Err(VlcError::Generic(format!(
                    "cannot add modules path for {filename}"
                )));
            }
        }
        if let Some((dir, _)) = filename.rsplit_once('/') {
            state.module_paths.push(dir.to_string());
        } else {
            state.module_paths.push(".".to_string());
        }
        Ok(())
    }

    fn dofile(&self, state: &mut LuaState, filename: &str) -> VlcResult<()> {
        let Some(script) = self.find_script(filename) else {
            let err = format!("cannot open {filename}: No such file or directory");
            state.push(LuaValue::String(err.clone()));
            return Err(VlcError::NotFound(err));
        };

        if let Some(err) = &script.load_error {
            state.push(LuaValue::String(err.clone()));
            return Err(VlcError::Generic(err.clone()));
        }

        // Register descriptor() if the script defines a scope or descriptor error.
        if script.descriptor_scope.is_some() || script.descriptor_error.is_some() {
            let scope_opt = script.descriptor_scope.clone();
            let err_opt = script.descriptor_error.clone();
            state.set_global(FN_DESCRIPTOR, LuaValue::Function(FN_DESCRIPTOR.to_string()));
            state.set_descriptor_meta(scope_opt, err_opt);
        }

        for (fn_name, handler) in &script.functions {
            state.set_global(fn_name.clone(), LuaValue::Function(fn_name.clone()));
            state.handlers.insert(fn_name.clone(), *handler);
        }

        Ok(())
    }
}

/// Pure-Rust Lua state mirror tracking stack, globals, opened libraries, and handlers.
pub struct LuaState {
    stack: Vec<LuaValue>,
    globals: HashMap<String, LuaValue>,
    handlers: HashMap<String, LuaCallHandler>,
    descriptor_scope: Option<String>,
    descriptor_error: Option<String>,
    pub this_bound: bool,
    pub stdlibs_opened: bool,
    pub opened_libs: Vec<&'static str>,
    pub namespaces: HashMap<String, HashMap<String, LuaValue>>,
    pub module_paths: Vec<String>,
    pub item_bound: bool,
    pub closed: bool,
}

impl Default for LuaState {
    fn default() -> Self {
        Self::new()
    }
}

impl LuaState {
    /// Creates a fresh Lua state (`luaL_newstate`).
    pub fn new() -> Self {
        Self {
            stack: Vec::new(),
            globals: HashMap::new(),
            handlers: HashMap::new(),
            descriptor_scope: None,
            descriptor_error: None,
            this_bound: false,
            stdlibs_opened: false,
            opened_libs: Vec::new(),
            namespaces: HashMap::new(),
            module_paths: Vec::new(),
            item_bound: false,
            closed: false,
        }
    }

    fn set_descriptor_meta(&mut self, scope: Option<String>, err: Option<String>) {
        self.descriptor_scope = scope;
        self.descriptor_error = err;
    }

    /// Returns the number of elements on the stack (`lua_gettop`).
    pub fn get_top(&self) -> usize {
        self.stack.len()
    }

    /// Pushes a value onto the stack.
    pub fn push(&mut self, val: LuaValue) {
        self.stack.push(val);
    }

    /// Pushes `nil` onto the stack (`lua_pushnil`).
    pub fn push_nil(&mut self) {
        self.stack.push(LuaValue::Nil);
    }

    /// Pops up to `n` elements from the stack (`lua_pop`).
    pub fn pop(&mut self, n: usize) {
        let new_len = self.stack.len().saturating_sub(n);
        self.stack.truncate(new_len);
    }

    fn resolve_index(&self, idx: isize) -> Option<usize> {
        let len = self.stack.len() as isize;
        if idx > 0 {
            let zero_based = idx - 1;
            if zero_based < len {
                Some(zero_based as usize)
            } else {
                None
            }
        } else if idx < 0 {
            let resolved = len + idx;
            if resolved >= 0 {
                Some(resolved as usize)
            } else {
                None
            }
        } else {
            None
        }
    }

    /// Inspects a value at Lua stack index `idx` (1-based positive or negative).
    pub fn get_stack(&self, idx: isize) -> Option<&LuaValue> {
        self.resolve_index(idx).and_then(|i| self.stack.get(i))
    }

    /// Returns true if the stack slot is a function (`lua_isfunction`).
    pub fn is_function(&self, idx: isize) -> bool {
        self.get_stack(idx).is_some_and(LuaValue::is_function)
    }

    /// Returns true if the stack slot is a string (`lua_isstring`).
    pub fn is_string(&self, idx: isize) -> bool {
        self.get_stack(idx).is_some_and(LuaValue::is_string)
    }

    /// Returns true if the stack slot is missing or `nil` (`lua_isnoneornil`).
    pub fn is_none_or_nil(&self, idx: isize) -> bool {
        self.get_stack(idx).is_none_or(LuaValue::is_nil)
    }

    /// Returns the string slice at stack slot `idx`, if it is a string (`lua_tostring`).
    pub fn to_string(&self, idx: isize) -> Option<&str> {
        self.get_stack(idx).and_then(LuaValue::as_str)
    }

    /// Sets a global variable (`lua_setglobal`).
    pub fn set_global(&mut self, name: impl Into<String>, value: LuaValue) {
        let key = name.into();
        if value.is_nil() {
            self.globals.remove(&key);
        } else {
            self.globals.insert(key, value);
        }
    }

    /// Pushes global `name` (or `Nil` if unset) onto the stack (`lua_getglobal`).
    pub fn get_global(&mut self, name: &str) {
        let val = self.globals.get(name).cloned().unwrap_or(LuaValue::Nil);
        self.stack.push(val);
    }

    /// Reads field `key` from the table at `idx` and pushes it (`lua_getfield`).
    pub fn get_field(&mut self, idx: isize, key: &str) {
        let val = match self.get_stack(idx) {
            Some(LuaValue::Table(map)) => map.get(key).cloned().unwrap_or(LuaValue::Nil),
            _ => LuaValue::Nil,
        };
        self.stack.push(val);
    }

    /// Registers an empty or pre-populated namespace table (`luaL_register_namespace`).
    pub fn register_namespace(&mut self, name: impl Into<String>) {
        let key = name.into();
        self.namespaces.entry(key.clone()).or_default();
        self.globals.insert(key, LuaValue::Table(HashMap::new()));
    }

    /// Calls the function currently on top of the stack (`lua_pcall(L, nargs, nresults, 0)`).
    pub fn pcall(
        &mut self,
        nargs: usize,
        nresults: usize,
        item: &mut InputItem,
    ) -> Result<(), String> {
        let total_needed = 1 + nargs;
        if self.stack.len() < total_needed {
            return Err("stack underflow on pcall".to_string());
        }
        let fn_idx = self.stack.len() - total_needed;
        let fn_val = self.stack.remove(fn_idx);
        let args_start = fn_idx;
        let _args: Vec<LuaValue> = self.stack.drain(args_start..).collect();

        let fn_name = match fn_val {
            LuaValue::Function(name) => name,
            _ => {
                let err = "attempt to call a non-function value".to_string();
                self.stack.push(LuaValue::String(err.clone()));
                return Err(err);
            }
        };

        if fn_name == FN_DESCRIPTOR {
            if let Some(err) = self.descriptor_error.clone() {
                self.stack.push(LuaValue::String(err.clone()));
                return Err(err);
            }
            let mut tbl = HashMap::new();
            if let Some(scope) = &self.descriptor_scope {
                tbl.insert("scope".to_string(), LuaValue::String(scope.clone()));
            }
            let mut results = vec![LuaValue::Table(tbl)];
            results.resize(nresults, LuaValue::Nil);
            self.stack.extend(results);
            return Ok(());
        }

        let Some(handler) = self.handlers.get(&fn_name).copied() else {
            let err = format!("missing handler for Lua function {fn_name}");
            self.stack.push(LuaValue::String(err.clone()));
            return Err(err);
        };

        match handler(self, item) {
            Ok(mut returned) => {
                returned.resize(nresults, LuaValue::Nil);
                self.stack.extend(returned);
                Ok(())
            }
            Err(err) => {
                self.stack.push(LuaValue::String(err.clone()));
                Err(err)
            }
        }
    }

    /// Marks the Lua state closed (`lua_close`).
    pub fn close(&mut self) {
        self.closed = true;
        self.stack.clear();
    }
}

/// Initializes a Lua state with VLC metadata libraries and module search path
/// (`init` in `modules/lua/meta.c`).
pub fn init(
    host: &dyn LuaScriptHost,
    filename: &str,
    logs: &mut Vec<LogEntry>,
) -> VlcResult<LuaState> {
    let mut state = LuaState::new();
    state.this_bound = true; // vlclua_set_this(L, p_this)
    state.stdlibs_opened = true; // luaL_openlibs(L)
    state.register_namespace(VLC_NAMESPACE); // luaL_register_namespace(L, "vlc", p_reg)

    for &lib in LUA_META_SUBMODULES {
        state.opened_libs.push(lib);
        if lib == "input_item" {
            state.item_bound = true; // luaopen_input_item(L, p_item)
        }
    }

    if host.add_modules_path(&mut state, filename).is_err() {
        logs.push(LogEntry {
            level: LogLevel::Warning,
            message: format!("Error while setting the module search path for {filename}"),
        });
        state.close();
        return Err(VlcError::Generic(format!(
            "failed to set module search path for {filename}"
        )));
    }

    Ok(state)
}

/// Validates script `e_scope` against the batch context scope
/// (`validate_scope` in `modules/lua/meta.c`).
pub fn validate_scope(ctx: &LuaBatchContext<'_>, scope: MetaFetcherScope) -> bool {
    ctx.scope == MetaFetcherScope::Any || ctx.scope == scope
}

/// Loads `filename`, checks optional `descriptor().scope`, and invokes `lua_function()`
/// (`run` in `modules/lua/meta.c`).
///
/// On success, leaves the 1 return value of `lua_function()` on top of `state`'s stack.
/// On error, pops 1 stack slot (matching `goto error; lua_pop(L, 1);`) and returns `Err`.
pub fn run(
    host: &dyn LuaScriptHost,
    filename: &str,
    state: &mut LuaState,
    lua_function: &str,
    ctx: &mut LuaBatchContext<'_>,
) -> VlcResult<()> {
    // Ugly hack to delete previous versions of the entry-point function.
    state.set_global(lua_function, LuaValue::Nil);

    // Load and run the script(s).
    if host.dofile(state, filename).is_err() {
        let err_msg = state
            .to_string(-1)
            .unwrap_or("unknown error")
            .to_string();
        ctx.log(
            LogLevel::Warning,
            format!("Error loading script {filename}: {err_msg}"),
        );
        state.pop(1);
        return Err(VlcError::Generic(err_msg));
    }

    // Default to restricted network scope unless descriptor().scope == "local".
    let mut e_scope = MetaFetcherScope::Network;
    state.get_global(FN_DESCRIPTOR);
    let top_is_fn = state.is_function(state.get_top() as isize);
    if top_is_fn && state.pcall(0, 1, ctx.item).is_ok() {
        state.get_field(-1, "scope");
        if state.to_string(-1) == Some("local") {
            e_scope = MetaFetcherScope::Local;
        }
        state.pop(1);
    }
    state.pop(1);

    if let Some(validator) = ctx.validator {
        if !validator(ctx, e_scope) {
            ctx.log(
                LogLevel::Debug,
                format!("skipping script (unmatched scope) {filename}"),
            );
            state.pop(1);
            return Err(VlcError::Generic(format!(
                "unmatched scope for {filename}"
            )));
        }
    }

    state.get_global(lua_function);
    if !state.is_function(state.get_top() as isize) {
        ctx.log(
            LogLevel::Warning,
            format!(
                "Error while running script {filename}, function {lua_function}() not found"
            ),
        );
        state.pop(1);
        return Err(VlcError::NotFound(format!(
            "function {lua_function}() not found in {filename}"
        )));
    }

    if let Err(err_msg) = state.pcall(0, 1, ctx.item) {
        let top_msg = state
            .to_string(state.get_top() as isize)
            .unwrap_or(&err_msg)
            .to_string();
        ctx.log(
            LogLevel::Warning,
            format!(
                "Error while running script {filename}, function {lua_function}(): {top_msg}"
            ),
        );
        state.pop(1);
        return Err(VlcError::Generic(top_msg));
    }

    Ok(())
}

/// Callback for `scripts_batch_execute` that runs `fetch_art()` on a single script
/// (`fetch_art` in `modules/lua/meta.c`).
pub fn fetch_art(
    host: &dyn LuaScriptHost,
    filename: &str,
    ctx: &mut LuaBatchContext<'_>,
) -> VlcResult<()> {
    let mut state = init(host, filename, ctx.logs)?;

    let ret = run(host, filename, &mut state, FN_FETCH_ART, ctx);
    if ret.is_err() {
        state.close();
        return ret;
    }

    if state.get_top() == 0 {
        ctx.log(LogLevel::Error, "Script went completely foobar");
        state.close();
        return Err(VlcError::Generic("Script went completely foobar".into()));
    }

    if !state.is_string(-1) {
        if !state.is_none_or_nil(-1) {
            ctx.log(
                LogLevel::Error,
                format!("Lua art fetcher script {filename}: didn't return a string"),
            );
        }
        state.close();
        return Err(VlcError::Generic(format!(
            "Lua art fetcher script {filename}: didn't return a string"
        )));
    }

    if let Some(value) = state.to_string(-1).map(str::to_string) {
        if !value.is_empty() {
            ctx.log(LogLevel::Debug, format!("setting arturl: {value}"));
            ctx.item.set_art_url(value);
        }
    }

    state.close();
    Ok(())
}

/// Callback for `scripts_batch_execute` that runs `read_meta()` on a single script
/// (`read_meta` in `modules/lua/meta.c`).
///
/// Mirrors upstream VLC's intentional continuation rule:
/// `"Continue even if an error occurred: all \"meta reader\" are always run."`
/// returning `Err` even when `run` returned `Ok(())`, so batch execution visits
/// every script in `"meta/reader"`.
pub fn read_meta(
    host: &dyn LuaScriptHost,
    filename: &str,
    item: &mut InputItem,
    logs: &mut Vec<LogEntry>,
) -> VlcResult<()> {
    let mut state = init(host, filename, logs)?;
    let mut ctx = LuaBatchContext {
        item,
        scope: MetaFetcherScope::Any,
        validator: None,
        logs,
    };
    let ret = run(host, filename, &mut state, FN_READ_META, &mut ctx);
    state.close();

    // Continue even if an error occurred: all "meta reader" are always run.
    match ret {
        Ok(()) => Err(VlcError::Generic(
            "continue executing remaining meta reader scripts".into(),
        )),
        Err(e) => Err(e),
    }
}

/// Callback for `scripts_batch_execute` that runs `fetch_meta()` on a single script
/// (`fetch_meta` in `modules/lua/meta.c`).
pub fn fetch_meta(
    host: &dyn LuaScriptHost,
    filename: &str,
    ctx: &mut LuaBatchContext<'_>,
) -> VlcResult<()> {
    let mut state = init(host, filename, ctx.logs)?;
    let ret = run(host, filename, &mut state, FN_FETCH_META, ctx);
    state.close();
    ret
}

/// Executes `callback` across all scripts in `lua_dir`, stopping as soon as one
/// returns `Ok(())` (`vlclua_scripts_batch_execute` in `modules/lua/vlc.c`).
pub fn scripts_batch_execute<F>(
    host: &dyn LuaScriptHost,
    lua_dir: &str,
    mut callback: F,
) -> VlcResult<()>
where
    F: FnMut(&dyn LuaScriptHost, &str) -> VlcResult<()>,
{
    for filename in host.list_scripts(lua_dir) {
        if callback(host, &filename).is_ok() {
            return Ok(());
        }
    }
    Err(VlcError::Generic(format!(
        "no Lua script in {lua_dir} returned success"
    )))
}

/// Module entry point for reading metadata via `"meta/reader"` Lua scripts
/// (`ReadMeta` in `modules/lua/meta.c`).
pub fn read_meta_scripts(host: &dyn LuaScriptHost, demux_meta: &mut DemuxMeta) -> VlcResult<()> {
    if demux_meta.lua_disabled {
        return Err(VlcError::Generic("lua is disabled".into()));
    }
    let item = &mut demux_meta.item;
    let logs = &mut demux_meta.logs;
    scripts_batch_execute(host, META_READER_DIR, |h, filename| {
        read_meta(h, filename, item, logs)
    })
}

/// Module entry point for fetching metadata via `"meta/fetcher"` Lua scripts
/// (`FetchMeta` in `modules/lua/meta.c`).
pub fn fetch_meta_scripts(host: &dyn LuaScriptHost, finder: &mut MetaFetcher) -> VlcResult<()> {
    if finder.lua_disabled {
        return Err(VlcError::Generic("lua is disabled".into()));
    }
    let mut ctx = LuaBatchContext {
        item: &mut finder.item,
        scope: finder.scope,
        validator: Some(validate_scope),
        logs: &mut finder.logs,
    };
    scripts_batch_execute(host, META_FETCHER_DIR, |h, filename| {
        fetch_meta(h, filename, &mut ctx)
    })
}

/// Module entry point for finding artwork via `"meta/art"` Lua scripts
/// (`FindArt` in `modules/lua/meta.c`).
pub fn find_art(host: &dyn LuaScriptHost, finder: &mut MetaFetcher) -> VlcResult<()> {
    if finder.lua_disabled {
        return Err(VlcError::Generic("lua is disabled".into()));
    }
    let mut ctx = LuaBatchContext {
        item: &mut finder.item,
        scope: finder.scope,
        validator: Some(validate_scope),
        logs: &mut finder.logs,
    };
    scripts_batch_execute(host, META_ART_DIR, |h, filename| {
        fetch_art(h, filename, &mut ctx)
    })
}

/// Upstream-named alias for [`read_meta_scripts`] (`ReadMeta` in `modules/lua/meta.c`).
#[allow(non_snake_case)]
pub fn ReadMeta(host: &dyn LuaScriptHost, demux_meta: &mut DemuxMeta) -> VlcResult<()> {
    read_meta_scripts(host, demux_meta)
}

/// Upstream-named alias for [`fetch_meta_scripts`] (`FetchMeta` in `modules/lua/meta.c`).
#[allow(non_snake_case)]
pub fn FetchMeta(host: &dyn LuaScriptHost, finder: &mut MetaFetcher) -> VlcResult<()> {
    fetch_meta_scripts(host, finder)
}

/// Upstream-named alias for [`find_art`] (`FindArt` in `modules/lua/meta.c`).
#[allow(non_snake_case)]
pub fn FindArt(host: &dyn LuaScriptHost, finder: &mut MetaFetcher) -> VlcResult<()> {
    find_art(host, finder)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn art_return_url(_state: &mut LuaState, _item: &mut InputItem) -> Result<Vec<LuaValue>, String> {
        Ok(vec![LuaValue::String("https://example.org/cover.jpg".to_string())])
    }

    fn art_return_empty(_state: &mut LuaState, _item: &mut InputItem) -> Result<Vec<LuaValue>, String> {
        Ok(vec![LuaValue::String(String::new())])
    }

    fn art_return_number(_state: &mut LuaState, _item: &mut InputItem) -> Result<Vec<LuaValue>, String> {
        Ok(vec![LuaValue::Number(42.0)])
    }

    fn reader_set_title(_state: &mut LuaState, item: &mut InputItem) -> Result<Vec<LuaValue>, String> {
        item.meta.set("title", "Reader Title");
        Ok(vec![LuaValue::Nil])
    }

    fn reader_set_artist(_state: &mut LuaState, item: &mut InputItem) -> Result<Vec<LuaValue>, String> {
        item.meta.set("artist", "Reader Artist");
        Ok(vec![LuaValue::Nil])
    }

    fn fetcher_set_album(_state: &mut LuaState, item: &mut InputItem) -> Result<Vec<LuaValue>, String> {
        item.meta.set("album", "Fetched Album");
        Ok(vec![LuaValue::Nil])
    }

    #[test]
    fn test_init_opens_expected_libraries_and_handles_path_error() {
        let mut host = MemoryLuaHost::new();
        host.register_script(META_ART_DIR, LuaScriptEntry::new("meta/art/01_ok.lua"));
        let mut bad = LuaScriptEntry::new("meta/art/02_bad.lua");
        bad.add_modules_path_error = true;
        host.register_script(META_ART_DIR, bad);

        let mut logs = Vec::new();
        let state = init(&host, "meta/art/01_ok.lua", &mut logs).expect("init should succeed");
        assert!(state.this_bound);
        assert!(state.stdlibs_opened);
        assert!(state.item_bound);
        assert!(state.namespaces.contains_key(VLC_NAMESPACE));
        assert_eq!(state.opened_libs.as_slice(), LUA_META_SUBMODULES);
        assert_eq!(state.module_paths, vec!["meta/art".to_string()]);
        assert!(logs.is_empty());

        let err = init(&host, "meta/art/02_bad.lua", &mut logs);
        assert!(err.is_err());
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].level, LogLevel::Warning);
        assert!(logs[0].message.contains("module search path"));
    }

    #[test]
    fn test_find_art_validates_scope_and_sets_art_url() {
        let mut host = MemoryLuaHost::new();
        // Default/network script should be skipped when finder scope is Local.
        host.register_script(
            META_ART_DIR,
            LuaScriptEntry::new("meta/art/01_net.lua")
                .with_scope("network")
                .with_function(FN_FETCH_ART, art_return_url),
        );
        host.register_script(
            META_ART_DIR,
            LuaScriptEntry::new("meta/art/02_local.lua")
                .with_scope("local")
                .with_function(FN_FETCH_ART, art_return_url),
        );

        let mut finder = MetaFetcher::new(InputItem::new("file:///music/track.flac"), MetaFetcherScope::Local);
        FindArt(&host, &mut finder).expect("local art script should succeed");

        assert_eq!(finder.item.art_url(), Some("https://example.org/cover.jpg"));
        assert_eq!(finder.item.meta.get("arturl"), Some("https://example.org/cover.jpg"));
        assert!(finder
            .logs
            .iter()
            .any(|l| l.level == LogLevel::Debug && l.message.contains("unmatched scope")));
    }

    #[test]
    fn test_fetch_art_non_string_logs_error_and_empty_string_succeeds_without_setting() {
        let mut host = MemoryLuaHost::new();
        host.register_script(
            META_ART_DIR,
            LuaScriptEntry::new("meta/art/01_num.lua")
                .with_scope("local")
                .with_function(FN_FETCH_ART, art_return_number),
        );
        host.register_script(
            META_ART_DIR,
            LuaScriptEntry::new("meta/art/02_empty.lua")
                .with_scope("local")
                .with_function(FN_FETCH_ART, art_return_empty),
        );

        let mut finder = MetaFetcher::new(InputItem::new("file:///a.mp3"), MetaFetcherScope::Any);
        FindArt(&host, &mut finder).expect("empty string still returns VLC_SUCCESS");

        assert!(finder.item.art_url().is_none());
        assert!(finder
            .logs
            .iter()
            .any(|l| l.level == LogLevel::Error && l.message.contains("didn't return a string")));
    }

    #[test]
    fn test_read_meta_executes_all_reader_scripts_and_fetch_meta_stops_on_first() {
        let mut host = MemoryLuaHost::new();
        host.register_script(
            META_READER_DIR,
            LuaScriptEntry::new("meta/reader/01_title.lua")
                .with_function(FN_READ_META, reader_set_title),
        );
        host.register_script(
            META_READER_DIR,
            LuaScriptEntry::new("meta/reader/02_artist.lua")
                .with_function(FN_READ_META, reader_set_artist),
        );
        host.register_script(
            META_FETCHER_DIR,
            LuaScriptEntry::new("meta/fetcher/01_album.lua")
                .with_function(FN_FETCH_META, fetcher_set_album),
        );

        let mut demux = DemuxMeta::new(InputItem::new("file:///song.ogg"));
        // ReadMeta intentionally returns Err so batch execution visits every reader script.
        assert!(ReadMeta(&host, &mut demux).is_err());
        assert_eq!(demux.item.meta.get("title"), Some("Reader Title"));
        assert_eq!(demux.item.meta.get("artist"), Some("Reader Artist"));

        let mut finder = MetaFetcher::new(demux.item, MetaFetcherScope::Network);
        FetchMeta(&host, &mut finder).expect("network fetcher should succeed");
        assert_eq!(finder.item.meta.get("album"), Some("Fetched Album"));
    }

    #[test]
    fn test_disabled_lua_short_circuits_all_entry_points() {
        let mut host = MemoryLuaHost::new();
        host.register_script(
            META_ART_DIR,
            LuaScriptEntry::new("meta/art/01.lua")
                .with_scope("local")
                .with_function(FN_FETCH_ART, art_return_url),
        );

        let mut demux = DemuxMeta::new(InputItem::new("file:///disabled.mp3"));
        demux.lua_disabled = true;
        assert!(ReadMeta(&host, &mut demux).is_err());

        let mut finder = MetaFetcher::new(InputItem::new("file:///disabled.mp3"), MetaFetcherScope::Any);
        finder.lua_disabled = true;
        assert!(FetchMeta(&host, &mut finder).is_err());
        assert!(FindArt(&host, &mut finder).is_err());
        assert!(finder.item.art_url().is_none());
    }
}
