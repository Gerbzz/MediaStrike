//! Generic thread-safe FIFO queue.
//!
//! Pure-Rust port of `videolan/vlc` `src/misc/queue.c` (and its companion
//! public interface in `include/vlc_queue.h`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2020 Rémi Denis-Courmont
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GPL-2.0-or-later.

#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Internal synchronized state of a [`VlcQueue`].
struct VlcQueueInner<T> {
    entries: VecDeque<T>,
    killed: bool,
}

/// Thread-safe generic FIFO queue (`vlc_queue_t`).
///
/// Mirrors the C intrusive linked-list FIFO in `src/misc/queue.c` using owned
/// elements stored in a [`VecDeque`] protected by a [`Mutex`] and [`Condvar`].
pub struct VlcQueue<T> {
    inner: Mutex<VlcQueueInner<T>>,
    wait: Condvar,
}

impl<T> Default for VlcQueue<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> fmt::Debug for VlcQueue<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcQueue").finish_non_exhaustive()
    }
}

impl<T> VlcQueue<T> {
    /// Initializes an empty queue (`vlc_queue_Init`).
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(VlcQueueInner {
                entries: VecDeque::new(),
                killed: false,
            }),
            wait: Condvar::new(),
        }
    }

    /// Acquires the queue lock, returning a guard for unlocked operations
    /// (`vlc_queue_Lock` / `vlc_queue_Unlock`).
    pub fn lock(&self) -> VlcQueueGuard<'_, T> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        VlcQueueGuard {
            guard,
            wait: &self.wait,
        }
    }

    /// Enqueues a single entry at the back of the queue (`vlc_queue_Enqueue`).
    pub fn enqueue(&self, entry: T) {
        let mut guard = self.lock();
        guard.enqueue_unlocked(entry);
    }

    /// Enqueues a sequence of entries in order at the back of the queue,
    /// mirroring `vlc_queue_Enqueue` with a linked-list of entries.
    pub fn enqueue_all<I>(&self, entries: I)
    where
        I: IntoIterator<Item = T>,
    {
        let mut guard = self.lock();
        guard.enqueue_all_unlocked(entries);
    }

    /// Dequeues the oldest entry, waiting until at least one entry is available
    /// (`vlc_queue_Dequeue`).
    pub fn dequeue(&self) -> T {
        let mut guard = self.lock();
        while guard.is_empty() {
            guard = guard.wait();
        }
        guard
            .dequeue_unlocked()
            .expect("queue cannot be empty after wait loop")
    }

    /// Attempts to dequeue the oldest entry without waiting.
    pub fn try_dequeue(&self) -> Option<T> {
        let mut guard = self.lock();
        guard.dequeue_unlocked()
    }

    /// Dequeues the oldest entry, waiting up to `timeout` if the queue is empty.
    pub fn dequeue_timeout(&self, timeout: Duration) -> Option<T> {
        let mut guard = self.lock();
        if !guard.is_empty() {
            return guard.dequeue_unlocked();
        }

        let deadline = Instant::now() + timeout;
        while guard.is_empty() {
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            let (next_guard, timed_out) = guard.wait_timeout(deadline - now);
            guard = next_guard;
            if timed_out && guard.is_empty() {
                return None;
            }
        }
        guard.dequeue_unlocked()
    }

    /// Dequeues all currently queued entries in FIFO order (`vlc_queue_DequeueAll`).
    pub fn dequeue_all(&self) -> Vec<T> {
        let mut guard = self.lock();
        guard.dequeue_all_unlocked()
    }

    /// Marks the queue as ended (killable tombstone) and wakes waiting consumers
    /// (`vlc_queue_Kill`).
    pub fn kill(&self) {
        let mut guard = self.lock();
        guard.kill_unlocked();
    }

    /// Returns `true` if [`VlcQueue::kill`] has been called on this queue.
    pub fn is_killed(&self) -> bool {
        self.lock().is_killed()
    }

    /// Dequeues one entry from a killable queue (`vlc_queue_DequeueKillable`).
    ///
    /// Waits until an entry is available or the queue is killed. Any entries
    /// already queued before killing are still returned in FIFO order before
    /// returning `None`.
    pub fn dequeue_killable(&self) -> Option<T> {
        let mut guard = self.lock();
        while guard.is_empty() && !guard.is_killed() {
            guard = guard.wait();
        }
        guard.dequeue_unlocked()
    }

    /// Returns `true` if the queue currently contains no entries.
    pub fn is_empty(&self) -> bool {
        self.lock().is_empty()
    }

    /// Returns the number of entries currently stored in the queue.
    pub fn len(&self) -> usize {
        self.lock().len()
    }
}

