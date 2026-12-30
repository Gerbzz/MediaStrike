//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/mpd/Representation.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/demux/dash/mpd/Representation.cpp` (and `Representation.h`)
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Scaled adaptive media time (`adaptive::stime_t`).
pub type Stime = i64;

/// Container/elementary stream format classification (`adaptive::StreamFormat::Type`).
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

/// Stream format wrapper constructed from MIME type or explicit format type (`adaptive::StreamFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct StreamFormat {
    kind: StreamFormatType,
}

impl StreamFormat {
    pub const PEEK_SIZE: usize = 4096;

    /// Constructs a `StreamFormat` from an explicit `StreamFormatType`.
    pub const fn new(kind: StreamFormatType) -> Self {
        Self { kind }
    }

    /// Parses a MIME type string into a `StreamFormat`, matching `StreamFormat::StreamFormat(const std::string &)`.
    pub fn from_mime_type(mime_type: &str) -> Self {
        let lower = mime_type.to_ascii_lowercase();
        let kind = match lower.find('/') {
            Some(pos) => match &lower[pos + 1..] {
                "mp4" => StreamFormatType::Mp4,
                "aac" => StreamFormatType::PackedAac,
                "mpeg" | "mp3" => StreamFormatType::PackedMp3,
                "ac3" => StreamFormatType::PackedAc3,
                "mp2t" => StreamFormatType::Mpeg2Ts,
                "vtt" => StreamFormatType::WebVtt,
                "ttml+xml" => StreamFormatType::Ttml,
                "webm" => StreamFormatType::WebM,
                _ => StreamFormatType::Unknown,
            },
            None => StreamFormatType::Unknown,
        };
        Self { kind }
    }

    /// Returns the underlying `StreamFormatType`.
    pub const fn kind(self) -> StreamFormatType {
        self.kind
    }

    /// Returns the human-readable format string matching `StreamFormat::str()`.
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

impl From<StreamFormatType> for StreamFormat {
    fn from(kind: StreamFormatType) -> Self {
        Self::new(kind)
    }
}

impl fmt::Display for StreamFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// DASH template URI token classification (`dash::mpd::TemplatedUri::Token::tokentype`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DashTokenType {
    Escape,
    Time,
    Bandwidth,
    Representation,
    Number,
}

/// Parsed DASH template token (`dash::mpd::TemplatedUri::Token`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DashToken {
    pub token_type: DashTokenType,
    pub full_length: usize,
    pub width: i32,
}

/// Replacement payload for a DASH template token (`dash::mpd::TemplatedUri::TokenReplacement`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct TokenReplacement {
    pub value: u64,
    pub str_val: String,
}

/// Parser and expander for ISO/IEC 23009-1 DASH URL template tokens (`dash::mpd::TemplatedUri`).
pub struct TemplatedUri;

impl TemplatedUri {
    fn token_end(s: &str, pos: usize, format_string: bool) -> Option<(usize, i32)> {
        let bytes = s.as_bytes();
        let remain = bytes.len().checked_sub(pos)?;
        if remain < 1 {
            return None;
        }
        if bytes[pos] == b'$' {
            return Some((pos, -1));
        }
        if format_string && bytes[pos] == b'%' && remain >= 3 {
            let rel_end = s[pos + 1..].find('$')?;
            let fmt_end = pos + 1 + rel_end;
            let spec = &s[pos + 1..fmt_end];
            let digit_count = spec.bytes().take_while(|b| b.is_ascii_digit()).count();
            let width = if digit_count > 0 {
                spec[..digit_count].parse::<i32>().ok()?
            } else {
                1
            };
            if spec[digit_count..] == *"d" {
                return Some((fmt_end, width));
            }
        }
        None
    }

    fn compare_token(
        s: &str,
        pos: usize,
        token: &str,
        format_string: bool,
    ) -> Option<(usize, i32)> {
        let start = pos + 1;
        let end_of_name = start + token.len();
        if end_of_name >= s.len() || !s.is_char_boundary(start) || !s.is_char_boundary(end_of_name) {
            return None;
        }
        if &s[start..end_of_name] != token {
            return None;
        }
        let (end_pos, width) = Self::token_end(s, end_of_name, format_string)?;
        let full_length = 1 + end_pos - pos;
        Some((full_length, width))
    }

