//! Pure-Rust port of `videolan/vlc` `include/vlc_queue.h` (generic thread-safe FIFO queues).
//!
//! Upstream source: `include/vlc_queue.h` (with runtime semantics from `src/misc/queue.c`)
//! Copyright (C) 2020 Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), preserving upstream VideoLAN VLC provenance.

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard};

use crate::prelude::*;

/// End-of-stream / tombstone flag used with killable queue operations
/// (`vlc_queue_Kill`, `vlc_queue_DequeueKillable`).
pub type VlcQueueTombstone = AtomicBool;

/// Thread-safe FIFO queue (`vlc_queue_t`).
///
/// In C (`include/vlc_queue.h`), entries are linked intrusively via a pointer
/// located at `next_offset` within each entry struct. In safe Rust, entries of
/// type `T` are stored directly in a mutex-protected `VecDeque<T>` paired with
/// a `Condvar`, while preserving `next_offset` metadata and the full locked,
/// unlocked, blocking, batch, and killable queue APIs.
pub struct VlcQueue<T> {
    lock: Mutex<VecDeque<T>>,
    wait: Condvar,
    next_offset: isize,
}

/// Alias matching the upstream C type name `vlc_queue_t`.
pub type vlc_queue_t<T> = VlcQueue<T>;

impl<T> Default for VlcQueue<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: fmt::Debug> fmt::Debug for VlcQueue<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = f.debug_struct("VlcQueue");
        s.field("next_offset", &self.next_offset);
        match self.lock.try_lock() {
            Ok(guard) => s.field("len", &guard.len()).field("entries", &*guard),
            Err(_) => s.field("locked", &true),
        };
        s.finish()
    }
}

impl<T> VlcQueue<T> {
    /// Creates a new empty thread-safe queue with `next_offset = 0`.
    pub fn new() -> Self {
        Self::with_next_offset(0)
    }

    /// Creates a new empty thread-safe queue recording `next_offset` for API parity.
    pub fn with_next_offset(next_offset: isize) -> Self {
        Self {
            lock: Mutex::new(VecDeque::new()),
            wait: Condvar::new(),
            next_offset,
        }
    }

    /// Re-initializes the queue to empty with the given `next_offset`
    /// (mirrors `vlc_queue_Init`).
    pub fn init(&mut self, next_offset: isize) {
        let guard = match self.lock.get_mut() {
            Ok(q) => q,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.clear();
        self.next_offset = next_offset;
    }

    /// Returns the recorded `next_offset` value.
    pub const fn next_offset(&self) -> isize {
        self.next_offset
    }

    /// Locks the queue and returns an RAII guard for low-level unlocked operations
    /// (mirrors `vlc_queue_Lock`).
    ///
    /// Dropping the returned guard releases the lock (mirrors `vlc_queue_Unlock`).
    pub fn lock(&self) -> VlcQueueGuard<'_, T> {
        let guard = match self.lock.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        VlcQueueGuard {
            queue: self,
            guard: Some(guard),
        }
    }

    /// Wakes one thread waiting for a queue entry (mirrors `vlc_queue_Signal`).
    pub fn signal(&self) {
        self.wait.notify_one();
    }

    /// Wakes all threads waiting on this queue.
    pub fn broadcast(&self) {
        self.wait.notify_all();
    }

    /// Enqueues a single entry at the back of the queue and signals a waiter
    /// (mirrors `vlc_queue_Enqueue`).
    pub fn enqueue(&self, entry: T) {
        let mut guard = self.lock();
        guard.enqueue_unlocked(entry);
    }

    /// Enqueues an optional entry; `None` is a no-op, mirroring `vlc_queue_Enqueue(q, NULL)`.
    pub fn enqueue_opt(&self, entry: Option<T>) {
        if let Some(item) = entry {
            self.enqueue(item);
        }
    }

    /// Enqueues a list of entries atomically in order, matching VLC's support for
    /// enqueueing a linked list of entries in a single `vlc_queue_Enqueue` call.
    pub fn enqueue_list<I>(&self, entries: I)
    where
        I: IntoIterator<Item = T>,
    {
        let mut guard = self.lock();
        guard.enqueue_list_unlocked(entries);
    }

