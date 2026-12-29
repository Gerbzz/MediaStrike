//! Pure-Rust port of `videolan/vlc` `include/vlc_configuration.h`.
//!
//! Upstream source: `videolan/vlc/include/vlc_configuration.h`
//! Copyright (C) 1999-2006 VLC authors and VideoLAN
//! Authors: Gildas Bazin <gbazin@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), matching upstream VideoLAN VLC provenance.
//!
//! This module provides the configuration management interface: scalar/string
//! option storage (`ModuleConfig`, `ModuleValue`, `ConfigRegistry`), system and
//! user directory identifiers (`VlcSysDir`, `VlcUserDir`), interface list
//! helpers, and option-chain parsing/escaping (`ConfigChain`,
//! `config_string_escape`, `config_string_unescape`, `config_chain_create`,
//! `config_chain_parse_options`, `config_chain_parse`).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};

use crate::prelude::*;

/// Configuration item scalar/string value (`module_value_t`).
#[derive(Debug, Clone, PartialEq)]
pub enum ModuleValue {
    /// String value (`psz`).
    Psz(Option<String>),
    /// 64-bit signed integer or boolean value (`i`).
    I(i64),
    /// Single-precision floating-point value (`f`).
    F(f32),
}

impl Default for ModuleValue {
    fn default() -> Self {
        Self::I(0)
    }
}

impl ModuleValue {
    /// Returns the integer value if this variant is [`ModuleValue::I`].
    pub const fn as_int(&self) -> Option<i64> {
        match self {
            Self::I(v) => Some(*v),
            _ => None,
        }
    }

    /// Returns the float value if this variant is [`ModuleValue::F`].
    pub const fn as_float(&self) -> Option<f32> {
        match self {
            Self::F(v) => Some(*v),
            _ => None,
        }
    }

    /// Returns the string slice if this variant is [`ModuleValue::Psz`].
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Psz(Some(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Converts this value into a [`VlcValue`].
    pub fn to_vlc_value(&self) -> VlcValue {
        match self {
            Self::Psz(Some(s)) => VlcValue::String(s.clone()),
            Self::Psz(None) => VlcValue::Void,
            Self::I(v) => VlcValue::Int(*v),
            Self::F(v) => VlcValue::Float(*v),
        }
    }
}

/// Callback type enumerating dynamic string configuration choices (`vlc_string_list_cb`).
///
/// Returns a list of `(value, description)` pairs.
pub type VlcStringListCb = fn(&str) -> VlcResult<Vec<(String, String)>>;

/// Callback type enumerating dynamic integer configuration choices (`vlc_integer_list_cb`).
///
/// Returns a list of `(value, description)` pairs.
pub type VlcIntegerListCb = fn(&str) -> VlcResult<Vec<(i64, String)>>;

/// Possible static choices for a [`ModuleConfig`] item.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ConfigList {
    /// No static list of choices.
    #[default]
    None,
    /// Table of possible string choices (`list.psz`).
    Strings(Vec<String>),
    /// Table of possible integer choices (`list.i`).
    Ints(Vec<i32>),
}

/// Internal representation of a configuration item (`struct module_config_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModuleConfig {
    /// Configuration type (`i_type`).
    pub i_type: u8,
    /// Configuration subtype (`psz_type`).
    pub psz_type: Option<String>,
    /// Option name (`psz_name`).
    pub psz_name: Option<String>,
    /// Short comment on the configuration option (`psz_text`).
    pub psz_text: Option<String>,
    /// Long comment on the configuration option (`psz_longtext`).
    pub psz_longtext: Option<String>,

    /// Current value (`value`).
    pub value: ModuleValue,
    /// Default value (`orig`).
    pub orig: ModuleValue,
    /// Minimum value for scalars (`min`).
    pub min: ModuleValue,
    /// Maximum value for scalars (`max`).
    pub max: ModuleValue,

    /// Choices count (`list_count`).
    pub list_count: u16,
    /// Possible choices (`list`).
    pub list: ConfigList,
    /// Human-readable names for list values (`list_text`).
    pub list_text: Vec<String>,
}

impl ModuleConfig {
    /// Gets the config label string (`config_GetLabel`).
    ///
    /// Prefers `psz_longtext` when present, falling back to `psz_text`.
    pub fn label(&self) -> Option<&str> {
        if let Some(ref long) = self.psz_longtext {
            return Some(long.as_str());
        }
        if let Some(ref short) = self.psz_text {
            return Some(short.as_str());
        }
        None
    }

    /// Resets `value` back to `orig`.
    pub fn reset(&mut self) {
        self.value = self.orig.clone();
    }
}

