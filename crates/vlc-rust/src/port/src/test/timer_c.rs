//! Pure-Rust port of `videolan/vlc` `src/test/timer.c`.
//!
//! Upstream provenance:
//! - Original file: `src/test/timer.c` ("Test for timer API")
//! - Copyright (C) 2009 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides a safe, self-contained `VlcTimer` runtime abstraction (mirroring
//! `vlc_timer_create`, `vlc_timer_schedule`, `vlc_timer_disarm`,
//! `vlc_timer_getoverrun`, and `vlc_timer_destroy`) along with `TimerData`
//! synchronization and the test scenarios from `src/test/timer.c` for both
//! relative and absolute periodic timers.

use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Upstream `vlc_module_name` constant (`"test_timer"`).
pub const VLC_MODULE_NAME: &str = "test_timer";

/// Far-future relative interval tested before immediate destruction (`CLOCK_FREQ << 20`).
pub const FAR_FUTURE_TICKS: VlcTick = CLOCK_FREQ << 20;

/// Clock source used by [`VlcTimer`] for monotonic `VlcTick` measurements.
pub trait TimerClock: Send + Sync {
    /// Returns the current monotonic tick (`vlc_tick_now`).
    fn now(&self) -> VlcTick;
}

/// Wall-clock monotonic [`TimerClock`] backed by [`std::time::Instant`].
#[derive(Debug)]
pub struct SystemTimerClock {
    epoch: Instant,
}

impl SystemTimerClock {
    /// Creates a new monotonic system clock anchored at creation time.
    pub fn new() -> Self {
        Self {
            epoch: Instant::now(),
        }
    }
}

impl Default for SystemTimerClock {
    fn default() -> Self {
        Self::new()
    }
}

impl TimerClock for SystemTimerClock {
    fn now(&self) -> VlcTick {
        let elapsed_us = self.epoch.elapsed().as_micros();
        let ticks = i64::try_from(elapsed_us).unwrap_or(i64::MAX - VLC_TICK_0);
        VLC_TICK_0.saturating_add(ticks)
    }
}

/// Deterministic virtual [`TimerClock`] for fast, reproducible timer verification.
#[derive(Debug)]
pub struct VirtualTimerClock {
    now_ticks: AtomicI64,
}

impl VirtualTimerClock {
    /// Creates a virtual clock initialized to [`VLC_TICK_0`].
    pub fn new() -> Self {
        Self {
            now_ticks: AtomicI64::new(VLC_TICK_0),
        }
    }

    /// Advances the virtual clock forward by `delta` ticks (clamped to `>= 0`).
    pub fn advance(&self, delta: VlcTick) -> VlcTick {
        let step = delta.max(0);
        self.now_ticks.fetch_add(step, Ordering::SeqCst).saturating_add(step)
    }

    /// Sets the virtual clock to an explicit tick timestamp.
    pub fn set(&self, tick: VlcTick) {
        self.now_ticks.store(tick, Ordering::SeqCst);
    }
}

impl Default for VirtualTimerClock {
    fn default() -> Self {
        Self::new()
    }
}

impl TimerClock for VirtualTimerClock {
    fn now(&self) -> VlcTick {
        self.now_ticks.load(Ordering::SeqCst)
    }
}

#[derive(Debug, Clone, Copy)]
struct TimerScheduleState {
    armed: bool,
    deadline: VlcTick,
    interval: VlcTick,
    generation: u64,
    destroyed: bool,
}

impl Default for TimerScheduleState {
    fn default() -> Self {
        Self {
            armed: false,
            deadline: VLC_TICK_INVALID,
            interval: 0,
            generation: 0,
            destroyed: false,
        }
    }
}

type TimerCallback = dyn Fn(&VlcTimerHandle) + Send + Sync;

struct TimerShared {
    state: Mutex<TimerScheduleState>,
    wake: Condvar,
    overrun: AtomicU32,
    clock: Arc<dyn TimerClock>,
    callback: Arc<TimerCallback>,
}

/// Lightweight handle passed into timer callbacks to query overrun counts
/// (`vlc_timer_getoverrun`) without re-entering the schedule lock.
#[derive(Clone)]
pub struct VlcTimerHandle {
    shared: Arc<TimerShared>,
}

impl VlcTimerHandle {
    /// Returns the number of missed timer overruns from the most recent firing
    /// (`vlc_timer_getoverrun`).
    pub fn getoverrun(&self) -> u32 {
        self.shared.overrun.load(Ordering::Acquire)
    }

    /// Disarms the timer (`vlc_timer_disarm`).
    pub fn disarm(&self) {
        schedule_shared(&self.shared, false, VLC_TICK_INVALID, 0);
    }

