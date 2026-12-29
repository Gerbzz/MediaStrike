//! Pure-Rust port of `videolan/vlc`
//! `modules/demux/adaptive/logic/NearOptimalAdaptationLogic.hpp`
//! (with BOLA core mechanics from `NearOptimalAdaptationLogic.cpp`).
//!
//! Copyright (C) 2017 - VideoLAN Authors
//!
//! Upstream provenance: LGPL-2.1-or-later (as published by the Free Software
//! Foundation, version 2.1 or any later version).
//!
//! Implements the multi-stream BOLA (Near-Optimal Bitrate Adaptation for Online
//! Videos, <https://arxiv.org/abs/1601.06748>) context, moving-average rate
//! estimator, and [`NearOptimalAdaptationLogic`] controller.

use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::sync::{Mutex, MutexGuard};

use crate::prelude::*;

/// Minimum buffer threshold `Qmin` in VLC ticks (`VLC_TICK_FROM_SEC(6)`).
pub const MINIMUM_BUFFER_S: VlcTick = vlc_tick_from_sec(6);

/// Target buffer threshold `Qmax` in VLC ticks (`VLC_TICK_FROM_SEC(30)`).
pub const BUFFER_TARGET_S: VlcTick = vlc_tick_from_sec(30);

/// Default observation window length for [`MovingAverage`] (`MovingAverage(10)`).
pub const DEFAULT_MOVING_AVERAGE_OBS: usize = 10;

/// Converts a `VlcTick` duration to seconds as `f32` (`secf_from_vlc_tick`).
#[inline]
pub const fn secf_from_vlc_tick(tick: VlcTick) -> f32 {
    tick as f32 / CLOCK_FREQ as f32
}

/// Identifier for an adaptive stream or manifest element (`adaptive::ID`).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct AdaptiveId(String);

impl AdaptiveId {
    /// Creates an identifier from a string (`ID(const std::string &)`).
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Creates a numeric default identifier (`ID(uint64_t)`).
    pub fn from_u64(id: u64) -> Self {
        Self(format!("default_id#{id}"))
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

impl From<&str> for AdaptiveId {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for AdaptiveId {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl From<u64> for AdaptiveId {
    fn from(value: u64) -> Self {
        Self::from_u64(value)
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

/// Descriptor for an adaptive media representation (`adaptive::playlist::BaseRepresentation`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BaseRepresentation {
    pub id: AdaptiveId,
    pub bandwidth: u64,
    pub width: i32,
    pub height: i32,
    pub codecs: Vec<String>,
}

impl BaseRepresentation {
    /// Creates a representation descriptor with ID, bitrate (bps), and resolution.
    pub fn new(id: AdaptiveId, bandwidth: u64, width: i32, height: i32) -> Self {
        Self {
            id,
            bandwidth,
            width,
            height,
            codecs: Vec::new(),
        }
    }

    /// Attaches codec identifiers (used e.g. to distinguish audio-only vs A+V HLS tracks).
    pub fn with_codecs(mut self, codecs: Vec<String>) -> Self {
        self.codecs = codecs;
        self
    }

    /// Returns representation bitrate in bits per second (`getBandwidth()`).
    pub const fn bandwidth(&self) -> u64 {
        self.bandwidth
    }

    /// Returns video width (`getWidth()`).
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Returns video height (`getHeight()`).
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Returns codec descriptors (`getCodecs()`).
    pub fn codecs(&self) -> &[String] {
        &self.codecs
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
    /// Creates an adaptation set with the given ID and representations.
    pub fn new(id: AdaptiveId, representations: Vec<BaseRepresentation>) -> Self {
        Self { id, representations }
    }

    /// Returns the adaptation set identifier (`getID()`).
    pub fn id(&self) -> &AdaptiveId {
        &self.id
    }

    /// Returns candidate representations (`getRepresentations()`).
    pub fn representations(&self) -> &[BaseRepresentation] {
        &self.representations
    }
}

/// Resolution-constrained representation selector (`adaptive::logic::RepresentationSelector`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RepresentationSelector {
    max_width: i32,
    max_height: i32,
}

impl Default for RepresentationSelector {
    fn default() -> Self {
        Self::new(i32::MAX, i32::MAX)
    }
}

impl RepresentationSelector {
    /// Creates a selector constrained to `max_width x max_height`.
    pub const fn new(max_width: i32, max_height: i32) -> Self {
        Self {
            max_width,
            max_height,
        }
    }

    /// Returns the lowest-bandwidth representation (`lowest()`).
    pub fn lowest<'a>(&self, adapt_set: &'a BaseAdaptationSet) -> Option<&'a BaseRepresentation> {
        adapt_set
            .representations()
            .iter()
            .min_by_key(|rep| rep.bandwidth)
    }

    /// Returns the highest-bandwidth representation within max resolution, or
    /// falls back to [`Self::lowest`] (`highest()`).
    pub fn highest<'a>(&self, adapt_set: &'a BaseAdaptationSet) -> Option<&'a BaseRepresentation> {
        adapt_set
            .representations()
            .iter()
            .filter(|rep| rep.width <= self.max_width && rep.height <= self.max_height)
            .max_by_key(|rep| rep.bandwidth)
            .or_else(|| self.lowest(adapt_set))
    }

    /// Steps up to the next higher-bandwidth representation within max resolution,
    /// or returns `rep` if already at the ceiling (`higher()`).
    pub fn higher<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        rep: &'a BaseRepresentation,
    ) -> &'a BaseRepresentation {
        let next = adapt_set
            .representations()
            .iter()
            .filter(|cand| cand.bandwidth > rep.bandwidth)
            .min_by_key(|cand| cand.bandwidth);

