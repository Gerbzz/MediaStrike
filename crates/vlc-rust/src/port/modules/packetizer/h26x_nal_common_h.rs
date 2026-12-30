//! Pure-Rust port of `videolan/vlc` `modules/packetizer/h26x_nal_common.h`.
//!
//! Copyright © 2010-2024 VideoLabs, VideoLAN and VLC Authors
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

#![allow(unused_imports)]

use crate::prelude::*;

pub type NalU1 = u8;
pub type NalU2 = u8;
pub type NalU3 = u8;
pub type NalU4 = u8;
pub type NalU5 = u8;
pub type NalU6 = u8;
pub type NalU7 = u8;
pub type NalU8 = u8;
pub type NalSe = i32;
pub type NalUe = u32;

/// Fast integer base-2 logarithm (`vlc_log2`), returning `0` when `v == 0`.
#[inline]
pub const fn vlc_log2(mut v: u32) -> u32 {
    const VLC_LOG2_TABLE: [u32; 16] = [0, 0, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3];
    let mut n = 0u32;
    if (v & 0xffff_0000) != 0 {
        v >>= 16;
        n += 16;
    }
    if (v & 0xff00) != 0 {
        v >>= 8;
        n += 8;
    }
    if (v & 0xf0) != 0 {
        v >>= 4;
        n += 4;
    }
    n + VLC_LOG2_TABLE[v as usize]
}

/// H.26x conformance cropping window (`h26x_conf_window_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H26xConfWindow {
    pub left_offset: NalUe,
    pub right_offset: NalUe,
    pub top_offset: NalUe,
    pub bottom_offset: NalUe,
}

/// Computed picture dimensions and visible crop rectangle from `h26x_get_picture_size`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H26xPictureSize {
    pub x_offset: u32,
    pub y_offset: u32,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

/// Computes full and visible picture dimensions from chroma format and conformance window.
///
/// Mirrors `h26x_get_picture_size`. Returns `None` if `chroma_format_idc > 3` or if
/// cropping offsets exceed the coded picture dimensions.
#[inline]
pub fn h26x_get_picture_size(
    chroma_format_idc: NalU2,
    pic_width_in_luma_samples: NalUe,
    pic_height_in_luma_samples: NalUe,
    conf_win: &H26xConfWindow,
) -> Option<H26xPictureSize> {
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

    let crop_w = conf_win
        .left_offset
        .checked_add(conf_win.right_offset)?
        .checked_mul(sub_w)?;
    let crop_h = conf_win
        .bottom_offset
        .checked_add(conf_win.top_offset)?
        .checked_mul(sub_h)?;

    let vw = w.checked_sub(crop_w)?;
    let vh = h.checked_sub(crop_h)?;

    Some(H26xPictureSize {
        x_offset: ox,
        y_offset: oy,
        width: w,
        height: h,
        visible_width: vw,
        visible_height: vh,
    })
}

/// H.26x VUI sample aspect ratio parameters (`h26x_aspect_ratio_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H26xAspectRatio {
    pub aspect_ratio_idc: NalU8,
    pub sar_width: u16,
    pub sar_height: u16,
}

