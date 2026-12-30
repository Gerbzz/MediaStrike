//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/extended/extended_panels.cpp`
//! (with declarations from `extended_panels.hpp` and preset tables from
//! `modules/audio_filter/equalizer_presets.h`).
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/dialogs/extended/extended_panels.cpp`
//! - Copyright (C) 2006-2013 the VideoLAN team
//! - Authors: Clément Stenac <zorglub@videolan.org>,
//!            Antoine Cellerier <dionoea@videolan.org>,
//!            Jean-Baptiste Kempf <jb@videolan.org>
//! - License: GPL-2.0-or-later (compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later)

use std::collections::HashMap;

use crate::prelude::*;

/// Number of bands in the 10-band graphic equalizer (`BANDS` / `EQZ_BANDS_MAX`).
pub const EQZ_BANDS_MAX: usize = 10;
/// Alias matching `#define BANDS 10` in `extended_panels.hpp`.
pub const BANDS: usize = EQZ_BANDS_MAX;
/// Number of built-in equalizer presets (`NB_PRESETS`).
pub const NB_PRESETS: usize = 18;

/// VLC 10-band equalizer center frequencies in Hz (`f_vlc_frequency_table_10b`).
pub const F_VLC_FREQUENCY_TABLE_10B: [f32; EQZ_BANDS_MAX] = [
    60.0, 170.0, 310.0, 600.0, 1000.0, 3000.0, 6000.0, 12000.0, 14000.0, 16000.0,
];

