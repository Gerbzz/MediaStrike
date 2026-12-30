//! Pure-Rust port of `videolan/vlc` `modules/packetizer/iso_color_tables.h`.
//!
//! ISO/IEC 23001-8:2016 (CICP) color primaries, transfer characteristics, and
//! matrix coefficients mappings to/from VLC `vlc_es.h` color enums.
//!
//! Upstream provenance:
//! - File: `modules/packetizer/iso_color_tables.h`
//! - Copyright (C) 2018 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Self-contained VLC ES color enums (mirroring `include/vlc_es.h`)
// ---------------------------------------------------------------------------

/// Video color primaries (a.k.a. chromaticities), mirroring `video_color_primaries_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(u8)]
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

pub const COLOR_PRIMARIES_UNDEF: VideoColorPrimaries = VideoColorPrimaries::Undef;
pub const COLOR_PRIMARIES_BT601_525: VideoColorPrimaries = VideoColorPrimaries::Bt601_525;
pub const COLOR_PRIMARIES_BT601_625: VideoColorPrimaries = VideoColorPrimaries::Bt601_625;
pub const COLOR_PRIMARIES_BT709: VideoColorPrimaries = VideoColorPrimaries::Bt709;
pub const COLOR_PRIMARIES_BT2020: VideoColorPrimaries = VideoColorPrimaries::Bt2020;
pub const COLOR_PRIMARIES_DCI_P3: VideoColorPrimaries = VideoColorPrimaries::DciP3;
pub const COLOR_PRIMARIES_FCC1953: VideoColorPrimaries = VideoColorPrimaries::Fcc1953;
pub const COLOR_PRIMARIES_SRGB: VideoColorPrimaries = VideoColorPrimaries::SRGB;
pub const COLOR_PRIMARIES_SMTPE_170: VideoColorPrimaries = VideoColorPrimaries::SMTPE_170;
pub const COLOR_PRIMARIES_SMTPE_240: VideoColorPrimaries = VideoColorPrimaries::SMTPE_240;
pub const COLOR_PRIMARIES_SMTPE_RP145: VideoColorPrimaries = VideoColorPrimaries::SMTPE_RP145;
pub const COLOR_PRIMARIES_EBU_3213: VideoColorPrimaries = VideoColorPrimaries::EBU_3213;
pub const COLOR_PRIMARIES_BT470_BG: VideoColorPrimaries = VideoColorPrimaries::BT470_BG;
pub const COLOR_PRIMARIES_BT470_M: VideoColorPrimaries = VideoColorPrimaries::BT470_M;
pub const COLOR_PRIMARIES_MAX: VideoColorPrimaries = VideoColorPrimaries::Fcc1953;

/// Video transfer functions, mirroring `video_transfer_func_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(u8)]
pub enum VideoTransferFunc {
    #[default]
    Undef = 0,
    Linear = 1,
    /// Gamma 2.2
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

pub const TRANSFER_FUNC_UNDEF: VideoTransferFunc = VideoTransferFunc::Undef;
pub const TRANSFER_FUNC_LINEAR: VideoTransferFunc = VideoTransferFunc::Linear;
pub const TRANSFER_FUNC_SRGB: VideoTransferFunc = VideoTransferFunc::Srgb;
pub const TRANSFER_FUNC_BT470_BG: VideoTransferFunc = VideoTransferFunc::Bt470Bg;
pub const TRANSFER_FUNC_BT470_M: VideoTransferFunc = VideoTransferFunc::Bt470M;
pub const TRANSFER_FUNC_BT709: VideoTransferFunc = VideoTransferFunc::Bt709;
pub const TRANSFER_FUNC_SMPTE_ST2084: VideoTransferFunc = VideoTransferFunc::SmpteSt2084;
pub const TRANSFER_FUNC_SMPTE_240: VideoTransferFunc = VideoTransferFunc::Smpte240;
pub const TRANSFER_FUNC_HLG: VideoTransferFunc = VideoTransferFunc::Hlg;
pub const TRANSFER_FUNC_BT2020: VideoTransferFunc = VideoTransferFunc::BT2020;
pub const TRANSFER_FUNC_SMPTE_170: VideoTransferFunc = VideoTransferFunc::SMPTE_170;
pub const TRANSFER_FUNC_SMPTE_274: VideoTransferFunc = VideoTransferFunc::SMPTE_274;
pub const TRANSFER_FUNC_SMPTE_293: VideoTransferFunc = VideoTransferFunc::SMPTE_293;
pub const TRANSFER_FUNC_SMPTE_296: VideoTransferFunc = VideoTransferFunc::SMPTE_296;
pub const TRANSFER_FUNC_ARIB_B67: VideoTransferFunc = VideoTransferFunc::ARIB_B67;
pub const TRANSFER_FUNC_MAX: VideoTransferFunc = VideoTransferFunc::Hlg;

/// Video color space (YCbCr matrices), mirroring `video_color_space_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(u8)]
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
    pub const SMPTE_240: Self = Self::SMPTE_170;
}

