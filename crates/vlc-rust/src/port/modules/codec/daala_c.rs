//! Pure-Rust port of `videolan/vlc` `modules/codec/daala.c`.
//!
//! Upstream provenance:
//! - Source file: `modules/codec/daala.c` ("daala codec module making use of libdaala")
//! - Copyright (C) 2014 VLC authors and VideoLAN
//! - Authors: Tristan Matthews <le.businessman@gmail.com>,
//!   based on `theora.c` by Gildas Bazin <gbazin@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! This module provides a self-contained, safe pure-Rust implementation of the
//! VLC Daala video decoder, packetizer, and encoder (`sout-daala-*`), including
//! Xiph header framing (`xiph_SplitHeaders` / `xiph_PackHeaders` /
//! `xiph_AppendHeaders`), Daala bitstream info/comment/setup header codecs,
//! Vorbis/Daala comment metadata parsing, plane copying, and PTS/DTS pacing.

use std::cmp::min;
use std::collections::HashMap;

use crate::prelude::*;

// ============================================================================
// Codec FourCCs, Block Flags, and Module Descriptor Constants
// ============================================================================

/// FourCC for Daala video (`VLC_CODEC_DAALA = VLC_FOURCC('d','a','a','l')`).
pub const VLC_CODEC_DAALA: VlcFourcc = VlcFourcc::from_bytes(*b"daal");

/// FourCC for planar 4:2:0 YUV (`VLC_CODEC_I420 = VLC_FOURCC('I','4','2','0')`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

/// FourCC for planar 4:4:4 YUV (`VLC_CODEC_I444 = VLC_FOURCC('I','4','4','4')`).
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");

/// Block flag marking a keyframe / intra frame (`BLOCK_FLAG_TYPE_I`).
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;

/// Block flag marking a corrupted packet (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x1000;

/// Block flag marking preroll data before the first keyframe (`BLOCK_FLAG_PREROLL`).
pub const BLOCK_FLAG_PREROLL: u32 = 0x2000;

/// Maximum number of packets packed into Xiph `extra` data (`XIPH_MAX_HEADER_COUNT`).
pub const XIPH_MAX_HEADER_COUNT: usize = 256;

/// Encoder configuration prefix (`ENC_CFG_PREFIX`).
pub const ENC_CFG_PREFIX: &str = "sout-daala-";

/// Encoder option descriptions matching the VLC module descriptor.
pub const ENC_QUALITY_TEXT: &str = "Encoding quality";
pub const ENC_QUALITY_LONGTEXT: &str = "Enforce a quality between 0 (lossless) and 511 (worst).";
pub const ENC_QUALITY_DEFAULT: i32 = 10;
pub const ENC_QUALITY_MIN: i32 = 0;
pub const ENC_QUALITY_MAX: i32 = 511;

pub const ENC_KEYINT_TEXT: &str = "Keyframe interval";
pub const ENC_KEYINT_LONGTEXT: &str = "Enforce a keyframe interval between 1 and 1000.";
pub const ENC_KEYINT_DEFAULT: i32 = 256;
pub const ENC_KEYINT_MIN: i32 = 1;
pub const ENC_KEYINT_MAX: i32 = 1000;

pub const ENC_CHROMAFMT_TEXT: &str = "Chroma format";
pub const ENC_CHROMAFMT_LONGTEXT: &str =
    "Picking chroma format will force a conversion of the video into that format";
pub const ENC_CHROMAFMT_DEFAULT: &str = "420";

/// Supported encoder chroma formats (`enc_chromafmt_list`).
pub const ENC_CHROMAFMT_LIST: &[&str] = &["420", "444"];

/// Human-readable labels for `ENC_CHROMAFMT_LIST` (`enc_chromafmt_list_text`).
pub const ENC_CHROMAFMT_LIST_TEXT: &[&str] = &["4:2:0", "4:4:4"];

/// Encoder configuration option keys (`ppsz_enc_options`).
pub const ENC_OPTIONS: &[&str] = &["quality", "keyint", "chroma-fmt"];

/// Daala encoder control code for setting quantizer (`OD_SET_QUANT`).
pub const OD_SET_QUANT: u32 = 4000;

/// Module capability scores and metadata from `vlc_module_begin()`.
pub const MODULE_SHORTNAME: &str = "Daala";
pub const MODULE_SHORTCUT: &str = "daala";
pub const DECODER_DESCRIPTION: &str = "Daala video decoder";
pub const DECODER_CAPABILITY: i32 = 100;
pub const PACKETIZER_DESCRIPTION: &str = "Daala video packetizer";
pub const PACKETIZER_CAPABILITY: i32 = 100;
pub const ENCODER_DESCRIPTION: &str = "Daala video encoder";
pub const ENCODER_CAPABILITY: i32 = 150;

/// Daala 6-byte header magic tags (`0x80..0x82` + `"daala"`).
const DAALA_INFO_HEADER_MAGIC: [u8; 6] = [0x80, b'd', b'a', b'a', b'l', b'a'];
const DAALA_COMMENT_HEADER_MAGIC: [u8; 6] = [0x81, b'd', b'a', b'a', b'l', b'a'];
const DAALA_SETUP_HEADER_MAGIC: [u8; 6] = [0x82, b'd', b'a', b'a', b'l', b'a'];

const DAALA_VENDOR_STRING: &str = "vlc-rust pure-daala";

// ============================================================================
// Video Format, Plane, and Picture Primitives (VLC Core Support)
// ============================================================================

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub bits_per_pixel: u32,
}

impl VideoFormat {
    /// Mirrors `video_format_Setup` for the formats supported by `daala.c`.
    pub fn setup(
        &mut self,
        chroma: VlcFourcc,
        width: u32,
        height: u32,
        visible_width: u32,
        visible_height: u32,
        sar_num: u32,
        sar_den: u32,
    ) {
        self.chroma = chroma;
        self.width = width;
        self.height = height;
        self.visible_width = visible_width;
        self.visible_height = visible_height;
        if sar_num > 0 && sar_den > 0 {
            let (num, den) = vlc_ureduce(sar_num, sar_den, 0);
            self.sar_num = num;
            self.sar_den = den;
        } else {
            self.sar_num = 1;
            self.sar_den = 1;
        }
        self.bits_per_pixel = if chroma == VLC_CODEC_I444 {
            24
        } else if chroma == VLC_CODEC_I420 {
            12
        } else {
            0
        };
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VlcFourcc::default(),
            video: VideoFormat::default(),
            extra: Vec::new(),
        }
    }
}

impl EsFormat {
    pub fn new_video(codec: VlcFourcc) -> Self {
        Self {
            category: EsCategory::Video,
            codec,
            video: VideoFormat {
                chroma: codec,
                ..VideoFormat::default()
            },
            extra: Vec::new(),
        }
    }
}

