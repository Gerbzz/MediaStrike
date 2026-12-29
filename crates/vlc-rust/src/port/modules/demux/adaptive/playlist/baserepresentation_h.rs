//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/BaseRepresentation.h`.
//!
//! Upstream provenance:
//! - Original file: `modules/demux/adaptive/playlist/BaseRepresentation.h` (and `BaseRepresentation.cpp` contract)
//! - Upstream copyright: (C) 2010 - 2011 Klagenfurt University
//! - Upstream license: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later
//!
//! Defines `BaseRepresentation` and the supporting playlist, common-attribute, codec-description,
//! and segment-profile types declared or directly referenced by `BaseRepresentation.h` in 100% safe,
//! self-contained Rust.

use std::cmp::Ordering;
use std::fmt;

use crate::prelude::*;

/// Stream container / payload format (`adaptive::StreamFormat::Type`).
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

/// Wrapper for adaptive stream format (`adaptive::StreamFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct StreamFormat {
    format_type: StreamFormatType,
}

impl StreamFormat {
    /// Number of bytes peeked for stream format detection (`StreamFormat::PEEK_SIZE`).
    pub const PEEK_SIZE: usize = 4096;

    pub const fn new(format_type: StreamFormatType) -> Self {
        Self { format_type }
    }

    pub fn from_mime(mime: &str) -> Self {
        let lower = mime.to_ascii_lowercase();
        let ty = if lower.contains("mp2t") || lower.contains("mpegurl") {
            StreamFormatType::Mpeg2Ts
        } else if lower.contains("mp4") {
            StreamFormatType::Mp4
        } else if lower.contains("webm") {
            StreamFormatType::WebM
        } else if lower.contains("ogg") {
            StreamFormatType::Ogg
        } else if lower.contains("vtt") {
            StreamFormatType::WebVtt
        } else if lower.contains("ttml") {
            StreamFormatType::Ttml
        } else if lower.contains("aac") {
            StreamFormatType::PackedAac
        } else if lower.contains("mpeg") || lower.contains("mp3") {
            StreamFormatType::PackedMp3
        } else if lower.contains("ac3") || lower.contains("ac-3") {
            StreamFormatType::PackedAc3
        } else if lower.is_empty() {
            StreamFormatType::Unsupported
        } else {
            StreamFormatType::Unknown
        };
        Self { format_type: ty }
    }

    pub const fn format_type(self) -> StreamFormatType {
        self.format_type
    }

    pub const fn as_str(self) -> &'static str {
        match self.format_type {
            StreamFormatType::Unsupported => "Unsupported",
            StreamFormatType::Mpeg2Ts => "TS",
            StreamFormatType::Mp4 => "MP4",
            StreamFormatType::WebM => "WebM",
            StreamFormatType::Ogg => "Ogg",
            StreamFormatType::WebVtt => "WebVTT",
            StreamFormatType::Ttml => "TTML",
            StreamFormatType::PackedAac => "Packed AAC",
            StreamFormatType::PackedMp3 => "Packed MP3",
            StreamFormatType::PackedAc3 => "Packed AC3",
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

/// Rational timescale (ticks per second) used by adaptive playlists (`Timescale`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Timescale(pub u64);

impl Default for Timescale {
    fn default() -> Self {
        Self(1)
    }
}

impl Timescale {
    pub const fn new(scale: u64) -> Self {
        Self(if scale == 0 { 1 } else { scale })
    }

    pub const fn is_valid(self) -> bool {
        self.0 > 0
    }

    /// Converts a scaled media time (`stime_t`) into `VlcTick` (`CLOCK_FREQ` units).
    pub fn to_time(self, stime: u64) -> VlcTick {
        if self.0 == 0 {
            return 0;
        }
        let ticks = (stime as i128).saturating_mul(CLOCK_FREQ as i128) / (self.0 as i128);
        ticks.clamp(i64::MIN as i128, i64::MAX as i128) as VlcTick
    }

    /// Converts a `VlcTick` into scaled media time (`stime_t`).
    pub fn to_scaled(self, time: VlcTick) -> u64 {
        if self.0 == 0 || time <= 0 {
            return 0;
        }
        let scaled = (time as i128).saturating_mul(self.0 as i128) / (CLOCK_FREQ as i128);
        scaled.clamp(0, u64::MAX as i128) as u64
    }
}

/// Common DASH/adaptive attributes (`adaptive::playlist::CommonAttributesElements`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CommonAttributesElements {
    pub mime_type: String,
    pub width: i32,
    pub height: i32,
    pub aspect_ratio: Option<VlcRational>,
    pub frame_rate: Option<VlcRational>,
    pub sample_rate: Option<VlcRational>,
    parent: Option<Box<CommonAttributesElements>>,
}

impl CommonAttributesElements {
    pub fn new(parent: Option<CommonAttributesElements>) -> Self {
        Self {
            mime_type: String::new(),
            width: -1,
            height: -1,
            aspect_ratio: None,
            frame_rate: None,
            sample_rate: None,
            parent: parent.map(Box::new),
        }
    }

