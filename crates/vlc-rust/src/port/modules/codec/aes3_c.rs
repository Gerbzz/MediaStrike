//! Pure-Rust port of `videolan/vlc` `modules/codec/aes3.c` (AES3/SMPTE 302M audio decoder & packetizer).
//!
//! Upstream source: `modules/codec/aes3.c`
//! Copyright (C) 2008 VLC authors and VideoLAN (Laurent Aimar <fenrir@videolan.org>).
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GPL-2.0-or-later, preserving upstream VLC provenance.

use std::fmt;

use crate::prelude::*;

/// Module descriptor metadata mirroring `vlc_module_begin ()` in `modules/codec/aes3.c`.
pub const MODULE_NAME: &str = "aes3";
pub const DECODER_DESCRIPTION: &str = "AES3/SMPTE 302M audio decoder";
pub const DECODER_CAPABILITY: &str = "audio decoder";
pub const PACKETIZER_DESCRIPTION: &str = "AES3/SMPTE 302M audio packetizer";
pub const PACKETIZER_CAPABILITY: &str = "audio packetizer";
pub const CAPABILITY_SCORE: u32 = 100;

/// Length in bytes of the SMPTE 302M / AES3 packet header (`AES3_HEADER_LEN`).
pub const AES3_HEADER_LEN: usize = 4;

/// Fixed AES3 / SMPTE 302M output sample rate (48 kHz).
pub const AES3_SAMPLE_RATE: u32 = 48_000;

/// FourCC for SMPTE 302M AES3 audio (`VLC_CODEC_302M`).
pub const VLC_CODEC_302M: VlcFourcc = VlcFourcc::from_bytes(*b"302m");
/// FourCC for signed 16-bit little-endian PCM (`VLC_CODEC_S16L`).
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
/// FourCC for signed 16-bit big-endian PCM (`VLC_CODEC_S16B`).
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
/// FourCC for signed 32-bit little-endian PCM (`VLC_CODEC_S32L`).
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
/// FourCC for signed 32-bit big-endian PCM (`VLC_CODEC_S32B`).
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");

/// Native-endian signed 16-bit PCM (`VLC_CODEC_S16N`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;
/// Native-endian signed 16-bit PCM (`VLC_CODEC_S16N`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;

/// Native-endian signed 32-bit PCM (`VLC_CODEC_S32N`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32B;
/// Native-endian signed 32-bit PCM (`VLC_CODEC_S32N`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32L;

/// Frame flag indicating a stream discontinuity (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
/// Frame flag indicating corrupted data (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Audio channel bitmask type (`vlc_channel_mask`).
pub type VlcChannelMask = u64;

pub const AOUT_CHAN_FRONT_CENTER: VlcChannelMask = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: VlcChannelMask = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: VlcChannelMask = 1 << 2;
pub const AOUT_CHAN_REARLEFT: VlcChannelMask = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: VlcChannelMask = 1 << 6;
pub const AOUT_CHAN_SIDE_LEFT: VlcChannelMask = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: VlcChannelMask = 1 << 9;
pub const AOUT_CHAN_FRONT_LFE_LEFT: VlcChannelMask = 1 << 12;

pub const AOUT_CHAN_LEFT: VlcChannelMask = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: VlcChannelMask = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: VlcChannelMask = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: VlcChannelMask = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: VlcChannelMask = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: VlcChannelMask = AOUT_CHAN_FRONT_LFE_LEFT;

pub const AOUT_CHANS_FRONT: VlcChannelMask = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: VlcChannelMask = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: VlcChannelMask = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;

pub const AOUT_CHANS_2_0: VlcChannelMask = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_3_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_3_1: VlcChannelMask = AOUT_CHANS_3_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_4_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_5_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: VlcChannelMask = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: VlcChannelMask = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;

/// Physical channel layouts indexed by `(channels / 2) - 1` (`pi_original_channels`).
pub const PI_ORIGINAL_CHANNELS: [VlcChannelMask; 4] = [
    AOUT_CHANS_2_0,
    AOUT_CHANS_3_1,
    AOUT_CHANS_5_1,
    AOUT_CHANS_7_1,
];

