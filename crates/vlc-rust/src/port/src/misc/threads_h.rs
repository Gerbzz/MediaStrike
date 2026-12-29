//! Pure-Rust port of `videolan/vlc` `src/misc/threads.h`.
//!
//! Original C header:
//! - `src/misc/threads.h` — core internal threads implementation for the VideoLAN client
//! - Copyright (C) 1999, 2002 VLC authors and VideoLAN
//! - Copyright © 2007-2016 Rémi Denis-Courmont
//! - Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::fmt;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex};

/// Returns a stable, non-zero identifier unique to the calling OS thread.
///
/// Mirrors `vlc_thread_id()` in that `0` is never returned and is reserved to
/// represent an unowned [`VlcQueuedMutex`].
fn current_thread_id() -> u64 {
    static NEXT_THREAD_ID: AtomicU64 = AtomicU64::new(1);
    std::thread_local! {
        static THREAD_ID: u64 = NEXT_THREAD_ID.fetch_add(1, Ordering::Relaxed);
    }
    THREAD_ID.with(|&id| id)
}

/// A fair FIFO-ordered mutual exclusion lock (`vlc_queuedmutex_t`).
///
/// A queued mutex is a thread-safe mutual exclusion lock acquired in strict
/// FIFO ticket order:
/// - Generally slower than a standard mutex on the uncontended fast path.
/// - Cannot be combined with a condition variable.
/// - Does not implement a try-lock operation.
pub struct VlcQueuedMutex {
    /// Ticket currently permitted to hold the lock (`atomic_uint head`).
    pub head: AtomicU32,
    /// Next ticket to be issued to an arriving waiter (`atomic_uint tail`).
    pub tail: AtomicU32,
    /// Thread ID of the current lock owner, or `0` when unlocked (`atomic_ulong owner`).
    pub owner: AtomicU64,
    wait_lock: Mutex<()>,
    wait_cond: Condvar,
}

/// C-compatible type alias for [`VlcQueuedMutex`].
#[allow(non_camel_case_types)]
pub type vlc_queuedmutex_t = VlcQueuedMutex;

/// Static initializer constant matching `VLC_STATIC_QUEUEDMUTEX`.
pub const VLC_STATIC_QUEUEDMUTEX: VlcQueuedMutex = VlcQueuedMutex::new();

impl VlcQueuedMutex {
    /// Creates a new unlocked queued mutex (`VLC_STATIC_QUEUEDMUTEX`).
    pub const fn new() -> Self {
        Self {
            head: AtomicU32::new(0),
            tail: AtomicU32::new(0),
            owner: AtomicU64::new(0),
            wait_lock: Mutex::new(()),
            wait_cond: Condvar::new(),
        }
    }

    /// Initializes or resets the queued mutex state (`vlc_queuedmutex_init`).
    pub fn init(&self) {
        self.head.store(0, Ordering::Relaxed);
        self.tail.store(0, Ordering::Relaxed);
        self.owner.store(0, Ordering::Relaxed);
    }

    /// Acquires the queued mutex in strict FIFO order (`vlc_queuedmutex_lock`).
    pub fn lock(&self) {
        let ticket = self.tail.fetch_add(1, Ordering::Relaxed);
        if self.head.load(Ordering::Acquire) != ticket {
            let mut guard = self.wait_lock.lock().unwrap_or_else(|e| e.into_inner());
            while self.head.load(Ordering::Acquire) != ticket {
                guard = self.wait_cond.wait(guard).unwrap_or_else(|e| e.into_inner());
            }
        }
        self.owner.store(current_thread_id(), Ordering::Relaxed);
    }

    /// Releases the queued mutex (`vlc_queuedmutex_unlock`).
    pub fn unlock(&self) {
        self.owner.store(0, Ordering::Relaxed);
        let _guard = self.wait_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.head.fetch_add(1, Ordering::Release);
        self.wait_cond.notify_all();
    }

    /// Acquires the queued mutex and returns an RAII guard that unlocks on drop.
    #[must_use]
    pub fn lock_guard(&self) -> VlcQueuedMutexGuard<'_> {
        self.lock();
        VlcQueuedMutexGuard { mutex: self }
    }

    /// Returns `true` if the calling thread currently holds this queued mutex
    /// (`vlc_queuedmutex_held`).
    ///
    /// This check has no side effects and is intended for runtime debugging.
    pub fn held(&self) -> bool {
        current_thread_id() == self.owner.load(Ordering::Relaxed)
    }

    /// Asserts that the calling thread currently holds this queued mutex
    /// (`vlc_queuedmutex_assert`).
    #[inline]
    pub fn assert_held(&self) {
        assert!(
            self.held(),
            "vlc_queuedmutex_assert: queued mutex is not held by the calling thread"
        );
    }
}