        match next {
            Some(upper) if upper.width <= self.max_width && upper.height <= self.max_height => {
                upper
            }
            _ => rep,
        }
    }

    /// Steps down to the next lower-bandwidth representation, or returns `rep`
    /// if already at the lowest (`lower()`).
    pub fn lower<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        rep: &'a BaseRepresentation,
    ) -> &'a BaseRepresentation {
        adapt_set
            .representations()
            .iter()
            .filter(|cand| cand.bandwidth < rep.bandwidth)
            .max_by_key(|cand| cand.bandwidth)
            .unwrap_or(rep)
    }

    /// Selects the highest representation within max resolution (`select(BaseAdaptationSet *)`).
    pub fn select<'a>(&self, adapt_set: &'a BaseAdaptationSet) -> Option<&'a BaseRepresentation> {
        self.select_bitrate(adapt_set, u64::MAX)
    }

    /// Selects the highest representation below `bitrate` within max resolution,
    /// falling back to [`Self::lowest`] (`select(BaseAdaptationSet *, uint64_t)`).
    pub fn select_bitrate<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        bitrate: u64,
    ) -> Option<&'a BaseRepresentation> {
        let mut candidate: Option<&BaseRepresentation> = None;
        let mut lowest: Option<&BaseRepresentation> = None;
        let mut min_bitrate: u64 = 0;

        for rep in adapt_set.representations() {
            if lowest.is_none_or(|low| rep.bandwidth < low.bandwidth) {
                lowest = Some(rep);
            }
            if rep.width > self.max_width || rep.height > self.max_height {
                continue;
            }
            if rep.bandwidth < bitrate && rep.bandwidth > min_bitrate {
                candidate = Some(rep);
                min_bitrate = rep.bandwidth;
            }
        }

        candidate.or(lowest)
    }
}

/// Segment tracker event discriminants (`adaptive::TrackerEvent::Type`).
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

/// Vertical Horizontal Filter (VHF) adaptive moving average (`adaptive::MovingAverage<unsigned>`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MovingAverage {
    values: VecDeque<u32>,
    previous: u32,
    max_obs: usize,
    avg: u32,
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
    /// Creates a moving average over at most `nb_obs` samples (`MovingAverage(unsigned = 10)`).
    pub fn new(nb_obs: usize) -> VlcResult<Self> {
        if nb_obs < 1 {
            return Err(VlcError::InvalidArg(
                "MovingAverage requires at least 1 observation".to_owned(),
            ));
        }
        Ok(Self {
            values: VecDeque::with_capacity(nb_obs),
            previous: 0,
            max_obs: nb_obs,
            avg: 0,
        })
    }

    /// Pushes a new observation and returns the updated filtered average (`push(T)`).
    pub fn push(&mut self, value: u32) -> u32 {
        if self.values.len() >= self.max_obs {
            if let Some(front) = self.values.pop_front() {
                self.previous = front;
            }
        }
        self.values.push_back(value);

        let omin = *self.values.iter().min().unwrap_or(&value);
        let omax = *self.values.iter().max().unwrap_or(&value);

        let mut prev = self.previous;
        let mut diff_sum: u64 = 0;
        for &n in &self.values {
            diff_sum = diff_sum.saturating_add(n.abs_diff(prev) as u64);
            prev = n;
        }

        let delta_max = omax.saturating_sub(omin) as f64;
        let alpha = if diff_sum > 0 {
            0.33 * (delta_max / diff_sum as f64)
        } else {
            0.5
        };

        let next_avg = alpha * (self.avg as f64) + (1.0 - alpha) * (value as f64);
        self.avg = next_avg.clamp(0.0, u32::MAX as f64) as u32;
        self.avg
    }

    /// Returns the most recently computed filtered average.
    pub const fn current(&self) -> u32 {
        self.avg
    }
}

