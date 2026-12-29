//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/BaseRepresentation.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/playlist/BaseRepresentation.cpp` (and `BaseRepresentation.h`)
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;
use std::cmp::Ordering;

/// Scaled media timeline timestamp (`adaptive::stime_t`).
pub type ScaledTime = i64;

/// Adaptive playlist timescale (`adaptive::Timescale`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Timescale(pub u64);

impl Timescale {
    pub const fn new(scale: u64) -> Self {
        Self(scale)
    }

    pub const fn scale(self) -> u64 {
        self.0
    }

    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }

    /// Converts a scaled time `t` into a microsecond [`VlcTick`].
    pub const fn to_time(self, t: ScaledTime) -> VlcTick {
        if self.0 == 0 {
            return 0;
        }
        let scale = self.0 as i128;
        let t128 = t as i128;
        let v = t128 / scale;
        let r = t128 % scale;
        (v * (CLOCK_FREQ as i128) + (r * (CLOCK_FREQ as i128)) / scale) as VlcTick
    }

    /// Converts a [`VlcTick`] into a scaled time in this timescale.
    pub const fn to_scaled(self, t: VlcTick) -> ScaledTime {
        let scale = self.0 as i128;
        let t128 = t as i128;
        let freq = CLOCK_FREQ as i128;
        let v = t128 / freq;
        let r = t128 % freq;
        (v * scale + (r * scale) / freq) as ScaledTime
    }
}

/// Container/stream format enumeration (`adaptive::StreamFormat::Type`).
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
    pub format_type: StreamFormatType,
}

impl StreamFormat {
    pub const PEEK_SIZE: usize = 4096;

    pub const fn new(format_type: StreamFormatType) -> Self {
        Self { format_type }
    }

    pub const fn kind(self) -> StreamFormatType {
        self.format_type
    }
}

/// Codec description metadata (`adaptive::playlist::CodecDescription`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CodecDescription {
    pub codec: String,
    pub description: String,
    pub language: String,
    pub width: u32,
    pub height: u32,
}

impl CodecDescription {
    pub fn new(codec: impl Into<String>) -> Self {
        Self {
            codec: codec.into(),
            ..Self::default()
        }
    }

    pub fn set_description(&mut self, description: impl Into<String>) {
        self.description = description.into();
    }

    pub fn set_language(&mut self, language: impl Into<String>) {
        self.language = language.into();
    }

    pub fn set_dimensions(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
    }
}

/// Media playback range returned by [`BaseRepresentation::get_media_playback_range`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PlaybackRange {
    pub begin: VlcTick,
    pub end: VlcTick,
    pub length: VlcTick,
}

/// Segment start time and duration in scaled units (`Segment` / `ISegment`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SegmentTiming {
    pub start_time: ScaledTime,
    pub duration: ScaledTime,
}

impl SegmentTiming {
    pub const fn new(start_time: ScaledTime, duration: ScaledTime) -> Self {
        Self {
            start_time,
            duration,
        }
    }
}

/// Entry inside a [`SegmentTimeline`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TimelineElement {
    pub number: u64,
    pub t: ScaledTime,
    pub d: ScaledTime,
    pub r: u64,
}

impl TimelineElement {
    pub const fn new(number: u64, d: ScaledTime, r: u64, t: ScaledTime) -> Self {
        Self { number, t, d, r }
    }
}

/// DASH `SegmentTimeline` representation (`adaptive::playlist::SegmentTimeline`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentTimeline {
    elements: Vec<TimelineElement>,
    total_length: ScaledTime,
}

