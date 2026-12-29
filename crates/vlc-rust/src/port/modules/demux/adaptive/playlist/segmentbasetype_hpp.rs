//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/SegmentBaseType.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/playlist/SegmentBaseType.hpp` (and concrete base
//!   implementations from `SegmentBaseType.cpp`)
//! - Copyright (C) 2020 VideoLabs, VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GPL-2.0-or-later compatible with `videolan/vlc`.

use std::ops::{Deref, DerefMut};

use crate::prelude::*;

/// Scaled media timeline timestamp (`adaptive::stime_t`, signed 64-bit integer).
pub type STime = i64;

/// Sentinel returned by [`find_segment_number_by_scaled_time`] when no matching segment exists
/// (`std::numeric_limits<uint64_t>::max()`).
pub const INVALID_SEGMENT_NUMBER: u64 = u64::MAX;

/// Attribute/node discriminator mirroring `adaptive::playlist::AbstractAttr::Type` (`AttrsNode::Type`).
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

/// A single entry in a `SegmentTimeline` attribute (`SegmentTimeline::Element`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TimelineElement {
    pub number: u64,
    pub d: STime,
    pub r: u64,
    pub t: STime,
}

impl TimelineElement {
    pub const fn new(number: u64, d: STime, r: u64, t: STime) -> Self {
        Self { number, d, r, t }
    }

    /// Returns `true` if scaled time `time` falls inside `[t, t + d * (r + 1))`.
    pub fn contains(&self, time: STime) -> bool {
        if self.d <= 0 {
            return false;
        }
        let repeat_span = (self.r as i128).saturating_add(1);
        let end = (self.t as i128).saturating_add((self.d as i128).saturating_mul(repeat_span));
        (time as i128) >= (self.t as i128) && (time as i128) < end
    }
}

/// Timeline attribute payload supporting incremental updates (`SegmentTimeline::updateWith`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TimelineData {
    pub elements: Vec<TimelineElement>,
    pub total_length: STime,
}

impl TimelineData {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_element(&mut self, number: u64, d: STime, r: u64, mut t: STime) {
        if !self.elements.is_empty() && t == 0 {
            if let Some(prev) = self.elements.last() {
                t = prev
                    .t
                    .saturating_add(prev.d.saturating_mul((prev.r as STime).saturating_add(1)));
            }
        }
        self.elements.push(TimelineElement::new(number, d, r, t));
        self.total_length = self
            .total_length
            .saturating_add(d.saturating_mul((r as STime).saturating_add(1)));
    }

    /// Merges elements from `other` into `self` (`SegmentTimeline::updateWith`).
    pub fn update_with(&mut self, other: &mut TimelineData) {
        if self.elements.is_empty() {
            self.elements.append(&mut other.elements);
            self.total_length = other.total_length;
            other.total_length = 0;
            return;
        }

        let mut last_idx = self.elements.len() - 1;
        for mut el in other.elements.drain(..) {
            if self.elements[last_idx].contains(el.t) {
                let last = &mut self.elements[last_idx];
                if last.d > 0 {
                    let count = ((el.t - last.t) / last.d) as u64;
                    self.total_length = self
                        .total_length
                        .saturating_sub(last.d.saturating_mul((last.r as STime).saturating_add(1)));
                    last.r = last.r.max(el.r.saturating_add(count));
                    self.total_length = self
                        .total_length
                        .saturating_add(last.d.saturating_mul((last.r as STime).saturating_add(1)));
                }
            } else if el.t < self.elements[last_idx].t {
                // Element precedes our latest known timeline entry; ignore it.
            } else {
                let next_number = self.elements[last_idx]
                    .number
                    .saturating_add(self.elements[last_idx].r)
                    .saturating_add(1);
                el.number = next_number;
                self.total_length = self
                    .total_length
                    .saturating_add(el.d.saturating_mul((el.r as STime).saturating_add(1)));
                self.elements.push(el);
                last_idx = self.elements.len() - 1;
            }
        }
        other.total_length = 0;
    }
}

