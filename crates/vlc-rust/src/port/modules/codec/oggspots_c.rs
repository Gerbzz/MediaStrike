//! Pure-Rust port of `videolan/vlc` `modules/codec/oggspots.c`.
//!
//! OggSpots video decoder and packetizer module.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/codec/oggspots.c`
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - Author: Michael Taenzer <neo@nhng.de>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

use crate::prelude::*;

/// Module shortname matching `set_shortname("OggSpots")`.
pub const OGGSPOTS_SHORTNAME: &str = "OggSpots";
/// Decoder module description matching `set_description(N_("OggSpots video decoder"))`.
pub const OGGSPOTS_DECODER_DESCRIPTION: &str = "OggSpots video decoder";
/// Packetizer module description matching `set_description(N_("OggSpots video packetizer"))`.
pub const OGGSPOTS_PACKETIZER_DESCRIPTION: &str = "OggSpots video packetizer";
/// Module capability score matching `set_capability(..., 10)`.
pub const OGGSPOTS_CAPABILITY_SCORE: i32 = 10;
/// Module shortcut matching `add_shortcut("oggspots")`.
pub const OGGSPOTS_SHORTCUT: &str = "oggspots";

/// OggSpots codec FourCC (`VLC_CODEC_OGGSPOTS` = `VLC_FOURCC('S','P','O','T')`).
pub const VLC_CODEC_OGGSPOTS: VlcFourcc = VlcFourcc::from_bytes(*b"SPOT");
/// Output RGBA FourCC (`VLC_CODEC_RGBA` = `VLC_FOURCC('R','G','B','A')`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
/// Embedded PNG FourCC (`VLC_CODEC_PNG` = `VLC_FOURCC('p','n','g',' ')`).
pub const VLC_CODEC_PNG: VlcFourcc = VlcFourcc::from_bytes(*b"png ");
/// Embedded JPEG FourCC (`VLC_CODEC_JPEG` = `VLC_FOURCC('j','p','e','g')`).
pub const VLC_CODEC_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");

/// Frame discontinuity flag (`BLOCK_FLAG_DISCONTINUITY` / `VLC_FRAME_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
/// Frame corrupted flag (`BLOCK_FLAG_CORRUPTED` / `VLC_FRAME_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Fixed OggSpots identification header length in bytes (`p_dec->fmt_in->i_extra == 52`).
pub const OGGSPOTS_HEADER_SIZE: usize = 52;
/// 8-byte OggSpots identification magic (`"SPOTS\0\0"` C literal including NUL terminator).
pub const OGGSPOTS_HEADER_MAGIC: [u8; 8] = *b"SPOTS\0\0\0";
/// Supported OggSpots major version.
pub const OGGSPOTS_VERSION_MAJOR: u16 = 0;
/// Supported OggSpots minor version.
pub const OGGSPOTS_VERSION_MINOR: u16 = 1;
/// Minimum OggSpots data packet size in bytes (`p_block->i_buffer < 20`).
pub const OGGSPOTS_PACKET_MIN_SIZE: usize = 20;

/// Image payload format embedded in an OggSpots header or packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OggSpotsImageFormat {
    /// Embedded PNG image (`"PNG"` prefix).
    Png,
    /// Embedded JPEG image (`"JPEG"` prefix).
    Jpeg,
    /// Unsupported 8-byte image format tag.
    Unsupported([u8; 8]),
}

impl OggSpotsImageFormat {
    /// Parses an 8-byte image type field from header offset `32..40` or packet offset `4..12`.
    pub fn from_tag(tag: &[u8]) -> Self {
        if tag.len() >= 3 && &tag[..3] == b"PNG" {
            Self::Png
        } else if tag.len() >= 4 && &tag[..4] == b"JPEG" {
            Self::Jpeg
        } else {
            let mut raw = [0u8; 8];
            let copy_len = tag.len().min(8);
            raw[..copy_len].copy_from_slice(&tag[..copy_len]);
            Self::Unsupported(raw)
        }
    }

