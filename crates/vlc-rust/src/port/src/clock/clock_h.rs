//! Pure-Rust port of `videolan/vlc` `src/clock/clock.h`: Output modules
//! synchronisation clock API and state machine.
//!
//! Upstream provenance:
//! - File: `src/clock/clock.h` (videolan/vlc)
//! - Copyright (C) 2018-2019 VLC authors, VideoLAN and Videolabs SAS
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Maximum valid tick value (`VLC_TICK_MAX`).
pub const VLC_TICK_MAX: VlcTick = i64::MAX;

/// Maximum fractional deviation from 1.0 before resetting an unstable master clock coefficient.
pub const COEFF_THRESHOLD: f64 = 0.2;

/// Default input dejitter buffer delay (`DEFAULT_PTS_DELAY`, 300 ms).
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Default output dejitter buffer delay (`AOUT_MAX_PTS_ADVANCE * 2`, 80 ms).
pub const DEFAULT_OUTPUT_DEJITTER: VlcTick = vlc_tick_from_ms(80);

/// Maximum accepted PCR delay before clamping (`MAX_PCR_DELAY`, 60 s).
pub const MAX_PCR_DELAY: VlcTick = vlc_tick_from_sec(60);

/// Timeout status code returned by [`vlc_clock_Wait`] on deadline expiration.
pub const VLC_CLOCK_WAIT_TIMEOUT: i32 = 110;

/// Monotonic tick source aligned with [`VLC_TICK_0`] for [`vlc_clock_Wait`] deadlines.
pub fn vlc_clock_now() -> VlcTick {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let epoch = EPOCH.get_or_init(Instant::now);
    let elapsed_us = epoch.elapsed().as_micros();
    VLC_TICK_0.saturating_add(i64::try_from(elapsed_us).unwrap_or(i64::MAX - VLC_TICK_0))
}

/// Master clock source selection policy (`enum vlc_clock_master_source`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum vlc_clock_master_source {
    #[default]
    VLC_CLOCK_MASTER_AUTO = 0,
    VLC_CLOCK_MASTER_AUDIO = 1,
    VLC_CLOCK_MASTER_INPUT = 2,
    VLC_CLOCK_MASTER_MONOTONIC = 3,
}

impl vlc_clock_master_source {
    /// Converts a raw integer discriminant into [`vlc_clock_master_source`].
    pub const fn from_u32(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::VLC_CLOCK_MASTER_AUTO),
            1 => Some(Self::VLC_CLOCK_MASTER_AUDIO),
            2 => Some(Self::VLC_CLOCK_MASTER_INPUT),
            3 => Some(Self::VLC_CLOCK_MASTER_MONOTONIC),
            _ => None,
        }
    }

    /// Returns the canonical lowercase identifier for this master clock source.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::VLC_CLOCK_MASTER_AUTO => "auto",
            Self::VLC_CLOCK_MASTER_AUDIO => "audio",
            Self::VLC_CLOCK_MASTER_INPUT => "input",
            Self::VLC_CLOCK_MASTER_MONOTONIC => "monotonic",
        }
    }
}

impl TryFrom<u32> for vlc_clock_master_source {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        Self::from_u32(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown vlc_clock_master_source value: {value}"))
        })
    }
}

impl fmt::Display for vlc_clock_master_source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

pub type VlcClockMasterSource = vlc_clock_master_source;

/// Callback signature invoked when a clock point is updated.
pub type VlcClockOnUpdateFn = Arc<dyn Fn(VlcTick, VlcTick, f64, u32, u32) + Send + Sync>;

/// Trait equivalent of `struct vlc_clock_cbs`.
pub trait VlcClockCallbacks: Send + Sync {
    /// Called when a clock is updated.
    ///
    /// - `system_ts`: system date when `ts` will be rendered, [`VLC_TICK_INVALID`] on reset,
    ///   or [`VLC_TICK_MAX`] when forced (e.g. rendered while paused).
    /// - `ts`: stream timestamp (or [`VLC_TICK_INVALID`] on reset).
    /// - `rate`: playback rate used when updated.
    /// - `frame_rate`: video FPS numerator (0 for non-video).
    /// - `frame_rate_base`: video FPS denominator (0 for non-video).
    fn on_update(
        &self,
        system_ts: VlcTick,
        ts: VlcTick,
        rate: f64,
        frame_rate: u32,
        frame_rate_base: u32,
    );
}

/// Callbacks for the owner of a clock (`struct vlc_clock_cbs`).
#[derive(Clone, Default)]
pub struct vlc_clock_cbs {
    pub on_update: Option<VlcClockOnUpdateFn>,
}

impl vlc_clock_cbs {
    /// Creates callbacks from a closure or function.
    pub fn new<F>(on_update: F) -> Self
    where
        F: Fn(VlcTick, VlcTick, f64, u32, u32) + Send + Sync + 'static,
    {
        Self {
            on_update: Some(Arc::new(on_update)),
        }
    }

    /// Creates callbacks wrapping a [`VlcClockCallbacks`] trait object.
    pub fn from_handler(handler: Arc<dyn VlcClockCallbacks>) -> Self {
        Self::new(move |system_ts, ts, rate, frame_rate, frame_rate_base| {
            handler.on_update(system_ts, ts, rate, frame_rate, frame_rate_base);
        })
    }

    /// Dispatches `on_update` if registered.
    pub fn invoke(
        &self,
        system_ts: VlcTick,
        ts: VlcTick,
        rate: f64,
        frame_rate: u32,
        frame_rate_base: u32,
    ) {
        if let Some(cb) = &self.on_update {
            cb(system_ts, ts, rate, frame_rate, frame_rate_base);
        }
    }
}

impl fmt::Debug for vlc_clock_cbs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("vlc_clock_cbs")
            .field("has_on_update", &self.on_update.is_some())
            .finish()
    }
}

pub type VlcClockCbs = vlc_clock_cbs;

/// Callback signature invoked when the master clock triggers a discontinuity.
pub type VlcClockOnDiscontinuityFn = Arc<dyn Fn() + Send + Sync>;

/// Trait equivalent of `struct vlc_clock_event_cbs`.
pub trait VlcClockEventCallbacks: Send + Sync {
    /// Called when the master source triggers a discontinuity.
    fn on_discontinuity(&self);
}

/// Event callbacks for a user of `vlc_clock_t` (`struct vlc_clock_event_cbs`).
#[derive(Clone, Default)]
pub struct vlc_clock_event_cbs {
    pub on_discontinuity: Option<VlcClockOnDiscontinuityFn>,
}

impl vlc_clock_event_cbs {
    /// Creates event callbacks from a discontinuity handler closure.
    pub fn new<F>(on_discontinuity: F) -> Self
    where
        F: Fn() + Send + Sync + 'static,
    {
        Self {
            on_discontinuity: Some(Arc::new(on_discontinuity)),
        }
    }

    /// Creates event callbacks wrapping a [`VlcClockEventCallbacks`] trait object.
    pub fn from_handler(handler: Arc<dyn VlcClockEventCallbacks>) -> Self {
        Self::new(move || handler.on_discontinuity())
    }

    /// Dispatches `on_discontinuity` if registered.
    pub fn invoke_discontinuity(&self) {
        if let Some(cb) = &self.on_discontinuity {
            cb();
        }
    }
}

impl fmt::Debug for vlc_clock_event_cbs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("vlc_clock_event_cbs")
            .field("has_on_discontinuity", &self.on_discontinuity.is_some())
            .finish()
    }
}

pub type VlcClockEventCbs = vlc_clock_event_cbs;

