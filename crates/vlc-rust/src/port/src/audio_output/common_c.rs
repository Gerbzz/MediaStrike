//! Pure-Rust port of `videolan/vlc` `src/audio_output/common.c`.
//!
//! Upstream provenance:
//! - File: `src/audio_output/common.c` (audio output management of common data structures)
//! - Copyright (C) 2002-2007 VLC authors and VideoLAN
//! - Authors: Christophe Massiot <massiot@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later.

#![allow(dead_code)]

use std::collections::HashMap;

use crate::prelude::*;

// ============================================================================
// Audio FourCC codecs & aliases (from `include/vlc_fourcc.h` & `src/misc/fourcc_list.h`)
// ============================================================================

pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_U16L: VlcFourcc = VlcFourcc::from_bytes(*b"u16l");
pub const VLC_CODEC_U16B: VlcFourcc = VlcFourcc::from_bytes(*b"u16b");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_U24L: VlcFourcc = VlcFourcc::from_bytes(*b"u24l");
pub const VLC_CODEC_U24B: VlcFourcc = VlcFourcc::from_bytes(*b"u24b");
pub const VLC_CODEC_S24L32: VlcFourcc = VlcFourcc::from_bytes(*b"s244");
pub const VLC_CODEC_S24B32: VlcFourcc = VlcFourcc::from_bytes(*b"S244");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_U32L: VlcFourcc = VlcFourcc::from_bytes(*b"u32l");
pub const VLC_CODEC_U32B: VlcFourcc = VlcFourcc::from_bytes(*b"u32b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");

#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_U16N: VlcFourcc = VLC_CODEC_U16B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S24N: VlcFourcc = VLC_CODEC_S24B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_U24N: VlcFourcc = VLC_CODEC_U24B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_U32N: VlcFourcc = VLC_CODEC_U32B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16I: VlcFourcc = VLC_CODEC_S16L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_U16I: VlcFourcc = VLC_CODEC_U16L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S24I: VlcFourcc = VLC_CODEC_S24L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_U24I: VlcFourcc = VLC_CODEC_U24L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32I: VlcFourcc = VLC_CODEC_S32L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_U32I: VlcFourcc = VLC_CODEC_U32L;

#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_U16N: VlcFourcc = VLC_CODEC_U16L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S24N: VlcFourcc = VLC_CODEC_S24L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_U24N: VlcFourcc = VLC_CODEC_U24L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_U32N: VlcFourcc = VLC_CODEC_U32L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16I: VlcFourcc = VLC_CODEC_S16B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_U16I: VlcFourcc = VLC_CODEC_U16B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S24I: VlcFourcc = VLC_CODEC_S24B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_U24I: VlcFourcc = VLC_CODEC_U24B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S32I: VlcFourcc = VLC_CODEC_S32B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_U32I: VlcFourcc = VLC_CODEC_U32B;

/// Resolves known audio FourCC aliases to canonical `VLC_CODEC_*` values,
/// matching `vlc_fourcc_GetCodec(AUDIO_ES, i_format)` for PCM/log-PCM codecs.
pub const fn vlc_fourcc_get_audio_codec(fourcc: VlcFourcc) -> VlcFourcc {
    const ALIAS_42NI: u32 = VlcFourcc::from_bytes(*b"42ni").0;
    const ALIAS_IN24: u32 = VlcFourcc::from_bytes(*b"in24").0;
    const ALIAS_23NI: u32 = VlcFourcc::from_bytes(*b"23ni").0;
    const ALIAS_IN32: u32 = VlcFourcc::from_bytes(*b"in32").0;
    const ALIAS_ULAW: u32 = VlcFourcc::from_bytes(*b"ulaw").0;
    const ALIAS_FL32: u32 = VlcFourcc::from_bytes(*b"fl32").0;

    match fourcc.0 {
        ALIAS_42NI => VLC_CODEC_S24L,
        ALIAS_IN24 => VLC_CODEC_S24B,
        ALIAS_23NI => VLC_CODEC_S32L,
        ALIAS_IN32 => VLC_CODEC_S32B,
        ALIAS_ULAW => VLC_CODEC_MULAW,
        ALIAS_FL32 => VLC_CODEC_F32L,
        _ => fourcc,
    }
}

// ============================================================================
// Channel layout constants & tables (from `include/vlc_es.h` & `include/vlc_aout.h`)
// ============================================================================

pub const AOUT_CHAN_FRONT_CENTER: u16 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u16 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u16 = 1 << 2;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: u16 = 1 << 3;
pub const AOUT_CHAN_REARCENTER: u16 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u16 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u16 = 1 << 6;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: u16 = 1 << 7;
pub const AOUT_CHAN_SIDE_LEFT: u16 = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: u16 = 1 << 9;
pub const AOUT_CHAN_TOP_CENTER: u16 = 1 << 10;
pub const AOUT_CHAN_TOP_FRONT_CENTER: u16 = 1 << 11;
pub const AOUT_CHAN_FRONT_LFE_LEFT: u16 = 1 << 12;
pub const AOUT_CHAN_TOP_FRONT_LEFT: u16 = 1 << 13;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: u16 = 1 << 14;

