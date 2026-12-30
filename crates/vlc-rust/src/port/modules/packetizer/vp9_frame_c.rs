//! Pure-Rust port of `videolan/vlc` `modules/packetizer/vp9_frame.c`
//! (with associated definitions from `modules/packetizer/vp9_frame.h`,
//! `modules/packetizer/iso_color_tables.h`, `include/vlc_es.h`, and `include/vlc_bits.h`).
//!
//! Copyright (C) 2023-2026 VideoLabs, VLC authors and VideoLAN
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
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

#![allow(non_camel_case_types, non_upper_case_globals, dead_code)]

use crate::prelude::*;

/// Size in bytes of the VP9 decoder configuration record (`VP9_DECODER_CONFIG_SIZE`).
pub const VP9_DECODER_CONFIG_SIZE: usize = 12;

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

impl VideoColorPrimaries {
    pub const SRGB: Self = Self::Bt709;
    pub const SMTPE_170: Self = Self::Bt601_525;
    pub const SMTPE_240: Self = Self::Bt601_525;
    pub const SMTPE_RP145: Self = Self::Bt601_525;
    pub const EBU_3213: Self = Self::Bt601_625;
    pub const BT470_BG: Self = Self::Bt601_625;
    pub const BT470_M: Self = Self::Fcc1953;
}

pub type video_color_primaries_t = VideoColorPrimaries;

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

impl VideoTransferFunc {
    pub const BT2020: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt709;
    pub const SMPTE_274: Self = Self::Bt709;
    pub const SMPTE_293: Self = Self::Bt709;
    pub const SMPTE_296: Self = Self::Bt709;
    pub const ARIB_B67: Self = Self::Hlg;
}

pub type video_transfer_func_t = VideoTransferFunc;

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

impl VideoColorSpace {
    pub const SRGB: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt601;
    pub const SMPTE_240: Self = Self::Bt601;
}

pub type video_color_space_t = VideoColorSpace;

/// Video chroma sample location (`video_chroma_location_t` from `include/vlc_es.h`).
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

pub type video_chroma_location_t = VideoChromaLocation;

/// Video color range (`video_color_range_t` from `include/vlc_es.h`).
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

pub type video_color_range_t = VideoColorRange;

/// ISO/IEC 23001-8:2016 Color Primaries (`enum iso_23001_8_cp`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Iso23001_8Cp {
    Bt709 = 1,
    Unspecified = 2,
    Reserved0 = 3,
    Bt470M = 4,
    Bt470BG = 5,
    Bt601 = 6,
    Smpte240 = 7,
    GenericFilm = 8,
    Bt2020 = 9,
    Xyz = 10,
    Smpte431 = 11,
    Smpte432 = 12,
    Ebu3213 = 22,
}

const ISO_23001_8_CP_TO_VLC_PRIMARIES_TABLE: [VideoColorPrimaries; 13] = [
    VideoColorPrimaries::Undef,     // 0
    VideoColorPrimaries::Bt709,     // 1: ISO_23001_8_CP_BT_709
    VideoColorPrimaries::Undef,     // 2: ISO_23001_8_CP_UNSPECIFIED
    VideoColorPrimaries::Undef,     // 3: ISO_23001_8_CP_RESERVED0
    VideoColorPrimaries::BT470_M,   // 4: ISO_23001_8_CP_BT_470_M
    VideoColorPrimaries::BT470_BG,  // 5: ISO_23001_8_CP_BT_470_B_G
    VideoColorPrimaries::SMTPE_170, // 6: ISO_23001_8_CP_BT_601
    VideoColorPrimaries::SMTPE_240, // 7: ISO_23001_8_CP_SMPTE_240
    VideoColorPrimaries::Undef,     // 8: ISO_23001_8_CP_GENERIC_FILM
    VideoColorPrimaries::Bt2020,    // 9: ISO_23001_8_CP_BT_2020
    VideoColorPrimaries::Undef,     // 10: ISO_23001_8_CP_XYZ
    VideoColorPrimaries::Undef,     // 11: ISO_23001_8_CP_SMPTE_431
    VideoColorPrimaries::DciP3,     // 12: ISO_23001_8_CP_SMPTE_432
];

