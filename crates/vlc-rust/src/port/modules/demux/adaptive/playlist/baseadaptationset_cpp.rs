//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/BaseAdaptationSet.cpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/demux/adaptive/playlist/BaseAdaptationSet.cpp` (and `BaseAdaptationSet.h`)
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::fmt;

use crate::prelude::*;

/// Unique identifier for adaptive playlist elements (`adaptive::ID`).
#[derive(Debug, Clone, Default, Hash)]
pub struct Id(String);

impl Id {
    /// Creates an identifier from a string value.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Creates a synthetic default identifier from a numeric index (`default_id#<n>`).
    pub fn from_u64(id: u64) -> Self {
        Self(format!("default_id#{id}"))
    }

    /// Returns `true` when the identifier is non-empty.
    pub fn is_valid(&self) -> bool {
        !self.0.is_empty()
    }

    /// Returns the string representation of this identifier.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl PartialEq for Id {
    fn eq(&self, other: &Self) -> bool {
        !self.0.is_empty() && self.0 == other.0
    }
}

impl PartialOrd for Id {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.0.cmp(&other.0))
    }
}

impl Ord for Id {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.cmp(&other.0)
    }
}

impl Eq for Id {}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Container / elementary stream format classification (`adaptive::StreamFormat::Type`).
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

/// Stream format wrapper (`adaptive::StreamFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct StreamFormat {
    format_type: StreamFormatType,
}

impl StreamFormat {
    /// Creates a `StreamFormat` from a known format type.
    pub const fn new(format_type: StreamFormatType) -> Self {
        Self { format_type }
    }

    /// Parses a MIME type string (e.g. `"video/mp4"`, `"audio/aac"`) into a `StreamFormat`.
    pub fn from_mime(mime_type: &str) -> Self {
        let lower = mime_type.to_ascii_lowercase();
        let format_type = match lower.split_once('/') {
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
        Self { format_type }
    }

    /// Returns the underlying `StreamFormatType`.
    pub const fn kind(self) -> StreamFormatType {
        self.format_type
    }

    /// Returns the human-readable format name matching `StreamFormat::str()`.
    pub const fn as_str(self) -> &'static str {
        match self.format_type {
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

impl From<StreamFormatType> for StreamFormat {
    fn from(format_type: StreamFormatType) -> Self {
        Self { format_type }
    }
}

impl fmt::Display for StreamFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Adaptation set role enumeration (`adaptive::playlist::Role::Value`).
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

/// Role metadata for an adaptation set (`adaptive::playlist::Role`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Role {
    value: RoleValue,
}

impl Role {
    /// Creates a `Role` from a `RoleValue`.
    pub const fn new(value: RoleValue) -> Self {
        Self { value }
    }

    /// Returns the underlying `RoleValue`.
    pub const fn value(self) -> RoleValue {
        self.value
    }

    /// Returns `true` if this role represents the default (`Main`) track.
    pub const fn is_default(self) -> bool {
        matches!(self.value, RoleValue::Main)
    }

    /// Returns `true` if this role can be auto-selected by the adaptive demuxer.
    pub const fn auto_selectable(self) -> bool {
        matches!(
            self.value,
            RoleValue::Main | RoleValue::Alternate | RoleValue::Subtitle | RoleValue::Caption
        )
    }
}

impl PartialOrd for Role {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Role {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // Matches upstream `Role::operator<`: `value > other.value`.
        other.value.cmp(&self.value)
    }
}

/// Common DASH attributes inherited across period, adaptation set, and representation.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct CommonAttributes {
    pub mime_type: String,
    pub width: i32,
    pub height: i32,
    pub aspect_ratio: Option<VlcRational>,
    pub frame_rate: Option<VlcRational>,
    pub sample_rate: Option<VlcRational>,
}

/// Representation entry stored inside a `BaseAdaptationSet` (`adaptive::playlist::BaseRepresentation`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BaseRepresentation {
    id: Id,
    bandwidth: u64,
    stream_format: StreamFormat,
    codecs: Vec<String>,
    pub common: CommonAttributes,
    profile_debug: Option<String>,
    min_ahead_time: VlcTick,
}

