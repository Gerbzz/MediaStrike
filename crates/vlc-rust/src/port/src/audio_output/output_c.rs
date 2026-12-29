//! Pure-Rust port of `videolan/vlc` `src/audio_output/output.c`:
//! internal management of output streams for the audio output.
//!
//! Upstream provenance:
//! - Source: `src/audio_output/output.c` (and companion declarations from
//!   `src/audio_output/aout_internal.h`, `include/vlc_aout.h`, `include/vlc_es.h`,
//!   `include/vlc_fourcc.h`, `include/vlc_viewpoint.h`)
//! - Copyright (C) 2002-2004 VLC authors and VideoLAN
//! - Authors: Christophe Massiot <massiot@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Default nominal volume scale (`AOUT_VOLUME_DEFAULT`).
pub const AOUT_VOLUME_DEFAULT: u32 = 256;
/// Maximum allowed volume scale (`AOUT_VOLUME_MAX`).
pub const AOUT_VOLUME_MAX: u32 = 512;

/// Default audio-visual step size when not overridden via configuration.
pub const AOUT_VOLUME_STEP_DEFAULT: f32 = 12.8;

/// Restart only the audio filter chain (`AOUT_RESTART_FILTERS`).
pub const AOUT_RESTART_FILTERS: u32 = 0x1;
/// Restart the audio output module and filters (`AOUT_RESTART_OUTPUT`).
pub const AOUT_RESTART_OUTPUT: u32 = AOUT_RESTART_FILTERS | 0x2;
/// Restart decoder, audio output, and filters (`AOUT_RESTART_OUTPUT_DEC`).
pub const AOUT_RESTART_OUTPUT_DEC: u32 = AOUT_RESTART_OUTPUT | 0x4;

/// Maximum number of mapped audio channels (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 15;

/// Audio channel bitmask constants from `include/vlc_es.h`.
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
pub const AOUT_CHANS_FRONT_CENTER: u16 =
    AOUT_CHAN_FRONT_LEFT_CENTER | AOUT_CHAN_FRONT_RIGHT_CENTER;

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
pub const AOUT_CHANS_3_0_BACK: u16 = AOUT_CHANS_FRONT | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_3_1_BACK: u16 = AOUT_CHANS_2_1 | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_4_0_BACK: u16 = AOUT_CHANS_FRONT | AOUT_CHANS_CENTER;
pub const AOUT_CHANS_4_1_BACK: u16 = AOUT_CHANS_3_1 | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_6_0_BACK: u16 = AOUT_CHANS_4_0 | AOUT_CHANS_CENTER;
pub const AOUT_CHANS_6_1_BACK: u16 = AOUT_CHANS_5_1 | AOUT_CHAN_REARCENTER;

/// WAVEFORMATEXTENSIBLE channel order (`vlc_wave_channel_order`).
pub const VLC_WAVE_CHANNEL_ORDER: [u16; AOUT_CHAN_MAX] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_FRONT_LEFT_CENTER,
    AOUT_CHAN_FRONT_RIGHT_CENTER,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_TOP_CENTER,
    AOUT_CHAN_TOP_FRONT_LEFT,
    AOUT_CHAN_TOP_FRONT_CENTER,
    AOUT_CHAN_TOP_FRONT_RIGHT,
];

/// Channel mode flags (`AOUT_CHANMODE_*`).
pub const AOUT_CHANMODE_DUALMONO: u16 = 0x1;
pub const AOUT_CHANMODE_DOLBYSTEREO: u16 = 0x2;
pub const AOUT_CHANMODE_BINAURAL: u16 = 0x4;

/// Stereo channel mode variable values (`AOUT_VAR_CHAN_*`).
pub const AOUT_VAR_CHAN_UNSET: i64 = 0;
pub const AOUT_VAR_CHAN_STEREO: i64 = 1;
pub const AOUT_VAR_CHAN_RSTEREO: i64 = 2;
pub const AOUT_VAR_CHAN_LEFT: i64 = 3;
pub const AOUT_VAR_CHAN_RIGHT: i64 = 4;
pub const AOUT_VAR_CHAN_DOLBYS: i64 = 5;
pub const AOUT_VAR_CHAN_MONO: i64 = 7;

/// Audio mix mode variable values (`AOUT_MIX_MODE_*`).
pub const AOUT_MIX_MODE_UNSET: i64 = 0;
pub const AOUT_MIX_MODE_STEREO: i64 = 1;
pub const AOUT_MIX_MODE_BINAURAL: i64 = 2;
pub const AOUT_MIX_MODE_4_0: i64 = 3;
pub const AOUT_MIX_MODE_5_1: i64 = 4;
pub const AOUT_MIX_MODE_7_1: i64 = 5;

/// Channel remap slot indices (`vlc_chan_order_idx_t`).
pub const AOUT_CHANIDX_DISABLE: i32 = -1;
pub const AOUT_CHANIDX_LEFT: usize = 0;
pub const AOUT_CHANIDX_RIGHT: usize = 1;
pub const AOUT_CHANIDX_MIDDLELEFT: usize = 2;
pub const AOUT_CHANIDX_MIDDLERIGHT: usize = 3;
pub const AOUT_CHANIDX_REARLEFT: usize = 4;
pub const AOUT_CHANIDX_REARRIGHT: usize = 5;
pub const AOUT_CHANIDX_REARCENTER: usize = 6;
pub const AOUT_CHANIDX_CENTER: usize = 7;
pub const AOUT_CHANIDX_LFE: usize = 8;
pub const AOUT_CHANIDX_FRONT_LEFT_CENTER: usize = 9;
pub const AOUT_CHANIDX_FRONT_RIGHT_CENTER: usize = 10;
pub const AOUT_CHANIDX_TOP_CENTER: usize = 11;
pub const AOUT_CHANIDX_TOP_FRONT_CENTER: usize = 12;
pub const AOUT_CHANIDX_TOP_FRONT_LEFT: usize = 13;
pub const AOUT_CHANIDX_TOP_FRONT_RIGHT: usize = 14;
pub const AOUT_CHANIDX_MAX: usize = 15;

/// Default identity channel remap table (`AOUT_CHAN_REMAP_INIT`).
pub const AOUT_CHAN_REMAP_INIT: [i32; AOUT_CHANIDX_MAX] = [
    AOUT_CHANIDX_LEFT as i32,
    AOUT_CHANIDX_RIGHT as i32,
    AOUT_CHANIDX_MIDDLELEFT as i32,
    AOUT_CHANIDX_MIDDLERIGHT as i32,
    AOUT_CHANIDX_REARLEFT as i32,
    AOUT_CHANIDX_REARRIGHT as i32,
    AOUT_CHANIDX_REARCENTER as i32,
    AOUT_CHANIDX_CENTER as i32,
    AOUT_CHANIDX_LFE as i32,
    AOUT_CHANIDX_FRONT_LEFT_CENTER as i32,
    AOUT_CHANIDX_FRONT_RIGHT_CENTER as i32,
    AOUT_CHANIDX_TOP_CENTER as i32,
    AOUT_CHANIDX_TOP_FRONT_CENTER as i32,
    AOUT_CHANIDX_TOP_FRONT_LEFT as i32,
    AOUT_CHANIDX_TOP_FRONT_RIGHT as i32,
];

/// Audio codec FourCC constants referenced by `output.c` and sample format checks.
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
pub const VLC_CODEC_U16L: VlcFourcc = VlcFourcc::from_bytes(*b"u16l");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_U16B: VlcFourcc = VlcFourcc::from_bytes(*b"u16b");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_U24L: VlcFourcc = VlcFourcc::from_bytes(*b"u24l");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_U24B: VlcFourcc = VlcFourcc::from_bytes(*b"u24b");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_S24L32: VlcFourcc = VlcFourcc::from_bytes(*b"s244");
pub const VLC_CODEC_S24B32: VlcFourcc = VlcFourcc::from_bytes(*b"S244");
pub const VLC_CODEC_U32L: VlcFourcc = VlcFourcc::from_bytes(*b"u32l");
pub const VLC_CODEC_U32B: VlcFourcc = VlcFourcc::from_bytes(*b"u32b");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");

