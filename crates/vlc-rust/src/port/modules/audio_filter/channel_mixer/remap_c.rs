//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/channel_mixer/remap.c`.
//!
//! Upstream provenance:
//! - File: `modules/audio_filter/channel_mixer/remap.c` ("simple channel remapper plug-in")
//! - Copyright (C) 2011 VLC authors and VideoLAN
//! - Authors: Cheng Sun <chengsun9@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module remaps, drops, copies, or mixes/normalizes PCM audio channels
//! (`U8`, `S16N`, `S32N`, `FL32`, `FL64`) according to per-channel mapping options
//! and canonicalizes the resulting VLC physical channel layout.

use crate::prelude::*;

/// Physical audio channel bitmask (`vlc_channel_mask`).
pub type VlcChannelMask = u32;

/// Maximum number of mapped physical channels (`AOUT_CHAN_MAX` in `vlc_es.h`).
pub const AOUT_CHAN_MAX: usize = 15;

// Values available for audio channels (`vlc_es.h`).
pub const AOUT_CHAN_FRONT_CENTER: VlcChannelMask = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: VlcChannelMask = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: VlcChannelMask = 1 << 2;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: VlcChannelMask = 1 << 3;
pub const AOUT_CHAN_REARCENTER: VlcChannelMask = 1 << 4;
pub const AOUT_CHAN_REARLEFT: VlcChannelMask = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: VlcChannelMask = 1 << 6;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: VlcChannelMask = 1 << 7;
pub const AOUT_CHAN_SIDE_LEFT: VlcChannelMask = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: VlcChannelMask = 1 << 9;
pub const AOUT_CHAN_TOP_CENTER: VlcChannelMask = 1 << 10;
pub const AOUT_CHAN_TOP_FRONT_CENTER: VlcChannelMask = 1 << 11;
pub const AOUT_CHAN_FRONT_LFE_LEFT: VlcChannelMask = 1 << 12;
pub const AOUT_CHAN_TOP_FRONT_LEFT: VlcChannelMask = 1 << 13;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: VlcChannelMask = 1 << 14;

pub const AOUT_CHAN_LEFT: VlcChannelMask = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: VlcChannelMask = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: VlcChannelMask = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: VlcChannelMask = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: VlcChannelMask = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: VlcChannelMask = AOUT_CHAN_FRONT_LFE_LEFT;

pub const AOUT_CHANS_MONO: VlcChannelMask = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_FRONT: VlcChannelMask = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: VlcChannelMask = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: VlcChannelMask = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_CENTER: VlcChannelMask = AOUT_CHAN_CENTER | AOUT_CHAN_REARCENTER;

pub const AOUT_CHANS_1_0_1: VlcChannelMask = AOUT_CHAN_CENTER | AOUT_CHAN_LFE;
pub const AOUT_CHANS_STEREO: VlcChannelMask = AOUT_CHANS_2_0;
pub const AOUT_CHANS_2_0: VlcChannelMask = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_2_1: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_LFE;
pub const AOUT_CHANS_3_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_3_1: VlcChannelMask = AOUT_CHANS_3_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_4_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_4_1: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_5_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: VlcChannelMask = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_7_0: VlcChannelMask = AOUT_CHANS_6_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_7_1: VlcChannelMask = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;

pub const AOUT_CHANS_4_0_MIDDLE: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_4_1_MIDDLE: VlcChannelMask = AOUT_CHANS_4_0_MIDDLE | AOUT_CHAN_LFE;
pub const AOUT_CHANS_5_0_MIDDLE: VlcChannelMask = AOUT_CHANS_4_0_MIDDLE | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1_MIDDLE: VlcChannelMask = AOUT_CHANS_5_0_MIDDLE | AOUT_CHAN_LFE;
pub const AOUT_CHANS_3_0_BACK: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_3_1_BACK: VlcChannelMask = AOUT_CHANS_2_1 | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_4_0_BACK: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_CENTER;
pub const AOUT_CHANS_4_1_BACK: VlcChannelMask = AOUT_CHANS_3_1 | AOUT_CHAN_REARCENTER;

// Audio sample format FourCCs (`vlc_fourcc.h`).
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");

#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64B;

#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64L;

/// Configuration key prefix (`REMAP_CFG`).
pub const REMAP_CFG: &str = "aout-remap-";

/// Number of remappable channels supported by this filter.
pub const REMAP_CHANNEL_COUNT: usize = 9;

