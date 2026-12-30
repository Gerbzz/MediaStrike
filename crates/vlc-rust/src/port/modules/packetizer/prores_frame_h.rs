//! Pure-Rust port of `videolan/vlc` `modules/packetizer/prores_frame.h`.
//!
//! Upstream provenance:
//! - File: `modules/packetizer/prores_frame.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne # videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   or GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Defines the ProRes frame header representation, chroma format and interlace
//! mode enums, header parsing (`prores_parse_frame_header`), and ISO/IEC 23001-8
//! colorimetry extraction (`prores_get_colorimetry`).

use crate::prelude::*;

/// Size in bytes of the ProRes frame container preamble (4-byte size + `"icpf"`).
pub const PRORES_PREAMBLE_SIZE: usize = 8;

/// Minimum size in bytes of the ProRes frame header following the preamble.
pub const PRORES_HEADER_MIN_SIZE: usize = 20;

/// 4-byte ProRes frame signature (`"icpf"`).
pub const PRORES_FRAME_SIGNATURE: [u8; 4] = *b"icpf";

/// ProRes chroma subsampling format (`prores_frame_header::chroma_format`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ProresChromaFormat {
    #[default]
    Chroma422 = 2,
    Chroma444 = 3,
}

pub const PRORES_CHROMA_422: ProresChromaFormat = ProresChromaFormat::Chroma422;
pub const PRORES_CHROMA_444: ProresChromaFormat = ProresChromaFormat::Chroma444;

impl ProresChromaFormat {
    /// Converts a 2-bit ProRes chroma format code into [`ProresChromaFormat`].
    pub const fn from_u8(value: u8) -> Option<Self> {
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
        Self::from_u8(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid ProRes chroma format code: {value}"))
        })
    }
}

/// ProRes frame interlace mode (`prores_frame_header::interlace_mode`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ProresInterlaceMode {
    #[default]
    Progressive = 0,
    InterlacedTff = 1,
    InterlacedBff = 2,
}

pub const PRORES_PROGRESSIVE: ProresInterlaceMode = ProresInterlaceMode::Progressive;
pub const PRORES_INTERLACED_TFF: ProresInterlaceMode = ProresInterlaceMode::InterlacedTff;
pub const PRORES_INTERLACED_BFF: ProresInterlaceMode = ProresInterlaceMode::InterlacedBff;

impl ProresInterlaceMode {
    /// Converts a 2-bit ProRes interlace mode code into [`ProresInterlaceMode`].
    pub const fn from_u8(value: u8) -> Option<Self> {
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
        Self::from_u8(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid ProRes interlace mode code: {value}"))
        })
    }
}

/// Video color primaries (`video_color_primaries_t` from `include/vlc_es.h`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef = 0,
    Bt601_525 = 1,
    Bt601_625 = 2,
    Bt709 = 3,
    Bt2020 = 4,
    DciP3 = 5,
    Fcc1953 = 6,
}

#[allow(non_camel_case_types)]
pub type video_color_primaries_t = VideoColorPrimaries;

pub const COLOR_PRIMARIES_UNDEF: VideoColorPrimaries = VideoColorPrimaries::Undef;
pub const COLOR_PRIMARIES_BT601_525: VideoColorPrimaries = VideoColorPrimaries::Bt601_525;
pub const COLOR_PRIMARIES_BT601_625: VideoColorPrimaries = VideoColorPrimaries::Bt601_625;
pub const COLOR_PRIMARIES_BT709: VideoColorPrimaries = VideoColorPrimaries::Bt709;
pub const COLOR_PRIMARIES_BT2020: VideoColorPrimaries = VideoColorPrimaries::Bt2020;
pub const COLOR_PRIMARIES_DCI_P3: VideoColorPrimaries = VideoColorPrimaries::DciP3;
pub const COLOR_PRIMARIES_FCC1953: VideoColorPrimaries = VideoColorPrimaries::Fcc1953;
pub const COLOR_PRIMARIES_SRGB: VideoColorPrimaries = VideoColorPrimaries::Bt709;
pub const COLOR_PRIMARIES_SMTPE_170: VideoColorPrimaries = VideoColorPrimaries::Bt601_525;
pub const COLOR_PRIMARIES_SMTPE_240: VideoColorPrimaries = VideoColorPrimaries::Bt601_525;
pub const COLOR_PRIMARIES_SMTPE_RP145: VideoColorPrimaries = VideoColorPrimaries::Bt601_525;
pub const COLOR_PRIMARIES_EBU_3213: VideoColorPrimaries = VideoColorPrimaries::Bt601_625;
pub const COLOR_PRIMARIES_BT470_BG: VideoColorPrimaries = VideoColorPrimaries::Bt601_625;
pub const COLOR_PRIMARIES_BT470_M: VideoColorPrimaries = VideoColorPrimaries::Fcc1953;

