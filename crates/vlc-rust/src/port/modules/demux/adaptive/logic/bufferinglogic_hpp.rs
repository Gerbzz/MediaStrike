//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/logic/BufferingLogic.hpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/demux/adaptive/logic/BufferingLogic.hpp`
//! - Copyright (C) 2014 - 2020 VideoLabs, VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Provides the [`AbstractBufferingLogic`] interface, [`BufferingLogicState`] configuration
//! fields, and [`DefaultBufferingLogic`] implementation for adaptive streaming (DASH/HLS/Smooth)
//! buffering targets, live edge delay calculations, and initial segment selection.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Lowest allowed buffering threshold (2 seconds).
pub const BUFFERING_LOWEST_LIMIT: VlcTick = vlc_tick_from_sec(2);
/// Default minimum buffering target (6 seconds).
pub const DEFAULT_MIN_BUFFERING: VlcTick = vlc_tick_from_sec(6);
/// Default maximum buffering target (30 seconds).
pub const DEFAULT_MAX_BUFFERING: VlcTick = vlc_tick_from_sec(30);
/// Default live presentation delay (15 seconds).
pub const DEFAULT_LIVE_BUFFERING: VlcTick = vlc_tick_from_sec(15);

/// Number of segments kept as a safety margin behind the live edge.
pub const SAFETY_BUFFERING_EDGE_OFFSET: u32 = 1;
/// Number of segments skipped at the DVR expunging boundary.
pub const SAFETY_EXPURGING_OFFSET: u32 = 2;

/// Rational media timescale matching `adaptive::Timescale`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Timescale {
    pub scale: u64,
}

impl Timescale {
    pub const fn new(scale: u64) -> Self {
        Self { scale }
    }

    pub const fn is_valid(self) -> bool {
        self.scale > 0
    }

    /// Converts a VLC tick duration into scaled units (`t * scale / CLOCK_FREQ`).
    pub const fn to_scaled(self, time: VlcTick) -> i64 {
        ((time as i128).saturating_mul(self.scale as i128) / (CLOCK_FREQ as i128)) as i64
    }

    /// Converts scaled units into a VLC tick duration (`scaled * CLOCK_FREQ / scale`).
    pub const fn to_time(self, scaled: i64) -> VlcTick {
        if self.scale == 0 {
            0
        } else {
            ((scaled as i128).saturating_mul(CLOCK_FREQ as i128) / (self.scale as i128)) as VlcTick
        }
    }
}

/// Segment descriptor used by `SegmentList` and `SegmentBase` start-number calculations.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentInfo {
    pub sequence_number: u64,
    pub start_time: i64,
    pub duration: i64,
}

/// Timeline entry representing `(start_time, duration)` for a sequence number.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TimelineElement {
    pub number: u64,
    pub start_time: i64,
    pub duration: i64,
}

/// Self-contained representation of `adaptive::playlist::SegmentTimeline`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentTimeline {
    pub timescale: Timescale,
    pub elements: Vec<TimelineElement>,
}

impl SegmentTimeline {
    pub fn min_element_number(&self) -> u64 {
        self.elements.first().map_or(0, |e| e.number)
    }

    pub fn max_element_number(&self) -> u64 {
        self.elements.last().map_or(0, |e| e.number)
    }

    pub fn get_scaled_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(i64, i64)> {
        self.elements
            .iter()
            .find(|e| e.number == number)
            .map(|e| (e.start_time, e.duration))
    }

    pub fn get_element_number_by_scaled_playback_time(&self, scaled_time: i64) -> u64 {
        if self.elements.is_empty() {
            return 0;
        }
        let mut chosen = self.elements[0].number;
        for elem in &self.elements {
            if elem.start_time <= scaled_time {
                chosen = elem.number;
            } else {
                break;
            }
        }
        chosen
    }
}

/// Self-contained representation of `adaptive::playlist::SegmentTemplate`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentTemplate {
    pub timescale: Timescale,
    pub duration: i64,
    pub start_number: u64,
    pub availability_start_time: VlcTick,
    pub period_start: VlcTick,
    pub timeline: Option<SegmentTimeline>,
}

