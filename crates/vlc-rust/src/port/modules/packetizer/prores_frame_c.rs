//! Pure-Rust port of `videolan/vlc` `modules/packetizer/prores_frame.c`
//! (and its header `modules/packetizer/prores_frame.h`).
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne <fkuehne # videolan.org>
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

#[allow(unused_imports)]
use crate::prelude::*;

/// Size in bytes of the ProRes frame preamble (`frame_size` + `"icpf"` atom tag).
pub const PRORES_PREAMBLE_SIZE: usize = 8;

/// Minimum size in bytes of a ProRes frame header.
pub const PRORES_HEADER_MIN_SIZE: usize = 20;

/// Four-byte ProRes frame header signature (`"icpf"`).
pub const PRORES_FRAME_MAGIC: &[u8; 4] = b"icpf";

/// ProRes chroma subsampling format (`prores_frame_header::chroma_format`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum ProresChromaFormat {
    /// 4:2:2 chroma subsampling (`PRORES_CHROMA_422 = 2`).
    Chroma422 = 2,
    /// 4:4:4 chroma format (`PRORES_CHROMA_444 = 3`).
    Chroma444 = 3,
}

impl ProresChromaFormat {
    /// Converts a raw 2-bit chroma format field into `ProresChromaFormat`.
    pub const fn from_raw(value: u8) -> Option<Self> {
        match value {
            2 => Some(Self::Chroma422),
            3 => Some(Self::Chroma444),
            _ => None,
        }
    }
}

impl TryFrom<u8> for ProresChromaFormat {
    type Error = VlcError;

    fn try_from(value: u8) -> VlcResult<Self> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid ProRes chroma format: {value}"))
        })
    }
}

/// ProRes frame interlace mode (`prores_frame_header::interlace_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum ProresInterlaceMode {
    /// Progressive scan (`PRORES_PROGRESSIVE = 0`).
    #[default]
    Progressive = 0,
    /// Interlaced, top field first (`PRORES_INTERLACED_TFF = 1`).
    InterlacedTff = 1,
    /// Interlaced, bottom field first (`PRORES_INTERLACED_BFF = 2`).
    InterlacedBff = 2,
}

impl ProresInterlaceMode {
    /// Converts a raw 2-bit interlace mode field into `ProresInterlaceMode`.
    pub const fn from_raw(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Progressive),
            1 => Some(Self::InterlacedTff),
            2 => Some(Self::InterlacedBff),
            _ => None,
        }
    }
}

impl TryFrom<u8> for ProresInterlaceMode {
    type Error = VlcError;

    fn try_from(value: u8) -> VlcResult<Self> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid ProRes interlace mode: {value}"))
        })
    }
}

/// Video color primaries (`video_color_primaries_t` in `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
    Fcc1953,
}

impl VideoColorPrimaries {
    pub const SRGB: Self = Self::Bt709;
    pub const SMTPE_170: Self = Self::Bt601_525;
    pub const SMTPE_240: Self = Self::Bt601_525;
    pub const SMTPE_RP145: Self = Self::Bt601_525;
    pub const EBU_3213: Self = Self::Bt601_625;
    pub const BT470_BG: Self = Self::Bt601_625;
    pub const BT470_M: Self = Self::Fcc1953;
}

/// Video transfer function (`video_transfer_func_t` in `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    SmpteSt2084,
    Smpte240,
    Hlg,
}

impl VideoTransferFunc {
    pub const BT2020: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt709;
    pub const SMPTE_274: Self = Self::Bt709;
    pub const SMPTE_293: Self = Self::Bt709;
    pub const SMPTE_296: Self = Self::Bt709;
    pub const ARIB_B67: Self = Self::Hlg;
}

/// Video YCbCr color space (`video_color_space_t` in `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

impl VideoColorSpace {
    pub const SRGB: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt601;
    pub const SMPTE_240: Self = Self::Bt601;
}

/// Video color range (`video_color_range_t` in `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

impl VideoColorRange {
    pub const STUDIO: Self = Self::Limited;
}

/// Parsed ProRes frame header (`struct prores_frame_header`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ProresFrameHeader {
    pub width: u16,
    pub height: u16,
    pub chroma_format: ProresChromaFormat,
    pub interlace_mode: ProresInterlaceMode,
    pub color_primaries: u8,
    pub transfer_characteristic: u8,
    pub matrix_coefficients: u8,
}

