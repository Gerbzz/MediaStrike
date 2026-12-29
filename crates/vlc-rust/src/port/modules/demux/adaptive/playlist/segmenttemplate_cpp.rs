//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/SegmentTemplate.cpp`
//! (and its companion declarations in `SegmentTemplate.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/demux/adaptive/playlist/SegmentTemplate.cpp`
//! - Copyright (C) 1998-2007 VLC authors and VideoLAN
//! - Authors: Hugo Beauzée-Luyssen <hugo@beauzee.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Implements the DASH/adaptive `SegmentTemplate`, `SegmentTemplateSegment`, and
//! `SegmentTemplateInit` playlist elements in self-contained safe Rust.

use std::collections::VecDeque;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Scaled media time (`adaptive::stime_t` in `Time.hpp`).
pub type STime = i64;

/// Returns the current wall-clock UTC time as a `VlcTick`, matching
/// `vlc_tick_from_sec(time(nullptr))`.
pub fn current_utc_tick() -> VlcTick {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(dur) => vlc_tick_from_sec(dur.as_secs().min(i64::MAX as u64) as i64),
        Err(_) => 0,
    }
}

/// Adaptive timescale converter (`adaptive::Timescale` in `Time.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Timescale(pub u64);

impl Timescale {
    pub const fn new(scale: u64) -> Self {
        Self(scale)
    }

    pub const fn scale(self) -> u64 {
        self.0
    }

    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }

    /// Converts scaled media time to `VlcTick` (`Timescale::ToTime`).
    pub const fn to_time(self, t: STime) -> VlcTick {
        if self.0 == 0 {
            return 0;
        }
        let scale = self.0 as i128;
        let t128 = t as i128;
        let v = t128 / scale;
        let r = t128 % scale;
        (v * (CLOCK_FREQ as i128) + (r * (CLOCK_FREQ as i128)) / scale) as VlcTick
    }

    /// Converts `VlcTick` to scaled media time (`Timescale::ToScaled`).
    pub const fn to_scaled(self, t: VlcTick) -> STime {
        let scale = self.0 as i128;
        let t128 = t as i128;
        let v = t128 / (CLOCK_FREQ as i128);
        let r = t128 % (CLOCK_FREQ as i128);
        (v * scale + (r * scale) / (CLOCK_FREQ as i128)) as STime
    }
}

/// URL path component (`adaptive::playlist::Url::Component` in `Url.hpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UrlComponent {
    pub component: String,
    pub template_id: Option<u64>,
    pub b_scheme: bool,
    pub b_dir: bool,
    pub b_absolute: bool,
}

impl UrlComponent {
    pub fn new(component: impl Into<String>, template_id: Option<u64>) -> Self {
        let component = component.into();
        let b_scheme = component.contains("://");
        let b_dir = component.ends_with('/');
        let b_absolute = component.starts_with('/') || b_scheme;
        Self {
            component,
            template_id,
            b_scheme,
            b_dir,
            b_absolute,
        }
    }
}

/// Structured adaptive URL (`adaptive::playlist::Url` in `Url.hpp`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Url {
    pub components: Vec<UrlComponent>,
}

impl Url {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_component(component: UrlComponent) -> Self {
        Self {
            components: vec![component],
        }
    }

    pub fn empty(&self) -> bool {
        self.components.is_empty()
    }

    pub fn has_scheme(&self) -> bool {
        self.components.first().is_some_and(|c| c.b_scheme)
    }

    pub fn append(&mut self, component: UrlComponent) -> &mut Self {
        self.components.push(component);
        self
    }

    pub fn prepend(&mut self, component: UrlComponent) -> &mut Self {
        self.components.insert(0, component);
        self
    }

    pub fn as_raw_string(&self) -> String {
        let mut out = String::new();
        for c in &self.components {
            out.push_str(&c.component);
        }
        out
    }
}