pub const AOUT_CHAN_LEFT: u16 = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: u16 = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: u16 = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: u16 = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: u16 = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: u16 = AOUT_CHAN_FRONT_LFE_LEFT;

pub const AOUT_CHANS_MONO: u16 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_FRONT: u16 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: u16 = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: u16 = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_CENTER: u16 = AOUT_CHAN_CENTER | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_FRONT_CENTER: u16 = AOUT_CHAN_FRONT_LEFT_CENTER | AOUT_CHAN_FRONT_RIGHT_CENTER;

pub const AOUT_CHANS_1_0_1: u16 = AOUT_CHAN_CENTER | AOUT_CHAN_LFE;
pub const AOUT_CHANS_2_0: u16 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_STEREO: u16 = AOUT_CHANS_2_0;
pub const AOUT_CHANS_2_1: u16 = AOUT_CHANS_FRONT | AOUT_CHAN_LFE;
pub const AOUT_CHANS_3_0: u16 = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_3_1: u16 = AOUT_CHANS_3_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_4_0: u16 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_4_1: u16 = AOUT_CHANS_4_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_5_0: u16 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: u16 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_0: u16 = AOUT_CHANS_4_0 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_7_0: u16 = AOUT_CHANS_6_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_7_1: u16 = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_8_0: u16 = AOUT_CHANS_7_0 | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_8_1: u16 = AOUT_CHANS_7_1 | AOUT_CHAN_REARCENTER;

pub const AOUT_CHANS_4_0_MIDDLE: u16 = AOUT_CHANS_FRONT | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_4_1_MIDDLE: u16 = AOUT_CHANS_4_0_MIDDLE | AOUT_CHAN_LFE;
pub const AOUT_CHANS_5_0_MIDDLE: u16 = AOUT_CHANS_4_0_MIDDLE | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1_MIDDLE: u16 = AOUT_CHANS_5_0_MIDDLE | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_1_MIDDLE: u16 =
    AOUT_CHANS_5_0_MIDDLE | AOUT_CHAN_REARCENTER | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_0_FRONT: u16 = AOUT_CHANS_4_0_MIDDLE | AOUT_CHANS_FRONT_CENTER;
pub const AOUT_CHANS_6_1_FRONT: u16 = AOUT_CHANS_6_0_FRONT | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_0_FRONT: u16 = AOUT_CHANS_5_0_MIDDLE | AOUT_CHANS_FRONT_CENTER;
pub const AOUT_CHANS_3_0_BACK: u16 = AOUT_CHANS_FRONT | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_3_1_BACK: u16 = AOUT_CHANS_2_1 | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_4_0_BACK: u16 = AOUT_CHANS_FRONT | AOUT_CHANS_CENTER;
pub const AOUT_CHANS_4_1_BACK: u16 = AOUT_CHANS_3_1 | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_6_0_BACK: u16 = AOUT_CHANS_4_0 | AOUT_CHANS_CENTER;
pub const AOUT_CHANS_6_1_BACK: u16 = AOUT_CHANS_5_1 | AOUT_CHAN_REARCENTER;

pub const AOUT_CHAN_MAX: usize = 15;

pub const AOUT_CHANMODE_DUALMONO: u16 = 0x1;
pub const AOUT_CHANMODE_DOLBYSTEREO: u16 = 0x2;
pub const AOUT_CHANMODE_BINAURAL: u16 = 0x4;
pub const AOUT_CHANMODE_KARAOKE: u16 = 0x8;

/// Internal WG4 audio channel order expected by VLC (`pi_vlc_chan_order_wg4`), 0-terminated.
pub const PI_VLC_CHAN_ORDER_WG4: [u32; AOUT_CHAN_MAX + 1] = [
    AOUT_CHAN_LEFT as u32,
    AOUT_CHAN_RIGHT as u32,
    AOUT_CHAN_MIDDLELEFT as u32,
    AOUT_CHAN_MIDDLERIGHT as u32,
    AOUT_CHAN_REARLEFT as u32,
    AOUT_CHAN_REARRIGHT as u32,
    AOUT_CHAN_REARCENTER as u32,
    AOUT_CHAN_FRONT_LEFT_CENTER as u32,
    AOUT_CHAN_FRONT_RIGHT_CENTER as u32,
    AOUT_CHAN_CENTER as u32,
    AOUT_CHAN_LFE as u32,
    AOUT_CHAN_TOP_CENTER as u32,
    AOUT_CHAN_TOP_FRONT_CENTER as u32,
    AOUT_CHAN_TOP_FRONT_LEFT as u32,
    AOUT_CHAN_TOP_FRONT_RIGHT as u32,
    0,
];

