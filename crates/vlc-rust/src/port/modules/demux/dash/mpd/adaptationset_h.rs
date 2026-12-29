//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/mpd/AdaptationSet.h`.
//!
//! Upstream provenance:
//! - File: `modules/demux/dash/mpd/AdaptationSet.h` (with method semantics from
//!   `modules/demux/dash/mpd/AdaptationSet.cpp`)
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: LGPL-2.1-or-later (GNU Lesser General Public License v2.1 or later)

#[allow(unused_imports)]
use crate::prelude::*;

/// Adaptive stream container/payload format (`adaptive::StreamFormat`).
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
    /// Parses a MIME type string (such as `"video/mp4"` or `"application/ttml+xml"`)
    /// into a `StreamFormat`, matching `adaptive::StreamFormat(const std::string &)`.
    pub fn from_mime(mime: &str) -> Self {
        let lower = mime.to_ascii_lowercase();
        if let Some((_, tail)) = lower.split_once('/') {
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
        } else {
            Self::Unknown
        }
    }

    /// Returns the human-readable format label matching `StreamFormat::str()`.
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

    /// Maps unambiguous audio/subtitle formats to VLC's `EsCategory`.
    pub const fn es_category(self) -> EsCategory {
        match self {
            Self::WebVtt | Self::Ttml => EsCategory::Spu,
            Self::PackedAac | Self::PackedMp3 | Self::PackedAc3 => EsCategory::Audio,
            Self::Mpeg2Ts | Self::Mp4 | Self::WebM | Self::Ogg | Self::Unsupported | Self::Unknown => {
                EsCategory::Unknown
            }
        }
    }
}

/// Virtual stream format query contract (`virtual StreamFormat getStreamFormat() const`).
pub trait StreamFormatProvider {
    fn get_stream_format(&self) -> StreamFormat;
}

/// Descriptor element used by DASH `ContentProtection`, `Accessibility`, `Rating`, and `Viewpoint`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ContentDescription {
    pub scheme_id_uri: String,
    pub value: String,
    pub id: String,
}

impl ContentDescription {
    pub fn new(
        scheme_id_uri: impl Into<String>,
        value: impl Into<String>,
        id: impl Into<String>,
    ) -> Self {
        Self {
            scheme_id_uri: scheme_id_uri.into(),
            value: value.into(),
            id: id.into(),
        }
    }
}

/// Common DASH attributes and child descriptor collections (`dash::mpd::DASHCommonAttributesElements`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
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

impl DashCommonAttributesElements {
    pub fn new() -> Self {
        Self::default()
    }

    pub const fn par_x(&self) -> i32 {
        self.par_x
    }

    pub fn set_par_x(&mut self, par_x: i32) {
        self.par_x = par_x;
    }

    pub const fn par_y(&self) -> i32 {
        self.par_y
    }

    pub fn set_par_y(&mut self, par_y: i32) {
        self.par_y = par_y;
    }

    pub const fn frame_rate(&self) -> i32 {
        self.frame_rate
    }

    pub fn set_frame_rate(&mut self, frame_rate: i32) {
        self.frame_rate = frame_rate;
    }

    pub fn number_of_channels(&self) -> &[String] {
        &self.channels
    }

    pub fn add_channel(&mut self, channel: impl Into<String>) {
        self.channels.push(channel.into());
    }

    pub fn sampling_rates(&self) -> &[i32] {
        &self.sample_rates
    }

    pub fn add_sample_rate(&mut self, sample_rate: i32) {
        self.sample_rates.push(sample_rate);
    }

    pub fn content_protections(&self) -> &[ContentDescription] {
        &self.content_protections
    }

    pub fn add_content_protection(&mut self, desc: ContentDescription) {
        self.content_protections.push(desc);
    }

    pub fn accessibilities(&self) -> &[ContentDescription] {
        &self.accessibilities
    }

    pub fn add_accessibility(&mut self, desc: ContentDescription) {
        self.accessibilities.push(desc);
    }

    pub fn ratings(&self) -> &[ContentDescription] {
        &self.ratings
    }

