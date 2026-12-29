//! Pure-Rust port of `videolan/vlc` `src/config/file.c` (configuration file handling).
//!
//! Upstream file: `src/config/file.c` (~507 LOC)
//! Copyright (C) 2001-2007 VLC authors and VideoLAN
//! Authors: Gildas Bazin <gbazin@videolan.org>
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::prelude::*;

/// Default VLC configuration file name (`CONFIG_FILE` in `src/config/configuration.h`).
pub const CONFIG_FILE: &str = "vlcrc";

/// UTF-8 Byte Order Mark written to and stripped from `vlcrc`.
pub const UTF8_BOM: &[u8; 3] = b"\xEF\xBB\xBF";

/// Package identity written into the generated `vlcrc` header.
pub const PACKAGE_NAME: &str = "vlc";
pub const PACKAGE_VERSION: &str = "4.0.0-dev";

// Configuration item type constants from `include/vlc_plugin.h`.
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

/// Reduce specific configuration item type to its type class (`CONFIG_CLASS`).
#[inline]
pub const fn config_class(item_type: u8) -> u8 {
    item_type & !0x1F
}

/// Return `true` if `item_type` is an actual option rather than a hint (`CONFIG_ITEM`).
#[inline]
pub const fn config_is_item(item_type: u8) -> bool {
    (item_type & !0x0F) != 0
}

/// Mirror `IsConfigStringType`.
#[inline]
pub const fn is_config_string_type(item_type: u8) -> bool {
    (item_type & CONFIG_ITEM_STRING) != 0
}

/// Mirror `IsConfigIntegerType` (true for integer, RGB, and boolean items).
#[inline]
pub const fn is_config_integer_type(item_type: u8) -> bool {
    (item_type & CONFIG_ITEM_INTEGER) != 0
}

/// Mirror `IsConfigFloatType`.
#[inline]
pub const fn is_config_float_type(item_type: u8) -> bool {
    item_type == CONFIG_ITEM_FLOAT
}

/// User directory identifiers needed for configuration file resolution (`vlc_userdir_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcUserDir {
    Home,
    Config,
    UserData,
    Cache,
}

/// Log severity emitted during config loading and saving.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ConfigLogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

/// Abstraction over environment paths, `--config` override, and logging (`libvlc_int_t`).
pub trait ConfigContext {
    /// Returns the inherited `"config"` option override if explicitly specified.
    fn inherit_config_path(&self) -> Option<PathBuf>;

    /// Resolves a VLC user directory (`config_GetUserDir`).
    fn get_user_dir(&self, dir: VlcUserDir) -> Option<PathBuf>;

    /// Receives diagnostic messages (`msg_Dbg`, `msg_Info`, `msg_Warn`, `msg_Err`).
    fn log(&mut self, _level: ConfigLogLevel, _message: &str) {}
}

/// Simple concrete `ConfigContext` useful for standalone callers and tests.
#[derive(Debug, Default, Clone)]
pub struct SimpleConfigContext {
    pub config_override: Option<PathBuf>,
    pub config_dir: Option<PathBuf>,
    pub home_dir: Option<PathBuf>,
    pub logs: Vec<(ConfigLogLevel, String)>,
}

impl ConfigContext for SimpleConfigContext {
    fn inherit_config_path(&self) -> Option<PathBuf> {
        self.config_override.clone()
    }

    fn get_user_dir(&self, dir: VlcUserDir) -> Option<PathBuf> {
        match dir {
            VlcUserDir::Config => self.config_dir.clone(),
            VlcUserDir::Home => self.home_dir.clone(),
            _ => None,
        }
    }

    fn log(&mut self, level: ConfigLogLevel, message: &str) {
        self.logs.push((level, message.to_owned()));
    }
}

/// Scalar/string storage for a configuration item (`module_value_t` / `vlc_param::value`).
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigValue {
    Integer(i64),
    Float(f32),
    String(String),
}