pub type video_color_space_t = VideoColorSpace;

pub const COLOR_SPACE_UNDEF: VideoColorSpace = VideoColorSpace::Undef;
pub const COLOR_SPACE_BT601: VideoColorSpace = VideoColorSpace::Bt601;
pub const COLOR_SPACE_BT709: VideoColorSpace = VideoColorSpace::Bt709;
pub const COLOR_SPACE_BT2020: VideoColorSpace = VideoColorSpace::Bt2020;
pub const COLOR_SPACE_SRGB: VideoColorSpace = VideoColorSpace::SRGB;
pub const COLOR_SPACE_SMPTE_170: VideoColorSpace = VideoColorSpace::SMPTE_170;
pub const COLOR_SPACE_SMPTE_240: VideoColorSpace = VideoColorSpace::SMPTE_240;
pub const COLOR_SPACE_MAX: VideoColorSpace = VideoColorSpace::Bt2020;

// ---------------------------------------------------------------------------
// ISO/IEC 23001-8:2016 Color Primaries (`enum iso_23001_8_cp`)
// ---------------------------------------------------------------------------

/// ISO/IEC 23001-8:2016 ColourPrimaries values (`enum iso_23001_8_cp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(u8)]
pub enum Iso23001_8Cp {
    Bt709 = 1,
    #[default]
    Unspecified = 2,
    Reserved0 = 3,
    Bt470M = 4,
    Bt470BG = 5,
    Bt601 = 6,
    Smpte240 = 7,
    GenericFilm = 8,
    /// BT.2020 / BT.2100
    Bt2020 = 9,
    /// CIE 1931 XYZ (SMPTE 428)
    Xyz = 10,
    Smpte431 = 11,
    Smpte432 = 12,
    Ebu3213 = 22,
}

impl Iso23001_8Cp {
    /// Converts a raw ISO/IEC 23001-8 ColourPrimaries byte into `Iso23001_8Cp` if defined.
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::Bt709),
            2 => Some(Self::Unspecified),
            3 => Some(Self::Reserved0),
            4 => Some(Self::Bt470M),
            5 => Some(Self::Bt470BG),
            6 => Some(Self::Bt601),
            7 => Some(Self::Smpte240),
            8 => Some(Self::GenericFilm),
            9 => Some(Self::Bt2020),
            10 => Some(Self::Xyz),
            11 => Some(Self::Smpte431),
            12 => Some(Self::Smpte432),
            22 => Some(Self::Ebu3213),
            _ => None,
        }
    }
}

impl TryFrom<u8> for Iso23001_8Cp {
    type Error = VlcError;

    fn try_from(v: u8) -> VlcResult<Self> {
        Self::from_u8(v).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown ISO/IEC 23001-8 color primaries code: {v}"))
        })
    }
}

pub type iso_23001_8_cp = Iso23001_8Cp;

pub const ISO_23001_8_CP_BT_709: Iso23001_8Cp = Iso23001_8Cp::Bt709;
pub const ISO_23001_8_CP_UNSPECIFIED: Iso23001_8Cp = Iso23001_8Cp::Unspecified;
pub const ISO_23001_8_CP_RESERVED0: Iso23001_8Cp = Iso23001_8Cp::Reserved0;
pub const ISO_23001_8_CP_BT_470_M: Iso23001_8Cp = Iso23001_8Cp::Bt470M;
pub const ISO_23001_8_CP_BT_470_B_G: Iso23001_8Cp = Iso23001_8Cp::Bt470BG;
pub const ISO_23001_8_CP_BT_601: Iso23001_8Cp = Iso23001_8Cp::Bt601;
pub const ISO_23001_8_CP_SMPTE_240: Iso23001_8Cp = Iso23001_8Cp::Smpte240;
pub const ISO_23001_8_CP_GENERIC_FILM: Iso23001_8Cp = Iso23001_8Cp::GenericFilm;
pub const ISO_23001_8_CP_BT_2020: Iso23001_8Cp = Iso23001_8Cp::Bt2020;
pub const ISO_23001_8_CP_XYZ: Iso23001_8Cp = Iso23001_8Cp::Xyz;
pub const ISO_23001_8_CP_SMPTE_431: Iso23001_8Cp = Iso23001_8Cp::Smpte431;
pub const ISO_23001_8_CP_SMPTE_432: Iso23001_8Cp = Iso23001_8Cp::Smpte432;
pub const ISO_23001_8_CP_EBU_3213: Iso23001_8Cp = Iso23001_8Cp::Ebu3213;

