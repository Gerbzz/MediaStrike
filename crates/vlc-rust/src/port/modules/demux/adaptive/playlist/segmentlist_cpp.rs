//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/SegmentList.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/demux/adaptive/playlist/SegmentList.cpp` (and `SegmentList.h`)
//! - Copyright (C) 2010 - 2012 Klagenfurt University
//! - Authors: Christopher Mueller <christopher.mueller@itec.uni-klu.ac.at>
//!            Christian Timmerer  <christian.timmerer@itec.uni-klu.ac.at>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later as distributed in `videolan/vlc`.

use std::fmt;

use crate::prelude::*;

/// Scaled media timestamp (`adaptive::stime_t` in `Time.hpp`).
pub type ScaledTime = i64;

/// Sentinel segment number (`std::numeric_limits<uint64_t>::max()`).
pub const INVALID_SEGMENT_NUMBER: u64 = u64::MAX;

/// Adaptive media timescale (`adaptive::Timescale` in `Time.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Timescale(pub u64);

impl Timescale {
    /// Creates a new timescale with `scale` ticks per second (`0` is invalid).
    pub const fn new(scale: u64) -> Self {
        Self(scale)
    }

    /// Returns `true` when the timescale denominator is non-zero.
    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }

    /// Returns the underlying integer scale value.
    pub const fn scale(self) -> u64 {
        self.0
    }

    /// Converts scaled time `t` into microsecond-precision `VlcTick` (`Timescale::ToTime`).
    pub fn to_time(self, t: ScaledTime) -> VlcTick {
        if self.0 == 0 {
            return 0;
        }
        let scale = self.0 as i128;
        let t = t as i128;
        let v = t / scale;
        let r = t % scale;
        let ticks = v
            .saturating_mul(CLOCK_FREQ as i128)
            .saturating_add((r.saturating_mul(CLOCK_FREQ as i128)) / scale);
        ticks.clamp(i64::MIN as i128, i64::MAX as i128) as VlcTick
    }

    /// Converts `VlcTick` `t` into scaled time (`Timescale::ToScaled`).
    pub fn to_scaled(self, t: VlcTick) -> ScaledTime {
        if self.0 == 0 {
            return 0;
        }
        let scale = self.0 as i128;
        let t = t as i128;
        let freq = CLOCK_FREQ as i128;
        let v = t / freq;
        let r = t % freq;
        let scaled = v
            .saturating_mul(scale)
            .saturating_add((r.saturating_mul(scale)) / freq);
        scaled.clamp(i64::MIN as i128, i64::MAX as i128) as ScaledTime
    }
}

/// Media segment entry (`adaptive::playlist::Segment` / `ISegment` in `Segment.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub start_time: ScaledTime,
    pub duration: ScaledTime,
    pub discontinuity: bool,
    pub sequence: u64,
    pub discontinuity_sequence_number: u64,
    pub display_time: VlcTick,
    pub source_url: String,
    pub byte_range: Option<(usize, usize)>,
    pub parent_id: Option<u64>,
}

impl Default for Segment {
    fn default() -> Self {
        Self {
            start_time: 0,
            duration: 0,
            discontinuity: false,
            sequence: 0,
            discontinuity_sequence_number: 0,
            display_time: VLC_TICK_INVALID,
            source_url: String::new(),
            byte_range: None,
            parent_id: None,
        }
    }
}

impl Segment {
    /// Creates a new segment with sequence number, scaled start time, and scaled duration.
    pub fn new(sequence: u64, start_time: ScaledTime, duration: ScaledTime) -> Self {
        Self {
            start_time,
            duration,
            sequence,
            ..Self::default()
        }
    }

    /// Attaches a source URL to this segment.
    pub fn with_url(mut self, url: impl Into<String>) -> Self {
        self.source_url = url.into();
        self
    }

    /// Sets the owning `SegmentInformation` identifier (`ISegment::setParent`).
    pub fn set_parent(&mut self, parent_id: Option<u64>) {
        self.parent_id = parent_id;
    }

    /// Returns the segment sequence number (`ISegment::getSequenceNumber`).
    pub const fn sequence_number(&self) -> u64 {
        self.sequence
    }

    /// Sets the segment sequence number (`ISegment::setSequenceNumber`).
    pub fn set_sequence_number(&mut self, sequence: u64) {
        self.sequence = sequence;
    }

    /// Sets an inclusive `[start, end]` byte range (`ISegment::setByteRange`).
    pub fn set_byte_range(&mut self, start: usize, end: usize) {
        self.byte_range = Some((start, end));
    }

