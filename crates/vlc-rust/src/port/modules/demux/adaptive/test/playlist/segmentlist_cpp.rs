//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/test/playlist/SegmentList.cpp`.
//!
//! Copyright (C) 2020 VideoLabs, VideoLAN and VLC Authors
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
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::cmp::max;

use crate::prelude::*;

/// Scaled playlist time (`adaptive::stime_t`).
pub type Stime = i64;

/// Playlist timescale converter (`adaptive::Timescale`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Timescale {
    pub scale: u64,
}

impl Timescale {
    pub const fn new(scale: u64) -> Self {
        Self { scale }
    }

    pub const fn is_valid(self) -> bool {
        self.scale != 0
    }

    pub const fn to_time(self, t: Stime) -> VlcTick {
        if self.scale == 0 {
            return 0;
        }
        let s = self.scale as i128;
        let ti = t as i128;
        let cf = CLOCK_FREQ as i128;
        let v = ti / s;
        let r = ti % s;
        (v * cf + r * cf / s) as VlcTick
    }

    pub const fn to_scaled(self, t: VlcTick) -> Stime {
        let s = self.scale as i128;
        let ti = t as i128;
        let cf = CLOCK_FREQ as i128;
        let v = ti / cf;
        let r = ti % cf;
        (v * s + r * s / cf) as Stime
    }
}

/// Adaptive media segment (`adaptive::playlist::Segment`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Segment {
    pub start_time: Stime,
    pub duration: Stime,
    pub discontinuity: bool,
    sequence: u64,
}

impl Segment {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_sequence_number(&mut self, seq: u64) {
        self.sequence = seq;
    }

    pub fn get_sequence_number(&self) -> u64 {
        self.sequence
    }
}

/// Single entry inside a `SegmentTimeline` (`SegmentTimeline::Element`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TimelineElement {
    pub t: Stime,
    pub d: Stime,
    pub r: u64,
    pub number: u64,
}

impl TimelineElement {
    pub fn new(number: u64, d: Stime, r: u64, t: Stime) -> Self {
        Self { t, d, r, number }
    }

    pub fn contains(&self, time: Stime) -> bool {
        let span = (self.r as i128 + 1) * self.d as i128;
        (time as i128) >= (self.t as i128) && (time as i128) < (self.t as i128 + span)
    }
}

/// DASH/HLS explicit segment timeline (`adaptive::playlist::SegmentTimeline`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SegmentTimeline {
    elements: Vec<TimelineElement>,
    total_length: Stime,
}

impl SegmentTimeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_element(&mut self, number: u64, d: Stime, r: u64, mut t: Stime) {
        if t == 0 {
            if let Some(prev) = self.elements.last() {
                t = prev.t + prev.d * (prev.r as Stime + 1);
            }
        }
        self.elements.push(TimelineElement::new(number, d, r, t));
        self.total_length += d * (r as Stime + 1);
    }

    pub fn get_total_length(&self) -> Stime {
        self.total_length
    }

    pub fn min_element_number(&self) -> u64 {
        self.elements.first().map_or(0, |e| e.number)
    }

    pub fn max_element_number(&self) -> u64 {
        self.elements.last().map_or(0, |e| e.number + e.r)
    }

    pub fn get_element_index_by_sequence(&self, number: u64) -> u64 {
        for (idx, el) in self.elements.iter().enumerate() {
            if number >= el.number && number <= el.number + el.r {
                return idx as u64;
            }
        }
        u64::MAX
    }

    pub fn get_scaled_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(Stime, Stime)> {
        for el in &self.elements {
            if number >= el.number && number <= el.number + el.r {
                let time = el.t + el.d * (number - el.number) as Stime;
                return Some((time, el.d));
            }
        }
        None
    }

    pub fn get_element_number_by_scaled_playback_time(&self, scaled: Stime) -> u64 {
        if self.elements.is_empty() {
            return 0;
        }
        let mut prev_el: Option<&TimelineElement> = None;
        for el in &self.elements {
            if scaled >= el.t {
                if el.d > 0 && scaled < el.t + el.d * (el.r as Stime + 1) {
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
                total_scaled_time += el.d * (el.r as Stime + 1);
            } else {
                total_scaled_time += el.d * (el.number + el.r - number) as Stime;
            }
        }
        total_scaled_time
    }

    pub fn prune_by_sequence_number(&mut self, number: u64) -> usize {
        let mut pruned_now = 0usize;
        while !self.elements.is_empty() {
            let action = {
                let el = &mut self.elements[0];
                if el.number >= number {
                    0u8
                } else if el.number + el.r >= number {
                    let count = number - el.number;
                    el.number += count;
                    el.t += (count as Stime) * el.d;
                    el.r -= count;
                    pruned_now += count as usize;
                    self.total_length -= (count as Stime) * el.d;
                    1u8
                } else {
                    2u8
                }
            };
            match action {
                0 | 1 => break,
                _ => {
                    let el = self.elements.remove(0);
                    pruned_now += (el.r + 1) as usize;
                    self.total_length -= el.d * (el.r as Stime + 1);
                }
            }
        }
        pruned_now
    }

    pub fn update_with(&mut self, other: &mut SegmentTimeline) {
        if self.elements.is_empty() {
            self.elements.append(&mut other.elements);
            self.total_length = self
                .elements
                .iter()
                .map(|el| el.d * (el.r as Stime + 1))
                .sum();
            other.total_length = 0;
            return;
        }

        for mut el in other.elements.drain(..) {
            let last = self.elements.last_mut().expect("non-empty elements");
            if last.contains(el.t) {
                if last.d > 0 {
                    let count = ((el.t - last.t) / last.d) as u64;
                    self.total_length -= last.d * (last.r as Stime + 1);
                    last.r = max(last.r, el.r + count);
                    self.total_length += last.d * (last.r as Stime + 1);
                }
            } else if el.t >= last.t {
                el.number = last.number + last.r + 1;
                self.total_length += el.d * (el.r as Stime + 1);
                self.elements.push(el);
            }
        }
        other.total_length = 0;
    }
}

