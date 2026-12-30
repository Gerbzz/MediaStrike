//! Pure-Rust port of `videolan/vlc` `modules/lua/intf.c`
//!
//! Upstream source: `videolan/vlc` (`modules/lua/intf.c`).
//! Original license: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! LGPL-2.1-or-later as part of the `vlc-rust` crate.
//!
//! Generic Lua interface lifecycle (`Open_LuaIntf`, `Open_LuaHTTP`,
//! `Open_LuaTelnet`, `Close_LuaIntf`), configuration generation (`MakeConfig`),
//! password redaction (`StripPasswords`), and worker thread execution (`Run`).

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Default telnet interface port (`TELNETPORT_DEFAULT` in `modules/lua/vlc.h`).
pub const TELNETPORT_DEFAULT: u16 = 4212;

/// Option names parsed by `config_ChainParse` with the `"lua-"` prefix (`ppsz_intf_options`).
pub const INTF_OPTIONS: &[&str] = &["intf", "config"];

/// Variable prefix used for Lua interface options.
pub const LUA_OPTION_PREFIX: &str = "lua-";

/// Worker thread name passed to `vlc_thread_set_name`.
pub const LUA_INTF_THREAD_NAME: &str = "vlc-lua-intf";

/// Ordered list of core VLC Lua submodules registered in `Start_LuaIntf`.
pub const LUA_CORE_SUBMODULES: &[&str] = &[
    "config",
    "httpd",
    "input",
    "msg",
    "misc",
    "fd",
    "object",
    "osd",
    "playlist",
    "stream",
    "strings",
    "variables",
    "video",
    "vlm",
    "volume",
    "gettext",
    "xml",
    "equalizer",
    "vlcio",
    "errno",
    "rand",
    "rd",
    "ml",
];

/// Windows desktop-only submodule registered when targeting desktop Windows.
pub const LUA_WIN_SUBMODULE: &str = "win";

/// Log severity corresponding to VLC's `msg_Err` / `msg_Warn` / `msg_Info` / `msg_Dbg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    Error,
    Warning,
    Info,
    Debug,
}

/// Recorded log message emitted by an interface object.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub header: Option<String>,
    pub message: String,
}

/// Parsed URL components matching the subset of `vlc_url_t` used by `MakeConfig`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcUrl {
    pub protocol: Option<String>,
    pub host: Option<String>,
    pub port: u16,
    pub path: Option<String>,
}

/// Parses a host or URL string into [`VlcUrl`] (porting `vlc_UrlParse` for telnet config).
pub fn vlc_url_parse(input: &str) -> VlcUrl {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return VlcUrl::default();
    }

    let (protocol, rest) = if let Some(idx) = trimmed.find("://") {
        (Some(trimmed[..idx].to_string()), &trimmed[idx + 3..])
    } else {
        (None, trimmed)
    };

    // Strip userinfo (`user@host`) if present.
    let after_auth = match rest.find('@') {
        Some(at_idx) => {
            let slash_idx = rest.find('/').unwrap_or(rest.len());
            if at_idx < slash_idx {
                &rest[at_idx + 1..]
            } else {
                rest
            }
        }
        None => rest,
    };

    let (authority, path) = match after_auth.find('/') {
        Some(slash_idx) => (&after_auth[..slash_idx], Some(after_auth[slash_idx..].to_string())),
        None => (after_auth, None),
    };

    let (host, port) = if let Some(stripped) = authority.strip_prefix('[') {
        // Bracketed IPv6 literal: `[::1]:4212` or `[::1]`.
        if let Some(end_bracket) = stripped.find(']') {
            let h = &stripped[..end_bracket];
            let tail = &stripped[end_bracket + 1..];
            let p = tail
                .strip_prefix(':')
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(0);
            (Some(h.to_string()), p)
        } else {
            (Some(authority.to_string()), 0)
        }
    } else if let Some(colon_idx) = authority.rfind(':') {
        let maybe_port = &authority[colon_idx + 1..];
        if !maybe_port.is_empty() && maybe_port.bytes().all(|b| b.is_ascii_digit()) {
            let p = maybe_port.parse::<u16>().unwrap_or(0);
            (Some(authority[..colon_idx].to_string()), p)
        } else {
            (Some(authority.to_string()), 0)
        }
    } else if authority.is_empty() {
        (None, 0)
    } else {
        (Some(authority.to_string()), 0)
    };

    VlcUrl {
        protocol,
        host,
        port,
        path,
    }
}