    /// Checks whether `byte` lies within the segment's byte range (`ISegment::contains`).
    pub fn contains_byte(&self, byte: usize) -> bool {
        match self.byte_range {
            Some((start, end)) => byte >= start && byte <= end,
            None => false,
        }
    }

    /// Formats debug description lines (`Segment::debug`).
    pub fn debug_lines(&self, indent: usize) -> Vec<String> {
        let pad = " ".repeat(indent);
        let range = match self.byte_range {
            Some((s, e)) => format!(" [{s}..{e}]"),
            None => String::new(),
        };
        let url = if self.source_url.is_empty() {
            "<empty>"
        } else {
            self.source_url.as_str()
        };
        vec![format!(
            "{pad}Segment #{seq} t={start} d={dur}{range} url={url}",
            seq = self.sequence,
            start = self.start_time,
            dur = self.duration
        )]
    }
}

/// Element within a `SegmentTimeline` (`SegmentTimeline::Element`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineElement {
    pub t: ScaledTime,
    pub d: ScaledTime,
    pub r: u64,
    pub number: u64,
}

impl TimelineElement {
    /// Creates a new timeline element (`Element(number, d, r, t)`).
    pub const fn new(number: u64, d: ScaledTime, r: u64, t: ScaledTime) -> Self {
        Self { t, d, r, number }
    }

    /// Returns `true` if scaled `time` falls inside `[t, t + (r + 1) * d)` (`Element::contains`).
    pub fn contains(&self, time: ScaledTime) -> bool {
        if self.d <= 0 {
            return false;
        }
        let span = (self.r as i128).saturating_add(1).saturating_mul(self.d as i128);
        let end = (self.t as i128).saturating_add(span);
        (time as i128) >= (self.t as i128) && (time as i128) < end
    }

    /// Formats debug line (`SegmentTimeline::Element::debug`).
    pub fn debug_line(&self, indent: usize) -> String {
        let pad = " ".repeat(indent.saturating_add(1));
        format!(
            "{pad}Element #{num} d={d} r={r} @t={t}",
            num = self.number,
            d = self.d,
            r = self.r,
            t = self.t
        )
    }
}

/// MPEG-DASH `SegmentTimeline` model used by `SegmentList`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SegmentTimeline {
    elements: Vec<TimelineElement>,
    total_length: ScaledTime,
    timescale: Option<Timescale>,
}

impl SegmentTimeline {
    /// Creates an empty `SegmentTimeline`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets an explicit `Timescale` attribute on this timeline node.
    pub fn set_timescale(&mut self, timescale: Option<Timescale>) {
        self.timescale = timescale;
    }

    /// Returns the timeline's own valid `Timescale`, if set.
    pub fn own_timescale(&self) -> Option<Timescale> {
        self.timescale.filter(|ts| ts.is_valid())
    }

    /// Appends a timeline element (`SegmentTimeline::addElement`).
    pub fn add_element(&mut self, number: u64, d: ScaledTime, r: u64, mut t: ScaledTime) {
        if t == 0 {
            if let Some(prev) = self.elements.last() {
                let prev_span =
                    (prev.d as i128).saturating_mul((prev.r as i128).saturating_add(1));
                t = ((prev.t as i128).saturating_add(prev_span))
                    .clamp(i64::MIN as i128, i64::MAX as i128) as ScaledTime;
            }
        }
        self.elements.push(TimelineElement::new(number, d, r, t));
        let added = (d as i128).saturating_mul((r as i128).saturating_add(1));
        self.total_length = ((self.total_length as i128).saturating_add(added))
            .clamp(i64::MIN as i128, i64::MAX as i128) as ScaledTime;
    }

    /// Returns the read-only slice of timeline elements.
    pub fn elements(&self) -> &[TimelineElement] {
        &self.elements
    }

    /// Returns total scaled length (`SegmentTimeline::getTotalLength`).
    pub const fn total_length(&self) -> ScaledTime {
        self.total_length
    }

    /// Returns minimum sequence number in the timeline (`SegmentTimeline::minElementNumber`).
    pub fn min_element_number(&self) -> u64 {
        self.elements.first().map_or(0, |el| el.number)
    }

    /// Returns maximum sequence number in the timeline (`SegmentTimeline::maxElementNumber`).
    pub fn max_element_number(&self) -> u64 {
        self.elements
            .last()
            .map_or(0, |el| el.number.saturating_add(el.r))
    }