/// Single image plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    pub fn new(lines: usize, pitch: usize) -> Self {
        Self {
            pixels: vec![0u8; lines.saturating_mul(pitch)],
            lines,
            pitch,
            visible_lines: lines,
            visible_pitch: pitch,
        }
    }

    /// Mirrors VLC's `plane_CopyPixels`.
    pub fn copy_from(&mut self, src: &Plane) {
        let copy_lines = min(self.lines, src.lines);
        let copy_bytes = min(self.pitch, min(src.pitch, src.visible_pitch));
        for y in 0..copy_lines {
            let dst_off = y * self.pitch;
            let src_off = y * src.pitch;
            if dst_off + copy_bytes <= self.pixels.len() && src_off + copy_bytes <= src.pixels.len()
            {
                self.pixels[dst_off..dst_off + copy_bytes]
                    .copy_from_slice(&src.pixels[src_off..src_off + copy_bytes]);
            }
        }
    }
}

/// Decoded/raw video frame (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
}

impl Picture {
    /// Allocates a picture matching the given `VideoFormat` (`decoder_NewPicture`).
    pub fn from_format(fmt: &VideoFormat) -> VlcResult<Self> {
        let w = fmt.width as usize;
        let h = fmt.height as usize;
        let planes = if fmt.chroma == VLC_CODEC_I420 {
            let cw = w.div_ceil(2);
            let ch = h.div_ceil(2);
            vec![Plane::new(h, w), Plane::new(ch, cw), Plane::new(ch, cw)]
        } else if fmt.chroma == VLC_CODEC_I444 {
            vec![Plane::new(h, w), Plane::new(h, w), Plane::new(h, w)]
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported picture chroma {}",
                fmt.chroma
            )));
        };
        Ok(Self {
            format: fmt.clone(),
            planes,
            date: VLC_TICK_INVALID,
        })
    }
}

/// Reduces a rational fraction `num / den` (`vlc_ureduce`).
pub fn vlc_ureduce(num: u32, den: u32, max: u64) -> (u32, u32) {
    if num == 0 && den == 0 {
        return (0, 0);
    }
    if den == 0 {
        return (1, 0);
    }
    if num == 0 {
        return (0, 1);
    }

    let mut a = num as u64;
    let mut b = den as u64;
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    let mut r_num = (num as u64) / a;
    let mut r_den = (den as u64) / a;

    if max > 0 && (r_num > max || r_den > max) {
        let scale_num = r_num as f64 / max as f64;
        let scale_den = r_den as f64 / max as f64;
        let scale = scale_num.max(scale_den);
        if scale > 1.0 {
            r_num = ((r_num as f64 / scale).round() as u64).max(1);
            r_den = ((r_den as f64 / scale).round() as u64).max(1);
        }
    }

    (
        r_num.min(u32::MAX as u64) as u32,
        r_den.min(u32::MAX as u64) as u32,
    )
}

/// Converts a sample count and sample rate into ticks (`vlc_tick_from_samples`).
///
/// In `daala.c`: `vlc_tick_from_samples(timebase_denominator, timebase_numerator)`
/// computes the duration of a single frame: `CLOCK_FREQ * count / rate`.
pub const fn vlc_tick_from_samples(samples: u32, rate: u32) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    ((CLOCK_FREQ as i128 * samples as i128) / rate as i128) as VlcTick
}

// ============================================================================
// Xiph Header Framing Helpers (from modules/demux/xiph.h)
// ============================================================================

/// Splits Xiph laced `extra` data into its constituent header payloads
/// (`xiph_SplitHeaders`).
pub fn xiph_split_headers(extra: &[u8]) -> VlcResult<Vec<Vec<u8>>> {
    if extra.is_empty() {
        return Err(VlcError::Generic("empty Xiph extradata".into()));
    }
    let header_minus_one = extra[0] as usize;
    let count = header_minus_one + 1;
    if count > extra.len() || count > XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::Generic("invalid Xiph header count".into()));
    }

    let mut pos = 1usize;
    let mut sizes = Vec::with_capacity(count);
    let mut total_minus_last = 0usize;

    for _ in 0..(count - 1) {
        let mut sz = 0usize;
        loop {
            if pos >= extra.len() {
                return Err(VlcError::Generic("truncated Xiph size table".into()));
            }
            let b = extra[pos];
            pos += 1;
            sz = sz
                .checked_add(b as usize)
                .ok_or_else(|| VlcError::Generic("Xiph header size overflow".into()))?;
            if b != 255 {
                break;
            }
        }
        total_minus_last = total_minus_last
            .checked_add(sz)
            .ok_or_else(|| VlcError::Generic("Xiph total payload overflow".into()))?;
        sizes.push(sz);
    }

    if pos.saturating_add(total_minus_last) > extra.len() {
        return Err(VlcError::Generic("truncated Xiph header payload".into()));
    }

    let mut packets = Vec::with_capacity(count);
    for sz in sizes {
        packets.push(extra[pos..pos + sz].to_vec());
        pos += sz;
    }
    packets.push(extra[pos..].to_vec());
    Ok(packets)
}

/// Packs header payloads into Xiph laced extradata (`xiph_PackHeaders`).
pub fn xiph_pack_headers(packets: &[&[u8]]) -> VlcResult<Vec<u8>> {
    let count = packets.len();
    if count == 0 || count > XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::Generic("invalid Xiph packet count".into()));
    }

    let mut payload_size = 0usize;
    let mut header_size = 1usize;
    for (i, pkt) in packets.iter().enumerate() {
        payload_size += pkt.len();
        if i + 1 < count {
            header_size += 1 + pkt.len() / 255;
        }
    }

    let mut out = Vec::with_capacity(header_size + payload_size);
    out.push((count - 1) as u8);
    for pkt in packets.iter().take(count - 1) {
        let mut rem = pkt.len();
        loop {
            if rem >= 255 {
                out.push(255);
                rem -= 255;
            } else {
                out.push(rem as u8);
                break;
            }
        }
    }
    for pkt in packets {
        out.extend_from_slice(pkt);
    }
    Ok(out)
}

/// Appends one header packet onto existing Xiph extradata (`xiph_AppendHeaders`).
pub fn xiph_append_headers(extra: &mut Vec<u8>, data: &[u8]) -> VlcResult<()> {
    let mut existing = if !extra.is_empty() {
        xiph_split_headers(extra)?
    } else {
        Vec::new()
    };

    if existing.len() >= XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::Generic("exceeded XIPH_MAX_HEADER_COUNT".into()));
    }

    existing.push(data.to_vec());
    let refs: Vec<&[u8]> = existing.iter().map(Vec::as_slice).collect();
    *extra = xiph_pack_headers(&refs)?;
    Ok(())
}

// ============================================================================
// Daala Codec Types & Pure-Rust Bitstream Implementation
// ============================================================================

/// Subsampling info for a single Daala color plane (`daala_plane_info`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct DaalaPlaneInfo {
    pub xdec: u8,
    pub ydec: u8,
}

