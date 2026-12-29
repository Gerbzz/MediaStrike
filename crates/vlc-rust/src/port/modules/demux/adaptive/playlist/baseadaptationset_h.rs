//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/BaseAdaptationSet.h`
//! (with method semantics matching `modules/demux/adaptive/playlist/BaseAdaptationSet.cpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/demux/adaptive/playlist/BaseAdaptationSet.h` (`AdaptationSet.h`)
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module is 100% self-contained safe Rust using only `std` and `crate::prelude::*`.

use std::cmp::Ordering;
use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// Unique adaptive playlist identifier mirroring `adaptive::ID`.
#[derive(Debug, Clone, Default)]
pub struct Id {
    value: String,
}

impl Id {
    /// Creates an identifier from a string value.
    pub fn new(value: impl Into<String>) -> Self {
        Self {
            value: value.into(),
        }
    }

    /// Creates a synthetic default identifier from a numeric index (`default_id#<n>`).
    pub fn from_u64(id: u64) -> Self {
        Self {
            value: format!("default_id#{id}"),
        }
    }

    /// Returns the underlying string representation.
    pub fn as_str(&self) -> &str {
        &self.value
    }

    /// Returns `true` when the identifier is non-empty.
    pub fn is_valid(&self) -> bool {
        !self.value.is_empty()
    }
}

impl PartialEq for Id {
    /// Matches `adaptive::ID::operator==`: empty IDs never compare equal.
    fn eq(&self, other: &Self) -> bool {
        !self.value.is_empty() && self.value == other.value
    }
}

impl PartialOrd for Id {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.value.cmp(&other.value))
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.value)
    }
}

impl From<&str> for Id {
    fn from(s: &str) -> Self {
        Self::new(s)
    }
}

impl From<String> for Id {
    fn from(s: String) -> Self {
        Self::new(s)
    }
}

impl From<u64> for Id {
    fn from(n: u64) -> Self {
        Self::from_u64(n)
    }
}

/// DASH / adaptive adaptation-set role kind mirroring `adaptive::playlist::Role::Value`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum RoleValue {
    #[default]
    Main,
    Alternate,
    Supplementary,
    Commentary,
    Dub,
    Caption,
    Subtitle,
}

/// Adaptation-set role descriptor mirroring `adaptive::playlist::Role`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Role {
    value: RoleValue,
}

impl Role {
    /// Creates a new `Role` with the specified `RoleValue`.
    pub const fn new(value: RoleValue) -> Self {
        Self { value }
    }

    /// Returns the underlying `RoleValue`.
    pub const fn value(&self) -> RoleValue {
        self.value
    }

    /// Returns `true` if this role represents the default (`Main`) role.
    pub const fn is_default(&self) -> bool {
        matches!(self.value, RoleValue::Main)
    }

    /// Returns `true` if tracks with this role may be auto-selected.
    pub const fn auto_selectable(&self) -> bool {
        matches!(
            self.value,
            RoleValue::Main | RoleValue::Alternate | RoleValue::Subtitle | RoleValue::Caption
        )
    }
}

impl Ord for Role {
    /// Matches `adaptive::playlist::Role::operator<` (`value > other.value`).
    fn cmp(&self, other: &Self) -> Ordering {
        other.value.cmp(&self.value)
    }
}

