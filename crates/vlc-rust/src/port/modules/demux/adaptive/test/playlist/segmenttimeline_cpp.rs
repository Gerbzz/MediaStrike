//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/test/playlist/SegmentTimeline.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/test/playlist/SegmentTimeline.cpp`
//! - Copyright (C) 2020 VideoLabs, VideoLAN and VLC Authors
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later
//!
//! Provides a self-contained pure-Rust implementation of the `adaptive::playlist::SegmentTimeline`
//! model and `Timescale` conversions exercised by `Timeline_test()`, along with `timeline_test()`
//! mirroring every assertion in the upstream VLC test suite.

use std::collections::VecDeque;
use std::fmt;

use crate::prelude::*;

/// Scaled timeline timestamp / duration (`adaptive::stime_t`).
pub type Stime = i64;

/// Rational timescale converting between scaled units and `VlcTick` (`adaptive::Timescale`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Timescale {
    scale: u64,
}

impl Timescale {
    pub const fn new(scale: u64) -> Self {
        Self { scale }
    }

    pub const fn scale(self) -> u64 {
        self.scale
    }

    pub const fn is_valid(self) -> bool {
        self.scale != 0
    }

    /// Converts scaled time `t` to `VlcTick` (`Timescale::ToTime`).
    pub const fn to_time(self, t: Stime) -> VlcTick {
        if self.scale == 0 {
            return 0;
        }
        let scale = self.scale as i128;
        let t128 = t as i128;
        let freq = CLOCK_FREQ as i128;
        let v = t128 / scale;
        let r = t128 % scale;
        (v * freq + (r * freq) / scale) as VlcTick
    }

    /// Converts `VlcTick` `t` to scaled time (`Timescale::ToScaled`).
    pub const fn to_scaled(self, t: VlcTick) -> Stime {
        if self.scale == 0 {
            return 0;
        }
        let scale = self.scale as i128;
        let t128 = t as i128;
        let freq = CLOCK_FREQ as i128;
        let v = t128 / freq;
        let r = t128 % freq;
        (v * scale + (r * scale) / freq) as Stime
    }
}

/// Single `<S>` entry in a DASH `SegmentTimeline` (`SegmentTimeline::Element`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TimelineElement {
    pub number: u64,
    pub d: Stime,
    pub r: u64,
    pub t: Stime,
}

impl TimelineElement {
    pub const fn new(number: u64, d: Stime, r: u64, t: Stime) -> Self {
        Self { number, d, r, t }
    }

    /// Returns `true` if scaled timestamp `time` falls within `[t, t + (r + 1) * d)`.
    pub const fn contains(&self, time: Stime) -> bool {
        let end = self.t as i128 + (self.r as i128 + 1) * (self.d as i128);
        (time as i128) >= (self.t as i128) && (time as i128) < end
    }

    const fn total_duration(&self) -> Stime {
        self.d * (self.r as i64 + 1)
    }
}

impl fmt::Display for TimelineElement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Element #{} d={} r={} @t={}",
            self.number, self.d, self.r, self.t
        )
    }
}

/// Adaptive playlist `SegmentTimeline` (`adaptive::playlist::SegmentTimeline`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SegmentTimeline {
    elements: VecDeque<TimelineElement>,
    total_length: Stime,
    timescale: Timescale,
}

impl SegmentTimeline {
    pub const fn new() -> Self {
        Self {
            elements: VecDeque::new(),
            total_length: 0,
            timescale: Timescale::new(0),
        }
    }

    pub fn set_timescale(&mut self, timescale: Timescale) {
        self.timescale = timescale;
    }

    pub const fn timescale(&self) -> Timescale {
        self.timescale
    }

    pub fn add_element(&mut self, number: u64, d: Stime, r: u64, t: Stime) {
        let mut effective_t = t;
        if !self.elements.is_empty() && t == 0 {
            if let Some(prev) = self.elements.back() {
                effective_t = prev.t + prev.total_duration();
            }
        }
        let element = TimelineElement::new(number, d, r, effective_t);
        self.total_length += element.total_duration();
        self.elements.push_back(element);
    }