impl Default for VlcQueuedMutex {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VlcQueuedMutex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcQueuedMutex")
            .field("head", &self.head.load(Ordering::Relaxed))
            .field("tail", &self.tail.load(Ordering::Relaxed))
            .field("owner", &self.owner.load(Ordering::Relaxed))
            .finish()
    }
}

/// RAII guard that unlocks a [`VlcQueuedMutex`] when dropped.
#[derive(Debug)]
pub struct VlcQueuedMutexGuard<'a> {
    mutex: &'a VlcQueuedMutex,
}

impl Drop for VlcQueuedMutexGuard<'_> {
    fn drop(&mut self) {
        self.mutex.unlock();
    }
}

/// Initializes a queued mutex (`vlc_queuedmutex_init`).
pub fn vlc_queuedmutex_init(m: &VlcQueuedMutex) {
    m.init();
}

/// Locks a queued mutex in strict FIFO order (`vlc_queuedmutex_lock`).
pub fn vlc_queuedmutex_lock(m: &VlcQueuedMutex) {
    m.lock();
}

/// Unlocks a queued mutex (`vlc_queuedmutex_unlock`).
pub fn vlc_queuedmutex_unlock(m: &VlcQueuedMutex) {
    m.unlock();
}

/// Checks whether a queued mutex is held by the calling thread (`vlc_queuedmutex_held`).
pub fn vlc_queuedmutex_held(m: &VlcQueuedMutex) -> bool {
    m.held()
}

/// Asserts that a queued mutex is held by the calling thread (`vlc_queuedmutex_assert`).
#[inline]
pub fn vlc_queuedmutex_assert(m: &VlcQueuedMutex) {
    m.assert_held();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn static_init_lock_unlock_and_reset() {
        let mtx: vlc_queuedmutex_t = VLC_STATIC_QUEUEDMUTEX;
        assert_eq!(mtx.head.load(Ordering::Relaxed), 0);
        assert_eq!(mtx.tail.load(Ordering::Relaxed), 0);
        assert_eq!(mtx.owner.load(Ordering::Relaxed), 0);
        assert!(!vlc_queuedmutex_held(&mtx));

        vlc_queuedmutex_lock(&mtx);
        assert!(vlc_queuedmutex_held(&mtx));
        vlc_queuedmutex_assert(&mtx);

        vlc_queuedmutex_unlock(&mtx);
        assert!(!vlc_queuedmutex_held(&mtx));
        assert_eq!(mtx.head.load(Ordering::Relaxed), 1);
        assert_eq!(mtx.tail.load(Ordering::Relaxed), 1);
        assert_eq!(mtx.owner.load(Ordering::Relaxed), 0);

        vlc_queuedmutex_init(&mtx);
        assert_eq!(mtx.head.load(Ordering::Relaxed), 0);
        assert_eq!(mtx.tail.load(Ordering::Relaxed), 0);
        assert_eq!(mtx.owner.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn held_is_thread_specific_and_guard_unlocks() {
        let mtx = Arc::new(VlcQueuedMutex::new());
        {
            let _guard = mtx.lock_guard();
            assert!(vlc_queuedmutex_held(&mtx));

            let mtx_clone = Arc::clone(&mtx);
            let other_held = std::thread::spawn(move || vlc_queuedmutex_held(&mtx_clone))
                .join()
                .expect("worker thread panicked");
            assert!(!other_held);
        }
        assert!(!vlc_queuedmutex_held(&mtx));
    }

    #[test]
    fn concurrent_fifo_mutual_exclusion() {
        const THREADS: usize = 4;
        const ITERS: usize = 25;

        let mtx = Arc::new(VlcQueuedMutex::new());
        let shared = Arc::new(AtomicUsize::new(0));
        let mut handles = Vec::with_capacity(THREADS);

        for _ in 0..THREADS {
            let m = Arc::clone(&mtx);
            let s = Arc::clone(&shared);
            handles.push(std::thread::spawn(move || {
                for _ in 0..ITERS {
                    let _guard = m.lock_guard();
                    vlc_queuedmutex_assert(&m);
                    let cur = s.load(Ordering::Relaxed);
                    s.store(cur + 1, Ordering::Relaxed);
                }
            }));
        }

        for h in handles {
            h.join().expect("worker thread panicked");
        }

        let expected = (THREADS * ITERS) as u32;
        assert_eq!(shared.load(Ordering::Relaxed), THREADS * ITERS);
        assert_eq!(mtx.head.load(Ordering::Relaxed), expected);
        assert_eq!(mtx.tail.load(Ordering::Relaxed), expected);
        assert_eq!(mtx.owner.load(Ordering::Relaxed), 0);
        assert!(!vlc_queuedmutex_held(&mtx));
    }
}
