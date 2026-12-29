//! Pure-Rust port of `videolan/vlc` `src/linux/thread.c`.
//!
//! Linux specifics for threading: thread IDs, thread naming, futex syscall
//! selection, and atomic wait/notify primitives.
//!
//! Upstream provenance: `src/linux/thread.c`
//! Copyright (C) 2016 Rémi Denis-Courmont (VideoLAN)
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Linux `prctl` operation to set the calling thread's name (`PR_SET_NAME`).
pub const PR_SET_NAME: i32 = 15;

/// Linux kernel `TASK_COMM_LEN` (15 characters + NUL terminator).
pub const TASK_COMM_LEN: usize = 16;

/// Linux futex operations (`<linux/futex.h>`).
pub const FUTEX_WAIT: i32 = 0;
pub const FUTEX_WAKE: i32 = 1;
pub const FUTEX_WAIT_BITSET: i32 = 9;
pub const FUTEX_PRIVATE_FLAG: i32 = 128;
pub const FUTEX_WAIT_PRIVATE: i32 = FUTEX_WAIT | FUTEX_PRIVATE_FLAG;
pub const FUTEX_WAKE_PRIVATE: i32 = FUTEX_WAKE | FUTEX_PRIVATE_FLAG;
pub const FUTEX_WAIT_BITSET_PRIVATE: i32 = FUTEX_WAIT_BITSET | FUTEX_PRIVATE_FLAG;
pub const FUTEX_BITSET_MATCH_ANY: i32 = -1;

/// Standard Linux errno values handled by `vlc_atomic_timedwait`.
pub const EINTR: i32 = 4;
pub const EAGAIN: i32 = 11;
pub const EFAULT: i32 = 14;
pub const EINVAL: i32 = 22;
pub const ETIMEDOUT: i32 = 110;

/// Process-wide monotonic clock origin for `vlc_tick_now`.
static MONOTONIC_ORIGIN: OnceLock<Instant> = OnceLock::new();

/// Process-wide counter for assigning unique non-zero thread IDs.
static NEXT_THREAD_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static THREAD_TID: Cell<u64> = const { Cell::new(0) };
    static THREAD_NAME: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// POSIX `struct timespec` representation used by `vlc_tick_to_timespec`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcTimespec {
    pub tv_sec: i64,
    pub tv_nsec: i64,
}

/// Linux futex syscall ABI variant selected in `sys_futex`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FutexSyscallVariant {
    /// `__NR_futex` (32-bit `long time_t`).
    Time32,
    /// `__NR_futex_time64` (64-bit `time_t`).
    Time64,
}

/// Returns the current monotonic timestamp in `VlcTick` microseconds (`>= VLC_TICK_0`).
pub fn vlc_tick_now() -> VlcTick {
    let origin = MONOTONIC_ORIGIN.get_or_init(Instant::now);
    let elapsed_us = origin.elapsed().as_micros();
    let ticks = i64::try_from(elapsed_us).unwrap_or(i64::MAX - VLC_TICK_0);
    VLC_TICK_0.saturating_add(ticks)
}

fn monotonic_now_ns() -> i128 {
    let origin = MONOTONIC_ORIGIN.get_or_init(Instant::now);
    let base_ns = (VLC_TICK_0 as i128) * 1_000;
    let elapsed_ns = i128::try_from(origin.elapsed().as_nanos()).unwrap_or(i128::MAX - base_ns);
    base_ns.saturating_add(elapsed_ns)
}

/// Converts a `VlcTick` deadline (microseconds) to a `VlcTimespec`.
pub const fn vlc_tick_to_timespec(deadline: VlcTick) -> VlcTimespec {
    let tv_sec = deadline.div_euclid(CLOCK_FREQ);
    let tv_nsec = deadline.rem_euclid(CLOCK_FREQ) * 1_000;
    VlcTimespec { tv_sec, tv_nsec }
}