    /// Dequeues the oldest entry, blocking while the queue is empty
    /// (mirrors `vlc_queue_Dequeue`).
    pub fn dequeue(&self) -> T {
        let mut guard = self.lock();
        while guard.is_empty() {
            guard.wait();
        }
        guard
            .dequeue_unlocked()
            .expect("queue checked non-empty under lock")
    }

    /// Attempts to dequeue the oldest entry without waiting.
    pub fn try_dequeue(&self) -> Option<T> {
        let mut guard = self.lock();
        guard.dequeue_unlocked()
    }

    /// Dequeues all currently queued entries in FIFO order without blocking
    /// (mirrors `vlc_queue_DequeueAll`).
    pub fn dequeue_all(&self) -> Vec<T> {
        let mut guard = self.lock();
        guard.dequeue_all_unlocked()
    }

    /// Checks whether the queue is currently empty.
    pub fn is_empty(&self) -> bool {
        let guard = self.lock();
        guard.is_empty()
    }

    /// Marks a killable queue as ended and wakes waiting consumers
    /// (mirrors `vlc_queue_Kill`).
    pub fn kill(&self, tombstone: &AtomicBool) {
        let _guard = self.lock();
        tombstone.store(true, Ordering::SeqCst);
        self.broadcast();
    }

    /// Dequeues one entry from a killable queue, waiting until either an entry
    /// becomes available or `tombstone` is set (mirrors `vlc_queue_DequeueKillable`).
    ///
    /// Returns `None` only when the queue is empty and `tombstone` is `true`.
    pub fn dequeue_killable(&self, tombstone: &AtomicBool) -> Option<T> {
        let mut guard = self.lock();
        while guard.is_empty() && !tombstone.load(Ordering::SeqCst) {
            guard.wait();
        }
        guard.dequeue_unlocked()
    }
}

/// RAII lock guard providing low-level unlocked access to a [`VlcQueue`]
/// (mirrors the `queue_ll` group in `include/vlc_queue.h`).
pub struct VlcQueueGuard<'a, T> {
    queue: &'a VlcQueue<T>,
    guard: Option<MutexGuard<'a, VecDeque<T>>>,
}

impl<T: fmt::Debug> fmt::Debug for VlcQueueGuard<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcQueueGuard")
            .field("entries", &self.guard)
            .finish()
    }
}

impl<T> VlcQueueGuard<'_, T> {
    fn inner(&self) -> &VecDeque<T> {
        self.guard.as_ref().expect("VlcQueueGuard lock already released")
    }

    fn inner_mut(&mut self) -> &mut VecDeque<T> {
        self.guard.as_mut().expect("VlcQueueGuard lock already released")
    }

    /// Checks whether the locked queue is empty (mirrors `vlc_queue_IsEmpty`).
    pub fn is_empty(&self) -> bool {
        self.inner().is_empty()
    }

    /// Returns the number of entries currently in the locked queue.
    pub fn len(&self) -> usize {
        self.inner().len()
    }

    /// Wakes one thread waiting for a queue entry (mirrors `vlc_queue_Signal`).
    pub fn signal(&self) {
        self.queue.signal();
    }

    /// Wakes all threads waiting on the queue.
    pub fn broadcast(&self) {
        self.queue.broadcast();
    }

    /// Atomically releases the queue lock, sleeps until signaled, and re-acquires
    /// the queue lock (mirrors `vlc_queue_Wait`).
    pub fn wait(&mut self) {
        let guard = self.guard.take().expect("VlcQueueGuard lock already released");
        let next_guard = match self.queue.wait.wait(guard) {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        self.guard = Some(next_guard);
    }

    /// Enqueues an entry without taking the lock again and signals a waiter
    /// (mirrors `vlc_queue_EnqueueUnlocked`).
    pub fn enqueue_unlocked(&mut self, entry: T) {
        self.inner_mut().push_back(entry);
        self.queue.signal();
    }

    /// Enqueues an optional entry without taking the lock again; `None` is a no-op.
    pub fn enqueue_opt_unlocked(&mut self, entry: Option<T>) {
        if let Some(item) = entry {
            self.enqueue_unlocked(item);
        }
    }

    /// Enqueues an iterator of entries without taking the lock again and wakes
    /// waiting consumers if at least one item was added.
    pub fn enqueue_list_unlocked<I>(&mut self, entries: I)
    where
        I: IntoIterator<Item = T>,
    {
        let inner = self.inner_mut();
        let before = inner.len();
        inner.extend(entries);
        let added = inner.len() - before;
        if added == 1 {
            self.queue.signal();
        } else if added > 1 {
            self.queue.broadcast();
        }
    }

    /// Dequeues the oldest entry without taking the lock again
    /// (mirrors `vlc_queue_DequeueUnlocked`).
    pub fn dequeue_unlocked(&mut self) -> Option<T> {
        self.inner_mut().pop_front()
    }

    /// Dequeues all entries in FIFO order without taking the lock again
    /// (mirrors `vlc_queue_DequeueAllUnlocked`).
    pub fn dequeue_all_unlocked(&mut self) -> Vec<T> {
        self.inner_mut().drain(..).collect()
    }
}

