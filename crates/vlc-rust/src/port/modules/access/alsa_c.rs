//! Pure-Rust port of `videolan/vlc` `modules/access/alsa.c` (ALSA audio capture access/demux module).
//!
//! Upstream provenance:
//! - Source file: `modules/access/alsa.c` (~521 LOC)
//! - Copyright (C) 2012 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later) as distributed in VLC.
//!
//! This module provides a 100% safe, self-contained pure-Rust implementation of VLC's ALSA
//! audio capture module: module metadata and option descriptors, ALSA-to-VLC codec FourCC and
//! channel layout mappings, endian-aware format preference negotiation, hardware parameter
//! negotiation (rate, channels, buffer/period timing), delay-compensated PTS/PCR timestamping,
//! XRUN recovery state machine, and demux control query handling.

use std::collections::VecDeque;
use std::fmt;

use crate::prelude::*;

// ============================================================================
// Module metadata & option definitions (vlc_module_begin / vlc_module_end)
// ============================================================================

/// Help text displayed for the ALSA capture module.
pub const HELP_TEXT: &str = "Pass alsa:// to open the default ALSA capture device, \
or alsa://SOURCE to open a specific device named SOURCE.";

/// Option label for `"alsa-stereo"`.
pub const STEREO_TEXT: &str = "Stereo";

/// Option label for `"alsa-samplerate"`.
pub const RATE_TEXT: &str = "Sample rate";

pub const MODULE_SHORTNAME: &str = "ALSA";
pub const MODULE_DESCRIPTION: &str = "ALSA audio capture";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_INPUT_ACCESS";
pub const MODULE_SHORTCUT: &str = "alsa";

pub const DEFAULT_ALSA_DEVICE: &str = "default";
pub const DEFAULT_ALSA_STEREO: bool = true;
pub const DEFAULT_ALSA_SAMPLERATE: u32 = 48_000;
pub const DEFAULT_LIVE_CACHING_MS: i64 = 300;
pub const MAX_SUPPORTED_SAMPLERATE: u32 = 192_000;

/// Supported sample rate choices (`rate_values[]` in `alsa.c`).
pub const RATE_VALUES: [u32; 13] = [
    192_000, 176_400, 96_000, 88_200, 48_000, 44_100, 32_000, 22_050, 24_000, 16_000, 11_025,
    8_000, 4_000,
];

/// Display names corresponding to [`RATE_VALUES`] (`rate_names[]` in `alsa.c`).
pub const RATE_NAMES: [&str; 13] = [
    "192000 Hz",
    "176400 Hz",
    "96000 Hz",
    "88200 Hz",
    "48000 Hz",
    "44100 Hz",
    "32000 Hz",
    "22050 Hz",
    "24000 Hz",
    "16000 Hz",
    "11025 Hz",
    "8000 Hz",
    "4000 Hz",
];

/// Descriptor mirroring `vlc_module_begin()` in `modules/access/alsa.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub subcategory: &'static str,
    pub help: &'static str,
    pub shortcut: &'static str,
    pub default_stereo: bool,
    pub default_samplerate: u32,
    pub rate_values: &'static [u32],
    pub rate_names: &'static [&'static str],
}

/// Returns the static VLC module descriptor for `modules/access/alsa.c`.
pub const fn module_descriptor() -> AlsaModuleDescriptor {
    AlsaModuleDescriptor {
        shortname: MODULE_SHORTNAME,
        description: MODULE_DESCRIPTION,
        capability: MODULE_CAPABILITY,
        score: MODULE_SCORE,
        subcategory: MODULE_SUBCATEGORY,
        help: HELP_TEXT,
        shortcut: MODULE_SHORTCUT,
        default_stereo: DEFAULT_ALSA_STEREO,
        default_samplerate: DEFAULT_ALSA_SAMPLERATE,
        rate_values: &RATE_VALUES,
        rate_names: &RATE_NAMES,
    }
}

// ============================================================================
// VLC Audio Codec FourCCs & Channel Maps (from vlc_fourcc.h & vlc_es.h)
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
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_GSM: VlcFourcc = VlcFourcc::from_bytes(*b"gsm ");

pub const AOUT_CHAN_FRONT_CENTER: u32 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u32 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u32 = 1 << 2;
pub const AOUT_CHAN_REARCENTER: u32 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u32 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u32 = 1 << 6;
pub const AOUT_CHAN_SIDE_LEFT: u32 = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: u32 = 1 << 9;
pub const AOUT_CHAN_LFE: u32 = 1 << 12;

pub const AOUT_CHAN_LEFT: u32 = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: u32 = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: u32 = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: u32 = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = AOUT_CHAN_SIDE_RIGHT;

pub const AOUT_CHANS_MONO: u32 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_FRONT: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: u32 = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: u32 = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_2_0: u32 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_3_0: u32 = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_4_0: u32 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_5_0: u32 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: u32 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_0: u32 = AOUT_CHANS_4_0 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_7_0: u32 = AOUT_CHANS_6_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_7_1: u32 = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_8_1: u32 = AOUT_CHANS_7_1 | AOUT_CHAN_REARCENTER;

/// Default VLC channel layout for a given channel count (`vlc_chan_maps[]` in `vlc_es.h`).
pub const VLC_CHAN_MAPS: [u32; 10] = [
    0,
    AOUT_CHANS_MONO,
    AOUT_CHANS_2_0,
    AOUT_CHANS_3_0,
    AOUT_CHANS_4_0,
    AOUT_CHANS_5_0,
    AOUT_CHANS_5_1,
    AOUT_CHANS_7_0,
    AOUT_CHANS_7_1,
    AOUT_CHANS_8_1,
];

// ============================================================================
// ALSA PCM Format & Preference Tables
// ============================================================================

/// ALSA PCM sample formats mapped in `formats[]` of `modules/access/alsa.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum SndPcmFormat {
    Unknown = -1,
    S8 = 0,
    U8 = 1,
    S16Le = 2,
    S16Be = 3,
    U16Le = 4,
    U16Be = 5,
    S24Le = 6,
    S24Be = 7,
    U24Le = 8,
    U24Be = 9,
    S32Le = 10,
    S32Be = 11,
    U32Le = 12,
    U32Be = 13,
    FloatLe = 14,
    FloatBe = 15,
    Float64Le = 16,
    Float64Be = 17,
    MuLaw = 20,
    ALaw = 21,
    Mpeg = 23,
    Gsm = 24,
    S24_3Le = 32,
    S24_3Be = 33,
    U24_3Le = 34,
    U24_3Be = 35,
    S20_3Le = 36,
    S20_3Be = 37,
    U20_3Le = 38,
    U20_3Be = 39,
    S18_3Le = 40,
    S18_3Be = 41,
    U18_3Le = 42,
    U18_3Be = 43,
}

