//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/mpd/AdaptationSet.cpp`
//! (and its interface contract from `AdaptationSet.h`).
//!
//! Upstream provenance:
//! - File: `modules/demux/dash/mpd/AdaptationSet.cpp`
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   dual-compatible with GPL-2.0-or-later in MediaStrike.

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Adaptive streaming container/elementary format (`adaptive::StreamFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StreamFormat {
    #[default]
    Unsupported,
    Mpeg2Ts,
    Mp4,
    WebM,
    Ogg,
    WebVtt,
    Ttml,
    PackedAac,
    PackedMp3,
    PackedAc3,
    Unknown,
}

impl StreamFormat {
    /// Parses a MIME type string following upstream `StreamFormat::StreamFormat(const std::string &)`.
    pub fn from_mime(mime_type: &str) -> Self {
        let lower = mime_type.to_ascii_lowercase();
        let Some(pos) = lower.find('/') else {
            return Self::Unknown;
        };
        let tail = &lower[pos + 1..];
        match tail {
            "mp4" => Self::Mp4,
            "aac" => Self::PackedAac,
            "mpeg" | "mp3" => Self::PackedMp3,
            "ac3" => Self::PackedAc3,
            "mp2t" => Self::Mpeg2Ts,
            "vtt" => Self::WebVtt,
            "ttml+xml" => Self::Ttml,
            "webm" => Self::WebM,
            _ => Self::Unknown,
        }
    }

    /// Human-readable label matching upstream `StreamFormat::str()`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Mpeg2Ts => "TS",
            Self::Mp4 => "MP4",
            Self::WebVtt => "WebVTT",
            Self::Ttml => "Timed Text",
            Self::PackedAac => "Packed AAC",
            Self::PackedMp3 => "Packed MP3",
            Self::PackedAc3 => "Packed AC-3",
            Self::WebM => "WebM",
            Self::Ogg => "Ogg",
            Self::Unsupported => "Unsupported",
            Self::Unknown => "Unknown",
        }
    }

    /// Coarse elementary-stream category hint for downstream demuxing.
    pub const fn es_category(self) -> EsCategory {
        match self {
            Self::PackedAac | Self::PackedMp3 | Self::PackedAc3 => EsCategory::Audio,
            Self::WebVtt | Self::Ttml => EsCategory::Spu,
            Self::Mpeg2Ts | Self::Mp4 | Self::WebM | Self::Ogg => EsCategory::Data,
            Self::Unsupported | Self::Unknown => EsCategory::Unknown,
        }
    }
}

impl fmt::Display for StreamFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// DASH descriptor element (`dash::mpd::ContentDescription`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ContentDescription {
    pub scheme_id_uri: String,
    pub value: String,
}

impl ContentDescription {
    pub fn new(scheme_id_uri: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            scheme_id_uri: scheme_id_uri.into(),
            value: value.into(),
        }
    }
}

/// DASH-specific common attributes and elements (`dash::mpd::DASHCommonAttributesElements`).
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

impl Default for DashCommonAttributesElements {
    fn default() -> Self {
        Self::new()
    }
}

impl DashCommonAttributesElements {
    pub fn new() -> Self {
        Self {
            par_x: -1,
            par_y: -1,
            frame_rate: -1,
            channels: Vec::new(),
            sample_rates: Vec::new(),
            content_protections: Vec::new(),
            accessibilities: Vec::new(),
            ratings: Vec::new(),
            viewpoints: Vec::new(),
        }
    }

    pub fn get_par_x(&self) -> i32 {
        self.par_x
    }

    pub fn set_par_x(&mut self, par_x: i32) {
        self.par_x = par_x;
    }

    pub fn get_par_y(&self) -> i32 {
        self.par_y
    }

    pub fn set_par_y(&mut self, par_y: i32) {
        self.par_y = par_y;
    }

    /// Returns pixel aspect ratio as a `VlcRational` when both `par_x` and `par_y` are positive.
    pub fn pixel_aspect_ratio(&self) -> Option<VlcRational> {
        if self.par_x > 0 && self.par_y > 0 {
            Some(VlcRational::new(self.par_x as u32, self.par_y as u32))
        } else {
            None
        }
    }

    pub fn get_frame_rate(&self) -> i32 {
        self.frame_rate
    }

    pub fn set_frame_rate(&mut self, frame_rate: i32) {
        self.frame_rate = frame_rate;
    }

    pub fn get_number_of_channels(&self) -> &[String] {
        &self.channels
    }

    pub fn add_channel(&mut self, channel: impl Into<String>) {
        self.channels.push(channel.into());
    }

    pub fn get_sampling_rates(&self) -> &[i32] {
        &self.sample_rates
    }

    pub fn add_sample_rate(&mut self, sample_rate: i32) {
        self.sample_rates.push(sample_rate);
    }

    pub fn get_content_protections(&self) -> &[ContentDescription] {
        &self.content_protections
    }

    pub fn add_content_protection(&mut self, desc: ContentDescription) {
        self.content_protections.push(desc);
    }

    pub fn get_accessibilities(&self) -> &[ContentDescription] {
        &self.accessibilities
    }

    pub fn add_accessibility(&mut self, desc: ContentDescription) {
        self.accessibilities.push(desc);
    }

    pub fn get_ratings(&self) -> &[ContentDescription] {
        &self.ratings
    }

    pub fn add_rating(&mut self, desc: ContentDescription) {
        self.ratings.push(desc);
    }

    pub fn get_viewpoints(&self) -> &[ContentDescription] {
        &self.viewpoints
    }

    pub fn add_viewpoint(&mut self, desc: ContentDescription) {
        self.viewpoints.push(desc);
    }
}

/// Lightweight representation entry carried by `BaseAdaptationSet` for fallback stream-format lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepresentationRef {
    pub id: String,
    pub bandwidth: u64,
    pub mime_type: String,
    pub stream_format: Option<StreamFormat>,
}

impl RepresentationRef {
    pub fn new(id: impl Into<String>, bandwidth: u64) -> Self {
        Self {
            id: id.into(),
            bandwidth,
            mime_type: String::new(),
            stream_format: None,
        }
    }

    pub fn get_stream_format(&self) -> StreamFormat {
        if let Some(fmt) = self.stream_format {
            fmt
        } else if !self.mime_type.is_empty() {
            StreamFormat::from_mime(&self.mime_type)
        } else {
            StreamFormat::Unsupported
        }
    }
}

/// Port of `dash::mpd::AdaptationSet` (`modules/demux/dash/mpd/AdaptationSet.cpp`).
///
/// Combines `adaptive::playlist::BaseAdaptationSet` state with
/// `dash::mpd::DASHCommonAttributesElements` and the DASH-specific
/// `subsegmentAlignmentFlag`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdaptationSet {
    period_id: Option<String>,
    mime_type: String,
    parent_mime_type: Option<String>,
    width: i32,
    height: i32,
    lang: String,
    description: String,
    segment_aligned: Option<bool>,
    bitswitch_able: Option<bool>,
    representations: Vec<RepresentationRef>,
    dash_common: DashCommonAttributesElements,
    subsegment_alignment_flag: bool,
}

impl Default for AdaptationSet {
    fn default() -> Self {
        Self::new(None)
    }
}

impl AdaptationSet {
    /// Constructs a new `AdaptationSet` belonging to an optional parent period (`AdaptationSet::AdaptationSet`).
    pub fn new(period_id: Option<String>) -> Self {
        Self {
            period_id,
            mime_type: String::new(),
            parent_mime_type: None,
            width: -1,
            height: -1,
            lang: String::new(),
            description: String::new(),
            segment_aligned: None,
            bitswitch_able: None,
            representations: Vec::new(),
            dash_common: DashCommonAttributesElements::new(),
            subsegment_alignment_flag: false,
        }
    }

    /// Returns the parent period identifier, if bound.
    pub fn period_id(&self) -> Option<&str> {
        self.period_id.as_deref()
    }

    /// Returns the effective MIME type (`CommonAttributesElements::getMimeType`),
    /// falling back to the parent period's MIME type when unset.
    pub fn get_mime_type(&self) -> &str {
        if !self.mime_type.is_empty() {
            &self.mime_type
        } else if let Some(parent) = &self.parent_mime_type {
            parent
        } else {
            &self.mime_type
        }
    }

    /// Sets this adaptation set's MIME type (`CommonAttributesElements::setMimeType`).
    pub fn set_mime_type(&mut self, mime_type: impl Into<String>) {
        self.mime_type = mime_type.into();
    }

    /// Sets an inherited parent MIME type from the enclosing `Period` / `CommonAttributesElements`.
    pub fn set_parent_mime_type(&mut self, parent_mime_type: Option<String>) {
        self.parent_mime_type = parent_mime_type;
    }

    /// Resolves the stream format (`AdaptationSet::getStreamFormat`).
    ///
    /// If `get_mime_type()` is non-empty, parses it directly via `StreamFormat::from_mime`;
    /// otherwise delegates to `BaseAdaptationSet::get_stream_format()` (the first representation's
    /// format, or `StreamFormat::Unsupported` if no representations are present).
    pub fn get_stream_format(&self) -> StreamFormat {
        let mime = self.get_mime_type();
        if !mime.is_empty() {
            StreamFormat::from_mime(mime)
        } else {
            self.base_get_stream_format()
        }
    }

    /// Equivalent to `BaseAdaptationSet::getStreamFormat()`.
    pub fn base_get_stream_format(&self) -> StreamFormat {
        if let Some(first) = self.representations.first() {
            first.get_stream_format()
        } else {
            StreamFormat::Unsupported
        }
    }

    /// Returns the DASH `@subsegmentAlignment` flag (`AdaptationSet::getSubsegmentAlignmentFlag`).
    pub fn get_subsegment_alignment_flag(&self) -> bool {
        self.subsegment_alignment_flag
    }

    /// Sets the DASH `@subsegmentAlignment` flag (`AdaptationSet::setSubsegmentAlignmentFlag`).
    pub fn set_subsegment_alignment_flag(&mut self, alignment: bool) {
        self.subsegment_alignment_flag = alignment;
    }

    /// Sets segment alignment (`BaseAdaptationSet::setSegmentAligned`).
    pub fn set_segment_aligned(&mut self, aligned: bool) {
        self.segment_aligned = Some(aligned);
    }

    /// Returns whether segments are aligned (`BaseAdaptationSet::isSegmentAligned`, defaults to `true`).
    pub fn is_segment_aligned(&self) -> bool {
        self.segment_aligned.unwrap_or(true)
    }

    /// Sets bitstream switching capability (`BaseAdaptationSet::setBitswitchAble`).
    pub fn set_bitswitch_able(&mut self, able: bool) {
        self.bitswitch_able = Some(able);
    }

    /// Returns whether bitstream switching is supported (`BaseAdaptationSet::isBitSwitchable`).
    pub fn is_bit_switchable(&self) -> bool {
        self.bitswitch_able.is_some() && self.is_segment_aligned()
    }

    /// Returns the normalized ISO-639 language code (`BaseAdaptationSet::getLang`).
    pub fn get_lang(&self) -> &str {
        &self.lang
    }

    /// Sets language following `BaseAdaptationSet::setLang` subtag truncation rules.
    pub fn set_lang(&mut self, lang: &str) {
        if let Some(pos) = lang.find('-') {
            if pos > 0 {
                self.lang = lang[..pos].to_string();
                return;
            }
        }
        if lang.len() < 4 {
            self.lang = lang.to_string();
        }
    }

    pub fn get_width(&self) -> i32 {
        self.width
    }

    pub fn set_width(&mut self, width: i32) {
        if width > 0 {
            self.width = width;
        }
    }

    pub fn get_height(&self) -> i32 {
        self.height
    }

    pub fn set_height(&mut self, height: i32) {
        if height > 0 {
            self.height = height;
        }
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn set_description(&mut self, description: impl Into<String>) {
        self.description = description.into();
    }

    /// Inserts a representation sorted by ascending bandwidth (`BaseAdaptationSet::addRepresentation`).
    pub fn add_representation(&mut self, rep: RepresentationRef) {
        let idx = self
            .representations
            .partition_point(|existing| existing.bandwidth <= rep.bandwidth);
        self.representations.insert(idx, rep);
    }

    pub fn get_representations(&self) -> &[RepresentationRef] {
        &self.representations
    }

    pub fn get_representation_by_id(&self, id: &str) -> Option<&RepresentationRef> {
        self.representations.iter().find(|rep| rep.id == id)
    }

    pub fn common_attributes(&self) -> &DashCommonAttributesElements {
        &self.dash_common
    }

    pub fn common_attributes_mut(&mut self) -> &mut DashCommonAttributesElements {
        &mut self.dash_common
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_subsegment_alignment_flag() {
        let mut aset = AdaptationSet::new(Some("p1".to_string()));
        assert_eq!(aset.period_id(), Some("p1"));
        assert!(!aset.get_subsegment_alignment_flag());
        assert_eq!(aset.get_stream_format(), StreamFormat::Unsupported);

        aset.set_subsegment_alignment_flag(true);
        assert!(aset.get_subsegment_alignment_flag());

        aset.set_subsegment_alignment_flag(false);
        assert!(!aset.get_subsegment_alignment_flag());
    }

    #[test]
    fn stream_format_prefers_mime_type_then_falls_back_to_first_representation() {
        let mut aset = AdaptationSet::new(None);
        let mut rep_hi = RepresentationRef::new("1080p", 5_000_000);
        rep_hi.mime_type = "video/mp4".to_string();
        let mut rep_lo = RepresentationRef::new("360p", 800_000);
        rep_lo.mime_type = "video/webm".to_string();

        aset.add_representation(rep_hi);
        aset.add_representation(rep_lo);

        // No adaptation-set MIME type: falls back to lowest-bandwidth (first) representation.
        assert_eq!(aset.get_stream_format(), StreamFormat::WebM);

        // Explicit adaptation-set MIME type overrides representation fallback.
        aset.set_mime_type("VIDEO/MP4");
        assert_eq!(aset.get_stream_format(), StreamFormat::Mp4);

        aset.set_mime_type("application/ttml+xml");
        assert_eq!(aset.get_stream_format(), StreamFormat::Ttml);
        assert_eq!(aset.get_stream_format().es_category(), EsCategory::Spu);
    }

    #[test]
    fn inherited_parent_mime_and_lang_normalization() {
        let mut aset = AdaptationSet::new(None);
        aset.set_parent_mime_type(Some("audio/mp4".to_string()));
        assert_eq!(aset.get_stream_format(), StreamFormat::Mp4);

        aset.set_lang("en-US");
        assert_eq!(aset.get_lang(), "en");

        aset.set_lang("toolong");
        assert_eq!(aset.get_lang(), "en");
    }

    #[test]
    fn dash_common_attributes_and_alignment_rules() {
        let mut aset = AdaptationSet::new(None);
        aset.common_attributes_mut().set_par_x(16);
        aset.common_attributes_mut().set_par_y(9);
        assert_eq!(
            aset.common_attributes().pixel_aspect_ratio(),
            Some(VlcRational::new(16, 9))
        );

        assert!(aset.is_segment_aligned());
        assert!(!aset.is_bit_switchable());

        aset.set_bitswitch_able(true);
        assert!(aset.is_bit_switchable());

        aset.set_segment_aligned(false);
        assert!(!aset.is_bit_switchable());
    }
}
