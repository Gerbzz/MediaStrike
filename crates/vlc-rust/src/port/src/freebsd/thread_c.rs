//! Pure-Rust port of `videolan/vlc` `src/freebsd/thread.c`.
//!
//! FreeBSD specifics for thread identification, thread naming, and atomic wait /
//! timed-wait primitives (`_umtx_op` / `UMTX_OP_WAIT_UINT_PRIVATE` / `UMTX_OP_WAKE_PRIVATE`).
//!
//! Upstream provenance:
//! - File: `src/freebsd/thread.c`
//! - Copyright (C) 2020 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// FreeBSD `CLOCK_MONOTONIC` identifier (`<sys/time.h>`).
pub const FREEBSD_CLOCK_MONOTONIC: i32 = 4;

/// FreeBSD `UMTX_ABSTIME` flag indicating an absolute timeout (`<sys/umtx.h>`).
pub const UMTX_ABSTIME: u32 = 0x01;

/// FreeBSD `ETIMEDOUT` errno value (`<sys/errno.h>`).
pub const FREEBSD_ETIMEDOUT: i32 = 60;

/// FreeBSD `EINTR` errno value (`<sys/errno.h>`).
pub const FREEBSD_EINTR: i32 = 4;

/// FreeBSD `ERESTART` internal kernel restart status (`<sys/errno.h>`).
pub const FREEBSD_ERESTART: i32 = -1;

/// Subset of FreeBSD `_umtx_op` operation codes used by `src/freebsd/thread.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum UmtxOp {
    /// `UMTX_OP_WAIT_UINT_PRIVATE`: wait on a process-private 32-bit unsigned word.
    WaitUintPrivate = 15,
    /// `UMTX_OP_WAKE_PRIVATE`: wake waiters on a process-private word.
    WakePrivate = 16,
}

/// POSIX/FreeBSD `struct timespec` representation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcTimespec {
    pub tv_sec: i64,
    pub tv_nsec: i64,
}

/// FreeBSD `struct _umtx_time` passed to `_umtx_op` for timed waits.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct UmtxTime {
    pub timeout: VlcTimespec,
    pub flags: u32,
    pub clockid: i32,
}

impl UmtxTime {
    /// Constructs an absolute monotonic `_umtx_time` from a `VlcTick` deadline,
    /// mirroring `vlc_umtx_wait` in `src/freebsd/thread.c`.
    pub fn abstime_monotonic(deadline: VlcTick) -> Self {
        Self {
            timeout: vlc_tick_to_timespec(deadline),
            flags: UMTX_ABSTIME,
            clockid: FREEBSD_CLOCK_MONOTONIC,
        }
    }
}

/// Converts a `VlcTick` (microseconds at `CLOCK_FREQ = 1_000_000`) to `VlcTimespec`,
/// matching `vlc_tick_to_timespec`.
pub const fn vlc_tick_to_timespec(tick: VlcTick) -> VlcTimespec {
    let ns_per_tick = 1_000_000_000i64 / CLOCK_FREQ;
    VlcTimespec {
        tv_sec: tick.div_euclid(CLOCK_FREQ),
        tv_nsec: tick.rem_euclid(CLOCK_FREQ) * ns_per_tick,
    }
}

/// Converts a `VlcTimespec` back to `VlcTick`.
pub const fn timespec_to_vlc_tick(ts: VlcTimespec) -> VlcTick {
    let ns_per_tick = 1_000_000_000i64 / CLOCK_FREQ;
    ts.tv_sec
        .saturating_mul(CLOCK_FREQ)
        .saturating_add(ts.tv_nsec / ns_per_tick)
}

static NEXT_THREAD_ID: AtomicU64 = AtomicU64::new(1);
static MONOTONIC_EPOCH: OnceLock<Instant> = OnceLock::new();

