//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/panels/VLCAudioEffectsWindowController.m`
//! (and accompanying declarations from `VLCAudioEffectsWindowController.h` and
//! `modules/audio_filter/equalizer_presets.h`).
//!
//! Upstream provenance:
//! - Copyright (C) 2004-2019 VLC authors and VideoLAN
//! - Licensed under GPL-2.0-or-later (`VLCAudioEffectsWindowController.m`) and
//!   LGPL-2.1-or-later (`equalizer_presets.h`).

#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::HashMap;
use std::fmt;

/// User-defaults key for equalizer band value strings (`VLCAudioEffectsEqualizerValuesKey`).
pub const VLC_AUDIO_EFFECTS_EQUALIZER_VALUES_KEY: &str = "EQValues";
/// User-defaults key for equalizer preamp strings (`VLCAudioEffectsEqualizerPreampValuesKey`).
pub const VLC_AUDIO_EFFECTS_EQUALIZER_PREAMP_VALUES_KEY: &str = "EQPreampValues";
/// User-defaults key for equalizer preset display titles (`VLCAudioEffectsEqualizerProfileTitlesKey`).
pub const VLC_AUDIO_EFFECTS_EQUALIZER_PROFILE_TITLES_KEY: &str = "EQTitles";
/// User-defaults key for equalizer preset internal names (`VLCAudioEffectsEqualizerProfileNamesKey`).
pub const VLC_AUDIO_EFFECTS_EQUALIZER_PROFILE_NAMES_KEY: &str = "EQNames";
/// User-defaults key for serialized audio effect profiles (`VLCAudioEffectsProfilesKey`).
pub const VLC_AUDIO_EFFECTS_PROFILES_KEY: &str = "AudioEffectProfiles";
/// User-defaults key for audio effect profile names (`VLCAudioEffectsProfileNamesKey`).
pub const VLC_AUDIO_EFFECTS_PROFILE_NAMES_KEY: &str = "AudioEffectProfileNames";

/// User-defaults key controlling whether the selected profile is applied on startup.
pub const AUDIO_EFFECT_APPLY_PROFILE_ON_STARTUP_KEY: &str = "AudioEffectApplyProfileOnStartup";
/// User-defaults key storing the currently selected profile index.
pub const AUDIO_EFFECT_SELECTED_PROFILE_KEY: &str = "AudioEffectSelectedProfile";

/// Number of 10-band equalizer bands (`EQZ_BANDS_MAX`).
pub const EQZ_BANDS_MAX: usize = 10;
/// Number of built-in 10-band equalizer presets (`NB_PRESETS`).
pub const NB_PRESETS: usize = 18;

/// VLC 10-band equalizer center frequencies in Hz (`f_vlc_frequency_table_10b`).
pub const VLC_FREQUENCY_TABLE_10B: [f32; EQZ_BANDS_MAX] = [
    60.0, 170.0, 310.0, 600.0, 1000.0, 3000.0, 6000.0, 12000.0, 14000.0, 16000.0,
];

/// ISO 10-band equalizer center frequencies in Hz (`f_iso_frequency_table_10b`).
pub const ISO_FREQUENCY_TABLE_10B: [f32; EQZ_BANDS_MAX] = [
    31.25, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

/// UI labels for VLC equalizer band frequencies (`equalizer-vlcfreqs = true`).
pub const VLC_FREQUENCY_LABELS_10B: [&str; EQZ_BANDS_MAX] = [
    "60", "170", "310", "600", "1K", "3K", "6K", "12K", "14K", "16K",
];

/// UI labels for ISO equalizer band frequencies (`equalizer-vlcfreqs = false`).
pub const ISO_FREQUENCY_LABELS_10B: [&str; EQZ_BANDS_MAX] = [
    "31", "63", "125", "250", "500", "1K", "2K", "4K", "8K", "16K",
];

/// Internal names of built-in equalizer presets (`preset_list`).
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

/// Human-readable titles of built-in equalizer presets (`preset_list_text`).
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

/// Built-in 10-band equalizer preset (`eqz_preset_t`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqzPreset {
    pub name: &'static str,
    pub bands: usize,
    pub preamp: f32,
    pub amp: [f32; EQZ_BANDS_MAX],
}

/// Built-in 10-band equalizer preset table (`eqz_preset_10b`).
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
        amp: [-4.8, -1.11022e-15, 4.0, 5.6, 5.6, 5.6, 4.0, 2.4, 2.4, 2.4],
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
        amp: [-1.6, 4.8, 7.2, 8.0, 5.6, -1.11022e-15, -2.4, -2.4, -1.6, -1.6],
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
        amp: [-2.4, -4.8, -4.0, -1.11022e-15, 4.0, 5.6, 8.8, 9.6, 11.2, 9.6],
    },
    EqzPreset {
        name: "soft",
        bands: 10,
        preamp: 5.0,
        amp: [4.8, 1.6, -1.11022e-15, -2.4, -1.11022e-15, 4.0, 8.0, 9.6, 11.2, 12.0],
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

/// All audio filters managed by `VLCAudioEffectsWindowController`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioFilterKind {
    Equalizer,
    Compressor,
    Spatializer,
    ScaleTempo,
    Headphone,
    NormVol,
    Karaoke,
    StereoWiden,
    ScaleTempoPitch,
    StereoPan,
}

impl AudioFilterKind {
    /// Returns the VLC audio filter module name.
    pub const fn as_vlc_name(self) -> &'static str {
        match self {
            Self::Equalizer => "equalizer",
            Self::Compressor => "compressor",
            Self::Spatializer => "spatializer",
            Self::ScaleTempo => "scaletempo",
            Self::Headphone => "headphone",
            Self::NormVol => "normvol",
            Self::Karaoke => "karaoke",
            Self::StereoWiden => "stereo_widen",
            Self::ScaleTempoPitch => "scaletempo_pitch",
            Self::StereoPan => "stereo_pan",
        }
    }

    /// Filter names explicitly disabled by `loadProfile`.
    pub const LOAD_PROFILE_DISABLED: [Self; 9] = [
        Self::Equalizer,
        Self::Compressor,
        Self::Spatializer,
        Self::ScaleTempo,
        Self::Headphone,
        Self::NormVol,
        Self::Karaoke,
        Self::ScaleTempoPitch,
        Self::StereoPan,
    ];
}

/// Segment tabs in the Audio Effects window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioEffectsSegment {
    Equalizer = 0,
    Compressor = 1,
    Spatializer = 2,
    Filter = 3,
    Advanced = 4,
}

impl AudioEffectsSegment {
    pub const fn title(self) -> &'static str {
        match self {
            Self::Equalizer => "Equalizer",
            Self::Compressor => "Compressor",
            Self::Spatializer => "Spatializer",
            Self::Filter => "Filter",
            Self::Advanced => "Advanced",
        }
    }
}

/// Compressor parameter bands (`_compressorBand1Slider` .. `_compressorBand7Slider`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompressorBand {
    RmsPeak = 1,
    Attack = 2,
    Release = 3,
    Threshold = 4,
    Ratio = 5,
    Knee = 6,
    MakeupGain = 7,
}

impl CompressorBand {
    pub const fn property_name(self) -> &'static str {
        match self {
            Self::RmsPeak => "compressor-rms-peak",
            Self::Attack => "compressor-attack",
            Self::Release => "compressor-release",
            Self::Threshold => "compressor-threshold",
            Self::Ratio => "compressor-ratio",
            Self::Knee => "compressor-knee",
            Self::MakeupGain => "compressor-makeup-gain",
        }
    }

    pub fn format_value(self, value: f32) -> String {
        match self {
            Self::RmsPeak => format!("{value:.1}"),
            Self::Attack => format!("{value:.1} ms"),
            Self::Release => format!("{value:.1} ms"),
            Self::Threshold => format!("{value:.1} dB"),
            Self::Ratio => format!("{value:.1}:1"),
            Self::Knee => format!("{value:.1} dB"),
            Self::MakeupGain => format!("{value:.1} dB"),
        }
    }
}

/// Spatializer parameter bands (`_spatializerBand1Slider` .. `_spatializerBand5Slider`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpatializerBand {
    RoomSize = 1,
    Width = 2,
    Wet = 3,
    Dry = 4,
    Damp = 5,
}

impl SpatializerBand {
    pub const fn property_name(self) -> &'static str {
        match self {
            Self::RoomSize => "spatializer-roomsize",
            Self::Width => "spatializer-width",
            Self::Wet => "spatializer-wet",
            Self::Dry => "spatializer-dry",
            Self::Damp => "spatializer-damp",
        }
    }

    pub fn format_slider_value(value: f32) -> String {
        format!("{value:.1}")
    }
}

/// Default compressor parameter values from `resetCompressorValues:` and `defaultProfileString`.
pub const DEFAULT_COMPRESSOR_RMS_PEAK: f32 = 0.0;
pub const DEFAULT_COMPRESSOR_ATTACK: f32 = 25.0;
pub const DEFAULT_COMPRESSOR_RELEASE: f32 = 100.0;
pub const DEFAULT_COMPRESSOR_THRESHOLD: f32 = -11.0;
pub const DEFAULT_COMPRESSOR_RATIO: f32 = 8.0;
pub const DEFAULT_COMPRESSOR_KNEE: f32 = 2.5;
pub const DEFAULT_COMPRESSOR_MAKEUP_GAIN: f32 = 7.0;

/// Default spatializer parameter values from `resetSpatializerValues:` and `defaultProfileString`.
pub const DEFAULT_SPATIALIZER_ROOMSIZE: f32 = 0.85;
pub const DEFAULT_SPATIALIZER_WIDTH: f32 = 1.0;
pub const DEFAULT_SPATIALIZER_WET: f32 = 0.4;
pub const DEFAULT_SPATIALIZER_DRY: f32 = 0.5;
pub const DEFAULT_SPATIALIZER_DAMP: f32 = 0.5;

/// Default volume normalization and advanced filter parameters.
pub const DEFAULT_NORM_MAX_LEVEL: f32 = 2.0;
pub const DEFAULT_EQUALIZER_2PASS: bool = false;
pub const DEFAULT_PITCH_SHIFT: f32 = 0.0;
pub const DEFAULT_PAN_CONTROL: f32 = 0.5;

