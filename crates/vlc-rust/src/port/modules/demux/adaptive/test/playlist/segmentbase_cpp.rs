//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/test/playlist/SegmentBase.cpp`.
//!
//! Upstream copyright and license:
//! Copyright (C) 2020 VideoLabs, VideoLAN and VLC Authors
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use crate::prelude::*;

/// Scaled playlist timestamp (`adaptive::stime_t`).
pub type STime = i64;

/// Playlist timescale converter (`adaptive::Timescale`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Timescale {
    scale: u64,
}

impl Timescale {
    /// Creates a new timescale with `scale` ticks per second.
    pub const fn new(scale: u64) -> Self {
        Self { scale }
    }

    /// Returns the raw ticks-per-second scale factor.
    pub const fn scale(self) -> u64 {
        self.scale
    }

    /// Returns `true` when the timescale is non-zero.
    pub const fn is_valid(self) -> bool {
        self.scale != 0
    }

    /// Converts a scaled time value into a [`VlcTick`] (`CLOCK_FREQ` units).
    pub const fn to_time(self, t: STime) -> VlcTick {
        if self.scale == 0 {
            return 0;
        }
        let s = self.scale as i128;
        let t = t as i128;
        let v = t / s;
        let r = t % s;
        (v * (CLOCK_FREQ as i128) + r * (CLOCK_FREQ as i128) / s) as VlcTick
    }

    /// Converts a [`VlcTick`] into scaled timescale units.
    pub const fn to_scaled(self, t: VlcTick) -> STime {
        let s = self.scale as i128;
        let t = t as i128;
        let v = t / (CLOCK_FREQ as i128);
        let r = t % (CLOCK_FREQ as i128);
        (v * s + r * s / (CLOCK_FREQ as i128)) as STime
    }
}

/// Index split point (`adaptive::playlist::SegmentInformation::SplitPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SplitPoint {
    pub offset: usize,
    pub time: STime,
    pub duration: STime,
}

/// Media segment or subsegment (`adaptive::playlist::Segment` / `SubSegment`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Segment {
    pub start_time: STime,
    pub duration: STime,
    pub discontinuity: bool,
    start_byte: usize,
    end_byte: usize,
    sequence: u64,
    subsegments: Vec<Segment>,
}

impl Segment {
    /// Creates an empty segment with zero byte range and sequence `0`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a subsegment spanning `[start, end]`.
    pub fn new_subsegment(start: usize, end: usize) -> Self {
        let mut seg = Self::default();
        seg.set_byte_range(start, end);
        seg
    }

    /// Sets the inclusive byte range `[start, end]` (`end == 0` means open-ended).
    pub fn set_byte_range(&mut self, start: usize, end: usize) {
        self.start_byte = start;
        self.end_byte = end;
    }

    /// Sets the segment sequence number.
    pub fn set_sequence_number(&mut self, seq: u64) {
        self.sequence = seq;
    }

    /// Returns the segment sequence number.
    pub const fn get_sequence_number(&self) -> u64 {
        self.sequence
    }

    /// Returns the byte offset (`startByte`).
    pub const fn get_offset(&self) -> usize {
        self.start_byte
    }

    /// Returns the inclusive end byte (`endByte`).
    pub const fn get_end_byte(&self) -> usize {
        self.end_byte
    }

    /// Returns `true` if `byte` falls inside this segment's byte range.
    pub const fn contains(&self, byte: usize) -> bool {
        if self.start_byte == self.end_byte {
            return false;
        }
        byte >= self.start_byte && (self.end_byte == 0 || byte <= self.end_byte)
    }

    /// Appends a subsegment, assigning sequential numbering after the first item.
    pub fn add_sub_segment(&mut self, mut subsegment: Segment) {
        if !self.subsegments.is_empty() {
            subsegment.set_sequence_number(self.subsegments.len() as u64);
        }
        self.subsegments.push(subsegment);
    }

    /// Returns the slice of child subsegments.
    pub fn sub_segments(&self) -> &[Segment] {
        &self.subsegments
    }
}

/// Single-segment base with optional indexed subsegments (`adaptive::playlist::SegmentBase`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentBase {
    segment: Segment,
    timescale: Option<Timescale>,
}

impl SegmentBase {
    /// Creates a new `SegmentBase` without an inherited timescale.
    pub fn new() -> Self {
        Self::default()
    }

