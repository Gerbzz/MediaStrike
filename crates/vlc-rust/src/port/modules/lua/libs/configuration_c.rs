//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/configuration.c`
//! (`vlc.config` — Generic Lua <-> VLC configuration and directory interface).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `modules/lua/libs/configuration.c`
//! - Copyright (C) 2007-2008 the VideoLAN team
//! - Authors: Antoine Cellerier <dionoea at videolan tod org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)

use std::collections::BTreeMap;
use std::path::MAIN_SEPARATOR;

use crate::prelude::*;

/// VLC variable type code for void (`VLC_VAR_VOID` from `vlc_variables.h`).
pub const VLC_VAR_VOID: u32 = 0x0010;
/// VLC variable type code for booleans (`VLC_VAR_BOOL` from `vlc_variables.h`).
pub const VLC_VAR_BOOL: u32 = 0x0020;
/// VLC variable type code for integers (`VLC_VAR_INTEGER` from `vlc_variables.h`).
pub const VLC_VAR_INTEGER: u32 = 0x0030;
/// VLC variable type code for strings (`VLC_VAR_STRING` from `vlc_variables.h`).
pub const VLC_VAR_STRING: u32 = 0x0040;
/// VLC variable type code for floats (`VLC_VAR_FLOAT` from `vlc_variables.h`).
pub const VLC_VAR_FLOAT: u32 = 0x0050;
/// Mask extracting the base variable type (`VLC_VAR_TYPE` from `vlc_variables.h`).
pub const VLC_VAR_TYPE_MASK: u32 = 0x00ff;

/// Configuration item types handled by `vlclua_config_get` and `vlclua_config_set`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcConfigType {
    /// `VLC_VAR_STRING`
    String,
    /// `VLC_VAR_INTEGER`
    Integer,
    /// `VLC_VAR_BOOL`
    Bool,
    /// `VLC_VAR_FLOAT`
    Float,
}

impl VlcConfigType {
    /// Converts a raw VLC variable type bitmask (`VLC_VAR_*`) into `VlcConfigType`.
    pub const fn from_vlc_var_type(raw: u32) -> Option<Self> {
        match raw & VLC_VAR_TYPE_MASK {
            VLC_VAR_STRING => Some(Self::String),
            VLC_VAR_INTEGER => Some(Self::Integer),
            VLC_VAR_BOOL => Some(Self::Bool),
            VLC_VAR_FLOAT => Some(Self::Float),
            _ => None,
        }
    }

    /// Returns the raw VLC variable type code (`VLC_VAR_*`).
    pub const fn to_vlc_var_type(self) -> u32 {
        match self {
            Self::String => VLC_VAR_STRING,
            Self::Integer => VLC_VAR_INTEGER,
            Self::Bool => VLC_VAR_BOOL,
            Self::Float => VLC_VAR_FLOAT,
        }
    }
}

/// System installation directory identifiers (`vlc_sysdir_t` in `vlc_configuration.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum VlcSystemDir {
    /// `VLC_PKG_DATA_DIR`: Package-specific architecture-independent read-only data directory.
    PkgDataDir,
    /// `VLC_PKG_LIB_DIR`: Package-specific architecture-dependent read-only data directory.
    PkgLibDir,
    /// `VLC_PKG_LIBEXEC_DIR`: Package-specific executable read-only directory.
    PkgLibexecDir,
    /// `VLC_SYSDATA_DIR`: Global architecture-independent read-only data directory.
    SysDataDir,
    /// `VLC_LIB_DIR`: Global architecture-dependent read-only directory.
    LibDir,
    /// `VLC_LIBEXEC_DIR`: Global executable read-only directory.
    LibexecDir,
    /// `VLC_LOCALE_DIR`: Base directory for package read-only locale data.
    LocaleDir,
}