/// Initializes a queue (mirrors `vlc_queue_Init`).
pub fn vlc_queue_Init<T>(queue: &mut VlcQueue<T>, next_offset: isize) {
    queue.init(next_offset);
}

/// Locks a queue and returns its RAII lock guard (mirrors `vlc_queue_Lock`).
pub fn vlc_queue_Lock<T>(q: &VlcQueue<T>) -> VlcQueueGuard<'_, T> {
    q.lock()
}

/// Unlocks a queue by dropping its lock guard (mirrors `vlc_queue_Unlock`).
pub fn vlc_queue_Unlock<T>(guard: VlcQueueGuard<'_, T>) {
    drop(guard);
}

/// Wakes one thread waiting for a queue entry (mirrors `vlc_queue_Signal`).
pub fn vlc_queue_Signal<T>(q: &VlcQueue<T>) {
    q.signal();
}

/// Waits for a queue entry while holding the queue lock (mirrors `vlc_queue_Wait`).
pub fn vlc_queue_Wait<T>(guard: &mut VlcQueueGuard<'_, T>) {
    guard.wait();
}

/// Queues an entry without locking (mirrors `vlc_queue_EnqueueUnlocked`).
/// Passing `None` has no effect.
pub fn vlc_queue_EnqueueUnlocked<T>(guard: &mut VlcQueueGuard<'_, T>, entry: Option<T>) {
    guard.enqueue_opt_unlocked(entry);
}

/// Dequeues the oldest entry without locking (mirrors `vlc_queue_DequeueUnlocked`).
#[must_use]
pub fn vlc_queue_DequeueUnlocked<T>(guard: &mut VlcQueueGuard<'_, T>) -> Option<T> {
    guard.dequeue_unlocked()
}

/// Dequeues all entries without locking (mirrors `vlc_queue_DequeueAllUnlocked`).
#[must_use]
pub fn vlc_queue_DequeueAllUnlocked<T>(guard: &mut VlcQueueGuard<'_, T>) -> Vec<T> {
    guard.dequeue_all_unlocked()
}

/// Checks whether a locked queue is empty (mirrors `vlc_queue_IsEmpty`).
#[must_use]
pub fn vlc_queue_IsEmpty<T>(guard: &VlcQueueGuard<'_, T>) -> bool {
    guard.is_empty()
}

/// Queues an entry in a thread-safe queue (mirrors `vlc_queue_Enqueue`).
/// Passing `None` has no effect.
pub fn vlc_queue_Enqueue<T>(q: &VlcQueue<T>, entry: Option<T>) {
    q.enqueue_opt(entry);
}

/// Dequeues the oldest entry, waiting until at least one entry is available
/// (mirrors `vlc_queue_Dequeue`).
#[must_use]
pub fn vlc_queue_Dequeue<T>(q: &VlcQueue<T>) -> T {
    q.dequeue()
}

/// Dequeues all entries in FIFO order without blocking (mirrors `vlc_queue_DequeueAll`).
#[must_use]
pub fn vlc_queue_DequeueAll<T>(q: &VlcQueue<T>) -> Vec<T> {
    q.dequeue_all()
}

/// Marks a killable queue ended and wakes waiting threads (mirrors `vlc_queue_Kill`).
pub fn vlc_queue_Kill<T>(q: &VlcQueue<T>, tombstone: &AtomicBool) {
    q.kill(tombstone);
}

