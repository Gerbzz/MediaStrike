//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/logic/RateBasedAdaptationLogic.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/logic/RateBasedAdaptationLogic.cpp` (and companion
//!   `RateBasedAdaptationLogic.h`, `AbstractAdaptationLogic.h`, `Representationselectors.cpp`,
//!   `MovingAverage.hpp`, `SegmentTracker.hpp`)
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::VecDeque;
use std::sync::Mutex;

use crate::prelude::*;

/// Minimum accumulated download duration before updating the rate estimate
/// (`VLC_TICK_FROM_MS(250)`).
pub const RATE_OBSERVATION_WINDOW: VlcTick = vlc_tick_from_ms(250);

/// Default observation count for the Vertical Horizontal Filter moving average.
pub const DEFAULT_MOVING_AVERAGE_OBS: usize = 10;

/// Numerator of the conservative bandwidth safety factor (`3 / 4`).
pub const BANDWIDTH_SAFETY_NUM: u64 = 3;

/// Denominator of the conservative bandwidth safety factor (`3 / 4`).
pub const BANDWIDTH_SAFETY_DEN: u64 = 4;

/// Adaptation logic selector variants (`AbstractAdaptationLogic::LogicType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LogicType {
    #[default]
    Default,
    AlwaysBest,
    AlwaysLowest,
    RateBased,
    FixedRate,
    Predictive,
    NearOptimal,
}

/// Stream identifier (`adaptive::ID`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct StreamId(pub String);

impl StreamId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }
}

/// Media representation descriptor (`adaptive::playlist::BaseRepresentation`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Representation {
    pub id: String,
    pub bandwidth: u64,
    pub width: i32,
    pub height: i32,
}

impl Representation {
    pub fn new(id: impl Into<String>, bandwidth: u64, width: i32, height: i32) -> Self {
        Self {
            id: id.into(),
            bandwidth,
            width,
            height,
        }
    }

    pub fn bandwidth(&self) -> u64 {
        self.bandwidth
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }
}

/// Collection of representations in an adaptation set (`adaptive::playlist::BaseAdaptationSet`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AdaptationSet {
    pub representations: Vec<Representation>,
}

impl AdaptationSet {
    pub fn new(representations: Vec<Representation>) -> Self {
        Self { representations }
    }

    pub fn representations(&self) -> &[Representation] {
        &self.representations
    }

    pub fn is_empty(&self) -> bool {
        self.representations.is_empty()
    }
}

/// Events emitted by `SegmentTracker` (`adaptive::TrackerEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum TrackerEvent {
    Discontinuity {
        sequence_number: u64,
    },
    SegmentGap,
    RepresentationSwitch {
        prev: Option<Representation>,
        next: Option<Representation>,
    },
    RepresentationUpdated,
    RepresentationUpdateFailed,
    FormatChange,
    SegmentChange,
    BufferingStateUpdate,
    BufferingLevelChange,
    PositionChange {
        resume_time: VlcTick,
    },
}

/// Representation selector honoring maximum device dimensions and bitrate bounds
/// (`adaptive::logic::RepresentationSelector`).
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
    pub fn new(max_width: i32, max_height: i32) -> Self {
        Self {
            max_width,
            max_height,
        }
    }

    /// Returns the first (lowest) representation in `adapt_set`.
    pub fn lowest<'a>(&self, adapt_set: &'a AdaptationSet) -> Option<&'a Representation> {
        adapt_set.representations.first()
    }

    /// Returns the highest representation fitting within `max_width` x `max_height`,
    /// or `lowest(adapt_set)` if none fit.
    pub fn highest<'a>(&self, adapt_set: &'a AdaptationSet) -> Option<&'a Representation> {
        for rep in adapt_set.representations.iter().rev() {
            if rep.width <= self.max_width && rep.height <= self.max_height {
                return Some(rep);
            }
        }
        self.lowest(adapt_set)
    }

    /// Selects the highest-bandwidth representation within device resolution limits
    /// (`select(BaseAdaptationSet *)`).
    pub fn select<'a>(&self, adapt_set: &'a AdaptationSet) -> Option<&'a Representation> {
        self.select_with_bitrate(adapt_set, u64::MAX)
    }

    /// Selects the highest-bandwidth representation strictly below `bitrate` within
    /// device resolution limits, falling back to the lowest-bandwidth representation
    /// (`select(BaseAdaptationSet *, uint64_t)`).
    pub fn select_with_bitrate<'a>(
        &self,
        adapt_set: &'a AdaptationSet,
        bitrate: u64,
    ) -> Option<&'a Representation> {
        self.select_range(&adapt_set.representations, 0, bitrate)
    }

    fn select_range<'a>(
        &self,
        reps: &'a [Representation],
        mut min_bitrate: u64,
        max_bitrate: u64,
    ) -> Option<&'a Representation> {
        let mut candidate: Option<&'a Representation> = None;
        let mut lowest: Option<&'a Representation> = None;

        for rep in reps {
            match lowest {
                None => lowest = Some(rep),
                Some(l) if rep.bandwidth < l.bandwidth => lowest = Some(rep),
                _ => {}
            }

            if rep.width > self.max_width || rep.height > self.max_height {
                continue;
            }

            if rep.bandwidth < max_bitrate && rep.bandwidth > min_bitrate {
                candidate = Some(rep);
                min_bitrate = rep.bandwidth;
            }
        }

        candidate.or(lowest)
    }
}