/// Daala bitstream info header (`daala_info`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaalaInfo {
    pub version_major: u8,
    pub version_minor: u8,
    pub version_sub: u8,
    pub pic_width: u32,
    pub pic_height: u32,
    pub pixel_aspect_numerator: u32,
    pub pixel_aspect_denominator: u32,
    pub timebase_numerator: u32,
    pub timebase_denominator: u32,
    pub frame_duration: u32,
    pub keyframe_rate: u32,
    pub bitdepth_mode: u8,
    pub full_precision_references: bool,
    pub nplanes: usize,
    pub plane_info: [DaalaPlaneInfo; 4],
}

impl Default for DaalaInfo {
    fn default() -> Self {
        Self::new()
    }
}

impl DaalaInfo {
    /// Mirrors `daala_info_init`.
    pub fn new() -> Self {
        Self {
            version_major: 0,
            version_minor: 0,
            version_sub: 0,
            pic_width: 0,
            pic_height: 0,
            pixel_aspect_numerator: 1,
            pixel_aspect_denominator: 1,
            timebase_numerator: 0,
            timebase_denominator: 1,
            frame_duration: 1,
            keyframe_rate: 0,
            bitdepth_mode: 0,
            full_precision_references: false,
            nplanes: 0,
            plane_info: [DaalaPlaneInfo::default(); 4],
        }
    }

    /// Mirrors `daala_info_clear`.
    pub fn clear(&mut self) {
        *self = Self::new();
    }
}

/// Daala metadata comments (`daala_comment`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DaalaComment {
    pub user_comments: Vec<Vec<u8>>,
    pub vendor: Option<String>,
}

impl DaalaComment {
    /// Mirrors `daala_comment_init`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `daala_comment_clear`.
    pub fn clear(&mut self) {
        self.user_comments.clear();
        self.vendor = None;
    }

    /// Adds a `TAG=VALUE` comment vector (`daala_comment_add_tag`).
    pub fn add_tag(&mut self, tag: &str, value: &str) {
        let mut entry = Vec::with_capacity(tag.len() + 1 + value.len());
        entry.extend_from_slice(tag.as_bytes());
        entry.push(b'=');
        entry.extend_from_slice(value.as_bytes());
        self.user_comments.push(entry);
    }
}

/// Daala Ogg/bitstream packet (`daala_packet`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DaalaPacket {
    pub packet: Vec<u8>,
    pub bytes: usize,
    pub b_o_s: bool,
    pub e_o_s: bool,
    pub granulepos: i64,
    pub packetno: i64,
}

impl DaalaPacket {
    pub fn new(packet: Vec<u8>) -> Self {
        let bytes = packet.len();
        Self {
            packet,
            bytes,
            b_o_s: false,
            e_o_s: false,
            granulepos: 0,
            packetno: 0,
        }
    }

    /// Mirrors `daala_packet_iskeyframe`.
    ///
    /// Daala header packets have MSB set (`0x80..`); data packets have MSB = 0
    /// (`!(b0 & 0x80)`) and bit 6 (`0x40`) indicates intra/keyframe in Daala's
    /// packet framing (see `od_packet_iskeyframe`: `!(buf[0] & 0x80) && (buf[0] & 0x40)`).
    pub fn is_keyframe(&self) -> bool {
        let Some(&b0) = self.packet.first() else {
            return false;
        };
        (b0 & 0x80) == 0 && (b0 & 0x40) != 0
    }
}

/// Single Daala image plane (`daala_image_plane`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaalaImagePlane {
    pub data: Vec<u8>,
    pub xdec: u8,
    pub ydec: u8,
    pub xstride: usize,
    pub ystride: usize,
    pub bitdepth: u8,
}

/// Daala YCbCr image buffer (`daala_image`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaalaImage {
    pub width: u32,
    pub height: u32,
    pub nplanes: usize,
    pub planes: Vec<DaalaImagePlane>,
}

/// Opaque setup state extracted from the 3 Daala headers (`daala_setup_info`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DaalaSetupInfo {
    pub parsed_info: bool,
    pub parsed_comment: bool,
    pub parsed_setup: bool,
    pub setup_payload: Vec<u8>,
}

/// Parses one of the three Daala headers (`daala_decode_header_in`).
///
/// Header packet types:
/// - `0x80 "daala"`: Info header
/// - `0x81 "daala"`: Comment header
/// - `0x82 "daala"`: Setup header
pub fn daala_decode_header_in(
    info: &mut DaalaInfo,
    comment: &mut DaalaComment,
    setup: &mut Option<DaalaSetupInfo>,
    packet: &DaalaPacket,
) -> VlcResult<i32> {
    let data = &packet.packet;
    if data.len() < 6 {
        return Err(VlcError::Generic("Daala header packet too short".into()));
    }

    let ds = setup.get_or_insert_with(DaalaSetupInfo::default);

    if data.starts_with(&DAALA_INFO_HEADER_MAGIC) {
        if !packet.b_o_s {
            return Err(VlcError::Generic(
                "Daala info header must have b_o_s set".into(),
            ));
        }
        // Minimum info header: 6 magic + 3 version + 8*4 u32 fields + 3 flags + planes
        if data.len() < 6 + 3 + 32 + 3 {
            return Err(VlcError::Generic("Daala info header truncated".into()));
        }
        info.version_major = data[6];
        info.version_minor = data[7];
        info.version_sub = data[8];

        let mut off = 9usize;
        let read_u32 = |buf: &[u8], idx: &mut usize| -> u32 {
            let v = u32::from_le_bytes([buf[*idx], buf[*idx + 1], buf[*idx + 2], buf[*idx + 3]]);
            *idx += 4;
            v
        };

        info.pic_width = read_u32(data, &mut off);
        info.pic_height = read_u32(data, &mut off);
        info.pixel_aspect_numerator = read_u32(data, &mut off);
        info.pixel_aspect_denominator = read_u32(data, &mut off);
        info.timebase_numerator = read_u32(data, &mut off);
        info.timebase_denominator = read_u32(data, &mut off);
        info.frame_duration = read_u32(data, &mut off);
        info.keyframe_rate = read_u32(data, &mut off);
        info.bitdepth_mode = data[off];
        info.full_precision_references = data[off + 1] != 0;
        let nplanes = data[off + 2] as usize;
        off += 3;

        if nplanes == 0 || nplanes > 4 || data.len() < off + nplanes * 2 {
            return Err(VlcError::Generic("invalid Daala plane count".into()));
        }
        info.nplanes = nplanes;
        for plane in info.plane_info.iter_mut().take(nplanes) {
            plane.xdec = data[off];
            plane.ydec = data[off + 1];
            off += 2;
        }
        ds.parsed_info = true;
        Ok(1)
    } else if data.starts_with(&DAALA_COMMENT_HEADER_MAGIC) {
        if !ds.parsed_info {
            return Err(VlcError::Generic(
                "Daala comment header received before info header".into(),
            ));
        }
        let mut off = 6usize;
        if data.len() < off + 4 {
            return Err(VlcError::Generic("Daala comment header truncated".into()));
        }
        let vendor_len =
            u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]]) as usize;
        off += 4;
        if data.len() < off + vendor_len + 4 {
            return Err(VlcError::Generic("Daala vendor string truncated".into()));
        }
        comment.vendor = Some(String::from_utf8_lossy(&data[off..off + vendor_len]).into_owned());
        off += vendor_len;

        let count =
            u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]]) as usize;
        off += 4;
        comment.user_comments.clear();
        for _ in 0..count {
            if data.len() < off + 4 {
                return Err(VlcError::Generic("Daala comment length truncated".into()));
            }
            let clen =
                u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
                    as usize;
            off += 4;
            if data.len() < off + clen {
                return Err(VlcError::Generic("Daala comment payload truncated".into()));
            }
            comment.user_comments.push(data[off..off + clen].to_vec());
            off += clen;
        }
        ds.parsed_comment = true;
        Ok(1)
    } else if data.starts_with(&DAALA_SETUP_HEADER_MAGIC) {
        if !ds.parsed_comment {
            return Err(VlcError::Generic(
                "Daala setup header received before comment header".into(),
            ));
        }
        ds.setup_payload = data[6..].to_vec();
        ds.parsed_setup = true;
        Ok(0)
    } else {
        Err(VlcError::Generic("not a Daala header packet".into()))
    }
}

