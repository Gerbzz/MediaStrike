//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/SegmentList.h`.
//!
//! Upstream provenance:
//! - Original file: `modules/demux/adaptive/playlist/SegmentList.h` (and contract from `SegmentList.cpp`)
//! - Upstream copyright: (C) 2010 - 2012 Klagenfurt University
//! - Upstream authors: Christopher Mueller, Christian Timmerer
//! - Upstream license: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!   or GNU General Public License v2.0 or later (`GPL-2.0-or-later`).
//!
//! Defines `SegmentList` (`adaptive::playlist::SegmentList`), extending
//! `AbstractMultipleSegmentBaseType` / `AbstractSegmentBaseType` to store an ordered
//! sequence of media `Segment` entries, track total scaled length, support relative
//! media time restamping on manifest updates, prune obsolete segments by sequence number
//! or playback time, and resolve segment lookups/timings directly or via an inherited
//! `SegmentTimeline`.

use crate::prelude::*;

/// Scaled media timestamp / duration (`adaptive::stime_t`).
pub type Stime = i64;

/// Rational timescale converter (`adaptive::Timescale`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Timescale {
    scale: u64,
}

impl Timescale {
    /// Creates a `Timescale` with the given ticks-per-second value (`Timescale(uint64_t)`).
    pub const fn new(scale: u64) -> Self {
        Self { scale }
    }

    /// Returns the raw timescale denominator (`operator uint64_t()`).
    pub const fn scale(self) -> u64 {
        self.scale
    }

    /// Returns `true` when the timescale is non-zero (`Timescale::isValid()`).
    pub const fn is_valid(self) -> bool {
        self.scale != 0
    }

    /// Converts a scaled timestamp/duration into `VlcTick` (`Timescale::ToTime()`).
    pub const fn to_time(self, t: Stime) -> VlcTick {
        if self.scale == 0 {
            return 0;
        }
        let scale = self.scale as i128;
        let freq = CLOCK_FREQ as i128;
        let t128 = t as i128;
        let v = t128 / scale;
        let r = t128 % scale;
        (v * freq + (r * freq) / scale) as VlcTick
    }

    /// Converts a `VlcTick` into scaled units (`Timescale::ToScaled()`).
    pub const fn to_scaled(self, t: VlcTick) -> Stime {
        let scale = self.scale as i128;
        let freq = CLOCK_FREQ as i128;
        let t128 = t as i128;
        let v = t128 / freq;
        let r = t128 % freq;
        (v * scale + (r * scale) / freq) as Stime
    }
}

/// Adaptive media segment (`adaptive::playlist::Segment` / `ISegment`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Segment {
    pub start_time: Stime,
    pub duration: Stime,
    pub discontinuity: bool,
    pub source_url: String,
    pub debug_name: String,
    start_byte: usize,
    end_byte: usize,
    templated: bool,
    sequence: u64,
    discontinuity_sequence_number: u64,
    display_time: VlcTick,
    subsegments: Vec<Segment>,
}

impl Segment {
    /// Creates a new `Segment` with the given source URL (`Segment::Segment`).
    pub fn new(source_url: impl Into<String>) -> Self {
        Self {
            start_time: 0,
            duration: 0,
            discontinuity: false,
            source_url: source_url.into(),
            debug_name: String::new(),
            start_byte: 0,
            end_byte: 0,
            templated: false,
            sequence: 0,
            discontinuity_sequence_number: 0,
            display_time: VLC_TICK_INVALID,
            subsegments: Vec::new(),
        }
    }

    /// Creates a `Segment` initialized with sequence number, start time, duration, and URL.
    pub fn with_timing(
        sequence: u64,
        start_time: Stime,
        duration: Stime,
        source_url: impl Into<String>,
    ) -> Self {
        let mut seg = Self::new(source_url);
        seg.sequence = sequence;
        seg.start_time = start_time;
        seg.duration = duration;
        seg
    }

    /// Sets the segment byte range (`ISegment::setByteRange`).
    pub fn set_byte_range(&mut self, start: usize, end: usize) {
        self.start_byte = start;
        self.end_byte = end;
    }

    /// Returns the starting byte offset (`ISegment::getOffset`).
    pub const fn get_offset(&self) -> usize {
        self.start_byte
    }

    /// Returns `true` if `byte` lies within the segment's byte range (`ISegment::contains`).
    pub const fn contains(&self, byte: usize) -> bool {
        if self.end_byte == 0 {
            return false;
        }
        byte >= self.start_byte && byte <= self.end_byte
    }

    /// Sets the segment sequence number (`ISegment::setSequenceNumber`).
    pub fn set_sequence_number(&mut self, sequence: u64) {
        self.sequence = sequence;
    }

    /// Returns the segment sequence number (`ISegment::getSequenceNumber`).
    pub const fn get_sequence_number(&self) -> u64 {
        self.sequence
    }

    /// Sets the discontinuity sequence number (`ISegment::setDiscontinuitySequenceNumber`).
    pub fn set_discontinuity_sequence_number(&mut self, seq: u64) {
        self.discontinuity_sequence_number = seq;
    }