pub const iso_23001_8_cp_to_vlc_primaries_table: [VideoColorPrimaries; 13] = [
    COLOR_PRIMARIES_UNDEF,     // [0]
    COLOR_PRIMARIES_BT709,     // [ISO_23001_8_CP_BT_709 = 1]
    COLOR_PRIMARIES_UNDEF,     // [ISO_23001_8_CP_UNSPECIFIED = 2]
    COLOR_PRIMARIES_UNDEF,     // [ISO_23001_8_CP_RESERVED0 = 3]
    COLOR_PRIMARIES_BT470_M,   // [ISO_23001_8_CP_BT_470_M = 4]
    COLOR_PRIMARIES_BT470_BG,  // [ISO_23001_8_CP_BT_470_B_G = 5]
    COLOR_PRIMARIES_SMTPE_170, // [ISO_23001_8_CP_BT_601 = 6]
    COLOR_PRIMARIES_SMTPE_240, // [ISO_23001_8_CP_SMPTE_240 = 7]
    COLOR_PRIMARIES_UNDEF,     // [ISO_23001_8_CP_GENERIC_FILM = 8]
    COLOR_PRIMARIES_BT2020,    // [ISO_23001_8_CP_BT_2020 = 9]
    COLOR_PRIMARIES_UNDEF,     // [ISO_23001_8_CP_XYZ = 10]
    COLOR_PRIMARIES_UNDEF,     // [ISO_23001_8_CP_SMPTE_431 = 11]
    COLOR_PRIMARIES_DCI_P3,    // [ISO_23001_8_CP_SMPTE_432 = 12]
];

/// Maps an ISO/IEC 23001-8 ColourPrimaries code (`uint8_t`) to VLC `VideoColorPrimaries`.
pub const fn iso_23001_8_cp_to_vlc_primaries(v: u8) -> VideoColorPrimaries {
    if v == ISO_23001_8_CP_EBU_3213 as u8 {
        return COLOR_PRIMARIES_EBU_3213;
    }
    let idx = v as usize;
    if idx < iso_23001_8_cp_to_vlc_primaries_table.len() {
        iso_23001_8_cp_to_vlc_primaries_table[idx]
    } else {
        COLOR_PRIMARIES_UNDEF
    }
}

/// Maps VLC `VideoColorPrimaries` to the corresponding ISO/IEC 23001-8 ColourPrimaries code.
pub const fn vlc_primaries_to_iso_23001_8_cp(v: VideoColorPrimaries) -> Iso23001_8Cp {
    let mut i = 1usize;
    while i < iso_23001_8_cp_to_vlc_primaries_table.len() {
        if (iso_23001_8_cp_to_vlc_primaries_table[i] as u8) == (v as u8) {
            if let Some(cp) = Iso23001_8Cp::from_u8(i as u8) {
                return cp;
            }
        }
        i += 1;
    }
    if (v as u8) == (COLOR_PRIMARIES_EBU_3213 as u8) {
        ISO_23001_8_CP_EBU_3213
    } else {
        ISO_23001_8_CP_UNSPECIFIED
    }
}

// ---------------------------------------------------------------------------
// ISO/IEC 23001-8:2016 Transfer Characteristics (`enum iso_23001_8_tc`)
// ---------------------------------------------------------------------------

/// ISO/IEC 23001-8:2016 TransferCharacteristics values (`enum iso_23001_8_tc`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(u8)]
pub enum Iso23001_8Tc {
    Reserved0 = 0,
    Bt709 = 1,
    #[default]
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
    /// BT.2100 HLG, ARIB STD-B67
    Hlg = 18,
}

