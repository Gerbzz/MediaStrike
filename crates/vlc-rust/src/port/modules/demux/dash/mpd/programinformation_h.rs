//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/mpd/ProgramInformation.h`.
//!
//! Upstream provenance:
//! - File: `modules/demux/dash/mpd/ProgramInformation.h`
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

/// Descriptive metadata about a DASH Media Presentation (`dash::mpd::ProgramInformation`).
///
/// Mirrors the `<ProgramInformation>` MPD element containing optional URL,
/// title, source, and copyright strings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProgramInformation {
    more_information_url: String,
    title: String,
    source: String,
    copyright: String,
}

impl ProgramInformation {
    /// Creates an empty `ProgramInformation` instance with all fields initialized to empty strings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the `moreInformationURL` attribute value (`getMoreInformationUrl`).
    pub fn get_more_information_url(&self) -> &str {
        &self.more_information_url
    }

    /// Sets the `moreInformationURL` attribute value (`setMoreInformationUrl`).
    pub fn set_more_information_url(&mut self, url: impl Into<String>) {
        self.more_information_url = url.into();
    }

    /// Returns the program title (`getTitle`).
    pub fn get_title(&self) -> &str {
        &self.title
    }

    /// Sets the program title (`setTitle`).
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    /// Returns the program source (`getSource`).
    pub fn get_source(&self) -> &str {
        &self.source
    }

    /// Sets the program source (`setSource`).
    pub fn set_source(&mut self, source: impl Into<String>) {
        self.source = source.into();
    }

    /// Returns the copyright notice (`getCopyright`).
    pub fn get_copyright(&self) -> &str {
        &self.copyright
    }

    /// Sets the copyright notice (`setCopyright`).
    pub fn set_copyright(&mut self, copyright: impl Into<String>) {
        self.copyright = copyright.into();
    }
}

#[cfg(test)]
mod tests {
    use super::ProgramInformation;

    #[test]
    fn default_values_are_empty() {
        let info = ProgramInformation::new();
        assert_eq!(info, ProgramInformation::default());
        assert_eq!(info.get_more_information_url(), "");
        assert_eq!(info.get_title(), "");
        assert_eq!(info.get_source(), "");
        assert_eq!(info.get_copyright(), "");
    }

    #[test]
    fn getters_and_setters_update_all_fields() {
        let mut info = ProgramInformation::new();
        info.set_more_information_url("https://example.org/info");
        info.set_title(String::from("DASH Demo Stream"));
        info.set_source("Klagenfurt University");
        info.set_copyright("Copyright (C) 2011");

        assert_eq!(info.get_more_information_url(), "https://example.org/info");
        assert_eq!(info.get_title(), "DASH Demo Stream");
        assert_eq!(info.get_source(), "Klagenfurt University");
        assert_eq!(info.get_copyright(), "Copyright (C) 2011");

        info.set_title("Updated Title");
        assert_eq!(info.get_title(), "Updated Title");
    }

    #[test]
    fn clone_and_equality() {
        let mut a = ProgramInformation::new();
        a.set_more_information_url("https://example.com");
        a.set_title("Title");
        a.set_source("Source");
        a.set_copyright("Copyright");

        let mut b = a.clone();
        assert_eq!(a, b);

        b.set_source("Other Source");
        assert_ne!(a, b);
        assert_eq!(a.get_source(), "Source");
        assert_eq!(b.get_source(), "Other Source");
    }

    #[test]
    fn empty_and_utf8_strings_preserved() {
        let mut info = ProgramInformation::new();
        info.set_copyright("© 2026 MediaStrike — Test");
        info.set_title("Stream α");
        assert_eq!(info.get_copyright(), "© 2026 MediaStrike — Test");
        assert_eq!(info.get_title(), "Stream α");

        info.set_title("");
        assert_eq!(info.get_title(), "");
    }
}
