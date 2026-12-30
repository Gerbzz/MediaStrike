//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/es.c`.
//!
//! Upstream source: `modules/demux/mpeg/es.c` (~2028 LOC)
//! Copyright (C) 2001-2008 VLC authors and VideoLAN, 2022 VideoLabs
//! Authors: Laurent Aimar <fenrir@via.ecp.fr>, Gildas Bazin <gbazin@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! This module implements the generic elementary-stream (ES) audio/video
//! demuxer for MPEG-I/II/III audio (with Xing/LAME/VBRI VBR headers and
//! ID3v2 MLLT/CHAP/SYLT/USLT/TXXX tags), ADTS AAC, AC-3 / E-AC-3 (with
//! RIFF/WAVE header skipping and little-endian byte-swapping), DTS,
//! MLP / TrueHD, and raw MPEG-4 elementary video streams.

use std::collections::VecDeque;

use crate::prelude::*;

// ============================================================================
// Constants & FourCC / WAVE Format Identifiers
// ============================================================================

pub const WAV_PROBE_SIZE: usize = 512 * 1024;
pub const BASE_PROBE_SIZE: usize = 8000;
pub const WAV_EXTRA_PROBE_SIZE: usize = (44000 / 2) * 2 * 2;
pub const DEFAULT_ES_FPS: f32 = 25.0;

pub const XING_FIELD_STREAMFRAMES: u32 = 1 << 0;
pub const XING_FIELD_STREAMBYTES: u32 = 1 << 1;
pub const XING_FIELD_TOC: u32 = 1 << 2;
pub const XING_FIELD_QUALITY: u32 = 1 << 3;
pub const XING_MIN_TAG_SIZE: usize = 42;
pub const XING_TOC_COUNTBYTES: usize = 100;
pub const XING_MAX_TAG_SIZE: usize =
    XING_MIN_TAG_SIZE + 4 + 4 + XING_TOC_COUNTBYTES + 4 + 2;
pub const XING_SUB_ETE_NOK_OTAE: usize = XING_MIN_TAG_SIZE;

pub const VLC_A52_MIN_HEADER_SIZE: usize = 8;
pub const VLC_DTS_HEADER_SIZE: usize = 14;

pub const WAVE_FORMAT_UNKNOWN: u16 = 0x0000;
pub const WAVE_FORMAT_PCM: u16 = 0x0001;
pub const WAVE_FORMAT_MPEG: u16 = 0x0050;
pub const WAVE_FORMAT_MPEGLAYER3: u16 = 0x0055;
pub const WAVE_FORMAT_A52: u16 = 0x2000;
pub const WAVE_FORMAT_DTSINC_DTS: u16 = 0x2001;

pub const INPUT_UPDATE_SEEKPOINT: u32 = 0x0008;

pub const AOUT_CHAN_CENTER: u32 = 0x0001;
pub const AOUT_CHAN_LEFT: u32 = 0x0002;
pub const AOUT_CHAN_RIGHT: u32 = 0x0004;
pub const AOUT_CHAN_REARCENTER: u32 = 0x0010;
pub const AOUT_CHAN_REARLEFT: u32 = 0x0020;
pub const AOUT_CHAN_REARRIGHT: u32 = 0x0040;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 0x0100;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 0x0200;
pub const AOUT_CHAN_LFE: u32 = 0x1000;

pub const AOUT_CHANS_FRONT: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: u32 = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: u32 = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_MONO: u32 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_2_0: u32 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_3_0: u32 = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_3_0_BACK: u32 = AOUT_CHANS_FRONT | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_4_0: u32 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_4_0_BACK: u32 = AOUT_CHANS_3_0 | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_5_0: u32 = AOUT_CHANS_3_0 | AOUT_CHANS_REAR;
pub const AOUT_CHANS_6_0: u32 = AOUT_CHANS_FRONT | AOUT_CHANS_MIDDLE | AOUT_CHANS_REAR;
pub const AOUT_CHANS_6_0_BACK: u32 = AOUT_CHANS_5_0 | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_7_0: u32 = AOUT_CHANS_3_0 | AOUT_CHANS_MIDDLE | AOUT_CHANS_REAR;

pub const AOUT_CHANMODE_DUALMONO: u16 = 0x01;
pub const AOUT_CHANMODE_DOLBYSTEREO: u16 = 0x02;
pub const AOUT_CHANMODE_KARAOKE: u16 = 0x04;

pub const ID3_ENCODING_ISO_8859_1: u8 = 0x00;
pub const ID3_ENCODING_UTF16: u8 = 0x01;
pub const ID3_ENCODING_UTF16BE: u8 = 0x02;
pub const ID3_ENCODING_UTF8: u8 = 0x03;

pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_MLP: VlcFourcc = VlcFourcc::from_bytes(*b"mlp ");
pub const VLC_CODEC_TRUEHD: VlcFourcc = VlcFourcc::from_bytes(*b"mlpa");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");

pub const FOURCC_HEAD: VlcFourcc = VlcFourcc::from_bytes(*b"HEAD");
pub const FOURCC_XING: VlcFourcc = VlcFourcc::from_bytes(*b"Xing");
pub const FOURCC_INFO: VlcFourcc = VlcFourcc::from_bytes(*b"Info");
pub const FOURCC_VBRI: VlcFourcc = VlcFourcc::from_bytes(*b"VBRI");
pub const FOURCC_LAME: VlcFourcc = VlcFourcc::from_bytes(*b"LAME");
pub const FOURCC_LAVC: VlcFourcc = VlcFourcc::from_bytes(*b"Lavc");
pub const FOURCC_LAVF: VlcFourcc = VlcFourcc::from_bytes(*b"Lavf");

pub const FOURCC_MLLT: VlcFourcc = VlcFourcc::from_bytes(*b"MLLT");
pub const FOURCC_CHAP: VlcFourcc = VlcFourcc::from_bytes(*b"CHAP");
pub const FOURCC_SYLT: VlcFourcc = VlcFourcc::from_bytes(*b"SYLT");
pub const FOURCC_USLT: VlcFourcc = VlcFourcc::from_bytes(*b"USLT");
pub const FOURCC_TXXX: VlcFourcc = VlcFourcc::from_bytes(*b"TXXX");
pub const FOURCC_TIT2: VlcFourcc = VlcFourcc::from_bytes(*b"TIT2");

pub const AUDIO_REPLAY_GAIN_TRACK: usize = 0;
pub const AUDIO_REPLAY_GAIN_ALBUM: usize = 1;
pub const AUDIO_REPLAY_GAIN_MAX: usize = 2;

// ============================================================================
// Tick / Sample Conversion & Bitstream Helpers
// ============================================================================

#[inline]
pub fn vlc_tick_from_samples(samples: u64, sample_rate: u32) -> VlcTick {
    if sample_rate == 0 {
        return 0;
    }
    ((samples as i128 * CLOCK_FREQ as i128) / sample_rate as i128) as VlcTick
}

#[inline]
pub fn samples_from_vlc_tick(tick: VlcTick, sample_rate: u32) -> u64 {
    if tick <= 0 || sample_rate == 0 {
        return 0;
    }
    ((tick as i128 * sample_rate as i128) / CLOCK_FREQ as i128) as u64
}

#[inline]
fn get_wbe(b: &[u8]) -> u16 {
    u16::from_be_bytes([b[0], b[1]])
}

#[inline]
fn get_dwbe(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

#[inline]
fn get_wle(b: &[u8]) -> u16 {
    u16::from_le_bytes([b[0], b[1]])
}

#[inline]
fn get_dwle(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

/// Byte-swaps adjacent 16-bit byte pairs (equivalent to POSIX `swab`).
pub fn swab_bytes(src: &[u8]) -> Vec<u8> {
    let even_len = src.len() & !1;
    let mut out = Vec::with_capacity(src.len());
    let mut i = 0;
    while i < even_len {
        out.push(src[i + 1]);
        out.push(src[i]);
        i += 2;
    }
    if src.len() > even_len {
        out.push(src[even_len]);
    }
    out
}

/// Safe big-endian bitstream reader mirroring VLC's `bs_t`.
#[derive(Debug, Clone, Default)]
pub struct BitReader {
    data: Vec<u8>,
    byte_pos: usize,
    bit_offset: u8, // 0..8 bits consumed from current byte
    overflow: bool,
}

impl BitReader {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_offset: 0,
            overflow: false,
        }
    }

    pub fn from_slice(data: &[u8]) -> Self {
        Self::new(data.to_vec())
    }

    pub fn is_initialized(&self) -> bool {
        !self.data.is_empty()
    }

    pub fn eof(&self) -> bool {
        self.byte_pos >= self.data.len()
    }

    pub fn error(&self) -> bool {
        self.overflow
    }

    pub fn read1(&mut self) -> u32 {
        self.read(1)
    }

    pub fn read(&mut self, count: u8) -> u32 {
        if count == 0 {
            return 0;
        }
        let mut val: u32 = 0;
        for _ in 0..count {
            if self.byte_pos >= self.data.len() {
                self.overflow = true;
                return 0;
            }
            let bit = (self.data[self.byte_pos] >> (7 - self.bit_offset)) & 1;
            val = (val << 1) | bit as u32;
            self.bit_offset += 1;
            if self.bit_offset == 8 {
                self.bit_offset = 0;
                self.byte_pos += 1;
            }
        }
        val
    }

    pub fn skip(&mut self, count: usize) {
        let total_bits = self.bit_offset as usize + count;
        let next_byte = self.byte_pos.saturating_add(total_bits / 8);
        let next_bit = (total_bits % 8) as u8;
        if next_byte > self.data.len() || (next_byte == self.data.len() && next_bit > 0) {
            self.byte_pos = self.data.len();
            self.bit_offset = 0;
            self.overflow = true;
        } else {
            self.byte_pos = next_byte;
            self.bit_offset = next_bit;
        }
    }

    pub fn align(&mut self) {
        if self.bit_offset != 0 {
            self.bit_offset = 0;
            if self.byte_pos < self.data.len() {
                self.byte_pos += 1;
            }
        }
    }
}

// ============================================================================
// ReplayGain, Channel Type, Format, Packetizer & EsOut Abstractions
// ============================================================================

#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioReplayGain {
    pub pb_gain: [bool; AUDIO_REPLAY_GAIN_MAX],
    pub pf_gain: [f32; AUDIO_REPLAY_GAIN_MAX],
    pub pb_peak: [bool; AUDIO_REPLAY_GAIN_MAX],
    pub pf_peak: [f32; AUDIO_REPLAY_GAIN_MAX],
}

impl Default for AudioReplayGain {
    fn default() -> Self {
        Self {
            pb_gain: [false; AUDIO_REPLAY_GAIN_MAX],
            pf_gain: [0.0; AUDIO_REPLAY_GAIN_MAX],
            pb_peak: [false; AUDIO_REPLAY_GAIN_MAX],
            pf_peak: [0.0; AUDIO_REPLAY_GAIN_MAX],
        }
    }
}

impl AudioReplayGain {
    /// Mirrors `replay_gain_Merge`.
    pub fn merge(&mut self, other: &Self) {
        for i in 0..AUDIO_REPLAY_GAIN_MAX {
            if !self.pb_gain[i] && other.pb_gain[i] {
                self.pb_gain[i] = true;
                self.pf_gain[i] = other.pf_gain[i];
            }
            if !self.pb_peak[i] && other.pb_peak[i] {
                self.pb_peak[i] = true;
                self.pf_peak[i] = other.pf_peak[i];
            }
        }
    }

    /// Populates replay gain from ID3v2 TXXX metadata fields (`replaygain_*`).
    pub fn copy_from_meta(&mut self, meta: &VlcMeta) {
        for (k, v) in &meta.fields {
            let lower = k.to_ascii_lowercase();
            if lower == "replaygain_track_gain" {
                if let Some(db) = parse_db_value(v) {
                    self.pb_gain[AUDIO_REPLAY_GAIN_TRACK] = true;
                    self.pf_gain[AUDIO_REPLAY_GAIN_TRACK] = db;
                }
            } else if lower == "replaygain_track_peak" {
                if let Ok(pk) = v.trim().parse::<f32>() {
                    self.pb_peak[AUDIO_REPLAY_GAIN_TRACK] = true;
                    self.pf_peak[AUDIO_REPLAY_GAIN_TRACK] = pk;
                }
            } else if lower == "replaygain_album_gain" {
                if let Some(db) = parse_db_value(v) {
                    self.pb_gain[AUDIO_REPLAY_GAIN_ALBUM] = true;
                    self.pf_gain[AUDIO_REPLAY_GAIN_ALBUM] = db;
                }
            } else if lower == "replaygain_album_peak" {
                if let Ok(pk) = v.trim().parse::<f32>() {
                    self.pb_peak[AUDIO_REPLAY_GAIN_ALBUM] = true;
                    self.pf_peak[AUDIO_REPLAY_GAIN_ALBUM] = pk;
                }
            }
        }
    }
}

fn parse_db_value(s: &str) -> Option<f32> {
    let trimmed = s.trim();
    let num_part = trimmed
        .strip_suffix("dB")
        .or_else(|| trimmed.strip_suffix("db"))
        .unwrap_or(trimmed)
        .trim();
    num_part.parse::<f32>().ok()
}

#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub bitrate: u32,
    pub sample_rate: u32,
    pub channels: u8,
    pub channel_type: AudioChannelType,
    pub packetized: bool,
    pub description: Option<String>,
    pub language: Option<String>,
    pub audio_replay_gain: AudioReplayGain,
}

impl EsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: VlcFourcc(0),
            id: -1,
            bitrate: 0,
            sample_rate: 0,
            channels: 0,
            channel_type: AudioChannelType::Bitmap,
            packetized: false,
            description: None,
            language: None,
            audio_replay_gain: AudioReplayGain::default(),
        }
    }
}

pub type EsOutId = usize;

/// Stream interface mirroring `stream_t` operations needed by `es.c`.
pub trait EsStream {
    fn tell(&self) -> u64;
    fn seek(&mut self, offset: u64) -> VlcResult<()>;
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]>;
    fn read(&mut self, len: usize) -> VlcResult<Vec<u8>>;
    fn size(&self) -> Option<u64>;
    fn tags(&self) -> Vec<Vec<u8>> {
        Vec::new()
    }
    fn path_extension(&self) -> Option<&str> {
        None
    }
    fn is_forced(&self, _name: &str) -> bool {
        false
    }
    fn inherit_fps(&self) -> f32 {
        DEFAULT_ES_FPS
    }
}