    /// Detects whether `s[pos..]` starts with a valid DASH `$...$` token (`TemplatedUri::IsDASHToken`).
    pub fn is_dash_token(s: &str, pos: usize) -> Option<DashToken> {
        let bytes = s.as_bytes();
        let remain = bytes.len().checked_sub(pos)?;
        if remain < 2 || bytes[pos] != b'$' {
            return None;
        }
        if bytes[pos + 1] == b'$' {
            return Some(DashToken {
                token_type: DashTokenType::Escape,
                full_length: 2,
                width: -1,
            });
        }
        if let Some((full_length, width)) = Self::compare_token(s, pos, "RepresentationID", false) {
            return Some(DashToken {
                token_type: DashTokenType::Representation,
                full_length,
                width,
            });
        }
        if let Some((full_length, width)) = Self::compare_token(s, pos, "Time", true) {
            return Some(DashToken {
                token_type: DashTokenType::Time,
                full_length,
                width,
            });
        }
        if let Some((full_length, width)) = Self::compare_token(s, pos, "Number", true) {
            return Some(DashToken {
                token_type: DashTokenType::Number,
                full_length,
                width,
            });
        }
        if let Some((full_length, width)) = Self::compare_token(s, pos, "Bandwidth", true) {
            return Some(DashToken {
                token_type: DashTokenType::Bandwidth,
                full_length,
                width,
            });
        }
        None
    }

    fn format_value(value: u64, width: i32) -> String {
        if width > 0 {
            format!("{:0width$}", value, width = width as usize)
        } else {
            value.to_string()
        }
    }

    /// Replaces `token` at `pos` inside `s` and returns the inserted length (`TemplatedUri::ReplaceDASHToken`).
    pub fn replace_dash_token(
        s: &mut String,
        pos: usize,
        token: &DashToken,
        repl: &TokenReplacement,
    ) -> Option<usize> {
        let end = pos.checked_add(token.full_length)?;
        if end > s.len() || !s.is_char_boundary(pos) || !s.is_char_boundary(end) {
            return None;
        }
        match token.token_type {
            DashTokenType::Time | DashTokenType::Bandwidth | DashTokenType::Number => {
                let formatted = Self::format_value(repl.value, token.width);
                let new_len = formatted.len();
                s.replace_range(pos..end, &formatted);
                Some(new_len)
            }
            DashTokenType::Representation => {
                let new_len = repl.str_val.len();
                s.replace_range(pos..end, &repl.str_val);
                Some(new_len)
            }
            DashTokenType::Escape => {
                s.remove(pos);
                Some(1)
            }
        }
    }
}

/// Entry inside a `SegmentTimeline` (`adaptive::playlist::SegmentTimeline::Element`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SegmentTimelineElement {
    pub number: u64,
    pub t: Stime,
    pub d: Stime,
    pub r: u64,
}

impl SegmentTimelineElement {
    pub const fn new(number: u64, d: Stime, r: u64, t: Stime) -> Self {
        Self { number, t, d, r }
    }
}

/// Timeline of explicit segment start times, durations, and repeat counts (`adaptive::playlist::SegmentTimeline`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SegmentTimeline {
    elements: Vec<SegmentTimelineElement>,
    total_length: Stime,
}

impl SegmentTimeline {
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends an element to the timeline, computing `t` from the previous element when `t == 0` and non-empty.
    pub fn add_element(&mut self, number: u64, d: Stime, r: u64, t: Stime) {
        let start = if t == 0 {
            if let Some(prev) = self.elements.last() {
                prev.t.saturating_add(prev.d.saturating_mul((prev.r + 1) as Stime))
            } else {
                0
            }
        } else {
            t
        };
        self.elements.push(SegmentTimelineElement::new(number, d, r, start));
        self.total_length = self
            .total_length
            .saturating_add(d.saturating_mul((r + 1) as Stime));
    }

    /// Returns `(time, duration)` in scaled units for `number`, if present in the timeline.
    pub fn get_scaled_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(Stime, Stime)> {
        for el in &self.elements {
            if number >= el.number && number <= el.number.saturating_add(el.r) {
                let offset = (number - el.number) as Stime;
                let time = el.t.saturating_add(el.d.saturating_mul(offset));
                return Some((time, el.d));
            }
        }
        None
    }

    /// Returns the scaled playback time for element `number`, or `0` if absent.
    pub fn get_scaled_playback_time_by_element_number(&self, number: u64) -> Stime {
        self.get_scaled_playback_time_duration_by_segment_number(number)
            .map_or(0, |(time, _)| time)
    }

    pub const fn total_length(&self) -> Stime {
        self.total_length
    }

    pub fn elements(&self) -> &[SegmentTimelineElement] {
        &self.elements
    }
}