/// Finds the active segment for a scaled timestamp (`AbstractSegmentBaseType::findSegmentByScaledTime`).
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

/// Finds the sequence number for a scaled timestamp (`AbstractSegmentBaseType::findSegmentNumberByScaledTime`).
pub fn find_segment_number_by_scaled_time(segments: &[Segment], time: Stime) -> Option<u64> {
    find_segment_by_scaled_time(segments, time).map(Segment::get_sequence_number)
}

/// Segment list container (`adaptive::playlist::SegmentList`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SegmentList {
    segments: Vec<Segment>,
    total_length: Stime,
    relative_mediatimes: bool,
    timescale: Option<Timescale>,
    duration: Option<Stime>,
    start_number: Option<u64>,
    timeline: Option<SegmentTimeline>,
}

impl SegmentList {
    pub fn new(relative_mediatimes: bool) -> Self {
        Self {
            relative_mediatimes,
            ..Self::default()
        }
    }

    pub fn set_timescale(&mut self, timescale: Timescale) {
        self.timescale = Some(timescale);
    }

    pub fn set_duration(&mut self, duration: Stime) {
        self.duration = Some(duration);
    }

    pub fn set_start_number(&mut self, start_number: u64) {
        self.start_number = Some(start_number);
    }

    pub fn set_timeline(&mut self, timeline: SegmentTimeline) {
        self.timeline = Some(timeline);
    }

    pub fn timeline(&self) -> Option<&SegmentTimeline> {
        self.timeline.as_ref()
    }

    pub fn timeline_mut(&mut self) -> Option<&mut SegmentTimeline> {
        self.timeline.as_mut()
    }

    pub fn inherit_timescale(&self) -> Timescale {
        self.timescale
            .filter(|t| t.is_valid())
            .unwrap_or_else(|| Timescale::new(1))
    }

    pub fn inherit_duration(&self) -> Stime {
        self.duration.filter(|&d| d > 0).unwrap_or(0)
    }

    pub fn inherit_start_number(&self) -> u64 {
        self.start_number.unwrap_or(u64::MAX)
    }

    pub fn has_relative_media_times(&self) -> bool {
        self.relative_mediatimes
    }

    pub fn get_segments(&self) -> &[Segment] {
        &self.segments
    }

    pub fn add_segment(&mut self, seg: Segment) {
        self.total_length += seg.duration;
        self.segments.push(seg);
    }

    pub fn get_total_length(&self) -> Stime {
        if let Some(tl) = &self.timeline {
            return tl.get_total_length();
        }
        self.total_length
    }

