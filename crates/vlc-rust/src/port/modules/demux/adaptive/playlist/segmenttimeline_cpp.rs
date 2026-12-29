//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/SegmentTimeline.cpp`
//! (and accompanying declarations from `SegmentTimeline.h` / `Time.hpp`).
//!
//! Copyright (C) 1998-2007 VLC authors and VideoLAN
//! Upstream authors: Hugo Beauzée-Luyssen <hugo@beauzee.fr>
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::VecDeque;
use std::fmt;

use crate::prelude::*;

/// Scaled playlist timestamp/duration (`adaptive::stime_t`).
pub type Stime = i64;

/// Rational timescale converting between `VlcTick` and scaled `Stime`
/// (`adaptive::Timescale` from `modules/demux/adaptive/Time.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Timescale {
    pub scale: u64,
}

impl Timescale {
    /// Creates a new timescale with `scale` ticks per second.
    pub const fn new(scale: u64) -> Self {
        Self { scale }
    }

    /// Returns `true` when the timescale is non-zero.
    pub const fn is_valid(self) -> bool {
        self.scale != 0
    }

    /// Converts scaled time `t` into a microsecond-precision `VlcTick`.
    pub const fn to_time(self, t: Stime) -> VlcTick {
        if self.scale == 0 {
            return 0;
        }
        let scale = self.scale as i128;
        let t128 = t as i128;
        let v = t128 / scale;
        let r = t128 % scale;
        (v * (CLOCK_FREQ as i128) + (r * (CLOCK_FREQ as i128)) / scale) as VlcTick
    }

    /// Converts a `VlcTick` into scaled `Stime` using this timescale.
    pub const fn to_scaled(self, t: VlcTick) -> Stime {
        let freq = CLOCK_FREQ as i128;
        let t128 = t as i128;
        let scale = self.scale as i128;
        let v = t128 / freq;
        let r = t128 % freq;
        (v * scale + (r * scale) / freq) as Stime
    }
}

/// A single `<S>` entry inside `<SegmentTimeline>` (`SegmentTimeline::Element`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TimelineElement {
    /// Scaled start timestamp (`@t`).
    pub t: Stime,
    /// Scaled duration of each segment in the run (`@d`).
    pub d: Stime,
    /// Repeat count (`@r`, number of additional segments after the first).
    pub r: u64,
    /// Sequence number of the first segment represented by this element.
    pub number: u64,
}

impl TimelineElement {
    /// Creates a new `TimelineElement`.
    pub const fn new(number: u64, d: Stime, r: u64, t: Stime) -> Self {
        Self { t, d, r, number }
    }

    /// Returns `true` if `time` falls within `[t, t + (r + 1) * d)`.
    pub const fn contains(&self, time: Stime) -> bool {
        if time < self.t {
            return false;
        }
        let end = (self.t as i128) + ((self.r as i128) + 1) * (self.d as i128);
        (time as i128) < end
    }

    /// Formats the debug representation matching `SegmentTimeline::Element::debug`.
    pub fn debug_line(&self, indent: usize) -> String {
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

impl fmt::Display for TimelineElement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.debug_line(0))
    }
}

/// DASH/adaptive `<SegmentTimeline>` container (`adaptive::playlist::SegmentTimeline`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SegmentTimeline {
    elements: VecDeque<TimelineElement>,
    total_length: Stime,
    timescale: Option<Timescale>,
}

impl SegmentTimeline {
    /// Creates an empty `SegmentTimeline`.
    pub fn new() -> Self {
        Self {
            elements: VecDeque::new(),
            total_length: 0,
            timescale: None,
        }
    }

    /// Creates an empty `SegmentTimeline` with an inherited/explicit `Timescale`.
    pub fn with_timescale(timescale: Timescale) -> Self {
        Self {
            elements: VecDeque::new(),
            total_length: 0,
            timescale: Some(timescale),
        }
    }

    /// Sets or clears the node's `Timescale` attribute.
    pub fn set_timescale(&mut self, timescale: Option<Timescale>) {
        self.timescale = timescale;
    }