    /// Returns the element index matching sequence `number` (`SegmentTimeline::getElementIndexBySequence`).
    pub fn get_element_index_by_sequence(&self, number: u64) -> Option<usize> {
        for (idx, el) in self.elements.iter().enumerate() {
            if number >= el.number && number <= el.number.saturating_add(el.r) {
                return Some(idx);
            }
        }
        None
    }

    /// Returns scaled `(time, duration)` for `number` (`SegmentTimeline::getScaledPlaybackTimeDurationBySegmentNumber`).
    pub fn get_scaled_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(ScaledTime, ScaledTime)> {
        for el in &self.elements {
            if number >= el.number && number <= el.number.saturating_add(el.r) {
                let offset = (number - el.number) as i128;
                let time = ((el.t as i128).saturating_add((el.d as i128).saturating_mul(offset)))
                    .clamp(i64::MIN as i128, i64::MAX as i128) as ScaledTime;
                return Some((time, el.d));
            }
        }
        None
    }

    /// Returns scaled playback time for `number`, or `0` if absent.
    pub fn get_scaled_playback_time_by_element_number(&self, number: u64) -> ScaledTime {
        self.get_scaled_playback_time_duration_by_segment_number(number)
            .map_or(0, |(t, _)| t)
    }

    /// Returns minimum buffered scaled time ahead of `number` (`SegmentTimeline::getMinAheadScaledTime`).
    pub fn get_min_ahead_scaled_time(&self, number: u64) -> ScaledTime {
        if self.elements.is_empty()
            || self.min_element_number() > number
            || self.max_element_number() < number
        {
            return 0;
        }

        let mut total_scaled: i128 = 0;
        for el in self.elements.iter().rev() {
            let max_num = el.number.saturating_add(el.r);
            if number > max_num {
                break;
            } else if number < el.number {
                total_scaled = total_scaled
                    .saturating_add((el.d as i128).saturating_mul((el.r as i128).saturating_add(1)));
            } else {
                let rem = (max_num - number) as i128;
                total_scaled = total_scaled.saturating_add((el.d as i128).saturating_mul(rem));
            }
        }
        total_scaled.clamp(i64::MIN as i128, i64::MAX as i128) as ScaledTime
    }

    /// Finds the element sequence number for scaled playback `scaled` (`SegmentTimeline::getElementNumberByScaledPlaybackTime`).
    pub fn get_element_number_by_scaled_playback_time(&self, scaled: ScaledTime) -> u64 {
        if self.elements.is_empty() {
            return 0;
        }

        let mut prev: Option<&TimelineElement> = None;
        for el in &self.elements {
            if scaled >= el.t {
                let span = (el.d as i128).saturating_mul((el.r as i128).saturating_add(1));
                let end = (el.t as i128).saturating_add(span);
                if (scaled as i128) < end {
                    if el.d > 0 {
                        let offset = ((scaled as i128) - (el.t as i128)) / (el.d as i128);
                        return el.number.saturating_add(offset as u64);
                    }
                    return el.number;
                }
            } else {
                return match prev {
                    Some(p) => p.number.saturating_add(p.r),
                    None => el.number,
                };
            }
            prev = Some(el);
        }

        prev.map_or(0, |p| p.number.saturating_add(p.r))
    }

    /// Prunes elements strictly below sequence `number` (`SegmentTimeline::pruneBySequenceNumber`).
    pub fn prune_by_sequence_number(&mut self, number: u64) -> usize {
        let mut pruned_now: usize = 0;
        while let Some(front) = self.elements.first_mut() {
            if front.number >= number {
                break;
            } else if front.number.saturating_add(front.r) >= number {
                let count = number - front.number;
                front.number = front.number.saturating_add(count);
                let delta = (count as i128).saturating_mul(front.d as i128);
                front.t = ((front.t as i128).saturating_add(delta))
                    .clamp(i64::MIN as i128, i64::MAX as i128) as ScaledTime;
                front.r -= count;
                pruned_now = pruned_now.saturating_add(count as usize);
                self.total_length = ((self.total_length as i128).saturating_sub(delta))
                    .clamp(i64::MIN as i128, i64::MAX as i128)
                    as ScaledTime;
                break;
            } else {
                let el = self.elements.remove(0);
                let count = el.r.saturating_add(1);
                pruned_now = pruned_now.saturating_add(count as usize);
                let delta = (el.d as i128).saturating_mul(count as i128);
                self.total_length = ((self.total_length as i128).saturating_sub(delta))
                    .clamp(i64::MIN as i128, i64::MAX as i128)
                    as ScaledTime;
            }
        }
        pruned_now
    }

