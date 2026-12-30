//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/mpd/Representation.h`.
//!
//! Upstream provenance:
//! - File: `modules/demux/dash/mpd/Representation.h` (and companion inline/template contracts)
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::cmp::Ordering;
use std::fmt;

use crate::prelude::*;

/// Scaled media timeline tick (`stime_t` in `adaptive/Time.hpp`).
pub type Stime = i64;

/// Maximum peek buffer size used when probing stream format (`StreamFormat::PEEK_SIZE`).
pub const STREAM_FORMAT_PEEK_SIZE: usize = 4096;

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

/// Stream format wrapper matching `adaptive::StreamFormat`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct StreamFormat {
    pub kind: StreamFormatType,
}

impl StreamFormat {
    pub const PEEK_SIZE: usize = STREAM_FORMAT_PEEK_SIZE;

    pub const fn new(kind: StreamFormatType) -> Self {
        Self { kind }
    }

    /// Infers `StreamFormat` from an MPD MIME type string (e.g. `"video/mp4"`).
    pub fn from_mime(mime_type: &str) -> Self {
        let lower = mime_type.to_ascii_lowercase();
        let kind = match lower.split_once('/') {
            Some((_, "mp4")) => StreamFormatType::Mp4,
            Some((_, "aac")) => StreamFormatType::PackedAac,
            Some((_, "mpeg")) | Some((_, "mp3")) => StreamFormatType::PackedMp3,
            Some((_, "ac3")) => StreamFormatType::PackedAc3,
            Some((_, "mp2t")) => StreamFormatType::Mpeg2Ts,
            Some((_, "vtt")) => StreamFormatType::WebVtt,
            Some((_, "ttml+xml")) => StreamFormatType::Ttml,
            Some((_, "webm")) => StreamFormatType::WebM,
            _ => StreamFormatType::Unknown,
        };
        Self { kind }
    }

    pub const fn kind(self) -> StreamFormatType {
        self.kind
    }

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

/// Descriptor for DASH `ContentProtection`, `Accessibility`, `Rating`, and `Viewpoint` elements.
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

/// Common DASH attributes and descriptor lists (`dash::mpd::DASHCommonAttributesElements`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DashCommonAttributesElements {
    pub par_x: i32,
    pub par_y: i32,
    pub frame_rate: i32,
    pub channels: Vec<String>,
    pub sample_rates: Vec<i32>,
    pub content_protections: Vec<ContentDescription>,
    pub accessibilities: Vec<ContentDescription>,
    pub ratings: Vec<ContentDescription>,
    pub viewpoints: Vec<ContentDescription>,
}

impl Default for DashCommonAttributesElements {
    fn default() -> Self {
        Self {
            par_x: 0,
            par_y: 0,
            frame_rate: 0,
            channels: Vec::new(),
            sample_rates: Vec::new(),
            content_protections: Vec::new(),
            accessibilities: Vec::new(),
            ratings: Vec::new(),
            viewpoints: Vec::new(),
        }
    }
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

    /// Returns pixel aspect ratio as a `VlcRational` when both dimensions are positive.
    pub fn par_rational(&self) -> VlcRational {
        if self.par_x > 0 && self.par_y > 0 {
            VlcRational::new(self.par_x as u32, self.par_y as u32)
        } else {
            VlcRational::new(1, 1)
        }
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

/// Single `<S>` entry in a DASH `<SegmentTimeline>` (`SegmentTimeline::Element`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SegmentTimelineEntry {
    pub number: u64,
    pub d: Stime,
    pub r: u64,
    pub t: Stime,
}

/// Segment timeline model (`adaptive::playlist::SegmentTimeline`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentTimeline {
    pub elements: Vec<SegmentTimelineEntry>,
    pub total_length: Stime,
}

impl SegmentTimeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_element(&mut self, number: u64, d: Stime, r: u64, t: Stime) {
        let resolved_t = if !self.elements.is_empty() && t == 0 {
            let prev = &self.elements[self.elements.len() - 1];
            let span = prev.d.saturating_mul((prev.r.saturating_add(1)) as i64);
            prev.t.saturating_add(span)
        } else {
            t
        };

