//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/tests/test_thread_runner.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/tests/test_thread_runner.cpp`
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Provides a self-contained safe-Rust implementation of the Qt `ThreadRunner`
//! test harness (`Barrier`, `Ctx`, `Dummy`, `TaskStatus`, `RunnerInThread`,
//! `ThreadRunner`, and `TestThreadRunner`) covering parallel execution, named
//! serial queues, target destruction before/during execution, task cancellation,
//! runner destruction during execution, and nested task submission.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::thread::{self, JoinHandle, ThreadId};
use std::time::{Duration, Instant};

use crate::prelude::{VlcError, VlcResult, VlcTick, ms_from_vlc_tick, vlc_tick_from_ms};

/// Upstream task wait timeout in milliseconds (`static const int TASK_TIMEOUT = 300;`).
pub const TASK_TIMEOUT_MS: u64 = 300;

/// Equivalent task timeout expressed as a `VlcTick`.
pub const TASK_TIMEOUT_TICK: VlcTick = vlc_tick_from_ms(TASK_TIMEOUT_MS as i64);

/// Simple task context ported from `struct Ctx { int id; };`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Ctx {
    pub id: i32,
}

/// Task completion status mirrored from `TestThreadRunner::TaskStatus`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(u8)]
pub enum TaskStatus {
    #[default]
    Pending = 0,
    Failed = 1,
    Success = 2,
}

impl TaskStatus {
    const fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Failed,
            2 => Self::Success,
            _ => Self::Pending,
        }
    }
}

/// Thread-safe shared wrapper around `TaskStatus` for worker and UI closures.
#[derive(Debug, Clone, Default)]
pub struct SharedTaskStatus {
    inner: Arc<AtomicU8>,
}

impl SharedTaskStatus {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self) -> TaskStatus {
        TaskStatus::from_u8(self.inner.load(Ordering::SeqCst))
    }

    pub fn set(&self, status: TaskStatus) {
        self.inner.store(status as u8, Ordering::SeqCst);
    }

    pub fn is_done(&self) -> bool {
        self.get() != TaskStatus::Pending
    }
}

/// Runner task execution outcome mirrored from `ThreadRunner::MLTaskStatus`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MlTaskStatus {
    Succeed,
    Canceled,
}

#[derive(Debug)]
struct BarrierState {
    remaining: usize,
    released: bool,
}

/// Synchronization barrier with timed wait (`struct Barrier`).
#[derive(Debug)]
pub struct Barrier {
    state: Mutex<BarrierState>,
    cv: Condvar,
}

impl Barrier {
    pub fn new(count: usize) -> Self {
        Self {
            state: Mutex::new(BarrierState {
                remaining: count,
                released: count == 0,
            }),
            cv: Condvar::new(),
        }
    }

    /// Decrements the barrier count and waits up to `timeout_ms` for the count
    /// to reach zero. Returns `true` if released, `false` on timeout.
    pub fn wait(&self, timeout_ms: u64) -> bool {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.released {
            return true;
        }
        state.remaining = state.remaining.saturating_sub(1);
        if state.remaining == 0 {
            state.released = true;
            self.cv.notify_all();
            return true;
        }
        if timeout_ms == 0 {
            state.remaining += 1;
            return false;
        }
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        while !state.released {
            let now = Instant::now();
            if now >= deadline {
                state.remaining += 1;
                return false;
            }
            let (guard, wait_res) = self
                .cv
                .wait_timeout(state, deadline.saturating_duration_since(now))
                .unwrap_or_else(|e| e.into_inner());
            state = guard;
            if wait_res.timed_out() && !state.released {
                state.remaining += 1;
                return false;
            }
        }
        true
    }

    /// Timed barrier wait accepting a `VlcTick` timeout and returning `VlcResult`.
    pub fn wait_tick(&self, timeout: VlcTick) -> VlcResult<()> {
        let ms = ms_from_vlc_tick(timeout).max(0) as u64;
        if self.wait(ms) {
            Ok(())
        } else {
            Err(VlcError::Timeout)
        }
    }
}

/// Event-loop dispatcher modeling Qt's thread-affine `QMetaObject::invokeMethod`
/// queue and `QTest::qWaitFor` pumping.
#[derive(Clone, Default)]
pub struct UiDispatcher {
    inner: Arc<UiDispatcherInner>,
}

#[derive(Default)]
struct UiDispatcherInner {
    queue: Mutex<VecDeque<Box<dyn FnOnce() + Send>>>,
    cv: Condvar,
}

impl UiDispatcher {
    pub fn new() -> Self {
        Self::default()
    }

    /// Posts a callback to run on the target UI thread and wakes any waiter.
    pub fn post(&self, callback: Box<dyn FnOnce() + Send>) {
        let mut queue = self.inner.queue.lock().unwrap_or_else(|e| e.into_inner());
        queue.push_back(callback);
        self.inner.cv.notify_all();
    }

    /// Wakes any thread blocked in `wait_until` without posting a callback.
    pub fn wake(&self) {
        self.inner.cv.notify_all();
    }

    /// Drains and executes all currently queued UI callbacks on the calling thread.
    pub fn drain(&self) -> usize {
        let mut executed = 0usize;
        loop {
            let batch: VecDeque<Box<dyn FnOnce() + Send>> = {
                let mut queue = self.inner.queue.lock().unwrap_or_else(|e| e.into_inner());
                if queue.is_empty() {
                    break;
                }
                std::mem::take(&mut *queue)
            };
            for cb in batch {
                cb();
                executed += 1;
            }
        }
        executed
    }

    /// Pumps queued UI callbacks until `predicate()` returns `true` or `timeout` elapses.
    pub fn wait_until(&self, timeout: Duration, mut predicate: impl FnMut() -> bool) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            self.drain();
            if predicate() {
                return true;
            }
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let queue = self.inner.queue.lock().unwrap_or_else(|e| e.into_inner());
            if !queue.is_empty() {
                continue;
            }
            let (_guard, _) = self
                .inner
                .cv
                .wait_timeout(queue, deadline.saturating_duration_since(now))
                .unwrap_or_else(|e| e.into_inner());
        }
    }

    pub fn pending_count(&self) -> usize {
        self.inner
            .queue
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .len()
    }
}

static NEXT_DUMMY_ID: AtomicU64 = AtomicU64::new(1);

/// Target object (`class Dummy : public QObject`) whose destruction automatically
/// cancels pending tasks and suppresses pending UI callbacks bound to it.
pub struct Dummy {
    id: u64,
    alive: Arc<AtomicBool>,
    runners: Mutex<Vec<Weak<RunnerInner>>>,
}

