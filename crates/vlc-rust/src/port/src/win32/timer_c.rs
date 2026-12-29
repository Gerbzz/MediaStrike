//! Pure-Rust port of `videolan/vlc` `src/win32/timer.c` ("Win32 timers for LibVLC").
//!
//! Original C source provenance:
//! - File: `src/win32/timer.c` (~149 LOC)
//! - Copyright (C) 2009-2016 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! In upstream VLC, `src/win32/timer.c` backs `vlc_timer_t` with Windows Threadpool
//! Timers (`CreateThreadpoolTimer`, `SetThreadpoolTimer`,
//! `WaitForThreadpoolTimerCallbacks`, `CloseThreadpoolTimer`) and computes absolute
//! `FILETIME` deadlines (`GetSystemTimePreciseAsFileTime` / `GetSystemTimeAsFileTime`)
//! in 100-nanosecond `msftime_t` units so system sleep/hibernation time counts toward
//! timer expiration, while serializing interval callbacks.
//!
//! This safe pure-Rust port preserves all Win32 `FILETIME` / `msftime_t` time
//! arithmetic, `VlcTimer` lifecycle (`create`, `schedule`, `disarm`, `getoverrun`,
//! `destroy`), callback serialization, and synchronous disarm/destroy semantics using
//! `std::sync` and `std::thread`.

use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::{self, JoinHandle, ThreadId};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Disarms a timer when passed as `value` to [`vlc_timer_schedule`].
///
/// Mirrors `VLC_TIMER_DISARM` from `include/vlc_threads.h`.
pub const VLC_TIMER_DISARM: VlcTick = 0;

/// Configures a timer to fire only once when passed as `interval` to [`vlc_timer_schedule`].
///
/// Mirrors `VLC_TIMER_FIRE_ONCE` from `include/vlc_threads.h`.
pub const VLC_TIMER_FIRE_ONCE: VlcTick = 0;

/// Microsoft 100-nanosecond time unit (`msftime_t` from `include/vlc_tick.h`).
pub type MsfTime = i64;

/// Number of 100-nanosecond ticks per second (`MSFTIME_FROM_SEC(1)`).
pub const MSFTIME_PER_SEC: MsfTime = 10_000_000;

/// Number of 100-nanosecond ticks per millisecond (`MSFTIME_FROM_MS(1)`).
pub const MSFTIME_PER_MS: MsfTime = 10_000;

/// Offset in 100-nanosecond units between the Windows FILETIME epoch (1601-01-01)
/// and the Unix epoch (1970-01-01).
pub const WINDOWS_EPOCH_OFFSET_MSFTIME: u64 = 116_444_736_000_000_000;

/// Converts a [`VlcTick`] (microseconds when `CLOCK_FREQ == 1_000_000`) to
/// 100-nanosecond `msftime_t` units (`MSFTIME_FROM_VLC_TICK`).
#[inline]
pub const fn msftime_from_vlc_tick(tick: VlcTick) -> MsfTime {
    const FACTOR: i64 = MSFTIME_PER_SEC / CLOCK_FREQ;
    tick.saturating_mul(FACTOR)
}

/// Converts 100-nanosecond `msftime_t` units to [`VlcTick`] (`VLC_TICK_FROM_MSFTIME`).
#[inline]
pub const fn vlc_tick_from_msftime(msft: MsfTime) -> VlcTick {
    const FACTOR: i64 = MSFTIME_PER_SEC / CLOCK_FREQ;
    msft / FACTOR
}

/// Pure-Rust representation of Win32 `FILETIME` (64-bit count of 100-nanosecond
/// intervals since January 1, 1601 UTC, split into low/high `u32` parts).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct FileTime {
    pub dw_low_date_time: u32,
    pub dw_high_date_time: u32,
}

impl FileTime {
    /// Constructs a `FileTime` from a packed 64-bit `ULARGE_INTEGER` value.
    #[inline]
    pub const fn from_u64(quad_part: u64) -> Self {
        Self {
            dw_low_date_time: quad_part as u32,
            dw_high_date_time: (quad_part >> 32) as u32,
        }
    }