/// Video transfer functions (`video_transfer_func_t` from `include/vlc_es.h`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef = 0,
    Linear = 1,
    Srgb = 2,
    Bt470Bg = 3,
    Bt470M = 4,
    Bt709 = 5,
    SmpteSt2084 = 6,
    Smpte240 = 7,
    Hlg = 8,
}

#[allow(non_camel_case_types)]
pub type video_transfer_func_t = VideoTransferFunc;

pub const TRANSFER_FUNC_UNDEF: VideoTransferFunc = VideoTransferFunc::Undef;
pub const TRANSFER_FUNC_LINEAR: VideoTransferFunc = VideoTransferFunc::Linear;
pub const TRANSFER_FUNC_SRGB: VideoTransferFunc = VideoTransferFunc::Srgb;
pub const TRANSFER_FUNC_BT470_BG: VideoTransferFunc = VideoTransferFunc::Bt470Bg;
pub const TRANSFER_FUNC_BT470_M: VideoTransferFunc = VideoTransferFunc::Bt470M;
pub const TRANSFER_FUNC_BT709: VideoTransferFunc = VideoTransferFunc::Bt709;
pub const TRANSFER_FUNC_SMPTE_ST2084: VideoTransferFunc = VideoTransferFunc::SmpteSt2084;
pub const TRANSFER_FUNC_SMPTE_240: VideoTransferFunc = VideoTransferFunc::Smpte240;
pub const TRANSFER_FUNC_HLG: VideoTransferFunc = VideoTransferFunc::Hlg;
pub const TRANSFER_FUNC_BT2020: VideoTransferFunc = VideoTransferFunc::Bt709;
pub const TRANSFER_FUNC_SMPTE_170: VideoTransferFunc = VideoTransferFunc::Bt709;
pub const TRANSFER_FUNC_SMPTE_274: VideoTransferFunc = VideoTransferFunc::Bt709;
pub const TRANSFER_FUNC_SMPTE_293: VideoTransferFunc = VideoTransferFunc::Bt709;
pub const TRANSFER_FUNC_SMPTE_296: VideoTransferFunc = VideoTransferFunc::Bt709;
pub const TRANSFER_FUNC_ARIB_B67: VideoTransferFunc = VideoTransferFunc::Hlg;

/// Video color space / YCbCr matrix coefficients (`video_color_space_t` from `include/vlc_es.h`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef = 0,
    Bt601 = 1,
    Bt709 = 2,
    Bt2020 = 3,
}

#[allow(non_camel_case_types)]
pub type video_color_space_t = VideoColorSpace;

pub const COLOR_SPACE_UNDEF: VideoColorSpace = VideoColorSpace::Undef;
pub const COLOR_SPACE_BT601: VideoColorSpace = VideoColorSpace::Bt601;
pub const COLOR_SPACE_BT709: VideoColorSpace = VideoColorSpace::Bt709;
pub const COLOR_SPACE_BT2020: VideoColorSpace = VideoColorSpace::Bt2020;
pub const COLOR_SPACE_SRGB: VideoColorSpace = VideoColorSpace::Bt709;
pub const COLOR_SPACE_SMPTE_170: VideoColorSpace = VideoColorSpace::Bt601;
pub const COLOR_SPACE_SMPTE_240: VideoColorSpace = VideoColorSpace::Bt601;

/// Video sample value range (`video_color_range_t` from `include/vlc_es.h`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef = 0,
    Full = 1,
    Limited = 2,
}

#[allow(non_camel_case_types)]
pub type video_color_range_t = VideoColorRange;

pub const COLOR_RANGE_UNDEF: VideoColorRange = VideoColorRange::Undef;
pub const COLOR_RANGE_FULL: VideoColorRange = VideoColorRange::Full;
pub const COLOR_RANGE_LIMITED: VideoColorRange = VideoColorRange::Limited;
pub const COLOR_RANGE_STUDIO: VideoColorRange = VideoColorRange::Limited;

/// Resolved VLC video colorimetry parameters from a ProRes header.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ProresColorimetry {
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub colorspace: VideoColorSpace,
    pub full_range: VideoColorRange,
}

