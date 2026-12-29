//! Pure-Rust port of `videolan/vlc` `src/misc/fifo.c`.
//!
//! Copyright (C) 2003-2004 VLC authors and VideoLAN
//! Copyright (C) 2007-2015 Rémi Denis-Courmont
//! Authors: Laurent Aimar <fenrir@videolan.org>
//!
//! Upstream license: GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later).
//!
//! Thread-safe FIFO queue of media frames (`VlcFrame` / `block_t`) tracking
//! both frame depth (`i_depth`) and total queued payload size in bytes
//! (`i_size`).

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use crate::prelude::{VlcError, VlcFrame, VlcResult};

/// Internal state protected by [`VlcFifo`]'s mutex, mirroring `struct vlc_fifo_t`.
#[derive(Debug, Default)]
struct FifoInner {
    queue: VecDeque<VlcFrame>,
    depth: usize,
    bytes: usize,
    cancelled: bool,
}

/// Thread-safe FIFO queue of [`VlcFrame`] packets (`vlc_fifo_t` / `block_fifo_t`).
///
/// Mirrors the lock/condition-variable model of upstream `src/misc/fifo.c`
/// and `<vlc_frame.h>` / `<vlc_queue.h>`, maintaining O(1) frame count
/// (`depth`) and byte count (`bytes`) invariants across every enqueue and
/// dequeue operation.
pub struct VlcFifo {
    inner: Mutex<FifoInner>,
    wait: Condvar,
    holder: Mutex<Option<ThreadId>>,
}

/// Compatibility alias matching VLC's `block_fifo_t`.
pub type BlockFifo = VlcFifo;

impl Default for VlcFifo {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VlcFifo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = f.debug_struct("VlcFifo");
        if let Ok(guard) = self.inner.try_lock() {
            s.field("depth", &guard.depth)
                .field("bytes", &guard.bytes)
                .field("cancelled", &guard.cancelled);
        } else {
            s.field("locked", &true);
        }
        s.finish()
    }
}

/// RAII lock guard for a [`VlcFifo`], providing access to the `*Unlocked`
/// operations defined in `src/misc/fifo.c`.
pub struct VlcFifoGuard<'a> {
    fifo: &'a VlcFifo,
    guard: Option<MutexGuard<'a, FifoInner>>,
}

impl<'a> VlcFifoGuard<'a> {
    fn inner(&self) -> &FifoInner {
        self.guard
            .as_deref()
            .expect("VlcFifoGuard must hold the FIFO lock")
    }

    fn inner_mut(&mut self) -> &mut FifoInner {
        self.guard
            .as_deref_mut()
            .expect("VlcFifoGuard must hold the FIFO lock")
    }

    /// Returns `true` if the calling thread currently holds this FIFO's lock.
    pub fn held(&self) -> bool {
        self.fifo.held()
    }

    /// Returns the number of queued frames (`vlc_fifo_GetCount`).
    ///
    /// Asserts that the calling thread holds the FIFO lock.
    pub fn get_count(&self) -> usize {
        debug_assert!(self.fifo.held(), "vlc_fifo_GetCount requires lock");
        let inner = self.inner();
        debug_assert_eq!(inner.depth, inner.queue.len());
        inner.depth
    }

    /// Returns the total byte count of all queued frames (`vlc_fifo_GetBytes`).
    ///
    /// Note that zero bytes does not necessarily imply an empty FIFO because a
    /// frame may have an empty payload (`data.is_empty()`). Use
    /// [`Self::get_count`] or [`Self::is_empty`] to check emptiness.
    pub fn get_bytes(&self) -> usize {
        debug_assert!(self.fifo.held(), "vlc_fifo_GetBytes requires lock");
        self.inner().bytes
    }

    /// Returns `true` if no frames are queued (`vlc_fifo_IsEmpty`).
    pub fn is_empty(&self) -> bool {
        self.inner().queue.is_empty()
    }

    /// Returns `true` if cancellation has been signaled on this FIFO.
    pub fn is_cancelled(&self) -> bool {
        self.inner().cancelled
    }

    /// Queues a single frame into the locked FIFO (`vlc_fifo_QueueUnlocked`)
    /// and wakes one waiting consumer.
    pub fn queue_unlocked(&mut self, frame: VlcFrame) {
        let len = frame.data.len();
        {
            let inner = self.inner_mut();
            inner.depth += 1;
            inner.bytes += len;
            inner.queue.push_back(frame);
        }
        self.fifo.signal();
    }