/// WAVEFORMATEXTENSIBLE channel order expressed as VLC channel bits (`vlc_wave_channel_order`), 0-terminated.
pub const VLC_WAVE_CHANNEL_ORDER: [u32; AOUT_CHAN_MAX + 1] = [
    AOUT_CHAN_LEFT as u32,
    AOUT_CHAN_RIGHT as u32,
    AOUT_CHAN_CENTER as u32,
    AOUT_CHAN_LFE as u32,
    AOUT_CHAN_REARLEFT as u32,
    AOUT_CHAN_REARRIGHT as u32,
    AOUT_CHAN_FRONT_LEFT_CENTER as u32,
    AOUT_CHAN_FRONT_RIGHT_CENTER as u32,
    AOUT_CHAN_REARCENTER as u32,
    AOUT_CHAN_MIDDLELEFT as u32,
    AOUT_CHAN_MIDDLERIGHT as u32,
    AOUT_CHAN_TOP_CENTER as u32,
    AOUT_CHAN_TOP_FRONT_LEFT as u32,
    AOUT_CHAN_TOP_FRONT_CENTER as u32,
    AOUT_CHAN_TOP_FRONT_RIGHT as u32,
    0,
];

/// Audio channel type (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Audio sample format description (`audio_sample_format_t` / `struct audio_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioSampleFormat {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_physical_channels: u16,
    pub i_chan_mode: u16,
    pub channel_type: AudioChannelType,
    pub i_bytes_per_frame: u32,
    pub i_frame_length: u32,
    pub i_bitspersample: u32,
    pub i_blockalign: u32,
    pub i_channels: u8,
}

/// Minimal pure-Rust audio output variable container for `aout_enable_filter` (`audio_output_t`).
#[derive(Debug, Clone, Default)]
pub struct AudioOutput {
    pub vars: HashMap<String, VlcValue>,
}

impl AudioOutput {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn var_get_string(&self, name: &str) -> Option<&str> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn var_set_string(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.vars
            .insert(name.into(), VlcValue::String(value.into()));
    }
}

// ============================================================================
// Formats management (internal and external)
// ============================================================================

/// Returns the number of bits per sample for linear / log-PCM audio formats,
/// or `0` for compressed or unknown formats (`aout_BitsPerSample`).
pub const fn aout_bits_per_sample(format: VlcFourcc) -> u32 {
    let codec = vlc_fourcc_get_audio_codec(format);
    match codec.0 {
        x if x == VLC_CODEC_U8.0
            || x == VLC_CODEC_S8.0
            || x == VLC_CODEC_ALAW.0
            || x == VLC_CODEC_MULAW.0 =>
        {
            8
        }
        x if x == VLC_CODEC_U16L.0
            || x == VLC_CODEC_S16L.0
            || x == VLC_CODEC_U16B.0
            || x == VLC_CODEC_S16B.0 =>
        {
            16
        }
        x if x == VLC_CODEC_U24L.0
            || x == VLC_CODEC_S24L.0
            || x == VLC_CODEC_U24B.0
            || x == VLC_CODEC_S24B.0 =>
        {
            24
        }
        x if x == VLC_CODEC_S24L32.0
            || x == VLC_CODEC_S24B32.0
            || x == VLC_CODEC_U32L.0
            || x == VLC_CODEC_U32B.0
            || x == VLC_CODEC_S32L.0
            || x == VLC_CODEC_S32B.0
            || x == VLC_CODEC_F32L.0
            || x == VLC_CODEC_F32B.0 =>
        {
            32
        }
        x if x == VLC_CODEC_F64L.0 || x == VLC_CODEC_F64B.0 => 64,
        _ => 0,
    }
}

/// Returns the number of physical channels present in `fmt` (`aout_FormatNbChannels`).
pub const fn aout_format_nb_channels(fmt: &AudioSampleFormat) -> u32 {
    fmt.i_physical_channels.count_ones()
}

/// Computes `i_channels`, `i_bitspersample`, `i_bytes_per_frame`, and `i_frame_length`
/// for linear audio formats (`aout_FormatPrepare`).
pub fn aout_format_prepare(format: &mut AudioSampleFormat) {
    let channels = aout_format_nb_channels(format);
    if channels > 0 {
        format.i_channels = channels as u8;
    }
    format.i_bitspersample = aout_bits_per_sample(format.i_format);
    if format.i_bitspersample > 0 {
        format.i_bytes_per_frame = (format.i_bitspersample / 8) * (format.i_channels as u32);
        format.i_frame_length = 1;
    }
}

