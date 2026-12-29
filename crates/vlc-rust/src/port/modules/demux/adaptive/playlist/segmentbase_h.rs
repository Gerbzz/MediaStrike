//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/SegmentBase.h`
//! (and its paired implementation contract in `SegmentBase.cpp`).
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/playlist/SegmentBase.h`
//! - Copyright (C) 2010 - 2012 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::fmt;

use crate::prelude::*;

/// Scaled media timestamp (`adaptive::stime_t` from `modules/demux/adaptive/Time.hpp`).
pub type Stime = i64;

/// Sentinel returned when no segment matches a scaled time lookup (`std::numeric_limits<uint64_t>::max()`).
pub const SEGMENT_NUMBER_INVALID: u64 = u64::MAX;

/// Adaptive streaming timescale converter (`adaptive::Timescale` from `Time.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Timescale {
    scale: u64,
}

impl Timescale {
    /// Creates a new [`Timescale`] with the given ticks-per-second value (`0` means invalid/unset).
    pub const fn new(scale: u64) -> Self {
        Self { scale }
    }

    /// Returns the raw scale factor (ticks per second).
    pub const fn scale(self) -> u64 {
        self.scale
    }

    /// Returns `true` when the timescale is non-zero.
    pub const fn is_valid(self) -> bool {
        self.scale != 0
    }

    /// Converts a scaled timestamp (`Stime`) into `VlcTick` microseconds.
    pub fn to_time(self, t: Stime) -> VlcTick {
        if self.scale == 0 {
            return 0;
        }
        let scale = self.scale as i128;
        let freq = CLOCK_FREQ as i128;
        let t128 = t as i128;
        let v = t128 / scale;
        let r = t128 % scale;
        let ticks = v.saturating_mul(freq).saturating_add((r.saturating_mul(freq)) / scale);
        ticks.clamp(i64::MIN as i128, i64::MAX as i128) as VlcTick
    }

    /// Converts a `VlcTick` microsecond timestamp into scaled units (`Stime`).
    pub fn to_scaled(self, t: VlcTick) -> Stime {
        if self.scale == 0 {
            return 0;
        }
        let scale = self.scale as i128;
        let freq = CLOCK_FREQ as i128;
        let t128 = t as i128;
        let v = t128 / freq;
        let r = t128 % freq;
        let scaled = v.saturating_mul(scale).saturating_add((r.saturating_mul(scale)) / freq);
        scaled.clamp(i64::MIN as i128, i64::MAX as i128) as Stime
    }
}

impl From<u64> for Timescale {
    fn from(scale: u64) -> Self {
        Self::new(scale)
    }
}

impl From<Timescale> for u64 {
    fn from(ts: Timescale) -> Self {
        ts.scale
    }
}

/// Attribute node classification (`AttrsNode::Type` from `Inheritables.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AttrsNodeType {
    #[default]
    SegmentBase,
    SegmentList,
    SegmentTemplate,
    Timeline,
    Other,
}

/// Parent container context (`adaptive::playlist::SegmentInformation`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentInformation {
    pub timescale: Timescale,
    pub start_number: u64,
    pub id: String,
    pub base_url: String,
}

impl SegmentInformation {
    /// Creates an empty [`SegmentInformation`] with an unset timescale.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a [`SegmentInformation`] with the given inherited [`Timescale`].
    pub fn with_timescale(timescale: Timescale) -> Self {
        Self {
            timescale,
            ..Self::default()
        }
    }

    /// Returns the effective [`Timescale`] for this node.
    pub const fn inherit_timescale(&self) -> Timescale {
        self.timescale
    }
}

/// Media segment descriptor (`adaptive::playlist::Segment` / `ISegment` from `Segment.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Segment {
    pub start_time: Stime,
    pub duration: Stime,
    pub discontinuity: bool,
    pub start_byte: usize,
    pub end_byte: usize,
    pub debug_name: String,
    pub templated: bool,
    pub sequence: u64,
    pub discontinuity_sequence_number: u64,
    pub display_time: VlcTick,
    pub source_url: String,
    pub subsegments: Vec<Segment>,
}

impl Default for Segment {
    fn default() -> Self {
        Self {
            start_time: 0,
            duration: 0,
            discontinuity: false,
            start_byte: 0,
            end_byte: 0,
            debug_name: "Segment".to_string(),
            templated: false,
            sequence: 0,
            discontinuity_sequence_number: 0,
            display_time: VLC_TICK_INVALID,
            source_url: String::new(),
            subsegments: Vec::new(),
        }
    }
}

