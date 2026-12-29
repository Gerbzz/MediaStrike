//! Pure-Rust port of `videolan/vlc` `src/clock/clock.c` (and companion
//! definitions from `src/clock/clock.h` / `src/clock/clock_internal.h`):
//! output modules synchronisation clock.
//!
//! Upstream provenance:
//! - Original file: `src/clock/clock.c` (~1435 LOC)
//! - Copyright (C) 2018-2019 VLC authors, VideoLAN and Videolabs SAS
//! - Copyright (C) 2024 Videolabs
//! - Authors: Thomas Guillem, Alexandre Janniaux
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GPL-2.0-or-later.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Maximum allowed coefficient deviation around `1.0` (`[0.8, 1.2]`) before
/// the master clock treats the source as unstable and resets.
pub const COEFF_THRESHOLD: f64 = 0.2;

/// Maximum valid PCR delay (`MAX_PCR_DELAY = VLC_TICK_FROM_SEC(60)`).
pub const MAX_PCR_DELAY: VlcTick = vlc_tick_from_sec(60);

/// Default buffering / input dejitter (`DEFAULT_PTS_DELAY = VLC_TICK_FROM_MS(300)`).
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Maximum advance of actual audio playback time to coded PTS
/// (`AOUT_MAX_PTS_ADVANCE = VLC_TICK_FROM_MS(40)`).
pub const AOUT_MAX_PTS_ADVANCE: VlcTick = vlc_tick_from_ms(40);

/// Sentinel maximum tick (`VLC_TICK_MAX = INT64_MAX`), used for forced updates.
pub const VLC_TICK_MAX: VlcTick = i64::MAX;

/// Sentinel minimum tick (`VLC_TICK_MIN = INT64_MIN`).
pub const VLC_TICK_MIN: VlcTick = i64::MIN;

/// Moving average window range used for `coeff_avg` in `vlc_clock_main_New`.
pub const COEFF_AVG_RANGE: i32 = 10;

/// Master clock source selection (`enum vlc_clock_master_source`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum vlc_clock_master_source {
    #[default]
    Auto = 0,
    Audio = 1,
    Input = 2,
    Monotonic = 3,
}

pub const VLC_CLOCK_MASTER_AUTO: vlc_clock_master_source = vlc_clock_master_source::Auto;
pub const VLC_CLOCK_MASTER_AUDIO: vlc_clock_master_source = vlc_clock_master_source::Audio;
pub const VLC_CLOCK_MASTER_INPUT: vlc_clock_master_source = vlc_clock_master_source::Input;
pub const VLC_CLOCK_MASTER_MONOTONIC: vlc_clock_master_source = vlc_clock_master_source::Monotonic;

/// Returns a monotonic `VlcTick` timestamp (`vlc_tick_now()`).
pub fn vlc_tick_now() -> VlcTick {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let epoch = EPOCH.get_or_init(Instant::now);
    let micros = epoch.elapsed().as_micros();
    let clamped = micros.min((i64::MAX - VLC_TICK_0) as u128) as i64;
    VLC_TICK_0 + clamped
}

/// Pair of `(system, stream)` timestamps (`clock_point_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ClockPoint {
    pub system: VlcTick,
    pub stream: VlcTick,
}

pub type clock_point_t = ClockPoint;

impl Default for ClockPoint {
    fn default() -> Self {
        Self::invalid()
    }
}

impl ClockPoint {
    pub const fn new(system: VlcTick, stream: VlcTick) -> Self {
        Self { system, stream }
    }

    pub const fn invalid() -> Self {
        Self {
            system: VLC_TICK_INVALID,
            stream: VLC_TICK_INVALID,
        }
    }
}

/// Helper matching `clock_point_Create(system, stream)`.
pub const fn clock_point_Create(system: VlcTick, stream: VlcTick) -> ClockPoint {
    ClockPoint::new(system, stream)
}

/// Long-term moving average helper (`average_t` from `clock_internal.h`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Average {
    pub value: f64,
    pub count: i32,
    pub range: i32,
}

pub type average_t = Average;

impl Default for Average {
    fn default() -> Self {
        Self {
            value: 0.0,
            count: 0,
            range: 1,
        }
    }
}

impl Average {
    pub fn new(range: i32) -> Self {
        let mut avg = Self::default();
        AvgInit(&mut avg, range);
        avg
    }

    pub fn reset(&mut self) {
        AvgReset(self);
    }

    pub fn reset_and_fill(&mut self, value: f64) {
        AvgResetAndFill(self, value);
    }

    pub fn update(&mut self, value: f64) {
        AvgUpdate(self, value);
    }

    pub fn get(&self) -> f64 {
        self.value
    }

    pub fn rescale(&mut self, range: i32) {
        AvgRescale(self, range);
    }
}

pub fn AvgInit(avg: &mut Average, range: i32) {
    avg.range = range.max(1);
    AvgReset(avg);
}

pub fn AvgClean(_avg: &mut Average) {}

pub fn AvgReset(avg: &mut Average) {
    avg.value = 0.0;
    avg.count = 0;
}

pub fn AvgResetAndFill(avg: &mut Average, value: f64) {
    avg.value = value;
    avg.count = avg.range;
}

/// Calculates `(previous_average * (range - 1) + new_value) / range` (ramping up while `count < range`).
pub fn AvgUpdate(avg: &mut Average, value: f64) {
    let range = avg.range.max(1);
    let (average_weight, divider) = if avg.count < range {
        let w = avg.count;
        avg.count += 1;
        (w, avg.count)
    } else {
        (range - 1, range)
    };
    let tmp = (average_weight as f64) * avg.value + value;
    avg.value = tmp / (divider as f64);
}

pub fn AvgGet(avg: &Average) -> f64 {
    avg.value
}

pub fn AvgRescale(avg: &mut Average, range: i32) {
    let new_range = range.max(1);
    let tmp = avg.value * (avg.range as f64);
    avg.range = new_range;
    avg.value = tmp / (avg.range as f64);
}

/// Log severity emitted by the clock subsystem.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcClockLogLevel {
    Debug,
    Warning,
    Error,
}

/// Optional logger sink replacing `struct vlc_logger *`.
pub trait VlcClockLogger: Send + Sync {
    fn log(&self, level: VlcClockLogLevel, module: &str, message: &str);
}

/// Structured trace record emitted by `TraceRender` and clock reset/coeff hooks.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcClockTraceRecord {
    pub ts: VlcTick,
    pub trace_type: String,
    pub id: String,
    pub mode: Option<String>,
    pub event: Option<String>,
    pub clock_id: Option<u32>,
    pub pts: Option<VlcTick>,
    pub render_ts: Option<VlcTick>,
    pub render_pts: Option<VlcTick>,
    pub drift: Option<VlcTick>,
    pub offset: Option<VlcTick>,
    pub coeff: Option<f64>,
}

/// Optional tracer sink replacing `struct vlc_tracer *`.
pub trait VlcClockTracer: Send + Sync {
    fn trace(&self, record: VlcClockTraceRecord);
}

/// Update callback structure (`struct vlc_clock_cbs`).
#[derive(Clone)]
pub struct VlcClockCbs {
    pub on_update: Arc<dyn Fn(VlcTick, VlcTick, f64, u32, u32) + Send + Sync>,
}

pub type vlc_clock_cbs = VlcClockCbs;

impl VlcClockCbs {
    pub fn new<F>(on_update: F) -> Self
    where
        F: Fn(VlcTick, VlcTick, f64, u32, u32) + Send + Sync + 'static,
    {
        Self {
            on_update: Arc::new(on_update),
        }
    }
}

/// Event callback structure (`struct vlc_clock_event_cbs`).
#[derive(Clone, Default)]
pub struct VlcClockEventCbs {
    pub on_discontinuity: Option<Arc<dyn Fn() + Send + Sync>>,
}

pub type vlc_clock_event_cbs = VlcClockEventCbs;

impl VlcClockEventCbs {
    pub fn new<F>(on_discontinuity: F) -> Self
    where
        F: Fn() + Send + Sync + 'static,
    {
        Self {
            on_discontinuity: Some(Arc::new(on_discontinuity)),
        }
    }
}

/// Opaque handle returned by `vlc_clock_AddListener` (`vlc_clock_listener_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcClockListenerId {
    id: u64,
    clock_handle: u64,
}

pub type vlc_clock_listener_id = VlcClockListenerId;

#[derive(Clone)]
struct ListenerEntry {
    id: u64,
    clock_handle: u64,
    cbs: VlcClockEventCbs,
}

/// Clock operations table variant (`struct vlc_clock_ops`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ClockOpsKind {
    Master,
    Slave,
    InputMaster,
    InputSlave,
}

/// Snapshot / internal state of a clock timeline context (`struct vlc_clock_context`).
#[derive(Debug, Clone)]
pub struct VlcClockContext {
    pub rate: f64,
    pub coeff: f64,
    pub offset: VlcTick,
    pub clock_id: u32,
    pub last: ClockPoint,
    pub wait_sync_ref: ClockPoint,
    /// Start point emitted by buffering to indicate when playback supposedly
    /// started (does not account for output latency when an output drives `main_clock`).
    pub start_time: ClockPoint,
    using_clocks: Vec<u64>,
}

