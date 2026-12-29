//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/test/logic/BufferingLogic.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/test/logic/BufferingLogic.cpp`
//! - Copyright (C) 2020 VideoLabs, VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Ports `TestPlaylist`, the adaptive buffering logic test harness (`BufferingLogic_test`),
//! and the self-contained adaptive playlist/segment/buffering primitives exercised by the test.

use crate::prelude::{CLOCK_FREQ, VlcError, VlcResult, VlcTick, vlc_tick_from_sec};

/// Scaled time unit (`adaptive::stime_t`).
pub type STime = i64;

/// Rational timescale converting between `VlcTick` and scaled media ticks (`adaptive::Timescale`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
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

    pub const fn to_time(self, t: STime) -> VlcTick {
        if self.scale == 0 {
            return 0;
        }
        let scale = self.scale as i64;
        let v = t / scale;
        let r = t % scale;
        v.saturating_mul(CLOCK_FREQ) + r.saturating_mul(CLOCK_FREQ) / scale
    }

    pub const fn to_scaled(self, t: VlcTick) -> STime {
        let scale = self.scale as i64;
        let v = t / CLOCK_FREQ;
        let r = t % CLOCK_FREQ;
        v.saturating_mul(scale) + r.saturating_mul(scale) / CLOCK_FREQ
    }
}

/// Media segment entry (`adaptive::playlist::Segment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Segment {
    pub sequence_number: u64,
    pub start_time: STime,
    pub duration: STime,
}

impl Segment {
    pub fn new(sequence_number: u64, duration: STime) -> Self {
        Self {
            sequence_number,
            start_time: 0,
            duration,
        }
    }

    pub fn sequence_number(&self) -> u64 {
        self.sequence_number
    }

    pub fn set_sequence_number(&mut self, number: u64) {
        self.sequence_number = number;
    }
}

/// Ordered list of segments (`adaptive::playlist::SegmentList`).
#[derive(Debug, Clone, Default)]
pub struct SegmentList {
    segments: Vec<Segment>,
    total_length: STime,
    pub timescale: Option<Timescale>,
    pub start_number: Option<u64>,
    pub default_duration: STime,
}

impl SegmentList {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_segment(&mut self, seg: Segment) {
        self.total_length = self.total_length.saturating_add(seg.duration);
        self.segments.push(seg);
    }

    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    pub fn total_length(&self) -> STime {
        self.total_length
    }

    pub fn get_start_segment_number(&self) -> u64 {
        if let Some(first) = self.segments.first() {
            first.sequence_number()
        } else {
            self.start_number.unwrap_or(u64::MAX)
        }
    }

    pub fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
        inherited_timescale: Timescale,
    ) -> Option<(VlcTick, VlcTick)> {
        if number == u64::MAX || self.segments.is_empty() {
            return None;
        }
        let first = self.segments.first()?;
        if first.sequence_number() > number {
            return None;
        }

        let timescale = self.timescale.filter(|t| t.is_valid()).unwrap_or(inherited_timescale);
        let mut stime = first.start_time;
        for seg in &self.segments {
            let sduration = if seg.duration != 0 {
                seg.duration
            } else {
                self.default_duration
            };
            if seg.sequence_number() == number {
                return Some((timescale.to_time(stime), timescale.to_time(sduration)));
            }
            stime = stime.saturating_add(sduration);
        }
        None
    }

    pub fn get_segment_number_by_time(
        &self,
        time: VlcTick,
        inherited_timescale: Timescale,
    ) -> Option<u64> {
        let timescale = self.timescale.filter(|t| t.is_valid()).unwrap_or(inherited_timescale);
        if !timescale.is_valid() {
            return None;
        }
        let scaled = timescale.to_scaled(time);
        find_segment_number_by_scaled_time(&self.segments, scaled)
    }
}

fn find_segment_number_by_scaled_time(segments: &[Segment], time: STime) -> Option<u64> {
    if segments.is_empty() || (segments.len() > 1 && segments[1].start_time == 0) {
        return None;
    }
    let mut ret: Option<u64> = None;
    for (idx, seg) in segments.iter().enumerate() {
        if seg.start_time > time {
            if idx == 0 {
                return None;
            }
            break;
        }
        ret = Some(seg.sequence_number());
    }
    ret
}