    pub fn get_min_ahead_scaled_time(&self, number: u64) -> Stime {
        if self.elements.is_empty()
            || self.min_element_number() > number
            || self.max_element_number() < number
        {
            return 0;
        }

        let mut total_scaled_time: Stime = 0;
        for el in self.elements.iter().rev() {
            if number > el.number + el.r {
                break;
            } else if number < el.number {
                total_scaled_time += el.total_duration();
            } else {
                total_scaled_time += el.d * (el.number + el.r - number) as i64;
            }
        }
        total_scaled_time
    }

    pub fn get_element_number_by_scaled_playback_time(&self, scaled: Stime) -> u64 {
        if self.elements.is_empty() {
            return 0;
        }

        let mut prev_el: Option<&TimelineElement> = None;
        for el in &self.elements {
            if scaled >= el.t {
                let end = el.t as i128 + (el.d as i128) * (el.r as i128 + 1);
                if (scaled as i128) < end && el.d > 0 {
                    return el.number + ((scaled - el.t) / el.d) as u64;
                }
            } else if let Some(prev) = prev_el {
                return prev.number + prev.r;
            } else {
                return el.number;
            }
            prev_el = Some(el);
        }

        prev_el.map_or(0, |prev| prev.number + prev.r)
    }

    pub fn get_scaled_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(Stime, Stime)> {
        for el in &self.elements {
            if number >= el.number && number <= el.number + el.r {
                let time = el.t + el.d * (number - el.number) as i64;
                return Some((time, el.d));
            }
        }
        None
    }

    pub fn get_scaled_playback_time_by_element_number(&self, number: u64) -> Stime {
        self.get_scaled_playback_time_duration_by_segment_number(number)
            .map_or(0, |(time, _)| time)
    }

    pub const fn get_total_length(&self) -> Stime {
        self.total_length
    }

    pub fn max_element_number(&self) -> u64 {
        self.elements.back().map_or(0, |e| e.number + e.r)
    }

    pub fn min_element_number(&self) -> u64 {
        self.elements.front().map_or(0, |e| e.number)
    }

    pub fn get_element_index_by_sequence(&self, number: u64) -> u64 {
        for (idx, el) in self.elements.iter().enumerate() {
            if number >= el.number && number <= el.number + el.r {
                return idx as u64;
            }
        }
        u64::MAX
    }

    pub fn prune_by_playback_time(&mut self, time: VlcTick) {
        let num = self.get_element_number_by_scaled_playback_time(self.timescale.to_scaled(time));
        let _ = self.prune_by_sequence_number(num);
    }

    pub fn prune_by_sequence_number(&mut self, number: u64) -> usize {
        let mut pruned_now: usize = 0;
        while let Some(el) = self.elements.front_mut() {
            if el.number >= number {
                break;
            } else if el.number + el.r >= number {
                let count = number - el.number;
                el.number += count;
                el.t += (count as i64) * el.d;
                el.r -= count;
                pruned_now += count as usize;
                self.total_length -= (count as i64) * el.d;
                break;
            } else {
                pruned_now += (el.r + 1) as usize;
                self.total_length -= el.total_duration();
                self.elements.pop_front();
            }
        }
        pruned_now
    }

    pub fn update_with(&mut self, other: &mut SegmentTimeline) {
        if self.elements.is_empty() {
            while let Some(el) = other.elements.pop_front() {
                let span = el.total_duration();
                self.total_length += span;
                other.total_length -= span;
                self.elements.push_back(el);
            }
            return;
        }

        while let Some(mut el) = other.elements.pop_front() {
            let span = el.total_duration();
            other.total_length -= span;

            let last = self
                .elements
                .back_mut()
                .expect("timeline elements verified non-empty");

            if last.contains(el.t) {
                if last.d > 0 {
                    let count = ((el.t - last.t) / last.d) as u64;
                    self.total_length -= last.total_duration();
                    last.r = last.r.max(el.r + count);
                    self.total_length += last.total_duration();
                }
            } else if el.t < last.t {
                // Element precedes current tail; drop.
            } else {
                self.total_length += span;
                el.number = last.number + last.r + 1;
                self.elements.push_back(el);
            }
        }
    }
}

fn expect_cond(cond: bool, msg: &'static str) -> VlcResult<()> {
    if cond {
        Ok(())
    } else {
        Err(VlcError::Generic(msg.to_string()))
    }
}