impl SegmentTimeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_element(&mut self, number: u64, d: ScaledTime, r: u64, t: ScaledTime) {
        let start_t = if t == 0 && !self.elements.is_empty() {
            let last = self.elements.last().expect("non-empty elements");
            last.t.saturating_add(
                last.d
                    .saturating_mul((last.r.saturating_add(1)) as ScaledTime),
            )
        } else {
            t
        };
        let elem = TimelineElement::new(number, d, r, start_t);
        self.total_length = self
            .total_length
            .saturating_add(d.saturating_mul((r.saturating_add(1)) as ScaledTime));
        self.elements.push(elem);
    }

    pub fn elements(&self) -> &[TimelineElement] {
        &self.elements
    }

    pub fn min_element_number(&self) -> u64 {
        self.elements.first().map_or(0, |e| e.number)
    }

    pub fn max_element_number(&self) -> u64 {
        self.elements
            .last()
            .map_or(0, |e| e.number.saturating_add(e.r))
    }

    pub const fn get_total_length(&self) -> ScaledTime {
        self.total_length
    }

    pub fn get_scaled_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(ScaledTime, ScaledTime)> {
        for elem in &self.elements {
            let end_num = elem.number.saturating_add(elem.r);
            if number >= elem.number && number <= end_num {
                let offset = (number - elem.number) as ScaledTime;
                let time = elem.t.saturating_add(offset.saturating_mul(elem.d));
                return Some((time, elem.d));
            }
        }
        None
    }

    pub fn get_element_number_by_scaled_playback_time(&self, t: ScaledTime) -> Option<u64> {
        for elem in &self.elements {
            let span = elem
                .d
                .saturating_mul((elem.r.saturating_add(1)) as ScaledTime);
            let end_t = elem.t.saturating_add(span);
            if t >= elem.t && t < end_t && elem.d > 0 {
                let idx = ((t - elem.t) / elem.d) as u64;
                return Some(elem.number.saturating_add(idx.min(elem.r)));
            }
        }
        None
    }

    pub fn prune_by_sequence_number(&mut self, seq: u64) -> usize {
        let mut removed = 0usize;
        let mut kept = Vec::with_capacity(self.elements.len());
        for mut elem in self.elements.drain(..) {
            let end_num = elem.number.saturating_add(elem.r);
            if end_num < seq {
                self.total_length = self.total_length.saturating_sub(
                    elem.d
                        .saturating_mul((elem.r.saturating_add(1)) as ScaledTime),
                );
                removed += (elem.r as usize).saturating_add(1);
            } else if elem.number < seq {
                let drop_count = seq - elem.number;
                elem.number = seq;
                elem.r = elem.r.saturating_sub(drop_count);
                let dropped_time = elem.d.saturating_mul(drop_count as ScaledTime);
                elem.t = elem.t.saturating_add(dropped_time);
                self.total_length = self.total_length.saturating_sub(dropped_time);
                removed += drop_count as usize;
                kept.push(elem);
            } else {
                kept.push(elem);
            }
        }
        self.elements = kept;
        removed
    }

    pub fn debug_lines(&self, indent: usize) -> Vec<String> {
        let prefix = " ".repeat(indent);
        self.elements
            .iter()
            .map(|e| format!("{prefix}SegmentTimeline #{} t={} d={} r={}", e.number, e.t, e.d, e.r))
            .collect()
    }
}

/// DASH `SegmentTemplate` (`adaptive::playlist::SegmentTemplate`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentTemplate {
    pub timescale: Option<Timescale>,
    pub inherited_timescale: Timescale,
    pub duration: Option<ScaledTime>,
    pub inherited_duration: ScaledTime,
    pub start_number: u64,
    pub timeline: Option<SegmentTimeline>,
    pub min_ahead_time: VlcTick,
}

impl Default for SegmentTemplate {
    fn default() -> Self {
        Self {
            timescale: None,
            inherited_timescale: Timescale::new(1),
            duration: None,
            inherited_duration: 0,
            start_number: 1,
            timeline: None,
            min_ahead_time: 0,
        }
    }
}

impl SegmentTemplate {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn inherit_timescale(&self) -> Timescale {
        self.timescale.unwrap_or(self.inherited_timescale)
    }

    pub fn inherit_duration(&self) -> ScaledTime {
        self.duration.unwrap_or(self.inherited_duration)
    }

    pub fn inherit_segment_timeline(&self) -> Option<&SegmentTimeline> {
        self.timeline.as_ref()
    }

    pub fn get_min_ahead_time(&self, curnum: u64) -> VlcTick {
        if let Some(timeline) = &self.timeline {
            let max_num = timeline.max_element_number();
            if curnum >= max_num {
                return 0;
            }
            let ts = self.inherit_timescale();
            let mut ahead: ScaledTime = 0;
            for n in (curnum.saturating_add(1))..=max_num {
                if let Some((_, d)) =
                    timeline.get_scaled_playback_time_duration_by_segment_number(n)
                {
                    ahead = ahead.saturating_add(d);
                }
            }
            return ts.to_time(ahead);
        }
        self.min_ahead_time
    }