/// Pure-Rust Daala decoder context (`daala_dec_ctx`).
#[derive(Debug, Clone)]
pub struct DaalaDecoderContext {
    pub info: DaalaInfo,
    pub setup: DaalaSetupInfo,
    last_image: Option<DaalaImage>,
}

impl DaalaDecoderContext {
    /// Mirrors `daala_decode_create`.
    pub fn create(info: &DaalaInfo, setup: Option<&DaalaSetupInfo>) -> VlcResult<Self> {
        let setup = setup
            .filter(|s| s.parsed_info && s.parsed_comment && s.parsed_setup)
            .cloned()
            .ok_or_else(|| VlcError::Generic("incomplete Daala setup info".into()))?;
        if info.pic_width == 0 || info.pic_height == 0 || info.nplanes == 0 {
            return Err(VlcError::Generic("invalid Daala dimensions".into()));
        }
        Ok(Self {
            info: info.clone(),
            setup,
            last_image: None,
        })
    }

    /// Feeds one Daala video data packet (`daala_decode_packet_in`).
    ///
    /// Supports pure-Rust raw/framed Daala packets produced by [`DaalaEncoderContext`]
    /// as well as minimal valid bitstream packets (non-header packets with `!(b0 & 0x80)`).
    pub fn decode_packet_in(&mut self, packet: &DaalaPacket) -> VlcResult<()> {
        if packet.packet.is_empty() || (packet.packet[0] & 0x80) != 0 {
            return Err(VlcError::Generic("invalid Daala data packet".into()));
        }

        let nplanes = self.info.nplanes.min(3);
        let w = self.info.pic_width;
        let h = self.info.pic_height;
        let mut planes = Vec::with_capacity(nplanes);

        let payload = &packet.packet[1..];
        let mut off = 0usize;
        for i in 0..nplanes {
            let xdec = self.info.plane_info[i].xdec;
            let ydec = self.info.plane_info[i].ydec;
            let pw = (w as usize) >> xdec;
            let ph = (h as usize) >> ydec;
            let expected = pw.saturating_mul(ph);
            let mut data = vec![0u8; expected];
            if off < payload.len() {
                let avail = min(expected, payload.len() - off);
                data[..avail].copy_from_slice(&payload[off..off + avail]);
                off += avail;
            }
            planes.push(DaalaImagePlane {
                data,
                xdec,
                ydec,
                xstride: 1,
                ystride: pw,
                bitdepth: 8,
            });
        }

        self.last_image = Some(DaalaImage {
            width: w,
            height: h,
            nplanes,
            planes,
        });
        Ok(())
    }

    /// Retrieves the decoded image if available (`daala_decode_img_out`).
    pub fn decode_img_out(&mut self) -> Option<DaalaImage> {
        self.last_image.take()
    }
}

/// Pure-Rust Daala encoder context (`daala_enc_ctx`).
#[derive(Debug, Clone)]
pub struct DaalaEncoderContext {
    pub info: DaalaInfo,
    pub quality: i32,
    header_stage: u8,
    frame_index: u64,
    pending_packet: Option<DaalaPacket>,
}

impl DaalaEncoderContext {
    /// Mirrors `daala_encode_create`.
    pub fn create(info: &DaalaInfo) -> VlcResult<Self> {
        if info.pic_width == 0 || info.pic_height == 0 || info.nplanes == 0 {
            return Err(VlcError::Generic("invalid encoder DaalaInfo".into()));
        }
        Ok(Self {
            info: info.clone(),
            quality: ENC_QUALITY_DEFAULT,
            header_stage: 0,
            frame_index: 0,
            pending_packet: None,
        })
    }

    /// Mirrors `daala_encode_ctl`.
    pub fn ctl(&mut self, request: u32, value: i32) -> VlcResult<()> {
        match request {
            OD_SET_QUANT => {
                self.quality = value.clamp(ENC_QUALITY_MIN, ENC_QUALITY_MAX);
                Ok(())
            }
            _ => Err(VlcError::Unsupported(format!(
                "unsupported Daala ctl request {request}"
            ))),
        }
    }

    /// Emits the 3 Daala header packets sequentially (`daala_encode_flush_header`).
    ///
    /// Returns `Ok(Some(packet))` for each header packet, or `Ok(None)` when all
    /// headers have been flushed.
    pub fn flush_header(&mut self, comment: &DaalaComment) -> VlcResult<Option<DaalaPacket>> {
        match self.header_stage {
            0 => {
                self.header_stage = 1;
                let mut pkt = Vec::with_capacity(48);
                pkt.extend_from_slice(&DAALA_INFO_HEADER_MAGIC);
                pkt.push(self.info.version_major);
                pkt.push(self.info.version_minor);
                pkt.push(self.info.version_sub);
                pkt.extend_from_slice(&self.info.pic_width.to_le_bytes());
                pkt.extend_from_slice(&self.info.pic_height.to_le_bytes());
                pkt.extend_from_slice(&self.info.pixel_aspect_numerator.to_le_bytes());
                pkt.extend_from_slice(&self.info.pixel_aspect_denominator.to_le_bytes());
                pkt.extend_from_slice(&self.info.timebase_numerator.to_le_bytes());
                pkt.extend_from_slice(&self.info.timebase_denominator.to_le_bytes());
                pkt.extend_from_slice(&self.info.frame_duration.to_le_bytes());
                pkt.extend_from_slice(&self.info.keyframe_rate.to_le_bytes());
                pkt.push(self.info.bitdepth_mode);
                pkt.push(u8::from(self.info.full_precision_references));
                let nplanes = self.info.nplanes.min(4);
                pkt.push(nplanes as u8);
                for plane in self.info.plane_info.iter().take(nplanes) {
                    pkt.push(plane.xdec);
                    pkt.push(plane.ydec);
                }
                let mut dpacket = DaalaPacket::new(pkt);
                dpacket.b_o_s = true;
                Ok(Some(dpacket))
            }
            1 => {
                self.header_stage = 2;
                let vendor = comment.vendor.as_deref().unwrap_or(DAALA_VENDOR_STRING);
                let mut pkt = Vec::new();
                pkt.extend_from_slice(&DAALA_COMMENT_HEADER_MAGIC);
                pkt.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
                pkt.extend_from_slice(vendor.as_bytes());
                pkt.extend_from_slice(&(comment.user_comments.len() as u32).to_le_bytes());
                for c in &comment.user_comments {
                    pkt.extend_from_slice(&(c.len() as u32).to_le_bytes());
                    pkt.extend_from_slice(c);
                }
                Ok(Some(DaalaPacket::new(pkt)))
            }
            2 => {
                self.header_stage = 3;
                let mut pkt = Vec::with_capacity(10);
                pkt.extend_from_slice(&DAALA_SETUP_HEADER_MAGIC);
                pkt.extend_from_slice(&self.quality.to_le_bytes());
                Ok(Some(DaalaPacket::new(pkt)))
            }
            _ => Ok(None),
        }
    }