/// Optional logger sink for `vlc_clock_main_t`.
pub trait VlcClockLogger: Send + Sync {
    fn debug(&self, msg: &str);
    fn warn(&self, msg: &str);
    fn error(&self, msg: &str);
}

/// Optional tracer sink for `vlc_clock_main_t`.
pub trait VlcClockTracer: Send + Sync {
    fn trace_render(
        &self,
        track_id: &str,
        system_ts: VlcTick,
        pts: VlcTick,
        drift: VlcTick,
        clock_id: u32,
    );
    fn trace_event(&self, track_id: &str, event: &str);
    fn trace_coeff(&self, track_id: &str, offset: VlcTick, coeff: f64);
}

/// Opaque listener identifier returned by [`vlc_clock_AddListener`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct vlc_clock_listener_id {
    id: u64,
    clock_id: u64,
}

impl vlc_clock_listener_id {
    /// Returns the unique numeric listener identifier.
    pub const fn raw_id(self) -> u64 {
        self.id
    }
}

pub type VlcClockListenerId = vlc_clock_listener_id;

/// Pair of `(system, stream)` timestamps (`clock_point_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct ClockPoint {
    system: VlcTick,
    stream: VlcTick,
}

impl ClockPoint {
    const fn invalid() -> Self {
        Self {
            system: VLC_TICK_INVALID,
            stream: VLC_TICK_INVALID,
        }
    }

    const fn new(system: VlcTick, stream: VlcTick) -> Self {
        Self { system, stream }
    }
}

/// Fixed-window moving average for smoothing clock drift coefficient (`average_t`).
#[derive(Debug, Clone)]
struct MovingAverage {
    samples: Vec<f64>,
    cursor: usize,
}

impl MovingAverage {
    fn new(window: usize, initial: f64) -> Self {
        let len = window.max(1);
        Self {
            samples: vec![initial; len],
            cursor: 0,
        }
    }

    fn reset_and_fill(&mut self, value: f64) {
        self.samples.fill(value);
        self.cursor = 0;
    }

    fn update(&mut self, value: f64) {
        self.samples[self.cursor] = value;
        self.cursor = (self.cursor + 1) % self.samples.len();
    }

    fn get(&self) -> f64 {
        let sum: f64 = self.samples.iter().copied().sum();
        sum / (self.samples.len() as f64)
    }
}

/// Clock timeline context (`struct vlc_clock_context`).
#[derive(Debug, Clone)]
struct ClockContext {
    id: u64,
    clock_id: u32,
    rate: f64,
    coeff: f64,
    offset: VlcTick,
    last: ClockPoint,
    wait_sync_ref: ClockPoint,
    start_time: ClockPoint,
    using_clocks: Vec<u64>,
}

impl ClockContext {
    fn new(internal_id: u64, clock_id: u32) -> Self {
        Self {
            id: internal_id,
            clock_id,
            rate: 1.0,
            coeff: 1.0,
            offset: 0,
            last: ClockPoint::invalid(),
            wait_sync_ref: ClockPoint::invalid(),
            start_time: ClockPoint::invalid(),
            using_clocks: Vec::new(),
        }
    }

    fn reset(&mut self) {
        self.coeff = 1.0;
        self.rate = 1.0;
        self.offset = 0;
        self.wait_sync_ref = ClockPoint::invalid();
        self.last = ClockPoint::invalid();
        self.start_time = ClockPoint::invalid();
    }

