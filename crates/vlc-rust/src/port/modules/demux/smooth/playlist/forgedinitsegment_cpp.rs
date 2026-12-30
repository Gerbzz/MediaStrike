//! Pure-Rust port of `videolan/vlc` `modules/demux/smooth/playlist/ForgedInitSegment.cpp`
//! (with its companion definitions from `ForgedInitSegment.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/demux/smooth/playlist/ForgedInitSegment.cpp`
//! - Copyright (C) 2015 - VideoLAN Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! In Microsoft Smooth Streaming (ISM/ISML), media segments are delivered as
//! fragmented MP4 (`moof` + `mdat`) without a downloadable initialization segment.
//! `ForgedInitSegment` synthesizes an ISO BMFF initialization segment (`ftyp` + `moov`)
//! from the Smooth manifest's `CodecParameters`, track dimensions, language,
//! timescale, and duration, and wraps it in an in-memory `SegmentChunk`.

use std::fmt;

use crate::prelude::*;

// ---------------------------------------------------------------------------
// MP4 Brand and Codec FourCC Constants (`libmp4.h` / `vlc_fourcc.h`)
// ---------------------------------------------------------------------------

pub const BRAND_ISML: VlcFourcc = VlcFourcc::from_bytes(*b"isml");
pub const BRAND_ISOM: VlcFourcc = VlcFourcc::from_bytes(*b"isom");
pub const BRAND_PIFF: VlcFourcc = VlcFourcc::from_bytes(*b"piff");
pub const BRAND_ISO2: VlcFourcc = VlcFourcc::from_bytes(*b"iso2");
pub const BRAND_SMOO: VlcFourcc = VlcFourcc::from_bytes(*b"smoo");
pub const BRAND_ISO6: VlcFourcc = VlcFourcc::from_bytes(*b"iso6");
pub const BRAND_AVC1: VlcFourcc = VlcFourcc::from_bytes(*b"avc1");
pub const BRAND_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const BRAND_AV01: VlcFourcc = VlcFourcc::from_bytes(*b"av01");
pub const BRAND_MP41: VlcFourcc = VlcFourcc::from_bytes(*b"mp41");
pub const BRAND_M4A: VlcFourcc = VlcFourcc::from_bytes(*b"M4A ");
pub const BRAND_QT: VlcFourcc = VlcFourcc::from_bytes(*b"qt  ");

pub const CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const CODEC_VVC: VlcFourcc = VlcFourcc::from_bytes(*b"vvc1");
pub const CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");
pub const CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");
pub const CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const CODEC_MP2: VlcFourcc = VlcFourcc::from_bytes(*b"mp2 ");
pub const CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const CODEC_WMAP: VlcFourcc = VlcFourcc::from_bytes(*b"WMAP");
pub const CODEC_WMA2: VlcFourcc = VlcFourcc::from_bytes(*b"WMA2");
pub const CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const CODEC_FLAC: VlcFourcc = VlcFourcc::from_bytes(*b"fLaC");
pub const CODEC_TTML: VlcFourcc = VlcFourcc::from_bytes(*b"ttml");
pub const CODEC_TX3G: VlcFourcc = VlcFourcc::from_bytes(*b"tx3g");
pub const CODEC_SPU: VlcFourcc = VlcFourcc::from_bytes(*b"spu ");
pub const CODEC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");
pub const CODEC_QTXT: VlcFourcc = VlcFourcc::from_bytes(*b"qtxt");
pub const CODEC_WEBVTT: VlcFourcc = VlcFourcc::from_bytes(*b"wvtt");

/// Default movie timescale used by `libmp4mux` when track count != 1.
const DEFAULT_MOVIE_TIMESCALE: u32 = 90_000;

/// MP4 classic Unix-to-1904 epoch delta (seconds between 1904-01-01 and 1970-01-01).
/// Used only as an optional creation/modification timestamp; defaults to 0 for
/// deterministic initialization segments.
const _MP4_EPOCH_OFFSET_SEC: u64 = 2_082_844_800;

// ---------------------------------------------------------------------------
// Adaptive Timescale (`modules/demux/adaptive/Time.hpp`)
// ---------------------------------------------------------------------------

/// Rational media timescale converting between scaled ticks and `VlcTick`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Timescale {
    scale: u64,
}

impl Timescale {
    pub const fn new(scale: u64) -> Self {
        Self { scale }
    }

    pub const fn is_valid(self) -> bool {
        self.scale != 0
    }

    pub const fn as_u64(self) -> u64 {
        self.scale
    }

    pub const fn as_u32_clamped(self) -> u32 {
        if self.scale > u32::MAX as u64 {
            u32::MAX
        } else {
            self.scale as u32
        }
    }

    /// Mirrors `adaptive::Timescale::ToTime(stime_t t)`.
    pub fn to_time(self, t: i64) -> VlcTick {
        if self.scale == 0 {
            return 0;
        }
        let s = self.scale as i128;
        let t128 = t as i128;
        let cf = CLOCK_FREQ as i128;
        let v = t128 / s;
        let r = t128 % s;
        let ticks = v.saturating_mul(cf).saturating_add(r.saturating_mul(cf) / s);
        ticks.clamp(i64::MIN as i128, i64::MAX as i128) as VlcTick
    }

    /// Mirrors `adaptive::Timescale::ToScaled(vlc_tick_t t)`.
    pub fn to_scaled(self, t: VlcTick) -> i64 {
        let s = self.scale as i128;
        let t128 = t as i128;
        let cf = CLOCK_FREQ as i128;
        let v = t128 / cf;
        let r = t128 % cf;
        let scaled = v.saturating_mul(s).saturating_add(r.saturating_mul(s) / cf);
        scaled.clamp(i64::MIN as i128, i64::MAX as i128) as i64
    }
}

impl From<u64> for Timescale {
    fn from(value: u64) -> Self {
        Self::new(value)
    }
}

