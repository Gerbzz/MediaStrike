//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/equalizer.c`.
//!
//! Upstream provenance:
//! - Source file: `modules/lua/libs/equalizer.c` (VLC Lua equalizer bindings)
//! - Copyright (C) 2011 VideoLAN and VLC authors (Akash Mehrotra)
//! - License: GPL-2.0-or-later
//! - Preset constants from `modules/audio_filter/equalizer_presets.h`:
//!   Copyright (C) 2004 VLC authors and VideoLAN (Laurent Aimar),
//!   License: LGPL-2.1-or-later

use std::collections::{BTreeMap, HashMap};

use crate::prelude::*;

/// Maximum number of equalizer frequency bands (`EQZ_BANDS_MAX` / `bands = 10`).
pub const EQZ_BANDS_MAX: usize = 10;

/// Center frequencies in Hz for the 10-band VLC equalizer (`f_vlc_frequency_table_10b`).
///
/// Band 0:  60 Hz
/// Band 1: 170 Hz
/// Band 2: 310 Hz
/// Band 3: 600 Hz
/// Band 4:   1 kHz
/// Band 5:   3 kHz
/// Band 6:   6 kHz
/// Band 7:  12 kHz
/// Band 8:  14 kHz
/// Band 9:  16 kHz
pub const VLC_FREQUENCY_TABLE_10B: [f32; EQZ_BANDS_MAX] = [
    60.0, 170.0, 310.0, 600.0, 1000.0, 3000.0, 6000.0, 12000.0, 14000.0, 16000.0,
];

/// Center frequencies in Hz for the 10-band ISO equalizer (`f_iso_frequency_table_10b`).
pub const ISO_FREQUENCY_TABLE_10B: [f32; EQZ_BANDS_MAX] = [
    31.25, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

/// Number of built-in equalizer presets (`NB_PRESETS`).
pub const NB_PRESETS: usize = 18;

/// Internal preset identifiers (`preset_list`).
pub const PRESET_LIST: [&str; NB_PRESETS] = [
    "flat",
    "classical",
    "club",
    "dance",
    "fullbass",
    "fullbasstreble",
    "fulltreble",
    "headphones",
    "largehall",
    "live",
    "party",
    "pop",
    "reggae",
    "rock",
    "ska",
    "soft",
    "softrock",
    "techno",
];

/// Human-readable preset names (`preset_list_text`).
pub const PRESET_LIST_TEXT: [&str; NB_PRESETS] = [
    "Flat",
    "Classical",
    "Club",
    "Dance",
    "Full bass",
    "Full bass and treble",
    "Full treble",
    "Headphones",
    "Large Hall",
    "Live",
    "Party",
    "Pop",
    "Reggae",
    "Rock",
    "Ska",
    "Soft",
    "Soft rock",
    "Techno",
];

/// Equalizer preset definition (`eqz_preset_t`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqzPreset {
    pub name: &'static str,
    pub bands: usize,
    pub preamp: f32,
    pub amp: [f32; EQZ_BANDS_MAX],
}