/// Converts VLC color primaries to ISO/IEC 23001-8 codepoint (`vlc_primaries_to_iso_23001_8_cp`).
pub fn vlc_primaries_to_iso_23001_8_cp(v: VideoColorPrimaries) -> u8 {
    for (i, &entry) in ISO_23001_8_CP_TO_VLC_PRIMARIES_TABLE.iter().enumerate().skip(1) {
        if entry == v {
            return i as u8;
        }
    }
    if v == VideoColorPrimaries::EBU_3213 {
        Iso23001_8Cp::Ebu3213 as u8
    } else {
        Iso23001_8Cp::Unspecified as u8
    }
}

/// ISO/IEC 23001-8:2016 Transfer Characteristics (`enum iso_23001_8_tc`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Iso23001_8Tc {
    Reserved0 = 0,
    Bt709 = 1,
    Unspecified = 2,
    Reserved3 = 3,
    Bt470M = 4,
    Bt470BG = 5,
    Bt601 = 6,
    Smpte240 = 7,
    Linear = 8,
    Log100 = 9,
    Log100Sqrt10 = 10,
    Iec61966 = 11,
    Bt1361 = 12,
    Srgb = 13,
    Bt2020_10Bit = 14,
    Bt2020_12Bit = 15,
    Smpte2084 = 16,
    Smpte428 = 17,
    Hlg = 18,
}

const ISO_23001_8_TC_TO_VLC_XFER_TABLE: [VideoTransferFunc; 19] = [
    VideoTransferFunc::Undef,       // 0: ISO_23001_8_TC_RESERVED_0
    VideoTransferFunc::Bt709,       // 1: ISO_23001_8_TC_BT_709
    VideoTransferFunc::Undef,       // 2: ISO_23001_8_TC_UNSPECIFIED
    VideoTransferFunc::Undef,       // 3: ISO_23001_8_TC_RESERVED_3
    VideoTransferFunc::Bt470M,      // 4: ISO_23001_8_TC_BT_470_M
    VideoTransferFunc::Bt470Bg,     // 5: ISO_23001_8_TC_BT_470_B_G
    VideoTransferFunc::Bt709,       // 6: ISO_23001_8_TC_BT_601
    VideoTransferFunc::Smpte240,    // 7: ISO_23001_8_TC_SMPTE_240
    VideoTransferFunc::Linear,      // 8: ISO_23001_8_TC_LINEAR
    VideoTransferFunc::Undef,       // 9: ISO_23001_8_TC_LOG_100
    VideoTransferFunc::Undef,       // 10: ISO_23001_8_TC_LOG_100_SQRT10
    VideoTransferFunc::Undef,       // 11: ISO_23001_8_TC_IEC_61966
    VideoTransferFunc::Undef,       // 12: ISO_23001_8_TC_BT_1361
    VideoTransferFunc::Srgb,        // 13: ISO_23001_8_TC_SRGB
    VideoTransferFunc::BT2020,      // 14: ISO_23001_8_TC_BT_2020_10_BIT
    VideoTransferFunc::BT2020,      // 15: ISO_23001_8_TC_BT_2020_12_BIT
    VideoTransferFunc::SmpteSt2084, // 16: ISO_23001_8_TC_SMPTE_2084
    VideoTransferFunc::Undef,       // 17: ISO_23001_8_TC_SMPTE_428
    VideoTransferFunc::Hlg,         // 18: ISO_23001_8_TC_HLG
];

