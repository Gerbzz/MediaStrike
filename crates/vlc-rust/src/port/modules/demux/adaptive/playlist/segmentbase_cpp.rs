//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/SegmentBase.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/playlist/SegmentBase.cpp` (and declarations in `SegmentBase.h`)
//! - Copyright (C) 2010 - 2012 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: LGPL-2.1-or-later (per upstream VLC adaptive playlist module)
//!
//! Implements `SegmentBase` for adaptive streaming playlists (DASH), managing
//! subsegment lookup, ahead-time calculation, scaled-time to `VlcTick` mapping,
//! and hierarchical debug output.

use crate::prelude::*;

/// Scaled media timeline unit (`adaptive::stime_t` in `Time.hpp`).
pub type Stime = i64;

/// Adaptive playlist timescale converter (`adaptive::Timescale` in `Time.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Timescale(pub u64);

impl Timescale {
    /// Creates a new timescale with the given ticks-per-second denominator.
    pub const fn new(scale: u64) -> Self {
        Self(scale)
    }

    /// Returns the raw timescale value.
    pub const fn scale(self) -> u64 {
        self.0
    }

    /// Returns `true` when the timescale is non-zero.
    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }

    /// Converts scaled time `t` to `VlcTick` microseconds (`Timescale::ToTime`).
    pub const fn to_time(self, t: Stime) -> VlcTick {
        if self.0 == 0 {
            return 0;
        }
        let scale = self.0 as i128;
        let t128 = t as i128;
        let cf = CLOCK_FREQ as i128;
        let v = t128 / scale;
        let r = t128 % scale;
        (v * cf + (r * cf) / scale) as VlcTick
    }

    /// Converts `VlcTick` microseconds to scaled time (`Timescale::ToScaled`).
    pub const fn to_scaled(self, t: VlcTick) -> Stime {
        let scale = self.0 as i128;
        let t128 = t as i128;
        let cf = CLOCK_FREQ as i128;
        let v = t128.div_euclid(cf);
        let r = t128.rem_euclid(cf);
        (v * scale + (r * scale) / cf) as Stime
    }
}

impl From<u64> for Timescale {
    fn from(value: u64) -> Self {
        Self(value)
    }
}

/// Attribute node classification (`AttrsNode::Type` in `Inheritables.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AttrsNodeType {
    SegmentBase,
    SegmentList,
    SegmentTemplate,
    Timeline,
    Unknown,
}

/// Segment representation corresponding to `adaptive::playlist::Segment` / `ISegment`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegmentEntry {
    pub start_time: Stime,
    pub duration: Stime,
    pub sequence: u64,
    pub discontinuity: bool,
    pub discontinuity_sequence_number: u64,
    pub display_time: VlcTick,
    pub byte_range: Option<(usize, usize)>,
    pub source_url: String,
    pub debug_name: String,
}

impl Default for SegmentEntry {
    fn default() -> Self {
        Self {
            start_time: 0,
            duration: 0,
            sequence: 0,
            discontinuity: false,
            discontinuity_sequence_number: 0,
            display_time: VLC_TICK_INVALID,
            byte_range: None,
            source_url: String::new(),
            debug_name: String::from("Segment"),
        }
    }
}

impl SegmentEntry {
    /// Creates a new segment entry with default timing and metadata.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a segment entry with explicit sequence number, start time, and duration.
    pub fn with_timing(sequence: u64, start_time: Stime, duration: Stime) -> Self {
        Self {
            start_time,
            duration,
            sequence,
            ..Self::default()
        }
    }

    /// Sets the inclusive byte range `[start, end]`.
    pub fn set_byte_range(&mut self, start: usize, end: usize) {
        self.byte_range = Some((start, end));
    }

    /// Sets the segment source URL.
    pub fn set_source_url(&mut self, url: impl Into<String>) {
        self.source_url = url.into();
    }

    /// Returns the segment sequence number.
    pub const fn sequence_number(&self) -> u64 {
        self.sequence
    }

    /// Sets the segment sequence number.
    pub fn set_sequence_number(&mut self, sequence: u64) {
        self.sequence = sequence;
    }

    /// Formats a diagnostic line matching `ISegment::debug` / `Segment::debug`.
    pub fn debug_line(&self, indent: usize) -> String {
        let pad = " ".repeat(indent);
        match self.byte_range {
            Some((start, end)) => format!(
                "{pad}{} seq={} start={} dur={} range={}..{} url={}",
                self.debug_name, self.sequence, self.start_time, self.duration, start, end, self.source_url
            ),
            None => format!(
                "{pad}{} seq={} start={} dur={} url={}",
                self.debug_name, self.sequence, self.start_time, self.duration, self.source_url
            ),
        }
    }
}