impl ConfigValue {
    pub fn as_int(&self) -> Option<i64> {
        match *self {
            Self::Integer(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_float(&self) -> Option<f32> {
        match *self {
            Self::Float(v) => Some(v),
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

/// Port of `struct vlc_param` + `struct module_config_t` fields used by `file.c`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigParam {
    pub name: String,
    pub item_type: u8,
    pub text: Option<String>,
    pub value: ConfigValue,
    pub orig: ConfigValue,
    pub min_int: i64,
    pub max_int: i64,
    pub unsaved: bool,
    pub obsolete: bool,
}

impl ConfigParam {
    pub fn new_bool(name: impl Into<String>, text: impl Into<String>, default: bool) -> Self {
        let d = i64::from(default);
        Self {
            name: name.into(),
            item_type: CONFIG_ITEM_BOOL,
            text: Some(text.into()),
            value: ConfigValue::Integer(d),
            orig: ConfigValue::Integer(d),
            min_int: 0,
            max_int: 1,
            unsaved: false,
            obsolete: false,
        }
    }

    pub fn new_integer(
        name: impl Into<String>,
        text: impl Into<String>,
        default: i64,
        min_int: i64,
        max_int: i64,
    ) -> Self {
        Self {
            name: name.into(),
            item_type: CONFIG_ITEM_INTEGER,
            text: Some(text.into()),
            value: ConfigValue::Integer(default),
            orig: ConfigValue::Integer(default),
            min_int,
            max_int,
            unsaved: false,
            obsolete: false,
        }
    }

    pub fn new_float(name: impl Into<String>, text: impl Into<String>, default: f32) -> Self {
        Self {
            name: name.into(),
            item_type: CONFIG_ITEM_FLOAT,
            text: Some(text.into()),
            value: ConfigValue::Float(default),
            orig: ConfigValue::Float(default),
            min_int: 0,
            max_int: 0,
            unsaved: false,
            obsolete: false,
        }
    }

    pub fn new_string(
        name: impl Into<String>,
        text: impl Into<String>,
        default: impl Into<String>,
    ) -> Self {
        let d = default.into();
        Self {
            name: name.into(),
            item_type: CONFIG_ITEM_STRING,
            text: Some(text.into()),
            value: ConfigValue::String(d.clone()),
            orig: ConfigValue::String(d),
            min_int: 0,
            max_int: 0,
            unsaved: false,
            obsolete: false,
        }
    }
}

/// Port of `vlc_plugin_t` + `module_t` configuration block used when saving `vlcrc`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigPlugin {
    pub object_name: String,
    pub longname: Option<String>,
    pub params: Vec<ConfigParam>,
}

impl ConfigPlugin {
    pub fn new(object_name: impl Into<String>, longname: Option<String>) -> Self {
        Self {
            object_name: object_name.into(),
            longname,
            params: Vec::new(),
        }
    }

    /// Number of saveable/real configuration items (`p->conf.count` equivalent).
    pub fn item_count(&self) -> usize {
        self.params
            .iter()
            .filter(|p| config_is_item(p.item_type))
            .count()
    }
}

/// In-memory configuration registry mirroring VLC's `vlc_plugins` and `vlc_param_Find`.
#[derive(Debug, Default, Clone)]
pub struct ConfigRegistry {
    pub plugins: Vec<ConfigPlugin>,
}

impl ConfigRegistry {
    pub fn new() -> Self {
        Self {
            plugins: Vec::new(),
        }
    }

    pub fn add_plugin(&mut self, plugin: ConfigPlugin) {
        self.plugins.push(plugin);
    }

    pub fn find_param(&self, name: &str) -> Option<&ConfigParam> {
        self.plugins
            .iter()
            .flat_map(|p| p.params.iter())
            .find(|param| param.name == name)
    }

    pub fn find_param_mut(&mut self, name: &str) -> Option<&mut ConfigParam> {
        self.plugins
            .iter_mut()
            .flat_map(|p| p.params.iter_mut())
            .find(|param| param.name == name)
    }
}

/// Serialization lock matching `static vlc_mutex_t lock` in `config_SaveConfigFile`.
static SAVE_LOCK: Mutex<()> = Mutex::new(());

/// Get the user's configuration file path (`config_GetConfigFile`).
pub fn config_get_config_file(ctx: &dyn ConfigContext) -> Option<PathBuf> {
    if let Some(file) = ctx.inherit_config_path() {
        return Some(file);
    }
    let dir = ctx.get_user_dir(VlcUserDir::Config)?;
    Some(dir.join(CONFIG_FILE))
}

/// Opens the user's configuration file (`config_OpenConfigFile`).
///
/// On non-Windows/macOS/OS2 platforms, falls back to legacy `~/.vlc/vlcrc`, creates
/// `~/.vlc/README` explaining the XDG Base Directory migration, and removes the old file.
pub fn config_open_config_file(ctx: &mut dyn ConfigContext) -> VlcResult<File> {
    let allow_legacy_fallback = !cfg!(any(windows, target_os = "macos"));
    config_open_config_file_with_fallback(ctx, allow_legacy_fallback)
}

/// Same as [`config_open_config_file`], with explicit control over legacy `~/.vlc/vlcrc` migration.
pub fn config_open_config_file_with_fallback(
    ctx: &mut dyn ConfigContext,
    allow_legacy_fallback: bool,
) -> VlcResult<File> {
    let Some(filename) = config_get_config_file(ctx) else {
        return Err(VlcError::NotFound("no configuration file path".to_owned()));
    };

    ctx.log(
        ConfigLogLevel::Debug,
        &format!("opening config file ({})", filename.display()),
    );

    match File::open(&filename) {
        Ok(file) => Ok(file),
        Err(err) if err.kind() != std::io::ErrorKind::NotFound => {
            ctx.log(
                ConfigLogLevel::Error,
                &format!("cannot open config file ({}): {err}", filename.display()),
            );
            Err(VlcError::Io(err.to_string()))
        }
        Err(err) => {
            if allow_legacy_fallback {
                if let Some(home) = ctx.get_user_dir(VlcUserDir::Home) {
                    let old_path = home.join(".vlc").join(CONFIG_FILE);
                    if let Ok(old_file) = File::open(&old_path) {
                        ctx.log(
                            ConfigLogLevel::Info,
                            &format!(
                                "Found old config file at {}. now using {}.",
                                old_path.display(),
                                filename.display()
                            ),
                        );
                        let readme_path = home.join(".vlc").join("README");
                        if let Ok(mut readme) = File::create(&readme_path) {
                            let _ = write!(
                                readme,
                                "The VLC media player configuration folder has moved to comply\n\
                                 with the XDG Base Directory Specification version 0.6. Your\n\
                                 configuration has been copied to the new location:\n{}\nYou can \
                                 delete this directory and all its contents.",
                                filename.display()
                            );
                        }
                        // Remove the old configuration file so --reset-config works properly.
                        let _ = fs::remove_file(&old_path);
                        return Ok(old_file);
                    }
                }
            }
            Err(VlcError::Io(err.to_string()))
        }
    }
}

/// Errors produced by [`vlc_strtoi`], corresponding to C `EINVAL` and `ERANGE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StrToIntError {
    Invalid,
    Range,
}

impl std::fmt::Display for StrToIntError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid => write!(f, "Invalid argument"),
            Self::Range => write!(f, "Result too large"),
        }
    }
}