impl Dummy {
    pub fn new() -> Self {
        Self {
            id: NEXT_DUMMY_ID.fetch_add(1, Ordering::Relaxed),
            alive: Arc::new(AtomicBool::new(true)),
            runners: Mutex::new(Vec::new()),
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }

    fn register_runner(&self, runner: Weak<RunnerInner>) {
        let mut runners = self.runners.lock().unwrap_or_else(|e| e.into_inner());
        runners.retain(|w| w.strong_count() > 0);
        if !runners.iter().any(|w| Weak::ptr_eq(w, &runner)) {
            runners.push(runner);
        }
    }
}

impl Default for Dummy {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Dummy {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::SeqCst);
        let runners = {
            let mut guard = self.runners.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *guard)
        };
        for weak in runners {
            if let Some(runner) = weak.upgrade() {
                runner.on_target_destroyed(self.id);
            }
        }
    }
}

struct TaskItem {
    id: u64,
    target_id: u64,
    target_alive: Arc<AtomicBool>,
    canceled: AtomicBool,
    queue_name: Option<String>,
    ml_fn: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    ui_fn: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

#[derive(Default)]
struct SerialQueue {
    in_flight: bool,
    pending: VecDeque<Arc<TaskItem>>,
}

struct PoolState {
    max_threads: usize,
    active_workers: usize,
    busy_workers: usize,
    shutting_down: bool,
    destroyed: bool,
    next_task_id: u64,
    ready_queue: VecDeque<Arc<TaskItem>>,
    serial_queues: HashMap<String, SerialQueue>,
    running_tasks: HashMap<u64, Arc<TaskItem>>,
    object_tasks: HashMap<u64, Vec<u64>>,
}

struct RunnerInner {
    owner_thread_id: ThreadId,
    ui: UiDispatcher,
    state: Mutex<PoolState>,
    worker_cv: Condvar,
    idle_cv: Condvar,
    destroyed_cv: Condvar,
    workers: Mutex<Vec<JoinHandle<()>>>,
}

impl RunnerInner {
    fn default_thread_count() -> usize {
        thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
            .saturating_sub(1)
            .clamp(2, 4)
    }

    fn new(owner_thread_id: ThreadId, ui: UiDispatcher) -> Arc<Self> {
        Arc::new(Self {
            owner_thread_id,
            ui,
            state: Mutex::new(PoolState {
                max_threads: Self::default_thread_count(),
                active_workers: 0,
                busy_workers: 0,
                shutting_down: false,
                destroyed: false,
                next_task_id: 1,
                ready_queue: VecDeque::new(),
                serial_queues: HashMap::new(),
                running_tasks: HashMap::new(),
                object_tasks: HashMap::new(),
            }),
            worker_cv: Condvar::new(),
            idle_cv: Condvar::new(),
            destroyed_cv: Condvar::new(),
            workers: Mutex::new(Vec::new()),
        })
    }

    fn ensure_worker_locked(self: &Arc<Self>, state: &mut PoolState) {
        let needed = state.ready_queue.len();
        let available_idle = state.active_workers.saturating_sub(state.busy_workers);
        if available_idle >= needed || state.active_workers >= state.max_threads || state.shutting_down {
            return;
        }
        state.active_workers += 1;
        let inner = Arc::clone(self);
        let handle = thread::spawn(move || inner.worker_loop());
        self.workers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(handle);
    }

    fn worker_loop(self: Arc<Self>) {
        loop {
            let task = {
                let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    if state.shutting_down {
                        state.active_workers = state.active_workers.saturating_sub(1);
                        if state.running_tasks.is_empty() && state.busy_workers == 0 {
                            self.idle_cv.notify_all();
                        }
                        return;
                    }
                    if state.active_workers > state.max_threads && state.ready_queue.is_empty() {
                        state.active_workers -= 1;
                        return;
                    }
                    if state.busy_workers < state.max_threads
                        && let Some(item) = state.ready_queue.pop_front()
                    {
                        state.busy_workers += 1;
                        break item;
                    }
                    state = self
                        .worker_cv
                        .wait(state)
                        .unwrap_or_else(|e| e.into_inner());
                }
            };

            let canceled =
                task.canceled.load(Ordering::SeqCst) || !task.target_alive.load(Ordering::SeqCst);
            if !canceled && let Some(ml_fn) = task.ml_fn.lock().unwrap_or_else(|e| e.into_inner()).take() {
                ml_fn();
            }
            let status = if task.canceled.load(Ordering::SeqCst) {
                MlTaskStatus::Canceled
            } else {
                MlTaskStatus::Succeed
            };
            self.on_task_done(task, status);
        }
    }

    fn on_task_done(self: &Arc<Self>, task: Arc<TaskItem>, status: MlTaskStatus) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.busy_workers = state.busy_workers.saturating_sub(1);

        let was_active = state.running_tasks.remove(&task.id).is_some();
        if let Some(ids) = state.object_tasks.get_mut(&task.target_id) {
            ids.retain(|&id| id != task.id);
            if ids.is_empty() {
                state.object_tasks.remove(&task.target_id);
            }
        }

        let should_run_ui = was_active
            && !state.shutting_down
            && status == MlTaskStatus::Succeed
            && !task.canceled.load(Ordering::SeqCst)
            && task.target_alive.load(Ordering::SeqCst);

        if state.shutting_down && state.running_tasks.is_empty() {
            state.destroyed = true;
            self.destroyed_cv.notify_all();
        }
        if state.running_tasks.is_empty() && state.busy_workers == 0 {
            self.idle_cv.notify_all();
        }

        if should_run_ui {
            let ui_fn = task.ui_fn.lock().unwrap_or_else(|e| e.into_inner()).take();
            let qname = task.queue_name.clone();
            drop(state);
            if let Some(cb) = ui_fn {
                let inner = Arc::clone(self);
                let alive = Arc::clone(&task.target_alive);
                let task_ref = Arc::clone(&task);
                self.ui.post(Box::new(move || {
                    if alive.load(Ordering::SeqCst) && !task_ref.canceled.load(Ordering::SeqCst) {
                        cb();
                    }
                    if let Some(q) = qname {
                        inner.advance_serial_queue(&q);
                    }
                }));
            } else if let Some(q) = qname {
                self.advance_serial_queue(&q);
            }
            return;
        }