pub type vlc_clock_context = VlcClockContext;

impl VlcClockContext {
    fn new() -> Self {
        let mut ctx = Self {
            rate: 1.0,
            coeff: 1.0,
            offset: 0,
            clock_id: 0,
            last: ClockPoint::invalid(),
            wait_sync_ref: ClockPoint::invalid(),
            start_time: ClockPoint::invalid(),
            using_clocks: Vec::new(),
        };
        ctx.reset();
        ctx
    }

    fn reset(&mut self) {
        self.coeff = 1.0;
        self.rate = 1.0;
        self.offset = 0;
        self.wait_sync_ref = ClockPoint::invalid();
        self.last = ClockPoint::invalid();
        self.start_time = ClockPoint::invalid();
    }

    fn stream_to_system(&self, ts: VlcTick) -> VlcTick {
        if self.last.system == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        (((ts - self.start_time.stream) as f64 * self.coeff / self.rate) as VlcTick)
            + self.offset
            + self.start_time.system
    }
}

#[derive(Clone)]
struct ClockEntry {
    handle: u64,
    ops: ClockOpsKind,
    delay: VlcTick,
    priority: u32,
    track_str_id: Option<String>,
    cbs: Option<VlcClockCbs>,
    context: Option<u64>,
    last_conversion: VlcTick,
}

enum DeferredAction {
    Update {
        cbs: VlcClockCbs,
        system_ts: VlcTick,
        ts: VlcTick,
        rate: f64,
        frame_rate: u32,
        frame_rate_base: u32,
    },
    Discontinuity {
        cbs: VlcClockEventCbs,
    },
    Log {
        level: VlcClockLogLevel,
        message: String,
    },
    Trace(VlcClockTraceRecord),
}

struct ClockMainData {
    logger: Option<Arc<dyn VlcClockLogger>>,
    tracer: Option<Arc<dyn VlcClockTracer>>,

    master: Option<u64>,
    input_master: Option<u64>,

    rc: usize,

    coeff_avg: Average,
    delay: VlcTick,

    main_context: u64,
    contexts: HashMap<u64, VlcClockContext>,
    prev_contexts: Vec<u64>,
    clocks: HashMap<u64, ClockEntry>,

    paused: bool,
    pause_date: VlcTick,

    wait_sync_ref_priority: u32,
    first_pcr: ClockPoint,

    output_dejitter: VlcTick,
    input_dejitter: VlcTick,

    listeners: Vec<ListenerEntry>,
    next_id: u64,
}

struct LogicalLockState {
    owner: Option<ThreadId>,
}

struct ClockMainInner {
    lock_state: Mutex<LogicalLockState>,
    lock_cond: Condvar,
    wait_epoch: Mutex<u64>,
    wait_cond: Condvar,
    data: Mutex<ClockMainData>,
}

static GLOBAL_LOCK_DIAG_COUNTER: AtomicU64 = AtomicU64::new(0);

impl ClockMainInner {
    fn lock_logical(&self) {
        let me = thread::current().id();
        let mut guard = self
            .lock_state
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        assert!(
            guard.owner != Some(me),
            "vlc_clock_main_t logical mutex is non-recursive"
        );
        while guard.owner.is_some() {
            guard = self
                .lock_cond
                .wait(guard)
                .unwrap_or_else(|e| e.into_inner());
        }
        guard.owner = Some(me);
        GLOBAL_LOCK_DIAG_COUNTER.fetch_add(1, Ordering::Relaxed);
    }

    fn unlock_logical(&self) {
        let me = thread::current().id();
        let mut guard = self
            .lock_state
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        assert_eq!(
            guard.owner,
            Some(me),
            "vlc_clock_main_t unlocked by thread that does not hold the lock"
        );
        guard.owner = None;
        self.lock_cond.notify_one();
    }

    fn is_locked_by_current_thread(&self) -> bool {
        let me = thread::current().id();
        let guard = self
            .lock_state
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        guard.owner == Some(me)
    }

    fn assert_locked(&self) {
        assert!(
            self.is_locked_by_current_thread(),
            "vlc_clock_main_t mutex must be locked"
        );
    }

    fn broadcast_cond(&self) {
        let mut epoch = self
            .wait_epoch
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *epoch = epoch.wrapping_add(1);
        self.wait_cond.notify_all();
    }

    fn wait_until(&self, deadline: VlcTick) -> VlcResult<()> {
        self.assert_locked();
        let start_epoch = *self
            .wait_epoch
            .lock()
            .unwrap_or_else(|e| e.into_inner());

        self.unlock_logical();

        let result = {
            let mut epoch_guard = self
                .wait_epoch
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            loop {
                if *epoch_guard != start_epoch {
                    break Ok(());
                }
                let now = vlc_tick_now();
                if now >= deadline {
                    break Err(VlcError::Timeout);
                }
                let remaining_us = (deadline - now) as u64;
                let (new_guard, wait_res) = self
                    .wait_cond
                    .wait_timeout(epoch_guard, Duration::from_micros(remaining_us))
                    .unwrap_or_else(|e| e.into_inner());
                epoch_guard = new_guard;
                if *epoch_guard != start_epoch {
                    break Ok(());
                }
                if wait_res.timed_out() {
                    break Err(VlcError::Timeout);
                }
            }
        };

        self.lock_logical();
        result
    }
}

/// Main clock coordinating master and slave elementary stream clocks (`vlc_clock_main_t`).
#[derive(Clone)]
pub struct VlcClockMain {
    inner: Arc<ClockMainInner>,
}

pub type vlc_clock_main_t = VlcClockMain;

/// RAII lock guard for `VlcClockMain`.
pub struct VlcClockMainGuard<'a> {
    main: &'a VlcClockMain,
}

impl Drop for VlcClockMainGuard<'_> {
    fn drop(&mut self) {
        self.main.unlock();
    }
}

/// Individual elementary stream or input clock handle (`vlc_clock_t`).
pub struct VlcClock {
    inner: Arc<ClockMainInner>,
    handle: u64,
    deleted: bool,
}

pub type vlc_clock_t = VlcClock;

/// RAII lock guard for `VlcClock`.
pub struct VlcClockGuard<'a> {
    clock: &'a VlcClock,
}

impl Drop for VlcClockGuard<'_> {
    fn drop(&mut self) {
        self.clock.unlock();
    }
}

impl Drop for VlcClock {
    fn drop(&mut self) {
        if !self.deleted {
            let already_locked = self.inner.is_locked_by_current_thread();
            if !already_locked {
                self.inner.lock_logical();
            }
            self.delete_locked_internal();
            if !already_locked {
                self.inner.unlock_logical();
            }
        }
    }
}

fn flush_actions(
    logger: &Option<Arc<dyn VlcClockLogger>>,
    tracer: &Option<Arc<dyn VlcClockTracer>>,
    actions: Vec<DeferredAction>,
) {
    for action in actions {
        match action {
            DeferredAction::Update {
                cbs,
                system_ts,
                ts,
                rate,
                frame_rate,
                frame_rate_base,
            } => {
                (cbs.on_update)(system_ts, ts, rate, frame_rate, frame_rate_base);
            }
            DeferredAction::Discontinuity { cbs } => {
                if let Some(cb) = &cbs.on_discontinuity {
                    cb();
                }
            }
            DeferredAction::Log { level, message } => {
                if let Some(l) = logger {
                    l.log(level, "clock", &message);
                }
            }
            DeferredAction::Trace(rec) => {
                if let Some(t) = tracer {
                    t.trace(rec);
                }
            }
        }
    }
}

impl ClockMainData {
    fn alloc_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn push_log(&self, actions: &mut Vec<DeferredAction>, level: VlcClockLogLevel, message: String) {
        if self.logger.is_some() {
            actions.push(DeferredAction::Log { level, message });
        }
    }

    fn send_discontinuity(&self, actions: &mut Vec<DeferredAction>) {
        for l in &self.listeners {
            if l.cbs.on_discontinuity.is_some() {
                actions.push(DeferredAction::Discontinuity { cbs: l.cbs.clone() });
            }
        }
    }

    fn trace_render(
        &self,
        actions: &mut Vec<DeferredAction>,
        trace_type: &str,
        id: &str,
        now: VlcTick,
        pts: VlcTick,
        drift: VlcTick,
        clock_id: u32,
    ) {
        if self.tracer.is_none() {
            return;
        }
        if now != VLC_TICK_MAX && now != VLC_TICK_INVALID {
            actions.push(DeferredAction::Trace(VlcClockTraceRecord {
                ts: vlc_tick_now(),
                trace_type: trace_type.to_string(),
                id: id.to_string(),
                mode: Some("realtime".to_string()),
                event: None,
                clock_id: Some(clock_id),
                pts: Some(pts),
                render_ts: Some(now),
                render_pts: None,
                drift: Some(drift),
                offset: None,
                coeff: None,
            }));
            actions.push(DeferredAction::Trace(VlcClockTraceRecord {
                ts: now,
                trace_type: trace_type.to_string(),
                id: id.to_string(),
                mode: Some("representative".to_string()),
                event: None,
                clock_id: None,
                pts: None,
                render_ts: None,
                render_pts: Some(pts),
                drift: Some(drift),
                offset: None,
                coeff: None,
            }));
        } else {
            actions.push(DeferredAction::Trace(VlcClockTraceRecord {
                ts: vlc_tick_now(),
                trace_type: trace_type.to_string(),
                id: id.to_string(),
                mode: None,
                event: None,
                clock_id: None,
                pts: Some(pts),
                render_ts: None,
                render_pts: None,
                drift: None,
                offset: None,
                coeff: None,
            }));
        }
    }

