//! Pure-Rust port of `videolan/vlc` `modules/packetizer/mpegvideo.h`.
//!
//! MPEG-1/2 video stream profile and level definitions.
//!
//! Upstream provenance:
//! - File: `modules/packetizer/mpegvideo.h`
//! - Copyright (C) 2020 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

use crate::prelude::*;

/// MPEG-2 High profile (`PROFILE_MPEG2_HIGH`).
pub const PROFILE_MPEG2_HIGH: i32 = 1;
/// MPEG-2 Spatially Scalable profile (`PROFILE_MPEG2_SPATIALLY_SCALABLE`).
pub const PROFILE_MPEG2_SPATIALLY_SCALABLE: i32 = 2;
/// MPEG-2 SNR Scalable profile (`PROFILE_MPEG2_SNR_SCALABLE`).
pub const PROFILE_MPEG2_SNR_SCALABLE: i32 = 3;
/// MPEG-2 Main profile (`PROFILE_MPEG2_MAIN`).
pub const PROFILE_MPEG2_MAIN: i32 = 4;
/// MPEG-2 Simple profile (`PROFILE_MPEG2_SIMPLE`).
pub const PROFILE_MPEG2_SIMPLE: i32 = 5;
/// MPEG-2 4:2:2 profile (`PROFILE_MPEG2_422`, escape profile `0x80 + 2`).
pub const PROFILE_MPEG2_422: i32 = 0x80 + 2;
/// MPEG-2 Multiview profile (`PROFILE_MPEG2_MULTIVIEW`, escape profile `0x80 + 10`).
pub const PROFILE_MPEG2_MULTIVIEW: i32 = 0x80 + 10;

/// MPEG-2 High level (`LEVEL_MPEG2_HIGH`).
pub const LEVEL_MPEG2_HIGH: i32 = 4;
/// MPEG-2 High 1440 level (`LEVEL_MPEG2_HIGH_1440`).
pub const LEVEL_MPEG2_HIGH_1440: i32 = 6;
/// MPEG-2 Main level (`LEVEL_MPEG2_MAIN`).
pub const LEVEL_MPEG2_MAIN: i32 = 8;
/// MPEG-2 Low level (`LEVEL_MPEG2_LOW`).
pub const LEVEL_MPEG2_LOW: i32 = 10;

/// Strongly typed representation of MPEG-2 video profiles from `mpegvideo.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum Mpeg2Profile {
    High = PROFILE_MPEG2_HIGH,
    SpatiallyScalable = PROFILE_MPEG2_SPATIALLY_SCALABLE,
    SnrScalable = PROFILE_MPEG2_SNR_SCALABLE,
    Main = PROFILE_MPEG2_MAIN,
    Simple = PROFILE_MPEG2_SIMPLE,
    Profile422 = PROFILE_MPEG2_422,
    Multiview = PROFILE_MPEG2_MULTIVIEW,
}

impl Mpeg2Profile {
    /// Returns the raw integer profile constant matching upstream `PROFILE_MPEG2_*`.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Converts a raw integer profile code to [`Mpeg2Profile`], if recognized.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            PROFILE_MPEG2_HIGH => Some(Self::High),
            PROFILE_MPEG2_SPATIALLY_SCALABLE => Some(Self::SpatiallyScalable),
            PROFILE_MPEG2_SNR_SCALABLE => Some(Self::SnrScalable),
            PROFILE_MPEG2_MAIN => Some(Self::Main),
            PROFILE_MPEG2_SIMPLE => Some(Self::Simple),
            PROFILE_MPEG2_422 => Some(Self::Profile422),
            PROFILE_MPEG2_MULTIVIEW => Some(Self::Multiview),
            _ => None,
        }
    }
}

impl From<Mpeg2Profile> for i32 {
    fn from(profile: Mpeg2Profile) -> Self {
        profile.as_i32()
    }
}

impl TryFrom<i32> for Mpeg2Profile {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        Self::from_i32(value)
            .ok_or_else(|| VlcError::Unsupported(format!("unknown MPEG-2 profile: {value}")))
    }
}

impl fmt::Display for Mpeg2Profile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::High => "High",
            Self::SpatiallyScalable => "Spatially Scalable",
            Self::SnrScalable => "SNR Scalable",
            Self::Main => "Main",
            Self::Simple => "Simple",
            Self::Profile422 => "4:2:2",
            Self::Multiview => "Multiview",
        };
        f.write_str(name)
    }
}

/// Strongly typed representation of MPEG-2 video levels from `mpegvideo.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum Mpeg2Level {
    High = LEVEL_MPEG2_HIGH,
    High1440 = LEVEL_MPEG2_HIGH_1440,
    Main = LEVEL_MPEG2_MAIN,
    Low = LEVEL_MPEG2_LOW,
}

