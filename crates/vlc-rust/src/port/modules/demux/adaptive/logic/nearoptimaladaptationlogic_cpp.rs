//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/logic/NearOptimalAdaptationLogic.cpp`.
//!
//! Upstream provenance:
//! - Copyright (C) 2017 - VideoLAN Authors
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GPL-2.0-or-later as distributed in `videolan/vlc`.
//!
//! Implements the multi-stream BOLA (Buffer Occupancy based Lyapunov Algorithm)
//! bitrate adaptation logic ("BOLA: Near-Optimal Bitrate Adaptation for Online
//! Videos", <http://arxiv.org/abs/1601.06748>).

#[allow(unused_imports)]
use crate::prelude::*;

use std::cmp::Ordering;
use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;

/// Minimum buffer threshold `Qmin` (`minimumBufferS = VLC_TICK_FROM_SEC(6)`).
pub const MINIMUM_BUFFER_S: VlcTick = vlc_tick_from_sec(6);

/// Target buffer threshold `Qmax` (`bufferTargetS = VLC_TICK_FROM_SEC(30)`).
pub const BUFFER_TARGET_S: VlcTick = vlc_tick_from_sec(30);

/// Default observation window length for `MovingAverage<unsigned>`.
pub const DEFAULT_MOVING_AVERAGE_WINDOW: usize = 10;

/// Converts a `VlcTick` duration to floating-point seconds (`secf_from_vlc_tick`).
#[inline]
pub fn secf_from_vlc_tick(tick: VlcTick) -> f32 {
    (tick as f64 / CLOCK_FREQ as f64) as f32
}

/// Adaptation logic strategy variants matching `AbstractAdaptationLogic::LogicType`.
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

/// Representation metadata used during adaptive stream selection
/// (mirrors `adaptive::playlist::BaseRepresentation`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BaseRepresentation {
    pub id: String,
    pub bandwidth: u64,
    pub width: i32,
    pub height: i32,
    pub codecs: Vec<String>,
}

impl BaseRepresentation {
    /// Creates a new representation descriptor with no explicit codecs.
    pub fn new(id: impl Into<String>, bandwidth: u64, width: i32, height: i32) -> Self {
        Self {
            id: id.into(),
            bandwidth,
            width,
            height,
            codecs: Vec::new(),
        }
    }

    /// Creates a new representation descriptor with an explicit codec list.
    pub fn with_codecs(
        id: impl Into<String>,
        bandwidth: u64,
        width: i32,
        height: i32,
        codecs: Vec<String>,
    ) -> Self {
        Self {
            id: id.into(),
            bandwidth,
            width,
            height,
            codecs,
        }
    }

    /// Appends a codec string (`BaseRepresentation::addCodecs`).
    pub fn add_codec(&mut self, codec: impl Into<String>) {
        self.codecs.push(codec.into());
    }

    /// Returns the representation identifier.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Returns the nominal stream bandwidth in bits per second (`getBandwidth`).
    pub fn bandwidth(&self) -> u64 {
        self.bandwidth
    }

    /// Returns the video width in pixels (or `0` for non-video / unspecified).
    pub fn width(&self) -> i32 {
        self.width
    }

    /// Returns the video height in pixels (or `0` for non-video / unspecified).
    pub fn height(&self) -> i32 {
        self.height
    }

    /// Returns the codec identifiers associated with this representation (`getCodecs`).
    pub fn codecs(&self) -> &[String] {
        &self.codecs
    }

    /// Bandwidth comparator matching `BaseRepresentation::bwCompare`.
    pub fn bw_compare(&self, other: &Self) -> Ordering {
        self.bandwidth.cmp(&other.bandwidth)
    }
}

/// Collection of representations belonging to a single media adaptation set
/// (mirrors `adaptive::playlist::BaseAdaptationSet`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct BaseAdaptationSet {
    id: String,
    representations: Vec<BaseRepresentation>,
}