/// DASH `SegmentBase` playlist node (`adaptive::playlist::SegmentBase`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegmentBase {
    pub node_type: AttrsNodeType,
    pub parent_id: Option<usize>,
    pub timescale: Timescale,
    pub init_segment: Option<SegmentEntry>,
    pub index_segment: Option<SegmentEntry>,
    pub subsegments: Vec<SegmentEntry>,
    pub start_time: Stime,
    pub duration: Stime,
    pub source_url: String,
}

impl Default for SegmentBase {
    fn default() -> Self {
        Self::new(None)
    }
}

impl SegmentBase {
    /// Constructs a `SegmentBase` bound to an optional parent `SegmentInformation` handle.
    pub fn new(parent_id: Option<usize>) -> Self {
        Self {
            node_type: AttrsNodeType::SegmentBase,
            parent_id,
            timescale: Timescale::new(0),
            init_segment: None,
            index_segment: None,
            subsegments: Vec::new(),
            start_time: 0,
            duration: 0,
            source_url: String::new(),
        }
    }

    /// Constructs a `SegmentBase` with an explicit inherited timescale.
    pub fn with_timescale(parent_id: Option<usize>, timescale: Timescale) -> Self {
        let mut base = Self::new(parent_id);
        base.timescale = timescale;
        base
    }

    /// Sets the inherited timescale for this `SegmentBase`.
    pub fn set_inherited_timescale(&mut self, timescale: Timescale) {
        self.timescale = timescale;
    }

    /// Returns the inherited timescale (`inheritTimescale()`).
    pub const fn inherit_timescale(&self) -> Timescale {
        self.timescale
    }

    /// Sets the initialization segment (`InitSegment`).
    pub fn set_init_segment(&mut self, init: SegmentEntry) {
        self.init_segment = Some(init);
    }

    /// Returns the initialization segment if present (`getInitSegment()`).
    pub const fn get_init_segment(&self) -> Option<&SegmentEntry> {
        self.init_segment.as_ref()
    }

    /// Sets the index segment (`IndexSegment`).
    pub fn set_index_segment(&mut self, index: SegmentEntry) {
        self.index_segment = Some(index);
    }

    /// Returns the index segment if present (`getIndexSegment()`).
    pub const fn get_index_segment(&self) -> Option<&SegmentEntry> {
        self.index_segment.as_ref()
    }

    /// Appends a subsegment to `subsegments`.
    pub fn add_subsegment(&mut self, segment: SegmentEntry) {
        self.subsegments.push(segment);
    }

    /// Returns the slice of subsegments.
    pub fn subsegments(&self) -> &[SegmentEntry] {
        &self.subsegments
    }

    /// Finds the segment covering `time` in scaled units
    /// (`AbstractSegmentBaseType::findSegmentByScaledTime`).
    pub fn find_segment_by_scaled_time(
        segments: &[SegmentEntry],
        time: Stime,
    ) -> Option<&SegmentEntry> {
        if segments.is_empty() || (segments.len() > 1 && segments[1].start_time == 0) {
            return None;
        }

        let mut ret: Option<&SegmentEntry> = None;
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

    /// Finds the sequence number of the segment covering `time` in scaled units
    /// (`AbstractSegmentBaseType::findSegmentNumberByScaledTime`).
    ///
    /// Returns `u64::MAX` when no matching segment exists.
    pub fn find_segment_number_by_scaled_time(segments: &[SegmentEntry], time: Stime) -> u64 {
        match Self::find_segment_by_scaled_time(segments, time) {
            Some(seg) => seg.sequence_number(),
            None => u64::MAX,
        }
    }

    /// Returns the minimum buffered time ahead of segment index `curnum`
    /// (`SegmentBase::getMinAheadTime`).
    pub fn get_min_ahead_time(&self, curnum: u64) -> VlcTick {
        if self.subsegments.is_empty() || curnum >= (self.subsegments.len() - 1) as u64 {
            return 0;
        }

        let timescale = self.inherit_timescale();
        if !timescale.is_valid() {
            return 0;
        }

        let start_idx = (curnum as usize).saturating_add(1);
        let mut min_time: Stime = 0;
        for seg in &self.subsegments[start_idx..] {
            min_time = min_time.saturating_add(seg.duration);
        }

        timescale.to_time(min_time)
    }

    /// Returns the media segment at position `pos` (`SegmentBase::getMediaSegment`).
    pub fn get_media_segment(&self, pos: u64) -> Option<&SegmentEntry> {
        usize::try_from(pos)
            .ok()
            .and_then(|idx| self.subsegments.get(idx))
    }

    /// Returns `(segment, new_pos, gap)` for position `i_pos`
    /// (`SegmentBase::getNextMediaSegment`).
    pub fn get_next_media_segment(&self, i_pos: u64) -> (Option<&SegmentEntry>, u64, bool) {
        (self.get_media_segment(i_pos), i_pos, false)
    }

    /// Returns the starting segment number (`SegmentBase::getStartSegmentNumber`).
    pub const fn get_start_segment_number(&self) -> u64 {
        0
    }

    /// Resolves the segment sequence number corresponding to `time`
    /// (`SegmentBase::getSegmentNumberByTime`).
    pub fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        let timescale = self.inherit_timescale();
        if !timescale.is_valid() {
            return None;
        }
        let st = timescale.to_scaled(time);
        let num = Self::find_segment_number_by_scaled_time(&self.subsegments, st);
        if num == u64::MAX {
            None
        } else {
            Some(num)
        }
    }

