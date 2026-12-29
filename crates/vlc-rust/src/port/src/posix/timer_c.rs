//! Pure-Rust port of `videolan/vlc` `src/posix/timer.c` (and timer contracts
//! from `include/vlc_threads.h`).
//!
//! Simple threaded asynchronous timer: POSIX `timer_create` timers provide no
//! safe library-level way to guarantee no callback iteration is pending or
//! ongoing at destruction, and can spawn excessive threads. This module
//! implements a dedicated-thread timer with monotonic microsecond scheduling,
//! overrun accounting, and serialized callback execution.
//!
//! Upstream provenance: `videolan/vlc` `src/posix/timer.c`
//! Copyright (C) 2009-2012 Rémi Denis-Courmont
//! Licensed under LGPL-2.1-or-later (compatible with GPL-2.0-or-later).

use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Sentinel value passed to [`vlc_timer_schedule`] to disarm a timer
/// (`VLC_TIMER_DISARM`).
pub const VLC_TIMER_DISARM: VlcTick = 0;

/// Sentinel interval passed to [`vlc_timer_schedule`] to fire only once
/// (`VLC_TIMER_FIRE_ONCE`).
pub const VLC_TIMER_FIRE_ONCE: VlcTick = 0;

/// Process-wide monotonic clock epoch so [`vlc_tick_now`] always returns
/// strictly positive ticks (`>= VLC_TICK_0`) and never collides with
/// [`VLC_TIMER_DISARM`] (`0`).
static MONOTONIC_EPOCH: OnceLock<Instant> = OnceLock::new();

/// Returns the current monotonic timestamp in VLC microsecond ticks
/// (`vlc_tick_now()`), guaranteed `>= VLC_TICK_0`.
pub fn vlc_tick_now() -> VlcTick {
    let epoch = MONOTONIC_EPOCH.get_or_init(Instant::now);
    let elapsed_us = Instant::now().saturating_duration_since(*epoch).as_micros();
    let ticks = i64::try_from(elapsed_us).unwrap_or(i64::MAX - VLC_TICK_0);
    VLC_TICK_0.saturating_add(ticks)
}

#[derive(Debug)]
struct TimerState {
    value: VlcTick,
    interval: VlcTick,
    live: bool,
}

#[derive(Debug)]
struct TimerInner {
    reschedule: Condvar,
    state: Mutex<TimerState>,
    overruns: AtomicU32,
}

/// Asynchronous single-threaded timer (`struct vlc_timer` / `vlc_timer_t`).
///
/// Multiple firings of an interval timer are serialized on the timer's own
/// background thread (`"vlc-timer"`). Dropping or calling [`vlc_timer_destroy`]
/// disarms the timer, signals the worker thread to exit, and joins it so no
/// callback can run after destruction returns.
pub struct VlcTimer {
    inner: Arc<TimerInner>,
    thread: Option<JoinHandle<()>>,
}

impl fmt::Debug for VlcTimer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = f.debug_struct("VlcTimer");
        s.field("active_thread", &self.thread.is_some());
        s.field("overruns", &self.inner.overruns.load(Ordering::Relaxed));
        if let Ok(state) = self.inner.state.try_lock() {
            s.field("value", &state.value)
                .field("interval", &state.interval)
                .field("live", &state.live);
        }
        s.finish()
    }
}

/// Background worker loop mirroring `vlc_timer_thread`.
fn vlc_timer_thread(inner: Arc<TimerInner>, mut func: Box<dyn FnMut() + Send + 'static>) {
    let mut guard = inner.state.lock().unwrap_or_else(|e| e.into_inner());

    while guard.live {
        if guard.value == VLC_TIMER_DISARM {
            debug_assert_eq!(guard.interval, VLC_TIMER_FIRE_ONCE);
            guard = inner
                .reschedule
                .wait(guard)
                .unwrap_or_else(|e| e.into_inner());
            continue;
        }

        if guard.interval > 0 {
            let now = vlc_tick_now();
            if now > guard.value {
                let elapsed = now.saturating_sub(guard.value);
                let misses = elapsed / guard.interval;
                if misses > 0 {
                    guard.value = guard
                        .value
                        .saturating_add(misses.saturating_mul(guard.interval));
                    debug_assert!(guard.value <= now);
                    let misses_u32 = u32::try_from(misses).unwrap_or(u32::MAX);
                    inner.overruns.fetch_add(misses_u32, Ordering::Relaxed);
                }
            }
        }

        let value = guard.value;
        let now = vlc_tick_now();
        if now < value {
            let wait_us = value.saturating_sub(now).max(0) as u64;
            let (new_guard, wait_res) = inner
                .reschedule
                .wait_timeout(guard, Duration::from_micros(wait_us))
                .unwrap_or_else(|e| e.into_inner());
            guard = new_guard;
            if !wait_res.timed_out() || guard.value != value {
                continue;
            }
        }

        if !guard.live {
            break;
        }

        if guard.value <= value {
            guard.value = guard.value.saturating_add(guard.interval);
            if guard.interval == VLC_TIMER_FIRE_ONCE {
                guard.value = VLC_TIMER_DISARM;
            }
        }

        drop(guard);
        func();
        guard = inner.state.lock().unwrap_or_else(|e| e.into_inner());
    }
}