/// Entry inside a `SegmentTimeline` (`SegmentTimeline::Element` in `SegmentTimeline.h`).
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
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

    pub fn contains(&self, time: STime) -> bool {
        if self.d <= 0 {
            return false;
        }
        let span = (self.r as i128).saturating_add(1).saturating_mul(self.d as i128);
        let t128 = self.t as i128;
        let time128 = time as i128;
        time128 >= t128 && time128 < t128.saturating_add(span)
    }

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

/// Segment timeline (`adaptive::playlist::SegmentTimeline` in `SegmentTimeline.h/.cpp`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SegmentTimeline {
    elements: VecDeque<TimelineElement>,
    total_length: STime,
    pub timescale: Option<Timescale>,
}

impl SegmentTimeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_timescale(timescale: Timescale) -> Self {
        Self {
            elements: VecDeque::new(),
            total_length: 0,
            timescale: if timescale.is_valid() {
                Some(timescale)
            } else {
                None
            },
        }
    }

    pub fn add_element(&mut self, number: u64, d: STime, r: u64, mut t: STime) {
        if t == 0 {
            if let Some(last) = self.elements.back() {
                let span = (last.d as i128).saturating_mul((last.r as i128).saturating_add(1));
                t = (last.t as i128).saturating_add(span) as STime;
            }
        }
        let added = (d as i128).saturating_mul((r as i128).saturating_add(1));
        self.elements.push_back(TimelineElement::new(number, d, r, t));
        self.total_length = (self.total_length as i128).saturating_add(added) as STime;
    }

    pub fn inherit_timescale(&self, parent_timescale: Timescale) -> Timescale {
        match self.timescale {
            Some(ts) if ts.is_valid() => ts,
            _ => parent_timescale,
        }
    }

    pub fn get_total_length(&self) -> STime {
        self.total_length
    }

    pub fn min_element_number(&self) -> u64 {
        self.elements.front().map_or(0, |el| el.number)
    }

    pub fn max_element_number(&self) -> u64 {
        self.elements
            .back()
            .map_or(0, |el| el.number.saturating_add(el.r))
    }

    pub fn get_min_ahead_scaled_time(&self, number: u64) -> STime {
        if self.elements.is_empty()
            || self.min_element_number() > number
            || self.max_element_number() < number
        {
            return 0;
        }

        let mut total_scaled_time: i128 = 0;
        for el in self.elements.iter().rev() {
            let last_num = el.number.saturating_add(el.r);
            if number > last_num {
                break;
            } else if number < el.number {
                total_scaled_time = total_scaled_time
                    .saturating_add((el.d as i128).saturating_mul((el.r as i128).saturating_add(1)));
            } else {
                let rem = (last_num - number) as i128;
                total_scaled_time = total_scaled_time.saturating_add((el.d as i128).saturating_mul(rem));
            }
        }
        total_scaled_time as STime
    }

    pub fn get_element_number_by_scaled_playback_time(&self, scaled: STime) -> u64 {
        if self.elements.is_empty() {
            return 0;
        }

        let mut prev_el: Option<&TimelineElement> = None;
        for el in &self.elements {
            if scaled >= el.t {
                if el.d > 0 {
                    let span = (el.d as i128).saturating_mul((el.r as i128).saturating_add(1));
                    let end_t = (el.t as i128).saturating_add(span);
                    if (scaled as i128) < end_t {
                        let offset = ((scaled as i128) - (el.t as i128)) / (el.d as i128);
                        return el.number.saturating_add(offset as u64);
                    }
                }
            } else if let Some(prev) = prev_el {
                return prev.number.saturating_add(prev.r);
            } else {
                return el.number;
            }
            prev_el = Some(el);
        }

        prev_el.map_or(0, |prev| prev.number.saturating_add(prev.r))
    }

    pub fn get_scaled_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(STime, STime)> {
        for el in &self.elements {
            if number >= el.number && number <= el.number.saturating_add(el.r) {
                let offset = (number - el.number) as i128;
                let time = (el.t as i128).saturating_add((el.d as i128).saturating_mul(offset));
                return Some((time as STime, el.d));
            }
        }
        None
    }

    pub fn prune_by_playback_time(&mut self, time: VlcTick, parent_timescale: Timescale) {
        let timescale = self.inherit_timescale(parent_timescale);
        let num = self.get_element_number_by_scaled_playback_time(timescale.to_scaled(time));
        let _ = self.prune_by_sequence_number(num);
    }

    pub fn prune_by_sequence_number(&mut self, number: u64) -> usize {
        let mut pruned_now: usize = 0;
        while let Some(front) = self.elements.front_mut() {
            if front.number >= number {
                break;
            } else if front.number.saturating_add(front.r) >= number {
                let count = number - front.number;
                front.number = front.number.saturating_add(count);
                let delta_t = (count as i128).saturating_mul(front.d as i128);
                front.t = (front.t as i128).saturating_add(delta_t) as STime;
                front.r -= count;
                pruned_now = pruned_now.saturating_add(count as usize);
                self.total_length = (self.total_length as i128).saturating_sub(delta_t) as STime;
                break;
            } else {
                let removed = self.elements.pop_front().expect("front exists");
                let count = removed.r.saturating_add(1);
                pruned_now = pruned_now.saturating_add(count as usize);
                let delta_t = (removed.d as i128).saturating_mul(count as i128);
                self.total_length = (self.total_length as i128).saturating_sub(delta_t) as STime;
            }
        }
        pruned_now
    }

    pub fn debug(&self, indent: usize) -> Vec<String> {
        let mut lines = Vec::with_capacity(self.elements.len() + 1);
        lines.push(format!("{}Timeline", " ".repeat(indent)));
        for el in &self.elements {
            lines.push(el.debug_line(indent + 1));
        }
        lines
    }
}