/// Converts a `VlcTick` duration to integer samples at `timescale` (`samples_from_vlc_tick`).
#[inline]
pub fn samples_from_vlc_tick(duration: VlcTick, timescale: u32) -> i64 {
    if timescale == 0 {
        return 0;
    }
    Timescale::new(timescale as u64).to_scaled(duration)
}

// ---------------------------------------------------------------------------
// Elementary Stream Format (`vlc_es.h` + `CodecParameters`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
}

impl VideoFormat {
    /// Mirrors `ApplyARtoWidth` in `libmp4mux.c`.
    pub fn display_width(&self) -> u32 {
        if self.sar_num > 0 && self.sar_den > 0 {
            ((self.sar_num as u64 * self.visible_width as u64) / self.sar_den as u64) as u32
        } else {
            self.visible_width
        }
    }
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AudioFormat {
    pub channels: u32,
    pub rate: u32,
    pub bits_per_sample: u32,
    pub block_align: u32,
}

/// Pure-Rust representation of `es_format_t`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub video: VideoFormat,
    pub audio: AudioFormat,
    pub extra: Vec<u8>,
    pub language: Option<String>,
    pub bitrate: u32,
}

impl EsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: codec,
            ..Self::default()
        }
    }
}

/// Minimal `WAVEFORMATEX` subset used by Smooth Streaming `CodecParameters`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct WaveFormatEx {
    pub format_tag: u16,
    pub channels: u16,
    pub samples_per_sec: u32,
    pub avg_bytes_per_sec: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
    pub cb_size: u16,
}

/// Pure-Rust representation of `smooth::playlist::CodecParameters`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct CodecParameters {
    pub extradata: Vec<u8>,
    pub formatex: WaveFormatEx,
    pub fourcc: VlcFourcc,
    pub es_type: EsCategory,
}

impl CodecParameters {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_fourcc(&mut self, fcc: &str) {
        let bytes = fcc.as_bytes();
        if bytes.len() == 4 {
            let fourcc = VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            self.fourcc = fourcc;
            self.es_type = match &fourcc.to_bytes() {
                b"AVC1" | b"AVCB" | b"H264" | b"WVC1" => EsCategory::Video,
                b"TTML" => EsCategory::Spu,
                _ => EsCategory::Audio,
            };
        }
    }

    pub fn set_codec_private_data(&mut self, hex: &str) {
        self.extradata = decode_hex(hex);
    }

    pub fn set_wave_format_ex(&mut self, hex: &str) {
        let data = decode_hex(hex);
        if data.len() >= 18 {
            self.formatex.format_tag = u16::from_le_bytes([data[0], data[1]]);
            self.fourcc = wf_tag_to_fourcc(self.formatex.format_tag);
            self.formatex.channels = u16::from_le_bytes([data[2], data[3]]);
            self.formatex.samples_per_sec = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
            self.formatex.avg_bytes_per_sec =
                u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
            self.formatex.block_align = u16::from_le_bytes([data[12], data[13]]);
            self.formatex.bits_per_sample = u16::from_le_bytes([data[14], data[15]]);
            self.formatex.cb_size = u16::from_le_bytes([data[16], data[17]]);
            if data.len() > 18 {
                let extra_len = (data.len() - 18).min(self.formatex.cb_size as usize);
                if extra_len > 0 {
                    self.extradata = data[18..18 + extra_len].to_vec();
                }
            }
            self.es_type = EsCategory::Audio;
        }
    }

    pub fn set_channels(&mut self, channels: u16) {
        self.formatex.channels = channels;
    }

    pub fn set_packet_size(&mut self, packet_size: u16) {
        self.formatex.block_align = packet_size;
    }

    pub fn set_sampling_rate(&mut self, rate: u32) {
        self.formatex.samples_per_sec = rate;
    }

    pub fn set_bits_per_sample(&mut self, bps: u16) {
        self.formatex.bits_per_sample = bps;
    }

    pub fn set_audio_tag(&mut self, tag: u16) {
        self.fourcc = wf_tag_to_fourcc(tag);
    }

    /// Mirrors `CodecParameters::initAndFillEsFmt`.
    pub fn init_and_fill_es_fmt(&self) -> EsFormat {
        let mut fmt = EsFormat::new(self.es_type, self.fourcc);
        fmt.original_fourcc = fmt.codec;
        match fmt.cat {
            EsCategory::Video => {
                let raw = fmt.codec.to_bytes();
                if &raw == b"AVC1" || &raw == b"AVCB" || &raw == b"H264" {
                    fmt.codec = CODEC_H264;
                } else if &raw == b"WVC1" {
                    fmt.codec = CODEC_VC1;
                }
                fmt.extra = self.extradata.clone();
            }
            EsCategory::Audio => {
                let raw = fmt.codec.to_bytes();
                if &raw == b"AACL" {
                    fmt.codec = CODEC_MP4A;
                }
                fmt.audio.channels = self.formatex.channels as u32;
                fmt.audio.rate = self.formatex.samples_per_sec;
                fmt.audio.bits_per_sample = self.formatex.bits_per_sample as u32;
                fmt.audio.block_align = self.formatex.block_align as u32;
                fmt.bitrate = self.formatex.avg_bytes_per_sec.saturating_mul(8);
                fmt.extra = self.extradata.clone();
            }
            EsCategory::Spu | EsCategory::Unknown | EsCategory::Data => {}
        }
        fmt
    }
}

fn decode_hex(s: &str) -> Vec<u8> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        let hex_str = std::str::from_utf8(pair).unwrap_or("00");
        let val = u8::from_str_radix(hex_str, 16).unwrap_or(0);
        out.push(val);
    }
    out
}

fn wf_tag_to_fourcc(tag: u16) -> VlcFourcc {
    match tag {
        0x0001 => VlcFourcc::from_bytes(*b"s16l"),
        0x0050 | 0x0055 => CODEC_MP3,
        0x00FF | 0x1610 => CODEC_MP4A,
        0x0160 | 0x0161 => CODEC_WMA2,
        0x0162 => CODEC_WMAP,
        0x2000 => CODEC_A52,
        _ => VlcFourcc(0),
    }
}