/// Parsed ProRes frame header (`struct prores_frame_header`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ProresFrameHeader {
    pub width: u16,
    pub height: u16,
    pub chroma_format: ProresChromaFormat,
    pub interlace_mode: ProresInterlaceMode,
    pub color_primaries: u8,
    pub transfer_characteristic: u8,
    pub matrix_coefficients: u8,
}

#[allow(non_camel_case_types)]
pub type prores_frame_header = ProresFrameHeader;

impl ProresFrameHeader {
    /// Parses a ProRes frame header from `data`, validating preamble, signature,
    /// declared sizes, chroma/interlace codes, and non-zero frame dimensions.
    pub fn parse(data: &[u8]) -> VlcResult<Self> {
        if data.len() < PRORES_PREAMBLE_SIZE + PRORES_HEADER_MIN_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "ProRes buffer too short: {} < {}",
                data.len(),
                PRORES_PREAMBLE_SIZE + PRORES_HEADER_MIN_SIZE
            )));
        }

        if data[4..8] != PRORES_FRAME_SIGNATURE {
            return Err(VlcError::InvalidArg(
                "missing ProRes \"icpf\" frame signature".to_string(),
            ));
        }

        let frame_size = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as usize;
        let hdr = &data[PRORES_PREAMBLE_SIZE..];

        let header_size = u16::from_be_bytes([hdr[0], hdr[1]]) as usize;
        if header_size < PRORES_HEADER_MIN_SIZE
            || header_size > hdr.len()
            || frame_size < PRORES_PREAMBLE_SIZE + header_size
        {
            return Err(VlcError::InvalidArg(format!(
                "invalid ProRes header/frame size: header_size={header_size}, frame_size={frame_size}, available={}",
                hdr.len()
            )));
        }

        let chroma_format = ProresChromaFormat::try_from(hdr[12] >> 6)?;
        let interlace_mode = ProresInterlaceMode::try_from((hdr[12] >> 2) & 0x03)?;

        let width = u16::from_be_bytes([hdr[8], hdr[9]]);
        let height = u16::from_be_bytes([hdr[10], hdr[11]]);
        if width == 0 || height == 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid ProRes dimensions: {width}x{height}"
            )));
        }

        Ok(Self {
            width,
            height,
            chroma_format,
            interlace_mode,
            color_primaries: hdr[14],
            transfer_characteristic: hdr[15],
            matrix_coefficients: hdr[16],
        })
    }

    /// Maps the ISO/IEC 23001-8 colorimetry fields in this header to VLC enums.
    pub const fn colorimetry(&self) -> ProresColorimetry {
        ProresColorimetry {
            primaries: iso_23001_8_cp_to_vlc_primaries(self.color_primaries),
            transfer: iso_23001_8_tc_to_vlc_xfer(self.transfer_characteristic),
            colorspace: iso_23001_8_mc_to_vlc_coeffs(self.matrix_coefficients),
            full_range: COLOR_RANGE_LIMITED,
        }
    }
}

/// Maps an ISO/IEC 23001-8 color primaries codepoint to [`VideoColorPrimaries`].
pub const fn iso_23001_8_cp_to_vlc_primaries(v: u8) -> VideoColorPrimaries {
    match v {
        1 => COLOR_PRIMARIES_BT709,
        4 => COLOR_PRIMARIES_BT470_M,
        5 => COLOR_PRIMARIES_BT470_BG,
        6 => COLOR_PRIMARIES_SMTPE_170,
        7 => COLOR_PRIMARIES_SMTPE_240,
        9 => COLOR_PRIMARIES_BT2020,
        12 => COLOR_PRIMARIES_DCI_P3,
        22 => COLOR_PRIMARIES_EBU_3213,
        _ => COLOR_PRIMARIES_UNDEF,
    }
}

/// Maps an ISO/IEC 23001-8 transfer characteristics codepoint to [`VideoTransferFunc`].
pub const fn iso_23001_8_tc_to_vlc_xfer(v: u8) -> VideoTransferFunc {
    match v {
        1 => TRANSFER_FUNC_BT709,
        4 => TRANSFER_FUNC_BT470_M,
        5 => TRANSFER_FUNC_BT470_BG,
        6 => TRANSFER_FUNC_BT709,
        7 => TRANSFER_FUNC_SMPTE_240,
        8 => TRANSFER_FUNC_LINEAR,
        13 => TRANSFER_FUNC_SRGB,
        14 | 15 => TRANSFER_FUNC_BT2020,
        16 => TRANSFER_FUNC_SMPTE_ST2084,
        18 => TRANSFER_FUNC_HLG,
        _ => TRANSFER_FUNC_UNDEF,
    }
}

