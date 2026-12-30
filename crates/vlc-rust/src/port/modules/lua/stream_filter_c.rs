//! Pure-Rust port of `videolan/vlc` `modules/lua/stream_filter.c` (~321 LOC).
//!
//! Lua playlist stream filter module.
//!
//! Upstream provenance:
//! - Source: `modules/lua/stream_filter.c` in `videolan/vlc`
//! - Copyright (C) 2007-2008 the VideoLAN team
//! - Author: Antoine Cellerier `<dionoea at videolan tod org>`
//! - License: GPL-2.0-or-later (compatible with LGPL-2.1-or-later / GPL-2.0-or-later dual provenance)

use std::collections::BTreeMap;

use crate::prelude::*;

/// Name of the Lua scripts subdirectory probed for playlist stream filters.
pub const LUA_PLAYLIST_DIR: &str = "playlist";

/// Minimum default PTS delay returned by directory stream control helpers (in ticks).
pub const DEFAULT_DIRECTORY_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Log severity level mirroring VLC's `msg_Dbg`, `msg_Warn`, and `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Warn,
    Error,
}

/// Standard Lua helper libraries opened by `probe_luascript`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LuaLibrary {
    Msg,
    Strings,
    Stream,
    Variables,
    Xml,
}

/// Dynamic Lua stack/table value used by playlist `probe()` and `parse()` scripts.
#[derive(Debug, Clone, PartialEq)]
pub enum LuaValue {
    Nil,
    Bool(bool),
    Int(i64),
    Number(f64),
    Str(String),
    Bytes(Vec<u8>),
    Table(Vec<(LuaValue, LuaValue)>),
}

impl LuaValue {
    /// Returns the Lua truthiness of a value (`false` and `nil` are falsy, all else truthy).
    pub fn to_boolean(&self) -> bool {
        !matches!(self, Self::Nil | Self::Bool(false))
    }

    /// Returns `true` if this value is a Lua table.
    pub fn is_table(&self) -> bool {
        matches!(self, Self::Table(_))
    }

    /// Returns the string slice if this value is `LuaValue::Str`.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Looks up a string-keyed field inside a `LuaValue::Table`.
    pub fn get_field(&self, key: &str) -> Option<&LuaValue> {
        let Self::Table(entries) = self else {
            return None;
        };
        entries.iter().find_map(|(k, v)| match k {
            Self::Str(s) if s == key => Some(v),
            _ => None,
        })
    }
}

/// Underlying byte stream interface consumed by `vlclua_demux_*` (`stream_t->s`).
pub trait VlcStream {
    /// Peeks up to `max_bytes` from the current stream position without advancing it.
    fn peek(&mut self, max_bytes: usize) -> VlcResult<&[u8]>;

    /// Reads up to `buf.len()` bytes from the current stream position, advancing it.
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Reads a single line (stripping trailing `\n` / `\r\n`), or `None` at EOF.
    fn read_line(&mut self) -> VlcResult<Option<String>>;
}

/// In-memory [`VlcStream`] implementation for self-contained playlist parsing and testing.
#[derive(Debug, Clone, Default)]
pub struct MemoryStream {
    data: Vec<u8>,
    pos: usize,
}

impl MemoryStream {
    /// Creates a new stream over the given byte buffer.
    pub fn new(data: Vec<u8>) -> Self {
        Self { data, pos: 0 }
    }

    /// Returns the current byte cursor offset.
    pub fn position(&self) -> usize {
        self.pos
    }

    /// Returns the remaining unread byte count.
    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }
}

impl VlcStream for MemoryStream {
    fn peek(&mut self, max_bytes: usize) -> VlcResult<&[u8]> {
        let end = self.pos.saturating_add(max_bytes).min(self.data.len());
        Ok(&self.data[self.pos..end])
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let available = self.data.len().saturating_sub(self.pos);
        let count = buf.len().min(available);
        if count > 0 {
            buf[..count].copy_from_slice(&self.data[self.pos..self.pos + count]);
            self.pos += count;
        }
        Ok(count)
    }