    /// Reschedules the timer (`vlc_timer_schedule`).
    pub fn schedule(&self, absolute: bool, value: VlcTick, interval: VlcTick) {
        schedule_shared(&self.shared, absolute, value, interval);
    }
}

/// Safe pure-Rust equivalent of VLC's `vlc_timer_t`.
pub struct VlcTimer {
    shared: Arc<TimerShared>,
    worker: Option<JoinHandle<()>>,
}

impl VlcTimer {
    /// Creates a real-time threaded timer (`vlc_timer_create`).
    pub fn create<F>(callback: F) -> VlcResult<Self>
    where
        F: Fn(&VlcTimerHandle) + Send + Sync + 'static,
    {
        Self::create_with_clock(Arc::new(SystemTimerClock::new()), true, callback)
    }

    /// Creates a timer using a custom [`TimerClock`] and optional background worker thread.
    ///
    /// When `threaded` is `false`, expirations are driven explicitly via [`Self::poll`],
    /// enabling deterministic sub-millisecond testing with [`VirtualTimerClock`].
    pub fn create_with_clock<F>(
        clock: Arc<dyn TimerClock>,
        threaded: bool,
        callback: F,
    ) -> VlcResult<Self>
    where
        F: Fn(&VlcTimerHandle) + Send + Sync + 'static,
    {
        let shared = Arc::new(TimerShared {
            state: Mutex::new(TimerScheduleState::default()),
            wake: Condvar::new(),
            overrun: AtomicU32::new(0),
            clock,
            callback: Arc::new(callback),
        });

        let worker = if threaded {
            let worker_shared = Arc::clone(&shared);
            let handle = thread::Builder::new()
                .name("vlc-timer".to_string())
                .spawn(move || timer_worker_loop(&worker_shared))
                .map_err(|err| VlcError::Io(format!("failed to spawn timer thread: {err}")))?;
            Some(handle)
        } else {
            None
        };

        Ok(Self { shared, worker })
    }

    /// Returns a cloneable [`VlcTimerHandle`] for overrun queries and rescheduling.
    pub fn handle(&self) -> VlcTimerHandle {
        VlcTimerHandle {
            shared: Arc::clone(&self.shared),
        }
    }

    /// Arms or disarms the timer (`vlc_timer_schedule`).
    ///
    /// Passing `value == VLC_TICK_INVALID` (`0`) disarms the timer, matching VLC semantics.
    pub fn schedule(&self, absolute: bool, value: VlcTick, interval: VlcTick) {
        schedule_shared(&self.shared, absolute, value, interval);
    }

    /// Disarms the timer (`vlc_timer_disarm`).
    pub fn disarm(&self) {
        self.schedule(false, VLC_TICK_INVALID, 0);
    }

    /// Returns the overrun count for the latest firing (`vlc_timer_getoverrun`).
    pub fn getoverrun(&self) -> u32 {
        self.shared.overrun.load(Ordering::Acquire)
    }

    /// Returns whether the timer is currently armed.
    pub fn is_armed(&self) -> bool {
        let guard = match self.shared.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.armed
    }

    /// Checks the timer clock once and fires the callback if due.
    ///
    /// Returns `true` if the callback fired.
    pub fn poll(&self) -> bool {
        try_fire_once(&self.shared)
    }

    /// Disarms, stops the worker thread (if any), and destroys the timer (`vlc_timer_destroy`).
    pub fn destroy(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        {
            let mut guard = match self.shared.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard.armed = false;
            guard.destroyed = true;
            guard.generation = guard.generation.wrapping_add(1);
            self.shared.wake.notify_all();
        }

        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for VlcTimer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn schedule_shared(shared: &Arc<TimerShared>, absolute: bool, value: VlcTick, interval: VlcTick) {
    let deadline = if value == VLC_TICK_INVALID {
        VLC_TICK_INVALID
    } else if absolute {
        value
    } else {
        shared.clock.now().saturating_add(value)
    };

    let mut guard = match shared.state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };

    if guard.destroyed {
        return;
    }

    if value == VLC_TICK_INVALID {
        guard.armed = false;
        guard.deadline = VLC_TICK_INVALID;
        guard.interval = 0;
        shared.overrun.store(0, Ordering::Release);
    } else {
        guard.armed = true;
        guard.deadline = deadline;
        guard.interval = interval.max(0);
        shared.overrun.store(0, Ordering::Release);
    }
    guard.generation = guard.generation.wrapping_add(1);
    shared.wake.notify_all();
}

fn try_fire_once(shared: &Arc<TimerShared>) -> bool {
    let now = shared.clock.now();
    let overrun_count = {
        let mut guard = match shared.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };

        if guard.destroyed || !guard.armed || now < guard.deadline {
            return false;
        }

        let late = now.saturating_sub(guard.deadline);
        let overrun = if guard.interval > 0 {
            let missed = late / guard.interval;
            guard.deadline = guard
                .deadline
                .saturating_add(missed.saturating_add(1).saturating_mul(guard.interval));
            u32::try_from(missed).unwrap_or(u32::MAX)
        } else {
            guard.armed = false;
            guard.deadline = VLC_TICK_INVALID;
            0
        };

        shared.overrun.store(overrun, Ordering::Release);
        overrun
    };

