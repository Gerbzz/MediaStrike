//! Pure-Rust port of VideoLAN VLC `modules/packetizer/hevc_nal.c`
//! (with accompanying definitions from `modules/packetizer/hevc_nal.h`,
//! `h26x_nal_common.h`, `hxxx_ep3b.h`, `hxxx_nal.h`, `iso_color_tables.h`,
//! and `vlc_bits.h`).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` (`modules/packetizer/hevc_nal.c`, ~1676 LOC)
//! - Copyright © 2010-2014 VideoLAN (Authors: Thomas Guillem <thomas.guillem@gmail.com>)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

#![allow(dead_code)]
#![allow(unused_imports)]

use crate::prelude::*;

// ============================================================================
// Constants & Identifiers (`hevc_nal.h` / `hevc_nal.c`)
// ============================================================================

pub const HEVC_VPS_ID_MAX: u8 = 15;
pub const HEVC_SPS_ID_MAX: u8 = 15;
pub const HEVC_PPS_ID_MAX: u8 = 63;
pub const HEVC_MAX_NUM_VPS: usize = HEVC_VPS_ID_MAX as usize + 1;
pub const HEVC_MAX_NUM_SPS: usize = HEVC_SPS_ID_MAX as usize + 1;
pub const HEVC_MAX_NUM_PPS: usize = HEVC_PPS_ID_MAX as usize + 1;

pub const HEVC_MAX_SUBLAYERS: usize = 8;
pub const HEVC_MAX_SHORT_TERM_REF_PIC_SET: usize = 65;
pub const HEVC_MAX_LONG_TERM_REF_PIC_SET: usize = 33;

pub const HEVC_MIN_HVCC_SIZE: usize = 23;
pub const HEVC_INDICATION_SHIFT: u32 = 8;

pub const HEVC_DCR_VPS_COUNT: usize = HEVC_VPS_ID_MAX as usize + 1;
pub const HEVC_DCR_SPS_COUNT: usize = HEVC_SPS_ID_MAX as usize + 1;
pub const HEVC_DCR_PPS_COUNT: usize = HEVC_PPS_ID_MAX as usize + 1;
pub const HEVC_DCR_SEI_COUNT: usize = 16;

pub const ANNEXB_STARTCODE4: [u8; 4] = [0x00, 0x00, 0x00, 0x01];

/// General profile_idc values (`enum hevc_general_profile_idc_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum HevcGeneralProfileIdc {
    None = 0,
    Main = 1,
    Main10 = 2,
    MainStillPicture = 3,
    Rext = 4,
    HighThroughput = 5,
    MultiviewMain = 6,
    ScalableMain = 7,
    ThreeDMain = 8,
    ScreenExtended = 9,
    ScalableRext = 10,
}

impl HevcGeneralProfileIdc {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::None),
            1 => Some(Self::Main),
            2 => Some(Self::Main10),
            3 => Some(Self::MainStillPicture),
            4 => Some(Self::Rext),
            5 => Some(Self::HighThroughput),
            6 => Some(Self::MultiviewMain),
            7 => Some(Self::ScalableMain),
            8 => Some(Self::ThreeDMain),
            9 => Some(Self::ScreenExtended),
            10 => Some(Self::ScalableRext),
            _ => None,
        }
    }
}

/// Level IDC values stored as 30 times the level number (`enum hevc_level_idc_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum HevcLevelIdc {
    Level1 = 30,
    Level2 = 60,
    Level2_1 = 63,
    Level3 = 90,
    Level3_1 = 93,
    Level4 = 120,
    Level4_1 = 123,
    Level5 = 150,
    Level5_1 = 153,
    Level5_2 = 156,
    Level6 = 180,
    Level6_1 = 183,
    Level6_2 = 186,
    Level8_5 = 255,
}

/// 9-bit indication values for Range Extensions (`enum hevc_rext_indication_e`).
pub mod hevc_rext_indication {
    pub const MONOCHROME: u32 = 0x1F9;
    pub const MONOCHROME_10: u32 = 0x1B9;
    pub const MONOCHROME_12: u32 = 0x139;
    pub const MONOCHROME_16: u32 = 0x039;
    pub const MAIN_12: u32 = 0x131;
    pub const MAIN_422_10: u32 = 0x1A1;
    pub const MAIN_422_12: u32 = 0x121;
    pub const MAIN_444: u32 = 0x1C1;
    pub const MAIN_444_10: u32 = 0x181;
    pub const MAIN_444_12: u32 = 0x101;
    pub const MAIN_INTRA: u32 = 0x1F4;
    pub const MAIN_10_INTRA: u32 = 0x1B4;
    pub const MAIN_12_INTRA: u32 = 0x134;
    pub const MAIN_422_10_INTRA: u32 = 0x1A4;
    pub const MAIN_422_12_INTRA: u32 = 0x124;
    pub const MAIN_444_INTRA: u32 = 0x1C4;
    pub const MAIN_444_10_INTRA: u32 = 0x184;
    pub const MAIN_444_12_INTRA: u32 = 0x104;
    pub const MAIN_444_16_INTRA: u32 = 0x004;
    pub const MAIN_444_STILL_PICTURE: u32 = 0x1C6;
    pub const MAIN_444_16_STILL_PICTURE: u32 = 0x006;
}

/// Indication values for High Throughput (`enum hevc_high_throughput_indication_e`).
pub mod hevc_high_throughput_indication {
    pub const HT_444: u32 = 0x3C1;
    pub const HT_444_10: u32 = 0x381;
    pub const HT_444_14: u32 = 0x201;
    pub const HT_444_16_INTRA: u32 = 0x002;
}

/// Indication values for Screen Content Coding Extensions (`enum hevc_screen_extended_indication_e`).
pub mod hevc_screen_extended_indication {
    pub const MAIN: u32 = 0x3F1;
    pub const MAIN_10: u32 = 0x3B1;
    pub const MAIN_444: u32 = 0x3C1;
    pub const MAIN_444_10: u32 = 0x381;
    pub const HIGH_THROUGHPUT_444_14: u32 = 0x201;
}

const fn mk_prof(indication: u32, profile: HevcGeneralProfileIdc) -> u32 {
    (indication << HEVC_INDICATION_SHIFT) | (profile as u32)
}

/// VLC-specific HEVC profile identifier (`enum vlc_hevc_profile_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcHevcProfile(pub u32);

impl VlcHevcProfile {
    pub const NONE: Self = Self(HevcGeneralProfileIdc::None as u32);
    pub const MAIN: Self = Self(HevcGeneralProfileIdc::Main as u32);
    pub const MAIN_10: Self = Self(HevcGeneralProfileIdc::Main10 as u32);
    pub const MAIN_STILL_PICTURE: Self = Self(HevcGeneralProfileIdc::MainStillPicture as u32);

    pub const MONOCHROME: Self = Self(mk_prof(
        hevc_rext_indication::MONOCHROME,
        HevcGeneralProfileIdc::Rext,
    ));
    pub const MONOCHROME_10: Self = Self(mk_prof(
        hevc_rext_indication::MONOCHROME_10,
        HevcGeneralProfileIdc::Rext,
    ));
    pub const MONOCHROME_12: Self = Self(mk_prof(
        hevc_rext_indication::MONOCHROME_12,
        HevcGeneralProfileIdc::Rext,
    ));
    pub const MONOCHROME_16: Self = Self(mk_prof(
        hevc_rext_indication::MONOCHROME_16,
        HevcGeneralProfileIdc::Rext,
    ));
    pub const MAIN_12: Self = Self(mk_prof(
        hevc_rext_indication::MAIN_12,
        HevcGeneralProfileIdc::Rext,
    ));
    pub const MAIN_422_10: Self = Self(mk_prof(
        hevc_rext_indication::MAIN_422_10,
        HevcGeneralProfileIdc::Rext,
    ));
    pub const MAIN_422_12: Self = Self(mk_prof(
        hevc_rext_indication::MAIN_422_12,
        HevcGeneralProfileIdc::Rext,
    ));
    pub const MAIN_444: Self = Self(mk_prof(
        hevc_rext_indication::MAIN_444,
        HevcGeneralProfileIdc::Rext,
    ));
    pub const MAIN_444_10: Self = Self(mk_prof(
        hevc_rext_indication::MAIN_444_10,
        HevcGeneralProfileIdc::Rext,
    ));
    pub const MAIN_444_12: Self = Self(mk_prof(
        hevc_rext_indication::MAIN_444_12,
        HevcGeneralProfileIdc::Rext,
    ));
    pub const MAIN_INTRA: Self = Self(mk_prof(
        hevc_rext_indication::MAIN_INTRA,
        HevcGeneralProfileIdc::Rext,
    ));
    pub const MAIN_10_INTRA: Self = Self(mk_prof(
        hevc_rext_indication::MAIN_10_INTRA,
        HevcGeneralProfileIdc::Rext,
    ));
    pub const MAIN_12_INTRA: Self = Self(mk_prof(
        hevc_rext_indication::MAIN_12_INTRA,
        HevcGeneralProfileIdc::Rext,
    ));
    pub const MAIN_422_10_INTRA: Self = Self(mk_prof(
        hevc_rext_indication::MAIN_422_10_INTRA,
        HevcGeneralProfileIdc::Rext,
    ));
    pub const MAIN_422_12_INTRA: Self = Self(mk_prof(
        hevc_rext_indication::MAIN_422_12_INTRA,
        HevcGeneralProfileIdc::Rext,
    ));
    pub const MAIN_444_INTRA: Self = Self(mk_prof(
        hevc_rext_indication::MAIN_444_INTRA,
        HevcGeneralProfileIdc::Rext,
    ));
    pub const MAIN_444_10_INTRA: Self = Self(mk_prof(
        hevc_rext_indication::MAIN_444_10_INTRA,
        HevcGeneralProfileIdc::Rext,
    ));
    pub const MAIN_444_12_INTRA: Self = Self(mk_prof(
        hevc_rext_indication::MAIN_444_12_INTRA,
        HevcGeneralProfileIdc::Rext,
    ));
    pub const MAIN_444_16_INTRA: Self = Self(mk_prof(
        hevc_rext_indication::MAIN_444_16_INTRA,
        HevcGeneralProfileIdc::Rext,
    ));
    pub const MAIN_444_STILL_PICTURE: Self = Self(mk_prof(
        hevc_rext_indication::MAIN_444_STILL_PICTURE,
        HevcGeneralProfileIdc::Rext,
    ));
    pub const MAIN_444_16_STILL_PICTURE: Self = Self(mk_prof(
        hevc_rext_indication::MAIN_444_16_STILL_PICTURE,
        HevcGeneralProfileIdc::Rext,
    ));

    pub const HIGH_THROUGHPUT_444: Self = Self(mk_prof(
        hevc_high_throughput_indication::HT_444,
        HevcGeneralProfileIdc::HighThroughput,
    ));
    pub const HIGH_THROUGHPUT_444_10: Self = Self(mk_prof(
        hevc_high_throughput_indication::HT_444_10,
        HevcGeneralProfileIdc::HighThroughput,
    ));
    pub const HIGH_THROUGHPUT_444_14: Self = Self(mk_prof(
        hevc_high_throughput_indication::HT_444_14,
        HevcGeneralProfileIdc::HighThroughput,
    ));
    pub const HIGH_THROUGHPUT_444_16_INTRA: Self = Self(mk_prof(
        hevc_high_throughput_indication::HT_444_16_INTRA,
        HevcGeneralProfileIdc::HighThroughput,
    ));

    pub const MULTIVIEW_MAIN: Self = Self(HevcGeneralProfileIdc::MultiviewMain as u32);
    pub const SCALABLE_MAIN: Self = Self(HevcGeneralProfileIdc::ScalableMain as u32);
    pub const THREE_D_MAIN: Self = Self(HevcGeneralProfileIdc::ThreeDMain as u32);

    pub const SCREEN_EXTENDED_MAIN: Self = Self(mk_prof(
        hevc_screen_extended_indication::MAIN,
        HevcGeneralProfileIdc::ScreenExtended,
    ));
    pub const SCREEN_EXTENDED_MAIN_10: Self = Self(mk_prof(
        hevc_screen_extended_indication::MAIN_10,
        HevcGeneralProfileIdc::ScreenExtended,
    ));
    pub const SCREEN_EXTENDED_MAIN_444: Self = Self(mk_prof(
        hevc_screen_extended_indication::MAIN_444,
        HevcGeneralProfileIdc::ScreenExtended,
    ));
    pub const SCREEN_EXTENDED_MAIN_444_10: Self = Self(mk_prof(
        hevc_screen_extended_indication::MAIN_444_10,
        HevcGeneralProfileIdc::ScreenExtended,
    ));
    pub const SCREEN_EXTENDED_HIGH_THROUGHPUT_444_14: Self = Self(mk_prof(
        hevc_screen_extended_indication::HIGH_THROUGHPUT_444_14,
        HevcGeneralProfileIdc::ScreenExtended,
    ));

    pub const SCALABLE_REXT: Self = Self(10);

    pub const fn is_intra(self) -> bool {
        (self.0 & (1 << (2 + HEVC_INDICATION_SHIFT))) != 0
    }
}

