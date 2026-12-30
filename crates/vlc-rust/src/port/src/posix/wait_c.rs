//! Pure-Rust port of `videolan/vlc` `src/posix/wait.c` (pthread back-end for `vlc_atomic_wait`).
//!
//! Upstream provenance:
//! - Original file: `src/posix/wait.c`
//! - Copyright (C) 2019-2020 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements a fixed-size hash table of 32 mutex/condvar wait buckets for
//! address-keyed atomic wait/notify operations (`vlc_atomic_wait`,
//! `vlc_atomic_timedwait`, `vlc_atomic_notify_one`, `vlc_atomic_notify_all`),
//! along with tick-to-timespec conversion and clock adjustment helpers.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Number of hash buckets in the global atomic wait table (`wait_buckets[32]`).
pub const WAIT_BUCKET_COUNT: usize = 32;

const NANOS_PER_SEC: i64 = 1_000_000_000;
const NANOS_PER_TICK: i64 = NANOS_PER_SEC / CLOCK_FREQ;

static MONOTONIC_EPOCH: OnceLock<Instant> = OnceLock::new();
static WAIT_BUCKETS: WaitTable = WaitTable::new();

/// POSIX clock identifier modeled from `wait.c` (`CLOCK_REALTIME` / `CLOCK_MONOTONIC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ClockId {
    Realtime,
    Monotonic,
}

/// Pure-Rust representation of `struct timespec` (`tv_sec`, `tv_nsec`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcTimespec {
    pub tv_sec: i64,
    pub tv_nsec: i64,
}

/// Converts a `VlcTick` (microseconds at `CLOCK_FREQ`) into a normalized `VlcTimespec`.
pub const fn vlc_tick_to_timespec(tick: VlcTick) -> VlcTimespec {
    let tv_sec = tick.div_euclid(CLOCK_FREQ);
    let tv_nsec = tick.rem_euclid(CLOCK_FREQ) * NANOS_PER_TICK;
    VlcTimespec { tv_sec, tv_nsec }
}

/// Adjusts `ts` from `source_clock` into `target_clock` using the delta between
/// simultaneous readings `now_from` (on `source_clock`) and `now_to` (on `target_clock`),
/// mirroring `vlc_timespec_adjust` in `src/posix/wait.c`.
pub const fn vlc_timespec_adjust(
    target_clock: ClockId,
    source_clock: ClockId,
    ts: &mut VlcTimespec,
    now_from: VlcTimespec,
    now_to: VlcTimespec,
) {
    if matches!(
        (target_clock, source_clock),
        (ClockId::Realtime, ClockId::Realtime) | (ClockId::Monotonic, ClockId::Monotonic)
    ) {
        return;
    }

    let sec_delta = (ts.tv_sec as i128) - (now_from.tv_sec as i128) + (now_to.tv_sec as i128);
    let nsec_delta = (ts.tv_nsec as i128) - (now_from.tv_nsec as i128) + (now_to.tv_nsec as i128);
    let ns_per_sec = NANOS_PER_SEC as i128;
    let total_ns = sec_delta * ns_per_sec + nsec_delta;

    ts.tv_sec = total_ns.div_euclid(ns_per_sec) as i64;
    ts.tv_nsec = total_ns.rem_euclid(ns_per_sec) as i64;
}

/// Returns the current monotonic `VlcTick` anchored at a process-wide epoch.
pub fn vlc_tick_now() -> VlcTick {
    let epoch = MONOTONIC_EPOCH.get_or_init(Instant::now);
    let elapsed = epoch.elapsed();
    let ticks = (elapsed.as_secs() as i64)
        .saturating_mul(CLOCK_FREQ)
        .saturating_add((elapsed.subsec_nanos() as i64) / NANOS_PER_TICK);
    VLC_TICK_0.saturating_add(ticks)
}

struct WaitBucketState {
    waiters: u32,
    generation: u64,
}

