//! Pure-Rust port of `videolan/vlc` `modules/demux/flac.c` (FLAC demuxer).
//!
//! Original C module:
//! - Upstream path: `modules/demux/flac.c` (with inline header helpers from
//!   `modules/packetizer/flac.h` and metadata/picture parsing interfaces from
//!   `modules/demux/xiph_metadata.h`)
//! - Copyright (C) 2001-2008 VLC authors and VideoLAN
//! - Authors: Gildas Bazin <gbazin@netcourrier.com>,
//!            Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later / GPL-2.0-or-later, per upstream VLC headers)

use std::io::{Read, Seek, SeekFrom};

use crate::prelude::*;

/// Module descriptor metadata matching `vlc_module_begin ()` in `modules/demux/flac.c`.
pub const MODULE_DESCRIPTION: &str = "FLAC demuxer";
pub const MODULE_CAPABILITY: &str = "demux";
pub const MODULE_SCORE: i32 = 155;
pub const MODULE_SHORTCUT: &str = "flac";
pub const MODULE_FILE_EXTENSION: &str = "flac";

/// FLAC codec FourCC (`VLC_CODEC_FLAC`).
pub const VLC_CODEC_FLAC: VlcFourcc = VlcFourcc::from_bytes(*b"flac");

/// Magic header signature at byte offset 0 of a native FLAC stream (`"fLaC"`).
pub const FLAC_MAGIC: &[u8; 4] = b"fLaC";

/// Read chunk size used by `Demux()` (`FLAC_PACKET_SIZE`).
pub const FLAC_PACKET_SIZE: usize = 16384;

/// Maximum preroll when fast-seeking (`FLAC_MAX_PREROLL`).
pub const FLAC_MAX_PREROLL: VlcTick = vlc_tick_from_sec(4);

/// Maximum preroll when slow-seeking (`FLAC_MAX_SLOW_PREROLL`).
pub const FLAC_MAX_SLOW_PREROLL: VlcTick = vlc_tick_from_sec(45);

/// Minimum FLAC frame header size in bytes (`FLAC_HEADER_SIZE_MIN`).
pub const FLAC_HEADER_SIZE_MIN: usize = 9;

/// Maximum FLAC frame header size in bytes (`FLAC_HEADER_SIZE_MAX`).
pub const FLAC_HEADER_SIZE_MAX: usize = 16;

/// Fixed size in bytes of a `STREAMINFO` metadata block (`FLAC_STREAMINFO_SIZE`).
pub const FLAC_STREAMINFO_SIZE: usize = 34;

/// Minimum FLAC frame size in bytes (`FLAC_FRAME_SIZE_MIN`).
pub const FLAC_FRAME_SIZE_MIN: usize = (48 + (8 + 4 + 4) + FLAC_HEADER_SIZE_MAX) / 8;

/// Block discontinuity flag (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 1 << 0;

/// Metadata key constants matching `vlc_meta.h`.
pub const META_TITLE: &str = "title";
pub const META_ARTIST: &str = "artist";
pub const META_GENRE: &str = "genre";
pub const META_COPYRIGHT: &str = "copyright";
pub const META_ALBUM: &str = "album";
pub const META_TRACK_NUMBER: &str = "track_number";
pub const META_DESCRIPTION: &str = "description";
pub const META_DATE: &str = "date";
pub const META_PUBLISHER: &str = "publisher";
pub const META_ENCODED_BY: &str = "encoded_by";
pub const META_ARTWORK_URL: &str = "artwork_url";
pub const META_TRACK_TOTAL: &str = "track_total";
pub const META_ALBUM_ARTIST: &str = "album_artist";
pub const META_DISC_NUMBER: &str = "disc_number";
pub const META_DISC_TOTAL: &str = "disc_total";

/// Channel bitmask constants matching `vlc_es.h` / `modules/packetizer/flac.h` (RFC 9639 9.1.3).
pub const AOUT_CHAN_CENTER: u32 = 1 << 0;
pub const AOUT_CHAN_LEFT: u32 = 1 << 1;
pub const AOUT_CHAN_RIGHT: u32 = 1 << 2;
pub const AOUT_CHAN_REARCENTER: u32 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u32 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u32 = 1 << 6;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 1 << 8;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 1 << 9;
pub const AOUT_CHAN_LFE: u32 = 1 << 12;

pub const AOUT_CHANS_MONO: u32 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_2_0: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_3_0: u32 = AOUT_CHANS_2_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_4_0: u32 = AOUT_CHANS_2_0 | AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_5_0: u32 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: u32 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_1_MIDDLE: u32 =
    AOUT_CHANS_2_0 | AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT | AOUT_CHAN_CENTER | AOUT_CHAN_REARCENTER | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: u32 = AOUT_CHANS_5_1 | AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;

/// FLAC metadata block type codes matching the anonymous enum in `modules/demux/flac.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum FlacMetaBlockType {
    StreamInfo = 0,
    Padding = 1,
    Application = 2,
    SeekTable = 3,
    Comment = 4,
    CueSheet = 5,
    Picture = 6,
}

impl FlacMetaBlockType {
    /// Converts a 7-bit metadata block type header byte into `FlacMetaBlockType`.
    pub const fn from_u8(val: u8) -> Option<Self> {
        match val & 0x7f {
            0 => Some(Self::StreamInfo),
            1 => Some(Self::Padding),
            2 => Some(Self::Application),
            3 => Some(Self::SeekTable),
            4 => Some(Self::Comment),
            5 => Some(Self::CueSheet),
            6 => Some(Self::Picture),
            _ => None,
        }
    }
}

/// Demux step outcome matching `VLC_DEMUXER_*` constants.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum DemuxStatus {
    Error = -1,
    Eof = 0,
    Success = 1,
}

/// Seekpoint entry from a FLAC `SEEKTABLE` metadata block (`flac_seekpoint_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FlacSeekpoint {
    pub time_offset: VlcTick,
    pub byte_offset: u64,
}

/// Title/chapter seekpoint (`seekpoint_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TitleSeekpoint {
    pub name: String,
    pub time_offset: VlcTick,
}

/// Embedded picture/attachment (`input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Audio ReplayGain metadata (`audio_replay_gain_t`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AudioReplayGain {
    pub track_gain: Option<f32>,
    pub track_peak: Option<f32>,
    pub album_gain: Option<f32>,
    pub album_peak: Option<f32>,
}

impl AudioReplayGain {
    /// Copies ReplayGain values from `VlcMeta`, matching `vlc_replay_gain_CopyFromMeta`.
    pub fn copy_from_meta(&mut self, meta: Option<&VlcMeta>) {
        let Some(meta) = meta else {
            return;
        };
        if let Some(v) = meta.get("replaygain_track_gain").and_then(parse_gain_db) {
            self.track_gain = Some(v);
        }
        if let Some(v) = meta.get("replaygain_track_peak").and_then(|s| s.trim().parse::<f32>().ok()) {
            self.track_peak = Some(v);
        }
        if let Some(v) = meta.get("replaygain_album_gain").and_then(parse_gain_db) {
            self.album_gain = Some(v);
        }
        if let Some(v) = meta.get("replaygain_album_peak").and_then(|s| s.trim().parse::<f32>().ok()) {
            self.album_peak = Some(v);
        }
    }
}

fn parse_gain_db(s: &str) -> Option<f32> {
    let trimmed = s.trim();
    let num_part = trimmed
        .strip_suffix("dB")
        .or_else(|| trimmed.strip_suffix("db"))
        .or_else(|| trimmed.strip_suffix("DB"))
        .unwrap_or(trimmed)
        .trim();
    num_part.parse::<f32>().ok()
}

/// Elementary stream audio format (`es_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct FlacEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub sample_rate: u32,
    pub channels: u32,
    pub bits_per_sample: u32,
    pub extra: Vec<u8>,
    pub replay_gain: AudioReplayGain,
}

impl Default for FlacEsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Audio,
            codec: VLC_CODEC_FLAC,
            id: 0,
            sample_rate: 0,
            channels: 0,
            bits_per_sample: 0,
            extra: Vec::new(),
            replay_gain: AudioReplayGain::default(),
        }
    }
}