/// Resolved VLC colorimetry metadata for a ProRes frame.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ProresColorimetry {
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub colorspace: VideoColorSpace,
    pub full_range: VideoColorRange,
}

/// Maps ISO/IEC 23001-8 color primaries (`iso_23001_8_cp_to_vlc_primaries`) to VLC primaries.
pub const fn iso_23001_8_cp_to_vlc_primaries(v: u8) -> VideoColorPrimaries {
    match v {
        1 => VideoColorPrimaries::Bt709,
        4 => VideoColorPrimaries::BT470_M,
        5 => VideoColorPrimaries::BT470_BG,
        6 => VideoColorPrimaries::SMTPE_170,
        7 => VideoColorPrimaries::SMTPE_240,
        9 => VideoColorPrimaries::Bt2020,
        12 => VideoColorPrimaries::DciP3,
        22 => VideoColorPrimaries::EBU_3213,
        _ => VideoColorPrimaries::Undef,
    }
}

/// Maps ISO/IEC 23001-8 transfer characteristics (`iso_23001_8_tc_to_vlc_xfer`) to VLC transfer.
pub const fn iso_23001_8_tc_to_vlc_xfer(v: u8) -> VideoTransferFunc {
    match v {
        1 | 6 => VideoTransferFunc::Bt709,
        4 => VideoTransferFunc::Bt470M,
        5 => VideoTransferFunc::Bt470Bg,
        7 => VideoTransferFunc::Smpte240,
        8 => VideoTransferFunc::Linear,
        13 => VideoTransferFunc::Srgb,
        14 | 15 => VideoTransferFunc::BT2020,
        16 => VideoTransferFunc::SmpteSt2084,
        18 => VideoTransferFunc::Hlg,
        _ => VideoTransferFunc::Undef,
    }
}

/// Maps ISO/IEC 23001-8 matrix coefficients (`iso_23001_8_mc_to_vlc_coeffs`) to VLC color space.
pub const fn iso_23001_8_mc_to_vlc_coeffs(v: u8) -> VideoColorSpace {
    match v {
        1 => VideoColorSpace::Bt709,
        5 | 6 => VideoColorSpace::Bt601,
        9 | 10 => VideoColorSpace::Bt2020,
        _ => VideoColorSpace::Undef,
    }
}

/// Parses a ProRes frame header from `data`, returning `Some(ProresFrameHeader)` if valid.
///
/// Mirrors `prores_parse_frame_header` in `modules/packetizer/prores_frame.c`.
pub fn prores_parse_frame_header(data: &[u8]) -> Option<ProresFrameHeader> {
    if data.len() < PRORES_PREAMBLE_SIZE + PRORES_HEADER_MIN_SIZE || &data[4..8] != PRORES_FRAME_MAGIC
    {
        return None;
    }

    let frame_size = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as usize;
    let p = &data[PRORES_PREAMBLE_SIZE..];
    let sz = p.len();

    let header_size = u16::from_be_bytes([p[0], p[1]]) as usize;
    if header_size < PRORES_HEADER_MIN_SIZE
        || header_size > sz
        || frame_size < PRORES_PREAMBLE_SIZE + header_size
    {
        return None;
    }

    let chroma_format = ProresChromaFormat::from_raw(p[12] >> 6)?;
    let interlace_mode = ProresInterlaceMode::from_raw((p[12] >> 2) & 0x3)?;

    let width = u16::from_be_bytes([p[8], p[9]]);
    let height = u16::from_be_bytes([p[10], p[11]]);
    if width == 0 || height == 0 {
        return None;
    }

    Some(ProresFrameHeader {
        width,
        height,
        chroma_format,
        interlace_mode,
        color_primaries: p[14],
        transfer_characteristic: p[15],
        matrix_coefficients: p[16],
    })
}

/// Out-parameter variant of [`prores_parse_frame_header`] matching the C signature.
pub fn prores_parse_frame_header_into(data: &[u8], out: &mut ProresFrameHeader) -> bool {
    match prores_parse_frame_header(data) {
        Some(hdr) => {
            *out = hdr;
            true
        }
        None => false,
    }
}

