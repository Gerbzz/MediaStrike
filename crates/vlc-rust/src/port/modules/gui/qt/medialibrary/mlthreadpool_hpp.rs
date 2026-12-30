//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlthreadpool.hpp`
//! (with behavioral parity to `mlthreadpool.cpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/medialibrary/mlthreadpool.hpp`
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - Upstream license: GPL-2.0-or-later / LGPL-2.1-or-later (MediaStrike crate license)
//!
//! Provides [`ThreadRunner`], [`RunOnThreadBaseRunner`], [`RunOnThreadRunner`],
//! and [`MLTaskStatus`] for executing medialibrary tasks on a bounded worker
//! thread pool (with optional named serial queues) and dispatching completion
//! callbacks back to the UI target context.

use crate::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Completion status of a medialibrary runner task (`ThreadRunner::MLTaskStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum MLTaskStatus {
    /// Task completed normally (`ML_TASK_STATUS_SUCCEED`).
    Succeed = 0,
    /// Task was canceled before execution (`ML_TASK_STATUS_CANCELED`).
    Canceled = 1,
}

impl MLTaskStatus {
    /// Upstream constant alias `ML_TASK_STATUS_SUCCEED`.
    pub const ML_TASK_STATUS_SUCCEED: Self = Self::Succeed;
    /// Upstream constant alias `ML_TASK_STATUS_CANCELED`.
    pub const ML_TASK_STATUS_CANCELED: Self = Self::Canceled;

    /// Converts a raw integer status code into [`MLTaskStatus`].
    pub const fn from_raw(status: i32) -> Option<Self> {
        match status {
            0 => Some(Self::Succeed),
            1 => Some(Self::Canceled),
            _ => None,
        }
    }
}

/// Identifier representing the UI target object (`const QObject*`) owning tasks.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct TargetObjectId(pub u64);

impl From<u64> for TargetObjectId {
    fn from(id: u64) -> Self {
        Self(id)
    }
}

impl From<usize> for TargetObjectId {
    fn from(id: usize) -> Self {
        Self(id as u64)
    }
}

/// Callback wrapper for dispatching UI completion closures onto a target thread.
pub type UiDispatcher = Arc<dyn Fn(Box<dyn FnOnce() + Send>) + Send + Sync>;

/// Abstract runner interface mirroring `RunOnThreadBaseRunner` (`QObject` + `QRunnable`).
pub trait RunOnThreadBaseRunner: Send + Sync {
    /// Returns the unique task identifier assigned by [`ThreadRunner`].
    fn task_id(&self) -> u64;

    /// Returns the owning target object identifier.
    fn target(&self) -> TargetObjectId;

    /// Executes the background medialibrary work and returns its completion status.
    fn run(&self) -> MLTaskStatus;

    /// Executes the UI completion callback on the target thread.
    fn run_ui_callback(&self);

    /// Marks this task as canceled so it will not invoke `ml_fun` if not yet started.
    fn cancel(&self);

    /// Returns whether this task has been marked canceled.
    fn is_canceled(&self) -> bool;
}

type MlTaskFn<Ctx> = Box<dyn FnOnce(&mut Ctx) + Send>;
type UiTaskFn<Ctx> = Box<dyn FnOnce(u64, &mut Ctx) + Send>;

/// Typed runnable task mirroring `template<typename Ctx> RunOnThreadRunner`.
pub struct RunOnThreadRunner<Ctx> {
    canceled: AtomicBool,
    task_id: u64,
    ctx: Mutex<Ctx>,
    obj: TargetObjectId,
    ml_fun: Mutex<Option<MlTaskFn<Ctx>>>,
    ui_fun: Mutex<Option<UiTaskFn<Ctx>>>,
}

impl<Ctx> RunOnThreadRunner<Ctx>
where
    Ctx: Default + Send + 'static,
{
    /// Creates a new typed runner with a default-constructed `Ctx`.
    pub fn new<F, U>(task_id: u64, obj: TargetObjectId, ml_fun: F, ui_fun: U) -> Self
    where
        F: FnOnce(&mut Ctx) + Send + 'static,
        U: FnOnce(u64, &mut Ctx) + Send + 'static,
    {
        Self {
            canceled: AtomicBool::new(false),
            task_id,
            ctx: Mutex::new(Ctx::default()),
            obj,
            ml_fun: Mutex::new(Some(Box::new(ml_fun))),
            ui_fun: Mutex::new(Some(Box::new(ui_fun))),
        }
    }

    /// Executes `ml_fun(&mut ctx)` unless canceled beforehand.
    pub fn run(&self) -> MLTaskStatus {
        if self.canceled.load(Ordering::Acquire) {
            return MLTaskStatus::Canceled;
        }
        if let Some(ml_fun) = self.ml_fun.lock().ok().and_then(|mut guard| guard.take()) {
            if let Ok(mut ctx) = self.ctx.lock() {
                ml_fun(&mut ctx);
            }
        }
        MLTaskStatus::Succeed
    }

    /// Executes `ui_fun(task_id, &mut ctx)`.
    pub fn run_ui_callback(&self) {
        if let Some(ui_fun) = self.ui_fun.lock().ok().and_then(|mut guard| guard.take()) {
            if let Ok(mut ctx) = self.ctx.lock() {
                ui_fun(self.task_id, &mut ctx);
            }
        }
    }

    /// Marks the runner as canceled.
    pub fn cancel(&self) {
        self.canceled.store(true, Ordering::Release);
    }

    /// Returns `true` if [`cancel`](Self::cancel) was called.
    pub fn is_canceled(&self) -> bool {
        self.canceled.load(Ordering::Acquire)
    }

    /// Returns the assigned task ID.
    pub fn task_id(&self) -> u64 {
        self.task_id
    }

    /// Returns the owning target object ID.
    pub fn target(&self) -> TargetObjectId {
        self.obj
    }
}

impl<Ctx> RunOnThreadBaseRunner for RunOnThreadRunner<Ctx>
where
    Ctx: Default + Send + 'static,
{
    fn task_id(&self) -> u64 {
        RunOnThreadRunner::task_id(self)
    }

    fn target(&self) -> TargetObjectId {
        RunOnThreadRunner::target(self)
    }

    fn run(&self) -> MLTaskStatus {
        RunOnThreadRunner::run(self)
    }

    fn run_ui_callback(&self) {
        RunOnThreadRunner::run_ui_callback(self);
    }

    fn cancel(&self) {
        RunOnThreadRunner::cancel(self);
    }

    fn is_canceled(&self) -> bool {
        RunOnThreadRunner::is_canceled(self)
    }
}

enum PoolJob {
    UserTask(Arc<dyn RunOnThreadBaseRunner>),
    SerialQueue {
        queue_name: String,
        core: Weak<ThreadRunnerCore>,
    },
}

struct RunnerState {
    shutting_down: bool,
    next_task_id: u64,
    running_tasks: HashMap<u64, Arc<dyn RunOnThreadBaseRunner>>,
    object_tasks: HashMap<TargetObjectId, HashSet<u64>>,
    in_flight_callbacks: usize,
    ui_dispatcher: Option<UiDispatcher>,
}

struct SerialState {
    queues: BTreeMap<String, VecDeque<Arc<dyn RunOnThreadBaseRunner>>>,
    active_queues: HashSet<String>,
}

struct PoolState {
    max_threads: usize,
    live_workers: usize,
    busy_workers: usize,
    shutdown: bool,
    queue: VecDeque<PoolJob>,
}

// Lock acquisition order: `state` -> `serial` -> `pool`.
struct ThreadRunnerCore {
    state: Mutex<RunnerState>,
    serial: Mutex<SerialState>,
    pool: Mutex<PoolState>,
    job_cv: Condvar,
    idle_cv: Condvar,
    workers: Mutex<Vec<JoinHandle<()>>>,
}

impl ThreadRunnerCore {
    fn new(default_threads: usize) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(RunnerState {
                shutting_down: false,
                next_task_id: 1,
                running_tasks: HashMap::new(),
                object_tasks: HashMap::new(),
                in_flight_callbacks: 0,
                ui_dispatcher: None,
            }),
            serial: Mutex::new(SerialState {
                queues: BTreeMap::new(),
                active_queues: HashSet::new(),
            }),
            pool: Mutex::new(PoolState {
                max_threads: default_threads.max(1),
                live_workers: 0,
                busy_workers: 0,
                shutdown: false,
                queue: VecDeque::new(),
            }),
            job_cv: Condvar::new(),
            idle_cv: Condvar::new(),
            workers: Mutex::new(Vec::new()),
        })
    }

    fn ensure_workers_locked(self: &Arc<Self>, pool: &mut PoolState) {
        if pool.shutdown {
            return;
        }
        let desired = (pool.busy_workers + pool.queue.len()).min(pool.max_threads);
        while pool.live_workers < desired {
            pool.live_workers += 1;
            let core = Arc::clone(self);
            let handle = thread::Builder::new()
                .name("ml-thread-runner".to_string())
                .spawn(move || worker_loop(core))
                .expect("failed to spawn ThreadRunner worker thread");
            if let Ok(mut workers) = self.workers.lock() {
                workers.push(handle);
            }
        }
    }

    fn start_task(self: &Arc<Self>, task: Arc<dyn RunOnThreadBaseRunner>, queue: Option<&str>) {
        match queue {
            None => {
                if let Ok(mut pool) = self.pool.lock() {
                    pool.queue.push_back(PoolJob::UserTask(task));
                    self.ensure_workers_locked(&mut pool);
                    self.job_cv.notify_one();
                }
            }
            Some(queue_name) => {
                let mut serial = match self.serial.lock() {
                    Ok(g) => g,
                    Err(_) => return,
                };
                serial
                    .queues
                    .entry(queue_name.to_string())
                    .or_default()
                    .push_back(task);
                if serial.active_queues.insert(queue_name.to_string()) {
                    if let Ok(mut pool) = self.pool.lock() {
                        pool.queue.push_back(PoolJob::SerialQueue {
                            queue_name: queue_name.to_string(),
                            core: Arc::downgrade(self),
                        });
                        self.ensure_workers_locked(&mut pool);
                        self.job_cv.notify_one();
                    }
                }
            }
        }
    }

    fn try_take(&self, task_id: u64) -> bool {
        if let Ok(mut serial_guard) = self.serial.lock() {
            let serial = &mut *serial_guard;
            let mut removed = false;
            let mut empty_queue: Option<String> = None;
            for (qname, queue) in &mut serial.queues {
                if let Some(pos) = queue.iter().position(|t| t.task_id() == task_id) {
                    queue.remove(pos);
                    if queue.is_empty() && !serial.active_queues.contains(qname) {
                        empty_queue = Some(qname.clone());
                    }
                    removed = true;
                    break;
                }
            }
            if let Some(empty_q) = empty_queue {
                serial.queues.remove(&empty_q);
            }
            if removed {
                return true;
            }
        }

        if let Ok(mut pool) = self.pool.lock() {
            if let Some(pos) = pool.queue.iter().position(|job| match job {
                PoolJob::UserTask(t) => t.task_id() == task_id,
                PoolJob::SerialQueue { .. } => false,
            }) {
                pool.queue.remove(pos);
                return true;
            }
        }

        false
    }

    fn get_next_task_from_queue(&self, queue_name: &str) -> Option<Arc<dyn RunOnThreadBaseRunner>> {
        let mut serial = self.serial.lock().ok()?;
        let task = serial.queues.get_mut(queue_name).and_then(|q| q.pop_front());
        if task.is_none() {
            serial.queues.remove(queue_name);
            serial.active_queues.remove(queue_name);
        }
        task
    }

    fn finish_serial_queue_step(self: &Arc<Self>, queue_name: &str) {
        let shutting_down = self
            .state
            .lock()
            .map(|s| s.shutting_down)
            .unwrap_or(true);

        if let Ok(mut serial) = self.serial.lock() {
            let has_more = !shutting_down
                && serial
                    .queues
                    .get(queue_name)
                    .is_some_and(|q| !q.is_empty());

            if has_more {
                if let Ok(mut pool) = self.pool.lock() {
                    if !pool.shutdown {
                        pool.queue.push_back(PoolJob::SerialQueue {
                            queue_name: queue_name.to_string(),
                            core: Arc::downgrade(self),
                        });
                        self.ensure_workers_locked(&mut pool);
                        self.job_cv.notify_one();
                        return;
                    }
                }
            }

            if serial.queues.get(queue_name).is_none_or(|q| q.is_empty()) {
                serial.queues.remove(queue_name);
            }
            serial.active_queues.remove(queue_name);
        }

        let _state_guard = self.state.lock();
        self.idle_cv.notify_all();
    }

    fn run_on_thread_done(self: &Arc<Self>, runner: Arc<dyn RunOnThreadBaseRunner>, status: MLTaskStatus) {
        let task_id = runner.task_id();
        let target = runner.target();

        let (dispatcher, should_invoke) = {
            let mut state = match self.state.lock() {
                Ok(g) => g,
                Err(_) => return,
            };

            if state.running_tasks.remove(&task_id).is_none() {
                self.idle_cv.notify_all();
                return;
            }

            if let Some(ids) = state.object_tasks.get_mut(&target) {
                ids.remove(&task_id);
                if ids.is_empty() {
                    state.object_tasks.remove(&target);
                }
            }

            if state.shutting_down || status != MLTaskStatus::Succeed {
                self.idle_cv.notify_all();
                return;
            }

            state.in_flight_callbacks += 1;
            (state.ui_dispatcher.clone(), true)
        };

        if should_invoke {
            let core = Arc::clone(self);
            let invoke = move || {
                struct CallbackGuard(Arc<ThreadRunnerCore>);
                impl Drop for CallbackGuard {
                    fn drop(&mut self) {
                        if let Ok(mut state) = self.0.state.lock() {
                            state.in_flight_callbacks = state.in_flight_callbacks.saturating_sub(1);
                        }
                        self.0.idle_cv.notify_all();
                    }
                }

                let _guard = CallbackGuard(core);
                runner.run_ui_callback();
            };

            if let Some(dispatch) = dispatcher {
                dispatch(Box::new(invoke));
            } else {
                invoke();
            }
        }
    }
}

fn worker_loop(core: Arc<ThreadRunnerCore>) {
    loop {
        let job = {
            let mut pool = match core.pool.lock() {
                Ok(g) => g,
                Err(_) => return,
            };

            loop {
                if pool.shutdown {
                    pool.live_workers = pool.live_workers.saturating_sub(1);
                    return;
                }

                if pool.busy_workers < pool.max_threads {
                    if let Some(job) = pool.queue.pop_front() {
                        pool.busy_workers += 1;
                        break job;
                    }
                }

                if pool.queue.is_empty() && pool.live_workers > pool.max_threads {
                    pool.live_workers = pool.live_workers.saturating_sub(1);
                    return;
                }

                let (guard, _) = match core.job_cv.wait_timeout(pool, Duration::from_millis(25)) {
                    Ok(res) => res,
                    Err(_) => return,
                };
                pool = guard;
            }
        };

        match job {
            PoolJob::UserTask(task) => {
                let status = task.run();
                core.run_on_thread_done(task, status);
            }
            PoolJob::SerialQueue { queue_name, core: weak } => {
                if let Some(strong) = weak.upgrade() {
                    if let Some(task) = strong.get_next_task_from_queue(&queue_name) {
                        let status = task.run();
                        strong.run_on_thread_done(task, status);
                    }
                    strong.finish_serial_queue_step(&queue_name);
                }
            }
        }

        if let Ok(mut pool) = core.pool.lock() {
            pool.busy_workers = pool.busy_workers.saturating_sub(1);
            core.job_cv.notify_all();
        }
        let _state_guard = core.state.lock();
        core.idle_cv.notify_all();
    }
}

/// Thread pool and serial-queue coordinator mirroring `ThreadRunner`.
pub struct ThreadRunner {
    core: Arc<ThreadRunnerCore>,
}

impl Default for ThreadRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl ThreadRunner {
    /// Upstream `ML_TASK_STATUS_SUCCEED` constant.
    pub const ML_TASK_STATUS_SUCCEED: MLTaskStatus = MLTaskStatus::Succeed;
    /// Upstream `ML_TASK_STATUS_CANCELED` constant.
    pub const ML_TASK_STATUS_CANCELED: MLTaskStatus = MLTaskStatus::Canceled;

    /// Creates a new `ThreadRunner` with default max threads clamped to `[1, 4]`,
    /// matching `std::clamp(QThread::idealThreadCount() - 1, 1, 4)`.
    pub fn new() -> Self {
        let ideal = thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(2);
        let default_threads = ideal.saturating_sub(1).clamp(1, 4);
        Self {
            core: ThreadRunnerCore::new(default_threads),
        }
    }

    /// Sets the maximum number of concurrent worker threads (`setMaxThreadCount`).
    pub fn set_max_thread_count(&self, thread_count: usize) {
        if let Ok(mut pool) = self.core.pool.lock() {
            pool.max_threads = thread_count.max(1);
            self.core.ensure_workers_locked(&mut pool);
            self.core.job_cv.notify_all();
        }
    }

    /// Returns the configured maximum worker thread count.
    pub fn max_thread_count(&self) -> usize {
        self.core
            .pool
            .lock()
            .map(|p| p.max_threads)
            .unwrap_or(1)
    }

    /// Installs an optional UI dispatcher for running `ui_fun` on a specific UI loop.
    pub fn set_ui_dispatcher<F>(&self, dispatcher: F)
    where
        F: Fn(Box<dyn FnOnce() + Send>) + Send + Sync + 'static,
    {
        if let Ok(mut state) = self.core.state.lock() {
            state.ui_dispatcher = Some(Arc::new(dispatcher));
        }
    }

    /// Initiates shutdown, cancels and removes queued tasks, and rejects new submissions.
    pub fn destroy(&self) {
        if let Ok(mut state) = self.core.state.lock() {
            state.shutting_down = true;
            let mut to_remove = Vec::new();
            for (&task_id, task) in &state.running_tasks {
                if self.core.try_take(task_id) {
                    task.cancel();
                    to_remove.push((task_id, task.target()));
                }
            }
            for (task_id, target) in to_remove {
                state.running_tasks.remove(&task_id);
                if let Some(ids) = state.object_tasks.get_mut(&target) {
                    ids.remove(&task_id);
                    if ids.is_empty() {
                        state.object_tasks.remove(&target);
                    }
                }
            }
        }
        self.core.idle_cv.notify_all();
    }

    /// Cancels a previously scheduled task belonging to `object`.
    ///
    /// Returns `true` if the task was still tracked and canceled.
    pub fn cancel_task(&self, object: impl Into<TargetObjectId>, task_id: u64) -> bool {
        if task_id == 0 {
            return false;
        }
        let object = object.into();
        let mut state = match self.core.state.lock() {
            Ok(g) => g,
            Err(_) => return false,
        };
        let Some(task) = state.running_tasks.remove(&task_id) else {
            return false;
        };
        task.cancel();
        let _ = self.core.try_take(task_id);
        if let Some(ids) = state.object_tasks.get_mut(&object) {
            ids.remove(&task_id);
            if ids.is_empty() {
                state.object_tasks.remove(&object);
            }
        }
        self.core.idle_cv.notify_all();
        true
    }

    /// Handles destruction of a UI target object (`runOnThreadTargetDestroyed`),
    /// canceling and removing all tasks associated with `object`.
    pub fn target_destroyed(&self, object: impl Into<TargetObjectId>) -> usize {
        let object = object.into();
        let mut state = match self.core.state.lock() {
            Ok(g) => g,
            Err(_) => return 0,
        };
        let Some(task_ids) = state.object_tasks.remove(&object) else {
            return 0;
        };
        let count = task_ids.len();
        for task_id in task_ids {
            if let Some(task) = state.running_tasks.remove(&task_id) {
                task.cancel();
                let _ = self.core.try_take(task_id);
            }
        }
        self.core.idle_cv.notify_all();
        count
    }

    /// Schedules `ml_fun` on the thread pool (or named serial `queue`) and `ui_fun` on completion.
    ///
    /// Returns the assigned non-zero `task_id`, or `0` if [`destroy`](Self::destroy) has been called.
    pub fn run_on_thread<Ctx, F, U>(
        &self,
        obj: impl Into<TargetObjectId>,
        ml_fun: F,
        ui_fun: U,
        queue: Option<&str>,
    ) -> u64
    where
        Ctx: Default + Send + 'static,
        F: FnOnce(&mut Ctx) + Send + 'static,
        U: FnOnce(u64, &mut Ctx) + Send + 'static,
    {
        let obj = obj.into();
        let mut state = match self.core.state.lock() {
            Ok(g) => g,
            Err(_) => return 0,
        };

        if state.shutting_down {
            return 0;
        }

        let task_id = state.next_task_id;
        state.next_task_id = state.next_task_id.saturating_add(1);

        let runner: Arc<dyn RunOnThreadBaseRunner> =
            Arc::new(RunOnThreadRunner::new(task_id, obj, ml_fun, ui_fun));
        state.running_tasks.insert(task_id, Arc::clone(&runner));
        state.object_tasks.entry(obj).or_default().insert(task_id);

        self.core.start_task(runner, queue);
        task_id
    }

    /// Returns whether [`destroy`](Self::destroy) has been initiated.
    pub fn is_shutting_down(&self) -> bool {
        self.core
            .state
            .lock()
            .map(|s| s.shutting_down)
            .unwrap_or(true)
    }

    /// Returns the number of currently tracked (pending or executing) tasks.
    pub fn running_task_count(&self) -> usize {
        self.core
            .state
            .lock()
            .map(|s| s.running_tasks.len())
            .unwrap_or(0)
    }

    /// Returns the number of tasks currently queued in the named serial queue.
    pub fn queued_serial_task_count(&self, queue: &str) -> usize {
        self.core
            .serial
            .lock()
            .ok()
            .and_then(|s| s.queues.get(queue).map(VecDeque::len))
            .unwrap_or(0)
    }

    /// Waits up to `timeout` until all submitted tasks and UI callbacks have completed.
    pub fn wait_idle(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut state = match self.core.state.lock() {
            Ok(g) => g,
            Err(_) => return false,
        };

        loop {
            let serial_idle = self
                .core
                .serial
                .lock()
                .map(|s| s.active_queues.is_empty() && s.queues.is_empty())
                .unwrap_or(true);
            let pool_idle = self
                .core
                .pool
                .lock()
                .map(|p| p.queue.is_empty() && p.busy_workers == 0)
                .unwrap_or(true);

            if state.running_tasks.is_empty()
                && state.in_flight_callbacks == 0
                && serial_idle
                && pool_idle
            {
                return true;
            }

            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let remaining = deadline.saturating_duration_since(now);
            let (next_state, wait_res) = match self.core.idle_cv.wait_timeout(state, remaining) {
                Ok(res) => res,
                Err(_) => return false,
            };
            state = next_state;
            if wait_res.timed_out() && Instant::now() >= deadline {
                let serial_idle = self
                    .core
                    .serial
                    .lock()
                    .map(|s| s.active_queues.is_empty() && s.queues.is_empty())
                    .unwrap_or(true);
                let pool_idle = self
                    .core
                    .pool
                    .lock()
                    .map(|p| p.queue.is_empty() && p.busy_workers == 0)
                    .unwrap_or(true);
                return state.running_tasks.is_empty()
                    && state.in_flight_callbacks == 0
                    && serial_idle
                    && pool_idle;
            }
        }
    }
}

impl Drop for ThreadRunner {
    fn drop(&mut self) {
        self.destroy();
        if let Ok(mut pool) = self.core.pool.lock() {
            pool.shutdown = true;
            pool.queue.clear();
        }
        self.core.job_cv.notify_all();

        let handles = if let Ok(mut workers) = self.core.workers.lock() {
            std::mem::take(&mut *workers)
        } else {
            Vec::new()
        };
        for handle in handles {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[derive(Default)]
    struct TestCtx {
        sum: i32,
        label: String,
    }

    #[test]
    fn test_run_on_thread_and_ui_callback() {
        let runner = ThreadRunner::new();
        let observed = Arc::new(Mutex::new(None::<(u64, i32, String)>));
        let observed_cb = Arc::clone(&observed);

        let task_id = runner.run_on_thread(
            1u64,
            |ctx: &mut TestCtx| {
                ctx.sum = 21 + 21;
                ctx.label = "ml_done".to_string();
            },
            move |id, ctx| {
                *observed_cb.lock().unwrap() = Some((id, ctx.sum, ctx.label.clone()));
            },
            None,
        );

        assert!(task_id >= 1);
        assert!(runner.wait_idle(Duration::from_secs(2)));
        assert_eq!(runner.running_task_count(), 0);
        assert_eq!(
            *observed.lock().unwrap(),
            Some((task_id, 42, "ml_done".to_string()))
        );
    }

    #[test]
    fn test_serial_queue_preserves_fifo_order() {
        let runner = ThreadRunner::new();
        runner.set_max_thread_count(4);

        let order = Arc::new(Mutex::new(Vec::<usize>::new()));
        let ui_count = Arc::new(AtomicUsize::new(0));

        for idx in 0..6usize {
            let order_ml = Arc::clone(&order);
            let ui_cnt = Arc::clone(&ui_count);
            runner.run_on_thread(
                10u64,
                move |ctx: &mut TestCtx| {
                    ctx.sum = idx as i32;
                    order_ml.lock().unwrap().push(idx);
                },
                move |_id, _ctx| {
                    ui_cnt.fetch_add(1, Ordering::SeqCst);
                },
                Some("artwork_queue"),
            );
        }

        assert!(runner.wait_idle(Duration::from_secs(2)));
        assert_eq!(*order.lock().unwrap(), vec![0, 1, 2, 3, 4, 5]);
        assert_eq!(ui_count.load(Ordering::SeqCst), 6);
    }

    #[test]
    fn test_cancel_task_and_target_destroyed() {
        let runner = ThreadRunner::new();
        runner.set_max_thread_count(1);

        let gate = Arc::new((Mutex::new((false, false)), Condvar::new()));
        let gate_task1 = Arc::clone(&gate);
        let ran_tasks = Arc::new(Mutex::new(Vec::<u64>::new()));

        let ran1 = Arc::clone(&ran_tasks);
        let t1 = runner.run_on_thread(
            1u64,
            move |_ctx: &mut TestCtx| {
                let (lock, cv) = &*gate_task1;
                let mut state = lock.lock().unwrap();
                state.0 = true; // started
                cv.notify_all();
                let (mut guard, _) = cv
                    .wait_timeout_while(state, Duration::from_secs(2), |s| !s.1)
                    .unwrap();
                guard.0 = true;
            },
            move |id, _ctx| {
                ran1.lock().unwrap().push(id);
            },
            None,
        );

        // Wait deterministically until Task 1 is occupying the single worker thread.
        {
            let (lock, cv) = &*gate;
            let state = lock.lock().unwrap();
            let (guard, _) = cv
                .wait_timeout_while(state, Duration::from_secs(2), |s| !s.0)
                .unwrap();
            assert!(guard.0);
        }

        let ran2 = Arc::clone(&ran_tasks);
        let t2 = runner.run_on_thread(
            2u64,
            |_ctx: &mut TestCtx| {},
            move |id, _ctx| {
                ran2.lock().unwrap().push(id);
            },
            None,
        );

        let ran3 = Arc::clone(&ran_tasks);
        let _t3 = runner.run_on_thread(
            3u64,
            |_ctx: &mut TestCtx| {},
            move |id, _ctx| {
                ran3.lock().unwrap().push(id);
            },
            None,
        );

        assert!(runner.cancel_task(2u64, t2));
        assert!(!runner.cancel_task(2u64, t2));
        assert_eq!(runner.target_destroyed(3u64), 1);

        // Release Task 1.
        {
            let (lock, cv) = &*gate;
            lock.lock().unwrap().1 = true;
            cv.notify_all();
        }

        assert!(runner.wait_idle(Duration::from_secs(2)));
        assert_eq!(*ran_tasks.lock().unwrap(), vec![t1]);
    }

    #[test]
    fn test_destroy_blocks_new_tasks_and_status_mapping() {
        assert_eq!(
            MLTaskStatus::from_raw(0),
            Some(ThreadRunner::ML_TASK_STATUS_SUCCEED)
        );
        assert_eq!(
            MLTaskStatus::from_raw(1),
            Some(ThreadRunner::ML_TASK_STATUS_CANCELED)
        );
        assert_eq!(MLTaskStatus::from_raw(99), None);

        let runner = ThreadRunner::new();
        assert!(!runner.is_shutting_down());
        runner.destroy();
        assert!(runner.is_shutting_down());

        let rejected = runner.run_on_thread(
            1u64,
            |_ctx: &mut TestCtx| {},
            |_id, _ctx| {},
            None,
        );
        assert_eq!(rejected, 0);
    }
}
