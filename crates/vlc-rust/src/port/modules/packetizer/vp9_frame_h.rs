//! Pure-Rust port of `videolan/vlc` `modules/packetizer/vp9_frame.h` (and its
//! companion uncompressed header parser / colorimetry helpers from
//! `modules/packetizer/vp9_frame.c`).
//!
//! Upstream provenance:
//! - Path: `modules/packetizer/vp9_frame.h`
//! - Copyright (C) 2023-2026 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later)

#![allow(dead_code)]

use crate::prelude::*;

/// Size in bytes of the VP9 CodecConfigurationRecord (`vpcC` / DCR payload).
pub const VP9_DECODER_CONFIG_SIZE: usize = 12;

/// VP9 frame type from the uncompressed header (`VP9_KEY_FRAME` / `VP9_NON_KEY_FRAME`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Vp9FrameType {
    #[default]
    KeyFrame = 0,
    NonKeyFrame = 1,
}

pub const VP9_KEY_FRAME: Vp9FrameType = Vp9FrameType::KeyFrame;
pub const VP9_NON_KEY_FRAME: Vp9FrameType = Vp9FrameType::NonKeyFrame;

/// VP9 color space identifier (`VP9_CS_*`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Vp9ColorSpace {
    #[default]
    Unknown = 0,
    Bt601 = 1,
    Bt709 = 2,
    Smpte170 = 3,
    Smpte240 = 4,
    Bt2020 = 5,
    Reserved = 6,
    Rgb = 7,
}

impl Vp9ColorSpace {
    /// Converts a 3-bit VP9 `color_space` syntax element to `Vp9ColorSpace`.
    pub const fn from_u8(val: u8) -> Self {
        match val & 0x07 {
            0 => Self::Unknown,
            1 => Self::Bt601,
            2 => Self::Bt709,
            3 => Self::Smpte170,
            4 => Self::Smpte240,
            5 => Self::Bt2020,
            6 => Self::Reserved,
            _ => Self::Rgb,
        }
    }
}

pub const VP9_CS_UNKNOWN: Vp9ColorSpace = Vp9ColorSpace::Unknown;
pub const VP9_CS_BT_601: Vp9ColorSpace = Vp9ColorSpace::Bt601;
pub const VP9_CS_BT_709: Vp9ColorSpace = Vp9ColorSpace::Bt709;
pub const VP9_CS_SMPTE_170: Vp9ColorSpace = Vp9ColorSpace::Smpte170;
pub const VP9_CS_SMPTE_240: Vp9ColorSpace = Vp9ColorSpace::Smpte240;
pub const VP9_CS_BT_2020: Vp9ColorSpace = Vp9ColorSpace::Bt2020;
pub const VP9_CS_RESERVED: Vp9ColorSpace = Vp9ColorSpace::Reserved;
pub const VP9_CS_RGB: Vp9ColorSpace = Vp9ColorSpace::Rgb;

/// VP9 chroma subsampling (`(subsampling_x << 1) | subsampling_y`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Vp9SubsamplingXy {
    #[default]
    Yuv444 = 0, // (0 << 1) | 0
    Yuv440 = 1, // (0 << 1) | 1
    Yuv422 = 2, // (1 << 1) | 0
    Yuv420 = 3, // (1 << 1) | 1
}

impl Vp9SubsamplingXy {
    /// Converts a 2-bit `(subsampling_x << 1) | subsampling_y` value to `Vp9SubsamplingXy`.
    pub const fn from_u8(val: u8) -> Self {
        match val & 0x03 {
            0 => Self::Yuv444,
            1 => Self::Yuv440,
            2 => Self::Yuv422,
            _ => Self::Yuv420,
        }
    }
}