/// Parsed FLAC `STREAMINFO` block (`struct flac_stream_info` in `modules/packetizer/flac.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FlacStreamInfo {
    pub min_blocksize: u32,
    pub max_blocksize: u32,
    pub min_framesize: u32,
    pub max_framesize: u32,
    pub sample_rate: u32,
    pub channels: u32,
    pub bits_per_sample: u32,
    pub total_samples: u64,
}

impl FlacStreamInfo {
    /// Parses a 34-byte `STREAMINFO` block (`FLAC_ParseStreamInfo`).
    pub fn parse(buf: &[u8]) -> VlcResult<Self> {
        if buf.len() < FLAC_STREAMINFO_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "STREAMINFO buffer too small: {} < {}",
                buf.len(),
                FLAC_STREAMINFO_SIZE
            )));
        }

        let min_blocksize = (get_w_be(&buf[0..2]) as u32).clamp(16, 65535);
        let max_blocksize = (get_w_be(&buf[2..4]) as u32).clamp(16, 65535);
        let min_framesize = (get_dw_be(&buf[3..7]) & 0x00FF_FFFF).max(FLAC_FRAME_SIZE_MIN as u32);
        let max_framesize = get_dw_be(&buf[6..10]) & 0x00FF_FFFF;
        let sample_rate = get_dw_be(&buf[10..14]) >> 12;
        let channels = (((buf[12] >> 1) & 0x07) as u32) + 1;
        let bits_per_sample = ((((buf[12] & 0x01) << 4) | (buf[13] >> 4)) as u32) + 1;
        let total_samples = get_qw_be(&buf[10..18]) & ((1u64 << 36) - 1);

        Ok(Self {
            min_blocksize,
            max_blocksize,
            min_framesize,
            max_framesize,
            sample_rate,
            channels,
            bits_per_sample,
            total_samples,
        })
    }
}

/// Parsed FLAC frame sync header (`struct flac_header_info` in `modules/packetizer/flac.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FlacHeaderInfo {
    pub pts: VlcTick,
    pub rate: u32,
    pub channel_mask: u32,
    pub bits_per_sample: u32,
    pub frame_length: u32,
}

impl Default for FlacHeaderInfo {
    fn default() -> Self {
        Self {
            pts: VLC_TICK_INVALID,
            rate: 0,
            channel_mask: 0,
            bits_per_sample: 0,
            frame_length: 0,
        }
    }
}

/// Result of `flac_parse_sync_info`, matching `FLAC_ParseSyncInfo`'s `-1 / 0 / 1` return code.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SyncParseStatus {
    /// Header is valid and unambiguous (`1`).
    Valid,
    /// Header parsed by guessing reserved blocksize 0 (`-1`).
    Guessing,
}

/// Reads a big-endian 24-bit unsigned integer (`Get24bBE`).
#[inline]
pub fn get_24b_be(p: &[u8]) -> usize {
    ((p[0] as usize) << 16) | ((p[1] as usize) << 8) | (p[2] as usize)
}

#[inline]
fn get_w_be(p: &[u8]) -> u16 {
    u16::from_be_bytes([p[0], p[1]])
}

#[inline]
fn get_dw_be(p: &[u8]) -> u32 {
    u32::from_be_bytes([p[0], p[1], p[2], p[3]])
}

#[inline]
fn get_qw_be(p: &[u8]) -> u64 {
    u64::from_be_bytes([p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]])
}

#[inline]
fn get_dw_le(p: &[u8]) -> u32 {
    u32::from_le_bytes([p[0], p[1], p[2], p[3]])
}

/// Converts a sample count and sample rate into `VlcTick` (`vlc_tick_from_samples`).
#[inline]
pub const fn vlc_tick_from_samples(samples: u64, sample_rate: u32) -> VlcTick {
    if sample_rate == 0 {
        0
    } else {
        ((samples as i128 * CLOCK_FREQ as i128) / (sample_rate as i128)) as VlcTick
    }
}