/// Dequeues one entry from a killable queue, returning `None` if empty and ended
/// (mirrors `vlc_queue_DequeueKillable`).
#[must_use]
pub fn vlc_queue_DequeueKillable<T>(q: &VlcQueue<T>, tombstone: &AtomicBool) -> Option<T> {
    q.dequeue_killable(tombstone)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn fifo_enqueue_dequeue_all_and_init() {
        let mut q = VlcQueue::new();
        vlc_queue_Init(&mut q, 16);
        assert_eq!(q.next_offset(), 16);
        assert!(q.is_empty());

        // Passing None is a no-op, matching C NULL semantics.
        vlc_queue_Enqueue(&q, None);
        assert!(q.is_empty());

        vlc_queue_Enqueue(&q, Some(10));
        vlc_queue_Enqueue(&q, Some(20));
        vlc_queue_Enqueue(&q, Some(30));

        let drained = vlc_queue_DequeueAll(&q);
        assert_eq!(drained, vec![10, 20, 30]);
        assert!(q.is_empty());
        assert!(vlc_queue_DequeueAll(&q).is_empty());
    }

    #[test]
    fn unlocked_low_level_wait_and_signal() {
        let q = Arc::new(VlcQueue::<i32>::new());
        let q_prod = Arc::clone(&q);

        let producer = thread::spawn(move || {
            let mut guard = vlc_queue_Lock(&q_prod);
            vlc_queue_EnqueueUnlocked(&mut guard, Some(42));
            vlc_queue_EnqueueUnlocked(&mut guard, Some(99));
            vlc_queue_Unlock(guard);
        });

        let mut guard = vlc_queue_Lock(&q);
        while vlc_queue_IsEmpty(&guard) {
            vlc_queue_Wait(&mut guard);
        }
        let first = vlc_queue_DequeueUnlocked(&mut guard);
        vlc_queue_Unlock(guard);

        producer.join().expect("producer thread panicked");
        assert_eq!(first, Some(42));

        let mut guard = vlc_queue_Lock(&q);
        let rest = vlc_queue_DequeueAllUnlocked(&mut guard);
        assert!(vlc_queue_IsEmpty(&guard));
        vlc_queue_Unlock(guard);
        assert_eq!(rest, vec![99]);
    }

    #[test]
    fn killable_queue_drains_items_then_terminates() {
        let q = Arc::new(VlcQueue::<&'static str>::new());
        let tombstone = Arc::new(VlcQueueTombstone::new(false));

        vlc_queue_Enqueue(&q, Some("first"));
        vlc_queue_Enqueue(&q, Some("second"));
        vlc_queue_Kill(&q, &tombstone);

        // Existing entries must still be drained FIFO before returning None.
        assert_eq!(vlc_queue_DequeueKillable(&q, &tombstone), Some("first"));
        assert_eq!(vlc_queue_DequeueKillable(&q, &tombstone), Some("second"));
        assert_eq!(vlc_queue_DequeueKillable(&q, &tombstone), None);

        // Reset tombstone and verify a blocked consumer wakes on Kill.
        let tombstone2 = Arc::new(VlcQueueTombstone::new(false));
        let q_cons = Arc::clone(&q);
        let t_cons = Arc::clone(&tombstone2);
        let consumer = thread::spawn(move || vlc_queue_DequeueKillable(&q_cons, &t_cons));

        vlc_queue_Kill(&q, &tombstone2);
        assert_eq!(consumer.join().expect("consumer panicked"), None);
    }

    #[test]
    fn blocking_dequeue_with_vlc_frames() {
        let q = Arc::new(VlcQueue::<VlcFrame>::new());
        let q_prod = Arc::clone(&q);

        let producer = thread::spawn(move || {
            let mut f1 = VlcFrame::new(vec![1, 2, 3]);
            f1.pts = VLC_TICK_0 + vlc_tick_from_ms(10);
            let mut f2 = VlcFrame::new(vec![4, 5]);
            f2.pts = VLC_TICK_0 + vlc_tick_from_ms(20);
            q_prod.enqueue_list([f1, f2]);
        });

        let a = vlc_queue_Dequeue(&q);
        let b = vlc_queue_Dequeue(&q);
        producer.join().expect("producer thread panicked");

        assert_eq!(a.data, vec![1, 2, 3]);
        assert_eq!(b.data, vec![4, 5]);
        assert_eq!(ms_from_vlc_tick(b.pts - a.pts), 10);
        assert!(q.try_dequeue().is_none());
    }
}