pub const VP9_YUV_444: Vp9SubsamplingXy = Vp9SubsamplingXy::Yuv444;
pub const VP9_YUV_440: Vp9SubsamplingXy = Vp9SubsamplingXy::Yuv440;
pub const VP9_YUV_422: Vp9SubsamplingXy = Vp9SubsamplingXy::Yuv422;
pub const VP9_YUV_420: Vp9SubsamplingXy = Vp9SubsamplingXy::Yuv420;

/// Video chroma sample location (`video_chroma_location_t` from `vlc_es.h`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoChromaLocation {
    #[default]
    Undef = 0,
    Left = 1,
    Center = 2,
    TopLeft = 3,
    TopCenter = 4,
    BottomLeft = 5,
    BottomCenter = 6,
}

/// Video color primaries (`video_color_primaries_t` from `vlc_es.h`).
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

impl VideoColorPrimaries {
    pub const SRGB: Self = Self::Bt709;
    pub const SMTPE_170: Self = Self::Bt601_525;
    pub const SMTPE_240: Self = Self::Bt601_525;
    pub const EBU_3213: Self = Self::Bt601_625;
    pub const BT470_BG: Self = Self::Bt601_625;
    pub const BT470_M: Self = Self::Fcc1953;
}

/// Video transfer function (`video_transfer_func_t` from `vlc_es.h`).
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

impl VideoTransferFunc {
    pub const BT2020: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt709;
    pub const ARIB_B67: Self = Self::Hlg;
}

/// Video color space / YCbCr matrix coefficients (`video_color_space_t` from `vlc_es.h`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef = 0,
    Bt601 = 1,
    Bt709 = 2,
    Bt2020 = 3,
}

impl VideoColorSpace {
    pub const SRGB: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt601;
    pub const SMPTE_240: Self = Self::Bt601;
}

/// Video color range (`video_color_range_t` from `vlc_es.h`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef = 0,
    Full = 1,
    Limited = 2,
}

impl VideoColorRange {
    pub const STUDIO: Self = Self::Limited;
}

/// Parsed colorimetry tuple returned by [`Vp9UncompressedHeader::colorimetry`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Vp9Colorimetry {
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub colorspace: VideoColorSpace,
    pub full_range: VideoColorRange,
}

/// Parsed VP9 uncompressed frame header (`struct vp9_uncompressed_header`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Vp9UncompressedHeader {
    pub profile: u8,
    pub show_existing_frame: u8,
    pub frame_type: Vp9FrameType,
    pub show_frame: u8,
    pub intra_only: u8,
    pub bit_depth: u8,
    pub color_space: Vp9ColorSpace,
    pub color_range: u8,
    pub subsampling_xy: Vp9SubsamplingXy,
    pub frame_width_minus1: u16,
    pub frame_height_minus1: u16,
    pub render_width_minus1: u16,
    pub render_height_minus1: u16,
}

impl Vp9UncompressedHeader {
    /// Parses a VP9 uncompressed frame header from `data`, returning `VlcResult<Self>`.
    pub fn parse(data: &[u8]) -> VlcResult<Self> {
        let mut hdr = Self::default();
        if vp9_parse_uncompressed_header(data, &mut hdr) {
            Ok(hdr)
        } else {
            Err(VlcError::InvalidArg("invalid or truncated VP9 uncompressed header".to_string()))
        }
    }

    /// Returns the decoded frame width in pixels.
    pub const fn frame_width(&self) -> u32 {
        self.frame_width_minus1 as u32 + 1
    }

    /// Returns the decoded frame height in pixels.
    pub const fn frame_height(&self) -> u32 {
        self.frame_height_minus1 as u32 + 1
    }

    /// Returns the display render width in pixels.
    pub const fn render_width(&self) -> u32 {
        self.render_width_minus1 as u32 + 1
    }

    /// Returns the display render height in pixels.
    pub const fn render_height(&self) -> u32 {
        self.render_height_minus1 as u32 + 1
    }