    fn read_line(&mut self) -> VlcResult<Option<String>> {
        if self.pos >= self.data.len() {
            return Ok(None);
        }
        let rest = &self.data[self.pos..];
        let (line_bytes, consumed) = match rest.iter().position(|&b| b == b'\n') {
            Some(idx) => {
                let mut end = idx;
                if end > 0 && rest[end - 1] == b'\r' {
                    end -= 1;
                }
                (&rest[..end], idx + 1)
            }
            None => (rest, rest.len()),
        };
        self.pos += consumed;
        Ok(Some(String::from_utf8_lossy(line_bytes).into_owned()))
    }
}

/// Playlist entry item (`input_item_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputItem {
    pub url: Option<String>,
    pub name: Option<String>,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub options: Vec<String>,
}

impl InputItem {
    /// Creates an empty `InputItem` with `VLC_TICK_INVALID` duration.
    pub fn new() -> Self {
        Self {
            url: None,
            name: None,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            options: Vec::new(),
        }
    }

    /// Mirrors `input_item_GetURL`.
    pub fn get_url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// Mirrors `input_item_SetURL`.
    pub fn set_url(&mut self, url: impl Into<String>) {
        self.url = Some(url.into());
    }
}

impl Default for InputItem {
    fn default() -> Self {
        Self::new()
    }
}

/// Playlist container node (`input_item_node_t`) populated by `ReadDir`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputItemNode {
    pub items: Vec<InputItem>,
}

impl InputItemNode {
    /// Creates an empty node.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `input_item_node_AppendItem`.
    pub fn append_item(&mut self, item: InputItem) {
        self.items.push(item);
    }
}

/// Directory stream control queries handled by `access_vaDirectoryControlHelper`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetPtsDelay,
    IsDirectory,
}

/// Response values returned by `access_vaDirectoryControlHelper`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlValue {
    Bool(bool),
    Tick(VlcTick),
}

/// Mirrors `access_vaDirectoryControlHelper` assigned to `s->pf_control`.
pub fn access_va_directory_control_helper(
    query: StreamControlQuery,
) -> VlcResult<StreamControlValue> {
    match query {
        StreamControlQuery::CanSeek
        | StreamControlQuery::CanFastSeek
        | StreamControlQuery::CanPause
        | StreamControlQuery::CanControlPace => Ok(StreamControlValue::Bool(false)),
        StreamControlQuery::GetPtsDelay => {
            Ok(StreamControlValue::Tick(DEFAULT_DIRECTORY_PTS_DELAY))
        }
        StreamControlQuery::IsDirectory => Ok(StreamControlValue::Bool(true)),
    }
}

/// Registered functions and fields inside the Lua `vlc` namespace.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcNamespace {
    pub peek_registered: bool,
    pub read_registered: bool,
    pub readline_registered: bool,
    pub path: Option<String>,
    pub access: Option<String>,
}

/// Execution context passed to Lua playlist scripts during `probe()` and `parse()`.
pub struct LuaExecutionContext<'a> {
    pub stream: &'a mut dyn VlcStream,
    pub namespace: &'a VlcNamespace,
    pub variables: BTreeMap<String, VlcValue>,
}

impl<'a> LuaExecutionContext<'a> {
    /// Exposes `vlc.peek(n)` if registered in the `vlc` namespace.
    pub fn peek(&mut self, n: i64) -> VlcResult<Option<Vec<u8>>> {
        if !self.namespace.peek_registered {
            return Err(VlcError::Unsupported("vlc.peek is not registered".into()));
        }
        vlclua_demux_peek(self.stream, n)
    }

    /// Exposes `vlc.read(n)` if registered in the `vlc` namespace (only during `parse()`).
    pub fn read(&mut self, n: i64) -> VlcResult<Option<Vec<u8>>> {
        if !self.namespace.read_registered {
            return Err(VlcError::Unsupported("vlc.read is not registered".into()));
        }
        vlclua_demux_read(self.stream, n)
    }

