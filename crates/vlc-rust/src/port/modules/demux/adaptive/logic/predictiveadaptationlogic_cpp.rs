//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/logic/PredictiveAdaptationLogic.cpp`
//! (and its companion declarations from `PredictiveAdaptationLogic.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/logic/PredictiveAdaptationLogic.cpp`
//! - Copyright (C) 2016 - VideoLAN Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Implements the modified PBA (Predictive Buffer-based Adaptation) algorithm
//! for multi-stream adaptive streaming targeting optimal quality.

use std::cmp::Ordering;
use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::sync::Mutex;

use crate::prelude::*;

/// Minimum number of segments before predictive adaptation exits startup mode.
pub const PREDICTIVE_STARTING_MIN_SEGMENTS: usize = 3;

/// Default observation window length for [`MovingAverage`].
pub const DEFAULT_MOVING_AVERAGE_OBS: usize = 10;

/// Buffering ratio threshold above which bitrate may scale up.
pub const BUFFERING_HIGH_THRESHOLD: f64 = 0.8;

/// Buffering ratio threshold above which current representation is held steady.
pub const BUFFERING_HOLD_THRESHOLD: f64 = 0.5;

/// Unique identifier for an adaptive stream or adaptation set (`adaptive::ID`).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct AdaptiveId(pub String);

impl AdaptiveId {
    /// Creates an identifier from a string slice.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Creates an identifier from a numeric ID, matching `ID(uint64_t)`.
    pub fn from_u64(id: u64) -> Self {
        Self(id.to_string())
    }

    /// Returns the string representation (`ID::str()`).
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns `true` when the identifier is non-empty (`ID::isValid()`).
    pub fn is_valid(&self) -> bool {
        !self.0.is_empty()
    }
}

