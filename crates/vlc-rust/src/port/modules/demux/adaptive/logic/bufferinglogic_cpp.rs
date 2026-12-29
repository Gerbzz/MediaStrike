//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/logic/BufferingLogic.cpp`
//! (and its companion interface `BufferingLogic.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/logic/BufferingLogic.cpp`
//! - Copyright (C) 2014 - 2020 VideoLabs, VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Scaled adaptive media timestamp (`adaptive::stime_t`).
pub type STime = i64;

/// Rational timescale used by adaptive playlists (`adaptive::Timescale`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

    pub const fn value(self) -> u64 {
        self.scale
    }

    /// Converts a scaled time value into a [`VlcTick`] (`Timescale::ToTime`).
    pub fn to_time(self, t: STime) -> VlcTick {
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

    /// Converts a [`VlcTick`] into scaled timescale units (`Timescale::ToScaled`).
    pub fn to_scaled(self, t: VlcTick) -> STime {
        let scale = self.scale as i128;
        let t128 = t as i128;
        let freq = CLOCK_FREQ as i128;
        let v = t128 / freq;
        let r = t128 % freq;
        (v * scale + (r * scale) / freq) as STime
    }
}

/// Playlist metadata interface needed by buffering logic (`adaptive::playlist::BasePlaylist`).
pub trait PlaylistView {
    fn is_live(&self) -> bool;
    fn is_low_latency(&self) -> bool;
    fn min_buffering(&self) -> VlcTick;
    fn max_buffering(&self) -> VlcTick;
    fn time_shift_buffer_depth(&self) -> VlcTick;
    fn suggested_presentation_delay(&self) -> VlcTick;
    fn presentation_start_offset(&self) -> VlcTick;
    fn availability_start_time(&self) -> VlcTick;
}

/// Segment profile interface (`adaptive::playlist::AbstractSegmentBaseType`).
pub trait SegmentProfileView {
    fn start_segment_number(&self) -> u64;
    fn playback_time_duration_by_segment_number(&self, number: u64) -> Option<(VlcTick, VlcTick)>;
    fn segment_number_by_time(&self, time: VlcTick) -> Option<u64>;
}

/// Segment timeline interface (`adaptive::playlist::SegmentTimeline`).
pub trait SegmentTimelineView {
    fn inherit_timescale(&self) -> Timescale;
    fn min_element_number(&self) -> u64;
    fn max_element_number(&self) -> u64;
    fn scaled_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(STime, STime)>;
    fn element_number_by_scaled_playback_time(&self, scaled: STime) -> u64;
}

/// Segment template interface (`adaptive::playlist::SegmentTemplate`).
pub trait SegmentTemplateView: SegmentProfileView {
    fn inherit_segment_timeline(&self) -> Option<&dyn SegmentTimelineView>;
    fn inherit_duration(&self) -> STime;
    fn inherit_start_number(&self) -> u64;
    fn inherit_timescale(&self) -> Timescale;
    fn live_template_number(&self, playback_time: VlcTick, clamp: bool) -> u64;
}

/// Lightweight segment descriptor (`adaptive::playlist::Segment`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SegmentEntry {
    pub sequence_number: u64,
    pub start_time: STime,
    pub duration: STime,
}

/// Segment list interface (`adaptive::playlist::SegmentList`).
pub trait SegmentListView: SegmentProfileView {
    fn inherit_segment_timeline(&self) -> Option<&dyn SegmentTimelineView>;
    fn inherit_timescale(&self) -> Timescale;
    fn segments(&self) -> &[SegmentEntry];
}

/// Segment base interface (`adaptive::playlist::SegmentBase`).
pub trait SegmentBaseView: SegmentProfileView {
    fn sub_segments(&self) -> &[SegmentEntry];
    fn sequence_number(&self) -> u64;
}

/// Representation interface (`adaptive::playlist::BaseRepresentation`).
pub trait RepresentationView {
    fn playlist(&self) -> &dyn PlaylistView;
    fn period_start(&self) -> VlcTick;
    fn inherit_timescale(&self) -> Timescale;
    fn inherit_segment_profile(&self) -> Option<&dyn SegmentProfileView>;
    fn inherit_segment_list(&self) -> Option<&dyn SegmentListView>;
    fn inherit_segment_base(&self) -> Option<&dyn SegmentBaseView>;
    fn inherit_segment_template(&self) -> Option<&dyn SegmentTemplateView>;
}