/// Converts VLC transfer function to ISO/IEC 23001-8 codepoint (`vlc_xfer_to_iso_23001_8_tc`).
pub fn vlc_xfer_to_iso_23001_8_tc(v: VideoTransferFunc) -> u8 {
    for (i, &entry) in ISO_23001_8_TC_TO_VLC_XFER_TABLE.iter().enumerate().skip(1) {
        if entry == v {
            return i as u8;
        }
    }
    Iso23001_8Tc::Unspecified as u8
}

/// ISO/IEC 23001-8:2016 Matrix Coefficients (`enum iso_23001_8_mc`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Iso23001_8Mc {
    Identity = 0,
    Bt709 = 1,
    Unspecified = 2,
    Reserved3 = 3,
    Fcc = 4,
    Bt470BG = 5,
    Bt601 = 6,
    Smpte240 = 7,
    SmpteYcgco = 8,
    Bt2020Ncl = 9,
    Bt2020Cl = 10,
    Smpte2085 = 11,
    ChromatNcl = 12,
    ChromatCl = 13,
    Ictcp = 14,
}

const ISO_23001_8_MC_TO_VLC_COEFFS_TABLE: [VideoColorSpace; 15] = [
    VideoColorSpace::Undef,  // 0: ISO_23001_8_MC_IDENTITY
    VideoColorSpace::Bt709,  // 1: ISO_23001_8_MC_BT_709
    VideoColorSpace::Undef,  // 2: ISO_23001_8_MC_UNSPECIFIED
    VideoColorSpace::Undef,  // 3: ISO_23001_8_MC_RESERVED_3
    VideoColorSpace::Undef,  // 4: ISO_23001_8_MC_FCC
    VideoColorSpace::Bt601,  // 5: ISO_23001_8_MC_BT_470_B_G
    VideoColorSpace::Bt601,  // 6: ISO_23001_8_MC_BT_601
    VideoColorSpace::Undef,  // 7: ISO_23001_8_MC_SMPTE_240
    VideoColorSpace::Undef,  // 8: ISO_23001_8_MC_SMPTE_YCGCO
    VideoColorSpace::Bt2020, // 9: ISO_23001_8_MC_BT_2020_NCL
    VideoColorSpace::Bt2020, // 10: ISO_23001_8_MC_BT_2020_CL
    VideoColorSpace::Undef,  // 11: ISO_23001_8_MC_SMPTE_2085
    VideoColorSpace::Undef,  // 12: ISO_23001_8_MC_CHROMAT_NCL
    VideoColorSpace::Undef,  // 13: ISO_23001_8_MC_CHROMAT_CL
    VideoColorSpace::Undef,  // 14: ISO_23001_8_MC_ICTCP
];

/// Converts VLC color space to ISO/IEC 23001-8 matrix coefficient codepoint (`vlc_coeffs_to_iso_23001_8_mc`).
pub fn vlc_coeffs_to_iso_23001_8_mc(v: VideoColorSpace) -> u8 {
    for (i, &entry) in ISO_23001_8_MC_TO_VLC_COEFFS_TABLE.iter().enumerate().skip(1) {
        if entry == v {
            return i as u8;
        }
    }
    Iso23001_8Mc::Unspecified as u8
}

/// VP9 frame type (`VP9_KEY_FRAME`, `VP9_NON_KEY_FRAME`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Vp9FrameType {
    #[default]
    KeyFrame = 0,
    NonKeyFrame = 1,
}

impl Vp9FrameType {
    pub const VP9_KEY_FRAME: Self = Self::KeyFrame;
    pub const VP9_NON_KEY_FRAME: Self = Self::NonKeyFrame;

    #[inline]
    pub const fn from_u32(v: u32) -> Self {
        if v == 0 {
            Self::KeyFrame
        } else {
            Self::NonKeyFrame
        }
    }
}