impl fmt::Display for AdaptiveId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Adaptation logic variant (`AbstractAdaptationLogic::LogicType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LogicType {
    #[default]
    Default = 0,
    AlwaysBest,
    AlwaysLowest,
    RateBased,
    FixedRate,
    Predictive,
    NearOptimal,
}

/// Media representation metadata (`adaptive::playlist::BaseRepresentation`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BaseRepresentation {
    pub id: AdaptiveId,
    pub bandwidth: u64,
    pub width: i32,
    pub height: i32,
}

impl BaseRepresentation {
    /// Constructs a representation with bandwidth (bps) and video dimensions.
    pub fn new(bandwidth: u64, width: i32, height: i32) -> Self {
        Self {
            id: AdaptiveId::default(),
            bandwidth,
            width,
            height,
        }
    }

    /// Constructs a representation with an explicit [`AdaptiveId`].
    pub fn with_id(id: AdaptiveId, bandwidth: u64, width: i32, height: i32) -> Self {
        Self {
            id,
            bandwidth,
            width,
            height,
        }
    }

    /// Returns the required bitrate in bits per second (`getBandwidth()`).
    pub fn bandwidth(&self) -> u64 {
        self.bandwidth
    }

    /// Returns the coded width (`getWidth()`).
    pub fn width(&self) -> i32 {
        self.width
    }

    /// Returns the coded height (`getHeight()`).
    pub fn height(&self) -> i32 {
        self.height
    }

    /// Bandwidth comparator matching `BaseRepresentation::bwCompare`.
    pub fn bw_compare(a: &Self, b: &Self) -> Ordering {
        a.bandwidth.cmp(&b.bandwidth)
    }
}

/// Collection of switchable representations (`adaptive::playlist::BaseAdaptationSet`).
#[derive(Debug, Clone, Default)]
pub struct BaseAdaptationSet {
    pub id: AdaptiveId,
    pub representations: Vec<BaseRepresentation>,
}

impl BaseAdaptationSet {
    /// Creates an empty adaptation set with the given [`AdaptiveId`].
    pub fn new(id: AdaptiveId) -> Self {
        Self {
            id,
            representations: Vec::new(),
        }
    }

    /// Returns the adaptation set identifier (`getID()`).
    pub fn id(&self) -> &AdaptiveId {
        &self.id
    }

    /// Inserts a representation while maintaining ascending bandwidth order.
    pub fn add_representation(&mut self, rep: BaseRepresentation) {
        let idx = self
            .representations
            .partition_point(|existing| existing.bandwidth <= rep.bandwidth);
        self.representations.insert(idx, rep);
    }

    /// Returns the ordered slice of representations (`getRepresentations()`).
    pub fn representations(&self) -> &[BaseRepresentation] {
        &self.representations
    }
}

/// Resolution-constrained representation selector (`adaptive::logic::RepresentationSelector`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RepresentationSelector {
    pub max_width: i32,
    pub max_height: i32,
}

impl Default for RepresentationSelector {
    fn default() -> Self {
        Self {
            max_width: i32::MAX,
            max_height: i32::MAX,
        }
    }
}

impl RepresentationSelector {
    /// Creates a selector enforcing `max_width` and `max_height` ceilings.
    pub fn new(max_width: i32, max_height: i32) -> Self {
        Self {
            max_width,
            max_height,
        }
    }

    /// Returns the lowest-bandwidth representation (`lowest()`).
    pub fn lowest(&self, adapt_set: &BaseAdaptationSet) -> Option<BaseRepresentation> {
        adapt_set.representations().first().cloned()
    }

    /// Returns the highest-bandwidth representation within device resolution limits (`highest()`).
    pub fn highest(&self, adapt_set: &BaseAdaptationSet) -> Option<BaseRepresentation> {
        for rep in adapt_set.representations().iter().rev() {
            if rep.width <= self.max_width && rep.height <= self.max_height {
                return Some(rep.clone());
            }
        }
        self.lowest(adapt_set)
    }

    /// Steps one representation higher in bandwidth if within device resolution limits (`higher()`).
    pub fn higher(
        &self,
        adapt_set: &BaseAdaptationSet,
        rep: &BaseRepresentation,
    ) -> Option<BaseRepresentation> {
        let reps = adapt_set.representations();
        let idx = reps.partition_point(|r| r.bandwidth <= rep.bandwidth);
        if let Some(upper) = reps.get(idx)
            && upper.width <= self.max_width
            && upper.height <= self.max_height
        {
            return Some(upper.clone());
        }
        Some(rep.clone())
    }

    /// Steps one representation lower in bandwidth (`lower()`).
    pub fn lower(
        &self,
        adapt_set: &BaseAdaptationSet,
        rep: &BaseRepresentation,
    ) -> Option<BaseRepresentation> {
        let reps = adapt_set.representations();
        let idx = reps.partition_point(|r| r.bandwidth < rep.bandwidth);
        if idx > 0 {
            Some(reps[idx - 1].clone())
        } else {
            Some(rep.clone())
        }
    }

    /// Selects the highest representation strictly below `u64::MAX` within resolution bounds.
    pub fn select_unbounded(&self, adapt_set: &BaseAdaptationSet) -> Option<BaseRepresentation> {
        self.select(adapt_set, u64::MAX)
    }

    /// Selects the highest representation with bandwidth strictly below `bitrate` (`select()`).
    pub fn select(
        &self,
        adapt_set: &BaseAdaptationSet,
        bitrate: u64,
    ) -> Option<BaseRepresentation> {
        self.select_range(adapt_set.representations(), 0, bitrate)
    }

    fn select_range(
        &self,
        reps: &[BaseRepresentation],
        mut min_bitrate: u64,
        max_bitrate: u64,
    ) -> Option<BaseRepresentation> {
        let mut candidate: Option<&BaseRepresentation> = None;
        let mut lowest: Option<&BaseRepresentation> = None;

        for rep in reps {
            if lowest.is_none_or(|l| rep.bandwidth < l.bandwidth) {
                lowest = Some(rep);
            }
            if rep.width > self.max_width || rep.height > self.max_height {
                continue;
            }
            if rep.bandwidth < max_bitrate && rep.bandwidth > min_bitrate {
                candidate = Some(rep);
                min_bitrate = rep.bandwidth;
            }
        }

        candidate.or(lowest).cloned()
    }
}

/// Vertical-Horizontal Filter adaptive moving average (`adaptive::MovingAverage<unsigned>`).
#[derive(Debug, Clone)]
pub struct MovingAverage {
    values: VecDeque<u32>,
    previous: u32,
    max_obs: usize,
    avg: u32,
}

impl Default for MovingAverage {
    fn default() -> Self {
        Self {
            values: VecDeque::new(),
            previous: 0,
            max_obs: DEFAULT_MOVING_AVERAGE_OBS,
            avg: 0,
        }
    }
}

impl MovingAverage {
    /// Creates a moving average with observation window size `nb_obs` (`>= 1`).
    pub fn new(nb_obs: usize) -> VlcResult<Self> {
        if nb_obs < 1 {
            return Err(VlcError::InvalidArg(
                "MovingAverage observation count must be >= 1".to_string(),
            ));
        }
        Ok(Self {
            values: VecDeque::with_capacity(nb_obs),
            previous: 0,
            max_obs: nb_obs,
            avg: 0,
        })
    }

    /// Pushes a new sample and returns the updated filtered average.
    pub fn push(&mut self, value: u32) -> u32 {
        if self.values.len() >= self.max_obs {
            self.previous = self.values.pop_front().unwrap_or(0);
        }
        self.values.push_back(value);

        let o_min = self.values.iter().copied().min().unwrap_or(value);
        let o_max = self.values.iter().copied().max().unwrap_or(value);

        let mut prev = self.previous;
        let mut diff_sum: u64 = 0;
        for &n in &self.values {
            diff_sum = diff_sum.saturating_add(u64::from(n.abs_diff(prev)));
            prev = n;
        }

        let delta_max = o_max - o_min;
        let alpha = if diff_sum != 0 {
            0.33 * (f64::from(delta_max) / (diff_sum as f64))
        } else {
            0.5
        };

        let latest = self.values.back().copied().unwrap_or(value);
        let next_avg = alpha * f64::from(self.avg) + (1.0 - alpha) * f64::from(latest);
        self.avg = next_avg.clamp(0.0, f64::from(u32::MAX)) as u32;
        self.avg
    }

    /// Returns the current moving average value.
    pub fn current(&self) -> u32 {
        self.avg
    }
}

/// Segment tracker event types (`adaptive::TrackerEvent`).
#[derive(Debug, Clone, PartialEq)]
pub enum TrackerEvent {
    Discontinuity {
        discontinuity_sequence_number: u64,
    },
    SegmentGap,
    RepresentationSwitch {
        prev: Option<BaseRepresentation>,
        next: Option<BaseRepresentation>,
    },
    RepresentationUpdated {
        rep: Option<BaseRepresentation>,
    },
    RepresentationUpdateFailed {
        rep: Option<BaseRepresentation>,
    },
    FormatChange,
    SegmentChange {
        id: AdaptiveId,
        sequence: u64,
        display_time: VlcTick,
        start_time: VlcTick,
        duration: VlcTick,
    },
    BufferingStateUpdate {
        id: AdaptiveId,
        enabled: bool,
    },
    BufferingLevelChange {
        id: AdaptiveId,
        minimum: VlcTick,
        maximum: VlcTick,
        current: VlcTick,
        target: VlcTick,
    },
    PositionChange {
        resume_time: VlcTick,
    },
}

/// Per-stream predictive buffering and throughput statistics (`PredictiveStats`).
#[derive(Debug, Clone)]
pub struct PredictiveStats {
    segments_count: usize,
    buffering_level: VlcTick,
    buffering_target: VlcTick,
    last_download_rate: u32,
    last_duration: VlcTick,
    average: MovingAverage,
}

impl Default for PredictiveStats {
    fn default() -> Self {
        Self::new()
    }
}

impl PredictiveStats {
    /// Initializes statistics matching `PredictiveStats::PredictiveStats()`.
    pub fn new() -> Self {
        Self {
            segments_count: 0,
            buffering_level: 0,
            buffering_target: 1,
            last_download_rate: 0,
            last_duration: 1,
            average: MovingAverage::default(),
        }
    }

    /// Returns `true` while still in startup ramp-up (`PredictiveStats::starting()`).
    pub fn starting(&self) -> bool {
        self.segments_count < PREDICTIVE_STARTING_MIN_SEGMENTS || self.last_download_rate == 0
    }

    /// Returns the number of segment selections recorded for this stream.
    pub fn segments_count(&self) -> usize {
        self.segments_count
    }

    /// Returns the current buffering level in VLC ticks.
    pub fn buffering_level(&self) -> VlcTick {
        self.buffering_level
    }

    /// Returns the target buffering level in VLC ticks.
    pub fn buffering_target(&self) -> VlcTick {
        self.buffering_target
    }

    /// Returns the latest smoothed download bitrate in bits per second.
    pub fn last_download_rate(&self) -> u32 {
        self.last_download_rate
    }

    /// Returns the latest observed segment duration in VLC ticks.
    pub fn last_duration(&self) -> VlcTick {
        self.last_duration
    }
}

/// Common interface mirroring `AbstractAdaptationLogic`.
pub trait AdaptationLogic {
    /// Selects the next representation for `adapt_set` given `prev_rep`.
    fn get_next_representation(
        &self,
        adapt_set: &BaseAdaptationSet,
        prev_rep: Option<&BaseRepresentation>,
    ) -> Option<BaseRepresentation>;

    /// Updates observed download rate for stream `id`.
    fn update_download_rate(
        &self,
        id: &AdaptiveId,
        dl_size: usize,
        time: VlcTick,
        delay: VlcTick,
    );

    /// Handles a tracker lifecycle/buffering/switching event.
    fn tracker_event(&self, event: &TrackerEvent);

    /// Updates maximum allowed device video resolution.
    fn set_max_device_resolution(&self, width: i32, height: i32);
}

#[derive(Debug)]
struct PredictiveState {
    streams: BTreeMap<AdaptiveId, PredictiveStats>,
    used_bps: u32,
    max_width: i32,
    max_height: i32,
}

impl Default for PredictiveState {
    fn default() -> Self {
        Self {
            streams: BTreeMap::new(),
            used_bps: 0,
            max_width: i32::MAX,
            max_height: i32::MAX,
        }
    }
}

/// Multi-stream Predictive Buffer-based Adaptation logic (`PredictiveAdaptationLogic`).
#[derive(Debug, Default)]
pub struct PredictiveAdaptationLogic {
    state: Mutex<PredictiveState>,
}

impl PredictiveAdaptationLogic {
    /// Creates a new `PredictiveAdaptationLogic` instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets maximum device resolution (`AbstractAdaptationLogic::setMaxDeviceResolution`).
    pub fn set_max_device_resolution(&self, width: i32, height: i32) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.max_width = if width > 0 { width } else { i32::MAX };
        guard.max_height = if height > 0 { height } else { i32::MAX };
    }

    /// Computes available bandwidth for a stream given peer max rate and current representation.
    fn get_available_bw(used_bps: u32, bw: u32, cur_rep: Option<&BaseRepresentation>) -> u32 {
        let mut remain = bw.saturating_sub(used_bps);
        if let Some(rep) = cur_rep {
            let rep_bw = rep.bandwidth().min(u64::from(u32::MAX)) as u32;
            remain = remain.saturating_add(rep_bw);
        }
        remain.max(bw)
    }

    /// Selects the next representation for `adapt_set` given `prev_rep`
    /// (`PredictiveAdaptationLogic::getNextRepresentation`).
    pub fn get_next_representation(
        &self,
        adapt_set: &BaseAdaptationSet,
        prev_rep: Option<&BaseRepresentation>,
    ) -> Option<BaseRepresentation> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let selector = RepresentationSelector::new(guard.max_width, guard.max_height);

        let Some(stats_snapshot) = guard.streams.get(adapt_set.id()).cloned() else {
            return selector.highest(adapt_set);
        };

        let f_buffering_level =
            (stats_snapshot.buffering_level as f64) / (stats_snapshot.buffering_target as f64);
        let mut _f_min_buffering_level = f_buffering_level;
        let mut i_max_bitrate: u32 = 0;

        if guard.streams.len() > 1 {
            for (other_id, other) in &guard.streams {
                if other_id == adapt_set.id() {
                    continue;
                }
                _f_min_buffering_level = _f_min_buffering_level
                    .min((other.buffering_level as f64) / (other.buffering_target as f64));
                i_max_bitrate = i_max_bitrate.max(other.last_download_rate);
            }
        }

        let rep = if stats_snapshot.starting() {
            selector.highest(adapt_set)
        } else {
            let i_available_bw = Self::get_available_bw(guard.used_bps, i_max_bitrate, prev_rep);
            match prev_rep {
                None => selector.select(adapt_set, u64::from(i_available_bw)),
                Some(prev) if f_buffering_level > BUFFERING_HIGH_THRESHOLD => {
                    let target_bw = u64::from(i_available_bw).max(prev.bandwidth());
                    selector.select(adapt_set, target_bw)
                }
                Some(prev) if f_buffering_level > BUFFERING_HOLD_THRESHOLD => Some(prev.clone()),
                Some(prev) => {
                    if f_buffering_level > (2.0 * (stats_snapshot.last_duration as f64)) {
                        selector.lower(adapt_set, prev)
                    } else {
                        let scaled_bw = (f64::from(i_available_bw) * f_buffering_level).max(0.0);
                        let capped_bw = if scaled_bw >= u64::MAX as f64 {
                            u64::MAX
                        } else {
                            scaled_bw as u64
                        };
                        selector.select(adapt_set, capped_bw)
                    }
                }
            }
        };

        if let Some(stats) = guard.streams.get_mut(adapt_set.id()) {
            stats.segments_count += 1;
        }

        rep
    }

    /// Updates smoothed download rate for stream `id`
    /// (`PredictiveAdaptationLogic::updateDownloadRate`).
    pub fn update_download_rate(
        &self,
        id: &AdaptiveId,
        dl_size: usize,
        time: VlcTick,
        _delay: VlcTick,
    ) {
        if time <= 0 {
            return;
        }
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(stats) = guard.streams.get_mut(id) {
            let bps_u128 =
                (CLOCK_FREQ as u128).saturating_mul(dl_size as u128).saturating_mul(8)
                    / (time as u128);
            let bps = bps_u128.min(u128::from(u32::MAX)) as u32;
            stats.last_download_rate = stats.average.push(bps);
        }
    }

    /// Processes a [`TrackerEvent`] (`PredictiveAdaptationLogic::trackerEvent`).
    pub fn tracker_event(&self, event: &TrackerEvent) {
        match event {
            TrackerEvent::RepresentationSwitch { prev, next } => {
                let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(p) = prev {
                    let bw = p.bandwidth().min(u64::from(u32::MAX)) as u32;
                    guard.used_bps = guard.used_bps.saturating_sub(bw);
                }
                if let Some(n) = next {
                    let bw = n.bandwidth().min(u64::from(u32::MAX)) as u32;
                    guard.used_bps = guard.used_bps.saturating_add(bw);
                }
            }
            TrackerEvent::BufferingStateUpdate { id, enabled } => {
                let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
                if *enabled {
                    guard.streams.entry(id.clone()).or_default();
                } else {
                    guard.streams.remove(id);
                }
            }
            TrackerEvent::BufferingLevelChange {
                id,
                current,
                target,
                ..
            } => {
                let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
                let stats = guard.streams.entry(id.clone()).or_default();
                stats.buffering_level = *current;
                stats.buffering_target = *target;
            }
            TrackerEvent::SegmentChange { id, duration, .. } => {
                let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
                let stats = guard.streams.entry(id.clone()).or_default();
                stats.last_duration = *duration;
            }
            _ => {}
        }
    }

    /// Returns a snapshot of the stream's predictive statistics, if active.
    pub fn stream_stats(&self, id: &AdaptiveId) -> Option<PredictiveStats> {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.streams.get(id).cloned()
    }

    /// Returns total bandwidth currently accounted across active representations (bps).
    pub fn used_bps(&self) -> u32 {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.used_bps
    }
}

impl AdaptationLogic for PredictiveAdaptationLogic {
    fn get_next_representation(
        &self,
        adapt_set: &BaseAdaptationSet,
        prev_rep: Option<&BaseRepresentation>,
    ) -> Option<BaseRepresentation> {
        Self::get_next_representation(self, adapt_set, prev_rep)
    }

    fn update_download_rate(
        &self,
        id: &AdaptiveId,
        dl_size: usize,
        time: VlcTick,
        delay: VlcTick,
    ) {
        Self::update_download_rate(self, id, dl_size, time, delay);
    }

    fn tracker_event(&self, event: &TrackerEvent) {
        Self::tracker_event(self, event);
    }

    fn set_max_device_resolution(&self, width: i32, height: i32) {
        Self::set_max_device_resolution(self, width, height);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_video_set(id: &str) -> BaseAdaptationSet {
        let mut set = BaseAdaptationSet::new(AdaptiveId::new(id));
        set.add_representation(BaseRepresentation::new(500_000, 640, 360));
        set.add_representation(BaseRepresentation::new(1_500_000, 1280, 720));
        set.add_representation(BaseRepresentation::new(4_000_000, 1920, 1080));
        set
    }

    #[test]
    fn startup_phase_selects_highest_within_device_resolution() {
        let logic = PredictiveAdaptationLogic::new();
        logic.set_max_device_resolution(1280, 720);
        let set = make_video_set("video");

        // Stream not yet registered -> highest allowed by resolution (720p).
        let first = logic.get_next_representation(&set, None).unwrap();
        assert_eq!(first.bandwidth(), 1_500_000);

        // Register stream and supply download rate; first 3 selections remain in startup.
        logic.tracker_event(&TrackerEvent::BufferingStateUpdate {
            id: AdaptiveId::new("video"),
            enabled: true,
        });
        logic.update_download_rate(&AdaptiveId::new("video"), 250_000, vlc_tick_from_sec(1), 0);

        for expected_count in 1..=3 {
            let rep = logic.get_next_representation(&set, Some(&first)).unwrap();
            assert_eq!(rep.bandwidth(), 1_500_000);
            assert_eq!(
                logic.stream_stats(&AdaptiveId::new("video")).unwrap().segments_count(),
                expected_count
            );
        }
        assert!(!logic.stream_stats(&AdaptiveId::new("video")).unwrap().starting());
    }

    #[test]
    fn buffering_level_thresholds_hold_step_down_and_scale() {
        let logic = PredictiveAdaptationLogic::new();
        let vid_id = AdaptiveId::new("video");
        let aud_id = AdaptiveId::new("audio");
        let set = make_video_set("video");
        let rep_1500k = BaseRepresentation::new(1_500_000, 1280, 720);
        let rep_4000k = BaseRepresentation::new(4_000_000, 1920, 1080);

        logic.tracker_event(&TrackerEvent::BufferingStateUpdate {
            id: vid_id.clone(),
            enabled: true,
        });
        logic.tracker_event(&TrackerEvent::BufferingStateUpdate {
            id: aud_id.clone(),
            enabled: true,
        });

        // Exit startup for video.
        logic.update_download_rate(&vid_id, 500_000, vlc_tick_from_sec(1), 0);
        for _ in 0..3 {
            let _ = logic.get_next_representation(&set, Some(&rep_1500k));
        }
        // Peer stream advertises 6 Mbps available bandwidth.
        logic.update_download_rate(&aud_id, 750_000, vlc_tick_from_sec(1), 0);
        logic.update_download_rate(&aud_id, 750_000, vlc_tick_from_sec(1), 0);

        // Hold zone: 0.5 < f_buffering_level <= 0.8 keeps prev_rep.
        logic.tracker_event(&TrackerEvent::BufferingLevelChange {
            id: vid_id.clone(),
            minimum: 0,
            maximum: 100,
            current: 65,
            target: 100,
        });
        let held = logic.get_next_representation(&set, Some(&rep_1500k)).unwrap();
        assert_eq!(held.bandwidth(), 1_500_000);

        // High zone: > 0.8 scales up when peer max_bitrate + prev bandwidth allows higher rep.
        logic.tracker_event(&TrackerEvent::BufferingLevelChange {
            id: vid_id.clone(),
            minimum: 0,
            maximum: 100,
            current: 90,
            target: 100,
        });
        let high = logic.get_next_representation(&set, Some(&rep_1500k)).unwrap();
        assert_eq!(high.bandwidth(), 4_000_000); // 6M + 1.5M = 7.5M selects 4M rep

        // Low zone: <= 0.5 with last_duration = 1 (2 * 1 = 2 > 0.1) scales available bw (10M * 0.1 = 1M -> 500 kbps).
        logic.tracker_event(&TrackerEvent::SegmentChange {
            id: vid_id.clone(),
            sequence: 1,
            display_time: 0,
            start_time: 0,
            duration: 1,
        });
        logic.tracker_event(&TrackerEvent::BufferingLevelChange {
            id: vid_id.clone(),
            minimum: 0,
            maximum: 100,
            current: 10,
            target: 100,
        });
        let low = logic.get_next_representation(&set, Some(&rep_4000k)).unwrap();
        assert_eq!(low.bandwidth(), 500_000);

        // Low zone with f_buffering_level > 2 * last_duration steps down one level via selector.lower().
        logic.tracker_event(&TrackerEvent::SegmentChange {
            id: vid_id,
            sequence: 2,
            display_time: 0,
            start_time: 0,
            duration: 0,
        });
        let stepped = logic.get_next_representation(&set, Some(&rep_4000k)).unwrap();
        assert_eq!(stepped.bandwidth(), 1_500_000);
    }

    #[test]
    fn tracker_events_update_used_bps_and_stream_lifecycle() {
        let logic = PredictiveAdaptationLogic::new();
        let id = AdaptiveId::new("main");
        let rep_low = BaseRepresentation::new(500_000, 640, 360);
        let rep_mid = BaseRepresentation::new(1_500_000, 1280, 720);

        logic.tracker_event(&TrackerEvent::RepresentationSwitch {
            prev: None,
            next: Some(rep_low.clone()),
        });
        assert_eq!(logic.used_bps(), 500_000);

        logic.tracker_event(&TrackerEvent::RepresentationSwitch {
            prev: Some(rep_low),
            next: Some(rep_mid),
        });
        assert_eq!(logic.used_bps(), 1_500_000);

        logic.tracker_event(&TrackerEvent::BufferingStateUpdate {
            id: id.clone(),
            enabled: true,
        });
        assert!(logic.stream_stats(&id).is_some());

        logic.tracker_event(&TrackerEvent::BufferingStateUpdate {
            id: id.clone(),
            enabled: false,
        });
        assert!(logic.stream_stats(&id).is_none());
    }

    #[test]
    fn moving_average_vhf_converges_and_rejects_zero_window() {
        assert!(MovingAverage::new(0).is_err());

        let mut ma = MovingAverage::new(4).unwrap();
        // First sample with previous=0, delta_max=0, diff_sum=1_000_000 -> alpha=0 -> 1_000_000.
        let r1 = ma.push(1_000_000);
        assert_eq!(r1, 1_000_000);
        // Second sample: delta_max=1_000_000, diff_sum=2_000_000 -> alpha=0.165 -> 1_835_000.
        let r2 = ma.push(2_000_000);
        assert_eq!(r2, 1_835_000);
        assert_eq!(ma.current(), 1_835_000);
    }
}