/// Locked guard providing low-level queue operations (`queue_ll`).
///
/// Releasing (dropping) this guard unlocks the associated [`VlcQueue`].
pub struct VlcQueueGuard<'a, T> {
    guard: MutexGuard<'a, VlcQueueInner<T>>,
    wait: &'a Condvar,
}

impl<'a, T> VlcQueueGuard<'a, T> {
    /// Returns `true` if the locked queue has no entries (`vlc_queue_IsEmpty`).
    pub fn is_empty(&self) -> bool {
        self.guard.entries.is_empty()
    }

    /// Returns the number of entries in the locked queue.
    pub fn len(&self) -> usize {
        self.guard.entries.len()
    }

    /// Returns `true` if the queue has been marked ended (`kill`).
    pub fn is_killed(&self) -> bool {
        self.guard.killed
    }

    /// Wakes one thread waiting on the queue (`vlc_queue_Signal`).
    pub fn signal(&self) {
        self.wait.notify_one();
    }

    /// Wakes all threads waiting on the queue.
    pub fn broadcast(&self) {
        self.wait.notify_all();
    }

    /// Enqueues a single entry while holding the queue lock and signals one
    /// waiter (`vlc_queue_EnqueueUnlocked`).
    pub fn enqueue_unlocked(&mut self, entry: T) {
        self.guard.entries.push_back(entry);
        self.signal();
    }

    /// Enqueues multiple entries in order while holding the queue lock and
    /// wakes waiting consumers (`vlc_queue_EnqueueUnlocked` for a list).
    pub fn enqueue_all_unlocked<I>(&mut self, entries: I)
    where
        I: IntoIterator<Item = T>,
    {
        let mut added = 0usize;
        for entry in entries {
            self.guard.entries.push_back(entry);
            added += 1;
        }
        if added == 1 {
            self.signal();
        } else if added > 1 {
            self.broadcast();
        }
    }

    /// Dequeues the oldest entry while holding the queue lock
    /// (`vlc_queue_DequeueUnlocked`).
    pub fn dequeue_unlocked(&mut self) -> Option<T> {
        self.guard.entries.pop_front()
    }

    /// Drains and returns all entries in FIFO order while holding the queue lock
    /// (`vlc_queue_DequeueAllUnlocked`).
    pub fn dequeue_all_unlocked(&mut self) -> Vec<T> {
        self.guard.entries.drain(..).collect()
    }

    /// Marks the queue as ended while holding the lock and wakes all waiters.
    pub fn kill_unlocked(&mut self) {
        self.guard.killed = true;
        self.broadcast();
    }

    /// Atomically unlocks the queue, waits for a signal, and re-acquires the
    /// lock (`vlc_queue_Wait`).
    pub fn wait(self) -> Self {
        let wait = self.wait;
        let guard = wait.wait(self.guard).unwrap_or_else(|e| e.into_inner());
        Self { guard, wait }
    }

    /// Atomically unlocks the queue, waits for a signal or `timeout`, and
    /// re-acquires the lock, returning `(guard, timed_out)`.
    pub fn wait_timeout(self, timeout: Duration) -> (Self, bool) {
        let wait = self.wait;
        let (guard, result) = wait
            .wait_timeout(self.guard, timeout)
            .unwrap_or_else(|e| e.into_inner());
        (Self { guard, wait }, result.timed_out())
    }
}

/// Initializes a new generic queue (`vlc_queue_Init`).
pub fn vlc_queue_init<T>() -> VlcQueue<T> {
    VlcQueue::new()
}

/// Enqueues an entry onto `q` (`vlc_queue_Enqueue`).
pub fn vlc_queue_enqueue<T>(q: &VlcQueue<T>, entry: T) {
    q.enqueue(entry);
}

/// Enqueues a list of entries onto `q` (`vlc_queue_Enqueue`).
pub fn vlc_queue_enqueue_all<T, I>(q: &VlcQueue<T>, entries: I)
where
    I: IntoIterator<Item = T>,
{
    q.enqueue_all(entries);
}

/// Dequeues the oldest entry from `q`, blocking if empty (`vlc_queue_Dequeue`).
pub fn vlc_queue_dequeue<T>(q: &VlcQueue<T>) -> T {
    q.dequeue()
}

