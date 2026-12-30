//! Pure-Rust port of `videolan/vlc` `modules/lua/vlc.c` (Generic Lua interface functions).
//!
//! Upstream source: `modules/lua/vlc.c` (~739 LOC)
//! Upstream copyright: (C) 2007-2008 the VideoLAN team
//! Upstream authors: Antoine Cellerier, Pierre d'Herbemont
//! Upstream license: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//! compatible with VLC's `LGPL-2.1-or-later` / `GPL-2.0-or-later` provenance.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::prelude::*;

// ============================================================================
// Module descriptor constants & metadata
// ============================================================================

pub const TELNETPORT_DEFAULT: i64 = 4212;
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;
pub const VLC_PROBE_CONTINUE: i32 = 0;

pub const LUA_TEXT: &str = "Enable Lua plugins";
pub const INTF_TEXT: &str = "Lua interface";
pub const INTF_LONGTEXT: &str = "Lua interface module to load";
pub const CONFIG_TEXT: &str = "Lua interface configuration";
pub const CONFIG_LONGTEXT: &str = "Lua interface configuration string. Format is: '[\"<interface module name>\"] = { <option> = <value>, ...}, ...'.";
pub const PASS_TEXT: &str = "Password";
pub const PASS_LONGTEXT: &str = "A single password restricts access to this interface.";
pub const SRC_TEXT: &str = "Source directory";
pub const INDEX_TEXT: &str = "Directory index";
pub const INDEX_LONGTEXT: &str = "Allow to build directory index";

pub const SOCKS_SERVER_TEXT: &str = "SOCKS server";
pub const SOCKS_SERVER_LONGTEXT: &str =
    "SOCKS proxy server to use. This must be of the form address:port. It will be used for all TCP connections";
pub const SOCKS_USER_TEXT: &str = "SOCKS user name";
pub const SOCKS_USER_LONGTEXT: &str = "User name to be used for connection to the SOCKS proxy.";
pub const SOCKS_PASS_TEXT: &str = "SOCKS password";
pub const SOCKS_PASS_LONGTEXT: &str = "Password to be used for connection to the SOCKS proxy.";

pub const TELNETHOST_TEXT: &str = "Host";
pub const TELNETHOST_LONGTEXT: &str = "This is the host on which the interface will listen. It defaults to all network interfaces (0.0.0.0). If you want this interface to be available only on the local machine, enter \"127.0.0.1\".";
pub const TELNETPORT_TEXT: &str = "Port";
pub const TELNETPORT_LONGTEXT: &str =
    "This is the TCP port on which this interface will listen. It defaults to 4212.";
pub const TELNETPWD_TEXT: &str = "Password";
pub const TELNETPWD_LONGTEXT: &str = "A single password restricts access to this interface.";

/// Supported Lua script / bytecode file extensions in priority order.
pub const LUA_EXTS: &[&str] = &[".luac", ".lua", ".vle"];

/// Option type declared in `vlc_module_begin () ... vlc_module_end ()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LuaConfigOptionKind {
    Bool { default: bool },
    String { default: Option<&'static str>, volatile: bool },
    Password { default: Option<&'static str> },
    Integer { default: i64, min: Option<i64>, max: Option<i64> },
}

/// Static configuration option entry from the Lua module descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LuaConfigOption {
    pub name: &'static str,
    pub section: Option<&'static str>,
    pub text: Option<&'static str>,
    pub longtext: Option<&'static str>,
    pub kind: LuaConfigOptionKind,
}

/// Submodule descriptor entry corresponding to `add_submodule ()` in `vlc.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LuaSubmoduleDescriptor {
    pub shortname: Option<&'static str>,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcuts: &'static [&'static str],
    pub open_callback: &'static str,
    pub close_callback: Option<&'static str>,
    pub options: &'static [LuaConfigOption],
}

/// Complete module descriptor matching `vlc_module_begin () ... vlc_module_end ()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LuaModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcuts: &'static [&'static str],
    pub open_callback: &'static str,
    pub close_callback: &'static str,
    pub options: &'static [LuaConfigOption],
    pub submodules: &'static [LuaSubmoduleDescriptor],
    pub has_sd_probe_submodule: bool,
}

static MAIN_OPTIONS: &[LuaConfigOption] = &[
    LuaConfigOption {
        name: "lua",
        section: None,
        text: Some(LUA_TEXT),
        longtext: None,
        kind: LuaConfigOptionKind::Bool { default: true },
    },
    LuaConfigOption {
        name: "lua-intf",
        section: None,
        text: Some(INTF_TEXT),
        longtext: Some(INTF_LONGTEXT),
        kind: LuaConfigOptionKind::String {
            default: Some("dummy"),
            volatile: false,
        },
    },
    LuaConfigOption {
        name: "lua-config",
        section: None,
        text: Some(CONFIG_TEXT),
        longtext: Some(CONFIG_LONGTEXT),
        kind: LuaConfigOptionKind::String {
            default: Some(""),
            volatile: false,
        },
    },
    LuaConfigOption {
        name: "socks",
        section: Some("Socks proxy"),
        text: Some(SOCKS_SERVER_TEXT),
        longtext: Some(SOCKS_SERVER_LONGTEXT),
        kind: LuaConfigOptionKind::String {
            default: None,
            volatile: false,
        },
    },
    LuaConfigOption {
        name: "socks-user",
        section: Some("Socks proxy"),
        text: Some(SOCKS_USER_TEXT),
        longtext: Some(SOCKS_USER_LONGTEXT),
        kind: LuaConfigOptionKind::String {
            default: None,
            volatile: false,
        },
    },
    LuaConfigOption {
        name: "socks-pwd",
        section: Some("Socks proxy"),
        text: Some(SOCKS_PASS_TEXT),
        longtext: Some(SOCKS_PASS_LONGTEXT),
        kind: LuaConfigOptionKind::Password { default: None },
    },
];

static HTTP_OPTIONS: &[LuaConfigOption] = &[
    LuaConfigOption {
        name: "http-password",
        section: Some("Lua HTTP"),
        text: Some(PASS_TEXT),
        longtext: Some(PASS_LONGTEXT),
        kind: LuaConfigOptionKind::Password { default: None },
    },
    LuaConfigOption {
        name: "http-src",
        section: Some("Lua HTTP"),
        text: Some(SRC_TEXT),
        longtext: None,
        kind: LuaConfigOptionKind::String {
            default: None,
            volatile: false,
        },
    },
    LuaConfigOption {
        name: "http-index",
        section: Some("Lua HTTP"),
        text: Some(INDEX_TEXT),
        longtext: Some(INDEX_LONGTEXT),
        kind: LuaConfigOptionKind::Bool { default: false },
    },
];