/// Segment template metadata (`adaptive::playlist::SegmentTemplate`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SegmentTemplate {
    timeline: Option<SegmentTimeline>,
    duration: Option<Stime>,
    inherited_timeline: Option<SegmentTimeline>,
    inherited_duration: Option<Stime>,
    media_url: String,
    initialization_url: String,
    start_number: u64,
}

impl SegmentTemplate {
    pub fn new() -> Self {
        Self {
            start_number: 1,
            ..Self::default()
        }
    }

    pub fn set_segment_timeline(&mut self, timeline: SegmentTimeline) {
        self.timeline = Some(timeline);
    }

    pub fn set_inherited_segment_timeline(&mut self, timeline: SegmentTimeline) {
        self.inherited_timeline = Some(timeline);
    }

    pub fn set_duration(&mut self, duration: Stime) {
        self.duration = Some(duration);
    }

    pub fn set_inherited_duration(&mut self, duration: Stime) {
        self.inherited_duration = Some(duration);
    }

    pub fn set_media_url(&mut self, url: impl Into<String>) {
        self.media_url = url.into();
    }

    pub fn set_initialization_url(&mut self, url: impl Into<String>) {
        self.initialization_url = url.into();
    }

    pub fn set_start_number(&mut self, start_number: u64) {
        self.start_number = start_number;
    }

    pub fn media_url(&self) -> &str {
        &self.media_url
    }

    pub fn initialization_url(&self) -> &str {
        &self.initialization_url
    }

    pub const fn start_number(&self) -> u64 {
        self.start_number
    }

    /// Returns the active `SegmentTimeline`, preferring local over inherited (`inheritSegmentTimeline`).
    pub fn inherit_segment_timeline(&self) -> Option<&SegmentTimeline> {
        self.timeline.as_ref().or(self.inherited_timeline.as_ref())
    }

    /// Returns the active scaled segment duration (`inheritDuration`), or `0` if unset.
    pub fn inherit_duration(&self) -> Stime {
        self.duration.or(self.inherited_duration).unwrap_or(0)
    }
}

/// Lightweight descriptor representing the parent `dash::mpd::AdaptationSet`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AdaptationSetRef {
    pub id: String,
    pub mime_type: String,
}

impl AdaptationSetRef {
    pub fn new(id: impl Into<String>, mime_type: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            mime_type: mime_type.into(),
        }
    }
}

/// DASH MPD Representation element (`dash::mpd::Representation`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Representation {
    id: String,
    bandwidth: u64,
    mime_type: String,
    codecs: Vec<String>,
    adaptation_set: Option<AdaptationSetRef>,
}

impl Representation {
    /// Creates a new `Representation` associated with an optional parent `AdaptationSet`.
    pub fn new(adaptation_set: Option<AdaptationSetRef>) -> Self {
        let mime_type = adaptation_set
            .as_ref()
            .map(|set| set.mime_type.clone())
            .unwrap_or_default();
        Self {
            id: String::new(),
            bandwidth: 0,
            mime_type,
            codecs: Vec::new(),
            adaptation_set,
        }
    }