    fn trace_event(&self, actions: &mut Vec<DeferredAction>, trace_type: &str, id: &str, event: &str) {
        if self.tracer.is_none() {
            return;
        }
        actions.push(DeferredAction::Trace(VlcClockTraceRecord {
            ts: vlc_tick_now(),
            trace_type: trace_type.to_string(),
            id: id.to_string(),
            mode: None,
            event: Some(event.to_string()),
            clock_id: None,
            pts: None,
            render_ts: None,
            render_pts: None,
            drift: None,
            offset: None,
            coeff: None,
        }));
    }

    fn compute_offset(
        &self,
        ctx_id: u64,
        system_now: VlcTick,
        ts: VlcTick,
        rate: f64,
    ) -> VlcTick {
        let ctx = &self.contexts[&ctx_id];
        let mut start_stream = ctx.start_time.stream - VLC_TICK_0;
        let mut start_system = ctx.start_time.system - VLC_TICK_0;
        if self.first_pcr.system != VLC_TICK_INVALID {
            start_stream = 0;
            start_system = 0;
        }
        system_now
            - (((ts - start_stream) as f64 * ctx.coeff / rate) as VlcTick)
            - start_system
    }

    fn context_resume(&mut self, ctx_id: u64, delay: VlcTick) {
        let using = self.contexts[&ctx_id].using_clocks.clone();
        for clock_handle in using {
            if let Some(clk) = self.clocks.get_mut(&clock_handle) {
                if clk.last_conversion != VLC_TICK_INVALID {
                    clk.last_conversion += delay;
                }
            }
        }
        let ctx = self.contexts.get_mut(&ctx_id).expect("valid context");
        // Only apply a delay if the clock has a reference point to avoid
        // messing up timings if the stream was paused then seeked.
        if ctx.last.system != VLC_TICK_INVALID {
            ctx.last.system += delay;
            if ctx.start_time.system == VLC_TICK_INVALID {
                ctx.offset += delay;
            }
        }
        if ctx.start_time.system != VLC_TICK_INVALID {
            ctx.start_time.system += delay;
        }
        if ctx.wait_sync_ref.system != VLC_TICK_INVALID {
            ctx.wait_sync_ref.system += delay;
        }
    }

    fn remove_current_context(
        &mut self,
        clock_handle: u64,
        next: Option<u64>,
        actions: &mut Vec<DeferredAction>,
    ) {
        let ctx_handle = self.clocks[&clock_handle]
            .context
            .expect("clock must have context");
        let track_str_id = self.clocks[&clock_handle].track_str_id.clone();

        let clock_id = {
            let ctx = self.contexts.get_mut(&ctx_handle).expect("valid context");
            ctx.using_clocks.retain(|&h| h != clock_handle);
            ctx.clock_id
        };

        let mut removed = false;
        let mut idx = 0;
        while idx < self.prev_contexts.len() {
            let prev_handle = self.prev_contexts[idx];
            let is_next = next == Some(prev_handle);
            let is_empty = self.contexts[&prev_handle].using_clocks.is_empty();
            if is_next || !is_empty {
                break;
            }
            if prev_handle == ctx_handle {
                removed = true;
            }
            self.prev_contexts.remove(idx);
            self.contexts.remove(&prev_handle);
        }

        if let Some(clk) = self.clocks.get_mut(&clock_handle) {
            clk.context = None;
        }

        if let Some(track) = track_str_id {
            if ctx_handle != self.main_context {
                self.push_log(
                    actions,
                    VlcClockLogLevel::Warning,
                    format!(
                        "clock({track}): unused clock context({clock_id}){}",
                        if removed { " (removed)" } else { "" }
                    ),
                );
            }
        }
    }

    fn attach_context(&mut self, clock_handle: u64, ctx_handle: u64) {
        if let Some(ctx) = self.contexts.get_mut(&ctx_handle) {
            ctx.using_clocks.push(clock_handle);
        }
        if let Some(clk) = self.clocks.get_mut(&clock_handle) {
            clk.context = Some(ctx_handle);
        }
    }

    fn switch_context(
        &mut self,
        clock_handle: u64,
        next: Option<u64>,
        actions: &mut Vec<DeferredAction>,
    ) {
        if self.clocks[&clock_handle].context == next {
            return;
        }
        if self.clocks[&clock_handle].context.is_some() {
            self.remove_current_context(clock_handle, next, actions);
        }
        let Some(next_handle) = next else {
            return;
        };
        self.attach_context(clock_handle, next_handle);
        if let Some(track) = self.clocks[&clock_handle].track_str_id.clone() {
            let clock_id = self.contexts[&next_handle].clock_id;
            self.push_log(
                actions,
                VlcClockLogLevel::Debug,
                format!("clock({track}): using clock context({clock_id})"),
            );
        }
    }

    fn monotonic_to_system(
        &mut self,
        clock_handle: u64,
        ctx_handle: u64,
        mut now: VlcTick,
        ts: VlcTick,
        rate: f64,
        actions: &mut Vec<DeferredAction>,
    ) -> VlcTick {
        let clock_priority = self.clocks[&clock_handle].priority;
        let ctx_snapshot = self.contexts[&ctx_handle].clone();

        if ctx_snapshot.wait_sync_ref.system == VLC_TICK_INVALID
            && ctx_snapshot.start_time.system != VLC_TICK_INVALID
        {
            return (((ts - ctx_snapshot.start_time.stream) as f64 / rate) as VlcTick)
                + ctx_snapshot.start_time.system;
        }

        if clock_priority < self.wait_sync_ref_priority
            && ctx_handle == self.main_context
            && self.first_pcr.system != VLC_TICK_INVALID
        {
            if self.paused && self.pause_date != VLC_TICK_INVALID {
                now = self.pause_date;
            }

            let mut pcr_delay = if ctx_snapshot.start_time.system != VLC_TICK_INVALID {
                (((ts - ctx_snapshot.start_time.stream) as f64 / rate) as VlcTick)
                    + ctx_snapshot.start_time.system
                    - now
            } else if self.first_pcr.system != VLC_TICK_INVALID {
                (((ts - self.first_pcr.stream) as f64 / rate) as VlcTick)
                    + self.first_pcr.system
                    - now
            } else {
                0
            };

            if pcr_delay > MAX_PCR_DELAY {
                self.push_log(
                    actions,
                    VlcClockLogLevel::Error,
                    "Invalid PCR delay ! Ignoring it...".to_string(),
                );
                pcr_delay = 0;
            }

            let input_delay = self.input_dejitter + pcr_delay;
            let delay = input_delay.max(self.output_dejitter);

            self.wait_sync_ref_priority = clock_priority;
            if let Some(ctx) = self.contexts.get_mut(&ctx_handle) {
                ctx.wait_sync_ref = ClockPoint::new(now + delay, ts);
            }
        }

        let wait_ref = self.contexts[&ctx_handle].wait_sync_ref;
        (((ts - wait_ref.stream) as f64 / rate) as VlcTick) + wait_ref.system
    }

    fn ops_to_system(
        &mut self,
        clock_handle: u64,
        ctx_handle: u64,
        now: VlcTick,
        ts: VlcTick,
        rate: f64,
        actions: &mut Vec<DeferredAction>,
    ) -> VlcTick {
        let ops = self.clocks[&clock_handle].ops;
        let mut system = self.contexts[&ctx_handle].stream_to_system(ts);
        if system == VLC_TICK_INVALID {
            system = self.monotonic_to_system(clock_handle, ctx_handle, now, ts, rate, actions);
        }
        match ops {
            ClockOpsKind::Master | ClockOpsKind::InputMaster => system,
            ClockOpsKind::Slave | ClockOpsKind::InputSlave => {
                let clock_delay = self.clocks[&clock_handle].delay;
                system + (((clock_delay - self.delay) as f64 * rate) as VlcTick)
            }
        }
    }

    fn context_get_closest(
        &mut self,
        clock_handle: u64,
        ctx_handle: u64,
        system_now: VlcTick,
        ts: VlcTick,
        closest_ctx: &mut Option<u64>,
        closest_diff: &mut VlcTick,
        actions: &mut Vec<DeferredAction>,
    ) {
        let converted = self.ops_to_system(clock_handle, ctx_handle, system_now, ts, 1.0, actions);
        let last_conversion = self.clocks[&clock_handle].last_conversion;
        let diff = converted.saturating_sub(last_conversion).saturating_abs();
        if diff < *closest_diff {
            *closest_diff = diff;
            *closest_ctx = Some(ctx_handle);
        }
    }

