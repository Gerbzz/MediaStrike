//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/workerthreadset.cpp`
//! (with its companion class definition from `modules/gui/qt/util/workerthreadset.hpp`).
//!
//! Copyright (C) 2024 VLC authors and VideoLAN
//!
//! Upstream provenance: `modules/gui/qt/util/workerthreadset.cpp` (`GPL-2.0-or-later`,
//! compatible with `LGPL-2.1-or-later` / `GPL-2.0-or-later` distribution).
//!
//! Maintains a fixed-size pool of reusable worker threads (`MAX_WORKER = 2`) for
//! Qt `QObject` thread affinity migration. Upstream `WorkerThreadSet` is not
//! thread-safe and is designed to be accessed from the main/UI thread; idle
//! worker threads are automatically finished and reclaimed after remaining
//! inactive for `MAX_INACTIVE_TIME` (6 seconds) via a `CLEANUP_TIMEOUT`
//! (10 seconds) single-shot cleanup timer.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Maximum number of reusable worker threads maintained by [`WorkerThreadSet`]
/// (`WorkerThreadSet::MAX_WORKER = 2`).
pub const MAX_WORKER: usize = 2;

/// Delay in milliseconds before `QTimer::singleShot` invokes
/// [`WorkerThreadSet::cleanup_inactive_worker`] (`WorkerThreadSet::CLEANUP_TIMEOUT = 10000`).
pub const CLEANUP_TIMEOUT_MS: u64 = 10_000;

/// Minimum inactivity duration in milliseconds before an idle worker thread is
/// shut down (`WorkerThreadSet::MAX_INACTIVE_TIME = 6000`).
pub const MAX_INACTIVE_TIME_MS: u64 = 6_000;

/// Duration form of [`CLEANUP_TIMEOUT_MS`].
pub const CLEANUP_TIMEOUT: Duration = Duration::from_millis(CLEANUP_TIMEOUT_MS);

/// Duration form of [`MAX_INACTIVE_TIME_MS`].
pub const MAX_INACTIVE_TIME: Duration = Duration::from_millis(MAX_INACTIVE_TIME_MS);

/// `VlcTick` representation of [`CLEANUP_TIMEOUT_MS`].
pub const CLEANUP_TIMEOUT_TICK: VlcTick = vlc_tick_from_ms(CLEANUP_TIMEOUT_MS as i64);

/// `VlcTick` representation of [`MAX_INACTIVE_TIME_MS`].
pub const MAX_INACTIVE_TIME_TICK: VlcTick = vlc_tick_from_ms(MAX_INACTIVE_TIME_MS as i64);

static NEXT_OBJECT_ID: AtomicU64 = AtomicU64::new(1);

/// Opaque identifier for a spawned [`WorkerThread`], corresponding to a
/// distinct `QThread *` pointer identity in upstream VLC.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct WorkerThreadId(pub u64);

/// Monotonic elapsed timer mirroring `QElapsedTimer` (`start`, `invalidate`,
/// `hasExpired`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct ElapsedTimer {
    started_at: Option<Instant>,
}

impl ElapsedTimer {
    /// Creates an invalidated timer (`!is_valid()`).
    pub const fn new() -> Self {
        Self { started_at: None }
    }

    /// Starts (or restarts) the timer at `Instant::now()`.
    pub fn start(&mut self) {
        self.start_at(Instant::now());
    }

    /// Starts (or restarts) the timer at an explicit monotonic instant.
    pub fn start_at(&mut self, now: Instant) {
        self.started_at = Some(now);
    }

    /// Marks the timer invalid (`QElapsedTimer::invalidate()`).
    pub fn invalidate(&mut self) {
        self.started_at = None;
    }

    /// Returns `true` if the timer has been started and not invalidated.
    #[inline]
    pub const fn is_valid(&self) -> bool {
        self.started_at.is_some()
    }

    /// Returns the elapsed duration since `start` at `now`, or `None` if invalid.
    pub fn elapsed_at(&self, now: Instant) -> Option<Duration> {
        self.started_at
            .map(|started| now.saturating_duration_since(started))
    }