/// Built-in 10-band equalizer presets (`eqz_preset_10b`).
pub const EQZ_PRESET_10B: [EqzPreset; NB_PRESETS] = [
    EqzPreset {
        name: "flat",
        bands: 10,
        preamp: 12.0,
        amp: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    },
    EqzPreset {
        name: "classical",
        bands: 10,
        preamp: 12.0,
        amp: [
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -7.2,
            -7.2,
            -7.2,
            -9.6,
        ],
    },
    EqzPreset {
        name: "club",
        bands: 10,
        preamp: 6.0,
        amp: [
            -1.11022e-15,
            -1.11022e-15,
            8.0,
            5.6,
            5.6,
            5.6,
            3.2,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
        ],
    },
    EqzPreset {
        name: "dance",
        bands: 10,
        preamp: 5.0,
        amp: [
            9.6,
            7.2,
            2.4,
            -1.11022e-15,
            -1.11022e-15,
            -5.6,
            -7.2,
            -7.2,
            -1.11022e-15,
            -1.11022e-15,
        ],
    },
    EqzPreset {
        name: "fullbass",
        bands: 10,
        preamp: 5.0,
        amp: [-8.0, 9.6, 9.6, 5.6, 1.6, -4.0, -8.0, -10.4, -11.2, -11.2],
    },
    EqzPreset {
        name: "fullbasstreble",
        bands: 10,
        preamp: 4.0,
        amp: [
            7.2,
            5.6,
            -1.11022e-15,
            -7.2,
            -4.8,
            1.6,
            8.0,
            11.2,
            12.0,
            12.0,
        ],
    },
    EqzPreset {
        name: "fulltreble",
        bands: 10,
        preamp: 3.0,
        amp: [-9.6, -9.6, -9.6, -4.0, 2.4, 11.2, 16.0, 16.0, 16.0, 16.8],
    },
    EqzPreset {
        name: "headphones",
        bands: 10,
        preamp: 4.0,
        amp: [4.8, 11.2, 5.6, -3.2, -2.4, 1.6, 4.8, 9.6, 12.8, 14.4],
    },
    EqzPreset {
        name: "largehall",
        bands: 10,
        preamp: 5.0,
        amp: [
            10.4,
            10.4,
            5.6,
            5.6,
            -1.11022e-15,
            -4.8,
            -4.8,
            -4.8,
            -1.11022e-15,
            -1.11022e-15,
        ],
    },
    EqzPreset {
        name: "live",
        bands: 10,
        preamp: 7.0,
        amp: [
            -4.8,
            -1.11022e-15,
            4.0,
            5.6,
            5.6,
            5.6,
            4.0,
            2.4,
            2.4,
            2.4,
        ],
    },
    EqzPreset {
        name: "party",
        bands: 10,
        preamp: 6.0,
        amp: [
            7.2,
            7.2,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            7.2,
            7.2,
        ],
    },
    EqzPreset {
        name: "pop",
        bands: 10,
        preamp: 6.0,
        amp: [
            -1.6,
            4.8,
            7.2,
            8.0,
            5.6,
            -1.11022e-15,
            -2.4,
            -2.4,
            -1.6,
            -1.6,
        ],
    },
    EqzPreset {
        name: "reggae",
        bands: 10,
        preamp: 8.0,
        amp: [
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -5.6,
            -1.11022e-15,
            6.4,
            6.4,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
        ],
    },
    EqzPreset {
        name: "rock",
        bands: 10,
        preamp: 5.0,
        amp: [8.0, 4.8, -5.6, -8.0, -3.2, 4.0, 8.8, 11.2, 11.2, 11.2],
    },
    EqzPreset {
        name: "ska",
        bands: 10,
        preamp: 6.0,
        amp: [
            -2.4,
            -4.8,
            -4.0,
            -1.11022e-15,
            4.0,
            5.6,
            8.8,
            9.6,
            11.2,
            9.6,
        ],
    },
    EqzPreset {
        name: "soft",
        bands: 10,
        preamp: 5.0,
        amp: [
            4.8,
            1.6,
            -1.11022e-15,
            -2.4,
            -1.11022e-15,
            4.0,
            8.0,
            9.6,
            11.2,
            12.0,
        ],
    },
    EqzPreset {
        name: "softrock",
        bands: 10,
        preamp: 7.0,
        amp: [
            4.0,
            4.0,
            2.4,
            -1.11022e-15,
            -4.0,
            -5.6,
            -3.2,
            -1.11022e-15,
            2.4,
            8.8,
        ],
    },
    EqzPreset {
        name: "techno",
        bands: 10,
        preamp: 5.0,
        amp: [
            8.0,
            5.6,
            -1.11022e-15,
            -5.6,
            -4.8,
            -1.11022e-15,
            8.0,
            9.6,
            9.6,
            8.8,
        ],
    },
];

/// VLC audio output variable interface used by Lua equalizer bindings.
pub trait AudioOutput {
    /// Reads a typed variable (`var_Get*`).
    fn var_get(&self, name: &str) -> Option<&VlcValue>;

    /// Reads an inherited variable (`var_Inherit*`), falling back to `var_get`.
    fn var_inherit(&self, name: &str) -> Option<&VlcValue> {
        self.var_get(name)
    }

    /// Writes a typed variable (`var_Set*`).
    fn var_set(&mut self, name: &str, value: VlcValue);

    /// Enables or disables an audio filter (`aout_EnableFilter`).
    fn enable_filter(&mut self, name: &str, enable: bool) {
        let current = self
            .var_get("audio-filter")
            .and_then(|v| match v {
                VlcValue::String(s) => Some(s.as_str()),
                _ => None,
            })
            .unwrap_or("");
        let updated = update_filter_list(current, name, enable);
        self.var_set("audio-filter", VlcValue::String(updated));
    }