impl Segment {
    /// Creates a default [`Segment`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a byte-ranged [`Segment`] (`SubSegment` equivalent).
    pub fn sub_segment(start_byte: usize, end_byte: usize) -> Self {
        Self {
            start_byte,
            end_byte,
            debug_name: "SubSegment".to_string(),
            ..Self::default()
        }
    }

    /// Sets the source URL (`setSourceUrl`).
    pub fn set_source_url(&mut self, url: impl Into<String>) {
        self.source_url = url.into();
    }

    /// Returns the source URL.
    pub fn source_url(&self) -> &str {
        &self.source_url
    }

    /// Sets the inclusive byte range (`setByteRange`).
    pub fn set_byte_range(&mut self, start: usize, end: usize) {
        self.start_byte = start;
        self.end_byte = end;
    }

    /// Returns the configured `(start_byte, end_byte)` range.
    pub const fn byte_range(&self) -> (usize, usize) {
        (self.start_byte, self.end_byte)
    }

    /// Sets the media sequence number (`setSequenceNumber`).
    pub fn set_sequence_number(&mut self, seq: u64) {
        self.sequence = seq;
    }

    /// Returns the media sequence number (`getSequenceNumber`).
    pub const fn sequence_number(&self) -> u64 {
        self.sequence
    }

    /// Sets the discontinuity sequence number (`setDiscontinuitySequenceNumber`).
    pub fn set_discontinuity_sequence_number(&mut self, seq: u64) {
        self.discontinuity_sequence_number = seq;
    }

    /// Returns the discontinuity sequence number (`getDiscontinuitySequenceNumber`).
    pub const fn discontinuity_sequence_number(&self) -> u64 {
        self.discontinuity_sequence_number
    }

    /// Returns whether this segment uses URL templating (`isTemplate`).
    pub const fn is_template(&self) -> bool {
        self.templated
    }

    /// Returns the starting byte offset (`getOffset`).
    pub const fn offset(&self) -> usize {
        self.start_byte
    }

    /// Checks whether `byte` lies within `[start_byte, end_byte]` (`contains`).
    pub const fn contains(&self, byte: usize) -> bool {
        if self.end_byte == 0 && self.start_byte == 0 {
            return false;
        }
        byte >= self.start_byte && byte <= self.end_byte
    }

    /// Sets the presentation display timestamp (`setDisplayTime`).
    pub fn set_display_time(&mut self, t: VlcTick) {
        self.display_time = t;
    }

    /// Returns the presentation display timestamp (`getDisplayTime`).
    pub const fn display_time(&self) -> VlcTick {
        self.display_time
    }

    /// Returns the slice of child subsegments (`subSegments`).
    pub fn sub_segments(&self) -> &[Segment] {
        &self.subsegments
    }

    /// Appends a child subsegment (`addSubSegment`).
    pub fn add_sub_segment(&mut self, sub: Segment) {
        self.subsegments.push(sub);
    }

    /// Formats a human-readable debug line for this segment (`debug`).
    pub fn debug_line(&self, indent: usize) -> String {
        let pad = " ".repeat(indent);
        if self.end_byte > 0 {
            format!(
                "{pad}{} #{} url={} range={}..{} start={} dur={}",
                self.debug_name,
                self.sequence,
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
                self.sequence,
                self.source_url,
                self.start_time,
                self.duration
            )
        }
    }
}

/// Initialization segment (`adaptive::playlist::InitSegment` from `Segment.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InitSegment(pub Segment);

impl Default for InitSegment {
    fn default() -> Self {
        Self::new()
    }
}

impl InitSegment {
    /// Creates a new [`InitSegment`].
    pub fn new() -> Self {
        let mut seg = Segment::new();
        seg.debug_name = "InitSegment".to_string();
        Self(seg)
    }

    /// Returns a reference to the underlying [`Segment`].
    pub const fn as_segment(&self) -> &Segment {
        &self.0
    }

    /// Returns a mutable reference to the underlying [`Segment`].
    pub fn as_segment_mut(&mut self) -> &mut Segment {
        &mut self.0
    }
}

/// Segment index (`adaptive::playlist::IndexSegment` from `Segment.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IndexSegment(pub Segment);

impl Default for IndexSegment {
    fn default() -> Self {
        Self::new()
    }
}

impl IndexSegment {
    /// Creates a new [`IndexSegment`].
    pub fn new() -> Self {
        let mut seg = Segment::new();
        seg.debug_name = "IndexSegment".to_string();
        Self(seg)
    }

    /// Returns a reference to the underlying [`Segment`].
    pub const fn as_segment(&self) -> &Segment {
        &self.0
    }

    /// Returns a mutable reference to the underlying [`Segment`].
    pub fn as_segment_mut(&mut self) -> &mut Segment {
        &mut self.0
    }
}