/// Vertical Horizontal Filter (VHF) adaptive moving average (`adaptive::MovingAverage<size_t>`).
#[derive(Debug, Clone, PartialEq)]
pub struct MovingAverage {
    values: VecDeque<u64>,
    previous: u64,
    max_obs: usize,
    avg: u64,
}

impl Default for MovingAverage {
    fn default() -> Self {
        Self {
            values: VecDeque::with_capacity(DEFAULT_MOVING_AVERAGE_OBS),
            previous: 0,
            max_obs: DEFAULT_MOVING_AVERAGE_OBS,
            avg: 0,
        }
    }
}

impl MovingAverage {
    /// Creates a `MovingAverage` with an observation window of `max_obs` samples.
    pub fn new(max_obs: usize) -> VlcResult<Self> {
        if max_obs < 1 {
            return Err(VlcError::InvalidArg(
                "MovingAverage requires at least 1 observation".to_string(),
            ));
        }
        Ok(Self {
            values: VecDeque::with_capacity(max_obs),
            previous: 0,
            max_obs,
            avg: 0,
        })
    }

    /// Pushes a new bitrate sample and returns the updated VHF moving average.
    pub fn push(&mut self, value: u64) -> u64 {
        if self.values.len() >= self.max_obs {
            if let Some(front) = self.values.pop_front() {
                self.previous = front;
            }
        }
        self.values.push_back(value);

        let mut omin = value;
        let mut omax = value;
        let mut diff_sum: u64 = 0;
        let mut prev = self.previous;

        for &n in &self.values {
            if n < omin {
                omin = n;
            }
            if n > omax {
                omax = n;
            }
            diff_sum = diff_sum.saturating_add(n.abs_diff(prev));
            prev = n;
        }

        let deltamax = omax.saturating_sub(omin);
        let alpha = if diff_sum != 0 {
            0.33 * (deltamax as f64 / diff_sum as f64)
        } else {
            0.5
        };

        let last = self.values.back().copied().unwrap_or(value);
        let next_avg = alpha * (self.avg as f64) + (1.0 - alpha) * (last as f64);
        self.avg = if next_avg <= 0.0 || !next_avg.is_finite() {
            0
        } else if next_avg >= u64::MAX as f64 {
            u64::MAX
        } else {
            next_avg as u64
        };
        self.avg
    }

    pub fn current(&self) -> u64 {
        self.avg
    }
}

/// Common trait for adaptive bitrate selection logics (`AbstractAdaptationLogic`).
pub trait AdaptationLogic {
    fn get_next_representation<'a>(
        &self,
        adapt_set: Option<&'a AdaptationSet>,
        cur_rep: Option<&Representation>,
    ) -> Option<&'a Representation>;

    fn update_download_rate(
        &mut self,
        _id: &StreamId,
        _size: usize,
        _time: VlcTick,
        _position: VlcTick,
    ) {
    }

    fn tracker_event(&mut self, _event: &TrackerEvent) {}

    fn set_max_device_resolution(&mut self, width: i32, height: i32);
}

#[derive(Debug, Default)]
struct RateState {
    bps_avg: u64,
    current_bps: u64,
    used_bps: u64,
    average: MovingAverage,
}

/// Rate-based adaptation logic estimating available bandwidth over 250ms windows
/// (`adaptive::logic::RateBasedAdaptationLogic`).
#[derive(Debug)]
pub struct RateBasedAdaptationLogic {
    state: Mutex<RateState>,
    dl_size: u64,
    dl_length: VlcTick,
    max_width: i32,
    max_height: i32,
}