impl BaseRepresentation {
    /// Creates a new representation with the given ID and bandwidth (in bps).
    pub fn new(id: Id, bandwidth: u64) -> Self {
        Self {
            id,
            bandwidth,
            stream_format: StreamFormat::default(),
            codecs: Vec::new(),
            common: CommonAttributes::default(),
            profile_debug: None,
            min_ahead_time: VLC_TICK_INVALID,
        }
    }

    /// Returns the unique identifier of this representation.
    pub fn get_id(&self) -> &Id {
        &self.id
    }

    /// Sets the unique identifier of this representation.
    pub fn set_id(&mut self, id: Id) {
        self.id = id;
    }

    /// Returns the required bandwidth in bits per second.
    pub const fn get_bandwidth(&self) -> u64 {
        self.bandwidth
    }

    /// Sets the required bandwidth in bits per second.
    pub fn set_bandwidth(&mut self, bandwidth: u64) {
        self.bandwidth = bandwidth;
    }

    /// Returns the container/stream format for this representation.
    pub const fn get_stream_format(&self) -> StreamFormat {
        self.stream_format
    }

    /// Sets the container/stream format for this representation.
    pub fn set_stream_format(&mut self, stream_format: StreamFormat) {
        self.stream_format = stream_format;
    }

    /// Returns the list of codec strings associated with this representation.
    pub fn get_codecs(&self) -> &[String] {
        &self.codecs
    }

    /// Splits a comma-separated codec list and appends each codec entry.
    pub fn add_codecs(&mut self, codecs_csv: &str) {
        for codec in codecs_csv.split(',').filter(|s| !s.is_empty()) {
            self.codecs.push(codec.to_string());
        }
    }

    /// Sets an optional debug line describing this representation's segment profile.
    pub fn set_profile_debug(&mut self, profile: Option<String>) {
        self.profile_debug = profile;
    }

    /// Returns the minimum ahead buffer time in VLC ticks.
    pub const fn get_min_ahead_time(&self) -> VlcTick {
        self.min_ahead_time
    }

    /// Sets the minimum ahead buffer time in VLC ticks.
    pub fn set_min_ahead_time(&mut self, tick: VlcTick) {
        self.min_ahead_time = tick;
    }

    /// Bandwidth comparator matching `BaseRepresentation::bwCompare(a, b)`.
    pub const fn bw_compare(a: &Self, b: &Self) -> bool {
        a.bandwidth < b.bandwidth
    }

    /// Formats debug lines matching `BaseRepresentation::debug`.
    pub fn debug_lines(&self, indent: usize) -> Vec<String> {
        let mut line = " ".repeat(indent);
        line.push_str("Representation ");
        line.push_str(self.id.as_str());
        if !self.codecs.is_empty() {
            line.push_str(" [");
            line.push_str(&self.codecs.join(","));
            line.push(']');
        }
        let mut lines = vec![line];
        if let Some(profile) = &self.profile_debug {
            let mut pline = " ".repeat(indent + 1);
            pline.push_str(profile);
            lines.push(pline);
        }
        lines
    }
}

/// Adaptive playlist adaptation set (`adaptive::playlist::BaseAdaptationSet`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BaseAdaptationSet {
    id: Id,
    pub description: String,
    pub common: CommonAttributes,
    period_id: Option<Id>,
    role: Role,
    representations: Vec<BaseRepresentation>,
    lang: String,
    segment_aligned: Option<bool>,
    bitswitch_able: Option<bool>,
    profile_debug: Option<String>,
}

