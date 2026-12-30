//! Pure-Rust port of `videolan/vlc` `modules/demux/rawdv.c` (and its inline
//! helpers from `modules/demux/rawdv.h`) for MediaStrike.
//!
//! Upstream provenance:
//! - Source file: `modules/demux/rawdv.c` (and `modules/demux/rawdv.h`)
//! - Copyright (C) 2001-2011 VLC authors and VideoLAN
//! - Authors: Gildas Bazin, Paul Corke
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GPL-2.0-or-later.

use std::sync::OnceLock;
use std::time::Instant;

use crate::prelude::*;

/// Module descriptor constants from `modules/demux/rawdv.c`.
pub const MODULE_SHORTNAME: &str = "DV";
pub const MODULE_DESCRIPTION: &str = "DV (Digital Video) demuxer";
pub const MODULE_CAPABILITY: &str = "demux";
pub const MODULE_SHORTCUT: &str = "rawdv";
pub const MODULE_EXTENSION: &str = "dv";

pub const OPTION_RAWDV_HURRY_UP: &str = "rawdv-hurry-up";
pub const HURRYUP_TEXT: &str = "Hurry up";
pub const HURRYUP_LONGTEXT: &str =
    "The demuxer will advance timestamps if the input can't keep up with the rate.";

/// DV framing and codec constants (`rawdv.h` / `vlc_fourcc.h`).
pub const DV_DIF_BLOCK_SIZE: usize = 80;
pub const DV_PAL_FRAME_SIZE: usize = 12 * 150 * DV_DIF_BLOCK_SIZE;
pub const DV_NTSC_FRAME_SIZE: usize = 10 * 150 * DV_DIF_BLOCK_SIZE;
pub const DV_AAUX_PACK_OFFSET: usize = 80 * 6 + 80 * 16 * 3 + 3;
pub const DV_AAUX_HEADER_TAG: u8 = 0x50;

pub const DV_FRAME_WIDTH: u32 = 720;
pub const DV_NTSC_HEIGHT: u32 = 480;
pub const DV_PAL_HEIGHT: u32 = 576;
pub const DV_NTSC_FPS: f64 = 29.97;
pub const DV_PAL_FPS: f64 = 25.0;

pub const VLC_CODEC_DV: VlcFourcc = VlcFourcc::from_bytes(*b"dv  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");

const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// DV audio de-shuffling table for 525/60 (NTSC) DIF segments (`dv_audio_shuffle525`).
pub const DV_AUDIO_SHUFFLE_525: [[u16; 9]; 10] = [
    [0, 30, 60, 20, 50, 80, 10, 40, 70], // 1st channel
    [6, 36, 66, 26, 56, 86, 16, 46, 76],
    [12, 42, 72, 2, 32, 62, 22, 52, 82],
    [18, 48, 78, 8, 38, 68, 28, 58, 88],
    [24, 54, 84, 14, 44, 74, 4, 34, 64],
    [1, 31, 61, 21, 51, 81, 11, 41, 71], // 2nd channel
    [7, 37, 67, 27, 57, 87, 17, 47, 77],
    [13, 43, 73, 3, 33, 63, 23, 53, 83],
    [19, 49, 79, 9, 39, 69, 29, 59, 89],
    [25, 55, 85, 15, 45, 75, 5, 35, 65],
];

/// DV audio de-shuffling table for 625/50 (PAL) DIF segments (`dv_audio_shuffle625`).
pub const DV_AUDIO_SHUFFLE_625: [[u16; 9]; 12] = [
    [0, 36, 72, 26, 62, 98, 16, 52, 88], // 1st channel
    [6, 42, 78, 32, 68, 104, 22, 58, 94],
    [12, 48, 84, 2, 38, 74, 28, 64, 100],
    [18, 54, 90, 8, 44, 80, 34, 70, 106],
    [24, 60, 96, 14, 50, 86, 4, 40, 76],
    [30, 66, 102, 20, 56, 92, 10, 46, 82],
    [1, 37, 73, 27, 63, 99, 17, 53, 89], // 2nd channel
    [7, 43, 79, 33, 69, 105, 23, 59, 95],
    [13, 49, 85, 3, 39, 75, 29, 65, 101],
    [19, 55, 91, 9, 45, 81, 35, 71, 107],
    [25, 61, 97, 15, 51, 87, 5, 41, 77],
    [31, 67, 103, 21, 57, 93, 11, 47, 83],
];

/// DIF block ID header (`dv_id_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvId {
    /// Section type (header, subcode, aux, audio, video).
    pub sct: i8,
    /// DIF sequence number (0-12).
    pub dsn: i8,
    /// First (0) / Second channel (1).
    pub fsc: i32,
    /// DIF block number (0-134).
    pub dbn: i8,
}