    fn resume(&mut self, delay: VlcTick, clocks: &mut HashMap<u64, ClockRecord>) {
        for &cid in &self.using_clocks {
            if let Some(c) = clocks.get_mut(&cid)
                && c.last_conversion != VLC_TICK_INVALID
            {
                c.last_conversion = c.last_conversion.saturating_add(delay);
            }
        }
        if self.last.system != VLC_TICK_INVALID {
            self.last.system = self.last.system.saturating_add(delay);
            if self.start_time.system == VLC_TICK_INVALID {
                self.offset = self.offset.saturating_add(delay);
            }
        }
        if self.start_time.system != VLC_TICK_INVALID {
            self.start_time.system = self.start_time.system.saturating_add(delay);
        }
        if self.wait_sync_ref.system != VLC_TICK_INVALID {
            self.wait_sync_ref.system = self.wait_sync_ref.system.saturating_add(delay);
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum ClockRole {
    Master,
    Slave,
    InputMaster,
    InputSlave,
}

impl ClockRole {
    const fn is_master(self) -> bool {
        matches!(self, Self::Master | Self::InputMaster)
    }

    const fn is_input(self) -> bool {
        matches!(self, Self::InputMaster | Self::InputSlave)
    }
}

#[derive(Clone)]
struct ClockRecord {
    id: u64,
    role: ClockRole,
    delay: VlcTick,
    priority: u32,
    track_str_id: Option<String>,
    cbs: Option<vlc_clock_cbs>,
    context_id: u64,
    last_conversion: VlcTick,
}

#[derive(Clone)]
struct ListenerRecord {
    id: u64,
    clock_id: u64,
    cbs: vlc_clock_event_cbs,
}

struct MainClockState {
    logger: Option<Arc<dyn VlcClockLogger>>,
    tracer: Option<Arc<dyn VlcClockTracer>>,

    master_id: Option<u64>,
    input_master_id: Option<u64>,
    next_clock_id: u64,
    next_listener_id: u64,
    next_context_internal_id: u64,

    coeff_avg: MovingAverage,
    delay: VlcTick,

    paused: bool,
    pause_date: VlcTick,

    wait_sync_ref_priority: u32,
    first_pcr: ClockPoint,
    output_dejitter: VlcTick,
    input_dejitter: VlcTick,

    current_context: ClockContext,
    prev_contexts: Vec<ClockContext>,
    clocks: HashMap<u64, ClockRecord>,
    listeners: Vec<ListenerRecord>,
}

impl MainClockState {
    fn new(
        logger: Option<Arc<dyn VlcClockLogger>>,
        tracer: Option<Arc<dyn VlcClockTracer>>,
    ) -> Self {
        Self {
            logger,
            tracer,
            master_id: None,
            input_master_id: None,
            next_clock_id: 1,
            next_listener_id: 1,
            next_context_internal_id: 2,
            coeff_avg: MovingAverage::new(10, 1.0),
            delay: 0,
            paused: false,
            pause_date: VLC_TICK_INVALID,
            wait_sync_ref_priority: u32::MAX,
            first_pcr: ClockPoint::invalid(),
            output_dejitter: DEFAULT_OUTPUT_DEJITTER,
            input_dejitter: DEFAULT_PTS_DELAY,
            current_context: ClockContext::new(1, 0),
            prev_contexts: Vec::new(),
            clocks: HashMap::new(),
            listeners: Vec::new(),
        }
    }

    fn context_by_id(&self, ctx_id: u64) -> Option<&ClockContext> {
        if self.current_context.id == ctx_id {
            Some(&self.current_context)
        } else {
            self.prev_contexts.iter().find(|c| c.id == ctx_id)
        }
    }

    fn context_by_id_mut(&mut self, ctx_id: u64) -> Option<&mut ClockContext> {
        if self.current_context.id == ctx_id {
            Some(&mut self.current_context)
        } else {
            self.prev_contexts.iter_mut().find(|c| c.id == ctx_id)
        }
    }

    fn remove_clock_from_context(&mut self, clock_id: u64, next_ctx_id: Option<u64>) {
        let Some(old_ctx_id) = self.clocks.get(&clock_id).map(|c| c.context_id) else {
            return;
        };
        if let Some(ctx) = self.context_by_id_mut(old_ctx_id) {
            ctx.using_clocks.retain(|&id| id != clock_id);
        }

        while let Some(first) = self.prev_contexts.first() {
            if Some(first.id) == next_ctx_id || !first.using_clocks.is_empty() {
                break;
            }
            self.prev_contexts.remove(0);
        }
    }

    fn switch_context(&mut self, clock_id: u64, target_ctx_id: u64) {
        let current_ctx_id = self.clocks.get(&clock_id).map(|c| c.context_id);
        if current_ctx_id == Some(target_ctx_id) {
            return;
        }
        self.remove_clock_from_context(clock_id, Some(target_ctx_id));
        if let Some(ctx) = self.context_by_id_mut(target_ctx_id)
            && !ctx.using_clocks.contains(&clock_id)
        {
            ctx.using_clocks.push(clock_id);
        }
        if let Some(clock) = self.clocks.get_mut(&clock_id) {
            clock.context_id = target_ctx_id;
        }
    }

    fn reset_internal(&mut self, switch_contexts: bool) {
        self.current_context.reset();
        self.coeff_avg.reset_and_fill(self.current_context.coeff);
        self.wait_sync_ref_priority = u32::MAX;

        if !switch_contexts {
            return;
        }

        let target_id = self.current_context.id;
        let to_move: Vec<u64> = self
            .prev_contexts
            .iter()
            .flat_map(|ctx| ctx.using_clocks.iter().copied())
            .collect();
        for cid in to_move {
            self.switch_context(cid, target_id);
        }
        self.prev_contexts.retain(|ctx| !ctx.using_clocks.is_empty());
    }

    fn compute_offset(
        &self,
        ctx: &ClockContext,
        system_now: VlcTick,
        ts: VlcTick,
        rate: f64,
    ) -> VlcTick {
        let (start_stream, start_system) =
            if ctx.start_time.system != VLC_TICK_INVALID && self.first_pcr.system == VLC_TICK_INVALID
            {
                (ctx.start_time.stream, ctx.start_time.system)
            } else {
                (0, 0)
            };
        let scaled = ((ts - start_stream) as f64 * ctx.coeff / rate) as VlcTick;
        system_now - scaled - start_system
    }

    fn context_stream_to_system(&self, ctx: &ClockContext, ts: VlcTick) -> VlcTick {
        if ctx.last.system == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        let (start_stream, start_system) =
            if ctx.start_time.system != VLC_TICK_INVALID && self.first_pcr.system == VLC_TICK_INVALID
            {
                (ctx.start_time.stream, ctx.start_time.system)
            } else {
                (0, 0)
            };
        let scaled = ((ts - start_stream) as f64 * ctx.coeff / ctx.rate) as VlcTick;
        scaled + ctx.offset + start_system
    }

    fn monotonic_to_system(
        &mut self,
        clock_id: u64,
        ctx_id: u64,
        mut now: VlcTick,
        ts: VlcTick,
        rate: f64,
    ) -> VlcTick {
        let Some(clock_priority) = self.clocks.get(&clock_id).map(|c| c.priority) else {
            return now;
        };

        let start_time = self
            .context_by_id(ctx_id)
            .map(|c| c.start_time)
            .unwrap_or(ClockPoint::invalid());
        let wait_sync_ref = self
            .context_by_id(ctx_id)
            .map(|c| c.wait_sync_ref)
            .unwrap_or(ClockPoint::invalid());

        if wait_sync_ref.system == VLC_TICK_INVALID && start_time.system != VLC_TICK_INVALID {
            return (((ts - start_time.stream) as f64 / rate) as VlcTick) + start_time.system;
        }

        if clock_priority < self.wait_sync_ref_priority
            && ctx_id == self.current_context.id
            && self.first_pcr.system != VLC_TICK_INVALID
        {
            if self.paused && self.pause_date != VLC_TICK_INVALID {
                now = self.pause_date;
            }

            let mut pcr_delay = if start_time.system != VLC_TICK_INVALID {
                (((ts - start_time.stream) as f64 / rate) as VlcTick) + start_time.system - now
            } else {
                (((ts - self.first_pcr.stream) as f64 / rate) as VlcTick)
                    + self.first_pcr.system
                    - now
            };

            if pcr_delay > MAX_PCR_DELAY {
                if let Some(logger) = &self.logger {
                    logger.error("Invalid PCR delay! Ignoring it...");
                }
                pcr_delay = 0;
            }

            let input_delay = self.input_dejitter + pcr_delay;
            let delay = input_delay.max(self.output_dejitter);

            self.wait_sync_ref_priority = clock_priority;
            if let Some(ctx) = self.context_by_id_mut(ctx_id) {
                ctx.wait_sync_ref = ClockPoint::new(now + delay, ts);
            }
        }

        let updated_ref = self
            .context_by_id(ctx_id)
            .map(|c| c.wait_sync_ref)
            .unwrap_or(ClockPoint::invalid());
        if updated_ref.system == VLC_TICK_INVALID {
            return now;
        }
        (((ts - updated_ref.stream) as f64 / rate) as VlcTick) + updated_ref.system
    }

    fn to_system_with_ctx(
        &mut self,
        clock_id: u64,
        ctx_id: u64,
        now: VlcTick,
        ts: VlcTick,
        rate: f64,
    ) -> VlcTick {
        if !rate.is_finite() || rate <= 0.0 {
            return VLC_TICK_INVALID;
        }
        let Some(clock) = self.clocks.get(&clock_id).cloned() else {
            return VLC_TICK_INVALID;
        };
        let Some(ctx) = self.context_by_id(ctx_id).cloned() else {
            return VLC_TICK_INVALID;
        };

        let mut system = self.context_stream_to_system(&ctx, ts);
        if system == VLC_TICK_INVALID {
            system = self.monotonic_to_system(clock_id, ctx_id, now, ts, rate);
        }

        if clock.role.is_master() {
            system
        } else {
            system + (((clock.delay - self.delay) as f64) * rate) as VlcTick
        }
    }

    fn select_context(
        &mut self,
        clock_id: u64,
        system_now: VlcTick,
        ts: VlcTick,
        update: bool,
    ) -> u64 {
        let Some(clock) = self.clocks.get(&clock_id).cloned() else {
            return self.current_context.id;
        };
        if self.prev_contexts.is_empty() || clock.context_id == self.current_context.id {
            return self.current_context.id;
        }

        let mut candidate_ids = Vec::new();
        let start_idx = self
            .prev_contexts
            .iter()
            .position(|c| c.id == clock.context_id);
        if let Some(idx) = start_idx {
            for c in &self.prev_contexts[idx..] {
                candidate_ids.push(c.id);
            }
        }
        candidate_ids.push(self.current_context.id);

        let mut closest_diff = VLC_TICK_MAX;
        let mut closest_id = self.current_context.id;
        for cid in candidate_ids {
            let converted = self.to_system_with_ctx(clock_id, cid, system_now, ts, 1.0);
            let diff = (converted.saturating_sub(clock.last_conversion)).abs();
            if diff < closest_diff {
                closest_diff = diff;
                closest_id = cid;
            }
        }

        if clock.context_id != closest_id && update {
            self.switch_context(clock_id, closest_id);
        }

        closest_id
    }

    fn collect_discontinuity_callbacks(&self) -> Vec<vlc_clock_event_cbs> {
        self.listeners
            .iter()
            .filter(|l| l.cbs.on_discontinuity.is_some())
            .map(|l| l.cbs.clone())
            .collect()
    }
}

struct LockGateState {
    owner: Option<ThreadId>,
    depth: usize,
}

struct ScopedGate<'a> {
    main: &'a vlc_clock_main_t,
    acquired: bool,
}

impl<'a> ScopedGate<'a> {
    fn acquire(main: &'a vlc_clock_main_t) -> Self {
        let me = thread::current().id();
        let mut gate = main.gate.lock().unwrap();
        while let Some(owner) = gate.owner {
            if owner == me {
                // Already locked by this thread via vlc_clock_main_Lock / vlc_clock_Lock.
                return Self {
                    main,
                    acquired: false,
                };
            }
            gate = main.gate_cv.wait(gate).unwrap();
        }
        gate.owner = Some(me);
        gate.depth = 1;
        Self {
            main,
            acquired: true,
        }
    }
}

impl Drop for ScopedGate<'_> {
    fn drop(&mut self) {
        if self.acquired {
            let mut gate = self.main.gate.lock().unwrap();
            gate.owner = None;
            gate.depth = 0;
            self.main.gate_cv.notify_all();
        }
    }
}

/// Main synchronisation clock coordinator (`vlc_clock_main_t`).
pub struct vlc_clock_main_t {
    gate: Mutex<LockGateState>,
    gate_cv: Condvar,
    wait_seq: Mutex<u64>,
    wait_cv: Condvar,
    state: Mutex<MainClockState>,
}

impl fmt::Debug for vlc_clock_main_t {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("vlc_clock_main_t").finish_non_exhaustive()
    }
}