/// User directory identifiers (`vlc_userdir_t` in `vlc_configuration.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum VlcUserDir {
    /// `VLC_HOME_DIR`: User's home directory.
    HomeDir,
    /// `VLC_CONFIG_DIR`: VLC-specific configuration directory.
    ConfigDir,
    /// `VLC_USERDATA_DIR`: VLC-specific data directory.
    UserDataDir,
    /// `VLC_CACHE_DIR`: VLC-specific user cached data directory.
    CacheDir,
    /// `VLC_DESKTOP_DIR`
    DesktopDir,
    /// `VLC_DOWNLOAD_DIR`
    DownloadDir,
    /// `VLC_TEMPLATES_DIR`
    TemplatesDir,
    /// `VLC_PUBLICSHARE_DIR`
    PublicShareDir,
    /// `VLC_DOCUMENTS_DIR`
    DocumentsDir,
    /// `VLC_MUSIC_DIR`
    MusicDir,
    /// `VLC_PICTURES_DIR`
    PicturesDir,
    /// `VLC_VIDEOS_DIR`
    VideosDir,
    /// `VLC_SNAPSHOTS_DIR`
    SnapshotsDir,
}

/// Abstraction over VLC's global configuration store (`config_*` functions in `vlc_configuration.h`).
pub trait VlcConfigStore {
    /// `config_GetType(name)`: Returns the option's configuration type, or `None` if unknown.
    fn config_get_type(&self, name: &str) -> Option<VlcConfigType>;

    /// `config_GetPsz(name)`: Retrieves a string configuration item's value.
    fn config_get_psz(&self, name: &str) -> Option<String>;

    /// `config_GetInt(name)`: Retrieves an integer or boolean configuration item's value.
    fn config_get_int(&self, name: &str) -> Option<i64>;

    /// `config_GetFloat(name)`: Retrieves a floating-point configuration item's value.
    fn config_get_float(&self, name: &str) -> Option<f32>;

    /// `config_PutPsz(name, val)`: Sets a string configuration item's value.
    fn config_put_psz(&mut self, name: &str, val: &str) -> VlcResult<()>;

    /// `config_PutInt(name, val)`: Sets an integer or boolean configuration item's value.
    fn config_put_int(&mut self, name: &str, val: i64) -> VlcResult<()>;

    /// `config_PutFloat(name, val)`: Sets a floating-point configuration item's value.
    fn config_put_float(&mut self, name: &str, val: f32) -> VlcResult<()>;

    /// `config_GetSysPath(dir, filename)`: Resolves an installation directory path.
    fn config_get_sys_path(&self, dir: VlcSystemDir, filename: Option<&str>) -> Option<String>;

    /// `config_GetUserDir(dir)`: Resolves a user directory path.
    fn config_get_user_dir(&self, dir: VlcUserDir) -> Option<String>;

    /// Platform directory separator (`DIR_SEP` in upstream VLC).
    fn dir_sep(&self) -> char {
        MAIN_SEPARATOR
    }
}

/// Stored typed value inside [`MemoryConfigStore`].
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigItem {
    String(String),
    Integer(i64),
    Bool(bool),
    Float(f32),
}

impl ConfigItem {
    /// Returns the corresponding [`VlcConfigType`].
    pub const fn config_type(&self) -> VlcConfigType {
        match self {
            Self::String(_) => VlcConfigType::String,
            Self::Integer(_) => VlcConfigType::Integer,
            Self::Bool(_) => VlcConfigType::Bool,
            Self::Float(_) => VlcConfigType::Float,
        }
    }
}

/// Pure-Rust in-memory configuration and directory registry implementing [`VlcConfigStore`].
#[derive(Debug, Clone)]
pub struct MemoryConfigStore {
    options: BTreeMap<String, ConfigItem>,
    sys_dirs: BTreeMap<VlcSystemDir, String>,
    user_dirs: BTreeMap<VlcUserDir, String>,
    separator: char,
}

impl Default for MemoryConfigStore {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryConfigStore {
    /// Creates an empty [`MemoryConfigStore`] using the host's native directory separator.
    pub fn new() -> Self {
        Self {
            options: BTreeMap::new(),
            sys_dirs: BTreeMap::new(),
            user_dirs: BTreeMap::new(),
            separator: MAIN_SEPARATOR,
        }
    }