/// Single hash bucket containing a waiter-count mutex and condition variable (`struct wait_bucket`).
pub struct WaitBucket {
    lock: Mutex<WaitBucketState>,
    wait: Condvar,
}

impl Default for WaitBucket {
    fn default() -> Self {
        Self::new()
    }
}

impl WaitBucket {
    /// Creates an initialized empty wait bucket (`WAIT_BUCKET_INIT`).
    pub const fn new() -> Self {
        Self {
            lock: Mutex::new(WaitBucketState {
                waiters: 0,
                generation: 0,
            }),
            wait: Condvar::new(),
        }
    }

    /// Returns the number of active waiters currently registered in this bucket.
    pub fn waiters(&self) -> u32 {
        self.lock.lock().unwrap_or_else(|e| e.into_inner()).waiters
    }

    fn enter(&self) -> WaitBucketGuard<'_> {
        let mut guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        guard.waiters = guard.waiters.saturating_add(1);
        let generation = guard.generation;
        WaitBucketGuard {
            condvar: &self.wait,
            guard: Some(guard),
            generation,
        }
    }
}

/// RAII guard mirroring `wait_bucket_enter` / `wait_bucket_leave`.
struct WaitBucketGuard<'a> {
    condvar: &'a Condvar,
    guard: Option<MutexGuard<'a, WaitBucketState>>,
    generation: u64,
}

impl WaitBucketGuard<'_> {
    fn wait(&mut self, futex: &AtomicU32, value: u32) {
        while let Some(guard) = self.guard.take() {
            let next = self.condvar.wait(guard).unwrap_or_else(|e| e.into_inner());
            let woke =
                next.generation != self.generation || futex.load(Ordering::Relaxed) != value;
            self.guard = Some(next);
            if woke {
                break;
            }
        }
    }

    fn wait_timeout(&mut self, futex: &AtomicU32, value: u32, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            let Some(guard) = self.guard.take() else {
                return false;
            };
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                self.guard = Some(guard);
                return true;
            };
            if remaining.is_zero() {
                self.guard = Some(guard);
                return true;
            }
            let (next, result) = self
                .condvar
                .wait_timeout(guard, remaining)
                .unwrap_or_else(|e| e.into_inner());
            let notified =
                next.generation != self.generation || futex.load(Ordering::Relaxed) != value;
            self.guard = Some(next);
            if notified {
                return false;
            }
            if result.timed_out() || Instant::now() >= deadline {
                return true;
            }
        }
    }
}

impl Drop for WaitBucketGuard<'_> {
    fn drop(&mut self) {
        if let Some(mut guard) = self.guard.take() {
            guard.waiters = guard.waiters.saturating_sub(1);
        }
    }
}

/// Fixed 32-bucket futex wait table (`wait_buckets[32]`).
pub struct WaitTable {
    buckets: [WaitBucket; WAIT_BUCKET_COUNT],
}

impl Default for WaitTable {
    fn default() -> Self {
        Self::new()
    }
}

impl WaitTable {
    /// Creates a new 32-bucket wait table (`WAIT_BUCKET_INIT_32`).
    pub const fn new() -> Self {
        Self {
            buckets: [const { WaitBucket::new() }; WAIT_BUCKET_COUNT],
        }
    }

    /// Computes the bucket index for `futex` (`wait_bucket_get`).
    pub fn bucket_index(futex: &AtomicU32) -> usize {
        let addr = (futex as *const AtomicU32) as usize;
        let align = std::mem::align_of::<AtomicU32>().max(1);
        (addr / align) % WAIT_BUCKET_COUNT
    }

    /// Returns a reference to the bucket assigned to `futex`.
    pub fn bucket(&self, futex: &AtomicU32) -> &WaitBucket {
        &self.buckets[Self::bucket_index(futex)]
    }

    /// Blocks until notified if `*futex == value` (`vlc_atomic_wait`).
    pub fn wait(&self, futex: &AtomicU32, value: u32) {
        let bucket = self.bucket(futex);
        let mut guard = bucket.enter();

        if value == futex.load(Ordering::Relaxed) {
            guard.wait(futex, value);
        }
    }

