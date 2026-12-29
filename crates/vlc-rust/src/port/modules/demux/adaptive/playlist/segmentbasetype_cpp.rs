//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/SegmentBaseType.cpp`
//! (and its paired header `modules/demux/adaptive/playlist/SegmentBaseType.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2020 VideoLabs, VideoLAN and VLC Authors
//! - Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later)
//!   / GNU General Public License (GPL-2.0-or-later) as distributed in `videolan/vlc`.

use std::collections::VecDeque;

use crate::prelude::*;

/// Scaled adaptive-streaming timestamp (`adaptive::stime_t`, `int64_t` in upstream VLC).
pub type STime = i64;

/// Attribute node discriminant mirroring `adaptive::playlist::AbstractAttr::Type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AttrType {
    #[default]
    None,
    Playlist,
    SegmentInformation,
    SegmentList,
    SegmentBase,
    SegmentTemplate,
    Timescale,
    Timeline,
    Duration,
    StartNumber,
    AvailabilityTimeOffset,
    AvailabilityTimeComplete,
}

/// Representation of a playlist media/init/index segment (`adaptive::playlist::Segment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Segment {
    pub start_time: STime,
    pub duration: STime,
    pub discontinuity: bool,
    pub sequence_number: u64,
    pub discontinuity_sequence_number: u64,
    pub display_time: VlcTick,
    pub start_byte: usize,
    pub end_byte: usize,
    pub source_url: String,
    pub debug_name: String,
    pub templated: bool,
}

impl Default for Segment {
    fn default() -> Self {
        Self {
            start_time: 0,
            duration: 0,
            discontinuity: false,
            sequence_number: 0,
            discontinuity_sequence_number: 0,
            display_time: VLC_TICK_INVALID,
            start_byte: 0,
            end_byte: 0,
            source_url: String::new(),
            debug_name: "Segment".to_owned(),
            templated: false,
        }
    }
}

impl Segment {
    /// Creates a new segment with a sequence number and scaled start time/duration.
    pub fn new(sequence_number: u64, start_time: STime, duration: STime) -> Self {
        Self {
            start_time,
            duration,
            sequence_number,
            ..Self::default()
        }
    }

    /// Returns the segment sequence number (`ISegment::getSequenceNumber`).
    pub const fn get_sequence_number(&self) -> u64 {
        self.sequence_number
    }

    /// Sets the segment sequence number (`ISegment::setSequenceNumber`).
    pub fn set_sequence_number(&mut self, sequence_number: u64) {
        self.sequence_number = sequence_number;
    }

    /// Sets byte range bounds (`ISegment::setByteRange`).
    pub fn set_byte_range(&mut self, start: usize, end: usize) {
        self.start_byte = start;
        self.end_byte = end;
    }

    /// Sets the source URL (`Segment::setSourceUrl`).
    pub fn set_source_url(&mut self, url: impl Into<String>) {
        self.source_url = url.into();
    }

    /// Formats a debug description line matching upstream `ISegment::debug`.
    pub fn debug_line(&self, indent: usize) -> String {
        let pad = " ".repeat(indent);
        if self.end_byte > self.start_byte {
            format!(
                "{pad}{} #{} url={} range={}..{} start={} dur={}",
                self.debug_name,
                self.sequence_number,
                self.source_url,
                self.start_byte,
                self.end_byte,
                self.start_time,
                self.duration
            )
        } else {
            format!(
                "{pad}{} #{} url={} start={} dur={}",
                self.debug_name,
                self.sequence_number,
                self.source_url,
                self.start_time,
                self.duration
            )
        }
    }
}

/// Initialization segment (`adaptive::playlist::InitSegment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InitSegment {
    pub segment: Segment,
}

impl Default for InitSegment {
    fn default() -> Self {
        Self {
            segment: Segment {
                debug_name: "InitSegment".to_owned(),
                ..Segment::default()
            },
        }
    }
}

impl InitSegment {
    /// Creates an initialization segment with the given source URL.
    pub fn new(url: impl Into<String>) -> Self {
        let mut init = Self::default();
        init.segment.set_source_url(url);
        init
    }

    /// Formats debug info (`InitSegment::debug`).
    pub fn debug_line(&self, indent: usize) -> String {
        self.segment.debug_line(indent)
    }
}

/// Index segment (`adaptive::playlist::IndexSegment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IndexSegment {
    pub segment: Segment,
}

impl Default for IndexSegment {
    fn default() -> Self {
        Self {
            segment: Segment {
                debug_name: "IndexSegment".to_owned(),
                ..Segment::default()
            },
        }
    }
}

impl IndexSegment {
    /// Creates an index segment with the given source URL.
    pub fn new(url: impl Into<String>) -> Self {
        let mut index = Self::default();
        index.segment.set_source_url(url);
        index
    }