    fn get_context(
        &mut self,
        clock_handle: u64,
        system_now: VlcTick,
        ts: VlcTick,
        update: bool,
        actions: &mut Vec<DeferredAction>,
    ) -> u64 {
        let current_ctx = self.clocks[&clock_handle].context;
        let Some(cur_ctx) = current_ctx else {
            return self.main_context;
        };

        if self.prev_contexts.is_empty() || cur_ctx == self.main_context {
            return self.main_context;
        }

        let mut closest_diff = VLC_TICK_MAX;
        let mut closest_ctx: Option<u64> = None;

        let start_idx = self
            .prev_contexts
            .iter()
            .position(|&id| id == cur_ctx)
            .unwrap_or(self.prev_contexts.len());

        let candidates: Vec<u64> = self.prev_contexts[start_idx..].to_vec();
        for ctx_it in candidates {
            self.context_get_closest(
                clock_handle,
                ctx_it,
                system_now,
                ts,
                &mut closest_ctx,
                &mut closest_diff,
                actions,
            );
        }
        let main_ctx = self.main_context;
        self.context_get_closest(
            clock_handle,
            main_ctx,
            system_now,
            ts,
            &mut closest_ctx,
            &mut closest_diff,
            actions,
        );

        let chosen = closest_ctx.unwrap_or(main_ctx);
        if cur_ctx != chosen && update {
            self.switch_context(clock_handle, Some(chosen), actions);
        }
        chosen
    }

    fn main_reset(
        &mut self,
        inner: &ClockMainInner,
        switch_contexts: bool,
        actions: &mut Vec<DeferredAction>,
    ) {
        let main_ctx = self.main_context;
        let coeff = {
            let ctx = self.contexts.get_mut(&main_ctx).expect("main context");
            ctx.reset();
            ctx.coeff
        };
        AvgResetAndFill(&mut self.coeff_avg, coeff);
        self.wait_sync_ref_priority = u32::MAX;
        inner.broadcast_cond();

        if !switch_contexts {
            return;
        }

        while let Some(&ctx_it) = self.prev_contexts.first() {
            let clock_it = self.contexts[&ctx_it]
                .using_clocks
                .first()
                .copied()
                .expect("prev context must have at least one using clock");
            self.switch_context(clock_it, Some(main_ctx), actions);
        }
    }

    fn on_update(
        &self,
        clock_handle: u64,
        system_now: VlcTick,
        ts: VlcTick,
        drift: VlcTick,
        rate: f64,
        frame_rate: u32,
        frame_rate_base: u32,
        actions: &mut Vec<DeferredAction>,
    ) {
        let clk = &self.clocks[&clock_handle];
        if let Some(cbs) = &clk.cbs {
            actions.push(DeferredAction::Update {
                cbs: cbs.clone(),
                system_ts: system_now,
                ts,
                rate,
                frame_rate,
                frame_rate_base,
            });
        }
        if let Some(track) = &clk.track_str_id {
            if system_now != VLC_TICK_INVALID && system_now != VLC_TICK_MAX {
                let clock_id = clk
                    .context
                    .and_then(|c| self.contexts.get(&c))
                    .map_or(0, |c| c.clock_id);
                self.trace_render(actions, "RENDER", track, system_now, ts, drift, clock_id);
            }
        }
    }

    fn master_update_coeff(
        &mut self,
        inner: &ClockMainInner,
        clock_handle: u64,
        ctx_handle: u64,
        system_now: VlcTick,
        ts: VlcTick,
        rate: f64,
        actions: &mut Vec<DeferredAction>,
    ) {
        let track_str_id = self.clocks[&clock_handle].track_str_id.clone();
        let (last, prev_rate) = {
            let ctx = &self.contexts[&ctx_handle];
            (ctx.last, ctx.rate)
        };

        if last.system != VLC_TICK_INVALID && ts != last.stream {
            if rate == prev_rate {
                let system_diff = system_now - last.system;
                let stream_diff = ts - last.stream;
                let instant_coeff = (system_diff as f64) / (stream_diff as f64) * rate;
                let decreasing_ts = system_diff < 0 || stream_diff < 0;
                let coefficient_unstable =
                    instant_coeff > 1.0 + COEFF_THRESHOLD || instant_coeff < 1.0 - COEFF_THRESHOLD;

                if decreasing_ts || coefficient_unstable {
                    if decreasing_ts {
                        self.push_log(
                            actions,
                            VlcClockLogLevel::Warning,
                            format!(
                                "resetting master clock: decreasing ts: system: {system_diff}, stream: {stream_diff}"
                            ),
                        );
                    } else {
                        self.push_log(
                            actions,
                            VlcClockLogLevel::Warning,
                            format!(
                                "resetting master clock: coefficient too unstable: {instant_coeff:.6}"
                            ),
                        );
                    }

                    if let Some(track) = &track_str_id {
                        self.trace_event(actions, "RENDER", track, "reset_bad_source");
                    }

                    self.send_discontinuity(actions);

                    if let Some(ctx) = self.contexts.get_mut(&ctx_handle) {
                        ctx.coeff = 1.0;
                    }
                    AvgResetAndFill(&mut self.coeff_avg, 1.0);
                    let offset = self.compute_offset(ctx_handle, system_now, ts, rate);
                    if let Some(ctx) = self.contexts.get_mut(&ctx_handle) {
                        ctx.offset = offset;
                    }
                } else {
                    AvgUpdate(&mut self.coeff_avg, instant_coeff);
                    let coeff = AvgGet(&self.coeff_avg);
                    if let Some(ctx) = self.contexts.get_mut(&ctx_handle) {
                        ctx.coeff = coeff;
                    }
                }
            }
        } else {
            self.wait_sync_ref_priority = u32::MAX;
            if let Some(ctx) = self.contexts.get_mut(&ctx_handle) {
                ctx.wait_sync_ref = ClockPoint::invalid();
            }
            self.send_discontinuity(actions);
        }

        let offset = self.compute_offset(ctx_handle, system_now, ts, rate);
        let coeff = {
            let ctx = self.contexts.get_mut(&ctx_handle).expect("valid context");
            ctx.offset = offset;
            ctx.rate = rate;
            ctx.coeff
        };

        if self.tracer.is_some() {
            if let Some(track) = track_str_id {
                actions.push(DeferredAction::Trace(VlcClockTraceRecord {
                    ts: vlc_tick_now(),
                    trace_type: "RENDER".to_string(),
                    id: track,
                    mode: None,
                    event: None,
                    clock_id: None,
                    pts: None,
                    render_ts: None,
                    render_pts: None,
                    drift: None,
                    offset: Some(offset),
                    coeff: Some(coeff),
                }));
            }
        }

        inner.broadcast_cond();
    }

    fn master_update(
        &mut self,
        inner: &ClockMainInner,
        clock_handle: u64,
        ctx_handle: u64,
        system_now: VlcTick,
        mut ts: VlcTick,
        rate: f64,
        frame_rate: u32,
        frame_rate_base: u32,
        actions: &mut Vec<DeferredAction>,
    ) -> VlcTick {
        if ts == VLC_TICK_INVALID || system_now == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        if ctx_handle != self.main_context {
            return VLC_TICK_INVALID;
        }

        if system_now != VLC_TICK_MAX {
            self.master_update_coeff(inner, clock_handle, ctx_handle, system_now, ts, rate, actions);
            if let Some(ctx) = self.contexts.get_mut(&ctx_handle) {
                ctx.last = ClockPoint::new(system_now, ts);
            }
        }

        let clock_delay = self.clocks[&clock_handle].delay;
        if clock_delay > 0 && self.delay < 0 && ts > -self.delay {
            ts += self.delay;
        }

        let drift = 0;
        self.on_update(
            clock_handle,
            system_now,
            ts,
            drift,
            rate,
            frame_rate,
            frame_rate_base,
            actions,
        );
        drift
    }

    fn slave_update(
        &mut self,
        clock_handle: u64,
        ctx_handle: u64,
        system_now: VlcTick,
        ts: VlcTick,
        rate: f64,
        frame_rate: u32,
        frame_rate_base: u32,
        actions: &mut Vec<DeferredAction>,
    ) -> VlcTick {
        if system_now == VLC_TICK_MAX {
            self.on_update(
                clock_handle,
                VLC_TICK_MAX,
                ts,
                VLC_TICK_INVALID,
                rate,
                frame_rate,
                frame_rate_base,
                actions,
            );
            return VLC_TICK_MAX;
        }

        let wait_ref_stream = self.contexts[&ctx_handle].wait_sync_ref.stream;
        let (computed, drift) =
            if self.first_pcr.system != VLC_TICK_INVALID || wait_ref_stream != VLC_TICK_INVALID {
                let computed =
                    self.ops_to_system(clock_handle, ctx_handle, system_now, ts, rate, actions);
                let drift = computed - system_now;
                (computed, drift)
            } else {
                (system_now, 0)
            };

        self.on_update(
            clock_handle,
            computed,
            ts,
            drift,
            rate,
            frame_rate,
            frame_rate_base,
            actions,
        );
        drift
    }

