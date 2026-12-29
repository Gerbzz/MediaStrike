//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/SegmentTimeline.h`
//! (and its associated timeline methods in `SegmentTimeline.cpp`).
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/playlist/SegmentTimeline.h`
//! - Copyright (C) 1998-2007 VLC authors and VideoLAN
//! - Authors: Hugo Beauzée-Luyssen <hugo@beauzee.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::VecDeque;
use std::fmt;

use crate::prelude::*;

/// Scaled media time (`stime_t` in `modules/demux/adaptive/Time.hpp`).
pub type Stime = i64;

/// Rational timescale converter mirroring `adaptive::Timescale` (`Time.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Timescale {
    scale: u64,
}

impl Timescale {
    /// Creates a new `Timescale` with the given ticks-per-second scale.
    pub const fn new(scale: u64) -> Self {
        Self { scale }
    }

    /// Returns the raw scale value.
    pub const fn scale(self) -> u64 {
        self.scale
    }

    /// Returns `true` when the timescale is non-zero.
    pub const fn is_valid(self) -> bool {
        self.scale != 0
    }

    /// Converts a scaled timestamp (`Stime`) to a `VlcTick`.
    pub fn to_time(self, t: Stime) -> VlcTick {
        if self.scale == 0 {
            return 0;
        }
        let scale = self.scale as i128;
        let t128 = t as i128;
        let v = t128 / scale;
        let r = t128 % scale;
        let tick = v
            .saturating_mul(CLOCK_FREQ as i128)
            .saturating_add(r.saturating_mul(CLOCK_FREQ as i128) / scale);
        clamp_i128_to_i64(tick)
    }

    /// Converts a `VlcTick` to scaled time (`Stime`).
    pub fn to_scaled(self, t: VlcTick) -> Stime {
        let scale = self.scale as i128;
        let t128 = t as i128;
        let freq = CLOCK_FREQ as i128;
        let v = t128 / freq;
        let r = t128 % freq;
        let scaled = v
            .saturating_mul(scale)
            .saturating_add(r.saturating_mul(scale) / freq);
        clamp_i128_to_i64(scaled)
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

/// Attribute node classification corresponding to `adaptive::playlist::AbstractAttr::Type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AttrType {
    None,
    Playlist,
    SegmentInformation,
    SegmentList,
    SegmentBase,
    SegmentTemplate,
    Timescale,
    #[default]
    Timeline,
    Duration,
    StartNumber,
    AvailabilityTimeOffset,
    AvailabilityTimeComplete,
}

/// A single `<S>` element inside a DASH `SegmentTimeline` (`SegmentTimeline::Element`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Element {
    /// Scaled start timestamp (`t`).
    pub t: Stime,
    /// Scaled duration of each segment in the run (`d`).
    pub d: Stime,
    /// Repeat count (`r`, where `0` means 1 segment total, `r` means `r + 1` segments).
    pub r: u64,
    /// Starting segment sequence number for this element.
    pub number: u64,
}

impl Element {
    /// Constructs a timeline element (`Element(number, d, r, t)`).
    pub const fn new(number: u64, d: Stime, r: u64, t: Stime) -> Self {
        Self { t, d, r, number }
    }

    /// Returns the total scaled span `d * (r + 1)` covered by this element.
    pub fn span(&self) -> Stime {
        scaled_span(self.d, self.r)
    }

    /// Returns `true` if `time` falls inside `[t, t + d * (r + 1))`.
    pub fn contains(&self, time: Stime) -> bool {
        let start = self.t as i128;
        let end = start.saturating_add((self.d as i128).saturating_mul((self.r as i128) + 1));
        let target = time as i128;
        target >= start && target < end
    }

    /// Formats a debug line matching upstream `Element::debug(obj, indent)`.
    pub fn debug_line(&self, indent: usize) -> String {
        format!(
            "{}Element #{} d={} r={} @t={}",
            " ".repeat(indent.saturating_add(1)),
            self.number,
            self.d,
            self.r,
            self.t
        )
    }
}

impl fmt::Display for Element {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Element #{} d={} r={} @t={}",
            self.number, self.d, self.r, self.t
        )
    }
}