/// Returns a human-readable channel layout description (`aout_FormatPrintChannels`).
pub const fn aout_format_print_channels(format: &AudioSampleFormat) -> &'static str {
    if matches!(format.channel_type, AudioChannelType::Ambisonics) {
        return "Ambisonics";
    }

    match format.i_physical_channels {
        AOUT_CHAN_LEFT => "Left",
        AOUT_CHAN_RIGHT => "Right",
        AOUT_CHAN_CENTER => "Mono",
        AOUT_CHANS_STEREO => {
            if (format.i_chan_mode & AOUT_CHANMODE_DOLBYSTEREO) != 0 {
                "Dolby"
            } else if (format.i_chan_mode & AOUT_CHANMODE_DUALMONO) != 0 {
                "Dual-mono"
            } else {
                "Stereo"
            }
        }
        AOUT_CHANS_3_0 => "3F",
        AOUT_CHANS_3_0_BACK => "2F1R",
        AOUT_CHANS_4_0_BACK => "3F1R",
        AOUT_CHANS_4_0 => "2F2R",
        AOUT_CHANS_4_0_MIDDLE => "2F2M",
        AOUT_CHANS_5_0 => "3F2R",
        AOUT_CHANS_5_0_MIDDLE => "3F2M",
        AOUT_CHANS_1_0_1 => "Mono/LFE",
        AOUT_CHANS_2_1 => {
            if (format.i_chan_mode & AOUT_CHANMODE_DOLBYSTEREO) != 0 {
                "Dolby/LFE"
            } else if (format.i_chan_mode & AOUT_CHANMODE_DUALMONO) != 0 {
                "Dual-mono/LFE"
            } else {
                "Stereo/LFE"
            }
        }
        AOUT_CHANS_3_1 => "3F/LFE",
        AOUT_CHANS_3_1_BACK => "2F1R/LFE",
        AOUT_CHANS_4_1_BACK => "3F1R/LFE",
        AOUT_CHANS_4_1 => "2F2R/LFE",
        AOUT_CHANS_4_1_MIDDLE => "2F2M/LFE",
        AOUT_CHANS_5_1 => "3F2R/LFE",
        AOUT_CHANS_6_0_BACK => "3F3R",
        AOUT_CHANS_6_1_BACK => "3F3R/LFE",
        AOUT_CHANS_5_1_MIDDLE => "3F2M/LFE",
        AOUT_CHANS_6_0 => "2F2M2R",
        AOUT_CHANS_7_0 => "3F2M2R",
        AOUT_CHANS_7_1 => "3F2M2R/LFE",
        AOUT_CHANS_6_1_MIDDLE => "3F2M1R/LFE",
        AOUT_CHANS_8_0 => "3F2M3R",
        AOUT_CHANS_8_1 => "3F2M3R/LFE",
        _ => "Unknown-chan-mask",
    }
}

/// Formats a single audio sample format description string (`aout_FormatPrint`).
pub fn aout_format_print(text: &str, format: &AudioSampleFormat) -> String {
    format!(
        "{} '{}' {} Hz {} frame={} samples/{} bytes",
        text,
        format.i_format,
        format.i_rate,
        aout_format_print_channels(format),
        format.i_frame_length,
        format.i_bytes_per_frame
    )
}

/// Formats two audio sample formats in a human-readable form (`aout_FormatsPrint`).
pub fn aout_formats_print(
    text: &str,
    format1: &AudioSampleFormat,
    format2: &AudioSampleFormat,
) -> String {
    format!(
        "{} '{}'->'{}' {} Hz->{} Hz {}->{}",
        text,
        format1.i_format,
        format2.i_format,
        format1.i_rate,
        format2.i_rate,
        aout_format_print_channels(format1),
        aout_format_print_channels(format2)
    )
}

// ============================================================================
// Channel reordering, interleaving, deinterleaving & extraction
// ============================================================================

/// Computes the permutation table needed to reorder channels from `chans_in`
/// to `chans_out` for the channel bitmask `mask_in_out` (`aout_CheckChannelReorder`).
///
/// Passing `None` for either order defaults to `PI_VLC_CHAN_ORDER_WG4`.
/// Channel order slices may be 0-terminated (as in C) or exact-length.
/// Returns the number of channels in `table` if reordering is required, or `0`
/// if no reordering is needed or if an input channel is absent from `chans_out`.
pub fn aout_check_channel_reorder(
    chans_in: Option<&[u32]>,
    chans_out: Option<&[u32]>,
    mask_in_out: u32,
    table: &mut [u8],
) -> usize {
    const {
        assert!(AOUT_CHAN_MAX <= u32::BITS as usize, "Missing bits");
    }

    let chans_in = chans_in.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);
    let chans_out = chans_out.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);

    let mut channels = 0usize;

    for &chan in chans_in {
        if chan == 0 {
            break;
        }
        if (mask_in_out & chan) == 0 {
            continue;
        }

        let mut index_out: u8 = 0;
        let mut found = false;
        for &out_chan in chans_out {
            if out_chan == 0 {
                // End of output channels reached; input channel was not found.
                return 0;
            }
            if chan == out_chan {
                found = true;
                break;
            }
            if (mask_in_out & out_chan) != 0 {
                index_out = index_out.saturating_add(1);
            }
        }
        if !found {
            return 0;
        }

        if channels >= table.len() {
            return 0;
        }
        table[channels] = index_out;
        channels += 1;
    }

    for (i, &mapped) in table[..channels].iter().enumerate() {
        if mapped as usize != i {
            return channels;
        }
    }

    0
}

