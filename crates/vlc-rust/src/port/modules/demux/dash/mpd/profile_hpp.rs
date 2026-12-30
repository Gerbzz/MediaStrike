//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/mpd/Profile.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/dash/mpd/Profile.hpp`
//! - Copyright (C) 2010 - 2014 VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;
use std::str::FromStr;

use crate::prelude::*;

/// Canonical DASH MPD profile enumeration (`dash::mpd::Profile::Name`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ProfileName {
    #[default]
    Unknown,
    Full,
    ISOOnDemand,
    ISOMain,
    ISOLive,
    MPEG2TSMain,
    MPEG2TSSimple,
}

/// Type alias matching the C++ nested `Profile::Name` identifier.
pub type Name = ProfileName;

/// Mapping table between `ProfileName` values and MPEG-DASH profile URNs.
const URN_MAP: &[(ProfileName, &str)] = &[
    (ProfileName::Full, "urn:mpeg:dash:profile:full:2011"),
    (
        ProfileName::ISOOnDemand,
        "urn:mpeg:dash:profile:isoff-on-demand:2011",
    ),
    (
        ProfileName::ISOOnDemand,
        "urn:mpeg:mpegB:profile:dash:isoff-basic-on-demand:cm",
    ),
    (
        ProfileName::ISOOnDemand,
        "urn:mpeg:dash:profile:isoff-ondemand:2011",
    ),
    (ProfileName::ISOMain, "urn:mpeg:dash:profile:isoff-main:2011"),
    (ProfileName::ISOLive, "urn:mpeg:dash:profile:isoff-live:2011"),
    (
        ProfileName::MPEG2TSMain,
        "urn:mpeg:dash:profile:mp2t-main:2011",
    ),
    (
        ProfileName::MPEG2TSSimple,
        "urn:mpeg:dash:profile:mp2t-simple:2011",
    ),
];

impl ProfileName {
    /// Resolves a DASH profile URN to a `ProfileName`, returning `ProfileName::Unknown`
    /// if the URN is unrecognized.
    pub fn from_urn(urn: &str) -> Self {
        for &(name, candidate) in URN_MAP {
            if urn == candidate {
                return name;
            }
        }
        Self::Unknown
    }

    /// Returns the primary canonical URN string for this profile, or `""` for `Unknown`.
    pub const fn as_urn(self) -> &'static str {
        match self {
            Self::Full => "urn:mpeg:dash:profile:full:2011",
            Self::ISOOnDemand => "urn:mpeg:dash:profile:isoff-on-demand:2011",
            Self::ISOMain => "urn:mpeg:dash:profile:isoff-main:2011",
            Self::ISOLive => "urn:mpeg:dash:profile:isoff-live:2011",
            Self::MPEG2TSMain => "urn:mpeg:dash:profile:mp2t-main:2011",
            Self::MPEG2TSSimple => "urn:mpeg:dash:profile:mp2t-simple:2011",
            Self::Unknown => "",
        }
    }
}

/// MPEG-DASH MPD profile representation (`dash::mpd::Profile`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Profile {
    profile_type: ProfileName,
}

impl Profile {
    /// Constructs a `Profile` from an explicit `ProfileName` (`Profile(Name)`).
    pub const fn new(name: ProfileName) -> Self {
        Self { profile_type: name }
    }

    /// Constructs a `Profile` by resolving a URN string (`Profile(const std::string &)`).
    pub fn from_urn(urn: &str) -> Self {
        Self {
            profile_type: Self::get_name_by_urn(urn),
        }
    }

    /// Parses a profile URN and returns `VlcError::NotFound` when unknown.
    pub fn parse_urn_strict(urn: &str) -> VlcResult<Self> {
        let name = Self::get_name_by_urn(urn);
        if name == ProfileName::Unknown {
            Err(VlcError::NotFound(format!("unknown DASH profile URN: {urn}")))
        } else {
            Ok(Self::new(name))
        }
    }