/// HEVC NAL unit types (`enum hevc_nal_unit_type_e`).
pub mod hevc_nal_type {
    pub const TRAIL_N: u8 = 0;
    pub const TRAIL_R: u8 = 1;
    pub const TSA_N: u8 = 2;
    pub const TSA_R: u8 = 3;
    pub const STSA_N: u8 = 4;
    pub const STSA_R: u8 = 5;
    pub const RADL_N: u8 = 6;
    pub const RADL_R: u8 = 7;
    pub const RASL_N: u8 = 8;
    pub const RASL_R: u8 = 9;
    pub const RSV_VCL_N10: u8 = 10;
    pub const RSV_VCL_N12: u8 = 12;
    pub const RSV_VCL_N14: u8 = 14;
    pub const BLA_W_LP: u8 = 16;
    pub const BLA_W_RADL: u8 = 17;
    pub const BLA_N_LP: u8 = 18;
    pub const IDR_W_RADL: u8 = 19;
    pub const IDR_N_LP: u8 = 20;
    pub const CRA: u8 = 21;
    pub const IRAP_VCL22: u8 = 22;
    pub const IRAP_VCL23: u8 = 23;
    pub const VPS: u8 = 32;
    pub const SPS: u8 = 33;
    pub const PPS: u8 = 34;
    pub const AUD: u8 = 35;
    pub const EOS: u8 = 36;
    pub const EOB: u8 = 37;
    pub const FD: u8 = 38;
    pub const PREF_SEI: u8 = 39;
    pub const SUFF_SEI: u8 = 40;
    pub const RSV_NVCL41: u8 = 41;
    pub const RSV_NVCL44: u8 = 44;
    pub const RSV_NVCL45: u8 = 45;
    pub const RSV_NVCL47: u8 = 47;
    pub const UNSPEC48: u8 = 48;
    pub const UNSPEC55: u8 = 55;
    pub const UNSPEC56: u8 = 56;
    pub const UNSPEC63: u8 = 63;
    pub const UNKNOWN: u8 = 64;
}

/// HEVC slice types (`enum hevc_slice_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum HevcSliceType {
    B = 0,
    P = 1,
    I = 2,
}

impl HevcSliceType {
    pub const fn from_u32(v: u32) -> Option<Self> {
        match v {
            0 => Some(Self::B),
            1 => Some(Self::P),
            2 => Some(Self::I),
            _ => None,
        }
    }
}

// ============================================================================
// Colorimetry & H26x Helpers (`vlc_es.h`, `iso_color_tables.h`, `h26x_nal_common.h`)
// ============================================================================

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
    pub const SMPTE_170: Self = Self::Bt601_525;
    pub const SMPTE_240: Self = Self::Bt601_525;
    pub const EBU_3213: Self = Self::Bt601_625;
    pub const BT470_BG: Self = Self::Bt601_625;
    pub const BT470_M: Self = Self::Fcc1953;
}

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
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

const ISO_23001_8_CP_UNSPECIFIED: u8 = 2;
const ISO_23001_8_CP_EBU_3213: u8 = 22;
const ISO_23001_8_TC_UNSPECIFIED: u8 = 2;
const ISO_23001_8_MC_UNSPECIFIED: u8 = 2;

pub fn iso_23001_8_cp_to_vlc_primaries(v: u8) -> VideoColorPrimaries {
    match v {
        1 => VideoColorPrimaries::Bt709,
        4 => VideoColorPrimaries::BT470_M,
        5 => VideoColorPrimaries::BT470_BG,
        6 => VideoColorPrimaries::SMPTE_170,
        7 => VideoColorPrimaries::SMPTE_240,
        9 => VideoColorPrimaries::Bt2020,
        12 => VideoColorPrimaries::DciP3,
        ISO_23001_8_CP_EBU_3213 => VideoColorPrimaries::EBU_3213,
        _ => VideoColorPrimaries::Undef,
    }
}

pub fn iso_23001_8_tc_to_vlc_xfer(v: u8) -> VideoTransferFunc {
    match v {
        1 => VideoTransferFunc::Bt709,
        4 => VideoTransferFunc::Bt470M,
        5 => VideoTransferFunc::Bt470Bg,
        6 => VideoTransferFunc::Bt709,
        7 => VideoTransferFunc::Smpte240,
        8 => VideoTransferFunc::Linear,
        13 => VideoTransferFunc::Srgb,
        14 | 15 => VideoTransferFunc::BT2020,
        16 => VideoTransferFunc::SmpteSt2084,
        18 => VideoTransferFunc::Hlg,
        _ => VideoTransferFunc::Undef,
    }
}

pub fn iso_23001_8_mc_to_vlc_coeffs(v: u8) -> VideoColorSpace {
    match v {
        1 => VideoColorSpace::Bt709,
        5 | 6 => VideoColorSpace::Bt601,
        9 | 10 => VideoColorSpace::Bt2020,
        _ => VideoColorSpace::Undef,
    }
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct H26xConfWindow {
    pub left_offset: u32,
    pub right_offset: u32,
    pub top_offset: u32,
    pub bottom_offset: u32,
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct H26xAspectRatio {
    pub aspect_ratio_idc: u8,
    pub sar_width: u16,
    pub sar_height: u16,
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct H26xColourDescription {
    pub colour_primaries: u8,
    pub transfer_characteristics: u8,
    pub matrix_coeffs: u8,
    pub full_range_flag: u8,
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct HevcPictureSize {
    pub ox: u32,
    pub oy: u32,
    pub w: u32,
    pub h: u32,
    pub vw: u32,
    pub vh: u32,
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct HevcColorimetry {
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub colorspace: VideoColorSpace,
    pub full_range: VideoColorRange,
}

fn h26x_get_picture_size(
    chroma_format_idc: u32,
    pic_width_in_luma_samples: u32,
    pic_height_in_luma_samples: u32,
    conf_win: &H26xConfWindow,
) -> Option<HevcPictureSize> {
    if chroma_format_idc > 3 {
        return None;
    }
    const SUB_WIDTH_HEIGHT: [[u32; 2]; 4] = [[1, 1], [2, 2], [2, 1], [1, 1]];
    let sub_w = SUB_WIDTH_HEIGHT[chroma_format_idc as usize][0];
    let sub_h = SUB_WIDTH_HEIGHT[chroma_format_idc as usize][1];

    let w = pic_width_in_luma_samples;
    let h = pic_height_in_luma_samples;

    let ox = conf_win.left_offset.checked_mul(sub_w)?;
    let oy = conf_win.top_offset.checked_mul(sub_h)?;

    let crop_x = conf_win
        .left_offset
        .checked_add(conf_win.right_offset)?
        .checked_mul(sub_w)?;
    let crop_y = conf_win
        .bottom_offset
        .checked_add(conf_win.top_offset)?
        .checked_mul(sub_h)?;

    let vw = w.checked_sub(crop_x)?;
    let vh = h.checked_sub(crop_y)?;

    if vw > w || vh > h {
        return None;
    }

    Some(HevcPictureSize {
        ox,
        oy,
        w,
        h,
        vw,
        vh,
    })
}

fn h26x_get_aspect_ratio(ar: &H26xAspectRatio) -> Option<(u32, u32)> {
    if ar.aspect_ratio_idc != 255 {
        const AR_TABLE: [[u8; 2]; 16] = [
            [1, 1],
            [12, 11],
            [10, 11],
            [16, 11],
            [40, 33],
            [24, 11],
            [20, 11],
            [32, 11],
            [80, 33],
            [18, 11],
            [15, 11],
            [64, 33],
            [160, 99],
            [4, 3],
            [3, 2],
            [2, 1],
        ];
        if ar.aspect_ratio_idc == 0 || ar.aspect_ratio_idc >= 17 {
            return None;
        }
        let pair = AR_TABLE[ar.aspect_ratio_idc as usize - 1];
        Some((pair[0] as u32, pair[1] as u32))
    } else {
        Some((ar.sar_width as u32, ar.sar_height as u32))
    }
}

fn h26x_get_colorimetry(colour: &H26xColourDescription) -> HevcColorimetry {
    HevcColorimetry {
        primaries: iso_23001_8_cp_to_vlc_primaries(colour.colour_primaries),
        transfer: iso_23001_8_tc_to_vlc_xfer(colour.transfer_characteristics),
        colorspace: iso_23001_8_mc_to_vlc_coeffs(colour.matrix_coeffs),
        full_range: if colour.full_range_flag != 0 {
            VideoColorRange::Full
        } else {
            VideoColorRange::Limited
        },
    }
}

// ============================================================================
// Bitstream Reader with optional EP3B Removal (`vlc_bits.h` + `hxxx_ep3b.h`)
// ============================================================================

#[derive(Debug, Clone)]
struct Ep3bCtx {
    prev: u32,
    bytepos: usize,
}

impl Ep3bCtx {
    const fn new() -> Self {
        Self {
            prev: 0,
            bytepos: 0,
        }
    }
}

/// Bitstream reader matching VLC `bs_t` with optional `hxxx_bsfw_ep3b` emulation
/// prevention three-byte (`0x00 0x00 0x03`) stripping.
#[derive(Debug, Clone)]
pub struct Bs<'a> {
    data: &'a [u8],
    pos: Option<usize>,
    left: u8,
    error: bool,
    ep3b: Option<Ep3bCtx>,
}

impl<'a> Bs<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: None,
            left: 0,
            error: false,
            ep3b: None,
        }
    }

    pub fn new_ep3b(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: None,
            left: 0,
            error: false,
            ep3b: Some(Ep3bCtx::new()),
        }
    }

    fn bytes_forward(&mut self, count: usize) -> usize {
        if let Some(ref mut ctx) = self.ep3b {
            let mut p = match self.pos {
                None => {
                    self.pos = Some(0);
                    ctx.bytepos = 1;
                    return 1;
                }
                Some(idx) => idx,
            };

            if p >= self.data.len() {
                return 0;
            }

            let end = self.data.len();
            for _ in 0..count {
                p += 1;
                if p >= end {
                    self.pos = Some(p);
                    ctx.bytepos += count;
                    return count;
                }
                let b = self.data[p];
                ctx.prev = (ctx.prev << 1) | u32::from(b == 0);
                if b == 0x03 && (p + 1) != end && (ctx.prev & 0x06) == 0x06 {
                    p += 1;
                    ctx.prev = u32::from(self.data[p] == 0);
                }
            }
            self.pos = Some(p);
            ctx.bytepos += count;
            count
        } else {
            let p = match self.pos {
                None => {
                    self.pos = Some(0);
                    return 1;
                }
                Some(idx) => idx,
            };
            if p >= self.data.len() {
                return 0;
            }
            let avail = self.data.len() - p;
            let step = count.min(avail);
            self.pos = Some(p + step);
            step
        }
    }

    fn refill(&mut self) -> i32 {
        if self.left == 0 {
            if self.bytes_forward(1) != 1 {
                return -1;
            }
            if let Some(p) = self.pos {
                if p < self.data.len() {
                    self.left = 8;
                }
            }
        }
        if self.left > 0 { 0 } else { 1 }
    }

    pub fn error(&self) -> bool {
        self.error
    }

    pub fn eof(&mut self) -> bool {
        self.refill() != 0
    }

    pub fn skip(&mut self, mut count: usize) {
        if count == 0 {
            return;
        }
        if self.refill() != 0 {
            self.error = true;
            return;
        }
        if count > self.left as usize {
            count -= self.left as usize;
            self.left = 0;
            let bytes = count / 8;
            if bytes > 0 && self.bytes_forward(bytes) != bytes {
                self.error = true;
                return;
            }
            let rem = count % 8;
            if rem > 0 {
                if self.refill() == 0 {
                    self.left = 8 - rem as u8;
                } else {
                    self.error = true;
                }
            }
        } else {
            self.left -= count as u8;
        }
    }

    pub fn read(&mut self, mut count: u8) -> u32 {
        let mut drop_bits = 0u8;
        let mut result = 0u32;

        if count > 32 {
            drop_bits = count - 32;
            count = 32;
        }

        while count > 0 {
            if self.refill() != 0 {
                self.error = true;
                break;
            }
            let p = self.pos.unwrap_or(self.data.len());
            if p >= self.data.len() {
                self.error = true;
                break;
            }
            let cur = self.data[p];

            if self.left > count {
                let mask = ((1u64 << count) - 1) as u32;
                let shr = self.left - count;
                result |= (u32::from(cur) >> shr) & mask;
                self.left -= count;
                break;
            } else {
                let mask = ((1u64 << self.left) - 1) as u32;
                let shr = count - self.left;
                if shr >= 32 {
                    result = 0;
                } else {
                    result |= (u32::from(cur) & mask) << shr;
                }
                count -= self.left;
                self.left = 0;
            }
        }

        if drop_bits > 0 {
            self.skip(drop_bits as usize);
        }

        result
    }

    pub fn read1(&mut self) -> u32 {
        if self.refill() != 0 {
            self.error = true;
            return 0;
        }
        let p = match self.pos {
            Some(idx) if idx < self.data.len() => idx,
            _ => {
                self.error = true;
                return 0;
            }
        };
        self.left -= 1;
        u32::from((self.data[p] >> self.left) & 0x01)
    }

    pub fn read_ue(&mut self) -> u32 {
        let mut i = 0u8;
        while !self.error
            && self.read1() == 0
            && self.pos.is_some_and(|p| p < self.data.len())
            && i < 31
        {
            i += 1;
        }
        let base = (1u32 << i).wrapping_sub(1);
        base.wrapping_add(self.read(i))
    }

    pub fn read_se(&mut self) -> i32 {
        let val = self.read_ue();
        if (val & 0x01) != 0 {
            ((val >> 1).wrapping_add(1)) as i32
        } else {
            ((val >> 1) as i32).wrapping_neg()
        }
    }
}