impl SndPcmFormat {
    /// Maps an ALSA `snd_pcm_format_t` to the corresponding VLC codec FourCC (`formats[]`).
    pub const fn to_vlc_fourcc(self) -> Option<VlcFourcc> {
        match self {
            Self::Unknown => None,
            Self::S8 => Some(VLC_CODEC_S8),
            Self::U8 => Some(VLC_CODEC_U8),
            Self::S16Le => Some(VLC_CODEC_S16L),
            Self::S16Be => Some(VLC_CODEC_S16B),
            Self::U16Le => Some(VLC_CODEC_U16L),
            Self::U16Be => Some(VLC_CODEC_U16B),
            Self::S24Le => Some(VLC_CODEC_S24L32),
            Self::S24Be => Some(VLC_CODEC_S24B32),
            Self::U24Le => Some(VLC_CODEC_U32L),
            Self::U24Be => Some(VLC_CODEC_U32B),
            Self::S32Le => Some(VLC_CODEC_S32L),
            Self::S32Be => Some(VLC_CODEC_S32B),
            Self::U32Le => Some(VLC_CODEC_U32L),
            Self::U32Be => Some(VLC_CODEC_U32B),
            Self::FloatLe => Some(VLC_CODEC_F32L),
            Self::FloatBe => Some(VLC_CODEC_F32B),
            Self::Float64Le => Some(VLC_CODEC_F64L),
            Self::Float64Be => Some(VLC_CODEC_F64B),
            Self::MuLaw => Some(VLC_CODEC_MULAW),
            Self::ALaw => Some(VLC_CODEC_ALAW),
            Self::Mpeg => Some(VLC_CODEC_MPGA),
            Self::Gsm => Some(VLC_CODEC_GSM),
            Self::S24_3Le => Some(VLC_CODEC_S24L),
            Self::S24_3Be => Some(VLC_CODEC_S24B),
            Self::U24_3Le => Some(VLC_CODEC_U24L),
            Self::U24_3Be => Some(VLC_CODEC_U24B),
            Self::S20_3Le => Some(VLC_CODEC_S24L),
            Self::S20_3Be => Some(VLC_CODEC_S24B),
            Self::U20_3Le => Some(VLC_CODEC_U24L),
            Self::U20_3Be => Some(VLC_CODEC_U24B),
            Self::S18_3Le => Some(VLC_CODEC_S24L),
            Self::S18_3Be => Some(VLC_CODEC_S24B),
            Self::U18_3Le => Some(VLC_CODEC_U24L),
            Self::U18_3Be => Some(VLC_CODEC_U24B),
        }
    }

    /// Physical storage width in bytes per sample for frame-to-byte conversions.
    pub const fn physical_bytes_per_sample(self) -> usize {
        match self {
            Self::S8 | Self::U8 | Self::MuLaw | Self::ALaw => 1,
            Self::S16Le | Self::S16Be | Self::U16Le | Self::U16Be => 2,
            Self::S24_3Le
            | Self::S24_3Be
            | Self::U24_3Le
            | Self::U24_3Be
            | Self::S20_3Le
            | Self::S20_3Be
            | Self::U20_3Le
            | Self::U20_3Be
            | Self::S18_3Le
            | Self::S18_3Be
            | Self::U18_3Le
            | Self::U18_3Be => 3,
            Self::S24Le
            | Self::S24Be
            | Self::U24Le
            | Self::U24Be
            | Self::S32Le
            | Self::S32Be
            | Self::U32Le
            | Self::U32Be
            | Self::FloatLe
            | Self::FloatBe => 4,
            Self::Float64Le | Self::Float64Be => 8,
            Self::Mpeg | Self::Gsm | Self::Unknown => 1,
        }
    }
}

/// Format preference list on little-endian hosts (`choices[]` in `alsa.c`).
pub const FORMAT_CHOICES_LE: [SndPcmFormat; 22] = [
    SndPcmFormat::FloatLe,
    SndPcmFormat::FloatBe,
    SndPcmFormat::S32Le,
    SndPcmFormat::S32Be,
    SndPcmFormat::U32Le,
    SndPcmFormat::U32Be,
    SndPcmFormat::S16Le,
    SndPcmFormat::S16Be,
    SndPcmFormat::U16Le,
    SndPcmFormat::U16Be,
    SndPcmFormat::Float64Le,
    SndPcmFormat::Float64Be,
    SndPcmFormat::S24_3Le,
    SndPcmFormat::S24_3Be,
    SndPcmFormat::U24_3Le,
    SndPcmFormat::U24_3Be,
    SndPcmFormat::Mpeg,
    SndPcmFormat::Gsm,
    SndPcmFormat::MuLaw,
    SndPcmFormat::ALaw,
    SndPcmFormat::S8,
    SndPcmFormat::U8,
];

/// Format preference list on big-endian hosts (`choices[]` with `WORDS_BIGENDIAN` in `alsa.c`).
pub const FORMAT_CHOICES_BE: [SndPcmFormat; 22] = [
    SndPcmFormat::FloatBe,
    SndPcmFormat::FloatLe,
    SndPcmFormat::S32Be,
    SndPcmFormat::S32Le,
    SndPcmFormat::U32Be,
    SndPcmFormat::U32Le,
    SndPcmFormat::S16Be,
    SndPcmFormat::S16Le,
    SndPcmFormat::U16Be,
    SndPcmFormat::U16Le,
    SndPcmFormat::Float64Be,
    SndPcmFormat::Float64Le,
    SndPcmFormat::S24_3Be,
    SndPcmFormat::S24_3Le,
    SndPcmFormat::U24_3Be,
    SndPcmFormat::U24_3Le,
    SndPcmFormat::Mpeg,
    SndPcmFormat::Gsm,
    SndPcmFormat::MuLaw,
    SndPcmFormat::ALaw,
    SndPcmFormat::S8,
    SndPcmFormat::U8,
];

/// Returns the ordered format preference slice (`choices[]`) for the given host endianness.
pub const fn preferred_format_choices(big_endian: bool) -> &'static [SndPcmFormat] {
    if big_endian {
        &FORMAT_CHOICES_BE
    } else {
        &FORMAT_CHOICES_LE
    }
}

// ============================================================================
// ALSA PCM State, Access Mode, Hardware Parameters & Audio Format Types
// ============================================================================

/// ALSA PCM access mode (`snd_pcm_access_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SndPcmAccess {
    MmapInterleaved,
    MmapNonInterleaved,
    MmapComplex,
    RwInterleaved,
    RwNonInterleaved,
}

/// ALSA PCM stream direction (`snd_pcm_stream_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SndPcmStream {
    Playback,
    Capture,
}

/// ALSA PCM state (`snd_pcm_state_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SndPcmState {
    Open,
    Setup,
    Prepared,
    Running,
    XRun,
    Draining,
    Paused,
    Suspended,
    Disconnected,
}

/// Open mode flags passed to `snd_pcm_open` in `Open()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AlsaOpenMode(pub u32);