const B64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Encodes a UTF-8 string into standard Base64 (`B64EncAndFree`).
pub fn base64_encode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(B64_ALPHABET[((triple >> 18) & 0x3f) as usize] as char);
        out.push(B64_ALPHABET[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_ALPHABET[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_ALPHABET[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Decodes a standard Base64 string into UTF-8 (`B64DecNSStr`).
pub fn base64_decode(input: &str) -> VlcResult<String> {
    fn decode_char(byte: u8) -> Option<u8> {
        match byte {
            b'A'..=b'Z' => Some(byte - b'A'),
            b'a'..=b'z' => Some(byte - b'a' + 26),
            b'0'..=b'9' => Some(byte - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }

    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if cleaned.is_empty() {
        return Ok(String::new());
    }
    if cleaned.len() % 4 != 0 {
        return Err(VlcError::InvalidArg("invalid base64 length".to_string()));
    }

    let mut out = Vec::with_capacity((cleaned.len() / 4) * 3);
    for (idx, chunk) in cleaned.chunks_exact(4).enumerate() {
        let is_last = (idx + 1) * 4 == cleaned.len();
        let a = decode_char(chunk[0])
            .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".to_string()))?;
        let b = decode_char(chunk[1])
            .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".to_string()))?;

        out.push((a << 2) | (b >> 4));

        match chunk[2] {
            b'=' => {
                if !is_last || chunk[3] != b'=' {
                    return Err(VlcError::InvalidArg("invalid base64 padding".to_string()));
                }
            }
            c_byte => {
                let c = decode_char(c_byte)
                    .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".to_string()))?;
                out.push((b << 4) | (c >> 2));
                match chunk[3] {
                    b'=' => {
                        if !is_last {
                            return Err(VlcError::InvalidArg("invalid base64 padding".to_string()));
                        }
                    }
                    d_byte => {
                        let d = decode_char(d_byte).ok_or_else(|| {
                            VlcError::InvalidArg("invalid base64 character".to_string())
                        })?;
                        out.push((c << 6) | d);
                    }
                }
            }
        }
    }

    String::from_utf8(out).map_err(|_| VlcError::InvalidArg("invalid UTF-8 in base64".to_string()))
}

/// Formats equalizer band values as `"%.1f %.1f ..."` (`10` values).
pub fn format_equalizer_bands(bands: &[f32; EQZ_BANDS_MAX]) -> String {
    format!(
        "{:.1} {:.1} {:.1} {:.1} {:.1} {:.1} {:.1} {:.1} {:.1} {:.1}",
        bands[0],
        bands[1],
        bands[2],
        bands[3],
        bands[4],
        bands[5],
        bands[6],
        bands[7],
        bands[8],
        bands[9]
    )
}

/// Parses space-delimited equalizer band values into up to 10 floats.
pub fn parse_equalizer_bands(s: &str) -> Vec<f32> {
    s.split(' ')
        .map(|part| part.trim().parse::<f32>().unwrap_or(0.0))
        .collect()
}

/// Structured representation of an Audio Effects profile string (`;`-delimited, 16–18 fields).
#[derive(Debug, Clone, PartialEq)]
pub struct AudioEffectsProfile {
    pub equalizer_preset: String,
    pub audio_filters: String,
    pub compressor_rms_peak: f32,
    pub compressor_attack: f32,
    pub compressor_release: f32,
    pub compressor_threshold: f32,
    pub compressor_ratio: f32,
    pub compressor_knee: f32,
    pub compressor_makeup_gain: f32,
    pub spatializer_roomsize: f32,
    pub spatializer_width: f32,
    pub spatializer_wet: f32,
    pub spatializer_dry: f32,
    pub spatializer_damp: f32,
    pub norm_max_level: f32,
    pub equalizer_2pass: bool,
    pub pitch_shift: f32,
    pub pan_control: f32,
}

impl Default for AudioEffectsProfile {
    fn default() -> Self {
        Self {
            equalizer_preset: "flat".to_string(),
            audio_filters: String::new(),
            compressor_rms_peak: DEFAULT_COMPRESSOR_RMS_PEAK,
            compressor_attack: DEFAULT_COMPRESSOR_ATTACK,
            compressor_release: DEFAULT_COMPRESSOR_RELEASE,
            compressor_threshold: DEFAULT_COMPRESSOR_THRESHOLD,
            compressor_ratio: DEFAULT_COMPRESSOR_RATIO,
            compressor_knee: DEFAULT_COMPRESSOR_KNEE,
            compressor_makeup_gain: DEFAULT_COMPRESSOR_MAKEUP_GAIN,
            spatializer_roomsize: DEFAULT_SPATIALIZER_ROOMSIZE,
            spatializer_width: DEFAULT_SPATIALIZER_WIDTH,
            spatializer_wet: DEFAULT_SPATIALIZER_WET,
            spatializer_dry: DEFAULT_SPATIALIZER_DRY,
            spatializer_damp: DEFAULT_SPATIALIZER_DAMP,
            norm_max_level: DEFAULT_NORM_MAX_LEVEL,
            equalizer_2pass: DEFAULT_EQUALIZER_2PASS,
            pitch_shift: DEFAULT_PITCH_SHIFT,
            pan_control: DEFAULT_PAN_CONTROL,
        }
    }
}

impl AudioEffectsProfile {
    /// Parses a `;`-separated profile string, supporting both legacy 16-item and 18-item formats.
    pub fn parse(profile_string: &str) -> VlcResult<Self> {
        let items: Vec<&str> = profile_string.split(';').collect();
        if items.len() < 16 {
            return Err(VlcError::InvalidArg(format!(
                "expected at least 16 profile fields, found {}",
                items.len()
            )));
        }

        let parse_f32 = |s: &str| -> f32 { s.trim().parse::<f32>().unwrap_or(0.0) };
        let parse_bool_int = |s: &str| -> bool { s.trim().parse::<i32>().unwrap_or(0) != 0 };

        let equalizer_preset = base64_decode(items[0])?;
        let audio_filters = base64_decode(items[1])?;

        Ok(Self {
            equalizer_preset,
            audio_filters,
            compressor_rms_peak: parse_f32(items[2]),
            compressor_attack: parse_f32(items[3]),
            compressor_release: parse_f32(items[4]),
            compressor_threshold: parse_f32(items[5]),
            compressor_ratio: parse_f32(items[6]),
            compressor_knee: parse_f32(items[7]),
            compressor_makeup_gain: parse_f32(items[8]),
            spatializer_roomsize: parse_f32(items[9]),
            spatializer_width: parse_f32(items[10]),
            spatializer_wet: parse_f32(items[11]),
            spatializer_dry: parse_f32(items[12]),
            spatializer_damp: parse_f32(items[13]),
            norm_max_level: parse_f32(items[14]),
            equalizer_2pass: parse_bool_int(items[15]),
            pitch_shift: if items.len() >= 17 {
                parse_f32(items[16])
            } else {
                DEFAULT_PITCH_SHIFT
            },
            pan_control: if items.len() >= 18 {
                parse_f32(items[17])
            } else {
                DEFAULT_PAN_CONTROL
            },
        })
    }

    /// Formats the profile into the `;`-separated representation (`generateProfileString`).
    pub fn to_profile_string(&self) -> String {
        format!(
            "{};{};{:.6};{:.6};{:.6};{:.6};{:.6};{:.6};{:.6};{:.6};{:.6};{:.6};{:.6};{:.6};{:.6};{};{:.6};{:.6}",
            base64_encode(&self.equalizer_preset),
            base64_encode(&self.audio_filters),
            self.compressor_rms_peak,
            self.compressor_attack,
            self.compressor_release,
            self.compressor_threshold,
            self.compressor_ratio,
            self.compressor_knee,
            self.compressor_makeup_gain,
            self.spatializer_roomsize,
            self.spatializer_width,
            self.spatializer_wet,
            self.spatializer_dry,
            self.spatializer_damp,
            self.norm_max_level,
            i32::from(self.equalizer_2pass),
            self.pitch_shift,
            self.pan_control
        )
    }
}

/// Pure-Rust representation of `audio_output_t` VLC variables and filter chain.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioOutputState {
    pub vars: HashMap<String, VlcValue>,
}

impl Default for AudioOutputState {
    fn default() -> Self {
        let mut vars = HashMap::new();
        vars.insert(
            "equalizer-preset".to_string(),
            VlcValue::String("flat".to_string()),
        );
        vars.insert(
            "equalizer-bands".to_string(),
            VlcValue::String(format_equalizer_bands(&EQZ_PRESET_10B[0].amp)),
        );
        vars.insert(
            "equalizer-preamp".to_string(),
            VlcValue::Float(EQZ_PRESET_10B[0].preamp),
        );
        vars.insert(
            "equalizer-2pass".to_string(),
            VlcValue::Bool(DEFAULT_EQUALIZER_2PASS),
        );
        vars.insert("equalizer-vlcfreqs".to_string(), VlcValue::Bool(true));
        vars.insert("audio-filter".to_string(), VlcValue::String(String::new()));
        vars.insert(
            "compressor-rms-peak".to_string(),
            VlcValue::Float(DEFAULT_COMPRESSOR_RMS_PEAK),
        );
        vars.insert(
            "compressor-attack".to_string(),
            VlcValue::Float(DEFAULT_COMPRESSOR_ATTACK),
        );
        vars.insert(
            "compressor-release".to_string(),
            VlcValue::Float(DEFAULT_COMPRESSOR_RELEASE),
        );
        vars.insert(
            "compressor-threshold".to_string(),
            VlcValue::Float(DEFAULT_COMPRESSOR_THRESHOLD),
        );
        vars.insert(
            "compressor-ratio".to_string(),
            VlcValue::Float(DEFAULT_COMPRESSOR_RATIO),
        );
        vars.insert(
            "compressor-knee".to_string(),
            VlcValue::Float(DEFAULT_COMPRESSOR_KNEE),
        );
        vars.insert(
            "compressor-makeup-gain".to_string(),
            VlcValue::Float(DEFAULT_COMPRESSOR_MAKEUP_GAIN),
        );
        vars.insert(
            "spatializer-roomsize".to_string(),
            VlcValue::Float(DEFAULT_SPATIALIZER_ROOMSIZE),
        );
        vars.insert(
            "spatializer-width".to_string(),
            VlcValue::Float(DEFAULT_SPATIALIZER_WIDTH),
        );
        vars.insert(
            "spatializer-wet".to_string(),
            VlcValue::Float(DEFAULT_SPATIALIZER_WET),
        );
        vars.insert(
            "spatializer-dry".to_string(),
            VlcValue::Float(DEFAULT_SPATIALIZER_DRY),
        );
        vars.insert(
            "spatializer-damp".to_string(),
            VlcValue::Float(DEFAULT_SPATIALIZER_DAMP),
        );
        vars.insert(
            "norm-max-level".to_string(),
            VlcValue::Float(DEFAULT_NORM_MAX_LEVEL),
        );
        vars.insert(
            "pitch-shift".to_string(),
            VlcValue::Float(DEFAULT_PITCH_SHIFT),
        );
        vars.insert(
            "pan-control".to_string(),
            VlcValue::Float(DEFAULT_PAN_CONTROL),
        );
        Self { vars }
    }
}

impl AudioOutputState {
    pub fn var_set_float(&mut self, name: &str, value: f32) {
        self.vars.insert(name.to_string(), VlcValue::Float(value));
    }

    pub fn var_set_bool(&mut self, name: &str, value: bool) {
        self.vars.insert(name.to_string(), VlcValue::Bool(value));
    }

    pub fn var_set_string(&mut self, name: &str, value: impl Into<String>) {
        self.vars
            .insert(name.to_string(), VlcValue::String(value.into()));
    }

    pub fn var_inherit_float(&self, name: &str) -> f32 {
        match self.vars.get(name) {
            Some(VlcValue::Float(v)) => *v,
            Some(VlcValue::Int(v)) => *v as f32,
            Some(VlcValue::String(s)) => s.trim().parse::<f32>().unwrap_or(0.0),
            _ => 0.0,
        }
    }

    pub fn var_inherit_bool(&self, name: &str) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => false,
        }
    }

    pub fn var_inherit_string(&self, name: &str) -> Option<String> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.clone()),
            _ => None,
        }
    }

    pub fn var_get_non_empty_string(&self, name: &str) -> Option<String> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        }
    }

    pub fn var_create_get_float(&mut self, name: &str) -> f32 {
        if !self.vars.contains_key(name) {
            self.vars.insert(name.to_string(), VlcValue::Float(0.0));
        }
        self.var_inherit_float(name)
    }

    pub fn var_create_get_bool(&mut self, name: &str) -> bool {
        if !self.vars.contains_key(name) {
            self.vars.insert(name.to_string(), VlcValue::Bool(false));
        }
        self.var_inherit_bool(name)
    }

    pub fn var_create_string(&mut self, name: &str) {
        self.vars
            .entry(name.to_string())
            .or_insert_with(|| VlcValue::String(String::new()));
    }

    pub fn var_create_float(&mut self, name: &str) {
        self.vars
            .entry(name.to_string())
            .or_insert_with(|| VlcValue::Float(0.0));
    }

    /// Checks whether a filter name is active in `"audio-filter"`.
    pub fn has_filter(&self, filter_name: &str) -> bool {
        self.var_inherit_string("audio-filter")
            .map(|s| s.split(':').any(|tok| tok == filter_name))
            .unwrap_or(false)
    }

    /// Enables or disables a filter in the colon-delimited `"audio-filter"` variable (`aout_EnableFilter`).
    pub fn enable_filter(&mut self, filter_name: &str, enable: bool) {
        let current = self.var_inherit_string("audio-filter").unwrap_or_default();
        let mut tokens: Vec<&str> = current
            .split(':')
            .filter(|tok| !tok.is_empty())
            .collect();

        if enable {
            if !tokens.iter().any(|&tok| tok == filter_name) {
                tokens.push(filter_name);
            }
        } else {
            tokens.retain(|&tok| tok != filter_name);
        }

        let updated = tokens.join(":");
        self.var_set_string("audio-filter", updated);
    }
}