impl Iso23001_8Tc {
    /// Converts a raw ISO/IEC 23001-8 TransferCharacteristics byte into `Iso23001_8Tc` if defined.
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Reserved0),
            1 => Some(Self::Bt709),
            2 => Some(Self::Unspecified),
            3 => Some(Self::Reserved3),
            4 => Some(Self::Bt470M),
            5 => Some(Self::Bt470BG),
            6 => Some(Self::Bt601),
            7 => Some(Self::Smpte240),
            8 => Some(Self::Linear),
            9 => Some(Self::Log100),
            10 => Some(Self::Log100Sqrt10),
            11 => Some(Self::Iec61966),
            12 => Some(Self::Bt1361),
            13 => Some(Self::Srgb),
            14 => Some(Self::Bt2020_10Bit),
            15 => Some(Self::Bt2020_12Bit),
            16 => Some(Self::Smpte2084),
            17 => Some(Self::Smpte428),
            18 => Some(Self::Hlg),
            _ => None,
        }
    }
}

impl TryFrom<u8> for Iso23001_8Tc {
    type Error = VlcError;

    fn try_from(v: u8) -> VlcResult<Self> {
        Self::from_u8(v).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "unknown ISO/IEC 23001-8 transfer characteristics code: {v}"
            ))
        })
    }
}

pub type iso_23001_8_tc = Iso23001_8Tc;

pub const ISO_23001_8_TC_RESERVED_0: Iso23001_8Tc = Iso23001_8Tc::Reserved0;
pub const ISO_23001_8_TC_BT_709: Iso23001_8Tc = Iso23001_8Tc::Bt709;
pub const ISO_23001_8_TC_UNSPECIFIED: Iso23001_8Tc = Iso23001_8Tc::Unspecified;
pub const ISO_23001_8_TC_RESERVED_3: Iso23001_8Tc = Iso23001_8Tc::Reserved3;
pub const ISO_23001_8_TC_BT_470_M: Iso23001_8Tc = Iso23001_8Tc::Bt470M;
pub const ISO_23001_8_TC_BT_470_B_G: Iso23001_8Tc = Iso23001_8Tc::Bt470BG;
pub const ISO_23001_8_TC_BT_601: Iso23001_8Tc = Iso23001_8Tc::Bt601;
pub const ISO_23001_8_TC_SMPTE_240: Iso23001_8Tc = Iso23001_8Tc::Smpte240;
pub const ISO_23001_8_TC_LINEAR: Iso23001_8Tc = Iso23001_8Tc::Linear;
pub const ISO_23001_8_TC_LOG_100: Iso23001_8Tc = Iso23001_8Tc::Log100;
pub const ISO_23001_8_TC_LOG_100_SQRT10: Iso23001_8Tc = Iso23001_8Tc::Log100Sqrt10;
pub const ISO_23001_8_TC_IEC_61966: Iso23001_8Tc = Iso23001_8Tc::Iec61966;
pub const ISO_23001_8_TC_BT_1361: Iso23001_8Tc = Iso23001_8Tc::Bt1361;
pub const ISO_23001_8_TC_SRGB: Iso23001_8Tc = Iso23001_8Tc::Srgb;
pub const ISO_23001_8_TC_BT_2020_10_BIT: Iso23001_8Tc = Iso23001_8Tc::Bt2020_10Bit;
pub const ISO_23001_8_TC_BT_2020_12_BIT: Iso23001_8Tc = Iso23001_8Tc::Bt2020_12Bit;
pub const ISO_23001_8_TC_SMPTE_2084: Iso23001_8Tc = Iso23001_8Tc::Smpte2084;
pub const ISO_23001_8_TC_SMPTE_428: Iso23001_8Tc = Iso23001_8Tc::Smpte428;
pub const ISO_23001_8_TC_HLG: Iso23001_8Tc = Iso23001_8Tc::Hlg;