    /// Extracts VLC colorimetry values for this header.
    pub fn colorimetry(&self) -> Vp9Colorimetry {
        let mut out = Vp9Colorimetry::default();
        vp9_get_colorimetry(
            self,
            &mut out.primaries,
            &mut out.transfer,
            &mut out.colorspace,
            &mut out.full_range,
        );
        out
    }
}

/// Colorimetry entry mapping VP9 `color_space` (0..=7) to VLC colorimetry enums.
struct Vp9ColorMapEntry {
    prim: VideoColorPrimaries,
    xfer: VideoTransferFunc,
    mc: VideoColorSpace,
}

const VP9_COLOR_SPACE_TO_VLC: [Vp9ColorMapEntry; 8] = [
    Vp9ColorMapEntry {
        prim: VideoColorPrimaries::Undef,
        xfer: VideoTransferFunc::Undef,
        mc: VideoColorSpace::Undef,
    },
    Vp9ColorMapEntry {
        prim: VideoColorPrimaries::Bt601_525,
        xfer: VideoTransferFunc::Bt709,
        mc: VideoColorSpace::Bt601,
    },
    Vp9ColorMapEntry {
        prim: VideoColorPrimaries::Bt709,
        xfer: VideoTransferFunc::Bt709,
        mc: VideoColorSpace::Bt709,
    },
    Vp9ColorMapEntry {
        prim: VideoColorPrimaries::SMTPE_170,
        xfer: VideoTransferFunc::SMPTE_170,
        mc: VideoColorSpace::SMPTE_170,
    },
    Vp9ColorMapEntry {
        prim: VideoColorPrimaries::SMTPE_240,
        xfer: VideoTransferFunc::Smpte240,
        mc: VideoColorSpace::SMPTE_240,
    },
    Vp9ColorMapEntry {
        prim: VideoColorPrimaries::Bt2020,
        xfer: VideoTransferFunc::BT2020,
        mc: VideoColorSpace::Bt2020,
    },
    Vp9ColorMapEntry {
        prim: VideoColorPrimaries::Undef,
        xfer: VideoTransferFunc::Undef,
        mc: VideoColorSpace::Undef,
    },
    Vp9ColorMapEntry {
        prim: VideoColorPrimaries::SRGB,
        xfer: VideoTransferFunc::Srgb,
        mc: VideoColorSpace::SRGB,
    },
];

/// ISO/IEC 23001-8 color primaries mapping matching `iso_color_tables.h`.
const ISO_23001_8_CP_TABLE: [VideoColorPrimaries; 13] = [
    VideoColorPrimaries::Undef,     // 0
    VideoColorPrimaries::Bt709,     // 1: BT_709
    VideoColorPrimaries::Undef,     // 2: UNSPECIFIED
    VideoColorPrimaries::Undef,     // 3: RESERVED0
    VideoColorPrimaries::BT470_M,   // 4: BT_470_M
    VideoColorPrimaries::BT470_BG,  // 5: BT_470_B_G
    VideoColorPrimaries::SMTPE_170, // 6: BT_601
    VideoColorPrimaries::SMTPE_240, // 7: SMPTE_240
    VideoColorPrimaries::Undef,     // 8: GENERIC_FILM
    VideoColorPrimaries::Bt2020,    // 9: BT_2020
    VideoColorPrimaries::Undef,     // 10: XYZ
    VideoColorPrimaries::Undef,     // 11: SMPTE_431
    VideoColorPrimaries::DciP3,     // 12: SMPTE_432
];