impl Mpeg2Level {
    /// Returns the raw integer level constant matching upstream `LEVEL_MPEG2_*`.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Converts a raw integer level code to [`Mpeg2Level`], if recognized.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            LEVEL_MPEG2_HIGH => Some(Self::High),
            LEVEL_MPEG2_HIGH_1440 => Some(Self::High1440),
            LEVEL_MPEG2_MAIN => Some(Self::Main),
            LEVEL_MPEG2_LOW => Some(Self::Low),
            _ => None,
        }
    }
}

impl From<Mpeg2Level> for i32 {
    fn from(level: Mpeg2Level) -> Self {
        level.as_i32()
    }
}

impl TryFrom<i32> for Mpeg2Level {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        Self::from_i32(value)
            .ok_or_else(|| VlcError::Unsupported(format!("unknown MPEG-2 level: {value}")))
    }
}

impl fmt::Display for Mpeg2Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::High => "High",
            Self::High1440 => "High 1440",
            Self::Main => "Main",
            Self::Low => "Low",
        };
        f.write_str(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_constant_values_match_header() {
        assert_eq!(PROFILE_MPEG2_HIGH, 1);
        assert_eq!(PROFILE_MPEG2_SPATIALLY_SCALABLE, 2);
        assert_eq!(PROFILE_MPEG2_SNR_SCALABLE, 3);
        assert_eq!(PROFILE_MPEG2_MAIN, 4);
        assert_eq!(PROFILE_MPEG2_SIMPLE, 5);
        assert_eq!(PROFILE_MPEG2_422, 130);
        assert_eq!(PROFILE_MPEG2_MULTIVIEW, 138);

        assert_eq!(LEVEL_MPEG2_HIGH, 4);
        assert_eq!(LEVEL_MPEG2_HIGH_1440, 6);
        assert_eq!(LEVEL_MPEG2_MAIN, 8);
        assert_eq!(LEVEL_MPEG2_LOW, 10);
    }

    #[test]
    fn profile_roundtrip_and_invalid_handling() {
        let profiles = [
            (PROFILE_MPEG2_HIGH, Mpeg2Profile::High),
            (PROFILE_MPEG2_SPATIALLY_SCALABLE, Mpeg2Profile::SpatiallyScalable),
            (PROFILE_MPEG2_SNR_SCALABLE, Mpeg2Profile::SnrScalable),
            (PROFILE_MPEG2_MAIN, Mpeg2Profile::Main),
            (PROFILE_MPEG2_SIMPLE, Mpeg2Profile::Simple),
            (PROFILE_MPEG2_422, Mpeg2Profile::Profile422),
            (PROFILE_MPEG2_MULTIVIEW, Mpeg2Profile::Multiview),
        ];

        for (raw, expected) in profiles {
            assert_eq!(Mpeg2Profile::from_i32(raw), Some(expected));
            assert_eq!(Mpeg2Profile::try_from(raw), Ok(expected));
            assert_eq!(expected.as_i32(), raw);
            assert_eq!(i32::from(expected), raw);
        }

        assert_eq!(Mpeg2Profile::from_i32(0), None);
        assert_eq!(Mpeg2Profile::from_i32(0x80), None);
        assert!(matches!(
            Mpeg2Profile::try_from(99),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn level_roundtrip_and_invalid_handling() {
        let levels = [
            (LEVEL_MPEG2_HIGH, Mpeg2Level::High),
            (LEVEL_MPEG2_HIGH_1440, Mpeg2Level::High1440),
            (LEVEL_MPEG2_MAIN, Mpeg2Level::Main),
            (LEVEL_MPEG2_LOW, Mpeg2Level::Low),
        ];

        for (raw, expected) in levels {
            assert_eq!(Mpeg2Level::from_i32(raw), Some(expected));
            assert_eq!(Mpeg2Level::try_from(raw), Ok(expected));
            assert_eq!(expected.as_i32(), raw);
            assert_eq!(i32::from(expected), raw);
        }

        assert_eq!(Mpeg2Level::from_i32(0), None);
        assert_eq!(Mpeg2Level::from_i32(5), None);
        assert!(matches!(
            Mpeg2Level::try_from(12),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn display_labels_are_human_readable() {
        assert_eq!(Mpeg2Profile::Profile422.to_string(), "4:2:2");
        assert_eq!(Mpeg2Profile::Multiview.to_string(), "Multiview");
        assert_eq!(Mpeg2Level::High1440.to_string(), "High 1440");
        assert_eq!(Mpeg2Level::Low.to_string(), "Low");
    }
}
