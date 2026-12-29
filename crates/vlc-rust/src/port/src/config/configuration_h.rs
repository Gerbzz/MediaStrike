//! Pure-Rust port of `videolan/vlc` header `src/config/configuration.h`.
//!
//! Management of module configuration parameters, command-line scanning,
//! `vlcrc` persistence, sorting/lookup, locking, and platform directory
//! resolution.
//!
//! Upstream provenance:
//! - File: `src/config/configuration.h`
//! - Copyright (C) 2007 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::cell::RefCell;
use std::collections::HashMap;
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, RwLock};

use crate::prelude::*;

/// Default VLC configuration filename (`CONFIG_FILE`).
pub const CONFIG_FILE: &str = "vlcrc";

/// Configuration item type constants matching `vlc_plugin.h` / `vlc_configuration.h`.
pub const CONFIG_ITEM_FLOAT: u8 = 0x20;
pub const CONFIG_ITEM_INTEGER: u8 = 0x40;
pub const CONFIG_ITEM_RGB: u8 = 0x41;
pub const CONFIG_ITEM_BOOL: u8 = 0x60;
pub const CONFIG_ITEM_STRING: u8 = 0x80;
pub const CONFIG_ITEM_PASSWORD: u8 = 0x81;
pub const CONFIG_ITEM_KEY: u8 = 0x82;
pub const CONFIG_ITEM_MODULE: u8 = 0x84;
pub const CONFIG_ITEM_MODULE_CAT: u8 = 0x85;
pub const CONFIG_ITEM_MODULE_LIST: u8 = 0x86;
pub const CONFIG_ITEM_MODULE_LIST_CAT: u8 = 0x87;
pub const CONFIG_ITEM_LOADFILE: u8 = 0x8c;
pub const CONFIG_ITEM_SAVEFILE: u8 = 0x8d;
pub const CONFIG_ITEM_DIRECTORY: u8 = 0x8e;
pub const CONFIG_ITEM_FONT: u8 = 0x8f;

/// Returns the configuration item class (`CONFIG_CLASS(x)`).
pub const fn config_class(item_type: u8) -> u8 {
    item_type & !0x1f
}

/// Returns `true` if `item_type` is an actual configuration item rather than a UI hint (`CONFIG_ITEM(x)`).
pub const fn is_config_item(item_type: u8) -> bool {
    (item_type & !0x0f) != 0
}

/// Returns `true` if `item_type` holds an integer or boolean value (`IsConfigIntegerType`).
pub const fn is_config_integer_type(item_type: u8) -> bool {
    let cls = config_class(item_type);
    cls == CONFIG_ITEM_INTEGER || cls == CONFIG_ITEM_BOOL
}

/// Returns `true` if `item_type` holds a floating-point value (`IsConfigFloatType`).
pub const fn is_config_float_type(item_type: u8) -> bool {
    config_class(item_type) == CONFIG_ITEM_FLOAT
}

/// Returns `true` if `item_type` holds a string value (`IsConfigStringType`).
pub const fn is_config_string_type(item_type: u8) -> bool {
    config_class(item_type) == CONFIG_ITEM_STRING
}

/// User directory identifiers (`vlc_userdir_t` from `vlc_configuration.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VlcUserDir {
    Home = 0,
    Config = 1,
    UserData = 2,
    Cache = 3,
    Desktop = 0x80,
    Download = 0x81,
    Templates = 0x82,
    PublicShare = 0x83,
    Documents = 0x84,
    Music = 0x85,
    Pictures = 0x86,
    Videos = 0x87,
    Snapshots = 0x88,
}

/// C-compatible type alias for `vlc_userdir_t`.
pub type vlc_userdir_t = VlcUserDir;

/// Forward-declared plugin descriptor (`struct vlc_plugin_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlugin {
    pub name: String,
    pub path: Option<PathBuf>,
}

/// C-compatible type alias for `struct vlc_plugin_t`.
pub type vlc_plugin_t = VlcPlugin;

/// Value stored in a `module_config_t` (`module_value_t`).
#[derive(Debug, Clone, PartialEq)]
pub enum ModuleValue {
    Int(i64),
    Float(f32),
    Str(Option<String>),
}

impl Default for ModuleValue {
    fn default() -> Self {
        Self::Int(0)
    }
}

impl ModuleValue {
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_float(&self) -> Option<f32> {
        match self {
            Self::Float(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => s.as_deref(),
            _ => None,
        }
    }
}

/// C-compatible type alias for `module_value_t`.
pub type module_value_t = ModuleValue;

/// Suggested value list for a `module_config_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ModuleConfigList {
    #[default]
    Empty,
    Ints(Vec<i64>),
    Strings(Vec<String>),
}

/// Internal representation of a configuration item (`struct module_config_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleConfig {
    pub i_type: u8,
    pub psz_type: Option<String>,
    pub psz_name: String,
    pub psz_text: Option<String>,
    pub psz_longtext: Option<String>,
    pub value: ModuleValue,
    pub orig: ModuleValue,
    pub min: ModuleValue,
    pub max: ModuleValue,
    pub list: ModuleConfigList,
    pub list_text: Vec<String>,
}

/// C-compatible type alias for `struct module_config_t`.
pub type module_config_t = ModuleConfig;