impl AlsaOpenMode {
    pub const NONBLOCK: Self = Self(0x0001);
    pub const NO_AUTO_RESAMPLE: Self = Self(0x0001_0000);
    pub const NO_AUTO_CHANNELS: Self = Self(0x0002_0000);
    pub const NO_AUTO_FORMAT: Self = Self(0x0004_0000);

    /// Default capture flags used in `Open()`: `SND_PCM_NONBLOCK | SND_PCM_NO_AUTO_CHANNELS`.
    pub const CAPTURE_DEFAULT: Self = Self(Self::NONBLOCK.0 | Self::NO_AUTO_CHANNELS.0);

    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }
}

/// Device metadata queried by `DumpDevice` (`snd_pcm_info_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SndPcmInfo {
    pub name: String,
    pub id: String,
    pub subdevice_name: String,
}

/// Hardware parameters (`snd_pcm_hw_params_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SndPcmHwParams {
    pub rate_resample: bool,
    pub access: Option<SndPcmAccess>,
    pub format: Option<SndPcmFormat>,
    pub channels: u32,
    pub max_channels: Option<u32>,
    pub rate: u32,
    pub max_rate: Option<u32>,
    pub buffer_time_us: u32,
    pub period_time_us: u32,
    pub period_size_frames: u64,
    pub period_size_dir: i32,
}

impl Default for SndPcmHwParams {
    fn default() -> Self {
        Self {
            rate_resample: true,
            access: None,
            format: None,
            channels: 2,
            max_channels: None,
            rate: DEFAULT_ALSA_SAMPLERATE,
            max_rate: None,
            buffer_time_us: 300_000,
            period_time_us: 75_000,
            period_size_frames: 0,
            period_size_dir: 0,
        }
    }
}

impl SndPcmHwParams {
    /// Human-readable dump mirroring `snd_pcm_hw_params_dump`.
    pub fn dump(&self) -> String {
        format!(
            "ACCESS: {:?}\nFORMAT: {:?}\nCHANNELS: {}\nRATE: {}\nRATE_RESAMPLE: {}\nBUFFER_TIME: {} us\nPERIOD_TIME: {} us\nPERIOD_SIZE: {} frames",
            self.access,
            self.format,
            self.channels,
            self.rate,
            self.rate_resample,
            self.buffer_time_us,
            self.period_time_us,
            self.period_size_frames
        )
    }
}

/// Audio format metadata inside `es_format_t` (`audio_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsAudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u8,
    pub physical_channels: u32,
    pub bits_per_sample: u16,
    pub block_align: u16,
}

impl Default for EsAudioFormat {
    fn default() -> Self {
        Self {
            format: VlcFourcc(0),
            rate: 0,
            channels: 0,
            physical_channels: 0,
            bits_per_sample: 0,
            block_align: 0,
        }
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub audio: EsAudioFormat,
}

impl EsFormat {
    /// Mirrors `es_format_Init(&fmt, AUDIO_ES, codec)`.
    pub fn init_audio(codec: VlcFourcc) -> Self {
        Self {
            category: EsCategory::Audio,
            codec,
            audio: EsAudioFormat {
                format: codec,
                ..EsAudioFormat::default()
            },
        }
    }

    /// Mirrors `aout_FormatPrepare(&fmt.audio)` for PCM formats supported by ALSA.
    pub fn prepare_audio(&mut self) {
        let bits = bits_per_sample_for_fourcc(self.audio.format);
        self.audio.bits_per_sample = bits;
        if bits > 0 && self.audio.channels > 0 {
            self.audio.block_align = (bits / 8) * u16::from(self.audio.channels);
        } else {
            self.audio.block_align = 0;
        }
    }
}

/// Returns bits per sample for VLC PCM audio FourCCs (0 for compressed formats like MPGA/GSM).
pub fn bits_per_sample_for_fourcc(fourcc: VlcFourcc) -> u16 {
    if fourcc == VLC_CODEC_S8
        || fourcc == VLC_CODEC_U8
        || fourcc == VLC_CODEC_MULAW
        || fourcc == VLC_CODEC_ALAW
    {
        8
    } else if fourcc == VLC_CODEC_S16L
        || fourcc == VLC_CODEC_S16B
        || fourcc == VLC_CODEC_U16L
        || fourcc == VLC_CODEC_U16B
    {
        16
    } else if fourcc == VLC_CODEC_S24L
        || fourcc == VLC_CODEC_S24B
        || fourcc == VLC_CODEC_U24L
        || fourcc == VLC_CODEC_U24B
    {
        24
    } else if fourcc == VLC_CODEC_S24L32
        || fourcc == VLC_CODEC_S24B32
        || fourcc == VLC_CODEC_S32L
        || fourcc == VLC_CODEC_S32B
        || fourcc == VLC_CODEC_U32L
        || fourcc == VLC_CODEC_U32B
        || fourcc == VLC_CODEC_F32L
        || fourcc == VLC_CODEC_F32B
    {
        32
    } else if fourcc == VLC_CODEC_F64L || fourcc == VLC_CODEC_F64B {
        64
    } else {
        0
    }
}

// ============================================================================
// Logging, Errors, Timing & Configuration Helpers
// ============================================================================

/// VLC message severity levels used by `msg_Dbg`, `msg_Warn`, `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AlsaLogLevel {
    Debug,
    Warn,
    Error,
}

/// Structured log entry emitted during ALSA open/dump/capture.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AlsaLogEntry {
    pub level: AlsaLogLevel,
    pub message: String,
}

/// Error returned by `snd_pcm_readi` distinguishing `EAGAIN` from recoverable/fatal errors.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ReadPcmError {
    /// Non-blocking read would block (`-EAGAIN`).
    Again,
    /// Recoverable ALSA stream error such as XRUN (`-EPIPE`) or suspend (`-ESTRPIPE`).
    Recoverable(String),
    /// Unrecoverable device/stream failure.
    Fatal(VlcError),
}

impl fmt::Display for ReadPcmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Again => write!(f, "Resource temporarily unavailable (EAGAIN)"),
            Self::Recoverable(msg) => write!(f, "recoverable PCM error: {msg}"),
            Self::Fatal(err) => write!(f, "{err}"),
        }
    }
}

/// Converts a sample count and sample rate into VLC ticks (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: i64, sample_rate: u32) -> VlcTick {
    if sample_rate == 0 {
        0
    } else {
        (CLOCK_FREQ.saturating_mul(samples)) / (sample_rate as i64)
    }
}

/// Strips a single trailing newline if present, matching `Dump()` in `alsa.c`.
fn strip_trailing_newline(s: &str) -> &str {
    s.strip_suffix('\n').unwrap_or(s)
}

/// Resolves the ALSA device name from `demux->psz_location` (`NULL` or `""` -> `"default"`).
pub fn resolve_device_name(location: Option<&str>) -> &str {
    match location {
        Some(loc) if !loc.is_empty() => loc,
        _ => DEFAULT_ALSA_DEVICE,
    }
}

