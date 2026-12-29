//! Pure-Rust port of `videolan/vlc` `include/vlc_atomic.h`.
//!
//! Upstream provenance: `include/vlc_atomic.h` (Copyright (C) 2010 Rémi Denis-Courmont),
//! licensed under LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! Provides lock-free atomic reference counting (`VlcAtomicRc` / `vlc_atomic_rc_t`)
//! and address-keyed futex-style thread wait/notification primitives
//! (`vlc_atomic_wait`, `vlc_atomic_timedwait`, `vlc_atomic_notify_one`,
//! `vlc_atomic_notify_all`).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// C-compatible type alias for [`VlcAtomicRc`] (`vlc_atomic_rc_t`).
#[allow(non_camel_case_types)]
pub type vlc_atomic_rc_t = VlcAtomicRc;

/// Atomic reference counter (`vlc_atomic_rc_t`).
///
/// Mirrors `include/vlc_atomic.h`: initialized to `1` via [`VlcAtomicRc::new`]
/// (or [`vlc_static_rc`]), incremented with relaxed ordering, and decremented
/// with acquire-release ordering so the thread observing the final drop
/// synchronizes-with all prior increments/writes.
#[derive(Debug)]
pub struct VlcAtomicRc {
    refs: AtomicUsize,
}

impl VlcAtomicRc {
    /// Creates a new reference counter initialized to `1` (`VLC_STATIC_RC`).
    #[inline]
    pub const fn new() -> Self {
        Self {
            refs: AtomicUsize::new(1),
        }
    }

    /// Re-initializes the reference counter to `1` (`vlc_atomic_rc_init`).
    #[inline]
    pub fn init(&self) {
        self.refs.store(1, Ordering::Relaxed);
    }

    /// Increments the reference count (`vlc_atomic_rc_inc`).
    ///
    /// # Panics
    ///
    /// Panics if the counter was `0` before the increment (matching `vlc_assert(prev)`),
    /// or if the counter overflows `usize::MAX`.
    #[inline]
    pub fn inc(&self) {
        let prev = self.refs.fetch_add(1, Ordering::Relaxed);
        assert!(prev != 0, "vlc_atomic_rc_inc called on zero reference count");
        assert!(prev != usize::MAX, "vlc_atomic_rc_inc overflow");
    }

    /// Decrements the reference count and returns `true` if it reached `0`
    /// (`vlc_atomic_rc_dec`).
    ///
    /// # Panics
    ///
    /// Panics if the counter was already `0` before the decrement.
    #[inline]
    pub fn dec(&self) -> bool {
        let prev = self.refs.fetch_sub(1, Ordering::AcqRel);
        assert!(prev != 0, "vlc_atomic_rc_dec called on zero reference count");
        prev == 1
    }

    /// Returns the current reference count (`vlc_atomic_rc_get`).
    ///
    /// Intended only for debugging or assertion purposes.
    #[inline]
    pub fn get(&self) -> usize {
        self.refs.load(Ordering::Relaxed)
    }
}