/// System directory identifiers (`vlc_sysdir_t` / `enum vlc_system_dir`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VlcSysDir {
    /// Package-specific architecture-independent read-only data directory.
    PkgDataDir = 0,
    /// Package-specific architecture-dependent read-only data directory.
    PkgLibDir = 1,
    /// Package-specific executable read-only directory.
    PkgLibexecDir = 2,
    /// Reserved package include directory slot.
    PkgIncludeDirReserved = 3,
    /// Global architecture-independent read-only data directory.
    SysDataDir = 4,
    /// Global architecture-dependent read-only directory.
    LibDir = 5,
    /// Global executable read-only directory.
    LibexecDir = 6,
    /// Reserved global include directory slot.
    IncludeDirReserved = 7,
    /// Base directory for package read-only locale data.
    LocaleDir = 8,
}

/// User directory identifiers (`vlc_userdir_t` / `enum vlc_user_dir`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VlcUserDir {
    /// User's home directory.
    HomeDir = 0,
    /// VLC-specific configuration directory.
    ConfigDir = 1,
    /// VLC-specific data directory.
    UserDataDir = 2,
    /// VLC-specific user cached data directory.
    CacheDir = 3,
    /// User's desktop directory (XDG).
    DesktopDir = 0x80,
    /// User's downloads directory (XDG).
    DownloadDir = 0x81,
    /// User's templates directory (XDG).
    TemplatesDir = 0x82,
    /// User's public share directory (XDG).
    PublicShareDir = 0x83,
    /// User's documents directory (XDG).
    DocumentsDir = 0x84,
    /// User's music directory (XDG).
    MusicDir = 0x85,
    /// User's pictures directory (XDG).
    PicturesDir = 0x86,
    /// User's videos directory (XDG).
    VideosDir = 0x87,
    /// User's snapshots directory.
    SnapshotsDir = 0x88,
}

/// Linked-list node of module configuration options (`struct config_chain_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigChain {
    /// Next element in the configuration chain (`p_next`).
    pub next: Option<Box<ConfigChain>>,
    /// Option name (`psz_name`).
    pub name: String,
    /// Option value (`psz_value`).
    pub value: Option<String>,
}

impl Drop for ConfigChain {
    fn drop(&mut self) {
        // Iteratively drop the tail to prevent stack overflow on long chains.
        let mut current = self.next.take();
        while let Some(mut node) = current {
            current = node.next.take();
        }
    }
}

impl ConfigChain {
    /// Creates a single chain node with no successor.
    pub fn new(name: impl Into<String>, value: Option<String>) -> Self {
        Self {
            next: None,
            name: name.into(),
            value,
        }
    }

    /// Builds a linked [`ConfigChain`] from `(name, value)` pairs.
    pub fn from_pairs<I, N>(pairs: I) -> Option<Box<Self>>
    where
        I: IntoIterator<Item = (N, Option<String>)>,
        N: Into<String>,
    {
        let items: Vec<(String, Option<String>)> = pairs
            .into_iter()
            .map(|(n, v)| (n.into(), v))
            .collect();
        let mut head: Option<Box<Self>> = None;
        for (name, value) in items.into_iter().rev() {
            head = Some(Box::new(Self {
                next: head,
                name,
                value,
            }));
        }
        head
    }

    /// Iterates over all nodes in the chain starting from `self`.
    pub fn iter(&self) -> ConfigChainIter<'_> {
        ConfigChainIter { next: Some(self) }
    }

    /// Collects the chain into a vector of `(name, value)` pairs.
    pub fn to_vec(&self) -> Vec<(&str, Option<&str>)> {
        self.iter()
            .map(|node| (node.name.as_str(), node.value.as_deref()))
            .collect()
    }
}

/// Iterator over a [`ConfigChain`] linked list.
pub struct ConfigChainIter<'a> {
    next: Option<&'a ConfigChain>,
}

impl<'a> Iterator for ConfigChainIter<'a> {
    type Item = &'a ConfigChain;

    fn next(&mut self) -> Option<Self::Item> {
        let current = self.next?;
        self.next = current.next.as_deref();
        Some(current)
    }
}

/// In-memory thread-safe dictionary backing the `config_*` configuration API.
#[derive(Debug, Default)]
pub struct ConfigRegistry {
    items: HashMap<String, ModuleConfig>,
    string_cbs: HashMap<String, VlcStringListCb>,
    int_cbs: HashMap<String, VlcIntegerListCb>,
    interfaces: Vec<String>,
    saved_snapshots: HashMap<String, Vec<(String, ModuleValue)>>,
}