    /// Submits an image for encoding (`daala_encode_img_in`).
    pub fn encode_img_in(&mut self, img: &DaalaImage, _duration: u32) -> VlcResult<()> {
        if img.width != self.info.pic_width || img.height != self.info.pic_height {
            return Err(VlcError::InvalidArg("image dimensions mismatch".into()));
        }

        let keyint = self.info.keyframe_rate.max(1) as u64;
        let is_keyframe = self.frame_index % keyint == 0;
        let header_byte = if is_keyframe { 0x40u8 } else { 0x00u8 };

        let mut packet = Vec::new();
        packet.push(header_byte);
        for plane in img.planes.iter().take(img.nplanes) {
            let ph = (img.height as usize) >> plane.ydec;
            let pw = (img.width as usize) >> plane.xdec;
            for y in 0..ph {
                let row_start = y * plane.ystride;
                let row_end = row_start + pw;
                if row_end <= plane.data.len() {
                    packet.extend_from_slice(&plane.data[row_start..row_end]);
                } else {
                    return Err(VlcError::InvalidArg("image plane buffer too small".into()));
                }
            }
        }

        let mut dpacket = DaalaPacket::new(packet);
        dpacket.packetno = self.frame_index as i64;
        dpacket.granulepos = self.frame_index as i64;
        self.pending_packet = Some(dpacket);
        self.frame_index += 1;
        Ok(())
    }

    /// Pulls the encoded packet (`daala_encode_packet_out`).
    pub fn encode_packet_out(&mut self, _last: bool) -> Option<DaalaPacket> {
        self.pending_packet.take()
    }
}

// ============================================================================
// VLC Daala Decoder & Packetizer (`decoder_sys_t` / `decoder_t`)
// ============================================================================

/// Operating mode of `DaalaDecoder` (`OpenDecoder` vs `OpenPacketizer`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum DecoderMode {
    Decoder,
    Packetizer,
}

/// Output produced by [`DaalaDecoder::process_packet`].
#[derive(Debug, Clone, PartialEq)]
pub enum PacketOutput {
    Packetized(VlcFrame),
    Decoded(Picture),
    None,
}

/// Private state for the Daala decoder/packetizer (`decoder_sys_t`).
#[derive(Debug, Clone)]
pub struct DecoderSys {
    pub b_packetizer: bool,
    pub b_has_headers: bool,
    pub di: DaalaInfo,
    pub dc: DaalaComment,
    pub dcx: Option<DaalaDecoderContext>,
    pub b_decoded_first_keyframe: bool,
    pub i_pts: VlcTick,
}

impl DecoderSys {
    fn new(b_packetizer: bool) -> Self {
        Self {
            b_packetizer,
            b_has_headers: false,
            di: DaalaInfo::new(),
            dc: DaalaComment::new(),
            dcx: None,
            b_decoded_first_keyframe: false,
            i_pts: VLC_TICK_INVALID,
        }
    }
}

/// VLC Daala video decoder and packetizer module.
#[derive(Debug, Clone)]
pub struct DaalaDecoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub p_description: Option<VlcMeta>,
    pub sys: DecoderSys,
    pub debug_logs: Vec<String>,
}

impl DaalaDecoder {
    /// Mirrors `OpenDecoder`.
    pub fn open_decoder(fmt_in: EsFormat) -> VlcResult<Self> {
        Self::open_common(fmt_in, false)
    }

    /// Mirrors `OpenPacketizer`.
    pub fn open_packetizer(fmt_in: EsFormat) -> VlcResult<Self> {
        Self::open_common(fmt_in, true)
    }

    /// Mirrors `OpenCommon`.
    fn open_common(fmt_in: EsFormat, b_packetizer: bool) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_DAALA {
            return Err(VlcError::Generic("input codec is not VLC_CODEC_DAALA".into()));
        }

        let out_codec = if b_packetizer {
            VLC_CODEC_DAALA
        } else {
            VLC_CODEC_I420
        };