impl ModuleConfig {
    /// Creates a new configuration item descriptor with sensible defaults.
    pub fn new(i_type: u8, name: impl Into<String>) -> Self {
        let default_val = if is_config_float_type(i_type) {
            ModuleValue::Float(0.0)
        } else if is_config_string_type(i_type) {
            ModuleValue::Str(None)
        } else {
            ModuleValue::Int(0)
        };
        let (min, max) = if is_config_integer_type(i_type) {
            (ModuleValue::Int(i64::MIN), ModuleValue::Int(i64::MAX))
        } else if is_config_float_type(i_type) {
            (ModuleValue::Float(0.0), ModuleValue::Float(0.0))
        } else {
            (ModuleValue::Str(None), ModuleValue::Str(None))
        };
        Self {
            i_type,
            psz_type: None,
            psz_name: name.into(),
            psz_text: None,
            psz_longtext: None,
            value: default_val.clone(),
            orig: default_val,
            min,
            max,
            list: ModuleConfigList::Empty,
            list_text: Vec::new(),
        }
    }

    /// Returns the preferred human-readable label (`config_GetLabel`).
    pub fn label(&self) -> Option<&str> {
        self.psz_longtext
            .as_deref()
            .or(self.psz_text.as_deref())
    }
}

/// Atomic/synchronized runtime value for `struct vlc_param`'s `value` union.
#[derive(Debug)]
pub struct VlcParamValue {
    i: AtomicI64,
    f_bits: AtomicU32,
    str_val: RwLock<Option<String>>,
}

impl Default for VlcParamValue {
    fn default() -> Self {
        Self {
            i: AtomicI64::new(0),
            f_bits: AtomicU32::new(0.0f32.to_bits()),
            str_val: RwLock::new(None),
        }
    }
}

impl VlcParamValue {
    pub fn from_int(v: i64) -> Self {
        Self {
            i: AtomicI64::new(v),
            f_bits: AtomicU32::new(0.0f32.to_bits()),
            str_val: RwLock::new(None),
        }
    }

    pub fn from_float(v: f32) -> Self {
        Self {
            i: AtomicI64::new(0),
            f_bits: AtomicU32::new(v.to_bits()),
            str_val: RwLock::new(None),
        }
    }

    pub fn from_str(v: Option<&str>) -> Self {
        let normalized = v.filter(|s| !s.is_empty()).map(str::to_owned);
        Self {
            i: AtomicI64::new(0),
            f_bits: AtomicU32::new(0.0f32.to_bits()),
            str_val: RwLock::new(normalized),
        }
    }

    pub fn get_int(&self) -> i64 {
        self.i.load(Ordering::Relaxed)
    }

    pub fn set_int(&self, v: i64) {
        self.i.store(v, Ordering::Relaxed);
    }

    pub fn get_float(&self) -> f32 {
        f32::from_bits(self.f_bits.load(Ordering::Relaxed))
    }

    pub fn set_float(&self, v: f32) {
        self.f_bits.store(v.to_bits(), Ordering::Relaxed);
    }

    pub fn get_str(&self) -> Option<String> {
        self.str_val
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn set_str(&self, value: Option<&str>) {
        let normalized = value.filter(|s| !s.is_empty()).map(str::to_owned);
        let mut guard = self.str_val.write().unwrap_or_else(|e| e.into_inner());
        *guard = normalized;
    }
}

/// Runtime module configuration parameter (`struct vlc_param`).
#[derive(Debug)]
pub struct VlcParam {
    pub value: VlcParamValue,
    pub owner: Option<VlcPlugin>,
    pub shortname: u8,
    pub internal: bool,
    pub unsaved: bool,
    pub safe: bool,
    pub obsolete: bool,
    pub item: RwLock<ModuleConfig>,
}

/// C-compatible type alias for `struct vlc_param`.
pub type vlc_param = VlcParam;

impl VlcParam {
    /// Constructs a `VlcParam` from an initialized `ModuleConfig`.
    pub fn from_item(item: ModuleConfig) -> Self {
        let value = match &item.value {
            ModuleValue::Int(i) => VlcParamValue::from_int(*i),
            ModuleValue::Float(f) => VlcParamValue::from_float(*f),
            ModuleValue::Str(s) => VlcParamValue::from_str(s.as_deref()),
        };
        Self {
            value,
            owner: None,
            shortname: 0,
            internal: false,
            unsaved: false,
            safe: false,
            obsolete: false,
            item: RwLock::new(item),
        }
    }

    /// Creates an integer parameter with optional bounds.
    pub fn new_int(name: impl Into<String>, default_val: i64, min: i64, max: i64) -> Self {
        let mut item = ModuleConfig::new(CONFIG_ITEM_INTEGER, name);
        item.orig = ModuleValue::Int(default_val);
        item.value = ModuleValue::Int(default_val);
        item.min = ModuleValue::Int(min);
        item.max = ModuleValue::Int(max);
        Self::from_item(item)
    }

    /// Creates a boolean parameter.
    pub fn new_bool(name: impl Into<String>, default_val: bool) -> Self {
        let v = i64::from(default_val);
        let mut item = ModuleConfig::new(CONFIG_ITEM_BOOL, name);
        item.orig = ModuleValue::Int(v);
        item.value = ModuleValue::Int(v);
        item.min = ModuleValue::Int(0);
        item.max = ModuleValue::Int(1);
        Self::from_item(item)
    }

    /// Creates a floating-point parameter with optional bounds (`min == max == 0.0` disables clamping).
    pub fn new_float(name: impl Into<String>, default_val: f32, min: f32, max: f32) -> Self {
        let mut item = ModuleConfig::new(CONFIG_ITEM_FLOAT, name);
        item.orig = ModuleValue::Float(default_val);
        item.value = ModuleValue::Float(default_val);
        item.min = ModuleValue::Float(min);
        item.max = ModuleValue::Float(max);
        Self::from_item(item)
    }