static TELNET_OPTIONS: &[LuaConfigOption] = &[
    LuaConfigOption {
        name: "telnet-host",
        section: Some("Lua Telnet"),
        text: Some(TELNETHOST_TEXT),
        longtext: Some(TELNETHOST_LONGTEXT),
        kind: LuaConfigOptionKind::String {
            default: Some("localhost"),
            volatile: false,
        },
    },
    LuaConfigOption {
        name: "telnet-port",
        section: Some("Lua Telnet"),
        text: Some(TELNETPORT_TEXT),
        longtext: Some(TELNETPORT_LONGTEXT),
        kind: LuaConfigOptionKind::Integer {
            default: TELNETPORT_DEFAULT,
            min: Some(1),
            max: Some(65535),
        },
    },
    LuaConfigOption {
        name: "telnet-password",
        section: Some("Lua Telnet"),
        text: Some(TELNETPWD_TEXT),
        longtext: Some(TELNETPWD_LONGTEXT),
        kind: LuaConfigOptionKind::Password { default: None },
    },
];

static SD_OPTIONS: &[LuaConfigOption] = &[LuaConfigOption {
    name: "lua-sd",
    section: None,
    text: None,
    longtext: None,
    kind: LuaConfigOptionKind::String {
        default: Some(""),
        volatile: true,
    },
}];

static SUBMODULES: &[LuaSubmoduleDescriptor] = &[
    LuaSubmoduleDescriptor {
        shortname: None,
        description: "Lua HTTP",
        capability: "interface",
        score: 0,
        shortcuts: &["luahttp", "http"],
        open_callback: "Open_LuaHTTP",
        close_callback: Some("Close_LuaIntf"),
        options: HTTP_OPTIONS,
    },
    LuaSubmoduleDescriptor {
        shortname: None,
        description: "Lua Telnet",
        capability: "interface",
        score: 0,
        shortcuts: &["luatelnet", "telnet"],
        open_callback: "Open_LuaTelnet",
        close_callback: Some("Close_LuaIntf"),
        options: TELNET_OPTIONS,
    },
    LuaSubmoduleDescriptor {
        shortname: Some("Lua Meta Fetcher"),
        description: "Fetch meta data using lua scripts",
        capability: "meta fetcher",
        score: 10,
        shortcuts: &[],
        open_callback: "FetchMeta",
        close_callback: None,
        options: &[],
    },
    LuaSubmoduleDescriptor {
        shortname: Some("Lua Meta Reader"),
        description: "Read meta data using lua scripts",
        capability: "meta reader",
        score: 10,
        shortcuts: &[],
        open_callback: "ReadMeta",
        close_callback: None,
        options: &[],
    },
    LuaSubmoduleDescriptor {
        shortname: Some("Lua Playlist"),
        description: "Lua Playlist Parser Interface",
        capability: "demux",
        score: 5,
        shortcuts: &["luaplaylist"],
        open_callback: "Import_LuaPlaylist",
        close_callback: Some("Close_LuaPlaylist"),
        options: &[],
    },
    LuaSubmoduleDescriptor {
        shortname: Some("Lua Art"),
        description: "Fetch artwork using lua scripts",
        capability: "art finder",
        score: 10,
        shortcuts: &[],
        open_callback: "FindArt",
        close_callback: None,
        options: &[],
    },
    LuaSubmoduleDescriptor {
        shortname: Some("Lua Extension"),
        description: "Lua Extension",
        capability: "extension",
        score: 1,
        shortcuts: &["luaextension"],
        open_callback: "Open_Extension",
        close_callback: Some("Close_Extension"),
        options: &[],
    },
    LuaSubmoduleDescriptor {
        shortname: None,
        description: "Lua SD Module",
        capability: "services_discovery",
        score: 0,
        shortcuts: &["luasd"],
        open_callback: "Open_LuaSD",
        close_callback: Some("Close_LuaSD"),
        options: SD_OPTIONS,
    },
];

/// Returns the static VLC Lua plugin descriptor.
pub const fn lua_module_descriptor() -> LuaModuleDescriptor {
    LuaModuleDescriptor {
        shortname: "Lua",
        description: "Lua interpreter",
        subcategory: "SUBCAT_INTERFACE_MAIN",
        capability: "interface",
        score: 0,
        shortcuts: &["luaintf"],
        open_callback: "Open_LuaIntf",
        close_callback: "Close_LuaIntf",
        options: MAIN_OPTIONS,
        submodules: SUBMODULES,
        has_sd_probe_submodule: true,
    }
}

// ============================================================================
// Core VLC Object / Logging / Metadata / Input Item Abstractions
// ============================================================================

/// Log severity matching `msg_Dbg` / `msg_Warn` / `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcMsgLevel {
    Debug,
    Warn,
    Error,
}

/// Captured diagnostic message from a `VlcObject`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLogEntry {
    pub level: VlcMsgLevel,
    pub message: String,
}

/// Lightweight VLC object context for diagnostics and `"lua"` enable checks.
#[derive(Debug, Clone)]
pub struct VlcObject {
    pub lua_enabled: bool,
    pub logs: Vec<VlcLogEntry>,
}

impl Default for VlcObject {
    fn default() -> Self {
        Self {
            lua_enabled: true,
            logs: Vec::new(),
        }
    }
}

impl VlcObject {
    pub fn new(lua_enabled: bool) -> Self {
        Self {
            lua_enabled,
            logs: Vec::new(),
        }
    }

    pub fn lua_disabled(&self) -> bool {
        !self.lua_enabled
    }

    pub fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(VlcLogEntry {
            level: VlcMsgLevel::Debug,
            message: msg.into(),
        });
    }

    pub fn msg_warn(&mut self, msg: impl Into<String>) {
        self.logs.push(VlcLogEntry {
            level: VlcMsgLevel::Warn,
            message: msg.into(),
        });
    }

    pub fn msg_err(&mut self, msg: impl Into<String>) {
        self.logs.push(VlcLogEntry {
            level: VlcMsgLevel::Error,
            message: msg.into(),
        });
    }
}

/// Metadata priority matching `vlc_meta_priority_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub enum VlcMetaPriority {
    #[default]
    Basic = 0,
    Playlist = 1,
}