impl Default for VlcAtomicRc {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

/// Returns a statically initialized [`VlcAtomicRc`] with count `1` (`VLC_STATIC_RC`).
#[inline]
pub const fn vlc_static_rc() -> VlcAtomicRc {
    VlcAtomicRc::new()
}

/// Initializes an existing [`VlcAtomicRc`] to `1` (`vlc_atomic_rc_init`).
#[inline]
pub fn vlc_atomic_rc_init(rc: &VlcAtomicRc) {
    rc.init();
}

/// Increments the atomic reference counter (`vlc_atomic_rc_inc`).
#[inline]
pub fn vlc_atomic_rc_inc(rc: &VlcAtomicRc) {
    rc.inc();
}

/// Decrements the atomic reference counter and returns `true` if it reaches `0`
/// (`vlc_atomic_rc_dec`).
#[inline]
pub fn vlc_atomic_rc_dec(rc: &VlcAtomicRc) -> bool {
    rc.dec()
}

/// Returns the current reference count for debugging/assertions (`vlc_atomic_rc_get`).
#[inline]
pub fn vlc_atomic_rc_get(rc: &VlcAtomicRc) -> usize {
    rc.get()
}

/// Monotonic tick source aligned with [`CLOCK_FREQ`] and [`VLC_TICK_0`].
///
/// Used by [`vlc_atomic_timedwait`] to evaluate `VlcTick` deadlines.
pub fn vlc_tick_now() -> VlcTick {
    static CLOCK_BASE: OnceLock<Instant> = OnceLock::new();
    let base = CLOCK_BASE.get_or_init(Instant::now);
    let elapsed_us = base.elapsed().as_micros();
    let ticks = i64::try_from(elapsed_us).unwrap_or(i64::MAX - VLC_TICK_0);
    VLC_TICK_0.saturating_add(ticks)
}

#[derive(Debug)]
struct WaitSlotState {
    pending_one: usize,
    wake_all_gen: u64,
}

#[derive(Debug)]
struct WaitSlot {
    state: Mutex<WaitSlotState>,
    cond: Condvar,
}

impl WaitSlot {
    fn new() -> Self {
        Self {
            state: Mutex::new(WaitSlotState {
                pending_one: 0,
                wake_all_gen: 0,
            }),
            cond: Condvar::new(),
        }
    }
}

type WaitMap = HashMap<usize, (Arc<WaitSlot>, usize)>;

fn wait_table() -> &'static Mutex<WaitMap> {
    static TABLE: OnceLock<Mutex<WaitMap>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(HashMap::new()))
}

struct WaitRegistration {
    key: usize,
    slot: Arc<WaitSlot>,
}

impl WaitRegistration {
    fn register(key: usize) -> Self {
        let mut table = wait_table().lock().unwrap_or_else(|e| e.into_inner());
        let entry = table
            .entry(key)
            .or_insert_with(|| (Arc::new(WaitSlot::new()), 0));
        entry.1 += 1;
        let slot = Arc::clone(&entry.0);
        Self { key, slot }
    }
}

impl Drop for WaitRegistration {
    fn drop(&mut self) {
        let mut table = wait_table().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = table.get_mut(&self.key) {
            entry.1 = entry.1.saturating_sub(1);
            if entry.1 == 0 {
                table.remove(&self.key);
            }
        }
    }
}

/// Waits on an atomic 32-bit unsigned value (`vlc_atomic_wait`).
///
/// Puts the calling thread to sleep if `addr` currently holds `val`. The thread
/// remains asleep until woken by [`vlc_atomic_notify_one`] or
/// [`vlc_atomic_notify_all`] on the same `addr`, or spuriously.
///
/// If `*addr != val`, returns immediately without sleeping.
pub fn vlc_atomic_wait(addr: &AtomicU32, val: u32) {
    if addr.load(Ordering::SeqCst) != val {
        return;
    }

    let key = std::ptr::from_ref(addr) as usize;
    let reg = WaitRegistration::register(key);
    let mut guard = reg.slot.state.lock().unwrap_or_else(|e| e.into_inner());

    if addr.load(Ordering::SeqCst) != val {
        return;
    }

    let start_all_gen = guard.wake_all_gen;
    loop {
        guard = reg
            .slot
            .cond
            .wait(guard)
            .unwrap_or_else(|e| e.into_inner());
        if guard.wake_all_gen != start_all_gen {
            return;
        }
        if guard.pending_one > 0 {
            guard.pending_one -= 1;
            return;
        }
        if addr.load(Ordering::SeqCst) != val {
            return;
        }
    }
}