/// Playlist and period timing context exposed via `SegmentInformation` and `BasePlaylist`.
#[derive(Debug, Clone, Copy, Default, Eq, PartialEq)]
pub struct PlaylistContext {
    pub has_parent: bool,
    pub is_live: bool,
    pub availability_start_time: VlcTick,
    pub playlist_duration: VlcTick,
    pub period_start: VlcTick,
    pub period_duration: VlcTick,
}

/// Virtual media segment generated by a `SegmentTemplate`
/// (`adaptive::playlist::SegmentTemplateSegment` in `SegmentTemplate.cpp/.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentTemplateSegment {
    pub start_time: STime,
    pub duration: STime,
    pub discontinuity: bool,
    pub start_byte: usize,
    pub end_byte: usize,
    pub debug_name: String,
    pub templated: bool,
    pub sequence: u64,
    pub discontinuity_sequence_number: u64,
    pub display_time: VlcTick,
    pub source_url: Url,
    pub parent_template_id: Option<u64>,
}

impl Default for SegmentTemplateSegment {
    fn default() -> Self {
        Self::new()
    }
}

impl SegmentTemplateSegment {
    pub fn new() -> Self {
        Self {
            start_time: 0,
            duration: 0,
            discontinuity: false,
            start_byte: 0,
            end_byte: 0,
            debug_name: String::from("SegmentTemplateSegment"),
            templated: true,
            sequence: 0,
            discontinuity_sequence_number: 0,
            display_time: VLC_TICK_INVALID,
            source_url: Url::new(),
            parent_template_id: None,
        }
    }

    pub fn set_source_url(&mut self, url: &str) {
        self.source_url = Url::from_component(UrlComponent::new(url, self.parent_template_id));
    }

    pub fn set_parent_template(&mut self, template_id: Option<u64>) {
        self.parent_template_id = template_id;
    }

    pub const fn is_template(&self) -> bool {
        self.templated
    }

    pub fn debug(&self, indent: usize) -> Vec<String> {
        vec![format!(
            "{}{} url={} start={} duration={}",
            " ".repeat(indent),
            self.debug_name,
            self.source_url.as_raw_string(),
            self.start_time,
            self.duration
        )]
    }
}