    /// Returns the effective `Timescale`, falling back to `Timescale(1)` if unset or invalid
    /// (matching `AttrsNode::inheritTimescale()`).
    pub fn inherit_timescale(&self) -> Timescale {
        match self.timescale {
            Some(ts) if ts.is_valid() => ts,
            _ => Timescale::new(1),
        }
    }

    /// Returns a read-only view of the timeline elements.
    pub fn elements(&self) -> &VecDeque<TimelineElement> {
        &self.elements
    }

    /// Returns `true` when there are no timeline elements.
    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    /// Returns the number of `<S>` entries in the timeline.
    pub fn len(&self) -> usize {
        self.elements.len()
    }

    /// Appends a timeline element (`SegmentTimeline::addElement`).
    ///
    /// When `t == 0` and the timeline is non-empty, `t` is computed seamlessly
    /// from the end of the previous element (`el.t + el.d * (el.r + 1)`).
    pub fn add_element(&mut self, number: u64, d: Stime, r: u64, t: Stime) {
        let computed_t = if !self.elements.is_empty() && t == 0 {
            let el = self.elements.back().expect("non-empty elements");
            el.t.wrapping_add(el.d.wrapping_mul(el.r.wrapping_add(1) as Stime))
        } else {
            t
        };

        let element = TimelineElement::new(number, d, r, computed_t);
        self.elements.push_back(element);
        self.total_length = self
            .total_length
            .wrapping_add(d.wrapping_mul(r.wrapping_add(1) as Stime));
    }

    /// Returns the minimum scaled media duration available ahead of segment `number`.
    pub fn get_min_ahead_scaled_time(&self, number: u64) -> Stime {
        if self.elements.is_empty()
            || self.min_element_number() > number
            || self.max_element_number() < number
        {
            return 0;
        }

        let mut total_scaled_time: Stime = 0;
        for el in self.elements.iter().rev() {
            let el_end = el.number.saturating_add(el.r);
            if number > el_end {
                break;
            } else if number < el.number {
                total_scaled_time = total_scaled_time
                    .wrapping_add(el.d.wrapping_mul(el.r.wrapping_add(1) as Stime));
            } else {
                total_scaled_time = total_scaled_time
                    .wrapping_add(el.d.wrapping_mul((el_end - number) as Stime));
            }
        }

        total_scaled_time
    }

    /// Resolves the segment sequence number covering `scaled` playback time.
    pub fn get_element_number_by_scaled_playback_time(&self, scaled: Stime) -> u64 {
        if self.elements.is_empty() {
            return 0;
        }

        let mut prev_el: Option<&TimelineElement> = None;
        for el in &self.elements {
            if scaled >= el.t {
                let end_t = (el.t as i128) + (el.d as i128) * ((el.r as i128) + 1);
                if el.d > 0 && (scaled as i128) < end_t {
                    return el.number + ((scaled - el.t) / el.d) as u64;
                }
            } else {
                // Discontinuity or before first element.
                if let Some(prev) = prev_el {
                    return prev.number.saturating_add(prev.r);
                } else {
                    return el.number;
                }
            }
            prev_el = Some(el);
        }

        // Time is past the end of the timeline.
        let prev = prev_el.expect("non-empty elements");
        prev.number.saturating_add(prev.r)
    }

    /// Looks up `(scaled_start_time, scaled_duration)` for segment `number`.
    pub fn get_scaled_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(Stime, Stime)> {
        for el in &self.elements {
            if number >= el.number && number - el.number <= el.r {
                let time = el
                    .t
                    .wrapping_add(el.d.wrapping_mul((number - el.number) as Stime));
                return Some((time, el.d));
            }
        }
        None
    }

    /// Returns the scaled playback start time for segment `number`, or `0` if not found.
    pub fn get_scaled_playback_time_by_element_number(&self, number: u64) -> Stime {
        self.get_scaled_playback_time_duration_by_segment_number(number)
            .map_or(0, |(time, _)| time)
    }

