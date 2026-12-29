//! Adaptive streaming time definitions ported from `videolan/vlc`
//! `modules/demux/adaptive/Time.hpp`.
//!
//! Copyright © 2015 - VideoLAN and VLC Authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published
//! by the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use std::collections::VecDeque;

use crate::prelude::*;

/// Scaled time value (`adaptive::stime_t`).
pub type Stime = i64;

/// C++-style alias for [`Stime`] (`adaptive::stime_t`).
#[allow(non_camel_case_types)]
pub type stime_t = Stime;

/// Quarter of the 33-bit 90 kHz MPEG-TS rollover duration in VLC ticks,
/// used by [`SynchronizationReferences::add_reference`] to avoid false rollovers.
pub const QUARTER_ROLL: VlcTick = (0x1_FFFF_FFFF_i64 * 100 / 9) >> 2;

/// Maximum number of retained entries before [`SynchronizationReferences::add_reference`]
/// trims the back of the list (matching upstream `while (refs.size() > 10)`).
const MAX_RETAINED_BEFORE_PUSH: usize = 10;

/// Rational timebase converting between [`Stime`] scaled units and [`VlcTick`]
/// (`adaptive::Timescale`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Timescale {
    scale: u64,
}

impl Timescale {
    /// Creates a new timescale with the given ticks-per-second `scale`.
    /// A `scale` of `0` represents an invalid timescale.
    pub const fn new(scale: u64) -> Self {
        Self { scale }
    }

    /// Returns the raw scale value.
    pub const fn scale(self) -> u64 {
        self.scale
    }

    /// Returns `true` if `scale` is non-zero (`Timescale::isValid`).
    pub const fn is_valid(self) -> bool {
        self.scale != 0
    }

    /// Converts a scaled timestamp `t` into a [`VlcTick`] (`Timescale::ToTime`).
    /// Returns `0` (`VLC_TICK_INVALID`) when the timescale is invalid (`scale == 0`).
    pub const fn to_time(self, t: Stime) -> VlcTick {
        if self.scale == 0 {
            return 0;
        }
        let s = self.scale as i128;
        let ti = t as i128;
        let cf = CLOCK_FREQ as i128;
        let v = ti / s;
        let r = ti % s;
        (v * cf + (r * cf) / s) as VlcTick
    }

    /// Converts a [`VlcTick`] into scaled units [`Stime`] (`Timescale::ToScaled`).
    pub const fn to_scaled(self, t: VlcTick) -> Stime {
        let s = self.scale as i128;
        let ti = t as i128;
        let cf = CLOCK_FREQ as i128;
        let v = ti / cf;
        let r = ti % cf;
        (v * s + (r * s) / cf) as Stime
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

/// Segment-relative demux, media, and display timestamps (`adaptive::SegmentTimes`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SegmentTimes {
    pub demux: VlcTick,
    pub media: VlcTick,
    pub display: VlcTick,
}

impl Default for SegmentTimes {
    fn default() -> Self {
        Self {
            demux: VLC_TICK_INVALID,
            media: VLC_TICK_INVALID,
            display: VLC_TICK_INVALID,
        }
    }
}

impl SegmentTimes {
    /// Creates a [`SegmentTimes`] with explicit `demux`, `media`, and `display` ticks.
    pub const fn new(demux: VlcTick, media: VlcTick, display: VlcTick) -> Self {
        Self {
            demux,
            media,
            display,
        }
    }

    /// Creates a [`SegmentTimes`] with `demux` and `media` ticks and
    /// `display` initialized to `VLC_TICK_INVALID`.
    pub const fn from_demux_media(demux: VlcTick, media: VlcTick) -> Self {
        Self {
            demux,
            media,
            display: VLC_TICK_INVALID,
        }
    }

