//! Pure-Rust port of `videolan/vlc` `modules/codec/avcodec/audio.c`.
//!
//! Audio decoder using libavcodec-style codec abstractions, ported cleanly
//! to safe pure Rust for MediaStrike.
//!
//! Upstream provenance:
//! - File: `modules/codec/avcodec/audio.c` (plus channel-map / xiph / aout /
//!   date helpers referenced directly by `audio.c`)
//! - Copyright (C) 1999-2003 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>,
//!   Gildas Bazin <gbazin@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GPL-2.0-or-later

#![allow(dead_code)]

use std::collections::VecDeque;

use crate::prelude::*;

// ============================================================================
// Constants & FourCC definitions
// ============================================================================

/// Maximum number of mapped physical audio channels (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 15;

/// Maximum number of unmapped input audio channels (`INPUT_CHAN_MAX`).
pub const INPUT_CHAN_MAX: usize = 64;

/// Required trailing zero-padding bytes for libavcodec packet/extradata buffers.
pub const AV_INPUT_BUFFER_PADDING_SIZE: usize = 64;

/// Maximum number of Xiph header packets (`XIPH_MAX_HEADER_COUNT`).
pub const XIPH_MAX_HEADER_COUNT: usize = 256;

/// Frame flag: content does not follow the last frame (`VLC_FRAME_FLAG_DISCONTINUITY`).
pub const VLC_FRAME_FLAG_DISCONTINUITY: u32 = 0x0001;

/// Frame flag: frame is corrupted / data loss (`VLC_FRAME_FLAG_CORRUPTED`).
pub const VLC_FRAME_FLAG_CORRUPTED: u32 = 0x0400;

/// Shift for module-private frame flags (`VLC_FRAME_FLAG_PRIVATE_SHIFT`).
pub const BLOCK_FLAG_PRIVATE_SHIFT: u32 = 24;

/// Private flag indicating the input block already has trailing padding allocated.
pub const BLOCK_FLAG_PRIVATE_REALLOCATED: u32 = 1 << BLOCK_FLAG_PRIVATE_SHIFT;

/// Decoder status codes matching `VLCDEC_*` in `include/vlc_codec.h`.
pub const VLCDEC_SUCCESS: i32 = 0;
pub const VLCDEC_ECRITICAL: i32 = -1;
pub const VLCDEC_RELOAD: i32 = -100;

// Audio channel bitmasks (`AOUT_CHAN_*` from `include/vlc_es.h`)
pub const AOUT_CHAN_FRONT_CENTER: u32 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u32 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u32 = 1 << 2;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: u32 = 1 << 3;
pub const AOUT_CHAN_REARCENTER: u32 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u32 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u32 = 1 << 6;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: u32 = 1 << 7;
pub const AOUT_CHAN_SIDE_LEFT: u32 = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: u32 = 1 << 9;
pub const AOUT_CHAN_TOP_CENTER: u32 = 1 << 10;
pub const AOUT_CHAN_TOP_FRONT_CENTER: u32 = 1 << 11;
pub const AOUT_CHAN_FRONT_LFE_LEFT: u32 = 1 << 12;
pub const AOUT_CHAN_TOP_FRONT_LEFT: u32 = 1 << 13;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: u32 = 1 << 14;

pub const AOUT_CHAN_LEFT: u32 = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: u32 = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: u32 = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: u32 = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: u32 = AOUT_CHAN_FRONT_LFE_LEFT;

/// Dual-mono channel mode flag (`AOUT_CHANMODE_DUALMONO`).
pub const AOUT_CHANMODE_DUALMONO: u16 = 0x1;

// Libavutil channel bitmasks (`AV_CH_*`)
pub const AV_CH_FRONT_LEFT: u64 = 1 << 0;
pub const AV_CH_FRONT_RIGHT: u64 = 1 << 1;
pub const AV_CH_FRONT_CENTER: u64 = 1 << 2;
pub const AV_CH_LOW_FREQUENCY: u64 = 1 << 3;
pub const AV_CH_BACK_LEFT: u64 = 1 << 4;
pub const AV_CH_BACK_RIGHT: u64 = 1 << 5;
pub const AV_CH_FRONT_LEFT_OF_CENTER: u64 = 1 << 6;
pub const AV_CH_FRONT_RIGHT_OF_CENTER: u64 = 1 << 7;
pub const AV_CH_BACK_CENTER: u64 = 1 << 8;
pub const AV_CH_SIDE_LEFT: u64 = 1 << 9;
pub const AV_CH_SIDE_RIGHT: u64 = 1 << 10;
pub const AV_CH_TOP_CENTER: u64 = 1 << 11;
pub const AV_CH_TOP_FRONT_LEFT: u64 = 1 << 12;
pub const AV_CH_TOP_FRONT_CENTER: u64 = 1 << 13;
pub const AV_CH_TOP_FRONT_RIGHT: u64 = 1 << 14;
pub const AV_CH_TOP_BACK_LEFT: u64 = 1 << 15;
pub const AV_CH_TOP_BACK_CENTER: u64 = 1 << 16;
pub const AV_CH_TOP_BACK_RIGHT: u64 = 1 << 17;
pub const AV_CH_STEREO_LEFT: u64 = 1 << 29;
pub const AV_CH_STEREO_RIGHT: u64 = 1 << 30;

// Audio codec FourCCs (`include/vlc_fourcc.h`)
pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc::from_bytes(*b"undf");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
pub const VLC_CODEC_ALAC: VlcFourcc = VlcFourcc::from_bytes(*b"alac");

pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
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

/// Mapping between libavcodec channel mask bits and VLC `AOUT_CHAN_*` masks (`pi_channels_map`).
pub const PI_CHANNELS_MAP: [(u64, u32); 20] = [
    (AV_CH_FRONT_LEFT, AOUT_CHAN_LEFT),
    (AV_CH_FRONT_RIGHT, AOUT_CHAN_RIGHT),
    (AV_CH_FRONT_CENTER, AOUT_CHAN_CENTER),
    (AV_CH_LOW_FREQUENCY, AOUT_CHAN_LFE),
    (AV_CH_BACK_LEFT, AOUT_CHAN_REARLEFT),
    (AV_CH_BACK_RIGHT, AOUT_CHAN_REARRIGHT),
    (AV_CH_FRONT_LEFT_OF_CENTER, AOUT_CHAN_FRONT_LEFT_CENTER),
    (AV_CH_FRONT_RIGHT_OF_CENTER, AOUT_CHAN_FRONT_RIGHT_CENTER),
    (AV_CH_BACK_CENTER, AOUT_CHAN_REARCENTER),
    (AV_CH_SIDE_LEFT, AOUT_CHAN_MIDDLELEFT),
    (AV_CH_SIDE_RIGHT, AOUT_CHAN_MIDDLERIGHT),
    (AV_CH_TOP_CENTER, AOUT_CHAN_TOP_CENTER),
    (AV_CH_TOP_FRONT_LEFT, AOUT_CHAN_TOP_FRONT_LEFT),
    (AV_CH_TOP_FRONT_CENTER, AOUT_CHAN_TOP_FRONT_CENTER),
    (AV_CH_TOP_FRONT_RIGHT, AOUT_CHAN_TOP_FRONT_RIGHT),
    (AV_CH_TOP_BACK_LEFT, 0),
    (AV_CH_TOP_BACK_CENTER, 0),
    (AV_CH_TOP_BACK_RIGHT, 0),
    (AV_CH_STEREO_LEFT, 0),
    (AV_CH_STEREO_RIGHT, 0),
];