        if let Some(q) = task.queue_name.as_deref() {
            self.advance_serial_queue_locked(&mut state, q);
        }
        drop(state);
        self.ui.wake();
    }

    fn advance_serial_queue(self: &Arc<Self>, queue_name: &str) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.advance_serial_queue_locked(&mut state, queue_name);
    }

    fn advance_serial_queue_locked(self: &Arc<Self>, state: &mut PoolState, queue_name: &str) {
        if state.shutting_down {
            state.serial_queues.remove(queue_name);
            return;
        }
        if let Some(sq) = state.serial_queues.get_mut(queue_name) {
            if let Some(next_task) = sq.pending.pop_front() {
                sq.in_flight = true;
                state.ready_queue.push_back(next_task);
                self.ensure_worker_locked(state);
                self.worker_cv.notify_one();
            } else {
                state.serial_queues.remove(queue_name);
            }
        }
    }

    fn try_take_locked(state: &mut PoolState, task_id: u64) -> bool {
        if let Some(pos) = state.ready_queue.iter().position(|t| t.id == task_id) {
            state.ready_queue.remove(pos);
            return true;
        }
        let mut empty_queue: Option<String> = None;
        let mut found = false;
        for (qname, sq) in state.serial_queues.iter_mut() {
            if let Some(pos) = sq.pending.iter().position(|t| t.id == task_id) {
                sq.pending.remove(pos);
                found = true;
                if sq.pending.is_empty() && !sq.in_flight {
                    empty_queue = Some(qname.clone());
                }
                break;
            }
        }
        if let Some(qname) = empty_queue {
            state.serial_queues.remove(&qname);
        }
        found
    }

    fn on_target_destroyed(self: &Arc<Self>, target_id: u64) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(task_ids) = state.object_tasks.remove(&target_id) {
            for task_id in task_ids {
                if let Some(task) = state.running_tasks.get(&task_id) {
                    task.canceled.store(true, Ordering::SeqCst);
                }
                Self::try_take_locked(&mut state, task_id);
                state.running_tasks.remove(&task_id);
            }
            if state.shutting_down && state.running_tasks.is_empty() {
                state.destroyed = true;
                self.destroyed_cv.notify_all();
            }
            if state.running_tasks.is_empty() && state.busy_workers == 0 {
                self.idle_cv.notify_all();
            }
        }
        drop(state);
        self.ui.wake();
    }
}

/// Pure-Rust port of `ThreadRunner` from `modules/gui/qt/medialibrary/mlthreadpool.hpp`.
pub struct ThreadRunner {
    inner: Arc<RunnerInner>,
}

impl ThreadRunner {
    pub fn new() -> Arc<Self> {
        Self::with_dispatcher(UiDispatcher::new())
    }

    pub fn with_dispatcher(ui: UiDispatcher) -> Arc<Self> {
        Arc::new(Self {
            inner: RunnerInner::new(thread::current().id(), ui),
        })
    }

    pub fn owner_thread_id(&self) -> ThreadId {
        self.inner.owner_thread_id
    }

    pub fn ui_dispatcher(&self) -> &UiDispatcher {
        &self.inner.ui
    }

    pub fn set_max_thread_count(&self, thread_count: usize) {
        let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        state.max_threads = thread_count.max(1);
        self.inner.worker_cv.notify_all();
    }

    pub fn max_thread_count(&self) -> usize {
        self.inner
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .max_threads
    }

    /// Submits a task for execution on a worker thread, followed by `ui_fun` on
    /// the UI dispatcher when `target` remains alive and the task is not canceled.
    /// Tasks sharing a `queue` name run strictly sequentially.
    pub fn run_on_thread<C, M, U>(
        &self,
        target: &Dummy,
        ml_fun: M,
        ui_fun: U,
        queue: Option<&str>,
    ) -> u64
    where
        C: Default + Send + 'static,
        M: FnOnce(&mut C) + Send + 'static,
        U: FnOnce(u64, &C) + Send + 'static,
    {
        if !target.is_alive() {
            return 0;
        }
        target.register_runner(Arc::downgrade(&self.inner));

        let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.shutting_down {
            return 0;
        }

        let task_id = state.next_task_id;
        state.next_task_id += 1;

        let ctx = Arc::new(Mutex::new(C::default()));
        let ctx_ml = Arc::clone(&ctx);
        let ctx_ui = Arc::clone(&ctx);

        let item = Arc::new(TaskItem {
            id: task_id,
            target_id: target.id(),
            target_alive: Arc::clone(&target.alive),
            canceled: AtomicBool::new(false),
            queue_name: queue.map(str::to_owned),
            ml_fn: Mutex::new(Some(Box::new(move || {
                let mut guard = ctx_ml.lock().unwrap_or_else(|e| e.into_inner());
                ml_fun(&mut *guard);
            }))),
            ui_fn: Mutex::new(Some(Box::new(move || {
                let guard = ctx_ui.lock().unwrap_or_else(|e| e.into_inner());
                ui_fun(task_id, &*guard);
            }))),
        });

        state.running_tasks.insert(task_id, Arc::clone(&item));
        state
            .object_tasks
            .entry(target.id())
            .or_default()
            .push(task_id);

        if let Some(qname) = queue {
            let sq = state.serial_queues.entry(qname.to_owned()).or_default();
            if !sq.in_flight {
                sq.in_flight = true;
                state.ready_queue.push_back(item);
                self.inner.ensure_worker_locked(&mut state);
                self.inner.worker_cv.notify_one();
            } else {
                sq.pending.push_back(item);
            }
        } else {
            state.ready_queue.push_back(item);
            self.inner.ensure_worker_locked(&mut state);
            self.inner.worker_cv.notify_one();
        }

        task_id
    }

    pub fn cancel_task(&self, target: &Dummy, task_id: u64) {
        if task_id == 0 {
            return;
        }
        let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(task) = state.running_tasks.remove(&task_id) {
            task.canceled.store(true, Ordering::SeqCst);
            RunnerInner::try_take_locked(&mut state, task_id);
        }
        if let Some(ids) = state.object_tasks.get_mut(&target.id()) {
            ids.retain(|&id| id != task_id);
            if ids.is_empty() {
                state.object_tasks.remove(&target.id());
            }
        }
        if state.running_tasks.is_empty() && state.busy_workers == 0 {
            self.inner.idle_cv.notify_all();
        }
        drop(state);
        self.inner.ui.wake();
    }

    pub fn destroy(&self) {
        let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        state.shutting_down = true;
        let all_ids: Vec<(u64, u64)> = state
            .running_tasks
            .iter()
            .map(|(&id, t)| (id, t.target_id))
            .collect();
        for (task_id, target_id) in all_ids {
            if RunnerInner::try_take_locked(&mut state, task_id) {
                if let Some(task) = state.running_tasks.remove(&task_id) {
                    task.canceled.store(true, Ordering::SeqCst);
                }
                if let Some(ids) = state.object_tasks.get_mut(&target_id) {
                    ids.retain(|&id| id != task_id);
                    if ids.is_empty() {
                        state.object_tasks.remove(&target_id);
                    }
                }
            }
        }
        state.serial_queues.clear();
        if state.running_tasks.is_empty() {
            state.destroyed = true;
            self.inner.destroyed_cv.notify_all();
        }
        if state.running_tasks.is_empty() && state.busy_workers == 0 {
            self.inner.idle_cv.notify_all();
        }
        self.inner.worker_cv.notify_all();
        drop(state);
        self.inner.ui.wake();
    }

