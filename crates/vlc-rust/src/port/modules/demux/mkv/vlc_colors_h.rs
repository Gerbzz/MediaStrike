//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/vlc_colors.h`
//! (ISO/IEC 23001-8 to VLC colorimetry conversion interface).
//!
//! Upstream provenance:
//! - File: `modules/demux/mkv/vlc_colors.h`
//! - License: `LGPL-2.1-or-later`
//! - Copyright © 2023 Videolabs, VLC authors and VideoLAN
//! - Authors: Steve Lhomme `<robux4@videolabs.io>`
//!
//! This module is 100% self-contained safe Rust and embeds the corresponding
//! `vlc_es.h` colorimetry enums and ISO/IEC 23001-8 mapping tables so all three
//! declared conversion functions are directly usable without external C headers.

#![allow(non_camel_case_types)]

#[allow(unused_imports)]
use crate::prelude::*;

/// Video color primaries (chromaticities), mirroring `video_color_primaries_t`
/// from `include/vlc_es.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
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
    pub const MAX: Self = Self::Fcc1953;
}

/// C-compatible alias for `video_color_primaries_t`.
pub type video_color_primaries_t = VideoColorPrimaries;

pub const COLOR_PRIMARIES_UNDEF: video_color_primaries_t = VideoColorPrimaries::Undef;
pub const COLOR_PRIMARIES_BT601_525: video_color_primaries_t = VideoColorPrimaries::Bt601_525;
pub const COLOR_PRIMARIES_BT601_625: video_color_primaries_t = VideoColorPrimaries::Bt601_625;
pub const COLOR_PRIMARIES_BT709: video_color_primaries_t = VideoColorPrimaries::Bt709;
pub const COLOR_PRIMARIES_BT2020: video_color_primaries_t = VideoColorPrimaries::Bt2020;
pub const COLOR_PRIMARIES_DCI_P3: video_color_primaries_t = VideoColorPrimaries::DciP3;
pub const COLOR_PRIMARIES_FCC1953: video_color_primaries_t = VideoColorPrimaries::Fcc1953;
pub const COLOR_PRIMARIES_SRGB: video_color_primaries_t = VideoColorPrimaries::SRGB;
pub const COLOR_PRIMARIES_SMTPE_170: video_color_primaries_t = VideoColorPrimaries::SMTPE_170;
pub const COLOR_PRIMARIES_SMTPE_240: video_color_primaries_t = VideoColorPrimaries::SMTPE_240;
pub const COLOR_PRIMARIES_SMTPE_RP145: video_color_primaries_t = VideoColorPrimaries::SMTPE_RP145;
pub const COLOR_PRIMARIES_EBU_3213: video_color_primaries_t = VideoColorPrimaries::EBU_3213;
pub const COLOR_PRIMARIES_BT470_BG: video_color_primaries_t = VideoColorPrimaries::BT470_BG;
pub const COLOR_PRIMARIES_BT470_M: video_color_primaries_t = VideoColorPrimaries::BT470_M;
pub const COLOR_PRIMARIES_MAX: video_color_primaries_t = VideoColorPrimaries::MAX;

/// Video transfer functions, mirroring `video_transfer_func_t` from `include/vlc_es.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoTransferFunc {
    #[default]
    Undef = 0,
    Linear = 1,
    /// Gamma 2.2 / sRGB transfer function.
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
    pub const MAX: Self = Self::Hlg;
}

/// C-compatible alias for `video_transfer_func_t`.
pub type video_transfer_func_t = VideoTransferFunc;