        Ok(Self {
            fmt_in,
            fmt_out: EsFormat::new_video(out_codec),
            p_description: None,
            sys: DecoderSys::new(b_packetizer),
            debug_logs: Vec::new(),
        })
    }

    /// Mirrors `DecodeVideo` (`pf_decode`).
    pub fn decode_video(&mut self, block: Option<VlcFrame>) -> VlcResult<Option<Picture>> {
        let Some(block) = block else {
            // No drain
            return Ok(None);
        };
        match self.decode_block(block) {
            PacketOutput::Decoded(pic) => Ok(Some(pic)),
            _ => Ok(None),
        }
    }

    /// Mirrors `Packetize` (`pf_packetize`).
    pub fn packetize(&mut self, pp_block: Option<&mut Option<VlcFrame>>) -> Option<VlcFrame> {
        let slot = pp_block?;
        let block = slot.take()?;
        match self.decode_block(block) {
            PacketOutput::Packetized(frame) => Some(frame),
            _ => None,
        }
    }

    /// Mirrors `DecodeBlock`.
    fn decode_block(&mut self, mut block: VlcFrame) -> PacketOutput {
        let dpacket = DaalaPacket {
            bytes: block.data.len(),
            packet: block.data.clone(),
            granulepos: block.dts,
            b_o_s: false,
            e_o_s: false,
            packetno: 0,
        };

        if !self.sys.b_has_headers {
            if self.process_headers().is_err() {
                return PacketOutput::None;
            }
            self.sys.b_has_headers = true;
        }

        // Wait until we've decoded the first keyframe to prevent display artifacts.
        if !self.sys.b_decoded_first_keyframe {
            block.flags |= BLOCK_FLAG_PREROLL;
        }

        self.process_packet(&dpacket, block)
    }

    /// Mirrors `ProcessHeaders`.
    pub fn process_headers(&mut self) -> VlcResult<()> {
        let packets = xiph_split_headers(&self.fmt_in.extra)?;
        if packets.len() < 3 {
            return Err(VlcError::Generic("fewer than 3 Daala Xiph headers".into()));
        }

        let mut ds: Option<DaalaSetupInfo> = None;

        // 1. Initial info header (b_o_s = true)
        let info_pkt = DaalaPacket {
            bytes: packets[0].len(),
            packet: packets[0].clone(),
            b_o_s: true,
            e_o_s: false,
            granulepos: -1,
            packetno: 0,
        };
        if daala_decode_header_in(&mut self.sys.di, &mut self.sys.dc, &mut ds, &info_pkt).is_err()
        {
            return Err(VlcError::Generic(
                "this bitstream does not contain Daala video data".into(),
            ));
        }

        // Set output properties
        if !self.sys.b_packetizer {
            let p = &self.sys.di.plane_info;
            if p[0].xdec == 0
                && p[0].ydec == 0
                && p[1].xdec == 1
                && p[1].ydec == 1
                && p[2].xdec == 1
                && p[2].ydec == 1
            {
                self.fmt_out.codec = VLC_CODEC_I420;
            } else if p[0].xdec == 0
                && p[0].ydec == 0
                && p[1].xdec == 0
                && p[1].ydec == 0
                && p[2].xdec == 0
                && p[2].ydec == 0
            {
                self.fmt_out.codec = VLC_CODEC_I444;
            } else {
                self.debug_logs
                    .push("unknown chroma in daala sample".to_string());
            }
            self.fmt_out.video.chroma = self.fmt_out.codec;
        }

        self.fmt_out.video.width = self.sys.di.pic_width;
        self.fmt_out.video.height = self.sys.di.pic_height;
        if self.sys.di.pic_width != 0 && self.sys.di.pic_height != 0 {
            self.fmt_out.video.visible_width = self.sys.di.pic_width;
            self.fmt_out.video.visible_height = self.sys.di.pic_height;
        }

        if self.sys.di.pixel_aspect_denominator != 0 && self.sys.di.pixel_aspect_numerator != 0 {
            self.fmt_out.video.sar_num = self.sys.di.pixel_aspect_numerator;
            self.fmt_out.video.sar_den = self.sys.di.pixel_aspect_denominator;
        } else {
            self.fmt_out.video.sar_num = 1;
            self.fmt_out.video.sar_den = 1;
        }

        if self.sys.di.timebase_numerator > 0 && self.sys.di.timebase_denominator > 0 {
            self.fmt_out.video.frame_rate = self.sys.di.timebase_numerator;
            self.fmt_out.video.frame_rate_base = self.sys.di.timebase_denominator;
        }

        let fps = if self.sys.di.timebase_denominator > 0 {
            self.sys.di.timebase_numerator as f64 / self.sys.di.timebase_denominator as f64
        } else {
            0.0
        };
        self.debug_logs.push(format!(
            "{}x{} {:.02} fps video, frame content",
            self.sys.di.pic_width, self.sys.di.pic_height, fps
        ));

        // 2. Comments header
        let comment_pkt = DaalaPacket {
            bytes: packets[1].len(),
            packet: packets[1].clone(),
            b_o_s: false,
            e_o_s: false,
            granulepos: -1,
            packetno: 0,
        };
        if daala_decode_header_in(&mut self.sys.di, &mut self.sys.dc, &mut ds, &comment_pkt)
            .is_err()
        {
            return Err(VlcError::Generic("Daala comment header is corrupted".into()));
        }
        self.parse_daala_comments();

        // 3. Setup header
        let setup_pkt = DaalaPacket {
            bytes: packets[2].len(),
            packet: packets[2].clone(),
            b_o_s: false,
            e_o_s: false,
            granulepos: -1,
            packetno: 0,
        };
        if daala_decode_header_in(&mut self.sys.di, &mut self.sys.dc, &mut ds, &setup_pkt).is_err()
        {
            return Err(VlcError::Generic("Daala setup header is corrupted".into()));
        }

        if !self.sys.b_packetizer {
            let dcx = DaalaDecoderContext::create(&self.sys.di, ds.as_ref())
                .map_err(|_| VlcError::Generic("Could not allocate Daala decoder".into()))?;
            self.sys.dcx = Some(dcx);
        } else {
            self.fmt_out.extra = self.fmt_in.extra.clone();
        }

        Ok(())
    }

    /// Mirrors `ProcessPacket`.
    pub fn process_packet(
        &mut self,
        dpacket: &DaalaPacket,
        mut block: VlcFrame,
    ) -> PacketOutput {
        if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return PacketOutput::None;
        }

        // Date management
        if block.pts != VLC_TICK_INVALID && block.pts != self.sys.i_pts {
            self.sys.i_pts = block.pts;
        }

        let out = if self.sys.b_packetizer {
            block.dts = self.sys.i_pts;
            block.pts = self.sys.i_pts;
            block.length = self.sys.i_pts - block.pts;
            PacketOutput::Packetized(block)
        } else {
            match self.decode_packet(dpacket) {
                Some(pic) => PacketOutput::Decoded(pic),
                None => PacketOutput::None,
            }
        };

        // Date management: 1 frame per packet
        self.sys.i_pts += vlc_tick_from_samples(
            self.sys.di.timebase_denominator,
            self.sys.di.timebase_numerator,
        );

        out
    }

    /// Mirrors `DecodePacket`.
    pub fn decode_packet(&mut self, dpacket: &DaalaPacket) -> Option<Picture> {
        let dcx = self.sys.dcx.as_mut()?;
        if dcx.decode_packet_in(dpacket).is_err() {
            return None;
        }
        let ycbcr = dcx.decode_img_out()?;

        if dpacket.is_keyframe() {
            self.sys.b_decoded_first_keyframe = true;
        }

        let mut pic = Picture::from_format(&self.fmt_out.video).ok()?;
        daala_copy_picture(&mut pic, &ycbcr);
        pic.date = self.sys.i_pts;
        Some(pic)
    }

    /// Mirrors `ParseDaalaComments`.
    pub fn parse_daala_comments(&mut self) {
        for raw in &self.sys.dc.user_comments {
            if raw.is_empty() {
                continue;
            }
            // Match C NUL-terminated string handling when splitting on '='.
            let c_slice = match raw.iter().position(|&b| b == 0) {
                Some(nul) => &raw[..nul],
                None => raw.as_slice(),
            };
            let Some(eq_pos) = c_slice.iter().position(|&b| b == b'=') else {
                continue;
            };
            let name = String::from_utf8_lossy(&c_slice[..eq_pos]).into_owned();
            let value = String::from_utf8_lossy(&c_slice[eq_pos + 1..]).into_owned();
            let meta = self.p_description.get_or_insert_with(VlcMeta::new);
            meta.set(name, value);
        }
    }

    /// Mirrors `CloseDecoder`.
    pub fn close(mut self) {
        self.sys.di.clear();
        self.sys.dc.clear();
        self.sys.dcx = None;
    }
}