    /// Returns a non-empty string variable (`var_GetNonEmptyString`).
    fn var_get_non_empty_string(&self, name: &str) -> Option<String> {
        match self.var_get(name) {
            Some(VlcValue::String(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        }
    }

    /// Returns an arbitrary string variable (`var_GetString`), defaulting to `""`.
    fn var_get_string(&self, name: &str) -> String {
        match self.var_get(name) {
            Some(VlcValue::String(s)) => s.clone(),
            _ => String::new(),
        }
    }

    /// Returns an inherited string variable (`var_InheritString`).
    fn var_inherit_string(&self, name: &str) -> Option<String> {
        match self.var_inherit(name) {
            Some(VlcValue::String(s)) => Some(s.clone()),
            _ => None,
        }
    }

    /// Returns a float variable (`var_GetFloat`), defaulting to `0.0`.
    fn var_get_float(&self, name: &str) -> f32 {
        match self.var_get(name) {
            Some(VlcValue::Float(f)) => *f,
            Some(VlcValue::Int(i)) => *i as f32,
            _ => 0.0,
        }
    }

    /// Sets a float variable (`var_SetFloat`).
    fn var_set_float(&mut self, name: &str, val: f32) {
        self.var_set(name, VlcValue::Float(val));
    }

    /// Sets a string variable (`var_SetString`).
    fn var_set_string(&mut self, name: &str, val: &str) {
        self.var_set(name, VlcValue::String(val.to_string()));
    }
}

/// Concrete in-memory `audio_output_t` state for equalizer operations.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AudioOutputState {
    vars: HashMap<String, VlcValue>,
    inherited: HashMap<String, VlcValue>,
}

impl AudioOutputState {
    /// Creates an empty audio output state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an audio output state with equalizer defaults enabled or disabled.
    pub fn with_equalizer(enabled: bool) -> Self {
        let mut state = Self::new();
        if enabled {
            state.var_set_string("audio-filter", "equalizer");
        }
        state.var_set_float("equalizer-preamp", 12.0);
        state.var_set_string(
            "equalizer-bands",
            "0.0 0.0 0.0 0.0 0.0 0.0 0.0 0.0 0.0 0.0",
        );
        state
    }

    /// Sets an inherited/parent fallback variable (`var_Inherit*` source).
    pub fn set_inherited(&mut self, name: impl Into<String>, value: VlcValue) {
        self.inherited.insert(name.into(), value);
    }
}

impl AudioOutput for AudioOutputState {
    fn var_get(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name)
    }

    fn var_inherit(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name).or_else(|| self.inherited.get(name))
    }

    fn var_set(&mut self, name: &str, value: VlcValue) {
        self.vars.insert(name.to_string(), value);
    }
}

/// Updates a colon-separated `audio-filter` list as `aout_EnableFilter` does.
fn update_filter_list(current: &str, filter_name: &str, enable: bool) -> String {
    let mut parts: Vec<&str> = current.split(':').filter(|s| !s.is_empty()).collect();
    if enable {
        if !parts.contains(&filter_name) {
            parts.push(filter_name);
        }
    } else {
        parts.retain(|&part| part != filter_name);
    }
    parts.join(":")
}

/// Checks whether `"equalizer"` is present in `"audio-filter"` via `var_GetNonEmptyString`.
fn has_equalizer_filter(aout: &dyn AudioOutput) -> bool {
    aout.var_get_non_empty_string("audio-filter")
        .is_some_and(|af| af.contains("equalizer"))
}

