//! Pure-Rust port of `videolan/vlc` `modules/audio_output/alsa.c` (and its
//! companion `modules/audio_output/volume.h` software amplification helpers).
//!
//! Original C module provenance:
//! - File: `modules/audio_output/alsa.c` (~1314 LOC)
//! - Copyright (C) 2000-2010 VLC authors and VideoLAN
//! - Copyright (C) 2009-2011 Rémi Denis-Courmont
//! - Authors: Henri Fallon, Jeffrey Baker, John Paul Lorenti,
//!   Arnaud de Bossoreille de Ribou
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! This self-contained safe Rust port reproduces the ALSA PCM playback state
//! machine, passthrough IEC-958/HDMI device parameterization, channel map
//! scoring and sample reordering, software gain/mute control, device
//! enumeration, and deterministic sample injection / timing reporting without
//! any `unsafe` blocks or external C FFI dependencies.

use std::collections::VecDeque;
use std::fmt;

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Module Metadata & Configuration Keys
// ---------------------------------------------------------------------------

pub const MODULE_SHORTNAME: &str = "ALSA";
pub const MODULE_DESCRIPTION: &str = "ALSA audio output";
pub const MODULE_CAPABILITY: &str = "audio output";
pub const MODULE_SCORE: i32 = 150;

pub const CFG_ALSA_AUDIO_DEVICE: &str = "alsa-audio-device";
pub const CFG_ALSA_AUDIO_CHANNELS: &str = "alsa-audio-channels";
pub const CFG_ALSA_PASSTHROUGH: &str = "alsa-passthrough";
pub const CFG_ALSA_GAIN: &str = "alsa-gain";
pub const CFG_VOLUME_SAVE: &str = "volume-save";
pub const CFG_MUTE: &str = "mute";

pub const DEFAULT_ALSA_DEVICE: &str = "default";
pub const DEFAULT_ALSA_GAIN: f32 = 1.0;
pub const ALSA_GAIN_MIN: f32 = 0.0;
pub const ALSA_GAIN_MAX: f32 = 8.0;

// ---------------------------------------------------------------------------
// Core Audio Output Constants & Codec FourCCs (from vlc_aout.h / vlc_fourcc.h)
// ---------------------------------------------------------------------------

/// Maximum number of mapped channels (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 15;

/// Number of samples in an A/52 frame (`A52_FRAME_NB`).
pub const A52_FRAME_NB: u32 = 1536;

/// Size of a frame for S/PDIF output (`AOUT_SPDIF_SIZE`).
pub const AOUT_SPDIF_SIZE: u32 = 6144;

/// Maximum advance of actual audio playback time to coded PTS (40 ms).
pub const AOUT_MAX_PTS_ADVANCE: VlcTick = vlc_tick_from_ms(40);

/// Minimum prepare time (`AOUT_MIN_PREPARE_TIME == AOUT_MAX_PTS_ADVANCE`).
pub const AOUT_MIN_PREPARE_TIME: VlcTick = AOUT_MAX_PTS_ADVANCE;

/// Maximum prepare time (2 s).
pub const AOUT_MAX_PREPARE_TIME: VlcTick = vlc_tick_from_sec(2);

/// Maximum advance time (`AOUT_MAX_PREPARE_TIME + 1 s`).
pub const AOUT_MAX_ADVANCE_TIME: VlcTick = AOUT_MAX_PREPARE_TIME + vlc_tick_from_sec(1);

// Audio codec FourCCs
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
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32L;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64L;

pub const VLC_CODEC_SPDIFL: VlcFourcc = VlcFourcc::from_bytes(*b"spdi");
pub const VLC_CODEC_SPDIFB: VlcFourcc = VlcFourcc::from_bytes(*b"spdb");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_DTSHD: VlcFourcc = VlcFourcc::from_bytes(*b"dtsh");
pub const VLC_CODEC_TRUEHD: VlcFourcc = VlcFourcc::from_bytes(*b"mlpa");
pub const VLC_CODEC_MLP: VlcFourcc = VlcFourcc::from_bytes(*b"mlp ");

// ---------------------------------------------------------------------------
// Channel Bitmasks & Ordering (from vlc_es.h / vlc_aout.h)
// ---------------------------------------------------------------------------

pub type VlcChannelMask = u16;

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
pub const AOUT_CHANS_STEREO: VlcChannelMask = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_4_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_4_1: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_5_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: VlcChannelMask = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: VlcChannelMask = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;

/// Standard VLC internal channel ordering (WG4), matching `pi_vlc_chan_order_wg4`.
pub const PI_VLC_CHAN_ORDER_WG4: [VlcChannelMask; AOUT_CHAN_MAX] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_FRONT_LEFT_CENTER,
    AOUT_CHAN_FRONT_RIGHT_CENTER,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_TOP_CENTER,
    AOUT_CHAN_TOP_FRONT_CENTER,
    AOUT_CHAN_TOP_FRONT_LEFT,
    AOUT_CHAN_TOP_FRONT_RIGHT,
];

/// Configured ALSA channel layout options (`channels[]` in `alsa.c`).
pub const ALSA_CHANNEL_OPTIONS: [VlcChannelMask; 7] = [
    AOUT_CHANS_MONO,
    AOUT_CHANS_STEREO,
    AOUT_CHANS_4_0,
    AOUT_CHANS_4_1,
    AOUT_CHANS_5_0,
    AOUT_CHANS_5_1,
    AOUT_CHANS_7_1,
];

/// Human-readable labels for `ALSA_CHANNEL_OPTIONS`.
pub const ALSA_CHANNEL_LABELS: [&str; 7] = [
    "Mono",
    "Stereo",
    "Surround 4.0",
    "Surround 4.1",
    "Surround 5.0",
    "Surround 5.1",
    "Surround 7.1",
];

// ---------------------------------------------------------------------------
// IEC-958 / S/PDIF Channel Status Constants (ALSA <alsa/asoundef.h>)
// ---------------------------------------------------------------------------

pub const IEC958_AES0_CON_EMPHASIS_NONE: u32 = 0x00;
pub const IEC958_AES0_NONAUDIO: u32 = 0x02;
pub const IEC958_AES1_CON_ORIGINAL: u32 = 0x80;
pub const IEC958_AES1_CON_PCM_CODER: u32 = 0x02;

pub const IEC958_AES3_CON_FS_44100: u32 = 0x00;
pub const IEC958_AES3_CON_FS_NOTID: u32 = 0x01;
pub const IEC958_AES3_CON_FS_48000: u32 = 0x02;
pub const IEC958_AES3_CON_FS_32000: u32 = 0x03;
pub const IEC958_AES3_CON_FS_22050: u32 = 0x04;
pub const IEC958_AES3_CON_FS_24000: u32 = 0x06;
pub const IEC958_AES3_CON_FS_88200: u32 = 0x08;
pub const IEC958_AES3_CON_FS_768000: u32 = 0x09;
pub const IEC958_AES3_CON_FS_96000: u32 = 0x0a;
pub const IEC958_AES3_CON_FS_176400: u32 = 0x0c;
pub const IEC958_AES3_CON_FS_192000: u32 = 0x0e;

// ALSA open mode flags
pub const SND_PCM_NONBLOCK: u32 = 0x0001;
pub const SND_PCM_NO_AUTO_RESAMPLE: u32 = 0x0001_0000;

// Negative POSIX-style ALSA error codes used in state recovery
pub const ALSA_ERR_EAGAIN: i32 = -11;
pub const ALSA_ERR_EPIPE: i32 = -32;
pub const ALSA_ERR_ESTRPIPE: i32 = -86;

// ---------------------------------------------------------------------------
// Enums & Format Structs
// ---------------------------------------------------------------------------

/// ALSA playback state (`pb_state_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum PbState {
    #[default]
    Idle,
    Playing,
    Paused,
}

/// Digital passthrough mode (`enum { PASSTHROUGH_NONE, PASSTHROUGH_SPDIF, PASSTHROUGH_HDMI }`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(i32)]
pub enum PassthroughMode {
    #[default]
    None = 0,
    Spdif = 1,
    Hdmi = 2,
}

impl PassthroughMode {
    pub const ALL: [Self; 3] = [Self::None, Self::Spdif, Self::Hdmi];
    pub const LABELS: [&'static str; 3] = ["None", "S/PDIF", "HDMI"];

    pub fn from_i64(val: i64) -> Self {
        match val {
            1 => Self::Spdif,
            2 => Self::Hdmi,
            _ => Self::None,
        }
    }
}

/// ALSA PCM sample formats (`snd_pcm_format_t` subset used by `alsa.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SndPcmFormat {
    Float64,
    Float,
    S32,
    S16,
    U8,
}