/// Typed inheritable attribute value stored on an [`AttrsNode`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum AttrValue {
    Timescale(u64),
    Duration(STime),
    StartNumber(u64),
    AvailabilityTimeOffset(VlcTick),
    AvailabilityTimeComplete(bool),
    Timeline(TimelineData),
}

/// Inheritable attribute container mirroring `adaptive::playlist::AttrsNode`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AttrsNode {
    pub node_type: AttrType,
    pub attributes: Vec<(AttrType, AttrValue)>,
}

impl AttrsNode {
    pub fn new(node_type: AttrType) -> Self {
        Self {
            node_type,
            attributes: Vec::new(),
        }
    }

    pub fn node_type(&self) -> AttrType {
        self.node_type
    }

    pub fn add_attribute(&mut self, attr_type: AttrType, value: AttrValue) {
        self.attributes.push((attr_type, value));
    }

    pub fn replace_attribute(&mut self, attr_type: AttrType, value: AttrValue) {
        if let Some((_, existing)) = self.attributes.iter_mut().find(|(t, _)| *t == attr_type) {
            *existing = value;
        } else {
            self.attributes.push((attr_type, value));
        }
    }

    pub fn get_attribute(&self, attr_type: AttrType) -> Option<&AttrValue> {
        self.attributes
            .iter()
            .find(|(t, _)| *t == attr_type)
            .map(|(_, v)| v)
    }

    pub fn get_attribute_mut(&mut self, attr_type: AttrType) -> Option<&mut AttrValue> {
        self.attributes
            .iter_mut()
            .find(|(t, _)| *t == attr_type)
            .map(|(_, v)| v)
    }
}

/// Lightweight parent reference metadata mirroring `adaptive::playlist::SegmentInformation`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentInformation {
    pub id: String,
    pub base_url: String,
}

impl SegmentInformation {
    pub fn new(id: impl Into<String>, base_url: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            base_url: base_url.into(),
        }
    }
}

/// Media segment descriptor mirroring `adaptive::playlist::Segment`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Segment {
    pub start_time: STime,
    pub duration: STime,
    pub discontinuity: bool,
    pub sequence: u64,
    pub discontinuity_sequence_number: u64,
    pub display_time: VlcTick,
    pub start_byte: usize,
    pub end_byte: usize,
    pub source_url: String,
    pub debug_name: String,
    pub templated: bool,
    pub subsegments: Vec<Segment>,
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
            start_byte: 0,
            end_byte: 0,
            source_url: String::new(),
            debug_name: String::from("Segment"),
            templated: false,
            subsegments: Vec::new(),
        }
    }
}

impl Segment {
    pub fn new(sequence: u64, start_time: STime, duration: STime) -> Self {
        Self {
            sequence,
            start_time,
            duration,
            ..Self::default()
        }
    }

    pub fn get_sequence_number(&self) -> u64 {
        self.sequence
    }

    pub fn set_sequence_number(&mut self, seq: u64) {
        self.sequence = seq;
    }

    pub fn get_discontinuity_sequence_number(&self) -> u64 {
        self.discontinuity_sequence_number
    }

    pub fn set_discontinuity_sequence_number(&mut self, seq: u64) {
        self.discontinuity_sequence_number = seq;
    }

    pub fn set_byte_range(&mut self, start: usize, end: usize) {
        self.start_byte = start;
        self.end_byte = end;
    }

    pub fn set_source_url(&mut self, url: impl Into<String>) {
        self.source_url = url.into();
    }

    pub fn set_display_time(&mut self, time: VlcTick) {
        self.display_time = time;
    }

    pub fn get_display_time(&self) -> VlcTick {
        self.display_time
    }

    pub fn is_template(&self) -> bool {
        self.templated
    }

    pub fn debug(&self, indent: usize) -> Vec<String> {
        let pad = " ".repeat(indent);
        let mut lines = vec![format!(
            "{}{} seq={} start={} dur={} url={}",
            pad, self.debug_name, self.sequence, self.start_time, self.duration, self.source_url
        )];
        for sub in &self.subsegments {
            lines.extend(sub.debug(indent + 1));
        }
        lines
    }
}

/// Initialization segment (`adaptive::playlist::InitSegment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InitSegment(pub Segment);