/// Finds the segment containing `time` (in scaled units) using the exact traversal from
/// `AbstractSegmentBaseType::findSegmentByScaledTime`.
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

/// Finds the sequence number of the segment containing `time` (in scaled units), returning
/// [`SEGMENT_NUMBER_INVALID`] when no segment matches (`AbstractSegmentBaseType::findSegmentNumberByScaledTime`).
pub fn find_segment_number_by_scaled_time(segments: &[Segment], time: Stime) -> u64 {
    find_segment_by_scaled_time(segments, time)
        .map_or(SEGMENT_NUMBER_INVALID, Segment::sequence_number)
}

/// Abstract base interface for segment containers (`adaptive::playlist::AbstractSegmentBaseType`).
pub trait AbstractSegmentBaseType {
    /// Returns the buffered ahead duration starting after segment `curnum`.
    fn get_min_ahead_time(&self, curnum: u64) -> VlcTick;

    /// Returns the media segment at index/number `pos`, if present.
    fn get_media_segment(&self, pos: u64) -> Option<&Segment>;

    /// Returns the initialization segment, if configured.
    fn get_init_segment(&self) -> Option<&InitSegment> {
        None
    }

    /// Returns the index segment, if configured.
    fn get_index_segment(&self) -> Option<&IndexSegment> {
        None
    }

    /// Resolves the next media segment at `pos`, returning `(segment, new_pos, gap)`.
    fn get_next_media_segment(&self, pos: u64) -> (Option<&Segment>, u64, bool);

    /// Returns the starting segment number.
    fn get_start_segment_number(&self) -> u64;

    /// Looks up the segment number covering playback timestamp `time`.
    fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64>;

    /// Returns `(start_time, duration)` in `VlcTick` units for segment `number`.
    fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)>;

    /// Produces debug log lines for this segment base and its children.
    fn debug(&self, indent: usize) -> Vec<String>;
}

/// Single-segment / sub-segmented base representation (`adaptive::playlist::SegmentBase`).
///
/// Mirrors `SegmentBase` in `modules/demux/adaptive/playlist/SegmentBase.h`, which
/// inherits both `Segment` and `AbstractSegmentBaseType` and holds an optional
/// parent `SegmentInformation`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentBase {
    /// Base `Segment` fields and child `subsegments`.
    pub segment: Segment,
    /// Optional parent `SegmentInformation` (`SegmentInformation *parent`).
    pub parent: Option<SegmentInformation>,
    /// Attribute node type (`AttrsNode::Type::SegmentBase`).
    pub node_type: AttrsNodeType,
    /// Optional initialization segment (`Initializable<InitSegment>`).
    pub init_segment: Option<InitSegment>,
    /// Optional index segment (`Indexable<IndexSegment>`).
    pub index_segment: Option<IndexSegment>,
    /// Local timescale override; falls back to `parent.inherit_timescale()` when unset.
    pub timescale: Timescale,
}

impl Default for SegmentBase {
    fn default() -> Self {
        Self::new(None)
    }
}

impl SegmentBase {
    /// Constructs a new [`SegmentBase`] with an optional parent [`SegmentInformation`].
    pub fn new(parent: Option<SegmentInformation>) -> Self {
        let mut segment = Segment::new();
        segment.debug_name = "SegmentBase".to_string();
        Self {
            segment,
            parent,
            node_type: AttrsNodeType::SegmentBase,
            init_segment: None,
            index_segment: None,
            timescale: Timescale::default(),
        }
    }

    /// Constructs a [`SegmentBase`] with a parent carrying the specified [`Timescale`].
    pub fn with_timescale(timescale: Timescale) -> Self {
        Self::new(Some(SegmentInformation::with_timescale(timescale)))
    }

    /// Resolves the effective [`Timescale`] from this node or its parent (`inheritTimescale`).
    pub fn inherit_timescale(&self) -> Timescale {
        if self.timescale.is_valid() {
            self.timescale
        } else if let Some(parent) = &self.parent {
            parent.inherit_timescale()
        } else {
            Timescale::default()
        }
    }

    /// Sets the initialization segment.
    pub fn set_init_segment(&mut self, init: InitSegment) {
        self.init_segment = Some(init);
    }

    /// Sets the index segment.
    pub fn set_index_segment(&mut self, index: IndexSegment) {
        self.index_segment = Some(index);
    }

    /// Appends a subsegment to this `SegmentBase`.
    pub fn add_sub_segment(&mut self, sub: Segment) {
        self.segment.add_sub_segment(sub);
    }

