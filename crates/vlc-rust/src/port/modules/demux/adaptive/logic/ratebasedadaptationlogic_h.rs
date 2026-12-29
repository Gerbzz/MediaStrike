//! Pure-Rust port of `videolan/vlc`
//! [`modules/demux/adaptive/logic/RateBasedAdaptationLogic.h`](https://code.videolan.org/videolan/vlc/-/blob/master/modules/demux/adaptive/logic/RateBasedAdaptationLogic.h)
//! (including the corresponding `RateBasedAdaptationLogic` and
//! `FixedRateAdaptationLogic` behavior from `RateBasedAdaptationLogic.cpp`).
//!
//! Copyright (C) 2010 - 2011 Klagenfurt University
//! Authors: Christopher Mueller, Christian Timmerer
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version.
//!
//! Provides rate-based adaptive bitrate selection using a Vertical Horizontal
//! Filter moving average over observed chunk download rates, as well as a
//! fixed-rate adaptation strategy.

use std::collections::VecDeque;
use std::fmt;
use std::sync::Mutex;

use crate::prelude::*;

/// Minimum download observation window accumulated before updating the rate
/// estimator (`VLC_TICK_FROM_MS(250)`).
pub const RATE_OBSERVATION_WINDOW: VlcTick = vlc_tick_from_ms(250);

/// Default sliding window size for [`MovingAverage`] (`MovingAverage(unsigned = 10)`).
pub const DEFAULT_MOVING_AVERAGE_WINDOW: usize = 10;

/// Identifier for an adaptive stream or resource (`adaptive::ID`).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct AdaptiveId(String);

impl AdaptiveId {
    /// Creates an identifier from a string (`ID(const std::string &)`).
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Creates an identifier from a numeric value (`ID(uint64_t)`).
    pub fn from_u64(id: u64) -> Self {
        if id == 0 {
            Self(String::new())
        } else {
            Self(id.to_string())
        }
    }

    /// Returns the identifier string (`ID::str()`).
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns `true` if the identifier is non-empty (`ID::isValid()`).
    pub fn is_valid(&self) -> bool {
        !self.0.is_empty()
    }
}

impl fmt::Display for AdaptiveId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Lightweight safe handle representing a parent VLC object (`vlc_object_t *`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcObjectHandle {
    pub id: u64,
    pub name: String,
    pub meta: VlcMeta,
}

impl VlcObjectHandle {
    /// Creates a named object handle.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            meta: VlcMeta::new(),
        }
    }
}

/// Summary descriptor for an adaptive media representation
/// (`adaptive::playlist::BaseRepresentation`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BaseRepresentation {
    pub id: AdaptiveId,
    pub bandwidth: u64,
    pub width: i32,
    pub height: i32,
}

impl BaseRepresentation {
    /// Creates a representation descriptor with the given ID, bitrate (bps),
    /// and video dimensions.
    pub fn new(id: AdaptiveId, bandwidth: u64, width: i32, height: i32) -> Self {
        Self {
            id,
            bandwidth,
            width,
            height,
        }
    }

    /// Returns the representation bitrate in bits per second (`getBandwidth()`).
    pub const fn bandwidth(&self) -> u64 {
        self.bandwidth
    }

    /// Returns the representation video width (`getWidth()`).
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Returns the representation video height (`getHeight()`).
    pub const fn height(&self) -> i32 {
        self.height
    }
}

/// Collection of alternative representations for a media component
/// (`adaptive::playlist::BaseAdaptationSet`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BaseAdaptationSet {
    pub id: AdaptiveId,
    pub representations: Vec<BaseRepresentation>,
}

impl BaseAdaptationSet {
    /// Creates an adaptation set with the given ID and candidate representations.
    pub fn new(id: AdaptiveId, representations: Vec<BaseRepresentation>) -> Self {
        Self {
            id,
            representations,
        }
    }

    /// Returns a slice of candidate representations (`getRepresentations()`).
    pub fn representations(&self) -> &[BaseRepresentation] {
        &self.representations
    }
}