    fn master_reset(&mut self, clock_handle: u64, actions: &mut Vec<DeferredAction>) {
        if let Some(track) = self.clocks[&clock_handle].track_str_id.clone() {
            self.trace_event(actions, "RENDER", &track, "reset_user");
        }

        let main_ctx = self.main_context;
        let clk_ctx = self.clocks[&clock_handle].context;
        if clk_ctx.is_some() && clk_ctx != Some(main_ctx) {
            self.switch_context(clock_handle, Some(main_ctx), actions);
        }

        assert!(self.delay <= 0);
        let clock_delay = self.clocks[&clock_handle].delay;
        assert!(clock_delay >= 0);

        if clock_delay != 0 && self.delay != 0 {
            let delta = clock_delay + self.delay;
            if delta > 0 {
                if let Some(clk) = self.clocks.get_mut(&clock_handle) {
                    clk.delay = delta;
                }
                self.delay = 0;
            } else {
                if let Some(clk) = self.clocks.get_mut(&clock_handle) {
                    clk.delay = 0;
                }
                self.delay = delta;
            }
        }

        self.on_update(
            clock_handle,
            VLC_TICK_INVALID,
            VLC_TICK_INVALID,
            VLC_TICK_INVALID,
            1.0,
            0,
            0,
            actions,
        );
    }

    fn slave_reset(&mut self, clock_handle: u64, actions: &mut Vec<DeferredAction>) {
        let main_ctx = self.main_context;
        let clk_ctx = self.clocks[&clock_handle].context;
        if clk_ctx.is_some() && clk_ctx != Some(main_ctx) {
            self.switch_context(clock_handle, Some(main_ctx), actions);
        }

        self.on_update(
            clock_handle,
            VLC_TICK_INVALID,
            VLC_TICK_INVALID,
            VLC_TICK_INVALID,
            1.0,
            0,
            0,
            actions,
        );
    }

    fn input_reset(&mut self, clock_handle: u64, actions: &mut Vec<DeferredAction>) {
        if let Some(track) = self.clocks[&clock_handle].track_str_id.clone() {
            self.trace_event(actions, "RENDER", &track, "reset_user");
        }

        if self.first_pcr.system != VLC_TICK_INVALID {
            if self.master == Some(clock_handle) {
                self.master_reset(clock_handle, actions);
            } else {
                self.slave_reset(clock_handle, actions);
            }
            return;
        }

        let Some(clk_ctx) = self.clocks[&clock_handle].context else {
            return;
        };
        if self.contexts[&clk_ctx].start_time.system == VLC_TICK_INVALID {
            return;
        }

        let main_ctx = self.main_context;
        let has_other_clock = self.contexts[&main_ctx]
            .using_clocks
            .iter()
            .any(|&h| h != clock_handle);

        let start_sys = self.contexts[&main_ctx].start_time.system;
        if !has_other_clock || start_sys == VLC_TICK_INVALID {
            if let Some(ctx) = self.contexts.get_mut(&main_ctx) {
                ctx.reset();
            }
            return;
        }

        self.prev_contexts.push(main_ctx);
        let new_ctx_handle = self.alloc_id();
        self.contexts.insert(new_ctx_handle, VlcClockContext::new());
        self.main_context = new_ctx_handle;
    }

    fn master_set_delay(
        &mut self,
        inner: &ClockMainInner,
        clock_handle: u64,
        delay: VlcTick,
    ) -> VlcTick {
        let old_delay = self.clocks[&clock_handle].delay;
        let delta = delay - old_delay;
        if delta > 0 {
            self.delay = 0;
            if let Some(clk) = self.clocks.get_mut(&clock_handle) {
                clk.delay = delay;
            }
        } else {
            self.delay = delta;
        }

        assert!(self.delay <= 0);
        assert!(self.clocks[&clock_handle].delay >= 0);

        inner.broadcast_cond();
        delta
    }

    fn slave_set_delay(
        &mut self,
        inner: &ClockMainInner,
        clock_handle: u64,
        delay: VlcTick,
    ) -> VlcTick {
        if let Some(clk) = self.clocks.get_mut(&clock_handle) {
            clk.delay = delay;
        }
        inner.broadcast_cond();
        0
    }

    fn input_start(
        &mut self,
        clock_handle: u64,
        start_date: VlcTick,
        first_ts: VlcTick,
        actions: &mut Vec<DeferredAction>,
    ) {
        if self.first_pcr.system != VLC_TICK_INVALID {
            return;
        }
        let main_ctx = self.main_context;
        let last_clock_id = self
            .prev_contexts
            .last()
            .and_then(|id| self.contexts.get(id))
            .map(|c| c.clock_id);

        if let Some(prev_id) = last_clock_id {
            if let Some(ctx) = self.contexts.get_mut(&main_ctx) {
                ctx.clock_id = prev_id + 1;
            }
        }

        if let Some(ctx) = self.contexts.get_mut(&main_ctx) {
            ctx.start_time = ClockPoint::new(start_date, first_ts);
        }
        let offset = self.compute_offset(main_ctx, start_date, first_ts, 1.0);
        if let Some(ctx) = self.contexts.get_mut(&main_ctx) {
            ctx.offset = offset;
        }
        self.wait_sync_ref_priority = u32::MAX;
        self.switch_context(clock_handle, Some(main_ctx), actions);
    }

    fn output_start(
        &mut self,
        clock_handle: u64,
        mut start_date: VlcTick,
        first_ts: VlcTick,
        actions: &mut Vec<DeferredAction>,
    ) {
        if self.paused && self.pause_date != VLC_TICK_INVALID {
            start_date = self.pause_date;
        }

        if self.clocks[&clock_handle].last_conversion == VLC_TICK_INVALID {
            if let Some(clk) = self.clocks.get_mut(&clock_handle) {
                clk.last_conversion = start_date;
            }
        }

        let context = self.get_context(clock_handle, start_date, first_ts, true, actions);
        let ctx_start = self.contexts[&context].start_time;
        let ctx_rate = self.contexts[&context].rate;
        if ctx_start.system == VLC_TICK_INVALID {
            return;
        }

        self.switch_context(clock_handle, Some(context), actions);

        let priority = self.clocks[&clock_handle].priority;
        if priority >= self.wait_sync_ref_priority {
            return;
        }

        let mut pcr_delay =
            (((first_ts - ctx_start.stream) as f64 / ctx_rate) as VlcTick) + ctx_start.system
                - start_date;

        if pcr_delay > MAX_PCR_DELAY {
            self.push_log(
                actions,
                VlcClockLogLevel::Error,
                "Invalid PCR delay ! Ignoring it...".to_string(),
            );
            pcr_delay = 0;
        }

        let input_delay = self.input_dejitter + pcr_delay;
        let delay = input_delay.max(self.output_dejitter);

        self.wait_sync_ref_priority = priority;
        if let Some(ctx) = self.contexts.get_mut(&context) {
            ctx.wait_sync_ref = ClockPoint::new(start_date + delay, first_ts);
        }
    }

    fn create_clock_entry(
        &mut self,
        track_str_id: Option<&str>,
        input: bool,
        priority: u32,
        ops: ClockOpsKind,
        cbs: Option<VlcClockCbs>,
    ) -> u64 {
        let handle = self.alloc_id();
        let entry = ClockEntry {
            handle,
            ops,
            delay: 0,
            priority,
            track_str_id: track_str_id.map(|s| s.to_string()),
            cbs,
            context: None,
            last_conversion: VLC_TICK_INVALID,
        };
        self.clocks.insert(handle, entry);

        let ctx_handle = if input {
            self.main_context
        } else {
            self.prev_contexts
                .first()
                .copied()
                .unwrap_or(self.main_context)
        };
        self.attach_context(handle, ctx_handle);
        handle
    }
}

impl VlcClockMain {
    /// Creates a new `VlcClockMain` (`vlc_clock_main_New`).
    pub fn new(
        logger: Option<Arc<dyn VlcClockLogger>>,
        tracer: Option<Arc<dyn VlcClockTracer>>,
    ) -> Self {
        let main_ctx_handle = 1u64;
        let ctx = VlcClockContext::new();
        let mut contexts = HashMap::new();
        let initial_coeff = ctx.coeff;
        contexts.insert(main_ctx_handle, ctx);

        let mut coeff_avg = Average::default();
        AvgInit(&mut coeff_avg, COEFF_AVG_RANGE);
        AvgResetAndFill(&mut coeff_avg, initial_coeff);

        let data = ClockMainData {
            logger,
            tracer,
            master: None,
            input_master: None,
            rc: 1,
            coeff_avg,
            delay: 0,
            main_context: main_ctx_handle,
            contexts,
            prev_contexts: Vec::new(),
            clocks: HashMap::new(),
            paused: false,
            pause_date: VLC_TICK_INVALID,
            wait_sync_ref_priority: u32::MAX,
            first_pcr: ClockPoint::invalid(),
            output_dejitter: AOUT_MAX_PTS_ADVANCE * 2,
            input_dejitter: DEFAULT_PTS_DELAY,
            listeners: Vec::new(),
            next_id: 1,
        };

        Self {
            inner: Arc::new(ClockMainInner {
                lock_state: Mutex::new(LogicalLockState { owner: None }),
                lock_cond: Condvar::new(),
                wait_epoch: Mutex::new(0),
                wait_cond: Condvar::new(),
                data: Mutex::new(data),
            }),
        }
    }