    /// Returns `true` if the timer is valid and at least `timeout` has elapsed
    /// as of `Instant::now()`.
    pub fn has_expired(&self, timeout: Duration) -> bool {
        self.has_expired_at(timeout, Instant::now())
    }

    /// Returns `true` if the timer is valid and at least `timeout` has elapsed
    /// as of `now` (`QElapsedTimer::hasExpired`).
    pub fn has_expired_at(&self, timeout: Duration, now: Instant) -> bool {
        match self.elapsed_at(now) {
            Some(elapsed) => elapsed >= timeout,
            None => false,
        }
    }
}

struct WorkerQueue {
    tasks: VecDeque<Box<dyn FnOnce() + Send>>,
    quit: bool,
    running: bool,
}

/// Reusable worker thread with an event loop mirroring `QThread` (`start`,
/// `quit`, `wait`).
pub struct WorkerThread {
    id: WorkerThreadId,
    shared: Arc<(Mutex<WorkerQueue>, Condvar)>,
    handle: Mutex<Option<JoinHandle<()>>>,
}

impl WorkerThread {
    /// Spawns and starts a new worker thread with identifier `id`.
    fn start_new(id: WorkerThreadId) -> VlcResult<Self> {
        let shared = Arc::new((
            Mutex::new(WorkerQueue {
                tasks: VecDeque::new(),
                quit: false,
                running: true,
            }),
            Condvar::new(),
        ));
        let loop_shared = Arc::clone(&shared);
        let handle = thread::Builder::new()
            .name(format!("vlc-qt-worker-{}", id.0))
            .spawn(move || Self::worker_loop(loop_shared))
            .map_err(|err| VlcError::Generic(format!("failed to spawn worker thread: {err}")))?;

        Ok(Self {
            id,
            shared,
            handle: Mutex::new(Some(handle)),
        })
    }

    fn worker_loop(shared: Arc<(Mutex<WorkerQueue>, Condvar)>) {
        let (lock, cvar) = &*shared;
        loop {
            let task = {
                let mut guard = match lock.lock() {
                    Ok(g) => g,
                    Err(_) => return,
                };
                loop {
                    if let Some(next) = guard.tasks.pop_front() {
                        break next;
                    }
                    if guard.quit {
                        guard.running = false;
                        cvar.notify_all();
                        return;
                    }
                    let (next_guard, _) =
                        match cvar.wait_timeout(guard, Duration::from_millis(10)) {
                            Ok(res) => res,
                            Err(_) => return,
                        };
                    guard = next_guard;
                }
            };
            task();
        }
    }

    /// Returns the unique identifier of this worker thread.
    #[inline]
    pub const fn id(&self) -> WorkerThreadId {
        self.id
    }

    /// Returns `true` if the thread loop has not yet exited.
    pub fn is_running(&self) -> bool {
        let (lock, _) = &*self.shared;
        lock.lock().map(|g| g.running).unwrap_or(false)
    }

    /// Enqueues a closure for execution on this worker thread's event loop.
    pub fn post<F>(&self, task: F) -> VlcResult<()>
    where
        F: FnOnce() + Send + 'static,
    {
        let (lock, cvar) = &*self.shared;
        let mut guard = lock
            .lock()
            .map_err(|_| VlcError::Generic("worker thread mutex poisoned".into()))?;
        if guard.quit {
            return Err(VlcError::InvalidArg(
                "worker thread has already been asked to quit".into(),
            ));
        }
        guard.tasks.push_back(Box::new(task));
        cvar.notify_one();
        Ok(())
    }

    /// Signals the worker thread event loop to exit (`QThread::quit()`).
    pub fn quit(&self) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut guard) = lock.lock() {
            guard.quit = true;
            cvar.notify_all();
        }
    }

    /// Waits for the worker thread to finish and joins its OS handle
    /// (`QThread::wait()`). Calling `wait()` multiple times is a no-op.
    pub fn wait(&self) {
        let handle = match self.handle.lock() {
            Ok(mut guard) => guard.take(),
            Err(_) => None,
        };
        if let Some(handle) = handle {
            if handle.thread().id() != thread::current().id() {
                let _ = handle.join();
            }
        }
    }
}

