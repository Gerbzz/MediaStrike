//! Pure-Rust port of `videolan/vlc` `src/misc/rcu.h` — Read-Copy-Update (RCU) synchronization.
//!
//! Upstream provenance:
//! - File: `src/misc/rcu.h` (and matching 2-generation semantics from `src/misc/rcu.c`)
//! - Copyright © 2021 Rémi Denis-Courmont
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)
//!
//! The Read-Copy-Update (RCU) mechanism provides lock-free, wait-free read-side
//! critical sections paired with a writer synchronization barrier
//! ([`vlc_rcu_synchronize`]) that waits for all earlier read-side critical
//! sections to complete before old RCU-protected resources are reclaimed.
//!
//! Notable properties preserved from upstream:
//! - Read-side critical sections can be nested arbitrarily deeply per thread.
//! - Writers make forward progress as long as individual read-side critical
//!   sections are finitely long.
//! - Concurrent writers are serialized internally; external mutual exclusion is
//!   only needed for writer-side data updates.

use std::cell::Cell;
use std::marker::PhantomData;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};

use crate::prelude::*;

/// Single epoch generation tracking active RCU readers and waiting writers.
struct RcuGeneration {
    readers: AtomicUsize,
    writer_waiting: AtomicBool,
    wait_mu: Mutex<()>,
    wait_cv: Condvar,
}

impl RcuGeneration {
    const fn new() -> Self {
        Self {
            readers: AtomicUsize::new(0),
            writer_waiting: AtomicBool::new(false),
            wait_mu: Mutex::new(()),
            wait_cv: Condvar::new(),
        }
    }

    fn dec_and_notify(&self) {
        let prev = self.readers.fetch_sub(1, Ordering::SeqCst);
        debug_assert!(prev > 0, "RCU generation reader count underflow");
        if prev == 1 && self.writer_waiting.load(Ordering::SeqCst) {
            let _guard = self.wait_mu.lock().unwrap_or_else(|e| e.into_inner());
            self.wait_cv.notify_all();
        }
    }

    fn wait_until_drained(&self) {
        self.writer_waiting.store(true, Ordering::SeqCst);
        if self.readers.load(Ordering::SeqCst) != 0 {
            let mut guard = self.wait_mu.lock().unwrap_or_else(|e| e.into_inner());
            while self.readers.load(Ordering::SeqCst) != 0 {
                guard = self.wait_cv.wait(guard).unwrap_or_else(|e| e.into_inner());
            }
        }
        self.writer_waiting.store(false, Ordering::Release);
    }
}

/// Two-generation Read-Copy-Update synchronization domain.
///
/// Readers register into the currently active generation without taking any
/// lock, while [`RcuDomain::synchronize`] flips the active generation under a
/// writer mutex and waits for all readers pinned to the previous generation to
/// drain.
pub struct RcuDomain {
    gens: [RcuGeneration; 2],
    active_gen: AtomicUsize,
    writer_lock: Mutex<()>,
}

impl Default for RcuDomain {
    fn default() -> Self {
        Self::new()
    }
}

impl RcuDomain {
    /// Creates a new two-generation RCU synchronization domain.
    pub const fn new() -> Self {
        Self {
            gens: [RcuGeneration::new(), RcuGeneration::new()],
            active_gen: AtomicUsize::new(0),
            writer_lock: Mutex::new(()),
        }
    }

    /// Returns the currently active generation index (`0` or `1`).
    #[must_use]
    pub fn active_generation(&self) -> usize {
        self.active_gen.load(Ordering::Acquire) & 1
    }

    /// Returns the total number of active outermost reader registrations
    /// across both generations.
    #[must_use]
    pub fn total_readers(&self) -> usize {
        self.gens[0].readers.load(Ordering::Acquire) + self.gens[1].readers.load(Ordering::Acquire)
    }

    /// Enters a reader registration in the active generation and returns its index.
    pub fn enter_reader(&self) -> usize {
        loop {
            let idx = self.active_gen.load(Ordering::Acquire) & 1;
            self.gens[idx].readers.fetch_add(1, Ordering::SeqCst);
            if (self.active_gen.load(Ordering::SeqCst) & 1) == idx {
                return idx;
            }
            // Generation flipped concurrently; back out and retry in the new epoch.
            self.gens[idx].dec_and_notify();
        }
    }

