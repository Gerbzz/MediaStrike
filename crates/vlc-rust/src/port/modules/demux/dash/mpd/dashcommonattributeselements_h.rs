//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/mpd/DASHCommonAttributesElements.h`.
//!
//! Upstream provenance:
//! - File: `modules/demux/dash/mpd/DASHCommonAttributesElements.h`
//! - Copyright © 2011 VideoLAN (Author: Hugo Beauzée-Luyssen)
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!
//! Defines the common MPEG-DASH MPD attributes (`par`, `frameRate`,
//! `audioSamplingRate`, `AudioChannelConfiguration` channel counts) and
//! descriptor element lists (`ContentProtection`, `Accessibility`, `Rating`,
//! `Viewpoint`) shared across DASH MPD elements.

#![allow(dead_code)]

use crate::prelude::*;

/// Default horizontal pixel aspect ratio (`parX = 1`) in `DASHCommonAttributesElements`.
pub const DEFAULT_PAR_X: i32 = 1;

/// Default vertical pixel aspect ratio (`parY = 1`) in `DASHCommonAttributesElements`.
pub const DEFAULT_PAR_Y: i32 = 1;

/// Sentinel value indicating an unset `frameRate` attribute (`frameRate = -1`).
pub const UNSET_FRAME_RATE: i32 = -1;

/// Rust representation of the forward-declared `dash::mpd::ContentDescription`
/// descriptor element (`schemeIdUri` + `value`/scheme information).
#[derive(Debug, Clone, Default, Eq, PartialEq, Hash)]
pub struct ContentDescription {
    scheme_id_uri: String,
    scheme_information: String,
}

impl ContentDescription {
    /// Creates a new `ContentDescription` with the given `schemeIdUri` and scheme information.
    pub fn new(
        scheme_id_uri: impl Into<String>,
        scheme_information: impl Into<String>,
    ) -> Self {
        Self {
            scheme_id_uri: scheme_id_uri.into(),
            scheme_information: scheme_information.into(),
        }
    }

    /// Returns the `schemeIdUri` attribute (`getSchemeIdUri`).
    pub fn scheme_id_uri(&self) -> &str {
        &self.scheme_id_uri
    }

    /// Sets the `schemeIdUri` attribute (`setSchemeIdUri`).
    pub fn set_scheme_id_uri(&mut self, uri: impl Into<String>) {
        self.scheme_id_uri = uri.into();
    }

    /// Returns the scheme information / value (`getSchemeInformation`).
    pub fn scheme_information(&self) -> &str {
        &self.scheme_information
    }

    /// Sets the scheme information / value (`setSchemeInformation`).
    pub fn set_scheme_information(&mut self, scheme_info: impl Into<String>) {
        self.scheme_information = scheme_info.into();
    }
}

/// Polymorphic interface corresponding to the virtual C++ base class
/// `dash::mpd::DASHCommonAttributesElements`.
pub trait DashCommonAttributes {
    fn par_x(&self) -> i32;
    fn set_par_x(&mut self, par_x: i32);

    fn par_y(&self) -> i32;
    fn set_par_y(&mut self, par_y: i32);

    fn frame_rate(&self) -> i32;
    fn set_frame_rate(&mut self, frame_rate: i32);

    fn number_of_channels(&self) -> &[String];
    fn add_channel(&mut self, channel: String);

    fn sampling_rates(&self) -> &[i32];
    fn add_sample_rate(&mut self, sample_rate: i32);

    fn content_protections(&self) -> &[ContentDescription];
    fn add_content_protection(&mut self, desc: ContentDescription);

    fn accessibilities(&self) -> &[ContentDescription];
    fn add_accessibility(&mut self, desc: ContentDescription);

    fn ratings(&self) -> &[ContentDescription];
    fn add_rating(&mut self, desc: ContentDescription);

    fn viewpoints(&self) -> &[ContentDescription];
    fn add_viewpoint(&mut self, desc: ContentDescription);
}

/// Common attributes and descriptor elements for MPEG-DASH MPD nodes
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

/// Upstream C++ class name alias for callers mirroring `DASHCommonAttributesElements`.
pub type DASHCommonAttributesElements = DashCommonAttributesElements;

impl Default for DashCommonAttributesElements {
    fn default() -> Self {
        Self::new()
    }
}