#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;

pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_DTSHD: VlcFourcc = VlcFourcc::from_bytes(*b"dtsh");

/// Default field of view in degrees (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;

/// Audio channel type (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Viewpoint orientation (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self::init()
    }
}

impl VlcViewpoint {
    /// Initializes a viewpoint to level orientation and default FoV (`vlc_viewpoint_init`).
    pub const fn init() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }
}

/// Audio sample format description (`audio_sample_format_t` / `struct audio_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u16,
    pub chan_mode: u16,
    pub channel_type: AudioChannelType,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bitspersample: u32,
    pub blockalign: u32,
    pub channels: u8,
}

/// Returns the number of bits per sample for linear PCM codecs, or `0` for non-linear codecs (`aout_BitsPerSample`).
pub const fn aout_bits_per_sample(format: VlcFourcc) -> u32 {
    match format {
        VLC_CODEC_U8 | VLC_CODEC_S8 | VLC_CODEC_ALAW | VLC_CODEC_MULAW => 8,
        VLC_CODEC_U16L | VLC_CODEC_S16L | VLC_CODEC_U16B | VLC_CODEC_S16B => 16,
        VLC_CODEC_U24L | VLC_CODEC_S24L | VLC_CODEC_U24B | VLC_CODEC_S24B => 24,
        VLC_CODEC_S24L32
        | VLC_CODEC_S24B32
        | VLC_CODEC_U32L
        | VLC_CODEC_U32B
        | VLC_CODEC_S32L
        | VLC_CODEC_S32B
        | VLC_CODEC_F32L
        | VLC_CODEC_F32B => 32,
        VLC_CODEC_F64L | VLC_CODEC_F64B => 64,
        _ => 0,
    }
}

impl AudioSampleFormat {
    /// Returns true when the sample format is linear PCM (`AOUT_FMT_LINEAR`).
    pub const fn is_linear(&self) -> bool {
        aout_bits_per_sample(self.format) != 0
    }

    /// Counts the number of mapped physical channels (`aout_FormatNbChannels`).
    pub const fn nb_channels(&self) -> u32 {
        self.physical_channels.count_ones()
    }

    /// Computes `channels`, `bitspersample`, `bytes_per_frame`, and `frame_length` (`aout_FormatPrepare`).
    pub fn prepare(&mut self) {
        let nb = self.nb_channels();
        if nb > 0 {
            self.channels = nb as u8;
        }
        self.bitspersample = aout_bits_per_sample(self.format);
        if self.bitspersample > 0 {
            self.bytes_per_frame = (self.bitspersample / 8) * u32::from(self.channels);
            self.frame_length = 1;
        }
    }

    /// Assigns the standard WAVE channel mask for `self.channels` (`aout_SetWavePhysicalChannels`).
    pub fn set_wave_physical_channels(&mut self) {
        self.physical_channels = 0;
        let limit = usize::from(self.channels)
            .min(AOUT_CHAN_MAX)
            .min(VLC_WAVE_CHANNEL_ORDER.len());
        for &mask in &VLC_WAVE_CHANNEL_ORDER[..limit] {
            self.physical_channels |= mask;
        }
        self.prepare();
    }

    /// Formats the channel layout in human-readable form (`aout_FormatPrintChannels`).
    pub fn print_channels(&self) -> &'static str {
        if self.channel_type == AudioChannelType::Ambisonics {
            return "Ambisonics";
        }
        match self.physical_channels {
            AOUT_CHAN_LEFT => "Left",
            AOUT_CHAN_RIGHT => "Right",
            AOUT_CHAN_CENTER => "Mono",
            AOUT_CHANS_STEREO => {
                if (self.chan_mode & AOUT_CHANMODE_DOLBYSTEREO) != 0 {
                    "Dolby"
                } else if (self.chan_mode & AOUT_CHANMODE_DUALMONO) != 0 {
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
                if (self.chan_mode & AOUT_CHANMODE_DOLBYSTEREO) != 0 {
                    "Dolby/LFE"
                } else if (self.chan_mode & AOUT_CHANMODE_DUALMONO) != 0 {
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
}

/// Filter chain configuration (`aout_filters_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AoutFiltersCfg {
    pub remap: [i32; AOUT_CHANIDX_MAX],
    pub headphones: bool,
}

impl Default for AoutFiltersCfg {
    fn default() -> Self {
        Self {
            remap: AOUT_CHAN_REMAP_INIT,
            headphones: false,
        }
    }
}

/// Hot-plugged audio output device record (`aout_dev_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AoutDev {
    pub id: String,
    pub name: String,
}

/// Choice item stored on an audio output variable (`VLC_VAR_ADDCHOICE` / `VLC_VAR_GETCHOICES`).
#[derive(Debug, Clone, PartialEq)]
pub struct AoutVarChoice {
    pub value: VlcValue,
    pub text: String,
}

/// Variable entry on the audio output or its parent object.
#[derive(Debug, Clone, PartialEq)]
pub struct AoutVariable {
    pub value: VlcValue,
    pub text: Option<String>,
    pub choices: Vec<AoutVarChoice>,
    pub inherit: bool,
}

impl AoutVariable {
    fn new(value: VlcValue, inherit: bool) -> Self {
        Self {
            value,
            text: None,
            choices: Vec::new(),
            inherit,
        }
    }
}

/// Current sink information populated by the output backend during `start()` (`current_sink_info`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CurrentSinkInfo {
    pub headphones: bool,
}

/// Stream event sink receiving notifications from `output.c` (`vlc_aout_stream`).
pub trait VlcAoutStreamSink: Send + Sync {
    fn notify_timing(&self, system_ts: VlcTick, audio_ts: VlcTick);
    fn notify_drained(&self);
    fn request_restart(&self, mode: u32);
    fn notify_gain(&self, gain: f32);
}

/// Audio output module interface (`audio_output_t` callbacks).
pub trait AudioOutputBackend: Send + Sync {
    fn start(
        &mut self,
        fmt: &mut AudioSampleFormat,
        sink_info: &mut CurrentSinkInfo,
    ) -> VlcResult<()>;
    fn stop(&mut self);
    fn play(&mut self, block: VlcFrame, date: VlcTick);
    fn flush(&mut self);

    fn pause(&mut self, _pause: bool, _date: VlcTick) {}
    fn drain(&mut self) {}
    fn volume_set(&mut self, _vol: f32) -> VlcResult<()> {
        Err(VlcError::Unsupported("volume_set not implemented".to_string()))
    }
    fn mute_set(&mut self, _mute: bool) -> VlcResult<()> {
        Err(VlcError::Unsupported("mute_set not implemented".to_string()))
    }
    fn device_select(&mut self, _id: Option<&str>) -> VlcResult<()> {
        Err(VlcError::Unsupported("device_select not implemented".to_string()))
    }
}

/// Opaque handle representing a registered audio meter plugin (`vlc_audio_meter_plugin`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AoutMeterPlugin {
    pub id: u64,
    pub chain: String,
    pub owner_tag: String,
}

/// Audio meter state (`struct vlc_audio_meter`).
#[derive(Debug, Default)]
pub struct VlcAudioMeter {
    next_id: u64,
    pub plugins: Vec<AoutMeterPlugin>,
}

