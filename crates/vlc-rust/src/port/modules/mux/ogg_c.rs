//! Pure-Rust port of `videolan/vlc` `modules/mux/ogg.c` — Ogg/OGM muxer module.
//!
//! Upstream source: `modules/mux/ogg.c` (~1790 LOC)
//! Copyright (C) 2001, 2002, 2006 VLC authors and VideoLAN
//! Authors: Laurent Aimar <fenrir@via.ecp.fr>, Gildas Bazin <gbazin@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::VecDeque;

use crate::prelude::*;

// ============================================================================
// Module descriptor constants & configuration
// ============================================================================

/// Configuration prefix matching `SOUT_CFG_PREFIX`.
pub const SOUT_CFG_PREFIX: &str = "sout-ogg-";
/// Default index interval in milliseconds (`sout-ogg-indexintvl`).
pub const DEFAULT_INDEX_INTERVAL_MS: i64 = 1000;
/// Default index size ratio (`sout-ogg-indexratio`).
pub const DEFAULT_INDEX_RATIO: f32 = 1.0;

/// VLC version string used in OggDS comment packets (`PACKAGE_VERSION" stream output"`).
pub const PACKAGE_VERSION_STREAM_OUTPUT: &str = "4.0.0-dev stream output";

// ============================================================================
// Ogg Skeleton & OggDS constants
// ============================================================================

pub const FISHEAD_SIZE: usize = 80;
pub const FISBONE_BASE_SIZE: usize = 52;
pub const FISBONE_BASE_OFFSET: u32 = 44;
pub const INDEX_BASE_SIZE: usize = 42;
pub const VP8_HEADER_SIZE: usize = 26;

pub const PACKET_TYPE_HEADER: u8 = 0x01;
pub const PACKET_TYPE_COMMENT: u8 = 0x03;
pub const PACKET_IS_SYNCPOINT: u8 = 0x08;

/// Block/frame flags mirrored from `vlc_block.h` / `vlc_frame.h`.
pub const BLOCK_FLAG_HEADER: u32 = 1 << 0;
pub const BLOCK_FLAG_TYPE_I: u32 = 1 << 1;

/// ES priority constants mirrored from `vlc_es.h`.
pub const ES_PRIORITY_NOT_SELECTABLE: i32 = -1;
pub const ES_PRIORITY_MIN: i32 = 0;
pub const ES_PRIORITY_SELECTABLE_MIN: i32 = 1;

/// Microsoft FILETIME units per second (100 ns ticks).
pub const MSFTIME_PER_SEC: i64 = 10_000_000;

pub const XIPH_MAX_HEADER_COUNT: usize = 256;
pub const WAVE_FORMAT_UNKNOWN: u16 = 0x0000;

// ============================================================================
// FourCC codec constants (`vlc_fourcc.h`)
// ============================================================================

pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_MP1V: VlcFourcc = VlcFourcc::from_bytes(*b"mp1v");
pub const VLC_CODEC_MP2V: VlcFourcc = VlcFourcc::from_bytes(*b"mp2v");
pub const VLC_CODEC_DIV3: VlcFourcc = VlcFourcc::from_bytes(*b"DIV3");
pub const VLC_CODEC_MJPG: VlcFourcc = VlcFourcc::from_bytes(*b"MJPG");
pub const VLC_CODEC_WMV1: VlcFourcc = VlcFourcc::from_bytes(*b"WMV1");
pub const VLC_CODEC_WMV2: VlcFourcc = VlcFourcc::from_bytes(*b"WMV2");
pub const VLC_CODEC_WMV3: VlcFourcc = VlcFourcc::from_bytes(*b"WMV3");
pub const VLC_CODEC_DIRAC: VlcFourcc = VlcFourcc::from_bytes(*b"drac");
pub const VLC_CODEC_THEORA: VlcFourcc = VlcFourcc::from_bytes(*b"theo");
pub const VLC_CODEC_DAALA: VlcFourcc = VlcFourcc::from_bytes(*b"daal");
pub const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");

pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
pub const VLC_CODEC_SPEEX: VlcFourcc = VlcFourcc::from_bytes(*b"spx ");
pub const VLC_CODEC_FLAC: VlcFourcc = VlcFourcc::from_bytes(*b"flac");

pub const VLC_CODEC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");
pub const VLC_CODEC_CMML: VlcFourcc = VlcFourcc::from_bytes(*b"cmml");
pub const VLC_CODEC_KATE: VlcFourcc = VlcFourcc::from_bytes(*b"kate");

pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_WMA1: VlcFourcc = VlcFourcc::from_bytes(*b"WMA1");
pub const VLC_CODEC_WMA2: VlcFourcc = VlcFourcc::from_bytes(*b"WMA2");
pub const VLC_CODEC_WMAP: VlcFourcc = VlcFourcc::from_bytes(*b"WMAP");
pub const VLC_CODEC_WMAL: VlcFourcc = VlcFourcc::from_bytes(*b"WMAL");
pub const VLC_CODEC_WMAS: VlcFourcc = VlcFourcc::from_bytes(*b"WMAS");
pub const VLC_CODEC_ALAC: VlcFourcc = VlcFourcc::from_bytes(*b"alac");
pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
pub const VLC_CODEC_ADPCM_MS: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x00\x02");
pub const VLC_CODEC_ADPCM_IMA_WAV: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x00\x11");
pub const VLC_CODEC_AMR_NB: VlcFourcc = VlcFourcc::from_bytes(*b"samr");
pub const VLC_CODEC_AMR_WB: VlcFourcc = VlcFourcc::from_bytes(*b"sawb");

// ============================================================================
// Tick / sample / endian helpers
// ============================================================================

#[inline]
pub const fn msftime_from_sec(sec: i64) -> i64 {
    sec.saturating_mul(MSFTIME_PER_SEC)
}

#[inline]
pub const fn msftime_from_vlc_tick(tick: VlcTick) -> i64 {
    tick.saturating_mul(10)
}

#[inline]
pub const fn samples_from_vlc_tick(tick: VlcTick, sample_rate: i64) -> i64 {
    if sample_rate <= 0 {
        return 0;
    }
    ((tick as i128 * sample_rate as i128) / (CLOCK_FREQ as i128)) as i64
}

#[inline]
pub const fn vlc_tick_from_samples(samples: i64, sample_rate: i64) -> VlcTick {
    if sample_rate <= 0 {
        return 0;
    }
    ((samples as i128 * CLOCK_FREQ as i128) / (sample_rate as i128)) as VlcTick
}

#[inline]
fn set_wle(buf: &mut [u8], val: u16) {
    buf[..2].copy_from_slice(&val.to_le_bytes());
}

#[inline]
fn set_dwle(buf: &mut [u8], val: u32) {
    buf[..4].copy_from_slice(&val.to_le_bytes());
}

#[inline]
fn set_qwle(buf: &mut [u8], val: u64) {
    buf[..8].copy_from_slice(&val.to_le_bytes());
}

#[inline]
fn set_wbe(buf: &mut [u8], val: u16) {
    buf[..2].copy_from_slice(&val.to_be_bytes());
}

#[inline]
fn set_dwbe(buf: &mut [u8], val: u32) {
    buf[..4].copy_from_slice(&val.to_be_bytes());
}

#[inline]
fn get_wbe(buf: &[u8]) -> u16 {
    u16::from_be_bytes([buf[0], buf[1]])
}

/// Maps a VLC audio FourCC to a WAVE format tag (`vlc_codecs.h:fourcc_to_wf_tag`).
pub fn fourcc_to_wf_tag(fcc: VlcFourcc) -> u16 {
    const TABLE: &[(u16, VlcFourcc)] = &[
        (0x0001, VlcFourcc::from_bytes(*b"araw")),
        (0x0001, VLC_CODEC_S8),
        (0x0001, VLC_CODEC_S16L),
        (0x0001, VLC_CODEC_S24L),
        (0x0001, VLC_CODEC_S32L),
        (0x0002, VLC_CODEC_ADPCM_MS),
        (0x0003, VlcFourcc::from_bytes(*b"aflt")),
        (0x0003, VLC_CODEC_F32L),
        (0x0003, VLC_CODEC_F64L),
        (0x0006, VLC_CODEC_ALAW),
        (0x0007, VLC_CODEC_MULAW),
        (0x0011, VLC_CODEC_ADPCM_IMA_WAV),
        (0x0055, VLC_CODEC_MP3),
        (0x0050, VLC_CODEC_MPGA),
        (0x0057, VLC_CODEC_AMR_NB),
        (0x0058, VLC_CODEC_AMR_WB),
        (0x2000, VLC_CODEC_A52),
        (0x0160, VLC_CODEC_WMA1),
        (0x0161, VLC_CODEC_WMA2),
        (0x0162, VLC_CODEC_WMAP),
        (0x0163, VLC_CODEC_WMAL),
        (0x000A, VLC_CODEC_WMAS),
        (0x2001, VLC_CODEC_DTS),
        (0x00FF, VLC_CODEC_MP4A),
        (0x6c61, VLC_CODEC_ALAC),
        (0x704f, VLC_CODEC_OPUS),
        (0x566f, VLC_CODEC_VORBIS),
        (0xa109, VLC_CODEC_SPEEX),
        (0xf1ac, VLC_CODEC_FLAC),
    ];
    for &(tag, codec) in TABLE {
        if codec == fcc {
            return tag;
        }
    }
    WAVE_FORMAT_UNKNOWN
}