    pub fn lock(&self) -> VlcClockMainGuard<'_> {
        self.inner.lock_logical();
        VlcClockMainGuard { main: self }
    }

    pub fn lock_raw(&self) {
        self.inner.lock_logical();
    }

    pub fn unlock(&self) {
        self.inner.unlock_logical();
    }

    pub fn reset(&self) {
        self.inner.assert_locked();
        let (logger, tracer, actions) = {
            let mut data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
            let mut actions = Vec::new();
            data.main_reset(&self.inner, true, &mut actions);
            data.first_pcr = ClockPoint::invalid();
            (data.logger.clone(), data.tracer.clone(), actions)
        };
        flush_actions(&logger, &tracer, actions);
    }

    pub fn set_first_pcr(&self, system_now: VlcTick, ts: VlcTick) {
        self.inner.assert_locked();
        let (logger, tracer, actions) = {
            let mut data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
            let mut actions = Vec::new();
            let mut ctx_handle = data.main_context;
            let ctx_snapshot = data.contexts[&ctx_handle].clone();

            if data.first_pcr.system != VLC_TICK_INVALID
                && (ctx_snapshot.last.system != VLC_TICK_INVALID
                    || ctx_snapshot.wait_sync_ref.stream != VLC_TICK_INVALID)
                && !ctx_snapshot.using_clocks.is_empty()
            {
                let new_handle = data.alloc_id();
                let mut newctx = VlcClockContext::new();
                newctx.clock_id = ctx_snapshot.clock_id + 1;
                let new_clock_id = newctx.clock_id;
                data.prev_contexts.push(ctx_handle);
                data.contexts.insert(new_handle, newctx);
                data.main_context = new_handle;
                ctx_handle = new_handle;
                data.push_log(
                    &mut actions,
                    VlcClockLogLevel::Warning,
                    format!("new clock context({new_clock_id}) @{ts}"),
                );
            }

            data.main_reset(&self.inner, false, &mut actions);
            data.first_pcr = ClockPoint::new(system_now, ts);
            data.wait_sync_ref_priority = u32::MAX;
            if let Some(ctx) = data.contexts.get_mut(&ctx_handle) {
                ctx.wait_sync_ref = ClockPoint::invalid();
            }
            (data.logger.clone(), data.tracer.clone(), actions)
        };
        flush_actions(&logger, &tracer, actions);
    }

    pub fn set_input_dejitter(&self, delay: VlcTick) {
        self.inner.assert_locked();
        let mut data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
        data.input_dejitter = delay;
    }

    pub fn set_dejitter(&self, dejitter: VlcTick) {
        self.inner.assert_locked();
        let mut data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
        data.output_dejitter = dejitter;
    }

    pub fn change_pause(&self, now: VlcTick, paused: bool) {
        self.inner.assert_locked();
        let mut data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
        assert_ne!(paused, data.paused);
        data.paused = paused;

        if paused {
            data.pause_date = now;
            return;
        }

        assert_ne!(data.pause_date, VLC_TICK_INVALID);
        let delay = now - data.pause_date;

        let prev_ids = data.prev_contexts.clone();
        for ctx_id in prev_ids {
            data.context_resume(ctx_id, delay);
        }
        let main_ctx = data.main_context;
        data.context_resume(main_ctx, delay);

        if data.first_pcr.system != VLC_TICK_INVALID {
            data.first_pcr.system += delay;
        }
        data.pause_date = VLC_TICK_INVALID;
        self.inner.broadcast_cond();
    }

    pub fn delete(self) -> VlcResult<()> {
        let data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
        if data.rc != 1 {
            return Err(VlcError::InvalidArg(format!(
                "vlc_clock_main_Delete called with active refcount rc={}",
                data.rc
            )));
        }
        if !data.listeners.is_empty() {
            return Err(VlcError::InvalidArg(
                "vlc_clock_main_Delete called with active listeners".to_string(),
            ));
        }
        if !data.prev_contexts.is_empty() {
            return Err(VlcError::InvalidArg(
                "vlc_clock_main_Delete called with non-empty prev_contexts".to_string(),
            ));
        }
        if !data.contexts[&data.main_context].using_clocks.is_empty() {
            return Err(VlcError::InvalidArg(
                "vlc_clock_main_Delete called while main context still has clocks".to_string(),
            ));
        }
        Ok(())
    }

    pub fn create_master(
        &self,
        track_str_id: Option<&str>,
        cbs: Option<VlcClockCbs>,
    ) -> VlcClock {
        self.inner.assert_locked();
        let mut data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
        assert!(data.master.is_none());
        let ops = if data.input_master.is_none() {
            ClockOpsKind::Master
        } else {
            ClockOpsKind::Slave
        };
        let handle = data.create_clock_entry(track_str_id, false, 0, ops, cbs);
        data.master = Some(handle);
        data.rc += 1;
        VlcClock {
            inner: Arc::clone(&self.inner),
            handle,
            deleted: false,
        }
    }

    pub fn create_input_master(&self) -> VlcClock {
        self.inner.assert_locked();
        let mut data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
        assert!(data.input_master.is_none());
        assert_eq!(data.contexts[&data.main_context].offset, 0);

        if let Some(master_handle) = data.master {
            if let Some(master) = data.clocks.get_mut(&master_handle) {
                master.ops = ClockOpsKind::Slave;
            }
        }

        let handle =
            data.create_clock_entry(Some("input"), true, 0, ClockOpsKind::InputMaster, None);
        data.input_master = Some(handle);
        data.rc += 1;
        VlcClock {
            inner: Arc::clone(&self.inner),
            handle,
            deleted: false,
        }
    }

    pub fn create_input_slave(&self) -> VlcClock {
        self.inner.assert_locked();
        let mut data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
        let handle =
            data.create_clock_entry(Some("input"), true, 0, ClockOpsKind::InputSlave, None);
        data.rc += 1;
        VlcClock {
            inner: Arc::clone(&self.inner),
            handle,
            deleted: false,
        }
    }

    pub fn create_slave(
        &self,
        track_str_id: Option<&str>,
        cat: EsCategory,
        cbs: Option<VlcClockCbs>,
    ) -> VlcClock {
        self.inner.assert_locked();
        // SPU outputs should have lower priority than VIDEO/AUDIO outputs since
        // they depend on a VIDEO output.
        let priority = match cat {
            EsCategory::Video | EsCategory::Audio => 1,
            EsCategory::Spu | EsCategory::Unknown | EsCategory::Data => 2,
        };
        let mut data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
        let handle = data.create_clock_entry(track_str_id, false, priority, ClockOpsKind::Slave, cbs);
        data.rc += 1;
        VlcClock {
            inner: Arc::clone(&self.inner),
            handle,
            deleted: false,
        }
    }
}