/// WG4 channel order table for the 9 remappable channels (`pi_vlc_chan_order_wg4`),
/// zero-terminated and aligned with `CHANNEL_WG4IDX`.
pub const PI_VLC_CHAN_ORDER_WG4: [VlcChannelMask; REMAP_CHANNEL_COUNT + 1] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    0,
];

/// `pi_vlc_chan_order_wg4` channel indices in the order of `CHANNEL_NAME`.
pub const CHANNEL_WG4IDX: [u8; REMAP_CHANNEL_COUNT] = [0, 7, 1, 4, 6, 5, 2, 3, 8];

/// Option list values for channel selection (`channel_idx`).
pub const CHANNEL_IDX: [i32; REMAP_CHANNEL_COUNT] = [0, 1, 2, 3, 4, 5, 6, 7, 8];

/// VLC configuration option names (`channel_name`).
pub const CHANNEL_NAME: [&str; REMAP_CHANNEL_COUNT] = [
    "aout-remap-channel-left",
    "aout-remap-channel-center",
    "aout-remap-channel-right",
    "aout-remap-channel-rearleft",
    "aout-remap-channel-rearcenter",
    "aout-remap-channel-rearright",
    "aout-remap-channel-middleleft",
    "aout-remap-channel-middleright",
    "aout-remap-channel-lfe",
];

/// Human-readable channel descriptions (`channel_desc`).
pub const CHANNEL_DESC: [&str; REMAP_CHANNEL_COUNT] = [
    "Left",
    "Center",
    "Right",
    "Rear left",
    "Rear center",
    "Rear right",
    "Side left",
    "Side right",
    "Low-frequency effects",
];

/// Channel bitmask corresponding to each index in `CHANNEL_NAME` (`channel_flag`).
pub const CHANNEL_FLAG: [VlcChannelMask; REMAP_CHANNEL_COUNT] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_LFE,
];

/// Canonical output channel layouts (`valid_channels`, taken from `aout_FormatPrintChannels`).
pub const VALID_CHANNELS: [VlcChannelMask; 22] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_CENTER,
    AOUT_CHANS_2_0,
    AOUT_CHANS_3_0,
    AOUT_CHANS_3_0_BACK,
    AOUT_CHANS_4_0_BACK,
    AOUT_CHANS_4_0,
    AOUT_CHANS_4_0_MIDDLE,
    AOUT_CHANS_5_0,
    AOUT_CHANS_5_0_MIDDLE,
    AOUT_CHANS_1_0_1,
    AOUT_CHANS_2_1,
    AOUT_CHANS_3_1,
    AOUT_CHANS_3_1_BACK,
    AOUT_CHANS_4_1_BACK,
    AOUT_CHANS_4_1,
    AOUT_CHANS_4_1_MIDDLE,
    AOUT_CHANS_5_1,
    AOUT_CHANS_5_1_MIDDLE,
    AOUT_CHANS_7_0,
    AOUT_CHANS_7_1,
];

/// Audio sample format descriptor (`audio_format_t` / `audio_sample_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: VlcChannelMask,
    pub channels: u8,
    pub bits_per_sample: u32,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
}

impl Default for AudioSampleFormat {
    fn default() -> Self {
        Self {
            format: VlcFourcc::default(),
            rate: 0,
            physical_channels: 0,
            channels: 0,
            bits_per_sample: 0,
            bytes_per_frame: 0,
            frame_length: 0,
        }
    }
}

impl AudioSampleFormat {
    /// Creates and prepares a linear PCM `AudioSampleFormat` from codec, sample rate, and channel mask.
    pub fn new(format: VlcFourcc, rate: u32, physical_channels: VlcChannelMask) -> Self {
        let mut fmt = Self {
            format,
            rate,
            physical_channels,
            channels: physical_channels.count_ones() as u8,
            bits_per_sample: 0,
            bytes_per_frame: 0,
            frame_length: 0,
        };
        fmt.prepare();
        fmt
    }

    /// Computes `channels`, `bits_per_sample`, `bytes_per_frame`, and `frame_length`
    /// matching VLC's `aout_FormatPrepare`.
    pub fn prepare(&mut self) {
        let ch = self.physical_channels.count_ones();
        if ch > 0 {
            self.channels = ch as u8;
        }
        self.bits_per_sample = bits_per_sample(self.format);
        if self.bits_per_sample > 0 {
            self.bytes_per_frame = (self.bits_per_sample / 8) * u32::from(self.channels);
            self.frame_length = 1;
        }
    }
}