    pub fn get_start_segment_number(&self) -> u64 {
        if let Some(tl) = &self.timeline {
            return tl.min_element_number();
        }
        self.segments
            .first()
            .map_or_else(|| self.inherit_start_number(), Segment::get_sequence_number)
    }

    pub fn get_media_segment(&self, number: u64) -> Option<&Segment> {
        if let Some(tl) = &self.timeline {
            let list_index = tl.get_element_index_by_sequence(number);
            if list_index >= self.segments.len() as u64 {
                return None;
            }
            return self.segments.get(list_index as usize);
        }

        for seg in &self.segments {
            if seg.get_sequence_number() == number {
                return Some(seg);
            } else if seg.get_sequence_number() > number {
                break;
            }
        }
        None
    }

    pub fn get_next_media_segment(&self, pos: u64) -> Option<(&Segment, u64, bool)> {
        if let Some(tl) = &self.timeline {
            let list_index = tl.get_element_index_by_sequence(pos);
            if list_index >= self.segments.len() as u64 {
                return None;
            }
            return self
                .segments
                .get(list_index as usize)
                .map(|seg| (seg, pos, false));
        }

        for seg in &self.segments {
            if seg.get_sequence_number() >= pos {
                let new_pos = seg.get_sequence_number();
                let gap = new_pos != pos;
                return Some((seg, new_pos, gap));
            }
        }
        None
    }

    pub fn get_min_ahead_time(&self, cur_num: u64) -> VlcTick {
        if let Some(tl) = &self.timeline {
            let timescale = self.inherit_timescale();
            return timescale.to_time(tl.get_min_ahead_scaled_time(cur_num));
        }

        let timescale = self.inherit_timescale();
        let mut min_time: VlcTick = 0;
        for seg in &self.segments {
            if seg.get_sequence_number() > cur_num {
                min_time += timescale.to_time(seg.duration);
            }
        }
        min_time
    }

    pub fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        if let Some(tl) = &self.timeline {
            let timescale = self.inherit_timescale();
            let st = timescale.to_scaled(time);
            return Some(tl.get_element_number_by_scaled_playback_time(st));
        }

        let timescale = self.inherit_timescale();
        if !timescale.is_valid() {
            return None;
        }
        let st = timescale.to_scaled(time);
        find_segment_number_by_scaled_time(&self.segments, st)
    }

    pub fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)> {
        if number == u64::MAX {
            return None;
        }

        let timescale = self.inherit_timescale();
        let (stime, sduration) = if let Some(tl) = &self.timeline {
            tl.get_scaled_playback_time_duration_by_segment_number(number)?
        } else {
            let first = self.segments.first()?;
            if first.get_sequence_number() > number {
                return None;
            }
            let mut found = false;
            let mut stime = first.start_time;
            let mut sduration: Stime = 0;
            for seg in &self.segments {
                sduration = if seg.duration != 0 {
                    seg.duration
                } else {
                    self.inherit_duration()
                };
                if seg.get_sequence_number() == number {
                    found = true;
                    break;
                }
                stime += sduration;
            }
            if !found {
                return None;
            }
            (stime, sduration)
        };

        Some((timescale.to_time(stime), timescale.to_time(sduration)))
    }

    pub fn prune_by_playback_time(&mut self, time: VlcTick) {
        let timescale = self.inherit_timescale();
        if let Some(num) =
            find_segment_number_by_scaled_time(&self.segments, timescale.to_scaled(time))
        {
            self.prune_by_segment_number(num);
        }
    }

    pub fn prune_by_segment_number(&mut self, to_below_num: u64) {
        let cut = self
            .segments
            .iter()
            .position(|seg| seg.get_sequence_number() >= to_below_num)
            .unwrap_or(self.segments.len());
        if cut > 0 {
            for seg in self.segments.drain(..cut) {
                self.total_length -= seg.duration;
            }
        }
    }

    pub fn update_with(&mut self, updated: &mut SegmentList) {
        let duration = self.inherit_duration();

        if let (Some(local_tl), Some(other_tl)) =
            (self.timeline.as_mut(), updated.timeline.as_mut())
        {
            local_tl.update_with(other_tl);
        }

        if updated.segments.is_empty() {
            return;
        }

        let restamp = self.relative_mediatimes;
        if !restamp || self.segments.is_empty() {
            if !self.segments.is_empty() {
                self.prune_by_segment_number(u64::MAX);
            }
            debug_assert!(self.segments.is_empty());
            for seg in updated.segments.drain(..) {
                self.add_segment(seg);
            }
            updated.total_length = 0;
        } else {
            let mut prev_seq = self.segments.last().expect("non-empty segments").get_sequence_number();
            let mut prev_start = self.segments.last().expect("non-empty segments").start_time;
            let mut prev_dur = self.segments.last().expect("non-empty segments").duration;
            let oldest = updated.segments[0].get_sequence_number();

            updated.prune_by_segment_number(prev_seq + 1);
            if updated.segments.is_empty() {
                return;
            }

            for mut cur in updated.segments.drain(..) {
                cur.start_time = prev_start + prev_dur;
                if cur.get_sequence_number() != prev_seq + 1 {
                    debug_assert!(prev_seq < cur.get_sequence_number());
                    debug_assert!(duration != 0);
                    let gap = cur.get_sequence_number() - prev_seq - 1;
                    cur.start_time += duration * (gap as Stime);
                }
                prev_seq = cur.get_sequence_number();
                prev_start = cur.start_time;
                prev_dur = cur.duration;
                self.add_segment(cur);
            }
            updated.total_length = 0;

            self.prune_by_segment_number(oldest);
        }
    }
}