/// Initialization segment associated with a `SegmentTemplate`
/// (`adaptive::playlist::SegmentTemplateInit` in `SegmentTemplate.cpp/.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentTemplateInit {
    pub debug_name: String,
    pub templated: bool,
    pub source_url: Url,
    pub parent_template_id: Option<u64>,
}

impl SegmentTemplateInit {
    pub fn new(template_id: Option<u64>) -> Self {
        Self {
            debug_name: String::from("InitSegmentTemplate"),
            templated: false,
            source_url: Url::new(),
            parent_template_id: template_id,
        }
    }

    pub fn set_source_url(&mut self, url: &str) {
        self.source_url = Url::from_component(UrlComponent::new(url, self.parent_template_id));
    }

    pub fn debug(&self, indent: usize) -> Vec<String> {
        vec![format!(
            "{}{} url={}",
            " ".repeat(indent),
            self.debug_name,
            self.source_url.as_raw_string()
        )]
    }
}

/// UrlTemplate-based segment generator
/// (`adaptive::playlist::SegmentTemplate` in `SegmentTemplate.cpp/.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentTemplate {
    pub id: u64,
    pub virtual_segment: SegmentTemplateSegment,
    pub init_segment: Option<SegmentTemplateInit>,
    pub timeline: Option<SegmentTimeline>,
    pub inherited_timeline: Option<SegmentTimeline>,
    pub start_number: Option<u64>,
    pub duration: Option<STime>,
    pub timescale: Option<Timescale>,
    pub playlist: PlaylistContext,
}

impl SegmentTemplate {
    pub fn new(mut seg: SegmentTemplateSegment, id: u64, playlist: PlaylistContext) -> Self {
        seg.set_parent_template(Some(id));
        Self {
            id,
            virtual_segment: seg,
            init_segment: None,
            timeline: None,
            inherited_timeline: None,
            start_number: None,
            duration: None,
            timescale: None,
            playlist,
        }
    }

    pub fn inherit_start_number(&self) -> u64 {
        self.start_number.unwrap_or(u64::MAX)
    }

    pub fn inherit_duration(&self) -> STime {
        match self.duration {
            Some(d) if d > 0 => d,
            _ => 0,
        }
    }

    pub fn inherit_timescale(&self) -> Timescale {
        match self.timescale {
            Some(ts) if ts.is_valid() => ts,
            _ => Timescale::new(0),
        }
    }

    pub fn inherit_segment_timeline(&self) -> Option<&SegmentTimeline> {
        self.timeline.as_ref().or(self.inherited_timeline.as_ref())
    }

    pub fn set_source_url(&mut self, url: &str) {
        self.virtual_segment.set_source_url(url);
    }

    pub fn prune_by_playback_time(&mut self, time: VlcTick) {
        let fallback_timescale = self.inherit_timescale();
        if let Some(timeline) = self.timeline.as_mut() {
            timeline.prune_by_playback_time(time, fallback_timescale);
        }
    }

    pub fn prune_by_sequence_number(&mut self, number: u64) -> usize {
        match self.timeline.as_mut() {
            Some(timeline) => timeline.prune_by_sequence_number(number),
            None => 0,
        }
    }

    pub fn get_live_template_number(&self, mut playback_time: VlcTick, abs: bool) -> u64 {
        let mut number = self.inherit_start_number();
        let dur = self.inherit_duration();
        if dur > 0 {
            /* N = (T - AST - PS - D)/D + sSN */
            let timescale = self.inherit_timescale();
            if abs {
                let stream_start = self
                    .playlist
                    .availability_start_time
                    .saturating_add(self.playlist.period_start);
                playback_time = playback_time.saturating_sub(stream_start);
            }
            let elapsed = (timescale.to_scaled(playback_time) as i128) - (dur as i128);
            if elapsed > 0 {
                let step = (elapsed / (dur as i128)) as u64;
                number = number.saturating_add(step);
            }
        }
        number
    }