/// DV header DIF block metadata (`dv_header_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvHeader {
    /// DIF sequence flag: 525/60 (0) or 625/50 (1).
    pub dsf: i32,
    pub apt: i8,
    pub tf1: i32,
    pub ap1: i8,
    pub tf2: i32,
    pub ap2: i8,
    pub tf3: i32,
    pub ap3: i8,
}

impl DvHeader {
    /// Parses `DvId` and `DvHeader` from the first 8 bytes of a DV DIF header block.
    pub fn parse_with_id(bytes: &[u8]) -> VlcResult<(DvId, Self)> {
        if bytes.len() < 8 {
            return Err(VlcError::Generic(
                "insufficient bytes for DV header".to_owned(),
            ));
        }

        let mut dword = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let sct = (dword >> (32 - 3)) as i8;
        dword <<= 8;
        let dsn = (dword >> (32 - 4)) as i8;
        dword <<= 4;
        let fsc = (dword >> (32 - 1)) as i32;
        dword <<= 4;
        let dbn = (dword >> (32 - 8)) as i8;
        dword <<= 8;

        let dv_id = DvId { sct, dsn, fsc, dbn };
        if dv_id.sct != 0 {
            return Err(VlcError::Generic("not a raw DV stream header".to_owned()));
        }

        let dsf = (dword >> (32 - 1)) as i32;
        dword <<= 1;
        if (dword >> (32 - 1)) != 0 {
            return Err(VlcError::Generic("incorrect bit".to_owned()));
        }

        let mut dword2 = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        dword2 <<= 5;
        let apt = (dword2 >> (32 - 3)) as i8;
        dword2 <<= 3;
        let tf1 = (dword2 >> (32 - 1)) as i32;
        dword2 <<= 5;
        let ap1 = (dword2 >> (32 - 3)) as i8;
        dword2 <<= 3;
        let tf2 = (dword2 >> (32 - 1)) as i32;
        dword2 <<= 5;
        let ap2 = (dword2 >> (32 - 3)) as i8;
        dword2 <<= 3;
        let tf3 = (dword2 >> (32 - 1)) as i32;
        dword2 <<= 5;
        let ap3 = (dword2 >> (32 - 3)) as i8;

        Ok((
            dv_id,
            Self {
                dsf,
                apt,
                tf1,
                ap1,
                tf2,
                ap2,
                tf3,
                ap3,
            },
        ))
    }

    /// Returns `true` when this header describes 625/50 (PAL) framing.
    pub const fn is_pal(&self) -> bool {
        self.dsf != 0
    }

    /// Returns the DV frame byte size (`DV_PAL_FRAME_SIZE` or `DV_NTSC_FRAME_SIZE`).
    pub const fn frame_size(&self) -> usize {
        if self.dsf != 0 {
            DV_PAL_FRAME_SIZE
        } else {
            DV_NTSC_FRAME_SIZE
        }
    }

    /// Returns the nominal DV frame rate (`25.0` or `29.97`).
    pub const fn frame_rate(&self) -> f64 {
        if self.dsf != 0 {
            DV_PAL_FPS
        } else {
            DV_NTSC_FPS
        }
    }
}

/// Video elementary stream descriptor fields (`video_format_t` subset).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvVideoFormat {
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

/// Audio elementary stream descriptor fields (`audio_format_t` subset).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvAudioFormat {
    pub bits_per_sample: u32,
    pub channels: u32,
    pub rate: u32,
}

/// Elementary stream descriptor (`es_format_t` subset).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DvEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: Option<DvVideoFormat>,
    pub audio: Option<DvAudioFormat>,
}

impl DvEsFormat {
    pub fn new_video(codec: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            category: EsCategory::Video,
            codec,
            video: Some(DvVideoFormat {
                width,
                height,
                visible_width: width,
                visible_height: height,
            }),
            audio: None,
        }
    }

    pub fn new_audio(codec: VlcFourcc, bits_per_sample: u32, channels: u32, rate: u32) -> Self {
        Self {
            category: EsCategory::Audio,
            codec,
            video: None,
            audio: Some(DvAudioFormat {
                bits_per_sample,
                channels,
                rate,
            }),
        }
    }
}

/// Opaque elementary stream handle (`es_out_id_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DvEsId(pub usize);

/// Configuration options for opening `RawDvDemuxer`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct RawDvOptions {
    /// Mirrors `"rawdv-hurry-up"` boolean option.
    pub hurry_up: bool,
}