impl BaseAdaptationSet {
    /// Creates an empty adaptation set with the given identifier (`adaptive::ID`).
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            representations: Vec::new(),
        }
    }

    /// Builds an adaptation set sorted ascending by bandwidth, matching
    /// `BaseAdaptationSet::getRepresentations()` ordering in upstream VLC.
    pub fn from_representations(
        id: impl Into<String>,
        mut representations: Vec<BaseRepresentation>,
    ) -> Self {
        representations.sort_by(BaseRepresentation::bw_compare);
        Self {
            id: id.into(),
            representations,
        }
    }

    /// Returns the adaptation set identifier (`Unique::getID`).
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Inserts a representation while maintaining ascending bandwidth order.
    pub fn add_representation(&mut self, rep: BaseRepresentation) {
        self.representations.push(rep);
        self.representations.sort_by(BaseRepresentation::bw_compare);
    }

    /// Returns the representations ordered from lowest to highest bandwidth.
    pub fn representations(&self) -> &[BaseRepresentation] {
        &self.representations
    }
}

/// Resolution-constrained representation selector
/// (mirrors `adaptive::logic::RepresentationSelector`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RepresentationSelector {
    max_width: i32,
    max_height: i32,
}

impl RepresentationSelector {
    /// Constructs a selector constrained by `max_width` and `max_height`.
    pub const fn new(max_width: i32, max_height: i32) -> Self {
        Self {
            max_width,
            max_height,
        }
    }

    /// Returns the lowest-bandwidth representation in `adapt_set`, if any.
    pub fn lowest<'a>(&self, adapt_set: &'a BaseAdaptationSet) -> Option<&'a BaseRepresentation> {
        adapt_set.representations().first()
    }

    /// Returns the highest-bandwidth representation whose dimensions do not exceed
    /// `(max_width, max_height)`, falling back to `lowest(adapt_set)` if none match.
    pub fn highest<'a>(&self, adapt_set: &'a BaseAdaptationSet) -> Option<&'a BaseRepresentation> {
        for rep in adapt_set.representations().iter().rev() {
            if rep.width() <= self.max_width && rep.height() <= self.max_height {
                return Some(rep);
            }
        }
        self.lowest(adapt_set)
    }

    /// Returns the next higher-bandwidth representation permitted by device resolution,
    /// or `rep` itself when already at the highest eligible representation.
    pub fn higher<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        rep: &'a BaseRepresentation,
    ) -> &'a BaseRepresentation {
        let reps = adapt_set.representations();
        let idx = reps.partition_point(|r| r.bandwidth() <= rep.bandwidth());
        let upper_rep = reps.get(idx).unwrap_or(rep);
        if upper_rep.width() > self.max_width || upper_rep.height() > self.max_height {
            rep
        } else {
            upper_rep
        }
    }

    /// Returns the next lower-bandwidth representation, or `rep` itself when at the bottom.
    pub fn lower<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        rep: &'a BaseRepresentation,
    ) -> &'a BaseRepresentation {
        let reps = adapt_set.representations();
        let idx = reps.partition_point(|r| r.bandwidth() < rep.bandwidth());
        if idx > 0 { &reps[idx - 1] } else { rep }
    }

    /// Selects the highest eligible representation unconstrained by bitrate.
    pub fn select<'a>(&self, adapt_set: &'a BaseAdaptationSet) -> Option<&'a BaseRepresentation> {
        self.select_with_bitrate(adapt_set, u64::MAX)
    }

    /// Selects the highest eligible representation with bandwidth strictly below `bitrate`,
    /// falling back to the lowest-bandwidth representation in `adapt_set` if none match.
    pub fn select_with_bitrate<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        bitrate: u64,
    ) -> Option<&'a BaseRepresentation> {
        let reps = adapt_set.representations();
        let mut candidate: Option<&BaseRepresentation> = None;
        let mut lowest: Option<&BaseRepresentation> = None;
        let mut min_bitrate: u64 = 0;

        for rep in reps {
            if lowest.is_none_or(|l| rep.bandwidth() < l.bandwidth()) {
                lowest = Some(rep);
            }
            if rep.width() > self.max_width || rep.height() > self.max_height {
                continue;
            }
            if rep.bandwidth() < bitrate && rep.bandwidth() > min_bitrate {
                candidate = Some(rep);
                min_bitrate = rep.bandwidth();
            }
        }

        candidate.or(lowest)
    }
}