    /// Creates a `Representation` initialized with an identifier and bandwidth (bps).
    pub fn with_id_and_bandwidth(id: impl Into<String>, bandwidth: u64) -> Self {
        Self {
            id: id.into(),
            bandwidth,
            ..Self::default()
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn set_id(&mut self, id: impl Into<String>) {
        self.id = id.into();
    }

    pub const fn bandwidth(&self) -> u64 {
        self.bandwidth
    }

    pub fn set_bandwidth(&mut self, bandwidth: u64) {
        self.bandwidth = bandwidth;
    }

    pub fn mime_type(&self) -> &str {
        if !self.mime_type.is_empty() {
            &self.mime_type
        } else if let Some(set) = &self.adaptation_set {
            &set.mime_type
        } else {
            ""
        }
    }

    pub fn set_mime_type(&mut self, mime_type: impl Into<String>) {
        self.mime_type = mime_type.into();
    }

    pub fn codecs(&self) -> &[String] {
        &self.codecs
    }

    pub fn add_codec(&mut self, codec: impl Into<String>) {
        self.codecs.push(codec.into());
    }

    pub fn adaptation_set(&self) -> Option<&AdaptationSetRef> {
        self.adaptation_set.as_ref()
    }

    /// Returns the `StreamFormat` derived from the effective MIME type (`Representation::getStreamFormat`).
    pub fn get_stream_format(&self) -> StreamFormat {
        StreamFormat::from_mime_type(self.mime_type())
    }

    /// Contextualizes a DASH templated URI `component` for segment `number` (`Representation::contextualize`).
    pub fn contextualize(
        &self,
        number: usize,
        component: &str,
        templ: Option<&SegmentTemplate>,
    ) -> String {
        let mut out = component.to_owned();
        let Some(templ) = templ else {
            return out;
        };

        let mut pos = 0;
        while pos < out.len() {
            if out.as_bytes()[pos] == b'$' {
                if let Some(token) = TemplatedUri::is_dash_token(&out, pos) {
                    let mut repl = TokenReplacement::default();
                    match token.token_type {
                        DashTokenType::Time => {
                            repl.value =
                                self.get_scaled_time_by_segment_number(number as u64, templ) as u64;
                        }
                        DashTokenType::Bandwidth => {
                            repl.value = self.bandwidth;
                        }
                        DashTokenType::Number => {
                            repl.value = number as u64;
                        }
                        DashTokenType::Representation => {
                            repl.str_val = self.id.clone();
                        }
                        DashTokenType::Escape => {}
                    }
                    let new_len = TemplatedUri::replace_dash_token(&mut out, pos, &token, &repl)
                        .unwrap_or(token.full_length);
                    pos += new_len;
                    continue;
                }
            }
            let step = out[pos..].chars().next().map_or(1, char::len_utf8);
            pos += step;
        }

        out
    }

    /// Computes scaled playback time for segment `index` (`Representation::getScaledTimeBySegmentNumber`).
    pub fn get_scaled_time_by_segment_number(&self, index: u64, templ: &SegmentTemplate) -> Stime {
        if let Some(tl) = templ.inherit_segment_timeline() {
            tl.get_scaled_playback_time_by_element_number(index)
        } else {
            let duration = templ.inherit_duration();
            if duration != 0 {
                duration.saturating_mul(index as Stime)
            } else {
                0
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_format_from_mime_type() {
        let mut rep = Representation::new(Some(AdaptationSetRef::new("video", "video/mp4")));
        assert_eq!(rep.get_stream_format().kind(), StreamFormatType::Mp4);
        assert_eq!(rep.get_stream_format().as_str(), "MP4");

        rep.set_mime_type("AUDIO/MP2T");
        assert_eq!(rep.get_stream_format().kind(), StreamFormatType::Mpeg2Ts);

        rep.set_mime_type("application/ttml+xml");
        assert_eq!(rep.get_stream_format().kind(), StreamFormatType::Ttml);

        rep.set_mime_type("text/vtt");
        assert_eq!(rep.get_stream_format().kind(), StreamFormatType::WebVtt);

        rep.set_mime_type("application/octet-stream");
        assert_eq!(rep.get_stream_format().kind(), StreamFormatType::Unknown);
    }

    #[test]
    fn contextualize_without_template_returns_unchanged() {
        let rep = Representation::with_id_and_bandwidth("rep_720p", 2_500_000);
        let raw = "seg-$RepresentationID$-$Number%05d$.m4s";
        assert_eq!(rep.contextualize(42, raw, None), raw);
    }

    #[test]
    fn contextualize_expands_all_dash_tokens_and_escapes() {
        let mut rep = Representation::with_id_and_bandwidth("v1", 1_200_000);
        rep.set_mime_type("video/mp4");

        let mut tl = SegmentTimeline::new();
        tl.add_element(1, 2000, 2, 1000); // #1->1000, #2->3000, #3->5000
        tl.add_element(4, 3000, 0, 0);    // #4->7000

        let mut templ = SegmentTemplate::new();
        templ.set_segment_timeline(tl);

        let url = rep.contextualize(
            3,
            "$$/chunk-$RepresentationID$-$Bandwidth$-$Number%04d$-$Time%06d$.m4s",
            Some(&templ),
        );
        assert_eq!(url, "$/chunk-v1-1200000-0003-005000.m4s");

        let url_rep4 = rep.contextualize(4, "seg-$Time$.m4s", Some(&templ));
        assert_eq!(url_rep4, "seg-7000.m4s");
    }

    #[test]
    fn scaled_time_falls_back_to_inherited_duration_or_zero() {
        let rep = Representation::with_id_and_bandwidth("a1", 128_000);
        let mut templ = SegmentTemplate::new();
        assert_eq!(rep.get_scaled_time_by_segment_number(5, &templ), 0);

        templ.set_inherited_duration(48_000);
        assert_eq!(rep.get_scaled_time_by_segment_number(5, &templ), 240_000);
        assert_eq!(
            rep.contextualize(5, "audio-$RepresentationID$-t$Time$.mp4", Some(&templ)),
            "audio-a1-t240000.mp4"
        );
    }
}