/// VP9 color space values (3-bit field in VP9 uncompressed header).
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
    pub const VP9_CS_UNKNOWN: Self = Self::Unknown;
    pub const VP9_CS_BT_601: Self = Self::Bt601;
    pub const VP9_CS_BT_709: Self = Self::Bt709;
    pub const VP9_CS_SMPTE_170: Self = Self::Smpte170;
    pub const VP9_CS_SMPTE_240: Self = Self::Smpte240;
    pub const VP9_CS_BT_2020: Self = Self::Bt2020;
    pub const VP9_CS_RESERVED: Self = Self::Reserved;
    pub const VP9_CS_RGB: Self = Self::Rgb;

    #[inline]
    pub const fn from_u32(v: u32) -> Self {
        match v & 0x07 {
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

/// VP9 chroma subsampling (`(subsampling_x << 1) | subsampling_y`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Vp9SubsamplingXy {
    #[default]
    Yuv444 = 0,
    Yuv440 = 1,
    Yuv422 = 2,
    Yuv420 = 3,
}

impl Vp9SubsamplingXy {
    pub const VP9_YUV_444: Self = Self::Yuv444;
    pub const VP9_YUV_440: Self = Self::Yuv440;
    pub const VP9_YUV_422: Self = Self::Yuv422;
    pub const VP9_YUV_420: Self = Self::Yuv420;

    #[inline]
    pub const fn from_u32(v: u32) -> Self {
        match v & 0x03 {
            0 => Self::Yuv444,
            1 => Self::Yuv440,
            2 => Self::Yuv422,
            _ => Self::Yuv420,
        }
    }
}

/// Parsed VP9 uncompressed frame header (`struct vp9_uncompressed_header`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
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

pub type vp9_uncompressed_header = Vp9UncompressedHeader;

#[derive(Copy, Clone)]
struct Vp9ColorSpaceMapping {
    prim: VideoColorPrimaries,
    xfer: VideoTransferFunc,
    mc: VideoColorSpace,
}

static VP9COLOR_SPACE_TOVLC: [Vp9ColorSpaceMapping; 8] = [
    Vp9ColorSpaceMapping {
        prim: VideoColorPrimaries::Undef,
        xfer: VideoTransferFunc::Undef,
        mc: VideoColorSpace::Undef,
    },
    Vp9ColorSpaceMapping {
        prim: VideoColorPrimaries::Bt601_525,
        xfer: VideoTransferFunc::Bt709,
        mc: VideoColorSpace::Bt601,
    },
    Vp9ColorSpaceMapping {
        prim: VideoColorPrimaries::Bt709,
        xfer: VideoTransferFunc::Bt709,
        mc: VideoColorSpace::Bt709,
    },
    Vp9ColorSpaceMapping {
        prim: VideoColorPrimaries::SMTPE_170,
        xfer: VideoTransferFunc::SMPTE_170,
        mc: VideoColorSpace::SMPTE_170,
    },
    Vp9ColorSpaceMapping {
        prim: VideoColorPrimaries::SMTPE_240,
        xfer: VideoTransferFunc::Smpte240,
        mc: VideoColorSpace::SMPTE_240,
    },
    Vp9ColorSpaceMapping {
        prim: VideoColorPrimaries::Bt2020,
        xfer: VideoTransferFunc::BT2020,
        mc: VideoColorSpace::Bt2020,
    },
    Vp9ColorSpaceMapping {
        prim: VideoColorPrimaries::Undef,
        xfer: VideoTransferFunc::Undef,
        mc: VideoColorSpace::Undef,
    },
    Vp9ColorSpaceMapping {
        prim: VideoColorPrimaries::SRGB,
        xfer: VideoTransferFunc::Srgb,
        mc: VideoColorSpace::SRGB,
    },
];

/// Safe pure-Rust bitstream reader matching VLC's `bs_t` (`include/vlc_bits.h`).
struct Bitstream<'a> {
    data: &'a [u8],
    byte_idx: Option<usize>,
    i_left: u8,
    b_error: bool,
}