    /// Creates a string parameter.
    pub fn new_string(name: impl Into<String>, default_val: Option<&str>) -> Self {
        let normalized = default_val.filter(|s| !s.is_empty()).map(str::to_owned);
        let mut item = ModuleConfig::new(CONFIG_ITEM_STRING, name);
        item.orig = ModuleValue::Str(normalized.clone());
        item.value = ModuleValue::Str(normalized);
        Self::from_item(item)
    }

    /// Builder helper to mark this parameter safe for untrusted provisioning.
    pub fn with_safe(mut self, safe: bool) -> Self {
        self.safe = safe;
        self
    }

    /// Builder helper to assign a single-byte CLI short option (`shortname`).
    pub fn with_shortname(mut self, shortname: u8) -> Self {
        self.shortname = shortname;
        self
    }

    /// Builder helper to set internal/unsaved/obsolete flags.
    pub fn with_flags(mut self, internal: bool, unsaved: bool, obsolete: bool) -> Self {
        self.internal = internal;
        self.unsaved = unsaved;
        self.obsolete = obsolete;
        self
    }

    /// Builder helper to attach description text.
    pub fn with_description(
        self,
        text: impl Into<String>,
        longtext: Option<String>,
    ) -> Self {
        {
            let mut item = self.item.write().unwrap_or_else(|e| e.into_inner());
            item.psz_text = Some(text.into());
            item.psz_longtext = longtext;
        }
        self
    }

    /// Returns the configuration parameter name (`item.psz_name`).
    pub fn name(&self) -> String {
        self.item
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .psz_name
            .clone()
    }

    /// Returns the configuration item type (`item.i_type`).
    pub fn item_type(&self) -> u8 {
        self.item
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .i_type
    }

    /// Sets an integer or boolean value, clamping to `[min, max]`.
    pub fn set_int(&self, mut val: i64) -> VlcResult<()> {
        let mut item = self.item.write().unwrap_or_else(|e| e.into_inner());
        if !is_config_integer_type(item.i_type) {
            return Err(VlcError::BadVar);
        }
        if let (Some(min_i), Some(max_i)) = (item.min.as_int(), item.max.as_int()) {
            if val < min_i {
                val = min_i;
            }
            if val > max_i {
                val = max_i;
            }
        }
        self.value.set_int(val);
        item.value = ModuleValue::Int(val);
        Ok(())
    }

    /// Sets a float value, clamping to `[min, max]` unless `min == 0.0 && max == 0.0`.
    pub fn set_float(&self, mut val: f32) -> VlcResult<()> {
        let mut item = self.item.write().unwrap_or_else(|e| e.into_inner());
        if !is_config_float_type(item.i_type) {
            return Err(VlcError::BadVar);
        }
        if let (Some(min_f), Some(max_f)) = (item.min.as_float(), item.max.as_float()) {
            if !(min_f == 0.0 && max_f == 0.0) {
                if val < min_f {
                    val = min_f;
                } else if val > max_f {
                    val = max_f;
                }
            }
        }
        self.value.set_float(val);
        item.value = ModuleValue::Float(val);
        Ok(())
    }

    /// Sets a string value (`vlc_param_SetString`). Empty strings normalize to `None`.
    pub fn set_string(&self, value: Option<&str>) -> VlcResult<()> {
        let mut item = self.item.write().unwrap_or_else(|e| e.into_inner());
        if !is_config_string_type(item.i_type) {
            return Err(VlcError::BadVar);
        }
        let normalized = value.filter(|s| !s.is_empty()).map(str::to_owned);
        self.value.set_str(normalized.as_deref());
        item.value = ModuleValue::Str(normalized);
        Ok(())
    }

    /// Resets the parameter value back to `item.orig`.
    pub fn reset_to_default(&self) {
        let mut item = self.item.write().unwrap_or_else(|e| e.into_inner());
        match item.orig.clone() {
            ModuleValue::Int(i) => {
                self.value.set_int(i);
                item.value = ModuleValue::Int(i);
            }
            ModuleValue::Float(f) => {
                self.value.set_float(f);
                item.value = ModuleValue::Float(f);
            }
            ModuleValue::Str(s) => {
                self.value.set_str(s.as_deref());
                item.value = ModuleValue::Str(s);
            }
        }
    }

    /// Converts the current parameter value into a `VlcValue`.
    pub fn to_vlc_value(&self) -> VlcValue {
        let t = self.item_type();
        match config_class(t) {
            CONFIG_ITEM_BOOL => VlcValue::Bool(self.value.get_int() != 0),
            CONFIG_ITEM_INTEGER => VlcValue::Int(self.value.get_int()),
            CONFIG_ITEM_FLOAT => VlcValue::Float(self.value.get_float()),
            CONFIG_ITEM_STRING => VlcValue::String(self.value.get_str().unwrap_or_default()),
            _ => VlcValue::Void,
        }
    }
}

/// Early command-line flags detected by `config_CmdLineEarlyScan`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct EarlyScanOptions {
    pub config_file: Option<PathBuf>,
    pub ignore_config: bool,
    pub reset_config: bool,
    pub help: bool,
    pub full_help: bool,
    pub version: bool,
}

/// Configuration registry managing indexed `VlcParam` items and persistence state.
#[derive(Debug, Default)]
pub struct ConfigRegistry {
    params: Vec<Arc<VlcParam>>,
    sorted: Vec<(String, Arc<VlcParam>)>,
    is_sorted: bool,
    dirty: AtomicBool,
}