/// Mirrors `AbstractSegmentBaseType::findSegmentByScaledTime`.
pub fn find_segment_by_scaled_time(
    segments: &[SegmentEntry],
    time: STime,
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

/// Mirrors `AbstractSegmentBaseType::findSegmentNumberByScaledTime`.
pub fn find_segment_number_by_scaled_time(segments: &[SegmentEntry], time: STime) -> u64 {
    find_segment_by_scaled_time(segments, time)
        .map(|s| s.sequence_number)
        .unwrap_or(u64::MAX)
}

/// Concrete playlist data implementing [`PlaylistView`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlaylistData {
    pub live: bool,
    pub low_latency: bool,
    pub min_buffer_time: VlcTick,
    pub max_buffer_time: VlcTick,
    pub time_shift_buffer_depth: VlcTick,
    pub suggested_presentation_delay: VlcTick,
    pub presentation_start_offset: VlcTick,
    pub availability_start_time: VlcTick,
}

impl PlaylistView for PlaylistData {
    fn is_live(&self) -> bool {
        self.live
    }

    fn is_low_latency(&self) -> bool {
        self.low_latency
    }

    fn min_buffering(&self) -> VlcTick {
        self.min_buffer_time
    }

    fn max_buffering(&self) -> VlcTick {
        self.max_buffer_time
    }

    fn time_shift_buffer_depth(&self) -> VlcTick {
        self.time_shift_buffer_depth
    }

    fn suggested_presentation_delay(&self) -> VlcTick {
        self.suggested_presentation_delay
    }

    fn presentation_start_offset(&self) -> VlcTick {
        self.presentation_start_offset
    }

    fn availability_start_time(&self) -> VlcTick {
        self.availability_start_time
    }
}

/// Single element in a [`SegmentTimelineData`] (`SegmentTimeline::Element`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TimelineElement {
    pub number: u64,
    pub d: STime,
    pub r: u64,
    pub t: STime,
}

/// Concrete segment timeline implementing [`SegmentTimelineView`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SegmentTimelineData {
    pub timescale: Timescale,
    pub elements: Vec<TimelineElement>,
}

impl SegmentTimelineData {
    pub fn new(timescale: Timescale) -> Self {
        Self {
            timescale,
            elements: Vec::new(),
        }
    }

    pub fn add_element(&mut self, number: u64, d: STime, r: u64, mut t: STime) {
        if let Some(last) = self.elements.last() {
            if t == 0 {
                t = last.t + last.d * (last.r as STime + 1);
            }
        }
        self.elements.push(TimelineElement { number, d, r, t });
    }
}

impl SegmentTimelineView for SegmentTimelineData {
    fn inherit_timescale(&self) -> Timescale {
        self.timescale
    }

    fn min_element_number(&self) -> u64 {
        self.elements.first().map_or(0, |e| e.number)
    }

    fn max_element_number(&self) -> u64 {
        self.elements.last().map_or(0, |e| e.number + e.r)
    }

    fn scaled_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(STime, STime)> {
        for el in &self.elements {
            if number >= el.number && number <= el.number + el.r {
                let time = el.t + el.d * (number - el.number) as STime;
                return Some((time, el.d));
            }
        }
        None
    }

    fn element_number_by_scaled_playback_time(&self, scaled: STime) -> u64 {
        let mut prev: Option<&TimelineElement> = None;
        for el in &self.elements {
            if scaled >= el.t {
                if scaled < el.t + el.d * (el.r as STime + 1) && el.d > 0 {
                    return el.number + ((scaled - el.t) / el.d) as u64;
                }
            } else if let Some(p) = prev {
                return p.number + p.r;
            } else {
                return el.number;
            }
            prev = Some(el);
        }
        prev.map_or(0, |p| p.number + p.r)
    }
}

/// Concrete segment template implementing [`SegmentTemplateView`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SegmentTemplateData {
    pub timescale: Timescale,
    pub duration: STime,
    pub start_number: u64,
    pub availability_time_offset: VlcTick,
    pub timeline: Option<SegmentTimelineData>,
}

impl SegmentProfileView for SegmentTemplateData {
    fn start_segment_number(&self) -> u64 {
        if let Some(tl) = &self.timeline {
            return tl.min_element_number();
        }
        self.start_number
    }

    fn playback_time_duration_by_segment_number(&self, number: u64) -> Option<(VlcTick, VlcTick)> {
        if let Some(tl) = &self.timeline {
            let (st, sd) = tl.scaled_playback_time_duration_by_segment_number(number)?;
            return Some((tl.timescale.to_time(st), tl.timescale.to_time(sd)));
        }
        if !self.timescale.is_valid() || self.duration <= 0 || number < self.start_number {
            return None;
        }
        let idx = (number - self.start_number) as STime;
        Some((
            self.timescale.to_time(idx * self.duration),
            self.timescale.to_time(self.duration),
        ))
    }

    fn segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        if let Some(tl) = &self.timeline {
            let scaled = tl.timescale.to_scaled(time);
            return Some(tl.element_number_by_scaled_playback_time(scaled));
        }
        if !self.timescale.is_valid() || self.duration <= 0 {
            return None;
        }
        let scaled = self.timescale.to_scaled(time);
        if scaled <= 0 {
            Some(self.start_number)
        } else {
            Some(self.start_number + (scaled / self.duration) as u64)
        }
    }
}