/// Bit-reversal lookup table (`reverse[256]`) from `modules/codec/aes3.c`.
#[rustfmt::skip]
pub const REVERSE: [u8; 256] = [
    0x00, 0x80, 0x40, 0xc0, 0x20, 0xa0, 0x60, 0xe0, 0x10, 0x90, 0x50, 0xd0,
    0x30, 0xb0, 0x70, 0xf0, 0x08, 0x88, 0x48, 0xc8, 0x28, 0xa8, 0x68, 0xe8,
    0x18, 0x98, 0x58, 0xd8, 0x38, 0xb8, 0x78, 0xf8, 0x04, 0x84, 0x44, 0xc4,
    0x24, 0xa4, 0x64, 0xe4, 0x14, 0x94, 0x54, 0xd4, 0x34, 0xb4, 0x74, 0xf4,
    0x0c, 0x8c, 0x4c, 0xcc, 0x2c, 0xac, 0x6c, 0xec, 0x1c, 0x9c, 0x5c, 0xdc,
    0x3c, 0xbc, 0x7c, 0xfc, 0x02, 0x82, 0x42, 0xc2, 0x22, 0xa2, 0x62, 0xe2,
    0x12, 0x92, 0x52, 0xd2, 0x32, 0xb2, 0x72, 0xf2, 0x0a, 0x8a, 0x4a, 0xca,
    0x2a, 0xaa, 0x6a, 0xea, 0x1a, 0x9a, 0x5a, 0xda, 0x3a, 0xba, 0x7a, 0xfa,
    0x06, 0x86, 0x46, 0xc6, 0x26, 0xa6, 0x66, 0xe6, 0x16, 0x96, 0x56, 0xd6,
    0x36, 0xb6, 0x76, 0xf6, 0x0e, 0x8e, 0x4e, 0xce, 0x2e, 0xae, 0x6e, 0xee,
    0x1e, 0x9e, 0x5e, 0xde, 0x3e, 0xbe, 0x7e, 0xfe, 0x01, 0x81, 0x41, 0xc1,
    0x21, 0xa1, 0x61, 0xe1, 0x11, 0x91, 0x51, 0xd1, 0x31, 0xb1, 0x71, 0xf1,
    0x09, 0x89, 0x49, 0xc9, 0x29, 0xa9, 0x69, 0xe9, 0x19, 0x99, 0x59, 0xd9,
    0x39, 0xb9, 0x79, 0xf9, 0x05, 0x85, 0x45, 0xc5, 0x25, 0xa5, 0x65, 0xe5,
    0x15, 0x95, 0x55, 0xd5, 0x35, 0xb5, 0x75, 0xf5, 0x0d, 0x8d, 0x4d, 0xcd,
    0x2d, 0xad, 0x6d, 0xed, 0x1d, 0x9d, 0x5d, 0xdd, 0x3d, 0xbd, 0x7d, 0xfd,
    0x03, 0x83, 0x43, 0xc3, 0x23, 0xa3, 0x63, 0xe3, 0x13, 0x93, 0x53, 0xd3,
    0x33, 0xb3, 0x73, 0xf3, 0x0b, 0x8b, 0x4b, 0xcb, 0x2b, 0xab, 0x6b, 0xeb,
    0x1b, 0x9b, 0x5b, 0xdb, 0x3b, 0xbb, 0x7b, 0xfb, 0x07, 0x87, 0x47, 0xc7,
    0x27, 0xa7, 0x67, 0xe7, 0x17, 0x97, 0x57, 0xd7, 0x37, 0xb7, 0x77, 0xf7,
    0x0f, 0x8f, 0x4f, 0xcf, 0x2f, 0xaf, 0x6f, 0xef, 0x1f, 0x9f, 0x5f, 0xdf,
    0x3f, 0xbf, 0x7f, 0xff,
];

/// Error-free timestamp accumulator mirroring VLC's `date_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateState {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl DateState {
    /// Initializes a `DateState` (`date_Init`).
    pub const fn new(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        }
    }

    /// Sets the exact timestamp and resets the Bresenham remainder (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the timestamp by `count` samples without rounding drift (`date_Increment`).
    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let dividend = (count as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128);
        let div = self.divider_num as i128;
        let quot = (dividend / div) as i64;
        let rem = (dividend % div) as u64;

        self.date = self.date.saturating_add(quot);
        let mut rem_sum = (self.remainder as u64) + rem;

        if rem_sum >= self.divider_num as u64 {
            self.date = self.date.saturating_add(1);
            rem_sum -= self.divider_num as u64;
        }
        self.remainder = rem_sum as u32;

        self.date
    }
}