    /// Queues a chain of frames into the locked FIFO (`vlc_fifo_QueueUnlocked`)
    /// and wakes one waiting consumer.
    ///
    /// Mirrors passing a `NULL`-terminated `block_t *` chain (or `NULL` if
    /// empty) to `vlc_fifo_QueueUnlocked`.
    pub fn queue_chain_unlocked<I>(&mut self, frames: I)
    where
        I: IntoIterator<Item = VlcFrame>,
    {
        {
            let inner = self.inner_mut();
            for frame in frames {
                inner.depth += 1;
                inner.bytes += frame.data.len();
                inner.queue.push_back(frame);
            }
        }
        self.fifo.signal();
    }

    /// Dequeues the oldest frame from the locked FIFO (`vlc_fifo_DequeueUnlocked`).
    pub fn dequeue_unlocked(&mut self) -> Option<VlcFrame> {
        let inner = self.inner_mut();
        let frame = inner.queue.pop_front()?;
        let len = frame.data.len();
        assert!(inner.depth > 0);
        assert!(inner.bytes >= len);
        inner.depth -= 1;
        inner.bytes -= len;
        Some(frame)
    }

    /// Dequeues all frames from the locked FIFO in FIFO order
    /// (`vlc_fifo_DequeueAllUnlocked`), resetting depth and byte count to 0.
    pub fn dequeue_all_unlocked(&mut self) -> Vec<VlcFrame> {
        let inner = self.inner_mut();
        inner.depth = 0;
        inner.bytes = 0;
        inner.queue.drain(..).collect()
    }

    /// Peeks at the oldest queued frame without removing it.
    pub fn front(&self) -> Option<&VlcFrame> {
        self.inner().queue.front()
    }

    /// Wakes one thread waiting on this FIFO (`vlc_fifo_Signal`).
    pub fn signal(&self) {
        self.fifo.signal();
    }

    /// Wakes all threads waiting on this FIFO.
    pub fn broadcast(&self) {
        self.fifo.wait.notify_all();
    }

    /// Atomically releases the lock, waits on the FIFO's condition variable,
    /// and re-acquires the lock (`vlc_fifo_Wait`).
    pub fn wait(&mut self) {
        let tid = thread::current().id();
        let guard = self
            .guard
            .take()
            .expect("VlcFifoGuard must hold the FIFO lock");
        self.fifo.set_holder(None);
        let guard = self
            .fifo
            .wait
            .wait(guard)
            .unwrap_or_else(|p| p.into_inner());
        self.fifo.set_holder(Some(tid));
        self.guard = Some(guard);
    }

    /// Atomically releases the lock, waits on an external condition variable,
    /// and re-acquires the lock (`vlc_fifo_WaitCond`).
    pub fn wait_cond(&mut self, condvar: &Condvar) {
        let tid = thread::current().id();
        let guard = self
            .guard
            .take()
            .expect("VlcFifoGuard must hold the FIFO lock");
        self.fifo.set_holder(None);
        let guard = condvar
            .wait(guard)
            .unwrap_or_else(|p| p.into_inner());
        self.fifo.set_holder(Some(tid));
        self.guard = Some(guard);
    }

    /// Atomically releases the lock, waits up to `timeout` on the FIFO's
    /// condition variable, and re-acquires the lock.
    ///
    /// Returns `true` if the wait timed out, or `false` if woken before the
    /// deadline.
    pub fn wait_timeout(&mut self, timeout: Duration) -> bool {
        let tid = thread::current().id();
        let guard = self
            .guard
            .take()
            .expect("VlcFifoGuard must hold the FIFO lock");
        self.fifo.set_holder(None);
        let (guard, result) = self
            .fifo
            .wait
            .wait_timeout(guard, timeout)
            .unwrap_or_else(|p| p.into_inner());
        self.fifo.set_holder(Some(tid));
        self.guard = Some(guard);
        result.timed_out()
    }
}

impl Drop for VlcFifoGuard<'_> {
    fn drop(&mut self) {
        // Clear holder before releasing the underlying MutexGuard so another
        // thread cannot acquire the mutex and race on holder ownership.
        self.fifo.set_holder(None);
        self.guard.take();
    }
}