impl SndPcmFormat {
    /// Sample width in bytes per single channel sample.
    pub const fn bytes_per_sample(self) -> usize {
        match self {
            Self::Float64 => 8,
            Self::Float | Self::S32 => 4,
            Self::S16 => 2,
            Self::U8 => 1,
        }
    }

    /// Corresponding VLC native codec FourCC.
    pub const fn to_vlc_fourcc(self) -> VlcFourcc {
        match self {
            Self::Float64 => VLC_CODEC_FL64,
            Self::Float => VLC_CODEC_FL32,
            Self::S32 => VLC_CODEC_S32N,
            Self::S16 => VLC_CODEC_S16N,
            Self::U8 => VLC_CODEC_U8,
        }
    }
}

/// ALSA PCM stream state (`snd_pcm_state_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SndPcmState {
    Open,
    Setup,
    Prepared,
    Running,
    Xrun,
    Draining,
    Paused,
    Suspended,
    Disconnected,
}

/// ALSA channel map positions (`enum snd_pcm_chmap_position` subset).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SndChmapPosition {
    Unknown,
    Na,
    Mono,
    Fl,
    Fr,
    Rl,
    Rr,
    Fc,
    Lfe,
    Sl,
    Sr,
    Rc,
    Flc,
    Frc,
    Flh,
    Fch,
    Frh,
    Tc,
    Tfl,
    Tfr,
    Tfc,
    Other(u32),
}

/// ALSA channel map type (`enum snd_pcm_chmap_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SndChmapType {
    None = 0,
    Fixed = 1,
    Var = 2,
    Paired = 3,
}

/// ALSA channel map (`snd_pcm_chmap_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SndPcmChmap {
    pub pos: Vec<SndChmapPosition>,
}

/// ALSA channel map query entry (`snd_pcm_chmap_query_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SndPcmChmapQuery {
    pub map_type: SndChmapType,
    pub map: SndPcmChmap,
}

/// Audio channel representation type (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Audio sample format (`audio_sample_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_physical_channels: VlcChannelMask,
    pub i_chan_mode: u16,
    pub channel_type: AudioChannelType,
    pub i_bytes_per_frame: u32,
    pub i_frame_length: u32,
    pub i_bitspersample: u32,
    pub i_blockalign: u32,
    pub i_channels: u8,
}

impl Default for AudioSampleFormat {
    fn default() -> Self {
        Self {
            i_format: VLC_CODEC_FL32,
            i_rate: 48_000,
            i_physical_channels: AOUT_CHANS_STEREO,
            i_chan_mode: 0,
            channel_type: AudioChannelType::Bitmap,
            i_bytes_per_frame: 0,
            i_frame_length: 0,
            i_bitspersample: 32,
            i_blockalign: 8,
            i_channels: 2,
        }
    }
}

impl AudioSampleFormat {
    /// Mirrors `aout_FormatNbChannels`.
    pub const fn nb_channels(&self) -> u32 {
        self.i_physical_channels.count_ones()
    }

    /// Mirrors `AOUT_FMT_SPDIF`.
    pub fn is_spdif(&self) -> bool {
        self.i_format == VLC_CODEC_SPDIFL
            || self.i_format == VLC_CODEC_SPDIFB
            || self.i_format == VLC_CODEC_A52
            || self.i_format == VLC_CODEC_DTS
    }

    /// Mirrors `AOUT_FMT_HDMI`.
    pub fn is_hdmi(&self) -> bool {
        self.i_format == VLC_CODEC_EAC3
            || self.i_format == VLC_CODEC_DTSHD
            || self.i_format == VLC_CODEC_TRUEHD
            || self.i_format == VLC_CODEC_MLP
    }
}

// ---------------------------------------------------------------------------
// Tick / Sample Conversion Helpers
// ---------------------------------------------------------------------------

/// Converts a `VlcTick` duration (in microseconds) to sample frames at `rate` Hz.
/// Mirrors `samples_from_vlc_tick(t, rate)`.
pub const fn samples_from_vlc_tick(tick: VlcTick, rate: u32) -> i64 {
    if rate == 0 || tick <= 0 {
        return 0;
    }
    ((tick as i128 * rate as i128) / CLOCK_FREQ as i128) as i64
}

/// Converts a sample frame count at `rate` Hz to `VlcTick` (microseconds).
/// Mirrors `vlc_tick_from_samples(samples, rate)`.
pub const fn vlc_tick_from_samples(samples: i64, rate: u32) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    ((samples as i128 * CLOCK_FREQ as i128) / rate as i128) as VlcTick
}

// ---------------------------------------------------------------------------
// IEC-958 Passthrough Helpers
// ---------------------------------------------------------------------------

/// Maps an integer audio sampling rate to its IEC-958 AES3 sampling-frequency code.
pub const fn iec958_aes3_con_fs(rate: u32) -> u32 {
    match rate {
        44_100 => IEC958_AES3_CON_FS_44100,
        48_000 => IEC958_AES3_CON_FS_48000,
        32_000 => IEC958_AES3_CON_FS_32000,
        22_050 => IEC958_AES3_CON_FS_22050,
        24_000 => IEC958_AES3_CON_FS_24000,
        88_200 => IEC958_AES3_CON_FS_88200,
        768_000 => IEC958_AES3_CON_FS_768000,
        96_000 => IEC958_AES3_CON_FS_96000,
        176_400 => IEC958_AES3_CON_FS_176400,
        192_000 => IEC958_AES3_CON_FS_192000,
        _ => IEC958_AES3_CON_FS_NOTID,
    }
}

/// Builds the ALSA passthrough device string with IEC-958 AES0..AES3 parameters,
/// reproducing the device-selection and formatting logic in `Start()`.
pub fn build_passthrough_device(
    base_device: &str,
    passthrough: PassthroughMode,
    rate: u32,
) -> String {
    if passthrough == PassthroughMode::None {
        return base_device.to_string();
    }

    let device = if base_device == "default" {
        match passthrough {
            PassthroughMode::Hdmi => "hdmi",
            PassthroughMode::Spdif => "iec958",
            PassthroughMode::None => base_device,
        }
    } else {
        base_device
    };

    let mut opt: Option<&str> = None;
    if let Some(rest) = device.strip_prefix("iec958") {
        opt = Some(rest);
    }
    if let Some(rest) = device.strip_prefix("hdmi") {
        opt = Some(rest);
    }

    let sep = match opt {
        Some(rest) if rest.starts_with(':') => Some(','),
        Some("") => Some(':'),
        _ => None,
    };

    if let Some(sep) = sep {
        let aes0 = IEC958_AES0_CON_EMPHASIS_NONE | IEC958_AES0_NONAUDIO;
        let aes1 = IEC958_AES1_CON_ORIGINAL | IEC958_AES1_CON_PCM_CODER;
        let aes2 = 0u32;
        let aes3 = iec958_aes3_con_fs(rate);
        format!("{device}{sep}AES0=0x{aes0:x},AES1=0x{aes1:x},AES2=0x{aes2:x},AES3=0x{aes3:x}")
    } else {
        device.to_string()
    }
}

// ---------------------------------------------------------------------------
// Channel Mapping & Reordering (`vlc_chans`, `Map2Mask`, `SetupChannels*`)
// ---------------------------------------------------------------------------

/// Translates an ALSA `snd_pcm_chmap_position` to its VLC channel bit (`vlc_chans[]`).
pub const fn chmap_position_to_vlc_chan(pos: SndChmapPosition) -> VlcChannelMask {
    match pos {
        SndChmapPosition::Mono => AOUT_CHAN_CENTER,
        SndChmapPosition::Fl => AOUT_CHAN_LEFT,
        SndChmapPosition::Fr => AOUT_CHAN_RIGHT,
        SndChmapPosition::Rl => AOUT_CHAN_REARLEFT,
        SndChmapPosition::Rr => AOUT_CHAN_REARRIGHT,
        SndChmapPosition::Fc => AOUT_CHAN_CENTER,
        SndChmapPosition::Lfe => AOUT_CHAN_LFE,
        SndChmapPosition::Sl => AOUT_CHAN_MIDDLELEFT,
        SndChmapPosition::Sr => AOUT_CHAN_MIDDLERIGHT,
        SndChmapPosition::Rc => AOUT_CHAN_REARCENTER,
        SndChmapPosition::Flc => AOUT_CHAN_FRONT_LEFT_CENTER,
        SndChmapPosition::Frc => AOUT_CHAN_FRONT_RIGHT_CENTER,
        SndChmapPosition::Flh | SndChmapPosition::Tfl => AOUT_CHAN_TOP_FRONT_LEFT,
        SndChmapPosition::Fch | SndChmapPosition::Tfc => AOUT_CHAN_TOP_FRONT_CENTER,
        SndChmapPosition::Frh | SndChmapPosition::Tfr => AOUT_CHAN_TOP_FRONT_RIGHT,
        SndChmapPosition::Tc => AOUT_CHAN_TOP_CENTER,
        SndChmapPosition::Unknown | SndChmapPosition::Na | SndChmapPosition::Other(_) => 0,
    }
}