impl<'a> Bitstream<'a> {
    #[inline]
    fn init(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_idx: None,
            i_left: 0,
            b_error: false,
        }
    }

    #[inline]
    fn refill(&mut self) -> i32 {
        if self.i_left == 0 {
            let next = match self.byte_idx {
                None => 0,
                Some(idx) => {
                    if idx >= self.data.len() {
                        return -1;
                    }
                    idx + 1
                }
            };
            self.byte_idx = Some(next);
            if next < self.data.len() {
                self.i_left = 8;
            }
        }
        if self.i_left > 0 { 0 } else { 1 }
    }

    #[inline]
    fn error(&self) -> bool {
        self.b_error
    }

    #[inline]
    fn eof(&mut self) -> bool {
        self.refill() != 0
    }

    #[inline]
    fn current_byte(&self) -> u8 {
        match self.byte_idx {
            Some(idx) if idx < self.data.len() => self.data[idx],
            _ => 0,
        }
    }

    #[inline]
    fn skip(&mut self, mut i_count: usize) {
        if i_count == 0 {
            return;
        }
        if self.refill() != 0 {
            self.b_error = true;
            return;
        }
        if i_count > self.i_left as usize {
            i_count -= self.i_left as usize;
            self.i_left = 0;
            let bytes = i_count / 8;
            if bytes > 0 {
                let cur = self.byte_idx.unwrap_or(0);
                if cur >= self.data.len() || (self.data.len() - cur) < bytes {
                    self.byte_idx = Some(self.data.len());
                    self.b_error = true;
                    return;
                }
                self.byte_idx = Some(cur + bytes);
            }
            let rem = (i_count % 8) as u8;
            if rem > 0 {
                if self.refill() == 0 {
                    self.i_left = 8 - rem;
                } else {
                    self.b_error = true;
                }
            }
        } else {
            self.i_left -= i_count as u8;
        }
    }

    #[inline]
    fn read(&mut self, mut i_count: u8) -> u32 {
        let mut i_drop: u8 = 0;
        let mut i_result: u32 = 0;

        if i_count > 32 {
            i_drop = i_count - 32;
            i_count = 32;
        }

        while i_count > 0 {
            if self.refill() != 0 {
                self.b_error = true;
                break;
            }

            let cur_byte = self.current_byte() as u32;
            if self.i_left > i_count {
                let mask = ((1u64 << i_count) - 1) as u32;
                let i_shr = self.i_left - i_count;
                i_result |= (cur_byte >> i_shr) & mask;
                self.i_left -= i_count;
                break;
            } else {
                let mask = ((1u64 << self.i_left) - 1) as u32;
                let i_shr = i_count - self.i_left;
                if i_shr >= 32 {
                    i_result = 0;
                } else {
                    i_result |= (cur_byte & mask) << i_shr;
                }
                i_count -= self.i_left;
                self.i_left = 0;
            }
        }

        if i_drop > 0 {
            self.skip(i_drop as usize);
        }

        i_result
    }

    #[inline]
    fn read1(&mut self) -> u32 {
        if self.refill() != 0 {
            self.b_error = true;
            return 0;
        }
        self.i_left -= 1;
        ((self.current_byte() >> self.i_left) & 0x01) as u32
    }
}