impl VlcFifo {
    /// Creates a new empty FIFO (`vlc_fifo_New`).
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(FifoInner::default()),
            wait: Condvar::new(),
            holder: Mutex::new(None),
        }
    }

    fn set_holder(&self, tid: Option<ThreadId>) {
        let mut holder = self.holder.lock().unwrap_or_else(|p| p.into_inner());
        *holder = tid;
    }

    /// Locks the FIFO (`vlc_fifo_Lock`) and returns an RAII guard that
    /// unlocks on drop (`vlc_fifo_Unlock`).
    pub fn lock(&self) -> VlcFifoGuard<'_> {
        let guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        self.set_holder(Some(thread::current().id()));
        VlcFifoGuard {
            fifo: self,
            guard: Some(guard),
        }
    }

    /// Executes `f` while holding the FIFO lock.
    pub fn with_lock<R>(&self, f: impl FnOnce(&mut VlcFifoGuard<'_>) -> R) -> R {
        let mut guard = self.lock();
        f(&mut guard)
    }

    /// Returns `true` if the calling thread currently holds this FIFO's lock
    /// (`vlc_fifo_Held`).
    pub fn held(&self) -> bool {
        let holder = self.holder.lock().unwrap_or_else(|p| p.into_inner());
        *holder == Some(thread::current().id())
    }

    /// Wakes one thread waiting on the FIFO (`vlc_fifo_Signal`).
    pub fn signal(&self) {
        self.wait.notify_one();
    }

    /// Marks the FIFO as cancelled and wakes all waiting threads.
    ///
    /// Subsequent or blocked calls to [`Self::get`] and [`Self::get_timeout`]
    /// return `Err(VlcError::Eof)`.
    pub fn cancel(&self) {
        let mut guard = self.lock();
        guard.inner_mut().cancelled = true;
        guard.broadcast();
    }

    /// Clears the cancellation flag on the FIFO.
    pub fn reset_cancel(&self) {
        let mut guard = self.lock();
        guard.inner_mut().cancelled = false;
    }

    /// Immediately queues one frame at the end of the FIFO (`vlc_fifo_Put`).
    pub fn put(&self, frame: VlcFrame) {
        let mut guard = self.lock();
        guard.queue_unlocked(frame);
    }

    /// Immediately queues a chain of frames at the end of the FIFO
    /// (`vlc_fifo_Put`).
    pub fn put_chain<I>(&self, frames: I)
    where
        I: IntoIterator<Item = VlcFrame>,
    {
        let mut guard = self.lock();
        guard.queue_chain_unlocked(frames);
    }

    /// Clears all frames from the FIFO (`vlc_fifo_Empty`), releasing the
    /// drained frames after unlocking.
    pub fn empty(&self) {
        let drained = {
            let mut guard = self.lock();
            guard.dequeue_all_unlocked()
        };
        drop(drained);
    }

    /// Dequeues the oldest frame, blocking until one is available or the FIFO
    /// is cancelled (`vlc_fifo_Get`).
    pub fn get(&self) -> VlcResult<VlcFrame> {
        let mut guard = self.lock();
        if guard.is_cancelled() {
            return Err(VlcError::Eof);
        }
        while guard.is_empty() {
            guard.wait();
            if guard.is_cancelled() {
                return Err(VlcError::Eof);
            }
        }
        Ok(guard
            .dequeue_unlocked()
            .expect("non-empty FIFO must yield a frame"))
    }

    /// Non-blocking attempt to dequeue the oldest frame.
    pub fn try_get(&self) -> Option<VlcFrame> {
        let mut guard = self.lock();
        guard.dequeue_unlocked()
    }

    /// Dequeues the oldest frame, waiting up to `timeout` if the FIFO is empty.
    ///
    /// Returns `Err(VlcError::Eof)` if cancelled or `Err(VlcError::Timeout)` if
    /// the deadline expires before a frame arrives.
    pub fn get_timeout(&self, timeout: Duration) -> VlcResult<VlcFrame> {
        let deadline = Instant::now() + timeout;
        let mut guard = self.lock();
        if guard.is_cancelled() {
            return Err(VlcError::Eof);
        }
        while guard.is_empty() {
            let now = Instant::now();
            if now >= deadline {
                return Err(VlcError::Timeout);
            }
            let _timed_out = guard.wait_timeout(deadline - now);
            if guard.is_cancelled() {
                return Err(VlcError::Eof);
            }
        }
        Ok(guard
            .dequeue_unlocked()
            .expect("non-empty FIFO must yield a frame"))
    }

    /// Returns a clone of the oldest queued frame without removing it
    /// (`vlc_fifo_Show`), or `None` if the FIFO is empty.
    pub fn show(&self) -> Option<VlcFrame> {
        let guard = self.lock();
        guard.front().cloned()
    }

    /// Locks the FIFO, reads the total queued byte count, and unlocks
    /// (`vlc_fifo_Size` / `block_FifoSize`).
    pub fn size(&self) -> usize {
        let guard = self.lock();
        guard.get_bytes()
    }

    /// Locks the FIFO, reads the queued frame count, and unlocks
    /// (`vlc_fifo_Count` / `block_FifoCount`).
    pub fn count(&self) -> usize {
        let guard = self.lock();
        guard.get_count()
    }
}