/// Configuration variables read via `var_Inherit*` in `Open()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AlsaConfig {
    /// `demux->psz_location` (empty/None resolves to `"default"`).
    pub location: Option<String>,
    /// `var_InheritBool(demux, "alsa-stereo")`.
    pub stereo: bool,
    /// `var_InheritInteger(demux, "alsa-samplerate")`.
    pub sample_rate: u32,
    /// `var_InheritInteger(demux, "live-caching")` in milliseconds.
    pub live_caching_ms: i64,
    /// Host endianness for `choices[]` ordering (`WORDS_BIGENDIAN`).
    pub big_endian: bool,
}

impl Default for AlsaConfig {
    fn default() -> Self {
        Self {
            location: None,
            stereo: DEFAULT_ALSA_STEREO,
            sample_rate: DEFAULT_ALSA_SAMPLERATE,
            live_caching_ms: DEFAULT_LIVE_CACHING_MS,
            big_endian: cfg!(target_endian = "big"),
        }
    }
}

impl AlsaConfig {
    /// Builds an [`AlsaConfig`] from a `VlcValue` map mirroring VLC object variable inheritance.
    pub fn from_vars<'a>(
        location: Option<&str>,
        get_var: impl Fn(&str) -> Option<&'a VlcValue>,
    ) -> Self {
        let mut cfg = Self {
            location: location.map(str::to_owned),
            ..Self::default()
        };
        if let Some(VlcValue::Bool(v)) = get_var("alsa-stereo") {
            cfg.stereo = *v;
        }
        if let Some(VlcValue::Int(v)) = get_var("alsa-samplerate") {
            if *v > 0 {
                cfg.sample_rate = u32::try_from(*v).unwrap_or(MAX_SUPPORTED_SAMPLERATE);
            }
        }
        if let Some(VlcValue::Int(v)) = get_var("live-caching") {
            if *v >= 0 {
                cfg.live_caching_ms = *v;
            }
        }
        cfg
    }
}

// ============================================================================
// Demux Control Queries (Control() in modules/access/alsa.c)
// ============================================================================

/// Demux control queries handled by `Control()` in `modules/access/alsa.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxControlQuery {
    GetTime,
    GetPtsDelay,
    HasUnsupportedMeta,
    CanRecord,
    CanPause,
    CanControlPace,
    CanControlRate,
    CanSeek,
    Other(i32),
}

/// Typed control query result matching the `va_list` out-parameters in `Control()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxControlResult {
    Tick(VlcTick),
    Bool(bool),
}

// ============================================================================
// ALSA PCM Device Trait & Pure-Rust In-Memory Hardware/Capture Model
// ============================================================================

/// Safe Rust abstraction over the `snd_pcm_t` ALSA capture APIs used in `alsa.c`.
pub trait AlsaPcmDevice {
    fn open(&mut self, device: &str, stream: SndPcmStream, mode: AlsaOpenMode) -> VlcResult<()>;
    fn close(&mut self);
    fn pcm_dump(&self) -> VlcResult<String>;
    fn info(&self) -> VlcResult<SndPcmInfo>;
    fn status_dump(&self) -> VlcResult<String>;
    fn state(&self) -> SndPcmState;
    fn hw_params_any(&mut self, hw: &mut SndPcmHwParams) -> VlcResult<()>;
    fn hw_params_set_rate_resample(&mut self, hw: &mut SndPcmHwParams, enable: bool)
        -> VlcResult<()>;
    fn hw_params_set_access(&mut self, hw: &mut SndPcmHwParams, access: SndPcmAccess)
        -> VlcResult<()>;
    fn hw_params_test_format(&self, hw: &SndPcmHwParams, format: SndPcmFormat) -> bool;
    fn hw_params_set_format(&mut self, hw: &mut SndPcmHwParams, format: SndPcmFormat)
        -> VlcResult<()>;
    fn hw_params_set_channels_max(
        &mut self,
        hw: &mut SndPcmHwParams,
        channels: &mut u32,
    ) -> VlcResult<()>;
    fn hw_params_set_channels_last(
        &mut self,
        hw: &mut SndPcmHwParams,
        channels: &mut u32,
    ) -> VlcResult<()>;
    fn hw_params_set_rate_max(
        &mut self,
        hw: &mut SndPcmHwParams,
        rate: &mut u32,
    ) -> VlcResult<i32>;
    fn hw_params_set_rate_last(
        &mut self,
        hw: &mut SndPcmHwParams,
        rate: &mut u32,
    ) -> VlcResult<i32>;
    fn hw_params_set_buffer_time_near(
        &mut self,
        hw: &mut SndPcmHwParams,
        buffer_time_us: &mut u32,
    ) -> VlcResult<i32>;
    fn hw_params_set_period_time_near(
        &mut self,
        hw: &mut SndPcmHwParams,
        period_time_us: &mut u32,
    ) -> VlcResult<i32>;
    fn hw_params_get_period_size(&self, hw: &SndPcmHwParams) -> VlcResult<(u64, i32)>;
    fn hw_params_commit(&mut self, hw: &SndPcmHwParams) -> VlcResult<()>;
    fn frames_to_bytes(&self, frames: u64) -> usize;
    fn poll_ready(&mut self) -> VlcResult<bool>;
    fn start(&mut self) -> VlcResult<()>;
    fn delay(&self) -> VlcResult<i64>;
    fn readi(&mut self, buffer: &mut [u8], frames: u64) -> Result<u64, ReadPcmError>;
    fn recover(&mut self, err: &ReadPcmError, silent: bool) -> VlcResult<()>;
}

/// Queued read event for [`MemoryAlsaPcm`], supporting normal PCM chunks and error injection.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SimulatedRead {
    Frames(Vec<u8>),
    Again,
    XRun,
    Fatal(String),
}

/// Hardware capabilities & deterministic state for an in-memory ALSA capture device.
#[derive(Debug, Clone)]
pub struct MemoryAlsaPcm {
    pub expected_device: Option<String>,
    pub device_info: SndPcmInfo,
    pub supported_formats: Vec<SndPcmFormat>,
    pub min_channels: u32,
    pub max_channels: u32,
    pub supported_rates: Vec<u32>,
    pub rate_dir: i32,
    pub period_size_dir: i32,
    pub simulated_delay_frames: i64,
    pub recover_to_state: SndPcmState,
    pub allow_recover: bool,
    pub read_queue: VecDeque<SimulatedRead>,
    pub open_mode: Option<AlsaOpenMode>,
    pub state: SndPcmState,
    pub committed_hw: Option<SndPcmHwParams>,
}