impl VlcTimer {
    /// Creates and starts an initially disarmed asynchronous timer
    /// (`vlc_timer_create`).
    pub fn create<F>(func: F) -> VlcResult<Self>
    where
        F: FnMut() + Send + 'static,
    {
        let inner = Arc::new(TimerInner {
            reschedule: Condvar::new(),
            state: Mutex::new(TimerState {
                value: VLC_TIMER_DISARM,
                interval: VLC_TIMER_FIRE_ONCE,
                live: true,
            }),
            overruns: AtomicU32::new(0),
        });

        let thread_inner = Arc::clone(&inner);
        let boxed_func: Box<dyn FnMut() + Send + 'static> = Box::new(func);

        let handle = thread::Builder::new()
            .name("vlc-timer".to_string())
            .spawn(move || vlc_timer_thread(thread_inner, boxed_func))
            .map_err(|_| VlcError::NoMem)?;

        Ok(Self {
            inner,
            thread: Some(handle),
        })
    }

    /// Arms, reschedules, or disarms the timer (`vlc_timer_schedule`).
    ///
    /// - If `value == VLC_TIMER_DISARM` (`0`), the timer is disarmed and
    ///   `interval` is forced to `0`.
    /// - Otherwise, when `absolute` is `false`, `value` is relative to
    ///   [`vlc_tick_now()`]; when `absolute` is `true`, `value` is an absolute
    ///   monotonic tick deadline.
    /// - `interval == VLC_TIMER_FIRE_ONCE` (`0`) fires once; `interval > 0`
    ///   repeats at that microsecond period.
    pub fn schedule(&self, absolute: bool, mut value: VlcTick, mut interval: VlcTick) {
        if value == VLC_TIMER_DISARM {
            interval = VLC_TIMER_FIRE_ONCE;
        } else {
            if interval < 0 {
                interval = VLC_TIMER_FIRE_ONCE;
            }
            if !absolute {
                value = vlc_tick_now().saturating_add(value);
                if value == VLC_TIMER_DISARM {
                    value = VLC_TICK_0;
                }
            }
        }

        let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        state.value = value;
        state.interval = interval;
        self.inner.reschedule.notify_one();
    }

    /// Disarms the timer (`vlc_timer_disarm`).
    pub fn disarm(&self) {
        self.schedule(false, VLC_TIMER_DISARM, VLC_TIMER_FIRE_ONCE);
    }

    /// Schedules the timer to fire as soon as possible (`vlc_timer_schedule_asap`).
    pub fn schedule_asap(&self, interval: VlcTick) {
        self.schedule(false, 1, interval);
    }

    /// Fetches and resets the accumulated overrun counter (`vlc_timer_getoverrun`).
    pub fn get_overrun(&self) -> u32 {
        self.inner.overruns.swap(0, Ordering::Relaxed)
    }

    /// Stops the timer thread and waits for any active callback to finish.
    fn shutdown(&mut self) {
        if let Some(handle) = self.thread.take() {
            {
                let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
                state.live = false;
                self.inner.reschedule.notify_one();
            }
            let _ = handle.join();
        }
    }

    /// Destroys the timer, waiting for any active callback iteration to finish
    /// (`vlc_timer_destroy`).
    pub fn destroy(mut self) {
        self.shutdown();
    }
}

impl Drop for VlcTimer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Initializes an asynchronous timer (`vlc_timer_create`).
pub fn vlc_timer_create<F>(func: F) -> VlcResult<VlcTimer>
where
    F: FnMut() + Send + 'static,
{
    VlcTimer::create(func)
}

/// Destroys an initialized timer (`vlc_timer_destroy`).
pub fn vlc_timer_destroy(timer: VlcTimer) {
    timer.destroy();
}