/// ISO/IEC 23001-8 transfer characteristics mapping matching `iso_color_tables.h`.
const ISO_23001_8_TC_TABLE: [VideoTransferFunc; 19] = [
    VideoTransferFunc::Undef,       // 0: RESERVED_0
    VideoTransferFunc::Bt709,       // 1: BT_709
    VideoTransferFunc::Undef,       // 2: UNSPECIFIED
    VideoTransferFunc::Undef,       // 3: RESERVED_3
    VideoTransferFunc::Bt470M,      // 4: BT_470_M
    VideoTransferFunc::Bt470Bg,     // 5: BT_470_B_G
    VideoTransferFunc::Bt709,       // 6: BT_601
    VideoTransferFunc::Smpte240,    // 7: SMPTE_240
    VideoTransferFunc::Linear,      // 8: LINEAR
    VideoTransferFunc::Undef,       // 9: LOG_100
    VideoTransferFunc::Undef,       // 10: LOG_100_SQRT10
    VideoTransferFunc::Undef,       // 11: IEC_61966
    VideoTransferFunc::Undef,       // 12: BT_1361
    VideoTransferFunc::Srgb,        // 13: SRGB
    VideoTransferFunc::BT2020,      // 14: BT_2020_10_BIT
    VideoTransferFunc::BT2020,      // 15: BT_2020_12_BIT
    VideoTransferFunc::SmpteSt2084, // 16: SMPTE_2084
    VideoTransferFunc::Undef,       // 17: SMPTE_428
    VideoTransferFunc::Hlg,         // 18: HLG
];

/// ISO/IEC 23001-8 matrix coefficients mapping matching `iso_color_tables.h`.
const ISO_23001_8_MC_TABLE: [VideoColorSpace; 15] = [
    VideoColorSpace::Undef,  // 0: IDENTITY
    VideoColorSpace::Bt709,  // 1: BT_709
    VideoColorSpace::Undef,  // 2: UNSPECIFIED
    VideoColorSpace::Undef,  // 3: RESERVED_3
    VideoColorSpace::Undef,  // 4: FCC
    VideoColorSpace::Bt601,  // 5: BT_470_B_G
    VideoColorSpace::Bt601,  // 6: BT_601
    VideoColorSpace::Undef,  // 7: SMPTE_240
    VideoColorSpace::Undef,  // 8: SMPTE_YCGCO
    VideoColorSpace::Bt2020, // 9: BT_2020_NCL
    VideoColorSpace::Bt2020, // 10: BT_2020_CL
    VideoColorSpace::Undef,  // 11: SMPTE_2085
    VideoColorSpace::Undef,  // 12: CHROMAT_NCL
    VideoColorSpace::Undef,  // 13: CHROMAT_CL
    VideoColorSpace::Undef,  // 14: ICTCP
];

const fn vlc_primaries_to_iso_23001_8_cp(v: VideoColorPrimaries) -> u8 {
    let mut i = 1;
    while i < ISO_23001_8_CP_TABLE.len() {
        if ISO_23001_8_CP_TABLE[i] as u8 == v as u8 {
            return i as u8;
        }
        i += 1;
    }
    2 // ISO_23001_8_CP_UNSPECIFIED
}

const fn vlc_xfer_to_iso_23001_8_tc(v: VideoTransferFunc) -> u8 {
    let mut i = 1;
    while i < ISO_23001_8_TC_TABLE.len() {
        if ISO_23001_8_TC_TABLE[i] as u8 == v as u8 {
            return i as u8;
        }
        i += 1;
    }
    2 // ISO_23001_8_TC_UNSPECIFIED
}

const fn vlc_coeffs_to_iso_23001_8_mc(v: VideoColorSpace) -> u8 {
    let mut i = 1;
    while i < ISO_23001_8_MC_TABLE.len() {
        if ISO_23001_8_MC_TABLE[i] as u8 == v as u8 {
            return i as u8;
        }
        i += 1;
    }
    2 // ISO_23001_8_MC_UNSPECIFIED
}