/// Event kinds emitted by `SegmentTracker` (`adaptive::TrackerEvent::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TrackerEventType {
    Discontinuity,
    SegmentGap,
    RepresentationSwitch,
    RepresentationUpdated,
    RepresentationUpdateFailed,
    FormatChange,
    SegmentChange,
    BufferingStateUpdate,
    BufferingLevelChange,
    PositionChange,
}

/// Segment tracker notification payload (`adaptive::TrackerEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum TrackerEvent {
    Discontinuity {
        sequence_number: u64,
    },
    SegmentGap,
    RepresentationSwitch {
        prev: Option<BaseRepresentation>,
        next: Option<BaseRepresentation>,
    },
    RepresentationUpdated {
        rep: AdaptiveId,
    },
    RepresentationUpdateFailed {
        rep: AdaptiveId,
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

impl TrackerEvent {
    /// Returns the event discriminant (`TrackerEvent::getType()`).
    pub const fn event_type(&self) -> TrackerEventType {
        match self {
            Self::Discontinuity { .. } => TrackerEventType::Discontinuity,
            Self::SegmentGap => TrackerEventType::SegmentGap,
            Self::RepresentationSwitch { .. } => TrackerEventType::RepresentationSwitch,
            Self::RepresentationUpdated { .. } => TrackerEventType::RepresentationUpdated,
            Self::RepresentationUpdateFailed { .. } => TrackerEventType::RepresentationUpdateFailed,
            Self::FormatChange => TrackerEventType::FormatChange,
            Self::SegmentChange { .. } => TrackerEventType::SegmentChange,
            Self::BufferingStateUpdate { .. } => TrackerEventType::BufferingStateUpdate,
            Self::BufferingLevelChange { .. } => TrackerEventType::BufferingLevelChange,
            Self::PositionChange { .. } => TrackerEventType::PositionChange,
        }
    }
}

/// Observer interface for chunk download throughput updates
/// (`adaptive::IDownloadRateObserver`).
pub trait DownloadRateObserver {
    /// Notifies the observer that `bytes` were downloaded over `duration`
    /// with associated `media_duration`.
    fn update_download_rate(
        &mut self,
        id: &AdaptiveId,
        bytes: usize,
        duration: VlcTick,
        media_duration: VlcTick,
    );
}

/// Listener interface for segment-tracker lifecycle events
/// (`adaptive::SegmentTrackerListenerInterface`).
pub trait SegmentTrackerListener {
    /// Handles a segment tracker event.
    fn tracker_event(&mut self, event: &TrackerEvent);
}

/// Core state shared by adaptation logic implementations
/// (`adaptive::logic::AbstractAdaptationLogic`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AbstractAdaptationLogic {
    obj: Option<VlcObjectHandle>,
    max_width: i32,
    max_height: i32,
}

impl AbstractAdaptationLogic {
    /// Constructs base adaptation logic state bound to an optional parent
    /// object (`AbstractAdaptationLogic(vlc_object_t *)`).
    pub fn new(obj: Option<VlcObjectHandle>) -> Self {
        Self {
            obj,
            max_width: i32::MAX,
            max_height: i32::MAX,
        }
    }

    /// Returns the associated parent object handle (`p_obj`), if any.
    pub fn object(&self) -> Option<&VlcObjectHandle> {
        self.obj.as_ref()
    }

    /// Returns the configured maximum device width (`maxwidth`).
    pub const fn max_width(&self) -> i32 {
        self.max_width
    }

    /// Returns the configured maximum device height (`maxheight`).
    pub const fn max_height(&self) -> i32 {
        self.max_height
    }

    /// Sets the maximum device resolution constraint (`setMaxDeviceResolution`).
    ///
    /// Non-positive values reset the corresponding axis to `i32::MAX`.
    pub fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        self.max_width = if width > 0 { width } else { i32::MAX };
        self.max_height = if height > 0 { height } else { i32::MAX };
    }

    /// Returns `true` if `(width, height)` fits within the configured maximum
    /// device resolution.
    pub const fn fits_max_resolution(&self, width: i32, height: i32) -> bool {
        width <= self.max_width && height <= self.max_height
    }
}