impl SegmentTemplate {
    pub fn get_live_template_number(&self, playback_time: VlcTick) -> u64 {
        let seg_duration = self.timescale.to_time(self.duration);
        if seg_duration <= 0 {
            return self.start_number;
        }
        let origin = self.availability_start_time.saturating_add(self.period_start);
        if playback_time <= origin {
            return self.start_number;
        }
        let elapsed_segments = (playback_time - origin) / seg_duration;
        self.start_number.saturating_add(elapsed_segments as u64)
    }
}

/// Self-contained representation of `adaptive::playlist::SegmentList`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentList {
    pub timescale: Timescale,
    pub segments: Vec<SegmentInfo>,
    pub timeline: Option<SegmentTimeline>,
}

/// Self-contained representation of `adaptive::playlist::SegmentBase`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentBase {
    pub sequence_number: u64,
    pub sub_segments: Vec<SegmentInfo>,
}

impl SegmentBase {
    pub fn find_segment_number_by_scaled_time(list: &[SegmentInfo], scaled_time: i64) -> u64 {
        for seg in list {
            if seg.start_time.saturating_add(seg.duration) > scaled_time {
                return seg.sequence_number;
            }
        }
        u64::MAX
    }
}

/// Self-contained representation of `adaptive::playlist::AbstractSegmentBaseType` profile.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentProfile {
    pub start_segment_number: u64,
    pub segments: Vec<SegmentInfo>,
}

impl SegmentProfile {
    pub fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)> {
        self.segments
            .iter()
            .find(|s| s.sequence_number == number)
            .map(|s| (s.start_time, s.duration))
    }

    pub fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        self.segments
            .iter()
            .find(|s| s.start_time.saturating_add(s.duration) > time)
            .or_else(|| self.segments.last())
            .map(|s| s.sequence_number)
    }
}

/// Forward-declared playlist model corresponding to `adaptive::playlist::BasePlaylist`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BasePlaylist {
    pub is_live: bool,
    pub low_latency: bool,
    pub min_buffering: VlcTick,
    pub max_buffering: VlcTick,
    pub suggested_presentation_delay: VlcTick,
    pub presentation_start_offset: VlcTick,
    pub time_shift_buffer_depth: VlcTick,
    pub availability_start_time: VlcTick,
    /// Optional wall-clock override (VLC ticks since Unix epoch) for deterministic evaluation.
    pub current_time: Option<VlcTick>,
}

impl BasePlaylist {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_live(&self) -> bool {
        self.is_live
    }

    pub fn is_low_latency(&self) -> bool {
        self.low_latency
    }

    pub fn get_min_buffering(&self) -> VlcTick {
        self.min_buffering
    }

    pub fn get_max_buffering(&self) -> VlcTick {
        self.max_buffering
    }
}

/// Forward-declared representation model corresponding to `adaptive::playlist::BaseRepresentation`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BaseRepresentation {
    pub playlist: BasePlaylist,
    pub period_start: VlcTick,
    pub timescale: Timescale,
    pub segment_profile: Option<SegmentProfile>,
    pub segment_template: Option<SegmentTemplate>,
    pub segment_list: Option<SegmentList>,
    pub segment_base: Option<SegmentBase>,
}

impl BaseRepresentation {
    pub fn new(playlist: BasePlaylist) -> Self {
        Self {
            playlist,
            ..Self::default()
        }
    }

    pub fn get_playlist(&self) -> &BasePlaylist {
        &self.playlist
    }
}

/// Protected configuration state held by `adaptive::logic::AbstractBufferingLogic`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct BufferingLogicState {
    pub user_min_buffering: VlcTick,
    pub user_max_buffering: VlcTick,
    pub user_live_delay: VlcTick,
    pub user_low_latency: Option<bool>,
}

impl BufferingLogicState {
    pub const fn new() -> Self {
        Self {
            user_min_buffering: 0,
            user_max_buffering: 0,
            user_live_delay: 0,
            user_low_latency: None,
        }
    }