/// MSB-first bitstream reader matching `vlc_bits.h` semantics for VP9 header parsing.
struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
    total_bits: usize,
    error: bool,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            bit_pos: 0,
            total_bits: data.len().saturating_mul(8),
            error: false,
        }
    }

    fn is_eof(&self) -> bool {
        self.bit_pos >= self.total_bits
    }

    fn has_error(&self) -> bool {
        self.error
    }

    fn skip(&mut self, count: usize) {
        if count == 0 {
            return;
        }
        match self.bit_pos.checked_add(count) {
            Some(next) if next <= self.total_bits => self.bit_pos = next,
            _ => {
                self.bit_pos = self.total_bits;
                self.error = true;
            }
        }
    }

    fn read(&mut self, mut count: u8) -> u32 {
        let mut drop_bits = 0u8;
        if count > 32 {
            drop_bits = count - 32;
            count = 32;
        }
        let mut result = 0u32;
        while count > 0 {
            if self.bit_pos >= self.total_bits {
                self.error = true;
                break;
            }
            let byte_idx = self.bit_pos / 8;
            let bit_off = (self.bit_pos % 8) as u8;
            let avail = 8 - bit_off;
            let take = count.min(avail);
            let shift = avail - take;
            let mask = (1u32 << take) - 1;
            let bits = ((self.data[byte_idx] as u32) >> shift) & mask;
            result = (result << take) | bits;
            self.bit_pos += take as usize;
            count -= take;
        }
        if drop_bits > 0 {
            self.skip(drop_bits as usize);
        }
        result
    }

    fn read1(&mut self) -> u8 {
        self.read(1) as u8
    }
}

fn vp9_parse_frame_sync_code(bs: &mut BitReader<'_>) -> bool {
    bs.read(8) == 0x49 && bs.read(8) == 0x83 && bs.read(8) == 0x42
}

fn vp9_parse_color_config(bs: &mut BitReader<'_>, h: &mut Vp9UncompressedHeader) {
    if h.profile >= 2 {
        h.bit_depth = if bs.read1() != 0 { 12 } else { 10 };
    } else {
        h.bit_depth = 8;
    }
    h.color_space = Vp9ColorSpace::from_u8(bs.read(3) as u8);
    if h.color_space != Vp9ColorSpace::Rgb {
        h.color_range = bs.read1();
        if h.profile == 1 || h.profile == 3 {
            h.subsampling_xy = Vp9SubsamplingXy::from_u8(bs.read(2) as u8);
            bs.skip(1);
        } else {
            h.subsampling_xy = Vp9SubsamplingXy::Yuv420;
        }
    } else {
        h.color_range = 1;
        if h.profile == 1 || h.profile == 3 {
            h.subsampling_xy = Vp9SubsamplingXy::Yuv444;
            bs.skip(1);
        }
    }
}

fn vp9_parse_frame_render_sizes(bs: &mut BitReader<'_>, h: &mut Vp9UncompressedHeader) {
    h.frame_width_minus1 = bs.read(16) as u16;
    h.frame_height_minus1 = bs.read(16) as u16;
    if bs.read1() != 0 {
        h.render_width_minus1 = bs.read(16) as u16;
        h.render_height_minus1 = bs.read(16) as u16;
    } else {
        h.render_width_minus1 = h.frame_width_minus1;
        h.render_height_minus1 = h.frame_height_minus1;
    }
}