/// Result of a single `Demux` step (`VLC_DEMUXER_SUCCESS` vs `VLC_DEMUXER_EOF`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success,
    Eof,
}

/// Abstract byte stream interface (`stream_t` subset) for the raw DV demuxer.
pub trait DvStream {
    /// Peeks up to `len` bytes from the current stream position without advancing.
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]>;
    /// Reads up to `len` bytes as a new frame buffer, returning `None` at EOF.
    fn read_block(&mut self, len: usize) -> VlcResult<Option<Vec<u8>>>;
    /// Current stream byte offset.
    fn tell(&self) -> u64;
    /// Total stream size in bytes, if known.
    fn size(&self) -> Option<u64>;
    /// Seeks to `pos` bytes from stream start.
    fn seek(&mut self, pos: u64) -> VlcResult<()>;
    /// Whether the stream supports seeking.
    fn can_seek(&self) -> bool;
    /// Whether the stream supports fast seeking.
    fn can_fast_seek(&self) -> bool;
}

/// In-memory seekable `DvStream` implementation.
#[derive(Debug, Clone)]
pub struct MemoryDvStream {
    data: Vec<u8>,
    pos: usize,
    seekable: bool,
}

impl MemoryDvStream {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            pos: 0,
            seekable: true,
        }
    }

    pub fn with_seekable(mut self, seekable: bool) -> Self {
        self.seekable = seekable;
        self
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.data
    }
}

impl DvStream for MemoryDvStream {
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]> {
        if self.pos >= self.data.len() {
            return Ok(&[]);
        }
        let end = self.pos.saturating_add(len).min(self.data.len());
        Ok(&self.data[self.pos..end])
    }

    fn read_block(&mut self, len: usize) -> VlcResult<Option<Vec<u8>>> {
        if self.pos >= self.data.len() || len == 0 {
            return Ok(None);
        }
        let end = self.pos.saturating_add(len).min(self.data.len());
        let block = self.data[self.pos..end].to_vec();
        self.pos = end;
        Ok(Some(block))
    }

    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn size(&self) -> Option<u64> {
        Some(self.data.len() as u64)
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Unsupported("stream is not seekable".to_owned()));
        }
        let target = pos as usize;
        if target > self.data.len() {
            return Err(VlcError::Io("seek past end of stream".to_owned()));
        }
        self.pos = target;
        Ok(())
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn can_fast_seek(&self) -> bool {
        self.seekable
    }
}

/// Abstract elementary stream output sink (`es_out_t` subset).
pub trait DvEsOut {
    fn add(&mut self, fmt: &DvEsFormat) -> DvEsId;
    fn set_pcr(&mut self, pcr: VlcTick);
    fn get_es_state(&self, id: DvEsId) -> bool;
    fn send(&mut self, id: DvEsId, frame: VlcFrame);
}

/// Recorded elementary stream entry for `RecordingEsOut`.
#[derive(Debug, Clone)]
pub struct RecordedEs {
    pub id: DvEsId,
    pub format: DvEsFormat,
    pub enabled: bool,
    pub frames: Vec<VlcFrame>,
}

/// Self-contained `DvEsOut` collector storing ES definitions, PCR updates, and sent frames.
#[derive(Debug, Default, Clone)]
pub struct RecordingEsOut {
    pub streams: Vec<RecordedEs>,
    pub pcrs: Vec<VlcTick>,
}

impl RecordingEsOut {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_es_enabled(&mut self, id: DvEsId, enabled: bool) {
        if let Some(es) = self.streams.get_mut(id.0) {
            es.enabled = enabled;
        }
    }
}

impl DvEsOut for RecordingEsOut {
    fn add(&mut self, fmt: &DvEsFormat) -> DvEsId {
        let id = DvEsId(self.streams.len());
        self.streams.push(RecordedEs {
            id,
            format: *fmt,
            enabled: true,
            frames: Vec::new(),
        });
        id
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn get_es_state(&self, id: DvEsId) -> bool {
        self.streams.get(id.0).map(|s| s.enabled).unwrap_or(false)
    }

    fn send(&mut self, id: DvEsId, frame: VlcFrame) {
        if let Some(es) = self.streams.get_mut(id.0) {
            es.frames.push(frame);
        }
    }
}

/// Demux control queries handled by `RawDvDemuxer::control`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetPtsDelay,
    GetLength,
    GetTime,
    SetTime(VlcTick),
    GetPosition,
    SetPosition(f64),
    GetFps,
}

/// Responses from `RawDvDemuxer::control`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlValue {
    Bool(bool),
    Tick(VlcTick),
    Position(f64),
    Fps(f64),
    Ack,
}