    /// Returns the discontinuity sequence number (`ISegment::getDiscontinuitySequenceNumber`).
    pub const fn get_discontinuity_sequence_number(&self) -> u64 {
        self.discontinuity_sequence_number
    }

    /// Returns whether this segment originates from a URL template (`ISegment::isTemplate`).
    pub const fn is_template(&self) -> bool {
        self.templated
    }

    /// Marks whether this segment originates from a URL template.
    pub fn set_templated(&mut self, templated: bool) {
        self.templated = templated;
    }

    /// Sets the display timestamp (`ISegment::setDisplayTime`).
    pub fn set_display_time(&mut self, time: VlcTick) {
        self.display_time = time;
    }

    /// Returns the display timestamp (`ISegment::getDisplayTime`).
    pub const fn get_display_time(&self) -> VlcTick {
        self.display_time
    }

    /// Sets the segment source URL (`Segment::setSourceUrl`).
    pub fn set_source_url(&mut self, url: impl Into<String>) {
        self.source_url = url.into();
    }

    /// Returns the segment source URL (`Segment::getUrlSegment`).
    pub fn get_source_url(&self) -> &str {
        &self.source_url
    }

    /// Appends a child sub-segment (`Segment::addSubSegment`).
    pub fn add_sub_segment(&mut self, sub: Segment) {
        self.subsegments.push(sub);
    }

    /// Returns the slice of sub-segments (`Segment::subSegments`).
    pub fn sub_segments(&self) -> &[Segment] {
        &self.subsegments
    }

    /// Formats a debug description line (`Segment::debug`).
    pub fn debug(&self, indent: usize) -> String {
        let pad = " ".repeat(indent);
        let mut out = format!(
            "{pad}Segment #{seq} url={url} start={start} dur={dur}",
            seq = self.sequence,
            url = self.source_url,
            start = self.start_time,
            dur = self.duration
        );
        for sub in &self.subsegments {
            out.push('\n');
            out.push_str(&sub.debug(indent + 1));
        }
        out
    }
}

/// Initialization segment (`adaptive::playlist::InitSegment`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InitSegment {
    pub segment: Segment,
}

impl InitSegment {
    /// Creates an initialization segment with the given URL.
    pub fn new(source_url: impl Into<String>) -> Self {
        Self {
            segment: Segment::new(source_url),
        }
    }

    /// Formats a debug line for the initialization segment.
    pub fn debug(&self, indent: usize) -> String {
        format!("{}Init{}", " ".repeat(indent), self.segment.debug(0))
    }
}

/// Index segment (`adaptive::playlist::IndexSegment`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct IndexSegment {
    pub segment: Segment,
}

impl IndexSegment {
    /// Creates an index segment with the given URL.
    pub fn new(source_url: impl Into<String>) -> Self {
        Self {
            segment: Segment::new(source_url),
        }
    }

    /// Formats a debug line for the index segment.
    pub fn debug(&self, indent: usize) -> String {
        format!("{}Index{}", " ".repeat(indent), self.segment.debug(0))
    }
}

/// Entry inside a `SegmentTimeline` (`adaptive::playlist::SegmentTimeline::Element`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TimelineElement {
    pub t: Stime,
    pub d: Stime,
    pub r: u64,
    pub number: u64,
}

impl TimelineElement {
    /// Creates a timeline element (`Element::Element`).
    pub const fn new(number: u64, d: Stime, r: u64, t: Stime) -> Self {
        Self { t, d, r, number }
    }

    /// Returns `true` if scaled `time` falls inside `[t, t + (r + 1) * d)` (`Element::contains`).
    pub const fn contains(&self, time: Stime) -> bool {
        if self.d <= 0 {
            return false;
        }
        let span = (self.r as i128 + 1).saturating_mul(self.d as i128);
        let t128 = time as i128;
        let start = self.t as i128;
        t128 >= start && t128 < start.saturating_add(span)
    }

    /// Formats a debug line (`Element::debug`).
    pub fn debug(&self, indent: usize) -> String {
        format!(
            "{}Element #{} d={} r={} @t={}",
            " ".repeat(indent + 1),
            self.number,
            self.d,
            self.r,
            self.t
        )
    }
}

/// Segment timeline (`adaptive::playlist::SegmentTimeline`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentTimeline {
    elements: Vec<TimelineElement>,
    total_length: Stime,
    timescale: Option<Timescale>,
}

impl SegmentTimeline {
    /// Creates an empty `SegmentTimeline`.
    pub fn new() -> Self {
        Self {
            elements: Vec::new(),
            total_length: 0,
            timescale: None,
        }
    }

    /// Sets the local timescale attribute on this timeline.
    pub fn set_timescale(&mut self, timescale: Timescale) {
        self.timescale = Some(timescale);
    }

    /// Returns the local timescale attribute if present.
    pub const fn timescale(&self) -> Option<Timescale> {
        self.timescale
    }

    /// Returns the slice of timeline elements.
    pub fn elements(&self) -> &[TimelineElement] {
        &self.elements
    }