/// Returns bits per sample for supported linear PCM codecs (`aout_BitsPerSample`).
pub const fn bits_per_sample(format: VlcFourcc) -> u32 {
    if format.0 == VLC_CODEC_U8.0 {
        8
    } else if format.0 == VLC_CODEC_S16L.0 || format.0 == VLC_CODEC_S16B.0 {
        16
    } else if format.0 == VLC_CODEC_S32L.0
        || format.0 == VLC_CODEC_S32B.0
        || format.0 == VLC_CODEC_F32L.0
        || format.0 == VLC_CODEC_F32B.0
    {
        32
    } else if format.0 == VLC_CODEC_F64L.0 || format.0 == VLC_CODEC_F64B.0 {
        64
    } else {
        0
    }
}

/// Returns a human-readable layout label matching `aout_FormatPrintChannels`.
pub const fn format_print_channels(physical_channels: VlcChannelMask) -> &'static str {
    match physical_channels {
        AOUT_CHAN_LEFT => "Left",
        AOUT_CHAN_RIGHT => "Right",
        AOUT_CHAN_CENTER => "Mono",
        AOUT_CHANS_2_0 => "Stereo",
        AOUT_CHANS_3_0 => "3F",
        AOUT_CHANS_3_0_BACK => "2F1R",
        AOUT_CHANS_4_0_BACK => "3F1R",
        AOUT_CHANS_4_0 => "2F2R",
        AOUT_CHANS_4_0_MIDDLE => "2F2M",
        AOUT_CHANS_5_0 => "3F2R",
        AOUT_CHANS_5_0_MIDDLE => "3F2M",
        AOUT_CHANS_1_0_1 => "Mono/LFE",
        AOUT_CHANS_2_1 => "Stereo/LFE",
        AOUT_CHANS_3_1 => "3F/LFE",
        AOUT_CHANS_3_1_BACK => "2F1R/LFE",
        AOUT_CHANS_4_1_BACK => "3F1R/LFE",
        AOUT_CHANS_4_1 => "2F2R/LFE",
        AOUT_CHANS_4_1_MIDDLE => "2F2M/LFE",
        AOUT_CHANS_5_1 => "3F2R/LFE",
        AOUT_CHANS_5_1_MIDDLE => "3F2M/LFE",
        AOUT_CHANS_7_0 => "3F2M2R",
        AOUT_CHANS_7_1 => "3F2M2R/LFE",
        _ => "Unknown",
    }
}

/// Canonicalizes an arbitrary output channel mask to the smallest matching entry in `VALID_CHANNELS`.
///
/// Mirrors `CanonicaliseChannels` in `remap.c`.
pub fn canonicalise_channels(physical_channels: VlcChannelMask) -> VlcResult<VlcChannelMask> {
    for &valid in &VALID_CHANNELS {
        if (physical_channels & !valid) == 0 {
            return Ok(valid);
        }
    }
    Err(VlcError::Generic(format!(
        "unsupported output channel mask: 0x{physical_channels:x}"
    )))
}

/// Remapping kernel variant selected by sample format and whether multiple inputs mix into one output.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RemapKind {
    CopyU8,
    CopyS16N,
    CopyS32N,
    CopyFl32,
    CopyFl64,
    AddU8,
    AddS16N,
    AddS32N,
    AddFl32,
    AddFl64,
}

/// Selects the remap kernel for `format` and mixing mode `b_add` (`GetRemapFun`).
pub const fn get_remap_fun(format: VlcFourcc, b_add: bool) -> Option<RemapKind> {
    if b_add {
        if format.0 == VLC_CODEC_U8.0 {
            Some(RemapKind::AddU8)
        } else if format.0 == VLC_CODEC_S16N.0 {
            Some(RemapKind::AddS16N)
        } else if format.0 == VLC_CODEC_S32N.0 {
            Some(RemapKind::AddS32N)
        } else if format.0 == VLC_CODEC_FL32.0 {
            Some(RemapKind::AddFl32)
        } else if format.0 == VLC_CODEC_FL64.0 {
            Some(RemapKind::AddFl64)
        } else {
            None
        }
    } else if format.0 == VLC_CODEC_U8.0 {
        Some(RemapKind::CopyU8)
    } else if format.0 == VLC_CODEC_S16N.0 {
        Some(RemapKind::CopyS16N)
    } else if format.0 == VLC_CODEC_S32N.0 {
        Some(RemapKind::CopyS32N)
    } else if format.0 == VLC_CODEC_FL32.0 {
        Some(RemapKind::CopyFl32)
    } else if format.0 == VLC_CODEC_FL64.0 {
        Some(RemapKind::CopyFl64)
    } else {
        None
    }
}

