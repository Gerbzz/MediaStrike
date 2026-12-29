//! Pure-Rust port of `videolan/vlc` `src/libvlc-module.c`.
//!
//! Upstream source: `videolan/vlc/src/libvlc-module.c` (core `"main"` module
//! configuration options, subcategories, sections, ranges, choice lists, short
//! CLI flags, safety/volatility flags, and platform default hotkeys).
//!
//! License provenance: GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`), matching the upstream VideoLAN VLC core module.

use std::collections::HashMap;

use crate::prelude::*;

/// Builtin module name (`MODULE_NAME` in `src/libvlc-module.c`).
pub const MODULE_NAME: &str = "core";
/// Dynamic plugin symbol name (`vlc_module_name` in `src/libvlc-module.c`).
pub const VLC_MODULE_NAME: &str = "main";
/// Core module description.
pub const CORE_MODULE_DESCRIPTION: &str = "core program";

/// Default audio output volume step (`AOUT_VOLUME_STEP`).
pub const AOUT_VOLUME_STEP: f64 = 12.8;
/// Default nominal audio volume (`AOUT_VOLUME_DEFAULT`).
pub const AOUT_VOLUME_DEFAULT: i64 = 256;
/// Default network application-layer MTU (`MTU_DEFAULT`).
pub const MTU_DEFAULT: i64 = 1400;
/// Default presentation timestamp caching delay (`DEFAULT_PTS_DELAY = 300 ms`).
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

// Audio channel / stereo mode constants (`include/vlc_aout.h`).
pub const AOUT_VAR_CHAN_UNSET: i32 = 0;
pub const AOUT_VAR_CHAN_STEREO: i32 = 1;
pub const AOUT_VAR_CHAN_RSTEREO: i32 = 2;
pub const AOUT_VAR_CHAN_LEFT: i32 = 3;
pub const AOUT_VAR_CHAN_RIGHT: i32 = 4;
pub const AOUT_VAR_CHAN_DOLBYS: i32 = 5;
pub const AOUT_VAR_CHAN_MONO: i32 = 7;

// Audio mix mode constants (`include/vlc_aout.h`).
pub const AOUT_MIX_MODE_UNSET: i32 = 0;
pub const AOUT_MIX_MODE_STEREO: i32 = 1;
pub const AOUT_MIX_MODE_BINAURAL: i32 = 2;
pub const AOUT_MIX_MODE_4_0: i32 = 3;
pub const AOUT_MIX_MODE_5_1: i32 = 4;
pub const AOUT_MIX_MODE_7_1: i32 = 5;

// Video alignment flags (`include/vlc_vout.h`).
pub const VOUT_ALIGN_LEFT: i32 = 0x0001;
pub const VOUT_ALIGN_RIGHT: i32 = 0x0002;
pub const VOUT_ALIGN_TOP: i32 = 0x0004;
pub const VOUT_ALIGN_BOTTOM: i32 = 0x0008;

// Video stereo 3D output modes (`include/vlc_vout.h`).
pub const VIDEO_STEREO_OUTPUT_AUTO: i32 = 0;
pub const VIDEO_STEREO_OUTPUT_STEREO: i32 = 1;
pub const VIDEO_STEREO_OUTPUT_LEFT_ONLY: i32 = 2;
pub const VIDEO_STEREO_OUTPUT_RIGHT_ONLY: i32 = 3;
pub const VIDEO_STEREO_OUTPUT_SIDE_BY_SIDE: i32 = 4;

// Subpicture alignment flags (`include/vlc_subpicture.h`).
pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;

// Video fitting modes (`enum vlc_video_fitting` in `include/vlc_vout_display.h`).
pub const VLC_VIDEO_FIT_NONE: i32 = 0;
pub const VLC_VIDEO_FIT_SMALLER: i32 = 1;
pub const VLC_VIDEO_FIT_LARGER: i32 = 2;
pub const VLC_VIDEO_FIT_WIDTH: i32 = 3;
pub const VLC_VIDEO_FIT_HEIGHT: i32 = 4;

// Subpicture display area modes (`enum vlc_subpicture_area` in `include/vlc_vout_display.h`).
pub const VLC_SUBPICTURE_AREA_VIDEO: i32 = 0;
pub const VLC_SUBPICTURE_AREA_WINDOW: i32 = 1;
pub const VLC_SUBPICTURE_AREA_VIDEO_CROP: i32 = 2;

// Player restore playback position (`enum vlc_player_restore_playback_pos` in `include/vlc_player.h`).
pub const VLC_PLAYER_RESTORE_PLAYBACK_POS_NEVER: i32 = 0;
pub const VLC_PLAYER_RESTORE_PLAYBACK_POS_ASK: i32 = 1;
pub const VLC_PLAYER_RESTORE_PLAYBACK_POS_ALWAYS: i32 = 2;

// Config subcategory IDs (`enum vlc_config_subcat` in `include/vlc_plugin.h`).
pub const SUBCAT_HIDDEN: i32 = -1;
pub const SUBCAT_UNKNOWN: i32 = 0;
pub const SUBCAT_INTERFACE_GENERAL: i32 = 101;
pub const SUBCAT_INTERFACE_MAIN: i32 = 102;
pub const SUBCAT_INTERFACE_CONTROL: i32 = 103;
pub const SUBCAT_INTERFACE_HOTKEYS: i32 = 104;
pub const SUBCAT_AUDIO_GENERAL: i32 = 201;
pub const SUBCAT_AUDIO_AOUT: i32 = 202;
pub const SUBCAT_AUDIO_AFILTER: i32 = 203;
pub const SUBCAT_AUDIO_VISUAL: i32 = 204;
pub const SUBCAT_AUDIO_RESAMPLER: i32 = 206;
pub const SUBCAT_VIDEO_GENERAL: i32 = 301;
pub const SUBCAT_VIDEO_VOUT: i32 = 302;
pub const SUBCAT_VIDEO_VFILTER: i32 = 303;
pub const SUBCAT_VIDEO_SUBPIC: i32 = 305;
pub const SUBCAT_INPUT_GENERAL: i32 = 401;
pub const SUBCAT_INPUT_DEMUX: i32 = 403;
pub const SUBCAT_INPUT_VCODEC: i32 = 404;
pub const SUBCAT_INPUT_STREAM_FILTER: i32 = 407;
pub const SUBCAT_SOUT_GENERAL: i32 = 501;
pub const SUBCAT_SOUT_STREAM: i32 = 502;
pub const SUBCAT_SOUT_ACO: i32 = 504;
pub const SUBCAT_SOUT_PACKETIZER: i32 = 505;
pub const SUBCAT_ADVANCED_MISC: i32 = 602;
pub const SUBCAT_PLAYLIST_GENERAL: i32 = 701;
pub const SUBCAT_PLAYLIST_SD: i32 = 702;

// Configuration item type codes (`include/vlc_plugin.h`).
pub const CONFIG_HINT_CATEGORY: u8 = 0x02;
pub const CONFIG_SUBCATEGORY: u8 = 0x07;
pub const CONFIG_SECTION: u8 = 0x08;
pub const CONFIG_ITEM_FLOAT: u8 = 1 << 5;
pub const CONFIG_ITEM_INTEGER: u8 = 2 << 5;
pub const CONFIG_ITEM_BOOL: u8 = 3 << 5;
pub const CONFIG_ITEM_STRING: u8 = 4 << 5;
pub const CONFIG_ITEM_PASSWORD: u8 = CONFIG_ITEM_STRING | 0x01;
pub const CONFIG_ITEM_KEY: u8 = CONFIG_ITEM_STRING | 0x02;
pub const CONFIG_ITEM_MODULE: u8 = CONFIG_ITEM_STRING | 0x04;
pub const CONFIG_ITEM_MODULE_CAT: u8 = CONFIG_ITEM_STRING | 0x05;
pub const CONFIG_ITEM_MODULE_LIST: u8 = CONFIG_ITEM_STRING | 0x06;
pub const CONFIG_ITEM_MODULE_LIST_CAT: u8 = CONFIG_ITEM_STRING | 0x07;
pub const CONFIG_ITEM_LOADFILE: u8 = CONFIG_ITEM_STRING | 0x0C;
pub const CONFIG_ITEM_DIRECTORY: u8 = CONFIG_ITEM_STRING | 0x0E;

// Choice arrays matching `src/libvlc-module.c`.
pub const SNAP_FORMATS: &[&str] = &["png", "jpg", "tiff", "webp"];

pub const ROLES: &[&str] = &[
    "video",
    "music",
    "communication",
    "game",
    "notification",
    "animation",
    "production",
    "accessibility",
    "test",
];
pub const ROLES_TEXT: &[&str] = &[
    "Video",
    "Music",
    "Communication",
    "Game",
    "Notification",
    "Animation",
    "Production",
    "Accessibility",
    "Test",
];

pub const FORCE_DOLBY_VALUES: &[i32] = &[0, 1, 2];
pub const FORCE_DOLBY_DESCRIPTIONS: &[&str] = &["Auto", "On", "Off"];

pub const STEREO_MODE_VALUES: &[i32] = &[
    AOUT_VAR_CHAN_UNSET,
    AOUT_VAR_CHAN_STEREO,
    AOUT_VAR_CHAN_RSTEREO,
    AOUT_VAR_CHAN_LEFT,
    AOUT_VAR_CHAN_RIGHT,
    AOUT_VAR_CHAN_DOLBYS,
    AOUT_VAR_CHAN_MONO,
];
pub const STEREO_MODE_TEXTS: &[&str] = &[
    "Unset",
    "Stereo",
    "Reverse stereo",
    "Left",
    "Right",
    "Dolby Surround",
    "Mono",
];

pub const MIX_MODE_VALUES: &[i32] = &[
    AOUT_MIX_MODE_UNSET,
    AOUT_MIX_MODE_STEREO,
    AOUT_MIX_MODE_BINAURAL,
    AOUT_MIX_MODE_4_0,
    AOUT_MIX_MODE_5_1,
    AOUT_MIX_MODE_7_1,
];
pub const MIX_MODE_TEXTS: &[&str] = &["Unset", "Stereo", "Binaural", "4.0", "5.1", "7.1"];

pub const REPLAY_GAIN_MODE: &[&str] = &["none", "track", "album"];
pub const REPLAY_GAIN_MODE_TEXT: &[&str] = &["None", "Track", "Album"];

pub const ALIGN_VALUES: &[i32] = &[
    0,
    VOUT_ALIGN_LEFT,
    VOUT_ALIGN_RIGHT,
    VOUT_ALIGN_TOP,
    VOUT_ALIGN_BOTTOM,
    VOUT_ALIGN_TOP | VOUT_ALIGN_LEFT,
    VOUT_ALIGN_TOP | VOUT_ALIGN_RIGHT,
    VOUT_ALIGN_BOTTOM | VOUT_ALIGN_LEFT,
    VOUT_ALIGN_BOTTOM | VOUT_ALIGN_RIGHT,
];
pub const ALIGN_DESCRIPTIONS: &[&str] = &[
    "Center",
    "Left",
    "Right",
    "Top",
    "Bottom",
    "Top-Left",
    "Top-Right",
    "Bottom-Left",
    "Bottom-Right",
];

pub const DEINTERLACE_VALUES: &[i32] = &[0, -1, 1];
pub const DEINTERLACE_TEXTS: &[&str] = &["Off", "Automatic", "On"];

pub const DEINTERLACE_MODES: &[&str] = &[
    "auto", "discard", "blend", "mean", "bob", "linear", "x", "yadif", "yadif2x", "phosphor",
    "ivtc",
];
pub const DEINTERLACE_MODE_TEXTS: &[&str] = &[
    "Auto",
    "Discard",
    "Blend",
    "Mean",
    "Bob",
    "Linear",
    "X",
    "Yadif",
    "Yadif (2x)",
    "Phosphor",
    "Film NTSC (IVTC)",
];

pub const VIDEO_STEREO_FORMATS: &[i32] = &[
    VIDEO_STEREO_OUTPUT_AUTO,
    VIDEO_STEREO_OUTPUT_STEREO,
    VIDEO_STEREO_OUTPUT_LEFT_ONLY,
    VIDEO_STEREO_OUTPUT_RIGHT_ONLY,
    VIDEO_STEREO_OUTPUT_SIDE_BY_SIDE,
];
pub const VIDEO_STEREO_FORMATS_TEXT: &[&str] = &[
    "Auto",
    "Stereo",
    "Left Only",
    "Right Only",
    "Side-by-Side",
];

pub const POS_VALUES: &[i32] = &[
    0,
    SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_RIGHT,
    SUBPICTURE_ALIGN_TOP,
    SUBPICTURE_ALIGN_BOTTOM,
    SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT,
    SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_RIGHT,
];
pub const POS_DESCRIPTIONS: &[&str] = &[
    "Center",
    "Left",
    "Right",
    "Top",
    "Bottom",
    "Top-Left",
    "Top-Right",
    "Bottom-Left",
    "Bottom-Right",
];

pub const SUB_ALIGN_VALUES: &[i32] = &[-1, 0, 1, 2, 4, 8, 5, 6, 9, 10];
pub const SUB_ALIGN_DESCRIPTIONS: &[&str] = &[
    "Unset",
    "Center",
    "Left",
    "Right",
    "Top",
    "Bottom",
    "Top-Left",
    "Top-Right",
    "Bottom-Left",
    "Bottom-Right",
];

pub const SCREENSAVER_VALUES: &[i32] = &[0, 2, 1];
pub const SCREENSAVER_TEXTS: &[&str] = &["Never", "When fullscreen", "Always"];

pub const FIT_VALUES: &[i32] = &[
    VLC_VIDEO_FIT_SMALLER,
    VLC_VIDEO_FIT_LARGER,
    VLC_VIDEO_FIT_WIDTH,
    VLC_VIDEO_FIT_HEIGHT,
];
pub const FIT_DESCRIPTIONS: &[&str] = &["Smaller", "Larger", "Width", "Height"];

pub const MOUSE_PAUSE_POLICY_VALUES: &[&str] = &["auto", "disabled", "pause-on-released"];
pub const MOUSE_PAUSE_POLICY_DESCRIPTIONS: &[&str] = &[
    "Auto",
    "Disabled",
    "Toggle pause immediately on mouse released",
];

pub const CLOCK_MASTER_VALUES: &[&str] = &["auto", "input", "audio", "monotonic"];
pub const CLOCK_MASTER_DESCRIPTIONS: &[&str] = &["Auto", "Input (PCR)", "Audio", "Monotonic"];

pub const CLOCK_VALUES: &[i32] = &[-1, 0, 1];
pub const CLOCK_DESCRIPTIONS: &[&str] = &["Default", "Disable", "Enable"];

pub const CAPTIONS_VALUES: &[i32] = &[608, 708];
pub const CAPTIONS_TEXTS: &[&str] = &["EIA/CEA 608", "CEA 708"];

pub const PREFRES_VALUES: &[i32] = &[-1, 1080, 720, 576, 360, 240];
pub const PREFRES_TEXTS: &[&str] = &[
    "Best available",
    "Full HD (1080p)",
    "HD (720p)",
    "Standard Definition (576 or 480 lines)",
    "Low Definition (360 lines)",
    "Very Low Definition (240 lines)",
];