    pub fn mime_type(&self) -> &str {
        if !self.mime_type.is_empty() {
            &self.mime_type
        } else if let Some(ref parent) = self.parent {
            parent.mime_type()
        } else {
            ""
        }
    }

    pub fn set_mime_type(&mut self, mime_type: impl Into<String>) {
        self.mime_type = mime_type.into();
    }

    pub fn width(&self) -> i32 {
        if self.width >= 0 {
            self.width
        } else if let Some(ref parent) = self.parent {
            parent.width()
        } else {
            -1
        }
    }

    pub fn set_width(&mut self, width: i32) {
        self.width = width;
    }

    pub fn height(&self) -> i32 {
        if self.height >= 0 {
            self.height
        } else if let Some(ref parent) = self.parent {
            parent.height()
        } else {
            -1
        }
    }

    pub fn set_height(&mut self, height: i32) {
        self.height = height;
    }

    pub fn aspect_ratio(&self) -> Option<VlcRational> {
        self.aspect_ratio
            .or_else(|| self.parent.as_ref().and_then(|p| p.aspect_ratio()))
    }

    pub fn set_aspect_ratio(&mut self, ratio: Option<VlcRational>) {
        self.aspect_ratio = ratio;
    }

    pub fn frame_rate(&self) -> Option<VlcRational> {
        self.frame_rate
            .or_else(|| self.parent.as_ref().and_then(|p| p.frame_rate()))
    }

    pub fn set_frame_rate(&mut self, rate: Option<VlcRational>) {
        self.frame_rate = rate;
    }

    pub fn sample_rate(&self) -> Option<VlcRational> {
        self.sample_rate
            .or_else(|| self.parent.as_ref().and_then(|p| p.sample_rate()))
    }

    pub fn set_sample_rate(&mut self, rate: Option<VlcRational>) {
        self.sample_rate = rate;
    }

    pub fn set_parent(&mut self, parent: Option<CommonAttributesElements>) {
        self.parent = parent.map(Box::new);
    }
}

/// Elementary stream / codec descriptor (`adaptive::playlist::CodecDescription`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CodecDescription {
    pub codec: String,
    pub description: String,
    pub language: String,
    pub dimensions: Option<(u32, u32)>,
    pub aspect_ratio: Option<VlcRational>,
    pub frame_rate: Option<VlcRational>,
    pub sample_rate: Option<VlcRational>,
    pub channels_count: Option<u32>,
}

impl CodecDescription {
    pub fn new(codec: impl Into<String>) -> Self {
        Self {
            codec: codec.into(),
            ..Self::default()
        }
    }

    pub fn set_dimensions(&mut self, width: u32, height: u32) {
        self.dimensions = Some((width, height));
    }

    pub fn set_description(&mut self, description: impl Into<String>) {
        self.description = description.into();
    }

    pub fn set_language(&mut self, language: impl Into<String>) {
        self.language = language.into();
    }

    pub fn set_aspect_ratio(&mut self, ratio: VlcRational) {
        self.aspect_ratio = Some(ratio);
    }

    pub fn set_frame_rate(&mut self, rate: VlcRational) {
        self.frame_rate = Some(rate);
    }

    pub fn set_sample_rate(&mut self, rate: VlcRational) {
        self.sample_rate = Some(rate);
    }

    pub fn set_channels_count(&mut self, count: u32) {
        self.channels_count = Some(count);
    }
}

/// List of codec descriptions (`adaptive::playlist::CodecDescriptionList`).
pub type CodecDescriptionList = Vec<CodecDescription>;

/// Metadata snapshot of the owning adaptation set (`BaseAdaptationSet *` reference).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BaseAdaptationSetInfo {
    pub id: String,
    pub description: String,
    pub lang: String,
    pub common_attributes: CommonAttributesElements,
}