impl VlcClock {
    pub fn lock(&self) -> VlcClockGuard<'_> {
        self.inner.lock_logical();
        VlcClockGuard { clock: self }
    }

    pub fn lock_raw(&self) {
        self.inner.lock_logical();
    }

    pub fn unlock(&self) {
        self.inner.unlock_logical();
    }

    pub fn owner(&self) -> VlcClockMain {
        VlcClockMain {
            inner: Arc::clone(&self.inner),
        }
    }

    pub fn is_paused(&self) -> bool {
        self.inner.assert_locked();
        let data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
        data.paused
    }

    pub fn wait(&self, deadline: VlcTick) -> VlcResult<()> {
        self.inner.wait_until(deadline)
    }

    pub fn wake(&self) {
        self.inner.assert_locked();
        self.inner.broadcast_cond();
    }

    pub fn add_listener(&self, cbs: VlcClockEventCbs) -> VlcResult<VlcClockListenerId> {
        self.inner.assert_locked();
        let mut data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
        let id = data.alloc_id();
        data.listeners.push(ListenerEntry {
            id,
            clock_handle: self.handle,
            cbs,
        });
        Ok(VlcClockListenerId {
            id,
            clock_handle: self.handle,
        })
    }

    pub fn remove_listener(&self, listener_id: VlcClockListenerId) -> VlcResult<()> {
        self.inner.assert_locked();
        let mut data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(pos) = data
            .listeners
            .iter()
            .position(|l| l.id == listener_id.id && l.clock_handle == listener_id.clock_handle)
        {
            data.listeners.remove(pos);
            Ok(())
        } else {
            Err(VlcError::NotFound("clock listener not found".to_string()))
        }
    }

    pub fn update(&self, system_now: VlcTick, ts: VlcTick, rate: f64) -> VlcTick {
        self.update_video(system_now, ts, rate, 0, 0)
    }

    pub fn update_video(
        &self,
        system_now: VlcTick,
        ts: VlcTick,
        rate: f64,
        frame_rate: u32,
        frame_rate_base: u32,
    ) -> VlcTick {
        self.inner.assert_locked();
        let (logger, tracer, actions, res) = {
            let mut data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
            let mut actions = Vec::new();
            let ctx_handle = if data.first_pcr.system != VLC_TICK_INVALID {
                data.get_context(self.handle, system_now, ts, true, &mut actions)
            } else {
                data.clocks[&self.handle]
                    .context
                    .unwrap_or(data.main_context)
            };
            let ops = data.clocks[&self.handle].ops;
            let res = match ops {
                ClockOpsKind::Master | ClockOpsKind::InputMaster => data.master_update(
                    &self.inner,
                    self.handle,
                    ctx_handle,
                    system_now,
                    ts,
                    rate,
                    frame_rate,
                    frame_rate_base,
                    &mut actions,
                ),
                ClockOpsKind::Slave | ClockOpsKind::InputSlave => data.slave_update(
                    self.handle,
                    ctx_handle,
                    system_now,
                    ts,
                    rate,
                    frame_rate,
                    frame_rate_base,
                    &mut actions,
                ),
            };
            (data.logger.clone(), data.tracer.clone(), actions, res)
        };
        flush_actions(&logger, &tracer, actions);
        res
    }

    pub fn reset(&self) {
        self.inner.assert_locked();
        let (logger, tracer, actions) = {
            let mut data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
            let mut actions = Vec::new();
            let ops = data.clocks[&self.handle].ops;
            match ops {
                ClockOpsKind::Master => data.master_reset(self.handle, &mut actions),
                ClockOpsKind::Slave => data.slave_reset(self.handle, &mut actions),
                ClockOpsKind::InputMaster | ClockOpsKind::InputSlave => {
                    data.input_reset(self.handle, &mut actions)
                }
            }
            (data.logger.clone(), data.tracer.clone(), actions)
        };
        flush_actions(&logger, &tracer, actions);
    }

    pub fn set_delay(&self, delay: VlcTick) -> VlcTick {
        self.inner.assert_locked();
        let mut data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
        let ops = data.clocks[&self.handle].ops;
        match ops {
            ClockOpsKind::Master | ClockOpsKind::InputMaster => {
                data.master_set_delay(&self.inner, self.handle, delay)
            }
            ClockOpsKind::Slave | ClockOpsKind::InputSlave => {
                data.slave_set_delay(&self.inner, self.handle, delay)
            }
        }
    }

    pub fn convert_to_system(
        &self,
        system_now: VlcTick,
        ts: VlcTick,
        rate: f64,
        clock_id: Option<&mut u32>,
    ) -> VlcTick {
        self.inner.assert_locked();
        let (logger, tracer, actions, res) = {
            let mut data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
            let mut actions = Vec::new();
            let ctx_handle = data.get_context(self.handle, system_now, ts, false, &mut actions);
            if let Some(out_id) = clock_id {
                *out_id = data.contexts[&ctx_handle].clock_id;
            }
            let converted =
                data.ops_to_system(self.handle, ctx_handle, system_now, ts, rate, &mut actions);
            if let Some(clk) = data.clocks.get_mut(&self.handle) {
                clk.last_conversion = converted;
            }
            (data.logger.clone(), data.tracer.clone(), actions, converted)
        };
        flush_actions(&logger, &tracer, actions);
        res
    }

    pub fn start(&self, start_date: VlcTick, first_ts: VlcTick) {
        let (logger, tracer, actions) = {
            let mut data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
            let mut actions = Vec::new();
            let ops = data.clocks[&self.handle].ops;
            match ops {
                ClockOpsKind::Master | ClockOpsKind::Slave => {
                    self.inner.assert_locked();
                    data.output_start(self.handle, start_date, first_ts, &mut actions);
                }
                ClockOpsKind::InputMaster | ClockOpsKind::InputSlave => {
                    self.inner.assert_locked();
                    data.input_start(self.handle, start_date, first_ts, &mut actions);
                }
            }
            (data.logger.clone(), data.tracer.clone(), actions)
        };
        flush_actions(&logger, &tracer, actions);
    }

    pub fn create_slave(&self, cat: EsCategory) -> VlcClock {
        self.inner.assert_locked();
        let track_str_id = {
            let data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
            data.clocks[&self.handle].track_str_id.clone()
        };
        self.owner()
            .create_slave(track_str_id.as_deref(), cat, None)
    }

    pub fn ops_kind(&self) -> ClockOpsKind {
        let data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
        data.clocks[&self.handle].ops
    }

    pub fn delay(&self) -> VlcTick {
        let data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
        data.clocks[&self.handle].delay
    }

    fn delete_locked_internal(&mut self) {
        let (logger, tracer, actions) = {
            let mut data = self.inner.data.lock().unwrap_or_else(|e| e.into_inner());
            let mut actions = Vec::new();
            data.switch_context(self.handle, None, &mut actions);

            if data.input_master == Some(self.handle) {
                // Input master must be the last clock to be deleted.
                assert_eq!(data.rc, 2);
                data.input_master = None;
            } else if data.master == Some(self.handle) {
                if data.input_master.is_some() {
                    data.main_reset(&self.inner, false, &mut actions);
                }
                data.master = None;
            }

            data.clocks.remove(&self.handle);
            data.rc -= 1;
            (data.logger.clone(), data.tracer.clone(), actions)
        };
        flush_actions(&logger, &tracer, actions);
        self.deleted = true;
    }

    pub fn delete(mut self) {
        self.inner.lock_logical();
        self.delete_locked_internal();
        self.inner.unlock_logical();
    }
}

// ============================================================================
// C-style public API wrappers matching `src/clock/clock.h` & `src/clock/clock.c`
// ============================================================================

pub fn vlc_clock_main_New(
    parent_logger: Option<Arc<dyn VlcClockLogger>>,
    parent_tracer: Option<Arc<dyn VlcClockTracer>>,
) -> VlcClockMain {
    VlcClockMain::new(parent_logger, parent_tracer)
}

pub fn vlc_clock_main_Delete(main_clock: VlcClockMain) -> VlcResult<()> {
    main_clock.delete()
}

pub fn vlc_clock_main_Lock(main_clock: &VlcClockMain) {
    main_clock.lock_raw();
}

pub fn vlc_clock_main_Unlock(main_clock: &VlcClockMain) {
    main_clock.unlock();
}

pub fn vlc_clock_main_Reset(main_clock: &VlcClockMain) {
    main_clock.reset();
}

pub fn vlc_clock_main_SetFirstPcr(
    main_clock: &VlcClockMain,
    system_now: VlcTick,
    ts: VlcTick,
) {
    main_clock.set_first_pcr(system_now, ts);
}

pub fn vlc_clock_main_SetInputDejitter(main_clock: &VlcClockMain, delay: VlcTick) {
    main_clock.set_input_dejitter(delay);
}

pub fn vlc_clock_main_SetDejitter(main_clock: &VlcClockMain, dejitter: VlcTick) {
    main_clock.set_dejitter(dejitter);
}

pub fn vlc_clock_main_ChangePause(
    main_clock: &VlcClockMain,
    system_now: VlcTick,
    paused: bool,
) {
    main_clock.change_pause(system_now, paused);
}

pub fn vlc_clock_main_CreateMaster(
    main_clock: &VlcClockMain,
    track_str_id: Option<&str>,
    cbs: Option<VlcClockCbs>,
) -> VlcClock {
    main_clock.create_master(track_str_id, cbs)
}

pub fn vlc_clock_main_CreateInputMaster(main_clock: &VlcClockMain) -> VlcClock {
    main_clock.create_input_master()
}

pub fn vlc_clock_main_CreateInputSlave(main_clock: &VlcClockMain) -> VlcClock {
    main_clock.create_input_slave()
}

pub fn vlc_clock_main_CreateSlave(
    main_clock: &VlcClockMain,
    track_str_id: Option<&str>,
    cat: EsCategory,
    cbs: Option<VlcClockCbs>,
) -> VlcClock {
    main_clock.create_slave(track_str_id, cat, cbs)
}

pub fn vlc_clock_CreateSlave(clock: &VlcClock, cat: EsCategory) -> VlcClock {
    clock.create_slave(cat)
}

pub fn vlc_clock_Delete(clock: VlcClock) {
    clock.delete();
}

pub fn vlc_clock_Lock(clock: &VlcClock) {
    clock.lock_raw();
}

pub fn vlc_clock_Unlock(clock: &VlcClock) {
    clock.unlock();
}

pub fn vlc_clock_IsPaused(clock: &VlcClock) -> bool {
    clock.is_paused()
}

pub fn vlc_clock_Wait(clock: &VlcClock, deadline: VlcTick) -> VlcResult<()> {
    clock.wait(deadline)
}

pub fn vlc_clock_Wake(clock: &VlcClock) {
    clock.wake();
}

pub fn vlc_clock_AddListener(
    clock: &VlcClock,
    cbs: VlcClockEventCbs,
) -> VlcResult<VlcClockListenerId> {
    clock.add_listener(cbs)
}

pub fn vlc_clock_RemoveListener(
    clock: &VlcClock,
    listener_id: VlcClockListenerId,
) -> VlcResult<()> {
    clock.remove_listener(listener_id)
}

pub fn vlc_clock_Update(
    clock: &VlcClock,
    system_now: VlcTick,
    ts: VlcTick,
    rate: f64,
) -> VlcTick {
    clock.update(system_now, ts, rate)
}