/// Maps an ISO/IEC 23001-8 matrix coefficients codepoint to [`VideoColorSpace`].
pub const fn iso_23001_8_mc_to_vlc_coeffs(v: u8) -> VideoColorSpace {
    match v {
        1 => COLOR_SPACE_BT709,
        5 | 6 => COLOR_SPACE_BT601,
        9 | 10 => COLOR_SPACE_BT2020,
        _ => COLOR_SPACE_UNDEF,
    }
}

/// Parses a ProRes frame header from `data` into `h`, matching C `prores_parse_frame_header`.
///
/// Returns `true` on success and leaves `h` unmodified if validation fails.
pub fn prores_parse_frame_header(data: &[u8], h: &mut ProresFrameHeader) -> bool {
    match ProresFrameHeader::parse(data) {
        Ok(parsed) => {
            *h = parsed;
            true
        }
        Err(_) => false,
    }
}

/// Extracts VLC colorimetry values from a parsed [`ProresFrameHeader`], matching C
/// `prores_get_colorimetry`.
pub fn prores_get_colorimetry(
    h: &ProresFrameHeader,
    p_primaries: &mut VideoColorPrimaries,
    p_transfer: &mut VideoTransferFunc,
    p_colorspace: &mut VideoColorSpace,
    p_full_range: &mut VideoColorRange,
) {
    let c = h.colorimetry();
    *p_primaries = c.primaries;
    *p_transfer = c.transfer;
    *p_colorspace = c.colorspace;
    *p_full_range = c.full_range;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_prores_packet(
        frame_size: u32,
        sig: [u8; 4],
        header_size: u16,
        width: u16,
        height: u16,
        flags: u8,
        cp: u8,
        tc: u8,
        mc: u8,
    ) -> Vec<u8> {
        let mut buf = vec![0u8; PRORES_PREAMBLE_SIZE + PRORES_HEADER_MIN_SIZE];
        buf[0..4].copy_from_slice(&frame_size.to_be_bytes());
        buf[4..8].copy_from_slice(&sig);

        let hdr = &mut buf[PRORES_PREAMBLE_SIZE..];
        hdr[0..2].copy_from_slice(&header_size.to_be_bytes());
        hdr[8..10].copy_from_slice(&width.to_be_bytes());
        hdr[10..12].copy_from_slice(&height.to_be_bytes());
        hdr[12] = flags;
        hdr[14] = cp;
        hdr[15] = tc;
        hdr[16] = mc;
        buf
    }

    #[test]
    fn parses_valid_prores_422_progressive_header() {
        let pkt = build_prores_packet(
            64,
            *b"icpf",
            20,
            1920,
            1080,
            (2 << 6) | (0 << 2),
            1, // BT.709
            1, // BT.709
            1, // BT.709
        );
        let mut hdr = ProresFrameHeader::default();
        assert!(prores_parse_frame_header(&pkt, &mut hdr));
        assert_eq!(hdr.width, 1920);
        assert_eq!(hdr.height, 1080);
        assert_eq!(hdr.chroma_format, PRORES_CHROMA_422);
        assert_eq!(hdr.interlace_mode, PRORES_PROGRESSIVE);
        assert_eq!(hdr.color_primaries, 1);
        assert_eq!(hdr.transfer_characteristic, 1);
        assert_eq!(hdr.matrix_coefficients, 1);

        let mut primaries = COLOR_PRIMARIES_UNDEF;
        let mut transfer = TRANSFER_FUNC_UNDEF;
        let mut space = COLOR_SPACE_UNDEF;
        let mut range = COLOR_RANGE_UNDEF;
        prores_get_colorimetry(&hdr, &mut primaries, &mut transfer, &mut space, &mut range);
        assert_eq!(primaries, COLOR_PRIMARIES_BT709);
        assert_eq!(transfer, TRANSFER_FUNC_BT709);
        assert_eq!(space, COLOR_SPACE_BT709);
        assert_eq!(range, COLOR_RANGE_LIMITED);
    }

    #[test]
    fn parses_valid_prores_444_interlaced_hdr_colorimetry() {
        let pkt = build_prores_packet(
            128,
            *b"icpf",
            20,
            3840,
            2160,
            (3 << 6) | (2 << 2), // 444 + BFF
            9,                   // BT.2020
            16,                  // SMPTE ST 2084
            9,                   // BT.2020 NCL
        );
        let hdr = ProresFrameHeader::parse(&pkt).expect("valid 444 BFF frame");
        assert_eq!(hdr.width, 3840);
        assert_eq!(hdr.height, 2160);
        assert_eq!(hdr.chroma_format, PRORES_CHROMA_444);
        assert_eq!(hdr.interlace_mode, PRORES_INTERLACED_BFF);

        let c = hdr.colorimetry();
        assert_eq!(c.primaries, COLOR_PRIMARIES_BT2020);
        assert_eq!(c.transfer, TRANSFER_FUNC_SMPTE_ST2084);
        assert_eq!(c.colorspace, COLOR_SPACE_BT2020);
        assert_eq!(c.full_range, COLOR_RANGE_LIMITED);
    }

    #[test]
    fn rejects_short_or_bad_signature_or_bad_sizes() {
        let short = [0u8; PRORES_PREAMBLE_SIZE + PRORES_HEADER_MIN_SIZE - 1];
        assert!(ProresFrameHeader::parse(&short).is_err());

        let bad_sig = build_prores_packet(64, *b"xxxx", 20, 1920, 1080, 2 << 6, 1, 1, 1);
        assert!(ProresFrameHeader::parse(&bad_sig).is_err());

        let bad_hdr_size = build_prores_packet(64, *b"icpf", 19, 1920, 1080, 2 << 6, 1, 1, 1);
        assert!(ProresFrameHeader::parse(&bad_hdr_size).is_err());

        let hdr_exceeds_buf = build_prores_packet(64, *b"icpf", 21, 1920, 1080, 2 << 6, 1, 1, 1);
        assert!(ProresFrameHeader::parse(&hdr_exceeds_buf).is_err());

        let frame_smaller_than_hdr =
            build_prores_packet(27, *b"icpf", 20, 1920, 1080, 2 << 6, 1, 1, 1);
        assert!(ProresFrameHeader::parse(&frame_smaller_than_hdr).is_err());
    }

    #[test]
    fn rejects_invalid_chroma_interlace_and_zero_dimensions() {
        let bad_chroma = build_prores_packet(64, *b"icpf", 20, 1920, 1080, 1 << 6, 1, 1, 1);
        assert!(ProresFrameHeader::parse(&bad_chroma).is_err());

        let bad_interlace =
            build_prores_packet(64, *b"icpf", 20, 1920, 1080, (2 << 6) | (3 << 2), 1, 1, 1);
        assert!(ProresFrameHeader::parse(&bad_interlace).is_err());

        let zero_w = build_prores_packet(64, *b"icpf", 20, 0, 1080, 2 << 6, 1, 1, 1);
        let mut sentinel = ProresFrameHeader {
            width: 640,
            height: 480,
            ..ProresFrameHeader::default()
        };
        assert!(!prores_parse_frame_header(&zero_w, &mut sentinel));
        assert_eq!(sentinel.width, 640);
        assert_eq!(sentinel.height, 480);

        let zero_h = build_prores_packet(64, *b"icpf", 20, 1920, 0, 2 << 6, 1, 1, 1);
        assert!(ProresFrameHeader::parse(&zero_h).is_err());
    }

    #[test]
    fn maps_iso_23001_8_color_tables_consistently() {
        assert_eq!(iso_23001_8_cp_to_vlc_primaries(12), COLOR_PRIMARIES_DCI_P3);
        assert_eq!(iso_23001_8_cp_to_vlc_primaries(22), COLOR_PRIMARIES_EBU_3213);
        assert_eq!(iso_23001_8_cp_to_vlc_primaries(255), COLOR_PRIMARIES_UNDEF);

        assert_eq!(iso_23001_8_tc_to_vlc_xfer(8), TRANSFER_FUNC_LINEAR);
        assert_eq!(iso_23001_8_tc_to_vlc_xfer(13), TRANSFER_FUNC_SRGB);
        assert_eq!(iso_23001_8_tc_to_vlc_xfer(18), TRANSFER_FUNC_HLG);
        assert_eq!(iso_23001_8_tc_to_vlc_xfer(99), TRANSFER_FUNC_UNDEF);

        assert_eq!(iso_23001_8_mc_to_vlc_coeffs(5), COLOR_SPACE_BT601);
        assert_eq!(iso_23001_8_mc_to_vlc_coeffs(10), COLOR_SPACE_BT2020);
        assert_eq!(iso_23001_8_mc_to_vlc_coeffs(0), COLOR_SPACE_UNDEF);
    }
}