impl BaseAdaptationSetInfo {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            ..Self::default()
        }
    }

    pub fn lang(&self) -> &str {
        &self.lang
    }
}

/// Shared resources context passed to `run_local_updates` (`adaptive::SharedResources`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SharedResources {
    pub auth_available: bool,
    pub network_available: bool,
}

/// Media playback range returned by `BaseRepresentation::media_playback_range`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MediaPlaybackRange {
    pub begin: VlcTick,
    pub end: VlcTick,
    pub length: VlcTick,
}

/// Single media segment timing entry in scaled timeline/list units.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SegmentEntry {
    pub number: u64,
    pub start_time: u64,
    pub duration: u64,
}

/// Segment timeline (`SegmentTimeline`) used by `SegmentTemplate`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentTimeline {
    pub timescale: Timescale,
    pub elements: Vec<SegmentEntry>,
}

impl SegmentTimeline {
    pub fn min_element_number(&self) -> Option<u64> {
        self.elements.first().map(|e| e.number)
    }

    pub fn max_element_number(&self) -> Option<u64> {
        self.elements.last().map(|e| e.number)
    }

    pub fn total_length(&self) -> u64 {
        self.elements
            .iter()
            .fold(0u64, |acc, e| acc.saturating_add(e.duration))
    }

    pub fn scaled_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(u64, u64)> {
        self.elements
            .iter()
            .find(|e| e.number == number)
            .map(|e| (e.start_time, e.duration))
    }

    pub fn segment_number_by_scaled_time(&self, scaled_time: u64) -> Option<u64> {
        self.elements
            .iter()
            .find(|e| {
                scaled_time >= e.start_time
                    && scaled_time < e.start_time.saturating_add(e.duration)
            })
            .map(|e| e.number)
    }

    pub fn min_ahead_scaled_time(&self, cur_num: u64) -> u64 {
        self.elements
            .iter()
            .filter(|e| e.number >= cur_num)
            .fold(0u64, |acc, e| acc.saturating_add(e.duration))
    }

    pub fn prune_by_segment_number(&mut self, number: u64) {
        self.elements.retain(|e| e.number >= number);
    }
}

/// Segment template (`SegmentTemplate`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentTemplate {
    pub timescale: Timescale,
    pub duration: Option<u64>,
    pub start_number: u64,
    pub media_url: String,
    pub init_url: String,
    pub timeline: Option<SegmentTimeline>,
}

impl SegmentTemplate {
    pub fn total_length_scaled(&self) -> u64 {
        self.timeline
            .as_ref()
            .map_or(0, |tl| tl.total_length())
    }
}

/// Segment list (`SegmentList`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentList {
    pub timescale: Timescale,
    pub segments: Vec<SegmentEntry>,
}

impl SegmentList {
    pub fn total_length(&self) -> u64 {
        self.segments
            .iter()
            .fold(0u64, |acc, e| acc.saturating_add(e.duration))
    }

    pub fn segment_number_by_scaled_time(&self, scaled_time: u64) -> Option<u64> {
        self.segments
            .iter()
            .find(|e| {
                scaled_time >= e.start_time
                    && scaled_time < e.start_time.saturating_add(e.duration)
            })
            .map(|e| e.number)
    }

    pub fn playback_time_duration_by_segment_number(&self, number: u64) -> Option<(u64, u64)> {
        self.segments
            .iter()
            .find(|e| e.number == number)
            .map(|e| (e.start_time, e.duration))
    }

    pub fn min_ahead_scaled_time(&self, cur_num: u64) -> u64 {
        self.segments
            .iter()
            .filter(|e| e.number >= cur_num)
            .fold(0u64, |acc, e| acc.saturating_add(e.duration))
    }

    pub fn prune_by_segment_number(&mut self, number: u64) {
        self.segments.retain(|e| e.number >= number);
    }
}

/// Segment base (`SegmentBase`) with indexed sub-segments.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentBase {
    pub timescale: Timescale,
    pub sub_segments: Vec<SegmentEntry>,
}

impl SegmentBase {
    pub fn segment_number_by_scaled_time(&self, scaled_time: u64) -> Option<u64> {
        self.sub_segments
            .iter()
            .find(|e| {
                scaled_time >= e.start_time
                    && scaled_time < e.start_time.saturating_add(e.duration)
            })
            .map(|e| e.number)
    }

    pub fn playback_time_duration_by_segment_number(&self, number: u64) -> Option<(u64, u64)> {
        self.sub_segments
            .iter()
            .find(|e| e.number == number)
            .map(|e| (e.start_time, e.duration))
    }