    /// Attaches a [`Timescale`] attribute to this `SegmentBase`.
    pub fn set_timescale(&mut self, timescale: Timescale) {
        self.timescale = Some(timescale);
    }

    /// Returns the effective [`Timescale`] (invalid `0` if unset).
    pub fn timescale(&self) -> Timescale {
        self.timescale.unwrap_or_default()
    }

    /// Sets the byte range on the underlying container segment.
    pub fn set_byte_range(&mut self, start: usize, end: usize) {
        self.segment.set_byte_range(start, end);
    }

    /// Sets the total duration (in scaled units) on the container segment.
    pub fn set_duration(&mut self, duration: STime) {
        self.segment.duration = duration;
    }

    /// Returns the total duration (in scaled units) on the container segment.
    pub const fn duration(&self) -> STime {
        self.segment.duration
    }

    /// Returns `true` if `byte` falls within the container segment's byte range.
    pub const fn contains(&self, byte: usize) -> bool {
        self.segment.contains(byte)
    }

    /// Appends a subsegment to the container segment.
    pub fn add_sub_segment(&mut self, subsegment: Segment) {
        self.segment.add_sub_segment(subsegment);
    }

    /// Returns all subsegments generated for this `SegmentBase`.
    pub fn sub_segments(&self) -> &[Segment] {
        self.segment.sub_segments()
    }

    /// Returns the initial segment number (`0`).
    pub const fn get_start_segment_number(&self) -> u64 {
        0
    }

    /// Returns the subsegment at index `pos`, if present.
    pub fn get_media_segment(&self, pos: u64) -> Option<&Segment> {
        let idx = usize::try_from(pos).ok()?;
        self.segment.sub_segments().get(idx)
    }

    /// Returns `(segment, next_pos, discontinuity_gap)` matching `SegmentBase::getNextMediaSegment`.
    pub fn get_next_media_segment(&self, pos: u64) -> Option<(&Segment, u64, bool)> {
        let seg = self.get_media_segment(pos)?;
        Some((seg, pos, false))
    }

    /// Returns the remaining buffered media time strictly ahead of `curnum`.
    pub fn get_min_ahead_time(&self, curnum: u64) -> VlcTick {
        let subs = self.segment.sub_segments();
        let Ok(cur) = usize::try_from(curnum) else {
            return 0;
        };
        if subs.is_empty() || cur >= subs.len() - 1 {
            return 0;
        }
        let timescale = self.timescale();
        if !timescale.is_valid() {
            return 0;
        }
        let min_time: STime = subs[cur + 1..].iter().map(|seg| seg.duration).sum();
        timescale.to_time(min_time)
    }

    /// Finds the segment covering scaled timestamp `time` (`AbstractSegmentBaseType::findSegmentByScaledTime`).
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

    /// Finds the sequence number covering scaled timestamp `time`.
    pub fn find_segment_number_by_scaled_time(segments: &[Segment], time: STime) -> Option<u64> {
        Self::find_segment_by_scaled_time(segments, time).map(Segment::get_sequence_number)
    }

    /// Resolves the segment sequence number covering playback `time`.
    pub fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        let timescale = self.timescale();
        if !timescale.is_valid() {
            return None;
        }
        let st = timescale.to_scaled(time);
        Self::find_segment_number_by_scaled_time(self.segment.sub_segments(), st)
    }

    /// Resolves `(start_time, duration)` in [`VlcTick`] units for segment `number`.
    pub fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)> {
        let timescale = self.timescale();
        let seg = self.get_media_segment(number)?;
        Some((timescale.to_time(seg.start_time), timescale.to_time(seg.duration)))
    }
}

/// Representation container holding a `SegmentBase` (`adaptive::playlist::BaseRepresentation`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BaseRepresentation {
    segment_base: Option<SegmentBase>,
}

impl BaseRepresentation {
    /// Creates an empty `BaseRepresentation`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Attaches a [`SegmentBase`] attribute to the representation.
    pub fn set_segment_base(&mut self, segment_base: SegmentBase) {
        self.segment_base = Some(segment_base);
    }

    /// Returns a shared reference to the attached [`SegmentBase`].
    pub fn segment_base(&self) -> Option<&SegmentBase> {
        self.segment_base.as_ref()
    }