/// VLC internal WG4 audio channel order (`pi_vlc_chan_order_wg4`).
pub const PI_VLC_CHAN_ORDER_WG4: [u32; AOUT_CHAN_MAX] = [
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

// ============================================================================
// Audio / Codec Enums & Data Structures
// ============================================================================

/// Audio sample format (`enum AVSampleFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum AvSampleFormat {
    #[default]
    None = -1,
    U8 = 0,
    S16 = 1,
    S32 = 2,
    Flt = 3,
    Dbl = 4,
    U8p = 5,
    S16p = 6,
    S32p = 7,
    Fltp = 8,
    Dblp = 9,
}

impl AvSampleFormat {
    /// Converts a raw integer `AV_SAMPLE_FMT_*` value into `AvSampleFormat`.
    pub const fn from_raw(fmt: i32) -> Self {
        match fmt {
            0 => Self::U8,
            1 => Self::S16,
            2 => Self::S32,
            3 => Self::Flt,
            4 => Self::Dbl,
            5 => Self::U8p,
            6 => Self::S16p,
            7 => Self::S32p,
            8 => Self::Fltp,
            9 => Self::Dblp,
            _ => Self::None,
        }
    }

    /// Equivalent to `av_sample_fmt_is_planar`.
    pub const fn is_planar(self) -> bool {
        matches!(
            self,
            Self::U8p | Self::S16p | Self::S32p | Self::Fltp | Self::Dblp
        )
    }

    /// Bytes per single sample in one channel.
    pub const fn bytes_per_sample(self) -> usize {
        match self {
            Self::U8 | Self::U8p => 1,
            Self::S16 | Self::S16p => 2,
            Self::S32 | Self::S32p | Self::Flt | Self::Fltp => 4,
            Self::Dbl | Self::Dblp => 8,
            Self::None => 0,
        }
    }
}

/// Maps `AVSampleFormat` to VLC `VlcFourcc` (`GetVlcAudioFormat` in `audio.c`).
pub const fn get_vlc_audio_format(fmt: AvSampleFormat) -> VlcFourcc {
    match fmt {
        AvSampleFormat::U8 | AvSampleFormat::U8p => VLC_CODEC_U8,
        AvSampleFormat::S16 | AvSampleFormat::S16p => VLC_CODEC_S16N,
        AvSampleFormat::S32 | AvSampleFormat::S32p => VLC_CODEC_S32N,
        AvSampleFormat::Flt | AvSampleFormat::Fltp => VLC_CODEC_FL32,
        AvSampleFormat::Dbl | AvSampleFormat::Dblp => VLC_CODEC_FL64,
        AvSampleFormat::None => VLC_CODEC_S16N,
    }
}

/// Raw integer overload matching `GetVlcAudioFormat(int fmt)`.
pub const fn get_vlc_audio_format_raw(fmt: i32) -> VlcFourcc {
    get_vlc_audio_format(AvSampleFormat::from_raw(fmt))
}

/// Subset of `enum AVCodecID` referenced directly in `audio.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvCodecId {
    #[default]
    Unknown,
    Vorbis,
    Aac,
    AdpcmG726,
    Mp2,
    Mp3,
    Alac,
    Opus,
    Other(u32),
}

/// Audio channel type (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Libavutil channel layout descriptor (`AVChannelLayout`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AvChannelLayout {
    pub nb_channels: i32,
    pub mask: u64,
}

impl AvChannelLayout {
    /// Mirrors `av_channel_layout_default` for standard channel counts.
    pub const fn default_for_channels(nb_channels: i32) -> Self {
        let mask = match nb_channels {
            1 => AV_CH_FRONT_CENTER,
            2 => AV_CH_FRONT_LEFT | AV_CH_FRONT_RIGHT,
            3 => AV_CH_FRONT_LEFT | AV_CH_FRONT_RIGHT | AV_CH_FRONT_CENTER,
            4 => AV_CH_FRONT_LEFT | AV_CH_FRONT_RIGHT | AV_CH_BACK_LEFT | AV_CH_BACK_RIGHT,
            5 => {
                AV_CH_FRONT_LEFT
                    | AV_CH_FRONT_RIGHT
                    | AV_CH_FRONT_CENTER
                    | AV_CH_BACK_LEFT
                    | AV_CH_BACK_RIGHT
            }
            6 => {
                AV_CH_FRONT_LEFT
                    | AV_CH_FRONT_RIGHT
                    | AV_CH_FRONT_CENTER
                    | AV_CH_LOW_FREQUENCY
                    | AV_CH_BACK_LEFT
                    | AV_CH_BACK_RIGHT
            }
            7 => {
                AV_CH_FRONT_LEFT
                    | AV_CH_FRONT_RIGHT
                    | AV_CH_FRONT_CENTER
                    | AV_CH_LOW_FREQUENCY
                    | AV_CH_BACK_LEFT
                    | AV_CH_BACK_RIGHT
                    | AV_CH_BACK_CENTER
            }
            8 => {
                AV_CH_FRONT_LEFT
                    | AV_CH_FRONT_RIGHT
                    | AV_CH_FRONT_CENTER
                    | AV_CH_LOW_FREQUENCY
                    | AV_CH_BACK_LEFT
                    | AV_CH_BACK_RIGHT
                    | AV_CH_SIDE_LEFT
                    | AV_CH_SIDE_RIGHT
            }
            _ => 0,
        };
        Self { nb_channels, mask }
    }
}

/// Audio format description (`audio_format_t` / `audio_sample_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u32,
    pub chan_mode: u16,
    pub channel_type: AudioChannelType,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bits_per_sample: u32,
    pub block_align: u32,
    pub channels: u8,
}

impl AudioSampleFormat {
    /// Returns the number of channels in `physical_channels` (`aout_FormatNbChannels`).
    pub const fn nb_channels(&self) -> u32 {
        self.physical_channels.count_ones()
    }

