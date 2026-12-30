//! Pure-Rust port of `videolan/vlc` `modules/lua/libs.h`.
//!
//! Upstream provenance:
//! - Source file: `modules/lua/libs.h` (`VLC Lua wrapper libraries`)
//! - Upstream copyright: Copyright (C) 2008 the VideoLAN team (Antoine Cellerier)
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later);
//!   compatible with VLC core LGPL-2.1-or-later / GPL-2.0-or-later dual provenance.
//!
//! This module provides the pure-Rust library descriptors, Lua state registry,
//! and safe wrapper entry points corresponding to every `luaopen_*` library
//! initializer and helper declared in `modules/lua/libs.h`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::prelude::*;

/// Enumeration of all VLC Lua wrapper libraries declared in `modules/lua/libs.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum LuaLibId {
    Config,
    Dialog,
    Httpd,
    Input,
    Msg,
    Misc,
    Object,
    Osd,
    Playlist,
    SdSd,
    SdIntf,
    Stream,
    Strings,
    Variables,
    Video,
    Vlm,
    Volume,
    Gettext,
    InputItem,
    Xml,
    Equalizer,
    Vlcio,
    Errno,
    Rand,
    Rd,
    Ml,
    Win,
}

impl LuaLibId {
    /// Canonical VLC Lua sub-library / namespace name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Config => "config",
            Self::Dialog => "dialog",
            Self::Httpd => "httpd",
            Self::Input => "input",
            Self::Msg => "msg",
            Self::Misc => "misc",
            Self::Object => "object",
            Self::Osd => "osd",
            Self::Playlist => "playlist",
            Self::SdSd => "sd",
            Self::SdIntf => "sd_intf",
            Self::Stream => "stream",
            Self::Strings => "strings",
            Self::Variables => "var",
            Self::Video => "video",
            Self::Vlm => "vlm",
            Self::Volume => "volume",
            Self::Gettext => "gettext",
            Self::InputItem => "item",
            Self::Xml => "xml",
            Self::Equalizer => "equalizer",
            Self::Vlcio => "vlcio",
            Self::Errno => "errno",
            Self::Rand => "rand",
            Self::Rd => "rd",
            Self::Ml => "ml",
            Self::Win => "win",
        }
    }

    /// Exact C initializer symbol name from `modules/lua/libs.h`.
    pub const fn c_symbol(self) -> &'static str {
        match self {
            Self::Config => "luaopen_config",
            Self::Dialog => "luaopen_dialog",
            Self::Httpd => "luaopen_httpd",
            Self::Input => "luaopen_input",
            Self::Msg => "luaopen_msg",
            Self::Misc => "luaopen_misc",
            Self::Object => "luaopen_object",
            Self::Osd => "luaopen_osd",
            Self::Playlist => "luaopen_playlist",
            Self::SdSd => "luaopen_sd_sd",
            Self::SdIntf => "luaopen_sd_intf",
            Self::Stream => "luaopen_stream",
            Self::Strings => "luaopen_strings",
            Self::Variables => "luaopen_variables",
            Self::Video => "luaopen_video",
            Self::Vlm => "luaopen_vlm",
            Self::Volume => "luaopen_volume",
            Self::Gettext => "luaopen_gettext",
            Self::InputItem => "luaopen_input_item",
            Self::Xml => "luaopen_xml",
            Self::Equalizer => "luaopen_equalizer",
            Self::Vlcio => "luaopen_vlcio",
            Self::Errno => "luaopen_errno",
            Self::Rand => "luaopen_rand",
            Self::Rd => "luaopen_rd",
            Self::Ml => "luaopen_ml",
            Self::Win => "luaopen_win",
        }
    }

    /// Returns `true` for `#ifdef _WIN32`-gated libraries (`luaopen_win`).
    pub const fn is_windows_only(self) -> bool {
        matches!(self, Self::Win)
    }

    /// All standard parameterless libraries in `modules/lua/libs.h` declaration order
    /// (excluding `Dialog` and `InputItem` which take extra host context arguments).
    pub const fn all_standard() -> &'static [Self] {
        &[
            Self::Config,
            Self::Httpd,
            Self::Input,
            Self::Msg,
            Self::Misc,
            Self::Object,
            Self::Osd,
            Self::Playlist,
            Self::SdSd,
            Self::SdIntf,
            Self::Stream,
            Self::Strings,
            Self::Variables,
            Self::Video,
            Self::Vlm,
            Self::Volume,
            Self::Gettext,
            Self::Xml,
            Self::Equalizer,
            Self::Vlcio,
            Self::Errno,
            Self::Rand,
            Self::Rd,
            Self::Ml,
            Self::Win,
        ]
    }
}