/// Monotonic tick source matching `vlc_tick_now()`.
pub fn vlc_tick_now() -> VlcTick {
    static START: OnceLock<Instant> = OnceLock::new();
    let start = START.get_or_init(Instant::now);
    let us = start.elapsed().as_micros();
    let clamped = us.min(i64::MAX as u128) as i64;
    VLC_TICK_0.saturating_add(clamped)
}

/// Computes `CLOCK_FREQ / frame_rate` matching `vlc_tick_rate_duration()`.
pub fn vlc_tick_rate_duration(frame_rate: f64) -> VlcTick {
    if frame_rate <= 0.0 {
        return 0;
    }
    (CLOCK_FREQ as f64 / frame_rate) as VlcTick
}

/// Converts 12-bit non-linear DV audio sample to 16-bit linear PCM (`dv_audio_12to16`).
pub const fn dv_audio_12to16(sample: u16) -> u16 {
    let s = if sample < 0x800 {
        sample
    } else {
        sample | 0xf000
    };
    let mut shift = (s & 0xf00) >> 8;

    if shift < 0x2 || shift > 0xd {
        s
    } else if shift < 0x8 {
        shift -= 1;
        s.wrapping_sub(256u16.wrapping_mul(shift))
            .wrapping_shl(shift as u32)
    } else {
        shift = 0xe - shift;
        s.wrapping_add(256u16.wrapping_mul(shift).wrapping_add(1))
            .wrapping_shl(shift as u32)
            .wrapping_sub(1)
    }
}

/// Extracts audio elementary stream format from AAUX payload bytes (`dv_get_audio_format`).
///
/// `aaux_src` points to `&frame[DV_AAUX_PACK_OFFSET + 1..]`.
pub fn dv_get_audio_format(aaux_src: &[u8]) -> VlcResult<DvEsFormat> {
    if aaux_src.len() < 4 {
        return Err(VlcError::InvalidArg(
            "aaux_src requires at least 4 bytes".to_owned(),
        ));
    }

    // 12 bits non-linear will be converted to 16 bits linear.
    let rate = match (aaux_src[3] >> 3) & 0x07 {
        0 => 48_000,
        1 => 44_100,
        _ => 32_000,
    };

    Ok(DvEsFormat::new_audio(VLC_CODEC_S16L, 16, 2, rate))
}

/// Computes the number of audio samples encoded in a DV frame (`dv_get_audio_sample_count`).
pub fn dv_get_audio_sample_count(buffer: &[u8], is_pal: bool) -> Option<usize> {
    if buffer.len() < 4 {
        return None;
    }
    let samples = (buffer[0] & 0x3f) as usize;
    let base = match (buffer[3] >> 3) & 0x07 {
        0 => {
            if is_pal {
                1896
            } else {
                1580
            }
        }
        1 => {
            if is_pal {
                1742
            } else {
                1452
            }
        }
        _ => {
            if is_pal {
                1264
            } else {
                1053
            }
        }
    };
    Some(samples + base)
}