/// Trait matching the pure-virtual contract of
/// `adaptive::logic::AbstractAdaptationLogic`.
pub trait AdaptationLogic: DownloadRateObserver + SegmentTrackerListener {
    /// Selects the next representation from `adaptation_set` given `current`
    /// (`getNextRepresentation`).
    fn get_next_representation<'a>(
        &mut self,
        adaptation_set: &'a BaseAdaptationSet,
        current: Option<&'a BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation>;

    /// Returns a reference to the shared base adaptation logic state.
    fn base(&self) -> &AbstractAdaptationLogic;

    /// Returns a mutable reference to the shared base adaptation logic state.
    fn base_mut(&mut self) -> &mut AbstractAdaptationLogic;

    /// Updates the maximum device resolution constraint on the base state.
    fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        self.base_mut().set_max_device_resolution(width, height);
    }
}

/// Representation selector enforcing bitrate and resolution bounds
/// (`adaptive::logic::RepresentationSelector`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct RepresentationSelector {
    max_width: i32,
    max_height: i32,
}

impl RepresentationSelector {
    const fn new(max_width: i32, max_height: i32) -> Self {
        Self {
            max_width,
            max_height,
        }
    }

    fn select_default<'a>(&self, adapt_set: &'a BaseAdaptationSet) -> Option<&'a BaseRepresentation> {
        self.select_with_bitrate(adapt_set, u64::MAX)
    }

    fn select_with_bitrate<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        bitrate: u64,
    ) -> Option<&'a BaseRepresentation> {
        self.select_range(adapt_set.representations(), 0, bitrate)
    }

    fn select_range<'a>(
        &self,
        reps: &'a [BaseRepresentation],
        mut min_bitrate: u64,
        max_bitrate: u64,
    ) -> Option<&'a BaseRepresentation> {
        let mut candidate: Option<&'a BaseRepresentation> = None;
        let mut lowest: Option<&'a BaseRepresentation> = None;

        for rep in reps {
            if lowest.is_none_or(|low| rep.bandwidth < low.bandwidth) {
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

        candidate.or(lowest)
    }
}

/// Vertical Horizontal Filter (VHF) adaptive moving average
/// (`adaptive::MovingAverage<size_t>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovingAverage {
    values: VecDeque<usize>,
    previous: usize,
    max_obs: usize,
    avg: usize,
}

impl Default for MovingAverage {
    fn default() -> Self {
        Self {
            values: VecDeque::with_capacity(DEFAULT_MOVING_AVERAGE_WINDOW),
            previous: 0,
            max_obs: DEFAULT_MOVING_AVERAGE_WINDOW,
            avg: 0,
        }
    }
}

impl MovingAverage {
    /// Creates a new moving average with the specified observation window
    /// (`MovingAverage(unsigned nbobs)`).
    ///
    /// Returns [`VlcError::InvalidArg`] if `max_obs == 0`.
    pub fn try_new(max_obs: usize) -> VlcResult<Self> {
        if max_obs < 1 {
            return Err(VlcError::InvalidArg(
                "MovingAverage observation window must be at least 1".to_string(),
            ));
        }
        Ok(Self {
            values: VecDeque::with_capacity(max_obs),
            previous: 0,
            max_obs,
            avg: 0,
        })
    }

    /// Returns the configured observation window capacity (`maxobs`).
    pub const fn max_observations(&self) -> usize {
        self.max_obs
    }

    /// Returns the most recently computed moving average (`avg`).
    pub const fn current_average(&self) -> usize {
        self.avg
    }