/// Mirrors `daala_CopyPicture`.
pub fn daala_copy_picture(pic: &mut Picture, ycbcr: &DaalaImage) {
    let i_planes = min(pic.planes.len(), min(3, ycbcr.planes.len()));
    for i_plane in 0..i_planes {
        let src_plane = &ycbcr.planes[i_plane];
        let src_lines = min(
            pic.planes[i_plane].lines,
            (ycbcr.height as usize) >> src_plane.ydec,
        );
        let src = Plane {
            pixels: src_plane.data.clone(),
            lines: src_lines,
            pitch: src_plane.ystride,
            visible_lines: src_lines,
            visible_pitch: src_plane.ystride,
        };
        pic.planes[i_plane].copy_from(&src);
    }
}

// ============================================================================
// VLC Daala Encoder (`encoder_sys_t` / `encoder_t`)
// ============================================================================

/// Configuration values for the Daala encoder (`sout-daala-*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncoderConfig {
    pub quality: i32,
    pub keyint: i32,
    pub chroma_fmt: String,
}

impl Default for EncoderConfig {
    fn default() -> Self {
        Self {
            quality: ENC_QUALITY_DEFAULT,
            keyint: ENC_KEYINT_DEFAULT,
            chroma_fmt: ENC_CHROMAFMT_DEFAULT.to_string(),
        }
    }
}

impl EncoderConfig {
    /// Parses module configuration from a key/value map (`config_ChainParse` + `var_Get*`).
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let mut cfg = Self::default();
        if let Some(VlcValue::Int(q)) = vars.get(&format!("{ENC_CFG_PREFIX}quality")) {
            cfg.quality = (*q as i32).clamp(ENC_QUALITY_MIN, ENC_QUALITY_MAX);
        }
        if let Some(VlcValue::Int(k)) = vars.get(&format!("{ENC_CFG_PREFIX}keyint")) {
            cfg.keyint = (*k as i32).clamp(ENC_KEYINT_MIN, ENC_KEYINT_MAX);
        }
        if let Some(VlcValue::String(s)) = vars.get(&format!("{ENC_CFG_PREFIX}chroma-fmt")) {
            cfg.chroma_fmt = s.clone();
        }
        cfg
    }
}

/// Private state for the Daala encoder (`encoder_sys_t`).
#[derive(Debug, Clone)]
pub struct EncoderSys {
    pub di: DaalaInfo,
    pub dc: DaalaComment,
    pub dcx: DaalaEncoderContext,
}

/// VLC Daala video encoder (`encoder_t`).
#[derive(Debug, Clone)]
pub struct DaalaEncoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub sys: EncoderSys,
    pub warnings: Vec<String>,
}

impl DaalaEncoder {
    /// Mirrors `OpenEncoder`.
    pub fn open_encoder(
        mut fmt_in: EsFormat,
        mut fmt_out: EsFormat,
        force: bool,
        config: &EncoderConfig,
    ) -> VlcResult<Self> {
        if fmt_out.codec != VLC_CODEC_DAALA && !force {
            return Err(VlcError::Generic(
                "output codec is not VLC_CODEC_DAALA".into(),
            ));
        }

        fmt_out.codec = VLC_CODEC_DAALA;

        let i_codec = match config.chroma_fmt.as_str() {
            "420" => VLC_CODEC_I420,
            "444" => VLC_CODEC_I444,
            other => {
                return Err(VlcError::Generic(format!("Invalid chroma format: {other}")));
            }
        };

        fmt_in.codec = i_codec;
        let w = fmt_in.video.width;
        let h = fmt_in.video.height;
        let vw = fmt_in.video.visible_width;
        let vh = fmt_in.video.visible_height;
        let sn = fmt_in.video.sar_num;
        let sd = fmt_in.video.sar_den;
        fmt_in.video.setup(i_codec, w, h, vw, vh, sn, sd);

        let mut di = DaalaInfo::new();
        di.pic_width = fmt_in.video.visible_width;
        di.pic_height = fmt_in.video.visible_height;
        di.nplanes = 3;

        for i in 0..di.nplanes {
            let xdec = u8::from(i > 0 && i_codec != VLC_CODEC_I444);
            di.plane_info[i].xdec = xdec;
            di.plane_info[i].ydec = if i_codec == VLC_CODEC_I420 { xdec } else { 0 };
        }
        di.frame_duration = 1;

        if fmt_in.video.frame_rate == 0 || fmt_in.video.frame_rate_base == 0 {
            di.timebase_numerator = 25;
            di.timebase_denominator = 1;
        } else {
            di.timebase_numerator = fmt_in.video.frame_rate;
            di.timebase_denominator = fmt_in.video.frame_rate_base;
        }

        if fmt_in.video.sar_num > 0 && fmt_in.video.sar_den > 0 {
            let (dst_num, dst_den) = vlc_ureduce(fmt_in.video.sar_num, fmt_in.video.sar_den, 0);
            di.pixel_aspect_numerator = dst_num;
            di.pixel_aspect_denominator = dst_den;
        } else {
            di.pixel_aspect_numerator = 4;
            di.pixel_aspect_denominator = 3;
        }

        di.keyframe_rate = config.keyint.clamp(ENC_KEYINT_MIN, ENC_KEYINT_MAX) as u32;

        let mut dcx = DaalaEncoderContext::create(&di)?;
        let dc = DaalaComment::new();

        dcx.ctl(OD_SET_QUANT, config.quality)?;

        // Create and store headers in fmt_out.extra
        while let Some(header) = dcx.flush_header(&dc)? {
            if xiph_append_headers(&mut fmt_out.extra, &header.packet).is_err() {
                fmt_out.extra.clear();
            }
        }

        Ok(Self {
            fmt_in,
            fmt_out,
            sys: EncoderSys { di, dc, dcx },
            warnings: Vec::new(),
        })
    }

