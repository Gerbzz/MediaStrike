//! Pure-Rust port of `videolan/vlc` `src/misc/rcu.c` (and `src/misc/rcu.h`).
//!
//! Read-Copy-Update (RCU) synchronization primitives.
//!
//! Upstream provenance:
//! - File: `src/misc/rcu.c`
//! - Copyright © 2021 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::cell::Cell;
use std::marker::PhantomData;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};

#[allow(unused_imports)]
use crate::prelude::*;

/// Single RCU epoch/generation tracking active readers and a waiting writer.
struct VlcRcuGeneration {
    readers: AtomicUsize,
    writer: AtomicU32,
    wait_lock: Mutex<()>,
    wait_cv: Condvar,
}

impl VlcRcuGeneration {
    const fn new() -> Self {
        Self {
            readers: AtomicUsize::new(0),
            writer: AtomicU32::new(0),
            wait_lock: Mutex::new(()),
            wait_cv: Condvar::new(),
        }
    }
}

/// Global two-generation RCU state matching `gens[2]`, `generation`, and `writer_lock`.
struct VlcRcuState {
    gens: [VlcRcuGeneration; 2],
    generation: AtomicUsize,
    writer_lock: Mutex<()>,
}

impl VlcRcuState {
    const fn new() -> Self {
        Self {
            gens: [VlcRcuGeneration::new(), VlcRcuGeneration::new()],
            generation: AtomicUsize::new(0),
            writer_lock: Mutex::new(()),
        }
    }
}

static RCU: VlcRcuState = VlcRcuState::new();

/// Per-thread RCU reader state (`struct vlc_rcu_thread`).
#[derive(Copy, Clone, Debug, Default)]
struct VlcRcuThread {
    generation: Option<usize>,
    recursion: usize,
}

thread_local! {
    static CURRENT: Cell<VlcRcuThread> = const {
        Cell::new(VlcRcuThread {
            generation: None,
            recursion: 0,
        })
    };
}

/// Checks if the calling thread is currently inside a read-side RCU critical section.
///
/// Mirrors `vlc_rcu_read_held`.
#[must_use]
pub fn vlc_rcu_read_held() -> bool {
    CURRENT.with(|cell| cell.get().recursion > 0)
}

/// Begins a read-side RCU critical section.
///
/// Read-side critical sections may be nested; the calling thread remains in
/// the critical section until an equal number of [`vlc_rcu_read_unlock`] calls
/// have completed.
///
/// Mirrors `vlc_rcu_read_lock`.
pub fn vlc_rcu_read_lock() {
    CURRENT.with(|cell| {
        let mut me = cell.get();
        let prev = me.recursion;
        me.recursion = prev
            .checked_add(1)
            .expect("RCU read-side recursion count overflow");

        if prev > 0 {
            // Nested critical section: nothing more to do.
            cell.set(me);
            return;
        }

        assert!(
            me.generation.is_none(),
            "RCU thread generation must be None when entering outermost read lock"
        );

        loop {
            let gen_idx = RCU.generation.load(Ordering::Acquire);
            RCU.gens[gen_idx].readers.fetch_add(1, Ordering::SeqCst);

            // Confirm the active generation did not advance before our reader count
            // became visible to a synchronizing writer.
            if RCU.generation.load(Ordering::SeqCst) == gen_idx {
                me.generation = Some(gen_idx);
                cell.set(me);
                return;
            }

            // Undo speculative registration on the retired generation and retry.
            let generation = &RCU.gens[gen_idx];
            let readers = generation.readers.fetch_sub(1, Ordering::SeqCst);
            if readers == 1 && generation.writer.swap(0, Ordering::Release) != 0 {
                let _guard = generation
                    .wait_lock
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                generation.wait_cv.notify_one();
            }
        }
    });
}

/// Ends a read-side RCU critical section.
///
/// Panics if the calling thread is not currently inside a read-side critical
/// section (`vlc_rcu_read_held()` is `false`).
///
/// Mirrors `vlc_rcu_read_unlock`.
pub fn vlc_rcu_read_unlock() {
    let gen_idx = CURRENT.with(|cell| {
        let mut me = cell.get();
        assert!(
            me.recursion > 0,
            "vlc_rcu_read_unlock called without a matching vlc_rcu_read_lock"
        );

        me.recursion -= 1;
        if me.recursion > 0 {
            // Nested critical section still held: nothing more to do.
            cell.set(me);
            return None;
        }

        let idx = me
            .generation
            .take()
            .expect("RCU thread missing generation on outermost unlock");
        cell.set(me);
        Some(idx)
    });

    let Some(gen_idx) = gen_idx else {
        return;
    };

    let generation = &RCU.gens[gen_idx];
    let readers = generation.readers.fetch_sub(1, Ordering::SeqCst);
    if readers == 0 {
        unreachable!("RCU generation reader count underflow");
    }
    if readers > 1 {
        // Other reader threads remain in this generation.
        return;
    }

    if generation.writer.swap(0, Ordering::Release) != 0 {
        // Last reader wakes up the waiting writer.
        let _guard = generation
            .wait_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        generation.wait_cv.notify_one();
    }
}