impl ConfigRegistry {
    /// Creates an empty configuration registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers or replaces a configuration item by its `psz_name`.
    pub fn register(&mut self, item: ModuleConfig) {
        if let Some(ref name) = item.psz_name {
            self.items.insert(name.clone(), item);
        }
    }

    /// Registers a dynamic string choices callback for `name`.
    pub fn register_string_choices_cb(&mut self, name: impl Into<String>, cb: VlcStringListCb) {
        self.string_cbs.insert(name.into(), cb);
    }

    /// Registers a dynamic integer choices callback for `name`.
    pub fn register_int_choices_cb(&mut self, name: impl Into<String>, cb: VlcIntegerListCb) {
        self.int_cbs.insert(name.into(), cb);
    }

    /// Gets a configuration item type (`config_GetType`). Returns `0` if not found.
    pub fn get_type(&self, name: &str) -> i32 {
        self.items
            .get(name)
            .map(|c| i32::from(c.i_type))
            .unwrap_or(0)
    }

    /// Gets an integer or boolean configuration item's value (`config_GetInt`).
    ///
    /// Returns `-1` if not found or not of integer type, matching upstream semantics.
    pub fn get_int(&self, name: &str) -> i64 {
        match self.items.get(name) {
            Some(c) => c.value.as_int().unwrap_or(-1),
            None => -1,
        }
    }

    /// Sets an integer or boolean configuration item's value (`config_PutInt`).
    pub fn put_int(&mut self, name: &str, val: i64) {
        if let Some(c) = self.items.get_mut(name) {
            c.value = ModuleValue::I(val);
        }
    }

    /// Gets a floating point configuration item's value (`config_GetFloat`).
    ///
    /// Returns `-1.0` if not found or not of float type, matching upstream semantics.
    pub fn get_float(&self, name: &str) -> f32 {
        match self.items.get(name) {
            Some(c) => c.value.as_float().unwrap_or(-1.0),
            None => -1.0,
        }
    }

    /// Sets a floating point configuration item's value (`config_PutFloat`).
    pub fn put_float(&mut self, name: &str, val: f32) {
        if let Some(c) = self.items.get_mut(name) {
            c.value = ModuleValue::F(val);
        }
    }

    /// Gets a string configuration item's value (`config_GetPsz`).
    ///
    /// Returns `None` if not found or if the value is the empty string,
    /// matching upstream semantics.
    pub fn get_psz(&self, name: &str) -> Option<String> {
        let s = self.items.get(name)?.value.as_str()?;
        if s.is_empty() {
            None
        } else {
            Some(s.to_owned())
        }
    }

    /// Sets a string configuration item's value (`config_PutPsz`).
    pub fn put_psz(&mut self, name: &str, val: Option<&str>) {
        if let Some(c) = self.items.get_mut(name) {
            c.value = ModuleValue::Psz(val.map(str::to_owned));
        }
    }

    /// Enumerates integer configuration choices (`config_GetIntChoices`).
    pub fn get_int_choices(&self, name: &str) -> VlcResult<Vec<(i64, String)>> {
        if let Some(cb) = self.int_cbs.get(name) {
            return cb(name);
        }
        let cfg = self
            .items
            .get(name)
            .ok_or_else(|| VlcError::NotFound(name.to_owned()))?;
        match &cfg.list {
            ConfigList::Ints(vals) => {
                let count = usize::from(cfg.list_count).min(vals.len());
                let mut out = Vec::with_capacity(count);
                for (idx, &v) in vals.iter().take(count).enumerate() {
                    let desc = cfg
                        .list_text
                        .get(idx)
                        .cloned()
                        .unwrap_or_else(|| v.to_string());
                    out.push((i64::from(v), desc));
                }
                Ok(out)
            }
            ConfigList::None => Ok(Vec::new()),
            ConfigList::Strings(_) => Err(VlcError::BadVar),
        }
    }

    /// Enumerates string configuration choices (`config_GetPszChoices`).
    pub fn get_psz_choices(&self, name: &str) -> VlcResult<Vec<(String, String)>> {
        if let Some(cb) = self.string_cbs.get(name) {
            return cb(name);
        }
        let cfg = self
            .items
            .get(name)
            .ok_or_else(|| VlcError::NotFound(name.to_owned()))?;
        match &cfg.list {
            ConfigList::Strings(vals) => {
                let count = usize::from(cfg.list_count).min(vals.len());
                let mut out = Vec::with_capacity(count);
                for (idx, v) in vals.iter().take(count).enumerate() {
                    let desc = cfg
                        .list_text
                        .get(idx)
                        .cloned()
                        .unwrap_or_else(|| v.clone());
                    out.push((v.clone(), desc));
                }
                Ok(out)
            }
            ConfigList::None => Ok(Vec::new()),
            ConfigList::Ints(_) => Err(VlcError::BadVar),
        }
    }