impl ConfigRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a parameter into the registry and marks the sorted index stale.
    pub fn register(&mut self, param: Arc<VlcParam>) {
        self.params.push(param);
        self.is_sorted = false;
    }

    /// Returns the number of registered parameters.
    pub fn len(&self) -> usize {
        self.params.len()
    }

    /// Returns `true` if no parameters are registered.
    pub fn is_empty(&self) -> bool {
        self.params.is_empty()
    }

    /// Returns whether configuration changes have occurred since the last save.
    pub fn is_dirty(&self) -> bool {
        self.dirty.load(Ordering::Acquire)
    }

    /// Explicitly sets or clears the dirty flag.
    pub fn set_dirty(&self, dirty: bool) {
        self.dirty.store(dirty, Ordering::Release);
    }

    /// Indexes configuration items by name for binary-search lookup (`config_SortConfig`).
    pub fn sort(&mut self) -> VlcResult<()> {
        let mut indexed: Vec<(String, Arc<VlcParam>)> = self
            .params
            .iter()
            .filter_map(|p| {
                let item = p.item.read().unwrap_or_else(|e| e.into_inner());
                if is_config_item(item.i_type) {
                    Some((item.psz_name.clone(), Arc::clone(p)))
                } else {
                    None
                }
            })
            .collect();
        indexed.sort_by(|a, b| a.0.cmp(&b.0));
        self.sorted = indexed;
        self.is_sorted = true;
        Ok(())
    }

    /// Clears the sorted lookup index (`config_UnsortConfig`).
    pub fn unsort(&mut self) {
        self.sorted.clear();
        self.is_sorted = false;
    }

    /// Looks up a parameter by name (`vlc_param_Find`).
    pub fn find(&self, name: &str) -> Option<Arc<VlcParam>> {
        if self.is_sorted {
            self.sorted
                .binary_search_by(|(k, _)| k.as_str().cmp(name))
                .ok()
                .map(|idx| Arc::clone(&self.sorted[idx].1))
        } else {
            self.params
                .iter()
                .find(|p| {
                    let item = p.item.read().unwrap_or_else(|e| e.into_inner());
                    is_config_item(item.i_type) && item.psz_name == name
                })
                .map(Arc::clone)
        }
    }

    /// Looks up a parameter by single-byte short option (`shortname`).
    pub fn find_by_shortname(&self, shortname: u8) -> Option<Arc<VlcParam>> {
        if shortname == 0 {
            return None;
        }
        self.params
            .iter()
            .find(|p| p.shortname == shortname && !p.obsolete)
            .map(Arc::clone)
    }

    /// Checks whether a named configuration option is marked safe for untrusted provisioning.
    pub fn is_safe(&self, name: &str) -> bool {
        self.find(name).is_some_and(|p| p.safe)
    }

    /// Parses a string value into an existing parameter, updating its runtime value.
    fn apply_string_value(&self, param: &VlcParam, raw: Option<&str>) -> VlcResult<()> {
        let item_type = param.item_type();
        match config_class(item_type) {
            CONFIG_ITEM_BOOL => {
                let b = match raw {
                    None => true,
                    Some(s) => parse_bool_str(s).ok_or_else(|| {
                        VlcError::InvalidArg(format!("invalid boolean value '{s}'"))
                    })?,
                };
                param.set_int(i64::from(b))?;
            }
            CONFIG_ITEM_INTEGER => {
                let s = raw.ok_or_else(|| {
                    VlcError::InvalidArg(format!("missing integer value for {}", param.name()))
                })?;
                let v = parse_int_radix(s).ok_or_else(|| {
                    VlcError::InvalidArg(format!("invalid integer value '{s}'"))
                })?;
                param.set_int(v)?;
            }
            CONFIG_ITEM_FLOAT => {
                let s = raw.ok_or_else(|| {
                    VlcError::InvalidArg(format!("missing float value for {}", param.name()))
                })?;
                let v: f32 = s.trim().parse().map_err(|_| {
                    VlcError::InvalidArg(format!("invalid float value '{s}'"))
                })?;
                param.set_float(v)?;
            }
            CONFIG_ITEM_STRING => {
                param.set_string(raw)?;
            }
            _ => return Err(VlcError::BadVar),
        }
        Ok(())
    }

    /// Parses command-line options (`config_LoadCmdLine`).
    ///
    /// Expects `args[0]` to be the program name (like C `argv`) when non-empty.
    /// Returns the index of the first non-option operand (MRL/input argument).
    pub fn load_cmd_line(&self, args: &[&str]) -> VlcResult<usize> {
        if args.is_empty() {
            return Ok(0);
        }

        let mut i = 1usize;
        while i < args.len() {
            let arg = args[i];
            if arg == "--" {
                return Ok(i + 1);
            }
            if !arg.starts_with('-') || arg == "-" {
                return Ok(i);
            }

            if let Some(long_opt) = arg.strip_prefix("--") {
                if let Some((name, val)) = long_opt.split_once('=') {
                    let param = self.find(name).ok_or_else(|| {
                        VlcError::NotFound(format!("unknown option --{name}"))
                    })?;
                    self.apply_string_value(&param, Some(val))?;
                    self.set_dirty(true);
                    i += 1;
                    continue;
                }

                // Handle `--no-<bool>` and `--no<bool>` negation forms.
                if let Some(param) = self.find(long_opt) {
                    if config_class(param.item_type()) == CONFIG_ITEM_BOOL {
                        param.set_int(1)?;
                    } else {
                        i += 1;
                        let val = args.get(i).copied().ok_or_else(|| {
                            VlcError::InvalidArg(format!("missing argument for --{long_opt}"))
                        })?;
                        self.apply_string_value(&param, Some(val))?;
                    }
                    self.set_dirty(true);
                    i += 1;
                    continue;
                }

                let negated = long_opt
                    .strip_prefix("no-")
                    .or_else(|| long_opt.strip_prefix("no"));
                if let Some(base_name) = negated {
                    if let Some(param) = self.find(base_name) {
                        if config_class(param.item_type()) == CONFIG_ITEM_BOOL {
                            param.set_int(0)?;
                            self.set_dirty(true);
                            i += 1;
                            continue;
                        }
                    }
                }

                return Err(VlcError::NotFound(format!("unknown option --{long_opt}")));
            }

            // Short option cluster `-x` or `-x value`.
            let short_bytes = &arg.as_bytes()[1..];
            let mut j = 0usize;
            while j < short_bytes.len() {
                let ch = short_bytes[j];
                let param = self.find_by_shortname(ch).ok_or_else(|| {
                    VlcError::NotFound(format!("unknown short option -{}", ch as char))
                })?;
                if config_class(param.item_type()) == CONFIG_ITEM_BOOL {
                    param.set_int(1)?;
                    self.set_dirty(true);
                    j += 1;
                } else {
                    let inline_rest = &arg[1 + j + 1..];
                    let val = if !inline_rest.is_empty() {
                        inline_rest
                    } else {
                        i += 1;
                        args.get(i).copied().ok_or_else(|| {
                            VlcError::InvalidArg(format!("missing argument for -{}", ch as char))
                        })?
                    };
                    self.apply_string_value(&param, Some(val))?;
                    self.set_dirty(true);
                    break;
                }
            }
            i += 1;
        }

        Ok(i)
    }

    /// Parses `vlcrc` INI-style text contents into registered parameters without marking dirty.
    pub fn parse_config_contents(&self, contents: &str) -> VlcResult<usize> {
        let mut applied = 0usize;
        for raw_line in contents.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with('[') {
                continue;
            }
            let Some((key, val)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            if key.is_empty() {
                continue;
            }
            if let Some(param) = self.find(key) {
                if param.unsaved || param.obsolete {
                    continue;
                }
                let val_trimmed = val.trim();
                self.apply_string_value(&param, Some(val_trimmed))?;
                applied += 1;
            }
        }
        Ok(applied)
    }

    /// Serializes registered persistent parameters into `vlcrc` text format.
    pub fn serialize_config(&self) -> String {
        let mut out = String::from("###\n### VLC configuration file\n###\n\n");
        for param in &self.params {
            if param.unsaved || param.obsolete || param.internal {
                continue;
            }
            let item = param.item.read().unwrap_or_else(|e| e.into_inner());
            if !is_config_item(item.i_type) {
                continue;
            }
            if let Some(desc) = item.label() {
                out.push_str(&format!("# {desc}\n"));
            }
            match config_class(item.i_type) {
                CONFIG_ITEM_BOOL => {
                    let cur = param.value.get_int();
                    let def = item.orig.as_int().unwrap_or(0);
                    if cur == def {
                        out.push('#');
                    }
                    out.push_str(&format!("{}={}\n\n", item.psz_name, i64::from(cur != 0)));
                }
                CONFIG_ITEM_INTEGER => {
                    let cur = param.value.get_int();
                    let def = item.orig.as_int().unwrap_or(0);
                    if cur == def {
                        out.push('#');
                    }
                    out.push_str(&format!("{}={}\n\n", item.psz_name, cur));
                }
                CONFIG_ITEM_FLOAT => {
                    let cur = param.value.get_float();
                    let def = item.orig.as_float().unwrap_or(0.0);
                    if (cur - def).abs() <= f32::EPSILON {
                        out.push('#');
                    }
                    out.push_str(&format!("{}={}\n\n", item.psz_name, cur));
                }
                CONFIG_ITEM_STRING => {
                    let cur = param.value.get_str();
                    let def = item.orig.as_str().map(str::to_owned);
                    if cur == def {
                        out.push('#');
                    }
                    out.push_str(&format!(
                        "{}={}\n\n",
                        item.psz_name,
                        cur.as_deref().unwrap_or("")
                    ));
                }
                _ => {}
            }
        }
        out
    }

    /// Formats help text for all visible configuration options (`config_PrintHelp`).
    pub fn format_help(&self, include_advanced: bool) -> String {
        let mut out = String::new();
        for param in &self.params {
            if param.internal && !include_advanced {
                continue;
            }
            if param.obsolete {
                continue;
            }
            let item = param.item.read().unwrap_or_else(|e| e.into_inner());
            if !is_config_item(item.i_type) {
                continue;
            }
            let short = if param.shortname != 0 {
                format!("-{}, ", param.shortname as char)
            } else {
                String::from("    ")
            };
            let desc = item.label().unwrap_or("");
            out.push_str(&format!("  {short}--{:<24} {desc}\n", item.psz_name));
        }
        out
    }

    /// Resets all parameters in the registry to their default (`orig`) values.
    pub fn reset_all(&self) {
        for param in &self.params {
            param.reset_to_default();
        }
        self.set_dirty(true);
    }
}