impl SegmentTemplateView for SegmentTemplateData {
    fn inherit_segment_timeline(&self) -> Option<&dyn SegmentTimelineView> {
        self.timeline.as_ref().map(|t| t as &dyn SegmentTimelineView)
    }

    fn inherit_duration(&self) -> STime {
        self.duration
    }

    fn inherit_start_number(&self) -> u64 {
        self.start_number
    }

    fn inherit_timescale(&self) -> Timescale {
        self.timescale
    }

    fn live_template_number(&self, playback_time: VlcTick, _clamp: bool) -> u64 {
        if !self.timescale.is_valid() || self.duration <= 0 {
            return self.start_number;
        }
        let dur_ticks = self.timescale.to_time(self.duration);
        if dur_ticks <= 0 {
            return self.start_number;
        }
        let diff = playback_time - self.availability_time_offset;
        if diff <= 0 {
            self.start_number
        } else {
            self.start_number + (diff / dur_ticks) as u64
        }
    }
}

/// Concrete segment list implementing [`SegmentListView`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SegmentListData {
    pub timescale: Timescale,
    pub segments: Vec<SegmentEntry>,
    pub timeline: Option<SegmentTimelineData>,
}

impl SegmentProfileView for SegmentListData {
    fn start_segment_number(&self) -> u64 {
        if let Some(tl) = &self.timeline {
            return tl.min_element_number();
        }
        self.segments.first().map_or(0, |s| s.sequence_number)
    }

    fn playback_time_duration_by_segment_number(&self, number: u64) -> Option<(VlcTick, VlcTick)> {
        if let Some(tl) = &self.timeline {
            let (st, sd) = tl.scaled_playback_time_duration_by_segment_number(number)?;
            return Some((tl.timescale.to_time(st), tl.timescale.to_time(sd)));
        }
        let seg = self.segments.iter().find(|s| s.sequence_number == number)?;
        Some((
            self.timescale.to_time(seg.start_time),
            self.timescale.to_time(seg.duration),
        ))
    }

    fn segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        if let Some(tl) = &self.timeline {
            let scaled = tl.timescale.to_scaled(time);
            return Some(tl.element_number_by_scaled_playback_time(scaled));
        }
        if !self.timescale.is_valid() {
            return None;
        }
        let scaled = self.timescale.to_scaled(time);
        let num = find_segment_number_by_scaled_time(&self.segments, scaled);
        if num == u64::MAX { None } else { Some(num) }
    }
}

impl SegmentListView for SegmentListData {
    fn inherit_segment_timeline(&self) -> Option<&dyn SegmentTimelineView> {
        self.timeline.as_ref().map(|t| t as &dyn SegmentTimelineView)
    }

    fn inherit_timescale(&self) -> Timescale {
        self.timescale
    }

    fn segments(&self) -> &[SegmentEntry] {
        &self.segments
    }
}

/// Concrete segment base implementing [`SegmentBaseView`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SegmentBaseData {
    pub timescale: Timescale,
    pub sequence_number: u64,
    pub sub_segments: Vec<SegmentEntry>,
}

impl SegmentProfileView for SegmentBaseData {
    fn start_segment_number(&self) -> u64 {
        self.sequence_number
    }

    fn playback_time_duration_by_segment_number(&self, number: u64) -> Option<(VlcTick, VlcTick)> {
        let seg = self
            .sub_segments
            .iter()
            .find(|s| s.sequence_number == number)?;
        Some((
            self.timescale.to_time(seg.start_time),
            self.timescale.to_time(seg.duration),
        ))
    }

    fn segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        if !self.timescale.is_valid() {
            return None;
        }
        let scaled = self.timescale.to_scaled(time);
        let num = find_segment_number_by_scaled_time(&self.sub_segments, scaled);
        if num == u64::MAX { None } else { Some(num) }
    }
}

impl SegmentBaseView for SegmentBaseData {
    fn sub_segments(&self) -> &[SegmentEntry] {
        &self.sub_segments
    }

    fn sequence_number(&self) -> u64 {
        self.sequence_number
    }
}

/// Concrete representation implementing [`RepresentationView`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RepresentationData {
    pub playlist: PlaylistData,
    pub period_start: VlcTick,
    pub timescale: Timescale,
    pub segment_template: Option<SegmentTemplateData>,
    pub segment_list: Option<SegmentListData>,
    pub segment_base: Option<SegmentBaseData>,
}

impl RepresentationView for RepresentationData {
    fn playlist(&self) -> &dyn PlaylistView {
        &self.playlist
    }

    fn period_start(&self) -> VlcTick {
        self.period_start
    }