/// User configuration options for the channel remapper (`aout-remap-*`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RemapConfig {
    /// Target channel index (`0..9`) for each input channel in `CHANNEL_NAME` order,
    /// or negative to drop the channel. Defaults to identity `[0, 1, 2, 3, 4, 5, 6, 7, 8]`.
    pub channel_map: [i64; REMAP_CHANNEL_COUNT],
    /// When mapping multiple input channels to one output channel, divide by input count.
    pub normalize: bool,
}

impl Default for RemapConfig {
    fn default() -> Self {
        Self {
            channel_map: [0, 1, 2, 3, 4, 5, 6, 7, 8],
            normalize: true,
        }
    }
}

impl RemapConfig {
    /// Parses VLC-style option pairs (`aout-remap-channel-*` / `channel-*` and `aout-remap-normalize` / `normalize`).
    pub fn from_options<'a, I>(options: I) -> VlcResult<Self>
    where
        I: IntoIterator<Item = (&'a str, &'a VlcValue)>,
    {
        let mut cfg = Self::default();
        for (raw_key, val) in options {
            let key = raw_key.strip_prefix(REMAP_CFG).unwrap_or(raw_key);
            if key == "normalize" {
                match val {
                    VlcValue::Bool(b) => cfg.normalize = *b,
                    VlcValue::Int(i) => cfg.normalize = *i != 0,
                    _ => return Err(VlcError::BadVar),
                }
                continue;
            }
            if let Some(idx) = CHANNEL_NAME
                .iter()
                .position(|name| name.strip_prefix(REMAP_CFG).unwrap_or(name) == key)
            {
                match val {
                    VlcValue::Int(v) => cfg.channel_map[idx] = *v,
                    _ => return Err(VlcError::BadVar),
                }
            }
        }
        Ok(cfg)
    }
}

/// Internal filter state (`filter_sys_t` in `remap.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FilterSys {
    pub remap_kind: RemapKind,
    pub nb_in_ch: [i32; AOUT_CHAN_MAX],
    pub map_ch: [i8; AOUT_CHAN_MAX],
    pub b_normalize: bool,
}

/// Channel remapper audio filter instance (`filter_t` + `filter_sys_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RemapFilter {
    pub fmt_in: AudioSampleFormat,
    pub fmt_out: AudioSampleFormat,
    pub sys: FilterSys,
}