pub type VlcClockMain = vlc_clock_main_t;

impl vlc_clock_main_t {
    /// Creates a new [`vlc_clock_main_t`] instance.
    pub fn new(
        logger: Option<Arc<dyn VlcClockLogger>>,
        tracer: Option<Arc<dyn VlcClockTracer>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            gate: Mutex::new(LockGateState {
                owner: None,
                depth: 0,
            }),
            gate_cv: Condvar::new(),
            wait_seq: Mutex::new(0),
            wait_cv: Condvar::new(),
            state: Mutex::new(MainClockState::new(logger, tracer)),
        })
    }

    /// Acquires the main clock lock (reentrant for the owning thread).
    pub fn lock(&self) {
        let me = thread::current().id();
        let mut gate = self.gate.lock().unwrap();
        loop {
            match gate.owner {
                None => {
                    gate.owner = Some(me);
                    gate.depth = 1;
                    break;
                }
                Some(owner) if owner == me => {
                    gate.depth += 1;
                    break;
                }
                Some(_) => {
                    gate = self.gate_cv.wait(gate).unwrap();
                }
            }
        }
    }

    /// Releases the main clock lock.
    pub fn unlock(&self) {
        let me = thread::current().id();
        let mut gate = self.gate.lock().unwrap();
        debug_assert_eq!(gate.owner, Some(me), "unlock called by non-owner thread");
        if gate.owner == Some(me) && gate.depth > 0 {
            gate.depth -= 1;
            if gate.depth == 0 {
                gate.owner = None;
                self.gate_cv.notify_all();
            }
        }
    }

    fn wake_all(&self) {
        let mut seq = self.wait_seq.lock().unwrap();
        *seq = seq.wrapping_add(1);
        self.wait_cv.notify_all();
    }
}

/// Child clock handle attached to a [`vlc_clock_main_t`] (`vlc_clock_t`).
pub struct vlc_clock_t {
    id: u64,
    owner: Arc<vlc_clock_main_t>,
    deleted: bool,
}

impl fmt::Debug for vlc_clock_t {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("vlc_clock_t")
            .field("id", &self.id)
            .field("deleted", &self.deleted)
            .finish()
    }
}

impl Drop for vlc_clock_t {
    fn drop(&mut self) {
        if !self.deleted {
            self.cleanup_inner();
        }
    }
}

impl vlc_clock_t {
    fn cleanup_inner(&mut self) {
        self.deleted = true;
        let _gate = ScopedGate::acquire(&self.owner);
        let mut state = self.owner.state.lock().unwrap();
        state.remove_clock_from_context(self.id, None);
        if state.input_master_id == Some(self.id) {
            state.input_master_id = None;
        } else if state.master_id == Some(self.id) {
            if state.input_master_id.is_some() {
                state.reset_internal(false);
                self.owner.wake_all();
            }
            state.master_id = None;
        }
        state.clocks.remove(&self.id);
    }

    /// Locks the underlying main clock mutex.
    pub fn lock(&self) {
        self.owner.lock();
    }

    /// Unlocks the underlying main clock mutex.
    pub fn unlock(&self) {
        self.owner.unlock();
    }

    /// Returns whether the parent main clock is currently paused.
    pub fn is_paused(&self) -> bool {
        vlc_clock_IsPaused(self)
    }

    /// Returns the clock's current stream delay.
    pub fn delay(&self) -> VlcTick {
        let _gate = ScopedGate::acquire(&self.owner);
        let state = self.owner.state.lock().unwrap();
        state.clocks.get(&self.id).map(|c| c.delay).unwrap_or(0)
    }

    /// Returns the clock's priority (`0` for master/input, `1` for audio/video slaves, `2` for SPU/other).
    pub fn priority(&self) -> u32 {
        let _gate = ScopedGate::acquire(&self.owner);
        let state = self.owner.state.lock().unwrap();
        state
            .clocks
            .get(&self.id)
            .map(|c| c.priority)
            .unwrap_or(u32::MAX)
    }
}

pub type VlcClock = vlc_clock_t;

/// Creates the `vlc_clock_main_t` of a program (`vlc_clock_main_New`).
pub fn vlc_clock_main_New(
    parent_logger: Option<Arc<dyn VlcClockLogger>>,
    parent_tracer: Option<Arc<dyn VlcClockTracer>>,
) -> Arc<vlc_clock_main_t> {
    vlc_clock_main_t::new(parent_logger, parent_tracer)
}

/// Drops a reference to `vlc_clock_main_t` (`vlc_clock_main_Delete`).
pub fn vlc_clock_main_Delete(main_clock: Arc<vlc_clock_main_t>) {
    drop(main_clock);
}

/// Locks the `main_clock` mutex (`vlc_clock_main_Lock`).
pub fn vlc_clock_main_Lock(main_clock: &vlc_clock_main_t) {
    main_clock.lock();
}

/// Unlocks the `main_clock` mutex (`vlc_clock_main_Unlock`).
pub fn vlc_clock_main_Unlock(main_clock: &vlc_clock_main_t) {
    main_clock.unlock();
}

/// Resets the `vlc_clock_main_t` (`vlc_clock_main_Reset`).
pub fn vlc_clock_main_Reset(main_clock: &vlc_clock_main_t) {
    let _gate = ScopedGate::acquire(main_clock);
    let mut state = main_clock.state.lock().unwrap();
    state.reset_internal(true);
    state.first_pcr = ClockPoint::invalid();
    main_clock.wake_all();
}

/// Sets the first PCR point (`vlc_clock_main_SetFirstPcr`).
pub fn vlc_clock_main_SetFirstPcr(
    main_clock: &vlc_clock_main_t,
    system_now: VlcTick,
    ts: VlcTick,
) {
    let _gate = ScopedGate::acquire(main_clock);
    let mut state = main_clock.state.lock().unwrap();

    let need_new_ctx = state.first_pcr.system != VLC_TICK_INVALID
        && (state.current_context.last.system != VLC_TICK_INVALID
            || state.current_context.wait_sync_ref.stream != VLC_TICK_INVALID)
        && !state.current_context.using_clocks.is_empty();

    if need_new_ctx {
        let internal_id = state.next_context_internal_id;
        state.next_context_internal_id += 1;
        let next_clock_id = state.current_context.clock_id.wrapping_add(1);
        let new_ctx = ClockContext::new(internal_id, next_clock_id);
        let old_ctx = std::mem::replace(&mut state.current_context, new_ctx);
        state.prev_contexts.push(old_ctx);
        if let Some(logger) = &state.logger {
            logger.warn(&format!("new clock context({}) @{ts}", next_clock_id));
        }
    }

    state.reset_internal(false);
    state.first_pcr = ClockPoint::new(system_now, ts);
    state.wait_sync_ref_priority = u32::MAX;
    state.current_context.wait_sync_ref = ClockPoint::invalid();
    main_clock.wake_all();
}