/// Escapes `'`, `"`, and `\` in a configuration string (`config_StringEscape` from `chain.c`).
pub fn config_string_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if matches!(ch, '\'' | '"' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// Dynamic Lua value stored in the interface Lua state.
#[derive(Debug, Clone, PartialEq)]
pub enum LuaValue {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    Table(BTreeMap<String, LuaValue>),
}

impl LuaValue {
    pub fn as_table(&self) -> Option<&BTreeMap<String, LuaValue>> {
        match self {
            Self::Table(t) => Some(t),
            _ => None,
        }
    }

    pub fn as_table_mut(&mut self) -> Option<&mut BTreeMap<String, LuaValue>> {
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
}

/// File-descriptor and interrupt tracking table (`vlclua_dtable_t` in `modules/lua/vlc.h`).
#[derive(Debug, Default)]
pub struct VlcluaDtable {
    pub interrupted: AtomicBool,
    pub fds: Mutex<Vec<i32>>,
    pub initialized: AtomicBool,
    pub cleaned_up: AtomicBool,
}

impl VlcluaDtable {
    pub fn new() -> Self {
        Self::default()
    }

    /// Initializes the descriptor table (`vlclua_fd_init`).
    pub fn init(&self) {
        self.interrupted.store(false, Ordering::SeqCst);
        self.initialized.store(true, Ordering::SeqCst);
        self.cleaned_up.store(false, Ordering::SeqCst);
    }

    /// Marks the descriptor table interrupted (`vlclua_fd_interrupt`).
    pub fn interrupt(&self) {
        self.interrupted.store(true, Ordering::SeqCst);
    }

    /// Returns whether an interrupt has been signaled.
    pub fn is_interrupted(&self) -> bool {
        self.interrupted.load(Ordering::SeqCst)
    }

    /// Cleans up tracked descriptors (`vlclua_fd_cleanup`).
    pub fn cleanup(&self) {
        if let Ok(mut fds) = self.fds.lock() {
            fds.clear();
        }
        self.cleaned_up.store(true, Ordering::SeqCst);
    }
}

/// Pure-Rust representation of `lua_State` for VLC Lua interface setup.
#[derive(Debug, Default)]
pub struct LuaState {
    pub globals: BTreeMap<String, LuaValue>,
    pub stack: Vec<LuaValue>,
    pub registered_namespaces: Vec<String>,
    pub opened_submodules: Vec<String>,
    pub module_search_paths: Vec<String>,
    pub playlist_attached: bool,
    pub this_attached: bool,
    pub closed: bool,
}

impl LuaState {
    /// Creates a fresh Lua state (`luaL_newstate`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an empty or extended namespace table (`luaL_register_namespace`).
    pub fn register_namespace(&mut self, name: &str) {
        self.registered_namespaces.push(name.to_string());
        let entry = self
            .globals
            .entry(name.to_string())
            .or_insert_with(|| LuaValue::Table(BTreeMap::new()));
        self.stack.push(entry.clone());
    }

    /// Pops `n` elements from the virtual Lua stack (`lua_pop`).
    pub fn pop(&mut self, n: usize) {
        for _ in 0..n {
            self.stack.pop();
        }
    }

    /// Evaluates a `config={...}` Lua chunk into `globals["config"]`.
    pub fn do_config_string(&mut self, script: &str) -> Result<(), String> {
        let trimmed = script.trim();
        let body = trimmed
            .strip_prefix("config")
            .map(str::trim_start)
            .and_then(|s| s.strip_prefix('='))
            .map(str::trim)
            .ok_or_else(|| "expected `config={...}` assignment".to_string())?;

        let mut parser = LuaTableParser::new(body);
        let table = parser.parse_table()?;
        parser.skip_ws();
        if !parser.is_eof() {
            // Allow trailing semicolon in Lua expressions.
            if parser.peek() == Some(';') {
                parser.pos += 1;
                parser.skip_ws();
            }
            if !parser.is_eof() {
                return Err(format!("unexpected trailing input at byte {}", parser.pos));
            }
        }
        self.globals.insert("config".to_string(), LuaValue::Table(table));
        Ok(())
    }

    pub fn set_global(&mut self, name: &str, value: LuaValue) {
        self.globals.insert(name.to_string(), value);
    }

    pub fn get_global(&self, name: &str) -> Option<&LuaValue> {
        self.globals.get(name)
    }

    pub fn get_global_mut(&mut self, name: &str) -> Option<&mut LuaValue> {
        self.globals.get_mut(name)
    }
}

/// Minimal recursive-descent Lua table literal parser for `lua-config` expressions.
struct LuaTableParser<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> LuaTableParser<'a> {
    fn new(src: &'a str) -> Self {
        Self { src, pos: 0 }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.src.len()
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn next_char(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn parse_table(&mut self) -> Result<BTreeMap<String, LuaValue>, String> {
        self.skip_ws();
        if self.next_char() != Some('{') {
            return Err("expected '{' starting Lua table".to_string());
        }
        let mut map = BTreeMap::new();
        let mut array_idx: usize = 1;

        loop {
            self.skip_ws();
            match self.peek() {
                Some('}') => {
                    self.pos += 1;
                    return Ok(map);
                }
                None => return Err("unterminated Lua table '{'".to_string()),
                _ => {}
            }

            if self.peek() == Some('[') {
                self.pos += 1;
                self.skip_ws();
                let key = match self.peek() {
                    Some('\'' | '"') => self.parse_quoted_string()?,
                    _ => self.parse_bare_token()?,
                };
                self.skip_ws();
                if self.next_char() != Some(']') {
                    return Err("expected ']' in table key".to_string());
                }
                self.skip_ws();
                if self.next_char() != Some('=') {
                    return Err("expected '=' after table key".to_string());
                }
                let val = self.parse_value()?;
                map.insert(key, val);
            } else {
                // Check for `ident = value` vs positional array element.
                let checkpoint = self.pos;
                if let Some(ident) = self.try_parse_ident() {
                    self.skip_ws();
                    if self.peek() == Some('=') {
                        self.pos += 1;
                        let val = self.parse_value()?;
                        map.insert(ident, val);
                    } else {
                        self.pos = checkpoint;
                        let val = self.parse_value()?;
                        map.insert(array_idx.to_string(), val);
                        array_idx += 1;
                    }
                } else {
                    let val = self.parse_value()?;
                    map.insert(array_idx.to_string(), val);
                    array_idx += 1;
                }
            }

            self.skip_ws();
            match self.peek() {
                Some(',' | ';') => {
                    self.pos += 1;
                }
                Some('}') => {}
                Some(c) => {
                    return Err(format!("expected ',' or '}}' in Lua table, found '{c}'"));
                }
                None => return Err("unterminated Lua table".to_string()),
            }
        }
    }

    fn try_parse_ident(&mut self) -> Option<String> {
        let start = self.pos;
        let first = self.peek()?;
        if !(first.is_ascii_alphabetic() || first == '_') {
            return None;
        }
        self.pos += first.len_utf8();
        while let Some(ch) = self.peek() {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        Some(self.src[start..self.pos].to_string())
    }

    fn parse_bare_token(&mut self) -> Result<String, String> {
        let start = self.pos;
        while let Some(ch) = self.peek() {
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == '.' {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err("expected identifier or number".to_string());
        }
        Ok(self.src[start..self.pos].to_string())
    }

    fn parse_quoted_string(&mut self) -> Result<String, String> {
        let quote = self
            .next_char()
            .filter(|c| *c == '\'' || *c == '"')
            .ok_or_else(|| "expected string quote".to_string())?;
        let mut out = String::new();
        while let Some(ch) = self.next_char() {
            if ch == quote {
                return Ok(out);
            }
            if ch == '\\' {
                let esc = self
                    .next_char()
                    .ok_or_else(|| "unterminated escape in Lua string".to_string())?;
                match esc {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    '\\' => out.push('\\'),
                    '\'' => out.push('\''),
                    '"' => out.push('"'),
                    other => out.push(other),
                }
            } else {
                out.push(ch);
            }
        }
        Err("unterminated Lua string literal".to_string())
    }

    fn parse_value(&mut self) -> Result<LuaValue, String> {
        self.skip_ws();
        match self.peek() {
            Some('{') => Ok(LuaValue::Table(self.parse_table()?)),
            Some('\'' | '"') => Ok(LuaValue::String(self.parse_quoted_string()?)),
            Some(_) => {
                let start = self.pos;
                while let Some(ch) = self.peek() {
                    if ch == ',' || ch == ';' || ch == '}' || ch.is_whitespace() {
                        break;
                    }
                    self.pos += ch.len_utf8();
                }
                let tok = &self.src[start..self.pos];
                if tok.is_empty() {
                    return Err("empty value in Lua table".to_string());
                }
                match tok {
                    "true" => Ok(LuaValue::Bool(true)),
                    "false" => Ok(LuaValue::Bool(false)),
                    "nil" => Ok(LuaValue::Nil),
                    _ => {
                        if let Ok(i) = tok.parse::<i64>() {
                            Ok(LuaValue::Int(i))
                        } else if let Ok(f) = tok.parse::<f64>() {
                            Ok(LuaValue::Float(f))
                        } else {
                            Err(format!("unsupported Lua literal '{tok}'"))
                        }
                    }
                }
            }
            None => Err("unexpected EOF while parsing Lua value".to_string()),
        }
    }
}

/// Host environment callbacks used by `Start_LuaIntf` and `Run`
/// (`vlclua_find_file`, `vlclua_dofile`, `vlclua_add_modules_path`).
pub trait LuaIntfHost: Send + Sync + std::fmt::Debug {
    /// Resolves a Lua script in `luadirname` (e.g. `"intf"`) by `name`.
    fn find_file(&self, luadirname: &str, name: &str) -> Option<String>;

    /// Appends module search paths derived from `filename` to `L`.
    fn add_modules_path(&self, state: &mut LuaState, filename: &str) -> VlcResult<()>;

    /// Executes the Lua script at `filename`.
    fn do_file(&self, filename: &str, state: &LuaState, dtable: &VlcluaDtable) -> VlcResult<()>;
}

/// Deterministic in-memory [`LuaIntfHost`] for embedding and unit tests.
#[derive(Debug, Default)]
pub struct MemoryLuaHost {
    /// Map of `(luadirname, script_name) -> resolved_path`.
    pub scripts: HashMap<(String, String), String>,
    /// Optional forced error for `do_file` on a matching path.
    pub failing_scripts: HashMap<String, String>,
    /// Log of executed script paths.
    pub executed_paths: Mutex<Vec<String>>,
    /// Whether `add_modules_path` should fail (for error-path tests).
    pub fail_modules_path: bool,
}

impl MemoryLuaHost {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_script(&mut self, dir: &str, name: &str, path: &str) {
        self.scripts
            .insert((dir.to_string(), name.to_string()), path.to_string());
    }
}

impl LuaIntfHost for MemoryLuaHost {
    fn find_file(&self, luadirname: &str, name: &str) -> Option<String> {
        self.scripts
            .get(&(luadirname.to_string(), name.to_string()))
            .cloned()
    }

    fn add_modules_path(&self, state: &mut LuaState, filename: &str) -> VlcResult<()> {
        if self.fail_modules_path {
            return Err(VlcError::Generic("failed to set module search path".to_string()));
        }
        if let Some((parent, _)) = filename.rsplit_once(['/', '\\']) {
            state
                .module_search_paths
                .push(format!("{parent}/modules/?.lua"));
        } else {
            state.module_search_paths.push("modules/?.lua".to_string());
        }
        Ok(())
    }

    fn do_file(&self, filename: &str, _state: &LuaState, _dtable: &VlcluaDtable) -> VlcResult<()> {
        if let Ok(mut paths) = self.executed_paths.lock() {
            paths.push(filename.to_string());
        }
        if let Some(err) = self.failing_scripts.get(filename) {
            return Err(VlcError::Generic(err.clone()));
        }
        Ok(())
    }
}

/// Private state of a running Lua interface (`struct intf_sys_t`).
#[derive(Debug)]
pub struct IntfSys {
    pub filename: String,
    pub lua_state: Arc<Mutex<LuaState>>,
    pub thread: Option<JoinHandle<()>>,
    pub dtable: Arc<VlcluaDtable>,
}

/// Pure-Rust representation of VLC's `intf_thread_t` for Lua interface modules.
#[derive(Debug)]
pub struct IntfThread {
    pub vars: HashMap<String, VlcValue>,
    pub cfg: Vec<(String, String)>,
    pub logger_header: Option<String>,
    pub logs: Arc<Mutex<Vec<LogEntry>>>,
    pub sys: Option<IntfSys>,
    pub host: Arc<dyn LuaIntfHost>,
    pub has_main_playlist: bool,
}

impl IntfThread {
    /// Creates an interface object with default VLC Lua configuration variables.
    pub fn new(host: Arc<dyn LuaIntfHost>) -> Self {
        let mut vars = HashMap::new();
        vars.insert("lua".to_string(), VlcValue::Bool(true));
        vars.insert("http-index".to_string(), VlcValue::Bool(false));
        vars.insert(
            "telnet-host".to_string(),
            VlcValue::String("localhost".to_string()),
        );
        vars.insert(
            "telnet-port".to_string(),
            VlcValue::Int(i64::from(TELNETPORT_DEFAULT)),
        );
        Self {
            vars,
            cfg: Vec::new(),
            logger_header: None,
            logs: Arc::new(Mutex::new(Vec::new())),
            sys: None,
            host,
            has_main_playlist: true,
        }
    }

    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    pub fn var_inherit_bool(&self, name: &str) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => false,
        }
    }

    pub fn var_inherit_integer(&self, name: &str) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(i)) => *i,
            Some(VlcValue::Bool(b)) => i64::from(*b),
            _ => 0,
        }
    }

    pub fn var_inherit_string(&self, name: &str) -> Option<String> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.clone()),
            _ => None,
        }
    }

    /// Ports `var_CreateGetNonEmptyString`: returns `None` if unset or empty.
    pub fn var_create_get_non_empty_string(&self, name: &str) -> Option<String> {
        self.var_inherit_string(name).filter(|s| !s.is_empty())
    }

    /// Ports `config_ChainParse(p_intf, prefix, options, p_cfg)`.
    pub fn config_chain_parse(&mut self, prefix: &str, options: &[&str]) {
        let entries = self.cfg.clone();
        for (k, v) in entries {
            if options.contains(&k.as_str()) {
                let full_name = format!("{prefix}{k}");
                self.vars.insert(full_name, VlcValue::String(v));
            }
        }
    }

    pub fn log(&self, level: LogLevel, message: impl Into<String>) {
        if let Ok(mut logs) = self.logs.lock() {
            logs.push(LogEntry {
                level,
                header: self.logger_header.clone(),
                message: message.into(),
            });
        }
    }
}