    /// Returns a mutable reference to the attached [`SegmentBase`].
    pub fn segment_base_mut(&mut self) -> Option<&mut SegmentBase> {
        self.segment_base.as_mut()
    }

    /// Splits the attached `SegmentBase` into subsegments using `splitlist`
    /// (`SegmentInformation::SplitUsingIndex`).
    pub fn split_using_index(&mut self, splitlist: &[SplitPoint]) {
        let Some(segment_base) = self.segment_base.as_mut() else {
            return;
        };

        let mut prevstart: usize = 0;
        let mut prevtime: STime = 0;
        let mut last_split = SplitPoint::default();

        for (idx, &split) in splitlist.iter().enumerate() {
            last_split = split;
            if idx != 0 {
                insert_into_segment(
                    segment_base,
                    prevstart,
                    split.offset.wrapping_sub(1),
                    prevtime,
                    split.duration,
                );
            }
            prevstart = split.offset;
            prevtime = split.time;
        }

        if splitlist.len() == 1 {
            insert_into_segment(segment_base, prevstart, 0, prevtime, last_split.duration);
        } else if splitlist.len() > 1 {
            insert_into_segment(
                segment_base,
                prevstart,
                last_split.offset.wrapping_sub(1),
                prevtime,
                last_split.duration,
            );
        }
    }
}

fn insert_into_segment(
    container: &mut SegmentBase,
    start: usize,
    end: usize,
    time: STime,
    duration: STime,
) {
    if end == 0 || container.contains(end) {
        let mut subsegment = Segment::new_subsegment(start, end);
        subsegment.start_time = time;
        subsegment.duration = duration;
        container.add_sub_segment(subsegment);
    }
}

fn expect(cond: bool, context: &str) -> VlcResult<()> {
    if cond {
        Ok(())
    } else {
        Err(VlcError::Generic(format!("SegmentBase_test failed: {context}")))
    }
}

/// Port of upstream `SegmentBase_test()` returning a structured [`VlcResult`].
pub fn segment_base_test() -> VlcResult<()> {
    let mut rep = BaseRepresentation::new();
    let mut segment_base = SegmentBase::new();
    let timescale = Timescale::new(100);
    segment_base.set_timescale(timescale);
    rep.set_segment_base(segment_base);

    /* Check failures */
    {
        let sb = rep
            .segment_base()
            .ok_or_else(|| VlcError::Generic("missing SegmentBase".to_string()))?;
        expect(sb.get_media_segment(0).is_none(), "initial getMediaSegment(0)")?;
        expect(
            sb.get_segment_number_by_time(1).is_none(),
            "initial getSegmentNumberByTime(1)",
        )?;
        expect(
            sb.get_next_media_segment(0).is_none(),
            "initial getNextMediaSegment(0)",
        )?;
        expect(
            sb.get_playback_time_duration_by_segment_number(0).is_none(),
            "initial getPlaybackTimeDurationBySegmentNumber(0)",
        )?;
    }

    /* Create a split range */
    let mut splitlist = Vec::with_capacity(10);
    for i in 0..10 {
        splitlist.push(SplitPoint {
            time: i as STime * 100,
            duration: 100,
            offset: 123 + i * 100,
        });
    }
    rep.split_using_index(&splitlist);

    /* For now we can't tell anything without main segment byte range */
    {
        let sb = rep
            .segment_base()
            .ok_or_else(|| VlcError::Generic("missing SegmentBase".to_string()))?;
        expect(
            sb.get_media_segment(0).is_none(),
            "getMediaSegment(0) without byte range",
        )?;
    }

    {
        let sb = rep
            .segment_base_mut()
            .ok_or_else(|| VlcError::Generic("missing SegmentBase".to_string()))?;
        sb.set_byte_range(111, 2000);
        sb.set_duration(100 * 10);
    }

    rep.split_using_index(&splitlist);

    let sb = rep
        .segment_base()
        .ok_or_else(|| VlcError::Generic("missing SegmentBase".to_string()))?;
    expect(!sb.sub_segments().is_empty(), "subSegments non-empty")?;
    expect(sb.get_media_segment(0).is_some(), "getMediaSegment(0) present")?;
    expect(
        sb.get_min_ahead_time(0) == timescale.to_time(9 * 100),
        "getMinAheadTime(0)",
    )?;
    let number = sb
        .get_segment_number_by_time(timescale.to_time(9 * 100 - 1))
        .ok_or_else(|| VlcError::Generic("getSegmentNumberByTime failed".to_string()))?;
    expect(number == 8, "segment number == 8")?;
    expect(
        sb.get_min_ahead_time(7) == timescale.to_time(2 * 100),
        "getMinAheadTime(7)",
    )?;
    let (time, duration) = sb
        .get_playback_time_duration_by_segment_number(7)
        .ok_or_else(|| {
            VlcError::Generic("getPlaybackTimeDurationBySegmentNumber(7) failed".to_string())
        })?;
    expect(time == timescale.to_time(7 * 100), "playback time for seg 7")?;
    expect(duration == timescale.to_time(100), "duration for seg 7")?;

    let seg = sb
        .get_media_segment(7)
        .ok_or_else(|| VlcError::Generic("getMediaSegment(7) missing".to_string()))?;
    expect(seg.get_sequence_number() == 7, "seg 7 sequence number")?;
    expect(seg.get_offset() == 123 + 7 * 100, "seg 7 offset")?;

    let (next_seg, next_number, discont) = sb
        .get_next_media_segment(7)
        .ok_or_else(|| VlcError::Generic("getNextMediaSegment(7) missing".to_string()))?;
    expect(next_seg.get_sequence_number() == 7, "next seg 7 sequence")?;
    expect(next_number == 7, "next_number == 7")?;
    expect(!discont, "!discont")?;

    Ok(())
}