impl Default for MemoryAlsaPcm {
    fn default() -> Self {
        Self {
            expected_device: None,
            device_info: SndPcmInfo {
                name: "Virtual ALSA Capture".to_owned(),
                id: "hw:0,0".to_owned(),
                subdevice_name: "subdevice #0".to_owned(),
            },
            supported_formats: vec![
                SndPcmFormat::S16Le,
                SndPcmFormat::S32Le,
                SndPcmFormat::FloatLe,
            ],
            min_channels: 1,
            max_channels: 2,
            supported_rates: RATE_VALUES.to_vec(),
            rate_dir: 0,
            period_size_dir: 0,
            simulated_delay_frames: 0,
            recover_to_state: SndPcmState::Prepared,
            allow_recover: true,
            read_queue: VecDeque::new(),
            open_mode: None,
            state: SndPcmState::Open,
            committed_hw: None,
        }
    }
}

impl MemoryAlsaPcm {
    pub fn push_pcm_frames(&mut self, bytes: Vec<u8>) {
        self.read_queue.push_back(SimulatedRead::Frames(bytes));
    }

    pub fn push_read_event(&mut self, event: SimulatedRead) {
        self.read_queue.push_back(event);
    }

    fn bytes_per_frame(&self) -> usize {
        let Some(hw) = &self.committed_hw else {
            return 0;
        };
        let fmt_bytes = hw
            .format
            .map(SndPcmFormat::physical_bytes_per_sample)
            .unwrap_or(1);
        fmt_bytes.saturating_mul(hw.channels as usize)
    }
}

impl AlsaPcmDevice for MemoryAlsaPcm {
    fn open(&mut self, device: &str, stream: SndPcmStream, mode: AlsaOpenMode) -> VlcResult<()> {
        if stream != SndPcmStream::Capture {
            return Err(VlcError::InvalidArg("only capture stream is supported".to_owned()));
        }
        if let Some(expected) = &self.expected_device {
            if expected != device {
                return Err(VlcError::NotFound(format!(
                    "No such ALSA device \"{device}\""
                )));
            }
        }
        self.open_mode = Some(mode);
        self.state = SndPcmState::Open;
        Ok(())
    }

    fn close(&mut self) {
        self.state = SndPcmState::Disconnected;
        self.open_mode = None;
    }

    fn pcm_dump(&self) -> VlcResult<String> {
        Ok(format!(
            "Hardware PCM card 0 '{}' device 0 subdevice 0\nIts setup is:\n  stream       : CAPTURE\n",
            self.device_info.name
        ))
    }

    fn info(&self) -> VlcResult<SndPcmInfo> {
        Ok(self.device_info.clone())
    }

    fn status_dump(&self) -> VlcResult<String> {
        Ok(format!("  state       : {:?}\n", self.state))
    }

    fn state(&self) -> SndPcmState {
        self.state
    }

    fn hw_params_any(&mut self, hw: &mut SndPcmHwParams) -> VlcResult<()> {
        *hw = SndPcmHwParams {
            rate_resample: true,
            access: None,
            format: None,
            channels: self.max_channels,
            max_channels: Some(self.max_channels),
            rate: self.supported_rates.iter().copied().max().unwrap_or(48_000),
            max_rate: None,
            buffer_time_us: 300_000,
            period_time_us: 75_000,
            period_size_frames: 0,
            period_size_dir: self.period_size_dir,
        };
        Ok(())
    }

    fn hw_params_set_rate_resample(
        &mut self,
        hw: &mut SndPcmHwParams,
        enable: bool,
    ) -> VlcResult<()> {
        hw.rate_resample = enable;
        Ok(())
    }

    fn hw_params_set_access(
        &mut self,
        hw: &mut SndPcmHwParams,
        access: SndPcmAccess,
    ) -> VlcResult<()> {
        if access != SndPcmAccess::RwInterleaved {
            return Err(VlcError::Unsupported(format!(
                "access mode {access:?} unsupported"
            )));
        }
        hw.access = Some(access);
        Ok(())
    }

    fn hw_params_test_format(&self, _hw: &SndPcmHwParams, format: SndPcmFormat) -> bool {
        self.supported_formats.contains(&format)
    }

    fn hw_params_set_format(
        &mut self,
        hw: &mut SndPcmHwParams,
        format: SndPcmFormat,
    ) -> VlcResult<()> {
        if !self.supported_formats.contains(&format) {
            return Err(VlcError::Unsupported(format!(
                "sample format {format:?} not supported"
            )));
        }
        hw.format = Some(format);
        Ok(())
    }

    fn hw_params_set_channels_max(
        &mut self,
        hw: &mut SndPcmHwParams,
        channels: &mut u32,
    ) -> VlcResult<()> {
        if *channels < self.min_channels {
            return Err(VlcError::InvalidArg("channels below minimum".to_owned()));
        }
        let clamped = (*channels).min(self.max_channels);
        hw.max_channels = Some(clamped);
        *channels = clamped;
        Ok(())
    }

    fn hw_params_set_channels_last(
        &mut self,
        hw: &mut SndPcmHwParams,
        channels: &mut u32,
    ) -> VlcResult<()> {
        let cap = hw.max_channels.unwrap_or(self.max_channels).min(self.max_channels);
        if cap < self.min_channels {
            return Err(VlcError::InvalidArg("no valid channel count".to_owned()));
        }
        hw.channels = cap;
        *channels = cap;
        Ok(())
    }

    fn hw_params_set_rate_max(
        &mut self,
        hw: &mut SndPcmHwParams,
        rate: &mut u32,
    ) -> VlcResult<i32> {
        let best = self
            .supported_rates
            .iter()
            .copied()
            .filter(|&r| r <= *rate)
            .max()
            .ok_or_else(|| VlcError::InvalidArg(format!("no supported rate <= {rate}")))?;
        hw.max_rate = Some(best);
        *rate = best;
        Ok(self.rate_dir)
    }

    fn hw_params_set_rate_last(
        &mut self,
        hw: &mut SndPcmHwParams,
        rate: &mut u32,
    ) -> VlcResult<i32> {
        let limit = hw.max_rate.unwrap_or(*rate);
        let best = self
            .supported_rates
            .iter()
            .copied()
            .filter(|&r| r <= limit)
            .max()
            .ok_or_else(|| VlcError::InvalidArg(format!("no supported rate <= {limit}")))?;
        hw.rate = best;
        *rate = best;
        Ok(self.rate_dir)
    }

    fn hw_params_set_buffer_time_near(
        &mut self,
        hw: &mut SndPcmHwParams,
        buffer_time_us: &mut u32,
    ) -> VlcResult<i32> {
        let clamped = (*buffer_time_us).max(4_000);
        hw.buffer_time_us = clamped;
        *buffer_time_us = clamped;
        Ok(0)
    }