    pub fn add_rating(&mut self, desc: ContentDescription) {
        self.ratings.push(desc);
    }

    pub fn viewpoints(&self) -> &[ContentDescription] {
        &self.viewpoints
    }

    pub fn add_viewpoint(&mut self, desc: ContentDescription) {
        self.viewpoints.push(desc);
    }
}

/// Base adaptation set state (`adaptive::playlist::BaseAdaptationSet`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct BaseAdaptationSet {
    pub description: String,
    mime_type: String,
    width: i32,
    height: i32,
    lang: String,
    role: String,
    segment_aligned: Option<bool>,
    bitswitch_able: Option<bool>,
    fallback_stream_format: StreamFormat,
    representation_ids: Vec<String>,
}

impl BaseAdaptationSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mime_type(&self) -> &str {
        &self.mime_type
    }

    pub fn set_mime_type(&mut self, mime_type: impl Into<String>) {
        self.mime_type = mime_type.into();
    }

    pub const fn width(&self) -> i32 {
        self.width
    }

    pub fn set_width(&mut self, width: i32) {
        self.width = width;
    }

    pub const fn height(&self) -> i32 {
        self.height
    }

    pub fn set_height(&mut self, height: i32) {
        self.height = height;
    }

    pub fn lang(&self) -> &str {
        &self.lang
    }

    pub fn set_lang(&mut self, lang: impl Into<String>) {
        self.lang = lang.into();
    }

    pub fn role(&self) -> &str {
        &self.role
    }

    pub fn set_role(&mut self, role: impl Into<String>) {
        self.role = role.into();
    }

    pub const fn is_segment_aligned(&self) -> bool {
        matches!(self.segment_aligned, Some(true))
    }

    pub fn set_segment_aligned(&mut self, aligned: bool) {
        self.segment_aligned = Some(aligned);
    }

    pub const fn is_bit_switchable(&self) -> bool {
        matches!(self.bitswitch_able, Some(true))
    }

    pub fn set_bitswitch_able(&mut self, switchable: bool) {
        self.bitswitch_able = Some(switchable);
    }

    pub fn set_fallback_stream_format(&mut self, format: StreamFormat) {
        self.fallback_stream_format = format;
    }

    pub fn representation_ids(&self) -> &[String] {
        &self.representation_ids
    }

    pub fn add_representation_id(&mut self, id: impl Into<String>) {
        self.representation_ids.push(id.into());
    }

    /// Returns the base stream format when no explicit MIME type overrides it.
    pub fn get_stream_format(&self) -> StreamFormat {
        if !self.mime_type.is_empty() {
            StreamFormat::from_mime(&self.mime_type)
        } else {
            self.fallback_stream_format
        }
    }
}

impl StreamFormatProvider for BaseAdaptationSet {
    fn get_stream_format(&self) -> StreamFormat {
        Self::get_stream_format(self)
    }
}

/// MPEG-DASH MPD `AdaptationSet` element (`dash::mpd::AdaptationSet`).
///
/// Mirrors inheritance from `adaptive::playlist::BaseAdaptationSet` and
/// `dash::mpd::DASHCommonAttributesElements`, adding the DASH-specific
/// `subsegmentAlignmentFlag`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AdaptationSet {
    pub base: BaseAdaptationSet,
    pub common: DashCommonAttributesElements,
    pub period_id: Option<String>,
    subsegment_alignment_flag: bool,
}

impl AdaptationSet {
    /// Constructs a new `AdaptationSet` bound to an optional parent `Period` identifier,
    /// initializing `subsegmentAlignmentFlag` to `false`.
    pub fn new(period_id: Option<String>) -> Self {
        Self {
            base: BaseAdaptationSet::new(),
            common: DashCommonAttributesElements::new(),
            period_id,
            subsegment_alignment_flag: false,
        }
    }

    /// Resolves the `StreamFormat` for this adaptation set: uses the MIME type when
    /// non-empty, otherwise delegates to `BaseAdaptationSet::get_stream_format()`.
    pub fn get_stream_format(&self) -> StreamFormat {
        let mime = self.base.mime_type();
        if !mime.is_empty() {
            StreamFormat::from_mime(mime)
        } else {
            self.base.get_stream_format()
        }
    }