impl Drop for IntfThread {
    fn drop(&mut self) {
        close_lua_intf(self);
    }
}

/// Returns `true` if Lua scripting is disabled on `intf` (`lua_Disabled`).
pub fn lua_disabled(intf: &IntfThread) -> bool {
    !intf.var_inherit_bool("lua")
}

/// Builds a legacy `http` or `telnet` Lua configuration string (`MakeConfig` in `intf.c`).
pub fn make_config(intf: &IntfThread, name: &str) -> Option<String> {
    if name == "http" {
        let http_src = intf.var_inherit_string("http-src");
        let http_index = intf.var_inherit_bool("http-index");
        let no_index = if http_index { "true" } else { "false" };
        if let Some(src) = http_src {
            let esc = config_string_escape(&src);
            Some(format!("http={{dir='{esc}',no_index={no_index}}}"))
        } else {
            Some(format!("http={{no_index={no_index}}}"))
        }
    } else if name == "telnet" {
        let raw_host = intf.var_inherit_string("telnet-host").unwrap_or_default();
        let host_str = if raw_host == "*console" {
            raw_host
        } else {
            let url = vlc_url_parse(&raw_host);
            let mut port = intf
                .var_inherit_integer("telnet-port")
                .clamp(0, i64::from(u16::MAX)) as u16;
            if url.port != 0 {
                if port == TELNETPORT_DEFAULT {
                    port = url.port;
                } else if url.port != port {
                    intf.log(
                        LogLevel::Warning,
                        format!("ignoring port {} (using {})", url.port, port),
                    );
                }
            }
            let esc_host = url.host.as_deref().map(config_string_escape).unwrap_or_default();
            format!("telnet://{esc_host}:{port}")
        };

        let passwd = intf.var_inherit_string("telnet-password").unwrap_or_default();
        let esc_passwd = config_string_escape(&passwd);
        Some(format!("telnet={{host='{host_str}',password='{esc_passwd}'}}"))
    } else {
        None
    }
}