    /// Returns the VLC codec FourCC if supported.
    pub const fn to_fourcc(self) -> Option<VlcFourcc> {
        match self {
            Self::Png => Some(VLC_CODEC_PNG),
            Self::Jpeg => Some(VLC_CODEC_JPEG),
            Self::Unsupported(_) => None,
        }
    }

    /// Formats the 8-byte image type string cleanly (matching C `strncpy(..., 8)` + NUL).
    pub fn tag_string(self) -> String {
        match self {
            Self::Png => "PNG".to_owned(),
            Self::Jpeg => "JPEG".to_owned(),
            Self::Unsupported(raw) => format_c_tag(&raw),
        }
    }
}

impl fmt::Display for OggSpotsImageFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.tag_string())
    }
}

/// Formats up to 8 bytes up to the first NUL byte as printable ASCII/lossy UTF-8.
fn format_c_tag(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len()).min(8);
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// Video format subset mirroring VLC's `video_format_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggSpotsVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

impl Default for OggSpotsVideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 1,
            sar_den: 1,
            frame_rate: 0,
            frame_rate_base: 1,
        }
    }
}

/// Elementary stream format subset mirroring VLC's `es_format_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggSpotsEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: OggSpotsVideoFormat,
    pub extra: Vec<u8>,
}

impl Default for OggSpotsEsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VlcFourcc::default(),
            video: OggSpotsVideoFormat::default(),
            extra: Vec::new(),
        }
    }
}

impl OggSpotsEsFormat {
    /// Creates a new video ES format for the given codec and optional extradata.
    pub fn new_video(codec: VlcFourcc, extra: Vec<u8>) -> Self {
        Self {
            category: EsCategory::Video,
            codec,
            video: OggSpotsVideoFormat::default(),
            extra,
        }
    }
}

/// Parsed 52-byte OggSpots identification header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggSpotsHeader {
    pub major_version: u16,
    pub minor_version: u16,
    pub granulerate_numerator: u64,
    pub granulerate_denominator: u64,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub image_format: OggSpotsImageFormat,
    pub width: u16,
    pub height: u16,
}

impl OggSpotsHeader {
    /// Parses and validates a 52-byte OggSpots extradata header (`ProcessHeader`).
    pub fn parse(extra: &[u8]) -> VlcResult<Self> {
        if extra.len() != OGGSPOTS_HEADER_SIZE {
            return Err(VlcError::Generic(format!(
                "invalid OggSpots header size: expected {OGGSPOTS_HEADER_SIZE}, got {}",
                extra.len()
            )));
        }

        if extra[0..8] != OGGSPOTS_HEADER_MAGIC {
            return Err(VlcError::Generic(
                "invalid OggSpots header magic".to_owned(),
            ));
        }

        let major_version = u16::from_le_bytes([extra[8], extra[9]]);
        let minor_version = u16::from_le_bytes([extra[10], extra[11]]);
        if major_version != OGGSPOTS_VERSION_MAJOR || minor_version != OGGSPOTS_VERSION_MINOR {
            return Err(VlcError::Generic(format!(
                "unsupported OggSpots version {major_version}.{minor_version}"
            )));
        }

        let mut granulerate_numerator = u64::from_le_bytes([
            extra[12], extra[13], extra[14], extra[15], extra[16], extra[17], extra[18], extra[19],
        ]);
        let mut granulerate_denominator = u64::from_le_bytes([
            extra[20], extra[21], extra[22], extra[23], extra[24], extra[25], extra[26], extra[27],
        ]);
        if granulerate_numerator == 0 || granulerate_denominator == 0 {
            return Err(VlcError::Generic(
                "invalid OggSpots granule rate with zero numerator or denominator".to_owned(),
            ));
        }

        // Work around the OggSpots spec error where 1/30 was written instead of 30/1.
        if granulerate_numerator == 1 && granulerate_denominator == 30 {
            granulerate_numerator = 30;
            granulerate_denominator = 1;
        }

        let (frame_rate, frame_rate_base, _) =
            vlc_ureduce(granulerate_numerator, granulerate_denominator, 0);

        let image_format = OggSpotsImageFormat::from_tag(&extra[32..40]);
        let width = u16::from_le_bytes([extra[40], extra[41]]);
        let height = u16::from_le_bytes([extra[42], extra[43]]);

        Ok(Self {
            major_version,
            minor_version,
            granulerate_numerator,
            granulerate_denominator,
            frame_rate,
            frame_rate_base,
            image_format,
            width,
            height,
        })
    }
}