        self.elements.push(SegmentTimelineEntry {
            number,
            d,
            r,
            t: resolved_t,
        });
        let span = d.saturating_mul((r.saturating_add(1)) as i64);
        self.total_length = self.total_length.saturating_add(span);
    }

    pub fn get_scaled_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(Stime, Stime)> {
        for el in &self.elements {
            if number >= el.number && number <= el.number.saturating_add(el.r) {
                let offset = (number - el.number) as i64;
                let time = el.t.saturating_add(el.d.saturating_mul(offset));
                return Some((time, el.d));
            }
        }
        None
    }

    pub fn get_scaled_playback_time_by_element_number(&self, number: u64) -> Stime {
        self.get_scaled_playback_time_duration_by_segment_number(number)
            .map(|(time, _)| time)
            .unwrap_or(0)
    }
}

/// Segment template descriptor (`adaptive::playlist::SegmentTemplate`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentTemplate {
    pub media: String,
    pub initialization: Option<String>,
    pub duration: Stime,
    pub start_number: u64,
    pub timescale: u64,
    pub segment_timeline: Option<SegmentTimeline>,
}

impl SegmentTemplate {
    pub fn new(media: impl Into<String>) -> Self {
        Self {
            media: media.into(),
            initialization: None,
            duration: 0,
            start_number: 1,
            timescale: 1,
            segment_timeline: None,
        }
    }

    pub fn inherit_segment_timeline(&self) -> Option<&SegmentTimeline> {
        self.segment_timeline.as_ref()
    }

    pub const fn inherit_duration(&self) -> Stime {
        self.duration
    }

    /// Converts a scaled template timestamp into `VlcTick` using this template's `timescale`.
    pub fn scaled_to_vlc_tick(&self, scaled: Stime) -> VlcTick {
        if self.timescale == 0 {
            return VLC_TICK_INVALID;
        }
        let num = (scaled as i128).saturating_mul(CLOCK_FREQ as i128);
        let ticks = num / (self.timescale as i128);
        ticks.clamp(i64::MIN as i128, i64::MAX as i128) as VlcTick
    }
}

/// Token types recognized in DASH `SegmentTemplate` URIs (`dash::mpd::TemplatedUri::Token`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DashTokenType {
    Escape,
    Time,
    Bandwidth,
    Representation,
    Number,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct DashToken {
    kind: DashTokenType,
    full_length: usize,
    width: i32,
}

const MAX_FORMAT_WIDTH: usize = 64;

fn parse_token_end(rest: &str, allow_format: bool) -> Option<(usize, i32)> {
    let bytes = rest.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    if bytes[0] == b'$' {
        return Some((1, -1));
    }
    if allow_format && bytes[0] == b'%' && bytes.len() >= 3 {
        let end_rel = rest[1..].find('$')?;
        let spec = &rest[1..1 + end_rel];
        if spec == "d" {
            return Some((1 + end_rel + 1, 1));
        }
        if let Some(digits) = spec.strip_suffix('d') {
            if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                let width = digits.parse::<usize>().ok()?.min(MAX_FORMAT_WIDTH) as i32;
                return Some((1 + end_rel + 1, width));
            }
        }
    }
    None
}

fn match_token(
    slice: &str,
    name: &str,
    allow_format: bool,
    kind: DashTokenType,
) -> Option<DashToken> {
    let after_dollar = slice.strip_prefix('$')?;
    let tail = after_dollar.strip_prefix(name)?;
    let (end_len, width) = parse_token_end(tail, allow_format)?;
    Some(DashToken {
        kind,
        full_length: 1 + name.len() + end_len,
        width,
    })
}

fn parse_dash_token(slice: &str) -> Option<DashToken> {
    let bytes = slice.as_bytes();
    if bytes.len() < 2 || bytes[0] != b'$' {
        return None;
    }
    if bytes[1] == b'$' {
        return Some(DashToken {
            kind: DashTokenType::Escape,
            full_length: 2,
            width: -1,
        });
    }
    match_token(slice, "RepresentationID", false, DashTokenType::Representation)
        .or_else(|| match_token(slice, "Time", true, DashTokenType::Time))
        .or_else(|| match_token(slice, "Number", true, DashTokenType::Number))
        .or_else(|| match_token(slice, "Bandwidth", true, DashTokenType::Bandwidth))
}

fn format_u64_token(value: u64, width: i32) -> String {
    if width > 0 {
        let w = (width as usize).min(MAX_FORMAT_WIDTH);
        format!("{value:0>w$}")
    } else {
        value.to_string()
    }
}