/// Adaptive media representation (`adaptive::playlist::BaseRepresentation`).
#[derive(Debug, Clone, Default)]
pub struct BaseRepresentation {
    pub timescale: Option<Timescale>,
    pub segment_list: Option<SegmentList>,
}

impl BaseRepresentation {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_timescale(&mut self, timescale: Timescale) {
        self.timescale = Some(timescale);
    }

    pub fn set_segment_list(&mut self, segment_list: SegmentList) {
        self.segment_list = Some(segment_list);
    }

    pub fn segment_list_mut(&mut self) -> Option<&mut SegmentList> {
        self.segment_list.as_mut()
    }

    pub fn inherit_segment_list(&self) -> Option<&SegmentList> {
        self.segment_list.as_ref()
    }

    pub fn inherit_timescale(&self, set: Option<&BaseAdaptationSet>) -> Timescale {
        if let Some(ts) = self.timescale.filter(|t| t.is_valid()) {
            return ts;
        }
        if let Some(s) = set
            && let Some(ts) = s.timescale.filter(|t| t.is_valid())
        {
            return ts;
        }
        Timescale::new(1)
    }
}

/// Adaptive adaptation set (`adaptive::playlist::BaseAdaptationSet`).
#[derive(Debug, Clone, Default)]
pub struct BaseAdaptationSet {
    pub timescale: Option<Timescale>,
    pub representations: Vec<BaseRepresentation>,
}

impl BaseAdaptationSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_timescale(&mut self, timescale: Timescale) {
        self.timescale = Some(timescale);
    }

    pub fn add_representation(&mut self, rep: BaseRepresentation) {
        self.representations.push(rep);
    }
}

/// Adaptive period (`adaptive::playlist::BasePeriod`).
#[derive(Debug, Clone, Default)]
pub struct BasePeriod {
    pub adaptation_sets: Vec<BaseAdaptationSet>,
}

impl BasePeriod {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_adaptation_set(&mut self, set: BaseAdaptationSet) {
        self.adaptation_sets.push(set);
    }
}

/// Playlist trait implemented by `TestPlaylist` (`adaptive::playlist::BasePlaylist`).
pub trait PlaylistInfo {
    fn is_live(&self) -> bool;
    fn is_low_latency(&self) -> bool;
    fn min_buffering(&self) -> VlcTick;
    fn max_buffering(&self) -> VlcTick;
    fn time_shift_buffer_depth(&self) -> VlcTick;
    fn suggested_presentation_delay(&self) -> VlcTick;
    fn presentation_start_offset(&self) -> VlcTick;
}

/// Test playlist matching `class TestPlaylist : public BasePlaylist` in `BufferingLogic.cpp`.
#[derive(Debug, Clone)]
pub struct TestPlaylist {
    pub b_live: bool,
    pub b_lowlatency: bool,
    pub min_buffer_time: VlcTick,
    pub max_buffer_time: VlcTick,
    pub time_shift_buffer_depth: VlcTick,
    pub suggested_presentation_delay: VlcTick,
    pub presentation_start_offset: VlcTick,
    pub periods: Vec<BasePeriod>,
}

impl Default for TestPlaylist {
    fn default() -> Self {
        Self::new()
    }
}

impl TestPlaylist {
    pub fn new() -> Self {
        Self {
            b_live: false,
            b_lowlatency: false,
            min_buffer_time: 0,
            max_buffer_time: 0,
            time_shift_buffer_depth: 0,
            suggested_presentation_delay: 0,
            presentation_start_offset: 0,
            periods: Vec::new(),
        }
    }

    pub fn add_period(&mut self, period: BasePeriod) {
        self.periods.push(period);
    }
}

impl PlaylistInfo for TestPlaylist {
    fn is_live(&self) -> bool {
        self.b_live
    }