// ---------------------------------------------------------------------------
// MemoryChunkSource / SegmentChunk / QualityLevel
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ChunkType {
    Init,
    Media,
    Index,
    Playlist,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MemoryChunkSource {
    pub chunk_type: ChunkType,
    pub frame: VlcFrame,
}

impl MemoryChunkSource {
    pub fn new(chunk_type: ChunkType, frame: VlcFrame) -> Self {
        Self { chunk_type, frame }
    }

    pub fn bytes(&self) -> &[u8] {
        &self.frame.data
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SegmentChunk {
    pub source: MemoryChunkSource,
    pub representation_id: String,
}

impl SegmentChunk {
    pub fn new(source: MemoryChunkSource, representation_id: impl Into<String>) -> Self {
        Self {
            source,
            representation_id: representation_id.into(),
        }
    }

    pub fn into_frame(self) -> VlcFrame {
        self.source.frame
    }

    pub fn bytes(&self) -> &[u8] {
        self.source.bytes()
    }
}

/// Representation / QualityLevel descriptor holding `CodecParameters`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct QualityLevel {
    pub id: String,
    pub bitrate: u64,
    pub codec_parameters: CodecParameters,
}

impl QualityLevel {
    pub fn new(id: impl Into<String>, codec_parameters: CodecParameters) -> Self {
        Self {
            id: id.into(),
            bitrate: 0,
            codec_parameters,
        }
    }

    pub fn codec_parameters(&self) -> &CodecParameters {
        &self.codec_parameters
    }
}

// ---------------------------------------------------------------------------
// ISO BMFF / Fragmented MP4 Muxer (`libmp4mux` subset for Init Segment)
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Mp4MuxOptions(pub u32);

impl Mp4MuxOptions {
    pub const NONE: Self = Self(0);
    pub const FRAGMENTED: Self = Self(1 << 0);
    pub const QUICKTIME: Self = Self(1 << 1);
    pub const USE64BITEXT: Self = Self(1 << 2);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }
}

/// Big-endian MP4 box builder (`bo_t` in `vlc_boxes.h`).
#[derive(Debug, Clone, Default)]
struct BoxWriter {
    buf: Vec<u8>,
}

impl BoxWriter {
    fn new_box(fcc: &[u8; 4]) -> Self {
        let mut w = Self {
            buf: Vec::with_capacity(64),
        };
        w.add_u32(0); // placeholder size
        w.buf.extend_from_slice(fcc);
        w
    }

    fn new_full_box(fcc: &[u8; 4], version: u8, flags: u32) -> Self {
        let mut w = Self::new_box(fcc);
        w.add_u8(version);
        w.add_u24(flags);
        w
    }

    fn add_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    fn add_u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    fn add_u24(&mut self, v: u32) {
        let b = v.to_be_bytes();
        self.buf.extend_from_slice(&b[1..4]);
    }

    fn add_u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    fn add_u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    fn add_fourcc(&mut self, fcc: VlcFourcc) {
        self.buf.extend_from_slice(&fcc.to_bytes());
    }

    fn add_bytes(&mut self, data: &[u8]) {
        self.buf.extend_from_slice(data);
    }

    fn fix_size(&mut self) {
        let len = self.buf.len() as u32;
        self.buf[0..4].copy_from_slice(&len.to_be_bytes());
    }

    fn gather(&mut self, mut child: BoxWriter) {
        child.fix_size();
        self.buf.extend_from_slice(&child.buf);
    }

    fn finish(mut self) -> Vec<u8> {
        self.fix_size();
        self.buf
    }
}

#[derive(Debug, Clone)]
struct Mp4MuxTrack {
    track_id: u32,
    fmt: EsFormat,
    timescale: u32,
    read_duration: VlcTick,
    trex_default_length: VlcTick,
    trex_default_size: u32,
}

#[derive(Debug, Clone)]
struct Mp4MuxHandle {
    options: Mp4MuxOptions,
    tracks: Vec<Mp4MuxTrack>,
    major_brand: VlcFourcc,
    minor_version: u32,
    extra_brands: Vec<VlcFourcc>,
}

impl Mp4MuxHandle {
    fn new(options: Mp4MuxOptions) -> Self {
        Self {
            options,
            tracks: Vec::new(),
            major_brand: VlcFourcc(0),
            minor_version: 0,
            extra_brands: Vec::new(),
        }
    }

    fn set_brand(&mut self, major: VlcFourcc, minor: u32) {
        self.major_brand = major;
        self.minor_version = minor;
        if let Some(pos) = self.extra_brands.iter().position(|&b| b == major) {
            self.extra_brands.remove(pos);
        }
        self.extra_brands.insert(0, major);
    }

    fn add_extra_brand(&mut self, brand: VlcFourcc) {
        if !self.extra_brands.contains(&brand) {
            self.extra_brands.push(brand);
        }
    }

    fn add_extra_brand_for_format(&mut self, fmt: &EsFormat) {
        if fmt.codec == CODEC_H264 {
            self.add_extra_brand(BRAND_AVC1);
        } else if fmt.codec == CODEC_HEVC {
            self.add_extra_brand(BRAND_HEVC);
        } else if fmt.codec == CODEC_AV1 {
            self.add_extra_brand(BRAND_AV01);
            self.add_extra_brand(BRAND_ISO6);
        } else if fmt.codec == CODEC_MP3
            || fmt.codec == CODEC_MP2
            || fmt.codec == CODEC_MPGA
            || fmt.codec == CODEC_MP4V
        {
            self.add_extra_brand(BRAND_MP41);
        } else if fmt.codec == CODEC_MP4A {
            self.add_extra_brand(BRAND_MP41);
            if self.tracks.len() == 1 {
                self.add_extra_brand(BRAND_M4A);
            }
        }
    }

    fn add_track(&mut self, track_id: u32, fmt: &EsFormat, timescale: u32) -> Option<usize> {
        if track_id == 0 {
            return None;
        }
        let idx = self.tracks.len();
        self.tracks.push(Mp4MuxTrack {
            track_id,
            fmt: fmt.clone(),
            timescale,
            read_duration: 0,
            trex_default_length: 1,
            trex_default_size: 1,
        });
        self.add_extra_brand_for_format(fmt);
        Some(idx)
    }

    fn force_track_duration(&mut self, idx: usize, duration: VlcTick) {
        if let Some(t) = self.tracks.get_mut(idx) {
            t.read_duration = duration;
        }
    }

    fn get_ftyp(&self) -> Vec<u8> {
        let mut ftyp = BoxWriter::new_box(b"ftyp");
        ftyp.add_fourcc(self.major_brand);
        ftyp.add_u32(self.minor_version);
        for &brand in &self.extra_brands {
            ftyp.add_fourcc(brand);
        }
        ftyp.finish()
    }

    fn get_moov(&mut self, movie_duration_ticks: VlcTick) -> Vec<u8> {
        let movie_timescale = if self.tracks.len() == 1 {
            self.tracks[0].timescale.max(1)
        } else {
            DEFAULT_MOVIE_TIMESCALE
        };
        let is_fragmented = self.options.contains(Mp4MuxOptions::FRAGMENTED);
        let is_quicktime = self.options.contains(Mp4MuxOptions::QUICKTIME);
        let use_64bit = self.options.contains(Mp4MuxOptions::USE64BITEXT);

        let mut duration_ticks = movie_duration_ticks;
        if duration_ticks == 0 && !is_fragmented {
            for t in &self.tracks {
                duration_ticks = duration_ticks.max(t.read_duration);
            }
        }
        let i_movie_duration = samples_from_vlc_tick(duration_ticks, movie_timescale).max(0) as u64;

        let mut moov = BoxWriter::new_box(b"moov");

        // /moov/mvhd
        let mut mvhd = if !use_64bit {
            let mut b = BoxWriter::new_full_box(b"mvhd", 0, 0);
            b.add_u32(0); // creation time
            b.add_u32(0); // modification time
            b.add_u32(movie_timescale);
            b.add_u32(i_movie_duration as u32);
            b
        } else {
            let mut b = BoxWriter::new_full_box(b"mvhd", 1, 0);
            b.add_u64(0);
            b.add_u64(0);
            b.add_u32(movie_timescale);
            b.add_u64(i_movie_duration);
            b
        };
        mvhd.add_u32(0x0001_0000); // rate 1.0
        mvhd.add_u16(0x0100); // volume 1.0
        mvhd.add_u16(0); // reserved
        mvhd.add_u32(0);
        mvhd.add_u32(0);
        const IDENTITY_MATRIX: [u32; 9] = [0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x4000_0000];
        for v in IDENTITY_MATRIX {
            mvhd.add_u32(v);
        }
        for _ in 0..6 {
            mvhd.add_u32(0); // pre-defined
        }
        let next_track_id = self
            .tracks
            .last()
            .map(|t| t.track_id.saturating_add(1))
            .unwrap_or(1);
        mvhd.add_u32(next_track_id);
        moov.gather(mvhd);

        // /moov/trak (per track)
        for track_idx in 0..self.tracks.len() {
            let track = &self.tracks[track_idx];
            let stream_duration: u64 = if !is_fragmented {
                samples_from_vlc_tick(track.read_duration, movie_timescale).max(0) as u64
            } else {
                0
            };

            let mut trak = BoxWriter::new_box(b"trak");

            // tkhd
            let tkhd_flags = if is_quicktime { 0x0f } else { 0x01 };
            let mut tkhd = if !use_64bit {
                let mut b = BoxWriter::new_full_box(b"tkhd", 0, tkhd_flags);
                b.add_u32(0);
                b.add_u32(0);
                b.add_u32(track.track_id);
                b.add_u32(0);
                b.add_u32(stream_duration as u32);
                b
            } else {
                let mut b = BoxWriter::new_full_box(b"tkhd", 1, tkhd_flags);
                b.add_u64(0);
                b.add_u64(0);
                b.add_u32(track.track_id);
                b.add_u32(0);
                b.add_u64(stream_duration);
                b
            };
            tkhd.add_u32(0);
            tkhd.add_u32(0);
            tkhd.add_u16(0); // layer
            tkhd.add_u16(0); // alternate_group
            tkhd.add_u16(if track.fmt.cat == EsCategory::Audio { 0x0100 } else { 0 });
            tkhd.add_u16(0); // reserved
            for v in IDENTITY_MATRIX {
                tkhd.add_u32(v);
            }
            match track.fmt.cat {
                EsCategory::Audio => {
                    tkhd.add_u32(0);
                    tkhd.add_u32(0);
                }
                EsCategory::Video => {
                    tkhd.add_u32(track.fmt.video.display_width() << 16);
                    tkhd.add_u32(track.fmt.video.visible_height << 16);
                }
                _ => {
                    let (w, h) = self
                        .tracks
                        .iter()
                        .find(|tk| tk.fmt.cat == EsCategory::Video)
                        .map(|tk| (tk.fmt.video.display_width(), tk.fmt.video.visible_height))
                        .unwrap_or((320, 200));
                    tkhd.add_u32(w << 16);
                    tkhd.add_u32(h << 16);
                }
            }
            trak.gather(tkhd);

            // mdia
            let mut mdia = BoxWriter::new_box(b"mdia");
            let track_ts = track.timescale.max(1);
            let mdhd_dur = stream_duration.saturating_mul(track_ts as u64) / movie_timescale as u64;
            let mut mdhd = if !use_64bit {
                let mut b = BoxWriter::new_full_box(b"mdhd", 0, 0);
                b.add_u32(0);
                b.add_u32(0);
                b.add_u32(track_ts);
                b.add_u32(mdhd_dur as u32);
                b
            } else {
                let mut b = BoxWriter::new_full_box(b"mdhd", 1, 0);
                b.add_u64(0);
                b.add_u64(0);
                b.add_u32(track_ts);
                b.add_u64(mdhd_dur);
                b
            };
            mdhd.add_u16(pack_iso639_language(track.fmt.language.as_deref()));
            mdhd.add_u16(0); // pre-defined
            mdia.gather(mdhd);

            // hdlr
            let mut hdlr = BoxWriter::new_full_box(b"hdlr", 0, 0);
            if is_quicktime {
                hdlr.add_bytes(b"mhlr");
            } else {
                hdlr.add_u32(0);
            }
            let (handler_fcc, handler_name): (&[u8; 4], &[u8; 12]) = match track.fmt.cat {
                EsCategory::Audio => (b"soun", b"SoundHandler"),
                EsCategory::Video => (b"vide", b"VideoHandler"),
                EsCategory::Spu => {
                    let fcc = if track.fmt.codec == CODEC_TX3G {
                        if is_quicktime { b"sbtl" } else { b"text" }
                    } else if track.fmt.codec == CODEC_TTML {
                        b"sbtl"
                    } else if track.fmt.codec == CODEC_SPU {
                        b"subp"
                    } else {
                        b"text"
                    };
                    (fcc, b"Text Handler")
                }
                _ => (b"data", b"Data Handler"),
            };
            hdlr.add_bytes(handler_fcc);
            hdlr.add_u32(0);
            hdlr.add_u32(0);
            hdlr.add_u32(0);
            if is_quicktime {
                hdlr.add_u8(12);
            }
            hdlr.add_bytes(handler_name);
            if !is_quicktime {
                hdlr.add_u8(0);
            }
            mdia.gather(hdlr);

            // minf
            let mut minf = BoxWriter::new_box(b"minf");
            match track.fmt.cat {
                EsCategory::Audio => {
                    let mut smhd = BoxWriter::new_full_box(b"smhd", 0, 0);
                    smhd.add_u16(0); // balance
                    smhd.add_u16(0); // reserved
                    minf.gather(smhd);
                }
                EsCategory::Video => {
                    let mut vmhd = BoxWriter::new_full_box(b"vmhd", 0, 1);
                    vmhd.add_u16(0); // graphicsmode
                    vmhd.add_u16(0);
                    vmhd.add_u16(0);
                    vmhd.add_u16(0);
                    minf.gather(vmhd);
                }
                _ => {}
            }

            // dinf -> dref -> url
            let mut dinf = BoxWriter::new_box(b"dinf");
            let mut dref = BoxWriter::new_full_box(b"dref", 0, 0);
            dref.add_u32(1);
            let url = BoxWriter::new_full_box(b"url ", 0, 0x01);
            dref.gather(url);
            dinf.gather(dref);
            minf.gather(dinf);

            // stbl
            minf.gather(build_stbl_box(&track.fmt));
            mdia.gather(minf);
            trak.gather(mdia);
            moov.gather(trak);
        }

        // /moov/mvex (when FRAGMENTED)
        if is_fragmented {
            let mut mvex = BoxWriter::new_box(b"mvex");
            if i_movie_duration != 0 {
                let mut mehd = BoxWriter::new_full_box(b"mehd", if use_64bit { 1 } else { 0 }, 0);
                if use_64bit {
                    mehd.add_u64(i_movie_duration);
                } else {
                    mehd.add_u32(i_movie_duration as u32);
                }
                mvex.gather(mehd);
            }
            for track in &mut self.tracks {
                track.trex_default_length = 1;
                track.trex_default_size = 1;
                let mut trex = BoxWriter::new_full_box(b"trex", 0, 0);
                trex.add_u32(track.track_id);
                trex.add_u32(1); // sample_description_index
                trex.add_u32(samples_from_vlc_tick(track.trex_default_length, track.timescale) as u32);
                trex.add_u32(track.trex_default_size);
                trex.add_u32(0); // sample flags
                mvex.gather(trex);
            }
            moov.gather(mvex);
        }

        moov.finish()
    }
}

fn build_stbl_box(fmt: &EsFormat) -> BoxWriter {
    let mut stbl = BoxWriter::new_box(b"stbl");

    // stsd
    let mut stsd = BoxWriter::new_full_box(b"stsd", 0, 0);
    stsd.add_u32(1); // entry count
    match fmt.cat {
        EsCategory::Video => {
            let entry_fcc = if fmt.codec == CODEC_H264 {
                *b"avc1"
            } else if fmt.codec == CODEC_HEVC {
                *b"hvc1"
            } else if fmt.codec == CODEC_VC1 {
                *b"vc-1"
            } else if fmt.codec == CODEC_AV1 {
                *b"av01"
            } else {
                fmt.codec.to_bytes()
            };
            let mut sample = BoxWriter::new_box(&entry_fcc);
            sample.add_bytes(&[0u8; 6]); // reserved
            sample.add_u16(1); // data_reference_index
            sample.add_u16(0); // pre_defined
            sample.add_u16(0); // reserved
            sample.add_bytes(&[0u8; 12]); // pre_defined[3]
            sample.add_u16(fmt.video.width.min(u16::MAX as u32) as u16);
            sample.add_u16(fmt.video.height.min(u16::MAX as u32) as u16);
            sample.add_u32(0x0048_0000); // horizresolution 72 dpi
            sample.add_u32(0x0048_0000); // vertresolution 72 dpi
            sample.add_u32(0); // reserved
            sample.add_u16(1); // frame_count
            sample.add_bytes(&[0u8; 32]); // compressorname
            sample.add_u16(0x0018); // depth
            sample.add_u16(0xFFFF); // pre_defined (-1)
            if !fmt.extra.is_empty() {
                let config_fcc = if fmt.codec == CODEC_H264 {
                    b"avcC"
                } else if fmt.codec == CODEC_HEVC {
                    b"hvcC"
                } else if fmt.codec == CODEC_VC1 {
                    b"dvc1"
                } else {
                    b"glbl"
                };
                let mut cfg = BoxWriter::new_box(config_fcc);
                cfg.add_bytes(&fmt.extra);
                sample.gather(cfg);
            }
            stsd.gather(sample);
        }
        EsCategory::Audio => {
            let entry_fcc = if fmt.codec == CODEC_MP4A {
                *b"mp4a"
            } else if fmt.codec == CODEC_WMAP || fmt.codec == CODEC_WMA2 {
                *b"wma "
            } else if fmt.codec == CODEC_A52 {
                *b"ac-3"
            } else if fmt.codec == CODEC_EAC3 {
                *b"ec-3"
            } else {
                fmt.codec.to_bytes()
            };
            let mut sample = BoxWriter::new_box(&entry_fcc);
            sample.add_bytes(&[0u8; 6]); // reserved
            sample.add_u16(1); // data_reference_index
            sample.add_u16(0); // version
            sample.add_u16(0); // revision
            sample.add_u32(0); // vendor
            let channels = if fmt.audio.channels > 0 {
                fmt.audio.channels.min(u16::MAX as u32) as u16
            } else {
                2
            };
            let bps = if fmt.audio.bits_per_sample > 0 {
                fmt.audio.bits_per_sample.min(u16::MAX as u32) as u16
            } else {
                16
            };
            let rate = if fmt.audio.rate > 0 {
                fmt.audio.rate
            } else {
                48_000
            };
            sample.add_u16(channels);
            sample.add_u16(bps);
            sample.add_u16(0); // pre_defined
            sample.add_u16(0); // reserved
            sample.add_u32(rate << 16);
            if !fmt.extra.is_empty() && fmt.codec == CODEC_MP4A {
                let mut esds = BoxWriter::new_full_box(b"esds", 0, 0);
                esds.add_bytes(&fmt.extra);
                sample.gather(esds);
            } else if !fmt.extra.is_empty() {
                let mut wfex = BoxWriter::new_box(b"wfex");
                wfex.add_bytes(&fmt.extra);
                sample.gather(wfex);
            }
            stsd.gather(sample);
        }
        _ => {
            let entry_fcc = if fmt.codec.0 != 0 {
                fmt.codec.to_bytes()
            } else {
                *b"stpp"
            };
            let mut sample = BoxWriter::new_box(&entry_fcc);
            sample.add_bytes(&[0u8; 6]);
            sample.add_u16(1);
            stsd.gather(sample);
        }
    }
    stbl.gather(stsd);

    // Empty sample tables for fragmented initialization segment
    let mut stts = BoxWriter::new_full_box(b"stts", 0, 0);
    stts.add_u32(0);
    stbl.gather(stts);

    let mut stsc = BoxWriter::new_full_box(b"stsc", 0, 0);
    stsc.add_u32(0);
    stbl.gather(stsc);

    let mut stsz = BoxWriter::new_full_box(b"stsz", 0, 0);
    stsz.add_u32(0);
    stsz.add_u32(0);
    stbl.gather(stsz);

    let mut stco = BoxWriter::new_full_box(b"stco", 0, 0);
    stco.add_u32(0);
    stbl.gather(stco);

    stbl
}

fn pack_iso639_language(lang: Option<&str>) -> u16 {
    let Some(s) = lang else {
        return 0;
    };
    let lower = s.to_ascii_lowercase();
    let normalized = match lower.as_str() {
        "en" => "eng",
        "fr" => "fre",
        "de" => "ger",
        "es" => "spa",
        "it" => "ita",
        "pt" => "por",
        "ja" => "jpn",
        "zh" => "zho",
        other => other,
    };
    let b = normalized.as_bytes();
    if b.len() >= 3 && b[0].is_ascii_lowercase() && b[1].is_ascii_lowercase() && b[2].is_ascii_lowercase()
    {
        (((b[0] - 0x60) as u16) << 10)
            | (((b[1] - 0x60) as u16) << 5)
            | ((b[2] - 0x60) as u16)
    } else {
        0
    }
}

/// Mirrors `mp4mux_CanMux(NULL, &fmt, VLC_FOURCC('s','m','o','o'), true)`.
pub fn mp4mux_can_mux(fmt: &EsFormat, brand: VlcFourcc, fragmented: bool) -> bool {
    if fmt.codec == CODEC_H264 {
        // libmp4mux expects Annex B (not avcC starting with version byte 0x01)
        if fmt.extra.first().copied() == Some(0x01) {
            return false;
        }
        return true;
    }
    if fmt.codec == CODEC_HEVC || fmt.codec == CODEC_VVC {
        return !fmt.extra.is_empty();
    }
    if fmt.codec == CODEC_MP4A {
        return !fmt.extra.is_empty();
    }
    if fmt.codec == CODEC_OPUS || fmt.codec == CODEC_FLAC {
        return brand != BRAND_QT && !fmt.extra.is_empty();
    }
    if fmt.codec == CODEC_SPU {
        return brand != BRAND_QT;
    }
    if fmt.codec == CODEC_TTML {
        return true;
    }
    if fmt.codec == CODEC_SUBT
        || fmt.codec == CODEC_QTXT
        || fmt.codec == CODEC_TX3G
        || fmt.codec == CODEC_WEBVTT
    {
        return !fragmented;
    }
    matches!(
        fmt.codec,
        CODEC_VC1
            | CODEC_WMAP
            | CODEC_WMA2
            | CODEC_AV1
            | CODEC_MP4V
            | CODEC_MPGA
            | CODEC_MP2
            | CODEC_MP3
            | CODEC_A52
            | CODEC_EAC3
            | CODEC_DTS
    ) || matches!(&fmt.codec.to_bytes(), b"s16l" | b"s16b" | b"u8  ")
}

// ---------------------------------------------------------------------------
// ForgedInitSegment (`ForgedInitSegment.hpp` / `ForgedInitSegment.cpp`)
// ---------------------------------------------------------------------------

/// Forged MP4 initialization segment for Microsoft Smooth Streaming.
///
/// Mirrors `smooth::playlist::ForgedInitSegment` in `ForgedInitSegment.cpp`.
#[derive(Clone, Eq, PartialEq)]
pub struct ForgedInitSegment {
    parent_url: Option<String>,
    segment_type: String,
    language: String,
    width: u32,
    height: u32,
    track_id: u32,
    timescale: Timescale,
    duration: VlcTick,
}

impl fmt::Debug for ForgedInitSegment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ForgedInitSegment")
            .field("parent_url", &self.parent_url)
            .field("type", &self.segment_type)
            .field("language", &self.language)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("track_id", &self.track_id)
            .field("timescale", &self.timescale)
            .field("duration", &self.duration)
            .finish()
    }
}