fn reorder_frames(
    buf: &mut [u8],
    channels: usize,
    chans_table: &[u8],
    sample_size: usize,
) -> VlcResult<()> {
    let frame_bytes = sample_size
        .checked_mul(channels)
        .ok_or_else(|| VlcError::InvalidArg("frame byte size overflow".into()))?;
    if frame_bytes == 0 {
        return Err(VlcError::InvalidArg("zero frame byte size".into()));
    }
    if chans_table.len() < channels {
        return Err(VlcError::InvalidArg(
            "chans_table shorter than channel count".into(),
        ));
    }
    for &dst_idx in &chans_table[..channels] {
        if (dst_idx as usize) >= channels {
            return Err(VlcError::InvalidArg(
                "chans_table destination index out of range".into(),
            ));
        }
    }

    let frames = buf.len() / frame_bytes;
    let mut tmp = vec![0u8; frame_bytes];

    for frame in buf[..frames * frame_bytes].chunks_exact_mut(frame_bytes) {
        for (j, &dst_idx) in chans_table[..channels].iter().enumerate() {
            let src_off = j * sample_size;
            let dst_off = (dst_idx as usize) * sample_size;
            tmp[dst_off..dst_off + sample_size]
                .copy_from_slice(&frame[src_off..src_off + sample_size]);
        }
        frame.copy_from_slice(&tmp);
    }

    Ok(())
}

/// Reorders audio samples in-place within a block of interleaved linear samples
/// (`aout_ChannelReorder`).
pub fn aout_channel_reorder(
    buf: &mut [u8],
    channels: u8,
    chans_table: &[u8],
    fourcc: VlcFourcc,
) -> VlcResult<()> {
    if buf.is_empty() {
        return Ok(());
    }
    if channels == 0 {
        return Err(VlcError::InvalidArg("channels must be non-zero".into()));
    }

    let ch = channels as usize;
    if ch <= AOUT_CHAN_MAX {
        if fourcc == VLC_CODEC_U8 {
            return reorder_frames(buf, ch, chans_table, 1);
        } else if fourcc == VLC_CODEC_S16N {
            return reorder_frames(buf, ch, chans_table, 2);
        } else if fourcc == VLC_CODEC_FL32 || fourcc == VLC_CODEC_S32N {
            return reorder_frames(buf, ch, chans_table, 4);
        } else if fourcc == VLC_CODEC_FL64 {
            return reorder_frames(buf, ch, chans_table, 8);
        }
    }

    let size = (aout_bits_per_sample(fourcc) / 8) as usize;
    if size == 0 || size > 8 {
        return Err(VlcError::Unsupported(format!(
            "unsupported fourcc {fourcc} for channel reorder"
        )));
    }

    reorder_frames(buf, ch, chans_table, size)
}

fn linear_native_sample_size(fourcc: VlcFourcc) -> Option<usize> {
    if fourcc == VLC_CODEC_U8 {
        Some(1)
    } else if fourcc == VLC_CODEC_S16N {
        Some(2)
    } else if fourcc == VLC_CODEC_FL32 || fourcc == VLC_CODEC_S32N {
        Some(4)
    } else if fourcc == VLC_CODEC_FL64 {
        Some(8)
    } else {
        None
    }
}

/// Interleaves planar audio samples from `planes` into `dst` (`aout_Interleave`).
///
/// Supported sample formats: `VLC_CODEC_U8`, `VLC_CODEC_S16N`, `VLC_CODEC_FL32`,
/// `VLC_CODEC_S32N`, `VLC_CODEC_FL64`.
pub fn aout_interleave(
    dst: &mut [u8],
    planes: &[&[u8]],
    samples: usize,
    chans: usize,
    fourcc: VlcFourcc,
) -> VlcResult<()> {
    let elem_size = linear_native_sample_size(fourcc).ok_or_else(|| {
        VlcError::Unsupported(format!("unsupported fourcc {fourcc} for aout_interleave"))
    })?;

    if planes.len() < chans {
        return Err(VlcError::InvalidArg(
            "planes slice shorter than channel count".into(),
        ));
    }

    let plane_bytes = samples
        .checked_mul(elem_size)
        .ok_or_else(|| VlcError::InvalidArg("sample byte count overflow".into()))?;
    let total_bytes = plane_bytes
        .checked_mul(chans)
        .ok_or_else(|| VlcError::InvalidArg("interleaved buffer size overflow".into()))?;

    if dst.len() < total_bytes {
        return Err(VlcError::InvalidArg("destination buffer too small".into()));
    }

    let stride = chans * elem_size;
    for (i, &src) in planes[..chans].iter().enumerate() {
        if src.len() < plane_bytes {
            return Err(VlcError::InvalidArg(format!(
                "source plane {i} shorter than {plane_bytes} bytes"
            )));
        }
        let mut dst_off = i * elem_size;
        for j in 0..samples {
            let src_off = j * elem_size;
            dst[dst_off..dst_off + elem_size]
                .copy_from_slice(&src[src_off..src_off + elem_size]);
            dst_off += stride;
        }
    }

    Ok(())
}