impl fmt::Display for LuaLibId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.c_symbol())
    }
}

/// Value representation stored on the pure-Rust `LuaState` stack and namespace tables.
#[derive(Debug, Clone, PartialEq)]
pub enum LuaStackValue {
    Nil,
    Boolean(bool),
    Integer(i64),
    Number(f64),
    String(String),
    Table(BTreeMap<String, LuaStackValue>),
    Vlc(VlcValue),
}

/// Opaque host dialog provider context passed to `luaopen_dialog`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DialogContext {
    pub provider_id: String,
    pub extension_name: String,
}

impl DialogContext {
    pub fn new(provider_id: impl Into<String>, extension_name: impl Into<String>) -> Self {
        Self {
            provider_id: provider_id.into(),
            extension_name: extension_name.into(),
        }
    }
}

/// Safe Rust representation of `vlc_object_t *` passed to `net_ConnectTCP`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcObjectRef {
    pub object_name: String,
    pub object_type: String,
    pub verbose: i32,
}

impl VlcObjectRef {
    pub fn new(object_name: impl Into<String>, object_type: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            object_type: object_type.into(),
            verbose: 0,
        }
    }
}

/// Safe Rust representation of `input_item_t *` for `luaopen_input_item`
/// and `vlclua_input_item_get`.
#[derive(Debug, Clone, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub options: Vec<String>,
    pub es_categories: Vec<EsCategory>,
}

impl Default for InputItem {
    fn default() -> Self {
        Self {
            uri: String::new(),
            name: String::new(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            options: Vec::new(),
            es_categories: Vec::new(),
        }
    }
}

impl InputItem {
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            ..Self::default()
        }
    }
}

/// Parsed URL fields matching VLC `vlc_url_t` / `vlclua_url_parse`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ParsedUrl {
    pub protocol: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub path: Option<String>,
    pub option: Option<String>,
}

impl ParsedUrl {
    /// Convert parsed components into a Lua key/value table matching `vlclua_url_parse`.
    pub fn to_lua_table(&self) -> BTreeMap<String, LuaStackValue> {
        let mut map = BTreeMap::new();
        if let Some(v) = &self.protocol {
            map.insert("protocol".to_string(), LuaStackValue::String(v.clone()));
        }
        if let Some(v) = &self.username {
            map.insert("username".to_string(), LuaStackValue::String(v.clone()));
        }
        if let Some(v) = &self.password {
            map.insert("password".to_string(), LuaStackValue::String(v.clone()));
        }
        if let Some(v) = &self.host {
            map.insert("host".to_string(), LuaStackValue::String(v.clone()));
        }
        if let Some(v) = self.port {
            map.insert("port".to_string(), LuaStackValue::Integer(i64::from(v)));
        }
        if let Some(v) = &self.path {
            map.insert("path".to_string(), LuaStackValue::String(v.clone()));
        }
        if let Some(v) = &self.option {
            map.insert("option".to_string(), LuaStackValue::String(v.clone()));
        }
        map
    }
}

/// Validated TCP connection target produced by `net_ConnectTCP`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TcpConnectRequest {
    pub object_name: String,
    pub host: String,
    pub port: u16,
    pub timeout_ticks: VlcTick,
}

/// Safe pure-Rust Lua VM state tracking opened VLC wrapper libraries,
/// bound host objects, global namespaces, and evaluation stack.
#[derive(Debug, Clone, Default)]
pub struct LuaState {
    opened_libs: BTreeSet<LuaLibId>,
    globals: BTreeMap<String, LuaStackValue>,
    stack: Vec<LuaStackValue>,
    bound_dialog: Option<DialogContext>,
    bound_input_item: Option<InputItem>,
}

impl LuaState {
    /// Create a fresh Lua state with no VLC libraries registered.
    pub fn new() -> Self {
        Self::default()
    }

    /// Check whether a given library has been opened on this `LuaState`.
    pub fn is_open(&self, lib: LuaLibId) -> bool {
        self.opened_libs.contains(&lib)
    }

    /// Return all opened libraries in deterministic declaration order.
    pub fn opened_libraries(&self) -> Vec<LuaLibId> {
        self.opened_libs.iter().copied().collect()
    }