    /// Returns all child subsegments.
    pub fn sub_segments(&self) -> &[Segment] {
        self.segment.sub_segments()
    }

    /// Returns the total ahead duration after subsegment `curnum` (`SegmentBase::getMinAheadTime`).
    pub fn get_min_ahead_time(&self, curnum: u64) -> VlcTick {
        let subsegments = &self.segment.subsegments;
        if subsegments.is_empty() || curnum >= (subsegments.len() - 1) as u64 {
            return 0;
        }

        let timescale = self.inherit_timescale();
        if !timescale.is_valid() {
            return 0;
        }

        let start_idx = (curnum as usize).saturating_add(1);
        let min_time: Stime = subsegments[start_idx..]
            .iter()
            .fold(0i64, |acc, seg| acc.saturating_add(seg.duration));

        timescale.to_time(min_time)
    }

    /// Returns the subsegment at index `number` (`SegmentBase::getMediaSegment`).
    pub fn get_media_segment(&self, number: u64) -> Option<&Segment> {
        usize::try_from(number)
            .ok()
            .and_then(|idx| self.segment.subsegments.get(idx))
    }

    /// Resolves the next media segment (`SegmentBase::getNextMediaSegment`).
    ///
    /// Returns `(segment, new_pos, gap)` where `gap` is always `false` and `new_pos == pos`.
    pub fn get_next_media_segment(&self, pos: u64) -> (Option<&Segment>, u64, bool) {
        (self.get_media_segment(pos), pos, false)
    }

    /// Returns the initial segment number, always `0` (`SegmentBase::getStartSegmentNumber`).
    pub const fn get_start_segment_number(&self) -> u64 {
        0
    }

    /// Finds the segment number matching `time` (`SegmentBase::getSegmentNumberByTime`).
    pub fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        let timescale = self.inherit_timescale();
        if !timescale.is_valid() {
            return None;
        }
        let st = timescale.to_scaled(time);
        let num = find_segment_number_by_scaled_time(&self.segment.subsegments, st);
        if num == SEGMENT_NUMBER_INVALID {
            None
        } else {
            Some(num)
        }
    }

    /// Returns `(start_time, duration)` in `VlcTick` for segment `number`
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

    /// Formats debug lines for init/index segments and all child subsegments (`SegmentBase::debug`).
    pub fn debug(&self, indent: usize) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(init) = &self.init_segment {
            lines.push(init.as_segment().debug_line(indent));
        }
        if let Some(index) = &self.index_segment {
            lines.push(index.as_segment().debug_line(indent));
        }
        for seg in &self.segment.subsegments {
            lines.push(seg.debug_line(indent));
        }
        lines
    }
}

impl AbstractSegmentBaseType for SegmentBase {
    fn get_min_ahead_time(&self, curnum: u64) -> VlcTick {
        SegmentBase::get_min_ahead_time(self, curnum)
    }

    fn get_media_segment(&self, pos: u64) -> Option<&Segment> {
        SegmentBase::get_media_segment(self, pos)
    }

    fn get_init_segment(&self) -> Option<&InitSegment> {
        self.init_segment.as_ref()
    }

    fn get_index_segment(&self) -> Option<&IndexSegment> {
        self.index_segment.as_ref()
    }

    fn get_next_media_segment(&self, pos: u64) -> (Option<&Segment>, u64, bool) {
        SegmentBase::get_next_media_segment(self, pos)
    }

    fn get_start_segment_number(&self) -> u64 {
        SegmentBase::get_start_segment_number(self)
    }

    fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        SegmentBase::get_segment_number_by_time(self, time)
    }

    fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)> {
        SegmentBase::get_playback_time_duration_by_segment_number(self, number)
    }

    fn debug(&self, indent: usize) -> Vec<String> {
        SegmentBase::debug(self, indent)
    }
}