impl RemapFilter {
    /// Opens and configures a channel remapper filter (`OpenFilter`).
    pub fn open(fmt_in: AudioSampleFormat, config: &RemapConfig) -> VlcResult<Self> {
        let nb_in_channels = usize::from(fmt_in.channels);
        if nb_in_channels > AOUT_CHAN_MAX {
            return Err(VlcError::Generic(format!(
                "unsupported channel count: {nb_in_channels}"
            )));
        }

        let mut output_physical: VlcChannelMask = 0;
        let mut pi_map_ch = [-1_i8; AOUT_CHAN_MAX];

        let mut wg4_i: usize = 0;
        for in_ch in 0..nb_in_channels {
            while wg4_i < PI_VLC_CHAN_ORDER_WG4.len()
                && PI_VLC_CHAN_ORDER_WG4[wg4_i] != 0
                && (fmt_in.physical_channels & PI_VLC_CHAN_ORDER_WG4[wg4_i]) == 0
            {
                wg4_i += 1;
            }
            if wg4_i >= PI_VLC_CHAN_ORDER_WG4.len() || PI_VLC_CHAN_ORDER_WG4[wg4_i] == 0 {
                return Err(VlcError::Generic("unsupported channel mask".to_string()));
            }
            if wg4_i >= CHANNEL_WG4IDX.len() {
                return Err(VlcError::Generic(format!(
                    "Channel mask cannot be remapped {:x}",
                    fmt_in.physical_channels
                )));
            }

            let chnidx = CHANNEL_WG4IDX
                .iter()
                .position(|&x| usize::from(x) == wg4_i)
                .ok_or_else(|| VlcError::Generic("channel index lookup failed".to_string()))?;

            let val = config.channel_map[chnidx];
            if val >= 0 && (val as usize) >= CHANNEL_WG4IDX.len() {
                return Err(VlcError::Generic("invalid channel index".to_string()));
            }
            if val < 0 {
                pi_map_ch[in_ch] = -1;
            } else {
                let out_idx = val as usize;
                pi_map_ch[in_ch] = CHANNEL_WG4IDX[out_idx] as i8;
                output_physical |= CHANNEL_FLAG[out_idx];
            }

            wg4_i += 1;
        }

        output_physical = canonicalise_channels(output_physical)?;
        let out_channels = output_physical.count_ones() as usize;
        if out_channels > AOUT_CHAN_MAX {
            return Err(VlcError::Generic("too many output channels".to_string()));
        }

        let mut out_ch_sorted = [0_u8; AOUT_CHAN_MAX];
        let mut out_wg4_i: usize = 0;
        for slot in out_ch_sorted.iter_mut().take(out_channels) {
            while out_wg4_i < PI_VLC_CHAN_ORDER_WG4.len()
                && PI_VLC_CHAN_ORDER_WG4[out_wg4_i] != 0
                && (output_physical & PI_VLC_CHAN_ORDER_WG4[out_wg4_i]) == 0
            {
                out_wg4_i += 1;
            }
            if out_wg4_i >= PI_VLC_CHAN_ORDER_WG4.len() || PI_VLC_CHAN_ORDER_WG4[out_wg4_i] == 0 {
                return Err(VlcError::Generic("invalid output channel layout".to_string()));
            }
            *slot = out_wg4_i as u8;
            out_wg4_i += 1;
        }

        let mut b_multiple = false;
        let mut nb_in_ch = [0_i32; AOUT_CHAN_MAX];
        let mut map_ch = [-1_i8; AOUT_CHAN_MAX];

        for i in 0..nb_in_channels {
            let wg4_out_ch = pi_map_ch[i];
            if wg4_out_ch < 0 {
                map_ch[i] = -1;
                continue;
            }
            let out_pos = out_ch_sorted[..out_channels]
                .iter()
                .position(|&c| c == wg4_out_ch as u8)
                .ok_or_else(|| {
                    VlcError::Generic("mapped output channel missing from layout".to_string())
                })?;
            map_ch[i] = out_pos as i8;
            nb_in_ch[out_pos] += 1;
            if nb_in_ch[out_pos] > 1 {
                b_multiple = true;
            }
        }

        let remap_kind = get_remap_fun(fmt_in.format, b_multiple).ok_or_else(|| {
            VlcError::Unsupported(format!(
                "Could not decide on {} remap function",
                if b_multiple { "an add" } else { "a copy" }
            ))
        })?;

        let mut fmt_out = AudioSampleFormat {
            rate: fmt_in.rate,
            format: fmt_in.format,
            physical_channels: output_physical,
            ..AudioSampleFormat::default()
        };
        fmt_out.prepare();

        Ok(Self {
            fmt_in,
            fmt_out,
            sys: FilterSys {
                remap_kind,
                nb_in_ch,
                map_ch,
                b_normalize: config.normalize,
            },
        })
    }

    /// Remaps an input audio frame (`Remap`).
    ///
    /// Returns `None` if `frame.nb_samples == 0` or the input buffer is smaller than expected.
    pub fn filter_audio(&self, frame: VlcFrame) -> Option<VlcFrame> {
        let nb_samples = frame.nb_samples as usize;
        if nb_samples == 0 {
            return None;
        }

        let nb_in_channels = usize::from(self.fmt_in.channels);
        let nb_out_channels = usize::from(self.fmt_out.channels);
        let in_bpf = self.fmt_in.bytes_per_frame as usize;
        let out_bpf = self.fmt_out.bytes_per_frame as usize;

        let expected_in_size = nb_samples.checked_mul(in_bpf)?;
        let out_size = nb_samples.checked_mul(out_bpf)?;
        if frame.data.len() < expected_in_size || out_bpf == 0 {
            return None;
        }

        let mut out_data = vec![0_u8; out_size];
        remap_samples(
            &self.sys,
            &frame.data[..expected_in_size],
            &mut out_data,
            nb_samples,
            nb_in_channels,
            nb_out_channels,
        );

        Some(VlcFrame {
            data: out_data,
            pts: frame.pts,
            dts: frame.dts,
            length: frame.length,
            flags: 0,
            nb_samples: frame.nb_samples,
        })
    }
}