    fn is_low_latency(&self) -> bool {
        self.b_lowlatency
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
}

/// Buffering policy interface (`adaptive::logic::AbstractBufferingLogic`).
pub trait BufferingLogic {
    fn get_start_segment_number(
        &self,
        playlist: &dyn PlaylistInfo,
        set: Option<&BaseAdaptationSet>,
        rep: &BaseRepresentation,
    ) -> u64;
    fn get_min_buffering(&self, playlist: &dyn PlaylistInfo) -> VlcTick;
    fn get_max_buffering(&self, playlist: &dyn PlaylistInfo) -> VlcTick;
    fn get_live_delay(&self, playlist: &dyn PlaylistInfo) -> VlcTick;
    fn get_stable_buffering(&self, playlist: &dyn PlaylistInfo) -> VlcTick;
}

/// Default adaptive buffering logic (`adaptive::logic::DefaultBufferingLogic`).
#[derive(Debug, Clone, Default)]
pub struct DefaultBufferingLogic {
    user_min_buffering: VlcTick,
    user_max_buffering: VlcTick,
    user_live_delay: VlcTick,
    user_low_latency: Option<bool>,
}

impl DefaultBufferingLogic {
    pub const BUFFERING_LOWEST_LIMIT: VlcTick = vlc_tick_from_sec(2);
    pub const DEFAULT_MIN_BUFFERING: VlcTick = vlc_tick_from_sec(6);
    pub const DEFAULT_MAX_BUFFERING: VlcTick = vlc_tick_from_sec(30);
    pub const DEFAULT_LIVE_BUFFERING: VlcTick = vlc_tick_from_sec(15);

    pub const SAFETY_BUFFERING_EDGE_OFFSET: u32 = 1;
    pub const SAFETY_EXPURGING_OFFSET: u32 = 2;

    pub const fn new() -> Self {
        Self {
            user_min_buffering: 0,
            user_max_buffering: 0,
            user_live_delay: 0,
            user_low_latency: None,
        }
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

    pub fn set_low_delay(&mut self, b: bool) {
        self.user_low_latency = Some(b);
    }

    pub fn clear_low_delay(&mut self) {
        self.user_low_latency = None;
    }

    fn is_low_latency(&self, p: &dyn PlaylistInfo) -> bool {
        self.user_low_latency.unwrap_or_else(|| p.is_low_latency())
    }

    fn get_buffering_offset(&self, p: &dyn PlaylistInfo) -> VlcTick {
        if p.is_live() {
            self.get_live_delay(p)
        } else {
            self.get_max_buffering(p)
        }
    }

    fn get_live_start_segment_number(
        &self,
        playlist: &dyn PlaylistInfo,
        set: Option<&BaseAdaptationSet>,
        rep: &BaseRepresentation,
    ) -> u64 {
        let i_buffering = self.get_buffering_offset(playlist);
        let Some(segment_list) = rep.inherit_segment_list() else {
            return u64::MAX;
        };
        let list = segment_list.segments();
        let Some(back) = list.last() else {
            return u64::MAX;
        };

        let inherited_ts = rep.inherit_timescale(set);
        let timescale = segment_list
            .timescale
            .filter(|t| t.is_valid())
            .unwrap_or(inherited_ts);

        let totallistduration: STime = list.iter().map(|s| s.duration).sum();

        let availableduration = if playlist.time_shift_buffer_depth() != 0 {
            totallistduration.min(timescale.to_scaled(playlist.time_shift_buffer_depth()))
        } else {
            totallistduration
        };

        let mut availableliststartnumber = list[0].sequence_number();
        if totallistduration != availableduration {
            let mut offset = totallistduration - availableduration;
            for seg in list {
                availableliststartnumber = seg.sequence_number();
                if offset < seg.duration {
                    break;
                }
                offset -= seg.duration;
            }
        }

        let safeedgenumber = back.sequence_number()
            - ((list.len() as u64 - 1).min(Self::SAFETY_BUFFERING_EDGE_OFFSET as u64));
        let mut safestartnumber = availableliststartnumber;

        for _ in 0..Self::SAFETY_EXPURGING_OFFSET {
            if safestartnumber + 1 >= safeedgenumber {
                break;
            }
            safestartnumber += 1;
        }

        let mut maxbufferizable: STime = 0;
        let mut safeedgeduration: STime = 0;
        for seg in list {
            let seq = seg.sequence_number();
            if seq < safestartnumber {
                continue;
            }
            if seq <= safeedgenumber {
                maxbufferizable += seg.duration;
            } else {
                safeedgeduration += seg.duration;
            }
        }

        let tobuffer = maxbufferizable.min(timescale.to_scaled(i_buffering));
        let mut skipduration = totallistduration - safeedgeduration - tobuffer;
        let mut start = safestartnumber;
        for seg in list {
            start = seg.sequence_number();
            if seg.duration > skipduration {
                break;
            }
            skipduration -= seg.duration;
        }

        start
    }
}

impl BufferingLogic for DefaultBufferingLogic {
    fn get_start_segment_number(
        &self,
        playlist: &dyn PlaylistInfo,
        set: Option<&BaseAdaptationSet>,
        rep: &BaseRepresentation,
    ) -> u64 {
        if playlist.is_live() {
            return self.get_live_start_segment_number(playlist, set, rep);
        }

        let Some(profile) = rep.inherit_segment_list() else {
            return 0;
        };
        let mut num = profile.get_start_segment_number();
        let offset = playlist.presentation_start_offset();
        if offset > 0 {
            let inherited_ts = rep.inherit_timescale(set);
            if let Some((start_time, _duration)) =
                profile.get_playback_time_duration_by_segment_number(num, inherited_ts)
                && let Some(found) = profile.get_segment_number_by_time(start_time + offset, inherited_ts)
            {
                num = found;
            }
        }
        num
    }