/// Computes the FLAC frame header CRC-8 (polynomial `0x07`, MSB-first).
pub fn flac_crc8(data: &[u8]) -> u8 {
    let mut crc: u8 = 0;
    for &byte in data {
        crc ^= byte;
        for _ in 0..8 {
            if (crc & 0x80) != 0 {
                crc = (crc << 1) ^ 0x07;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

/// Decodes a FLAC UTF-8-coded sample/frame number (`read_utf8` in `modules/packetizer/flac.h`).
///
/// Returns `Some((value, continuation_bytes_count))` on success, or `None` on invalid UTF-8.
pub fn read_utf8_number(buf: &[u8]) -> Option<(u64, usize)> {
    if buf.is_empty() {
        return None;
    }

    let first = buf[0];
    let (mut result, cont_bytes) = if (first & 0x80) == 0 {
        (first as u64, 0usize)
    } else if (first & 0xE0) == 0xC0 {
        ((first & 0x1F) as u64, 1)
    } else if (first & 0xF0) == 0xE0 {
        ((first & 0x0F) as u64, 2)
    } else if (first & 0xF8) == 0xF0 {
        ((first & 0x07) as u64, 3)
    } else if (first & 0xFC) == 0xF8 {
        ((first & 0x03) as u64, 4)
    } else if (first & 0xFE) == 0xFC {
        ((first & 0x01) as u64, 5)
    } else if first == 0xFE {
        (0u64, 6)
    } else {
        return None;
    };

    if buf.len() < cont_bytes + 1 {
        return None;
    }

    for &b in &buf[1..=cont_bytes] {
        if (b & 0xC0) != 0x80 {
            return None;
        }
        result = (result << 6) | ((b & 0x3F) as u64);
    }

    Some((result, cont_bytes))
}

/// Checks parsed frame header fields against `STREAMINFO` (`FLAC_CheckFrameInfo`).
pub fn flac_check_frame_info(stream_info: Option<&FlacStreamInfo>, h: &FlacHeaderInfo) -> bool {
    let Some(si) = stream_info else {
        return true;
    };
    if (si.min_blocksize != si.max_blocksize && h.frame_length < si.min_blocksize)
        || h.frame_length > si.max_blocksize
    {
        return false;
    }
    if si.max_framesize != 0 && si.min_framesize > si.max_framesize {
        return false;
    }
    if h.bits_per_sample != si.bits_per_sample {
        return false;
    }
    if h.rate != si.sample_rate {
        return false;
    }
    true
}

/// Parses a FLAC frame sync header (`FLAC_ParseSyncInfo` in `modules/packetizer/flac.h`).
///
/// Returns `Some((SyncParseStatus, FlacHeaderInfo, header_size_with_crc))` or `None` on failure.
pub fn flac_parse_sync_info(
    buf: &[u8],
    stream_info: Option<&FlacStreamInfo>,
    crc8_fn: Option<fn(&[u8]) -> u8>,
) -> Option<(SyncParseStatus, FlacHeaderInfo, usize)> {
    const FLAC_SAMPLERATE: [u32; 12] = [
        0, 88200, 176400, 192000, 8000, 16000, 22050, 24000, 32000, 44100, 48000, 96000,
    ];
    const FLAC_CHANNEL_MASK: [u32; 16] = [
        AOUT_CHANS_MONO,
        AOUT_CHANS_2_0,
        AOUT_CHANS_3_0,
        AOUT_CHANS_4_0,
        AOUT_CHANS_5_0,
        AOUT_CHANS_5_1,
        AOUT_CHANS_6_1_MIDDLE,
        AOUT_CHANS_7_1,
        AOUT_CHANS_2_0,
        AOUT_CHANS_2_0,
        AOUT_CHANS_2_0,
        0,
        0,
        0,
        0,
        0,
    ];
    const FLAC_BITS_PER_SAMPLE: [i8; 8] = [0, 8, 12, -1, 16, 20, 24, 32];

    if buf.len() < FLAC_HEADER_SIZE_MIN {
        return None;
    }

    // Check syncword
    if buf[0] != 0xFF || (buf[1] & 0xFE) != 0xF8 {
        return None;
    }

    // Check no emulated sync code in bytes 2 or 3
    if buf[2] == 0xFF || buf[3] == 0xFF {
        return None;
    }

    let mut guessing = false;

    // Blocksize (framelength)
    let mut blocksize_hint = 0u8;
    let raw_bs = buf[2] >> 4;
    let mut blocksize: u32 = if raw_bs >= 8 {
        256u32 << (raw_bs - 8)
    } else if raw_bs == 0 {
        guessing = true;
        match stream_info {
            Some(si) if si.min_blocksize == si.max_blocksize => si.min_blocksize,
            _ => return None,
        }
    } else if raw_bs == 1 {
        192
    } else if raw_bs == 6 || raw_bs == 7 {
        blocksize_hint = raw_bs;
        0
    } else {
        576u32 << (raw_bs - 2)
    };

    if let Some(si) = stream_info {
        if blocksize_hint == 0 && (blocksize < si.min_blocksize || blocksize > si.max_blocksize) {
            return None;
        }
    }

    // Sample rate
    let samplerate_hint = buf[2] & 0x0F;
    let mut samplerate: u32 = if samplerate_hint == 0 {
        stream_info?.sample_rate
    } else if samplerate_hint == 15 {
        return None;
    } else if samplerate_hint < 12 {
        FLAC_SAMPLERATE[samplerate_hint as usize]
    } else {
        0
    };

    // Channels
    let channels = (buf[3] >> 4) as usize;
    let channel_mask = FLAC_CHANNEL_MASK[channels];
    if channel_mask == 0 {
        return None;
    }

    // Bits per sample
    let raw_bps = FLAC_BITS_PER_SAMPLE[((buf[3] & 0x0E) >> 1) as usize];
    let bits_per_sample: u32 = if raw_bps == 0 {
        stream_info?.bits_per_sample
    } else if raw_bps < 0 {
        return None;
    } else {
        raw_bps as u32
    };

    // Reserved bit must be 0
    if (buf[3] & 0x01) != 0 {
        return None;
    }

    let mut header_idx = 4usize;

    // Sample / Frame number
    let (fs_number, cont_bytes) = read_utf8_number(&buf[header_idx..])?;
    header_idx += 1 + cont_bytes;

    if let Some(si) = stream_info {
        if si.total_samples != 0 && fs_number > si.total_samples {
            return None;
        }
    }

    // Extended blocksize
    if blocksize_hint != 0 {
        if header_idx >= buf.len() {
            return None;
        }
        blocksize = buf[header_idx] as u32;
        header_idx += 1;
        if blocksize_hint == 7 {
            if header_idx >= buf.len() {
                return None;
            }
            blocksize = (blocksize << 8) | (buf[header_idx] as u32);
            header_idx += 1;
        }
        blocksize += 1;
    }

    // Extended sample rate
    if samplerate == 0 {
        if header_idx >= buf.len() {
            return None;
        }
        samplerate = buf[header_idx] as u32;
        header_idx += 1;
        if samplerate_hint != 12 {
            if header_idx >= buf.len() {
                return None;
            }
            samplerate = (samplerate << 8) | (buf[header_idx] as u32);
            header_idx += 1;
        }
        if samplerate_hint == 12 {
            samplerate *= 1000;
        } else if samplerate_hint == 14 {
            samplerate *= 10;
        }
    }

    if samplerate == 0 || header_idx >= buf.len() {
        return None;
    }

    // CRC-8 check
    if let Some(crc_fn) = crc8_fn {
        if crc_fn(&buf[..header_idx]) != buf[header_idx] {
            return None;
        }
    }

    let pts = if (buf[1] & 0x01) == 0 {
        // Fixed blocksize stream -> fs_number is frame number
        let fixed_bs = stream_info.map_or(blocksize, |si| si.min_blocksize);
        VLC_TICK_0 + vlc_tick_from_samples(fixed_bs as u64 * fs_number, samplerate)
    } else {
        // Variable blocksize stream -> fs_number is sample number
        VLC_TICK_0 + vlc_tick_from_samples(fs_number, samplerate)
    };

    let info = FlacHeaderInfo {
        pts,
        rate: samplerate,
        channel_mask,
        bits_per_sample,
        frame_length: blocksize,
    };

    let status = if guessing {
        SyncParseStatus::Guessing
    } else {
        SyncParseStatus::Valid
    };

    Some((status, info, header_idx + 1))
}

/// Self-contained FLAC frame packetizer mirroring `decoder_t *p_packetizer` in `flac.c`.
#[derive(Debug, Clone, Default)]
pub struct FlacPacketizer {
    buffer: Vec<u8>,
    stream_info: Option<FlacStreamInfo>,
    next_flags: u32,
}

impl FlacPacketizer {
    /// Creates a new FLAC packetizer optionally seeded with `STREAMINFO`.
    pub fn new(stream_info: Option<FlacStreamInfo>) -> Self {
        Self {
            buffer: Vec::new(),
            stream_info,
            next_flags: 0,
        }
    }

    /// Updates `STREAMINFO` used for sync validation.
    pub fn set_stream_info(&mut self, stream_info: Option<FlacStreamInfo>) {
        self.stream_info = stream_info;
    }

    /// Clears buffered partial data (`FlushPacketizer`).
    pub fn flush(&mut self) {
        self.buffer.clear();
        self.next_flags = 0;
    }

    /// Feeds an optional input block and emits the next complete FLAC frame (`pf_packetize`).
    ///
    /// When `input` is `Some(&mut Some(frame))`, the input frame is consumed (taken) into the
    /// packetizer buffer, mirroring `p_packetizer->pf_packetize(p_packetizer, pp_current_block)`.
    /// When `input` is `None`, any remaining complete/trailing frame is drained (flush/EOF).
    pub fn packetize(&mut self, input: Option<&mut Option<VlcFrame>>) -> Option<VlcFrame> {
        let mut draining = false;
        if let Some(slot) = input {
            if let Some(frame) = slot.take() {
                if self.buffer.is_empty() {
                    self.next_flags = frame.flags;
                } else {
                    self.next_flags |= frame.flags;
                }
                self.buffer.extend_from_slice(&frame.data);
            } else {
                draining = true;
            }
        } else {
            draining = true;
        }

        // Find the start of a valid sync frame
        let start = self.find_sync(0)?;
        if start > 0 {
            self.buffer.drain(..start);
        }

        if self.buffer.len() < FLAC_HEADER_SIZE_MIN {
            return None;
        }

        let (_, first_info, _) =
            flac_parse_sync_info(&self.buffer, self.stream_info.as_ref(), Some(flac_crc8))?;

        let min_search = self
            .stream_info
            .map_or(FLAC_FRAME_SIZE_MIN, |si| {
                (si.min_framesize as usize).max(FLAC_FRAME_SIZE_MIN)
            })
            .min(self.buffer.len());

        if let Some(next_offset) = self.find_sync(min_search) {
            let data: Vec<u8> = self.buffer.drain(..next_offset).collect();
            let mut out = VlcFrame::new(data);
            out.pts = first_info.pts;
            out.dts = first_info.pts;
            out.nb_samples = first_info.frame_length;
            out.flags = self.next_flags;
            self.next_flags = 0;
            return Some(out);
        }

        if draining && self.buffer.len() >= FLAC_FRAME_SIZE_MIN {
            let data = std::mem::take(&mut self.buffer);
            let mut out = VlcFrame::new(data);
            out.pts = first_info.pts;
            out.dts = first_info.pts;
            out.nb_samples = first_info.frame_length;
            out.flags = self.next_flags;
            self.next_flags = 0;
            return Some(out);
        }

        None
    }

    fn find_sync(&self, from: usize) -> Option<usize> {
        if self.buffer.len() < from + FLAC_HEADER_SIZE_MIN {
            return None;
        }
        let limit = self.buffer.len() - FLAC_HEADER_SIZE_MIN + 1;
        for i in from..limit {
            if self.buffer[i] == 0xFF && (self.buffer[i + 1] & 0xFE) == 0xF8 {
                if let Some((_, info, _)) = flac_parse_sync_info(
                    &self.buffer[i..],
                    self.stream_info.as_ref(),
                    Some(flac_crc8),
                ) {
                    if flac_check_frame_info(self.stream_info.as_ref(), &info) {
                        return Some(i);
                    }
                }
            }
        }
        None
    }
}

/// Output sink receiving elementary stream packets and PCR clock updates (`es_out_t`).
pub trait FlacEsOut {
    fn set_pcr(&mut self, pcr: VlcTick);
    fn send(&mut self, frame: VlcFrame);
    fn set_next_display_time(&mut self, _time: VlcTick) {}
}

/// Simple in-memory `FlacEsOut` collector useful for embedded playback and testing.
#[derive(Debug, Default)]
pub struct VecEsOut {
    pub pcrs: Vec<VlcTick>,
    pub frames: Vec<VlcFrame>,
    pub next_display_time: Option<VlcTick>,
}

impl FlacEsOut for VecEsOut {
    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn send(&mut self, frame: VlcFrame) {
        self.frames.push(frame);
    }

    fn set_next_display_time(&mut self, time: VlcTick) {
        self.next_display_time = Some(time);
    }
}

/// Stream capability & query interface matching `vlc_stream_*` in `flac.c`.
pub trait FlacStream: Read + Seek {
    fn can_seek(&self) -> bool {
        true
    }

    fn can_fastseek(&self) -> bool {
        true
    }

    fn stream_size(&mut self) -> VlcResult<u64> {
        let cur = self.stream_position().map_err(|e| VlcError::Io(e.to_string()))?;
        let end = self.seek(SeekFrom::End(0)).map_err(|e| VlcError::Io(e.to_string()))?;
        self.seek(SeekFrom::Start(cur)).map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(end)
    }

    fn tell(&mut self) -> VlcResult<u64> {
        self.stream_position().map_err(|e| VlcError::Io(e.to_string()))
    }

    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        let pos = self.tell()?;
        let mut buf = vec![0u8; len];
        let mut read_total = 0usize;
        while read_total < len {
            let n = self.read(&mut buf[read_total..]).map_err(|e| VlcError::Io(e.to_string()))?;
            if n == 0 {
                break;
            }
            read_total += n;
        }
        buf.truncate(read_total);
        self.seek(SeekFrom::Start(pos)).map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(buf)
    }

    fn read_exact_or_less(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        let mut buf = vec![0u8; len];
        let mut read_total = 0usize;
        while read_total < len {
            let n = self.read(&mut buf[read_total..]).map_err(|e| VlcError::Io(e.to_string()))?;
            if n == 0 {
                break;
            }
            read_total += n;
        }
        buf.truncate(read_total);
        Ok(buf)
    }

    fn skip_bytes(&mut self, len: usize) -> VlcResult<usize> {
        let cur = self.tell()?;
        let size = self.stream_size()?;
        let avail = size.saturating_sub(cur) as usize;
        let to_skip = len.min(avail);
        self.seek(SeekFrom::Start(cur + to_skip as u64))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(to_skip)
    }
}

impl<T: Read + Seek> FlacStream for T {}

/// Demux control queries (`enum demux_query_e` subset handled in `Control()`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DemuxQuery {
    GetMeta,
    HasUnsupportedMeta,
    GetLength,
    SetTime(VlcTick),
    SetPosition(f64),
    GetTime,
    GetPosition,
    GetAttachments,
    GetTitleInfo,
    SetTitle(i32),
    SetSeekpoint(usize),
}

/// Result returned by `FlacDemuxer::control`.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxControlReply {
    Ack,
    Bool(bool),
    Tick(VlcTick),
    Position(f64),
    Meta(VlcMeta),
    Attachments(Vec<InputAttachment>),
    TitleSeekpoints(Vec<TitleSeekpoint>),
}

/// Internal state mirroring `demux_sys_t` in `modules/demux/flac.c`.
#[derive(Debug, Clone)]
pub struct FlacDemuxSys {
    pub start: bool,
    pub next_block_flags: u32,
    pub current_block: Option<VlcFrame>,
    pub packetizer: FlacPacketizer,
    pub meta: Option<VlcMeta>,
    pub pts: VlcTick,
    pub stream_info: Option<FlacStreamInfo>,
    pub length: VlcTick,
    pub data_pos: u64,
    pub seekpoints: Vec<FlacSeekpoint>,
    pub title_seekpoints: Vec<TitleSeekpoint>,
    pub attachments: Vec<InputAttachment>,
    pub cover_idx: usize,
    pub cover_score: i32,
}

impl Default for FlacDemuxSys {
    fn default() -> Self {
        Self {
            start: true,
            next_block_flags: 0,
            current_block: None,
            packetizer: FlacPacketizer::default(),
            meta: None,
            pts: VLC_TICK_INVALID,
            stream_info: None,
            length: 0,
            data_pos: 0,
            seekpoints: Vec::new(),
            title_seekpoints: Vec::new(),
            attachments: Vec::new(),
            cover_idx: 0,
            cover_score: 0,
        }
    }
}

/// Options for opening a FLAC stream (`demux_t::obj.force` and MIME content-type).
#[derive(Debug, Clone, Default)]
pub struct FlacOpenOptions {
    pub force: bool,
    pub content_type: Option<String>,
}

/// Pure-Rust FLAC demuxer porting `Open`, `Close`, `Demux`, `Control`, and header parsers.
pub struct FlacDemuxer<S: FlacStream> {
    pub stream: S,
    pub sys: FlacDemuxSys,
    pub fmt: FlacEsFormat,
}

impl<S: FlacStream> FlacDemuxer<S> {
    /// Opens and initializes the FLAC demuxer (`Open` in `modules/demux/flac.c`).
    pub fn open(mut stream: S, opts: FlacOpenOptions) -> VlcResult<Self> {
        let peek = stream.peek(4)?;
        if peek.len() < 4 {
            return Err(VlcError::Generic("stream shorter than 4-byte FLAC magic".into()));
        }

        if &peek[..4] != FLAC_MAGIC {
            let is_flac_ct = opts
                .content_type
                .as_deref()
                .is_some_and(|ct| ct.eq_ignore_ascii_case("audio/flac"));
            if !opts.force && !is_flac_ct {
                return Err(VlcError::Unsupported("not a FLAC stream".into()));
            }
        }

        let mut demux = Self {
            stream,
            sys: FlacDemuxSys::default(),
            fmt: FlacEsFormat::default(),
        };

        demux.parse_headers()?;
        demux.sys.packetizer = FlacPacketizer::new(demux.sys.stream_info);

        if demux.sys.cover_idx < demux.sys.attachments.len() {
            let name = demux.sys.attachments[demux.sys.cover_idx].name.clone();
            let meta = demux.sys.meta.get_or_insert_with(VlcMeta::new);
            meta.set(META_ARTWORK_URL, format!("attachment://{name}"));
        }

        Ok(demux)
    }

    /// Reads and demuxes one packet batch (`Demux` in `modules/demux/flac.c`).
    pub fn demux(&mut self, out: &mut impl FlacEsOut) -> DemuxStatus {
        if self.sys.current_block.is_none() {
            match self.stream.read_exact_or_less(FLAC_PACKET_SIZE) {
                Ok(bytes) if !bytes.is_empty() => {
                    self.sys.current_block = Some(VlcFrame::new(bytes));
                }
                Ok(_) => {}
                Err(_) => return DemuxStatus::Error,
            }
        }

        let b_eof = self.sys.current_block.is_none();
        if let Some(blk) = &mut self.sys.current_block {
            blk.flags = self.sys.next_block_flags;
            self.sys.next_block_flags = 0;
            let ts = if self.sys.start {
                VLC_TICK_0
            } else {
                VLC_TICK_INVALID
            };
            blk.pts = ts;
            blk.dts = ts;
        }

        let stream_info = self.sys.stream_info;
        let current = &mut self.sys.current_block;
        let packetizer = &mut self.sys.packetizer;

        if let Some(block_out) = get_packetized_block(packetizer, stream_info.as_ref(), current) {
            // Only clear on output when packet is accepted as sync (#17111)
            self.sys.start = false;

            if self.sys.pts == VLC_TICK_INVALID {
                out.set_pcr(block_out.dts.saturating_sub(1).max(VLC_TICK_0));
            }
            if block_out.dts != VLC_TICK_INVALID {
                self.sys.pts = block_out.dts;
            }
            out.send(block_out);
            out.set_pcr(self.sys.pts);
        }

        if b_eof {
            DemuxStatus::Eof
        } else {
            DemuxStatus::Success
        }
    }

    /// Handles demux control queries (`Control` in `modules/demux/flac.c`).
    pub fn control(
        &mut self,
        query: DemuxQuery,
        out: Option<&mut dyn FlacEsOut>,
    ) -> VlcResult<DemuxControlReply> {
        match query {
            DemuxQuery::GetMeta => Ok(DemuxControlReply::Meta(
                self.sys.meta.clone().unwrap_or_default(),
            )),
            DemuxQuery::HasUnsupportedMeta => Ok(DemuxControlReply::Bool(true)),
            DemuxQuery::GetLength => Ok(DemuxControlReply::Tick(self.control_get_length())),
            DemuxQuery::SetTime(time) => {
                self.control_set_time(time, out)?;
                Ok(DemuxControlReply::Ack)
            }
            DemuxQuery::SetPosition(f) => {
                let length = self.control_get_length();
                if length > 0 {
                    let target = (length as f64 * f) as VlcTick;
                    if self.control_set_time(target, out).is_ok() {
                        return Ok(DemuxControlReply::Ack);
                    }
                }
                let size = self.stream.stream_size()?;
                let target_pos = (f * size as f64).max(0.0) as u64;
                self.stream
                    .seek(SeekFrom::Start(target_pos))
                    .map_err(|e| VlcError::Io(e.to_string()))?;
                self.sys.next_block_flags |= BLOCK_FLAG_DISCONTINUITY;
                self.reset();
                Ok(DemuxControlReply::Ack)
            }
            DemuxQuery::GetTime => Ok(DemuxControlReply::Tick(self.sys.pts)),
            DemuxQuery::GetPosition => {
                let length = self.control_get_length();
                if length > 0 {
                    let current = self.sys.pts;
                    if current <= length {
                        return Ok(DemuxControlReply::Position(
                            current as f64 / length as f64,
                        ));
                    }
                }
                let size = self.stream.stream_size()?;
                if size <= self.sys.data_pos {
                    Ok(DemuxControlReply::Position(0.0))
                } else {
                    let pos = self.stream.tell()?;
                    let denom = (size - self.sys.data_pos) as f64;
                    let numer = pos.saturating_sub(self.sys.data_pos) as f64;
                    Ok(DemuxControlReply::Position((numer / denom).clamp(0.0, 1.0)))
                }
            }
            DemuxQuery::GetAttachments => {
                if self.sys.attachments.is_empty() {
                    Err(VlcError::NotFound("no attachments".into()))
                } else {
                    Ok(DemuxControlReply::Attachments(self.sys.attachments.clone()))
                }
            }
            DemuxQuery::GetTitleInfo => {
                if self.sys.title_seekpoints.is_empty() {
                    Err(VlcError::NotFound("no title seekpoints".into()))
                } else {
                    Ok(DemuxControlReply::TitleSeekpoints(
                        self.sys.title_seekpoints.clone(),
                    ))
                }
            }
            DemuxQuery::SetTitle(title) => {
                if title != 0 {
                    Err(VlcError::InvalidArg("invalid title index".into()))
                } else {
                    Ok(DemuxControlReply::Ack)
                }
            }
            DemuxQuery::SetSeekpoint(idx) => {
                let Some(sp) = self.sys.title_seekpoints.get(idx).cloned() else {
                    return Err(VlcError::InvalidArg("seekpoint out of bounds".into()));
                };
                self.control_set_time(sp.time_offset, out)?;
                Ok(DemuxControlReply::Ack)
            }
        }
    }

    /// Computes stream length, interpolating from `SEEKTABLE` for truncated files (`ControlGetLength`).
    pub fn control_get_length(&mut self) -> VlcTick {
        let size = self
            .stream
            .stream_size()
            .unwrap_or(self.sys.data_pos)
            .saturating_sub(self.sys.data_pos);
        let mut length = self.sys.length;

        for i in (0..self.sys.seekpoints.len()).rev() {
            let s = self.sys.seekpoints[i];
            if s.byte_offset <= size {
                if i + 1 < self.sys.seekpoints.len() {
                    let n = self.sys.seekpoints[i + 1];
                    if n.byte_offset > s.byte_offset {
                        let dt = (n.time_offset - s.time_offset) as i128;
                        let db = (n.byte_offset - s.byte_offset) as i128;
                        let off = (size - s.byte_offset) as i128;
                        length = s.time_offset + ((dt * off) / db) as VlcTick;
                    }
                }
                break;
            }
        }

        length
    }

    /// Seeks to `time` using seektable bounds and `RefineSeek` (`ControlSetTime`).
    pub fn control_set_time(
        &mut self,
        time: VlcTick,
        out: Option<&mut dyn FlacEsOut>,
    ) -> VlcResult<()> {
        if !self.stream.can_seek() {
            return Err(VlcError::Unsupported("stream is not seekable".into()));
        }

        let length = self.control_get_length();
        if length <= 0 {
            return Err(VlcError::Generic("unknown stream length".into()));
        }

        let stream_size = self.stream.stream_size()?;
        if stream_size <= self.sys.data_pos {
            return Err(VlcError::Generic("empty audio payload".into()));
        }

        let bytemicrorate = length as f64 / (stream_size - self.sys.data_pos) as f64;
        if bytemicrorate == 0.0 {
            return Err(VlcError::Generic("zero byte microrate".into()));
        }

        let mut i_lower = self.sys.data_pos;
        let mut i_upper = stream_size;
        let start_pos: u64;

        if self.sys.seekpoints.len() > 1 {
            let mut idx = 0usize;
            for (i, sp) in self.sys.seekpoints.iter().enumerate().rev() {
                idx = i;
                if sp.time_offset <= time {
                    break;
                }
            }
            // Mirrors upstream flac.c: lower bound from seekpoint[0] + data_pos,
            // upper bound from seekpoint[i + 1] + data_pos when available.
            i_lower = self.sys.seekpoints[0].byte_offset + self.sys.data_pos;
            if idx + 1 < self.sys.seekpoints.len() {
                i_upper = self.sys.seekpoints[idx + 1].byte_offset + self.sys.data_pos;
            }
            start_pos = self.sys.seekpoints[idx].byte_offset + self.sys.data_pos;
        } else {
            start_pos = self.sys.data_pos + ((time.max(0) as f64) / bytemicrorate) as u64;
        }

        self.stream
            .seek(SeekFrom::Start(start_pos))
            .map_err(|e| VlcError::Io(e.to_string()))?;

        self.refine_seek(time, bytemicrorate, i_lower, i_upper)?;

        self.sys.next_block_flags |= BLOCK_FLAG_DISCONTINUITY;
        self.reset();
        if let Some(es_out) = out {
            es_out.set_next_display_time(time);
        }
        Ok(())
    }

    fn refine_seek(
        &mut self,
        time: VlcTick,
        bytemicrorate: f64,
        mut lowpos: u64,
        mut highpos: u64,
    ) -> VlcResult<()> {
        let mut found = false;
        let mut frame_size = FLAC_FRAME_SIZE_MIN;
        let can_fastseek = self.stream.can_fastseek();
        let mut start_pos = self.stream.tell()?;

        while !found {
            self.sys.packetizer.flush();

            let mut block_out: Option<VlcFrame> = None;
            let mut block_in: Option<VlcFrame> = None;

            while block_out.is_none() {
                if block_in.is_none() {
                    let bytes = self.stream.read_exact_or_less(frame_size)?;
                    if bytes.is_empty() {
                        break;
                    }
                    block_in = Some(VlcFrame::new(bytes));
                }
                block_out = get_packetized_block(
                    &mut self.sys.packetizer,
                    self.sys.stream_info.as_ref(),
                    &mut block_in,
                );
            }

            let Some(out) = block_out else {
                break;
            };

            if out.data.len() > frame_size {
                frame_size = out.data.len();
            }

            if out.dts >= time {
                let diff = out.dts - time;
                if diff > vlc_tick_from_ms(100) && (diff as f64 / bytemicrorate) > frame_size as f64 {
                    highpos = start_pos;
                    let delta = (diff as f64 / bytemicrorate) as u64;
                    start_pos = start_pos.saturating_sub(delta).max(lowpos + frame_size as u64);
                } else {
                    found = true;
                }
            } else {
                let diff = time - out.dts;
                let max_preroll = if can_fastseek {
                    FLAC_MAX_PREROLL
                } else {
                    FLAC_MAX_SLOW_PREROLL
                };
                if diff >= max_preroll && (diff as f64 / bytemicrorate) > frame_size as f64 {
                    lowpos = start_pos;
                    let delta = (diff as f64 / bytemicrorate) as u64;
                    start_pos = start_pos
                        .saturating_add(delta)
                        .min(highpos.saturating_sub(frame_size as u64));
                } else {
                    found = true;
                }
            }

            if !found {
                if highpos < lowpos || (highpos - lowpos) <= frame_size as u64 {
                    break;
                }
                if self.stream.seek(SeekFrom::Start(start_pos)).is_err() {
                    break;
                }
            }
        }

        if found {
            Ok(())
        } else {
            Err(VlcError::Generic("refine seek failed".into()))
        }
    }

    fn reset(&mut self) {
        self.sys.pts = VLC_TICK_INVALID;
        self.sys.packetizer.flush();
        self.sys.current_block = None;
    }

    /// Parses FLAC metadata blocks starting at `"fLaC"` (`ParseHeaders` in `modules/demux/flac.c`).
    fn parse_headers(&mut self) -> VlcResult<()> {
        // Be sure we have seekpoint 0
        self.sys.seekpoints.push(FlacSeekpoint {
            time_offset: 0,
            byte_offset: 0,
        });

        let header = self.stream.read_exact_or_less(4)?;
        if header.len() < 4 || header.as_slice() != FLAC_MAGIC {
            return Err(VlcError::Generic("missing fLaC signature".into()));
        }

        let mut is_last = false;
        while !is_last {
            let peek = self.stream.peek(4)?;
            if peek.len() < 4 {
                break;
            }
            is_last = (peek[0] & 0x80) != 0;
            let block_type = FlacMetaBlockType::from_u8(peek[0] & 0x7F);
            let block_len = get_24b_be(&peek[1..4]);

            if block_type == Some(FlacMetaBlockType::StreamInfo) && self.fmt.extra.is_empty() {
                if block_len != FLAC_STREAMINFO_SIZE {
                    return Err(VlcError::Generic(format!(
                        "invalid size {block_len} for a STREAMINFO metadata block"
                    )));
                }
                if self.stream.skip_bytes(4)? != 4 {
                    return Err(VlcError::Io("failed to skip STREAMINFO header".into()));
                }
                let extra = self.stream.read_exact_or_less(FLAC_STREAMINFO_SIZE)?;
                if extra.len() != FLAC_STREAMINFO_SIZE {
                    return Err(VlcError::Io("failed to read STREAMINFO metadata block".into()));
                }
                let si = FlacStreamInfo::parse(&extra)?;
                self.fmt.extra = extra;
                self.fmt.sample_rate = si.sample_rate;
                self.fmt.channels = si.channels;
                self.fmt.bits_per_sample = si.bits_per_sample;
                if si.sample_rate > 0 {
                    self.sys.length = vlc_tick_from_samples(si.total_samples, si.sample_rate);
                }
                self.sys.stream_info = Some(si);
                continue;
            }

            let total_len = 4 + block_len;
            match block_type {
                Some(FlacMetaBlockType::SeekTable) => {
                    let data = self.stream.peek(total_len)?;
                    if data.len() == total_len {
                        let rate = self.fmt.sample_rate;
                        self.parse_seek_table(&data, rate);
                    }
                }
                Some(FlacMetaBlockType::Comment) => {
                    let data = self.stream.peek(total_len)?;
                    if data.len() == total_len {
                        self.parse_comment(&data);
                    }
                    self.fmt
                        .replay_gain
                        .copy_from_meta(self.sys.meta.as_ref());
                }
                Some(FlacMetaBlockType::Picture) => {
                    let data = self.stream.peek(total_len)?;
                    if data.len() == total_len {
                        self.parse_picture(&data);
                    }
                }
                _ => {}
            }

            if self.stream.skip_bytes(total_len)? != total_len {
                break;
            }
        }

        self.sys.data_pos = self.stream.tell()?;

        if self.fmt.extra.is_empty() {
            return Err(VlcError::Generic("missing STREAMINFO metadata block".into()));
        }

        Ok(())
    }

    /// Parses a `SEEKTABLE` metadata block (`ParseSeekTable` in `modules/demux/flac.c`).
    pub fn parse_seek_table(&mut self, data: &[u8], sample_rate: u32) {
        if sample_rate == 0 || data.len() < 4 {
            return;
        }

        let count = (data.len() - 4) / 18;
        for i in 0..count {
            let entry = &data[4 + 18 * i..];
            let sample = get_qw_be(&entry[0..8]) as i64;
            let byte_offset = get_qw_be(&entry[8..16]);

            if sample < 0 || sample == i64::MAX || byte_offset < FLAC_STREAMINFO_SIZE as u64 {
                break;
            }

            let time_offset = vlc_tick_from_samples(sample as u64, sample_rate);

            // Check for duplicate entry
            let duplicate = self
                .sys
                .seekpoints
                .iter()
                .any(|sp| sp.time_offset == time_offset || sp.byte_offset == byte_offset);

            if !duplicate {
                self.sys.seekpoints.push(FlacSeekpoint {
                    time_offset,
                    byte_offset,
                });
            }
        }
    }

    /// Parses a `VORBIS_COMMENT` metadata block (`ParseComment` in `modules/demux/flac.c`).
    pub fn parse_comment(&mut self, data: &[u8]) {
        if data.len() < 4 {
            return;
        }
        let payload = &data[4..];
        vorbis_parse_comment(
            payload,
            &mut self.sys.meta,
            &mut self.sys.attachments,
            &mut self.sys.cover_score,
            &mut self.sys.cover_idx,
            &mut self.sys.title_seekpoints,
        );
    }

    /// Parses a `PICTURE` metadata block (`ParsePicture` in `modules/demux/flac.c`).
    pub fn parse_picture(&mut self, data: &[u8]) {
        if data.len() < 4 {
            return;
        }
        let payload = &data[4..];
        if let Some(att) = parse_flac_picture(
            payload,
            self.sys.attachments.len(),
            &mut self.sys.cover_score,
            &mut self.sys.cover_idx,
        ) {
            self.sys.attachments.push(att);
        }
    }
}

/// Calls the packetizer and re-syncs PTS from the raw frame header (`GetPacketizedBlock`).
pub fn get_packetized_block(
    packetizer: &mut FlacPacketizer,
    stream_info: Option<&FlacStreamInfo>,
    current_block: &mut Option<VlcFrame>,
) -> Option<VlcFrame> {
    let mut block = packetizer.packetize(Some(current_block))?;
    if block.data.len() >= FLAC_HEADER_SIZE_MIN && block.data.len() < i32::MAX as usize {
        if let Some((_, header_info, _)) =
            flac_parse_sync_info(&block.data, stream_info, None)
        {
            block.dts = header_info.pts;
            block.pts = header_info.pts;
        }
    }
    Some(block)
}

/// Parses a FLAC `METADATA_BLOCK_PICTURE` payload (`ParseFlacPicture` from `xiph_metadata.h`).
pub fn parse_flac_picture(
    data: &[u8],
    attachment_index: usize,
    cover_score: &mut i32,
    cover_idx: &mut usize,
) -> Option<InputAttachment> {
    // Priority scores matching VLC's xiph_metadata.c picture type table (type 3 = Front Cover highest).
    const COVER_SCORES: [i32; 21] = [
        0,  // 0: Other
        5,  // 1: 32x32 file icon
        4,  // 2: Other file icon
        20, // 3: Cover (front)
        19, // 4: Cover (back)
        13, // 5: Leaflet page
        18, // 6: Media
        17, // 7: Lead artist
        16, // 8: Artist
        15, // 9: Conductor
        14, // 10: Band/Orchestra
        12, // 11: Composer
        11, // 12: Lyricist
        10, // 13: Recording Location
        9,  // 14: During recording
        8,  // 15: During performance
        7,  // 16: Movie/video screen capture
        6,  // 17: A bright coloured fish
        3,  // 18: Illustration
        2,  // 19: Band/artist logotype
        1,  // 20: Publisher/Studio logotype
    ];

    if data.len() < 8 {
        return None;
    }

    let mut pos = 0usize;
    let pic_type = get_dw_be(&data[pos..pos + 4]) as usize;
    pos += 4;

    let mime_len = get_dw_be(&data[pos..pos + 4]) as usize;
    pos += 4;
    if pos.checked_add(mime_len).and_then(|p| p.checked_add(4)).is_none_or(|end| end > data.len()) {
        return None;
    }
    let mime = String::from_utf8_lossy(&data[pos..pos + mime_len]).into_owned();
    pos += mime_len;

    let desc_len = get_dw_be(&data[pos..pos + 4]) as usize;
    pos += 4;
    if pos.checked_add(desc_len).and_then(|p| p.checked_add(20)).is_none_or(|end| end > data.len()) {
        return None;
    }
    let description = String::from_utf8_lossy(&data[pos..pos + desc_len]).into_owned();
    pos += desc_len;

    // Skip width, height, depth, indexed colors (4 * 4 = 16 bytes)
    pos += 16;

    let pic_len = get_dw_be(&data[pos..pos + 4]) as usize;
    pos += 4;
    if pos.checked_add(pic_len).is_none_or(|end| end > data.len()) {
        return None;
    }
    let pic_data = data[pos..pos + pic_len].to_vec();

    let ext = match mime.as_str() {
        "image/jpeg" | "image/jpg" => "jpg",
        "image/png" => "png",
        "image/gif" => "gif",
        "image/bmp" => "bmp",
        _ => "dat",
    };
    let name = format!("picture{attachment_index}.{ext}");

    let score = COVER_SCORES.get(pic_type).copied().unwrap_or(0);
    if score > *cover_score {
        *cover_score = score;
        *cover_idx = attachment_index;
    }

    Some(InputAttachment {
        name,
        mime,
        description,
        data: pic_data,
    })
}

/// Parses a Vorbis comment block (`vorbis_ParseComment` from `xiph_metadata.h`).
pub fn vorbis_parse_comment(
    data: &[u8],
    meta: &mut Option<VlcMeta>,
    attachments: &mut Vec<InputAttachment>,
    cover_score: &mut i32,
    cover_idx: &mut usize,
    title_seekpoints: &mut Vec<TitleSeekpoint>,
) {
    if data.len() < 8 {
        return;
    }

    let mut pos = 0usize;
    let vendor_len = get_dw_le(&data[pos..pos + 4]) as usize;
    pos += 4;
    if pos.saturating_add(vendor_len).saturating_add(4) > data.len() {
        return;
    }
    pos += vendor_len;

    let count = get_dw_le(&data[pos..pos + 4]) as usize;
    pos += 4;

    let mut chapter_times: Vec<(String, VlcTick)> = Vec::new();
    let mut chapter_names: Vec<(String, String)> = Vec::new();

    for _ in 0..count {
        if pos + 4 > data.len() {
            break;
        }
        let len = get_dw_le(&data[pos..pos + 4]) as usize;
        pos += 4;
        if pos.saturating_add(len) > data.len() {
            break;
        }
        let entry = String::from_utf8_lossy(&data[pos..pos + len]).into_owned();
        pos += len;

        let Some((raw_key, val)) = entry.split_once('=') else {
            continue;
        };
        let key_upper = raw_key.to_ascii_uppercase();
        let meta_ref = meta.get_or_insert_with(VlcMeta::new);

        match key_upper.as_str() {
            "TITLE" => meta_ref.set(META_TITLE, val),
            "ARTIST" => meta_ref.set(META_ARTIST, val),
            "ALBUM" => meta_ref.set(META_ALBUM, val),
            "GENRE" => meta_ref.set(META_GENRE, val),
            "COPYRIGHT" => meta_ref.set(META_COPYRIGHT, val),
            "TRACKNUMBER" => meta_ref.set(META_TRACK_NUMBER, val),
            "TRACKTOTAL" | "TOTALTRACKS" => meta_ref.set(META_TRACK_TOTAL, val),
            "DESCRIPTION" | "COMMENT" => meta_ref.set(META_DESCRIPTION, val),
            "DATE" | "YEAR" => meta_ref.set(META_DATE, val),
            "PUBLISHER" | "ORGANIZATION" => meta_ref.set(META_PUBLISHER, val),
            "ENCODED-BY" | "ENCODER" => meta_ref.set(META_ENCODED_BY, val),
            "ALBUMARTIST" | "ALBUM ARTIST" => meta_ref.set(META_ALBUM_ARTIST, val),
            "DISCNUMBER" => meta_ref.set(META_DISC_NUMBER, val),
            "DISCTOTAL" | "TOTALDISCS" => meta_ref.set(META_DISC_TOTAL, val),
            "REPLAYGAIN_TRACK_GAIN" => meta_ref.set("replaygain_track_gain", val),
            "REPLAYGAIN_TRACK_PEAK" => meta_ref.set("replaygain_track_peak", val),
            "REPLAYGAIN_ALBUM_GAIN" => meta_ref.set("replaygain_album_gain", val),
            "REPLAYGAIN_ALBUM_PEAK" => meta_ref.set("replaygain_album_peak", val),
            "METADATA_BLOCK_PICTURE" => {
                if let Some(decoded) = decode_base64(val.as_bytes()) {
                    if let Some(att) =
                        parse_flac_picture(&decoded, attachments.len(), cover_score, cover_idx)
                    {
                        attachments.push(att);
                    }
                }
            }
            _ => {
                if let Some(rest) = key_upper.strip_prefix("CHAPTER") {
                    if let Some(id) = rest.strip_suffix("NAME") {
                        chapter_names.push((id.to_string(), val.to_string()));
                    } else if let Some(tick) = parse_chapter_timestamp(val) {
                        chapter_times.push((rest.to_string(), tick));
                    }
                } else {
                    meta_ref.set(raw_key.to_ascii_lowercase(), val);
                }
            }
        }
    }

    for (id, tick) in chapter_times {
        let name = chapter_names
            .iter()
            .find(|(cid, _)| cid == &id)
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| format!("Chapter {id}"));
        title_seekpoints.push(TitleSeekpoint {
            name,
            time_offset: tick,
        });
    }
    title_seekpoints.sort_by_key(|sp| sp.time_offset);
}