    /// Formats debug info (`IndexSegment::debug`).
    pub fn debug_line(&self, indent: usize) -> String {
        self.segment.debug_line(indent)
    }
}

/// Single `<S>` entry in a DASH `SegmentTimeline` (`SegmentTimeline::Element`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SegmentTimelineElement {
    pub number: u64,
    pub d: STime,
    pub r: u64,
    pub t: STime,
}

impl SegmentTimelineElement {
    /// Creates a new timeline element.
    pub const fn new(number: u64, d: STime, r: u64, t: STime) -> Self {
        Self { number, d, r, t }
    }

    /// Returns `true` if `time` falls inside `[t, t + (r + 1) * d)`.
    pub fn contains(&self, time: STime) -> bool {
        if self.d <= 0 {
            return false;
        }
        let span = self
            .r
            .saturating_add(1)
            .min(i64::MAX as u64) as i64;
        let end = self.t.saturating_add(span.saturating_mul(self.d));
        time >= self.t && time < end
    }
}

/// Timeline container (`adaptive::playlist::SegmentTimeline`) used by
/// `AbstractMultipleSegmentBaseType::update_with`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SegmentTimeline {
    pub elements: VecDeque<SegmentTimelineElement>,
    pub total_length: STime,
}

impl SegmentTimeline {
    /// Creates an empty `SegmentTimeline`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends an element and updates `total_length`.
    pub fn add_element(&mut self, number: u64, d: STime, r: u64, t: STime) {
        let span = (r.saturating_add(1).min(i64::MAX as u64)) as i64;
        self.total_length = self.total_length.saturating_add(d.saturating_mul(span));
        self.elements.push_back(SegmentTimelineElement::new(number, d, r, t));
    }

    /// Merges elements from `other` into `self`, matching `SegmentTimeline::updateWith`.
    pub fn update_with(&mut self, other: &mut SegmentTimeline) {
        if self.elements.is_empty() {
            while let Some(el) = other.elements.pop_front() {
                let span = (el.r.saturating_add(1).min(i64::MAX as u64)) as i64;
                self.total_length = self.total_length.saturating_add(el.d.saturating_mul(span));
                self.elements.push_back(el);
            }
            other.total_length = 0;
            return;
        }

        while let Some(mut el) = other.elements.pop_front() {
            let last = match self.elements.back_mut() {
                Some(last) => last,
                None => {
                    let span = (el.r.saturating_add(1).min(i64::MAX as u64)) as i64;
                    self.total_length = self.total_length.saturating_add(el.d.saturating_mul(span));
                    self.elements.push_back(el);
                    continue;
                }
            };

            if last.contains(el.t) {
                // Same element, where `last` may have ended mid-repeat.
                let count = if last.d > 0 {
                    ((el.t - last.t) / last.d) as u64
                } else {
                    0
                };
                let old_span = (last.r.saturating_add(1).min(i64::MAX as u64)) as i64;
                self.total_length = self
                    .total_length
                    .saturating_sub(last.d.saturating_mul(old_span));
                last.r = last.r.max(el.r.saturating_add(count));
                let new_span = (last.r.saturating_add(1).min(i64::MAX as u64)) as i64;
                self.total_length = self
                    .total_length
                    .saturating_add(last.d.saturating_mul(new_span));
            } else if el.t < last.t {
                // Older than the tail element; discard.
            } else {
                // Did not exist in the previous timeline.
                let span = (el.r.saturating_add(1).min(i64::MAX as u64)) as i64;
                self.total_length = self.total_length.saturating_add(el.d.saturating_mul(span));
                el.number = last.number.saturating_add(last.r).saturating_add(1);
                self.elements.push_back(el);
            }
        }
        other.total_length = 0;
    }
}

/// Abstract virtual contract of `adaptive::playlist::AbstractSegmentBaseType`.
pub trait SegmentBaseType {
    fn get_min_ahead_time(&self, pos: u64) -> VlcTick;
    fn get_media_segment(&self, pos: u64) -> Option<&Segment>;
    fn get_init_segment(&self) -> Option<&InitSegment>;
    fn get_index_segment(&self) -> Option<&IndexSegment>;
    fn get_next_media_segment(&self, pos: u64) -> Option<(&Segment, u64, bool)>;
    fn get_start_segment_number(&self) -> u64;
    fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64>;
    fn get_playback_time_duration_by_segment_number(&self, number: u64) -> Option<(VlcTick, VlcTick)>;
    fn debug(&self, indent: usize) -> Vec<String>;
}

/// Base representation for segment base types (`adaptive::playlist::AbstractSegmentBaseType`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AbstractSegmentBaseType {
    pub node_type: AttrType,
    pub parent_id: Option<u64>,
    pub initialisation_segment: Option<InitSegment>,
    pub index_segment: Option<IndexSegment>,
}