/// Vertical Horizontal Filter / adaptive exponential moving average
/// (mirrors `adaptive::MovingAverage<unsigned>` in `tools/MovingAverage.hpp`).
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
            values: VecDeque::with_capacity(DEFAULT_MOVING_AVERAGE_WINDOW),
            previous: 0,
            max_obs: DEFAULT_MOVING_AVERAGE_WINDOW,
            avg: 0,
        }
    }
}

impl MovingAverage {
    /// Creates a `MovingAverage` with observation window `nb_obs` (`>= 1`).
    pub fn try_new(nb_obs: usize) -> VlcResult<Self> {
        if nb_obs < 1 {
            return Err(VlcError::InvalidArg(
                "MovingAverage observation window must be >= 1".to_string(),
            ));
        }
        Ok(Self {
            values: VecDeque::with_capacity(nb_obs),
            previous: 0,
            max_obs: nb_obs,
            avg: 0,
        })
    }

    /// Creates a `MovingAverage` with observation window `nb_obs`, clamping `< 1` to `1`.
    pub fn new(nb_obs: usize) -> Self {
        let clamped = nb_obs.max(1);
        Self {
            values: VecDeque::with_capacity(clamped),
            previous: 0,
            max_obs: clamped,
            avg: 0,
        }
    }

    /// Returns the current smoothed average.
    pub const fn average(&self) -> u32 {
        self.avg
    }

    /// Pushes a new sample `v` and returns the updated moving average.
    pub fn push(&mut self, v: u32) -> u32 {
        if self.values.len() >= self.max_obs {
            if let Some(front) = self.values.pop_front() {
                self.previous = front;
            }
        }
        self.values.push_back(v);

        let mut omin = u32::MAX;
        let mut omax = 0u32;
        let mut prev = self.previous;
        let mut diff_sum: u64 = 0;

        for &n in &self.values {
            omin = omin.min(n);
            omax = omax.max(n);
            diff_sum = diff_sum.saturating_add(n.abs_diff(prev) as u64);
            prev = n;
        }

        let delta_max = omax.saturating_sub(omin) as f64;
        let alpha = if diff_sum != 0 {
            0.33 * (delta_max / diff_sum as f64)
        } else {
            0.5
        };

        let latest = *self.values.back().unwrap_or(&v) as f64;
        self.avg = (alpha * (self.avg as f64) + (1.0 - alpha) * latest) as u32;
        self.avg
    }
}

/// Segment tracker events dispatched to adaptation logics
/// (mirrors `adaptive::TrackerEvent` hierarchy in `SegmentTracker.hpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum TrackerEvent {
    Discontinuity {
        sequence: u64,
    },
    SegmentGap,
    RepresentationSwitch {
        prev: Option<BaseRepresentation>,
        next: Option<BaseRepresentation>,
    },
    RepresentationUpdated(BaseRepresentation),
    RepresentationUpdateFailed(BaseRepresentation),
    FormatChange,
    SegmentChange {
        id: String,
        sequence: u64,
        display_time: VlcTick,
        start_time: VlcTick,
        duration: VlcTick,
    },
    BufferingStateUpdate {
        id: String,
        enabled: bool,
    },
    BufferingLevelChange {
        id: String,
        minimum: VlcTick,
        maximum: VlcTick,
        current: VlcTick,
        target: VlcTick,
    },
    PositionChange {
        resume_time: VlcTick,
    },
}

/// Per-stream BOLA buffering and throughput context
/// (port of `adaptive::logic::NearOptimalContext`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NearOptimalContext {
    pub buffering_min: VlcTick,
    pub buffering_level: VlcTick,
    pub buffering_target: VlcTick,
    pub last_download_rate: u32,
    pub average: MovingAverage,
}

impl Default for NearOptimalContext {
    fn default() -> Self {
        Self::new()
    }
}

impl NearOptimalContext {
    /// Initializes a stream context with `MINIMUM_BUFFER_S` (`Qmin`) and
    /// `BUFFER_TARGET_S` (`Qmax`).
    pub fn new() -> Self {
        Self {
            buffering_min: MINIMUM_BUFFER_S,
            buffering_level: 0,
            buffering_target: BUFFER_TARGET_S,
            last_download_rate: 0,
            average: MovingAverage::default(),
        }
    }
}