/// Base representation fields (`adaptive::playlist::BaseRepresentation`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BaseRepresentation {
    pub id: String,
    pub mime_type: String,
    pub bandwidth: u64,
    pub codecs: Vec<String>,
}

impl BaseRepresentation {
    pub fn new() -> Self {
        Self::default()
    }

    pub const fn get_bandwidth(&self) -> u64 {
        self.bandwidth
    }

    pub fn set_bandwidth(&mut self, bandwidth: u64) {
        self.bandwidth = bandwidth;
    }

    pub fn get_codecs(&self) -> &[String] {
        &self.codecs
    }

    pub fn add_codecs(&mut self, codec: impl Into<String>) {
        let s = codec.into();
        for part in s.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            self.codecs.push(part.to_string());
        }
    }

    pub fn get_mime_type(&self) -> &str {
        &self.mime_type
    }

    pub fn set_mime_type(&mut self, mime_type: impl Into<String>) {
        self.mime_type = mime_type.into();
    }

    pub fn get_stream_format(&self) -> StreamFormat {
        StreamFormat::from_mime(&self.mime_type)
    }

    /// Bandwidth comparator matching `BaseRepresentation::bwCompare`.
    pub fn bw_compare(a: &Self, b: &Self) -> Ordering {
        a.bandwidth.cmp(&b.bandwidth)
    }
}

/// DASH MPD Representation (`dash::mpd::Representation`).
///
/// Mirrors the C++ multiple-inheritance hierarchy (`BaseRepresentation` +
/// `DASHCommonAttributesElements`) via idiomatic composition in safe Rust.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Representation {
    pub base: BaseRepresentation,
    pub common: DashCommonAttributesElements,
    pub adaptation_set_id: Option<String>,
}

impl Representation {
    /// Constructs a new `Representation` attached to an optional `AdaptationSet` identifier.
    pub fn new(adaptation_set_id: Option<String>) -> Self {
        Self {
            base: BaseRepresentation::new(),
            common: DashCommonAttributesElements::new(),
            adaptation_set_id,
        }
    }

    /// Validates required representation invariants (bandwidth must be non-zero per MPD spec).
    pub fn validate(&self) -> VlcResult<()> {
        if self.base.bandwidth == 0 {
            return Err(VlcError::InvalidArg(
                "DASH Representation requires non-zero bandwidth".to_string(),
            ));
        }
        Ok(())
    }

    /// Returns the container/elementary `StreamFormat` derived from `mimeType`.
    pub fn get_stream_format(&self) -> StreamFormat {
        self.base.get_stream_format()
    }

    /// Expands DASH `SegmentTemplate` URI variables (`$RepresentationID$`, `$Time$`,
    /// `$Number$`, `$Bandwidth$`, `$$`, and `%[0N]d` format specifiers).
    pub fn contextualize(
        &self,
        number: usize,
        component: &str,
        templ: Option<&SegmentTemplate>,
    ) -> String {
        let Some(templ) = templ else {
            return component.to_string();
        };

        let mut out = component.to_string();
        let mut pos = 0usize;

        while pos < out.len() {
            if out.as_bytes()[pos] == b'$' {
                if let Some(token) = parse_dash_token(&out[pos..]) {
                    let replacement = match token.kind {
                        DashTokenType::Time => {
                            let scaled =
                                self.get_scaled_time_by_segment_number(number as u64, templ);
                            format_u64_token(scaled.max(0) as u64, token.width)
                        }
                        DashTokenType::Bandwidth => {
                            format_u64_token(self.base.bandwidth, token.width)
                        }
                        DashTokenType::Number => format_u64_token(number as u64, token.width),
                        DashTokenType::Representation => self.base.id.clone(),
                        DashTokenType::Escape => "$".to_string(),
                    };
                    out.replace_range(pos..pos + token.full_length, &replacement);
                    pos += replacement.len();
                    continue;
                }
            }
            let step = out[pos..].chars().next().map_or(1, char::len_utf8);
            pos += step;
        }

        out
    }

