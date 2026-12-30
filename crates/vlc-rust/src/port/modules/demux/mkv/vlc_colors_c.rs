//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/vlc_colors.c`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/mkv/vlc_colors.c` (and its declarations in
//!   `modules/demux/mkv/vlc_colors.h` plus the ISO/IEC 23001-8 tables in
//!   `modules/packetizer/iso_color_tables.h` and `include/vlc_es.h`)
//! - Copyright © 2018, 2023 Videolabs, VLC authors and VideoLAN
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later
//!
//! Converts ISO/IEC 23001-8 (H.26x / AV1 / Matroska `Colour`) numeric color
//! primaries, transfer characteristics, and matrix coefficients into VLC's
//! `VideoColorPrimaries`, `VideoTransferFunc`, and `VideoColorSpace` enums.

#[allow(unused_imports)]
use crate::prelude::*;

/// VLC video color primaries (`video_color_primaries_t` in `include/vlc_es.h`).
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
    pub const MAX: Self = Self::Fcc1953;
}

/// VLC video transfer functions (`video_transfer_func_t` in `include/vlc_es.h`).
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
    pub const MAX: Self = Self::Hlg;
}

/// VLC video color space / YCbCr matrix (`video_color_space_t` in `include/vlc_es.h`).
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
    pub const MAX: Self = Self::Bt2020;
}

/// ISO/IEC 23001-8 colour primaries (`enum iso_23001_8_cp`).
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

/// ISO/IEC 23001-8 transfer characteristics (`enum iso_23001_8_tc`).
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

/// ISO/IEC 23001-8 matrix coefficients (`enum iso_23001_8_mc`).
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

const ISO_23001_8_CP_TO_VLC_PRIMARIES_TABLE: [VideoColorPrimaries; 13] = [
    VideoColorPrimaries::Undef,     // 0
    VideoColorPrimaries::Bt709,     // ISO_23001_8_CP_BT_709 (1)
    VideoColorPrimaries::Undef,     // ISO_23001_8_CP_UNSPECIFIED (2)
    VideoColorPrimaries::Undef,     // ISO_23001_8_CP_RESERVED0 (3)
    VideoColorPrimaries::BT470_M,   // ISO_23001_8_CP_BT_470_M (4)
    VideoColorPrimaries::BT470_BG,  // ISO_23001_8_CP_BT_470_B_G (5)
    VideoColorPrimaries::SMTPE_170, // ISO_23001_8_CP_BT_601 (6)
    VideoColorPrimaries::SMTPE_240, // ISO_23001_8_CP_SMPTE_240 (7)
    VideoColorPrimaries::Undef,     // ISO_23001_8_CP_GENERIC_FILM (8)
    VideoColorPrimaries::Bt2020,    // ISO_23001_8_CP_BT_2020 (9)
    VideoColorPrimaries::Undef,     // ISO_23001_8_CP_XYZ (10)
    VideoColorPrimaries::Undef,     // ISO_23001_8_CP_SMPTE_431 (11)
    VideoColorPrimaries::DciP3,     // ISO_23001_8_CP_SMPTE_432 (12)
];

const ISO_23001_8_TC_TO_VLC_XFER_TABLE: [VideoTransferFunc; 19] = [
    VideoTransferFunc::Undef,       // ISO_23001_8_TC_RESERVED_0 (0)
    VideoTransferFunc::Bt709,       // ISO_23001_8_TC_BT_709 (1)
    VideoTransferFunc::Undef,       // ISO_23001_8_TC_UNSPECIFIED (2)
    VideoTransferFunc::Undef,       // ISO_23001_8_TC_RESERVED_3 (3)
    VideoTransferFunc::Bt470M,      // ISO_23001_8_TC_BT_470_M (4)
    VideoTransferFunc::Bt470Bg,     // ISO_23001_8_TC_BT_470_B_G (5)
    VideoTransferFunc::Bt709,       // ISO_23001_8_TC_BT_601 (6)
    VideoTransferFunc::Smpte240,    // ISO_23001_8_TC_SMPTE_240 (7)
    VideoTransferFunc::Linear,      // ISO_23001_8_TC_LINEAR (8)
    VideoTransferFunc::Undef,       // ISO_23001_8_TC_LOG_100 (9)
    VideoTransferFunc::Undef,       // ISO_23001_8_TC_LOG_100_SQRT10 (10)
    VideoTransferFunc::Undef,       // ISO_23001_8_TC_IEC_61966 (11)
    VideoTransferFunc::Undef,       // ISO_23001_8_TC_BT_1361 (12)
    VideoTransferFunc::Srgb,        // ISO_23001_8_TC_SRGB (13)
    VideoTransferFunc::BT2020,      // ISO_23001_8_TC_BT_2020_10_BIT (14)
    VideoTransferFunc::BT2020,      // ISO_23001_8_TC_BT_2020_12_BIT (15)
    VideoTransferFunc::SmpteSt2084, // ISO_23001_8_TC_SMPTE_2084 (16)
    VideoTransferFunc::Undef,       // ISO_23001_8_TC_SMPTE_428 (17)
    VideoTransferFunc::Hlg,         // ISO_23001_8_TC_HLG (18)
];

