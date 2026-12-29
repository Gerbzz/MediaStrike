//! Plugins binary cache (`src/modules/cache.c`).
//!
//! Ported from `videolan/vlc` (`src/modules/cache.c`, ~728 LOC).
//!
//! Original provenance:
//! Copyright (C) 2001-2007 VLC authors and VideoLAN
//! Authors: Sam Hocevar, Ethan C. Baldridge, Hans-Peter Jansen, Gildas Bazin
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later.
//!
//! Provides binary serialization, validation, loading, atomic saving, and
//! path lookup for VLC plugin descriptors (`plugins.dat`).

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::prelude::*;

/// Cache format sub-version number (`CACHE_SUBVERSION_NUM`).
/// Incremented upstream whenever the binary cache layout changes.
pub const CACHE_SUBVERSION_NUM: u32 = 36;

/// Default plugins cache file name (`CACHE_NAME`).
pub const CACHE_NAME: &str = "plugins.dat";

/// Default package cache magic string (`"cache " PACKAGE_NAME " " PACKAGE_VERSION`).
pub const DEFAULT_CACHE_STRING: &str = "cache vlc 4.0.6";

/// Maximum serialized string byte length including trailing NUL (`vlc_cache_load_string`).
pub const MAX_CACHE_STRING_SIZE: usize = 16_384;

/// Maximum number of module shortcuts allowed per module (`MODULE_SHORTCUT_MAX`).
pub const MODULE_SHORTCUT_MAX: usize = 20;

/// Configuration hint and item type constants (`include/vlc_plugin.h`).
pub const CONFIG_HINT_CATEGORY: u8 = 0x02;
pub const CONFIG_SUBCATEGORY: u8 = 0x07;
pub const CONFIG_SECTION: u8 = 0x08;

pub const CONFIG_ITEM_FLOAT: u8 = 1 << 5;
pub const CONFIG_ITEM_INTEGER: u8 = 2 << 5;
pub const CONFIG_ITEM_RGB: u8 = CONFIG_ITEM_INTEGER | 0x01;
pub const CONFIG_ITEM_BOOL: u8 = 3 << 5;
pub const CONFIG_ITEM_STRING: u8 = 4 << 5;
pub const CONFIG_ITEM_PASSWORD: u8 = CONFIG_ITEM_STRING | 0x01;
pub const CONFIG_ITEM_KEY: u8 = CONFIG_ITEM_STRING | 0x02;
pub const CONFIG_ITEM_MODULE: u8 = CONFIG_ITEM_STRING | 0x04;
pub const CONFIG_ITEM_MODULE_CAT: u8 = CONFIG_ITEM_STRING | 0x05;
pub const CONFIG_ITEM_MODULE_LIST: u8 = CONFIG_ITEM_STRING | 0x06;
pub const CONFIG_ITEM_MODULE_LIST_CAT: u8 = CONFIG_ITEM_STRING | 0x07;
pub const CONFIG_ITEM_LOADFILE: u8 = CONFIG_ITEM_STRING | 0x0C;
pub const CONFIG_ITEM_SAVEFILE: u8 = CONFIG_ITEM_STRING | 0x0D;
pub const CONFIG_ITEM_DIRECTORY: u8 = CONFIG_ITEM_STRING | 0x0E;
pub const CONFIG_ITEM_FONT: u8 = CONFIG_ITEM_STRING | 0x0F;

/// Returns `true` if `item_type` belongs to the string configuration class (`IsConfigStringType`).
#[inline]
pub const fn is_config_string_type(item_type: u8) -> bool {
    (item_type & CONFIG_ITEM_STRING) != 0
}

/// Returns `true` if `item_type` belongs to the integer configuration class (`IsConfigIntegerType`).
#[inline]
pub const fn is_config_integer_type(item_type: u8) -> bool {
    (item_type & CONFIG_ITEM_INTEGER) != 0
}

/// Returns `true` if `item_type` is floating-point (`IsConfigFloatType`).
#[inline]
pub const fn is_config_float_type(item_type: u8) -> bool {
    item_type == CONFIG_ITEM_FLOAT
}

/// Returns `true` if `item_type` is a real configuration option rather than a hint (`CONFIG_ITEM`).
#[inline]
pub const fn is_config_item(item_type: u8) -> bool {
    (item_type & !0x0F) != 0
}

