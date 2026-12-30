//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/workerthreadset.hpp`.
//!
//! Copyright (C) 2024 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! Upstream summary (`modules/gui/qt/util/workerthreadset.hpp`):
//! - Maintains a bounded pool (`MAX_WORKER = 2`) of reusable worker threads.
//! - Not thread-safe; intended to be accessed from the main UI thread.
//! - Tracks per-worker load counts and expires idle threads after
//!   `MAX_INACTIVE_TIME` (6,000 ms), checked on `CLEANUP_TIMEOUT` (10,000 ms).

use std::fmt;
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Maximum number of reusable worker threads maintained by [`WorkerThreadSet`].
///
/// Mirrors `WorkerThreadSet::MAX_WORKER`.
pub const MAX_WORKER: usize = 2;

/// Delay in milliseconds before checking for inactive worker threads to reap.
///
/// Mirrors `WorkerThreadSet::CLEANUP_TIMEOUT` (10 seconds).
pub const CLEANUP_TIMEOUT: i32 = 10_000;

/// Duration representation of [`CLEANUP_TIMEOUT`].
pub const CLEANUP_TIMEOUT_DURATION: Duration = Duration::from_millis(CLEANUP_TIMEOUT as u64);

/// Maximum idle duration in milliseconds before an unused worker thread is stopped.
///
/// Mirrors `WorkerThreadSet::MAX_INACTIVE_TIME` (6 seconds).
pub const MAX_INACTIVE_TIME: i32 = 6_000;

/// Duration representation of [`MAX_INACTIVE_TIME`].
pub const MAX_INACTIVE_DURATION: Duration = Duration::from_millis(MAX_INACTIVE_TIME as u64);

/// Unique identifier for a spawned worker thread inside [`WorkerThreadSet`].
pub type WorkerThreadId = u64;

type WorkerJob = Box<dyn FnOnce() + Send + 'static>;

/// Pure-Rust equivalent of `QElapsedTimer` used to track worker inactivity.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ElapsedTimer {
    started_at: Option<Instant>,
}

impl ElapsedTimer {
    /// Creates an invalidated elapsed timer.
    pub const fn new() -> Self {
        Self { started_at: None }
    }

    /// Starts (or restarts) the timer at the current monotonic instant.
    pub fn start(&mut self) {
        self.started_at = Some(Instant::now());
    }

    /// Starts (or restarts) the timer at an explicit instant (useful for deterministic checks).
    pub fn start_at(&mut self, now: Instant) {
        self.started_at = Some(now);
    }

    /// Marks the timer as invalid.
    pub fn invalidate(&mut self) {
        self.started_at = None;
    }

    /// Returns `true` if the timer has been started and not invalidated.
    pub const fn is_valid(&self) -> bool {
        self.started_at.is_some()
    }

    /// Returns elapsed milliseconds since `start`, or `None` if invalid.
    pub fn elapsed_ms(&self) -> Option<u128> {
        self.elapsed_ms_at(Instant::now())
    }

    /// Returns elapsed milliseconds at `now` since `start`, or `None` if invalid.
    pub fn elapsed_ms_at(&self, now: Instant) -> Option<u128> {
        self.started_at
            .map(|start| now.saturating_duration_since(start).as_millis())
    }

    /// Returns `true` if the timer is valid and at least `timeout_ms` have elapsed.
    ///
    /// An invalid timer never reports expired, matching `QElapsedTimer::hasExpired`.
    pub fn has_expired(&self, timeout_ms: i64) -> bool {
        self.has_expired_at(timeout_ms, Instant::now())
    }

    /// Deterministic version of [`ElapsedTimer::has_expired`] evaluated at `now`.
    pub fn has_expired_at(&self, timeout_ms: i64, now: Instant) -> bool {
        let Some(elapsed) = self.elapsed_ms_at(now) else {
            return false;
        };
        if timeout_ms <= 0 {
            return true;
        }
        elapsed >= timeout_ms as u128
    }
}

/// Handle to a running worker thread (pure-Rust counterpart of a started `QThread`).
pub struct WorkerThread {
    id: WorkerThreadId,
    sender: Option<Sender<WorkerJob>>,
    handle: Option<JoinHandle<()>>,
}