/// Selects `__NR_futex` vs `__NR_futex_time64` according to `sizeof(time_t)` and
/// `sizeof(long)`, mirroring the compile-time/runtime checks in `sys_futex`.
pub fn select_futex_syscall_variant(
    time_t_size: usize,
    long_size: usize,
) -> VlcResult<FutexSyscallVariant> {
    if time_t_size != long_size && time_t_size != 8 {
        return Err(VlcError::Unsupported(format!(
            "unrecognised time_t size: {time_t_size}"
        )));
    }
    if time_t_size == long_size && time_t_size != 8 {
        Ok(FutexSyscallVariant::Time32)
    } else {
        Ok(FutexSyscallVariant::Time64)
    }
}

/// Returns the calling thread's unique non-zero identifier (`unsigned long vlc_thread_id(void)`).
///
/// Mirrors the `__thread pid_t tid` lazy-cached `gettid()` pattern in `src/linux/thread.c`.
pub fn vlc_thread_id() -> u64 {
    THREAD_TID.with(|cell| {
        let mut tid = cell.get();
        if tid == 0 {
            tid = NEXT_THREAD_ID.fetch_add(1, Ordering::Relaxed);
            cell.set(tid);
        }
        tid
    })
}

fn truncate_comm_name(name: &str) -> String {
    let c_prefix = name.split('\0').next().unwrap_or("");
    let max_bytes = TASK_COMM_LEN - 1;
    if c_prefix.len() <= max_bytes {
        return c_prefix.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !c_prefix.is_char_boundary(end) {
        end -= 1;
    }
    c_prefix[..end].to_string()
}

/// Sets the calling thread's name (`void vlc_thread_set_name(const char *name)`),
/// truncating at NUL and at 15 bytes (`TASK_COMM_LEN - 1`) like `prctl(PR_SET_NAME, name)`.
pub fn vlc_thread_set_name(name: &str) {
    let truncated = truncate_comm_name(name);
    THREAD_NAME.with(|cell| {
        *cell.borrow_mut() = Some(truncated);
    });
}

/// Returns the calling thread's name if previously set via `vlc_thread_set_name`.
pub fn vlc_thread_get_name() -> Option<String> {
    THREAD_NAME.with(|cell| cell.borrow().clone())
}

#[derive(Debug, Default)]
struct FutexWaitQueue {
    waiters: u32,
    pending_wakes: u32,
    wake_all_generation: u64,
}

/// Safe pure-Rust futex word mirroring an `atomic_uint` address passed to
/// `vlc_atomic_wait` / `vlc_atomic_timedwait` / `vlc_atomic_notify_*`.
#[derive(Debug, Default)]
pub struct VlcFutexWord {
    value: AtomicU32,
    queue: Mutex<FutexWaitQueue>,
    condvar: Condvar,
}

impl VlcFutexWord {
    /// Creates a new futex word initialized to `initial`.
    pub const fn new(initial: u32) -> Self {
        Self {
            value: AtomicU32::new(initial),
            queue: Mutex::new(FutexWaitQueue {
                waiters: 0,
                pending_wakes: 0,
                wake_all_generation: 0,
            }),
            condvar: Condvar::new(),
        }
    }

    /// Loads the current 32-bit futex value.
    pub fn load(&self, ordering: Ordering) -> u32 {
        self.value.load(ordering)
    }

    /// Stores a new 32-bit futex value.
    pub fn store(&self, val: u32, ordering: Ordering) {
        self.value.store(val, ordering);
    }

    /// Returns a reference to the underlying `AtomicU32`.
    pub fn as_atomic(&self) -> &AtomicU32 {
        &self.value
    }

    /// Returns the number of threads currently blocked on this futex word.
    pub fn waiter_count(&self) -> u32 {
        let guard = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        guard.waiters
    }
}

fn validate_timespec(ts: &VlcTimespec) -> Result<i128, i32> {
    if ts.tv_sec < 0 || ts.tv_nsec < 0 || ts.tv_nsec >= 1_000_000_000 {
        return Err(EINVAL);
    }
    let deadline_ns = (ts.tv_sec as i128)
        .saturating_mul(1_000_000_000)
        .saturating_add(ts.tv_nsec as i128);
    Ok(deadline_ns)
}

/// Pure-Rust equivalent of `sys_futex` supporting `FUTEX_WAKE_PRIVATE` and
/// `FUTEX_WAIT_BITSET_PRIVATE` (`FUTEX_BITSET_MATCH_ANY`).
pub fn sys_futex(
    addr: &VlcFutexWord,
    op: i32,
    val: u32,
    to: Option<&VlcTimespec>,
    val3: i32,
) -> Result<i32, i32> {
    let base_op = op & !FUTEX_PRIVATE_FLAG;
    if base_op == FUTEX_WAKE {
        let nr = val as i32;
        if nr < 0 {
            return Err(EINVAL);
        }
        return Ok(vlc_futex_wake(addr, nr));
    }

    if base_op == FUTEX_WAIT_BITSET || base_op == FUTEX_WAIT {
        if base_op == FUTEX_WAIT_BITSET && val3 != FUTEX_BITSET_MATCH_ANY {
            return Err(EINVAL);
        }
        let flags = (op & !0x7f) as u32;
        vlc_futex_wait(addr, flags & !(FUTEX_PRIVATE_FLAG as u32), val, to)?;
        return Ok(0);
    }

    Err(EINVAL)
}

/// Wakes up to `nr` threads waiting on `addr` (`FUTEX_WAKE_PRIVATE`).
pub fn vlc_futex_wake(addr: &VlcFutexWord, nr: i32) -> i32 {
    if nr <= 0 {
        return 0;
    }
    let mut guard = addr.queue.lock().unwrap_or_else(|e| e.into_inner());
    if guard.waiters == 0 {
        return 0;
    }
    let to_wake = (nr as u32).min(guard.waiters);
    if to_wake >= guard.waiters {
        guard.pending_wakes = 0;
        guard.wake_all_generation = guard.wake_all_generation.wrapping_add(1);
        addr.condvar.notify_all();
    } else {
        guard.pending_wakes = guard.pending_wakes.saturating_add(to_wake);
        for _ in 0..to_wake {
            addr.condvar.notify_one();
        }
    }
    to_wake as i32
}

/// Waits on `addr` while `*addr == val`, optionally bounded by monotonic deadline `to`.
///
/// Mirrors `vlc_futex_wait` using `FUTEX_WAIT_BITSET_PRIVATE` with `FUTEX_BITSET_MATCH_ANY`.
pub fn vlc_futex_wait(
    addr: &VlcFutexWord,
    flags: u32,
    val: u32,
    to: Option<&VlcTimespec>,
) -> Result<(), i32> {
    if flags != 0 {
        return Err(EINVAL);
    }
    let deadline_ns = match to {
        Some(ts) => Some(validate_timespec(ts)?),
        None => None,
    };

    let mut guard = addr.queue.lock().unwrap_or_else(|e| e.into_inner());
    if addr.value.load(Ordering::SeqCst) != val {
        return Err(EAGAIN);
    }

    if let Some(dl_ns) = deadline_ns {
        if dl_ns <= monotonic_now_ns() {
            return Err(ETIMEDOUT);
        }
    }

    let my_generation = guard.wake_all_generation;
    guard.waiters = guard.waiters.saturating_add(1);

    let result = loop {
        guard = match deadline_ns {
            None => addr.condvar.wait(guard).unwrap_or_else(|e| e.into_inner()),
            Some(dl_ns) => {
                let remaining_ns = dl_ns.saturating_sub(monotonic_now_ns());
                if remaining_ns <= 0 {
                    break Err(ETIMEDOUT);
                }
                let dur = Duration::from_nanos(u64::try_from(remaining_ns).unwrap_or(u64::MAX));
                let (next_guard, wait_res) = addr
                    .condvar
                    .wait_timeout(guard, dur)
                    .unwrap_or_else(|e| e.into_inner());
                guard = next_guard;
                if guard.wake_all_generation != my_generation {
                    break Ok(());
                }
                if guard.pending_wakes > 0 {
                    guard.pending_wakes -= 1;
                    break Ok(());
                }
                if addr.value.load(Ordering::SeqCst) != val {
                    break Err(EAGAIN);
                }
                if wait_res.timed_out() || monotonic_now_ns() >= dl_ns {
                    break Err(ETIMEDOUT);
                }
                continue;
            }
        };

        if guard.wake_all_generation != my_generation {
            break Ok(());
        }
        if guard.pending_wakes > 0 {
            guard.pending_wakes -= 1;
            break Ok(());
        }
        if addr.value.load(Ordering::SeqCst) != val {
            break Err(EAGAIN);
        }
    };

    guard.waiters = guard.waiters.saturating_sub(1);
    result
}

/// Wakes a single thread waiting on `addr` (`void vlc_atomic_notify_one(void *addr)`).
pub fn vlc_atomic_notify_one(addr: &VlcFutexWord) {
    let _ = vlc_futex_wake(addr, 1);
}

/// Wakes all threads waiting on `addr` (`void vlc_atomic_notify_all(void *addr)`).
pub fn vlc_atomic_notify_all(addr: &VlcFutexWord) {
    let _ = vlc_futex_wake(addr, i32::MAX);
}

/// Waits on `addr` while `*addr == val` (`void vlc_atomic_wait(void *addr, unsigned val)`).
pub fn vlc_atomic_wait(addr: &VlcFutexWord, val: u32) {
    let _ = vlc_futex_wait(addr, 0, val, None);
}

/// Waits on `addr` while `*addr == val` until `deadline` (`VlcTick`).
///
/// Mirrors `int vlc_atomic_timedwait(void *addr, unsigned val, vlc_tick_t deadline)`:
/// returns `0` on wake, `EINTR`, or `EAGAIN` (value mismatch), panics on `EFAULT`/`EINVAL`,
/// and returns `ETIMEDOUT` (or other errno) on timeout.
pub fn vlc_atomic_timedwait(addr: &VlcFutexWord, val: u32, deadline: VlcTick) -> i32 {
    let ts = vlc_tick_to_timespec(deadline);
    match vlc_futex_wait(addr, 0, val, Some(&ts)) {
        Ok(()) => 0,
        Err(EINTR) | Err(EAGAIN) => 0,
        Err(err @ (EFAULT | EINVAL)) => {
            panic!("vlc_atomic_timedwait: unreachable futex error (errno={err})")
        }
        Err(err) => err,
    }
}

/// Idiomatic `VlcResult` wrapper around `vlc_atomic_timedwait`.
pub fn vlc_atomic_timedwait_result(
    addr: &VlcFutexWord,
    val: u32,
    deadline: VlcTick,
) -> VlcResult<()> {
    let ts = vlc_tick_to_timespec(deadline);
    match vlc_futex_wait(addr, 0, val, Some(&ts)) {
        Ok(()) | Err(EINTR) | Err(EAGAIN) => Ok(()),
        Err(ETIMEDOUT) => Err(VlcError::Timeout),
        Err(EINVAL) | Err(EFAULT) => Err(VlcError::InvalidArg(
            "invalid futex wait argument or negative deadline".to_string(),
        )),
        Err(err) => Err(VlcError::Generic(format!("futex wait failed: errno {err}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_thread_id_and_name_truncation() {
        let tid1 = vlc_thread_id();
        let tid2 = vlc_thread_id();
        assert_ne!(tid1, 0);
        assert_eq!(tid1, tid2);

        let other_tid = std::thread::spawn(vlc_thread_id)
            .join()
            .expect("spawned thread should return tid");
        assert_ne!(other_tid, 0);
        assert_ne!(other_tid, tid1);

        vlc_thread_set_name("vlc-worker-thread-very-long-name");
        assert_eq!(
            vlc_thread_get_name().as_deref(),
            Some("vlc-worker-thre")
        );

        vlc_thread_set_name("abc\0ignored");
        assert_eq!(vlc_thread_get_name().as_deref(), Some("abc"));

        // Multi-byte UTF-8 boundary truncation within 15 bytes: 5 x 4-byte emoji = 20 bytes -> 3 x 4 = 12 bytes
        vlc_thread_set_name("🎵🎵🎵🎵🎵");
        let name = vlc_thread_get_name().expect("thread name should be set");
        assert!(name.len() <= TASK_COMM_LEN - 1);
        assert_eq!(name, "🎵🎵🎵");
    }

    #[test]
    fn test_timespec_and_syscall_variant() {
        assert_eq!(
            vlc_tick_to_timespec(0),
            VlcTimespec {
                tv_sec: 0,
                tv_nsec: 0
            }
        );
        assert_eq!(
            vlc_tick_to_timespec(1_500_000),
            VlcTimespec {
                tv_sec: 1,
                tv_nsec: 500_000_000
            }
        );
        assert_eq!(
            vlc_tick_to_timespec(-1),
            VlcTimespec {
                tv_sec: -1,
                tv_nsec: 999_999_000
            }
        );

        assert_eq!(
            select_futex_syscall_variant(4, 4).unwrap(),
            FutexSyscallVariant::Time32
        );
        assert_eq!(
            select_futex_syscall_variant(8, 4).unwrap(),
            FutexSyscallVariant::Time64
        );
        assert_eq!(
            select_futex_syscall_variant(8, 8).unwrap(),
            FutexSyscallVariant::Time64
        );
        assert!(select_futex_syscall_variant(2, 4).is_err());
    }

    #[test]
    fn test_atomic_timedwait_mismatch_timeout_and_einval() {
        let word = VlcFutexWord::new(42);
        let expired = VLC_TICK_0;

        // Value mismatch (EAGAIN) returns 0 immediately without waiting.
        assert_eq!(vlc_atomic_timedwait(&word, 7, expired), 0);

        // Matching value with an already-expired deadline returns ETIMEDOUT immediately.
        assert_eq!(vlc_atomic_timedwait(&word, 42, expired), ETIMEDOUT);
        assert_eq!(
            vlc_atomic_timedwait_result(&word, 42, expired),
            Err(VlcError::Timeout)
        );

        // Negative deadline produces negative tv_sec -> EINVAL.
        let bad_ts = vlc_tick_to_timespec(-1);
        assert_eq!(vlc_futex_wait(&word, 0, 42, Some(&bad_ts)), Err(EINVAL));
        assert!(matches!(
            vlc_atomic_timedwait_result(&word, 42, -1),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn test_atomic_notify_one_and_all() {
        let word = std::sync::Arc::new(VlcFutexWord::new(0));
        assert_eq!(vlc_futex_wake(&word, 1), 0);

        let worker_word = std::sync::Arc::clone(&word);
        let handle = std::thread::spawn(move || {
            let safety_deadline = vlc_tick_now() + vlc_tick_from_ms(500);
            vlc_atomic_timedwait(&worker_word, 0, safety_deadline)
        });

        while word.waiter_count() == 0 {
            std::hint::spin_loop();
        }
        word.store(1, Ordering::SeqCst);
        vlc_atomic_notify_one(&word);

        let rc = handle.join().expect("worker thread should join cleanly");
        assert_eq!(rc, 0);
        assert_eq!(word.waiter_count(), 0);

        // Verify notify_all wakes multiple waiters cleanly.
        word.store(0, Ordering::SeqCst);
        let handles: Vec<_> = (0..2)
            .map(|_| {
                let w = std::sync::Arc::clone(&word);
                std::thread::spawn(move || {
                    let safety_deadline = vlc_tick_now() + vlc_tick_from_ms(500);
                    vlc_atomic_timedwait(&w, 0, safety_deadline)
                })
            })
            .collect();

        while word.waiter_count() < 2 {
            std::hint::spin_loop();
        }
        word.store(2, Ordering::SeqCst);
        vlc_atomic_notify_all(&word);

        for h in handles {
            assert_eq!(h.join().expect("worker thread should join"), 0);
        }
        assert_eq!(word.waiter_count(), 0);
    }
}