/// Redacts `password=...` values in a Lua configuration string (`StripPasswords` in `intf.c`).
pub fn strip_passwords(config: &str) -> String {
    const NEEDLE: &str = "password=";
    if !config.contains(NEEDLE) {
        return config.to_string();
    }

    let mut out = String::with_capacity(config.len() + 16);
    let mut rest = config;

    loop {
        let Some(idx) = rest.find(NEEDLE) else {
            out.push_str(rest);
            break;
        };

        let after_key = idx + NEEDLE.len();
        let tail = &rest[after_key..];
        let mut chars = tail.char_indices();
        let first_char = chars.next().map(|(_, c)| c);

        let (delim, val_start_in_rest) = match first_char {
            Some(q @ ('\'' | '"')) => (vec![q], after_key + q.len_utf8()),
            _ => (vec![',', '}'], after_key),
        };

        out.push_str(&rest[..val_start_in_rest]);
        out.push_str("******");

        // Advance past the password value until an unescaped delimiter.
        let search_slice = &rest[val_start_in_rest..];
        let mut found_end = None;
        let bytes = search_slice.as_bytes();
        let mut pos = 0usize;
        while pos < bytes.len() {
            let ch = search_slice[pos..].chars().next().unwrap_or('\0');
            if delim.contains(&ch) {
                // Match C `*(p - 1) == '\\'` check safely across the boundary.
                let prev_byte = if pos > 0 {
                    bytes[pos - 1]
                } else {
                    rest.as_bytes()[val_start_in_rest - 1]
                };
                if prev_byte != b'\\' {
                    found_end = Some(val_start_in_rest + pos);
                    break;
                }
            }
            pos += ch.len_utf8();
        }

        match found_end {
            Some(end_idx) => rest = &rest[end_idx..],
            None => return out, // Unbalanced quotes or brackets, matching C behavior.
        }
    }

    out
}