/// LibVLC instance configuration context (`libvlc_int_t` in `configuration.h`).
#[derive(Debug, Default)]
pub struct LibvlcInt {
    pub app_name: String,
    pub config_path: Option<PathBuf>,
    pub lib_dir: Option<PathBuf>,
    pub early_scan: EarlyScanOptions,
    pub help_output: String,
    pub registry: ConfigRegistry,
}

/// C-compatible type alias for `libvlc_int_t`.
pub type libvlc_int_t = LibvlcInt;

impl LibvlcInt {
    pub fn new(app_name: impl Into<String>) -> Self {
        Self {
            app_name: app_name.into(),
            ..Self::default()
        }
    }
}

/// Global configuration registry backing C-compatible free functions.
static GLOBAL_CONFIG: OnceLock<RwLock<ConfigRegistry>> = OnceLock::new();

fn global_config() -> &'static RwLock<ConfigRegistry> {
    GLOBAL_CONFIG.get_or_init(|| RwLock::new(ConfigRegistry::new()))
}

/// Global recursive-safe mutex wrapper backing `config_Lock` / `config_Unlock`.
static CONFIG_MUTEX: Mutex<()> = Mutex::new(());

struct HeldConfigLock {
    _guard: MutexGuard<'static, ()>,
    depth: usize,
}