    /// Adds a timeline element (`SegmentTimeline::addElement`).
    pub fn add_element(&mut self, number: u64, d: Stime, r: u64, mut t: Stime) {
        if !self.elements.is_empty() && t == 0 {
            let prev = self.elements[self.elements.len() - 1];
            let prev_span = (prev.r as i128 + 1).saturating_mul(prev.d as i128);
            t = (prev.t as i128).saturating_add(prev_span) as Stime;
        }
        self.elements.push(TimelineElement::new(number, d, r, t));
        let span = (r as i128 + 1).saturating_mul(d as i128);
        self.total_length = (self.total_length as i128).saturating_add(span) as Stime;
    }

    /// Returns the scaled media time available ahead of `number` (`getMinAheadScaledTime`).
    pub fn get_min_ahead_scaled_time(&self, number: u64) -> Stime {
        if self.elements.is_empty()
            || self.min_element_number() > number
            || self.max_element_number() < number
        {
            return 0;
        }

        let mut total_scaled_time: Stime = 0;
        for el in self.elements.iter().rev() {
            let last_num = el.number.saturating_add(el.r);
            if number > last_num {
                break;
            } else if number < el.number {
                let span = (el.r as i128 + 1).saturating_mul(el.d as i128);
                total_scaled_time = (total_scaled_time as i128).saturating_add(span) as Stime;
            } else {
                let rem = (last_num - number) as i128;
                total_scaled_time =
                    (total_scaled_time as i128).saturating_add(rem.saturating_mul(el.d as i128))
                        as Stime;
            }
        }
        total_scaled_time
    }

    /// Resolves the segment sequence number for a scaled playback time (`getElementNumberByScaledPlaybackTime`).
    pub fn get_element_number_by_scaled_playback_time(&self, scaled: Stime) -> u64 {
        if self.elements.is_empty() {
            return 0;
        }

        let mut prev: Option<&TimelineElement> = None;
        for el in &self.elements {
            if scaled >= el.t {
                if el.d > 0 {
                    let span = (el.r as i128 + 1).saturating_mul(el.d as i128);
                    let end = (el.t as i128).saturating_add(span);
                    if (scaled as i128) < end {
                        let offset = ((scaled - el.t) / el.d) as u64;
                        return el.number.saturating_add(offset);
                    }
                }
            } else if let Some(p) = prev {
                return p.number.saturating_add(p.r);
            } else {
                return el.number;
            }
            prev = Some(el);
        }

        prev.map_or(0, |p| p.number.saturating_add(p.r))
    }

    /// Resolves scaled start time and duration for a segment number (`getScaledPlaybackTimeDurationBySegmentNumber`).
    pub fn get_scaled_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(Stime, Stime)> {
        for el in &self.elements {
            if number >= el.number && number <= el.number.saturating_add(el.r) {
                let delta = (number - el.number) as i128;
                let time = (el.t as i128).saturating_add(delta.saturating_mul(el.d as i128)) as Stime;
                return Some((time, el.d));
            }
        }
        None
    }

    /// Returns scaled playback time for a segment number, or `0` if absent (`getScaledPlaybackTimeByElementNumber`).
    pub fn get_scaled_playback_time_by_element_number(&self, number: u64) -> Stime {
        self.get_scaled_playback_time_duration_by_segment_number(number)
            .map_or(0, |(t, _)| t)
    }

    /// Returns total scaled duration covered by the timeline (`getTotalLength`).
    pub const fn get_total_length(&self) -> Stime {
        self.total_length
    }

    /// Returns the maximum sequence number in the timeline (`maxElementNumber`).
    pub fn max_element_number(&self) -> u64 {
        self.elements
            .last()
            .map_or(0, |e| e.number.saturating_add(e.r))
    }

    /// Returns the minimum sequence number in the timeline (`minElementNumber`).
    pub fn min_element_number(&self) -> u64 {
        self.elements.first().map_or(0, |e| e.number)
    }

    /// Returns the element list index matching sequence `number` (`getElementIndexBySequence`).
    pub fn get_element_index_by_sequence(&self, number: u64) -> Option<usize> {
        self.elements
            .iter()
            .position(|el| number >= el.number && number <= el.number.saturating_add(el.r))
    }

    /// Prunes elements strictly below `number` (`pruneBySequenceNumber`).
    pub fn prune_by_sequence_number(&mut self, number: u64) -> usize {
        let mut pruned_now: usize = 0;
        while let Some(front) = self.elements.first().copied() {
            if front.number >= number {
                break;
            } else if front.number.saturating_add(front.r) >= number {
                let count = number - front.number;
                let el = &mut self.elements[0];
                el.number = el.number.saturating_add(count);
                let delta = (count as i128).saturating_mul(el.d as i128);
                el.t = (el.t as i128).saturating_add(delta) as Stime;
                el.r = el.r.saturating_sub(count);
                pruned_now = pruned_now.saturating_add(count as usize);
                self.total_length = (self.total_length as i128).saturating_sub(delta) as Stime;
                break;
            } else {
                let removed = self.elements.remove(0);
                let count = removed.r.saturating_add(1);
                pruned_now = pruned_now.saturating_add(count as usize);
                let span = (count as i128).saturating_mul(removed.d as i128);
                self.total_length = (self.total_length as i128).saturating_sub(span) as Stime;
            }
        }
        pruned_now
    }