    /// Register a library namespace on this `LuaState`.
    pub fn register_lib(&mut self, lib: LuaLibId) {
        self.opened_libs.insert(lib);
        self.globals
            .entry(lib.name().to_string())
            .or_insert_with(|| LuaStackValue::Table(BTreeMap::new()));
    }

    /// Open all standard libraries appropriate for the target platform.
    pub fn open_all_standard(&mut self, include_windows: bool) {
        for &lib in LuaLibId::all_standard() {
            if lib.is_windows_only() && !include_windows {
                continue;
            }
            self.register_lib(lib);
        }
    }

    /// Push a value onto the Lua stack.
    pub fn push(&mut self, value: LuaStackValue) {
        self.stack.push(value);
    }

    /// Pop the top value from the Lua stack.
    pub fn pop(&mut self) -> Option<LuaStackValue> {
        self.stack.pop()
    }

    /// Inspect the top value on the Lua stack without popping it.
    pub fn top(&self) -> Option<&LuaStackValue> {
        self.stack.last()
    }

    /// Current stack depth.
    pub fn stack_len(&self) -> usize {
        self.stack.len()
    }

    /// Access registered global namespace table.
    pub fn global(&self, name: &str) -> Option<&LuaStackValue> {
        self.globals.get(name)
    }

    /// Return the bound dialog context set by `luaopen_dialog`, if any.
    pub fn bound_dialog(&self) -> Option<&DialogContext> {
        self.bound_dialog.as_ref()
    }

    /// Return the bound input item set by `luaopen_input_item`, if any.
    pub fn bound_input_item(&self) -> Option<&InputItem> {
        self.bound_input_item.as_ref()
    }
}

/// Register the `config` library (`void luaopen_config( lua_State * )`).
pub fn luaopen_config(state: &mut LuaState) {
    state.register_lib(LuaLibId::Config);
}

/// Register the `dialog` library (`void luaopen_dialog( lua_State *, void * )`).
pub fn luaopen_dialog(state: &mut LuaState, context: Option<DialogContext>) {
    state.bound_dialog = context;
    state.register_lib(LuaLibId::Dialog);
}

/// Register the `httpd` library (`void luaopen_httpd( lua_State * )`).
pub fn luaopen_httpd(state: &mut LuaState) {
    state.register_lib(LuaLibId::Httpd);
}

/// Register the `input` library (`void luaopen_input( lua_State * )`).
pub fn luaopen_input(state: &mut LuaState) {
    state.register_lib(LuaLibId::Input);
}

/// Register the `msg` library (`void luaopen_msg( lua_State * )`).
pub fn luaopen_msg(state: &mut LuaState) {
    state.register_lib(LuaLibId::Msg);
}

/// Register the `misc` library (`void luaopen_misc( lua_State * )`).
pub fn luaopen_misc(state: &mut LuaState) {
    state.register_lib(LuaLibId::Misc);
}

/// Register the `object` library (`void luaopen_object( lua_State * )`).
pub fn luaopen_object(state: &mut LuaState) {
    state.register_lib(LuaLibId::Object);
}

/// Register the `osd` library (`void luaopen_osd( lua_State * )`).
pub fn luaopen_osd(state: &mut LuaState) {
    state.register_lib(LuaLibId::Osd);
}

/// Register the `playlist` library (`void luaopen_playlist( lua_State * )`).
pub fn luaopen_playlist(state: &mut LuaState) {
    state.register_lib(LuaLibId::Playlist);
}

/// Register the `sd` service discovery library (`void luaopen_sd_sd( lua_State * )`).
pub fn luaopen_sd_sd(state: &mut LuaState) {
    state.register_lib(LuaLibId::SdSd);
}

/// Register the `sd` interface library (`void luaopen_sd_intf( lua_State * )`).
pub fn luaopen_sd_intf(state: &mut LuaState) {
    state.register_lib(LuaLibId::SdIntf);
}

/// Register the `stream` library (`void luaopen_stream( lua_State * )`).
pub fn luaopen_stream(state: &mut LuaState) {
    state.register_lib(LuaLibId::Stream);
}

/// Register the `strings` library (`void luaopen_strings( lua_State * )`).
pub fn luaopen_strings(state: &mut LuaState) {
    state.register_lib(LuaLibId::Strings);
}

/// Register the `variables` library (`void luaopen_variables( lua_State * )`).
pub fn luaopen_variables(state: &mut LuaState) {
    state.register_lib(LuaLibId::Variables);
}

/// Register the `video` library (`void luaopen_video( lua_State * )`).
pub fn luaopen_video(state: &mut LuaState) {
    state.register_lib(LuaLibId::Video);
}