/// Sets the input dejitter delay (`vlc_clock_main_SetInputDejitter`).
pub fn vlc_clock_main_SetInputDejitter(main_clock: &vlc_clock_main_t, delay: VlcTick) {
    let _gate = ScopedGate::acquire(main_clock);
    let mut state = main_clock.state.lock().unwrap();
    state.input_dejitter = delay;
}

/// Sets the output dejitter delay (`vlc_clock_main_SetDejitter`).
pub fn vlc_clock_main_SetDejitter(main_clock: &vlc_clock_main_t, dejitter: VlcTick) {
    let _gate = ScopedGate::acquire(main_clock);
    let mut state = main_clock.state.lock().unwrap();
    state.output_dejitter = dejitter;
}

/// Changes the pause status of the main clock (`vlc_clock_main_ChangePause`).
pub fn vlc_clock_main_ChangePause(
    main_clock: &vlc_clock_main_t,
    system_now: VlcTick,
    paused: bool,
) {
    let _gate = ScopedGate::acquire(main_clock);
    let mut state = main_clock.state.lock().unwrap();
    if state.paused == paused {
        return;
    }
    state.paused = paused;

    if paused {
        state.pause_date = system_now;
        return;
    }

    if state.pause_date == VLC_TICK_INVALID {
        return;
    }

    let delay = system_now.saturating_sub(state.pause_date);
    let mut clocks = std::mem::take(&mut state.clocks);
    for ctx in &mut state.prev_contexts {
        ctx.resume(delay, &mut clocks);
    }
    state.current_context.resume(delay, &mut clocks);
    state.clocks = clocks;

    if state.first_pcr.system != VLC_TICK_INVALID {
        state.first_pcr.system = state.first_pcr.system.saturating_add(delay);
    }
    state.pause_date = VLC_TICK_INVALID;
    main_clock.wake_all();
}

fn create_clock_record(
    main_clock: &Arc<vlc_clock_main_t>,
    track_str_id: Option<&str>,
    input: bool,
    priority: u32,
    role: ClockRole,
    cbs: Option<vlc_clock_cbs>,
) -> vlc_clock_t {
    let _gate = ScopedGate::acquire(main_clock);
    let mut state = main_clock.state.lock().unwrap();

    let id = state.next_clock_id;
    state.next_clock_id += 1;

    let attach_ctx_id = if input {
        state.current_context.id
    } else if let Some(first_prev) = state.prev_contexts.first() {
        first_prev.id
    } else {
        state.current_context.id
    };

    if let Some(ctx) = state.context_by_id_mut(attach_ctx_id) {
        ctx.using_clocks.push(id);
    }

    state.clocks.insert(
        id,
        ClockRecord {
            id,
            role,
            delay: 0,
            priority,
            track_str_id: track_str_id.map(str::to_owned),
            cbs,
            context_id: attach_ctx_id,
            last_conversion: VLC_TICK_INVALID,
        },
    );

    vlc_clock_t {
        id,
        owner: Arc::clone(main_clock),
        deleted: false,
    }
}

/// Creates a new master `vlc_clock_t` interface (`vlc_clock_main_CreateMaster`).
///
/// If an input master already exists, the created clock is demoted to slave mode.
/// Returns `None` if a master clock already exists.
pub fn vlc_clock_main_CreateMaster(
    main_clock: &Arc<vlc_clock_main_t>,
    track_str_id: Option<&str>,
    cbs: Option<vlc_clock_cbs>,
) -> Option<vlc_clock_t> {
    let _gate = ScopedGate::acquire(main_clock);
    let (has_master, has_input_master) = {
        let state = main_clock.state.lock().unwrap();
        (state.master_id.is_some(), state.input_master_id.is_some())
    };
    if has_master {
        return None;
    }

    let role = if has_input_master {
        ClockRole::Slave
    } else {
        ClockRole::Master
    };
    let clock = create_clock_record(main_clock, track_str_id, false, 0, role, cbs);
    let mut state = main_clock.state.lock().unwrap();
    state.master_id = Some(clock.id);
    Some(clock)
}

/// Creates a new input master `vlc_clock_t` interface (`vlc_clock_main_CreateInputMaster`).
///
/// Demotes any existing master clock to slave mode. Returns `None` if an input master
/// already exists.
pub fn vlc_clock_main_CreateInputMaster(
    main_clock: &Arc<vlc_clock_main_t>,
) -> Option<vlc_clock_t> {
    let _gate = ScopedGate::acquire(main_clock);
    {
        let state = main_clock.state.lock().unwrap();
        if state.input_master_id.is_some() {
            return None;
        }
    }

    let clock = create_clock_record(
        main_clock,
        Some("input"),
        true,
        0,
        ClockRole::InputMaster,
        None,
    );

    let mut state = main_clock.state.lock().unwrap();
    if let Some(master_id) = state.master_id
        && let Some(master) = state.clocks.get_mut(&master_id)
    {
        master.role = ClockRole::Slave;
    }
    state.input_master_id = Some(clock.id);
    Some(clock)
}

/// Creates a new input slave `vlc_clock_t` interface (`vlc_clock_main_CreateInputSlave`).
pub fn vlc_clock_main_CreateInputSlave(
    main_clock: &Arc<vlc_clock_main_t>,
) -> Option<vlc_clock_t> {
    Some(create_clock_record(
        main_clock,
        Some("input"),
        true,
        0,
        ClockRole::InputSlave,
        None,
    ))
}

/// Creates a new slave `vlc_clock_t` interface (`vlc_clock_main_CreateSlave`).
pub fn vlc_clock_main_CreateSlave(
    main_clock: &Arc<vlc_clock_main_t>,
    track_str_id: Option<&str>,
    cat: EsCategory,
    cbs: Option<vlc_clock_cbs>,
) -> Option<vlc_clock_t> {
    let priority = match cat {
        EsCategory::Video | EsCategory::Audio => 1,
        EsCategory::Spu | EsCategory::Data | EsCategory::Unknown => 2,
    };
    Some(create_clock_record(
        main_clock,
        track_str_id,
        false,
        priority,
        ClockRole::Slave,
        cbs,
    ))
}

/// Creates a new slave `vlc_clock_t` sharing the parent clock's main coordinator (`vlc_clock_CreateSlave`).
pub fn vlc_clock_CreateSlave(clock: &vlc_clock_t, cat: EsCategory) -> Option<vlc_clock_t> {
    let track_id = {
        let _gate = ScopedGate::acquire(&clock.owner);
        let state = clock.owner.state.lock().unwrap();
        state
            .clocks
            .get(&clock.id)
            .and_then(|c| c.track_str_id.clone())
    };
    vlc_clock_main_CreateSlave(&clock.owner, track_id.as_deref(), cat, None)
}

/// Frees resources associated with a `vlc_clock_t` (`vlc_clock_Delete`).
pub fn vlc_clock_Delete(mut clock: vlc_clock_t) {
    clock.cleanup_inner();
}