    /// Saves a snapshot of current configuration values (`config_SaveConfigFile`).
    pub fn save_config_file(&mut self, instance_key: &str) -> VlcResult<()> {
        let mut entries: Vec<(String, ModuleValue)> = self
            .items
            .iter()
            .map(|(k, v)| (k.clone(), v.value.clone()))
            .collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        self.saved_snapshots
            .insert(instance_key.to_owned(), entries);
        Ok(())
    }

    /// Returns the last saved snapshot for `instance_key`, if any.
    pub fn saved_snapshot(&self, instance_key: &str) -> Option<&[(String, ModuleValue)]> {
        self.saved_snapshots.get(instance_key).map(Vec::as_slice)
    }

    /// Resets all configuration items to their compile-time default (`config_ResetAll`).
    pub fn reset_all(&mut self) {
        for item in self.items.values_mut() {
            item.reset();
        }
    }

    /// Looks up a configuration item by name (`config_FindConfig`).
    pub fn find_config(&self, name: &str) -> Option<&ModuleConfig> {
        self.items.get(name)
    }

    /// Looks up a mutable configuration item by name.
    pub fn find_config_mut(&mut self, name: &str) -> Option<&mut ModuleConfig> {
        self.items.get_mut(name)
    }

    /// Gets the label string for a configuration item (`config_GetLabel`).
    pub fn get_label(&self, name: &str) -> Option<&str> {
        self.items.get(name).and_then(ModuleConfig::label)
    }

    /// Adds an interface module to the active extra-interface list (`config_AddIntf`).
    pub fn add_intf(&mut self, name: &str) {
        if !name.is_empty() && !self.interfaces.iter().any(|i| i == name) {
            self.interfaces.push(name.to_owned());
        }
    }

    /// Removes an interface module from the active extra-interface list (`config_RemoveIntf`).
    pub fn remove_intf(&mut self, name: &str) {
        self.interfaces.retain(|i| i != name);
    }

    /// Checks whether an interface module is present (`config_ExistIntf`).
    pub fn exist_intf(&self, name: &str) -> bool {
        self.interfaces.iter().any(|i| i == name)
    }
}

fn global_registry() -> &'static RwLock<ConfigRegistry> {
    static REGISTRY: OnceLock<RwLock<ConfigRegistry>> = OnceLock::new();
    REGISTRY.get_or_init(|| RwLock::new(ConfigRegistry::new()))
}

/// Registers a configuration item in the process-wide configuration registry.
pub fn config_register(item: ModuleConfig) {
    if let Ok(mut guard) = global_registry().write() {
        guard.register(item);
    }
}

/// Gets a configuration item type (`config_GetType`). Returns `0` if not found.
pub fn config_get_type(name: &str) -> i32 {
    global_registry()
        .read()
        .map(|g| g.get_type(name))
        .unwrap_or(0)
}

/// Gets an integer configuration item's value (`config_GetInt`).
pub fn config_get_int(name: &str) -> i64 {
    global_registry()
        .read()
        .map(|g| g.get_int(name))
        .unwrap_or(-1)
}

/// Sets an integer configuration item's value (`config_PutInt`).
pub fn config_put_int(name: &str, val: i64) {
    if let Ok(mut guard) = global_registry().write() {
        guard.put_int(name, val);
    }
}

/// Gets a floating point configuration item's value (`config_GetFloat`).
pub fn config_get_float(name: &str) -> f32 {
    global_registry()
        .read()
        .map(|g| g.get_float(name))
        .unwrap_or(-1.0)
}

/// Sets a floating point configuration item's value (`config_PutFloat`).
pub fn config_put_float(name: &str, val: f32) {
    if let Ok(mut guard) = global_registry().write() {
        guard.put_float(name, val);
    }
}

/// Gets a string configuration item's value (`config_GetPsz`).
pub fn config_get_psz(name: &str) -> Option<String> {
    global_registry()
        .read()
        .ok()
        .and_then(|g| g.get_psz(name))
}

/// Sets a string configuration item's value (`config_PutPsz`).
pub fn config_put_psz(name: &str, val: Option<&str>) {
    if let Ok(mut guard) = global_registry().write() {
        guard.put_psz(name, val);
    }
}

/// Enumerates integer configuration choices (`config_GetIntChoices`).
pub fn config_get_int_choices(name: &str) -> VlcResult<Vec<(i64, String)>> {
    let guard = global_registry()
        .read()
        .map_err(|_| VlcError::Generic("configuration lock poisoned".to_owned()))?;
    guard.get_int_choices(name)
}