/// Checks whether two VP9 uncompressed headers have equal stream configuration parameters.
pub fn vp9_configs_equals(
    a: &Vp9UncompressedHeader,
    b: &Vp9UncompressedHeader,
) -> bool {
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

/// Populates a 12-byte VP9 decoder configuration record (`vpcC` box payload).
///
/// Returns `false` if `hdr.subsampling_xy == Vp9SubsamplingXy::Yuv440` since
/// there is no mapping from YUV 4:4:0 to the VP9 decoder configuration record.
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
    /* There is no mapping from YUV440 to DCR */
    let chroma: u8 = if hdr.subsampling_xy == Vp9SubsamplingXy::Yuv440 {
        return false;
    } else if hdr.subsampling_xy == Vp9SubsamplingXy::Yuv420 {
        if chromaloc == VideoChromaLocation::Left { 0 } else { 1 }
    } else if hdr.subsampling_xy == Vp9SubsamplingXy::Yuv422 {
        2
    } else {
        3
    };
    dcr[6] = hdr.bit_depth.wrapping_shl(4) | (chroma << 1) | hdr.color_range;
    let cs = &VP9COLOR_SPACE_TOVLC[hdr.color_space as usize];
    dcr[7] = vlc_primaries_to_iso_23001_8_cp(cs.prim);
    dcr[8] = vlc_xfer_to_iso_23001_8_tc(cs.xfer);
    dcr[9] = vlc_coeffs_to_iso_23001_8_mc(cs.mc);
    true
}

/// Extracts VLC colorimetry values corresponding to a VP9 uncompressed header.
pub fn vp9_get_colorimetry(
    h: &Vp9UncompressedHeader,
    p_primaries: &mut VideoColorPrimaries,
    p_transfer: &mut VideoTransferFunc,
    p_colorspace: &mut VideoColorSpace,
    p_full_range: &mut VideoColorRange,
) {
    let cs = &VP9COLOR_SPACE_TOVLC[h.color_space as usize];
    *p_primaries = cs.prim;
    *p_transfer = cs.xfer;
    *p_colorspace = cs.mc;
    *p_full_range = if h.color_range != 0 {
        VideoColorRange::Full
    } else {
        VideoColorRange::Limited
    };
}

fn vp9_parse_frame_sync_code(bs: &mut Bitstream<'_>) -> bool {
    bs.read(8) == 0x49 && bs.read(8) == 0x83 && bs.read(8) == 0x42
}