/// In-memory `EsStream` implementation for deterministic operation and testing.
#[derive(Debug, Clone)]
pub struct MemoryEsStream {
    data: Vec<u8>,
    pos: usize,
    tags: Vec<Vec<u8>>,
    extension: Option<String>,
    forced_names: Vec<String>,
    fps: f32,
}

impl MemoryEsStream {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            pos: 0,
            tags: Vec::new(),
            extension: None,
            forced_names: Vec::new(),
            fps: DEFAULT_ES_FPS,
        }
    }

    pub fn with_extension(mut self, ext: impl Into<String>) -> Self {
        self.extension = Some(ext.into());
        self
    }

    pub fn with_forced(mut self, name: impl Into<String>) -> Self {
        self.forced_names.push(name.into());
        self
    }

    pub fn with_tags(mut self, tags: Vec<Vec<u8>>) -> Self {
        self.tags = tags;
        self
    }

    pub fn with_fps(mut self, fps: f32) -> Self {
        self.fps = fps;
        self
    }
}

impl EsStream for MemoryEsStream {
    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        let off = usize::try_from(offset).map_err(|_| VlcError::InvalidArg("seek overflow".into()))?;
        if off > self.data.len() {
            return Err(VlcError::Io("seek past end of stream".into()));
        }
        self.pos = off;
        Ok(())
    }

    fn peek(&mut self, len: usize) -> VlcResult<&[u8]> {
        let avail = self.data.len().saturating_sub(self.pos);
        let take = len.min(avail);
        Ok(&self.data[self.pos..self.pos + take])
    }

    fn read(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        let avail = self.data.len().saturating_sub(self.pos);
        let take = len.min(avail);
        let slice = self.data[self.pos..self.pos + take].to_vec();
        self.pos += take;
        Ok(slice)
    }

    fn size(&self) -> Option<u64> {
        Some(self.data.len() as u64)
    }

    fn tags(&self) -> Vec<Vec<u8>> {
        self.tags.clone()
    }

    fn path_extension(&self) -> Option<&str> {
        self.extension.as_deref()
    }

    fn is_forced(&self, name: &str) -> bool {
        self.forced_names.iter().any(|n| n.eq_ignore_ascii_case(name))
    }

    fn inherit_fps(&self) -> f32 {
        self.fps
    }
}

/// Packetizer interface mirroring `decoder_t` packetizer usage in `es.c`.
pub trait EsPacketizer {
    fn fmt_out(&self) -> &EsFormat;
    fn fmt_out_mut(&mut self) -> &mut EsFormat;
    fn packetize(&mut self, input: Option<VlcFrame>) -> Vec<VlcFrame>;
}

/// Pass-through packetizer for standalone demux execution and tests.
#[derive(Debug, Clone)]
pub struct PassthroughPacketizer {
    pub fmt: EsFormat,
}

impl PassthroughPacketizer {
    pub fn new(fmt: EsFormat) -> Self {
        Self { fmt }
    }
}

impl EsPacketizer for PassthroughPacketizer {
    fn fmt_out(&self) -> &EsFormat {
        &self.fmt
    }

    fn fmt_out_mut(&mut self) -> &mut EsFormat {
        &mut self.fmt
    }

    fn packetize(&mut self, input: Option<VlcFrame>) -> Vec<VlcFrame> {
        match input {
            Some(mut frame) => {
                if frame.pts == VLC_TICK_INVALID {
                    frame.pts = VLC_TICK_0;
                }
                if frame.dts == VLC_TICK_INVALID {
                    frame.dts = frame.pts;
                }
                vec![frame]
            }
            None => Vec::new(),
        }
    }
}

/// Output sink interface mirroring `es_out_t`.
pub trait EsOut {
    fn add_es(&mut self, fmt: &EsFormat) -> Option<EsOutId>;
    fn send(&mut self, es_id: EsOutId, frame: VlcFrame);
    fn set_pcr(&mut self, pcr: VlcTick);
    fn set_meta(&mut self, meta: &VlcMeta);
}

/// In-memory `EsOut` recorder for testing and embedding.
#[derive(Debug, Default, Clone)]
pub struct RecordingEsOut {
    pub tracks: Vec<EsFormat>,
    pub packets: Vec<(EsOutId, VlcFrame)>,
    pub pcrs: Vec<VlcTick>,
    pub meta_updates: Vec<VlcMeta>,
}

impl EsOut for RecordingEsOut {
    fn add_es(&mut self, fmt: &EsFormat) -> Option<EsOutId> {
        let id = self.tracks.len();
        self.tracks.push(fmt.clone());
        Some(id)
    }

    fn send(&mut self, es_id: EsOutId, frame: VlcFrame) {
        self.packets.push((es_id, frame));
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn set_meta(&mut self, meta: &VlcMeta) {
        self.meta_updates.push(meta.clone());
    }
}

// ============================================================================
// Xing / LAME / VBRI Header Parsing & MPEG Audio Seeking
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(u8)]
pub enum XingBrMode {
    #[default]
    Unknown = 0,
    Cbr = 1,
    Abr = 2,
    Vbr1 = 3,
    Vbr2 = 4,
    Vbr3 = 5,
    Vbr4 = 6,
    Cbr2Pass = 8,
    Abr2Pass = 9,
}

impl XingBrMode {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Cbr,
            2 => Self::Abr,
            3 => Self::Vbr1,
            4 => Self::Vbr2,
            5 => Self::Vbr3,
            6 => Self::Vbr4,
            8 => Self::Cbr2Pass,
            9 => Self::Abr2Pass,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(u8)]
pub enum XingAudioMode {
    #[default]
    Unknown = 0,
    Dpl = 1,
    Dpl2 = 2,
    Ambisonics = 3,
}