pub const TRANSFER_FUNC_UNDEF: video_transfer_func_t = VideoTransferFunc::Undef;
pub const TRANSFER_FUNC_LINEAR: video_transfer_func_t = VideoTransferFunc::Linear;
pub const TRANSFER_FUNC_SRGB: video_transfer_func_t = VideoTransferFunc::Srgb;
pub const TRANSFER_FUNC_BT470_BG: video_transfer_func_t = VideoTransferFunc::Bt470Bg;
pub const TRANSFER_FUNC_BT470_M: video_transfer_func_t = VideoTransferFunc::Bt470M;
pub const TRANSFER_FUNC_BT709: video_transfer_func_t = VideoTransferFunc::Bt709;
pub const TRANSFER_FUNC_SMPTE_ST2084: video_transfer_func_t = VideoTransferFunc::SmpteSt2084;
pub const TRANSFER_FUNC_SMPTE_240: video_transfer_func_t = VideoTransferFunc::Smpte240;
pub const TRANSFER_FUNC_HLG: video_transfer_func_t = VideoTransferFunc::Hlg;
pub const TRANSFER_FUNC_BT2020: video_transfer_func_t = VideoTransferFunc::BT2020;
pub const TRANSFER_FUNC_SMPTE_170: video_transfer_func_t = VideoTransferFunc::SMPTE_170;
pub const TRANSFER_FUNC_SMPTE_274: video_transfer_func_t = VideoTransferFunc::SMPTE_274;
pub const TRANSFER_FUNC_SMPTE_293: video_transfer_func_t = VideoTransferFunc::SMPTE_293;
pub const TRANSFER_FUNC_SMPTE_296: video_transfer_func_t = VideoTransferFunc::SMPTE_296;
pub const TRANSFER_FUNC_ARIB_B67: video_transfer_func_t = VideoTransferFunc::ARIB_B67;
pub const TRANSFER_FUNC_MAX: video_transfer_func_t = VideoTransferFunc::MAX;

/// Video YCbCr color space (matrix coefficients), mirroring `video_color_space_t`
/// from `include/vlc_es.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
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
    pub const MAX: Self = Self::Bt2020;
}

/// C-compatible alias for `video_color_space_t`.
pub type video_color_space_t = VideoColorSpace;

pub const COLOR_SPACE_UNDEF: video_color_space_t = VideoColorSpace::Undef;
pub const COLOR_SPACE_BT601: video_color_space_t = VideoColorSpace::Bt601;
pub const COLOR_SPACE_BT709: video_color_space_t = VideoColorSpace::Bt709;
pub const COLOR_SPACE_BT2020: video_color_space_t = VideoColorSpace::Bt2020;
pub const COLOR_SPACE_SRGB: video_color_space_t = VideoColorSpace::SRGB;
pub const COLOR_SPACE_SMPTE_170: video_color_space_t = VideoColorSpace::SMPTE_170;
pub const COLOR_SPACE_SMPTE_240: video_color_space_t = VideoColorSpace::SMPTE_240;
pub const COLOR_SPACE_MAX: video_color_space_t = VideoColorSpace::MAX;

const ISO_23001_8_TC_TO_VLC_XFER_TABLE: [video_transfer_func_t; 19] = [
    TRANSFER_FUNC_UNDEF,        // 0: Reserved
    TRANSFER_FUNC_BT709,        // 1: BT.709
    TRANSFER_FUNC_UNDEF,        // 2: Unspecified
    TRANSFER_FUNC_UNDEF,        // 3: Reserved
    TRANSFER_FUNC_BT470_M,      // 4: BT.470 M
    TRANSFER_FUNC_BT470_BG,     // 5: BT.470 B/G
    TRANSFER_FUNC_BT709,        // 6: BT.601
    TRANSFER_FUNC_SMPTE_240,    // 7: SMPTE 240M
    TRANSFER_FUNC_LINEAR,       // 8: Linear
    TRANSFER_FUNC_UNDEF,        // 9: Log 100
    TRANSFER_FUNC_UNDEF,        // 10: Log 100 sqrt(10)
    TRANSFER_FUNC_UNDEF,        // 11: IEC 61966
    TRANSFER_FUNC_UNDEF,        // 12: BT.1361
    TRANSFER_FUNC_SRGB,         // 13: sRGB
    TRANSFER_FUNC_BT2020,       // 14: BT.2020 10-bit
    TRANSFER_FUNC_BT2020,       // 15: BT.2020 12-bit
    TRANSFER_FUNC_SMPTE_ST2084, // 16: SMPTE ST 2084 (PQ)
    TRANSFER_FUNC_UNDEF,        // 17: SMPTE ST 428
    TRANSFER_FUNC_HLG,          // 18: ARIB STD-B67 / BT.2100 HLG
];