    pub fn debug(&self, indent: usize) -> Vec<String> {
        let mut lines = Vec::new();
        lines.push(format!("{}SegmentTemplate", " ".repeat(indent)));
        lines.extend(self.virtual_segment.debug(indent));
        if let Some(tl) = &self.timeline {
            lines.extend(tl.debug(indent + 1));
        }
        lines
    }

    pub fn get_min_ahead_time(&self, number: u64) -> VlcTick {
        self.get_min_ahead_time_at(number, current_utc_tick())
    }

    /// Deterministic equivalent of `get_min_ahead_time` using an explicit `now` timestamp.
    pub fn get_min_ahead_time_at(&self, number: u64, now: VlcTick) -> VlcTick {
        if let Some(timeline) = self.inherit_segment_timeline() {
            let timescale = timeline.inherit_timescale(self.inherit_timescale());
            timescale.to_time(timeline.get_min_ahead_scaled_time(number))
        } else {
            let timescale = self.inherit_timescale();
            let current = self.get_live_template_number(now, true);
            let dur = self.inherit_duration() as i128;
            let i_length = ((current as i128) - (number as i128)).saturating_mul(dur) as STime;
            timescale.to_time(i_length)
        }
    }

    pub fn set_virtual_segment_time(&mut self, pos: u64) {
        if let Some((start_time, duration, _timescale)) =
            self.get_scaled_playback_time_duration_by_segment_number(pos)
        {
            self.virtual_segment.start_time = start_time;
            self.virtual_segment.duration = duration;
        }
    }

    pub fn get_media_segment(&mut self, number: u64) -> Option<&SegmentTemplateSegment> {
        let in_range = match self.inherit_segment_timeline() {
            None => true,
            Some(tl) => tl.max_element_number() >= number && tl.min_element_number() <= number,
        };
        if in_range {
            self.set_virtual_segment_time(number);
            Some(&self.virtual_segment)
        } else {
            None
        }
    }

    pub fn get_next_media_segment(
        &mut self,
        pos: u64,
        new_pos: &mut u64,
        gap: &mut bool,
    ) -> Option<&SegmentTemplateSegment> {
        *gap = false;
        *new_pos = pos;

        if let Some(timeline) = self.inherit_segment_timeline() {
            *new_pos = timeline.min_element_number().max(pos);
            if timeline.max_element_number() < pos {
                return None;
            }
        } else {
            if !self.playlist.is_live {
                let timescale = self.inherit_timescale();
                let segment_duration = self.inherit_duration();
                let mut total_duration = self.playlist.period_duration;
                if total_duration == 0 {
                    total_duration = self.playlist.playlist_duration;
                }
                if total_duration != 0 && segment_duration > 0 {
                    let scaled_total = timescale.to_scaled(total_duration) as i128;
                    let seg_dur = segment_duration as i128;
                    let count = (scaled_total + seg_dur - 1) / seg_dur;
                    let end_num = if count > 0 {
                        self.inherit_start_number().saturating_add(count as u64)
                    } else {
                        self.inherit_start_number()
                    };
                    if pos >= end_num {
                        *new_pos = pos;
                        return None;
                    }
                }
            }
            *new_pos = self.inherit_start_number().max(pos);
        }

        let target_pos = *new_pos;
        self.set_virtual_segment_time(target_pos);
        Some(&self.virtual_segment)
    }

    pub fn get_start_segment_number(&self) -> u64 {
        match self.inherit_segment_timeline() {
            Some(timeline) => timeline.min_element_number(),
            None => self.inherit_start_number(),
        }
    }