/// Pure-Rust representation of `NSUserDefaults` for Audio Effects preferences.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioEffectsDefaults {
    pub strings: HashMap<String, Vec<String>>,
    pub bools: HashMap<String, bool>,
    pub integers: HashMap<String, usize>,
}

impl Default for AudioEffectsDefaults {
    fn default() -> Self {
        Self::with_registered_defaults()
    }
}

impl AudioEffectsDefaults {
    /// Initializes defaults equivalent to `+[VLCAudioEffectsWindowController initialize]`.
    pub fn with_registered_defaults() -> Self {
        let mut work_values = Vec::with_capacity(NB_PRESETS);
        let mut work_preamp = Vec::with_capacity(NB_PRESETS);
        let mut work_titles = Vec::with_capacity(NB_PRESETS);
        let mut work_names = Vec::with_capacity(NB_PRESETS);

        for i in 0..NB_PRESETS {
            work_values.push(format_equalizer_bands(&EQZ_PRESET_10B[i].amp));
            work_preamp.push(format!("{:.0}", EQZ_PRESET_10B[i].preamp));
            work_titles.push(PRESET_LIST_TEXT[i].to_string());
            work_names.push(PRESET_LIST[i].to_string());
        }

        let mut strings = HashMap::new();
        strings.insert(VLC_AUDIO_EFFECTS_EQUALIZER_VALUES_KEY.to_string(), work_values);
        strings.insert(
            VLC_AUDIO_EFFECTS_EQUALIZER_PREAMP_VALUES_KEY.to_string(),
            work_preamp,
        );
        strings.insert(
            VLC_AUDIO_EFFECTS_EQUALIZER_PROFILE_TITLES_KEY.to_string(),
            work_titles,
        );
        strings.insert(
            VLC_AUDIO_EFFECTS_EQUALIZER_PROFILE_NAMES_KEY.to_string(),
            work_names,
        );
        strings.insert(
            VLC_AUDIO_EFFECTS_PROFILES_KEY.to_string(),
            vec![VlcAudioEffectsWindowController::default_profile_string()],
        );
        strings.insert(
            VLC_AUDIO_EFFECTS_PROFILE_NAMES_KEY.to_string(),
            vec!["Default".to_string()],
        );

        let mut bools = HashMap::new();
        bools.insert(AUDIO_EFFECT_APPLY_PROFILE_ON_STARTUP_KEY.to_string(), false);

        let mut integers = HashMap::new();
        integers.insert(AUDIO_EFFECT_SELECTED_PROFILE_KEY.to_string(), 0);

        Self {
            strings,
            bools,
            integers,
        }
    }

    pub fn string_array(&self, key: &str) -> &[String] {
        self.strings.get(key).map(|v| v.as_slice()).unwrap_or(&[])
    }

    pub fn set_string_array(&mut self, key: &str, values: Vec<String>) {
        self.strings.insert(key.to_string(), values);
    }

    pub fn bool_for_key(&self, key: &str) -> bool {
        self.bools.get(key).copied().unwrap_or(false)
    }

    pub fn set_bool(&mut self, value: bool, key: &str) {
        self.bools.insert(key.to_string(), value);
    }

    pub fn integer_for_key(&self, key: &str) -> usize {
        self.integers.get(key).copied().unwrap_or(0)
    }

    pub fn set_integer(&mut self, value: usize, key: &str) {
        self.integers.insert(key.to_string(), value);
    }
}

/// Text color state mirroring `enableTextField(...)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextColorState {
    ControlText,
    DisabledControlText,
}

/// Entry in a popup menu (`_profilePopup` or `_equalizerPresetsPopup`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PopupMenuItem {
    Item { title: String, action: Option<&'static str> },
    Separator,
}

/// Alert payload raised when validation fails (e.g. duplicate profile name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioEffectsAlert {
    pub message_text: String,
    pub informative_text: String,
}

/// Pure-Rust representation of all UI widgets and labels managed by `VLCAudioEffectsWindowController`.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioEffectsUiState {
    pub window_loaded: bool,
    pub window_visible: bool,
    pub window_level: i64,
    pub window_title: String,
    pub excluded_from_windows_menu: bool,
    pub segment_labels: [String; 5],

    // Profile controls
    pub apply_profile_on_startup: bool,
    pub apply_profile_title: String,
    pub profile_popup_items: Vec<PopupMenuItem>,
    pub selected_profile_popup_index: usize,

    // Equalizer
    pub equalizer_enabled: bool,
    pub equalizer_view_enabled: bool,
    pub equalizer_two_pass: bool,
    pub equalizer_enable_title: String,
    pub equalizer_two_pass_title: String,
    pub equalizer_two_pass_tooltip: String,
    pub equalizer_preamp_label: String,
    pub equalizer_preamp_tooltip: String,
    pub equalizer_preamp_slider: f32,
    pub equalizer_band_sliders: [f32; EQZ_BANDS_MAX],
    pub equalizer_band_labels: [String; EQZ_BANDS_MAX],
    pub equalizer_presets_popup_items: Vec<PopupMenuItem>,
    pub selected_preset_popup_index: usize,

    // Compressor
    pub compressor_enabled: bool,
    pub compressor_view_enabled: bool,
    pub compressor_enable_title: String,
    pub compressor_reset_tooltip: String,
    pub compressor_band_labels: [String; 7],
    pub compressor_band_sliders: [f32; 7],
    pub compressor_band_fields: [String; 7],

    // Spatializer
    pub spatializer_enabled: bool,
    pub spatializer_view_enabled: bool,
    pub spatializer_enable_title: String,
    pub spatializer_reset_tooltip: String,
    pub spatializer_band_labels: [String; 5],
    pub spatializer_band_tooltips: [String; 5],
    pub spatializer_band_sliders: [f32; 5],
    pub spatializer_band_fields: [String; 5],

    // Filter
    pub filter_headphone_checked: bool,
    pub filter_headphone_title: String,
    pub filter_headphone_tooltip: String,
    pub filter_norm_level_checked: bool,
    pub filter_norm_level_title: String,
    pub filter_norm_level_tooltip: String,
    pub filter_norm_level_label: String,
    pub filter_norm_level_label_tooltip: String,
    pub filter_norm_level_slider: f32,
    pub filter_norm_level_enabled: bool,
    pub filter_karaoke_checked: bool,
    pub filter_karaoke_title: String,
    pub filter_karaoke_tooltip: String,
    pub filter_scaletempo_checked: bool,
    pub filter_scaletempo_title: String,
    pub filter_scaletempo_tooltip: String,
    pub filter_stereo_enhancer_checked: bool,
    pub filter_stereo_enhancer_title: String,
    pub filter_stereo_enhancer_tooltip: String,

    // Advanced
    pub advanced_reset_tooltip: String,
    pub advanced_pitch_checked: bool,
    pub advanced_pitch_title: String,
    pub advanced_pitch_slider: f32,
    pub advanced_pitch_slider_enabled: bool,
    pub advanced_pitch_text: String,
    pub advanced_pitch_text_color: TextColorState,
    pub advanced_stereo_pan_checked: bool,
    pub advanced_stereo_pan_title: String,
    pub advanced_stereo_pan_slider: f32,
    pub advanced_stereo_pan_slider_enabled: bool,
    pub advanced_stereo_pan_text: String,
    pub advanced_stereo_pan_text_color: TextColorState,

    pub last_alert: Option<AudioEffectsAlert>,
}