    /// Returns `(playback_time, duration)` in `VlcTick` for segment `number`
    /// (`SegmentBase::getPlaybackTimeDurationBySegmentNumber`).
    pub fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)> {
        let timescale = self.inherit_timescale();
        let segment = self.get_media_segment(number)?;
        Some((
            timescale.to_time(segment.start_time),
            timescale.to_time(segment.duration),
        ))
    }

    /// Produces debug log lines for init, index, and subsegment entries
    /// (`SegmentBase::debug`).
    pub fn debug(&self, indent: usize) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(init) = &self.init_segment {
            lines.push(init.debug_line(indent));
        }
        if let Some(index) = &self.index_segment {
            lines.push(index.debug_line(indent));
        }
        for seg in &self.subsegments {
            lines.push(seg.debug_line(indent));
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_segment_base() -> SegmentBase {
        let mut base = SegmentBase::with_timescale(Some(42), Timescale::new(1000));
        base.add_subsegment(SegmentEntry::with_timing(0, 0, 2000));
        base.add_subsegment(SegmentEntry::with_timing(1, 2000, 3000));
        base.add_subsegment(SegmentEntry::with_timing(2, 5000, 4000));
        base
    }

    #[test]
    fn test_min_ahead_time_and_invalid_timescale() {
        let mut base = sample_segment_base();
        assert_eq!(base.get_min_ahead_time(0), vlc_tick_from_sec(7));
        assert_eq!(base.get_min_ahead_time(1), vlc_tick_from_sec(4));
        assert_eq!(base.get_min_ahead_time(2), 0);
        assert_eq!(base.get_min_ahead_time(99), 0);

        base.set_inherited_timescale(Timescale::new(0));
        assert_eq!(base.get_min_ahead_time(0), 0);

        let empty = SegmentBase::with_timescale(None, Timescale::new(1000));
        assert_eq!(empty.get_min_ahead_time(0), 0);
    }

    #[test]
    fn test_media_segment_and_next_media_segment() {
        let base = sample_segment_base();
        assert_eq!(base.get_start_segment_number(), 0);

        let seg1 = base.get_media_segment(1).expect("segment 1 exists");
        assert_eq!(seg1.start_time, 2000);
        assert_eq!(seg1.duration, 3000);
        assert!(base.get_media_segment(3).is_none());

        let (next_seg, new_pos, gap) = base.get_next_media_segment(2);
        assert_eq!(new_pos, 2);
        assert!(!gap);
        assert_eq!(next_seg.map(|s| s.sequence_number()), Some(2));
    }

    #[test]
    fn test_segment_number_by_time() {
        let mut base = sample_segment_base();
        assert_eq!(base.get_segment_number_by_time(0), Some(0));
        assert_eq!(base.get_segment_number_by_time(vlc_tick_from_ms(2500)), Some(1));
        assert_eq!(base.get_segment_number_by_time(vlc_tick_from_sec(5)), Some(2));
        assert_eq!(base.get_segment_number_by_time(vlc_tick_from_sec(12)), Some(2));
        assert_eq!(base.get_segment_number_by_time(-1), None);

        // When second segment has start_time == 0, lookup fails cleanly like upstream.
        base.subsegments[1].start_time = 0;
        assert_eq!(base.get_segment_number_by_time(vlc_tick_from_sec(1)), None);

        base.set_inherited_timescale(Timescale::new(0));
        assert_eq!(base.get_segment_number_by_time(0), None);
    }

    #[test]
    fn test_playback_time_duration_by_segment_number() {
        let base = sample_segment_base();
        assert_eq!(
            base.get_playback_time_duration_by_segment_number(1),
            Some((vlc_tick_from_sec(2), vlc_tick_from_sec(3)))
        );
        assert_eq!(base.get_playback_time_duration_by_segment_number(5), None);
    }

    #[test]
    fn test_debug_output_includes_init_index_and_subsegments() {
        let mut base = sample_segment_base();
        let mut init = SegmentEntry::new();
        init.debug_name = String::from("InitSegment");
        init.set_source_url("init.mp4");
        base.set_init_segment(init);

        let mut index = SegmentEntry::new();
        index.debug_name = String::from("IndexSegment");
        index.set_byte_range(0, 511);
        base.set_index_segment(index);

        let lines = base.debug(2);
        assert_eq!(lines.len(), 5);
        assert!(lines[0].starts_with("  InitSegment"));
        assert!(lines[1].contains("range=0..511"));
        assert!(lines[4].contains("seq=2 start=5000 dur=4000"));
    }
}