    /// Merges updates from `other` into `self` (`SegmentTimeline::updateWith`).
    pub fn update_with(&mut self, other: &mut SegmentTimeline) {
        if self.elements.is_empty() {
            for el in other.elements.drain(..) {
                let delta = (el.d as i128).saturating_mul((el.r as i128).saturating_add(1));
                self.total_length = ((self.total_length as i128).saturating_add(delta))
                    .clamp(i64::MIN as i128, i64::MAX as i128)
                    as ScaledTime;
                self.elements.push(el);
            }
            other.total_length = 0;
            return;
        }

        for mut el in other.elements.drain(..) {
            let last = self
                .elements
                .last_mut()
                .expect("elements is non-empty after early return");
            if last.contains(el.t) {
                if last.d > 0 {
                    let count = ((el.t - last.t) / last.d) as u64;
                    let old_span =
                        (last.d as i128).saturating_mul((last.r as i128).saturating_add(1));
                    last.r = last.r.max(el.r.saturating_add(count));
                    let new_span =
                        (last.d as i128).saturating_mul((last.r as i128).saturating_add(1));
                    self.total_length = ((self.total_length as i128)
                        .saturating_sub(old_span)
                        .saturating_add(new_span))
                    .clamp(i64::MIN as i128, i64::MAX as i128)
                        as ScaledTime;
                }
            } else if el.t < last.t {
                // Already covered by an earlier time window; discard.
            } else {
                let span = (el.d as i128).saturating_mul((el.r as i128).saturating_add(1));
                self.total_length = ((self.total_length as i128).saturating_add(span))
                    .clamp(i64::MIN as i128, i64::MAX as i128)
                    as ScaledTime;
                el.number = last.number.saturating_add(last.r).saturating_add(1);
                self.elements.push(el);
            }
        }
        other.total_length = 0;
    }

    /// Formats debug lines (`SegmentTimeline::debug`).
    pub fn debug_lines(&self, indent: usize) -> Vec<String> {
        let mut out = Vec::with_capacity(self.elements.len().saturating_add(1));
        out.push(format!("{}Timeline", " ".repeat(indent)));
        for el in &self.elements {
            out.push(el.debug_line(indent.saturating_add(1)));
        }
        out
    }
}

/// Inherited playlist attributes supplied by ancestor `SegmentInformation` nodes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InheritedAttributes {
    pub timescale: Option<Timescale>,
    pub duration: Option<ScaledTime>,
    pub start_number: Option<u64>,
    pub timeline: Option<SegmentTimeline>,
}

/// Result returned by [`SegmentList::get_next_media_segment`].
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct NextMediaSegment<'a> {
    pub segment: &'a Segment,
    pub new_pos: u64,
    pub gap: bool,
}

/// Pure-Rust port of `adaptive::playlist::SegmentList` (`modules/demux/adaptive/playlist/SegmentList.cpp`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SegmentList {
    segments: Vec<Segment>,
    total_length: ScaledTime,
    b_relative_mediatimes: bool,
    parent_id: Option<u64>,
    timescale: Option<Timescale>,
    duration: Option<ScaledTime>,
    start_number: Option<u64>,
    timeline: Option<SegmentTimeline>,
    init_segment: Option<Segment>,
    index_segment: Option<Segment>,
    inherited: InheritedAttributes,
}

impl fmt::Display for SegmentList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (idx, line) in self.debug_lines(0).iter().enumerate() {
            if idx > 0 {
                writeln!(f)?;
            }
            f.write_str(line)?;
        }
        Ok(())
    }
}

impl SegmentList {
    /// Constructs a new `SegmentList` (`SegmentList::SegmentList`).
    pub fn new(parent_id: Option<u64>, b_relative: bool) -> Self {
        Self {
            segments: Vec::new(),
            total_length: 0,
            b_relative_mediatimes: b_relative,
            parent_id,
            timescale: None,
            duration: None,
            start_number: None,
            timeline: None,
            init_segment: None,
            index_segment: None,
            inherited: InheritedAttributes::default(),
        }
    }

    /// Configures inherited attributes from parent `SegmentInformation` nodes.
    pub fn set_inherited(&mut self, inherited: InheritedAttributes) {
        self.inherited = inherited;
    }

    /// Sets the `Timescale` attribute directly on this `SegmentList`.
    pub fn set_timescale(&mut self, timescale: Option<Timescale>) {
        self.timescale = timescale;
    }

    /// Sets the `Duration` attribute directly on this `SegmentList`.
    pub fn set_duration(&mut self, duration: Option<ScaledTime>) {
        self.duration = duration;
    }

    /// Sets the `StartNumber` attribute directly on this `SegmentList`.
    pub fn set_start_number(&mut self, start_number: Option<u64>) {
        self.start_number = start_number;
    }