/// Strict base-0 signed 64-bit integer parser matching `vlc_strtoi` (`strtoll(str, &end, 0)`).
pub fn vlc_strtoi(s: &str) -> Result<i64, StrToIntError> {
    let trimmed = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    if trimmed.is_empty() {
        return Err(StrToIntError::Invalid);
    }

    let (negative, rest) = if let Some(r) = trimmed.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = trimmed.strip_prefix('+') {
        (false, r)
    } else {
        (false, trimmed)
    };

    if rest.is_empty() {
        return Err(StrToIntError::Invalid);
    }

    let (radix, digits) = if let Some(hex) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X"))
    {
        if hex.is_empty() {
            return Err(StrToIntError::Invalid);
        }
        (16_u64, hex)
    } else if rest.starts_with('0') {
        (8_u64, rest)
    } else {
        (10_u64, rest)
    };

    let mut acc: u64 = 0;
    let limit: u64 = if negative {
        (i64::MAX as u64) + 1
    } else {
        i64::MAX as u64
    };
    let mut overflow = false;
    let mut any_digit = false;

    for b in digits.bytes() {
        let d = match b {
            b'0'..=b'9' => (b - b'0') as u64,
            b'a'..=b'f' => (b - b'a' + 10) as u64,
            b'A'..=b'F' => (b - b'A' + 10) as u64,
            _ => return Err(StrToIntError::Invalid),
        };
        if d >= radix {
            return Err(StrToIntError::Invalid);
        }
        any_digit = true;
        if !overflow {
            match acc.checked_mul(radix).and_then(|v| v.checked_add(d)) {
                Some(v) if v <= limit => acc = v,
                _ => overflow = true,
            }
        }
    }

    if !any_digit {
        return Err(StrToIntError::Invalid);
    }
    if overflow {
        return Err(StrToIntError::Range);
    }

    if negative {
        if acc == (i64::MAX as u64) + 1 {
            Ok(i64::MIN)
        } else {
            Ok(-(acc as i64))
        }
    } else {
        Ok(acc as i64)
    }
}