    /// Shifts every valid (`!= VLC_TICK_INVALID`) timestamp field by `v`
    /// (`SegmentTimes::offsetBy`).
    pub fn offset_by(&mut self, v: VlcTick) {
        if v == 0 {
            return;
        }
        if self.demux != VLC_TICK_INVALID {
            self.demux += v;
        }
        if self.media != VLC_TICK_INVALID {
            self.media += v;
        }
        if self.display != VLC_TICK_INVALID {
            self.display += v;
        }
    }
}

/// Combined continuous timeline and segment-relative timestamps (`adaptive::Times`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Times {
    pub continuous: VlcTick,
    pub segment: SegmentTimes,
}

impl Default for Times {
    fn default() -> Self {
        Self {
            continuous: VLC_TICK_INVALID,
            segment: SegmentTimes::default(),
        }
    }
}

impl Times {
    /// Creates a [`Times`] from a [`SegmentTimes`] and a `continuous` timestamp.
    pub const fn new(segment: SegmentTimes, continuous: VlcTick) -> Self {
        Self {
            continuous,
            segment,
        }
    }

    /// Shifts `continuous` (when valid) and all valid fields in `segment` by `v`
    /// (`Times::offsetBy`).
    pub fn offset_by(&mut self, v: VlcTick) {
        if self.continuous != VLC_TICK_INVALID {
            self.continuous += v;
        }
        self.segment.offset_by(v);
    }
}

/// Sequence-number to [`Times`] synchronization pair (`adaptive::SynchronizationReference`).
pub type SynchronizationReference = (u64, Times);

/// Bounded recent history of synchronization references indexed by sequence number
/// (`adaptive::SynchronizationReferences`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SynchronizationReferences {
    refs: VecDeque<SynchronizationReference>,
}

impl SynchronizationReferences {
    /// Creates an empty [`SynchronizationReferences`] container.
    pub const fn new() -> Self {
        Self {
            refs: VecDeque::new(),
        }
    }

    /// Returns the number of stored synchronization references.
    pub fn len(&self) -> usize {
        self.refs.len()
    }

    /// Returns `true` if no synchronization references are stored.
    pub fn is_empty(&self) -> bool {
        self.refs.is_empty()
    }

    /// Records or updates a synchronization reference for sequence number `seq`
    /// (`SynchronizationReferences::addReference`).
    ///
    /// If `seq` is already present, its stored [`Times`] is only updated when
    /// `t.continuous - existing.continuous > QUARTER_ROLL` to prevent false rollovers.
    /// Otherwise trims oldest entries while `len() > 10` and prepends `(seq, t)`.
    pub fn add_reference(&mut self, seq: u64, t: Times) {
        for r in &mut self.refs {
            if r.0 == seq {
                // Update reference when the timestamps are really old to prevent false roll.
                if t.continuous.saturating_sub(r.1.continuous) > QUARTER_ROLL {
                    r.1 = t;
                }
                return;
            }
        }
        while self.refs.len() > MAX_RETAINED_BEFORE_PUSH {
            self.refs.pop_back();
        }
        self.refs.push_front((seq, t));
    }