    /// Sets the `SegmentTimeline` attribute directly on this `SegmentList`.
    pub fn set_timeline(&mut self, timeline: Option<SegmentTimeline>) {
        self.timeline = timeline;
    }

    /// Sets the initialization segment (`Initializable<InitSegment>`).
    pub fn set_init_segment(&mut self, init_segment: Option<Segment>) {
        self.init_segment = init_segment;
    }

    /// Sets the index segment (`Indexable<IndexSegment>`).
    pub fn set_index_segment(&mut self, index_segment: Option<Segment>) {
        self.index_segment = index_segment;
    }

    /// Returns the initialization segment, if any (`AbstractSegmentBaseType::getInitSegment`).
    pub fn init_segment(&self) -> Option<&Segment> {
        self.init_segment.as_ref()
    }

    /// Returns the index segment, if any (`AbstractSegmentBaseType::getIndexSegment`).
    pub fn index_segment(&self) -> Option<&Segment> {
        self.index_segment.as_ref()
    }

    /// Resolves `inheritTimescale()` (`TimescaleAttr::isValid()` checks `scale != 0`, default `Timescale(1)`).
    pub fn inherit_timescale(&self) -> Timescale {
        if let Some(ts) = self.timescale {
            if ts.is_valid() {
                return ts;
            }
        }
        if let Some(ts) = self.inherited.timescale {
            if ts.is_valid() {
                return ts;
            }
        }
        Timescale::new(1)
    }

    /// Resolves `inheritDuration()` (`DurationAttr::isValid()` checks `value > 0`, default `0`).
    pub fn inherit_duration(&self) -> ScaledTime {
        if let Some(d) = self.duration {
            if d > 0 {
                return d;
            }
        }
        if let Some(d) = self.inherited.duration {
            if d > 0 {
                return d;
            }
        }
        0
    }

    /// Resolves `inheritStartNumber()` (default `INVALID_SEGMENT_NUMBER`).
    pub fn inherit_start_number(&self) -> u64 {
        self.start_number
            .or(self.inherited.start_number)
            .unwrap_or(INVALID_SEGMENT_NUMBER)
    }

    /// Resolves `inheritSegmentTimeline()`.
    pub fn inherit_segment_timeline(&self) -> Option<&SegmentTimeline> {
        self.timeline
            .as_ref()
            .or(self.inherited.timeline.as_ref())
    }

    /// Resolves `timeline->inheritTimescale()` by checking timeline's own timescale then `self`.
    fn timeline_timescale(&self, timeline: &SegmentTimeline) -> Timescale {
        timeline
            .own_timescale()
            .unwrap_or_else(|| self.inherit_timescale())
    }

    /// Returns the slice of media segments (`SegmentList::getSegments`).
    pub fn get_segments(&self) -> &[Segment] {
        &self.segments
    }

    /// Finds a media segment by exact sequence `number` (`SegmentList::getMediaSegment`).
    pub fn get_media_segment(&self, number: u64) -> Option<&Segment> {
        if let Some(timeline) = self.inherit_segment_timeline() {
            let list_index = timeline.get_element_index_by_sequence(number)?;
            return self.segments.get(list_index);
        }

        for seg in &self.segments {
            if seg.sequence_number() == number {
                return Some(seg);
            } else if seg.sequence_number() > number {
                break;
            }
        }
        None
    }

    /// Adds a segment and updates `total_length` (`SegmentList::addSegment`).
    pub fn add_segment(&mut self, mut seg: Segment) {
        seg.set_parent(self.parent_id);
        self.total_length = self.total_length.saturating_add(seg.duration);
        self.segments.push(seg);
    }

