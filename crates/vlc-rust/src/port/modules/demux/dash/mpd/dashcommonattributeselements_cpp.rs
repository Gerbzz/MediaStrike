//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/mpd/DASHCommonAttributesElements.cpp`.
//!
//! Defines the common MPD attributes and child descriptor elements shared by
//! DASH AdaptationSet / Representation / ContentComponent nodes.
//!
//! Upstream provenance:
//! - Source: `modules/demux/dash/mpd/DASHCommonAttributesElements.cpp` (and `.h`)
//! - Copyright © 2011 VideoLAN
//! - Authors: Hugo Beauzée-Luyssen <hugo@beauzee.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Self-contained representation of `dash::mpd::ContentDescription` used by
/// `ContentProtection`, `Accessibility`, `Rating`, and `Viewpoint` elements.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContentDescription {
    scheme_id_uri: String,
    scheme_information: String,
}

impl ContentDescription {
    /// Creates an empty `ContentDescription`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a `ContentDescription` populated with non-empty scheme fields.
    pub fn with_scheme(
        scheme_id_uri: impl Into<String>,
        scheme_information: impl Into<String>,
    ) -> Self {
        let mut desc = Self::new();
        desc.set_scheme_id_uri(scheme_id_uri);
        desc.set_scheme_information(scheme_information);
        desc
    }

    /// Returns the `@schemeIdUri` attribute value.
    pub fn get_scheme_id_uri(&self) -> &str {
        &self.scheme_id_uri
    }

    /// Sets `@schemeIdUri` if `uri` is non-empty (matches upstream semantics).
    pub fn set_scheme_id_uri(&mut self, uri: impl Into<String>) {
        let uri = uri.into();
        if !uri.is_empty() {
            self.scheme_id_uri = uri;
        }
    }

    /// Returns the `@value` / scheme information string.
    pub fn get_scheme_information(&self) -> &str {
        &self.scheme_information
    }

    /// Sets scheme information if `scheme_info` is non-empty (matches upstream semantics).
    pub fn set_scheme_information(&mut self, scheme_info: impl Into<String>) {
        let scheme_info = scheme_info.into();
        if !scheme_info.is_empty() {
            self.scheme_information = scheme_info;
        }
    }
}

/// Common attributes and descriptor elements for DASH MPD nodes
/// (`dash::mpd::DASHCommonAttributesElements`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DashCommonAttributesElements {
    par_x: i32,
    par_y: i32,
    frame_rate: i32,
    channels: Vec<String>,
    sample_rates: Vec<i32>,
    content_protections: Vec<ContentDescription>,
    accessibilities: Vec<ContentDescription>,
    ratings: Vec<ContentDescription>,
    viewpoints: Vec<ContentDescription>,
}

/// Alias matching the exact upstream C++ class identifier.
pub type DASHCommonAttributesElements = DashCommonAttributesElements;

impl Default for DashCommonAttributesElements {
    fn default() -> Self {
        Self::new()
    }
}

impl DashCommonAttributesElements {
    /// Initializes common DASH attributes with upstream defaults:
    /// `par_x = 1`, `par_y = 1`, `frame_rate = -1`.
    pub fn new() -> Self {
        Self {
            par_x: 1,
            par_y: 1,
            frame_rate: -1,
            channels: Vec::new(),
            sample_rates: Vec::new(),
            content_protections: Vec::new(),
            accessibilities: Vec::new(),
            ratings: Vec::new(),
            viewpoints: Vec::new(),
        }
    }

    /// Returns the horizontal pixel aspect ratio (`@par` numerator).
    pub fn get_par_x(&self) -> i32 {
        self.par_x
    }

    /// Sets the horizontal pixel aspect ratio when `par_x > 0`.
    pub fn set_par_x(&mut self, par_x: i32) {
        if par_x > 0 {
            self.par_x = par_x;
        }
    }

    /// Returns the vertical pixel aspect ratio (`@par` denominator).
    pub fn get_par_y(&self) -> i32 {
        self.par_y
    }

    /// Sets the vertical pixel aspect ratio when `par_y > 0`.
    ///
    /// Note: Upstream `DASHCommonAttributesElements.cpp` accidentally called
    /// `this->setParY(parY)` recursively; this port assigns `self.par_y` directly
    /// as intended by the guard and matching `setParX`.
    pub fn set_par_y(&mut self, par_y: i32) {
        if par_y > 0 {
            self.par_y = par_y;
        }
    }

    /// Returns the pixel aspect ratio as a `VlcRational` (`par_x / par_y`).
    pub fn par_ratio(&self) -> VlcRational {
        VlcRational::new(self.par_x.max(0) as u32, self.par_y.max(0) as u32)
    }

    /// Returns the frame rate, or `-1` if unset.
    pub fn get_frame_rate(&self) -> i32 {
        self.frame_rate
    }

    /// Sets the frame rate when `frame_rate > 0`.
    pub fn set_frame_rate(&mut self, frame_rate: i32) {
        if frame_rate > 0 {
            self.frame_rate = frame_rate;
        }
    }

    /// Returns the list of audio channel configuration descriptors.
    pub fn get_number_of_channels(&self) -> &[String] {
        &self.channels
    }

    /// Appends a channel configuration string if non-empty.
    pub fn add_channel(&mut self, channel: impl Into<String>) {
        let channel = channel.into();
        if !channel.is_empty() {
            self.channels.push(channel);
        }
    }

    /// Returns the list of audio sampling rates (in Hz).
    pub fn get_sampling_rates(&self) -> &[i32] {
        &self.sample_rates
    }