impl DashCommonAttributesElements {
    /// Constructs a new `DashCommonAttributesElements` with upstream defaults:
    /// `parX = 1`, `parY = 1`, `frameRate = -1`, and empty descriptor lists.
    pub fn new() -> Self {
        Self {
            par_x: DEFAULT_PAR_X,
            par_y: DEFAULT_PAR_Y,
            frame_rate: UNSET_FRAME_RATE,
            channels: Vec::new(),
            sample_rates: Vec::new(),
            content_protections: Vec::new(),
            accessibilities: Vec::new(),
            ratings: Vec::new(),
            viewpoints: Vec::new(),
        }
    }

    /// Returns the horizontal pixel aspect ratio (`getParX`).
    pub fn get_par_x(&self) -> i32 {
        self.par_x
    }

    /// Sets the horizontal pixel aspect ratio (`setParX`) if `par_x > 0`.
    pub fn set_par_x(&mut self, par_x: i32) {
        if par_x > 0 {
            self.par_x = par_x;
        }
    }

    /// Returns the vertical pixel aspect ratio (`getParY`).
    pub fn get_par_y(&self) -> i32 {
        self.par_y
    }

    /// Sets the vertical pixel aspect ratio (`setParY`) if `par_y > 0`.
    pub fn set_par_y(&mut self, par_y: i32) {
        if par_y > 0 {
            self.par_y = par_y;
        }
    }

    /// Returns the pixel aspect ratio as a `VlcRational`.
    pub fn pixel_aspect_ratio(&self) -> VlcRational {
        let num = u32::try_from(self.par_x).unwrap_or(1);
        let den = u32::try_from(self.par_y).unwrap_or(1);
        VlcRational::new(num, if den == 0 { 1 } else { den })
    }

    /// Returns the frame rate, or `UNSET_FRAME_RATE` (`-1`) if unset (`getFrameRate`).
    pub fn get_frame_rate(&self) -> i32 {
        self.frame_rate
    }

    /// Sets the frame rate (`setFrameRate`) if `frame_rate > 0`.
    pub fn set_frame_rate(&mut self, frame_rate: i32) {
        if frame_rate > 0 {
            self.frame_rate = frame_rate;
        }
    }

    /// Returns the list of audio channel count strings (`getNumberOfChannels`).
    pub fn get_number_of_channels(&self) -> &[String] {
        &self.channels
    }

    /// Appends a non-empty audio channel count string (`addChannel`).
    pub fn add_channel(&mut self, channel: impl Into<String>) {
        let channel = channel.into();
        if !channel.is_empty() {
            self.channels.push(channel);
        }
    }

    /// Returns the list of audio sampling rates in Hz (`getSamplingRates`).
    pub fn get_sampling_rates(&self) -> &[i32] {
        &self.sample_rates
    }

    /// Appends a positive audio sampling rate in Hz (`addSampleRate`).
    pub fn add_sample_rate(&mut self, sample_rate: i32) {
        if sample_rate > 0 {
            self.sample_rates.push(sample_rate);
        }
    }

    /// Returns the `ContentProtection` descriptors (`getContentProtections`).
    pub fn get_content_protections(&self) -> &[ContentDescription] {
        &self.content_protections
    }

    /// Appends a `ContentProtection` descriptor (`addContentProtection`).
    pub fn add_content_protection(&mut self, desc: ContentDescription) {
        self.content_protections.push(desc);
    }

    /// Returns the `Accessibility` descriptors (`getAccessibilities`).
    pub fn get_accessibilities(&self) -> &[ContentDescription] {
        &self.accessibilities
    }

    /// Appends an `Accessibility` descriptor (`addAccessibility`).
    pub fn add_accessibility(&mut self, desc: ContentDescription) {
        self.accessibilities.push(desc);
    }

    /// Returns the `Rating` descriptors (`getRatings`).
    pub fn get_ratings(&self) -> &[ContentDescription] {
        &self.ratings
    }

    /// Appends a `Rating` descriptor (`addRating`).
    pub fn add_rating(&mut self, desc: ContentDescription) {
        self.ratings.push(desc);
    }

    /// Returns the `Viewpoint` descriptors (`getViewpoints`).
    pub fn get_viewpoints(&self) -> &[ContentDescription] {
        &self.viewpoints
    }

    /// Appends a `Viewpoint` descriptor (`addViewpoint`).
    pub fn add_viewpoint(&mut self, desc: ContentDescription) {
        self.viewpoints.push(desc);
    }
}

impl DashCommonAttributes for DashCommonAttributesElements {
    fn par_x(&self) -> i32 {
        self.get_par_x()
    }

    fn set_par_x(&mut self, par_x: i32) {
        Self::set_par_x(self, par_x);
    }

    fn par_y(&self) -> i32 {
        self.get_par_y()
    }

    fn set_par_y(&mut self, par_y: i32) {
        Self::set_par_y(self, par_y);
    }

