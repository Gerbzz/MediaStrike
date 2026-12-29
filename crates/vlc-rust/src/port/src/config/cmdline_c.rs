//! Pure-Rust port of `videolan/vlc` `src/config/cmdline.c` (command-line parsing).
//!
//! Upstream source: `videolan/vlc` `src/config/cmdline.c`
//! Copyright (C) 2001-2007 VLC authors and VideoLAN
//! Authors: Gildas Bazin <gbazin@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// ANSI terminal escape sequence constants from `src/config/ansi_term.h`.
pub const TS_RESET: &str = "\x1b[0m";
pub const TS_YELLOW: &str = "\x1b[33m";
pub const TS_GREEN: &str = "\x1b[32m";
pub const TS_RED_BOLD: &str = "\x1b[31;1m";
pub const TS_YELLOW_BOLD: &str = "\x1b[33;1m";

/// Configuration hint types (`include/vlc_plugin.h`).
pub const CONFIG_HINT_CATEGORY: u8 = 0x02;
pub const CONFIG_SUBCATEGORY: u8 = 0x07;
pub const CONFIG_SECTION: u8 = 0x08;

/// Configuration item types (`include/vlc_plugin.h`).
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

/// Reduce specific configuration type to its type class (`CONFIG_CLASS`).
#[inline]
pub const fn config_class(item_type: u8) -> u8 {
    item_type & !0x1F
}

/// Returns `true` if `item_type` is a proper option rather than a hint (`CONFIG_ITEM`).
#[inline]
pub const fn is_config_item(item_type: u8) -> bool {
    (item_type & !0x0F) != 0
}

/// Scalar value bounds/defaults for a `ModuleConfigItem` (`module_value_t`).
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigScalar {
    Int(i64),
    Float(f32),
    String(Option<String>),
}

impl Default for ConfigScalar {
    fn default() -> Self {
        Self::Int(0)
    }
}

impl ConfigScalar {
    pub fn as_int(&self) -> i64 {
        match self {
            Self::Int(v) => *v,
            Self::Float(v) => *v as i64,
            Self::String(_) => 0,
        }
    }

    pub fn as_float(&self) -> f32 {
        match self {
            Self::Float(v) => *v,
            Self::Int(v) => *v as f32,
            Self::String(_) => 0.0,
        }
    }
}

/// Configuration item descriptor (`struct module_config_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleConfigItem {
    pub i_type: u8,
    pub psz_name: String,
    pub psz_text: String,
    pub psz_longtext: String,
    pub min: ConfigScalar,
    pub max: ConfigScalar,
}

impl ModuleConfigItem {
    pub fn new(i_type: u8, name: impl Into<String>) -> Self {
        Self {
            i_type,
            psz_name: name.into(),
            psz_text: String::new(),
            psz_longtext: String::new(),
            min: ConfigScalar::Int(0),
            max: ConfigScalar::Int(0),
        }
    }

    pub fn with_int_bounds(mut self, min: i64, max: i64) -> Self {
        self.min = ConfigScalar::Int(min);
        self.max = ConfigScalar::Int(max);
        self
    }

    pub fn with_float_bounds(mut self, min: f32, max: f32) -> Self {
        self.min = ConfigScalar::Float(min);
        self.max = ConfigScalar::Float(max);
        self
    }
}

/// Internal configuration parameter (`struct vlc_param`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcParam {
    pub shortname: Option<char>,
    pub internal: bool,
    pub unsaved: bool,
    pub safe: bool,
    pub obsolete: bool,
    pub item: ModuleConfigItem,
}

impl VlcParam {
    pub fn new(item: ModuleConfigItem) -> Self {
        Self {
            shortname: None,
            internal: false,
            unsaved: false,
            safe: false,
            obsolete: false,
            item,
        }
    }

    pub fn with_shortname(mut self, shortname: char) -> Self {
        self.shortname = Some(shortname);
        self
    }

    pub fn with_obsolete(mut self, obsolete: bool) -> Self {
        self.obsolete = obsolete;
        self
    }
}

/// Plugin configuration descriptor (`vlc_plugin_t::conf`).
#[derive(Debug, Clone, Default)]
pub struct VlcPluginConfig {
    pub params: Vec<VlcParam>,
}

impl VlcPluginConfig {
    pub fn new(params: Vec<VlcParam>) -> Self {
        Self { params }
    }

    /// Count of proper configuration items (`conf.count`).
    pub fn count(&self) -> usize {
        self.params
            .iter()
            .filter(|p| is_config_item(p.item.i_type))
            .count()
    }

    /// Count of boolean configuration items (`conf.booleans`).
    pub fn booleans(&self) -> usize {
        self.params
            .iter()
            .filter(|p| config_class(p.item.i_type) == CONFIG_ITEM_BOOL)
            .count()
    }
}