    pub fn min_ahead_scaled_time(&self, cur_num: u64) -> u64 {
        self.sub_segments
            .iter()
            .filter(|e| e.number >= cur_num)
            .fold(0u64, |acc, e| acc.saturating_add(e.duration))
    }

    pub fn prune_by_segment_number(&mut self, number: u64) {
        self.sub_segments.retain(|e| e.number >= number);
    }
}

/// Active segment addressing profile inherited/attached on `SegmentInformation`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum SegmentProfile {
    #[default]
    None,
    Template(SegmentTemplate),
    List(SegmentList),
    Base(SegmentBase),
}

/// Common segment elements and inheritance (`adaptive::playlist::SegmentInformation`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentInformation {
    pub id: String,
    pub period_start: VlcTick,
    pub period_duration: VlcTick,
    pub time_shift_buffer_depth: VlcTick,
    pub timescale: Timescale,
    pub profile: SegmentProfile,
    pub base_url: Option<String>,
}

impl SegmentInformation {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            period_start: VLC_TICK_INVALID,
            period_duration: 0,
            time_shift_buffer_depth: 0,
            timescale: Timescale::default(),
            profile: SegmentProfile::None,
            base_url: None,
        }
    }

    pub fn active_timescale(&self) -> Timescale {
        match &self.profile {
            SegmentProfile::Template(tmpl) => tmpl.timescale,
            SegmentProfile::List(list) => list.timescale,
            SegmentProfile::Base(base) => {
                if base.timescale.is_valid() {
                    base.timescale
                } else {
                    self.timescale
                }
            }
            SegmentProfile::None => self.timescale,
        }
    }

    pub fn prune_by_segment_number(&mut self, number: u64) {
        match &mut self.profile {
            SegmentProfile::Template(tmpl) => {
                if let Some(ref mut tl) = tmpl.timeline {
                    tl.prune_by_segment_number(number);
                }
            }
            SegmentProfile::List(list) => list.prune_by_segment_number(number),
            SegmentProfile::Base(base) => base.prune_by_segment_number(number),
            SegmentProfile::None => {}
        }
    }

    pub fn segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        let ts = self.active_timescale();
        let scaled = ts.to_scaled(time);
        match &self.profile {
            SegmentProfile::Template(tmpl) => {
                if let Some(ref tl) = tmpl.timeline {
                    tl.segment_number_by_scaled_time(scaled)
                } else if let Some(dur) = tmpl.duration {
                    if dur == 0 {
                        None
                    } else {
                        Some(tmpl.start_number.saturating_add(scaled / dur))
                    }
                } else {
                    None
                }
            }
            SegmentProfile::List(list) => list.segment_number_by_scaled_time(scaled),
            SegmentProfile::Base(base) => base.segment_number_by_scaled_time(scaled),
            SegmentProfile::None => None,
        }
    }

    pub fn playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)> {
        if number == u64::MAX {
            return None;
        }
        let ts = self.active_timescale();
        let (start_scaled, dur_scaled) = match &self.profile {
            SegmentProfile::Template(tmpl) => {
                if let Some(ref tl) = tmpl.timeline {
                    tl.scaled_playback_time_duration_by_segment_number(number)?
                } else if let Some(dur) = tmpl.duration {
                    if number < tmpl.start_number {
                        return None;
                    }
                    let idx = number - tmpl.start_number;
                    (idx.saturating_mul(dur), dur)
                } else {
                    return None;
                }
            }
            SegmentProfile::List(list) => list.playback_time_duration_by_segment_number(number)?,
            SegmentProfile::Base(base) => base.playback_time_duration_by_segment_number(number)?,
            SegmentProfile::None => return None,
        };
        Some((ts.to_time(start_scaled), ts.to_time(dur_scaled)))
    }

    pub fn min_ahead_time(&self, cur_num: u64) -> VlcTick {
        let ts = self.active_timescale();
        match &self.profile {
            SegmentProfile::Template(tmpl) => {
                if let Some(ref tl) = tmpl.timeline {
                    ts.to_time(tl.min_ahead_scaled_time(cur_num))
                } else {
                    0
                }
            }
            SegmentProfile::List(list) => ts.to_time(list.min_ahead_scaled_time(cur_num)),
            SegmentProfile::Base(base) => ts.to_time(base.min_ahead_scaled_time(cur_num)),
            SegmentProfile::None => 0,
        }
    }
}