pub const iso_23001_8_tc_to_vlc_xfer_table: [VideoTransferFunc; 19] = [
    TRANSFER_FUNC_UNDEF,        // [ISO_23001_8_TC_RESERVED_0 = 0]
    TRANSFER_FUNC_BT709,        // [ISO_23001_8_TC_BT_709 = 1]
    TRANSFER_FUNC_UNDEF,        // [ISO_23001_8_TC_UNSPECIFIED = 2]
    TRANSFER_FUNC_UNDEF,        // [ISO_23001_8_TC_RESERVED_3 = 3]
    TRANSFER_FUNC_BT470_M,      // [ISO_23001_8_TC_BT_470_M = 4]
    TRANSFER_FUNC_BT470_BG,     // [ISO_23001_8_TC_BT_470_B_G = 5]
    TRANSFER_FUNC_BT709,        // [ISO_23001_8_TC_BT_601 = 6]
    TRANSFER_FUNC_SMPTE_240,    // [ISO_23001_8_TC_SMPTE_240 = 7]
    TRANSFER_FUNC_LINEAR,       // [ISO_23001_8_TC_LINEAR = 8]
    TRANSFER_FUNC_UNDEF,        // [ISO_23001_8_TC_LOG_100 = 9]
    TRANSFER_FUNC_UNDEF,        // [ISO_23001_8_TC_LOG_100_SQRT10 = 10]
    TRANSFER_FUNC_UNDEF,        // [ISO_23001_8_TC_IEC_61966 = 11]
    TRANSFER_FUNC_UNDEF,        // [ISO_23001_8_TC_BT_1361 = 12]
    TRANSFER_FUNC_SRGB,         // [ISO_23001_8_TC_SRGB = 13]
    TRANSFER_FUNC_BT2020,       // [ISO_23001_8_TC_BT_2020_10_BIT = 14]
    TRANSFER_FUNC_BT2020,       // [ISO_23001_8_TC_BT_2020_12_BIT = 15]
    TRANSFER_FUNC_SMPTE_ST2084, // [ISO_23001_8_TC_SMPTE_2084 = 16]
    TRANSFER_FUNC_UNDEF,        // [ISO_23001_8_TC_SMPTE_428 = 17]
    TRANSFER_FUNC_HLG,          // [ISO_23001_8_TC_HLG = 18]
];

/// Maps an ISO/IEC 23001-8 TransferCharacteristics code (`uint8_t`) to VLC `VideoTransferFunc`.
pub const fn iso_23001_8_tc_to_vlc_xfer(v: u8) -> VideoTransferFunc {
    let idx = v as usize;
    if idx < iso_23001_8_tc_to_vlc_xfer_table.len() {
        iso_23001_8_tc_to_vlc_xfer_table[idx]
    } else {
        TRANSFER_FUNC_UNDEF
    }
}

/// Maps VLC `VideoTransferFunc` to the corresponding ISO/IEC 23001-8 TransferCharacteristics code.
pub const fn vlc_xfer_to_iso_23001_8_tc(v: VideoTransferFunc) -> Iso23001_8Tc {
    let mut i = 1usize;
    while i < iso_23001_8_tc_to_vlc_xfer_table.len() {
        if (iso_23001_8_tc_to_vlc_xfer_table[i] as u8) == (v as u8) {
            if let Some(tc) = Iso23001_8Tc::from_u8(i as u8) {
                return tc;
            }
        }
        i += 1;
    }
    ISO_23001_8_TC_UNSPECIFIED
}

// ---------------------------------------------------------------------------
// ISO/IEC 23001-8:2016 Matrix Coefficients (`enum iso_23001_8_mc`)
// ---------------------------------------------------------------------------

/// ISO/IEC 23001-8:2016 MatrixCoefficients values (`enum iso_23001_8_mc`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(u8)]
pub enum Iso23001_8Mc {
    Identity = 0,
    Bt709 = 1,
    #[default]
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

impl Iso23001_8Mc {
    /// Converts a raw ISO/IEC 23001-8 MatrixCoefficients byte into `Iso23001_8Mc` if defined.
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Identity),
            1 => Some(Self::Bt709),
            2 => Some(Self::Unspecified),
            3 => Some(Self::Reserved3),
            4 => Some(Self::Fcc),
            5 => Some(Self::Bt470BG),
            6 => Some(Self::Bt601),
            7 => Some(Self::Smpte240),
            8 => Some(Self::SmpteYcgco),
            9 => Some(Self::Bt2020Ncl),
            10 => Some(Self::Bt2020Cl),
            11 => Some(Self::Smpte2085),
            12 => Some(Self::ChromatNcl),
            13 => Some(Self::ChromatCl),
            14 => Some(Self::Ictcp),
            _ => None,
        }
    }
}

impl TryFrom<u8> for Iso23001_8Mc {
    type Error = VlcError;

    fn try_from(v: u8) -> VlcResult<Self> {
        Self::from_u8(v).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "unknown ISO/IEC 23001-8 matrix coefficients code: {v}"
            ))
        })
    }
}

pub type iso_23001_8_mc = Iso23001_8Mc;