/// Faithful pure-Rust port of `Timeline_test()` from `SegmentTimeline.cpp`.
pub fn run_timeline_test() -> VlcResult<()> {
    let mut timeline = SegmentTimeline::new();

    // Check failures on empty timeline
    expect_cond(timeline.get_total_length() == 0, "empty total_length == 0")?;
    expect_cond(
        timeline.get_element_index_by_sequence(123) == u64::MAX,
        "empty get_element_index_by_sequence(123) == u64::MAX",
    )?;
    expect_cond(
        timeline.get_element_number_by_scaled_playback_time(123) == 0,
        "empty get_element_number_by_scaled_playback_time(123) == 0",
    )?;
    expect_cond(
        timeline.get_min_ahead_scaled_time(0) == 0,
        "empty get_min_ahead_scaled_time(0) == 0",
    )?;
    expect_cond(
        timeline.min_element_number() == 0,
        "empty min_element_number() == 0",
    )?;
    expect_cond(
        timeline.max_element_number() == 0,
        "empty max_element_number() == 0",
    )?;

    // Simple elements list
    const START: Stime = 1337;
    timeline.add_element(11, 100, 0, START);
    timeline.add_element(12, 50, 0, 0);
    timeline.add_element(13, 25, 0, 0);

    expect_cond(timeline.min_element_number() == 11, "min == 11")?;
    expect_cond(timeline.max_element_number() == 13, "max == 13")?;
    expect_cond(timeline.get_total_length() == 175, "total_length == 175")?;
    expect_cond(
        timeline.get_element_index_by_sequence(0) == u64::MAX,
        "seq 0 not found",
    )?;
    expect_cond(
        timeline.get_element_index_by_sequence(100) == u64::MAX,
        "seq 100 not found",
    )?;
    expect_cond(
        timeline.get_element_index_by_sequence(11) == 0,
        "seq 11 index == 0",
    )?;
    expect_cond(
        timeline.get_element_index_by_sequence(13) == 2,
        "seq 13 index == 2",
    )?;

    expect_cond(
        timeline.get_min_ahead_scaled_time(11) == 75,
        "ahead(11) == 75",
    )?;
    expect_cond(
        timeline.get_min_ahead_scaled_time(12) == 25,
        "ahead(12) == 25",
    )?;
    expect_cond(
        timeline.get_min_ahead_scaled_time(14) == 0,
        "ahead(14) == 0",
    )?;
    expect_cond(
        timeline.get_element_index_by_sequence(13) == 2,
        "seq 13 index == 2 (repeat check)",
    )?;
    expect_cond(
        timeline.get_scaled_playback_time_by_element_number(11) == START,
        "scaled time(11) == START",
    )?;
    expect_cond(
        timeline.get_scaled_playback_time_by_element_number(13) == START + 150,
        "scaled time(13) == START + 150",
    )?;
    let (time, duration) = timeline
        .get_scaled_playback_time_duration_by_segment_number(12)
        .ok_or_else(|| VlcError::Generic("segment 12 missing".to_string()))?;
    expect_cond(time == START + 100, "segment 12 time == START + 100")?;
    expect_cond(duration == 50, "segment 12 duration == 50")?;
    expect_cond(
        timeline.get_element_number_by_scaled_playback_time(START - 1) == 11,
        "time(START - 1) -> 11",
    )?;
    expect_cond(
        timeline.get_element_number_by_scaled_playback_time(START + 9) == 11,
        "time(START + 9) -> 11",
    )?;
    expect_cond(
        timeline.get_element_number_by_scaled_playback_time(START + 151) == 13,
        "time(START + 151) -> 13",
    )?;

    // Check repeats
    timeline.add_element(14, 100, 1, 0);
    expect_cond(timeline.min_element_number() == 11, "min == 11 after r=1")?;
    expect_cond(timeline.max_element_number() == 14 + 1, "max == 15")?;
    expect_cond(
        timeline.get_total_length() == 175 + 100 * 2,
        "total_length == 375",
    )?;
    expect_cond(
        timeline.get_element_index_by_sequence(14) == 3,
        "seq 14 index == 3",
    )?;
    expect_cond(
        timeline.get_element_index_by_sequence(15) == 3,
        "seq 15 index == 3",
    )?;
    timeline.add_element(16, 20, 9, 0);
    expect_cond(timeline.max_element_number() == 16 + 9, "max == 25")?;
    expect_cond(
        timeline.get_total_length() == 175 + 100 * 2 + 20 * 10,
        "total_length == 575",
    )?;

    expect_cond(
        timeline.get_min_ahead_scaled_time(14) == 100 + 20 * 10,
        "ahead(14) == 300",
    )?;
    expect_cond(
        timeline.get_min_ahead_scaled_time(15) == 20 * 10,
        "ahead(15) == 200",
    )?;
    expect_cond(
        timeline.get_min_ahead_scaled_time(20) == 20 * 5,
        "ahead(20) == 100",
    )?;

    expect_cond(
        timeline.get_scaled_playback_time_by_element_number(15) == START + 175 + 100,
        "scaled time(15)",
    )?;
    expect_cond(
        timeline.get_scaled_playback_time_by_element_number(21) == START + 175 + 100 * 2 + 20 * 5,
        "scaled time(21)",
    )?;

    expect_cond(
        timeline.get_element_number_by_scaled_playback_time(START + 175 + 100 + 10) == 15,
        "element by time -> 15",
    )?;

    // Check discontinuity
    timeline.add_element(40, 33, 1, START + 1000);
    expect_cond(timeline.max_element_number() == 41, "max == 41")?;
    expect_cond(
        timeline.get_total_length() == 175 + 100 * 2 + 20 * 10 + 66,
        "total_length == 641",
    )?;
    expect_cond(
        timeline.get_element_index_by_sequence(39) == u64::MAX,
        "seq 39 missing across discontinuity",
    )?;
    expect_cond(
        timeline.get_element_index_by_sequence(41) == 5,
        "seq 41 index == 5",
    )?;

    // Pruning
    expect_cond(
        timeline.prune_by_sequence_number(24) == 5 + 8,
        "prune_by_sequence_number(24) == 13",
    )?;
    expect_cond(
        timeline.min_element_number() == 24,
        "min == 24 after prune",
    )?;
    expect_cond(
        timeline.get_total_length() == 20 * 2 + 33 * 2,
        "total_length == 106 after prune",
    )?;

    let timescale = Timescale::new(100);
    timeline.set_timescale(timescale);
    timeline.prune_by_playback_time(timescale.to_time(START + 175 + 100 * 2 + 20 * 9 + 2));
    expect_cond(
        timeline.min_element_number() == 25,
        "min == 25 after playback time prune",
    )?;
    expect_cond(
        timeline.get_total_length() == 20 + 33 * 2,
        "total_length == 86",
    )?;
    timeline.prune_by_playback_time(timescale.to_time(START + 175 + 100 * 2 + 20 * 11));
    expect_cond(
        timeline.min_element_number() == 25,
        "min remains 25 before discontinuity",
    )?;
    timeline.prune_by_playback_time(timescale.to_time(START + 1000 + 2));
    expect_cond(
        timeline.min_element_number() == 40,
        "min == 40 after discontinuity prune",
    )?;
    expect_cond(
        timeline.get_total_length() == 33 * 2,
        "total_length == 66",
    )?;
    expect_cond(
        timeline.prune_by_sequence_number(50) == 2,
        "prune_by_sequence_number(50) == 2",
    )?;
    expect_cond(
        timeline.get_total_length() == 0,
        "total_length == 0 after full prune",
    )?;

    // Merging
    timeline.add_element(1, 1000, 0, START);
    timeline.add_element(2, 2000, 1, 0);
    expect_cond(timeline.min_element_number() == 1, "merge min == 1")?;
    expect_cond(timeline.max_element_number() == 2 + 1, "merge max == 3")?;
    expect_cond(
        timeline.get_total_length() == 1000 + 2000 * 2,
        "merge total == 5000",
    )?;

    let mut timeline2 = SegmentTimeline::new();
    timeline2.set_timescale(timescale);
    timeline2.add_element(1, 1000, 0, START);
    timeline2.add_element(2, 2000, 1, 0);
    expect_cond(timeline2.min_element_number() == 1, "timeline2 min == 1")?;
    expect_cond(timeline.max_element_number() == 2 + 1, "timeline max == 3")?;

    timeline.update_with(&mut timeline2);
    expect_cond(timeline.min_element_number() == 1, "noop update min == 1")?;
    expect_cond(
        timeline.max_element_number() == 2 + 1,
        "noop update max == 3",
    )?;
    expect_cond(
        timeline.get_total_length() == 1000 + 2000 * 2,
        "noop update total == 5000",
    )?;

    let mut timeline2 = SegmentTimeline::new();
    timeline2.add_element(1, 1000, 0, START);
    timeline2.add_element(2, 2000, 1, 0);
    timeline2.add_element(4, 2, 99, 0);
    expect_cond(timeline2.max_element_number() == 4 + 99, "t2 max == 103")?;
    expect_cond(
        timeline2.get_total_length() == 1000 + 2000 * 2 + 2 * 100,
        "t2 total == 5200",
    )?;

    timeline.update_with(&mut timeline2);
    expect_cond(
        timeline.max_element_number() == 4 + 99,
        "append update max == 103",
    )?;
    expect_cond(
        timeline.get_total_length() == 1000 + 2000 * 2 + 2 * 100,
        "append update total == 5200",
    )?;

    // Add 0 more times at 1 inside offset, should not change anything
    let mut timeline2 = SegmentTimeline::new();
    timeline2.add_element(4 + 1, 2, 99 - 1, START + 1000 + 2000 * 2 + 2);
    timeline.update_with(&mut timeline2);
    expect_cond(
        timeline.max_element_number() == 4 + 99,
        "0-extend update max == 103",
    )?;

    // Add 10 more times at 1 inside offset, should extend by 10 repeats
    let mut timeline2 = SegmentTimeline::new();
    timeline2.add_element(4 + 1, 2, 99 - 1 + 10, START + 1000 + 2000 * 2 + 2);
    timeline.update_with(&mut timeline2);
    expect_cond(
        timeline.max_element_number() == 4 + 99 + 10,
        "10-extend update max == 113",
    )?;

    Ok(())
}