fn update_internal(
    clock: &vlc_clock_t,
    system_now: VlcTick,
    ts: VlcTick,
    rate: f64,
    frame_rate: u32,
    frame_rate_base: u32,
) -> VlcTick {
    let _gate = ScopedGate::acquire(&clock.owner);

    let (drift, reported_system, reported_ts, cbs, discontinuity_listeners) = {
        let mut state = clock.owner.state.lock().unwrap();

        let ctx_id = if state.first_pcr.system != VLC_TICK_INVALID {
            state.select_context(clock.id, system_now, ts, true)
        } else {
            state
                .clocks
                .get(&clock.id)
                .map(|c| c.context_id)
                .unwrap_or(state.current_context.id)
        };

        let Some(record) = state.clocks.get(&clock.id).cloned() else {
            return VLC_TICK_INVALID;
        };

        if !rate.is_finite() || rate <= 0.0 {
            return VLC_TICK_INVALID;
        }

        if record.role.is_master() {
            if ts == VLC_TICK_INVALID || system_now == VLC_TICK_INVALID {
                return VLC_TICK_INVALID;
            }
            if ctx_id != state.current_context.id {
                return VLC_TICK_INVALID;
            }

            let mut listeners = Vec::new();
            if system_now != VLC_TICK_MAX {
                let last = state.current_context.last;
                let prev_rate = state.current_context.rate;

                if last.system != VLC_TICK_INVALID && ts != last.stream {
                    if (rate - prev_rate).abs() < f64::EPSILON {
                        let system_diff = system_now - last.system;
                        let stream_diff = ts - last.stream;
                        let instant_coeff = (system_diff as f64) / (stream_diff as f64) * rate;
                        let decreasing_ts = system_diff < 0 || stream_diff < 0;
                        let coefficient_unstable = instant_coeff > 1.0 + COEFF_THRESHOLD
                            || instant_coeff < 1.0 - COEFF_THRESHOLD;

                        if decreasing_ts || coefficient_unstable {
                            if let Some(logger) = &state.logger {
                                if decreasing_ts {
                                    logger.warn(&format!(
                                        "resetting master clock: decreasing ts: system: {system_diff}, stream: {stream_diff}"
                                    ));
                                } else {
                                    logger.warn(&format!(
                                        "resetting master clock: coefficient too unstable: {instant_coeff}"
                                    ));
                                }
                            }
                            if let (Some(tracer), Some(tid)) =
                                (&state.tracer, &record.track_str_id)
                            {
                                tracer.trace_event(tid, "reset_bad_source");
                            }
                            listeners = state.collect_discontinuity_callbacks();
                            state.current_context.coeff = 1.0;
                            state.coeff_avg.reset_and_fill(1.0);
                        } else {
                            state.coeff_avg.update(instant_coeff);
                            state.current_context.coeff = state.coeff_avg.get();
                        }
                    }
                } else {
                    state.wait_sync_ref_priority = u32::MAX;
                    state.current_context.wait_sync_ref = ClockPoint::invalid();
                    listeners = state.collect_discontinuity_callbacks();
                }

                let new_offset =
                    state.compute_offset(&state.current_context, system_now, ts, rate);
                state.current_context.offset = new_offset;
                state.current_context.rate = rate;
                state.current_context.last = ClockPoint::new(system_now, ts);

                if let (Some(tracer), Some(tid)) = (&state.tracer, &record.track_str_id) {
                    tracer.trace_coeff(
                        tid,
                        state.current_context.offset,
                        state.current_context.coeff,
                    );
                }
                clock.owner.wake_all();
            }

            let reported_ts = if record.delay > 0 && state.delay < 0 && ts > -state.delay {
                ts + state.delay
            } else {
                ts
            };
            let drift = 0;

            if let (Some(tracer), Some(tid)) = (&state.tracer, &record.track_str_id)
                && system_now != VLC_TICK_MAX
                && system_now != VLC_TICK_INVALID
            {
                tracer.trace_render(
                    tid,
                    system_now,
                    reported_ts,
                    drift,
                    state.current_context.clock_id,
                );
            }

            (drift, system_now, reported_ts, record.cbs, listeners)
        } else {
            if system_now == VLC_TICK_MAX {
                (VLC_TICK_MAX, VLC_TICK_MAX, ts, record.cbs, Vec::new())
            } else {
                let has_sync = state.first_pcr.system != VLC_TICK_INVALID
                    || state
                        .context_by_id(ctx_id)
                        .is_some_and(|c| c.wait_sync_ref.stream != VLC_TICK_INVALID);

                let (computed, drift) = if has_sync {
                    let computed = state.to_system_with_ctx(clock.id, ctx_id, system_now, ts, rate);
                    (computed, computed - system_now)
                } else {
                    (system_now, 0)
                };

                if let (Some(tracer), Some(tid)) = (&state.tracer, &record.track_str_id)
                    && computed != VLC_TICK_MAX
                    && computed != VLC_TICK_INVALID
                {
                    let cid = state
                        .context_by_id(ctx_id)
                        .map(|c| c.clock_id)
                        .unwrap_or(0);
                    tracer.trace_render(tid, computed, ts, drift, cid);
                }

                (drift, computed, ts, record.cbs, Vec::new())
            }
        }
    };

    for listener in discontinuity_listeners {
        listener.invoke_discontinuity();
    }
    if let Some(cb) = cbs {
        cb.invoke(reported_system, reported_ts, rate, frame_rate, frame_rate_base);
    }

    drift
}

/// Updates the clock drift and returns the drift (`vlc_clock_Update`).
pub fn vlc_clock_Update(
    clock: &vlc_clock_t,
    system_now: VlcTick,
    ts: VlcTick,
    rate: f64,
) -> VlcTick {
    update_internal(clock, system_now, ts, rate, 0, 0)
}

/// Updates the video clock drift and passes FPS metadata to update callbacks (`vlc_clock_UpdateVideo`).
pub fn vlc_clock_UpdateVideo(
    clock: &vlc_clock_t,
    system_now: VlcTick,
    ts: VlcTick,
    rate: f64,
    frame_rate: u32,
    frame_rate_base: u32,
) -> VlcTick {
    update_internal(clock, system_now, ts, rate, frame_rate, frame_rate_base)
}

/// Resets the clock drift (`vlc_clock_Reset`).
pub fn vlc_clock_Reset(clock: &vlc_clock_t) {
    let _gate = ScopedGate::acquire(&clock.owner);
    let cbs = {
        let mut state = clock.owner.state.lock().unwrap();
        let Some(record) = state.clocks.get(&clock.id).cloned() else {
            return;
        };

        if let (Some(tracer), Some(tid)) = (&state.tracer, &record.track_str_id) {
            tracer.trace_event(tid, "reset_user");
        }

        if record.role.is_input() && state.first_pcr.system == VLC_TICK_INVALID {
            let ctx_id = record.context_id;
            let has_start = state
                .context_by_id(ctx_id)
                .is_some_and(|c| c.start_time.system != VLC_TICK_INVALID);
            if has_start {
                let is_current = ctx_id == state.current_context.id;
                if is_current {
                    let has_other_clock = state
                        .current_context
                        .using_clocks
                        .iter()
                        .any(|&cid| cid != clock.id);
                    if !has_other_clock {
                        state.current_context.reset();
                    } else {
                        let internal_id = state.next_context_internal_id;
                        state.next_context_internal_id += 1;
                        let next_cid = state.current_context.clock_id.wrapping_add(1);
                        let new_ctx = ClockContext::new(internal_id, next_cid);
                        let old_ctx = std::mem::replace(&mut state.current_context, new_ctx);
                        state.prev_contexts.push(old_ctx);
                    }
                }
            }
            return;
        }

        let main_ctx_id = state.current_context.id;
        if record.context_id != main_ctx_id {
            state.switch_context(clock.id, main_ctx_id);
        }

        if record.role.is_master() {
            let clock_delay = state.clocks.get(&clock.id).map(|c| c.delay).unwrap_or(0);
            if clock_delay != 0 && state.delay != 0 {
                let delta = clock_delay + state.delay;
                if delta > 0 {
                    if let Some(c) = state.clocks.get_mut(&clock.id) {
                        c.delay = delta;
                    }
                    state.delay = 0;
                } else {
                    if let Some(c) = state.clocks.get_mut(&clock.id) {
                        c.delay = 0;
                    }
                    state.delay = delta;
                }
            }
        }

        record.cbs
    };

    if let Some(cb) = cbs {
        cb.invoke(VLC_TICK_INVALID, VLC_TICK_INVALID, 1.0, 0, 0);
    }
}