/// Converts an ALSA channel map to a VLC channel bitmask (`Map2Mask`).
/// Returns `None` if any position is unsupported or duplicated.
pub fn map2mask(map: &SndPcmChmap, logs: &mut Vec<String>) -> Option<VlcChannelMask> {
    let mut mask: VlcChannelMask = 0;

    for (i, &pos) in map.pos.iter().enumerate() {
        let vlc_chan = chmap_position_to_vlc_chan(pos);
        if vlc_chan == 0 {
            logs.push(format!("dbg: unsupported channel {i} position {pos:?}"));
            return None;
        }
        if (mask & vlc_chan) != 0 {
            logs.push(format!("dbg: duplicate channel {i} position {pos:?}"));
            return None;
        }
        mask |= vlc_chan;
    }

    Some(mask)
}

/// Pure-Rust implementation of `aout_CheckChannelReorder`.
///
/// Computes the permutation table `table` mapping `chan_order_in` (defaulting
/// to `PI_VLC_CHAN_ORDER_WG4`) to `chan_order_out` for all active channels in
/// `mask`. Returns the number of channels if reordering is required, or `0` if
/// the input and output orderings are already identical.
pub fn aout_check_channel_reorder(
    chan_order_in: Option<&[VlcChannelMask]>,
    chan_order_out: &[VlcChannelMask],
    mask: VlcChannelMask,
    table: &mut [u8; AOUT_CHAN_MAX],
) -> u32 {
    let order_in = chan_order_in.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);

    let mut in_channels = [0u16; AOUT_CHAN_MAX];
    let mut out_channels = [0u16; AOUT_CHAN_MAX];

    let mut nb_in = 0usize;
    for &c in order_in {
        if c == 0 {
            break;
        }
        if (mask & c) != 0 && nb_in < AOUT_CHAN_MAX {
            in_channels[nb_in] = c;
            nb_in += 1;
        }
    }

    let mut nb_out = 0usize;
    for &c in chan_order_out {
        if c == 0 {
            break;
        }
        if (mask & c) != 0 && nb_out < AOUT_CHAN_MAX {
            out_channels[nb_out] = c;
            nb_out += 1;
        }
    }

    let channels = nb_in.min(nb_out);
    if channels == 0 {
        return 0;
    }

    let mut identity = true;
    for (in_idx, &ch) in in_channels[..channels].iter().enumerate() {
        let out_idx = out_channels[..channels]
            .iter()
            .position(|&oc| oc == ch)
            .unwrap_or(in_idx);
        table[in_idx] = out_idx as u8;
        if out_idx != in_idx {
            identity = false;
        }
    }

    if identity { 0 } else { channels as u32 }
}

/// Pure-Rust implementation of `aout_ChannelReorder`.
///
/// Reorders interleaved audio samples in `buf` in place according to
/// `chans_table` (`table[in_ch] = out_ch`).
pub fn aout_channel_reorder(
    buf: &mut [u8],
    channels: u8,
    chans_table: &[u8],
    format: VlcFourcc,
) {
    let ch = channels as usize;
    if ch <= 1 || ch > AOUT_CHAN_MAX || chans_table.len() < ch {
        return;
    }

    let sample_bytes = if format == VLC_CODEC_U8 {
        1
    } else if format == VLC_CODEC_S16N || format == VLC_CODEC_S16B || format == VLC_CODEC_S16L {
        2
    } else if format == VLC_CODEC_S32N
        || format == VLC_CODEC_S32B
        || format == VLC_CODEC_S32L
        || format == VLC_CODEC_FL32
        || format == VLC_CODEC_F32B
        || format == VLC_CODEC_F32L
    {
        4
    } else if format == VLC_CODEC_FL64 || format == VLC_CODEC_F64B || format == VLC_CODEC_F64L {
        8
    } else {
        return;
    };

    let frame_bytes = ch * sample_bytes;
    if frame_bytes == 0 || buf.len() < frame_bytes {
        return;
    }

    let mut scratch = [0u8; AOUT_CHAN_MAX * 8];
    for frame in buf.chunks_exact_mut(frame_bytes) {
        scratch[..frame_bytes].copy_from_slice(frame);
        for (in_ch, &out_ch_u8) in chans_table[..ch].iter().enumerate() {
            let out_ch = out_ch_u8 as usize;
            if out_ch < ch {
                let src_start = in_ch * sample_bytes;
                let dst_start = out_ch * sample_bytes;
                frame[dst_start..dst_start + sample_bytes]
                    .copy_from_slice(&scratch[src_start..src_start + sample_bytes]);
            }
        }
    }
}

/// Compares a fixed ALSA channels map with the VLC channels order (`SetupChannelsFixed`).
pub fn setup_channels_fixed(
    map: &SndPcmChmap,
    maskp: &mut VlcChannelMask,
    tab: &mut [u8; AOUT_CHAN_MAX],
) -> u8 {
    let mut chans_out = [0u16; AOUT_CHAN_MAX + 1];
    let mut mask: VlcChannelMask = 0;

    for (i, &pos) in map.pos.iter().take(AOUT_CHAN_MAX).enumerate() {
        let vlc_chan = chmap_position_to_vlc_chan(pos);
        chans_out[i] = vlc_chan;
        mask |= vlc_chan;
    }

    *maskp = mask;
    aout_check_channel_reorder(None, &chans_out, mask, tab) as u8
}

/// Negotiates channels mapping against ALSA `query_chmaps` (`SetupChannels`).
pub fn setup_channels(
    pcm: &dyn AlsaPcm,
    mask: &mut VlcChannelMask,
    tab: &mut [u8; AOUT_CHAN_MAX],
    logs: &mut Vec<String>,
) -> u8 {
    let Some(maps) = pcm.query_chmaps() else {
        logs.push("dbg: channels map not provided".to_string());
        return 0;
    };

    let mut best_offset = 0usize;
    let mut best_score = 0u32;

    for (idx, query) in maps.iter().enumerate() {
        match query.map_type {
            SndChmapType::Fixed | SndChmapType::Paired | SndChmapType::Var => {}
            other => {
                logs.push(format!("err: unknown channels map type {:?}", other));
                continue;
            }
        }

        let Some(chans) = map2mask(&query.map, logs) else {
            continue;
        };

        let score = ((chans & *mask).count_ones() << 8) | (255 - chans.count_ones());
        if score > best_score {
            best_offset = idx;
            best_score = score;
        }
    }

    if best_score == 0 {
        logs.push("err: cannot find supported channels map".to_string());
        return 0;
    }

    let chosen = &maps[best_offset];
    logs.push(format!(
        "dbg: using channels map {}, type {:?}, {} channel(s)",
        best_offset,
        chosen.map_type,
        chosen.map.pos.len()
    ));

    setup_channels_fixed(&chosen.map, mask, tab)
}

// ---------------------------------------------------------------------------
// ALSA Backend & PCM Abstraction (Pure-Rust Safe Interface)
// ---------------------------------------------------------------------------

/// Enumerated ALSA device entry (`id` + single-line `desc`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AlsaDeviceHint {
    pub id: String,
    pub desc: String,
}

/// ALSA PCM device metadata (`snd_pcm_info_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AlsaPcmInfo {
    pub name: String,
    pub id: String,
    pub subdevice_name: String,
}

/// Hardware parameters requested during `Start()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AlsaHwConfigRequest {
    pub format: SndPcmFormat,
    pub channels: u32,
    pub rate: u32,
    pub period_time_us: u32,
    pub buffer_time_us: u32,
    pub disable_resample: bool,
    pub interleaved: bool,
}

/// Committed hardware parameters returned by the ALSA device.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AlsaHwConfigResult {
    pub format: SndPcmFormat,
    pub channels: u32,
    pub rate: u32,
    pub period_time_us: u32,
    pub buffer_time_us: u32,
    pub can_pause: bool,
}

/// Outcome of `pcm_write`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PcmWriteOutcome {
    Written(usize),
    Again,
    Error(i32),
}