/// Returns a human-readable codec description matching `vlc_fourcc_GetDescription`.
pub fn vlc_fourcc_description(cat: EsCategory, codec: VlcFourcc) -> &'static str {
    match (cat, codec) {
        (EsCategory::Audio, c) if c == VLC_CODEC_VORBIS => "Vorbis Audio",
        (EsCategory::Audio, c) if c == VLC_CODEC_OPUS => "Opus Audio",
        (EsCategory::Audio, c) if c == VLC_CODEC_SPEEX => "Speex Audio",
        (EsCategory::Audio, c) if c == VLC_CODEC_FLAC => "FLAC Audio",
        (EsCategory::Video, c) if c == VLC_CODEC_THEORA => "Theora Video",
        (EsCategory::Video, c) if c == VLC_CODEC_DAALA => "Daala Video",
        (EsCategory::Video, c) if c == VLC_CODEC_DIRAC => "Dirac Video",
        (EsCategory::Video, c) if c == VLC_CODEC_VP8 => "Google/On2's VP8 Video",
        (EsCategory::Spu, c) if c == VLC_CODEC_SUBT => "Text subtitles",
        (EsCategory::Spu, c) if c == VLC_CODEC_CMML => "CMML annotations",
        (EsCategory::Spu, c) if c == VLC_CODEC_KATE => "Kate subtitles",
        _ => "Unknown codec",
    }
}

// ============================================================================
// Xiph header helpers (`modules/demux/xiph.h`)
// ============================================================================

#[inline]
pub fn xiph_is_lavc_format(extra: &[u8], codec: VlcFourcc) -> bool {
    if extra.len() < 6 {
        return false;
    }
    let first_len = get_wbe(extra);
    if codec == VLC_CODEC_VORBIS {
        first_len == 30
    } else if codec == VLC_CODEC_THEORA {
        first_len == 42
    } else {
        false
    }
}

pub fn xiph_count_lavc_headers(extra: &[u8]) -> usize {
    let mut offset = 0usize;
    for _ in 0..3 {
        if extra.len().saturating_sub(offset) < 2 {
            return 0;
        }
        let sz = get_wbe(&extra[offset..]) as usize;
        if offset + 2 + sz > extra.len() {
            return 0;
        }
        offset += 2 + sz;
    }
    3
}

pub fn xiph_count_headers(extra: &[u8]) -> usize {
    let Some(&first) = extra.first() else {
        return 0;
    };
    let count_minus_1 = first as usize;
    if 1 + count_minus_1 > extra.len() {
        return 0;
    }
    count_minus_1 + 1
}

pub fn xiph_count_unknown_headers(extra: &[u8], codec: VlcFourcc) -> usize {
    if xiph_is_lavc_format(extra, codec) {
        xiph_count_lavc_headers(extra)
    } else {
        xiph_count_headers(extra)
    }
}

/// Splits Xiph packed extradata headers into slices (`xiph_SplitHeaders`).
pub fn xiph_split_headers(extra: &[u8]) -> VlcResult<Vec<&[u8]>> {
    if extra.is_empty() {
        return Err(VlcError::Generic("empty xiph extradata".into()));
    }
    let count = xiph_count_headers(extra);
    if count == 0 || count > XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::Generic("invalid xiph header count".into()));
    }

    let mut pos = 1usize;
    let mut sizes = Vec::with_capacity(count);
    let mut total_payload_minus_last = 0usize;

    for _ in 0..(count - 1) {
        let mut pkt_size = 0usize;
        loop {
            if pos >= extra.len() {
                return Err(VlcError::Generic("truncated xiph lacing".into()));
            }
            let b = extra[pos];
            pos += 1;
            pkt_size = pkt_size
                .checked_add(b as usize)
                .ok_or_else(|| VlcError::Generic("xiph header size overflow".into()))?;
            if b != 255 {
                break;
            }
        }
        total_payload_minus_last = total_payload_minus_last
            .checked_add(pkt_size)
            .ok_or_else(|| VlcError::Generic("xiph payload overflow".into()))?;
        sizes.push(pkt_size);
    }

    if pos.saturating_add(total_payload_minus_last) > extra.len() {
        return Err(VlcError::Generic("truncated xiph payloads".into()));
    }

    let mut packets = Vec::with_capacity(count);
    for sz in sizes {
        packets.push(&extra[pos..pos + sz]);
        pos += sz;
    }
    packets.push(&extra[pos..]);
    Ok(packets)
}

// ============================================================================
// Pure-Rust Ogg bitstream framing (`<ogg/ogg.h>` equivalent, RFC 3533)
// ============================================================================

/// Computes the Ogg CRC32 lookup table (un-reflected polynomial `0x04c11db7`).
const fn build_ogg_crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut r = (i as u32) << 24;
        let mut j = 0;
        while j < 8 {
            if (r & 0x8000_0000) != 0 {
                r = (r << 1) ^ 0x04c1_1db7;
            } else {
                r <<= 1;
            }
            j += 1;
        }
        table[i] = r;
        i += 1;
    }
    table
}

const OGG_CRC_TABLE: [u32; 256] = build_ogg_crc_table();

/// Computes the RFC 3533 Ogg page CRC32 over header + body (assuming header[22..26] is zeroed).
pub fn ogg_crc32(header: &[u8], body: &[u8]) -> u32 {
    let mut crc: u32 = 0;
    for &b in header {
        crc = (crc << 8) ^ OGG_CRC_TABLE[(((crc >> 24) as u8) ^ b) as usize];
    }
    for &b in body {
        crc = (crc << 8) ^ OGG_CRC_TABLE[(((crc >> 24) as u8) ^ b) as usize];
    }
    crc
}

/// An Ogg packet submitted to `OggStreamState` (`ogg_packet`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OggPacket {
    pub packet: Vec<u8>,
    pub b_o_s: bool,
    pub e_o_s: bool,
    pub granulepos: i64,
    pub packetno: i64,
}

/// An Ogg page produced by `OggStreamState` (`ogg_page`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggPage {
    pub header: Vec<u8>,
    pub body: Vec<u8>,
}

impl OggPage {
    pub fn into_bytes(self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.header.len() + self.body.len());
        out.extend_from_slice(&self.header);
        out.extend_from_slice(&self.body);
        out
    }
}

#[derive(Debug, Clone)]
struct QueuedSegment {
    lace: u8,
    data: Vec<u8>,
    ends_packet: bool,
    granulepos: i64,
    packetno: i64,
}

/// Pure-Rust Ogg logical stream state (`ogg_stream_state`).
#[derive(Debug, Clone, Default)]
pub struct OggStreamState {
    pub serialno: i32,
    pub pageno: i64,
    pub packetno: i64,
    pub granulepos: i64,
    pub b_o_s: bool,
    pub e_o_s: bool,
    continued: bool,
    segments: VecDeque<QueuedSegment>,
    body_bytes_queued: usize,
}

impl OggStreamState {
    pub fn init(&mut self, serialno: i32) {
        self.serialno = serialno;
        self.pageno = 0;
        self.packetno = 0;
        self.granulepos = 0;
        self.b_o_s = false;
        self.e_o_s = false;
        self.continued = false;
        self.segments.clear();
        self.body_bytes_queued = 0;
    }

    pub fn reset_serialno(&mut self, serialno: i32) {
        self.init(serialno);
    }

    pub fn clear(&mut self) {
        self.segments.clear();
        self.body_bytes_queued = 0;
    }

    /// Submits a packet into the Ogg stream (`ogg_stream_packetin`).
    pub fn packetin(&mut self, op: &OggPacket) {
        let mut offset = 0usize;
        let len = op.packet.len();
        let num_lacing = len / 255 + 1;

        for i in 0..num_lacing {
            let remaining = len - offset;
            let seg_len = if remaining >= 255 { 255 } else { remaining };
            let ends_packet = i + 1 == num_lacing;
            let chunk = op.packet[offset..offset + seg_len].to_vec();
            offset += seg_len;
            self.body_bytes_queued += seg_len;
            self.segments.push_back(QueuedSegment {
                lace: seg_len as u8,
                data: chunk,
                ends_packet,
                granulepos: op.granulepos,
                packetno: op.packetno,
            });
        }

        if op.e_o_s {
            self.e_o_s = true;
        }
        self.packetno += 1;
    }

    /// Emits a page if enough data is buffered (`ogg_stream_pageout`).
    pub fn pageout(&mut self) -> Option<OggPage> {
        if self.segments.is_empty() {
            return None;
        }
        let should_emit = self.e_o_s
            || !self.b_o_s
            || self.segments.len() >= 255
            || self.body_bytes_queued >= 4096;
        if !should_emit {
            return None;
        }
        self.emit_page(false)
    }

    /// Forces emission of all remaining packets into pages (`ogg_stream_flush`).
    pub fn flush(&mut self) -> Option<OggPage> {
        if self.segments.is_empty() {
            return None;
        }
        self.emit_page(true)
    }