/// Virtual behavior contract mirroring `BaseRepresentation` virtual methods in C++.
pub trait RepresentationBehavior {
    fn stream_format(&self) -> StreamFormat;
    fn min_ahead_time(&self, cur_num: u64) -> VlcTick;
    fn needs_update(&self, number: u64) -> bool;
    fn needs_index(&self) -> bool;
    fn run_local_updates(&mut self, resources: &mut SharedResources) -> bool;
    fn schedule_next_update(&mut self, number: u64, force: bool);
    fn can_no_longer_update(&self) -> bool;
    fn contextualize(
        &self,
        number: usize,
        component: &str,
        template: Option<&SegmentTemplate>,
    ) -> String;
    fn translate_segment_number(
        &self,
        number: u64,
        from: Option<&BaseRepresentation>,
    ) -> u64;
    fn prune_by_playback_time(&mut self, time: VlcTick);
    fn debug_str(&self, indent: usize) -> String;
    fn make_codec_description(&self, codec: &str) -> CodecDescription;
    fn validate_codec(&self, codec: &str) -> bool;
}

/// Base representation of a media stream variant (`adaptive::playlist::BaseRepresentation`).
///
/// Corresponds to C++ `BaseRepresentation : public CommonAttributesElements, public SegmentInformation`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BaseRepresentation {
    pub common_attributes: CommonAttributesElements,
    pub segment_info: SegmentInformation,
    pub adaptation_set: Option<BaseAdaptationSetInfo>,
    pub bandwidth: u64,
    pub codecs: Vec<String>,
    pub stream_format: StreamFormat,
}

impl BaseRepresentation {
    /// Constructs a `BaseRepresentation` without an attached `BaseAdaptationSet`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Constructs a `BaseRepresentation` attached to a `BaseAdaptationSetInfo`,
    /// inheriting common attributes from it.
    pub fn with_adaptation_set(adaptation_set: BaseAdaptationSetInfo) -> Self {
        let common_attributes =
            CommonAttributesElements::new(Some(adaptation_set.common_attributes.clone()));
        Self {
            common_attributes,
            segment_info: SegmentInformation::default(),
            adaptation_set: Some(adaptation_set),
            bandwidth: 0,
            codecs: Vec::new(),
            stream_format: StreamFormat::default(),
        }
    }

    /// Returns the stream format (`getStreamFormat()`).
    pub fn stream_format(&self) -> StreamFormat {
        self.stream_format
    }

    /// Sets the stream format for this representation.
    pub fn set_stream_format(&mut self, format: StreamFormat) {
        self.stream_format = format;
    }

    /// Returns an immutable reference to the parent adaptation set metadata (`getAdaptationSet()`).
    pub fn adaptation_set(&self) -> Option<&BaseAdaptationSetInfo> {
        self.adaptation_set.as_ref()
    }

    /// Returns a mutable reference to the parent adaptation set metadata (`getAdaptationSet()`).
    pub fn adaptation_set_mut(&mut self) -> Option<&mut BaseAdaptationSetInfo> {
        self.adaptation_set.as_mut()
    }

    /// Attaches or replaces the parent adaptation set metadata and refreshes inherited attributes.
    pub fn set_adaptation_set(&mut self, adaptation_set: Option<BaseAdaptationSetInfo>) {
        let parent_attrs = adaptation_set
            .as_ref()
            .map(|a| a.common_attributes.clone());
        self.common_attributes.set_parent(parent_attrs);
        self.adaptation_set = adaptation_set;
    }

    /// Returns the required bitrate in bits per second (`getBandwidth()`).
    pub fn bandwidth(&self) -> u64 {
        self.bandwidth
    }

    /// Sets the bitrate in bits per second (`setBandwidth()`).
    pub fn set_bandwidth(&mut self, bandwidth: u64) {
        self.bandwidth = bandwidth;
    }

    /// Returns the list of codec strings (`getCodecs()`).
    pub fn codecs(&self) -> &[String] {
        &self.codecs
    }

    /// Tokenizes a comma-separated codec string and appends each token (`addCodecs()`).
    pub fn add_codecs(&mut self, codecs_csv: &str) {
        for token in codecs_csv.split(',') {
            self.codecs.push(token.to_string());
        }
    }