/// Register the `vlm` library (`void luaopen_vlm( lua_State * )`).
pub fn luaopen_vlm(state: &mut LuaState) {
    state.register_lib(LuaLibId::Vlm);
}

/// Register the `volume` library (`void luaopen_volume( lua_State * )`).
pub fn luaopen_volume(state: &mut LuaState) {
    state.register_lib(LuaLibId::Volume);
}

/// Register the `gettext` library (`void luaopen_gettext( lua_State * )`).
pub fn luaopen_gettext(state: &mut LuaState) {
    state.register_lib(LuaLibId::Gettext);
}

/// Register the `input_item` library (`void luaopen_input_item( lua_State *L, input_item_t *item )`).
pub fn luaopen_input_item(state: &mut LuaState, item: Option<InputItem>) {
    state.bound_input_item = item;
    state.register_lib(LuaLibId::InputItem);
}

/// Register the `xml` library (`void luaopen_xml( lua_State *L )`).
pub fn luaopen_xml(state: &mut LuaState) {
    state.register_lib(LuaLibId::Xml);
}

/// Register the `equalizer` library (`void luaopen_equalizer( lua_State *L )`).
pub fn luaopen_equalizer(state: &mut LuaState) {
    state.register_lib(LuaLibId::Equalizer);
}

/// Register the `vlcio` library (`void luaopen_vlcio( lua_State *L )`).
pub fn luaopen_vlcio(state: &mut LuaState) {
    state.register_lib(LuaLibId::Vlcio);
}

/// Register the `errno` library (`void luaopen_errno( lua_State *L )`).
pub fn luaopen_errno(state: &mut LuaState) {
    state.register_lib(LuaLibId::Errno);
}

/// Register the `rand` library (`void luaopen_rand( lua_State *L )`).
pub fn luaopen_rand(state: &mut LuaState) {
    state.register_lib(LuaLibId::Rand);
}

/// Register the `rd` renderer discovery library (`void luaopen_rd( lua_State *L )`).
pub fn luaopen_rd(state: &mut LuaState) {
    state.register_lib(LuaLibId::Rd);
}

/// Register the `ml` media library (`void luaopen_ml( lua_State *L )`).
pub fn luaopen_ml(state: &mut LuaState) {
    state.register_lib(LuaLibId::Ml);
}

/// Register the Windows-specific `win` library (`#ifdef _WIN32 void luaopen_win( lua_State *L )`).
pub fn luaopen_win(state: &mut LuaState) {
    state.register_lib(LuaLibId::Win);
}

/// Parse a URL string into VLC `vlc_url_t` components (`protocol`, `username`,
/// `password`, `host`, `port`, `path`, `option`).
pub fn parse_vlc_url(raw: &str) -> VlcResult<ParsedUrl> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(VlcError::InvalidArg("empty URL".to_string()));
    }

    let mut parsed = ParsedUrl::default();
    let mut rest = trimmed;

    if let Some(idx) = rest.find("://") {
        let proto = &rest[..idx];
        if proto.is_empty() {
            return Err(VlcError::InvalidArg("missing URL protocol".to_string()));
        }
        parsed.protocol = Some(proto.to_string());
        rest = &rest[idx + 3..];
    }

    if let Some(q_idx) = rest.find('?') {
        let opt = &rest[q_idx + 1..];
        if !opt.is_empty() {
            parsed.option = Some(opt.to_string());
        }
        rest = &rest[..q_idx];
    }

    let (authority, path_part) = if let Some(slash_idx) = rest.find('/') {
        (&rest[..slash_idx], Some(&rest[slash_idx..]))
    } else if parsed.protocol.is_some() {
        (rest, None)
    } else {
        ("", Some(rest))
    };

    if let Some(p) = path_part {
        parsed.path = Some(p.to_string());
    }

    if !authority.is_empty() {
        let host_port = if let Some(at_idx) = authority.rfind('@') {
            let userinfo = &authority[..at_idx];
            if let Some(colon_idx) = userinfo.find(':') {
                let user = &userinfo[..colon_idx];
                let pass = &userinfo[colon_idx + 1..];
                if !user.is_empty() {
                    parsed.username = Some(user.to_string());
                }
                if !pass.is_empty() {
                    parsed.password = Some(pass.to_string());
                }
            } else if !userinfo.is_empty() {
                parsed.username = Some(userinfo.to_string());
            }
            &authority[at_idx + 1..]
        } else {
            authority
        };

        if let Some(stripped) = host_port.strip_prefix('[') {
            if let Some(end_bracket) = stripped.find(']') {
                let host = &stripped[..end_bracket];
                if !host.is_empty() {
                    parsed.host = Some(host.to_string());
                }
                let after = &stripped[end_bracket + 1..];
                if let Some(port_str) = after.strip_prefix(':') {
                    let port = port_str
                        .parse::<u16>()
                        .map_err(|_| VlcError::InvalidArg(format!("invalid port: {port_str}")))?;
                    parsed.port = Some(port);
                }
            } else {
                return Err(VlcError::InvalidArg("unclosed IPv6 host bracket".to_string()));
            }
        } else if let Some(colon_idx) = host_port.rfind(':') {
            let host = &host_port[..colon_idx];
            let port_str = &host_port[colon_idx + 1..];
            if !host.is_empty() {
                parsed.host = Some(host.to_string());
            }
            if !port_str.is_empty() {
                let port = port_str
                    .parse::<u16>()
                    .map_err(|_| VlcError::InvalidArg(format!("invalid port: {port_str}")))?;
                parsed.port = Some(port);
            }
        } else if !host_port.is_empty() {
            parsed.host = Some(host_port.to_string());
        }
    }

    Ok(parsed)
}

