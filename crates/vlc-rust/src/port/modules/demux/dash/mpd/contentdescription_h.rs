//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/mpd/ContentDescription.h`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/dash/mpd/ContentDescription.h` (dash::mpd::ContentDescription)
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

#[allow(unused_imports)]
use crate::prelude::*;

/// Represents a DASH MPD content descriptor (`dash::mpd::ContentDescription`),
/// pairing a `schemeIdUri` identifier with optional `schemeInformation` payload.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct ContentDescription {
    scheme_id_uri: String,
    scheme_information: String,
}

impl ContentDescription {
    /// Creates an empty `ContentDescription` with blank `schemeIdUri` and `schemeInformation`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the `schemeIdUri` string (`getSchemeIdUri()`).
    pub fn get_scheme_id_uri(&self) -> &str {
        &self.scheme_id_uri
    }

    /// Sets `schemeIdUri` when `uri` is non-empty (`setSchemeIdUri()`).
    ///
    /// Matches upstream VLC `dash::mpd::ContentDescription::setSchemeIdUri`, which
    /// preserves the existing value when given an empty string.
    pub fn set_scheme_id_uri(&mut self, uri: impl AsRef<str>) {
        let uri = uri.as_ref();
        if !uri.is_empty() {
            self.scheme_id_uri.clear();
            self.scheme_id_uri.push_str(uri);
        }
    }

    /// Returns the `schemeInformation` string (`getSchemeInformation()`).
    pub fn get_scheme_information(&self) -> &str {
        &self.scheme_information
    }

    /// Sets `schemeInformation` when `scheme_info` is non-empty (`setSchemeInformation()`).
    ///
    /// Matches upstream VLC `dash::mpd::ContentDescription::setSchemeInformation`,
    /// which preserves the existing value when given an empty string.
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
    use super::ContentDescription;

    #[test]
    fn default_is_empty() {
        let desc = ContentDescription::new();
        assert_eq!(desc.get_scheme_id_uri(), "");
        assert_eq!(desc.get_scheme_information(), "");
        assert_eq!(desc, ContentDescription::default());
    }

    #[test]
    fn sets_and_updates_non_empty_fields() {
        let mut desc = ContentDescription::new();
        desc.set_scheme_id_uri("urn:mpeg:dash:mp4protection:2011");
        desc.set_scheme_information("cenc");

        assert_eq!(desc.get_scheme_id_uri(), "urn:mpeg:dash:mp4protection:2011");
        assert_eq!(desc.get_scheme_information(), "cenc");

        desc.set_scheme_id_uri(String::from("urn:mpeg:dash:role:2011"));
        desc.set_scheme_information(String::from("main"));

        assert_eq!(desc.get_scheme_id_uri(), "urn:mpeg:dash:role:2011");
        assert_eq!(desc.get_scheme_information(), "main");
    }

    #[test]
    fn empty_setters_preserve_existing_values() {
        let mut desc = ContentDescription::new();
        desc.set_scheme_id_uri("urn:mpeg:dash:adaptation-set-switching:2016");
        desc.set_scheme_information("1,2");

        desc.set_scheme_id_uri("");
        desc.set_scheme_information("");

        assert_eq!(
            desc.get_scheme_id_uri(),
            "urn:mpeg:dash:adaptation-set-switching:2016"
        );
        assert_eq!(desc.get_scheme_information(), "1,2");
    }
}