/// Extracts and de-shuffles stereo 16-bit PCM audio from a raw DV frame (`dv_extract_audio`).
pub fn dv_extract_audio(frame_block: &VlcFrame) -> Option<VlcFrame> {
    let data = &frame_block.data;
    if data.len() < 4 {
        return None;
    }
    let is_pal = ((data[3] & 0x80) >> 7) != 0;
    let min_frame_size = if is_pal {
        DV_PAL_FRAME_SIZE
    } else {
        DV_NTSC_FRAME_SIZE
    };
    if data.len() < min_frame_size {
        return None;
    }

    if data.len() < DV_AAUX_PACK_OFFSET + 5 {
        return None;
    }
    let aaux = &data[DV_AAUX_PACK_OFFSET..];
    if aaux[0] != DV_AAUX_HEADER_TAG {
        return None;
    }

    let audio_quant = aaux[4] & 0x07; // 0 = 16-bit, 1 = 12-bit
    if audio_quant > 1 {
        return None;
    }

    let samples = dv_get_audio_sample_count(&aaux[1..], is_pal)?;
    let out_len = 4 * samples;
    let mut out = vec![0u8; out_len];

    let dif_segments = if is_pal { 12 } else { 10 };
    let half_ch = dif_segments / 2;
    let stride = if is_pal { 108 } else { 90 };
    let mut frame_pos: usize = 0;

    for i in 0..dif_segments {
        frame_pos += 6 * DV_DIF_BLOCK_SIZE; // skip DIF segment header

        if audio_quant == 1 && i == half_ch {
            break;
        }

        for j in 0..9 {
            let shuffle_ij = if is_pal {
                DV_AUDIO_SHUFFLE_625[i][j] as usize
            } else {
                DV_AUDIO_SHUFFLE_525[i][j] as usize
            };

            let mut d = 8usize;
            while d < DV_DIF_BLOCK_SIZE {
                if audio_quant == 0 {
                    let of = shuffle_ij + (d - 8) / 2 * stride;
                    if of * 2 < out_len && frame_pos + d + 1 < data.len() {
                        // Big-endian 16-bit in DV stream -> little-endian S16L output.
                        out[of * 2] = data[frame_pos + d + 1];
                        out[of * 2 + 1] = data[frame_pos + d];

                        if out[of * 2 + 1] == 0x80 && out[of * 2] == 0x00 {
                            out[of * 2 + 1] = 0;
                        }
                    }
                    d += 2;
                } else {
                    if d + 2 >= DV_DIF_BLOCK_SIZE || frame_pos + d + 2 >= data.len() {
                        break;
                    }
                    let lc_raw = ((data[frame_pos + d] as u16) << 4)
                        | ((data[frame_pos + d + 2] as u16) >> 4);
                    let rc_raw = ((data[frame_pos + d + 1] as u16) << 4)
                        | ((data[frame_pos + d + 2] as u16) & 0x0f);

                    let lc = if lc_raw == 0x800 {
                        0
                    } else {
                        dv_audio_12to16(lc_raw)
                    };
                    let rc = if rc_raw == 0x800 {
                        0
                    } else {
                        dv_audio_12to16(rc_raw)
                    };

                    let of1 = shuffle_ij + (d - 8) / 3 * stride;
                    if of1 * 2 < out_len {
                        out[of1 * 2] = (lc & 0xff) as u8;
                        out[of1 * 2 + 1] = (lc >> 8) as u8;
                    }

                    let shuffle_second = if is_pal {
                        DV_AUDIO_SHUFFLE_625[i + half_ch][j] as usize
                    } else {
                        DV_AUDIO_SHUFFLE_525[i + half_ch][j] as usize
                    };
                    let of2 = shuffle_second + (d - 8) / 3 * stride;
                    if of2 * 2 < out_len {
                        out[of2 * 2] = (rc & 0xff) as u8;
                        out[of2 * 2 + 1] = (rc >> 8) as u8;
                    }

                    d += 3;
                }
            }

            frame_pos += 16 * DV_DIF_BLOCK_SIZE; // 15 Video DIFs + 1 Audio DIF
        }
    }

    let mut audio_frame = VlcFrame::new(out);
    audio_frame.pts = if frame_block.pts != VLC_TICK_INVALID {
        frame_block.pts
    } else {
        frame_block.dts
    };
    audio_frame.dts = frame_block.dts;
    audio_frame.nb_samples = samples as u32;
    Some(audio_frame)
}

/// Raw DV demuxer state (`demux_sys_t` + `demux_t` callbacks from `modules/demux/rawdv.c`).
#[derive(Debug, Clone)]
pub struct RawDvDemuxer {
    pub frame_size: usize,
    pub es_video: Option<DvEsId>,
    pub fmt_video: DvEsFormat,
    pub es_audio: Option<DvEsId>,
    pub fmt_audio: Option<DvEsFormat>,
    pub i_dsf: i32,
    pub f_rate: f64,
    pub i_bitrate: i32,
    pub i_pcr: VlcTick,
    pub b_hurry_up: bool,
    pub dv_id: DvId,
    pub dv_header: DvHeader,
    clock_fn: fn() -> VlcTick,
}

impl RawDvDemuxer {
    /// Opens and probes a raw DV stream (`Open` in `modules/demux/rawdv.c`).
    pub fn open<S: DvStream + ?Sized, E: DvEsOut + ?Sized>(
        stream: &mut S,
        es_out: &mut E,
        options: RawDvOptions,
    ) -> VlcResult<Self> {
        Self::open_with_clock(stream, es_out, options, vlc_tick_now)
    }