    fn hw_params_set_period_time_near(
        &mut self,
        hw: &mut SndPcmHwParams,
        period_time_us: &mut u32,
    ) -> VlcResult<i32> {
        let clamped = (*period_time_us).max(1_000);
        hw.period_time_us = clamped;
        let frames = (u64::from(hw.rate) * u64::from(clamped)) / 1_000_000;
        hw.period_size_frames = frames.max(1);
        *period_time_us = clamped;
        Ok(0)
    }

    fn hw_params_get_period_size(&self, hw: &SndPcmHwParams) -> VlcResult<(u64, i32)> {
        if hw.period_size_frames == 0 {
            return Err(VlcError::InvalidArg("period size uninitialized".to_owned()));
        }
        Ok((hw.period_size_frames, self.period_size_dir))
    }

    fn hw_params_commit(&mut self, hw: &SndPcmHwParams) -> VlcResult<()> {
        if hw.access.is_none() || hw.format.is_none() {
            return Err(VlcError::InvalidArg("incomplete hardware parameters".to_owned()));
        }
        self.committed_hw = Some(hw.clone());
        self.state = SndPcmState::Prepared;
        Ok(())
    }

    fn frames_to_bytes(&self, frames: u64) -> usize {
        (frames as usize).saturating_mul(self.bytes_per_frame())
    }

    fn poll_ready(&mut self) -> VlcResult<bool> {
        Ok(!self.read_queue.is_empty())
    }

    fn start(&mut self) -> VlcResult<()> {
        if self.state != SndPcmState::Prepared {
            return Err(VlcError::Generic("PCM device not in Prepared state".to_owned()));
        }
        self.state = SndPcmState::Running;
        Ok(())
    }

    fn delay(&self) -> VlcResult<i64> {
        Ok(self.simulated_delay_frames)
    }

    fn readi(&mut self, buffer: &mut [u8], frames: u64) -> Result<u64, ReadPcmError> {
        if self.state != SndPcmState::Running {
            return Err(ReadPcmError::Fatal(VlcError::Io(
                "PCM stream is not running".to_owned(),
            )));
        }
        let Some(event) = self.read_queue.pop_front() else {
            return Err(ReadPcmError::Again);
        };
        match event {
            SimulatedRead::Again => Err(ReadPcmError::Again),
            SimulatedRead::XRun => {
                self.state = SndPcmState::XRun;
                Err(ReadPcmError::Recoverable("Broken pipe (XRUN)".to_owned()))
            }
            SimulatedRead::Fatal(msg) => {
                self.state = SndPcmState::Disconnected;
                Err(ReadPcmError::Fatal(VlcError::Io(msg)))
            }
            SimulatedRead::Frames(src) => {
                let bpf = self.bytes_per_frame().max(1);
                let max_bytes = (frames as usize).saturating_mul(bpf).min(buffer.len());
                let copy_len = src.len().min(max_bytes);
                let actual_frames = (copy_len / bpf) as u64;
                let aligned_bytes = (actual_frames as usize) * bpf;
                buffer[..aligned_bytes].copy_from_slice(&src[..aligned_bytes]);
                Ok(actual_frames)
            }
        }
    }

    fn recover(&mut self, err: &ReadPcmError, _silent: bool) -> VlcResult<()> {
        match err {
            ReadPcmError::Recoverable(_) if self.allow_recover => {
                self.state = self.recover_to_state;
                Ok(())
            }
            _ => Err(VlcError::Io("cannot recover PCM stream".to_owned())),
        }
    }
}

// ============================================================================
// Demux State, Capture Output & Lifecycle (Open / Thread / Control / Close)
// ============================================================================

/// Output produced by one capture step (`es_out_SetPCR` + `es_out_Send` in `Thread()`).
#[derive(Debug, Clone, PartialEq)]
pub struct CapturedPacket {
    pub pcr: VlcTick,
    pub frame: VlcFrame,
}

/// Port of `demux_sys_t` combined with `demux_t` state for ALSA capture.
#[derive(Debug)]
pub struct AlsaDemux<D: AlsaPcmDevice> {
    pub pcm: D,
    pub device_name: String,
    pub format: EsFormat,
    pub start: VlcTick,
    pub caching: VlcTick,
    pub period_size: u64,
    pub rate: u32,
    pub logs: Vec<AlsaLogEntry>,
    started: bool,
    closed: bool,
}

impl<D: AlsaPcmDevice> AlsaDemux<D> {
    fn log(&mut self, level: AlsaLogLevel, message: impl Into<String>) {
        self.logs.push(AlsaLogEntry {
            level,
            message: message.into(),
        });
    }

    fn dump_text(&mut self, prefix: &str, text: &str) {
        let trimmed = strip_trailing_newline(text);
        self.log(AlsaLogLevel::Debug, format!("{prefix}{trimmed}"));
    }

    fn dump_device(&mut self) {
        if let Ok(dumped) = self.pcm.pcm_dump() {
            self.dump_text(" ", &dumped);
        }
        if let Ok(info) = self.pcm.info() {
            self.log(AlsaLogLevel::Debug, format!(" device name   : {}", info.name));
            self.log(AlsaLogLevel::Debug, format!(" device ID     : {}", info.id));
            self.log(
                AlsaLogLevel::Debug,
                format!(" subdevice name: {}", info.subdevice_name),
            );
        }
    }

    fn dump_device_status(&mut self) {
        if let Ok(status) = self.pcm.status_dump() {
            self.dump_text("current status:\n", &status);
        }
    }

    /// Ports `Open(vlc_object_t *)` in `modules/access/alsa.c`.
    pub fn open(mut pcm: D, config: &AlsaConfig, now: VlcTick) -> VlcResult<Self> {
        let device_name = resolve_device_name(config.location.as_deref()).to_owned();
        pcm.open(&device_name, SndPcmStream::Capture, AlsaOpenMode::CAPTURE_DEFAULT)?;

        let mut logs = Vec::new();
        logs.push(AlsaLogEntry {
            level: AlsaLogLevel::Debug,
            message: format!("using ALSA device: {device_name}"),
        });

        let mut demux = Self {
            pcm,
            device_name,
            format: EsFormat::init_audio(VlcFourcc(0)),
            start: now,
            caching: vlc_tick_from_ms(config.live_caching_ms),
            period_size: 0,
            rate: 0,
            logs,
            started: false,
            closed: false,
        };

        demux.dump_device();

        let result = demux.negotiate_hw_params(config);
        if let Err(err) = result {
            demux.pcm.close();
            demux.closed = true;
            return Err(err);
        }

        Ok(demux)
    }