/// Parses a VP9 uncompressed header from `p` into `h`.
///
/// Mirrors `vp9_parse_uncompressed_header` from `modules/packetizer/vp9_frame.h`.
pub fn vp9_parse_uncompressed_header(p: &[u8], h: &mut Vp9UncompressedHeader) -> bool {
    let mut bs = BitReader::new(p);
    bs.skip(2); // frame_marker
    let profile_low = bs.read1();
    let profile_high = bs.read1();
    h.profile = profile_low | (profile_high << 1);
    if h.profile == 3 {
        bs.skip(1);
    }
    h.show_existing_frame = bs.read1();
    if h.show_existing_frame != 0 {
        bs.skip(3); // frame_to_show_map_idx
        return !bs.has_error();
    }
    h.frame_type = if bs.read1() == 0 {
        Vp9FrameType::KeyFrame
    } else {
        Vp9FrameType::NonKeyFrame
    };
    h.show_frame = bs.read1();
    let error_resilient_mode = bs.read1();
    if h.frame_type == Vp9FrameType::KeyFrame {
        if !vp9_parse_frame_sync_code(&mut bs) {
            return false;
        }
        vp9_parse_color_config(&mut bs, h);
        vp9_parse_frame_render_sizes(&mut bs, h);
    } else {
        h.intra_only = if h.show_frame == 0 { bs.read1() } else { 0 };
        if error_resilient_mode == 0 {
            bs.skip(2);
        }
        if h.intra_only == 1 {
            if !vp9_parse_frame_sync_code(&mut bs) {
                return false;
            }
            if h.profile > 0 {
                vp9_parse_color_config(&mut bs, h);
            } else {
                h.color_space = Vp9ColorSpace::Bt601;
                h.subsampling_xy = Vp9SubsamplingXy::Yuv420;
                h.bit_depth = 8;
            }
            bs.skip(8);
            vp9_parse_frame_render_sizes(&mut bs, h);
        }
    }
    !(bs.is_eof() || bs.has_error())
}

/// Compares stream configuration fields of two VP9 uncompressed headers.
///
/// Mirrors `vp9_configs_equals` from `modules/packetizer/vp9_frame.h`.
pub fn vp9_configs_equals(a: &Vp9UncompressedHeader, b: &Vp9UncompressedHeader) -> bool {
    a.profile == b.profile
        && a.bit_depth == b.bit_depth
        && a.color_space == b.color_space
        && a.color_range == b.color_range
        && a.subsampling_xy == b.subsampling_xy
        && a.frame_width_minus1 == b.frame_width_minus1
        && a.frame_height_minus1 == b.frame_height_minus1
        && a.render_width_minus1 == b.render_width_minus1
        && a.render_height_minus1 == b.render_height_minus1
}

/// Fills a 12-byte VP9 `vpcC` decoder configuration record.
///
/// Returns `false` if `hdr.subsampling_xy` is `Vp9SubsamplingXy::Yuv440`, which has
/// no mapping in the VP9 Decoder Configuration Record.
///
/// Mirrors `vp9_fill_decoder_config` from `modules/packetizer/vp9_frame.h`.
pub fn vp9_fill_decoder_config(
    hdr: &Vp9UncompressedHeader,
    level: i32,
    chromaloc: VideoChromaLocation,
    dcr: &mut [u8; VP9_DECODER_CONFIG_SIZE],
) -> bool {
    dcr.fill(0);
    dcr[0] = 0x01;
    dcr[4] = hdr.profile;
    dcr[5] = if level > 0 { level as u8 } else { 0 };
    let chroma: u8 = match hdr.subsampling_xy {
        Vp9SubsamplingXy::Yuv440 => return false,
        Vp9SubsamplingXy::Yuv420 => {
            if chromaloc == VideoChromaLocation::Left {
                0
            } else {
                1
            }
        }
        Vp9SubsamplingXy::Yuv422 => 2,
        Vp9SubsamplingXy::Yuv444 => 3,
    };
    dcr[6] = (hdr.bit_depth << 4) | (chroma << 1) | hdr.color_range;
    let entry = &VP9_COLOR_SPACE_TO_VLC[hdr.color_space as usize];
    dcr[7] = vlc_primaries_to_iso_23001_8_cp(entry.prim);
    dcr[8] = vlc_xfer_to_iso_23001_8_tc(entry.xfer);
    dcr[9] = vlc_coeffs_to_iso_23001_8_mc(entry.mc);
    true
}