    /// Merges newer timeline elements from `other` (`SegmentTimeline::updateWith`).
    pub fn update_with(&mut self, other: &mut SegmentTimeline) {
        if self.elements.is_empty() {
            self.elements.append(&mut other.elements);
            self.total_length = other.total_length;
            other.total_length = 0;
            return;
        }

        for mut el in other.elements.drain(..) {
            let last_idx = self.elements.len() - 1;
            let last = &mut self.elements[last_idx];
            if last.contains(el.t) && last.d > 0 {
                let count = ((el.t - last.t) / last.d) as u64;
                let old_span = (last.r as i128 + 1).saturating_mul(last.d as i128);
                self.total_length = (self.total_length as i128).saturating_sub(old_span) as Stime;
                last.r = last.r.max(el.r.saturating_add(count));
                let new_span = (last.r as i128 + 1).saturating_mul(last.d as i128);
                self.total_length = (self.total_length as i128).saturating_add(new_span) as Stime;
            } else if el.t >= last.t {
                el.number = last.number.saturating_add(last.r).saturating_add(1);
                let span = (el.r as i128 + 1).saturating_mul(el.d as i128);
                self.total_length = (self.total_length as i128).saturating_add(span) as Stime;
                self.elements.push(el);
            }
        }
        other.total_length = 0;
    }

    /// Formats a debug dump of this timeline (`SegmentTimeline::debug`).
    pub fn debug(&self, indent: usize) -> String {
        let mut lines = Vec::with_capacity(1 + self.elements.len());
        lines.push(format!("{}Timeline", " ".repeat(indent)));
        for el in &self.elements {
            lines.push(el.debug(indent));
        }
        lines.join("\n")
    }
}

/// Parent segment information node (`adaptive::playlist::SegmentInformation`) supplying
/// inheritable attributes (`Timescale`, `Duration`, `StartNumber`, `Timeline`) to `SegmentList`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentInformation {
    pub timescale: Option<Timescale>,
    pub duration: Option<Stime>,
    pub start_number: Option<u64>,
    pub timeline: Option<SegmentTimeline>,
    pub parent: Option<Box<SegmentInformation>>,
}

impl SegmentInformation {
    /// Creates an empty `SegmentInformation` node.
    pub fn new() -> Self {
        Self::default()
    }

    /// Resolves `Timescale` along the inheritance chain (`AttrsNode::inheritTimescale`).
    pub fn inherit_timescale(&self) -> Timescale {
        if let Some(ts) = self.timescale.filter(|ts| ts.is_valid()) {
            return ts;
        }
        if let Some(parent) = &self.parent {
            return parent.inherit_timescale();
        }
        Timescale::new(1)
    }

    /// Resolves scaled segment `Duration` along the inheritance chain (`AttrsNode::inheritDuration`).
    pub fn inherit_duration(&self) -> Stime {
        if let Some(d) = self.duration.filter(|&d| d > 0) {
            return d;
        }
        if let Some(parent) = &self.parent {
            return parent.inherit_duration();
        }
        0
    }

    /// Resolves `StartNumber` along the inheritance chain (`AttrsNode::inheritStartNumber`).
    pub fn inherit_start_number(&self) -> u64 {
        if let Some(n) = self.start_number {
            return n;
        }
        if let Some(parent) = &self.parent {
            return parent.inherit_start_number();
        }
        1
    }

    /// Resolves `SegmentTimeline` along the inheritance chain (`AttrsNode::inheritSegmentTimeline`).
    pub fn inherit_segment_timeline(&self) -> Option<&SegmentTimeline> {
        if let Some(tl) = &self.timeline {
            return Some(tl);
        }
        if let Some(parent) = &self.parent {
            return parent.inherit_segment_timeline();
        }
        None
    }
}

/// Finds the segment containing `time` in scaled units (`AbstractSegmentBaseType::findSegmentByScaledTime`).
pub fn find_segment_by_scaled_time(segments: &[Segment], time: Stime) -> Option<&Segment> {
    if segments.is_empty() || (segments.len() > 1 && segments[1].start_time == 0) {
        return None;
    }

    let mut ret: Option<&Segment> = None;
    for (idx, seg) in segments.iter().enumerate() {
        if seg.start_time > time {
            if idx == 0 {
                return None;
            }
            break;
        }
        ret = Some(seg);
    }
    ret
}

/// Finds the sequence number of the segment containing `time` in scaled units
/// (`AbstractSegmentBaseType::findSegmentNumberByScaledTime`).
pub fn find_segment_number_by_scaled_time(segments: &[Segment], time: Stime) -> Option<u64> {
    find_segment_by_scaled_time(segments, time).map(Segment::get_sequence_number)
}

/// Abstract base interface for segment container nodes (`adaptive::playlist::AbstractSegmentBaseType`).
pub trait AbstractSegmentBaseType {
    fn get_min_ahead_time(&self, cur_num: u64) -> VlcTick;
    fn get_media_segment(&self, pos: u64) -> Option<&Segment>;
    fn get_init_segment(&self) -> Option<&InitSegment>;
    fn get_index_segment(&self) -> Option<&IndexSegment>;
    fn get_next_media_segment(&self, pos: u64) -> Option<(&Segment, u64, bool)>;
    fn get_start_segment_number(&self) -> u64;
    fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64>;
    fn get_playback_time_duration_by_segment_number(&self, number: u64) -> Option<(VlcTick, VlcTick)>;
    fn debug(&self, indent: usize) -> String;
}