impl Default for AudioEffectsUiState {
    fn default() -> Self {
        Self {
            window_loaded: false,
            window_visible: false,
            window_level: 0,
            window_title: String::new(),
            excluded_from_windows_menu: false,
            segment_labels: Default::default(),
            apply_profile_on_startup: false,
            apply_profile_title: String::new(),
            profile_popup_items: Vec::new(),
            selected_profile_popup_index: 0,
            equalizer_enabled: false,
            equalizer_view_enabled: false,
            equalizer_two_pass: false,
            equalizer_enable_title: String::new(),
            equalizer_two_pass_title: String::new(),
            equalizer_two_pass_tooltip: String::new(),
            equalizer_preamp_label: String::new(),
            equalizer_preamp_tooltip: String::new(),
            equalizer_preamp_slider: 0.0,
            equalizer_band_sliders: [0.0; EQZ_BANDS_MAX],
            equalizer_band_labels: Default::default(),
            equalizer_presets_popup_items: Vec::new(),
            selected_preset_popup_index: 0,
            compressor_enabled: false,
            compressor_view_enabled: false,
            compressor_enable_title: String::new(),
            compressor_reset_tooltip: String::new(),
            compressor_band_labels: Default::default(),
            compressor_band_sliders: [0.0; 7],
            compressor_band_fields: Default::default(),
            spatializer_enabled: false,
            spatializer_view_enabled: false,
            spatializer_enable_title: String::new(),
            spatializer_reset_tooltip: String::new(),
            spatializer_band_labels: Default::default(),
            spatializer_band_tooltips: Default::default(),
            spatializer_band_sliders: [0.0; 5],
            spatializer_band_fields: Default::default(),
            filter_headphone_checked: false,
            filter_headphone_title: String::new(),
            filter_headphone_tooltip: String::new(),
            filter_norm_level_checked: false,
            filter_norm_level_title: String::new(),
            filter_norm_level_tooltip: String::new(),
            filter_norm_level_label: String::new(),
            filter_norm_level_label_tooltip: String::new(),
            filter_norm_level_slider: 0.0,
            filter_norm_level_enabled: false,
            filter_karaoke_checked: false,
            filter_karaoke_title: String::new(),
            filter_karaoke_tooltip: String::new(),
            filter_scaletempo_checked: false,
            filter_scaletempo_title: String::new(),
            filter_scaletempo_tooltip: String::new(),
            filter_stereo_enhancer_checked: false,
            filter_stereo_enhancer_title: String::new(),
            filter_stereo_enhancer_tooltip: String::new(),
            advanced_reset_tooltip: String::new(),
            advanced_pitch_checked: false,
            advanced_pitch_title: String::new(),
            advanced_pitch_slider: 0.0,
            advanced_pitch_slider_enabled: false,
            advanced_pitch_text: String::new(),
            advanced_pitch_text_color: TextColorState::DisabledControlText,
            advanced_stereo_pan_checked: false,
            advanced_stereo_pan_title: String::new(),
            advanced_stereo_pan_slider: 0.0,
            advanced_stereo_pan_slider_enabled: false,
            advanced_stereo_pan_text: String::new(),
            advanced_stereo_pan_text_color: TextColorState::DisabledControlText,
            last_alert: None,
        }
    }
}

/// Pure-Rust port of `VLCAudioEffectsWindowController`.
#[derive(Debug, Clone)]
pub struct VlcAudioEffectsWindowController {
    pub defaults: AudioEffectsDefaults,
    pub audio_output: Option<AudioOutputState>,
    pub ui: AudioEffectsUiState,
}

/// Alias matching the Objective-C class name `VLCAudioEffectsWindowController`.
pub type VLCAudioEffectsWindowController = VlcAudioEffectsWindowController;

impl Default for VlcAudioEffectsWindowController {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for VlcAudioEffectsWindowController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCAudioEffectsWindowController(profile={}, window_loaded={})",
            self.current_profile_index(),
            self.ui.window_loaded
        )
    }
}

impl VlcAudioEffectsWindowController {
    /// Creates a new controller with registered defaults and an active default audio output.
    pub fn new() -> Self {
        Self {
            defaults: AudioEffectsDefaults::with_registered_defaults(),
            audio_output: Some(AudioOutputState::default()),
            ui: AudioEffectsUiState::default(),
        }
    }

    /// Creates a controller without an active audio output (`mainAudioOutput == NULL`).
    pub fn without_audio_output() -> Self {
        Self {
            defaults: AudioEffectsDefaults::with_registered_defaults(),
            audio_output: None,
            ui: AudioEffectsUiState::default(),
        }
    }

    /// Returns the default profile string (`+[VLCAudioEffectsWindowController defaultProfileString]`).
    pub fn default_profile_string() -> String {
        format!(
            "ZmxhdA==;;{:.6};{:.6};{:.6};{:.6};{:.6};{:.6};{:.6};{:.6};{:.6};{:.6};{:.6};{:.6};{:.6};{};{:.6};{:.6}",
            0.0_f64,
            25.0_f64,
            100.0_f64,
            -11.0_f64,
            8.0_f64,
            2.5_f64,
            7.0_f64,
            0.85_f64,
            1.0_f64,
            0.4_f64,
            0.5_f64,
            0.5_f64,
            2.0_f64,
            0_i32,
            0.0_f64,
            0.5_f64
        )
    }

    /// Startup initialization mirroring `-[VLCAudioEffectsWindowController init]`.
    pub fn init_on_startup(&mut self) -> VlcResult<()> {
        if self
            .defaults
            .bool_for_key(AUDIO_EFFECT_APPLY_PROFILE_ON_STARTUP_KEY)
        {
            self.equalizer_updated();
            self.reset_compressor();
            self.reset_spatializer();
            self.reset_audio_filters();
            self.reset_advanced();
            self.load_profile()?;
        } else {
            self.save_current_profile_index(0);
        }
        Ok(())
    }