/// Common interface for adaptive streaming bitrate/quality selection policies
/// (mirrors `adaptive::logic::AbstractAdaptationLogic`).
pub trait AdaptationLogic {
    /// Returns the concrete logic type identifier.
    fn logic_type(&self) -> LogicType;

    /// Selects the next representation for `adapt_set` given the `prev_rep`.
    fn get_next_representation<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        prev_rep: Option<&'a BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation>;

    /// Observes download rate metrics for adaptive logics that track throughput.
    fn update_download_rate(
        &mut self,
        id: &str,
        dl_size: usize,
        time: VlcTick,
        duration: VlcTick,
    );

    /// Handles a segment tracker event.
    fn tracker_event(&mut self, event: &TrackerEvent);

    /// Updates the maximum allowed device resolution (`<= 0` resets to unbounded).
    fn set_max_device_resolution(&mut self, width: i32, height: i32);
}

#[derive(Debug, Default)]
struct NearOptimalState {
    streams: BTreeMap<String, NearOptimalContext>,
    current_bps: u32,
    used_bps: u32,
}

/// Multi-stream BOLA near-optimal bitrate adaptation logic
/// (port of `adaptive::logic::NearOptimalAdaptationLogic`).
#[derive(Debug)]
pub struct NearOptimalAdaptationLogic {
    max_width: i32,
    max_height: i32,
    state: Mutex<NearOptimalState>,
    utilities: Mutex<BTreeMap<u64, f32>>,
}

impl Default for NearOptimalAdaptationLogic {
    fn default() -> Self {
        Self::new()
    }
}

impl NearOptimalAdaptationLogic {
    /// Creates a new `NearOptimalAdaptationLogic` with unbounded resolution
    /// (`i32::MAX` x `i32::MAX`) and zero initial bandwidth state.
    pub fn new() -> Self {
        Self {
            max_width: i32::MAX,
            max_height: i32::MAX,
            state: Mutex::new(NearOptimalState::default()),
            utilities: Mutex::new(BTreeMap::new()),
        }
    }

    /// Returns the currently configured maximum width constraint.
    pub const fn max_width(&self) -> i32 {
        self.max_width
    }

    /// Returns the currently configured maximum height constraint.
    pub const fn max_height(&self) -> i32 {
        self.max_height
    }