/// Registry of plugin configurations providing `config_FindConfig`-equivalent lookup.
#[derive(Debug, Clone, Default)]
pub struct PluginConfigBank {
    pub plugins: Vec<VlcPluginConfig>,
}

impl PluginConfigBank {
    pub fn new(plugins: Vec<VlcPluginConfig>) -> Self {
        Self { plugins }
    }

    /// Looks up a parameter by its option name (`config_FindConfig`).
    pub fn find_param(&self, name: &str) -> Option<&VlcParam> {
        for plugin in &self.plugins {
            for param in &plugin.params {
                if is_config_item(param.item.i_type) && param.item.psz_name == name {
                    return Some(param);
                }
            }
        }
        None
    }
}

/// Stored variable entry representing `var_Create` / `var_Change(VLC_VAR_SETMINMAX)` / `var_Set*`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigVarEntry {
    pub value: VlcValue,
    pub min: Option<VlcValue>,
    pub max: Option<VlcValue>,
}

/// Object variable store simulating `libvlc_int_t` variable storage.
#[derive(Debug, Clone, Default)]
pub struct ConfigVarStore {
    vars: HashMap<String, ConfigVarEntry>,
}

impl ConfigVarStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn create(&mut self, name: &str, default_value: VlcValue) {
        self.vars
            .entry(name.to_string())
            .or_insert(ConfigVarEntry {
                value: default_value,
                min: None,
                max: None,
            });
    }

    pub fn set_min_max(&mut self, name: &str, min: VlcValue, max: VlcValue) {
        if let Some(entry) = self.vars.get_mut(name) {
            entry.min = Some(min);
            entry.max = Some(max);
        }
    }

    pub fn set_bool(&mut self, name: &str, val: bool) {
        self.create(name, VlcValue::Bool(val));
        if let Some(entry) = self.vars.get_mut(name) {
            entry.value = VlcValue::Bool(val);
        }
    }

    pub fn set_integer(&mut self, name: &str, val: i64) {
        self.create(name, VlcValue::Int(val));
        if let Some(entry) = self.vars.get_mut(name) {
            entry.value = VlcValue::Int(val);
        }
    }

    pub fn set_float(&mut self, name: &str, val: f32) {
        self.create(name, VlcValue::Float(val));
        if let Some(entry) = self.vars.get_mut(name) {
            entry.value = VlcValue::Float(val);
        }
    }

    pub fn set_string(&mut self, name: &str, val: impl Into<String>) {
        let s = val.into();
        self.create(name, VlcValue::String(s.clone()));
        if let Some(entry) = self.vars.get_mut(name) {
            entry.value = VlcValue::String(s);
        }
    }

    pub fn get(&self, name: &str) -> Option<&ConfigVarEntry> {
        self.vars.get(name)
    }

    pub fn get_bool(&self, name: &str) -> Option<bool> {
        match self.vars.get(name).map(|e| &e.value) {
            Some(VlcValue::Bool(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn get_int(&self, name: &str) -> Option<i64> {
        match self.vars.get(name).map(|e| &e.value) {
            Some(VlcValue::Int(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn get_float(&self, name: &str) -> Option<f32> {
        match self.vars.get(name).map(|e| &e.value) {
            Some(VlcValue::Float(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn get_string(&self, name: &str) -> Option<&str> {
        match self.vars.get(name).map(|e| &e.value) {
            Some(VlcValue::String(v)) => Some(v.as_str()),
            _ => None,
        }
    }
}

/// Platform / build-feature flags governing `config_CmdLineEarlyScan`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EarlyScanFlags {
    pub have_dynamic_plugins: bool,
    pub is_win32: bool,
    pub is_os2: bool,
}

impl Default for EarlyScanFlags {
    fn default() -> Self {
        Self {
            have_dynamic_plugins: true,
            is_win32: cfg!(target_os = "windows"),
            is_os2: false,
        }
    }
}

/// Perform early scan of arguments for a small subset of simple options
/// (`config_CmdLineEarlyScan`).
///
/// Scans `argv` from index `0` up to `"--"` (if present), writing recognized
/// early-boot variables into `vars`.
pub fn config_cmd_line_early_scan(
    vars: &mut ConfigVarStore,
    argv: &[&str],
    flags: EarlyScanFlags,
) {
    if !flags.have_dynamic_plugins && !flags.is_win32 {
        return;
    }

    for &arg in argv {
        if arg == "--" {
            break;
        }

        if flags.have_dynamic_plugins
            && check_early_bool(vars, arg, "plugins-cache")
        {
            continue;
        }
        if flags.have_dynamic_plugins
            && check_early_bool(vars, arg, "plugins-scan")
        {
            continue;
        }
        if flags.have_dynamic_plugins
            && check_early_bool(vars, arg, "reset-plugins-cache")
        {
            continue;
        }

        if (flags.is_win32 || flags.is_os2)
            && check_early_bool(vars, arg, "high-priority")
        {
            continue;
        }

        if flags.is_win32 && check_early_string(vars, arg, "clock-source") {
            continue;
        }
    }
}

fn check_early_bool(vars: &mut ConfigVarStore, arg: &str, option_name: &str) -> bool {
    if let Some(rest) = arg.strip_prefix("--") {
        if rest == option_name {
            vars.create(option_name, VlcValue::Bool(false));
            vars.set_bool(option_name, true);
            return true;
        }
        if let Some(no_dash) = rest.strip_prefix("no-") {
            if no_dash == option_name {
                vars.create(option_name, VlcValue::Bool(false));
                vars.set_bool(option_name, false);
                return true;
            }
        }
        if let Some(no_plain) = rest.strip_prefix("no") {
            if no_plain == option_name {
                vars.create(option_name, VlcValue::Bool(false));
                vars.set_bool(option_name, false);
                return true;
            }
        }
    }
    false
}

fn check_early_string(vars: &mut ConfigVarStore, arg: &str, option_name: &str) -> bool {
    if let Some(rest) = arg.strip_prefix("--") {
        if let Some(after_name) = rest.strip_prefix(option_name) {
            if let Some(value) = after_name.strip_prefix('=') {
                vars.create(option_name, VlcValue::String(String::new()));
                vars.set_string(option_name, value);
                return true;
            }
        }
    }
    false
}

/// Long option descriptor (`struct vlc_option` from `vlc_getopt.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcOption {
    pub name: String,
    pub has_arg: bool,
    pub is_obsolete: bool,
    pub use_flag: bool,
    pub val: i32,
}

/// Parser state for `vlc_getopt_long` (`vlc_getopt_t` from `vlc_getopt.h`).
#[derive(Debug, Clone, Default)]
pub struct VlcGetoptState {
    pub arg: Option<String>,
    pub ind: usize,
    pub opt: i32,
    next_char_offset: Option<usize>,
    next_char_buf: Option<String>,
    first_nonopt: usize,
    last_nonopt: usize,
}

impl VlcGetoptState {
    pub fn new() -> Self {
        Self::default()
    }

    fn has_pending_nextchar(&self) -> bool {
        match (&self.next_char_buf, self.next_char_offset) {
            (Some(s), Some(off)) => off < s.len(),
            _ => false,
        }
    }

    fn peek_nextchar_slice(&self) -> &str {
        match (&self.next_char_buf, self.next_char_offset) {
            (Some(s), Some(off)) if off <= s.len() => &s[off..],
            _ => "",
        }
    }

    fn clear_nextchar(&mut self) {
        self.next_char_buf = None;
        self.next_char_offset = None;
    }
}

fn exchange_argv(argv: &mut [String], state: &mut VlcGetoptState) {
    let mut bottom = state.first_nonopt;
    let middle = state.last_nonopt;
    let mut top = state.ind;

    while top > middle && middle > bottom {
        if top - middle > middle - bottom {
            let len = middle - bottom;
            for i in 0..len {
                argv.swap(bottom + i, top - (middle - bottom) + i);
            }
            top -= len;
        } else {
            let len = top - middle;
            for i in 0..len {
                argv.swap(bottom + i, middle + i);
            }
            bottom += len;
        }
    }

    state.first_nonopt += state.ind - state.last_nonopt;
    state.last_nonopt = state.ind;
}

fn is_nonoption(arg: &str) -> bool {
    let b = arg.as_bytes();
    b.is_empty() || b[0] != b'-' || b.len() == 1
}

/// Pure-Rust port of `vlc_getopt_long` (`src/config/getopt.c`).
///
/// Returns `Ok(None)` when all options have been processed, or `Ok(Some(code))`
/// where `code == 0` indicates a flagged long option, `'?'` indicates an unknown
/// option, `':'` indicates a missing mandatory argument, and any other ASCII
/// byte code indicates a short option character.
pub fn vlc_getopt_long(
    argv: &mut [String],
    optstring: &str,
    longopts: &[VlcOption],
    longind: &mut usize,
    flag: &mut i32,
    state: &mut VlcGetoptState,
) -> Option<i32> {
    let argc = argv.len();
    state.arg = None;

    if state.ind == 0 {
        state.first_nonopt = 1.min(argc);
        state.last_nonopt = state.first_nonopt;
        state.ind = state.first_nonopt;
        state.clear_nextchar();
    }

    if !state.has_pending_nextchar() {
        if state.last_nonopt > state.ind {
            state.last_nonopt = state.ind;
        }
        if state.first_nonopt > state.ind {
            state.first_nonopt = state.ind;
        }

        if state.first_nonopt != state.last_nonopt && state.last_nonopt != state.ind {
            exchange_argv(argv, state);
        } else if state.last_nonopt != state.ind {
            state.first_nonopt = state.ind;
        }

        while state.ind < argc && is_nonoption(&argv[state.ind]) {
            state.ind += 1;
        }
        state.last_nonopt = state.ind;

        if state.ind != argc && argv[state.ind] == "--" {
            state.ind += 1;
            if state.first_nonopt != state.last_nonopt && state.last_nonopt != state.ind {
                exchange_argv(argv, state);
            } else if state.first_nonopt == state.last_nonopt {
                state.first_nonopt = state.ind;
            }
            state.last_nonopt = argc;
            state.ind = argc;
        }

        if state.ind == argc {
            if state.first_nonopt != state.last_nonopt {
                state.ind = state.first_nonopt;
            }
            return None;
        }

        if is_nonoption(&argv[state.ind]) {
            state.arg = Some(argv[state.ind].clone());
            state.ind += 1;
            return Some(1);
        }

        let skip = if argv[state.ind].starts_with("--") { 2 } else { 1 };
        state.next_char_buf = Some(argv[state.ind].clone());
        state.next_char_offset = Some(skip);
    }

    if state.ind < argc && argv[state.ind].starts_with("--") {
        let token = state.peek_nextchar_slice().to_string();
        let name_part = match token.find('=') {
            Some(pos) => &token[..pos],
            None => token.as_str(),
        };
        let has_eq = token.contains('=');

        let mut pfound: Option<usize> = None;
        let mut exact = false;
        let mut ambig = false;

        for (option_index, p) in longopts.iter().enumerate() {
            if p.name.starts_with(name_part) {
                if name_part.len() == p.name.len() {
                    pfound = Some(option_index);
                    exact = true;
                    break;
                } else if pfound.is_none() {
                    pfound = Some(option_index);
                } else {
                    ambig = true;
                }
            }
        }

        if ambig && !exact {
            state.clear_nextchar();
            state.ind += 1;
            state.opt = 0;
            return Some(b'?' as i32);
        }

        if let Some(option_index) = pfound {
            let p = &longopts[option_index];
            state.ind += 1;
            if has_eq {
                if p.has_arg {
                    let eq_pos = token.find('=').unwrap_or(token.len());
                    state.arg = Some(token[eq_pos + 1..].to_string());
                } else {
                    state.clear_nextchar();
                    state.opt = p.val;
                    return Some(b'?' as i32);
                }
            } else if p.has_arg {
                if state.ind < argc {
                    state.arg = Some(argv[state.ind].clone());
                    state.ind += 1;
                } else {
                    state.clear_nextchar();
                    state.opt = p.val;
                    return Some(if optstring.starts_with(':') {
                        b':' as i32
                    } else {
                        b'?' as i32
                    });
                }
            }

            state.clear_nextchar();
            *longind = option_index;
            if p.use_flag {
                *flag = p.val;
                return Some(0);
            }
            return Some(p.val);
        }

        state.clear_nextchar();
        state.ind += 1;
        state.opt = 0;
        return Some(b'?' as i32);
    }

    // Handle short option character
    let buf = state.next_char_buf.clone().unwrap_or_default();
    let off = state.next_char_offset.unwrap_or(0);
    let bytes = buf.as_bytes();
    if off >= bytes.len() {
        state.clear_nextchar();
        return Some(b'?' as i32);
    }

    let c = bytes[off];
    let next_off = off + 1;
    state.next_char_offset = Some(next_off);
    if next_off >= bytes.len() {
        state.ind += 1;
        state.clear_nextchar();
    }

    let opt_bytes = optstring.as_bytes();
    let temp_pos = if c != b':' {
        opt_bytes.iter().position(|&b| b == c)
    } else {
        None
    };

    let Some(pos) = temp_pos else {
        state.opt = c as i32;
        return Some(b'?' as i32);
    };

    if pos + 1 < opt_bytes.len() && opt_bytes[pos + 1] == b':' {
        let remaining_in_elem = state
            .next_char_buf
            .as_ref()
            .zip(state.next_char_offset)
            .filter(|(cur_buf, cur_off)| *cur_off < cur_buf.len())
            .map(|(cur_buf, cur_off)| cur_buf[cur_off..].to_string());
        if let Some(inline_arg) = remaining_in_elem {
            state.arg = Some(inline_arg);
            state.ind += 1;
        } else if state.ind == argc {
            state.opt = c as i32;
            state.clear_nextchar();
            return Some(if optstring.starts_with(':') {
                b':' as i32
            } else {
                b'?' as i32
            });
        } else {
            state.arg = Some(argv[state.ind].clone());
            state.ind += 1;
        }
        state.clear_nextchar();
    }

    Some(c as i32)
}

/// Jaro-Winkler string similarity (`vlc_jaro_winkler` from `src/config/jaro_winkler.c`).
///
/// Computes a metric in `[0.0, 1.0]` without clamping the common prefix length.
pub fn vlc_jaro_winkler(a: &str, b: &str) -> f32 {
    let ab = a.as_bytes();
    let bb = b.as_bytes();

    let (prefix_char_count, jaro_distance) = jaro_inner(ab, bb);
    let jaro_winkler_distance =
        jaro_distance + (0.1_f32 * (prefix_char_count as f32) * (1.0_f32 - jaro_distance));

    if jaro_winkler_distance <= 1.0_f32 {
        jaro_winkler_distance
    } else {
        1.0_f32
    }
}

fn jaro_inner(a: &[u8], b: &[u8]) -> (usize, f32) {
    if a.is_empty() ^ b.is_empty() {
        return (0, 0.0);
    }

    let prefix_char_count = a.iter().zip(b.iter()).take_while(|(x, y)| x == y).count();
    let a_suffix = &a[prefix_char_count..];
    let b_suffix = &b[prefix_char_count..];

    if a_suffix.is_empty() && b_suffix.is_empty() {
        return (0, 1.0);
    }

    let a_numchars = a_suffix.len() + prefix_char_count;
    let b_suffix_len = b_suffix.len();
    let b_numchars = b_suffix_len + prefix_char_count;

    if a_numchars == 1 && b_numchars == 1 {
        return (prefix_char_count, 0.0);
    }

    let search_range = (a_numchars.max(b_numchars) / 2).saturating_sub(1);
    let mut b_consumed = vec![false; b_numchars];
    let mut matches = prefix_char_count;
    let mut transpositions: usize = 0;
    let mut b_match_index: usize = 0;

    for (i, &a_byte) in a_suffix.iter().enumerate() {
        let bound_start = i.saturating_sub(search_range);
        let bound_end = b_numchars.min(i + search_range + 1);

        if bound_start >= bound_end {
            continue;
        }
        if bound_start > b_suffix_len {
            break;
        }

        for j in bound_start..bound_end.min(b_suffix_len) {
            if a_byte == b_suffix[j] && !b_consumed[j] {
                b_consumed[j] = true;
                matches += 1;
                if j < b_match_index {
                    transpositions += 1;
                }
                b_match_index = j;
                break;
            }
        }
    }

    if matches == 0 {
        return (prefix_char_count, 0.0);
    }

    let m = matches as f32;
    let t = transpositions as f32;
    let jaro = (1.0_f32 / 3.0_f32)
        * ((m / a_numchars as f32) + (m / b_numchars as f32) + ((m - t) / m));
    (prefix_char_count, jaro)
}

/// C-style `strtoll(s, NULL, 0)` integer parser (supports decimal, `0x`/`0X` hex, `0` octal).
pub fn parse_c_strtoll(s: &str) -> i64 {
    let s = s.trim_start();
    if s.is_empty() {
        return 0;
    }

    let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };

    let (radix, digits) = if let Some(r) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X"))
    {
        (16_u32, r)
    } else if rest.starts_with('0') && rest.len() > 1 {
        (8_u32, &rest[1..])
    } else {
        (10_u32, rest)
    };

    let valid_len = digits
        .bytes()
        .take_while(|&b| (b as char).is_digit(radix))
        .count();
    if valid_len == 0 {
        return 0;
    }

    let mut acc: u64 = 0;
    let limit = if neg {
        (i64::MAX as u64) + 1
    } else {
        i64::MAX as u64
    };
    let mut overflow = false;
    for &b in &digits.as_bytes()[..valid_len] {
        let d = (b as char).to_digit(radix).unwrap_or(0) as u64;
        match acc
            .checked_mul(radix as u64)
            .and_then(|v| v.checked_add(d))
        {
            Some(next) if next <= limit => acc = next,
            _ => {
                overflow = true;
                break;
            }
        }
    }

    if overflow {
        if neg { i64::MIN } else { i64::MAX }
    } else if neg {
        if acc == (i64::MAX as u64) + 1 {
            i64::MIN
        } else {
            -(acc as i64)
        }
    } else {
        acc as i64
    }
}

/// C-locale float parser (`vlc_atof_c` semantics, returning `0.0` on unparseable input).
pub fn vlc_atof_c(s: &str) -> f32 {
    let trimmed = s.trim_start();
    if trimmed.is_empty() {
        return 0.0;
    }
    // Extract the longest prefix matching C floating-point syntax so trailing junk is ignored.
    let bytes = trimmed.as_bytes();
    let mut idx = 0;
    if idx < bytes.len() && (bytes[idx] == b'+' || bytes[idx] == b'-') {
        idx += 1;
    }
    let mut saw_digit = false;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        saw_digit = true;
        idx += 1;
    }
    if idx < bytes.len() && bytes[idx] == b'.' {
        idx += 1;
        while idx < bytes.len() && bytes[idx].is_ascii_digit() {
            saw_digit = true;
            idx += 1;
        }
    }
    if !saw_digit {
        return 0.0;
    }
    if idx < bytes.len() && (bytes[idx] == b'e' || bytes[idx] == b'E') {
        let exp_start = idx;
        idx += 1;
        if idx < bytes.len() && (bytes[idx] == b'+' || bytes[idx] == b'-') {
            idx += 1;
        }
        let mut exp_digits = false;
        while idx < bytes.len() && bytes[idx].is_ascii_digit() {
            exp_digits = true;
            idx += 1;
        }
        if !exp_digits {
            idx = exp_start;
        }
    }

    trimmed[..idx].parse::<f32>().unwrap_or(0.0)
}

/// Diagnostic emitted during `config_LoadCmdLine`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CmdLineDiagnostic {
    ObsoleteOption {
        full_name: String,
        formatted: String,
    },
    MissingValue {
        option_label: String,
        formatted: String,
    },
    UnknownOption {
        option_label: String,
        suggestion: Option<String>,
        formatted: String,
    },
}

impl fmt::Display for CmdLineDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ObsoleteOption { formatted, .. }
            | Self::MissingValue { formatted, .. }
            | Self::UnknownOption { formatted, .. } => write!(f, "{formatted}"),
        }
    }
}

/// Output produced by `config_load_cmd_line_with_diagnostics`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CmdLineReport {
    /// Index of the first non-option argument (`*pindex`).
    pub first_non_option_index: usize,
    /// Permuted argument vector (`ppsz_argv`).
    pub args: Vec<String>,
    /// Warnings (for example, obsolete options) emitted during parsing.
    pub diagnostics: Vec<CmdLineDiagnostic>,
}

/// Parse command line for configuration options (`config_LoadCmdLine`).
///
/// Mirrors `src/config/cmdline.c`: builds dynamic long and short option tables
/// from `bank`, runs `vlc_getopt_long` (permuting non-options to the end of
/// `args`), populates `vars`, and returns the index of the first non-option
/// argument (`first_non_option_index`) or a structured `VlcError::InvalidArg`
/// containing the formatted diagnostic on unknown/incomplete options.
pub fn config_load_cmd_line(
    vars: &mut ConfigVarStore,
    bank: &PluginConfigBank,
    argv: &[&str],
    color: bool,
) -> VlcResult<CmdLineReport> {
    let mut longopts: Vec<VlcOption> = Vec::new();
    let mut shortopts_map: [Option<ModuleConfigItem>; 256] = std::array::from_fn(|_| None);
    let mut shortopts = String::from(":");

    for plugin in &bank.plugins {
        for param in &plugin.params {
            let item = &param.item;
            if !is_config_item(item.i_type) {
                continue;
            }

            let is_bool = config_class(item.i_type) == CONFIG_ITEM_BOOL;
            longopts.push(VlcOption {
                name: item.psz_name.clone(),
                has_arg: !is_bool,
                is_obsolete: param.obsolete,
                use_flag: true,
                val: 0,
            });

            if is_bool {
                longopts.push(VlcOption {
                    name: format!("no{}", item.psz_name),
                    has_arg: false,
                    is_obsolete: param.obsolete,
                    use_flag: true,
                    val: 1,
                });
                longopts.push(VlcOption {
                    name: format!("no-{}", item.psz_name),
                    has_arg: false,
                    is_obsolete: param.obsolete,
                    use_flag: true,
                    val: 1,
                });
            }

            if let Some(short) = param.shortname {
                if short.is_ascii() && short != '\0' {
                    let code = short as u8;
                    shortopts_map[code as usize] = Some(item.clone());
                    shortopts.push(short);
                    if item.i_type != CONFIG_ITEM_BOOL && short != 'v' {
                        shortopts.push(':');
                    }
                }
            }
        }
    }

    let mut args: Vec<String> = argv.iter().map(|s| (*s).to_string()).collect();
    let mut state = VlcGetoptState::new();
    state.ind = 0;
    let mut i_index: usize = 0;
    let mut flag: i32 = 0;
    let mut i_verbose: i64 = 0;
    let mut diagnostics: Vec<CmdLineDiagnostic> = Vec::new();

    while let Some(i_cmd) = vlc_getopt_long(
        &mut args,
        &shortopts,
        &longopts,
        &mut i_index,
        &mut flag,
        &mut state,
    ) {
        if i_cmd == 0 {
            let full_name = longopts[i_index].name.as_str();
            let name = if flag != 0 {
                if full_name.as_bytes().get(2).copied() == Some(b'-') {
                    &full_name[3..]
                } else {
                    &full_name[2..]
                }
            } else {
                full_name
            };

            if let Some(param) = bank.find_param(name) {
                if param.obsolete {
                    let formatted = format!(
                        "{}Warning:{} Option --{} no longer exists.\n",
                        if color { TS_YELLOW_BOLD } else { "" },
                        if color { TS_RESET } else { "" },
                        full_name
                    );
                    diagnostics.push(CmdLineDiagnostic::ObsoleteOption {
                        full_name: full_name.to_string(),
                        formatted,
                    });
                    continue;
                }

                let conf = &param.item;
                let arg_str = state.arg.as_deref().unwrap_or("");
                match config_class(conf.i_type) {
                    CONFIG_ITEM_STRING => {
                        vars.create(name, VlcValue::String(String::new()));
                        vars.set_string(name, arg_str);
                    }
                    CONFIG_ITEM_INTEGER => {
                        vars.create(name, VlcValue::Int(0));
                        vars.set_min_max(
                            name,
                            VlcValue::Int(conf.min.as_int()),
                            VlcValue::Int(conf.max.as_int()),
                        );
                        vars.set_integer(name, parse_c_strtoll(arg_str));
                    }
                    CONFIG_ITEM_FLOAT => {
                        vars.create(name, VlcValue::Float(0.0));
                        vars.set_min_max(
                            name,
                            VlcValue::Float(conf.min.as_float()),
                            VlcValue::Float(conf.max.as_float()),
                        );
                        vars.set_float(name, vlc_atof_c(arg_str));
                    }
                    CONFIG_ITEM_BOOL => {
                        vars.create(name, VlcValue::Bool(false));
                        vars.set_bool(name, flag == 0);
                    }
                    other => {
                        return Err(VlcError::Generic(format!(
                            "unexpected config class: {other:#x}"
                        )));
                    }
                }
                continue;
            }
        }

        if i_cmd != b'?' as i32 && i_cmd != b':' as i32 && (0..256).contains(&i_cmd) {
            if let Some(ref item) = shortopts_map[i_cmd as usize] {
                let name = item.psz_name.as_str();
                let arg_str = state.arg.as_deref().unwrap_or("");
                match config_class(item.i_type) {
                    CONFIG_ITEM_STRING => {
                        vars.create(name, VlcValue::String(String::new()));
                        vars.set_string(name, arg_str);
                    }
                    CONFIG_ITEM_INTEGER => {
                        vars.create(name, VlcValue::Int(0));
                        if i_cmd == b'v' as i32 {
                            i_verbose += 1;
                            vars.set_integer(name, i_verbose);
                        } else {
                            vars.set_integer(name, parse_c_strtoll(arg_str));
                        }
                    }
                    CONFIG_ITEM_FLOAT => {
                        vars.create(name, VlcValue::Float(0.0));
                        vars.set_float(name, vlc_atof_c(arg_str));
                    }
                    CONFIG_ITEM_BOOL => {
                        vars.create(name, VlcValue::Bool(false));
                        vars.set_bool(name, true);
                    }
                    other => {
                        return Err(VlcError::Generic(format!(
                            "unexpected config class: {other:#x}"
                        )));
                    }
                }
                continue;
            }
        }

        let raw_opt = if state.opt != 0 {
            let ch = (state.opt as u8) as char;
            format!(
                "{}-{ch}{}",
                if color { TS_YELLOW } else { "" },
                if color { TS_RESET } else { "" }
            )
        } else {
            let prev_arg = state
                .ind
                .checked_sub(1)
                .and_then(|idx| args.get(idx))
                .map(|s| s.as_str())
                .unwrap_or("");
            format!(
                "{}{}{}",
                if color { TS_YELLOW } else { "" },
                prev_arg,
                if color { TS_RESET } else { "" }
            )
        };

        let prefix = format!(
            "{}Error:{} ",
            if color { TS_RED_BOLD } else { "" },
            if color { TS_RESET } else { "" }
        );
        let help_line = format!(
            "For more information try {}--help{}\n",
            if color { TS_GREEN } else { "" },
            if color { TS_RESET } else { "" }
        );

        let formatted = if i_cmd == b':' as i32 {
            format!("{prefix}Missing mandatory value for option {raw_opt}\n{help_line}")
        } else {
            let mut msg = format!("{prefix}Unknown option `{raw_opt}'\n");
            let mut best: Option<&str> = None;
            if state.opt == 0 {
                let jw_filter = 0.8_f32;
                let mut best_metric = jw_filter;
                let prev_arg = state
                    .ind
                    .checked_sub(1)
                    .and_then(|idx| args.get(idx))
                    .map(|s| s.as_str())
                    .unwrap_or("");
                let jw_a = prev_arg.get(2..).unwrap_or("");
                for opt in &longopts {
                    if opt.is_obsolete {
                        continue;
                    }
                    let metric = vlc_jaro_winkler(jw_a, &opt.name);
                    if metric > best_metric || (best.is_none() && metric >= jw_filter) {
                        best = Some(opt.name.as_str());
                        best_metric = metric;
                    }
                }
                if let Some(suggestion) = best {
                    msg.push_str(&format!(
                        "       Did you mean {}--{suggestion}{}?\n",
                        if color { TS_GREEN } else { "" },
                        if color { TS_RESET } else { "" }
                    ));
                }
            }
            msg.push_str(&help_line);
            msg
        };

        return Err(VlcError::InvalidArg(formatted));
    }

    Ok(CmdLineReport {
        first_non_option_index: state.ind,
        args,
        diagnostics,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_bank() -> PluginConfigBank {
        PluginConfigBank::new(vec![VlcPluginConfig::new(vec![
            VlcParam::new(ModuleConfigItem::new(CONFIG_HINT_CATEGORY, "General")),
            VlcParam::new(ModuleConfigItem::new(CONFIG_ITEM_BOOL, "fullscreen"))
                .with_shortname('f'),
            VlcParam::new(
                ModuleConfigItem::new(CONFIG_ITEM_INTEGER, "verbose")
                    .with_int_bounds(-1, 2),
            )
            .with_shortname('v'),
            VlcParam::new(ModuleConfigItem::new(CONFIG_ITEM_STRING, "intf"))
                .with_shortname('I'),
            VlcParam::new(
                ModuleConfigItem::new(CONFIG_ITEM_FLOAT, "rate")
                    .with_float_bounds(0.25, 4.0),
            ),
            VlcParam::new(ModuleConfigItem::new(CONFIG_ITEM_BOOL, "old-flag"))
                .with_obsolete(true),
        ])])
    }

    #[test]
    fn early_scan_handles_bool_negations_clock_source_and_terminator() {
        let mut vars = ConfigVarStore::new();
        let flags = EarlyScanFlags {
            have_dynamic_plugins: true,
            is_win32: true,
            is_os2: false,
        };

        config_cmd_line_early_scan(
            &mut vars,
            &[
                "vlc",
                "--no-plugins-cache",
                "--noplugins-scan",
                "--reset-plugins-cache",
                "--high-priority",
                "--clock-source=monotonic",
                "--",
                "--plugins-cache",
            ],
            flags,
        );

        assert_eq!(vars.get_bool("plugins-cache"), Some(false));
        assert_eq!(vars.get_bool("plugins-scan"), Some(false));
        assert_eq!(vars.get_bool("reset-plugins-cache"), Some(true));
        assert_eq!(vars.get_bool("high-priority"), Some(true));
        assert_eq!(vars.get_string("clock-source"), Some("monotonic"));
    }

    #[test]
    fn load_cmd_line_parses_long_short_negated_and_permuted_args() {
        let bank = sample_bank();
        let mut vars = ConfigVarStore::new();
        let report = config_load_cmd_line(
            &mut vars,
            &bank,
            &[
                "vlc",
                "media.mkv",
                "-vv",
                "--no-fullscreen",
                "-I",
                "dummy",
                "--rate=1.5",
                "second.mp4",
            ],
            false,
        )
        .expect("valid command line should succeed");

        assert_eq!(vars.get_int("verbose"), Some(2));
        assert_eq!(vars.get_bool("fullscreen"), Some(false));
        assert_eq!(vars.get_string("intf"), Some("dummy"));
        assert_eq!(vars.get_float("rate"), Some(1.5));
        assert_eq!(
            &report.args[report.first_non_option_index..],
            &["media.mkv".to_string(), "second.mp4".to_string()]
        );
    }

    #[test]
    fn load_cmd_line_suggests_close_long_option_and_warns_obsolete() {
        let bank = sample_bank();
        let mut vars = ConfigVarStore::new();

        let ok_report = config_load_cmd_line(&mut vars, &bank, &["vlc", "--old-flag"], false)
            .expect("obsolete flag should warn and continue");
        assert_eq!(ok_report.diagnostics.len(), 1);
        assert!(
            matches!(
                &ok_report.diagnostics[0],
                CmdLineDiagnostic::ObsoleteOption { full_name, .. } if full_name == "old-flag"
            )
        );

        let err = config_load_cmd_line(&mut vars, &bank, &["vlc", "--fullscren"], false)
            .expect_err("typoed long option should error");
        let msg = err.to_string();
        assert!(msg.contains("Unknown option `--fullscren'"));
        assert!(msg.contains("Did you mean --fullscreen?"));
        assert!(msg.contains("For more information try --help"));
    }

    #[test]
    fn load_cmd_line_reports_missing_mandatory_value() {
        let bank = sample_bank();
        let mut vars = ConfigVarStore::new();

        let err = config_load_cmd_line(&mut vars, &bank, &["vlc", "--intf"], false)
            .expect_err("missing option value should error");
        let msg = err.to_string();
        assert!(msg.contains("Missing mandatory value for option"));
    }

    #[test]
    fn c_numeric_parsers_handle_radix_and_floats() {
        assert_eq!(parse_c_strtoll("0x2a"), 42);
        assert_eq!(parse_c_strtoll("-010"), -8);
        assert_eq!(parse_c_strtoll("  +123abc"), 123);
        assert!((vlc_atof_c("3.25xyz") - 3.25).abs() < 1e-6);
        assert_eq!(vlc_atof_c("invalid"), 0.0);
        assert!((vlc_jaro_winkler("fullscreen", "fullscren") - 0.9).abs() > 0.0);
    }
}
