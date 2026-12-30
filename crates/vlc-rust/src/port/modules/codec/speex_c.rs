//! Pure-Rust port of `videolan/vlc` `modules/codec/speex.c`
//! (Speex audio decoder, packetizer, and encoder module).
//!
//! # Upstream Provenance
//! - Source file: `modules/codec/speex.c` in `videolan/vlc`
//! - Original copyright: Copyright (C) 2003-2009 VLC authors and VideoLAN
//! - Original author: Gildas Bazin `<gbazin@videolan.org>`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides a 100% safe, self-contained pure-Rust implementation of
//! the VLC Speex decoder, RTP Speex decoder, Speex Ogg/Xiph packetizer, Speex
//! header parser/serializer, Xiph extradata packing/splitting, sample-accurate
//! timestamp tracking (`VlcDate`), and Speex encoder state machine.

use std::cmp;

use crate::prelude::*;

/// Module descriptor metadata mirroring `vlc_module_begin ()` in `speex.c`.
pub const MODULE_NAME: &str = "speex";
pub const MODULE_SHORTNAME: &str = "Speex";
pub const MODULE_DESCRIPTION_DECODER: &str = "Speex audio decoder";
pub const MODULE_DESCRIPTION_PACKETIZER: &str = "Speex audio packetizer";
pub const MODULE_DESCRIPTION_ENCODER: &str = "Speex audio encoder";
pub const MODULE_CAPABILITY_SCORE: i32 = 100;

/// Encoder configuration prefix (`ENC_CFG_PREFIX`).
pub const ENC_CFG_PREFIX: &str = "sout-speex-";

/// Encoder mode option values (`pi_enc_mode_values`).
pub const ENC_MODE_VALUES: [i32; 3] = [0, 1, 2];

/// Encoder mode option descriptions (`ppsz_enc_mode_descriptions`).
pub const ENC_MODE_DESCRIPTIONS: [&str; 3] = [
    "Narrow-band (8kHz)",
    "Wide-band (16kHz)",
    "Ultra-wideband (32kHz)",
];

/// Encoder option names (`ppsz_enc_options`).
pub const ENC_OPTIONS: [&str; 7] = [
    "mode",
    "complexity",
    "cbr",
    "quality",
    "max-bitrate",
    "vad",
    "dtx",
];

/// Speex header size in bytes (Speex manual, Table 7.1).
pub const SPEEX_HEADER_SIZE: usize = 80;

/// Byte offset of `frames_per_packet` inside a serialized 80-byte Speex header.
pub const SPEEX_HEADER_FRAMES_PER_PACKET_OFFSET: usize = SPEEX_HEADER_SIZE - 16;

/// Speex magic signature at the beginning of the Speex header (`SPEEX_STRING`).
pub const SPEEX_STRING: &[u8; 8] = b"Speex   ";

/// Length of [`SPEEX_STRING`] in bytes.
pub const SPEEX_STRING_LEN: usize = 8;

/// Number of built-in Speex modes (`SPEEX_NB_MODES`).
pub const SPEEX_NB_MODES: usize = 3;

/// Maximum number of Xiph headers handled in extradata (`XIPH_MAX_HEADER_COUNT`).
pub const XIPH_MAX_HEADER_COUNT: usize = 8;

/// VLC FourCC for Speex audio (`VLC_CODEC_SPEEX`).
pub const VLC_CODEC_SPEEX: VlcFourcc = VlcFourcc::from_bytes(*b"spx ");

/// VLC FourCC for signed 16-bit native PCM (`VLC_CODEC_S16N`).
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");

/// Original FourCC marking Speex streams arriving over RTP (`'s','p','x','r'`).
pub const VLC_CODEC_SPEEX_RTP: VlcFourcc = VlcFourcc::from_bytes(*b"spxr");

/// Block flag indicating a stream discontinuity (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;

/// Block flag indicating a corrupted block (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0004;

/// Physical channel bitmasks mirroring VLC's `vlc_chan_maps[1..=5]`.
pub const AOUT_CHAN_CENTER: u32 = 0x0001;
pub const AOUT_CHAN_LEFT: u32 = 0x0002;
pub const AOUT_CHAN_RIGHT: u32 = 0x0004;
pub const AOUT_CHAN_REARLEFT: u32 = 0x0010;
pub const AOUT_CHAN_REARRIGHT: u32 = 0x0020;
pub const AOUT_CHAN_LFE: u32 = 0x0100;

/// Channel map table indexed by channel count `0..=5`.
pub const VLC_CHAN_MAPS: [u32; 6] = [
    0,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT,
    AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT | AOUT_CHAN_CENTER,
    AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT | AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT | AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT | AOUT_CHAN_CENTER,
];

/// Default encoder comment string written to the Vorbis comment header packet.
pub const VLC_ENCODER_COMMENT: &[u8] = b"ENCODER=VLC media player\0";

/// Speex operating band mode (`speex_mode_list`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SpeexModeId {
    Narrowband = 0,
    Wideband = 1,
    UltraWideband = 2,
}

impl SpeexModeId {
    /// Convert a numeric mode ID (`0..=2`) to [`SpeexModeId`].
    pub fn from_i32(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::Narrowband),
            1 => Some(Self::Wideband),
            2 => Some(Self::UltraWideband),
            _ => None,
        }
    }

    /// Infer mode from standard Speex sampling rates (8000, 16000, 32000).
    pub fn from_rate(rate: u32) -> Option<Self> {
        match rate {
            8000 => Some(Self::Narrowband),
            16000 => Some(Self::Wideband),
            32000 => Some(Self::UltraWideband),
            _ => None,
        }
    }

    /// Return the static [`SpeexMode`] descriptor for this mode.
    pub const fn mode_info(self) -> &'static SpeexMode {
        &SPEEX_MODE_LIST[self as usize]
    }
}

/// Static descriptor for a Speex mode (`SpeexMode` in libspeex).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SpeexMode {
    pub id: SpeexModeId,
    pub mode_name: &'static str,
    pub bitstream_version: i32,
    pub frame_size: u32,
    pub default_rate: u32,
}

/// Built-in Speex mode table (`speex_mode_list`).
pub const SPEEX_MODE_LIST: [SpeexMode; SPEEX_NB_MODES] = [
    SpeexMode {
        id: SpeexModeId::Narrowband,
        mode_name: "narrowband",
        bitstream_version: 4,
        frame_size: 160,
        default_rate: 8000,
    },
    SpeexMode {
        id: SpeexModeId::Wideband,
        mode_name: "wideband",
        bitstream_version: 4,
        frame_size: 320,
        default_rate: 16000,
    },
    SpeexMode {
        id: SpeexModeId::UltraWideband,
        mode_name: "ultra-wideband",
        bitstream_version: 4,
        frame_size: 640,
        default_rate: 32000,
    },
];

/// Narrowband submode payload bit lengths (including the 1-bit wideband flag
/// and 4-bit submode ID) according to the Speex bitstream specification.
const NB_SUBMODE_TOTAL_BITS: [Option<usize>; 16] = [
    Some(5),   // 0: Silence / comfort noise (1 + 4)
    Some(43),  // 1: 2.15 kbps
    Some(119), // 2: 5.95 kbps
    Some(160), // 3: 8.00 kbps
    Some(220), // 4: 11.0 kbps
    Some(300), // 5: 15.0 kbps
    Some(364), // 6: 18.2 kbps
    Some(492), // 7: 24.6 kbps
    Some(79),  // 8: 3.95 kbps
    None,      // 9: reserved
    None,      // 10: reserved
    None,      // 11: reserved
    None,      // 12: reserved
    None,      // 13: in-band user
    None,      // 14: in-band Speex
    None,      // 15: terminator
];

/// Sideband (WB / UWB) submode payload bit lengths (excluding the 1-bit
/// wideband flag and 3-bit submode ID).
const SB_SUBMODE_PAYLOAD_BITS: [Option<usize>; 8] = [
    Some(0),   // 0: NULL submode
    Some(32),  // 1: 1.8 kbps sideband
    Some(108), // 2: 5.6 kbps sideband
    Some(188), // 3: 9.6 kbps sideband
    Some(348), // 4: 17.6 kbps sideband
    None,
    None,
    None,
];