    /// Computes `channels`, `bits_per_sample`, `bytes_per_frame`, and `frame_length`
    /// (`aout_FormatPrepare`).
    pub fn prepare(&mut self) {
        let channels = self.nb_channels();
        if channels > 0 {
            self.channels = channels.min(u8::MAX as u32) as u8;
        }
        self.bits_per_sample = aout_bits_per_sample(self.format);
        if self.bits_per_sample > 0 {
            self.bytes_per_frame = (self.bits_per_sample / 8) * u32::from(self.channels);
            self.frame_length = 1;
        }
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub audio: AudioSampleFormat,
    pub bitrate: u32,
    pub packetized: bool,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Audio,
            codec: VLC_CODEC_UNKNOWN,
            audio: AudioSampleFormat::default(),
            bitrate: 0,
            packetized: true,
            extra: Vec::new(),
        }
    }
}

/// Bresenham error-free timestamp tracker (`date_t` in `include/vlc_tick.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Date {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Date {
    /// Initializes a `Date` (`date_Init`).
    pub fn init(&mut self, num: u32, den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = num;
        self.divider_den = den;
        self.remainder = 0;
    }

    /// Changes rate while preserving fractional remainder (`date_Change`).
    pub fn change(&mut self, num: u32, den: u32) {
        debug_assert!(self.divider_num != 0);
        if self.divider_num != 0 {
            self.remainder =
                ((self.remainder as u64 * num as u64) / self.divider_num as u64) as u32;
        }
        self.divider_num = num;
        self.divider_den = den;
    }

    /// Sets the exact timestamp and resets remainder (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Gets the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances timestamp by `nb_samples` without cumulative rounding drift (`date_Increment`).
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        if self.divider_num == 0 {
            return self.date;
        }
        let dividend = (nb_samples as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128);
        let div = self.divider_num as i128;
        let quot = (dividend / div) as i64;
        let rem = (dividend % div) as u32;

        self.date = self.date.saturating_add(quot);
        self.remainder += rem;

        if self.remainder >= self.divider_num {
            self.date = self.date.saturating_add(1);
            self.remainder -= self.divider_num;
        }

        self.date
    }

    /// Moves timestamp backward by `nb_samples` (`date_Decrement`).
    pub fn decrement(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return self.date;
        }
        let dividend = (nb_samples as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128);
        let div = self.divider_num as i128;
        self.date = self.date.saturating_sub((dividend / div) as i64);
        let rem_adjust = (dividend % div) as u32;

        if self.remainder < rem_adjust {
            self.date = self.date.saturating_sub(1);
            self.remainder += self.divider_num;
        }
        self.remainder -= rem_adjust;
        self.date
    }
}

/// Decoded audio frame produced by libavcodec (`AVFrame`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AvFrame {
    /// Plane buffers (1 packed plane for interleaved formats, `channels` planes for planar formats).
    pub data: Vec<Vec<u8>>,
    /// Number of audio samples per channel.
    pub nb_samples: u32,
    /// Sample rate in Hz.
    pub sample_rate: u32,
    /// Sample format.
    pub sample_fmt: AvSampleFormat,
    /// Channel layout.
    pub ch_layout: AvChannelLayout,
}

/// Compressed input packet fed to libavcodec (`AVPacket`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AvPacket {
    /// Payload bytes (may include trailing zero padding beyond `payload_len`).
    pub data: Vec<u8>,
    /// Logical payload byte length excluding `AV_INPUT_BUFFER_PADDING_SIZE`.
    pub payload_len: usize,
    pub pts: VlcTick,
    pub dts: VlcTick,
}

impl AvPacket {
    /// Builds a zero-padded `AvPacket` from a `VlcFrame`.
    pub fn from_padded_frame(frame: &VlcFrame) -> Self {
        let payload_len = frame.data.len();
        let mut data = Vec::with_capacity(payload_len + AV_INPUT_BUFFER_PADDING_SIZE);
        data.extend_from_slice(&frame.data);
        data.resize(payload_len + AV_INPUT_BUFFER_PADDING_SIZE, 0);
        Self {
            data,
            payload_len,
            pts: frame.pts,
            dts: frame.dts,
        }
    }

    /// Returns the logical packet payload slice.
    pub fn payload(&self) -> &[u8] {
        &self.data[..self.payload_len.min(self.data.len())]
    }
}

/// Error codes returned by `AvAudioCodec` (`AVERROR(...)`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum AvError {
    /// `AVERROR(EAGAIN)`: output must be drained or more input is needed.
    Again,
    /// `AVERROR_EOF`: end of drained stream.
    Eof,
    /// `AVERROR(EINVAL)`: invalid state or parameters.
    Invalid,
    /// `AVERROR(ENOMEM)`: allocation failure.
    NoMem,
    /// Any other codec decode error (non-fatal to stream continuation).
    CodecError(i32, String),
}

/// Outcome of `open_audio_codec`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum OpenCodecOutcome {
    /// Codec opened and ready.
    Opened,
    /// Codec requires extradata before opening (`return 1` in C).
    WaitingForExtradata,
}

/// Outcome of `decode_audio` / `decode_block`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DecodeStatus {
    Success,
    Critical,
    Reload,
}

impl DecodeStatus {
    pub const fn as_vlcdec_code(self) -> i32 {
        match self {
            Self::Success => VLCDEC_SUCCESS,
            Self::Critical => VLCDEC_ECRITICAL,
            Self::Reload => VLCDEC_RELOAD,
        }
    }
}

/// Backend trait representing a libavcodec audio decoder implementation.
pub trait AvAudioCodec {
    fn id(&self) -> AvCodecId;
    fn name(&self) -> &str;
    fn open(&mut self, ctx: &mut AvCodecParameters) -> Result<(), AvError>;
    fn flush(&mut self);
    fn send_packet(&mut self, pkt: Option<&AvPacket>, ctx: &mut AvCodecParameters) -> Result<(), AvError>;
    fn receive_frame(&mut self, ctx: &mut AvCodecParameters) -> Result<AvFrame, AvError>;
}

/// Parameters shared between VLC's `audio.c` and the underlying codec (`AVCodecContext`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AvCodecParameters {
    pub codec_id: AvCodecId,
    pub sample_rate: u32,
    pub sample_fmt: AvSampleFormat,
    pub ch_layout: AvChannelLayout,
    pub block_align: u32,
    pub bit_rate: u32,
    pub bits_per_coded_sample: u32,
    pub extradata: Vec<u8>,
    pub extradata_size: usize,
}

/// Wrapper around codec state (`AVCodecContext`).
pub struct AvCodecContext {
    pub params: AvCodecParameters,
    pub codec: Box<dyn AvAudioCodec>,
    opened: bool,
}

impl AvCodecContext {
    pub fn new(codec: Box<dyn AvAudioCodec>) -> Self {
        let mut params = AvCodecParameters::default();
        params.codec_id = codec.id();
        Self {
            params,
            codec,
            opened: false,
        }
    }