    /// Exits a previously registered reader generation index.
    pub fn exit_reader(&self, gen_idx: usize) {
        self.gens[gen_idx & 1].dec_and_notify();
    }

    /// Waits for all readers in the current generation to finish before returning.
    pub fn synchronize(&self) {
        let _writer = self.writer_lock.lock().unwrap_or_else(|e| e.into_inner());
        let old_idx = self.active_gen.load(Ordering::Relaxed) & 1;
        let new_idx = old_idx ^ 1;
        self.active_gen.store(new_idx, Ordering::SeqCst);
        self.gens[old_idx].wait_until_drained();
    }
}

/// Global VLC RCU domain powering `vlc_rcu_*` functions.
static GLOBAL_RCU: RcuDomain = RcuDomain::new();

/// Per-thread RCU nesting and pinned generation state.
struct RcuThreadState {
    generation: Cell<Option<usize>>,
    recursion: Cell<usize>,
}

impl RcuThreadState {
    const fn new() -> Self {
        Self {
            generation: Cell::new(None),
            recursion: Cell::new(0),
        }
    }
}

impl Drop for RcuThreadState {
    fn drop(&mut self) {
        if let Some(gen_idx) = self.generation.take() {
            if self.recursion.get() > 0 {
                self.recursion.set(0);
                GLOBAL_RCU.exit_reader(gen_idx);
            }
        }
    }
}

thread_local! {
    static CURRENT_THREAD: RcuThreadState = const { RcuThreadState::new() };
}

/// Begins a read-side RCU critical section (`vlc_rcu_read_lock`).
///
/// For the duration of the critical section, RCU-protected data is guaranteed
/// to remain valid, although it might be slightly stale.
///
/// Read-side RCU critical sections may be nested; each call must be paired with
/// a matching [`vlc_rcu_read_unlock`] on the same thread.
pub fn vlc_rcu_read_lock() {
    CURRENT_THREAD.with(|state| {
        let rec = state.recursion.get();
        if rec > 0 {
            state.recursion.set(rec + 1);
            return;
        }
        debug_assert!(state.generation.get().is_none());
        let gen_idx = GLOBAL_RCU.enter_reader();
        state.generation.set(Some(gen_idx));
        state.recursion.set(1);
    });
}

/// Ends a read-side RCU critical section (`vlc_rcu_read_unlock`).
///
/// In the case of nested critical sections, this decrements the nesting depth;
/// the calling thread leaves the read-side critical section once the number of
/// `vlc_rcu_read_unlock` calls matches [`vlc_rcu_read_lock`].
///
/// # Panics
/// Panics if the calling thread is not currently inside an RCU read-side
/// critical section.
pub fn vlc_rcu_read_unlock() {
    CURRENT_THREAD.with(|state| {
        let rec = state.recursion.get();
        assert!(
            rec > 0,
            "vlc_rcu_read_unlock() called without matching vlc_rcu_read_lock()"
        );
        if rec > 1 {
            state.recursion.set(rec - 1);
            return;
        }
        state.recursion.set(0);
        let gen_idx = state
            .generation
            .take()
            .expect("RCU thread state missing generation while recursion == 1");
        GLOBAL_RCU.exit_reader(gen_idx);
    });
}

/// Checks if the calling thread is inside a read-side RCU critical section (`vlc_rcu_read_held`).
///
/// Has no side effects and is primarily intended for assertions and debugging.
#[must_use]
pub fn vlc_rcu_read_held() -> bool {
    CURRENT_THREAD.with(|state| state.recursion.get() > 0)
}

/// Returns the current thread's RCU read-side nesting depth (`0` when not held).
#[must_use]
pub fn vlc_rcu_read_depth() -> usize {
    CURRENT_THREAD.with(|state| state.recursion.get())
}

/// Fallible counterpart to [`vlc_rcu_synchronize`].
///
/// Returns `Err(VlcError::InvalidArg(_))` if the calling thread currently holds
/// an RCU read-side lock (which would otherwise self-deadlock).
pub fn vlc_rcu_try_synchronize() -> VlcResult<()> {
    if vlc_rcu_read_held() {
        return Err(VlcError::InvalidArg(
            "cannot synchronize RCU while holding a read-side critical section".to_string(),
        ));
    }
    GLOBAL_RCU.synchronize();
    Ok(())
}

