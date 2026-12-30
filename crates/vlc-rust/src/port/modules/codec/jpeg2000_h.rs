//! Pure-Rust port of `videolan/vlc` `modules/codec/jpeg2000.h` (J2K definitions).
//!
//! Upstream provenance:
//! - Source: `modules/codec/jpeg2000.h`
//! - Copyright (C) 2017 VideoLAN Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::{VlcFourcc, VlcRational};

/// JP2 contiguous codestream box FourCC (`J2K_BOX_JP2C`, `'j','p','2','c'`).
pub const J2K_BOX_JP2C: VlcFourcc = VlcFourcc::from_bytes(*b"jp2c");

/// JPEG 2000 broadcast / VSF TR-01 profiles (`enum j2k_profiles_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum J2kProfile {
    Sd = 0,
    Hd = 1,
    ThreeG = 2,
    S3dHd = 3,
    S3d3g = 4,
}

impl J2kProfile {
    /// Returns the `(min, max)` bitrate bounds in Mbps for this profile.
    pub const fn rate(self) -> J2kProfileRate {
        J2K_PROFILES_RATES[self as usize]
    }
}

/// Minimum and maximum bitrate (in Mbps) associated with a [`J2kProfile`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct J2kProfileRate {
    pub min: u16,
    pub max: u16,
}

/// Bitrate bounds indexed by [`J2kProfile`] (`j2k_profiles_rates`).
pub const J2K_PROFILES_RATES: [J2kProfileRate; 5] = [
    J2kProfileRate { min: 25, max: 200 },  // J2K_PROFILE_SD
    J2kProfileRate { min: 75, max: 200 },  // J2K_PROFILE_HD
    J2kProfileRate { min: 100, max: 400 }, // J2K_PROFILE_3G
    J2kProfileRate { min: 150, max: 200 }, // J2K_PROFILE_S3D_HD
    J2kProfileRate { min: 200, max: 400 }, // J2K_PROFILE_S3D_3G
];

/// Table 2-99 valid JPEG 2000 broadcast framerates (`num / den`).
pub const J2K_VALID_FRAMERATES: [VlcRational; 8] = [
    VlcRational::new(24_000, 1_001),
    VlcRational::new(24, 1),
    VlcRational::new(25, 1),
    VlcRational::new(30_000, 1_001),
    VlcRational::new(30, 1),
    VlcRational::new(50, 1),
    VlcRational::new(60_000, 1_001),
    VlcRational::new(60, 1),
];

/// Returns `true` if `num / den` matches one of the Table 2-99 framerates (`j2k_is_valid_framerate`).
pub const fn j2k_is_valid_framerate(num: u32, den: u32) -> bool {
    let mut i = 0;
    while i < J2K_VALID_FRAMERATES.len() {
        let entry = J2K_VALID_FRAMERATES[i];
        if entry.den == den && entry.num == num {
            return true;
        }
        i += 1;
    }
    false
}

/// Determines the VSF TR-01 JPEG 2000 profile from frame geometry, framerate, and progressive flag (`j2k_get_profile`).
pub const fn j2k_get_profile(w: u32, h: u32, num: u32, den: u32, p: bool) -> J2kProfile {
    let s = (w as u64) * (h as u64);
    let f = if den == 0 {
        u64::MAX
    } else {
        (num as u64) / (den as u64)
    };
    if s <= 720 * 576 && f < 50 {
        J2kProfile::Sd // VSF_TR-01_2013-04-15
    } else if s <= 1280 * 720 && f < 60 && p {
        J2kProfile::Hd
    } else if s <= 1920 * 1080 && f < 60 && !p {
        J2kProfile::Hd
    } else {
        J2kProfile::ThreeG
    }
}

/// Video color primaries (`video_color_primaries_t` from `include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

/// Video transfer functions (`video_transfer_func_t` from `include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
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

/// Video color spaces / YCbCr matrices (`video_color_space_t` from `include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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
    pub const SMPTE_240: Self = Self::Bt601;
}

/// JPEG 2000 color specification identifiers (`enum j2k_color_specs_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(u8)]
pub enum J2kColorSpec {
    #[default]
    Unknown = 0,
    Srgb = 1,
    Rec601 = 2,
    Rec709 = 3,
    CieLuv = 4,
    CieXyz = 5,
    Rec2020 = 6,
    Smpte2084 = 7,
}