const ISO_23001_8_MC_TO_VLC_COEFFS_TABLE: [VideoColorSpace; 15] = [
    VideoColorSpace::Undef,  // ISO_23001_8_MC_IDENTITY (0)
    VideoColorSpace::Bt709,  // ISO_23001_8_MC_BT_709 (1)
    VideoColorSpace::Undef,  // ISO_23001_8_MC_UNSPECIFIED (2)
    VideoColorSpace::Undef,  // ISO_23001_8_MC_RESERVED_3 (3)
    VideoColorSpace::Undef,  // ISO_23001_8_MC_FCC (4)
    VideoColorSpace::Bt601,  // ISO_23001_8_MC_BT_470_B_G (5)
    VideoColorSpace::Bt601,  // ISO_23001_8_MC_BT_601 (6)
    VideoColorSpace::Undef,  // ISO_23001_8_MC_SMPTE_240 (7)
    VideoColorSpace::Undef,  // ISO_23001_8_MC_SMPTE_YCGCO (8)
    VideoColorSpace::Bt2020, // ISO_23001_8_MC_BT_2020_NCL (9)
    VideoColorSpace::Bt2020, // ISO_23001_8_MC_BT_2020_CL (10)
    VideoColorSpace::Undef,  // ISO_23001_8_MC_SMPTE_2085 (11)
    VideoColorSpace::Undef,  // ISO_23001_8_MC_CHROMAT_NCL (12)
    VideoColorSpace::Undef,  // ISO_23001_8_MC_CHROMAT_CL (13)
    VideoColorSpace::Undef,  // ISO_23001_8_MC_ICTCP (14)
];

/// Converts an ISO/IEC 23001-8 colour primaries code (`uint8_t`) to VLC's
/// `VideoColorPrimaries` (`iso_23001_8_cp_to_vlc_primaries`).
pub const fn iso_23001_8_cp_to_vlc_primaries(v: u8) -> VideoColorPrimaries {
    if v == Iso23001_8Cp::Ebu3213 as u8 {
        return VideoColorPrimaries::EBU_3213;
    }
    let idx = v as usize;
    if idx < ISO_23001_8_CP_TO_VLC_PRIMARIES_TABLE.len() {
        ISO_23001_8_CP_TO_VLC_PRIMARIES_TABLE[idx]
    } else {
        VideoColorPrimaries::Undef
    }
}

/// Converts a VLC `VideoColorPrimaries` back to its canonical ISO/IEC 23001-8
/// colour primaries code (`vlc_primaries_to_iso_23001_8_cp`).
pub const fn vlc_primaries_to_iso_23001_8_cp(v: VideoColorPrimaries) -> Iso23001_8Cp {
    let mut i = 1;
    while i < ISO_23001_8_CP_TO_VLC_PRIMARIES_TABLE.len() {
        if ISO_23001_8_CP_TO_VLC_PRIMARIES_TABLE[i] as u8 == v as u8 {
            return match i {
                1 => Iso23001_8Cp::Bt709,
                2 => Iso23001_8Cp::Unspecified,
                3 => Iso23001_8Cp::Reserved0,
                4 => Iso23001_8Cp::Bt470M,
                5 => Iso23001_8Cp::Bt470BG,
                6 => Iso23001_8Cp::Bt601,
                7 => Iso23001_8Cp::Smpte240,
                8 => Iso23001_8Cp::GenericFilm,
                9 => Iso23001_8Cp::Bt2020,
                10 => Iso23001_8Cp::Xyz,
                11 => Iso23001_8Cp::Smpte431,
                12 => Iso23001_8Cp::Smpte432,
                _ => Iso23001_8Cp::Unspecified,
            };
        }
        i += 1;
    }
    if v as u8 == VideoColorPrimaries::EBU_3213 as u8 {
        Iso23001_8Cp::Ebu3213
    } else {
        Iso23001_8Cp::Unspecified
    }
}