thread_local! {
    static CACHED_TID: Cell<Option<u64>> = const { Cell::new(None) };
    static THREAD_NAME: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Returns the current monotonic `VlcTick` relative to the module's monotonic epoch.
pub fn vlc_tick_now() -> VlcTick {
    let epoch = MONOTONIC_EPOCH.get_or_init(Instant::now);
    let elapsed = epoch.elapsed();
    let micros = i64::try_from(elapsed.as_micros()).unwrap_or(i64::MAX);
    VLC_TICK_0.saturating_add(micros)
}

/// Pure-Rust equivalent of `unsigned long vlc_thread_id(void)`.
///
/// Caches a unique per-thread identifier in thread-local storage on first call
/// (mirroring `static _Thread_local int tid = -1; tid = thr_self();`).
pub fn vlc_thread_id() -> u64 {
    CACHED_TID.with(|cell| {
        if let Some(tid) = cell.get() {
            tid
        } else {
            let tid = NEXT_THREAD_ID.fetch_add(1, Ordering::Relaxed);
            cell.set(Some(tid));
            tid
        }
    })
}

/// Pure-Rust equivalent of `void vlc_thread_set_name(const char *name)`.
///
/// Records the calling thread's name in thread-local storage (mirroring
/// `pthread_set_name_np(pthread_self(), name)`).
pub fn vlc_thread_set_name(name: &str) {
    THREAD_NAME.with(|cell| {
        *cell.borrow_mut() = Some(name.to_owned());
    });
}

/// Returns the thread name previously set via [`vlc_thread_set_name`], if any.
pub fn vlc_thread_get_name() -> Option<String> {
    THREAD_NAME.with(|cell| cell.borrow().clone())
}

/// Safe pure-Rust atomic 32-bit unsigned word supporting `vlc_atomic_wait`,
/// `vlc_atomic_timedwait`, `vlc_atomic_notify_one`, and `vlc_atomic_notify_all`.
#[derive(Debug, Default)]
pub struct VlcAtomicUint {
    value: AtomicU32,
    lock: Mutex<()>,
    cond: Condvar,
}

impl VlcAtomicUint {
    /// Creates a new waitable atomic word initialized to `initial`.
    pub const fn new(initial: u32) -> Self {
        Self {
            value: AtomicU32::new(initial),
            lock: Mutex::new(()),
            cond: Condvar::new(),
        }
    }

    /// Loads the current atomic value.
    pub fn load(&self, ordering: Ordering) -> u32 {
        self.value.load(ordering)
    }

    /// Stores a new value into the atomic word.
    pub fn store(&self, val: u32, ordering: Ordering) {
        self.value.store(val, ordering);
    }

    /// Provides direct read/write access to the underlying `AtomicU32`.
    pub fn as_atomic(&self) -> &AtomicU32 {
        &self.value
    }
}

fn vlc_umtx_wake(atom: &VlcAtomicUint, nr: i32) -> i32 {
    let _guard = atom
        .lock
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if nr <= 1 {
        atom.cond.notify_one();
    } else {
        atom.cond.notify_all();
    }
    0
}

fn vlc_umtx_wait(atom: &VlcAtomicUint, val: u32, umtx_time: Option<&UmtxTime>) -> i32 {
    let guard = atom
        .lock
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if atom.value.load(Ordering::SeqCst) != val {
        return 0;
    }

    match umtx_time {
        None => {
            let _guard = atom
                .cond
                .wait(guard)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            0
        }
        Some(to) => {
            let deadline = timespec_to_vlc_tick(to.timeout);
            let now = vlc_tick_now();
            if deadline <= now {
                return FREEBSD_ETIMEDOUT;
            }
            let remaining = Duration::from_micros((deadline - now) as u64);
            let (_guard, wait_res) = atom
                .cond
                .wait_timeout(guard, remaining)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if wait_res.timed_out() {
                FREEBSD_ETIMEDOUT
            } else {
                0
            }
        }
    }
}

/// Wakes up one thread waiting on `atom` (`vlc_atomic_notify_one`).
pub fn vlc_atomic_notify_one(atom: &VlcAtomicUint) {
    let _ = vlc_umtx_wake(atom, 1);
}

/// Wakes up all threads waiting on `atom` (`vlc_atomic_notify_all`).
pub fn vlc_atomic_notify_all(atom: &VlcAtomicUint) {
    let _ = vlc_umtx_wake(atom, i32::MAX);
}

/// Waits until `atom` changes from `val` or is notified (`vlc_atomic_wait`).
pub fn vlc_atomic_wait(atom: &VlcAtomicUint, val: u32) {
    let ret = vlc_umtx_wait(atom, val, None);
    debug_assert!(ret == 0 || ret == FREEBSD_EINTR || ret == FREEBSD_ERESTART);
}

/// Timed wait until `atom` changes from `val`, is notified, or `deadline` expires
/// (`vlc_atomic_timedwait`).
///
/// Returns `Ok(())` when woken or when `*atom != val`, and `Err(VlcError::Timeout)`
/// if the monotonic `deadline` elapses (`ETIMEDOUT`).
pub fn vlc_atomic_timedwait(atom: &VlcAtomicUint, val: u32, deadline: VlcTick) -> VlcResult<()> {
    let to = UmtxTime::abstime_monotonic(deadline);
    let ret = vlc_umtx_wait(atom, val, Some(&to));
    debug_assert!(
        ret == 0
            || ret == FREEBSD_ETIMEDOUT
            || ret == FREEBSD_EINTR
            || ret == FREEBSD_ERESTART
    );
    if ret == FREEBSD_ETIMEDOUT {
        Err(VlcError::Timeout)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn thread_id_cached_and_unique() {
        let id1 = vlc_thread_id();
        let id2 = vlc_thread_id();
        assert!(id1 > 0);
        assert_eq!(id1, id2);

        let child_id = thread::spawn(vlc_thread_id).join().expect("thread join");
        assert!(child_id > 0);
        assert_ne!(id1, child_id);
    }

    #[test]
    fn thread_set_and_get_name() {
        vlc_thread_set_name("vlc-freebsd-test");
        assert_eq!(vlc_thread_get_name().as_deref(), Some("vlc-freebsd-test"));

        vlc_thread_set_name("vlc-audio-out");
        assert_eq!(vlc_thread_get_name().as_deref(), Some("vlc-audio-out"));
    }

    #[test]
    fn tick_timespec_and_umtx_time_conversion() {
        let tick = vlc_tick_from_sec(2) + vlc_tick_from_ms(345) + 678;
        let ts = vlc_tick_to_timespec(tick);
        assert_eq!(ts.tv_sec, 2);
        assert_eq!(ts.tv_nsec, 345_678_000);
        assert_eq!(timespec_to_vlc_tick(ts), tick);

        let umtx = UmtxTime::abstime_monotonic(tick);
        assert_eq!(umtx.flags, UMTX_ABSTIME);
        assert_eq!(umtx.clockid, FREEBSD_CLOCK_MONOTONIC);
        assert_eq!(umtx.timeout, ts);
    }

    #[test]
    fn atomic_wait_mismatch_and_immediate_timeout() {
        let atom = VlcAtomicUint::new(7);
        // Value does not match expected `99`: returns immediately.
        vlc_atomic_wait(&atom, 99);
        assert_eq!(vlc_atomic_timedwait(&atom, 99, vlc_tick_now()), Ok(()));

        // Past/current deadline with matching value: times out immediately.
        let past = vlc_tick_now().saturating_sub(1);
        assert_eq!(vlc_atomic_timedwait(&atom, 7, past), Err(VlcError::Timeout));
    }

    #[test]
    fn atomic_notify_one_and_notify_all_wake_waiters() {
        let atom = Arc::new(VlcAtomicUint::new(0));
        let waiter_atom = Arc::clone(&atom);

        let handle = thread::spawn(move || {
            waiter_atom.store(1, Ordering::SeqCst);
            vlc_atomic_notify_one(&waiter_atom);
        });

        let deadline = vlc_tick_now() + vlc_tick_from_ms(500);
        while atom.load(Ordering::SeqCst) == 0 {
            let res = vlc_atomic_timedwait(&atom, 0, deadline);
            assert!(res.is_ok(), "unexpected timeout waiting for notify_one");
        }
        handle.join().expect("notifier thread join");
        assert_eq!(atom.load(Ordering::SeqCst), 1);

        // Also verify notify_all with value change.
        let atom2 = Arc::new(VlcAtomicUint::new(10));
        let notifier = Arc::clone(&atom2);
        let h2 = thread::spawn(move || {
            notifier.store(20, Ordering::SeqCst);
            vlc_atomic_notify_all(&notifier);
        });
        let deadline2 = vlc_tick_now() + vlc_tick_from_ms(500);
        while atom2.load(Ordering::SeqCst) == 10 {
            let res = vlc_atomic_timedwait(&atom2, 10, deadline2);
            assert!(res.is_ok(), "unexpected timeout waiting for notify_all");
        }
        h2.join().expect("notify_all thread join");
        assert_eq!(atom2.load(Ordering::SeqCst), 20);
    }
}