/// Abstract base interface for multi-segment container nodes
/// (`adaptive::playlist::AbstractMultipleSegmentBaseType`).
pub trait AbstractMultipleSegmentBaseType: AbstractSegmentBaseType {
    fn update_with(&mut self, updated: &mut Self, restamp: bool);
}

/// Ordered list of media segments (`adaptive::playlist::SegmentList`).
///
/// Mirrors `modules/demux/adaptive/playlist/SegmentList.h` and `SegmentList.cpp`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentList {
    segments: Vec<Segment>,
    total_length: Stime,
    b_relative_mediatimes: bool,
    parent: Option<SegmentInformation>,
    init_segment: Option<InitSegment>,
    index_segment: Option<IndexSegment>,
    timescale: Option<Timescale>,
    duration: Option<Stime>,
    start_number: Option<u64>,
    timeline: Option<SegmentTimeline>,
}

impl SegmentList {
    /// Constructs a `SegmentList` (`SegmentList(SegmentInformation * = nullptr, bool = false)`).
    pub fn new(parent: Option<SegmentInformation>, b_relative: bool) -> Self {
        Self {
            segments: Vec::new(),
            total_length: 0,
            b_relative_mediatimes: b_relative,
            parent,
            init_segment: None,
            index_segment: None,
            timescale: None,
            duration: None,
            start_number: None,
            timeline: None,
        }
    }

    /// Sets the initialization segment (`Initializable<InitSegment>`).
    pub fn set_init_segment(&mut self, init: Option<InitSegment>) {
        self.init_segment = init;
    }

    /// Returns the initialization segment (`AbstractSegmentBaseType::getInitSegment`).
    pub fn get_init_segment(&self) -> Option<&InitSegment> {
        self.init_segment.as_ref()
    }

    /// Sets the index segment (`Indexable<IndexSegment>`).
    pub fn set_index_segment(&mut self, index: Option<IndexSegment>) {
        self.index_segment = index;
    }

    /// Returns the index segment (`AbstractSegmentBaseType::getIndexSegment`).
    pub fn get_index_segment(&self) -> Option<&IndexSegment> {
        self.index_segment.as_ref()
    }

    /// Sets the local `Timescale` attribute.
    pub fn set_timescale(&mut self, timescale: Timescale) {
        self.timescale = Some(timescale);
    }

    /// Sets the local scaled `Duration` attribute.
    pub fn set_duration(&mut self, duration: Stime) {
        self.duration = Some(duration);
    }

    /// Sets the local `StartNumber` attribute.
    pub fn set_start_number(&mut self, start_number: u64) {
        self.start_number = Some(start_number);
    }

    /// Sets the local `SegmentTimeline` attribute.
    pub fn set_timeline(&mut self, timeline: Option<SegmentTimeline>) {
        self.timeline = timeline;
    }

    /// Returns the local `SegmentTimeline` attribute if set.
    pub fn timeline(&self) -> Option<&SegmentTimeline> {
        self.timeline.as_ref()
    }

    /// Resolves `Timescale` from self or parent `SegmentInformation`.
    pub fn inherit_timescale(&self) -> Timescale {
        if let Some(ts) = self.timescale.filter(|ts| ts.is_valid()) {
            return ts;
        }
        if let Some(parent) = &self.parent {
            return parent.inherit_timescale();
        }
        Timescale::new(1)
    }

    /// Resolves scaled `Duration` from self or parent `SegmentInformation`.
    pub fn inherit_duration(&self) -> Stime {
        if let Some(d) = self.duration.filter(|&d| d > 0) {
            return d;
        }
        if let Some(parent) = &self.parent {
            return parent.inherit_duration();
        }
        0
    }

    /// Resolves `StartNumber` from self or parent `SegmentInformation`.
    pub fn inherit_start_number(&self) -> u64 {
        if let Some(n) = self.start_number {
            return n;
        }
        if let Some(parent) = &self.parent {
            return parent.inherit_start_number();
        }
        1
    }

    /// Resolves `SegmentTimeline` from self or parent `SegmentInformation`.
    pub fn inherit_segment_timeline(&self) -> Option<&SegmentTimeline> {
        if let Some(tl) = &self.timeline {
            return Some(tl);
        }
        if let Some(parent) = &self.parent {
            return parent.inherit_segment_timeline();
        }
        None
    }

    /// Returns an immutable slice of all media segments (`SegmentList::getSegments`).
    pub fn get_segments(&self) -> &[Segment] {
        &self.segments
    }

    /// Appends a segment and accumulates its duration (`SegmentList::addSegment`).
    pub fn add_segment(&mut self, seg: Segment) {
        self.total_length = self.total_length.saturating_add(seg.duration);
        self.segments.push(seg);
    }