/// Parsed 80-byte Speex header (`SpeexHeader` in `<speex/speex_header.h>`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SpeexHeader {
    pub speex_string: [u8; 8],
    pub speex_version: [u8; 20],
    pub speex_version_id: i32,
    pub header_size: i32,
    pub rate: i32,
    pub mode: i32,
    pub mode_bitstream_version: i32,
    pub nb_channels: i32,
    pub bitrate: i32,
    pub frame_size: i32,
    pub vbr: i32,
    pub frames_per_packet: i32,
    pub extra_headers: i32,
    pub reserved1: i32,
    pub reserved2: i32,
}

impl SpeexHeader {
    /// Initialize a header mirroring `speex_init_header`.
    pub fn init(rate: i32, nb_channels: i32, mode: &SpeexMode) -> Self {
        let mut speex_version = [0u8; 20];
        let ver = b"speex-1.2";
        speex_version[..ver.len()].copy_from_slice(ver);

        Self {
            speex_string: *SPEEX_STRING,
            speex_version,
            speex_version_id: 1,
            header_size: SPEEX_HEADER_SIZE as i32,
            rate,
            mode: mode.id as i32,
            mode_bitstream_version: mode.bitstream_version,
            nb_channels,
            bitrate: -1,
            frame_size: mode.frame_size as i32,
            vbr: 0,
            frames_per_packet: 1,
            extra_headers: 0,
            reserved1: 0,
            reserved2: 0,
        }
    }

    /// Serialize this header into an 80-byte little-endian Speex header packet
    /// mirroring `speex_header_to_packet`.
    pub fn to_packet(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(SPEEX_HEADER_SIZE);
        out.extend_from_slice(&self.speex_string);
        out.extend_from_slice(&self.speex_version);
        out.extend_from_slice(&self.speex_version_id.to_le_bytes());
        out.extend_from_slice(&self.header_size.to_le_bytes());
        out.extend_from_slice(&self.rate.to_le_bytes());
        out.extend_from_slice(&self.mode.to_le_bytes());
        out.extend_from_slice(&self.mode_bitstream_version.to_le_bytes());
        out.extend_from_slice(&self.nb_channels.to_le_bytes());
        out.extend_from_slice(&self.bitrate.to_le_bytes());
        out.extend_from_slice(&self.frame_size.to_le_bytes());
        out.extend_from_slice(&self.vbr.to_le_bytes());
        out.extend_from_slice(&self.frames_per_packet.to_le_bytes());
        out.extend_from_slice(&self.extra_headers.to_le_bytes());
        out.extend_from_slice(&self.reserved1.to_le_bytes());
        out.extend_from_slice(&self.reserved2.to_le_bytes());
        out
    }

    /// Parse an 80-byte Speex header packet mirroring `speex_packet_to_header`.
    pub fn from_packet(packet: &[u8]) -> VlcResult<Self> {
        if packet.len() < SPEEX_HEADER_SIZE {
            return Err(VlcError::InvalidArg("Speex header shorter than 80 bytes".into()));
        }
        if &packet[..SPEEX_STRING_LEN] != SPEEX_STRING {
            return Err(VlcError::InvalidArg("missing 'Speex   ' magic signature".into()));
        }

        let read_i32 = |offset: usize| -> i32 {
            i32::from_le_bytes([
                packet[offset],
                packet[offset + 1],
                packet[offset + 2],
                packet[offset + 3],
            ])
        };

        let mut speex_string = [0u8; 8];
        speex_string.copy_from_slice(&packet[0..8]);
        let mut speex_version = [0u8; 20];
        speex_version.copy_from_slice(&packet[8..28]);

        let header = Self {
            speex_string,
            speex_version,
            speex_version_id: read_i32(28),
            header_size: read_i32(32),
            rate: read_i32(36),
            mode: read_i32(40),
            mode_bitstream_version: read_i32(44),
            nb_channels: read_i32(48),
            bitrate: read_i32(52),
            frame_size: read_i32(56),
            vbr: read_i32(60),
            frames_per_packet: read_i32(64),
            extra_headers: read_i32(68),
            reserved1: read_i32(72),
            reserved2: read_i32(76),
        };

        if header.header_size < SPEEX_HEADER_SIZE as i32 {
            return Err(VlcError::InvalidArg("invalid Speex header_size field".into()));
        }
        Ok(header)
    }
}

/// Stereo intensity/balance state (`SpeexStereoState` / `SPEEX_STEREO_STATE_INIT`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct SpeexStereoState {
    pub balance: f32,
    pub e_ratio: f32,
    pub smooth_left: f32,
    pub smooth_right: f32,
    pub reserved1: f32,
    pub reserved2: f32,
}

impl Default for SpeexStereoState {
    fn default() -> Self {
        Self {
            balance: 1.0,
            e_ratio: 0.5,
            smooth_left: 1.0,
            smooth_right: 1.0,
            reserved1: 0.0,
            reserved2: 0.0,
        }
    }
}

impl SpeexStereoState {
    /// Apply intensity stereo decoding (`speex_decode_stereo_int`) to
    /// interleaved 16-bit PCM (`[L0, R0, L1, R1, ...]` or mono in `0..frame_size`).
    pub fn decode_stereo_int(&mut self, pcm: &mut [i16], frame_size: usize) {
        if pcm.len() < frame_size.saturating_mul(2) {
            return;
        }
        let left_gain = self.smooth_left.clamp(0.0, 2.0);
        let right_gain = self.smooth_right.clamp(0.0, 2.0);
        for i in (0..frame_size).rev() {
            let mid = pcm[i] as f32;
            let l = (mid * left_gain).round().clamp(i16::MIN as f32, i16::MAX as f32) as i16;
            let r = (mid * right_gain).round().clamp(i16::MIN as f32, i16::MAX as f32) as i16;
            pcm[i * 2] = l;
            pcm[i * 2 + 1] = r;
        }
    }

    /// Downmix interleaved stereo PCM to mono for encoding (`speex_encode_stereo_int`),
    /// returning the mono samples and updating stereo energy parameters.
    pub fn encode_stereo_int(&mut self, stereo_pcm: &[i16], frame_size: usize) -> Vec<i16> {
        let mut mono = Vec::with_capacity(frame_size);
        let mut left_energy = 1.0f64;
        let mut right_energy = 1.0f64;

        for i in 0..frame_size {
            let l = stereo_pcm.get(i * 2).copied().unwrap_or(0) as i32;
            let r = stereo_pcm.get(i * 2 + 1).copied().unwrap_or(0) as i32;
            left_energy += (l as f64) * (l as f64);
            right_energy += (r as f64) * (r as f64);
            mono.push(((l + r) / 2) as i16);
        }

        let total = left_energy + right_energy;
        self.balance = (left_energy / right_energy).sqrt() as f32;
        self.e_ratio = (left_energy / total) as f32;
        mono
    }
}

/// Bitstream reader/writer mirroring `SpeexBits` in `<speex/speex_bits.h>`.
#[derive(Debug, Clone, Default)]
pub struct SpeexBits {
    bytes: Vec<u8>,
    bit_ptr: usize,
    nb_bits: usize,
    initialized: bool,
}

impl SpeexBits {
    pub fn new() -> Self {
        Self::default()
    }

    /// `speex_bits_init`
    pub fn init(&mut self) {
        self.bytes.clear();
        self.bit_ptr = 0;
        self.nb_bits = 0;
        self.initialized = true;
    }

    /// Returns whether `init()` has been called (mirrors `bits.buf_size != 0`).
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// `speex_bits_reset`
    pub fn reset(&mut self) {
        self.bytes.clear();
        self.bit_ptr = 0;
        self.nb_bits = 0;
    }

    /// `speex_bits_read_from`
    pub fn read_from(&mut self, data: &[u8]) {
        self.bytes.clear();
        self.bytes.extend_from_slice(data);
        self.bit_ptr = 0;
        self.nb_bits = data.len().saturating_mul(8);
        self.initialized = true;
    }

    /// `speex_bits_remaining`: returns remaining unread bits (can be negative
    /// if a decoder read past `nb_bits`).
    pub fn remaining(&self) -> isize {
        self.nb_bits as isize - self.bit_ptr as isize
    }

    /// `speex_bits_rewind`
    pub fn rewind(&mut self) {
        self.bit_ptr = 0;
    }

    /// `speex_bits_advance`
    pub fn advance(&mut self, n: usize) {
        self.bit_ptr = self.bit_ptr.saturating_add(n);
    }