    pub fn is_destroyed(&self) -> bool {
        self.inner
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .destroyed
    }

    pub fn is_idle(&self) -> bool {
        let state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        state.running_tasks.is_empty() && state.busy_workers == 0
    }

    pub fn wait_destroyed(&self, timeout_ms: u64) -> bool {
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        while !state.destroyed {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let (guard, res) = self
                .inner
                .destroyed_cv
                .wait_timeout(state, deadline.saturating_duration_since(now))
                .unwrap_or_else(|e| e.into_inner());
            state = guard;
            if res.timed_out() && !state.destroyed {
                return false;
            }
        }
        true
    }

    pub fn wait_idle(&self, timeout_ms: u64) -> bool {
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        while !(state.running_tasks.is_empty() && state.busy_workers == 0) {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let (guard, res) = self
                .inner
                .idle_cv
                .wait_timeout(state, deadline.saturating_duration_since(now))
                .unwrap_or_else(|e| e.into_inner());
            state = guard;
            if res.timed_out() && !(state.running_tasks.is_empty() && state.busy_workers == 0) {
                return false;
            }
        }
        true
    }
}

impl Drop for ThreadRunner {
    fn drop(&mut self) {
        self.destroy();
        let handles = {
            let mut workers = self.inner.workers.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *workers)
        };
        for handle in handles {
            let _ = handle.join();
        }
    }
}

#[derive(Default)]
struct RunnerThreadControl {
    ready: bool,
    destroy_seq: u64,
    destroy_ack: u64,
    quit: bool,
}

/// Port of `RunnerInThread` running a `ThreadRunner` on a dedicated owner thread.
pub struct RunnerInThread {
    runner: Arc<ThreadRunner>,
    control: Arc<(Mutex<RunnerThreadControl>, Condvar)>,
    thread: Option<JoinHandle<()>>,
}

impl RunnerInThread {
    pub fn start(ui: UiDispatcher, timeout_ms: u64) -> VlcResult<Self> {
        let control = Arc::new((Mutex::new(RunnerThreadControl::default()), Condvar::new()));
        let runner_slot: Arc<Mutex<Option<Arc<ThreadRunner>>>> = Arc::new(Mutex::new(None));

        let control_bg = Arc::clone(&control);
        let slot_bg = Arc::clone(&runner_slot);

        let handle = thread::spawn(move || {
            let runner = ThreadRunner::with_dispatcher(ui);
            *slot_bg.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::clone(&runner));
            {
                let (lock, cv) = &*control_bg;
                let mut ctrl = lock.lock().unwrap_or_else(|e| e.into_inner());
                ctrl.ready = true;
                cv.notify_all();

                let mut handled_destroy = 0u64;
                loop {
                    if ctrl.destroy_seq > handled_destroy {
                        let target_seq = ctrl.destroy_seq;
                        drop(ctrl);
                        runner.destroy();
                        ctrl = lock.lock().unwrap_or_else(|e| e.into_inner());
                        handled_destroy = target_seq;
                        ctrl.destroy_ack = target_seq;
                        cv.notify_all();
                    }
                    if ctrl.quit {
                        break;
                    }
                    ctrl = cv.wait(ctrl).unwrap_or_else(|e| e.into_inner());
                }
            }
            runner.destroy();
            runner.wait_destroyed(timeout_ms.max(TASK_TIMEOUT_MS));
        });