    /// Builds `CodecDescriptionList` entries (`getCodecsDesc()`), synthesizing `"stpp"`/`"wvtt"`
    /// when `codecs` is empty for TTML/WebVTT stream formats and attaching adaptation set metadata
    /// and dimensions when positive.
    pub fn codecs_desc(&self) -> CodecDescriptionList {
        let mut effective_codecs = self.codecs.clone();
        if effective_codecs.is_empty() {
            match self.stream_format().format_type() {
                StreamFormatType::Ttml => effective_codecs.insert(0, "stpp".to_string()),
                StreamFormatType::WebVtt => effective_codecs.insert(0, "wvtt".to_string()),
                _ => {}
            }
        }

        let mut list = Vec::with_capacity(effective_codecs.len());
        let width = self.common_attributes.width();
        let height = self.common_attributes.height();

        for codec in &effective_codecs {
            let mut dsc = self.make_codec_description(codec);
            if let Some(ref aset) = self.adaptation_set {
                dsc.set_description(aset.description.clone());
                dsc.set_language(aset.lang.clone());
            }
            if width > 0 && height > 0 {
                dsc.set_dimensions(width as u32, height as u32);
            }
            list.push(dsc);
        }
        list
    }

    /// Prunes buffered segments prior to `time` (`pruneByPlaybackTime()`).
    pub fn prune_by_playback_time(&mut self, time: VlcTick) {
        if let Some(num) = self.segment_number_by_time(time) {
            self.segment_info.prune_by_segment_number(num);
        }
    }

    /// Returns minimum buffered lookahead time from segment `cur_num` (`getMinAheadTime()`).
    pub fn min_ahead_time(&self, cur_num: u64) -> VlcTick {
        self.segment_info.min_ahead_time(cur_num)
    }

    /// Returns whether the representation needs playlist update at `number` (`needsUpdate()`).
    pub fn needs_update(&self, _number: u64) -> bool {
        false
    }

    /// Returns whether an index segment must be fetched (`needsIndex()`).
    pub fn needs_index(&self) -> bool {
        matches!(
            &self.segment_info.profile,
            SegmentProfile::Base(base) if base.sub_segments.is_empty()
        )
    }

    /// Executes local playlist/segment updates (`runLocalUpdates()`).
    pub fn run_local_updates(&mut self, _resources: &mut SharedResources) -> bool {
        false
    }

    /// Schedules the next manifest update (`scheduleNextUpdate()`).
    pub fn schedule_next_update(&mut self, _number: u64, _force: bool) {}

    /// Returns whether the representation can no longer be updated (`canNoLongerUpdate()`).
    pub fn can_no_longer_update(&self) -> bool {
        false
    }

    /// Formats the debug representation string (`debug()`).
    pub fn debug_str(&self, indent: usize) -> String {
        let mut text = " ".repeat(indent);
        text.push_str("Representation ");
        text.push_str(&self.segment_info.id);
        if !self.codecs.is_empty() {
            text.push_str(" [");
            text.push_str(&self.codecs.join(","));
            text.push(']');
        }
        text
    }

    /// Contextualizes a segment template component string (`contextualize()`).
    pub fn contextualize(
        &self,
        _number: usize,
        component: &str,
        _template: Option<&SegmentTemplate>,
    ) -> String {
        component.to_string()
    }

    /// Bandwidth comparator matching `BaseRepresentation::bwCompare(a, b)` (`a.bandwidth < b.bandwidth`).
    pub fn bw_compare(a: &BaseRepresentation, b: &BaseRepresentation) -> bool {
        a.bandwidth() < b.bandwidth()
    }

    /// Ordering helper suitable for `slice::sort_by` on `BaseRepresentation`.
    pub fn cmp_by_bandwidth(a: &BaseRepresentation, b: &BaseRepresentation) -> Ordering {
        a.bandwidth().cmp(&b.bandwidth())
    }

    /// Translates a segment number from another representation (`translateSegmentNumber()`).
    pub fn translate_segment_number(
        &self,
        num: u64,
        _from: Option<&BaseRepresentation>,
    ) -> u64 {
        num
    }