/// Waits on an atomic 32-bit unsigned value until `deadline` (`vlc_atomic_timedwait`).
///
/// Behaves like [`vlc_atomic_wait`], returning `Ok(())` if the value does not
/// match or if woken before `deadline`, and `Err(VlcError::Timeout)` if
/// `deadline` is reached while the value still equals `val`.
pub fn vlc_atomic_timedwait(addr: &AtomicU32, val: u32, deadline: VlcTick) -> VlcResult<()> {
    if addr.load(Ordering::SeqCst) != val {
        return Ok(());
    }

    let key = std::ptr::from_ref(addr) as usize;
    let reg = WaitRegistration::register(key);
    let mut guard = reg.slot.state.lock().unwrap_or_else(|e| e.into_inner());

    if addr.load(Ordering::SeqCst) != val {
        return Ok(());
    }

    let start_all_gen = guard.wake_all_gen;
    loop {
        let now = vlc_tick_now();
        if deadline <= now {
            return Err(VlcError::Timeout);
        }
        let remaining_us = u64::try_from(deadline - now).unwrap_or(u64::MAX);
        let remaining = Duration::from_micros(remaining_us);

        let (next_guard, wait_res) = reg
            .slot
            .cond
            .wait_timeout(guard, remaining)
            .unwrap_or_else(|e| e.into_inner());
        guard = next_guard;

        if guard.wake_all_gen != start_all_gen {
            return Ok(());
        }
        if guard.pending_one > 0 {
            guard.pending_one -= 1;
            return Ok(());
        }
        if addr.load(Ordering::SeqCst) != val {
            return Ok(());
        }
        if wait_res.timed_out() {
            return Err(VlcError::Timeout);
        }
    }
}

/// Relative-duration convenience wrapper around [`vlc_atomic_timedwait`].
pub fn vlc_atomic_wait_for(addr: &AtomicU32, val: u32, timeout: Duration) -> VlcResult<()> {
    let us = i64::try_from(timeout.as_micros()).unwrap_or(i64::MAX);
    let deadline = vlc_tick_now().saturating_add(us);
    vlc_atomic_timedwait(addr, val, deadline)
}

/// Wakes up at least one thread waiting on `addr` (`vlc_atomic_notify_one`).
///
/// If no threads are currently waiting on `addr`, this is a no-op.
pub fn vlc_atomic_notify_one(addr: &AtomicU32) {
    let key = std::ptr::from_ref(addr) as usize;
    let slot = {
        let table = wait_table().lock().unwrap_or_else(|e| e.into_inner());
        table.get(&key).map(|(s, _)| Arc::clone(s))
    };
    if let Some(slot) = slot {
        let mut state = slot.state.lock().unwrap_or_else(|e| e.into_inner());
        state.pending_one = state.pending_one.saturating_add(1);
        slot.cond.notify_one();
    }
}