    /// Waits up to `timeout` if `*futex == value`.
    /// Returns `Ok(())` if the value already changed or a notification arrived,
    /// or `Err(VlcError::Timeout)` if `timeout` elapsed.
    pub fn timedwait_timeout(
        &self,
        futex: &AtomicU32,
        value: u32,
        timeout: Duration,
    ) -> VlcResult<()> {
        let bucket = self.bucket(futex);
        let mut guard = bucket.enter();

        if value == futex.load(Ordering::Relaxed) {
            if timeout.is_zero() || guard.wait_timeout(futex, value, timeout) {
                return Err(VlcError::Timeout);
            }
        }
        Ok(())
    }

    /// Waits until monotonic `deadline` given explicit current clock `now`.
    pub fn timedwait_with_now(
        &self,
        futex: &AtomicU32,
        value: u32,
        deadline: VlcTick,
        now: VlcTick,
    ) -> VlcResult<()> {
        let bucket = self.bucket(futex);
        let mut guard = bucket.enter();

        if value == futex.load(Ordering::Relaxed) {
            let remaining = deadline.saturating_sub(now);
            if remaining <= 0 {
                return Err(VlcError::Timeout);
            }
            let timeout = Duration::from_micros(remaining as u64);
            if guard.wait_timeout(futex, value, timeout) {
                return Err(VlcError::Timeout);
            }
        }
        Ok(())
    }

    /// Waits until monotonic `deadline` (`vlc_atomic_timedwait`).
    pub fn timedwait(&self, futex: &AtomicU32, value: u32, deadline: VlcTick) -> VlcResult<()> {
        self.timedwait_with_now(futex, value, deadline, vlc_tick_now())
    }

    /// Wakes waiters associated with `futex` (`vlc_atomic_notify_one`).
    ///
    /// Note: Because multiple distinct atomic addresses can hash to the same
    /// bucket, waking only a single waiter could wake a waiter for an unrelated
    /// colliding address and lose the wakeup for `futex`; therefore, matching
    /// upstream `wait.c`, this broadcasts to the bucket.
    pub fn notify_one(&self, futex: &AtomicU32) {
        self.notify_all(futex);
    }

    /// Wakes all waiters in the bucket assigned to `futex` (`vlc_atomic_notify_all`).
    pub fn notify_all(&self, futex: &AtomicU32) {
        let bucket = self.bucket(futex);
        let mut state = bucket.lock.lock().unwrap_or_else(|e| e.into_inner());
        if state.waiters > 0 {
            state.generation = state.generation.wrapping_add(1);
            bucket.wait.notify_all();
        }
    }
}

/// Waits on `futex` in the global wait table while `*futex == value` (`vlc_atomic_wait`).
pub fn vlc_atomic_wait(futex: &AtomicU32, value: u32) {
    WAIT_BUCKETS.wait(futex, value);
}

/// Timed wait on `futex` in the global wait table until `deadline` (`vlc_atomic_timedwait`).
pub fn vlc_atomic_timedwait(futex: &AtomicU32, value: u32, deadline: VlcTick) -> VlcResult<()> {
    WAIT_BUCKETS.timedwait(futex, value, deadline)
}

/// Timed wait on `futex` in the global wait table for a relative `Duration`.
pub fn vlc_atomic_timedwait_timeout(
    futex: &AtomicU32,
    value: u32,
    timeout: Duration,
) -> VlcResult<()> {
    WAIT_BUCKETS.timedwait_timeout(futex, value, timeout)
}

/// Wakes at least one waiter on `futex` in the global wait table (`vlc_atomic_notify_one`).
pub fn vlc_atomic_notify_one(futex: &AtomicU32) {
    WAIT_BUCKETS.notify_one(futex);
}