pub const RESTORE_PLAYBACK_VALUES: &[i32] = &[
    VLC_PLAYER_RESTORE_PLAYBACK_POS_NEVER,
    VLC_PLAYER_RESTORE_PLAYBACK_POS_ASK,
    VLC_PLAYER_RESTORE_PLAYBACK_POS_ALWAYS,
];
pub const RESTORE_PLAYBACK_DESC: &[&str] = &[
    "Never resume playback where it was left off",
    "Ask when the playback starts",
    "Always resume playback where it was left off",
];

pub const SPU_FILL_MODE_VALUES: &[i32] = &[
    VLC_SUBPICTURE_AREA_VIDEO,
    VLC_SUBPICTURE_AREA_WINDOW,
    VLC_SUBPICTURE_AREA_VIDEO_CROP,
];
pub const SPU_FILL_MODE_TEXTS: &[&str] =
    &["Inside Video", "In Full Window", "Inside Cropped Video"];

pub const CLOCK_SOURCES: &[&str] = &["", "perf", "multimedia"];
pub const CLOCK_SOURCES_TEXT: &[&str] = &["Auto", "Performance counters", "Multimedia timers"];

pub const RECURSIVE_LIST: &[&str] = &["none", "collapse", "expand"];
pub const RECURSIVE_LIST_TEXT: &[&str] = &["None", "Collapse", "Expand"];

pub const MOUSE_WHEEL_VALUES: &[i32] = &[-1, 0, 2, 3];
pub const MOUSE_WHEEL_TEXTS: &[&str] = &[
    "Ignore",
    "Volume control",
    "Position control",
    "Position control reversed",
];

// Platform-dependent device and path defaults.
#[cfg(target_os = "windows")]
pub const DEFAULT_DVD_DEVICE: Option<&str> = None;
#[cfg(target_os = "openbsd")]
pub const DEFAULT_DVD_DEVICE: Option<&str> = Some("/dev/cd0c");
#[cfg(target_os = "linux")]
pub const DEFAULT_DVD_DEVICE: Option<&str> = Some("/dev/sr0");
#[cfg(not(any(target_os = "windows", target_os = "openbsd", target_os = "linux")))]
pub const DEFAULT_DVD_DEVICE: Option<&str> = Some("/dev/dvd");

#[cfg(target_os = "windows")]
pub const DEFAULT_VCD_DEVICE: Option<&str> = Some("D:");
#[cfg(target_os = "openbsd")]
pub const DEFAULT_VCD_DEVICE: Option<&str> = Some("/dev/cd0c");
#[cfg(target_os = "linux")]
pub const DEFAULT_VCD_DEVICE: Option<&str> = Some("/dev/sr0");
#[cfg(not(any(target_os = "windows", target_os = "openbsd", target_os = "linux")))]
pub const DEFAULT_VCD_DEVICE: Option<&str> = Some("/dev/cdrom");

#[cfg(target_os = "windows")]
pub const DEFAULT_SUB_PATH: &str = ".\\subtitles, .\\subs";
#[cfg(not(target_os = "windows"))]
pub const DEFAULT_SUB_PATH: &str = "./Subtitles, ./subtitles, ./Subs, ./subs";

/// Configuration item classification (`CONFIG_HINT_*` / `CONFIG_ITEM_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum ConfigItemType {
    CategoryHint = CONFIG_HINT_CATEGORY,
    Subcategory = CONFIG_SUBCATEGORY,
    Section = CONFIG_SECTION,
    Float = CONFIG_ITEM_FLOAT,
    Integer = CONFIG_ITEM_INTEGER,
    Bool = CONFIG_ITEM_BOOL,
    String = CONFIG_ITEM_STRING,
    Password = CONFIG_ITEM_PASSWORD,
    Key = CONFIG_ITEM_KEY,
    Module = CONFIG_ITEM_MODULE,
    ModuleCat = CONFIG_ITEM_MODULE_CAT,
    ModuleList = CONFIG_ITEM_MODULE_LIST,
    ModuleListCat = CONFIG_ITEM_MODULE_LIST_CAT,
    LoadFile = CONFIG_ITEM_LOADFILE,
    Directory = CONFIG_ITEM_DIRECTORY,
}

impl ConfigItemType {
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    pub const fn is_item(self) -> bool {
        (self.as_u8() & !0x0F) != 0
    }

    pub const fn is_string_type(self) -> bool {
        (self.as_u8() & CONFIG_ITEM_STRING) != 0
    }

    pub const fn is_integer_type(self) -> bool {
        (self.as_u8() & CONFIG_ITEM_INTEGER) != 0 && self.as_u8() != CONFIG_ITEM_BOOL
    }

    pub const fn is_float_type(self) -> bool {
        self.as_u8() == CONFIG_ITEM_FLOAT
    }
}

/// Option modifier flags (`change_safe`, `change_volatile`, `change_private`, `add_obsolete_*`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct ConfigFlags {
    pub safe: bool,
    pub volatile: bool,
    pub private: bool,
    pub removed: bool,
}

/// Scalar bounds (`change_integer_range` / `change_float_range`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum ConfigRange {
    Int { min: i64, max: i64 },
    Float { min: f64, max: f64 },
}

/// Enumerated choices (`change_integer_list` / `change_string_list`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ConfigChoices {
    Int {
        values: &'static [i32],
        labels: &'static [&'static str],
    },
    Str {
        values: &'static [&'static str],
        labels: &'static [&'static str],
    },
}

/// Default value for a configuration item.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum ConfigDefault {
    None,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Option<&'static str>),
}

impl ConfigDefault {
    pub fn to_vlc_value(self) -> VlcValue {
        match self {
            Self::None => VlcValue::Void,
            Self::Bool(b) => VlcValue::Bool(b),
            Self::Int(i) => VlcValue::Int(i),
            Self::Float(f) => VlcValue::Float(f as f32),
            Self::Str(Some(s)) => VlcValue::String(s.to_owned()),
            Self::Str(None) => VlcValue::String(String::new()),
        }
    }
}

/// A single entry in the core module configuration descriptor table.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigEntry {
    pub item_type: ConfigItemType,
    pub subcategory: i32,
    pub name: Option<&'static str>,
    pub capability: Option<&'static str>,
    pub text: Option<&'static str>,
    pub longtext: Option<&'static str>,
    pub default: ConfigDefault,
    pub range: Option<ConfigRange>,
    pub choices: Option<ConfigChoices>,
    pub short: Option<char>,
    pub flags: ConfigFlags,
}

impl ConfigEntry {
    pub const fn is_option(&self) -> bool {
        self.item_type.is_item() && !self.flags.removed
    }

    pub const fn is_obsolete(&self) -> bool {
        self.flags.removed
    }
}

/// Complete core module descriptor built by `core_module_descriptor()`.
#[derive(Debug, Clone, PartialEq)]
pub struct CoreModuleDescriptor {
    pub module_name: &'static str,
    pub plugin_name: &'static str,
    pub description: &'static str,
    pub entries: Vec<ConfigEntry>,
}

impl CoreModuleDescriptor {
    /// Look up an active (non-removed) configuration option by exact name.
    pub fn find_option(&self, name: &str) -> Option<&ConfigEntry> {
        self.entries
            .iter()
            .find(|e| e.is_option() && e.name == Some(name))
    }

    /// Look up an active option by single-character CLI shortcut (e.g. `'f'`, `'A'`).
    pub fn find_by_short(&self, short: char) -> Option<&ConfigEntry> {
        self.entries
            .iter()
            .find(|e| e.is_option() && e.short == Some(short))
    }

    /// Iterate over all active (non-removed, non-hint) configuration options.
    pub fn options(&self) -> impl Iterator<Item = &ConfigEntry> {
        self.entries.iter().filter(|e| e.is_option())
    }

    /// Collect all active options belonging to `subcategory`.
    pub fn options_in_subcat(&self, subcategory: i32) -> Vec<&ConfigEntry> {
        self.options()
            .filter(|e| e.subcategory == subcategory)
            .collect()
    }

    /// Collect all options marked `change_safe()` (modifiable by untrusted sources).
    pub fn safe_options(&self) -> Vec<&ConfigEntry> {
        self.options().filter(|e| e.flags.safe).collect()
    }

    /// Collect all obsolete/removed option entries.
    pub fn obsolete_options(&self) -> Vec<&ConfigEntry> {
        self.entries.iter().filter(|e| e.is_obsolete()).collect()
    }

    /// Build a map of active option names to their default `VlcValue`.
    pub fn default_value_map(&self) -> HashMap<&'static str, VlcValue> {
        let mut map = HashMap::new();
        for entry in self.options() {
            if let Some(name) = entry.name {
                map.insert(name, entry.default.to_vlc_value());
            }
        }
        map
    }

    /// Validate a candidate `VlcValue` against the option's type, bounds, and choice list.
    pub fn validate_value(&self, name: &str, value: &VlcValue) -> VlcResult<()> {
        let entry = self
            .find_option(name)
            .ok_or_else(|| VlcError::NotFound(format!("unknown option '{name}'")))?;

        match (entry.item_type, value) {
            (ConfigItemType::Bool, VlcValue::Bool(_)) => Ok(()),
            (ConfigItemType::Integer, VlcValue::Int(v)) => {
                if let Some(ConfigRange::Int { min, max }) = entry.range {
                    if *v < min || *v > max {
                        return Err(VlcError::InvalidArg(format!(
                            "option '{name}' value {v} out of range [{min}, {max}]"
                        )));
                    }
                }
                if let Some(ConfigChoices::Int { values, .. }) = entry.choices {
                    let ok = i32::try_from(*v)
                        .map(|iv| values.contains(&iv))
                        .unwrap_or(false);
                    if !ok {
                        return Err(VlcError::InvalidArg(format!(
                            "option '{name}' value {v} is not in allowed choices"
                        )));
                    }
                }
                Ok(())
            }
            (ConfigItemType::Float, VlcValue::Float(v)) => {
                let vf = f64::from(*v);
                if !vf.is_finite() {
                    return Err(VlcError::InvalidArg(format!(
                        "option '{name}' float must be finite"
                    )));
                }
                if let Some(ConfigRange::Float { min, max }) = entry.range {
                    if vf < min || vf > max {
                        return Err(VlcError::InvalidArg(format!(
                            "option '{name}' value {vf} out of range [{min}, {max}]"
                        )));
                    }
                }
                Ok(())
            }
            (t, VlcValue::String(s)) if t.is_string_type() => {
                if let Some(ConfigChoices::Str { values, .. }) = entry.choices {
                    if !values.contains(&s.as_str()) {
                        return Err(VlcError::InvalidArg(format!(
                            "option '{name}' value '{s}' is not in allowed choices"
                        )));
                    }
                }
                Ok(())
            }
            _ => Err(VlcError::BadVar),
        }
    }
}

struct CoreConfigBuilder {
    current_subcat: i32,
    entries: Vec<ConfigEntry>,
}

impl CoreConfigBuilder {
    fn new() -> Self {
        Self {
            current_subcat: SUBCAT_UNKNOWN,
            entries: Vec::with_capacity(280),
        }
    }

    fn set_subcategory(&mut self, subcat: i32) {
        self.current_subcat = subcat;
        self.entries.push(ConfigEntry {
            item_type: ConfigItemType::Subcategory,
            subcategory: subcat,
            name: None,
            capability: None,
            text: None,
            longtext: None,
            default: ConfigDefault::Int(i64::from(subcat)),
            range: None,
            choices: None,
            short: None,
            flags: ConfigFlags::default(),
        });
    }

    fn add_category_hint(&mut self, text: &'static str, longtext: Option<&'static str>) {
        self.entries.push(ConfigEntry {
            item_type: ConfigItemType::CategoryHint,
            subcategory: self.current_subcat,
            name: None,
            capability: None,
            text: Some(text),
            longtext,
            default: ConfigDefault::None,
            range: None,
            choices: None,
            short: None,
            flags: ConfigFlags::default(),
        });
    }

    fn set_section(&mut self, text: &'static str, longtext: Option<&'static str>) {
        self.entries.push(ConfigEntry {
            item_type: ConfigItemType::Section,
            subcategory: self.current_subcat,
            name: None,
            capability: None,
            text: Some(text),
            longtext,
            default: ConfigDefault::None,
            range: None,
            choices: None,
            short: None,
            flags: ConfigFlags::default(),
        });
    }

    fn push_item(
        &mut self,
        item_type: ConfigItemType,
        name: &'static str,
        text: Option<&'static str>,
        longtext: Option<&'static str>,
        default: ConfigDefault,
    ) {
        self.entries.push(ConfigEntry {
            item_type,
            subcategory: self.current_subcat,
            name: Some(name),
            capability: None,
            text,
            longtext,
            default,
            range: None,
            choices: None,
            short: None,
            flags: ConfigFlags::default(),
        });
    }

    fn add_bool(
        &mut self,
        name: &'static str,
        val: bool,
        text: &'static str,
        longtext: Option<&'static str>,
    ) {
        self.push_item(
            ConfigItemType::Bool,
            name,
            Some(text),
            longtext,
            ConfigDefault::Bool(val),
        );
    }

    fn add_integer(
        &mut self,
        name: &'static str,
        val: i64,
        text: &'static str,
        longtext: Option<&'static str>,
    ) {
        self.push_item(
            ConfigItemType::Integer,
            name,
            Some(text),
            longtext,
            ConfigDefault::Int(val),
        );
    }

    fn add_integer_with_range(
        &mut self,
        name: &'static str,
        val: i64,
        min: i64,
        max: i64,
        text: &'static str,
        longtext: Option<&'static str>,
    ) {
        self.add_integer(name, val, text, longtext);
        self.change_integer_range(min, max);
    }

    fn add_float(
        &mut self,
        name: &'static str,
        val: f64,
        text: &'static str,
        longtext: Option<&'static str>,
    ) {
        self.push_item(
            ConfigItemType::Float,
            name,
            Some(text),
            longtext,
            ConfigDefault::Float(val),
        );
    }

    fn add_string(
        &mut self,
        name: &'static str,
        val: Option<&'static str>,
        text: &'static str,
        longtext: Option<&'static str>,
    ) {
        self.push_item(
            ConfigItemType::String,
            name,
            Some(text),
            longtext,
            ConfigDefault::Str(val),
        );
    }

    fn add_password(
        &mut self,
        name: &'static str,
        val: Option<&'static str>,
        text: &'static str,
        longtext: Option<&'static str>,
    ) {
        self.push_item(
            ConfigItemType::Password,
            name,
            Some(text),
            longtext,
            ConfigDefault::Str(val),
        );
    }

    fn add_loadfile(
        &mut self,
        name: &'static str,
        val: Option<&'static str>,
        text: &'static str,
        longtext: Option<&'static str>,
    ) {
        self.push_item(
            ConfigItemType::LoadFile,
            name,
            Some(text),
            longtext,
            ConfigDefault::Str(val),
        );
    }

    fn add_directory(
        &mut self,
        name: &'static str,
        val: Option<&'static str>,
        text: &'static str,
        longtext: Option<&'static str>,
    ) {
        self.push_item(
            ConfigItemType::Directory,
            name,
            Some(text),
            longtext,
            ConfigDefault::Str(val),
        );
    }