pub fn vlc_clock_UpdateVideo(
    clock: &VlcClock,
    system_now: VlcTick,
    ts: VlcTick,
    rate: f64,
    frame_rate: u32,
    frame_rate_base: u32,
) -> VlcTick {
    clock.update_video(system_now, ts, rate, frame_rate, frame_rate_base)
}

pub fn vlc_clock_Reset(clock: &VlcClock) {
    clock.reset();
}

pub fn vlc_clock_SetDelay(clock: &VlcClock, ts_delay: VlcTick) -> VlcTick {
    clock.set_delay(ts_delay)
}

pub fn vlc_clock_ConvertToSystem(
    clock: &VlcClock,
    system_now: VlcTick,
    ts: VlcTick,
    rate: f64,
    clock_id: Option<&mut u32>,
) -> VlcTick {
    clock.convert_to_system(system_now, ts, rate, clock_id)
}

pub fn vlc_clock_Start(clock: &VlcClock, start_date: VlcTick, first_ts: VlcTick) {
    clock.start(start_date, first_ts);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};

    #[test]
    fn master_slave_linear_sync_and_coeff_smoothing() {
        let main = vlc_clock_main_New(None, None);
        let discontinuities = Arc::new(AtomicUsize::new(0));
        let disc_clone = Arc::clone(&discontinuities);

        let (master, slave, listener) = {
            let _g = main.lock();
            vlc_clock_main_SetFirstPcr(&main, 1_000_000, VLC_TICK_0);
            let master = vlc_clock_main_CreateMaster(&main, Some("audio"), None);
            let slave = vlc_clock_main_CreateSlave(&main, Some("video"), EsCategory::Video, None);
            let listener = vlc_clock_AddListener(
                &master,
                VlcClockEventCbs::new(move || {
                    disc_clone.fetch_add(1, AtomicOrdering::SeqCst);
                }),
            )
            .unwrap();
            (master, slave, listener)
        };

        {
            let _g = master.lock();
            // First point triggers a discontinuity event and establishes offset.
            assert_eq!(vlc_clock_Update(&master, 1_000_000, VLC_TICK_0, 1.0), 0);
            assert_eq!(discontinuities.load(AtomicOrdering::SeqCst), 1);

            // Second point with slight 1% drift updates moving average coeff cleanly.
            assert_eq!(
                vlc_clock_Update(&master, 2_010_000, VLC_TICK_0 + 1_000_000, 1.0),
                0
            );
            assert_eq!(discontinuities.load(AtomicOrdering::SeqCst), 1);

            let mut cid = 99;
            let converted = vlc_clock_ConvertToSystem(
                &slave,
                2_010_000,
                VLC_TICK_0 + 1_000_000,
                1.0,
                Some(&mut cid),
            );
            assert_eq!(cid, 0);
            assert_eq!(converted, 2_010_000);

            // Decreasing ts triggers reset_bad_source discontinuity and resets coeff to 1.0.
            vlc_clock_Update(&master, 2_020_000, VLC_TICK_0 + 500_000, 1.0);
            assert_eq!(discontinuities.load(AtomicOrdering::SeqCst), 2);
            vlc_clock_RemoveListener(&master, listener).unwrap();
        }

        vlc_clock_Delete(slave);
        vlc_clock_Delete(master);
        vlc_clock_main_Delete(main).unwrap();
    }

    #[test]
    fn master_and_slave_delay_shifting() {
        let main = vlc_clock_main_New(None, None);
        let (master, slave) = {
            let _g = main.lock();
            vlc_clock_main_SetFirstPcr(&main, 1_000_000, VLC_TICK_0);
            let master = vlc_clock_main_CreateMaster(&main, Some("audio"), None);
            let slave = vlc_clock_main_CreateSlave(&main, Some("video"), EsCategory::Video, None);
            (master, slave)
        };

        {
            let _g = master.lock();
            vlc_clock_Update(&master, 1_000_000, VLC_TICK_0, 1.0);

            // Negative delay on master shifts all slaves negatively instead of advancing master.
            let delta = vlc_clock_SetDelay(&master, -50_000);
            assert_eq!(delta, -50_000);
            assert_eq!(master.delay(), 0);
            let sys = vlc_clock_ConvertToSystem(&slave, 1_000_000, VLC_TICK_0 + 500_000, 1.0, None);
            assert_eq!(sys, 1_550_000);

            // Positive delay on master delays the master clock directly and clears main delay.
            let delta2 = vlc_clock_SetDelay(&master, 30_000);
            assert_eq!(delta2, 30_000);
            assert_eq!(master.delay(), 30_000);
            let sys2 = vlc_clock_ConvertToSystem(&slave, 1_000_000, VLC_TICK_0 + 500_000, 1.0, None);
            assert_eq!(sys2, 1_500_000);
        }

        vlc_clock_Delete(slave);
        vlc_clock_Delete(master);
        vlc_clock_main_Delete(main).unwrap();
    }

    #[test]
    fn pause_and_resume_shifts_clock_timeline() {
        let main = vlc_clock_main_New(None, None);
        let (master, slave) = {
            let _g = main.lock();
            vlc_clock_main_SetFirstPcr(&main, 1_000_000, VLC_TICK_0);
            let master = vlc_clock_main_CreateMaster(&main, Some("audio"), None);
            let slave = vlc_clock_main_CreateSlave(&main, Some("spu"), EsCategory::Spu, None);
            (master, slave)
        };

        {
            let _g = main.lock();
            assert!(!vlc_clock_IsPaused(&master));
            vlc_clock_Update(&master, 1_000_000, VLC_TICK_0, 1.0);

            vlc_clock_main_ChangePause(&main, 1_200_000, true);
            assert!(vlc_clock_IsPaused(&master));

            // Resuming 500_000 us later shifts all reference points by +500_000.
            vlc_clock_main_ChangePause(&main, 1_700_000, false);
            assert!(!vlc_clock_IsPaused(&master));

            let sys = vlc_clock_ConvertToSystem(&slave, 1_700_000, VLC_TICK_0, 1.0, None);
            assert_eq!(sys, 1_500_000);
        }

        vlc_clock_Delete(slave);
        vlc_clock_Delete(master);
        vlc_clock_main_Delete(main).unwrap();
    }

    #[test]
    fn input_master_overrides_es_master_and_tracks_contexts() {
        let main = vlc_clock_main_New(None, None);
        let (es_master, input_master, slave) = {
            let _g = main.lock();
            let es_master = vlc_clock_main_CreateMaster(&main, Some("audio"), None);
            assert_eq!(es_master.ops_kind(), ClockOpsKind::Master);

            let input_master = vlc_clock_main_CreateInputMaster(&main);
            assert_eq!(input_master.ops_kind(), ClockOpsKind::InputMaster);
            assert_eq!(es_master.ops_kind(), ClockOpsKind::Slave);

            let slave = vlc_clock_main_CreateSlave(&main, Some("video"), EsCategory::Video, None);
            (es_master, input_master, slave)
        };

        {
            let _g = main.lock();
            vlc_clock_Start(&input_master, 1_000_000, VLC_TICK_0);
            vlc_clock_Update(&input_master, 1_000_000, VLC_TICK_0, 1.0);
            vlc_clock_Start(&slave, 1_050_000, VLC_TICK_0 + 50_000);

            let sys = vlc_clock_ConvertToSystem(&slave, 1_050_000, VLC_TICK_0 + 500_000, 1.0, None);
            assert_eq!(sys, 1_500_000);
        }

        vlc_clock_Delete(slave);
        vlc_clock_Delete(es_master);
        vlc_clock_Delete(input_master);
        vlc_clock_main_Delete(main).unwrap();
    }

    #[test]
    fn monotonic_fallback_and_dejitter_clamping() {
        let main = vlc_clock_main_New(None, None);
        let (video_slave, spu_slave) = {
            let _g = main.lock();
            vlc_clock_main_SetFirstPcr(&main, 1_000_000, VLC_TICK_0);
            vlc_clock_main_SetInputDejitter(&main, vlc_tick_from_ms(300));
            vlc_clock_main_SetDejitter(&main, vlc_tick_from_ms(80));
            let v = vlc_clock_main_CreateSlave(&main, Some("video"), EsCategory::Video, None);
            let s = vlc_clock_main_CreateSlave(&main, Some("spu"), EsCategory::Spu, None);
            (v, s)
        };

        {
            let _g = main.lock();
            // SPU (priority 2) sets wait_sync_ref first, then video (priority 1) overrides it.
            let spu_sys = vlc_clock_ConvertToSystem(&spu_slave, 1_000_000, VLC_TICK_0 + 10_000, 1.0, None);
            assert_eq!(spu_sys, 1_310_000);

            let vid_sys = vlc_clock_ConvertToSystem(&video_slave, 1_020_000, VLC_TICK_0 + 50_000, 1.0, None);
            assert_eq!(vid_sys, 1_350_000);
        }

        vlc_clock_Delete(spu_slave);
        vlc_clock_Delete(video_slave);
        vlc_clock_main_Delete(main).unwrap();
    }
}
