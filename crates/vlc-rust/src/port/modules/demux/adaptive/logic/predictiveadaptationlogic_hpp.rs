//! Pure-Rust port of `videolan/vlc`
//! [`modules/demux/adaptive/logic/PredictiveAdaptationLogic.hpp`](https://code.videolan.org/videolan/vlc/-/blob/master/modules/demux/adaptive/logic/PredictiveAdaptationLogic.hpp)
//! (including the predictive multi-stream adaptation state machine from
//! `modules/demux/adaptive/logic/PredictiveAdaptationLogic.cpp`).
//!
//! Copyright (C) 2016 - VideoLAN Authors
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

use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::sync::Mutex;

use crate::prelude::*;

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

    /// Returns the nominal bandwidth in bits per second (`getBandwidth()`).
    pub const fn bandwidth(&self) -> u64 {
        self.bandwidth
    }

    /// Returns the coded video width in pixels (`getWidth()`).
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Returns the coded video height in pixels (`getHeight()`).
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
    /// Creates an adaptation set with the given ID and candidate representations,
    /// sorted by ascending bandwidth to match VLC playlist ordering.
    pub fn new(id: AdaptiveId, mut representations: Vec<BaseRepresentation>) -> Self {
        representations.sort_by_key(|rep| rep.bandwidth);
        Self { id, representations }
    }

    /// Returns the adaptation set identifier (`getID()`).
    pub fn id(&self) -> &AdaptiveId {
        &self.id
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
    /// with media duration `media_duration`.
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

/// Available adaptive bitrate selection algorithms
/// (`adaptive::logic::AbstractAdaptationLogic::LogicType`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LogicType {
    #[default]
    Default = 0,
    AlwaysBest = 1,
    AlwaysLowest = 2,
    RateBased = 3,
    FixedRate = 4,
    Predictive = 5,
    NearOptimal = 6,
}

/// Core state shared by all adaptation logic implementations
/// (`adaptive::logic::AbstractAdaptationLogic`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AbstractAdaptationLogic {
    obj: Option<VlcObjectHandle>,
    max_width: i32,
    max_height: i32,
}

impl AbstractAdaptationLogic {
    /// Constructs a new base adaptation logic state bound to an optional
    /// VLC parent object.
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

    /// Sets the maximum device resolution constraint (`<= 0` resets to `i32::MAX`).
    pub fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        self.max_width = if width > 0 { width } else { i32::MAX };
        self.max_height = if height > 0 { height } else { i32::MAX };
    }
}

/// Abstract adaptation logic trait representing the pure-virtual contract of
/// `adaptive::logic::AbstractAdaptationLogic`.
pub trait AdaptationLogic: DownloadRateObserver + SegmentTrackerListener {
    /// Selects the next representation to download from `adaptation_set` given
    /// the `current` representation (`getNextRepresentation`).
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

/// Vertical Horizontal Filter (VHF) adaptive moving average
/// (`adaptive::MovingAverage<unsigned>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovingAverage {
    values: VecDeque<u32>,
    previous: u32,
    maxobs: usize,
    avg: u32,
}

impl Default for MovingAverage {
    fn default() -> Self {
        Self {
            values: VecDeque::new(),
            previous: 0,
            maxobs: 10,
            avg: 0,
        }
    }
}

impl MovingAverage {
    /// Creates a moving average filter with an observation window of `nbobs`
    /// samples (default in VLC is `10`).
    pub fn new(nbobs: usize) -> VlcResult<Self> {
        if nbobs < 1 {
            return Err(VlcError::InvalidArg(
                "MovingAverage observation window must be >= 1".to_owned(),
            ));
        }
        Ok(Self {
            values: VecDeque::with_capacity(nbobs),
            previous: 0,
            maxobs: nbobs,
            avg: 0,
        })
    }

    /// Returns the current smoothed average value.
    pub const fn current(&self) -> u32 {
        self.avg
    }

    /// Returns the configured maximum observation count.
    pub const fn max_observations(&self) -> usize {
        self.maxobs
    }