    /// Returns the cumulative scaled duration of all elements currently in the timeline.
    pub fn get_total_length(&self) -> Stime {
        self.total_length
    }

    /// Returns the highest segment sequence number in the timeline, or `0` if empty.
    pub fn max_element_number(&self) -> u64 {
        self.elements
            .back()
            .map_or(0, |e| e.number.saturating_add(e.r))
    }

    /// Returns the lowest segment sequence number in the timeline, or `0` if empty.
    pub fn min_element_number(&self) -> u64 {
        self.elements.front().map_or(0, |e| e.number)
    }

    /// Returns the zero-based element index containing segment `number`, or `u64::MAX` if absent.
    pub fn get_element_index_by_sequence(&self, number: u64) -> u64 {
        for (idx, el) in self.elements.iter().enumerate() {
            if number >= el.number && number - el.number <= el.r {
                return idx as u64;
            }
        }
        u64::MAX
    }

    /// Prunes all segments strictly before the segment covering `time`.
    pub fn prune_by_playback_time(&mut self, time: VlcTick) {
        let timescale = self.inherit_timescale();
        let num = self.get_element_number_by_scaled_playback_time(timescale.to_scaled(time));
        self.prune_by_sequence_number(num);
    }

    /// Prunes all segments with sequence numbers strictly less than `number`,
    /// returning the count of pruned segments.
    pub fn prune_by_sequence_number(&mut self, number: u64) -> usize {
        let mut pruned_now: usize = 0;
        while let Some(el) = self.elements.front() {
            if el.number >= number {
                break;
            }
            let el_end = el.number.saturating_add(el.r);
            if el_end >= number {
                let count = number - el.number;
                let el_mut = self.elements.front_mut().expect("front exists");
                el_mut.number += count;
                el_mut.t = el_mut.t.wrapping_add((count as Stime).wrapping_mul(el_mut.d));
                el_mut.r -= count;
                pruned_now += count as usize;
                self.total_length = self
                    .total_length
                    .wrapping_sub((count as Stime).wrapping_mul(el_mut.d));
                break;
            } else {
                let removed = self.elements.pop_front().expect("front exists");
                pruned_now += removed.r.saturating_add(1) as usize;
                self.total_length = self
                    .total_length
                    .wrapping_sub(removed.d.wrapping_mul(removed.r.wrapping_add(1) as Stime));
            }
        }
        pruned_now
    }

    /// Merges elements from `other` into `self`, draining `other` in place
    /// (`SegmentTimeline::updateWith`).
    pub fn update_with(&mut self, other: &mut SegmentTimeline) {
        if self.elements.is_empty() {
            while let Some(el) = other.elements.pop_front() {
                self.total_length = self
                    .total_length
                    .wrapping_add(el.d.wrapping_mul(el.r.wrapping_add(1) as Stime));
                self.elements.push_back(el);
            }
            other.total_length = 0;
            return;
        }

        while let Some(mut el) = other.elements.pop_front() {
            let last = self.elements.back_mut().expect("non-empty elements");
            if last.contains(el.t) {
                if last.d > 0 {
                    let count = ((el.t - last.t) / last.d) as u64;
                    self.total_length = self
                        .total_length
                        .wrapping_sub(last.d.wrapping_mul(last.r.wrapping_add(1) as Stime));
                    last.r = last.r.max(el.r.saturating_add(count));
                    self.total_length = self
                        .total_length
                        .wrapping_add(last.d.wrapping_mul(last.r.wrapping_add(1) as Stime));
                }
            } else if el.t < last.t {
                // Element precedes current timeline tail; drop it.
            } else {
                el.number = last.number.saturating_add(last.r).saturating_add(1);
                self.total_length = self
                    .total_length
                    .wrapping_add(el.d.wrapping_mul(el.r.wrapping_add(1) as Stime));
                self.elements.push_back(el);
            }
        }
        other.total_length = 0;
    }