/// Errors produced by AES3/SMPTE 302M parsing and decoder initialization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aes3Error {
    /// Input codec is not `VLC_CODEC_302M`.
    UnsupportedCodec(VlcFourcc),
    /// Frame buffer length is not greater than `AES3_HEADER_LEN`.
    FrameTooShort(usize),
    /// Header length mismatch or unsupported bits-per-sample (> 24).
    InvalidHeader {
        declared_size: usize,
        actual_payload_size: usize,
        bits_per_sample: u8,
    },
}

impl fmt::Display for Aes3Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedCodec(codec) => write!(f, "unsupported AES3 input codec: {codec:?}"),
            Self::FrameTooShort(len) => write!(f, "frame is too short ({len} bytes)"),
            Self::InvalidHeader {
                declared_size,
                actual_payload_size,
                bits_per_sample,
            } => write!(
                f,
                "frame has invalid header (declared_size={declared_size}, payload={actual_payload_size}, bits={bits_per_sample})"
            ),
        }
    }
}

impl std::error::Error for Aes3Error {}

impl From<Aes3Error> for VlcError {
    fn from(err: Aes3Error) -> Self {
        match err {
            Aes3Error::UnsupportedCodec(_) => Self::Unsupported(err.to_string()),
            Aes3Error::FrameTooShort(_) | Aes3Error::InvalidHeader { .. } => {
                Self::InvalidArg(err.to_string())
            }
        }
    }
}

/// Decoded 4-byte SMPTE 302M / AES3 packet header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aes3Header {
    /// Payload size in bytes (`16` bits).
    pub size: u16,
    /// Number of audio channels (`2, 4, 6, 8`).
    pub channels: u8,
    /// SMPTE 302M channel identifier (`8` bits).
    pub channel_id: u8,
    /// Bits per sample (`16, 20, 24`, or `28` if invalid).
    pub bits_per_sample: u8,
    /// Header alignment bits (`4` bits).
    pub alignments: u8,
}

impl Aes3Header {
    /// Parses the 4-byte big-endian AES3 header and validates payload length and bit depth.
    pub fn parse(packet: &[u8]) -> Result<Self, Aes3Error> {
        if packet.len() <= AES3_HEADER_LEN {
            return Err(Aes3Error::FrameTooShort(packet.len()));
        }

        let h = u32::from_be_bytes([packet[0], packet[1], packet[2], packet[3]]);
        let size = ((h >> 16) & 0xffff) as u16;
        let channels = 2 + 2 * (((h >> 14) & 0x03) as u8);
        let channel_id = ((h >> 6) & 0xff) as u8;
        let bits_per_sample = 16 + 4 * (((h >> 4) & 0x03) as u8);
        let alignments = (h & 0x0f) as u8;

        let actual_payload = packet.len() - AES3_HEADER_LEN;
        if usize::from(size) != actual_payload || bits_per_sample > 24 {
            return Err(Aes3Error::InvalidHeader {
                declared_size: usize::from(size),
                actual_payload_size: actual_payload,
                bits_per_sample,
            });
        }

        Ok(Self {
            size,
            channels,
            channel_id,
            bits_per_sample,
            alignments,
        })
    }

    /// Computes the number of audio sample frames contained in the payload.
    pub const fn frame_length(&self) -> usize {
        let bytes_per_sample_frame =
            ((4 + self.bits_per_sample as usize) * (self.channels as usize)) / 8;
        if bytes_per_sample_frame == 0 {
            0
        } else {
            (self.size as usize) / bytes_per_sample_frame
        }
    }

    /// Returns the physical channel mask corresponding to `self.channels`.
    pub const fn physical_channels(&self) -> VlcChannelMask {
        let idx = (self.channels as usize) / 2;
        if idx >= 1 && idx <= PI_ORIGINAL_CHANNELS.len() {
            PI_ORIGINAL_CHANNELS[idx - 1]
        } else {
            0
        }
    }
}

/// Output audio format state updated during AES3 `Open` and `Parse`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aes3AudioFormat {
    pub codec: VlcFourcc,
    pub rate: u32,
    pub channels: u8,
    pub physical_channels: VlcChannelMask,
    pub bits_per_sample: u8,
}