impl J2kColorSpec {
    const ALL: [Self; 8] = [
        Self::Unknown,
        Self::Srgb,
        Self::Rec601,
        Self::Rec709,
        Self::CieLuv,
        Self::CieXyz,
        Self::Rec2020,
        Self::Smpte2084,
    ];
}

/// Mapping entry pairing a [`J2kColorSpec`] with VLC colorimetry fields.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct J2kColorSpecification {
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
}

/// Color specification lookup table indexed by [`J2kColorSpec`] (`j2k_color_specifications`).
pub const J2K_COLOR_SPECIFICATIONS: [J2kColorSpecification; 8] = [
    // J2K_COLOR_SPEC_UNKNOWN
    J2kColorSpecification {
        primaries: VideoColorPrimaries::Undef,
        transfer: VideoTransferFunc::Undef,
        space: VideoColorSpace::Undef,
    },
    // J2K_COLOR_SPEC_SRGB
    J2kColorSpecification {
        primaries: VideoColorPrimaries::SRGB,
        transfer: VideoTransferFunc::Srgb,
        space: VideoColorSpace::SRGB,
    },
    // J2K_COLOR_SPEC_REC_601
    J2kColorSpecification {
        primaries: VideoColorPrimaries::Bt601_625,
        transfer: VideoTransferFunc::SMPTE_170,
        space: VideoColorSpace::Bt601,
    },
    // J2K_COLOR_SPEC_REC_709
    J2kColorSpecification {
        primaries: VideoColorPrimaries::Bt709,
        transfer: VideoTransferFunc::Bt709,
        space: VideoColorSpace::Bt709,
    },
    // J2K_COLOR_SPEC_CIE_LUV
    J2kColorSpecification {
        primaries: VideoColorPrimaries::Undef,
        transfer: VideoTransferFunc::Undef,
        space: VideoColorSpace::Undef,
    },
    // J2K_COLOR_SPEC_CIE_XYZ
    J2kColorSpecification {
        primaries: VideoColorPrimaries::Undef,
        transfer: VideoTransferFunc::Undef,
        space: VideoColorSpace::Undef,
    },
    // J2K_COLOR_SPEC_REC_2020
    J2kColorSpecification {
        primaries: VideoColorPrimaries::Bt2020,
        transfer: VideoTransferFunc::BT2020,
        space: VideoColorSpace::Bt2020,
    },
    // J2K_COLOR_SPEC_SMPTE_2084
    J2kColorSpecification {
        primaries: VideoColorPrimaries::SMTPE_170,
        transfer: VideoTransferFunc::SmpteSt2084,
        space: VideoColorSpace::Bt2020,
    },
];

/// Populates `primaries`, `transfer`, and `space` from `spec` when `spec` is known (`j2k_fill_color_profile`).
///
/// Mirrors upstream behavior: leaves outputs untouched when `spec == J2kColorSpec::Unknown`.
pub fn j2k_fill_color_profile(
    spec: J2kColorSpec,
    primaries: &mut VideoColorPrimaries,
    transfer: &mut VideoTransferFunc,
    space: &mut VideoColorSpace,
) {
    let idx = spec as usize;
    if idx > J2kColorSpec::Unknown as usize && idx <= J2kColorSpec::Smpte2084 as usize {
        let entry = J2K_COLOR_SPECIFICATIONS[idx];
        *primaries = entry.primaries;
        *transfer = entry.transfer;
        *space = entry.space;
    }
}