    /// Resolves the segment number covering `time` (`getSegmentNumberByTime()`).
    pub fn segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        self.segment_info.segment_number_by_time(time)
    }

    /// Resolves `(playback_time, duration)` for segment `number`
    /// (`getPlaybackTimeDurationBySegmentNumber()`).
    pub fn playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)> {
        self.segment_info
            .playback_time_duration_by_segment_number(number)
    }

    /// Computes the overall media playback range (`getMediaPlaybackRange()`).
    pub fn media_playback_range(&self) -> Option<MediaPlaybackRange> {
        match &self.segment_info.profile {
            SegmentProfile::Template(tmpl) => {
                if let Some(ref timeline) = tmpl.timeline {
                    let min_num = timeline.min_element_number()?;
                    let max_num = timeline.max_element_number()?;
                    let (start_time, _) =
                        timeline.scaled_playback_time_duration_by_segment_number(min_num)?;
                    let (end_time, end_dur) =
                        timeline.scaled_playback_time_duration_by_segment_number(max_num)?;
                    let begin = tmpl.timescale.to_time(start_time);
                    let end = tmpl.timescale.to_time(end_time.saturating_add(end_dur));
                    let length = tmpl.timescale.to_time(timeline.total_length());
                    return Some(MediaPlaybackRange { begin, end, length });
                } else if tmpl.duration.is_some() {
                    let depth = self.segment_info.time_shift_buffer_depth;
                    return Some(MediaPlaybackRange {
                        begin: -depth,
                        end: 0,
                        length: depth,
                    });
                }
            }
            SegmentProfile::List(list) if !list.segments.is_empty() => {
                let front = list.segments.first()?;
                let back = list.segments.last()?;
                let begin = list.timescale.to_time(front.start_time);
                let end = list
                    .timescale
                    .to_time(back.start_time.saturating_add(back.duration));
                let length = list.timescale.to_time(list.total_length());
                return Some(MediaPlaybackRange { begin, end, length });
            }
            SegmentProfile::Base(base) if !base.sub_segments.is_empty() => {
                let front = base.sub_segments.first()?;
                let back = base.sub_segments.last()?;
                let ts = self.segment_info.active_timescale();
                let begin = ts.to_time(front.start_time);
                let end = ts.to_time(back.start_time.saturating_add(back.duration));
                return Some(MediaPlaybackRange {
                    begin,
                    end,
                    length: 0,
                });
            }
            _ => {}
        }
        None
    }

    /// Protected factory helper (`makeCodecDescription()`).
    pub fn make_codec_description(&self, codec: &str) -> CodecDescription {
        CodecDescription::new(codec)
    }

    /// Protected codec validation hook (`validateCodec()`).
    pub fn validate_codec(&self, _codec: &str) -> bool {
        true
    }
}

impl RepresentationBehavior for BaseRepresentation {
    fn stream_format(&self) -> StreamFormat {
        self.stream_format()
    }

    fn min_ahead_time(&self, cur_num: u64) -> VlcTick {
        self.min_ahead_time(cur_num)
    }

    fn needs_update(&self, number: u64) -> bool {
        self.needs_update(number)
    }

    fn needs_index(&self) -> bool {
        self.needs_index()
    }

    fn run_local_updates(&mut self, resources: &mut SharedResources) -> bool {
        self.run_local_updates(resources)
    }

    fn schedule_next_update(&mut self, number: u64, force: bool) {
        self.schedule_next_update(number, force);
    }

    fn can_no_longer_update(&self) -> bool {
        self.can_no_longer_update()
    }

    fn contextualize(
        &self,
        number: usize,
        component: &str,
        template: Option<&SegmentTemplate>,
    ) -> String {
        self.contextualize(number, component, template)
    }

    fn translate_segment_number(
        &self,
        number: u64,
        from: Option<&BaseRepresentation>,
    ) -> u64 {
        self.translate_segment_number(number, from)
    }

    fn prune_by_playback_time(&mut self, time: VlcTick) {
        self.prune_by_playback_time(time);
    }

    fn debug_str(&self, indent: usize) -> String {
        self.debug_str(indent)
    }

    fn make_codec_description(&self, codec: &str) -> CodecDescription {
        self.make_codec_description(codec)
    }