impl Drop for WorkerThread {
    fn drop(&mut self) {
        self.quit();
        self.wait();
    }
}

impl std::fmt::Debug for WorkerThread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorkerThread")
            .field("id", &self.id)
            .field("running", &self.is_running())
            .finish()
    }
}

/// Lightweight pure-Rust representation of a `QObject` whose thread affinity
/// can be migrated via [`WorkerThreadSet::assign_to_worker_thread`] and whose
/// destruction emits `destroyed` callbacks.
pub struct WorkerObject {
    id: u64,
    thread: Option<Arc<WorkerThread>>,
    destroyed_slots: Vec<Box<dyn FnOnce() + Send>>,
    destroyed: bool,
}

impl WorkerObject {
    /// Creates a new object on the main thread with no worker thread affinity.
    pub fn new() -> Self {
        Self {
            id: NEXT_OBJECT_ID.fetch_add(1, Ordering::Relaxed),
            thread: None,
            destroyed_slots: Vec::new(),
            destroyed: false,
        }
    }

    /// Returns this object's unique identifier.
    #[inline]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Returns the assigned worker thread (`QObject::thread()`), if migrated.
    pub fn thread(&self) -> Option<&Arc<WorkerThread>> {
        self.thread.as_ref()
    }

    /// Returns the assigned [`WorkerThreadId`], if migrated.
    pub fn thread_id(&self) -> Option<WorkerThreadId> {
        self.thread.as_ref().map(|t| t.id())
    }

    /// Migrates thread affinity to `thread` (`QObject::moveToThread`).
    pub fn move_to_thread(&mut self, thread: Arc<WorkerThread>) {
        self.thread = Some(thread);
    }

    /// Connects a slot to the `QObject::destroyed` lifecycle signal.
    /// If the object is already destroyed, `slot` is invoked immediately.
    pub fn connect_destroyed<F>(&mut self, slot: F)
    where
        F: FnOnce() + Send + 'static,
    {
        if self.destroyed {
            slot();
        } else {
            self.destroyed_slots.push(Box::new(slot));
        }
    }

    /// Posts a task onto the object's assigned worker thread.
    pub fn post_on_thread<F>(&self, task: F) -> VlcResult<()>
    where
        F: FnOnce() + Send + 'static,
    {
        let Some(thread) = &self.thread else {
            return Err(VlcError::NoObj);
        };
        thread.post(task)
    }

    /// Returns `true` if `destroy()` has already run.
    #[inline]
    pub const fn is_destroyed(&self) -> bool {
        self.destroyed
    }

    /// Emits `QObject::destroyed` slots and releases the thread affinity
    /// reference. Subsequent calls are no-ops.
    pub fn destroy(&mut self) {
        if self.destroyed {
            return;
        }
        self.destroyed = true;
        self.thread = None;
        let slots: Vec<Box<dyn FnOnce() + Send>> = self.destroyed_slots.drain(..).collect();
        for slot in slots {
            slot();
        }
    }
}

impl Default for WorkerObject {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for WorkerObject {
    fn drop(&mut self) {
        self.destroy();
    }
}

/// Snapshot of a single worker slot inside [`WorkerThreadSet`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WorkerSlotStatus {
    pub index: usize,
    pub thread_id: Option<WorkerThreadId>,
    pub load: usize,
    pub timer_valid: bool,
}

#[derive(Default)]
struct Worker {
    thread: Option<Arc<WorkerThread>>,
    load: usize,
    inactive_time: ElapsedTimer,
}

/// Maintains a set of up to [`MAX_WORKER`] reusable worker threads.
///
/// Mirrors `WorkerThreadSet` in `modules/gui/qt/util/workerthreadset.cpp`:
/// - Assigns objects to the least-loaded worker thread (`reserve`).
/// - Lazily spawns worker threads on demand up to [`MAX_WORKER`].
/// - Tracks per-worker load and starts an inactivity timer when load hits `0`
///   (`unreserve`), scheduling a [`CLEANUP_TIMEOUT`] single-shot cleanup.
/// - Reclaims idle threads whose inactivity timer has exceeded
///   [`MAX_INACTIVE_TIME`] (`cleanup_inactive_worker`).
/// - Gracefully shuts down and joins all live worker threads on drop.
pub struct WorkerThreadSet {
    workers: [Worker; MAX_WORKER],
    next_thread_id: u64,
    pending_unreserves: Arc<Mutex<VecDeque<WorkerThreadId>>>,
    cleanup_timers: VecDeque<Instant>,
}