impl VlcAudioMeter {
    pub fn add_plugin(&mut self, chain: &str, owner_tag: &str) -> AoutMeterPlugin {
        self.next_id += 1;
        let plugin = AoutMeterPlugin {
            id: self.next_id,
            chain: chain.to_string(),
            owner_tag: owner_tag.to_string(),
        };
        self.plugins.push(plugin.clone());
        plugin
    }

    pub fn remove_plugin(&mut self, plugin_id: u64) -> bool {
        let before = self.plugins.len();
        self.plugins.retain(|p| p.id != plugin_id);
        self.plugins.len() != before
    }
}

/// Configuration snapshot supplied when creating an [`AudioOutput`] via [`aout_new`].
#[derive(Debug, Clone)]
pub struct AoutInitConfig {
    pub audio_visual: Option<String>,
    pub effect_list: Option<String>,
    pub has_visual_module: bool,
    pub has_spatialaudio_module: bool,
    pub has_equalizer_module: bool,
    pub audio_filter: String,
    pub replay_gain_mode: String,
    pub replay_gain_choices: Vec<(String, String)>,
    pub visual_extra_choices: Vec<(String, String)>,
    pub requested_stereo_mode: i64,
    pub requested_mix_mode: i64,
    pub audio_bitexact: bool,
    pub volume_step: f32,
}

impl Default for AoutInitConfig {
    fn default() -> Self {
        Self {
            audio_visual: None,
            effect_list: None,
            has_visual_module: false,
            has_spatialaudio_module: false,
            has_equalizer_module: false,
            audio_filter: String::new(),
            replay_gain_mode: "none".to_string(),
            replay_gain_choices: vec![
                ("none".to_string(), "None".to_string()),
                ("track".to_string(), "Track".to_string()),
                ("album".to_string(), "Album".to_string()),
            ],
            visual_extra_choices: Vec::new(),
            requested_stereo_mode: AOUT_VAR_CHAN_UNSET,
            requested_mix_mode: AOUT_MIX_MODE_UNSET,
            audio_bitexact: false,
            volume_step: AOUT_VOLUME_STEP_DEFAULT,
        }
    }
}

/// Parent object variable store receiving propagated `volume`, `mute`, `audio-device`, and `corks` updates.
#[derive(Debug, Default)]
pub struct ParentObjectVars {
    pub vars: Mutex<HashMap<String, VlcValue>>,
}

impl ParentObjectVars {
    pub fn set(&self, name: &str, value: VlcValue) {
        if let Ok(mut map) = self.vars.lock() {
            map.insert(name.to_string(), value);
        }
    }

    pub fn get(&self, name: &str) -> Option<VlcValue> {
        self.vars.lock().ok().and_then(|map| map.get(name).cloned())
    }

    pub fn inc_integer(&self, name: &str) {
        if let Ok(mut map) = self.vars.lock() {
            let next = match map.get(name) {
                Some(VlcValue::Int(v)) => v.saturating_add(1),
                _ => 1,
            };
            map.insert(name.to_string(), VlcValue::Int(next));
        }
    }

    pub fn dec_integer(&self, name: &str) {
        if let Ok(mut map) = self.vars.lock() {
            let next = match map.get(name) {
                Some(VlcValue::Int(v)) => v.saturating_sub(1),
                _ => -1,
            };
            map.insert(name.to_string(), VlcValue::Int(next));
        }
    }
}

struct AoutMutableState {
    backend: Option<Box<dyn AudioOutputBackend>>,
    main_stream: Option<Arc<dyn VlcAoutStreamSink>>,
    requested_stereo_mode: i64,
    requested_mix_mode: i64,
    current_sink_info: CurrentSinkInfo,
}

/// Internal owner state (`aout_owner_t`) paired with the audio output instance (`aout_instance_t`).
pub struct AudioOutput {
    state: Mutex<AoutMutableState>,
    dev_lock: Mutex<Vec<AoutDev>>,
    vp_lock: Mutex<VlcViewpoint>,
    vp_update: AtomicBool,
    meter: Mutex<VlcAudioMeter>,
    vars: Mutex<HashMap<String, AoutVariable>>,
    parent: Arc<ParentObjectVars>,
    rc: AtomicUsize,
    destroyed: AtomicBool,
    bitexact: bool,
    has_spatialaudio: bool,
    volume_step: f32,
}