impl ForgedInitSegment {
    /// Mirrors `ForgedInitSegment::ForgedInitSegment(parent, type_, timescale_, duration_)`.
    pub fn new(
        parent_url: Option<String>,
        segment_type: impl Into<String>,
        timescale: u64,
        duration: VlcTick,
    ) -> Self {
        Self {
            parent_url,
            segment_type: segment_type.into(),
            language: String::new(),
            width: 0,
            height: 0,
            track_id: 1,
            timescale: Timescale::new(timescale),
            duration,
        }
    }

    /// Mirrors `ForgedInitSegment::setVideoSize(unsigned w, unsigned h)`.
    pub fn set_video_size(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
    }

    /// Mirrors `ForgedInitSegment::setTrackID(unsigned i)`.
    pub fn set_track_id(&mut self, track_id: u32) {
        self.track_id = track_id;
    }

    /// Mirrors `ForgedInitSegment::setLanguage(const std::string &lang)`.
    pub fn set_language(&mut self, lang: impl Into<String>) {
        self.language = lang.into();
    }

    pub fn parent_url(&self) -> Option<&str> {
        self.parent_url.as_deref()
    }

    pub fn segment_type(&self) -> &str {
        &self.segment_type
    }

    pub fn language(&self) -> &str {
        &self.language
    }