impl XingAudioMode {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Dpl,
            2 => Self::Dpl2,
            3 => Self::Ambisonics,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct XingInfo {
    pub frames: u32,
    pub bytes: u32,
    pub quality: u32,
    pub infotag: VlcFourcc,
    pub encoder: VlcFourcc,
    pub toc: [u8; XING_TOC_COUNTBYTES],
    pub peak_signal: f32,
    pub radio_replay_gain: f32,
    pub audiophile_replay_gain: f32,
    pub brmode: XingBrMode,
    pub audiomode: XingAudioMode,
    pub bitrate_avg: u8,
    pub delay_samples: u16,
    pub padding_samples: u16,
    pub music_length: u32,
}

impl Default for XingInfo {
    fn default() -> Self {
        Self {
            frames: 0,
            bytes: 0,
            quality: 0,
            infotag: VlcFourcc(0),
            encoder: VlcFourcc(0),
            toc: [0; XING_TOC_COUNTBYTES],
            peak_signal: f32::NAN,
            radio_replay_gain: f32::NAN,
            audiophile_replay_gain: f32::NAN,
            brmode: XingBrMode::Unknown,
            audiomode: XingAudioMode::Unknown,
            bitrate_avg: 0,
            delay_samples: 0,
            padding_samples: 0,
            music_length: 0,
        }
    }
}

/// Parses a Xing, Info, or VBRI VBR/CBR tag from `buf` (`ParseXing`).
pub fn parse_xing(buf: &[u8], xing: &mut XingInfo) -> VlcResult<()> {
    if buf.len() < XING_MIN_TAG_SIZE {
        return Err(VlcError::Generic("buffer smaller than XING_MIN_TAG_SIZE".into()));
    }

    let infotag = VlcFourcc::from_bytes([buf[0], buf[1], buf[2], buf[3]]);

    // L3Enc VBR info
    if infotag == FOURCC_VBRI {
        if get_wbe(&buf[4..6]) != 0x0001 {
            return Err(VlcError::Generic("invalid VBRI version".into()));
        }
        xing.bytes = get_dwbe(&buf[10..14]);
        xing.frames = get_dwbe(&buf[14..18]);
        xing.infotag = infotag;
        return Ok(());
    } else if infotag != FOURCC_XING && infotag != FOURCC_INFO {
        return Err(VlcError::Generic("not a Xing/Info/VBRI tag".into()));
    }

    xing.infotag = infotag;

    let flags = get_dwbe(&buf[4..8]);
    let varsz = [
        if (flags & XING_FIELD_STREAMFRAMES) != 0 { 4 } else { 0 },
        if (flags & XING_FIELD_STREAMBYTES) != 0 { 4 } else { 0 },
        if (flags & XING_FIELD_TOC) != 0 { XING_TOC_COUNTBYTES } else { 0 },
        if (flags & XING_FIELD_QUALITY) != 0 { 4 } else { 0 },
    ];
    let varallsz = varsz[0] + varsz[1] + varsz[2] + varsz[3];
    let tag_total = XING_MIN_TAG_SIZE + varallsz;

    if buf.len() < tag_total {
        return Err(VlcError::Generic("truncated Xing tag".into()));
    }

    if (flags & XING_FIELD_STREAMFRAMES) != 0 {
        xing.frames = get_dwbe(&buf[8..12]);
    }
    if (flags & XING_FIELD_STREAMBYTES) != 0 {
        let off = 8 + varsz[0];
        xing.bytes = get_dwbe(&buf[off..off + 4]);
    }
    if (flags & XING_FIELD_TOC) != 0 {
        let off = 8 + varsz[0] + varsz[1];
        xing.toc.copy_from_slice(&buf[off..off + XING_TOC_COUNTBYTES]);
    }
    if (flags & XING_FIELD_QUALITY) != 0 {
        let off = 8 + varsz[0] + varsz[1] + varsz[2];
        xing.quality = get_dwbe(&buf[off..off + 4]);
    }

    // Pointer past optional members (at least 34 bytes remain because tag_total = 42 + varallsz)
    let p_fixed = &buf[8 + varallsz..];

    xing.encoder = VlcFourcc::from_bytes([p_fixed[0], p_fixed[1], p_fixed[2], p_fixed[3]]);
    if xing.encoder != FOURCC_LAME && xing.encoder != FOURCC_LAVC && xing.encoder != FOURCC_LAVF {
        return Ok(());
    }

    xing.brmode = XingBrMode::from_u8(p_fixed[9] & 0x0f);
    let peak_signal = get_dwbe(&p_fixed[11..15]);
    xing.peak_signal = peak_signal as f32 / 8_388_608.0_f32; // pow(2, 23)
    let gain1 = get_wbe(&p_fixed[15..17]);
    xing.radio_replay_gain =
        (gain1 & 0x1FF) as f32 / if (gain1 & 0x200) != 0 { -10.0 } else { 10.0 };
    // Mirrors upstream es.c:256-258 verbatim
    let gain2 = get_wbe(&p_fixed[17..19]);
    xing.radio_replay_gain =
        (gain2 & 0x1FF) as f32 / if (gain2 & 0x200) != 0 { -10.0 } else { 10.0 };

    xing.bitrate_avg = if p_fixed[20] != 0xFF { p_fixed[20] } else { 0 };
    xing.delay_samples = ((p_fixed[21] as u16) << 4) | ((p_fixed[22] as u16) >> 4);
    xing.padding_samples = (((p_fixed[22] & 0x0F) as u16) << 8) | (p_fixed[23] as u16);
    xing.audiomode = XingAudioMode::from_u8((p_fixed[26] >> 3) & 0x07);
    xing.music_length = get_dwbe(&p_fixed[28..32]);

    Ok(())
}

// ============================================================================
// MPEG I/II/2.5 Audio Frame Header Parsing
// ============================================================================

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MpgaFrameHeader {
    pub layer: u8,
    pub channels: u8,
    pub channels_conf: u32,
    pub chan_mode: u16,
    pub bit_rate: u16,
    pub sample_rate: u16,
    pub samples_per_frame: u16,
    pub frame_size: u32,
    pub max_frame_size: u32,
}

#[inline]
pub fn mpga_version(header: u32) -> u32 {
    1 - ((header >> 19) & 0x01)
}

#[inline]
pub fn mpga_mode(header: u32) -> u32 {
    (header >> 6) & 0x03
}

/// Checks whether the first 4 bytes of `peek` form a valid MPEG audio sync header.
pub fn mpga_check_sync(peek: &[u8]) -> bool {
    if peek.len() < 4 {
        return false;
    }
    let h = get_dwbe(&peek[..4]);
    !(((h >> 21) & 0x07FF) != 0x07FF
        || ((h >> 19) & 0x03) == 1
        || ((h >> 17) & 0x03) == 0
        || ((h >> 12) & 0x0F) == 0x0F
        || ((h >> 10) & 0x03) == 0x03
        || (h & 0x03) == 0x02)
}

/// Decodes a 32-bit MPEG audio frame header (`mpga_decode_frameheader`).
pub fn mpga_decode_frameheader(header: u32) -> VlcResult<MpgaFrameHeader> {
    const BITRATES: [[[u16; 16]; 3]; 2] = [
        [
            [0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448, 0],
            [0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384, 0],
            [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0],
        ],
        [
            [0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256, 0],
            [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0],
            [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0],
        ],
    ];
    const SAMPLERATES: [[u16; 4]; 2] = [[44100, 48000, 32000, 0], [22050, 24000, 16000, 0]];

    let b_mpeg_2_5 = 1 - ((header & 0x10_0000) >> 20);
    let version_index = (1 - ((header & 0x8_0000) >> 19)) as usize;
    let layer = (4 - ((header & 0x6_0000) >> 17)) as u8;
    let bitrate_index = ((header & 0xF000) >> 12) as usize;
    let samplerate_index = ((header & 0x0C00) >> 10) as usize;
    let padding = ((header & 0x0200) >> 9) as u32;
    let mode = ((header & 0x00C0) >> 6) as u8;
    let emphasis = (header & 0x03) as u8;

    if layer == 4 || bitrate_index == 0x0f || samplerate_index == 0x03 || emphasis == 0x02 {
        return Err(VlcError::Generic("invalid MPEG audio header".into()));
    }

    let mut h = MpgaFrameHeader {
        layer,
        ..MpgaFrameHeader::default()
    };

    match mode {
        2 => {
            h.chan_mode = AOUT_CHANMODE_DUALMONO;
            h.channels = 2;
            h.channels_conf = AOUT_CHANS_2_0;
        }
        0 | 1 => {
            h.channels = 2;
            h.channels_conf = AOUT_CHANS_2_0;
        }
        _ => {
            h.channels = 1;
            h.channels_conf = AOUT_CHANS_MONO;
        }
    }

    let layer_idx = (layer - 1) as usize;
    let max_bit_rate = BITRATES[version_index][layer_idx][14];
    h.bit_rate = BITRATES[version_index][layer_idx][bitrate_index];
    h.sample_rate = SAMPLERATES[version_index][samplerate_index];

    if b_mpeg_2_5 != 0 {
        h.sample_rate /= 2;
    }

    let sr = h.sample_rate as u32;
    let br = h.bit_rate as u32;
    let max_br = max_bit_rate as u32;

    match h.layer {
        1 => {
            h.frame_size = (12_000 * br / sr + padding) * 4;
            h.max_frame_size = (12_000 * max_br / sr + 1) * 4;
            h.samples_per_frame = 384;
        }
        2 => {
            h.frame_size = 144_000 * br / sr + padding;
            h.max_frame_size = 144_000 * max_br / sr + 1;
            h.samples_per_frame = 1152;
        }
        3 => {
            let factor = if version_index != 0 { 72_000 } else { 144_000 };
            h.frame_size = factor * br / sr + padding;
            h.max_frame_size = factor * max_br / sr + 1;
            h.samples_per_frame = if version_index != 0 { 576 } else { 1152 };
        }
        _ => return Err(VlcError::Generic("invalid MPEG layer".into())),
    }

    if h.bit_rate == 0 {
        h.max_frame_size *= 2;
    }

    Ok(h)
}

pub fn mpga_get_cbr_seekpoint(
    mpgah: &MpgaFrameHeader,
    xing: &XingInfo,
    seekablesize: u64,
    pos: f64,
) -> Option<(VlcTick, u64)> {
    if xing.infotag != VlcFourcc(0)
        && xing.infotag != FOURCC_INFO
        && xing.brmode != XingBrMode::Cbr
        && xing.brmode != XingBrMode::Cbr2Pass
    {
        return None;
    }

    if mpgah.sample_rate == 0 || mpgah.samples_per_frame == 0 || mpgah.frame_size == 0 {
        return None;
    }

    let total_frames: u64 = if xing.frames != 0 {
        xing.frames as u64
    } else {
        seekablesize / mpgah.frame_size as u64
    };

    let frame = (total_frames as f64 * pos.max(0.0)) as u64;
    let offset = frame.saturating_mul(mpgah.frame_size as u64);
    let time = vlc_tick_from_samples(
        frame.saturating_mul(mpgah.samples_per_frame as u64),
        mpgah.sample_rate as u32,
    ) + VLC_TICK_0;

    Some((time, offset))
}

pub fn seek_by_pos_using_xing_toc(
    mpgah: &MpgaFrameHeader,
    xing: &XingInfo,
    pos: f64,
) -> Option<(VlcTick, u64)> {
    if xing.toc[XING_TOC_COUNTBYTES - 1] == 0
        || mpgah.sample_rate == 0
        || mpgah.samples_per_frame == 0
    {
        return None;
    }

    let raw = (pos * XING_TOC_COUNTBYTES as f64) as isize;
    let syncentry = raw.clamp(0, (XING_TOC_COUNTBYTES - 1) as isize) as usize;
    let syncframe = (syncentry as u64 * xing.frames as u64) / XING_TOC_COUNTBYTES as u64;

    let time = vlc_tick_from_samples(
        syncframe.saturating_mul(mpgah.samples_per_frame as u64),
        mpgah.sample_rate as u32,
    ) + VLC_TICK_0;
    let offset = (xing.toc[syncentry] as u64 * xing.bytes as u64) / 256;

    Some((time, offset))
}

pub fn seek_by_time_using_xing_toc(
    mpgah: &MpgaFrameHeader,
    xing: &XingInfo,
    time: VlcTick,
) -> Option<(VlcTick, u64)> {
    if mpgah.sample_rate == 0
        || mpgah.samples_per_frame == 0
        || xing.frames == 0
        || time < VLC_TICK_0
    {
        return None;
    }

    let sample = samples_from_vlc_tick(time - VLC_TICK_0, mpgah.sample_rate as u32);
    let total_samples = mpgah.samples_per_frame as u64 * xing.frames as u64;
    if total_samples == 0 {
        return None;
    }

    seek_by_pos_using_xing_toc(mpgah, xing, sample as f64 / total_samples as f64)
}

pub fn mpga_seek(
    mpgah: &MpgaFrameHeader,
    xing: &XingInfo,
    seekablesize: u64,
    pos: f64,
    time_hint: VlcTick,
) -> Option<(VlcTick, u64)> {
    if pos >= 0.0 {
        if let Some(res) = mpga_get_cbr_seekpoint(mpgah, xing, seekablesize, pos) {
            return Some(res);
        }
    }

    if time_hint != VLC_TICK_INVALID {
        if let Some(res) = seek_by_time_using_xing_toc(mpgah, xing, time_hint) {
            return Some(res);
        }
    }

    seek_by_pos_using_xing_toc(mpgah, xing, pos)
}

// ============================================================================
// A52 / E-AC-3 Header Parser (from packetizer/a52.h)
// ============================================================================

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct A52Header {
    pub b_eac3: bool,
    pub channels: u32,
    pub channels_conf: u32,
    pub chan_mode: u16,
    pub rate: u32,
    pub bitrate: u32,
    pub size: u32,
    pub samples: u32,
    pub blocks_per_sync_frame: u8,
}

pub fn vlc_a52_header_parse(buf: &[u8]) -> VlcResult<A52Header> {
    const ACMOD_MASKS: [u32; 8] = [
        AOUT_CHANS_2_0,
        AOUT_CHAN_CENTER,
        AOUT_CHANS_2_0,
        AOUT_CHANS_3_0,
        AOUT_CHANS_3_0_BACK,
        AOUT_CHANS_4_0_BACK,
        AOUT_CHANS_4_0,
        AOUT_CHANS_5_0,
    ];
    const FSCOD_SAMPLERATES: [u32; 3] = [48000, 44100, 32000];

    if buf.len() < VLC_A52_MIN_HEADER_SIZE {
        return Err(VlcError::Generic("A52 header too short".into()));
    }
    if buf[0] != 0x0b || buf[1] != 0x77 {
        return Err(VlcError::Generic("missing A52 syncword".into()));
    }

    let bsid = buf[5] >> 3;
    if bsid <= 10 {
        parse_ac3_header(buf, &ACMOD_MASKS, &FSCOD_SAMPLERATES)
    } else if bsid <= 16 {
        parse_eac3_header(buf, &ACMOD_MASKS, &FSCOD_SAMPLERATES)
    } else {
        Err(VlcError::Generic("unsupported A52 bsid".into()))
    }
}

fn parse_ac3_header(
    buf: &[u8],
    acmod_masks: &[u32; 8],
    fscod_samplerates: &[u32; 3],
) -> VlcResult<A52Header> {
    const FRMSIZCOD_SIZES: [[u16; 3]; 38] = [
        [96, 69, 64],
        [96, 70, 64],
        [120, 87, 80],
        [120, 88, 80],
        [144, 104, 96],
        [144, 105, 96],
        [168, 121, 112],
        [168, 122, 112],
        [192, 139, 128],
        [192, 140, 128],
        [240, 174, 160],
        [240, 175, 160],
        [288, 208, 192],
        [288, 209, 192],
        [336, 243, 224],
        [336, 244, 224],
        [384, 278, 256],
        [384, 279, 256],
        [480, 348, 320],
        [480, 349, 320],
        [576, 417, 384],
        [576, 418, 384],
        [672, 487, 448],
        [672, 488, 448],
        [768, 557, 512],
        [768, 558, 512],
        [960, 696, 640],
        [960, 697, 640],
        [1152, 835, 768],
        [1152, 836, 768],
        [1344, 975, 896],
        [1344, 976, 896],
        [1536, 1114, 1024],
        [1536, 1115, 1024],
        [1728, 1253, 1152],
        [1728, 1254, 1152],
        [1920, 1393, 1280],
        [1920, 1394, 1280],
    ];
    const FRMSIZCOD_BITRATES: [u32; 19] = [
        32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384, 448, 512, 576, 640,
    ];

    let mut s = BitReader::from_slice(&buf[4..VLC_A52_MIN_HEADER_SIZE]);
    let fscod = s.read(2) as usize;
    if fscod == 3 {
        return Err(VlcError::Generic("invalid AC3 fscod".into()));
    }
    let frmsizcod = s.read(6) as usize;
    if frmsizcod >= 38 {
        return Err(VlcError::Generic("invalid AC3 frmsizcod".into()));
    }
    let bsid = s.read(5) as u8;
    let bsmod = s.read(3) as u8;
    let acmod = s.read(3) as usize;
    if (acmod & 0x1) != 0 && acmod != 0x1 {
        s.skip(2);
    }
    if (acmod & 0x4) != 0 {
        s.skip(2);
    }
    let dsurmod = if acmod == 0x2 { s.read(2) as u8 } else { 0 };
    let lfeon = s.read1() != 0;

    let mut channels_conf = acmod_masks[acmod];
    let mut chan_mode = 0u16;
    if dsurmod == 2 {
        chan_mode |= AOUT_CHANMODE_DOLBYSTEREO;
    }
    if acmod == 0 {
        chan_mode |= AOUT_CHANMODE_DUALMONO;
    }
    if bsmod == 7 && acmod >= 3 {
        chan_mode |= AOUT_CHANMODE_KARAOKE;
    }
    if lfeon {
        channels_conf |= AOUT_CHAN_LFE;
    }

    let rate_shift = bsid.clamp(8, 11) - 8;
    let bitrate = (FRMSIZCOD_BITRATES[frmsizcod >> 1] * 1000) >> rate_shift;
    let rate = fscod_samplerates[fscod] >> rate_shift;
    let size = (FRMSIZCOD_SIZES[frmsizcod][2 - fscod] as u32) * 2;
    let blocks_per_sync_frame = 6;

    Ok(A52Header {
        b_eac3: false,
        channels: channels_conf.count_ones(),
        channels_conf,
        chan_mode,
        rate,
        bitrate,
        size,
        samples: blocks_per_sync_frame as u32 * 256,
        blocks_per_sync_frame,
    })
}

fn parse_eac3_header(
    buf: &[u8],
    acmod_masks: &[u32; 8],
    fscod_samplerates: &[u32; 3],
) -> VlcResult<A52Header> {
    let mut s = BitReader::from_slice(&buf[2..VLC_A52_MIN_HEADER_SIZE]);
    let _strmtyp = s.read(2);
    let _substreamid = s.read(3);
    let frmsiz = s.read(11);
    if frmsiz < 2 {
        return Err(VlcError::Generic("invalid E-AC3 frmsiz".into()));
    }

    let fscod = s.read(2) as usize;
    let (rate, blocks_per_sync_frame) = if fscod == 0x03 {
        let fscod2 = s.read(2) as usize;
        if fscod2 == 0x03 {
            return Err(VlcError::Generic("invalid E-AC3 fscod2".into()));
        }
        (fscod_samplerates[fscod2] / 2, 6u8)
    } else {
        const NUMBLKSCOD: [u8; 4] = [1, 2, 3, 6];
        let numblkscod = s.read(2) as usize;
        (fscod_samplerates[fscod], NUMBLKSCOD[numblkscod])
    };

    let acmod = s.read(3) as usize;
    let lfeon = s.read1() != 0;
    let _bsid = s.read(5);

    let mut channels_conf = acmod_masks[acmod];
    let mut chan_mode = 0u16;
    if acmod == 0 {
        chan_mode |= AOUT_CHANMODE_DUALMONO;
    }
    if lfeon {
        channels_conf |= AOUT_CHAN_LFE;
    }
    let size = 2 * (frmsiz + 1);
    let samples = blocks_per_sync_frame as u32 * 256;
    let bitrate = if samples > 0 {
        (8 * size as u64 * rate as u64 / samples as u64) as u32
    } else {
        0
    };

    Ok(A52Header {
        b_eac3: true,
        channels: channels_conf.count_ones(),
        channels_conf,
        chan_mode,
        rate,
        bitrate,
        size,
        samples,
        blocks_per_sync_frame,
    })
}

// ============================================================================
// DTS Header Parser (from packetizer/dts_header.c)
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum DtsSyncword {
    #[default]
    None,
    CoreBe,
    CoreLe,
    Core14BitsBe,
    Core14BitsLe,
    Substream,
    SubstreamLbr,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DtsHeader {
    pub syncword: DtsSyncword,
    pub rate: u32,
    pub bitrate: u32,
    pub frame_size: u32,
    pub frame_length: u32,
    pub substream_header_size: u32,
    pub physical_channels: u32,
    pub chan_mode: u16,
}

fn dts_get_syncword(buf: &[u8]) -> DtsSyncword {
    if buf.len() < 6 {
        return DtsSyncword::None;
    }
    if &buf[..4] == b"\x7F\xFE\x80\x01" {
        DtsSyncword::CoreBe
    } else if &buf[..4] == b"\xFE\x7F\x01\x80" {
        DtsSyncword::CoreLe
    } else if &buf[..4] == b"\x64\x58\x20\x25" {
        DtsSyncword::Substream
    } else if &buf[..4] == b"\x1F\xFF\xE8\x00" && buf[4] == 0x07 && (buf[5] & 0xf0) == 0xf0 {
        DtsSyncword::Core14BitsBe
    } else if &buf[..4] == b"\xFF\x1F\x00\xE8" && (buf[4] & 0xf0) == 0xf0 && buf[5] == 0x07 {
        DtsSyncword::Core14BitsLe
    } else if &buf[..4] == b"\x0A\x80\x19\x21" {
        DtsSyncword::SubstreamLbr
    } else {
        DtsSyncword::None
    }
}

fn buf_14_to_16(src: &[u8], in_le: bool) -> Vec<u8> {
    let mut dst = vec![0u8; src.len()];
    let mut cur: u8 = 0;
    let mut bits_out: usize = 0;
    let mut out_idx: usize = 0;
    let le_off: usize = usize::from(in_le);

    for i in 0..src.len() {
        let (mut tmp, mut bits_in): (u8, usize) = if i % 2 == 1 {
            let idx = i - le_off;
            (src[idx], 8)
        } else {
            let idx = i + le_off;
            if idx >= src.len() {
                break;
            }
            (src[idx] & 0x3F, 6)
        };

        if bits_out < 8 {
            let need = (8 - bits_out).min(bits_in);
            cur <<= need;
            cur |= tmp >> (bits_in - need);
            let shift = 8 - bits_in + need;
            tmp = tmp.wrapping_shl(shift as u32).wrapping_shr(shift as u32);
            bits_in -= need;
            bits_out += need;
        }

        if bits_out == 8 && out_idx < dst.len() {
            dst[out_idx] = cur;
            cur = 0;
            bits_out = 0;
            out_idx += 1;
        }

        bits_out += bits_in;
        cur <<= bits_in;
        cur |= tmp;
    }

    dst.truncate(out_idx);
    dst
}

fn dca_get_samplerate(sfreq: u8) -> u32 {
    const RATES: [u32; 16] = [
        0, 8000, 16000, 32000, 0, 0, 11025, 22050, 44100, 0, 0, 12000, 24000, 48000, 96000, 192000,
    ];
    RATES.get(sfreq as usize).copied().unwrap_or(0)
}

fn dca_get_bitrate(rate: u8) -> u32 {
    const BITRATES: [u32; 32] = [
        32_000, 56_000, 64_000, 96_000, 112_000, 128_000, 192_000, 224_000, 256_000, 320_000,
        384_000, 448_000, 512_000, 576_000, 640_000, 768_000, 896_000, 1_024_000, 1_152_000,
        1_280_000, 1_344_000, 1_408_000, 1_411_200, 1_472_000, 1_536_000, 1_920_000, 2_048_000,
        3_072_000, 3_840_000, 0, 0, 0,
    ];
    BITRATES.get(rate as usize).copied().unwrap_or(0)
}

fn dca_get_channels(amode: u8, lfe: bool, chan_mode: &mut u16) -> u32 {
    let mut chans = match amode {
        0x0 => AOUT_CHANS_MONO,
        0x1 => {
            *chan_mode = AOUT_CHANMODE_DUALMONO;
            AOUT_CHANS_FRONT
        }
        0x2..=0x4 => AOUT_CHANS_FRONT,
        0x5 => AOUT_CHANS_3_0,
        0x6 => AOUT_CHANS_3_0_BACK,
        0x7 => AOUT_CHANS_4_0_BACK,
        0x8 => AOUT_CHANS_4_0,
        0x9 => AOUT_CHANS_5_0,
        0xA | 0xB => AOUT_CHANS_6_0,
        0xC => AOUT_CHANS_6_0_BACK,
        0xD..=0xF => AOUT_CHANS_7_0,
        _ => return 0,
    };
    if lfe {
        chans |= AOUT_CHAN_LFE;
    }
    chans
}

pub fn vlc_dts_header_parse(buf: &[u8]) -> VlcResult<DtsHeader> {
    if buf.len() < VLC_DTS_HEADER_SIZE {
        return Err(VlcError::Generic("DTS header too short".into()));
    }
    let syncword = dts_get_syncword(buf);
    match syncword {
        DtsSyncword::None => Err(VlcError::Generic("no DTS syncword".into())),
        DtsSyncword::CoreLe => {
            let conv = swab_bytes(&buf[..VLC_DTS_HEADER_SIZE]);
            parse_dts_core(syncword, &conv)
        }
        DtsSyncword::CoreBe => parse_dts_core(syncword, &buf[..VLC_DTS_HEADER_SIZE]),
        DtsSyncword::Core14BitsBe | DtsSyncword::Core14BitsLe => {
            let conv = buf_14_to_16(&buf[..VLC_DTS_HEADER_SIZE], syncword == DtsSyncword::Core14BitsLe);
            parse_dts_core(syncword, &conv)
        }
        DtsSyncword::Substream => {
            let mut s = BitReader::from_slice(&buf[..VLC_DTS_HEADER_SIZE]);
            s.skip(32 + 8 + 2);
            let hdr_size_type = s.read1();
            let (hdr_size, fsize) = if hdr_size_type == 0 {
                (s.read(8), s.read(16))
            } else {
                (s.read(12), s.read(20))
            };
            Ok(DtsHeader {
                syncword,
                substream_header_size: hdr_size + 1,
                frame_size: fsize + 1,
                ..DtsHeader::default()
            })
        }
        DtsSyncword::SubstreamLbr => {
            const LBR_SAMPLERATES: [u32; 13] = [
                8000, 16000, 32000, 0, 0, 22050, 44100, 0, 0, 0, 12000, 24000, 48000,
            ];
            let mut s = BitReader::from_slice(&buf[..VLC_DTS_HEADER_SIZE]);
            s.skip(32);
            let fmt_info = s.read(8);
            if fmt_info != 0x02 {
                return Err(VlcError::Generic("invalid DTS LBR header code".into()));
            }
            let rate_idx = s.read(8) as usize;
            let rate = *LBR_SAMPLERATES
                .get(rate_idx)
                .ok_or_else(|| VlcError::Generic("invalid DTS LBR rate".into()))?;
            let frame_length = if rate < 16000 {
                1024
            } else if rate < 32000 {
                2048
            } else {
                4096
            };
            let _spkr_mask = s.read(16);
            s.skip(24);
            let ms_nybbles = s.read(8);
            s.skip(16);
            let lsw = s.read(16);
            Ok(DtsHeader {
                syncword,
                rate,
                bitrate: lsw | ((ms_nybbles & 0xF0) << 12),
                frame_size: 0,
                frame_length,
                ..DtsHeader::default()
            })
        }
    }
}

fn parse_dts_core(syncword: DtsSyncword, buf: &[u8]) -> VlcResult<DtsHeader> {
    let mut s = BitReader::from_slice(buf);
    s.skip(32 + 1 + 5 + 1);
    let nblks = s.read(7);
    if nblks < 5 {
        return Err(VlcError::Generic("invalid DTS nblks".into()));
    }
    let fsize = s.read(14);
    if fsize < 95 {
        return Err(VlcError::Generic("invalid DTS fsize".into()));
    }
    let amode = s.read(6) as u8;
    let sfreq = s.read(4) as u8;
    let rate_idx = s.read(5) as u8;
    s.skip(10);
    let lff = s.read(2);
    let lfe = lff == 1 || lff == 2;

    let rate = dca_get_samplerate(sfreq);
    let bitrate = dca_get_bitrate(rate_idx);
    let mut frame_size = fsize + 1;
    if syncword == DtsSyncword::Core14BitsLe || syncword == DtsSyncword::Core14BitsBe {
        frame_size = frame_size * 16 / 14;
    }
    let frame_length = (nblks + 1) * 32;
    let mut chan_mode = 0u16;
    let physical_channels = dca_get_channels(amode, lfe, &mut chan_mode);

    if rate == 0 || frame_size == 0 || frame_length == 0 || physical_channels == 0 {
        return Err(VlcError::Generic("incomplete DTS core header".into()));
    }

    Ok(DtsHeader {
        syncword,
        rate,
        bitrate,
        frame_size,
        frame_length,
        substream_header_size: 0,
        physical_channels,
        chan_mode,
    })
}

// ============================================================================
// ID3v2 Tag, Text, MLLT, CHAP, SYLT, USLT Parsing
// ============================================================================

#[derive(Debug, Clone, Default)]
pub struct SyncTableCtx {
    pub time: VlcTick,
    pub pos: u64,
    pub br: BitReader,
}

#[derive(Debug, Clone, Default)]
pub struct SyncTable {
    pub frames_btw_refs: u16,
    pub bytes_btw_refs: u32,
    pub ms_btw_refs: u32,
    pub bits_per_bytes_dev: u8,
    pub bits_per_ms_dev: u8,
    pub bits: Option<Vec<u8>>,
    pub current: SyncTableCtx,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Seekpoint {
    pub name: Option<String>,
    pub time_offset: VlcTick,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapEntry {
    pub offset: u32,
    pub seekpoint: Seekpoint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyltEntry {
    pub start: VlcTick,
    pub text: String,
}

#[derive(Debug, Clone, Default)]
pub struct SyltTrack {
    pub language: Option<String>,
    pub entries: Vec<SyltEntry>,
    pub current: usize,
    pub es_id: Option<EsOutId>,
}

pub fn seek_by_mllt_table(mllt: &mut SyncTable, time: &mut VlcTick) -> Option<u64> {
    let bits = mllt.bits.as_ref()?;
    let cur = &mut mllt.current;

    if *time < cur.time || !cur.br.is_initialized() {
        cur.time = 0;
        cur.pos = 0;
        cur.br = BitReader::new(bits.clone());
    }

    while !cur.br.eof() {
        let bytes_dev = cur.br.read(mllt.bits_per_bytes_dev);
        let ms_dev = cur.br.read(mllt.bits_per_ms_dev);
        if cur.br.error() {
            break;
        }
        let delta_time = vlc_tick_from_ms((mllt.ms_btw_refs + ms_dev) as i64);
        if cur.time + delta_time > *time {
            break;
        }
        cur.time += delta_time;
        cur.pos += (mllt.bytes_btw_refs + bytes_dev) as u64;
    }

    *time = cur.time;
    Some(cur.pos)
}

pub fn id3tag_read_size(buf: &[u8], syncsafe: bool) -> u32 {
    if buf.len() < 4 {
        return 0;
    }
    if !syncsafe {
        get_dwbe(&buf[..4])
    } else {
        (buf[3] as u32 & 0x7F)
            | ((buf[2] as u32 & 0x7F) << 7)
            | ((buf[1] as u32 & 0x7F) << 14)
            | ((buf[0] as u32 & 0x7F) << 21)
    }
}

pub fn id3tag_is_tag(buf: &[u8], footer: bool) -> bool {
    let magic = if footer { b"3DI" } else { b"ID3" };
    buf.len() >= 10
        && &buf[..3] == magic
        && buf[3] < 0xFF
        && buf[4] < 0xFF
        && (get_dwbe(&buf[6..10]) & 0x8080_8080) == 0
}

pub fn id3_text_conv(buf: &[u8], charset: u8) -> Option<String> {
    if buf.is_empty() || charset > ID3_ENCODING_UTF8 {
        return None;
    }
    match charset {
        ID3_ENCODING_ISO_8859_1 => {
            let trimmed = buf.split(|&b| b == 0).next().unwrap_or(buf);
            Some(trimmed.iter().map(|&b| b as char).collect())
        }
        ID3_ENCODING_UTF16 => decode_utf16_with_bom(buf),
        ID3_ENCODING_UTF16BE => decode_utf16_slice(buf, true),
        ID3_ENCODING_UTF8 => {
            let trimmed = buf.split(|&b| b == 0).next().unwrap_or(buf);
            Some(String::from_utf8_lossy(trimmed).into_owned())
        }
        _ => None,
    }
}

pub fn id3_text_convert(buf: &[u8]) -> Option<String> {
    if buf.is_empty() {
        return None;
    }
    id3_text_conv(&buf[1..], buf[0])
}

fn decode_utf16_with_bom(buf: &[u8]) -> Option<String> {
    if buf.len() >= 2 && buf[0] == 0xFE && buf[1] == 0xFF {
        decode_utf16_slice(&buf[2..], true)
    } else if buf.len() >= 2 && buf[0] == 0xFF && buf[1] == 0xFE {
        decode_utf16_slice(&buf[2..], false)
    } else {
        decode_utf16_slice(buf, false)
    }
}

fn decode_utf16_slice(buf: &[u8], big_endian: bool) -> Option<String> {
    let mut units = Vec::with_capacity(buf.len() / 2);
    let mut i = 0;
    while i + 1 < buf.len() {
        let u = if big_endian {
            u16::from_be_bytes([buf[i], buf[i + 1]])
        } else {
            u16::from_le_bytes([buf[i], buf[i + 1]])
        };
        if u == 0 {
            break;
        }
        units.push(u);
        i += 2;
    }
    Some(
        char::decode_utf16(units)
            .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect(),
    )
}

pub fn id3_handle_tag(payload: &[u8], tag: VlcFourcc, meta: &mut VlcMeta) {
    let tag_bytes = tag.to_bytes();
    if tag == FOURCC_TXXX {
        if payload.len() < 2 {
            return;
        }
        let encoding = payload[0];
        let body = &payload[1..];
        let sep = if encoding == ID3_ENCODING_UTF16 || encoding == ID3_ENCODING_UTF16BE {
            body.chunks_exact(2)
                .position(|c| c == [0, 0])
                .map(|idx| idx * 2)
        } else {
            body.iter().position(|&b| b == 0)
        };
        if let Some(pos) = sep {
            let term = if encoding == ID3_ENCODING_UTF16 || encoding == ID3_ENCODING_UTF16BE {
                2
            } else {
                1
            };
            if let (Some(key), Some(val)) = (
                id3_text_conv(&body[..pos], encoding),
                id3_text_conv(&body[pos + term..], encoding),
            ) {
                if !key.is_empty() {
                    meta.set(key, val);
                }
            }
        }
    } else if tag_bytes[0] == b'T' && payload.len() >= 2 {
        if let Some(val) = id3_text_convert(payload) {
            let key = match &tag_bytes {
                b"TIT2" => "title",
                b"TPE1" => "artist",
                b"TALB" => "album",
                b"TCON" => "genre",
                b"TYER" | b"TDRC" => "date",
                b"TRCK" => "track_number",
                _ => return,
            };
            meta.set(key, val);
        }
    }
}

pub fn id3tag_parse<F>(peek: &[u8], mut callback: F) -> usize
where
    F: FnMut(VlcFourcc, &[u8]) -> VlcResult<()>,
{
    if !id3tag_is_tag(peek, false) {
        return 0;
    }

    let id3_size = id3tag_read_size(&peek[6..10], true) as usize;
    if id3_size > peek.len() - 10 {
        return 0;
    }

    let mut total_size = id3_size + 10;
    if peek.len() > total_size && id3tag_is_tag(&peek[total_size..], true) {
        total_size += 10;
    }

    let id3_major = peek[3];
    let id3_flags = peek[5];
    let mut frame = &peek[10..10 + id3_size];

    if (id3_major == 3 || id3_major == 4) && (id3_flags & 0x40) != 0 {
        if frame.len() < 6 {
            return 0;
        }
        let mut exthdr = id3tag_read_size(frame, true) as usize;
        if id3_major == 3 {
            if exthdr != 6 && exthdr != 10 {
                return 0;
            }
            exthdr += 4;
        }
        if frame.len() < exthdr {
            return 0;
        }
        frame = &frame[exthdr..];
    }

    while frame.len() > 10 {
        let tagname = VlcFourcc::from_bytes([frame[0], frame[1], frame[2], frame[3]]);
        let framesize = id3tag_read_size(&frame[4..8], id3_major != 3) as usize;
        if framesize > frame.len() - 10 {
            break;
        }
        if framesize != 0 && callback(tagname, &frame[10..10 + framesize]).is_err() {
            break;
        }
        frame = &frame[10 + framesize..];
    }

    total_size
}

fn find_null_terminated_descriptor(buf: &[u8], utf16: bool) -> Option<usize> {
    if utf16 {
        let mut i = 0;
        while i + 1 < buf.len() {
            if buf[i] == 0 && buf[i + 1] == 0 {
                return Some(i + 2);
            }
            i += 2;
        }
        None
    } else {
        buf.iter().position(|&b| b == 0).map(|pos| pos + 1)
    }
}

// ============================================================================
// Codec Probing & Header Verification
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum EsCodecKind {
    Mp4a,
    Mpga,
    A52,
    Eac3,
    Dts,
    Mlp,
    TrueHd,
    Mp4v,
}

#[derive(Debug, Copy, Clone)]
pub struct CodecDescriptor {
    pub kind: EsCodecKind,
    pub codec: VlcFourcc,
    pub use_word: bool,
    pub name: &'static str,
}

pub const AUDIO_CODECS: [CodecDescriptor; 7] = [
    CodecDescriptor {
        kind: EsCodecKind::Mp4a,
        codec: VLC_CODEC_MP4A,
        use_word: false,
        name: "mp4 audio",
    },
    CodecDescriptor {
        kind: EsCodecKind::Mpga,
        codec: VLC_CODEC_MPGA,
        use_word: false,
        name: "mpeg audio",
    },
    CodecDescriptor {
        kind: EsCodecKind::A52,
        codec: VLC_CODEC_A52,
        use_word: true,
        name: "a52 audio",
    },
    CodecDescriptor {
        kind: EsCodecKind::Eac3,
        codec: VLC_CODEC_EAC3,
        use_word: true,
        name: "eac3 audio",
    },
    CodecDescriptor {
        kind: EsCodecKind::Dts,
        codec: VLC_CODEC_DTS,
        use_word: false,
        name: "dts audio",
    },
    CodecDescriptor {
        kind: EsCodecKind::Mlp,
        codec: VLC_CODEC_MLP,
        use_word: false,
        name: "mlp audio",
    },
    CodecDescriptor {
        kind: EsCodecKind::TrueHd,
        codec: VLC_CODEC_TRUEHD,
        use_word: false,
        name: "TrueHD audio",
    },
];

pub const CODEC_M4V: CodecDescriptor = CodecDescriptor {
    kind: EsCodecKind::Mp4v,
    codec: VLC_CODEC_MP4V,
    use_word: false,
    name: "mp4 video",
};

/// Checks WAVE fmt body for `WAVE_FORMAT_PCM` stereo 44100 Hz (`GenericFormatCheck`).
pub fn generic_format_check(format: u16, head: &[u8]) -> VlcResult<()> {
    if format == WAVE_FORMAT_PCM {
        if head.len() < 6 {
            return Err(VlcError::Generic("WAVE fmt header too short".into()));
        }
        if get_wle(&head[0..2]) != 2 {
            return Err(VlcError::Generic("expected 2 channels in WAVE PCM".into()));
        }
        if get_dwle(&head[2..6]) != 44100 {
            return Err(VlcError::Generic("expected 44100 Hz in WAVE PCM".into()));
        }
    }
    Ok(())
}

/// Skips RIFF/WAVE header if present and validates `wFormatTag` against `allowed_twocc`.
pub fn wav_skip_header(
    stream: &mut dyn EsStream,
    allowed_twocc: &[u16],
    format_check: Option<fn(u16, &[u8]) -> VlcResult<()>>,
) -> VlcResult<u64> {
    let peek = stream.peek(12 + 8)?;
    if peek.len() != 12 + 8 {
        return Ok(0);
    }
    if &peek[0..4] != b"RIFF" || &peek[8..12] != b"WAVE" {
        return Ok(0);
    }

    let mut i_peek = 12 + 8;
    loop {
        let cur = stream.peek(i_peek)?;
        if cur.len() < i_peek {
            return Err(VlcError::Generic("truncated WAV header".into()));
        }
        if &cur[i_peek - 8..i_peek - 4] == b"fmt " {
            break;
        }
        let len = get_dwle(&cur[i_peek - 4..i_peek]) as usize;
        if len > WAV_PROBE_SIZE || i_peek + len > WAV_PROBE_SIZE {
            return Err(VlcError::Generic("WAV chunk exceeds probe limit".into()));
        }
        i_peek += len + 8;
    }

    let fmt_len = {
        let cur = stream.peek(i_peek)?;
        if cur.len() < i_peek {
            return Err(VlcError::Generic("truncated WAV fmt chunk".into()));
        }
        get_dwle(&cur[i_peek - 4..i_peek]) as usize
    };
    if fmt_len > WAV_PROBE_SIZE || fmt_len < 8 {
        return Err(VlcError::Generic("invalid WAV fmt chunk length".into()));
    }

    i_peek += fmt_len + 8;
    let cur = stream.peek(i_peek)?;
    if cur.len() < i_peek {
        return Err(VlcError::Generic("truncated WAV fmt payload".into()));
    }
    let twocc_off = i_peek - fmt_len - 8;
    let twocc = get_wle(&cur[twocc_off..twocc_off + 2]);
    if !allowed_twocc.contains(&twocc) {
        return Err(VlcError::Generic("unsupported WAVE format tag".into()));
    }
    if let Some(check) = format_check {
        check(twocc, &cur[twocc_off + 2..])?;
    }

    loop {
        let cur = stream.peek(i_peek)?;
        if cur.len() < i_peek {
            return Err(VlcError::Generic("truncated WAV data chunk".into()));
        }
        if &cur[i_peek - 8..i_peek - 4] == b"data" {
            break;
        }
        let len = get_dwle(&cur[i_peek - 4..i_peek]) as usize;
        if len > WAV_PROBE_SIZE || i_peek + len > WAV_PROBE_SIZE {
            return Err(VlcError::Generic("WAV chunk exceeds probe limit".into()));
        }
        i_peek += len + 8;
    }

    Ok(i_peek as u64)
}

#[allow(clippy::too_many_arguments)]
pub fn generic_probe<F>(
    stream: &mut dyn EsStream,
    forced_names: &[&str],
    check_fn: F,
    check_size: usize,
    base_probing: usize,
    wav_extra_probing: usize,
    use_word: bool,
    allowed_twocc: &[u16],
    format_check: Option<fn(u16, &[u8]) -> VlcResult<()>>,
) -> VlcResult<u64>
where
    F: Fn(&[u8], Option<&mut u32>) -> VlcResult<usize>,
{
    let forced_demux = forced_names.iter().any(|name| stream.is_forced(name));
    let offset = stream.tell();

    let mut skip = match wav_skip_header(stream, allowed_twocc, format_check) {
        Ok(s) => s as usize,
        Err(e) => {
            if !forced_demux {
                return Err(e);
            }
            0
        }
    };
    let b_wav = skip > 0;

    let probe_len =
        skip + check_size + base_probing + if b_wav { wav_extra_probing } else { 0 };
    let peek = stream.peek(probe_len)?;
    if peek.len() < skip + check_size {
        return Err(VlcError::Generic("not enough bytes to probe ES".into()));
    }

    loop {
        if skip + check_size > peek.len() {
            if !forced_demux {
                return Err(VlcError::Generic("ES sync not found in probe window".into()));
            }
            break;
        }
        let mut samples = 0u32;
        if let Ok(mut frame_size) = check_fn(&peek[skip..], Some(&mut samples)) {
            if frame_size == 0 || skip == 0 {
                break;
            }
            let mut ok = false;
            let tries = 1 + usize::from(b_wav);
            for t in 0..tries {
                if t == 1 {
                    if samples == 0 {
                        break;
                    }
                    frame_size = samples as usize * 2 * 2;
                }
                if skip + check_size + frame_size <= peek.len()
                    && check_fn(&peek[skip + frame_size..], None).is_ok()
                {
                    ok = true;
                    break;
                }
            }
            if ok {
                break;
            }
        }
        if use_word {
            skip += if (offset + skip as u64) % 2 == 0 {
                2
            } else {
                1
            };
        } else {
            skip += 1;
        }
        if !b_wav && !forced_demux {
            return Err(VlcError::Generic("ES sync not found at start".into()));
        }
    }

    Ok(offset + skip as u64)
}

pub fn a52_check_sync(
    peek: &[u8],
    big_endian: &mut bool,
    samples: Option<&mut u32>,
    eac3: bool,
) -> VlcResult<usize> {
    if peek.len() < VLC_A52_MIN_HEADER_SIZE {
        return Err(VlcError::Generic("A52 probe buffer too short".into()));
    }
    *big_endian = peek[0] == 0x0b && peek[1] == 0x77;
    let swapped;
    let slice = if *big_endian {
        &peek[..VLC_A52_MIN_HEADER_SIZE]
    } else {
        swapped = swab_bytes(&peek[..VLC_A52_MIN_HEADER_SIZE]);
        &swapped
    };

    let header = vlc_a52_header_parse(slice)?;
    if header.b_eac3 != eac3 {
        return Err(VlcError::Generic("AC3/E-AC3 mismatch".into()));
    }
    if let Some(s) = samples {
        *s = header.samples;
    }
    Ok(header.size as usize)
}

pub fn dts_check_sync(peek: &[u8], samples: Option<&mut u32>) -> VlcResult<usize> {
    let dts = vlc_dts_header_parse(peek)?;
    if dts.frame_size > 0 && dts.frame_size <= 8192 {
        if let Some(s) = samples {
            *s = dts.frame_length;
        }
        Ok(dts.frame_size as usize)
    } else {
        Err(VlcError::Generic("invalid DTS frame size".into()))
    }
}

pub fn mlp_check_sync(peek: &[u8], _samples: Option<&mut u32>) -> VlcResult<usize> {
    if peek.len() < 8 {
        return Err(VlcError::Generic("MLP probe buffer too short".into()));
    }
    if peek[4] == 0xf8 && peek[5] == 0x72 && peek[6] == 0x6f && peek[7] == 0xbb {
        Ok(0)
    } else {
        Err(VlcError::Generic("no MLP sync".into()))
    }
}

pub fn thd_check_sync(peek: &[u8], _samples: Option<&mut u32>) -> VlcResult<usize> {
    if peek.len() < 8 {
        return Err(VlcError::Generic("TrueHD probe buffer too short".into()));
    }
    if peek[4] == 0xf8 && peek[5] == 0x72 && peek[6] == 0x6f && peek[7] == 0xba {
        Ok(0)
    } else {
        Err(VlcError::Generic("no TrueHD sync".into()))
    }
}

pub fn mpga_probe(stream: &mut dyn EsStream) -> VlcResult<u64> {
    const TWOCC: [u16; 2] = [WAVE_FORMAT_MPEG, WAVE_FORMAT_MPEGLAYER3];
    let forced = stream.path_extension() == Some(".mp3");
    let forced_demux = stream.is_forced("mp3") || stream.is_forced("mpga");
    let offset = stream.tell();

    let mut skip = wav_skip_header(stream, &TWOCC, None)? as usize;
    let peek_head = stream.peek(skip + 4)?;
    if peek_head.len() < skip + 4 {
        return Err(VlcError::Generic("MPGA stream too short".into()));
    }

    if !mpga_check_sync(&peek_head[skip..]) {
        if !forced_demux && !forced {
            return Err(VlcError::Generic("no MPGA sync".into()));
        }
        let peek_scan = stream.peek(skip + 8096)?;
        let mut ok = false;
        while skip + 4 < peek_scan.len() {
            if mpga_check_sync(&peek_scan[skip..]) {
                ok = true;
                break;
            }
            skip += 1;
        }
        if !ok && !forced_demux {
            return Err(VlcError::Generic("no MPGA sync found in scan window".into()));
        }
    }

    Ok(offset + skip as u64)
}

pub fn aac_probe(stream: &mut dyn EsStream) -> VlcResult<u64> {
    let forced =
        stream.path_extension() == Some(".aac") || stream.path_extension() == Some(".aacp");
    let forced_demux =
        stream.is_forced("m4a") || stream.is_forced("aac") || stream.is_forced("mp4a");
    if !forced_demux && !forced {
        return Err(VlcError::Generic("not an AAC stream".into()));
    }

    let offset = stream.tell();
    let peek = stream.peek(10)?;
    if peek.len() < 10 {
        return Err(VlcError::Generic("AAC stream too short".into()));
    }
    if &peek[..4] == b"ADIF" {
        return Err(VlcError::Unsupported("ADIF AAC format not supported".into()));
    }
    Ok(offset)
}

pub fn a52_probe(stream: &mut dyn EsStream) -> VlcResult<u64> {
    const NAMES: [&str; 2] = ["a52", "ac3"];
    const TWOCC: [u16; 2] = [WAVE_FORMAT_PCM, WAVE_FORMAT_A52];
    generic_probe(
        stream,
        &NAMES,
        |buf, samples| {
            let mut dummy = false;
            a52_check_sync(buf, &mut dummy, samples, false)
        },
        VLC_A52_MIN_HEADER_SIZE,
        1920 + VLC_A52_MIN_HEADER_SIZE + 1,
        WAV_EXTRA_PROBE_SIZE,
        true,
        &TWOCC,
        Some(generic_format_check),
    )
}

pub fn ea52_probe(stream: &mut dyn EsStream) -> VlcResult<u64> {
    const NAMES: [&str; 1] = ["eac3"];
    const TWOCC: [u16; 2] = [WAVE_FORMAT_PCM, WAVE_FORMAT_A52];
    generic_probe(
        stream,
        &NAMES,
        |buf, samples| {
            let mut dummy = false;
            a52_check_sync(buf, &mut dummy, samples, true)
        },
        VLC_A52_MIN_HEADER_SIZE,
        1920 + VLC_A52_MIN_HEADER_SIZE + 1,
        WAV_EXTRA_PROBE_SIZE,
        true,
        &TWOCC,
        Some(generic_format_check),
    )
}

pub fn dts_probe(stream: &mut dyn EsStream) -> VlcResult<u64> {
    const NAMES: [&str; 1] = ["dts"];
    const TWOCC: [u16; 2] = [WAVE_FORMAT_PCM, WAVE_FORMAT_DTSINC_DTS];
    generic_probe(
        stream,
        &NAMES,
        dts_check_sync,
        VLC_DTS_HEADER_SIZE,
        16384 + VLC_DTS_HEADER_SIZE + 1,
        WAV_EXTRA_PROBE_SIZE,
        false,
        &TWOCC,
        None,
    )
}

pub fn mlp_probe(stream: &mut dyn EsStream) -> VlcResult<u64> {
    const NAMES: [&str; 1] = ["mlp"];
    const TWOCC: [u16; 1] = [WAVE_FORMAT_PCM];
    generic_probe(
        stream,
        &NAMES,
        mlp_check_sync,
        4 + 28 + 16 * 4,
        BASE_PROBE_SIZE,
        WAV_EXTRA_PROBE_SIZE,
        false,
        &TWOCC,
        Some(generic_format_check),
    )
}

pub fn thd_probe(stream: &mut dyn EsStream) -> VlcResult<u64> {
    const NAMES: [&str; 1] = ["thd"];
    const TWOCC: [u16; 1] = [WAVE_FORMAT_PCM];
    generic_probe(
        stream,
        &NAMES,
        thd_check_sync,
        4 + 28 + 16 * 4,
        BASE_PROBE_SIZE,
        WAV_EXTRA_PROBE_SIZE,
        false,
        &TWOCC,
        Some(generic_format_check),
    )
}

// ============================================================================
// Demux Control Queries & Status
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
pub struct TitleInfo {
    pub seekpoints: Vec<Seekpoint>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DemuxQuery {
    HasUnsupportedMeta,
    GetMeta,
    GetTime,
    GetLength,
    SetTime(VlcTick),
    SetPosition(f64),
    GetTitleInfo,
    GetTitle,
    GetSeekpoint,
    SetTitle(usize),
    SetSeekpoint(usize),
    TestAndClearFlags(u32),
}

#[derive(Debug, Clone, PartialEq)]
pub enum DemuxControlResponse {
    Bool(bool),
    Meta(VlcMeta),
    Time(VlcTick),
    Length(VlcTick),
    TitleInfo(Vec<TitleInfo>),
    Index(usize),
    Flags(u32),
    Ack,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Ok,
    Eof,
}

// ============================================================================
// Main ES Demuxer State Machine (`demux_sys_t`)
// ============================================================================

pub struct EsDemuxer {
    pub codec: CodecDescriptor,
    pub original_fourcc: VlcFourcc,
    pub es_id: Option<EsOutId>,

    pub start: bool,
    pub packetizer: Box<dyn EsPacketizer>,
    pub packetized_data: VecDeque<VlcFrame>,

    pub pts: VlcTick,
    pub time_offset: VlcTick,
    pub bytes: u64,

    pub big_endian: bool,
    pub estimate_bitrate: bool,
    pub bitrate: u32,
    pub duration: VlcTick,

    pub initial_sync_failed: bool,
    pub packet_size: usize,

    pub stream_offset: u64,
    pub demux_flags: u32,
    pub fps: f32,

    pub mpgah: MpgaFrameHeader,
    pub xing: XingInfo,
    pub audio_replay_gain: AudioReplayGain,
    pub mllt: SyncTable,

    pub chapters: Vec<ChapEntry>,
    pub chapter_current: usize,

    pub sylt_tracks: Vec<SyltTrack>,
    pub sylt_meta_sent: bool,

    pub meta: Option<VlcMeta>,
    pub warnings: Vec<String>,
}

impl EsDemuxer {
    /// Probes an audio ES stream and opens the demuxer (`OpenAudio`).
    pub fn open_audio(
        stream: &mut dyn EsStream,
        out: &mut dyn EsOut,
        packetizer_factory: fn(EsFormat) -> Box<dyn EsPacketizer>,
    ) -> VlcResult<Self> {
        for codec in AUDIO_CODECS {
            let probe_res = match codec.kind {
                EsCodecKind::Mp4a => aac_probe(stream),
                EsCodecKind::Mpga => mpga_probe(stream),
                EsCodecKind::A52 => a52_probe(stream),
                EsCodecKind::Eac3 => ea52_probe(stream),
                EsCodecKind::Dts => dts_probe(stream),
                EsCodecKind::Mlp => mlp_probe(stream),
                EsCodecKind::TrueHd => thd_probe(stream),
                EsCodecKind::Mp4v => continue,
            };
            if let Ok(offset) = probe_res {
                return Self::open_common(
                    stream,
                    out,
                    EsCategory::Audio,
                    codec,
                    offset,
                    packetizer_factory,
                );
            }
        }
        Err(VlcError::Unsupported("no matching ES audio codec".into()))
    }

    /// Probes an MPEG-4 video ES stream and opens the demuxer (`OpenVideo`).
    pub fn open_video(
        stream: &mut dyn EsStream,
        out: &mut dyn EsOut,
        packetizer_factory: fn(EsFormat) -> Box<dyn EsPacketizer>,
    ) -> VlcResult<Self> {
        let m4v_ext = stream.path_extension() == Some(".m4v");
        let re4_ext = !m4v_ext && stream.path_extension() == Some(".re4");
        let m4v_forced = stream.is_forced("m4v") || stream.is_forced("mp4v");

        if !m4v_ext && !m4v_forced && !re4_ext {
            return Err(VlcError::Unsupported("not an MPEG-4 video ES".into()));
        }

        let off: usize = if re4_ext { 220 } else { 0 };
        let peek = stream.peek(off + 4)?;
        if peek.len() < off + 4 {
            return Err(VlcError::Generic("video ES stream too short".into()));
        }

        let mut warnings = Vec::new();
        if peek[off] != 0x00 || peek[off + 1] != 0x00 || peek[off + 2] != 0x01 {
            if !m4v_forced {
                return Err(VlcError::Generic("missing MPEG-4 video start code".into()));
            }
            warnings.push("this doesn't look like an MPEG ES stream, continuing anyway".into());
        }

        let mut demuxer = Self::open_common(
            stream,
            out,
            EsCategory::Video,
            CODEC_M4V,
            off as u64,
            packetizer_factory,
        )?;
        demuxer.warnings.extend(warnings);
        Ok(demuxer)
    }

    /// Common initialization (`OpenCommon`).
    pub fn open_common(
        stream: &mut dyn EsStream,
        out: &mut dyn EsOut,
        cat: EsCategory,
        codec: CodecDescriptor,
        bs_offset: u64,
        packetizer_factory: fn(EsFormat) -> Box<dyn EsPacketizer>,
    ) -> VlcResult<Self> {
        let mut fmt = EsFormat::new(cat, codec.codec);
        let placeholder_pkt = packetizer_factory(fmt.clone());

        let mut sys = Self {
            codec,
            original_fourcc: VlcFourcc(0),
            es_id: None,
            start: true,
            packetizer: placeholder_pkt,
            packetized_data: VecDeque::new(),
            pts: 0,
            time_offset: 0,
            bytes: 0,
            big_endian: false,
            estimate_bitrate: true,
            bitrate: 0,
            duration: 0,
            initial_sync_failed: false,
            packet_size: 1024,
            stream_offset: bs_offset,
            demux_flags: 0,
            fps: stream.inherit_fps(),
            mpgah: MpgaFrameHeader::default(),
            xing: XingInfo::default(),
            audio_replay_gain: AudioReplayGain::default(),
            mllt: SyncTable::default(),
            chapters: Vec::new(),
            chapter_current: 0,
            sylt_tracks: Vec::new(),
            sylt_meta_sent: false,
            meta: None,
            warnings: Vec::new(),
        };

        stream.seek(sys.stream_offset)?;
        sys.init_codec(stream)?;
        stream.seek(sys.stream_offset)?;

        fmt = EsFormat::new(cat, sys.codec.codec);
        fmt.original_fourcc = sys.original_fourcc;
        sys.packetizer = packetizer_factory(fmt);
        sys.packetizer
            .fmt_out_mut()
            .audio_replay_gain
            .merge(&sys.audio_replay_gain);

        // Register one SPU ES per SYLT language track
        for tk in &mut sys.sylt_tracks {
            let mut spu_fmt = EsFormat::new(EsCategory::Spu, VLC_CODEC_SUBT);
            spu_fmt.description = Some("Lyrics".to_string());
            spu_fmt.language = tk.language.clone();
            tk.es_id = out.add_es(&spu_fmt);
        }

        loop {
            let eof = sys.parse(stream, out);
            if eof || !sys.packetized_data.is_empty() {
                break;
            }
        }

        Ok(sys)
    }

    fn init_codec(&mut self, stream: &mut dyn EsStream) -> VlcResult<()> {
        match self.codec.kind {
            EsCodecKind::Mpga => self.mpga_init(stream),
            EsCodecKind::Mp4a => {
                self.packet_size = 4096;
                self.original_fourcc = FOURCC_HEAD;
                Ok(())
            }
            EsCodecKind::A52 | EsCodecKind::Eac3 => self.a52_init(stream),
            EsCodecKind::Dts => {
                self.packet_size = 16384;
                Ok(())
            }
            EsCodecKind::Mlp | EsCodecKind::TrueHd => {
                self.packet_size = 4096;
                Ok(())
            }
            EsCodecKind::Mp4v => {
                self.packet_size = 4096;
                Ok(())
            }
        }
    }

    fn mpga_init(&mut self, stream: &mut dyn EsStream) -> VlcResult<()> {
        self.packet_size = 1024;
        self.id3_parse(stream);

        let peek = stream.peek(4 + 1024)?;
        if peek.len() < 4 + 21 {
            return Ok(());
        }
        let header = get_dwbe(&peek[..4]);
        if !mpga_check_sync(peek) {
            return Ok(());
        }
        let Ok(mpgah) = mpga_decode_frameheader(header) else {
            return Ok(());
        };
        self.mpgah = mpgah;

        if self.mpgah.layer == 3 {
            self.codec.codec = VLC_CODEC_MP3;
        }

        let skip = if mpga_version(header) == 0 {
            if mpga_mode(header) != 3 { 36 } else { 21 }
        } else if mpga_mode(header) != 3 {
            21
        } else {
            13
        };

        if skip >= peek.len() {
            return Ok(());
        }

        let mut xing = std::mem::take(&mut self.xing);
        if parse_xing(&peek[skip..], &mut xing).is_ok() {
            let total_samples = xing.frames as u64 * self.mpgah.samples_per_frame as u64;
            let dropped_samples = xing.delay_samples as u64 + xing.padding_samples as u64;

            if self.mpgah.sample_rate != 0 && dropped_samples < total_samples {
                let size_ok = if xing.bytes == 0 {
                    true
                } else if let Some(stream_size) = stream.size() {
                    stream_size >= xing.bytes as u64
                        && stream_size <= xing.bytes as u64 + self.mpgah.frame_size as u64
                } else {
                    true
                };
                if size_ok {
                    self.duration = vlc_tick_from_samples(
                        total_samples - dropped_samples,
                        self.mpgah.sample_rate as u32,
                    );
                }
            }

            let mut bitrate = 0u32;
            if xing.brmode == XingBrMode::Abr || xing.brmode == XingBrMode::Abr2Pass {
                bitrate = xing.bitrate_avg as u32 * 1000;
            }
            if bitrate == 0
                && self.mpgah.sample_rate != 0
                && xing.bytes > self.mpgah.frame_size
            {
                let d = vlc_tick_from_samples(total_samples, self.mpgah.sample_rate as u32);
                if d > 0 {
                    bitrate = (((xing.bytes - self.mpgah.frame_size) as u64)
                        * 8
                        * CLOCK_FREQ as u64
                        / d as u64) as u32;
                }
            }
            if bitrate != 0 {
                self.bitrate = bitrate;
                self.estimate_bitrate = false;
            }

            if xing.radio_replay_gain.is_finite() {
                self.audio_replay_gain.pb_gain[AUDIO_REPLAY_GAIN_TRACK] = true;
                self.audio_replay_gain.pf_gain[AUDIO_REPLAY_GAIN_TRACK] = xing.radio_replay_gain;
            }
            if xing.peak_signal.is_finite() {
                self.audio_replay_gain.pb_peak[AUDIO_REPLAY_GAIN_TRACK] = true;
                self.audio_replay_gain.pf_peak[AUDIO_REPLAY_GAIN_TRACK] = xing.peak_signal;
            }
            if xing.audiophile_replay_gain.is_finite() {
                self.audio_replay_gain.pb_gain[AUDIO_REPLAY_GAIN_ALBUM] = true;
                self.audio_replay_gain.pf_gain[AUDIO_REPLAY_GAIN_ALBUM] =
                    xing.audiophile_replay_gain;
            }

            self.stream_offset += self.mpgah.frame_size as u64;
        }
        self.xing = xing;
        Ok(())
    }

    fn a52_init(&mut self, stream: &mut dyn EsStream) -> VlcResult<()> {
        self.big_endian = false;
        self.packet_size = 1024;
        let peek = stream.peek(VLC_A52_MIN_HEADER_SIZE)?;
        if peek.len() >= VLC_A52_MIN_HEADER_SIZE {
            let _ = a52_check_sync(peek, &mut self.big_endian, None, true);
        }
        Ok(())
    }

    fn id3_parse(&mut self, stream: &dyn EsStream) {
        let tags = stream.tags();
        for tag_buf in tags {
            id3tag_parse(&tag_buf, |tag, payload| self.handle_id3_tag(tag, payload));
        }
    }

    pub fn handle_id3_tag(&mut self, tag: VlcFourcc, payload: &[u8]) -> VlcResult<()> {
        let meta = self.meta.get_or_insert_with(VlcMeta::new);
        id3_handle_tag(payload, tag, meta);
        if tag == FOURCC_TXXX {
            self.audio_replay_gain.copy_from_meta(meta);
        }

        if tag == FOURCC_MLLT {
            if payload.len() > 20 {
                let frames_btw_refs = get_wbe(&payload[0..2]);
                let bytes_btw_refs = get_dwbe(&payload[1..5]) & 0x00FF_FFFF;
                let ms_btw_refs = get_dwbe(&payload[4..8]) & 0x00FF_FFFF;
                let bits_bytes = payload[8];
                let bits_ms = payload[9];
                if frames_btw_refs == 0
                    || bytes_btw_refs == 0
                    || ms_btw_refs == 0
                    || bits_bytes > 31
                    || bits_ms > 31
                    || (bits_bytes + bits_ms) % 4 != 0
                    || (bits_bytes + bits_ms) < 4
                {
                    return Err(VlcError::Generic("invalid MLLT header".into()));
                }
                self.mllt.frames_btw_refs = frames_btw_refs;
                self.mllt.bytes_btw_refs = bytes_btw_refs;
                self.mllt.ms_btw_refs = ms_btw_refs;
                self.mllt.bits_per_bytes_dev = bits_bytes;
                self.mllt.bits_per_ms_dev = bits_ms;
                self.mllt.bits = Some(payload[10..].to_vec());
            }
            return Ok(());
        } else if tag == FOURCC_CHAP && payload.len() >= 17 {
            let max_id_len = payload.len() - 17;
            let id_end = payload[..=max_id_len].iter().position(|&b| b == 0);
            let Some(offset) = id_end else {
                return Ok(());
            };
            let mut title = String::from_utf8_lossy(&payload[..offset]).into_owned();
            let time_offset = vlc_tick_from_ms(get_dwbe(&payload[1 + offset..5 + offset]) as i64);
            let byte_offset = get_dwbe(&payload[9 + offset..13 + offset]);
            let rem = &payload[offset + 1 + 16..];
            if rem.len() > 12 && &rem[..4] == b"TIT2" {
                if let Some(tit2) = id3_text_convert(&rem[10..rem.len() - 2]) {
                    title = tit2;
                }
            }
            self.chapters.push(ChapEntry {
                offset: byte_offset,
                seekpoint: Seekpoint {
                    name: Some(title),
                    time_offset,
                },
            });
        } else if tag == FOURCC_SYLT {
            if payload.len() < 6 {
                return Ok(());
            }
            let encoding = payload[0];
            let timestamp_fmt = payload[4];
            if timestamp_fmt != 0x02 {
                self.warnings.push(format!(
                    "SYLT: unsupported timestamp format {timestamp_fmt}, skipping"
                ));
                return Ok(());
            }

            let lang = String::from_utf8_lossy(&payload[1..4]).into_owned();
            let tk_idx = if let Some(idx) = self
                .sylt_tracks
                .iter()
                .position(|t| t.language.as_deref().unwrap_or("") == lang)
            {
                idx
            } else {
                self.sylt_tracks.push(SyltTrack {
                    language: Some(lang),
                    entries: Vec::new(),
                    current: 0,
                    es_id: None,
                });
                self.sylt_tracks.len() - 1
            };

            let utf16 =
                encoding == ID3_ENCODING_UTF16 || encoding == ID3_ENCODING_UTF16BE;
            let after_hdr = &payload[6..];
            let Some(desc_len) = find_null_terminated_descriptor(after_hdr, utf16) else {
                return Ok(());
            };
            let mut rest = &after_hdr[desc_len..];

            while rest.len() > 4 {
                let text_end = if utf16 {
                    let mut len = 0;
                    while rest.len() - len >= 6 && (rest[len] != 0 || rest[len + 1] != 0) {
                        len += 2;
                    }
                    if rest.len() - len < 6 {
                        break;
                    }
                    len + 2
                } else {
                    let mut len = 0;
                    while len < rest.len() - 4 && rest[len] != 0 {
                        len += 1;
                    }
                    if len >= rest.len() - 4 {
                        break;
                    }
                    len + 1
                };

                let null_size = if utf16 { 2 } else { 1 };
                let text = id3_text_conv(&rest[..text_end - null_size], encoding);
                let ts_ms = get_dwbe(&rest[text_end..text_end + 4]);
                rest = &rest[text_end + 4..];

                if let Some(t) = text.filter(|s| !s.is_empty()) {
                    self.sylt_tracks[tk_idx].entries.push(SyltEntry {
                        start: vlc_tick_from_ms(ts_ms as i64),
                        text: t,
                    });
                }
            }
        } else if tag == FOURCC_USLT {
            if payload.len() < 4 {
                return Ok(());
            }
            let encoding = payload[0];
            let lang = String::from_utf8_lossy(&payload[1..4]).into_owned();
            let utf16 =
                encoding == ID3_ENCODING_UTF16 || encoding == ID3_ENCODING_UTF16BE;
            let after_hdr = &payload[4..];
            let Some(desc_len) = find_null_terminated_descriptor(after_hdr, utf16) else {
                return Ok(());
            };
            let lyrics_bytes = &after_hdr[desc_len..];
            if let Some(text) = id3_text_conv(lyrics_bytes, encoding).filter(|s| !s.is_empty()) {
                let meta = self.meta.get_or_insert_with(VlcMeta::new);
                meta.set(format!("Lyrics:{lang}"), &text);
                meta.set("uslt-data", format!("0\x1F{text}\x1E"));
            }
        }

        Ok(())
    }

    fn increase_chapter(&mut self, stream: &dyn EsStream, time: VlcTick) {
        while self.chapter_current + 1 < self.chapters.len() {
            let next = &self.chapters[self.chapter_current + 1];
            if (next.offset != u32::MAX && stream.tell() < next.offset as u64)
                || (time == VLC_TICK_INVALID || next.seekpoint.time_offset + VLC_TICK_0 > time)
            {
                break;
            }
            self.chapter_current += 1;
            self.demux_flags |= INPUT_UPDATE_SEEKPOINT;
        }
    }

    pub fn sylt_emit_meta(&mut self, out: &mut dyn EsOut) {
        for (tk_idx, tk) in self.sylt_tracks.iter().enumerate() {
            let mut packed = String::new();
            for entry in &tk.entries {
                packed.push_str(&format!(
                    "{}\x1F{}\x1E",
                    ms_from_vlc_tick(entry.start),
                    entry.text
                ));
            }
            let mut meta = VlcMeta::new();
            let lang = tk.language.as_deref().unwrap_or("und");
            meta.set(format!("sylt-data:{lang}"), &packed);
            if tk_idx == 0 {
                meta.set("sylt-data", &packed);
            }
            out.set_meta(&meta);
        }
        self.sylt_meta_sent = true;
    }

    /// Reads and packetizes the next chunk from `stream` (`Parse`).
    /// Returns `true` on EOF.
    pub fn parse(&mut self, stream: &mut dyn EsStream, out: &mut dyn EsOut) -> bool {
        if self.codec.use_word {
            let pos = stream.tell();
            if (pos & 1) != 0 {
                match stream.read(1) {
                    Ok(b) if b.len() == 1 => {}
                    _ => return true,
                }
            }
        }

        let block_in = match stream.read(self.packet_size) {
            Ok(data) if !data.is_empty() => {
                let bytes = if self.codec.use_word && !self.big_endian {
                    swab_bytes(&data)
                } else {
                    data
                };
                let mut frame = VlcFrame::new(bytes);
                let ts = if self.start || self.initial_sync_failed {
                    VLC_TICK_0
                } else {
                    VLC_TICK_INVALID
                };
                frame.pts = ts;
                frame.dts = ts;
                Some(frame)
            }
            _ => None,
        };

        let eof = block_in.is_none();
        self.initial_sync_failed = self.start;

        let out_frames = self.packetizer.packetize(block_in);
        for frame in out_frames {
            self.initial_sync_failed = false;
            if self.es_id.is_none() {
                let mut fmt = self.packetizer.fmt_out().clone();
                if self.xing.audiomode == XingAudioMode::Ambisonics {
                    fmt.channel_type = AudioChannelType::Ambisonics;
                }
                fmt.packetized = true;
                fmt.id = 0;
                self.es_id = out.add_es(&fmt);
                if self.estimate_bitrate {
                    self.bitrate = fmt.bitrate;
                }
            }
            self.packetized_data.push_back(frame);
        }

        self.start = false;
        eof
    }

    /// Reads and demuxes packets (`Demux`).
    pub fn demux(&mut self, stream: &mut dyn EsStream, out: &mut dyn EsOut) -> DemuxStatus {
        if !self.sylt_meta_sent && !self.sylt_tracks.is_empty() {
            self.sylt_emit_meta(out);
        }

        let mut status = DemuxStatus::Ok;
        let blocks: Vec<VlcFrame> = if !self.packetized_data.is_empty() {
            self.packetized_data.drain(..).collect()
        } else {
            if self.parse(stream, out) {
                status = DemuxStatus::Eof;
            }
            self.packetized_data.drain(..).collect()
        };

        let chapter_time = blocks
            .first()
            .map(|b| self.time_offset + b.dts)
            .unwrap_or(VLC_TICK_INVALID);
        self.increase_chapter(stream, chapter_time);

        for mut block in blocks {
            if self.packetizer.fmt_out().cat == EsCategory::Video {
                if block.pts == VLC_TICK_INVALID && block.dts == VLC_TICK_INVALID {
                    let fps = if self.fps > 0.0 { self.fps } else { DEFAULT_ES_FPS };
                    block.dts =
                        VLC_TICK_0 + self.pts + (CLOCK_FREQ as f64 / fps as f64) as VlcTick;
                }
                if block.dts != VLC_TICK_INVALID {
                    self.pts = block.dts - VLC_TICK_0;
                }
            } else if block.pts != VLC_TICK_INVALID {
                self.pts = block.pts - VLC_TICK_0;
            }

            if block.pts != VLC_TICK_INVALID {
                block.pts += self.time_offset;
            }
            if block.dts != VLC_TICK_INVALID {
                block.dts += self.time_offset;
                out.set_pcr(block.dts);
            }

            if !self.sylt_tracks.is_empty() && block.dts != VLC_TICK_INVALID {
                let audio_time = block.dts;
                for tk in &mut self.sylt_tracks {
                    let Some(spu_es) = tk.es_id else { continue };
                    while tk.current < tk.entries.len() {
                        let entry = &tk.entries[tk.current];
                        if VLC_TICK_0 + entry.start > audio_time {
                            break;
                        }
                        let mut payload = entry.text.as_bytes().to_vec();
                        payload.push(0);
                        let mut spu = VlcFrame::new(payload);
                        spu.dts = VLC_TICK_0 + entry.start;
                        spu.pts = spu.dts;
                        spu.length = if tk.current + 1 < tk.entries.len() {
                            tk.entries[tk.current + 1].start - entry.start
                        } else {
                            vlc_tick_from_sec(5)
                        };
                        out.send(spu_es, spu);
                        tk.current += 1;
                    }
                }
            }

            if self.estimate_bitrate && self.pts > vlc_tick_from_ms(500) && self.pts > 1 {
                self.bitrate =
                    ((8 * CLOCK_FREQ as u128 * self.bytes as u128) / (self.pts - 1) as u128) as u32;
            }
            self.bytes += block.data.len() as u64;

            if let Some(es_id) = self.es_id {
                out.send(es_id, block);
            }
        }

        status
    }

    pub fn post_seek_cleanup(&mut self, time: VlcTick) {
        if time >= 0 {
            self.time_offset = time - self.pts;
        }
        self.packetized_data.clear();
        self.chapter_current = 0;
        self.demux_flags |= INPUT_UPDATE_SEEKPOINT;
        for tk in &mut self.sylt_tracks {
            tk.current = 0;
            if time >= 0 {
                for (i, entry) in tk.entries.iter().enumerate() {
                    if VLC_TICK_0 + entry.start > time {
                        break;
                    }
                    tk.current = i;
                }
            }
        }
    }

    pub fn move_to_time_pos(
        &mut self,
        stream: &mut dyn EsStream,
        time: VlcTick,
        pos: u64,
    ) -> VlcResult<()> {
        stream.seek(self.stream_offset + pos)?;
        self.post_seek_cleanup(time);
        Ok(())
    }

    /// Demuxer control dispatch (`Control`).
    pub fn control(
        &mut self,
        stream: &mut dyn EsStream,
        query: DemuxQuery,
    ) -> VlcResult<DemuxControlResponse> {
        match query {
            DemuxQuery::HasUnsupportedMeta => Ok(DemuxControlResponse::Bool(true)),
            DemuxQuery::GetMeta => match &self.meta {
                Some(m) => Ok(DemuxControlResponse::Meta(m.clone())),
                None => Err(VlcError::NotFound("no ID3 metadata".into())),
            },
            DemuxQuery::GetTime => Ok(DemuxControlResponse::Time(self.pts + self.time_offset)),
            DemuxQuery::GetLength => {
                if self.duration > 0 {
                    return Ok(DemuxControlResponse::Length(self.duration));
                }
                let stream_size = stream
                    .size()
                    .ok_or_else(|| VlcError::Unsupported("stream size unavailable".into()))?;
                let payload_size = stream_size.saturating_sub(self.stream_offset);
                if self.bitrate > 0 {
                    let len = vlc_tick_from_samples(payload_size * 8, self.bitrate);
                    return Ok(DemuxControlResponse::Length(len));
                }
                let pos = stream.tell();
                let f_pos = if stream_size > 0 {
                    pos as f64 / stream_size as f64
                } else {
                    0.0
                };
                let cur_time = self.pts + self.time_offset;
                if f_pos < 0.01 || cur_time < vlc_tick_from_sec(8) {
                    return Err(VlcError::Generic("insufficient data to estimate length".into()));
                }
                Ok(DemuxControlResponse::Length(
                    (cur_time as f64 / f_pos) as VlcTick,
                ))
            }
            DemuxQuery::SetTime(mut time) => {
                let mut pos = if self.duration > 0 {
                    (time as f64 / self.duration as f64).min(1.0)
                } else {
                    -1.0
                };
                if let Some(offset) = seek_by_mllt_table(&mut self.mllt, &mut time) {
                    self.move_to_time_pos(stream, time, offset)?;
                    return Ok(DemuxControlResponse::Ack);
                }
                if self.codec.codec == VLC_CODEC_MPGA || self.codec.codec == VLC_CODEC_MP3 {
                    let stream_size = stream
                        .size()
                        .map(|s| s.saturating_sub(self.stream_offset))
                        .unwrap_or(0);
                    if let Some((seek_t, offset)) =
                        mpga_seek(&self.mpgah, &self.xing, stream_size, pos, time)
                    {
                        self.move_to_time_pos(stream, seek_t, offset)?;
                        return Ok(DemuxControlResponse::Ack);
                    }
                }
                if pos < 0.0 {
                    pos = 0.0;
                }
                self.fallback_seek_by_pos(stream, pos)
            }
            DemuxQuery::SetPosition(pos) => {
                let mut time = if self.duration > 0 {
                    (self.duration as f64 * pos) as VlcTick
                } else {
                    VLC_TICK_INVALID
                };
                if let Some(offset) = seek_by_mllt_table(&mut self.mllt, &mut time) {
                    self.move_to_time_pos(stream, time, offset)?;
                    return Ok(DemuxControlResponse::Ack);
                }
                if self.codec.codec == VLC_CODEC_MPGA || self.codec.codec == VLC_CODEC_MP3 {
                    let stream_size = stream
                        .size()
                        .map(|s| s.saturating_sub(self.stream_offset))
                        .unwrap_or(0);
                    if let Some((seek_t, offset)) =
                        mpga_seek(&self.mpgah, &self.xing, stream_size, pos, time)
                    {
                        self.move_to_time_pos(stream, seek_t, offset)?;
                        return Ok(DemuxControlResponse::Ack);
                    }
                }
                self.fallback_seek_by_pos(stream, pos)
            }
            DemuxQuery::GetTitleInfo => {
                if self.chapters.is_empty() {
                    return Err(VlcError::NotFound("no chapters".into()));
                }
                let seekpoints = self
                    .chapters
                    .iter()
                    .map(|c| c.seekpoint.clone())
                    .collect();
                Ok(DemuxControlResponse::TitleInfo(vec![TitleInfo {
                    seekpoints,
                }]))
            }
            DemuxQuery::GetTitle => {
                if self.chapters.is_empty() {
                    return Err(VlcError::NotFound("no chapters".into()));
                }
                Ok(DemuxControlResponse::Index(0))
            }
            DemuxQuery::GetSeekpoint => {
                if self.chapters.is_empty() {
                    return Err(VlcError::NotFound("no chapters".into()));
                }
                Ok(DemuxControlResponse::Index(self.chapter_current))
            }
            DemuxQuery::SetTitle(idx) => {
                if idx == 0 {
                    Ok(DemuxControlResponse::Ack)
                } else {
                    Err(VlcError::InvalidArg("invalid title index".into()))
                }
            }
            DemuxQuery::SetSeekpoint(idx) => {
                if idx >= self.chapters.len() {
                    return Err(VlcError::InvalidArg("seekpoint out of range".into()));
                }
                let ch_offset = self.chapters[idx].offset;
                let ch_time = self.chapters[idx].seekpoint.time_offset;
                if ch_offset == u32::MAX {
                    return self.control(stream, DemuxQuery::SetTime(ch_time));
                }
                self.move_to_time_pos(stream, ch_time, ch_offset as u64)?;
                self.chapter_current = idx;
                Ok(DemuxControlResponse::Ack)
            }
            DemuxQuery::TestAndClearFlags(mask) => {
                let matched = self.demux_flags & mask;
                self.demux_flags &= !matched;
                Ok(DemuxControlResponse::Flags(matched))
            }
        }
    }

    fn fallback_seek_by_pos(
        &mut self,
        stream: &mut dyn EsStream,
        pos: f64,
    ) -> VlcResult<DemuxControlResponse> {
        let stream_size = stream
            .size()
            .ok_or_else(|| VlcError::Unsupported("stream not seekable by size".into()))?;
        let clamped = pos.clamp(0.0, 1.0);
        let payload = stream_size.saturating_sub(self.stream_offset);
        let target = self.stream_offset + ((payload as f64) * clamped) as u64;
        stream.seek(target)?;

        let mut time = VLC_TICK_INVALID;
        if self.bitrate > 0 {
            let cur = stream.tell();
            time = VLC_TICK_0;
            if cur > self.stream_offset {
                let rel = cur - self.stream_offset;
                time += vlc_tick_from_samples(rel * 8, self.bitrate);
            }
        }
        self.post_seek_cleanup(time);
        Ok(DemuxControlResponse::Ack)
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_packetizer(fmt: EsFormat) -> Box<dyn EsPacketizer> {
        Box::new(PassthroughPacketizer::new(fmt))
    }

    #[test]
    fn mpga_frameheader_and_xing_parse() {
        // MPEG-1 Layer III, 128 kbps (idx 9), 44100 Hz (idx 0), stereo (mode 0)
        // 0xFF FB 90 00
        let hdr = 0xFFFB_9000u32;
        assert!(mpga_check_sync(&hdr.to_be_bytes()));
        let parsed = mpga_decode_frameheader(hdr).expect("valid MP3 header");
        assert_eq!(parsed.layer, 3);
        assert_eq!(parsed.bit_rate, 128);
        assert_eq!(parsed.sample_rate, 44100);
        assert_eq!(parsed.samples_per_frame, 1152);
        assert_eq!(parsed.channels, 2);
        assert_eq!(parsed.frame_size, 417);

        // Build a synthetic Xing + LAME header with frames + bytes + TOC
        let mut buf = vec![0u8; XING_MAX_TAG_SIZE];
        buf[0..4].copy_from_slice(b"Xing");
        let flags = XING_FIELD_STREAMFRAMES | XING_FIELD_STREAMBYTES | XING_FIELD_TOC;
        buf[4..8].copy_from_slice(&flags.to_be_bytes());
        buf[8..12].copy_from_slice(&1000u32.to_be_bytes()); // frames
        buf[12..16].copy_from_slice(&417_000u32.to_be_bytes()); // bytes
        for i in 0..XING_TOC_COUNTBYTES {
            buf[16 + i] = ((i * 255) / (XING_TOC_COUNTBYTES - 1)) as u8;
        }
        let fixed_off = 16 + XING_TOC_COUNTBYTES;
        buf[fixed_off..fixed_off + 4].copy_from_slice(b"LAME");
        buf[fixed_off + 9] = XingBrMode::Vbr4 as u8;
        buf[fixed_off + 20] = 192; // avg bitrate
        // delay=576 (0x240), padding=1152 (0x480)
        buf[fixed_off + 21] = 0x24;
        buf[fixed_off + 22] = 0x04;
        buf[fixed_off + 23] = 0x80;
        buf[fixed_off + 26] = (XingAudioMode::Ambisonics as u8) << 3;

        let mut xing = XingInfo::default();
        parse_xing(&buf, &mut xing).expect("Xing parsed");
        assert_eq!(xing.infotag, FOURCC_XING);
        assert_eq!(xing.frames, 1000);
        assert_eq!(xing.bytes, 417_000);
        assert_eq!(xing.brmode, XingBrMode::Vbr4);
        assert_eq!(xing.audiomode, XingAudioMode::Ambisonics);
        assert_eq!(xing.delay_samples, 576);
        assert_eq!(xing.padding_samples, 1152);

        let (seek_t, seek_off) =
            mpga_seek(&parsed, &xing, 417_000, 0.5, VLC_TICK_INVALID).expect("seekpoint");
        assert!(seek_t > VLC_TICK_0);
        assert!(seek_off > 0 && seek_off < 417_000);
    }

    #[test]
    fn a52_little_endian_and_wav_skip_probe() {
        // Big-endian AC-3 header: sync 0x0b77, crc 0x0000, fscod=0 (48kHz), frmsizcod=18 (320kbps), bsid=8, bsmod=0, acmod=7 (5ch), lfe=1
        // Byte 4: fscod(00) | frmsizcod(010010) = 0x12
        // Byte 5: bsid(01000) | bsmod(000) = 0x40
        // Byte 6: acmod(111) | cmixlev(00) | surmixlev(00) | lfeon(1) = 0xE1
        let ac3_be = [0x0b, 0x77, 0x00, 0x00, 0x12, 0x40, 0xE1, 0x00];
        let hdr = vlc_a52_header_parse(&ac3_be).expect("AC3 parse");
        assert!(!hdr.b_eac3);
        assert_eq!(hdr.rate, 48000);
        assert_eq!(hdr.bitrate, 160_000);
        assert_eq!(hdr.channels, 6);
        assert_eq!(hdr.samples, 1536);

        // Wrap little-endian AC-3 frames in a RIFF/WAVE PCM 44.1kHz stereo container
        let ac3_le = swab_bytes(&ac3_be);
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&4000u32.to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&WAVE_FORMAT_PCM.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes()); // channels
        wav.extend_from_slice(&44100u32.to_le_bytes()); // sample rate
        wav.extend_from_slice(&[0u8; 8]);
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&2048u32.to_le_bytes());
        let data_offset = wav.len() as u64;
        // Pad enough bytes so probe finds frame 1 and frame 2 at hdr.size
        let mut payload = vec![0u8; hdr.size as usize * 2 + 64];
        payload[..8].copy_from_slice(&ac3_le);
        payload[hdr.size as usize..hdr.size as usize + 8].copy_from_slice(&ac3_le);
        wav.extend_from_slice(&payload);

        let mut stream = MemoryEsStream::new(wav);
        let probed_off = a52_probe(&mut stream).expect("WAV AC3 probe");
        assert_eq!(probed_off, data_offset);
    }

    #[test]
    fn id3_mllt_sylt_chap_demux_integration() {
        // Build an ID3v2.4 tag with MLLT, CHAP, and SYLT frames
        let mut frames = Vec::new();

        // SYLT: enc=UTF-8(3), lang="eng", ts_fmt=2(ms), content=1, desc=""\0, "Hello"\0 + 100ms
        let mut sylt_body = Vec::new();
        sylt_body.push(ID3_ENCODING_UTF8);
        sylt_body.extend_from_slice(b"eng");
        sylt_body.push(0x02);
        sylt_body.push(0x01);
        sylt_body.push(0x00); // empty descriptor
        sylt_body.extend_from_slice(b"Hello\0");
        sylt_body.extend_from_slice(&100u32.to_be_bytes());
        frames.extend_from_slice(b"SYLT");
        frames.extend_from_slice(&(sylt_body.len() as u32).to_be_bytes()); // note syncsafe below for <128
        frames.extend_from_slice(&[0u8, 0u8]);
        frames.extend_from_slice(&sylt_body);

        // CHAP: "ch1"\0 + start=0ms, end=5000ms, start_off=0, end_off=1024
        let mut chap_body = Vec::new();
        chap_body.extend_from_slice(b"ch1\0");
        chap_body.extend_from_slice(&0u32.to_be_bytes());
        chap_body.extend_from_slice(&5000u32.to_be_bytes());
        chap_body.extend_from_slice(&0u32.to_be_bytes());
        chap_body.extend_from_slice(&1024u32.to_be_bytes());
        frames.extend_from_slice(b"CHAP");
        frames.extend_from_slice(&(chap_body.len() as u32).to_be_bytes());
        frames.extend_from_slice(&[0u8, 0u8]);
        frames.extend_from_slice(&chap_body);

        // MLLT: 1 frame, 500 bytes, 25ms, 4 bits bytes dev, 4 bits ms dev
        let mut mllt_body = Vec::new();
        mllt_body.extend_from_slice(&1u16.to_be_bytes());
        mllt_body.extend_from_slice(&[0x00, 0x01, 0xF4]); // 500
        mllt_body.extend_from_slice(&[0x00, 0x00, 0x19]); // 25 ms
        mllt_body.push(4);
        mllt_body.push(4);
        mllt_body.extend_from_slice(&[0x23u8; 12]); // > 20 bytes total
        frames.extend_from_slice(b"MLLT");
        frames.extend_from_slice(&(mllt_body.len() as u32).to_be_bytes());
        frames.extend_from_slice(&[0u8, 0u8]);
        frames.extend_from_slice(&mllt_body);

        let mut id3 = Vec::new();
        id3.extend_from_slice(b"ID3\x04\x00\x00");
        let sz = frames.len() as u32;
        id3.push(((sz >> 21) & 0x7F) as u8);
        id3.push(((sz >> 14) & 0x7F) as u8);
        id3.push(((sz >> 7) & 0x7F) as u8);
        id3.push((sz & 0x7F) as u8);
        id3.extend_from_slice(&frames);

        // Minimal MP3 stream bytes
        let mut audio = vec![0u8; 2048];
        audio[..4].copy_from_slice(&0xFFFB_9000u32.to_be_bytes());

        let mut stream = MemoryEsStream::new(audio)
            .with_extension(".mp3")
            .with_tags(vec![id3]);
        let mut out = RecordingEsOut::default();

        let mut demuxer =
            EsDemuxer::open_audio(&mut stream, &mut out, mk_packetizer).expect("open MP3");
        assert_eq!(demuxer.chapters.len(), 1);
        assert_eq!(demuxer.sylt_tracks.len(), 1);

        // Demux emits sylt-data meta on first call
        let st = demuxer.demux(&mut stream, &mut out);
        assert_eq!(st, DemuxStatus::Ok);
        assert!(demuxer.sylt_meta_sent);
        assert!(!out.meta_updates.is_empty());
        assert_eq!(
            out.meta_updates[0].get("sylt-data:eng"),
            Some("100\x1FHello\x1E")
        );

        // MLLT seek test
        let mut seek_t = vlc_tick_from_ms(30);
        let pos = seek_by_mllt_table(&mut demuxer.mllt, &mut seek_t).expect("mllt seek");
        assert_eq!(seek_t, vlc_tick_from_ms(28)); // 25 + 3
        assert_eq!(pos, 502); // 500 + 2
    }

    #[test]
    fn dts_and_video_open_checks() {
        // DTS BE core syncword: 7FFE8001, ftype=1, short=31, cpf=0, nblks=15, fsize=1023, amode=9(5.0), sfreq=13(48k), rate=24(1536k), lff=1
        let mut dts = [0u8; VLC_DTS_HEADER_SIZE];
        dts[0..4].copy_from_slice(b"\x7F\xFE\x80\x01");
        // bits 32..39: 1 | 11111 | 0 | 0 = 0xFC, bits 40..47: nblks(001111=15) -> 001111 + fsize top2
        // Construct via bit packing:
        let mut packed: u128 = 0;
        let mut push_bits = |val: u64, n: u32, pos: &mut u32| {
            *pos -= n;
            packed |= (val as u128) << *pos;
        };
        let mut bitpos = 128u32;
        push_bits(0x7FFE_8001, 32, &mut bitpos);
        push_bits(1, 1, &mut bitpos); // FTYPE
        push_bits(31, 5, &mut bitpos); // SHORT
        push_bits(0, 1, &mut bitpos); // CPF
        push_bits(15, 7, &mut bitpos); // NBLKS -> (15+1)*32 = 512
        push_bits(1023, 14, &mut bitpos); // FSIZE -> 1024
        push_bits(9, 6, &mut bitpos); // AMODE -> 5.0
        push_bits(13, 4, &mut bitpos); // SFREQ -> 48000
        push_bits(24, 5, &mut bitpos); // RATE -> 1536000
        push_bits(0, 10, &mut bitpos); // flags
        push_bits(1, 2, &mut bitpos); // LFF -> LFE present
        let bytes = packed.to_be_bytes();
        dts[..14].copy_from_slice(&bytes[..14]);

        let parsed = vlc_dts_header_parse(&dts).expect("DTS core parse");
        assert_eq!(parsed.rate, 48000);
        assert_eq!(parsed.bitrate, 1_536_000);
        assert_eq!(parsed.frame_size, 1024);
        assert_eq!(parsed.frame_length, 512);
        assert_ne!(parsed.physical_channels & AOUT_CHAN_LFE, 0);

        // MPEG-4 video `.re4` offset=220 check
        let mut re4 = vec![0u8; 300];
        re4[220..224].copy_from_slice(&[0x00, 0x00, 0x01, 0xB0]);
        let mut vstream = MemoryEsStream::new(re4)
            .with_extension(".re4")
            .with_fps(30.0);
        let mut out = RecordingEsOut::default();
        let vdemux =
            EsDemuxer::open_video(&mut vstream, &mut out, mk_packetizer).expect("open .re4 video");
        assert_eq!(vdemux.stream_offset, 220);
        assert_eq!(vdemux.codec.codec, VLC_CODEC_MP4V);
        assert_eq!(vdemux.fps, 30.0);
    }
}