impl AbstractSegmentBaseType {
    /// Constructs a new `AbstractSegmentBaseType` bound to an optional parent
    /// `SegmentInformation` identifier and `AttrType`.
    pub fn new(parent_id: Option<u64>, node_type: AttrType) -> Self {
        Self {
            node_type,
            parent_id,
            initialisation_segment: None,
            index_segment: None,
        }
    }

    /// Finds the segment containing `time` in scaled units.
    ///
    /// Mirrors `AbstractSegmentBaseType::findSegmentByScaledTime`:
    /// - Returns `None` if `segments` is empty.
    /// - Returns `None` if `segments.len() > 1 && segments[1].start_time == 0`
    ///   (uninitialized/missing scaled start times).
    /// - Returns `None` if `time` precedes the first segment's `start_time`.
    /// - Otherwise returns the last segment whose `start_time <= time`.
    pub fn find_segment_by_scaled_time(segments: &[Segment], time: STime) -> Option<&Segment> {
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

    /// Finds the sequence number of the segment containing `time` in scaled units.
    ///
    /// Mirrors `AbstractSegmentBaseType::findSegmentNumberByScaledTime`:
    /// returns `u64::MAX` (`std::numeric_limits<uint64_t>::max()`) when no matching
    /// segment exists.
    pub fn find_segment_number_by_scaled_time(segments: &[Segment], time: STime) -> u64 {
        match Self::find_segment_by_scaled_time(segments, time) {
            Some(seg) => seg.get_sequence_number(),
            None => u64::MAX,
        }
    }

    /// Returns the initialization segment if present (`getInitSegment`).
    pub fn get_init_segment(&self) -> Option<&InitSegment> {
        self.initialisation_segment.as_ref()
    }

    /// Returns the index segment if present (`getIndexSegment`).
    pub fn get_index_segment(&self) -> Option<&IndexSegment> {
        self.index_segment.as_ref()
    }

    /// Sets or clears the initialization segment.
    pub fn set_init_segment(&mut self, init: Option<InitSegment>) {
        self.initialisation_segment = init;
    }

    /// Sets or clears the index segment.
    pub fn set_index_segment(&mut self, index: Option<IndexSegment>) {
        self.index_segment = index;
    }

    /// Emits formatted debug lines for `initialisation_segment` and `index_segment`
    /// (`AbstractSegmentBaseType::debug`).
    pub fn debug(&self, indent: usize) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(ref init) = self.initialisation_segment {
            lines.push(init.debug_line(indent));
        }
        if let Some(ref index) = self.index_segment {
            lines.push(index.debug_line(indent));
        }
        lines
    }
}

/// Base representation for multi-segment types (`adaptive::playlist::AbstractMultipleSegmentBaseType`)
/// such as `SegmentList` and `SegmentTemplate`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AbstractMultipleSegmentBaseType {
    pub base: AbstractSegmentBaseType,
    pub timeline: Option<SegmentTimeline>,
}

impl AbstractMultipleSegmentBaseType {
    /// Constructs a new `AbstractMultipleSegmentBaseType`.
    pub fn new(parent_id: Option<u64>, node_type: AttrType) -> Self {
        Self {
            base: AbstractSegmentBaseType::new(parent_id, node_type),
            timeline: None,
        }
    }

    /// Returns a reference to the attached `SegmentTimeline`, if any
    /// (corresponding to `getAttribute(Type::Timeline)`).
    pub fn get_timeline(&self) -> Option<&SegmentTimeline> {
        self.timeline.as_ref()
    }

    /// Returns a mutable reference to the attached `SegmentTimeline`, if any.
    pub fn get_timeline_mut(&mut self) -> Option<&mut SegmentTimeline> {
        self.timeline.as_mut()
    }

    /// Attaches or clears the `SegmentTimeline` attribute.
    pub fn set_timeline(&mut self, timeline: Option<SegmentTimeline>) {
        self.timeline = timeline;
    }

    /// Merges an updated `AbstractMultipleSegmentBaseType` into `self`
    /// (`AbstractMultipleSegmentBaseType::updateWith`).
    pub fn update_with(&mut self, updated: &mut AbstractMultipleSegmentBaseType, _prune: bool) {
        if let (Some(local), Some(other)) = (self.timeline.as_mut(), updated.timeline.as_mut()) {
            local.update_with(other);
        }
    }

    /// Delegates initialization segment lookup to the inner base.
    pub fn get_init_segment(&self) -> Option<&InitSegment> {
        self.base.get_init_segment()
    }

    /// Delegates index segment lookup to the inner base.
    pub fn get_index_segment(&self) -> Option<&IndexSegment> {
        self.base.get_index_segment()
    }