/// Clamps a float into `[min, max]` (`clampf`).
#[inline]
pub fn clampf(value: f32, min: f32, max: f32) -> f32 {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

/// Creates and initializes an [`AudioOutput`] (`aout_New`).
///
/// Returns `None` if no backend is provided (`module_need_var` failure).
pub fn aout_new(
    parent: Arc<ParentObjectVars>,
    backend: Box<dyn AudioOutputBackend>,
    cfg: &AoutInitConfig,
) -> Arc<AudioOutput> {
    let mut vars = HashMap::new();

    // Audio output module callbacks ("volume", "mute", "device")
    vars.insert(
        "volume".to_string(),
        AoutVariable::new(VlcValue::Float(-1.0), false),
    );
    parent.set("volume", VlcValue::Float(-1.0));
    vars.insert(
        "mute".to_string(),
        AoutVariable::new(VlcValue::Bool(false), false),
    );
    vars.insert(
        "device".to_string(),
        AoutVariable::new(VlcValue::String(String::new()), false),
    );

    // Visualizations
    let mut audio_visual_var = AoutVariable::new(
        VlcValue::String(cfg.audio_visual.clone().unwrap_or_default()),
        true,
    );
    audio_visual_var.text = Some("Audio visualizations".to_string());
    vars.insert("audio-visual".to_string(), audio_visual_var);

    let mut visual_var = AoutVariable::new(VlcValue::String(String::new()), false);
    visual_var.text = Some("Visualizations".to_string());
    visual_var.choices.push(AoutVarChoice {
        value: VlcValue::String(String::new()),
        text: "Disable".to_string(),
    });
    visual_var.choices.push(AoutVarChoice {
        value: VlcValue::String("spectrometer".to_string()),
        text: "Spectrometer".to_string(),
    });
    visual_var.choices.push(AoutVarChoice {
        value: VlcValue::String("scope".to_string()),
        text: "Scope".to_string(),
    });
    visual_var.choices.push(AoutVarChoice {
        value: VlcValue::String("spectrum".to_string()),
        text: "Spectrum".to_string(),
    });
    visual_var.choices.push(AoutVarChoice {
        value: VlcValue::String("vuMeter".to_string()),
        text: "VU meter".to_string(),
    });
    for (val, text) in &cfg.visual_extra_choices {
        if val != "any" && val != "none" && val != "visual" {
            visual_var.choices.push(AoutVarChoice {
                value: VlcValue::String(val.clone()),
                text: text.clone(),
            });
        }
    }

    if let Some(vis) = &cfg.audio_visual {
        if !vis.is_empty()
            && !vis.eq_ignore_ascii_case("none")
            && !vis.eq_ignore_ascii_case("any")
        {
            if vis.eq_ignore_ascii_case("visual") {
                if cfg.has_visual_module {
                    if let Some(effect_list) = &cfg.effect_list {
                        visual_var.value = VlcValue::String(effect_list.clone());
                    }
                }
            } else {
                visual_var.value = VlcValue::String(vis.clone());
            }
        }
    }
    vars.insert("visual".to_string(), visual_var);

    // Audio filter
    let mut filter_var =
        AoutVariable::new(VlcValue::String(cfg.audio_filter.clone()), true);
    filter_var.text = Some("Audio filters".to_string());
    vars.insert("audio-filter".to_string(), filter_var);

    // Viewpoint
    vars.insert("viewpoint".to_string(), AoutVariable::new(VlcValue::Void, false));

    // Replay gain
    let mut rg_var = AoutVariable::new(
        VlcValue::String(cfg.replay_gain_mode.clone()),
        true,
    );
    rg_var.text = Some("Replay gain".to_string());
    for (val, text) in &cfg.replay_gain_choices {
        rg_var.choices.push(AoutVarChoice {
            value: VlcValue::String(val.clone()),
            text: text.clone(),
        });
    }
    vars.insert("audio-replay-gain-mode".to_string(), rg_var);

    // Stereo mode
    let mut stereo_var =
        AoutVariable::new(VlcValue::Int(cfg.requested_stereo_mode), true);
    stereo_var.text = Some("Stereo audio mode".to_string());
    vars.insert("stereo-mode".to_string(), stereo_var);

    // Mix mode
    let mut mix_var =
        AoutVariable::new(VlcValue::Int(cfg.requested_mix_mode), true);
    mix_var.text = Some("Audio mix mode".to_string());
    vars.insert("mix-mode".to_string(), mix_var);

    // Equalizer
    vars.insert(
        "equalizer-preamp".to_string(),
        AoutVariable::new(VlcValue::Float(0.0), cfg.has_equalizer_module),
    );
    vars.insert(
        "equalizer-bands".to_string(),
        AoutVariable::new(VlcValue::String(String::new()), cfg.has_equalizer_module),
    );
    vars.insert(
        "equalizer-preset".to_string(),
        AoutVariable::new(VlcValue::String(String::new()), cfg.has_equalizer_module),
    );

    Arc::new(AudioOutput {
        state: Mutex::new(AoutMutableState {
            backend: Some(backend),
            main_stream: None,
            requested_stereo_mode: cfg.requested_stereo_mode,
            requested_mix_mode: cfg.requested_mix_mode,
            current_sink_info: CurrentSinkInfo::default(),
        }),
        dev_lock: Mutex::new(Vec::new()),
        vp_lock: Mutex::new(VlcViewpoint::init()),
        vp_update: AtomicBool::new(false),
        meter: Mutex::new(VlcAudioMeter::default()),
        vars: Mutex::new(vars),
        parent,
        rc: AtomicUsize::new(1),
        destroyed: AtomicBool::new(false),
        bitexact: cfg.audio_bitexact,
        has_spatialaudio: cfg.has_spatialaudio_module,
        volume_step: cfg.volume_step,
    })
}

impl AudioOutput {
    /// Increments the internal reference count (`aout_Hold`).
    pub fn hold(self: &Arc<Self>) -> Arc<Self> {
        self.rc.fetch_add(1, Ordering::Relaxed);
        Arc::clone(self)
    }

    /// Decrements the internal reference count and tears down backend/device state when it reaches 0 (`aout_Release` / `aout_Destroy`).
    pub fn release(&self) -> bool {
        let prev = self.rc.fetch_sub(1, Ordering::AcqRel);
        if prev <= 1 {
            self.destroy();
            true
        } else {
            false
        }
    }

    fn destroy(&self) {
        if self.destroyed.swap(true, Ordering::AcqRel) {
            return;
        }
        if let Ok(mut state) = self.state.lock() {
            state.backend = None;
            state.main_stream = None;
        }
        if let Ok(mut meter) = self.meter.lock() {
            meter.plugins.clear();
        }
        self.set_var_float("volume", -1.0);
        if let Ok(mut devs) = self.dev_lock.lock() {
            devs.clear();
        }
    }

    /// Returns whether bit-exact audio output was requested at creation.
    pub fn is_bitexact(&self) -> bool {
        self.bitexact
    }

    /// Returns whether the output has been destroyed.
    pub fn is_destroyed(&self) -> bool {
        self.destroyed.load(Ordering::Acquire)
    }

    /// Reports current sink metadata (e.g. headphones flag).
    pub fn current_sink_info(&self) -> CurrentSinkInfo {
        self.state
            .lock()
            .map(|s| s.current_sink_info)
            .unwrap_or_default()
    }

    /// Copies the latest pending viewpoint if `vp_update` is set, clearing the dirty flag.
    pub fn take_viewpoint_update(&self) -> Option<VlcViewpoint> {
        if self.vp_update.swap(false, Ordering::AcqRel) {
            self.vp_lock.lock().ok().map(|vp| *vp)
        } else {
            None
        }
    }

    /// Reads a variable snapshot by name.
    pub fn get_var(&self, name: &str) -> Option<VlcValue> {
        self.vars
            .lock()
            .ok()
            .and_then(|vars| vars.get(name).map(|v| v.value.clone()))
    }

    /// Reads the choices registered for a variable (`VLC_VAR_GETCHOICES`).
    pub fn get_var_choices(&self, name: &str) -> Vec<AoutVarChoice> {
        self.vars
            .lock()
            .ok()
            .and_then(|vars| vars.get(name).map(|v| v.choices.clone()))
            .unwrap_or_default()
    }

    fn set_var_float(&self, name: &str, val: f32) {
        if let Ok(mut vars) = self.vars.lock() {
            if let Some(entry) = vars.get_mut(name) {
                entry.value = VlcValue::Float(val);
            }
        }
        if name == "volume" {
            self.parent.set("volume", VlcValue::Float(val));
        }
    }

    fn set_var_bool(&self, name: &str, val: bool) {
        if let Ok(mut vars) = self.vars.lock() {
            if let Some(entry) = vars.get_mut(name) {
                entry.value = VlcValue::Bool(val);
            }
        }
        if name == "mute" {
            self.parent.set("mute", VlcValue::Bool(val));
        }
    }

    fn set_var_string(&self, name: &str, val: &str) {
        if let Ok(mut vars) = self.vars.lock() {
            if let Some(entry) = vars.get_mut(name) {
                entry.value = VlcValue::String(val.to_string());
            }
        }
        if name == "device" {
            self.parent
                .set("audio-device", VlcValue::String(val.to_string()));
        }
    }

    fn clear_var_choices(&self, name: &str) {
        if let Ok(mut vars) = self.vars.lock() {
            if let Some(entry) = vars.get_mut(name) {
                entry.choices.clear();
            }
        }
    }

    fn add_var_choice(&self, name: &str, value: VlcValue, text: &str) {
        if let Ok(mut vars) = self.vars.lock() {
            if let Some(entry) = vars.get_mut(name) {
                entry.choices.push(AoutVarChoice {
                    value,
                    text: text.to_string(),
                });
            }
        }
    }

    fn set_var_int(&self, name: &str, val: i64) {
        if let Ok(mut vars) = self.vars.lock() {
            if let Some(entry) = vars.get_mut(name) {
                entry.value = VlcValue::Int(val);
            }
        }
    }

    /// `aout_TimingNotify`: forwards audio timing points to the active stream.
    pub fn timing_notify(&self, system_ts: VlcTick, audio_ts: VlcTick) {
        let stream = self.state.lock().ok().and_then(|s| s.main_stream.clone());
        if let Some(stream) = stream {
            stream.notify_timing(system_ts, audio_ts);
        }
    }

    /// `aout_DrainedNotify`: notifies the active stream that draining completed.
    pub fn drained_notify(&self) {
        let stream = self.state.lock().ok().and_then(|s| s.main_stream.clone());
        if let Some(stream) = stream {
            stream.notify_drained();
        }
    }

    /// `aout_VolumeNotify`: updates `"volume"` and copies it to parent (`var_Copy`).
    pub fn volume_notify(&self, volume: f32) {
        self.set_var_float("volume", volume);
    }

    /// `aout_MuteNotify`: updates `"mute"` and copies it to parent (`var_Copy`).
    pub fn mute_notify(&self, mute: bool) {
        self.set_var_bool("mute", mute);
    }

    /// `aout_PolicyNotify`: increments or decrements `"corks"` on the parent object.
    pub fn policy_notify(&self, cork: bool) {
        if cork {
            self.parent.inc_integer("corks");
        } else {
            self.parent.dec_integer("corks");
        }
    }

    /// `aout_DeviceNotify`: updates `"device"` and copies it to `"audio-device"` on parent.
    pub fn device_notify(&self, id: Option<&str>) {
        self.set_var_string("device", id.unwrap_or(""));
    }

    /// `aout_HotplugNotify`: adds, updates, or removes an audio device entry.
    pub fn hotplug_notify(&self, id: &str, name: Option<&str>) {
        if let Ok(mut devs) = self.dev_lock.lock() {
            let existing = devs.iter().position(|d| d.id == id);
            match (existing, name) {
                (None, Some(new_name)) => {
                    devs.push(AoutDev {
                        id: id.to_string(),
                        name: new_name.to_string(),
                    });
                }
                (Some(idx), Some(new_name)) => {
                    devs[idx].name = new_name.to_string();
                }
                (Some(idx), None) => {
                    devs.remove(idx);
                }
                (None, None) => {}
            }
        }
    }

    /// `aout_RestartNotify`: requests output or output+decoder restart on the active stream.
    pub fn restart_notify(&self, restart_dec: bool) {
        let stream = self.state.lock().ok().and_then(|s| s.main_stream.clone());
        if let Some(stream) = stream {
            let mode = if restart_dec {
                AOUT_RESTART_OUTPUT_DEC
            } else {
                AOUT_RESTART_OUTPUT
            };
            stream.request_restart(mode);
        }
    }

    /// `aout_InputRequestRestart`: requests a filter chain restart on the active stream.
    pub fn input_request_restart(&self) {
        let stream = self.state.lock().ok().and_then(|s| s.main_stream.clone());
        if let Some(stream) = stream {
            stream.request_restart(AOUT_RESTART_FILTERS);
        }
    }

    /// `aout_GainNotify`: forwards linear gain changes to the active stream.
    pub fn gain_notify(&self, gain: f32) -> VlcResult<()> {
        let stream = self.state.lock().ok().and_then(|s| s.main_stream.clone());
        if let Some(stream) = stream {
            stream.notify_gain(gain);
        }
        Ok(())
    }

    /// `FilterCallback`: updates `"audio-filter"` and restarts filters if changed.
    pub fn set_audio_filter(&self, new_filters: &str) {
        let changed = {
            if let Ok(mut vars) = self.vars.lock() {
                if let Some(entry) = vars.get_mut("audio-filter") {
                    let prev = match &entry.value {
                        VlcValue::String(s) => s.clone(),
                        _ => String::new(),
                    };
                    if prev != new_filters {
                        entry.value = VlcValue::String(new_filters.to_string());
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            }
        };
        if changed {
            self.input_request_restart();
        }
    }

    /// `StereoModeCallback`: updates `requested_stereo_mode` and requests output restart.
    pub fn set_stereo_mode(&self, mode: i64) {
        self.set_var_int("stereo-mode", mode);
        let stream = if let Ok(mut state) = self.state.lock() {
            state.requested_stereo_mode = mode;
            state.main_stream.clone()
        } else {
            None
        };
        if let Some(stream) = stream {
            stream.request_restart(AOUT_RESTART_OUTPUT);
        }
    }

    /// `MixModeCallback`: updates `requested_mix_mode` and requests output restart.
    pub fn set_mix_mode(&self, mode: i64) {
        self.set_var_int("mix-mode", mode);
        let stream = if let Ok(mut state) = self.state.lock() {
            state.requested_mix_mode = mode;
            state.main_stream.clone()
        } else {
            None
        };
        if let Some(stream) = stream {
            stream.request_restart(AOUT_RESTART_OUTPUT);
        }
    }

    /// `ViewpointCallback` + `aout_ChangeViewpoint`: stores a new viewpoint and flags update.
    pub fn change_viewpoint(&self, viewpoint: VlcViewpoint) {
        if let Ok(mut vp) = self.vp_lock.lock() {
            *vp = viewpoint;
            self.vp_update.store(true, Ordering::Relaxed);
        }
    }

    fn prepare_stereo_mode(&self, fmt: &AudioSampleFormat) -> i64 {
        if !fmt.is_linear() || fmt.channels != 2 {
            return AOUT_VAR_CHAN_UNSET;
        }

        self.add_var_choice("stereo-mode", VlcValue::Int(AOUT_VAR_CHAN_MONO), "Mono");

        let (mode_val, mode_txt) = if (fmt.chan_mode & AOUT_CHANMODE_DOLBYSTEREO) != 0 {
            (AOUT_VAR_CHAN_DOLBYS, "Dolby Surround")
        } else {
            (AOUT_VAR_CHAN_STEREO, "Stereo")
        };
        self.add_var_choice("stereo-mode", VlcValue::Int(mode_val), mode_txt);

        let default_mode = if (fmt.chan_mode & AOUT_CHANMODE_DUALMONO) != 0 {
            AOUT_VAR_CHAN_LEFT
        } else {
            mode_val
        };

        self.add_var_choice("stereo-mode", VlcValue::Int(AOUT_VAR_CHAN_LEFT), "Left");
        self.add_var_choice("stereo-mode", VlcValue::Int(AOUT_VAR_CHAN_RIGHT), "Right");
        self.add_var_choice(
            "stereo-mode",
            VlcValue::Int(AOUT_VAR_CHAN_RSTEREO),
            "Reverse stereo",
        );

        default_mode
    }

    fn update_stereo_mode(
        &self,
        mode: i64,
        fmt: &mut AudioSampleFormat,
        filters_cfg: &mut AoutFiltersCfg,
    ) {
        match mode {
            AOUT_VAR_CHAN_RSTEREO => {
                filters_cfg.remap[AOUT_CHANIDX_LEFT] = AOUT_CHANIDX_RIGHT as i32;
                filters_cfg.remap[AOUT_CHANIDX_RIGHT] = AOUT_CHANIDX_LEFT as i32;
            }
            AOUT_VAR_CHAN_STEREO => {}
            AOUT_VAR_CHAN_LEFT => {
                filters_cfg.remap[AOUT_CHANIDX_RIGHT] = AOUT_CHANIDX_DISABLE;
                fmt.physical_channels = AOUT_CHANS_MONO;
                fmt.prepare();
            }
            AOUT_VAR_CHAN_RIGHT => {
                filters_cfg.remap[AOUT_CHANIDX_LEFT] = AOUT_CHANIDX_DISABLE;
                fmt.physical_channels = AOUT_CHANS_MONO;
                fmt.prepare();
            }
            AOUT_VAR_CHAN_DOLBYS => {
                fmt.chan_mode = AOUT_CHANMODE_DOLBYSTEREO;
            }
            AOUT_VAR_CHAN_MONO => {
                for slot in &mut filters_cfg.remap {
                    *slot = AOUT_CHANIDX_LEFT as i32;
                }
            }
            _ => {}
        }

        self.set_var_int("stereo-mode", mode);
    }

    fn has_stereo_mode(&self, mode: i64) -> bool {
        self.get_var_choices("stereo-mode")
            .iter()
            .any(|c| c.value == VlcValue::Int(mode))
    }

    fn add_mix_mode_choice(
        &self,
        mode: i64,
        suffix: &str,
        fmt: Option<&AudioSampleFormat>,
    ) {
        let text = match fmt {
            None => suffix.to_string(),
            Some(f) => format!("{suffix}: {}", f.print_channels()),
        };
        self.add_var_choice("mix-mode", VlcValue::Int(mode), &text);
    }

    fn setup_mix_mode_choices(&self, fmt: &AudioSampleFormat) {
        if fmt.channels <= 2 {
            return;
        }

        if fmt.channel_type != AudioChannelType::Ambisonics || self.has_spatialaudio {
            self.add_mix_mode_choice(AOUT_MIX_MODE_UNSET, "Original", Some(fmt));
            self.add_mix_mode_choice(AOUT_MIX_MODE_STEREO, "Stereo", None);
        }

        if self.has_spatialaudio {
            self.add_mix_mode_choice(AOUT_MIX_MODE_BINAURAL, "Binaural", None);
        }

        if fmt.channel_type == AudioChannelType::Ambisonics && self.has_spatialaudio {
            return;
        }

        if fmt.physical_channels != AOUT_CHANS_4_0 {
            let fmt_4_0 = AudioSampleFormat {
                physical_channels: AOUT_CHANS_4_0,
                channels: 4,
                ..Default::default()
            };
            self.add_mix_mode_choice(AOUT_MIX_MODE_4_0, "4.0", Some(&fmt_4_0));
        }

        if fmt.physical_channels != AOUT_CHANS_5_1 {
            let fmt_5_1 = AudioSampleFormat {
                physical_channels: AOUT_CHANS_5_1,
                channels: 6,
                ..Default::default()
            };
            self.add_mix_mode_choice(AOUT_MIX_MODE_5_1, "5.1", Some(&fmt_5_1));
        }

        if fmt.physical_channels != AOUT_CHANS_7_1 {
            let fmt_7_1 = AudioSampleFormat {
                physical_channels: AOUT_CHANS_7_1,
                channels: 8,
                ..Default::default()
            };
            self.add_mix_mode_choice(AOUT_MIX_MODE_7_1, "7.1", Some(&fmt_7_1));
        }
    }

    fn has_mix_mode_choice(&self, mode: i64) -> bool {
        self.get_var_choices("mix-mode")
            .iter()
            .any(|c| c.value == VlcValue::Int(mode))
    }

    fn update_mix_mode(&self, mode: i64, fmt: &mut AudioSampleFormat) {
        match mode {
            AOUT_MIX_MODE_UNSET => {}
            AOUT_MIX_MODE_BINAURAL => {
                fmt.physical_channels = AOUT_CHANS_STEREO;
                fmt.chan_mode = AOUT_CHANMODE_BINAURAL;
            }
            AOUT_MIX_MODE_STEREO => {
                fmt.physical_channels = AOUT_CHANS_STEREO;
            }
            AOUT_MIX_MODE_4_0 => {
                fmt.physical_channels = AOUT_CHANS_4_0;
            }
            AOUT_MIX_MODE_5_1 => {
                fmt.physical_channels = AOUT_CHANS_5_1;
            }
            AOUT_MIX_MODE_7_1 => {
                fmt.physical_channels = AOUT_CHANS_7_1;
            }
            _ => {}
        }

        debug_assert!(mode == AOUT_VAR_CHAN_UNSET || self.has_mix_mode_choice(mode));
        self.set_var_int("mix-mode", mode);
    }

    /// Starts an audio output stream (`aout_OutputNew`).
    pub fn output_new(
        &self,
        stream: Arc<dyn VlcAoutStreamSink>,
        fmt: &mut AudioSampleFormat,
        input_profile: i32,
        filter_fmt: &mut AudioSampleFormat,
        filters_cfg: &mut AoutFiltersCfg,
    ) -> VlcResult<()> {
        let mut formats = [fmt.format, VlcFourcc::default(), VlcFourcc::default()];

        self.clear_var_choices("stereo-mode");
        self.clear_var_choices("mix-mode");

        let requested_mix_mode = self
            .state
            .lock()
            .map(|s| s.requested_mix_mode)
            .unwrap_or(AOUT_MIX_MODE_UNSET);

        if fmt.is_linear() {
            if fmt.channel_type == AudioChannelType::Bitmap && fmt.nb_channels() == 0 {
                if fmt.channels == 0 {
                    return Err(VlcError::InvalidArg(
                        "linear bitmap audio format has 0 channels".to_string(),
                    ));
                }
                fmt.set_wave_physical_channels();
            }

            if fmt.channel_type == AudioChannelType::Ambisonics {
                fmt.physical_channels = AOUT_CHANS_7_1;
            }

            // Try to stay in integer domain if possible for no/slow FPU.
            fmt.format = if fmt.bitspersample > 16 {
                VLC_CODEC_FL32
            } else {
                VLC_CODEC_S16N
            };
            formats[0] = fmt.format;

            self.setup_mix_mode_choices(fmt);

            if self.has_mix_mode_choice(requested_mix_mode) {
                self.update_mix_mode(requested_mix_mode, fmt);
            }

            fmt.prepare();
            if fmt.nb_channels() == 0 {
                return Err(VlcError::InvalidArg(
                    "prepared linear audio format has 0 channels".to_string(),
                ));
            }
        } else {
            match fmt.format {
                VLC_CODEC_DTS if input_profile > 0 => {
                    // DTSHD can be played as DTSHD or as DTS
                    formats[0] = VLC_CODEC_DTSHD;
                    formats[1] = VLC_CODEC_DTS;
                }
                VLC_CODEC_A52 if input_profile > 0 => {
                    // EAC3 can fall back to A52
                    formats[0] = VLC_CODEC_EAC3;
                    formats[1] = VLC_CODEC_A52;
                }
                _ => {}
            }
        }

        let stereo_mode = self.prepare_stereo_mode(fmt);
        if stereo_mode != AOUT_VAR_CHAN_UNSET && self.has_stereo_mode(stereo_mode) {
            self.update_stereo_mode(stereo_mode, fmt, filters_cfg);
        }

        let sink_headphones = {
            let mut state = self
                .state
                .lock()
                .map_err(|_| VlcError::Generic("audio output lock poisoned".to_string()))?;

            if state.main_stream.is_some() {
                return Err(VlcError::Generic(
                    "audio output already has an active main_stream".to_string(),
                ));
            }
            state.current_sink_info.headphones = false;

            let mut started = false;
            let mut last_err = VlcError::Generic("failed to start audio output".to_string());

            for &candidate in &formats {
                if candidate.0 == 0 {
                    break;
                }
                filter_fmt.format = candidate;
                fmt.format = candidate;

                let mut sink_info = CurrentSinkInfo::default();
                state.main_stream = Some(Arc::clone(&stream));
                let res = match state.backend.as_mut() {
                    Some(backend) => backend.start(fmt, &mut sink_info),
                    None => Err(VlcError::NoObj),
                };

                match res {
                    Ok(()) => {
                        state.current_sink_info = sink_info;
                        started = true;
                        break;
                    }
                    Err(e) => {
                        state.main_stream = None;
                        last_err = e;
                    }
                }
            }

            if !started {
                return Err(last_err);
            }

            state.current_sink_info.headphones
        };

        // Autoselect the headphones mode if available and if the user didn't request any mode
        if sink_headphones
            && requested_mix_mode == AOUT_VAR_CHAN_UNSET
            && fmt.physical_channels == AOUT_CHANS_STEREO
            && self.has_mix_mode_choice(AOUT_MIX_MODE_BINAURAL)
        {
            debug_assert_eq!(stereo_mode, AOUT_VAR_CHAN_UNSET);
            self.update_mix_mode(AOUT_MIX_MODE_BINAURAL, fmt);
        }

        fmt.prepare();
        if fmt.bytes_per_frame == 0 || fmt.frame_length == 0 {
            self.output_delete();
            return Err(VlcError::Generic(
                "audio output started with invalid frame geometry".to_string(),
            ));
        }

        Ok(())
    }

    /// Stops the active audio output stream (`aout_OutputDelete`).
    pub fn output_delete(&self) {
        if let Ok(mut state) = self.state.lock() {
            if let Some(backend) = state.backend.as_mut() {
                backend.stop();
            }
            state.main_stream = None;
        }
    }

    /// Plays a block of audio samples through the backend (`aout->play`).
    pub fn play(&self, block: VlcFrame, date: VlcTick) -> VlcResult<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("audio output lock poisoned".to_string()))?;
        let backend = state.backend.as_mut().ok_or(VlcError::NoObj)?;
        backend.play(block, date);
        Ok(())
    }

    /// Flushes playback buffers on the backend (`aout->flush`).
    pub fn flush(&self) -> VlcResult<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("audio output lock poisoned".to_string()))?;
        let backend = state.backend.as_mut().ok_or(VlcError::NoObj)?;
        backend.flush();
        Ok(())
    }

    /// Pauses or resumes playback on the backend (`aout->pause`).
    pub fn pause(&self, pause: bool, date: VlcTick) -> VlcResult<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("audio output lock poisoned".to_string()))?;
        let backend = state.backend.as_mut().ok_or(VlcError::NoObj)?;
        backend.pause(pause, date);
        Ok(())
    }

    /// Returns the current audio volume (`aout_VolumeGet`).
    pub fn volume_get(&self) -> f32 {
        match self.get_var("volume") {
            Some(VlcValue::Float(v)) => v,
            _ => -1.0,
        }
    }

    /// Sets the audio output volume via the backend (`aout_VolumeSet`).
    pub fn volume_set(&self, vol: f32) -> VlcResult<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("audio output lock poisoned".to_string()))?;
        match state.backend.as_mut() {
            Some(backend) => backend.volume_set(vol),
            None => Err(VlcError::NoObj),
        }
    }

    /// Adjusts the audio volume by `value` steps (`aout_VolumeUpdate`).
    ///
    /// Returns the resulting volume if the current volume is valid (`>= 0.0`) and `volume_set` succeeded.
    pub fn volume_update(&self, value: i32) -> VlcResult<f32> {
        let default_volume = AOUT_VOLUME_DEFAULT as f32;
        let step_size = self.volume_step / default_volume;
        let mut vol = self.volume_get();

        if vol < 0.0 || !step_size.is_finite() || step_size <= 0.0 {
            return Err(VlcError::Generic("audio volume unavailable".to_string()));
        }

        vol += (value as f32) * step_size;
        vol = (vol / step_size).round() * step_size;
        vol = clampf(vol, 0.0, (AOUT_VOLUME_MAX as f32) / default_volume);
        self.volume_set(vol)?;
        Ok(vol)
    }

    /// Gets the mute flag (`aout_MuteGet`), returning `None` if undefined.
    pub fn mute_get(&self) -> Option<bool> {
        match self.get_var("mute") {
            Some(VlcValue::Bool(b)) => Some(b),
            _ => None,
        }
    }

    /// Sets the mute flag via the backend (`aout_MuteSet`).
    pub fn mute_set(&self, mute: bool) -> VlcResult<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("audio output lock poisoned".to_string()))?;
        match state.backend.as_mut() {
            Some(backend) => backend.mute_set(mute),
            None => Err(VlcError::NoObj),
        }
    }

    /// Gets the currently selected device ID (`aout_DeviceGet`), returning `None` if empty/unset.
    pub fn device_get(&self) -> Option<String> {
        match self.get_var("device") {
            Some(VlcValue::String(s)) if !s.is_empty() => Some(s),
            _ => None,
        }
    }

    /// Selects an audio output device by ID (`aout_DeviceSet`).
    pub fn device_set(&self, id: Option<&str>) -> VlcResult<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("audio output lock poisoned".to_string()))?;
        match state.backend.as_mut() {
            Some(backend) => backend.device_select(id),
            None => Err(VlcError::NoObj),
        }
    }

    /// Returns a snapshot of available `(id, name)` device pairs (`aout_DevicesList`).
    pub fn devices_list(&self) -> Vec<AoutDev> {
        self.dev_lock
            .lock()
            .map(|devs| devs.clone())
            .unwrap_or_default()
    }

    /// Registers an audio meter plugin (`aout_AddMeterPlugin`).
    pub fn add_meter_plugin(&self, chain: &str, owner_tag: &str) -> VlcResult<AoutMeterPlugin> {
        let mut meter = self
            .meter
            .lock()
            .map_err(|_| VlcError::Generic("audio meter lock poisoned".to_string()))?;
        Ok(meter.add_plugin(chain, owner_tag))
    }

    /// Removes a previously registered audio meter plugin (`aout_RemoveMeterPlugin`).
    pub fn remove_meter_plugin(&self, plugin_id: u64) -> bool {
        self.meter
            .lock()
            .map(|mut meter| meter.remove_plugin(plugin_id))
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockStreamSink {
        restarts: Mutex<Vec<u32>>,
        gains: Mutex<Vec<f32>>,
        timings: Mutex<Vec<(VlcTick, VlcTick)>>,
        drained_count: AtomicUsize,
    }

    impl MockStreamSink {
        fn new() -> Self {
            Self {
                restarts: Mutex::new(Vec::new()),
                gains: Mutex::new(Vec::new()),
                timings: Mutex::new(Vec::new()),
                drained_count: AtomicUsize::new(0),
            }
        }
    }

    impl VlcAoutStreamSink for MockStreamSink {
        fn notify_timing(&self, system_ts: VlcTick, audio_ts: VlcTick) {
            self.timings.lock().unwrap().push((system_ts, audio_ts));
        }

        fn notify_drained(&self) {
            self.drained_count.fetch_add(1, Ordering::Relaxed);
        }

        fn request_restart(&self, mode: u32) {
            self.restarts.lock().unwrap().push(mode);
        }

        fn notify_gain(&self, gain: f32) {
            self.gains.lock().unwrap().push(gain);
        }
    }

    struct MockBackend {
        started_formats: Vec<VlcFourcc>,
        reject_dtshd: bool,
        report_headphones: bool,
        stopped: bool,
        volume: f32,
        muted: bool,
        selected_device: Option<String>,
    }

    impl MockBackend {
        fn new() -> Self {
            Self {
                started_formats: Vec::new(),
                reject_dtshd: false,
                report_headphones: false,
                stopped: false,
                volume: 1.0,
                muted: false,
                selected_device: None,
            }
        }
    }

    impl AudioOutputBackend for MockBackend {
        fn start(
            &mut self,
            fmt: &mut AudioSampleFormat,
            sink_info: &mut CurrentSinkInfo,
        ) -> VlcResult<()> {
            self.started_formats.push(fmt.format);
            if self.reject_dtshd && fmt.format == VLC_CODEC_DTSHD {
                return Err(VlcError::Unsupported("no DTS-HD".to_string()));
            }
            if !fmt.is_linear() {
                fmt.bytes_per_frame = 2048;
                fmt.frame_length = 512;
            }
            sink_info.headphones = self.report_headphones;
            Ok(())
        }

        fn stop(&mut self) {
            self.stopped = true;
        }

        fn play(&mut self, _block: VlcFrame, _date: VlcTick) {}
        fn flush(&mut self) {}

        fn volume_set(&mut self, vol: f32) -> VlcResult<()> {
            self.volume = vol;
            Ok(())
        }

        fn mute_set(&mut self, mute: bool) -> VlcResult<()> {
            self.muted = mute;
            Ok(())
        }

        fn device_select(&mut self, id: Option<&str>) -> VlcResult<()> {
            self.selected_device = id.map(|s| s.to_string());
            Ok(())
        }
    }

    #[test]
    fn test_hotplug_devices_and_parent_notifications() {
        let parent = Arc::new(ParentObjectVars::default());
        let aout = aout_new(
            Arc::clone(&parent),
            Box::new(MockBackend::new()),
            &AoutInitConfig::default(),
        );

        assert_eq!(aout.volume_get(), -1.0);
        assert_eq!(parent.get("volume"), Some(VlcValue::Float(-1.0)));

        aout.volume_notify(0.75);
        aout.mute_notify(true);
        aout.device_notify(Some("hw:0,0"));
        aout.policy_notify(true);
        aout.policy_notify(true);
        aout.policy_notify(false);

        assert_eq!(aout.volume_get(), 0.75);
        assert_eq!(parent.get("volume"), Some(VlcValue::Float(0.75)));
        assert_eq!(aout.mute_get(), Some(true));
        assert_eq!(parent.get("mute"), Some(VlcValue::Bool(true)));
        assert_eq!(aout.device_get().as_deref(), Some("hw:0,0"));
        assert_eq!(
            parent.get("audio-device"),
            Some(VlcValue::String("hw:0,0".to_string()))
        );
        assert_eq!(parent.get("corks"), Some(VlcValue::Int(1)));

        aout.hotplug_notify("dev1", Some("Speakers"));
        aout.hotplug_notify("dev2", Some("Headphones"));
        aout.hotplug_notify("dev1", Some("USB Speakers"));
        assert_eq!(aout.devices_list().len(), 2);
        assert_eq!(aout.devices_list()[0].name, "USB Speakers");

        aout.hotplug_notify("dev2", None);
        assert_eq!(
            aout.devices_list(),
            vec![AoutDev {
                id: "dev1".to_string(),
                name: "USB Speakers".to_string()
            }]
        );
    }

    #[test]
    fn test_output_new_linear_stereo_and_volume_update() {
        let parent = Arc::new(ParentObjectVars::default());
        let cfg = AoutInitConfig {
            requested_stereo_mode: AOUT_VAR_CHAN_STEREO,
            ..Default::default()
        };
        let aout = aout_new(parent, Box::new(MockBackend::new()), &cfg);
        let stream = Arc::new(MockStreamSink::new());

        let mut fmt = AudioSampleFormat {
            format: VLC_CODEC_S24L,
            rate: 48_000,
            physical_channels: 0,
            chan_mode: AOUT_CHANMODE_DUALMONO,
            channel_type: AudioChannelType::Bitmap,
            bitspersample: 24,
            channels: 2,
            ..Default::default()
        };
        let mut filter_fmt = fmt;
        let mut filters_cfg = AoutFiltersCfg::default();

        aout.output_new(
            Arc::clone(&stream) as Arc<dyn VlcAoutStreamSink>,
            &mut fmt,
            0,
            &mut filter_fmt,
            &mut filters_cfg,
        )
        .unwrap();

        // > 16-bit linear input upgrades to FL32, dual-mono defaults to Left channel remap
        assert_eq!(fmt.format, VLC_CODEC_FL32);
        assert_eq!(filter_fmt.format, VLC_CODEC_FL32);
        assert_eq!(fmt.physical_channels, AOUT_CHANS_MONO);
        assert_eq!(fmt.bytes_per_frame, 4);
        assert_eq!(filters_cfg.remap[AOUT_CHANIDX_RIGHT], AOUT_CHANIDX_DISABLE);

        aout.volume_notify(1.0);
        let updated = aout.volume_update(2).unwrap();
        let expected_step = AOUT_VOLUME_STEP_DEFAULT / (AOUT_VOLUME_DEFAULT as f32);
        assert!((updated - (1.0 + 2.0 * expected_step)).abs() < 1e-6);

        let clamped_max = aout.volume_update(100).unwrap();
        assert_eq!(
            clamped_max,
            (AOUT_VOLUME_MAX as f32) / (AOUT_VOLUME_DEFAULT as f32)
        );

        aout.output_delete();
    }

    #[test]
    fn test_passthrough_dtshd_fallback_and_stream_events() {
        let parent = Arc::new(ParentObjectVars::default());
        let mut backend = MockBackend::new();
        backend.reject_dtshd = true;
        let aout = aout_new(parent, Box::new(backend), &AoutInitConfig::default());
        let stream = Arc::new(MockStreamSink::new());

        let mut fmt = AudioSampleFormat {
            format: VLC_CODEC_DTS,
            rate: 48_000,
            physical_channels: AOUT_CHANS_5_1,
            channels: 6,
            ..Default::default()
        };
        let mut filter_fmt = fmt;
        let mut filters_cfg = AoutFiltersCfg::default();

        aout.output_new(
            Arc::clone(&stream) as Arc<dyn VlcAoutStreamSink>,
            &mut fmt,
            1,
            &mut filter_fmt,
            &mut filters_cfg,
        )
        .unwrap();

        assert_eq!(fmt.format, VLC_CODEC_DTS);
        assert_eq!(filter_fmt.format, VLC_CODEC_DTS);

        aout.timing_notify(vlc_tick_from_ms(100), vlc_tick_from_ms(80));
        aout.drained_notify();
        aout.restart_notify(true);
        aout.input_request_restart();
        aout.gain_notify(1.25).unwrap();

        assert_eq!(
            *stream.timings.lock().unwrap(),
            vec![(vlc_tick_from_ms(100), vlc_tick_from_ms(80))]
        );
        assert_eq!(stream.drained_count.load(Ordering::Relaxed), 1);
        assert_eq!(
            *stream.restarts.lock().unwrap(),
            vec![AOUT_RESTART_OUTPUT_DEC, AOUT_RESTART_FILTERS]
        );
        assert_eq!(*stream.gains.lock().unwrap(), vec![1.25]);
    }

    #[test]
    fn test_headphone_binaural_autoselect_viewpoint_and_meter_plugins() {
        let parent = Arc::new(ParentObjectVars::default());
        let mut backend = MockBackend::new();
        backend.report_headphones = true;
        let cfg = AoutInitConfig {
            has_spatialaudio_module: true,
            ..Default::default()
        };
        let aout = aout_new(parent, Box::new(backend), &cfg);
        let stream = Arc::new(MockStreamSink::new());

        let mut fmt = AudioSampleFormat {
            format: VLC_CODEC_S16N,
            rate: 48_000,
            physical_channels: AOUT_CHANS_5_1,
            channel_type: AudioChannelType::Bitmap,
            bitspersample: 16,
            channels: 6,
            ..Default::default()
        };
        let mut filter_fmt = fmt;
        let mut filters_cfg = AoutFiltersCfg::default();

        // Simulate a 5.1 stream with Stereo/Binaural choices where sink drops to Stereo + headphones
        // First verify ambisonics forces 7.1 and SpatialAudio limits choices
        let ambi_fmt = AudioSampleFormat {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            physical_channels: AOUT_CHANS_7_1,
            channel_type: AudioChannelType::Ambisonics,
            bitspersample: 32,
            channels: 8,
            ..Default::default()
        };
        aout.setup_mix_mode_choices(&ambi_fmt);
        assert!(aout.has_mix_mode_choice(AOUT_MIX_MODE_BINAURAL));
        assert!(!aout.has_mix_mode_choice(AOUT_MIX_MODE_5_1));

        // Now run output_new with 5.1 bitmap format
        aout.output_new(
            Arc::clone(&stream) as Arc<dyn VlcAoutStreamSink>,
            &mut fmt,
            0,
            &mut filter_fmt,
            &mut filters_cfg,
        )
        .unwrap();
        assert_eq!(fmt.format, VLC_CODEC_S16N);
        assert!(aout.current_sink_info().headphones);

        let vp = VlcViewpoint {
            yaw: 45.0,
            pitch: -10.0,
            roll: 0.0,
            fov: 90.0,
        };
        aout.change_viewpoint(vp);
        assert_eq!(aout.take_viewpoint_update(), Some(vp));
        assert_eq!(aout.take_viewpoint_update(), None);

        let plugin = aout.add_meter_plugin("ebur128", "loudness").unwrap();
        assert!(aout.remove_meter_plugin(plugin.id));
        assert!(!aout.remove_meter_plugin(plugin.id));

        let held = aout.hold();
        assert!(!held.release());
        assert!(aout.release());
        assert!(aout.is_destroyed());
    }
}