/// Extracts VLC video colorimetry fields from a parsed VP9 uncompressed header.
///
/// Mirrors `vp9_get_colorimetry` from `modules/packetizer/vp9_frame.h`.
pub fn vp9_get_colorimetry(
    h: &Vp9UncompressedHeader,
    p_primaries: &mut VideoColorPrimaries,
    p_transfer: &mut VideoTransferFunc,
    p_colorspace: &mut VideoColorSpace,
    p_full_range: &mut VideoColorRange,
) {
    let entry = &VP9_COLOR_SPACE_TO_VLC[h.color_space as usize];
    *p_primaries = entry.prim;
    *p_transfer = entry.xfer;
    *p_colorspace = entry.mc;
    *p_full_range = if h.color_range != 0 {
        VideoColorRange::Full
    } else {
        VideoColorRange::Limited
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Helper to pack MSB-first `(value, bit_count)` pairs into bytes.
    fn pack_bits(fields: &[(u32, u8)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cur = 0u8;
        let mut used = 0u8;
        for &(val, bits) in fields {
            for shift in (0..bits).rev() {
                let bit = ((val >> shift) & 1) as u8;
                cur = (cur << 1) | bit;
                used += 1;
                if used == 8 {
                    out.push(cur);
                    cur = 0;
                    used = 0;
                }
            }
        }
        if used > 0 {
            out.push(cur << (8 - used));
        }
        out
    }

    #[test]
    fn parse_profile0_keyframe_header_and_colorimetry() {
        // Profile 0 keyframe:
        // frame_marker=2 (2b), profile_low=0 (1b), profile_high=0 (1b),
        // show_existing=0 (1b), frame_type=0 keyframe (1b), show_frame=1 (1b),
        // error_resilient=0 (1b), sync=0x49 0x83 0x42 (24b),
        // color_space=2 BT_709 (3b), color_range=0 (1b),
        // width_minus1=1919 (16b), height_minus1=1079 (16b), render_flag=0 (1b),
        // plus trailing compressed-header byte so bs_eof is false.
        let mut pkt = pack_bits(&[
            (2, 2),
            (0, 1),
            (0, 1),
            (0, 1),
            (0, 1),
            (1, 1),
            (0, 1),
            (0x49, 8),
            (0x83, 8),
            (0x42, 8),
            (2, 3),
            (0, 1),
            (1919, 16),
            (1079, 16),
            (0, 1),
        ]);
        pkt.push(0xAA);

        let hdr = Vp9UncompressedHeader::parse(&pkt).expect("valid keyframe header");
        assert_eq!(hdr.profile, 0);
        assert_eq!(hdr.frame_type, VP9_KEY_FRAME);
        assert_eq!(hdr.bit_depth, 8);
        assert_eq!(hdr.color_space, VP9_CS_BT_709);
        assert_eq!(hdr.color_range, 0);
        assert_eq!(hdr.subsampling_xy, VP9_YUV_420);
        assert_eq!(hdr.frame_width(), 1920);
        assert_eq!(hdr.frame_height(), 1080);
        assert_eq!(hdr.render_width(), 1920);
        assert_eq!(hdr.render_height(), 1080);

        let col = hdr.colorimetry();
        assert_eq!(col.primaries, VideoColorPrimaries::Bt709);
        assert_eq!(col.transfer, VideoTransferFunc::Bt709);
        assert_eq!(col.colorspace, VideoColorSpace::Bt709);
        assert_eq!(col.full_range, VideoColorRange::Limited);
    }

    #[test]
    fn parse_show_existing_frame_and_reject_bad_sync() {
        // show_existing_frame = 1 (profile 0): 2+1+1+1+3 = 8 bits -> 1 byte is valid
        let show_pkt = pack_bits(&[(2, 2), (0, 1), (0, 1), (1, 1), (5, 3)]);
        let mut hdr = Vp9UncompressedHeader::default();
        assert!(vp9_parse_uncompressed_header(&show_pkt, &mut hdr));
        assert_eq!(hdr.show_existing_frame, 1);

        // Keyframe with invalid sync code must fail
        let bad_sync = pack_bits(&[
            (2, 2),
            (0, 1),
            (0, 1),
            (0, 1),
            (0, 1),
            (1, 1),
            (0, 1),
            (0x00, 8),
            (0x83, 8),
            (0x42, 8),
            (0, 8),
        ]);
        assert!(!vp9_parse_uncompressed_header(&bad_sync, &mut hdr));
    }

    #[test]
    fn decoder_config_record_and_equality() {
        let mut hdr = Vp9UncompressedHeader {
            profile: 2,
            bit_depth: 10,
            color_space: VP9_CS_BT_2020,
            color_range: 1,
            subsampling_xy: VP9_YUV_420,
            frame_width_minus1: 3839,
            frame_height_minus1: 2159,
            render_width_minus1: 3839,
            render_height_minus1: 2159,
            ..Default::default()
        };

        let mut dcr = [0u8; VP9_DECODER_CONFIG_SIZE];
        assert!(vp9_fill_decoder_config(
            &hdr,
            51,
            VideoChromaLocation::Left,
            &mut dcr
        ));
        assert_eq!(dcr[0], 0x01);
        assert_eq!(dcr[4], 2);
        assert_eq!(dcr[5], 51);
        assert_eq!(dcr[6], (10 << 4) | 1);
        assert_eq!(dcr[7], 9); // ISO 23001-8 CP BT.2020
        assert_eq!(dcr[8], 1); // ISO 23001-8 TC BT.709 (mapped via TRANSFER_FUNC_BT2020)
        assert_eq!(dcr[9], 9); // ISO 23001-8 MC BT.2020 NCL

        let mut other = hdr;
        other.frame_type = VP9_NON_KEY_FRAME;
        assert!(vp9_configs_equals(&hdr, &other));
        other.render_width_minus1 = 1919;
        assert!(!vp9_configs_equals(&hdr, &other));

        hdr.subsampling_xy = VP9_YUV_440;
        assert!(!vp9_fill_decoder_config(
            &hdr,
            51,
            VideoChromaLocation::Center,
            &mut dcr
        ));
    }

    #[test]
    fn parse_profile3_intra_only_with_render_size() {
        // Profile 3 (low=1, high=1) + reserved 0 (1b), show_existing=0 (1b),
        // frame_type=1 non-key (1b), show_frame=0 (1b), error_resilient=1 (1b),
        // intra_only=1 (1b), sync=0x49 0x83 0x42 (24b),
        // bit_depth_12=1 (1b), color_space=5 BT_2020 (3b), color_range=1 (1b),
        // subsampling_xy=2 YUV_422 (2b), reserved=0 (1b),
        // refresh_frame_flags=0xFF (8b),
        // frame=639x479 (32b), render_flag=1 (1b), render=1279x719 (32b),
        // plus 1 trailing byte.
        let mut pkt = pack_bits(&[
            (2, 2),
            (1, 1),
            (1, 1),
            (0, 1),
            (0, 1),
            (1, 1),
            (0, 1),
            (1, 1),
            (1, 1),
            (0x49, 8),
            (0x83, 8),
            (0x42, 8),
            (1, 1),
            (5, 3),
            (1, 1),
            (2, 2),
            (0, 1),
            (0xFF, 8),
            (639, 16),
            (479, 16),
            (1, 1),
            (1279, 16),
            (719, 16),
        ]);
        pkt.push(0x01);

        let hdr = Vp9UncompressedHeader::parse(&pkt).expect("valid intra-only header");
        assert_eq!(hdr.profile, 3);
        assert_eq!(hdr.frame_type, VP9_NON_KEY_FRAME);
        assert_eq!(hdr.intra_only, 1);
        assert_eq!(hdr.bit_depth, 12);
        assert_eq!(hdr.color_space, VP9_CS_BT_2020);
        assert_eq!(hdr.color_range, 1);
        assert_eq!(hdr.subsampling_xy, VP9_YUV_422);
        assert_eq!(hdr.frame_width(), 640);
        assert_eq!(hdr.frame_height(), 480);
        assert_eq!(hdr.render_width(), 1280);
        assert_eq!(hdr.render_height(), 720);
    }
}