/// Upstream C-style entrypoint `SegmentBase_test()` returning `0` on success, `1` on failure.
#[allow(non_snake_case)]
pub fn SegmentBase_test() -> i32 {
    if segment_base_test().is_ok() {
        0
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_segment_base_upstream_suite() {
        assert_eq!(segment_base_test(), Ok(()));
        assert_eq!(SegmentBase_test(), 0);
    }

    #[test]
    fn test_timescale_conversions() {
        let invalid = Timescale::new(0);
        assert!(!invalid.is_valid());
        assert_eq!(invalid.to_time(500), 0);

        let ts = Timescale::new(100);
        assert!(ts.is_valid());
        assert_eq!(ts.scale(), 100);
        assert_eq!(ts.to_time(900), vlc_tick_from_sec(9));
        assert_eq!(ts.to_time(899), 8_990_000);
        assert_eq!(ts.to_scaled(8_990_000), 899);
    }

    #[test]
    fn test_split_using_index_empty_and_single() {
        let mut rep = BaseRepresentation::new();
        let mut sb = SegmentBase::new();
        sb.set_timescale(Timescale::new(100));
        sb.set_byte_range(100, 1000);
        rep.set_segment_base(sb);

        rep.split_using_index(&[]);
        assert!(rep.segment_base().unwrap().sub_segments().is_empty());

        rep.split_using_index(&[SplitPoint {
            offset: 120,
            time: 50,
            duration: 200,
        }]);
        let subs = rep.segment_base().unwrap().sub_segments();
        assert_eq!(subs.len(), 1);
        assert_eq!(subs[0].get_offset(), 120);
        assert_eq!(subs[0].get_end_byte(), 0);
        assert_eq!(subs[0].start_time, 50);
        assert_eq!(subs[0].duration, 200);
    }

    #[test]
    fn test_segment_lookup_edge_cases() {
        let mut rep = BaseRepresentation::new();
        let mut sb = SegmentBase::new();
        let ts = Timescale::new(100);
        sb.set_timescale(ts);
        sb.set_byte_range(100, 1000);
        rep.set_segment_base(sb);

        let splits = [
            SplitPoint {
                offset: 150,
                time: 100,
                duration: 50,
            },
            SplitPoint {
                offset: 300,
                time: 150,
                duration: 50,
            },
        ];
        rep.split_using_index(&splits);

        let sb = rep.segment_base().unwrap();
        assert_eq!(sb.get_start_segment_number(), 0);
        assert_eq!(sb.get_min_ahead_time(1), 0);
        assert_eq!(sb.get_min_ahead_time(99), 0);
        assert_eq!(sb.get_segment_number_by_time(ts.to_time(50)), None);
        assert_eq!(sb.get_playback_time_duration_by_segment_number(2), None);
    }
}