/// Configuration header validation parameters (`CACHE_STRING` + optional `DISTRO_VERSION`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheHeaderConfig {
    pub cache_string: String,
    pub distro_version: Option<String>,
    pub subversion: u32,
}

impl Default for CacheHeaderConfig {
    fn default() -> Self {
        Self {
            cache_string: DEFAULT_CACHE_STRING.to_string(),
            distro_version: None,
            subversion: CACHE_SUBVERSION_NUM,
        }
    }
}

impl CacheHeaderConfig {
    /// Creates a header configuration for a specific package name and version.
    pub fn for_package(package_name: &str, package_version: &str) -> Self {
        Self {
            cache_string: format!("cache {package_name} {package_version}"),
            distro_version: None,
            subversion: CACHE_SUBVERSION_NUM,
        }
    }

    /// Expected value of the header size marker stored right after `subversion`.
    pub fn expected_header_marker(&self) -> VlcResult<u32> {
        let distro_len = self.distro_version.as_deref().map_or(0, str::len);
        let total = self
            .cache_string
            .len()
            .checked_add(distro_len)
            .and_then(|n| n.checked_add(std::mem::size_of::<u32>()))
            .ok_or_else(|| VlcError::InvalidArg("cache header size overflow".into()))?;
        u32::try_from(total)
            .map_err(|_| VlcError::InvalidArg("cache header exceeds u32".into()))
    }
}

/// Value stored in a configuration option (`module_value_t`).
#[derive(Debug, Clone, PartialEq)]
pub enum ModuleValue {
    String(Option<String>),
    Int(i64),
    Float(f32),
}

impl Default for ModuleValue {
    fn default() -> Self {
        Self::Int(0)
    }
}

impl ModuleValue {
    fn to_wire_u64(&self) -> u64 {
        match self {
            Self::Int(v) => *v as u64,
            Self::Float(v) => v.to_bits() as u64,
            Self::String(_) => 0,
        }
    }

    fn from_wire_u64(raw: u64, is_float: bool) -> Self {
        if is_float {
            Self::Float(f32::from_bits(raw as u32))
        } else {
            Self::Int(raw as i64)
        }
    }
}

/// Suggested choice values for a configuration item (`module_config_t::list`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigChoices {
    Strings(Vec<String>),
    Ints(Vec<i32>),
}

impl Default for ConfigChoices {
    fn default() -> Self {
        Self::Ints(Vec::new())
    }
}