    /// Equivalent to `avcodec_is_open(ctx)`.
    pub const fn is_open(&self) -> bool {
        self.opened
    }

    /// Opens the underlying codec (`ffmpeg_OpenCodec`).
    pub fn open(&mut self) -> Result<(), AvError> {
        self.codec.open(&mut self.params)?;
        self.opened = true;
        Ok(())
    }

    /// Flushes codec internal buffers (`avcodec_flush_buffers`).
    pub fn flush_buffers(&mut self) {
        self.codec.flush();
    }

    /// Sends an input packet or `None` to drain (`avcodec_send_packet`).
    pub fn send_packet(&mut self, pkt: Option<&AvPacket>) -> Result<(), AvError> {
        self.codec.send_packet(pkt, &mut self.params)
    }

    /// Receives a decoded frame (`avcodec_receive_frame`).
    pub fn receive_frame(&mut self) -> Result<AvFrame, AvError> {
        self.codec.receive_frame(&mut self.params)
    }
}

/// Diagnostic log entry emitted by the decoder (`msg_Warn` / `msg_Err`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Warn,
    Err,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Pure-Rust audio decoder corresponding to `decoder_t` + `decoder_sys_t` in `audio.c`.
pub struct AvcodecAudioDecoder {
    pub ctx: AvCodecContext,
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub end_date: Date,
    pub reject_count: u32,
    pub b_extract: bool,
    pub discontinuity: bool,
    pub pi_extraction: [usize; AOUT_CHAN_MAX],
    pub previous_channels: i32,
    pub previous_layout: u64,
    pub queued_frames: VecDeque<VlcFrame>,
    pub logs: Vec<LogEntry>,
    /// Optional format-update validator (`decoder_UpdateAudioFormat`). Returns `Err` to drop frame.
    pub format_update_ok: bool,
}

// ============================================================================
// Audio Output & Xiph Helpers (referenced directly by `audio.c`)
// ============================================================================

/// Returns bits per sample for linear PCM VLC FourCCs (`aout_BitsPerSample`).
pub const fn aout_bits_per_sample(format: VlcFourcc) -> u32 {
    if format.0 == VLC_CODEC_U8.0 || format.0 == VLC_CODEC_S8.0 {
        8
    } else if format.0 == VLC_CODEC_U16L.0
        || format.0 == VLC_CODEC_S16L.0
        || format.0 == VLC_CODEC_U16B.0
        || format.0 == VLC_CODEC_S16B.0
    {
        16
    } else if format.0 == VLC_CODEC_U24L.0
        || format.0 == VLC_CODEC_S24L.0
        || format.0 == VLC_CODEC_U24B.0
        || format.0 == VLC_CODEC_S24B.0
    {
        24
    } else if format.0 == VLC_CODEC_S24L32.0
        || format.0 == VLC_CODEC_S24B32.0
        || format.0 == VLC_CODEC_U32L.0
        || format.0 == VLC_CODEC_U32B.0
        || format.0 == VLC_CODEC_S32L.0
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

/// Splits Xiph-style packed headers (`xiph_SplitHeaders` in `modules/demux/xiph.h`).
pub fn xiph_split_headers(extra: &[u8]) -> VlcResult<Vec<&[u8]>> {
    if extra.is_empty() {
        return Err(VlcError::Generic("empty xiph extradata".to_string()));
    }
    let header_count_minus_one = extra[0] as usize;
    if 1 + header_count_minus_one > extra.len() {
        return Err(VlcError::Generic("truncated xiph header count".to_string()));
    }
    let count = header_count_minus_one + 1;
    if count > XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::Generic("too many xiph headers".to_string()));
    }

    let mut pos = 1usize;
    let mut sizes = Vec::with_capacity(count);
    let mut total_payload_minus_last = 0usize;

    for _ in 0..(count - 1) {
        let mut sz = 0usize;
        loop {
            if pos >= extra.len() {
                return Err(VlcError::Generic("truncated xiph header sizes".to_string()));
            }
            let b = extra[pos];
            pos += 1;
            sz = sz.saturating_add(b as usize);
            if b != 255 {
                break;
            }
        }
        total_payload_minus_last = total_payload_minus_last
            .checked_add(sz)
            .ok_or_else(|| VlcError::Generic("xiph header size overflow".to_string()))?;
        sizes.push(sz);
    }

    if pos.saturating_add(total_payload_minus_last) > extra.len() {
        return Err(VlcError::Generic("xiph payload exceeds extradata".to_string()));
    }

    let mut packets = Vec::with_capacity(count);
    for sz in sizes {
        packets.push(&extra[pos..pos + sz]);
        pos += sz;
    }
    packets.push(&extra[pos..]);
    Ok(packets)
}

/// Computes channel extraction mapping (`aout_CheckChannelExtraction` in `src/audio_output/common.c`).
///
/// Returns `(needs_extract, dst_layout, dst_channels)`.
pub fn aout_check_channel_extraction(
    selection: &mut [usize; AOUT_CHAN_MAX],
    order_dst: Option<&[u32; AOUT_CHAN_MAX]>,
    order_src: &[u32],
) -> (bool, u32, usize) {
    let dst_order = order_dst.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);
    let mut layout = 0u32;
    let mut out_count = 0usize;
    let mut indices = [0usize; AOUT_CHAN_MAX];

    for (i, &src_chan) in order_src.iter().enumerate() {
        if src_chan == 0 || (layout & src_chan) != 0 {
            continue;
        }
        if dst_order.contains(&src_chan) && out_count < AOUT_CHAN_MAX {
            indices[out_count] = i;
            out_count += 1;
            layout |= src_chan;
        }
    }

    let mut j = 0usize;
    for &dst_chan in dst_order.iter() {
        for &src_idx in &indices[..out_count] {
            if dst_chan == order_src[src_idx] {
                selection[j] = src_idx;
                j += 1;
                break;
            }
        }
    }

    let needs_reorder = (0..out_count).any(|i| selection[i] != i);
    let needs_extract = needs_reorder || out_count != order_src.len();
    (needs_extract, layout, out_count)
}

/// Interleaves planar audio samples (`aout_Interleave` in `src/audio_output/common.c`).
pub fn aout_interleave(
    planes: &[Vec<u8>],
    samples: usize,
    channels: usize,
    fourcc: VlcFourcc,
) -> Option<Vec<u8>> {
    let bps = (aout_bits_per_sample(fourcc) / 8) as usize;
    if bps == 0 || channels == 0 || planes.len() < channels {
        return None;
    }
    let total_bytes = samples.checked_mul(channels)?.checked_mul(bps)?;
    let mut dst = vec![0u8; total_bytes];

    for ch in 0..channels {
        let src = &planes[ch];
        if src.len() < samples * bps {
            return None;
        }
        for s in 0..samples {
            let src_off = s * bps;
            let dst_off = (s * channels + ch) * bps;
            dst[dst_off..dst_off + bps].copy_from_slice(&src[src_off..src_off + bps]);
        }
    }
    Some(dst)
}