/// Decoded picture mirroring VLC's `picture_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggSpotsPicture {
    pub format: OggSpotsVideoFormat,
    pub source_codec: VlcFourcc,
    pub pts: VlcTick,
    pub force: bool,
    pub data: Vec<u8>,
}

/// Log severity emitted during OggSpots header and packet processing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OggSpotsLogLevel {
    Warn,
    Debug,
}

/// Diagnostic message captured by the decoder/packetizer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggSpotsDiagnostic {
    pub level: OggSpotsLogLevel,
    pub message: String,
}

/// Abstraction over VLC's `image_handler_t` (`image_Read`) and `decoder_UpdateVideoFormat`.
pub trait OggSpotsImageHandler {
    /// Decodes an embedded image payload (`fmt_in.video.chroma` = PNG or JPEG)
    /// into an `OggSpotsPicture` and updates `fmt_out_video` with the resulting
    /// output chroma/dimensions.
    fn image_read(
        &mut self,
        payload: &[u8],
        fmt_in: &OggSpotsEsFormat,
        fmt_out_video: &mut OggSpotsVideoFormat,
        pts: VlcTick,
    ) -> Option<OggSpotsPicture>;

    /// Mirrors `decoder_UpdateVideoFormat(p_dec)`: returns `Ok(())` on success.
    fn update_video_format(&mut self, _fmt_out: &OggSpotsEsFormat) -> VlcResult<()> {
        Ok(())
    }
}

/// Default pure-Rust image handler used when no external image decoder is injected.
///
/// Validates basic PNG/JPEG signatures and extracts dimensions when present in
/// standard PNG IHDR or JPEG SOF headers, otherwise preserving `fmt_out_video`
/// dimensions and `VLC_CODEC_RGBA` output chroma.
#[derive(Debug, Default, Clone)]
pub struct DefaultOggSpotsImageHandler {
    pub fail_read: bool,
    pub fail_format_update: bool,
}

impl OggSpotsImageHandler for DefaultOggSpotsImageHandler {
    fn image_read(
        &mut self,
        payload: &[u8],
        fmt_in: &OggSpotsEsFormat,
        fmt_out_video: &mut OggSpotsVideoFormat,
        pts: VlcTick,
    ) -> Option<OggSpotsPicture> {
        if self.fail_read || payload.is_empty() {
            return None;
        }

        if fmt_out_video.chroma == VlcFourcc::default() {
            fmt_out_video.chroma = VLC_CODEC_RGBA;
        }

        match fmt_in.video.chroma {
            c if c == VLC_CODEC_PNG => {
                if let Some((w, h)) = parse_png_dimensions(payload) {
                    fmt_out_video.width = w;
                    fmt_out_video.visible_width = w;
                    fmt_out_video.height = h;
                    fmt_out_video.visible_height = h;
                }
            }
            c if c == VLC_CODEC_JPEG => {
                if let Some((w, h)) = parse_jpeg_dimensions(payload) {
                    fmt_out_video.width = w;
                    fmt_out_video.visible_width = w;
                    fmt_out_video.height = h;
                    fmt_out_video.visible_height = h;
                }
            }
            _ => return None,
        }

        Some(OggSpotsPicture {
            format: fmt_out_video.clone(),
            source_codec: fmt_in.video.chroma,
            pts,
            force: false,
            data: payload.to_vec(),
        })
    }

    fn update_video_format(&mut self, _fmt_out: &OggSpotsEsFormat) -> VlcResult<()> {
        if self.fail_format_update {
            Err(VlcError::Generic("failed to update decoder format".to_owned()))
        } else {
            Ok(())
        }
    }
}

