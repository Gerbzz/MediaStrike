//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/mpd/ProgramInformation.cpp`
//! (with companion header `modules/demux/dash/mpd/ProgramInformation.h`).
//!
//! Upstream copyright and license provenance:
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GPL-2.0-or-later redistribution terms.

#[allow(unused_imports)]
use crate::prelude::*;

/// DASH MPD `<ProgramInformation>` metadata element (`dash::mpd::ProgramInformation`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct ProgramInformation {
    more_information_url: String,
    title: String,
    source: String,
    copyright: String,
}

impl ProgramInformation {
    /// Creates an empty `ProgramInformation` record with all fields initialized to empty strings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the `<Source>` text (`ProgramInformation::getSource`).
    pub fn get_source(&self) -> &str {
        &self.source
    }

    /// Sets the `<Source>` text (`ProgramInformation::setSource`).
    pub fn set_source(&mut self, source: impl Into<String>) {
        self.source = source.into();
    }

    /// Returns the `<Copyright>` text (`ProgramInformation::getCopyright`).
    pub fn get_copyright(&self) -> &str {
        &self.copyright
    }

    /// Sets the `<Copyright>` text (`ProgramInformation::setCopyright`).
    pub fn set_copyright(&mut self, copyright: impl Into<String>) {
        self.copyright = copyright.into();
    }

    /// Sets the `moreInformationURL` attribute (`ProgramInformation::setMoreInformationUrl`).
    pub fn set_more_information_url(&mut self, url: impl Into<String>) {
        self.more_information_url = url.into();
    }

    /// Returns the `moreInformationURL` attribute (`ProgramInformation::getMoreInformationUrl`).
    pub fn get_more_information_url(&self) -> &str {
        &self.more_information_url
    }

    /// Returns the `<Title>` text (`ProgramInformation::getTitle`).
    pub fn get_title(&self) -> &str {
        &self.title
    }

    /// Sets the `<Title>` text (`ProgramInformation::setTitle`).
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_fields_are_empty() {
        let info = ProgramInformation::new();
        assert_eq!(info.get_source(), "");
        assert_eq!(info.get_copyright(), "");
        assert_eq!(info.get_more_information_url(), "");
        assert_eq!(info.get_title(), "");
    }

    #[test]
    fn getters_and_setters_roundtrip_and_overwrite() {
        let mut info = ProgramInformation::new();
        info.set_source("Example Broadcaster");
        info.set_copyright("Copyright (c) 2026 Example");
        info.set_more_information_url("https://example.org/info");
        info.set_title("Sample Stream");

        assert_eq!(info.get_source(), "Example Broadcaster");
        assert_eq!(info.get_copyright(), "Copyright (c) 2026 Example");
        assert_eq!(info.get_more_information_url(), "https://example.org/info");
        assert_eq!(info.get_title(), "Sample Stream");

        info.set_title(String::from("Updated Stream"));
        assert_eq!(info.get_title(), "Updated Stream");
        assert_eq!(info.get_source(), "Example Broadcaster");
    }

    #[test]
    fn clone_and_equality() {
        let mut a = ProgramInformation::new();
        a.set_title("Title A");
        a.set_source("Source A");

        let mut b = a.clone();
        assert_eq!(a, b);

        b.set_copyright("All rights reserved");
        assert_ne!(a, b);
    }
}
