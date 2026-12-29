//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/mpd/ContentDescription.cpp`
//! (and its paired declaration `modules/demux/dash/mpd/ContentDescription.h`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2010 - 2011 Klagenfurt University
//! Authors: Christopher Mueller, Christian Timmerer
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// Represents an MPD `ContentDescription` descriptor (`dash::mpd::ContentDescription`),
/// pairing a scheme identifier URI with optional scheme-specific information.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct ContentDescription {
    scheme_id_uri: String,
    scheme_information: String,
}

impl ContentDescription {
    /// Creates an empty `ContentDescription` with blank `scheme_id_uri` and `scheme_information`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the scheme identifier URI (`ContentDescription::getSchemeIdUri`).
    pub fn get_scheme_id_uri(&self) -> &str {
        &self.scheme_id_uri
    }

    /// Idiomatic alias for [`Self::get_scheme_id_uri`].
    pub fn scheme_id_uri(&self) -> &str {
        &self.scheme_id_uri
    }

    /// Sets the scheme identifier URI if `uri` is non-empty (`ContentDescription::setSchemeIdUri`).
    ///
    /// Empty strings are ignored, preserving any existing value in accordance with upstream VLC.
    pub fn set_scheme_id_uri(&mut self, uri: impl AsRef<str>) {
        let uri = uri.as_ref();
        if !uri.is_empty() {
            self.scheme_id_uri.clear();
            self.scheme_id_uri.push_str(uri);
        }
    }

    /// Returns the scheme information payload (`ContentDescription::getSchemeInformation`).
    pub fn get_scheme_information(&self) -> &str {
        &self.scheme_information
    }

    /// Idiomatic alias for [`Self::get_scheme_information`].
    pub fn scheme_information(&self) -> &str {
        &self.scheme_information
    }

    /// Sets the scheme information payload if `scheme_info` is non-empty
    /// (`ContentDescription::setSchemeInformation`).
    ///
    /// Empty strings are ignored, preserving any existing value in accordance with upstream VLC.
    pub fn set_scheme_information(&mut self, scheme_info: impl AsRef<str>) {
        let scheme_info = scheme_info.as_ref();
        if !scheme_info.is_empty() {
            self.scheme_information.clear();
            self.scheme_information.push_str(scheme_info);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_empty() {
        let desc = ContentDescription::new();
        assert_eq!(desc.get_scheme_id_uri(), "");
        assert_eq!(desc.scheme_id_uri(), "");
        assert_eq!(desc.get_scheme_information(), "");
        assert_eq!(desc.scheme_information(), "");
    }

    #[test]
    fn ignores_empty_updates_and_preserves_existing_values() {
        let mut desc = ContentDescription::new();

        // Empty inputs on fresh instance remain empty.
        desc.set_scheme_id_uri("");
        desc.set_scheme_information("");
        assert_eq!(desc.get_scheme_id_uri(), "");
        assert_eq!(desc.get_scheme_information(), "");

        // Non-empty inputs update fields.
        desc.set_scheme_id_uri("urn:mpeg:dash:role:2011");
        desc.set_scheme_information("main");
        assert_eq!(desc.get_scheme_id_uri(), "urn:mpeg:dash:role:2011");
        assert_eq!(desc.get_scheme_information(), "main");

        // Subsequent empty inputs do not overwrite existing values.
        desc.set_scheme_id_uri("");
        desc.set_scheme_information("");
        assert_eq!(desc.get_scheme_id_uri(), "urn:mpeg:dash:role:2011");
        assert_eq!(desc.get_scheme_information(), "main");
    }

    #[test]
    fn overwrites_with_new_non_empty_values() {
        let mut desc = ContentDescription::new();
        desc.set_scheme_id_uri("urn:example:scheme:v1");
        desc.set_scheme_information("info-v1");

        desc.set_scheme_id_uri("urn:example:scheme:v2");
        desc.set_scheme_information("info-v2");

        assert_eq!(desc.scheme_id_uri(), "urn:example:scheme:v2");
        assert_eq!(desc.scheme_information(), "info-v2");
    }
}