/// Changes the clock delay (`vlc_clock_SetDelay`).
///
/// For a master clock, returns the delta introduced (how long the owner may need to wait);
/// for a slave clock, updates the local delay and returns `0`.
pub fn vlc_clock_SetDelay(clock: &vlc_clock_t, ts_delay: VlcTick) -> VlcTick {
    let _gate = ScopedGate::acquire(&clock.owner);
    let mut state = clock.owner.state.lock().unwrap();

    let Some(is_master) = state.clocks.get(&clock.id).map(|c| c.role.is_master()) else {
        return 0;
    };

    let ret = if is_master {
        let current_delay = state.clocks.get(&clock.id).map(|c| c.delay).unwrap_or(0);
        let delta = ts_delay - current_delay;
        if delta > 0 {
            state.delay = 0;
            if let Some(c) = state.clocks.get_mut(&clock.id) {
                c.delay = ts_delay;
            }
        } else {
            state.delay = delta;
        }
        delta
    } else {
        if let Some(c) = state.clocks.get_mut(&clock.id) {
            c.delay = ts_delay;
        }
        0
    };

    clock.owner.wake_all();
    ret
}

/// Locks the clock mutex (`vlc_clock_Lock`).
pub fn vlc_clock_Lock(clock: &vlc_clock_t) {
    clock.owner.lock();
}

/// Unlocks the clock mutex (`vlc_clock_Unlock`).
pub fn vlc_clock_Unlock(clock: &vlc_clock_t) {
    clock.owner.unlock();
}

/// Indicates whether the clock is paused (`vlc_clock_IsPaused`).
pub fn vlc_clock_IsPaused(clock: &vlc_clock_t) -> bool {
    let _gate = ScopedGate::acquire(&clock.owner);
    let state = clock.owner.state.lock().unwrap();
    state.paused
}

/// Waits for a system timestamp or until interrupted by a clock state change (`vlc_clock_Wait`).
///
/// Returns `0` if signaled/woken, or [`VLC_CLOCK_WAIT_TIMEOUT`] on timeout.
pub fn vlc_clock_Wait(clock: &vlc_clock_t, system_deadline: VlcTick) -> i32 {
    let me = thread::current().id();
    let saved_depth = {
        let mut gate = clock.owner.gate.lock().unwrap();
        if gate.owner == Some(me) {
            let d = gate.depth;
            gate.owner = None;
            gate.depth = 0;
            clock.owner.gate_cv.notify_all();
            d
        } else {
            0
        }
    };

    let result = {
        let mut seq_guard = clock.owner.wait_seq.lock().unwrap();
        let initial_seq = *seq_guard;
        let now = vlc_clock_now();
        if system_deadline <= now {
            VLC_CLOCK_WAIT_TIMEOUT
        } else {
            let timeout = Duration::from_micros((system_deadline - now) as u64);
            let deadline_instant = Instant::now() + timeout;
            loop {
                if *seq_guard != initial_seq {
                    break 0;
                }
                let remaining = deadline_instant.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    break VLC_CLOCK_WAIT_TIMEOUT;
                }
                let (next_guard, wait_res) =
                    clock.owner.wait_cv.wait_timeout(seq_guard, remaining).unwrap();
                seq_guard = next_guard;
                if *seq_guard != initial_seq {
                    break 0;
                }
                if wait_res.timed_out() {
                    break VLC_CLOCK_WAIT_TIMEOUT;
                }
            }
        }
    };

    if saved_depth > 0 {
        let mut gate = clock.owner.gate.lock().unwrap();
        while gate.owner.is_some() {
            gate = clock.owner.gate_cv.wait(gate).unwrap();
        }
        gate.owner = Some(me);
        gate.depth = saved_depth;
    }

    result
}

/// Wakes up any threads waiting in [`vlc_clock_Wait`] (`vlc_clock_Wake`).
pub fn vlc_clock_Wake(clock: &vlc_clock_t) {
    let _gate = ScopedGate::acquire(&clock.owner);
    clock.owner.wake_all();
}

/// Adds an event listener to the clock (`vlc_clock_AddListener`).
pub fn vlc_clock_AddListener(
    clock: &vlc_clock_t,
    cbs: vlc_clock_event_cbs,
) -> Option<vlc_clock_listener_id> {
    let _gate = ScopedGate::acquire(&clock.owner);
    let mut state = clock.owner.state.lock().unwrap();
    let id = state.next_listener_id;
    state.next_listener_id += 1;
    state.listeners.push(ListenerRecord {
        id,
        clock_id: clock.id,
        cbs,
    });
    Some(vlc_clock_listener_id {
        id,
        clock_id: clock.id,
    })
}

/// Removes a registered event listener (`vlc_clock_RemoveListener`).
pub fn vlc_clock_RemoveListener(clock: &vlc_clock_t, listener_id: vlc_clock_listener_id) {
    let _gate = ScopedGate::acquire(&clock.owner);
    let mut state = clock.owner.state.lock().unwrap();
    state
        .listeners
        .retain(|l| !(l.id == listener_id.id && l.clock_id == listener_id.clock_id));
}

/// Converts a stream timestamp to system time (`vlc_clock_ConvertToSystem`).
pub fn vlc_clock_ConvertToSystem(
    clock: &vlc_clock_t,
    system_now: VlcTick,
    ts: VlcTick,
    rate: f64,
    clock_id: Option<&mut u32>,
) -> VlcTick {
    let _gate = ScopedGate::acquire(&clock.owner);
    let mut state = clock.owner.state.lock().unwrap();
    let ctx_id = state.select_context(clock.id, system_now, ts, false);
    if let Some(out_id) = clock_id {
        *out_id = state.context_by_id(ctx_id).map(|c| c.clock_id).unwrap_or(0);
    }
    let converted = state.to_system_with_ctx(clock.id, ctx_id, system_now, ts, rate);
    if let Some(record) = state.clocks.get_mut(&clock.id) {
        record.last_conversion = converted;
    }
    converted
}