/// Resolves H.26x VUI aspect ratio indicator into a rational `(num, den)` pair (`VlcRational`).
///
/// Mirrors `h26x_get_aspect_ratio`. Returns `None` for unspecified (`0`) or reserved (`17..=254`)
/// `aspect_ratio_idc` values.
#[inline]
pub fn h26x_get_aspect_ratio(ar: &H26xAspectRatio) -> Option<VlcRational> {
    if ar.aspect_ratio_idc != 255 {
        const AR_TABLE: [[u32; 2]; 16] = [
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
        let pair = AR_TABLE[(ar.aspect_ratio_idc - 1) as usize];
        Some(VlcRational::new(pair[0], pair[1]))
    } else {
        Some(VlcRational::new(ar.sar_width as u32, ar.sar_height as u32))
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

/// Video transfer functions (`video_transfer_func_t` in `vlc_es.h`).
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

/// Video sample value range (`video_color_range_t` in `vlc_es.h`).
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

/// Maps ISO/IEC 23001-8 colour primaries code to `VideoColorPrimaries`.
#[inline]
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

/// Maps ISO/IEC 23001-8 transfer characteristics code to `VideoTransferFunc`.
#[inline]
pub const fn iso_23001_8_tc_to_vlc_xfer(v: u8) -> VideoTransferFunc {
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

/// Maps ISO/IEC 23001-8 matrix coefficients code to `VideoColorSpace`.
#[inline]
pub const fn iso_23001_8_mc_to_vlc_coeffs(v: u8) -> VideoColorSpace {
    match v {
        1 => VideoColorSpace::Bt709,
        5 | 6 => VideoColorSpace::Bt601,
        9 | 10 => VideoColorSpace::Bt2020,
        _ => VideoColorSpace::Undef,
    }
}

/// H.26x VUI colour description (`h26x_colour_description_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H26xColourDescription {
    pub colour_primaries: NalU8,
    pub transfer_characteristics: NalU8,
    pub matrix_coeffs: NalU8,
    pub full_range_flag: NalU1,
}

/// Resolved VLC colorimetry fields from `h26x_get_colorimetry`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H26xColorimetry {
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub colorspace: VideoColorSpace,
    pub full_range: VideoColorRange,
}

/// Converts ISO/IEC 23001-8 H.26x VUI colour metadata into VLC colorimetry enums.
///
/// Mirrors `h26x_get_colorimetry`.
#[inline]
pub const fn h26x_get_colorimetry(colour: &H26xColourDescription) -> H26xColorimetry {
    H26xColorimetry {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vlc_log2() {
        assert_eq!(vlc_log2(0), 0);
        assert_eq!(vlc_log2(1), 0);
        assert_eq!(vlc_log2(2), 1);
        assert_eq!(vlc_log2(3), 1);
        assert_eq!(vlc_log2(15), 3);
        assert_eq!(vlc_log2(16), 4);
        assert_eq!(vlc_log2(256), 8);
        assert_eq!(vlc_log2(0x8000_0000), 31);
        assert_eq!(vlc_log2(u32::MAX), 31);
    }

    #[test]
    fn test_h26x_get_picture_size() {
        // 4:2:0 (idc = 1) has SubWidthC = 2, SubHeightC = 2
        let win = H26xConfWindow {
            left_offset: 0,
            right_offset: 0,
            top_offset: 0,
            bottom_offset: 4,
        };
        let sz = h26x_get_picture_size(1, 1920, 1088, &win).expect("valid crop");
        assert_eq!(sz.x_offset, 0);
        assert_eq!(sz.y_offset, 0);
        assert_eq!(sz.width, 1920);
        assert_eq!(sz.height, 1088);
        assert_eq!(sz.visible_width, 1920);
        assert_eq!(sz.visible_height, 1080);

        // Invalid chroma_format_idc > 3
        assert!(h26x_get_picture_size(4, 1920, 1080, &win).is_none());

        // Underflow / crop larger than picture
        let bad_win = H26xConfWindow {
            left_offset: 500,
            right_offset: 500,
            top_offset: 0,
            bottom_offset: 0,
        };
        assert!(h26x_get_picture_size(1, 1920, 1080, &bad_win).is_none());
    }

    #[test]
    fn test_h26x_get_aspect_ratio() {
        assert!(h26x_get_aspect_ratio(&H26xAspectRatio {
            aspect_ratio_idc: 0,
            sar_width: 0,
            sar_height: 0,
        })
        .is_none());
        assert!(h26x_get_aspect_ratio(&H26xAspectRatio {
            aspect_ratio_idc: 17,
            sar_width: 0,
            sar_height: 0,
        })
        .is_none());

        assert_eq!(
            h26x_get_aspect_ratio(&H26xAspectRatio {
                aspect_ratio_idc: 1,
                sar_width: 0,
                sar_height: 0,
            }),
            Some(VlcRational::new(1, 1))
        );
        assert_eq!(
            h26x_get_aspect_ratio(&H26xAspectRatio {
                aspect_ratio_idc: 16,
                sar_width: 0,
                sar_height: 0,
            }),
            Some(VlcRational::new(2, 1))
        );
        assert_eq!(
            h26x_get_aspect_ratio(&H26xAspectRatio {
                aspect_ratio_idc: 255,
                sar_width: 64,
                sar_height: 45,
            }),
            Some(VlcRational::new(64, 45))
        );
    }

    #[test]
    fn test_h26x_get_colorimetry() {
        let bt2020_pq = H26xColourDescription {
            colour_primaries: 9,
            transfer_characteristics: 16,
            matrix_coeffs: 9,
            full_range_flag: 0,
        };
        assert_eq!(
            h26x_get_colorimetry(&bt2020_pq),
            H26xColorimetry {
                primaries: VideoColorPrimaries::Bt2020,
                transfer: VideoTransferFunc::SmpteSt2084,
                colorspace: VideoColorSpace::Bt2020,
                full_range: VideoColorRange::Limited,
            }
        );

        let full_srgb = H26xColourDescription {
            colour_primaries: 1,
            transfer_characteristics: 13,
            matrix_coeffs: 1,
            full_range_flag: 1,
        };
        assert_eq!(
            h26x_get_colorimetry(&full_srgb),
            H26xColorimetry {
                primaries: VideoColorPrimaries::Bt709,
                transfer: VideoTransferFunc::Srgb,
                colorspace: VideoColorSpace::Bt709,
                full_range: VideoColorRange::Full,
            }
        );

        let ebu = H26xColourDescription {
            colour_primaries: 22,
            transfer_characteristics: 18,
            matrix_coeffs: 6,
            full_range_flag: 0,
        };
        assert_eq!(
            h26x_get_colorimetry(&ebu),
            H26xColorimetry {
                primaries: VideoColorPrimaries::EBU_3213,
                transfer: VideoTransferFunc::Hlg,
                colorspace: VideoColorSpace::Bt601,
                full_range: VideoColorRange::Limited,
            }
        );
    }
}
