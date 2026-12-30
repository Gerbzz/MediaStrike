//! Pure-Rust port of `videolan/vlc` `modules/packetizer/av1.h` (AV1 definitions).
//!
//! Upstream provenance:
//! - File: `modules/packetizer/av1.h`
//! - Copyright (C) 2018 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

use crate::prelude::{VlcError, VlcResult};

/// AV1 Main profile (`AV1_PROFILE_MAIN` in `modules/packetizer/av1.h`).
pub const AV1_PROFILE_MAIN: u8 = 0;

/// AV1 High profile (`AV1_PROFILE_HIGH` in `modules/packetizer/av1.h`).
pub const AV1_PROFILE_HIGH: u8 = 1;

/// AV1 Professional profile (`AV1_PROFILE_PROFESSIONNAL` in `modules/packetizer/av1.h`).
pub const AV1_PROFILE_PROFESSIONNAL: u8 = 2;

/// AV1 bitstream profile (`enum av1_profile_e` in `modules/packetizer/av1.h`).
///
/// Upstream C enum values:
/// - `AV1_PROFILE_MAIN = 0`
/// - `AV1_PROFILE_HIGH = 1`
/// - `AV1_PROFILE_PROFESSIONNAL = 2`
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum Av1Profile {
    /// Main profile (`AV1_PROFILE_MAIN = 0`).
    #[default]
    Main = AV1_PROFILE_MAIN,
    /// High profile (`AV1_PROFILE_HIGH = 1`).
    High = AV1_PROFILE_HIGH,
    /// Professional profile (`AV1_PROFILE_PROFESSIONNAL = 2`).
    Professional = AV1_PROFILE_PROFESSIONNAL,
}

/// Upstream C enum name alias (`enum av1_profile_e`).
#[allow(non_camel_case_types)]
pub type av1_profile_e = Av1Profile;

impl Av1Profile {
    /// Returns the numeric `seq_profile` value (`0..=2`).
    #[inline]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Returns the numeric profile value as `i32` matching the C enum representation.
    #[inline]
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Returns a human-readable profile name.
    #[inline]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Main => "Main",
            Self::High => "High",
            Self::Professional => "Professional",
        }
    }

    /// Parses an `Av1Profile` from an 8-bit `seq_profile` value.
    pub fn from_u8(value: u8) -> VlcResult<Self> {
        match value {
            AV1_PROFILE_MAIN => Ok(Self::Main),
            AV1_PROFILE_HIGH => Ok(Self::High),
            AV1_PROFILE_PROFESSIONNAL => Ok(Self::Professional),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown AV1 profile: {value}"
            ))),
        }
    }

    /// Parses an `Av1Profile` from a signed integer C enum value.
    pub fn from_i32(value: i32) -> VlcResult<Self> {
        let raw = u8::try_from(value)
            .map_err(|_| VlcError::InvalidArg(format!("unknown AV1 profile: {value}")))?;
        Self::from_u8(raw)
    }
}

impl TryFrom<u8> for Av1Profile {
    type Error = VlcError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::from_u8(value)
    }
}

impl TryFrom<i32> for Av1Profile {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Self::from_i32(value)
    }
}

impl From<Av1Profile> for u8 {
    #[inline]
    fn from(profile: Av1Profile) -> Self {
        profile.as_u8()
    }
}

impl From<Av1Profile> for i32 {
    #[inline]
    fn from(profile: Av1Profile) -> Self {
        profile.as_i32()
    }
}

impl fmt::Display for Av1Profile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_constants_and_discriminants_match() {
        assert_eq!(AV1_PROFILE_MAIN, 0);
        assert_eq!(AV1_PROFILE_HIGH, 1);
        assert_eq!(AV1_PROFILE_PROFESSIONNAL, 2);

        assert_eq!(Av1Profile::Main.as_u8(), 0);
        assert_eq!(Av1Profile::High.as_u8(), 1);
        assert_eq!(Av1Profile::Professional.as_u8(), 2);

        assert_eq!(Av1Profile::default(), av1_profile_e::Main);
    }

    #[test]
    fn profile_roundtrip_from_u8_and_i32() {
        for (raw, expected) in [
            (0_u8, Av1Profile::Main),
            (1_u8, Av1Profile::High),
            (2_u8, Av1Profile::Professional),
        ] {
            let parsed_u8 = Av1Profile::try_from(raw).expect("valid u8 profile");
            assert_eq!(parsed_u8, expected);
            assert_eq!(u8::from(parsed_u8), raw);

            let parsed_i32 = Av1Profile::try_from(i32::from(raw)).expect("valid i32 profile");
            assert_eq!(parsed_i32, expected);
            assert_eq!(i32::from(parsed_i32), i32::from(raw));
        }
    }

    #[test]
    fn invalid_profile_values_return_invalid_arg() {
        for invalid_u8 in [3_u8, 7, u8::MAX] {
            let err = Av1Profile::from_u8(invalid_u8).unwrap_err();
            assert!(matches!(err, VlcError::InvalidArg(_)));
        }

        for invalid_i32 in [-1_i32, 3, i32::MAX] {
            let err = Av1Profile::from_i32(invalid_i32).unwrap_err();
            assert!(matches!(err, VlcError::InvalidArg(_)));
        }
    }

    #[test]
    fn display_and_ordering() {
        assert_eq!(Av1Profile::Main.to_string(), "Main");
        assert_eq!(Av1Profile::High.to_string(), "High");
        assert_eq!(Av1Profile::Professional.to_string(), "Professional");
        assert!(Av1Profile::Main < Av1Profile::High);
        assert!(Av1Profile::High < Av1Profile::Professional);
    }
}