impl ConfigChoices {
    pub fn len(&self) -> usize {
        match self {
            Self::Strings(v) => v.len(),
            Self::Ints(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Public configuration item metadata (`struct module_config_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleConfig {
    pub i_type: u8,
    pub psz_type: Option<String>,
    pub psz_name: Option<String>,
    pub psz_text: Option<String>,
    pub psz_longtext: Option<String>,
    pub value: ModuleValue,
    pub orig: ModuleValue,
    pub min: ModuleValue,
    pub max: ModuleValue,
    pub list_count: u16,
    pub list: ConfigChoices,
    pub list_text: Vec<String>,
}

impl Default for ModuleConfig {
    fn default() -> Self {
        Self {
            i_type: 0,
            psz_type: None,
            psz_name: None,
            psz_text: None,
            psz_longtext: None,
            value: ModuleValue::default(),
            orig: ModuleValue::default(),
            min: ModuleValue::default(),
            max: ModuleValue::default(),
            list_count: 0,
            list: ConfigChoices::default(),
            list_text: Vec::new(),
        }
    }
}

/// Internal parameter wrapper (`struct vlc_param`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcParam {
    pub current_value: ModuleValue,
    pub shortname: u8,
    pub internal: bool,
    pub unsaved: bool,
    pub safe: bool,
    pub obsolete: bool,
    pub item: ModuleConfig,
}

/// Plugin configuration table (`vlc_plugin_t::conf`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcPluginConf {
    pub params: Vec<VlcParam>,
    pub count: usize,
    pub booleans: usize,
}

impl VlcPluginConf {
    /// Recomputes `count` and `booleans` from `params`.
    pub fn recompute_counts(&mut self) {
        self.count = 0;
        self.booleans = 0;
        for param in &self.params {
            let t = param.item.i_type;
            if is_config_item(t) {
                self.count += 1;
                if t == CONFIG_ITEM_BOOL {
                    self.booleans += 1;
                }
            }
        }
    }
}

/// Cached descriptor for a single VLC module (`struct module_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcModule {
    pub psz_shortname: Option<String>,
    pub psz_longname: Option<String>,
    pub psz_help: Option<String>,
    pub psz_help_html: Option<String>,
    pub shortcuts: Vec<String>,
    pub activate_name: Option<String>,
    pub deactivate_name: Option<String>,
    pub psz_capability: Option<String>,
    pub i_score: i32,
}

/// Cached descriptor for a dynamically loadable VLC plugin (`vlc_plugin_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcPlugin {
    pub modules: Vec<VlcModule>,
    pub conf: VlcPluginConf,
    pub textdomain: Option<String>,
    pub abspath: Option<String>,
    pub path: String,
    pub unloadable: bool,
    pub mtime: i64,
    pub size: u64,
}

/// Cursor-based binary reader mirroring `block_t` decoding in `cache.c`.
struct CacheReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> CacheReader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    fn read_bytes(&mut self, len: usize) -> VlcResult<&'a [u8]> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| VlcError::InvalidArg("cache read offset overflow".into()))?;
        if end > self.buf.len() {
            return Err(VlcError::Eof);
        }
        let slice = &self.buf[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn load_u8(&mut self) -> VlcResult<u8> {
        Ok(self.read_bytes(1)?[0])
    }

    fn load_bool(&mut self) -> VlcResult<bool> {
        match self.load_u8()? {
            0 => Ok(false),
            1 => Ok(true),
            b => Err(VlcError::InvalidArg(format!("invalid cache boolean byte: {b}"))),
        }
    }

    fn load_u16(&mut self) -> VlcResult<u16> {
        let b = self.read_bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn load_u32(&mut self) -> VlcResult<u32> {
        let b = self.read_bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn load_i32(&mut self) -> VlcResult<i32> {
        let b = self.read_bytes(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn load_i64(&mut self) -> VlcResult<i64> {
        let b = self.read_bytes(8)?;
        Ok(i64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
    }

    fn load_u64(&mut self) -> VlcResult<u64> {
        let b = self.read_bytes(8)?;
        Ok(u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
    }

    /// Mirrors `vlc_cache_load_align`.
    fn load_align(&mut self, align: usize) -> VlcResult<()> {
        if align == 0 {
            return Err(VlcError::InvalidArg("alignment must be non-zero".into()));
        }
        let rem = self.pos % align;
        if rem == 0 {
            return Ok(());
        }
        let skip = align - rem;
        let _ = self.read_bytes(skip)?;
        Ok(())
    }

    /// Mirrors `vlc_cache_load_string`.
    fn load_string(&mut self) -> VlcResult<Option<String>> {
        let size = self.load_u16()? as usize;
        if size > MAX_CACHE_STRING_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "cache string length {size} exceeds {MAX_CACHE_STRING_SIZE}"
            )));
        }
        if size == 0 {
            return Ok(None);
        }
        let raw = self.read_bytes(size)?;
        if raw[size - 1] != 0 {
            return Err(VlcError::InvalidArg(
                "cache string missing trailing NUL byte".into(),
            ));
        }
        let text = std::str::from_utf8(&raw[..size - 1])
            .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 in cache string: {e}")))?;
        Ok(Some(text.to_string()))
    }

    /// Mirrors `vlc_cache_load_array` for `i32` choice lists.
    fn load_i32_array(&mut self, count: usize) -> VlcResult<Vec<i32>> {
        if count == 0 {
            return Ok(Vec::new());
        }
        let total_bytes = count
            .checked_mul(std::mem::size_of::<i32>())
            .ok_or_else(|| VlcError::InvalidArg("cache array size overflow".into()))?;
        if self.remaining() < total_bytes {
            return Err(VlcError::Eof);
        }
        let mut out = Vec::with_capacity(count);
        for _ in 0..count {
            out.push(self.load_i32()?);
        }
        Ok(out)
    }
}

/// Binary writer mirroring `FILE *` serialization in `cache.c`.
struct CacheWriter {
    buf: Vec<u8>,
}

impl CacheWriter {
    fn new() -> Self {
        Self { buf: Vec::new() }
    }

    fn save_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    fn save_bool(&mut self, v: bool) {
        self.buf.push(u8::from(v));
    }

    fn save_u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn save_u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn save_i32(&mut self, v: i32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn save_i64(&mut self, v: i64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn save_u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    /// Mirrors `CacheSaveAlign`.
    fn save_align(&mut self, align: usize) -> VlcResult<()> {
        if align == 0 {
            return Err(VlcError::InvalidArg("alignment must be non-zero".into()));
        }
        let rem = self.buf.len() % align;
        if rem != 0 {
            let skip = align - rem;
            self.buf.resize(self.buf.len() + skip, 0);
        }
        Ok(())
    }

    /// Mirrors `CacheSaveString`.
    fn save_string(&mut self, s: Option<&str>) -> VlcResult<()> {
        match s {
            None => {
                self.save_u16(0);
                Ok(())
            }
            Some(text) => {
                let len_with_nul = text
                    .len()
                    .checked_add(1)
                    .ok_or_else(|| VlcError::InvalidArg("string length overflow".into()))?;
                if len_with_nul > MAX_CACHE_STRING_SIZE {
                    return Err(VlcError::InvalidArg(format!(
                        "string length {len_with_nul} exceeds {MAX_CACHE_STRING_SIZE}"
                    )));
                }
                self.save_u16(len_with_nul as u16);
                self.buf.extend_from_slice(text.as_bytes());
                self.buf.push(0);
                Ok(())
            }
        }
    }
}

fn load_config(reader: &mut CacheReader<'_>) -> VlcResult<VlcParam> {
    let i_type = reader.load_u8()?;
    let shortname = reader.load_u8()?;
    let internal = reader.load_bool()?;
    let unsaved = reader.load_bool()?;
    let safe = reader.load_bool()?;
    let obsolete = reader.load_bool()?;
    let psz_type = reader.load_string()?;
    let psz_name = reader.load_string()?;
    let psz_text = reader.load_string()?;
    let psz_longtext = reader.load_string()?;
    let list_count = reader.load_u16()?;

    let (orig, min, max, value, current_value, list) = if is_config_string_type(i_type) {
        let orig_str = reader.load_string()?;
        let mut strings = Vec::with_capacity(list_count as usize);
        for _ in 0..list_count {
            // Upstream maps NULL string list entries to an empty string.
            strings.push(reader.load_string()?.unwrap_or_default());
        }
        let orig_val = ModuleValue::String(orig_str);
        (
            orig_val.clone(),
            ModuleValue::default(),
            ModuleValue::default(),
            orig_val.clone(),
            orig_val,
            ConfigChoices::Strings(strings),
        )
    } else {
        let is_float = is_config_float_type(i_type);
        let orig = ModuleValue::from_wire_u64(reader.load_u64()?, is_float);
        let min = ModuleValue::from_wire_u64(reader.load_u64()?, is_float);
        let max = ModuleValue::from_wire_u64(reader.load_u64()?, is_float);

        if list_count > 0 {
            reader.load_align(std::mem::align_of::<i32>())?;
        }
        let ints = reader.load_i32_array(list_count as usize)?;
        (
            orig.clone(),
            min,
            max,
            orig.clone(),
            orig,
            ConfigChoices::Ints(ints),
        )
    };

    let mut list_text = Vec::with_capacity(list_count as usize);
    for _ in 0..list_count {
        // Upstream maps NULL list_text entries to an empty string.
        list_text.push(reader.load_string()?.unwrap_or_default());
    }

    Ok(VlcParam {
        current_value,
        shortname,
        internal,
        unsaved,
        safe,
        obsolete,
        item: ModuleConfig {
            i_type,
            psz_type,
            psz_name,
            psz_text,
            psz_longtext,
            value,
            orig,
            min,
            max,
            list_count,
            list,
            list_text,
        },
    })
}

fn load_plugin_config(reader: &mut CacheReader<'_>) -> VlcResult<VlcPluginConf> {
    let lines = reader.load_u16()? as usize;
    let mut conf = VlcPluginConf {
        params: Vec::with_capacity(lines),
        count: 0,
        booleans: 0,
    };

    for _ in 0..lines {
        let param = load_config(reader)?;
        let item_type = param.item.i_type;
        if is_config_item(item_type) {
            conf.count += 1;
            if item_type == CONFIG_ITEM_BOOL {
                conf.booleans += 1;
            }
        }
        conf.params.push(param);
    }

    Ok(conf)
}

fn load_module(reader: &mut CacheReader<'_>) -> VlcResult<VlcModule> {
    let psz_shortname = reader.load_string()?;
    let psz_longname = reader.load_string()?;
    let psz_help = reader.load_string()?;
    let psz_help_html = reader.load_string()?;

    let i_shortcuts = reader.load_u32()? as usize;
    if i_shortcuts > MODULE_SHORTCUT_MAX {
        return Err(VlcError::InvalidArg(format!(
            "module shortcut count {i_shortcuts} exceeds {MODULE_SHORTCUT_MAX}"
        )));
    }

    let mut shortcuts = Vec::with_capacity(i_shortcuts);
    for _ in 0..i_shortcuts {
        shortcuts.push(reader.load_string()?.unwrap_or_default());
    }

    let activate_name = reader.load_string()?;
    let deactivate_name = reader.load_string()?;
    let psz_capability = reader.load_string()?;
    let i_score = reader.load_i32()?;

    Ok(VlcModule {
        psz_shortname,
        psz_longname,
        psz_help,
        psz_help_html,
        shortcuts,
        activate_name,
        deactivate_name,
        psz_capability,
        i_score,
    })
}

fn load_plugin(reader: &mut CacheReader<'_>) -> VlcResult<VlcPlugin> {
    let modules_count = reader.load_u32()? as usize;
    let mut modules = Vec::with_capacity(modules_count);
    for _ in 0..modules_count {
        modules.push(load_module(reader)?);
    }

    let conf = load_plugin_config(reader)?;
    let textdomain = reader.load_string()?;
    let path = reader
        .load_string()?
        .ok_or_else(|| VlcError::InvalidArg("cached plugin missing relative path".into()))?;
    let unloadable = reader.load_bool()?;
    let mtime = reader.load_i64()?;
    let size = reader.load_u64()?;

    Ok(VlcPlugin {
        modules,
        conf,
        textdomain,
        abspath: None,
        path,
        unloadable,
        mtime,
        size,
    })
}

fn save_config(writer: &mut CacheWriter, param: &VlcParam) -> VlcResult<()> {
    let cfg = &param.item;
    writer.save_u8(cfg.i_type);
    writer.save_u8(param.shortname);
    writer.save_bool(param.internal);
    writer.save_bool(param.unsaved);
    writer.save_bool(param.safe);
    writer.save_bool(param.obsolete);
    writer.save_string(cfg.psz_type.as_deref())?;
    writer.save_string(cfg.psz_name.as_deref())?;
    writer.save_string(cfg.psz_text.as_deref())?;
    writer.save_string(cfg.psz_longtext.as_deref())?;

    let list_count = match &cfg.list {
        ConfigChoices::Strings(v) => v.len(),
        ConfigChoices::Ints(v) => v.len(),
    };
    if cfg.list_text.len() != list_count {
        return Err(VlcError::InvalidArg(
            "config list_text length does not match choices length".into(),
        ));
    }
    let count_u16 = u16::try_from(list_count)
        .map_err(|_| VlcError::InvalidArg("config list_count exceeds u16".into()))?;
    writer.save_u16(count_u16);

    if is_config_string_type(cfg.i_type) {
        let orig_str = match &cfg.orig {
            ModuleValue::String(s) => s.as_deref(),
            _ => None,
        };
        writer.save_string(orig_str)?;
        if let ConfigChoices::Strings(items) = &cfg.list {
            for s in items {
                writer.save_string(Some(s.as_str()))?;
            }
        } else {
            return Err(VlcError::BadVar);
        }
    } else {
        writer.save_u64(cfg.orig.to_wire_u64());
        writer.save_u64(cfg.min.to_wire_u64());
        writer.save_u64(cfg.max.to_wire_u64());

        if count_u16 > 0 {
            writer.save_align(std::mem::align_of::<i32>())?;
        }
        if let ConfigChoices::Ints(items) = &cfg.list {
            for &val in items {
                writer.save_i32(val);
            }
        } else {
            return Err(VlcError::BadVar);
        }
    }

    for text in &cfg.list_text {
        writer.save_string(Some(text.as_str()))?;
    }

    Ok(())
}

fn save_module_config(writer: &mut CacheWriter, plugin: &VlcPlugin) -> VlcResult<()> {
    let lines = u16::try_from(plugin.conf.params.len())
        .map_err(|_| VlcError::InvalidArg("plugin config parameter count exceeds u16".into()))?;
    writer.save_u16(lines);

    for param in &plugin.conf.params {
        save_config(writer, param)?;
    }
    Ok(())
}

fn save_module(writer: &mut CacheWriter, module: &VlcModule) -> VlcResult<()> {
    if module.shortcuts.len() > MODULE_SHORTCUT_MAX {
        return Err(VlcError::InvalidArg(format!(
            "module shortcut count {} exceeds {MODULE_SHORTCUT_MAX}",
            module.shortcuts.len()
        )));
    }

    writer.save_string(module.psz_shortname.as_deref())?;
    writer.save_string(module.psz_longname.as_deref())?;
    writer.save_string(module.psz_help.as_deref())?;
    writer.save_string(module.psz_help_html.as_deref())?;
    writer.save_u32(module.shortcuts.len() as u32);

    for shortcut in &module.shortcuts {
        writer.save_string(Some(shortcut.as_str()))?;
    }

    writer.save_string(module.activate_name.as_deref())?;
    writer.save_string(module.deactivate_name.as_deref())?;
    writer.save_string(module.psz_capability.as_deref())?;
    writer.save_i32(module.i_score);
    Ok(())
}

/// Serializes plugin descriptors into the VLC binary cache format (`CacheSaveBank`).
pub fn cache_save_bank_with_header(
    entries: &[&VlcPlugin],
    header: &CacheHeaderConfig,
) -> VlcResult<Vec<u8>> {
    let mut writer = CacheWriter::new();

    writer.buf.extend_from_slice(header.cache_string.as_bytes());
    if let Some(distro) = &header.distro_version {
        writer.buf.extend_from_slice(distro.as_bytes());
    }

    writer.save_u32(header.subversion);

    let marker = u32::try_from(writer.buf.len())
        .map_err(|_| VlcError::InvalidArg("cache header offset exceeds u32".into()))?;
    writer.save_u32(marker);

    for plugin in entries {
        let count = u32::try_from(plugin.modules.len())
            .map_err(|_| VlcError::InvalidArg("plugin module count exceeds u32".into()))?;
        writer.save_u32(count);

        for module in &plugin.modules {
            save_module(&mut writer, module)?;
        }

        save_module_config(&mut writer, plugin)?;

        writer.save_string(plugin.textdomain.as_deref())?;
        writer.save_string(Some(plugin.path.as_str()))?;
        writer.save_bool(plugin.unloadable);
        writer.save_i64(plugin.mtime);
        writer.save_u64(plugin.size);
    }

    Ok(writer.buf)
}

/// Serializes plugin descriptors using the default `CacheHeaderConfig`.
pub fn cache_save_bank(entries: &[&VlcPlugin]) -> VlcResult<Vec<u8>> {
    cache_save_bank_with_header(entries, &CacheHeaderConfig::default())
}

/// Parses and validates a binary plugins cache buffer (`vlc_cache_load` core logic).
pub fn vlc_cache_load_bytes(
    data: &[u8],
    dir: Option<&Path>,
    header: &CacheHeaderConfig,
) -> VlcResult<Vec<VlcPlugin>> {
    let mut reader = CacheReader::new(data);

    let expected_magic = header.cache_string.as_bytes();
    let magic = reader.read_bytes(expected_magic.len())?;
    if magic != expected_magic {
        return Err(VlcError::InvalidArg(
            "this doesn't look like a valid plugins cache".into(),
        ));
    }

    if let Some(distro) = &header.distro_version {
        let expected_distro = distro.as_bytes();
        let got_distro = reader.read_bytes(expected_distro.len())?;
        if got_distro != expected_distro {
            return Err(VlcError::InvalidArg(
                "plugins cache distribution version mismatch".into(),
            ));
        }
    }

    let subversion = reader.load_u32()?;
    if subversion != header.subversion {
        return Err(VlcError::InvalidArg(
            "this doesn't look like a valid plugins cache (corrupted header)".into(),
        ));
    }

    let marker = reader.load_u32()?;
    let expected_marker = header.expected_header_marker()?;
    if marker != expected_marker {
        return Err(VlcError::InvalidArg(
            "this doesn't look like a valid plugins cache (corrupted header)".into(),
        ));
    }

    let mut plugins = Vec::new();
    while reader.remaining() > 0 {
        let mut plugin = load_plugin(&mut reader)?;
        if let Some(base_dir) = dir {
            let joined: PathBuf = base_dir.join(&plugin.path);
            plugin.abspath = Some(joined.to_string_lossy().into_owned());
        }
        plugins.push(plugin);
    }

    Ok(plugins)
}

/// Loads a plugins cache file (`plugins.dat`) from `dir` (`vlc_cache_load`).
pub fn vlc_cache_load(dir: &Path) -> VlcResult<Vec<VlcPlugin>> {
    vlc_cache_load_with_header(dir, &CacheHeaderConfig::default())
}

/// Loads a plugins cache file (`plugins.dat`) from `dir` with an explicit header config.
pub fn vlc_cache_load_with_header(
    dir: &Path,
    header: &CacheHeaderConfig,
) -> VlcResult<Vec<VlcPlugin>> {
    let cache_path = dir.join(CACHE_NAME);
    let bytes = fs::read(&cache_path)
        .map_err(|e| VlcError::Io(format!("cannot read {}: {e}", cache_path.display())))?;
    vlc_cache_load_bytes(&bytes, Some(dir), header)
}

/// Atomically saves the plugins cache file (`plugins.dat`) in `dir` (`CacheSave`).
pub fn cache_save(dir: &Path, entries: &[&VlcPlugin]) -> VlcResult<()> {
    cache_save_with_header(dir, entries, &CacheHeaderConfig::default())
}

/// Atomically saves the plugins cache file (`plugins.dat`) in `dir` with an explicit header config.
pub fn cache_save_with_header(
    dir: &Path,
    entries: &[&VlcPlugin],
    header: &CacheHeaderConfig,
) -> VlcResult<()> {
    let bytes = cache_save_bank_with_header(entries, header)?;
    let filename = dir.join(CACHE_NAME);
    let pid = std::process::id();
    let tmpname = dir.join(format!("{CACHE_NAME}.{pid}"));

    let write_res = (|| -> std::io::Result<()> {
        let mut file = File::create(&tmpname)?;
        file.write_all(&bytes)?;
        file.flush()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmpname);
        return Err(VlcError::Io(format!(
            "cannot write {}: {err}",
            tmpname.display()
        )));
    }

    if cfg!(windows) && filename.exists() {
        let _ = fs::remove_file(&filename);
    }

    if let Err(err) = fs::rename(&tmpname, &filename) {
        let _ = fs::remove_file(&tmpname);
        return Err(VlcError::Io(format!(
            "cannot replace {}: {err}",
            filename.display()
        )));
    }

    Ok(())
}

/// Looks up and removes a plugin matching `path` from the loaded cache (`vlc_cache_lookup`).
pub fn vlc_cache_lookup(cache: &mut Vec<VlcPlugin>, path: &str) -> Option<VlcPlugin> {
    let idx = cache.iter().position(|p| p.path == path)?;
    Some(cache.remove(idx))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_plugin() -> VlcPlugin {
        let mut conf = VlcPluginConf::default();
        conf.params.push(VlcParam {
            current_value: ModuleValue::Int(42),
            shortname: b'x',
            internal: false,
            unsaved: false,
            safe: true,
            obsolete: false,
            item: ModuleConfig {
                i_type: CONFIG_ITEM_INTEGER,
                psz_type: None,
                psz_name: Some("sample-int".into()),
                psz_text: Some("Sample integer".into()),
                psz_longtext: Some("Detailed description".into()),
                value: ModuleValue::Int(42),
                orig: ModuleValue::Int(42),
                min: ModuleValue::Int(0),
                max: ModuleValue::Int(100),
                list_count: 2,
                list: ConfigChoices::Ints(vec![10, 42]),
                list_text: vec!["Ten".into(), "Forty-two".into()],
            },
        });
        conf.params.push(VlcParam {
            current_value: ModuleValue::String(Some("auto".into())),
            shortname: 0,
            internal: false,
            unsaved: true,
            safe: false,
            obsolete: false,
            item: ModuleConfig {
                i_type: CONFIG_ITEM_STRING,
                psz_type: Some("module".into()),
                psz_name: Some("sample-str".into()),
                psz_text: Some("Sample string".into()),
                psz_longtext: None,
                value: ModuleValue::String(Some("auto".into())),
                orig: ModuleValue::String(Some("auto".into())),
                min: ModuleValue::default(),
                max: ModuleValue::default(),
                list_count: 2,
                list: ConfigChoices::Strings(vec!["auto".into(), "".into()]),
                list_text: vec!["Automatic".into(), "Empty".into()],
            },
        });
        conf.params.push(VlcParam {
            current_value: ModuleValue::Int(1),
            shortname: 0,
            internal: false,
            unsaved: false,
            safe: true,
            obsolete: false,
            item: ModuleConfig {
                i_type: CONFIG_ITEM_BOOL,
                psz_type: None,
                psz_name: Some("sample-flag".into()),
                psz_text: Some("Enable".into()),
                psz_longtext: None,
                value: ModuleValue::Int(1),
                orig: ModuleValue::Int(1),
                min: ModuleValue::Int(0),
                max: ModuleValue::Int(1),
                list_count: 0,
                list: ConfigChoices::Ints(Vec::new()),
                list_text: Vec::new(),
            },
        });
        conf.recompute_counts();

        VlcPlugin {
            modules: vec![VlcModule {
                psz_shortname: Some("dummy".into()),
                psz_longname: Some("Dummy decoder".into()),
                psz_help: Some("Plain help".into()),
                psz_help_html: None,
                shortcuts: vec!["dum".into(), "test".into()],
                activate_name: Some("Open".into()),
                deactivate_name: Some("Close".into()),
                psz_capability: Some("video decoder".into()),
                i_score: 50,
            }],
            conf,
            textdomain: Some("vlc".into()),
            abspath: None,
            path: "codec/libdummy_plugin.so".into(),
            unloadable: true,
            mtime: 1_700_000_123,
            size: 65_536,
        }
    }

    #[test]
    fn roundtrip_bytes_and_lookup() {
        let p1 = sample_plugin();
        let mut p2 = sample_plugin();
        p2.path = "demux/libmp4_plugin.so".into();
        p2.modules[0].i_score = 100;

        let encoded = cache_save_bank(&[&p1, &p2]).expect("save bank");
        let dir = Path::new("/usr/lib/vlc/plugins");
        let mut loaded =
            vlc_cache_load_bytes(&encoded, Some(dir), &CacheHeaderConfig::default())
                .expect("load bank");

        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].conf.count, 3);
        assert_eq!(loaded[0].conf.booleans, 1);
        assert_eq!(
            loaded[0].abspath.as_deref(),
            Some(dir.join(&p1.path).to_string_lossy().as_ref())
        );

        let found = vlc_cache_lookup(&mut loaded, "demux/libmp4_plugin.so")
            .expect("lookup should find plugin");
        assert_eq!(found.modules[0].i_score, 100);
        assert_eq!(loaded.len(), 1);
        assert!(vlc_cache_lookup(&mut loaded, "demux/libmp4_plugin.so").is_none());
    }

    #[test]
    fn rejects_corrupted_headers_and_bad_booleans() {
        let p1 = sample_plugin();
        let encoded = cache_save_bank(&[&p1]).expect("save bank");

        // Corrupt magic string.
        let mut bad_magic = encoded.clone();
        bad_magic[0] = b'X';
        assert!(vlc_cache_load_bytes(&bad_magic, None, &CacheHeaderConfig::default()).is_err());

        // Corrupt subversion number.
        let mut bad_subver = encoded.clone();
        let subver_off = DEFAULT_CACHE_STRING.len();
        bad_subver[subver_off] ^= 0xFF;
        assert!(vlc_cache_load_bytes(&bad_subver, None, &CacheHeaderConfig::default()).is_err());

        // Reject boolean byte > 1.
        let mut r = CacheReader::new(&[2]);
        assert!(r.load_bool().is_err());
    }

    #[test]
    fn rejects_oversized_string_and_too_many_shortcuts() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&((MAX_CACHE_STRING_SIZE as u16) + 1).to_le_bytes());
        let mut reader = CacheReader::new(&buf);
        assert!(reader.load_string().is_err());

        let mut bad_plugin = sample_plugin();
        bad_plugin.modules[0].shortcuts =
            (0..=MODULE_SHORTCUT_MAX).map(|i| format!("s{i}")).collect();
        assert!(cache_save_bank(&[&bad_plugin]).is_err());
    }

    #[test]
    fn save_and_load_disk_roundtrip() {
        let p1 = sample_plugin();
        let unique = format!(
            "vlc_cache_test_{}_{}",
            std::process::id(),
            p1.mtime
        );
        let dir = std::env::temp_dir().join(unique);
        fs::create_dir_all(&dir).expect("create temp dir");

        cache_save(&dir, &[&p1]).expect("save cache file");
        let loaded = vlc_cache_load(&dir).expect("load cache file");
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].path, p1.path);
        assert_eq!(loaded[0].modules, p1.modules);
        assert_eq!(loaded[0].conf, p1.conf);

        let _ = fs::remove_dir_all(&dir);
    }
}