    let _ = overrun_count;
    let handle = VlcTimerHandle {
        shared: Arc::clone(shared),
    };
    (shared.callback)(&handle);
    true
}

fn timer_worker_loop(shared: &Arc<TimerShared>) {
    let mut guard = match shared.state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };

    loop {
        if guard.destroyed {
            break;
        }

        if !guard.armed {
            let (next_guard, _) = match shared.wake.wait_timeout(guard, Duration::from_millis(50)) {
                Ok(res) => res,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard = next_guard;
            continue;
        }

        let now = shared.clock.now();
        if now < guard.deadline {
            let remaining_us = u64::try_from(guard.deadline.saturating_sub(now)).unwrap_or(u64::MAX);
            let wait_dur = Duration::from_micros(remaining_us).min(Duration::from_millis(50));
            let (next_guard, _) = match shared.wake.wait_timeout(guard, wait_dur) {
                Ok(res) => res,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard = next_guard;
            continue;
        }

        drop(guard);
        let _ = try_fire_once(shared);
        guard = match shared.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
    }
}

/// Shared timer counter state mirroring `struct timer_data` in `src/test/timer.c`.
pub struct TimerData {
    lock: Mutex<u32>,
    wait: Condvar,
}

impl TimerData {
    /// Initializes `timer_data` with `count = 0`.
    pub fn new() -> Self {
        Self {
            lock: Mutex::new(0),
            wait: Condvar::new(),
        }
    }

    /// Reads the current fire count safely.
    pub fn count(&self) -> u32 {
        match self.lock.lock() {
            Ok(g) => *g,
            Err(poisoned) => *poisoned.into_inner(),
        }
    }

    /// Resets `count` to zero.
    pub fn reset(&self) {
        let mut guard = match self.lock.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        *guard = 0;
    }

    /// Callback mirroring `callback(void *ptr)` in `src/test/timer.c`:
    /// locks `lock`, increments `count` by `1 + vlc_timer_getoverrun(timer)`,
    /// signals `wait`, and unlocks.
    pub fn on_timer(&self, timer: &VlcTimerHandle) {
        let mut guard = match self.lock.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        *guard = guard.saturating_add(1).saturating_add(timer.getoverrun());
        self.wait.notify_one();
    }

    /// Waits with a bounded timeout until `count > target` or returns `Err(VlcError::Timeout)`.
    pub fn wait_until_count_gt(&self, target: u32, timeout: Duration) -> VlcResult<u32> {
        let deadline = Instant::now() + timeout;
        let mut guard = match self.lock.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };

        while *guard <= target {
            let now = Instant::now();
            if now >= deadline {
                return Err(VlcError::Timeout);
            }
            let (next_guard, _) = match self.wait.wait_timeout(guard, deadline - now) {
                Ok(res) => res,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard = next_guard;
        }

        Ok(*guard)
    }
}

impl Default for TimerData {
    fn default() -> Self {
        Self::new()
    }
}

/// Executes the full `src/test/timer.c` verification sequence deterministically
/// against a [`VirtualTimerClock`].
///
/// Mirrors every phase of upstream `main()`:
/// 1. Create and immediately destroy (`count == 0`).
/// 2. Create, schedule `CLOCK_FREQ << 20` with `CLOCK_FREQ` interval, destroy (`count == 0`).
/// 3. Relative timer (`delay = 1`, `interval = 10ms`) until `count > 10` (`elapsed >= 100ms`), then disarm.
/// 4. Absolute timer (`deadline = ts + 100ms`, `interval = 10ms`) until `count > 10` (`elapsed >= 200ms`), then destroy.
pub fn run_timer_test_sequence() -> VlcResult<(u32, VlcTick, u32, VlcTick)> {
    let clock = Arc::new(VirtualTimerClock::new());
    let data = Arc::new(TimerData::new());

    // Phase 1: create and destroy immediately.
    {
        let data_cb = Arc::clone(&data);
        let timer = VlcTimer::create_with_clock(Arc::clone(&clock) as Arc<dyn TimerClock>, false, move |h| {
            data_cb.on_timer(h);
        })?;
        timer.destroy();
        if data.count() != 0 {
            return Err(VlcError::Generic("phase 1 count != 0".to_string()));
        }
    }

    // Phase 2: schedule far future and destroy before firing.
    {
        let data_cb = Arc::clone(&data);
        let timer = VlcTimer::create_with_clock(Arc::clone(&clock) as Arc<dyn TimerClock>, false, move |h| {
            data_cb.on_timer(h);
        })?;
        timer.schedule(false, FAR_FUTURE_TICKS, CLOCK_FREQ);
        let _ = timer.poll();
        timer.destroy();
        if data.count() != 0 {
            return Err(VlcError::Generic("phase 2 count != 0".to_string()));
        }
    }

    // Phase 3 & 4: relative and absolute periodic timers.
    let data_cb = Arc::clone(&data);
    let timer = VlcTimer::create_with_clock(Arc::clone(&clock) as Arc<dyn TimerClock>, false, move |h| {
        data_cb.on_timer(h);
    })?;

    // Relative timer: schedule(false, 1, VLC_TICK_FROM_MS(10))
    let rel_start = clock.now();
    timer.schedule(false, 1, vlc_tick_from_ms(10));
    clock.advance(1);
    let _ = timer.poll();
    while data.count() <= 10 {
        clock.advance(vlc_tick_from_ms(10));
        let _ = timer.poll();
    }
    let rel_elapsed = clock.now() - rel_start;
    let rel_count = data.count();
    if rel_elapsed < vlc_tick_from_ms(100) {
        return Err(VlcError::Generic("relative timer elapsed < 100ms".to_string()));
    }
    data.reset();
    timer.disarm();

    // Absolute timer: schedule(true, ts + VLC_TICK_FROM_MS(100), VLC_TICK_FROM_MS(10))
    let abs_start = clock.now();
    timer.schedule(true, abs_start + vlc_tick_from_ms(100), vlc_tick_from_ms(10));
    clock.advance(vlc_tick_from_ms(100));
    let _ = timer.poll();
    while data.count() <= 10 {
        clock.advance(vlc_tick_from_ms(10));
        let _ = timer.poll();
    }
    let abs_elapsed = clock.now() - abs_start;
    let abs_count = data.count();
    if abs_elapsed < vlc_tick_from_ms(200) {
        return Err(VlcError::Generic("absolute timer elapsed < 200ms".to_string()));
    }

    timer.destroy();
    Ok((rel_count, rel_elapsed, abs_count, abs_elapsed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_module_constants_and_tick_conversions() {
        assert_eq!(VLC_MODULE_NAME, "test_timer");
        assert_eq!(FAR_FUTURE_TICKS, 1_000_000 << 20);
        assert_eq!(vlc_tick_from_ms(10), 10_000);
        assert_eq!(vlc_tick_from_ms(100), 100_000);
        assert_eq!(vlc_tick_from_ms(200), 200_000);
    }

    #[test]
    fn test_upstream_timer_test_sequence_relative_and_absolute() {
        let (rel_count, rel_elapsed, abs_count, abs_elapsed) =
            run_timer_test_sequence().expect("timer sequence should pass");
        assert_eq!(rel_count, 11);
        assert!(rel_elapsed >= vlc_tick_from_ms(100));
        assert_eq!(abs_count, 11);
        assert!(abs_elapsed >= vlc_tick_from_ms(200));
    }

    #[test]
    fn test_overrun_accounting_and_disarm() {
        let clock = Arc::new(VirtualTimerClock::new());
        let data = Arc::new(TimerData::new());
        let data_cb = Arc::clone(&data);

        let timer = VlcTimer::create_with_clock(Arc::clone(&clock) as Arc<dyn TimerClock>, false, move |h| {
            data_cb.on_timer(h);
        })
        .expect("create timer");

        let interval = vlc_tick_from_ms(10);
        timer.schedule(false, interval, interval);
        assert!(timer.is_armed());

        // Jump 35ms ahead (deadline was +10ms -> 25ms late -> 2 overruns + 1 initial = 3).
        clock.advance(vlc_tick_from_ms(35));
        assert!(timer.poll());
        assert_eq!(timer.getoverrun(), 2);
        assert_eq!(data.count(), 3);

        // Disarming prevents further firings even when clock advances.
        timer.disarm();
        assert!(!timer.is_armed());
        clock.advance(vlc_tick_from_ms(50));
        assert!(!timer.poll());
        assert_eq!(data.count(), 3);

        timer.destroy();
    }

    #[test]
    fn test_threaded_timer_create_far_future_and_destroy() {
        let data = Arc::new(TimerData::new());
        let data_cb = Arc::clone(&data);

        let timer = VlcTimer::create(move |h| data_cb.on_timer(h)).expect("create threaded timer");
        timer.schedule(false, FAR_FUTURE_TICKS, CLOCK_FREQ);
        assert!(timer.is_armed());
        timer.destroy();

        assert_eq!(data.count(), 0);
        assert_eq!(
            data.wait_until_count_gt(0, Duration::from_millis(1)),
            Err(VlcError::Timeout)
        );
    }
}