/// Standard VLC metadata fields mapped in `vlclua_read_meta_data`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMetaField {
    Title,
    Artist,
    Genre,
    Copyright,
    Album,
    TrackNumber,
    Description,
    Rating,
    Date,
    Setting,
    Url,
    Language,
    NowPlaying,
    Publisher,
    EncodedBy,
    ArtworkUrl,
    TrackId,
    Director,
    Season,
    Episode,
    ShowName,
    Actors,
}

impl VlcMetaField {
    pub const fn key_name(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Artist => "Artist",
            Self::Genre => "Genre",
            Self::Copyright => "Copyright",
            Self::Album => "Album",
            Self::TrackNumber => "TrackNumber",
            Self::Description => "Description",
            Self::Rating => "Rating",
            Self::Date => "Date",
            Self::Setting => "Setting",
            Self::Url => "URL",
            Self::Language => "Language",
            Self::NowPlaying => "NowPlaying",
            Self::Publisher => "Publisher",
            Self::EncodedBy => "EncodedBy",
            Self::ArtworkUrl => "ArtworkURL",
            Self::TrackId => "TrackID",
            Self::Director => "Director",
            Self::Season => "Season",
            Self::Episode => "Episode",
            Self::ShowName => "ShowName",
            Self::Actors => "Actors",
        }
    }
}

/// Mapping table matching `TRY_META` invocations in `vlclua_read_meta_data`.
pub const LUA_META_MAPPINGS: &[(&str, VlcMetaField)] = &[
    ("title", VlcMetaField::Title),
    ("artist", VlcMetaField::Artist),
    ("genre", VlcMetaField::Genre),
    ("copyright", VlcMetaField::Copyright),
    ("album", VlcMetaField::Album),
    ("tracknum", VlcMetaField::TrackNumber),
    ("description", VlcMetaField::Description),
    ("rating", VlcMetaField::Rating),
    ("date", VlcMetaField::Date),
    ("setting", VlcMetaField::Setting),
    ("url", VlcMetaField::Url),
    ("language", VlcMetaField::Language),
    ("nowplaying", VlcMetaField::NowPlaying),
    ("publisher", VlcMetaField::Publisher),
    ("encodedby", VlcMetaField::EncodedBy),
    ("arturl", VlcMetaField::ArtworkUrl),
    ("trackid", VlcMetaField::TrackId),
    ("director", VlcMetaField::Director),
    ("season", VlcMetaField::Season),
    ("episode", VlcMetaField::Episode),
    ("show_name", VlcMetaField::ShowName),
    ("actors", VlcMetaField::Actors),
];

/// Input item type (`ITEM_TYPE_UNKNOWN`, etc.).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ItemType {
    #[default]
    Unknown,
}

/// Input item network locality (`ITEM_NET_UNKNOWN`, etc.).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ItemNetType {
    #[default]
    Unknown,
}

/// Option trust flags (`VLC_INPUT_OPTION_TRUSTED`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum InputOptionFlag {
    Trusted,
    Untrusted,
}

/// Thread-safe inner state of an `InputItem` protected by `lock`.
#[derive(Debug, Clone)]
pub struct InputItemInner {
    pub path: String,
    pub name: Option<String>,
    pub duration: VlcTick,
    pub item_type: ItemType,
    pub net_type: ItemNetType,
    pub options: Vec<(String, InputOptionFlag)>,
    pub meta: VlcMeta,
    pub meta_priorities: BTreeMap<String, VlcMetaPriority>,
    pub extra_meta: BTreeMap<String, (String, VlcMetaPriority)>,
}

/// Pure-Rust representation of VLC `input_item_t`.
#[derive(Debug)]
pub struct InputItem {
    pub lock: Mutex<InputItemInner>,
}

impl InputItem {
    pub fn new_ext(
        path: impl Into<String>,
        name: Option<&str>,
        duration: VlcTick,
        item_type: ItemType,
        net_type: ItemNetType,
    ) -> Self {
        Self {
            lock: Mutex::new(InputItemInner {
                path: path.into(),
                name: name.map(str::to_owned),
                duration,
                item_type,
                net_type,
                options: Vec::new(),
                meta: VlcMeta::new(),
                meta_priorities: BTreeMap::new(),
                extra_meta: BTreeMap::new(),
            }),
        }
    }

    pub fn add_options(&self, opts: &[String], flag: InputOptionFlag) {
        if let Ok(mut guard) = self.lock.lock() {
            for opt in opts {
                guard.options.push((opt.clone(), flag));
            }
        }
    }

    pub fn set_meta_with_priority(
        &self,
        field: VlcMetaField,
        value: &str,
        priority: VlcMetaPriority,
    ) {
        if let Ok(mut guard) = self.lock.lock() {
            Self::set_meta_locked(&mut guard, field, value, priority);
        }
    }

    fn set_meta_locked(
        guard: &mut InputItemInner,
        field: VlcMetaField,
        value: &str,
        priority: VlcMetaPriority,
    ) {
        let key = field.key_name();
        let existing_priority = guard
            .meta_priorities
            .get(key)
            .copied()
            .unwrap_or(VlcMetaPriority::Basic);
        if guard.meta.get(key).is_none() || priority >= existing_priority {
            guard.meta.set(key, value);
            guard.meta_priorities.insert(key.to_owned(), priority);
        }
    }

    pub fn set_extra_meta_with_priority(
        &self,
        key: &str,
        value: &str,
        priority: VlcMetaPriority,
    ) {
        if let Ok(mut guard) = self.lock.lock() {
            Self::set_extra_meta_locked(&mut guard, key, value, priority);
        }
    }

    fn set_extra_meta_locked(
        guard: &mut InputItemInner,
        key: &str,
        value: &str,
        priority: VlcMetaPriority,
    ) {
        let can_overwrite = match guard.extra_meta.get(key) {
            None => true,
            Some((_, existing)) => priority >= *existing,
        };
        if can_overwrite {
            guard
                .extra_meta
                .insert(key.to_owned(), (value.to_owned(), priority));
        }
    }

    pub fn get_title(&self) -> Option<String> {
        self.lock
            .lock()
            .ok()
            .and_then(|g| g.meta.get(VlcMetaField::Title.key_name()).map(str::to_owned))
    }

    pub fn set_title(&self, title: &str) {
        self.set_meta_with_priority(VlcMetaField::Title, title, VlcMetaPriority::Basic);
    }
}

/// Ensures valid UTF-8 text (matching `EnsureUTF8`).
pub fn ensure_utf8(input: &[u8]) -> String {
    String::from_utf8_lossy(input).into_owned()
}