    fn inherit_timescale(&self) -> Timescale {
        self.timescale
    }

    fn inherit_segment_profile(&self) -> Option<&dyn SegmentProfileView> {
        if let Some(t) = &self.segment_template {
            Some(t)
        } else if let Some(l) = &self.segment_list {
            Some(l)
        } else if let Some(b) = &self.segment_base {
            Some(b)
        } else {
            None
        }
    }

    fn inherit_segment_list(&self) -> Option<&dyn SegmentListView> {
        self.segment_list.as_ref().map(|l| l as &dyn SegmentListView)
    }

    fn inherit_segment_base(&self) -> Option<&dyn SegmentBaseView> {
        self.segment_base.as_ref().map(|b| b as &dyn SegmentBaseView)
    }

    fn inherit_segment_template(&self) -> Option<&dyn SegmentTemplateView> {
        self.segment_template
            .as_ref()
            .map(|t| t as &dyn SegmentTemplateView)
    }
}

/// Trait corresponding to `adaptive::logic::AbstractBufferingLogic`.
pub trait BufferingLogic {
    fn get_start_segment_number(&self, rep: &dyn RepresentationView) -> u64;
    fn get_min_buffering(&self, playlist: &dyn PlaylistView) -> VlcTick;
    fn get_max_buffering(&self, playlist: &dyn PlaylistView) -> VlcTick;
    fn get_live_delay(&self, playlist: &dyn PlaylistView) -> VlcTick;
    fn get_stable_buffering(&self, playlist: &dyn PlaylistView) -> VlcTick;
    fn set_user_min_buffering(&mut self, v: VlcTick);
    fn set_user_max_buffering(&mut self, v: VlcTick);
    fn set_user_live_delay(&mut self, v: VlcTick);
    fn set_low_delay(&mut self, b: bool);
}

/// Base state and constants for `adaptive::logic::AbstractBufferingLogic`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AbstractBufferingLogic {
    pub user_min_buffering: VlcTick,
    pub user_max_buffering: VlcTick,
    pub user_live_delay: VlcTick,
    pub user_low_latency: Option<bool>,
}

impl AbstractBufferingLogic {
    pub const BUFFERING_LOWEST_LIMIT: VlcTick = vlc_tick_from_sec(2);
    pub const DEFAULT_MIN_BUFFERING: VlcTick = vlc_tick_from_sec(6);
    pub const DEFAULT_MAX_BUFFERING: VlcTick = vlc_tick_from_sec(30);
    pub const DEFAULT_LIVE_BUFFERING: VlcTick = vlc_tick_from_sec(15);

    pub const fn new() -> Self {
        Self {
            user_min_buffering: 0,
            user_max_buffering: 0,
            user_live_delay: 0,
            user_low_latency: None,
        }
    }

    pub fn set_low_delay(&mut self, b: bool) {
        self.user_low_latency = Some(b);
    }

    pub fn set_user_min_buffering(&mut self, v: VlcTick) {
        self.user_min_buffering = v;
    }

    pub fn set_user_max_buffering(&mut self, v: VlcTick) {
        self.user_max_buffering = v;
    }

    pub fn set_user_live_delay(&mut self, v: VlcTick) {
        self.user_live_delay = v;
    }
}

/// Default adaptive buffering logic (`adaptive::logic::DefaultBufferingLogic`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DefaultBufferingLogic {
    pub base: AbstractBufferingLogic,
}

impl DefaultBufferingLogic {
    // Try to never buffer up to really end; enforce no overlap for demuxers segments 3.0.0.
    pub const SAFETY_BUFFERING_EDGE_OFFSET: u32 = 1;
    pub const SAFETY_EXPURGING_OFFSET: u32 = 2;

    pub const fn new() -> Self {
        Self {
            base: AbstractBufferingLogic::new(),
        }
    }

    pub fn set_low_delay(&mut self, b: bool) {
        self.base.set_low_delay(b);
    }

    pub fn set_user_min_buffering(&mut self, v: VlcTick) {
        self.base.set_user_min_buffering(v);
    }

    pub fn set_user_max_buffering(&mut self, v: VlcTick) {
        self.base.set_user_max_buffering(v);
    }

    pub fn set_user_live_delay(&mut self, v: VlcTick) {
        self.base.set_user_live_delay(v);
    }

    pub fn get_start_segment_number(&self, rep: &dyn RepresentationView) -> u64 {
        if rep.playlist().is_live() {
            return self.get_live_start_segment_number(rep);
        }

        let Some(profile) = rep.inherit_segment_profile() else {
            return 0;
        };
        let mut num = profile.start_segment_number();
        let offset = rep.playlist().presentation_start_offset();
        if offset > 0 {
            if let Some((start_time, _duration)) =
                profile.playback_time_duration_by_segment_number(num)
            {
                if let Some(found) = profile.segment_number_by_time(start_time + offset) {
                    num = found;
                }
            }
        }
        num
    }