    /// Creates a [`MemoryConfigStore`] populated with standard OS user/system directory defaults
    /// derived from environment variables.
    pub fn with_platform_defaults() -> Self {
        let mut store = Self::new();
        let home = std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .ok();

        if let Some(ref home_dir) = home {
            store.set_user_dir(VlcUserDir::HomeDir, home_dir.clone());
        }

        let config_dir = std::env::var("XDG_CONFIG_HOME")
            .ok()
            .map(|p| join_dir_sep(&p, "vlc", store.separator))
            .or_else(|| {
                std::env::var("APPDATA")
                    .ok()
                    .map(|p| join_dir_sep(&p, "vlc", store.separator))
            })
            .or_else(|| {
                home.as_ref()
                    .map(|h| join_dir_sep(&join_dir_sep(h, ".config", store.separator), "vlc", store.separator))
            });
        if let Some(dir) = config_dir {
            store.set_user_dir(VlcUserDir::ConfigDir, dir);
        }

        let userdata_dir = std::env::var("XDG_DATA_HOME")
            .ok()
            .map(|p| join_dir_sep(&p, "vlc", store.separator))
            .or_else(|| {
                std::env::var("APPDATA")
                    .ok()
                    .map(|p| join_dir_sep(&p, "vlc", store.separator))
            })
            .or_else(|| {
                home.as_ref().map(|h| {
                    let local = join_dir_sep(h, ".local", store.separator);
                    let share = join_dir_sep(&local, "share", store.separator);
                    join_dir_sep(&share, "vlc", store.separator)
                })
            });
        if let Some(dir) = userdata_dir {
            store.set_user_dir(VlcUserDir::UserDataDir, dir);
        }

        let cache_dir = std::env::var("XDG_CACHE_HOME")
            .ok()
            .map(|p| join_dir_sep(&p, "vlc", store.separator))
            .or_else(|| {
                std::env::var("LOCALAPPDATA")
                    .ok()
                    .map(|p| join_dir_sep(&p, "vlc", store.separator))
            })
            .or_else(|| {
                home.as_ref()
                    .map(|h| join_dir_sep(&join_dir_sep(h, ".cache", store.separator), "vlc", store.separator))
            });
        if let Some(dir) = cache_dir {
            store.set_user_dir(VlcUserDir::CacheDir, dir);
        }

        store.set_sys_dir(VlcSystemDir::PkgDataDir, "/usr/share/vlc");
        store.set_sys_dir(VlcSystemDir::PkgLibDir, "/usr/lib/vlc");
        store.set_sys_dir(VlcSystemDir::PkgLibexecDir, "/usr/libexec/vlc");
        store
    }

    /// Overrides the directory separator used when constructing paths (useful for tests).
    pub fn with_dir_sep(mut self, sep: char) -> Self {
        self.separator = sep;
        self
    }

    /// Registers or replaces a typed configuration option.
    pub fn insert_option(&mut self, name: impl Into<String>, item: ConfigItem) {
        self.options.insert(name.into(), item);
    }

    /// Sets the resolved path for a [`VlcSystemDir`].
    pub fn set_sys_dir(&mut self, dir: VlcSystemDir, path: impl Into<String>) {
        self.sys_dirs.insert(dir, path.into());
    }

    /// Sets the resolved path for a [`VlcUserDir`].
    pub fn set_user_dir(&mut self, dir: VlcUserDir, path: impl Into<String>) {
        self.user_dirs.insert(dir, path.into());
    }
}

impl VlcConfigStore for MemoryConfigStore {
    fn config_get_type(&self, name: &str) -> Option<VlcConfigType> {
        self.options.get(name).map(ConfigItem::config_type)
    }

    fn config_get_psz(&self, name: &str) -> Option<String> {
        match self.options.get(name) {
            Some(ConfigItem::String(s)) => Some(s.clone()),
            _ => None,
        }
    }

    fn config_get_int(&self, name: &str) -> Option<i64> {
        match self.options.get(name) {
            Some(ConfigItem::Integer(i)) => Some(*i),
            Some(ConfigItem::Bool(b)) => Some(i64::from(*b)),
            _ => None,
        }
    }

    fn config_get_float(&self, name: &str) -> Option<f32> {
        match self.options.get(name) {
            Some(ConfigItem::Float(f)) => Some(*f),
            _ => None,
        }
    }

    fn config_put_psz(&mut self, name: &str, val: &str) -> VlcResult<()> {
        match self.options.get_mut(name) {
            Some(ConfigItem::String(s)) => {
                *s = val.to_owned();
                Ok(())
            }
            Some(_) => Err(VlcError::BadVar),
            None => Ok(()),
        }
    }