/// Converts an ISO/IEC 23001-8 transfer characteristics code (`uint8_t`) to
/// VLC's `VideoTransferFunc` (`iso_23001_8_tc_to_vlc_xfer`).
pub const fn iso_23001_8_tc_to_vlc_xfer(v: u8) -> VideoTransferFunc {
    let idx = v as usize;
    if idx < ISO_23001_8_TC_TO_VLC_XFER_TABLE.len() {
        ISO_23001_8_TC_TO_VLC_XFER_TABLE[idx]
    } else {
        VideoTransferFunc::Undef
    }
}

/// Converts a VLC `VideoTransferFunc` back to its canonical ISO/IEC 23001-8
/// transfer characteristics code (`vlc_xfer_to_iso_23001_8_tc`).
pub const fn vlc_xfer_to_iso_23001_8_tc(v: VideoTransferFunc) -> Iso23001_8Tc {
    let mut i = 1;
    while i < ISO_23001_8_TC_TO_VLC_XFER_TABLE.len() {
        if ISO_23001_8_TC_TO_VLC_XFER_TABLE[i] as u8 == v as u8 {
            return match i {
                1 => Iso23001_8Tc::Bt709,
                2 => Iso23001_8Tc::Unspecified,
                3 => Iso23001_8Tc::Reserved3,
                4 => Iso23001_8Tc::Bt470M,
                5 => Iso23001_8Tc::Bt470BG,
                6 => Iso23001_8Tc::Bt601,
                7 => Iso23001_8Tc::Smpte240,
                8 => Iso23001_8Tc::Linear,
                9 => Iso23001_8Tc::Log100,
                10 => Iso23001_8Tc::Log100Sqrt10,
                11 => Iso23001_8Tc::Iec61966,
                12 => Iso23001_8Tc::Bt1361,
                13 => Iso23001_8Tc::Srgb,
                14 => Iso23001_8Tc::Bt2020_10Bit,
                15 => Iso23001_8Tc::Bt2020_12Bit,
                16 => Iso23001_8Tc::Smpte2084,
                17 => Iso23001_8Tc::Smpte428,
                18 => Iso23001_8Tc::Hlg,
                _ => Iso23001_8Tc::Unspecified,
            };
        }
        i += 1;
    }
    Iso23001_8Tc::Unspecified
}

/// Converts an ISO/IEC 23001-8 matrix coefficients code (`uint8_t`) to VLC's
/// `VideoColorSpace` (`iso_23001_8_mc_to_vlc_coeffs`).
pub const fn iso_23001_8_mc_to_vlc_coeffs(v: u8) -> VideoColorSpace {
    let idx = v as usize;
    if idx < ISO_23001_8_MC_TO_VLC_COEFFS_TABLE.len() {
        ISO_23001_8_MC_TO_VLC_COEFFS_TABLE[idx]
    } else {
        VideoColorSpace::Undef
    }
}

/// Converts a VLC `VideoColorSpace` back to its canonical ISO/IEC 23001-8
/// matrix coefficients code (`vlc_coeffs_to_iso_23001_8_mc`).
pub const fn vlc_coeffs_to_iso_23001_8_mc(v: VideoColorSpace) -> Iso23001_8Mc {
    let mut i = 1;
    while i < ISO_23001_8_MC_TO_VLC_COEFFS_TABLE.len() {
        if ISO_23001_8_MC_TO_VLC_COEFFS_TABLE[i] as u8 == v as u8 {
            return match i {
                1 => Iso23001_8Mc::Bt709,
                2 => Iso23001_8Mc::Unspecified,
                3 => Iso23001_8Mc::Reserved3,
                4 => Iso23001_8Mc::Fcc,
                5 => Iso23001_8Mc::Bt470BG,
                6 => Iso23001_8Mc::Bt601,
                7 => Iso23001_8Mc::Smpte240,
                8 => Iso23001_8Mc::SmpteYcgco,
                9 => Iso23001_8Mc::Bt2020Ncl,
                10 => Iso23001_8Mc::Bt2020Cl,
                11 => Iso23001_8Mc::Smpte2085,
                12 => Iso23001_8Mc::ChromatNcl,
                13 => Iso23001_8Mc::ChromatCl,
                14 => Iso23001_8Mc::Ictcp,
                _ => Iso23001_8Mc::Unspecified,
            };
        }
        i += 1;
    }
    Iso23001_8Mc::Unspecified
}

/// Port of `iso_23001_transfer_to_vlc(uint8_t iso_transfer)` from `modules/demux/mkv/vlc_colors.c`.
pub const fn iso_23001_transfer_to_vlc(iso_transfer: u8) -> VideoTransferFunc {
    iso_23001_8_tc_to_vlc_xfer(iso_transfer)
}

/// Port of `iso_23001_primaries_to_vlc(uint8_t iso_primaries)` from `modules/demux/mkv/vlc_colors.c`.
pub const fn iso_23001_primaries_to_vlc(iso_primaries: u8) -> VideoColorPrimaries {
    iso_23001_8_cp_to_vlc_primaries(iso_primaries)
}