    pub fn get_min_buffering(&self, p: &dyn PlaylistView) -> VlcTick {
        if self.is_low_latency(p) {
            return AbstractBufferingLogic::BUFFERING_LOWEST_LIMIT;
        }

        let mut buffering = if self.base.user_min_buffering != 0 {
            self.base.user_min_buffering
        } else {
            AbstractBufferingLogic::DEFAULT_MIN_BUFFERING
        };
        let playlist_min = p.min_buffering();
        if playlist_min != 0 {
            buffering = buffering.max(playlist_min);
        }
        buffering.max(AbstractBufferingLogic::BUFFERING_LOWEST_LIMIT)
    }

    pub fn get_max_buffering(&self, p: &dyn PlaylistView) -> VlcTick {
        if self.is_low_latency(p) {
            return self.get_min_buffering(p);
        }

        let mut buffering = if self.base.user_max_buffering != 0 {
            self.base.user_max_buffering
        } else {
            AbstractBufferingLogic::DEFAULT_MAX_BUFFERING
        };
        if p.is_live() {
            buffering = buffering.min(self.get_live_delay(p));
        }
        let playlist_max = p.max_buffering();
        if playlist_max != 0 {
            buffering = buffering.min(playlist_max);
        }
        buffering.max(self.get_min_buffering(p))
    }

    pub fn get_live_delay(&self, p: &dyn PlaylistView) -> VlcTick {
        if self.is_low_latency(p) {
            return self.get_min_buffering(p);
        }
        let mut delay = if self.base.user_live_delay != 0 {
            self.base.user_live_delay
        } else {
            AbstractBufferingLogic::DEFAULT_LIVE_BUFFERING
        };
        if p.suggested_presentation_delay() != 0 {
            delay = p.suggested_presentation_delay();
        } else if p.presentation_start_offset() != 0 {
            delay = p.presentation_start_offset();
        }
        if p.time_shift_buffer_depth() != 0 {
            delay = delay.min(p.time_shift_buffer_depth());
        }
        delay.max(self.get_min_buffering(p))
    }

    pub fn get_stable_buffering(&self, p: &dyn PlaylistView) -> VlcTick {
        let min = self.get_min_buffering(p);
        if self.is_low_latency(p) {
            return min;
        }
        if p.is_live() {
            return min.max(self.get_live_delay(p) * 6 / 10);
        }
        let max = self.get_max_buffering(p);
        (min * 2).min(max)
    }

    pub fn get_buffering_offset(&self, p: &dyn PlaylistView) -> VlcTick {
        if p.is_live() {
            self.get_live_delay(p)
        } else {
            self.get_max_buffering(p)
        }
    }

    pub fn is_low_latency(&self, p: &dyn PlaylistView) -> bool {
        self.base
            .user_low_latency
            .unwrap_or_else(|| p.is_low_latency())
    }

    pub fn get_live_start_segment_number(&self, rep: &dyn RepresentationView) -> u64 {
        let now_sec = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        self.get_live_start_segment_number_at(rep, now_sec)
    }