    /// Opens a raw DV stream with a custom monotonic clock callback (useful for deterministic tests).
    pub fn open_with_clock<S: DvStream + ?Sized, E: DvEsOut + ?Sized>(
        stream: &mut S,
        es_out: &mut E,
        options: RawDvOptions,
        clock_fn: fn() -> VlcTick,
    ) -> VlcResult<Self> {
        let peek = stream.peek(DV_PAL_FRAME_SIZE)?;
        if peek.len() < DV_NTSC_FRAME_SIZE {
            return Err(VlcError::Generic(
                "insufficient data to probe raw DV stream".to_owned(),
            ));
        }

        let (dv_id, dv_header) = DvHeader::parse_with_id(peek)?;

        let i_dsf = dv_header.dsf;
        let frame_size = dv_header.frame_size();
        let f_rate = dv_header.frame_rate();

        let height = if dv_header.is_pal() {
            DV_PAL_HEIGHT
        } else {
            DV_NTSC_HEIGHT
        };
        let fmt_video = DvEsFormat::new_video(VLC_CODEC_DV, DV_FRAME_WIDTH, height);
        let es_video = Some(es_out.add(&fmt_video));

        let mut fmt_audio = None;
        let mut es_audio = None;
        if peek.len() > DV_AAUX_PACK_OFFSET + 4 && peek[DV_AAUX_PACK_OFFSET] == DV_AAUX_HEADER_TAG {
            if let Ok(audio_fmt) = dv_get_audio_format(&peek[DV_AAUX_PACK_OFFSET + 1..]) {
                es_audio = Some(es_out.add(&audio_fmt));
                fmt_audio = Some(audio_fmt);
            }
        }

        Ok(Self {
            frame_size,
            es_video,
            fmt_video,
            es_audio,
            fmt_audio,
            i_dsf,
            f_rate,
            i_bitrate: 0,
            i_pcr: 0,
            b_hurry_up: options.hurry_up,
            dv_id,
            dv_header,
            clock_fn,
        })
    }

    /// Reads and demuxes one DV frame (`Demux` in `modules/demux/rawdv.c`).
    pub fn demux<S: DvStream + ?Sized, E: DvEsOut + ?Sized>(
        &mut self,
        stream: &mut S,
        es_out: &mut E,
    ) -> VlcResult<DemuxStatus> {
        if self.b_hurry_up {
            // 3 frames lookahead
            let offset = if self.i_dsf != 0 {
                vlc_tick_from_ms(120)
            } else {
                vlc_tick_from_ms(90)
            };
            self.i_pcr = (self.clock_fn)().saturating_add(offset);
        }

        // Call the pace control
        es_out.set_pcr(VLC_TICK_0 + self.i_pcr);

        let Some(data) = stream.read_block(self.frame_size)? else {
            return Ok(DemuxStatus::Eof);
        };

        let mut block = VlcFrame::new(data);
        block.dts = VLC_TICK_0 + self.i_pcr;
        block.pts = VLC_TICK_0 + self.i_pcr;

        if let Some(audio_id) = self.es_audio {
            if es_out.get_es_state(audio_id) {
                if let Some(audio_block) = dv_extract_audio(&block) {
                    es_out.send(audio_id, audio_block);
                }
            }
        }

        if let Some(video_id) = self.es_video {
            es_out.send(video_id, block);
        }

        if !self.b_hurry_up {
            self.i_pcr = self
                .i_pcr
                .saturating_add(vlc_tick_rate_duration(self.f_rate));
        }

        Ok(DemuxStatus::Success)
    }