/// Port of `iso_23001_matrix_coeffs_to_vlc(uint8_t iso_coefs)` from `modules/demux/mkv/vlc_colors.c`.
pub const fn iso_23001_matrix_coeffs_to_vlc(iso_coefs: u8) -> VideoColorSpace {
    iso_23001_8_mc_to_vlc_coeffs(iso_coefs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primaries_conversion_matches_upstream_table() {
        assert_eq!(iso_23001_primaries_to_vlc(0), VideoColorPrimaries::Undef);
        assert_eq!(iso_23001_primaries_to_vlc(1), VideoColorPrimaries::Bt709);
        assert_eq!(iso_23001_primaries_to_vlc(4), VideoColorPrimaries::Fcc1953);
        assert_eq!(iso_23001_primaries_to_vlc(5), VideoColorPrimaries::Bt601_625);
        assert_eq!(iso_23001_primaries_to_vlc(6), VideoColorPrimaries::Bt601_525);
        assert_eq!(iso_23001_primaries_to_vlc(7), VideoColorPrimaries::Bt601_525);
        assert_eq!(iso_23001_primaries_to_vlc(9), VideoColorPrimaries::Bt2020);
        assert_eq!(iso_23001_primaries_to_vlc(12), VideoColorPrimaries::DciP3);
        assert_eq!(iso_23001_primaries_to_vlc(22), VideoColorPrimaries::Bt601_625);
        assert_eq!(iso_23001_primaries_to_vlc(255), VideoColorPrimaries::Undef);
    }

    #[test]
    fn transfer_conversion_matches_upstream_table() {
        assert_eq!(iso_23001_transfer_to_vlc(0), VideoTransferFunc::Undef);
        assert_eq!(iso_23001_transfer_to_vlc(1), VideoTransferFunc::Bt709);
        assert_eq!(iso_23001_transfer_to_vlc(6), VideoTransferFunc::Bt709);
        assert_eq!(iso_23001_transfer_to_vlc(8), VideoTransferFunc::Linear);
        assert_eq!(iso_23001_transfer_to_vlc(13), VideoTransferFunc::Srgb);
        assert_eq!(iso_23001_transfer_to_vlc(14), VideoTransferFunc::Bt709);
        assert_eq!(iso_23001_transfer_to_vlc(15), VideoTransferFunc::Bt709);
        assert_eq!(iso_23001_transfer_to_vlc(16), VideoTransferFunc::SmpteSt2084);
        assert_eq!(iso_23001_transfer_to_vlc(18), VideoTransferFunc::Hlg);
        assert_eq!(iso_23001_transfer_to_vlc(19), VideoTransferFunc::Undef);
    }

    #[test]
    fn matrix_coeffs_conversion_matches_upstream_table() {
        assert_eq!(iso_23001_matrix_coeffs_to_vlc(0), VideoColorSpace::Undef);
        assert_eq!(iso_23001_matrix_coeffs_to_vlc(1), VideoColorSpace::Bt709);
        assert_eq!(iso_23001_matrix_coeffs_to_vlc(5), VideoColorSpace::Bt601);
        assert_eq!(iso_23001_matrix_coeffs_to_vlc(6), VideoColorSpace::Bt601);
        assert_eq!(iso_23001_matrix_coeffs_to_vlc(9), VideoColorSpace::Bt2020);
        assert_eq!(iso_23001_matrix_coeffs_to_vlc(10), VideoColorSpace::Bt2020);
        assert_eq!(iso_23001_matrix_coeffs_to_vlc(14), VideoColorSpace::Undef);
        assert_eq!(iso_23001_matrix_coeffs_to_vlc(200), VideoColorSpace::Undef);
    }

    #[test]
    fn reverse_mappings_match_canonical_iso_codes() {
        assert_eq!(vlc_primaries_to_iso_23001_8_cp(VideoColorPrimaries::Bt709), Iso23001_8Cp::Bt709);
        assert_eq!(vlc_primaries_to_iso_23001_8_cp(VideoColorPrimaries::Undef), Iso23001_8Cp::Unspecified);
        assert_eq!(vlc_xfer_to_iso_23001_8_tc(VideoTransferFunc::SmpteSt2084), Iso23001_8Tc::Smpte2084);
        assert_eq!(vlc_xfer_to_iso_23001_8_tc(VideoTransferFunc::Hlg), Iso23001_8Tc::Hlg);
        assert_eq!(vlc_coeffs_to_iso_23001_8_mc(VideoColorSpace::Bt2020), Iso23001_8Mc::Bt2020Ncl);
    }
}