impl Default for RateBasedAdaptationLogic {
    fn default() -> Self {
        Self::new()
    }
}

impl RateBasedAdaptationLogic {
    /// Creates a new `RateBasedAdaptationLogic` with zeroed bandwidth counters and
    /// unconstrained device resolution.
    pub fn new() -> Self {
        Self {
            state: Mutex::new(RateState::default()),
            dl_size: 0,
            dl_length: 0,
            max_width: i32::MAX,
            max_height: i32::MAX,
        }
    }

    /// Returns the most recent moving-average bandwidth estimate in bits/sec.
    pub fn bps_avg(&self) -> u64 {
        self.state
            .lock()
            .map(|g| g.bps_avg)
            .unwrap_or(0)
    }

    /// Returns the current conservative target bandwidth (`bps_avg * 3 / 4`) in bits/sec.
    pub fn current_bps(&self) -> u64 {
        self.state
            .lock()
            .map(|g| g.current_bps)
            .unwrap_or(0)
    }

    /// Returns the bandwidth currently accounted to active representations in bits/sec.
    pub fn used_bps(&self) -> u64 {
        self.state
            .lock()
            .map(|g| g.used_bps)
            .unwrap_or(0)
    }

    pub fn max_width(&self) -> i32 {
        self.max_width
    }

    pub fn max_height(&self) -> i32 {
        self.max_height
    }
}

impl AdaptationLogic for RateBasedAdaptationLogic {
    fn get_next_representation<'a>(
        &self,
        adapt_set: Option<&'a AdaptationSet>,
        cur_rep: Option<&Representation>,
    ) -> Option<&'a Representation> {
        let adapt_set = adapt_set?;

        let (current_bps, used_bps) = match self.state.lock() {
            Ok(guard) => (guard.current_bps, guard.used_bps),
            Err(poisoned) => {
                let guard = poisoned.into_inner();
                (guard.current_bps, guard.used_bps)
            }
        };

        let cur_bw = cur_rep.map_or(0, Representation::bandwidth);
        let avail_bps = current_bps
            .saturating_add(cur_bw)
            .saturating_sub(used_bps);

        let selector = RepresentationSelector::new(self.max_width, self.max_height);
        selector
            .select_with_bitrate(adapt_set, avail_bps)
            .or_else(|| selector.select(adapt_set))
    }

    fn update_download_rate(
        &mut self,
        _id: &StreamId,
        size: usize,
        time: VlcTick,
        _position: VlcTick,
    ) {
        if time <= 0 {
            return;
        }

        // Accumulate up to observation window.
        self.dl_length = self.dl_length.saturating_add(time);
        self.dl_size = self.dl_size.saturating_add(size as u64);

        if self.dl_length < RATE_OBSERVATION_WINDOW {
            return;
        }

        let bps_u128 = (CLOCK_FREQ as u128)
            .saturating_mul(self.dl_size as u128)
            .saturating_mul(8)
            / (self.dl_length as u128);
        let bps = u64::try_from(bps_u128).unwrap_or(u64::MAX);

        let mut guard = match self.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };

        let bps_avg = guard.average.push(bps);
        guard.bps_avg = bps_avg;
        guard.current_bps = (bps_avg / BANDWIDTH_SAFETY_DEN)
            .saturating_mul(BANDWIDTH_SAFETY_NUM)
            .saturating_add(
                ((bps_avg % BANDWIDTH_SAFETY_DEN) * BANDWIDTH_SAFETY_NUM) / BANDWIDTH_SAFETY_DEN,
            );
        self.dl_size = 0;
        self.dl_length = 0;
    }

    fn tracker_event(&mut self, event: &TrackerEvent) {
        if let TrackerEvent::RepresentationSwitch { prev, next } = event {
            let mut guard = match self.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            if let Some(prev_rep) = prev {
                guard.used_bps = guard.used_bps.saturating_sub(prev_rep.bandwidth);
            }
            if let Some(next_rep) = next {
                guard.used_bps = guard.used_bps.saturating_add(next_rep.bandwidth);
            }
        }
    }

    fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        self.max_width = if width > 0 { width } else { i32::MAX };
        self.max_height = if height > 0 { height } else { i32::MAX };
    }
}