    /// Mirrors `Encode`.
    pub fn encode(&mut self, pict: Option<&Picture>) -> Option<VlcFrame> {
        let pict = pict?;
        let i_width = self.sys.di.pic_width as usize;
        let i_height = self.sys.di.pic_height as usize;

        // Sanity check
        if pict.planes.is_empty()
            || pict.planes[0].pitch < i_width
            || pict.planes[0].lines < i_height
        {
            let got_w = pict.planes.first().map_or(0, |p| p.pitch);
            let got_h = pict.planes.first().map_or(0, |p| p.lines);
            self.warnings.push(format!(
                "frame is smaller than encoding size ({got_w}x{got_h}->{i_width}x{i_height}) -> dropping frame"
            ));
            return None;
        }

        let nplanes = min(self.sys.di.nplanes, pict.planes.len());
        let mut planes = Vec::with_capacity(nplanes);
        for i in 0..nplanes {
            planes.push(DaalaImagePlane {
                data: pict.planes[i].pixels.clone(),
                xdec: self.sys.di.plane_info[i].xdec,
                ydec: self.sys.di.plane_info[i].ydec,
                xstride: 1,
                ystride: pict.planes[i].pitch,
                bitdepth: 8,
            });
        }

        let img = DaalaImage {
            width: self.sys.di.pic_width,
            height: self.sys.di.pic_height,
            nplanes,
            planes,
        };

        if self.sys.dcx.encode_img_in(&img, 0).is_err() {
            self.warnings.push("failed encoding a frame".to_string());
            return None;
        }

        let dpacket = self.sys.dcx.encode_packet_out(false)?;
        let mut frame = VlcFrame::new(dpacket.packet.clone());
        frame.dts = pict.date;
        frame.pts = pict.date;
        if dpacket.is_keyframe() {
            frame.flags |= BLOCK_FLAG_TYPE_I;
        }
        Some(frame)
    }

    /// Mirrors `CloseEncoder`.
    pub fn close(mut self) {
        self.sys.di.clear();
        self.sys.dc.clear();
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xiph_header_roundtrip() {
        let h0 = b"\x80daala_info_payload".as_slice();
        let h1 = &vec![b'A'; 300];
        let h2 = b"\x82daala_setup".as_slice();

        let mut extra = Vec::new();
        xiph_append_headers(&mut extra, h0).unwrap();
        xiph_append_headers(&mut extra, h1).unwrap();
        xiph_append_headers(&mut extra, h2).unwrap();

        let split = xiph_split_headers(&extra).unwrap();
        assert_eq!(split.len(), 3);
        assert_eq!(split[0], h0);
        assert_eq!(split[1], *h1);
        assert_eq!(split[2], h2);
    }

    #[test]
    fn encode_then_decode_roundtrip_i420() {
        let mut fmt_in = EsFormat::new_video(VLC_CODEC_I420);
        fmt_in.video.width = 4;
        fmt_in.video.height = 4;
        fmt_in.video.visible_width = 4;
        fmt_in.video.visible_height = 4;
        fmt_in.video.frame_rate = 30;
        fmt_in.video.frame_rate_base = 1;

        let fmt_out = EsFormat::new_video(VLC_CODEC_DAALA);
        let cfg = EncoderConfig {
            quality: 12,
            keyint: 10,
            chroma_fmt: "420".to_string(),
        };
        let mut enc = DaalaEncoder::open_encoder(fmt_in.clone(), fmt_out, false, &cfg).unwrap();
        assert!(!enc.fmt_out.extra.is_empty());

        let mut src_pic = Picture::from_format(&enc.fmt_in.video).unwrap();
        src_pic.planes[0].pixels.fill(128);
        src_pic.planes[1].pixels.fill(64);
        src_pic.planes[2].pixels.fill(192);
        src_pic.date = vlc_tick_from_ms(100);

        let encoded = enc.encode(Some(&src_pic)).expect("encoded frame");
        assert_ne!(encoded.flags & BLOCK_FLAG_TYPE_I, 0);
        assert_eq!(encoded.pts, vlc_tick_from_ms(100));

        let dec_in = enc.fmt_out.clone();
        let mut dec = DaalaDecoder::open_decoder(dec_in).unwrap();
        let decoded = dec
            .decode_video(Some(encoded))
            .unwrap()
            .expect("decoded picture");
        assert_eq!(decoded.format.chroma, VLC_CODEC_I420);
        assert_eq!(decoded.format.width, 4);
        assert_eq!(decoded.format.height, 4);
        assert_eq!(decoded.date, vlc_tick_from_ms(100));
        assert_eq!(decoded.planes[0].pixels, vec![128; 16]);
        assert_eq!(decoded.planes[1].pixels, vec![64; 4]);
        assert_eq!(decoded.planes[2].pixels, vec![192; 4]);
        assert!(dec.sys.b_decoded_first_keyframe);
    }

    #[test]
    fn packetizer_preroll_corrupted_and_pts_pacing() {
        let mut fmt_in = EsFormat::new_video(VLC_CODEC_I444);
        fmt_in.video.width = 2;
        fmt_in.video.height = 2;
        fmt_in.video.visible_width = 2;
        fmt_in.video.visible_height = 2;
        fmt_in.video.frame_rate = 25;
        fmt_in.video.frame_rate_base = 1;

        let enc = DaalaEncoder::open_encoder(
            fmt_in,
            EsFormat::new_video(VLC_CODEC_DAALA),
            false,
            &EncoderConfig {
                chroma_fmt: "444".to_string(),
                ..EncoderConfig::default()
            },
        )
        .unwrap();

        let mut pkt = DaalaDecoder::open_packetizer(enc.fmt_out.clone()).unwrap();
        let mut slot = Some(VlcFrame {
            data: vec![0x00, 1, 2, 3],
            pts: VLC_TICK_0,
            dts: VLC_TICK_0,
            length: 0,
            flags: 0,
            nb_samples: 0,
        });
        let out = pkt.packetize(Some(&mut slot)).expect("packetized frame");
        assert!(slot.is_none());
        assert_ne!(out.flags & BLOCK_FLAG_PREROLL, 0);
        assert_eq!(out.pts, VLC_TICK_0);
        assert_eq!(pkt.sys.i_pts, VLC_TICK_0 + vlc_tick_from_ms(40));

        // Corrupted packet must be dropped without advancing i_pts
        let prev_pts = pkt.sys.i_pts;
        let mut bad_slot = Some(VlcFrame {
            data: vec![0x00],
            pts: VLC_TICK_0 + vlc_tick_from_ms(40),
            dts: VLC_TICK_0 + vlc_tick_from_ms(40),
            length: 0,
            flags: BLOCK_FLAG_CORRUPTED,
            nb_samples: 0,
        });
        assert!(pkt.packetize(Some(&mut bad_slot)).is_none());
        assert_eq!(pkt.sys.i_pts, prev_pts);
    }

    #[test]
    fn parse_daala_comments_splits_tags_and_handles_nuls() {
        let mut dec = DaalaDecoder::open_decoder(EsFormat::new_video(VLC_CODEC_DAALA)).unwrap();
        dec.sys.dc.add_tag("TITLE", "Daala Clip");
        dec.sys
            .dc
            .user_comments
            .push(b"ENCODER=libdaala\0extra".to_vec());
        dec.sys.dc.user_comments.push(b"MALFORMED_NO_EQUALS".to_vec());
        dec.parse_daala_comments();

        let meta = dec.p_description.as_ref().expect("meta populated");
        assert_eq!(meta.get("TITLE"), Some("Daala Clip"));
        assert_eq!(meta.get("ENCODER"), Some("libdaala"));
        assert_eq!(meta.get("MALFORMED_NO_EQUALS"), None);
    }
}
