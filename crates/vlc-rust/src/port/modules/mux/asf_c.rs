//! Pure-Rust port of `videolan/vlc` `modules/mux/asf.c` (ASF/ASFH muxer).
//!
//! Upstream source: `videolan/vlc` `modules/mux/asf.c`
//! Copyright (C) 2003-2004, 2006 VLC authors and VideoLAN
//! Authors: Laurent Aimar <fenrir@via.ecp.fr>, Gildas Bazin <gbazin@videolan.org>
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;
use std::collections::VecDeque;

/// Maximum number of elementary streams supported in a single ASF muxer instance.
pub const MAX_ASF_TRACKS: usize = 128;

/// Configuration option prefix (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-asf-";

/// Default ASF packet size in bytes.
pub const ASF_DEFAULT_PACKET_SIZE: usize = 4096;

/// Default ASF preroll duration in milliseconds.
pub const ASF_DEFAULT_PREROLL_TIME_MS: i64 = 2000;

/// Supported stream output options (`ppsz_sout_options`).
pub const SOUT_OPTIONS: &[&str] = &["title", "author", "copyright", "comment", "rating"];

/// Block/frame flags mirrored from `include/vlc_frame.h` and `include/vlc_block.h`.
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
pub const BLOCK_FLAG_TYPE_P: u32 = 0x0004;
pub const BLOCK_FLAG_TYPE_B: u32 = 0x0008;
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;

/// WAVEFORMATEX structure size in bytes (`sizeof(WAVEFORMATEX)`).
pub const SIZEOF_WAVEFORMATEX: usize = 18;

/// BITMAPINFOHEADER structure size in bytes (`sizeof(VLC_BITMAPINFOHEADER)`).
pub const SIZEOF_BITMAPINFOHEADER: usize = 40;

/// Microsoft WAVE format tag identifiers (`include/vlc_codecs.h`).
pub const WAVE_FORMAT_PCM: u16 = 0x0001;
pub const WAVE_FORMAT_MPEG: u16 = 0x0050;
pub const WAVE_FORMAT_MPEGLAYER3: u16 = 0x0055;
pub const WAVE_FORMAT_AAC: u16 = 0x00FF;
pub const WAVE_FORMAT_WMA1: u16 = 0x0160;
pub const WAVE_FORMAT_WMA2: u16 = 0x0161;
pub const WAVE_FORMAT_WMAP: u16 = 0x0162;
pub const WAVE_FORMAT_WMAL: u16 = 0x0163;
pub const WAVE_FORMAT_A52: u16 = 0x2000;

/// VLC audio codec FourCC constants (`include/vlc_fourcc.h`).
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const VLC_CODEC_MP2: VlcFourcc = VlcFourcc::from_bytes(*b"mp2 ");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_WMA1: VlcFourcc = VlcFourcc::from_bytes(*b"WMA1");
pub const VLC_CODEC_WMA2: VlcFourcc = VlcFourcc::from_bytes(*b"WMA2");
pub const VLC_CODEC_WMAP: VlcFourcc = VlcFourcc::from_bytes(*b"WMAP");
pub const VLC_CODEC_WMAL: VlcFourcc = VlcFourcc::from_bytes(*b"WMAL");
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");

/// VLC video codec FourCC constants (`include/vlc_fourcc.h`).
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_DIV1: VlcFourcc = VlcFourcc::from_bytes(*b"DIV1");
pub const VLC_CODEC_DIV2: VlcFourcc = VlcFourcc::from_bytes(*b"DIV2");
pub const VLC_CODEC_DIV3: VlcFourcc = VlcFourcc::from_bytes(*b"DIV3");
pub const VLC_CODEC_WMV1: VlcFourcc = VlcFourcc::from_bytes(*b"WMV1");
pub const VLC_CODEC_WMV2: VlcFourcc = VlcFourcc::from_bytes(*b"WMV2");
pub const VLC_CODEC_WMV3: VlcFourcc = VlcFourcc::from_bytes(*b"WMV3");
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");

/// Windows/ASF GUID (`vlc_guid_t` / `GUID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcGuid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl VlcGuid {
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    /// Parse a 16-byte little-endian ASF GUID (`ASF_GetGUID`).
    pub fn from_le_bytes(data: &[u8; 16]) -> Self {
        Self {
            data1: u32::from_le_bytes([data[0], data[1], data[2], data[3]]),
            data2: u16::from_le_bytes([data[4], data[5]]),
            data3: u16::from_le_bytes([data[6], data[7]]),
            data4: [
                data[8], data[9], data[10], data[11], data[12], data[13], data[14], data[15],
            ],
        }
    }

    /// Serialize this GUID to 16 little-endian bytes.
    pub fn to_le_bytes(self) -> [u8; 16] {
        let d1 = self.data1.to_le_bytes();
        let d2 = self.data2.to_le_bytes();
        let d3 = self.data3.to_le_bytes();
        [
            d1[0],
            d1[1],
            d1[2],
            d1[3],
            d2[0],
            d2[1],
            d3[0],
            d3[1],
            self.data4[0],
            self.data4[1],
            self.data4[2],
            self.data4[3],
            self.data4[4],
            self.data4[5],
            self.data4[6],
            self.data4[7],
        ]
    }
}

/// ASF GUID constants from `modules/demux/asf/libasf_guid.h`.
pub const ASF_OBJECT_HEADER_GUID: VlcGuid =
    VlcGuid::new(0x75B2_2630, 0x668E, 0x11CF, [0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C]);
pub const ASF_OBJECT_DATA_GUID: VlcGuid =
    VlcGuid::new(0x75B2_2636, 0x668E, 0x11CF, [0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C]);
pub const ASF_OBJECT_INDEX_GUID: VlcGuid =
    VlcGuid::new(0xD6E2_29D3, 0x35DA, 0x11D1, [0x90, 0x34, 0x00, 0xA0, 0xC9, 0x03, 0x49, 0xBE]);