/// Pure-Rust representation of `adaptive::playlist::SegmentTimeline`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentTimeline {
    elements: VecDeque<Element>,
    total_length: Stime,
    timescale: Timescale,
    attr_type: AttrType,
}

impl Default for SegmentTimeline {
    fn default() -> Self {
        Self::new()
    }
}

impl SegmentTimeline {
    /// Creates an empty `SegmentTimeline` with an unset (`0`) inherited timescale.
    pub fn new() -> Self {
        Self {
            elements: VecDeque::new(),
            total_length: 0,
            timescale: Timescale::new(0),
            attr_type: AttrType::Timeline,
        }
    }

    /// Creates an empty `SegmentTimeline` bound to an explicit inherited `Timescale`.
    pub fn with_timescale(timescale: Timescale) -> Self {
        Self {
            elements: VecDeque::new(),
            total_length: 0,
            timescale,
            attr_type: AttrType::Timeline,
        }
    }

    /// Returns the attribute node type (`AttrType::Timeline`).
    pub const fn attr_type(&self) -> AttrType {
        self.attr_type
    }

    /// Returns the inherited `Timescale` used by `prune_by_playback_time`.
    pub const fn timescale(&self) -> Timescale {
        self.timescale
    }

    /// Updates the inherited `Timescale`.
    pub fn set_timescale(&mut self, timescale: Timescale) {
        self.timescale = timescale;
    }