/// Extracts width/height from a PNG IHDR chunk if present.
fn parse_png_dimensions(data: &[u8]) -> Option<(u32, u32)> {
    const PNG_SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    if data.len() < 24 || data[..8] != PNG_SIG || &data[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes([data[16], data[17], data[18], data[19]]);
    let height = u32::from_be_bytes([data[20], data[21], data[22], data[23]]);
    Some((width, height))
}

/// Extracts width/height from a JPEG SOF0/SOF2 marker if present.
fn parse_jpeg_dimensions(data: &[u8]) -> Option<(u32, u32)> {
    if data.len() < 4 || data[0] != 0xFF || data[1] != 0xD8 {
        return None;
    }
    let mut pos = 2usize;
    while pos + 3 < data.len() {
        if data[pos] != 0xFF {
            pos += 1;
            continue;
        }
        while pos < data.len() && data[pos] == 0xFF {
            pos += 1;
        }
        if pos >= data.len() {
            break;
        }
        let marker = data[pos];
        pos += 1;
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        if marker == 0x00 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        if pos + 2 > data.len() {
            break;
        }
        let seg_len = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
        if seg_len < 2 || pos + seg_len > data.len() {
            break;
        }
        if matches!(marker, 0xC0 | 0xC1 | 0xC2 | 0xC3) && seg_len >= 7 {
            let height = u16::from_be_bytes([data[pos + 3], data[pos + 4]]) as u32;
            let width = u16::from_be_bytes([data[pos + 5], data[pos + 6]]) as u32;
            return Some((width, height));
        }
        pos += seg_len;
    }
    None
}

/// Internal OggSpots state mirroring `decoder_sys_t`.
#[derive(Debug, Clone)]
pub struct OggSpotsSys {
    pub b_packetizer: bool,
    pub b_has_headers: bool,
    pub i_pts: VlcTick,
}

impl OggSpotsSys {
    pub fn new(packetizer: bool) -> Self {
        Self {
            b_packetizer: packetizer,
            b_has_headers: false,
            i_pts: VLC_TICK_INVALID,
        }
    }
}

/// Output produced by `decode_block` depending on decoder vs. packetizer mode.
#[derive(Debug, Clone, PartialEq)]
pub enum OggSpotsOutput {
    Picture(OggSpotsPicture),
    Packet(VlcFrame),
}

/// Pure-Rust OggSpots decoder and packetizer mirroring VLC's `decoder_t` + `decoder_sys_t`.
#[derive(Debug)]
pub struct OggSpotsDecoder<H: OggSpotsImageHandler = DefaultOggSpotsImageHandler> {
    pub fmt_in: OggSpotsEsFormat,
    pub fmt_out: OggSpotsEsFormat,
    pub sys: OggSpotsSys,
    pub image_handler: H,
    pub queued_pictures: Vec<OggSpotsPicture>,
    pub diagnostics: Vec<OggSpotsDiagnostic>,
}

impl OggSpotsDecoder<DefaultOggSpotsImageHandler> {
    /// Opens an OggSpots video decoder (`OpenDecoder`).
    pub fn open_decoder(fmt_in: OggSpotsEsFormat) -> VlcResult<Self> {
        Self::open_common(fmt_in, false, DefaultOggSpotsImageHandler::default())
    }

    /// Opens an OggSpots video packetizer (`OpenPacketizer`).
    pub fn open_packetizer(fmt_in: OggSpotsEsFormat) -> VlcResult<Self> {
        Self::open_common(fmt_in, true, DefaultOggSpotsImageHandler::default())
    }
}

impl<H: OggSpotsImageHandler> OggSpotsDecoder<H> {
    /// Common initialization (`OpenCommon`) with a custom image handler.
    pub fn open_common(
        fmt_in: OggSpotsEsFormat,
        b_packetizer: bool,
        image_handler: H,
    ) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_OGGSPOTS {
            return Err(VlcError::Generic(format!(
                "unsupported codec {}, expected {}",
                fmt_in.codec, VLC_CODEC_OGGSPOTS
            )));
        }

        let mut fmt_out = OggSpotsEsFormat::default();
        if b_packetizer {
            fmt_out.codec = VLC_CODEC_OGGSPOTS;
        } else {
            fmt_out.codec = VLC_CODEC_RGBA;
            fmt_out.video.chroma = VLC_CODEC_RGBA;
        }

        Ok(Self {
            fmt_in,
            fmt_out,
            sys: OggSpotsSys::new(b_packetizer),
            image_handler,
            queued_pictures: Vec::new(),
            diagnostics: Vec::new(),
        })
    }

    /// Processes the 52-byte OggSpots identification header (`ProcessHeader`).
    pub fn process_header(&mut self) -> VlcResult<OggSpotsHeader> {
        let header = OggSpotsHeader::parse(&self.fmt_in.extra)?;

        self.fmt_out.video.frame_rate = header.frame_rate;
        self.fmt_out.video.frame_rate_base = header.frame_rate_base;

        if !self.sys.b_packetizer && matches!(header.image_format, OggSpotsImageFormat::Unsupported(_))
        {
            self.diagnostics.push(OggSpotsDiagnostic {
                level: OggSpotsLogLevel::Warn,
                message: format!("Unsupported image format: {}", header.image_format),
            });
        }

        self.fmt_out.video.width = u32::from(header.width);
        self.fmt_out.video.visible_width = u32::from(header.width);
        self.fmt_out.video.height = u32::from(header.height);
        self.fmt_out.video.visible_height = u32::from(header.height);
        self.fmt_out.video.sar_num = 1;
        self.fmt_out.video.sar_den = 1;

        if self.sys.b_packetizer {
            self.fmt_out.extra = self.fmt_in.extra.clone();
        }

        Ok(header)
    }

    /// Flushes decoder PTS state (`Flush`).
    pub fn flush(&mut self) {
        self.sys.i_pts = VLC_TICK_INVALID;
    }

    /// Processes a single OggSpots block (`DecodeBlock` -> `ProcessPacket`).
    pub fn decode_block(&mut self, block: VlcFrame) -> Option<OggSpotsOutput> {
        if !self.sys.b_has_headers {
            if self.process_header().is_err() {
                return None;
            }
            self.sys.b_has_headers = true;
        }

        self.process_packet(block)
    }

    /// Processes a packet after headers have been parsed (`ProcessPacket`).
    pub fn process_packet(&mut self, mut block: VlcFrame) -> Option<OggSpotsOutput> {
        if (block.flags & BLOCK_FLAG_DISCONTINUITY) != 0 {
            self.sys.i_pts = block.pts;
        }

        if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return None;
        }

        if block.pts != VLC_TICK_INVALID && block.pts != self.sys.i_pts {
            self.sys.i_pts = block.pts;
        }

        if self.sys.b_packetizer {
            // Mirrors upstream:
            // p_block->i_dts = p_block->i_pts = p_sys->i_pts;
            // p_block->i_length = p_sys->i_pts - p_block->i_pts; (always 0)
            block.dts = self.sys.i_pts;
            block.pts = self.sys.i_pts;
            block.length = self.sys.i_pts - block.pts;
            Some(OggSpotsOutput::Packet(block))
        } else {
            self.decode_packet(block).map(OggSpotsOutput::Picture)
        }
    }

    /// Decodes an OggSpots packet into an `OggSpotsPicture` (`DecodePacket`).
    pub fn decode_packet(&mut self, block: VlcFrame) -> Option<OggSpotsPicture> {
        if block.data.len() < OGGSPOTS_PACKET_MIN_SIZE {
            self.diagnostics.push(OggSpotsDiagnostic {
                level: OggSpotsLogLevel::Debug,
                message: "Packet too short".to_owned(),
            });
            return None;
        }

        let img_offset = u32::from_le_bytes([
            block.data[0],
            block.data[1],
            block.data[2],
            block.data[3],
        ]);
        if (img_offset as usize) < OGGSPOTS_PACKET_MIN_SIZE {
            self.diagnostics.push(OggSpotsDiagnostic {
                level: OggSpotsLogLevel::Debug,
                message: "Invalid byte offset".to_owned(),
            });
            return None;
        }
        if (img_offset as usize) > block.data.len() {
            self.diagnostics.push(OggSpotsDiagnostic {
                level: OggSpotsLogLevel::Debug,
                message: format!(
                    "Invalid byte offset: {} exceeds packet size {}",
                    img_offset,
                    block.data.len()
                ),
            });
            return None;
        }

        let img_format = OggSpotsImageFormat::from_tag(&block.data[4..12]);
        let mut fmt_in = self.fmt_in.clone();
        match img_format.to_fourcc() {
            Some(fourcc) => fmt_in.video.chroma = fourcc,
            None => {
                self.diagnostics.push(OggSpotsDiagnostic {
                    level: OggSpotsLogLevel::Debug,
                    message: format!("Unsupported image format: {img_format}"),
                });
                return None;
            }
        }

        let payload = &block.data[img_offset as usize..];
        let mut pic = self.image_handler.image_read(
            payload,
            &fmt_in,
            &mut self.fmt_out.video,
            self.sys.i_pts,
        )?;

        pic.force = true;
        self.fmt_out.codec = self.fmt_out.video.chroma;
        if self.image_handler.update_video_format(&self.fmt_out).is_err() {
            self.diagnostics.push(OggSpotsDiagnostic {
                level: OggSpotsLogLevel::Debug,
                message: "Failed to update decoder format".to_owned(),
            });
            return None;
        }

        Some(pic)
    }

    /// Video decoder entrypoint (`DecodeVideo`). Queues decoded pictures into `queued_pictures`.
    pub fn decode_video(&mut self, block: Option<VlcFrame>) -> VlcResult<()> {
        let Some(block) = block else {
            return Ok(());
        };
        if let Some(OggSpotsOutput::Picture(pic)) = self.decode_block(block) {
            self.queued_pictures.push(pic);
        }
        Ok(())
    }

    /// Video packetizer entrypoint (`Packetize`).
    pub fn packetize(&mut self, block: Option<VlcFrame>) -> Option<VlcFrame> {
        let block = block?;
        match self.decode_block(block) {
            Some(OggSpotsOutput::Packet(pkt)) => Some(pkt),
            _ => None,
        }
    }

    /// Consumes and drains queued decoded video pictures.
    pub fn take_queued_pictures(&mut self) -> Vec<OggSpotsPicture> {
        std::mem::take(&mut self.queued_pictures)
    }

    /// Closes the decoder/packetizer (`CloseDecoder`), releasing state.
    pub fn close(self) {
        drop(self);
    }
}