    /// Deterministic variant of [`Self::get_live_start_segment_number`] accepting explicit
    /// Unix wall-clock seconds (`now_sec`) in place of `time(nullptr)`.
    pub fn get_live_start_segment_number_at(
        &self,
        rep: &dyn RepresentationView,
        now_sec: i64,
    ) -> u64 {
        let playlist = rep.playlist();

        // Get buffering offset min <= max <= live delay.
        let i_buffering = self.get_buffering_offset(playlist);

        let segment_list = rep.inherit_segment_list();
        let segment_base = rep.inherit_segment_base();
        let media_segment_template = rep.inherit_segment_template();

        let timeline = if let Some(tmpl) = media_segment_template {
            tmpl.inherit_segment_timeline()
        } else if let Some(list) = segment_list {
            list.inherit_segment_timeline()
        } else {
            None
        };

        if let Some(timeline) = timeline {
            let timescale = timeline.inherit_timescale();

            let mut safe_min_element_number = timeline.min_element_number();
            let mut safe_max_element_number = timeline.max_element_number();
            for _ in 0..Self::SAFETY_BUFFERING_EDGE_OFFSET {
                if safe_min_element_number == safe_max_element_number {
                    break;
                }
                safe_max_element_number -= 1;
            }

            let Some((mut safe_edge_time, duration)) =
                timeline.scaled_playback_time_duration_by_segment_number(safe_max_element_number)
            else {
                return 0;
            };
            safe_edge_time += duration - 1;

            for _ in 0..Self::SAFETY_EXPURGING_OFFSET {
                if safe_min_element_number.saturating_add(1) >= safe_max_element_number {
                    break;
                }
                safe_min_element_number += 1;
            }

            let Some((mut safe_start_time, _)) =
                timeline.scaled_playback_time_duration_by_segment_number(safe_min_element_number)
            else {
                return 0;
            };

            if playlist.time_shift_buffer_depth() != 0 {
                let Some((mut edge_time, edge_duration)) = timeline
                    .scaled_playback_time_duration_by_segment_number(
                        timeline.max_element_number(),
                    )
                else {
                    return 0;
                };
                edge_time += edge_duration - 1;
                let timeshift_depth = timescale.to_scaled(playlist.time_shift_buffer_depth());
                if safe_start_time + timeshift_depth < edge_time {
                    safe_start_time = edge_time - timeshift_depth;
                    safe_min_element_number =
                        timeline.element_number_by_scaled_playback_time(safe_start_time);
                }
            }
            debug_assert!(safe_start_time <= safe_edge_time);

            let scaled_buffering = timescale.to_scaled(i_buffering);
            let start_time = if safe_edge_time - safe_start_time > scaled_buffering {
                safe_edge_time - scaled_buffering
            } else {
                safe_start_time
            };

            let start = timeline.element_number_by_scaled_playback_time(start_time);
            debug_assert!(start >= timeline.min_element_number());
            debug_assert!(start >= safe_min_element_number);
            debug_assert!(start <= timeline.max_element_number());
            debug_assert!(start <= safe_max_element_number);

            return start;
        } else if let Some(media_segment_template) = media_segment_template {
            // Compute current time and timeshiftdepth based.
            let scaled_duration = media_segment_template.inherit_duration();
            if scaled_duration != 0 {
                // Compute playback offset and effective finished segment from wall time.
                let now = vlc_tick_from_sec(now_sec);
                let mut playback_time = now - i_buffering;
                let mut min_avail_time = playlist.availability_start_time() + rep.period_start();
                let start_number = media_segment_template.inherit_start_number();
                let timescale = media_segment_template.inherit_timescale();
                if !timescale.is_valid() {
                    return start_number;
                }
                let duration = timescale.to_time(scaled_duration);
                if duration == 0 {
                    return start_number;
                }

                // Restrict to DVR window.
                if playlist.time_shift_buffer_depth() != 0 {
                    let mut elapsed = now - min_avail_time;
                    elapsed -= elapsed % duration; // align to last segment
                    let aligned_now = min_avail_time + elapsed;
                    if playlist.time_shift_buffer_depth() < elapsed {
                        min_avail_time = aligned_now - playlist.time_shift_buffer_depth();
                    }

                    if playback_time < min_avail_time {
                        playback_time = min_avail_time;
                    }
                }
                // Get completed segment containing the time ref.
                let mut start = media_segment_template.live_template_number(playback_time, true);
                if start < start_number {
                    start = start_number;
                }

                // Matches upstream C++ expression `playbacktime - minavailtime / duration` precedence.
                let max_safety_offset = playback_time.wrapping_sub(min_avail_time / duration) as u64;
                let safety_offset =
                    (Self::SAFETY_BUFFERING_EDGE_OFFSET as u64).min(max_safety_offset);
                if start_number.saturating_add(safety_offset) <= start {
                    start -= safety_offset;
                } else {
                    start = start_number;
                }

                return start;
            }
        } else if let Some(segment_list) = segment_list.filter(|l| !l.segments().is_empty()) {
            let timescale = segment_list.inherit_timescale();
            let list = segment_list.segments();
            let Some(back) = list.last() else {
                return u64::MAX;
            };

            // Working around HLS discontinuities by using durations.
            let total_list_duration: STime = list.iter().map(|s| s.duration).sum();

            // Apply timeshift restrictions.
            let available_duration = if playlist.time_shift_buffer_depth() != 0 {
                total_list_duration.min(timescale.to_scaled(playlist.time_shift_buffer_depth()))
            } else {
                total_list_duration
            };

            let mut available_list_start_number = list[0].sequence_number;
            if total_list_duration != available_duration {
                let mut offset = total_list_duration - available_duration;
                for seg in list {
                    available_list_start_number = seg.sequence_number;
                    if offset < seg.duration {
                        break;
                    }
                    offset -= seg.duration;
                }
            }

            let safe_edge_number = back.sequence_number.saturating_sub(
                ((list.len() - 1) as u64).min(Self::SAFETY_BUFFERING_EDGE_OFFSET as u64),
            );
            let mut safe_start_number = available_list_start_number;

            for _ in 0..Self::SAFETY_EXPURGING_OFFSET {
                if safe_start_number.saturating_add(1) >= safe_edge_number {
                    break;
                }
                safe_start_number += 1;
            }

            let mut max_bufferizable: STime = 0;
            let mut safe_edge_duration: STime = 0;
            for seg in list {
                if seg.sequence_number < safe_start_number {
                    continue;
                }
                if seg.sequence_number <= safe_edge_number {
                    max_bufferizable += seg.duration;
                } else {
                    safe_edge_duration += seg.duration;
                }
            }

            let to_buffer = max_bufferizable.min(timescale.to_scaled(i_buffering));
            let mut skip_duration = total_list_duration - safe_edge_duration - to_buffer;
            let mut start = safe_start_number;
            for seg in list {
                start = seg.sequence_number;
                if seg.duration > skip_duration {
                    break;
                }
                skip_duration -= seg.duration;
            }

            return start;
        } else if let Some(segment_base) = segment_base {
            let list = segment_base.sub_segments();
            if !list.is_empty() {
                return segment_base.sequence_number();
            }

            let timescale = rep.inherit_timescale();
            if !timescale.is_valid() {
                return u64::MAX;
            }
            let Some(back) = list.last() else {
                return u64::MAX;
            };
            let buffering_start =
                back.start_time + back.duration - timescale.to_scaled(i_buffering);

            let mut start = find_segment_number_by_scaled_time(list, buffering_start);
            if start == u64::MAX {
                return list.first().map_or(u64::MAX, |s| s.sequence_number);
            }

            let edge_offset = Self::SAFETY_BUFFERING_EDGE_OFFSET as u64;
            if segment_base.sequence_number().saturating_add(edge_offset) <= start {
                start -= edge_offset;
            } else {
                start = segment_base.sequence_number();
            }

            return start;
        }

        u64::MAX
    }
}