pub const ISO_23001_8_MC_IDENTITY: Iso23001_8Mc = Iso23001_8Mc::Identity;
pub const ISO_23001_8_MC_BT_709: Iso23001_8Mc = Iso23001_8Mc::Bt709;
pub const ISO_23001_8_MC_UNSPECIFIED: Iso23001_8Mc = Iso23001_8Mc::Unspecified;
pub const ISO_23001_8_MC_RESERVED_3: Iso23001_8Mc = Iso23001_8Mc::Reserved3;
pub const ISO_23001_8_MC_FCC: Iso23001_8Mc = Iso23001_8Mc::Fcc;
pub const ISO_23001_8_MC_BT_470_B_G: Iso23001_8Mc = Iso23001_8Mc::Bt470BG;
pub const ISO_23001_8_MC_BT_601: Iso23001_8Mc = Iso23001_8Mc::Bt601;
pub const ISO_23001_8_MC_SMPTE_240: Iso23001_8Mc = Iso23001_8Mc::Smpte240;
pub const ISO_23001_8_MC_SMPTE_YCGCO: Iso23001_8Mc = Iso23001_8Mc::SmpteYcgco;
pub const ISO_23001_8_MC_BT_2020_NCL: Iso23001_8Mc = Iso23001_8Mc::Bt2020Ncl;
pub const ISO_23001_8_MC_BT_2020_CL: Iso23001_8Mc = Iso23001_8Mc::Bt2020Cl;
pub const ISO_23001_8_MC_SMPTE_2085: Iso23001_8Mc = Iso23001_8Mc::Smpte2085;
pub const ISO_23001_8_MC_CHROMAT_NCL: Iso23001_8Mc = Iso23001_8Mc::ChromatNcl;
pub const ISO_23001_8_MC_CHROMAT_CL: Iso23001_8Mc = Iso23001_8Mc::ChromatCl;
pub const ISO_23001_8_MC_ICTCP: Iso23001_8Mc = Iso23001_8Mc::Ictcp;

pub const iso_23001_8_mc_to_vlc_coeffs_table: [VideoColorSpace; 15] = [
    COLOR_SPACE_UNDEF,  // [ISO_23001_8_MC_IDENTITY = 0]
    COLOR_SPACE_BT709,  // [ISO_23001_8_MC_BT_709 = 1]
    COLOR_SPACE_UNDEF,  // [ISO_23001_8_MC_UNSPECIFIED = 2]
    COLOR_SPACE_UNDEF,  // [ISO_23001_8_MC_RESERVED_3 = 3]
    COLOR_SPACE_UNDEF,  // [ISO_23001_8_MC_FCC = 4]
    COLOR_SPACE_BT601,  // [ISO_23001_8_MC_BT_470_B_G = 5]
    COLOR_SPACE_BT601,  // [ISO_23001_8_MC_BT_601 = 6]
    COLOR_SPACE_UNDEF,  // [ISO_23001_8_MC_SMPTE_240 = 7]
    COLOR_SPACE_UNDEF,  // [ISO_23001_8_MC_SMPTE_YCGCO = 8]
    COLOR_SPACE_BT2020, // [ISO_23001_8_MC_BT_2020_NCL = 9]
    COLOR_SPACE_BT2020, // [ISO_23001_8_MC_BT_2020_CL = 10]
    COLOR_SPACE_UNDEF,  // [ISO_23001_8_MC_SMPTE_2085 = 11]
    COLOR_SPACE_UNDEF,  // [ISO_23001_8_MC_CHROMAT_NCL = 12]
    COLOR_SPACE_UNDEF,  // [ISO_23001_8_MC_CHROMAT_CL = 13]
    COLOR_SPACE_UNDEF,  // [ISO_23001_8_MC_ICTCP = 14]
];

/// Maps an ISO/IEC 23001-8 MatrixCoefficients code (`uint8_t`) to VLC `VideoColorSpace`.
pub const fn iso_23001_8_mc_to_vlc_coeffs(v: u8) -> VideoColorSpace {
    let idx = v as usize;
    if idx < iso_23001_8_mc_to_vlc_coeffs_table.len() {
        iso_23001_8_mc_to_vlc_coeffs_table[idx]
    } else {
        COLOR_SPACE_UNDEF
    }
}