    pub fn set_user_min_buffering(&mut self, value: VlcTick) {
        self.user_min_buffering = value;
    }

    pub fn set_user_max_buffering(&mut self, value: VlcTick) {
        self.user_max_buffering = value;
    }

    pub fn set_user_live_delay(&mut self, value: VlcTick) {
        self.user_live_delay = value;
    }

    pub fn set_low_delay(&mut self, low_delay: bool) {
        self.user_low_latency = Some(low_delay);
    }
}

/// Abstract buffering policy interface corresponding to `adaptive::logic::AbstractBufferingLogic`.
pub trait AbstractBufferingLogic {
    fn get_start_segment_number(&self, rep: &BaseRepresentation) -> u64;
    fn get_min_buffering(&self, playlist: &BasePlaylist) -> VlcTick;
    fn get_max_buffering(&self, playlist: &BasePlaylist) -> VlcTick;
    fn get_live_delay(&self, playlist: &BasePlaylist) -> VlcTick;
    fn get_stable_buffering(&self, playlist: &BasePlaylist) -> VlcTick;

    fn set_user_min_buffering(&mut self, value: VlcTick);
    fn set_user_max_buffering(&mut self, value: VlcTick);
    fn set_user_live_delay(&mut self, value: VlcTick);
    fn set_low_delay(&mut self, low_delay: bool);
}

/// Default adaptive buffering logic corresponding to `adaptive::logic::DefaultBufferingLogic`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DefaultBufferingLogic {
    pub state: BufferingLogicState,
}

impl DefaultBufferingLogic {
    pub const BUFFERING_LOWEST_LIMIT: VlcTick = BUFFERING_LOWEST_LIMIT;
    pub const DEFAULT_MIN_BUFFERING: VlcTick = DEFAULT_MIN_BUFFERING;
    pub const DEFAULT_MAX_BUFFERING: VlcTick = DEFAULT_MAX_BUFFERING;
    pub const DEFAULT_LIVE_BUFFERING: VlcTick = DEFAULT_LIVE_BUFFERING;
    pub const SAFETY_BUFFERING_EDGE_OFFSET: u32 = SAFETY_BUFFERING_EDGE_OFFSET;
    pub const SAFETY_EXPURGING_OFFSET: u32 = SAFETY_EXPURGING_OFFSET;

    pub const fn new() -> Self {
        Self {
            state: BufferingLogicState::new(),
        }
    }

    /// Returns the active buffering offset (`getLiveDelay` when live, `getMaxBuffering` otherwise).
    pub fn get_buffering_offset(&self, playlist: &BasePlaylist) -> VlcTick {
        if playlist.is_live() {
            self.get_live_delay(playlist)
        } else {
            self.get_max_buffering(playlist)
        }
    }

    /// Returns whether low-latency mode is active for `playlist`.
    pub fn is_low_latency(&self, playlist: &BasePlaylist) -> bool {
        self.state
            .user_low_latency
            .unwrap_or_else(|| playlist.is_low_latency())
    }

    /// Computes the starting segment number for a live representation.
    pub fn get_live_start_segment_number(&self, rep: &BaseRepresentation) -> u64 {
        let playlist = rep.get_playlist();
        let i_buffering = self.get_buffering_offset(playlist);

        let timeline = rep
            .segment_template
            .as_ref()
            .and_then(|t| t.timeline.as_ref())
            .or_else(|| rep.segment_list.as_ref().and_then(|l| l.timeline.as_ref()));

        if let Some(timeline) = timeline {
            return Self::live_start_from_timeline(timeline, playlist, i_buffering);
        }

        if let Some(template) = rep.segment_template.as_ref() {
            if template.duration > 0 {
                return Self::live_start_from_template(template, rep, playlist, i_buffering);
            }
        }

        if let Some(segment_list) = rep.segment_list.as_ref() {
            if !segment_list.segments.is_empty() {
                return Self::live_start_from_list(segment_list, playlist, i_buffering);
            }
        }

        if let Some(segment_base) = rep.segment_base.as_ref() {
            return Self::live_start_from_base(segment_base, rep, i_buffering);
        }

        u64::MAX
    }