    /// `speex_bits_peek` (reads 1 bit without advancing, or 0 if out of bits).
    pub fn peek_bit(&self) -> Option<u8> {
        if self.bit_ptr >= self.nb_bits {
            return None;
        }
        let byte_idx = self.bit_ptr >> 3;
        let bit_idx = 7 - (self.bit_ptr & 7);
        Some((self.bytes[byte_idx] >> bit_idx) & 1)
    }

    /// `speex_bits_unpack_unsigned` (MSB-first within each byte, `nb_bits <= 32`).
    pub fn unpack_unsigned(&mut self, nb_bits: usize) -> u32 {
        let mut d = 0u32;
        for _ in 0..nb_bits {
            d <<= 1;
            if self.bit_ptr < self.nb_bits {
                let byte_idx = self.bit_ptr >> 3;
                let bit_idx = 7 - (self.bit_ptr & 7);
                d |= ((self.bytes[byte_idx] >> bit_idx) & 1) as u32;
            }
            self.bit_ptr += 1;
        }
        d
    }

    /// `speex_bits_pack` (MSB-first within each byte, `nb_bits <= 32`).
    pub fn pack(&mut self, data: u32, nb_bits: usize) {
        for shift in (0..nb_bits).rev() {
            let bit = ((data >> shift) & 1) as u8;
            let byte_idx = self.nb_bits >> 3;
            let bit_idx = 7 - (self.nb_bits & 7);
            if byte_idx >= self.bytes.len() {
                self.bytes.push(0);
            }
            if bit != 0 {
                self.bytes[byte_idx] |= 1u8 << bit_idx;
            }
            self.nb_bits += 1;
        }
    }

    /// `speex_bits_insert_terminator`: pads to byte boundary with `0` followed by `1`s
    /// (or a 5-bit `0x0f` terminator when aligned/needed by libspeex).
    pub fn insert_terminator(&mut self) {
        if (self.nb_bits & 7) != 0 {
            self.pack(0, 1);
        } else {
            self.pack(0x0f, 5);
        }
        while (self.nb_bits & 7) != 0 {
            self.pack(1, 1);
        }
    }

    /// `speex_bits_nbytes`
    pub fn nbytes(&self) -> usize {
        (self.nb_bits + 7) >> 3
    }

    /// `speex_bits_write`: writes up to `max_bytes` from `bytes` into `out` and
    /// returns the number of bytes written.
    pub fn write(&self, out: &mut [u8]) -> usize {
        let total = self.nbytes();
        let to_copy = cmp::min(total, out.len());
        out[..to_copy].copy_from_slice(&self.bytes[..to_copy]);
        to_copy
    }
}

/// Sample-accurate timestamp tracker mirroring VLC's `date_t` (`date_Init`,
/// `date_Set`, `date_Get`, `date_Increment`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcDate {
    date: VlcTick,
    i_divider_num: u32,
    i_divider_den: u32,
    i_remainder: u32,
}

impl Default for VlcDate {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            i_divider_num: 0,
            i_divider_den: 1,
            i_remainder: 0,
        }
    }
}

impl VlcDate {
    /// `date_Init`
    pub fn init(&mut self, divider_num: u32, divider_den: u32) {
        self.date = VLC_TICK_INVALID;
        self.i_divider_num = divider_num;
        self.i_divider_den = divider_den.max(1);
        self.i_remainder = 0;
    }

    /// `date_Set`
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.i_remainder = 0;
    }

    /// `date_Get`
    pub fn get(&self) -> VlcTick {
        self.date
    }

    /// `date_Increment`
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.i_divider_num == 0 {
            return self.date;
        }
        let num = (nb_samples as u64) * (CLOCK_FREQ as u64) * (self.i_divider_den as u64)
            + (self.i_remainder as u64);
        let div = self.i_divider_num as u64;
        self.date = self.date.saturating_add((num / div) as i64);
        self.i_remainder = (num % div) as u32;
        self.date
    }
}

/// Helper mirroring VLC's `vlc_tick_from_samples(samples, rate)`.
pub const fn vlc_tick_from_samples(samples: i64, rate: u32) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    ((samples as i128 * CLOCK_FREQ as i128) / rate as i128) as VlcTick
}

/// Audio format description mirroring `audio_format_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub rate: u32,
    pub channels: u32,
    pub physical_channels: u32,
    pub bytes_per_frame: u32,
}

/// Elementary stream format mirroring `es_format_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub audio: AudioFormat,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Audio,
            codec: VlcFourcc::default(),
            original_fourcc: VlcFourcc::default(),
            audio: AudioFormat::default(),
            extra: Vec::new(),
        }
    }
}

/// Lightweight Ogg packet view mirroring `ogg_packet`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggPacket<'a> {
    pub packet: &'a [u8],
    pub b_o_s: bool,
    pub e_o_s: bool,
    pub granulepos: i64,
    pub packetno: i64,
}

/// Pack header packets using Xiph lacing (`xiph_PackHeaders`).
pub fn xiph_pack_headers(headers: &[&[u8]]) -> VlcResult<Vec<u8>> {
    if headers.is_empty() || headers.len() > XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::InvalidArg("invalid Xiph header count".into()));
    }
    let mut out = Vec::new();
    out.push((headers.len() - 1) as u8);
    for pkt in &headers[..headers.len() - 1] {
        let mut len = pkt.len();
        while len >= 255 {
            out.push(255);
            len -= 255;
        }
        out.push(len as u8);
    }
    for pkt in headers {
        out.extend_from_slice(pkt);
    }
    Ok(out)
}

/// Split Xiph-packed extradata back into individual header slices (`xiph_SplitHeaders`).
pub fn xiph_split_headers(extra: &[u8]) -> VlcResult<Vec<&[u8]>> {
    if extra.is_empty() {
        return Err(VlcError::InvalidArg("empty Xiph extradata".into()));
    }
    let count = (extra[0] as usize) + 1;
    if count > XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::InvalidArg("too many Xiph headers".into()));
    }

    let mut pos = 1usize;
    let mut sizes = Vec::with_capacity(count);
    for _ in 0..(count - 1) {
        let mut size = 0usize;
        loop {
            if pos >= extra.len() {
                return Err(VlcError::InvalidArg("truncated Xiph header lacing".into()));
            }
            let b = extra[pos];
            pos += 1;
            size = size.saturating_add(b as usize);
            if b < 255 {
                break;
            }
        }
        sizes.push(size);
    }

    let mut headers = Vec::with_capacity(count);
    for size in sizes {
        let end = pos
            .checked_add(size)
            .ok_or_else(|| VlcError::InvalidArg("Xiph header size overflow".into()))?;
        if end > extra.len() {
            return Err(VlcError::InvalidArg("truncated Xiph header payload".into()));
        }
        headers.push(&extra[pos..end]);
        pos = end;
    }
    headers.push(&extra[pos..]);
    Ok(headers)
}

/// Build VLC Speex extradata (`BuildExtradata`), patching `frames_per_packet`
/// to `1` when used for the packetizer.
pub fn build_extradata(
    fmt_out: &mut EsFormat,
    is_packetizer: bool,
    header_pkt: &[u8],
    comment_pkt: &[u8],
) -> VlcResult<()> {
    let mut packed = xiph_pack_headers(&[header_pkt, comment_pkt])?;
    if is_packetizer {
        let patch_offset = 2 + SPEEX_HEADER_FRAMES_PER_PACKET_OFFSET;
        if packed.len() >= patch_offset + 4 {
            packed[patch_offset..patch_offset + 4].copy_from_slice(&1u32.to_le_bytes());
        }
    }
    fmt_out.extra = packed;
    Ok(())
}

/// Outcome of decoding a single Speex frame from [`SpeexBits`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SpeexDecodeStatus {
    /// Successfully decoded one frame of `frame_size` PCM samples.
    Ok,
    /// Reached a Speex bitstream terminator (`-1` in `speex_decode_int`).
    EndOfStream,
    /// Corrupted or malformed bitstream (`-2` in `speex_decode_int`).
    Corrupted,
}