    pub fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        let ts = self.inherit_timescale();
        if let Some(timeline) = &self.timeline {
            let scaled = ts.to_scaled(time);
            return timeline.get_element_number_by_scaled_playback_time(scaled);
        }
        let dur = self.inherit_duration();
        if dur <= 0 || time < 0 {
            return None;
        }
        let scaled = ts.to_scaled(time);
        Some(self.start_number.saturating_add((scaled / dur) as u64))
    }

    pub fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)> {
        let ts = self.inherit_timescale();
        if let Some(timeline) = &self.timeline {
            let (st, sd) = timeline.get_scaled_playback_time_duration_by_segment_number(number)?;
            return Some((ts.to_time(st), ts.to_time(sd)));
        }
        let dur = self.inherit_duration();
        if dur <= 0 || number < self.start_number {
            return None;
        }
        let idx = (number - self.start_number) as ScaledTime;
        Some((ts.to_time(idx.saturating_mul(dur)), ts.to_time(dur)))
    }

    pub fn prune_by_sequence_number(&mut self, num: u64) -> usize {
        if let Some(timeline) = &mut self.timeline {
            timeline.prune_by_sequence_number(num)
        } else {
            0
        }
    }

    pub fn debug_lines(&self, indent: usize) -> Vec<String> {
        let prefix = " ".repeat(indent);
        let mut lines = vec![format!(
            "{prefix}SegmentTemplate start={} duration={}",
            self.start_number,
            self.inherit_duration()
        )];
        if let Some(timeline) = &self.timeline {
            lines.extend(timeline.debug_lines(indent + 1));
        }
        lines
    }
}

/// DASH `SegmentList` (`adaptive::playlist::SegmentList`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentList {
    pub timescale: Option<Timescale>,
    pub inherited_timescale: Timescale,
    pub segments: Vec<SegmentTiming>,
    pub start_number: u64,
    pub total_length: ScaledTime,
}

impl Default for SegmentList {
    fn default() -> Self {
        Self {
            timescale: None,
            inherited_timescale: Timescale::new(1),
            segments: Vec::new(),
            start_number: 1,
            total_length: 0,
        }
    }
}

impl SegmentList {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn inherit_timescale(&self) -> Timescale {
        self.timescale.unwrap_or(self.inherited_timescale)
    }

    pub fn get_segments(&self) -> &[SegmentTiming] {
        &self.segments
    }

    pub fn add_segment(&mut self, seg: SegmentTiming) {
        self.total_length = self.total_length.saturating_add(seg.duration);
        self.segments.push(seg);
    }

    pub const fn get_total_length(&self) -> ScaledTime {
        self.total_length
    }

    pub fn prune_by_segment_number(&mut self, num: u64) {
        if num <= self.start_number {
            return;
        }
        let drop_count = (num - self.start_number) as usize;
        let actual_drop = drop_count.min(self.segments.len());
        for seg in self.segments.drain(..actual_drop) {
            self.total_length = self.total_length.saturating_sub(seg.duration);
        }
        self.start_number = self.start_number.saturating_add(actual_drop as u64);
    }

    pub fn get_min_ahead_time(&self, curnum: u64) -> VlcTick {
        let ts = self.inherit_timescale();
        let start_idx = curnum.saturating_sub(self.start_number) as usize;
        if start_idx + 1 >= self.segments.len() {
            return 0;
        }
        let ahead: ScaledTime = self.segments[start_idx + 1..]
            .iter()
            .fold(0, |acc, s| acc.saturating_add(s.duration));
        ts.to_time(ahead)
    }

    pub fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        let scaled = self.inherit_timescale().to_scaled(time);
        for (idx, seg) in self.segments.iter().enumerate() {
            let end = seg.start_time.saturating_add(seg.duration);
            if scaled >= seg.start_time && scaled < end {
                return Some(self.start_number.saturating_add(idx as u64));
            }
        }
        None
    }

    pub fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)> {
        if number < self.start_number {
            return None;
        }
        let idx = (number - self.start_number) as usize;
        let seg = self.segments.get(idx)?;
        let ts = self.inherit_timescale();
        Some((ts.to_time(seg.start_time), ts.to_time(seg.duration)))
    }

    pub fn debug_lines(&self, indent: usize) -> Vec<String> {
        let prefix = " ".repeat(indent);
        vec![format!(
            "{prefix}SegmentList count={} start={}",
            self.segments.len(),
            self.start_number
        )]
    }
}