// ============================================================================
// Pure-Rust Lua Stack / Table / Loader State
// ============================================================================

/// Dynamic Lua value supporting stack and table manipulation.
#[derive(Debug, Clone, PartialEq)]
pub enum LuaValue {
    Nil,
    Boolean(bool),
    Number(f64),
    String(String),
    Table(LuaTable),
}

impl LuaValue {
    pub fn is_nil(&self) -> bool {
        matches!(self, Self::Nil)
    }

    pub fn is_boolean(&self) -> bool {
        matches!(self, Self::Boolean(_))
    }

    pub fn is_string(&self) -> bool {
        matches!(self, Self::String(_))
    }

    pub fn is_number(&self) -> bool {
        matches!(self, Self::Number(_))
    }

    pub fn is_table(&self) -> bool {
        matches!(self, Self::Table(_))
    }

    pub fn as_bool(&self) -> bool {
        match self {
            Self::Nil => false,
            Self::Boolean(b) => *b,
            _ => true,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_table(&self) -> Option<&LuaTable> {
        match self {
            Self::Table(t) => Some(t),
            _ => None,
        }
    }

    pub fn as_table_mut(&mut self) -> Option<&mut LuaTable> {
        match self {
            Self::Table(t) => Some(t),
            _ => None,
        }
    }
}

/// Ordered key-value Lua table supporting both array and dictionary keys.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LuaTable {
    entries: Vec<(LuaValue, LuaValue)>,
}

impl LuaTable {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn set(&mut self, key: LuaValue, value: LuaValue) {
        if let Some(pos) = self.entries.iter().position(|(k, _)| *k == key) {
            if value.is_nil() {
                self.entries.remove(pos);
            } else {
                self.entries[pos].1 = value;
            }
        } else if !value.is_nil() {
            self.entries.push((key, value));
        }
    }

    pub fn set_field(&mut self, key: impl Into<String>, value: LuaValue) {
        self.set(LuaValue::String(key.into()), value);
    }

    pub fn push_array_item(&mut self, value: LuaValue) {
        let next_idx = (self.entries.len() + 1) as f64;
        self.entries.push((LuaValue::Number(next_idx), value));
    }

    pub fn get(&self, key: &LuaValue) -> &LuaValue {
        self.entries
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
            .unwrap_or(&LuaValue::Nil)
    }

    pub fn get_field(&self, key: &str) -> &LuaValue {
        self.entries
            .iter()
            .find(|(k, _)| matches!(k, LuaValue::String(s) if s == key))
            .map(|(_, v)| v)
            .unwrap_or(&LuaValue::Nil)
    }

    pub fn entries(&self) -> &[(LuaValue, LuaValue)] {
        &self.entries
    }
}

/// Hook used by `vlclua_dofile` to execute loaded Lua chunks/files.
pub trait LuaChunkExecutor {
    fn execute_chunk(&mut self, state: &mut LuaState, chunk: &[u8], chunk_name: &str) -> VlcResult<()>;
}

/// Default chunk executor recording loaded buffers/files without external C Lua FFI.
#[derive(Debug, Default)]
pub struct RecordingLuaExecutor {
    pub executed_chunks: Vec<(String, Vec<u8>)>,
}

impl LuaChunkExecutor for RecordingLuaExecutor {
    fn execute_chunk(
        &mut self,
        _state: &mut LuaState,
        chunk: &[u8],
        chunk_name: &str,
    ) -> VlcResult<()> {
        if chunk.is_empty() {
            return Err(VlcError::InvalidArg(format!(
                "empty Lua chunk '{chunk_name}'"
            )));
        }
        self.executed_chunks
            .push((chunk_name.to_owned(), chunk.to_vec()));
        Ok(())
    }
}

/// Pure-Rust Lua stack & global environment model.
#[derive(Debug, Clone, Default)]
pub struct LuaState {
    stack: Vec<LuaValue>,
    pub globals: LuaTable,
}

impl LuaState {
    pub fn new() -> Self {
        let mut globals = LuaTable::new();
        let mut package = LuaTable::new();
        package.set_field("path", LuaValue::String(String::new()));
        globals.set_field("package", LuaValue::Table(package));
        Self {
            stack: Vec::new(),
            globals,
        }
    }

    pub fn stack_len(&self) -> usize {
        self.stack.len()
    }

    pub fn push(&mut self, val: LuaValue) {
        self.stack.push(val);
    }

    pub fn pop(&mut self, n: usize) {
        let keep = self.stack.len().saturating_sub(n);
        self.stack.truncate(keep);
    }

    fn resolve_index(&self, idx: isize) -> Option<usize> {
        let len = self.stack.len() as isize;
        if idx > 0 {
            let pos = idx - 1;
            if pos < len { Some(pos as usize) } else { None }
        } else if idx < 0 {
            let pos = len + idx;
            if pos >= 0 { Some(pos as usize) } else { None }
        } else {
            None
        }
    }

    pub fn at(&self, idx: isize) -> &LuaValue {
        self.resolve_index(idx)
            .and_then(|pos| self.stack.get(pos))
            .unwrap_or(&LuaValue::Nil)
    }

    pub fn push_value(&mut self, idx: isize) {
        let val = self.at(idx).clone();
        self.stack.push(val);
    }

    pub fn get_field(&mut self, idx: isize, key: &str) {
        let val = self
            .at(idx)
            .as_table()
            .map(|t| t.get_field(key).clone())
            .unwrap_or(LuaValue::Nil);
        self.stack.push(val);
    }

    pub fn set_field(&mut self, idx: isize, key: &str) {
        let pos = self.resolve_index(idx);
        let Some(val) = self.stack.pop() else {
            return;
        };
        if let Some(pos) = pos {
            if let Some(tbl) = self.stack.get_mut(pos).and_then(LuaValue::as_table_mut) {
                tbl.set_field(key, val);
            }
        }
    }

    pub fn get_global(&mut self, name: &str) {
        let val = self.globals.get_field(name).clone();
        self.stack.push(val);
    }

    pub fn set_global(&mut self, name: &str) {
        if let Some(val) = self.stack.pop() {
            self.globals.set_field(name, val);
        }
    }

    pub fn concat(&mut self, count: usize) {
        let start = self.stack.len().saturating_sub(count);
        let mut out = String::new();
        for item in &self.stack[start..] {
            if let Some(s) = item.as_str() {
                out.push_str(s);
            } else if let Some(n) = item.as_number() {
                out.push_str(&n.to_string());
            }
        }
        self.stack.truncate(start);
        self.stack.push(LuaValue::String(out));
    }