fn parse_chapter_timestamp(s: &str) -> Option<VlcTick> {
    // Format: HH:MM:SS.mmm
    let mut parts = s.trim().split(':');
    let h: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let sec_part = parts.next()?;
    let (sec, ms) = match sec_part.split_once('.') {
        Some((s_str, ms_str)) => (
            s_str.parse::<i64>().ok()?,
            ms_str.get(..3).unwrap_or(ms_str).parse::<i64>().ok()?,
        ),
        None => (sec_part.parse::<i64>().ok()?, 0),
    };
    Some(vlc_tick_from_sec(h * 3600 + m * 60 + sec) + vlc_tick_from_ms(ms))
}

fn decode_base64(input: &[u8]) -> Option<Vec<u8>> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }

    let cleaned: Vec<u8> = input
        .iter()
        .copied()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if cleaned.len() % 4 != 0 {
        return None;
    }

    let mut out = Vec::with_capacity((cleaned.len() / 4) * 3);
    for chunk in cleaned.chunks_exact(4) {
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = val(chunk[2])?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3])?;
                out.push((c << 6) | d);
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn build_streaminfo_bytes(
        min_bs: u16,
        max_bs: u16,
        sample_rate: u32,
        channels: u8,
        bps: u8,
        total_samples: u64,
    ) -> [u8; FLAC_STREAMINFO_SIZE] {
        let mut si = [0u8; FLAC_STREAMINFO_SIZE];
        si[0..2].copy_from_slice(&min_bs.to_be_bytes());
        si[2..4].copy_from_slice(&max_bs.to_be_bytes());
        // bytes 4..10 min/max frame size left 0
        // sample_rate (20 bits) | channels-1 (3 bits) | bps-1 (5 bits) | total_samples (36 bits)
        let sr_ch_bps = ((sample_rate & 0xF_FFFF) << 12)
            | (((channels.saturating_sub(1) as u32) & 0x07) << 9)
            | (((bps.saturating_sub(1) as u32) & 0x1F) << 4)
            | (((total_samples >> 32) as u32) & 0x0F);
        si[10..14].copy_from_slice(&sr_ch_bps.to_be_bytes());
        si[14..18].copy_from_slice(&(total_samples as u32).to_be_bytes());
        si
    }

    fn build_meta_block(block_type: u8, is_last: bool, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(4 + payload.len());
        let flag = if is_last { 0x80 } else { 0x00 } | (block_type & 0x7F);
        out.push(flag);
        let len = payload.len() as u32;
        out.push(((len >> 16) & 0xFF) as u8);
        out.push(((len >> 8) & 0xFF) as u8);
        out.push((len & 0xFF) as u8);
        out.extend_from_slice(payload);
        out
    }

    fn build_flac_frame(frame_number: u64, blocksize_code: u8, payload_len: usize) -> Vec<u8> {
        // Fixed blocksize (0xF8), blocksize_code (e.g. 0xC = 4096), sample rate 44.1kHz (0x9)
        // Channels stereo (0x1 << 4), bps 16-bit (0x4 << 1)
        let mut hdr = vec![
            0xFF,
            0xF8,
            (blocksize_code << 4) | 0x09,
            (0x01 << 4) | (0x04 << 1),
        ];
        // Simple 1-byte UTF-8 frame number (<128)
        hdr.push((frame_number & 0x7F) as u8);
        let crc = flac_crc8(&hdr);
        hdr.push(crc);
        // Pad to at least payload_len bytes (avoiding accidental 0xFF 0xF8 sync bytes)
        hdr.resize(hdr.len() + payload_len, 0x55);
        hdr
    }

    #[test]
    fn test_streaminfo_parsing_and_sample_ticks() {
        let raw = build_streaminfo_bytes(4096, 4096, 44100, 2, 16, 44100 * 10);
        let si = FlacStreamInfo::parse(&raw).expect("valid streaminfo");
        assert_eq!(si.min_blocksize, 4096);
        assert_eq!(si.max_blocksize, 4096);
        assert_eq!(si.min_framesize, FLAC_FRAME_SIZE_MIN as u32);
        assert_eq!(si.sample_rate, 44100);
        assert_eq!(si.channels, 2);
        assert_eq!(si.bits_per_sample, 16);
        assert_eq!(si.total_samples, 441000);
        assert_eq!(
            vlc_tick_from_samples(si.total_samples, si.sample_rate),
            vlc_tick_from_sec(10)
        );
    }

    #[test]
    fn test_sync_info_crc8_and_utf8_pts() {
        let si_raw = build_streaminfo_bytes(4096, 4096, 44100, 2, 16, 44100 * 10);
        let si = FlacStreamInfo::parse(&si_raw).unwrap();

        let frame = build_flac_frame(2, 0x0C, 32);
        let (status, info, hdr_len) =
            flac_parse_sync_info(&frame, Some(&si), Some(flac_crc8)).expect("valid frame sync");
        assert_eq!(status, SyncParseStatus::Valid);
        assert_eq!(hdr_len, 6);
        assert_eq!(info.rate, 44100);
        assert_eq!(info.bits_per_sample, 16);
        assert_eq!(info.frame_length, 4096);
        assert_eq!(info.channel_mask, AOUT_CHANS_2_0);
        assert_eq!(
            info.pts,
            VLC_TICK_0 + vlc_tick_from_samples(2 * 4096, 44100)
        );

        // Corrupt CRC-8 byte -> rejected
        let mut bad = frame.clone();
        bad[5] ^= 0x01;
        assert!(flac_parse_sync_info(&bad, Some(&si), Some(flac_crc8)).is_none());
    }

    #[test]
    fn test_open_headers_demux_and_controls() {
        let si_raw = build_streaminfo_bytes(4096, 4096, 44100, 2, 16, 44100 * 4);

        // SEEKTABLE with one seekpoint at sample 88200 (2s), offset 38 (start of frame 1)
        let mut seektable = Vec::new();
        seektable.extend_from_slice(&88200u64.to_be_bytes());
        seektable.extend_from_slice(&38u64.to_be_bytes());
        seektable.extend_from_slice(&4096u16.to_be_bytes());

        // VORBIS_COMMENT with TITLE, ARTIST, and REPLAYGAIN_TRACK_GAIN
        let mut comment = Vec::new();
        comment.extend_from_slice(&4u32.to_le_bytes());
        comment.extend_from_slice(b"test");
        comment.extend_from_slice(&3u32.to_le_bytes());
        for tag in [
            b"TITLE=Test Track".as_slice(),
            b"ARTIST=MediaStrike".as_slice(),
            b"REPLAYGAIN_TRACK_GAIN=-6.50 dB".as_slice(),
        ] {
            comment.extend_from_slice(&(tag.len() as u32).to_le_bytes());
            comment.extend_from_slice(tag);
        }

        // PICTURE block (type 3 = Front Cover)
        let mut pic = Vec::new();
        pic.extend_from_slice(&3u32.to_be_bytes());
        pic.extend_from_slice(&9u32.to_be_bytes());
        pic.extend_from_slice(b"image/png");
        pic.extend_from_slice(&5u32.to_be_bytes());
        pic.extend_from_slice(b"Cover");
        pic.extend_from_slice(&1u32.to_be_bytes());
        pic.extend_from_slice(&1u32.to_be_bytes());
        pic.extend_from_slice(&24u32.to_be_bytes());
        pic.extend_from_slice(&0u32.to_be_bytes());
        pic.extend_from_slice(&4u32.to_be_bytes());
        pic.extend_from_slice(&[0x89, b'P', b'N', b'G']);

        let mut stream_bytes = Vec::new();
        stream_bytes.extend_from_slice(FLAC_MAGIC);
        stream_bytes.extend_from_slice(&build_meta_block(0, false, &si_raw));
        stream_bytes.extend_from_slice(&build_meta_block(3, false, &seektable));
        stream_bytes.extend_from_slice(&build_meta_block(4, false, &comment));
        stream_bytes.extend_from_slice(&build_meta_block(6, true, &pic));

        // Append two valid FLAC frames
        stream_bytes.extend_from_slice(&build_flac_frame(0, 0x0C, 32));
        stream_bytes.extend_from_slice(&build_flac_frame(1, 0x0C, 32));

        let mut demuxer =
            FlacDemuxer::open(Cursor::new(stream_bytes), FlacOpenOptions::default())
                .expect("open FLAC stream");

        assert_eq!(demuxer.fmt.sample_rate, 44100);
        assert_eq!(demuxer.fmt.channels, 2);
        assert_eq!(demuxer.fmt.bits_per_sample, 16);
        assert_eq!(demuxer.fmt.replay_gain.track_gain, Some(-6.5));
        assert_eq!(demuxer.sys.seekpoints.len(), 2);
        assert_eq!(demuxer.sys.attachments.len(), 1);
        assert_eq!(
            demuxer.sys.meta.as_ref().and_then(|m| m.get(META_ARTWORK_URL)),
            Some("attachment://picture0.png")
        );

        let mut es_out = VecEsOut::default();
        assert_eq!(demuxer.demux(&mut es_out), DemuxStatus::Success);
        assert_eq!(demuxer.demux(&mut es_out), DemuxStatus::Eof);
        assert_eq!(es_out.frames.len(), 2);
        assert_eq!(es_out.frames[0].pts, VLC_TICK_0);
        assert_eq!(
            es_out.frames[1].pts,
            VLC_TICK_0 + vlc_tick_from_samples(4096, 44100)
        );

        let len = match demuxer.control(DemuxQuery::GetLength, None).unwrap() {
            DemuxControlReply::Tick(t) => t,
            _ => panic!("expected tick length"),
        };
        assert_eq!(len, vlc_tick_from_sec(4));
    }

    #[test]
    fn test_seek_and_truncated_length_interpolation() {
        let si_raw = build_streaminfo_bytes(4096, 4096, 44100, 2, 16, 44100 * 10);
        let mut seektable = Vec::new();
        // Seekpoint at 5s (sample 220500), byte offset 1000
        seektable.extend_from_slice(&220500u64.to_be_bytes());
        seektable.extend_from_slice(&1000u64.to_be_bytes());
        seektable.extend_from_slice(&4096u16.to_be_bytes());

        let mut data = Vec::new();
        data.extend_from_slice(FLAC_MAGIC);
        data.extend_from_slice(&build_meta_block(0, false, &si_raw));
        data.extend_from_slice(&build_meta_block(3, true, &seektable));
        let data_pos = data.len();
        // Payload of 500 bytes (< 1000), simulating truncated file -> interpolates to 2.5s
        data.resize(data_pos + 500, 0x11);

        let mut demuxer = FlacDemuxer::open(Cursor::new(data), FlacOpenOptions::default())
            .expect("open truncated FLAC");
        let len = demuxer.control_get_length();
        assert_eq!(len, vlc_tick_from_ms(2500));

        // Rejects non-FLAC without force/content-type
        let invalid = FlacDemuxer::open(Cursor::new(b"NOTFLAC".to_vec()), FlacOpenOptions::default());
        assert!(invalid.is_err());
    }
}