    /// Looks up the synchronization reference for `seq`
    /// (`SynchronizationReferences::getReference`).
    pub fn get_reference(&self, seq: u64, _tick: VlcTick) -> Option<SynchronizationReference> {
        self.refs.iter().copied().find(|r| r.0 == seq)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timescale_conversions_and_validity() {
        let invalid = Timescale::default();
        assert!(!invalid.is_valid());
        assert_eq!(u64::from(invalid), 0);
        assert_eq!(invalid.to_time(12_345), 0);

        let ts = Timescale::new(90_000);
        assert!(ts.is_valid());
        assert_eq!(ts.scale(), 90_000);
        assert_eq!(u64::from(ts), 90_000);

        assert_eq!(ts.to_time(90_000), CLOCK_FREQ);
        assert_eq!(ts.to_time(45_000), CLOCK_FREQ / 2);
        assert_eq!(ts.to_time(90_001), CLOCK_FREQ + CLOCK_FREQ / 90_000);
        assert_eq!(ts.to_time(-45_000), -(CLOCK_FREQ / 2));

        assert_eq!(ts.to_scaled(CLOCK_FREQ), 90_000);
        assert_eq!(ts.to_scaled(CLOCK_FREQ / 2), 45_000);
        assert_eq!(ts.to_scaled(-(CLOCK_FREQ / 2)), -45_000);

        // Large values that would overflow naive 64-bit `t * CLOCK_FREQ`.
        let large_sec = 100_000_i64;
        assert_eq!(ts.to_time(90_000 * large_sec), large_sec * CLOCK_FREQ);
        assert_eq!(ts.to_scaled(large_sec * CLOCK_FREQ), 90_000 * large_sec);
    }

    #[test]
    fn segment_times_and_times_offset_by() {
        let mut empty_seg = SegmentTimes::default();
        empty_seg.offset_by(500);
        assert_eq!(empty_seg.demux, VLC_TICK_INVALID);
        assert_eq!(empty_seg.media, VLC_TICK_INVALID);
        assert_eq!(empty_seg.display, VLC_TICK_INVALID);

        let mut seg = SegmentTimes::from_demux_media(100, 200);
        assert_eq!(seg.display, VLC_TICK_INVALID);
        seg.offset_by(0);
        assert_eq!(seg, SegmentTimes::from_demux_media(100, 200));
        seg.offset_by(50);
        assert_eq!(seg.demux, 150);
        assert_eq!(seg.media, 250);
        assert_eq!(seg.display, VLC_TICK_INVALID);

        let mut times = Times::new(SegmentTimes::new(10, 20, 30), 40);
        times.offset_by(5);
        assert_eq!(times.continuous, 45);
        assert_eq!(times.segment, SegmentTimes::new(15, 25, 35));

        let mut empty_times = Times::default();
        empty_times.offset_by(100);
        assert_eq!(empty_times, Times::default());
    }

    #[test]
    fn synchronization_references_add_get_and_quarter_roll() {
        let mut refs = SynchronizationReferences::new();
        assert!(refs.is_empty());
        assert_eq!(refs.get_reference(1, 0), None);

        let t1 = Times::new(SegmentTimes::from_demux_media(100, 200), 1_000);
        refs.add_reference(1, t1);
        assert_eq!(refs.len(), 1);
        assert_eq!(refs.get_reference(1, 0), Some((1, t1)));

        // Within QUARTER_ROLL: must not overwrite existing reference.
        let t2 = Times::new(
            SegmentTimes::from_demux_media(300, 400),
            1_000 + QUARTER_ROLL,
        );
        refs.add_reference(1, t2);
        assert_eq!(refs.get_reference(1, 0), Some((1, t1)));

        // Beyond QUARTER_ROLL: updates existing reference in place.
        let t3 = Times::new(
            SegmentTimes::from_demux_media(500, 600),
            1_000 + QUARTER_ROLL + 1,
        );
        refs.add_reference(1, t3);
        assert_eq!(refs.len(), 1);
        assert_eq!(refs.get_reference(1, 0), Some((1, t3)));
    }

    #[test]
    fn synchronization_references_eviction_limit() {
        let mut refs = SynchronizationReferences::new();
        for seq in 0_u64..15 {
            let t = Times::new(
                SegmentTimes::from_demux_media(seq as VlcTick * 10, seq as VlcTick * 20),
                seq as VlcTick * 100 + 1,
            );
            refs.add_reference(seq, t);
        }

        // Upstream pops back while size > 10 before push_front, capping at 11 items.
        assert_eq!(refs.len(), 11);
        for old_seq in 0_u64..4 {
            assert_eq!(refs.get_reference(old_seq, 0), None);
        }
        for kept_seq in 4_u64..15 {
            assert!(refs.get_reference(kept_seq, 0).is_some());
        }
    }
}