/// Resolves VLC colorimetry values from a parsed [`ProresFrameHeader`].
///
/// Mirrors `prores_get_colorimetry` in `modules/packetizer/prores_frame.c`.
pub const fn prores_get_colorimetry(h: &ProresFrameHeader) -> ProresColorimetry {
    ProresColorimetry {
        primaries: iso_23001_8_cp_to_vlc_primaries(h.color_primaries),
        transfer: iso_23001_8_tc_to_vlc_xfer(h.transfer_characteristic),
        colorspace: iso_23001_8_mc_to_vlc_coeffs(h.matrix_coefficients),
        full_range: VideoColorRange::Limited,
    }
}

/// Out-parameter variant of [`prores_get_colorimetry`] matching the C signature.
pub fn prores_get_colorimetry_into(
    h: &ProresFrameHeader,
    primaries: &mut VideoColorPrimaries,
    transfer: &mut VideoTransferFunc,
    colorspace: &mut VideoColorSpace,
    full_range: &mut VideoColorRange,
) {
    let color = prores_get_colorimetry(h);
    *primaries = color.primaries;
    *transfer = color.transfer;
    *colorspace = color.colorspace;
    *full_range = color.full_range;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_prores_packet(
        frame_size: u32,
        magic: &[u8; 4],
        header_size: u16,
        width: u16,
        height: u16,
        flags_byte12: u8,
        primaries: u8,
        transfer: u8,
        matrix: u8,
        extra_tail: usize,
    ) -> Vec<u8> {
        let header_alloc = usize::from(header_size).max(PRORES_HEADER_MIN_SIZE);
        let mut buf = vec![0u8; PRORES_PREAMBLE_SIZE + header_alloc + extra_tail];
        buf[0..4].copy_from_slice(&frame_size.to_be_bytes());
        buf[4..8].copy_from_slice(magic);

        let p = &mut buf[PRORES_PREAMBLE_SIZE..];
        p[0..2].copy_from_slice(&header_size.to_be_bytes());
        p[8..10].copy_from_slice(&width.to_be_bytes());
        p[10..12].copy_from_slice(&height.to_be_bytes());
        p[12] = flags_byte12;
        p[14] = primaries;
        p[15] = transfer;
        p[16] = matrix;
        buf
    }

    #[test]
    fn parse_valid_prores_headers() {
        // 4:2:2 progressive, 1920x1080, BT.709 (1/1/1), 148-byte header.
        let pkt_422 = build_prores_packet(
            156,
            b"icpf",
            148,
            1920,
            1080,
            2 << 6, // chroma=2 (4:2:2), interlace=0 (progressive)
            1,
            1,
            1,
            0,
        );
        let hdr = prores_parse_frame_header(&pkt_422).expect("valid 422 header");
        assert_eq!(hdr.width, 1920);
        assert_eq!(hdr.height, 1080);
        assert_eq!(hdr.chroma_format, ProresChromaFormat::Chroma422);
        assert_eq!(hdr.interlace_mode, ProresInterlaceMode::Progressive);
        assert_eq!(hdr.color_primaries, 1);
        assert_eq!(hdr.transfer_characteristic, 1);
        assert_eq!(hdr.matrix_coefficients, 1);

        // 4:4:4 interlaced BFF, 3840x2160, minimum 20-byte header.
        let pkt_444 = build_prores_packet(
            28,
            b"icpf",
            20,
            3840,
            2160,
            (3 << 6) | (2 << 2), // chroma=3 (4:4:4), interlace=2 (BFF)
            9,
            16,
            9,
            64,
        );
        let mut hdr_out = ProresFrameHeader {
            width: 0,
            height: 0,
            chroma_format: ProresChromaFormat::Chroma422,
            interlace_mode: ProresInterlaceMode::Progressive,
            color_primaries: 0,
            transfer_characteristic: 0,
            matrix_coefficients: 0,
        };
        assert!(prores_parse_frame_header_into(&pkt_444, &mut hdr_out));
        assert_eq!(hdr_out.width, 3840);
        assert_eq!(hdr_out.height, 2160);
        assert_eq!(hdr_out.chroma_format, ProresChromaFormat::Chroma444);
        assert_eq!(hdr_out.interlace_mode, ProresInterlaceMode::InterlacedBff);
    }

    #[test]
    fn reject_malformed_prores_headers() {
        // Too short (< 28 bytes).
        assert!(prores_parse_frame_header(&[0u8; 27]).is_none());

        // Bad signature.
        let bad_magic = build_prores_packet(28, b"icpx", 20, 1280, 720, 2 << 6, 1, 1, 1, 0);
        assert!(prores_parse_frame_header(&bad_magic).is_none());

        // header_size < 20.
        let small_hdr = build_prores_packet(28, b"icpf", 19, 1280, 720, 2 << 6, 1, 1, 1, 0);
        assert!(prores_parse_frame_header(&small_hdr).is_none());

        // header_size exceeds available payload bytes.
        let truncated_hdr = build_prores_packet(200, b"icpf", 148, 1280, 720, 2 << 6, 1, 1, 1, 0);
        assert!(prores_parse_frame_header(&truncated_hdr[..40]).is_none());

        // frame_size smaller than preamble + header_size.
        let bad_frame_sz = build_prores_packet(27, b"icpf", 20, 1280, 720, 2 << 6, 1, 1, 1, 0);
        assert!(prores_parse_frame_header(&bad_frame_sz).is_none());

        // Invalid chroma format (1) and invalid interlace mode (3).
        let bad_chroma = build_prores_packet(28, b"icpf", 20, 1280, 720, 1 << 6, 1, 1, 1, 0);
        assert!(prores_parse_frame_header(&bad_chroma).is_none());
        let bad_interlace =
            build_prores_packet(28, b"icpf", 20, 1280, 720, (2 << 6) | (3 << 2), 1, 1, 1, 0);
        assert!(prores_parse_frame_header(&bad_interlace).is_none());

        // Zero width or height.
        let zero_w = build_prores_packet(28, b"icpf", 20, 0, 720, 2 << 6, 1, 1, 1, 0);
        assert!(prores_parse_frame_header(&zero_w).is_none());
        let zero_h = build_prores_packet(28, b"icpf", 20, 1280, 0, 2 << 6, 1, 1, 1, 0);
        assert!(prores_parse_frame_header(&zero_h).is_none());
    }

    #[test]
    fn resolve_colorimetry_tables() {
        let hdr_hdr10 = ProresFrameHeader {
            width: 3840,
            height: 2160,
            chroma_format: ProresChromaFormat::Chroma422,
            interlace_mode: ProresInterlaceMode::Progressive,
            color_primaries: 9,         // BT.2020
            transfer_characteristic: 16, // SMPTE ST 2084
            matrix_coefficients: 9,     // BT.2020 NCL
        };
        let c = prores_get_colorimetry(&hdr_hdr10);
        assert_eq!(c.primaries, VideoColorPrimaries::Bt2020);
        assert_eq!(c.transfer, VideoTransferFunc::SmpteSt2084);
        assert_eq!(c.colorspace, VideoColorSpace::Bt2020);
        assert_eq!(c.full_range, VideoColorRange::Limited);

        let hdr_ebu_hlg = ProresFrameHeader {
            width: 1920,
            height: 1080,
            chroma_format: ProresChromaFormat::Chroma444,
            interlace_mode: ProresInterlaceMode::InterlacedTff,
            color_primaries: 22,         // EBU 3213
            transfer_characteristic: 18, // HLG
            matrix_coefficients: 6,      // BT.601
        };
        let mut p = VideoColorPrimaries::Undef;
        let mut t = VideoTransferFunc::Undef;
        let mut cs = VideoColorSpace::Undef;
        let mut r = VideoColorRange::Undef;
        prores_get_colorimetry_into(&hdr_ebu_hlg, &mut p, &mut t, &mut cs, &mut r);
        assert_eq!(p, VideoColorPrimaries::EBU_3213);
        assert_eq!(t, VideoTransferFunc::Hlg);
        assert_eq!(cs, VideoColorSpace::Bt601);
        assert_eq!(r, VideoColorRange::Limited);

        let hdr_unknown = ProresFrameHeader {
            width: 720,
            height: 486,
            chroma_format: ProresChromaFormat::Chroma422,
            interlace_mode: ProresInterlaceMode::Progressive,
            color_primaries: 255,
            transfer_characteristic: 255,
            matrix_coefficients: 255,
        };
        let cu = prores_get_colorimetry(&hdr_unknown);
        assert_eq!(cu.primaries, VideoColorPrimaries::Undef);
        assert_eq!(cu.transfer, VideoTransferFunc::Undef);
        assert_eq!(cu.colorspace, VideoColorSpace::Undef);
        assert_eq!(cu.full_range, VideoColorRange::Limited);
    }
}