/// Per-stream BOLA buffering and throughput state (`adaptive::logic::NearOptimalContext`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NearOptimalContext {
    buffering_min: VlcTick,
    buffering_level: VlcTick,
    buffering_target: VlcTick,
    last_download_rate: u32,
    average: MovingAverage,
}

impl Default for NearOptimalContext {
    fn default() -> Self {
        Self::new()
    }
}

impl NearOptimalContext {
    /// Initializes a stream context with `Qmin = 6s`, `Qmax = 30s`, and zero buffer level
    /// (`NearOptimalContext::NearOptimalContext()`).
    pub fn new() -> Self {
        Self {
            buffering_min: MINIMUM_BUFFER_S,
            buffering_level: 0,
            buffering_target: BUFFER_TARGET_S,
            last_download_rate: 0,
            average: MovingAverage::default(),
        }
    }

    /// Minimum buffer threshold `Qmin` in VLC ticks.
    pub const fn buffering_min(&self) -> VlcTick {
        self.buffering_min
    }

    /// Current buffer fill level `Q` in VLC ticks.
    pub const fn buffering_level(&self) -> VlcTick {
        self.buffering_level
    }

    /// Target buffer level `Qmax` in VLC ticks.
    pub const fn buffering_target(&self) -> VlcTick {
        self.buffering_target
    }

    /// Latest filtered download rate in bits per second.
    pub const fn last_download_rate(&self) -> u32 {
        self.last_download_rate
    }
}

#[derive(Debug, Default)]
struct NearOptimalState {
    streams: BTreeMap<AdaptiveId, NearOptimalContext>,
    utilities: BTreeMap<u64, f32>,
    current_bps: u32,
    used_bps: u32,
}

impl NearOptimalState {
    fn get_utility(&mut self, rep: &BaseRepresentation) -> f32 {
        let bw = rep.bandwidth;
        if let Some(&cached) = self.utilities.get(&bw) {
            return cached;
        }
        let utility = if bw == 0 { 0.0 } else { (bw as f32).ln() };
        self.utilities.insert(bw, utility);
        utility
    }

    fn get_available_bw(&self, i_bw: u32, cur_rep: Option<&BaseRepresentation>) -> u32 {
        let mut i_remain = i_bw.saturating_sub(self.used_bps);
        if let Some(cur) = cur_rep {
            let cur_bw = cur.bandwidth.min(u32::MAX as u64) as u32;
            i_remain = i_remain.saturating_add(cur_bw);
        }
        i_remain.max(i_bw)
    }

    fn get_max_current_bw(&self) -> u32 {
        self.streams
            .values()
            .map(|ctx| ctx.last_download_rate)
            .max()
            .unwrap_or(0)
    }

    fn get_next_quality_index<'a>(
        &mut self,
        adapt_set: &'a BaseAdaptationSet,
        selector: &RepresentationSelector,
        gamma_p: f32,
        vd: f32,
        q: f32,
    ) -> Option<&'a BaseRepresentation> {
        let mut ret: Option<&'a BaseRepresentation> = None;
        let mut prev: Option<&'a BaseRepresentation> = None;
        let mut argmax = 0.0_f32;

        let mut rep_opt = selector.lowest(adapt_set);
        while let Some(rep) = rep_opt {
            if let Some(prev_rep) = prev {
                if std::ptr::eq(rep, prev_rep) {
                    break;
                }
            }
            let bw = rep.bandwidth.max(1) as f32;
            let arg = (vd * (self.get_utility(rep) + gamma_p) - q) / bw;
            if ret.is_none() || argmax <= arg {
                ret = Some(rep);
                argmax = arg;
            }
            prev = Some(rep);
            rep_opt = Some(selector.higher(adapt_set, rep));
        }

        ret
    }
}