    /// Produces debug lines matching `SegmentTimeline::debug`.
    pub fn debug_lines(&self, indent: usize) -> Vec<String> {
        let mut lines = Vec::with_capacity(self.elements.len() + 1);
        lines.push(format!("{}Timeline", " ".repeat(indent)));
        for el in &self.elements {
            lines.push(el.debug_line(indent + 1));
        }
        lines
    }

    /// Formats the full debug dump matching `SegmentTimeline::debug`.
    pub fn debug(&self, indent: usize) -> String {
        self.debug_lines(indent).join("\n")
    }
}

impl fmt::Display for SegmentTimeline {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.debug(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_simple_elements() {
        let mut tl = SegmentTimeline::new();
        assert_eq!(tl.get_total_length(), 0);
        assert_eq!(tl.get_element_index_by_sequence(123), u64::MAX);
        assert_eq!(tl.get_element_number_by_scaled_playback_time(123), 0);
        assert_eq!(tl.get_min_ahead_scaled_time(0), 0);
        assert_eq!(tl.min_element_number(), 0);
        assert_eq!(tl.max_element_number(), 0);

        const START: Stime = 1337;
        tl.add_element(11, 100, 0, START);
        tl.add_element(12, 50, 0, 0);
        tl.add_element(13, 25, 0, 0);

        assert_eq!(tl.min_element_number(), 11);
        assert_eq!(tl.max_element_number(), 13);
        assert_eq!(tl.get_total_length(), 175);
        assert_eq!(tl.get_element_index_by_sequence(0), u64::MAX);
        assert_eq!(tl.get_element_index_by_sequence(100), u64::MAX);
        assert_eq!(tl.get_element_index_by_sequence(11), 0);
        assert_eq!(tl.get_element_index_by_sequence(13), 2);

        assert_eq!(tl.get_min_ahead_scaled_time(11), 75);
        assert_eq!(tl.get_min_ahead_scaled_time(12), 25);
        assert_eq!(tl.get_min_ahead_scaled_time(14), 0);
        assert_eq!(tl.get_scaled_playback_time_by_element_number(11), START);
        assert_eq!(
            tl.get_scaled_playback_time_by_element_number(13),
            START + 150
        );
        assert_eq!(
            tl.get_scaled_playback_time_duration_by_segment_number(12),
            Some((START + 100, 50))
        );
        assert_eq!(tl.get_element_number_by_scaled_playback_time(START - 1), 11);
        assert_eq!(tl.get_element_number_by_scaled_playback_time(START + 9), 11);
        assert_eq!(
            tl.get_element_number_by_scaled_playback_time(START + 151),
            13
        );
    }

    #[test]
    fn repeats_and_discontinuity() {
        const START: Stime = 1337;
        let mut tl = SegmentTimeline::new();
        tl.add_element(11, 100, 0, START);
        tl.add_element(12, 50, 0, 0);
        tl.add_element(13, 25, 0, 0);
        tl.add_element(14, 100, 1, 0);
        assert_eq!(tl.min_element_number(), 11);
        assert_eq!(tl.max_element_number(), 15);
        assert_eq!(tl.get_total_length(), 175 + 100 * 2);
        assert_eq!(tl.get_element_index_by_sequence(14), 3);
        assert_eq!(tl.get_element_index_by_sequence(15), 3);

        tl.add_element(16, 20, 9, 0);
        assert_eq!(tl.max_element_number(), 25);
        assert_eq!(tl.get_total_length(), 175 + 100 * 2 + 20 * 10);
        assert_eq!(tl.get_min_ahead_scaled_time(14), 100 + 20 * 10);
        assert_eq!(tl.get_min_ahead_scaled_time(15), 20 * 10);
        assert_eq!(tl.get_min_ahead_scaled_time(20), 20 * 5);
        assert_eq!(
            tl.get_scaled_playback_time_by_element_number(15),
            START + 175 + 100
        );
        assert_eq!(
            tl.get_scaled_playback_time_by_element_number(21),
            START + 175 + 100 * 2 + 20 * 5
        );
        assert_eq!(
            tl.get_element_number_by_scaled_playback_time(START + 175 + 100 + 10),
            15
        );

        tl.add_element(40, 33, 1, START + 1000);
        assert_eq!(tl.max_element_number(), 41);
        assert_eq!(tl.get_total_length(), 175 + 100 * 2 + 20 * 10 + 66);
        assert_eq!(tl.get_element_index_by_sequence(39), u64::MAX);
        assert_eq!(tl.get_element_index_by_sequence(41), 5);
    }

    #[test]
    fn pruning_by_sequence_and_playback_time() {
        const START: Stime = 1337;
        let timescale = Timescale::new(100);
        let mut tl = SegmentTimeline::with_timescale(timescale);
        tl.add_element(11, 100, 0, START);
        tl.add_element(12, 50, 0, 0);
        tl.add_element(13, 25, 0, 0);
        tl.add_element(14, 100, 1, 0);
        tl.add_element(16, 20, 9, 0);
        tl.add_element(40, 33, 1, START + 1000);

        assert_eq!(tl.prune_by_sequence_number(24), 5 + 8);
        assert_eq!(tl.min_element_number(), 24);
        assert_eq!(tl.get_total_length(), 20 * 2 + 33 * 2);

        tl.prune_by_playback_time(timescale.to_time(START + 175 + 100 * 2 + 20 * 9 + 2));
        assert_eq!(tl.min_element_number(), 25);
        assert_eq!(tl.get_total_length(), 20 + 33 * 2);

        // Discontinuity gap should not prune element 40.
        tl.prune_by_playback_time(timescale.to_time(START + 175 + 100 * 2 + 20 * 11));
        assert_eq!(tl.min_element_number(), 25);

        tl.prune_by_playback_time(timescale.to_time(START + 1000 + 2));
        assert_eq!(tl.min_element_number(), 40);
        assert_eq!(tl.get_total_length(), 33 * 2);

        assert_eq!(tl.prune_by_sequence_number(50), 2);
        assert_eq!(tl.get_total_length(), 0);
    }

    #[test]
    fn merging_and_debug_formatting() {
        const START: Stime = 1337;
        let mut tl = SegmentTimeline::new();
        tl.add_element(1, 1000, 0, START);
        tl.add_element(2, 2000, 1, 0);

        let mut same = SegmentTimeline::with_timescale(Timescale::new(100));
        same.add_element(1, 1000, 0, START);
        same.add_element(2, 2000, 1, 0);
        tl.update_with(&mut same);
        assert_eq!(tl.min_element_number(), 1);
        assert_eq!(tl.max_element_number(), 3);
        assert_eq!(tl.get_total_length(), 1000 + 2000 * 2);

        let mut extended = SegmentTimeline::new();
        extended.add_element(1, 1000, 0, START);
        extended.add_element(2, 2000, 1, 0);
        extended.add_element(4, 2, 99, 0);
        tl.update_with(&mut extended);
        assert_eq!(tl.max_element_number(), 103);
        assert_eq!(tl.get_total_length(), 1000 + 2000 * 2 + 2 * 100);

        let mut overlap_same = SegmentTimeline::new();
        overlap_same.add_element(5, 2, 98, START + 1000 + 2000 * 2 + 2);
        tl.update_with(&mut overlap_same);
        assert_eq!(tl.max_element_number(), 103);

        let mut overlap_grow = SegmentTimeline::new();
        overlap_grow.add_element(5, 2, 98 + 10, START + 1000 + 2000 * 2 + 2);
        tl.update_with(&mut overlap_grow);
        assert_eq!(tl.max_element_number(), 113);
        assert_eq!(tl.get_total_length(), 1000 + 2000 * 2 + 2 * 110);

        let dump = tl.debug(0);
        assert!(dump.starts_with("Timeline\n  Element #1 d=1000 r=0 @t=1337"));
    }
}