    /// Returns the equalizer preset index referenced by `profile_index`.
    pub fn get_preset_index_for_profile(&self, profile_index: usize) -> VlcResult<usize> {
        let profiles = self.defaults.string_array(VLC_AUDIO_EFFECTS_PROFILES_KEY);
        let profile = profiles.get(profile_index).ok_or_else(|| {
            VlcError::InvalidArg(format!("profile index {profile_index} out of bounds"))
        })?;
        let first_field = profile.split(';').next().unwrap_or("");
        let preset_name = base64_decode(first_field)?;
        let preset_names = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_EQUALIZER_PROFILE_NAMES_KEY);
        preset_names
            .iter()
            .position(|name| name == &preset_name)
            .ok_or_else(|| VlcError::NotFound(format!("equalizer preset '{preset_name}'")))
    }

    /// Loads values from the currently selected profile into audio output variables (`loadProfile`).
    pub fn load_profile(&mut self) -> VlcResult<()> {
        let profile_index = self.current_profile_index();
        if self.audio_output.is_none() {
            return Ok(());
        }

        let profile_string = if profile_index == 0 {
            Self::default_profile_string()
        } else {
            let profiles = self.defaults.string_array(VLC_AUDIO_EFFECTS_PROFILES_KEY);
            profiles
                .get(profile_index)
                .cloned()
                .ok_or_else(|| VlcError::InvalidArg(format!("invalid profile index {profile_index}")))?
        };

        let parsed = AudioEffectsProfile::parse(&profile_string)?;
        let preset_index = self.get_preset_index_for_profile(profile_index)?;
        let eq_bands = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_EQUALIZER_VALUES_KEY)
            .get(preset_index)
            .cloned()
            .ok_or_else(|| VlcError::NotFound("equalizer bands for preset".to_string()))?;
        let eq_preamp = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_EQUALIZER_PREAMP_VALUES_KEY)
            .get(preset_index)
            .and_then(|s| s.trim().parse::<f32>().ok())
            .unwrap_or(0.0);
        let eq_preset_name = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_EQUALIZER_PROFILE_NAMES_KEY)
            .get(preset_index)
            .cloned()
            .ok_or_else(|| VlcError::NotFound("equalizer preset name".to_string()))?;

        if let Some(aout) = self.audio_output.as_mut() {
            for filter in AudioFilterKind::LOAD_PROFILE_DISABLED {
                aout.enable_filter(filter.as_vlc_name(), false);
            }

            aout.var_set_string("equalizer-preset", parsed.equalizer_preset);
            aout.var_set_string("audio-filter", parsed.audio_filters);
            aout.var_set_float("compressor-rms-peak", parsed.compressor_rms_peak);
            aout.var_set_float("compressor-attack", parsed.compressor_attack);
            aout.var_set_float("compressor-release", parsed.compressor_release);
            aout.var_set_float("compressor-threshold", parsed.compressor_threshold);
            aout.var_set_float("compressor-ratio", parsed.compressor_ratio);
            aout.var_set_float("compressor-knee", parsed.compressor_knee);
            aout.var_set_float("compressor-makeup-gain", parsed.compressor_makeup_gain);
            aout.var_set_float("spatializer-roomsize", parsed.spatializer_roomsize);
            aout.var_set_float("spatializer-width", parsed.spatializer_width);
            aout.var_set_float("spatializer-wet", parsed.spatializer_wet);
            aout.var_set_float("spatializer-dry", parsed.spatializer_dry);
            aout.var_set_float("spatializer-damp", parsed.spatializer_damp);
            aout.var_set_float("norm-max-level", parsed.norm_max_level);
            aout.var_set_bool("equalizer-2pass", parsed.equalizer_2pass);
            aout.var_set_float("pitch-shift", parsed.pitch_shift);
            aout.var_set_float("pan-control", parsed.pan_control);

            aout.var_set_string("equalizer-bands", eq_bands);
            aout.var_set_float("equalizer-preamp", eq_preamp);
            aout.var_set_string("equalizer-preset", eq_preset_name);
        }

        Ok(())
    }

    /// Initializes UI labels, tooltips, and control states (`windowDidLoad`).
    pub fn window_did_load(&mut self) {
        self.ui.window_loaded = true;
        self.ui.apply_profile_on_startup = self
            .defaults
            .bool_for_key(AUDIO_EFFECT_APPLY_PROFILE_ON_STARTUP_KEY);
        self.ui.apply_profile_title = "Apply profile at next launch".to_string();

        let reset_label = "Reset";
        self.ui.compressor_reset_tooltip = reset_label.to_string();
        self.ui.spatializer_reset_tooltip = reset_label.to_string();
        self.ui.advanced_reset_tooltip = reset_label.to_string();

        // Equalizer
        self.ui.equalizer_enable_title = "Enable".to_string();
        self.ui.equalizer_two_pass_title = "2 Pass".to_string();
        self.ui.equalizer_two_pass_tooltip =
            "Filter the audio twice. This provides a more intense effect.".to_string();
        self.ui.equalizer_preamp_label = "Preamp".to_string();
        self.ui.equalizer_preamp_tooltip =
            "Set the global gain in dB (-20 ... 20).".to_string();

        // Compressor
        self.ui.compressor_enable_title = "Enable dynamic range compressor".to_string();
        self.ui.compressor_band_labels = [
            "RMS/peak".to_string(),
            "Attack".to_string(),
            "Release".to_string(),
            "Threshold".to_string(),
            "Ratio".to_string(),
            "Knee radius".to_string(),
            "Makeup gain".to_string(),
        ];

        // Spatializer
        self.ui.spatializer_enable_title = "Enable Spatializer".to_string();
        self.ui.spatializer_band_labels = [
            "Size".to_string(),
            "Width".to_string(),
            "Wet".to_string(),
            "Dry".to_string(),
            "Damp".to_string(),
        ];
        self.ui.spatializer_band_tooltips[0] =
            "Defines the virtual surface of the room emulated by the filter.".to_string();
        self.ui.spatializer_band_tooltips[1] = "Width of the virtual room".to_string();

        // Filter
        self.ui.filter_headphone_title = "Headphone virtualization".to_string();
        self.ui.filter_headphone_tooltip = "This effect gives you the feeling that you are standing in a room with a complete 7.1 speaker set when using only a headphone, providing a more realistic sound experience. It should also be more comfortable and less tiring when listening to music for long periods of time.\nIt works with any source format from mono to 7.1.".to_string();
        self.ui.filter_norm_level_title = "Volume normalization".to_string();
        self.ui.filter_norm_level_tooltip = "Volume normalizer".to_string();
        self.ui.filter_norm_level_label = "Maximum level".to_string();
        self.ui.filter_norm_level_label_tooltip = "If the average power over the last N buffers is higher than this value, the volume will be normalized. This value is a positive floating point number. A value between 0.5 and 10 seems sensible.".to_string();
        self.ui.filter_karaoke_title = "Karaoke".to_string();
        self.ui.filter_karaoke_tooltip = "Simple Karaoke filter".to_string();
        self.ui.filter_scaletempo_title = "Scaletempo".to_string();
        self.ui.filter_scaletempo_tooltip =
            "Audio tempo scaler synched with rate".to_string();
        self.ui.filter_stereo_enhancer_title = "Stereo Enhancer".to_string();
        self.ui.filter_stereo_enhancer_tooltip = "This filter enhances the stereo effect by suppressing mono (signal common to both channels) and by delaying the signal of left into right and vice versa, thereby widening the stereo effect.".to_string();

        // Advanced
        self.ui.advanced_pitch_title = "Adjust pitch".to_string();
        self.ui.advanced_stereo_pan_title = "Adjust pan".to_string();

        // Generic
        self.ui.segment_labels = [
            AudioEffectsSegment::Equalizer.title().to_string(),
            AudioEffectsSegment::Compressor.title().to_string(),
            AudioEffectsSegment::Spatializer.title().to_string(),
            AudioEffectsSegment::Filter.title().to_string(),
            AudioEffectsSegment::Advanced.title().to_string(),
        ];
        self.ui.window_title = "Audio Effects".to_string();
        self.ui.excluded_from_windows_menu = true;

        self.equalizer_updated();
        self.reset_compressor();
        self.reset_spatializer();
        self.reset_audio_filters();
        self.reset_profile_selector();
        self.reset_advanced();
    }

    pub fn save_current_profile_index(&mut self, index: usize) {
        self.defaults
            .set_integer(index, AUDIO_EFFECT_SELECTED_PROFILE_KEY);
    }

    pub fn current_profile_index(&self) -> usize {
        self.defaults
            .integer_for_key(AUDIO_EFFECT_SELECTED_PROFILE_KEY)
    }

    /// Returns the list of profile names omitting the `"Default"` entry at index 0.
    pub fn non_default_profile_names(&self) -> Vec<String> {
        let names = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_PROFILE_NAMES_KEY);
        if names.len() <= 1 {
            Vec::new()
        } else {
            names[1..].to_vec()
        }
    }

    /// Rebuilds the profile popup menu and applies the current non-default profile if index > 0.
    pub fn reset_profile_selector(&mut self) {
        let mut items = Vec::new();
        items.push(PopupMenuItem::Item {
            title: "Default".to_string(),
            action: None,
        });
        let non_default = self.non_default_profile_names();
        for name in &non_default {
            items.push(PopupMenuItem::Item {
                title: name.clone(),
                action: None,
            });
        }
        items.push(PopupMenuItem::Separator);
        items.push(PopupMenuItem::Item {
            title: "Duplicate current profile...".to_string(),
            action: Some("addAudioEffectsProfile:"),
        });
        if !non_default.is_empty() {
            items.push(PopupMenuItem::Item {
                title: "Organize Profiles...".to_string(),
                action: Some("removeAudioEffectsProfile:"),
            });
        }

        self.ui.profile_popup_items = items;
        let idx = self.current_profile_index();
        self.ui.selected_profile_popup_index = idx;

        if idx > 0 {
            let _ = self.profile_selector_action(idx);
        }
    }

    pub fn update_cocoa_window_level(&mut self, level: i64) {
        if self.ui.window_loaded && self.ui.window_visible && self.ui.window_level != level {
            self.ui.window_level = level;
        }
    }

    pub fn toggle_window(&mut self, current_status_window_level: i64) {
        if self.ui.window_visible {
            self.ui.window_visible = false;
        } else {
            self.ui.window_level = current_status_window_level;
            self.ui.window_visible = true;
        }
    }

    /// Serializes the active `audio_output_t` state into a profile string (`generateProfileString`).
    pub fn generate_profile_string(&self) -> Option<String> {
        let aout = self.audio_output.as_ref()?;
        let profile = AudioEffectsProfile {
            equalizer_preset: aout
                .var_get_non_empty_string("equalizer-preset")
                .unwrap_or_default(),
            audio_filters: aout
                .var_inherit_string("audio-filter")
                .unwrap_or_default(),
            compressor_rms_peak: aout.var_inherit_float("compressor-rms-peak"),
            compressor_attack: aout.var_inherit_float("compressor-attack"),
            compressor_release: aout.var_inherit_float("compressor-release"),
            compressor_threshold: aout.var_inherit_float("compressor-threshold"),
            compressor_ratio: aout.var_inherit_float("compressor-ratio"),
            compressor_knee: aout.var_inherit_float("compressor-knee"),
            compressor_makeup_gain: aout.var_inherit_float("compressor-makeup-gain"),
            spatializer_roomsize: aout.var_inherit_float("spatializer-roomsize"),
            spatializer_width: aout.var_inherit_float("spatializer-width"),
            spatializer_wet: aout.var_inherit_float("spatializer-wet"),
            spatializer_dry: aout.var_inherit_float("spatializer-dry"),
            spatializer_damp: aout.var_inherit_float("spatializer-damp"),
            norm_max_level: aout.var_inherit_float("norm-max-level"),
            equalizer_2pass: aout.var_inherit_bool("equalizer-2pass"),
            pitch_shift: aout.var_inherit_float("pitch-shift"),
            pan_control: aout.var_inherit_float("pan-control"),
        };
        Some(profile.to_profile_string())
    }

    /// Persists the current profile into `VLCAudioEffectsProfilesKey` if index > 0.
    pub fn save_current_profile(&mut self) {
        let current_profile_index = self.current_profile_index();
        if current_profile_index == 0 {
            return;
        }
        let Some(new_profile) = self.generate_profile_string() else {
            return;
        };

        let mut work_array = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_PROFILES_KEY)
            .to_vec();
        if current_profile_index >= work_array.len() {
            return;
        }
        work_array[current_profile_index] = new_profile;
        self.defaults
            .set_string_array(VLC_AUDIO_EFFECTS_PROFILES_KEY, work_array);
    }

    /// Saves the active profile or creates a `"CustomNNN"` profile on application termination.
    pub fn save_current_profile_at_terminate(&mut self) {
        if self.current_profile_index() > 0 {
            self.save_current_profile();
            return;
        }

        if !self.ui.apply_profile_on_startup {
            return;
        }

        let Some(generated) = self.generate_profile_string() else {
            return;
        };
        if generated == Self::default_profile_string() {
            return;
        }

        let mut profiles = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_PROFILES_KEY)
            .to_vec();
        profiles.push(generated);
        self.defaults
            .set_string_array(VLC_AUDIO_EFFECTS_PROFILES_KEY, profiles);

        let mut names = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_PROFILE_NAMES_KEY)
            .to_vec();
        let mut num_custom = 0usize;
        let new_profile_name = loop {
            let candidate = format!("Custom{num_custom:03}");
            num_custom += 1;
            if !names.iter().any(|n| n == &candidate) {
                break candidate;
            }
        };
        names.push(new_profile_name);
        let new_index = names.len() - 1;
        self.defaults
            .set_string_array(VLC_AUDIO_EFFECTS_PROFILE_NAMES_KEY, names);
        self.save_current_profile_index(new_index);
    }

    /// Handles profile popup selection (`profileSelectorAction:`).
    pub fn profile_selector_action(&mut self, selected_index: usize) -> VlcResult<()> {
        self.save_current_profile();
        self.save_current_profile_index(selected_index);
        self.ui.selected_profile_popup_index = selected_index;
        self.load_profile()?;

        self.equalizer_updated();
        self.reset_compressor();
        self.reset_spatializer();
        self.reset_audio_filters();
        self.reset_advanced();
        self.update_preset_selector();
        Ok(())
    }

    /// Duplicates the current profile under `resulting_text` (`addAudioEffectsProfile:`).
    pub fn add_audio_effects_profile(
        &mut self,
        confirmed: bool,
        resulting_text: &str,
    ) -> VlcResult<bool> {
        let current_profile_index = self.current_profile_index();
        if !confirmed {
            self.ui.selected_profile_popup_index = current_profile_index;
            return Ok(false);
        }

        let profile_names = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_PROFILE_NAMES_KEY);
        if resulting_text.is_empty() || profile_names.iter().any(|n| n == resulting_text) {
            self.ui.selected_profile_popup_index = current_profile_index;
            self.ui.last_alert = Some(AudioEffectsAlert {
                message_text: "Please enter a unique name for the new profile.".to_string(),
                informative_text: "Multiple profiles with the same name are not allowed."
                    .to_string(),
            });
            return Ok(false);
        }

        let new_profile = self
            .generate_profile_string()
            .ok_or(VlcError::NoObj)?;

        let mut profiles = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_PROFILES_KEY)
            .to_vec();
        profiles.push(new_profile);
        self.defaults
            .set_string_array(VLC_AUDIO_EFFECTS_PROFILES_KEY, profiles);

        let mut names = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_PROFILE_NAMES_KEY)
            .to_vec();
        names.push(resulting_text.to_string());
        let new_idx = names.len() - 1;
        self.defaults
            .set_string_array(VLC_AUDIO_EFFECTS_PROFILE_NAMES_KEY, names);

        self.ui.last_alert = None;
        self.save_current_profile_index(new_idx);
        self.reset_profile_selector();
        Ok(true)
    }

    /// Removes a non-default profile (`removeAudioEffectsProfile:`).
    /// `selected_non_default_index` is 0-based into `non_default_profile_names()`.
    pub fn remove_audio_effects_profile(
        &mut self,
        confirmed: bool,
        selected_non_default_index: usize,
    ) -> VlcResult<bool> {
        let current_profile_index = self.current_profile_index();
        if !confirmed {
            self.ui.selected_profile_popup_index = current_profile_index;
            return Ok(false);
        }

        let selected_index = selected_non_default_index + 1;
        let mut profiles = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_PROFILES_KEY)
            .to_vec();
        let mut names = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_PROFILE_NAMES_KEY)
            .to_vec();

        if selected_index >= profiles.len() || selected_index >= names.len() {
            return Err(VlcError::InvalidArg(format!(
                "profile index {selected_index} out of bounds"
            )));
        }

        profiles.remove(selected_index);
        names.remove(selected_index);
        self.defaults
            .set_string_array(VLC_AUDIO_EFFECTS_PROFILES_KEY, profiles);
        self.defaults
            .set_string_array(VLC_AUDIO_EFFECTS_PROFILE_NAMES_KEY, names);

        if current_profile_index >= selected_index && current_profile_index > 0 {
            self.save_current_profile_index(current_profile_index - 1);
        }

        self.reset_profile_selector();
        Ok(true)
    }

    pub fn apply_profile_checkbox_changed(&mut self, enabled: bool) {
        self.ui.apply_profile_on_startup = enabled;
        self.defaults
            .set_bool(enabled, AUDIO_EFFECT_APPLY_PROFILE_ON_STARTUP_KEY);
    }

    /// Checks whether a given audio filter is active on the main audio output (`GetEqualizerStatus`).
    pub fn get_equalizer_status(&self, filter_name: &str) -> bool {
        self.audio_output
            .as_ref()
            .map(|aout| aout.has_filter(filter_name))
            .unwrap_or(false)
    }

    /// Rebuilds the equalizer preset popup and synchronizes sliders (`updatePresetSelector`).
    pub fn update_preset_selector(&mut self) {
        let presets = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_EQUALIZER_PROFILE_NAMES_KEY)
            .to_vec();
        let titles = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_EQUALIZER_PROFILE_TITLES_KEY)
            .to_vec();

        let mut items = Vec::with_capacity(titles.len() + 3);
        for title in titles {
            items.push(PopupMenuItem::Item {
                title,
                action: None,
            });
        }
        items.push(PopupMenuItem::Separator);
        items.push(PopupMenuItem::Item {
            title: "Add new Preset...".to_string(),
            action: Some("addPresetAction:"),
        });
        if presets.len() > 1 {
            items.push(PopupMenuItem::Item {
                title: "Organize Presets...".to_string(),
                action: Some("deletePresetAction:"),
            });
        }
        self.ui.equalizer_presets_popup_items = items;

        let current_preset = self
            .audio_output
            .as_ref()
            .and_then(|aout| aout.var_get_non_empty_string("equalizer-preset"));

        let mut current_preset_index = 0usize;
        if let Some(ref current) = current_preset {
            if !current.is_empty() {
                current_preset_index = presets
                    .iter()
                    .position(|name| name == current)
                    .unwrap_or_else(|| presets.len().saturating_sub(1));
            }
        }

        self.ui.selected_preset_popup_index = current_preset_index;
        self.equalizer_change_preset(current_preset_index);

        if let Some(preamp) = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_EQUALIZER_PREAMP_VALUES_KEY)
            .get(current_preset_index)
            .and_then(|s| s.trim().parse::<f32>().ok())
        {
            self.ui.equalizer_preamp_slider = preamp;
        }
        self.set_band_slider_values_for_preset(current_preset_index);
    }

    /// Synchronizes Equalizer UI state from `audio_output` (`equalizerUpdated`).
    pub fn equalizer_updated(&mut self) {
        let Some(aout) = self.audio_output.as_mut() else {
            return;
        };

        let vlc_freqs = aout.var_inherit_bool("equalizer-vlcfreqs");
        let two_pass = aout.var_create_get_bool("equalizer-2pass");
        aout.var_create_string("equalizer-preset");
        aout.var_create_string("equalizer-bands");
        aout.var_create_float("equalizer-preamp");

        let enabled = self.get_equalizer_status(AudioFilterKind::Equalizer.as_vlc_name());
        self.update_preset_selector();

        self.ui.equalizer_view_enabled = enabled;
        self.ui.equalizer_enabled = enabled;
        self.ui.equalizer_two_pass = two_pass;

        let labels = if vlc_freqs {
            VLC_FREQUENCY_LABELS_10B
        } else {
            ISO_FREQUENCY_LABELS_10B
        };
        for (idx, label) in labels.iter().enumerate() {
            self.ui.equalizer_band_labels[idx] = (*label).to_string();
        }
    }

    pub fn set_band_slider_values_for_preset(&mut self, preset_id: usize) {
        let Some(preset_str) = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_EQUALIZER_VALUES_KEY)
            .get(preset_id)
            .cloned()
        else {
            return;
        };
        for (idx, value) in parse_equalizer_bands(&preset_str).into_iter().enumerate() {
            self.set_value_for_slider(value, idx);
        }
    }

    pub fn generate_preset_string(&self) -> String {
        format_equalizer_bands(&self.ui.equalizer_band_sliders)
    }

    pub fn set_value_for_slider(&mut self, value: f32, index: usize) {
        if let Some(slot) = self.ui.equalizer_band_sliders.get_mut(index) {
            *slot = value;
        }
    }

    pub fn equalizer_enable(&mut self, enabled: bool) {
        self.ui.equalizer_view_enabled = enabled;
        self.ui.equalizer_enabled = enabled;
        if let Some(aout) = self.audio_output.as_mut() {
            aout.enable_filter(AudioFilterKind::Equalizer.as_vlc_name(), enabled);
        }
    }

    pub fn equalizer_band_slider_updated(&mut self, band_index: usize, value: f32) {
        self.set_value_for_slider(value, band_index);
        let preset_values = self.generate_preset_string();
        if let Some(aout) = self.audio_output.as_mut() {
            aout.var_set_string("equalizer-bands", preset_values);
        }
    }

    pub fn equalizer_change_preset(&mut self, chosen_preset: usize) {
        self.ui.selected_preset_popup_index = chosen_preset;
        let eq_bands = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_EQUALIZER_VALUES_KEY)
            .get(chosen_preset)
            .cloned();
        let eq_preamp = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_EQUALIZER_PREAMP_VALUES_KEY)
            .get(chosen_preset)
            .and_then(|s| s.trim().parse::<f32>().ok())
            .unwrap_or(0.0);
        let eq_preset = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_EQUALIZER_PROFILE_NAMES_KEY)
            .get(chosen_preset)
            .cloned();

        if let Some(aout) = self.audio_output.as_mut() {
            if let Some(bands) = eq_bands {
                aout.var_set_string("equalizer-bands", bands);
            }
            aout.var_set_float("equalizer-preamp", eq_preamp);
            if let Some(preset) = eq_preset {
                aout.var_set_string("equalizer-preset", preset);
            }
        }

        self.ui.equalizer_preamp_slider = eq_preamp;
        self.set_band_slider_values_for_preset(chosen_preset);
    }

    pub fn equalizer_preamp_slider_updated(&mut self, preamp: f32) {
        self.ui.equalizer_preamp_slider = preamp;
        if let Some(aout) = self.audio_output.as_mut() {
            aout.var_set_float("equalizer-preamp", preamp);
        }
    }

    pub fn equalizer_two_pass(&mut self, two_pass: bool) {
        self.ui.equalizer_two_pass = two_pass;
        if let Some(aout) = self.audio_output.as_mut() {
            aout.var_set_bool("equalizer-2pass", two_pass);
        }
    }

    /// Saves the current equalizer sliders and preamp as a new preset (`addPresetAction:`).
    pub fn add_preset_action(&mut self, confirmed: bool, resulting_text: &str) -> bool {
        if !confirmed || resulting_text.is_empty() {
            return false;
        }

        let mut values = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_EQUALIZER_VALUES_KEY)
            .to_vec();
        values.push(self.generate_preset_string());
        self.defaults
            .set_string_array(VLC_AUDIO_EFFECTS_EQUALIZER_VALUES_KEY, values);

        let mut titles = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_EQUALIZER_PROFILE_TITLES_KEY)
            .to_vec();
        titles.push(resulting_text.to_string());
        self.defaults
            .set_string_array(VLC_AUDIO_EFFECTS_EQUALIZER_PROFILE_TITLES_KEY, titles);

        let mut preamps = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_EQUALIZER_PREAMP_VALUES_KEY)
            .to_vec();
        preamps.push(format!("{:.1}", self.ui.equalizer_preamp_slider));
        self.defaults
            .set_string_array(VLC_AUDIO_EFFECTS_EQUALIZER_PREAMP_VALUES_KEY, preamps);

        let mut names = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_EQUALIZER_PROFILE_NAMES_KEY)
            .to_vec();
        names.push(resulting_text.to_string());
        self.defaults
            .set_string_array(VLC_AUDIO_EFFECTS_EQUALIZER_PROFILE_NAMES_KEY, names);

        if let Some(aout) = self.audio_output.as_mut() {
            aout.var_set_string("equalizer-preset", resulting_text);
        }

        self.update_preset_selector();
        true
    }

    /// Removes the selected equalizer preset (`deletePresetAction:`).
    pub fn delete_preset_action(&mut self, confirmed: bool, selected_index: usize) -> VlcResult<bool> {
        if !confirmed {
            return Ok(false);
        }

        let mut values = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_EQUALIZER_VALUES_KEY)
            .to_vec();
        let mut titles = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_EQUALIZER_PROFILE_TITLES_KEY)
            .to_vec();
        let mut preamps = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_EQUALIZER_PREAMP_VALUES_KEY)
            .to_vec();
        let mut names = self
            .defaults
            .string_array(VLC_AUDIO_EFFECTS_EQUALIZER_PROFILE_NAMES_KEY)
            .to_vec();

        if selected_index >= values.len()
            || selected_index >= titles.len()
            || selected_index >= preamps.len()
            || selected_index >= names.len()
        {
            return Err(VlcError::InvalidArg(format!(
                "preset index {selected_index} out of bounds"
            )));
        }

        values.remove(selected_index);
        titles.remove(selected_index);
        preamps.remove(selected_index);
        names.remove(selected_index);

        self.defaults
            .set_string_array(VLC_AUDIO_EFFECTS_EQUALIZER_VALUES_KEY, values);
        self.defaults
            .set_string_array(VLC_AUDIO_EFFECTS_EQUALIZER_PROFILE_TITLES_KEY, titles);
        self.defaults
            .set_string_array(VLC_AUDIO_EFFECTS_EQUALIZER_PREAMP_VALUES_KEY, preamps);
        self.defaults
            .set_string_array(VLC_AUDIO_EFFECTS_EQUALIZER_PROFILE_NAMES_KEY, names);

        self.update_preset_selector();
        Ok(true)
    }

    /// Synchronizes Compressor UI state from `audio_output` (`resetCompressor`).
    pub fn reset_compressor(&mut self) {
        let Some(aout) = self.audio_output.as_mut() else {
            return;
        };

        let enabled = aout.has_filter(AudioFilterKind::Compressor.as_vlc_name());
        self.ui.compressor_view_enabled = enabled;
        self.ui.compressor_enabled = enabled;

        let bands = [
            CompressorBand::RmsPeak,
            CompressorBand::Attack,
            CompressorBand::Release,
            CompressorBand::Threshold,
            CompressorBand::Ratio,
            CompressorBand::Knee,
            CompressorBand::MakeupGain,
        ];

        for (idx, band) in bands.into_iter().enumerate() {
            let val = aout.var_create_get_float(band.property_name());
            self.ui.compressor_band_sliders[idx] = val;
            self.ui.compressor_band_fields[idx] = band.format_value(val);
        }
    }

    /// Restores default Compressor parameters (`resetCompressorValues:`).
    pub fn reset_compressor_values(&mut self) {
        if let Some(aout) = self.audio_output.as_mut() {
            aout.var_set_float("compressor-rms-peak", DEFAULT_COMPRESSOR_RMS_PEAK);
            aout.var_set_float("compressor-attack", DEFAULT_COMPRESSOR_ATTACK);
            aout.var_set_float("compressor-release", DEFAULT_COMPRESSOR_RELEASE);
            aout.var_set_float("compressor-threshold", DEFAULT_COMPRESSOR_THRESHOLD);
            aout.var_set_float("compressor-ratio", DEFAULT_COMPRESSOR_RATIO);
            aout.var_set_float("compressor-knee", DEFAULT_COMPRESSOR_KNEE);
            aout.var_set_float("compressor-makeup-gain", DEFAULT_COMPRESSOR_MAKEUP_GAIN);
        }
        self.reset_compressor();
    }

    pub fn compressor_enable(&mut self, enabled: bool) {
        self.ui.compressor_view_enabled = enabled;
        self.ui.compressor_enabled = enabled;
        if let Some(aout) = self.audio_output.as_mut() {
            aout.enable_filter(AudioFilterKind::Compressor.as_vlc_name(), enabled);
        }
    }

    pub fn compressor_slider_updated(&mut self, band: CompressorBand, value: f32) {
        if let Some(aout) = self.audio_output.as_mut() {
            aout.var_set_float(band.property_name(), value);
        }
        let idx = (band as usize) - 1;
        self.ui.compressor_band_sliders[idx] = value;
        self.ui.compressor_band_fields[idx] = band.format_value(value);
    }

    /// Synchronizes Spatializer UI state from `audio_output` (`resetSpatializer`).
    pub fn reset_spatializer(&mut self) {
        let Some(aout) = self.audio_output.as_mut() else {
            return;
        };

        let enabled = aout.has_filter(AudioFilterKind::Spatializer.as_vlc_name());
        self.ui.spatializer_view_enabled = enabled;
        self.ui.spatializer_enabled = enabled;

        let bands = [
            SpatializerBand::RoomSize,
            SpatializerBand::Width,
            SpatializerBand::Wet,
            SpatializerBand::Dry,
            SpatializerBand::Damp,
        ];

        for (idx, band) in bands.into_iter().enumerate() {
            let slider_val = aout.var_create_get_float(band.property_name()) * 10.0;
            self.ui.spatializer_band_sliders[idx] = slider_val;
            self.ui.spatializer_band_fields[idx] = SpatializerBand::format_slider_value(slider_val);
        }
    }

    /// Restores default Spatializer parameters (`resetSpatializerValues:`).
    pub fn reset_spatializer_values(&mut self) {
        if let Some(aout) = self.audio_output.as_mut() {
            aout.var_set_float("spatializer-roomsize", DEFAULT_SPATIALIZER_ROOMSIZE);
            aout.var_set_float("spatializer-width", DEFAULT_SPATIALIZER_WIDTH);
            aout.var_set_float("spatializer-wet", DEFAULT_SPATIALIZER_WET);
            aout.var_set_float("spatializer-dry", DEFAULT_SPATIALIZER_DRY);
            aout.var_set_float("spatializer-damp", DEFAULT_SPATIALIZER_DAMP);
        }
        self.reset_spatializer();
    }

    pub fn spatializer_enable(&mut self, enabled: bool) {
        self.ui.spatializer_view_enabled = enabled;
        self.ui.spatializer_enabled = enabled;
        if let Some(aout) = self.audio_output.as_mut() {
            aout.enable_filter(AudioFilterKind::Spatializer.as_vlc_name(), enabled);
        }
    }

    pub fn spatializer_slider_updated(&mut self, band: SpatializerBand, slider_value: f32) {
        if let Some(aout) = self.audio_output.as_mut() {
            aout.var_set_float(band.property_name(), slider_value / 10.0);
        }
        let idx = (band as usize) - 1;
        self.ui.spatializer_band_sliders[idx] = slider_value;
        self.ui.spatializer_band_fields[idx] = SpatializerBand::format_slider_value(slider_value);
    }

    /// Synchronizes Filter tab UI state from `audio_output` (`resetAudioFilters`).
    pub fn reset_audio_filters(&mut self) {
        let Some(aout) = self.audio_output.as_mut() else {
            return;
        };

        self.ui.filter_headphone_checked =
            aout.has_filter(AudioFilterKind::Headphone.as_vlc_name());
        self.ui.filter_karaoke_checked = aout.has_filter(AudioFilterKind::Karaoke.as_vlc_name());
        self.ui.filter_scaletempo_checked =
            aout.has_filter(AudioFilterKind::ScaleTempo.as_vlc_name());
        self.ui.filter_stereo_enhancer_checked =
            aout.has_filter(AudioFilterKind::StereoWiden.as_vlc_name());
        let enable_normvol = aout.has_filter(AudioFilterKind::NormVol.as_vlc_name());

        self.ui.filter_norm_level_enabled = enable_normvol;
        self.ui.filter_norm_level_checked = enable_normvol;
        self.ui.filter_norm_level_slider = aout.var_create_get_float("norm-max-level");
    }

    pub fn filter_enable_headphone_virt(&mut self, enabled: bool) {
        self.ui.filter_headphone_checked = enabled;
        if let Some(aout) = self.audio_output.as_mut() {
            aout.enable_filter(AudioFilterKind::Headphone.as_vlc_name(), enabled);
        }
    }

    pub fn filter_enable_volume_norm(&mut self, enabled: bool) {
        self.ui.filter_norm_level_checked = enabled;
        self.ui.filter_norm_level_enabled = enabled;
        if let Some(aout) = self.audio_output.as_mut() {
            aout.enable_filter(AudioFilterKind::NormVol.as_vlc_name(), enabled);
        }
    }

    pub fn filter_volume_norm_slider_updated(&mut self, value: f32) {
        self.ui.filter_norm_level_slider = value;
        if let Some(aout) = self.audio_output.as_mut() {
            aout.var_set_float("norm-max-level", value);
        }
    }

    pub fn filter_enable_karaoke(&mut self, enabled: bool) {
        self.ui.filter_karaoke_checked = enabled;
        if let Some(aout) = self.audio_output.as_mut() {
            aout.enable_filter(AudioFilterKind::Karaoke.as_vlc_name(), enabled);
        }
    }

    pub fn filter_enable_scale_tempo(&mut self, enabled: bool) {
        self.ui.filter_scaletempo_checked = enabled;
        if let Some(aout) = self.audio_output.as_mut() {
            aout.enable_filter(AudioFilterKind::ScaleTempo.as_vlc_name(), enabled);
        }
    }

    pub fn filter_enable_stereo_enhancer(&mut self, enabled: bool) {
        self.ui.filter_stereo_enhancer_checked = enabled;
        if let Some(aout) = self.audio_output.as_mut() {
            aout.enable_filter(AudioFilterKind::StereoWiden.as_vlc_name(), enabled);
        }
    }

    /// Synchronizes Advanced tab UI state from `audio_output` (`resetAdvanced`).
    pub fn reset_advanced(&mut self) {
        let Some(aout) = self.audio_output.as_mut() else {
            return;
        };

        let enable_pitch = aout.has_filter(AudioFilterKind::ScaleTempoPitch.as_vlc_name());
        let enable_pan = aout.has_filter(AudioFilterKind::StereoPan.as_vlc_name());

        self.ui.advanced_pitch_checked = enable_pitch;
        self.ui.advanced_pitch_slider_enabled = enable_pitch;
        self.ui.advanced_pitch_text_color = if enable_pitch {
            TextColorState::ControlText
        } else {
            TextColorState::DisabledControlText
        };

        let pitch_value = aout.var_create_get_float("pitch-shift");
        self.ui.advanced_pitch_slider = pitch_value * 4.0;
        self.ui.advanced_pitch_text = format!("{pitch_value:.1} semitones");

        self.ui.advanced_stereo_pan_checked = enable_pan;
        self.ui.advanced_stereo_pan_slider_enabled = enable_pan;
        self.ui.advanced_stereo_pan_text_color = if enable_pan {
            TextColorState::ControlText
        } else {
            TextColorState::DisabledControlText
        };

        let pan_value = aout.var_create_get_float("pan-control");
        self.ui.advanced_stereo_pan_slider = pan_value * 10.0;
        self.ui.advanced_stereo_pan_text = format!("{pan_value:.1}");
    }

    /// Restores default Advanced parameters (`resetAdvancedValues:`).
    pub fn reset_advanced_values(&mut self) {
        if let Some(aout) = self.audio_output.as_mut() {
            aout.var_set_float("pitch-shift", DEFAULT_PITCH_SHIFT);
            aout.var_set_float("pan-control", DEFAULT_PAN_CONTROL);
        }
        self.reset_advanced();
    }

    pub fn advanced_pitch_slider_updated(&mut self, slider_value: f32) {
        let value = slider_value * 0.25;
        if let Some(aout) = self.audio_output.as_mut() {
            aout.var_set_float("pitch-shift", value);
        }
        self.ui.advanced_pitch_slider = slider_value;
        self.ui.advanced_pitch_text = format!("{value:.1} semitones");
    }

    pub fn advanced_stereo_pan_slider_updated(&mut self, slider_value: f32) {
        let value = slider_value * 0.1;
        if let Some(aout) = self.audio_output.as_mut() {
            aout.var_set_float("pan-control", value);
        }
        self.ui.advanced_stereo_pan_slider = slider_value;
        self.ui.advanced_stereo_pan_text = format!("{value:.1}");
    }

    pub fn advanced_enable_pitch_action(&mut self, new_state: bool) {
        self.ui.advanced_pitch_checked = new_state;
        self.ui.advanced_pitch_text_color = if new_state {
            TextColorState::ControlText
        } else {
            TextColorState::DisabledControlText
        };
        self.ui.advanced_pitch_slider_enabled = new_state;
        if let Some(aout) = self.audio_output.as_mut() {
            aout.enable_filter(AudioFilterKind::ScaleTempoPitch.as_vlc_name(), new_state);
        }
    }

    pub fn advanced_enable_stereo_pan_action(&mut self, new_state: bool) {
        self.ui.advanced_stereo_pan_checked = new_state;
        self.ui.advanced_stereo_pan_text_color = if new_state {
            TextColorState::ControlText
        } else {
            TextColorState::DisabledControlText
        };
        self.ui.advanced_stereo_pan_slider_enabled = new_state;
        if let Some(aout) = self.audio_output.as_mut() {
            aout.enable_filter(AudioFilterKind::StereoPan.as_vlc_name(), new_state);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_profile_string_roundtrips_and_matches_upstream_prefix() {
        let default_str = VlcAudioEffectsWindowController::default_profile_string();
        assert!(default_str.starts_with("ZmxhdA==;;0.000000;25.000000;100.000000;-11.000000;8.000000;2.500000;7.000000;0.850000;1.000000;0.400000;0.500000;0.500000;2.000000;0;0.000000;0.500000"));

        let parsed = AudioEffectsProfile::parse(&default_str).expect("valid default profile");
        assert_eq!(parsed.equalizer_preset, "flat");
        assert_eq!(parsed.audio_filters, "");
        assert!((parsed.compressor_attack - 25.0).abs() < 1e-6);
        assert!((parsed.spatializer_roomsize - 0.85).abs() < 1e-6);
        assert!(!parsed.equalizer_2pass);
        assert_eq!(parsed.to_profile_string(), default_str);
    }

    #[test]
    fn legacy_16_field_profile_uses_default_pitch_and_pan() {
        let legacy = "cm9jaw==;ZXF1YWxpemVy;0.0;25.0;100.0;-11.0;8.0;2.5;7.0;0.85;1.0;0.4;0.5;0.5;2.0;1";
        let parsed = AudioEffectsProfile::parse(legacy).expect("valid 16-field profile");
        assert_eq!(parsed.equalizer_preset, "rock");
        assert_eq!(parsed.audio_filters, "equalizer");
        assert!(parsed.equalizer_2pass);
        assert_eq!(parsed.pitch_shift, 0.0);
        assert_eq!(parsed.pan_control, 0.5);
    }

    #[test]
    fn profile_lifecycle_duplicate_switch_and_remove() {
        let mut ctrl = VlcAudioEffectsWindowController::new();
        ctrl.window_did_load();

        ctrl.compressor_enable(true);
        ctrl.compressor_slider_updated(CompressorBand::Attack, 42.5);
        assert_eq!(ctrl.ui.compressor_band_fields[1], "42.5 ms");

        // Duplicate name ("Default") must trigger alert and reject
        assert!(!ctrl.add_audio_effects_profile(true, "Default").unwrap());
        assert!(ctrl.ui.last_alert.is_some());

        // Adding a unique profile succeeds and becomes active
        assert!(ctrl.add_audio_effects_profile(true, "Studio").unwrap());
        assert_eq!(ctrl.current_profile_index(), 1);
        assert_eq!(ctrl.non_default_profile_names(), vec!["Studio"]);

        // Switching back to Default restores default attack (25.0 ms)
        ctrl.profile_selector_action(0).unwrap();
        assert_eq!(ctrl.current_profile_index(), 0);
        assert_eq!(ctrl.ui.compressor_band_fields[1], "25.0 ms");
        assert!(!ctrl.ui.compressor_enabled);

        // Removing the custom profile cleans up defaults
        assert!(ctrl.remove_audio_effects_profile(true, 0).unwrap());
        assert!(ctrl.non_default_profile_names().is_empty());
    }

    #[test]
    fn equalizer_spatializer_and_advanced_scaling_and_terminate_autosave() {
        let mut ctrl = VlcAudioEffectsWindowController::new();
        ctrl.window_did_load();

        // Spatializer divides slider by 10.0 on write and multiplies by 10.0 on reset
        ctrl.spatializer_slider_updated(SpatializerBand::RoomSize, 8.5);
        assert_eq!(ctrl.ui.spatializer_band_fields[0], "8.5");
        let room = ctrl
            .audio_output
            .as_ref()
            .unwrap()
            .var_inherit_float("spatializer-roomsize");
        assert!((room - 0.85).abs() < 1e-6);

        // Advanced pitch scales by 0.25 and pan scales by 0.1
        ctrl.advanced_enable_pitch_action(true);
        ctrl.advanced_pitch_slider_updated(8.0);
        assert_eq!(ctrl.ui.advanced_pitch_text, "2.0 semitones");
        ctrl.advanced_stereo_pan_slider_updated(7.0);
        assert_eq!(ctrl.ui.advanced_stereo_pan_text, "0.7");

        // Auto-save custom profile at terminate when index == 0 and apply_profile_on_startup is true
        ctrl.apply_profile_checkbox_changed(true);
        ctrl.save_current_profile_at_terminate();
        assert_eq!(ctrl.current_profile_index(), 1);
        assert_eq!(ctrl.non_default_profile_names(), vec!["Custom000"]);
    }
}