    fn negotiate_hw_params(&mut self, config: &AlsaConfig) -> VlcResult<()> {
        let mut hw = SndPcmHwParams::default();
        self.pcm.hw_params_any(&mut hw)?;
        let initial_dump = hw.dump();
        self.dump_text("initial hardware setup:\n", &initial_dump);

        if let Err(e) = self.pcm.hw_params_set_rate_resample(&mut hw, false) {
            self.log(AlsaLogLevel::Error, format!("cannot disable resampling: {e}"));
            return Err(e);
        }

        if let Err(e) = self
            .pcm
            .hw_params_set_access(&mut hw, SndPcmAccess::RwInterleaved)
        {
            self.log(AlsaLogLevel::Error, format!("cannot set access mode: {e}"));
            return Err(e);
        }

        let mut selected_format = SndPcmFormat::Unknown;
        for &candidate in preferred_format_choices(config.big_endian) {
            if self.pcm.hw_params_test_format(&hw, candidate) {
                if let Err(e) = self.pcm.hw_params_set_format(&mut hw, candidate) {
                    self.log(AlsaLogLevel::Error, format!("cannot set sample format: {e}"));
                    return Err(e);
                }
                selected_format = candidate;
                break;
            }
        }

        if selected_format == SndPcmFormat::Unknown {
            self.log(AlsaLogLevel::Error, "no supported sample format");
            return Err(VlcError::Unsupported("no supported sample format".to_owned()));
        }

        let vlc_codec = selected_format.to_vlc_fourcc().ok_or_else(|| {
            VlcError::Unsupported("unmapped ALSA sample format".to_owned())
        })?;
        let mut fmt = EsFormat::init_audio(vlc_codec);

        let mut param: u32 = 1 + u32::from(config.stereo);
        if let Err(e) = self.pcm.hw_params_set_channels_max(&mut hw, &mut param) {
            self.log(
                AlsaLogLevel::Error,
                format!("cannot restrict channels count: {e}"),
            );
            return Err(e);
        }
        if let Err(e) = self.pcm.hw_params_set_channels_last(&mut hw, &mut param) {
            self.log(AlsaLogLevel::Error, format!("cannot set channels count: {e}"));
            return Err(e);
        }
        if param == 0 || param >= 6 {
            return Err(VlcError::Unsupported(format!(
                "unsupported channel count {param}"
            )));
        }
        fmt.audio.channels = param as u8;
        fmt.audio.physical_channels = VLC_CHAN_MAPS[param as usize];

        let mut rate = config.sample_rate;
        if let Err(e) = self.pcm.hw_params_set_rate_max(&mut hw, &mut rate) {
            self.log(
                AlsaLogLevel::Error,
                format!("cannot restrict rate to {MAX_SUPPORTED_SAMPLERATE} Hz or less: {e}"),
            );
            return Err(e);
        }
        let rate_dir = match self.pcm.hw_params_set_rate_last(&mut hw, &mut rate) {
            Ok(dir) => dir,
            Err(e) => {
                self.log(AlsaLogLevel::Error, format!("cannot set sample rate: {e}"));
                return Err(e);
            }
        };
        if rate_dir != 0 {
            self.log(AlsaLogLevel::Warn, "sample rate is not integral");
        }
        fmt.audio.rate = rate;
        self.rate = rate;

        let mut buffer_time_us = u32::try_from(self.caching.max(0)).unwrap_or(u32::MAX);
        if let Err(e) = self
            .pcm
            .hw_params_set_buffer_time_near(&mut hw, &mut buffer_time_us)
        {
            self.log(
                AlsaLogLevel::Error,
                format!("cannot set buffer duration: {e}"),
            );
            return Err(e);
        }

        let mut period_time_us = buffer_time_us / 4;
        if let Err(e) = self
            .pcm
            .hw_params_set_period_time_near(&mut hw, &mut period_time_us)
        {
            self.log(AlsaLogLevel::Error, format!("cannot set period: {e}"));
            return Err(e);
        }

        let (period_size, period_dir) = match self.pcm.hw_params_get_period_size(&hw) {
            Ok(v) => v,
            Err(e) => {
                self.log(AlsaLogLevel::Error, format!("cannot get period size: {e}"));
                return Err(e);
            }
        };
        self.period_size = if period_dir > 0 {
            period_size.saturating_add(1)
        } else {
            period_size
        };

        if let Err(e) = self.pcm.hw_params_commit(&hw) {
            self.log(
                AlsaLogLevel::Error,
                format!("cannot commit hardware parameters: {e}"),
            );
            return Err(e);
        }
        let final_dump = hw.dump();
        self.dump_text("final HW setup:\n", &final_dump);

        fmt.prepare_audio();
        self.format = fmt;
        Ok(())
    }