/// Trait representing an open ALSA PCM stream (`snd_pcm_t`).
pub trait AlsaPcm: Send {
    fn info(&self) -> Option<AlsaPcmInfo>;
    fn dump(&self) -> String;
    fn status_dump(&self) -> String;
    fn state(&self) -> SndPcmState;
    fn recover(&mut self, err: i32, silent: bool) -> i32;
    fn prepare(&mut self) -> i32;
    fn drop_pcm(&mut self) -> i32;
    fn drain(&mut self) -> i32;
    fn pause(&mut self, pause: bool) -> i32;
    fn delay(&self) -> Result<i64, i32>;
    fn writei(&mut self, buffer: &[u8], frames: usize) -> Result<usize, i32>;
    fn frames_to_bytes(&self, frames: usize) -> usize;
    fn test_format(&self, format: SndPcmFormat) -> bool;
    fn query_chmaps(&self) -> Option<Vec<SndPcmChmapQuery>>;
    fn hw_params_configure(&mut self, req: &AlsaHwConfigRequest) -> Result<AlsaHwConfigResult, i32>;
    fn sw_params_configure(&mut self, start_threshold: u32) -> Result<(), i32>;
    fn close(&mut self);
}

/// Trait representing an ALSA device registry / opener.
pub trait AlsaBackend: Send {
    fn device_name_hints(&self) -> Result<Vec<AlsaDeviceHint>, i32>;
    fn pcm_open(&mut self, device: &str, mode: u32) -> Result<Box<dyn AlsaPcm>, i32>;
}

/// Formats an ALSA error code into a human-readable message (`snd_strerror`).
pub fn snd_strerror(err: i32) -> &'static str {
    match err {
        0 => "Success",
        ALSA_ERR_EAGAIN => "Resource temporarily unavailable",
        ALSA_ERR_EPIPE => "Broken pipe (underrun)",
        ALSA_ERR_ESTRPIPE => "Streams pipe error (suspended)",
        -19 => "No such device",
        -16 => "Device or resource busy",
        -22 => "Invalid argument",
        -38 => "Function not implemented",
        _ => "ALSA error",
    }
}

/// Enumerates ALSA output devices (`EnumDevices`), replacing newlines in
/// descriptions with spaces and guaranteeing a `"default"` entry.
pub fn enum_devices(backend: &dyn AlsaBackend) -> VlcResult<Vec<AlsaDeviceHint>> {
    let raw = backend
        .device_name_hints()
        .map_err(|e| VlcError::Io(format!("snd_device_name_hint failed: {}", snd_strerror(e))))?;

    let mut out = Vec::with_capacity(raw.len() + 1);
    let mut hinted_default = false;

    for entry in raw {
        let desc = if entry.desc.is_empty() {
            entry.id.clone()
        } else {
            entry.desc.replace('\n', " ")
        };
        if entry.id == DEFAULT_ALSA_DEVICE {
            hinted_default = true;
        }
        out.push(AlsaDeviceHint { id: entry.id, desc });
    }

    if !hinted_default {
        out.push(AlsaDeviceHint {
            id: DEFAULT_ALSA_DEVICE.to_string(),
            desc: "Default".to_string(),
        });
    }

    Ok(out)
}

/// Recovers an ALSA PCM stream from `XRUN` or `SUSPENDED` (`recover_from_pcm_state`).
pub fn recover_from_pcm_state(pcm: &mut dyn AlsaPcm) -> i32 {
    let err = match pcm.state() {
        SndPcmState::Running | SndPcmState::Paused => return 0,
        SndPcmState::Xrun => ALSA_ERR_EPIPE,
        SndPcmState::Suspended => ALSA_ERR_ESTRPIPE,
        _ => 0,
    };

    if err != 0 {
        pcm.recover(err, true)
    } else {
        -1
    }
}