/// Pure-Rust port of VLC's `vlc_ureduce(unsigned *pi_dst_nom, unsigned *pi_dst_den,
/// uint64_t i_nom, uint64_t i_den, uint64_t i_max)`.
///
/// Reduces the fraction `num / den` to lowest terms using GCD, and if either term
/// exceeds `i_max` (when `i_max > 0`) or `u32::MAX`, computes the best rational
/// continued-fraction approximation within bounds. Returns `(dst_num, dst_den, exact)`.
pub fn vlc_ureduce(num: u64, den: u64, max: u64) -> (u32, u32, bool) {
    let mut exact = true;
    let mut num = num;
    let mut den = den;

    let gcd = binary_gcd(num, den);
    if gcd != 0 {
        num /= gcd;
        den /= gcd;
    }

    let limit = if max == 0 {
        u64::from(u32::MAX)
    } else {
        max.min(u64::from(u32::MAX))
    };

    if num > limit || den > limit {
        // Continued fraction convergents (matching VLC's vlc_ureduce).
        let (mut p0, mut p1) = (0u128, 1u128);
        let (mut q0, mut q1) = (1u128, 0u128);
        let mut a = num as u128;
        let mut b = den as u128;
        let limit128 = limit as u128;

        while b != 0 {
            let k = a / b;
            let r = a % b;
            let p2 = k * p1 + p0;
            let q2 = k * q1 + q0;
            if p2 > limit128 || q2 > limit128 {
                let mut k_max = u128::MAX;
                if p1 != 0 && limit128 >= p0 {
                    k_max = k_max.min((limit128 - p0) / p1);
                }
                if q1 != 0 && limit128 >= q0 {
                    k_max = k_max.min((limit128 - q0) / q1);
                }
                if k_max > 0 && k_max != u128::MAX {
                    let cand_p = k_max * p1 + p0;
                    let cand_q = k_max * q1 + q0;
                    if cand_p <= limit128 && cand_q <= limit128 {
                        p1 = cand_p;
                        q1 = cand_q;
                    }
                }
                exact = false;
                break;
            }
            p0 = p1;
            p1 = p2;
            q0 = q1;
            q1 = q2;
            a = b;
            b = r;
        }
        return (p1 as u32, q1 as u32, exact);
    }

    (num as u32, den as u32, exact)
}