thread_local! {
    static HELD_CONFIG_LOCK: RefCell<Option<HeldConfigLock>> = const { RefCell::new(None) };
}

/// Acquires the global configuration lock (`config_Lock`).
pub fn config_Lock() {
    HELD_CONFIG_LOCK.with(|cell| {
        let mut slot = cell.borrow_mut();
        if let Some(held) = slot.as_mut() {
            held.depth += 1;
        } else {
            let guard = CONFIG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            *slot = Some(HeldConfigLock {
                _guard: guard,
                depth: 1,
            });
        }
    });
}

/// Releases the global configuration lock (`config_Unlock`).
pub fn config_Unlock() {
    HELD_CONFIG_LOCK.with(|cell| {
        let mut slot = cell.borrow_mut();
        if let Some(held) = slot.as_mut() {
            if held.depth > 1 {
                held.depth -= 1;
            } else {
                *slot = None;
            }
        }
    });
}

/// Registers a parameter into the global configuration registry.
pub fn config_RegisterParam(param: Arc<VlcParam>) {
    let mut reg = global_config().write().unwrap_or_else(|e| e.into_inner());
    reg.register(param);
}

/// Looks up a configuration parameter by name (`vlc_param_Find`).
pub fn vlc_param_Find(name: &str) -> Option<Arc<VlcParam>> {
    let reg = global_config().read().unwrap_or_else(|e| e.into_inner());
    reg.find(name)
}

/// Sets a string parameter value (`vlc_param_SetString`).
pub fn vlc_param_SetString(param: &VlcParam, value: Option<&str>) -> VlcResult<()> {
    param.set_string(value)
}

/// Indexes global configuration items by name (`config_SortConfig`).
pub fn config_SortConfig() -> VlcResult<()> {
    let mut reg = global_config().write().unwrap_or_else(|e| e.into_inner());
    reg.sort()
}

/// Clears the global configuration lookup index (`config_UnsortConfig`).
pub fn config_UnsortConfig() {
    let mut reg = global_config().write().unwrap_or_else(|e| e.into_inner());
    reg.unsort();
}

/// Returns `true` if the named option is marked safe for untrusted playlists (`config_IsSafe`).
pub fn config_IsSafe(name: &str) -> bool {
    let reg = global_config().read().unwrap_or_else(|e| e.into_inner());
    reg.is_safe(name)
}

/// Releases/clears an array of configuration items (`config_Free`).
pub fn config_Free(params: &mut Vec<VlcParam>) {
    for param in params.iter_mut() {
        let mut item = param.item.write().unwrap_or_else(|e| e.into_inner());
        if is_config_string_type(item.i_type) {
            param.value.set_str(None);
            item.list = ModuleConfigList::Empty;
        }
        item.list_text.clear();
    }
    params.clear();
}

/// Performs an early pass over command-line arguments (`config_CmdLineEarlyScan`).
pub fn config_CmdLineEarlyScan(libvlc: &mut LibvlcInt, args: &[&str]) {
    let mut scan = EarlyScanOptions::default();
    let mut i = usize::from(!args.is_empty());
    while i < args.len() {
        let arg = args[i];
        if arg == "--" {
            break;
        }
        if let Some(cfg) = arg.strip_prefix("--config=") {
            if !cfg.is_empty() {
                scan.config_file = Some(PathBuf::from(cfg));
            }
        } else if arg == "--config" {
            if let Some(next) = args.get(i + 1) {
                scan.config_file = Some(PathBuf::from(next));
                i += 1;
            }
        } else if arg == "--ignore-config" {
            scan.ignore_config = true;
        } else if arg == "--no-ignore-config" {
            scan.ignore_config = false;
        } else if arg == "--reset-config" {
            scan.reset_config = true;
        } else if arg == "-h" || arg == "--help" {
            scan.help = true;
        } else if arg == "-H" || arg == "--full-help" || arg == "--longhelp" {
            scan.help = true;
            scan.full_help = true;
        } else if arg == "--version" {
            scan.version = true;
        }
        i += 1;
    }
    if let Some(ref path) = scan.config_file {
        libvlc.config_path = Some(path.clone());
    }
    libvlc.early_scan = scan;
}

/// Parses command-line options against `libvlc.registry` (`config_LoadCmdLine`).
pub fn config_LoadCmdLine(libvlc: &mut LibvlcInt, args: &[&str]) -> VlcResult<usize> {
    libvlc.registry.load_cmd_line(args)
}

