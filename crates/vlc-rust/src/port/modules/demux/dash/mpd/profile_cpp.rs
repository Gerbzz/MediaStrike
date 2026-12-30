//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/mpd/Profile.cpp`
//! (with declarations from `modules/demux/dash/mpd/Profile.hpp`).
//!
//! Copyright (C) 2010 - 2014 VideoLAN and VLC Authors
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::fmt;

use crate::prelude::*;

/// DASH MPD profile identifier (`dash::mpd::Profile::Name`).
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

/// Alias matching the upstream nested `Profile::Name` type name.
pub type Name = ProfileName;

/// Entry in the static profile-to-URN mapping table (`urnmap[]`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct UrnMapping {
    pub name: ProfileName,
    pub urn: &'static str,
}

/// Canonical and alias DASH profile URN mapping table (`urnmap[]`).
///
/// Order is significant: `Profile::as_urn()` returns the first entry matching
/// a given `ProfileName`, while `Profile::get_name_by_urn()` matches any alias
/// before the `ProfileName::Unknown` sentinel.
pub const URN_MAP: &[UrnMapping] = &[
    UrnMapping {
        name: ProfileName::Full,
        urn: "urn:mpeg:dash:profile:full:2011",
    },
    UrnMapping {
        name: ProfileName::ISOOnDemand,
        urn: "urn:mpeg:dash:profile:isoff-on-demand:2011",
    },
    UrnMapping {
        name: ProfileName::ISOOnDemand,
        urn: "urn:mpeg:mpegB:profile:dash:isoff-basic-on-demand:cm",
    },
    UrnMapping {
        name: ProfileName::ISOOnDemand,
        urn: "urn:mpeg:dash:profile:isoff-ondemand:2011",
    },
    UrnMapping {
        name: ProfileName::ISOMain,
        urn: "urn:mpeg:dash:profile:isoff-main:2011",
    },
    UrnMapping {
        name: ProfileName::ISOLive,
        urn: "urn:mpeg:dash:profile:isoff-live:2011",
    },
    UrnMapping {
        name: ProfileName::MPEG2TSMain,
        urn: "urn:mpeg:dash:profile:mp2t-main:2011",
    },
    UrnMapping {
        name: ProfileName::MPEG2TSSimple,
        urn: "urn:mpeg:dash:profile:mp2t-simple:2011",
    },
    UrnMapping {
        name: ProfileName::Unknown,
        urn: "",
    },
];

/// MPEG-DASH MPD profile wrapper (`dash::mpd::Profile`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Profile {
    profile_type: ProfileName,
}

impl Profile {
    /// Constructs a `Profile` from a `ProfileName` (`Profile::Profile(Name)`).
    pub const fn new(name: ProfileName) -> Self {
        Self { profile_type: name }
    }

    /// Constructs a `Profile` from a `ProfileName` (`Profile::Profile(Name)`).
    pub const fn from_name(name: ProfileName) -> Self {
        Self::new(name)
    }

    /// Constructs a `Profile` by resolving a DASH URN string (`Profile::Profile(const std::string &)`).
    pub fn from_urn(urn: &str) -> Self {
        Self {
            profile_type: Self::get_name_by_urn(urn),
        }
    }

    /// Resolves a URN string to its `ProfileName` (`Profile::getNameByURN`).
    pub fn get_name_by_urn(urn: &str) -> ProfileName {
        for entry in URN_MAP {
            if entry.name == ProfileName::Unknown {
                break;
            }
            if urn == entry.urn {
                return entry.name;
            }
        }
        ProfileName::Unknown
    }

    /// Returns the underlying `ProfileName` (`Profile::operator Profile::Name()`).
    pub const fn name(&self) -> ProfileName {
        self.profile_type
    }

    /// Returns the primary URN string for this profile, or `""` for `Unknown`
    /// (`Profile::operator std::string()`).
    pub fn as_urn(&self) -> &'static str {
        for entry in URN_MAP {
            if entry.name == ProfileName::Unknown {
                break;
            }
            if entry.name == self.profile_type {
                return entry.urn;
            }
        }
        ""
    }

    /// Converts this profile to an owned URN `String` (`Profile::operator std::string()`).
    pub fn to_urn_string(&self) -> String {
        self.as_urn().to_string()
    }
}

impl From<ProfileName> for Profile {
    fn from(name: ProfileName) -> Self {
        Self::from_name(name)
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

impl From<&String> for Profile {
    fn from(urn: &String) -> Self {
        Self::from_urn(urn.as_str())
    }
}

impl From<Profile> for ProfileName {
    fn from(profile: Profile) -> Self {
        profile.profile_type
    }
}

impl From<&Profile> for ProfileName {
    fn from(profile: &Profile) -> Self {
        profile.profile_type
    }
}

impl From<Profile> for String {
    fn from(profile: Profile) -> Self {
        profile.to_urn_string()
    }
}

impl From<&Profile> for String {
    fn from(profile: &Profile) -> Self {
        profile.to_urn_string()
    }
}

impl fmt::Display for Profile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_urn())
    }
}

impl fmt::Display for ProfileName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(Profile::from_name(*self).as_urn())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_name_to_canonical_urn_round_trip() {
        let cases = [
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
            (ProfileName::Unknown, ""),
        ];

        for (name, expected_urn) in cases {
            let p = Profile::from_name(name);
            assert_eq!(p.name(), name);
            assert_eq!(p.as_urn(), expected_urn);
            assert_eq!(String::from(p), expected_urn);
            assert_eq!(p.to_string(), expected_urn);
            if name != ProfileName::Unknown {
                assert_eq!(Profile::from_urn(expected_urn), p);
            }
        }
    }

    #[test]
    fn iso_on_demand_aliases_resolve_and_canonicalize() {
        let aliases = [
            "urn:mpeg:dash:profile:isoff-on-demand:2011",
            "urn:mpeg:mpegB:profile:dash:isoff-basic-on-demand:cm",
            "urn:mpeg:dash:profile:isoff-ondemand:2011",
        ];

        for urn in aliases {
            let profile = Profile::from_urn(urn);
            assert_eq!(profile.name(), ProfileName::ISOOnDemand);
            assert_eq!(
                profile.as_urn(),
                "urn:mpeg:dash:profile:isoff-on-demand:2011"
            );
        }
    }

    #[test]
    fn unknown_and_empty_urns_map_to_unknown() {
        let unknown_inputs = [
            "",
            "urn:mpeg:dash:profile:nonexistent:2026",
            "URN:MPEG:DASH:PROFILE:FULL:2011",
            "urn:mpeg:dash:profile:full:2011 ",
        ];

        for urn in unknown_inputs {
            let profile = Profile::from(urn);
            assert_eq!(profile.name(), ProfileName::Unknown);
            assert_eq!(profile.as_urn(), "");
            assert_eq!(ProfileName::from(profile), ProfileName::Unknown);
        }
    }

    #[test]
    fn equality_and_from_conversions_match_cpp_semantics() {
        let by_name = Profile::from_name(ProfileName::ISOLive);
        let by_urn = Profile::from("urn:mpeg:dash:profile:isoff-live:2011");
        let by_string = Profile::from(String::from("urn:mpeg:dash:profile:isoff-live:2011"));
        let other = Profile::from_name(ProfileName::ISOMain);

        assert_eq!(by_name, by_urn);
        assert_eq!(by_urn, by_string);
        assert_ne!(by_name, other);
        assert_eq!(Profile::default().name(), ProfileName::Unknown);
    }
}