    /// Starts the PCM stream (`snd_pcm_start` at entry to `Thread()`).
    pub fn start_capture(&mut self) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::Generic("demux is closed".to_owned()));
        }
        if let Err(e) = self.pcm.start() {
            self.log(AlsaLogLevel::Error, format!("cannot prepare device: {e}"));
            return Err(e);
        }
        self.started = true;
        Ok(())
    }

    /// Executes one non-blocking capture iteration of `Thread()` in `modules/access/alsa.c`.
    ///
    /// Returns:
    /// - `Ok(Some(packet))` when audio frames were read and timestamped.
    /// - `Ok(None)` when `EAGAIN` occurred or an XRUN was successfully recovered and the stream
    ///   returned to `Prepared`/`Running`.
    /// - `Err(...)` when an unrecoverable error occurred.
    pub fn step_capture(&mut self, now: VlcTick) -> VlcResult<Option<CapturedPacket>> {
        if self.closed {
            return Err(VlcError::Generic("demux is closed".to_owned()));
        }
        if !self.started {
            self.start_capture()?;
        }

        let bytes = self.pcm.frames_to_bytes(self.period_size);
        let mut buffer = vec![0u8; bytes];

        let read_res = self.pcm.readi(&mut buffer, self.period_size);
        let mut pts = now;

        let frames = match read_res {
            Ok(frames) => frames,
            Err(ReadPcmError::Again) => return Ok(None),
            Err(err) => {
                let recover_res = self.pcm.recover(&err, true);
                if recover_res.is_ok() {
                    self.log(AlsaLogLevel::Warn, format!("cannot read samples: {err}"));
                    match self.pcm.state() {
                        SndPcmState::Prepared => {
                            if let Err(start_err) = self.pcm.start() {
                                self.log(
                                    AlsaLogLevel::Error,
                                    format!("cannot prepare device: {start_err}"),
                                );
                                return Err(start_err);
                            }
                            return Ok(None);
                        }
                        SndPcmState::Running => return Ok(None),
                        _ => {}
                    }
                }
                self.log(
                    AlsaLogLevel::Error,
                    format!("cannot recover record stream: {err}"),
                );
                self.dump_device_status();
                return Err(match err {
                    ReadPcmError::Fatal(e) => e,
                    other => VlcError::Io(other.to_string()),
                });
            }
        };

        let mut delay = self.pcm.delay().unwrap_or(0);
        delay = delay.saturating_add(frames as i64);
        pts -= vlc_tick_from_samples(delay, self.rate);

        let actual_bytes = self.pcm.frames_to_bytes(frames);
        buffer.truncate(actual_bytes);

        let mut frame = VlcFrame::new(buffer);
        frame.nb_samples = u32::try_from(frames).unwrap_or(u32::MAX);
        frame.pts = pts;
        frame.length = vlc_tick_from_samples(frames as i64, self.rate);

        Ok(Some(CapturedPacket {
            pcr: frame.pts,
            frame,
        }))
    }

    /// Ports `Control(demux_t *, int, va_list)` in `modules/access/alsa.c`.
    pub fn control(&self, query: DemuxControlQuery, now: VlcTick) -> VlcResult<DemuxControlResult> {
        match query {
            DemuxControlQuery::GetTime => Ok(DemuxControlResult::Tick(now - self.start)),
            DemuxControlQuery::GetPtsDelay => Ok(DemuxControlResult::Tick(self.caching)),
            DemuxControlQuery::HasUnsupportedMeta
            | DemuxControlQuery::CanRecord
            | DemuxControlQuery::CanPause
            | DemuxControlQuery::CanControlPace
            | DemuxControlQuery::CanControlRate
            | DemuxControlQuery::CanSeek => Ok(DemuxControlResult::Bool(false)),
            DemuxControlQuery::Other(code) => Err(VlcError::Generic(format!(
                "unsupported demux control query {code}"
            ))),
        }
    }

    /// Ports `Close(vlc_object_t *)` in `modules/access/alsa.c`.
    pub fn close(mut self) {
        if !self.closed {
            self.pcm.close();
            self.closed = true;
        }
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_module_descriptor_and_format_mappings() {
        let desc = module_descriptor();
        assert_eq!(desc.shortname, "ALSA");
        assert_eq!(desc.capability, "access");
        assert_eq!(desc.shortcut, "alsa");
        assert_eq!(desc.default_samplerate, 48_000);
        assert_eq!(desc.rate_values.len(), desc.rate_names.len());

        assert_eq!(SndPcmFormat::S16Le.to_vlc_fourcc(), Some(VLC_CODEC_S16L));
        assert_eq!(SndPcmFormat::FloatBe.to_vlc_fourcc(), Some(VLC_CODEC_F32B));
        assert_eq!(SndPcmFormat::S24Le.to_vlc_fourcc(), Some(VLC_CODEC_S24L32));
        assert_eq!(SndPcmFormat::S20_3Le.to_vlc_fourcc(), Some(VLC_CODEC_S24L));
        assert_eq!(SndPcmFormat::Unknown.to_vlc_fourcc(), None);

        let le_choices = preferred_format_choices(false);
        let be_choices = preferred_format_choices(true);
        assert_eq!(le_choices[0], SndPcmFormat::FloatLe);
        assert_eq!(be_choices[0], SndPcmFormat::FloatBe);
        assert_eq!(resolve_device_name(None), "default");
        assert_eq!(resolve_device_name(Some("")), "default");
        assert_eq!(resolve_device_name(Some("hw:1,0")), "hw:1,0");
    }

    #[test]
    fn test_open_negotiates_format_channels_rate_and_period() {
        let pcm = MemoryAlsaPcm {
            supported_formats: vec![SndPcmFormat::S24_3Le, SndPcmFormat::S16Le],
            period_size_dir: 1,
            ..MemoryAlsaPcm::default()
        };
        let cfg = AlsaConfig {
            location: Some("plughw:0,0".to_owned()),
            stereo: true,
            sample_rate: 48_000,
            live_caching_ms: 200,
            big_endian: false,
        };

        let demux = AlsaDemux::open(pcm, &cfg, 1_000_000).expect("open should succeed");
        assert_eq!(demux.device_name, "plughw:0,0");
        assert_eq!(demux.format.codec, VLC_CODEC_S16L);
        assert_eq!(demux.format.audio.channels, 2);
        assert_eq!(demux.format.audio.physical_channels, AOUT_CHANS_2_0);
        assert_eq!(demux.format.audio.bits_per_sample, 16);
        assert_eq!(demux.format.audio.block_align, 4);
        assert_eq!(demux.rate, 48_000);
        assert_eq!(demux.caching, vlc_tick_from_ms(200));
        // 200 ms / 4 = 50 ms at 48 kHz = 2400 frames, +1 because period_size_dir > 0.
        assert_eq!(demux.period_size, 2401);
        assert_eq!(
            demux.control(DemuxControlQuery::GetPtsDelay, 1_500_000),
            Ok(DemuxControlResult::Tick(200_000))
        );
        assert_eq!(
            demux.control(DemuxControlQuery::GetTime, 1_500_000),
            Ok(DemuxControlResult::Tick(500_000))
        );
        assert_eq!(
            demux.control(DemuxControlQuery::CanSeek, 1_500_000),
            Ok(DemuxControlResult::Bool(false))
        );
    }

    #[test]
    fn test_capture_timestamps_and_xrun_recovery() {
        let mut pcm = MemoryAlsaPcm {
            supported_formats: vec![SndPcmFormat::S16Le],
            simulated_delay_frames: 48,
            ..MemoryAlsaPcm::default()
        };
        // 48 frames of 16-bit stereo = 192 bytes (1 ms at 48 kHz).
        pcm.push_read_event(SimulatedRead::Again);
        pcm.push_read_event(SimulatedRead::XRun);
        pcm.push_pcm_frames(vec![0xAB; 192]);

        let cfg = AlsaConfig {
            stereo: true,
            sample_rate: 48_000,
            live_caching_ms: 40,
            big_endian: false,
            ..AlsaConfig::default()
        };
        let mut demux = AlsaDemux::open(pcm, &cfg, 100_000).expect("open should succeed");
        demux.start_capture().expect("start_capture should succeed");

        // EAGAIN returns Ok(None).
        assert_eq!(demux.step_capture(120_000), Ok(None));
        // XRUN triggers recover() -> Prepared -> start() -> Ok(None).
        assert_eq!(demux.step_capture(125_000), Ok(None));
        assert_eq!(demux.pcm.state(), SndPcmState::Running);

        // Next read returns 48 frames; delay(48) + frames(48) = 96 samples = 2000 us.
        let pkt = demux
            .step_capture(130_000)
            .expect("capture should succeed")
            .expect("packet should be produced");
        assert_eq!(pkt.frame.nb_samples, 48);
        assert_eq!(pkt.frame.data.len(), 192);
        assert_eq!(pkt.frame.length, 1_000);
        assert_eq!(pkt.frame.pts, 128_000);
        assert_eq!(pkt.pcr, 128_000);

        demux.close();
    }

    #[test]
    fn test_open_fails_when_no_supported_format() {
        let pcm = MemoryAlsaPcm {
            supported_formats: Vec::new(),
            ..MemoryAlsaPcm::default()
        };
        let err = AlsaDemux::open(pcm, &AlsaConfig::default(), 0)
            .expect_err("open without supported formats must fail");
        assert!(matches!(err, VlcError::Unsupported(_)));
    }
}