    /// Pushes a new sample `v` and returns the updated moving average
    /// (`MovingAverage::push`).
    pub fn push(&mut self, v: usize) -> usize {
        if self.values.len() >= self.max_obs {
            if let Some(front) = self.values.pop_front() {
                self.previous = front;
            }
        }
        self.values.push_back(v);

        let mut omin = usize::MAX;
        let mut omax = 0usize;
        let mut prev = self.previous;
        let mut diff_sum = 0usize;

        for &sample in &self.values {
            omin = omin.min(sample);
            omax = omax.max(sample);
            diff_sum = diff_sum.saturating_add(sample.abs_diff(prev));
            prev = sample;
        }

        // Vertical Horizontal Filter: stability during observation window
        // scales `alpha` and controls how quickly the filter adapts.
        let delta_max = omax.saturating_sub(omin);
        let alpha = if diff_sum > 0 {
            0.33 * (delta_max as f64 / diff_sum as f64)
        } else {
            0.5
        };
        let last = self.values.back().copied().unwrap_or(v);
        let next_avg = alpha * (self.avg as f64) + (1.0 - alpha) * (last as f64);
        self.avg = if next_avg.is_finite() && next_avg >= 0.0 {
            next_avg as usize
        } else {
            0
        };
        self.avg
    }
}

#[derive(Debug, Default)]
struct RateBasedState {
    bps_avg: usize,
    current_bps: usize,
    used_bps: usize,
    average: MovingAverage,
    dl_size: usize,
    dl_length: VlcTick,
}

/// Rate-based adaptive bitrate selection logic
/// (`adaptive::logic::RateBasedAdaptationLogic`).
///
/// Accumulates chunk download bytes and durations across an observation window
/// of at least 250 ms, smooths estimated throughput via [`MovingAverage`], and
/// budgets 75% (`3 / 4`) of the smoothed estimate minus bandwidth already
/// consumed by active representations.
#[derive(Debug)]
pub struct RateBasedAdaptationLogic {
    base: AbstractAdaptationLogic,
    state: Mutex<RateBasedState>,
}

impl Default for RateBasedAdaptationLogic {
    fn default() -> Self {
        Self::new(None)
    }
}

impl RateBasedAdaptationLogic {
    /// Creates a new `RateBasedAdaptationLogic` instance
    /// (`RateBasedAdaptationLogic(vlc_object_t *)`).
    pub fn new(obj: Option<VlcObjectHandle>) -> Self {
        Self {
            base: AbstractAdaptationLogic::new(obj),
            state: Mutex::new(RateBasedState::default()),
        }
    }

    /// Selects the next representation matching available bandwidth and device
    /// resolution limits (`RateBasedAdaptationLogic::getNextRepresentation`).
    pub fn get_next_representation<'a>(
        &self,
        adaptation_set: Option<&'a BaseAdaptationSet>,
        current: Option<&'a BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation> {
        let adapt_set = adaptation_set?;