/// ISO 10-band equalizer center frequencies in Hz (`f_iso_frequency_table_10b`).
pub const F_ISO_FREQUENCY_TABLE_10B: [f32; EQZ_BANDS_MAX] = [
    31.25, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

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

/// Human-readable equalizer preset display labels (`preset_list_text`).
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
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct EqzPreset {
    pub name: &'static str,
    pub i_band: usize,
    pub f_preamp: f32,
    pub f_amp: [f32; EQZ_BANDS_MAX],
}

/// Built-in 10-band equalizer presets (`eqz_preset_10b`).
pub const EQZ_PRESET_10B: [EqzPreset; NB_PRESETS] = [
    EqzPreset {
        name: "flat",
        i_band: 10,
        f_preamp: 12.0,
        f_amp: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    },
    EqzPreset {
        name: "classical",
        i_band: 10,
        f_preamp: 12.0,
        f_amp: [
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
        i_band: 10,
        f_preamp: 6.0,
        f_amp: [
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
        i_band: 10,
        f_preamp: 5.0,
        f_amp: [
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
        i_band: 10,
        f_preamp: 5.0,
        f_amp: [-8.0, 9.6, 9.6, 5.6, 1.6, -4.0, -8.0, -10.4, -11.2, -11.2],
    },
    EqzPreset {
        name: "fullbasstreble",
        i_band: 10,
        f_preamp: 4.0,
        f_amp: [7.2, 5.6, -1.11022e-15, -7.2, -4.8, 1.6, 8.0, 11.2, 12.0, 12.0],
    },
    EqzPreset {
        name: "fulltreble",
        i_band: 10,
        f_preamp: 3.0,
        f_amp: [-9.6, -9.6, -9.6, -4.0, 2.4, 11.2, 16.0, 16.0, 16.0, 16.8],
    },
    EqzPreset {
        name: "headphones",
        i_band: 10,
        f_preamp: 4.0,
        f_amp: [4.8, 11.2, 5.6, -3.2, -2.4, 1.6, 4.8, 9.6, 12.8, 14.4],
    },
    EqzPreset {
        name: "largehall",
        i_band: 10,
        f_preamp: 5.0,
        f_amp: [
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
        i_band: 10,
        f_preamp: 7.0,
        f_amp: [-4.8, -1.11022e-15, 4.0, 5.6, 5.6, 5.6, 4.0, 2.4, 2.4, 2.4],
    },
    EqzPreset {
        name: "party",
        i_band: 10,
        f_preamp: 6.0,
        f_amp: [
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
        i_band: 10,
        f_preamp: 6.0,
        f_amp: [-1.6, 4.8, 7.2, 8.0, 5.6, -1.11022e-15, -2.4, -2.4, -1.6, -1.6],
    },
    EqzPreset {
        name: "reggae",
        i_band: 10,
        f_preamp: 8.0,
        f_amp: [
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
        i_band: 10,
        f_preamp: 5.0,
        f_amp: [8.0, 4.8, -5.6, -8.0, -3.2, 4.0, 8.8, 11.2, 11.2, 11.2],
    },
    EqzPreset {
        name: "ska",
        i_band: 10,
        f_preamp: 6.0,
        f_amp: [-2.4, -4.8, -4.0, -1.11022e-15, 4.0, 5.6, 8.8, 9.6, 11.2, 9.6],
    },
    EqzPreset {
        name: "soft",
        i_band: 10,
        f_preamp: 5.0,
        f_amp: [4.8, 1.6, -1.11022e-15, -2.4, -1.11022e-15, 4.0, 8.0, 9.6, 11.2, 12.0],
    },
    EqzPreset {
        name: "softrock",
        i_band: 10,
        f_preamp: 7.0,
        f_amp: [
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
        i_band: 10,
        f_preamp: 5.0,
        f_amp: [8.0, 5.6, -1.11022e-15, -5.6, -4.8, -1.11022e-15, 8.0, 9.6, 9.6, 8.8],
    },
];

/// Subtitle delay configuration key for mode (`SUBSDELAY_CFG_MODE`).
pub const SUBSDELAY_CFG_MODE: &str = "subsdelay-mode";
/// Subtitle delay configuration key for factor (`SUBSDELAY_CFG_FACTOR`).
pub const SUBSDELAY_CFG_FACTOR: &str = "subsdelay-factor";
/// Absolute subtitle duration extension mode (`SUBSDELAY_MODE_ABSOLUTE`).
pub const SUBSDELAY_MODE_ABSOLUTE: i64 = 0;
/// Relative-to-source-delay subtitle duration mode (`SUBSDELAY_MODE_RELATIVE_SOURCE_DELAY`).
pub const SUBSDELAY_MODE_RELATIVE_SOURCE_DELAY: i64 = 1;
/// Relative-to-source-content subtitle duration mode (`SUBSDELAY_MODE_RELATIVE_SOURCE_CONTENT`).
pub const SUBSDELAY_MODE_RELATIVE_SOURCE_CONTENT: i64 = 2;

/// SyncWidget spinbox bounds & step constants.
pub const SYNC_MIN_SEC: f64 = -600.0;
pub const SYNC_MAX_SEC: f64 = 600.0;
pub const SYNC_STEP_SEC: f64 = 0.1;
pub const SYNC_DECIMALS: u32 = 3;

/// Subtitle speed spinbox bounds & step constants.
pub const SUB_SPEED_MIN_FPS: f64 = 1.0;
pub const SUB_SPEED_MAX_FPS: f64 = 100.0;
pub const SUB_SPEED_STEP_FPS: f64 = 0.2;

/// Subtitle duration factor spinbox bounds & step constants.
pub const SUB_DURATION_MIN: f64 = 0.0;
pub const SUB_DURATION_MAX: f64 = 20.0;
pub const SUB_DURATION_STEP: f64 = 0.2;

/// V4L2 automatic refresh retry interval in milliseconds.
pub const V4L2_REFRESH_INTERVAL_MS: u32 = 2000;

/// Converts floating-point seconds to microsecond-precision `VlcTick`.
pub fn vlc_tick_from_sec_f64(sec: f64) -> VlcTick {
    (sec * CLOCK_FREQ as f64).round() as VlcTick
}

/// Converts a `VlcTick` to floating-point seconds (`VLCDuration::toSecf()`).
pub fn sec_f64_from_vlc_tick(tick: VlcTick) -> f64 {
    tick as f64 / CLOCK_FREQ as f64
}

/// Checks whether `filter` is present in a colon-separated `filters` chain (`filterIsPresent`).
pub fn filter_is_present(filters: &str, filter: &str) -> bool {
    filters
        .split(':')
        .filter(|part| !part.is_empty())
        .any(|part| part == filter)
}

/// Updates a colon-separated filter chain string by adding or removing `name` (`ChangeFiltersString`).
pub fn change_filters_string(chain: &str, name: &str, add: bool) -> String {
    let mut list: Vec<&str> = chain.split(':').filter(|s| !s.is_empty()).collect();
    if add {
        if !list.contains(&name) {
            list.push(name);
        }
    } else {
        list.retain(|&item| item != name);
    }
    list.join(":")
}

/// Derives the VLC module name from an enabling checkbox/groupbox object name (`ModuleFromWidgetName`).
pub fn module_from_widget_name(object_name: &str) -> String {
    object_name.replace("Enable", "")
}

/// Derives the VLC option name from a Qt widget object name (`OptionFromWidgetName`).
///
/// Strips any occurrence of `"Slider"`, `"Combo"`, `"Dial"`, `"Check"`, `"Spin"`, or `"Text"`,
/// inserts `'-'` before each ASCII uppercase letter, and lowercases the result.
pub fn option_from_widget_name(object_name: &str) -> String {
    const SUFFIXES: [&str; 6] = ["Slider", "Combo", "Dial", "Check", "Spin", "Text"];
    let mut stripped = String::with_capacity(object_name.len());
    let mut i = 0;
    let bytes = object_name.as_bytes();
    while i < bytes.len() {
        let rest = &object_name[i..];
        if let Some(matched) = SUFFIXES.iter().find(|&&tok| rest.starts_with(tok)) {
            i += matched.len();
        } else if let Some(ch) = rest.chars().next() {
            stripped.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    let mut out = String::with_capacity(stripped.len() + 4);
    for ch in stripped.chars() {
        if ch.is_ascii_uppercase() {
            out.push('-');
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch.to_ascii_lowercase());
        }
    }
    out
}

/// Video filter category corresponding to `GetVFilterType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoFilterType {
    VideoSplitter,
    VideoFilter,
    SubSource,
    SubFilter,
}

impl VideoFilterType {
    /// Returns the VLC variable/config key associated with this filter category.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::VideoSplitter => "video-splitter",
            Self::VideoFilter => "video-filter",
            Self::SubSource => "sub-source",
            Self::SubFilter => "sub-filter",
        }
    }

    /// Returns `true` if the filter is a video splitter (cannot be updated live on vout).
    pub const fn is_splitter(self) -> bool {
        matches!(self, Self::VideoSplitter)
    }
}

/// VLC variable base type (`VLC_VAR_CLASS` / `VLC_VAR_TYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcVarType {
    Void,
    Bool,
    Integer,
    String,
    Float,
}

/// Variable metadata and value stored on a VLC object (`vlc_object_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVariable {
    pub var_type: VlcVarType,
    pub has_choice: bool,
    pub is_command: bool,
    pub do_inherit: bool,
    pub value: VlcValue,
    pub text: Option<String>,
    pub min: Option<i64>,
    pub max: Option<i64>,
    pub step: Option<i64>,
    pub int_choices: Vec<(i64, String)>,
    pub str_choices: Vec<(String, String)>,
    pub trigger_count: u64,
}

impl VlcVariable {
    pub fn integer(value: i64) -> Self {
        Self {
            var_type: VlcVarType::Integer,
            has_choice: false,
            is_command: false,
            do_inherit: false,
            value: VlcValue::Int(value),
            text: None,
            min: None,
            max: None,
            step: None,
            int_choices: Vec::new(),
            str_choices: Vec::new(),
            trigger_count: 0,
        }
    }

    pub fn integer_range(value: i64, min: i64, max: i64, step: Option<i64>) -> Self {
        let mut var = Self::integer(value);
        var.min = Some(min);
        var.max = Some(max);
        var.step = step;
        var
    }

    pub fn integer_choices(value: i64, choices: Vec<(i64, String)>) -> Self {
        let mut var = Self::integer(value);
        var.has_choice = true;
        var.int_choices = choices;
        var
    }

    pub fn boolean(value: bool) -> Self {
        Self {
            var_type: VlcVarType::Bool,
            has_choice: false,
            is_command: false,
            do_inherit: false,
            value: VlcValue::Bool(value),
            text: None,
            min: None,
            max: None,
            step: None,
            int_choices: Vec::new(),
            str_choices: Vec::new(),
            trigger_count: 0,
        }
    }

    pub fn float(value: f32) -> Self {
        Self {
            var_type: VlcVarType::Float,
            has_choice: false,
            is_command: false,
            do_inherit: false,
            value: VlcValue::Float(value),
            text: None,
            min: None,
            max: None,
            step: None,
            int_choices: Vec::new(),
            str_choices: Vec::new(),
            trigger_count: 0,
        }
    }

    pub fn string(value: impl Into<String>) -> Self {
        Self {
            var_type: VlcVarType::String,
            has_choice: false,
            is_command: false,
            do_inherit: false,
            value: VlcValue::String(value.into()),
            text: None,
            min: None,
            max: None,
            step: None,
            int_choices: Vec::new(),
            str_choices: Vec::new(),
            trigger_count: 0,
        }
    }

    pub fn void_command(text: impl Into<String>) -> Self {
        Self {
            var_type: VlcVarType::Void,
            has_choice: false,
            is_command: true,
            do_inherit: false,
            value: VlcValue::Void,
            text: Some(text.into()),
            min: None,
            max: None,
            step: None,
            int_choices: Vec::new(),
            str_choices: Vec::new(),
            trigger_count: 0,
        }
    }

    pub fn void_label(text: impl Into<String>) -> Self {
        Self {
            var_type: VlcVarType::Void,
            has_choice: false,
            is_command: false,
            do_inherit: false,
            value: VlcValue::Void,
            text: Some(text.into()),
            min: None,
            max: None,
            step: None,
            int_choices: Vec::new(),
            str_choices: Vec::new(),
            trigger_count: 0,
        }
    }
}

/// Variable store representing a `vlc_object_t` (vout, aout, v4l2, or interface).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcObjectVars {
    pub vars: HashMap<String, VlcVariable>,
}

impl VlcObjectVars {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, name: impl Into<String>, var: VlcVariable) {
        self.vars.insert(name.into(), var);
    }

    pub fn var_type(&self, name: &str) -> Option<VlcVarType> {
        self.vars.get(name).map(|v| v.var_type)
    }

    pub fn get(&self, name: &str) -> Option<&VlcVariable> {
        self.vars.get(name)
    }

    pub fn get_int(&self, name: &str) -> Option<i64> {
        match self.vars.get(name)?.value {
            VlcValue::Int(i) => Some(i),
            VlcValue::Bool(b) => Some(i64::from(b)),
            _ => None,
        }
    }

    pub fn get_bool(&self, name: &str) -> Option<bool> {
        match self.vars.get(name)?.value {
            VlcValue::Bool(b) => Some(b),
            VlcValue::Int(i) => Some(i != 0),
            _ => None,
        }
    }

    pub fn get_float(&self, name: &str) -> Option<f32> {
        match self.vars.get(name)?.value {
            VlcValue::Float(f) => Some(f),
            _ => None,
        }
    }

    pub fn get_string(&self, name: &str) -> Option<&str> {
        match &self.vars.get(name)?.value {
            VlcValue::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn get_non_empty_string(&self, name: &str) -> Option<&str> {
        self.get_string(name).filter(|s| !s.is_empty())
    }

    pub fn set_int(&mut self, name: &str, value: i64) {
        if let Some(var) = self.vars.get_mut(name) {
            var.value = VlcValue::Int(value);
        } else {
            self.vars.insert(name.to_string(), VlcVariable::integer(value));
        }
    }

    pub fn set_bool(&mut self, name: &str, value: bool) {
        if let Some(var) = self.vars.get_mut(name) {
            var.value = VlcValue::Bool(value);
        } else {
            self.vars.insert(name.to_string(), VlcVariable::boolean(value));
        }
    }

    pub fn set_float(&mut self, name: &str, value: f32) {
        if let Some(var) = self.vars.get_mut(name) {
            var.value = VlcValue::Float(value);
        } else {
            self.vars.insert(name.to_string(), VlcVariable::float(value));
        }
    }

    pub fn set_string(&mut self, name: &str, value: impl Into<String>) {
        let s = value.into();
        if let Some(var) = self.vars.get_mut(name) {
            var.value = VlcValue::String(s);
        } else {
            self.vars.insert(name.to_string(), VlcVariable::string(s));
        }
    }

    pub fn trigger_callback(&mut self, name: &str) -> VlcResult<u64> {
        let var = self.vars.get_mut(name).ok_or(VlcError::NoVar)?;
        var.trigger_count += 1;
        Ok(var.trigger_count)
    }
}

/// Configuration item mirroring `module_config_t` (`CONFIG_ITEM_*`).
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigItem {
    pub var_type: VlcVarType,
    pub value: VlcValue,
    pub int_choices: Vec<(i64, String)>,
    pub str_choices: Vec<(String, String)>,
}

impl ConfigItem {
    pub fn integer(value: i64) -> Self {
        Self {
            var_type: VlcVarType::Integer,
            value: VlcValue::Int(value),
            int_choices: Vec::new(),
            str_choices: Vec::new(),
        }
    }

    pub fn integer_choices(value: i64, choices: Vec<(i64, String)>) -> Self {
        Self {
            var_type: VlcVarType::Integer,
            value: VlcValue::Int(value),
            int_choices: choices,
            str_choices: Vec::new(),
        }
    }

    pub fn boolean(value: bool) -> Self {
        Self {
            var_type: VlcVarType::Bool,
            value: VlcValue::Bool(value),
            int_choices: Vec::new(),
            str_choices: Vec::new(),
        }
    }

    pub fn float(value: f32) -> Self {
        Self {
            var_type: VlcVarType::Float,
            value: VlcValue::Float(value),
            int_choices: Vec::new(),
            str_choices: Vec::new(),
        }
    }

    pub fn string(value: impl Into<String>) -> Self {
        Self {
            var_type: VlcVarType::String,
            value: VlcValue::String(value.into()),
            int_choices: Vec::new(),
            str_choices: Vec::new(),
        }
    }

    pub fn string_choices(value: impl Into<String>, choices: Vec<(String, String)>) -> Self {
        Self {
            var_type: VlcVarType::String,
            value: VlcValue::String(value.into()),
            int_choices: Vec::new(),
            str_choices: choices,
        }
    }
}

/// Host context bridging `qt_intf_t`, `PlayerController` (`THEMIM`),
/// module registry (`module_find`/`module_provides`), and VLC config (`config_*`).
#[derive(Debug, Clone, Default)]
pub struct PlayerContext {
    pub intf_vars: VlcObjectVars,
    pub vouts: Vec<VlcObjectVars>,
    pub aout: Option<VlcObjectVars>,
    pub v4l2: Option<VlcObjectVars>,
    pub has_input: bool,
    pub audio_delay: VlcTick,
    pub subtitle_delay: VlcTick,
    pub secondary_subtitle_delay: VlcTick,
    pub subtitle_fps: f64,
    pub config: HashMap<String, ConfigItem>,
    pub modules: HashMap<String, Vec<String>>,
    pub dialog_file_path: String,
    pub config_changes: Vec<(String, VlcValue)>,
    pub logs: Vec<String>,
}

impl PlayerContext {
    /// Creates an empty `PlayerContext` with standard VLC filter modules registered.
    pub fn with_default_modules() -> Self {
        let mut ctx = Self::default();
        ctx.register_default_modules();
        ctx
    }

    /// Registers all video/sub/audio modules referenced by `extended_panels.cpp`.
    pub fn register_default_modules(&mut self) {
        let video_filters = [
            "adjust",
            "extract",
            "posterize",
            "colorthres",
            "sepia",
            "invert",
            "gradient",
            "motionblur",
            "motiondetect",
            "psychedelic",
            "sharpen",
            "ripple",
            "wave",
            "transform",
            "rotate",
            "puzzle",
            "magnify",
            "erase",
            "gradfun",
            "grain",
            "mirror",
            "gaussianblur",
            "antiflicker",
            "hqdn3d",
            "anaglyph",
        ];
        for name in video_filters {
            self.register_module(name, &["video filter"]);
        }
        for name in ["clone", "wall"] {
            self.register_module(name, &["video splitter"]);
        }
        for name in ["marq", "logo"] {
            self.register_module(name, &["sub source"]);
        }
        self.register_module("subsdelay", &["sub filter"]);

        let audio_filters = [
            "equalizer",
            "compressor",
            "expander",
            "limiter",
            "spatializer",
            "stereo_widen",
            "karaoke",
            "scaletempo_pitch",
            "stereo_pan",
        ];
        for name in audio_filters {
            self.register_module(name, &["audio filter"]);
        }
    }

    pub fn register_module(&mut self, name: impl Into<String>, capabilities: &[&str]) {
        self.modules.insert(
            name.into(),
            capabilities.iter().map(|&c| c.to_string()).collect(),
        );
    }

    pub fn module_find(&self, name: &str) -> Option<&[String]> {
        self.modules.get(name).map(|v| v.as_slice())
    }

    pub fn module_provides(&self, name: &str, capability: &str) -> bool {
        self.modules
            .get(name)
            .is_some_and(|caps| caps.iter().any(|c| c == capability))
    }

    /// Resolves `GetVFilterType` for `psz_name`.
    pub fn get_vfilter_type(&mut self, name: &str) -> Option<VideoFilterType> {
        if self.module_find(name).is_none() {
            self.logs
                .push(format!("Unable to find filter module \"{name}\"."));
            return None;
        }
        if self.module_provides(name, "video splitter") {
            Some(VideoFilterType::VideoSplitter)
        } else if self.module_provides(name, "video filter") {
            Some(VideoFilterType::VideoFilter)
        } else if self.module_provides(name, "sub source") {
            Some(VideoFilterType::SubSource)
        } else if self.module_provides(name, "sub filter") {
            Some(VideoFilterType::SubFilter)
        } else {
            self.logs.push("Unknown video filter type.".to_string());
            None
        }
    }

    pub fn var_inherit_string(&self, name: &str) -> Option<String> {
        if let Some(s) = self.intf_vars.get_string(name) {
            return Some(s.to_string());
        }
        if let Some(cfg) = self.config.get(name) {
            if let VlcValue::String(ref s) = cfg.value {
                return Some(s.clone());
            }
        }
        None
    }

    pub fn var_inherit_bool(&self, name: &str) -> bool {
        if let Some(b) = self.intf_vars.get_bool(name) {
            return b;
        }
        if let Some(cfg) = self.config.get(name) {
            return match cfg.value {
                VlcValue::Bool(b) => b,
                VlcValue::Int(i) => i != 0,
                _ => false,
            };
        }
        false
    }

    pub fn var_inherit_integer(&self, name: &str) -> i64 {
        if let Some(i) = self.intf_vars.get_int(name) {
            return i;
        }
        if let Some(cfg) = self.config.get(name) {
            return match cfg.value {
                VlcValue::Int(i) => i,
                VlcValue::Bool(b) => i64::from(b),
                _ => 0,
            };
        }
        0
    }

    /// Reads the inherited value of `option` as `VlcValue`, matching `var_Create(..., DOINHERIT)`
    /// followed by `var_GetChecked`.
    pub fn var_inherit_checked(&mut self, option: &str, expected_type: VlcVarType) -> Option<VlcValue> {
        if let Some(var) = self.intf_vars.get(option) {
            if var.var_type == expected_type {
                return Some(var.value.clone());
            }
        }
        if let Some(cfg) = self.config.get(option) {
            if cfg.var_type == expected_type {
                self.intf_vars.insert(
                    option.to_string(),
                    VlcVariable {
                        var_type: expected_type,
                        has_choice: false,
                        is_command: false,
                        do_inherit: true,
                        value: cfg.value.clone(),
                        text: None,
                        min: None,
                        max: None,
                        step: None,
                        int_choices: cfg.int_choices.clone(),
                        str_choices: cfg.str_choices.clone(),
                        trigger_count: 0,
                    },
                );
                return Some(cfg.value.clone());
            }
        }
        None
    }

    pub fn emit_config_changed(&mut self, name: impl Into<String>, value: VlcValue) {
        self.config_changes.push((name.into(), value));
    }

    /// Implements `ChangeFiltersString`: reads `filter_type` from the primary vout and
    /// returns the updated colon-separated filter chain.
    pub fn change_filters_string(&self, filter_type: &str, name: &str, add: bool) -> String {
        let chain = self
            .vouts
            .first()
            .and_then(|v| v.get_string(filter_type))
            .unwrap_or("");
        change_filters_string(chain, name, add)
    }

    /// Implements `UpdateVFiltersString`: applies non-splitter filter chains on the primary vout.
    pub fn update_vfilters_string(&mut self, filter_type: &str, value: &str) {
        if filter_type != "video-splitter" {
            if let Some(vout) = self.vouts.first_mut() {
                vout.set_string(filter_type, value);
            }
        }
    }

    /// Enables or disables an audio filter on `aout` (`vlc_player_aout_EnableFilter`).
    pub fn aout_enable_filter(&mut self, name: &str, enable: bool) {
        let chain = self
            .aout
            .as_ref()
            .and_then(|a| a.get_string("audio-filter"))
            .unwrap_or("");
        let updated = change_filters_string(chain, name, enable);
        if let Some(aout) = self.aout.as_mut() {
            aout.set_string("audio-filter", updated);
        }
    }
}

/// Widget representation for controls inside `ExtVideo`.
#[derive(Debug, Clone, PartialEq)]
pub enum VideoWidgetKind {
    Slider {
        value: i32,
        tick_interval: i32,
    },
    CheckBox {
        checked: bool,
    },
    SpinBox {
        value: i32,
    },
    DoubleSpinBox {
        value: f64,
    },
    Dial {
        value: i32,
        wrapping: bool,
        notches_visible: bool,
    },
    LineEdit {
        text: String,
    },
    ComboBox {
        items: Vec<(String, VlcValue)>,
        current_index: Option<usize>,
    },
}

/// A named control widget belonging to a parent video filter module.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoControlWidget {
    pub object_name: String,
    pub parent_module_enable: String,
    pub kind: VideoWidgetKind,
}

impl VideoControlWidget {
    pub fn slider(object_name: &str, parent_enable: &str, tick_interval: i32) -> Self {
        Self {
            object_name: object_name.to_string(),
            parent_module_enable: parent_enable.to_string(),
            kind: VideoWidgetKind::Slider {
                value: 0,
                tick_interval,
            },
        }
    }

    pub fn checkbox(object_name: &str, parent_enable: &str) -> Self {
        Self {
            object_name: object_name.to_string(),
            parent_module_enable: parent_enable.to_string(),
            kind: VideoWidgetKind::CheckBox { checked: false },
        }
    }

    pub fn spinbox(object_name: &str, parent_enable: &str) -> Self {
        Self {
            object_name: object_name.to_string(),
            parent_module_enable: parent_enable.to_string(),
            kind: VideoWidgetKind::SpinBox { value: 0 },
        }
    }

    pub fn dial(object_name: &str, parent_enable: &str) -> Self {
        Self {
            object_name: object_name.to_string(),
            parent_module_enable: parent_enable.to_string(),
            kind: VideoWidgetKind::Dial {
                value: 0,
                wrapping: true,
                notches_visible: true,
            },
        }
    }

    pub fn lineedit(object_name: &str, parent_enable: &str) -> Self {
        Self {
            object_name: object_name.to_string(),
            parent_module_enable: parent_enable.to_string(),
            kind: VideoWidgetKind::LineEdit {
                text: String::new(),
            },
        }
    }

    pub fn combobox(object_name: &str, parent_enable: &str) -> Self {
        Self {
            object_name: object_name.to_string(),
            parent_module_enable: parent_enable.to_string(),
            kind: VideoWidgetKind::ComboBox {
                items: Vec::new(),
                current_index: None,
            },
        }
    }
}

/// Crop geometry state in `ExtVideo`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CropSettings {
    pub top: i32,
    pub bottom: i32,
    pub left: i32,
    pub right: i32,
    pub top_bot_sync: bool,
    pub left_right_sync: bool,
    pub bot_disabled: bool,
    pub right_disabled: bool,
}

/// Video effects and crop panel (`ExtVideo`).
#[derive(Debug, Clone)]
pub struct ExtVideo {
    pub filter_enabled: HashMap<String, bool>,
    pub widgets: HashMap<String, VideoControlWidget>,
    pub value_labels: HashMap<String, String>,
    pub crop: CropSettings,
}

impl ExtVideo {
    /// Formats a slider value label matching `ExtVideo::setupSliderValueLabel`.
    pub fn format_slider_value_label(value: i32, tick_interval: i32) -> String {
        if tick_interval == 0 {
            return "0.0".to_string();
        }
        format!("{:.1}", value as f64 / tick_interval as f64)
    }

    /// Constructs and initializes all video filter toggles, options, and value labels.
    pub fn new(ctx: &mut PlayerContext) -> Self {
        let mut this = Self {
            filter_enabled: HashMap::new(),
            widgets: HashMap::new(),
            value_labels: HashMap::new(),
            crop: CropSettings::default(),
        };

        let filters = [
            "adjust",
            "extract",
            "posterize",
            "colorthres",
            "sepia",
            "invert",
            "gradient",
            "motionblur",
            "motiondetect",
            "psychedelic",
            "sharpen",
            "ripple",
            "wave",
            "transform",
            "rotate",
            "puzzle",
            "magnify",
            "clone",
            "wall",
            "erase",
            "marq",
            "logo",
            "gradfun",
            "grain",
            "mirror",
            "gaussianblur",
            "antiflicker",
            "hqdn3d",
            "anaglyph",
        ];
        for filter in filters {
            this.setup_vfilter(ctx, filter);
        }

        let initial_widgets = vec![
            VideoControlWidget::slider("hueSlider", "adjustEnable", 1),
            VideoControlWidget::slider("contrastSlider", "adjustEnable", 100),
            VideoControlWidget::slider("brightnessSlider", "adjustEnable", 100),
            VideoControlWidget::slider("saturationSlider", "adjustEnable", 100),
            VideoControlWidget::slider("gammaSlider", "adjustEnable", 100),
            VideoControlWidget::checkbox("brightnessThresholdCheck", "adjustEnable"),
            VideoControlWidget::lineedit("extractComponentText", "extractEnable"),
            VideoControlWidget::lineedit("colorthresColorText", "colorthresEnable"),
            VideoControlWidget::slider("colorthresSaturationthresSlider", "colorthresEnable", 1),
            VideoControlWidget::slider("colorthresSimilaritythresSlider", "colorthresEnable", 1),
            VideoControlWidget::spinbox("sepiaIntensitySpin", "sepiaEnable"),
            VideoControlWidget::combobox("gradientModeCombo", "gradientEnable"),
            VideoControlWidget::checkbox("gradientColorCheck", "gradientEnable"),
            VideoControlWidget::checkbox("gradientCartoonCheck", "gradientEnable"),
            VideoControlWidget::slider("blurFactorSlider", "motionblurEnable", 1),
            VideoControlWidget::slider("sharpenSigmaSlider", "sharpenEnable", 100),
            VideoControlWidget::combobox("transformTypeCombo", "transformEnable"),
            VideoControlWidget::dial("rotateAngleDial", "rotateEnable"),
            VideoControlWidget::spinbox("puzzleRowsSpin", "puzzleEnable"),
            VideoControlWidget::spinbox("puzzleColsSpin", "puzzleEnable"),
            VideoControlWidget::spinbox("cloneCountSpin", "cloneEnable"),
            VideoControlWidget::spinbox("wallRowsSpin", "wallEnable"),
            VideoControlWidget::spinbox("wallColsSpin", "wallEnable"),
            VideoControlWidget::lineedit("eraseMaskText", "eraseEnable"),
            VideoControlWidget::spinbox("eraseYSpin", "eraseEnable"),
            VideoControlWidget::spinbox("eraseXSpin", "eraseEnable"),
            VideoControlWidget::lineedit("marqMarqueeText", "marqEnable"),
            VideoControlWidget::combobox("marqPositionCombo", "marqEnable"),
            VideoControlWidget::lineedit("logoFileText", "logoEnable"),
            VideoControlWidget::spinbox("logoYSpin", "logoEnable"),
            VideoControlWidget::spinbox("logoXSpin", "logoEnable"),
            VideoControlWidget::slider("logoOpacitySlider", "logoEnable", 1),
            VideoControlWidget::slider("gradfunRadiusSlider", "gradfunEnable", 1),
            VideoControlWidget::slider("grainVarianceSlider", "grainEnable", 1),
            VideoControlWidget::slider("gaussianblurSigmaSlider", "gaussianblurEnable", 10),
            VideoControlWidget::slider("antiflickerSofteningSizeSlider", "antiflickerEnable", 1),
            VideoControlWidget::slider("hqdn3dLumaSpatSlider", "hqdn3dEnable", 1),
            VideoControlWidget::slider("hqdn3dLumaTempSlider", "hqdn3dEnable", 1),
            VideoControlWidget::slider("hqdn3dChromaSpatSlider", "hqdn3dEnable", 1),
            VideoControlWidget::slider("hqdn3dChromaTempSlider", "hqdn3dEnable", 1),
        ];

        for mut widget in initial_widgets {
            let key = widget.object_name.clone();
            this.init_combo_box_items(ctx, &mut widget);
            this.set_widget_value(ctx, &mut widget);
            this.widgets.insert(key, widget);
        }

        for name in ["hue", "brightness", "contrast", "saturation", "gamma"] {
            let slider_name = format!("{name}Slider");
            if let Some(w) = this.widgets.get(&slider_name) {
                if let VideoWidgetKind::Slider {
                    value,
                    tick_interval,
                } = w.kind
                {
                    this.value_labels.insert(
                        format!("{name}ValueLabel"),
                        Self::format_slider_value_label(value, tick_interval),
                    );
                }
            }
        }

        this
    }

    fn setup_vfilter(&mut self, ctx: &mut PlayerContext, name: &str) {
        let Some(filter_type) = ctx.get_vfilter_type(name) else {
            return;
        };
        let Some(filters) = ctx.var_inherit_string(filter_type.as_str()) else {
            return;
        };
        let checked = filter_is_present(&filters, name);
        self.filter_enabled.insert(name.to_string(), checked);
    }

    /// Populates combo-box items from `config_GetIntChoices` / `config_GetPszChoices`.
    pub fn init_combo_box_items(&self, ctx: &mut PlayerContext, widget: &mut VideoControlWidget) {
        let VideoWidgetKind::ComboBox {
            ref mut items,
            ref mut current_index,
        } = widget.kind
        else {
            return;
        };
        let option = option_from_widget_name(&widget.object_name);
        let Some(cfg) = ctx.config.get(&option) else {
            ctx.logs
                .push(format!("Couldn't find option \"{option}\"."));
            return;
        };

        items.clear();
        *current_index = None;
        if matches!(cfg.var_type, VlcVarType::Integer | VlcVarType::Bool) {
            for (val, text) in &cfg.int_choices {
                items.push((text.clone(), VlcValue::Int(*val)));
            }
        } else if cfg.var_type == VlcVarType::String {
            for (val, text) in &cfg.str_choices {
                items.push((text.clone(), VlcValue::String(val.clone())));
            }
        }
    }

    /// Reads the inherited option value and updates the widget state (`ExtVideo::setWidgetValue`).
    pub fn set_widget_value(&self, ctx: &mut PlayerContext, widget: &mut VideoControlWidget) {
        let module = module_from_widget_name(&widget.parent_module_enable);
        let option = option_from_widget_name(&widget.object_name);

        let var_type = ctx
            .config
            .get(&option)
            .map(|c| c.var_type)
            .or_else(|| ctx.intf_vars.var_type(&option));
        let Some(var_type) = var_type else {
            ctx.logs.push(format!(
                "Module {module}'s {option} variable is of an unsupported type"
            ));
            return;
        };

        let Some(val) = ctx.var_inherit_checked(&option, var_type) else {
            return;
        };

        match (var_type, &mut widget.kind, val) {
            (VlcVarType::Integer | VlcVarType::Bool, VideoWidgetKind::Slider { value, .. }, VlcValue::Int(i)) => {
                *value = i as i32;
            }
            (VlcVarType::Integer | VlcVarType::Bool, VideoWidgetKind::CheckBox { checked }, VlcValue::Int(i)) => {
                *checked = i != 0;
            }
            (VlcVarType::Integer | VlcVarType::Bool, VideoWidgetKind::CheckBox { checked }, VlcValue::Bool(b)) => {
                *checked = b;
            }
            (VlcVarType::Integer | VlcVarType::Bool, VideoWidgetKind::SpinBox { value }, VlcValue::Int(i)) => {
                *value = i as i32;
            }
            (VlcVarType::Integer | VlcVarType::Bool, VideoWidgetKind::Dial { value, .. }, VlcValue::Int(i)) => {
                *value = (360 - i as i32).rem_euclid(360);
            }
            (VlcVarType::Integer | VlcVarType::Bool, VideoWidgetKind::LineEdit { text }, VlcValue::Int(i)) => {
                *text = format!("{:06X}", i);
            }
            (
                VlcVarType::Integer | VlcVarType::Bool,
                VideoWidgetKind::ComboBox {
                    items,
                    current_index,
                },
                VlcValue::Int(i),
            ) => {
                *current_index = items
                    .iter()
                    .position(|(_, data)| matches!(data, VlcValue::Int(v) if *v == i));
            }
            (
                VlcVarType::Float,
                VideoWidgetKind::Slider {
                    value,
                    tick_interval,
                },
                VlcValue::Float(f),
            ) => {
                *value = (f as f64 * (*tick_interval as f64)) as i32;
            }
            (VlcVarType::Float, VideoWidgetKind::DoubleSpinBox { value }, VlcValue::Float(f)) => {
                *value = f as f64;
            }
            (VlcVarType::Float, VideoWidgetKind::Dial { value, .. }, VlcValue::Float(f)) => {
                *value = (360 - f.round() as i32).rem_euclid(360);
            }
            (VlcVarType::String, VideoWidgetKind::LineEdit { text }, VlcValue::String(s)) => {
                *text = s;
            }
            (
                VlcVarType::String,
                VideoWidgetKind::ComboBox {
                    items,
                    current_index,
                },
                VlcValue::String(s),
            ) => {
                *current_index = items
                    .iter()
                    .position(|(_, data)| matches!(data, VlcValue::String(v) if v == &s));
            }
            _ => {
                ctx.logs
                    .push("Could not find the correct widget for option".to_string());
            }
        }
    }

    /// Synchronizes crop edges and pushes `crop-*` integers to all active vouts (`ExtVideo::cropChange`).
    pub fn crop_change(&mut self, ctx: &mut PlayerContext) {
        self.crop.bot_disabled = self.crop.top_bot_sync;
        self.crop.right_disabled = self.crop.left_right_sync;
        if self.crop.top_bot_sync {
            self.crop.bottom = self.crop.top;
        }
        if self.crop.left_right_sync {
            self.crop.right = self.crop.left;
        }

        for vout in &mut ctx.vouts {
            vout.set_int("crop-top", self.crop.top as i64);
            vout.set_int("crop-bottom", self.crop.bottom as i64);
            vout.set_int("crop-left", self.crop.left as i64);
            vout.set_int("crop-right", self.crop.right as i64);
        }
    }

    /// Resets all four crop margins to zero (`ExtVideo::clean`).
    pub fn clean(&mut self, ctx: &mut PlayerContext) {
        self.crop.top = 0;
        self.crop.bottom = 0;
        self.crop.left = 0;
        self.crop.right = 0;
        self.crop_change(ctx);
    }

    /// Adds or removes a video/sub filter and updates `configChanged` + vout (`changeVFiltersString`).
    pub fn change_vfilters_string(&mut self, ctx: &mut PlayerContext, name: &str, add: bool) {
        let Some(filter_type) = ctx.get_vfilter_type(name) else {
            return;
        };
        let result = ctx.change_filters_string(filter_type.as_str(), name, add);
        ctx.emit_config_changed(filter_type.as_str(), VlcValue::String(result.clone()));
        ctx.update_vfilters_string(filter_type.as_str(), &result);
    }

    /// Toggles a filter from its enable checkbox/groupbox (`ExtVideo::updateFilters`).
    pub fn update_filters(&mut self, ctx: &mut PlayerContext, widget_name: &str, checked: bool) {
        let module = module_from_widget_name(widget_name);
        self.filter_enabled.insert(module.clone(), checked);
        self.change_vfilters_string(ctx, &module, checked);
    }

    /// Applies a typed option value to the active vout (`ExtVideo::setFilterOption`).
    pub fn set_filter_option(
        &self,
        ctx: &mut PlayerContext,
        module: &str,
        option: &str,
        i_int: i32,
        f_float: f64,
        psz_string: &str,
    ) {
        let var_type = ctx
            .vouts
            .first()
            .and_then(|v| v.var_type(option))
            .or_else(|| ctx.config.get(option).map(|c| c.var_type));

        let Some(var_type) = var_type else {
            ctx.logs.push(format!(
                "Module {module}'s {option} variable is of an unsupported type"
            ));
            return;
        };

        if ctx.vouts.is_empty() {
            return;
        }

        match var_type {
            VlcVarType::Integer => {
                ctx.emit_config_changed(option, VlcValue::Int(i_int as i64));
                if let Some(vout) = ctx.vouts.first_mut() {
                    vout.set_int(option, i_int as i64);
                }
            }
            VlcVarType::Bool => {
                ctx.emit_config_changed(option, VlcValue::Int(i_int as i64));
                if let Some(vout) = ctx.vouts.first_mut() {
                    vout.set_bool(option, i_int != 0);
                }
            }
            VlcVarType::Float => {
                ctx.emit_config_changed(option, VlcValue::Float(f_float as f32));
                if let Some(vout) = ctx.vouts.first_mut() {
                    vout.set_float(option, f_float as f32);
                }
            }
            VlcVarType::String => {
                ctx.emit_config_changed(option, VlcValue::String(psz_string.to_string()));
                if let Some(vout) = ctx.vouts.first_mut() {
                    vout.set_string(option, psz_string);
                }
            }
            VlcVarType::Void => {
                ctx.logs.push(format!(
                    "Module {module}'s {option} variable is of an unsupported type (Void)"
                ));
            }
        }
    }

    /// Reads a widget's current state and applies the derived option (`ExtVideo::updateFilterOptions`).
    pub fn update_filter_options(&mut self, ctx: &mut PlayerContext, widget_name: &str) {
        let Some(widget) = self.widgets.get(widget_name).cloned() else {
            return;
        };
        let module = module_from_widget_name(&widget.parent_module_enable);
        let option = option_from_widget_name(&widget.object_name);

        let mut i_int = -1i32;
        let mut f_float = -1.0f64;
        let mut val = String::new();

        match widget.kind {
            VideoWidgetKind::Slider {
                value,
                tick_interval,
            } => {
                i_int = value;
                f_float = if tick_interval != 0 {
                    value as f64 / tick_interval as f64
                } else {
                    0.0
                };
                if let Some(base) = widget_name.strip_suffix("Slider") {
                    let label_key = format!("{base}ValueLabel");
                    if self.value_labels.contains_key(&label_key) {
                        self.value_labels.insert(
                            label_key,
                            Self::format_slider_value_label(value, tick_interval),
                        );
                    }
                }
            }
            VideoWidgetKind::CheckBox { checked } => {
                i_int = i32::from(checked);
            }
            VideoWidgetKind::SpinBox { value } => {
                i_int = value;
            }
            VideoWidgetKind::DoubleSpinBox { value } => {
                f_float = value;
            }
            VideoWidgetKind::Dial { value, .. } => {
                i_int = (360 - value).rem_euclid(360);
                f_float = i_int as f64;
            }
            VideoWidgetKind::LineEdit { ref text } => {
                i_int = i32::from_str_radix(text.trim(), 16).unwrap_or(0);
                f_float = text.trim().parse::<f64>().unwrap_or(0.0);
                val = text.clone();
            }
            VideoWidgetKind::ComboBox {
                ref items,
                current_index,
            } => {
                if let Some(idx) = current_index {
                    if let Some((_, data)) = items.get(idx) {
                        match data {
                            VlcValue::Int(i) => {
                                i_int = *i as i32;
                                val = i.to_string();
                            }
                            VlcValue::String(s) => {
                                i_int = s.parse::<i32>().unwrap_or(0);
                                val = s.clone();
                            }
                            VlcValue::Bool(b) => {
                                i_int = i32::from(*b);
                                val = b.to_string();
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        self.set_filter_option(ctx, &module, &option, i_int, f_float, &val);
    }

    /// Updates a line-edit path (e.g. `logoFileText` or `eraseMaskText`) with native separators
    /// and applies the filter option immediately (`browseLogo` / `browseEraseFile`).
    pub fn apply_file_path(&mut self, ctx: &mut PlayerContext, widget_name: &str, file_path: &str) {
        let native = to_native_separators(file_path);
        if let Some(widget) = self.widgets.get_mut(widget_name) {
            if let VideoWidgetKind::LineEdit { ref mut text } = widget.kind {
                *text = native;
            }
        }
        self.update_filter_options(ctx, widget_name);
    }
}

fn to_native_separators(path: &str) -> String {
    if cfg!(windows) {
        path.replace('/', "\\")
    } else {
        path.replace('\\', "/")
    }
}

/// Control kind synthesized dynamically by `ExtV4l2::Refresh`.
#[derive(Debug, Clone, PartialEq)]
pub enum V4l2ControlKind {
    ComboBox {
        choices: Vec<(i64, String)>,
        current_index: Option<usize>,
    },
    Slider {
        min: i32,
        max: i32,
        step: i32,
        value: i32,
    },
    CheckBox {
        checked: bool,
    },
    PushButton,
    Label,
}

/// A dynamically generated V4L2 control row (`ExtV4l2`).
#[derive(Debug, Clone, PartialEq)]
pub struct V4l2ControlWidget {
    pub var_name: String,
    pub label: String,
    pub kind: V4l2ControlKind,
}

/// Video4Linux2 dynamic device controls panel (`ExtV4l2`).
#[derive(Debug, Clone)]
pub struct ExtV4l2 {
    pub help_text: &'static str,
    pub help_visible: bool,
    pub is_visible: bool,
    pub retry_timer_ms: Option<u32>,
    pub controls: Vec<V4l2ControlWidget>,
}

impl Default for ExtV4l2 {
    fn default() -> Self {
        Self::new()
    }
}

impl ExtV4l2 {
    pub const HELP_MESSAGE: &'static str = "No v4l2 instance found.\n\
        Please check that the device has been opened with VLC and is playing.\n\n\
        Controls will automatically appear here.";

    pub fn new() -> Self {
        Self {
            help_text: Self::HELP_MESSAGE,
            help_visible: true,
            is_visible: false,
            retry_timer_ms: None,
            controls: Vec::new(),
        }
    }

    pub fn show_event(&mut self, ctx: &mut PlayerContext) {
        self.is_visible = true;
        self.refresh(ctx);
    }

    /// Rebuilds the V4L2 control list from `vlc_player_GetV4l2Object` (`ExtV4l2::Refresh`).
    pub fn refresh(&mut self, ctx: &mut PlayerContext) {
        self.help_visible = false;
        self.retry_timer_ms = None;
        self.controls.clear();

        let Some(v4l2) = ctx.v4l2.as_ref() else {
            ctx.logs.push("Couldn't find v4l2 instance".to_string());
            self.help_visible = true;
            if self.is_visible {
                self.retry_timer_ms = Some(V4L2_REFRESH_INTERVAL_MS);
            }
            return;
        };

        let Some(controls_var) = v4l2.get("controls") else {
            ctx.logs.push(
                "Oops, v4l2 object doesn't have a 'controls' variable.".to_string(),
            );
            self.help_visible = true;
            return;
        };

        for (ctl_id, ctl_var_name) in &controls_var.str_choices {
            let Some(var) = v4l2.get(ctl_var_name) else {
                continue;
            };
            let label = var
                .text
                .clone()
                .unwrap_or_else(|| ctl_var_name.clone());
            ctx.logs.push(format!(
                "v4l2 control \"{ctl_id}\": {ctl_var_name} ({label})"
            ));

            match var.var_type {
                VlcVarType::Integer => {
                    let i_val = v4l2.get_int(ctl_var_name).unwrap_or(0);
                    let kind = if var.has_choice {
                        let current_index = var
                            .int_choices
                            .iter()
                            .position(|(v, _)| *v == i_val);
                        V4l2ControlKind::ComboBox {
                            choices: var.int_choices.clone(),
                            current_index,
                        }
                    } else {
                        let min = var
                            .min
                            .unwrap_or(i32::MIN as i64)
                            .clamp(i32::MIN as i64, i32::MAX as i64) as i32;
                        let max = var
                            .max
                            .unwrap_or(i32::MAX as i64)
                            .clamp(i32::MIN as i64, i32::MAX as i64) as i32;
                        let step = var.step.unwrap_or(1) as i32;
                        V4l2ControlKind::Slider {
                            min,
                            max,
                            step,
                            value: i_val as i32,
                        }
                    };
                    self.controls.push(V4l2ControlWidget {
                        var_name: ctl_var_name.clone(),
                        label,
                        kind,
                    });
                }
                VlcVarType::Bool => {
                    let checked = v4l2.get_bool(ctl_var_name).unwrap_or(false);
                    self.controls.push(V4l2ControlWidget {
                        var_name: ctl_var_name.clone(),
                        label,
                        kind: V4l2ControlKind::CheckBox { checked },
                    });
                }
                VlcVarType::Void => {
                    let kind = if var.is_command {
                        V4l2ControlKind::PushButton
                    } else {
                        V4l2ControlKind::Label
                    };
                    self.controls.push(V4l2ControlWidget {
                        var_name: ctl_var_name.clone(),
                        label,
                        kind,
                    });
                }
                _ => {
                    ctx.logs
                        .push(format!("Unhandled var type for {ctl_var_name}"));
                }
            }
        }
    }

    /// Applies a boolean control change (`ExtV4l2::ValueChange(bool)`).
    pub fn value_change_bool(&mut self, ctx: &mut PlayerContext, var_name: &str, value: bool) {
        self.value_change_int(ctx, var_name, i32::from(value));
    }

    /// Applies an integer/combo/button control change (`ExtV4l2::ValueChange(int)`).
    pub fn value_change_int(&mut self, ctx: &mut PlayerContext, var_name: &str, mut value: i32) {
        let Some(v4l2) = ctx.v4l2.as_mut() else {
            ctx.logs
                .push("Oops, v4l2 object isn't available anymore".to_string());
            self.refresh(ctx);
            return;
        };

        let Some(var_type) = v4l2.var_type(var_name) else {
            return;
        };

        match var_type {
            VlcVarType::Integer => {
                if let Some(ctl) = self.controls.iter_mut().find(|c| c.var_name == var_name) {
                    match &mut ctl.kind {
                        V4l2ControlKind::ComboBox {
                            choices,
                            current_index,
                        } => {
                            if let Some((choice_val, _)) = choices.get(value as usize) {
                                *current_index = Some(value as usize);
                                value = *choice_val as i32;
                            }
                        }
                        V4l2ControlKind::Slider {
                            value: slider_val,
                            ..
                        } => {
                            *slider_val = value;
                        }
                        _ => {}
                    }
                }
                v4l2.set_int(var_name, value as i64);
            }
            VlcVarType::Bool => {
                let checked = value != 0;
                if let Some(ctl) = self.controls.iter_mut().find(|c| c.var_name == var_name) {
                    if let V4l2ControlKind::CheckBox {
                        checked: ref mut c,
                    } = ctl.kind
                    {
                        *c = checked;
                    }
                }
                v4l2.set_bool(var_name, checked);
            }
            VlcVarType::Void => {
                let _ = v4l2.trigger_callback(var_name);
            }
            _ => {}
        }
    }
}

/// Slider configuration descriptor (`FilterSliderData::slider_data_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct SliderData {
    pub name: String,
    pub descs: String,
    pub units: String,
    pub f_min: f32,
    pub f_max: f32,
    pub f_value: f32,
    pub f_resolution: f32,
    pub f_visual_multiplier: f32,
}

impl SliderData {
    pub fn new(
        name: impl Into<String>,
        descs: impl Into<String>,
        units: impl Into<String>,
        f_min: f32,
        f_max: f32,
        f_value: f32,
        f_resolution: f32,
        f_visual_multiplier: f32,
    ) -> Self {
        Self {
            name: name.into(),
            descs: descs.into(),
            units: units.into(),
            f_min,
            f_max,
            f_value,
            f_resolution,
            f_visual_multiplier,
        }
    }
}

/// Audio filter slider controller (`FilterSliderData`).
#[derive(Debug, Clone, PartialEq)]
pub struct FilterSliderData {
    pub data: SliderData,
    pub minimum: i32,
    pub maximum: i32,
    pub slider_value: i32,
    pub value_label: String,
    pub name_label: String,
}

impl FilterSliderData {
    pub fn new(ctx: &PlayerContext, data: SliderData) -> Self {
        let minimum = (data.f_min / data.f_resolution) as i32;
        let maximum = (data.f_max / data.f_resolution) as i32;
        let name_label = data.descs.clone();
        let mut this = Self {
            data,
            minimum,
            maximum,
            slider_value: 0,
            value_label: String::new(),
            name_label,
        };
        let init = this.initial_value(ctx);
        this.set_value(init);
        this.update_text(this.slider_value);
        this
    }

    pub fn set_value(&mut self, f: f32) {
        let raw = (f / self.data.f_resolution) as i32;
        self.slider_value = raw.clamp(self.minimum, self.maximum);
        self.update_text(self.slider_value);
    }

    pub fn format_text(&self, i: i32) -> String {
        let f = (i as f32) * self.data.f_resolution * self.data.f_visual_multiplier;
        format!("{f:.1} {}", self.data.units)
    }

    pub fn update_text(&mut self, i: i32) {
        self.value_label = self.format_text(i);
    }

    pub fn initial_value(&self, ctx: &PlayerContext) -> f32 {
        if let Some(aout) = ctx.aout.as_ref() {
            if aout.var_type(&self.data.name).is_some() {
                if let Some(val) = aout.get_float(&self.data.name) {
                    return val;
                }
            }
        }
        if let Some(cfg) = ctx.config.get(&self.data.name) {
            if let VlcValue::Float(f) = cfg.value {
                return f;
            }
        }
        self.data.f_value
    }

    pub fn on_value_changed(&mut self, ctx: &mut PlayerContext, i: i32) {
        self.slider_value = i.clamp(self.minimum, self.maximum);
        self.update_text(self.slider_value);
        let f = (self.slider_value as f32) * self.data.f_resolution;
        if let Some(aout) = ctx.aout.as_mut() {
            aout.set_float(&self.data.name, f);
        }
        self.write_to_config(ctx);
    }

    pub fn write_to_config(&self, ctx: &mut PlayerContext) {
        let f = (self.slider_value as f32) * self.data.f_resolution;
        ctx.emit_config_changed(self.data.name.clone(), VlcValue::Float(f));
    }

    /// Double-click resets the slider to its default value (`FilterSliderData::eventFilter`).
    pub fn on_double_click(&mut self, ctx: &mut PlayerContext) {
        self.set_value(self.data.f_value);
        self.on_value_changed(ctx, self.slider_value);
    }
}

/// Equalizer band slider controller (`EqualizerSliderData`).
#[derive(Debug, Clone, PartialEq)]
pub struct EqualizerSliderData {
    pub base: FilterSliderData,
    pub index: usize,
}

impl EqualizerSliderData {
    pub fn new(ctx: &PlayerContext, data: SliderData, index: usize) -> Self {
        let minimum = (data.f_min / data.f_resolution) as i32;
        let maximum = (data.f_max / data.f_resolution) as i32;
        let name_label = data.descs.clone();
        let mut this = Self {
            base: FilterSliderData {
                data,
                minimum,
                maximum,
                slider_value: 0,
                value_label: String::new(),
                name_label,
            },
            index,
        };
        let init = this.initial_value(ctx);
        this.base.set_value(init);
        this.base.update_text(this.base.slider_value);
        this
    }

    /// Reads the space-separated equalizer band gains from `aout` or config (`getBandsFromAout`).
    pub fn get_bands_from_aout(&self, ctx: &PlayerContext) -> Vec<String> {
        if let Some(aout) = ctx.aout.as_ref() {
            if aout.var_type(&self.base.data.name) == Some(VlcVarType::String) {
                if let Some(bands_str) = aout.get_string(&self.base.data.name) {
                    let bands: Vec<String> = bands_str
                        .split(' ')
                        .filter(|s| !s.is_empty())
                        .map(|s| s.to_string())
                        .collect();
                    if !bands.is_empty() {
                        return bands;
                    }
                }
            }
        }

        if let Some(cfg) = ctx.config.get(&self.base.data.name) {
            if let VlcValue::String(ref bands_str) = cfg.value {
                return bands_str
                    .split(' ')
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string())
                    .collect();
            }
        }
        Vec::new()
    }

    pub fn initial_value(&self, ctx: &PlayerContext) -> f32 {
        let bands = self.get_bands_from_aout(ctx);
        if let Some(token) = bands.get(self.index) {
            if let Ok(parsed) = token.parse::<f32>() {
                return parsed;
            }
        }
        self.base.data.f_value
    }

    pub fn on_value_changed(&mut self, ctx: &mut PlayerContext, i: i32) {
        self.base.slider_value = i.clamp(self.base.minimum, self.base.maximum);
        self.base.update_text(self.base.slider_value);
        let mut bands = self.get_bands_from_aout(ctx);
        if bands.len() > self.index {
            let f = (self.base.slider_value as f32) * self.base.data.f_resolution;
            bands[self.index] = format!("{f}");
            let joined = bands.join(" ");
            if let Some(aout) = ctx.aout.as_mut() {
                aout.set_string(&self.base.data.name, joined.clone());
            }
            ctx.emit_config_changed(self.base.data.name.clone(), VlcValue::String(joined));
        }
    }

    pub fn write_to_config(&self, ctx: &mut PlayerContext) {
        let mut bands = self.get_bands_from_aout(ctx);
        if bands.len() > self.index {
            let f = (self.base.slider_value as f32) * self.base.data.f_resolution;
            bands[self.index] = format!("{f}");
            ctx.emit_config_changed(
                self.base.data.name.clone(),
                VlcValue::String(bands.join(" ")),
            );
        }
    }

    /// Double-click resets the band to the active preset's gain (`EqualizerSliderData::eventFilter`).
    pub fn on_double_click(&mut self, ctx: &mut PlayerContext) -> bool {
        if let Some(aout) = ctx.aout.as_ref() {
            if let Some(preset_name) = aout.get_string("equalizer-preset") {
                if let Some(preset_idx) = PRESET_LIST.iter().position(|&p| p == preset_name) {
                    if self.index < EQZ_PRESET_10B[preset_idx].i_band {
                        let target = EQZ_PRESET_10B[preset_idx].f_amp[self.index];
                        self.base.set_value(target);
                        self.on_value_changed(ctx, self.base.slider_value);
                        return true;
                    }
                }
            }
        }
        self.base.on_double_click(ctx);
        false
    }
}

/// Base widget controller for audio filters (`AudioFilterControlWidget`).
#[derive(Debug, Clone)]
pub struct AudioFilterControlWidget {
    pub name: String,
    pub i_smallfont: i32,
    pub enabled: bool,
    pub controls: Vec<SliderData>,
    pub slider_datas: Vec<FilterSliderData>,
}

impl AudioFilterControlWidget {
    pub fn new(name: impl Into<String>, i_smallfont: i32, controls: Vec<SliderData>) -> Self {
        Self {
            name: name.into(),
            i_smallfont,
            enabled: false,
            controls,
            slider_datas: Vec::new(),
        }
    }

    pub fn build(&mut self, ctx: &PlayerContext) {
        self.slider_datas.clear();
        for data in &self.controls {
            self.slider_datas
                .push(FilterSliderData::new(ctx, data.clone()));
        }
        self.enabled = ctx
            .var_inherit_string("audio-filter")
            .is_some_and(|af| filter_is_present(&af, &self.name));
    }

    pub fn enable(&mut self, ctx: &mut PlayerContext, b_enable: bool) {
        if ctx.module_find(&self.name).is_none() {
            ctx.logs
                .push(format!("Unable to find filter module \"{}\".", self.name));
            return;
        }
        let chain = ctx
            .vouts
            .first()
            .and_then(|v| v.get_string("audio-filter"))
            .or_else(|| ctx.aout.as_ref().and_then(|a| a.get_string("audio-filter")))
            .unwrap_or("");
        let result = change_filters_string(chain, &self.name, b_enable);
        ctx.emit_config_changed("audio-filter", VlcValue::String(result));
        ctx.aout_enable_filter(&self.name, b_enable);
        self.enabled = b_enable;
    }
}

/// Normalized rectangle used for equalizer preset preview icons (`QGraphicsScene`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct PresetBarRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Equalizer preset entry with generated mini-curve preview geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct EqualizerPresetEntry {
    pub label: String,
    pub preset_id: Option<String>,
    pub bars: Vec<PresetBarRect>,
    pub baseline_y: f32,
}

/// 10-band graphic equalizer panel (`Equalizer`).
#[derive(Debug, Clone)]
pub struct Equalizer {
    pub name: String,
    pub i_smallfont: i32,
    pub enabled: bool,
    pub two_pass: bool,
    pub preamp: FilterSliderData,
    pub bands: Vec<EqualizerSliderData>,
    pub presets: Vec<EqualizerPresetEntry>,
    pub current_preset_index: usize,
}

impl Equalizer {
    pub fn vlc_band_specs() -> [SliderData; EQZ_BANDS_MAX] {
        [
            SliderData::new("equalizer-bands", "60 Hz", "dB", -20.0, 20.0, 0.0, 0.1, 1.0),
            SliderData::new("equalizer-bands", "170 Hz", "dB", -20.0, 20.0, 0.0, 0.1, 1.0),
            SliderData::new("equalizer-bands", "310 Hz", "dB", -20.0, 20.0, 0.0, 0.1, 1.0),
            SliderData::new("equalizer-bands", "600 Hz", "dB", -20.0, 20.0, 0.0, 0.1, 1.0),
            SliderData::new("equalizer-bands", "1 KHz", "dB", -20.0, 20.0, 0.0, 0.1, 1.0),
            SliderData::new("equalizer-bands", "3 KHz", "dB", -20.0, 20.0, 0.0, 0.1, 1.0),
            SliderData::new("equalizer-bands", "6 KHz", "dB", -20.0, 20.0, 0.0, 0.1, 1.0),
            SliderData::new("equalizer-bands", "12 KHz", "dB", -20.0, 20.0, 0.0, 0.1, 1.0),
            SliderData::new("equalizer-bands", "14 KHz", "dB", -20.0, 20.0, 0.0, 0.1, 1.0),
            SliderData::new("equalizer-bands", "16 KHz", "dB", -20.0, 20.0, 0.0, 0.1, 1.0),
        ]
    }

    pub fn iso_band_specs() -> [SliderData; EQZ_BANDS_MAX] {
        [
            SliderData::new("equalizer-bands", "31 Hz", "dB", -20.0, 20.0, 0.0, 0.1, 1.0),
            SliderData::new("equalizer-bands", "63 Hz", "dB", -20.0, 20.0, 0.0, 0.1, 1.0),
            SliderData::new("equalizer-bands", "125 Hz", "dB", -20.0, 20.0, 0.0, 0.1, 1.0),
            SliderData::new("equalizer-bands", "250 Hz", "dB", -20.0, 20.0, 0.0, 0.1, 1.0),
            SliderData::new("equalizer-bands", "500 Hz", "dB", -20.0, 20.0, 0.0, 0.1, 1.0),
            SliderData::new("equalizer-bands", "1 KHz", "dB", -20.0, 20.0, 0.0, 0.1, 1.0),
            SliderData::new("equalizer-bands", "2 KHz", "dB", -20.0, 20.0, 0.0, 0.1, 1.0),
            SliderData::new("equalizer-bands", "4 KHz", "dB", -20.0, 20.0, 0.0, 0.1, 1.0),
            SliderData::new("equalizer-bands", "8 KHz", "dB", -20.0, 20.0, 0.0, 0.1, 1.0),
            SliderData::new("equalizer-bands", "16 KHz", "dB", -20.0, 20.0, 0.0, 0.1, 1.0),
        ]
    }

    pub fn preamp_spec() -> SliderData {
        SliderData::new("equalizer-preamp", "Preamp", "dB", -20.0, 20.0, 0.0, 0.1, 1.0)
    }

    pub fn new(ctx: &PlayerContext) -> Self {
        let b_vlc_bands = ctx.var_inherit_bool("equalizer-vlcfreqs");
        let band_specs = if b_vlc_bands {
            Self::vlc_band_specs()
        } else {
            Self::iso_band_specs()
        };

        let preamp = FilterSliderData::new(ctx, Self::preamp_spec());
        let bands = band_specs
            .into_iter()
            .enumerate()
            .map(|(i, spec)| EqualizerSliderData::new(ctx, spec, i))
            .collect();

        let mut presets = Vec::with_capacity(NB_PRESETS + 1);
        presets.push(EqualizerPresetEntry {
            label: String::new(),
            preset_id: None,
            bars: Vec::new(),
            baseline_y: 20.0,
        });

        for i in 0..NB_PRESETS {
            let preset = &EQZ_PRESET_10B[i];
            let mut bars = Vec::with_capacity(preset.i_band);
            for j in 0..preset.i_band {
                let f_value = preset.f_amp[j].clamp(-20.0, 20.0);
                bars.push(PresetBarRect {
                    x: j as f32,
                    y: 20.0 - f_value,
                    width: 1.0,
                    height: f_value,
                });
            }
            presets.push(EqualizerPresetEntry {
                label: PRESET_LIST_TEXT[i].to_string(),
                preset_id: Some(PRESET_LIST[i].to_string()),
                bars,
                baseline_y: 20.0,
            });
        }

        let af = ctx
            .aout
            .as_ref()
            .and_then(|a| a.get_non_empty_string("audio-filter"))
            .map(|s| s.to_string())
            .or_else(|| ctx.var_inherit_string("audio-filter"));
        let enabled = af.is_some_and(|s| filter_is_present(&s, "equalizer"));

        let two_pass = ctx
            .aout
            .as_ref()
            .and_then(|a| a.get_bool("equalizer-2pass"))
            .unwrap_or_else(|| ctx.var_inherit_bool("equalizer-2pass"));

        Self {
            name: "equalizer".to_string(),
            i_smallfont: -3,
            enabled,
            two_pass,
            preamp,
            bands,
            presets,
            current_preset_index: 0,
        }
    }

    pub fn enable(&mut self, ctx: &mut PlayerContext, b_enable: bool) {
        if ctx.module_find(&self.name).is_none() {
            ctx.logs
                .push(format!("Unable to find filter module \"{}\".", self.name));
            return;
        }
        let chain = ctx
            .aout
            .as_ref()
            .and_then(|a| a.get_string("audio-filter"))
            .unwrap_or("");
        let result = change_filters_string(chain, &self.name, b_enable);
        ctx.emit_config_changed("audio-filter", VlcValue::String(result));
        ctx.aout_enable_filter(&self.name, b_enable);
        self.enabled = b_enable;
    }

    /// Applies one of the built-in presets (`Equalizer::setCorePreset`).
    /// Index `0` is the custom/modified entry and is ignored.
    pub fn set_core_preset(&mut self, ctx: &mut PlayerContext, i_preset: usize) {
        if i_preset < 1 || i_preset > NB_PRESETS {
            return;
        }
        self.current_preset_index = i_preset;
        let idx = i_preset - 1;
        let preset = &EQZ_PRESET_10B[idx];

        self.preamp.set_value(preset.f_preamp);
        self.preamp.on_value_changed(ctx, self.preamp.slider_value);

        let band_count = preset.i_band.min(self.bands.len());
        for i in 0..band_count {
            self.bands[i].base.set_value(preset.f_amp[i]);
            let sv = self.bands[i].base.slider_value;
            self.bands[i].on_value_changed(ctx, sv);
        }

        if let Some(aout) = ctx.aout.as_mut() {
            aout.set_string("equalizer-preset", PRESET_LIST[idx]);
        }
        ctx.emit_config_changed(
            "equalizer-preset",
            VlcValue::String(PRESET_LIST[idx].to_string()),
        );
    }

    /// Enables or disables 2-pass equalizer filtering (`Equalizer::enable2Pass`).
    pub fn enable_2_pass(&mut self, ctx: &mut PlayerContext, b_enable: bool) {
        self.two_pass = b_enable;
        if let Some(aout) = ctx.aout.as_mut() {
            aout.set_bool("equalizer-2pass", b_enable);
        }
        ctx.emit_config_changed("equalizer-2pass", VlcValue::Bool(b_enable));
    }
}

/// Dynamic range compressor panel (`Compressor`).
#[derive(Debug, Clone)]
pub struct Compressor {
    pub widget: AudioFilterControlWidget,
}

impl Compressor {
    pub fn new(ctx: &PlayerContext) -> Self {
        let controls = vec![
            SliderData::new("compressor-rms-peak", "RMS/peak", "", 0.0, 1.0, 0.0, 0.001, 1.0),
            SliderData::new("compressor-attack", "Attack", "ms", 1.5, 400.0, 25.0, 0.1, 1.0),
            SliderData::new("compressor-release", "Release", "ms", 2.0, 800.0, 100.0, 0.1, 1.0),
            SliderData::new("compressor-threshold", "Threshold", "dB", -30.0, 0.0, -11.0, 0.01, 1.0),
            SliderData::new("compressor-ratio", "Ratio", ":1", 1.0, 20.0, 8.0, 0.01, 1.0),
            SliderData::new("compressor-knee", "Knee\nradius", "dB", 1.0, 10.0, 2.5, 0.01, 1.0),
            SliderData::new("compressor-makeup-gain", "Makeup\ngain", "dB", 0.0, 24.0, 7.0, 0.01, 1.0),
        ];
        let mut widget = AudioFilterControlWidget::new("compressor", -2, controls);
        widget.build(ctx);
        Self { widget }
    }
}

/// Dynamic range expander panel (`Expander`).
#[derive(Debug, Clone)]
pub struct Expander {
    pub widget: AudioFilterControlWidget,
}

impl Expander {
    pub fn new(ctx: &PlayerContext) -> Self {
        let controls = vec![
            SliderData::new("expander-rms-peak", "RMS/peak", "", 0.0, 1.0, 0.2, 0.001, 1.0),
            SliderData::new("expander-attack", "Attack", "ms", 1.5, 400.0, 25.0, 0.1, 1.0),
            SliderData::new("expander-release", "Release", "ms", 2.0, 800.0, 100.0, 0.1, 1.0),
            SliderData::new("expander-threshold", "Threshold", "dB", -60.0, 0.0, -25.0, 0.01, 1.0),
            SliderData::new("expander-ratio", "Ratio", ":1", 1.0, 20.0, 2.0, 0.01, 1.0),
            SliderData::new("expander-knee", "Knee\nradius", "dB", 1.0, 10.0, 5.0, 0.01, 1.0),
            SliderData::new("expander-makeup-gain", "Makeup\ngain", "dB", 0.0, 24.0, 0.0, 0.01, 1.0),
        ];
        let mut widget = AudioFilterControlWidget::new("expander", -2, controls);
        widget.build(ctx);
        Self { widget }
    }
}

/// Peak limiter panel (`Limiter`).
#[derive(Debug, Clone)]
pub struct Limiter {
    pub widget: AudioFilterControlWidget,
}

impl Limiter {
    pub fn new(ctx: &PlayerContext) -> Self {
        let controls = vec![
            SliderData::new("limiter-rms-peak", "RMS/peak", "", 0.0, 1.0, 1.0, 0.001, 1.0),
            SliderData::new("limiter-attack", "Attack", "ms", 1.5, 400.0, 1.5, 0.1, 1.0),
            SliderData::new("limiter-release", "Release", "ms", 2.0, 800.0, 50.0, 0.1, 1.0),
            SliderData::new("limiter-threshold", "Threshold", "dB", -60.0, 0.0, -3.0, 0.01, 1.0),
            SliderData::new("limiter-ratio", "Ratio", ":1", 1.0, 20.0, 20.0, 0.01, 1.0),
            SliderData::new("limiter-knee", "Knee\nradius", "dB", 1.0, 10.0, 1.0, 0.01, 1.0),
            SliderData::new("limiter-makeup-gain", "Makeup\ngain", "dB", 0.0, 24.0, 0.0, 0.01, 1.0),
        ];
        let mut widget = AudioFilterControlWidget::new("limiter", -2, controls);
        widget.build(ctx);
        Self { widget }
    }
}

/// Spatializer panel (`Spatializer`).
#[derive(Debug, Clone)]
pub struct Spatializer {
    pub widget: AudioFilterControlWidget,
}

impl Spatializer {
    pub fn new(ctx: &PlayerContext) -> Self {
        let controls = vec![
            SliderData::new("spatializer-roomsize", "Size", "", 0.0, 1.1, 0.85, 0.1, 10.0),
            SliderData::new("spatializer-width", "Width", "", 0.0, 1.0, 1.0, 0.1, 10.0),
            SliderData::new("spatializer-wet", "Wet", "", 0.0, 1.0, 0.4, 0.1, 10.0),
            SliderData::new("spatializer-dry", "Dry", "", 0.0, 1.0, 0.5, 0.1, 10.0),
            SliderData::new("spatializer-damp", "Damp", "", 0.0, 1.0, 0.5, 0.1, 10.0),
        ];
        let mut widget = AudioFilterControlWidget::new("spatializer", -1, controls);
        widget.build(ctx);
        Self { widget }
    }
}

/// Stereo widener panel (`StereoWidener`).
#[derive(Debug, Clone)]
pub struct StereoWidener {
    pub widget: AudioFilterControlWidget,
}

impl StereoWidener {
    pub fn new(ctx: &PlayerContext) -> Self {
        let controls = vec![
            SliderData::new("stereowiden-delay", "Delay time", "ms", 1.0, 100.0, 20.0, 1.0, 1.0),
            SliderData::new("stereowiden-feedback", "Feedback gain", "%", 0.0, 0.9, 0.3, 0.1, 1.0),
            SliderData::new("stereowiden-crossfeed", "Crossfeed", "%", 0.0, 0.8, 0.3, 0.1, 1.0),
            SliderData::new("stereowiden-dry-mix", "Dry mix", "%", 0.0, 1.0, 0.8, 0.1, 1.0),
        ];
        let mut widget = AudioFilterControlWidget::new("stereo_widen", -1, controls);
        widget.build(ctx);
        Self { widget }
    }
}

/// Karaoke guide checkbox entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KaraokeGuide {
    pub var_name: String,
    pub text: String,
    pub checked: bool,
}

/// Karaoke audio filter panel (`Karaoke`).
#[derive(Debug, Clone)]
pub struct Karaoke {
    pub widget: AudioFilterControlWidget,
    pub guides: Vec<KaraokeGuide>,
}

impl Karaoke {
    pub fn new(ctx: &PlayerContext) -> Self {
        let mut widget = AudioFilterControlWidget::new("karaoke", 0, Vec::new());
        widget.build(ctx);

        let guide_defs = [
            ("karaoke-guide-melody", "Guide melody"),
            ("karaoke-guide-vocal", "Guide vocal"),
        ];

        let mut guides = Vec::with_capacity(guide_defs.len());
        for (name, text) in guide_defs {
            let checked = if let Some(aout) = ctx.aout.as_ref() {
                if aout.var_type(name).is_some() {
                    aout.get_bool(name).unwrap_or(false)
                } else if let Some(cfg) = ctx.config.get(name) {
                    match cfg.value {
                        VlcValue::Int(i) => i != 0,
                        VlcValue::Bool(b) => b,
                        _ => false,
                    }
                } else {
                    false
                }
            } else if let Some(cfg) = ctx.config.get(name) {
                match cfg.value {
                    VlcValue::Int(i) => i != 0,
                    VlcValue::Bool(b) => b,
                    _ => false,
                }
            } else {
                false
            };
            guides.push(KaraokeGuide {
                var_name: name.to_string(),
                text: text.to_string(),
                checked,
            });
        }

        Self { widget, guides }
    }

    pub fn set_guide(&mut self, ctx: &mut PlayerContext, var_name: &str, checked: bool) {
        if let Some(guide) = self.guides.iter_mut().find(|g| g.var_name == var_name) {
            guide.checked = checked;
        }
        if let Some(aout) = ctx.aout.as_mut() {
            aout.set_bool(var_name, checked);
        }
        ctx.emit_config_changed(var_name, VlcValue::Bool(checked));
    }
}

/// Pitch shifter audio filter panel (`PitchShifter`).
#[derive(Debug, Clone)]
pub struct PitchShifter {
    pub widget: AudioFilterControlWidget,
}

impl PitchShifter {
    pub fn new(ctx: &PlayerContext) -> Self {
        let controls = vec![SliderData::new(
            "pitch-shift",
            "Adjust pitch",
            "semitones",
            -12.0,
            12.0,
            0.0,
            0.25,
            1.0,
        )];
        let mut widget = AudioFilterControlWidget::new("scaletempo_pitch", -1, controls);
        widget.build(ctx);
        Self { widget }
    }
}

/// Stereo panner audio filter panel (`StereoPanner`).
#[derive(Debug, Clone)]
pub struct StereoPanner {
    pub widget: AudioFilterControlWidget,
}

impl StereoPanner {
    pub fn new(ctx: &PlayerContext) -> Self {
        let controls = vec![SliderData::new(
            "pan-control",
            "Adjust pan",
            "",
            0.0,
            1.0,
            0.5,
            0.1,
            1.0,
        )];
        let mut widget = AudioFilterControlWidget::new("stereo_pan", -1, controls);
        widget.build(ctx);
        Self { widget }
    }
}

/// Synchronization spinbox + hastened/delayed label widget (`SyncWidget`).
#[derive(Debug, Clone, PartialEq)]
pub struct SyncWidget {
    pub value: f64,
    pub label: String,
    pub minimum: f64,
    pub maximum: f64,
    pub single_step: f64,
    pub decimals: u32,
    pub suffix: &'static str,
}

impl Default for SyncWidget {
    fn default() -> Self {
        Self::new()
    }
}

impl SyncWidget {
    pub fn new() -> Self {
        Self {
            value: 0.0,
            label: String::new(),
            minimum: SYNC_MIN_SEC,
            maximum: SYNC_MAX_SEC,
            single_step: SYNC_STEP_SEC,
            decimals: SYNC_DECIMALS,
            suffix: " s",
        }
    }

    pub fn set_value(&mut self, d: f64) -> f64 {
        let clamped = d.clamp(self.minimum, self.maximum);
        self.value = clamped;
        self.value_changed_handler(clamped);
        clamped
    }

    pub fn value_changed_handler(&mut self, d: f64) {
        if d < 0.0 {
            self.label = "(Hastened)".to_string();
        } else if d > 0.0 {
            self.label = "(Delayed)".to_string();
        } else {
            self.label.clear();
        }
    }
}

/// Audio/subtitle synchronization panel (`SyncControls`).
#[derive(Debug, Clone, PartialEq)]
pub struct SyncControls {
    pub av_spin: SyncWidget,
    pub subs_spin: SyncWidget,
    pub secondary_subs_spin: SyncWidget,
    pub sub_speed_fps: f64,
    pub sub_duration_factor: f64,
    pub sub_duration_tooltip: String,
    pub sub_duration_suffix: &'static str,
    pub b_user_action: bool,
}

impl SyncControls {
    pub fn new(ctx: &mut PlayerContext) -> Self {
        let mut this = Self {
            av_spin: SyncWidget::new(),
            subs_spin: SyncWidget::new(),
            secondary_subs_spin: SyncWidget::new(),
            sub_speed_fps: SUB_SPEED_MIN_FPS,
            sub_duration_factor: SUB_DURATION_MIN,
            sub_duration_tooltip: String::new(),
            sub_duration_suffix: "",
            b_user_action: true,
        };
        this.init_subs_duration(ctx);
        this.update(ctx);
        this
    }

    /// Initializes subtitle duration tooltip and suffix based on `subsdelay-mode` (`initSubsDuration`).
    pub fn init_subs_duration(&mut self, ctx: &PlayerContext) {
        let mode = ctx.var_inherit_integer(SUBSDELAY_CFG_MODE);
        match mode {
            SUBSDELAY_MODE_RELATIVE_SOURCE_DELAY => {
                self.sub_duration_tooltip =
                    "Multiply subtitle duration by this value.\nSet 0 to disable.".to_string();
                self.sub_duration_suffix = "";
            }
            SUBSDELAY_MODE_RELATIVE_SOURCE_CONTENT => {
                self.sub_duration_tooltip =
                    "Recalculate subtitle duration according\nto their content and this value.\nSet 0 to disable."
                        .to_string();
                self.sub_duration_suffix = "";
            }
            _ => {
                self.sub_duration_tooltip =
                    "Extend subtitle duration by this value.\nSet 0 to disable.".to_string();
                self.sub_duration_suffix = " s";
            }
        }
    }

    /// Refreshes sync widgets from current player state (`SyncControls::update`).
    pub fn update(&mut self, ctx: &PlayerContext) {
        self.b_user_action = false;
        if ctx.has_input {
            self.subs_spin
                .set_value(sec_f64_from_vlc_tick(ctx.subtitle_delay));
            self.secondary_subs_spin
                .set_value(sec_f64_from_vlc_tick(ctx.secondary_subtitle_delay));
            self.av_spin
                .set_value(sec_f64_from_vlc_tick(ctx.audio_delay));
            self.sub_speed_fps = ctx
                .subtitle_fps
                .clamp(SUB_SPEED_MIN_FPS, SUB_SPEED_MAX_FPS);
            let factor = ctx
                .config
                .get(SUBSDELAY_CFG_FACTOR)
                .and_then(|c| match c.value {
                    VlcValue::Float(f) => Some(f as f64),
                    _ => None,
                })
                .unwrap_or(0.0);
            self.sub_duration_factor = factor.clamp(SUB_DURATION_MIN, SUB_DURATION_MAX);
        }
        self.b_user_action = true;
    }

    /// Resets all sync offsets and disables `subsdelay` (`SyncControls::clean`).
    pub fn clean(&mut self, ctx: &mut PlayerContext) {
        self.b_user_action = false;
        self.av_spin.set_value(0.0);
        self.subs_spin.set_value(0.0);
        self.secondary_subs_spin.set_value(0.0);
        self.sub_speed_fps = 1.0;
        self.subsdelay_clean(ctx);
        self.b_user_action = true;
    }

    /// External player signal: `audioDelayChanged`.
    pub fn on_player_audio_delay_changed(&mut self, delay: VlcTick) {
        self.b_user_action = false;
        self.av_spin.set_value(sec_f64_from_vlc_tick(delay));
        self.b_user_action = true;
    }

    /// External player signal: `subtitleDelayChanged`.
    pub fn on_player_subtitle_delay_changed(&mut self, delay: VlcTick) {
        self.b_user_action = false;
        self.subs_spin.set_value(sec_f64_from_vlc_tick(delay));
        self.b_user_action = true;
    }

    /// External player signal: `secondarySubtitleDelayChanged`.
    pub fn on_player_secondary_subtitle_delay_changed(&mut self, delay: VlcTick) {
        self.b_user_action = false;
        self.secondary_subs_spin
            .set_value(sec_f64_from_vlc_tick(delay));
        self.b_user_action = true;
    }

    pub fn advance_audio(&mut self, ctx: &mut PlayerContext, f_advance: f64) {
        let val = self.av_spin.set_value(f_advance);
        if ctx.has_input && self.b_user_action {
            ctx.audio_delay = vlc_tick_from_sec_f64(val);
        }
    }

    pub fn advance_subs(&mut self, ctx: &mut PlayerContext, f_advance: f64) {
        let val = self.subs_spin.set_value(f_advance);
        if ctx.has_input && self.b_user_action {
            ctx.subtitle_delay = vlc_tick_from_sec_f64(val);
        }
    }

    pub fn advance_secondary_subs(&mut self, ctx: &mut PlayerContext, f_advance: f64) {
        let val = self.secondary_subs_spin.set_value(f_advance);
        if ctx.has_input && self.b_user_action {
            ctx.secondary_subtitle_delay = vlc_tick_from_sec_f64(val);
        }
    }

    pub fn adjust_subs_speed(&mut self, ctx: &mut PlayerContext, f_fps: f64) {
        self.sub_speed_fps = f_fps.clamp(SUB_SPEED_MIN_FPS, SUB_SPEED_MAX_FPS);
        if ctx.has_input && self.b_user_action {
            ctx.subtitle_fps = self.sub_speed_fps;
        }
    }

    pub fn adjust_subs_duration(&mut self, ctx: &mut PlayerContext, f_factor: f64) {
        self.sub_duration_factor = f_factor.clamp(SUB_DURATION_MIN, SUB_DURATION_MAX);
        if ctx.has_input && self.b_user_action {
            self.subsdelay_set_factor(ctx, self.sub_duration_factor);
            self.change_vfilters_string(ctx, "subsdelay", self.sub_duration_factor > 0.0);
        }
    }

    pub fn subsdelay_clean(&self, ctx: &mut PlayerContext) {
        self.change_vfilters_string(ctx, "subsdelay", false);
    }

    pub fn subsdelay_set_factor(&self, ctx: &mut PlayerContext, f_factor: f64) {
        for vout in &mut ctx.vouts {
            vout.set_float(SUBSDELAY_CFG_FACTOR, f_factor as f32);
        }
    }

    pub fn change_vfilters_string(&self, ctx: &mut PlayerContext, name: &str, add: bool) {
        let Some(filter_type) = ctx.get_vfilter_type(name) else {
            return;
        };
        let result = ctx.change_filters_string(filter_type.as_str(), name, add);
        ctx.update_vfilters_string(filter_type.as_str(), &result);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_strings_and_widget_name_helpers() {
        assert!(filter_is_present("adjust:sharpen:transform", "sharpen"));
        assert!(!filter_is_present("adjust:sharpen", "sharp"));
        assert!(!filter_is_present("", "adjust"));

        assert_eq!(change_filters_string("", "adjust", true), "adjust");
        assert_eq!(
            change_filters_string("adjust:sharpen", "adjust", true),
            "adjust:sharpen"
        );
        assert_eq!(
            change_filters_string("adjust:sharpen:mirror", "sharpen", false),
            "adjust:mirror"
        );

        assert_eq!(module_from_widget_name("adjustEnable"), "adjust");
        assert_eq!(option_from_widget_name("hueSlider"), "hue");
        assert_eq!(
            option_from_widget_name("brightnessThresholdCheck"),
            "brightness-threshold"
        );
        assert_eq!(
            option_from_widget_name("hqdn3dLumaSpatSlider"),
            "hqdn3d-luma-spat"
        );
        assert_eq!(option_from_widget_name("rotateAngleDial"), "rotate-angle");
    }

    #[test]
    fn ext_video_filters_crop_and_options() {
        let mut ctx = PlayerContext::with_default_modules();
        let mut vout = VlcObjectVars::new();
        vout.insert("video-filter", VlcVariable::string("adjust"));
        vout.insert("hue", VlcVariable::integer(0));
        vout.insert("contrast", VlcVariable::float(1.0));
        vout.insert("rotate-angle", VlcVariable::integer(0));
        ctx.vouts.push(vout);
        ctx.config.insert("video-filter".into(), ConfigItem::string("adjust"));
        ctx.config.insert("hue".into(), ConfigItem::integer(90));
        ctx.config.insert("contrast".into(), ConfigItem::float(1.5));
        ctx.config.insert("rotate-angle".into(), ConfigItem::integer(45));

        let mut ext = ExtVideo::new(&mut ctx);
        assert_eq!(ext.filter_enabled.get("adjust"), Some(&true));
        assert_eq!(ext.filter_enabled.get("sharpen"), Some(&false));
        assert_eq!(
            ext.value_labels.get("contrastValueLabel").map(String::as_str),
            Some("1.5")
        );

        // Dial mirrors angle around 360: (360 - 45) % 360 == 315.
        assert!(matches!(
            ext.widgets.get("rotateAngleDial").map(|w| &w.kind),
            Some(VideoWidgetKind::Dial { value: 315, .. })
        ));

        ext.update_filters(&mut ctx, "sharpenEnable", true);
        assert_eq!(
            ctx.vouts[0].get_string("video-filter"),
            Some("adjust:sharpen")
        );

        ext.crop.top = 12;
        ext.crop.left = 8;
        ext.crop.top_bot_sync = true;
        ext.crop_change(&mut ctx);
        assert_eq!(ext.crop.bottom, 12);
        assert!(ext.crop.bot_disabled);
        assert_eq!(ctx.vouts[0].get_int("crop-bottom"), Some(12));
        assert_eq!(ctx.vouts[0].get_int("crop-left"), Some(8));

        ext.clean(&mut ctx);
        assert_eq!(ctx.vouts[0].get_int("crop-top"), Some(0));
        assert_eq!(ctx.vouts[0].get_int("crop-bottom"), Some(0));
    }

    #[test]
    fn equalizer_presets_and_audio_filters() {
        let mut ctx = PlayerContext::with_default_modules();
        let mut aout = VlcObjectVars::new();
        aout.insert("audio-filter", VlcVariable::string("equalizer"));
        aout.insert(
            "equalizer-bands",
            VlcVariable::string("0 0 0 0 0 0 0 0 0 0"),
        );
        aout.insert("equalizer-preamp", VlcVariable::float(12.0));
        aout.insert("equalizer-preset", VlcVariable::string("rock"));
        ctx.aout = Some(aout);

        let mut eq = Equalizer::new(&ctx);
        assert!(eq.enabled);
        assert_eq!(eq.presets.len(), NB_PRESETS + 1);
        assert_eq!(eq.presets[1].preset_id.as_deref(), Some("flat"));

        // Apply "rock" preset (index 13 in 0-based EQZ_PRESET_10B => combo index 14).
        eq.set_core_preset(&mut ctx, 14);
        assert_eq!(
            ctx.aout.as_ref().and_then(|a| a.get_string("equalizer-preset")),
            Some("rock")
        );
        assert_eq!(eq.bands[0].base.slider_value, 80);
        assert_eq!(eq.bands[0].base.value_label, "8.0 dB");

        // Modify band 0 then double-click to snap back to "rock" preset's 8.0 dB.
        eq.bands[0].on_value_changed(&mut ctx, -50);
        assert_eq!(eq.bands[0].base.slider_value, -50);
        assert!(eq.bands[0].on_double_click(&mut ctx));
        assert_eq!(eq.bands[0].base.slider_value, 80);

        let mut comp = Compressor::new(&ctx);
        assert_eq!(comp.widget.controls.len(), 7);
        comp.widget.enable(&mut ctx, true);
        assert!(comp.widget.enabled);
        assert!(filter_is_present(
            ctx.aout
                .as_ref()
                .and_then(|a| a.get_string("audio-filter"))
                .unwrap_or(""),
            "compressor"
        ));
    }

    #[test]
    fn sync_controls_and_v4l2_controls() {
        let mut ctx = PlayerContext::with_default_modules();
        ctx.has_input = true;
        ctx.audio_delay = vlc_tick_from_ms(250);
        ctx.subtitle_delay = vlc_tick_from_ms(-500);
        ctx.subtitle_fps = 23.976;
        ctx.config.insert(
            SUBSDELAY_CFG_MODE.into(),
            ConfigItem::integer(SUBSDELAY_MODE_RELATIVE_SOURCE_DELAY),
        );
        let mut vout = VlcObjectVars::new();
        vout.insert("sub-filter", VlcVariable::string(""));
        ctx.vouts.push(vout);

        let mut sync = SyncControls::new(&mut ctx);
        assert_eq!(sync.av_spin.label, "(Delayed)");
        assert_eq!(sync.subs_spin.label, "(Hastened)");
        assert_eq!(sync.sub_duration_suffix, "");

        sync.advance_audio(&mut ctx, -0.15);
        assert_eq!(ctx.audio_delay, vlc_tick_from_ms(-150));
        assert_eq!(sync.av_spin.label, "(Hastened)");

        sync.adjust_subs_duration(&mut ctx, 1.5);
        assert_eq!(ctx.vouts[0].get_string("sub-filter"), Some("subsdelay"));
        assert!((ctx.vouts[0].get_float(SUBSDELAY_CFG_FACTOR).unwrap_or(0.0) - 1.5).abs() < 1e-6);

        // V4L2 dynamic controls.
        let mut v4l2 = VlcObjectVars::new();
        let mut ctls = VlcVariable::string("");
        ctls.str_choices = vec![
            ("0x980900".into(), "brightness".into()),
            ("0x98090c".into(), "auto_wb".into()),
            ("0x980901".into(), "reset".into()),
        ];
        v4l2.insert("controls", ctls);
        let mut br = VlcVariable::integer_range(128, 0, 255, Some(1));
        br.text = Some("Brightness".into());
        v4l2.insert("brightness", br);
        let mut wb = VlcVariable::boolean(true);
        wb.text = Some("White Balance, Auto".into());
        v4l2.insert("auto_wb", wb);
        v4l2.insert("reset", VlcVariable::void_command("Reset"));
        ctx.v4l2 = Some(v4l2);

        let mut v4l2_panel = ExtV4l2::new();
        v4l2_panel.show_event(&mut ctx);
        assert!(!v4l2_panel.help_visible);
        assert_eq!(v4l2_panel.controls.len(), 3);

        v4l2_panel.value_change_int(&mut ctx, "brightness", 200);
        v4l2_panel.value_change_bool(&mut ctx, "auto_wb", false);
        v4l2_panel.value_change_int(&mut ctx, "reset", 1);
        assert_eq!(ctx.v4l2.as_ref().and_then(|v| v.get_int("brightness")), Some(200));
        assert_eq!(ctx.v4l2.as_ref().and_then(|v| v.get_bool("auto_wb")), Some(false));
        assert_eq!(
            ctx.v4l2
                .as_ref()
                .and_then(|v| v.get("reset"))
                .map(|v| v.trigger_count),
            Some(1)
        );
    }
}