    /// Packs `dw_low_date_time` and `dw_high_date_time` into a 64-bit `u64`
    /// (matching `ULARGE_INTEGER.QuadPart` in `src/win32/timer.c`).
    #[inline]
    pub const fn to_u64(self) -> u64 {
        ((self.dw_high_date_time as u64) << 32) | (self.dw_low_date_time as u64)
    }

    /// Converts a `std::time::SystemTime` into a Windows `FileTime`.
    pub fn from_system_time(st: SystemTime) -> Self {
        match st.duration_since(UNIX_EPOCH) {
            Ok(d) => {
                let ticks_100ns = d
                    .as_secs()
                    .saturating_mul(MSFTIME_PER_SEC as u64)
                    .saturating_add((d.subsec_nanos() / 100) as u64);
                Self::from_u64(WINDOWS_EPOCH_OFFSET_MSFTIME.saturating_add(ticks_100ns))
            }
            Err(err) => {
                let d = err.duration();
                let ticks_100ns = d
                    .as_secs()
                    .saturating_mul(MSFTIME_PER_SEC as u64)
                    .saturating_add((d.subsec_nanos() / 100) as u64);
                Self::from_u64(WINDOWS_EPOCH_OFFSET_MSFTIME.saturating_sub(ticks_100ns))
            }
        }
    }

    /// Returns the current system time as a `FileTime`
    /// (matching `GetSystemTimePreciseAsFileTime`).
    pub fn now() -> Self {
        Self::from_system_time(SystemTime::now())
    }

    /// Adds a non-negative `VlcTick` offset to this `FileTime` using `u64`
    /// arithmetic, mirroring `time_ul.QuadPart += MSFTIME_FROM_VLC_TICK(value)`.
    #[inline]
    pub fn add_vlc_tick(self, value: VlcTick) -> Self {
        let clamped = if value < 0 { 0 } else { value };
        let delta = msftime_from_vlc_tick(clamped) as u64;
        Self::from_u64(self.to_u64().saturating_add(delta))
    }
}

/// Returns the monotonic process clock origin used by [`vlc_tick_now`].
fn monotonic_origin() -> Instant {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    *ORIGIN.get_or_init(Instant::now)
}

/// Returns a monotonic timestamp in microseconds (`vlc_tick_now`).
pub fn vlc_tick_now() -> VlcTick {
    let elapsed = monotonic_origin().elapsed();
    let micros = elapsed
        .as_secs()
        .saturating_mul(CLOCK_FREQ as u64)
        .saturating_add(elapsed.subsec_micros() as u64);
    VLC_TICK_0.saturating_add(micros.min(i64::MAX as u64 - VLC_TICK_0 as u64) as i64)
}

/// Computes the non-negative relative delay from `schedule` arguments,
/// matching lines 107-110 of `src/win32/timer.c`.
#[inline]
pub fn compute_relative_delay(absolute: bool, value: VlcTick, now: VlcTick) -> VlcTick {
    let mut rel = if absolute { value.saturating_sub(now) } else { value };
    if rel < 0 {
        rel = 0;
    }
    rel
}

/// Computes the Win32 `SetThreadpoolTimer` `msPeriod` (`DWORD`) argument from a
/// `VlcTick` interval, matching lines 133-140 of `src/win32/timer.c`.
#[inline]
pub fn compute_interval_ms(interval: VlcTick) -> u32 {
    if interval == VLC_TIMER_FIRE_ONCE {
        0
    } else {
        let interval_ms = ms_from_vlc_tick(interval) as u64;
        if interval_ms > u32::MAX as u64 {
            u32::MAX
        } else {
            interval_ms as u32
        }
    }
}

struct TimerState {
    next_fire: Option<Instant>,
    last_target_filetime: Option<FileTime>,
    interval_ms: u32,
    in_callback: bool,
    destroyed: bool,
    generation: u64,
    worker_id: Option<ThreadId>,
}

struct TimerShared {
    state: Mutex<TimerState>,
    cvar: Condvar,
    callback: Box<dyn Fn() + Send + Sync>,
}