/// Deinterleaves interleaved audio samples from `src` into planar `dst` (`aout_Deinterleave`).
///
/// Supported sample formats: `VLC_CODEC_U8`, `VLC_CODEC_S16N`, `VLC_CODEC_FL32`,
/// `VLC_CODEC_S32N`, `VLC_CODEC_FL64`.
pub fn aout_deinterleave(
    dst: &mut [u8],
    src: &[u8],
    samples: usize,
    chans: usize,
    fourcc: VlcFourcc,
) -> VlcResult<()> {
    let elem_size = linear_native_sample_size(fourcc).ok_or_else(|| {
        VlcError::Unsupported(format!("unsupported fourcc {fourcc} for aout_deinterleave"))
    })?;

    let plane_bytes = samples
        .checked_mul(elem_size)
        .ok_or_else(|| VlcError::InvalidArg("sample byte count overflow".into()))?;
    let total_bytes = plane_bytes
        .checked_mul(chans)
        .ok_or_else(|| VlcError::InvalidArg("deinterleaved buffer size overflow".into()))?;

    if src.len() < total_bytes || dst.len() < total_bytes {
        return Err(VlcError::InvalidArg("source or destination buffer too small".into()));
    }

    let stride = chans * elem_size;
    let mut dst_off = 0usize;
    for i in 0..chans {
        let mut src_off = i * elem_size;
        for _ in 0..samples {
            dst[dst_off..dst_off + elem_size]
                .copy_from_slice(&src[src_off..src_off + elem_size]);
            dst_off += elem_size;
            src_off += stride;
        }
    }

    Ok(())
}

fn extract_channel(
    dst: &mut [u8],
    dst_channels: usize,
    src: &[u8],
    src_channels: usize,
    sample_count: usize,
    selection: &[usize],
    elem_bytes: usize,
) -> VlcResult<()> {
    if selection.len() < dst_channels {
        return Err(VlcError::InvalidArg(
            "selection slice shorter than dst_channels".into(),
        ));
    }
    for &sel in &selection[..dst_channels] {
        if sel >= src_channels {
            return Err(VlcError::InvalidArg(
                "selection index exceeds src_channels".into(),
            ));
        }
    }

    let dst_frame_bytes = dst_channels
        .checked_mul(elem_bytes)
        .ok_or_else(|| VlcError::InvalidArg("dst frame byte size overflow".into()))?;
    let src_frame_bytes = src_channels
        .checked_mul(elem_bytes)
        .ok_or_else(|| VlcError::InvalidArg("src frame byte size overflow".into()))?;
    let dst_total = dst_frame_bytes
        .checked_mul(sample_count)
        .ok_or_else(|| VlcError::InvalidArg("dst total byte size overflow".into()))?;
    let src_total = src_frame_bytes
        .checked_mul(sample_count)
        .ok_or_else(|| VlcError::InvalidArg("src total byte size overflow".into()))?;

    if dst.len() < dst_total || src.len() < src_total {
        return Err(VlcError::InvalidArg(
            "source or destination buffer too small for channel extraction".into(),
        ));
    }

    for i in 0..sample_count {
        let src_frame = &src[i * src_frame_bytes..(i + 1) * src_frame_bytes];
        let dst_frame = &mut dst[i * dst_frame_bytes..(i + 1) * dst_frame_bytes];
        for (j, &sel) in selection[..dst_channels].iter().enumerate() {
            let s_off = sel * elem_bytes;
            let d_off = j * elem_bytes;
            dst_frame[d_off..d_off + elem_bytes]
                .copy_from_slice(&src_frame[s_off..s_off + elem_bytes]);
        }
    }

    Ok(())
}

/// Extracts and reorders selected interleaved channels from `src` into `dst`
/// (`aout_ChannelExtract`). Supports 8, 16, 32, and 64 bits per sample.
pub fn aout_channel_extract(
    dst: &mut [u8],
    dst_channels: usize,
    src: &[u8],
    src_channels: usize,
    sample_count: usize,
    selection: &[usize],
    bits_per_sample: u32,
) -> VlcResult<()> {
    let elem_bytes = match bits_per_sample {
        8 => 1,
        16 => 2,
        32 => 4,
        64 => 8,
        _ => {
            return Err(VlcError::Unsupported(format!(
                "unsupported bits_per_sample {bits_per_sample} for channel extraction"
            )));
        }
    };

    extract_channel(
        dst,
        dst_channels,
        src,
        src_channels,
        sample_count,
        selection,
        elem_bytes,
    )
}