/// Extracts and reorders channels (`aout_ChannelExtract` in `src/audio_output/common.c`).
pub fn aout_channel_extract(
    src: &[u8],
    src_channels: usize,
    dst_channels: usize,
    sample_count: usize,
    selection: &[usize],
    bits_per_sample: u32,
) -> Option<Vec<u8>> {
    let bps = (bits_per_sample / 8) as usize;
    if !matches!(bps, 1 | 2 | 4 | 8) || selection.len() < dst_channels {
        return None;
    }
    let needed_src = sample_count.checked_mul(src_channels)?.checked_mul(bps)?;
    if src.len() < needed_src {
        return None;
    }
    let dst_len = sample_count.checked_mul(dst_channels)?.checked_mul(bps)?;
    let mut dst = vec![0u8; dst_len];

    for i in 0..sample_count {
        let src_frame = i * src_channels * bps;
        let dst_frame = i * dst_channels * bps;
        for j in 0..dst_channels {
            let src_ch = selection[j];
            if src_ch >= src_channels {
                return None;
            }
            let s_off = src_frame + src_ch * bps;
            let d_off = dst_frame + j * bps;
            dst[d_off..d_off + bps].copy_from_slice(&src[s_off..s_off + bps]);
        }
    }
    Some(dst)
}

// ============================================================================
// Core Port of `modules/codec/avcodec/audio.c`
// ============================================================================

/// Extracts and zero-pads codec extradata from `fmt_in` (`InitDecoderConfig` in `audio.c`).
pub fn init_decoder_config(fmt_in: &EsFormat, params: &mut AvCodecParameters) {
    if !fmt_in.extra.is_empty() {
        let src = &fmt_in.extra;
        let mut offset = 0usize;
        let mut size = src.len();

        if fmt_in.codec == VLC_CODEC_ALAC {
            const PATTERN: [u8; 8] = [0, 0, 0, 36, b'a', b'l', b'a', b'c'];
            if size >= PATTERN.len() {
                let limit = size - PATTERN.len();
                let mut found = limit;
                for i in 0..limit {
                    if src[i..i + PATTERN.len()] == PATTERN {
                        found = i;
                        break;
                    }
                }
                offset = found;
            }
            size = (fmt_in.extra.len() - offset).min(36);
            if size < 36 {
                size = 0;
            }
        } else if fmt_in.codec == VLC_CODEC_OPUS && size > 21 && &src[2..10] == b"OpusHead" {
            if let Ok(headers) = xiph_split_headers(src) {
                if let Some(first) = headers.first() {
                    let base_ptr = src.as_ptr() as usize;
                    let hdr_ptr = first.as_ptr() as usize;
                    offset = hdr_ptr.saturating_sub(base_ptr);
                    size = first.len();
                }
            }
        }

        if size > 0 && offset + size <= src.len() {
            let mut extradata = Vec::with_capacity(size + AV_INPUT_BUFFER_PADDING_SIZE);
            extradata.extend_from_slice(&src[offset..offset + size]);
            extradata.resize(size + AV_INPUT_BUFFER_PADDING_SIZE, 0);
            params.extradata = extradata;
            params.extradata_size = size;
        } else {
            params.extradata.clear();
            params.extradata_size = 0;
        }
    } else {
        params.extradata.clear();
        params.extradata_size = 0;
    }
}

/// Configures codec context parameters and opens the codec (`OpenAudioCodec` in `audio.c`).
pub fn open_audio_codec(
    fmt_in: &EsFormat,
    ctx: &mut AvCodecContext,
    logs: &mut Vec<LogEntry>,
) -> VlcResult<OpenCodecOutcome> {
    if ctx.params.extradata_size == 0
        && (ctx.codec.id() == AvCodecId::Vorbis
            || (ctx.codec.id() == AvCodecId::Aac && !fmt_in.packetized))
    {
        logs.push(LogEntry {
            level: LogLevel::Warn,
            message: format!("waiting for extra data for codec {}", ctx.codec.name()),
        });
        return Ok(OpenCodecOutcome::WaitingForExtradata);
    }

    ctx.params.sample_rate = fmt_in.audio.rate;
    ctx.params.ch_layout =
        AvChannelLayout::default_for_channels(i32::from(fmt_in.audio.channels));
    ctx.params.block_align = fmt_in.audio.block_align;
    ctx.params.bit_rate = fmt_in.bitrate;
    ctx.params.bits_per_coded_sample = fmt_in.audio.bits_per_sample;

    if ctx.codec.id() == AvCodecId::AdpcmG726
        && ctx.params.bit_rate > 0
        && ctx.params.sample_rate > 0
    {
        ctx.params.bits_per_coded_sample = ctx.params.bit_rate / ctx.params.sample_rate;
    }

    ctx.open()
        .map(|()| OpenCodecOutcome::Opened)
        .map_err(|e| VlcError::Generic(format!("ffmpeg_OpenCodec failed: {e:?}")))
}

impl AvcodecAudioDecoder {
    /// Initializes the audio decoder (`InitAudioDec` in `audio.c`).
    pub fn init(fmt_in: EsFormat, codec: Box<dyn AvAudioCodec>) -> VlcResult<Self> {
        let mut ctx = AvCodecContext::new(codec);
        let mut logs = Vec::new();

        init_decoder_config(&fmt_in, &mut ctx.params);
        open_audio_codec(&fmt_in, &mut ctx, &mut logs)?;

        let mut dec = Self {
            ctx,
            fmt_in,
            fmt_out: EsFormat {
                category: EsCategory::Audio,
                codec: VLC_CODEC_UNKNOWN,
                audio: AudioSampleFormat::default(),
                bitrate: 0,
                packetized: true,
                extra: Vec::new(),
            },
            end_date: Date::default(),
            reject_count: 0,
            b_extract: false,
            discontinuity: false,
            pi_extraction: [0; AOUT_CHAN_MAX],
            previous_channels: 0,
            previous_layout: 0,
            queued_frames: VecDeque::new(),
            logs,
            format_update_ok: true,
        };

        dec.setup_output_format(false);

        if dec.fmt_out.audio.rate == 0 {
            dec.fmt_out.audio.rate = dec.fmt_in.audio.rate;
        }
        if dec.fmt_out.audio.rate > 0 {
            dec.end_date.init(dec.fmt_out.audio.rate, 1);
        }
        dec.fmt_out.audio.chan_mode = dec.fmt_in.audio.chan_mode;

        Ok(dec)
    }