/// C-compatible entry point returning `0` on pass and `1` on failure (`Timeline_test`).
pub fn timeline_test() -> i32 {
    if run_timeline_test().is_ok() { 0 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_timeline_test_passes() {
        assert_eq!(timeline_test(), 0);
        assert!(run_timeline_test().is_ok());
    }

    #[test]
    fn timescale_roundtrip_conversions() {
        let ts = Timescale::new(90_000);
        assert!(ts.is_valid());
        assert_eq!(ts.to_time(90_000), CLOCK_FREQ);
        assert_eq!(ts.to_scaled(CLOCK_FREQ), 90_000);

        let zero_ts = Timescale::new(0);
        assert!(!zero_ts.is_valid());
        assert_eq!(zero_ts.to_time(12345), 0);
        assert_eq!(zero_ts.to_scaled(CLOCK_FREQ), 0);
    }

    #[test]
    fn update_into_empty_timeline_preserves_total_length() {
        let mut dst = SegmentTimeline::new();
        let mut src = SegmentTimeline::new();
        src.add_element(10, 500, 2, 1000);

        dst.update_with(&mut src);
        assert_eq!(dst.min_element_number(), 10);
        assert_eq!(dst.max_element_number(), 12);
        assert_eq!(dst.get_total_length(), 1500);
        assert_eq!(src.get_total_length(), 0);
        assert_eq!(src.min_element_number(), 0);
    }

    #[test]
    fn discontinuity_lookup_and_pruning() {
        let mut tl = SegmentTimeline::new();
        tl.add_element(1, 100, 1, 1000); // 1..=2, [1000, 1200)
        tl.add_element(10, 50, 1, 5000); // 10..=11, [5000, 5100)

        assert_eq!(tl.get_element_number_by_scaled_playback_time(3000), 2);
        assert_eq!(tl.get_element_index_by_sequence(5), u64::MAX);
        assert_eq!(tl.get_element_index_by_sequence(11), 1);
        assert_eq!(tl.prune_by_sequence_number(10), 2);
        assert_eq!(tl.min_element_number(), 10);
        assert_eq!(tl.get_total_length(), 100);
    }
}