/// Parses a C-locale floating-point prefix (`strtof(s, &end)`).
///
/// Returns `(parsed_value, remaining_slice)`. If no valid float prefix is found,
/// returns `(0.0, input)` matching C `strtof` semantics.
pub fn parse_c_strtof(input: &str) -> (f32, &str) {
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    if i >= bytes.len() {
        return (0.0, input);
    }

    let num_start = i;
    if bytes[i] == b'+' || bytes[i] == b'-' {
        i += 1;
    }

    // Check inf / infinity / nan
    let tail_bytes = &bytes[i..];
    if let Some(prefix3) = tail_bytes.get(..3) {
        if prefix3.eq_ignore_ascii_case(b"inf") {
            let mut end = i + 3;
            if tail_bytes
                .get(..8)
                .is_some_and(|prefix8| prefix8.eq_ignore_ascii_case(b"infinity"))
            {
                end = i + 8;
            }
            let val = input[num_start..end].parse::<f32>().unwrap_or(f32::INFINITY);
            return (val, &input[end..]);
        }
        if prefix3.eq_ignore_ascii_case(b"nan") {
            let end = i + 3;
            let val = input[num_start..end].parse::<f32>().unwrap_or(f32::NAN);
            return (val, &input[end..]);
        }
    }

    let mut digit_count = 0usize;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
        digit_count += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
            digit_count += 1;
        }
    }
    if digit_count == 0 {
        return (0.0, input);
    }

    // Optional exponent (only consume if followed by at least one digit)
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let mut exp_idx = i + 1;
        if exp_idx < bytes.len() && (bytes[exp_idx] == b'+' || bytes[exp_idx] == b'-') {
            exp_idx += 1;
        }
        let exp_digit_start = exp_idx;
        while exp_idx < bytes.len() && bytes[exp_idx].is_ascii_digit() {
            exp_idx += 1;
        }
        if exp_idx > exp_digit_start {
            i = exp_idx;
        }
    }

    let val = input[num_start..i].parse::<f32>().unwrap_or(0.0);
    (val, &input[i..])
}

/// Replaces the `band_id`-th float in an `"equalizer-bands"` string,
/// mirroring `vlclua_equalizer_set`'s `strtof` + `"%s %.1f%s"` splicing.
pub fn splice_equalizer_band(bands: &str, band_id: usize, level: f32) -> Option<String> {
    if band_id >= EQZ_BANDS_MAX {
        return None;
    }

    let mut cursor = bands;
    let mut remaining = band_id;
    while remaining > 0 {
        let (_, next) = parse_c_strtof(cursor);
        cursor = next;
        remaining -= 1;
    }

    let split_idx = bands.len() - cursor.len();
    let prefix = &bands[..split_idx];

    let after_sep = if let Some(ch) = cursor.chars().next() {
        &cursor[ch.len_utf8()..]
    } else {
        cursor
    };

    let (_, suffix) = parse_c_strtof(after_sep);
    Some(format!("{prefix} {level:.1}{suffix}"))
}

/// Gets the preamp level if `"equalizer"` is active in `"audio-filter"`.
pub fn preamp_get(aout: Option<&dyn AudioOutput>) -> Option<f32> {
    let aout = aout?;
    if !has_equalizer_filter(aout) {
        return None;
    }
    Some(aout.var_get_float("equalizer-preamp"))
}

/// Sets the preamp level if `"equalizer"` is active in `"audio-filter"`.
///
/// Returns `true` if updated, `false` otherwise.
pub fn preamp_set(aout: Option<&mut (dyn AudioOutput + '_)>, level: f32) -> bool {
    let Some(aout) = aout else {
        return false;
    };
    if !has_equalizer_filter(aout) {
        return false;
    }
    aout.var_set_float("equalizer-preamp", level);
    true
}

/// Returns equalizer band levels formatted as `"band id=\"N\"" -> "<float>"` (`%f`).
pub fn equalizer_get(aout: Option<&dyn AudioOutput>) -> Option<BTreeMap<String, String>> {
    let aout = aout?;
    if !has_equalizer_filter(aout) {
        return None;
    }
    let bands_str = aout.var_get_non_empty_string("equalizer-bands")?;

    let mut cursor = bands_str.as_str();
    let mut table = BTreeMap::new();
    for i in 0..EQZ_BANDS_MAX {
        let (level, next) = parse_c_strtof(cursor);
        cursor = next;
        table.insert(format!("band id=\"{i}\""), format!("{level:.6}"));
    }
    Some(table)
}

/// Sets the equalizer level for `band_id` (`0..=9`).
pub fn equalizer_set(
    aout: Option<&mut (dyn AudioOutput + '_)>,
    band_id: i32,
    level: f32,
) -> bool {
    if !(0..EQZ_BANDS_MAX as i32).contains(&band_id) {
        return false;
    }
    let Some(aout) = aout else {
        return false;
    };
    if !has_equalizer_filter(aout) {
        return false;
    }

    let bands = aout.var_get_string("equalizer-bands");
    if let Some(updated) = splice_equalizer_band(&bands, band_id as usize, level) {
        aout.var_set_string("equalizer-bands", &updated);
        true
    } else {
        false
    }
}

/// Sets the equalizer preset specified by `preset_id` (`0..NB_PRESETS`).
pub fn equalizer_set_preset(
    aout: Option<&mut (dyn AudioOutput + '_)>,
    preset_id: i32,
) -> bool {
    if preset_id < 0 || (preset_id as usize) >= NB_PRESETS {
        return false;
    }
    let Some(aout) = aout else {
        return false;
    };

    if aout
        .var_inherit_string("audio-filter")
        .is_some_and(|af| af.contains("equalizer"))
    {
        aout.var_set_string("equalizer-preset", PRESET_LIST[preset_id as usize]);
        true
    } else {
        false
    }
}

/// Enables or disables the `"equalizer"` audio filter.
pub fn equalizer_enable(aout: Option<&mut (dyn AudioOutput + '_)>, state: bool) {
    if let Some(aout) = aout {
        aout.enable_filter("equalizer", state);
    }
}

/// Returns preset names mapped as `"preset id=\"N\"" -> "<Preset Name>"`.
pub fn equalizer_get_presets() -> BTreeMap<String, String> {
    let mut table = BTreeMap::new();
    for (i, &label) in PRESET_LIST_TEXT.iter().enumerate() {
        table.insert(format!("preset id=\"{i}\""), label.to_string());
    }
    table
}

/// Lua value representation for the self-contained Lua C-API bridge.
#[derive(Debug, Clone)]
pub enum LuaValue {
    Nil,
    Bool(bool),
    Number(f64),
    String(String),
    Function(LuaCFunction),
    Table(BTreeMap<String, LuaValue>),
}

impl PartialEq for LuaValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Nil, Self::Nil) => true,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Number(a), Self::Number(b)) => a == b,
            (Self::String(a), Self::String(b)) => a == b,
            (Self::Function(a), Self::Function(b)) => (*a as usize) == (*b as usize),
            (Self::Table(a), Self::Table(b)) => a == b,
            _ => false,
        }
    }
}