        let avail_bps: u64 = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let cur_bw = current.map_or(0usize, |rep| {
                usize::try_from(rep.bandwidth).unwrap_or(usize::MAX)
            });
            let total = guard.current_bps.saturating_add(cur_bw);
            total.saturating_sub(guard.used_bps) as u64
        };

        let selector = RepresentationSelector::new(self.base.max_width(), self.base.max_height());
        selector
            .select_with_bitrate(adapt_set, avail_bps)
            .or_else(|| selector.select_default(adapt_set))
    }

    /// Records a completed chunk download and updates the throughput estimate
    /// once [`RATE_OBSERVATION_WINDOW`] is reached
    /// (`RateBasedAdaptationLogic::updateDownloadRate`).
    pub fn update_download_rate(
        &self,
        _id: &AdaptiveId,
        size: usize,
        time: VlcTick,
        _media_duration: VlcTick,
    ) {
        if time <= 0 {
            return;
        }

        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.dl_length = guard.dl_length.saturating_add(time);
        guard.dl_size = guard.dl_size.saturating_add(size);

        if guard.dl_length < RATE_OBSERVATION_WINDOW {
            return;
        }

        let bps_u128 = (CLOCK_FREQ as u128)
            .saturating_mul(guard.dl_size as u128)
            .saturating_mul(8)
            / (guard.dl_length as u128);
        let bps = usize::try_from(bps_u128).unwrap_or(usize::MAX);

        let bps_avg = guard.average.push(bps);
        guard.bps_avg = bps_avg;
        guard.current_bps = (bps_avg / 4).saturating_mul(3).saturating_add((bps_avg % 4) * 3 / 4);
        guard.dl_size = 0;
        guard.dl_length = 0;
    }

    /// Updates tracked active bandwidth usage on representation switch events
    /// (`RateBasedAdaptationLogic::trackerEvent`).
    pub fn tracker_event(&self, event: &TrackerEvent) {
        if let TrackerEvent::RepresentationSwitch { prev, next } = event {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(prev_rep) = prev {
                let bw = usize::try_from(prev_rep.bandwidth).unwrap_or(usize::MAX);
                guard.used_bps = guard.used_bps.saturating_sub(bw);
            }
            if let Some(next_rep) = next {
                let bw = usize::try_from(next_rep.bandwidth).unwrap_or(usize::MAX);
                guard.used_bps = guard.used_bps.saturating_add(bw);
            }
        }
    }

    /// Updates the maximum device resolution constraint on the underlying base
    /// logic.
    pub fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        self.base.set_max_device_resolution(width, height);
    }

    /// Returns the most recent smoothed average bandwidth (`bpsAvg`).
    pub fn bps_avg(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .bps_avg
    }

    /// Returns the current usable bandwidth budget (`currentBps`, 75% of `bpsAvg`).
    pub fn current_bps(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .current_bps
    }

    /// Returns the sum of bandwidths currently consumed by active
    /// representations (`usedBps`).
    pub fn used_bps(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .used_bps
    }

    /// Returns the bytes accumulated in the current observation window (`dlsize`).
    pub fn pending_download_size(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .dl_size
    }

    /// Returns the elapsed ticks accumulated in the current observation window
    /// (`dllength`).
    pub fn pending_download_length(&self) -> VlcTick {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .dl_length
    }
}

impl DownloadRateObserver for RateBasedAdaptationLogic {
    fn update_download_rate(
        &mut self,
        id: &AdaptiveId,
        bytes: usize,
        duration: VlcTick,
        media_duration: VlcTick,
    ) {
        RateBasedAdaptationLogic::update_download_rate(self, id, bytes, duration, media_duration);
    }
}

impl SegmentTrackerListener for RateBasedAdaptationLogic {
    fn tracker_event(&mut self, event: &TrackerEvent) {
        RateBasedAdaptationLogic::tracker_event(self, event);
    }
}

impl AdaptationLogic for RateBasedAdaptationLogic {
    fn get_next_representation<'a>(
        &mut self,
        adaptation_set: &'a BaseAdaptationSet,
        current: Option<&'a BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation> {
        RateBasedAdaptationLogic::get_next_representation(self, Some(adaptation_set), current)
    }

    fn base(&self) -> &AbstractAdaptationLogic {
        &self.base
    }

    fn base_mut(&mut self) -> &mut AbstractAdaptationLogic {
        &mut self.base
    }
}

/// Fixed-rate adaptive bitrate selection logic
/// (`adaptive::logic::FixedRateAdaptationLogic`).
///
/// Always selects the highest representation within device resolution limits
/// whose bandwidth is strictly below the configured fixed `current_bps` budget.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FixedRateAdaptationLogic {
    base: AbstractAdaptationLogic,
    current_bps: usize,
}

impl FixedRateAdaptationLogic {
    /// Creates a new `FixedRateAdaptationLogic` with a fixed bitrate budget in
    /// bits per second (`FixedRateAdaptationLogic(vlc_object_t *, size_t)`).
    pub fn new(obj: Option<VlcObjectHandle>, bps: usize) -> Self {
        Self {
            base: AbstractAdaptationLogic::new(obj),
            current_bps: bps,
        }
    }