    fn add_module(
        &mut self,
        name: &'static str,
        cap: &'static str,
        val: Option<&'static str>,
        text: &'static str,
        longtext: Option<&'static str>,
    ) {
        self.push_item(
            ConfigItemType::Module,
            name,
            Some(text),
            longtext,
            ConfigDefault::Str(val),
        );
        if let Some(last) = self.entries.last_mut() {
            last.capability = Some(cap);
        }
    }

    fn add_module_list(
        &mut self,
        name: &'static str,
        cap: &'static str,
        val: Option<&'static str>,
        text: &'static str,
        longtext: Option<&'static str>,
    ) {
        self.push_item(
            ConfigItemType::ModuleList,
            name,
            Some(text),
            longtext,
            ConfigDefault::Str(val),
        );
        if let Some(last) = self.entries.last_mut() {
            last.capability = Some(cap);
        }
    }

    fn add_module_cat(
        &mut self,
        name: &'static str,
        subcategory: i32,
        val: Option<&'static str>,
        text: &'static str,
        longtext: Option<&'static str>,
    ) {
        self.push_item(
            ConfigItemType::ModuleCat,
            name,
            Some(text),
            longtext,
            ConfigDefault::Str(val),
        );
        self.change_integer_range(i64::from(subcategory), 0);
    }

    fn add_module_list_cat(
        &mut self,
        name: &'static str,
        subcategory: i32,
        val: Option<&'static str>,
        text: &'static str,
        longtext: Option<&'static str>,
    ) {
        self.push_item(
            ConfigItemType::ModuleListCat,
            name,
            Some(text),
            longtext,
            ConfigDefault::Str(val),
        );
        self.change_integer_range(i64::from(subcategory), 0);
    }

    fn add_key(
        &mut self,
        global_name: &'static str,
        name: &'static str,
        val: Option<&'static str>,
        text: &'static str,
        longtext: Option<&'static str>,
    ) {
        self.push_item(
            ConfigItemType::Key,
            global_name,
            Some(text),
            longtext,
            ConfigDefault::Str(None),
        );
        self.push_item(
            ConfigItemType::Key,
            name,
            Some(text),
            longtext,
            ConfigDefault::Str(val),
        );
    }

    fn add_obsolete(&mut self, item_type: ConfigItemType, name: &'static str) {
        self.entries.push(ConfigEntry {
            item_type,
            subcategory: self.current_subcat,
            name: Some(name),
            capability: None,
            text: None,
            longtext: None,
            default: ConfigDefault::None,
            range: None,
            choices: None,
            short: None,
            flags: ConfigFlags {
                removed: true,
                ..ConfigFlags::default()
            },
        });
    }

    fn change_short(&mut self, ch: char) {
        if let Some(last) = self.entries.last_mut() {
            last.short = Some(ch);
        }
    }

    fn change_integer_range(&mut self, min: i64, max: i64) {
        if let Some(last) = self.entries.last_mut() {
            last.range = Some(ConfigRange::Int { min, max });
        }
    }

    fn change_float_range(&mut self, min: f64, max: f64) {
        if let Some(last) = self.entries.last_mut() {
            last.range = Some(ConfigRange::Float { min, max });
        }
    }

    fn change_integer_list(
        &mut self,
        values: &'static [i32],
        labels: &'static [&'static str],
    ) {
        if let Some(last) = self.entries.last_mut() {
            last.choices = Some(ConfigChoices::Int { values, labels });
        }
    }

    fn change_string_list(
        &mut self,
        values: &'static [&'static str],
        labels: &'static [&'static str],
    ) {
        if let Some(last) = self.entries.last_mut() {
            last.choices = Some(ConfigChoices::Str { values, labels });
        }
    }

    fn change_private(&mut self) {
        if let Some(last) = self.entries.last_mut() {
            last.flags.private = true;
        }
    }

    fn change_volatile(&mut self) {
        if let Some(last) = self.entries.last_mut() {
            last.flags.private = true;
            last.flags.volatile = true;
        }
    }

    fn change_safe(&mut self) {
        if let Some(last) = self.entries.last_mut() {
            last.flags.safe = true;
        }
    }
}