/// Port of `int vlclua_url_parse( lua_State *L )`.
///
/// Reads the top string argument from `state`, parses it into VLC URL fields,
/// pushes the resulting Lua table onto `state`, and returns `1` (pushed result count).
pub fn vlclua_url_parse(state: &mut LuaState) -> VlcResult<usize> {
    let raw = match state.pop() {
        Some(LuaStackValue::String(s)) => s,
        Some(_) => {
            return Err(VlcError::InvalidArg(
                "vlclua_url_parse expects a string argument on the Lua stack".to_string(),
            ));
        }
        None => {
            return Err(VlcError::InvalidArg(
                "vlclua_url_parse requires 1 argument on the Lua stack".to_string(),
            ));
        }
    };

    let parsed = parse_vlc_url(&raw)?;
    state.push(LuaStackValue::Table(parsed.to_lua_table()));
    Ok(1)
}

/// Port of `int vlclua_input_item_get( lua_State *L, input_item_t *p_item )`.
///
/// Serializes `item` metadata, URI, name, and duration (in seconds as well as ticks)
/// into a Lua table on `state`, returning `1` (pushed object count).
pub fn vlclua_input_item_get(state: &mut LuaState, item: &InputItem) -> VlcResult<usize> {
    if item.uri.is_empty() && item.name.is_empty() {
        state.push(LuaStackValue::Nil);
        return Ok(1);
    }

    let mut table = BTreeMap::new();
    table.insert("uri".to_string(), LuaStackValue::String(item.uri.clone()));
    table.insert("name".to_string(), LuaStackValue::String(item.name.clone()));
    if item.duration != VLC_TICK_INVALID {
        table.insert(
            "duration".to_string(),
            LuaStackValue::Number(item.duration as f64 / CLOCK_FREQ as f64),
        );
    }

    let mut meta_map = BTreeMap::new();
    for (k, v) in &item.meta.fields {
        meta_map.insert(k.clone(), LuaStackValue::String(v.clone()));
    }
    table.insert("meta".to_string(), LuaStackValue::Table(meta_map));

    state.push(LuaStackValue::Table(table));
    Ok(1)
}

/// Validate and construct a TCP connect descriptor matching
/// `int net_ConnectTCP(vlc_object_t *, const char *, int)`.
pub fn net_connect_tcp(
    obj: &VlcObjectRef,
    host: &str,
    port: i32,
) -> VlcResult<TcpConnectRequest> {
    let host_trimmed = host.trim();
    if host_trimmed.is_empty() {
        return Err(VlcError::InvalidArg("empty TCP host".to_string()));
    }
    if !(1..=65535).contains(&port) {
        return Err(VlcError::InvalidArg(format!("invalid TCP port: {port}")));
    }
    Ok(TcpConnectRequest {
        object_name: obj.object_name.clone(),
        host: host_trimmed.to_string(),
        port: port as u16,
        timeout_ticks: vlc_tick_from_sec(5),
    })
}