        let (lock, cv) = &*control;
        let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(TASK_TIMEOUT_MS));
        let mut ctrl = lock.lock().unwrap_or_else(|e| e.into_inner());
        while !ctrl.ready {
            let now = Instant::now();
            if now >= deadline {
                ctrl.quit = true;
                cv.notify_all();
                drop(ctrl);
                let _ = handle.join();
                return Err(VlcError::Timeout);
            }
            let (guard, _) = cv
                .wait_timeout(ctrl, deadline.saturating_duration_since(now))
                .unwrap_or_else(|e| e.into_inner());
            ctrl = guard;
        }
        drop(ctrl);

        let runner = runner_slot
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .ok_or_else(|| VlcError::Generic("RunnerInThread failed to initialize".into()))?;

        Ok(Self {
            runner,
            control,
            thread: Some(handle),
        })
    }

    pub fn runner(&self) -> Arc<ThreadRunner> {
        Arc::clone(&self.runner)
    }

    /// Invokes `ThreadRunner::destroy` on the owning thread (`Qt::BlockingQueuedConnection`).
    pub fn invoke_destroy(&self) {
        let (lock, cv) = &*self.control;
        let mut ctrl = lock.lock().unwrap_or_else(|e| e.into_inner());
        ctrl.destroy_seq += 1;
        let seq = ctrl.destroy_seq;
        cv.notify_all();
        while ctrl.destroy_ack < seq && !ctrl.quit {
            ctrl = cv.wait(ctrl).unwrap_or_else(|e| e.into_inner());
        }
    }

    pub fn quit_and_wait(&mut self) {
        {
            let (lock, cv) = &*self.control;
            let mut ctrl = lock.lock().unwrap_or_else(|e| e.into_inner());
            ctrl.quit = true;
            cv.notify_all();
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for RunnerInThread {
    fn drop(&mut self) {
        self.quit_and_wait();
    }
}

/// Port of `TestThreadRunner` from `modules/gui/qt/tests/test_thread_runner.cpp`.
pub struct TestThreadRunner {
    timeout_ms: u64,
    ui: UiDispatcher,
    runner: Option<Arc<ThreadRunner>>,
    runner_thread: Option<RunnerInThread>,
}

impl Default for TestThreadRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl TestThreadRunner {
    pub fn new() -> Self {
        Self::with_timeout(TASK_TIMEOUT_MS)
    }

    /// Constructs a test harness with a custom timeout (`0` skips blocking sleep
    /// in `check_task_timeout` by draining after `ThreadRunner::wait_idle`).
    pub fn with_timeout(timeout_ms: u64) -> Self {
        Self {
            timeout_ms,
            ui: UiDispatcher::new(),
            runner: None,
            runner_thread: None,
        }
    }

    pub fn init(&mut self) -> VlcResult<()> {
        let ui = UiDispatcher::new();
        self.runner = Some(ThreadRunner::with_dispatcher(ui.clone()));
        self.runner_thread = Some(RunnerInThread::start(ui.clone(), self.timeout_ms)?);
        self.ui = ui;
        Ok(())
    }

    pub fn cleanup(&mut self) {
        if let Some(runner) = self.runner.take() {
            runner.destroy();
            let _ = runner.wait_destroyed(self.timeout_ms.max(TASK_TIMEOUT_MS));
        }
        if let Some(mut rt) = self.runner_thread.take() {
            rt.quit_and_wait();
        }
        self.ui.drain();
    }

    pub fn get_runner(&self, threaded: bool) -> Arc<ThreadRunner> {
        if threaded {
            self.runner_thread
                .as_ref()
                .expect("RunnerInThread not initialized")
                .runner()
        } else {
            Arc::clone(self.runner.as_ref().expect("ThreadRunner not initialized"))
        }
    }

    fn effective_wait_ms(&self) -> u64 {
        if self.timeout_ms == 0 {
            TASK_TIMEOUT_MS
        } else {
            self.timeout_ms
        }
    }

    fn destroy_in_runner_thread(&self, runner: &ThreadRunner) {
        if runner.owner_thread_id() == thread::current().id() {
            runner.destroy();
        } else if let Some(rt) = &self.runner_thread {
            rt.invoke_destroy();
        }
    }

    pub fn check_task_complete(&self, task: &SharedTaskStatus) {
        let completed = self.ui.wait_until(
            Duration::from_millis(self.effective_wait_ms()),
            || task.is_done(),
        );
        assert!(completed, "task did not complete within timeout");
        assert_eq!(task.get(), TaskStatus::Success);
    }

    pub fn check_task_timeout(&self, task: &SharedTaskStatus, runner: &ThreadRunner) {
        if self.timeout_ms == 0 {
            assert!(
                runner.wait_idle(TASK_TIMEOUT_MS),
                "runner did not become idle"
            );
            self.ui.drain();
            assert_eq!(task.get(), TaskStatus::Pending);
        } else {
            let completed = self.ui.wait_until(
                Duration::from_millis(self.timeout_ms),
                || task.is_done(),
            );
            assert!(!completed, "canceled/deleted task unexpectedly completed");
            assert_eq!(task.get(), TaskStatus::Pending);
        }
    }

    pub fn test_simple_task(&self, threaded: bool) {
        let runner = self.get_runner(threaded);
        let dummy = Dummy::new();
        let ret = SharedTaskStatus::new();
        let ret_ui = ret.clone();

        runner.run_on_thread::<Ctx, _, _>(
            &dummy,
            |ctx| {
                ctx.id = 42;
            },
            move |_, ctx| {
                if ctx.id == 42 {
                    ret_ui.set(TaskStatus::Success);
                } else {
                    ret_ui.set(TaskStatus::Failed);
                }
            },
            None,
        );
        self.check_task_complete(&ret);
    }

    pub fn test_parallel_task(&self, threaded: bool) {
        let runner = self.get_runner(threaded);
        let dummy = Dummy::new();
        let barrier_pre = Arc::new(Barrier::new(3));
        let wait_ms = self.effective_wait_ms();

        let ret1 = SharedTaskStatus::new();
        let ret2 = SharedTaskStatus::new();

        {
            let bp = Arc::clone(&barrier_pre);
            let r1_ml = ret1.clone();
            let r1_ui = ret1.clone();
            runner.run_on_thread::<Ctx, _, _>(
                &dummy,
                move |_| {
                    if !bp.wait(wait_ms) {
                        r1_ml.set(TaskStatus::Failed);
                    }
                },
                move |_, _| {
                    if r1_ui.get() != TaskStatus::Failed {
                        r1_ui.set(TaskStatus::Success);
                    }
                },
                None,
            );
        }

        {
            let bp = Arc::clone(&barrier_pre);
            let r2_ml = ret2.clone();
            let r2_ui = ret2.clone();
            runner.run_on_thread::<Ctx, _, _>(
                &dummy,
                move |_| {
                    if !bp.wait(wait_ms) {
                        r2_ml.set(TaskStatus::Failed);
                    }
                },
                move |_, _| {
                    if r2_ui.get() != TaskStatus::Failed {
                        r2_ui.set(TaskStatus::Success);
                    }
                },
                None,
            );
        }

        assert!(barrier_pre.wait(wait_ms));
        self.check_task_complete(&ret1);
        self.check_task_complete(&ret2);
    }

    pub fn test_parallel_task_queued(&self, threaded: bool) {
        let runner = self.get_runner(threaded);
        let dummy = Dummy::new();
        let barrier_pre = Arc::new(Barrier::new(3));
        let wait_ms = self.effective_wait_ms();

        let ret1 = SharedTaskStatus::new();
        let ret2 = SharedTaskStatus::new();

        {
            let bp = Arc::clone(&barrier_pre);
            let r1_ml = ret1.clone();
            let r1_ui = ret1.clone();
            runner.run_on_thread::<Ctx, _, _>(
                &dummy,
                move |_| {
                    if !bp.wait(wait_ms) {
                        r1_ml.set(TaskStatus::Failed);
                    }
                },
                move |_, _| {
                    if r1_ui.get() != TaskStatus::Failed {
                        r1_ui.set(TaskStatus::Success);
                    }
                },
                Some("queue1"),
            );
        }

        {
            let bp = Arc::clone(&barrier_pre);
            let r2_ml = ret2.clone();
            let r2_ui = ret2.clone();
            runner.run_on_thread::<Ctx, _, _>(
                &dummy,
                move |_| {
                    if !bp.wait(wait_ms) {
                        r2_ml.set(TaskStatus::Failed);
                    }
                },
                move |_, _| {
                    if r2_ui.get() != TaskStatus::Failed {
                        r2_ui.set(TaskStatus::Success);
                    }
                },
                Some("queue2"),
            );
        }

        assert!(barrier_pre.wait(wait_ms));
        self.check_task_complete(&ret1);
        self.check_task_complete(&ret2);
    }

    pub fn test_queued_task(&self, threaded: bool) {
        let runner = self.get_runner(threaded);
        let dummy = Dummy::new();
        let ret = Arc::new(AtomicI32::new(0));

        {
            let r = Arc::clone(&ret);
            runner.run_on_thread::<Ctx, _, _>(
                &dummy,
                |_| {},
                move |_, _| {
                    if r.load(Ordering::SeqCst) != 0 {
                        r.store(-1, Ordering::SeqCst);
                    } else {
                        r.store(1, Ordering::SeqCst);
                    }
                },
                Some("queue"),
            );
        }

        {
            let r = Arc::clone(&ret);
            runner.run_on_thread::<Ctx, _, _>(
                &dummy,
                |_| {},
                move |_, _| {
                    if r.load(Ordering::SeqCst) != 1 {
                        r.store(-2, Ordering::SeqCst);
                    } else {
                        r.store(2, Ordering::SeqCst);
                    }
                },
                Some("queue"),
            );
        }

        {
            let r = Arc::clone(&ret);
            runner.run_on_thread::<Ctx, _, _>(
                &dummy,
                |_| {},
                move |_, _| {
                    if r.load(Ordering::SeqCst) != 2 {
                        r.store(-3, Ordering::SeqCst);
                    } else {
                        r.store(3, Ordering::SeqCst);
                    }
                },
                Some("queue"),
            );
        }

        let reached = self.ui.wait_until(
            Duration::from_millis(self.effective_wait_ms()),
            || ret.load(Ordering::SeqCst) == 3,
        );
        assert!(reached, "queued tasks did not reach 3 sequentially");
        assert_eq!(ret.load(Ordering::SeqCst), 3);
    }

    pub fn test_target_deleted_during_task(&self, threaded: bool) {
        let runner = self.get_runner(threaded);
        let mut dummy = Some(Dummy::new());
        let barrier_pre = Arc::new(Barrier::new(2));
        let barrier_post = Arc::new(Barrier::new(2));
        let wait_ms = self.effective_wait_ms();

        let ret = SharedTaskStatus::new();
        {
            let bp_pre = Arc::clone(&barrier_pre);
            let bp_post = Arc::clone(&barrier_post);
            let r_ml = ret.clone();
            let r_ui = ret.clone();
            runner.run_on_thread::<Ctx, _, _>(
                dummy.as_ref().unwrap(),
                move |_| {
                    if !bp_pre.wait(wait_ms) {
                        r_ml.set(TaskStatus::Failed);
                        return;
                    }
                    if !bp_post.wait(wait_ms) {
                        r_ml.set(TaskStatus::Failed);
                    }
                },
                move |_, _| {
                    r_ui.set(TaskStatus::Failed);
                },
                None,
            );
        }

        assert!(barrier_pre.wait(wait_ms));
        drop(dummy.take());
        assert!(barrier_post.wait(wait_ms));

        self.check_task_timeout(&ret, &runner);
    }

    pub fn test_target_deleted_during_task_queued(&self, threaded: bool) {
        let runner = self.get_runner(threaded);
        let mut dummy = Some(Dummy::new());
        let barrier_pre = Arc::new(Barrier::new(2));
        let barrier_post = Arc::new(Barrier::new(2));
        let wait_ms = self.effective_wait_ms();

        let ret = SharedTaskStatus::new();
        {
            let bp_pre = Arc::clone(&barrier_pre);
            let bp_post = Arc::clone(&barrier_post);
            let r_ml = ret.clone();
            let r_ui = ret.clone();
            runner.run_on_thread::<Ctx, _, _>(
                dummy.as_ref().unwrap(),
                move |_| {
                    if !bp_pre.wait(wait_ms) {
                        r_ml.set(TaskStatus::Failed);
                        return;
                    }
                    if !bp_post.wait(wait_ms) {
                        r_ml.set(TaskStatus::Failed);
                    }
                },
                move |_, _| {
                    r_ui.set(TaskStatus::Failed);
                },
                Some("queued"),
            );
        }

        assert!(barrier_pre.wait(wait_ms));
        drop(dummy.take());
        assert!(barrier_post.wait(wait_ms));

        self.check_task_timeout(&ret, &runner);
    }

    pub fn test_target_deleted_before_start(&self, threaded: bool) {
        let runner = self.get_runner(threaded);
        let mut dummy = Some(Dummy::new());
        let barrier_pre = Arc::new(Barrier::new(2));
        let barrier_post = Arc::new(Barrier::new(2));
        let wait_ms = self.effective_wait_ms();

        let task1_ret = SharedTaskStatus::new();
        let task1_ui_ret = SharedTaskStatus::new();
        let task2_ret = SharedTaskStatus::new();

        runner.set_max_thread_count(1);

        {
            let bp_pre = Arc::clone(&barrier_pre);
            let bp_post = Arc::clone(&barrier_post);
            let t1_ml = task1_ret.clone();
            let t1_ui = task1_ui_ret.clone();
            runner.run_on_thread::<Ctx, _, _>(
                dummy.as_ref().unwrap(),
                move |_| {
                    if !bp_pre.wait(wait_ms) {
                        t1_ml.set(TaskStatus::Failed);
                        return;
                    }
                    if !bp_post.wait(wait_ms) {
                        t1_ml.set(TaskStatus::Failed);
                        return;
                    }
                    t1_ml.set(TaskStatus::Success);
                },
                move |_, _| {
                    t1_ui.set(TaskStatus::Failed);
                },
                None,
            );
        }

        {
            let t2_ml = task2_ret.clone();
            let t2_ui = task2_ret.clone();
            runner.run_on_thread::<Ctx, _, _>(
                dummy.as_ref().unwrap(),
                move |_| {
                    t2_ml.set(TaskStatus::Failed);
                },
                move |_, _| {
                    t2_ui.set(TaskStatus::Failed);
                },
                None,
            );
        }

        assert!(barrier_pre.wait(wait_ms));
        drop(dummy.take());
        assert!(barrier_post.wait(wait_ms));

        self.check_task_complete(&task1_ret);
        self.check_task_timeout(&task2_ret, &runner);
        assert_eq!(task1_ui_ret.get(), TaskStatus::Pending);
    }

    pub fn test_target_deleted_before_start_queued(&self, threaded: bool) {
        let runner = self.get_runner(threaded);
        let mut dummy = Some(Dummy::new());
        let barrier_pre = Arc::new(Barrier::new(2));
        let barrier_post = Arc::new(Barrier::new(2));
        let wait_ms = self.effective_wait_ms();

        let task1_ret = SharedTaskStatus::new();
        let task1_ui_ret = SharedTaskStatus::new();
        let task2_ret = SharedTaskStatus::new();

        {
            let bp_pre = Arc::clone(&barrier_pre);
            let bp_post = Arc::clone(&barrier_post);
            let t1_ml = task1_ret.clone();
            let t1_ui = task1_ui_ret.clone();
            runner.run_on_thread::<Ctx, _, _>(
                dummy.as_ref().unwrap(),
                move |_| {
                    if !bp_pre.wait(wait_ms) {
                        t1_ml.set(TaskStatus::Failed);
                        return;
                    }
                    if !bp_post.wait(wait_ms) {
                        t1_ml.set(TaskStatus::Failed);
                        return;
                    }
                    t1_ml.set(TaskStatus::Success);
                },
                move |_, _| {
                    t1_ui.set(TaskStatus::Failed);
                },
                Some("samequeue"),
            );
        }

        {
            let t2_ml = task2_ret.clone();
            let t2_ui = task2_ret.clone();
            runner.run_on_thread::<Ctx, _, _>(
                dummy.as_ref().unwrap(),
                move |_| {
                    t2_ml.set(TaskStatus::Failed);
                },
                move |_, _| {
                    t2_ui.set(TaskStatus::Failed);
                },
                Some("samequeue"),
            );
        }

        assert!(barrier_pre.wait(wait_ms));
        drop(dummy.take());
        assert!(barrier_post.wait(wait_ms));

        self.check_task_complete(&task1_ret);
        self.check_task_timeout(&task2_ret, &runner);
        assert_eq!(task1_ui_ret.get(), TaskStatus::Pending);
    }

    pub fn test_task_canceled_before_start(&self, threaded: bool) {
        let runner = self.get_runner(threaded);
        let dummy = Dummy::new();
        let barrier_pre = Arc::new(Barrier::new(2));
        let barrier_post = Arc::new(Barrier::new(2));
        let wait_ms = self.effective_wait_ms();

        let task1_ret = SharedTaskStatus::new();
        let task2_ret = SharedTaskStatus::new();

        {
            let bp_pre = Arc::clone(&barrier_pre);
            let bp_post = Arc::clone(&barrier_post);
            let t1_ml = task1_ret.clone();
            let t1_ui = task1_ret.clone();
            runner.run_on_thread::<Ctx, _, _>(
                &dummy,
                move |_| {
                    if !bp_pre.wait(wait_ms) {
                        t1_ml.set(TaskStatus::Failed);
                        return;
                    }
                    if !bp_post.wait(wait_ms) {
                        t1_ml.set(TaskStatus::Failed);
                    }
                },
                move |_, _| {
                    if t1_ui.get() != TaskStatus::Failed {
                        t1_ui.set(TaskStatus::Success);
                    }
                },
                Some("samequeue"),
            );
        }

        let task2 = {
            let t2_ml = task2_ret.clone();
            let t2_ui = task2_ret.clone();
            runner.run_on_thread::<Ctx, _, _>(
                &dummy,
                move |_| {
                    t2_ml.set(TaskStatus::Failed);
                },
                move |_, _| {
                    t2_ui.set(TaskStatus::Failed);
                },
                Some("samequeue"),
            )
        };

        assert!(barrier_pre.wait(wait_ms));
        runner.cancel_task(&dummy, task2);
        assert!(barrier_post.wait(wait_ms));

        self.check_task_complete(&task1_ret);
        self.check_task_timeout(&task2_ret, &runner);
    }

    pub fn test_task_canceled_during_execution(&self, threaded: bool) {
        let runner = self.get_runner(threaded);
        let dummy = Dummy::new();
        let barrier_pre = Arc::new(Barrier::new(2));
        let barrier_post = Arc::new(Barrier::new(2));
        let wait_ms = self.effective_wait_ms();

        let task_ret = SharedTaskStatus::new();
        let task_id = {
            let bp_pre = Arc::clone(&barrier_pre);
            let bp_post = Arc::clone(&barrier_post);
            let tr_ml = task_ret.clone();
            let tr_ui = task_ret.clone();
            runner.run_on_thread::<Ctx, _, _>(
                &dummy,
                move |_| {
                    if !bp_pre.wait(wait_ms) {
                        tr_ml.set(TaskStatus::Failed);
                        return;
                    }
                    if !bp_post.wait(wait_ms) {
                        tr_ml.set(TaskStatus::Failed);
                    }
                },
                move |_, _| {
                    tr_ui.set(TaskStatus::Failed);
                },
                None,
            )
        };

        assert!(barrier_pre.wait(wait_ms));
        runner.cancel_task(&dummy, task_id);
        assert!(barrier_post.wait(wait_ms));

        self.check_task_timeout(&task_ret, &runner);
    }

    pub fn test_task_canceled_during_execution_queued(&self, threaded: bool) {
        let runner = self.get_runner(threaded);
        let dummy = Dummy::new();
        let barrier_pre = Arc::new(Barrier::new(2));
        let barrier_post = Arc::new(Barrier::new(2));
        let wait_ms = self.effective_wait_ms();

        let task_ret = SharedTaskStatus::new();
        let task_id = {
            let bp_pre = Arc::clone(&barrier_pre);
            let bp_post = Arc::clone(&barrier_post);
            let tr_ml = task_ret.clone();
            let tr_ui = task_ret.clone();
            runner.run_on_thread::<Ctx, _, _>(
                &dummy,
                move |_| {
                    if !bp_pre.wait(wait_ms) {
                        tr_ml.set(TaskStatus::Failed);
                        return;
                    }
                    if !bp_post.wait(wait_ms) {
                        tr_ml.set(TaskStatus::Failed);
                    }
                },
                move |_, _| {
                    tr_ui.set(TaskStatus::Failed);
                },
                Some("queued"),
            )
        };

        assert!(barrier_pre.wait(wait_ms));
        runner.cancel_task(&dummy, task_id);
        assert!(barrier_post.wait(wait_ms));

        self.check_task_timeout(&task_ret, &runner);
    }

    pub fn test_runner_destroyed_during_execution(&self, threaded: bool) {
        let runner = self.get_runner(threaded);
        let dummy = Dummy::new();
        let barrier_pre = Arc::new(Barrier::new(2));
        let barrier_post = Arc::new(Barrier::new(2));
        let wait_ms = self.effective_wait_ms();

        let task_ret = SharedTaskStatus::new();
        {
            let bp_pre = Arc::clone(&barrier_pre);
            let bp_post = Arc::clone(&barrier_post);
            let tr_ml = task_ret.clone();
            let tr_ui = task_ret.clone();
            runner.run_on_thread::<Ctx, _, _>(
                &dummy,
                move |_| {
                    if !bp_pre.wait(wait_ms) {
                        tr_ml.set(TaskStatus::Failed);
                        return;
                    }
                    if !bp_post.wait(wait_ms) {
                        tr_ml.set(TaskStatus::Failed);
                    }
                },
                move |_, _| {
                    tr_ui.set(TaskStatus::Failed);
                },
                None,
            );
        }

        assert!(barrier_pre.wait(wait_ms));
        self.destroy_in_runner_thread(&runner);
        assert!(barrier_post.wait(wait_ms));

        self.check_task_timeout(&task_ret, &runner);
    }

    pub fn test_runner_destroyed_during_execution_queued(&self, threaded: bool) {
        let runner = self.get_runner(threaded);
        let dummy = Dummy::new();
        let barrier_pre = Arc::new(Barrier::new(2));
        let barrier_post = Arc::new(Barrier::new(2));
        let wait_ms = self.effective_wait_ms();

        let task_ret = SharedTaskStatus::new();
        {
            let bp_pre = Arc::clone(&barrier_pre);
            let bp_post = Arc::clone(&barrier_post);
            let tr_ml = task_ret.clone();
            let tr_ui = task_ret.clone();
            runner.run_on_thread::<Ctx, _, _>(
                &dummy,
                move |_| {
                    if !bp_pre.wait(wait_ms) {
                        tr_ml.set(TaskStatus::Failed);
                        return;
                    }
                    if !bp_post.wait(wait_ms) {
                        tr_ml.set(TaskStatus::Failed);
                    }
                },
                move |_, _| {
                    tr_ui.set(TaskStatus::Failed);
                },
                Some("queue"),
            );
        }

        assert!(barrier_pre.wait(wait_ms));
        self.destroy_in_runner_thread(&runner);
        assert!(barrier_post.wait(wait_ms));

        self.check_task_timeout(&task_ret, &runner);
    }

    pub fn test_nested_task(&self, threaded: bool) {
        let runner = self.get_runner(threaded);
        let dummy = Arc::new(Dummy::new());
        let task_ret = SharedTaskStatus::new();

        let runner_cb = Arc::clone(&runner);
        let dummy_cb = Arc::clone(&dummy);
        let ret_cb = task_ret.clone();

        runner.run_on_thread::<Ctx, _, _>(
            &dummy,
            |ctx| {
                ctx.id = 1;
            },
            move |_, ctx| {
                if ctx.id != 1 {
                    ret_cb.set(TaskStatus::Failed);
                    return;
                }
                let ret_inner = ret_cb.clone();
                runner_cb.run_on_thread::<Ctx, _, _>(
                    &dummy_cb,
                    |ctx| {
                        ctx.id = 2;
                    },
                    move |_, ctx| {
                        ret_inner.set(if ctx.id == 2 {
                            TaskStatus::Success
                        } else {
                            TaskStatus::Failed
                        });
                    },
                    None,
                );
            },
            None,
        );
        self.check_task_complete(&task_ret);
    }

    pub fn test_nested_task_queued(&self, threaded: bool) {
        let runner = self.get_runner(threaded);
        let dummy = Arc::new(Dummy::new());
        let task_ret = SharedTaskStatus::new();

        let runner_cb = Arc::clone(&runner);
        let dummy_cb = Arc::clone(&dummy);
        let ret_cb = task_ret.clone();

        runner.run_on_thread::<Ctx, _, _>(
            &dummy,
            |ctx| {
                ctx.id = 1;
            },
            move |_, ctx| {
                if ctx.id != 1 {
                    ret_cb.set(TaskStatus::Failed);
                    return;
                }
                let ret_inner = ret_cb.clone();
                runner_cb.run_on_thread::<Ctx, _, _>(
                    &dummy_cb,
                    |ctx| {
                        ctx.id = 2;
                    },
                    move |_, ctx| {
                        ret_inner.set(if ctx.id == 2 {
                            TaskStatus::Success
                        } else {
                            TaskStatus::Failed
                        });
                    },
                    Some("queue"),
                );
            },
            Some("queue"),
        );
        self.check_task_complete(&task_ret);
    }

    /// Runs the full upstream test matrix across both `same thread` (`false`)
    /// and `different thread` (`true`) configurations.
    pub fn run_all(&mut self) -> VlcResult<()> {
        for &threaded in &[false, true] {
            let cases: [fn(&TestThreadRunner, bool); 15] = [
                TestThreadRunner::test_simple_task,
                TestThreadRunner::test_parallel_task,
                TestThreadRunner::test_parallel_task_queued,
                TestThreadRunner::test_queued_task,
                TestThreadRunner::test_target_deleted_during_task,
                TestThreadRunner::test_target_deleted_during_task_queued,
                TestThreadRunner::test_target_deleted_before_start,
                TestThreadRunner::test_target_deleted_before_start_queued,
                TestThreadRunner::test_task_canceled_before_start,
                TestThreadRunner::test_task_canceled_during_execution,
                TestThreadRunner::test_task_canceled_during_execution_queued,
                TestThreadRunner::test_runner_destroyed_during_execution,
                TestThreadRunner::test_runner_destroyed_during_execution_queued,
                TestThreadRunner::test_nested_task,
                TestThreadRunner::test_nested_task_queued,
            ];
            for case in cases {
                self.init()?;
                case(self, threaded);
                self.cleanup();
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_barrier_contract() {
        assert_eq!(TASK_TIMEOUT_MS, 300);
        assert_eq!(TASK_TIMEOUT_TICK, vlc_tick_from_ms(300));
        assert_eq!(ms_from_vlc_tick(TASK_TIMEOUT_TICK), 300);

        let b_timeout = Barrier::new(2);
        assert!(!b_timeout.wait(0));
        assert_eq!(b_timeout.wait_tick(0), Err(VlcError::Timeout));

        let b_pair = Arc::new(Barrier::new(2));
        let b_worker = Arc::clone(&b_pair);
        let h = thread::spawn(move || b_worker.wait(TASK_TIMEOUT_MS));
        assert!(b_pair.wait(TASK_TIMEOUT_MS));
        assert!(h.join().unwrap());
    }

    #[test]
    fn simple_parallel_queued_and_nested_tasks() {
        let mut harness = TestThreadRunner::with_timeout(0);
        for &threaded in &[false, true] {
            harness.init().unwrap();
            harness.test_simple_task(threaded);
            harness.cleanup();

            harness.init().unwrap();
            harness.test_parallel_task(threaded);
            harness.cleanup();

            harness.init().unwrap();
            harness.test_parallel_task_queued(threaded);
            harness.cleanup();

            harness.init().unwrap();
            harness.test_queued_task(threaded);
            harness.cleanup();

            harness.init().unwrap();
            harness.test_nested_task(threaded);
            harness.cleanup();

            harness.init().unwrap();
            harness.test_nested_task_queued(threaded);
            harness.cleanup();
        }
    }

    #[test]
    fn target_deletion_scenarios() {
        let mut harness = TestThreadRunner::with_timeout(0);
        for &threaded in &[false, true] {
            harness.init().unwrap();
            harness.test_target_deleted_during_task(threaded);
            harness.cleanup();

            harness.init().unwrap();
            harness.test_target_deleted_during_task_queued(threaded);
            harness.cleanup();

            harness.init().unwrap();
            harness.test_target_deleted_before_start(threaded);
            harness.cleanup();

            harness.init().unwrap();
            harness.test_target_deleted_before_start_queued(threaded);
            harness.cleanup();
        }
    }

    #[test]
    fn cancel_and_destroy_scenarios() {
        let mut harness = TestThreadRunner::with_timeout(0);
        for &threaded in &[false, true] {
            harness.init().unwrap();
            harness.test_task_canceled_before_start(threaded);
            harness.cleanup();

            harness.init().unwrap();
            harness.test_task_canceled_during_execution(threaded);
            harness.cleanup();

            harness.init().unwrap();
            harness.test_task_canceled_during_execution_queued(threaded);
            harness.cleanup();

            harness.init().unwrap();
            harness.test_runner_destroyed_during_execution(threaded);
            harness.cleanup();

            harness.init().unwrap();
            harness.test_runner_destroyed_during_execution_queued(threaded);
            harness.cleanup();
        }
    }
}