    /// Updates the maximum device resolution; non-positive dimensions restore `i32::MAX`,
    /// matching `AbstractAdaptationLogic::setMaxDeviceResolution`.
    pub fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        self.max_width = if width > 0 { width } else { i32::MAX };
        self.max_height = if height > 0 { height } else { i32::MAX };
    }

    /// Returns the current estimated peak download rate across active streams (bps).
    pub fn current_bps(&self) -> u32 {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .current_bps
    }

    /// Returns the aggregate bandwidth currently consumed by active representations (bps).
    pub fn used_bps(&self) -> u32 {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .used_bps
    }

    /// Returns a snapshot of the tracked context for stream `id`, if registered.
    pub fn stream_context(&self, id: &str) -> Option<NearOptimalContext> {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .streams
            .get(id)
            .cloned()
    }

    /// Computes and memoizes the logarithmic utility `ln(bandwidth)` for `rep`
    /// (`NearOptimalAdaptationLogic::getUtility`).
    fn get_utility(&self, rep: &BaseRepresentation) -> f32 {
        let bw = rep.bandwidth();
        let mut cache = self.utilities.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&u) = cache.get(&bw) {
            return u;
        }
        let u = (bw as f32).ln();
        cache.insert(bw, u);
        u
    }

    /// Computes available bandwidth for a stream (`NearOptimalAdaptationLogic::getAvailableBw`).
    fn get_available_bw(i_bw: u32, used_bps: u32, cur_rep: Option<&BaseRepresentation>) -> u32 {
        let mut i_remain = i_bw.saturating_sub(used_bps);
        if let Some(rep) = cur_rep {
            let bw = u32::try_from(rep.bandwidth()).unwrap_or(u32::MAX);
            i_remain = i_remain.saturating_add(bw);
        }
        i_remain.max(i_bw)
    }

    /// Returns the maximum `last_download_rate` across all tracked streams
    /// (`NearOptimalAdaptationLogic::getMaxCurrentBw`).
    fn get_max_current_bw(streams: &BTreeMap<String, NearOptimalContext>) -> u32 {
        streams
            .values()
            .map(|ctx| ctx.last_download_rate)
            .max()
            .unwrap_or(0)
    }

    /// Evaluates the BOLA objective `(VD * (v_m + gammaP) - Q) / S_m` over all eligible
    /// representations in `adapt_set` (`NearOptimalAdaptationLogic::getNextQualityIndex`).
    fn get_next_quality_index<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        selector: &RepresentationSelector,
        gamma_p: f32,
        vd: f32,
        q: f32,
    ) -> Option<&'a BaseRepresentation> {
        let mut ret: Option<&'a BaseRepresentation> = None;
        let mut prev: Option<&'a BaseRepresentation> = None;
        let mut argmax = 0.0f32;

        let mut rep_opt = selector.lowest(adapt_set);
        while let Some(rep) = rep_opt {
            if prev.is_some_and(|p| std::ptr::eq(rep, p)) {
                break;
            }
            let arg = (vd * (self.get_utility(rep) + gamma_p) - q) / (rep.bandwidth() as f32);
            if ret.is_none() || argmax <= arg {
                ret = Some(rep);
                argmax = arg;
            }
            prev = Some(rep);
            rep_opt = Some(selector.higher(adapt_set, rep));
        }

        ret
    }

    /// Selects the next representation for `adapt_set` given `prev_rep`
    /// (`NearOptimalAdaptationLogic::getNextRepresentation`).
    pub fn get_next_representation<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        prev_rep: Option<&'a BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation> {
        let selector = RepresentationSelector::new(self.max_width, self.max_height);

        let lowest = selector.lowest(adapt_set)?;
        let highest = selector.highest(adapt_set)?;

        if std::ptr::eq(lowest, highest) {
            return Some(lowest);
        }

        let umin = self.get_utility(lowest);
        let umax = self.get_utility(highest);

        let (ctx_copy, bps) = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let Some(ctx) = guard.streams.get(adapt_set.id()) else {
                return selector.lowest(adapt_set);
            };
            let bps = Self::get_available_bw(guard.current_bps, guard.used_bps, prev_rep);
            (ctx.clone(), bps)
        };

        let gamma_p = (1.0f64
            + ((umax - umin) as f64)
                / ((ctx_copy.buffering_target as f64 / ctx_copy.buffering_min as f64) - 1.0))
            as f32;
        let vd = ((secf_from_vlc_tick(ctx_copy.buffering_min) as f64 - 1.0)
            / ((umin + gamma_p) as f64)) as f32;

        let m = match prev_rep {
            None => {
                // Starting: pick by available bandwidth, with HLS A+V fallback if lowest is single-codec.
                let mut m = selector.select_with_bitrate(adapt_set, bps as u64)?;
                if std::ptr::eq(m, lowest) {
                    let n = selector.higher(adapt_set, m);
                    if !std::ptr::eq(m, n) && m.codecs().len() == 1 && n.codecs().len() > 1 {
                        m = n;
                    }
                }
                m
            }
            Some(prev) => {
                // Noted m*
                let mut m = self.get_next_quality_index(
                    adapt_set,
                    &selector,
                    gamma_p - umin,
                    vd,
                    secf_from_vlc_tick(ctx_copy.buffering_level),
                )?;
                if m.bandwidth() < prev.bandwidth() {
                    // m*[n] < m*[n-1]: rate-based oscillation guard using m'
                    let mut mp = selector.select_with_bitrate(adapt_set, bps as u64)?;
                    if mp.bandwidth() <= m.bandwidth() {
                        mp = m;
                    } else if mp.bandwidth() > prev.bandwidth() {
                        mp = prev;
                    } else {
                        mp = selector.lower(adapt_set, mp);
                    }
                    m = mp;
                }
                m
            }
        };

        Some(m)
    }

    /// Updates observed download throughput for stream `id`
    /// (`NearOptimalAdaptationLogic::updateDownloadRate`).
    pub fn update_download_rate(
        &self,
        id: &str,
        dl_size: usize,
        time: VlcTick,
        _duration: VlcTick,
    ) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if time > 0 {
            if let Some(ctx) = guard.streams.get_mut(id) {
                let rate = ((CLOCK_FREQ as u128)
                    .saturating_mul(dl_size as u128)
                    .saturating_mul(8)
                    / (time as u128))
                    .min(u32::MAX as u128) as u32;
                ctx.last_download_rate = ctx.average.push(rate);
            }
        }
        guard.current_bps = Self::get_max_current_bw(&guard.streams);
    }

    /// Processes a segment tracker lifecycle or buffering event
    /// (`NearOptimalAdaptationLogic::trackerEvent`).
    pub fn tracker_event(&self, ev: &TrackerEvent) {
        match ev {
            TrackerEvent::RepresentationSwitch { prev, next } => {
                let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(p) = prev {
                    let bw = u32::try_from(p.bandwidth()).unwrap_or(u32::MAX);
                    guard.used_bps = guard.used_bps.saturating_sub(bw);
                }
                if let Some(n) = next {
                    let bw = u32::try_from(n.bandwidth()).unwrap_or(u32::MAX);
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
                let ctx = guard.streams.entry(id.clone()).or_default();
                ctx.buffering_level = *current;
                ctx.buffering_target = *target;
            }
            _ => {}
        }
    }
}