    /// Flushes codec buffers and resets decoder timestamp state (`Flush` in `audio.c`).
    pub fn flush(&mut self) {
        if self.ctx.is_open() {
            self.ctx.flush_buffers();
        }
        self.end_date.set(VLC_TICK_INVALID);

        if matches!(self.ctx.codec.id(), AvCodecId::Mp2 | AvCodecId::Mp3) {
            self.reject_count = 3;
        }
        self.discontinuity = false;
    }

    /// Decodes a single input block or drains if `block` is `None` (`DecodeAudio`).
    pub fn decode_audio(&mut self, mut block: Option<VlcFrame>) -> DecodeStatus {
        if block.is_none() {
            return self.decode_block(None);
        }

        loop {
            let queued_before = self.queued_frames.len();
            let status = self.decode_block(Some(&mut block));
            if status != DecodeStatus::Success || block.is_none() {
                return status;
            }
            if self.queued_frames.len() == queued_before {
                return status;
            }
        }
    }

    /// Decodes/drains one block (`DecodeBlock` in `audio.c`).
    pub fn decode_block(&mut self, mut pp_block: Option<&mut Option<VlcFrame>>) -> DecodeStatus {
        if self.ctx.params.extradata_size == 0
            && !self.fmt_in.extra.is_empty()
            && !self.ctx.is_open()
        {
            init_decoder_config(&self.fmt_in, &mut self.ctx.params);
            if open_audio_codec(&self.fmt_in, &mut self.ctx, &mut self.logs).is_err() {
                if let Some(slot) = pp_block {
                    *slot = None;
                }
                return DecodeStatus::Critical;
            }
        }

        if !self.ctx.is_open() {
            if let Some(slot) = pp_block {
                *slot = None;
            }
            self.discontinuity = true;
            return DecodeStatus::Success;
        }

        let mut pending_pkt: Option<AvPacket> = None;

        match pp_block.as_deref_mut() {
            None => {
                // Drain request
                let _ = self.ctx.send_packet(None);
            }
            Some(None) => {
                self.discontinuity = true;
                return DecodeStatus::Success;
            }
            Some(Some(block)) => {
                if (block.flags & VLC_FRAME_FLAG_CORRUPTED) != 0 {
                    self.flush();
                    if let Some(slot) = pp_block {
                        *slot = None;
                    }
                    self.discontinuity = true;
                    return DecodeStatus::Success;
                }

                if (block.flags & VLC_FRAME_FLAG_DISCONTINUITY) != 0 {
                    self.end_date.set(VLC_TICK_INVALID);
                }

                if block.pts == VLC_TICK_INVALID && self.end_date.get() == VLC_TICK_INVALID {
                    if let Some(slot) = pp_block {
                        *slot = None;
                    }
                    self.discontinuity = true;
                    return DecodeStatus::Success;
                }

                if block.data.is_empty() {
                    if let Some(slot) = pp_block {
                        *slot = None;
                    }
                    self.discontinuity = true;
                    return DecodeStatus::Success;
                }

                if (block.flags & BLOCK_FLAG_PRIVATE_REALLOCATED) == 0 {
                    block.flags |= BLOCK_FLAG_PRIVATE_REALLOCATED;
                }
                pending_pkt = Some(AvPacket::from_padded_frame(block));
            }
        }

        let mut send_failed = false;
        let mut loop_guard = 0usize;

        loop {
            loop_guard += 1;
            if loop_guard > 4096 {
                break;
            }

            if let Some(ref pkt) = pending_pkt {
                match self.ctx.send_packet(Some(pkt)) {
                    Ok(()) => {
                        if pkt.pts > self.end_date.get() {
                            self.end_date.set(pkt.pts);
                        }
                        pending_pkt = None;
                        if let Some(slot) = pp_block.as_deref_mut() {
                            *slot = None;
                        }
                    }
                    Err(AvError::Again) => {
                        // Buffer full; receive frame(s) below then retry sending pkt.
                    }
                    Err(AvError::NoMem) | Err(AvError::Invalid) => {
                        if let Some(slot) = pp_block {
                            *slot = None;
                        }
                        self.discontinuity = true;
                        return DecodeStatus::Critical;
                    }
                    Err(AvError::CodecError(_, msg)) => {
                        self.logs.push(LogEntry {
                            level: LogLevel::Err,
                            message: msg,
                        });
                        send_failed = true;
                        pending_pkt = None;
                        if let Some(slot) = pp_block.as_deref_mut() {
                            *slot = None;
                        }
                    }
                    Err(AvError::Eof) => {
                        send_failed = true;
                        pending_pkt = None;
                        if let Some(slot) = pp_block.as_deref_mut() {
                            *slot = None;
                        }
                    }
                }
            }

            match self.ctx.receive_frame() {
                Ok(frame) => {
                    let channels = frame.ch_layout.nb_channels;
                    let sample_rate = self.ctx.params.sample_rate;

                    if channels <= 0
                        || (channels as usize) > INPUT_CHAN_MAX
                        || sample_rate == 0
                    {
                        self.logs.push(LogEntry {
                            level: LogLevel::Warn,
                            message: format!(
                                "invalid audio properties channels count {channels}, sample rate {sample_rate}"
                            ),
                        });
                        if let Some(slot) = pp_block {
                            *slot = None;
                        }
                        self.discontinuity = true;
                        return DecodeStatus::Success;
                    } else if self.fmt_out.audio.rate != sample_rate {
                        self.end_date.init(sample_rate, 1);
                    }

                    self.setup_output_format(true);
                    if !self.format_update_ok {
                        if let Some(slot) = pp_block {
                            *slot = None;
                        }
                        self.discontinuity = true;
                        return DecodeStatus::Success;
                    }

                    if let Some(mut converted) = self.convert_av_frame(frame) {
                        if self.reject_count > 0 {
                            converted.data.fill(0);
                            self.reject_count -= 1;
                        }
                        let target_len = (converted.nb_samples as usize)
                            .saturating_mul(self.fmt_out.audio.bytes_per_frame as usize);
                        converted.data.truncate(target_len);
                        converted.pts = self.end_date.get();
                        let next_pts = self.end_date.increment(converted.nb_samples);
                        converted.length = next_pts.saturating_sub(converted.pts);

                        if self.discontinuity {
                            self.discontinuity = false;
                            converted.flags |= VLC_FRAME_FLAG_DISCONTINUITY;
                        }
                        self.queued_frames.push_back(converted);
                    }
                }
                Err(AvError::Eof) => {
                    self.ctx.flush_buffers();
                    break;
                }
                Err(_) => {
                    break;
                }
            }
        }

        if send_failed {
            self.discontinuity = true;
        }

        DecodeStatus::Success
    }