/// C `"C"`-locale `atof` helper for float options: parses leading finite/inf/nan float or returns `0.0`.
fn c_locale_atof(s: &str) -> f32 {
    let trimmed = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    if trimmed.is_empty() {
        return 0.0;
    }
    if let Ok(v) = trimmed.parse::<f64>() {
        return v as f32;
    }
    // Extract longest valid C float prefix (`[+-]?digits(.digits)?([eE][+-]?digits)?`).
    let bytes = trimmed.as_bytes();
    let mut i = 0;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let mut has_digits = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        has_digits = true;
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            has_digits = true;
            i += 1;
        }
    }
    if !has_digits {
        return 0.0;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let exp_start = i;
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let mut exp_digits = false;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            exp_digits = true;
            i += 1;
        }
        if !exp_digits {
            i = exp_start;
        }
    }
    trimmed[..i].parse::<f64>().map_or(0.0, |v| v as f32)
}

/// Loads the configuration file into `registry` (`config_LoadConfigFile`).
pub fn config_load_config_file(
    ctx: &mut dyn ConfigContext,
    registry: &mut ConfigRegistry,
) -> VlcResult<()> {
    let file = config_open_config_file(ctx)?;
    config_load_from_reader(ctx, registry, file)
}

/// Loads configuration options from any seekable reader (handles UTF-8 BOM and line parsing).
pub fn config_load_from_reader<R: Read + Seek>(
    ctx: &mut dyn ConfigContext,
    registry: &mut ConfigRegistry,
    mut reader: R,
) -> VlcResult<()> {
    // Skip UTF-8 Byte Order Mark if present; otherwise rewind.
    let mut bom = [0u8; 3];
    if reader.read_exact(&mut bom).is_err() || &bom != UTF8_BOM {
        reader
            .seek(SeekFrom::Start(0))
            .map_err(|e| VlcError::Io(e.to_string()))?;
    }

    let mut buf_reader = BufReader::new(reader);
    let mut raw_line = Vec::new();

    loop {
        raw_line.clear();
        let n = match buf_reader.read_until(b'\n', &mut raw_line) {
            Ok(n) => n,
            Err(err) => {
                ctx.log(
                    ConfigLogLevel::Error,
                    &format!("error reading configuration: {err}"),
                );
                return Err(VlcError::Io(err.to_string()));
            }
        };
        if n == 0 {
            break;
        }

        // Trim trailing '\n' (and '\r' on CRLF files).
        if raw_line.last() == Some(&b'\n') {
            raw_line.pop();
        }
        if raw_line.last() == Some(&b'\r') {
            raw_line.pop();
        }

        // Ignore comments, sections, and empty lines (`memchr("#[", line[0], 3) != NULL`).
        if raw_line.is_empty() || raw_line[0] == b'#' || raw_line[0] == b'[' {
            continue;
        }

        let line = String::from_utf8_lossy(&raw_line);
        let Some((option_name, option_value)) = line.split_once('=') else {
            continue; // syntax error
        };

        let Some(param) = registry.find_param_mut(option_name) else {
            continue;
        };

        // Reject values of options that are unsaveable or obsolete.
        if param.unsaved || param.obsolete {
            continue;
        }

        match config_class(param.item_type) {
            CONFIG_ITEM_BOOL | CONFIG_ITEM_INTEGER => {
                match vlc_strtoi(option_value) {
                    Ok(val) if val >= param.min_int && val <= param.max_int => {
                        param.value = ConfigValue::Integer(val);
                    }
                    Ok(_) => {
                        ctx.log(
                            ConfigLogLevel::Warn,
                            &format!(
                                "Integer value ({option_value}) for {option_name}: {}",
                                StrToIntError::Range
                            ),
                        );
                    }
                    Err(err) => {
                        ctx.log(
                            ConfigLogLevel::Warn,
                            &format!("Integer value ({option_value}) for {option_name}: {err}"),
                        );
                    }
                }
            }
            CONFIG_ITEM_FLOAT => {
                if option_value.is_empty() {
                    continue; // ignore empty option
                }
                let f = c_locale_atof(option_value);
                param.value = ConfigValue::Float(f);
            }
            _ => {
                param.value = ConfigValue::String(option_value.to_owned());
            }
        }
    }

    Ok(())
}