/// Parsed AES3 packet metadata returned by `Aes3Decoder::parse`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aes3ParsedInfo {
    pub header: Aes3Header,
    pub frame_length: usize,
    pub bits_per_sample: u8,
}

/// AES3 / SMPTE 302M decoder and packetizer (`decoder_t` + `decoder_sys_t`).
#[derive(Debug, Clone)]
pub struct Aes3Decoder {
    packetizer: bool,
    end_date: DateState,
    fmt_out: Aes3AudioFormat,
}

impl Aes3Decoder {
    /// Opens an AES3 decoder (`OpenDecoder` -> `Open(p_dec, false)`).
    pub fn open_decoder(in_codec: VlcFourcc) -> VlcResult<Self> {
        Self::open(in_codec, false)
    }

    /// Opens an AES3 packetizer (`OpenPacketizer` -> `Open(p_dec, true)`).
    pub fn open_packetizer(in_codec: VlcFourcc) -> VlcResult<Self> {
        Self::open(in_codec, true)
    }

    /// Initializes the AES3 decoder or packetizer (`Open`).
    pub fn open(in_codec: VlcFourcc, packetizer: bool) -> VlcResult<Self> {
        if in_codec != VLC_CODEC_302M {
            return Err(Aes3Error::UnsupportedCodec(in_codec).into());
        }

        let (codec, bits_per_sample) = if packetizer {
            (VLC_CODEC_302M, 0)
        } else {
            (VLC_CODEC_S16N, 16)
        };

        Ok(Self {
            packetizer,
            end_date: DateState::new(AES3_SAMPLE_RATE, 1),
            fmt_out: Aes3AudioFormat {
                codec,
                rate: AES3_SAMPLE_RATE,
                channels: 0,
                physical_channels: 0,
                bits_per_sample,
            },
        })
    }

    /// Resets the internal timestamp state (`Flush`).
    pub fn flush(&mut self) {
        self.end_date.set(VLC_TICK_INVALID);
    }

    /// Returns the current output audio format (`fmt_out.audio`).
    pub const fn fmt_out(&self) -> &Aes3AudioFormat {
        &self.fmt_out
    }

    /// Returns the current `end_date` timestamp (`date_Get(&p_sys->end_date)`).
    pub const fn end_date(&self) -> VlcTick {
        self.end_date.get()
    }

    /// Returns `true` if initialized in packetizer mode.
    pub const fn is_packetizer(&self) -> bool {
        self.packetizer
    }

    /// Validates flags, updates timestamps, parses the AES3 header, and updates `fmt_out` (`Parse`).
    ///
    /// Returns `Ok(None)` when the frame should be dropped silently (e.g. corrupted flag or waiting
    /// for an initial valid PTS), `Err(...)` when the header/size is malformed, or `Ok(Some(...))`
    /// when valid.
    pub fn parse(&mut self, block: &VlcFrame) -> Result<Option<Aes3ParsedInfo>, Aes3Error> {
        if (block.flags & (BLOCK_FLAG_CORRUPTED | BLOCK_FLAG_DISCONTINUITY)) != 0 {
            self.flush();
            if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                return Ok(None);
            }
        }

        if block.pts != VLC_TICK_INVALID && block.pts != self.end_date.get() {
            self.end_date.set(block.pts);
        }

        if self.end_date.get() == VLC_TICK_INVALID {
            return Ok(None);
        }

        let header = Aes3Header::parse(&block.data)?;

        if self.packetizer {
            self.fmt_out.bits_per_sample = header.bits_per_sample;
        } else {
            self.fmt_out.codec = if header.bits_per_sample == 16 {
                VLC_CODEC_S16N
            } else {
                VLC_CODEC_S32N
            };
            self.fmt_out.bits_per_sample = if header.bits_per_sample == 16 { 16 } else { 32 };
        }

        self.fmt_out.channels = header.channels;
        self.fmt_out.physical_channels = header.physical_channels();