    fn frame_rate(&self) -> i32 {
        self.get_frame_rate()
    }

    fn set_frame_rate(&mut self, frame_rate: i32) {
        Self::set_frame_rate(self, frame_rate);
    }

    fn number_of_channels(&self) -> &[String] {
        self.get_number_of_channels()
    }

    fn add_channel(&mut self, channel: String) {
        Self::add_channel(self, channel);
    }

    fn sampling_rates(&self) -> &[i32] {
        self.get_sampling_rates()
    }

    fn add_sample_rate(&mut self, sample_rate: i32) {
        Self::add_sample_rate(self, sample_rate);
    }

    fn content_protections(&self) -> &[ContentDescription] {
        self.get_content_protections()
    }

    fn add_content_protection(&mut self, desc: ContentDescription) {
        Self::add_content_protection(self, desc);
    }

    fn accessibilities(&self) -> &[ContentDescription] {
        self.get_accessibilities()
    }

    fn add_accessibility(&mut self, desc: ContentDescription) {
        Self::add_accessibility(self, desc);
    }

    fn ratings(&self) -> &[ContentDescription] {
        self.get_ratings()
    }

    fn add_rating(&mut self, desc: ContentDescription) {
        Self::add_rating(self, desc);
    }

    fn viewpoints(&self) -> &[ContentDescription] {
        self.get_viewpoints()
    }

    fn add_viewpoint(&mut self, desc: ContentDescription) {
        Self::add_viewpoint(self, desc);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_upstream_constructor() {
        let elem = DASHCommonAttributesElements::new();
        assert_eq!(elem.get_par_x(), 1);
        assert_eq!(elem.get_par_y(), 1);
        assert_eq!(elem.get_frame_rate(), -1);
        assert_eq!(elem.pixel_aspect_ratio(), VlcRational::new(1, 1));
        assert!(elem.get_number_of_channels().is_empty());
        assert!(elem.get_sampling_rates().is_empty());
        assert!(elem.get_content_protections().is_empty());
        assert!(elem.get_accessibilities().is_empty());
        assert!(elem.get_ratings().is_empty());
        assert!(elem.get_viewpoints().is_empty());
    }

    #[test]
    fn par_and_frame_rate_ignore_non_positive_values() {
        let mut elem = DashCommonAttributesElements::default();
        elem.set_par_x(16);
        elem.set_par_y(9);
        elem.set_frame_rate(60);

        elem.set_par_x(0);
        elem.set_par_x(-4);
        elem.set_par_y(0);
        elem.set_par_y(-2);
        elem.set_frame_rate(0);
        elem.set_frame_rate(-30);

        assert_eq!(elem.get_par_x(), 16);
        assert_eq!(elem.get_par_y(), 9);
        assert_eq!(elem.get_frame_rate(), 60);
        assert_eq!(elem.pixel_aspect_ratio(), VlcRational::new(16, 9));
    }

    #[test]
    fn channels_and_sample_rates_filter_invalid_entries() {
        let mut elem = DashCommonAttributesElements::new();
        elem.add_channel("");
        elem.add_channel("2");
        elem.add_channel("5.1");
        assert_eq!(elem.get_number_of_channels(), &["2", "5.1"]);

        elem.add_sample_rate(0);
        elem.add_sample_rate(-48000);
        elem.add_sample_rate(44100);
        elem.add_sample_rate(48000);
        assert_eq!(elem.get_sampling_rates(), &[44100, 48000]);
    }

    #[test]
    fn descriptors_and_trait_dispatch_roundtrip() {
        let mut elem = DashCommonAttributesElements::new();
        let attrs: &mut dyn DashCommonAttributes = &mut elem;

        let mut cp = ContentDescription::default();
        cp.set_scheme_id_uri("urn:mpeg:dash:mp4protection:2011");
        cp.set_scheme_information("cenc");
        attrs.add_content_protection(cp.clone());

        let acc = ContentDescription::new("urn:tva:metadata:cs:AudioPurposeCS:2007", "1");
        attrs.add_accessibility(acc.clone());

        let rating = ContentDescription::new("urn:mpeg:dash:rating:2011", "TV-PG");
        attrs.add_rating(rating.clone());

        let vp = ContentDescription::new("urn:mpeg:dash:viewpoint:2011", "main");
        attrs.add_viewpoint(vp.clone());

        assert_eq!(attrs.content_protections(), &[cp]);
        assert_eq!(attrs.accessibilities(), &[acc]);
        assert_eq!(attrs.ratings(), &[rating]);
        assert_eq!(attrs.viewpoints(), &[vp]);
    }
}