/// Lua C function signature (`int (*lua_CFunction)(lua_State *)`).
pub type LuaCFunction = fn(&mut LuaState) -> i32;

/// Lua function registration entry (`luaL_Reg`).
#[derive(Debug, Clone, Copy)]
pub struct LuaLReg {
    pub name: &'static str,
    pub func: LuaCFunction,
}

/// Minimal safe Rust `lua_State` supporting `modules/lua/libs/equalizer.c`.
pub struct LuaState {
    stack: Vec<LuaValue>,
    aout: Option<Box<dyn AudioOutput>>,
}

impl Default for LuaState {
    fn default() -> Self {
        Self::new()
    }
}

impl LuaState {
    /// Creates an empty `LuaState` with no attached audio output.
    pub fn new() -> Self {
        Self {
            stack: Vec::new(),
            aout: None,
        }
    }

    /// Creates a `LuaState` with an attached `AudioOutput`.
    pub fn with_aout(aout: Box<dyn AudioOutput>) -> Self {
        Self {
            stack: Vec::new(),
            aout: Some(aout),
        }
    }

    /// Attaches or replaces the internal `audio_output_t` handle.
    pub fn set_aout(&mut self, aout: Option<Box<dyn AudioOutput>>) {
        self.aout = aout;
    }

    /// Returns an immutable reference to the attached `AudioOutput`, if any.
    pub fn aout(&self) -> Option<&dyn AudioOutput> {
        self.aout.as_deref()
    }

    /// Returns a mutable reference to the attached `AudioOutput`, if any.
    pub fn aout_mut(&mut self) -> Option<&mut (dyn AudioOutput + 'static)> {
        match self.aout.as_deref_mut() {
            Some(aout) => Some(aout),
            None => None,
        }
    }

    /// Returns the number of elements on the Lua stack.
    pub fn get_top(&self) -> usize {
        self.stack.len()
    }

    /// Clears the Lua stack.
    pub fn clear_stack(&mut self) {
        self.stack.clear();
    }

    /// Pushes a `LuaValue` onto the stack.
    pub fn push_value(&mut self, val: LuaValue) {
        self.stack.push(val);
    }

    /// Pops the top value from the stack.
    pub fn pop_value(&mut self) -> Option<LuaValue> {
        self.stack.pop()
    }

    /// Peeks at a 1-based (or negative) Lua stack index.
    pub fn get(&self, idx: i32) -> Option<&LuaValue> {
        let pos = self.resolve_index(idx)?;
        self.stack.get(pos)
    }