    fn config_put_int(&mut self, name: &str, val: i64) -> VlcResult<()> {
        match self.options.get_mut(name) {
            Some(ConfigItem::Integer(i)) => {
                *i = val;
                Ok(())
            }
            Some(ConfigItem::Bool(b)) => {
                *b = val != 0;
                Ok(())
            }
            Some(_) => Err(VlcError::BadVar),
            None => Ok(()),
        }
    }

    fn config_put_float(&mut self, name: &str, val: f32) -> VlcResult<()> {
        match self.options.get_mut(name) {
            Some(ConfigItem::Float(f)) => {
                *f = val;
                Ok(())
            }
            Some(_) => Err(VlcError::BadVar),
            None => Ok(()),
        }
    }

    fn config_get_sys_path(&self, dir: VlcSystemDir, filename: Option<&str>) -> Option<String> {
        let base = self.sys_dirs.get(&dir)?;
        Some(match filename {
            Some(file) if !file.is_empty() => join_dir_sep(base, file, self.separator),
            _ => base.clone(),
        })
    }

    fn config_get_user_dir(&self, dir: VlcUserDir) -> Option<String> {
        self.user_dirs.get(&dir).cloned()
    }

    fn dir_sep(&self) -> char {
        self.separator
    }
}

fn join_dir_sep(base: &str, tail: &str, sep: char) -> String {
    let trimmed_base = base.trim_end_matches(['/', '\\']);
    let trimmed_tail = tail.trim_start_matches(['/', '\\']);
    if trimmed_base.is_empty() {
        format!("{sep}{trimmed_tail}")
    } else if trimmed_tail.is_empty() {
        trimmed_base.to_owned()
    } else {
        format!("{trimmed_base}{sep}{trimmed_tail}")
    }
}

/// Get a VLC configuration option's value (`vlclua_config_get` in `configuration.c`).
///
/// Queries `config_GetType(name)` and dispatches to the matching getter:
/// - `VLC_VAR_STRING` -> `VlcValue::String` (or `VlcValue::Void` if unset/null)
/// - `VLC_VAR_INTEGER` -> `VlcValue::Int`
/// - `VLC_VAR_BOOL` -> `VlcValue::Bool` (`config_GetInt(name) != 0`)
/// - `VLC_VAR_FLOAT` -> `VlcValue::Float`
/// - unknown option -> `Err(VlcError::NoVar)` (`vlclua_error`)
pub fn vlclua_config_get(store: &dyn VlcConfigStore, name: &str) -> VlcResult<VlcValue> {
    match store.config_get_type(name) {
        Some(VlcConfigType::String) => match store.config_get_psz(name) {
            Some(s) => Ok(VlcValue::String(s)),
            None => Ok(VlcValue::Void),
        },
        Some(VlcConfigType::Integer) => store
            .config_get_int(name)
            .map(VlcValue::Int)
            .ok_or(VlcError::NoVar),
        Some(VlcConfigType::Bool) => store
            .config_get_int(name)
            .map(|v| VlcValue::Bool(v != 0))
            .ok_or(VlcError::NoVar),
        Some(VlcConfigType::Float) => store
            .config_get_float(name)
            .map(VlcValue::Float)
            .ok_or(VlcError::NoVar),
        None => Err(VlcError::NoVar),
    }
}

/// Set a VLC configuration option's value (`vlclua_config_set` in `configuration.c`).
///
/// Queries `config_GetType(name)` and validates/coerces `value` using Lua C-API semantics
/// (`luaL_checkstring`, `luaL_checkinteger`, `luaL_checkboolean`, `luaL_checknumber`):
/// - unknown option -> `Err(VlcError::NoVar)` (`vlclua_error`)
/// - incompatible value type -> `Err(VlcError::BadVar)`
pub fn vlclua_config_set(
    store: &mut dyn VlcConfigStore,
    name: &str,
    value: &VlcValue,
) -> VlcResult<()> {
    match store.config_get_type(name) {
        Some(VlcConfigType::String) => match value {
            VlcValue::String(s) => store.config_put_psz(name, s),
            VlcValue::Int(i) => store.config_put_psz(name, &i.to_string()),
            VlcValue::Float(f) => store.config_put_psz(name, &f.to_string()),
            _ => Err(VlcError::BadVar),
        },
        Some(VlcConfigType::Integer) => match value {
            VlcValue::Int(i) => store.config_put_int(name, *i),
            VlcValue::Float(f) if f.is_finite() => store.config_put_int(name, *f as i64),
            VlcValue::String(s) => {
                let parsed = s.trim().parse::<i64>().map_err(|_| VlcError::BadVar)?;
                store.config_put_int(name, parsed)
            }
            _ => Err(VlcError::BadVar),
        },
        Some(VlcConfigType::Bool) => match value {
            VlcValue::Bool(b) => store.config_put_int(name, i64::from(*b)),
            _ => Err(VlcError::BadVar),
        },
        Some(VlcConfigType::Float) => match value {
            VlcValue::Float(f) => store.config_put_float(name, *f),
            VlcValue::Int(i) => store.config_put_float(name, *i as f32),
            VlcValue::String(s) => {
                let parsed = s.trim().parse::<f32>().map_err(|_| VlcError::BadVar)?;
                store.config_put_float(name, parsed)
            }
            _ => Err(VlcError::BadVar),
        },
        None => Err(VlcError::NoVar),
    }
}

/// Get the VLC data directory (`vlclua_datadir` in `configuration.c`, `VLC_PKG_DATA_DIR`).
pub fn vlclua_datadir(store: &dyn VlcConfigStore) -> Option<String> {
    store.config_get_sys_path(VlcSystemDir::PkgDataDir, None)
}

/// Get the user's VLC data directory (`vlclua_userdatadir` in `configuration.c`, `VLC_USERDATA_DIR`).
pub fn vlclua_userdatadir(store: &dyn VlcConfigStore) -> Option<String> {
    store.config_get_user_dir(VlcUserDir::UserDataDir)
}

/// Get the user's home directory (`vlclua_homedir` in `configuration.c`, `VLC_HOME_DIR`).
pub fn vlclua_homedir(store: &dyn VlcConfigStore) -> Option<String> {
    store.config_get_user_dir(VlcUserDir::HomeDir)
}

/// Get the user's VLC config directory (`vlclua_configdir` in `configuration.c`, `VLC_CONFIG_DIR`).
pub fn vlclua_configdir(store: &dyn VlcConfigStore) -> Option<String> {
    store.config_get_user_dir(VlcUserDir::ConfigDir)
}

/// Get the user's VLC cache directory (`vlclua_cachedir` in `configuration.c`, `VLC_CACHE_DIR`).
pub fn vlclua_cachedir(store: &dyn VlcConfigStore) -> Option<String> {
    store.config_get_user_dir(VlcUserDir::CacheDir)
}

/// Build the ordered list of Lua script directories (`vlclua_dir_list` in `modules/lua/vlc.c`).
///
/// Priority order matches upstream VLC:
/// 1. `<VLC_USERDATA_DIR>/lua/<luadirname>`
/// 2. `<VLC_PKG_LIBEXEC_DIR>/lua/<luadirname>`
/// 3. `<VLC_PKG_DATA_DIR>/lua/<luadirname>` (included only if different from `VLC_PKG_LIBEXEC_DIR`
///    or if `VLC_PKG_LIBEXEC_DIR` is unavailable)
pub fn vlclua_dir_list(store: &dyn VlcConfigStore, luadirname: &str) -> VlcResult<Vec<String>> {
    let sep = store.dir_sep();
    let append_lua_subdir = |basedir: &str| -> String {
        let lua_root = join_dir_sep(basedir, "lua", sep);
        join_dir_sep(&lua_root, luadirname, sep)
    };

    let mut list = Vec::with_capacity(3);

    if let Some(userdir) = store.config_get_user_dir(VlcUserDir::UserDataDir) {
        list.push(append_lua_subdir(&userdir));
    }

    let libdir = store.config_get_sys_path(VlcSystemDir::PkgLibexecDir, None);
    let datadir = store.config_get_sys_path(VlcSystemDir::PkgDataDir, None);
    let both = match (&libdir, &datadir) {
        (Some(l), Some(d)) => l != d,
        _ => false,
    };

    if let Some(ref l) = libdir {
        list.push(append_lua_subdir(l));
    }

    if both || libdir.is_none() {
        if let Some(ref d) = datadir {
            list.push(append_lua_subdir(d));
        }
    }

    Ok(list)
}

/// Get a list of possible data directories appended with `name`
/// (`vlclua_datadir_list` in `configuration.c`).
pub fn vlclua_datadir_list(store: &dyn VlcConfigStore, name: &str) -> Vec<String> {
    vlclua_dir_list(store, name).unwrap_or_default()
}

/// Identifiers for every function exported in `vlclua_config_reg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LuaConfigFn {
    Get,
    Set,
    Datadir,
    Userdatadir,
    Homedir,
    Configdir,
    Cachedir,
    DatadirList,
}