fn remap_samples(
    sys: &FilterSys,
    src: &[u8],
    dest: &mut [u8],
    nb_samples: usize,
    nb_in_channels: usize,
    nb_out_channels: usize,
) {
    match sys.remap_kind {
        RemapKind::CopyU8 => {
            remap_copy::<1>(sys, src, dest, nb_samples, nb_in_channels, nb_out_channels);
        }
        RemapKind::CopyS16N => {
            remap_copy::<2>(sys, src, dest, nb_samples, nb_in_channels, nb_out_channels);
        }
        RemapKind::CopyS32N | RemapKind::CopyFl32 => {
            remap_copy::<4>(sys, src, dest, nb_samples, nb_in_channels, nb_out_channels);
        }
        RemapKind::CopyFl64 => {
            remap_copy::<8>(sys, src, dest, nb_samples, nb_in_channels, nb_out_channels);
        }
        RemapKind::AddU8 => {
            remap_add_u8(sys, src, dest, nb_samples, nb_in_channels, nb_out_channels);
        }
        RemapKind::AddS16N => {
            remap_add_s16n(sys, src, dest, nb_samples, nb_in_channels, nb_out_channels);
        }
        RemapKind::AddS32N => {
            remap_add_s32n(sys, src, dest, nb_samples, nb_in_channels, nb_out_channels);
        }
        RemapKind::AddFl32 => {
            remap_add_fl32(sys, src, dest, nb_samples, nb_in_channels, nb_out_channels);
        }
        RemapKind::AddFl64 => {
            remap_add_fl64(sys, src, dest, nb_samples, nb_in_channels, nb_out_channels);
        }
    }
}

fn remap_copy<const SAMPLE_BYTES: usize>(
    sys: &FilterSys,
    src: &[u8],
    dest: &mut [u8],
    nb_samples: usize,
    nb_in_channels: usize,
    nb_out_channels: usize,
) {
    for sample_idx in 0..nb_samples {
        let src_frame_base = sample_idx * nb_in_channels * SAMPLE_BYTES;
        let dst_frame_base = sample_idx * nb_out_channels * SAMPLE_BYTES;
        for in_ch in 0..nb_in_channels {
            let out_ch = sys.map_ch[in_ch];
            if out_ch < 0 {
                continue;
            }
            let out_ch = out_ch as usize;
            let s = src_frame_base + in_ch * SAMPLE_BYTES;
            let d = dst_frame_base + out_ch * SAMPLE_BYTES;
            dest[d..d + SAMPLE_BYTES].copy_from_slice(&src[s..s + SAMPLE_BYTES]);
        }
    }
}

fn remap_add_u8(
    sys: &FilterSys,
    src: &[u8],
    dest: &mut [u8],
    nb_samples: usize,
    nb_in_channels: usize,
    nb_out_channels: usize,
) {
    for sample_idx in 0..nb_samples {
        let src_frame_base = sample_idx * nb_in_channels;
        let dst_frame_base = sample_idx * nb_out_channels;
        for in_ch in 0..nb_in_channels {
            let out_ch = sys.map_ch[in_ch];
            if out_ch < 0 {
                continue;
            }
            let out_ch = out_ch as usize;
            let sample = src[src_frame_base + in_ch];
            let contrib = if sys.b_normalize {
                (i32::from(sample) / sys.nb_in_ch[out_ch]) as u8
            } else {
                sample
            };
            let dst_idx = dst_frame_base + out_ch;
            dest[dst_idx] = dest[dst_idx].wrapping_add(contrib);
        }
    }
}

fn remap_add_s16n(
    sys: &FilterSys,
    src: &[u8],
    dest: &mut [u8],
    nb_samples: usize,
    nb_in_channels: usize,
    nb_out_channels: usize,
) {
    for sample_idx in 0..nb_samples {
        let src_frame_base = sample_idx * nb_in_channels * 2;
        let dst_frame_base = sample_idx * nb_out_channels * 2;
        for in_ch in 0..nb_in_channels {
            let out_ch = sys.map_ch[in_ch];
            if out_ch < 0 {
                continue;
            }
            let out_ch = out_ch as usize;
            let s = src_frame_base + in_ch * 2;
            let d = dst_frame_base + out_ch * 2;
            let sample = i16::from_ne_bytes([src[s], src[s + 1]]);
            let cur = i16::from_ne_bytes([dest[d], dest[d + 1]]);
            let contrib = if sys.b_normalize {
                (i32::from(sample) / sys.nb_in_ch[out_ch]) as i16
            } else {
                sample
            };
            let sum = cur.wrapping_add(contrib);
            dest[d..d + 2].copy_from_slice(&sum.to_ne_bytes());
        }
    }
}