    /// Pops the next decoded audio frame from the output queue.
    pub fn pop_queued_frame(&mut self) -> Option<VlcFrame> {
        self.queued_frames.pop_front()
    }

    /// Converts an `AvFrame` (interleaving planar samples and extracting/reordering channels).
    /// Mirrors `ConvertAVFrame` in `audio.c`.
    pub fn convert_av_frame(&self, mut frame: AvFrame) -> Option<VlcFrame> {
        let mut out_frame = if self.ctx.params.sample_fmt.is_planar() {
            let channels = usize::from(self.fmt_out.audio.channels);
            let interleaved = aout_interleave(
                &frame.data,
                frame.nb_samples as usize,
                channels,
                self.fmt_out.audio.format,
            )?;
            let mut f = VlcFrame::new(interleaved);
            f.nb_samples = frame.nb_samples;
            f
        } else {
            let data = if frame.data.is_empty() {
                Vec::new()
            } else {
                std::mem::take(&mut frame.data[0])
            };
            let mut f = VlcFrame::new(data);
            f.nb_samples = frame.nb_samples;
            f
        };

        if self.b_extract {
            let channels = usize::from(self.fmt_out.audio.channels);
            let extracted = aout_channel_extract(
                &out_frame.data,
                channels,
                channels,
                out_frame.nb_samples as usize,
                &self.pi_extraction,
                self.fmt_out.audio.bits_per_sample,
            )?;
            let mut f = VlcFrame::new(extracted);
            f.nb_samples = out_frame.nb_samples;
            out_frame = f;
        }

        Some(out_frame)
    }