const ISO_23001_8_CP_TO_VLC_PRIMARIES_TABLE: [video_color_primaries_t; 13] = [
    COLOR_PRIMARIES_UNDEF,     // 0: Reserved
    COLOR_PRIMARIES_BT709,     // 1: BT.709
    COLOR_PRIMARIES_UNDEF,     // 2: Unspecified
    COLOR_PRIMARIES_UNDEF,     // 3: Reserved
    COLOR_PRIMARIES_BT470_M,   // 4: BT.470 M
    COLOR_PRIMARIES_BT470_BG,  // 5: BT.470 B/G
    COLOR_PRIMARIES_SMTPE_170, // 6: BT.601 / SMPTE 170M
    COLOR_PRIMARIES_SMTPE_240, // 7: SMPTE 240M
    COLOR_PRIMARIES_UNDEF,     // 8: Generic film
    COLOR_PRIMARIES_BT2020,    // 9: BT.2020 / BT.2100
    COLOR_PRIMARIES_UNDEF,     // 10: SMPTE ST 428 (XYZ)
    COLOR_PRIMARIES_UNDEF,     // 11: SMPTE RP 431-2
    COLOR_PRIMARIES_DCI_P3,    // 12: SMPTE EG 432-1 (Display P3)
];

const ISO_23001_8_CP_EBU_3213: u8 = 22;

const ISO_23001_8_MC_TO_VLC_COEFFS_TABLE: [video_color_space_t; 15] = [
    COLOR_SPACE_UNDEF,  // 0: Identity (RGB)
    COLOR_SPACE_BT709,  // 1: BT.709
    COLOR_SPACE_UNDEF,  // 2: Unspecified
    COLOR_SPACE_UNDEF,  // 3: Reserved
    COLOR_SPACE_UNDEF,  // 4: FCC
    COLOR_SPACE_BT601,  // 5: BT.470 B/G
    COLOR_SPACE_BT601,  // 6: BT.601 / SMPTE 170M
    COLOR_SPACE_UNDEF,  // 7: SMPTE 240M
    COLOR_SPACE_UNDEF,  // 8: YCgCo
    COLOR_SPACE_BT2020, // 9: BT.2020 non-constant luminance
    COLOR_SPACE_BT2020, // 10: BT.2020 constant luminance
    COLOR_SPACE_UNDEF,  // 11: SMPTE ST 2085
    COLOR_SPACE_UNDEF,  // 12: Chromaticity-derived NCL
    COLOR_SPACE_UNDEF,  // 13: Chromaticity-derived CL
    COLOR_SPACE_UNDEF,  // 14: ICtCp
];

/// Converts an ISO/IEC 23001-8 transfer characteristics code (`TransferCharacteristics`)
/// to VLC's [`video_transfer_func_t`].
pub const fn iso_23001_transfer_to_vlc(iso_transfer: u8) -> video_transfer_func_t {
    let idx = iso_transfer as usize;
    if idx < ISO_23001_8_TC_TO_VLC_XFER_TABLE.len() {
        ISO_23001_8_TC_TO_VLC_XFER_TABLE[idx]
    } else {
        TRANSFER_FUNC_UNDEF
    }
}

/// Converts an ISO/IEC 23001-8 colour primaries code (`Primaries`)
/// to VLC's [`video_color_primaries_t`].
pub const fn iso_23001_primaries_to_vlc(iso_primaries: u8) -> video_color_primaries_t {
    if iso_primaries == ISO_23001_8_CP_EBU_3213 {
        return COLOR_PRIMARIES_EBU_3213;
    }
    let idx = iso_primaries as usize;
    if idx < ISO_23001_8_CP_TO_VLC_PRIMARIES_TABLE.len() {
        ISO_23001_8_CP_TO_VLC_PRIMARIES_TABLE[idx]
    } else {
        COLOR_PRIMARIES_UNDEF
    }
}