impl WorkerThreadSet {
    /// Creates a new empty [`WorkerThreadSet`] with no spawned worker threads.
    pub fn new() -> Self {
        Self {
            workers: [Worker::default(), Worker::default()],
            next_thread_id: 1,
            pending_unreserves: Arc::new(Mutex::new(VecDeque::new())),
            cleanup_timers: VecDeque::new(),
        }
    }

    /// Changes the thread affinity of `obj` to the least-loaded worker thread
    /// and unreserves that worker when `obj` is destroyed
    /// (`WorkerThreadSet::assignToWorkerThread`).
    pub fn assign_to_worker_thread(&mut self, obj: &mut WorkerObject) -> VlcResult<WorkerThreadId> {
        if obj.is_destroyed() {
            return Err(VlcError::NoObj);
        }
        let worker = self.reserve()?;
        let thread_id = worker.id();
        obj.move_to_thread(worker);

        let queue = Arc::clone(&self.pending_unreserves);
        obj.connect_destroyed(move || {
            if let Ok(mut pending) = queue.lock() {
                pending.push_back(thread_id);
            }
        });

        Ok(thread_id)
    }

    /// Shuts down and joins `worker.thread`, leaving `worker.thread = None`
    /// (`WorkerThreadSet::finish`).
    fn finish(worker: &mut Worker) {
        if let Some(thread) = worker.thread.take() {
            thread.quit();
            thread.wait();
        }
    }

    /// Returns a worker thread after incrementing its load and invalidating its
    /// inactivity timer, spawning a new thread if the selected slot has none
    /// (`WorkerThreadSet::reserve`).
    pub fn reserve(&mut self) -> VlcResult<Arc<WorkerThread>> {
        let idx = self
            .workers
            .iter()
            .enumerate()
            .min_by_key(|(_, w)| w.load)
            .map(|(i, _)| i)
            .ok_or_else(|| VlcError::Generic("worker pool is empty".into()))?;

        if self.workers[idx].thread.is_none() {
            let id = WorkerThreadId(self.next_thread_id);
            self.next_thread_id = self.next_thread_id.wrapping_add(1);
            let spawned = Arc::new(WorkerThread::start_new(id)?);
            self.workers[idx].thread = Some(spawned);
        }

        let worker = &mut self.workers[idx];
        worker.load += 1;
        worker.inactive_time.invalidate();

        worker
            .thread
            .as_ref()
            .map(Arc::clone)
            .ok_or_else(|| VlcError::Generic("reserved worker thread missing".into()))
    }

    /// Decrements the load of the worker matching `thread_id` at
    /// `Instant::now()` (`WorkerThreadSet::unreserve`).
    ///
    /// Returns `true` if a matching worker was found, `false` otherwise.
    pub fn unreserve(&mut self, thread_id: WorkerThreadId) -> bool {
        self.unreserve_at(thread_id, Instant::now())
    }

    /// Deterministic timestamp variant of [`Self::unreserve`].
    pub fn unreserve_at(&mut self, thread_id: WorkerThreadId, now: Instant) -> bool {
        let Some(worker) = self
            .workers
            .iter_mut()
            .find(|w| w.thread.as_ref().map(|t| t.id()) == Some(thread_id))
        else {
            return false;
        };

        if worker.load == 0 {
            return true;
        }

        worker.load -= 1;
        if worker.load != 0 {
            return true;
        }

        worker.inactive_time.start_at(now);
        self.cleanup_timers.push_back(now + CLEANUP_TIMEOUT);
        true
    }

    /// Finishes and clears any worker whose load is `0` and whose inactivity
    /// timer has expired past [`MAX_INACTIVE_TIME`] as of `Instant::now()`
    /// (`WorkerThreadSet::cleanupInactiveWorker`).
    pub fn cleanup_inactive_worker(&mut self) -> usize {
        self.cleanup_inactive_worker_at(Instant::now())
    }