    /// Returns the underlying `ProfileName` (`operator Profile::Name()`).
    pub const fn name(self) -> ProfileName {
        self.profile_type
    }

    /// Returns the canonical URN string for this profile (`operator std::string()`).
    pub const fn as_urn(self) -> &'static str {
        self.profile_type.as_urn()
    }

    /// Resolves a URN string to `ProfileName` (`getNameByURN`).
    fn get_name_by_urn(urn: &str) -> ProfileName {
        ProfileName::from_urn(urn)
    }
}

impl From<ProfileName> for Profile {
    fn from(name: ProfileName) -> Self {
        Self::new(name)
    }
}

impl From<Profile> for ProfileName {
    fn from(profile: Profile) -> Self {
        profile.profile_type
    }
}

impl From<&str> for Profile {
    fn from(urn: &str) -> Self {
        Self::from_urn(urn)
    }
}

impl From<String> for Profile {
    fn from(urn: String) -> Self {
        Self::from_urn(&urn)
    }
}

impl From<Profile> for String {
    fn from(profile: Profile) -> Self {
        profile.as_urn().to_owned()
    }
}

impl FromStr for Profile {
    type Err = VlcError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse_urn_strict(s)
    }
}

impl fmt::Display for Profile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_urn())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_and_conversions_match_cpp_contract() {
        let p_enum = Profile::new(ProfileName::ISOLive);
        let p_urn = Profile::from_urn("urn:mpeg:dash:profile:isoff-live:2011");

        assert_eq!(p_enum, p_urn);
        assert_eq!(ProfileName::from(p_enum), ProfileName::ISOLive);
        assert_eq!(
            String::from(p_enum),
            "urn:mpeg:dash:profile:isoff-live:2011"
        );
        assert_eq!(p_enum.to_string(), "urn:mpeg:dash:profile:isoff-live:2011");
    }

    #[test]
    fn on_demand_urn_aliases_resolve_to_canonical_urn() {
        let aliases = [
            "urn:mpeg:dash:profile:isoff-on-demand:2011",
            "urn:mpeg:mpegB:profile:dash:isoff-basic-on-demand:cm",
            "urn:mpeg:dash:profile:isoff-ondemand:2011",
        ];

        for alias in aliases {
            let profile = Profile::from(alias);
            assert_eq!(profile.name(), ProfileName::ISOOnDemand);
            assert_eq!(
                profile.as_urn(),
                "urn:mpeg:dash:profile:isoff-on-demand:2011"
            );
        }
    }

    #[test]
    fn all_profiles_round_trip_and_unknown_handled() {
        let known = [
            (ProfileName::Full, "urn:mpeg:dash:profile:full:2011"),
            (
                ProfileName::ISOOnDemand,
                "urn:mpeg:dash:profile:isoff-on-demand:2011",
            ),
            (ProfileName::ISOMain, "urn:mpeg:dash:profile:isoff-main:2011"),
            (ProfileName::ISOLive, "urn:mpeg:dash:profile:isoff-live:2011"),
            (
                ProfileName::MPEG2TSMain,
                "urn:mpeg:dash:profile:mp2t-main:2011",
            ),
            (
                ProfileName::MPEG2TSSimple,
                "urn:mpeg:dash:profile:mp2t-simple:2011",
            ),
        ];

        for (expected_name, urn) in known {
            let parsed: Profile = urn.parse().expect("known profile URN must parse");
            assert_eq!(parsed.name(), expected_name);
            assert_eq!(parsed.as_urn(), urn);
        }

        let unknown = Profile::from_urn("urn:example:unknown");
        assert_eq!(unknown.name(), ProfileName::Unknown);
        assert_eq!(unknown.as_urn(), "");
        assert!(matches!(
            "urn:example:unknown".parse::<Profile>(),
            Err(VlcError::NotFound(_))
        ));
    }
}