impl InitSegment {
    pub fn new(url: impl Into<String>) -> Self {
        let mut seg = Segment::default();
        seg.debug_name = String::from("InitSegment");
        seg.source_url = url.into();
        Self(seg)
    }
}

impl Deref for InitSegment {
    type Target = Segment;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for InitSegment {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

/// Index segment (`adaptive::playlist::IndexSegment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IndexSegment(pub Segment);

impl IndexSegment {
    pub fn new(url: impl Into<String>) -> Self {
        let mut seg = Segment::default();
        seg.debug_name = String::from("IndexSegment");
        seg.source_url = url.into();
        Self(seg)
    }
}

impl Deref for IndexSegment {
    type Target = Segment;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for IndexSegment {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

/// Shared state for [`AbstractSegmentBaseType`] implementations, combining
/// `Initializable<InitSegment>`, `Indexable<IndexSegment>`, `AttrsNode`, and `parent`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentBaseState {
    pub initialisation_segment: Option<InitSegment>,
    pub index_segment: Option<IndexSegment>,
    pub attrs: AttrsNode,
    pub parent: Option<SegmentInformation>,
}

impl SegmentBaseState {
    pub fn new(parent: Option<SegmentInformation>, attr_type: AttrType) -> Self {
        Self {
            initialisation_segment: None,
            index_segment: None,
            attrs: AttrsNode::new(attr_type),
            parent,
        }
    }

    pub fn get_init_segment(&self) -> Option<&InitSegment> {
        self.initialisation_segment.as_ref()
    }

    pub fn get_index_segment(&self) -> Option<&IndexSegment> {
        self.index_segment.as_ref()
    }

    pub fn debug(&self, indent: i32) -> Vec<String> {
        let indent_usize = indent.max(0) as usize;
        let mut lines = Vec::new();
        if let Some(init) = &self.initialisation_segment {
            lines.extend(init.debug(indent_usize));
        }
        if let Some(index) = &self.index_segment {
            lines.extend(index.debug(indent_usize));
        }
        lines
    }
}

/// Finds the segment containing scaled timestamp `time` in an ordered `segments` slice
/// (`AbstractSegmentBaseType::findSegmentByScaledTime`).
///
/// Returns `None` if `segments` is empty, if segment start times appear uninitialized
/// (`segments.len() > 1 && segments[1].start_time == 0`), or if `time` precedes the first
/// segment's `start_time`.
pub fn find_segment_by_scaled_time(segments: &[Segment], time: STime) -> Option<&Segment> {
    if segments.is_empty() || (segments.len() > 1 && segments[1].start_time == 0) {
        return None;
    }

    let mut ret = None;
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

/// Finds the sequence number of the segment containing scaled timestamp `time`
/// (`AbstractSegmentBaseType::findSegmentNumberByScaledTime`).
///
/// Returns [`INVALID_SEGMENT_NUMBER`] (`u64::MAX`) if no matching segment exists.
pub fn find_segment_number_by_scaled_time(segments: &[Segment], time: STime) -> u64 {
    match find_segment_by_scaled_time(segments, time) {
        Some(seg) => seg.get_sequence_number(),
        None => INVALID_SEGMENT_NUMBER,
    }
}

/// Abstract base contract for segment addressing models (`AbstractSegmentBaseType`).
pub trait AbstractSegmentBaseType {
    fn state(&self) -> &SegmentBaseState;
    fn state_mut(&mut self) -> &mut SegmentBaseState;

    fn get_min_ahead_time(&self, pos: u64) -> VlcTick;
    fn get_media_segment(&self, pos: u64) -> Option<&Segment>;

    fn get_init_segment(&self) -> Option<&InitSegment> {
        self.state().get_init_segment()
    }

    fn get_index_segment(&self) -> Option<&IndexSegment> {
        self.state().get_index_segment()
    }

    fn get_next_media_segment(
        &self,
        pos: u64,
        next_pos: &mut u64,
        gap: &mut bool,
    ) -> Option<&Segment>;

    fn get_start_segment_number(&self) -> u64;

    fn get_segment_number_by_time(&self, time: VlcTick, ret: &mut u64) -> bool;

    fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
        time: &mut VlcTick,
        duration: &mut VlcTick,
    ) -> bool;

    fn debug(&self, indent: i32) -> Vec<String> {
        self.state().debug(indent)
    }
}

/// Abstract base contract for multi-segment addressing models (`AbstractMultipleSegmentBaseType`).
pub trait AbstractMultipleSegmentBaseType: AbstractSegmentBaseType {
    fn update_with(
        &mut self,
        updated: &mut dyn AbstractMultipleSegmentBaseType,
        _rest_update: bool,
    ) {
        let Some(AttrValue::Timeline(other_timeline)) =
            updated.state_mut().attrs.get_attribute_mut(AttrType::Timeline)
        else {
            return;
        };

        if let Some(AttrValue::Timeline(local_timeline)) =
            self.state_mut().attrs.get_attribute_mut(AttrType::Timeline)
        {
            local_timeline.update_with(other_timeline);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestMultipleBase {
        base: SegmentBaseState,
        segments: Vec<Segment>,
        timescale: u64,
    }

    impl TestMultipleBase {
        fn new(parent: Option<SegmentInformation>, timescale: u64, segments: Vec<Segment>) -> Self {
            Self {
                base: SegmentBaseState::new(parent, AttrType::SegmentTemplate),
                segments,
                timescale,
            }
        }
    }

    impl AbstractSegmentBaseType for TestMultipleBase {
        fn state(&self) -> &SegmentBaseState {
            &self.base
        }

        fn state_mut(&mut self) -> &mut SegmentBaseState {
            &mut self.base
        }

        fn get_min_ahead_time(&self, pos: u64) -> VlcTick {
            let ahead: STime = self
                .segments
                .iter()
                .filter(|s| s.get_sequence_number() > pos)
                .map(|s| s.duration)
                .sum();
            if self.timescale == 0 {
                0
            } else {
                (ahead / self.timescale as STime) * CLOCK_FREQ
            }
        }

        fn get_media_segment(&self, pos: u64) -> Option<&Segment> {
            self.segments
                .iter()
                .find(|s| s.get_sequence_number() == pos)
        }

        fn get_next_media_segment(
            &self,
            pos: u64,
            next_pos: &mut u64,
            gap: &mut bool,
        ) -> Option<&Segment> {
            *gap = false;
            if let Some(seg) = self.segments.iter().find(|s| s.get_sequence_number() >= pos) {
                *gap = seg.get_sequence_number() > pos;
                *next_pos = seg.get_sequence_number();
                Some(seg)
            } else {
                None
            }
        }

        fn get_start_segment_number(&self) -> u64 {
            self.segments
                .first()
                .map(|s| s.get_sequence_number())
                .unwrap_or(0)
        }

        fn get_segment_number_by_time(&self, time: VlcTick, ret: &mut u64) -> bool {
            let scaled = (time / CLOCK_FREQ) * self.timescale as STime;
            let num = find_segment_number_by_scaled_time(&self.segments, scaled);
            if num == INVALID_SEGMENT_NUMBER {
                return false;
            }
            *ret = num;
            true
        }

        fn get_playback_time_duration_by_segment_number(
            &self,
            number: u64,
            time: &mut VlcTick,
            duration: &mut VlcTick,
        ) -> bool {
            if self.timescale == 0 {
                return false;
            }
            if let Some(seg) = self.get_media_segment(number) {
                *time = (seg.start_time / self.timescale as STime) * CLOCK_FREQ;
                *duration = (seg.duration / self.timescale as STime) * CLOCK_FREQ;
                true
            } else {
                false
            }
        }
    }

    impl AbstractMultipleSegmentBaseType for TestMultipleBase {}

    #[test]
    fn test_find_segment_by_scaled_time_empty_and_uninitialized() {
        assert!(find_segment_by_scaled_time(&[], 0).is_none());
        assert_eq!(find_segment_number_by_scaled_time(&[], 100), INVALID_SEGMENT_NUMBER);

        // Two segments where second segment has start_time == 0 => invalid/uninitialized.
        let uninit = vec![Segment::new(1, 0, 100), Segment::new(2, 0, 100)];
        assert!(find_segment_by_scaled_time(&uninit, 50).is_none());
        assert_eq!(find_segment_number_by_scaled_time(&uninit, 50), INVALID_SEGMENT_NUMBER);

        // Single segment at start_time == 0 is valid.
        let single = vec![Segment::new(7, 0, 100)];
        assert_eq!(find_segment_number_by_scaled_time(&single, 0), 7);
    }

    #[test]
    fn test_find_segment_by_scaled_time_boundaries() {
        let segs = vec![
            Segment::new(10, 100, 50),
            Segment::new(11, 150, 50),
            Segment::new(12, 200, 50),
        ];

        assert!(find_segment_by_scaled_time(&segs, 99).is_none());
        assert_eq!(find_segment_number_by_scaled_time(&segs, 99), INVALID_SEGMENT_NUMBER);
        assert_eq!(find_segment_number_by_scaled_time(&segs, 100), 10);
        assert_eq!(find_segment_number_by_scaled_time(&segs, 149), 10);
        assert_eq!(find_segment_number_by_scaled_time(&segs, 150), 11);
        assert_eq!(find_segment_number_by_scaled_time(&segs, 200), 12);
        assert_eq!(find_segment_number_by_scaled_time(&segs, 9999), 12);
    }

    #[test]
    fn test_segment_base_state_init_index_and_debug() {
        let mut state = SegmentBaseState::new(
            Some(SegmentInformation::new("rep-1", "https://example.com/")),
            AttrType::SegmentBase,
        );
        assert_eq!(state.attrs.node_type(), AttrType::SegmentBase);
        assert!(state.get_init_segment().is_none());
        assert!(state.get_index_segment().is_none());
        assert!(state.debug(2).is_empty());

        state.initialisation_segment = Some(InitSegment::new("init.mp4"));
        state.index_segment = Some(IndexSegment::new("index.sidx"));

        assert_eq!(state.get_init_segment().unwrap().source_url, "init.mp4");
        assert_eq!(state.get_index_segment().unwrap().source_url, "index.sidx");

        let lines = state.debug(2);
        assert_eq!(lines.len(), 2);
        assert!(lines[0].starts_with("  InitSegment"));
        assert!(lines[1].starts_with("  IndexSegment"));
    }

    #[test]
    fn test_multiple_segment_base_update_with_and_lookup() {
        let segs = vec![Segment::new(1, 0, 2_000), Segment::new(2, 2_000, 2_000)];
        let mut base_a = TestMultipleBase::new(None, 1_000, segs);
        let mut base_b = TestMultipleBase::new(None, 1_000, Vec::new());

        let mut tl_a = TimelineData::new();
        tl_a.add_element(1, 2_000, 1, 0); // covers t=0..4000, seq 1..=2
        base_a.state_mut().attrs.add_attribute(AttrType::Timeline, AttrValue::Timeline(tl_a));

        let mut tl_b = TimelineData::new();
        tl_b.add_element(1, 2_000, 2, 2_000); // extends repeat to cover seq 3..=4
        tl_b.add_element(4, 2_000, 0, 8_000); // new element at t=8000
        base_b.state_mut().attrs.add_attribute(AttrType::Timeline, AttrValue::Timeline(tl_b));

        base_a.update_with(&mut base_b, false);

        let Some(AttrValue::Timeline(merged)) = base_a.state().attrs.get_attribute(AttrType::Timeline)
        else {
            panic!("missing timeline attribute");
        };
        assert_eq!(merged.elements.len(), 2);
        assert_eq!(merged.elements[0].r, 3);
        assert_eq!(merged.elements[1].number, 5);
        assert_eq!(merged.total_length, 10_000);

        let mut seq = 0;
        assert!(base_a.get_segment_number_by_time(vlc_tick_from_sec(2), &mut seq));
        assert_eq!(seq, 2);

        let mut t = 0;
        let mut d = 0;
        assert!(base_a.get_playback_time_duration_by_segment_number(2, &mut t, &mut d));
        assert_eq!(t, vlc_tick_from_sec(2));
        assert_eq!(d, vlc_tick_from_sec(2));
        assert_eq!(base_a.get_min_ahead_time(1), vlc_tick_from_sec(2));
    }
}