fn remap_add_s32n(
    sys: &FilterSys,
    src: &[u8],
    dest: &mut [u8],
    nb_samples: usize,
    nb_in_channels: usize,
    nb_out_channels: usize,
) {
    for sample_idx in 0..nb_samples {
        let src_frame_base = sample_idx * nb_in_channels * 4;
        let dst_frame_base = sample_idx * nb_out_channels * 4;
        for in_ch in 0..nb_in_channels {
            let out_ch = sys.map_ch[in_ch];
            if out_ch < 0 {
                continue;
            }
            let out_ch = out_ch as usize;
            let s = src_frame_base + in_ch * 4;
            let d = dst_frame_base + out_ch * 4;
            let sample = i32::from_ne_bytes([src[s], src[s + 1], src[s + 2], src[s + 3]]);
            let cur = i32::from_ne_bytes([dest[d], dest[d + 1], dest[d + 2], dest[d + 3]]);
            let contrib = if sys.b_normalize {
                sample.wrapping_div(sys.nb_in_ch[out_ch])
            } else {
                sample
            };
            let sum = cur.wrapping_add(contrib);
            dest[d..d + 4].copy_from_slice(&sum.to_ne_bytes());
        }
    }
}

fn remap_add_fl32(
    sys: &FilterSys,
    src: &[u8],
    dest: &mut [u8],
    nb_samples: usize,
    nb_in_channels: usize,
    nb_out_channels: usize,
) {
    for sample_idx in 0..nb_samples {
        let src_frame_base = sample_idx * nb_in_channels * 4;
        let dst_frame_base = sample_idx * nb_out_channels * 4;
        for in_ch in 0..nb_in_channels {
            let out_ch = sys.map_ch[in_ch];
            if out_ch < 0 {
                continue;
            }
            let out_ch = out_ch as usize;
            let s = src_frame_base + in_ch * 4;
            let d = dst_frame_base + out_ch * 4;
            let sample = f32::from_ne_bytes([src[s], src[s + 1], src[s + 2], src[s + 3]]);
            let cur = f32::from_ne_bytes([dest[d], dest[d + 1], dest[d + 2], dest[d + 3]]);
            let contrib = if sys.b_normalize {
                sample / (sys.nb_in_ch[out_ch] as f32)
            } else {
                sample
            };
            let sum = cur + contrib;
            dest[d..d + 4].copy_from_slice(&sum.to_ne_bytes());
        }
    }
}