    /// Merges an updated `SegmentList` into `self` (`SegmentList::updateWith`).
    ///
    /// Note: Matches upstream `SegmentList.cpp` line 102 where `b_restamp` is
    /// overridden by `self.b_relative_mediatimes`.
    pub fn update_with(&mut self, updated: &mut SegmentList, _b_restamp: bool) {
        let duration = self.inherit_duration();

        // AbstractMultipleSegmentBaseType::updateWith(updated_)
        if let (Some(local_tl), Some(other_tl)) =
            (self.timeline.as_mut(), updated.timeline.as_mut())
        {
            local_tl.update_with(other_tl);
        }

        if updated.segments.is_empty() {
            return;
        }

        let b_restamp = self.b_relative_mediatimes;

        if !b_restamp || self.segments.is_empty() {
            if !self.segments.is_empty() {
                self.prune_by_segment_number(INVALID_SEGMENT_NUMBER);
            }
            debug_assert!(self.segments.is_empty());
            for seg in updated.segments.drain(..) {
                self.add_segment(seg);
            }
            updated.total_length = 0;
        } else {
            let (mut prev_start_time, mut prev_duration, mut prev_seq) = {
                let last = self
                    .segments
                    .last()
                    .expect("segments is non-empty in else branch");
                (last.start_time, last.duration, last.sequence_number())
            };
            let oldest = updated
                .segments
                .first()
                .expect("updated.segments is non-empty")
                .sequence_number();

            // Filter out known segments from the update
            updated.prune_by_segment_number(prev_seq.saturating_add(1));

            if updated.segments.is_empty() {
                return;
            }

            // Merge update with current list
            for mut cur in updated.segments.drain(..) {
                cur.start_time = prev_start_time.saturating_add(prev_duration);
                // Not continuous
                if cur.sequence_number() != prev_seq.saturating_add(1) {
                    debug_assert!(prev_seq < cur.sequence_number());
                    debug_assert!(duration != 0);
                    if prev_seq < cur.sequence_number() && duration != 0 {
                        let gap = cur.sequence_number() - prev_seq - 1;
                        let offset = (duration as i128).saturating_mul(gap as i128);
                        cur.start_time = ((cur.start_time as i128).saturating_add(offset))
                            .clamp(i64::MIN as i128, i64::MAX as i128)
                            as ScaledTime;
                    }
                }
                prev_start_time = cur.start_time;
                prev_duration = cur.duration;
                prev_seq = cur.sequence_number();
                self.add_segment(cur);
            }
            updated.total_length = 0;

            // Prune previous list using update window start
            self.prune_by_segment_number(oldest);
        }
    }

    /// Prunes segments earlier than the segment containing playback `time` (`SegmentList::pruneByPlaybackTime`).
    pub fn prune_by_playback_time(&mut self, time: VlcTick) {
        let timescale = self.inherit_timescale();
        let num = Self::find_segment_number_by_scaled_time(&self.segments, timescale.to_scaled(time));
        if num != INVALID_SEGMENT_NUMBER {
            self.prune_by_segment_number(num);
        }
    }

    /// Prunes all leading segments with sequence number `< to_below_num` (`SegmentList::pruneBySegmentNumber`).
    pub fn prune_by_segment_number(&mut self, to_below_num: u64) {
        let mut cut = 0;
        for seg in &self.segments {
            if seg.sequence_number() >= to_below_num {
                break;
            }
            self.total_length = self.total_length.saturating_sub(seg.duration);
            cut += 1;
        }
        if cut > 0 {
            self.segments.drain(..cut);
        }
    }