impl PartialOrd for Role {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Media container / elementary stream format kind mirroring `adaptive::StreamFormat::Type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StreamFormatType {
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

/// Adaptive stream format descriptor mirroring `adaptive::StreamFormat`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct StreamFormat {
    kind: StreamFormatType,
}

impl StreamFormat {
    /// Maximum number of leading bytes inspected during format probing.
    pub const PEEK_SIZE: usize = 4096;

    /// Creates a `StreamFormat` from an explicit `StreamFormatType`.
    pub const fn new(kind: StreamFormatType) -> Self {
        Self { kind }
    }

    /// Infers a `StreamFormat` from a MIME type string (e.g. `"video/mp4"`).
    pub fn from_mime(mimetype: &str) -> Self {
        let lower = mimetype.to_ascii_lowercase();
        let kind = match lower.split_once('/') {
            Some((_, "mp4")) => StreamFormatType::Mp4,
            Some((_, "aac")) => StreamFormatType::PackedAac,
            Some((_, "mpeg" | "mp3")) => StreamFormatType::PackedMp3,
            Some((_, "ac3")) => StreamFormatType::PackedAc3,
            Some((_, "mp2t")) => StreamFormatType::Mpeg2Ts,
            Some((_, "vtt")) => StreamFormatType::WebVtt,
            Some((_, "ttml+xml")) => StreamFormatType::Ttml,
            Some((_, "webm")) => StreamFormatType::WebM,
            _ => StreamFormatType::Unknown,
        };
        Self { kind }
    }

    /// Returns the underlying `StreamFormatType`.
    pub const fn kind(self) -> StreamFormatType {
        self.kind
    }

    /// Returns the human-readable format name matching `StreamFormat::str()`.
    pub const fn as_str(self) -> &'static str {
        match self.kind {
            StreamFormatType::Mpeg2Ts => "TS",
            StreamFormatType::Mp4 => "MP4",
            StreamFormatType::WebVtt => "WebVTT",
            StreamFormatType::Ttml => "Timed Text",
            StreamFormatType::PackedAac => "Packed AAC",
            StreamFormatType::PackedMp3 => "Packed MP3",
            StreamFormatType::PackedAc3 => "Packed AC-3",
            StreamFormatType::WebM => "WebM",
            StreamFormatType::Ogg => "Ogg",
            StreamFormatType::Unsupported => "Unsupported",
            StreamFormatType::Unknown => "Unknown",
        }
    }
}

impl fmt::Display for StreamFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<StreamFormatType> for StreamFormat {
    fn from(kind: StreamFormatType) -> Self {
        Self::new(kind)
    }
}

/// Common DASH attributes shared across Period, AdaptationSet, and Representation
/// mirroring `adaptive::playlist::CommonAttributesElements`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommonAttributesElements {
    mime_type: String,
    width: i32,
    height: i32,
    aspect_ratio: VlcRational,
    frame_rate: VlcRational,
    sample_rate: VlcRational,
}

impl Default for CommonAttributesElements {
    fn default() -> Self {
        Self {
            mime_type: String::new(),
            width: -1,
            height: -1,
            aspect_ratio: VlcRational::default(),
            frame_rate: VlcRational::default(),
            sample_rate: VlcRational::default(),
        }
    }
}

impl CommonAttributesElements {
    /// Creates default common attributes.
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

    pub const fn aspect_ratio(&self) -> VlcRational {
        self.aspect_ratio
    }

    pub fn set_aspect_ratio(&mut self, aspect_ratio: VlcRational) {
        self.aspect_ratio = aspect_ratio;
    }

    pub const fn frame_rate(&self) -> VlcRational {
        self.frame_rate
    }

    pub fn set_frame_rate(&mut self, frame_rate: VlcRational) {
        self.frame_rate = frame_rate;
    }

    pub const fn sample_rate(&self) -> VlcRational {
        self.sample_rate
    }

    pub fn set_sample_rate(&mut self, sample_rate: VlcRational) {
        self.sample_rate = sample_rate;
    }
}

/// Segment inheritance and identification context mirroring `adaptive::playlist::SegmentInformation`.
#[derive(Debug, Clone, PartialEq)]
pub struct SegmentInformation {
    id: Id,
    base_url: Option<String>,
    period_start: VlcTick,
    period_duration: VlcTick,
}

impl Default for SegmentInformation {
    fn default() -> Self {
        Self {
            id: Id::default(),
            base_url: None,
            period_start: VLC_TICK_INVALID,
            period_duration: VLC_TICK_INVALID,
        }
    }
}

impl SegmentInformation {
    /// Creates default segment information.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn id(&self) -> &Id {
        &self.id
    }

    pub fn set_id(&mut self, id: Id) {
        self.id = id;
    }

    pub fn base_url(&self) -> Option<&str> {
        self.base_url.as_deref()
    }

    pub fn set_base_url(&mut self, url: Option<String>) {
        self.base_url = url;
    }

    pub const fn period_start(&self) -> VlcTick {
        self.period_start
    }

    pub fn set_period_start(&mut self, start: VlcTick) {
        self.period_start = start;
    }

    pub const fn period_duration(&self) -> VlcTick {
        self.period_duration
    }

    pub fn set_period_duration(&mut self, duration: VlcTick) {
        self.period_duration = duration;
    }
}

/// Lightweight parent period descriptor mirroring `adaptive::playlist::BasePeriod`.
#[derive(Debug, Clone, PartialEq)]
pub struct BasePeriod {
    segment_info: SegmentInformation,
}

impl Default for BasePeriod {
    fn default() -> Self {
        Self {
            segment_info: SegmentInformation::default(),
        }
    }
}

impl BasePeriod {
    /// Creates a period with the given identifier, start time, and duration.
    pub fn new(id: Id, start: VlcTick, duration: VlcTick) -> Self {
        let mut segment_info = SegmentInformation::new();
        segment_info.set_id(id);
        segment_info.set_period_start(start);
        segment_info.set_period_duration(duration);
        Self { segment_info }
    }

    pub fn id(&self) -> &Id {
        self.segment_info.id()
    }

    pub fn segment_info(&self) -> &SegmentInformation {
        &self.segment_info
    }
}

/// Adaptive media representation mirroring `adaptive::playlist::BaseRepresentation`.
#[derive(Debug, Clone, PartialEq)]
pub struct BaseRepresentation {
    common_attributes: CommonAttributesElements,
    segment_info: SegmentInformation,
    bandwidth: u64,
    stream_format: StreamFormat,
    codecs: Vec<String>,
}

impl Default for BaseRepresentation {
    fn default() -> Self {
        Self {
            common_attributes: CommonAttributesElements::default(),
            segment_info: SegmentInformation::default(),
            bandwidth: 0,
            stream_format: StreamFormat::default(),
            codecs: Vec::new(),
        }
    }
}

impl BaseRepresentation {
    /// Creates a new representation with default attributes and zero bandwidth.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new representation with an explicit `Id`, `bandwidth`, and `StreamFormat`.
    pub fn with_params(id: Id, bandwidth: u64, stream_format: StreamFormat) -> Self {
        let mut rep = Self::new();
        rep.set_id(id);
        rep.set_bandwidth(bandwidth);
        rep.set_stream_format(stream_format);
        rep
    }

    pub fn id(&self) -> &Id {
        self.segment_info.id()
    }

    pub fn set_id(&mut self, id: Id) {
        self.segment_info.set_id(id);
    }

    pub const fn bandwidth(&self) -> u64 {
        self.bandwidth
    }

    pub fn set_bandwidth(&mut self, bandwidth: u64) {
        self.bandwidth = bandwidth;
    }

    pub const fn stream_format(&self) -> StreamFormat {
        self.stream_format
    }

    pub fn set_stream_format(&mut self, format: StreamFormat) {
        self.stream_format = format;
    }

    pub fn codecs(&self) -> &[String] {
        &self.codecs
    }

    /// Tokenizes a comma-separated codec string and appends each codec entry.
    pub fn add_codecs(&mut self, codecs_csv: &str) {
        for part in codecs_csv.split(',') {
            let trimmed = part.trim();
            if !trimmed.is_empty() {
                self.codecs.push(trimmed.to_string());
            }
        }
    }

    pub fn common_attributes(&self) -> &CommonAttributesElements {
        &self.common_attributes
    }

    pub fn common_attributes_mut(&mut self) -> &mut CommonAttributesElements {
        &mut self.common_attributes
    }

    pub fn segment_info(&self) -> &SegmentInformation {
        &self.segment_info
    }

    pub fn segment_info_mut(&mut self) -> &mut SegmentInformation {
        &mut self.segment_info
    }

    /// Bandwidth comparator matching `BaseRepresentation::bwCompare`.
    pub fn bw_compare(a: &Self, b: &Self) -> bool {
        a.bandwidth < b.bandwidth
    }

    /// Formats a single-line debug description indented by `indent` spaces.
    pub fn debug_line(&self, indent: usize) -> String {
        let prefix = " ".repeat(indent);
        if self.codecs.is_empty() {
            format!(
                "{prefix}Representation {} ({} bps)",
                self.id(),
                self.bandwidth
            )
        } else {
            format!(
                "{prefix}Representation {} ({} bps) [{}]",
                self.id(),
                self.bandwidth,
                self.codecs.join(",")
            )
        }
    }
}

/// Group of interchangeable encoded versions of one media content component,
/// mirroring `adaptive::playlist::BaseAdaptationSet` (`modules/demux/adaptive/playlist/BaseAdaptationSet.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct BaseAdaptationSet {
    /// Human-readable description (`std::string description` in upstream header).
    pub description: String,
    common_attributes: CommonAttributesElements,
    segment_info: SegmentInformation,
    period_id: Option<Id>,
    role: Role,
    representations: Vec<BaseRepresentation>,
    lang: String,
    segment_aligned: Option<bool>,
    bitswitch_able: Option<bool>,
}

impl Default for BaseAdaptationSet {
    fn default() -> Self {
        Self::new(None)
    }
}

impl BaseAdaptationSet {
    /// Constructs a new `BaseAdaptationSet`, optionally inheriting period timing from `period`.
    pub fn new(period: Option<&BasePeriod>) -> Self {
        let mut segment_info = SegmentInformation::new();
        let period_id = period.map(|p| {
            segment_info.set_period_start(p.segment_info().period_start());
            segment_info.set_period_duration(p.segment_info().period_duration());
            p.id().clone()
        });
        Self {
            description: String::new(),
            common_attributes: CommonAttributesElements::default(),
            segment_info,
            period_id,
            role: Role::default(),
            representations: Vec::new(),
            lang: String::new(),
            segment_aligned: None,
            bitswitch_able: None,
        }
    }