/// Create configuration directory if it doesn't exist (`config_CreateDir`).
pub fn config_create_dir(ctx: &mut dyn ConfigContext, dir: &Path) -> VlcResult<()> {
    match fs::create_dir_all(dir) {
        Ok(()) => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
            }
            Ok(())
        }
        Err(err) => {
            ctx.log(
                ConfigLogLevel::Warn,
                &format!("could not create {}: {err}", dir.display()),
            );
            Err(VlcError::Io(err.to_string()))
        }
    }
}

/// Formats and writes a single configuration entry (`config_Write`).
fn config_write_entry<W: Write>(
    writer: &mut W,
    desc: Option<&str>,
    type_name: &str,
    comment: bool,
    name: &str,
    formatted_val: &str,
) -> std::io::Result<()> {
    let desc = desc.unwrap_or("?");
    let prefix = if comment { "#" } else { "" };
    write!(
        writer,
        "# {desc} ({type_name})\n{prefix}{name}={formatted_val}\n\n"
    )
}

fn config_prepare_dir(ctx: &mut dyn ConfigContext) -> VlcResult<()> {
    let Some(config_dir) = ctx.get_user_dir(VlcUserDir::Config) else {
        return Err(VlcError::NotFound("no configuration directory".to_owned()));
    };
    config_create_dir(ctx, &config_dir)
}

/// Writes the full serialized configuration stream (`vlcrc` body) into `writer`.
pub fn config_write_to_writer<W: Write>(
    writer: &mut W,
    registry: &ConfigRegistry,
) -> std::io::Result<()> {
    writer.write_all(UTF8_BOM)?;
    writeln!(writer, "###")?;
    writeln!(writer, "###  {PACKAGE_NAME} {PACKAGE_VERSION}")?;
    writeln!(writer, "###")?;
    writeln!(writer)?;
    writeln!(writer, "###")?;
    writeln!(writer, "### lines beginning with a '#' character are comments")?;
    writeln!(writer, "###")?;
    writeln!(writer)?;

    let mut scratch = String::new();
    for plugin in &registry.plugins {
        if plugin.item_count() == 0 {
            continue;
        }

        if let Some(longname) = &plugin.longname {
            write!(writer, "[{}] # {longname}\n\n", plugin.object_name)?;
        } else {
            write!(writer, "[{}]\n\n", plugin.object_name)?;
        }

        for param in &plugin.params {
            if !config_is_item(param.item_type) || param.obsolete || param.unsaved {
                continue;
            }

            let desc = param.text.as_deref();
            if is_config_integer_type(param.item_type) {
                let val = param.value.as_int().unwrap_or(0);
                let orig = param.orig.as_int().unwrap_or(0);
                let type_name = if config_class(param.item_type) == CONFIG_ITEM_BOOL {
                    "boolean"
                } else {
                    "integer"
                };
                scratch.clear();
                let _ = write!(scratch, "{val}");
                config_write_entry(
                    writer,
                    desc,
                    type_name,
                    val == orig,
                    &param.name,
                    &scratch,
                )?;
            } else if is_config_float_type(param.item_type) {
                let val = param.value.as_float().unwrap_or(0.0);
                let orig = param.orig.as_float().unwrap_or(0.0);
                scratch.clear();
                let _ = write!(scratch, "{val:.6}");
                config_write_entry(
                    writer,
                    desc,
                    "float",
                    val == orig,
                    &param.name,
                    &scratch,
                )?;
            } else {
                debug_assert!(is_config_string_type(param.item_type));
                let val = param.value.as_str().unwrap_or("");
                let orig = param.orig.as_str().unwrap_or("");
                config_write_entry(
                    writer,
                    desc,
                    "string",
                    val == orig,
                    &param.name,
                    val,
                )?;
            }
        }
    }

    writer.flush()
}