/// Enumerates string configuration choices (`config_GetPszChoices`).
pub fn config_get_psz_choices(name: &str) -> VlcResult<Vec<(String, String)>> {
    let guard = global_registry()
        .read()
        .map_err(|_| VlcError::Generic("configuration lock poisoned".to_owned()))?;
    guard.get_psz_choices(name)
}

/// Saves configuration state for `instance_key` (`config_SaveConfigFile`).
pub fn config_save_config_file(instance_key: &str) -> VlcResult<()> {
    let mut guard = global_registry()
        .write()
        .map_err(|_| VlcError::Generic("configuration lock poisoned".to_owned()))?;
    guard.save_config_file(instance_key)
}

/// Resets all configuration items in the global registry (`config_ResetAll`).
pub fn config_reset_all() {
    if let Ok(mut guard) = global_registry().write() {
        guard.reset_all();
    }
}

/// Looks up a cloned snapshot of a configuration item by name (`config_FindConfig`).
pub fn config_find_config(name: &str) -> Option<ModuleConfig> {
    global_registry()
        .read()
        .ok()
        .and_then(|g| g.find_config(name).cloned())
}

/// Gets the label string for a configuration item (`config_GetLabel`).
pub fn config_get_label(name: &str) -> Option<String> {
    global_registry()
        .read()
        .ok()
        .and_then(|g| g.get_label(name).map(str::to_owned))
}

/// Adds an interface to the global configuration (`config_AddIntf`).
pub fn config_add_intf(name: &str) {
    if let Ok(mut guard) = global_registry().write() {
        guard.add_intf(name);
    }
}

/// Removes an interface from the global configuration (`config_RemoveIntf`).
pub fn config_remove_intf(name: &str) {
    if let Ok(mut guard) = global_registry().write() {
        guard.remove_intf(name);
    }
}

/// Checks whether an interface is registered in the global configuration (`config_ExistIntf`).
pub fn config_exist_intf(name: &str) -> bool {
    global_registry()
        .read()
        .map(|g| g.exist_intf(name))
        .unwrap_or(false)
}

/// Resolves an installation directory path (`config_GetSysPath`).
pub fn config_get_sys_path(dir: VlcSysDir, filename: Option<&str>) -> Option<String> {
    let base = match dir {
        VlcSysDir::PkgDataDir => std::env::var_os("VLC_DATA_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/usr/local/share/vlc")),
        VlcSysDir::PkgLibDir => std::env::var_os("VLC_LIB_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/usr/local/lib/vlc")),
        VlcSysDir::PkgLibexecDir => PathBuf::from("/usr/local/libexec/vlc"),
        VlcSysDir::PkgIncludeDirReserved | VlcSysDir::IncludeDirReserved => return None,
        VlcSysDir::SysDataDir => std::env::var_os("XDG_DATA_DIRS")
            .and_then(|v| {
                let s = v.to_string_lossy();
                s.split(':').next().filter(|p| !p.is_empty()).map(PathBuf::from)
            })
            .unwrap_or_else(|| PathBuf::from("/usr/local/share")),
        VlcSysDir::LibDir => PathBuf::from("/usr/local/lib"),
        VlcSysDir::LibexecDir => PathBuf::from("/usr/local/libexec"),
        VlcSysDir::LocaleDir => PathBuf::from("/usr/local/share/locale"),
    };

    let full = match filename {
        Some(name) if !name.is_empty() => base.join(name),
        _ => base,
    };
    Some(full.to_string_lossy().into_owned())
}