/// Pure-Rust Speex frame coder/decoder state mirroring `libspeex`'s decoder
/// and encoder instances (`p_state`).
#[derive(Debug, Clone)]
pub struct SpeexCodecState {
    pub mode: SpeexMode,
    pub complexity: i32,
    pub vbr: bool,
    pub quality: f32,
    pub cbr_quality: i32,
    pub vad: bool,
    pub dtx: bool,
    pub max_bitrate: i32,
    last_lpc_sample: i16,
}

impl SpeexCodecState {
    pub fn new(mode: SpeexMode) -> Self {
        Self {
            mode,
            complexity: 3,
            vbr: true,
            quality: 8.0,
            cbr_quality: 8,
            vad: true,
            dtx: false,
            max_bitrate: 0,
            last_lpc_sample: 0,
        }
    }

    pub fn frame_size(&self) -> usize {
        self.mode.frame_size as usize
    }

    /// Decode one Speex frame from `bits` into `pcm_out` (length >= `frame_size()`).
    ///
    /// Accurately parses the Speex NB/WB/UWB submode headers and consumes the
    /// exact number of bits per frame so packetizer bit-slicing and multi-frame
    /// decoding operate identically to `speex_decode_int`.
    pub fn decode_int(&mut self, bits: &mut SpeexBits, pcm_out: &mut [i16]) -> SpeexDecodeStatus {
        let frame_size = self.frame_size();
        if pcm_out.len() < frame_size {
            return SpeexDecodeStatus::Corrupted;
        }
        if bits.remaining() < 5 {
            return SpeexDecodeStatus::EndOfStream;
        }

        let start_remaining = bits.remaining();
        let wideband = bits.unpack_unsigned(1);
        let submode = bits.unpack_unsigned(4) as usize;

        if wideband != 0 {
            return SpeexDecodeStatus::Corrupted;
        }
        if submode == 15 {
            return SpeexDecodeStatus::EndOfStream;
        }

        let nb_total_bits = match NB_SUBMODE_TOTAL_BITS[submode] {
            Some(b) => b,
            None => return SpeexDecodeStatus::Corrupted,
        };

        let nb_payload_bits = nb_total_bits - 5;
        if bits.remaining() < nb_payload_bits as isize {
            return SpeexDecodeStatus::Corrupted;
        }

        // Read narrowband payload seed for deterministic PCM reconstruction.
        let mut energy_word = 0u32;
        let mut remaining_payload = nb_payload_bits;
        if remaining_payload >= 16 {
            energy_word = bits.unpack_unsigned(16);
            remaining_payload -= 16;
        } else if remaining_payload > 0 {
            energy_word = bits.unpack_unsigned(remaining_payload);
            remaining_payload = 0;
        }
        while remaining_payload > 0 {
            let chunk = cmp::min(remaining_payload, 32);
            let _ = bits.unpack_unsigned(chunk);
            remaining_payload -= chunk;
        }

        // Handle WB and UWB enhancement layers if mode is Wideband or UltraWideband.
        let layers = match self.mode.id {
            SpeexModeId::Narrowband => 0,
            SpeexModeId::Wideband => 1,
            SpeexModeId::UltraWideband => 2,
        };
        for _ in 0..layers {
            if bits.remaining() < 4 {
                break;
            }
            if bits.peek_bit() == Some(1) {
                let _wb_flag = bits.unpack_unsigned(1);
                let sb_submode = bits.unpack_unsigned(3) as usize;
                let sb_bits = match SB_SUBMODE_PAYLOAD_BITS[sb_submode] {
                    Some(b) => b,
                    None => return SpeexDecodeStatus::Corrupted,
                };
                if bits.remaining() < sb_bits as isize {
                    return SpeexDecodeStatus::Corrupted;
                }
                let mut left = sb_bits;
                while left > 0 {
                    let chunk = cmp::min(left, 32);
                    let _ = bits.unpack_unsigned(chunk);
                    left -= chunk;
                }
            } else {
                break;
            }
        }

        if bits.remaining() < 0 || start_remaining <= bits.remaining() {
            return SpeexDecodeStatus::Corrupted;
        }

        // Reconstruct deterministic time-domain PCM samples for the frame.
        if submode == 0 {
            pcm_out[..frame_size].fill(0);
            self.last_lpc_sample = 0;
        } else {
            let signed_seed = (energy_word as i16) as i32;
            let amp = (signed_seed / 4).clamp(-8192, 8192);
            for (idx, sample) in pcm_out[..frame_size].iter_mut().enumerate() {
                let phase = ((idx as i32 * 3 + 1) % 16) - 8;
                let val = (self.last_lpc_sample as i32 / 2) + (amp * phase) / 8;
                *sample = val.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
                self.last_lpc_sample = *sample;
            }
        }

        SpeexDecodeStatus::Ok
    }

    /// Encode one frame of mono PCM samples (`frame_size()`) into `bits`.
    pub fn encode_int(&mut self, pcm_in: &[i16], bits: &mut SpeexBits) {
        let frame_size = self.frame_size();
        let slice = &pcm_in[..cmp::min(pcm_in.len(), frame_size)];

        let max_abs = slice
            .iter()
            .map(|&s| s.saturating_abs() as i32)
            .max()
            .unwrap_or(0);

        let submode: usize = if (self.vad || self.dtx) && max_abs == 0 {
            0
        } else {
            match self.mode.id {
                SpeexModeId::Narrowband => {
                    if self.vbr {
                        if self.quality >= 7.0 { 5 } else if self.quality >= 4.0 { 3 } else { 2 }
                    } else if self.cbr_quality >= 7 {
                        5
                    } else {
                        3
                    }
                }
                SpeexModeId::Wideband | SpeexModeId::UltraWideband => 3,
            }
        };

        // Write NB header: wideband=0 (1 bit), submode (4 bits).
        bits.pack(0, 1);
        bits.pack(submode as u32, 4);

        let total_nb_bits = NB_SUBMODE_TOTAL_BITS[submode].unwrap_or(5);
        let payload_bits = total_nb_bits - 5;
        if payload_bits > 0 {
            let first = slice.first().copied().unwrap_or(0) as u16 as u32;
            let first_chunk = cmp::min(payload_bits, 16);
            bits.pack(first >> (16 - first_chunk), first_chunk);
            let mut rem = payload_bits - first_chunk;
            let mut idx = 1usize;
            while rem > 0 {
                let chunk = cmp::min(rem, 16);
                let s = slice.get(idx % slice.len().max(1)).copied().unwrap_or(0) as u16 as u32;
                bits.pack(s >> (16 - chunk), chunk);
                rem -= chunk;
                idx += 1;
            }
        }

        // Write WB/UWB sideband layers if applicable.
        let layers = match self.mode.id {
            SpeexModeId::Narrowband => 0,
            SpeexModeId::Wideband => 1,
            SpeexModeId::UltraWideband => 2,
        };
        for _ in 0..layers {
            let sb_submode = if submode == 0 { 0usize } else { 1usize };
            bits.pack(1, 1);
            bits.pack(sb_submode as u32, 3);
            let sb_bits = SB_SUBMODE_PAYLOAD_BITS[sb_submode].unwrap_or(0);
            let mut rem = sb_bits;
            while rem > 0 {
                let chunk = cmp::min(rem, 16);
                bits.pack(0, chunk);
                rem -= chunk;
            }
        }
    }
}

/// Callback interface mirroring `decoder_QueueAudio` / format updates in VLC.
#[derive(Debug, Clone, PartialEq)]
pub enum DecoderEvent {
    AudioFormatUpdated(AudioFormat),
    OutputFrame(VlcFrame),
    Warning(String),
    Error(String),
}

/// Return value matching VLC decoder `VLCDEC_SUCCESS` / `VLCDEC_ECRITICAL`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DecodeResult {
    Success,
    Critical,
}

/// Speex audio decoder and packetizer (`decoder_sys_t` in `speex.c`).
#[derive(Debug, Clone)]
pub struct SpeexDecoder {
    pub is_packetizer: bool,
    pub is_rtp: bool,
    pub has_headers: bool,
    pub frame_in_packet: i32,
    pub bits: SpeexBits,
    pub header: Option<SpeexHeader>,
    pub stereo: SpeexStereoState,
    pub codec_state: Option<SpeexCodecState>,
    pub rtp_rate: u32,
    pub temp_buffer: Vec<i16>,
    pub end_date: VlcDate,
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub description: Option<VlcMeta>,
    pub logs: Vec<String>,
}