    /// Handles demux control queries (`Control` / `demux_vaControlHelper` in `modules/demux/rawdv.c`).
    pub fn control<S: DvStream + ?Sized>(
        &self,
        stream: &mut S,
        query: DemuxQuery,
    ) -> VlcResult<DemuxControlValue> {
        let bitrate = (self.frame_size as f64 * self.f_rate * 8.0) as u64;
        let align = self.frame_size as u64;

        match query {
            DemuxQuery::CanSeek => Ok(DemuxControlValue::Bool(stream.can_seek())),
            DemuxQuery::CanFastSeek => Ok(DemuxControlValue::Bool(stream.can_fast_seek())),
            DemuxQuery::CanPause => Ok(DemuxControlValue::Bool(true)),
            DemuxQuery::CanControlPace => Ok(DemuxControlValue::Bool(true)),
            DemuxQuery::GetPtsDelay => Ok(DemuxControlValue::Tick(DEFAULT_PTS_DELAY)),
            DemuxQuery::GetFps => Ok(DemuxControlValue::Fps(self.f_rate)),
            DemuxQuery::GetLength => {
                let size = stream
                    .size()
                    .ok_or_else(|| VlcError::Unsupported("stream length unknown".to_owned()))?;
                if bitrate == 0 {
                    return Ok(DemuxControlValue::Tick(0));
                }
                let ticks = ((size as u128 * 8 * CLOCK_FREQ as u128) / bitrate as u128) as VlcTick;
                Ok(DemuxControlValue::Tick(ticks))
            }
            DemuxQuery::GetTime => {
                if bitrate == 0 {
                    return Ok(DemuxControlValue::Tick(0));
                }
                let pos = stream.tell();
                let ticks = ((pos as u128 * 8 * CLOCK_FREQ as u128) / bitrate as u128) as VlcTick;
                Ok(DemuxControlValue::Tick(ticks))
            }
            DemuxQuery::SetTime(time) => {
                if !stream.can_seek() {
                    return Err(VlcError::Unsupported("stream is not seekable".to_owned()));
                }
                if time < 0 || bitrate == 0 || align == 0 {
                    return Err(VlcError::InvalidArg("invalid seek time".to_owned()));
                }
                let raw_offset = ((time as u128 * bitrate as u128) / (8 * CLOCK_FREQ as u128)) as u64;
                let aligned = (raw_offset / align) * align;
                let clamped = match stream.size() {
                    Some(sz) => aligned.min((sz / align) * align),
                    None => aligned,
                };
                stream.seek(clamped)?;
                Ok(DemuxControlValue::Ack)
            }
            DemuxQuery::GetPosition => {
                let size = stream
                    .size()
                    .ok_or_else(|| VlcError::Unsupported("stream length unknown".to_owned()))?;
                if size == 0 {
                    return Ok(DemuxControlValue::Position(0.0));
                }
                let pos = (stream.tell() as f64 / size as f64).clamp(0.0, 1.0);
                Ok(DemuxControlValue::Position(pos))
            }
            DemuxQuery::SetPosition(ratio) => {
                if !stream.can_seek() {
                    return Err(VlcError::Unsupported("stream is not seekable".to_owned()));
                }
                let size = stream
                    .size()
                    .ok_or_else(|| VlcError::Unsupported("stream length unknown".to_owned()))?;
                if align == 0 {
                    return Err(VlcError::InvalidArg("zero frame alignment".to_owned()));
                }
                let clamped_ratio = ratio.clamp(0.0, 1.0);
                let raw_offset = (clamped_ratio * size as f64) as u64;
                let aligned = (raw_offset / align) * align;
                stream.seek(aligned.min(size))?;
                Ok(DemuxControlValue::Ack)
            }
        }
    }

    /// Releases demuxer resources (`Close` in `modules/demux/rawdv.c`).
    pub fn close(self) {
        // State is dropped automatically in pure Rust.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_synthetic_dv_frame(is_pal: bool, with_audio: bool, audio_12bit: bool) -> Vec<u8> {
        let size = if is_pal {
            DV_PAL_FRAME_SIZE
        } else {
            DV_NTSC_FRAME_SIZE
        };
        let mut buf = vec![0u8; size];
        // Header DIF block: sct=0, dsn=0, fsc=0, dbn=0, dsf=(1 if PAL else 0), reserved=0
        buf[3] = if is_pal { 0x80 } else { 0x00 };
        if with_audio {
            buf[DV_AAUX_PACK_OFFSET] = DV_AAUX_HEADER_TAG;
            buf[DV_AAUX_PACK_OFFSET + 1] = 0x00; // extra samples = 0
            // aaux[4] holds sample rate bits [5:3] (0 => 48kHz) and quant [2:0] (0 => 16bit, 1 => 12bit).
            buf[DV_AAUX_PACK_OFFSET + 4] = if audio_12bit { 0x01 } else { 0x00 };
        }
        buf
    }

    fn fixed_clock() -> VlcTick {
        vlc_tick_from_ms(1_000)
    }

    #[test]
    fn parses_pal_and_ntsc_headers_and_rejects_invalid() {
        let ntsc = build_synthetic_dv_frame(false, false, false);
        let (id_ntsc, hdr_ntsc) = DvHeader::parse_with_id(&ntsc[..8]).expect("valid NTSC header");
        assert_eq!(id_ntsc.sct, 0);
        assert_eq!(hdr_ntsc.dsf, 0);
        assert_eq!(hdr_ntsc.frame_size(), DV_NTSC_FRAME_SIZE);
        assert!((hdr_ntsc.frame_rate() - 29.97).abs() < 1e-6);

        let pal = build_synthetic_dv_frame(true, false, false);
        let (id_pal, hdr_pal) = DvHeader::parse_with_id(&pal[..8]).expect("valid PAL header");
        assert_eq!(id_pal.sct, 0);
        assert_eq!(hdr_pal.dsf, 1);
        assert_eq!(hdr_pal.frame_size(), DV_PAL_FRAME_SIZE);
        assert_eq!(hdr_pal.frame_rate(), 25.0);

        let mut bad_sct = pal[..8].to_vec();
        bad_sct[0] = 0x20; // sct = 1 != 0
        assert!(DvHeader::parse_with_id(&bad_sct).is_err());

        let mut bad_bit = pal[..8].to_vec();
        bad_bit[3] |= 0x40; // incorrect bit set
        assert!(DvHeader::parse_with_id(&bad_bit).is_err());
    }