    /// Updates this `SegmentList` with newly parsed segments from `updated` (`SegmentList::updateWith`).
    ///
    /// When `b_relative_mediatimes` is `true` and this list is non-empty, new segments are
    /// deduplicated against the current tail, restamped contiguously (accounting for sequence gaps
    /// when an inherited duration is available), and older segments preceding the update window
    /// are pruned. Otherwise the existing segment list is replaced with `updated`.
    pub fn update_with(&mut self, updated: &mut SegmentList, _restamp: bool) {
        let duration = self.inherit_duration();

        if let (Some(local_tl), Some(other_tl)) =
            (self.timeline.as_mut(), updated.timeline.as_mut())
        {
            local_tl.update_with(other_tl);
        }

        if updated.segments.is_empty() {
            return;
        }

        let restamp = self.b_relative_mediatimes;

        if !restamp || self.segments.is_empty() {
            if !self.segments.is_empty() {
                self.prune_by_segment_number(u64::MAX);
            }
            for seg in updated.segments.drain(..) {
                self.add_segment(seg);
            }
            updated.total_length = 0;
        } else {
            let (mut prev_start_time, mut prev_duration, mut prev_seq) = {
                let prev = self.segments.last().expect("checked non-empty above");
                (prev.start_time, prev.duration, prev.get_sequence_number())
            };
            let oldest = updated.segments[0].get_sequence_number();

            updated.prune_by_segment_number(prev_seq.saturating_add(1));

            if updated.segments.is_empty() {
                return;
            }

            for mut cur in updated.segments.drain(..) {
                cur.start_time = prev_start_time.saturating_add(prev_duration);
                let cur_seq = cur.get_sequence_number();
                if cur_seq != prev_seq.saturating_add(1) && prev_seq < cur_seq && duration > 0 {
                    let gap = cur_seq - prev_seq - 1;
                    let gap_time = (duration as i128).saturating_mul(gap as i128);
                    cur.start_time = (cur.start_time as i128).saturating_add(gap_time) as Stime;
                }
                prev_start_time = cur.start_time;
                prev_duration = cur.duration;
                prev_seq = cur_seq;
                self.add_segment(cur);
            }
            updated.total_length = 0;

            self.prune_by_segment_number(oldest);
        }
    }

    /// Prunes all leading segments with sequence numbers strictly below `to_below_num`
    /// (`SegmentList::pruneBySegmentNumber`).
    pub fn prune_by_segment_number(&mut self, to_below_num: u64) {
        let cut_idx = self
            .segments
            .iter()
            .position(|seg| seg.get_sequence_number() >= to_below_num)
            .unwrap_or(self.segments.len());
        if cut_idx == 0 {
            return;
        }
        for seg in self.segments.drain(..cut_idx) {
            self.total_length = self.total_length.saturating_sub(seg.duration);
        }
    }

    /// Prunes leading segments prior to the segment containing `time`
    /// (`SegmentList::pruneByPlaybackTime`).
    pub fn prune_by_playback_time(&mut self, time: VlcTick) {
        let timescale = self.inherit_timescale();
        if let Some(num) =
            find_segment_number_by_scaled_time(&self.segments, timescale.to_scaled(time))
        {
            self.prune_by_segment_number(num);
        }
    }

    /// Returns total scaled duration of the list or inherited timeline
    /// (`SegmentList::getTotalLength`).
    pub fn get_total_length(&self) -> Stime {
        if let Some(timeline) = self.inherit_segment_timeline() {
            return timeline.get_total_length();
        }
        self.total_length
    }

    /// Returns `true` if segment media times are relative (`SegmentList::hasRelativeMediaTimes`).
    pub const fn has_relative_media_times(&self) -> bool {
        self.b_relative_mediatimes
    }

    /// Returns total buffered playback time strictly ahead of sequence `cur_num`
    /// (`SegmentList::getMinAheadTime`).
    pub fn get_min_ahead_time(&self, cur_num: u64) -> VlcTick {
        if let Some(timeline) = self.inherit_segment_timeline() {
            let timescale = timeline.timescale().unwrap_or_else(|| self.inherit_timescale());
            return timescale.to_time(timeline.get_min_ahead_scaled_time(cur_num));
        }

        let timescale = self.inherit_timescale();
        let mut min_time: VlcTick = 0;
        for seg in &self.segments {
            if seg.get_sequence_number() > cur_num {
                min_time = min_time.saturating_add(timescale.to_time(seg.duration));
            }
        }
        min_time
    }

    /// Returns the media segment at sequence number `pos` (`SegmentList::getMediaSegment`).
    pub fn get_media_segment(&self, pos: u64) -> Option<&Segment> {
        if let Some(timeline) = self.inherit_segment_timeline() {
            let list_index = timeline.get_element_index_by_sequence(pos)?;
            return self.segments.get(list_index);
        }

        for seg in &self.segments {
            let seq = seg.get_sequence_number();
            if seq == pos {
                return Some(seg);
            } else if seq > pos {
                break;
            }
        }
        None
    }

    /// Returns the next available media segment at or after `pos`, along with its resolved
    /// sequence number and whether a sequence gap occurred (`SegmentList::getNextMediaSegment`).
    pub fn get_next_media_segment(&self, pos: u64) -> Option<(&Segment, u64, bool)> {
        if let Some(timeline) = self.inherit_segment_timeline() {
            let list_index = timeline.get_element_index_by_sequence(pos)?;
            let seg = self.segments.get(list_index)?;
            return Some((seg, pos, false));
        }

        for seg in &self.segments {
            let seq = seg.get_sequence_number();
            if seq >= pos {
                let gap = seq != pos;
                return Some((seg, seq, gap));
            }
        }
        None
    }