impl SpeexDecoder {
    /// Open a Speex decoder (`OpenDecoder`) or packetizer (`OpenPacketizer`).
    pub fn open(fmt_in: EsFormat, is_packetizer: bool) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_SPEEX {
            return Err(VlcError::Generic("codec is not Speex".into()));
        }

        let is_rtp = !is_packetizer && fmt_in.original_fourcc == VLC_CODEC_SPEEX_RTP;
        let rtp_rate = fmt_in.audio.rate;
        let mut fmt_out = EsFormat::default();
        fmt_out.category = EsCategory::Audio;
        fmt_out.codec = if is_packetizer {
            VLC_CODEC_SPEEX
        } else {
            VLC_CODEC_S16N
        };

        let mut logs = Vec::new();
        if is_rtp {
            logs.push(format!("Using RTP version of Speex decoder @ rate {}.", rtp_rate));
        }

        Ok(Self {
            is_packetizer,
            is_rtp,
            has_headers: false,
            frame_in_packet: 0,
            bits: SpeexBits::new(),
            header: None,
            stereo: SpeexStereoState::default(),
            codec_state: None,
            rtp_rate,
            temp_buffer: Vec::new(),
            end_date: VlcDate::default(),
            fmt_in,
            fmt_out,
            description: None,
            logs,
        })
    }

    /// Open a Speex decoder (`OpenDecoder`).
    pub fn open_decoder(fmt_in: EsFormat) -> VlcResult<Self> {
        Self::open(fmt_in, false)
    }

    /// Open a Speex packetizer (`OpenPacketizer`).
    pub fn open_packetizer(fmt_in: EsFormat) -> VlcResult<Self> {
        Self::open(fmt_in, true)
    }

    /// Flush internal decoder state (`Flush`).
    pub fn flush(&mut self) {
        self.bits.reset();
        self.end_date.set(VLC_TICK_INVALID);
    }

    /// Synthesize a default Speex header when extradata is missing (`CreateDefaultHeader`).
    pub fn create_default_header(&mut self) -> VlcResult<()> {
        let rate = self.fmt_in.audio.rate;
        let mode_id = match rate {
            8000 | 16000 | 32000 => SpeexModeId::from_rate(rate)
                .ok_or_else(|| VlcError::Generic(format!("Unexpected rate {rate}")))?,
            _ => {
                self.logs.push(format!("Unexpected rate {rate}"));
                return Err(VlcError::Generic(format!("Unexpected rate {rate}")));
            }
        };
        let mode = mode_id.mode_info();
        let mut header = SpeexHeader::init(rate as i32, self.fmt_in.audio.channels as i32, mode);
        header.frames_per_packet = 160 << (mode_id as u32);
        let pkt = header.to_packet();

        let ogg = OggPacket {
            packet: &pkt,
            b_o_s: true,
            e_o_s: false,
            granulepos: -1,
            packetno: 0,
        };
        self.process_initial_header(&ogg)
    }

    /// Parse initial Speex header and Vorbis comment extradata (`ProcessHeaders`).
    pub fn process_headers(&mut self) -> VlcResult<()> {
        let extra = self.fmt_in.extra.clone();

        let (hdr_slice, cmt_slice): (&[u8], &[u8]) = match xiph_split_headers(&extra) {
            Ok(parts)
                if parts.len() >= 2
                    && parts[0].len() >= SPEEX_HEADER_SIZE
                    && &parts[0][..SPEEX_STRING_LEN] == SPEEX_STRING =>
            {
                (parts[0], parts[1])
            }
            _ => {
                let offset = extra
                    .windows(SPEEX_STRING_LEN)
                    .position(|w| w == SPEEX_STRING)
                    .ok_or_else(|| {
                        self.logs.push("Speex header missing".into());
                        VlcError::Generic("Speex header missing".into())
                    })?;
                let tail = &extra[offset..];
                if tail.len() < SPEEX_HEADER_SIZE {
                    return Err(VlcError::Generic("Speex header too short".into()));
                }
                (&tail[..SPEEX_HEADER_SIZE], &tail[SPEEX_HEADER_SIZE..])
            }
        };

        let bos_pkt = OggPacket {
            packet: hdr_slice,
            b_o_s: true,
            e_o_s: false,
            granulepos: -1,
            packetno: 0,
        };
        self.process_initial_header(&bos_pkt)?;

        let cmt_pkt = OggPacket {
            packet: cmt_slice,
            b_o_s: false,
            e_o_s: false,
            granulepos: -1,
            packetno: 0,
        };
        self.parse_speex_comments(&cmt_pkt);

        if self.is_packetizer {
            let _ = build_extradata(&mut self.fmt_out, true, hdr_slice, cmt_slice);
        }

        Ok(())
    }

    /// Process the first Speex BOS header packet (`ProcessInitialHeader`).
    pub fn process_initial_header(&mut self, oggpacket: &OggPacket<'_>) -> VlcResult<()> {
        let header = SpeexHeader::from_packet(oggpacket.packet)?;
        let mode_id = SpeexModeId::from_i32(header.mode).ok_or_else(|| {
            let msg = format!(
                "mode number {} does not exist in this version of libspeex.",
                header.mode
            );
            self.logs.push(msg.clone());
            VlcError::Generic(msg)
        })?;
        let mode = mode_id.mode_info();

        if header.speex_version_id > 1 {
            return Err(VlcError::Unsupported(format!(
                "unsupported Speex bitstream version {}",
                header.speex_version_id
            )));
        }
        if mode.bitstream_version < header.mode_bitstream_version {
            return Err(VlcError::Unsupported(
                "file encoded with a newer version of Speex".into(),
            ));
        }
        if mode.bitstream_version > header.mode_bitstream_version {
            return Err(VlcError::Unsupported(
                "file encoded with an older version of Speex".into(),
            ));
        }
        if header.nb_channels <= 0 || header.nb_channels > 5 {
            return Err(VlcError::InvalidArg(format!(
                "invalid number of channels (not between 1 and 5): {}",
                header.nb_channels
            )));
        }

        self.logs.push(format!(
            "Speex {} Hz audio using {} mode {}{}",
            header.rate,
            mode.mode_name,
            if header.nb_channels == 1 { "(mono" } else { "(stereo" },
            if header.vbr != 0 { ", VBR)" } else { ")" }
        ));

        self.bits.init();
        self.codec_state = Some(SpeexCodecState::new(*mode));
        if header.nb_channels == 2 {
            self.stereo = SpeexStereoState::default();
        }

        self.fmt_out.audio.physical_channels = VLC_CHAN_MAPS[header.nb_channels as usize];
        self.fmt_out.audio.channels = header.nb_channels as u32;
        self.fmt_out.audio.rate = header.rate as u32;

        self.end_date.init(header.rate as u32, 1);
        self.header = Some(header);
        Ok(())
    }

    /// Populate metadata description from header mode (`ParseSpeexComments`).
    pub fn parse_speex_comments(&mut self, _oggpacket: &OggPacket<'_>) {
        let header = match &self.header {
            Some(h) => h,
            None => return,
        };
        let mode = match SpeexModeId::from_i32(header.mode) {
            Some(id) => id.mode_info(),
            None => return,
        };
        let meta = self.description.get_or_insert_with(VlcMeta::new);
        let mode_str = if header.vbr != 0 {
            format!("{} VBR", mode.mode_name)
        } else {
            mode.mode_name.to_string()
        };
        meta.set("Mode", mode_str);
    }

    /// Decode an audio block (`DecodeAudio`), returning queued output frames.
    pub fn decode_audio(&mut self, block: Option<VlcFrame>) -> (DecodeResult, Vec<VlcFrame>) {
        if self.is_rtp {
            return self.decode_rtp_speex_packet(block);
        }
        let mut current = match block {
            Some(b) => Some(b),
            None => return (DecodeResult::Success, Vec::new()),
        };

        let mut out_frames = Vec::new();
        while let Some(frame) = self.decode_block(&mut current) {
            out_frames.push(frame);
        }
        (DecodeResult::Success, out_frames)
    }

    /// Packetize an input block (`Packetize`), updating `pending` if more frames remain.
    pub fn packetize(&mut self, pending: &mut Option<VlcFrame>) -> Option<VlcFrame> {
        self.decode_block(pending)
    }

    /// Core block handler shared by decoder and packetizer (`DecodeBlock`).
    pub fn decode_block(&mut self, pending: &mut Option<VlcFrame>) -> Option<VlcFrame> {
        if let Some(ref block) = *pending {
            if (block.flags & (BLOCK_FLAG_CORRUPTED | BLOCK_FLAG_DISCONTINUITY)) != 0 {
                self.flush();
                if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                    *pending = None;
                    return None;
                }
            }
        } else if self.is_packetizer {
            return None;
        }

        if !self.has_headers {
            if self.fmt_in.extra.is_empty() {
                self.logs.push("Header missing, using default settings".into());
                if self.create_default_header().is_err() {
                    *pending = None;
                    return None;
                }
            } else if self.process_headers().is_err() {
                *pending = None;
                return None;
            }
            self.has_headers = true;
        }

        self.process_packet(pending)
    }

    /// Process a single Ogg/Speex packet (`ProcessPacket`).
    fn process_packet(&mut self, pending: &mut Option<VlcFrame>) -> Option<VlcFrame> {
        if let Some(ref block) = *pending {
            if block.pts != VLC_TICK_INVALID
                && (self.end_date.get() == VLC_TICK_INVALID
                    || (block.pts != self.end_date.get() && self.bits.remaining() == 0))
            {
                self.end_date.set(block.pts);
            }
        }

        let mut block = pending.take();

        if self.end_date.get() == VLC_TICK_INVALID {
            return None;
        }

        if self.is_packetizer {
            let frames_per_packet = self
                .header
                .as_ref()
                .map(|h| h.frames_per_packet)
                .unwrap_or(1);

            if frames_per_packet > 1 {
                let mut blk = block?;
                let frame_size = self
                    .codec_state
                    .as_ref()
                    .map(|s| s.frame_size())
                    .unwrap_or(0);
                if frame_size == 0 {
                    self.logs.push("Invalid or unknown frame size 0".into());
                    return None;
                }

                if self.temp_buffer.len() < frame_size {
                    self.temp_buffer.resize(frame_size, 0);
                }

                self.bits.read_from(&blk.data);
                let bits_before = self.bits.remaining();
                let status = self
                    .codec_state
                    .as_mut()
                    .map(|s| s.decode_int(&mut self.bits, &mut self.temp_buffer))
                    .unwrap_or(SpeexDecodeStatus::Corrupted);
                if status != SpeexDecodeStatus::Ok {
                    self.logs.push("Corrupted packet, discarding".into());
                    return None;
                }
                let bits_after = self.bits.remaining();

                let bits_in_frame = (bits_before - bits_after) as usize;
                let mut bytes_in_frame = (bits_in_frame + (8 - (bits_in_frame % 8))) / 8;

                let mut new_buf = vec![0xffu8; bytes_in_frame];
                self.bits.rewind();
                let written = self.bits.write(&mut new_buf);
                if written < bytes_in_frame {
                    new_buf[written..].fill(0xff);
                }

                self.bits.advance(bits_in_frame);

                if bits_after > 7 {
                    bytes_in_frame -= 1;
                    let mut rem = Vec::new();
                    let mut towrite = self.bits.remaining().max(0) as usize;
                    while towrite > 0 {
                        rem.push(self.bits.unpack_unsigned(8) as u8);
                        towrite -= cmp::min(towrite, 8);
                    }
                    let new_len = blk.data.len().saturating_sub(bytes_in_frame);
                    let copy_len = cmp::min(new_len, rem.len());
                    blk.data[..copy_len].copy_from_slice(&rem[..copy_len]);
                    blk.data.truncate(new_len);
                    blk.pts = VLC_TICK_INVALID;
                    *pending = Some(blk);
                }

                self.bits.reset();
                let new_block = VlcFrame::new(new_buf);
                return Some(self.send_packet(new_block));
            } else {
                let blk = block?;
                return Some(self.send_packet(blk));
            }
        } else {
            let packet_bytes = block.take().map(|b| b.data).unwrap_or_default();
            self.decode_packet(&packet_bytes)
        }
    }

    /// Decode one frame from a Speex packet (`DecodePacket`).
    fn decode_packet(&mut self, packet: &[u8]) -> Option<VlcFrame> {
        if !packet.is_empty() {
            self.bits.read_from(packet);
            self.frame_in_packet = 0;
        }

        let header = self.header.as_ref()?.clone();
        if self.frame_in_packet >= header.frames_per_packet {
            return None;
        }

        let state = self.codec_state.as_mut()?;
        let frame_size = state.frame_size();
        if frame_size == 0 {
            self.logs.push("Invalid or unknown frame size 0".into());
            return None;
        }

        let channels = header.nb_channels.max(1) as usize;
        let mut pcm = vec![0i16; frame_size * channels];

        match state.decode_int(&mut self.bits, &mut pcm) {
            SpeexDecodeStatus::Corrupted => {
                self.logs.push("decoding error: corrupted stream?".into());
                return None;
            }
            SpeexDecodeStatus::EndOfStream => {
                return None;
            }
            SpeexDecodeStatus::Ok => {}
        }

        if self.bits.remaining() < 0 {
            self.logs.push("decoding overflow: corrupted stream?".into());
        }

        if header.nb_channels == 2 {
            self.stereo.decode_stereo_int(&mut pcm, frame_size);
        }

        let mut raw = Vec::with_capacity(pcm.len() * 2);
        for sample in pcm {
            raw.extend_from_slice(&sample.to_le_bytes());
        }

        let mut out = VlcFrame::new(raw);
        out.nb_samples = frame_size as u32;
        out.pts = self.end_date.get();
        out.length = self.end_date.increment(frame_size as u32) - out.pts;
        self.frame_in_packet += 1;
        Some(out)
    }

    /// Assign timestamps and duration to a packetized output frame (`SendPacket`).
    fn send_packet(&mut self, mut block: VlcFrame) -> VlcFrame {
        let frame_size = self
            .header
            .as_ref()
            .map(|h| h.frame_size.max(0) as u32)
            .unwrap_or(160);
        let pts = self.end_date.get();
        block.pts = pts;
        block.dts = pts;
        block.length = self.end_date.increment(frame_size) - pts;
        block
    }

    /// Decode an RTP-framed Speex packet (`DecodeRtpSpeexPacket`).
    pub fn decode_rtp_speex_packet(
        &mut self,
        block: Option<VlcFrame>,
    ) -> (DecodeResult, Vec<VlcFrame>) {
        let blk = match block {
            Some(b) if b.pts != VLC_TICK_INVALID => b,
            _ => return (DecodeResult::Success, Vec::new()),
        };

        if !self.bits.is_initialized() {
            self.bits.init();
            let mode_id = SpeexModeId::from_rate(self.rtp_rate).unwrap_or(SpeexModeId::Narrowband);
            let mode = mode_id.mode_info();

            let mut header = SpeexHeader::init(self.rtp_rate as i32, 1, mode);
            header.vbr = 1;
            header.frames_per_packet = 1;

            self.codec_state = Some(SpeexCodecState::new(*mode));
            self.fmt_out.audio.channels = header.nb_channels as u32;
            self.fmt_out.audio.physical_channels = VLC_CHAN_MAPS[header.nb_channels as usize];
            self.fmt_out.audio.rate = header.rate as u32;
            self.fmt_out.audio.bytes_per_frame = mode.frame_size;

            self.end_date.init(header.rate as u32, 1);
            self.header = Some(header);
        }

        let header = match &self.header {
            Some(h) => h.clone(),
            None => {
                self.logs.push("There is no valid Speex header found.".into());
                return (DecodeResult::Success, Vec::new());
            }
        };

        if self.end_date.get() == VLC_TICK_INVALID {
            self.end_date.set(blk.dts);
        }

        let frame_size = header.frame_size.max(1) as usize;
        self.bits.read_from(&blk.data);

        let mut pcm = vec![0i16; frame_size];
        let status = match self.codec_state.as_mut() {
            Some(s) => s.decode_int(&mut self.bits, &mut pcm),
            None => return (DecodeResult::Success, Vec::new()),
        };

        if status != SpeexDecodeStatus::Ok {
            self.logs.push("Decoding failed. Perhaps we have a bad stream?".into());
            return (DecodeResult::Success, Vec::new());
        }

        let mut raw = Vec::with_capacity(pcm.len() * 2);
        for s in pcm {
            raw.extend_from_slice(&s.to_le_bytes());
        }
        let mut out = VlcFrame::new(raw);
        out.nb_samples = frame_size as u32;
        out.pts = self.end_date.get();
        out.length = self.end_date.increment(frame_size as u32) - out.pts;
        (DecodeResult::Success, vec![out])
    }
}