    /// Computes playback `(start_time, duration)` for segment `number` (`SegmentList::getPlaybackTimeDurationBySegmentNumber`).
    pub fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)> {
        if number == INVALID_SEGMENT_NUMBER {
            return None;
        }

        let timescale: Timescale;
        let mut stime: ScaledTime;
        let mut sduration: ScaledTime;

        if let Some(timeline) = self.inherit_segment_timeline() {
            timescale = self.timeline_timescale(timeline);
            (stime, sduration) = timeline.get_scaled_playback_time_duration_by_segment_number(number)?;
        } else {
            timescale = self.inherit_timescale();

            let first = self.segments.first()?;
            if first.sequence_number() > number {
                return None;
            }

            let mut found = false;
            stime = first.start_time;
            sduration = 0;
            for seg in &self.segments {
                sduration = if seg.duration != 0 {
                    seg.duration
                } else {
                    self.inherit_duration()
                };

                // Assuming there won't be any discontinuity in sequence
                if seg.sequence_number() == number {
                    found = true;
                    break;
                }

                stime = stime.saturating_add(sduration);
            }

            if !found {
                return None;
            }
        }

        Some((timescale.to_time(stime), timescale.to_time(sduration)))
    }

    /// Returns total scaled duration (`SegmentList::getTotalLength`).
    pub fn get_total_length(&self) -> ScaledTime {
        if let Some(timeline) = self.inherit_segment_timeline() {
            return timeline.total_length();
        }
        self.total_length
    }

    /// Returns whether relative media times are enabled (`SegmentList::hasRelativeMediaTimes`).
    pub const fn has_relative_media_times(&self) -> bool {
        self.b_relative_mediatimes
    }

    /// Returns total buffered duration ahead of `cur_num` (`SegmentList::getMinAheadTime`).
    pub fn get_min_ahead_time(&self, cur_num: u64) -> VlcTick {
        if let Some(timeline) = self.inherit_segment_timeline() {
            let timescale = self.timeline_timescale(timeline);
            return timescale.to_time(timeline.get_min_ahead_scaled_time(cur_num));
        }

        let mut min_time: VlcTick = 0;
        let timescale = self.inherit_timescale();
        for seg in &self.segments {
            if seg.sequence_number() > cur_num {
                min_time = min_time.saturating_add(timescale.to_time(seg.duration));
            }
        }
        min_time
    }

    /// Finds the next media segment at or after sequence `pos` (`SegmentList::getNextMediaSegment`).
    pub fn get_next_media_segment(&self, pos: u64) -> Option<NextMediaSegment<'_>> {
        if let Some(timeline) = self.inherit_segment_timeline() {
            let list_index = timeline.get_element_index_by_sequence(pos)?;
            let segment = self.segments.get(list_index)?;
            return Some(NextMediaSegment {
                segment,
                new_pos: pos,
                gap: false,
            });
        }

        for seg in &self.segments {
            if seg.sequence_number() >= pos {
                let new_pos = seg.sequence_number();
                return Some(NextMediaSegment {
                    segment: seg,
                    new_pos,
                    gap: new_pos != pos,
                });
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
            first.sequence_number()
        } else {
            self.inherit_start_number()
        }
    }

    /// Resolves segment sequence number for playback `time` (`SegmentList::getSegmentNumberByTime`).
    pub fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        if let Some(timeline) = self.inherit_segment_timeline() {
            let timescale = self.timeline_timescale(timeline);
            let st = timescale.to_scaled(time);
            return Some(timeline.get_element_number_by_scaled_playback_time(st));
        }

        let timescale = self.inherit_timescale();
        if !timescale.is_valid() {
            return None;
        }
        let st = timescale.to_scaled(time);
        let num = Self::find_segment_number_by_scaled_time(&self.segments, st);
        if num == INVALID_SEGMENT_NUMBER {
            None
        } else {
            Some(num)
        }
    }

    /// Formats debug lines (`SegmentList::debug`).
    pub fn debug_lines(&self, indent: usize) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(init) = &self.init_segment {
            out.extend(init.debug_lines(indent));
        }
        if let Some(index) = &self.index_segment {
            out.extend(index.debug_lines(indent));
        }
        for seg in &self.segments {
            out.extend(seg.debug_lines(indent));
        }
        if let Some(timeline) = &self.timeline {
            out.extend(timeline.debug_lines(indent.saturating_add(1)));
        }
        out
    }

    /// Locates the segment covering scaled `time` (`AbstractSegmentBaseType::findSegmentByScaledTime`).
    pub fn find_segment_by_scaled_time(
        segments: &[Segment],
        time: ScaledTime,
    ) -> Option<&Segment> {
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

    /// Locates the segment sequence number covering scaled `time` (`AbstractSegmentBaseType::findSegmentNumberByScaledTime`).
    pub fn find_segment_number_by_scaled_time(
        segments: &[Segment],
        time: ScaledTime,
    ) -> u64 {
        Self::find_segment_by_scaled_time(segments, time)
            .map_or(INVALID_SEGMENT_NUMBER, Segment::sequence_number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timescale_round_trip_and_invalid() {
        let zero = Timescale::new(0);
        assert!(!zero.is_valid());
        assert_eq!(zero.to_time(90_000), 0);
        assert_eq!(zero.to_scaled(vlc_tick_from_sec(1)), 0);

        let ts = Timescale::new(90_000);
        assert!(ts.is_valid());
        assert_eq!(ts.to_time(90_000), vlc_tick_from_sec(1));
        assert_eq!(ts.to_time(45_000), vlc_tick_from_ms(500));
        assert_eq!(ts.to_scaled(vlc_tick_from_ms(1_500)), 135_000);
    }

    #[test]
    fn add_lookup_next_and_prune_segments() {
        let mut list = SegmentList::new(Some(7), false);
        list.set_timescale(Some(Timescale::new(1_000)));
        list.set_start_number(Some(1));

        assert_eq!(list.get_start_segment_number(), 1);

        list.add_segment(Segment::new(10, 0, 2_000));
        list.add_segment(Segment::new(11, 2_000, 2_000));
        list.add_segment(Segment::new(13, 6_000, 3_000));

        assert_eq!(list.get_total_length(), 7_000);
        assert_eq!(list.get_start_segment_number(), 10);
        assert_eq!(list.get_segments()[0].parent_id, Some(7));

        assert_eq!(list.get_media_segment(11).map(|s| s.start_time), Some(2_000));
        assert!(list.get_media_segment(12).is_none());

        let next = list.get_next_media_segment(12).expect("segment 13 follows 12");
        assert_eq!(next.segment.sequence_number(), 13);
        assert_eq!(next.new_pos, 13);
        assert!(next.gap);

        assert_eq!(list.get_min_ahead_time(10), vlc_tick_from_sec(5));
        assert_eq!(
            list.get_segment_number_by_time(vlc_tick_from_ms(2_500)),
            Some(11)
        );

        // Prune by playback time at 2.5s -> keeps segment 11 and 13
        list.prune_by_playback_time(vlc_tick_from_ms(2_500));
        assert_eq!(list.get_segments().len(), 2);
        assert_eq!(list.get_segments()[0].sequence_number(), 11);
        assert_eq!(list.get_total_length(), 5_000);
    }

    #[test]
    fn update_with_relative_mediatimes_restamps_and_handles_gaps() {
        let mut current = SegmentList::new(Some(42), true);
        current.set_duration(Some(1_000));
        current.add_segment(Segment::new(1, 0, 1_000));
        current.add_segment(Segment::new(2, 1_000, 1_000));

        let mut updated = SegmentList::new(None, true);
        // Segment 2 overlaps, segment 3 is contiguous, segment 5 has a 1-segment gap (#4)
        updated.add_segment(Segment::new(2, 0, 1_000));
        updated.add_segment(Segment::new(3, 0, 1_000));
        updated.add_segment(Segment::new(5, 0, 1_500));

        current.update_with(&mut updated, false);

        assert!(updated.get_segments().is_empty());
        assert_eq!(updated.get_total_length(), 0);

        let segs = current.get_segments();
        assert_eq!(segs.len(), 3);
        assert_eq!(segs[0].sequence_number(), 2);
        assert_eq!(segs[0].start_time, 1_000);
        assert_eq!(segs[1].sequence_number(), 3);
        assert_eq!(segs[1].start_time, 2_000);
        assert_eq!(segs[2].sequence_number(), 5);
        // prev(3): 2000 + 1000 = 3000, plus 1 skipped segment * duration 1000 = 4000
        assert_eq!(segs[2].start_time, 4_000);
        assert_eq!(current.get_total_length(), 3_500);
    }

    #[test]
    fn playback_time_duration_without_and_with_timeline() {
        let mut list = SegmentList::new(None, false);
        list.set_timescale(Some(Timescale::new(100)));
        list.set_duration(Some(200));

        list.add_segment(Segment::new(5, 1_000, 150));
        list.add_segment(Segment::new(6, 1_150, 0)); // inherits duration=200

        assert!(
            list.get_playback_time_duration_by_segment_number(INVALID_SEGMENT_NUMBER)
                .is_none()
        );
        assert_eq!(
            list.get_playback_time_duration_by_segment_number(6),
            Some((vlc_tick_from_ms(11_500), vlc_tick_from_sec(2)))
        );

        let mut tl = SegmentTimeline::new();
        tl.add_element(10, 500, 2, 1_000); // seqs 10, 11, 12 at t=1000, 1500, 2000
        list.set_timeline(Some(tl));
        assert_eq!(list.get_start_segment_number(), 10);
        assert_eq!(list.get_total_length(), 1_500);
        assert_eq!(
            list.get_playback_time_duration_by_segment_number(11),
            Some((vlc_tick_from_sec(15), vlc_tick_from_sec(5)))
        );
        assert_eq!(
            list.get_segment_number_by_time(vlc_tick_from_sec(21)),
            Some(12)
        );
        assert_eq!(list.get_min_ahead_time(10), vlc_tick_from_sec(10));
    }

    #[test]
    fn find_segment_rejects_uninitialized_start_times_and_formats_debug() {
        let segs = vec![
            Segment::new(1, 0, 100).with_url("seg1.m4s"),
            Segment::new(2, 0, 100).with_url("seg2.m4s"),
        ];
        assert_eq!(
            SegmentList::find_segment_number_by_scaled_time(&segs, 50),
            INVALID_SEGMENT_NUMBER
        );

        let mut list = SegmentList::new(None, false);
        let mut init = Segment::new(0, 0, 0).with_url("init.mp4");
        init.set_byte_range(0, 511);
        assert!(init.contains_byte(256));
        assert!(!init.contains_byte(512));
        list.set_init_segment(Some(init));
        list.add_segment(Segment::new(1, 0, 100).with_url("seg1.m4s"));

        let lines = list.debug_lines(0);
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("[0..511]"));
        assert!(lines[1].contains("seg1.m4s"));
    }
}