    /// Appends an audio sampling rate when `sample_rate > 0`.
    pub fn add_sample_rate(&mut self, sample_rate: i32) {
        if sample_rate > 0 {
            self.sample_rates.push(sample_rate);
        }
    }

    /// Returns all `ContentProtection` descriptors.
    pub fn get_content_protections(&self) -> &[ContentDescription] {
        &self.content_protections
    }

    /// Appends a `ContentProtection` descriptor if present (`Some`).
    pub fn add_content_protection(&mut self, desc: impl Into<Option<ContentDescription>>) {
        Self::push_description(&mut self.content_protections, desc.into());
    }

    /// Returns all `Accessibility` descriptors.
    pub fn get_accessibilities(&self) -> &[ContentDescription] {
        &self.accessibilities
    }

    /// Appends an `Accessibility` descriptor if present (`Some`).
    pub fn add_accessibility(&mut self, desc: impl Into<Option<ContentDescription>>) {
        Self::push_description(&mut self.accessibilities, desc.into());
    }

    /// Returns all `Rating` descriptors.
    pub fn get_ratings(&self) -> &[ContentDescription] {
        &self.ratings
    }

    /// Appends a `Rating` descriptor if present (`Some`).
    pub fn add_rating(&mut self, desc: impl Into<Option<ContentDescription>>) {
        Self::push_description(&mut self.ratings, desc.into());
    }

    /// Returns all `Viewpoint` descriptors.
    pub fn get_viewpoints(&self) -> &[ContentDescription] {
        &self.viewpoints
    }

    /// Appends a `Viewpoint` descriptor if present (`Some`).
    pub fn add_viewpoint(&mut self, desc: impl Into<Option<ContentDescription>>) {
        Self::push_description(&mut self.viewpoints, desc.into());
    }

    fn push_description(
        list: &mut Vec<ContentDescription>,
        desc: Option<ContentDescription>,
    ) {
        if let Some(d) = desc {
            list.push(d);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_upstream() {
        let attrs = DASHCommonAttributesElements::new();
        assert_eq!(attrs.get_par_x(), 1);
        assert_eq!(attrs.get_par_y(), 1);
        assert_eq!(attrs.get_frame_rate(), -1);
        assert_eq!(attrs.par_ratio(), VlcRational::new(1, 1));
        assert!(attrs.get_number_of_channels().is_empty());
        assert!(attrs.get_sampling_rates().is_empty());
        assert!(attrs.get_content_protections().is_empty());
        assert!(attrs.get_accessibilities().is_empty());
        assert!(attrs.get_ratings().is_empty());
        assert!(attrs.get_viewpoints().is_empty());
    }

    #[test]
    fn par_and_frame_rate_validate_positive_values() {
        let mut attrs = DashCommonAttributesElements::new();

        attrs.set_par_x(16);
        attrs.set_par_y(9);
        attrs.set_frame_rate(60);
        assert_eq!(attrs.get_par_x(), 16);
        assert_eq!(attrs.get_par_y(), 9);
        assert_eq!(attrs.get_frame_rate(), 60);
        assert_eq!(attrs.par_ratio(), VlcRational::new(16, 9));

        // Non-positive values must be ignored.
        attrs.set_par_x(0);
        attrs.set_par_x(-4);
        attrs.set_par_y(0);
        attrs.set_par_y(-3);
        attrs.set_frame_rate(0);
        attrs.set_frame_rate(-24);
        assert_eq!(attrs.get_par_x(), 16);
        assert_eq!(attrs.get_par_y(), 9);
        assert_eq!(attrs.get_frame_rate(), 60);
    }

    #[test]
    fn channels_and_sample_rates_filter_invalid_entries() {
        let mut attrs = DashCommonAttributesElements::new();

        attrs.add_channel("");
        attrs.add_channel("2");
        attrs.add_channel("6");
        assert_eq!(
            attrs.get_number_of_channels(),
            &["2".to_string(), "6".to_string()]
        );

        attrs.add_sample_rate(0);
        attrs.add_sample_rate(-44100);
        attrs.add_sample_rate(44100);
        attrs.add_sample_rate(48000);
        assert_eq!(attrs.get_sampling_rates(), &[44100, 48000]);
    }

    #[test]
    fn content_descriptions_ignore_none_and_preserve_order() {
        let mut attrs = DashCommonAttributesElements::new();

        let mut cp = ContentDescription::with_scheme("urn:mpeg:dash:mp4protection:2011", "cenc");
        // Empty updates are ignored by ContentDescription.
        cp.set_scheme_id_uri("");
        cp.set_scheme_information("");
        assert_eq!(cp.get_scheme_id_uri(), "urn:mpeg:dash:mp4protection:2011");
        assert_eq!(cp.get_scheme_information(), "cenc");

        attrs.add_content_protection(None);
        attrs.add_content_protection(cp.clone());
        assert_eq!(attrs.get_content_protections(), &[cp]);

        let acc = ContentDescription::with_scheme("urn:tva:metadata:cs:AudioPurposeCS:2007", "1");
        attrs.add_accessibility(None);
        attrs.add_accessibility(acc.clone());
        assert_eq!(attrs.get_accessibilities(), &[acc]);

        let rating = ContentDescription::with_scheme("urn:mpeg:dash:mpaa", "PG");
        attrs.add_rating(None);
        attrs.add_rating(rating.clone());
        assert_eq!(attrs.get_ratings(), &[rating]);

        let vp = ContentDescription::with_scheme("urn:mpeg:dash:viewpoint:2011", "main");
        attrs.add_viewpoint(None);
        attrs.add_viewpoint(vp.clone());
        assert_eq!(attrs.get_viewpoints(), &[vp]);
    }
}