/// Starts a clock based on the given start point (`vlc_clock_Start`).
pub fn vlc_clock_Start(clock: &vlc_clock_t, mut start_date: VlcTick, first_ts: VlcTick) {
    let _gate = ScopedGate::acquire(&clock.owner);
    let mut state = clock.owner.state.lock().unwrap();

    let Some(is_input) = state.clocks.get(&clock.id).map(|c| c.role.is_input()) else {
        return;
    };

    if is_input {
        if state.first_pcr.system != VLC_TICK_INVALID {
            return;
        }
        if let Some(last_prev) = state.prev_contexts.last() {
            state.current_context.clock_id = last_prev.clock_id.wrapping_add(1);
        }
        state.current_context.start_time = ClockPoint::new(start_date, first_ts);
        let offset = state.compute_offset(&state.current_context, start_date, first_ts, 1.0);
        state.current_context.offset = offset;
        state.wait_sync_ref_priority = u32::MAX;
        let main_ctx_id = state.current_context.id;
        state.switch_context(clock.id, main_ctx_id);
        return;
    }

    if state.paused && state.pause_date != VLC_TICK_INVALID {
        start_date = state.pause_date;
    }

    if let Some(record) = state.clocks.get_mut(&clock.id)
        && record.last_conversion == VLC_TICK_INVALID
    {
        record.last_conversion = start_date;
    }

    let ctx_id = state.select_context(clock.id, start_date, first_ts, true);
    let Some(ctx_snapshot) = state.context_by_id(ctx_id).cloned() else {
        return;
    };
    if ctx_snapshot.start_time.system == VLC_TICK_INVALID {
        return;
    }
    state.switch_context(clock.id, ctx_id);

    let clock_priority = state
        .clocks
        .get(&clock.id)
        .map(|c| c.priority)
        .unwrap_or(u32::MAX);
    if clock_priority >= state.wait_sync_ref_priority {
        return;
    }

    let mut pcr_delay = (((first_ts - ctx_snapshot.start_time.stream) as f64
        / ctx_snapshot.rate) as VlcTick)
        + ctx_snapshot.start_time.system
        - start_date;
    if pcr_delay > MAX_PCR_DELAY {
        if let Some(logger) = &state.logger {
            logger.error("Invalid PCR delay! Ignoring it...");
        }
        pcr_delay = 0;
    }

    let input_delay = state.input_dejitter + pcr_delay;
    let delay = input_delay.max(state.output_dejitter);

    state.wait_sync_ref_priority = clock_priority;
    if let Some(ctx) = state.context_by_id_mut(ctx_id) {
        ctx.wait_sync_ref = ClockPoint::new(start_date + delay, first_ts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn master_source_enum_and_constants() {
        assert_eq!(vlc_clock_master_source::VLC_CLOCK_MASTER_AUTO as u32, 0);
        assert_eq!(vlc_clock_master_source::VLC_CLOCK_MASTER_AUDIO as u32, 1);
        assert_eq!(vlc_clock_master_source::VLC_CLOCK_MASTER_INPUT as u32, 2);
        assert_eq!(
            vlc_clock_master_source::VLC_CLOCK_MASTER_MONOTONIC as u32,
            3
        );
        assert_eq!(
            vlc_clock_master_source::try_from(2).unwrap(),
            vlc_clock_master_source::VLC_CLOCK_MASTER_INPUT
        );
        assert!(vlc_clock_master_source::try_from(99).is_err());
        assert_eq!(VLC_TICK_MAX, i64::MAX);
    }

    #[test]
    fn master_slave_sync_and_discontinuity_events() {
        let main = vlc_clock_main_New(None, None);
        let master_updates = Arc::new(AtomicUsize::new(0));
        let master_updates_c = Arc::clone(&master_updates);
        let cbs = vlc_clock_cbs::new(move |_sys, _ts, _rate, _fr, _frb| {
            master_updates_c.fetch_add(1, Ordering::SeqCst);
        });

        vlc_clock_main_Lock(&main);
        vlc_clock_main_SetFirstPcr(&main, 1_000_000, VLC_TICK_0);
        let master = vlc_clock_main_CreateMaster(&main, Some("audio"), Some(cbs)).unwrap();
        let slave = vlc_clock_main_CreateSlave(&main, Some("video"), EsCategory::Video, None).unwrap();
        vlc_clock_main_Unlock(&main);

        let discontinuities = Arc::new(AtomicUsize::new(0));
        let disc_c = Arc::clone(&discontinuities);
        vlc_clock_Lock(&slave);
        let listener = vlc_clock_AddListener(
            &slave,
            vlc_clock_event_cbs::new(move || {
                disc_c.fetch_add(1, Ordering::SeqCst);
            }),
        )
        .unwrap();
        vlc_clock_Unlock(&slave);

        vlc_clock_Lock(&master);
        let drift = vlc_clock_Update(&master, 2_000_000, 1_000_000, 1.0);
        assert_eq!(drift, 0);
        let drift2 = vlc_clock_Update(&master, 3_000_000, 2_000_000, 1.0);
        assert_eq!(drift2, 0);
        vlc_clock_Unlock(&master);

        assert_eq!(master_updates.load(Ordering::SeqCst), 2);
        assert_eq!(discontinuities.load(Ordering::SeqCst), 1);

        vlc_clock_Lock(&slave);
        let mut clock_id = 99;
        let sys_ts = vlc_clock_ConvertToSystem(&slave, 3_500_000, 2_500_000, 1.0, Some(&mut clock_id));
        assert_eq!(clock_id, 0);
        assert_eq!(sys_ts, 3_500_000);
        vlc_clock_RemoveListener(&slave, listener);
        vlc_clock_Unlock(&slave);

        vlc_clock_Delete(slave);
        vlc_clock_Delete(master);
        vlc_clock_main_Delete(main);
    }

    #[test]
    fn pause_resume_and_delay_adjustment() {
        let main = vlc_clock_main_New(None, None);
        vlc_clock_main_Lock(&main);
        vlc_clock_main_SetFirstPcr(&main, 1_000_000, VLC_TICK_0);
        let master = vlc_clock_main_CreateMaster(&main, Some("audio"), None).unwrap();
        let slave = vlc_clock_main_CreateSlave(&main, Some("video"), EsCategory::Video, None).unwrap();
        vlc_clock_main_Unlock(&main);

        vlc_clock_Lock(&master);
        vlc_clock_Update(&master, 2_000_000, 1_000_000, 1.0);
        assert!(!vlc_clock_IsPaused(&master));
        vlc_clock_Unlock(&master);

        vlc_clock_main_Lock(&main);
        vlc_clock_main_ChangePause(&main, 2_100_000, true);
        assert!(vlc_clock_IsPaused(&slave));
        vlc_clock_main_ChangePause(&main, 2_600_000, false);
        assert!(!vlc_clock_IsPaused(&slave));
        vlc_clock_main_Unlock(&main);

        vlc_clock_Lock(&slave);
        // 500ms pause shifts timeline forward by 500_000 ticks.
        let shifted = vlc_clock_ConvertToSystem(&slave, 2_600_000, 1_000_000, 1.0, None);
        assert_eq!(shifted, 2_500_000);

        let ret = vlc_clock_SetDelay(&slave, 50_000);
        assert_eq!(ret, 0);
        let delayed = vlc_clock_ConvertToSystem(&slave, 2_600_000, 1_000_000, 1.0, None);
        assert_eq!(delayed, 2_550_000);
        vlc_clock_Unlock(&slave);

        vlc_clock_Delete(slave);
        vlc_clock_Delete(master);
        vlc_clock_main_Delete(main);
    }

    #[test]
    fn start_input_and_wake_wait() {
        let main = vlc_clock_main_New(None, None);
        vlc_clock_main_Lock(&main);
        let input_master = vlc_clock_main_CreateInputMaster(&main).unwrap();
        let out_slave = vlc_clock_CreateSlave(&input_master, EsCategory::Audio).unwrap();
        vlc_clock_Start(&input_master, 5_000_000, 100_000);
        vlc_clock_main_Unlock(&main);

        vlc_clock_Lock(&out_slave);
        let sys = vlc_clock_ConvertToSystem(&out_slave, 5_000_000, 200_000, 1.0, None);
        assert_eq!(sys, 5_100_000);
        // Past deadline immediately times out cleanly without deadlocking.
        let wait_res = vlc_clock_Wait(&out_slave, VLC_TICK_0);
        assert_eq!(wait_res, VLC_CLOCK_WAIT_TIMEOUT);
        vlc_clock_Wake(&out_slave);
        vlc_clock_Unlock(&out_slave);

        vlc_clock_Delete(out_slave);
        vlc_clock_Delete(input_master);
        vlc_clock_main_Delete(main);
    }
}