/// Dequeues all entries from `q` (`vlc_queue_DequeueAll`).
pub fn vlc_queue_dequeue_all<T>(q: &VlcQueue<T>) -> Vec<T> {
    q.dequeue_all()
}

/// Marks a killable queue ended (`vlc_queue_Kill`).
pub fn vlc_queue_kill<T>(q: &VlcQueue<T>) {
    q.kill();
}

/// Dequeues one entry from a killable queue (`vlc_queue_DequeueKillable`).
pub fn vlc_queue_dequeue_killable<T>(q: &VlcQueue<T>) -> Option<T> {
    q.dequeue_killable()
}

/// Checks whether a locked queue is empty (`vlc_queue_IsEmpty`).
pub fn vlc_queue_is_empty<T>(guard: &VlcQueueGuard<'_, T>) -> bool {
    guard.is_empty()
}

/// Enqueues an entry into a locked queue (`vlc_queue_EnqueueUnlocked`).
pub fn vlc_queue_enqueue_unlocked<T>(guard: &mut VlcQueueGuard<'_, T>, entry: T) {
    guard.enqueue_unlocked(entry);
}

/// Dequeues an entry from a locked queue (`vlc_queue_DequeueUnlocked`).
pub fn vlc_queue_dequeue_unlocked<T>(guard: &mut VlcQueueGuard<'_, T>) -> Option<T> {
    guard.dequeue_unlocked()
}

/// Dequeues all entries from a locked queue (`vlc_queue_DequeueAllUnlocked`).
pub fn vlc_queue_dequeue_all_unlocked<T>(guard: &mut VlcQueueGuard<'_, T>) -> Vec<T> {
    guard.dequeue_all_unlocked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn fifo_order_and_dequeue_all() {
        let q = vlc_queue_init::<i32>();
        assert!(q.is_empty());
        assert_eq!(q.len(), 0);

        vlc_queue_enqueue(&q, 1);
        vlc_queue_enqueue(&q, 2);
        vlc_queue_enqueue(&q, 3);
        assert_eq!(q.len(), 3);
        assert!(!q.is_empty());

        assert_eq!(q.try_dequeue(), Some(1));
        vlc_queue_enqueue_all(&q, [4, 5]);
        assert_eq!(vlc_queue_dequeue_all(&q), vec![2, 3, 4, 5]);
        assert!(q.is_empty());
        assert_eq!(q.try_dequeue(), None);
        assert!(vlc_queue_dequeue_all(&q).is_empty());
    }

    #[test]
    fn unlocked_guard_operations() {
        let q = VlcQueue::new();
        {
            let mut guard = q.lock();
            assert!(vlc_queue_is_empty(&guard));
            vlc_queue_enqueue_unlocked(&mut guard, "first");
            guard.enqueue_all_unlocked(["second", "third"]);
            assert_eq!(guard.len(), 3);
            assert_eq!(vlc_queue_dequeue_unlocked(&mut guard), Some("first"));
            assert_eq!(
                vlc_queue_dequeue_all_unlocked(&mut guard),
                vec!["second", "third"]
            );
            assert!(vlc_queue_is_empty(&guard));
        }
        assert!(q.is_empty());
    }

    #[test]
    fn killable_queue_drains_remaining_then_returns_none() {
        let q = VlcQueue::new();
        q.enqueue(10);
        q.enqueue(20);
        vlc_queue_kill(&q);
        assert!(q.is_killed());

        assert_eq!(vlc_queue_dequeue_killable(&q), Some(10));
        assert_eq!(vlc_queue_dequeue_killable(&q), Some(20));
        assert_eq!(vlc_queue_dequeue_killable(&q), None);
    }

    #[test]
    fn dequeue_timeout_behavior() {
        let q = VlcQueue::new();
        assert_eq!(q.dequeue_timeout(Duration::from_millis(1)), None);

        q.enqueue(42);
        assert_eq!(q.dequeue_timeout(Duration::ZERO), Some(42));
        assert_eq!(q.dequeue_timeout(Duration::ZERO), None);
    }

    #[test]
    fn cross_thread_producer_consumer_killable() {
        let q = VlcQueue::new();
        let mut received = Vec::new();

        thread::scope(|s| {
            s.spawn(|| {
                for i in 0..16 {
                    q.enqueue(i);
                }
                q.kill();
            });

            while let Some(v) = q.dequeue_killable() {
                received.push(v);
            }
        });

        assert_eq!(received, (0..16).collect::<Vec<_>>());
    }
}