    /// Deterministic timestamp variant of [`Self::cleanup_inactive_worker`],
    /// returning the number of worker threads cleaned up.
    pub fn cleanup_inactive_worker_at(&mut self, now: Instant) -> usize {
        let mut cleaned = 0;
        for worker in &mut self.workers {
            if worker.load == 0
                && worker.inactive_time.has_expired_at(MAX_INACTIVE_TIME, now)
                && worker.thread.is_some()
            {
                Self::finish(worker);
                cleaned += 1;
            }
        }
        cleaned
    }

    /// Drains any pending `unreserve` notifications queued by destroyed
    /// [`WorkerObject`] instances, returning the count processed.
    pub fn drain_unreserves_at(&mut self, now: Instant) -> usize {
        let ids: Vec<WorkerThreadId> = {
            let Ok(mut pending) = self.pending_unreserves.lock() else {
                return 0;
            };
            pending.drain(..).collect()
        };
        let count = ids.len();
        for id in ids {
            let _ = self.unreserve_at(id, now);
        }
        count
    }

    /// Processes pending object-destruction `unreserve` signals and fires any
    /// scheduled `CLEANUP_TIMEOUT` single-shot timers due by `now`.
    pub fn process_events_at(&mut self, now: Instant) -> usize {
        let unreserved = self.drain_unreserves_at(now);
        let mut due = false;
        let mut remaining = VecDeque::with_capacity(self.cleanup_timers.len());
        while let Some(deadline) = self.cleanup_timers.pop_front() {
            if deadline <= now {
                due = true;
            } else {
                remaining.push_back(deadline);
            }
        }
        self.cleanup_timers = remaining;

        let cleaned = if due {
            self.cleanup_inactive_worker_at(now)
        } else {
            0
        };
        unreserved + cleaned
    }

    /// Processes pending `unreserve` signals and due cleanup timers at
    /// `Instant::now()`.
    pub fn process_events(&mut self) -> usize {
        self.process_events_at(Instant::now())
    }

    /// Returns the number of currently active (non-finished) worker threads.
    pub fn active_thread_count(&self) -> usize {
        self.workers
            .iter()
            .filter(|w| w.thread.is_some())
            .count()
    }

    /// Returns the number of pending `CLEANUP_TIMEOUT` single-shot timers.
    pub fn pending_cleanup_timer_count(&self) -> usize {
        self.cleanup_timers.len()
    }

    /// Returns a diagnostic snapshot of all [`MAX_WORKER`] worker slots.
    pub fn slot_statuses(&self) -> [WorkerSlotStatus; MAX_WORKER] {
        [
            WorkerSlotStatus {
                index: 0,
                thread_id: self.workers[0].thread.as_ref().map(|t| t.id()),
                load: self.workers[0].load,
                timer_valid: self.workers[0].inactive_time.is_valid(),
            },
            WorkerSlotStatus {
                index: 1,
                thread_id: self.workers[1].thread.as_ref().map(|t| t.id()),
                load: self.workers[1].load,
                timer_valid: self.workers[1].inactive_time.is_valid(),
            },
        ]
    }
}