/// DASH `SegmentBase` (`adaptive::playlist::SegmentBase`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentBase {
    pub timescale: Timescale,
    pub sub_segments: Vec<SegmentTiming>,
}

impl Default for SegmentBase {
    fn default() -> Self {
        Self {
            timescale: Timescale::new(1),
            sub_segments: Vec::new(),
        }
    }
}

impl SegmentBase {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn sub_segments(&self) -> &[SegmentTiming] {
        &self.sub_segments
    }

    pub fn add_sub_segment(&mut self, seg: SegmentTiming) {
        self.sub_segments.push(seg);
    }

    pub fn get_min_ahead_time(&self, curnum: u64) -> VlcTick {
        let idx = curnum as usize;
        if idx + 1 >= self.sub_segments.len() {
            return 0;
        }
        let ahead: ScaledTime = self.sub_segments[idx + 1..]
            .iter()
            .fold(0, |acc, s| acc.saturating_add(s.duration));
        self.timescale.to_time(ahead)
    }

    pub fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        let scaled = self.timescale.to_scaled(time);
        for (idx, seg) in self.sub_segments.iter().enumerate() {
            let end = seg.start_time.saturating_add(seg.duration);
            if scaled >= seg.start_time && scaled < end {
                return Some(idx as u64);
            }
        }
        None
    }

    pub fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)> {
        let seg = self.sub_segments.get(number as usize)?;
        Some((
            self.timescale.to_time(seg.start_time),
            self.timescale.to_time(seg.duration),
        ))
    }

    pub fn debug_lines(&self, indent: usize) -> Vec<String> {
        let prefix = " ".repeat(indent);
        vec![format!(
            "{prefix}SegmentBase subsegments={}",
            self.sub_segments.len()
        )]
    }
}

/// Borrowed view of an inherited or local segment profile (`AbstractSegmentBaseType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SegmentProfileRef<'a> {
    Template(&'a SegmentTemplate),
    List(&'a SegmentList),
    Base(&'a SegmentBase),
}

impl<'a> SegmentProfileRef<'a> {
    pub fn get_min_ahead_time(self, curnum: u64) -> VlcTick {
        match self {
            Self::Template(t) => t.get_min_ahead_time(curnum),
            Self::List(l) => l.get_min_ahead_time(curnum),
            Self::Base(b) => b.get_min_ahead_time(curnum),
        }
    }

    pub fn get_segment_number_by_time(self, time: VlcTick) -> Option<u64> {
        match self {
            Self::Template(t) => t.get_segment_number_by_time(time),
            Self::List(l) => l.get_segment_number_by_time(time),
            Self::Base(b) => b.get_segment_number_by_time(time),
        }
    }

    pub fn get_playback_time_duration_by_segment_number(
        self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)> {
        match self {
            Self::Template(t) => t.get_playback_time_duration_by_segment_number(number),
            Self::List(l) => l.get_playback_time_duration_by_segment_number(number),
            Self::Base(b) => b.get_playback_time_duration_by_segment_number(number),
        }
    }

    pub fn debug_lines(self, indent: usize) -> Vec<String> {
        match self {
            Self::Template(t) => t.debug_lines(indent),
            Self::List(l) => l.debug_lines(indent),
            Self::Base(b) => b.debug_lines(indent),
        }
    }
}

/// Parent `BaseAdaptationSet` attributes & inherited segment properties.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BaseAdaptationSet {
    pub description: String,
    pub lang: String,
    pub width: i32,
    pub height: i32,
    pub mime_type: String,
    pub stream_format: StreamFormat,
    pub timescale: Option<Timescale>,
    pub time_shift_buffer_depth: VlcTick,
    pub segment_template: Option<SegmentTemplate>,
    pub segment_list: Option<SegmentList>,
    pub segment_base: Option<SegmentBase>,
}

impl BaseAdaptationSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_lang(&self) -> &str {
        &self.lang
    }

    pub fn set_lang(&mut self, lang: impl Into<String>) {
        self.lang = lang.into();
    }
}

/// Splits `s` on `delim`, matching `adaptive::Helper::tokenize`.
pub fn tokenize(s: &str, delim: char) -> Vec<String> {
    s.split(delim).map(String::from).collect()
}