/// Resolves a user directory path (`config_GetUserDir`).
pub fn config_get_user_dir(dir: VlcUserDir) -> Option<String> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)?;

    let path = match dir {
        VlcUserDir::HomeDir => home,
        VlcUserDir::ConfigDir => std::env::var_os("XDG_CONFIG_HOME")
            .or_else(|| std::env::var_os("APPDATA"))
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"))
            .join("vlc"),
        VlcUserDir::UserDataDir => std::env::var_os("XDG_DATA_HOME")
            .or_else(|| std::env::var_os("APPDATA"))
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local").join("share"))
            .join("vlc"),
        VlcUserDir::CacheDir => std::env::var_os("XDG_CACHE_HOME")
            .or_else(|| std::env::var_os("LOCALAPPDATA"))
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".cache"))
            .join("vlc"),
        VlcUserDir::DesktopDir => std::env::var_os("XDG_DESKTOP_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("Desktop")),
        VlcUserDir::DownloadDir => std::env::var_os("XDG_DOWNLOAD_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("Downloads")),
        VlcUserDir::TemplatesDir => std::env::var_os("XDG_TEMPLATES_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("Templates")),
        VlcUserDir::PublicShareDir => std::env::var_os("XDG_PUBLICSHARE_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("Public")),
        VlcUserDir::DocumentsDir => std::env::var_os("XDG_DOCUMENTS_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("Documents")),
        VlcUserDir::MusicDir => std::env::var_os("XDG_MUSIC_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("Music")),
        VlcUserDir::PicturesDir => std::env::var_os("XDG_PICTURES_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("Pictures")),
        VlcUserDir::VideosDir => std::env::var_os("XDG_VIDEOS_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("Videos")),
        VlcUserDir::SnapshotsDir => std::env::var_os("XDG_PICTURES_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("Pictures")),
    };

    Some(path.to_string_lossy().into_owned())
}

/// Unescapes `\\`, `\'`, and `\"` sequences once (`config_StringUnescape`).
pub fn config_string_unescape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(&next) = chars.peek() {
                if next == '\\' || next == '\'' || next == '"' {
                    out.push(next);
                    chars.next();
                    continue;
                }
            }
        }
        out.push(c);
    }
    out
}

/// Optional wrapper around [`config_string_unescape`], preserving `None`.
pub fn config_string_unescape_opt(input: Option<&str>) -> Option<String> {
    input.map(config_string_unescape)
}

/// Escapes `'`, `"`, and `\` characters (`config_StringEscape`).
pub fn config_string_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        match c {
            '\\' | '\'' | '"' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

/// Optional wrapper around [`config_string_escape`], preserving `None`.
pub fn config_string_escape_opt(input: Option<&str>) -> Option<String> {
    input.map(config_string_escape)
}

/// Parses a `{option=*,option=*}` option block (`config_ChainParseOptions`).
///
/// Returns `(parsed_chain, remaining_slice)` where `remaining_slice` points past
/// the closing `}` (or the original slice if no `{...}` block was present).
pub fn config_chain_parse_options(opts: &str) -> (Option<Box<ConfigChain>>, &str) {
    let trimmed = opts.trim_start();
    if !trimmed.starts_with('{') {
        return (None, opts);
    }

    let mut rest = &trimmed[1..];
    let mut pairs: Vec<(String, Option<String>)> = Vec::new();

    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }
        if let Some(after_brace) = rest.strip_prefix('}') {
            rest = after_brace;
            break;
        }

        // Scan option name until '=', ',', or '}'.
        let mut name_end = rest.len();
        let mut sep: Option<char> = None;
        for (idx, ch) in rest.char_indices() {
            if ch == '=' || ch == ',' || ch == '}' {
                name_end = idx;
                sep = Some(ch);
                break;
            }
        }

        let name = rest[..name_end].trim();
        rest = &rest[name_end..];

        match sep {
            Some('=') => {
                rest = rest[1..].trim_start();
                let (val, after_val, closed) = parse_option_value(rest);
                rest = after_val;
                if !name.is_empty() {
                    pairs.push((name.to_owned(), Some(val)));
                }
                if closed {
                    break;
                }
            }
            Some(',') => {
                rest = &rest[1..];
                if !name.is_empty() {
                    pairs.push((name.to_owned(), None));
                }
            }
            Some('}') => {
                rest = &rest[1..];
                if !name.is_empty() {
                    pairs.push((name.to_owned(), None));
                }
                break;
            }
            _ => {
                if !name.is_empty() {
                    pairs.push((name.to_owned(), None));
                }
                break;
            }
        }
    }

    (ConfigChain::from_pairs(pairs), rest)
}

/// Parses a single option value (quoted or unquoted), returning
/// `(unescaped_value, remaining_slice_after_separator, hit_closing_brace)`.
fn parse_option_value(input: &str) -> (String, &str, bool) {
    let first = input.chars().next();
    if matches!(first, Some('\'') | Some('"')) {
        let quote = first.unwrap_or('"');
        let inner = &input[quote.len_utf8()..];
        let mut escaped = false;
        let mut end_idx = inner.len();
        let mut found_quote = false;
        for (idx, ch) in inner.char_indices() {
            if escaped {
                escaped = false;
                continue;
            }
            if ch == '\\' {
                escaped = true;
                continue;
            }
            if ch == quote {
                end_idx = idx;
                found_quote = true;
                break;
            }
        }
        let val = config_string_unescape(&inner[..end_idx]);
        let mut rest = if found_quote {
            &inner[end_idx + quote.len_utf8()..]
        } else {
            &inner[end_idx..]
        };
        rest = rest.trim_start();
        if let Some(after_comma) = rest.strip_prefix(',') {
            return (val, after_comma, false);
        }
        if let Some(after_brace) = rest.strip_prefix('}') {
            return (val, after_brace, true);
        }
        return (val, rest, false);
    }

    // Unquoted value: read up to unescaped ',' or '}' (respecting nested '{...}').
    let mut escaped = false;
    let mut brace_depth: usize = 0;
    let mut end_idx = input.len();
    let mut hit_sep: Option<char> = None;

    for (idx, ch) in input.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == '{' {
            brace_depth += 1;
        } else if ch == '}' {
            if brace_depth == 0 {
                end_idx = idx;
                hit_sep = Some('}');
                break;
            }
            brace_depth -= 1;
        } else if ch == ',' && brace_depth == 0 {
            end_idx = idx;
            hit_sep = Some(',');
            break;
        }
    }

    let val = config_string_unescape(input[..end_idx].trim_end());
    match hit_sep {
        Some(',') => (val, &input[end_idx + 1..], false),
        Some('}') => (val, &input[end_idx + 1..], true),
        _ => (val, &input[end_idx..], false),
    }
}

/// Parses `module{option=*,option=*}[:modulenext{...}]` (`config_ChainCreate`).
///
/// Returns `(module_name, parsed_options, next_module_slice)`.
pub fn config_chain_create(
    input: &str,
) -> (Option<String>, Option<Box<ConfigChain>>, Option<&str>) {
    let s = input.trim_start();
    if s.is_empty() {
        return (None, None, None);
    }

    if let Some(sep_idx) = s.find(['{', ':']) {
        let name = s[..sep_idx].trim_end();
        let mod_name = if name.is_empty() {
            None
        } else {
            Some(name.to_owned())
        };
        if s.as_bytes()[sep_idx] == b'{' {
            let (cfg, after_opts) = config_chain_parse_options(&s[sep_idx..]);
            let after = after_opts.trim_start();
            let next = after.strip_prefix(':').filter(|r| !r.is_empty());
            (mod_name, cfg, next)
        } else {
            let rem = &s[sep_idx + 1..];
            let next = if rem.is_empty() { None } else { Some(rem) };
            (mod_name, None, next)
        }
    } else {
        let name = s.trim_end();
        let mod_name = if name.is_empty() {
            None
        } else {
            Some(name.to_owned())
        };
        (mod_name, None, None)
    }
}

/// Releases a [`ConfigChain`] linked list (`config_ChainDestroy`).
pub fn config_chain_destroy(chain: Option<Box<ConfigChain>>) {
    drop(chain);
}

/// Duplicates a [`ConfigChain`] linked list (`config_ChainDuplicate`).
pub fn config_chain_duplicate(chain: Option<&ConfigChain>) -> Option<Box<ConfigChain>> {
    chain.map(|c| Box::new(c.clone()))
}

/// Creates option variables for `options` (with optional `prefix`) and applies
/// matching values from `chain` (`config_ChainParse`).
pub fn config_chain_parse(
    vars: &mut HashMap<String, VlcValue>,
    prefix: Option<&str>,
    options: &[&str],
    chain: Option<&ConfigChain>,
) {
    let pfx = prefix.unwrap_or("");
    for &opt in options {
        let full = format!("{pfx}{opt}");
        vars.entry(full).or_insert(VlcValue::Void);
    }

    let Some(head) = chain else {
        return;
    };

    for node in head.iter() {
        let matches_declared = options.is_empty() || options.iter().any(|&o| o == node.name);
        if matches_declared {
            let full = format!("{pfx}{}", node.name);
            let val = match &node.value {
                Some(v) => VlcValue::String(v.clone()),
                None => VlcValue::Bool(true),
            };
            vars.insert(full, val);
        } else if let Some(stripped) = node.name.strip_prefix("no-") {
            if node.value.is_none() && options.iter().any(|&o| o == stripped) {
                let full = format!("{pfx}{stripped}");
                vars.insert(full, VlcValue::Bool(false));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn string_escape_and_unescape_roundtrip() {
        let original = r#"hello 'world' "vlc" \path\"#;
        let escaped = config_string_escape(original);
        assert_eq!(escaped, r#"hello \'world\' \"vlc\" \\path\\"#);
        assert_eq!(config_string_unescape(&escaped), original);
        assert_eq!(config_string_escape_opt(None), None);
        assert_eq!(config_string_unescape_opt(None), None);
    }

    #[test]
    fn chain_create_and_parse_options_handles_quotes_and_next_module() {
        let spec = r#"transcode{vcodec=h264,vb=1500,title='a, \'b\'',deinterlace}:std{access=file,dst="out\"1.mp4"}"#;
        let (name1, cfg1, next1) = config_chain_create(spec);
        assert_eq!(name1.as_deref(), Some("transcode"));
        let cfg1_ref = cfg1.as_deref().expect("transcode options expected");
        assert_eq!(
            cfg1_ref.to_vec(),
            vec![
                ("vcodec", Some("h264")),
                ("vb", Some("1500")),
                ("title", Some("a, 'b'")),
                ("deinterlace", None),
            ]
        );

        let rest = next1.expect("expected next module");
        let (name2, cfg2, next2) = config_chain_create(rest);
        assert_eq!(name2.as_deref(), Some("std"));
        assert!(next2.is_none());
        let cfg2_ref = cfg2.as_deref().expect("std options expected");
        assert_eq!(
            cfg2_ref.to_vec(),
            vec![("access", Some("file")), ("dst", Some("out\"1.mp4"))]
        );
    }

    #[test]
    fn chain_duplicate_destroy_and_parse_into_vars() {
        let chain = ConfigChain::from_pairs([
            ("width", Some("1920".to_owned())),
            ("no-audio", None),
            ("ignored", Some("x".to_owned())),
        ]);
        let dup = config_chain_duplicate(chain.as_deref());
        assert_eq!(chain, dup);

        let mut vars = HashMap::new();
        config_chain_parse(
            &mut vars,
            Some("sout-"),
            &["width", "audio", "fps"],
            dup.as_deref(),
        );
        assert_eq!(
            vars.get("sout-width"),
            Some(&VlcValue::String("1920".to_owned()))
        );
        assert_eq!(vars.get("sout-audio"), Some(&VlcValue::Bool(false)));
        assert_eq!(vars.get("sout-fps"), Some(&VlcValue::Void));
        assert!(!vars.contains_key("sout-ignored"));

        config_chain_destroy(chain);
        config_chain_destroy(dup);
    }

    #[test]
    fn registry_crud_choices_label_reset_and_intf() {
        let mut reg = ConfigRegistry::new();
        reg.register(ModuleConfig {
            i_type: 0x60,
            psz_name: Some("verbose".to_owned()),
            psz_text: Some("Verbosity".to_owned()),
            psz_longtext: Some("Verbosity level (0,1,2)".to_owned()),
            value: ModuleValue::I(0),
            orig: ModuleValue::I(0),
            list_count: 2,
            list: ConfigList::Ints(vec![0, 2]),
            list_text: vec!["Quiet".to_owned(), "Debug".to_owned()],
            ..ModuleConfig::default()
        });
        reg.register(ModuleConfig {
            i_type: 0x80,
            psz_name: Some("sout".to_owned()),
            value: ModuleValue::Psz(Some("".to_owned())),
            orig: ModuleValue::Psz(None),
            ..ModuleConfig::default()
        });

        assert_eq!(reg.get_type("verbose"), 0x60);
        assert_eq!(reg.get_type("missing"), 0);
        assert_eq!(reg.get_label("verbose"), Some("Verbosity level (0,1,2)"));
        assert_eq!(reg.get_int("verbose"), 0);
        reg.put_int("verbose", 2);
        assert_eq!(reg.get_int("verbose"), 2);
        assert_eq!(reg.get_int("missing"), -1);

        // Empty string returns None per upstream contract.
        assert_eq!(reg.get_psz("sout"), None);
        reg.put_psz("sout", Some("file://out.ts"));
        assert_eq!(reg.get_psz("sout").as_deref(), Some("file://out.ts"));

        let choices = reg.get_int_choices("verbose").expect("choices");
        assert_eq!(
            choices,
            vec![(0, "Quiet".to_owned()), (2, "Debug".to_owned())]
        );

        reg.save_config_file("default").expect("save");
        assert!(reg.saved_snapshot("default").is_some());

        reg.reset_all();
        assert_eq!(reg.get_int("verbose"), 0);
        assert_eq!(reg.get_psz("sout"), None);

        reg.add_intf("http");
        reg.add_intf("http");
        assert!(reg.exist_intf("http"));
        reg.remove_intf("http");
        assert!(!reg.exist_intf("http"));
    }

    #[test]
    fn sys_and_user_dir_discriminants_and_paths() {
        assert_eq!(VlcUserDir::DesktopDir as u32, 0x80);
        assert_eq!(VlcUserDir::SnapshotsDir as u32, 0x88);
        assert_eq!(config_get_sys_path(VlcSysDir::IncludeDirReserved, None), None);
        let path = config_get_sys_path(VlcSysDir::LocaleDir, Some("vlc.mo"))
            .expect("locale path");
        assert!(path.ends_with("vlc.mo"));
    }
}