/// Arms or disarms an initialized timer (`vlc_timer_schedule`).
pub fn vlc_timer_schedule(timer: &VlcTimer, absolute: bool, value: VlcTick, interval: VlcTick) {
    timer.schedule(absolute, value, interval);
}

/// Disarms an initialized timer (`vlc_timer_disarm`).
pub fn vlc_timer_disarm(timer: &VlcTimer) {
    timer.disarm();
}

/// Schedules an initialized timer to fire as soon as possible
/// (`vlc_timer_schedule_asap`).
pub fn vlc_timer_schedule_asap(timer: &VlcTimer, interval: VlcTick) {
    timer.schedule_asap(interval);
}

/// Fetches and resets the overrun counter for a timer (`vlc_timer_getoverrun`).
pub fn vlc_timer_getoverrun(timer: &VlcTimer) -> u32 {
    timer.get_overrun()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn constants_and_monotonic_clock() {
        assert_eq!(VLC_TIMER_DISARM, 0);
        assert_eq!(VLC_TIMER_FIRE_ONCE, 0);
        let t1 = vlc_tick_now();
        let t2 = vlc_tick_now();
        assert!(t1 >= VLC_TICK_0);
        assert!(t2 >= t1);
    }

    #[test]
    fn create_disarm_and_destroy_without_firing() {
        let count = Arc::new(AtomicUsize::new(0));
        let count_cb = Arc::clone(&count);
        let timer = vlc_timer_create(move || {
            count_cb.fetch_add(1, Ordering::SeqCst);
        })
        .expect("timer creation should succeed");

        assert_eq!(vlc_timer_getoverrun(&timer), 0);
        vlc_timer_schedule(&timer, false, VLC_TIMER_DISARM, vlc_tick_from_ms(50));
        vlc_timer_disarm(&timer);
        vlc_timer_destroy(timer);

        assert_eq!(count.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn one_shot_asap_fires_once_and_disarms() {
        let signal = Arc::new((Mutex::new(0usize), Condvar::new()));
        let signal_cb = Arc::clone(&signal);
        let timer = vlc_timer_create(move || {
            let (lock, cv) = &*signal_cb;
            let mut n = lock.lock().unwrap();
            *n += 1;
            cv.notify_all();
        })
        .expect("timer creation should succeed");

        vlc_timer_schedule_asap(&timer, VLC_TIMER_FIRE_ONCE);

        let (lock, cv) = &*signal;
        let guard = lock.lock().unwrap();
        let (guard, wait_res) = cv
            .wait_timeout_while(guard, Duration::from_secs(2), |n| *n == 0)
            .unwrap();
        assert!(!wait_res.timed_out(), "one-shot timer did not fire in time");
        assert_eq!(*guard, 1);
        drop(guard);

        assert_eq!(vlc_timer_getoverrun(&timer), 0);
        vlc_timer_destroy(timer);
        assert_eq!(*signal.0.lock().unwrap(), 1);
    }

    #[test]
    fn interval_overrun_accounting_and_reset() {
        let signal = Arc::new((Mutex::new(0usize), Condvar::new()));
        let signal_cb = Arc::clone(&signal);
        let timer = vlc_timer_create(move || {
            let (lock, cv) = &*signal_cb;
            let mut n = lock.lock().unwrap();
            *n += 1;
            cv.notify_all();
        })
        .expect("timer creation should succeed");

        // Use a large interval (10 s) with a deadline 3 intervals + 500 us in the past:
        // triggers 3 missed-tick overruns immediately, fires once, and arms the next
        // tick ~10 s in the future so the test observes exact overrun counts cleanly.
        let interval = vlc_tick_from_sec(10);
        let past = vlc_tick_now() - (3 * interval + 500);
        vlc_timer_schedule(&timer, true, past, interval);

        let (lock, cv) = &*signal;
        let guard = lock.lock().unwrap();
        let (guard, wait_res) = cv
            .wait_timeout_while(guard, Duration::from_secs(2), |n| *n == 0)
            .unwrap();
        assert!(!wait_res.timed_out(), "interval timer did not fire in time");
        assert_eq!(*guard, 1);
        drop(guard);

        assert_eq!(vlc_timer_getoverrun(&timer), 3);
        assert_eq!(vlc_timer_getoverrun(&timer), 0);

        vlc_timer_disarm(&timer);
        vlc_timer_destroy(timer);
    }
}