    /// Returns the starting segment sequence number (`SegmentList::getStartSegmentNumber`).
    pub fn get_start_segment_number(&self) -> u64 {
        if let Some(timeline) = self.inherit_segment_timeline() {
            return timeline.min_element_number();
        }
        if let Some(first) = self.segments.first() {
            first.get_sequence_number()
        } else {
            self.inherit_start_number()
        }
    }

    /// Resolves the segment sequence number corresponding to `time`
    /// (`SegmentList::getSegmentNumberByTime`).
    pub fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        if let Some(timeline) = self.inherit_segment_timeline() {
            let timescale = timeline.timescale().unwrap_or_else(|| self.inherit_timescale());
            let scaled = timescale.to_scaled(time);
            return Some(timeline.get_element_number_by_scaled_playback_time(scaled));
        }

        let timescale = self.inherit_timescale();
        if !timescale.is_valid() {
            return None;
        }
        let scaled = timescale.to_scaled(time);
        find_segment_number_by_scaled_time(&self.segments, scaled)
    }

    /// Resolves `(start_time, duration)` in `VlcTick` for segment `number`
    /// (`SegmentList::getPlaybackTimeDurationBySegmentNumber`).
    pub fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)> {
        if number == u64::MAX {
            return None;
        }

        let timescale: Timescale;
        let stime: Stime;
        let sduration: Stime;

        if let Some(timeline) = self.inherit_segment_timeline() {
            timescale = timeline.timescale().unwrap_or_else(|| self.inherit_timescale());
            let (t, d) = timeline.get_scaled_playback_time_duration_by_segment_number(number)?;
            stime = t;
            sduration = d;
        } else {
            timescale = self.inherit_timescale();
            let first = self.segments.first()?;
            if first.get_sequence_number() > number {
                return None;
            }

            let inherited_duration = self.inherit_duration();
            let mut acc_time = first.start_time;
            let mut acc_dur = 0;
            let mut found = false;

            for seg in &self.segments {
                acc_dur = if seg.duration != 0 {
                    seg.duration
                } else {
                    inherited_duration
                };
                if seg.get_sequence_number() == number {
                    found = true;
                    break;
                }
                acc_time = acc_time.saturating_add(acc_dur);
            }

            if !found {
                return None;
            }
            stime = acc_time;
            sduration = acc_dur;
        }

        Some((timescale.to_time(stime), timescale.to_time(sduration)))
    }

    /// Formats a human-readable debug dump of the segment list (`SegmentList::debug`).
    pub fn debug(&self, indent: usize) -> String {
        let mut lines = Vec::new();
        if let Some(init) = &self.init_segment {
            lines.push(init.debug(indent));
        }
        if let Some(index) = &self.index_segment {
            lines.push(index.debug(indent));
        }
        for seg in &self.segments {
            lines.push(seg.debug(indent));
        }
        if let Some(tl) = &self.timeline {
            lines.push(tl.debug(indent + 1));
        }
        lines.join("\n")
    }
}

impl AbstractSegmentBaseType for SegmentList {
    fn get_min_ahead_time(&self, cur_num: u64) -> VlcTick {
        SegmentList::get_min_ahead_time(self, cur_num)
    }

    fn get_media_segment(&self, pos: u64) -> Option<&Segment> {
        SegmentList::get_media_segment(self, pos)
    }

    fn get_init_segment(&self) -> Option<&InitSegment> {
        SegmentList::get_init_segment(self)
    }

    fn get_index_segment(&self) -> Option<&IndexSegment> {
        SegmentList::get_index_segment(self)
    }

    fn get_next_media_segment(&self, pos: u64) -> Option<(&Segment, u64, bool)> {
        SegmentList::get_next_media_segment(self, pos)
    }

    fn get_start_segment_number(&self) -> u64 {
        SegmentList::get_start_segment_number(self)
    }

    fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        SegmentList::get_segment_number_by_time(self, time)
    }

    fn get_playback_time_duration_by_segment_number(&self, number: u64) -> Option<(VlcTick, VlcTick)> {
        SegmentList::get_playback_time_duration_by_segment_number(self, number)
    }

    fn debug(&self, indent: usize) -> String {
        SegmentList::debug(self, indent)
    }
}