/// Platform-specific default keybindings matching `#if defined(__APPLE__)` / Windows / Unix.
struct HotkeyDefaults {
    toggle_fullscreen: &'static str,
    leave_fullscreen: &'static str,
    play_pause: &'static str,
    simple_pause: Option<&'static str>,
    play: Option<&'static str>,
    faster: &'static str,
    slower: &'static str,
    rate_normal: Option<&'static str>,
    rate_faster_fine: Option<&'static str>,
    rate_slower_fine: Option<&'static str>,
    next: &'static str,
    prev: &'static str,
    projection_toggle: Option<&'static str>,
    stop: &'static str,
    position: &'static str,
    jump_m_extrashort: &'static str,
    jump_p_extrashort: &'static str,
    jump_m_short: &'static str,
    jump_p_short: &'static str,
    jump_m_medium: &'static str,
    jump_p_medium: &'static str,
    jump_m_long: &'static str,
    jump_p_long: &'static str,
    frame_next: &'static str,
    frame_previous: &'static str,
    nav_activate: &'static str,
    nav_up: &'static str,
    nav_down: &'static str,
    nav_left: &'static str,
    nav_right: &'static str,
    quit: &'static str,
    vol_up: &'static str,
    vol_down: &'static str,
    vol_mute: &'static str,
    subdelay_up: &'static str,
    subdelay_down: &'static str,
    subpos_down: Option<&'static str>,
    subpos_up: Option<&'static str>,
    subtext_scaleup: &'static str,
    subtext_scaledown: &'static str,
    subtext_scale: &'static str,
    subsync_markaudio: &'static str,
    subsync_marksub: &'static str,
    subsync_apply: &'static str,
    subsync_reset: &'static str,
    audiodelay_up: &'static str,
    audiodelay_down: &'static str,
    audio_track: &'static str,
    subtitle_track: &'static str,
    subtitle_toggle: &'static str,
    subtitle_control_s: &'static str,
    subtitle_revtrack: &'static str,
    program_sid_next: &'static str,
    program_sid_prev: &'static str,
    aspect_ratio: &'static str,
    crop: &'static str,
    toggle_autoscale: &'static str,
    scale_up: &'static str,
    scale_down: &'static str,
    deinterlace: &'static str,
    deinterlace_mode: &'static str,
    intf_toggle_fsc: &'static str,
    intf_boss: Option<&'static str>,
    intf_popup_menu: &'static str,
    disc_menu: &'static str,
    title_prev: &'static str,
    title_next: &'static str,
    chapter_prev: &'static str,
    chapter_next: &'static str,
    snapshot: &'static str,
    zoom: &'static str,
    unzoom: &'static str,
    random: &'static str,
    loop_key: &'static str,
    crop_top: &'static str,
    uncrop_top: &'static str,
    crop_left: &'static str,
    uncrop_left: &'static str,
    crop_bottom: &'static str,
    uncrop_bottom: &'static str,
    crop_right: &'static str,
    uncrop_right: &'static str,
    viewpoint_fov_in: &'static str,
    viewpoint_fov_out: &'static str,
    zoom_quarter: Option<&'static str>,
    zoom_half: &'static str,
    zoom_original: &'static str,
    zoom_double: &'static str,
    set_bookmark: [&'static str; 10],
    set_bookmark_opt: [Option<&'static str>; 2],
    play_bookmark: [&'static str; 10],
    play_bookmark_opt: [Option<&'static str>; 2],
    record: &'static str,
    wallpaper: Option<&'static str>,
    audiodevice_cycle: &'static str,
    play_clear: Option<&'static str>,
}

fn platform_hotkey_defaults() -> HotkeyDefaults {
    if cfg!(target_os = "macos") {
        HotkeyDefaults {
            toggle_fullscreen: "Command+f",
            leave_fullscreen: "Esc",
            play_pause: "Space",
            simple_pause: None,
            play: None,
            faster: "Command+=",
            slower: "Command+-",
            rate_normal: None,
            rate_faster_fine: None,
            rate_slower_fine: None,
            next: "Command+Right",
            prev: "Command+Left",
            projection_toggle: None,
            stop: "Command+.",
            position: "t",
            jump_m_extrashort: "Command+Ctrl+Left",
            jump_p_extrashort: "Command+Ctrl+Right",
            jump_m_short: "Command+Alt+Left",
            jump_p_short: "Command+Alt+Right",
            jump_m_medium: "Command+Shift+Left",
            jump_p_medium: "Command+Shift+Right",
            jump_m_long: "Command+Shift+Alt+Left",
            jump_p_long: "Command+Shift+Alt+Right",
            frame_next: "e",
            frame_previous: "Shift+e",
            nav_activate: "Enter",
            nav_up: "Up",
            nav_down: "Down",
            nav_left: "Left",
            nav_right: "Right",
            quit: "Command+q",
            vol_up: "Command+Up",
            vol_down: "Command+Down",
            vol_mute: "Command+Alt+Down",
            subdelay_up: "j",
            subdelay_down: "h",
            subpos_down: None,
            subpos_up: None,
            subtext_scaleup: "Command+Mouse Wheel Up",
            subtext_scaledown: "Command+Mouse Wheel Down",
            subtext_scale: "Command+0",
            subsync_markaudio: "Shift+h",
            subsync_marksub: "Shift+j",
            subsync_apply: "Shift+k",
            subsync_reset: "Command+Shift+k",
            audiodelay_up: "g",
            audiodelay_down: "f",
            audio_track: "l",
            subtitle_track: "s",
            subtitle_toggle: "Shift+s",
            subtitle_control_s: "Command+Shift+v",
            subtitle_revtrack: "Alt+s",
            program_sid_next: "x",
            program_sid_prev: "Shift+x",
            aspect_ratio: "a",
            crop: "c",
            toggle_autoscale: "o",
            scale_up: "Alt+o",
            scale_down: "Shift+Alt+o",
            deinterlace: "d",
            deinterlace_mode: "Shift+d",
            intf_toggle_fsc: "i",
            intf_boss: None,
            intf_popup_menu: "Menu",
            disc_menu: "Ctrl+m",
            title_prev: "Ctrl+p",
            title_next: "Ctrl+n",
            chapter_prev: "Ctrl+u",
            chapter_next: "Ctrl+d",
            snapshot: "Command+Alt+s",
            zoom: "z",
            unzoom: "Shift+z",
            random: "Command+z",
            loop_key: "Shift+l",
            crop_top: "Alt+i",
            uncrop_top: "Alt+Shift+i",
            crop_left: "Alt+j",
            uncrop_left: "Alt+Shift+j",
            crop_bottom: "Alt+k",
            uncrop_bottom: "Alt+Shift+k",
            crop_right: "Alt+l",
            uncrop_right: "Alt+Shift+l",
            viewpoint_fov_in: "Page Up",
            viewpoint_fov_out: "Page Down",
            zoom_quarter: None,
            zoom_half: "Command+0",
            zoom_original: "Command+1",
            zoom_double: "Command+2",
            set_bookmark: [
                "Command+F1",
                "Command+F2",
                "Command+F3",
                "Command+F4",
                "Command+F5",
                "Command+F6",
                "Command+F7",
                "Command+F8",
                "",
                "",
            ],
            set_bookmark_opt: [None, None],
            play_bookmark: ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "", ""],
            play_bookmark_opt: [None, None],
            record: "Command+Shift+r",
            wallpaper: None,
            audiodevice_cycle: "Shift+a",
            play_clear: None,
        }
    } else {
        let (play_pause, next, prev, stop, vol_up, vol_down, vol_mute, frame_next) =
            if cfg!(target_os = "windows") {
                (
                    "Space",
                    "n",
                    "p",
                    "s",
                    "Ctrl+Up",
                    "Ctrl+Down",
                    "m",
                    "e",
                )
            } else {
                (
                    "Space\tMedia Play Pause",
                    "n\tMedia Next Track",
                    "p\tMedia Prev Track",
                    "s\tMedia Stop",
                    "Ctrl+Up\tVolume Up",
                    "Ctrl+Down\tVolume Down",
                    "m\tVolume Mute",
                    "e\tBrowser Next",
                )
            };
        HotkeyDefaults {
            toggle_fullscreen: "f",
            leave_fullscreen: "Esc",
            play_pause,
            simple_pause: Some("Browser Stop"),
            play: Some("Browser Refresh"),
            faster: "+",
            slower: "-",
            rate_normal: Some("="),
            rate_faster_fine: Some("]"),
            rate_slower_fine: Some("["),
            next,
            prev,
            projection_toggle: None,
            stop,
            position: "t",
            jump_m_extrashort: "Shift+Left",
            jump_p_extrashort: "Shift+Right",
            jump_m_short: "Alt+Left",
            jump_p_short: "Alt+Right",
            jump_m_medium: "Ctrl+Left",
            jump_p_medium: "Ctrl+Right",
            jump_m_long: "Ctrl+Alt+Left",
            jump_p_long: "Ctrl+Alt+Right",
            frame_next,
            frame_previous: "Shift+e",
            nav_activate: "Enter",
            nav_up: "Up",
            nav_down: "Down",
            nav_left: "Left",
            nav_right: "Right",
            quit: "Ctrl+q",
            vol_up,
            vol_down,
            vol_mute,
            subdelay_up: "h",
            subdelay_down: "g",
            subpos_down: None,
            subpos_up: None,
            subtext_scaleup: "Ctrl+Mouse Wheel Up",
            subtext_scaledown: "Ctrl+Mouse Wheel Down",
            subtext_scale: "Ctrl+0",
            subsync_markaudio: "Shift+h",
            subsync_marksub: "Shift+j",
            subsync_apply: "Shift+k",
            subsync_reset: "Ctrl+Shift+k",
            audiodelay_up: "k",
            audiodelay_down: "j",
            audio_track: "b",
            subtitle_track: "v",
            subtitle_toggle: "Shift+v",
            subtitle_control_s: "Ctrl+Shift+v",
            subtitle_revtrack: "Alt+v",
            program_sid_next: "x",
            program_sid_prev: "Shift+x",
            aspect_ratio: "a",
            crop: "c",
            toggle_autoscale: "o",
            scale_up: "Alt+o",
            scale_down: "Alt+Shift+o",
            deinterlace: "d",
            deinterlace_mode: "Shift+d",
            intf_toggle_fsc: "i",
            intf_boss: None,
            intf_popup_menu: "Menu",
            disc_menu: "Shift+m",
            title_prev: "Shift+o",
            title_next: "Shift+b",
            chapter_prev: "Shift+p",
            chapter_next: "Shift+n",
            snapshot: "Shift+s",
            zoom: "z",
            unzoom: "Shift+z",
            random: "r",
            loop_key: "l",
            crop_top: "Alt+r",
            uncrop_top: "Alt+Shift+r",
            crop_left: "Alt+d",
            uncrop_left: "Alt+Shift+d",
            crop_bottom: "Alt+c",
            uncrop_bottom: "Alt+Shift+c",
            crop_right: "Alt+f",
            uncrop_right: "Alt+Shift+f",
            viewpoint_fov_in: "Page Up",
            viewpoint_fov_out: "Page Down",
            zoom_quarter: Some("Alt+1"),
            zoom_half: "Alt+2",
            zoom_original: "Alt+3",
            zoom_double: "Alt+4",
            set_bookmark: [
                "Ctrl+F1",
                "Ctrl+F2",
                "Ctrl+F3",
                "Ctrl+F4",
                "Ctrl+F5",
                "Ctrl+F6",
                "Ctrl+F7",
                "Ctrl+F8",
                "Ctrl+F9",
                "Ctrl+F10",
            ],
            set_bookmark_opt: [Some("Ctrl+F9"), Some("Ctrl+F10")],
            play_bookmark: ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10"],
            play_bookmark_opt: [Some("F9"), Some("F10")],
            record: "Shift+r",
            wallpaper: Some("w"),
            audiodevice_cycle: "Shift+a",
            play_clear: Some("Ctrl+w"),
        }
    }
}

fn add_audio_options(b: &mut CoreConfigBuilder) {
    b.set_subcategory(SUBCAT_AUDIO_GENERAL);
    b.add_category_hint(
        "Audio",
        Some(
            "These options allow you to modify the behavior of the audio subsystem, and to add audio filters which can be used for post processing or visual effects (spectrum analyzer, etc.). Enable these filters here, and configure them in the \"audio filters\" modules section.",
        ),
    );
    b.add_bool(
        "audio",
        true,
        "Enable audio",
        Some("You can completely disable the audio output. The audio decoding stage will not take place, thus saving some processing power."),
    );
    b.change_safe();
    b.add_float(
        "gain",
        1.0,
        "Audio gain",
        Some("This linear gain will be applied to outputted audio."),
    );
    b.change_float_range(0.0, 8.0);
    b.add_float(
        "volume-step",
        AOUT_VOLUME_STEP,
        "Audio output volume step",
        Some("The step size of the volume is adjustable using this option."),
    );
    b.change_float_range(1.0, AOUT_VOLUME_DEFAULT as f64);
    b.add_bool("volume-save", true, "Remember the audio volume", None);
    b.add_bool(
        "audio-time-stretch",
        true,
        "Enable time stretching audio",
        Some("This allows playing audio at lower or higher speed without affecting the audio pitch"),
    );
    if cfg!(any(target_os = "android", target_os = "macos", target_os = "windows")) {
        b.add_bool(
            "spdif",
            false,
            "Force S/PDIF support",
            Some("This option should be used when the audio output can't negotiate S/PDIF support."),
        );
    } else {
        b.add_obsolete(ConfigItemType::Bool, "spdif");
    }
    b.add_integer(
        "force-dolby-surround",
        0,
        "Force detection of Dolby Surround",
        Some("Use this when you know your stream is (or is not) encoded with Dolby Surround but fails to be detected as such. Even if the stream is not actually encoded with Dolby Surround, turning on this option might enhance your experience, especially when combined with the Headphone Channel Mixer."),
    );
    b.change_integer_list(FORCE_DOLBY_VALUES, FORCE_DOLBY_DESCRIPTIONS);
    b.add_integer("stereo-mode", 0, "Stereo audio output mode", None);
    b.change_integer_list(STEREO_MODE_VALUES, STEREO_MODE_TEXTS);
    b.add_integer(
        "mix-mode",
        i64::from(AOUT_MIX_MODE_UNSET),
        "Audio mix mode",
        None,
    );
    b.change_integer_list(MIX_MODE_VALUES, MIX_MODE_TEXTS);
    b.add_integer(
        "audio-desync",
        0,
        "Audio desynchronization compensation",
        Some("This delays the audio output. The delay must be given in milliseconds. This can be handy if you notice a lag between the video and the audio."),
    );
    b.change_safe();

    b.set_section("Replay gain", None);
    b.add_string(
        "audio-replay-gain-mode",
        Some(REPLAY_GAIN_MODE[0]),
        "Replay gain mode",
        None,
    );
    b.change_string_list(REPLAY_GAIN_MODE, REPLAY_GAIN_MODE_TEXT);
    b.add_float(
        "audio-replay-gain-preamp",
        0.0,
        "Replay preamp",
        Some("This allows you to change the default target level (89 dB) for stream with replay gain information"),
    );
    b.add_float(
        "audio-replay-gain-default",
        -7.0,
        "Default replay gain",
        Some("This is the gain used for stream without replay gain information"),
    );
    b.add_bool(
        "audio-replay-gain-peak-protection",
        true,
        "Peak protection",
        Some("Protect against sound clipping"),
    );

    b.set_subcategory(SUBCAT_AUDIO_AOUT);
    b.add_module(
        "aout",
        "audio output",
        Some("any"),
        "Audio output module",
        Some("This is the audio output method used by VLC. The default behavior is to automatically select the best method available."),
    );
    b.change_short('A');
    b.add_string(
        "role",
        Some("video"),
        "Media role",
        Some("Media (player) role for operating system policy."),
    );
    b.change_string_list(ROLES, ROLES_TEXT);

    b.set_subcategory(SUBCAT_AUDIO_AFILTER);
    b.add_bool(
        "audio-bitexact",
        false,
        "Enable bit-exact mode (pure mode)",
        Some("This will disable all audio filters, even audio converters. This may result on audio not working if the output can't adapt to the input format."),
    );
    b.add_module_list(
        "audio-filter",
        "audio filter",
        None,
        "Audio filters",
        Some("This adds audio post processing filters, to modify the sound rendering."),
    );

    b.set_subcategory(SUBCAT_AUDIO_VISUAL);
    b.add_module(
        "audio-visual",
        "visualization",
        Some("none"),
        "Audio visualizations",
        Some("This adds visualization modules (spectrum analyzer, etc.)."),
    );

    b.set_subcategory(SUBCAT_AUDIO_RESAMPLER);
    b.add_module(
        "audio-resampler",
        "audio resampler",
        Some("any"),
        "Audio resampler",
        Some("This selects which plugin to use for audio resampling."),
    );
}

fn add_video_options(b: &mut CoreConfigBuilder) {
    b.set_subcategory(SUBCAT_VIDEO_GENERAL);
    b.add_category_hint(
        "Video",
        Some(
            "These options allow you to modify the behavior of the video output subsystem. You can for example enable video filters (deinterlacing, image adjusting, etc.). Enable these filters here and configure them in the \"video filters\" modules section. You can also set many miscellaneous video options.",
        ),
    );
    b.add_bool(
        "video",
        true,
        "Enable video",
        Some("You can completely disable the video output. The video decoding stage will not take place, thus saving some processing power."),
    );
    b.change_safe();
    b.add_bool(
        "grayscale",
        false,
        "Grayscale video output",
        Some("Output video in grayscale. As the color information aren't decoded, this can save some processing power."),
    );
    b.add_bool(
        "fullscreen",
        false,
        "Fullscreen video output",
        Some("Start video in fullscreen mode"),
    );
    b.change_short('f');
    b.change_safe();
    b.add_integer(
        "projection-mode",
        -1,
        "360 videos projection mode",
        Some("Change the 360 video projection mode."),
    );
    b.change_volatile();
    b.change_safe();
    b.add_bool(
        "embedded-video",
        true,
        "Embedded video",
        Some("Embed the video output in the main interface."),
    );
    b.add_bool("xlib", true, "", Some(""));
    b.change_private();
    b.add_bool(
        "drop-late-frames",
        true,
        "Drop late frames",
        Some("This drops frames that are late (arrive to the video output after their intended display date)."),
    );
    b.add_obsolete(ConfigItemType::Bool, "skip-frames");
    b.add_obsolete(ConfigItemType::Bool, "quiet-synchro");
    b.add_bool(
        "keyboard-events",
        true,
        "Key press events",
        Some("This enables VLC hotkeys from the (non-embedded) video window."),
    );
    b.add_bool(
        "mouse-events",
        true,
        "Mouse events",
        Some("This enables handling of mouse clicks on the video."),
    );
    b.add_string(
        "mouse-pause-policy",
        Some(MOUSE_PAUSE_POLICY_VALUES[0]),
        "Mouse Pause Policy",
        Some("This controls how pause on mouse click is handled"),
    );
    b.change_string_list(MOUSE_PAUSE_POLICY_VALUES, MOUSE_PAUSE_POLICY_DESCRIPTIONS);
    b.add_bool(
        "video-on-top",
        false,
        "Always on top",
        Some("Always place the video window on top of other windows."),
    );
    b.add_bool(
        "video-wallpaper",
        false,
        "Enable wallpaper mode",
        Some("The wallpaper mode allows you to display the video as the desktop background."),
    );
    b.add_integer(
        "disable-screensaver",
        1,
        "Disable screensaver",
        Some("Disable the screensaver during video playback."),
    );
    b.change_integer_list(SCREENSAVER_VALUES, SCREENSAVER_TEXTS);
    b.add_integer_with_range(
        "video-fade-in",
        0,
        0,
        10000,
        "Fade-in duration (ms)",
        Some("Fade the video in from black over 0 to 10000 ms. The default of 0 ms disables fade-in."),
    );
    b.change_safe();
    b.add_integer_with_range(
        "video-fade-out",
        0,
        0,
        10000,
        "Fade-out duration (ms)",
        Some("Fade the last picture out to black over 0 to 10000 ms. The default of 0 ms disables fade-out."),
    );
    b.change_safe();
    b.add_bool(
        "video-title-show",
        true,
        "Show media title on video",
        Some("Display the title of the video on top of the movie."),
    );
    b.change_safe();
    b.add_integer(
        "video-stereo-mode",
        i64::from(VIDEO_STEREO_OUTPUT_AUTO),
        "Video Stereo 3D mode",
        Some("Set the Video Stereo 3D mode."),
    );
    b.change_safe();
    b.change_integer_list(VIDEO_STEREO_FORMATS, VIDEO_STEREO_FORMATS_TEXT);
    b.add_integer(
        "video-title-timeout",
        5000,
        "Show video title for x milliseconds",
        Some("Show the video title for n milliseconds, default is 5000 ms (5 sec.)"),
    );
    b.change_safe();
    b.add_integer(
        "video-title-position",
        i64::from(SUBPICTURE_ALIGN_BOTTOM),
        "Position of video title",
        Some("Place on video where to display the title (default bottom center)."),
    );
    b.change_safe();
    b.change_integer_list(POS_VALUES, POS_DESCRIPTIONS);
    b.add_integer(
        "mouse-hide-timeout",
        1000,
        "Hide cursor and fullscreen controller after x milliseconds",
        None,
    );

    b.set_section("Snapshot", None);
    b.add_directory(
        "snapshot-path",
        None,
        "Video snapshot directory (or filename)",
        Some("Directory where the video snapshots will be stored."),
    );
    b.add_string(
        "snapshot-prefix",
        Some("vlcsnap-"),
        "Video snapshot file prefix",
        None,
    );
    b.add_string(
        "snapshot-format",
        Some("png"),
        "Video snapshot format",
        Some("Image format which will be used to store the video snapshots"),
    );
    b.change_string_list(SNAP_FORMATS, SNAP_FORMATS);
    b.add_bool(
        "snapshot-preview",
        true,
        "Display video snapshot preview",
        Some("Display the snapshot preview in the screen's top-left corner."),
    );
    b.add_bool(
        "snapshot-sequential",
        false,
        "Use sequential numbers instead of timestamps",
        Some("Use sequential numbers instead of timestamps for snapshot numbering"),
    );
    b.add_integer(
        "snapshot-width",
        -1,
        "Video snapshot width",
        Some("You can enforce the width of the video snapshot. By default it will keep the original width (-1). Using 0 will scale the width to keep the aspect ratio."),
    );
    b.add_integer(
        "snapshot-height",
        -1,
        "Video snapshot height",
        Some("You can enforce the height of the video snapshot. By default it will keep the original height (-1). Using 0 will scale the height to keep the aspect ratio."),
    );

    b.set_section("Window properties", None);
    b.add_integer(
        "width",
        -1,
        "Video width",
        Some("This requests a specific pixel width for the video window. By default (-1), the width is requested according to the zoom setting."),
    );
    b.change_safe();
    b.add_integer(
        "height",
        -1,
        "Video height",
        Some("This requests a specific pixel height for the video window. By default (-1), the height is requested according to the zoom setting."),
    );
    b.change_safe();
    if cfg!(any(target_os = "macos", target_os = "windows")) {
        b.add_integer(
            "video-x",
            0,
            "Video X coordinate",
            Some("You can enforce the position of the top left corner of the video window (X coordinate)."),
        );
        b.change_safe();
        b.add_integer(
            "video-y",
            0,
            "Video Y coordinate",
            Some("You can enforce the position of the top left corner of the video window (Y coordinate)."),
        );
        b.change_safe();
    }
    b.add_string(
        "crop",
        None,
        "Video cropping",
        Some("This forces the cropping of the source video. Accepted formats are x:y (4:3, 16:9, etc.) expressing the global image aspect."),
    );
    b.change_safe();
    b.add_string(
        "custom-crop-ratios",
        None,
        "Custom crop ratios list",
        Some("Comma separated list of crop ratios which will be added in the interface's crop ratios list."),
    );
    b.add_string(
        "aspect-ratio",
        None,
        "Source aspect ratio",
        Some("This forces the source aspect ratio. For instance, some DVDs claim to be 16:9 while they are actually 4:3. This can also be used as a hint for VLC when a movie does not have aspect ratio information. Accepted formats are x:y (4:3, 16:9, etc.) expressing the global image aspect, or a float value (1.25, 1.3333, etc.) expressing pixel squareness."),
    );
    b.change_safe();
    b.add_bool(
        "autoscale",
        true,
        "Video Auto Scaling",
        Some("Let the video scale to fit a given window or fullscreen."),
    );
    b.change_safe();
    b.add_obsolete(ConfigItemType::Float, "scale");
    b.add_integer(
        "fit",
        i64::from(VLC_VIDEO_FIT_SMALLER),
        "Video fitting",
        Some("This selects the dimension according to which the video will be scaled."),
    );
    b.change_integer_list(FIT_VALUES, FIT_DESCRIPTIONS);
    b.change_safe();
    b.add_string(
        "monitor-par",
        None,
        "Monitor pixel aspect ratio",
        Some("This forces the monitor aspect ratio. Most monitors have square pixels (1:1). If you have a 16:9 screen, you might need to change this to 4:3 in order to keep proportions."),
    );
    b.add_string(
        "custom-aspect-ratios",
        None,
        "Custom aspect ratios list",
        Some("Comma separated list of aspect ratios which will be added in the interface's aspect ratio list."),
    );
    b.add_bool(
        "hdtv-fix",
        true,
        "Fix HDTV height",
        Some("This allows proper handling of HDTV-1080 video format even if broken encoder incorrectly sets height to 1088 lines. You should only disable this option if your video has a non-standard format requiring all 1088 lines."),
    );
    b.add_bool(
        "video-deco",
        true,
        "Window decorations",
        Some("VLC can avoid creating window caption, frames, etc... around the video, giving a \"minimal\" window."),
    );
    b.add_string(
        "video-title",
        None,
        "Video title",
        Some("Custom title for the video window (in case the video is not embedded in the interface)."),
    );
    b.add_integer(
        "align",
        0,
        "Video alignment",
        Some("Enforce the alignment of the video in its window. By default (0) it will be centered (0=center, 1=left, 2=right, 4=top, 8=bottom, you can also use combinations of these values, like 6=4+2 meaning top-right)."),
    );
    b.change_integer_list(ALIGN_VALUES, ALIGN_DESCRIPTIONS);
    b.add_float(
        "zoom",
        1.0,
        "Zoom video",
        Some("You can zoom the video by the specified factor."),
    );
    b.change_safe();
    b.add_integer("deinterlace", -1, "Deinterlace", None);
    b.change_integer_list(DEINTERLACE_VALUES, DEINTERLACE_TEXTS);
    b.change_safe();
    b.add_string(
        "deinterlace-mode",
        Some("auto"),
        "Deinterlace mode",
        Some("Deinterlace method to use for video processing."),
    );
    b.change_string_list(DEINTERLACE_MODES, DEINTERLACE_MODE_TEXTS);
    b.change_safe();
    b.add_string(
        "deinterlace-filter",
        Some("deinterlace"),
        "Deinterlace filter",
        Some("Deinterlace module to use."),
    );
    b.change_safe();

    b.set_subcategory(SUBCAT_VIDEO_VOUT);
    b.add_module(
        "vout",
        "vout display",
        Some("any"),
        "Video output module",
        Some("This is the the video output method used by VLC. The default behavior is to automatically select the best method available."),
    );
    b.change_short('V');

    b.set_subcategory(SUBCAT_VIDEO_VFILTER);
    b.add_module_list(
        "video-filter",
        "video filter",
        None,
        "Video filter module",
        Some("This adds post-processing filters to enhance the picture quality, for instance deinterlacing, or distort the video."),
    );
}

fn add_subpic_options(b: &mut CoreConfigBuilder) {
    b.set_subcategory(SUBCAT_VIDEO_SUBPIC);
    b.set_section("On Screen Display", None);
    b.add_category_hint(
        "Subpictures",
        Some(
            "These options allow you to modify the behavior of the subpictures subsystem. You can for example enable subpictures sources (logo, etc.). Enable these filters here and configure them in the \"subsources filters\" modules section. You can also set many miscellaneous subpictures options.",
        ),
    );
    b.add_bool(
        "spu",
        true,
        "Enable sub-pictures",
        Some("You can completely disable the sub-picture processing."),
    );
    b.change_safe();
    b.add_integer(
        "spu-fill",
        i64::from(VLC_SUBPICTURE_AREA_WINDOW),
        "Sub-pictures display area",
        Some("Area to use to position and scale sub-pictures."),
    );
    b.change_integer_list(SPU_FILL_MODE_VALUES, SPU_FILL_MODE_TEXTS);
    b.change_safe();
    b.add_bool(
        "osd",
        true,
        "On Screen Display",
        Some("VLC can display messages on the video. This is called OSD (On Screen Display)."),
    );
    b.add_module(
        "text-renderer",
        "text renderer",
        Some("any"),
        "Text rendering module",
        Some("VLC normally uses Freetype for rendering, but this allows you to use svg for instance."),
    );

    b.set_section("Subtitles", None);
    b.add_float(
        "sub-fps",
        0.0,
        "Subtitle Frames per Second",
        Some("Override the normal frames per second settings. "),
    );
    b.add_integer(
        "sub-delay",
        0,
        "Subtitle delay",
        Some("Apply a delay to all subtitles (in 1/10s, eg 100 means 10s)."),
    );
    b.add_loadfile(
        "sub-file",
        None,
        "Use subtitle file",
        Some("Load this subtitle file. To be used when autodetect cannot detect your subtitle file."),
    );
    b.change_safe();
    b.add_bool(
        "sub-autodetect-file",
        true,
        "Autodetect subtitle files",
        Some("Automatically detect a subtitle file, if no subtitle filename is specified (based on the filename of the movie)."),
    );
    b.add_integer(
        "sub-autodetect-fuzzy",
        3,
        "Subtitle autodetection fuzziness",
        Some(
            "This determines how fuzzy subtitle and movie filename matching will be. Options are:\n0 = no subtitles autodetected\n1 = any subtitle file\n2 = any subtitle file containing the movie name\n3 = subtitle file matching the movie name with additional chars\n4 = subtitle file matching the movie name exactly",
        ),
    );
    b.add_string(
        "sub-autodetect-path",
        Some(DEFAULT_SUB_PATH),
        "Subtitle autodetection paths",
        Some("Look for a subtitle file in those paths too, if your subtitle file was not found in the current directory."),
    );
    b.add_integer(
        "sub-margin",
        0,
        "Force subtitle position",
        Some("You can use this option to place the subtitles under the movie, instead of over the movie. Try several positions."),
    );
    b.add_integer_with_range(
        "sub-text-scale",
        100,
        10,
        500,
        "Subtitles text scaling factor",
        Some("Changes the subtitles size where possible"),
    );

    b.set_section("Overlays", None);
    b.add_module_list(
        "sub-source",
        "sub source",
        None,
        "Subpictures source module",
        Some("This adds so-called \"subpicture sources\". These filters overlay some images or text over the video (like a logo, arbitrary text, ...)."),
    );
    b.add_module_list(
        "sub-filter",
        "sub filter",
        None,
        "Subpictures filter module",
        Some("This adds so-called \"subpicture filters\". These filter subpictures created by subtitle decoders or other subpictures sources."),
    );

    b.set_section("Multiple Subtitles", None);
    b.add_integer(
        "secondary-sub-alignment",
        -1,
        "Position of secondary subtitles",
        Some("Place on video where to display secondary subtitles (default bottom center)."),
    );
    b.change_integer_list(SUB_ALIGN_VALUES, SUB_ALIGN_DESCRIPTIONS);
    b.add_integer(
        "secondary-sub-margin",
        100,
        "Force secondary subtitle position",
        Some("You can use this option to vertically adjust the position secondary subtitles are displayed."),
    );
}

fn add_input_options(b: &mut CoreConfigBuilder) {
    b.set_subcategory(SUBCAT_INPUT_GENERAL);
    b.add_category_hint(
        "Input",
        Some("These options allow you to modify the behavior of the input subsystem, such as the DVD or VCD device, the network interface settings or the subtitle channel."),
    );

    b.set_section("Track settings", None);
    b.add_integer(
        "program",
        0,
        "Program",
        Some("Choose the program to select by giving its Service ID. Only use this option if you want to read a multi-program stream (like DVB streams for example)."),
    );
    b.change_safe();
    b.add_string(
        "programs",
        Some(""),
        "Programs",
        Some("Choose the programs to select by giving a comma-separated list of Service IDs (SIDs). Only use this option if you want to read a multi-program stream (like DVB streams for example)."),
    );
    b.change_safe();
    b.add_integer(
        "video-track",
        -1,
        "Video track",
        Some("Stream number of the video track to use (from 0 to n)."),
    );
    b.change_safe();
    b.add_integer(
        "audio-track",
        -1,
        "Audio track",
        Some("Stream number of the audio track to use (from 0 to n)."),
    );
    b.change_safe();
    b.add_integer(
        "sub-track",
        -1,
        "Subtitle track",
        Some("Stream number of the subtitle track to use (from 0 to n)."),
    );
    b.change_safe();
    b.add_string(
        "audio-language",
        Some(""),
        "Audio language",
        Some("Language of the audio track you want to use (comma separated, two or three letter ISO-639 country code; you may use 'none' to avoid a fallback to another language)."),
    );
    b.change_safe();
    b.add_string(
        "sub-language",
        Some(""),
        "Subtitle language",
        Some("Language of the subtitle track you want to use (comma separated, two or three letter ISO-639 country code; you may use 'any' as a fallback)."),
    );
    b.change_safe();
    b.add_string(
        "menu-language",
        Some(""),
        "Menu language",
        Some("Language of the menus you want to use with DVD/BluRay (comma separated, two or three letter ISO-639 country code; you may use 'any' as a fallback)."),
    );
    b.change_safe();
    b.add_string(
        "video-track-id",
        None,
        "Video track ID",
        Some("Stream ID of the video track to use."),
    );
    b.change_safe();
    b.add_string(
        "audio-track-id",
        None,
        "Audio track ID",
        Some("Stream ID of the audio track to use."),
    );
    b.change_safe();
    b.add_string(
        "sub-track-id",
        None,
        "Subtitle track ID",
        Some("Stream ID of the subtitle track to use."),
    );
    b.change_safe();
    b.add_integer("captions", 608, "Preferred Closed Captions decoder", None);
    b.change_integer_list(CAPTIONS_VALUES, CAPTIONS_TEXTS);
    b.change_safe();
    b.add_integer(
        "preferred-resolution",
        -1,
        "Preferred video resolution",
        Some("When several video formats are available, select one whose resolution is closest to (but not higher than) this setting, in number of lines. Use this option if you don't have enough CPU power or network bandwidth to play higher resolutions."),
    );
    b.change_safe();
    b.change_integer_list(PREFRES_VALUES, PREFRES_TEXTS);
    b.add_bool(
        "low-delay",
        false,
        "Low delay mode",
        Some("Try to minimize delay along decoding chain. Might break with non compliant streams."),
    );
    b.change_safe();

    b.set_section("Playback control", None);
    b.add_integer(
        "input-repeat",
        0,
        "Input repetitions",
        Some("Number of time the same input will be repeated"),
    );
    b.change_integer_range(0, 65535);
    b.change_safe();
    b.add_float(
        "start-time",
        0.0,
        "Start time",
        Some("The stream will start at this position (in seconds)."),
    );
    b.change_safe();
    b.add_float(
        "stop-time",
        0.0,
        "Stop time",
        Some("The stream will stop at this position (in seconds)."),
    );
    b.change_safe();
    b.add_float(
        "run-time",
        0.0,
        "Run time",
        Some("The stream will run this duration (in seconds)."),
    );
    b.change_safe();
    b.add_bool(
        "input-fast-seek",
        false,
        "Fast seek",
        Some("Favor speed over precision while seeking"),
    );
    b.change_safe();
    b.add_float(
        "rate",
        1.0,
        "Playback speed",
        Some("This defines the playback speed (nominal speed is 1.0)."),
    );
    b.add_string(
        "input-list",
        None,
        "Input list",
        Some("You can give a comma-separated list of inputs that will be concatenated together after the normal one."),
    );
    b.add_string(
        "input-slave",
        None,
        "Input slave (experimental)",
        Some("This allows you to play from several inputs at the same time. This feature is experimental, not all formats are supported. Use a '#' separated list of inputs."),
    );
    b.add_string(
        "bookmarks",
        None,
        "Bookmarks list for a stream",
        Some("You can manually give a list of bookmarks for a stream in the form \"{name=bookmark-name,time=optional-time-offset,bytes=optional-byte-offset},{...}\""),
    );
    b.change_safe();
    b.add_bool("save-recentplay", true, "Save recently played items", None);
    b.add_integer(
        "restore-playback-pos",
        i64::from(VLC_PLAYER_RESTORE_PLAYBACK_POS_ASK),
        "Continue playback",
        Some("Should the playback resume where it was left off?"),
    );
    b.change_integer_list(RESTORE_PLAYBACK_VALUES, RESTORE_PLAYBACK_DESC);
    b.add_bool(
        "restore-playback-states",
        false,
        "Resume last playback states",
        Some("This will resume the last playback state, such as the selected tracks, rate, aspect-ratio, ..."),
    );

    b.set_section("Default devices", None);
    b.add_loadfile(
        "dvd",
        DEFAULT_DVD_DEVICE,
        "DVD device",
        Some("This is the default DVD device to use."),
    );
    b.add_loadfile(
        "vcd",
        DEFAULT_VCD_DEVICE,
        "VCD device",
        Some("This is the default VCD device to use."),
    );

    b.set_section("Network settings", None);
    b.add_integer(
        "mtu",
        MTU_DEFAULT,
        "MTU of the network interface",
        Some("This is the maximum application-layer packet size that can be transmitted over the network (in bytes)."),
    );
    b.add_integer(
        "ipv4-timeout",
        5 * 1000,
        "TCP connection timeout",
        Some("Default TCP connection timeout (in milliseconds)."),
    );
    b.change_integer_range(0, i64::from(i32::MAX));
    b.add_string(
        "http-host",
        None,
        "HTTP server address",
        Some("By default, the server will listen on any local IP address. Specify an IP address (e.g. ::1 or 127.0.0.1) or a host name (e.g. localhost) to restrict them to a specific network interface."),
    );
    b.add_integer(
        "http-port",
        8080,
        "HTTP server port",
        Some("The HTTP server will listen on this TCP port. The standard HTTP port number is 80. However allocation of port numbers below 1025 is usually restricted by the operating system."),
    );
    b.change_integer_range(1, 65535);
    b.add_integer(
        "https-port",
        8443,
        "HTTPS server port",
        Some("The HTTPS server will listen on this TCP port. The standard HTTPS port number is 443. However allocation of port numbers below 1025 is usually restricted by the operating system."),
    );
    b.change_integer_range(1, 65535);
    b.add_string(
        "rtsp-host",
        None,
        "RTSP server address",
        Some("This defines the address the RTSP server will listen on, along with the base path of the RTSP VOD media. Syntax is address/path. By default, the server will listen on any local IP address. Specify an IP address (e.g. ::1 or 127.0.0.1) or a host name (e.g. localhost) to restrict them to a specific network interface."),
    );
    b.add_integer(
        "rtsp-port",
        554,
        "RTSP server port",
        Some("The RTSP server will listen on this TCP port. The standard RTSP port number is 554. However allocation of port numbers below 1025 is usually restricted by the operating system."),
    );
    b.change_integer_range(1, 65535);
    b.add_loadfile(
        "http-cert",
        None,
        "HTTP/TLS server certificate",
        Some("This X.509 certificate file (PEM format) is used for server-side TLS. On OS X, the string is used as a label to search the certificate in the keychain."),
    );
    b.add_loadfile(
        "http-key",
        None,
        "HTTP/TLS server private key",
        Some("This private key file (PEM format) is used for server-side TLS."),
    );
    b.add_obsolete(ConfigItemType::String, "http-ca");
    b.add_obsolete(ConfigItemType::String, "http-crl");
    if cfg!(target_os = "windows") {
        b.add_string(
            "http-proxy",
            None,
            "HTTP proxy",
            Some("HTTP proxy to be used It must be of the form http://[user@]myproxy.mydomain:myport/ ; if empty, the http_proxy environment variable will be tried."),
        );
        b.add_password(
            "http-proxy-pwd",
            None,
            "HTTP proxy password",
            Some("If your HTTP proxy requires a password, set it here."),
        );
    } else {
        b.add_obsolete(ConfigItemType::String, "http-proxy");
        b.add_obsolete(ConfigItemType::String, "http-proxy-pwd");
    }
    b.add_obsolete(ConfigItemType::Bool, "http-use-IE-proxy");

    b.set_section("Metadata", None);
    for (opt, title, desc) in [
        ("meta-title", "Title metadata", "Allows you to specify a \"title\" metadata for an input."),
        ("meta-author", "Author metadata", "Allows you to specify an \"author\" metadata for an input."),
        ("meta-artist", "Artist metadata", "Allows you to specify an \"artist\" metadata for an input."),
        ("meta-genre", "Genre metadata", "Allows you to specify a \"genre\" metadata for an input."),
        ("meta-copyright", "Copyright metadata", "Allows you to specify a \"copyright\" metadata for an input."),
        ("meta-description", "Description metadata", "Allows you to specify a \"description\" metadata for an input."),
        ("meta-date", "Date metadata", "Allows you to specify a \"date\" metadata for an input."),
        ("meta-url", "URL metadata", "Allows you to specify a \"url\" metadata for an input."),
    ] {
        b.add_string(opt, None, title, Some(desc));
        b.change_safe();
    }

    b.set_section("Advanced", None);
    let pts_ms = ms_from_vlc_tick(DEFAULT_PTS_DELAY);
    b.add_integer_with_range(
        "file-caching",
        1000,
        0,
        60000,
        "File caching (ms)",
        Some("Caching value for local files, in milliseconds."),
    );
    b.change_safe();
    b.add_integer_with_range(
        "live-caching",
        pts_ms,
        0,
        60000,
        "Live capture caching (ms)",
        Some("Caching value for cameras and microphones, in milliseconds."),
    );
    b.change_safe();
    b.add_integer_with_range(
        "disc-caching",
        pts_ms,
        0,
        60000,
        "Disc caching (ms)",
        Some("Caching value for optical media, in milliseconds."),
    );
    b.change_safe();
    b.add_integer_with_range(
        "network-caching",
        1000,
        0,
        60000,
        "Network caching (ms)",
        Some("Caching value for network resources, in milliseconds."),
    );
    b.change_safe();
    b.add_integer(
        "cr-average",
        40,
        "Clock reference average counter",
        Some("When using the PVR input (or a very irregular source), you should set this to 10000."),
    );
    b.add_integer(
        "clock-synchro",
        -1,
        "Clock synchronisation",
        Some("It is possible to disable the input clock synchronisation for real-time sources. Use this if you experience jerky playback of network streams."),
    );
    b.change_integer_list(CLOCK_VALUES, CLOCK_DESCRIPTIONS);
    b.add_integer(
        "clock-jitter",
        5000,
        "Clock jitter",
        Some("This defines the maximum input delay jitter that the synchronization algorithms should try to compensate (in milliseconds)."),
    );
    b.change_safe();
    b.add_string(
        "clock-master",
        Some("auto"),
        "Clock master source",
        Some("Select the clock master source:\nauto: best clock source, input if the access can't be paced (when playing live content), or audio otherwise (most likely).\ninput: all tracks are driven by the input clock, via PCR updates from the demuxer. This restore the VLC 3.0 clock behavior where both audio and video tracks can be altered to catch up with the input.\naudio: if an audio track is playing, the audio output will drive the clock (Fallback to Monotonic if there is no audio tracks).\nmonotonic: all tracks are driven by the monotonic clock of the system."),
    );
    b.change_string_list(CLOCK_MASTER_VALUES, CLOCK_MASTER_DESCRIPTIONS);
    b.add_directory(
        "input-record-path",
        None,
        "Record directory",
        Some("Directory where the records will be stored"),
    );
    b.add_bool(
        "input-record-native",
        true,
        "Prefer native stream recording",
        Some("When possible, the input stream will be recorded instead of using the stream output module"),
    );
    b.add_directory(
        "input-timeshift-path",
        None,
        "Timeshift directory",
        Some("Directory used to store the timeshift temporary files."),
    );
    b.add_integer(
        "input-timeshift-granularity",
        -1,
        "Timeshift granularity",
        Some("This is the maximum size in bytes of the temporary files that will be used to store the timeshifted streams."),
    );
    b.add_string(
        "input-title-format",
        Some("$Z"),
        "Change title according to current media",
        Some("This option allows you to set the title according to what's being played<br>$a: Artist<br>$b: Album<br>$c: Copyright<br>$t: Title<br>$g: Genre<br>$n: Track num<br>$p: Now playing<br>$A: Date<br>$D: Duration<br>$Z: \"Now playing\" (Fall back on Title - Artist)"),
    );
}

fn add_decoder_sout_advanced_options(b: &mut CoreConfigBuilder) {
    // Decoder options
    b.add_category_hint(
        "Input access and codecs",
        Some("These options allow you to control the preferred modules used for accessing, demuxing and decoding (or encoding) inputs."),
    );
    b.add_obsolete(ConfigItemType::String, "access");
    b.set_subcategory(SUBCAT_INPUT_DEMUX);
    b.add_module(
        "demux",
        "demux",
        Some("any"),
        "Demux module",
        Some("Demultiplexers are used to separate the \"elementary\" streams (like audio and video streams). You can use it if the correct demuxer is not automatically detected. You should not set this as a global option unless you really know what you are doing."),
    );
    b.add_string(
        "demux-filter",
        None,
        "Demux filter module",
        Some("Demux filters are used to modify/control the stream that is being read."),
    );
    b.set_subcategory(SUBCAT_INPUT_VCODEC);
    b.add_string(
        "codec",
        Some("any"),
        "Preferred decoders list",
        Some("List of codecs that VLC will use in priority. For instance, 'dummy,a52' will try the dummy and a52 codecs before trying the other ones. Only advanced users should alter this option as it can break playback of all your streams."),
    );
    b.add_bool(
        "hw-dec",
        true,
        "Enable hardware decoders",
        Some("VLC will fallback automatically to software decoders in case of hardware decoder failure."),
    );
    b.add_obsolete(ConfigItemType::String, "encoder");
    b.add_module(
        "dec-dev",
        "decoder device",
        Some("any"),
        "Preferred decoder hardware device",
        Some("This allows hardware decoding when available."),
    );
    b.set_subcategory(SUBCAT_INPUT_STREAM_FILTER);
    b.add_module_list(
        "stream-filter",
        "stream_filter",
        None,
        "Stream filter module",
        Some("Stream filters are used to modify the stream that is being read."),
    );

    // Stream output options
    b.set_subcategory(SUBCAT_SOUT_GENERAL);
    b.add_category_hint(
        "Stream output",
        Some("These options allow you to set default global options for the stream output subsystem."),
    );
    b.add_string(
        "sout",
        None,
        "Default stream output chain",
        Some("You can enter here a default stream output chain. Refer to the documentation to learn how to build such chains. Warning: this chain will be enabled for all streams."),
    );
    b.add_bool(
        "sout-display",
        false,
        "Display while streaming",
        Some("Play locally the stream while streaming it."),
    );
    b.add_bool(
        "sout-keep",
        false,
        "Keep stream output open",
        Some("This allows you to keep an unique stream output instance across multiple play queue items."),
    );
    b.add_bool(
        "sout-all",
        true,
        "Enable streaming of all ES",
        Some("Stream all elementary streams (video, audio and subtitles)"),
    );
    b.add_bool(
        "sout-audio",
        true,
        "Enable audio stream output",
        Some("Choose whether the audio stream should be redirected to the stream output facility when this last one is enabled."),
    );
    b.add_bool(
        "sout-video",
        true,
        "Enable video stream output",
        Some("Choose whether the video stream should be redirected to the stream output facility when this last one is enabled."),
    );
    b.add_bool(
        "sout-spu",
        true,
        "Enable SPU stream output",
        Some("Choose whether the SPU streams should be redirected to the stream output facility when this last one is enabled."),
    );
    b.add_integer(
        "sout-mux-caching",
        1500,
        "Stream output muxer caching (ms)",
        Some("This allow you to configure the initial caching amount for stream output muxer. This value should be set in milliseconds."),
    );
    b.set_section("VLM", None);
    b.add_loadfile(
        "vlm-conf",
        None,
        "VLM configuration file",
        Some("Read a VLM configuration file as soon as VLM is started."),
    );

    b.set_subcategory(SUBCAT_SOUT_STREAM);
    b.add_integer(
        "sap-interval",
        5,
        "SAP announcement interval",
        Some("When the SAP flow control is disabled, this lets you set the fixed interval between SAP announcements."),
    );
    b.add_obsolete(ConfigItemType::String, "mux");

    b.set_subcategory(SUBCAT_SOUT_ACO);
    b.add_obsolete(ConfigItemType::String, "access_output");
    b.add_integer(
        "ttl",
        -1,
        "Hop limit (TTL)",
        Some("This is the hop limit (also known as \"Time-To-Live\" or TTL) of the multicast packets sent by the stream output (-1 = use operating system built-in default)."),
    );
    b.add_string(
        "miface",
        None,
        "Multicast output interface",
        Some("Default multicast interface. This overrides the routing table."),
    );
    b.add_integer(
        "dscp",
        0,
        "DiffServ Code Point",
        Some("Differentiated Services Code Point for outgoing UDP streams (or IPv4 Type Of Service, or IPv6 Traffic Class). This is used for network Quality of Service."),
    );

    b.set_subcategory(SUBCAT_SOUT_PACKETIZER);
    b.add_module(
        "packetizer",
        "packetizer",
        Some("any"),
        "Preferred packetizer list",
        Some("This allows you to select the order in which VLC will choose its packetizers."),
    );

    // Advanced options
    b.set_subcategory(SUBCAT_ADVANCED_MISC);
    b.add_category_hint("Advanced", None);
    b.set_section("Special modules", None);
    b.add_obsolete(ConfigItemType::String, "vod-server");
    b.add_module(
        "tracer",
        "tracer",
        Some("none"),
        "Tracer module",
        Some("This allow to select which tracer module you want to use."),
    );
    b.set_section("Plugins", None);
    b.add_bool(
        "plugins-cache",
        true,
        "Use a plugins cache",
        Some("Use a plugins cache which will greatly improve the startup time of VLC."),
    );
    b.change_volatile();
    b.add_bool(
        "plugins-scan",
        true,
        "Scan for new plugins",
        Some("Scan plugin directories for new plugins at startup. This increases the startup time of VLC."),
    );
    b.change_volatile();
    b.add_string(
        "keystore",
        None,
        "Preferred keystore list",
        Some("List of keystores that VLC will use in priority."),
    );

    b.set_section("Performance options", None);
    if !cfg!(target_os = "windows") {
        b.add_obsolete(ConfigItemType::Bool, "rt-priority");
        b.add_obsolete(ConfigItemType::Integer, "rt-offset");
    }
    if cfg!(target_os = "linux") {
        b.add_obsolete(ConfigItemType::Bool, "inhibit");
    }
    if cfg!(target_os = "windows") {
        b.add_bool(
            "high-priority",
            false,
            "Increase the priority of the process",
            Some("Increasing the priority of the process will very likely improve your playing experience as it allows VLC not to be disturbed by other applications that could otherwise take too much processor time. However be advised that in certain circumstances (bugs) VLC could take all the processor time and render the whole system unresponsive which might require a reboot of your machine."),
        );
        b.add_string("clock-source", Some("perf"), "Clock source", None);
        b.change_string_list(CLOCK_SOURCES, CLOCK_SOURCES_TEXT);
    }
}

fn add_playlist_and_interface_options(b: &mut CoreConfigBuilder) {
    b.set_subcategory(SUBCAT_PLAYLIST_GENERAL);
    b.add_category_hint(
        "Play Queue",
        Some("These options define the behavior of the play queue. Some of them can be overridden in the play queue dialog box."),
    );
    b.add_bool(
        "random",
        false,
        "Play files randomly forever",
        Some("VLC will randomly play files in the play queue until interrupted."),
    );
    b.change_short('Z');
    b.change_safe();
    b.add_bool(
        "loop",
        false,
        "Repeat all",
        Some("VLC will keep playing the play queue indefinitely."),
    );
    b.change_short('L');
    b.change_safe();
    b.add_bool(
        "repeat",
        false,
        "Repeat current item",
        Some("VLC will keep playing the current play queue item."),
    );
    b.change_short('R');
    b.change_safe();
    b.add_bool(
        "play-and-exit",
        false,
        "Play and exit",
        Some("Exit if there are no more items in the play queue."),
    );
    b.add_bool(
        "play-and-stop",
        false,
        "Play and stop",
        Some("Stop playback after each item in the play queue."),
    );
    b.change_safe();
    b.add_bool(
        "play-and-pause",
        false,
        "Play and pause",
        Some("Pause each item in the play queue on the last frame."),
    );
    b.change_safe();
    b.add_bool(
        "start-paused",
        false,
        "Start paused",
        Some("Pause each item in the play queue on the first frame."),
    );
    b.add_bool(
        "playlist-autostart",
        true,
        "Auto start",
        Some("Automatically start playing the play queue content once it's loaded."),
    );
    b.add_bool(
        "playlist-cork",
        true,
        "Pause on audio communication",
        Some("If pending audio communication is detected, playback will be paused automatically."),
    );
    if cfg!(any(target_os = "windows", target_os = "linux")) {
        b.add_bool(
            "one-instance",
            false,
            "Allow only one running instance",
            Some("Allowing only one running instance of VLC can sometimes be useful, for example if you associated VLC with some media types and you don't want a new instance of VLC to be opened each time you open a file in your file manager. This option will allow you to play the file with the already running instance or enqueue it."),
        );
        b.add_bool(
            "started-from-file",
            false,
            "VLC is started from file association",
            Some("Tell VLC that it is being launched due to a file association in the OS"),
        );
        b.change_volatile();
        b.add_bool(
            "one-instance-when-started-from-file",
            true,
            "Use only one instance when started from file manager",
            None,
        );
        b.add_bool(
            "playlist-enqueue",
            false,
            "Enqueue items into play queue in one instance mode",
            Some("When using the one instance only option, enqueue items to play queue and keep playing current item."),
        );
    }
    if cfg!(target_os = "linux") {
        b.add_bool(
            "dbus",
            false,
            "Expose media player via D-Bus",
            Some("Allow other applications to control VLC using the D-Bus MPRIS protocol."),
        );
        b.change_volatile();
    }
    b.add_bool(
        "media-library",
        false,
        "Use media library",
        Some("The media library is automatically saved and reloaded each time you start VLC."),
    );
    b.change_volatile();
    b.add_bool(
        "playlist-tree",
        false,
        "Display play queue tree",
        Some("The play queue can use a tree to categorize some items, like the contents of a directory."),
    );
    b.add_string(
        "open",
        Some(""),
        "Default stream",
        Some("This stream will always be opened at VLC startup."),
    );
    b.add_bool(
        "auto-preparse",
        true,
        "Automatically preparse items",
        Some("Automatically preparse items added to the play queue (to retrieve some metadata)."),
    );
    b.add_integer(
        "preparse-timeout",
        5000,
        "Preparsing timeout",
        Some("Maximum time allowed to preparse an item, in milliseconds"),
    );
    b.add_integer(
        "preparse-threads",
        1,
        "Preparsing threads",
        Some("Maximum number of threads used to preparse items"),
    );
    b.add_integer(
        "fetch-art-threads",
        1,
        "Fetch-art threads",
        Some("Maximum number of threads used to fetch art"),
    );
    b.add_bool(
        "metadata-network-access",
        false,
        "Allow metadata network access",
        None,
    );
    b.add_string(
        "recursive",
        Some("collapse"),
        "Subdirectory behavior",
        Some("Select whether subdirectories must be expanded.\nnone: subdirectories do not appear in the play queue.\ncollapse: subdirectories appear but are expanded on first play.\nexpand: all subdirectories are expanded.\n"),
    );
    b.change_string_list(RECURSIVE_LIST, RECURSIVE_LIST_TEXT);
    b.add_string(
        "ignore-filetypes",
        Some("m3u,db,nfo,ini,jpg,jpeg,ljpg,gif,png,pgm,pgmyuv,pbm,pam,tga,bmp,pnm,xpm,xcf,pcx,tif,tiff,lbm,sfv,txt,sub,idx,srt,cue,ssa"),
        "Ignored extensions",
        Some("Files with these extensions will not be added to play queue when opening a directory.\nThis is useful if you add directories that contain playlist files for instance. Use a comma-separated list of extensions."),
    );
    b.add_bool(
        "show-hiddenfiles",
        false,
        "Show hidden files",
        Some("Ignore files starting with '.'"),
    );
    b.add_bool(
        "extractor-flatten",
        false,
        "Flatten files listed by extractors (archive)",
        None,
    );
    b.change_volatile();

    b.set_subcategory(SUBCAT_PLAYLIST_SD);
    b.add_string(
        "services-discovery",
        Some(""),
        "Services discovery modules",
        Some("Specifies the services discovery modules to preload, separated by colons. Typical value is \"sap\"."),
    );
    b.change_short('S');

    b.set_subcategory(SUBCAT_HIDDEN);
    b.set_section("Bookmarks", None);
    for (opt, label) in [
        ("bookmark1", "Play queue bookmark 1"),
        ("bookmark2", "Play queue bookmark 2"),
        ("bookmark3", "Play queue bookmark 3"),
        ("bookmark4", "Play queue bookmark 4"),
        ("bookmark5", "Play queue bookmark 5"),
        ("bookmark6", "Play queue bookmark 6"),
        ("bookmark7", "Play queue bookmark 7"),
        ("bookmark8", "Play queue bookmark 8"),
        ("bookmark9", "Play queue bookmark 9"),
        ("bookmark10", "Play queue bookmark 10"),
    ] {
        b.add_string(
            opt,
            None,
            label,
            Some("This allows you to define play queue bookmarks."),
        );
    }

    // Interface options
    b.set_subcategory(SUBCAT_INTERFACE_GENERAL);
    b.add_category_hint(
        "Interface",
        Some("These options allow you to configure the interfaces used by VLC. You can select the main interface, additional interface modules, and define various related options."),
    );
    b.add_integer(
        "verbose",
        0,
        "Verbosity (0,1,2)",
        Some("This is the verbosity level (0=only errors and standard messages, 1=warnings, 2=debug)."),
    );
    b.change_short('v');
    b.change_volatile();
    if !cfg!(target_os = "windows") {
        b.add_obsolete(ConfigItemType::Bool, "daemon");
        b.change_short('d');
        b.add_obsolete(ConfigItemType::String, "pidfile");
    }
    b.add_bool(
        "color",
        true,
        "Color messages",
        Some("This enables colorization of the messages sent to the console. Your terminal needs Linux color support for this to work."),
    );
    b.add_obsolete(ConfigItemType::Bool, "advanced");
    b.add_bool(
        "interact",
        true,
        "Interface interaction",
        Some("When this is enabled, the interface will show a dialog box each time some user input is required."),
    );
    b.add_bool(
        "stats",
        true,
        "Locally collect statistics",
        Some("Collect miscellaneous local statistics about the playing media."),
    );
    b.add_integer(
        "stats-min-report-interval",
        250,
        "Statistics collection frequency",
        Some("Collection frequency of the statistics in ms."),
    );
    b.change_integer_range(0, i64::from(i32::MAX));

    b.set_subcategory(SUBCAT_INTERFACE_MAIN);
    b.add_module_cat(
        "intf",
        SUBCAT_INTERFACE_MAIN,
        None,
        "Interface module",
        Some("This is the main interface used by VLC. The default behavior is to automatically select the best module available."),
    );
    b.change_short('I');
    b.add_module_list_cat(
        "extraintf",
        SUBCAT_INTERFACE_MAIN,
        None,
        "Extra interface modules",
        Some("You can select \"additional interfaces\" for VLC. They will be launched in the background in addition to the default interface. Use a colon separated list of interface modules. (common values are \"rc\" (remote control), \"http\", \"gestures\" ...)"),
    );

    b.set_subcategory(SUBCAT_INTERFACE_CONTROL);
    b.add_module_list_cat(
        "control",
        SUBCAT_INTERFACE_CONTROL,
        None,
        "Control interfaces",
        Some("You can select control interfaces for VLC."),
    );
}

fn add_hotkey_and_misc_options(b: &mut CoreConfigBuilder) {
    let k = platform_hotkey_defaults();

    b.set_subcategory(SUBCAT_INTERFACE_HOTKEYS);
    b.add_category_hint(
        "Hot keys",
        Some("These settings are the global VLC key bindings, known as \"hotkeys\"."),
    );
    b.add_integer(
        "hotkeys-y-wheel-mode",
        0,
        "Mouse wheel vertical axis control",
        Some("The mouse wheel vertical (up/down) axis can control volume, position or be ignored."),
    );
    b.change_integer_list(MOUSE_WHEEL_VALUES, MOUSE_WHEEL_TEXTS);
    b.add_integer(
        "hotkeys-x-wheel-mode",
        2,
        "Mouse wheel horizontal axis control",
        Some("The mouse wheel horizontal (left/right) axis can control volume, position or be ignored."),
    );
    b.change_integer_list(MOUSE_WHEEL_VALUES, MOUSE_WHEEL_TEXTS);
    b.add_obsolete(ConfigItemType::Integer, "hotkeys-mousewheel-mode");

    let key_specs: [(&'static str, &'static str, Option<&'static str>, &'static str, &'static str); 90] = [
        ("global-key-toggle-fullscreen", "key-toggle-fullscreen", Some(k.toggle_fullscreen), "Fullscreen", "Select the hotkey to use to swap fullscreen state."),
        ("global-key-leave-fullscreen", "key-leave-fullscreen", Some(k.leave_fullscreen), "Exit fullscreen", "Select the hotkey to use to exit fullscreen state."),
        ("global-key-play-pause", "key-play-pause", Some(k.play_pause), "Play/Pause", "Select the hotkey to use to swap paused state."),
        ("global-key-pause", "key-pause", k.simple_pause, "Pause only", "Select the hotkey to use to pause."),
        ("global-key-play", "key-play", k.play, "Play only", "Select the hotkey to use to play."),
        ("global-key-faster", "key-faster", Some(k.faster), "Faster", "Select the hotkey to use for fast forward playback."),
        ("global-key-slower", "key-slower", Some(k.slower), "Slower", "Select the hotkey to use for slow motion playback."),
        ("global-key-rate-normal", "key-rate-normal", k.rate_normal, "Normal rate", "Select the hotkey to set the playback rate back to normal."),
        ("global-key-rate-faster-fine", "key-rate-faster-fine", k.rate_faster_fine, "Faster (fine)", "Select the hotkey to use for fast forward playback."),
        ("global-key-rate-slower-fine", "key-rate-slower-fine", k.rate_slower_fine, "Slower (fine)", "Select the hotkey to use for slow motion playback."),
        ("global-key-next", "key-next", Some(k.next), "Next", "Select the hotkey to use to skip to the next item in the play queue."),
        ("global-key-prev", "key-prev", Some(k.prev), "Previous", "Select the hotkey to use to skip to the previous item in the play queue."),
        ("global-key-projection-toggle", "key-projection-toggle", k.projection_toggle, "", ""),
        ("global-key-stop", "key-stop", Some(k.stop), "Stop", "Select the hotkey to stop playback."),
        ("global-key-position", "key-position", Some(k.position), "Position", "Select the hotkey to display the position."),
        ("global-key-jump-extrashort", "key-jump-extrashort", Some(k.jump_m_extrashort), "Very short backwards jump", "Select the hotkey to make a very short backwards jump."),
        ("global-key-jump+extrashort", "key-jump+extrashort", Some(k.jump_p_extrashort), "Very short forward jump", "Select the hotkey to make a very short forward jump."),
        ("global-key-jump-short", "key-jump-short", Some(k.jump_m_short), "Short backwards jump", "Select the hotkey to make a short backwards jump."),
        ("global-key-jump+short", "key-jump+short", Some(k.jump_p_short), "Short forward jump", "Select the hotkey to make a short forward jump."),
        ("global-key-jump-medium", "key-jump-medium", Some(k.jump_m_medium), "Medium backwards jump", "Select the hotkey to make a medium backwards jump."),
        ("global-key-jump+medium", "key-jump+medium", Some(k.jump_p_medium), "Medium forward jump", "Select the hotkey to make a medium forward jump."),
        ("global-key-jump-long", "key-jump-long", Some(k.jump_m_long), "Long backwards jump", "Select the hotkey to make a long backwards jump."),
        ("global-key-jump+long", "key-jump+long", Some(k.jump_p_long), "Long forward jump", "Select the hotkey to make a long forward jump."),
        ("global-key-frame-next", "key-frame-next", Some(k.frame_next), "Next frame", "Select the hotkey to go to the next video frame."),
        ("global-key-frame-previous", "key-frame-previous", Some(k.frame_previous), "Previous frame", "Select the hotkey to go to the previous video frame."),
        ("global-key-nav-activate", "key-nav-activate", Some(k.nav_activate), "Activate", "Select the key to activate selected item in DVD menus."),
        ("global-key-nav-up", "key-nav-up", Some(k.nav_up), "Navigate up", "Select the key to move the selector up in DVD menus / Move viewpoint to up (pitch)."),
        ("global-key-nav-down", "key-nav-down", Some(k.nav_down), "Navigate down", "Select the key to move the selector down in DVD menus / Move viewpoint to down (pitch)."),
        ("global-key-nav-left", "key-nav-left", Some(k.nav_left), "Navigate left", "Select the key to move the selector left in DVD menus / Move viewpoint to left (yaw)."),
        ("global-key-nav-right", "key-nav-right", Some(k.nav_right), "Navigate right", "Select the key to move the selector right in DVD menus / Move viewpoint to right (yaw)."),
        ("global-key-disc-menu", "key-disc-menu", Some(k.disc_menu), "Go to the DVD menu", "Select the key to take you to the DVD menu"),
        ("global-key-title-prev", "key-title-prev", Some(k.title_prev), "Select previous DVD title", "Select the key to choose the previous title from the DVD"),
        ("global-key-title-next", "key-title-next", Some(k.title_next), "Select next DVD title", "Select the key to choose the next title from the DVD"),
        ("global-key-chapter-prev", "key-chapter-prev", Some(k.chapter_prev), "Select prev DVD chapter", "Select the key to choose the previous chapter from the DVD"),
        ("global-key-chapter-next", "key-chapter-next", Some(k.chapter_next), "Select next DVD chapter", "Select the key to choose the next chapter from the DVD"),
        ("global-key-quit", "key-quit", Some(k.quit), "Quit", "Select the hotkey to quit the application."),
        ("global-key-vol-up", "key-vol-up", Some(k.vol_up), "Volume up", "Select the key to increase audio volume."),
        ("global-key-vol-down", "key-vol-down", Some(k.vol_down), "Volume down", "Select the key to decrease audio volume."),
        ("global-key-vol-mute", "key-vol-mute", Some(k.vol_mute), "Mute", "Select the key to mute audio."),
        ("global-key-subdelay-up", "key-subdelay-up", Some(k.subdelay_up), "Subtitle delay up", "Select the key to increase the subtitle delay."),
        ("global-key-subdelay-down", "key-subdelay-down", Some(k.subdelay_down), "Subtitle delay down", "Select the key to decrease the subtitle delay."),
        ("global-key-subsync-markaudio", "key-subsync-markaudio", Some(k.subsync_markaudio), "Subtitle sync / bookmark audio timestamp", "Select the key to bookmark audio timestamp when syncing subtitles."),
        ("global-key-subsync-marksub", "key-subsync-marksub", Some(k.subsync_marksub), "Subtitle sync / bookmark subtitle timestamp", "Select the key to bookmark subtitle timestamp when syncing subtitles."),
        ("global-key-subsync-apply", "key-subsync-apply", Some(k.subsync_apply), "Subtitle sync / synchronize audio & subtitle timestamps", "Select the key to synchronize bookmarked audio & subtitle timestamps."),
        ("global-key-subsync-reset", "key-subsync-reset", Some(k.subsync_reset), "Subtitle sync / reset audio & subtitle synchronization", "Select the key to reset synchronization of audio & subtitle timestamps."),
        ("global-key-subpos-up", "key-subpos-up", k.subpos_up, "Subtitle position up", "Select the key to move subtitles higher."),
        ("global-key-subpos-down", "key-subpos-down", k.subpos_down, "Subtitle position down", "Select the key to move subtitles lower."),
        ("global-key-audiodelay-up", "key-audiodelay-up", Some(k.audiodelay_up), "Audio delay up", "Select the key to increase the audio delay."),
        ("global-key-audiodelay-down", "key-audiodelay-down", Some(k.audiodelay_down), "Audio delay down", "Select the key to decrease the audio delay."),
        ("global-key-audio-track", "key-audio-track", Some(k.audio_track), "Cycle audio track", "Cycle through the available audio tracks(languages)."),
        ("global-key-audiodevice-cycle", "key-audiodevice-cycle", Some(k.audiodevice_cycle), "Cycle through audio devices", "Cycle through available audio devices"),
        ("global-key-subtitle-revtrack", "key-subtitle-revtrack", Some(k.subtitle_revtrack), "Cycle subtitle track in reverse order", "Cycle through the available subtitle tracks in reverse order."),
        ("global-key-subtitle-track", "key-subtitle-track", Some(k.subtitle_track), "Cycle subtitle track", "Cycle through the available subtitle tracks."),
        ("global-key-subtitle-toggle", "key-subtitle-toggle", Some(k.subtitle_toggle), "Toggle subtitles", "Toggle subtitle track visibility."),
        ("global-key-subtitle-control-secondary", "key-subtitle-control-secondary", Some(k.subtitle_control_s), "Toggle secondary subtitle control", "Use original subtitle controls to manage secondary subtitles."),
        ("global-key-program-sid-next", "key-program-sid-next", Some(k.program_sid_next), "Cycle next program Service ID", "Cycle through the available next program Service IDs (SIDs)."),
        ("global-key-program-sid-prev", "key-program-sid-prev", Some(k.program_sid_prev), "Cycle previous program Service ID", "Cycle through the available previous program Service IDs (SIDs)."),
        ("global-key-aspect-ratio", "key-aspect-ratio", Some(k.aspect_ratio), "Cycle source aspect ratio", "Cycle through a predefined list of source aspect ratios."),
        ("global-key-crop", "key-crop", Some(k.crop), "Cycle video crop", "Cycle through a predefined list of crop formats."),
        ("global-key-toggle-autoscale", "key-toggle-autoscale", Some(k.toggle_autoscale), "Toggle autoscaling", "Activate or deactivate autoscaling."),
        ("global-key-incr-scalefactor", "key-incr-scalefactor", Some(k.scale_up), "Increase scale factor", "Increase scale factor"),
        ("global-key-decr-scalefactor", "key-decr-scalefactor", Some(k.scale_down), "Decrease scale factor", "Decrease scale factor"),
        ("global-key-deinterlace", "key-deinterlace", Some(k.deinterlace), "Toggle deinterlacing", "Activate or deactivate deinterlacing."),
        ("global-key-deinterlace-mode", "key-deinterlace-mode", Some(k.deinterlace_mode), "Cycle deinterlace modes", "Cycle through available deinterlace modes."),
        ("global-key-intf-show", "key-intf-show", Some(k.intf_toggle_fsc), "Show controller in fullscreen", "Select the hotkey to use to toggle visibility of controls in fullscreen mode."),
        ("global-key-intf-boss", "key-intf-boss", k.intf_boss, "Boss key", "Hide the interface and pause playback."),
        ("global-key-intf-popup-menu", "key-intf-popup-menu", Some(k.intf_popup_menu), "Context menu", "Show the contextual popup menu."),
        ("global-key-snapshot", "key-snapshot", Some(k.snapshot), "Take video snapshot", "Takes a video snapshot and writes it to disk."),
        ("global-key-record", "key-record", Some(k.record), "Record", "Record access filter start/stop."),
        ("global-key-zoom", "key-zoom", Some(k.zoom), "Zoom", "Zoom"),
        ("global-key-unzoom", "key-unzoom", Some(k.unzoom), "Un-Zoom", "Un-Zoom"),
        ("global-key-wallpaper", "key-wallpaper", k.wallpaper, "Toggle wallpaper mode in video output", "Toggle wallpaper mode in video output."),
        ("global-key-crop-top", "key-crop-top", Some(k.crop_top), "Crop one pixel from the top of the video", "Crop one pixel from the top of the video"),
        ("global-key-uncrop-top", "key-uncrop-top", Some(k.uncrop_top), "Uncrop one pixel from the top of the video", "Uncrop one pixel from the top of the video"),
        ("global-key-crop-left", "key-crop-left", Some(k.crop_left), "Crop one pixel from the left of the video", "Crop one pixel from the left of the video"),
        ("global-key-uncrop-left", "key-uncrop-left", Some(k.uncrop_left), "Uncrop one pixel from the left of the video", "Uncrop one pixel from the left of the video"),
        ("global-key-crop-bottom", "key-crop-bottom", Some(k.crop_bottom), "Crop one pixel from the bottom of the video", "Crop one pixel from the bottom of the video"),
        ("global-key-uncrop-bottom", "key-uncrop-bottom", Some(k.uncrop_bottom), "Uncrop one pixel from the bottom of the video", "Uncrop one pixel from the bottom of the video"),
        ("global-key-crop-right", "key-crop-right", Some(k.crop_right), "Crop one pixel from the right of the video", "Crop one pixel from the right of the video"),
        ("global-key-uncrop-right", "key-uncrop-right", Some(k.uncrop_right), "Uncrop one pixel from the right of the video", "Uncrop one pixel from the right of the video"),
        ("global-key-random", "key-random", Some(k.random), "Random", "Toggle random play queue playback"),
        ("global-key-loop", "key-loop", Some(k.loop_key), "Normal/Loop/Repeat", "Toggle Normal/Loop/Repeat play queue modes"),
        ("global-key-viewpoint-fov-in", "key-viewpoint-fov-in", Some(k.viewpoint_fov_in), "Shrink the viewpoint field of view (360°)", "Select the hotkey to use to shrink the viewpoint (360°) field of view."),
        ("global-key-viewpoint-fov-out", "key-viewpoint-fov-out", Some(k.viewpoint_fov_out), "Expand the viewpoint field of view (360°)", "Select the hotkey to use to expand the viewpoint (360°) field of view."),
        ("global-key-viewpoint-roll-clock", "key-viewpoint-roll-clock", None, "Roll the viewpoint clockwise (360°)", "Select the hotkey to use for viewpoint (360°) clockwise roll."),
        ("global-key-viewpoint-roll-anticlock", "key-viewpoint-roll-anticlock", None, "Roll the viewpoint anti-clockwise (360°)", "Select the hotkey to use for viewpoint (360°) anti-clockwise roll."),
        ("global-key-zoom-quarter", "key-zoom-quarter", k.zoom_quarter, "1:4 Quarter", "Select the hotkey to use to zoom to the corresponding level."),
        ("global-key-zoom-half", "key-zoom-half", Some(k.zoom_half), "1:2 Half", "Select the hotkey to use to zoom to the corresponding level."),
        ("global-key-zoom-original", "key-zoom-original", Some(k.zoom_original), "1:1 Original", "Select the hotkey to use to zoom to the corresponding level."),
        ("global-key-zoom-double", "key-zoom-double", Some(k.zoom_double), "2:1 Double", "Select the hotkey to use to zoom to the corresponding level."),
    ];

    for (gname, name, val, text, longtext) in key_specs {
        b.add_key(gname, name, val, text, Some(longtext));
    }

    b.add_key(
        "global-key-clear-playlist",
        "key-clear-playlist",
        k.play_clear,
        "Clear the play queue",
        Some("Select the key to clear the current play queue."),
    );
    b.add_key(
        "global-key-subtitle-text-scale-normal",
        "key-subtitle-text-scale-normal",
        Some(k.subtext_scale),
        "Reset subtitles text scale",
        Some("Select the key to change subtitles text scaling"),
    );
    b.add_key(
        "global-key-subtitle-text-scale-up",
        "key-subtitle-text-scale-up",
        Some(k.subtext_scaleup),
        "Scale up subtitles text",
        Some("Select the key to change subtitles text scaling"),
    );
    b.add_key(
        "global-key-subtitle-text-scale-down",
        "key-subtitle-text-scale-down",
        Some(k.subtext_scaledown),
        "Scale down subtitles text",
        Some("Select the key to change subtitles text scaling"),
    );

    b.set_section("Jump sizes", None);
    b.add_integer(
        "extrashort-jump-size",
        3,
        "Very short jump length",
        Some("Very short jump length, in seconds."),
    );
    b.add_integer(
        "short-jump-size",
        10,
        "Short jump length",
        Some("Short jump length, in seconds."),
    );
    b.add_integer(
        "medium-jump-size",
        60,
        "Medium jump length",
        Some("Medium jump length, in seconds."),
    );
    b.add_integer(
        "long-jump-size",
        300,
        "Long jump length",
        Some("Long jump length, in seconds."),
    );

    b.set_section("Bookmarks", None);
    let set_bookmark_specs: [(&'static str, &'static str, Option<&'static str>, &'static str); 10] = [
        ("global-key-set-bookmark1", "key-set-bookmark1", Some(k.set_bookmark[0]), "Set play queue bookmark 1"),
        ("global-key-set-bookmark2", "key-set-bookmark2", Some(k.set_bookmark[1]), "Set play queue bookmark 2"),
        ("global-key-set-bookmark3", "key-set-bookmark3", Some(k.set_bookmark[2]), "Set play queue bookmark 3"),
        ("global-key-set-bookmark4", "key-set-bookmark4", Some(k.set_bookmark[3]), "Set play queue bookmark 4"),
        ("global-key-set-bookmark5", "key-set-bookmark5", Some(k.set_bookmark[4]), "Set play queue bookmark 5"),
        ("global-key-set-bookmark6", "key-set-bookmark6", Some(k.set_bookmark[5]), "Set play queue bookmark 6"),
        ("global-key-set-bookmark7", "key-set-bookmark7", Some(k.set_bookmark[6]), "Set play queue bookmark 7"),
        ("global-key-set-bookmark8", "key-set-bookmark8", Some(k.set_bookmark[7]), "Set play queue bookmark 8"),
        ("global-key-set-bookmark9", "key-set-bookmark9", k.set_bookmark_opt[0], "Set play queue bookmark 9"),
        ("global-key-set-bookmark10", "key-set-bookmark10", k.set_bookmark_opt[1], "Set play queue bookmark 10"),
    ];
    for (gname, name, val, text) in set_bookmark_specs {
        b.add_key(
            gname,
            name,
            val,
            text,
            Some("Select the key to set this play queue bookmark."),
        );
    }

    let play_bookmark_specs: [(&'static str, &'static str, Option<&'static str>, &'static str); 10] = [
        ("global-key-play-bookmark1", "key-play-bookmark1", Some(k.play_bookmark[0]), "Play play queue bookmark 1"),
        ("global-key-play-bookmark2", "key-play-bookmark2", Some(k.play_bookmark[1]), "Play play queue bookmark 2"),
        ("global-key-play-bookmark3", "key-play-bookmark3", Some(k.play_bookmark[2]), "Play play queue bookmark 3"),
        ("global-key-play-bookmark4", "key-play-bookmark4", Some(k.play_bookmark[3]), "Play play queue bookmark 4"),
        ("global-key-play-bookmark5", "key-play-bookmark5", Some(k.play_bookmark[4]), "Play play queue bookmark 5"),
        ("global-key-play-bookmark6", "key-play-bookmark6", Some(k.play_bookmark[5]), "Play play queue bookmark 6"),
        ("global-key-play-bookmark7", "key-play-bookmark7", Some(k.play_bookmark[6]), "Play play queue bookmark 7"),
        ("global-key-play-bookmark8", "key-play-bookmark8", Some(k.play_bookmark[7]), "Play play queue bookmark 8"),
        ("global-key-play-bookmark9", "key-play-bookmark9", k.play_bookmark_opt[0], "Play play queue bookmark 9"),
        ("global-key-play-bookmark10", "key-play-bookmark10", k.play_bookmark_opt[1], "Play play queue bookmark 10"),
    ];
    for (gname, name, val, text) in play_bookmark_specs {
        b.add_key(
            gname,
            name,
            val,
            text,
            Some("Select the key to play this bookmark."),
        );
    }

    // Miscellaneous
    b.set_subcategory(SUBCAT_HIDDEN);
    b.add_category_hint("Miscellaneous", None);

    b.add_bool(
        "help",
        false,
        "print help for VLC (can be combined with --help-verbose)",
        Some(""),
    );
    b.change_short('h');
    b.change_volatile();
    b.add_bool(
        "longhelp",
        false,
        "print help for VLC and all its modules (can be combined with --help-verbose)",
        Some(""),
    );
    b.change_volatile();
    b.add_bool(
        "full-help",
        false,
        "print complete help (same as --longhelp --help-verbose)",
        Some(""),
    );
    b.change_short('H');
    b.change_volatile();
    b.add_bool(
        "help-verbose",
        false,
        "ask for extra verbosity when displaying help",
        Some(""),
    );
    b.change_volatile();
    b.add_bool(
        "list",
        false,
        "print a list of available modules",
        Some(""),
    );
    b.change_short('l');
    b.change_volatile();
    b.add_bool(
        "list-verbose",
        false,
        "print a list of available modules with extra detail",
        Some(""),
    );
    b.change_volatile();
    b.add_string(
        "module",
        None,
        "print help on a specific module (can be combined with --help-verbose). Prefix the module name with = for strict matches.",
        Some(""),
    );
    b.change_short('p');
    b.change_volatile();
    b.add_bool(
        "ignore-config",
        true,
        "no configuration option will be loaded nor saved to config file",
        Some(""),
    );
    b.change_volatile();
    b.add_bool(
        "reset-config",
        false,
        "reset the current config to the default values",
        Some(""),
    );
    b.change_volatile();
    b.add_bool(
        "reset-plugins-cache",
        false,
        "resets the current plugins cache",
        Some(""),
    );
    b.change_volatile();
    b.add_bool("version", false, "print version information", Some(""));
    b.change_volatile();
    b.add_string("config", None, "use alternate config file", Some(""));
    b.change_volatile();
}

/// Build the complete core module descriptor (`vlc_entry__core` equivalent).
pub fn core_module_descriptor() -> CoreModuleDescriptor {
    let mut b = CoreConfigBuilder::new();
    add_audio_options(&mut b);
    add_video_options(&mut b);
    add_subpic_options(&mut b);
    add_input_options(&mut b);
    add_decoder_sout_advanced_options(&mut b);
    add_playlist_and_interface_options(&mut b);
    add_hotkey_and_misc_options(&mut b);
    CoreModuleDescriptor {
        module_name: MODULE_NAME,
        plugin_name: VLC_MODULE_NAME,
        description: CORE_MODULE_DESCRIPTION,
        entries: b.entries,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_descriptor_metadata_and_key_options() {
        let desc = core_module_descriptor();
        assert_eq!(desc.module_name, "core");
        assert_eq!(desc.plugin_name, "main");
        assert_eq!(desc.description, "core program");

        let audio = desc.find_option("audio").expect("audio option");
        assert_eq!(audio.default, ConfigDefault::Bool(true));
        assert!(audio.flags.safe);
        assert_eq!(audio.subcategory, SUBCAT_AUDIO_GENERAL);

        let caching = desc.find_option("live-caching").expect("live-caching");
        assert_eq!(caching.default, ConfigDefault::Int(300));
        assert_eq!(
            caching.range,
            Some(ConfigRange::Int { min: 0, max: 60000 })
        );
    }

    #[test]
    fn short_flags_and_obsolete_options_present() {
        let desc = core_module_descriptor();
        assert_eq!(desc.find_by_short('A').and_then(|e| e.name), Some("aout"));
        assert_eq!(
            desc.find_by_short('f').and_then(|e| e.name),
            Some("fullscreen")
        );
        assert_eq!(desc.find_by_short('V').and_then(|e| e.name), Some("vout"));
        assert_eq!(desc.find_by_short('v').and_then(|e| e.name), Some("verbose"));
        assert_eq!(desc.find_by_short('h').and_then(|e| e.name), Some("help"));

        let obsolete: Vec<&str> = desc
            .obsolete_options()
            .into_iter()
            .filter_map(|e| e.name)
            .collect();
        assert!(obsolete.contains(&"skip-frames"));
        assert!(obsolete.contains(&"scale"));
        assert!(obsolete.contains(&"access"));
        assert!(obsolete.contains(&"encoder"));
    }

    #[test]
    fn validate_value_enforces_types_ranges_and_choices() {
        let desc = core_module_descriptor();

        assert!(desc
            .validate_value("http-port", &VlcValue::Int(8080))
            .is_ok());
        assert!(desc
            .validate_value("http-port", &VlcValue::Int(70000))
            .is_err());

        assert!(desc
            .validate_value("gain", &VlcValue::Float(2.5))
            .is_ok());
        assert!(desc
            .validate_value("gain", &VlcValue::Float(9.5))
            .is_err());

        assert!(desc
            .validate_value(
                "snapshot-format",
                &VlcValue::String("png".to_owned()),
            )
            .is_ok());
        assert!(desc
            .validate_value(
                "snapshot-format",
                &VlcValue::String("bmp".to_owned()),
            )
            .is_err());

        assert_eq!(
            desc.validate_value("audio", &VlcValue::Int(1)),
            Err(VlcError::BadVar)
        );
        assert!(matches!(
            desc.validate_value("nonexistent-opt", &VlcValue::Bool(true)),
            Err(VlcError::NotFound(_))
        ));
    }

    #[test]
    fn hotkeys_and_default_map_consistent() {
        let desc = core_module_descriptor();
        let defaults = desc.default_value_map();
        assert_eq!(defaults.get("mtu"), Some(&VlcValue::Int(MTU_DEFAULT)));
        assert_eq!(
            defaults.get("input-title-format"),
            Some(&VlcValue::String("$Z".to_owned()))
        );
        assert!(desc.find_option("global-key-play-pause").is_some());
        assert!(desc.find_option("key-play-pause").is_some());
        assert!(!desc.safe_options().is_empty());
    }
}