    /// Exposes `vlc.readline()` if registered in the `vlc` namespace (only during `parse()`).
    pub fn readline(&mut self) -> VlcResult<Option<String>> {
        if !self.namespace.readline_registered {
            return Err(VlcError::Unsupported(
                "vlc.readline is not registered".into(),
            ));
        }
        vlclua_demux_readline(self.stream)
    }

    /// Returns `vlc.path` as injected during `probe_luascript`.
    pub fn path(&self) -> Option<&str> {
        self.namespace.path.as_deref()
    }

    /// Returns `vlc.access` as injected during `probe_luascript`.
    pub fn access(&self) -> Option<&str> {
        self.namespace.access.as_deref()
    }
}

/// Trait implemented by compiled/interpretable Lua playlist scripts.
pub trait LuaPlaylistScript {
    /// Script filename (e.g. `"youtube.lua"`).
    fn filename(&self) -> &str;

    /// Whether the script defines a global `probe` function.
    fn has_probe(&self) -> bool {
        true
    }

    /// Whether the script defines a global `parse` function.
    fn has_parse(&self) -> bool {
        true
    }

    /// Executes the script body (`vlclua_dofile`).
    fn load(&mut self) -> VlcResult<()> {
        Ok(())
    }

    /// Invokes Lua global `probe()`.
    fn probe(&mut self, ctx: &mut LuaExecutionContext<'_>) -> VlcResult<LuaValue>;

    /// Invokes Lua global `parse()`.
    fn parse(&mut self, ctx: &mut LuaExecutionContext<'_>) -> VlcResult<LuaValue>;
}

/// Optional batch context passed to `vlclua_scripts_batch_execute`.
#[derive(Debug, Clone, Default)]
pub struct LuaBatchContext {
    pub scope_tag: Option<String>,
}

/// Managed Lua VM state held by `VlcluaPlaylist` (`lua_State *L`).
pub struct LuaState {
    pub script: Box<dyn LuaPlaylistScript>,
    pub libs: Vec<LuaLibrary>,
    pub module_paths: Vec<String>,
    pub namespace: VlcNamespace,
    pub variables: BTreeMap<String, VlcValue>,
    pub closed: bool,
}

impl LuaState {
    /// Mirrors `luaL_newstate()`.
    fn new(script: Box<dyn LuaPlaylistScript>) -> Self {
        Self {
            script,
            libs: Vec::new(),
            module_paths: Vec::new(),
            namespace: VlcNamespace::default(),
            variables: BTreeMap::new(),
            closed: false,
        }
    }

    /// Mirrors `luaL_openlibs` / `luaopen_*`.
    fn open_lib(&mut self, lib: LuaLibrary) {
        if !self.libs.contains(&lib) {
            self.libs.push(lib);
        }
    }

    /// Mirrors `vlclua_add_modules_path`.
    fn add_modules_path(&mut self, filename: &str) -> VlcResult<()> {
        if filename.is_empty() {
            return Err(VlcError::InvalidArg("empty script filename".into()));
        }
        if let Some((dir, _)) = filename.rsplit_once(['/', '\\']) {
            self.module_paths.push(format!("{dir}/modules"));
        } else {
            self.module_paths.push("modules".to_string());
        }
        Ok(())
    }

    /// Mirrors `lua_close(L)`.
    fn close(&mut self) {
        self.closed = true;
    }
}

/// Private state for the Lua playlist stream filter (`struct vlclua_playlist`).
pub struct VlcluaPlaylist {
    pub lua: Option<LuaState>,
    pub filename: Option<String>,
    pub access: Option<String>,
    pub path: Option<String>,
}

impl VlcluaPlaylist {
    /// Allocates an empty `VlcluaPlaylist`.
    pub fn new() -> Self {
        Self {
            lua: None,
            filename: None,
            access: None,
            path: None,
        }
    }
}

impl Default for VlcluaPlaylist {
    fn default() -> Self {
        Self::new()
    }
}

/// Host stream object (`stream_t`) passed to `Import_LuaPlaylist`, `ReadDir`, and `Close_LuaPlaylist`.
pub struct StreamObject<'a> {
    pub psz_url: Option<String>,
    pub inner: &'a mut dyn VlcStream,
    pub lua_enabled: bool,
    pub p_sys: Option<VlcluaPlaylist>,
    pub logs: Vec<(LogLevel, String)>,
}

impl<'a> StreamObject<'a> {
    /// Creates a new stream filter host wrapping an underlying byte stream.
    pub fn new(psz_url: Option<String>, inner: &'a mut dyn VlcStream) -> Self {
        Self {
            psz_url,
            inner,
            lua_enabled: true,
            p_sys: None,
            logs: Vec::new(),
        }
    }
}

fn push_log(logs: &mut Vec<(LogLevel, String)>, level: LogLevel, message: impl Into<String>) {
    logs.push((level, message.into()));
}

/// Mirrors `lua_Disabled(obj)` from `modules/lua/vlc.h`.
pub fn lua_disabled(stream: &StreamObject<'_>) -> bool {
    !stream.lua_enabled
}

/// Backward-compatibility URI splitter from `Import_LuaPlaylist`.
///
/// Lua playlist scripts expect the URI scheme (`access`) and the remainder after
/// `"://"` (`path`) separately. Returns `None` when `url` does not contain `"://"`.
pub fn split_url_access_and_path(url: &str) -> Option<(String, String)> {
    let idx = url.find("://")?;
    let access = url[..idx].to_string();
    let path = url[idx + 3..].to_string();
    Some((access, path))
}

/// Mirrors `vlclua_demux_peek(lua_State *L)`.
///
/// Peeks up to `n` bytes from the underlying stream without consuming them.
/// Returns `Ok(None)` (pushing Lua `nil`) when `n <= 0` or `vlc_stream_Peek` returns 0 bytes.
pub fn vlclua_demux_peek(stream: &mut dyn VlcStream, n: i64) -> VlcResult<Option<Vec<u8>>> {
    if n <= 0 {
        return Ok(None);
    }
    let bytes = stream.peek(n as usize)?;
    if bytes.is_empty() {
        Ok(None)
    } else {
        Ok(Some(bytes.to_vec()))
    }
}

/// Mirrors `vlclua_demux_read(lua_State *L)`.
///
/// Reads up to `n` bytes from the underlying stream.
/// Returns `Ok(None)` (pushing Lua `nil`) when `n <= 0` or EOF is reached.
pub fn vlclua_demux_read(stream: &mut dyn VlcStream, n: i64) -> VlcResult<Option<Vec<u8>>> {
    if n <= 0 {
        return Ok(None);
    }
    let mut buf = vec![0u8; n as usize];
    let read_len = stream.read(&mut buf)?;
    if read_len == 0 {
        Ok(None)
    } else {
        buf.truncate(read_len);
        Ok(Some(buf))
    }
}

/// Mirrors `vlclua_demux_readline(lua_State *L)`.
///
/// Reads the next line from the underlying stream, or `Ok(None)` at EOF.
pub fn vlclua_demux_readline(stream: &mut dyn VlcStream) -> VlcResult<Option<String>> {
    stream.read_line()
}

/// Mirrors `vlclua_read_input_item(VLC_OBJECT(s), L)`.
///
/// Converts a Lua table entry returned by `parse()` into an [`InputItem`].
/// Returns `None` if the entry is not a table or lacks usable fields.
pub fn vlclua_read_input_item(value: &LuaValue) -> Option<InputItem> {
    if !value.is_table() {
        return None;
    }

    let mut item = InputItem::new();

    if let Some(url) = value.get_field("path").and_then(LuaValue::as_str) {
        item.set_url(url);
    } else if let Some(url) = value.get_field("url").and_then(LuaValue::as_str) {
        item.set_url(url);
    }

    if let Some(name) = value
        .get_field("name")
        .or_else(|| value.get_field("title"))
        .and_then(LuaValue::as_str)
    {
        item.name = Some(name.to_string());
    }

    match value.get_field("duration") {
        Some(LuaValue::Int(secs)) if *secs >= 0 => {
            item.duration = vlc_tick_from_sec(*secs);
        }
        Some(LuaValue::Number(secs)) if *secs >= 0.0 && secs.is_finite() => {
            item.duration = (*secs * CLOCK_FREQ as f64) as VlcTick;
        }
        _ => {}
    }

    if let Some(LuaValue::Table(opts)) = value.get_field("options") {
        for (_, opt) in opts {
            if let Some(s) = opt.as_str() {
                item.options.push(s.to_string());
            }
        }
    }

    const META_KEYS: &[&str] = &[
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
        "show",
        "actors",
        "albumartist",
        "discnumber",
    ];
    for &key in META_KEYS {
        if let Some(val) = value.get_field(key).and_then(LuaValue::as_str) {
            item.meta.set(key, val);
        }
    }

    Some(item)
}

/// Mirrors `probe_luascript(vlc_object_t *obj, const char *filename, const luabatch_context_t *ctx)`.
///
/// Initializes a Lua state, opens standard libraries (`msg`, `strings`, `stream`,
/// `variables`, `xml`), registers `vlc.peek`, injects `vlc.path` and `vlc.access`,
/// adds the module search path, loads the script, and calls `probe()`.
/// On success (`probe()` returns truthy), retains the live `LuaState` and `filename` on `s->p_sys`.
pub fn probe_luascript(
    s: &mut StreamObject<'_>,
    mut script: Box<dyn LuaPlaylistScript>,
    _ctx: Option<&LuaBatchContext>,
) -> VlcResult<()> {
    let filename = script.filename().to_string();
    let Some(sys) = s.p_sys.as_mut() else {
        return Err(VlcError::NoObj);
    };

    if let Err(err) = script.load() {
        push_log(
            &mut s.logs,
            LogLevel::Warn,
            format!("error loading script {filename}: {err}"),
        );
        return Err(VlcError::Generic(err.to_string()));
    }

    let mut state = LuaState::new(script);
    state.namespace.peek_registered = true;
    state.open_lib(LuaLibrary::Msg);
    state.open_lib(LuaLibrary::Strings);
    state.open_lib(LuaLibrary::Stream);
    state.open_lib(LuaLibrary::Variables);
    state.open_lib(LuaLibrary::Xml);
    state.namespace.path = sys.path.clone();
    state.namespace.access = sys.access.clone();

    if let Err(err) = state.add_modules_path(&filename) {
        push_log(
            &mut s.logs,
            LogLevel::Warn,
            format!("error setting the module search path for {filename}: {err}"),
        );
        state.close();
        return Err(VlcError::Generic(err.to_string()));
    }

    if !state.script.has_probe() {
        push_log(
            &mut s.logs,
            LogLevel::Warn,
            format!("error running script {filename}: function probe(): not found"),
        );
        state.close();
        return Err(VlcError::Generic("probe() not found".into()));
    }

    let probe_result = {
        let mut exec_ctx = LuaExecutionContext {
            stream: s.inner,
            namespace: &state.namespace,
            variables: state.variables.clone(),
        };
        let res = state.script.probe(&mut exec_ctx);
        state.variables = exec_ctx.variables;
        res
    };

    match probe_result {
        Ok(val) if val.to_boolean() => {
            push_log(
                &mut s.logs,
                LogLevel::Debug,
                format!("Lua playlist script {filename}'s probe() function was successful"),
            );
            sys.filename = Some(filename);
            sys.lua = Some(state);
            Ok(())
        }
        Ok(_) => {
            state.close();
            Err(VlcError::Generic("probe() returned false".into()))
        }
        Err(err) => {
            push_log(
                &mut s.logs,
                LogLevel::Warn,
                format!("error running script {filename}: function probe(): {err}"),
            );
            state.close();
            Err(VlcError::Generic(err.to_string()))
        }
    }
}

/// Mirrors `vlclua_scripts_batch_execute` for `"playlist"` probe callbacks.
///
/// Iterates candidate scripts in order, returning `Ok(())` on the first script whose
/// `probe()` succeeds (stopping further iteration just like upstream VLC).
pub fn vlclua_scripts_batch_execute(
    s: &mut StreamObject<'_>,
    _luadirname: &str,
    scripts: Vec<Box<dyn LuaPlaylistScript>>,
    ctx: Option<&LuaBatchContext>,
) -> VlcResult<()> {
    for script in scripts {
        if probe_luascript(s, script, ctx).is_ok() {
            return Ok(());
        }
    }
    Err(VlcError::Generic(
        "no matching Lua playlist script found".into(),
    ))
}

/// Mirrors `ReadDir(stream_t *s, input_item_node_t *node)`.
///
/// Registers `vlc.read` and `vlc.readline` for the `parse()` call, invokes global `parse()`,
/// validates that the returned value is a Lua table, converts each entry into an [`InputItem`],
/// populates missing item URLs from `s->psz_url`, and appends each item to `node`.
pub fn read_dir(s: &mut StreamObject<'_>, node: &mut InputItemNode) -> VlcResult<()> {
    let sys = s
        .p_sys
        .as_mut()
        .ok_or_else(|| VlcError::InvalidArg("missing vlclua_playlist state".into()))?;
    let filename = sys
        .filename
        .clone()
        .unwrap_or_else(|| "<unknown>".to_string());
    let state = sys
        .lua
        .as_mut()
        .ok_or_else(|| VlcError::InvalidArg("missing Lua state".into()))?;

    // Functions to register for parse() function call only
    state.namespace.read_registered = true;
    state.namespace.readline_registered = true;

    if !state.script.has_parse() {
        push_log(
            &mut s.logs,
            LogLevel::Warn,
            format!("error running script {filename}: function parse(): not found"),
        );
        return Err(VlcError::InvalidArg("parse() not found".into()));
    }

    let parse_res = {
        let mut exec_ctx = LuaExecutionContext {
            stream: s.inner,
            namespace: &state.namespace,
            variables: state.variables.clone(),
        };
        let res = state.script.parse(&mut exec_ctx);
        state.variables = exec_ctx.variables;
        res
    };

    let playlist_val = match parse_res {
        Ok(val) => val,
        Err(err) => {
            push_log(
                &mut s.logs,
                LogLevel::Warn,
                format!("error running script {filename}: function parse(): {err}"),
            );
            return Err(VlcError::InvalidArg(err.to_string()));
        }
    };

    if matches!(playlist_val, LuaValue::Nil) {
        push_log(&mut s.logs, LogLevel::Error, "script went completely foobar");
        return Err(VlcError::InvalidArg(
            "script returned no playlist value".into(),
        ));
    }

    let LuaValue::Table(entries) = playlist_val else {
        push_log(&mut s.logs, LogLevel::Warn, "Playlist should be a table.");
        return Err(VlcError::InvalidArg("Playlist should be a table.".into()));
    };

    for (_, entry) in &entries {
        if let Some(mut item) = vlclua_read_input_item(entry) {
            // Copy the original URL to the meta data, if "URL" is still empty.
            if item.get_url().is_none() {
                if let Some(ref original_url) = s.psz_url {
                    item.set_url(original_url.clone());
                }
            }
            node.append_item(item);
        }
    }

    Ok(())
}

/// Active handle returned by [`import_lua_playlist`] representing an opened Lua playlist filter.
pub struct LuaPlaylistFilter<'a> {
    pub stream: StreamObject<'a>,
}