    fn emit_page(&mut self, force: bool) -> Option<OggPage> {
        if self.segments.is_empty() {
            return None;
        }

        let max_segs = self.segments.len().min(255);
        let mut laces = Vec::with_capacity(max_segs);
        let mut body = Vec::new();
        let mut last_packet_granule: Option<i64> = None;
        let mut last_packet_ended = false;
        let mut bytes_taken = 0usize;

        for _ in 0..max_segs {
            if !force && body.len() >= 4096 && last_packet_ended {
                break;
            }
            let Some(seg) = self.segments.pop_front() else {
                break;
            };
            laces.push(seg.lace);
            bytes_taken += seg.data.len();
            body.extend_from_slice(&seg.data);
            last_packet_ended = seg.ends_packet;
            if seg.ends_packet {
                last_packet_granule = Some(seg.granulepos);
                self.granulepos = seg.granulepos;
            }
            if !self.b_o_s && seg.ends_packet {
                break;
            }
        }
        self.body_bytes_queued = self.body_bytes_queued.saturating_sub(bytes_taken);

        let mut header_type: u8 = 0;
        if self.continued {
            header_type |= 0x01;
        }
        if !self.b_o_s {
            header_type |= 0x02;
            self.b_o_s = true;
        }
        if self.e_o_s && self.segments.is_empty() {
            header_type |= 0x04;
        }

        self.continued = !last_packet_ended;
        let page_granule = last_packet_granule.unwrap_or(-1);

        let mut header = vec![0u8; 27 + laces.len()];
        header[0..4].copy_from_slice(b"OggS");
        header[4] = 0; // stream_structure_version
        header[5] = header_type;
        header[6..14].copy_from_slice(&page_granule.to_le_bytes());
        header[14..18].copy_from_slice(&(self.serialno as u32).to_le_bytes());
        header[18..22].copy_from_slice(&(self.pageno as u32).to_le_bytes());
        // [22..26] CRC placeholder = 0
        header[26] = laces.len() as u8;
        header[27..].copy_from_slice(&laces);

        let crc = ogg_crc32(&header, &body);
        header[22..26].copy_from_slice(&crc.to_le_bytes());

        self.pageno += 1;

        Some(OggPage { header, body })
    }
}