/// Fixed-rate adaptation logic selecting representations against a constant bitrate ceiling
/// (`adaptive::logic::FixedRateAdaptationLogic`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FixedRateAdaptationLogic {
    current_bps: u64,
    max_width: i32,
    max_height: i32,
}

impl FixedRateAdaptationLogic {
    pub fn new(bps: u64) -> Self {
        Self {
            current_bps: bps,
            max_width: i32::MAX,
            max_height: i32::MAX,
        }
    }

    pub fn current_bps(&self) -> u64 {
        self.current_bps
    }

    pub fn max_width(&self) -> i32 {
        self.max_width
    }

    pub fn max_height(&self) -> i32 {
        self.max_height
    }
}

impl AdaptationLogic for FixedRateAdaptationLogic {
    fn get_next_representation<'a>(
        &self,
        adapt_set: Option<&'a AdaptationSet>,
        _cur_rep: Option<&Representation>,
    ) -> Option<&'a Representation> {
        let adapt_set = adapt_set?;
        let selector = RepresentationSelector::new(self.max_width, self.max_height);
        selector
            .select_with_bitrate(adapt_set, self.current_bps)
            .or_else(|| selector.select(adapt_set))
    }

    fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        self.max_width = if width > 0 { width } else { i32::MAX };
        self.max_height = if height > 0 { height } else { i32::MAX };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_adaptation_set() -> AdaptationSet {
        AdaptationSet::new(vec![
            Representation::new("low", 500_000, 640, 360),
            Representation::new("mid", 1_500_000, 1280, 720),
            Representation::new("high", 4_000_000, 1920, 1080),
            Representation::new("uhd", 8_000_000, 3840, 2160),
        ])
    }

    #[test]
    fn test_observation_window_and_rate_estimation() {
        let mut logic = RateBasedAdaptationLogic::new();
        let id = StreamId::new("video");

        // Zero-duration sample is ignored.
        logic.update_download_rate(&id, 500_000, 0, VLC_TICK_INVALID);
        assert_eq!(logic.bps_avg(), 0);
        assert_eq!(logic.current_bps(), 0);

        // Sub-250ms samples accumulate without triggering estimation.
        logic.update_download_rate(&id, 100_000, vlc_tick_from_ms(100), VLC_TICK_INVALID);
        assert_eq!(logic.bps_avg(), 0);
        assert_eq!(logic.current_bps(), 0);

        // Crossing 250ms triggers estimation:
        // total bytes = 250_000, total time = 250 ms = 0.25s => 8_000_000 bps.
        // First MovingAverage push has previous=0, diff_sum=8_000_000, deltamax=0 => alpha=0.0,
        // so bps_avg = 8_000_000 and current_bps = 8_000_000 * 3 / 4 = 6_000_000.
        logic.update_download_rate(&id, 150_000, vlc_tick_from_ms(150), VLC_TICK_INVALID);
        assert_eq!(logic.bps_avg(), 8_000_000);
        assert_eq!(logic.current_bps(), 6_000_000);

        // Accumulator reset check: another short 100ms sample must not immediately recompute.
        logic.update_download_rate(&id, 100_000, vlc_tick_from_ms(100), VLC_TICK_INVALID);
        assert_eq!(logic.bps_avg(), 8_000_000);
    }

    #[test]
    fn test_representation_selection_and_resolution_cap() {
        let adapt_set = sample_adaptation_set();
        let mut logic = RateBasedAdaptationLogic::new();
        let id = StreamId::new("video");

        assert!(logic.get_next_representation(None, None).is_none());
        assert!(logic
            .get_next_representation(Some(&AdaptationSet::default()), None)
            .is_none());

        // Drive current_bps above 4_000_000 bps:
        // 1_000_000 bytes in 250ms => 32_000_000 bps -> avg 16_000_000 -> current 12_000_000.
        logic.update_download_rate(&id, 1_000_000, vlc_tick_from_ms(250), VLC_TICK_INVALID);
        let rep = logic
            .get_next_representation(Some(&adapt_set), None)
            .expect("should select representation");
        assert_eq!(rep.id, "uhd");

        // Cap device resolution to 720p; UHD and 1080p must be skipped.
        logic.set_max_device_resolution(1280, 720);
        let rep_capped = logic
            .get_next_representation(Some(&adapt_set), None)
            .expect("should select capped representation");
        assert_eq!(rep_capped.id, "mid");

        // Reset resolution to unconstrained with <= 0 values.
        logic.set_max_device_resolution(0, -1);
        assert_eq!(logic.max_width(), i32::MAX);
        assert_eq!(logic.max_height(), i32::MAX);
    }

    #[test]
    fn test_tracker_event_used_bps_accounting() {
        let adapt_set = sample_adaptation_set();
        let mut logic = RateBasedAdaptationLogic::new();
        let id = StreamId::new("video");

        // 125_000 bytes in 250ms => 4_000_000 bps => current_bps = 3_000_000.
        logic.update_download_rate(&id, 125_000, vlc_tick_from_ms(250), VLC_TICK_INVALID);
        assert_eq!(logic.current_bps(), 3_000_000);

        let low = adapt_set.representations[0].clone();
        let mid = adapt_set.representations[1].clone();

        // Switch from None -> mid (used_bps = 1_500_000).
        logic.tracker_event(&TrackerEvent::RepresentationSwitch {
            prev: None,
            next: Some(mid.clone()),
        });
        assert_eq!(logic.used_bps(), 1_500_000);

        // With cur_rep = mid: avail = 3_000_000 + 1_500_000 - 1_500_000 = 3_000_000 -> selects mid.
        let rep_with_cur = logic
            .get_next_representation(Some(&adapt_set), Some(&mid))
            .expect("should select mid");
        assert_eq!(rep_with_cur.id, "mid");

        // With cur_rep = None (e.g. a second stream): avail = 3_000_000 - 1_500_000 = 1_500_000.
        // Strict `< max_bitrate` skips mid (1_500_000) and picks low (500_000).
        let rep_other_stream = logic
            .get_next_representation(Some(&adapt_set), None)
            .expect("should select low");
        assert_eq!(rep_other_stream.id, "low");

        // Switch mid -> low (used_bps = 500_000), then low -> None (used_bps = 0).
        logic.tracker_event(&TrackerEvent::RepresentationSwitch {
            prev: Some(mid),
            next: Some(low.clone()),
        });
        assert_eq!(logic.used_bps(), 500_000);
        logic.tracker_event(&TrackerEvent::RepresentationSwitch {
            prev: Some(low),
            next: None,
        });
        assert_eq!(logic.used_bps(), 0);
    }

    #[test]
    fn test_fixed_rate_adaptation_logic() {
        let adapt_set = sample_adaptation_set();
        let mut logic = FixedRateAdaptationLogic::new(2_000_000);
        assert_eq!(logic.current_bps(), 2_000_000);

        assert!(logic.get_next_representation(None, None).is_none());

        let rep = logic
            .get_next_representation(Some(&adapt_set), None)
            .expect("should select mid");
        assert_eq!(rep.id, "mid");

        // update_download_rate and tracker_event are no-ops for fixed rate logic.
        logic.update_download_rate(&StreamId::new("v"), 10_000_000, vlc_tick_from_ms(500), 0);
        logic.tracker_event(&TrackerEvent::RepresentationSwitch {
            prev: None,
            next: Some(rep.clone()),
        });
        assert_eq!(logic.current_bps(), 2_000_000);

        // Enforce 360p cap -> falls back to low.
        logic.set_max_device_resolution(640, 360);
        let rep_low = logic
            .get_next_representation(Some(&adapt_set), None)
            .expect("should select low");
        assert_eq!(rep_low.id, "low");
    }

    #[test]
    fn test_moving_average_vhf_behavior() {
        assert_eq!(
            MovingAverage::new(0),
            Err(VlcError::InvalidArg(
                "MovingAverage requires at least 1 observation".to_string()
            ))
        );

        let mut ma = MovingAverage::new(3).expect("valid window");
        // Push 1000: prev=0, values=[1000], min=1000, max=1000, diff_sum=1000, deltamax=0 => alpha=0
        // avg = 0*0 + 1*1000 = 1000.
        assert_eq!(ma.push(1000), 1000);
        // Push 1000: prev=0, values=[1000, 1000], min=1000, max=1000, diff_sum=1000, deltamax=0 => alpha=0
        // avg = 1000.
        assert_eq!(ma.push(1000), 1000);
        // Push 2000: prev=0, values=[1000, 1000, 2000], min=1000, max=2000, deltamax=1000, diff_sum=2000
        // alpha = 0.33 * 0.5 = 0.165 => avg = 0.165*1000 + 0.835*2000 = 1835.
        assert_eq!(ma.push(2000), 1835);
    }
}