        let frame_length = header.frame_length();
        Ok(Some(Aes3ParsedInfo {
            header,
            frame_length,
            bits_per_sample: header.bits_per_sample,
        }))
    }

    /// Decodes a complete AES3/SMPTE 302M frame into native-endian PCM (`Decode`).
    ///
    /// Mirrors VLC's `Decode` semantics: frames dropped due to waiting for PTS, corruption,
    /// short length, or invalid headers yield `Ok(None)` without failing the stream.
    pub fn decode(&mut self, block: &VlcFrame) -> VlcResult<Option<VlcFrame>> {
        let info = match self.parse(block) {
            Ok(Some(info)) => info,
            Ok(None) | Err(_) => return Ok(None),
        };

        let pts = self.end_date.get();
        let length = self.end_date.increment(info.frame_length as u32) - pts;

        let payload = &block.data[AES3_HEADER_LEN..];
        let pcm = decode_aes3_payload(payload, info.bits_per_sample);

        let mut out = VlcFrame::new(pcm);
        out.pts = pts;
        out.length = length;
        out.nb_samples = info.frame_length as u32;
        Ok(Some(out))
    }

    /// Packetizes a complete AES3/SMPTE 302M frame (`Packetize`).
    ///
    /// Passing `None` performs no drain and returns `None`.
    pub fn packetize(&mut self, block: Option<VlcFrame>) -> Option<VlcFrame> {
        let mut block = block?;
        let info = match self.parse(&block) {
            Ok(Some(info)) => info,
            Ok(None) | Err(_) => return None,
        };

        let pts = self.end_date.get();
        block.pts = pts;
        block.dts = pts;
        block.length = self.end_date.increment(info.frame_length as u32) - pts;
        block.nb_samples = info.frame_length as u32;
        Some(block)
    }
}

/// Decodes raw AES3 payload bytes (after the 4-byte header) into native-endian PCM bytes.
pub fn decode_aes3_payload(payload: &[u8], bits_per_sample: u8) -> Vec<u8> {
    match bits_per_sample {
        24 => decode_aes3_24bit(payload),
        20 => decode_aes3_20bit(payload),
        16 => decode_aes3_16bit(payload),
        _ => Vec::new(),
    }
}

/// Decodes 24-bit AES3 payload chunks (7 input bytes -> 2 native-endian `u32` samples).
pub fn decode_aes3_24bit(payload: &[u8]) -> Vec<u8> {
    let pairs = payload.len() / 7;
    let mut out = Vec::with_capacity(pairs * 8);
    for b in payload.chunks_exact(7) {
        let s0 = ((REVERSE[b[0] as usize] as u32) << 8)
            | ((REVERSE[b[1] as usize] as u32) << 16)
            | ((REVERSE[b[2] as usize] as u32) << 24);
        let s1 = (((REVERSE[b[3] as usize] as u32) << 4)
            | ((REVERSE[b[4] as usize] as u32) << 12)
            | ((REVERSE[b[5] as usize] as u32) << 20)
            | ((REVERSE[b[6] as usize] as u32) << 28))
            & 0xFFFF_FF00;
        out.extend_from_slice(&s0.to_ne_bytes());
        out.extend_from_slice(&s1.to_ne_bytes());
    }
    out
}

/// Decodes 20-bit AES3 payload chunks (6 input bytes -> 2 native-endian `u32` samples).
pub fn decode_aes3_20bit(payload: &[u8]) -> Vec<u8> {
    let pairs = payload.len() / 6;
    let mut out = Vec::with_capacity(pairs * 8);
    for b in payload.chunks_exact(6) {
        let s0 = ((REVERSE[b[0] as usize] as u32) << 12)
            | ((REVERSE[b[1] as usize] as u32) << 20)
            | ((REVERSE[b[2] as usize] as u32) << 28);
        let s1 = ((REVERSE[b[3] as usize] as u32) << 12)
            | ((REVERSE[b[4] as usize] as u32) << 20)
            | ((REVERSE[b[5] as usize] as u32) << 28);
        out.extend_from_slice(&s0.to_ne_bytes());
        out.extend_from_slice(&s1.to_ne_bytes());
    }
    out
}