/// Entry in the `vlclua_config_reg` Lua registration table.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LuaRegEntry {
    pub name: &'static str,
    pub func: LuaConfigFn,
}

/// Static function table matching `vlclua_config_reg` in `modules/lua/libs/configuration.c`.
pub const VLCLUA_CONFIG_REG: &[LuaRegEntry] = &[
    LuaRegEntry { name: "get", func: LuaConfigFn::Get },
    LuaRegEntry { name: "set", func: LuaConfigFn::Set },
    LuaRegEntry { name: "datadir", func: LuaConfigFn::Datadir },
    LuaRegEntry { name: "userdatadir", func: LuaConfigFn::Userdatadir },
    LuaRegEntry { name: "homedir", func: LuaConfigFn::Homedir },
    LuaRegEntry { name: "configdir", func: LuaConfigFn::Configdir },
    LuaRegEntry { name: "cachedir", func: LuaConfigFn::Cachedir },
    LuaRegEntry { name: "datadir_list", func: LuaConfigFn::DatadirList },
];

/// Result produced when dispatching a `vlc.config.*` call.
#[derive(Debug, Clone, PartialEq)]
pub enum LuaConfigReturn {
    /// Zero return values (e.g., `vlc.config.set`).
    Void,
    /// Single scalar/optional return value (`get`, `datadir`, `userdatadir`, `homedir`, `configdir`, `cachedir`).
    Value(Option<VlcValue>),
    /// 1-indexed array table of directory paths (`datadir_list`).
    DirList(Vec<String>),
}