    /// Returns the parent `BasePeriod` identifier, if constructed with one.
    pub fn period_id(&self) -> Option<&Id> {
        self.period_id.as_ref()
    }

    /// Returns shared common attributes (`CommonAttributesElements`).
    pub fn common_attributes(&self) -> &CommonAttributesElements {
        &self.common_attributes
    }

    /// Returns mutable shared common attributes (`CommonAttributesElements`).
    pub fn common_attributes_mut(&mut self) -> &mut CommonAttributesElements {
        &mut self.common_attributes
    }

    /// Returns segment inheritance/identification metadata (`SegmentInformation`).
    pub fn segment_info(&self) -> &SegmentInformation {
        &self.segment_info
    }

    /// Returns mutable segment inheritance/identification metadata (`SegmentInformation`).
    pub fn segment_info_mut(&mut self) -> &mut SegmentInformation {
        &mut self.segment_info
    }

    /// Returns this adaptation set's `Id`.
    pub fn id(&self) -> &Id {
        self.segment_info.id()
    }

    /// Sets this adaptation set's `Id`.
    pub fn set_id(&mut self, id: Id) {
        self.segment_info.set_id(id);
    }

    /// Returns the stream format from the first representation, or `StreamFormatType::Unsupported`
    /// if no representations are present (`BaseAdaptationSet::getStreamFormat`).
    pub fn stream_format(&self) -> StreamFormat {
        self.representations
            .first()
            .map(|rep| rep.stream_format())
            .unwrap_or_default()
    }