impl<'a> LuaPlaylistFilter<'a> {
    /// Invokes [`read_dir`] to populate `node` with parsed playlist items.
    pub fn read_dir(&mut self, node: &mut InputItemNode) -> VlcResult<()> {
        read_dir(&mut self.stream, node)
    }

    /// Invokes [`access_va_directory_control_helper`] (`s->pf_control`).
    pub fn control(&self, query: StreamControlQuery) -> VlcResult<StreamControlValue> {
        access_va_directory_control_helper(query)
    }

    /// Invokes [`close_lua_playlist`] and releases the underlying stream.
    pub fn close(mut self) {
        close_lua_playlist(&mut self.stream);
    }
}

/// Mirrors `Import_LuaPlaylist(vlc_object_t *obj)`.
///
/// Checks whether Lua is enabled, splits `s->psz_url` into `(access, path)` for backward
/// compatibility with VLC Lua scripts, and probes all candidate scripts in `"playlist"`.
/// On failure, cleans up `p_sys` before returning the error.
pub fn import_lua_playlist<'a>(
    mut s: StreamObject<'a>,
    scripts: Vec<Box<dyn LuaPlaylistScript>>,
) -> VlcResult<LuaPlaylistFilter<'a>> {
    if lua_disabled(&s) {
        return Err(VlcError::Generic("lua is disabled".into()));
    }

    let mut sys = VlcluaPlaylist::new();
    if let Some(ref url) = s.psz_url {
        if let Some((access, path)) = split_url_access_and_path(url) {
            sys.access = Some(access);
            sys.path = Some(path);
        }
    }

    s.p_sys = Some(sys);

    if let Err(err) = vlclua_scripts_batch_execute(&mut s, LUA_PLAYLIST_DIR, scripts, None) {
        s.p_sys = None;
        return Err(err);
    }

    Ok(LuaPlaylistFilter { stream: s })
}