    pub fn video_size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn track_id(&self) -> u32 {
        self.track_id
    }

    pub fn timescale(&self) -> Timescale {
        self.timescale
    }

    pub fn duration(&self) -> VlcTick {
        self.duration
    }

    /// Synthesizes the `ftyp` + `moov` MP4 initialization segment from `codec_parameters`.
    ///
    /// Mirrors `ForgedInitSegment::buildMoovBox(const CodecParameters &)`.
    pub fn build_moov_box(&self, codec_parameters: &CodecParameters) -> Option<VlcFrame> {
        let mut fmt = codec_parameters.init_and_fill_es_fmt();
        if fmt.cat == EsCategory::Video {
            fmt.video.width = self.width;
            fmt.video.height = self.height;
            fmt.video.visible_width = self.width;
            fmt.video.visible_height = self.height;
        }

        if !self.language.is_empty() {
            fmt.language = Some(self.language.clone());
        }

        let mut muxh = Mp4MuxHandle::new(Mp4MuxOptions::FRAGMENTED);
        if mp4mux_can_mux(&fmt, BRAND_SMOO, true) {
            // Upstream always uses track ID 0x01 ("Will always be 1st and unique track;
            // tfhd patched on block read").
            if let Some(track_idx) = muxh.add_track(0x01, &fmt, self.timescale.as_u32_clamped()) {
                muxh.force_track_duration(track_idx, self.duration);
            }
        }

        let moov = muxh.get_moov(self.timescale.to_time(self.duration));

        muxh.set_brand(BRAND_ISML, 0x01);
        muxh.add_extra_brand(BRAND_ISOM);
        muxh.add_extra_brand(BRAND_PIFF);
        muxh.add_extra_brand(BRAND_ISO2);
        muxh.add_extra_brand(BRAND_SMOO);

        let ftyp = muxh.get_ftyp();
        let mut gathered = Vec::with_capacity(ftyp.len() + moov.len());
        gathered.extend_from_slice(&ftyp);
        gathered.extend_from_slice(&moov);

        Some(VlcFrame::new(gathered))
    }