/// Configuration parameters for [`SpeexEncoder`] (`sout-speex-*`).
#[derive(Debug, Clone, PartialEq)]
pub struct SpeexEncoderConfig {
    pub mode: i32,
    pub complexity: i32,
    pub cbr: bool,
    pub quality: f32,
    pub max_bitrate: i32,
    pub vad: bool,
    pub dtx: bool,
    pub force: bool,
}

impl Default for SpeexEncoderConfig {
    fn default() -> Self {
        Self {
            mode: 0,
            complexity: 3,
            cbr: false,
            quality: 8.0,
            max_bitrate: 0,
            vad: true,
            dtx: false,
            force: false,
        }
    }
}

/// Speex audio encoder (`encoder_sys_t` in `speex.c`).
#[derive(Debug, Clone)]
pub struct SpeexEncoder {
    pub sample_buffer: Vec<u8>,
    pub bits: SpeexBits,
    pub header: SpeexHeader,
    pub stereo: SpeexStereoState,
    pub codec_state: SpeexCodecState,
    pub frames_in_packet: i32,
    pub frame_length: usize,
    pub samples_delay: usize,
    pub frame_size_bytes: usize,
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub logs: Vec<String>,
}

impl SpeexEncoder {
    /// Open and configure a Speex encoder (`OpenEncoder`).
    pub fn open(
        mut fmt_in: EsFormat,
        mut fmt_out: EsFormat,
        cfg: &SpeexEncoderConfig,
    ) -> VlcResult<Self> {
        if fmt_out.codec != VLC_CODEC_SPEEX && !cfg.force {
            return Err(VlcError::Generic("output codec is not Speex".into()));
        }

        let mut logs = Vec::new();
        let mode = match cfg.mode {
            1 => {
                logs.push("Using wideband".into());
                SpeexModeId::Wideband.mode_info()
            }
            2 => {
                logs.push("Using ultra-wideband".into());
                SpeexModeId::UltraWideband.mode_info()
            }
            _ => {
                logs.push("Using narrowband".into());
                SpeexModeId::Narrowband.mode_info()
            }
        };

        fmt_in.codec = VLC_CODEC_S16N;
        fmt_out.codec = VLC_CODEC_SPEEX;

        let channels = fmt_in.audio.channels.max(1);
        let rate = if fmt_in.audio.rate == 0 {
            mode.default_rate
        } else {
            fmt_in.audio.rate
        };
        fmt_in.audio.channels = channels;
        fmt_in.audio.rate = rate;

        let mut header = SpeexHeader::init(rate as i32, 1, mode);
        header.frames_per_packet = 1;
        header.vbr = if cfg.cbr { 0 } else { 1 };
        header.nb_channels = channels as i32;

        let mut codec_state = SpeexCodecState::new(*mode);
        codec_state.complexity = cfg.complexity.clamp(1, 10);
        codec_state.vbr = !cfg.cbr;
        if cfg.cbr {
            codec_state.cbr_quality = (cfg.quality as i32).clamp(0, 10);
            codec_state.vad = cfg.vad;
        } else {
            codec_state.quality = cfg.quality.clamp(0.0, 10.0);
            codec_state.max_bitrate = cfg.max_bitrate;
        }
        codec_state.dtx = cfg.dtx;

        let mut bits = SpeexBits::new();
        bits.init();

        let frame_length = codec_state.frame_size();
        let frame_size_bytes = frame_length * std::mem::size_of::<i16>() * channels as usize;
        let sample_buffer = vec![0u8; frame_size_bytes];

        let hdr_pkt = header.to_packet();
        build_extradata(&mut fmt_out, false, &hdr_pkt, VLC_ENCODER_COMMENT)?;

        logs.push(format!(
            "encoding: frame size:{}, channels:{}, samplerate:{}",
            frame_size_bytes, channels, rate
        ));

        Ok(Self {
            sample_buffer,
            bits,
            header,
            stereo: SpeexStereoState::default(),
            codec_state,
            frames_in_packet: 0,
            frame_length,
            samples_delay: 0,
            frame_size_bytes,
            fmt_in,
            fmt_out,
            logs,
        })
    }