/// Loads the configuration file (`vlcrc`) into `libvlc.registry` (`config_LoadConfigFile`).
pub fn config_LoadConfigFile(libvlc: &mut LibvlcInt) -> VlcResult<usize> {
    if libvlc.early_scan.ignore_config {
        return Ok(0);
    }
    if libvlc.early_scan.reset_config {
        libvlc.registry.reset_all();
    }

    let path = match &libvlc.config_path {
        Some(p) => p.clone(),
        None => platform_GetUserDir(VlcUserDir::Config)?.join(CONFIG_FILE),
    };

    match fs::read_to_string(&path) {
        Ok(contents) => libvlc.registry.parse_config_contents(&contents),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(0),
        Err(e) => Err(VlcError::Io(e.to_string())),
    }
}

/// Automatically saves modified configuration items to disk if dirty (`config_AutoSaveConfigFile`).
///
/// Mirrors VLC's atomic dirty-exchange pattern: clears `dirty` before writing, and
/// restores `dirty = true` on I/O failure so a subsequent attempt retries.
pub fn config_AutoSaveConfigFile(libvlc: &LibvlcInt) -> VlcResult<bool> {
    if !libvlc
        .registry
        .dirty
        .swap(false, Ordering::Acquire)
    {
        return Ok(false);
    }

    let path = match &libvlc.config_path {
        Some(p) => p.clone(),
        None => match platform_GetUserDir(VlcUserDir::Config) {
            Ok(dir) => dir.join(CONFIG_FILE),
            Err(e) => {
                libvlc.registry.dirty.store(true, Ordering::Release);
                return Err(e);
            }
        },
    };

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            if let Err(e) = fs::create_dir_all(parent) {
                libvlc.registry.dirty.store(true, Ordering::Release);
                return Err(VlcError::Io(e.to_string()));
            }
        }
    }

    let serialized = libvlc.registry.serialize_config();
    if let Err(e) = fs::write(&path, serialized) {
        libvlc.registry.dirty.store(true, Ordering::Release);
        return Err(VlcError::Io(e.to_string()));
    }

    Ok(true)
}

/// Formats CLI help if `--help` or `--full-help` was requested (`config_PrintHelp`).
pub fn config_PrintHelp(libvlc: &mut LibvlcInt) -> bool {
    if !libvlc.early_scan.help {
        return false;
    }
    libvlc.help_output = libvlc
        .registry
        .format_help(libvlc.early_scan.full_help);
    true
}

/// Gets the architecture-specific installation library directory (`config_GetLibDir`).
pub fn config_GetLibDir() -> VlcResult<PathBuf> {
    if let Ok(path) = env::var("VLC_LIB_PATH") {
        if !path.is_empty() {
            return Ok(PathBuf::from(path));
        }
    }
    if let Ok(path) = env::var("VLC_PLUGIN_PATH") {
        if !path.is_empty() {
            return Ok(PathBuf::from(path));
        }
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(parent) = exe.parent() {
            return Ok(parent.to_path_buf());
        }
    }
    if cfg!(windows) {
        Ok(PathBuf::from(r"C:\Program Files\VideoLAN\VLC"))
    } else {
        Ok(PathBuf::from("/usr/lib/vlc"))
    }
}

/// Resolves a user-specific standard directory (`platform_GetUserDir`).
pub fn platform_GetUserDir(dir: VlcUserDir) -> VlcResult<PathBuf> {
    let home = resolve_home_dir()?;
    let path = match dir {
        VlcUserDir::Home => home,
        VlcUserDir::Config => env::var_os("XDG_CONFIG_HOME")
            .or_else(|| env::var_os("APPDATA"))
            .filter(|v| !v.is_empty())
            .map(|base| PathBuf::from(base).join("vlc"))
            .unwrap_or_else(|| home.join(".config").join("vlc")),
        VlcUserDir::UserData => env::var_os("XDG_DATA_HOME")
            .or_else(|| env::var_os("APPDATA"))
            .filter(|v| !v.is_empty())
            .map(|base| PathBuf::from(base).join("vlc"))
            .unwrap_or_else(|| home.join(".local").join("share").join("vlc")),
        VlcUserDir::Cache => env::var_os("XDG_CACHE_HOME")
            .or_else(|| env::var_os("LOCALAPPDATA"))
            .filter(|v| !v.is_empty())
            .map(|base| PathBuf::from(base).join("vlc"))
            .unwrap_or_else(|| home.join(".cache").join("vlc")),
        VlcUserDir::Desktop => xdg_or_home("XDG_DESKTOP_DIR", &home, "Desktop"),
        VlcUserDir::Download => xdg_or_home("XDG_DOWNLOAD_DIR", &home, "Downloads"),
        VlcUserDir::Templates => xdg_or_home("XDG_TEMPLATES_DIR", &home, "Templates"),
        VlcUserDir::PublicShare => xdg_or_home("XDG_PUBLICSHARE_DIR", &home, "Public"),
        VlcUserDir::Documents => xdg_or_home("XDG_DOCUMENTS_DIR", &home, "Documents"),
        VlcUserDir::Music => xdg_or_home("XDG_MUSIC_DIR", &home, "Music"),
        VlcUserDir::Pictures => xdg_or_home("XDG_PICTURES_DIR", &home, "Pictures"),
        VlcUserDir::Videos => xdg_or_home("XDG_VIDEOS_DIR", &home, "Videos"),
        VlcUserDir::Snapshots => xdg_or_home("XDG_PICTURES_DIR", &home, "Pictures"),
    };
    Ok(path)
}