/// Safe pure-Rust equivalent of `struct vlc_timer` (`vlc_timer_t`) from
/// `src/win32/timer.c`.
///
/// Executes the registered callback on a dedicated background threadpool-style
/// worker thread. Concurrent callback invocations for a single timer are
/// serialized, and disarming or dropping the timer waits for any in-flight
/// callback to complete (unless called from within the callback itself).
pub struct VlcTimer {
    shared: Arc<TimerShared>,
    worker: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for VlcTimer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (armed, interval_ms, target_ft) = match self.shared.state.lock() {
            Ok(guard) => (
                guard.next_fire.is_some(),
                guard.interval_ms,
                guard.last_target_filetime,
            ),
            Err(poisoned) => {
                let guard = poisoned.into_inner();
                (
                    guard.next_fire.is_some(),
                    guard.interval_ms,
                    guard.last_target_filetime,
                )
            }
        };
        f.debug_struct("VlcTimer")
            .field("armed", &armed)
            .field("interval_ms", &interval_ms)
            .field("last_target_filetime", &target_ft)
            .finish()
    }
}

impl VlcTimer {
    /// Creates and starts an asynchronous timer invoking `func`.
    ///
    /// Mirrors `vlc_timer_create` in `src/win32/timer.c`.
    pub fn create<F>(func: F) -> VlcResult<Self>
    where
        F: Fn() + Send + Sync + 'static,
    {
        let shared = Arc::new(TimerShared {
            state: Mutex::new(TimerState {
                next_fire: None,
                last_target_filetime: None,
                interval_ms: 0,
                in_callback: false,
                destroyed: false,
                generation: 0,
                worker_id: None,
            }),
            cvar: Condvar::new(),
            callback: Box::new(func),
        });

        let worker_shared = Arc::clone(&shared);
        let handle = thread::Builder::new()
            .name("vlc-win32-timer".to_string())
            .spawn(move || timer_worker_loop(worker_shared))
            .map_err(|_| VlcError::NoMem)?;

        if let Ok(mut guard) = shared.state.lock() {
            guard.worker_id = Some(handle.thread().id());
        }

        Ok(Self {
            shared,
            worker: Some(handle),
        })
    }

    /// Arms or disarms the timer.
    ///
    /// Mirrors `vlc_timer_schedule` in `src/win32/timer.c`:
    /// - If `value == VLC_TIMER_DISARM` (`0`), disarms the timer and waits for
    ///   any in-flight callback to finish (unless invoked from the callback
    ///   thread itself).
    /// - Otherwise, computes the non-negative relative delay (subtracting
    ///   [`vlc_tick_now`] when `absolute` is `true`), records the Win32
    ///   `FILETIME` expiration target, and arms single-shot or periodic firing.
    pub fn schedule(&self, absolute: bool, value: VlcTick, interval: VlcTick) {
        if value == VLC_TIMER_DISARM {
            self.disarm_internal();
            return;
        }

        let rel_ticks = compute_relative_delay(absolute, value, vlc_tick_now());
        let rel_duration = Duration::from_micros(rel_ticks as u64);
        let deadline = Instant::now() + rel_duration;
        let target_ft = FileTime::now().add_vlc_tick(rel_ticks);
        let interval_ms = compute_interval_ms(interval);

        let mut guard = match self.shared.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if guard.destroyed {
            return;
        }
        guard.next_fire = Some(deadline);
        guard.last_target_filetime = Some(target_ft);
        guard.interval_ms = interval_ms;
        guard.generation = guard.generation.wrapping_add(1);
        self.shared.cvar.notify_all();
    }

    /// Disarms the timer and cancels/waits for any pending callback execution.
    pub fn disarm(&self) {
        self.disarm_internal();
    }

    /// Schedules the timer to fire as soon as possible.
    ///
    /// Mirrors `vlc_timer_schedule_asap` from `include/vlc_threads.h`.
    pub fn schedule_asap(&self, interval: VlcTick) {
        self.schedule(false, 1, interval);
    }

    /// Fetches and resets the overrun counter for this timer.
    ///
    /// Mirrors `vlc_timer_getoverrun` in `src/win32/timer.c`, which always
    /// returns `0` on Win32.
    #[inline]
    pub fn getoverrun(&self) -> u32 {
        0
    }

    /// Returns the most recently computed `FileTime` target for diagnostics/tests.
    pub fn last_target_filetime(&self) -> Option<FileTime> {
        let guard = match self.shared.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.last_target_filetime
    }