/// Wakes up all threads waiting on `addr` (`vlc_atomic_notify_all`).
///
/// If no threads are currently waiting on `addr`, this is a no-op.
pub fn vlc_atomic_notify_all(addr: &AtomicU32) {
    let key = std::ptr::from_ref(addr) as usize;
    let slot = {
        let table = wait_table().lock().unwrap_or_else(|e| e.into_inner());
        table.get(&key).map(|(s, _)| Arc::clone(s))
    };
    if let Some(slot) = slot {
        let mut state = slot.state.lock().unwrap_or_else(|e| e.into_inner());
        state.wake_all_gen = state.wake_all_gen.wrapping_add(1);
        state.pending_one = 0;
        slot.cond.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;
    use std::thread;

    #[test]
    fn test_atomic_rc_lifecycle() {
        let rc = vlc_static_rc();
        assert_eq!(vlc_atomic_rc_get(&rc), 1);

        vlc_atomic_rc_inc(&rc);
        vlc_atomic_rc_inc(&rc);
        assert_eq!(vlc_atomic_rc_get(&rc), 3);

        assert!(!vlc_atomic_rc_dec(&rc));
        assert_eq!(vlc_atomic_rc_get(&rc), 2);
        assert!(!vlc_atomic_rc_dec(&rc));
        assert_eq!(vlc_atomic_rc_get(&rc), 1);
        assert!(vlc_atomic_rc_dec(&rc));
        assert_eq!(vlc_atomic_rc_get(&rc), 0);

        vlc_atomic_rc_init(&rc);
        assert_eq!(vlc_atomic_rc_get(&rc), 1);
    }

    #[test]
    fn test_atomic_rc_multithreaded() {
        let rc = Arc::new(VlcAtomicRc::new());
        let mut handles = Vec::new();
        for _ in 0..8 {
            let rc_clone = Arc::clone(&rc);
            handles.push(thread::spawn(move || {
                for _ in 0..250 {
                    vlc_atomic_rc_inc(&rc_clone);
                    assert!(!vlc_atomic_rc_dec(&rc_clone));
                }
            }));
        }
        for h in handles {
            h.join().expect("worker thread panicked");
        }
        assert_eq!(vlc_atomic_rc_get(&rc), 1);
        assert!(vlc_atomic_rc_dec(&rc));
    }

    #[test]
    fn test_atomic_wait_and_notify_one_and_all() {
        // Immediate return on value mismatch.
        let atom = Arc::new(AtomicU32::new(42));
        vlc_atomic_wait(&atom, 0);

        // notify_one wakes a waiting thread.
        atom.store(0, Ordering::SeqCst);
        let entered = Arc::new(AtomicBool::new(false));
        let waiter_atom = Arc::clone(&atom);
        let waiter_entered = Arc::clone(&entered);
        let handle = thread::spawn(move || {
            waiter_entered.store(true, Ordering::Release);
            vlc_atomic_wait(&waiter_atom, 0);
            assert_eq!(waiter_atom.load(Ordering::Acquire), 1);
        });

        while !entered.load(Ordering::Acquire) {
            thread::yield_now();
        }
        thread::sleep(Duration::from_millis(10));
        atom.store(1, Ordering::SeqCst);
        vlc_atomic_notify_one(&atom);
        handle.join().expect("notify_one waiter panicked");

        // notify_all wakes multiple waiting threads.
        let mut waiters = Vec::new();
        let ready_count = Arc::new(AtomicU32::new(0));
        for _ in 0..3 {
            let a = Arc::clone(&atom);
            let r = Arc::clone(&ready_count);
            waiters.push(thread::spawn(move || {
                r.fetch_add(1, Ordering::AcqRel);
                vlc_atomic_wait(&a, 1);
                assert_eq!(a.load(Ordering::Acquire), 2);
            }));
        }

        while ready_count.load(Ordering::Acquire) < 3 {
            thread::yield_now();
        }
        thread::sleep(Duration::from_millis(10));
        atom.store(2, Ordering::SeqCst);
        vlc_atomic_notify_all(&atom);
        for w in waiters {
            w.join().expect("notify_all waiter panicked");
        }
    }

    #[test]
    fn test_atomic_timedwait_timeout_and_wakeup() {
        let atom = Arc::new(AtomicU32::new(7));

        // Mismatch returns Ok(()) immediately even with an expired deadline.
        assert_eq!(vlc_atomic_timedwait(&atom, 0, VLC_TICK_INVALID), Ok(()));

        // Matching value with expired or short deadline returns Err(VlcError::Timeout).
        assert_eq!(
            vlc_atomic_timedwait(&atom, 7, VLC_TICK_INVALID),
            Err(VlcError::Timeout)
        );
        let short_deadline = vlc_tick_now() + vlc_tick_from_ms(10);
        assert_eq!(
            vlc_atomic_timedwait(&atom, 7, short_deadline),
            Err(VlcError::Timeout)
        );

        // Woken before a generous deadline returns Ok(()).
        let waiter_atom = Arc::clone(&atom);
        let entered = Arc::new(AtomicBool::new(false));
        let waiter_entered = Arc::clone(&entered);
        let handle = thread::spawn(move || {
            waiter_entered.store(true, Ordering::Release);
            let long_deadline = vlc_tick_now() + vlc_tick_from_ms(2_000);
            vlc_atomic_timedwait(&waiter_atom, 7, long_deadline)
        });

        while !entered.load(Ordering::Acquire) {
            thread::yield_now();
        }
        thread::sleep(Duration::from_millis(10));
        atom.store(8, Ordering::SeqCst);
        vlc_atomic_notify_one(&atom);
        assert_eq!(handle.join().expect("timedwait thread panicked"), Ok(()));
    }
}