    /// Returns the configured fixed bitrate budget (`currentBps`).
    pub const fn current_bps(&self) -> usize {
        self.current_bps
    }

    /// Selects the next representation within the fixed bitrate budget and
    /// maximum device resolution (`FixedRateAdaptationLogic::getNextRepresentation`).
    pub fn get_next_representation<'a>(
        &self,
        adaptation_set: Option<&'a BaseAdaptationSet>,
        _current: Option<&'a BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation> {
        let adapt_set = adaptation_set?;
        let selector = RepresentationSelector::new(self.base.max_width(), self.base.max_height());
        selector
            .select_with_bitrate(adapt_set, self.current_bps as u64)
            .or_else(|| selector.select_default(adapt_set))
    }

    /// Updates the maximum device resolution constraint on the underlying base
    /// logic.
    pub fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        self.base.set_max_device_resolution(width, height);
    }
}

impl DownloadRateObserver for FixedRateAdaptationLogic {
    fn update_download_rate(
        &mut self,
        _id: &AdaptiveId,
        _bytes: usize,
        _duration: VlcTick,
        _media_duration: VlcTick,
    ) {
    }
}

impl SegmentTrackerListener for FixedRateAdaptationLogic {
    fn tracker_event(&mut self, _event: &TrackerEvent) {}
}