/// Worker entry point (`Run` in `intf.c`).
pub fn run_lua_script(
    host: &dyn LuaIntfHost,
    filename: &str,
    lua_state: &Arc<Mutex<LuaState>>,
    dtable: &Arc<VlcluaDtable>,
    logs: &Arc<Mutex<Vec<LogEntry>>>,
    header: &Option<String>,
) {
    let state_guard = match lua_state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };

    if let Err(err) = host.do_file(filename, &state_guard, dtable) {
        if let Ok(mut log_vec) = logs.lock() {
            log_vec.push(LogEntry {
                level: LogLevel::Error,
                header: header.clone(),
                message: format!("Error loading script {filename}: {err}"),
            });
        }
    }
}

/// Starts a Lua interface (`Start_LuaIntf` in `intf.c`).
pub fn start_lua_intf(intf: &mut IntfThread, explicit_name: Option<&str>) -> VlcResult<()> {
    if lua_disabled(intf) {
        return Err(VlcError::Generic("lua interface disabled".to_string()));
    }

    let orig_header = intf.logger_header.clone();
    intf.config_chain_parse(LUA_OPTION_PREFIX, INTF_OPTIONS);

    let name = match explicit_name {
        Some(n) => n.to_string(),
        None => intf
            .var_inherit_string("lua-intf")
            .ok_or_else(|| VlcError::Generic("missing lua-intf variable".to_string()))?,
    };

    intf.logger_header = Some(name.clone());

    let Some(filename) = intf.host.find_file("intf", &name) else {
        intf.log(
            LogLevel::Error,
            format!("Couldn't find lua interface script \"{name}\"."),
        );
        intf.logger_header = orig_header;
        return Err(VlcError::NotFound(name));
    };

    intf.log(
        LogLevel::Debug,
        format!("Found lua interface script: {filename}"),
    );

    let mut state = LuaState::new();
    state.this_attached = true;
    state.playlist_attached = intf.has_main_playlist;

    // Register the `vlc` namespace and open all submodules.
    state.register_namespace("vlc");
    let dtable = VlcluaDtable::new();
    for &submod in LUA_CORE_SUBMODULES {
        if submod == "fd" {
            dtable.init();
        }
        state.opened_submodules.push(submod.to_string());
    }
    if cfg!(windows) {
        state.opened_submodules.push(LUA_WIN_SUBMODULE.to_string());
    }
    // Clean up namespace table from stack (`lua_pop(L, 1)`).
    state.pop(1);

    // Helper closure-like cleanup on failure mirrors `error_lua` / `error` labels in C.
    if let Err(err) = intf.host.add_modules_path(&mut state, &filename) {
        intf.log(
            LogLevel::Warning,
            format!("Error while setting the module search path for {filename}"),
        );
        dtable.cleanup();
        state.closed = true;
        intf.logger_header = orig_header;
        return Err(err);
    }

    let mut config_set = false;
    let config_opt = intf
        .var_inherit_string("lua-config")
        .or_else(|| make_config(intf, &name));

    if let Some(cfg_str) = config_opt {
        let buffer = format!("config={{{cfg_str}}}");
        let redacted = strip_passwords(&buffer);
        intf.log(
            LogLevel::Debug,
            format!("Setting config variable: {redacted}"),
        );

        if state.do_config_string(&buffer).is_err() {
            intf.log(
                LogLevel::Error,
                "Error while parsing \"lua-config\".".to_string(),
            );
        }

        if let Some(LuaValue::Table(mut cfg_table)) = state.get_global("config").cloned() {
            if name == "cli" {
                if let Some(rc_val) = cfg_table.get("rc").cloned() {
                    if rc_val.as_table().is_some() {
                        cfg_table.insert("cli".to_string(), rc_val);
                    }
                }
            }
            if let Some(target_cfg) = cfg_table.get(&name).cloned() {
                if target_cfg.as_table().is_some() {
                    state.set_global("config", target_cfg);
                    config_set = true;
                }
            }
        }
    }

    if !config_set {
        state.set_global("config", LuaValue::Table(BTreeMap::new()));
    }

    // Wrapper for legacy telnet config (`wrapped_file`).
    if name == "telnet" {
        let Some(wrapped_file) = intf.host.find_file("intf", "cli") else {
            intf.log(
                LogLevel::Error,
                "Couldn't find lua interface script \"cli\", needed by telnet wrapper"
                    .to_string(),
            );
            dtable.cleanup();
            state.closed = true;
            intf.logger_header = orig_header;
            return Err(VlcError::NotFound("cli".to_string()));
        };
        state.set_global("wrapped_file", LuaValue::String(wrapped_file));
    }

    let lua_state = Arc::new(Mutex::new(state));
    let dtable_arc = Arc::new(dtable);

    let thread_host = Arc::clone(&intf.host);
    let thread_filename = filename.clone();
    let thread_state = Arc::clone(&lua_state);
    let thread_dtable = Arc::clone(&dtable_arc);
    let thread_logs = Arc::clone(&intf.logs);
    let thread_header = intf.logger_header.clone();

    let handle = match thread::Builder::new()
        .name(LUA_INTF_THREAD_NAME.to_string())
        .spawn(move || {
            run_lua_script(
                thread_host.as_ref(),
                &thread_filename,
                &thread_state,
                &thread_dtable,
                &thread_logs,
                &thread_header,
            );
        }) {
        Ok(h) => h,
        Err(err) => {
            dtable_arc.cleanup();
            if let Ok(mut st) = lua_state.lock() {
                st.closed = true;
            }
            intf.logger_header = orig_header;
            return Err(VlcError::Io(err.to_string()));
        }
    };

    intf.sys = Some(IntfSys {
        filename,
        lua_state,
        thread: Some(handle),
        dtable: dtable_arc,
    });

    Ok(())
}