/// Computes the channel extraction table `selection`, resulting bitmask `layout`,
/// and extracted channel count `out_channels` from `order_src[..channels]` into
/// `order_dst` (`aout_CheckChannelExtraction`).
///
/// Passing `None` for `order_dst` defaults to `PI_VLC_CHAN_ORDER_WG4`.
/// Returns `true` if channel extraction/reordering is required.
pub fn aout_check_channel_extraction(
    selection: &mut [usize],
    out_layout: &mut u32,
    out_channels: &mut usize,
    order_dst: Option<&[u32]>,
    order_src: &[u32],
    channels: usize,
) -> bool {
    const {
        assert!(AOUT_CHAN_MAX <= u32::BITS as usize, "Missing bits");
    }

    let order_dst = order_dst.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);
    let dst_len = order_dst.len().min(AOUT_CHAN_MAX);
    let src_len = channels.min(order_src.len());

    let mut layout: u32 = 0;
    let mut i_out: usize = 0;
    let mut pi_index = [0usize; AOUT_CHAN_MAX];

    for (i, &src_chan) in order_src[..src_len].iter().enumerate() {
        // Ignore unknown or duplicated channels or channels not present in output
        if src_chan == 0 || (layout & src_chan) != 0 {
            continue;
        }

        for &dst_chan in &order_dst[..dst_len] {
            if dst_chan == src_chan {
                if i_out < AOUT_CHAN_MAX {
                    pi_index[i_out] = i;
                    i_out += 1;
                    layout |= src_chan;
                }
                break;
            }
        }
    }

    let mut j: usize = 0;
    for &dst_chan in &order_dst[..dst_len] {
        for &src_idx in &pi_index[..i_out] {
            if dst_chan == order_src[src_idx] {
                if j < selection.len() {
                    selection[j] = src_idx;
                }
                j += 1;
                break;
            }
        }
    }

    *out_layout = layout;
    *out_channels = i_out;

    let check_len = i_out.min(selection.len());
    for (i, &sel) in selection[..check_len].iter().enumerate() {
        if sel != i {
            return true;
        }
    }

    i_out != channels
}

// ============================================================================
// Audio filter list management (`aout_EnableFilter`)
// ============================================================================

/// Returns the insertion priority order for well-known audio filters (`FilterOrder`).
fn filter_order(name: &str) -> i32 {
    const FILTERS: &[(&str, i32)] = &[("equalizer", 0)];
    for &(filter_name, order) in FILTERS {
        if filter_name == name {
            return order;
        }
    }
    i32::MAX
}

/// Enables (`add = true`) or disables (`add = false`) a filter in the `"audio-filter"`
/// colon-separated list on `aout` (`aout_EnableFilter`).
pub fn aout_enable_filter(aout: &mut AudioOutput, name: &str, add: bool) -> VlcResult<()> {
    if name.is_empty() {
        return Err(VlcError::Generic("empty filter name".into()));
    }

    const VARIABLE: &str = "audio-filter";
    let current = aout.var_get_string(VARIABLE).unwrap_or("");

    let mut filters: Vec<&str> = current.split(':').filter(|s| !s.is_empty()).collect();
    let present = filters.iter().any(|&f| f == name);

    if present == add {
        return Err(VlcError::Generic(if add {
            format!("filter '{name}' already enabled")
        } else {
            format!("filter '{name}' not enabled")
        }));
    }

    if add {
        let order = filter_order(name);
        let pos = filters
            .iter()
            .position(|&f| filter_order(f) > order)
            .unwrap_or(filters.len());
        filters.insert(pos, name);
    } else {
        filters.retain(|&f| f != name);
    }

    let updated = filters.join(":");
    aout.var_set_string(VARIABLE, updated);
    Ok(())
}