/// Multi-stream BOLA near-optimal adaptation logic
/// (`adaptive::logic::NearOptimalAdaptationLogic`).
#[derive(Debug)]
pub struct NearOptimalAdaptationLogic {
    obj: Option<VlcObjectHandle>,
    max_width: i32,
    max_height: i32,
    lock: Mutex<NearOptimalState>,
}

impl Default for NearOptimalAdaptationLogic {
    fn default() -> Self {
        Self::new(None)
    }
}

impl NearOptimalAdaptationLogic {
    /// Creates a new `NearOptimalAdaptationLogic` instance
    /// (`NearOptimalAdaptationLogic::NearOptimalAdaptationLogic(vlc_object_t *)`).
    pub fn new(obj: Option<VlcObjectHandle>) -> Self {
        Self {
            obj,
            max_width: i32::MAX,
            max_height: i32::MAX,
            lock: Mutex::new(NearOptimalState::default()),
        }
    }

    fn state(&self) -> MutexGuard<'_, NearOptimalState> {
        match self.lock.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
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

    /// Sets the maximum device resolution constraint
    /// (`AbstractAdaptationLogic::setMaxDeviceResolution(int, int)`).
    pub fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        self.max_width = if width > 0 { width } else { i32::MAX };
        self.max_height = if height > 0 { height } else { i32::MAX };
    }

    /// Returns the current estimated aggregate bandwidth in bps (`currentBps`).
    pub fn current_bps(&self) -> u32 {
        self.state().current_bps
    }

    /// Returns the sum of active stream representation bandwidths in bps (`usedBps`).
    pub fn used_bps(&self) -> u32 {
        self.state().used_bps
    }

    /// Returns a snapshot of the stream context for `id`, if registered.
    pub fn stream_context(&self, id: &AdaptiveId) -> Option<NearOptimalContext> {
        self.state().streams.get(id).cloned()
    }

    /// Selects the next representation to download using the BOLA control law
    /// (`NearOptimalAdaptationLogic::getNextRepresentation`).
    pub fn get_next_representation<'a>(
        &mut self,
        adapt_set: &'a BaseAdaptationSet,
        prev_rep: Option<&'a BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation> {
        let selector = RepresentationSelector::new(self.max_width, self.max_height);
        let lowest = selector.lowest(adapt_set)?;
        let highest = selector.highest(adapt_set)?;

        if std::ptr::eq(lowest, highest) {
            return Some(lowest);
        }

        let (umin, umax, ctxcopy, bps) = {
            let mut state = self.state();
            let umin = state.get_utility(lowest);
            let umax = state.get_utility(highest);

            let Some(ctx) = state.streams.get(adapt_set.id()).cloned() else {
                return selector.lowest(adapt_set);
            };
            let bps = state.get_available_bw(state.current_bps, prev_rep);
            (umin, umax, ctx, bps)
        };

        let ratio_minus_one = if ctxcopy.buffering_min > 0 {
            (ctxcopy.buffering_target as f32 / ctxcopy.buffering_min as f32) - 1.0
        } else {
            1.0
        };
        let denom_gamma = if ratio_minus_one.abs() > f32::EPSILON {
            ratio_minus_one
        } else {
            1.0
        };
        let gamma_p = 1.0 + (umax - umin) / denom_gamma;

        let denom_vd = umin + gamma_p;
        let vd = if denom_vd.abs() > f32::EPSILON {
            (secf_from_vlc_tick(ctxcopy.buffering_min) - 1.0) / denom_vd
        } else {
            0.0
        };

        let m = if let Some(prev) = prev_rep {
            let mut state = self.state();
            let m_star = state.get_next_quality_index(
                adapt_set,
                &selector,
                gamma_p - umin,
                vd,
                secf_from_vlc_tick(ctxcopy.buffering_level),
            )?;
            drop(state);

            if m_star.bandwidth < prev.bandwidth {
                let mut mp = selector.select_bitrate(adapt_set, bps as u64).unwrap_or(m_star);
                if mp.bandwidth <= m_star.bandwidth {
                    mp = m_star;
                } else if mp.bandwidth > prev.bandwidth {
                    mp = prev;
                } else {
                    mp = selector.lower(adapt_set, mp);
                }
                mp
            } else {
                m_star
            }
        } else {
            let mut m_init = selector.select_bitrate(adapt_set, bps as u64)?;
            if std::ptr::eq(m_init, lowest) {
                let n = selector.higher(adapt_set, m_init);
                if !std::ptr::eq(m_init, n)
                    && m_init.codecs.len() == 1
                    && n.codecs.len() > 1
                {
                    m_init = n;
                }
            }
            m_init
        };

        Some(m)
    }

    /// Updates the moving-average download rate for stream `id`
    /// (`NearOptimalAdaptationLogic::updateDownloadRate`).
    pub fn update_download_rate(
        &mut self,
        id: &AdaptiveId,
        dl_size: usize,
        time: VlcTick,
        _media_duration: VlcTick,
    ) {
        if time <= 0 {
            return;
        }
        let sample_bps = ((CLOCK_FREQ as u128)
            .saturating_mul(dl_size as u128)
            .saturating_mul(8)
            / (time as u128))
            .min(u32::MAX as u128) as u32;

        let mut state = self.state();
        if let Some(ctx) = state.streams.get_mut(id) {
            ctx.last_download_rate = ctx.average.push(sample_bps);
        }
        state.current_bps = state.get_max_current_bw();
    }

    /// Processes stream lifecycle, switch, and buffering-level events
    /// (`NearOptimalAdaptationLogic::trackerEvent`).
    pub fn tracker_event(&mut self, ev: &TrackerEvent) {
        match ev {
            TrackerEvent::RepresentationSwitch { prev, next } => {
                let mut state = self.state();
                if let Some(prev_rep) = prev {
                    let bw = prev_rep.bandwidth.min(u32::MAX as u64) as u32;
                    state.used_bps = state.used_bps.saturating_sub(bw);
                }
                if let Some(next_rep) = next {
                    let bw = next_rep.bandwidth.min(u32::MAX as u64) as u32;
                    state.used_bps = state.used_bps.saturating_add(bw);
                }
            }
            TrackerEvent::BufferingStateUpdate { id, enabled } => {
                let mut state = self.state();
                if *enabled {
                    state.streams.entry(id.clone()).or_default();
                } else {
                    state.streams.remove(id);
                }
            }
            TrackerEvent::BufferingLevelChange {
                id,
                current,
                target,
                ..
            } => {
                let mut state = self.state();
                let ctx = state.streams.entry(id.clone()).or_default();
                ctx.buffering_level = *current;
                ctx.buffering_target = *target;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_adaptation_set() -> BaseAdaptationSet {
        BaseAdaptationSet::new(
            AdaptiveId::new("video"),
            vec![
                BaseRepresentation::new(AdaptiveId::new("240p"), 300_000, 426, 240),
                BaseRepresentation::new(AdaptiveId::new("480p"), 1_000_000, 854, 480),
                BaseRepresentation::new(AdaptiveId::new("720p"), 2_500_000, 1280, 720),
                BaseRepresentation::new(AdaptiveId::new("1080p"), 5_000_000, 1920, 1080),
            ],
        )
    }

    #[test]
    fn context_defaults_and_moving_average() {
        let ctx = NearOptimalContext::new();
        assert_eq!(ctx.buffering_min(), vlc_tick_from_sec(6));
        assert_eq!(ctx.buffering_target(), vlc_tick_from_sec(30));
        assert_eq!(ctx.buffering_level(), 0);
        assert_eq!(ctx.last_download_rate(), 0);

        assert!(MovingAverage::new(0).is_err());
        let mut avg = MovingAverage::new(3).unwrap();
        let first = avg.push(1_000_000);
        let second = avg.push(2_000_000);
        assert_eq!(first, 1_000_000);
        assert!(second > first && second < 2_000_000);
        assert_eq!(avg.current(), second);
    }

    #[test]
    fn unregistered_stream_falls_back_to_lowest_and_state_events_track_streams() {
        let mut logic = NearOptimalAdaptationLogic::new(Some(VlcObjectHandle::new(1, "adaptive")));
        let set = sample_adaptation_set();

        // Stream not yet registered -> falls back to lowest representation.
        let picked = logic.get_next_representation(&set, None).unwrap();
        assert_eq!(picked.id.as_str(), "240p");

        // Enable buffering tracking and update level.
        logic.tracker_event(&TrackerEvent::BufferingStateUpdate {
            id: AdaptiveId::new("video"),
            enabled: true,
        });
        logic.tracker_event(&TrackerEvent::BufferingLevelChange {
            id: AdaptiveId::new("video"),
            minimum: MINIMUM_BUFFER_S,
            maximum: BUFFER_TARGET_S,
            current: vlc_tick_from_sec(25),
            target: vlc_tick_from_sec(30),
        });
        let ctx = logic.stream_context(&AdaptiveId::new("video")).unwrap();
        assert_eq!(ctx.buffering_level(), vlc_tick_from_sec(25));
        assert_eq!(ctx.buffering_target(), vlc_tick_from_sec(30));

        // Representation switch updates used_bps accurately.
        logic.tracker_event(&TrackerEvent::RepresentationSwitch {
            prev: None,
            next: Some(set.representations[1].clone()),
        });
        assert_eq!(logic.used_bps(), 1_000_000);

        logic.tracker_event(&TrackerEvent::RepresentationSwitch {
            prev: Some(set.representations[1].clone()),
            next: Some(set.representations[2].clone()),
        });
        assert_eq!(logic.used_bps(), 2_500_000);

        // Disable stream removes context.
        logic.tracker_event(&TrackerEvent::BufferingStateUpdate {
            id: AdaptiveId::new("video"),
            enabled: false,
        });
        assert!(logic.stream_context(&AdaptiveId::new("video")).is_none());
    }

    #[test]
    fn bola_scales_quality_with_buffer_and_respects_resolution_cap() {
        let mut logic = NearOptimalAdaptationLogic::default();
        logic.set_max_device_resolution(1280, 720);
        let set = sample_adaptation_set();
        let stream_id = AdaptiveId::new("video");

        logic.tracker_event(&TrackerEvent::BufferingStateUpdate {
            id: stream_id.clone(),
            enabled: true,
        });

        // Push high download throughput (~10 Mbps over 1s).
        for _ in 0..8 {
            logic.update_download_rate(&stream_id, 1_250_000, vlc_tick_from_sec(1), 0);
        }
        assert!(logic.current_bps() > 5_000_000);

        // Low buffer level (100 ms) -> BOLA selects conservative quality.
        logic.tracker_event(&TrackerEvent::BufferingLevelChange {
            id: stream_id.clone(),
            minimum: MINIMUM_BUFFER_S,
            maximum: BUFFER_TARGET_S,
            current: vlc_tick_from_ms(100),
            target: vlc_tick_from_sec(30),
        });
        let low_buf_rep = logic
            .get_next_representation(&set, Some(&set.representations[0]))
            .unwrap();
        assert_eq!(low_buf_rep.id.as_str(), "240p");

        // High buffer level -> BOLA ramps up, capped at 720p by device resolution.
        logic.tracker_event(&TrackerEvent::BufferingLevelChange {
            id: stream_id,
            minimum: MINIMUM_BUFFER_S,
            maximum: BUFFER_TARGET_S,
            current: vlc_tick_from_sec(29),
            target: vlc_tick_from_sec(30),
        });
        let high_buf_rep = logic
            .get_next_representation(&set, Some(&set.representations[1]))
            .unwrap();
        assert_eq!(high_buf_rep.id.as_str(), "720p");
    }

    #[test]
    fn hls_startup_prefers_av_over_audio_only_lowest() {
        let mut logic = NearOptimalAdaptationLogic::default();
        let hls_set = BaseAdaptationSet::new(
            AdaptiveId::new("hls"),
            vec![
                BaseRepresentation::new(AdaptiveId::new("audio_only"), 128_000, 0, 0)
                    .with_codecs(vec!["mp4a.40.2".to_owned()]),
                BaseRepresentation::new(AdaptiveId::new("av_low"), 500_000, 640, 360)
                    .with_codecs(vec!["avc1.42e01e".to_owned(), "mp4a.40.2".to_owned()]),
            ],
        );

        logic.tracker_event(&TrackerEvent::BufferingStateUpdate {
            id: AdaptiveId::new("hls"),
            enabled: true,
        });

        // With 0 bps estimate, startup selects lowest, then upgrades to A+V track.
        let picked = logic.get_next_representation(&hls_set, None).unwrap();
        assert_eq!(picked.id.as_str(), "av_low");
    }
}