    fn validate_codec(&self, codec: &str) -> bool {
        self.validate_codec(codec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codecs_and_subtitle_fallback_descriptions() {
        let mut aset = BaseAdaptationSetInfo::new("sub-en");
        aset.description = "English Subtitles".to_string();
        aset.lang = "en".to_string();
        aset.common_attributes.set_width(1920);
        aset.common_attributes.set_height(1080);

        let mut rep = BaseRepresentation::with_adaptation_set(aset);
        rep.set_stream_format(StreamFormat::new(StreamFormatType::WebVtt));
        let descs = rep.codecs_desc();
        assert_eq!(descs.len(), 1);
        assert_eq!(descs[0].codec, "wvtt");
        assert_eq!(descs[0].description, "English Subtitles");
        assert_eq!(descs[0].language, "en");
        assert_eq!(descs[0].dimensions, Some((1920, 1080)));

        rep.add_codecs("avc1.640028,mp4a.40.2");
        assert_eq!(
            rep.codecs(),
            &["avc1.640028".to_string(), "mp4a.40.2".to_string()]
        );
        let explicit = rep.codecs_desc();
        assert_eq!(explicit.len(), 2);
        assert_eq!(explicit[0].codec, "avc1.640028");
        assert_eq!(explicit[1].codec, "mp4a.40.2");
    }

    #[test]
    fn bandwidth_comparison_and_defaults() {
        let mut low = BaseRepresentation::new();
        low.set_bandwidth(500_000);
        let mut high = BaseRepresentation::new();
        high.set_bandwidth(2_500_000);

        assert!(BaseRepresentation::bw_compare(&low, &high));
        assert!(!BaseRepresentation::bw_compare(&high, &low));
        assert_eq!(
            BaseRepresentation::cmp_by_bandwidth(&low, &high),
            Ordering::Less
        );
        assert_eq!(low.contextualize(3, "seg_3.m4s", None), "seg_3.m4s");
        assert_eq!(low.translate_segment_number(42, Some(&high)), 42);
        assert!(low.validate_codec("avc1"));
        assert!(!low.needs_update(1));
        assert!(!low.can_no_longer_update());
    }

    #[test]
    fn segment_timeline_range_lookup_and_pruning() {
        let mut rep = BaseRepresentation::new();
        rep.segment_info.id = "rep-720p".to_string();
        rep.segment_info.profile = SegmentProfile::Template(SegmentTemplate {
            timescale: Timescale::new(1000),
            duration: None,
            start_number: 10,
            media_url: "chunk_$Number$.m4s".to_string(),
            init_url: "init.mp4".to_string(),
            timeline: Some(SegmentTimeline {
                timescale: Timescale::new(1000),
                elements: vec![
                    SegmentEntry {
                        number: 10,
                        start_time: 0,
                        duration: 2000,
                    },
                    SegmentEntry {
                        number: 11,
                        start_time: 2000,
                        duration: 2000,
                    },
                    SegmentEntry {
                        number: 12,
                        start_time: 4000,
                        duration: 2000,
                    },
                ],
            }),
        });

        let range = rep.media_playback_range().expect("range should exist");
        assert_eq!(range.begin, 0);
        assert_eq!(range.end, vlc_tick_from_sec(6));
        assert_eq!(range.length, vlc_tick_from_sec(6));

        assert_eq!(
            rep.segment_number_by_time(vlc_tick_from_ms(2500)),
            Some(11)
        );
        assert_eq!(
            rep.playback_time_duration_by_segment_number(11),
            Some((vlc_tick_from_sec(2), vlc_tick_from_sec(2)))
        );
        assert_eq!(
            rep.playback_time_duration_by_segment_number(u64::MAX),
            None
        );
        assert_eq!(rep.min_ahead_time(11), vlc_tick_from_sec(4));

        rep.prune_by_playback_time(vlc_tick_from_ms(2500));
        assert_eq!(rep.segment_number_by_time(vlc_tick_from_ms(500)), None);
        assert_eq!(
            rep.segment_number_by_time(vlc_tick_from_ms(2500)),
            Some(11)
        );
        assert_eq!(rep.debug_str(2), "  Representation rep-720p");
    }

    #[test]
    fn segment_base_needs_index_and_timeshift_range() {
        let mut rep = BaseRepresentation::new();
        rep.segment_info.profile = SegmentProfile::Base(SegmentBase {
            timescale: Timescale::new(1000),
            sub_segments: Vec::new(),
        });
        assert!(rep.needs_index());
        assert_eq!(rep.media_playback_range(), None);

        rep.segment_info.time_shift_buffer_depth = vlc_tick_from_sec(30);
        rep.segment_info.profile = SegmentProfile::Template(SegmentTemplate {
            timescale: Timescale::new(1),
            duration: Some(4),
            start_number: 1,
            media_url: String::new(),
            init_url: String::new(),
            timeline: None,
        });
        assert!(!rep.needs_index());
        assert_eq!(
            rep.media_playback_range(),
            Some(MediaPlaybackRange {
                begin: -vlc_tick_from_sec(30),
                end: 0,
                length: vlc_tick_from_sec(30),
            })
        );
    }
}