    #[test]
    fn opens_demuxes_video_and_audio_and_advances_pcr() {
        let mut frame1 = build_synthetic_dv_frame(true, true, false);
        let frame2 = build_synthetic_dv_frame(true, true, false);
        // Put a known 16-bit big-endian sample (0x1234) into first audio DIF of segment 0, block 0.
        let audio_dif_offset = 6 * DV_DIF_BLOCK_SIZE;
        frame1[audio_dif_offset + 8] = 0x12;
        frame1[audio_dif_offset + 9] = 0x34;

        let mut data = frame1;
        data.extend_from_slice(&frame2);

        let mut stream = MemoryDvStream::new(data);
        let mut es_out = RecordingEsOut::new();

        let mut demuxer =
            RawDvDemuxer::open(&mut stream, &mut es_out, RawDvOptions::default()).expect("open");
        assert_eq!(demuxer.frame_size, DV_PAL_FRAME_SIZE);
        assert_eq!(demuxer.fmt_video.video.unwrap().height, DV_PAL_HEIGHT);
        assert_eq!(demuxer.fmt_audio.unwrap().audio.unwrap().rate, 48_000);

        assert_eq!(
            demuxer.demux(&mut stream, &mut es_out).unwrap(),
            DemuxStatus::Success
        );
        assert_eq!(
            demuxer.demux(&mut stream, &mut es_out).unwrap(),
            DemuxStatus::Success
        );
        assert_eq!(
            demuxer.demux(&mut stream, &mut es_out).unwrap(),
            DemuxStatus::Eof
        );

        assert_eq!(es_out.pcrs, vec![VLC_TICK_0, VLC_TICK_0 + 40_000, VLC_TICK_0 + 80_000]);
        let video_frames = &es_out.streams[demuxer.es_video.unwrap().0].frames;
        let audio_frames = &es_out.streams[demuxer.es_audio.unwrap().0].frames;
        assert_eq!(video_frames.len(), 2);
        assert_eq!(audio_frames.len(), 2);
        assert_eq!(audio_frames[0].nb_samples, 1896);
        assert_eq!(audio_frames[0].data[0], 0x34);
        assert_eq!(audio_frames[0].data[1], 0x12);
    }

    #[test]
    fn hurry_up_uses_clock_plus_frame_lookahead_and_control_seeks_aligned() {
        let mut data = build_synthetic_dv_frame(false, false, false);
        data.extend_from_slice(&build_synthetic_dv_frame(false, false, false));

        let mut stream = MemoryDvStream::new(data);
        let mut es_out = RecordingEsOut::new();

        let mut demuxer = RawDvDemuxer::open_with_clock(
            &mut stream,
            &mut es_out,
            RawDvOptions { hurry_up: true },
            fixed_clock,
        )
        .expect("open NTSC hurry_up");

        assert_eq!(
            demuxer.demux(&mut stream, &mut es_out).unwrap(),
            DemuxStatus::Success
        );
        assert_eq!(es_out.pcrs[0], VLC_TICK_0 + fixed_clock() + vlc_tick_from_ms(90));

        // Seek by position ~0.6 -> aligns down to frame 1 (DV_NTSC_FRAME_SIZE).
        assert_eq!(
            demuxer
                .control(&mut stream, DemuxQuery::SetPosition(0.6))
                .unwrap(),
            DemuxControlValue::Ack
        );
        assert_eq!(stream.tell(), DV_NTSC_FRAME_SIZE as u64);

        let DemuxControlValue::Position(pos) = demuxer
            .control(&mut stream, DemuxQuery::GetPosition)
            .unwrap()
        else {
            panic!("expected Position");
        };
        assert!((pos - 0.5).abs() < 1e-9);
    }

    #[test]
    fn audio_12to16_conversion_handles_linear_and_shifted_ranges() {
        assert_eq!(dv_audio_12to16(0x000), 0x0000);
        assert_eq!(dv_audio_12to16(0x1ff), 0x01ff);
        assert_eq!(dv_audio_12to16(0x200), 0x0200);
        assert_eq!(dv_audio_12to16(0x201), 0x0202);
        assert_eq!(dv_audio_12to16(0x7ff), 0x7fc0);
        assert_eq!(dv_audio_12to16(0x800), 0x803f);
        assert_eq!(dv_audio_12to16(0xd00), 0xfc01);
        assert_eq!(dv_audio_12to16(0xfff), 0xffff);
    }
}