fn vp9_parse_color_config(bs: &mut Bitstream<'_>, h: &mut Vp9UncompressedHeader) {
    if h.profile >= 2 {
        h.bit_depth = if bs.read1() != 0 { 12 } else { 10 };
    } else {
        h.bit_depth = 8;
    }
    h.color_space = Vp9ColorSpace::from_u32(bs.read(3));
    if h.color_space != Vp9ColorSpace::Rgb {
        h.color_range = bs.read1() as u8;
        if h.profile == 1 || h.profile == 3 {
            h.subsampling_xy = Vp9SubsamplingXy::from_u32(bs.read(2));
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

fn vp9_parse_frame_render_sizes(bs: &mut Bitstream<'_>, h: &mut Vp9UncompressedHeader) {
    /* frame size */
    h.frame_width_minus1 = bs.read(16) as u16;
    h.frame_height_minus1 = bs.read(16) as u16;
    /* render size */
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
/// Returns `true` on success, or `false` if the sync code is invalid or the
/// bitstream is truncated/malformed.
pub fn vp9_parse_uncompressed_header(p: &[u8], h: &mut Vp9UncompressedHeader) -> bool {
    let mut bs = Bitstream::init(p);
    bs.skip(2);
    h.profile = (bs.read1() | (bs.read1() << 1)) as u8;
    if h.profile == 3 {
        bs.skip(1);
    }
    h.show_existing_frame = bs.read1() as u8;
    if h.show_existing_frame != 0 {
        bs.skip(3); /* frame to show idx */
        return !bs.error();
    }
    h.frame_type = Vp9FrameType::from_u32(bs.read1());
    h.show_frame = bs.read1() as u8;
    let error_resilient_mode = bs.read(1) as u8;
    if h.frame_type == Vp9FrameType::KeyFrame {
        if !vp9_parse_frame_sync_code(&mut bs) {
            return false;
        }
        vp9_parse_color_config(&mut bs, h);
        vp9_parse_frame_render_sizes(&mut bs, h);
    } else {
        if h.show_frame == 0 {
            h.intra_only = bs.read1() as u8;
        } else {
            h.intra_only = 0;
        }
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
    !(bs.eof() || bs.error())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack_bits(bits: &[(u32, u8)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cur: u8 = 0;
        let mut used: u8 = 0;
        for &(val, count) in bits {
            for i in (0..count).rev() {
                let bit = ((val >> i) & 1) as u8;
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
    fn parse_key_frame_profile0_with_render_size() {
        // Profile 0 key frame:
        // frame_marker(2)=2, profile_low(1)=0, profile_high(1)=0,
        // show_existing_frame(1)=0, frame_type(1)=0 (key), show_frame(1)=1,
        // error_resilient(1)=0,
        // sync(24)=0x49 0x83 0x42,
        // color_space(3)=2 (BT_709), color_range(1)=0 (limited),
        // frame_width_minus1(16)=1919, frame_height_minus1(16)=1079,
        // render_and_frame_size_different(1)=1,
        // render_width_minus1(16)=1279, render_height_minus1(16)=719,
        // trailing byte so bs_eof() is false.
        let mut data = pack_bits(&[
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
            (1, 1),
            (1279, 16),
            (719, 16),
        ]);
        data.push(0x00);

        let mut hdr = Vp9UncompressedHeader::default();
        assert!(vp9_parse_uncompressed_header(&data, &mut hdr));
        assert_eq!(hdr.profile, 0);
        assert_eq!(hdr.show_existing_frame, 0);
        assert_eq!(hdr.frame_type, Vp9FrameType::KeyFrame);
        assert_eq!(hdr.show_frame, 1);
        assert_eq!(hdr.bit_depth, 8);
        assert_eq!(hdr.color_space, Vp9ColorSpace::Bt709);
        assert_eq!(hdr.color_range, 0);
        assert_eq!(hdr.subsampling_xy, Vp9SubsamplingXy::Yuv420);
        assert_eq!(hdr.frame_width_minus1, 1919);
        assert_eq!(hdr.frame_height_minus1, 1079);
        assert_eq!(hdr.render_width_minus1, 1279);
        assert_eq!(hdr.render_height_minus1, 719);

        let mut prim = VideoColorPrimaries::Undef;
        let mut xfer = VideoTransferFunc::Undef;
        let mut mc = VideoColorSpace::Undef;
        let mut range = VideoColorRange::Undef;
        vp9_get_colorimetry(&hdr, &mut prim, &mut xfer, &mut mc, &mut range);
        assert_eq!(prim, VideoColorPrimaries::Bt709);
        assert_eq!(xfer, VideoTransferFunc::Bt709);
        assert_eq!(mc, VideoColorSpace::Bt709);
        assert_eq!(range, VideoColorRange::Limited);
    }

    #[test]
    fn parse_show_existing_frame_and_invalid_sync() {
        // 1-byte show_existing_frame:
        // frame_marker(2)=2, prof_low(1)=0, prof_high(1)=0,
        // show_existing(1)=1, idx(3)=5 -> exact 8 bits.
        let show_existing = pack_bits(&[(2, 2), (0, 1), (0, 1), (1, 1), (5, 3)]);
        let mut hdr = Vp9UncompressedHeader::default();
        assert!(vp9_parse_uncompressed_header(&show_existing, &mut hdr));
        assert_eq!(hdr.profile, 0);
        assert_eq!(hdr.show_existing_frame, 1);

        // Key frame with bad sync code must fail.
        let bad_sync = pack_bits(&[
            (2, 2),
            (0, 1),
            (0, 1),
            (0, 1),
            (0, 1),
            (1, 1),
            (0, 1),
            (0x49, 8),
            (0x83, 8),
            (0x43, 8),
            (0, 8),
        ]);
        let mut hdr_bad = Vp9UncompressedHeader::default();
        assert!(!vp9_parse_uncompressed_header(&bad_sync, &mut hdr_bad));

        // Empty input must fail.
        assert!(!vp9_parse_uncompressed_header(&[], &mut hdr_bad));
    }

    #[test]
    fn decoder_config_and_equality() {
        let mut hdr = Vp9UncompressedHeader {
            profile: 2,
            bit_depth: 10,
            color_space: Vp9ColorSpace::Bt2020,
            color_range: 1,
            subsampling_xy: Vp9SubsamplingXy::Yuv420,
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
            &mut dcr,
        ));
        assert_eq!(dcr[0], 0x01);
        assert_eq!(dcr[4], 2);
        assert_eq!(dcr[5], 51);
        // bit_depth=10 (0xA0) | chroma=0 (left 4:2:0) | range=1 => 0xA1
        assert_eq!(dcr[6], 0xA1);
        // ISO 23001-8 BT.2020 primaries=9, BT.709/BT.2020 transfer=1, BT.2020 NCL mc=9
        assert_eq!(dcr[7], Iso23001_8Cp::Bt2020 as u8);
        assert_eq!(dcr[8], Iso23001_8Tc::Bt709 as u8);
        assert_eq!(dcr[9], Iso23001_8Mc::Bt2020Ncl as u8);

        // YUV 4:4:0 has no DCR mapping and must return false.
        hdr.subsampling_xy = Vp9SubsamplingXy::Yuv440;
        assert!(!vp9_fill_decoder_config(
            &hdr,
            -1,
            VideoChromaLocation::Center,
            &mut dcr,
        ));
        assert_eq!(dcr[5], 0);

        let mut other = hdr;
        assert!(vp9_configs_equals(&hdr, &other));
        other.render_width_minus1 = 1919;
        assert!(!vp9_configs_equals(&hdr, &other));
    }

    #[test]
    fn parse_profile3_intra_only_rgb_frame() {
        // Profile 3: prof_low=1, prof_high=1, reserved_zero(1)=0,
        // show_existing(1)=0, frame_type(1)=1 (non-key), show_frame(1)=0,
        // error_resilient(1)=0, intra_only(1)=1, reset_frame_context(2)=0,
        // sync(24)=0x49 0x83 0x42,
        // ten_or_twelve_bit(1)=1 (12-bit), color_space(3)=7 (RGB),
        // reserved_zero(1)=0 (for profile 3 + RGB),
        // refresh_frame_flags(8)=0xFF,
        // frame_width_minus1(16)=639, frame_height_minus1(16)=479,
        // render_diff(1)=0, plus 1 trailing byte so bs_eof() is false.
        let mut data = pack_bits(&[
            (2, 2),
            (1, 1),
            (1, 1),
            (0, 1),
            (0, 1),
            (1, 1),
            (0, 1),
            (0, 1),
            (1, 1),
            (0, 2),
            (0x49, 8),
            (0x83, 8),
            (0x42, 8),
            (1, 1),
            (7, 3),
            (0, 1),
            (0xFF, 8),
            (639, 16),
            (479, 16),
            (0, 1),
        ]);
        data.push(0x00);

        let mut hdr = Vp9UncompressedHeader::default();
        assert!(vp9_parse_uncompressed_header(&data, &mut hdr));
        assert_eq!(hdr.profile, 3);
        assert_eq!(hdr.frame_type, Vp9FrameType::NonKeyFrame);
        assert_eq!(hdr.intra_only, 1);
        assert_eq!(hdr.bit_depth, 12);
        assert_eq!(hdr.color_space, Vp9ColorSpace::Rgb);
        assert_eq!(hdr.color_range, 1);
        assert_eq!(hdr.subsampling_xy, Vp9SubsamplingXy::Yuv444);
        assert_eq!(hdr.frame_width_minus1, 639);
        assert_eq!(hdr.frame_height_minus1, 479);
        assert_eq!(hdr.render_width_minus1, 639);
        assert_eq!(hdr.render_height_minus1, 479);
    }
}