impl fmt::Debug for WorkerThread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorkerThread")
            .field("id", &self.id)
            .field("running", &self.is_running())
            .finish()
    }
}

impl WorkerThread {
    /// Spawns and starts a new worker thread with the given identifier.
    pub fn start(id: WorkerThreadId) -> VlcResult<Self> {
        let (tx, rx) = mpsc::channel::<WorkerJob>();
        let handle = thread::Builder::new()
            .name(format!("vlc-qt-worker-{id}"))
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    job();
                }
            })
            .map_err(|err| VlcError::Io(format!("failed to spawn worker thread {id}: {err}")))?;

        Ok(Self {
            id,
            sender: Some(tx),
            handle: Some(handle),
        })
    }

    /// Returns the numeric identifier of this worker thread.
    pub const fn id(&self) -> WorkerThreadId {
        self.id
    }

    /// Returns `true` if the worker channel and join handle are still active.
    pub const fn is_running(&self) -> bool {
        self.sender.is_some() && self.handle.is_some()
    }

    /// Queues a closure onto the worker thread event loop.
    pub fn dispatch<F>(&self, job: F) -> VlcResult<()>
    where
        F: FnOnce() + Send + 'static,
    {
        let Some(sender) = &self.sender else {
            return Err(VlcError::NoObj);
        };
        sender
            .send(Box::new(job))
            .map_err(|_| VlcError::Generic(format!("worker thread {} has stopped", self.id)))
    }

    /// Signals the worker thread event loop to quit and waits for it to join.
    ///
    /// Mirrors `thread->quit(); thread->wait();` in `WorkerThreadSet::finish`.
    pub fn quit_and_wait(&mut self) {
        self.sender.take();
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for WorkerThread {
    fn drop(&mut self) {
        self.quit_and_wait();
    }
}

/// Per-slot state in [`WorkerThreadSet`] (mirrors `WorkerThreadSet::Worker`).
#[derive(Debug, Default)]
pub struct Worker {
    pub thread: Option<WorkerThread>,
    pub load: i32,
    pub inactive_time: ElapsedTimer,
}

impl Worker {
    /// Creates an empty, idle worker slot.
    pub const fn new() -> Self {
        Self {
            thread: None,
            load: 0,
            inactive_time: ElapsedTimer::new(),
        }
    }

    /// Returns the thread ID if a worker thread is currently allocated in this slot.
    pub fn thread_id(&self) -> Option<WorkerThreadId> {
        self.thread.as_ref().map(WorkerThread::id)
    }
}

/// Maintains a fixed-capacity set of reusable worker threads.
///
/// Mirrors `WorkerThreadSet` in `modules/gui/qt/util/workerthreadset.hpp`.
/// This type is not thread-safe (`!Sync` / single-owner mutability) and is
/// designed to be driven from the main thread.
#[derive(Debug)]
pub struct WorkerThreadSet {
    workers: [Worker; MAX_WORKER],
    next_thread_id: WorkerThreadId,
    cleanup_scheduled: bool,
}

impl Default for WorkerThreadSet {
    fn default() -> Self {
        Self::new()
    }
}

impl WorkerThreadSet {
    /// Creates a new [`WorkerThreadSet`] with `MAX_WORKER` unallocated worker slots.
    pub const fn new() -> Self {
        Self {
            workers: [Worker::new(), Worker::new()],
            next_thread_id: 1,
            cleanup_scheduled: false,
        }
    }

    /// Assigns work representing a moved object to the least-loaded worker thread.
    ///
    /// Mirrors `WorkerThreadSet::assignToWorkerThread(QObject *obj)`:
    /// reserves a worker thread, executes `on_assign` on that worker thread, and
    /// returns the reserved [`WorkerThreadId`] so the caller can call [`Self::unreserve`]
    /// when the associated object is destroyed.
    pub fn assign_to_worker_thread<F>(&mut self, on_assign: F) -> VlcResult<WorkerThreadId>
    where
        F: FnOnce(WorkerThreadId) + Send + 'static,
    {
        let thread_id = self.reserve()?;
        if let Err(err) = self.dispatch(thread_id, move || on_assign(thread_id)) {
            let _ = self.unreserve(thread_id);
            return Err(err);
        }
        Ok(thread_id)
    }

    /// Reserves the least-loaded worker thread, spawning it on demand and
    /// incrementing its active load count.
    ///
    /// Mirrors `WorkerThreadSet::reserve()`.
    pub fn reserve(&mut self) -> VlcResult<WorkerThreadId> {
        let idx = self
            .workers
            .iter()
            .enumerate()
            .min_by_key(|(_, w)| w.load)
            .map(|(i, _)| i)
            .ok_or(VlcError::NoObj)?;

        if self.workers[idx].thread.is_none() {
            let id = self.next_thread_id;
            self.next_thread_id = self.next_thread_id.saturating_add(1);
            let thread = WorkerThread::start(id)?;
            self.workers[idx].thread = Some(thread);
        }

        let worker = &mut self.workers[idx];
        worker.load += 1;
        worker.inactive_time.invalidate();

        worker
            .thread_id()
            .ok_or_else(|| VlcError::Generic("reserved worker missing thread".to_string()))
    }

    /// Decrements the load count of `thread_id`, starting its inactivity timer
    /// if the load reaches zero.
    ///
    /// Returns `true` when the worker became completely idle and cleanup should
    /// be scheduled after [`CLEANUP_TIMEOUT`] ms.
    ///
    /// Mirrors `WorkerThreadSet::unreserve(QThread *thread)`.
    pub fn unreserve(&mut self, thread_id: WorkerThreadId) -> bool {
        self.unreserve_at(thread_id, Instant::now())
    }

    /// Deterministic version of [`Self::unreserve`] recording inactivity from `now`.
    pub fn unreserve_at(&mut self, thread_id: WorkerThreadId, now: Instant) -> bool {
        let Some(worker) = self
            .workers
            .iter_mut()
            .find(|w| w.thread_id() == Some(thread_id))
        else {
            return false;
        };

        if worker.load <= 0 {
            return false;
        }

        worker.load -= 1;
        if worker.load != 0 {
            return false;
        }

        worker.inactive_time.start_at(now);
        self.cleanup_scheduled = true;
        true
    }

    /// Stops and reclaims any worker threads whose load is zero and whose
    /// inactivity timer has reached [`MAX_INACTIVE_TIME`].
    ///
    /// Returns the number of worker threads reclaimed.
    /// Mirrors `WorkerThreadSet::cleanupInactiveWorker()`.
    pub fn cleanup_inactive_worker(&mut self) -> usize {
        self.cleanup_inactive_worker_at(Instant::now())
    }

    /// Deterministic version of [`Self::cleanup_inactive_worker`] evaluated at `now`.
    pub fn cleanup_inactive_worker_at(&mut self, now: Instant) -> usize {
        self.cleanup_scheduled = false;
        let mut cleaned = 0;

        for worker in &mut self.workers {
            if worker.load == 0
                && worker.inactive_time.has_expired_at(i64::from(MAX_INACTIVE_TIME), now)
                && worker.thread.is_some()
            {
                Self::finish(worker);
                cleaned += 1;
            }
        }

        cleaned
    }

    /// Dispatches a closure to an active worker thread identified by `thread_id`.
    pub fn dispatch<F>(&self, thread_id: WorkerThreadId, job: F) -> VlcResult<()>
    where
        F: FnOnce() + Send + 'static,
    {
        let worker = self
            .workers
            .iter()
            .find(|w| w.thread_id() == Some(thread_id))
            .ok_or(VlcError::NoObj)?;

        let Some(thread) = &worker.thread else {
            return Err(VlcError::NoObj);
        };

        thread.dispatch(job)
    }

    /// Returns the number of currently live worker threads.
    pub fn active_worker_count(&self) -> usize {
        self.workers.iter().filter(|w| w.thread.is_some()).count()
    }

    /// Returns the current load count for each slot in [`WorkerThreadSet`].
    pub fn worker_loads(&self) -> [i32; MAX_WORKER] {
        [self.workers[0].load, self.workers[1].load]
    }

    /// Returns read-only access to the underlying worker slots.
    pub const fn workers(&self) -> &[Worker; MAX_WORKER] {
        &self.workers
    }

    /// Returns `true` if `unreserve` requested a pending cleanup pass.
    pub const fn cleanup_scheduled(&self) -> bool {
        self.cleanup_scheduled
    }

    /// Stops and cleans up a single worker slot (`WorkerThreadSet::finish(Worker &)`).
    fn finish(worker: &mut Worker) {
        if let Some(mut thread) = worker.thread.take() {
            thread.quit_and_wait();
        }
        worker.inactive_time.invalidate();
    }
}

impl Drop for WorkerThreadSet {
    fn drop(&mut self) {
        for worker in &mut self.workers {
            if worker.thread.is_some() {
                Self::finish(worker);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn constants_match_upstream_header() {
        assert_eq!(MAX_WORKER, 2);
        assert_eq!(CLEANUP_TIMEOUT, 10_000);
        assert_eq!(MAX_INACTIVE_TIME, 6_000);
        assert_eq!(CLEANUP_TIMEOUT_DURATION, Duration::from_secs(10));
        assert_eq!(MAX_INACTIVE_DURATION, Duration::from_secs(6));
    }

    #[test]
    fn reserve_balances_load_across_two_workers_and_reuses_slots() {
        let mut set = WorkerThreadSet::new();
        assert_eq!(set.active_worker_count(), 0);

        let t1 = set.reserve().expect("first reserve should succeed");
        assert_eq!(set.active_worker_count(), 1);
        assert_eq!(set.worker_loads(), [1, 0]);

        let t2 = set.reserve().expect("second reserve should use second slot");
        assert_ne!(t1, t2);
        assert_eq!(set.active_worker_count(), 2);
        assert_eq!(set.worker_loads(), [1, 1]);

        let t3 = set.reserve().expect("third reserve should reuse least-loaded slot");
        assert_eq!(t3, t1);
        assert_eq!(set.active_worker_count(), 2);
        assert_eq!(set.worker_loads(), [2, 1]);

        // Decreasing load from 2 -> 1 must not start inactivity cleanup yet.
        assert!(!set.unreserve(t1));
        assert_eq!(set.worker_loads(), [1, 1]);
        assert!(!set.cleanup_scheduled());
    }

    #[test]
    fn cleanup_inactive_worker_respects_max_inactive_time_and_re_reserve_cancels_expiry() {
        let mut set = WorkerThreadSet::new();
        let base = Instant::now();

        let t1 = set.reserve().expect("reserve t1");
        let t2 = set.reserve().expect("reserve t2");

        // Both become idle at `base`.
        assert!(set.unreserve_at(t1, base));
        assert!(set.unreserve_at(t2, base));
        assert!(set.cleanup_scheduled());

        // Before MAX_INACTIVE_TIME (5999 ms), neither worker is reaped.
        let before_expiry = base + Duration::from_millis((MAX_INACTIVE_TIME - 1) as u64);
        assert_eq!(set.cleanup_inactive_worker_at(before_expiry), 0);
        assert_eq!(set.active_worker_count(), 2);

        // Re-reserving t1 invalidates its inactivity timer so only t2 expires at 6000 ms.
        let t1_again = set.reserve().expect("re-reserve t1");
        assert_eq!(t1_again, t1);
        assert!(!set.workers()[0].inactive_time.is_valid());

        let at_expiry = base + Duration::from_millis(MAX_INACTIVE_TIME as u64);
        assert_eq!(set.cleanup_inactive_worker_at(at_expiry), 1);
        assert_eq!(set.active_worker_count(), 1);
        assert_eq!(set.workers()[0].thread_id(), Some(t1));
        assert!(set.workers()[1].thread.is_none());
    }

    #[test]
    fn assign_to_worker_thread_executes_job_on_worker_and_unreserves_cleanly() {
        let mut set = WorkerThreadSet::new();
        let (tx, rx) = mpsc::channel();

        let tid = set
            .assign_to_worker_thread(move |assigned_id| {
                let name = thread::current().name().unwrap_or_default().to_string();
                let _ = tx.send((assigned_id, name));
            })
            .expect("assign should succeed");

        let (observed_id, thread_name) = rx
            .recv_timeout(Duration::from_millis(500))
            .expect("worker job should complete promptly");
        assert_eq!(observed_id, tid);
        assert_eq!(thread_name, format!("vlc-qt-worker-{tid}"));
        assert!(set.unreserve(tid));
        assert_eq!(set.worker_loads(), [0, 0]);
    }
}