    /// Delegates debug formatting to the inner base.
    pub fn debug(&self, indent: usize) -> Vec<String> {
        self.base.debug(indent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_segment_by_scaled_time_handles_bounds_and_invalid_times() {
        // Empty slice returns None / u64::MAX
        assert!(AbstractSegmentBaseType::find_segment_by_scaled_time(&[], 100).is_none());
        assert_eq!(
            AbstractSegmentBaseType::find_segment_number_by_scaled_time(&[], 100),
            u64::MAX
        );

        // Second segment with start_time == 0 signals unscaled/invalid timeline
        let invalid_segments = vec![
            Segment::new(1, 0, 100),
            Segment::new(2, 0, 100),
        ];
        assert!(
            AbstractSegmentBaseType::find_segment_by_scaled_time(&invalid_segments, 50).is_none()
        );

        // Valid contiguous scaled timeline
        let segments = vec![
            Segment::new(10, 100, 50),
            Segment::new(11, 150, 50),
            Segment::new(12, 200, 50),
        ];

        // Before first segment
        assert!(AbstractSegmentBaseType::find_segment_by_scaled_time(&segments, 99).is_none());
        assert_eq!(
            AbstractSegmentBaseType::find_segment_number_by_scaled_time(&segments, 99),
            u64::MAX
        );

        // Exact boundary and interior points
        assert_eq!(
            AbstractSegmentBaseType::find_segment_number_by_scaled_time(&segments, 100),
            10
        );
        assert_eq!(
            AbstractSegmentBaseType::find_segment_number_by_scaled_time(&segments, 175),
            11
        );
        assert_eq!(
            AbstractSegmentBaseType::find_segment_number_by_scaled_time(&segments, 999),
            12
        );
    }

    #[test]
    fn init_and_index_segment_accessors_and_debug() {
        let mut base = AbstractSegmentBaseType::new(Some(42), AttrType::SegmentBase);
        assert_eq!(base.parent_id, Some(42));
        assert_eq!(base.node_type, AttrType::SegmentBase);
        assert!(base.get_init_segment().is_none());
        assert!(base.get_index_segment().is_none());
        assert!(base.debug(2).is_empty());

        base.set_init_segment(Some(InitSegment::new("init.mp4")));
        base.set_index_segment(Some(IndexSegment::new("index.sidx")));

        assert_eq!(
            base.get_init_segment().map(|s| s.segment.source_url.as_str()),
            Some("init.mp4")
        );
        assert_eq!(
            base.get_index_segment().map(|s| s.segment.source_url.as_str()),
            Some("index.sidx")
        );

        let lines = base.debug(2);
        assert_eq!(lines.len(), 2);
        assert!(lines[0].starts_with("  InitSegment"));
        assert!(lines[1].starts_with("  IndexSegment"));
    }

    #[test]
    fn multiple_segment_base_update_with_merges_timeline() {
        let mut current = AbstractMultipleSegmentBaseType::new(Some(1), AttrType::SegmentTemplate);
        let mut local_tl = SegmentTimeline::new();
        local_tl.add_element(1, 100, 1, 0); // covers [0, 200), seqs 1..=2
        current.set_timeline(Some(local_tl));

        let mut updated = AbstractMultipleSegmentBaseType::new(Some(1), AttrType::SegmentTemplate);
        let mut remote_tl = SegmentTimeline::new();
        remote_tl.add_element(1, 100, 2, 100); // overlaps at t=100, extends repeat
        remote_tl.add_element(4, 100, 0, 400); // new element at t=400
        updated.set_timeline(Some(remote_tl));

        current.update_with(&mut updated, false);

        let merged = current.get_timeline().expect("timeline must remain present");
        assert_eq!(merged.elements.len(), 2);
        assert_eq!(merged.elements[0].r, 3); // count=(100-0)/100=1, max(1, 2+1)=3
        assert_eq!(merged.elements[1].t, 400);
        assert_eq!(merged.elements[1].number, 5); // 1 + 3 + 1
        assert_eq!(merged.total_length, 500);
    }

    #[test]
    fn multiple_segment_base_update_with_noop_when_timeline_missing() {
        let mut current = AbstractMultipleSegmentBaseType::new(None, AttrType::SegmentList);
        let mut updated = AbstractMultipleSegmentBaseType::new(None, AttrType::SegmentList);

        let mut remote_tl = SegmentTimeline::new();
        remote_tl.add_element(1, 50, 0, 0);
        updated.set_timeline(Some(remote_tl));

        current.update_with(&mut updated, true);
        assert!(current.get_timeline().is_none());
        assert_eq!(updated.get_timeline().map(|t| t.elements.len()), Some(1));
    }
}