impl AdaptationLogic for FixedRateAdaptationLogic {
    fn get_next_representation<'a>(
        &mut self,
        adaptation_set: &'a BaseAdaptationSet,
        current: Option<&'a BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation> {
        FixedRateAdaptationLogic::get_next_representation(self, Some(adaptation_set), current)
    }

    fn base(&self) -> &AbstractAdaptationLogic {
        &self.base
    }

    fn base_mut(&mut self) -> &mut AbstractAdaptationLogic {
        &mut self.base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_adaptation_set() -> BaseAdaptationSet {
        BaseAdaptationSet::new(
            AdaptiveId::new("video"),
            vec![
                BaseRepresentation::new(AdaptiveId::new("low"), 500_000, 640, 360),
                BaseRepresentation::new(AdaptiveId::new("sd"), 1_500_000, 854, 480),
                BaseRepresentation::new(AdaptiveId::new("hd"), 4_000_000, 1280, 720),
                BaseRepresentation::new(AdaptiveId::new("fhd"), 8_000_000, 1920, 1080),
            ],
        )
    }

    #[test]
    fn moving_average_vhf_and_window_eviction() {
        assert!(MovingAverage::try_new(0).is_err());

        let mut avg = MovingAverage::try_new(2).unwrap();
        assert_eq!(avg.max_observations(), 2);
        assert_eq!(avg.push(1_000_000), 1_000_000);
        assert_eq!(avg.push(1_000_000), 1_000_000);
        // Window evicts the first 1_000_000 (`previous = 1_000_000`), leaving [1_000_000, 2_000_000]:
        // omin=1M, omax=2M, deltamax=1M, diff_sum=|1M-1M|+|2M-1M|=1M -> alpha=0.33.
        // next = 0.33 * 1_000_000 + (1.0 - 0.33) * 2_000_000 (truncated to usize).
        let expected = (0.33_f64 * 1_000_000.0 + (1.0 - 0.33_f64) * 2_000_000.0) as usize;
        assert_eq!(avg.push(2_000_000), expected);
        assert_eq!(avg.current_average(), expected);
    }

    #[test]
    fn rate_based_accumulates_window_and_applies_safety_factor() {
        let logic = RateBasedAdaptationLogic::new(Some(VlcObjectHandle::new(1, "adaptive")));
        let id = AdaptiveId::new("seg1");

        // Zero-duration sample must be ignored.
        logic.update_download_rate(&id, 50_000, 0, VLC_TICK_INVALID);
        assert_eq!(logic.pending_download_size(), 0);
        assert_eq!(logic.pending_download_length(), 0);

        // Sub-250ms sample accumulates without triggering estimation.
        logic.update_download_rate(&id, 125_000, vlc_tick_from_ms(100), VLC_TICK_INVALID);
        assert_eq!(logic.bps_avg(), 0);
        assert_eq!(logic.current_bps(), 0);
        assert_eq!(logic.pending_download_size(), 125_000);
        assert_eq!(logic.pending_download_length(), vlc_tick_from_ms(100));

        // Reaching 250ms computes bps = 1_000_000 * 250_000 * 8 / 250_000 = 8_000_000 bps.
        logic.update_download_rate(&id, 125_000, vlc_tick_from_ms(150), VLC_TICK_INVALID);
        assert_eq!(logic.bps_avg(), 8_000_000);
        assert_eq!(logic.current_bps(), 6_000_000);
        assert_eq!(logic.pending_download_size(), 0);
        assert_eq!(logic.pending_download_length(), 0);
    }

    #[test]
    fn rate_based_selects_representation_and_tracks_used_bps() {
        let mut logic = RateBasedAdaptationLogic::new(None);
        let set = sample_adaptation_set();
        let id = AdaptiveId::new("video");

        // Establish current_bps = 6_000_000 bps.
        logic.update_download_rate(&id, 250_000, RATE_OBSERVATION_WINDOW, VLC_TICK_INVALID);
        assert_eq!(logic.current_bps(), 6_000_000);

        // With 6 Mbps available and 0 used, selects HD (4 Mbps).
        let first = logic.get_next_representation(Some(&set), None).unwrap();
        assert_eq!(first.id.as_str(), "hd");

        // Account for HD + another concurrent 3.5 Mbps stream via RepresentationSwitch.
        logic.tracker_event(&TrackerEvent::RepresentationSwitch {
            prev: None,
            next: Some(first.clone()),
        });
        logic.tracker_event(&TrackerEvent::RepresentationSwitch {
            prev: None,
            next: Some(BaseRepresentation::new(
                AdaptiveId::new("audio-or-other"),
                3_500_000,
                0,
                0,
            )),
        });
        assert_eq!(logic.used_bps(), 7_500_000);

        // Available for switching from `hd`: 6_000_000 + 4_000_000 - 7_500_000 = 2_500_000 -> SD.
        let downgraded = logic
            .get_next_representation(Some(&set), Some(first))
            .unwrap();
        assert_eq!(downgraded.id.as_str(), "sd");

        // Switching off HD and adding max resolution cap keeps choice within limits.
        logic.tracker_event(&TrackerEvent::RepresentationSwitch {
            prev: Some(first.clone()),
            next: None,
        });
        assert_eq!(logic.used_bps(), 3_500_000);
        logic.set_max_device_resolution(900, 500);
        let capped = logic.get_next_representation(Some(&set), None).unwrap();
        assert_eq!(capped.id.as_str(), "sd");

        // Null adaptation set returns None.
        assert!(logic.get_next_representation(None, None).is_none());
    }

    #[test]
    fn fixed_rate_logic_respects_budget_resolution_and_fallback() {
        let mut logic = FixedRateAdaptationLogic::new(None, 2_000_000);
        assert_eq!(logic.current_bps(), 2_000_000);

        let set = sample_adaptation_set();
        let rep = logic.get_next_representation(Some(&set), None).unwrap();
        assert_eq!(rep.id.as_str(), "sd");

        // Resolution constraint filters out SD (854x480), leaving low (640x360).
        logic.set_max_device_resolution(700, 400);
        let capped = logic.get_next_representation(Some(&set), None).unwrap();
        assert_eq!(capped.id.as_str(), "low");

        // Budget below all representations falls back to lowest.
        let low_budget = FixedRateAdaptationLogic::new(None, 100_000);
        let fallback = low_budget
            .get_next_representation(Some(&set), None)
            .unwrap();
        assert_eq!(fallback.id.as_str(), "low");
        assert!(low_budget.get_next_representation(None, None).is_none());
    }
}