    /// Pushes a new observation `v` and returns the updated VHF moving average.
    pub fn push(&mut self, v: u32) -> u32 {
        if self.values.len() >= self.maxobs {
            self.previous = self.values.pop_front().unwrap_or(0);
        }
        self.values.push_back(v);

        let omin = self.values.iter().copied().min().unwrap_or(v);
        let omax = self.values.iter().copied().max().unwrap_or(v);

        let mut diff_sum: u64 = 0;
        let mut prev = self.previous;
        for &n in &self.values {
            diff_sum = diff_sum.saturating_add(u64::from(n.abs_diff(prev)));
            prev = n;
        }

        let delta_max = omax.saturating_sub(omin);
        let alpha = if diff_sum != 0 {
            0.33 * (f64::from(delta_max) / (diff_sum as f64))
        } else {
            0.5
        };

        let latest = f64::from(*self.values.back().unwrap_or(&v));
        let next_avg = alpha * f64::from(self.avg) + (1.0 - alpha) * latest;
        self.avg = next_avg.clamp(0.0, f64::from(u32::MAX)) as u32;
        self.avg
    }
}

/// Per-stream predictive buffering and throughput statistics
/// (`adaptive::logic::PredictiveStats`).
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// Initializes statistics with upstream defaults
    /// (`buffering_target = 1`, `last_duration = 1`).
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

    /// Returns `true` during initial ramp-up when fewer than 3 segments have
    /// been scheduled or no download rate has been recorded yet
    /// (`PredictiveStats::starting()`).
    pub const fn starting(&self) -> bool {
        (self.segments_count < 3) || (self.last_download_rate == 0)
    }

    /// Returns the number of segment decisions recorded for this stream.
    pub const fn segments_count(&self) -> usize {
        self.segments_count
    }

    /// Returns the last observed buffering level (`buffering_level`).
    pub const fn buffering_level(&self) -> VlcTick {
        self.buffering_level
    }

    /// Returns the target buffering level (`buffering_target`).
    pub const fn buffering_target(&self) -> VlcTick {
        self.buffering_target
    }

    /// Returns the last smoothed download rate in bits/s (`last_download_rate`).
    pub const fn last_download_rate(&self) -> u32 {
        self.last_download_rate
    }

    /// Returns the duration of the most recent segment (`last_duration`).
    pub const fn last_duration(&self) -> VlcTick {
        self.last_duration
    }

    fn buffering_ratio(&self) -> f64 {
        let target = if self.buffering_target > 0 {
            self.buffering_target
        } else {
            1
        };
        (self.buffering_level as f64) / (target as f64)
    }
}

/// Representation selector mirroring `adaptive::logic::RepresentationSelector`.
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

    fn fits(&self, rep: &BaseRepresentation) -> bool {
        rep.width() <= self.max_width && rep.height() <= self.max_height
    }

    fn lowest<'a>(&self, adapt_set: &'a BaseAdaptationSet) -> Option<&'a BaseRepresentation> {
        adapt_set.representations().first()
    }

    fn highest<'a>(&self, adapt_set: &'a BaseAdaptationSet) -> Option<&'a BaseRepresentation> {
        for rep in adapt_set.representations().iter().rev() {
            if self.fits(rep) {
                return Some(rep);
            }
        }
        self.lowest(adapt_set)
    }

    fn lower<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        rep: &'a BaseRepresentation,
    ) -> &'a BaseRepresentation {
        let reps = adapt_set.representations();
        let idx = reps.partition_point(|candidate| candidate.bandwidth() < rep.bandwidth());
        if idx > 0 { &reps[idx - 1] } else { rep }
    }

    fn select<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        max_bitrate: u64,
    ) -> Option<&'a BaseRepresentation> {
        let mut min_bitrate: u64 = 0;
        let mut candidate: Option<&'a BaseRepresentation> = None;
        let mut lowest: Option<&'a BaseRepresentation> = None;

        for rep in adapt_set.representations() {
            if lowest.is_none_or(|low| rep.bandwidth() < low.bandwidth()) {
                lowest = Some(rep);
            }

            if !self.fits(rep) {
                continue;
            }

            if rep.bandwidth() < max_bitrate && rep.bandwidth() > min_bitrate {
                candidate = Some(rep);
                min_bitrate = rep.bandwidth();
            }
        }

        candidate.or(lowest)
    }
}

#[derive(Debug, Default)]
struct PredictiveState {
    streams: BTreeMap<AdaptiveId, PredictiveStats>,
    used_bps: u32,
}

impl PredictiveState {
    /// Computes available bandwidth for a stream given peer maximum rate `bw`
    /// and the currently active representation `cur_rep`
    /// (`PredictiveAdaptationLogic::getAvailableBw`).
    fn available_bw(&self, bw: u32, cur_rep: Option<&BaseRepresentation>) -> u32 {
        let mut remain = bw.saturating_sub(self.used_bps);
        if let Some(rep) = cur_rep {
            let add = rep.bandwidth().min(u64::from(u32::MAX)) as u32;
            remain = remain.saturating_add(add);
        }
        remain.max(bw)
    }
}