fn resolve_home_dir() -> VlcResult<PathBuf> {
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| VlcError::NotFound("home directory environment variable not set".into()))
}

fn xdg_or_home(env_key: &str, home: &Path, fallback_sub: &str) -> PathBuf {
    env::var_os(env_key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(fallback_sub))
}

fn parse_bool_str(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn parse_int_radix(s: &str) -> Option<i64> {
    let trimmed = s.trim();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        i64::from_str_radix(hex, 16).ok()
    } else {
        trimmed.parse::<i64>().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn param_type_and_string_normalization() {
        assert_eq!(CONFIG_FILE, "vlcrc");
        assert!(is_config_integer_type(CONFIG_ITEM_INTEGER));
        assert!(is_config_integer_type(CONFIG_ITEM_BOOL));
        assert!(is_config_float_type(CONFIG_ITEM_FLOAT));
        assert!(is_config_string_type(CONFIG_ITEM_STRING));
        assert!(is_config_string_type(CONFIG_ITEM_LOADFILE));

        let p = VlcParam::new_string("snapshot-path", Some("/tmp/snaps")).with_safe(true);
        assert_eq!(p.value.get_str().as_deref(), Some("/tmp/snaps"));
        assert!(p.safe);

        // Empty string clears the stored string to None, matching VLC's vlc_param_SetString.
        vlc_param_SetString(&p, Some("")).expect("string set");
        assert_eq!(p.value.get_str(), None);

        let int_p = VlcParam::new_int("verbose", 0, -1, 2);
        assert_eq!(
            vlc_param_SetString(&int_p, Some("bad")),
            Err(VlcError::BadVar)
        );
        int_p.set_int(99).expect("int clamp");
        assert_eq!(int_p.value.get_int(), 2);
    }

    #[test]
    fn registry_sort_lookup_and_safety() {
        let mut reg = ConfigRegistry::new();
        reg.register(Arc::new(VlcParam::new_int("zeta", 1, 0, 10)));
        reg.register(Arc::new(
            VlcParam::new_string("alpha", Some("ok")).with_safe(true),
        ));
        reg.register(Arc::new(VlcParam::new_bool("mid", false)));

        reg.sort().expect("sort succeeds");
        assert!(reg.is_safe("alpha"));
        assert!(!reg.is_safe("zeta"));
        assert!(!reg.is_safe("nonexistent"));
        assert_eq!(
            reg.find("alpha").and_then(|p| p.value.get_str()),
            Some("ok".to_string())
        );

        reg.unsort();
        assert_eq!(reg.find("zeta").map(|p| p.value.get_int()), Some(1));
    }

    #[test]
    fn cmdline_early_scan_and_option_parsing() {
        let mut libvlc = LibvlcInt::new("vlc-test");
        libvlc
            .registry
            .register(Arc::new(VlcParam::new_int("verbose", 0, 0, 3).with_shortname(b'v')));
        libvlc
            .registry
            .register(Arc::new(VlcParam::new_bool("audio", true)));
        libvlc
            .registry
            .register(Arc::new(VlcParam::new_string("snapshot-prefix", None)));

        config_CmdLineEarlyScan(
            &mut libvlc,
            &["vlc", "--config=/etc/vlcrc", "--full-help", "clip.mp4"],
        );
        assert_eq!(libvlc.config_path, Some(PathBuf::from("/etc/vlcrc")));
        assert!(libvlc.early_scan.help);
        assert!(libvlc.early_scan.full_help);
        assert!(config_PrintHelp(&mut libvlc));
        assert!(libvlc.help_output.contains("--verbose"));

        let first_mrl = config_LoadCmdLine(
            &mut libvlc,
            &[
                "vlc",
                "-v",
                "2",
                "--no-audio",
                "--snapshot-prefix=frame_",
                "movie.mkv",
            ],
        )
        .expect("cmdline parse succeeds");

        assert_eq!(first_mrl, 5);
        assert_eq!(
            libvlc.registry.find("verbose").map(|p| p.value.get_int()),
            Some(2)
        );
        assert_eq!(
            libvlc.registry.find("audio").map(|p| p.value.get_int()),
            Some(0)
        );
        assert_eq!(
            libvlc
                .registry
                .find("snapshot-prefix")
                .and_then(|p| p.value.get_str()),
            Some("frame_".to_string())
        );
    }

    #[test]
    fn vlcrc_parse_serialize_and_lock() {
        config_Lock();
        config_Lock();
        config_Unlock();
        config_Unlock();

        let mut reg = ConfigRegistry::new();
        reg.register(Arc::new(VlcParam::new_int("volume", 100, 0, 200)));
        reg.register(Arc::new(VlcParam::new_float("rate", 1.0, 0.25, 4.0)));
        reg.register(Arc::new(VlcParam::new_string("aout", None)));

        let parsed = reg
            .parse_config_contents(
                "# comment\n[core]\nvolume = 150\nrate = 1.5\naout = wasapi\nunknown = 123\n",
            )
            .expect("parse vlcrc");
        assert_eq!(parsed, 3);
        assert!(!reg.is_dirty());

        let dump = reg.serialize_config();
        assert!(dump.contains("volume=150"));
        assert!(dump.contains("rate=1.5"));
        assert!(dump.contains("aout=wasapi"));

        let mut owned = vec![VlcParam::new_string("temp", Some("abc"))];
        config_Free(&mut owned);
        assert!(owned.is_empty());
    }
}