impl BaseAdaptationSet {
    /// Constructs a new `BaseAdaptationSet` belonging to an optional parent period ID.
    pub fn new(period_id: Option<Id>) -> Self {
        Self {
            id: Id::default(),
            description: String::new(),
            common: CommonAttributes::default(),
            period_id,
            role: Role::default(),
            representations: Vec::new(),
            lang: String::new(),
            segment_aligned: None,
            bitswitch_able: None,
            profile_debug: None,
        }
    }

    /// Returns the adaptation set identifier.
    pub fn get_id(&self) -> &Id {
        &self.id
    }

    /// Sets the adaptation set identifier.
    pub fn set_id(&mut self, id: Id) {
        self.id = id;
    }

    /// Returns the optional parent period identifier.
    pub fn get_period_id(&self) -> Option<&Id> {
        self.period_id.as_ref()
    }

    /// Returns the stream format of the first representation, or `StreamFormatType::Unsupported` if empty.
    pub fn get_stream_format(&self) -> StreamFormat {
        self.representations
            .first()
            .map(BaseRepresentation::get_stream_format)
            .unwrap_or_default()
    }

    /// Returns all representations sorted in ascending bandwidth order.
    pub fn get_representations(&self) -> &[BaseRepresentation] {
        &self.representations
    }

    /// Finds a representation by its `Id`.
    pub fn get_representation_by_id(&self, id: &Id) -> Option<&BaseRepresentation> {
        self.representations.iter().find(|rep| rep.get_id() == id)
    }

    /// Finds a mutable reference to a representation by its `Id`.
    pub fn get_representation_by_id_mut(&mut self, id: &Id) -> Option<&mut BaseRepresentation> {
        self.representations
            .iter_mut()
            .find(|rep| rep.get_id() == id)
    }

    /// Inserts a representation while preserving ascending bandwidth order (`std::upper_bound` with `bwCompare`).
    pub fn add_representation(&mut self, rep: BaseRepresentation) {
        let pos = self
            .representations
            .partition_point(|existing| !BaseRepresentation::bw_compare(&rep, existing));
        self.representations.insert(pos, rep);
    }

    /// Returns the normalized language tag for this adaptation set.
    pub fn get_lang(&self) -> &str {
        &self.lang
    }

    /// Normalizes and stores the language tag:
    /// - If `'-'` occurs after index 0, stores the primary subtag before `'-'`.
    /// - Otherwise stores `lang` only if its byte length is strictly less than 4.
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

    /// Sets the `segmentAligned` attribute.
    pub fn set_segment_aligned(&mut self, aligned: bool) {
        self.segment_aligned = Some(aligned);
    }

    /// Returns whether segments are aligned across representations (defaults to `true`).
    pub fn is_segment_aligned(&self) -> bool {
        self.segment_aligned.unwrap_or(true)
    }

    /// Sets the `bitstreamSwitching` (`bitswitchAble`) attribute.
    pub fn set_bitswitch_able(&mut self, switchable: bool) {
        self.bitswitch_able = Some(switchable);
    }

    /// Returns whether bitstream switching is possible (`bitswitchAble` present and `is_segment_aligned()`).
    pub fn is_bit_switchable(&self) -> bool {
        self.bitswitch_able.is_some() && self.is_segment_aligned()
    }

    /// Sets the adaptation set role.
    pub fn set_role(&mut self, role: Role) {
        self.role = role;
    }

    /// Returns the adaptation set role.
    pub const fn get_role(&self) -> Role {
        self.role
    }

    /// Sets an optional debug line describing this adaptation set's segment profile.
    pub fn set_profile_debug(&mut self, profile: Option<String>) {
        self.profile_debug = profile;
    }