    fn live_start_from_timeline(
        timeline: &SegmentTimeline,
        playlist: &BasePlaylist,
        i_buffering: VlcTick,
    ) -> u64 {
        let timescale = timeline.timescale;
        let min_elem = timeline.min_element_number();
        let max_elem = timeline.max_element_number();

        let mut safe_min = min_elem;
        let mut safe_max = max_elem;

        for _ in 0..Self::SAFETY_BUFFERING_EDGE_OFFSET {
            if safe_min == safe_max {
                break;
            }
            safe_max = safe_max.saturating_sub(1);
        }

        let Some((edge_start, edge_dur)) =
            timeline.get_scaled_playback_time_duration_by_segment_number(safe_max)
        else {
            return 0;
        };
        let safe_edge_time = edge_start.saturating_add(edge_dur.saturating_sub(1));

        for _ in 0..Self::SAFETY_EXPURGING_OFFSET {
            if safe_min.saturating_add(1) >= safe_max {
                break;
            }
            safe_min = safe_min.saturating_add(1);
        }

        let Some((mut safe_start_time, _)) =
            timeline.get_scaled_playback_time_duration_by_segment_number(safe_min)
        else {
            return 0;
        };

        if playlist.time_shift_buffer_depth > 0 {
            let Some((max_start, max_dur)) =
                timeline.get_scaled_playback_time_duration_by_segment_number(max_elem)
            else {
                return 0;
            };
            let edge_time = max_start.saturating_add(max_dur.saturating_sub(1));
            let timeshift_depth = timescale.to_scaled(playlist.time_shift_buffer_depth);
            if safe_start_time.saturating_add(timeshift_depth) < edge_time {
                safe_start_time = edge_time.saturating_sub(timeshift_depth);
                safe_min = timeline.get_element_number_by_scaled_playback_time(safe_start_time);
            }
        }

        if safe_start_time > safe_edge_time {
            return safe_min.clamp(min_elem, max_elem);
        }

        let scaled_buffering = timescale.to_scaled(i_buffering);
        let start_time = if safe_edge_time.saturating_sub(safe_start_time) > scaled_buffering {
            safe_edge_time.saturating_sub(scaled_buffering)
        } else {
            safe_start_time
        };

        let start = timeline.get_element_number_by_scaled_playback_time(start_time);
        start.clamp(safe_min.max(min_elem), safe_max.min(max_elem))
    }

    fn live_start_from_template(
        template: &SegmentTemplate,
        rep: &BaseRepresentation,
        playlist: &BasePlaylist,
        i_buffering: VlcTick,
    ) -> u64 {
        let start_number = template.start_number;
        if !template.timescale.is_valid() {
            return start_number;
        }
        let duration = template.timescale.to_time(template.duration);
        if duration <= 0 {
            return start_number;
        }

        let now = playlist.current_time.unwrap_or_else(|| {
            let secs = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs() as i64);
            vlc_tick_from_sec(secs)
        });

        let mut playback_time = now.saturating_sub(i_buffering);
        let mut min_avail_time = playlist
            .availability_start_time
            .saturating_add(rep.period_start);

        if playlist.time_shift_buffer_depth > 0 {
            let mut elapsed = now.saturating_sub(min_avail_time);
            elapsed -= elapsed % duration;
            let aligned_now = min_avail_time.saturating_add(elapsed);
            if playlist.time_shift_buffer_depth < elapsed {
                min_avail_time = aligned_now.saturating_sub(playlist.time_shift_buffer_depth);
            }
            if playback_time < min_avail_time {
                playback_time = min_avail_time;
            }
        }

        let mut start = template.get_live_template_number(playback_time);
        if start < start_number {
            start = start_number;
        }