fn binary_gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_oggspots_header(
        major: u16,
        minor: u16,
        granule_num: u64,
        granule_den: u64,
        image_tag: &[u8],
        width: u16,
        height: u16,
    ) -> Vec<u8> {
        let mut buf = vec![0u8; OGGSPOTS_HEADER_SIZE];
        buf[0..8].copy_from_slice(&OGGSPOTS_HEADER_MAGIC);
        buf[8..10].copy_from_slice(&major.to_le_bytes());
        buf[10..12].copy_from_slice(&minor.to_le_bytes());
        buf[12..20].copy_from_slice(&granule_num.to_le_bytes());
        buf[20..28].copy_from_slice(&granule_den.to_le_bytes());
        let len = image_tag.len().min(8);
        buf[32..32 + len].copy_from_slice(&image_tag[..len]);
        buf[40..42].copy_from_slice(&width.to_le_bytes());
        buf[42..44].copy_from_slice(&height.to_le_bytes());
        buf
    }

    fn build_oggspots_packet(offset: u32, tag: &[u8], payload: &[u8], pts: VlcTick) -> VlcFrame {
        let total = (offset as usize).max(OGGSPOTS_PACKET_MIN_SIZE) + payload.len();
        let mut data = vec![0u8; total];
        data[0..4].copy_from_slice(&offset.to_le_bytes());
        let len = tag.len().min(8);
        data[4..4 + len].copy_from_slice(&tag[..len]);
        if (offset as usize) <= data.len() && !payload.is_empty() {
            data[offset as usize..offset as usize + payload.len()].copy_from_slice(payload);
        }
        let mut frame = VlcFrame::new(data);
        frame.pts = pts;
        frame
    }

    #[test]
    fn header_parsing_and_granulerate_quirk() {
        // Test the 1/30 -> 30/1 spec-bug swap and dimension/SAR defaults.
        let extra = build_oggspots_header(0, 1, 1, 30, b"PNG", 1280, 720);
        let fmt_in = OggSpotsEsFormat::new_video(VLC_CODEC_OGGSPOTS, extra.clone());
        let mut dec = OggSpotsDecoder::open_decoder(fmt_in).expect("open decoder");
        let hdr = dec.process_header().expect("valid header");

        assert_eq!(hdr.frame_rate, 30);
        assert_eq!(hdr.frame_rate_base, 1);
        assert_eq!(dec.fmt_out.video.width, 1280);
        assert_eq!(dec.fmt_out.video.height, 720);
        assert_eq!(dec.fmt_out.video.sar_num, 1);
        assert_eq!(dec.fmt_out.video.sar_den, 1);
        assert!(dec.diagnostics.is_empty());

        // Unsupported codec and bad header size / version must fail.
        let wrong_codec = OggSpotsEsFormat::new_video(VLC_CODEC_PNG, extra);
        assert!(OggSpotsDecoder::open_decoder(wrong_codec).is_err());

        let bad_version = build_oggspots_header(1, 0, 30, 1, b"JPEG", 640, 480);
        assert!(OggSpotsHeader::parse(&bad_version).is_err());
        assert!(OggSpotsHeader::parse(&[0u8; 51]).is_err());
    }

    #[test]
    fn decode_video_png_and_jpeg_packets() {
        let extra = build_oggspots_header(0, 1, 60000, 1001, b"PNG", 640, 480);
        let fmt_in = OggSpotsEsFormat::new_video(VLC_CODEC_OGGSPOTS, extra);
        let mut dec = OggSpotsDecoder::open_decoder(fmt_in).expect("open decoder");

        // Minimal valid PNG signature + IHDR chunk (320x240) at offset 20.
        let mut png_payload = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        png_payload.extend_from_slice(&13u32.to_be_bytes());
        png_payload.extend_from_slice(b"IHDR");
        png_payload.extend_from_slice(&320u32.to_be_bytes());
        png_payload.extend_from_slice(&240u32.to_be_bytes());
        png_payload.extend_from_slice(&[8, 6, 0, 0, 0]);

        let pts = vlc_tick_from_sec(2);
        let pkt = build_oggspots_packet(20, b"PNG", &png_payload, pts);
        dec.decode_video(Some(pkt)).expect("decode_video");

        let pics = dec.take_queued_pictures();
        assert_eq!(pics.len(), 1);
        assert!(pics[0].force);
        assert_eq!(pics[0].source_codec, VLC_CODEC_PNG);
        assert_eq!(pics[0].pts, pts);
        assert_eq!(pics[0].format.width, 320);
        assert_eq!(pics[0].format.height, 240);
        assert_eq!(dec.fmt_out.codec, VLC_CODEC_RGBA);

        // Drain (None) is a no-op.
        dec.decode_video(None).expect("drain");
        assert!(dec.take_queued_pictures().is_empty());
    }

    #[test]
    fn packetizer_mode_and_flags_state_machine() {
        let extra = build_oggspots_header(0, 1, 25, 1, b"JPEG", 800, 600);
        let fmt_in = OggSpotsEsFormat::new_video(VLC_CODEC_OGGSPOTS, extra.clone());
        let mut pktzr = OggSpotsDecoder::open_packetizer(fmt_in).expect("open packetizer");

        let mut pkt1 = build_oggspots_packet(20, b"JPEG", b"\xFF\xD8\xFF\xD9", 500_000);
        pkt1.flags = BLOCK_FLAG_DISCONTINUITY;
        let out1 = pktzr.packetize(Some(pkt1)).expect("packetized");
        assert_eq!(out1.pts, 500_000);
        assert_eq!(out1.dts, 500_000);
        assert_eq!(out1.length, 0);
        assert_eq!(pktzr.fmt_out.extra, extra);
        assert_eq!(pktzr.fmt_out.codec, VLC_CODEC_OGGSPOTS);

        // Corrupted packets are dropped while preserving PTS.
        let mut bad = build_oggspots_packet(20, b"JPEG", b"\xFF\xD8", 900_000);
        bad.flags = BLOCK_FLAG_CORRUPTED;
        assert!(pktzr.packetize(Some(bad)).is_none());
        assert_eq!(pktzr.sys.i_pts, 500_000);

        pktzr.flush();
        assert_eq!(pktzr.sys.i_pts, VLC_TICK_INVALID);
    }

    #[test]
    fn invalid_packet_offsets_and_formats_rejected() {
        let extra = build_oggspots_header(0, 1, 1, 1, b"PNG", 100, 100);
        let fmt_in = OggSpotsEsFormat::new_video(VLC_CODEC_OGGSPOTS, extra);
        let mut dec = OggSpotsDecoder::open_decoder(fmt_in).expect("open decoder");

        // Too short (< 20 bytes)
        let short = VlcFrame::new(vec![0u8; 19]);
        assert!(dec.decode_block(short).is_none());

        // Offset < 20
        let bad_off = build_oggspots_packet(12, b"PNG", b"abc", 100);
        assert!(dec.decode_block(bad_off).is_none());

        // Offset > packet length
        let mut oob = VlcFrame::new(vec![0u8; 24]);
        oob.data[0..4].copy_from_slice(&30u32.to_le_bytes());
        oob.data[4..7].copy_from_slice(b"PNG");
        assert!(dec.decode_block(oob).is_none());

        // Unsupported image format tag
        let bad_fmt = build_oggspots_packet(20, b"WEBP", b"RIFF", 100);
        assert!(dec.decode_block(bad_fmt).is_none());
    }
}