impl BufferingLogic for DefaultBufferingLogic {
    fn get_start_segment_number(&self, rep: &dyn RepresentationView) -> u64 {
        DefaultBufferingLogic::get_start_segment_number(self, rep)
    }

    fn get_min_buffering(&self, playlist: &dyn PlaylistView) -> VlcTick {
        DefaultBufferingLogic::get_min_buffering(self, playlist)
    }

    fn get_max_buffering(&self, playlist: &dyn PlaylistView) -> VlcTick {
        DefaultBufferingLogic::get_max_buffering(self, playlist)
    }

    fn get_live_delay(&self, playlist: &dyn PlaylistView) -> VlcTick {
        DefaultBufferingLogic::get_live_delay(self, playlist)
    }

    fn get_stable_buffering(&self, playlist: &dyn PlaylistView) -> VlcTick {
        DefaultBufferingLogic::get_stable_buffering(self, playlist)
    }

    fn set_user_min_buffering(&mut self, v: VlcTick) {
        DefaultBufferingLogic::set_user_min_buffering(self, v);
    }

    fn set_user_max_buffering(&mut self, v: VlcTick) {
        DefaultBufferingLogic::set_user_max_buffering(self, v);
    }

    fn set_user_live_delay(&mut self, v: VlcTick) {
        DefaultBufferingLogic::set_user_live_delay(self, v);
    }