// ============================================================================
// Internal & Public HEVC Syntax Structures (`hevc_nal.c` / `hevc_nal.h`)
// ============================================================================

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct HevcInnerProfileTierLevelIdc4to7 {
    pub max_12bit_constraint_flag: u8,
    pub max_10bit_constraint_flag: u8,
    pub max_8bit_constraint_flag: u8,
    pub max_422chroma_constraint_flag: u8,
    pub max_420chroma_constraint_flag: u8,
    pub max_monochrome_constraint_flag: u8,
    pub intra_constraint_flag: u8,
    pub one_picture_only_constraint_flag: u8,
    pub lower_bit_rate_constraint_flag: u8,
    pub max_14bit_constraint_flag: u8,
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct HevcInnerProfileTierLevelIdc1to5 {
    pub inbld_flag: u8,
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct HevcInnerProfileTierLevel {
    pub profile_space: u8,
    pub tier_flag: u8,
    pub profile_idc: u8,
    pub profile_compatibility_flag: u32,
    pub progressive_source_flag: u8,
    pub interlaced_source_flag: u8,
    pub non_packed_constraint_flag: u8,
    pub frame_only_constraint_flag: u8,
    pub idc4to7: HevcInnerProfileTierLevelIdc4to7,
    pub idc1to5: HevcInnerProfileTierLevelIdc1to5,
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct HevcProfileTierLevel {
    pub general: HevcInnerProfileTierLevel,
    pub general_level_idc: u8,
    pub sublayer_profile_present_flag: u8,
    pub sublayer_level_present_flag: u8,
    pub sub_layer: [HevcInnerProfileTierLevel; HEVC_MAX_SUBLAYERS],
    pub sub_layer_level_idc: [u8; HEVC_MAX_SUBLAYERS],
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
struct HevcShortTermRefPicSet {
    num_delta_pocs: u32,
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct HevcVuiVideoSignal {
    pub video_format: u8,
    pub colour_description_present_flag: u8,
    pub colour: H26xColourDescription,
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct HevcVuiChromaLoc {
    pub sample_loc_type_top_field: u32,
    pub sample_loc_type_bottom_field: u32,
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct HevcVuiDefaultDisplayWindow {
    pub win_left_offset: u32,
    pub win_right_offset: u32,
    pub win_top_offset: u32,
    pub win_bottom_offset: u32,
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct HevcVuiTimingInfo {
    pub vui_num_units_in_tick: u32,
    pub vui_time_scale: u32,
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct HevcVuiParameters {
    pub aspect_ratio_info_present_flag: u8,
    pub ar: H26xAspectRatio,
    pub overscan_info_present_flag: u8,
    pub overscan_appropriate_flag: u8,
    pub video_signal_type_present_flag: u8,
    pub vs: HevcVuiVideoSignal,
    pub chroma_loc_info_present_flag: u8,
    pub chroma: HevcVuiChromaLoc,
    pub neutral_chroma_indication_flag: u8,
    pub field_seq_flag: u8,
    pub frame_field_info_present_flag: u8,
    pub default_display_window_flag: u8,
    pub def_disp: HevcVuiDefaultDisplayWindow,
    pub vui_timing_info_present_flag: u8,
    pub timing: HevcVuiTimingInfo,
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct HevcVpsOrderingInfo {
    pub dec_pic_buffering_minus1: u32,
    pub num_reorder_pics: u32,
    pub max_latency_increase_plus1: u32,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct HevcVideoParameterSet {
    pub vps_video_parameter_set_id: u8,
    pub vps_base_layer_internal_flag: u8,
    pub vps_base_layer_available_flag: u8,
    pub vps_max_layers_minus1: u8,
    pub vps_max_sub_layers_minus1: u8,
    pub vps_temporal_id_nesting_flag: u8,
    pub profile_tier_level: HevcProfileTierLevel,
    pub vps_sub_layer_ordering_info_present_flag: u8,
    pub vps_max: [HevcVpsOrderingInfo; 1 + HEVC_MAX_SUBLAYERS],
    pub vps_max_layer_id: u8,
    pub vps_num_layer_set_minus1: u32,
    pub vps_timing_info_present_flag: u8,
    pub vps_num_units_in_tick: u32,
    pub vps_time_scale: u32,
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct HevcSpsOrderingInfo {
    pub dec_pic_buffering_minus1: u32,
    pub num_reorder_pics: u32,
    pub latency_increase_plus1: u32,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct HevcSequenceParameterSet {
    pub sps_video_parameter_set_id: u8,
    pub sps_max_sub_layers_minus1: u8,
    pub sps_temporal_id_nesting_flag: u8,
    pub profile_tier_level: HevcProfileTierLevel,
    pub sps_seq_parameter_set_id: u32,
    pub chroma_format_idc: u32,
    pub separate_colour_plane_flag: u8,
    pub pic_width_in_luma_samples: u32,
    pub pic_height_in_luma_samples: u32,
    pub conformance_window_flag: u8,
    pub conf_win: H26xConfWindow,
    pub bit_depth_luma_minus8: u32,
    pub bit_depth_chroma_minus8: u32,
    pub log2_max_pic_order_cnt_lsb_minus4: u32,
    pub sps_sub_layer_ordering_info_present_flag: u8,
    pub sps_max: [HevcSpsOrderingInfo; 1 + HEVC_MAX_SUBLAYERS],
    pub log2_min_luma_coding_block_size_minus3: u32,
    pub log2_diff_max_min_luma_coding_block_size: u32,
    pub log2_min_luma_transform_block_size_minus2: u32,
    pub log2_diff_max_min_luma_transform_block_size: u32,
    pub max_transform_hierarchy_depth_inter: u32,
    pub max_transform_hierarchy_depth_intra: u32,
    pub scaling_list_enabled: u8,
    pub sps_scaling_list_data_present_flag: u8,
    pub amp_enabled_flag: u8,
    pub sample_adaptive_offset_enabled_flag: u8,
    pub pcm_enabled_flag: u8,
    pub pcm_sample_bit_depth_luma_minus1: u8,
    pub pcm_sample_bit_depth_chroma_minus1: u8,
    pub log2_min_pcm_luma_coding_block_size_minus3: u32,
    pub log2_diff_max_min_pcm_luma_coding_block_size: u32,
    pub pcm_loop_filter_disabled_flag: u8,
    pub num_short_term_ref_pic_sets: u32,
    pub long_term_ref_pics_present_flag: u8,
    pub num_long_term_ref_pics_sps: u32,
    pub sps_temporal_mvp_enabled_flag: u8,
    pub strong_intra_smoothing_enabled_flag: u8,
    pub vui_parameters_present_flag: u8,
    pub vui: HevcVuiParameters,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct HevcPictureParameterSet {
    pub pps_pic_parameter_set_id: u32,
    pub pps_seq_parameter_set_id: u32,
    pub dependent_slice_segments_enabled_flag: u8,
    pub output_flag_present_flag: u8,
    pub num_extra_slice_header_bits: u8,
    pub sign_data_hiding_enabled_flag: u8,
    pub cabac_init_present_flag: u8,
    pub num_ref_idx_l0_default_active_minus1: u32,
    pub num_ref_idx_l1_default_active_minus1: u32,
    pub init_qp_minus26: i32,
    pub constrained_intra_pred_flag: u8,
    pub transform_skip_enabled_flag: u8,
    pub cu_qp_delta_enabled_flag: u8,
    pub diff_cu_qp_delta_depth: u32,
    pub pps_cb_qp_offset: i32,
    pub pps_cr_qp_offset: i32,
    pub pic_slice_level_chroma_qp_offsets_present_flag: u8,
    pub weighted_pred_flag: u8,
    pub weighted_bipred_flag: u8,
    pub transquant_bypass_enable_flag: u8,
    pub tiles_enabled_flag: u8,
    pub entropy_coding_sync_enabled_flag: u8,
    pub num_tile_columns_minus1: u32,
    pub num_tile_rows_minus1: u32,
    pub uniform_spacing_flag: u8,
    pub loop_filter_across_tiles_enabled_flag: u8,
    pub pps_loop_filter_across_slices_enabled_flag: u8,
    pub deblocking_filter_control_present_flag: u8,
    pub deblocking_filter_override_enabled_flag: u8,
    pub pps_deblocking_filter_disabled_flag: u8,
    pub pps_beta_offset_div2: i32,
    pub pps_tc_offset_div2: i32,
    pub scaling_list_data_present_flag: u8,
    pub lists_modification_present_flag: u8,
    pub log2_parallel_merge_level_minus2: u32,
    pub slice_header_extension_present_flag: u8,
    pub pps_extension_present_flag: u8,
    pub pps_range_extension_flag: u8,
    pub pps_multilayer_extension_flag: u8,
    pub pps_3d_extension_flag: u8,
    pub pps_extension_5bits: u8,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct HevcSliceSegmentHeader {
    pub nal_type: u8,
    pub nuh_layer_id: u8,
    pub temporal_id_plus1: u8,
    pub first_slice_segment_in_pic_flag: u8,
    pub no_output_of_prior_pics_flag: u8,
    pub slice_pic_parameter_set_id: u32,
    pub dependent_slice_segment_flag: u8,
    pub slice_type: u32,
    pub pic_output_flag: u8,
    pub pic_order_cnt_lsb: u32,
}

/// Matched parameter sets returned by the caller callback for slice header decoding.
#[derive(Debug, Copy, Clone, Default)]
pub struct MatchedXps<'a> {
    pub pps: Option<&'a HevcPictureParameterSet>,
    pub sps: Option<&'a HevcSequenceParameterSet>,
    pub vps: Option<&'a HevcVideoParameterSet>,
}

/// Decoded DPB parameters from `hevc_get_dpb_values`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct HevcDpbValues {
    pub max_num_reorder_pics: u8,
    pub max_latency_pics: u8,
    pub max_dec_pic_buffering: u8,
}

/// Profile/level/NAL length size extracted from `HEVCDecoderConfigurationRecord`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct HevcProfileLevel {
    pub profile: u8,
    pub level: u8,
    pub nal_length_size: u8,
}

/// Values embedded in `HEVCDecoderConfigurationRecord` (`struct hevc_dcr_values`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct HevcDcrValues {
    pub general_configuration: [u8; 12],
    pub num_temporal_layer: u8,
    pub chroma_idc: u8,
    pub bit_depth_luma_minus8: u8,
    pub bit_depth_chroma_minus8: u8,
    pub temporal_id_nested: bool,
}

/// Input parameters for `hevc_create_dcr` (`struct hevc_dcr_params`).
#[derive(Debug, Clone, Default)]
pub struct HevcDcrParams<'a> {
    pub vps: &'a [&'a [u8]],
    pub sps: &'a [&'a [u8]],
    pub pps: &'a [&'a [u8]],
    pub seipref: &'a [&'a [u8]],
    pub seisuff: &'a [&'a [u8]],
    pub values: Option<HevcDcrValues>,
}

/// Picture Order Count decoding context (`hevc_poc_ctx_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct HevcPocCtx {
    pub prev_tid0_pic_order_cnt_lsb: i32,
    pub prev_tid0_pic_order_cnt_msb: i32,
    pub handle_cra_as_bla_flag: bool,
    pub first_picture: bool,
}

impl Default for HevcPocCtx {
    fn default() -> Self {
        Self::new()
    }
}

impl HevcPocCtx {
    /// Initializes a POC context matching `hevc_poc_cxt_init`.
    pub const fn new() -> Self {
        Self {
            prev_tid0_pic_order_cnt_lsb: 0,
            prev_tid0_pic_order_cnt_msb: 0,
            handle_cra_as_bla_flag: false,
            first_picture: true,
        }
    }
}

/// SEI picture timing payload (`hevc_sei_pic_timing_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct HevcSeiPicTiming {
    pub pic_struct: u8,
    pub source_scan_type: u8,
}

/// SEI recovery point payload (`hevc_sei_recovery_point_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct HevcSeiRecoveryPoint {
    pub frames: i32,
}

// ============================================================================
// Inline Header Helpers (`hevc_nal.h`)
// ============================================================================

/// Checks if data begins with an `HEVCDecoderConfigurationRecord` (`hevc_ishvcC`).
#[inline]
pub fn hevc_is_hvcc(buf: &[u8]) -> bool {
    buf.len() >= HEVC_MIN_HVCC_SIZE && buf[0] != 0x00
}

/// Extracts `lengthSizeMinusOne + 1` from an `hvcC` buffer (`hevc_getNALLengthSize`).
#[inline]
pub fn hevc_get_nal_length_size(hvcc: &[u8]) -> u8 {
    (hvcc[21] & 0x03) + 1
}

/// Extracts the 6-bit NAL unit type from the first byte of an HEVC NAL (`hevc_getNALType`).
#[inline]
pub fn hevc_get_nal_type(buf: &[u8]) -> u8 {
    (buf[0] & 0x7E) >> 1
}

/// Extracts the 6-bit `nuh_layer_id` from a 2-byte HEVC NAL header (`hevc_getNALLayer`).
#[inline]
pub fn hevc_get_nal_layer(buf: &[u8]) -> u8 {
    ((buf[0] & 0x01) << 6) | (buf[1] >> 3)
}

// ============================================================================
// hvcC <-> Annex B Conversion
// ============================================================================

/// Computes total Annex B size and validates structural integrity of `hvcC`.
fn get_hvcc_to_annexb_nal_size(buf: &[u8]) -> Option<usize> {
    if buf.len() < HEVC_MIN_HVCC_SIZE {
        return None;
    }

    let nal_length_size = (buf[21] & 0x03) + 1;
    if nal_length_size == 3 {
        return None;
    }

    let num_array = buf[22];
    let mut rest = &buf[23..];
    let mut total = 0usize;

    for _ in 0..num_array {
        if rest.len() < 3 {
            return None;
        }
        let num_nalu = u16::from_be_bytes([rest[1], rest[2]]);
        rest = &rest[3..];

        for _ in 0..num_nalu {
            if rest.len() < 2 {
                return None;
            }
            let nalu_length = usize::from(u16::from_be_bytes([rest[0], rest[1]]));
            if rest.len() < nalu_length + 2 {
                return None;
            }
            total = total.checked_add(nalu_length + 4)?;
            rest = &rest[nalu_length + 2..];
        }
    }

    Some(total)
}

/// Converts an `HEVCDecoderConfigurationRecord` (`hvcC`) into Annex B NAL units,
/// returning `(annexb_bytes, nal_length_size)`.
pub fn hevc_hvcc_to_annexb_nal(buf: &[u8]) -> Option<(Vec<u8>, u8)> {
    let total_size = get_hvcc_to_annexb_nal_size(buf)?;
    let nal_length_size = hevc_get_nal_length_size(buf);

    let mut out = Vec::with_capacity(total_size);
    if total_size > 0 {
        let num_array = buf[22];
        let mut rest = &buf[23..];
        for _ in 0..num_array {
            let num_nalu = u16::from_be_bytes([rest[1], rest[2]]);
            rest = &rest[3..];
            for _ in 0..num_nalu {
                let nalu_length = usize::from(u16::from_be_bytes([rest[0], rest[1]]));
                out.extend_from_slice(&ANNEXB_STARTCODE4);
                out.extend_from_slice(&rest[2..2 + nalu_length]);
                rest = &rest[2 + nalu_length..];
            }
        }
    }

    Some((out, nal_length_size))
}

// ============================================================================
// RBSP Parsing Functions
// ============================================================================

fn hevc_parse_scaling_list_rbsp(bs: &mut Bs<'_>) -> bool {
    for i in 0..4usize {
        let step = if i == 3 { 3 } else { 1 };
        let mut j = 0usize;
        while j < 6 {
            if bs.read1() == 0 {
                bs.read_ue();
            } else {
                let mut next_coef: i32 = 8;
                let coef_num = 64usize.min(1usize << (4 + (i << 1)));
                if i > 1 {
                    next_coef = bs.read_se().wrapping_add(8);
                }
                for _ in 0..coef_num {
                    next_coef = (next_coef.wrapping_add(bs.read_se()).wrapping_add(256)).rem_euclid(256);
                }
            }
            j += step;
        }
    }
    true
}

fn hevc_parse_vui_parameters_rbsp(
    bs: &mut Bs<'_>,
    vui: &mut HevcVuiParameters,
    broken: bool,
) -> bool {
    vui.aspect_ratio_info_present_flag = bs.read1() as u8;
    if vui.aspect_ratio_info_present_flag != 0 {
        vui.ar.aspect_ratio_idc = bs.read(8) as u8;
        if vui.ar.aspect_ratio_idc == 0xFF {
            vui.ar.sar_width = bs.read(16) as u16;
            vui.ar.sar_height = bs.read(16) as u16;
        }
    }

    vui.overscan_info_present_flag = bs.read1() as u8;
    if vui.overscan_info_present_flag != 0 {
        vui.overscan_appropriate_flag = bs.read1() as u8;
    }

    vui.video_signal_type_present_flag = bs.read1() as u8;
    if vui.video_signal_type_present_flag != 0 {
        vui.vs.video_format = bs.read(3) as u8;
        vui.vs.colour.full_range_flag = bs.read1() as u8;
        vui.vs.colour_description_present_flag = bs.read1() as u8;
        if vui.vs.colour_description_present_flag != 0 {
            vui.vs.colour.colour_primaries = bs.read(8) as u8;
            vui.vs.colour.transfer_characteristics = bs.read(8) as u8;
            vui.vs.colour.matrix_coeffs = bs.read(8) as u8;
        } else {
            vui.vs.colour.colour_primaries = ISO_23001_8_CP_UNSPECIFIED;
            vui.vs.colour.transfer_characteristics = ISO_23001_8_TC_UNSPECIFIED;
            vui.vs.colour.matrix_coeffs = ISO_23001_8_MC_UNSPECIFIED;
        }
    }

    vui.chroma_loc_info_present_flag = bs.read1() as u8;
    if vui.chroma_loc_info_present_flag != 0 {
        vui.chroma.sample_loc_type_top_field = bs.read_ue();
        vui.chroma.sample_loc_type_bottom_field = bs.read_ue();
        if vui.chroma.sample_loc_type_top_field > 5 || vui.chroma.sample_loc_type_bottom_field > 5
        {
            return false;
        }
    }

    vui.neutral_chroma_indication_flag = bs.read1() as u8;
    vui.field_seq_flag = bs.read1() as u8;
    vui.frame_field_info_present_flag = bs.read1() as u8;

    vui.default_display_window_flag = if !broken && bs.read1() != 0 { 1 } else { 0 };
    if vui.default_display_window_flag != 0 {
        vui.def_disp.win_left_offset = bs.read_ue();
        vui.def_disp.win_right_offset = bs.read_ue();
        vui.def_disp.win_top_offset = bs.read_ue();
        vui.def_disp.win_bottom_offset = bs.read_ue();
    }

    vui.vui_timing_info_present_flag = bs.read1() as u8;
    if vui.vui_timing_info_present_flag != 0 {
        vui.timing.vui_num_units_in_tick = bs.read(32);
        vui.timing.vui_time_scale = bs.read(32);
    }

    !bs.error()
}

/// Shortcut for retrieving VPS/SPS/PPS id directly from raw NAL bytes (`hevc_get_xps_id`).
pub fn hevc_get_xps_id(buf: &[u8]) -> Option<u8> {
    if buf.len() < 3 {
        return None;
    }
    let nal_type = hevc_get_nal_type(buf);
    let mut bs = Bs::new(&buf[2..]);
    if nal_type == hevc_nal_type::PPS {
        let id = bs.read_ue();
        if bs.error() || id > HEVC_PPS_ID_MAX as u32 {
            return None;
        }
        Some(id as u8)
    } else {
        let id = bs.read(4);
        if bs.error() {
            return None;
        }
        if nal_type == hevc_nal_type::SPS {
            if id > HEVC_SPS_ID_MAX as u32 {
                return None;
            }
        } else if id > HEVC_VPS_ID_MAX as u32 {
            return None;
        }
        Some(id as u8)
    }
}

fn hevc_parse_inner_profile_tier_level_rbsp(
    bs: &mut Bs<'_>,
    in_ptl: &mut HevcInnerProfileTierLevel,
) -> bool {
    in_ptl.profile_space = bs.read(2) as u8;
    in_ptl.tier_flag = bs.read1() as u8;
    in_ptl.profile_idc = bs.read(5) as u8;
    in_ptl.profile_compatibility_flag = bs.read(32);
    in_ptl.progressive_source_flag = bs.read1() as u8;
    in_ptl.interlaced_source_flag = bs.read1() as u8;
    in_ptl.non_packed_constraint_flag = bs.read1() as u8;
    in_ptl.frame_only_constraint_flag = bs.read1() as u8;

    if (in_ptl.profile_idc >= 4 && in_ptl.profile_idc <= 10)
        || (in_ptl.profile_compatibility_flag & 0x0F70_0000) != 0
    {
        in_ptl.idc4to7.max_12bit_constraint_flag = bs.read1() as u8;
        in_ptl.idc4to7.max_10bit_constraint_flag = bs.read1() as u8;
        in_ptl.idc4to7.max_8bit_constraint_flag = bs.read1() as u8;
        in_ptl.idc4to7.max_422chroma_constraint_flag = bs.read1() as u8;
        in_ptl.idc4to7.max_420chroma_constraint_flag = bs.read1() as u8;
        in_ptl.idc4to7.max_monochrome_constraint_flag = bs.read1() as u8;
        in_ptl.idc4to7.intra_constraint_flag = bs.read1() as u8;
        in_ptl.idc4to7.one_picture_only_constraint_flag = bs.read1() as u8;
        in_ptl.idc4to7.lower_bit_rate_constraint_flag = bs.read1() as u8;
        if in_ptl.profile_idc == 5
            || in_ptl.profile_idc == 9
            || in_ptl.profile_idc == 10
            || (in_ptl.profile_compatibility_flag & 0x0860_0000) != 0
        {
            in_ptl.idc4to7.max_14bit_constraint_flag = bs.read1() as u8;
            bs.skip(33);
        } else {
            bs.skip(34);
        }
    } else if in_ptl.profile_idc == 2 || (in_ptl.profile_compatibility_flag & 0x2000_0000) != 0 {
        bs.skip(7);
        in_ptl.idc4to7.one_picture_only_constraint_flag = bs.read1() as u8;
        bs.skip(35);
    } else {
        bs.skip(43);
    }

    if (in_ptl.profile_idc >= 1 && in_ptl.profile_idc <= 5)
        || in_ptl.profile_idc == 9
        || (in_ptl.profile_compatibility_flag & 0x7C40_0000) != 0
    {
        in_ptl.idc1to5.inbld_flag = bs.read1() as u8;
    } else {
        bs.skip(1);
    }

    !bs.error()
}

fn hevc_parse_profile_tier_level_rbsp(
    bs: &mut Bs<'_>,
    profile_present: bool,
    max_num_sub_layers_minus1: u8,
    ptl: &mut HevcProfileTierLevel,
) -> bool {
    if profile_present && !hevc_parse_inner_profile_tier_level_rbsp(bs, &mut ptl.general) {
        return false;
    }

    if bs.error() {
        return false;
    }

    ptl.general_level_idc = bs.read(8) as u8;

    if max_num_sub_layers_minus1 > 0 {
        if bs.eof() {
            return false;
        }

        for i in 0..8u8 {
            if i < max_num_sub_layers_minus1 {
                if bs.read1() != 0 {
                    ptl.sublayer_profile_present_flag |= 0x80 >> i;
                }
                if bs.read1() != 0 {
                    ptl.sublayer_level_present_flag |= 0x80 >> i;
                }
            } else {
                bs.skip(2);
            }
        }

        for i in 0..max_num_sub_layers_minus1 {
            let idx = i as usize;
            if (ptl.sublayer_profile_present_flag & (0x80 >> i)) != 0
                && !hevc_parse_inner_profile_tier_level_rbsp(bs, &mut ptl.sub_layer[idx])
            {
                return false;
            }

            if (ptl.sublayer_profile_present_flag & (0x80 >> i)) != 0 {
                if bs.eof() {
                    return false;
                }
                ptl.sub_layer_level_idc[idx] = bs.read(8) as u8;
            }
        }
    }

    !bs.error()
}

fn hevc_parse_video_parameter_set_rbsp(
    bs: &mut Bs<'_>,
    vps: &mut HevcVideoParameterSet,
) -> bool {
    if bs.eof() {
        return false;
    }

    vps.vps_video_parameter_set_id = bs.read(4) as u8;
    vps.vps_base_layer_internal_flag = bs.read1() as u8;
    vps.vps_base_layer_available_flag = bs.read1() as u8;
    vps.vps_max_layers_minus1 = bs.read(6) as u8;
    vps.vps_max_sub_layers_minus1 = bs.read(3) as u8;
    vps.vps_temporal_id_nesting_flag = bs.read1() as u8;
    bs.skip(16);

    if !hevc_parse_profile_tier_level_rbsp(
        bs,
        true,
        vps.vps_max_sub_layers_minus1,
        &mut vps.profile_tier_level,
    ) {
        return false;
    }

    vps.vps_sub_layer_ordering_info_present_flag = bs.read1() as u8;
    let start_i = if vps.vps_sub_layer_ordering_info_present_flag != 0 {
        0
    } else {
        vps.vps_max_sub_layers_minus1
    };
    for i in start_i..=vps.vps_max_sub_layers_minus1 {
        let idx = i as usize;
        vps.vps_max[idx].dec_pic_buffering_minus1 = bs.read_ue();
        vps.vps_max[idx].num_reorder_pics = bs.read_ue();
        vps.vps_max[idx].max_latency_increase_plus1 = bs.read_ue();
    }

    if bs.error() {
        return false;
    }

    vps.vps_max_layer_id = bs.read(6) as u8;
    vps.vps_num_layer_set_minus1 = bs.read_ue();
    if vps.vps_num_layer_set_minus1 > 1023 {
        return false;
    }
    bs.skip((vps.vps_num_layer_set_minus1 as usize) * (vps.vps_max_layer_id as usize + 1));

    vps.vps_timing_info_present_flag = bs.read1() as u8;
    if vps.vps_timing_info_present_flag != 0 {
        vps.vps_num_units_in_tick = bs.read(32);
        vps.vps_time_scale = bs.read(32);
    }

    !bs.error()
}

fn hevc_generic_decode<T: Default>(
    buf: &[u8],
    escaped: bool,
    parse_fn: fn(&mut Bs<'_>, &mut T) -> bool,
) -> Option<T> {
    let mut val = T::default();
    let mut bs = if escaped {
        Bs::new_ep3b(buf)
    } else {
        Bs::new(buf)
    };
    bs.skip(7); // nal_unit_header
    let nuh_layer_id = bs.read(6) as u8;
    bs.skip(3); // !nal_unit_header
    if nuh_layer_id > 62 || !parse_fn(&mut bs, &mut val) {
        return None;
    }
    Some(val)
}

/// Decodes an HEVC Video Parameter Set NAL unit (`hevc_decode_vps`).
pub fn hevc_decode_vps(buf: &[u8], escaped: bool) -> Option<HevcVideoParameterSet> {
    hevc_generic_decode(buf, escaped, hevc_parse_video_parameter_set_rbsp)
}

fn hevc_parse_st_ref_pic_set(
    bs: &mut Bs<'_>,
    st_rps_idx: usize,
    num_short_term_ref_pic_sets: usize,
    sets: &mut [HevcShortTermRefPicSet; HEVC_MAX_SHORT_TERM_REF_PIC_SET],
) -> bool {
    if st_rps_idx > 0 && bs.read1() != 0 {
        let mut delta_idx_minus_1 = 0usize;
        if st_rps_idx == num_short_term_ref_pic_sets {
            delta_idx_minus_1 = bs.read_ue() as usize;
            if delta_idx_minus_1 >= st_rps_idx {
                return false;
            }
        }
        if delta_idx_minus_1 == st_rps_idx {
            return false;
        }

        let _delta_rps_sign = bs.read1();
        let _abs_delta_rps_minus1 = bs.read_ue();
        let ref_rps_idx = st_rps_idx - delta_idx_minus_1 - 1;

        let num_delta_pocs = sets[ref_rps_idx].num_delta_pocs;
        sets[st_rps_idx].num_delta_pocs = 0;
        for _ in 0..=num_delta_pocs {
            if bs.read1() == 0 {
                if bs.read1() != 0 {
                    sets[st_rps_idx].num_delta_pocs += 1;
                }
            } else {
                sets[st_rps_idx].num_delta_pocs += 1;
            }
        }
    } else {
        let num_negative_pics = bs.read_ue();
        let num_positive_pics = bs.read_ue();
        if bs.error()
            || num_negative_pics >= 16
            || num_positive_pics >= 16
            || num_negative_pics + num_positive_pics >= 16
        {
            return false;
        }
        for _ in 0..num_negative_pics {
            let _ = bs.read_ue();
            let _ = bs.read1();
        }
        for _ in 0..num_positive_pics {
            let _ = bs.read_ue();
            let _ = bs.read1();
        }
        sets[st_rps_idx].num_delta_pocs = num_positive_pics + num_negative_pics;
    }

    !bs.error()
}

fn hevc_parse_sequence_parameter_set_rbsp(
    bs: &mut Bs<'_>,
    sps: &mut HevcSequenceParameterSet,
) -> bool {
    sps.sps_video_parameter_set_id = bs.read(4) as u8;
    sps.sps_max_sub_layers_minus1 = bs.read(3) as u8;
    sps.sps_temporal_id_nesting_flag = bs.read1() as u8;
    if !hevc_parse_profile_tier_level_rbsp(
        bs,
        true,
        sps.sps_max_sub_layers_minus1,
        &mut sps.profile_tier_level,
    ) {
        return false;
    }

    if bs.error() {
        return false;
    }

    sps.sps_seq_parameter_set_id = bs.read_ue();
    if sps.sps_seq_parameter_set_id > HEVC_SPS_ID_MAX as u32 {
        return false;
    }

    sps.chroma_format_idc = bs.read_ue();
    if sps.chroma_format_idc == 3 {
        sps.separate_colour_plane_flag = bs.read1() as u8;
    } else if sps.chroma_format_idc > 3 {
        return false;
    }

    sps.pic_width_in_luma_samples = bs.read_ue();
    sps.pic_height_in_luma_samples = bs.read_ue();
    if sps.pic_width_in_luma_samples == 0 || sps.pic_height_in_luma_samples == 0 {
        return false;
    }

    sps.conformance_window_flag = bs.read1() as u8;
    if sps.conformance_window_flag != 0 {
        sps.conf_win.left_offset = bs.read_ue();
        sps.conf_win.right_offset = bs.read_ue();
        sps.conf_win.top_offset = bs.read_ue();
        sps.conf_win.bottom_offset = bs.read_ue();
    }

    sps.bit_depth_luma_minus8 = bs.read_ue();
    sps.bit_depth_chroma_minus8 = bs.read_ue();
    sps.log2_max_pic_order_cnt_lsb_minus4 = bs.read_ue();

    sps.sps_sub_layer_ordering_info_present_flag = bs.read1() as u8;
    let start_i = if sps.sps_sub_layer_ordering_info_present_flag != 0 {
        0
    } else {
        sps.sps_max_sub_layers_minus1
    };
    for i in start_i..=sps.sps_max_sub_layers_minus1 {
        let idx = i as usize;
        sps.sps_max[idx].dec_pic_buffering_minus1 = bs.read_ue();
        sps.sps_max[idx].num_reorder_pics = bs.read_ue();
        sps.sps_max[idx].latency_increase_plus1 = bs.read_ue();
    }

    if bs.eof() {
        return false;
    }

    sps.log2_min_luma_coding_block_size_minus3 = bs.read_ue();
    sps.log2_diff_max_min_luma_coding_block_size = bs.read_ue();
    sps.log2_min_luma_transform_block_size_minus2 = bs.read_ue();
    sps.log2_diff_max_min_luma_transform_block_size = bs.read_ue();

    sps.max_transform_hierarchy_depth_inter = bs.read_ue();
    sps.max_transform_hierarchy_depth_intra = bs.read_ue();
    sps.scaling_list_enabled = bs.read1() as u8;
    if sps.scaling_list_enabled != 0 {
        sps.sps_scaling_list_data_present_flag = bs.read1() as u8;
        if sps.sps_scaling_list_data_present_flag != 0 && !hevc_parse_scaling_list_rbsp(bs) {
            return false;
        }
    }

    if bs.error() {
        return false;
    }

    sps.amp_enabled_flag = bs.read1() as u8;
    sps.sample_adaptive_offset_enabled_flag = bs.read1() as u8;

    sps.pcm_enabled_flag = bs.read1() as u8;
    if sps.pcm_enabled_flag != 0 {
        sps.pcm_sample_bit_depth_luma_minus1 = bs.read(4) as u8;
        sps.pcm_sample_bit_depth_chroma_minus1 = bs.read(4) as u8;
        sps.log2_min_pcm_luma_coding_block_size_minus3 = bs.read_ue();
        sps.log2_diff_max_min_pcm_luma_coding_block_size = bs.read_ue();
        sps.pcm_loop_filter_disabled_flag = bs.read1() as u8;
    }

    sps.num_short_term_ref_pic_sets = bs.read_ue();
    if sps.num_short_term_ref_pic_sets as usize > HEVC_MAX_SHORT_TERM_REF_PIC_SET {
        return false;
    }

    let mut sets = [HevcShortTermRefPicSet::default(); HEVC_MAX_SHORT_TERM_REF_PIC_SET];
    let n_rps = sps.num_short_term_ref_pic_sets as usize;
    for i in 0..n_rps {
        if !hevc_parse_st_ref_pic_set(bs, i, n_rps, &mut sets) {
            return false;
        }
    }

    sps.long_term_ref_pics_present_flag = bs.read1() as u8;
    if sps.long_term_ref_pics_present_flag != 0 {
        sps.num_long_term_ref_pics_sps = bs.read_ue();
        if sps.num_long_term_ref_pics_sps as usize > HEVC_MAX_LONG_TERM_REF_PIC_SET {
            return false;
        }
        let skip_bits = (sps.log2_max_pic_order_cnt_lsb_minus4 as usize).saturating_add(4);
        for _ in 0..sps.num_long_term_ref_pics_sps {
            bs.skip(skip_bits);
            bs.skip(1);
        }
    }

    sps.sps_temporal_mvp_enabled_flag = bs.read1() as u8;
    sps.strong_intra_smoothing_enabled_flag = bs.read1() as u8;

    if bs.error() {
        return false;
    }

    sps.vui_parameters_present_flag = bs.read1() as u8;
    if sps.vui_parameters_present_flag != 0 {
        let rollbackpoint = bs.clone();
        if !hevc_parse_vui_parameters_rbsp(bs, &mut sps.vui, false)
            && sps.vui.default_display_window_flag != 0
            && !bs.error()
        {
            // Broken MKV SPS VUI bitstreams with missing display_window bits.
            *bs = rollbackpoint;
            sps.vui = HevcVuiParameters::default();
            if !hevc_parse_vui_parameters_rbsp(bs, &mut sps.vui, true) {
                return false;
            }
        }
    }

    !bs.error()
}

/// Decodes an HEVC Sequence Parameter Set NAL unit (`hevc_decode_sps`).
pub fn hevc_decode_sps(buf: &[u8], escaped: bool) -> Option<HevcSequenceParameterSet> {
    hevc_generic_decode(buf, escaped, hevc_parse_sequence_parameter_set_rbsp)
}

fn hevc_parse_pic_parameter_set_rbsp(
    bs: &mut Bs<'_>,
    pps: &mut HevcPictureParameterSet,
) -> bool {
    if bs.eof() {
        return false;
    }

    pps.pps_pic_parameter_set_id = bs.read_ue();
    if pps.pps_pic_parameter_set_id > HEVC_PPS_ID_MAX as u32 {
        return false;
    }
    pps.pps_seq_parameter_set_id = bs.read_ue();
    if pps.pps_seq_parameter_set_id > HEVC_SPS_ID_MAX as u32 {
        return false;
    }

    pps.dependent_slice_segments_enabled_flag = bs.read1() as u8;
    pps.output_flag_present_flag = bs.read1() as u8;
    pps.num_extra_slice_header_bits = bs.read(3) as u8;
    pps.sign_data_hiding_enabled_flag = bs.read1() as u8;
    pps.cabac_init_present_flag = bs.read1() as u8;

    pps.num_ref_idx_l0_default_active_minus1 = bs.read_ue();
    pps.num_ref_idx_l1_default_active_minus1 = bs.read_ue();
    if pps.num_ref_idx_l0_default_active_minus1 > 14 || pps.num_ref_idx_l1_default_active_minus1 > 14
    {
        return false;
    }

    pps.init_qp_minus26 = bs.read_se();
    pps.constrained_intra_pred_flag = bs.read1() as u8;
    pps.transform_skip_enabled_flag = bs.read1() as u8;
    pps.cu_qp_delta_enabled_flag = bs.read1() as u8;
    if pps.cu_qp_delta_enabled_flag != 0 {
        pps.diff_cu_qp_delta_depth = bs.read_ue();
    }

    if bs.error() {
        return false;
    }

    pps.pps_cb_qp_offset = bs.read_se();
    pps.pps_cr_qp_offset = bs.read_se();
    if pps.pps_cb_qp_offset > 12
        || pps.pps_cb_qp_offset < -12
        || pps.pps_cr_qp_offset > 12
        || pps.pps_cr_qp_offset < -12
    {
        return false;
    }

    pps.pic_slice_level_chroma_qp_offsets_present_flag = bs.read1() as u8;
    pps.weighted_pred_flag = bs.read1() as u8;
    pps.weighted_bipred_flag = bs.read1() as u8;
    pps.transquant_bypass_enable_flag = bs.read1() as u8;
    pps.tiles_enabled_flag = bs.read1() as u8;
    pps.entropy_coding_sync_enabled_flag = bs.read1() as u8;

    if pps.tiles_enabled_flag != 0 {
        pps.num_tile_columns_minus1 = bs.read_ue();
        pps.num_tile_rows_minus1 = bs.read_ue();
        pps.uniform_spacing_flag = bs.read1() as u8;
        if pps.uniform_spacing_flag == 0 {
            for _ in 0..pps.num_tile_columns_minus1 {
                let _ = bs.read_ue();
                if bs.error() {
                    return false;
                }
            }
            for _ in 0..pps.num_tile_rows_minus1 {
                let _ = bs.read_ue();
                if bs.error() {
                    return false;
                }
            }
        }
        pps.loop_filter_across_tiles_enabled_flag = bs.read1() as u8;
        if bs.error() {
            return false;
        }
    }

    pps.pps_loop_filter_across_slices_enabled_flag = bs.read1() as u8;
    pps.deblocking_filter_control_present_flag = bs.read1() as u8;
    if pps.deblocking_filter_control_present_flag != 0 {
        pps.deblocking_filter_override_enabled_flag = bs.read1() as u8;
        pps.pps_deblocking_filter_disabled_flag = bs.read1() as u8;
        if pps.pps_deblocking_filter_disabled_flag == 0 {
            pps.pps_beta_offset_div2 = bs.read_se();
            pps.pps_tc_offset_div2 = bs.read_se();
            if pps.pps_beta_offset_div2 > 6
                || pps.pps_beta_offset_div2 < -6
                || pps.pps_tc_offset_div2 > 6
                || pps.pps_tc_offset_div2 < -6
            {
                return false;
            }
        }
    }

    pps.scaling_list_data_present_flag = bs.read1() as u8;
    if pps.scaling_list_data_present_flag != 0 && !hevc_parse_scaling_list_rbsp(bs) {
        return false;
    }

    pps.lists_modification_present_flag = bs.read1() as u8;
    pps.log2_parallel_merge_level_minus2 = bs.read_ue();
    pps.slice_header_extension_present_flag = bs.read1() as u8;

    pps.pps_extension_present_flag = bs.read1() as u8;
    if pps.pps_extension_present_flag != 0 {
        pps.pps_range_extension_flag = bs.read1() as u8;
        pps.pps_multilayer_extension_flag = bs.read1() as u8;
        pps.pps_3d_extension_flag = bs.read1() as u8;
        pps.pps_extension_5bits = bs.read(5) as u8;
    }

    !bs.error()
}

/// Decodes an HEVC Picture Parameter Set NAL unit (`hevc_decode_pps`).
pub fn hevc_decode_pps(buf: &[u8], escaped: bool) -> Option<HevcPictureParameterSet> {
    hevc_generic_decode(buf, escaped, hevc_parse_pic_parameter_set_rbsp)
}

// ============================================================================
// Parameter Set Query Accessors
// ============================================================================

pub fn hevc_get_sps_vps_id(sps: &HevcSequenceParameterSet) -> u8 {
    sps.sps_video_parameter_set_id
}

pub fn hevc_get_pps_sps_id(pps: &HevcPictureParameterSet) -> u8 {
    pps.pps_seq_parameter_set_id as u8
}

pub fn hevc_get_slice_pps_id(slice: &HevcSliceSegmentHeader) -> u8 {
    slice.slice_pic_parameter_set_id as u8
}

pub fn hevc_get_slice_no_output_of_prior_pics_flag(slice: &HevcSliceSegmentHeader) -> bool {
    slice.no_output_of_prior_pics_flag != 0
}

pub fn hevc_get_sps_profile_tier_level(sps: &HevcSequenceParameterSet) -> Option<(u8, u8)> {
    if sps.profile_tier_level.general.profile_idc != 0 {
        Some((
            sps.profile_tier_level.general.profile_idc,
            sps.profile_tier_level.general_level_idc,
        ))
    } else {
        None
    }
}

pub fn hevc_get_picture_size(sps: &HevcSequenceParameterSet) -> Option<HevcPictureSize> {
    h26x_get_picture_size(
        sps.chroma_format_idc,
        sps.pic_width_in_luma_samples,
        sps.pic_height_in_luma_samples,
        &sps.conf_win,
    )
}

pub fn hevc_get_dpb_values(sps: &HevcSequenceParameterSet) -> HevcDpbValues {
    let highest_tid = (sps.sps_max_sub_layers_minus1 as usize).min(HEVC_MAX_SUBLAYERS);
    let max_num_reorder_pics = sps.sps_max[highest_tid].num_reorder_pics as u8;
    let mut max_latency_pics = sps.sps_max[highest_tid].latency_increase_plus1 as u8;
    if max_latency_pics != 0 {
        max_latency_pics = max_num_reorder_pics
            .wrapping_add(max_latency_pics)
            .wrapping_sub(1);
    }
    let max_dec_pic_buffering = 1u8.wrapping_add(sps.sps_max[highest_tid].dec_pic_buffering_minus1 as u8);
    HevcDpbValues {
        max_num_reorder_pics,
        max_latency_pics,
        max_dec_pic_buffering,
    }
}

fn hevc_get_picture_ctbs_y_size(sps: &HevcSequenceParameterSet) -> Option<(u32, u32)> {
    let min_cb_log2_size_y = sps.log2_min_luma_coding_block_size_minus3.checked_add(3)?;
    let ctb_log2_size_y = min_cb_log2_size_y.checked_add(sps.log2_diff_max_min_luma_coding_block_size)?;
    if ctb_log2_size_y > 31 {
        return None;
    }
    let ctb_size_y = 1u32 << ctb_log2_size_y;
    if sps.pic_width_in_luma_samples == 0 || sps.pic_height_in_luma_samples == 0 {
        return None;
    }
    let w = (sps.pic_width_in_luma_samples - 1) / ctb_size_y + 1;
    let h = (sps.pic_height_in_luma_samples - 1) / ctb_size_y + 1;
    Some((w, h))
}

pub fn hevc_get_frame_rate(
    sps: &HevcSequenceParameterSet,
    vps: Option<&HevcVideoParameterSet>,
) -> Option<(u32, u32)> {
    if sps.vui_parameters_present_flag != 0 && sps.vui.vui_timing_info_present_flag != 0 {
        let den = sps.vui.timing.vui_num_units_in_tick;
        let num = sps.vui.timing.vui_time_scale;
        if den != 0 && num != 0 {
            return Some((num, den));
        }
    } else if let Some(vps) = vps {
        if vps.vps_timing_info_present_flag != 0 {
            let den = vps.vps_num_units_in_tick;
            let num = vps.vps_time_scale;
            if den != 0 && num != 0 {
                return Some((num, den));
            }
        }
    }
    None
}

pub fn hevc_get_aspect_ratio(sps: &HevcSequenceParameterSet) -> Option<(u32, u32)> {
    if sps.vui_parameters_present_flag == 0 {
        return None;
    }
    h26x_get_aspect_ratio(&sps.vui.ar)
}

/// Returns `(chroma_format_idc, depth_luma, depth_chroma)`.
///
/// Note: Matches upstream `hevc_nal.c` line 1058 (`bit_depth_chroma_minus8 + 8` for both depths).
pub fn hevc_get_chroma_luma(sps: &HevcSequenceParameterSet) -> (u8, u8, u8) {
    let chroma_format = sps.chroma_format_idc as u8;
    let depth_luma = (sps.bit_depth_chroma_minus8 as u8).wrapping_add(8);
    let depth_chroma = (sps.bit_depth_chroma_minus8 as u8).wrapping_add(8);
    (chroma_format, depth_luma, depth_chroma)
}

pub fn hevc_get_colorimetry(sps: &HevcSequenceParameterSet) -> Option<HevcColorimetry> {
    if sps.vui_parameters_present_flag == 0 {
        return None;
    }
    Some(h26x_get_colorimetry(&sps.vui.vs.colour))
}

// ============================================================================
// Slice Segment Header Parsing
// ============================================================================

fn hevc_parse_slice_segment_header_rbsp<'a, F>(
    bs: &mut Bs<'_>,
    mut get_matched_xps: F,
    sl: &mut HevcSliceSegmentHeader,
) -> bool
where
    F: FnMut(u8) -> MatchedXps<'a>,
{
    if bs.eof() {
        return false;
    }

    sl.first_slice_segment_in_pic_flag = bs.read1() as u8;
    if sl.nal_type >= hevc_nal_type::BLA_W_LP && sl.nal_type <= hevc_nal_type::IRAP_VCL23 {
        sl.no_output_of_prior_pics_flag = bs.read1() as u8;
    }
    sl.slice_pic_parameter_set_id = bs.read_ue();
    if sl.slice_pic_parameter_set_id > HEVC_PPS_ID_MAX as u32 {
        return false;
    }

    if bs.error() {
        return false;
    }

    let matched = get_matched_xps(sl.slice_pic_parameter_set_id as u8);
    let (Some(pps), Some(sps)) = (matched.pps, matched.sps) else {
        return false;
    };

    if sl.first_slice_segment_in_pic_flag == 0 {
        if pps.dependent_slice_segments_enabled_flag != 0 {
            sl.dependent_slice_segment_flag = bs.read1() as u8;
        }

        let Some((w, h)) = hevc_get_picture_ctbs_y_size(sps) else {
            return false;
        };
        let total_ctbs = match w.checked_mul(h) {
            Some(v) if v > 0 => v - 1,
            _ => return false,
        };
        let bit_width = (u32::BITS - total_ctbs.leading_zeros()) as u8;
        let _ = bs.read(bit_width);
    }

    if sl.dependent_slice_segment_flag == 0 {
        let mut i = 0u8;
        if pps.num_extra_slice_header_bits > i {
            i += 1;
            bs.skip(1); // discardable_flag
        }
        if pps.num_extra_slice_header_bits > i {
            i += 1;
            bs.skip(1); // cross_layer_bla_flag
        }
        if i < pps.num_extra_slice_header_bits {
            bs.skip((pps.num_extra_slice_header_bits - i) as usize);
        }

        sl.slice_type = bs.read_ue();
        if sl.slice_type > HevcSliceType::I as u32 {
            return false;
        }

        if pps.output_flag_present_flag != 0 {
            sl.pic_output_flag = bs.read1() as u8;
        } else {
            sl.pic_output_flag = 1;
        }
    }

    if sps.separate_colour_plane_flag != 0 {
        bs.skip(2); // colour_plane_id
    }

    if sl.nal_type != hevc_nal_type::IDR_W_RADL && sl.nal_type != hevc_nal_type::IDR_N_LP {
        let bits = sps.log2_max_pic_order_cnt_lsb_minus4.saturating_add(4).min(32) as u8;
        sl.pic_order_cnt_lsb = bs.read(bits);
    } else {
        sl.pic_order_cnt_lsb = 0;
    }

    !bs.error()
}

/// Decodes an HEVC slice segment header (`hevc_decode_slice_header`).
pub fn hevc_decode_slice_header<'a, F>(
    buf: &[u8],
    escaped: bool,
    get_matched_xps: F,
) -> Option<HevcSliceSegmentHeader>
where
    F: FnMut(u8) -> MatchedXps<'a>,
{
    let mut sh = HevcSliceSegmentHeader::default();
    let mut bs = if escaped {
        Bs::new_ep3b(buf)
    } else {
        Bs::new(buf)
    };
    bs.skip(1);
    sh.nal_type = bs.read(6) as u8;
    sh.nuh_layer_id = bs.read(6) as u8;
    sh.temporal_id_plus1 = bs.read(3) as u8;
    if sh.nuh_layer_id > 62
        || sh.temporal_id_plus1 == 0
        || !hevc_parse_slice_segment_header_rbsp(&mut bs, get_matched_xps, &mut sh)
    {
        return None;
    }
    Some(sh)
}

pub fn hevc_get_slice_type(slice: &HevcSliceSegmentHeader) -> Option<HevcSliceType> {
    if slice.dependent_slice_segment_flag == 0 {
        HevcSliceType::from_u32(slice.slice_type)
    } else {
        None
    }
}

pub fn hevc_get_slice_pic_output(slice: &HevcSliceSegmentHeader) -> bool {
    slice.pic_output_flag != 0
}

pub fn hevc_get_profile_level(extra: &[u8]) -> Option<HevcProfileLevel> {
    if extra.len() < HEVC_MIN_HVCC_SIZE || extra[0] != 1 {
        return None;
    }
    Some(HevcProfileLevel {
        profile: extra[1] & 0x1F,
        level: extra[12],
        nal_length_size: 1 + (extra[21] & 0x03),
    })
}

fn hevc_make_indication(p: &HevcInnerProfileTierLevel) -> u32 {
    let flags = [
        p.idc4to7.max_14bit_constraint_flag,
        p.idc4to7.max_12bit_constraint_flag,
        p.idc4to7.max_10bit_constraint_flag,
        p.idc4to7.max_8bit_constraint_flag,
        p.idc4to7.max_422chroma_constraint_flag,
        p.idc4to7.max_420chroma_constraint_flag,
        p.idc4to7.max_monochrome_constraint_flag,
        p.idc4to7.intra_constraint_flag,
        p.idc4to7.one_picture_only_constraint_flag,
        p.idc4to7.lower_bit_rate_constraint_flag,
    ];
    let mut indication = 0u32;
    for (i, &flag) in flags.iter().enumerate() {
        if flag != 0 {
            indication |= 1 << (flags.len() - 1 - i);
        }
    }
    indication
}

pub fn hevc_get_vlc_profile(sps: &HevcSequenceParameterSet) -> VlcHevcProfile {
    let mut indication = 0u32;
    let profile = sps.profile_tier_level.general.profile_idc;
    match HevcGeneralProfileIdc::from_u8(profile) {
        Some(HevcGeneralProfileIdc::Rext) => {
            indication = hevc_make_indication(&sps.profile_tier_level.general) & 0x1FF;
        }
        Some(HevcGeneralProfileIdc::HighThroughput)
        | Some(HevcGeneralProfileIdc::ScreenExtended) => {
            indication = hevc_make_indication(&sps.profile_tier_level.general);
        }
        _ => {}
    }

    if sps.profile_tier_level.general.idc4to7.intra_constraint_flag != 0 {
        indication &= !1;
    }

    VlcHevcProfile((indication << HEVC_INDICATION_SHIFT) | u32::from(profile))
}

// ============================================================================
// HEVCDecoderConfigurationRecord Construction (`hevc_create_dcr`)
// ============================================================================

fn hevc_dcr_params_from_vps(buffer: &[u8], values: &mut HevcDcrValues) {
    if buffer.len() < 19 {
        return;
    }
    let mut bs = Bs::new_ep3b(buffer);
    bs.skip(16 + 4 + 2 + 6);
    values.num_temporal_layer = (bs.read(3) as u8) + 1;
    values.temporal_id_nested = bs.read1() != 0;

    bs.skip(16);
    for b in &mut values.general_configuration {
        *b = bs.read(8) as u8;
    }
}

fn dcr_add_sizes(total: &mut usize, nals: &[&[u8]]) -> Option<()> {
    if !nals.is_empty() {
        *total = total.checked_add(3)?;
        for nal in nals {
            if nal.len() > u16::MAX as usize {
                return None;
            }
            *total = total.checked_add(2 + nal.len())?;
        }
    }
    Some(())
}

fn dcr_add_nals(out: &mut Vec<u8>, nal_type: u8, nals: &[&[u8]], completeness: bool) {
    if nals.is_empty() {
        return;
    }
    out.push(nal_type | if completeness { 0x80 } else { 0 });
    out.extend_from_slice(&(nals.len() as u16).to_be_bytes());
    for nal in nals {
        out.extend_from_slice(&(nal.len() as u16).to_be_bytes());
        out.extend_from_slice(nal);
    }
}

/// Generates an ISO/IEC 14496-15 3rd edition `HEVCDecoderConfigurationRecord` (`hevc_create_dcr`).
pub fn hevc_create_dcr(
    params: &HevcDcrParams<'_>,
    nal_length_size: u8,
    completeness: bool,
) -> Option<Vec<u8>> {
    if nal_length_size != 1 && nal_length_size != 2 && nal_length_size != 4 {
        return None;
    }

    let values = if let Some(v) = params.values {
        v
    } else {
        if params.vps.is_empty() || params.sps.is_empty() {
            return None;
        }
        let mut v = HevcDcrValues {
            general_configuration: [0; 12],
            num_temporal_layer: 0,
            chroma_idc: 1,
            bit_depth_luma_minus8: 0,
            bit_depth_chroma_minus8: 0,
            temporal_id_nested: false,
        };
        hevc_dcr_params_from_vps(params.vps[0], &mut v);
        if let Some(sps) = hevc_decode_sps(params.sps[0], true) {
            v.chroma_idc = sps.chroma_format_idc as u8;
            v.bit_depth_chroma_minus8 = sps.bit_depth_chroma_minus8 as u8;
            v.bit_depth_luma_minus8 = sps.bit_depth_luma_minus8 as u8;
        }
        v
    };

    let mut total_size = 1usize + 12 + 2 + 4 + 2 + 2;
    dcr_add_sizes(&mut total_size, params.vps)?;
    dcr_add_sizes(&mut total_size, params.sps)?;
    dcr_add_sizes(&mut total_size, params.pps)?;
    dcr_add_sizes(&mut total_size, params.seipref)?;
    dcr_add_sizes(&mut total_size, params.seisuff)?;

    let mut out = Vec::with_capacity(total_size);
    // version
    out.push(0x01);
    out.extend_from_slice(&values.general_configuration);
    // min spatial segmentation (unset)
    out.extend_from_slice(&0xF000u16.to_be_bytes());
    // parallelism type (unset)
    out.push(0xFC);
    out.push(0xFC | (values.chroma_idc & 0x03));
    out.push(0xF8 | (values.bit_depth_luma_minus8 & 0x07));
    out.push(0xF8 | (values.bit_depth_chroma_minus8 & 0x07));
    // avgFrameRate (unset)
    out.extend_from_slice(&0x0000u16.to_be_bytes());
    out.push(
        ((values.num_temporal_layer & 0x07) << 3)
            | (u8::from(values.temporal_id_nested) << 2)
            | (nal_length_size - 1),
    );
    let array_count = u8::from(!params.vps.is_empty())
        + u8::from(!params.sps.is_empty())
        + u8::from(!params.pps.is_empty())
        + u8::from(!params.seipref.is_empty())
        + u8::from(!params.seisuff.is_empty());
    out.push(array_count);

    dcr_add_nals(&mut out, hevc_nal_type::VPS, params.vps, completeness);
    dcr_add_nals(&mut out, hevc_nal_type::SPS, params.sps, completeness);
    dcr_add_nals(&mut out, hevc_nal_type::PPS, params.pps, completeness);
    dcr_add_nals(&mut out, hevc_nal_type::PREF_SEI, params.seipref, completeness);
    dcr_add_nals(&mut out, hevc_nal_type::SUFF_SEI, params.seisuff, completeness);

    Some(out)
}

// ============================================================================
// POC Computation (ITU-T H.265 Section 8.3.1)
// ============================================================================

#[inline]
pub fn hevc_nal_is_irap(nal_type: u8) -> bool {
    (hevc_nal_type::BLA_W_LP..=hevc_nal_type::IRAP_VCL23).contains(&nal_type)
}

#[inline]
pub fn hevc_get_irap_no_rasl_output_flag(nal_type: u8, ctx: &HevcPocCtx) -> bool {
    ctx.first_picture
        || nal_type == hevc_nal_type::IDR_N_LP
        || nal_type == hevc_nal_type::IDR_W_RADL
        || nal_type == hevc_nal_type::BLA_W_LP
        || nal_type == hevc_nal_type::BLA_W_RADL
        || nal_type == hevc_nal_type::BLA_N_LP
        || ctx.handle_cra_as_bla_flag
}

/// Computes Picture Order Count (`hevc_compute_picture_order_count`).
pub fn hevc_compute_picture_order_count(
    sps: &HevcSequenceParameterSet,
    slice: &HevcSliceSegmentHeader,
    ctx: &mut HevcPocCtx,
) -> i32 {
    let mut prev_lsb = 0i32;
    let mut prev_msb = 0i32;
    let is_irap = hevc_nal_is_irap(slice.nal_type);
    let no_rasl_output_flag = if is_irap {
        hevc_get_irap_no_rasl_output_flag(slice.nal_type, ctx)
    } else {
        false
    };

    if slice.nal_type == hevc_nal_type::IDR_N_LP || slice.nal_type == hevc_nal_type::IDR_W_RADL {
        prev_msb = 0;
        prev_lsb = 0;
    } else if !is_irap || !no_rasl_output_flag {
        prev_msb = ctx.prev_tid0_pic_order_cnt_msb;
        prev_lsb = ctx.prev_tid0_pic_order_cnt_lsb;
    }

    let poc_msb = if is_irap && no_rasl_output_flag {
        0
    } else {
        let shift = sps.log2_max_pic_order_cnt_lsb_minus4.saturating_add(4).min(31);
        let max_poc_lsb = i64::from(1u32.wrapping_shl(shift));
        let mut msb = prev_msb;
        let order_diff = i64::from(slice.pic_order_cnt_lsb) - i64::from(prev_lsb);
        if order_diff < 0 && -order_diff >= max_poc_lsb / 2 {
            msb = msb.wrapping_add(max_poc_lsb as i32);
        } else if order_diff > max_poc_lsb / 2 {
            msb = msb.wrapping_sub(max_poc_lsb as i32);
        }
        msb
    };

    if slice.temporal_id_plus1 == 1
        && !((slice.nal_type <= hevc_nal_type::RSV_VCL_N14 && slice.nal_type % 2 == 0)
            || (slice.nal_type >= hevc_nal_type::RADL_N
                && slice.nal_type <= hevc_nal_type::RASL_R))
    {
        ctx.prev_tid0_pic_order_cnt_msb = poc_msb;
        ctx.prev_tid0_pic_order_cnt_lsb = slice.pic_order_cnt_lsb as i32;
    }

    ctx.first_picture = false;
    poc_msb.wrapping_add(slice.pic_order_cnt_lsb as i32)
}

// ============================================================================
// SEI & Timing Helpers
// ============================================================================

pub fn hevc_decode_sei_pic_timing(
    bs: &mut Bs<'_>,
    sps: &HevcSequenceParameterSet,
) -> Option<HevcSeiPicTiming> {
    if sps.vui.frame_field_info_present_flag != 0 {
        Some(HevcSeiPicTiming {
            pic_struct: bs.read(4) as u8,
            source_scan_type: bs.read(2) as u8,
        })
    } else {
        Some(HevcSeiPicTiming {
            pic_struct: 0,
            source_scan_type: 1,
        })
    }
}

pub fn hevc_decode_sei_recovery_point(
    bs: &mut Bs<'_>,
    reco: &mut HevcSeiRecoveryPoint,
) -> bool {
    reco.frames = bs.read_se();
    true
}

pub fn hevc_frame_is_progressive(
    sps: &HevcSequenceParameterSet,
    timing: Option<&HevcSeiPicTiming>,
) -> bool {
    if sps.vui_parameters_present_flag != 0 && sps.vui.field_seq_flag != 0 {
        return false;
    }

    let profile = &sps.profile_tier_level.general;
    if profile.progressive_source_flag != profile.interlaced_source_flag {
        return profile.progressive_source_flag > profile.interlaced_source_flag;
    } else if profile.progressive_source_flag != 0 {
        if let Some(t) = timing {
            if sps.vui.frame_field_info_present_flag != 0 && t.source_scan_type < 2 {
                return t.source_scan_type != 0;
            }
        }
    }

    true
}

pub fn hevc_get_num_clock_ts(
    sps: &HevcSequenceParameterSet,
    timing: Option<&HevcSeiPicTiming>,
) -> u8 {
    if sps.vui.frame_field_info_present_flag != 0 {
        if let Some(t) = timing {
            if t.pic_struct < 13 {
                const RGI_NUMCLOCK: [u8; 13] = [2, 1, 1, 2, 2, 3, 3, 4, 6, 1, 1, 1, 1];
                return RGI_NUMCLOCK[t.pic_struct as usize];
            }
        }
    }

    if sps.vui_parameters_present_flag != 0 {
        if sps.vui.field_seq_flag != 0 {
            return 1;
        }
    } else if sps.profile_tier_level.general.interlaced_source_flag != 0
        && sps.profile_tier_level.general.progressive_source_flag == 0
    {
        return 1;
    }

    2
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    struct BitWriter {
        bytes: Vec<u8>,
        cur: u8,
        used: u8,
    }

    impl BitWriter {
        fn new() -> Self {
            Self {
                bytes: Vec::new(),
                cur: 0,
                used: 0,
            }
        }

        fn write_bit(&mut self, bit: u8) {
            self.cur = (self.cur << 1) | (bit & 1);
            self.used += 1;
            if self.used == 8 {
                self.bytes.push(self.cur);
                self.cur = 0;
                self.used = 0;
            }
        }

        fn write_bits(&mut self, val: u32, count: u8) {
            for i in (0..count).rev() {
                self.write_bit(((val >> i) & 1) as u8);
            }
        }

        fn write_ue(&mut self, val: u32) {
            let code_num = val + 1;
            let bits = u32::BITS - code_num.leading_zeros();
            for _ in 1..bits {
                self.write_bit(0);
            }
            self.write_bits(code_num, bits as u8);
        }

        fn write_se(&mut self, val: i32) {
            let code_num = if val <= 0 {
                ((-val) as u32) * 2
            } else {
                (val as u32) * 2 - 1
            };
            self.write_ue(code_num);
        }

        fn finish(mut self) -> Vec<u8> {
            if self.used > 0 {
                self.cur <<= 8 - self.used;
                self.bytes.push(self.cur);
            }
            self.bytes
        }
    }

    fn build_test_vps() -> Vec<u8> {
        let mut bw = BitWriter::new();
        // NAL header: VPS (32), layer 0, tid 1
        bw.write_bits(0, 1);
        bw.write_bits(hevc_nal_type::VPS as u32, 6);
        bw.write_bits(0, 6);
        bw.write_bits(1, 3);

        bw.write_bits(0, 4); // vps_id = 0
        bw.write_bits(1, 1); // base_layer_internal
        bw.write_bits(1, 1); // base_layer_available
        bw.write_bits(0, 6); // max_layers_minus1
        bw.write_bits(0, 3); // max_sub_layers_minus1 = 0
        bw.write_bits(1, 1); // temporal_id_nesting
        bw.write_bits(0xFFFF, 16); // reserved

        // profile_tier_level (Main 10, level 4.1 = 123)
        bw.write_bits(0, 2); // profile_space
        bw.write_bits(0, 1); // tier_flag
        bw.write_bits(2, 5); // Main 10
        bw.write_bits(0x2000_0000, 32);
        bw.write_bits(1, 1); // progressive
        bw.write_bits(0, 1); // interlaced
        bw.write_bits(0, 1);
        bw.write_bits(0, 1);
        bw.write_bits(0, 32);
        bw.write_bits(0, 12); // remaining constraint + inbld bits (44 total)
        bw.write_bits(123, 8); // general_level_idc

        bw.write_bits(1, 1); // vps_sub_layer_ordering_info_present_flag
        bw.write_ue(3); // dec_pic_buffering_minus1
        bw.write_ue(1); // num_reorder_pics
        bw.write_ue(0); // max_latency_increase_plus1
        bw.write_bits(0, 6); // vps_max_layer_id
        bw.write_ue(0); // vps_num_layer_set_minus1
        bw.write_bits(1, 1); // vps_timing_info_present_flag
        bw.write_bits(1001, 32);
        bw.write_bits(60000, 32);
        bw.finish()
    }

    fn build_test_sps() -> Vec<u8> {
        let mut bw = BitWriter::new();
        // NAL header: SPS (33), layer 0, tid 1
        bw.write_bits(0, 1);
        bw.write_bits(hevc_nal_type::SPS as u32, 6);
        bw.write_bits(0, 6);
        bw.write_bits(1, 3);

        bw.write_bits(0, 4); // vps_id = 0
        bw.write_bits(0, 3); // max_sub_layers_minus1 = 0
        bw.write_bits(1, 1); // temporal_id_nesting

        // PTL: Main 10 (2), level 4.1 (123)
        bw.write_bits(0, 2);
        bw.write_bits(0, 1);
        bw.write_bits(2, 5);
        bw.write_bits(0x2000_0000, 32);
        bw.write_bits(1, 1);
        bw.write_bits(0, 1);
        bw.write_bits(0, 1);
        bw.write_bits(0, 1);
        bw.write_bits(0, 32);
        bw.write_bits(0, 12);
        bw.write_bits(123, 8);

        bw.write_ue(0); // sps_id = 0
        bw.write_ue(1); // chroma_format_idc = 1 (4:2:0)
        bw.write_ue(1920); // width
        bw.write_ue(1088); // height
        bw.write_bits(1, 1); // conformance_window_flag
        bw.write_ue(0);
        bw.write_ue(0);
        bw.write_ue(0);
        bw.write_ue(4); // bottom_offset = 4 -> 1088 - 4*2 = 1080 visible
        bw.write_ue(2); // bit_depth_luma_minus8 = 2 (10-bit)
        bw.write_ue(2); // bit_depth_chroma_minus8 = 2
        bw.write_ue(4); // log2_max_pic_order_cnt_lsb_minus4 = 4 (maxPocLSB = 256)

        bw.write_bits(1, 1); // sps_sub_layer_ordering_info_present_flag
        bw.write_ue(4); // dec_pic_buffering_minus1
        bw.write_ue(2); // num_reorder_pics
        bw.write_ue(1); // latency_increase_plus1 -> max_latency = 2 + 1 - 1 = 2

        bw.write_ue(0); // log2_min_luma_coding_block_size_minus3 = 0 -> 8
        bw.write_ue(3); // log2_diff_max_min -> CtbSizeY = 64
        bw.write_ue(0);
        bw.write_ue(3);
        bw.write_ue(0);
        bw.write_ue(0);
        bw.write_bits(0, 1); // scaling_list_enabled
        bw.write_bits(1, 1); // amp_enabled
        bw.write_bits(1, 1); // sao_enabled
        bw.write_bits(0, 1); // pcm_enabled
        bw.write_ue(0); // num_short_term_ref_pic_sets
        bw.write_bits(0, 1); // long_term_ref_pics_present_flag
        bw.write_bits(1, 1); // sps_temporal_mvp_enabled_flag
        bw.write_bits(1, 1); // strong_intra_smoothing_enabled_flag

        // VUI
        bw.write_bits(1, 1); // vui_parameters_present_flag
        bw.write_bits(1, 1); // aspect_ratio_info_present_flag
        bw.write_bits(1, 8); // 1:1
        bw.write_bits(0, 1); // overscan_info_present_flag
        bw.write_bits(1, 1); // video_signal_type_present_flag
        bw.write_bits(5, 3); // unspecified
        bw.write_bits(0, 1); // limited range
        bw.write_bits(1, 1); // colour_description_present_flag
        bw.write_bits(1, 8); // BT.709 primaries
        bw.write_bits(1, 8); // BT.709 transfer
        bw.write_bits(1, 8); // BT.709 matrix
        bw.write_bits(0, 1); // chroma_loc_info_present_flag
        bw.write_bits(0, 1); // neutral_chroma_indication_flag
        bw.write_bits(0, 1); // field_seq_flag
        bw.write_bits(1, 1); // frame_field_info_present_flag
        bw.write_bits(0, 1); // default_display_window_flag
        bw.write_bits(1, 1); // vui_timing_info_present_flag
        bw.write_bits(1001, 32);
        bw.write_bits(24000, 32);
        bw.finish()
    }

    fn build_test_pps() -> Vec<u8> {
        let mut bw = BitWriter::new();
        // NAL header: PPS (34), layer 0, tid 1
        bw.write_bits(0, 1);
        bw.write_bits(hevc_nal_type::PPS as u32, 6);
        bw.write_bits(0, 6);
        bw.write_bits(1, 3);

        bw.write_ue(3); // pps_id = 3
        bw.write_ue(0); // sps_id = 0
        bw.write_bits(0, 1); // dependent_slice_segments_enabled
        bw.write_bits(1, 1); // output_flag_present
        bw.write_bits(0, 3); // num_extra_slice_header_bits
        bw.write_bits(0, 1); // sign_data_hiding_enabled
        bw.write_bits(0, 1); // cabac_init_present
        bw.write_ue(0); // num_ref_idx_l0_default_active_minus1
        bw.write_ue(0); // num_ref_idx_l1_default_active_minus1
        bw.write_se(0); // init_qp_minus26
        bw.write_bits(0, 1);
        bw.write_bits(0, 1);
        bw.write_bits(0, 1);
        bw.write_se(-2); // cb_qp_offset
        bw.write_se(2); // cr_qp_offset
        bw.write_bits(0, 1);
        bw.write_bits(0, 1);
        bw.write_bits(0, 1);
        bw.write_bits(0, 1);
        bw.write_bits(0, 1); // tiles_enabled_flag
        bw.write_bits(0, 1); // entropy_coding_sync_enabled_flag
        bw.write_bits(1, 1); // loop_filter_across_slices
        bw.write_bits(0, 1); // deblocking_filter_control_present
        bw.write_bits(0, 1); // scaling_list_data_present
        bw.write_bits(0, 1); // lists_modification_present
        bw.write_ue(0); // log2_parallel_merge_level_minus2
        bw.write_bits(0, 1); // slice_header_extension_present
        bw.write_bits(0, 1); // pps_extension_present
        bw.finish()
    }

    #[test]
    fn test_decode_vps_sps_pps_and_queries() {
        let vps_bytes = build_test_vps();
        let sps_bytes = build_test_sps();
        let pps_bytes = build_test_pps();

        assert_eq!(hevc_get_xps_id(&vps_bytes), Some(0));
        assert_eq!(hevc_get_xps_id(&sps_bytes), Some(0));
        assert_eq!(hevc_get_xps_id(&pps_bytes), Some(3));

        let vps = hevc_decode_vps(&vps_bytes, false).expect("VPS decode");
        let sps = hevc_decode_sps(&sps_bytes, false).expect("SPS decode");
        let pps = hevc_decode_pps(&pps_bytes, false).expect("PPS decode");

        assert_eq!(hevc_get_sps_vps_id(&sps), 0);
        assert_eq!(hevc_get_pps_sps_id(&pps), 0);
        assert_eq!(hevc_get_sps_profile_tier_level(&sps), Some((2, 123)));
        assert_eq!(hevc_get_vlc_profile(&sps), VlcHevcProfile::MAIN_10);

        let size = hevc_get_picture_size(&sps).expect("picture size");
        assert_eq!(size.w, 1920);
        assert_eq!(size.h, 1088);
        assert_eq!(size.vw, 1920);
        assert_eq!(size.vh, 1080);

        assert_eq!(hevc_get_frame_rate(&sps, Some(&vps)), Some((24000, 1001)));
        assert_eq!(hevc_get_aspect_ratio(&sps), Some((1, 1)));

        let col = hevc_get_colorimetry(&sps).expect("colorimetry");
        assert_eq!(col.primaries, VideoColorPrimaries::Bt709);
        assert_eq!(col.transfer, VideoTransferFunc::Bt709);
        assert_eq!(col.colorspace, VideoColorSpace::Bt709);
        assert_eq!(col.full_range, VideoColorRange::Limited);

        let dpb = hevc_get_dpb_values(&sps);
        assert_eq!(dpb.max_num_reorder_pics, 2);
        assert_eq!(dpb.max_latency_pics, 2);
        assert_eq!(dpb.max_dec_pic_buffering, 5);
    }

    #[test]
    fn test_hvcc_dcr_roundtrip() {
        let vps = build_test_vps();
        let sps = build_test_sps();
        let pps = build_test_pps();

        let params = HevcDcrParams {
            vps: &[&vps],
            sps: &[&sps],
            pps: &[&pps],
            seipref: &[],
            seisuff: &[],
            values: None,
        };

        let dcr = hevc_create_dcr(&params, 4, true).expect("create dcr");
        assert!(hevc_is_hvcc(&dcr));
        assert_eq!(hevc_get_nal_length_size(&dcr), 4);

        let pl = hevc_get_profile_level(&dcr).expect("profile level");
        assert_eq!(pl.profile, 2);
        assert_eq!(pl.level, 123);
        assert_eq!(pl.nal_length_size, 4);

        let (annexb, nls) = hevc_hvcc_to_annexb_nal(&dcr).expect("hvcc to annexb");
        assert_eq!(nls, 4);
        let expected_len = (4 + vps.len()) + (4 + sps.len()) + (4 + pps.len());
        assert_eq!(annexb.len(), expected_len);
        assert_eq!(&annexb[0..4], &ANNEXB_STARTCODE4);
        assert_eq!(&annexb[4..4 + vps.len()], &vps[..]);
    }

    #[test]
    fn test_slice_header_and_poc_wraparound() {
        let sps = hevc_decode_sps(&build_test_sps(), false).expect("SPS");
        let pps = hevc_decode_pps(&build_test_pps(), false).expect("PPS");

        let build_slice = |nal_type: u8, slice_type: HevcSliceType, poc_lsb: u32| -> Vec<u8> {
            let mut bw = BitWriter::new();
            bw.write_bits(0, 1);
            bw.write_bits(nal_type as u32, 6);
            bw.write_bits(0, 6);
            bw.write_bits(1, 3);
            bw.write_bits(1, 1); // first_slice_segment_in_pic_flag
            if (hevc_nal_type::BLA_W_LP..=hevc_nal_type::IRAP_VCL23).contains(&nal_type) {
                bw.write_bits(0, 1); // no_output_of_prior_pics_flag
            }
            bw.write_ue(3); // pps_id
            bw.write_ue(slice_type as u32);
            bw.write_bits(1, 1); // pic_output_flag
            if nal_type != hevc_nal_type::IDR_W_RADL && nal_type != hevc_nal_type::IDR_N_LP {
                bw.write_bits(poc_lsb, 8);
            }
            bw.finish()
        };

        let lookup = |pps_id: u8| {
            if pps_id == 3 {
                MatchedXps {
                    pps: Some(&pps),
                    sps: Some(&sps),
                    vps: None,
                }
            } else {
                MatchedXps::default()
            }
        };

        let mut ctx = HevcPocCtx::new();
        let idr = hevc_decode_slice_header(
            &build_slice(hevc_nal_type::IDR_W_RADL, HevcSliceType::I, 0),
            false,
            lookup,
        )
        .expect("IDR slice");
        assert!(hevc_nal_is_irap(idr.nal_type));
        assert!(hevc_get_irap_no_rasl_output_flag(idr.nal_type, &ctx));
        assert_eq!(hevc_get_slice_type(&idr), Some(HevcSliceType::I));
        assert!(hevc_get_slice_pic_output(&idr));
        assert_eq!(hevc_compute_picture_order_count(&sps, &idr, &mut ctx), 0);

        let trail_250 = hevc_decode_slice_header(
            &build_slice(hevc_nal_type::TRAIL_R, HevcSliceType::P, 250),
            false,
            lookup,
        )
        .expect("TRAIL_R 250");
        // orderDiff = 250 > 256 / 2 = 128 -> pocMSB = -256 -> POC = -6
        assert_eq!(hevc_compute_picture_order_count(&sps, &trail_250, &mut ctx), -6);

        let trail_2 = hevc_decode_slice_header(
            &build_slice(hevc_nal_type::TRAIL_R, HevcSliceType::P, 2),
            false,
            lookup,
        )
        .expect("TRAIL_R 2");
        // orderDiff = 2 - 250 = -248; -orderDiff >= 128 -> pocMSB = 0 -> POC = 2
        assert_eq!(hevc_compute_picture_order_count(&sps, &trail_2, &mut ctx), 2);
    }

    #[test]
    fn test_ep3b_and_sei_timing() {
        // 0x00 0x00 0x03 0x01 -> 0x00 0x00 0x01
        let escaped = [0x42, 0x00, 0x00, 0x03, 0x01];
        let mut bs = Bs::new_ep3b(&escaped);
        assert_eq!(bs.read(8), 0x42);
        assert_eq!(bs.read(8), 0x00);
        assert_eq!(bs.read(8), 0x00);
        assert_eq!(bs.read(8), 0x01);
        assert!(!bs.error());

        let mut sps = hevc_decode_sps(&build_test_sps(), false).expect("SPS");
        // pic_struct = 3 (top-bottom, 2 clock ts), source_scan_type = 0 (interlaced)
        let sei_bytes = [0b0011_0000];
        let mut sei_bs = Bs::new(&sei_bytes);
        let timing = hevc_decode_sei_pic_timing(&mut sei_bs, &sps).expect("pic timing");
        assert!(hevc_frame_is_progressive(&sps, Some(&timing)));
        sps.profile_tier_level.general.interlaced_source_flag = 1;
        assert!(!hevc_frame_is_progressive(&sps, Some(&timing)));
        assert_eq!(hevc_get_num_clock_ts(&sps, Some(&timing)), 2);

        let mut reco = HevcSeiRecoveryPoint::default();
        let reco_bytes = [0b0010_0000]; // ue = 3 -> se = 2
        let mut reco_bs = Bs::new(&reco_bytes);
        assert!(hevc_decode_sei_recovery_point(&mut reco_bs, &mut reco));
        assert_eq!(reco.frames, 2);
    }

    #[test]
    fn test_invalid_inputs_rejected() {
        assert!(!hevc_is_hvcc(&[1, 2, 3]));
        assert!(hevc_hvcc_to_annexb_nal(&[0u8; 10]).is_none());

        let mut bad_hvcc = [1u8; HEVC_MIN_HVCC_SIZE];
        bad_hvcc[21] = 2; // length_size == 3 (invalid)
        assert!(hevc_hvcc_to_annexb_nal(&bad_hvcc).is_none());

        assert!(hevc_get_xps_id(&[0x40, 0x01]).is_none());
        assert!(hevc_create_dcr(&HevcDcrParams::default(), 3, false).is_none());
        assert!(hevc_decode_pps(&[0x44, 0x01], false).is_none());
    }
}