    /// `lua_pushnumber`
    pub fn push_number(&mut self, n: f64) {
        self.stack.push(LuaValue::Number(n));
    }

    /// `lua_pushstring`
    pub fn push_string(&mut self, s: impl Into<String>) {
        self.stack.push(LuaValue::String(s.into()));
    }

    /// `lua_pushboolean`
    pub fn push_boolean(&mut self, b: bool) {
        self.stack.push(LuaValue::Bool(b));
    }

    /// `lua_newtable`
    pub fn new_table(&mut self) {
        self.stack.push(LuaValue::Table(BTreeMap::new()));
    }

    /// `lua_setfield(L, idx, key)`: pops top value and sets `table[key] = value`.
    pub fn set_field(&mut self, idx: i32, key: &str) -> VlcResult<()> {
        if self.stack.is_empty() {
            return Err(VlcError::InvalidArg(
                "lua stack underflow on set_field".into(),
            ));
        }
        let pos = self
            .resolve_index(idx)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid lua stack index: {idx}")))?;
        if pos == self.stack.len() - 1 {
            return Err(VlcError::InvalidArg(
                "cannot set_field onto the popped value itself".into(),
            ));
        }
        if !matches!(self.stack.get(pos), Some(LuaValue::Table(_))) {
            return Err(VlcError::InvalidArg("target lua value is not a table".into()));
        }
        let val = self
            .stack
            .pop()
            .ok_or_else(|| VlcError::InvalidArg("lua stack underflow on set_field".into()))?;
        match self.stack.get_mut(pos) {
            Some(LuaValue::Table(map)) => {
                map.insert(key.to_string(), val);
                Ok(())
            }
            _ => Err(VlcError::InvalidArg("target lua value is not a table".into())),
        }
    }

    /// `luaL_register(L, None, reg)` into the table at the top of the stack.
    pub fn register_lib(&mut self, reg: &[LuaLReg]) -> VlcResult<()> {
        match self.stack.last_mut() {
            Some(LuaValue::Table(map)) => {
                for entry in reg {
                    map.insert(entry.name.to_string(), LuaValue::Function(entry.func));
                }
                Ok(())
            }
            _ => Err(VlcError::InvalidArg(
                "top of lua stack must be a table for luaL_register".into(),
            )),
        }
    }

    /// `luaL_checknumber(L, idx)`
    pub fn check_number(&self, idx: i32) -> VlcResult<f64> {
        match self.get(idx) {
            Some(LuaValue::Number(n)) => Ok(*n),
            Some(LuaValue::String(s)) => s
                .trim()
                .parse::<f64>()
                .map_err(|_| VlcError::InvalidArg(format!("expected number at index {idx}"))),
            _ => Err(VlcError::InvalidArg(format!(
                "expected number at index {idx}"
            ))),
        }
    }

    /// `luaL_checkboolean(L, idx)`
    pub fn check_boolean(&self, idx: i32) -> VlcResult<bool> {
        match self.get(idx) {
            Some(LuaValue::Bool(b)) => Ok(*b),
            Some(LuaValue::Nil) => Ok(false),
            Some(_) => Ok(true),
            None => Err(VlcError::InvalidArg(format!(
                "missing boolean argument at index {idx}"
            ))),
        }
    }

    fn resolve_index(&self, idx: i32) -> Option<usize> {
        let len = self.stack.len();
        if idx > 0 {
            let pos = (idx as usize).checked_sub(1)?;
            (pos < len).then_some(pos)
        } else if idx < 0 {
            let abs = idx.unsigned_abs() as usize;
            len.checked_sub(abs)
        } else {
            None
        }
    }
}

/// Lua binding: `vlclua_preamp_get`.
pub fn vlclua_preamp_get(l: &mut LuaState) -> i32 {
    match preamp_get(l.aout()) {
        Some(preamp) => {
            l.push_number(preamp as f64);
            1
        }
        None => 0,
    }
}

/// Lua binding: `vlclua_preamp_set`.
pub fn vlclua_preamp_set(l: &mut LuaState) -> i32 {
    let Ok(level) = l.check_number(1) else {
        return 0;
    };
    if preamp_set(l.aout_mut(), level as f32) {
        1
    } else {
        0
    }
}