    pub fn package_path(&self) -> Option<&str> {
        self.globals
            .get_field("package")
            .as_table()
            .and_then(|pkg| pkg.get_field("path").as_str())
    }
}

// ============================================================================
// File selection, directory discovery, and batch execution
// ============================================================================

/// Returns `true` if `file` ends with one of `.luac`, `.lua`, or `.vle`.
/// Matches `file_select` in `modules/lua/vlc.c`.
pub fn file_select(file: &str) -> bool {
    LUA_EXTS.iter().any(|ext| file.ends_with(ext))
}

/// Lexicographical filename comparison matching `file_compare` (`strcmp`).
pub fn file_compare(a: &str, b: &str) -> Ordering {
    a.cmp(b)
}

/// Reads the `"trusted"` boolean field from the table at the top of the Lua stack.
/// Matches `file_is_playlist` in `modules/lua/vlc.c`.
pub fn file_is_playlist(state: &mut LuaState) -> bool {
    state.get_field(-1, "trusted");
    let trusted = match state.at(-1) {
        LuaValue::Boolean(b) => *b,
        _ => false,
    };
    state.pop(1);
    trusted
}

/// Base directories used by `vlclua_dir_list`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LuaDirPaths {
    pub user_data_dir: Option<PathBuf>,
    pub pkg_libexec_dir: Option<PathBuf>,
    pub pkg_data_dir: Option<PathBuf>,
}

impl LuaDirPaths {
    pub fn from_env() -> Self {
        let user_data_dir = std::env::var_os("VLC_USERDATA_DIR")
            .or_else(|| std::env::var_os("XDG_DATA_HOME"))
            .or_else(|| std::env::var_os("APPDATA"))
            .map(PathBuf::from);
        let pkg_libexec_dir = std::env::var_os("VLC_LIBEXEC_DIR").map(PathBuf::from);
        let pkg_data_dir = std::env::var_os("VLC_DATA_DIR").map(PathBuf::from);
        Self {
            user_data_dir,
            pkg_libexec_dir,
            pkg_data_dir,
        }
    }
}

fn append_lua_subdir_with_sep(
    list: &mut Vec<PathBuf>,
    base: Option<&Path>,
    luadirname: &str,
    sep: char,
) {
    if let Some(basedir) = base {
        let base_str = basedir.to_string_lossy();
        let trimmed = base_str.trim_end_matches(sep);
        list.push(PathBuf::from(format!(
            "{trimmed}{sep}lua{sep}{luadirname}"
        )));
    }
}

/// Builds the ordered list of Lua script directories for `luadirname`.
/// Matches `vlclua_dir_list` in `modules/lua/vlc.c`.
pub fn vlclua_dir_list(luadirname: &str, paths: &LuaDirPaths) -> Vec<PathBuf> {
    vlclua_dir_list_with_sep(luadirname, paths, std::path::MAIN_SEPARATOR)
}

/// Separator-parameterized variant of `vlclua_dir_list`.
pub fn vlclua_dir_list_with_sep(
    luadirname: &str,
    paths: &LuaDirPaths,
    sep: char,
) -> Vec<PathBuf> {
    let mut list = Vec::with_capacity(3);

    // Lua scripts in user-specific data directory
    append_lua_subdir_with_sep(&mut list, paths.user_data_dir.as_deref(), luadirname, sep);

    let libdir = paths.pkg_libexec_dir.as_deref();
    let datadir = paths.pkg_data_dir.as_deref();
    let both = matches!((libdir, datadir), (Some(l), Some(d)) if l != d);

    // Tokenized Lua scripts in architecture-specific data directory
    if libdir.is_some() {
        append_lua_subdir_with_sep(&mut list, libdir, luadirname, sep);
    }

    // Source Lua scripts in architecture-independent data directory
    if both || libdir.is_none() {
        append_lua_subdir_with_sep(&mut list, datadir, luadirname, sep);
    }

    list
}

/// Context passed into `vlclua_scripts_batch_execute` callbacks (`luabatch_context_t`).
#[derive(Debug, Clone)]
pub struct LuaBatchContext<'a> {
    pub item: Option<&'a InputItem>,
    pub scope: u32,
}

/// Scans `dir` for files matching `file_select`, sorted lexicographically by `file_compare`.
fn scan_lua_dir(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| file_select(name))
        .collect();
    files.sort_by(|a, b| file_compare(a, b));
    files
}

/// Executes `func` on all Lua scripts in `luadirname`, stopping on first `Ok(())`.
/// Matches `vlclua_scripts_batch_execute` in `modules/lua/vlc.c`.
pub fn vlclua_scripts_batch_execute<F>(
    obj: &mut VlcObject,
    luadirname: &str,
    paths: &LuaDirPaths,
    mut func: F,
) -> VlcResult<()>
where
    F: FnMut(&mut VlcObject, &Path) -> VlcResult<()>,
{
    let dir_list = vlclua_dir_list(luadirname, paths);
    let mut last_err = VlcError::Generic("no matching Lua script succeeded".to_owned());

    for dir in &dir_list {
        obj.msg_dbg(format!("Trying Lua scripts in {}", dir.display()));
        let filelist = scan_lua_dir(dir);
        if filelist.is_empty() {
            continue;
        }
        for file in filelist {
            let full_path = dir.join(&file);
            obj.msg_dbg(format!(
                "Trying Lua playlist script {}",
                full_path.display()
            ));
            match func(obj, &full_path) {
                Ok(()) => return Ok(()),
                Err(err) => last_err = err,
            }
        }
    }

    Err(last_err)
}