    /// Returns the ordered slice of representations (`BaseAdaptationSet::getRepresentations`).
    pub fn representations(&self) -> &[BaseRepresentation] {
        &self.representations
    }

    /// Finds a representation matching `id` (`BaseAdaptationSet::getRepresentationByID`).
    pub fn representation_by_id(&self, id: &Id) -> Option<&BaseRepresentation> {
        self.representations.iter().find(|rep| rep.id() == id)
    }

    /// Finds a mutable representation matching `id`.
    pub fn representation_by_id_mut(&mut self, id: &Id) -> Option<&mut BaseRepresentation> {
        self.representations.iter_mut().find(|rep| rep.id() == id)
    }

    /// Sets whether segments are aligned across representations (`setSegmentAligned`).
    pub fn set_segment_aligned(&mut self, aligned: bool) {
        self.segment_aligned = Some(aligned);
    }

    /// Returns whether segments are aligned across representations (`isSegmentAligned`).
    /// Defaults to `true` when unspecified, matching upstream `segmentAligned.value_or(true)`.
    pub fn is_segment_aligned(&self) -> bool {
        self.segment_aligned.unwrap_or(true)
    }

    /// Sets the `bitswitchAble` flag (`setBitswitchAble`).
    pub fn set_bitswitch_able(&mut self, switchable: bool) {
        self.bitswitch_able = Some(switchable);
    }

    /// Returns whether bitstream switching is supported (`isBitSwitchable`).
    ///
    /// Matches upstream `BaseAdaptationSet::isBitSwitchable()`:
    /// `bitswitchAble.has_value() && isSegmentAligned()`.
    pub fn is_bit_switchable(&self) -> bool {
        self.bitswitch_able.is_some() && self.is_segment_aligned()
    }

    /// Sets the adaptation set `Role` (`setRole`).
    pub fn set_role(&mut self, role: Role) {
        self.role = role;
    }

    /// Returns the adaptation set `Role` (`getRole`).
    pub const fn role(&self) -> &Role {
        &self.role
    }

    /// Inserts a representation sorted by ascending bandwidth, preserving insertion
    /// order for equal bandwidths (`std::upper_bound(..., BaseRepresentation::bwCompare)`).
    pub fn add_representation(&mut self, rep: BaseRepresentation) {
        let pos = self
            .representations
            .partition_point(|existing| existing.bandwidth() <= rep.bandwidth());
        self.representations.insert(pos, rep);
    }

    /// Returns the normalized ISO language tag (`getLang`).
    pub fn lang(&self) -> &str {
        &self.lang
    }