impl Default for WorkerThreadSet {
    fn default() -> Self {
        Self::new()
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
    fn constants_and_initial_state() {
        assert_eq!(MAX_WORKER, 2);
        assert_eq!(CLEANUP_TIMEOUT_MS, 10_000);
        assert_eq!(MAX_INACTIVE_TIME_MS, 6_000);
        assert_eq!(CLEANUP_TIMEOUT_TICK, 10_000_000);
        assert_eq!(MAX_INACTIVE_TIME_TICK, 6_000_000);

        let set = WorkerThreadSet::new();
        assert_eq!(set.active_thread_count(), 0);
        assert_eq!(set.pending_cleanup_timer_count(), 0);
        for (i, slot) in set.slot_statuses().iter().enumerate() {
            assert_eq!(slot.index, i);
            assert_eq!(slot.thread_id, None);
            assert_eq!(slot.load, 0);
            assert!(!slot.timer_valid);
        }
    }

    #[test]
    fn reserve_load_balances_across_max_workers_and_reuses() {
        let mut set = WorkerThreadSet::new();

        let t0 = set.reserve().expect("first reserve succeeds");
        assert_eq!(set.active_thread_count(), 1);
        let t1 = set.reserve().expect("second reserve spawns second worker");
        assert_eq!(set.active_thread_count(), 2);
        assert_ne!(t0.id(), t1.id());

        // Third reserve picks the first least-loaded slot (both have load 1 -> slot 0).
        let t2 = set.reserve().expect("third reserve reuses existing worker");
        assert_eq!(set.active_thread_count(), 2);
        assert_eq!(t2.id(), t0.id());

        let slots = set.slot_statuses();
        assert_eq!(slots[0].load, 2);
        assert_eq!(slots[1].load, 1);
        assert!(!slots[0].timer_valid);
        assert!(!slots[1].timer_valid);
    }

    #[test]
    fn assign_to_worker_thread_runs_task_and_unreserves_on_destroy() {
        let mut set = WorkerThreadSet::new();
        let mut obj = WorkerObject::new();

        let assigned_id = set
            .assign_to_worker_thread(&mut obj)
            .expect("assign succeeds");
        assert_eq!(obj.thread_id(), Some(assigned_id));
        assert_eq!(set.slot_statuses()[0].load, 1);

        let (tx, rx) = mpsc::channel();
        obj.post_on_thread(move || {
            let _ = tx.send(42u32);
        })
        .expect("post_on_thread succeeds");
        assert_eq!(
            rx.recv_timeout(Duration::from_millis(500)).expect("worker executed task"),
            42
        );

        drop(obj);
        let now = Instant::now();
        assert_eq!(set.process_events_at(now), 1);
        let slots = set.slot_statuses();
        assert_eq!(slots[0].load, 0);
        assert!(slots[0].timer_valid);
        assert_eq!(set.pending_cleanup_timer_count(), 1);
    }

    #[test]
    fn cleanup_respects_max_inactive_time_and_re_reservation() {
        let mut set = WorkerThreadSet::new();
        let base = Instant::now();

        let t0 = set.reserve().expect("reserve succeeds").id();
        assert!(set.unreserve_at(t0, base));
        assert_eq!(set.pending_cleanup_timer_count(), 1);
        assert_eq!(set.active_thread_count(), 1);

        // Re-reserve at +3s invalidates inactiveTime; unreserve at +5s restarts it.
        let t0_again = set.reserve().expect("re-reserve succeeds").id();
        assert_eq!(t0_again, t0);
        assert!(!set.slot_statuses()[0].timer_valid);

        let t_re_unreserve = base + Duration::from_secs(5);
        assert!(set.unreserve_at(t0, t_re_unreserve));
        assert_eq!(set.pending_cleanup_timer_count(), 2);

        // At +10s, the first singleShot timer fires, but only 5s (< 6s MAX_INACTIVE_TIME)
        // have elapsed since the latest unreserve, so the thread must remain alive.
        let t_first_timer = base + CLEANUP_TIMEOUT;
        set.process_events_at(t_first_timer);
        assert_eq!(set.active_thread_count(), 1);
        assert_eq!(set.pending_cleanup_timer_count(), 1);

        // At +15s, the second singleShot timer fires; 10s >= 6s elapsed -> thread cleaned up.
        let t_second_timer = t_re_unreserve + CLEANUP_TIMEOUT;
        set.process_events_at(t_second_timer);
        assert_eq!(set.active_thread_count(), 0);
        assert_eq!(set.pending_cleanup_timer_count(), 0);
        assert_eq!(set.slot_statuses()[0].thread_id, None);
    }

    #[test]
    fn unreserve_unknown_thread_returns_false_and_drop_joins_cleanly() {
        let mut set = WorkerThreadSet::new();
        assert!(!set.unreserve(WorkerThreadId(999)));

        let thread = set.reserve().expect("reserve succeeds");
        assert!(thread.is_running());
        drop(set);
        // Dropping WorkerThreadSet finished the worker thread; posting after quit fails.
        assert!(thread.post(|| {}).is_err());
    }
}