/// Waits for completion of all earlier read-side RCU critical sections.
///
/// Once this returns, resources associated with earlier RCU-protected values
/// may be safely reclaimed. Panics if called while the current thread holds
/// an RCU read lock (a thread cannot wait on itself).
///
/// Mirrors `vlc_rcu_synchronize`.
pub fn vlc_rcu_synchronize() {
    assert!(
        !vlc_rcu_read_held(),
        "vlc_rcu_synchronize cannot be called while holding RCU read lock"
    );

    let _writer_guard = RCU.writer_lock.lock().unwrap_or_else(|e| e.into_inner());

    // Start a new generation for (and synchronize with) future readers.
    let idx = RCU.generation.load(Ordering::Relaxed);
    let next_idx = (idx + 1) % RCU.gens.len();
    RCU.generation.store(next_idx, Ordering::SeqCst);

    let generation = &RCU.gens[idx];

    // Let old-generation readers know that a writer is waiting for them.
    generation.writer.swap(1, Ordering::SeqCst);

    while generation.readers.load(Ordering::SeqCst) > 0 {
        let wait_guard = generation
            .wait_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if generation.writer.load(Ordering::SeqCst) == 1
            && generation.readers.load(Ordering::SeqCst) > 0
        {
            let _after_wait = generation
                .wait_cv
                .wait(wait_guard)
                .unwrap_or_else(|e| e.into_inner());
        }
    }

    generation.writer.store(0, Ordering::Relaxed);
}

/// RAII guard for a read-side RCU critical section on the current thread.
///
/// Calls [`vlc_rcu_read_lock`] on creation and [`vlc_rcu_read_unlock`] on drop.
/// This type is `!Send` and `!Sync` because RCU read locks are bound to the
/// calling thread.
#[derive(Debug)]
pub struct VlcRcuReadGuard {
    _not_send_sync: PhantomData<*const ()>,
}

impl VlcRcuReadGuard {
    /// Enters a read-side RCU critical section and returns its RAII guard.
    #[must_use]
    pub fn new() -> Self {
        vlc_rcu_read_lock();
        Self {
            _not_send_sync: PhantomData,
        }
    }
}

impl Default for VlcRcuReadGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for VlcRcuReadGuard {
    fn drop(&mut self) {
        vlc_rcu_read_unlock();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc;
    use std::thread;

    #[test]
    fn read_lock_held_and_nested_recursion() {
        assert!(!vlc_rcu_read_held());

        vlc_rcu_read_lock();
        assert!(vlc_rcu_read_held());

        vlc_rcu_read_lock();
        assert!(vlc_rcu_read_held());

        vlc_rcu_read_unlock();
        assert!(vlc_rcu_read_held());

        vlc_rcu_read_unlock();
        assert!(!vlc_rcu_read_held());
    }

    #[test]
    fn raii_guard_handles_nesting() {
        assert!(!vlc_rcu_read_held());
        {
            let _outer = VlcRcuReadGuard::new();
            assert!(vlc_rcu_read_held());
            {
                let _inner = VlcRcuReadGuard::new();
                assert!(vlc_rcu_read_held());
            }
            assert!(vlc_rcu_read_held());
        }
        assert!(!vlc_rcu_read_held());
    }

    #[test]
    fn synchronize_advances_generation_without_blocking() {
        assert!(!vlc_rcu_read_held());
        vlc_rcu_synchronize();
        vlc_rcu_synchronize();
        assert!(!vlc_rcu_read_held());
    }

    #[test]
    fn synchronize_waits_for_active_reader_thread() {
        let published = Arc::new(AtomicUsize::new(1));
        let reader_done = Arc::new(AtomicBool::new(false));
        let (entered_tx, entered_rx) = mpsc::channel();

        let published_reader = Arc::clone(&published);
        let done_reader = Arc::clone(&reader_done);

        let handle = thread::spawn(move || {
            let _guard = VlcRcuReadGuard::new();
            assert!(vlc_rcu_read_held());
            let seen = published_reader.load(Ordering::Acquire);
            entered_tx.send(()).expect("signal reader entry");

            thread::yield_now();
            done_reader.store(true, Ordering::Release);
            seen
        });

        entered_rx.recv().expect("wait for reader entry");
        published.store(2, Ordering::Release);
        vlc_rcu_synchronize();

        assert!(
            reader_done.load(Ordering::Acquire),
            "vlc_rcu_synchronize returned before active reader unlocked"
        );

        let seen = handle.join().expect("join reader thread");
        assert_eq!(seen, 1);
    }

    #[test]
    #[should_panic(expected = "cannot be called while holding RCU read lock")]
    fn synchronize_while_read_held_panics() {
        let _guard = VlcRcuReadGuard::new();
        vlc_rcu_synchronize();
    }
}