pub const ASF_OBJECT_FILE_PROPERTIES_GUID: VlcGuid =
    VlcGuid::new(0x8cab_dca1, 0xa947, 0x11cf, [0x8e, 0xe4, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
pub const ASF_OBJECT_STREAM_PROPERTIES_GUID: VlcGuid =
    VlcGuid::new(0xB7DC_0791, 0xA9B7, 0x11CF, [0x8E, 0xE6, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
pub const ASF_OBJECT_HEADER_EXTENSION_GUID: VlcGuid =
    VlcGuid::new(0x5FBF_03B5, 0xA92E, 0x11CF, [0x8E, 0xE3, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
pub const ASF_OBJECT_CODEC_LIST_GUID: VlcGuid =
    VlcGuid::new(0x86D1_5240, 0x311D, 0x11D0, [0xA3, 0xA4, 0x00, 0xA0, 0xC9, 0x03, 0x48, 0xF6]);
pub const ASF_OBJECT_CONTENT_DESCRIPTION_GUID: VlcGuid =
    VlcGuid::new(0x75B2_2633, 0x668E, 0x11CF, [0xa6, 0xd9, 0x00, 0xaa, 0x00, 0x62, 0xce, 0x6c]);
pub const ASF_OBJECT_METADATA_GUID: VlcGuid =
    VlcGuid::new(0xC5F8_CBEA, 0x5BAF, 0x4877, [0x84, 0x67, 0xAA, 0x8C, 0x44, 0xFA, 0x4C, 0xCA]);
pub const ASF_OBJECT_EXTENDED_STREAM_PROPERTIES_GUID: VlcGuid =
    VlcGuid::new(0x14E6_A5CB, 0xC672, 0x4332, [0x83, 0x99, 0xA9, 0x69, 0x52, 0x06, 0x5B, 0x5A]);
pub const ASF_GUID_RESERVED_1: VlcGuid =
    VlcGuid::new(0xABD3_D211, 0xA9BA, 0x11cf, [0x8E, 0xE6, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
pub const ASF_GUID_RESERVED_2: VlcGuid =
    VlcGuid::new(0x86D1_5241, 0x311D, 0x11D0, [0xA3, 0xA4, 0x00, 0xA0, 0xC9, 0x03, 0x48, 0xF6]);
pub const ASF_OBJECT_STREAM_TYPE_AUDIO: VlcGuid =
    VlcGuid::new(0xF869_9E40, 0x5B4D, 0x11CF, [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B]);
pub const ASF_OBJECT_STREAM_TYPE_VIDEO: VlcGuid =
    VlcGuid::new(0xbc19_efc0, 0x5B4D, 0x11CF, [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B]);
pub const ASF_NO_ERROR_CORRECTION_GUID: VlcGuid =
    VlcGuid::new(0x20FB_5700, 0x5B55, 0x11CF, [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B]);
pub const ASF_GUID_AUDIO_CONCEAL_SPREAD: VlcGuid =
    VlcGuid::new(0xBFC3_CD50, 0x618F, 0x11CF, [0x8B, 0xB2, 0x00, 0xAA, 0x00, 0xB4, 0xE2, 0x20]);

/// Convert a VLC tick (1us) to Microsoft 100ns units (`MSFTIME_FROM_VLC_TICK`).
#[inline]
pub const fn msftime_from_vlc_tick(vtk: VlcTick) -> i64 {
    const SCALE: i64 = 10_000_000 / CLOCK_FREQ;
    vtk.saturating_mul(SCALE)
}

/// Reduce a fraction `(num, den)` so neither component exceeds `max_val` (`vlc_ureduce`).
/// Returns `(reduced_num, reduced_den, is_exact)`.
pub fn vlc_ureduce(mut num: u64, mut den: u64, mut max_val: u64) -> (u32, u32, bool) {
    if den == 0 {
        return (0, 1, true);
    }

    let mut gcd = num;
    let mut b = den;
    while b != 0 {
        let r = gcd % b;
        gcd = b;
        b = r;
    }
    if gcd > 0 {
        num /= gcd;
        den /= gcd;
    }

    if max_val == 0 || max_val > u32::MAX as u64 {
        max_val = u32::MAX as u64;
    }

    let mut exact = true;
    if num > max_val || den > max_val {
        let (mut a0_num, mut a0_den) = (0u64, 1u64);
        let (mut a1_num, mut a1_den) = (1u64, 0u64);
        exact = false;

        loop {
            let x = num / den;
            if x > max_val {
                break;
            }
            let a2n = x.saturating_mul(a1_num).saturating_add(a0_num);
            let a2d = x.saturating_mul(a1_den).saturating_add(a0_den);

            if a2n > max_val || a2d > max_val {
                break;
            }

            num %= den;
            a0_num = a1_num;
            a0_den = a1_den;
            a1_num = a2n;
            a1_den = a2d;

            if num == 0 {
                break;
            }
            std::mem::swap(&mut num, &mut den);
        }

        num = a1_num;
        den = a1_den;

        if den == 0 {
            num = max_val;
            den = 1;
        }
    }

    (num as u32, den as u32, exact)
}

/// Safe fixed-capacity little-endian byte writer mirroring `bo_t`.
#[derive(Debug, Clone)]
pub struct AsfBufferOut {
    buffer: Vec<u8>,
    pos: usize,
}

impl AsfBufferOut {
    /// Allocate a zeroed fixed-capacity buffer (`bo_init` over `block_Alloc`).
    pub fn with_capacity(size: usize) -> Self {
        Self {
            buffer: vec![0u8; size],
            pos: 0,
        }
    }

    /// Current logical write cursor (`i_buffer`).
    pub fn len(&self) -> usize {
        self.pos
    }

    /// Whether no bytes have been written yet.
    pub fn is_empty(&self) -> bool {
        self.pos == 0
    }

    /// Allocated capacity (`i_buffer_size`).
    pub fn capacity(&self) -> usize {
        self.buffer.len()
    }

    /// Borrow underlying buffer slice.
    pub fn as_slice(&self) -> &[u8] {
        &self.buffer
    }

    /// Mutable access to underlying buffer slice.
    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        &mut self.buffer
    }

    /// Consume and return the backing `Vec<u8>`.
    pub fn into_vec(self) -> Vec<u8> {
        self.buffer
    }

    /// Write a single byte (`bo_add_u8`).
    pub fn add_u8(&mut self, val: u8) {
        if self.pos < self.buffer.len() {
            self.buffer[self.pos] = val;
        }
        self.pos += 1;
    }

    /// Write a little-endian `u16` (`bo_addle_u16`).
    pub fn addle_u16(&mut self, val: u16) {
        self.add_u8((val & 0xff) as u8);
        self.add_u8(((val >> 8) & 0xff) as u8);
    }

    /// Write a little-endian `u32` (`bo_addle_u32`).
    pub fn addle_u32(&mut self, val: u32) {
        self.addle_u16((val & 0xffff) as u16);
        self.addle_u16(((val >> 16) & 0xffff) as u16);
    }

    /// Write a little-endian `u64` (`bo_addle_u64`).
    pub fn addle_u64(&mut self, val: u64) {
        self.addle_u32((val & 0xffff_ffff) as u32);
        self.addle_u32(((val >> 32) & 0xffff_ffff) as u32);
    }

    /// Copy raw bytes up to remaining capacity while advancing cursor by `mem.len()` (`bo_add_mem`).
    pub fn add_mem(&mut self, mem: &[u8]) {
        let rem = self.buffer.len().saturating_sub(self.pos);
        let copy_len = mem.len().min(rem);
        if copy_len > 0 {
            self.buffer[self.pos..self.pos + copy_len].copy_from_slice(&mem[..copy_len]);
        }
        self.pos += mem.len();
    }

    /// Write a length-prefixed NUL-terminated UTF-16LE string (`bo_addle_str16`).
    pub fn addle_str16(&mut self, s: &str) {
        let bytes = s.as_bytes();
        self.addle_u16((bytes.len() + 1) as u16);
        for &b in bytes {
            self.addle_u16(b as u16);
        }
        self.addle_u16(0);
    }

    /// Write a NUL-terminated UTF-16LE string without a length prefix (`bo_addle_str16_nosize`).
    pub fn addle_str16_nosize(&mut self, s: &str) {
        for &b in s.as_bytes() {
            self.addle_u16(b as u16);
        }
        self.addle_u16(0);
    }

    /// Write an ASF GUID in little-endian wire layout (`bo_add_guid`).
    pub fn add_guid(&mut self, guid: &VlcGuid) {
        self.addle_u32(guid.data1);
        self.addle_u16(guid.data2);
        self.addle_u16(guid.data3);
        for &b in &guid.data4 {
            self.add_u8(b);
        }
    }
}

/// Write an MMSH/ASF-HTTP 12-byte framing chunk header (`asf_chunk_add`).
pub fn asf_chunk_add(bo: &mut AsfBufferOut, chunk_type: u16, len: u16, flags: u16, seq: u32) {
    bo.addle_u16(chunk_type);
    bo.addle_u16(len.wrapping_add(8));
    bo.addle_u32(seq);
    bo.addle_u16(flags);
    bo.addle_u16(len.wrapping_add(8));
}

/// Strip leading bytes up to and including a VC-1 ASF frame/field start code (`00 00 01 0D/0C`).
pub fn vc1_strip_start_code(data: &[u8]) -> &[u8] {
    let mut i = 0usize;
    while data.len().saturating_sub(i) >= 4 {
        if data[i] == 0x00
            && data[i + 1] == 0x00
            && data[i + 2] == 0x01
            && (data[i + 3] == 0x0D || data[i + 3] == 0x0C)
        {
            return &data[i + 4..];
        }
        i += 1;
    }
    &data[i..]
}

/// Audio stream format parameters (`es_format_t::audio`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsfAudioFormat {
    pub channels: u16,
    pub rate: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
}

/// Video stream format parameters (`es_format_t::video`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsfVideoFormat {
    pub width: u32,
    pub height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsfEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub bitrate: u32,
    pub extra: Vec<u8>,
    pub audio: AsfAudioFormat,
    pub video: AsfVideoFormat,
}

impl Default for AsfEsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Unknown,
            codec: VlcFourcc(0),
            original_fourcc: VlcFourcc(0),
            bitrate: 0,
            extra: Vec::new(),
            audio: AsfAudioFormat::default(),
            video: AsfVideoFormat::default(),
        }
    }
}

/// Per-track ASF muxer state (`asf_track_t`).
#[derive(Debug, Clone)]
pub struct AsfTrack {
    pub id: u16,
    pub category: EsCategory,
    pub tag: u16,
    pub fourcc: VlcFourcc,
    pub name: &'static str,
    pub block_align: u16,
    pub audio_correction: bool,
    pub sequence: u8,
    pub extra: Vec<u8>,
    pub extended: bool,
    pub fmt: AsfEsFormat,
}

/// Muxer configuration options (`sout-asf-*`).
#[derive(Debug, Clone)]
pub struct AsfConfig {
    pub asf_http: bool,
    pub packet_size: usize,
    pub bitrate_override: i64,
    pub preroll_time_ms: i64,
    pub title: String,
    pub author: String,
    pub copyright: String,
    pub comment: String,
    pub rating: String,
    /// Optional explicit file ID; when `None`, a deterministic/seeded GUID with `0xbabac001` prefix is generated.
    pub file_id: Option<VlcGuid>,
}

impl Default for AsfConfig {
    fn default() -> Self {
        Self {
            asf_http: false,
            packet_size: ASF_DEFAULT_PACKET_SIZE,
            bitrate_override: 0,
            preroll_time_ms: ASF_DEFAULT_PREROLL_TIME_MS,
            title: String::new(),
            author: String::new(),
            copyright: String::new(),
            comment: String::new(),
            rating: String::new(),
            file_id: None,
        }
    }
}

/// Control queries supported by the ASF muxer (`sout_mux_query_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AsfMuxControl {
    CanAddStreamWhileMuxing,
    GetMime,
}

/// Control query response.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum AsfControlResult {
    CanAddStreamWhileMuxing(bool),
    Mime(&'static str),
}

/// Pending packet assembly state (`pk`, `i_pk_used`, `i_pk_frame`, `i_pk_dts`).
#[derive(Debug, Clone)]
struct PendingPacket {
    buffer: Vec<u8>,
    used: usize,
    frame_count: u8,
    dts: VlcTick,
}

/// Pure-Rust ASF/ASFH stream output multiplexer (`sout_mux_sys_t`).
#[derive(Debug, Clone)]
pub struct AsfMuxer {
    pub fid: VlcGuid,
    pub packet_size: usize,
    pub packet_count: i64,
    pub dts_first: VlcTick,
    pub dts_last: VlcTick,
    pub preroll_time: i64,
    pub bitrate: i64,
    pub bitrate_override: i64,
    pub tracks: Vec<AsfTrack>,
    pub write_header: bool,
    pending_pk: Option<PendingPacket>,
    pub asf_http: bool,
    pub seq: u32,
    pub title: String,
    pub author: String,
    pub copyright: String,
    pub comment: String,
    pub rating: String,
    /// Queued input FIFOs per track index (used by `mux()` when batching streams).
    fifos: Vec<VecDeque<VlcFrame>>,
}

impl AsfMuxer {
    /// Open and initialize a new ASF muxer (`Open`).
    pub fn open(cfg: AsfConfig) -> VlcResult<Self> {
        // Minimum packet size must hold the 14-byte packet header + optional 12-byte HTTP header
        // + 17-byte payload header + at least 1 byte of payload.
        let min_packet_size = if cfg.asf_http { 14 + 12 + 18 } else { 14 + 18 };
        if cfg.packet_size < min_packet_size {
            return Err(VlcError::InvalidArg(format!(
                "ASF packet size {} is below minimum {}",
                cfg.packet_size, min_packet_size
            )));
        }

        let fid = cfg.file_id.unwrap_or_else(|| {
            // Mirror `p_sys->fid.Data1 = 0xbabac001` with deterministic non-zero entropy
            // derived from config fields when no explicit FID is supplied.
            let mut h: u64 = 0x9e37_79b9_7f4a_7c15 ^ (cfg.packet_size as u64);
            for s in [&cfg.title, &cfg.author, &cfg.copyright, &cfg.comment, &cfg.rating] {
                for &b in s.as_bytes() {
                    h = h.wrapping_mul(0x100_0000_01b3).wrapping_add(b as u64);
                }
            }
            VlcGuid {
                data1: 0xbaba_c001,
                data2: (h & 0xffff) as u16,
                data3: ((h >> 16) & 0xffff) as u16,
                data4: h.to_le_bytes(),
            }
        });

        Ok(Self {
            fid,
            packet_size: cfg.packet_size,
            packet_count: 0,
            dts_first: VLC_TICK_INVALID,
            dts_last: VLC_TICK_INVALID,
            preroll_time: cfg.preroll_time_ms,
            bitrate: 0,
            bitrate_override: cfg.bitrate_override,
            tracks: Vec::new(),
            write_header: true,
            pending_pk: None,
            asf_http: cfg.asf_http,
            seq: 0,
            title: cfg.title,
            author: cfg.author,
            copyright: cfg.copyright,
            comment: cfg.comment,
            rating: cfg.rating,
            fifos: Vec::new(),
        })
    }

    /// Query muxer capabilities or MIME type (`Control`).
    pub fn control(&self, query: AsfMuxControl) -> VlcResult<AsfControlResult> {
        match query {
            AsfMuxControl::CanAddStreamWhileMuxing => {
                Ok(AsfControlResult::CanAddStreamWhileMuxing(false))
            }
            AsfMuxControl::GetMime => {
                if self.asf_http {
                    Ok(AsfControlResult::Mime("video/x-ms-asf-stream"))
                } else {
                    Ok(AsfControlResult::Mime("video/x-ms-asf"))
                }
            }
        }
    }

    /// Register a new elementary stream track (`AddStream`). Returns the 1-based track ID.
    pub fn add_stream(&mut self, fmt: &AsfEsFormat) -> VlcResult<u16> {
        if self.tracks.len() >= MAX_ASF_TRACKS {
            return Err(VlcError::Generic(
                "cannot add this track (too many tracks)".to_string(),
            ));
        }

        let mut track = match fmt.category {
            EsCategory::Audio => self.build_audio_track(fmt)?,
            EsCategory::Video => self.build_video_track(fmt)?,
            _ => {
                return Err(VlcError::Generic("unhandled track type".to_string()));
            }
        };

        track.id = (self.tracks.len() + 1) as u16;
        let id = track.id;
        self.tracks.push(track);
        self.fifos.push(VecDeque::new());

        if self.asf_http {
            self.write_header = true;
        }

        Ok(id)
    }

    fn build_audio_track(&mut self, fmt: &AsfEsFormat) -> VlcResult<AsfTrack> {
        let mut block_align = fmt.audio.block_align;
        let mut bits_per_sample = fmt.audio.bits_per_sample;
        let mut synth_extra = 0usize;
        let mut audio_correction = false;

        let (tag, name) = match fmt.codec {
            VLC_CODEC_A52 => {
                bits_per_sample = 0;
                (WAVE_FORMAT_A52, "A/52")
            }
            VLC_CODEC_MP4A => {
                bits_per_sample = 0;
                (WAVE_FORMAT_AAC, "MPEG-4 Audio")
            }
            VLC_CODEC_MP3 => {
                bits_per_sample = 0;
                block_align = 1;
                synth_extra = 12;
                (WAVE_FORMAT_MPEGLAYER3, "MPEG Audio Layer 3")
            }
            VLC_CODEC_MP2 | VLC_CODEC_MPGA => {
                bits_per_sample = 0;
                block_align = 1;
                synth_extra = 22;
                (WAVE_FORMAT_MPEG, "MPEG Audio Layer 1/2")
            }
            VLC_CODEC_WMA1 => {
                audio_correction = true;
                (WAVE_FORMAT_WMA1, "Windows Media Audio v1")
            }
            VLC_CODEC_WMA2 => {
                audio_correction = true;
                (
                    WAVE_FORMAT_WMA2,
                    "Windows Media Audio (v2) 7, 8 and 9 Series",
                )
            }
            VLC_CODEC_WMAP => {
                audio_correction = true;
                (WAVE_FORMAT_WMAP, "Windows Media Audio 9 Professional")
            }
            VLC_CODEC_WMAL => {
                audio_correction = true;
                (WAVE_FORMAT_WMAL, "Windows Media Audio 9 Lossless")
            }
            VLC_CODEC_U8 => {
                block_align = fmt.audio.channels;
                bits_per_sample = 8;
                (WAVE_FORMAT_PCM, "Raw audio 8bits")
            }
            VLC_CODEC_S16L => {
                block_align = 2 * fmt.audio.channels;
                bits_per_sample = 16;
                (WAVE_FORMAT_PCM, "Raw audio 16bits")
            }
            VLC_CODEC_S24L => {
                block_align = 3 * fmt.audio.channels;
                bits_per_sample = 24;
                (WAVE_FORMAT_PCM, "Raw audio 24bits")
            }
            VLC_CODEC_S32L => {
                block_align = 4 * fmt.audio.channels;
                bits_per_sample = 32;
                (WAVE_FORMAT_PCM, "Raw audio 32bits")
            }
            _ => {
                return Err(VlcError::Generic("unsupported audio codec".to_string()));
            }
        };

        let extra_len = SIZEOF_WAVEFORMATEX + fmt.extra.len() + synth_extra;
        let mut bo = AsfBufferOut::with_capacity(extra_len);
        bo.addle_u16(tag);
        bo.addle_u16(fmt.audio.channels);
        bo.addle_u32(fmt.audio.rate);
        bo.addle_u32(fmt.bitrate / 8);
        bo.addle_u16(block_align);
        bo.addle_u16(bits_per_sample);

        if !fmt.extra.is_empty() {
            bo.addle_u16(fmt.extra.len() as u16);
            bo.add_mem(&fmt.extra);
        } else {
            bo.addle_u16(synth_extra as u16);
            if tag == WAVE_FORMAT_MPEGLAYER3 {
                bo.addle_u16(1); // wId
                bo.addle_u32(2); // fdwFlags
                bo.addle_u16(1152); // nBlockSize
                bo.addle_u16(1); // nFramesPerBlock
                bo.addle_u16(1393); // nCodecDelay
            } else if tag == WAVE_FORMAT_MPEG {
                bo.addle_u16(2); // fwHeadLayer
                bo.addle_u32(fmt.bitrate);
                bo.addle_u16(if fmt.audio.channels == 2 { 1 } else { 8 });
                bo.addle_u16(0); // fwHeadModeExt
                bo.addle_u16(1); // wHeadEmphasis
                bo.addle_u16(16); // fwHeadFlags
                bo.addle_u32(0); // dwPTSLow
                bo.addle_u32(0); // dwPTSHigh
            }
        }

        if fmt.bitrate > 24_000 {
            self.bitrate += fmt.bitrate as i64;
        } else {
            self.bitrate += 128_000;
        }
        if self.bitrate_override != 0 {
            self.bitrate = self.bitrate_override;
        }

        Ok(AsfTrack {
            id: 0,
            category: EsCategory::Audio,
            tag,
            fourcc: VlcFourcc(0),
            name,
            block_align,
            audio_correction,
            sequence: 0,
            extra: bo.into_vec(),
            extended: false,
            fmt: fmt.clone(),
        })
    }

    fn build_video_track(&mut self, fmt: &AsfEsFormat) -> VlcResult<AsfTrack> {
        let mut extended = false;
        let mut codec_extra = Vec::new();

        let (fourcc, name) = match fmt.codec {
            VLC_CODEC_MP4V => (VlcFourcc::from_bytes(*b"MP4S"), "MPEG-4 Video"),
            VLC_CODEC_DIV3 => (VlcFourcc::from_bytes(*b"MP43"), "MSMPEG-4 V3 Video"),
            VLC_CODEC_DIV2 => (VlcFourcc::from_bytes(*b"MP42"), "MSMPEG-4 V2 Video"),
            VLC_CODEC_DIV1 => (VlcFourcc::from_bytes(*b"MPG4"), "MSMPEG-4 V1 Video"),
            VLC_CODEC_WMV1 => (VlcFourcc::from_bytes(*b"WMV1"), "Windows Media Video 7"),
            VLC_CODEC_WMV2 => (VlcFourcc::from_bytes(*b"WMV2"), "Windows Media Video 8"),
            VLC_CODEC_WMV3 => {
                extended = true;
                (VlcFourcc::from_bytes(*b"WMV3"), "Windows Media Video 9")
            }
            VLC_CODEC_VC1 => {
                extended = true;
                if !fmt.extra.is_empty() {
                    codec_extra.reserve(1 + fmt.extra.len());
                    codec_extra.push(0x01);
                    codec_extra.extend_from_slice(&fmt.extra);
                }
                (
                    VlcFourcc::from_bytes(*b"WVC1"),
                    "Windows Media Video 9 Advanced Profile",
                )
            }
            VLC_CODEC_H264 => (VlcFourcc::from_bytes(*b"h264"), "H.264/MPEG-4 AVC"),
            _ => {
                let fcc = if fmt.original_fourcc.0 != 0 {
                    fmt.original_fourcc
                } else {
                    fmt.codec
                };
                (fcc, "Unknown Video")
            }
        };

        if codec_extra.is_empty() && !fmt.extra.is_empty() {
            codec_extra.extend_from_slice(&fmt.extra);
        }

        let extra_len = 11 + SIZEOF_BITMAPINFOHEADER + codec_extra.len();
        let mut bo = AsfBufferOut::with_capacity(extra_len);
        bo.addle_u32(fmt.video.width);
        bo.addle_u32(fmt.video.height);
        bo.add_u8(0x02); // flags
        bo.addle_u16((SIZEOF_BITMAPINFOHEADER + codec_extra.len()) as u16);
        bo.addle_u32((SIZEOF_BITMAPINFOHEADER + codec_extra.len()) as u32);
        bo.addle_u32(fmt.video.width);
        bo.addle_u32(fmt.video.height);
        bo.addle_u16(1);
        bo.addle_u16(24);
        bo.add_mem(&fourcc.to_bytes());
        bo.addle_u32(0);
        bo.addle_u32(0);
        bo.addle_u32(0);
        bo.addle_u32(0);
        bo.addle_u32(0);
        if !codec_extra.is_empty() {
            bo.add_mem(&codec_extra);
        }

        if fmt.bitrate > 50_000 {
            self.bitrate += fmt.bitrate as i64;
        } else {
            self.bitrate += 512_000;
        }
        if self.bitrate_override != 0 {
            self.bitrate = self.bitrate_override;
        }

        Ok(AsfTrack {
            id: 0,
            category: EsCategory::Video,
            tag: 0,
            fourcc,
            name,
            block_align: 0,
            audio_correction: false,
            sequence: 0,
            extra: bo.into_vec(),
            extended,
            fmt: fmt.clone(),
        })
    }

    /// Remove a track by its 1-based track ID (`DelStream`).
    pub fn del_stream(&mut self, track_id: u16) -> VlcResult<()> {
        let idx = self
            .tracks
            .iter()
            .position(|t| t.id == track_id)
            .ok_or_else(|| VlcError::NotFound(format!("track {track_id} not found")))?;

        let tk = &self.tracks[idx];
        if self.bitrate_override == 0 {
            if tk.category == EsCategory::Audio {
                if tk.fmt.bitrate > 24_000 {
                    self.bitrate -= tk.fmt.bitrate as i64;
                } else {
                    self.bitrate -= 128_000;
                }
            } else if tk.category == EsCategory::Video {
                if tk.fmt.bitrate > 50_000 {
                    self.bitrate -= tk.fmt.bitrate as i64;
                } else {
                    self.bitrate -= 512_000;
                }
            }
        }

        if self.asf_http {
            self.tracks.remove(idx);
            self.fifos.remove(idx);
            self.write_header = true;
        }

        Ok(())
    }

    /// Enqueue a frame onto a track's input FIFO for `mux()`.
    pub fn push_frame(&mut self, track_id: u16, frame: VlcFrame) -> VlcResult<()> {
        let idx = self
            .tracks
            .iter()
            .position(|t| t.id == track_id)
            .ok_or_else(|| VlcError::NotFound(format!("track {track_id} not found")))?;
        self.fifos[idx].push_back(frame);
        Ok(())
    }

    /// Select the next stream with an available frame using earliest DTS (`sout_MuxGetStream`).
    fn next_stream_index(&self) -> Option<(usize, VlcTick)> {
        if self.fifos.is_empty() || self.fifos.iter().any(|q| q.is_empty()) {
            return None;
        }
        let mut best_idx = None;
        let mut best_dts = i64::MAX;
        for (i, q) in self.fifos.iter().enumerate() {
            if let Some(front) = q.front() {
                if best_idx.is_none() || front.dts < best_dts {
                    best_idx = Some(i);
                    best_dts = front.dts;
                }
            }
        }
        best_idx.map(|i| (i, best_dts))
    }

    /// Multiplex queued input frames across all tracks (`Mux`), returning generated output blocks
    /// (including the initial ASF header with `BLOCK_FLAG_HEADER` when `write_header` is set).
    pub fn mux(&mut self) -> Vec<VlcFrame> {
        let mut out_blocks = Vec::new();

        if self.write_header {
            let mut hdr = self.create_header(true);
            hdr.flags |= BLOCK_FLAG_HEADER;
            out_blocks.push(hdr);
            self.write_header = false;
        }

        while let Some((stream_idx, dts)) = self.next_stream_index() {
            if let Some(frame) = self.fifos[stream_idx].pop_front() {
                let mut pkts = self.mux_frame_at_index(stream_idx, &frame, dts);
                out_blocks.append(&mut pkts);
            }
        }

        out_blocks
    }

    /// Multiplex a single frame for the given 1-based track ID directly (`Mux` single-frame step).
    pub fn mux_frame(&mut self, track_id: u16, frame: &VlcFrame) -> VlcResult<Vec<VlcFrame>> {
        let idx = self
            .tracks
            .iter()
            .position(|t| t.id == track_id)
            .ok_or_else(|| VlcError::NotFound(format!("track {track_id} not found")))?;

        let mut out = Vec::new();
        if self.write_header {
            let mut hdr = self.create_header(true);
            hdr.flags |= BLOCK_FLAG_HEADER;
            out.push(hdr);
            self.write_header = false;
        }

        let mut pkts = self.mux_frame_at_index(idx, frame, frame.dts);
        out.append(&mut pkts);
        Ok(out)
    }

    fn mux_frame_at_index(
        &mut self,
        track_idx: usize,
        frame: &VlcFrame,
        dts: VlcTick,
    ) -> Vec<VlcFrame> {
        if self.dts_first == VLC_TICK_INVALID {
            self.dts_first = dts;
        }
        if self.dts_last < dts {
            self.dts_last = dts;
        }

        let is_vc1 = self.tracks[track_idx].fourcc == VlcFourcc::from_bytes(*b"WVC1");
        let payload_slice = if is_vc1 {
            vc1_strip_start_code(&frame.data)
        } else {
            &frame.data
        };

        self.packet_create(track_idx, payload_slice, frame.dts, frame.flags)
    }

    /// Construct the ASF Header Object + Data Object prefix (`asf_header_create`).
    pub fn create_header(&mut self, broadcast: bool) -> VlcFrame {
        let duration = if self.dts_first != VLC_TICK_INVALID && self.dts_last > self.dts_first {
            self.dts_last - self.dts_first
        } else {
            0
        };

        let mut size: usize = 30 + 104;
        let mut ci_size: usize = 44;

        for (i, tk) in self.tracks.iter_mut().enumerate() {
            tk.id = (i + 1) as u16;

            size += 78 + tk.extra.len();
            ci_size += 8 + 2 * tk.name.len();
            if tk.category == EsCategory::Audio {
                ci_size += 4;
            } else if tk.category == EsCategory::Video {
                ci_size += 6;
            }

            if tk.audio_correction {
                size += 8;
            }
        }

        let has_cd = !self.title.is_empty()
            || !self.author.is_empty()
            || !self.copyright.is_empty()
            || !self.comment.is_empty()
            || !self.rating.is_empty();

        let cd_size: usize = if has_cd {
            34 + 2
                * (self.title.len()
                    + 1
                    + self.author.len()
                    + 1
                    + self.copyright.len()
                    + 1
                    + self.comment.len()
                    + 1
                    + self.rating.len()
                    + 1)
        } else {
            0
        };

        let mut header_ext_size: usize = 46;
        let mut cm_size: usize = 0;

        for tk in &self.tracks {
            if tk.category == EsCategory::Video && tk.fmt.video.sar_num != 0 && tk.fmt.video.sar_den != 0
            {
                // 26 + 2 * (16 + 2 * sizeof("AspectRatio?")) where sizeof("AspectRatio?") == 13
                cm_size = 26 + 2 * (16 + 2 * 13);
            }
            if tk.extended {
                header_ext_size += 88;
            }
        }

        header_ext_size += cm_size;
        size += ci_size + cd_size + header_ext_size;

        let mut bo = if self.asf_http {
            let mut b = AsfBufferOut::with_capacity(size + 50 + 12);
            let seq = self.seq;
            self.seq = self.seq.wrapping_add(1);
            asf_chunk_add(&mut b, 0x4824, (size + 50) as u16, 0x0c00, seq);
            b
        } else {
            AsfBufferOut::with_capacity(size + 50)
        };

        let subo_count: u32 =
            1 + 1 + self.tracks.len() as u32 + 1 + if cd_size > 0 { 1 } else { 0 };

        // Header Object
        bo.add_guid(&ASF_OBJECT_HEADER_GUID);
        bo.addle_u64(size as u64);
        bo.addle_u32(subo_count);
        bo.add_u8(1);
        bo.add_u8(2);

        // File Properties Object
        let file_size = (size as u64)
            + 50
            + (self.packet_count as u64).saturating_mul(self.packet_size as u64);
        bo.add_guid(&ASF_OBJECT_FILE_PROPERTIES_GUID);
        bo.addle_u64(104);
        bo.add_guid(&self.fid);
        bo.addle_u64(file_size);
        bo.addle_u64(0); // creation date
        bo.addle_u64(if broadcast {
            0xffff_ffff
        } else {
            self.packet_count as u64
        });
        bo.addle_u64(msftime_from_vlc_tick(duration) as u64); // play duration (100ns)
        bo.addle_u64(msftime_from_vlc_tick(duration) as u64); // send duration (100ns)
        bo.addle_u64(self.preroll_time as u64); // preroll duration (ms)
        bo.addle_u32(if broadcast { 0x01 } else { 0x02 }); // flags
        bo.addle_u32(self.packet_size as u32);
        bo.addle_u32(self.packet_size as u32);
        bo.addle_u32(if self.bitrate > 0 {
            self.bitrate as u32
        } else {
            1
        });

        // Header Extension Object
        bo.add_guid(&ASF_OBJECT_HEADER_EXTENSION_GUID);
        bo.addle_u64(header_ext_size as u64);
        bo.add_guid(&ASF_GUID_RESERVED_1);
        bo.addle_u16(6);
        bo.addle_u32((header_ext_size - 46) as u32);

        // Extended Stream Properties Objects
        for tk in &self.tracks {
            if !tk.extended {
                continue;
            }
            let avg_duration: u64 = if tk.category == EsCategory::Video
                && tk.fmt.video.frame_rate > 0
                && tk.fmt.video.frame_rate_base > 0
            {
                (10_000_000u64 * tk.fmt.video.frame_rate_base as u64
                    + (tk.fmt.video.frame_rate as u64) / 2)
                    / (tk.fmt.video.frame_rate as u64)
            } else {
                0
            };

            bo.add_guid(&ASF_OBJECT_EXTENDED_STREAM_PROPERTIES_GUID);
            bo.addle_u64(88);
            bo.addle_u64(0);
            bo.addle_u64(0);
            bo.addle_u32(tk.fmt.bitrate);
            bo.addle_u32(self.preroll_time as u32);
            bo.addle_u32(0);
            bo.addle_u32(tk.fmt.bitrate);
            bo.addle_u32(0);
            bo.addle_u32(0);
            bo.addle_u32(0);
            bo.addle_u32(0x02);
            bo.addle_u16(tk.id);
            bo.addle_u16(0);
            bo.addle_u64(avg_duration);
            bo.addle_u16(0);
            bo.addle_u16(0);
        }

        // Metadata Object (AspectRatioX / AspectRatioY)
        if cm_size > 0 {
            if let Some(tk) = self.tracks.iter().find(|t| {
                t.category == EsCategory::Video
                    && t.fmt.video.sar_num != 0
                    && t.fmt.video.sar_den != 0
            }) {
                let (dst_num, dst_den, _) =
                    vlc_ureduce(tk.fmt.video.sar_num as u64, tk.fmt.video.sar_den as u64, 0);

                bo.add_guid(&ASF_OBJECT_METADATA_GUID);
                bo.addle_u64(cm_size as u64);
                bo.addle_u16(2);

                // 1st description record
                bo.addle_u16(0);
                bo.addle_u16(tk.id);
                bo.addle_u16((2 * ("AspectRatioX".len() + 1)) as u16);
                bo.addle_u16(0x03); // DWORD
                bo.addle_u32(4);
                bo.addle_str16_nosize("AspectRatioX");
                bo.addle_u32(dst_num);

                // 2nd description record
                bo.addle_u16(0);
                bo.addle_u16(tk.id);
                bo.addle_u16((2 * ("AspectRatioY".len() + 1)) as u16);
                bo.addle_u16(0x03); // DWORD
                bo.addle_u32(4);
                bo.addle_str16_nosize("AspectRatioY");
                bo.addle_u32(dst_den);
            }
        }

        // Content Description Object
        if cd_size > 0 {
            bo.add_guid(&ASF_OBJECT_CONTENT_DESCRIPTION_GUID);
            bo.addle_u64(cd_size as u64);
            bo.addle_u16((2 * self.title.len() + 2) as u16);
            bo.addle_u16((2 * self.author.len() + 2) as u16);
            bo.addle_u16((2 * self.copyright.len() + 2) as u16);
            bo.addle_u16((2 * self.comment.len() + 2) as u16);
            bo.addle_u16((2 * self.rating.len() + 2) as u16);

            bo.addle_str16_nosize(&self.title);
            bo.addle_str16_nosize(&self.author);
            bo.addle_str16_nosize(&self.copyright);
            bo.addle_str16_nosize(&self.comment);
            bo.addle_str16_nosize(&self.rating);
        }

        // Stream Properties Objects
        for tk in &self.tracks {
            bo.add_guid(&ASF_OBJECT_STREAM_PROPERTIES_GUID);
            bo.addle_u64((78 + tk.extra.len() + if tk.audio_correction { 8 } else { 0 }) as u64);

            if tk.category == EsCategory::Audio {
                bo.add_guid(&ASF_OBJECT_STREAM_TYPE_AUDIO);
                if tk.audio_correction {
                    bo.add_guid(&ASF_GUID_AUDIO_CONCEAL_SPREAD);
                } else {
                    bo.add_guid(&ASF_NO_ERROR_CORRECTION_GUID);
                }
            } else if tk.category == EsCategory::Video {
                bo.add_guid(&ASF_OBJECT_STREAM_TYPE_VIDEO);
                bo.add_guid(&ASF_NO_ERROR_CORRECTION_GUID);
            }

            bo.addle_u64(0); // time offset
            bo.addle_u32(tk.extra.len() as u32);
            bo.addle_u32(if tk.audio_correction { 8 } else { 0 });
            bo.addle_u16(tk.id);
            bo.addle_u32(0);
            bo.add_mem(&tk.extra);

            if tk.audio_correction {
                bo.add_u8(0x01); // span
                bo.addle_u16(tk.block_align); // virtual packet length
                bo.addle_u16(tk.block_align); // virtual chunk length
                bo.addle_u16(1); // silence length
                bo.add_u8(0x00); // data
            }
        }

        // Codec List Object
        bo.add_guid(&ASF_OBJECT_CODEC_LIST_GUID);
        bo.addle_u64(ci_size as u64);
        bo.add_guid(&ASF_GUID_RESERVED_2);
        bo.addle_u32(self.tracks.len() as u32);
        for tk in &self.tracks {
            if tk.category == EsCategory::Video {
                bo.addle_u16(1);
            } else if tk.category == EsCategory::Audio {
                bo.addle_u16(2);
            } else {
                bo.addle_u16(0xFFFF);
            }

            bo.addle_str16(tk.name);
            bo.addle_u16(0);
            if tk.category == EsCategory::Audio {
                bo.addle_u16(2);
                bo.addle_u16(tk.tag);
            } else if tk.category == EsCategory::Video {
                bo.addle_u16(4);
                bo.add_mem(&tk.fourcc.to_bytes());
            }
        }

        // Data Object header (50 bytes)
        bo.add_guid(&ASF_OBJECT_DATA_GUID);
        bo.addle_u64(50 + (self.packet_count as u64).saturating_mul(self.packet_size as u64));
        bo.add_guid(&self.fid);
        bo.addle_u64(self.packet_count as u64);
        bo.addle_u16(0x0101);

        VlcFrame::new(bo.into_vec())
    }

    /// Finalize and flush the currently accumulated ASF packet (`asf_packet_flush`).
    pub fn flush_packet(&mut self) -> Option<VlcFrame> {
        let mut pk = self.pending_pk.take()?;
        let preheader = if self.asf_http { 12 } else { 0 };
        let total_size = self.packet_size + preheader;
        let pad = total_size.saturating_sub(pk.used);

        if pk.used < pk.buffer.len() {
            pk.buffer[pk.used..].fill(0);
        }

        let mut hdr = AsfBufferOut::with_capacity(14 + preheader);
        if self.asf_http {
            let seq = self.seq;
            self.seq = self.seq.wrapping_add(1);
            asf_chunk_add(&mut hdr, 0x4424, self.packet_size as u16, 0x00, seq);
        }

        hdr.add_u8(0x82);
        hdr.addle_u16(0);
        hdr.add_u8(0x11);
        hdr.add_u8(0x5d);
        hdr.addle_u16(pad as u16);
        let send_time = ms_from_vlc_tick(pk.dts.saturating_sub(self.dts_first))
            .saturating_add(self.preroll_time);
        hdr.addle_u32(send_time as u32);
        hdr.addle_u16(0);
        hdr.add_u8(0x80 | (pk.frame_count & 0x7f));

        let hdr_bytes = hdr.into_vec();
        let copy_len = hdr_bytes.len().min(pk.buffer.len());
        pk.buffer[..copy_len].copy_from_slice(&hdr_bytes[..copy_len]);

        self.packet_count += 1;
        Some(VlcFrame::new(pk.buffer))
    }

    fn packet_create(
        &mut self,
        track_idx: usize,
        data: &[u8],
        dts: VlcTick,
        flags: u32,
    ) -> Vec<VlcFrame> {
        let mut packets = Vec::new();
        let preheader = if self.asf_http { 12 } else { 0 };
        let total_data = data.len();
        let mut pos = 0usize;

        while pos < total_data {
            if self.pending_pk.is_none() {
                self.pending_pk = Some(PendingPacket {
                    buffer: vec![0u8; self.packet_size + preheader],
                    used: 14 + preheader,
                    frame_count: 0,
                    dts,
                });
            }

            let pk_used = self.pending_pk.as_ref().map_or(0, |p| p.used);
            let pk_frame = self.pending_pk.as_ref().map_or(0, |p| p.frame_count);

            let avail = self.packet_size.saturating_sub(pk_used + 17);
            let payload_len = (total_data - pos).min(avail);

            let audio_correction = self.tracks[track_idx].audio_correction;
            if audio_correction && pk_frame > 0 && payload_len < total_data {
                // WMP dislikes split WMA packets; flush current packet and start a fresh one.
                if let Some(flushed) = self.flush_packet() {
                    packets.push(flushed);
                }
                continue;
            }

            if payload_len == 0 {
                if let Some(flushed) = self.flush_packet() {
                    packets.push(flushed);
                } else {
                    break;
                }
                continue;
            }

            let tk_id = self.tracks[track_idx].id as u8;
            let tk_seq = self.tracks[track_idx].sequence;
            let is_key = (flags & (BLOCK_FLAG_TYPE_P | BLOCK_FLAG_TYPE_B)) == 0;
            let stream_num = if is_key { 0x80 | tk_id } else { tk_id };
            let pres_time = ms_from_vlc_tick(dts.saturating_sub(self.dts_first))
                .saturating_add(self.preroll_time);

            let mut bo = AsfBufferOut::with_capacity(self.packet_size.saturating_sub(pk_used));
            bo.add_u8(stream_num);
            bo.add_u8(tk_seq);
            bo.addle_u32(pos as u32);
            bo.add_u8(0x08); // flags
            bo.addle_u32(total_data as u32);
            bo.addle_u32(pres_time as u32);
            bo.addle_u16(payload_len as u16);
            bo.add_mem(&data[pos..pos + payload_len]);

            let written_bytes = 17 + payload_len;
            if let Some(pk) = self.pending_pk.as_mut() {
                let src = bo.as_slice();
                let end = (pk_used + written_bytes).min(pk.buffer.len());
                let copy_len = end.saturating_sub(pk_used).min(src.len());
                pk.buffer[pk_used..pk_used + copy_len].copy_from_slice(&src[..copy_len]);
                pk.used += written_bytes;
                pk.frame_count = pk.frame_count.wrapping_add(1);
            }

            pos += payload_len;

            let new_used = self.pending_pk.as_ref().map_or(0, |p| p.used);
            if new_used + 17 >= self.packet_size {
                if let Some(flushed) = self.flush_packet() {
                    packets.push(flushed);
                }
            }
        }

        self.tracks[track_idx].sequence = self.tracks[track_idx].sequence.wrapping_add(1);
        packets
    }

    /// Create the trailing ASF Index Object or HTTP end chunk (`asf_stream_end_create`).
    pub fn create_stream_end(&mut self) -> VlcFrame {
        if self.asf_http {
            let mut bo = AsfBufferOut::with_capacity(12);
            let seq = self.seq;
            self.seq = self.seq.wrapping_add(1);
            asf_chunk_add(&mut bo, 0x4524, 0, 0x00, seq);
            VlcFrame::new(bo.into_vec())
        } else {
            let mut bo = AsfBufferOut::with_capacity(56);
            bo.add_guid(&ASF_OBJECT_INDEX_GUID);
            bo.addle_u64(56);
            bo.add_guid(&self.fid);
            bo.addle_u64(10_000_000);
            bo.addle_u32(5);
            bo.addle_u32(0);
            VlcFrame::new(bo.into_vec())
        }
    }

    /// Close the muxer: flush any partial packet, emit stream end, and rewrite the finalized header (`Close`).
    pub fn close(&mut self) -> AsfCloseOutput {
        let final_packet = self.flush_packet();
        let stream_end = self.create_stream_end();
        let final_header = self.create_header(false);
        AsfCloseOutput {
            final_packet,
            stream_end,
            final_header,
        }
    }
}

/// Output produced when closing an [`AsfMuxer`].
#[derive(Debug, Clone, PartialEq)]
pub struct AsfCloseOutput {
    pub final_packet: Option<VlcFrame>,
    pub stream_end: VlcFrame,
    pub final_header: VlcFrame,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_asf_guid_and_ureduce() {
        let raw = ASF_OBJECT_HEADER_GUID.to_le_bytes();
        assert_eq!(VlcGuid::from_le_bytes(&raw), ASF_OBJECT_HEADER_GUID);
        assert_eq!(msftime_from_vlc_tick(vlc_tick_from_sec(2)), 20_000_000);

        let (num, den, exact) = vlc_ureduce(1920, 1080, 0);
        assert_eq!((num, den, exact), (16, 9, true));

        let (num2, den2, exact2) = vlc_ureduce(1_000_000_000_003, 2_000_000_000_000, 100);
        assert!(!exact2);
        assert!(num2 <= 100 && den2 <= 100);
    }

    #[test]
    fn test_asf_control_and_stream_setup() {
        let mut mux = AsfMuxer::open(AsfConfig {
            title: "Test".to_string(),
            asf_http: false,
            ..Default::default()
        })
        .unwrap();

        assert_eq!(
            mux.control(AsfMuxControl::CanAddStreamWhileMuxing).unwrap(),
            AsfControlResult::CanAddStreamWhileMuxing(false)
        );
        assert_eq!(
            mux.control(AsfMuxControl::GetMime).unwrap(),
            AsfControlResult::Mime("video/x-ms-asf")
        );

        let audio_fmt = AsfEsFormat {
            category: EsCategory::Audio,
            codec: VLC_CODEC_MP3,
            bitrate: 192_000,
            audio: AsfAudioFormat {
                channels: 2,
                rate: 44_100,
                block_align: 1,
                bits_per_sample: 0,
            },
            ..Default::default()
        };
        let a_id = mux.add_stream(&audio_fmt).unwrap();
        assert_eq!(a_id, 1);
        assert_eq!(mux.tracks[0].tag, WAVE_FORMAT_MPEGLAYER3);
        assert_eq!(mux.tracks[0].extra.len(), SIZEOF_WAVEFORMATEX + 12);
        assert_eq!(mux.bitrate, 192_000);

        let video_fmt = AsfEsFormat {
            category: EsCategory::Video,
            codec: VLC_CODEC_WMV3,
            bitrate: 800_000,
            video: AsfVideoFormat {
                width: 1280,
                height: 720,
                sar_num: 1,
                sar_den: 1,
                frame_rate: 30,
                frame_rate_base: 1,
            },
            ..Default::default()
        };
        let v_id = mux.add_stream(&video_fmt).unwrap();
        assert_eq!(v_id, 2);
        assert!(mux.tracks[1].extended);
        assert_eq!(mux.tracks[1].fourcc, VlcFourcc::from_bytes(*b"WMV3"));
        assert_eq!(mux.bitrate, 992_000);
    }

    #[test]
    fn test_asf_mux_packet_and_close() {
        let mut mux = AsfMuxer::open(AsfConfig {
            packet_size: 256,
            file_id: Some(VlcGuid::new(0xbaba_c001, 1, 2, [3; 8])),
            ..Default::default()
        })
        .unwrap();

        let video_fmt = AsfEsFormat {
            category: EsCategory::Video,
            codec: VLC_CODEC_H264,
            bitrate: 500_000,
            video: AsfVideoFormat {
                width: 640,
                height: 480,
                ..Default::default()
            },
            ..Default::default()
        };
        let vid = mux.add_stream(&video_fmt).unwrap();

        let mut frame1 = VlcFrame::new(vec![0xAA; 100]);
        frame1.dts = vlc_tick_from_ms(100);
        frame1.flags = BLOCK_FLAG_TYPE_I;
        mux.push_frame(vid, frame1).unwrap();

        let mut frame2 = VlcFrame::new(vec![0xBB; 300]);
        frame2.dts = vlc_tick_from_ms(200);
        frame2.flags = BLOCK_FLAG_TYPE_P;
        mux.push_frame(vid, frame2).unwrap();

        let blocks = mux.mux();
        assert!(!blocks.is_empty());
        assert_eq!(blocks[0].flags & BLOCK_FLAG_HEADER, BLOCK_FLAG_HEADER);
        assert_eq!(
            &blocks[0].data[..16],
            &ASF_OBJECT_HEADER_GUID.to_le_bytes()
        );

        let closed = mux.close();
        assert!(closed.final_packet.is_some());
        assert_eq!(closed.stream_end.data.len(), 56);
        assert_eq!(
            &closed.stream_end.data[..16],
            &ASF_OBJECT_INDEX_GUID.to_le_bytes()
        );
        // Packet count should reflect all flushed packets.
        assert!(mux.packet_count >= 2);
        assert_eq!(
            &closed.final_header.data[..16],
            &ASF_OBJECT_HEADER_GUID.to_le_bytes()
        );
    }

    #[test]
    fn test_asf_http_chunk_and_vc1_strip() {
        let stripped = vc1_strip_start_code(&[0x99, 0x00, 0x00, 0x01, 0x0D, 0x12, 0x34]);
        assert_eq!(stripped, &[0x12, 0x34]);

        let mut mux = AsfMuxer::open(AsfConfig {
            asf_http: true,
            packet_size: 256,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(
            mux.control(AsfMuxControl::GetMime).unwrap(),
            AsfControlResult::Mime("video/x-ms-asf-stream")
        );
        let end = mux.create_stream_end();
        assert_eq!(end.data.len(), 12);
        assert_eq!(&end.data[0..2], &0x4524u16.to_le_bytes());
    }
}