/// Lua binding: `vlclua_equalizer_get`.
pub fn vlclua_equalizer_get(l: &mut LuaState) -> i32 {
    let Some(bands) = equalizer_get(l.aout()) else {
        return 0;
    };
    let mut table = BTreeMap::new();
    for (k, v) in bands {
        table.insert(k, LuaValue::String(v));
    }
    l.push_value(LuaValue::Table(table));
    1
}

/// Lua binding: `vlclua_equalizer_set`.
pub fn vlclua_equalizer_set(l: &mut LuaState) -> i32 {
    let Ok(band_id) = l.check_number(1) else {
        return 0;
    };
    let Ok(level) = l.check_number(2) else {
        return 0;
    };
    let _ = equalizer_set(l.aout_mut(), band_id as i32, level as f32);
    0
}

/// Lua binding: `vlclua_equalizer_setpreset`.
pub fn vlclua_equalizer_setpreset(l: &mut LuaState) -> i32 {
    let Ok(preset_id) = l.check_number(1) else {
        return 0;
    };
    if equalizer_set_preset(l.aout_mut(), preset_id as i32) {
        1
    } else {
        0
    }
}

/// Lua binding: `vlclua_equalizer_enable`.
pub fn vlclua_equalizer_enable(l: &mut LuaState) -> i32 {
    let Ok(state) = l.check_boolean(1) else {
        return 0;
    };
    equalizer_enable(l.aout_mut(), state);
    0
}

/// Lua binding: `vlclua_equalizer_get_presets`.
pub fn vlclua_equalizer_get_presets(l: &mut LuaState) -> i32 {
    let mut table = BTreeMap::new();
    for (k, v) in equalizer_get_presets() {
        table.insert(k, LuaValue::String(v));
    }
    l.push_value(LuaValue::Table(table));
    1
}

/// Registration table (`vlclua_equalizer_reg`).
pub const VLCLUA_EQUALIZER_REG: &[LuaLReg] = &[
    LuaLReg {
        name: "preampget",
        func: vlclua_preamp_get,
    },
    LuaLReg {
        name: "preampset",
        func: vlclua_preamp_set,
    },
    LuaLReg {
        name: "equalizerget",
        func: vlclua_equalizer_get,
    },
    LuaLReg {
        name: "equalizerset",
        func: vlclua_equalizer_set,
    },
    LuaLReg {
        name: "enable",
        func: vlclua_equalizer_enable,
    },
    LuaLReg {
        name: "presets",
        func: vlclua_equalizer_get_presets,
    },
    LuaLReg {
        name: "setpreset",
        func: vlclua_equalizer_setpreset,
    },
];