/// Creates a new empty FIFO (`vlc_fifo_New`).
pub fn vlc_fifo_new() -> VlcFifo {
    VlcFifo::new()
}

/// Empties and drops a FIFO (`vlc_fifo_Delete`).
pub fn vlc_fifo_delete(fifo: VlcFifo) {
    fifo.empty();
}

/// Checks whether the calling thread holds the FIFO lock (`vlc_fifo_Held`).
pub fn vlc_fifo_held(fifo: &VlcFifo) -> bool {
    fifo.held()
}

/// Returns the number of frames in a locked FIFO (`vlc_fifo_GetCount`).
pub fn vlc_fifo_get_count(guard: &VlcFifoGuard<'_>) -> usize {
    guard.get_count()
}

/// Returns the total payload bytes in a locked FIFO (`vlc_fifo_GetBytes`).
pub fn vlc_fifo_get_bytes(guard: &VlcFifoGuard<'_>) -> usize {
    guard.get_bytes()
}

/// Returns `true` if a locked FIFO is empty (`vlc_fifo_IsEmpty`).
pub fn vlc_fifo_is_empty(guard: &VlcFifoGuard<'_>) -> bool {
    guard.is_empty()
}

/// Queues one or more frames into a locked FIFO (`vlc_fifo_QueueUnlocked`).
pub fn vlc_fifo_queue_unlocked<I>(guard: &mut VlcFifoGuard<'_>, frames: I)
where
    I: IntoIterator<Item = VlcFrame>,
{
    guard.queue_chain_unlocked(frames);
}

/// Dequeues the oldest frame from a locked FIFO (`vlc_fifo_DequeueUnlocked`).
pub fn vlc_fifo_dequeue_unlocked(guard: &mut VlcFifoGuard<'_>) -> Option<VlcFrame> {
    guard.dequeue_unlocked()
}

/// Dequeues all frames from a locked FIFO (`vlc_fifo_DequeueAllUnlocked`).
pub fn vlc_fifo_dequeue_all_unlocked(guard: &mut VlcFifoGuard<'_>) -> Vec<VlcFrame> {
    guard.dequeue_all_unlocked()
}

/// Queues a frame or chain into the FIFO (`vlc_fifo_Put`).
pub fn vlc_fifo_put<I>(fifo: &VlcFifo, frames: I)
where
    I: IntoIterator<Item = VlcFrame>,
{
    fifo.put_chain(frames);
}

/// Empties all queued frames from the FIFO (`vlc_fifo_Empty`).
pub fn vlc_fifo_empty(fifo: &VlcFifo) {
    fifo.empty();
}

/// Dequeues the oldest frame, blocking until available or cancelled (`vlc_fifo_Get`).
pub fn vlc_fifo_get(fifo: &VlcFifo) -> VlcResult<VlcFrame> {
    fifo.get()
}

/// Peeks at the oldest queued frame (`vlc_fifo_Show`).
pub fn vlc_fifo_show(fifo: &VlcFifo) -> Option<VlcFrame> {
    fifo.show()
}

/// Wakes one waiting thread on the FIFO (`vlc_fifo_Signal`).
pub fn vlc_fifo_signal(fifo: &VlcFifo) {
    fifo.signal();
}

/// Returns total queued bytes (`vlc_fifo_Size`).
pub fn vlc_fifo_size(fifo: &VlcFifo) -> usize {
    fifo.size()
}

/// Returns total queued frame count (`vlc_fifo_Count`).
pub fn vlc_fifo_count(fifo: &VlcFifo) -> usize {
    fifo.count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn fifo_queue_dequeue_and_byte_accounting() {
        let fifo = vlc_fifo_new();
        assert!(!vlc_fifo_held(&fifo));
        assert_eq!(vlc_fifo_count(&fifo), 0);
        assert_eq!(vlc_fifo_size(&fifo), 0);

        {
            let mut guard = fifo.lock();
            assert!(vlc_fifo_held(&fifo));
            assert!(vlc_fifo_is_empty(&guard));

            // Zero-byte frame still increments depth while keeping bytes == 0.
            guard.queue_unlocked(VlcFrame::new(Vec::new()));
            assert!(!vlc_fifo_is_empty(&guard));
            assert_eq!(vlc_fifo_get_count(&guard), 1);
            assert_eq!(vlc_fifo_get_bytes(&guard), 0);

            // Queue a chain of two frames.
            vlc_fifo_queue_unlocked(
                &mut guard,
                vec![VlcFrame::new(vec![1, 2, 3]), VlcFrame::new(vec![4, 5])],
            );
            assert_eq!(vlc_fifo_get_count(&guard), 3);
            assert_eq!(vlc_fifo_get_bytes(&guard), 5);

            assert_eq!(vlc_fifo_dequeue_unlocked(&mut guard).unwrap().data, vec![] as Vec<u8>);
            assert_eq!(vlc_fifo_get_count(&guard), 2);
            assert_eq!(vlc_fifo_get_bytes(&guard), 5);

            assert_eq!(vlc_fifo_dequeue_unlocked(&mut guard).unwrap().data, vec![1, 2, 3]);
            assert_eq!(vlc_fifo_get_count(&guard), 1);
            assert_eq!(vlc_fifo_get_bytes(&guard), 2);

            assert_eq!(vlc_fifo_dequeue_unlocked(&mut guard).unwrap().data, vec![4, 5]);
            assert_eq!(vlc_fifo_get_count(&guard), 0);
            assert_eq!(vlc_fifo_get_bytes(&guard), 0);
            assert!(vlc_fifo_dequeue_unlocked(&mut guard).is_none());
        }

        assert!(!vlc_fifo_held(&fifo));
    }

    #[test]
    fn fifo_show_dequeue_all_and_empty() {
        let fifo = VlcFifo::new();
        assert!(vlc_fifo_show(&fifo).is_none());

        vlc_fifo_put(
            &fifo,
            vec![VlcFrame::new(vec![10, 20]), VlcFrame::new(vec![30, 40, 50])],
        );
        assert_eq!(vlc_fifo_show(&fifo).unwrap().data, vec![10, 20]);
        assert_eq!(fifo.count(), 2);
        assert_eq!(fifo.size(), 5);

        let all = fifo.with_lock(vlc_fifo_dequeue_all_unlocked);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].data, vec![10, 20]);
        assert_eq!(all[1].data, vec![30, 40, 50]);
        assert_eq!(fifo.count(), 0);
        assert_eq!(fifo.size(), 0);

        fifo.put(VlcFrame::new(vec![99]));
        vlc_fifo_empty(&fifo);
        assert_eq!(fifo.count(), 0);
        assert_eq!(fifo.size(), 0);
        vlc_fifo_delete(fifo);
    }

    #[test]
    fn fifo_threaded_wakeup_and_cancel() {
        let fifo = Arc::new(VlcFifo::new());
        let producer = Arc::clone(&fifo);

        let handle = thread::spawn(move || {
            assert!(!producer.held());
            producer.put(VlcFrame::new(vec![7, 8, 9]));
        });

        let frame = fifo
            .get_timeout(Duration::from_millis(500))
            .expect("producer should wake consumer");
        assert_eq!(frame.data, vec![7, 8, 9]);
        handle.join().unwrap();

        assert_eq!(
            fifo.get_timeout(Duration::from_millis(1)),
            Err(VlcError::Timeout)
        );

        fifo.cancel();
        assert_eq!(vlc_fifo_get(&fifo), Err(VlcError::Eof));
    }
}