/// Writes interleaved frames to the ALSA PCM device (`PcmWrite`), recovering
/// automatically on transient xrun/suspend errors.
pub fn pcm_write(
    pcm: &mut dyn AlsaPcm,
    buffer: &[u8],
    samples: usize,
    logs: &mut Vec<String>,
) -> PcmWriteOutcome {
    match pcm.writei(buffer, samples) {
        Ok(written) => PcmWriteOutcome::Written(written),
        Err(ALSA_ERR_EAGAIN) => PcmWriteOutcome::Again,
        Err(err) => {
            let val = pcm.recover(err, true);
            if val != 0 {
                logs.push(format!(
                    "err: cannot recover playback stream: {}",
                    snd_strerror(val)
                ));
                logs.push(format!("dbg: current status:\n{}", pcm.status_dump()));
                PcmWriteOutcome::Error(err)
            } else {
                logs.push(format!(
                    "warn: cannot write samples: {}",
                    snd_strerror(err)
                ));
                PcmWriteOutcome::Again
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Simulated Pure-Rust ALSA Backend (Deterministic, Zero FFI)
// ---------------------------------------------------------------------------

/// Configurable in-memory ALSA PCM stream for pure-Rust execution & tests.
#[derive(Debug, Clone)]
pub struct SimulatedAlsaPcm {
    pub device_name: String,
    pub pcm_state: SndPcmState,
    pub supported_formats: Vec<SndPcmFormat>,
    pub chmaps: Option<Vec<SndPcmChmapQuery>>,
    pub can_pause: bool,
    pub active_format: SndPcmFormat,
    pub active_channels: u32,
    pub active_rate: u32,
    pub delay_frames: i64,
    pub drain_calls_remaining: u32,
    pub written_bytes: Vec<u8>,
    pub written_frames: usize,
    pub dropped_count: u32,
    pub prepared_count: u32,
    pub closed: bool,
}

impl SimulatedAlsaPcm {
    pub fn new(device_name: impl Into<String>) -> Self {
        Self {
            device_name: device_name.into(),
            pcm_state: SndPcmState::Open,
            supported_formats: vec![
                SndPcmFormat::Float64,
                SndPcmFormat::Float,
                SndPcmFormat::S32,
                SndPcmFormat::S16,
                SndPcmFormat::U8,
            ],
            chmaps: Some(vec![
                SndPcmChmapQuery {
                    map_type: SndChmapType::Fixed,
                    map: SndPcmChmap {
                        pos: vec![SndChmapPosition::Fl, SndChmapPosition::Fr],
                    },
                },
                SndPcmChmapQuery {
                    map_type: SndChmapType::Fixed,
                    map: SndPcmChmap {
                        pos: vec![
                            SndChmapPosition::Fl,
                            SndChmapPosition::Fr,
                            SndChmapPosition::Rl,
                            SndChmapPosition::Rr,
                            SndChmapPosition::Fc,
                            SndChmapPosition::Lfe,
                        ],
                    },
                },
            ]),
            can_pause: true,
            active_format: SndPcmFormat::Float,
            active_channels: 2,
            active_rate: 48_000,
            delay_frames: 0,
            drain_calls_remaining: 0,
            written_bytes: Vec::new(),
            written_frames: 0,
            dropped_count: 0,
            prepared_count: 0,
            closed: false,
        }
    }
}

impl AlsaPcm for SimulatedAlsaPcm {
    fn info(&self) -> Option<AlsaPcmInfo> {
        Some(AlsaPcmInfo {
            name: self.device_name.clone(),
            id: "pcm0p".to_string(),
            subdevice_name: "subdevice #0".to_string(),
        })
    }

    fn dump(&self) -> String {
        format!(
            "Simulated ALSA PCM '{}' ({} Hz, {} ch, {:?})",
            self.device_name, self.active_rate, self.active_channels, self.active_format
        )
    }

    fn status_dump(&self) -> String {
        format!(
            "state={:?} delay_frames={} written_frames={}",
            self.pcm_state, self.delay_frames, self.written_frames
        )
    }

    fn state(&self) -> SndPcmState {
        self.pcm_state
    }

    fn recover(&mut self, err: i32, _silent: bool) -> i32 {
        if err == ALSA_ERR_EPIPE || err == ALSA_ERR_ESTRPIPE {
            self.pcm_state = SndPcmState::Prepared;
            0
        } else {
            err
        }
    }

    fn prepare(&mut self) -> i32 {
        self.pcm_state = SndPcmState::Prepared;
        self.prepared_count += 1;
        0
    }

    fn drop_pcm(&mut self) -> i32 {
        self.pcm_state = SndPcmState::Setup;
        self.delay_frames = 0;
        self.dropped_count += 1;
        0
    }

    fn drain(&mut self) -> i32 {
        if self.drain_calls_remaining > 0 {
            self.drain_calls_remaining -= 1;
            self.pcm_state = SndPcmState::Draining;
            return ALSA_ERR_EAGAIN;
        }
        self.pcm_state = SndPcmState::Setup;
        self.delay_frames = 0;
        0
    }

    fn pause(&mut self, pause: bool) -> i32 {
        if !self.can_pause {
            return -38;
        }
        self.pcm_state = if pause {
            SndPcmState::Paused
        } else {
            SndPcmState::Running
        };
        0
    }

    fn delay(&self) -> Result<i64, i32> {
        Ok(self.delay_frames)
    }

    fn writei(&mut self, buffer: &[u8], frames: usize) -> Result<usize, i32> {
        if self.pcm_state == SndPcmState::Xrun {
            return Err(ALSA_ERR_EPIPE);
        }
        let frame_bytes = self.frames_to_bytes(1);
        let max_frames = if frame_bytes == 0 {
            0
        } else {
            frames.min(buffer.len() / frame_bytes)
        };
        let byte_count = max_frames * frame_bytes;
        self.written_bytes.extend_from_slice(&buffer[..byte_count]);
        self.written_frames += max_frames;
        self.delay_frames += max_frames as i64;
        self.pcm_state = SndPcmState::Running;
        Ok(max_frames)
    }

    fn frames_to_bytes(&self, frames: usize) -> usize {
        frames * (self.active_channels as usize) * self.active_format.bytes_per_sample()
    }

    fn test_format(&self, format: SndPcmFormat) -> bool {
        self.supported_formats.contains(&format)
    }

    fn query_chmaps(&self) -> Option<Vec<SndPcmChmapQuery>> {
        self.chmaps.clone()
    }

    fn hw_params_configure(&mut self, req: &AlsaHwConfigRequest) -> Result<AlsaHwConfigResult, i32> {
        if !self.test_format(req.format) || req.channels == 0 || req.rate == 0 {
            return Err(-22);
        }
        self.active_format = req.format;
        self.active_channels = req.channels;
        self.active_rate = req.rate;
        self.pcm_state = SndPcmState::Setup;
        Ok(AlsaHwConfigResult {
            format: req.format,
            channels: req.channels,
            rate: req.rate,
            period_time_us: req.period_time_us,
            buffer_time_us: req.buffer_time_us,
            can_pause: self.can_pause,
        })
    }

    fn sw_params_configure(&mut self, _start_threshold: u32) -> Result<(), i32> {
        Ok(())
    }

    fn close(&mut self) {
        self.closed = true;
    }
}

/// Simulated ALSA device registry for standalone pure-Rust operation & testing.
#[derive(Debug, Clone)]
pub struct SimulatedAlsaBackend {
    pub hints: Vec<AlsaDeviceHint>,
    pub default_can_pause: bool,
    pub supported_formats: Vec<SndPcmFormat>,
    pub chmaps: Option<Vec<SndPcmChmapQuery>>,
    pub opened_devices: Vec<String>,
}

impl Default for SimulatedAlsaBackend {
    fn default() -> Self {
        Self {
            hints: vec![
                AlsaDeviceHint {
                    id: "hw:CARD=PCH,DEV=0".to_string(),
                    desc: "HDA Intel PCH, ALC892 Analog\nDirect hardware device".to_string(),
                },
                AlsaDeviceHint {
                    id: "iec958:CARD=PCH,DEV=0".to_string(),
                    desc: "HDA Intel PCH, ALC892 Digital\nIEC958 (S/PDIF) Digital Audio Output"
                        .to_string(),
                },
            ],
            default_can_pause: true,
            supported_formats: vec![
                SndPcmFormat::Float64,
                SndPcmFormat::Float,
                SndPcmFormat::S32,
                SndPcmFormat::S16,
                SndPcmFormat::U8,
            ],
            chmaps: SimulatedAlsaPcm::new("default").chmaps,
            opened_devices: Vec::new(),
        }
    }
}

impl AlsaBackend for SimulatedAlsaBackend {
    fn device_name_hints(&self) -> Result<Vec<AlsaDeviceHint>, i32> {
        Ok(self.hints.clone())
    }

    fn pcm_open(&mut self, device: &str, _mode: u32) -> Result<Box<dyn AlsaPcm>, i32> {
        self.opened_devices.push(device.to_string());
        let mut pcm = SimulatedAlsaPcm::new(device);
        pcm.can_pause = self.default_can_pause;
        pcm.supported_formats = self.supported_formats.clone();
        pcm.chmaps = self.chmaps.clone();
        Ok(Box::new(pcm))
    }
}

// ---------------------------------------------------------------------------
// Audio Output Events, Configuration, & Stream State (`aout_sys_t`)
// ---------------------------------------------------------------------------

/// Events emitted by the ALSA `audio_output_t` callbacks (`vlc_audio_output_events`).
#[derive(Debug, Clone, PartialEq)]
pub enum AlsaAoutEvent {
    TimingReport { system_ts: VlcTick, audio_pts: VlcTick },
    DrainedReport,
    VolumeReport(f32),
    MuteReport(bool),
    DeviceReport(String),
    HotplugReport { id: String, name: String },
    RestartRequest { restart_dec: bool },
    GainRequest(f32),
    ErrorDialog { title: String, message: String },
}

/// Configuration variables read via `var_Inherit*` in `alsa.c` and `volume.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct AlsaConfig {
    pub device: String,
    pub audio_channels: VlcChannelMask,
    pub passthrough: PassthroughMode,
    pub gain: f32,
    pub mute: bool,
    pub volume_save: bool,
    pub have_fpu: bool,
}

impl Default for AlsaConfig {
    fn default() -> Self {
        Self {
            device: DEFAULT_ALSA_DEVICE.to_string(),
            audio_channels: AOUT_CHANS_FRONT,
            passthrough: PassthroughMode::None,
            gain: DEFAULT_ALSA_GAIN,
            mute: false,
            volume_save: false,
            have_fpu: true,
        }
    }
}

/// Timing tracker nested inside `aout_sys_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AoutTimeState {
    pub start_date: VlcTick,
    pub first_pts: VlcTick,
    pub next_update: VlcTick,
    pub injected_samples: u64,
}

impl Default for AoutTimeState {
    fn default() -> Self {
        Self {
            start_date: VLC_TICK_INVALID,
            first_pts: VLC_TICK_INVALID,
            next_update: VLC_TICK_0,
            injected_samples: 0,
        }
    }
}

/// Queued frame with an interior read cursor for partial PCM writes.
#[derive(Debug, Clone, PartialEq)]
struct QueuedFrame {
    frame: VlcFrame,
    offset: usize,
}

/// Outcome of a single deterministic `step_injection` cycle.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum InjectionStepResult {
    IdleOrPaused,
    WaitingForData,
    DrainingAgain,
    Drained,
    DeferredStart,
    WroteFrames(usize),
    Again,
    Error(i32),
}

/// Private data for an ALSA PCM playback stream (`aout_sys_t`).
pub struct AlsaAout {
    pub pcm: Option<Box<dyn AlsaPcm>>,
    pub rate: u32,
    pub format: VlcFourcc,
    pub chans_table: [u8; AOUT_CHAN_MAX],
    pub chans_to_reorder: u8,

    pub soft_mute: bool,
    pub soft_gain: f32,
    pub device: String,

    pub state: PbState,
    pub started: bool,
    pub draining: bool,
    pub unrecoverable_error: bool,
    pub starting: bool,
    pub queued_samples: u64,
    pub time: AoutTimeState,

    pub config: AlsaConfig,
    pub saved_gain: Option<f32>,
    pub use_dummy_pause: bool,
    pub gain_request_fails: bool,
    pub events: Vec<AlsaAoutEvent>,
    pub logs: Vec<String>,

    frame_queue: VecDeque<QueuedFrame>,
    silence_buffer: Vec<u8>,
    pub silence_buffer_frames: i64,
}

impl fmt::Debug for AlsaAout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AlsaAout")
            .field("device", &self.device)
            .field("rate", &self.rate)
            .field("format", &self.format)
            .field("state", &self.state)
            .field("started", &self.started)
            .field("draining", &self.draining)
            .field("starting", &self.starting)
            .field("queued_samples", &self.queued_samples)
            .field("soft_mute", &self.soft_mute)
            .field("soft_gain", &self.soft_gain)
            .finish()
    }
}