    /// Sets the language tag (`setLang`), stripping any subtag starting at `'-'`
    /// or accepting bare codes shorter than 4 bytes (matching upstream `setLang`).
    pub fn set_lang(&mut self, lang: &str) {
        if let Some(pos) = lang.find('-') {
            if pos > 0 {
                self.lang = lang[..pos].to_string();
            }
        } else if lang.len() < 4 {
            self.lang = lang.to_string();
        }
    }

    /// Produces formatted debug lines for this adaptation set and its representations,
    /// mirroring `BaseAdaptationSet::debug`.
    pub fn debug_lines(&self, indent: usize) -> Vec<String> {
        let mut lines = Vec::with_capacity(1 + self.representations.len());
        lines.push(format!(
            "{}BaseAdaptationSet {}",
            " ".repeat(indent),
            self.id()
        ));
        for rep in &self.representations {
            lines.push(rep.debug_line(indent + 1));
        }
        lines
    }

    /// Joins `debug_lines(indent)` with newlines.
    pub fn debug_string(&self, indent: usize) -> String {
        self.debug_lines(indent).join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_representation_sorts_ascending_and_finds_by_id() {
        let period = BasePeriod::new(Id::new("p0"), VLC_TICK_0, vlc_tick_from_sec(30));
        let mut set = BaseAdaptationSet::new(Some(&period));
        set.set_id(Id::new("as-video"));

        assert_eq!(set.stream_format(), StreamFormat::new(StreamFormatType::Unsupported));
        assert_eq!(set.period_id(), Some(&Id::new("p0")));
        assert_eq!(set.segment_info().period_duration(), vlc_tick_from_sec(30));

        set.add_representation(BaseRepresentation::with_params(
            Id::new("hd"),
            3_000_000,
            StreamFormat::from_mime("video/mp4"),
        ));
        set.add_representation(BaseRepresentation::with_params(
            Id::new("sd"),
            800_000,
            StreamFormat::from_mime("video/mp4"),
        ));
        set.add_representation(BaseRepresentation::with_params(
            Id::new("sd-alt"),
            800_000,
            StreamFormat::from_mime("video/webm"),
        ));

        let ids: Vec<&str> = set.representations().iter().map(|r| r.id().as_str()).collect();
        assert_eq!(ids, vec!["sd", "sd-alt", "hd"]);
        assert_eq!(set.stream_format().kind(), StreamFormatType::Mp4);

        let found = set.representation_by_id(&Id::new("hd")).expect("hd representation");
        assert_eq!(found.bandwidth(), 3_000_000);
        assert!(set.representation_by_id(&Id::default()).is_none());
        assert!(set.representation_by_id(&Id::new("missing")).is_none());
    }

    #[test]
    fn alignment_and_bitswitch_flags_match_upstream_rules() {
        let mut set = BaseAdaptationSet::new(None);
        assert!(set.is_segment_aligned());
        assert!(!set.is_bit_switchable());

        set.set_bitswitch_able(true);
        assert!(set.is_bit_switchable());

        set.set_segment_aligned(false);
        assert!(!set.is_segment_aligned());
        assert!(!set.is_bit_switchable());

        set.set_segment_aligned(true);
        assert!(set.is_bit_switchable());
    }

    #[test]
    fn lang_normalization_and_role_behavior() {
        let mut set = BaseAdaptationSet::new(None);
        set.set_lang("en-US");
        assert_eq!(set.lang(), "en");

        set.set_lang("fra");
        assert_eq!(set.lang(), "fra");

        // Upstream ignores bare codes >= 4 bytes and leading '-'
        set.set_lang("toolong");
        assert_eq!(set.lang(), "fra");
        set.set_lang("-bad");
        assert_eq!(set.lang(), "fra");

        assert!(set.role().is_default());
        assert!(set.role().auto_selectable());

        set.set_role(Role::new(RoleValue::Commentary));
        assert!(!set.role().is_default());
        assert!(!set.role().auto_selectable());
        assert!(Role::new(RoleValue::Subtitle) < Role::new(RoleValue::Main));
    }

    #[test]
    fn debug_formatting_indents_set_and_representations() {
        let mut set = BaseAdaptationSet::new(None);
        set.set_id(Id::from_u64(1));
        set.description = "Main English".to_string();

        let mut rep = BaseRepresentation::with_params(
            Id::new("r1"),
            128_000,
            StreamFormat::from_mime("audio/mp4"),
        );
        rep.add_codecs("mp4a.40.2");
        set.add_representation(rep);

        let lines = set.debug_lines(2);
        assert_eq!(
            lines,
            vec![
                "  BaseAdaptationSet default_id#1",
                "   Representation r1 (128000 bps) [mp4a.40.2]",
            ]
        );
    }
}