    fn set_low_delay(&mut self, b: bool) {
        DefaultBufferingLogic::set_low_delay(self, b);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_buffering_bounds_match_upstream() {
        assert_eq!(
            AbstractBufferingLogic::BUFFERING_LOWEST_LIMIT,
            vlc_tick_from_sec(2)
        );
        assert_eq!(
            AbstractBufferingLogic::DEFAULT_MIN_BUFFERING,
            vlc_tick_from_sec(6)
        );
        assert_eq!(
            AbstractBufferingLogic::DEFAULT_MAX_BUFFERING,
            vlc_tick_from_sec(30)
        );
        assert_eq!(
            AbstractBufferingLogic::DEFAULT_LIVE_BUFFERING,
            vlc_tick_from_sec(15)
        );

        let mut logic = DefaultBufferingLogic::new();
        let vod = PlaylistData::default();
        assert_eq!(logic.get_min_buffering(&vod), vlc_tick_from_sec(6));
        assert_eq!(logic.get_max_buffering(&vod), vlc_tick_from_sec(30));
        assert_eq!(logic.get_stable_buffering(&vod), vlc_tick_from_sec(12));

        let live = PlaylistData {
            live: true,
            suggested_presentation_delay: vlc_tick_from_sec(20),
            time_shift_buffer_depth: vlc_tick_from_sec(10),
            ..PlaylistData::default()
        };
        // Live delay clamped by timeShiftBufferDepth=10s, min=6s -> 10s.
        assert_eq!(logic.get_live_delay(&live), vlc_tick_from_sec(10));
        assert_eq!(logic.get_max_buffering(&live), vlc_tick_from_sec(10));
        // 10s * 6 / 10 = 6s == min.
        assert_eq!(logic.get_stable_buffering(&live), vlc_tick_from_sec(6));

        logic.set_low_delay(true);
        assert_eq!(logic.get_min_buffering(&live), vlc_tick_from_sec(2));
        assert_eq!(logic.get_max_buffering(&live), vlc_tick_from_sec(2));
        assert_eq!(logic.get_live_delay(&live), vlc_tick_from_sec(2));
        assert_eq!(logic.get_stable_buffering(&live), vlc_tick_from_sec(2));
    }

    #[test]
    fn vod_start_segment_applies_presentation_start_offset() {
        let logic = DefaultBufferingLogic::new();
        let mut rep = RepresentationData {
            playlist: PlaylistData {
                presentation_start_offset: vlc_tick_from_sec(8),
                ..PlaylistData::default()
            },
            timescale: Timescale::new(1000),
            segment_template: Some(SegmentTemplateData {
                timescale: Timescale::new(1000),
                duration: 2000,
                start_number: 1,
                ..SegmentTemplateData::default()
            }),
            ..RepresentationData::default()
        };
        // 8s into 2s segments starting at 1 -> segment 5.
        assert_eq!(logic.get_start_segment_number(&rep), 5);

        rep.playlist.presentation_start_offset = 0;
        assert_eq!(logic.get_start_segment_number(&rep), 1);
    }

    #[test]
    fn live_start_segment_with_segment_timeline() {
        let logic = DefaultBufferingLogic::new();
        let mut tl = SegmentTimelineData::new(Timescale::new(1000));
        // Segments 100..=119, each 2s (2000ms), total 40s.
        tl.add_element(100, 2000, 19, 0);

        let rep = RepresentationData {
            playlist: PlaylistData {
                live: true,
                suggested_presentation_delay: vlc_tick_from_sec(10),
                time_shift_buffer_depth: vlc_tick_from_sec(30),
                ..PlaylistData::default()
            },
            segment_template: Some(SegmentTemplateData {
                timescale: Timescale::new(1000),
                timeline: Some(tl),
                ..SegmentTemplateData::default()
            }),
            ..RepresentationData::default()
        };

        // safeMax = 118 (edge offset 1), safeEdgeTime = 19*2000 - 1 = 37999.
        // safeMin = 102 (expurge 2), timeshift 30s from edge(39999) -> 9999 -> seg 104.
        // start_time = 37999 - 10000 = 27999 -> seg 100 + 27999/2000 = 113.
        assert_eq!(logic.get_start_segment_number(&rep), 113);
    }

    #[test]
    fn live_start_segment_with_segment_template_wall_clock() {
        let logic = DefaultBufferingLogic::new();
        let rep = RepresentationData {
            playlist: PlaylistData {
                live: true,
                availability_start_time: vlc_tick_from_sec(1_000),
                time_shift_buffer_depth: vlc_tick_from_sec(60),
                suggested_presentation_delay: vlc_tick_from_sec(10),
                ..PlaylistData::default()
            },
            period_start: 0,
            segment_template: Some(SegmentTemplateData {
                timescale: Timescale::new(1),
                duration: 2,
                start_number: 1,
                availability_time_offset: vlc_tick_from_sec(1_000),
                timeline: None,
            }),
            ..RepresentationData::default()
        };

        // now = 1100s -> playback_time = 1090s (90s after availability_start_time).
        // live_template_number(90s / 2s) = 1 + 45 = 46, minus SAFETY_BUFFERING_EDGE_OFFSET (1) = 45.
        assert_eq!(logic.get_live_start_segment_number_at(&rep, 1_100), 45);
    }

    #[test]
    fn live_start_segment_with_segment_list_and_segment_base() {
        let logic = DefaultBufferingLogic::new();
        let segments: Vec<SegmentEntry> = (1..=10)
            .map(|i| SegmentEntry {
                sequence_number: i,
                start_time: (i as STime - 1) * 2000,
                duration: 2000,
            })
            .collect();

        let list_rep = RepresentationData {
            playlist: PlaylistData {
                live: true,
                suggested_presentation_delay: vlc_tick_from_sec(6),
                ..PlaylistData::default()
            },
            segment_list: Some(SegmentListData {
                timescale: Timescale::new(1000),
                segments: segments.clone(),
                timeline: None,
            }),
            ..RepresentationData::default()
        };
        // total=20s, safe_edge=9 (2s edge), max_bufferizable=7*2s=14s (segs 3..=9),
        // to_buffer=6s, skip=20-2-6=12s -> skips segs 1..=6 (12s), lands on 7.
        assert_eq!(logic.get_start_segment_number(&list_rep), 7);

        let base_rep = RepresentationData {
            playlist: PlaylistData {
                live: true,
                ..PlaylistData::default()
            },
            timescale: Timescale::new(1000),
            segment_base: Some(SegmentBaseData {
                timescale: Timescale::new(1000),
                sequence_number: 42,
                sub_segments: segments,
            }),
            ..RepresentationData::default()
        };
        assert_eq!(logic.get_start_segment_number(&base_rep), 42);
    }
}