    pub fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        self.get_segment_number_by_time_at(time, current_utc_tick())
    }

    /// Deterministic equivalent of `get_segment_number_by_time` using an explicit `now` timestamp.
    pub fn get_segment_number_by_time_at(&self, time: VlcTick, now: VlcTick) -> Option<u64> {
        if let Some(timeline) = self.inherit_segment_timeline() {
            let timescale = timeline.inherit_timescale(self.inherit_timescale());
            let st = timescale.to_scaled(time);
            return Some(timeline.get_element_number_by_scaled_playback_time(st));
        }

        let duration = self.inherit_duration();
        if duration > 0 && self.playlist.has_parent {
            if self.playlist.is_live {
                if time >= self.playlist.availability_start_time && time < now {
                    return Some(self.get_live_template_number(time, true));
                } else if now.saturating_sub(self.playlist.availability_start_time) > time {
                    return Some(self.get_live_template_number(time, false));
                } else {
                    return None;
                }
            } else {
                let timescale = self.inherit_timescale();
                let mut ret = self.inherit_start_number();
                let offset = (timescale.to_scaled(time) as i128) / (duration as i128);
                if offset >= 0 {
                    ret = ret.saturating_add(offset as u64);
                } else {
                    ret = ret.saturating_sub((-offset) as u64);
                }
                return Some(ret);
            }
        }

        None
    }

    pub fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)> {
        if number == u64::MAX {
            return None;
        }
        let (stime, sduration, timescale) =
            self.get_scaled_playback_time_duration_by_segment_number(number)?;
        Some((timescale.to_time(stime), timescale.to_time(sduration)))
    }

    pub fn get_scaled_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(STime, STime, Timescale)> {
        if number == u64::MAX {
            return None;
        }

        if let Some(timeline) = self.inherit_segment_timeline() {
            let timescale = timeline.inherit_timescale(self.inherit_timescale());
            let (stime, sduration) =
                timeline.get_scaled_playback_time_duration_by_segment_number(number)?;
            Some((stime, sduration, timescale))
        } else {
            let timescale = self.inherit_timescale();
            let start_number = self.inherit_start_number();
            if number < start_number {
                return None;
            }
            let sduration = self.inherit_duration();
            let stime = ((number - start_number) as i128).saturating_mul(sduration as i128) as STime;
            Some((stime, sduration, timescale))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_vod_template() -> SegmentTemplate {
        let mut seg = SegmentTemplateSegment::new();
        seg.set_source_url("video_$Number$.m4s");
        let playlist = PlaylistContext {
            has_parent: true,
            is_live: false,
            availability_start_time: 0,
            playlist_duration: vlc_tick_from_sec(10),
            period_start: 0,
            period_duration: 0,
        };
        let mut tmpl = SegmentTemplate::new(seg, 42, playlist);
        tmpl.set_source_url("video_$Number$.m4s");
        tmpl.start_number = Some(1);
        tmpl.timescale = Some(Timescale::new(1000));
        tmpl.duration = Some(2000);
        tmpl
    }

    #[test]
    fn segment_and_init_bind_template_urls() {
        let tmpl = make_vod_template();
        assert!(tmpl.virtual_segment.is_template());
        assert_eq!(tmpl.virtual_segment.parent_template_id, Some(42));
        assert_eq!(
            tmpl.virtual_segment.source_url.as_raw_string(),
            "video_$Number$.m4s"
        );

        let mut init = SegmentTemplateInit::new(Some(tmpl.id));
        init.set_source_url("init_$RepresentationID$.mp4");
        assert_eq!(init.debug_name, "InitSegmentTemplate");
        assert_eq!(init.parent_template_id, Some(42));
        assert_eq!(
            init.source_url.as_raw_string(),
            "init_$RepresentationID$.mp4"
        );
    }

    #[test]
    fn vod_segment_bounds_and_time_conversions() {
        let mut tmpl = make_vod_template();
        assert_eq!(tmpl.get_start_segment_number(), 1);
        assert_eq!(
            tmpl.get_segment_number_by_time(vlc_tick_from_sec(5)),
            Some(3)
        );
        assert_eq!(
            tmpl.get_playback_time_duration_by_segment_number(3),
            Some((vlc_tick_from_sec(4), vlc_tick_from_sec(2)))
        );
        assert_eq!(
            tmpl.get_playback_time_duration_by_segment_number(u64::MAX),
            None
        );

        let mut new_pos = 0;
        let mut gap = true;
        let seg = tmpl.get_next_media_segment(0, &mut new_pos, &mut gap).unwrap();
        assert!(!gap);
        assert_eq!(new_pos, 1);
        assert_eq!(seg.start_time, 0);
        assert_eq!(seg.duration, 2000);

        // Total duration is 10s (5 segments of 2s, start_number=1 -> end_num=6).
        assert!(tmpl.get_next_media_segment(5, &mut new_pos, &mut gap).is_some());
        assert!(tmpl.get_next_media_segment(6, &mut new_pos, &mut gap).is_none());
        assert_eq!(new_pos, 6);
    }

    #[test]
    fn live_template_number_and_min_ahead_time() {
        let mut tmpl = make_vod_template();
        tmpl.playlist.is_live = true;
        tmpl.playlist.availability_start_time = vlc_tick_from_sec(1_000);
        tmpl.playlist.period_start = vlc_tick_from_sec(100);
        tmpl.start_number = Some(10);

        // Stream start = 1100s; playback_time = 1108s -> elapsed = 8s - 2s = 6s -> +3 segments.
        let abs_num = tmpl.get_live_template_number(vlc_tick_from_sec(1_108), true);
        assert_eq!(abs_num, 13);

        // Relative playback time = 8s -> elapsed = 6s -> +3 segments.
        let rel_num = tmpl.get_live_template_number(vlc_tick_from_sec(8), false);
        assert_eq!(rel_num, 13);

        // At now = 1120s, current segment is 19 -> min ahead for segment 15 is (19 - 15) * 2s = 8s.
        let ahead = tmpl.get_min_ahead_time_at(15, vlc_tick_from_sec(1_120));
        assert_eq!(ahead, vlc_tick_from_sec(8));

        // get_segment_number_by_time_at handles both wall-clock and relative times.
        assert_eq!(
            tmpl.get_segment_number_by_time_at(vlc_tick_from_sec(1_108), vlc_tick_from_sec(1_120)),
            Some(13)
        );
        assert_eq!(
            tmpl.get_segment_number_by_time_at(vlc_tick_from_sec(8), vlc_tick_from_sec(1_120)),
            Some(13)
        );
        assert_eq!(
            tmpl.get_segment_number_by_time_at(vlc_tick_from_sec(1_200), vlc_tick_from_sec(1_120)),
            None
        );
    }

    #[test]
    fn timeline_backed_template_queries_and_pruning() {
        let mut tmpl = make_vod_template();
        let mut tl = SegmentTimeline::with_timescale(Timescale::new(90_000));
        // Segments 100..=103: each 180_000 (2s) starting at t=0.
        tl.add_element(100, 180_000, 3, 0);
        tmpl.timeline = Some(tl);

        assert_eq!(tmpl.get_start_segment_number(), 100);
        assert_eq!(
            tmpl.get_segment_number_by_time(vlc_tick_from_sec(3)),
            Some(101)
        );
        assert_eq!(tmpl.get_min_ahead_time(101), vlc_tick_from_sec(4));

        assert!(tmpl.get_media_segment(99).is_none());
        let seg = tmpl.get_media_segment(102).unwrap();
        assert_eq!(seg.start_time, 360_000);
        assert_eq!(seg.duration, 180_000);

        let mut new_pos = 0;
        let mut gap = true;
        assert!(tmpl.get_next_media_segment(50, &mut new_pos, &mut gap).is_some());
        assert_eq!(new_pos, 100);
        assert!(tmpl.get_next_media_segment(104, &mut new_pos, &mut gap).is_none());

        // Prune by playback time >= 4s -> sequence 102 -> removes 100 and 101 (2 segments).
        tmpl.prune_by_playback_time(vlc_tick_from_sec(4));
        assert_eq!(tmpl.get_start_segment_number(), 102);

        // Prune remaining segment 102.
        assert_eq!(tmpl.prune_by_sequence_number(103), 1);
        assert_eq!(tmpl.get_start_segment_number(), 103);
    }
}