        let max_safety_offset =
            (playback_time.saturating_sub(min_avail_time).max(0) / duration) as u64;
        let safety_offset = (Self::SAFETY_BUFFERING_EDGE_OFFSET as u64).min(max_safety_offset);
        if start_number.saturating_add(safety_offset) <= start {
            start -= safety_offset;
        } else {
            start = start_number;
        }

        start
    }

    fn live_start_from_list(
        segment_list: &SegmentList,
        playlist: &BasePlaylist,
        i_buffering: VlcTick,
    ) -> u64 {
        let timescale = segment_list.timescale;
        let list = &segment_list.segments;
        let Some(back) = list.last() else {
            return u64::MAX;
        };
        let Some(front) = list.first() else {
            return u64::MAX;
        };

        let total_list_duration: i64 = list.iter().map(|s| s.duration).sum();

        let available_duration = if playlist.time_shift_buffer_depth > 0 {
            total_list_duration.min(timescale.to_scaled(playlist.time_shift_buffer_depth))
        } else {
            total_list_duration
        };

        let mut available_list_start_number = front.sequence_number;
        if total_list_duration != available_duration {
            let mut offset = total_list_duration.saturating_sub(available_duration);
            for seg in list {
                available_list_start_number = seg.sequence_number;
                if offset < seg.duration {
                    break;
                }
                offset -= seg.duration;
            }
        }

        let edge_backoff = ((list.len() - 1) as u64).min(Self::SAFETY_BUFFERING_EDGE_OFFSET as u64);
        let safe_edge_number = back.sequence_number.saturating_sub(edge_backoff);
        let mut safe_start_number = available_list_start_number;

        for _ in 0..Self::SAFETY_EXPURGING_OFFSET {
            if safe_start_number.saturating_add(1) >= safe_edge_number {
                break;
            }
            safe_start_number = safe_start_number.saturating_add(1);
        }

        let mut max_bufferizable: i64 = 0;
        let mut safe_edge_duration: i64 = 0;
        for seg in list {
            if seg.sequence_number < safe_start_number {
                continue;
            }
            if seg.sequence_number <= safe_edge_number {
                max_bufferizable = max_bufferizable.saturating_add(seg.duration);
            } else {
                safe_edge_duration = safe_edge_duration.saturating_add(seg.duration);
            }
        }

        let to_buffer = max_bufferizable.min(timescale.to_scaled(i_buffering));
        let mut skip_duration = total_list_duration
            .saturating_sub(safe_edge_duration)
            .saturating_sub(to_buffer);

        let mut start = safe_start_number;
        for seg in list {
            start = seg.sequence_number;
            if seg.duration > skip_duration {
                break;
            }
            skip_duration -= seg.duration;
        }

        start
    }

    fn live_start_from_base(
        segment_base: &SegmentBase,
        rep: &BaseRepresentation,
        i_buffering: VlcTick,
    ) -> u64 {
        let list = &segment_base.sub_segments;
        if list.is_empty() {
            return segment_base.sequence_number;
        }
        if !rep.timescale.is_valid() {
            return u64::MAX;
        }

        let back = &list[list.len() - 1];
        let buffering_start = back
            .start_time
            .saturating_add(back.duration)
            .saturating_sub(rep.timescale.to_scaled(i_buffering));

        let mut start = SegmentBase::find_segment_number_by_scaled_time(list, buffering_start);
        if start == u64::MAX {
            return list[0].sequence_number;
        }

        let edge_offset = Self::SAFETY_BUFFERING_EDGE_OFFSET as u64;
        if segment_base.sequence_number.saturating_add(edge_offset) <= start {
            start -= edge_offset;
        } else {
            start = segment_base.sequence_number;
        }

        start
    }
}

impl AbstractBufferingLogic for DefaultBufferingLogic {
    fn get_start_segment_number(&self, rep: &BaseRepresentation) -> u64 {
        if rep.get_playlist().is_live() {
            return self.get_live_start_segment_number(rep);
        }

        let Some(profile) = rep.segment_profile.as_ref() else {
            return 0;
        };
        let mut num = profile.start_segment_number;
        let offset = rep.get_playlist().presentation_start_offset;
        if offset > 0 {
            if let Some((start_time, _duration)) =
                profile.get_playback_time_duration_by_segment_number(num)
            {
                if let Some(found) = profile.get_segment_number_by_time(start_time + offset) {
                    num = found;
                }
            }
        }
        num
    }