/// Saves the in-memory configuration atomically into the user's `vlcrc` (`config_SaveConfigFile`).
pub fn config_save_config_file(
    ctx: &mut dyn ConfigContext,
    registry: &ConfigRegistry,
) -> VlcResult<()> {
    if config_prepare_dir(ctx).is_err() {
        ctx.log(ConfigLogLevel::Error, "no configuration directory");
        return Err(VlcError::Io("no configuration directory".to_owned()));
    }

    let Some(permanent) = config_get_config_file(ctx) else {
        return Err(VlcError::NotFound("no configuration file path".to_owned()));
    };

    // Some users make vlcrc read-only to prevent changes.
    // The atomic replacement scheme breaks this, so check read-only explicitly.
    if let Ok(meta) = fs::metadata(&permanent) {
        if meta.permissions().readonly() {
            ctx.log(ConfigLogLevel::Error, "configuration file is read-only");
            return Err(VlcError::Io("configuration file is read-only".to_owned()));
        }
    }

    let temporary = PathBuf::from(format!("{}.{}", permanent.display(), std::process::id()));

    // Serialize per-PID temp file writes within this process.
    let _guard = SAVE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    let mut open_opts = OpenOptions::new();
    open_opts.create(true).write(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        open_opts.mode(0o600);
    }

    let file = match open_opts.open(&temporary) {
        Ok(f) => f,
        Err(err) => {
            ctx.log(
                ConfigLogLevel::Error,
                &format!("cannot create configuration file: {err}"),
            );
            return Err(VlcError::Io(err.to_string()));
        }
    };

    let mut writer = BufWriter::new(file);
    if let Err(err) = config_write_to_writer(&mut writer, registry) {
        drop(writer);
        let _ = fs::remove_file(&temporary);
        ctx.log(ConfigLogLevel::Error, "cannot write configuration file");
        return Err(VlcError::Io(err.to_string()));
    }

    let file = match writer.into_inner() {
        Ok(f) => f,
        Err(err) => {
            let _ = fs::remove_file(&temporary);
            ctx.log(ConfigLogLevel::Error, "cannot write configuration file");
            return Err(VlcError::Io(err.to_string()));
        }
    };

    let _ = file.sync_data();

    #[cfg(windows)]
    {
        // Windows cannot replace an open file nor overwrite an existing target cleanly in all cases.
        drop(file);
        let _ = fs::remove_file(&permanent);
        if let Err(err) = fs::rename(&temporary, &permanent) {
            let _ = fs::remove_file(&temporary);
            return Err(VlcError::Io(err.to_string()));
        }
    }

    #[cfg(not(windows))]
    {
        let rename_res = fs::rename(&temporary, &permanent);
        if let Err(err) = rename_res {
            let _ = fs::remove_file(&temporary);
            drop(file);
            return Err(VlcError::Io(err.to_string()));
        }
        drop(file);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(1);

    fn make_temp_dir(label: &str) -> PathBuf {
        let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "vlc_rust_config_file_{label}_{}_{}",
            std::process::id(),
            seq
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn sample_registry() -> ConfigRegistry {
        let mut reg = ConfigRegistry::new();
        let mut core = ConfigPlugin::new("core", Some("core program".to_owned()));
        core.params.push(ConfigParam {
            name: "cat-hint".to_owned(),
            item_type: CONFIG_HINT_CATEGORY,
            text: None,
            value: ConfigValue::Integer(0),
            orig: ConfigValue::Integer(0),
            min_int: 0,
            max_int: 0,
            unsaved: false,
            obsolete: false,
        });
        core.params
            .push(ConfigParam::new_bool("fullscreen", "Fullscreen video output", false));
        core.params
            .push(ConfigParam::new_integer("network-caching", "Network caching (ms)", 1000, 0, 60000));
        core.params
            .push(ConfigParam::new_float("rate", "Playback speed", 1.0));
        core.params
            .push(ConfigParam::new_string("snapshot-path", "Snapshot directory", ""));
        let mut unsaved = ConfigParam::new_integer("volatile", "Volatile", 5, 0, 100);
        unsaved.unsaved = true;
        core.params.push(unsaved);
        let mut obsolete = ConfigParam::new_string("old-opt", "Obsolete", "x");
        obsolete.obsolete = true;
        core.params.push(obsolete);
        reg.add_plugin(core);
        reg
    }

    #[test]
    fn test_vlc_strtoi_and_type_helpers() {
        assert_eq!(vlc_strtoi("42"), Ok(42));
        assert_eq!(vlc_strtoi("  -123"), Ok(-123));
        assert_eq!(vlc_strtoi("+0x1f"), Ok(31));
        assert_eq!(vlc_strtoi("077"), Ok(63));
        assert_eq!(vlc_strtoi("0"), Ok(0));
        assert_eq!(vlc_strtoi("-9223372036854775808"), Ok(i64::MIN));
        assert_eq!(vlc_strtoi("9223372036854775807"), Ok(i64::MAX));
        assert_eq!(vlc_strtoi("9223372036854775808"), Err(StrToIntError::Range));
        assert_eq!(vlc_strtoi("12abc"), Err(StrToIntError::Invalid));
        assert_eq!(vlc_strtoi(""), Err(StrToIntError::Invalid));

        assert!(is_config_integer_type(CONFIG_ITEM_INTEGER));
        assert!(is_config_integer_type(CONFIG_ITEM_BOOL));
        assert!(is_config_integer_type(CONFIG_ITEM_RGB));
        assert_eq!(config_class(CONFIG_ITEM_BOOL), CONFIG_ITEM_BOOL);
        assert!(is_config_float_type(CONFIG_ITEM_FLOAT));
        assert!(is_config_string_type(CONFIG_ITEM_PASSWORD));
        assert!(!config_is_item(CONFIG_SECTION));
        assert!(config_is_item(CONFIG_ITEM_STRING));
    }

    #[test]
    fn test_load_config_from_reader_bom_and_filtering() {
        let mut content = Vec::from(*UTF8_BOM);
        content.extend_from_slice(
            b"### comment\n\
              [core] # section\n\
              \n\
              malformed_line_without_equals\n\
              fullscreen=1\n\
              network-caching=2500\n\
              network-caching=999999\n\
              rate=1.75\n\
              snapshot-path=/tmp/snaps\n\
              volatile=99\n\
              old-opt=ignored\n\
              unknown-key=123\n",
        );

        let mut reg = sample_registry();
        let mut ctx = SimpleConfigContext::default();
        config_load_from_reader(&mut ctx, &mut reg, Cursor::new(content)).expect("load config");

        assert_eq!(reg.find_param("fullscreen").unwrap().value, ConfigValue::Integer(1));
        assert_eq!(
            reg.find_param("network-caching").unwrap().value,
            ConfigValue::Integer(2500)
        );
        assert_eq!(reg.find_param("rate").unwrap().value, ConfigValue::Float(1.75));
        assert_eq!(
            reg.find_param("snapshot-path").unwrap().value,
            ConfigValue::String("/tmp/snaps".to_owned())
        );
        // Unsaved and obsolete options must remain unchanged.
        assert_eq!(reg.find_param("volatile").unwrap().value, ConfigValue::Integer(5));
        assert_eq!(
            reg.find_param("old-opt").unwrap().value,
            ConfigValue::String("x".to_owned())
        );
        assert!(ctx
            .logs
            .iter()
            .any(|(lvl, msg)| *lvl == ConfigLogLevel::Warn && msg.contains("network-caching")));
    }

    #[test]
    fn test_save_and_reload_roundtrip_temp_file() {
        let dir = make_temp_dir("roundtrip");
        let mut ctx = SimpleConfigContext {
            config_dir: Some(dir.clone()),
            ..Default::default()
        };

        let mut reg = sample_registry();
        reg.find_param_mut("fullscreen").unwrap().value = ConfigValue::Integer(1);
        reg.find_param_mut("rate").unwrap().value = ConfigValue::Float(1.5);
        reg.find_param_mut("snapshot-path").unwrap().value =
            ConfigValue::String("C:\\Media\\Shots".to_owned());

        config_save_config_file(&mut ctx, &reg).expect("save vlcrc");
        let saved_path = dir.join(CONFIG_FILE);
        let raw = fs::read_to_string(&saved_path).expect("read saved vlcrc");

        assert!(raw.starts_with("\u{FEFF}###\n"));
        assert!(raw.contains("[core] # core program\n\n"));
        assert!(raw.contains("\nfullscreen=1\n"));
        // Unmodified default integer must be commented out.
        assert!(raw.contains("\n#network-caching=1000\n"));
        assert!(raw.contains("\nrate=1.500000\n"));
        assert!(raw.contains("\nsnapshot-path=C:\\Media\\Shots\n"));
        assert!(!raw.contains("volatile="));
        assert!(!raw.contains("old-opt="));

        let mut reloaded = sample_registry();
        config_load_config_file(&mut ctx, &mut reloaded).expect("reload vlcrc");
        assert_eq!(
            reloaded.find_param("fullscreen").unwrap().value,
            ConfigValue::Integer(1)
        );
        assert_eq!(
            reloaded.find_param("network-caching").unwrap().value,
            ConfigValue::Integer(1000)
        );
        assert_eq!(
            reloaded.find_param("rate").unwrap().value,
            ConfigValue::Float(1.5)
        );
        assert_eq!(
            reloaded.find_param("snapshot-path").unwrap().value,
            ConfigValue::String("C:\\Media\\Shots".to_owned())
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_readonly_config_file_refused() {
        let dir = make_temp_dir("readonly");
        let vlcrc = dir.join(CONFIG_FILE);
        fs::write(&vlcrc, b"fullscreen=0\n").expect("seed vlcrc");
        let mut perms = fs::metadata(&vlcrc).unwrap().permissions();
        perms.set_readonly(true);
        fs::set_permissions(&vlcrc, perms).expect("set readonly");

        let mut ctx = SimpleConfigContext {
            config_dir: Some(dir.clone()),
            ..Default::default()
        };
        let reg = sample_registry();
        let res = config_save_config_file(&mut ctx, &reg);
        assert!(res.is_err());
        assert!(ctx
            .logs
            .iter()
            .any(|(lvl, msg)| *lvl == ConfigLogLevel::Error && msg.contains("read-only")));

        let mut restore = fs::metadata(&vlcrc).unwrap().permissions();
        restore.set_readonly(false);
        let _ = fs::set_permissions(&vlcrc, restore);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_legacy_xdg_migration_fallback() {
        let root = make_temp_dir("legacy");
        let home = root.join("home");
        let config_dir = root.join("xdg_config");
        let old_vlc_dir = home.join(".vlc");
        fs::create_dir_all(&old_vlc_dir).expect("create .vlc");
        let old_cfg = old_vlc_dir.join(CONFIG_FILE);
        fs::write(&old_cfg, b"fullscreen=1\n").expect("write legacy vlcrc");

        let mut ctx = SimpleConfigContext {
            config_dir: Some(config_dir.clone()),
            home_dir: Some(home.clone()),
            ..Default::default()
        };

        let file = config_open_config_file_with_fallback(&mut ctx, true).expect("open legacy");
        drop(file);

        let readme = fs::read_to_string(old_vlc_dir.join("README")).expect("read README");
        assert!(readme.contains(&config_dir.join(CONFIG_FILE).display().to_string()));
        #[cfg(not(windows))]
        assert!(!old_cfg.exists());

        let _ = fs::remove_dir_all(&root);
    }
}