    /// Forges an in-memory initialization `SegmentChunk` for the given `QualityLevel`.
    ///
    /// Mirrors `ForgedInitSegment::toChunk(SharedResources *, size_t, BaseRepresentation *)`.
    pub fn to_chunk(&self, quality_level: &QualityLevel) -> Option<SegmentChunk> {
        let moov = self.build_moov_box(quality_level.codec_parameters())?;
        let source = MemoryChunkSource::new(ChunkType::Init, moov);
        Some(SegmentChunk::new(source, quality_level.id.clone()))
    }

    /// Checked variant returning `VlcResult<SegmentChunk>`.
    pub fn to_chunk_checked(&self, quality_level: &QualityLevel) -> VlcResult<SegmentChunk> {
        self.to_chunk(quality_level)
            .ok_or_else(|| VlcError::Generic("failed to forge smooth init segment".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find_child_box<'a>(data: &'a [u8], target: &[u8; 4]) -> Option<&'a [u8]> {
        let mut offset = 0usize;
        while offset + 8 <= data.len() {
            let size = u32::from_be_bytes([
                data[offset],
                data[offset + 1],
                data[offset + 2],
                data[offset + 3],
            ]) as usize;
            if size < 8 || offset + size > data.len() {
                return None;
            }
            if &data[offset + 4..offset + 8] == target {
                return Some(&data[offset..offset + size]);
            }
            offset += size;
        }
        None
    }

    #[test]
    fn video_h264_forged_init_segment_builds_ftyp_and_moov() {
        let mut seg = ForgedInitSegment::new(
            Some("https://example.invalid/Manifest".into()),
            "video",
            10_000_000,
            20_000_000,
        );
        seg.set_video_size(1920, 1080);
        seg.set_language("eng");

        let mut cp = CodecParameters::new();
        cp.set_fourcc("H264");
        // Annex B SPS NAL unit (starts with 0x00 0x00 0x00 0x01)
        cp.set_codec_private_data("000000016742E01E");
        let lvl = QualityLevel::new("video-1080p", cp);

        let chunk = seg.to_chunk(&lvl).expect("init chunk should be forged");
        assert_eq!(chunk.source.chunk_type, ChunkType::Init);
        assert_eq!(chunk.representation_id, "video-1080p");

        let bytes = chunk.bytes();
        let ftyp = find_child_box(bytes, b"ftyp").expect("ftyp box present");
        assert_eq!(&ftyp[8..12], b"isml");
        assert_eq!(u32::from_be_bytes([ftyp[12], ftyp[13], ftyp[14], ftyp[15]]), 1);
        let brands: Vec<&[u8]> = ftyp[16..].chunks_exact(4).collect();
        assert_eq!(
            brands,
            vec![
                b"isml".as_slice(),
                b"avc1".as_slice(),
                b"isom".as_slice(),
                b"piff".as_slice(),
                b"iso2".as_slice(),
                b"smoo".as_slice(),
            ]
        );

        let moov = find_child_box(bytes, b"moov").expect("moov box present");
        assert!(find_child_box(&moov[8..], b"mvhd").is_some());
        let trak = find_child_box(&moov[8..], b"trak").expect("trak box present");
        let tkhd = find_child_box(&trak[8..], b"tkhd").expect("tkhd box present");
        // tkhd width/height are fixed-point 16.16 at the end of tkhd (v0 size = 92)
        let w = u32::from_be_bytes([tkhd[84], tkhd[85], tkhd[86], tkhd[87]]) >> 16;
        let h = u32::from_be_bytes([tkhd[88], tkhd[89], tkhd[90], tkhd[91]]) >> 16;
        assert_eq!((w, h), (1920, 1080));

        let mdia = find_child_box(&trak[8..], b"mdia").expect("mdia box present");
        let mdhd = find_child_box(&mdia[8..], b"mdhd").expect("mdhd box present");
        let mdhd_ts = u32::from_be_bytes([mdhd[20], mdhd[21], mdhd[22], mdhd[23]]);
        assert_eq!(mdhd_ts, 10_000_000);
        let packed_lang = u16::from_be_bytes([mdhd[28], mdhd[29]]);
        assert_eq!(packed_lang, ((5u16) << 10) | ((14u16) << 5) | 7u16); // "eng"

        let mvex = find_child_box(&moov[8..], b"mvex").expect("mvex box present");
        assert!(find_child_box(&mvex[8..], b"mehd").is_some());
        assert!(find_child_box(&mvex[8..], b"trex").is_some());
    }

    #[test]
    fn audio_aac_forged_init_segment_sets_sound_handler_and_m4a_brand() {
        let mut seg = ForgedInitSegment::new(None, "audio", 48_000, 96_000);
        seg.set_language("fr");

        let mut cp = CodecParameters::new();
        cp.set_fourcc("AACL");
        cp.set_channels(2);
        cp.set_sampling_rate(48_000);
        cp.set_bits_per_sample(16);
        cp.set_codec_private_data("1190");
        let lvl = QualityLevel::new("audio-128k", cp);

        let chunk = seg.to_chunk(&lvl).expect("audio init chunk should succeed");
        let bytes = chunk.bytes();
        let ftyp = find_child_box(bytes, b"ftyp").expect("ftyp present");
        let brands: Vec<&[u8]> = ftyp[16..].chunks_exact(4).collect();
        assert!(brands.contains(&b"mp41".as_slice()));
        assert!(brands.contains(&b"M4A ".as_slice()));
        assert!(brands.contains(&b"smoo".as_slice()));

        let moov = find_child_box(bytes, b"moov").expect("moov present");
        let trak = find_child_box(&moov[8..], b"trak").expect("trak present");
        let mdia = find_child_box(&trak[8..], b"mdia").expect("mdia present");
        let hdlr = find_child_box(&mdia[8..], b"hdlr").expect("hdlr present");
        assert_eq!(&hdlr[16..20], b"soun");
        let minf = find_child_box(&mdia[8..], b"minf").expect("minf present");
        assert!(find_child_box(&minf[8..], b"smhd").is_some());
    }

    #[test]
    fn can_mux_rejects_avcc_and_missing_aac_extradata_like_upstream() {
        let mut h264_avcc = EsFormat::new(EsCategory::Video, CODEC_H264);
        h264_avcc.extra = vec![0x01, 0x42, 0xE0, 0x1E];
        assert!(!mp4mux_can_mux(&h264_avcc, BRAND_SMOO, true));

        let aac_empty = EsFormat::new(EsCategory::Audio, CODEC_MP4A);
        assert!(!mp4mux_can_mux(&aac_empty, BRAND_SMOO, true));

        // Even when can_mux is false, upstream ForgedInitSegment::buildMoovBox still
        // emits ftyp + moov (with 0 tracks).
        let seg = ForgedInitSegment::new(None, "audio", 10_000_000, 0);
        let mut cp = CodecParameters::new();
        cp.set_fourcc("AACL");
        let moov_frame = seg.build_moov_box(&cp).expect("still produces empty moov");
        let moov = find_child_box(&moov_frame.data, b"moov").expect("moov present");
        assert!(find_child_box(&moov[8..], b"trak").is_none());
    }

    #[test]
    fn timescale_and_setters_preserve_state() {
        let ts = Timescale::new(10_000_000);
        assert!(ts.is_valid());
        assert_eq!(ts.to_time(20_000_000), vlc_tick_from_sec(2));
        assert_eq!(ts.to_scaled(vlc_tick_from_sec(2)), 20_000_000);
        assert_eq!(Timescale::new(0).to_time(12345), 0);

        let mut seg = ForgedInitSegment::new(None, "video", 90_000, 180_000);
        assert_eq!(seg.track_id(), 1);
        seg.set_track_id(3);
        seg.set_video_size(1280, 720);
        seg.set_language("eng");
        assert_eq!(seg.track_id(), 3);
        assert_eq!(seg.video_size(), (1280, 720));
        assert_eq!(seg.language(), "eng");
        assert_eq!(seg.segment_type(), "video");
        assert_eq!(seg.duration(), 180_000);
    }
}