    fn get_min_buffering(&self, playlist: &BasePlaylist) -> VlcTick {
        if self.is_low_latency(playlist) {
            return Self::BUFFERING_LOWEST_LIMIT;
        }

        let mut buffering = if self.state.user_min_buffering != 0 {
            self.state.user_min_buffering
        } else {
            Self::DEFAULT_MIN_BUFFERING
        };

        if playlist.get_min_buffering() != 0 {
            buffering = buffering.max(playlist.get_min_buffering());
        }

        buffering.max(Self::BUFFERING_LOWEST_LIMIT)
    }

    fn get_max_buffering(&self, playlist: &BasePlaylist) -> VlcTick {
        if self.is_low_latency(playlist) {
            return self.get_min_buffering(playlist);
        }

        let mut buffering = if self.state.user_max_buffering != 0 {
            self.state.user_max_buffering
        } else {
            Self::DEFAULT_MAX_BUFFERING
        };

        if playlist.is_live() {
            buffering = buffering.min(self.get_live_delay(playlist));
        }

        if playlist.get_max_buffering() != 0 {
            buffering = buffering.min(playlist.get_max_buffering());
        }

        buffering.max(self.get_min_buffering(playlist))
    }

    fn get_live_delay(&self, playlist: &BasePlaylist) -> VlcTick {
        if self.is_low_latency(playlist) {
            return self.get_min_buffering(playlist);
        }

        let mut delay = if self.state.user_live_delay != 0 {
            self.state.user_live_delay
        } else {
            Self::DEFAULT_LIVE_BUFFERING
        };

        if playlist.suggested_presentation_delay != 0 {
            delay = playlist.suggested_presentation_delay;
        } else if playlist.presentation_start_offset != 0 {
            delay = playlist.presentation_start_offset;
        }

        if playlist.time_shift_buffer_depth != 0 {
            delay = delay.min(playlist.time_shift_buffer_depth);
        }

        delay.max(self.get_min_buffering(playlist))
    }

    fn get_stable_buffering(&self, playlist: &BasePlaylist) -> VlcTick {
        let min = self.get_min_buffering(playlist);
        if self.is_low_latency(playlist) {
            return min;
        }
        if playlist.is_live() {
            return min.max(self.get_live_delay(playlist) * 6 / 10);
        }
        let max = self.get_max_buffering(playlist);
        (min * 2).min(max)
    }

    fn set_user_min_buffering(&mut self, value: VlcTick) {
        self.state.set_user_min_buffering(value);
    }

    fn set_user_max_buffering(&mut self, value: VlcTick) {
        self.state.set_user_max_buffering(value);
    }

    fn set_user_live_delay(&mut self, value: VlcTick) {
        self.state.set_user_live_delay(value);
    }