    /// Returns a slice/iterator view over the timeline elements.
    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.elements.iter()
    }

    /// Returns the number of `<S>` entries currently in the timeline.
    pub fn len(&self) -> usize {
        self.elements.len()
    }

    /// Returns `true` if the timeline contains no elements.
    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    /// Appends a segment timeline element (`addElement(number, d, r, t)`).
    ///
    /// When `t == 0` and the timeline is non-empty, `t` is computed seamlessly
    /// from the end of the previous element (`el.t + el.d * (el.r + 1)`).
    pub fn add_element(&mut self, number: u64, d: Stime, r: u64, t: Stime) {
        let resolved_t = if !self.elements.is_empty() && t == 0 {
            let prev = self.elements.back().expect("checked non-empty");
            clamp_i128_to_i64((prev.t as i128).saturating_add(scaled_span_i128(prev.d, prev.r)))
        } else {
            t
        };
        let element = Element::new(number, d, r, resolved_t);
        self.elements.push_back(element);
        self.total_length =
            clamp_i128_to_i64((self.total_length as i128).saturating_add(scaled_span_i128(d, r)));
    }

    /// Resolves the segment sequence number covering `scaled` playback time.
    ///
    /// Mirrors `SegmentTimeline::getElementNumberByScaledPlaybackTime`:
    /// - Returns `0` when the timeline is empty.
    /// - Handles discontinuities by returning the preceding element's final segment
    ///   number, or the first element's starting number if `scaled` precedes all
    ///   elements.
    /// - Returns the last segment number if `scaled` is past the end of the timeline.
    pub fn get_element_number_by_scaled_playback_time(&self, scaled: Stime) -> u64 {
        if self.elements.is_empty() {
            return 0;
        }

        let mut prev_el: Option<&Element> = None;
        for el in &self.elements {
            if scaled >= el.t {
                if el.d > 0 {
                    let end = (el.t as i128).saturating_add(scaled_span_i128(el.d, el.r));
                    if (scaled as i128) < end {
                        let offset = ((scaled as i128) - (el.t as i128)) / (el.d as i128);
                        return el.number.saturating_add(offset as u64);
                    }
                }
            } else {
                // Discontinuity: either between previous and current element, or before first.
                return match prev_el {
                    Some(prev) => prev.number.saturating_add(prev.r),
                    None => el.number,
                };
            }
            prev_el = Some(el);
        }

        let last = prev_el.expect("checked non-empty");
        last.number.saturating_add(last.r)
    }

    /// Looks up `(scaled_start_time, duration)` for segment `number`.
    ///
    /// Mirrors `SegmentTimeline::getScaledPlaybackTimeDurationBySegmentNumber`.
    pub fn get_scaled_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(Stime, Stime)> {
        for el in &self.elements {
            if number >= el.number && number <= el.number.saturating_add(el.r) {
                let offset = (number - el.number) as i128;
                let time = clamp_i128_to_i64(
                    (el.t as i128).saturating_add((el.d as i128).saturating_mul(offset)),
                );
                return Some((time, el.d));
            }
        }
        None
    }

    /// Returns the scaled playback start time for segment `number`, or `0` if absent.
    ///
    /// Mirrors `SegmentTimeline::getScaledPlaybackTimeByElementNumber`.
    pub fn get_scaled_playback_time_by_element_number(&self, number: u64) -> Stime {
        self.get_scaled_playback_time_duration_by_segment_number(number)
            .map_or(0, |(time, _)| time)
    }

    /// Returns the minimum scaled media duration available ahead of segment `number`.
    ///
    /// Mirrors `SegmentTimeline::getMinAheadScaledTime`.
    pub fn get_min_ahead_scaled_time(&self, number: u64) -> Stime {
        if self.elements.is_empty()
            || self.min_element_number() > number
            || self.max_element_number() < number
        {
            return 0;
        }

        let mut total_scaled_time: i128 = 0;
        for el in self.elements.iter().rev() {
            let end_num = el.number.saturating_add(el.r);
            if number > end_num {
                break;
            } else if number < el.number {
                total_scaled_time = total_scaled_time.saturating_add(scaled_span_i128(el.d, el.r));
            } else {
                let ahead_count = (end_num - number) as i128;
                total_scaled_time =
                    total_scaled_time.saturating_add((el.d as i128).saturating_mul(ahead_count));
            }
        }
        clamp_i128_to_i64(total_scaled_time)
    }

    /// Returns the cumulative scaled duration of all elements in the timeline.
    pub const fn get_total_length(&self) -> Stime {
        self.total_length
    }

    /// Returns the highest segment sequence number present, or `0` if empty.
    pub fn max_element_number(&self) -> u64 {
        self.elements
            .back()
            .map_or(0, |e| e.number.saturating_add(e.r))
    }

    /// Returns the lowest segment sequence number present, or `0` if empty.
    pub fn min_element_number(&self) -> u64 {
        self.elements.front().map_or(0, |e| e.number)
    }

    /// Returns the 0-based `<S>` element index containing sequence `number`,
    /// or `u64::MAX` if no element contains `number`.
    pub fn get_element_index_by_sequence(&self, number: u64) -> u64 {
        for (idx, el) in self.elements.iter().enumerate() {
            if number >= el.number && number <= el.number.saturating_add(el.r) {
                return idx as u64;
            }
        }
        u64::MAX
    }

    /// Prunes elements strictly preceding the segment at `time` (converted via `self.timescale`).
    ///
    /// Returns the number of individual segment entries pruned.
    pub fn prune_by_playback_time(&mut self, time: VlcTick) -> usize {
        let scaled = self.timescale.to_scaled(time);
        let num = self.get_element_number_by_scaled_playback_time(scaled);
        self.prune_by_sequence_number(num)
    }

    /// Prunes elements strictly preceding `number` using an explicit `Timescale`.
    pub fn prune_by_playback_time_with_timescale(
        &mut self,
        time: VlcTick,
        timescale: Timescale,
    ) -> usize {
        let scaled = timescale.to_scaled(time);
        let num = self.get_element_number_by_scaled_playback_time(scaled);
        self.prune_by_sequence_number(num)
    }

    /// Prunes segments with sequence number `< number`, splitting partially
    /// overlapping repeated elements, and returns the count of pruned segments.
    pub fn prune_by_sequence_number(&mut self, number: u64) -> usize {
        let mut pruned_now: usize = 0;
        while let Some(front) = self.elements.front_mut() {
            if front.number >= number {
                break;
            } else if front.number.saturating_add(front.r) >= number {
                let count = number - front.number;
                let delta = (count as i128).saturating_mul(front.d as i128);
                front.number = front.number.saturating_add(count);
                front.t = clamp_i128_to_i64((front.t as i128).saturating_add(delta));
                front.r -= count;
                pruned_now = pruned_now.saturating_add(usize::try_from(count).unwrap_or(usize::MAX));
                self.total_length =
                    clamp_i128_to_i64((self.total_length as i128).saturating_sub(delta));
                break;
            } else {
                let count = front.r.saturating_add(1);
                let delta = scaled_span_i128(front.d, front.r);
                pruned_now = pruned_now.saturating_add(usize::try_from(count).unwrap_or(usize::MAX));
                self.total_length =
                    clamp_i128_to_i64((self.total_length as i128).saturating_sub(delta));
                self.elements.pop_front();
            }
        }
        pruned_now
    }

    /// Merges newly fetched timeline elements from `other` into `self`,
    /// draining `other`.
    ///
    /// Mirrors `SegmentTimeline::updateWith(SegmentTimeline &other)`.
    pub fn update_with(&mut self, other: &mut SegmentTimeline) {
        if self.elements.is_empty() {
            while let Some(el) = other.elements.pop_front() {
                self.total_length = clamp_i128_to_i64(
                    (self.total_length as i128).saturating_add(scaled_span_i128(el.d, el.r)),
                );
                self.elements.push_back(el);
            }
            other.total_length = 0;
            return;
        }

        while let Some(mut el) = other.elements.pop_front() {
            let last = self.elements.back_mut().expect("checked non-empty");
            if last.contains(el.t) {
                if last.d > 0 {
                    let count = ((el.t as i128) - (last.t as i128)) / (last.d as i128);
                    let count_u64 = u64::try_from(count.max(0)).unwrap_or(u64::MAX);
                    let old_span = scaled_span_i128(last.d, last.r);
                    last.r = last.r.max(el.r.saturating_add(count_u64));
                    let new_span = scaled_span_i128(last.d, last.r);
                    self.total_length = clamp_i128_to_i64(
                        (self.total_length as i128)
                            .saturating_sub(old_span)
                            .saturating_add(new_span),
                    );
                }
            } else if el.t < last.t {
                // Element precedes our current tail; discard.
            } else {
                let span = scaled_span_i128(el.d, el.r);
                self.total_length =
                    clamp_i128_to_i64((self.total_length as i128).saturating_add(span));
                el.number = last.number.saturating_add(last.r).saturating_add(1);
                self.elements.push_back(el);
            }
        }
        other.total_length = 0;
    }

    /// Formats debug lines matching `SegmentTimeline::debug(obj, indent)`.
    pub fn debug_lines(&self, indent: usize) -> Vec<String> {
        let mut lines = Vec::with_capacity(1 + self.elements.len());
        lines.push(format!("{}Timeline", " ".repeat(indent)));
        for el in &self.elements {
            lines.push(el.debug_line(indent.saturating_add(1)));
        }
        lines
    }
}