    fn disarm_internal(&self) {
        let caller_id = thread::current().id();
        let mut guard = match self.shared.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.next_fire = None;
        guard.last_target_filetime = None;
        guard.interval_ms = 0;
        guard.generation = guard.generation.wrapping_add(1);
        self.shared.cvar.notify_all();

        // WaitForThreadpoolTimerCallbacks(..., TRUE) equivalent: wait until any
        // currently running callback finishes, guarding against self-disarm.
        while guard.in_callback && guard.worker_id != Some(caller_id) {
            guard = match self.shared.cvar.wait(guard) {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
        }
    }
}

impl Drop for VlcTimer {
    fn drop(&mut self) {
        let caller_id = thread::current().id();
        let should_join = {
            let mut guard = match self.shared.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard.destroyed = true;
            guard.next_fire = None;
            guard.interval_ms = 0;
            guard.generation = guard.generation.wrapping_add(1);
            self.shared.cvar.notify_all();
            guard.worker_id != Some(caller_id)
        };

        if let Some(handle) = self.worker.take() {
            if should_join {
                let _ = handle.join();
            }
        }
    }
}

fn timer_worker_loop(shared: Arc<TimerShared>) {
    let mut guard = match shared.state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    if guard.worker_id.is_none() {
        guard.worker_id = Some(thread::current().id());
    }

    loop {
        if guard.destroyed {
            break;
        }

        let Some(deadline) = guard.next_fire else {
            guard = match shared.cvar.wait(guard) {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            continue;
        };

        let now = Instant::now();
        if now < deadline {
            let wait_dur = deadline.saturating_duration_since(now);
            let (next_guard, _) = match shared.cvar.wait_timeout(guard, wait_dur) {
                Ok(res) => res,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard = next_guard;
            continue;
        }

        let interval_ms = guard.interval_ms;
        if interval_ms == 0 {
            guard.next_fire = None;
        } else {
            guard.next_fire = Some(now + Duration::from_millis(u64::from(interval_ms)));
        }
        guard.in_callback = true;
        drop(guard);

        (shared.callback)();

        guard = match shared.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.in_callback = false;
        shared.cvar.notify_all();
    }
}

/// Type alias matching upstream `vlc_timer_t`.
pub type VlcTimerHandle = VlcTimer;

/// Creates a Win32-semantics VLC timer (`vlc_timer_create`).
pub fn vlc_timer_create<F>(func: F) -> VlcResult<VlcTimer>
where
    F: Fn() + Send + Sync + 'static,
{
    VlcTimer::create(func)
}

/// Disarms, waits for active callbacks, and destroys the timer (`vlc_timer_destroy`).
pub fn vlc_timer_destroy(timer: VlcTimer) {
    drop(timer);
}

/// Arms or disarms the timer (`vlc_timer_schedule`).
pub fn vlc_timer_schedule(
    timer: &VlcTimer,
    absolute: bool,
    value: VlcTick,
    interval: VlcTick,
) {
    timer.schedule(absolute, value, interval);
}

/// Disarms the timer (`vlc_timer_disarm`).
pub fn vlc_timer_disarm(timer: &VlcTimer) {
    timer.disarm();
}

/// Schedules the timer to fire as soon as possible (`vlc_timer_schedule_asap`).
pub fn vlc_timer_schedule_asap(timer: &VlcTimer, interval: VlcTick) {
    timer.schedule_asap(interval);
}

/// Returns the timer overrun count (`vlc_timer_getoverrun`), always `0` on Win32.
pub fn vlc_timer_getoverrun(timer: &VlcTimer) -> u32 {
    timer.getoverrun()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn test_msftime_and_filetime_math() {
        assert_eq!(msftime_from_vlc_tick(0), 0);
        assert_eq!(msftime_from_vlc_tick(CLOCK_FREQ), MSFTIME_PER_SEC);
        assert_eq!(msftime_from_vlc_tick(vlc_tick_from_ms(1)), MSFTIME_PER_MS);
        assert_eq!(vlc_tick_from_msftime(MSFTIME_PER_SEC), CLOCK_FREQ);

        // Exercise 32-bit low->high carry across u32::MAX boundary.
        let base = FileTime::from_u64((1u64 << 32) - 5);
        assert_eq!(base.dw_high_date_time, 0);
        assert_eq!(base.dw_low_date_time, u32::MAX - 4);

        let advanced = base.add_vlc_tick(1); // +10 100ns ticks
        assert_eq!(advanced.to_u64(), (1u64 << 32) + 5);
        assert_eq!(advanced.dw_high_date_time, 1);
        assert_eq!(advanced.dw_low_date_time, 5);
    }

    #[test]
    fn test_schedule_delay_and_interval_clamping() {
        let now = 1_000_000;
        assert_eq!(compute_relative_delay(false, 250_000, now), 250_000);
        assert_eq!(compute_relative_delay(false, -50, now), 0);
        assert_eq!(compute_relative_delay(true, 1_500_000, now), 500_000);
        assert_eq!(compute_relative_delay(true, 900_000, now), 0);

        assert_eq!(compute_interval_ms(VLC_TIMER_FIRE_ONCE), 0);
        assert_eq!(compute_interval_ms(vlc_tick_from_ms(250)), 250);
        let huge_tick = vlc_tick_from_ms(i64::from(u32::MAX) + 5_000);
        assert_eq!(compute_interval_ms(huge_tick), u32::MAX);
    }

    #[test]
    fn test_one_shot_timer_fires_and_overrun_is_zero() {
        let fired = Arc::new((Mutex::new(false), Condvar::new()));
        let count = Arc::new(AtomicUsize::new(0));

        let fired_cb = Arc::clone(&fired);
        let count_cb = Arc::clone(&count);
        let timer = vlc_timer_create(move || {
            count_cb.fetch_add(1, Ordering::SeqCst);
            let (lock, cvar) = &*fired_cb;
            if let Ok(mut done) = lock.lock() {
                *done = true;
                cvar.notify_all();
            }
        })
        .expect("timer creation should succeed");

        assert_eq!(vlc_timer_getoverrun(&timer), 0);
        vlc_timer_schedule_asap(&timer, VLC_TIMER_FIRE_ONCE);

        let (lock, cvar) = &*fired;
        let guard = lock.lock().unwrap();
        let (guard, _) = cvar
            .wait_timeout_while(guard, Duration::from_millis(500), |done| !*done)
            .unwrap();
        assert!(*guard, "one-shot timer should have fired");
        drop(guard);

        assert_eq!(count.load(Ordering::SeqCst), 1);
        vlc_timer_disarm(&timer);
        vlc_timer_destroy(timer);
    }

    #[test]
    fn test_disarm_and_absolute_past_deadline() {
        let fired = Arc::new((Mutex::new(false), Condvar::new()));
        let count = Arc::new(AtomicUsize::new(0));

        let fired_cb = Arc::clone(&fired);
        let count_cb = Arc::clone(&count);
        let timer = vlc_timer_create(move || {
            count_cb.fetch_add(1, Ordering::SeqCst);
            let (lock, cvar) = &*fired_cb;
            if let Ok(mut done) = lock.lock() {
                *done = true;
                cvar.notify_all();
            }
        })
        .expect("timer creation should succeed");

        // Arm far in the future, then immediately disarm.
        vlc_timer_schedule(&timer, false, vlc_tick_from_sec(60), VLC_TIMER_FIRE_ONCE);
        assert!(timer.last_target_filetime().is_some());
        vlc_timer_disarm(&timer);
        assert!(timer.last_target_filetime().is_none());
        assert_eq!(count.load(Ordering::SeqCst), 0);

        // An absolute deadline in the past (non-zero) clamps delay to 0 and fires immediately.
        let past_deadline = vlc_tick_now().saturating_sub(vlc_tick_from_ms(10)).max(1);
        vlc_timer_schedule(&timer, true, past_deadline, VLC_TIMER_FIRE_ONCE);

        let (lock, cvar) = &*fired;
        let guard = lock.lock().unwrap();
        let (guard, _) = cvar
            .wait_timeout_while(guard, Duration::from_millis(500), |done| !*done)
            .unwrap();
        assert!(*guard, "past absolute deadline should clamp to 0 and fire");
        assert_eq!(count.load(Ordering::SeqCst), 1);

        vlc_timer_destroy(timer);
    }
}