/// Mirrors `Close_LuaPlaylist(vlc_object_t *obj)`.
///
/// Closes the active Lua state and clears `s->p_sys`.
pub fn close_lua_playlist(s: &mut StreamObject<'_>) {
    if let Some(mut sys) = s.p_sys.take() {
        sys.filename = None;
        if let Some(mut lua) = sys.lua.take() {
            debug_assert!(!lua.closed);
            lua.close();
        }
        sys.access = None;
        sys.path = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockYoutubeScript {
        name: &'static str,
        match_host: &'static str,
        missing_parse: bool,
        return_non_table: bool,
    }

    impl LuaPlaylistScript for MockYoutubeScript {
        fn filename(&self) -> &str {
            self.name
        }

        fn has_parse(&self) -> bool {
            !self.missing_parse
        }

        fn probe(&mut self, ctx: &mut LuaExecutionContext<'_>) -> VlcResult<LuaValue> {
            let access_ok = ctx.access() == Some("https");
            let path_ok = ctx
                .path()
                .is_some_and(|p| p.starts_with(self.match_host));
            let header = ctx.peek(4)?;
            let header_ok = header.as_deref() == Some(b"#EXT");
            Ok(LuaValue::Bool(access_ok && path_ok && header_ok))
        }

        fn parse(&mut self, ctx: &mut LuaExecutionContext<'_>) -> VlcResult<LuaValue> {
            if self.return_non_table {
                return Ok(LuaValue::Str("not a table".into()));
            }
            let mut items = Vec::new();
            let mut idx = 1i64;
            while let Some(line) = ctx.readline()? {
                let trimmed = line.trim();
                if trimmed.is_empty() || trimmed.starts_with('#') {
                    continue;
                }
                let entry = if trimmed == "INHERIT_URL" {
                    LuaValue::Table(vec![
                        (LuaValue::Str("name".into()), LuaValue::Str("Fallback Track".into())),
                        (LuaValue::Str("duration".into()), LuaValue::Int(42)),
                    ])
                } else {
                    LuaValue::Table(vec![
                        (LuaValue::Str("path".into()), LuaValue::Str(trimmed.to_string())),
                        (LuaValue::Str("name".into()), LuaValue::Str(format!("Track {idx}"))),
                        (LuaValue::Str("artist".into()), LuaValue::Str("VLC".into())),
                    ])
                };
                items.push((LuaValue::Int(idx), entry));
                idx += 1;
            }
            Ok(LuaValue::Table(items))
        }
    }

    #[test]
    fn split_url_access_and_path_matches_vlc_hack() {
        assert_eq!(
            split_url_access_and_path("https://example.com/watch?v=1"),
            Some(("https".to_string(), "example.com/watch?v=1".to_string()))
        );
        assert_eq!(split_url_access_and_path("/local/playlist.m3u"), None);
    }

    #[test]
    fn import_probe_read_dir_and_close_end_to_end() {
        let mut mem = MemoryStream::new(
            b"#EXTM3U\nhttps://cdn.example.com/stream.ogg\nINHERIT_URL\n".to_vec(),
        );
        let url = "https://example.com/list.m3u".to_string();
        let stream_obj = StreamObject::new(Some(url.clone()), &mut mem);

        let scripts: Vec<Box<dyn LuaPlaylistScript>> = vec![
            Box::new(MockYoutubeScript {
                name: "other.lua",
                match_host: "other.org",
                missing_parse: false,
                return_non_table: false,
            }),
            Box::new(MockYoutubeScript {
                name: "example.lua",
                match_host: "example.com",
                missing_parse: false,
                return_non_table: false,
            }),
        ];

        let mut filter = import_lua_playlist(stream_obj, scripts).expect("probe should match");
        assert_eq!(
            filter.stream.p_sys.as_ref().and_then(|s| s.filename.as_deref()),
            Some("example.lua")
        );
        assert_eq!(
            filter.control(StreamControlQuery::IsDirectory),
            Ok(StreamControlValue::Bool(true))
        );
        assert_eq!(
            filter.control(StreamControlQuery::CanSeek),
            Ok(StreamControlValue::Bool(false))
        );

        let mut node = InputItemNode::new();
        filter.read_dir(&mut node).expect("parse should succeed");
        assert_eq!(node.items.len(), 2);
        assert_eq!(
            node.items[0].get_url(),
            Some("https://cdn.example.com/stream.ogg")
        );
        assert_eq!(node.items[0].meta.get("artist"), Some("VLC"));
        // Missing path in second item must inherit original stream URL.
        assert_eq!(node.items[1].get_url(), Some(url.as_str()));
        assert_eq!(node.items[1].duration, vlc_tick_from_sec(42));

        filter.close();
    }

    #[test]
    fn lua_disabled_and_non_table_parse_errors() {
        let mut mem = MemoryStream::new(b"#EXTM3U\n".to_vec());
        let mut disabled_stream =
            StreamObject::new(Some("https://example.com/a".into()), &mut mem);
        disabled_stream.lua_enabled = false;
        let err = import_lua_playlist(disabled_stream, Vec::new()).err().unwrap();
        assert!(matches!(err, VlcError::Generic(_)));

        let mut mem2 = MemoryStream::new(b"#EXTM3U\n".to_vec());
        let stream_obj = StreamObject::new(Some("https://example.com/a".into()), &mut mem2);
        let scripts: Vec<Box<dyn LuaPlaylistScript>> = vec![Box::new(MockYoutubeScript {
            name: "bad_parse.lua",
            match_host: "example.com",
            missing_parse: false,
            return_non_table: true,
        })];
        let mut filter = import_lua_playlist(stream_obj, scripts).expect("probe succeeds");
        let mut node = InputItemNode::new();
        let err = filter.read_dir(&mut node).unwrap_err();
        assert_eq!(err, VlcError::InvalidArg("Playlist should be a table.".into()));
        filter.close();
    }

    #[test]
    fn demux_peek_read_and_readline_boundaries() {
        let mut mem = MemoryStream::new(b"line1\r\nline2\nlast".to_vec());
        assert_eq!(vlclua_demux_peek(&mut mem, 0).unwrap(), None);
        assert_eq!(vlclua_demux_peek(&mut mem, -5).unwrap(), None);
        assert_eq!(
            vlclua_demux_peek(&mut mem, 5).unwrap().as_deref(),
            Some(b"line1".as_slice())
        );
        // Peek does not advance position.
        assert_eq!(mem.position(), 0);
        assert_eq!(vlclua_demux_readline(&mut mem).unwrap().as_deref(), Some("line1"));
        assert_eq!(
            vlclua_demux_read(&mut mem, 6).unwrap().as_deref(),
            Some(b"line2\n".as_slice())
        );
        assert_eq!(vlclua_demux_readline(&mut mem).unwrap().as_deref(), Some("last"));
        assert_eq!(vlclua_demux_readline(&mut mem).unwrap(), None);
        assert_eq!(vlclua_demux_read(&mut mem, 4).unwrap(), None);
    }
}