impl AdaptationLogic for NearOptimalAdaptationLogic {
    fn logic_type(&self) -> LogicType {
        LogicType::NearOptimal
    }

    fn get_next_representation<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        prev_rep: Option<&'a BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation> {
        NearOptimalAdaptationLogic::get_next_representation(self, adapt_set, prev_rep)
    }

    fn update_download_rate(
        &mut self,
        id: &str,
        dl_size: usize,
        time: VlcTick,
        duration: VlcTick,
    ) {
        NearOptimalAdaptationLogic::update_download_rate(self, id, dl_size, time, duration);
    }

    fn tracker_event(&mut self, event: &TrackerEvent) {
        NearOptimalAdaptationLogic::tracker_event(self, event);
    }

    fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        NearOptimalAdaptationLogic::set_max_device_resolution(self, width, height);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_adaptation_set() -> BaseAdaptationSet {
        BaseAdaptationSet::from_representations(
            "video-1",
            vec![
                BaseRepresentation::with_codecs(
                    "audio-only",
                    128_000,
                    0,
                    0,
                    vec!["mp4a.40.2".to_string()],
                ),
                BaseRepresentation::with_codecs(
                    "360p",
                    800_000,
                    640,
                    360,
                    vec!["avc1.4d401e".to_string(), "mp4a.40.2".to_string()],
                ),
                BaseRepresentation::new("720p", 2_500_000, 1280, 720),
                BaseRepresentation::new("1080p", 5_000_000, 1920, 1080),
            ],
        )
    }

    #[test]
    fn constants_and_context_defaults_match_upstream() {
        assert_eq!(MINIMUM_BUFFER_S, 6_000_000);
        assert_eq!(BUFFER_TARGET_S, 30_000_000);

        let ctx = NearOptimalContext::new();
        assert_eq!(ctx.buffering_min, MINIMUM_BUFFER_S);
        assert_eq!(ctx.buffering_level, 0);
        assert_eq!(ctx.buffering_target, BUFFER_TARGET_S);
        assert_eq!(ctx.last_download_rate, 0);

        let logic = NearOptimalAdaptationLogic::new();
        assert_eq!(logic.logic_type(), LogicType::NearOptimal);
        assert_eq!(logic.max_width(), i32::MAX);
        assert_eq!(logic.max_height(), i32::MAX);
        assert_eq!(logic.current_bps(), 0);
        assert_eq!(logic.used_bps(), 0);
    }

    #[test]
    fn unknown_stream_returns_lowest_and_hls_startup_prefers_av() {
        let logic = NearOptimalAdaptationLogic::new();
        let set = sample_adaptation_set();

        // Stream not yet registered -> falls back to lowest.
        assert_eq!(
            logic
                .get_next_representation(&set, None)
                .map(BaseRepresentation::id),
            Some("audio-only")
        );

        // Register stream; at 0 bps startup selects lowest, then promotes to A+V (360p).
        logic.tracker_event(&TrackerEvent::BufferingStateUpdate {
            id: "video-1".to_string(),
            enabled: true,
        });
        assert_eq!(
            logic
                .get_next_representation(&set, None)
                .map(BaseRepresentation::id),
            Some("360p")
        );
    }

    #[test]
    fn bola_selection_scales_with_buffer_level_and_resolution_cap() {
        let mut logic = NearOptimalAdaptationLogic::new();
        let set = sample_adaptation_set();

        logic.tracker_event(&TrackerEvent::BufferingStateUpdate {
            id: "video-1".to_string(),
            enabled: true,
        });

        // Feed a high throughput sample so the down-switch guard doesn't pin low.
        logic.update_download_rate("video-1", 2_000_000, vlc_tick_from_sec(1), 0);

        // Near-full buffer (29s / 30s) should pick the highest allowed representation (1080p).
        logic.tracker_event(&TrackerEvent::BufferingLevelChange {
            id: "video-1".to_string(),
            minimum: MINIMUM_BUFFER_S,
            maximum: BUFFER_TARGET_S,
            current: vlc_tick_from_sec(29),
            target: BUFFER_TARGET_S,
        });
        let cur_360 = &set.representations()[1];
        assert_eq!(
            logic
                .get_next_representation(&set, Some(cur_360))
                .map(BaseRepresentation::id),
            Some("1080p")
        );

        // Capping resolution to 1280x720 clamps maximum selection to 720p.
        logic.set_max_device_resolution(1280, 720);
        assert_eq!(
            logic
                .get_next_representation(&set, Some(cur_360))
                .map(BaseRepresentation::id),
            Some("720p")
        );

        // Low buffer (0.5s) with low throughput pulls quality down below 1080p.
        let low_bw_logic = NearOptimalAdaptationLogic::new();
        low_bw_logic.tracker_event(&TrackerEvent::BufferingStateUpdate {
            id: "video-1".to_string(),
            enabled: true,
        });
        low_bw_logic.tracker_event(&TrackerEvent::BufferingLevelChange {
            id: "video-1".to_string(),
            minimum: MINIMUM_BUFFER_S,
            maximum: BUFFER_TARGET_S,
            current: vlc_tick_from_ms(500),
            target: BUFFER_TARGET_S,
        });
        let cur_1080 = &set.representations()[3];
        let picked = low_bw_logic
            .get_next_representation(&set, Some(cur_1080))
            .unwrap();
        assert!(picked.bandwidth() < cur_1080.bandwidth());
    }

    #[test]
    fn tracker_events_and_download_rate_update_state_cleanly() {
        let logic = NearOptimalAdaptationLogic::new();
        let set = sample_adaptation_set();
        let rep_low = set.representations()[1].clone();
        let rep_mid = set.representations()[2].clone();

        logic.tracker_event(&TrackerEvent::BufferingStateUpdate {
            id: "video-1".to_string(),
            enabled: true,
        });
        assert!(logic.stream_context("video-1").is_some());

        logic.tracker_event(&TrackerEvent::RepresentationSwitch {
            prev: None,
            next: Some(rep_low.clone()),
        });
        assert_eq!(logic.used_bps(), 800_000);

        logic.tracker_event(&TrackerEvent::RepresentationSwitch {
            prev: Some(rep_low),
            next: Some(rep_mid),
        });
        assert_eq!(logic.used_bps(), 2_500_000);

        // 125_000 bytes in 1 second = 1_000_000 bps -> on first sample delta_max=0, diff_sum=1_000_000 -> alpha=0 -> 1_000_000 bps.
        logic.update_download_rate("video-1", 125_000, vlc_tick_from_sec(1), 0);
        assert_eq!(logic.current_bps(), 1_000_000);

        // Second sample at 2_000_000 bps -> delta_max=1_000_000, diff_sum=2_000_000 -> alpha=0.165 -> 1_835_000 bps.
        logic.update_download_rate("video-1", 250_000, vlc_tick_from_sec(1), 0);
        assert_eq!(logic.current_bps(), 1_835_000);

        // Disabling stream removes its context.
        logic.tracker_event(&TrackerEvent::BufferingStateUpdate {
            id: "video-1".to_string(),
            enabled: false,
        });
        assert!(logic.stream_context("video-1").is_none());
    }
}