/// Pure-Rust port of `adaptive::playlist::BaseRepresentation`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BaseRepresentation {
    pub id: String,
    pub adaptation_set: BaseAdaptationSet,
    pub bandwidth: u64,
    pub codecs: Vec<String>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub mime_type: Option<String>,
    pub stream_format: Option<StreamFormat>,
    pub timescale: Option<Timescale>,
    pub segment_template: Option<SegmentTemplate>,
    pub segment_list: Option<SegmentList>,
    pub segment_base: Option<SegmentBase>,
}

impl BaseRepresentation {
    /// Constructs a new [`BaseRepresentation`] bound to `adaptation_set`.
    pub fn new(adaptation_set: BaseAdaptationSet) -> Self {
        Self {
            adaptation_set,
            bandwidth: 0,
            ..Self::default()
        }
    }

    /// Constructs a new [`BaseRepresentation`] with an explicit identifier.
    pub fn with_id(adaptation_set: BaseAdaptationSet, id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            adaptation_set,
            bandwidth: 0,
            ..Self::default()
        }
    }

    /// Returns the representation's stream format (defaults to `Unsupported`).
    pub fn get_stream_format(&self) -> StreamFormat {
        self.stream_format.unwrap_or_default()
    }

    pub fn get_adaptation_set(&self) -> &BaseAdaptationSet {
        &self.adaptation_set
    }

    pub fn get_adaptation_set_mut(&mut self) -> &mut BaseAdaptationSet {
        &mut self.adaptation_set
    }

    /// Returns the required bitrate in bits per second.
    pub const fn get_bandwidth(&self) -> u64 {
        self.bandwidth
    }

    pub fn set_bandwidth(&mut self, bandwidth: u64) {
        self.bandwidth = bandwidth;
    }

    pub fn get_codecs(&self) -> &[String] {
        &self.codecs
    }

    /// Splits a comma-separated codec list and appends each entry.
    pub fn add_codecs(&mut self, s: &str) {
        for codec in tokenize(s, ',') {
            self.codecs.push(codec);
        }
    }

    /// Builds [`CodecDescription`] entries for this representation, synthesizing
    /// `stpp` / `wvtt` for TTML / WebVTT when no explicit codecs are present.
    pub fn get_codecs_desc(&self) -> Vec<CodecDescription> {
        let mut codecs: Vec<String> = self.get_codecs().to_vec();
        if codecs.is_empty() {
            let format = self.get_stream_format();
            match format.kind() {
                StreamFormatType::Ttml => codecs.insert(0, "stpp".to_string()),
                StreamFormatType::WebVtt => codecs.insert(0, "wvtt".to_string()),
                _ => {}
            }
        }

        let width = self.get_width();
        let height = self.get_height();
        let mut desc = Vec::with_capacity(codecs.len());
        for codec in &codecs {
            let mut dsc = self.make_codec_description(codec);
            dsc.set_description(self.adaptation_set.description.as_str());
            dsc.set_language(self.adaptation_set.get_lang());
            if width > 0 && height > 0 {
                dsc.set_dimensions(width as u32, height as u32);
            }
            desc.push(dsc);
        }
        desc
    }

    pub fn make_codec_description(&self, codec: &str) -> CodecDescription {
        CodecDescription::new(codec)
    }

    pub const fn needs_update(&self, _seq: u64) -> bool {
        false
    }

    pub fn needs_index(&self) -> bool {
        self.inherit_segment_base()
            .is_some_and(|base| base.sub_segments().is_empty())
    }

    pub fn run_local_updates(&mut self) -> bool {
        false
    }

    pub fn schedule_next_update(&mut self, _seq: u64, _force: bool) {}

    pub const fn can_no_longer_update(&self) -> bool {
        false
    }

    pub fn prune_by_playback_time(&mut self, time: VlcTick) {
        if let Some(num) = self.get_segment_number_by_time(time) {
            self.prune_by_segment_number(num);
        }
    }

    pub fn prune_by_segment_number(&mut self, num: u64) {
        if let Some(list) = &mut self.segment_list {
            list.prune_by_segment_number(num);
        }
        if let Some(templ) = &mut self.segment_template {
            templ.prune_by_sequence_number(num);
        }
    }

    pub fn get_min_ahead_time(&self, curnum: u64) -> VlcTick {
        self.inherit_segment_profile()
            .map_or(0, |profile| profile.get_min_ahead_time(curnum))
    }

    /// Formats debug lines matching `BaseRepresentation::debug`.
    pub fn debug(&self, indent: usize) -> Vec<String> {
        let mut text = " ".repeat(indent);
        text.push_str("Representation ");
        text.push_str(&self.id);
        if !self.codecs.is_empty() {
            text.push_str(" [");
            text.push_str(&self.codecs.join(","));
            text.push(']');
        }
        let mut lines = vec![text];
        if let Some(profile) = self.get_profile() {
            lines.extend(profile.debug_lines(indent + 1));
        }
        lines
    }

    pub fn contextualize(
        &self,
        _pos: usize,
        component: &str,
        _templ: Option<&SegmentTemplate>,
    ) -> String {
        component.to_string()
    }

    /// Strict weak ordering predicate (`a.bandwidth < b.bandwidth`).
    pub fn bw_compare(a: &BaseRepresentation, b: &BaseRepresentation) -> bool {
        a.get_bandwidth() < b.get_bandwidth()
    }

    /// `Ordering` comparator for sorting representations by ascending bandwidth.
    pub fn bw_cmp(a: &BaseRepresentation, b: &BaseRepresentation) -> Ordering {
        a.get_bandwidth().cmp(&b.get_bandwidth())
    }

    pub fn validate_codec(&self, _codec: &str) -> bool {
        true
    }

    pub const fn translate_segment_number(
        &self,
        num: u64,
        _other: Option<&BaseRepresentation>,
    ) -> u64 {
        num
    }

    pub fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        self.inherit_segment_profile()
            .and_then(|profile| profile.get_segment_number_by_time(time))
    }

    pub fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)> {
        if number == u64::MAX {
            return None;
        }
        self.inherit_segment_profile()
            .and_then(|profile| profile.get_playback_time_duration_by_segment_number(number))
    }

    /// Computes `[begin, end, length]` playback range from `SegmentTemplate`,
    /// `SegmentList`, or `SegmentBase`.
    pub fn get_media_playback_range(&self) -> Option<PlaybackRange> {
        if let Some(media_segment_template) = self.inherit_segment_template() {
            let timescale = media_segment_template.inherit_timescale();
            if let Some(timeline) = media_segment_template.inherit_segment_timeline() {
                let (start_time, _) = timeline
                    .get_scaled_playback_time_duration_by_segment_number(
                        timeline.min_element_number(),
                    )?;
                let (end_time, duration) = timeline
                    .get_scaled_playback_time_duration_by_segment_number(
                        timeline.max_element_number(),
                    )?;
                return Some(PlaybackRange {
                    begin: timescale.to_time(start_time),
                    end: timescale.to_time(end_time.saturating_add(duration)),
                    length: timescale.to_time(timeline.get_total_length()),
                });
            } else if media_segment_template.inherit_duration() != 0 {
                let depth = self.adaptation_set.time_shift_buffer_depth;
                return Some(PlaybackRange {
                    begin: 0i64.saturating_sub(depth),
                    end: 0,
                    length: depth,
                });
            }
        }

        if let Some(segment_list) = self.inherit_segment_list() {
            let list = segment_list.get_segments();
            if !list.is_empty() {
                let timescale = segment_list.inherit_timescale();
                let front = list.first()?;
                let back = list.last()?;
                let start_time = front.start_time;
                let end_time = back.start_time.saturating_add(back.duration);
                return Some(PlaybackRange {
                    begin: timescale.to_time(start_time),
                    end: timescale.to_time(end_time),
                    length: timescale.to_time(segment_list.get_total_length()),
                });
            }
        }

        if let Some(segment_base) = self.inherit_segment_base() {
            let list = segment_base.sub_segments();
            if list.is_empty() {
                return None;
            }
            let timescale = self.inherit_timescale();
            let front = list.first()?;
            let back = list.last()?;
            let start_time = front.start_time;
            let end_time = back.start_time.saturating_add(back.duration);
            return Some(PlaybackRange {
                begin: timescale.to_time(start_time),
                end: timescale.to_time(end_time),
                length: 0,
            });
        }

        None
    }

    pub fn inherit_segment_template(&self) -> Option<&SegmentTemplate> {
        self.segment_template
            .as_ref()
            .or(self.adaptation_set.segment_template.as_ref())
    }

    pub fn inherit_segment_list(&self) -> Option<&SegmentList> {
        self.segment_list
            .as_ref()
            .or(self.adaptation_set.segment_list.as_ref())
    }

    pub fn inherit_segment_base(&self) -> Option<&SegmentBase> {
        self.segment_base
            .as_ref()
            .or(self.adaptation_set.segment_base.as_ref())
    }

    pub fn inherit_segment_profile(&self) -> Option<SegmentProfileRef<'_>> {
        if let Some(t) = self.inherit_segment_template() {
            Some(SegmentProfileRef::Template(t))
        } else if let Some(l) = self.inherit_segment_list() {
            Some(SegmentProfileRef::List(l))
        } else {
            self.inherit_segment_base().map(SegmentProfileRef::Base)
        }
    }

    /// Returns only the locally attached profile on this representation.
    pub fn get_profile(&self) -> Option<SegmentProfileRef<'_>> {
        if let Some(t) = &self.segment_template {
            Some(SegmentProfileRef::Template(t))
        } else if let Some(l) = &self.segment_list {
            Some(SegmentProfileRef::List(l))
        } else {
            self.segment_base.as_ref().map(SegmentProfileRef::Base)
        }
    }

    pub fn inherit_timescale(&self) -> Timescale {
        self.timescale
            .or(self.adaptation_set.timescale)
            .unwrap_or(Timescale::new(1))
    }

    pub fn get_width(&self) -> i32 {
        self.width.unwrap_or(self.adaptation_set.width)
    }

    pub fn get_height(&self) -> i32 {
        self.height.unwrap_or(self.adaptation_set.height)
    }

    pub fn get_mime_type(&self) -> &str {
        self.mime_type
            .as_deref()
            .unwrap_or(self.adaptation_set.mime_type.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bandwidth_and_codecs_desc() {
        let mut aset = BaseAdaptationSet::new();
        aset.description = "Main Video".to_string();
        aset.set_lang("en");
        aset.width = 1920;
        aset.height = 1080;

        let mut rep_low = BaseRepresentation::with_id(aset.clone(), "low");
        rep_low.set_bandwidth(500_000);
        rep_low.add_codecs("avc1.4d401f,mp4a.40.2");

        let mut rep_high = BaseRepresentation::with_id(aset.clone(), "high");
        rep_high.set_bandwidth(2_500_000);

        assert!(BaseRepresentation::bw_compare(&rep_low, &rep_high));
        assert!(!BaseRepresentation::bw_compare(&rep_high, &rep_low));
        assert_eq!(rep_low.get_codecs(), &["avc1.4d401f", "mp4a.40.2"]);

        let descs = rep_low.get_codecs_desc();
        assert_eq!(descs.len(), 2);
        assert_eq!(descs[0].codec, "avc1.4d401f");
        assert_eq!(descs[0].description, "Main Video");
        assert_eq!(descs[0].language, "en");
        assert_eq!((descs[0].width, descs[0].height), (1920, 1080));

        // TTML and WebVTT implicit codec fallbacks when codecs list is empty
        let mut rep_ttml = BaseRepresentation::with_id(aset.clone(), "subs_ttml");
        rep_ttml.stream_format = Some(StreamFormat::new(StreamFormatType::Ttml));
        assert_eq!(rep_ttml.get_codecs_desc()[0].codec, "stpp");

        let mut rep_vtt = BaseRepresentation::with_id(aset, "subs_vtt");
        rep_vtt.stream_format = Some(StreamFormat::new(StreamFormatType::WebVtt));
        assert_eq!(rep_vtt.get_codecs_desc()[0].codec, "wvtt");
    }

    #[test]
    fn test_media_playback_range_template_timeline_and_timeshift() {
        let mut aset = BaseAdaptationSet::new();
        aset.time_shift_buffer_depth = vlc_tick_from_sec(30);

        let mut timeline = SegmentTimeline::new();
        // Scale 1000 Hz: segments 10..=12, each 2000 ticks (2s), starting at 10_000 (10s)
        timeline.add_element(10, 2_000, 2, 10_000);

        let mut templ = SegmentTemplate::new();
        templ.timescale = Some(Timescale::new(1_000));
        templ.timeline = Some(timeline);

        let mut rep = BaseRepresentation::with_id(aset.clone(), "timeline_rep");
        rep.segment_template = Some(templ);

        let range = rep.get_media_playback_range().expect("timeline range");
        assert_eq!(range.begin, vlc_tick_from_sec(10));
        assert_eq!(range.end, vlc_tick_from_sec(16));
        assert_eq!(range.length, vlc_tick_from_sec(6));

        // Template without timeline using duration + timeShiftBufferDepth
        let mut templ_live = SegmentTemplate::new();
        templ_live.timescale = Some(Timescale::new(1_000));
        templ_live.duration = Some(4_000);

        let mut rep_live = BaseRepresentation::with_id(aset, "live_rep");
        rep_live.segment_template = Some(templ_live);

        let live_range = rep_live.get_media_playback_range().expect("live range");
        assert_eq!(live_range.begin, -vlc_tick_from_sec(30));
        assert_eq!(live_range.end, 0);
        assert_eq!(live_range.length, vlc_tick_from_sec(30));
    }

    #[test]
    fn test_media_playback_range_list_and_base_and_needs_index() {
        let mut aset = BaseAdaptationSet::new();
        aset.timescale = Some(Timescale::new(90_000));

        let mut list = SegmentList::new();
        list.timescale = Some(Timescale::new(1_000));
        list.add_segment(SegmentTiming::new(5_000, 2_000));
        list.add_segment(SegmentTiming::new(7_000, 3_000));

        let mut rep_list = BaseRepresentation::with_id(aset.clone(), "list_rep");
        rep_list.segment_list = Some(list);
        let list_range = rep_list.get_media_playback_range().expect("list range");
        assert_eq!(list_range.begin, vlc_tick_from_sec(5));
        assert_eq!(list_range.end, vlc_tick_from_sec(10));
        assert_eq!(list_range.length, vlc_tick_from_sec(5));

        let mut rep_base = BaseRepresentation::with_id(aset, "base_rep");
        rep_base.segment_base = Some(SegmentBase::new());
        assert!(rep_base.needs_index());
        assert_eq!(rep_base.get_media_playback_range(), None);

        if let Some(base) = rep_base.segment_base.as_mut() {
            base.add_sub_segment(SegmentTiming::new(90_000, 180_000));
            base.add_sub_segment(SegmentTiming::new(270_000, 90_000));
        }
        assert!(!rep_base.needs_index());
        let base_range = rep_base.get_media_playback_range().expect("base range");
        assert_eq!(base_range.begin, vlc_tick_from_sec(1));
        assert_eq!(base_range.end, vlc_tick_from_sec(4));
        assert_eq!(base_range.length, 0);
    }

    #[test]
    fn test_segment_lookup_prune_and_min_ahead_time() {
        let mut timeline = SegmentTimeline::new();
        timeline.add_element(1, 2_000, 3, 0); // segs 1..=4, 2s each at 1000 Hz

        let mut templ = SegmentTemplate::new();
        templ.timescale = Some(Timescale::new(1_000));
        templ.timeline = Some(timeline);

        let mut rep = BaseRepresentation::with_id(BaseAdaptationSet::new(), "prune_rep");
        rep.segment_template = Some(templ);

        assert_eq!(rep.get_segment_number_by_time(vlc_tick_from_sec(3)), Some(2));
        assert_eq!(
            rep.get_playback_time_duration_by_segment_number(2),
            Some((vlc_tick_from_sec(2), vlc_tick_from_sec(2)))
        );
        assert_eq!(rep.get_playback_time_duration_by_segment_number(u64::MAX), None);
        assert_eq!(rep.get_min_ahead_time(2), vlc_tick_from_sec(4));

        rep.prune_by_playback_time(vlc_tick_from_sec(5)); // seg 3 -> prunes 1 & 2
        assert_eq!(rep.get_playback_time_duration_by_segment_number(2), None);
        assert_eq!(
            rep.get_playback_time_duration_by_segment_number(3),
            Some((vlc_tick_from_sec(4), vlc_tick_from_sec(2)))
        );
    }

    #[test]
    fn test_debug_contextualize_and_default_hooks() {
        let mut rep = BaseRepresentation::with_id(BaseAdaptationSet::new(), "rep_720p");
        rep.add_codecs("avc1,mp4a");
        rep.segment_base = Some(SegmentBase::new());

        let lines = rep.debug(2);
        assert_eq!(lines[0], "  Representation rep_720p [avc1,mp4a]");
        assert_eq!(lines[1], "   SegmentBase subsegments=0");

        assert_eq!(rep.contextualize(0, "seg-$Number$.m4s", None), "seg-$Number$.m4s");
        assert!(!rep.needs_update(0));
        assert!(!rep.run_local_updates());
        assert!(!rep.can_no_longer_update());
        assert!(rep.validate_codec("avc1"));
        assert_eq!(rep.translate_segment_number(42, None), 42);
    }
}