/// Multi-stream predictive adaptation logic implementing VLC's modified PBA
/// (buffer- and rate-aware) selection strategy
/// (`adaptive::logic::PredictiveAdaptationLogic`).
#[derive(Debug)]
pub struct PredictiveAdaptationLogic {
    base: AbstractAdaptationLogic,
    state: Mutex<PredictiveState>,
}

impl Default for PredictiveAdaptationLogic {
    fn default() -> Self {
        Self::new(None)
    }
}

impl PredictiveAdaptationLogic {
    /// Constructs a new `PredictiveAdaptationLogic` bound to an optional VLC
    /// parent object (`PredictiveAdaptationLogic::PredictiveAdaptationLogic(vlc_object_t *)`).
    pub fn new(obj: Option<VlcObjectHandle>) -> Self {
        Self {
            base: AbstractAdaptationLogic::new(obj),
            state: Mutex::new(PredictiveState::default()),
        }
    }

    /// Returns the shared base adaptation logic state.
    pub const fn base(&self) -> &AbstractAdaptationLogic {
        &self.base
    }

    /// Returns a mutable reference to the shared base adaptation logic state.
    pub fn base_mut(&mut self) -> &mut AbstractAdaptationLogic {
        &mut self.base
    }

    /// Updates the maximum device resolution constraint (`setMaxDeviceResolution`).
    pub fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        self.base.set_max_device_resolution(width, height);
    }

    /// Returns the currently tracked total bandwidth usage across active
    /// representations in bits per second (`usedBps`).
    pub fn used_bps(&self) -> u32 {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.used_bps
    }

    /// Returns a snapshot of the tracked `PredictiveStats` for stream `id`, if present.
    pub fn stream_stats(&self, id: &AdaptiveId) -> Option<PredictiveStats> {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.streams.get(id).cloned()
    }

    /// Returns the number of tracked active streams.
    pub fn stream_count(&self) -> usize {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.streams.len()
    }

    /// Computes available bandwidth for `cur_rep` given reference bandwidth `bw`
    /// (`PredictiveAdaptationLogic::getAvailableBw`).
    pub fn get_available_bw(&self, bw: u32, cur_rep: Option<&BaseRepresentation>) -> u32 {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.available_bw(bw, cur_rep)
    }

    /// Selects the next representation for `adapt_set` given `prev_rep`
    /// (`PredictiveAdaptationLogic::getNextRepresentation`).
    pub fn get_next_representation<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        prev_rep: Option<&'a BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation> {
        let selector = RepresentationSelector::new(self.base.max_width(), self.base.max_height());
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let PredictiveState { streams, .. } = &mut *guard;

        let stream_id = adapt_set.id();
        if !streams.contains_key(stream_id) {
            return selector.highest(adapt_set);
        }

        let mut max_bitrate: u32 = 0;
        let mut min_buffering_level: f64;
        let buffering_level: f64;
        let is_starting: bool;
        let last_duration: VlcTick;

        {
            let stats = &streams[stream_id];
            buffering_level = stats.buffering_ratio();
            min_buffering_level = buffering_level;
            is_starting = stats.starting();
            last_duration = stats.last_duration;
        }

        if streams.len() > 1 {
            for (other_id, other) in streams.iter() {
                if other_id == stream_id {
                    continue;
                }
                min_buffering_level = min_buffering_level.min(other.buffering_ratio());
                max_bitrate = max_bitrate.max(other.last_download_rate);
            }
        }
        let _ = min_buffering_level;

        let available_bw = guard.available_bw(max_bitrate, prev_rep);

        let rep = if is_starting {
            selector.highest(adapt_set)
        } else if let Some(prev) = prev_rep {
            if buffering_level > 0.8 {
                let cap = u64::from(available_bw).max(prev.bandwidth());
                selector.select(adapt_set, cap)
            } else if buffering_level > 0.5 {
                Some(prev)
            } else if buffering_level > (2_i64.saturating_mul(last_duration)) as f64 {
                Some(selector.lower(adapt_set, prev))
            } else {
                let scaled = (f64::from(available_bw) * buffering_level.max(0.0))
                    .clamp(0.0, u64::MAX as f64) as u64;
                selector.select(adapt_set, scaled)
            }
        } else {
            selector.select(adapt_set, u64::from(available_bw))
        };

        if let Some(stats) = guard.streams.get_mut(stream_id) {
            stats.segments_count = stats.segments_count.saturating_add(1);
        }

        rep
    }

    /// Updates the moving-average download rate for stream `id`
    /// (`PredictiveAdaptationLogic::updateDownloadRate`).
    pub fn update_download_rate(
        &self,
        id: &AdaptiveId,
        dlsize: usize,
        time: VlcTick,
        _media_duration: VlcTick,
    ) {
        if time <= 0 {
            return;
        }
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(stats) = guard.streams.get_mut(id) {
            let bits_per_sec = ((CLOCK_FREQ as u128)
                .saturating_mul(dlsize as u128)
                .saturating_mul(8))
                / (time as u128);
            let sample = bits_per_sec.min(u128::from(u32::MAX)) as u32;
            stats.last_download_rate = stats.average.push(sample);
        }
    }

    /// Processes a `SegmentTracker` lifecycle event
    /// (`PredictiveAdaptationLogic::trackerEvent`).
    pub fn tracker_event(&self, ev: &TrackerEvent) {
        match ev {
            TrackerEvent::RepresentationSwitch { prev, next } => {
                let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(prev_rep) = prev {
                    let sub = prev_rep.bandwidth().min(u64::from(u32::MAX)) as u32;
                    guard.used_bps = guard.used_bps.saturating_sub(sub);
                }
                if let Some(next_rep) = next {
                    let add = next_rep.bandwidth().min(u64::from(u32::MAX)) as u32;
                    guard.used_bps = guard.used_bps.saturating_add(add);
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
}

impl DownloadRateObserver for PredictiveAdaptationLogic {
    fn update_download_rate(
        &mut self,
        id: &AdaptiveId,
        bytes: usize,
        duration: VlcTick,
        media_duration: VlcTick,
    ) {
        PredictiveAdaptationLogic::update_download_rate(self, id, bytes, duration, media_duration);
    }
}

impl SegmentTrackerListener for PredictiveAdaptationLogic {
    fn tracker_event(&mut self, event: &TrackerEvent) {
        PredictiveAdaptationLogic::tracker_event(self, event);
    }
}

impl AdaptationLogic for PredictiveAdaptationLogic {
    fn get_next_representation<'a>(
        &mut self,
        adaptation_set: &'a BaseAdaptationSet,
        current: Option<&'a BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation> {
        PredictiveAdaptationLogic::get_next_representation(self, adaptation_set, current)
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

    fn sample_video_set() -> BaseAdaptationSet {
        BaseAdaptationSet::new(
            AdaptiveId::new("video"),
            vec![
                BaseRepresentation::new(AdaptiveId::new("low"), 400_000, 640, 360),
                BaseRepresentation::new(AdaptiveId::new("sd"), 1_200_000, 854, 480),
                BaseRepresentation::new(AdaptiveId::new("hd"), 2_500_000, 1280, 720),
                BaseRepresentation::new(AdaptiveId::new("fhd"), 5_000_000, 1920, 1080),
            ],
        )
    }

    #[test]
    fn predictive_stats_defaults_and_starting_phase() {
        let stats = PredictiveStats::new();
        assert_eq!(stats.segments_count(), 0);
        assert_eq!(stats.buffering_level(), 0);
        assert_eq!(stats.buffering_target(), 1);
        assert_eq!(stats.last_download_rate(), 0);
        assert_eq!(stats.last_duration(), 1);
        assert!(stats.starting());

        let mut ready = PredictiveStats::new();
        ready.segments_count = 3;
        ready.last_download_rate = 1_500_000;
        assert!(!ready.starting());
    }

    #[test]
    fn moving_average_validates_window_and_smooths_samples() {
        assert!(MovingAverage::new(0).is_err());

        let mut avg = MovingAverage::new(3).expect("window >= 1 is valid");
        assert_eq!(avg.max_observations(), 3);
        assert_eq!(avg.current(), 0);

        let s1 = avg.push(1_000_000);
        let s2 = avg.push(2_000_000);
        let s3 = avg.push(2_000_000);
        assert!(s1 > 0);
        assert!(s2 > s1);
        assert!(s3 >= s2);
    }

    #[test]
    fn tracker_events_update_streams_and_adaptation_decisions() {
        let obj = VlcObjectHandle::new(7, "predictive");
        let mut logic = PredictiveAdaptationLogic::new(Some(obj));
        logic.set_max_device_resolution(1280, 720);
        let set = sample_video_set();
        let video_id = AdaptiveId::new("video");
        let audio_id = AdaptiveId::new("audio");

        logic.tracker_event(&TrackerEvent::BufferingStateUpdate {
            id: video_id.clone(),
            enabled: true,
        });
        logic.tracker_event(&TrackerEvent::BufferingStateUpdate {
            id: audio_id.clone(),
            enabled: true,
        });
        assert_eq!(logic.stream_count(), 2);

        // During starting (< 3 segments), picks highest representation within max resolution.
        let r0 = logic.get_next_representation(&set, None).unwrap();
        assert_eq!(r0.id.as_str(), "hd");
        let _ = logic.get_next_representation(&set, Some(r0));
        let _ = logic.get_next_representation(&set, Some(r0));

        // Record download rates for both streams and track active representation bandwidth.
        logic.update_download_rate(&audio_id, 250_000, vlc_tick_from_sec(1), vlc_tick_from_sec(2));
        logic.update_download_rate(&video_id, 500_000, vlc_tick_from_sec(1), vlc_tick_from_sec(2));
        assert!(
            logic
                .stream_stats(&video_id)
                .is_some_and(|s| !s.starting() && s.segments_count() == 3)
        );

        let hd = &set.representations()[2];
        let low = &set.representations()[0];
        logic.tracker_event(&TrackerEvent::RepresentationSwitch {
            prev: None,
            next: Some(hd.clone()),
        });
        assert_eq!(logic.used_bps(), 2_500_000);

        // Buffering level between 0.5 and 0.8 retains prev_rep.
        logic.tracker_event(&TrackerEvent::BufferingLevelChange {
            id: video_id.clone(),
            minimum: VLC_TICK_INVALID,
            maximum: vlc_tick_from_sec(10),
            current: vlc_tick_from_sec(6),
            target: vlc_tick_from_sec(10),
        });
        let held = logic.get_next_representation(&set, Some(low)).unwrap();
        assert_eq!(held.id.as_str(), "low");

        // Low buffering level drops below available scaled bandwidth.
        logic.tracker_event(&TrackerEvent::SegmentChange {
            id: video_id.clone(),
            sequence: 4,
            display_time: VLC_TICK_0,
            start_time: VLC_TICK_0,
            duration: vlc_tick_from_sec(2),
        });
        logic.tracker_event(&TrackerEvent::BufferingLevelChange {
            id: video_id.clone(),
            minimum: VLC_TICK_INVALID,
            maximum: vlc_tick_from_sec(10),
            current: vlc_tick_from_ms(1_000),
            target: vlc_tick_from_sec(10),
        });
        let downgraded = logic.get_next_representation(&set, Some(hd)).unwrap();
        assert_eq!(downgraded.id.as_str(), "low");

        // Disabling stream removes it and switching out subtracts used bandwidth.
        logic.tracker_event(&TrackerEvent::RepresentationSwitch {
            prev: Some(hd.clone()),
            next: None,
        });
        assert_eq!(logic.used_bps(), 0);

        logic.tracker_event(&TrackerEvent::BufferingStateUpdate {
            id: audio_id,
            enabled: false,
        });
        assert_eq!(logic.stream_count(), 1);
    }

    #[test]
    fn unknown_stream_empty_set_and_zero_time_are_safe() {
        let logic = PredictiveAdaptationLogic::default();
        let set = sample_video_set();
        // Untracked stream selects highest representation (fhd).
        assert_eq!(
            logic.get_next_representation(&set, None).unwrap().id.as_str(),
            "fhd"
        );

        let empty = BaseAdaptationSet::new(AdaptiveId::new("empty"), Vec::new());
        assert!(logic.get_next_representation(&empty, None).is_none());

        // Zero or negative download times must not divide by zero or alter state.
        logic.tracker_event(&TrackerEvent::BufferingStateUpdate {
            id: AdaptiveId::new("video"),
            enabled: true,
        });
        logic.update_download_rate(&AdaptiveId::new("video"), 1024, 0, vlc_tick_from_sec(1));
        assert_eq!(
            logic
                .stream_stats(&AdaptiveId::new("video"))
                .unwrap()
                .last_download_rate(),
            0
        );
    }
}