impl AbstractMultipleSegmentBaseType for SegmentList {
    fn update_with(&mut self, updated: &mut Self, restamp: bool) {
        SegmentList::update_with(self, updated, restamp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_segment_list(relative: bool, scale: u64) -> SegmentList {
        let mut parent = SegmentInformation::new();
        parent.timescale = Some(Timescale::new(scale));
        parent.duration = Some(2 * scale as Stime);
        parent.start_number = Some(10);
        SegmentList::new(Some(parent), relative)
    }

    #[test]
    fn segment_list_lookup_gap_and_ahead_time() {
        let mut list = make_segment_list(false, 1_000);
        assert_eq!(list.get_start_segment_number(), 10);
        assert!(!list.has_relative_media_times());

        list.add_segment(Segment::with_timing(10, 0, 2_000, "seg10.m4s"));
        list.add_segment(Segment::with_timing(12, 4_000, 3_000, "seg12.m4s"));
        list.add_segment(Segment::with_timing(13, 7_000, 2_500, "seg13.m4s"));

        assert_eq!(list.get_segments().len(), 3);
        assert_eq!(list.get_total_length(), 7_500);
        assert_eq!(list.get_start_segment_number(), 10);

        assert_eq!(
            list.get_media_segment(12).map(Segment::get_source_url),
            Some("seg12.m4s")
        );
        assert!(list.get_media_segment(11).is_none());

        let (next_seg, new_pos, gap) = list.get_next_media_segment(11).unwrap();
        assert_eq!(next_seg.get_source_url(), "seg12.m4s");
        assert_eq!(new_pos, 12);
        assert!(gap);

        assert_eq!(list.get_min_ahead_time(10), vlc_tick_from_ms(5_500));
        assert_eq!(list.get_min_ahead_time(13), 0);
    }

    #[test]
    fn segment_list_time_queries_and_pruning() {
        let mut list = make_segment_list(false, 1_000);
        list.add_segment(Segment::with_timing(1, 0, 2_000, "s1.m4s"));
        list.add_segment(Segment::with_timing(2, 2_000, 2_000, "s2.m4s"));
        list.add_segment(Segment::with_timing(3, 4_000, 3_000, "s3.m4s"));

        assert_eq!(list.get_segment_number_by_time(vlc_tick_from_ms(2_500)), Some(2));
        assert_eq!(
            list.get_playback_time_duration_by_segment_number(3),
            Some((vlc_tick_from_sec(4), vlc_tick_from_sec(3)))
        );
        assert_eq!(list.get_playback_time_duration_by_segment_number(u64::MAX), None);

        list.prune_by_playback_time(vlc_tick_from_ms(2_500));
        assert_eq!(list.get_segments().len(), 2);
        assert_eq!(list.get_start_segment_number(), 2);
        assert_eq!(list.get_total_length(), 5_000);

        list.prune_by_segment_number(3);
        assert_eq!(list.get_segments().len(), 1);
        assert_eq!(list.get_total_length(), 3_000);
    }

    #[test]
    fn segment_list_update_with_relative_mediatimes_restamps_and_prunes() {
        let mut list = make_segment_list(true, 1_000);
        assert!(list.has_relative_media_times());

        list.add_segment(Segment::with_timing(1, 10_000, 2_000, "s1.m4s"));
        list.add_segment(Segment::with_timing(2, 12_000, 2_000, "s2.m4s"));

        let mut updated = make_segment_list(true, 1_000);
        updated.add_segment(Segment::with_timing(2, 0, 2_000, "s2-new.m4s"));
        updated.add_segment(Segment::with_timing(3, 0, 2_000, "s3.m4s"));
        // Sequence 4 is skipped; inherited duration (2_000) advances start_time across the gap.
        updated.add_segment(Segment::with_timing(5, 0, 2_000, "s5.m4s"));

        list.update_with(&mut updated, true);
        assert!(updated.get_segments().is_empty());
        assert_eq!(list.get_segments().len(), 3);
        assert_eq!(list.get_segments()[0].get_sequence_number(), 2);
        assert_eq!(list.get_segments()[0].start_time, 12_000);
        assert_eq!(list.get_segments()[1].get_sequence_number(), 3);
        assert_eq!(list.get_segments()[1].start_time, 14_000);
        assert_eq!(list.get_segments()[2].get_sequence_number(), 5);
        assert_eq!(list.get_segments()[2].start_time, 18_000);
        assert_eq!(list.get_total_length(), 6_000);
    }

    #[test]
    fn segment_list_with_timeline_delegation_and_debug() {
        let mut tl = SegmentTimeline::new();
        tl.set_timescale(Timescale::new(100));
        tl.add_element(5, 200, 2, 1_000);

        let mut list = SegmentList::new(None, false);
        list.set_init_segment(Some(InitSegment::new("init.mp4")));
        list.set_timeline(Some(tl));
        list.add_segment(Segment::with_timing(5, 0, 200, "t0.m4s"));

        let base: &dyn AbstractSegmentBaseType = &list;
        assert_eq!(base.get_start_segment_number(), 5);
        assert_eq!(list.get_total_length(), 600);
        assert_eq!(base.get_segment_number_by_time(vlc_tick_from_sec(13)), Some(6));
        assert_eq!(
            base.get_playback_time_duration_by_segment_number(7),
            Some((vlc_tick_from_sec(14), vlc_tick_from_sec(2)))
        );
        assert_eq!(base.get_min_ahead_time(5), vlc_tick_from_sec(4));
        assert_eq!(
            base.get_media_segment(6).map(Segment::get_source_url),
            Some("t0.m4s")
        );

        let dump = base.debug(1);
        assert!(dump.contains("InitSegment"));
        assert!(dump.contains("Timeline"));
        assert!(dump.contains("Element #5"));
    }
}