/// Wakes all waiters on `futex` in the global wait table (`vlc_atomic_notify_all`).
pub fn vlc_atomic_notify_all(futex: &AtomicU32) {
    WAIT_BUCKETS.notify_all(futex);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bucket_indexing_distributes_contiguous_atomics() {
        let table = WaitTable::new();
        let atoms: [AtomicU32; WAIT_BUCKET_COUNT] =
            std::array::from_fn(|i| AtomicU32::new(i as u32));
        let mut seen = [false; WAIT_BUCKET_COUNT];

        for atom in &atoms {
            let idx = WaitTable::bucket_index(atom);
            assert!(idx < WAIT_BUCKET_COUNT);
            assert_eq!(table.bucket(atom).waiters(), 0);
            seen[idx] = true;
        }
        assert!(seen.iter().all(|&present| present));
    }

    #[test]
    fn timespec_conversion_and_clock_adjustment() {
        assert_eq!(
            vlc_tick_to_timespec(1_500_000),
            VlcTimespec {
                tv_sec: 1,
                tv_nsec: 500_000_000,
            }
        );
        assert_eq!(
            vlc_tick_to_timespec(-1),
            VlcTimespec {
                tv_sec: -1,
                tv_nsec: 999_999_000,
            }
        );

        let mut ts = VlcTimespec {
            tv_sec: 100,
            tv_nsec: 800_000_000,
        };
        let mut same = ts;
        vlc_timespec_adjust(
            ClockId::Monotonic,
            ClockId::Monotonic,
            &mut same,
            VlcTimespec {
                tv_sec: 10,
                tv_nsec: 0,
            },
            VlcTimespec {
                tv_sec: 999,
                tv_nsec: 0,
            },
        );
        assert_eq!(same, ts);

        vlc_timespec_adjust(
            ClockId::Realtime,
            ClockId::Monotonic,
            &mut ts,
            VlcTimespec {
                tv_sec: 90,
                tv_nsec: 500_000_000,
            },
            VlcTimespec {
                tv_sec: 1_000,
                tv_nsec: 900_000_000,
            },
        );
        // Delta is +10.3s added to 1000.9s => 1011.2s
        assert_eq!(
            ts,
            VlcTimespec {
                tv_sec: 1_011,
                tv_nsec: 200_000_000,
            }
        );
    }

    #[test]
    fn wait_returns_immediately_on_value_mismatch() {
        let table = WaitTable::new();
        let futex = AtomicU32::new(42);

        table.wait(&futex, 0);
        assert_eq!(
            table.timedwait_with_now(&futex, 0, 100, 200),
            Ok(())
        );
        assert_eq!(table.bucket(&futex).waiters(), 0);

        vlc_atomic_wait(&futex, 7);
        assert_eq!(
            vlc_atomic_timedwait(&futex, 7, VLC_TICK_0),
            Ok(())
        );
    }

    #[test]
    fn timedwait_expires_on_past_or_tiny_deadline() {
        let table = WaitTable::new();
        let futex = AtomicU32::new(1);

        assert_eq!(
            table.timedwait_with_now(&futex, 1, 500, 500),
            Err(VlcError::Timeout)
        );
        assert_eq!(
            table.timedwait_timeout(&futex, 1, Duration::from_micros(50)),
            Err(VlcError::Timeout)
        );
        assert_eq!(table.bucket(&futex).waiters(), 0);
    }

    #[test]
    fn notify_wakes_waiting_thread() {
        let table = WaitTable::new();
        let futex = AtomicU32::new(0);
        let ready = AtomicU32::new(0);

        std::thread::scope(|s| {
            let handle = s.spawn(|| {
                ready.store(1, Ordering::Release);
                while futex.load(Ordering::Acquire) == 0 {
                    table
                        .timedwait_timeout(&futex, 0, Duration::from_millis(250))
                        .expect("waiter should be woken before timeout");
                }
            });

            while ready.load(Ordering::Acquire) == 0 {
                std::hint::spin_loop();
            }

            futex.store(1, Ordering::Release);
            table.notify_one(&futex);
            handle.join().expect("worker thread panicked");
        });

        assert_eq!(table.bucket(&futex).waiters(), 0);
    }
}