/// Registers the `equalizer` table on the parent table at the top of the Lua stack (`luaopen_equalizer`).
pub fn luaopen_equalizer(l: &mut LuaState) -> VlcResult<()> {
    l.new_table();
    l.register_lib(VLCLUA_EQUALIZER_REG)?;
    l.set_field(-2, "equalizer")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preamp_and_enable_respect_audio_filter_state() {
        let mut aout = AudioOutputState::with_equalizer(false);
        assert_eq!(preamp_get(Some(&aout)), None);
        assert!(!preamp_set(Some(&mut aout), 6.5));

        equalizer_enable(Some(&mut aout), true);
        assert_eq!(
            aout.var_get_non_empty_string("audio-filter").as_deref(),
            Some("equalizer")
        );
        assert!(preamp_set(Some(&mut aout), 6.5));
        assert_eq!(preamp_get(Some(&aout)), Some(6.5));

        equalizer_enable(Some(&mut aout), false);
        assert_eq!(preamp_get(Some(&aout)), None);
    }

    #[test]
    fn equalizer_get_and_set_bands_roundtrip() {
        let mut aout = AudioOutputState::with_equalizer(true);
        assert!(equalizer_set(Some(&mut aout), 3, -4.37));
        assert!(equalizer_set(Some(&mut aout), 0, 7.5));
        assert!(!equalizer_set(Some(&mut aout), -1, 1.0));
        assert!(!equalizer_set(Some(&mut aout), 10, 1.0));

        let table = equalizer_get(Some(&aout)).expect("equalizer bands table");
        assert_eq!(table.len(), EQZ_BANDS_MAX);
        assert_eq!(table.get("band id=\"0\"").map(String::as_str), Some("7.500000"));
        assert_eq!(table.get("band id=\"3\"").map(String::as_str), Some("-4.400000"));
        assert_eq!(table.get("band id=\"9\"").map(String::as_str), Some("0.000000"));
    }

    #[test]
    fn presets_and_setpreset_work_with_inherited_filter() {
        let presets = equalizer_get_presets();
        assert_eq!(presets.len(), NB_PRESETS);
        assert_eq!(presets.get("preset id=\"0\"").map(String::as_str), Some("Flat"));
        assert_eq!(
            presets.get("preset id=\"17\"").map(String::as_str),
            Some("Techno")
        );

        let mut aout = AudioOutputState::new();
        assert!(!equalizer_set_preset(Some(&mut aout), 0));

        aout.set_inherited("audio-filter", VlcValue::String("compressor:equalizer".into()));
        assert!(!equalizer_set_preset(Some(&mut aout), -1));
        assert!(!equalizer_set_preset(Some(&mut aout), NB_PRESETS as i32));
        assert!(equalizer_set_preset(Some(&mut aout), 13));
        assert_eq!(aout.var_get_string("equalizer-preset"), "rock");
    }

    #[test]
    fn luaopen_equalizer_registers_all_seven_functions() {
        let mut l = LuaState::with_aout(Box::new(AudioOutputState::with_equalizer(true)));
        l.new_table();
        luaopen_equalizer(&mut l).expect("luaopen_equalizer succeeds");

        let root = match l.pop_value() {
            Some(LuaValue::Table(t)) => t,
            other => panic!("expected root table, got {other:?}"),
        };
        let eq_table = match root.get("equalizer") {
            Some(LuaValue::Table(t)) => t,
            other => panic!("expected equalizer table, got {other:?}"),
        };
        assert_eq!(eq_table.len(), 7);
        for reg in VLCLUA_EQUALIZER_REG {
            assert!(matches!(eq_table.get(reg.name), Some(LuaValue::Function(_))));
        }

        l.clear_stack();
        l.push_number(4.0);
        assert_eq!(vlclua_preamp_set(&mut l), 1);
        l.clear_stack();
        assert_eq!(vlclua_preamp_get(&mut l), 1);
        assert_eq!(l.pop_value(), Some(LuaValue::Number(4.0)));
    }

    #[test]
    fn lua_bindings_exercise_bands_presets_and_enable() {
        let mut l = LuaState::with_aout(Box::new(AudioOutputState::with_equalizer(false)));

        // Disabled initially -> equalizerget returns 0
        assert_eq!(vlclua_equalizer_get(&mut l), 0);

        // Enable via Lua binding
        l.push_boolean(true);
        assert_eq!(vlclua_equalizer_enable(&mut l), 0);

        // Set band 2 to 3.25
        l.clear_stack();
        l.push_number(2.0);
        l.push_number(3.25);
        assert_eq!(vlclua_equalizer_set(&mut l), 0);

        // Read bands back
        l.clear_stack();
        assert_eq!(vlclua_equalizer_get(&mut l), 1);
        let bands = match l.pop_value() {
            Some(LuaValue::Table(t)) => t,
            other => panic!("expected bands table, got {other:?}"),
        };
        assert_eq!(
            bands.get("band id=\"2\""),
            Some(&LuaValue::String("3.200000".to_string()))
        );

        // Set preset 1 ("classical")
        l.clear_stack();
        l.push_number(1.0);
        assert_eq!(vlclua_equalizer_setpreset(&mut l), 1);
        assert_eq!(
            l.aout().unwrap().var_get_string("equalizer-preset"),
            "classical"
        );

        // Presets table via Lua binding
        l.clear_stack();
        assert_eq!(vlclua_equalizer_get_presets(&mut l), 1);
        let presets = match l.pop_value() {
            Some(LuaValue::Table(t)) => t,
            other => panic!("expected presets table, got {other:?}"),
        };
        assert_eq!(presets.len(), NB_PRESETS);
        assert_eq!(
            presets.get("preset id=\"1\""),
            Some(&LuaValue::String("Classical".to_string()))
        );
    }

    #[test]
    fn parse_c_strtof_handles_specials_and_utf8() {
        let (v, rem) = parse_c_strtof("  -1.5e2 rest");
        assert!((v - (-150.0)).abs() < 1e-4);
        assert_eq!(rem, " rest");

        let (v, rem) = parse_c_strtof("Infinity!");
        assert!(v.is_infinite() && v.is_sign_positive());
        assert_eq!(rem, "!");

        let (v, rem) = parse_c_strtof("ééé");
        assert_eq!(v, 0.0);
        assert_eq!(rem, "ééé");
    }
}