/// Converts an ISO/IEC 23001-8 matrix coefficients code (`MatrixCoefficients`)
/// to VLC's [`video_color_space_t`].
pub const fn iso_23001_matrix_coeffs_to_vlc(iso_coefs: u8) -> video_color_space_t {
    let idx = iso_coefs as usize;
    if idx < ISO_23001_8_MC_TO_VLC_COEFFS_TABLE.len() {
        ISO_23001_8_MC_TO_VLC_COEFFS_TABLE[idx]
    } else {
        COLOR_SPACE_UNDEF
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_iso_23001_transfer_to_vlc() {
        assert_eq!(iso_23001_transfer_to_vlc(1), TRANSFER_FUNC_BT709);
        assert_eq!(iso_23001_transfer_to_vlc(4), TRANSFER_FUNC_BT470_M);
        assert_eq!(iso_23001_transfer_to_vlc(5), TRANSFER_FUNC_BT470_BG);
        assert_eq!(iso_23001_transfer_to_vlc(8), TRANSFER_FUNC_LINEAR);
        assert_eq!(iso_23001_transfer_to_vlc(13), TRANSFER_FUNC_SRGB);
        assert_eq!(iso_23001_transfer_to_vlc(14), TRANSFER_FUNC_BT2020);
        assert_eq!(iso_23001_transfer_to_vlc(16), TRANSFER_FUNC_SMPTE_ST2084);
        assert_eq!(iso_23001_transfer_to_vlc(18), TRANSFER_FUNC_HLG);
        assert_eq!(iso_23001_transfer_to_vlc(2), TRANSFER_FUNC_UNDEF);
        assert_eq!(iso_23001_transfer_to_vlc(255), TRANSFER_FUNC_UNDEF);
    }

    #[test]
    fn test_iso_23001_primaries_to_vlc() {
        assert_eq!(iso_23001_primaries_to_vlc(1), COLOR_PRIMARIES_BT709);
        assert_eq!(iso_23001_primaries_to_vlc(4), COLOR_PRIMARIES_BT470_M);
        assert_eq!(iso_23001_primaries_to_vlc(5), COLOR_PRIMARIES_BT470_BG);
        assert_eq!(iso_23001_primaries_to_vlc(6), COLOR_PRIMARIES_SMTPE_170);
        assert_eq!(iso_23001_primaries_to_vlc(9), COLOR_PRIMARIES_BT2020);
        assert_eq!(iso_23001_primaries_to_vlc(12), COLOR_PRIMARIES_DCI_P3);
        assert_eq!(iso_23001_primaries_to_vlc(22), COLOR_PRIMARIES_EBU_3213);
        assert_eq!(iso_23001_primaries_to_vlc(0), COLOR_PRIMARIES_UNDEF);
        assert_eq!(iso_23001_primaries_to_vlc(21), COLOR_PRIMARIES_UNDEF);
        assert_eq!(iso_23001_primaries_to_vlc(255), COLOR_PRIMARIES_UNDEF);
    }

    #[test]
    fn test_iso_23001_matrix_coeffs_to_vlc() {
        assert_eq!(iso_23001_matrix_coeffs_to_vlc(0), COLOR_SPACE_UNDEF);
        assert_eq!(iso_23001_matrix_coeffs_to_vlc(1), COLOR_SPACE_BT709);
        assert_eq!(iso_23001_matrix_coeffs_to_vlc(5), COLOR_SPACE_BT601);
        assert_eq!(iso_23001_matrix_coeffs_to_vlc(6), COLOR_SPACE_BT601);
        assert_eq!(iso_23001_matrix_coeffs_to_vlc(9), COLOR_SPACE_BT2020);
        assert_eq!(iso_23001_matrix_coeffs_to_vlc(10), COLOR_SPACE_BT2020);
        assert_eq!(iso_23001_matrix_coeffs_to_vlc(14), COLOR_SPACE_UNDEF);
        assert_eq!(iso_23001_matrix_coeffs_to_vlc(255), COLOR_SPACE_UNDEF);
    }
}