    /// Formats debug lines matching `BaseAdaptationSet::debug`.
    pub fn debug_lines(&self, indent: usize) -> Vec<String> {
        let mut header = " ".repeat(indent);
        header.push_str("BaseAdaptationSet ");
        header.push_str(self.id.as_str());
        let mut lines = vec![header];
        if let Some(profile) = &self.profile_debug {
            let mut pline = " ".repeat(indent + 1);
            pline.push_str(profile);
            lines.push(pline);
        }
        for rep in &self.representations {
            lines.extend(rep.debug_lines(indent + 1));
        }
        lines
    }
}

impl Default for BaseAdaptationSet {
    fn default() -> Self {
        Self::new(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_representation_orders_by_bandwidth_and_resolves_stream_format() {
        let mut set = BaseAdaptationSet::new(Some(Id::new("period-0")));
        assert_eq!(set.get_stream_format().kind(), StreamFormatType::Unsupported);

        let mut high = BaseRepresentation::new(Id::new("rep-high"), 2_500_000);
        high.set_stream_format(StreamFormat::new(StreamFormatType::Mp4));

        let mut low = BaseRepresentation::new(Id::new("rep-low"), 400_000);
        low.set_stream_format(StreamFormat::new(StreamFormatType::Mpeg2Ts));

        let mut mid1 = BaseRepresentation::new(Id::new("rep-mid-1"), 1_000_000);
        mid1.set_stream_format(StreamFormat::new(StreamFormatType::Mp4));

        let mut mid2 = BaseRepresentation::new(Id::new("rep-mid-2"), 1_000_000);
        mid2.set_stream_format(StreamFormat::new(StreamFormatType::Mp4));

        set.add_representation(high);
        set.add_representation(mid1);
        set.add_representation(low);
        set.add_representation(mid2);

        let ids: Vec<&str> = set
            .get_representations()
            .iter()
            .map(|r| r.get_id().as_str())
            .collect();
        assert_eq!(ids, vec!["rep-low", "rep-mid-1", "rep-mid-2", "rep-high"]);
        assert_eq!(set.get_stream_format().kind(), StreamFormatType::Mpeg2Ts);
        assert_eq!(
            set.get_representation_by_id(&Id::new("rep-mid-2"))
                .map(BaseRepresentation::get_bandwidth),
            Some(1_000_000)
        );
        assert!(set.get_representation_by_id(&Id::default()).is_none());
    }

    #[test]
    fn set_lang_truncates_region_subtags_and_rejects_long_unhyphenated_tags() {
        let mut set = BaseAdaptationSet::default();
        set.set_lang("en-US");
        assert_eq!(set.get_lang(), "en");

        set.set_lang("fra");
        assert_eq!(set.get_lang(), "fra");

        // Unhyphenated strings with size >= 4 or leading '-' are ignored per upstream logic.
        set.set_lang("english");
        assert_eq!(set.get_lang(), "fra");

        set.set_lang("-invalid");
        assert_eq!(set.get_lang(), "fra");
    }

    #[test]
    fn alignment_bitswitch_role_and_debug_output_match_upstream() {
        let mut set = BaseAdaptationSet::new(None);
        set.set_id(Id::new("as-1"));
        assert!(set.is_segment_aligned());
        assert!(!set.is_bit_switchable());

        set.set_bitswitch_able(true);
        assert!(set.is_bit_switchable());

        set.set_segment_aligned(false);
        assert!(!set.is_segment_aligned());
        assert!(!set.is_bit_switchable());

        set.set_role(Role::new(RoleValue::Subtitle));
        assert!(!set.get_role().is_default());
        assert!(set.get_role().auto_selectable());

        let mut rep = BaseRepresentation::new(Id::from_u64(7), 800_000);
        rep.add_codecs("avc1.4d401f,mp4a.40.2");
        set.add_representation(rep);
        set.set_profile_debug(Some("SegmentTemplate".to_string()));

        assert_eq!(
            set.debug_lines(2),
            vec![
                "  BaseAdaptationSet as-1",
                "   SegmentTemplate",
                "   Representation default_id#7 [avc1.4d401f,mp4a.40.2]",
            ]
        );
    }
}