    /// Returns the value of `subsegmentAlignmentFlag` (`getSubsegmentAlignmentFlag`).
    pub const fn get_subsegment_alignment_flag(&self) -> bool {
        self.subsegment_alignment_flag
    }

    /// Updates `subsegmentAlignmentFlag` (`setSubsegmentAlignmentFlag`).
    pub fn set_subsegment_alignment_flag(&mut self, alignment: bool) {
        self.subsegment_alignment_flag = alignment;
    }

    /// Returns an immutable reference to the inherited `BaseAdaptationSet` state.
    pub const fn base(&self) -> &BaseAdaptationSet {
        &self.base
    }

    /// Returns a mutable reference to the inherited `BaseAdaptationSet` state.
    pub fn base_mut(&mut self) -> &mut BaseAdaptationSet {
        &mut self.base
    }

    /// Returns an immutable reference to the inherited `DashCommonAttributesElements` state.
    pub const fn common(&self) -> &DashCommonAttributesElements {
        &self.common
    }

    /// Returns a mutable reference to the inherited `DashCommonAttributesElements` state.
    pub fn common_mut(&mut self) -> &mut DashCommonAttributesElements {
        &mut self.common
    }
}

impl StreamFormatProvider for AdaptationSet {
    fn get_stream_format(&self) -> StreamFormat {
        Self::get_stream_format(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subsegment_alignment_flag_defaults_false_and_toggles() {
        let mut set = AdaptationSet::new(Some("period-0".to_string()));
        assert_eq!(set.period_id.as_deref(), Some("period-0"));
        assert!(!set.get_subsegment_alignment_flag());

        set.set_subsegment_alignment_flag(true);
        assert!(set.get_subsegment_alignment_flag());

        set.set_subsegment_alignment_flag(false);
        assert!(!set.get_subsegment_alignment_flag());
    }

    #[test]
    fn stream_format_prefers_non_empty_mime_type_then_falls_back_to_base() {
        let mut set = AdaptationSet::new(None);
        assert_eq!(set.get_stream_format(), StreamFormat::Unsupported);

        set.base_mut().set_fallback_stream_format(StreamFormat::Mpeg2Ts);
        assert_eq!(set.get_stream_format(), StreamFormat::Mpeg2Ts);

        set.base_mut().set_mime_type("VIDEO/MP4");
        assert_eq!(set.get_stream_format(), StreamFormat::Mp4);
        assert_eq!(set.get_stream_format().as_str(), "MP4");

        set.base_mut().set_mime_type("application/ttml+xml");
        assert_eq!(set.get_stream_format(), StreamFormat::Ttml);
        assert_eq!(set.get_stream_format().es_category(), EsCategory::Spu);

        set.base_mut().set_mime_type("");
        assert_eq!(set.get_stream_format(), StreamFormat::Mpeg2Ts);
    }

    #[test]
    fn common_attributes_and_base_fields_round_trip() {
        let mut set = AdaptationSet::new(Some("p1".to_string()));
        set.common_mut().set_par_x(16);
        set.common_mut().set_par_y(9);
        set.common_mut().set_frame_rate(60);
        set.common_mut().add_channel("2");
        set.common_mut().add_sample_rate(48_000);
        set.common_mut()
            .add_accessibility(ContentDescription::new("urn:mpeg:dash:role:2011", "main", "1"));
        set.base_mut().set_lang("en");
        set.base_mut().set_segment_aligned(true);
        set.base_mut().set_bitswitch_able(true);

        assert_eq!(set.common().par_x(), 16);
        assert_eq!(set.common().par_y(), 9);
        assert_eq!(set.common().frame_rate(), 60);
        assert_eq!(set.common().number_of_channels(), &["2".to_string()]);
        assert_eq!(set.common().sampling_rates(), &[48_000]);
        assert_eq!(set.common().accessibilities().len(), 1);
        assert_eq!(set.base().lang(), "en");
        assert!(set.base().is_segment_aligned());
        assert!(set.base().is_bit_switchable());
    }
}