impl fmt::Display for SegmentTimeline {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, line) in self.debug_lines(0).iter().enumerate() {
            if i > 0 {
                writeln!(f)?;
            }
            write!(f, "{line}")?;
        }
        Ok(())
    }
}

fn scaled_span_i128(d: Stime, r: u64) -> i128 {
    (d as i128).saturating_mul((r as i128).saturating_add(1))
}

fn scaled_span(d: Stime, r: u64) -> Stime {
    clamp_i128_to_i64(scaled_span_i128(d, r))
}

fn clamp_i128_to_i64(v: i128) -> i64 {
    v.clamp(i64::MIN as i128, i64::MAX as i128) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_elements_and_query_by_time_and_number() {
        let mut tl = SegmentTimeline::new();
        // Segment #10: t=1000, d=500, r=2 -> covers #10 [1000,1500), #11 [1500,2000), #12 [2000,2500)
        tl.add_element(10, 500, 2, 1000);
        // Segment #13: t=0 (auto-chaining to 2500), d=1000, r=1 -> covers #13 [2500,3500), #14 [3500,4500)
        tl.add_element(13, 1000, 1, 0);

        assert_eq!(tl.get_total_length(), 3500);
        assert_eq!(tl.min_element_number(), 10);
        assert_eq!(tl.max_element_number(), 14);
        assert_eq!(tl.get_element_index_by_sequence(10), 0);
        assert_eq!(tl.get_element_index_by_sequence(14), 1);
        assert_eq!(tl.get_element_index_by_sequence(99), u64::MAX);

        assert_eq!(tl.get_element_number_by_scaled_playback_time(500), 10);
        assert_eq!(tl.get_element_number_by_scaled_playback_time(1750), 11);
        assert_eq!(tl.get_element_number_by_scaled_playback_time(3600), 14);
        assert_eq!(tl.get_element_number_by_scaled_playback_time(9999), 14);

        assert_eq!(
            tl.get_scaled_playback_time_duration_by_segment_number(11),
            Some((1500, 500))
        );
        assert_eq!(
            tl.get_scaled_playback_time_by_element_number(14),
            3500
        );
        assert_eq!(tl.get_min_ahead_scaled_time(11), 2500);
        assert_eq!(tl.get_min_ahead_scaled_time(14), 0);
    }

    #[test]
    fn prune_by_sequence_and_playback_time() {
        let mut tl = SegmentTimeline::with_timescale(Timescale::new(1000));
        tl.add_element(1, 1000, 3, 0); // #1..=#4 at t=0..4000
        tl.add_element(5, 1000, 1, 0); // #5..=#6 at t=4000..6000

        // Prune before #3 -> splits first element into #3..=#4
        let pruned = tl.prune_by_sequence_number(3);
        assert_eq!(pruned, 2);
        assert_eq!(tl.min_element_number(), 3);
        assert_eq!(tl.get_total_length(), 4000);
        assert_eq!(tl.get_scaled_playback_time_by_element_number(3), 2000);

        // Prune at 4.5s -> resolves to segment #5, pruning #3 and #4
        let pruned_time = tl.prune_by_playback_time(vlc_tick_from_ms(4500));
        assert_eq!(pruned_time, 2);
        assert_eq!(tl.min_element_number(), 5);
        assert_eq!(tl.get_total_length(), 2000);
    }

    #[test]
    fn update_with_extends_repeats_and_appends_new_elements() {
        let mut base = SegmentTimeline::new();
        base.add_element(1, 500, 2, 1000); // #1..=#3, t=1000..2500

        let mut incoming = SegmentTimeline::new();
        // Overlaps middle of repeat (t=1500, r=3 -> covers up to 1500 + 4*500 = 3500 -> r becomes 4)
        incoming.add_element(100, 500, 3, 1500);
        // Earlier stale element should be ignored
        incoming.add_element(104, 500, 0, 500);
        // Subsequent new element should be appended and renumbered to #6
        incoming.add_element(105, 750, 0, 3500);

        base.update_with(&mut incoming);

        assert!(incoming.is_empty());
        assert_eq!(incoming.get_total_length(), 0);
        assert_eq!(base.min_element_number(), 1);
        assert_eq!(base.max_element_number(), 6);
        assert_eq!(base.get_total_length(), 3250);
        assert_eq!(
            base.get_scaled_playback_time_duration_by_segment_number(6),
            Some((3500, 750))
        );
    }

    #[test]
    fn discontinuity_and_timescale_conversions() {
        let ts = Timescale::new(90_000);
        assert!(ts.is_valid());
        assert_eq!(ts.to_scaled(vlc_tick_from_sec(2)), 180_000);
        assert_eq!(ts.to_time(90_000), vlc_tick_from_sec(1));

        let mut tl = SegmentTimeline::with_timescale(ts);
        tl.add_element(1, 100, 1, 1000); // [1000, 1200) -> #1, #2
        tl.add_element(3, 100, 0, 2000); // discontinuity gap [1200, 2000), then [2000, 2100) -> #3

        // Inside discontinuity gap returns end of previous element (#2)
        assert_eq!(tl.get_element_number_by_scaled_playback_time(1500), 2);
        assert_eq!(tl.debug_lines(0).len(), 3);
    }
}