impl AlsaAout {
    /// Opens the ALSA audio output (`Open`), enumerates devices, reports
    /// hotplug entries, and initializes software volume state.
    pub fn open(backend: &dyn AlsaBackend, config: AlsaConfig) -> VlcResult<Self> {
        let mut aout = Self {
            pcm: None,
            rate: 0,
            format: VLC_CODEC_FL32,
            chans_table: [0; AOUT_CHAN_MAX],
            chans_to_reorder: 0,
            soft_mute: config.mute,
            soft_gain: config.gain,
            device: config.device.clone(),
            state: PbState::Idle,
            started: false,
            draining: false,
            unrecoverable_error: false,
            starting: false,
            queued_samples: 0,
            time: AoutTimeState::default(),
            config,
            saved_gain: None,
            use_dummy_pause: false,
            gain_request_fails: false,
            events: Vec::new(),
            logs: Vec::new(),
            frame_queue: VecDeque::new(),
            silence_buffer: Vec::new(),
            silence_buffer_frames: 0,
        };

        aout.soft_volume_init();
        aout.events.push(AlsaAoutEvent::DeviceReport(aout.device.clone()));

        if let Ok(devices) = enum_devices(backend) {
            aout.logs.push("dbg: Available ALSA PCM devices:".to_string());
            for dev in devices {
                aout.logs.push(format!("dbg: {}: {}", dev.id, dev.desc));
                aout.events.push(AlsaAoutEvent::HotplugReport {
                    id: dev.id,
                    name: dev.desc,
                });
            }
        }

        Ok(aout)
    }

    // -----------------------------------------------------------------------
    // Software Volume Helpers (`audio_output/volume.h`)
    // -----------------------------------------------------------------------

    fn gain_request(&mut self, gain: f32) -> VlcResult<()> {
        if self.gain_request_fails {
            return Err(VlcError::Generic("gain request rejected".to_string()));
        }
        self.events.push(AlsaAoutEvent::GainRequest(gain));
        Ok(())
    }

    /// Initializes software volume state (`aout_SoftVolumeInit`).
    pub fn soft_volume_init(&mut self) {
        self.soft_gain = self.config.gain.clamp(ALSA_GAIN_MIN, ALSA_GAIN_MAX);
        self.soft_mute = self.config.mute;
        self.events.push(AlsaAoutEvent::MuteReport(self.soft_mute));
        self.events
            .push(AlsaAoutEvent::VolumeReport(self.soft_gain.cbrt()));
    }

    /// Applies initial software gain at stream start (`aout_SoftVolumeStart`).
    pub fn soft_volume_start(&mut self) {
        let gain = if self.soft_mute { 0.0 } else { self.soft_gain };
        if self.gain_request(gain).is_err() {
            self.events.push(AlsaAoutEvent::MuteReport(false));
            self.events.push(AlsaAoutEvent::VolumeReport(1.0));
        }
    }

    /// Sets software playback volume using cubic mapping (`aout_SoftVolumeSet`).
    pub fn volume_set(&mut self, volume: f32) -> VlcResult<()> {
        let gain = volume * volume * volume;
        if !self.soft_mute {
            self.gain_request(gain)?;
        }
        self.soft_gain = gain;
        if self.config.volume_save {
            self.saved_gain = Some(gain);
        }
        self.events.push(AlsaAoutEvent::VolumeReport(volume));
        Ok(())
    }