/// Exact-cased alias for `int net_ConnectTCP(vlc_object_t *, const char *, int)`.
#[allow(non_snake_case)]
pub fn net_ConnectTCP(
    obj: &VlcObjectRef,
    host: &str,
    port: i32,
) -> VlcResult<TcpConnectRequest> {
    net_connect_tcp(obj, host, port)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_luaopen_registers_all_libraries_and_contexts() {
        let mut state = LuaState::new();
        assert!(state.opened_libraries().is_empty());

        state.open_all_standard(false);
        assert!(state.is_open(LuaLibId::Config));
        assert!(state.is_open(LuaLibId::Strings));
        assert!(!state.is_open(LuaLibId::Win));

        luaopen_win(&mut state);
        assert!(state.is_open(LuaLibId::Win));

        let dlg = DialogContext::new("qt", "subtitles");
        luaopen_dialog(&mut state, Some(dlg.clone()));
        assert!(state.is_open(LuaLibId::Dialog));
        assert_eq!(state.bound_dialog(), Some(&dlg));

        let item = InputItem::new("https://example.org/video.mp4", "Sample");
        luaopen_input_item(&mut state, Some(item.clone()));
        assert!(state.is_open(LuaLibId::InputItem));
        assert_eq!(state.bound_input_item(), Some(&item));
    }

    #[test]
    fn test_vlclua_url_parse_full_and_ipv6() {
        let mut state = LuaState::new();
        state.push(LuaStackValue::String(
            "https://alice:secret@example.com:8443/live/stream.m3u8?token=abc".to_string(),
        ));

        let pushed = vlclua_url_parse(&mut state).expect("url parse should succeed");
        assert_eq!(pushed, 1);
        assert_eq!(state.stack_len(), 1);

        let Some(LuaStackValue::Table(tbl)) = state.pop() else {
            panic!("expected Lua table on stack");
        };
        assert_eq!(
            tbl.get("protocol"),
            Some(&LuaStackValue::String("https".to_string()))
        );
        assert_eq!(
            tbl.get("username"),
            Some(&LuaStackValue::String("alice".to_string()))
        );
        assert_eq!(
            tbl.get("password"),
            Some(&LuaStackValue::String("secret".to_string()))
        );
        assert_eq!(
            tbl.get("host"),
            Some(&LuaStackValue::String("example.com".to_string()))
        );
        assert_eq!(tbl.get("port"), Some(&LuaStackValue::Integer(8443)));
        assert_eq!(
            tbl.get("path"),
            Some(&LuaStackValue::String("/live/stream.m3u8".to_string()))
        );
        assert_eq!(
            tbl.get("option"),
            Some(&LuaStackValue::String("token=abc".to_string()))
        );

        let ipv6 = parse_vlc_url("rtsp://[::1]:554/stream").expect("ipv6 url");
        assert_eq!(ipv6.host.as_deref(), Some("::1"));
        assert_eq!(ipv6.port, Some(554));
        assert_eq!(ipv6.path.as_deref(), Some("/stream"));
    }

    #[test]
    fn test_vlclua_input_item_get_pushes_metadata() {
        let mut state = LuaState::new();
        let mut item = InputItem::new("file:///media/clip.mkv", "Test Clip");
        item.duration = vlc_tick_from_sec(12);
        item.meta.set("title", "Test Clip");
        item.meta.set("artist", "VideoLAN");

        let count = vlclua_input_item_get(&mut state, &item).expect("item get");
        assert_eq!(count, 1);

        let Some(LuaStackValue::Table(tbl)) = state.pop() else {
            panic!("expected item table");
        };
        assert_eq!(
            tbl.get("uri"),
            Some(&LuaStackValue::String("file:///media/clip.mkv".to_string()))
        );
        assert_eq!(tbl.get("duration"), Some(&LuaStackValue::Number(12.0)));

        let empty = InputItem::default();
        assert_eq!(vlclua_input_item_get(&mut state, &empty).unwrap(), 1);
        assert_eq!(state.pop(), Some(LuaStackValue::Nil));
    }

    #[test]
    fn test_net_connect_tcp_validation() {
        let obj = VlcObjectRef::new("lua-http", "interface");
        let req = net_ConnectTCP(&obj, "127.0.0.1", 4212).expect("valid tcp request");
        assert_eq!(req.host, "127.0.0.1");
        assert_eq!(req.port, 4212);
        assert_eq!(req.timeout_ticks, vlc_tick_from_sec(5));

        assert!(net_ConnectTCP(&obj, "", 80).is_err());
        assert!(net_ConnectTCP(&obj, "localhost", 0).is_err());
        assert!(net_ConnectTCP(&obj, "localhost", 70_000).is_err());
    }
}