impl fmt::Display for SegmentBase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let lines = self.debug(0);
        if lines.is_empty() {
            write!(f, "{}", self.segment.debug_line(0))
        } else {
            write!(f, "{}", lines.join("\n"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_subsegment(seq: u64, start_time: Stime, duration: Stime) -> Segment {
        let mut seg = Segment::sub_segment(0, 0);
        seg.set_sequence_number(seq);
        seg.start_time = start_time;
        seg.duration = duration;
        seg
    }

    #[test]
    fn timescale_conversions_and_invalid_behavior() {
        let invalid = Timescale::new(0);
        assert!(!invalid.is_valid());
        assert_eq!(invalid.to_time(1_000), 0);
        assert_eq!(invalid.to_scaled(vlc_tick_from_sec(1)), 0);

        let ts_90k = Timescale::new(90_000);
        assert!(ts_90k.is_valid());
        assert_eq!(ts_90k.to_time(90_000), vlc_tick_from_sec(1));
        assert_eq!(ts_90k.to_scaled(vlc_tick_from_sec(2)), 180_000);
        assert_eq!(ts_90k.to_time(45_000), vlc_tick_from_ms(500));
    }

    #[test]
    fn empty_segment_base_defaults() {
        let base = SegmentBase::new(None);
        assert_eq!(base.node_type, AttrsNodeType::SegmentBase);
        assert_eq!(base.get_start_segment_number(), 0);
        assert_eq!(base.get_min_ahead_time(0), 0);
        assert!(base.get_media_segment(0).is_none());
        assert_eq!(base.get_next_media_segment(0), (None, 0, false));
        assert_eq!(base.get_segment_number_by_time(vlc_tick_from_sec(1)), None);
        assert_eq!(base.get_playback_time_duration_by_segment_number(0), None);
    }

    #[test]
    fn min_ahead_time_and_next_segment_progression() {
        let mut base = SegmentBase::with_timescale(Timescale::new(1_000));
        base.add_sub_segment(make_subsegment(0, 0, 2_000));
        base.add_sub_segment(make_subsegment(1, 2_000, 3_000));
        base.add_sub_segment(make_subsegment(2, 5_000, 4_000));

        assert_eq!(base.get_min_ahead_time(0), vlc_tick_from_sec(7));
        assert_eq!(base.get_min_ahead_time(1), vlc_tick_from_sec(4));
        assert_eq!(base.get_min_ahead_time(2), 0);
        assert_eq!(base.get_min_ahead_time(99), 0);

        let (seg1, new_pos1, gap1) = base.get_next_media_segment(1);
        assert!(!gap1);
        assert_eq!(new_pos1, 1);
        assert_eq!(seg1.map(Segment::sequence_number), Some(1));

        assert_eq!(base.get_next_media_segment(5), (None, 5, false));
    }

    #[test]
    fn time_lookup_and_playback_duration() {
        let mut base = SegmentBase::with_timescale(Timescale::new(1_000));
        base.add_sub_segment(make_subsegment(10, 1_000, 2_000));
        base.add_sub_segment(make_subsegment(11, 3_000, 2_000));
        base.add_sub_segment(make_subsegment(12, 5_000, 2_000));

        assert_eq!(base.get_segment_number_by_time(vlc_tick_from_ms(500)), None);
        assert_eq!(
            base.get_segment_number_by_time(vlc_tick_from_ms(1_500)),
            Some(10)
        );
        assert_eq!(
            base.get_segment_number_by_time(vlc_tick_from_ms(3_000)),
            Some(11)
        );
        assert_eq!(
            base.get_segment_number_by_time(vlc_tick_from_ms(6_000)),
            Some(12)
        );

        assert_eq!(
            base.get_playback_time_duration_by_segment_number(1),
            Some((vlc_tick_from_sec(3), vlc_tick_from_sec(2)))
        );
        assert_eq!(base.get_playback_time_duration_by_segment_number(3), None);

        // Multiple segments starting at scaled time 0 are treated as unindexed per upstream.
        let unindexed = vec![
            make_subsegment(0, 0, 1_000),
            make_subsegment(1, 0, 1_000),
        ];
        assert_eq!(
            find_segment_number_by_scaled_time(&unindexed, 500),
            SEGMENT_NUMBER_INVALID
        );
    }

    #[test]
    fn trait_object_and_debug_output() {
        let mut base = SegmentBase::with_timescale(Timescale::new(1_000));
        let mut init = InitSegment::new();
        init.as_segment_mut().set_source_url("init.mp4");
        init.as_segment_mut().set_byte_range(0, 511);
        base.set_init_segment(init);

        let mut index = IndexSegment::new();
        index.as_segment_mut().set_source_url("index.sidx");
        base.set_index_segment(index);

        let mut sub = make_subsegment(0, 0, 1_000);
        sub.set_source_url("media.m4s");
        base.add_sub_segment(sub);

        let iface: &dyn AbstractSegmentBaseType = &base;
        assert!(iface.get_init_segment().is_some());
        assert!(iface.get_index_segment().is_some());
        assert_eq!(iface.get_start_segment_number(), 0);

        let lines = iface.debug(2);
        assert_eq!(lines.len(), 3);
        assert!(lines[0].starts_with("  InitSegment #0 url=init.mp4 range=0..511"));
        assert!(lines[1].starts_with("  IndexSegment #0 url=index.sidx"));
        assert!(lines[2].starts_with("  SubSegment #0 url=media.m4s"));
    }
}