/// Stops and cleans up a running Lua interface (`Close_LuaIntf` in `intf.c`).
pub fn close_lua_intf(intf: &mut IntfThread) {
    let Some(mut sys) = intf.sys.take() else {
        return;
    };

    sys.dtable.interrupt();
    if let Some(handle) = sys.thread.take() {
        let _ = handle.join();
    }
    if let Ok(mut state) = sys.lua_state.lock() {
        state.closed = true;
    }
    sys.dtable.cleanup();
    intf.logger_header = None;
}

/// Generic Lua interface module entry point (`Open_LuaIntf` in `intf.c`).
pub fn open_lua_intf(intf: &mut IntfThread) -> VlcResult<()> {
    start_lua_intf(intf, None)
}

/// Lua HTTP interface entry point (`Open_LuaHTTP` in `intf.c`).
pub fn open_lua_http(intf: &mut IntfThread) -> VlcResult<()> {
    start_lua_intf(intf, Some("http"))
}

/// Lua Telnet interface entry point (`Open_LuaTelnet` in `intf.c`).
pub fn open_lua_telnet(intf: &mut IntfThread) -> VlcResult<()> {
    if intf
        .var_create_get_non_empty_string("telnet-password")
        .is_none()
    {
        intf.log(LogLevel::Error, "password not configured");
        intf.log(
            LogLevel::Info,
            "Please specify the password in the preferences.",
        );
        return Err(VlcError::Generic("password not configured".to_string()));
    }
    start_lua_intf(intf, Some("telnet"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_passwords_redacts_quoted_unquoted_and_escaped() {
        assert_eq!(
            strip_passwords("http={dir='/tmp'}"),
            "http={dir='/tmp'}"
        );
        assert_eq!(
            strip_passwords("telnet={host='localhost',password='s\\'ecret'}"),
            "telnet={host='localhost',password='******'}"
        );
        assert_eq!(
            strip_passwords("a={password=plain123,user=admin},b={password=\"quoted\"}"),
            "a={password=******,user=admin},b={password=\"******\"}"
        );
    }

    #[test]
    fn make_config_http_and_telnet_variants() {
        let host = Arc::new(MemoryLuaHost::new());
        let mut intf = IntfThread::new(host);
        intf.set_var("http-src", VlcValue::String("/var/www/it's".to_string()));
        intf.set_var("http-index", VlcValue::Bool(true));

        let http_cfg = make_config(&intf, "http").expect("http config");
        assert_eq!(http_cfg, "http={dir='/var/www/it\\'s',no_index=true}");

        intf.set_var("telnet-host", VlcValue::String("127.0.0.1:5000".to_string()));
        intf.set_var("telnet-port", VlcValue::Int(i64::from(TELNETPORT_DEFAULT)));
        intf.set_var("telnet-password", VlcValue::String("pa\\ss".to_string()));

        let telnet_cfg = make_config(&intf, "telnet").expect("telnet config");
        assert_eq!(
            telnet_cfg,
            "telnet={host='telnet://127.0.0.1:5000',password='pa\\\\ss'}"
        );
        assert_eq!(make_config(&intf, "cli"), None);
    }

    #[test]
    fn open_lua_telnet_requires_non_empty_password() {
        let mut mem = MemoryLuaHost::new();
        mem.register_script("intf", "telnet", "/usr/lib/vlc/lua/intf/telnet.luac");
        mem.register_script("intf", "cli", "/usr/lib/vlc/lua/intf/cli.luac");
        let host = Arc::new(mem);

        let mut intf = IntfThread::new(Arc::clone(&host) as Arc<dyn LuaIntfHost>);
        let err = open_lua_telnet(&mut intf).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));

        intf.set_var("telnet-password", VlcValue::String("secret".to_string()));
        open_lua_telnet(&mut intf).expect("telnet starts with password");

        {
            let sys = intf.sys.as_ref().expect("sys initialized");
            let state = sys.lua_state.lock().unwrap();
            assert_eq!(
                state.get_global("wrapped_file"),
                Some(&LuaValue::String("/usr/lib/vlc/lua/intf/cli.luac".to_string()))
            );
            let cfg = state.get_global("config").and_then(LuaValue::as_table).unwrap();
            assert_eq!(
                cfg.get("password").and_then(LuaValue::as_str),
                Some("secret")
            );
        }

        close_lua_intf(&mut intf);
        assert!(intf.sys.is_none());
        assert_eq!(
            host.executed_paths.lock().unwrap().as_slice(),
            &["/usr/lib/vlc/lua/intf/telnet.luac"]
        );
    }

    #[test]
    fn open_lua_intf_cli_promotes_rc_config_and_cleans_up() {
        let mut mem = MemoryLuaHost::new();
        mem.register_script("intf", "cli", "/share/vlc/lua/intf/cli.lua");
        let host = Arc::new(mem);

        let mut intf = IntfThread::new(host);
        intf.cfg.push(("intf".to_string(), "cli".to_string()));
        intf.cfg
            .push(("config".to_string(), "rc={host='*console'}".to_string()));

        open_lua_intf(&mut intf).expect("open cli intf");
        {
            let sys = intf.sys.as_ref().unwrap();
            let state = sys.lua_state.lock().unwrap();
            let cfg = state.get_global("config").and_then(LuaValue::as_table).unwrap();
            assert_eq!(cfg.get("host").and_then(LuaValue::as_str), Some("*console"));
        }
        close_lua_intf(&mut intf);
    }
}