/// Descriptor for the `vlc.config` Lua submodule created by [`luaopen_config`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LuaConfigModule {
    pub namespace: &'static str,
    pub entries: &'static [LuaRegEntry],
}

impl LuaConfigModule {
    /// Looks up a registered `vlc.config` function by Lua name.
    pub fn lookup(&self, name: &str) -> Option<LuaConfigFn> {
        self.entries.iter().find(|e| e.name == name).map(|e| e.func)
    }
}

/// Registers the `config` submodule (`luaopen_config` in `configuration.c`).
pub const fn luaopen_config() -> LuaConfigModule {
    LuaConfigModule {
        namespace: "config",
        entries: VLCLUA_CONFIG_REG,
    }
}

fn check_string_arg(args: &[VlcValue], idx: usize) -> VlcResult<String> {
    match args.get(idx) {
        Some(VlcValue::String(s)) => Ok(s.clone()),
        Some(VlcValue::Int(i)) => Ok(i.to_string()),
        Some(VlcValue::Float(f)) => Ok(f.to_string()),
        _ => Err(VlcError::InvalidArg(format!(
            "expected string argument at position {}",
            idx + 1
        ))),
    }
}

/// Dispatches a `vlc.config.<func_name>(args...)` invocation against `store`.
pub fn vlclua_config_dispatch(
    store: &mut dyn VlcConfigStore,
    func_name: &str,
    args: &[VlcValue],
) -> VlcResult<LuaConfigReturn> {
    let func = luaopen_config()
        .lookup(func_name)
        .ok_or_else(|| VlcError::NotFound(format!("vlc.config.{func_name}")))?;

    match func {
        LuaConfigFn::Get => {
            let name = check_string_arg(args, 0)?;
            let val = vlclua_config_get(store, &name)?;
            Ok(LuaConfigReturn::Value(match val {
                VlcValue::Void => None,
                other => Some(other),
            }))
        }
        LuaConfigFn::Set => {
            let name = check_string_arg(args, 0)?;
            let val = args.get(1).ok_or_else(|| {
                VlcError::InvalidArg("expected value argument at position 2".to_owned())
            })?;
            vlclua_config_set(store, &name, val)?;
            Ok(LuaConfigReturn::Void)
        }
        LuaConfigFn::Datadir => Ok(LuaConfigReturn::Value(
            vlclua_datadir(store).map(VlcValue::String),
        )),
        LuaConfigFn::Userdatadir => Ok(LuaConfigReturn::Value(
            vlclua_userdatadir(store).map(VlcValue::String),
        )),
        LuaConfigFn::Homedir => Ok(LuaConfigReturn::Value(
            vlclua_homedir(store).map(VlcValue::String),
        )),
        LuaConfigFn::Configdir => Ok(LuaConfigReturn::Value(
            vlclua_configdir(store).map(VlcValue::String),
        )),
        LuaConfigFn::Cachedir => Ok(LuaConfigReturn::Value(
            vlclua_cachedir(store).map(VlcValue::String),
        )),
        LuaConfigFn::DatadirList => {
            let dirname = check_string_arg(args, 0)?;
            Ok(LuaConfigReturn::DirList(vlclua_datadir_list(store, &dirname)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_store() -> MemoryConfigStore {
        let mut store = MemoryConfigStore::new().with_dir_sep('/');
        store.insert_option("intf", ConfigItem::String("qt".to_owned()));
        store.insert_option("verbose", ConfigItem::Integer(2));
        store.insert_option("fullscreen", ConfigItem::Bool(false));
        store.insert_option("gain", ConfigItem::Float(1.25));

        store.set_sys_dir(VlcSystemDir::PkgDataDir, "/usr/share/vlc");
        store.set_sys_dir(VlcSystemDir::PkgLibexecDir, "/usr/libexec/vlc");
        store.set_user_dir(VlcUserDir::HomeDir, "/home/alice");
        store.set_user_dir(VlcUserDir::ConfigDir, "/home/alice/.config/vlc");
        store.set_user_dir(VlcUserDir::UserDataDir, "/home/alice/.local/share/vlc");
        store.set_user_dir(VlcUserDir::CacheDir, "/home/alice/.cache/vlc");
        store
    }

    #[test]
    fn get_and_set_all_config_types() {
        let mut store = sample_store();

        assert_eq!(
            vlclua_config_get(&store, "intf").unwrap(),
            VlcValue::String("qt".to_owned())
        );
        assert_eq!(vlclua_config_get(&store, "verbose").unwrap(), VlcValue::Int(2));
        assert_eq!(
            vlclua_config_get(&store, "fullscreen").unwrap(),
            VlcValue::Bool(false)
        );
        assert_eq!(
            vlclua_config_get(&store, "gain").unwrap(),
            VlcValue::Float(1.25)
        );

        vlclua_config_set(&mut store, "intf", &VlcValue::String("dummy".to_owned())).unwrap();
        vlclua_config_set(&mut store, "verbose", &VlcValue::Int(-1)).unwrap();
        vlclua_config_set(&mut store, "fullscreen", &VlcValue::Bool(true)).unwrap();
        vlclua_config_set(&mut store, "gain", &VlcValue::Float(2.5)).unwrap();

        assert_eq!(
            vlclua_config_get(&store, "intf").unwrap(),
            VlcValue::String("dummy".to_owned())
        );
        assert_eq!(vlclua_config_get(&store, "verbose").unwrap(), VlcValue::Int(-1));
        assert_eq!(
            vlclua_config_get(&store, "fullscreen").unwrap(),
            VlcValue::Bool(true)
        );
        assert_eq!(
            vlclua_config_get(&store, "gain").unwrap(),
            VlcValue::Float(2.5)
        );
    }

    #[test]
    fn unknown_option_and_type_mismatch_errors() {
        let mut store = sample_store();

        assert_eq!(vlclua_config_get(&store, "nonexistent"), Err(VlcError::NoVar));
        assert_eq!(
            vlclua_config_set(&mut store, "nonexistent", &VlcValue::Int(1)),
            Err(VlcError::NoVar)
        );
        assert_eq!(
            vlclua_config_set(&mut store, "fullscreen", &VlcValue::Int(1)),
            Err(VlcError::BadVar)
        );
        assert_eq!(
            vlclua_config_set(&mut store, "verbose", &VlcValue::Bool(true)),
            Err(VlcError::BadVar)
        );
    }

    #[test]
    fn directory_queries_and_deduplicated_datadir_list() {
        let mut store = sample_store();

        assert_eq!(vlclua_datadir(&store).as_deref(), Some("/usr/share/vlc"));
        assert_eq!(
            vlclua_userdatadir(&store).as_deref(),
            Some("/home/alice/.local/share/vlc")
        );
        assert_eq!(vlclua_homedir(&store).as_deref(), Some("/home/alice"));
        assert_eq!(
            vlclua_configdir(&store).as_deref(),
            Some("/home/alice/.config/vlc")
        );
        assert_eq!(
            vlclua_cachedir(&store).as_deref(),
            Some("/home/alice/.cache/vlc")
        );

        assert_eq!(
            vlclua_datadir_list(&store, "playlist"),
            vec![
                "/home/alice/.local/share/vlc/lua/playlist",
                "/usr/libexec/vlc/lua/playlist",
                "/usr/share/vlc/lua/playlist",
            ]
        );

        // When PkgLibexecDir == PkgDataDir, upstream omits the duplicate datadir entry.
        store.set_sys_dir(VlcSystemDir::PkgLibexecDir, "/usr/share/vlc");
        assert_eq!(
            vlclua_datadir_list(&store, "intf"),
            vec![
                "/home/alice/.local/share/vlc/lua/intf",
                "/usr/share/vlc/lua/intf",
            ]
        );
    }

    #[test]
    fn luaopen_config_registers_all_eight_functions_and_dispatches() {
        let module = luaopen_config();
        assert_eq!(module.namespace, "config");
        let names: Vec<&str> = module.entries.iter().map(|e| e.name).collect();
        assert_eq!(
            names,
            vec![
                "get",
                "set",
                "datadir",
                "userdatadir",
                "homedir",
                "configdir",
                "cachedir",
                "datadir_list",
            ]
        );

        let mut store = sample_store();
        assert_eq!(
            vlclua_config_dispatch(&mut store, "get", &[VlcValue::String("verbose".to_owned())])
                .unwrap(),
            LuaConfigReturn::Value(Some(VlcValue::Int(2)))
        );
        assert_eq!(
            vlclua_config_dispatch(
                &mut store,
                "set",
                &[
                    VlcValue::String("verbose".to_owned()),
                    VlcValue::String("7".to_owned()),
                ],
            )
            .unwrap(),
            LuaConfigReturn::Void
        );
        assert_eq!(vlclua_config_get(&store, "verbose").unwrap(), VlcValue::Int(7));
        assert_eq!(
            vlclua_config_dispatch(
                &mut store,
                "datadir_list",
                &[VlcValue::String("sd".to_owned())],
            )
            .unwrap(),
            LuaConfigReturn::DirList(vec![
                "/home/alice/.local/share/vlc/lua/sd".to_owned(),
                "/usr/libexec/vlc/lua/sd".to_owned(),
                "/usr/share/vlc/lua/sd".to_owned(),
            ])
        );
    }

    #[test]
    fn var_type_roundtrip_and_masking() {
        assert_eq!(
            VlcConfigType::from_vlc_var_type(VLC_VAR_STRING | 0x8000),
            Some(VlcConfigType::String)
        );
        assert_eq!(
            VlcConfigType::from_vlc_var_type(VLC_VAR_INTEGER),
            Some(VlcConfigType::Integer)
        );
        assert_eq!(
            VlcConfigType::from_vlc_var_type(VLC_VAR_BOOL),
            Some(VlcConfigType::Bool)
        );
        assert_eq!(
            VlcConfigType::from_vlc_var_type(VLC_VAR_FLOAT),
            Some(VlcConfigType::Float)
        );
        assert_eq!(VlcConfigType::from_vlc_var_type(VLC_VAR_VOID), None);
        assert_eq!(VlcConfigType::Bool.to_vlc_var_type(), VLC_VAR_BOOL);
    }
}