/// Finds the first [`J2kColorSpec`] matching the given colorimetry fields (`j2k_get_color_spec`).
pub const fn j2k_get_color_spec(
    primaries: VideoColorPrimaries,
    transfer: VideoTransferFunc,
    space: VideoColorSpace,
) -> J2kColorSpec {
    let mut i = 0;
    while i < J2K_COLOR_SPECIFICATIONS.len() {
        let entry = J2K_COLOR_SPECIFICATIONS[i];
        if (primaries as u8) == (entry.primaries as u8)
            && (transfer as u8) == (entry.transfer as u8)
            && (space as u8) == (entry.space as u8)
        {
            return J2kColorSpec::ALL[i];
        }
        i += 1;
    }
    J2kColorSpec::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jp2c_fourcc_and_profile_rates() {
        assert_eq!(J2K_BOX_JP2C.to_bytes(), *b"jp2c");
        assert_eq!(J2kProfile::Sd.rate(), J2kProfileRate { min: 25, max: 200 });
        assert_eq!(J2kProfile::Hd.rate(), J2kProfileRate { min: 75, max: 200 });
        assert_eq!(J2kProfile::ThreeG.rate(), J2kProfileRate { min: 100, max: 400 });
        assert_eq!(J2kProfile::S3dHd.rate(), J2kProfileRate { min: 150, max: 200 });
        assert_eq!(J2kProfile::S3d3g.rate(), J2kProfileRate { min: 200, max: 400 });
    }

    #[test]
    fn valid_framerates_table_2_99() {
        for r in J2K_VALID_FRAMERATES {
            assert!(j2k_is_valid_framerate(r.num, r.den));
        }
        assert!(!j2k_is_valid_framerate(0, 1));
        assert!(!j2k_is_valid_framerate(24, 0));
        assert!(!j2k_is_valid_framerate(15, 1));
        assert!(!j2k_is_valid_framerate(24_000, 1_000));
        assert!(!j2k_is_valid_framerate(120, 1));
    }

    #[test]
    fn get_profile_classification() {
        assert_eq!(j2k_get_profile(720, 576, 25, 1, false), J2kProfile::Sd);
        assert_eq!(j2k_get_profile(720, 480, 30_000, 1_001, true), J2kProfile::Sd);
        assert_eq!(j2k_get_profile(1280, 720, 50, 1, true), J2kProfile::Hd);
        assert_eq!(j2k_get_profile(1920, 1080, 30_000, 1_001, false), J2kProfile::Hd);
        assert_eq!(j2k_get_profile(1920, 1080, 50, 1, true), J2kProfile::ThreeG);
        assert_eq!(j2k_get_profile(1920, 1080, 60, 1, false), J2kProfile::ThreeG);
        assert_eq!(j2k_get_profile(3840, 2160, 24, 1, true), J2kProfile::ThreeG);
        assert_eq!(j2k_get_profile(720, 576, 25, 0, true), J2kProfile::ThreeG);
    }

    #[test]
    fn fill_color_profile_preserves_unknown_and_fills_known() {
        let mut primaries = VideoColorPrimaries::DciP3;
        let mut transfer = VideoTransferFunc::Hlg;
        let mut space = VideoColorSpace::Bt2020;
        j2k_fill_color_profile(J2kColorSpec::Unknown, &mut primaries, &mut transfer, &mut space);
        assert_eq!(primaries, VideoColorPrimaries::DciP3);
        assert_eq!(transfer, VideoTransferFunc::Hlg);
        assert_eq!(space, VideoColorSpace::Bt2020);

        j2k_fill_color_profile(J2kColorSpec::Smpte2084, &mut primaries, &mut transfer, &mut space);
        assert_eq!(primaries, VideoColorPrimaries::SMTPE_170);
        assert_eq!(transfer, VideoTransferFunc::SmpteSt2084);
        assert_eq!(space, VideoColorSpace::Bt2020);
    }

    #[test]
    fn get_color_spec_lookup_and_roundtrip() {
        let specs = [
            J2kColorSpec::Srgb,
            J2kColorSpec::Rec601,
            J2kColorSpec::Rec709,
            J2kColorSpec::Rec2020,
            J2kColorSpec::Smpte2084,
        ];
        for spec in specs {
            let mut p = VideoColorPrimaries::Undef;
            let mut t = VideoTransferFunc::Undef;
            let mut s = VideoColorSpace::Undef;
            j2k_fill_color_profile(spec, &mut p, &mut t, &mut s);
            assert_eq!(j2k_get_color_spec(p, t, s), spec);
        }

        assert_eq!(
            j2k_get_color_spec(
                VideoColorPrimaries::Undef,
                VideoTransferFunc::Undef,
                VideoColorSpace::Undef
            ),
            J2kColorSpec::Unknown
        );
        assert_eq!(
            j2k_get_color_spec(
                VideoColorPrimaries::DciP3,
                VideoTransferFunc::Hlg,
                VideoColorSpace::Bt2020
            ),
            J2kColorSpec::Unknown
        );
    }
}