    fn get_min_buffering(&self, p: &dyn PlaylistInfo) -> VlcTick {
        if self.is_low_latency(p) {
            return Self::BUFFERING_LOWEST_LIMIT;
        }

        let mut buffering = if self.user_min_buffering != 0 {
            self.user_min_buffering
        } else {
            Self::DEFAULT_MIN_BUFFERING
        };
        if p.min_buffering() != 0 {
            buffering = buffering.max(p.min_buffering());
        }
        buffering.max(Self::BUFFERING_LOWEST_LIMIT)
    }

    fn get_max_buffering(&self, p: &dyn PlaylistInfo) -> VlcTick {
        if self.is_low_latency(p) {
            return self.get_min_buffering(p);
        }

        let mut buffering = if self.user_max_buffering != 0 {
            self.user_max_buffering
        } else {
            Self::DEFAULT_MAX_BUFFERING
        };
        if p.is_live() {
            buffering = buffering.min(self.get_live_delay(p));
        }
        if p.max_buffering() != 0 {
            buffering = buffering.min(p.max_buffering());
        }
        buffering.max(self.get_min_buffering(p))
    }

    fn get_live_delay(&self, p: &dyn PlaylistInfo) -> VlcTick {
        if self.is_low_latency(p) {
            return self.get_min_buffering(p);
        }

        let mut delay = if self.user_live_delay != 0 {
            self.user_live_delay
        } else {
            Self::DEFAULT_LIVE_BUFFERING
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

    fn get_stable_buffering(&self, p: &dyn PlaylistInfo) -> VlcTick {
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
}

fn expect(cond: bool, msg: &'static str) -> VlcResult<()> {
    if cond {
        Ok(())
    } else {
        Err(VlcError::Generic(msg.to_owned()))
    }
}

/// Faithful pure-Rust port of `int BufferingLogic_test()` from
/// `modules/demux/adaptive/test/logic/BufferingLogic.cpp`.
pub fn buffering_logic_test() -> VlcResult<()> {
    let mut bufferinglogic = DefaultBufferingLogic::new();
    let mut playlist = TestPlaylist::new();
    let mut period = BasePeriod::new();
    let mut set = BaseAdaptationSet::new();
    let mut rep = BaseRepresentation::new();

    let timescale = Timescale::new(100);
    set.add_timescale(timescale);

    let segment_list = SegmentList::new();
    rep.set_segment_list(segment_list);

    expect(
        bufferinglogic.get_start_segment_number(&playlist, Some(&set), &rep) == u64::MAX,
        "empty segment list start segment number must be u64::MAX",
    )?;

    let segmentduration = timescale.to_scaled(DefaultBufferingLogic::BUFFERING_LOWEST_LIMIT / 2);
    let mut number: u64 = 22;
    let mut seg = Segment::new(number, segmentduration);
    seg.set_sequence_number(number);
    rep.segment_list_mut()
        .ok_or_else(|| VlcError::Generic("missing segment list".to_owned()))?
        .add_segment(seg);

    expect(
        bufferinglogic.get_start_segment_number(&playlist, Some(&set), &rep) == number,
        "single segment start number mismatch",
    )?;
    expect(
        bufferinglogic.get_min_buffering(&playlist) == DefaultBufferingLogic::DEFAULT_MIN_BUFFERING,
        "default min buffering mismatch",
    )?;
    expect(
        bufferinglogic.get_max_buffering(&playlist) == DefaultBufferingLogic::DEFAULT_MAX_BUFFERING,
        "default max buffering mismatch",
    )?;
    expect(
        bufferinglogic.get_stable_buffering(&playlist)
            <= bufferinglogic.get_max_buffering(&playlist),
        "stable buffering must not exceed max buffering",
    )?;
    expect(
        bufferinglogic.get_stable_buffering(&playlist)
            >= bufferinglogic.get_min_buffering(&playlist),
        "stable buffering must not be below min buffering",
    )?;

    bufferinglogic.set_user_min_buffering(DefaultBufferingLogic::DEFAULT_MIN_BUFFERING / 2);
    expect(
        bufferinglogic.get_min_buffering(&playlist)
            == (DefaultBufferingLogic::DEFAULT_MIN_BUFFERING / 2)
                .max(DefaultBufferingLogic::BUFFERING_LOWEST_LIMIT),
        "user min buffering half-default mismatch",
    )?;

    bufferinglogic.set_user_min_buffering(DefaultBufferingLogic::BUFFERING_LOWEST_LIMIT / 2);
    expect(
        bufferinglogic.get_min_buffering(&playlist)
            == DefaultBufferingLogic::BUFFERING_LOWEST_LIMIT,
        "user min buffering clamped to lowest limit",
    )?;

    bufferinglogic.set_user_min_buffering(DefaultBufferingLogic::DEFAULT_MIN_BUFFERING);
    bufferinglogic.set_user_max_buffering(DefaultBufferingLogic::DEFAULT_MIN_BUFFERING / 2);
    expect(
        bufferinglogic.get_max_buffering(&playlist)
            == DefaultBufferingLogic::DEFAULT_MIN_BUFFERING,
        "max buffering clamped to min buffering",
    )?;

    bufferinglogic.set_user_min_buffering(DefaultBufferingLogic::BUFFERING_LOWEST_LIMIT / 2);
    bufferinglogic.set_user_max_buffering(DefaultBufferingLogic::BUFFERING_LOWEST_LIMIT / 2);
    expect(
        bufferinglogic.get_max_buffering(&playlist)
            == DefaultBufferingLogic::BUFFERING_LOWEST_LIMIT,
        "max buffering clamped to lowest limit",
    )?;

    playlist.b_live = true;
    bufferinglogic.set_user_min_buffering(0);
    bufferinglogic.set_user_max_buffering(0);
    expect(
        bufferinglogic.get_min_buffering(&playlist) == DefaultBufferingLogic::DEFAULT_MIN_BUFFERING,
        "live default min buffering mismatch",
    )?;
    expect(
        bufferinglogic.get_max_buffering(&playlist) <= DefaultBufferingLogic::DEFAULT_MAX_BUFFERING,
        "live max buffering must not exceed default max",
    )?;
    expect(
        bufferinglogic.get_live_delay(&playlist) == DefaultBufferingLogic::DEFAULT_LIVE_BUFFERING,
        "live default delay mismatch",
    )?;

    bufferinglogic.set_user_live_delay(DefaultBufferingLogic::DEFAULT_MIN_BUFFERING / 2);
    expect(
        bufferinglogic.get_live_delay(&playlist)
            == DefaultBufferingLogic::DEFAULT_MIN_BUFFERING
                .max(DefaultBufferingLogic::BUFFERING_LOWEST_LIMIT),
        "live delay clamped to min buffering",
    )?;

    playlist.b_lowlatency = true;
    bufferinglogic.set_user_live_delay(0);
    if DefaultBufferingLogic::DEFAULT_MIN_BUFFERING
        > DefaultBufferingLogic::BUFFERING_LOWEST_LIMIT
    {
        expect(
            bufferinglogic.get_min_buffering(&playlist)
                < DefaultBufferingLogic::DEFAULT_MIN_BUFFERING,
            "low-latency min buffering must be below default min",
        )?;
    }
    expect(
        bufferinglogic.get_max_buffering(&playlist) < DefaultBufferingLogic::DEFAULT_MAX_BUFFERING,
        "low-latency max buffering must be below default max",
    )?;
    expect(
        bufferinglogic.get_min_buffering(&playlist)
            >= DefaultBufferingLogic::BUFFERING_LOWEST_LIMIT,
        "low-latency min buffering must be at least lowest limit",
    )?;
    expect(
        bufferinglogic.get_live_delay(&playlist) >= DefaultBufferingLogic::BUFFERING_LOWEST_LIMIT,
        "low-latency live delay must be at least lowest limit",
    )?;

    playlist.b_lowlatency = false;
    expect(
        bufferinglogic.get_start_segment_number(&playlist, Some(&set), &rep) == number,
        "live single segment start number mismatch",
    )?;

    let target_len = timescale.to_scaled(DefaultBufferingLogic::DEFAULT_MAX_BUFFERING);
    while rep
        .inherit_segment_list()
        .map(|sl| sl.total_length())
        .unwrap_or(0)
        < target_len
    {
        number += 1;
        let next_seg = Segment::new(number, segmentduration);
        rep.segment_list_mut()
            .ok_or_else(|| VlcError::Generic("missing segment list".to_owned()))?
            .add_segment(next_seg);
    }

    let start_num = bufferinglogic.get_start_segment_number(&playlist, Some(&set), &rep);
    expect(start_num > 22, "live start segment must advance past initial segment")?;
    expect(
        start_num <= number - DefaultBufferingLogic::SAFETY_BUFFERING_EDGE_OFFSET as u64,
        "live start segment must respect safety buffering edge offset",
    )?;
    expect(
        start_num >= 22 + DefaultBufferingLogic::SAFETY_EXPURGING_OFFSET as u64,
        "live start segment must respect safety expunging offset",
    )?;

    // Mirror upstream ownership assembly before teardown.
    set.add_representation(rep);
    period.add_adaptation_set(set);
    playlist.add_period(period);

    Ok(())
}

/// C-compatible entry status wrapper matching upstream `int BufferingLogic_test()` (`0` = pass, `1` = fail).
pub fn run_buffering_logic_test() -> i32 {
    if buffering_logic_test().is_ok() { 0 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_upstream_buffering_logic_suite() {
        assert_eq!(run_buffering_logic_test(), 0);
        assert!(buffering_logic_test().is_ok());
    }

    #[test]
    fn test_timescale_conversions() {
        let ts = Timescale::new(100);
        assert!(ts.is_valid());
        let scaled = ts.to_scaled(DefaultBufferingLogic::BUFFERING_LOWEST_LIMIT / 2);
        assert_eq!(scaled, 100);
        assert_eq!(ts.to_time(scaled), vlc_tick_from_sec(1));

        let zero = Timescale::new(0);
        assert!(!zero.is_valid());
        assert_eq!(zero.to_time(12345), 0);
    }

    #[test]
    fn test_vod_presentation_start_offset_lookup() {
        let logic = DefaultBufferingLogic::new();
        let mut playlist = TestPlaylist::new();
        playlist.presentation_start_offset = vlc_tick_from_sec(4);

        let mut set = BaseAdaptationSet::new();
        let ts = Timescale::new(100);
        set.add_timescale(ts);

        let mut list = SegmentList::new();
        for i in 0..5u64 {
            let mut seg = Segment::new(10 + i, 200);
            seg.start_time = (i as STime) * 200;
            list.add_segment(seg);
        }
        let mut rep = BaseRepresentation::new();
        rep.set_segment_list(list);

        assert_eq!(logic.get_start_segment_number(&playlist, Some(&set), &rep), 12);
    }

    #[test]
    fn test_live_timeshift_suggested_delay_and_stable_buffering() {
        let mut logic = DefaultBufferingLogic::new();
        let mut playlist = TestPlaylist::new();
        playlist.b_live = true;
        playlist.suggested_presentation_delay = vlc_tick_from_sec(20);
        playlist.time_shift_buffer_depth = vlc_tick_from_sec(12);

        assert_eq!(logic.get_live_delay(&playlist), vlc_tick_from_sec(12));
        assert_eq!(
            logic.get_stable_buffering(&playlist),
            (vlc_tick_from_sec(12) * 6 / 10).max(DefaultBufferingLogic::DEFAULT_MIN_BUFFERING)
        );

        logic.set_low_delay(true);
        assert_eq!(
            logic.get_min_buffering(&playlist),
            DefaultBufferingLogic::BUFFERING_LOWEST_LIMIT
        );
        assert_eq!(
            logic.get_max_buffering(&playlist),
            DefaultBufferingLogic::BUFFERING_LOWEST_LIMIT
        );
        logic.clear_low_delay();
        assert_eq!(
            logic.get_min_buffering(&playlist),
            DefaultBufferingLogic::DEFAULT_MIN_BUFFERING
        );
    }
}