fn remap_add_fl64(
    sys: &FilterSys,
    src: &[u8],
    dest: &mut [u8],
    nb_samples: usize,
    nb_in_channels: usize,
    nb_out_channels: usize,
) {
    for sample_idx in 0..nb_samples {
        let src_frame_base = sample_idx * nb_in_channels * 8;
        let dst_frame_base = sample_idx * nb_out_channels * 8;
        for in_ch in 0..nb_in_channels {
            let out_ch = sys.map_ch[in_ch];
            if out_ch < 0 {
                continue;
            }
            let out_ch = out_ch as usize;
            let s = src_frame_base + in_ch * 8;
            let d = dst_frame_base + out_ch * 8;
            let sample = f64::from_ne_bytes([
                src[s],
                src[s + 1],
                src[s + 2],
                src[s + 3],
                src[s + 4],
                src[s + 5],
                src[s + 6],
                src[s + 7],
            ]);
            let cur = f64::from_ne_bytes([
                dest[d],
                dest[d + 1],
                dest[d + 2],
                dest[d + 3],
                dest[d + 4],
                dest[d + 5],
                dest[d + 6],
                dest[d + 7],
            ]);
            let contrib = if sys.b_normalize {
                sample / f64::from(sys.nb_in_ch[out_ch])
            } else {
                sample
            };
            let sum = cur + contrib;
            dest[d..d + 8].copy_from_slice(&sum.to_ne_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonicalise_and_swap_stereo_s16n() {
        assert_eq!(
            canonicalise_channels(AOUT_CHAN_LEFT | AOUT_CHAN_CENTER | AOUT_CHAN_LFE).unwrap(),
            AOUT_CHANS_3_1
        );

        // Swap Left (idx 0 -> 2) and Right (idx 2 -> 0) in S16N stereo.
        let mut cfg = RemapConfig::default();
        cfg.channel_map[0] = 2; // left -> right
        cfg.channel_map[2] = 0; // right -> left

        let fmt_in = AudioSampleFormat::new(VLC_CODEC_S16N, 48_000, AOUT_CHANS_STEREO);
        let filter = RemapFilter::open(fmt_in, &cfg).expect("open filter");
        assert_eq!(filter.sys.remap_kind, RemapKind::CopyS16N);
        assert_eq!(filter.fmt_out.physical_channels, AOUT_CHANS_STEREO);
        assert_eq!(filter.fmt_out.channels, 2);

        let mut data = Vec::new();
        data.extend_from_slice(&1000_i16.to_ne_bytes());
        data.extend_from_slice(&(-2000_i16).to_ne_bytes());
        let mut frame = VlcFrame::new(data);
        frame.nb_samples = 1;
        frame.pts = vlc_tick_from_ms(10);

        let out = filter.filter_audio(frame).expect("remapped frame");
        assert_eq!(out.pts, vlc_tick_from_ms(10));
        assert_eq!(out.nb_samples, 1);
        assert_eq!(i16::from_ne_bytes([out.data[0], out.data[1]]), -2000);
        assert_eq!(i16::from_ne_bytes([out.data[2], out.data[3]]), 1000);
    }

    #[test]
    fn downmix_stereo_to_mono_fl32_normalized_and_unnormalized() {
        let opts = [
            ("aout-remap-channel-left", VlcValue::Int(1)),  // Left -> Center
            ("aout-remap-channel-right", VlcValue::Int(1)), // Right -> Center
            ("aout-remap-normalize", VlcValue::Bool(true)),
        ];
        let cfg_norm =
            RemapConfig::from_options(opts.iter().map(|(k, v)| (*k, v))).expect("valid opts");

        let fmt_in = AudioSampleFormat::new(VLC_CODEC_FL32, 44_100, AOUT_CHANS_STEREO);
        let filter_norm = RemapFilter::open(fmt_in, &cfg_norm).expect("open normalized");
        assert_eq!(filter_norm.sys.remap_kind, RemapKind::AddFl32);
        assert_eq!(filter_norm.fmt_out.physical_channels, AOUT_CHAN_CENTER);
        assert_eq!(filter_norm.fmt_out.channels, 1);

        let mut data = Vec::new();
        data.extend_from_slice(&0.5_f32.to_ne_bytes());
        data.extend_from_slice(&0.25_f32.to_ne_bytes());
        let mut frame = VlcFrame::new(data.clone());
        frame.nb_samples = 1;

        let out_norm = filter_norm.filter_audio(frame).expect("norm output");
        let val_norm = f32::from_ne_bytes([
            out_norm.data[0],
            out_norm.data[1],
            out_norm.data[2],
            out_norm.data[3],
        ]);
        assert!((val_norm - 0.375).abs() < 1e-6);

        let mut cfg_raw = cfg_norm;
        cfg_raw.normalize = false;
        let filter_raw = RemapFilter::open(fmt_in, &cfg_raw).expect("open unnormalized");
        let mut frame2 = VlcFrame::new(data);
        frame2.nb_samples = 1;
        let out_raw = filter_raw.filter_audio(frame2).expect("raw output");
        let val_raw = f32::from_ne_bytes([
            out_raw.data[0],
            out_raw.data[1],
            out_raw.data[2],
            out_raw.data[3],
        ]);
        assert!((val_raw - 0.75).abs() < 1e-6);
    }

    #[test]
    fn drop_channel_5_1_and_empty_frame() {
        let mut cfg = RemapConfig::default();
        // Drop LFE (idx 8) and Center (idx 1) in 5.1 -> canonicalises to 4.0 (2F2R).
        cfg.channel_map[1] = -1;
        cfg.channel_map[8] = -1;

        let fmt_in = AudioSampleFormat::new(VLC_CODEC_U8, 48_000, AOUT_CHANS_5_1);
        let filter = RemapFilter::open(fmt_in, &cfg).expect("open 5.1 filter");
        assert_eq!(filter.fmt_out.physical_channels, AOUT_CHANS_4_0);
        assert_eq!(filter.fmt_out.channels, 4);
        assert_eq!(filter.sys.remap_kind, RemapKind::CopyU8);

        // WG4 order for 5.1: L(0), R(1), RL(2), RR(3), C(4), LFE(5)
        let mut frame = VlcFrame::new(vec![10, 20, 30, 40, 99, 88]);
        frame.nb_samples = 1;
        let out = filter.filter_audio(frame).expect("4.0 output");
        assert_eq!(out.data, vec![10, 20, 30, 40]);

        let empty = VlcFrame::new(Vec::new());
        assert!(filter.filter_audio(empty).is_none());
    }

    #[test]
    fn invalid_channel_index_and_unsupported_codec_rejected() {
        let mut bad_cfg = RemapConfig::default();
        bad_cfg.channel_map[0] = 99;
        let fmt = AudioSampleFormat::new(VLC_CODEC_S16N, 48_000, AOUT_CHANS_STEREO);
        assert!(RemapFilter::open(fmt, &bad_cfg).is_err());

        let bad_fmt = AudioSampleFormat::new(VlcFourcc::from_bytes(*b"mp3 "), 48_000, AOUT_CHANS_STEREO);
        assert!(RemapFilter::open(bad_fmt, &RemapConfig::default()).is_err());
    }
}