    /// Configures `fmt_out` sample format, rate, and channel layout (`SetupOutputFormat` in `audio.c`).
    pub fn setup_output_format(&mut self, trust: bool) {
        self.fmt_out.codec = get_vlc_audio_format(self.ctx.params.sample_fmt);
        self.fmt_out.audio.channel_type = self.fmt_in.audio.channel_type;
        self.fmt_out.audio.format = self.fmt_out.codec;
        self.fmt_out.audio.rate = self.ctx.params.sample_rate;

        let nb_channels = self.ctx.params.ch_layout.nb_channels;
        let layout_mask = self.ctx.params.ch_layout.mask;

        if self.previous_channels == nb_channels && self.previous_layout == layout_mask {
            return;
        }

        if trust {
            self.previous_channels = nb_channels;
            self.previous_layout = layout_mask;
        }

        let channel_count = nb_channels.max(0) as usize;
        let mut channels_src = 0usize;

        if layout_mask != 0 && channel_count > 0 {
            let mut order_src = vec![0u32; channel_count];

            for &(lavc_chan, vlc_chan) in &PI_CHANNELS_MAP {
                if channels_src >= channel_count {
                    break;
                }
                if (layout_mask & lavc_chan) != 0 {
                    order_src[channels_src] = vlc_chan;
                    channels_src += 1;
                }
            }

            if channels_src != channel_count && trust {
                self.logs.push(LogEntry {
                    level: LogLevel::Err,
                    message: "Channel layout not understood".to_string(),
                });
            }

            // Detect special dual mono case
            if channels_src == 2
                && order_src[0] == AOUT_CHAN_CENTER
                && order_src[1] == AOUT_CHAN_CENTER
            {
                self.fmt_out.audio.chan_mode |= AOUT_CHANMODE_DUALMONO;
                order_src[0] = AOUT_CHAN_LEFT;
                order_src[1] = AOUT_CHAN_RIGHT;
            }

            let (needs_extract, layout_dst, channels_dst) = aout_check_channel_extraction(
                &mut self.pi_extraction,
                None,
                &order_src[..channels_src],
            );
            self.b_extract = needs_extract;

            if channels_dst != channels_src && trust {
                self.logs.push(LogEntry {
                    level: LogLevel::Warn,
                    message: format!("{} channels are dropped", channels_src - channels_dst),
                });
            }

            // No reordering for Ambisonic order 1 channels encoded in AAC
            if self.fmt_out.audio.channel_type == AudioChannelType::Ambisonics
                && self.fmt_in.codec == VLC_CODEC_MP4A
                && channels_src == 4
            {
                self.b_extract = false;
            }

            self.fmt_out.audio.physical_channels = layout_dst;
        } else {
            self.logs.push(LogEntry {
                level: LogLevel::Warn,
                message: "no channel layout found".to_string(),
            });
            self.fmt_out.audio.physical_channels = 0;
            self.fmt_out.audio.channels = channel_count.min(u8::MAX as usize) as u8;
        }

        self.fmt_out.audio.prepare();
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    struct TestPcmCodec {
        id: AvCodecId,
        planar: bool,
        pending: VecDeque<AvPacket>,
        flushed: bool,
    }

    impl TestPcmCodec {
        fn new(id: AvCodecId, planar: bool) -> Self {
            Self {
                id,
                planar,
                pending: VecDeque::new(),
                flushed: false,
            }
        }
    }

    impl AvAudioCodec for TestPcmCodec {
        fn id(&self) -> AvCodecId {
            self.id
        }

        fn name(&self) -> &str {
            "test_pcm"
        }

        fn open(&mut self, ctx: &mut AvCodecParameters) -> Result<(), AvError> {
            ctx.sample_fmt = if self.planar {
                AvSampleFormat::S16p
            } else {
                AvSampleFormat::S16
            };
            Ok(())
        }

        fn flush(&mut self) {
            self.pending.clear();
            self.flushed = true;
        }

        fn send_packet(
            &mut self,
            pkt: Option<&AvPacket>,
            _ctx: &mut AvCodecParameters,
        ) -> Result<(), AvError> {
            if let Some(p) = pkt {
                self.pending.push_back(p.clone());
            }
            Ok(())
        }

        fn receive_frame(&mut self, ctx: &mut AvCodecParameters) -> Result<AvFrame, AvError> {
            let Some(pkt) = self.pending.pop_front() else {
                return Err(AvError::Again);
            };
            let payload = pkt.payload();
            let channels = ctx.ch_layout.nb_channels.max(1) as usize;
            if self.planar {
                let bytes_per_plane = payload.len() / channels;
                let mut planes = Vec::with_capacity(channels);
                for ch in 0..channels {
                    let start = ch * bytes_per_plane;
                    planes.push(payload[start..start + bytes_per_plane].to_vec());
                }
                Ok(AvFrame {
                    data: planes,
                    nb_samples: (bytes_per_plane / 2) as u32,
                    sample_rate: ctx.sample_rate,
                    sample_fmt: ctx.sample_fmt,
                    ch_layout: ctx.ch_layout,
                })
            } else {
                let nb_samples = (payload.len() / (2 * channels)) as u32;
                Ok(AvFrame {
                    data: vec![payload.to_vec()],
                    nb_samples,
                    sample_rate: ctx.sample_rate,
                    sample_fmt: ctx.sample_fmt,
                    ch_layout: ctx.ch_layout,
                })
            }
        }
    }

    #[test]
    fn test_get_vlc_audio_format_and_bits_per_sample() {
        assert_eq!(get_vlc_audio_format(AvSampleFormat::U8), VLC_CODEC_U8);
        assert_eq!(get_vlc_audio_format(AvSampleFormat::U8p), VLC_CODEC_U8);
        assert_eq!(get_vlc_audio_format(AvSampleFormat::S16), VLC_CODEC_S16N);
        assert_eq!(get_vlc_audio_format(AvSampleFormat::S16p), VLC_CODEC_S16N);
        assert_eq!(get_vlc_audio_format(AvSampleFormat::S32), VLC_CODEC_S32N);
        assert_eq!(get_vlc_audio_format(AvSampleFormat::Fltp), VLC_CODEC_FL32);
        assert_eq!(get_vlc_audio_format(AvSampleFormat::Dblp), VLC_CODEC_FL64);
        assert_eq!(get_vlc_audio_format_raw(999), VLC_CODEC_S16N);

        assert_eq!(aout_bits_per_sample(VLC_CODEC_U8), 8);
        assert_eq!(aout_bits_per_sample(VLC_CODEC_S16N), 16);
        assert_eq!(aout_bits_per_sample(VLC_CODEC_S24L), 24);
        assert_eq!(aout_bits_per_sample(VLC_CODEC_FL32), 32);
        assert_eq!(aout_bits_per_sample(VLC_CODEC_FL64), 64);
    }

    #[test]
    fn test_init_decoder_config_alac_and_opus() {
        // ALAC atom extraction
        let mut extra_alac = vec![0xAA, 0xBB, 0, 0, 0, 36, b'a', b'l', b'a', b'c'];
        extra_alac.extend_from_slice(&[0x11; 32]);
        let fmt_alac = EsFormat {
            codec: VLC_CODEC_ALAC,
            extra: extra_alac,
            ..Default::default()
        };
        let mut params = AvCodecParameters::default();
        init_decoder_config(&fmt_alac, &mut params);
        assert_eq!(params.extradata_size, 36);
        assert_eq!(
            params.extradata.len(),
            36 + AV_INPUT_BUFFER_PADDING_SIZE
        );
        assert_eq!(&params.extradata[..8], &[0, 0, 0, 36, b'a', b'l', b'a', b'c']);
        assert!(params.extradata[36..].iter().all(|&b| b == 0));

        // Opus Xiph header extraction
        let mut opus_head = b"OpusHead".to_vec();
        opus_head.extend_from_slice(&[0x01, 0x02, 0x38, 0x01, 0x80, 0xBB, 0, 0, 0, 0, 0]);
        let mut xiph = vec![1u8, opus_head.len() as u8];
        xiph.extend_from_slice(&opus_head);
        xiph.extend_from_slice(b"OpusTags....");
        let fmt_opus = EsFormat {
            codec: VLC_CODEC_OPUS,
            extra: xiph,
            ..Default::default()
        };
        let mut opus_params = AvCodecParameters::default();
        init_decoder_config(&fmt_opus, &mut opus_params);
        assert_eq!(opus_params.extradata_size, opus_head.len());
        assert_eq!(&opus_params.extradata[..opus_head.len()], opus_head.as_slice());
    }

    #[test]
    fn test_decode_planar_interleave_and_mp3_reject_silencing() {
        let mut fmt_in = EsFormat::default();
        fmt_in.codec = VLC_CODEC_UNKNOWN;
        fmt_in.audio.rate = 48_000;
        fmt_in.audio.channels = 2;

        let codec = Box::new(TestPcmCodec::new(AvCodecId::Mp3, true));
        let mut dec = AvcodecAudioDecoder::init(fmt_in, codec).expect("init decoder");
        dec.flush();
        assert_eq!(dec.reject_count, 3);

        // Two planar frames: L=[1, 2], R=[3, 4] in i16 LE
        let mut payload = Vec::new();
        payload.extend_from_slice(&1i16.to_le_bytes());
        payload.extend_from_slice(&2i16.to_le_bytes());
        payload.extend_from_slice(&3i16.to_le_bytes());
        payload.extend_from_slice(&4i16.to_le_bytes());

        let mut pkt1 = VlcFrame::new(payload.clone());
        pkt1.pts = VLC_TICK_0 + vlc_tick_from_ms(100);
        assert_eq!(dec.decode_audio(Some(pkt1)), DecodeStatus::Success);
        let out1 = dec.pop_queued_frame().expect("first decoded frame");
        assert_eq!(out1.nb_samples, 2);
        // First MP3 frame after flush is silenced (reject_count 3 -> 2)
        assert!(out1.data.iter().all(|&b| b == 0));
        assert_eq!(dec.reject_count, 2);

        // After clearing reject_count, interleaved output matches [L0, R0, L1, R1]
        dec.reject_count = 0;
        let mut pkt2 = VlcFrame::new(payload);
        pkt2.pts = out1.pts + out1.length;
        assert_eq!(dec.decode_audio(Some(pkt2)), DecodeStatus::Success);
        let out2 = dec.pop_queued_frame().expect("second decoded frame");
        let expected: Vec<u8> = [1i16, 3, 2, 4]
            .into_iter()
            .flat_map(i16::to_le_bytes)
            .collect();
        assert_eq!(out2.data, expected);
    }

    #[test]
    fn test_channel_extraction_reorders_51_to_wg4() {
        // AV 5.1 layout: FL, FR, FC, LFE, BL, BR
        // WG4 order:     FL, FR, BL, BR, FC, LFE -> indices [0, 1, 4, 5, 2, 3]
        let order_src = [
            AOUT_CHAN_LEFT,
            AOUT_CHAN_RIGHT,
            AOUT_CHAN_CENTER,
            AOUT_CHAN_LFE,
            AOUT_CHAN_REARLEFT,
            AOUT_CHAN_REARRIGHT,
        ];
        let mut sel = [0usize; AOUT_CHAN_MAX];
        let (extract, layout, count) = aout_check_channel_extraction(&mut sel, None, &order_src);
        assert!(extract);
        assert_eq!(count, 6);
        assert_eq!(&sel[..6], &[0, 1, 4, 5, 2, 3]);
        assert_eq!(layout.count_ones(), 6);
    }

    #[test]
    fn test_date_bresenham_precision_44100() {
        let mut d = Date::default();
        d.init(44_100, 1);
        d.set(VLC_TICK_0);
        // 44100 samples at 44100 Hz must advance by exactly 1 second (CLOCK_FREQ)
        for _ in 0..100 {
            d.increment(441);
        }
        assert_eq!(d.get(), VLC_TICK_0 + CLOCK_FREQ);
    }
}