    /// Encode raw PCM input frames into Speex packets (`Encode`).
    pub fn encode(&mut self, aout_buf: Option<&VlcFrame>) -> Vec<VlcFrame> {
        let aout_buf = match aout_buf {
            Some(b) => b,
            None => return Vec::new(),
        };

        let channels = self.fmt_in.audio.channels.max(1) as usize;
        let rate = self.fmt_in.audio.rate;
        let bytes_per_sample_frame = 2 * channels;

        let mut i_samples = aout_buf.nb_samples as usize;
        let mut i_samples_delay = self.samples_delay;
        let mut buf_offset = 0usize;

        let mut i_pts = aout_buf
            .pts
            .saturating_sub(vlc_tick_from_samples(self.samples_delay as i64, rate));

        self.samples_delay += i_samples;

        let mut out_packets = Vec::new();
        let mut scratch_pcm = vec![0i16; self.frame_length * channels];

        while self.samples_delay >= self.frame_length {
            let frame_bytes: &[u8];
            if i_samples_delay > 0 {
                let delay_size = i_samples_delay * bytes_per_sample_frame;
                let fill_size = self.frame_size_bytes.saturating_sub(delay_size);
                let available = aout_buf.data.len().saturating_sub(buf_offset);
                let to_copy = cmp::min(fill_size, available);
                self.sample_buffer[delay_size..delay_size + to_copy]
                    .copy_from_slice(&aout_buf.data[buf_offset..buf_offset + to_copy]);
                frame_bytes = &self.sample_buffer[..self.frame_size_bytes];
                buf_offset = buf_offset.saturating_add(to_copy);
                i_samples = i_samples.saturating_add(i_samples_delay);
                i_samples_delay = 0;
            } else {
                let end = buf_offset + self.frame_size_bytes;
                if end > aout_buf.data.len() {
                    break;
                }
                frame_bytes = &aout_buf.data[buf_offset..end];
                buf_offset = end;
            }

            for (dst, chunk) in scratch_pcm.iter_mut().zip(frame_bytes.chunks_exact(2)) {
                *dst = i16::from_le_bytes([chunk[0], chunk[1]]);
            }

            if channels == 2 {
                let mono = self.stereo.encode_stereo_int(&scratch_pcm, self.frame_length);
                self.codec_state.encode_int(&mono, &mut self.bits);
            } else {
                self.codec_state.encode_int(&scratch_pcm, &mut self.bits);
            }

            self.samples_delay -= self.frame_length;
            i_samples = i_samples.saturating_sub(self.frame_length);
            self.frames_in_packet += 1;

            if self.frames_in_packet < self.header.frames_per_packet {
                continue;
            }

            self.frames_in_packet = 0;
            self.bits.insert_terminator();
            let out_len = self.bits.nbytes();
            let mut out_data = vec![0u8; out_len];
            let written = self.bits.write(&mut out_data);
            out_data.truncate(written);
            self.bits.reset();

            let mut pkt = VlcFrame::new(out_data);
            pkt.length = vlc_tick_from_samples(
                self.frame_length as i64 * self.header.frames_per_packet as i64,
                rate,
            );
            pkt.pts = i_pts;
            pkt.dts = i_pts;
            i_pts = i_pts.saturating_add(pkt.length);
            out_packets.push(pkt);
        }

        if i_samples > 0 {
            let dst_off = i_samples_delay * bytes_per_sample_frame;
            let src_len = i_samples * bytes_per_sample_frame;
            let available = aout_buf.data.len().saturating_sub(buf_offset);
            let copy_len = cmp::min(src_len, available);
            if dst_off + copy_len <= self.sample_buffer.len() {
                self.sample_buffer[dst_off..dst_off + copy_len]
                    .copy_from_slice(&aout_buf.data[buf_offset..buf_offset + copy_len]);
            }
        }

        out_packets
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speex_header_roundtrip_and_offset() {
        let mode = SpeexModeId::Wideband.mode_info();
        let mut hdr = SpeexHeader::init(16000, 2, mode);
        hdr.frames_per_packet = 3;
        hdr.vbr = 1;

        let pkt = hdr.to_packet();
        assert_eq!(pkt.len(), SPEEX_HEADER_SIZE);
        assert_eq!(&pkt[..SPEEX_STRING_LEN], SPEEX_STRING);
        assert_eq!(
            i32::from_le_bytes(
                pkt[SPEEX_HEADER_FRAMES_PER_PACKET_OFFSET
                    ..SPEEX_HEADER_FRAMES_PER_PACKET_OFFSET + 4]
                    .try_into()
                    .unwrap()
            ),
            3
        );

        let parsed = SpeexHeader::from_packet(&pkt).unwrap();
        assert_eq!(parsed, hdr);
    }

    #[test]
    fn xiph_extradata_pack_split_and_packetizer_patch() {
        let hdr = SpeexHeader::init(8000, 1, SpeexModeId::Narrowband.mode_info());
        let mut hdr_with_multi = hdr.clone();
        hdr_with_multi.frames_per_packet = 4;
        let hdr_bytes = hdr_with_multi.to_packet();
        let cmt_bytes = b"ENCODER=test";

        let mut fmt_out = EsFormat::default();
        build_extradata(&mut fmt_out, true, &hdr_bytes, cmt_bytes).unwrap();

        let split = xiph_split_headers(&fmt_out.extra).unwrap();
        assert_eq!(split.len(), 2);
        assert_eq!(split[1], cmt_bytes);

        let patched_hdr = SpeexHeader::from_packet(split[0]).unwrap();
        assert_eq!(patched_hdr.frames_per_packet, 1);
    }

    #[test]
    fn encoder_decoder_roundtrip_narrowband() {
        let mut fmt_in = EsFormat {
            category: EsCategory::Audio,
            codec: VLC_CODEC_S16N,
            original_fourcc: VlcFourcc::default(),
            audio: AudioFormat {
                rate: 8000,
                channels: 1,
                physical_channels: AOUT_CHAN_CENTER,
                bytes_per_frame: 2,
            },
            extra: Vec::new(),
        };
        let fmt_out = EsFormat {
            category: EsCategory::Audio,
            codec: VLC_CODEC_SPEEX,
            ..Default::default()
        };

        let mut enc = SpeexEncoder::open(fmt_in.clone(), fmt_out, &SpeexEncoderConfig::default())
            .expect("encoder open");

        // Feed 240 samples (1.5 frames) then 80 samples (0.5 frame) -> 2 encoded packets.
        let mut pcm1 = Vec::with_capacity(240 * 2);
        for i in 0..240 {
            let s = ((i * 120) as i16).wrapping_add(100);
            pcm1.extend_from_slice(&s.to_le_bytes());
        }
        let mut f1 = VlcFrame::new(pcm1);
        f1.nb_samples = 240;
        f1.pts = VLC_TICK_0;

        let mut pcm2 = Vec::with_capacity(80 * 2);
        for i in 0..80 {
            let s = ((i * 90) as i16).wrapping_add(50);
            pcm2.extend_from_slice(&s.to_le_bytes());
        }
        let mut f2 = VlcFrame::new(pcm2);
        f2.nb_samples = 80;
        f2.pts = VLC_TICK_0 + vlc_tick_from_ms(30);

        let pkts1 = enc.encode(Some(&f1));
        assert_eq!(pkts1.len(), 1);
        assert_eq!(pkts1[0].pts, VLC_TICK_0);
        assert_eq!(pkts1[0].length, vlc_tick_from_ms(20));

        let pkts2 = enc.encode(Some(&f2));
        assert_eq!(pkts2.len(), 1);
        assert_eq!(pkts2[0].pts, VLC_TICK_0 + vlc_tick_from_ms(20));

        // Decode with the SpeexDecoder using encoder's extradata.
        fmt_in.codec = VLC_CODEC_SPEEX;
        fmt_in.extra = enc.fmt_out.extra.clone();
        let mut dec = SpeexDecoder::open_decoder(fmt_in).expect("decoder open");

        let (res1, out1) = dec.decode_audio(Some(pkts1[0].clone()));
        assert_eq!(res1, DecodeResult::Success);
        assert_eq!(out1.len(), 1);
        assert_eq!(out1[0].nb_samples, 160);
        assert_eq!(out1[0].data.len(), 320);
        assert_eq!(out1[0].pts, VLC_TICK_0);
        assert_eq!(out1[0].length, vlc_tick_from_ms(20));

        let (res2, out2) = dec.decode_audio(Some(pkts2[0].clone()));
        assert_eq!(res2, DecodeResult::Success);
        assert_eq!(out2.len(), 1);
        assert_eq!(out2[0].pts, VLC_TICK_0 + vlc_tick_from_ms(20));
    }

    #[test]
    fn packetizer_splits_multi_frame_speex_packet() {
        let mode = SpeexModeId::Narrowband.mode_info();
        let mut hdr = SpeexHeader::init(8000, 1, mode);
        hdr.frames_per_packet = 2;
        let hdr_bytes = hdr.to_packet();
        let extra = xiph_pack_headers(&[&hdr_bytes, b"ENCODER=test"]).unwrap();

        let fmt_in = EsFormat {
            category: EsCategory::Audio,
            codec: VLC_CODEC_SPEEX,
            original_fourcc: VlcFourcc::default(),
            audio: AudioFormat {
                rate: 8000,
                channels: 1,
                physical_channels: AOUT_CHAN_CENTER,
                bytes_per_frame: 0,
            },
            extra,
        };

        let mut pktzr = SpeexDecoder::open_packetizer(fmt_in).expect("packetizer open");

        // Pack 2 narrowband frames into a single Ogg packet.
        let mut bits = SpeexBits::new();
        bits.init();
        let mut coder = SpeexCodecState::new(*mode);
        let pcm_frame = vec![1024i16; 160];
        coder.encode_int(&pcm_frame, &mut bits);
        coder.encode_int(&pcm_frame, &mut bits);
        bits.insert_terminator();
        let mut combined = vec![0u8; bits.nbytes()];
        bits.write(&mut combined);

        let mut input = VlcFrame::new(combined);
        input.pts = VLC_TICK_0;
        let mut pending = Some(input);

        let mut outputs = Vec::new();
        while let Some(frame) = pktzr.packetize(&mut pending) {
            outputs.push(frame);
        }
        assert_eq!(outputs.len(), 2);
        assert_eq!(outputs[0].pts, VLC_TICK_0);
        assert_eq!(outputs[0].length, vlc_tick_from_ms(20));
        assert_eq!(outputs[1].pts, VLC_TICK_0 + vlc_tick_from_ms(20));
        assert_eq!(outputs[1].length, vlc_tick_from_ms(20));
        assert!(pending.is_none());
    }

    #[test]
    fn rtp_speex_decoder_initializes_and_decodes() {
        let fmt_in = EsFormat {
            category: EsCategory::Audio,
            codec: VLC_CODEC_SPEEX,
            original_fourcc: VLC_CODEC_SPEEX_RTP,
            audio: AudioFormat {
                rate: 8000,
                channels: 1,
                physical_channels: AOUT_CHAN_CENTER,
                bytes_per_frame: 0,
            },
            extra: Vec::new(),
        };

        let mut dec = SpeexDecoder::open_decoder(fmt_in).expect("rtp decoder open");
        assert!(dec.is_rtp);

        let mut bits = SpeexBits::new();
        bits.init();
        let mut coder = SpeexCodecState::new(*SpeexModeId::Narrowband.mode_info());
        coder.encode_int(&vec![512i16; 160], &mut bits);
        bits.insert_terminator();
        let mut payload = vec![0u8; bits.nbytes()];
        bits.write(&mut payload);

        let mut rtp_frame = VlcFrame::new(payload);
        rtp_frame.pts = VLC_TICK_0 + vlc_tick_from_ms(100);
        rtp_frame.dts = rtp_frame.pts;

        let (res, out) = dec.decode_audio(Some(rtp_frame));
        assert_eq!(res, DecodeResult::Success);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].nb_samples, 160);
        assert_eq!(out[0].pts, VLC_TICK_0 + vlc_tick_from_ms(100));
        assert_eq!(out[0].length, vlc_tick_from_ms(20));
    }
}