    /// Computes scaled playback time for a segment index (`getScaledTimeBySegmentNumber`).
    fn get_scaled_time_by_segment_number(&self, index: u64, templ: &SegmentTemplate) -> Stime {
        if let Some(tl) = templ.inherit_segment_timeline() {
            tl.get_scaled_playback_time_by_element_number(index)
        } else if templ.inherit_duration() != 0 {
            let idx = i64::try_from(index).unwrap_or(i64::MAX);
            templ.inherit_duration().saturating_mul(idx)
        } else {
            0
        }
    }

    /// Returns segment start time in `VlcTick` units for `index` under `templ`.
    pub fn scaled_time_to_vlc_tick(&self, index: u64, templ: &SegmentTemplate) -> VlcTick {
        let scaled = self.get_scaled_time_by_segment_number(index, templ);
        templ.scaled_to_vlc_tick(scaled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stream_format_from_mime() {
        let mut rep = Representation::new(Some("adapt-0".to_string()));
        rep.base.set_mime_type("video/mp4");
        assert_eq!(rep.get_stream_format().kind(), StreamFormatType::Mp4);
        assert_eq!(rep.get_stream_format().to_string(), "MP4");

        rep.base.set_mime_type("AUDIO/AAC");
        assert_eq!(rep.get_stream_format().kind(), StreamFormatType::PackedAac);

        rep.base.set_mime_type("application/ttml+xml");
        assert_eq!(rep.get_stream_format().kind(), StreamFormatType::Ttml);

        rep.base.set_mime_type("application/octet-stream");
        assert_eq!(rep.get_stream_format().kind(), StreamFormatType::Unknown);
    }

    #[test]
    fn test_contextualize_duration_template() {
        let mut rep = Representation::new(None);
        rep.base.id = "v1080p".to_string();
        rep.base.set_bandwidth(5_000_000);

        let mut templ = SegmentTemplate::new("seg-$RepresentationID$-$Bandwidth$-$Number%05d$-$Time$.m4s");
        templ.duration = 2000;
        templ.timescale = 1000;

        let url = rep.contextualize(42, &templ.media, Some(&templ));
        assert_eq!(url, "seg-v1080p-5000000-00042-84000.m4s");
        assert_eq!(rep.scaled_time_to_vlc_tick(42, &templ), vlc_tick_from_sec(84));

        let escaped = rep.contextualize(1, "$$$RepresentationID$$$", Some(&templ));
        assert_eq!(escaped, "$v1080p$");
    }

    #[test]
    fn test_contextualize_segment_timeline() {
        let mut rep = Representation::new(Some("video".to_string()));
        rep.base.id = "720p".to_string();
        rep.base.set_bandwidth(2_500_000);

        let mut tl = SegmentTimeline::new();
        tl.add_element(10, 180_000, 2, 900_000); // numbers 10, 11, 12 at t = 900k, 1080k, 1260k
        tl.add_element(13, 90_000, 0, 0);        // number 13 at t = 1440k

        let mut templ = SegmentTemplate::new("$RepresentationID$/chunk_$Time%07d$.m4s");
        templ.timescale = 90_000;
        templ.segment_timeline = Some(tl);

        assert_eq!(
            rep.contextualize(11, &templ.media, Some(&templ)),
            "720p/chunk_1080000.m4s"
        );
        assert_eq!(
            rep.contextualize(13, &templ.media, Some(&templ)),
            "720p/chunk_1440000.m4s"
        );
        assert_eq!(rep.scaled_time_to_vlc_tick(13, &templ), vlc_tick_from_sec(16));
    }

    #[test]
    fn test_edge_cases_and_validation() {
        let mut rep = Representation::new(None);
        assert!(rep.validate().is_err());

        let templ = SegmentTemplate::new("unchanged/$Time%xyz$/$RepresentationID%04d$.m4s");
        assert_eq!(
            rep.contextualize(3, &templ.media, None),
            "unchanged/$Time%xyz$/$RepresentationID%04d$.m4s"
        );
        assert_eq!(
            rep.contextualize(3, &templ.media, Some(&templ)),
            "unchanged/$Time%xyz$/$RepresentationID%04d$.m4s"
        );

        rep.base.set_bandwidth(128_000);
        assert!(rep.validate().is_ok());

        let mut higher = Representation::new(None);
        higher.base.set_bandwidth(256_000);
        assert_eq!(BaseRepresentation::bw_compare(&rep.base, &higher.base), Ordering::Less);
    }
}