macro_rules! expect_cond {
    ($cond:expr) => {
        if !$cond {
            return Err(VlcError::Generic(format!(
                "SegmentList_test failed at line {}: {}",
                line!(),
                stringify!($cond)
            )));
        }
    };
}

fn make_segment(seq: u64, start_time: Stime, duration: Stime) -> Segment {
    let mut seg = Segment::new();
    seg.set_sequence_number(seq);
    seg.start_time = start_time;
    seg.duration = duration;
    seg
}

/// Runs the complete ported `SegmentList_test()` suite from
/// `modules/demux/adaptive/test/playlist/SegmentList.cpp`.
pub fn segment_list_test() -> VlcResult<()> {
    let mut segment_list = SegmentList::new(false);
    let timescale = Timescale::new(100);
    segment_list.set_timescale(timescale);

    /* Check failures */
    expect_cond!(segment_list.get_start_segment_number() == u64::MAX);
    expect_cond!(segment_list.get_total_length() == 0);
    expect_cond!(segment_list.get_segment_number_by_time(1).is_none());
    expect_cond!(segment_list.get_media_segment(0).is_none());
    expect_cond!(segment_list.get_next_media_segment(0).is_none());
    expect_cond!(segment_list.get_min_ahead_time(0) == 0);
    expect_cond!(segment_list.get_playback_time_duration_by_segment_number(0).is_none());

    /* Simple elements list */
    const START: Stime = 1337;
    segment_list.add_segment(make_segment(123, START, 100));

    expect_cond!(segment_list.get_total_length() == 100);
    expect_cond!(segment_list.get_segment_number_by_time(timescale.to_time(0)).is_none());
    let number = segment_list.get_segment_number_by_time(timescale.to_time(START));
    expect_cond!(number == Some(123));
    let pt = segment_list.get_playback_time_duration_by_segment_number(123);
    expect_cond!(pt == Some((timescale.to_time(START), timescale.to_time(100))));

    {
        let segptr = segment_list.get_media_segment(123);
        expect_cond!(segptr.is_some());
        let segptr = segptr.expect("checked above");
        expect_cond!(segptr.get_sequence_number() == 123);
        expect_cond!(segptr.start_time == START);
    }

    {
        let next = segment_list.get_next_media_segment(123);
        expect_cond!(next.is_some());
        let (_, num, discont) = next.expect("checked above");
        expect_cond!(num == 123);
        expect_cond!(!discont);
    }

    {
        let next = segment_list.get_next_media_segment(122);
        expect_cond!(next.is_some());
        let (_, num, discont) = next.expect("checked above");
        expect_cond!(num == 123);
        expect_cond!(discont);
    }

    expect_cond!(segment_list.get_min_ahead_time(0) == timescale.to_time(100));
    expect_cond!(segment_list.get_min_ahead_time(123) == timescale.to_time(0));

    for i in 1..10u64 {
        segment_list.add_segment(make_segment(123 + i, START + 100 * i as Stime, 100));
    }

    expect_cond!(segment_list.get_total_length() == 100 * 10);
    expect_cond!(segment_list.get_min_ahead_time(123) == timescale.to_time(100 * 9));
    expect_cond!(
        segment_list.get_segment_number_by_time(timescale.to_time(START + 100 * 9 - 1))
            == Some(123 + 8)
    );
    expect_cond!(
        segment_list.get_playback_time_duration_by_segment_number(123 + 8)
            == Some((timescale.to_time(START + 100 * 8), timescale.to_time(100)))
    );
    expect_cond!(segment_list.get_min_ahead_time(123 + 8) == timescale.to_time(100));

    /* merge */
    let mut segment_list2 = SegmentList::new(false);
    for i in 5..20u64 {
        segment_list2.add_segment(make_segment(123 + i, START + 100 * i as Stime, 100));
    }
    segment_list.update_with(&mut segment_list2);
    expect_cond!(segment_list.get_start_segment_number() == 123 + 5);
    expect_cond!(segment_list.get_total_length() == 100 * 15);

    for i in 5..20u64 {
        let segptr = segment_list.get_media_segment(123 + i);
        expect_cond!(segptr.is_some());
        let segptr = segptr.expect("checked above");
        expect_cond!(segptr.get_sequence_number() == 123 + i);
        expect_cond!(segptr.start_time == START + 100 * i as Stime);
        expect_cond!(segptr.duration == 100);
    }

    /* prune */
    segment_list.prune_by_playback_time(timescale.to_time(START + 100 * 6));
    expect_cond!(segment_list.get_start_segment_number() == 123 + 6);
    expect_cond!(segment_list.get_total_length() == 100 * 14);

    segment_list.prune_by_segment_number(123 + 10);
    expect_cond!(segment_list.get_start_segment_number() == 123 + 10);
    expect_cond!(segment_list.get_total_length() == 100 * 10);

    /* overlapping updates, relative timings */
    let mut segment_list = SegmentList::new(true);
    segment_list.set_timescale(timescale);
    segment_list.set_duration(100);
    expect_cond!(segment_list.inherit_duration() != 0);
    for i in 0..2u64 {
        segment_list.add_segment(make_segment(123 + i, START + 100 * i as Stime, 100));
    }
    let mut segment_list2 = SegmentList::new(true);
    for i in 0..3u64 {
        segment_list2.add_segment(make_segment(123 + i, START + 100 * i as Stime, 100));
    }
    segment_list.update_with(&mut segment_list2);
    expect_cond!(segment_list.get_segments().len() == 3);
    expect_cond!(segment_list.get_segments()[0].get_sequence_number() == 123);
    expect_cond!(segment_list.get_segments()[1].get_sequence_number() == 124);
    expect_cond!(segment_list.get_segments()[2].get_sequence_number() == 125);

    /* gap updates, relative timings */
    let mut segment_list = SegmentList::new(true);
    segment_list.set_timescale(timescale);
    segment_list.set_duration(100);
    expect_cond!(segment_list.inherit_duration() != 0);
    for i in 0..2u64 {
        segment_list.add_segment(make_segment(123 + i, START + 100 * i as Stime, 100));
    }
    let mut segment_list2 = SegmentList::new(true);
    for i in 0..2u64 {
        segment_list2.add_segment(make_segment(128 + i, START + 100 * i as Stime, 100));
    }
    segment_list.update_with(&mut segment_list2);
    expect_cond!(segment_list.get_start_segment_number() == 128);
    expect_cond!(segment_list.get_segments().len() == 2);
    expect_cond!(segment_list.get_segments()[0].get_sequence_number() == 128);
    expect_cond!(segment_list.get_segments()[1].get_sequence_number() == 129);
    expect_cond!(segment_list.get_segments()[0].start_time == START + 100 * (128 - 123));
    expect_cond!(segment_list.get_segments()[1].start_time == START + 100 * (129 - 123));

    /* gap updates, absolute media timings */
    let mut segment_list = SegmentList::new(false);
    segment_list.set_timescale(timescale);
    segment_list.set_duration(999);
    expect_cond!(segment_list.inherit_duration() != 0);
    for i in 0..2u64 {
        segment_list.add_segment(make_segment(123 + i, START + 100 * i as Stime, 100));
    }
    let mut segment_list2 = SegmentList::new(false);
    for i in 5..7u64 {
        segment_list2.add_segment(make_segment(123 + i, START + 100 * i as Stime, 100));
    }
    segment_list.update_with(&mut segment_list2);
    expect_cond!(segment_list.get_start_segment_number() == 128);
    expect_cond!(segment_list.get_segments().len() == 2);
    expect_cond!(segment_list.get_segments()[0].get_sequence_number() == 128);
    expect_cond!(segment_list.get_segments()[1].get_sequence_number() == 129);
    expect_cond!(segment_list.get_segments()[0].start_time == START + 100 * (128 - 123));
    expect_cond!(segment_list.get_segments()[1].start_time == START + 100 * (129 - 123));

    /* Tricky now, check timelined */
    let mut segment_list = SegmentList::new(false);
    segment_list.set_timescale(timescale);
    for i in 0..10u64 {
        segment_list.add_segment(make_segment(123 + i, START + 100 * i as Stime, 100));
    }

    let mut timeline = SegmentTimeline::new();
    timeline.add_element(44, 100, 4, START);
    segment_list.set_timeline(timeline);
    expect_cond!(
        segment_list
            .timeline()
            .expect("timeline set")
            .get_total_length()
            == 5 * 100
    );
    expect_cond!(segment_list.get_start_segment_number() == 44);
    expect_cond!(
        segment_list.get_total_length()
            == segment_list
                .timeline()
                .expect("timeline set")
                .get_total_length()
    );
    let expected_first = segment_list.get_segments()[0].clone();
    let segptr = segment_list.get_media_segment(44 + 2);
    expect_cond!(segptr == Some(&expected_first));
    expect_cond!(segment_list.get_media_segment(44 + 6).is_none());

    segment_list
        .timeline_mut()
        .expect("timeline set")
        .add_element(44 + 5, 100, 1, START + 5 * 100);
    expect_cond!(
        segment_list
            .timeline()
            .expect("timeline set")
            .get_total_length()
            == 7 * 100
    );
    let expected_second = segment_list.get_segments()[1].clone();
    let segptr = segment_list.get_media_segment(44 + 6);
    expect_cond!(segptr == Some(&expected_second));

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_upstream_segment_list_test_passes() {
        assert_eq!(segment_list_test(), Ok(()));
    }

    #[test]
    fn timescale_conversions_round_trip() {
        let ts = Timescale::new(100);
        assert!(ts.is_valid());
        assert_eq!(ts.to_time(1337), 13_370_000);
        assert_eq!(ts.to_scaled(13_370_000), 1337);
        assert_eq!(Timescale::new(0).to_time(500), 0);
        assert!(!Timescale::new(0).is_valid());
    }

    #[test]
    fn relative_gap_update_restamps_and_prunes() {
        let mut base = SegmentList::new(true);
        base.set_timescale(Timescale::new(100));
        base.set_duration(100);
        base.add_segment(make_segment(10, 1000, 100));
        base.add_segment(make_segment(11, 1100, 100));

        let mut update = SegmentList::new(true);
        update.add_segment(make_segment(14, 0, 100));
        update.add_segment(make_segment(15, 100, 100));

        base.update_with(&mut update);
        assert_eq!(base.get_start_segment_number(), 14);
        assert_eq!(base.get_segments().len(), 2);
        assert_eq!(base.get_segments()[0].start_time, 1400);
        assert_eq!(base.get_segments()[1].start_time, 1500);
    }

    #[test]
    fn timeline_restricted_window_and_min_ahead() {
        let mut list = SegmentList::new(false);
        list.set_timescale(Timescale::new(100));
        for i in 0..4u64 {
            list.add_segment(make_segment(100 + i, 500 + 100 * i as Stime, 100));
        }

        let mut tl = SegmentTimeline::new();
        tl.add_element(20, 100, 2, 500);
        list.set_timeline(tl);

        assert_eq!(list.get_start_segment_number(), 20);
        assert_eq!(list.get_total_length(), 300);
        assert_eq!(list.get_media_segment(22).map(Segment::get_sequence_number), Some(100));
        assert!(list.get_media_segment(23).is_none());
        assert_eq!(list.get_min_ahead_time(20), Timescale::new(100).to_time(200));
    }
}