// ============================================================================
// OggDS structures (`oggds_header_t`)
// ============================================================================

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OggdsHeaderVideo {
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OggdsHeaderAudio {
    pub channels: i16,
    pub block_align: i16,
    pub avg_bytes_per_sec: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OggdsHeaderSpecific {
    None,
    Video(OggdsHeaderVideo),
    Audio(OggdsHeaderAudio),
}

impl Default for OggdsHeaderSpecific {
    fn default() -> Self {
        Self::None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggdsHeader {
    pub packet_type: u8,
    pub stream_type: [u8; 8],
    pub sub_type: [u8; 4],
    pub size: i32,
    pub time_unit: i64,
    pub samples_per_unit: i64,
    pub default_len: i32,
    pub buffer_size: i32,
    pub bits_per_sample: i16,
    pub padding_0: i16,
    pub specific: OggdsHeaderSpecific,
    pub padding_1: i32,
    pub extra: Vec<u8>,
}

impl Default for OggdsHeader {
    fn default() -> Self {
        Self {
            packet_type: PACKET_TYPE_HEADER,
            stream_type: [0; 8],
            sub_type: [0; 4],
            size: 0,
            time_unit: 0,
            samples_per_unit: 0,
            default_len: 0,
            buffer_size: 0,
            bits_per_sample: 0,
            padding_0: 0,
            specific: OggdsHeaderSpecific::None,
            padding_1: 0,
            extra: Vec::new(),
        }
    }
}

// ============================================================================
// ES format & Sout Mux Input/Output abstractions
// ============================================================================

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OggVideoFormat {
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub sar_num: u32,
    pub sar_den: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OggAudioFormat {
    pub rate: u32,
    pub channels: u8,
    pub bits_per_sample: u16,
    pub block_align: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OggEsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub priority: i32,
    pub extra: Vec<u8>,
    pub video: OggVideoFormat,
    pub audio: OggAudioFormat,
}

/// Elementary stream input passed to the muxer (`sout_input_t`).
#[derive(Debug, Clone)]
pub struct OggMuxInput {
    pub id: usize,
    pub fmt: OggEsFormat,
    pub fifo: VecDeque<VlcFrame>,
}

impl OggMuxInput {
    pub fn new(id: usize, fmt: OggEsFormat) -> Self {
        Self {
            id,
            fmt,
            fifo: VecDeque::new(),
        }
    }

    pub fn push_frame(&mut self, frame: VlcFrame) {
        self.fifo.push_back(frame);
    }
}

/// Sout access output sink abstraction (`sout_access_out_t`).
pub trait OggAccessOut {
    fn can_seek(&self) -> bool;
    fn write(&mut self, blocks: &[VlcFrame]) -> usize;
    fn seek(&mut self, pos: u64) -> bool;
}

/// In-memory seekable `OggAccessOut` implementation useful for tests and streaming buffers.
#[derive(Debug, Default, Clone)]
pub struct MemoryAccessOut {
    pub data: Vec<u8>,
    pub cursor: usize,
    pub seekable: bool,
}

impl MemoryAccessOut {
    pub fn new(seekable: bool) -> Self {
        Self {
            data: Vec::new(),
            cursor: 0,
            seekable,
        }
    }
}

impl OggAccessOut for MemoryAccessOut {
    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn write(&mut self, blocks: &[VlcFrame]) -> usize {
        let mut total = 0usize;
        for blk in blocks {
            let end = self.cursor + blk.data.len();
            if end > self.data.len() {
                self.data.resize(end, 0);
            }
            self.data[self.cursor..end].copy_from_slice(&blk.data);
            self.cursor = end;
            total += blk.data.len();
        }
        total
    }

    fn seek(&mut self, pos: u64) -> bool {
        if !self.seekable {
            return false;
        }
        let pos_usize = pos as usize;
        if pos_usize > self.data.len() {
            self.data.resize(pos_usize, 0);
        }
        self.cursor = pos_usize;
        true
    }
}

// ============================================================================
// Muxer control queries (`sout_mux_query_e`)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OggMuxControl {
    CanAddStreamWhileMuxing,
    GetMime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OggMuxControlResult {
    CanAddStream(bool),
    Mime(String),
}

// ============================================================================
// Stream & Skeleton state (`ogg_stream_t`, `sout_mux_sys_t`)
// ============================================================================

#[derive(Debug, Clone, Default)]
pub struct SkeletonStreamState {
    pub fisbone_done: bool,
    pub index_done: bool,
    pub index: Vec<u8>,
    pub index_size: usize,
    pub index_payload: usize,
    pub index_count: u64,
    pub index_offset: u64,
    pub index_packetno: i64,
    pub index_pageno: i64,
    pub last_keyframe_pos: u64,
    pub last_keyframe_time: VlcTick,
}

#[derive(Debug, Clone)]
pub struct OggStream {
    pub input_id: usize,
    pub fmt: OggEsFormat,
    pub is_new: bool,
    pub dts: VlcTick,
    pub length: VlcTick,
    pub packet_no: i64,
    pub serial_no: i32,
    pub keyframe_granule_shift: i32,
    pub last_keyframe: i64,
    pub num_frames: i64,
    pub last_granulepos: u64,
    pub num_keyframes: i64,
    pub os: OggStreamState,
    pub oggds_header: Option<OggdsHeader>,
    pub started: bool,
    pub finished: bool,
    pub skeleton: SkeletonStreamState,
    pub dirac_last_pt: i64,
    pub dirac_last_dt: i64,
    pub base_pts_delay: VlcTick,
}

#[derive(Debug, Clone, Default)]
pub struct SkeletonMuxState {
    pub create: bool,
    pub serial_no: i32,
    pub packet_no: i64,
    pub os: OggStreamState,
    pub head_done: bool,
    pub fishead_offset: u64,
    pub index_intvl: VlcTick,
    pub index_ratio: f32,
}

#[derive(Debug, Clone)]
pub struct OggMuxConfig {
    pub index_interval_ms: i64,
    pub index_ratio: f32,
    pub initial_serial_no: i32,
}

impl Default for OggMuxConfig {
    fn default() -> Self {
        Self {
            index_interval_ms: DEFAULT_INDEX_INTERVAL_MS,
            index_ratio: DEFAULT_INDEX_RATIO,
            initial_serial_no: 0x1234_5678,
        }
    }
}

/// Complete Ogg/OGM muxer state (`sout_mux_sys_t` + active input bindings).
#[derive(Debug)]
pub struct OggMuxer {
    pub streams: usize,
    pub start_dts: VlcTick,
    pub next_serial_no: i32,
    pub add_streams: usize,
    pub can_add_streams: bool,
    pub del_streams: Vec<OggStream>,
    pub active_streams: Vec<OggStream>,
    pub skeleton: SkeletonMuxState,
    pub pos: usize,
    pub data_start: usize,
    pub segment_start: usize,
}

impl OggMuxer {
    /// Opens the Ogg muxer (`Open`).
    pub fn open(config: OggMuxConfig) -> Self {
        let index_intvl = if config.index_interval_ms <= 0 {
            0
        } else {
            vlc_tick_from_ms(config.index_interval_ms)
        };
        let index_ratio = config.index_ratio.clamp(1.0, 1000.0);

        Self {
            streams: 0,
            start_dts: 0,
            next_serial_no: config.initial_serial_no & i32::MAX,
            add_streams: 0,
            can_add_streams: true,
            del_streams: Vec::new(),
            active_streams: Vec::new(),
            skeleton: SkeletonMuxState {
                create: false,
                serial_no: 0,
                packet_no: 0,
                os: OggStreamState::default(),
                head_done: false,
                fishead_offset: 0,
                index_intvl,
                index_ratio,
            },
            pos: 0,
            data_start: 0,
            segment_start: 0,
        }
    }

    /// Closes the muxer, flushing deleted streams and rewriting fishead (`Close`).
    pub fn close<A: OggAccessOut>(&mut self, access: &mut A) {
        if !self.del_streams.is_empty() {
            let del_list = std::mem::take(&mut self.del_streams);
            let del_count = del_list.len();
            for mut stream in del_list {
                self.create_stream_footer(access, &mut stream);
            }
            self.streams = self.streams.saturating_sub(del_count);
        }

        if self.skeleton.create && self.skeleton.head_done {
            self.rewrite_fishead_page(access);
        }
    }

    /// Handles muxer control queries (`Control`).
    pub fn control(&self, query: OggMuxControl) -> OggMuxControlResult {
        match query {
            OggMuxControl::CanAddStreamWhileMuxing => OggMuxControlResult::CanAddStream(true),
            OggMuxControl::GetMime => OggMuxControlResult::Mime("application/ogg".to_string()),
        }
    }

    /// Adds an elementary stream to the muxer (`AddStream`).
    pub fn add_stream(&mut self, input: &OggMuxInput) -> VlcResult<()> {
        let mut fmt = input.fmt.clone();
        let serial_no = self.next_serial_no;
        self.next_serial_no = self.next_serial_no.wrapping_add(1) & i32::MAX;

        let mut oggds_header: Option<OggdsHeader> = None;

        match input.fmt.cat {
            EsCategory::Video => {
                if fmt.video.frame_rate == 0 || fmt.video.frame_rate_base == 0 {
                    fmt.video.frame_rate = 25;
                    fmt.video.frame_rate_base = 1;
                }

                let c = fmt.codec;
                if c == VLC_CODEC_MP4V
                    || c == VLC_CODEC_MPGV
                    || c == VLC_CODEC_MP1V
                    || c == VLC_CODEC_MP2V
                    || c == VLC_CODEC_DIV3
                    || c == VLC_CODEC_MJPG
                    || c == VLC_CODEC_WMV1
                    || c == VLC_CODEC_WMV2
                    || c == VLC_CODEC_WMV3
                {
                    let mut hdr = OggdsHeader {
                        packet_type: PACKET_TYPE_HEADER,
                        ..Default::default()
                    };
                    hdr.stream_type[..5].copy_from_slice(b"video");
                    if c == VLC_CODEC_MP4V {
                        hdr.sub_type.copy_from_slice(b"XVID");
                    } else if c == VLC_CODEC_DIV3 {
                        hdr.sub_type.copy_from_slice(b"DIV3");
                    } else {
                        hdr.sub_type.copy_from_slice(&c.to_bytes());
                    }
                    hdr.size = 0;
                    hdr.time_unit = msftime_from_sec(1)
                        * (fmt.video.frame_rate_base as i64)
                        / (fmt.video.frame_rate as i64);
                    hdr.samples_per_unit = 1;
                    hdr.default_len = 1;
                    hdr.buffer_size = 1024 * 1024;
                    hdr.bits_per_sample = 0;
                    hdr.specific = OggdsHeaderSpecific::Video(OggdsHeaderVideo {
                        width: input.fmt.video.width as i32,
                        height: input.fmt.video.height as i32,
                    });
                    oggds_header = Some(hdr);
                } else if c != VLC_CODEC_DIRAC
                    && c != VLC_CODEC_THEORA
                    && c != VLC_CODEC_DAALA
                    && c != VLC_CODEC_VP8
                {
                    return Err(VlcError::Generic(format!(
                        "unsupported video codec in Ogg muxer: {}",
                        c
                    )));
                }
            }
            EsCategory::Audio => {
                let c = fmt.codec;
                if c != VLC_CODEC_OPUS
                    && c != VLC_CODEC_VORBIS
                    && c != VLC_CODEC_SPEEX
                    && c != VLC_CODEC_FLAC
                {
                    let tag = fourcc_to_wf_tag(c);
                    if tag == WAVE_FORMAT_UNKNOWN {
                        return Err(VlcError::Generic(format!(
                            "unsupported audio codec in Ogg muxer: {}",
                            c
                        )));
                    }
                    let mut hdr = OggdsHeader {
                        packet_type: PACKET_TYPE_HEADER,
                        size: input.fmt.extra.len() as i32,
                        extra: input.fmt.extra.clone(),
                        ..Default::default()
                    };
                    hdr.stream_type[..5].copy_from_slice(b"audio");
                    let hex = format!("{:x}", tag);
                    let copy_len = hex.len().min(4);
                    hdr.sub_type[..copy_len].copy_from_slice(&hex.as_bytes()[..copy_len]);
                    hdr.time_unit = msftime_from_sec(1);
                    hdr.default_len = 1;
                    hdr.buffer_size = 30 * 1024;
                    hdr.samples_per_unit = input.fmt.audio.rate as i64;
                    hdr.bits_per_sample = input.fmt.audio.bits_per_sample as i16;
                    hdr.specific = OggdsHeaderSpecific::Audio(OggdsHeaderAudio {
                        channels: input.fmt.audio.channels as i16,
                        block_align: input.fmt.audio.block_align as i16,
                        avg_bytes_per_sec: (input.fmt.bitrate / 8) as i32,
                    });
                    oggds_header = Some(hdr);
                }
            }
            EsCategory::Spu => {
                if fmt.codec == VLC_CODEC_SUBT {
                    let mut hdr = OggdsHeader {
                        packet_type: PACKET_TYPE_HEADER,
                        ..Default::default()
                    };
                    hdr.stream_type[..4].copy_from_slice(b"text");
                    oggds_header = Some(hdr);
                } else {
                    return Err(VlcError::Generic(format!(
                        "unsupported SPU codec in Ogg muxer: {}",
                        fmt.codec
                    )));
                }
            }
            _ => {
                return Err(VlcError::Generic("unsupported ES category in Ogg muxer".into()));
            }
        }

        let stream = OggStream {
            input_id: input.id,
            fmt,
            is_new: true,
            dts: -1,
            length: 0,
            packet_no: 0,
            serial_no,
            keyframe_granule_shift: 0,
            last_keyframe: 0,
            num_frames: 0,
            last_granulepos: 0,
            num_keyframes: 0,
            os: OggStreamState::default(),
            oggds_header,
            started: false,
            finished: false,
            skeleton: SkeletonStreamState::default(),
            dirac_last_pt: -1,
            dirac_last_dt: -1,
            base_pts_delay: -1,
        };

        self.active_streams.push(stream);
        self.add_streams += 1;
        Ok(())
    }

    /// Removes an elementary stream, flushing any remaining frames (`DelStream`).
    pub fn del_stream<A: OggAccessOut>(
        &mut self,
        access: &mut A,
        input: &mut OggMuxInput,
    ) {
        let Some(pos_idx) = self
            .active_streams
            .iter()
            .position(|s| s.input_id == input.id)
        else {
            return;
        };

        let is_new = self.active_streams[pos_idx].is_new;
        if !is_new {
            while let Some(block) = input.fifo.pop_front() {
                let _ = self.mux_block(access, pos_idx, block);
            }

            let pages = {
                let stream = &mut self.active_streams[pos_idx];
                ogg_stream_flush(&mut stream.os, 0)
            };
            if !pages.is_empty() {
                let mut pages = pages;
                let stream = &self.active_streams[pos_idx];
                ogg_set_date(&mut pages, stream.dts, stream.length);
                self.pos += access.write(&pages);
            }

            let stream = self.active_streams.remove(pos_idx);
            self.del_streams.push(stream);
        } else {
            self.active_streams.remove(pos_idx);
            self.add_streams = self.add_streams.saturating_sub(1);
        }
    }

    /// Multiplexes available frames from input FIFOs (`Mux`).
    pub fn mux<A: OggAccessOut>(
        &mut self,
        access: &mut A,
        inputs: &mut [OggMuxInput],
    ) -> VlcResult<()> {
        if !self.del_streams.is_empty() {
            let del_list = std::mem::take(&mut self.del_streams);
            for mut stream in del_list {
                self.create_stream_footer(access, &mut stream);
            }
        }

        if self.streams == 0 {
            self.skeleton.head_done = false;
            self.can_add_streams = true;
            self.segment_start = self.pos;
        }

        if self.add_streams > 0 {
            if !self.can_add_streams {
                for idx in 0..self.active_streams.len().min(self.streams) {
                    if self.active_streams[idx].finished || !self.active_streams[idx].started {
                        continue;
                    }
                    let mut stream = self.active_streams[idx].clone();
                    self.create_stream_footer(access, &mut stream);
                    stream.serial_no = self.next_serial_no;
                    self.next_serial_no = self.next_serial_no.wrapping_add(1) & i32::MAX;
                    stream.packet_no = 0;
                    stream.finished = true;
                    self.active_streams[idx] = stream;
                }

                if self.skeleton.head_done {
                    self.rewrite_fishead_page(access);
                }

                self.can_add_streams = true;
                self.skeleton.head_done = false;
                self.segment_start = self.pos;
            }

            let Some((_, i_dts)) = select_next_stream(inputs) else {
                return Ok(());
            };

            self.start_dts = i_dts;
            self.streams = inputs.len();
            self.del_streams.clear();
            self.add_streams = 0;
            self.skeleton.create = true;

            if !self.create_headers(access, inputs) {
                return Err(VlcError::NoMem);
            }

            if self.can_add_streams {
                self.data_start = self.pos;
            }

            self.can_add_streams = false;
        }

        loop {
            let Some((stream_idx, _)) = select_next_stream(inputs) else {
                return Ok(());
            };
            let input_id = inputs[stream_idx].id;
            let Some(block) = inputs[stream_idx].fifo.pop_front() else {
                continue;
            };
            if let Some(active_idx) = self
                .active_streams
                .iter()
                .position(|s| s.input_id == input_id)
            {
                self.mux_block(access, active_idx, block)?;
            }
        }
    }

    fn mux_block<A: OggAccessOut>(
        &mut self,
        access: &mut A,
        stream_idx: usize,
        mut data: VlcFrame,
    ) -> VlcResult<()> {
        let codec = self.active_streams[stream_idx].fmt.codec;
        let cat = self.active_streams[stream_idx].fmt.cat;

        if codec != VLC_CODEC_VORBIS
            && codec != VLC_CODEC_FLAC
            && codec != VLC_CODEC_SPEEX
            && codec != VLC_CODEC_OPUS
            && codec != VLC_CODEC_THEORA
            && codec != VLC_CODEC_DAALA
            && codec != VLC_CODEC_VP8
            && codec != VLC_CODEC_DIRAC
        {
            data.data.insert(0, PACKET_IS_SYNCPOINT);
        }

        if codec == VLC_CODEC_DIRAC && self.active_streams[stream_idx].base_pts_delay < 0 {
            self.active_streams[stream_idx].base_pts_delay = data.pts - data.dts;
        }

        let packet_no = {
            let s = &mut self.active_streams[stream_idx];
            let p = s.packet_no;
            s.packet_no += 1;
            p
        };

        let mut op = OggPacket {
            packet: data.data,
            b_o_s: false,
            e_o_s: false,
            packetno: packet_no,
            granulepos: -1,
        };

        match cat {
            EsCategory::Audio => {
                if codec == VLC_CODEC_VORBIS
                    || codec == VLC_CODEC_FLAC
                    || codec == VLC_CODEC_OPUS
                    || codec == VLC_CODEC_SPEEX
                {
                    let rate = self.active_streams[stream_idx].fmt.audio.rate as i64;
                    op.granulepos = samples_from_vlc_tick(
                        data.dts - self.start_dts + data.length,
                        rate,
                    );
                    let i_time = data.dts - self.start_dts;
                    self.add_index_entry(i_time, stream_idx);
                } else if let Some(ref hdr) = self.active_streams[stream_idx].oggds_header {
                    op.granulepos =
                        samples_from_vlc_tick(data.dts - self.start_dts, hdr.samples_per_unit);
                }
            }
            EsCategory::Video => {
                if codec == VLC_CODEC_THEORA || codec == VLC_CODEC_DAALA {
                    self.active_streams[stream_idx].num_frames += 1;
                    if (data.flags & BLOCK_FLAG_TYPE_I) != 0 {
                        let (num_frames, fr_base, fr_rate) = {
                            let s = &mut self.active_streams[stream_idx];
                            s.num_keyframes += 1;
                            s.last_keyframe = s.num_frames;
                            (
                                s.num_frames,
                                s.fmt.video.frame_rate_base as i64,
                                s.fmt.video.frame_rate as i64,
                            )
                        };
                        let i_time = vlc_tick_from_samples((num_frames - 1) * fr_base, fr_rate);
                        self.add_index_entry(i_time, stream_idx);
                    }
                    let s = &self.active_streams[stream_idx];
                    op.granulepos = (s.last_keyframe << s.keyframe_granule_shift)
                        | (s.num_frames - s.last_keyframe);
                } else if codec == VLC_CODEC_DIRAC {
                    let (fr, fr_base, base_pts_delay) = {
                        let s = &self.active_streams[stream_idx];
                        (
                            s.fmt.video.frame_rate as i64,
                            s.fmt.video.frame_rate_base as i64,
                            s.base_pts_delay,
                        )
                    };

                    let mut dt = (data.dts - self.start_dts) * fr / fr_base;
                    dt = frame_round(dt);

                    let mut pt = (data.pts - self.start_dts - base_pts_delay) * fr / fr_base;
                    pt = frame_round(pt);

                    {
                        let s = &mut self.active_streams[stream_idx];
                        if pt == s.dirac_last_pt {
                            pt += 1;
                        } else {
                            s.dirac_last_pt = pt;
                        }

                        if dt == s.dirac_last_dt {
                            dt += 1;
                        } else {
                            s.dirac_last_dt = dt;
                        }

                        if (data.flags & BLOCK_FLAG_TYPE_I) != 0 {
                            s.last_keyframe = dt;
                        }
                    }

                    let dist = dt - self.active_streams[stream_idx].last_keyframe;
                    pt *= 2;
                    dt *= 2;
                    let delay = (pt - dt).abs();

                    op.granulepos = ((pt - delay) << 31)
                        | ((dist & 0xff00) << 14)
                        | ((delay & 0x1fff) << 9)
                        | (dist & 0xff);

                    self.add_index_entry(dt, stream_idx);
                } else if codec == VLC_CODEC_VP8 {
                    self.active_streams[stream_idx].num_frames += 1;
                    if (data.flags & BLOCK_FLAG_TYPE_I) != 0 {
                        let (num_frames, fr_base, fr_rate) = {
                            let s = &mut self.active_streams[stream_idx];
                            s.num_keyframes += 1;
                            s.last_keyframe = s.num_frames;
                            (
                                s.num_frames,
                                s.fmt.video.frame_rate_base as i64,
                                s.fmt.video.frame_rate as i64,
                            )
                        };
                        let i_time = vlc_tick_from_samples((num_frames - 1) * fr_base, fr_rate);
                        self.add_index_entry(i_time, stream_idx);
                    }
                    let s = &self.active_streams[stream_idx];
                    op.granulepos = (s.num_frames << 32)
                        | (((s.num_frames - s.last_keyframe) & 0x07FF_FFFF) << 3);
                } else if let Some(ref hdr) = self.active_streams[stream_idx].oggds_header {
                    if hdr.time_unit != 0 {
                        op.granulepos =
                            msftime_from_vlc_tick(data.dts - self.start_dts) / hdr.time_unit;
                    }
                }
            }
            EsCategory::Spu => {
                op.granulepos = ms_from_vlc_tick(data.dts - self.start_dts);
            }
            _ => return Err(VlcError::Generic("unsupported stream category".into())),
        }

        let mut pages = {
            let s = &mut self.active_streams[stream_idx];
            s.last_granulepos = op.granulepos as u64;
            s.os.packetin(&op);

            if cat == EsCategory::Spu || codec == VLC_CODEC_SPEEX || codec == VLC_CODEC_DIRAC {
                ogg_stream_flush(&mut s.os, data.dts)
            } else {
                ogg_stream_pageout(&mut s.os, data.dts)
            }
        };

        if !pages.is_empty() {
            let s = &mut self.active_streams[stream_idx];
            ogg_set_date(&mut pages, s.dts, s.length);
            s.dts = -1;
            s.length = 0;
            self.pos += access.write(&pages);
        } else {
            let s = &mut self.active_streams[stream_idx];
            if s.dts < 0 {
                s.dts = data.dts;
            }
            s.length += data.length;
        }

        Ok(())
    }

    fn create_headers<A: OggAccessOut>(
        &mut self,
        access: &mut A,
        inputs: &[OggMuxInput],
    ) -> bool {
        let mut hdr_blocks: Vec<VlcFrame> = Vec::new();

        self.skeleton.create = access.can_seek() && !inputs.is_empty();

        if inputs.len() == 1 && inputs[0].fmt.cat == EsCategory::Audio {
            self.skeleton.create = false;
        } else {
            for s in &self.active_streams {
                if s.oggds_header.is_some() {
                    self.skeleton.create = false;
                    break;
                }
            }
        }

        if self.skeleton.create && !self.skeleton.head_done {
            let serial = self.next_serial_no;
            self.next_serial_no = self.next_serial_no.wrapping_add(1) & i32::MAX;
            self.skeleton.serial_no = serial;
            self.skeleton.os.init(serial);
            let mut fishead = vec![0u8; FISHEAD_SIZE];
            self.fill_skeleton_fishead(&mut fishead);
            let op = OggPacket {
                packet: fishead,
                b_o_s: true,
                e_o_s: false,
                granulepos: 0,
                packetno: 0,
            };
            self.skeleton.os.packetin(&op);
            self.skeleton.packet_no = 1;
            let pages = ogg_stream_flush(&mut self.skeleton.os, 0);
            hdr_blocks.extend(pages);
            self.skeleton.head_done = true;
            self.skeleton.fishead_offset = self.pos as u64;
        }

        for pass in 0..2 {
            for input in inputs {
                let Some(s_idx) = self
                    .active_streams
                    .iter()
                    .position(|s| s.input_id == input.id)
                else {
                    continue;
                };
                let codec = self.active_streams[s_idx].fmt.codec;
                let video = codec == VLC_CODEC_THEORA
                    || codec == VLC_CODEC_DIRAC
                    || codec == VLC_CODEC_DAALA;
                if (pass == 0 && !video) || (pass == 1 && video) {
                    continue;
                }

                let serial = self.active_streams[s_idx].serial_no;
                let s = &mut self.active_streams[s_idx];
                s.os.init(serial);
                s.is_new = false;
                s.packet_no = 0;
                s.started = true;

                let mut op_packet: Vec<u8> = Vec::new();
                let mut granulepos: i64 = 0;
                let mut emit = false;

                if codec == VLC_CODEC_VORBIS
                    || codec == VLC_CODEC_SPEEX
                    || codec == VLC_CODEC_OPUS
                    || codec == VLC_CODEC_THEORA
                    || codec == VLC_CODEC_DAALA
                {
                    if let Ok(pkts) = xiph_split_headers(&input.fmt.extra) {
                        if let Some(first) = pkts.first() {
                            op_packet = first.to_vec();
                        }
                    }
                    if (codec == VLC_CODEC_THEORA || codec == VLC_CODEC_DAALA)
                        && op_packet.len() > 41
                    {
                        s.keyframe_granule_shift = (((op_packet[40] & 0x03) << 3)
                            | ((op_packet[41] & 0xe0) >> 5))
                            as i32;
                    }
                    emit = true;
                } else if codec == VLC_CODEC_DIRAC {
                    op_packet = input.fmt.extra.clone();
                    granulepos = -1;
                    emit = true;
                } else if codec == VLC_CODEC_FLAC {
                    op_packet = b"fLaC".to_vec();
                    emit = true;
                } else if codec == VLC_CODEC_VP8 {
                    op_packet = vec![0u8; VP8_HEADER_SIZE];
                    fill_vp8_header(&mut op_packet, &input.fmt, &s.fmt);
                    emit = true;
                } else if let Some(ref ds_hdr) = s.oggds_header {
                    op_packet = serialize_ds_header(ds_hdr, s.fmt.cat);
                    emit = true;
                }

                if emit {
                    let pktno = s.packet_no;
                    s.packet_no += 1;
                    let op = OggPacket {
                        packet: op_packet,
                        b_o_s: true,
                        e_o_s: false,
                        granulepos,
                        packetno: pktno,
                    };
                    s.os.packetin(&op);
                    let pages = ogg_stream_flush(&mut s.os, 0);
                    hdr_blocks.extend(pages);
                }
            }
        }

        if self.skeleton.create {
            for input in inputs {
                let Some(s_idx) = self
                    .active_streams
                    .iter()
                    .position(|s| s.input_id == input.id)
                else {
                    continue;
                };
                if self.active_streams[s_idx].skeleton.fisbone_done {
                    continue;
                }
                let fisbone =
                    build_skeleton_fisbone(input, &self.active_streams[s_idx], inputs);
                let pktno = self.skeleton.packet_no;
                self.skeleton.packet_no += 1;
                let op = OggPacket {
                    packet: fisbone,
                    b_o_s: false,
                    e_o_s: false,
                    granulepos: 0,
                    packetno: pktno,
                };
                self.skeleton.os.packetin(&op);
                let pages = ogg_stream_flush(&mut self.skeleton.os, 0);
                hdr_blocks.extend(pages);
                self.active_streams[s_idx].skeleton.fisbone_done = true;
            }
        }

        for blk in &mut hdr_blocks {
            blk.flags |= BLOCK_FLAG_HEADER;
        }
        self.pos += access.write(&hdr_blocks);
        hdr_blocks.clear();

        for input in inputs {
            let Some(s_idx) = self
                .active_streams
                .iter()
                .position(|s| s.input_id == input.id)
            else {
                continue;
            };
            if self.skeleton.create && !self.active_streams[s_idx].skeleton.index_done {
                if self.active_streams[s_idx].skeleton.index.is_empty() {
                    self.allocate_index(s_idx, input);
                }
                if !self.active_streams[s_idx].skeleton.index.is_empty() {
                    let index_pkt = build_skeleton_index(&self.active_streams[s_idx]);
                    let pktno = self.skeleton.packet_no;
                    self.skeleton.packet_no += 1;
                    self.active_streams[s_idx].skeleton.index_offset = self.pos as u64;
                    self.active_streams[s_idx].skeleton.index_packetno = self.skeleton.os.packetno;
                    self.active_streams[s_idx].skeleton.index_pageno = self.skeleton.os.pageno;

                    let op = OggPacket {
                        packet: index_pkt,
                        b_o_s: false,
                        e_o_s: false,
                        granulepos: 0,
                        packetno: pktno,
                    };
                    self.skeleton.os.packetin(&op);
                    let pages = ogg_stream_flush(&mut self.skeleton.os, 0);
                    self.pos += access.write(&pages);
                }
                self.active_streams[s_idx].skeleton.index_done = true;
            }
        }

        for input in inputs {
            let Some(s_idx) = self
                .active_streams
                .iter()
                .position(|s| s.input_id == input.id)
            else {
                continue;
            };
            let codec = self.active_streams[s_idx].fmt.codec;

            if codec == VLC_CODEC_VORBIS
                || codec == VLC_CODEC_SPEEX
                || codec == VLC_CODEC_OPUS
                || codec == VLC_CODEC_THEORA
                || codec == VLC_CODEC_DAALA
            {
                if let Ok(pkts) = xiph_split_headers(&input.fmt.extra) {
                    let count = pkts.len();
                    for (j, pkt) in pkts.iter().enumerate().skip(1) {
                        let s = &mut self.active_streams[s_idx];
                        let pktno = s.packet_no;
                        s.packet_no += 1;
                        let op = OggPacket {
                            packet: pkt.to_vec(),
                            b_o_s: false,
                            e_o_s: false,
                            granulepos: 0,
                            packetno: pktno,
                        };
                        s.os.packetin(&op);
                        let pages = if j + 1 == count {
                            ogg_stream_flush(&mut s.os, 0)
                        } else {
                            ogg_stream_pageout(&mut s.os, 0)
                        };
                        hdr_blocks.extend(pages);
                    }
                }
            } else if codec != VLC_CODEC_FLAC && codec != VLC_CODEC_DIRAC {
                let mut com = Vec::with_capacity(1 + PACKAGE_VERSION_STREAM_OUTPUT.len() + 1);
                com.push(PACKET_TYPE_COMMENT);
                com.extend_from_slice(PACKAGE_VERSION_STREAM_OUTPUT.as_bytes());
                com.push(0);
                let s = &mut self.active_streams[s_idx];
                let pktno = s.packet_no;
                s.packet_no += 1;
                let op = OggPacket {
                    packet: com,
                    b_o_s: false,
                    e_o_s: false,
                    granulepos: 0,
                    packetno: pktno,
                };
                s.os.packetin(&op);
                let pages = ogg_stream_flush(&mut s.os, 0);
                hdr_blocks.extend(pages);
            }

            if (codec == VLC_CODEC_MP4V || codec == VLC_CODEC_FLAC) && !input.fmt.extra.is_empty()
            {
                let mut pkt_data = input.fmt.extra.clone();
                if codec == VLC_CODEC_FLAC {
                    if pkt_data.len() == 42 && pkt_data.starts_with(b"fLaC") {
                        pkt_data = pkt_data[4..42].to_vec();
                    } else if pkt_data.len() == 34 {
                        let mut streaminfo = Vec::with_capacity(38);
                        streaminfo.extend_from_slice(&[0x80, 0, 0, 34]);
                        streaminfo.extend_from_slice(&pkt_data);
                        pkt_data = streaminfo;
                    }
                }
                let s = &mut self.active_streams[s_idx];
                let pktno = s.packet_no;
                s.packet_no += 1;
                let op = OggPacket {
                    packet: pkt_data,
                    b_o_s: false,
                    e_o_s: false,
                    granulepos: 0,
                    packetno: pktno,
                };
                s.os.packetin(&op);
                let pages = ogg_stream_flush(&mut s.os, 0);
                hdr_blocks.extend(pages);
            }
        }

        if self.skeleton.create {
            let pktno = self.skeleton.packet_no;
            self.skeleton.packet_no += 1;
            let op = OggPacket {
                packet: Vec::new(),
                b_o_s: false,
                e_o_s: true,
                granulepos: 0,
                packetno: pktno,
            };
            self.skeleton.os.packetin(&op);
            let pages = ogg_stream_flush(&mut self.skeleton.os, 0);
            hdr_blocks.extend(pages);
        }

        for blk in &mut hdr_blocks {
            blk.flags |= BLOCK_FLAG_HEADER;
        }
        self.pos += access.write(&hdr_blocks);
        true
    }

    fn create_stream_footer<A: OggAccessOut>(
        &mut self,
        access: &mut A,
        stream: &mut OggStream,
    ) {
        if self.skeleton.create
            && !stream.skeleton.index.is_empty()
            && stream.skeleton.index_payload > 0
        {
            access.seek(stream.skeleton.index_offset);
            let index_pkt = build_skeleton_index(stream);
            self.skeleton.os.reset_serialno(self.skeleton.serial_no);
            self.skeleton.os.pageno = stream.skeleton.index_pageno;
            self.skeleton.os.packetno = stream.skeleton.index_packetno;
            self.skeleton.os.granulepos = 0;
            self.skeleton.os.b_o_s = true;
            self.skeleton.os.e_o_s = false;
            let op = OggPacket {
                packet: index_pkt,
                b_o_s: false,
                e_o_s: false,
                granulepos: 0,
                packetno: stream.skeleton.index_packetno + 1,
            };
            self.skeleton.os.packetin(&op);
            let pages = ogg_stream_flush(&mut self.skeleton.os, 0);
            access.write(&pages);
            access.seek(self.pos as u64);
        }

        stream.skeleton.fisbone_done = false;
        stream.skeleton.index_done = false;
        stream.skeleton.index_offset = 0;
        stream.skeleton.index_payload = 0;
        stream.skeleton.last_keyframe_pos = 0;
        stream.skeleton.last_keyframe_time = 0;
        stream.num_frames = 0;
        stream.num_keyframes = 0;

        let pktno = stream.packet_no;
        stream.packet_no += 1;
        let op = OggPacket {
            packet: Vec::new(),
            b_o_s: false,
            e_o_s: true,
            granulepos: stream.last_granulepos as i64,
            packetno: pktno,
        };
        stream.os.packetin(&op);

        let mut pages = ogg_stream_flush(&mut stream.os, 0);
        if !pages.is_empty() {
            ogg_set_date(&mut pages, stream.dts, stream.length);
            self.pos += access.write(&pages);
        }

        stream.os.clear();
    }

    fn rewrite_fishead_page<A: OggAccessOut>(&mut self, access: &mut A) {
        let mut fishead = vec![0u8; FISHEAD_SIZE];
        self.fill_skeleton_fishead(&mut fishead);
        self.skeleton.os.reset_serialno(self.skeleton.serial_no);
        let op = OggPacket {
            packet: fishead,
            b_o_s: true,
            e_o_s: false,
            granulepos: 0,
            packetno: 0,
        };
        self.skeleton.os.packetin(&op);
        access.seek(self.skeleton.fishead_offset);
        let pages = ogg_stream_flush(&mut self.skeleton.os, 0);
        access.write(&pages);
        access.seek(self.pos as u64);
    }

    fn fill_skeleton_fishead(&self, buf: &mut [u8]) {
        buf[0..8].copy_from_slice(b"fishead\0");
        set_wle(&mut buf[8..], 4);
        set_wle(&mut buf[10..], 0);
        set_qwle(&mut buf[20..], 1000);
        set_qwle(&mut buf[36..], 1000);
        set_qwle(&mut buf[64..], (self.pos - self.segment_start) as u64);
        set_qwle(&mut buf[72..], (self.data_start - self.segment_start) as u64);
    }

    fn allocate_index(&mut self, stream_idx: usize, input: &OggMuxInput) -> bool {
        let stream = &mut self.active_streams[stream_idx];
        let mut size: usize = if stream.length > 0 {
            let mut interval = self.skeleton.index_intvl.max(1);
            if input.fmt.cat == EsCategory::Video && stream.fmt.video.frame_rate > 0 {
                let ten_sec_frame = vlc_tick_from_sec(10)
                    * (stream.fmt.video.frame_rate_base as i64)
                    / (stream.fmt.video.frame_rate as i64);
                interval = interval.max(ten_sec_frame);
            }

            let mut tuple_size = 0usize;
            if input.fmt.bitrate > 0 {
                let mut v = samples_from_vlc_tick(interval, input.fmt.bitrate as i64) as u64;
                while v != 0 {
                    v <<= 1;
                    tuple_size += 1;
                }
            } else {
                tuple_size = 3;
            }

            let mut t = interval as u64;
            while t != 0 {
                t <<= 1;
                tuple_size += 1;
            }

            tuple_size * ((stream.length / interval) as usize + 2)
        } else if self.skeleton.index_intvl > 0 {
            let base = (3600.0 * 11.2 * (CLOCK_FREQ as f64)
                / (self.skeleton.index_intvl as f64))
                * (self.skeleton.index_ratio as f64);
            base as usize
        } else {
            0
        };

        size = ((size as f64) * (8.0 / 7.0)) as usize;
        if size == 0 {
            return false;
        }
        stream.skeleton.index = vec![0u8; size];
        stream.skeleton.index_size = size;
        stream.skeleton.index_payload = 0;
        true
    }

    fn add_index_entry(&mut self, time: VlcTick, stream_idx: usize) -> bool {
        if !self.skeleton.create || self.skeleton.index_intvl == 0 {
            return false;
        }
        let stream = &mut self.active_streams[stream_idx];
        if stream.skeleton.index.is_empty() {
            return false;
        }
        if stream.skeleton.last_keyframe_pos == 0 {
            stream.skeleton.last_keyframe_pos = self.segment_start as u64;
        }
        let pos_delta = (self.pos as u64).saturating_sub(stream.skeleton.last_keyframe_pos);
        let time_delta = time - stream.skeleton.last_keyframe_time;
        if time_delta <= self.skeleton.index_intvl || pos_delta <= 0xFFFF {
            return false;
        }

        let mut offset = stream.skeleton.index_payload;
        let Some(n1) = write_qw_variable_le(pos_delta, offset, &mut stream.skeleton.index) else {
            return false;
        };
        offset += n1;
        let Some(n2) =
            write_qw_variable_le(time_delta.max(0) as u64, offset, &mut stream.skeleton.index)
        else {
            return false;
        };
        stream.skeleton.index_payload = offset + n2;
        stream.skeleton.index_count += 1;
        stream.skeleton.last_keyframe_pos = self.pos as u64;
        stream.skeleton.last_keyframe_time = time;
        true
    }
}

// ============================================================================
// Pure helper functions
// ============================================================================

/// Encodes a 64-bit unsigned integer using Ogg Skeleton variable-length LE7 (`WriteQWVariableLE`).
pub fn write_qw_variable_le(mut val: u64, offset: usize, buffer: &mut [u8]) -> Option<usize> {
    let mut pos = offset;
    let mut written = 0usize;
    loop {
        if pos >= buffer.len() {
            return None;
        }
        let mut byte = (val & 0x7F) as u8;
        val >>= 7;
        written += 1;
        if val == 0 {
            byte |= 0x80;
            buffer[pos] = byte;
            return Some(written);
        }
        buffer[pos] = byte;
        pos += 1;
    }
}

/// Dirac frame rounding macro (`FRAME_ROUND` in `ogg.c`).
#[inline]
const fn frame_round(mut a: i64) -> i64 {
    if (a + 5000 / CLOCK_FREQ) > (a / CLOCK_FREQ) {
        a += 5000;
    }
    a / CLOCK_FREQ
}

fn select_next_stream(inputs: &[OggMuxInput]) -> Option<(usize, VlcTick)> {
    let mut best: Option<(usize, VlcTick)> = None;
    for (idx, input) in inputs.iter().enumerate() {
        if let Some(front) = input.fifo.front() {
            match best {
                None => best = Some((idx, front.dts)),
                Some((_, best_dts)) if front.dts < best_dts => {
                    best = Some((idx, front.dts));
                }
                _ => {}
            }
        }
    }
    best
}

fn ogg_stream_get_pages(os: &mut OggStreamState, mut pts: VlcTick, flush: bool) -> Vec<VlcFrame> {
    let mut out = Vec::new();
    loop {
        let page = if flush { os.flush() } else { os.pageout() };
        let Some(page) = page else {
            break;
        };
        let mut frame = VlcFrame::new(page.into_bytes());
        frame.dts = 0;
        frame.pts = pts;
        frame.length = 0;
        pts = 0;
        out.push(frame);
    }
    out
}

#[inline]
fn ogg_stream_flush(os: &mut OggStreamState, pts: VlcTick) -> Vec<VlcFrame> {
    ogg_stream_get_pages(os, pts, true)
}

#[inline]
fn ogg_stream_pageout(os: &mut OggStreamState, pts: VlcTick) -> Vec<VlcFrame> {
    ogg_stream_get_pages(os, pts, false)
}

/// Distributes `length` across emitted Ogg pages (`OggSetDate`).
pub fn ogg_set_date(pages: &mut [VlcFrame], mut dts: VlcTick, length: VlcTick) {
    let count = pages.len() as i64;
    if count == 0 {
        return;
    }
    let delta = length / count;
    for p in pages {
        p.dts = dts;
        p.length = delta;
        dts += delta;
    }
}

/// Serializes an Ogg Skeleton index packet (`OggGetSkeletonIndex`).
pub fn build_skeleton_index(stream: &OggStream) -> Vec<u8> {
    let mut buf = vec![0u8; INDEX_BASE_SIZE + stream.skeleton.index_size];
    buf[0..6].copy_from_slice(b"index\0");
    set_dwle(&mut buf[6..], stream.serial_no as u32);
    set_qwle(&mut buf[10..], stream.skeleton.index_count);
    set_qwle(&mut buf[18..], CLOCK_FREQ as u64);
    set_qwle(&mut buf[34..], stream.length as u64);
    let payload_len = stream.skeleton.index_payload.min(stream.skeleton.index.len());
    buf[INDEX_BASE_SIZE..INDEX_BASE_SIZE + payload_len]
        .copy_from_slice(&stream.skeleton.index[..payload_len]);
    buf
}

/// Serializes an Ogg Skeleton fisbone packet (`OggGetSkeletonFisbone`).
pub fn build_skeleton_fisbone(
    input: &OggMuxInput,
    stream: &OggStream,
    all_inputs: &[OggMuxInput],
) -> Vec<u8> {
    let content_type = match stream.fmt.codec {
        c if c == VLC_CODEC_VORBIS => "audio/vorbis",
        c if c == VLC_CODEC_THEORA => "video/theora",
        c if c == VLC_CODEC_DAALA => "video/daala",
        c if c == VLC_CODEC_SPEEX => "audio/speex",
        c if c == VLC_CODEC_FLAC => "audio/flac",
        c if c == VLC_CODEC_CMML => "text/cmml",
        c if c == VLC_CODEC_KATE => "application/kate",
        c if c == VLC_CODEC_VP8 => "video/x-vp8",
        _ => "application/octet-stream",
    };

    let mut header_bytes = Vec::new();
    let mut header_count: u32 = 0;

    let ct_hdr = format!("Content-Type: {content_type}\r\n");
    header_bytes.extend_from_slice(ct_hdr.as_bytes());
    header_count += 1;

    if input.fmt.priority > ES_PRIORITY_NOT_SELECTABLE {
        let mut max_prio = ES_PRIORITY_MIN;
        for other in all_inputs {
            if other.fmt.cat == input.fmt.cat {
                max_prio = max_prio.max(other.fmt.priority);
            }
        }
        let role_val = match input.fmt.cat {
            EsCategory::Audio | EsCategory::Video => {
                if input.fmt.priority == max_prio && max_prio >= ES_PRIORITY_SELECTABLE_MIN {
                    if input.fmt.cat == EsCategory::Video {
                        Some("video/main")
                    } else {
                        Some("audio/main")
                    }
                } else if input.fmt.cat == EsCategory::Video {
                    Some("video/alternate")
                } else {
                    Some("audio/alternate")
                }
            }
            EsCategory::Spu => {
                if input.fmt.codec == VLC_CODEC_KATE {
                    Some("text/karaoke")
                } else {
                    Some("text/subtitle")
                }
            }
            _ => None,
        };
        if let Some(rv) = role_val {
            let role_hdr = format!("Role: {rv}\r\n");
            header_bytes.extend_from_slice(role_hdr.as_bytes());
            header_count += 1;
        }
    }

    let mut buf = vec![0u8; FISBONE_BASE_SIZE + header_bytes.len()];
    buf[0..8].copy_from_slice(b"fisbone\0");
    set_dwle(&mut buf[8..], FISBONE_BASE_OFFSET);
    set_dwle(&mut buf[12..], stream.serial_no as u32);
    set_dwle(&mut buf[16..], header_count);

    match input.fmt.cat {
        EsCategory::Video => {
            set_qwle(&mut buf[20..], stream.fmt.video.frame_rate as u64);
            set_qwle(&mut buf[28..], stream.fmt.video.frame_rate_base as u64);
        }
        EsCategory::Audio => {
            set_qwle(&mut buf[20..], input.fmt.audio.rate as u64);
            set_qwle(&mut buf[28..], 1);
        }
        _ => {
            set_qwle(&mut buf[20..], 1000);
            set_qwle(&mut buf[28..], 1);
        }
    }

    if !input.fmt.extra.is_empty() {
        let preroll = xiph_count_unknown_headers(&input.fmt.extra, input.fmt.codec) as u32;
        set_dwle(&mut buf[44..], preroll);
    }

    buf[FISBONE_BASE_SIZE..].copy_from_slice(&header_bytes);
    buf
}

/// Serializes an OggDS stream header packet (`OggFillDsHeader`).
pub fn serialize_ds_header(hdr: &OggdsHeader, cat: EsCategory) -> Vec<u8> {
    let total_len = 1 + 8 + 4 + 4 + 8 + 8 + 4 + 4 + 2 + 2 + 8 + 4 + hdr.extra.len();
    let mut buf = vec![0u8; total_len];
    let mut idx = 0usize;

    buf[idx] = hdr.packet_type;
    idx += 1;
    buf[idx..idx + 8].copy_from_slice(&hdr.stream_type);
    idx += 8;
    buf[idx..idx + 4].copy_from_slice(&hdr.sub_type);
    idx += 4;

    let size_offset = idx;
    idx += 4;

    set_qwle(&mut buf[idx..], hdr.time_unit as u64);
    idx += 8;
    set_qwle(&mut buf[idx..], hdr.samples_per_unit as u64);
    idx += 8;
    set_dwle(&mut buf[idx..], hdr.default_len as u32);
    idx += 4;
    set_dwle(&mut buf[idx..], hdr.buffer_size as u32);
    idx += 4;
    set_wle(&mut buf[idx..], hdr.bits_per_sample as u16);
    idx += 2;
    set_wle(&mut buf[idx..], hdr.padding_0 as u16);
    idx += 2;

    match (cat, hdr.specific) {
        (EsCategory::Video, OggdsHeaderSpecific::Video(v)) => {
            set_dwle(&mut buf[idx..], v.width as u32);
            set_dwle(&mut buf[idx + 4..], v.height as u32);
        }
        (EsCategory::Audio, OggdsHeaderSpecific::Audio(a)) => {
            set_wle(&mut buf[idx..], a.channels as u16);
            set_wle(&mut buf[idx + 2..], a.block_align as u16);
            set_dwle(&mut buf[idx + 4..], a.avg_bytes_per_sec as u32);
        }
        _ => {}
    }
    idx += 8;

    set_dwle(&mut buf[idx..], hdr.padding_1 as u32);
    idx += 4;

    if !hdr.extra.is_empty() {
        buf[idx..idx + hdr.extra.len()].copy_from_slice(&hdr.extra);
        idx += hdr.extra.len();
    }

    set_dwle(&mut buf[size_offset..], (idx - 1) as u32);
    buf
}

/// Fills a 26-byte OggVP8 identification header (`OggFillVP8Header`).
pub fn fill_vp8_header(buf: &mut [u8], input_fmt: &OggEsFormat, stream_fmt: &OggEsFormat) {
    buf[0..8].copy_from_slice(b"OVP80\x01\x01\x00");
    set_wbe(&mut buf[8..], input_fmt.video.width as u16);
    set_dwbe(&mut buf[14..], input_fmt.video.sar_den);
    set_dwbe(&mut buf[11..], input_fmt.video.sar_num);
    set_wbe(&mut buf[10..], input_fmt.video.height as u16);
    set_dwbe(&mut buf[18..], stream_fmt.video.frame_rate);
    set_dwbe(&mut buf[22..], stream_fmt.video.frame_rate_base);
}

// ============================================================================
// Unit tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_variable_le7_and_ogg_crc() {
        let mut buf = [0u8; 16];
        let n0 = write_qw_variable_le(0, 0, &mut buf).unwrap();
        assert_eq!(n0, 1);
        assert_eq!(buf[0], 0x80);

        let n1 = write_qw_variable_le(0x1_0000, 0, &mut buf).unwrap();
        assert_eq!(n1, 3);
        assert_eq!(&buf[..3], &[0x00, 0x00, 0x84]);

        let mut os = OggStreamState::default();
        os.init(42);
        os.packetin(&OggPacket {
            packet: b"fLaC".to_vec(),
            b_o_s: true,
            e_o_s: false,
            granulepos: 0,
            packetno: 0,
        });
        let page = os.flush().expect("page should flush");
        assert_eq!(&page.header[0..4], b"OggS");
        assert_eq!(page.header[5] & 0x02, 0x02);
        assert_eq!(&page.body, b"fLaC");

        let mut zero_crc_hdr = page.header.clone();
        let stored_crc = u32::from_le_bytes(zero_crc_hdr[22..26].try_into().unwrap());
        zero_crc_hdr[22..26].fill(0);
        assert_eq!(stored_crc, ogg_crc32(&zero_crc_hdr, &page.body));
    }

    #[test]
    fn test_xiph_split_and_vp8_header() {
        // 3 packets: sizes 4, 256, 3
        let mut extra = vec![2, 4, 255, 1];
        extra.extend_from_slice(b"hdr0");
        extra.extend(vec![0xAA; 256]);
        extra.extend_from_slice(b"end");

        let pkts = xiph_split_headers(&extra).expect("valid xiph extradata");
        assert_eq!(pkts.len(), 3);
        assert_eq!(pkts[0], b"hdr0");
        assert_eq!(pkts[1].len(), 256);
        assert_eq!(pkts[2], b"end");

        let fmt = OggEsFormat {
            cat: EsCategory::Video,
            codec: VLC_CODEC_VP8,
            video: OggVideoFormat {
                width: 1280,
                height: 720,
                frame_rate: 30000,
                frame_rate_base: 1001,
                sar_num: 1,
                sar_den: 1,
            },
            ..Default::default()
        };
        let mut vp8 = [0u8; VP8_HEADER_SIZE];
        fill_vp8_header(&mut vp8, &fmt, &fmt);
        assert_eq!(&vp8[0..8], b"OVP80\x01\x01\x00");
        assert_eq!(u16::from_be_bytes([vp8[8], vp8[9]]), 1280);
        assert_eq!(u16::from_be_bytes([vp8[10], vp8[11]]), 720);
        assert_eq!(&vp8[12..15], &[0, 0, 1]);
        assert_eq!(&vp8[15..18], &[0, 0, 1]);
        assert_eq!(u32::from_be_bytes(vp8[18..22].try_into().unwrap()), 30000);
        assert_eq!(u32::from_be_bytes(vp8[22..26].try_into().unwrap()), 1001);
    }

    #[test]
    fn test_oggds_and_mux_end_to_end() {
        let mut mux = OggMuxer::open(OggMuxConfig {
            index_interval_ms: 500,
            index_ratio: 1.0,
            initial_serial_no: 100,
        });
        assert_eq!(
            mux.control(OggMuxControl::GetMime),
            OggMuxControlResult::Mime("application/ogg".to_string())
        );

        let mut audio_in = OggMuxInput::new(
            0,
            OggEsFormat {
                cat: EsCategory::Audio,
                codec: VLC_CODEC_FLAC,
                audio: OggAudioFormat {
                    rate: 48_000,
                    channels: 2,
                    bits_per_sample: 16,
                    block_align: 4,
                },
                extra: vec![0x42; 34],
                ..Default::default()
            },
        );
        mux.add_stream(&audio_in).expect("flac stream accepted");

        let mut frame = VlcFrame::new(vec![0xff, 0xf8, 0x01, 0x02]);
        frame.dts = vlc_tick_from_ms(100);
        frame.pts = frame.dts;
        frame.length = vlc_tick_from_ms(20);
        audio_in.push_frame(frame);

        let mut out = MemoryAccessOut::new(true);
        let mut inputs = [audio_in];
        mux.mux(&mut out, &mut inputs).expect("mux succeeds");
        mux.del_stream(&mut out, &mut inputs[0]);
        mux.close(&mut out);

        assert!(out.data.starts_with(b"OggS"));
        assert!(out.data.windows(4).any(|w| w == b"fLaC"));
        assert_eq!(mux.streams, 0);
    }
}