/// Decodes 16-bit AES3 payload chunks (5 input bytes -> 2 native-endian `u16` samples).
pub fn decode_aes3_16bit(payload: &[u8]) -> Vec<u8> {
    let pairs = payload.len() / 5;
    let mut out = Vec::with_capacity(pairs * 4);
    for b in payload.chunks_exact(5) {
        let s0 = (REVERSE[b[0] as usize] as u16) | ((REVERSE[b[1] as usize] as u16) << 8);
        let s1 = ((REVERSE[b[2] as usize] as u16) >> 4)
            | ((REVERSE[b[3] as usize] as u16) << 4)
            | ((REVERSE[b[4] as usize] as u16) << 12);
        out.extend_from_slice(&s0.to_ne_bytes());
        out.extend_from_slice(&s1.to_ne_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_header(size: u16, ch_bits: u8, channel_id: u8, bits_code: u8, align: u8) -> [u8; 4] {
        let h: u32 = ((size as u32) << 16)
            | (((ch_bits as u32) & 0x03) << 14)
            | (((channel_id as u32) & 0xff) << 6)
            | (((bits_code as u32) & 0x03) << 4)
            | ((align as u32) & 0x0f);
        h.to_be_bytes()
    }

    #[test]
    fn reverse_table_matches_bit_reversal_and_constants() {
        for (i, &val) in REVERSE.iter().enumerate() {
            assert_eq!(val, (i as u8).reverse_bits());
        }
        assert_eq!(
            PI_ORIGINAL_CHANNELS,
            [AOUT_CHANS_2_0, AOUT_CHANS_3_1, AOUT_CHANS_5_1, AOUT_CHANS_7_1]
        );
        assert_eq!(AES3_HEADER_LEN, 4);
        assert_eq!(AES3_SAMPLE_RATE, 48_000);
    }

    #[test]
    fn open_rejects_non_302m_and_initializes_modes() {
        let err = Aes3Decoder::open_decoder(VLC_CODEC_S16N).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        let dec = Aes3Decoder::open_decoder(VLC_CODEC_302M).unwrap();
        assert!(!dec.is_packetizer());
        assert_eq!(dec.fmt_out().codec, VLC_CODEC_S16N);
        assert_eq!(dec.fmt_out().rate, 48_000);
        assert_eq!(dec.fmt_out().bits_per_sample, 16);
        assert_eq!(dec.end_date(), VLC_TICK_INVALID);

        let pkt = Aes3Decoder::open_packetizer(VLC_CODEC_302M).unwrap();
        assert!(pkt.is_packetizer());
        assert_eq!(pkt.fmt_out().codec, VLC_CODEC_302M);
        assert_eq!(pkt.fmt_out().rate, 48_000);
    }

    #[test]
    fn decode_16_20_24_bit_samples_and_timestamps() {
        // 16-bit stereo: 5 bytes -> 2 samples (s0 = 0x1234, s1 = 0xABCD)
        let b0 = 0x34u8.reverse_bits();
        let b1 = 0x12u8.reverse_bits();
        let b2 = 0xD0u8.reverse_bits(); // reverse(b2) >> 4 == 0x0D
        let b3 = 0xBCu8.reverse_bits();
        let b4 = 0x0Au8.reverse_bits(); // reverse(b4) << 12 == 0xA000
        let mut raw16 = Vec::from(build_header(5, 0, 0, 0, 0));
        raw16.extend_from_slice(&[b0, b1, b2, b3, b4]);

        let mut frame16 = VlcFrame::new(raw16);
        frame16.pts = VLC_TICK_0 + 1_000;

        let mut dec = Aes3Decoder::open_decoder(VLC_CODEC_302M).unwrap();
        let out16 = dec.decode(&frame16).unwrap().expect("decoded 16-bit frame");
        assert_eq!(dec.fmt_out().codec, VLC_CODEC_S16N);
        assert_eq!(dec.fmt_out().channels, 2);
        assert_eq!(dec.fmt_out().physical_channels, AOUT_CHANS_2_0);
        assert_eq!(out16.pts, VLC_TICK_0 + 1_000);
        assert_eq!(out16.nb_samples, 1);
        assert_eq!(out16.length, 20); // floor(1_000_000 / 48_000) = 20 us
        assert_eq!(
            out16.data,
            [0x1234u16.to_ne_bytes(), 0xABCDu16.to_ne_bytes()].concat()
        );

        // 20-bit 4-channel: 12 bytes -> 2 stereo pairs = 1 sample frame
        let mut raw20 = Vec::from(build_header(12, 1, 0, 1, 0));
        raw20.extend_from_slice(&[
            0x11u8.reverse_bits(),
            0x22u8.reverse_bits(),
            0x03u8.reverse_bits(),
            0x44u8.reverse_bits(),
            0x55u8.reverse_bits(),
            0x06u8.reverse_bits(),
            0x77u8.reverse_bits(),
            0x88u8.reverse_bits(),
            0x09u8.reverse_bits(),
            0xAAu8.reverse_bits(),
            0xBBu8.reverse_bits(),
            0x0Cu8.reverse_bits(),
        ]);
        let mut frame20 = VlcFrame::new(raw20);
        frame20.pts = VLC_TICK_0 + 2_000;
        let out20 = dec.decode(&frame20).unwrap().expect("decoded 20-bit frame");
        assert_eq!(dec.fmt_out().codec, VLC_CODEC_S32N);
        assert_eq!(dec.fmt_out().bits_per_sample, 32);
        assert_eq!(dec.fmt_out().channels, 4);
        assert_eq!(dec.fmt_out().physical_channels, AOUT_CHANS_3_1);
        assert_eq!(out20.nb_samples, 1);
        assert_eq!(
            &out20.data[..8],
            &[0x3221_1000u32.to_ne_bytes(), 0x6554_4000u32.to_ne_bytes()].concat()
        );

        // 24-bit stereo: 7 bytes -> 2 samples
        let mut raw24 = Vec::from(build_header(7, 0, 0, 2, 0));
        raw24.extend_from_slice(&[
            0x12u8.reverse_bits(),
            0x34u8.reverse_bits(),
            0x56u8.reverse_bits(),
            0x70u8.reverse_bits(),
            0x89u8.reverse_bits(),
            0xABu8.reverse_bits(),
            0xCDu8.reverse_bits(),
        ]);
        let mut frame24 = VlcFrame::new(raw24);
        frame24.pts = VLC_TICK_0 + 3_000;
        let out24 = dec.decode(&frame24).unwrap().expect("decoded 24-bit frame");
        assert_eq!(
            out24.data,
            [0x5634_1200u32.to_ne_bytes(), 0xDAB8_9700u32.to_ne_bytes()].concat()
        );
    }

    #[test]
    fn packetize_and_error_handling() {
        let mut pkt = Aes3Decoder::open_packetizer(VLC_CODEC_302M).unwrap();

        // Drain (None) returns None.
        assert!(pkt.packetize(None).is_none());

        // Without initial PTS, frame is dropped while waiting for PTS.
        let mut no_pts = Vec::from(build_header(5, 0, 0, 0, 0));
        no_pts.extend_from_slice(&[0; 5]);
        assert!(pkt.packetize(Some(VlcFrame::new(no_pts))).is_none());

        // Valid 24-bit 5.1 frame (6 channels -> 21 bytes per sample frame, 2 frames = 42 bytes).
        let mut valid = Vec::from(build_header(42, 2, 7, 2, 0));
        valid.extend_from_slice(&[0xAA; 42]);
        let mut f = VlcFrame::new(valid);
        f.pts = VLC_TICK_0 + 5_000;
        let out = pkt.packetize(Some(f)).expect("packetized frame");
        assert_eq!(out.pts, VLC_TICK_0 + 5_000);
        assert_eq!(out.dts, VLC_TICK_0 + 5_000);
        assert_eq!(out.nb_samples, 2);
        assert_eq!(out.length, 41); // 2 * 1_000_000 / 48_000 = 41 rem 32_000
        assert_eq!(pkt.fmt_out().codec, VLC_CODEC_302M);
        assert_eq!(pkt.fmt_out().bits_per_sample, 24);
        assert_eq!(pkt.fmt_out().channels, 6);
        assert_eq!(pkt.fmt_out().physical_channels, AOUT_CHANS_5_1);

        // Corrupted frame flushes end_date and drops output.
        let mut corrupted = Vec::from(build_header(5, 0, 0, 0, 0));
        corrupted.extend_from_slice(&[0; 5]);
        let mut fc = VlcFrame::new(corrupted);
        fc.pts = VLC_TICK_0 + 10_000;
        fc.flags = BLOCK_FLAG_CORRUPTED;
        assert!(pkt.packetize(Some(fc)).is_none());
        assert_eq!(pkt.end_date(), VLC_TICK_INVALID);

        // Invalid bits_per_sample (bits_code = 3 -> 28 > 24) fails header validation.
        let mut bad_bits = Vec::from(build_header(5, 0, 0, 3, 0));
        bad_bits.extend_from_slice(&[0; 5]);
        assert!(matches!(
            Aes3Header::parse(&bad_bits),
            Err(Aes3Error::InvalidHeader {
                bits_per_sample: 28,
                ..
            })
        ));
    }
}