    /// Sets software mute flag (`aout_SoftMuteSet`).
    pub fn mute_set(&mut self, mute: bool) -> VlcResult<()> {
        let gain = if mute { 0.0 } else { self.soft_gain };
        self.gain_request(gain)?;
        self.soft_mute = mute;
        self.events.push(AlsaAoutEvent::MuteReport(mute));
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Stream Lifecycle (`Start`, `Stop`, `Play`, `Pause`, `Flush`, `Drain`)
    // -----------------------------------------------------------------------

    /// Initializes an ALSA playback stream (`Start`).
    pub fn start(
        &mut self,
        backend: &mut dyn AlsaBackend,
        fmt: &mut AudioSampleFormat,
    ) -> VlcResult<()> {
        if fmt.nb_channels() == 0 {
            return Err(VlcError::Generic("zero input channels".to_string()));
        }

        let mut channels = 0u32;
        let mut passthrough = PassthroughMode::None;

        let mut pcm_format = if fmt.i_format == VLC_CODEC_FL64 {
            SndPcmFormat::Float64
        } else if fmt.i_format == VLC_CODEC_FL32 {
            SndPcmFormat::Float
        } else if fmt.i_format == VLC_CODEC_S32N {
            SndPcmFormat::S32
        } else if fmt.i_format == VLC_CODEC_S16N {
            SndPcmFormat::S16
        } else if fmt.i_format == VLC_CODEC_U8 {
            SndPcmFormat::U8
        } else {
            if fmt.is_spdif() {
                passthrough = self.config.passthrough;
                channels = 2;
            }
            if fmt.is_hdmi() {
                passthrough = self.config.passthrough;
                if passthrough == PassthroughMode::Spdif {
                    passthrough = PassthroughMode::None;
                }
                channels = 8;
            }

            if passthrough != PassthroughMode::None {
                fmt.i_format = VLC_CODEC_SPDIFL;
                SndPcmFormat::S16
            } else if self.config.have_fpu {
                fmt.i_format = VLC_CODEC_FL32;
                SndPcmFormat::Float
            } else {
                fmt.i_format = VLC_CODEC_S16N;
                SndPcmFormat::S16
            }
        };

        let open_device = build_passthrough_device(&self.device, passthrough, fmt.i_rate);
        let mode = SND_PCM_NO_AUTO_RESAMPLE | SND_PCM_NONBLOCK;
        let mut pcm = match backend.pcm_open(&open_device, mode) {
            Ok(p) => p,
            Err(err) => {
                let err_str = snd_strerror(err);
                self.logs.push(format!(
                    "err: cannot open ALSA device \"{open_device}\": {err_str}"
                ));
                self.events.push(AlsaAoutEvent::ErrorDialog {
                    title: "Audio output failed".to_string(),
                    message: format!(
                        "The audio device \"{}\" could not be used:\n{err_str}.",
                        self.device
                    ),
                });
                return Err(VlcError::Generic(err_str.to_string()));
            }
        };

        self.logs
            .push(format!("dbg: using ALSA device: {open_device}"));
        self.logs.push(format!("dbg: {}", pcm.dump()));
        if let Some(info) = pcm.info() {
            self.logs.push(format!("dbg:  device name   : {}", info.name));
            self.logs.push(format!("dbg:  device ID     : {}", info.id));
            self.logs
                .push(format!("dbg:  subdevice name: {}", info.subdevice_name));
        }

        // Sample format selection with fallback chain: requested -> Float -> S32 -> S16
        if pcm.test_format(pcm_format) {
            // keep pcm_format
        } else if pcm.test_format(SndPcmFormat::Float) {
            fmt.i_format = VLC_CODEC_FL32;
            pcm_format = SndPcmFormat::Float;
        } else if pcm.test_format(SndPcmFormat::S32) {
            fmt.i_format = VLC_CODEC_S32N;
            pcm_format = SndPcmFormat::S32;
        } else if pcm.test_format(SndPcmFormat::S16) {
            fmt.i_format = VLC_CODEC_S16N;
            pcm_format = SndPcmFormat::S16;
        } else {
            self.logs.push("err: no supported sample format".to_string());
            pcm.close();
            return Err(VlcError::Generic("no supported sample format".to_string()));
        }

        // Channel count & map negotiation
        if passthrough == PassthroughMode::None {
            let mut map = self.config.audio_channels;
            self.chans_to_reorder =
                setup_channels(pcm.as_ref(), &mut map, &mut self.chans_table, &mut self.logs);
            fmt.i_physical_channels = map;
            channels = map.count_ones();
        } else {
            self.chans_to_reorder = 0;
        }

        let hw_req = AlsaHwConfigRequest {
            format: pcm_format,
            channels,
            rate: fmt.i_rate,
            period_time_us: AOUT_MIN_PREPARE_TIME as u32,
            buffer_time_us: AOUT_MAX_ADVANCE_TIME as u32,
            disable_resample: true,
            interleaved: true,
        };

        let hw_res = match pcm.hw_params_configure(&hw_req) {
            Ok(res) => res,
            Err(err) => {
                self.logs.push(format!(
                    "err: cannot commit hardware parameters: {}",
                    snd_strerror(err)
                ));
                pcm.close();
                return Err(VlcError::Generic(snd_strerror(err).to_string()));
            }
        };

        fmt.i_rate = hw_res.rate;
        self.rate = hw_res.rate;

        if let Err(err) = pcm.sw_params_configure(1) {
            self.logs.push(format!(
                "err: cannot commit software parameters: {}",
                snd_strerror(err)
            ));
            pcm.close();
            return Err(VlcError::Generic(snd_strerror(err).to_string()));
        }

        let prep_err = pcm.prepare();
        if prep_err != 0 {
            self.logs.push(format!(
                "err: cannot prepare device: {}",
                snd_strerror(prep_err)
            ));
            pcm.close();
            return Err(VlcError::Generic(snd_strerror(prep_err).to_string()));
        }

        if passthrough != PassthroughMode::None {
            fmt.i_bytes_per_frame = AOUT_SPDIF_SIZE * (channels / 2);
            fmt.i_frame_length = A52_FRAME_NB;
        }
        fmt.channel_type = AudioChannelType::Bitmap;
        self.format = fmt.i_format;

        if hw_res.can_pause {
            self.use_dummy_pause = false;
        } else {
            self.use_dummy_pause = true;
            self.logs.push("warn: device cannot be paused".to_string());
        }

        let silence_frames = samples_from_vlc_tick(AOUT_MIN_PREPARE_TIME, self.rate);
        let silence_bytes = pcm.frames_to_bytes(silence_frames.max(0) as usize);
        self.silence_buffer_frames = silence_frames;
        self.silence_buffer = vec![0u8; silence_bytes];

        self.pcm = Some(pcm);
        self.soft_volume_start();

        self.queued_samples = 0;
        self.started = true;
        self.draining = false;
        self.state = PbState::Playing;
        self.unrecoverable_error = false;
        self.starting = false;
        self.time = AoutTimeState::default();
        self.frame_queue.clear();

        Ok(())
    }

    /// Queues one audio buffer to the playback stream (`Play`).
    pub fn play(&mut self, mut frame: VlcFrame, date: VlcTick) {
        if self.chans_to_reorder != 0 {
            aout_channel_reorder(
                &mut frame.data,
                self.chans_to_reorder,
                &self.chans_table,
                self.format,
            );
        }

        if self.unrecoverable_error {
            return;
        }

        if self.time.start_date == VLC_TICK_INVALID {
            self.starting = true;
            self.time.next_update = VLC_TICK_0;
            self.time.first_pts = frame.pts;
        }
        if self.starting {
            self.time.start_date =
                date - vlc_tick_from_samples(self.queued_samples as i64, self.rate);
        }

        self.queued_samples += u64::from(frame.nb_samples);
        self.frame_queue.push_back(QueuedFrame { frame, offset: 0 });
    }

    /// Advances the deterministic sample-injection state machine by one step,
    /// mirroring the loop body of `InjectionThread` in `alsa.c`.
    pub fn step_injection(&mut self, now: VlcTick) -> InjectionStepResult {
        if !self.started || self.state == PbState::Paused || self.state == PbState::Idle {
            return InjectionStepResult::IdleOrPaused;
        }

        if self.frame_queue.is_empty() {
            if self.draining {
                let Some(pcm) = self.pcm.as_deref_mut() else {
                    return InjectionStepResult::Error(-19);
                };
                let ret = pcm.drain();
                if ret == ALSA_ERR_EAGAIN {
                    return InjectionStepResult::DrainingAgain;
                }
                pcm.prepare();
                self.state = PbState::Idle;
                self.draining = false;
                self.events.push(AlsaAoutEvent::DrainedReport);
                return InjectionStepResult::Drained;
            }
            return InjectionStepResult::WaitingForData;
        }

        if self.starting {
            let delay_ticks = {
                let Some(pcm) = self.pcm.as_deref() else {
                    return InjectionStepResult::Error(-19);
                };
                match pcm.delay() {
                    Ok(delay_frames) => vlc_tick_from_samples(delay_frames, self.rate),
                    Err(_) => 0,
                }
            };
            let silence_ticks = self.time.start_date - now - delay_ticks;
            if silence_ticks > 0 {
                let write_silence_ticks = silence_ticks.min(AOUT_MIN_PREPARE_TIME);
                let silence_frames = samples_from_vlc_tick(write_silence_ticks, self.rate)
                    .max(0)
                    .min(self.silence_buffer_frames.max(0)) as usize;
                let silence_bytes = {
                    let Some(pcm) = self.pcm.as_deref() else {
                        return InjectionStepResult::Error(-19);
                    };
                    pcm.frames_to_bytes(silence_frames)
                };
                let slice_len = silence_bytes.min(self.silence_buffer.len());
                let outcome = {
                    let Some(pcm) = self.pcm.as_deref_mut() else {
                        return InjectionStepResult::Error(-19);
                    };
                    pcm_write(
                        pcm,
                        &self.silence_buffer[..slice_len],
                        silence_frames,
                        &mut self.logs,
                    )
                };
                match outcome {
                    PcmWriteOutcome::Again => return InjectionStepResult::Again,
                    PcmWriteOutcome::Error(err) => return self.handle_injection_error(err),
                    PcmWriteOutcome::Written(_) => {
                        self.logs
                            .push(format!("dbg: deferring start ({silence_ticks} us)"));
                        if write_silence_ticks == AOUT_MIN_PREPARE_TIME {
                            return InjectionStepResult::DeferredStart;
                        }
                        self.starting = false;
                    }
                }
            } else {
                self.logs
                    .push(format!("dbg: starting late ({silence_ticks} us)"));
                self.starting = false;
            }
        }

        let written_frames = {
            let Some(front) = self.frame_queue.front_mut() else {
                return InjectionStepResult::WaitingForData;
            };
            let Some(pcm) = self.pcm.as_deref_mut() else {
                return InjectionStepResult::Error(-19);
            };
            let outcome = pcm_write(
                pcm,
                &front.frame.data[front.offset..],
                front.frame.nb_samples as usize,
                &mut self.logs,
            );
            match outcome {
                PcmWriteOutcome::Written(frames) => {
                    let bytes = pcm.frames_to_bytes(frames);
                    front.frame.nb_samples = front.frame.nb_samples.saturating_sub(frames as u32);
                    front.offset = (front.offset + bytes).min(front.frame.data.len());
                    self.queued_samples = self.queued_samples.saturating_sub(frames as u64);
                    self.time.injected_samples += frames as u64;
                    if front.frame.nb_samples == 0 {
                        self.frame_queue.pop_front();
                    }
                    frames
                }
                PcmWriteOutcome::Again => return InjectionStepResult::Again,
                PcmWriteOutcome::Error(err) => return self.handle_injection_error(err),
            }
        };

        if self.time.first_pts != VLC_TICK_INVALID && now > self.time.next_update {
            self.time.next_update = now + vlc_tick_from_sec(1);
            if let Some(pcm) = self.pcm.as_deref() {
                match pcm.delay() {
                    Ok(delay_frames) => {
                        let delay = vlc_tick_from_samples(delay_frames, self.rate);
                        let injected_ticks = vlc_tick_from_samples(
                            self.time.injected_samples as i64,
                            self.rate,
                        );
                        self.events.push(AlsaAoutEvent::TimingReport {
                            system_ts: now + delay,
                            audio_pts: self.time.first_pts + injected_ticks,
                        });
                    }
                    Err(err) => {
                        self.logs.push(format!(
                            "err: cannot estimate delay: {}",
                            snd_strerror(err)
                        ));
                    }
                }
            }
        }

        InjectionStepResult::WroteFrames(written_frames)
    }

    fn handle_injection_error(&mut self, err: i32) -> InjectionStepResult {
        if self.started && !self.unrecoverable_error {
            self.logs.push(
                "err: Unhandled error in injection thread, requesting aout restart".to_string(),
            );
            self.events
                .push(AlsaAoutEvent::RestartRequest { restart_dec: false });
        }
        InjectionStepResult::Error(err)
    }

    /// Pauses or resumes audio playback (`Pause`, falling back to `PauseDummy`).
    pub fn pause(&mut self, pause: bool, date: VlcTick) {
        if self.use_dummy_pause {
            self.pause_dummy(pause, date);
            return;
        }
        let val = self
            .pcm
            .as_deref_mut()
            .map_or(-19, |pcm| pcm.pause(pause));
        if val != 0 {
            self.pause_dummy(pause, date);
            return;
        }
        self.state = if pause {
            PbState::Paused
        } else {
            PbState::Playing
        };
    }

    /// Fallback pause implementation for hardware that cannot pause (`PauseDummy`).
    pub fn pause_dummy(&mut self, pause: bool, _date: VlcTick) {
        if pause {
            self.state = PbState::Paused;
            self.starting = false;
            self.time = AoutTimeState::default();
            if let Some(pcm) = self.pcm.as_deref_mut() {
                pcm.drop_pcm();
            }
        } else {
            self.state = PbState::Playing;
            if let Some(pcm) = self.pcm.as_deref_mut() {
                pcm.prepare();
            }
        }
    }

    /// Flushes queued buffers and resets PCM timing state (`Flush`).
    pub fn flush(&mut self) {
        self.frame_queue.clear();
        self.queued_samples = 0;
        self.draining = false;
        self.starting = false;
        self.time = AoutTimeState::default();
        if self.state == PbState::Idle {
            self.state = PbState::Playing;
        }
        if let Some(pcm) = self.pcm.as_deref_mut() {
            pcm.drop_pcm();
            pcm.prepare();
        }
    }

    /// Initiates asynchronous stream drain (`Drain`).
    pub fn drain(&mut self) {
        self.draining = true;
    }

    /// Selects a new ALSA output device (`DeviceSelect`) and requests aout restart.
    pub fn device_select(&mut self, id: Option<&str>) -> VlcResult<()> {
        let device = id.unwrap_or(DEFAULT_ALSA_DEVICE).to_string();
        self.device = device.clone();
        self.events.push(AlsaAoutEvent::DeviceReport(device));
        self.events
            .push(AlsaAoutEvent::RestartRequest { restart_dec: true });
        Ok(())
    }

    /// Stops playback and closes the PCM handle (`Stop`).
    pub fn stop(&mut self) {
        self.started = false;
        self.state = PbState::Idle;
        self.draining = false;
        self.frame_queue.clear();
        self.queued_samples = 0;
        if let Some(mut pcm) = self.pcm.take() {
            pcm.drop_pcm();
            pcm.close();
        }
    }

    /// Releases resources (`Close`).
    pub fn close(mut self) {
        if self.started || self.pcm.is_some() {
            self.stop();
        }
    }
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passthrough_device_and_aes3_formatting() {
        assert_eq!(
            build_passthrough_device("default", PassthroughMode::None, 48_000),
            "default"
        );
        assert_eq!(
            build_passthrough_device("default", PassthroughMode::Spdif, 48_000),
            "iec958:AES0=0x2,AES1=0x82,AES2=0x0,AES3=0x2"
        );
        assert_eq!(
            build_passthrough_device("default", PassthroughMode::Hdmi, 192_000),
            "hdmi:AES0=0x2,AES1=0x82,AES2=0x0,AES3=0xe"
        );
        assert_eq!(
            build_passthrough_device("iec958:CARD=PCH,DEV=0", PassthroughMode::Spdif, 44_100),
            "iec958:CARD=PCH,DEV=0,AES0=0x2,AES1=0x82,AES2=0x0,AES3=0x0"
        );
        assert_eq!(iec958_aes3_con_fs(12_345), IEC958_AES3_CON_FS_NOTID);
    }

    #[test]
    fn channel_map_negotiation_and_reorder() {
        let mut backend = SimulatedAlsaBackend::default();
        let pcm = backend.pcm_open("default", 0).unwrap();
        let mut mask = AOUT_CHANS_5_1;
        let mut table = [0u8; AOUT_CHAN_MAX];
        let mut logs = Vec::new();

        // Simulated backend has [FL, FR, RL, RR, FC, LFE];
        // VLC WG4 order for 5.1 is [FL, FR, RL, RR, FC, LFE] -> identity (0)
        let reorder = setup_channels(pcm.as_ref(), &mut mask, &mut table, &mut logs);
        assert_eq!(mask, AOUT_CHANS_5_1);
        assert_eq!(reorder, 0);

        // Now test non-WG4 order [FC, FL, FR] -> must reorder 3 S16N channels
        let chmap_fc_first = SndPcmChmap {
            pos: vec![
                SndChmapPosition::Fc,
                SndChmapPosition::Fl,
                SndChmapPosition::Fr,
            ],
        };
        let mut mask3 = AOUT_CHANS_STEREO | AOUT_CHAN_CENTER;
        let reorder3 = setup_channels_fixed(&chmap_fc_first, &mut mask3, &mut table);
        assert_eq!(reorder3, 3);
        // WG4 input order: [FL(0), FR(1), FC(2)] -> ALSA output order: [FC(0), FL(1), FR(2)]
        assert_eq!(&table[..3], &[1, 2, 0]);

        let mut samples = Vec::new();
        samples.extend_from_slice(&10i16.to_ne_bytes()); // FL
        samples.extend_from_slice(&20i16.to_ne_bytes()); // FR
        samples.extend_from_slice(&30i16.to_ne_bytes()); // FC
        aout_channel_reorder(&mut samples, 3, &table, VLC_CODEC_S16N);
        assert_eq!(i16::from_ne_bytes([samples[0], samples[1]]), 30);
        assert_eq!(i16::from_ne_bytes([samples[2], samples[3]]), 10);
        assert_eq!(i16::from_ne_bytes([samples[4], samples[5]]), 20);
    }

    #[test]
    fn enum_devices_normalizes_newlines_and_adds_default() {
        let backend = SimulatedAlsaBackend::default();
        let devices = enum_devices(&backend).unwrap();
        assert_eq!(devices.len(), 3);
        assert_eq!(
            devices[0].desc,
            "HDA Intel PCH, ALC892 Analog Direct hardware device"
        );
        assert_eq!(devices[2].id, "default");
        assert_eq!(devices[2].desc, "Default");
    }

    #[test]
    fn playback_lifecycle_soft_volume_and_drain() {
        let mut backend = SimulatedAlsaBackend::default();
        let mut aout = AlsaAout::open(&backend, AlsaConfig::default()).unwrap();

        let mut fmt = AudioSampleFormat {
            i_format: VLC_CODEC_S16N,
            i_rate: 48_000,
            i_physical_channels: AOUT_CHANS_STEREO,
            ..AudioSampleFormat::default()
        };
        aout.start(&mut backend, &mut fmt).unwrap();
        assert!(aout.started);
        assert_eq!(aout.state, PbState::Playing);

        // Soft volume uses cubic curve (0.5^3 = 0.125)
        aout.volume_set(0.5).unwrap();
        assert!((aout.soft_gain - 0.125).abs() < 1e-6);
        aout.mute_set(true).unwrap();
        assert!(aout.soft_mute);

        // Queue 480 frames (10 ms at 48 kHz) of S16N stereo
        let mut frame = VlcFrame::new(vec![0x11u8; 480 * 2 * 2]);
        frame.pts = vlc_tick_from_ms(100);
        frame.nb_samples = 480;
        let play_date = vlc_tick_from_ms(50);
        aout.play(frame, play_date);
        assert_eq!(aout.queued_samples, 480);

        // At now == play_date, silence_ticks == 0 -> writes audio frame directly
        assert_eq!(
            aout.step_injection(play_date),
            InjectionStepResult::WroteFrames(480)
        );
        assert_eq!(aout.queued_samples, 0);
        assert_eq!(aout.time.injected_samples, 480);

        // Timing report triggers once now > next_update (VLC_TICK_0)
        assert!(aout
            .events
            .iter()
            .any(|e| matches!(e, AlsaAoutEvent::TimingReport { .. })));

        // Drain transitions back to Idle and reports DrainedReport
        aout.drain();
        assert_eq!(aout.step_injection(play_date), InjectionStepResult::Drained);
        assert_eq!(aout.state, PbState::Idle);
        assert!(aout
            .events
            .iter()
            .any(|e| matches!(e, AlsaAoutEvent::DrainedReport)));

        // Pause/resume and stop
        aout.flush();
        assert_eq!(aout.state, PbState::Playing);
        aout.pause(true, play_date);
        assert_eq!(aout.state, PbState::Paused);
        aout.stop();
        assert!(!aout.started);
        assert_eq!(aout.state, PbState::Idle);
    }

    #[test]
    fn start_falls_back_to_supported_format_and_dummy_pause() {
        let mut backend = SimulatedAlsaBackend {
            default_can_pause: false,
            supported_formats: vec![SndPcmFormat::S16],
            ..SimulatedAlsaBackend::default()
        };
        let mut aout = AlsaAout::open(&backend, AlsaConfig::default()).unwrap();
        let mut fmt = AudioSampleFormat {
            i_format: VLC_CODEC_FL64,
            i_rate: 44_100,
            i_physical_channels: AOUT_CHANS_STEREO,
            ..AudioSampleFormat::default()
        };

        aout.start(&mut backend, &mut fmt).unwrap();
        assert_eq!(fmt.i_format, VLC_CODEC_S16N);
        assert!(aout.use_dummy_pause);

        aout.pause(true, 1_000);
        assert_eq!(aout.state, PbState::Paused);
        aout.pause(false, 2_000);
        assert_eq!(aout.state, PbState::Playing);
        aout.close();
    }
}