/// Maps VLC `VideoColorSpace` to the corresponding ISO/IEC 23001-8 MatrixCoefficients code.
pub const fn vlc_coeffs_to_iso_23001_8_mc(v: VideoColorSpace) -> Iso23001_8Mc {
    let mut i = 1usize;
    while i < iso_23001_8_mc_to_vlc_coeffs_table.len() {
        if (iso_23001_8_mc_to_vlc_coeffs_table[i] as u8) == (v as u8) {
            if let Some(mc) = Iso23001_8Mc::from_u8(i as u8) {
                return mc;
            }
        }
        i += 1;
    }
    ISO_23001_8_MC_UNSPECIFIED
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_primaries_round_trip_and_gaps() {
        assert_eq!(iso_23001_8_cp_to_vlc_primaries(0), COLOR_PRIMARIES_UNDEF);
        assert_eq!(
            iso_23001_8_cp_to_vlc_primaries(ISO_23001_8_CP_BT_709 as u8),
            COLOR_PRIMARIES_BT709
        );
        assert_eq!(
            iso_23001_8_cp_to_vlc_primaries(ISO_23001_8_CP_BT_470_M as u8),
            COLOR_PRIMARIES_BT470_M
        );
        assert_eq!(
            iso_23001_8_cp_to_vlc_primaries(ISO_23001_8_CP_BT_470_B_G as u8),
            COLOR_PRIMARIES_BT470_BG
        );
        assert_eq!(
            iso_23001_8_cp_to_vlc_primaries(ISO_23001_8_CP_BT_601 as u8),
            COLOR_PRIMARIES_SMTPE_170
        );
        assert_eq!(
            iso_23001_8_cp_to_vlc_primaries(ISO_23001_8_CP_BT_2020 as u8),
            COLOR_PRIMARIES_BT2020
        );
        assert_eq!(
            iso_23001_8_cp_to_vlc_primaries(ISO_23001_8_CP_SMPTE_432 as u8),
            COLOR_PRIMARIES_DCI_P3
        );
        assert_eq!(
            iso_23001_8_cp_to_vlc_primaries(ISO_23001_8_CP_EBU_3213 as u8),
            COLOR_PRIMARIES_EBU_3213
        );
        // Gap 13..=21 and out-of-range values resolve to UNDEF
        for code in [13u8, 21, 23, 255] {
            assert_eq!(iso_23001_8_cp_to_vlc_primaries(code), COLOR_PRIMARIES_UNDEF);
        }

        assert_eq!(
            vlc_primaries_to_iso_23001_8_cp(COLOR_PRIMARIES_BT709),
            ISO_23001_8_CP_BT_709
        );
        assert_eq!(
            vlc_primaries_to_iso_23001_8_cp(COLOR_PRIMARIES_BT2020),
            ISO_23001_8_CP_BT_2020
        );
        assert_eq!(
            vlc_primaries_to_iso_23001_8_cp(COLOR_PRIMARIES_DCI_P3),
            ISO_23001_8_CP_SMPTE_432
        );
        assert_eq!(
            vlc_primaries_to_iso_23001_8_cp(COLOR_PRIMARIES_UNDEF),
            ISO_23001_8_CP_UNSPECIFIED
        );
    }

    #[test]
    fn transfer_characteristics_mapping() {
        assert_eq!(
            iso_23001_8_tc_to_vlc_xfer(ISO_23001_8_TC_BT_709 as u8),
            TRANSFER_FUNC_BT709
        );
        assert_eq!(
            iso_23001_8_tc_to_vlc_xfer(ISO_23001_8_TC_LINEAR as u8),
            TRANSFER_FUNC_LINEAR
        );
        assert_eq!(
            iso_23001_8_tc_to_vlc_xfer(ISO_23001_8_TC_SRGB as u8),
            TRANSFER_FUNC_SRGB
        );
        assert_eq!(
            iso_23001_8_tc_to_vlc_xfer(ISO_23001_8_TC_BT_2020_10_BIT as u8),
            TRANSFER_FUNC_BT2020
        );
        assert_eq!(
            iso_23001_8_tc_to_vlc_xfer(ISO_23001_8_TC_SMPTE_2084 as u8),
            TRANSFER_FUNC_SMPTE_ST2084
        );
        assert_eq!(
            iso_23001_8_tc_to_vlc_xfer(ISO_23001_8_TC_HLG as u8),
            TRANSFER_FUNC_HLG
        );
        assert_eq!(iso_23001_8_tc_to_vlc_xfer(19), TRANSFER_FUNC_UNDEF);
        assert_eq!(iso_23001_8_tc_to_vlc_xfer(255), TRANSFER_FUNC_UNDEF);

        assert_eq!(
            vlc_xfer_to_iso_23001_8_tc(TRANSFER_FUNC_BT709),
            ISO_23001_8_TC_BT_709
        );
        assert_eq!(
            vlc_xfer_to_iso_23001_8_tc(TRANSFER_FUNC_SRGB),
            ISO_23001_8_TC_SRGB
        );
        assert_eq!(
            vlc_xfer_to_iso_23001_8_tc(TRANSFER_FUNC_SMPTE_ST2084),
            ISO_23001_8_TC_SMPTE_2084
        );
        assert_eq!(
            vlc_xfer_to_iso_23001_8_tc(TRANSFER_FUNC_HLG),
            ISO_23001_8_TC_HLG
        );
    }

    #[test]
    fn matrix_coefficients_mapping() {
        assert_eq!(
            iso_23001_8_mc_to_vlc_coeffs(ISO_23001_8_MC_IDENTITY as u8),
            COLOR_SPACE_UNDEF
        );
        assert_eq!(
            iso_23001_8_mc_to_vlc_coeffs(ISO_23001_8_MC_BT_709 as u8),
            COLOR_SPACE_BT709
        );
        assert_eq!(
            iso_23001_8_mc_to_vlc_coeffs(ISO_23001_8_MC_BT_470_B_G as u8),
            COLOR_SPACE_BT601
        );
        assert_eq!(
            iso_23001_8_mc_to_vlc_coeffs(ISO_23001_8_MC_BT_601 as u8),
            COLOR_SPACE_BT601
        );
        assert_eq!(
            iso_23001_8_mc_to_vlc_coeffs(ISO_23001_8_MC_BT_2020_NCL as u8),
            COLOR_SPACE_BT2020
        );
        assert_eq!(
            iso_23001_8_mc_to_vlc_coeffs(ISO_23001_8_MC_BT_2020_CL as u8),
            COLOR_SPACE_BT2020
        );
        assert_eq!(iso_23001_8_mc_to_vlc_coeffs(15), COLOR_SPACE_UNDEF);

        assert_eq!(
            vlc_coeffs_to_iso_23001_8_mc(COLOR_SPACE_BT709),
            ISO_23001_8_MC_BT_709
        );
        assert_eq!(
            vlc_coeffs_to_iso_23001_8_mc(COLOR_SPACE_BT601),
            ISO_23001_8_MC_BT_470_B_G
        );
        assert_eq!(
            vlc_coeffs_to_iso_23001_8_mc(COLOR_SPACE_BT2020),
            ISO_23001_8_MC_BT_2020_NCL
        );
        assert_eq!(
            vlc_coeffs_to_iso_23001_8_mc(COLOR_SPACE_UNDEF),
            ISO_23001_8_MC_UNSPECIFIED
        );
    }

    #[test]
    fn const_eval_and_try_from() {
        const PRIM: VideoColorPrimaries = iso_23001_8_cp_to_vlc_primaries(9);
        const XFER: VideoTransferFunc = iso_23001_8_tc_to_vlc_xfer(16);
        const COEFFS: VideoColorSpace = iso_23001_8_mc_to_vlc_coeffs(9);
        const REV_CP: Iso23001_8Cp = vlc_primaries_to_iso_23001_8_cp(PRIM);
        const REV_TC: Iso23001_8Tc = vlc_xfer_to_iso_23001_8_tc(XFER);
        const REV_MC: Iso23001_8Mc = vlc_coeffs_to_iso_23001_8_mc(COEFFS);

        assert_eq!(PRIM, COLOR_PRIMARIES_BT2020);
        assert_eq!(XFER, TRANSFER_FUNC_SMPTE_ST2084);
        assert_eq!(COEFFS, COLOR_SPACE_BT2020);
        assert_eq!(REV_CP, ISO_23001_8_CP_BT_2020);
        assert_eq!(REV_TC, ISO_23001_8_TC_SMPTE_2084);
        assert_eq!(REV_MC, ISO_23001_8_MC_BT_2020_NCL);

        assert_eq!(Iso23001_8Cp::try_from(22), Ok(Iso23001_8Cp::Ebu3213));
        assert!(Iso23001_8Cp::try_from(13).is_err());
        assert_eq!(Iso23001_8Tc::try_from(18), Ok(Iso23001_8Tc::Hlg));
        assert!(Iso23001_8Tc::try_from(19).is_err());
        assert_eq!(Iso23001_8Mc::try_from(14), Ok(Iso23001_8Mc::Ictcp));
        assert!(Iso23001_8Mc::try_from(15).is_err());
    }
}