    fn set_low_delay(&mut self, low_delay: bool) {
        self.state.set_low_delay(low_delay);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_upstream_vlc() {
        assert_eq!(BUFFERING_LOWEST_LIMIT, vlc_tick_from_sec(2));
        assert_eq!(DEFAULT_MIN_BUFFERING, vlc_tick_from_sec(6));
        assert_eq!(DEFAULT_MAX_BUFFERING, vlc_tick_from_sec(30));
        assert_eq!(DEFAULT_LIVE_BUFFERING, vlc_tick_from_sec(15));
        assert_eq!(DefaultBufferingLogic::SAFETY_BUFFERING_EDGE_OFFSET, 1);
        assert_eq!(DefaultBufferingLogic::SAFETY_EXPURGING_OFFSET, 2);
    }

    #[test]
    fn vod_buffering_bounds_and_user_overrides() {
        let mut logic = DefaultBufferingLogic::new();
        let mut playlist = BasePlaylist::new();

        assert_eq!(logic.get_min_buffering(&playlist), vlc_tick_from_sec(6));
        assert_eq!(logic.get_max_buffering(&playlist), vlc_tick_from_sec(30));
        assert_eq!(logic.get_stable_buffering(&playlist), vlc_tick_from_sec(12));

        logic.set_user_min_buffering(vlc_tick_from_sec(1));
        assert_eq!(logic.get_min_buffering(&playlist), vlc_tick_from_sec(2));

        logic.set_user_min_buffering(vlc_tick_from_sec(8));
        logic.set_user_max_buffering(vlc_tick_from_sec(20));
        playlist.max_buffering = vlc_tick_from_sec(14);
        assert_eq!(logic.get_min_buffering(&playlist), vlc_tick_from_sec(8));
        assert_eq!(logic.get_max_buffering(&playlist), vlc_tick_from_sec(14));
        assert_eq!(logic.get_stable_buffering(&playlist), vlc_tick_from_sec(14));
    }

    #[test]
    fn low_latency_and_live_delay_clamping() {
        let mut logic = DefaultBufferingLogic::new();
        let mut playlist = BasePlaylist {
            is_live: true,
            suggested_presentation_delay: vlc_tick_from_sec(20),
            time_shift_buffer_depth: vlc_tick_from_sec(10),
            ..BasePlaylist::new()
        };

        assert_eq!(logic.get_live_delay(&playlist), vlc_tick_from_sec(10));
        assert_eq!(logic.get_max_buffering(&playlist), vlc_tick_from_sec(10));
        assert_eq!(logic.get_stable_buffering(&playlist), vlc_tick_from_sec(6));

        logic.set_low_delay(true);
        assert!(logic.is_low_latency(&playlist));
        assert_eq!(logic.get_min_buffering(&playlist), BUFFERING_LOWEST_LIMIT);
        assert_eq!(logic.get_max_buffering(&playlist), BUFFERING_LOWEST_LIMIT);
        assert_eq!(logic.get_live_delay(&playlist), BUFFERING_LOWEST_LIMIT);
        assert_eq!(logic.get_stable_buffering(&playlist), BUFFERING_LOWEST_LIMIT);

        playlist.low_latency = true;
        logic.set_low_delay(false);
        assert!(!logic.is_low_latency(&playlist));
    }

    #[test]
    fn vod_and_live_timeline_start_segment_selection() {
        let logic = DefaultBufferingLogic::new();

        let vod_playlist = BasePlaylist {
            presentation_start_offset: vlc_tick_from_sec(5),
            ..BasePlaylist::new()
        };
        let mut vod_rep = BaseRepresentation::new(vod_playlist);
        vod_rep.segment_profile = Some(SegmentProfile {
            start_segment_number: 1,
            segments: vec![
                SegmentInfo {
                    sequence_number: 1,
                    start_time: 0,
                    duration: vlc_tick_from_sec(4),
                },
                SegmentInfo {
                    sequence_number: 2,
                    start_time: vlc_tick_from_sec(4),
                    duration: vlc_tick_from_sec(4),
                },
                SegmentInfo {
                    sequence_number: 3,
                    start_time: vlc_tick_from_sec(8),
                    duration: vlc_tick_from_sec(4),
                },
            ],
        });
        assert_eq!(logic.get_start_segment_number(&vod_rep), 2);

        let live_playlist = BasePlaylist {
            is_live: true,
            suggested_presentation_delay: vlc_tick_from_sec(8),
            ..BasePlaylist::new()
        };
        let mut live_rep = BaseRepresentation::new(live_playlist);
        live_rep.segment_template = Some(SegmentTemplate {
            timescale: Timescale::new(1_000),
            timeline: Some(SegmentTimeline {
                timescale: Timescale::new(1_000),
                elements: (1..=10)
                    .map(|n| TimelineElement {
                        number: n,
                        start_time: ((n - 1) * 2_000) as i64,
                        duration: 2_000,
                    })
                    .collect(),
            }),
            ..SegmentTemplate::default()
        });
        assert_eq!(logic.get_start_segment_number(&live_rep), 5);
    }
}