/// Waits for completion of all earlier read-side RCU critical sections (`vlc_rcu_synchronize`).
///
/// Once this returns, resources associated with earlier values of any
/// RCU-protected atomic object may be safely released.
///
/// # Panics
/// Panics if the calling thread is currently inside a read-side RCU critical
/// section (`vlc_rcu_read_held() == true`), as waiting for itself would deadlock.
pub fn vlc_rcu_synchronize() {
    assert!(
        !vlc_rcu_read_held(),
        "vlc_rcu_synchronize() cannot be called while holding an RCU read lock"
    );
    GLOBAL_RCU.synchronize();
}

/// RAII guard for a read-side RCU critical section on the current thread.
///
/// Automatically invokes [`vlc_rcu_read_lock`] on creation and
/// [`vlc_rcu_read_unlock`] on drop. Marked `!Send` and `!Sync` because RCU
/// read-side critical sections are thread-affine.
#[must_use = "dropping the RcuReadGuard immediately ends the RCU critical section"]
pub struct RcuReadGuard {
    _not_send_sync: PhantomData<*const ()>,
}

impl RcuReadGuard {
    /// Enters an RCU read-side critical section and returns an RAII guard.
    pub fn new() -> Self {
        vlc_rcu_read_lock();
        Self {
            _not_send_sync: PhantomData,
        }
    }
}

impl Default for RcuReadGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for RcuReadGuard {
    fn drop(&mut self) {
        vlc_rcu_read_unlock();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::time::Duration;

    #[test]
    fn read_lock_nesting_and_held_state() {
        assert!(!vlc_rcu_read_held());
        assert_eq!(vlc_rcu_read_depth(), 0);

        vlc_rcu_read_lock();
        assert!(vlc_rcu_read_held());
        assert_eq!(vlc_rcu_read_depth(), 1);

        vlc_rcu_read_lock();
        assert!(vlc_rcu_read_held());
        assert_eq!(vlc_rcu_read_depth(), 2);

        vlc_rcu_read_unlock();
        assert!(vlc_rcu_read_held());
        assert_eq!(vlc_rcu_read_depth(), 1);

        vlc_rcu_read_unlock();
        assert!(!vlc_rcu_read_held());
        assert_eq!(vlc_rcu_read_depth(), 0);
    }

    #[test]
    fn read_guard_raii_and_try_synchronize_error() {
        assert!(!vlc_rcu_read_held());
        {
            let _outer = RcuReadGuard::new();
            assert!(vlc_rcu_read_held());
            assert_eq!(vlc_rcu_read_depth(), 1);

            let err = vlc_rcu_try_synchronize().unwrap_err();
            assert!(matches!(err, VlcError::InvalidArg(_)));

            {
                let _inner = RcuReadGuard::new();
                assert_eq!(vlc_rcu_read_depth(), 2);
            }
            assert!(vlc_rcu_read_held());
            assert_eq!(vlc_rcu_read_depth(), 1);
        }
        assert!(!vlc_rcu_read_held());
        assert!(vlc_rcu_try_synchronize().is_ok());
    }

    #[test]
    #[should_panic(expected = "vlc_rcu_read_unlock() called without matching vlc_rcu_read_lock()")]
    fn unlock_without_lock_panics() {
        assert!(!vlc_rcu_read_held());
        vlc_rcu_read_unlock();
    }

    #[test]
    fn domain_generation_flip_and_cross_thread_synchronize() {
        let domain = RcuDomain::new();
        assert_eq!(domain.active_generation(), 0);
        assert_eq!(domain.total_readers(), 0);

        domain.synchronize();
        assert_eq!(domain.active_generation(), 1);
        domain.synchronize();
        assert_eq!(domain.active_generation(), 0);

        let shared = AtomicUsize::new(1);
        let reader_entered = AtomicBool::new(false);
        let reader_exited = AtomicBool::new(false);

        std::thread::scope(|s| {
            s.spawn(|| {
                let gen_idx = domain.enter_reader();
                assert_eq!(shared.load(Ordering::Acquire), 1);
                reader_entered.store(true, Ordering::Release);
                std::thread::sleep(Duration::from_millis(1));
                reader_exited.store(true, Ordering::Release);
                domain.exit_reader(gen_idx);
            });

            while !reader_entered.load(Ordering::Acquire) {
                std::thread::yield_now();
            }
            shared.store(2, Ordering::Release);
            domain.synchronize();
            assert!(reader_exited.load(Ordering::Acquire));
            assert_eq!(domain.total_readers(), 0);
        });

        vlc_rcu_synchronize();
    }
}