/// Searches `vlclua_dir_list` for `<name><ext>` (`ext` in `LUA_EXTS`) returning the first regular file.
/// Matches `vlclua_find_file` in `modules/lua/vlc.c`.
pub fn vlclua_find_file(
    luadirname: &str,
    name: &str,
    paths: &LuaDirPaths,
) -> Option<PathBuf> {
    let dir_list = vlclua_dir_list(luadirname, paths);
    for dir in &dir_list {
        for ext in LUA_EXTS {
            let candidate = dir.join(format!("{name}{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

// ============================================================================
// Metadata & Playlist Input Item Readers
// ============================================================================

/// Reads standard metadata fields from the Lua table on top of the stack into `input`.
/// Matches `vlclua_read_meta_data` in `modules/lua/vlc.c`.
pub fn vlclua_read_meta_data(
    obj: &mut VlcObject,
    state: &mut LuaState,
    input: &InputItem,
) {
    let priority = if file_is_playlist(state) {
        VlcMetaPriority::Playlist
    } else {
        VlcMetaPriority::Basic
    };

    let mut collected: Vec<(VlcMetaField, String)> = Vec::new();
    for &(lua_key, field) in LUA_META_MAPPINGS {
        state.get_field(-1, lua_key);
        if let Some(raw) = state.at(-1).as_str() {
            if !raw.is_empty() {
                let sanitized = ensure_utf8(raw.as_bytes());
                obj.msg_dbg(format!("{}: {sanitized}", field.key_name()));
                collected.push((field, sanitized));
            }
        }
        state.pop(1);
    }

    if let Ok(mut guard) = input.lock.lock() {
        for (field, value) in collected {
            InputItem::set_meta_locked(&mut guard, field, &value, priority);
        }
    }
}

/// Reads custom `"meta"` table entries from the Lua table on top of the stack into `input`.
/// Matches `vlclua_read_custom_meta_data` in `modules/lua/vlc.c`.
pub fn vlclua_read_custom_meta_data(
    obj: &mut VlcObject,
    state: &mut LuaState,
    input: &InputItem,
) {
    let priority = if file_is_playlist(state) {
        VlcMetaPriority::Playlist
    } else {
        VlcMetaPriority::Basic
    };

    state.get_field(-1, "meta");
    let mut extras: Vec<(String, String)> = Vec::new();
    let mut non_string_errors = 0usize;

    if let Some(meta_table) = state.at(-1).as_table() {
        for (k, v) in meta_table.entries() {
            match (k.as_str(), v.as_str()) {
                (Some(key), Some(val)) => {
                    extras.push((key.to_owned(), val.to_owned()));
                }
                _ => {
                    non_string_errors += 1;
                }
            }
        }
    }
    state.pop(1);

    for _ in 0..non_string_errors {
        obj.msg_err("'meta' keys and values must be strings");
    }

    if let Ok(mut guard) = input.lock.lock() {
        for (key, val) in extras {
            InputItem::set_extra_meta_locked(&mut guard, &key, &val, priority);
        }
    }
}

/// Reads `"options"` array/table from the Lua table on top of the stack.
/// Matches `vlclua_read_options` in `modules/lua/vlc.c`.
pub fn vlclua_read_options(
    obj: &mut VlcObject,
    state: &mut LuaState,
    options: &mut Vec<String>,
) {
    state.get_field(-1, "options");
    let mut extracted = Vec::new();
    let mut warnings = 0usize;

    if let Some(opt_table) = state.at(-1).as_table() {
        for (_, v) in opt_table.entries() {
            if let Some(opt) = v.as_str() {
                extracted.push(opt.to_owned());
            } else {
                warnings += 1;
            }
        }
    }
    state.pop(1);

    for opt in &extracted {
        obj.msg_dbg(format!("Option: {opt}"));
    }
    for _ in 0..warnings {
        obj.msg_warn("Option should be a string");
    }
    options.extend(extracted);
}

/// Converts Lua duration in seconds (`f64`) to `VlcTick`, mirroring `vlc_tick_from_sec(double)`.
fn vlc_tick_from_sec_f64(secs: f64) -> VlcTick {
    if !secs.is_finite() {
        return INPUT_DURATION_INDEFINITE;
    }
    (secs * CLOCK_FREQ as f64).round() as VlcTick
}

/// Parses a playlist item Lua table on top of `state`'s stack into an `InputItem`.
/// Matches `vlclua_read_input_item` in `modules/lua/vlc.c`.
pub fn vlclua_read_input_item(
    obj: &mut VlcObject,
    state: &mut LuaState,
) -> Option<InputItem> {
    if !state.at(-1).is_table() {
        obj.msg_warn("Playlist item should be a table");
        return None;
    }

    state.get_field(-1, "path");
    let Some(path) = state.at(-1).as_str().map(str::to_owned) else {
        state.pop(1);
        obj.msg_warn("Playlist item's path should be a string");
        return None;
    };
    obj.msg_dbg(format!("Path: {path}"));

    state.get_field(-2, "name");
    let name = if let Some(n) = state.at(-1).as_str() {
        obj.msg_dbg(format!("Name: {n}"));
        Some(n.to_owned())
    } else {
        if !state.at(-1).is_nil() {
            obj.msg_warn("Playlist item name should be a string");
        }
        None
    };

    let mut duration = INPUT_DURATION_INDEFINITE;
    state.get_field(-3, "duration");
    if let Some(secs) = state.at(-1).as_number() {
        duration = vlc_tick_from_sec_f64(secs);
    } else if !state.at(-1).is_nil() {
        obj.msg_warn("Playlist item duration should be a number (seconds)");
    }
    state.pop(1);

    let mut optv = Vec::new();
    state.push_value(-3);
    vlclua_read_options(obj, state, &mut optv);
    state.pop(1); // pop pushed item copy

    let item = InputItem::new_ext(
        path,
        name.as_deref(),
        duration,
        ItemType::Unknown,
        ItemNetType::Unknown,
    );
    item.add_options(&optv, InputOptionFlag::Trusted);

    // Pop "name" and "path" leaving the item table on top of the stack
    state.pop(2);

    vlclua_read_meta_data(obj, state, &item);

    if item.get_title().is_none() {
        if let Some(ref item_name) = name {
            item.set_title(item_name);
        }
    }

    vlclua_read_custom_meta_data(obj, state, &item);

    Some(item)
}

// ============================================================================
// Services Discovery Probe
// ============================================================================

/// Discovers unique Lua SD script names across `sd` directories and invokes `probe_fn`.
/// Matches `vlc_sd_probe_Open` in `modules/lua/vlc.c`.
pub fn vlc_sd_probe_open<F>(
    obj: &mut VlcObject,
    paths: &LuaDirPaths,
    mut probe_fn: F,
) -> VlcResult<i32>
where
    F: FnMut(&mut VlcObject, &str) -> i32,
{
    if obj.lua_disabled() {
        return Err(VlcError::Generic("Lua plugins disabled".to_owned()));
    }

    let dir_list = vlclua_dir_list("sd", paths);
    let mut seen = HashSet::new();
    let mut names = Vec::new();

    for dir in &dir_list {
        let filelist = scan_lua_dir(dir);
        for file in filelist {
            let base = match file.find('.') {
                Some(idx) => &file[..idx],
                None => file.as_str(),
            };
            if seen.insert(base.to_owned()) {
                names.push(base.to_owned());
            }
        }
    }

    let mut ret = VLC_PROBE_CONTINUE;
    for name in &names {
        ret = probe_fn(obj, name);
        if ret != VLC_PROBE_CONTINUE {
            break;
        }
    }

    Ok(ret)
}

// ============================================================================
// Module Search Path Injection
// ============================================================================

fn append_modules_path_inner(buf: &mut String, path: &str, sep: char) {
    for ext in LUA_EXTS {
        buf.push_str(path);
        buf.push(sep);
        buf.push_str("modules");
        buf.push(sep);
        buf.push('?');
        buf.push_str(ext);
        buf.push(';');
    }
}

/// Splits `path` at the last separator `sep` into `(parent, tail)`.
fn rsplit_once_sep(path: &str, sep: char) -> Option<(&str, &str)> {
    path.rsplit_once(sep)
}

/// Prepends VLC's Lua module search paths to `package.path` in `state`.
/// Matches `vlclua_add_modules_path` in `modules/lua/vlc.c`.
pub fn vlclua_add_modules_path(
    state: &mut LuaState,
    filename: &str,
    paths: &LuaDirPaths,
) -> VlcResult<()> {
    vlclua_add_modules_path_with_sep(state, filename, paths, std::path::MAIN_SEPARATOR)
}

/// Separator-parameterized implementation of `vlclua_add_modules_path`.
pub fn vlclua_add_modules_path_with_sep(
    state: &mut LuaState,
    filename: &str,
    paths: &LuaDirPaths,
    sep: char,
) -> VlcResult<()> {
    let (file_dir, _) = rsplit_once_sep(filename, sep)
        .ok_or_else(|| VlcError::InvalidArg("filename has no directory separator".to_owned()))?;
    let (parent_dir, luadirname) = rsplit_once_sep(file_dir, sep)
        .ok_or_else(|| VlcError::InvalidArg("directory has no parent separator".to_owned()))?;

    let mut prefix = String::new();
    append_modules_path_inner(&mut prefix, parent_dir, sep);
    append_modules_path_inner(&mut prefix, file_dir, sep);

    let dir_list = vlclua_dir_list_with_sep(luadirname, paths, sep);
    let file_dir_path = Path::new(file_dir);
    let start_idx = dir_list
        .iter()
        .position(|d| d.as_path() == file_dir_path)
        .unwrap_or(dir_list.len());

    for dir in &dir_list[start_idx..] {
        let dir_str = dir.to_string_lossy();
        let (dir_parent, _) = rsplit_once_sep(&dir_str, sep).ok_or_else(|| {
            VlcError::InvalidArg("directory list entry missing separator".to_owned())
        })?;
        append_modules_path_inner(&mut prefix, dir_parent, sep);
        append_modules_path_inner(&mut prefix, &dir_str, sep);
    }

    state.get_global("package");
    if !state.at(-1).is_table() {
        state.pop(1);
        state.push(LuaValue::Table(LuaTable::new()));
    }
    state.push(LuaValue::String(prefix));
    state.get_field(-2, "path");
    state.concat(2);
    state.set_field(-2, "path");
    state.set_global("package");

    Ok(())
}

// ============================================================================
// Stream-aware `vlclua_dofile`
// ============================================================================

/// Abstraction for `vlc_stream_NewURL` / `stream_Size` / `vlc_stream_Read`.
pub trait VlcStreamOpener {
    fn open_url(&mut self, obj: &mut VlcObject, url: &str) -> VlcResult<Box<dyn VlcStreamReader>>;
}

/// Stream handle abstraction with known size (`stream_Size`) and `Read`.
pub trait VlcStreamReader: Read {
    fn size(&self) -> Option<usize>;
}

/// In-memory / local stream opener for tests and local files.
#[derive(Debug, Default)]
pub struct MemoryStreamOpener {
    entries: BTreeMap<String, Vec<u8>>,
}

impl MemoryStreamOpener {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, url: impl Into<String>, data: Vec<u8>) {
        self.entries.insert(url.into(), data);
    }
}

struct MemoryStream {
    data: Vec<u8>,
    pos: usize,
}

impl Read for MemoryStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let remaining = self.data.len().saturating_sub(self.pos);
        let n = remaining.min(buf.len());
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

impl VlcStreamReader for MemoryStream {
    fn size(&self) -> Option<usize> {
        Some(self.data.len())
    }
}

impl VlcStreamOpener for MemoryStreamOpener {
    fn open_url(
        &mut self,
        _obj: &mut VlcObject,
        url: &str,
    ) -> VlcResult<Box<dyn VlcStreamReader>> {
        let data = self
            .entries
            .get(url)
            .cloned()
            .ok_or_else(|| VlcError::NotFound(url.to_owned()))?;
        Ok(Box::new(MemoryStream { data, pos: 0 }))
    }
}

fn starts_with_ascii_case_insensitive(s: &str, prefix: &str) -> bool {
    s.get(..prefix.len())
        .map(|head| head.eq_ignore_ascii_case(prefix))
        .unwrap_or(false)
}

/// Loads and executes a local Lua script or a VLC stream URL (`vlclua_dofile`).
/// Matches `vlclua_dofile` in `modules/lua/vlc.c`.
pub fn vlclua_dofile(
    obj: &mut VlcObject,
    state: &mut LuaState,
    curi: &str,
    streams: &mut dyn VlcStreamOpener,
    executor: &mut dyn LuaChunkExecutor,
) -> VlcResult<()> {
    if !curi.contains("://") {
        let bytes = fs::read(curi).map_err(|e| VlcError::Io(format!("{curi}: {e}")))?;
        return executor.execute_chunk(state, &bytes, curi);
    }

    if starts_with_ascii_case_insensitive(curi, "file://") {
        let local_path = &curi[7..];
        let bytes =
            fs::read(local_path).map_err(|e| VlcError::Io(format!("{local_path}: {e}")))?;
        return executor.execute_chunk(state, &bytes, local_path);
    }

    let mut stream = streams.open_url(obj, curi)?;
    let expected_size = stream
        .size()
        .filter(|&sz| sz > 0)
        .ok_or_else(|| VlcError::Generic(format!("stream has no positive size: {curi}")))?;

    let mut buffer = vec![0u8; expected_size];
    let mut total_read = 0usize;
    while total_read < expected_size {
        let n = stream
            .read(&mut buffer[total_read..])
            .map_err(|e| VlcError::Io(format!("{curi}: {e}")))?;
        if n == 0 {
            break;
        }
        total_read += n;
    }

    if total_read != expected_size {
        return Err(VlcError::Io(format!(
            "short read from {curi}: expected {expected_size}, got {total_read}"
        )));
    }

    executor.execute_chunk(state, &buffer, curi)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_file_select_and_dir_list_dedup() {
        assert!(file_select("youtube.lua"));
        assert!(file_select("soundcloud.luac"));
        assert!(file_select("custom.vle"));
        assert!(!file_select("readme.txt"));
        assert!(!file_select("lua"));

        let same_sys = LuaDirPaths {
            user_data_dir: Some(PathBuf::from("/home/user/.local/share/vlc")),
            pkg_libexec_dir: Some(PathBuf::from("/usr/share/vlc")),
            pkg_data_dir: Some(PathBuf::from("/usr/share/vlc")),
        };
        let dirs = vlclua_dir_list_with_sep("playlist", &same_sys, '/');
        assert_eq!(dirs.len(), 2);
        assert_eq!(dirs[0], PathBuf::from("/home/user/.local/share/vlc/lua/playlist"));
        assert_eq!(dirs[1], PathBuf::from("/usr/share/vlc/lua/playlist"));

        let diff_sys = LuaDirPaths {
            user_data_dir: None,
            pkg_libexec_dir: Some(PathBuf::from("/usr/lib/vlc")),
            pkg_data_dir: Some(PathBuf::from("/usr/share/vlc")),
        };
        let dirs2 = vlclua_dir_list_with_sep("sd", &diff_sys, '/');
        assert_eq!(dirs2.len(), 2);
        assert_eq!(dirs2[0], PathBuf::from("/usr/lib/vlc/lua/sd"));
        assert_eq!(dirs2[1], PathBuf::from("/usr/share/vlc/lua/sd"));
    }

    #[test]
    fn test_read_input_item_meta_options_and_priority() {
        let mut obj = VlcObject::default();
        let mut state = LuaState::new();

        let mut options = LuaTable::new();
        options.push_array_item(LuaValue::String(":http-referrer=https://example.com".to_owned()));
        options.push_array_item(LuaValue::Number(42.0)); // triggers warning

        let mut custom_meta = LuaTable::new();
        custom_meta.set_field("channel_id", LuaValue::String("UC123".to_owned()));
        custom_meta.set_field("bad_val", LuaValue::Number(1.0)); // triggers error

        let mut item_tbl = LuaTable::new();
        item_tbl.set_field("path", LuaValue::String("https://example.com/video.mp4".to_owned()));
        item_tbl.set_field("name", LuaValue::String("Fallback Name".to_owned()));
        item_tbl.set_field("duration", LuaValue::Number(12.5));
        item_tbl.set_field("trusted", LuaValue::Boolean(true));
        item_tbl.set_field("artist", LuaValue::String("VideoLAN".to_owned()));
        item_tbl.set_field("options", LuaValue::Table(options));
        item_tbl.set_field("meta", LuaValue::Table(custom_meta));

        state.push(LuaValue::Table(item_tbl));

        let item = vlclua_read_input_item(&mut obj, &mut state).expect("valid input item");
        assert_eq!(state.stack_len(), 1); // original item table preserved on stack

        let guard = item.lock.lock().unwrap();
        assert_eq!(guard.path, "https://example.com/video.mp4");
        assert_eq!(guard.name.as_deref(), Some("Fallback Name"));
        assert_eq!(guard.duration, 12_500_000);
        assert_eq!(
            guard.options,
            vec![(
                ":http-referrer=https://example.com".to_owned(),
                InputOptionFlag::Trusted
            )]
        );
        assert_eq!(guard.meta.get("Artist"), Some("VideoLAN"));
        assert_eq!(guard.meta.get("Title"), Some("Fallback Name"));
        assert_eq!(
            guard.meta_priorities.get("Artist"),
            Some(&VlcMetaPriority::Playlist)
        );
        assert_eq!(
            guard.extra_meta.get("channel_id"),
            Some(&("UC123".to_owned(), VlcMetaPriority::Playlist))
        );
        assert!(obj.logs.iter().any(|l| l.level == VlcMsgLevel::Warn));
        assert!(obj.logs.iter().any(|l| l.level == VlcMsgLevel::Error));
    }

    #[test]
    fn test_add_modules_path_and_dofile_stream() {
        let mut state = LuaState::new();
        let paths = LuaDirPaths {
            user_data_dir: Some(PathBuf::from("/home/u/.local/share/vlc")),
            pkg_libexec_dir: None,
            pkg_data_dir: Some(PathBuf::from("/usr/share/vlc")),
        };

        vlclua_add_modules_path_with_sep(
            &mut state,
            "/home/u/.local/share/vlc/lua/playlist/test.lua",
            &paths,
            '/',
        )
        .expect("modules path succeeds");

        let pkg_path = state.package_path().expect("package.path set");
        assert!(pkg_path.contains("/home/u/.local/share/vlc/lua/modules/?.luac;"));
        assert!(pkg_path.contains("/home/u/.local/share/vlc/lua/playlist/modules/?.lua;"));
        assert!(pkg_path.contains("/usr/share/vlc/lua/playlist/modules/?.vle;"));

        let mut obj = VlcObject::default();
        let mut streams = MemoryStreamOpener::new();
        streams.insert("zip://pkg.zip!/init.lua", b"return 42".to_vec());
        let mut exec = RecordingLuaExecutor::default();

        vlclua_dofile(
            &mut obj,
            &mut state,
            "zip://pkg.zip!/init.lua",
            &mut streams,
            &mut exec,
        )
        .expect("stream dofile succeeds");

        assert_eq!(exec.executed_chunks.len(), 1);
        assert_eq!(exec.executed_chunks[0].0, "zip://pkg.zip!/init.lua");
        assert_eq!(exec.executed_chunks[0].1, b"return 42");
    }

    #[test]
    fn test_descriptor_and_sd_probe_disabled() {
        let desc = lua_module_descriptor();
        assert_eq!(desc.shortname, "Lua");
        assert_eq!(desc.submodules.len(), 8);
        assert!(desc.has_sd_probe_submodule);

        let mut obj = VlcObject::new(false);
        let paths = LuaDirPaths::default();
        let res = vlc_sd_probe_open(&mut obj, &paths, |_, _| VLC_PROBE_CONTINUE);
        assert!(res.is_err());
    }
}