// ============================================================================
// Unit tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_per_sample_and_format_prepare() {
        assert_eq!(aout_bits_per_sample(VLC_CODEC_U8), 8);
        assert_eq!(aout_bits_per_sample(VLC_CODEC_MULAW), 8);
        assert_eq!(
            aout_bits_per_sample(VlcFourcc::from_bytes(*b"ulaw")),
            8
        );
        assert_eq!(aout_bits_per_sample(VLC_CODEC_S16L), 16);
        assert_eq!(aout_bits_per_sample(VLC_CODEC_S24B), 24);
        assert_eq!(aout_bits_per_sample(VLC_CODEC_F32L), 32);
        assert_eq!(aout_bits_per_sample(VLC_CODEC_F64B), 64);
        assert_eq!(aout_bits_per_sample(VlcFourcc::from_bytes(*b"mp4a")), 0);

        let mut fmt = AudioSampleFormat {
            i_format: VLC_CODEC_F32L,
            i_rate: 48_000,
            i_physical_channels: AOUT_CHANS_5_1,
            ..Default::default()
        };
        aout_format_prepare(&mut fmt);
        assert_eq!(fmt.i_channels, 6);
        assert_eq!(fmt.i_bitspersample, 32);
        assert_eq!(fmt.i_bytes_per_frame, 24);
        assert_eq!(fmt.i_frame_length, 1);
        assert_eq!(aout_format_print_channels(&fmt), "3F2R/LFE");
    }

    #[test]
    fn format_print_channels_variants() {
        let mut fmt = AudioSampleFormat {
            i_physical_channels: AOUT_CHANS_STEREO,
            i_chan_mode: AOUT_CHANMODE_DOLBYSTEREO,
            ..Default::default()
        };
        assert_eq!(aout_format_print_channels(&fmt), "Dolby");

        fmt.i_chan_mode = AOUT_CHANMODE_DUALMONO;
        assert_eq!(aout_format_print_channels(&fmt), "Dual-mono");

        fmt.i_chan_mode = 0;
        assert_eq!(aout_format_print_channels(&fmt), "Stereo");

        fmt.channel_type = AudioChannelType::Ambisonics;
        assert_eq!(aout_format_print_channels(&fmt), "Ambisonics");
    }

    #[test]
    fn check_and_apply_channel_reorder() {
        // WAVE 5.1 (L, R, C, LFE, RL, RR) -> VLC WG4 (L, R, RL, RR, C, LFE)
        let mut table = [0u8; AOUT_CHAN_MAX];
        let count = aout_check_channel_reorder(
            Some(&VLC_WAVE_CHANNEL_ORDER),
            Some(&PI_VLC_CHAN_ORDER_WG4),
            AOUT_CHANS_5_1 as u32,
            &mut table,
        );
        assert_eq!(count, 6);
        assert_eq!(&table[..6], &[0, 1, 4, 5, 2, 3]);

        // Reorder one S16N 6-channel frame: [L, R, C, LFE, RL, RR] -> [L, R, RL, RR, C, LFE]
        let input_samples: [i16; 6] = [1, 2, 3, 4, 5, 6];
        let mut bytes: Vec<u8> = input_samples
            .iter()
            .flat_map(|s| s.to_ne_bytes())
            .collect();
        aout_channel_reorder(&mut bytes, 6, &table[..6], VLC_CODEC_S16N).unwrap();
        let output_samples: Vec<i16> = bytes
            .chunks_exact(2)
            .map(|c| i16::from_ne_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(output_samples, vec![1, 2, 5, 6, 3, 4]);

        // Identical order requires no reordering (returns 0).
        assert_eq!(
            aout_check_channel_reorder(None, None, AOUT_CHANS_5_1 as u32, &mut table),
            0
        );
    }

    #[test]
    fn interleave_deinterleave_and_extract_roundtrip() {
        let ch0: [u8; 3] = [10, 20, 30];
        let ch1: [u8; 3] = [11, 21, 31];
        let mut interleaved = [0u8; 6];
        aout_interleave(&mut interleaved, &[&ch0, &ch1], 3, 2, VLC_CODEC_U8).unwrap();
        assert_eq!(interleaved, [10, 11, 20, 21, 30, 31]);

        let mut planar = [0u8; 6];
        aout_deinterleave(&mut planar, &interleaved, 3, 2, VLC_CODEC_U8).unwrap();
        assert_eq!(planar, [10, 20, 30, 11, 21, 31]);

        // Channel extraction: ignore unknown/duplicate channels and reorder into WG4.
        let src_order = [
            0,
            AOUT_CHAN_RIGHT as u32,
            AOUT_CHAN_RIGHT as u32,
            AOUT_CHAN_LEFT as u32,
        ];
        let mut selection = [0usize; AOUT_CHAN_MAX];
        let mut layout = 0u32;
        let mut out_chans = 0usize;
        let needs_extract = aout_check_channel_extraction(
            &mut selection,
            &mut layout,
            &mut out_chans,
            None,
            &src_order,
            4,
        );
        assert!(needs_extract);
        assert_eq!(layout, AOUT_CHANS_STEREO as u32);
        assert_eq!(out_chans, 2);
        assert_eq!(&selection[..2], &[3, 1]);

        let src_interleaved: [u8; 8] = [99, 2, 77, 1, 99, 4, 77, 3];
        let mut extracted = [0u8; 4];
        aout_channel_extract(&mut extracted, 2, &src_interleaved, 4, 2, &selection, 8).unwrap();
        assert_eq!(extracted, [1, 2, 3, 4]);
    }

    #[test]
    fn enable_filter_ordering_and_removal() {
        let mut aout = AudioOutput::new();
        aout_enable_filter(&mut aout, "compressor", true).unwrap();
        assert_eq!(aout.var_get_string("audio-filter"), Some("compressor"));

        // "equalizer" has order 0, so it must be inserted before "compressor" (INT_MAX).
        aout_enable_filter(&mut aout, "equalizer", true).unwrap();
        assert_eq!(
            aout.var_get_string("audio-filter"),
            Some("equalizer:compressor")
        );

        // Adding an already-present filter fails.
        assert!(aout_enable_filter(&mut aout, "equalizer", true).is_err());

        aout_enable_filter(&mut aout, "compressor", false).unwrap();
        assert_eq!(aout.var_get_string("audio-filter"), Some("equalizer"));

        // Removing an absent filter fails.
        assert!(aout_enable_filter(&mut aout, "compressor", false).is_err());
    }
}
