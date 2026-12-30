//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlthreadpool.cpp`
//! (with public interface declarations from `mlthreadpool.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - Upstream license: GPL-2.0-or-later (`modules/gui/qt/medialibrary/mlthreadpool.cpp`)
//! - Crate license: LGPL-2.1-or-later

use crate::prelude::*;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle, ThreadId};
use std::time::{Duration, Instant};

/// Minimum default worker thread count clamped in `ThreadRunner::new`.
pub const DEFAULT_MIN_THREAD_COUNT: usize = 1;
/// Maximum default worker thread count clamped in `ThreadRunner::new`.
pub const DEFAULT_MAX_THREAD_COUNT: usize = 4;
/// Initial task identifier (`m_taskId = 1` in C++).
pub const INITIAL_TASK_ID: TaskId = 1;
/// Sentinel task identifier returned when `ThreadRunner` is shutting down (`0` in C++).
pub const INVALID_TASK_ID: TaskId = 0;

/// Unique identifier for a task scheduled on [`ThreadRunner`].
pub type TaskId = u64;
/// Opaque identifier representing a target `const QObject*` passed to [`ThreadRunner`].
pub type TargetId = u64;

/// Callback dispatcher used to run a UI callback on a target object's owning thread
/// (mirrors `QMetaObject::invokeMethod` when `object->thread() != this->thread()`).
pub type UiInvoker = Arc<dyn Fn(Box<dyn FnOnce() + Send>) + Send + Sync>;

/// Task completion status (`ThreadRunner::MLTaskStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum MlTaskStatus {
    Succeed = 0,
    Canceled = 1,
}

impl MlTaskStatus {
    pub const ML_TASK_STATUS_SUCCEED: Self = Self::Succeed;
    pub const ML_TASK_STATUS_CANCELED: Self = Self::Canceled;
}

/// Thread pool scheduling QoS (`QThread::QualityOfService`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QualityOfService {
    Default,
    #[default]
    Eco,
}

/// Thread affinity of a target `QObject` relative to [`ThreadRunner`].
#[derive(Clone, Default)]
pub enum TargetAffinity {
    /// Target shares the same thread as `ThreadRunner` (`object->thread() == this->thread()`).
    #[default]
    RunnerThread,
    /// Target lives on another thread; callbacks are posted via the provided dispatcher.
    CustomThread(UiInvoker),
}

/// Pure-Rust equivalent of `QRunnable` used by `ThreadRunner::start` and `ThreadRunner::tryTake`.
pub trait Runnable: Send {
    fn run(&mut self);

    fn auto_delete(&self) -> bool {
        true
    }
}

/// Base runner interface (`RunOnThreadBaseRunner`).
trait BaseRunner: Send {
    fn run(&mut self) -> MlTaskStatus;
    fn run_ui_callback(&mut self);
}

/// Typed task runner (`RunOnThreadRunner<Ctx>`).
struct RunOnThreadRunner<Ctx> {
    canceled: Arc<AtomicBool>,
    task_id: TaskId,
    ctx: Ctx,
    ml_fun: Option<Box<dyn FnOnce(&mut Ctx) + Send>>,
    ui_fun: Option<Box<dyn FnOnce(TaskId, &mut Ctx) + Send>>,
}

impl<Ctx: Default + Send + 'static> RunOnThreadRunner<Ctx> {
    fn new<MlFun, UiFun>(
        task_id: TaskId,
        canceled: Arc<AtomicBool>,
        ml_fun: MlFun,
        ui_fun: UiFun,
    ) -> Self
    where
        MlFun: FnOnce(&mut Ctx) + Send + 'static,
        UiFun: FnOnce(TaskId, &mut Ctx) + Send + 'static,
    {
        Self {
            canceled,
            task_id,
            ctx: Ctx::default(),
            ml_fun: Some(Box::new(ml_fun)),
            ui_fun: Some(Box::new(ui_fun)),
        }
    }
}

impl<Ctx: Default + Send + 'static> BaseRunner for RunOnThreadRunner<Ctx> {
    fn run(&mut self) -> MlTaskStatus {
        if self.canceled.load(Ordering::Acquire) {
            return MlTaskStatus::Canceled;
        }
        if let Some(ml_fun) = self.ml_fun.take() {
            ml_fun(&mut self.ctx);
        }
        MlTaskStatus::Succeed
    }

    fn run_ui_callback(&mut self) {
        if let Some(ui_fun) = self.ui_fun.take() {
            ui_fun(self.task_id, &mut self.ctx);
        }
    }
}

/// Shared handle to a type-erased [`RunOnThreadRunner<Ctx>`].
#[derive(Clone)]
struct RunnerHandle {
    canceled: Arc<AtomicBool>,
    inner: Arc<Mutex<Option<Box<dyn BaseRunner>>>>,
}

impl RunnerHandle {
    fn new(canceled: Arc<AtomicBool>, runner: Box<dyn BaseRunner>) -> Self {
        Self {
            canceled,
            inner: Arc::new(Mutex::new(Some(runner))),
        }
    }

    fn cancel(&self) {
        self.canceled.store(true, Ordering::Release);
    }

    fn run(&self) -> MlTaskStatus {
        if self.canceled.load(Ordering::Acquire) {
            return MlTaskStatus::Canceled;
        }
        let mut guard = self.inner.lock().expect("runner inner mutex poisoned");
        match guard.as_mut() {
            Some(runner) => runner.run(),
            None => MlTaskStatus::Canceled,
        }
    }

    fn run_ui_callback(&self) {
        let mut guard = self.inner.lock().expect("runner inner mutex poisoned");
        if let Some(mut runner) = guard.take() {
            drop(guard);
            runner.run_ui_callback();
        }
    }
}

/// Identifies the owner of a tracked task in `m_objectTasks`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
enum TaskOwner {
    /// Internal serial-queue wrapper owned by `this` (`ThreadRunner`).
    Runner,
    /// User task owned by an external target `QObject`.
    Object(TargetId),
}

enum TaskKind {
    User {
        affinity: TargetAffinity,
        slot: RunnerHandle,
    },
    SerialWrapper,
    RawRunnable,
}

struct TaskRecord {
    owner: TaskOwner,
    kind: TaskKind,
}

enum SerialItem {
    UserTask {
        task_id: TaskId,
        target: TargetId,
        slot: RunnerHandle,
    },
    RawRunnable {
        task_id: TaskId,
        runnable: Box<dyn Runnable>,
    },
}

impl SerialItem {
    fn task_id(&self) -> TaskId {
        match self {
            Self::UserTask { task_id, .. } | Self::RawRunnable { task_id, .. } => *task_id,
        }
    }
}

enum PoolJob {
    UserTask {
        task_id: TaskId,
        target: TargetId,
        slot: RunnerHandle,
    },
    SerialWrapper {
        wrapper_id: TaskId,
        queue_name: String,
    },
    RawRunnable {
        task_id: TaskId,
        runnable: Box<dyn Runnable>,
    },
}

impl PoolJob {
    fn task_id(&self) -> TaskId {
        match self {
            Self::UserTask { task_id, .. }
            | Self::SerialWrapper {
                wrapper_id: task_id,
                ..
            }
            | Self::RawRunnable { task_id, .. } => *task_id,
        }
    }
}

struct RunnerState {
    shutting_down: bool,
    deleted: bool,
    next_task_id: TaskId,
    running_tasks: BTreeMap<TaskId, TaskRecord>,
    object_tasks: BTreeMap<TaskOwner, BTreeSet<TaskId>>,
    connected_targets: BTreeSet<TargetId>,
}

struct PoolState {
    max_threads: usize,
    active_workers: usize,
    busy_workers: usize,
    pending: VecDeque<PoolJob>,
    shutting_down: bool,
    qos: QualityOfService,
}

enum DoneEvent {
    UserDone {
        task_id: TaskId,
        target: TargetId,
        status: MlTaskStatus,
        slot: RunnerHandle,
    },
    SerialWrapperDone {
        wrapper_id: TaskId,
        queue_name: String,
        status: MlTaskStatus,
    },
    RawDone {
        task_id: TaskId,
    },
}

struct RunnerCore {
    owner_thread: ThreadId,
    state: Mutex<RunnerState>,
    serial_tasks: Mutex<BTreeMap<String, VecDeque<SerialItem>>>,
    pool: Mutex<PoolState>,
    pool_cv: Condvar,
    done_queue: Mutex<VecDeque<DoneEvent>>,
    done_cv: Condvar,
    worker_handles: Mutex<Vec<JoinHandle<()>>>,
}

/// Computes `std::clamp(ideal_thread_count - 1, 1, 4)` matching `ThreadRunner::ThreadRunner()`.
pub fn compute_default_max_thread_count(ideal_thread_count: usize) -> usize {
    ideal_thread_count
        .saturating_sub(1)
        .clamp(DEFAULT_MIN_THREAD_COUNT, DEFAULT_MAX_THREAD_COUNT)
}

/// Pure-Rust port of VLC's `ThreadRunner` medialibrary thread pool.
///
/// Supports parallel task execution, named serial queues, per-task cancellation,
/// target-object destruction cleanup, and UI-thread callback dispatch.
pub struct ThreadRunner {
    core: Arc<RunnerCore>,
}

impl Default for ThreadRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl ThreadRunner {
    /// Constructs a `ThreadRunner` with `Eco` QoS and max thread count clamped to `[1, 4]`.
    pub fn new() -> Self {
        let ideal = thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        let max_threads = compute_default_max_thread_count(ideal);

        let core = Arc::new(RunnerCore {
            owner_thread: thread::current().id(),
            state: Mutex::new(RunnerState {
                shutting_down: false,
                deleted: false,
                next_task_id: INITIAL_TASK_ID,
                running_tasks: BTreeMap::new(),
                object_tasks: BTreeMap::new(),
                connected_targets: BTreeSet::new(),
            }),
            serial_tasks: Mutex::new(BTreeMap::new()),
            pool: Mutex::new(PoolState {
                max_threads,
                active_workers: 0,
                busy_workers: 0,
                pending: VecDeque::new(),
                shutting_down: false,
                qos: QualityOfService::Eco,
            }),
            pool_cv: Condvar::new(),
            done_queue: Mutex::new(VecDeque::new()),
            done_cv: Condvar::new(),
            worker_handles: Mutex::new(Vec::new()),
        });

        Self { core }
    }

    /// Returns the configured QoS level of the underlying pool.
    pub fn quality_of_service(&self) -> QualityOfService {
        self.core.pool.lock().expect("pool mutex poisoned").qos
    }

    /// Returns the current maximum worker thread count.
    pub fn max_thread_count(&self) -> usize {
        self.core
            .pool
            .lock()
            .expect("pool mutex poisoned")
            .max_threads
    }

    /// Sets the maximum worker thread count (`ThreadRunner::setMaxThreadCount`).
    pub fn set_max_thread_count(&self, thread_count: usize) {
        let mut pool = self.core.pool.lock().expect("pool mutex poisoned");
        pool.max_threads = thread_count;
        Self::maybe_spawn_workers_locked(&self.core, &mut pool);
        self.core.pool_cv.notify_all();
    }

    /// Enqueues a raw [`Runnable`] onto the thread pool or a named serial queue
    /// (`ThreadRunner::start`).
    pub fn start(&self, runnable: Box<dyn Runnable>, queue: Option<&str>) -> TaskId {
        let mut state = self.core.state.lock().expect("state mutex poisoned");
        if state.shutting_down {
            return INVALID_TASK_ID;
        }

        let task_id = Self::alloc_task_id(&mut state);
        state.running_tasks.insert(
            task_id,
            TaskRecord {
                owner: TaskOwner::Runner,
                kind: TaskKind::RawRunnable,
            },
        );
        state
            .object_tasks
            .entry(TaskOwner::Runner)
            .or_default()
            .insert(task_id);

        match queue {
            None => {
                Self::enqueue_pool_job(
                    &self.core,
                    PoolJob::RawRunnable {
                        task_id,
                        runnable,
                    },
                );
            }
            Some(queue_name) => {
                let mut serial_tasks = self
                    .core
                    .serial_tasks
                    .lock()
                    .expect("serial_tasks mutex poisoned");
                let is_new_queue = !serial_tasks.contains_key(queue_name);
                serial_tasks
                    .entry(queue_name.to_owned())
                    .or_default()
                    .push_back(SerialItem::RawRunnable { task_id, runnable });
                if is_new_queue {
                    Self::process_queue_locked(
                        &self.core,
                        &mut state,
                        &mut serial_tasks,
                        queue_name,
                    );
                }
            }
        }

        task_id
    }

    /// Schedules `ml_fun` on a worker thread (or serial `queue`) and `ui_fun` on completion
    /// using [`TargetAffinity::RunnerThread`] (`ThreadRunner::runOnThread`).
    pub fn run_on_thread<Ctx, MlFun, UiFun>(
        &self,
        object: TargetId,
        ml_fun: MlFun,
        ui_fun: UiFun,
        queue: Option<&str>,
    ) -> TaskId
    where
        Ctx: Default + Send + 'static,
        MlFun: FnOnce(&mut Ctx) + Send + 'static,
        UiFun: FnOnce(TaskId, &mut Ctx) + Send + 'static,
    {
        self.run_on_thread_with_affinity::<Ctx, MlFun, UiFun>(
            object,
            TargetAffinity::RunnerThread,
            ml_fun,
            ui_fun,
            queue,
        )
    }

    /// Schedules `ml_fun` on a worker thread and dispatches `ui_fun` according to `affinity`
    /// (`ThreadRunner::runOnThread`).
    pub fn run_on_thread_with_affinity<Ctx, MlFun, UiFun>(
        &self,
        object: TargetId,
        affinity: TargetAffinity,
        ml_fun: MlFun,
        ui_fun: UiFun,
        queue: Option<&str>,
    ) -> TaskId
    where
        Ctx: Default + Send + 'static,
        MlFun: FnOnce(&mut Ctx) + Send + 'static,
        UiFun: FnOnce(TaskId, &mut Ctx) + Send + 'static,
    {
        let mut state = self.core.state.lock().expect("state mutex poisoned");
        if state.shutting_down {
            return INVALID_TASK_ID;
        }

        let task_id = Self::alloc_task_id(&mut state);
        let canceled = Arc::new(AtomicBool::new(false));
        let runner = RunOnThreadRunner::<Ctx>::new(task_id, canceled.clone(), ml_fun, ui_fun);
        let slot = RunnerHandle::new(canceled, Box::new(runner));

        let owner = TaskOwner::Object(object);
        state.running_tasks.insert(
            task_id,
            TaskRecord {
                owner,
                kind: TaskKind::User {
                    affinity,
                    slot: slot.clone(),
                },
            },
        );
        state.object_tasks.entry(owner).or_default().insert(task_id);
        state.connected_targets.insert(object);

        match queue {
            None => {
                Self::enqueue_pool_job(
                    &self.core,
                    PoolJob::UserTask {
                        task_id,
                        target: object,
                        slot,
                    },
                );
            }
            Some(queue_name) => {
                let mut serial_tasks = self
                    .core
                    .serial_tasks
                    .lock()
                    .expect("serial_tasks mutex poisoned");
                let is_new_queue = !serial_tasks.contains_key(queue_name);
                serial_tasks
                    .entry(queue_name.to_owned())
                    .or_default()
                    .push_back(SerialItem::UserTask {
                        task_id,
                        target: object,
                        slot,
                    });
                if is_new_queue {
                    Self::process_queue_locked(
                        &self.core,
                        &mut state,
                        &mut serial_tasks,
                        queue_name,
                    );
                }
            }
        }

        task_id
    }

    /// Attempts to remove a not-yet-started task from the thread pool or any serial queue
    /// (`ThreadRunner::tryTake`).
    pub fn try_take(&self, task_id: TaskId) -> bool {
        Self::try_take_core(&self.core, task_id)
    }

    /// Cancels `task_id` associated with `object` (`ThreadRunner::cancelTask`).
    ///
    /// Returns an error if `task_id == 0`.
    pub fn try_cancel_task(&self, object: TargetId, task_id: TaskId) -> VlcResult<bool> {
        if task_id == INVALID_TASK_ID {
            return Err(VlcError::InvalidArg("task_id must not be 0".into()));
        }

        let mut state = self.core.state.lock().expect("state mutex poisoned");
        let Some(record) = state.running_tasks.get(&task_id) else {
            return Ok(false);
        };

        if let TaskKind::User { slot, .. } = &record.kind {
            slot.cancel();
        }

        let removed = Self::try_take_core(&self.core, task_id);
        state.running_tasks.remove(&task_id);
        Self::remove_object_task_locked(&mut state, TaskOwner::Object(object), task_id, true);
        Ok(removed)
    }

    /// Cancels `task_id` associated with `object`, asserting `task_id != 0`
    /// (`ThreadRunner::cancelTask`).
    pub fn cancel_task(&self, object: TargetId, task_id: TaskId) {
        assert!(task_id != INVALID_TASK_ID, "taskId must not be 0");
        let _ = self.try_cancel_task(object, task_id);
    }

    /// Marks the runner as shutting down, cancels as many queued tasks as possible,
    /// and schedules deferred cleanup once all in-flight tasks complete
    /// (`ThreadRunner::destroy`).
    pub fn destroy(&self) {
        let mut state = self.core.state.lock().expect("state mutex poisoned");
        state.shutting_down = true;

        let keys: Vec<(TaskOwner, TaskId)> = state
            .object_tasks
            .iter()
            .flat_map(|(&owner, ids)| ids.iter().map(move |&id| (owner, id)))
            .collect();

        for (owner, task_id) in keys {
            if !state.running_tasks.contains_key(&task_id) {
                continue;
            }
            if Self::try_take_core(&self.core, task_id) {
                state.running_tasks.remove(&task_id);
                Self::remove_object_task_locked(&mut state, owner, task_id, true);
            }
        }

        if state.running_tasks.is_empty() {
            state.deleted = true;
        }
    }

    /// Handles destruction of a target `QObject` by removing all queued tasks and
    /// detaching all in-flight tasks for `object` (`ThreadRunner::runOnThreadTargetDestroyed`).
    pub fn run_on_thread_target_destroyed(&self, object: TargetId) {
        let mut state = self.core.state.lock().expect("state mutex poisoned");
        let owner = TaskOwner::Object(object);
        if let Some(task_ids) = state.object_tasks.remove(&owner) {
            for task_id in task_ids {
                assert!(
                    state.running_tasks.contains_key(&task_id),
                    "object task missing from running_tasks"
                );
                let _ = Self::try_take_core(&self.core, task_id);
                state.running_tasks.remove(&task_id);
            }
        }
        // No need to disconnect destroyed signal explicitly as object is being destroyed.
        state.connected_targets.remove(&object);
    }

    /// Drains and processes all pending worker completion events on the caller's thread,
    /// invoking eligible UI callbacks and advancing serial queues (`ThreadRunner::runOnThreadDone`).
    pub fn process_events(&self) -> usize {
        let events: Vec<DoneEvent> = {
            let mut dq = self
                .core
                .done_queue
                .lock()
                .expect("done_queue mutex poisoned");
            dq.drain(..).collect()
        };

        let count = events.len();
        for event in events {
            match event {
                DoneEvent::UserDone {
                    task_id,
                    target,
                    status,
                    slot,
                } => {
                    Self::handle_user_done(&self.core, task_id, target, status, slot);
                }
                DoneEvent::SerialWrapperDone {
                    wrapper_id,
                    queue_name,
                    status,
                } => {
                    Self::handle_serial_wrapper_done(&self.core, wrapper_id, queue_name, status);
                }
                DoneEvent::RawDone { task_id } => {
                    Self::handle_raw_done(&self.core, task_id);
                }
            }
        }
        count
    }

    /// Waits up to `timeout` while processing completion events until no tasks remain.
    pub fn wait_until_idle(&self, timeout: Duration) -> VlcResult<()> {
        let deadline = Instant::now() + timeout;
        loop {
            self.process_events();

            let is_idle = {
                let state = self.core.state.lock().expect("state mutex poisoned");
                state.running_tasks.is_empty()
            };

            let dq = self
                .core
                .done_queue
                .lock()
                .expect("done_queue mutex poisoned");
            if is_idle && dq.is_empty() {
                return Ok(());
            }
            if !dq.is_empty() {
                continue;
            }

            let now = Instant::now();
            if now >= deadline {
                return Err(VlcError::Timeout);
            }
            let remaining = deadline.saturating_duration_since(now);
            let (guard, wait_res) = self
                .core
                .done_cv
                .wait_timeout(dq, remaining)
                .expect("done_queue mutex poisoned");
            drop(guard);
            if wait_res.timed_out() && Instant::now() >= deadline {
                self.process_events();
                let state = self.core.state.lock().expect("state mutex poisoned");
                let dq_empty = self
                    .core
                    .done_queue
                    .lock()
                    .expect("done_queue mutex poisoned")
                    .is_empty();
                if state.running_tasks.is_empty() && dq_empty {
                    return Ok(());
                }
                return Err(VlcError::Timeout);
            }
        }
    }

    /// Returns the number of currently tracked (queued or running) tasks.
    pub fn running_task_count(&self) -> usize {
        self.core
            .state
            .lock()
            .expect("state mutex poisoned")
            .running_tasks
            .len()
    }

    /// Returns `true` if `object` currently has an active `destroyed` connection tracked.
    pub fn is_target_connected(&self, object: TargetId) -> bool {
        self.core
            .state
            .lock()
            .expect("state mutex poisoned")
            .connected_targets
            .contains(&object)
    }

    /// Returns `true` if [`ThreadRunner::destroy`] has been called.
    pub fn is_shutting_down(&self) -> bool {
        self.core
            .state
            .lock()
            .expect("state mutex poisoned")
            .shutting_down
    }

    /// Returns `true` once [`ThreadRunner::destroy`] has completed and all running tasks finished.
    pub fn is_deleted(&self) -> bool {
        self.core
            .state
            .lock()
            .expect("state mutex poisoned")
            .deleted
    }

    /// Returns the `ThreadId` on which this `ThreadRunner` was constructed.
    pub fn owner_thread_id(&self) -> ThreadId {
        self.core.owner_thread
    }

    fn alloc_task_id(state: &mut RunnerState) -> TaskId {
        let id = state.next_task_id;
        state.next_task_id = state.next_task_id.wrapping_add(1);
        if state.next_task_id == INVALID_TASK_ID {
            state.next_task_id = INITIAL_TASK_ID;
        }
        id
    }

    fn remove_object_task_locked(
        state: &mut RunnerState,
        owner: TaskOwner,
        task_id: TaskId,
        disconnect_if_empty: bool,
    ) {
        let empty = if let Some(ids) = state.object_tasks.get_mut(&owner) {
            ids.remove(&task_id);
            ids.is_empty()
        } else {
            false
        };
        if empty {
            state.object_tasks.remove(&owner);
            if disconnect_if_empty {
                if let TaskOwner::Object(target) = owner {
                    state.connected_targets.remove(&target);
                }
            }
        }
    }

    fn try_take_core(core: &Arc<RunnerCore>, task_id: TaskId) -> bool {
        {
            let mut pool = core.pool.lock().expect("pool mutex poisoned");
            if let Some(pos) = pool.pending.iter().position(|job| job.task_id() == task_id) {
                pool.pending.remove(pos);
                return true;
            }
        }

        let mut serial_tasks = core
            .serial_tasks
            .lock()
            .expect("serial_tasks mutex poisoned");
        let mut empty_queue_key: Option<String> = None;
        let mut found = false;
        for (queue_name, queue) in serial_tasks.iter_mut() {
            if let Some(pos) = queue.iter().position(|item| item.task_id() == task_id) {
                queue.remove(pos);
                if queue.is_empty() {
                    empty_queue_key = Some(queue_name.clone());
                }
                found = true;
                break;
            }
        }
        if let Some(key) = empty_queue_key {
            serial_tasks.remove(&key);
        }
        found
    }

    fn get_next_task_from_queue(core: &Arc<RunnerCore>, queue_name: &str) -> Option<SerialItem> {
        let mut serial_tasks = core
            .serial_tasks
            .lock()
            .expect("serial_tasks mutex poisoned");
        let queue = serial_tasks.get_mut(queue_name)?;
        if queue.is_empty() {
            serial_tasks.remove(queue_name);
            return None;
        }
        queue.pop_front()
    }

    fn process_queue_locked(
        core: &Arc<RunnerCore>,
        state: &mut RunnerState,
        serial_tasks: &mut BTreeMap<String, VecDeque<SerialItem>>,
        queue_name: &str,
    ) {
        if !serial_tasks.contains_key(queue_name) {
            return;
        }

        let wrapper_id = Self::alloc_task_id(state);
        state.running_tasks.insert(
            wrapper_id,
            TaskRecord {
                owner: TaskOwner::Runner,
                kind: TaskKind::SerialWrapper,
            },
        );
        state
            .object_tasks
            .entry(TaskOwner::Runner)
            .or_default()
            .insert(wrapper_id);

        Self::enqueue_pool_job(
            core,
            PoolJob::SerialWrapper {
                wrapper_id,
                queue_name: queue_name.to_owned(),
            },
        );
    }

    fn enqueue_pool_job(core: &Arc<RunnerCore>, job: PoolJob) {
        let mut pool = core.pool.lock().expect("pool mutex poisoned");
        pool.pending.push_back(job);
        Self::maybe_spawn_workers_locked(core, &mut pool);
        core.pool_cv.notify_one();
    }

    fn maybe_spawn_workers_locked(core: &Arc<RunnerCore>, pool: &mut PoolState) {
        if pool.shutting_down {
            return;
        }
        while pool.active_workers < pool.max_threads
            && pool.busy_workers + pool.pending.len() > pool.active_workers
        {
            pool.active_workers += 1;
            let worker_core = Arc::clone(core);
            let handle = thread::spawn(move || Self::worker_loop(worker_core));
            core.worker_handles
                .lock()
                .expect("worker_handles mutex poisoned")
                .push(handle);
        }
    }

    fn worker_loop(core: Arc<RunnerCore>) {
        loop {
            let job = {
                let mut pool = core.pool.lock().expect("pool mutex poisoned");
                loop {
                    if pool.shutting_down {
                        pool.active_workers = pool.active_workers.saturating_sub(1);
                        core.pool_cv.notify_all();
                        return;
                    }
                    if pool.active_workers > pool.max_threads && pool.pending.is_empty() {
                        pool.active_workers = pool.active_workers.saturating_sub(1);
                        core.pool_cv.notify_all();
                        return;
                    }
                    if pool.max_threads > 0 {
                        if let Some(job) = pool.pending.pop_front() {
                            pool.busy_workers += 1;
                            break job;
                        }
                    }
                    pool = core.pool_cv.wait(pool).expect("pool mutex poisoned");
                }
            };

            Self::execute_pool_job(&core, job);

            {
                let mut pool = core.pool.lock().expect("pool mutex poisoned");
                pool.busy_workers = pool.busy_workers.saturating_sub(1);
                core.pool_cv.notify_all();
            }
        }
    }

    fn execute_pool_job(core: &Arc<RunnerCore>, job: PoolJob) {
        match job {
            PoolJob::UserTask {
                task_id,
                target,
                slot,
            } => {
                let status = slot.run();
                Self::push_done_event(
                    core,
                    DoneEvent::UserDone {
                        task_id,
                        target,
                        status,
                        slot,
                    },
                );
            }
            PoolJob::SerialWrapper {
                wrapper_id,
                queue_name,
            } => {
                if let Some(item) = Self::get_next_task_from_queue(core, &queue_name) {
                    match item {
                        SerialItem::UserTask {
                            task_id,
                            target,
                            slot,
                        } => {
                            let status = slot.run();
                            Self::push_done_event(
                                core,
                                DoneEvent::UserDone {
                                    task_id,
                                    target,
                                    status,
                                    slot,
                                },
                            );
                        }
                        SerialItem::RawRunnable {
                            task_id,
                            mut runnable,
                        } => {
                            runnable.run();
                            let _auto = runnable.auto_delete();
                            drop(runnable);
                            Self::push_done_event(core, DoneEvent::RawDone { task_id });
                        }
                    }
                }
                Self::push_done_event(
                    core,
                    DoneEvent::SerialWrapperDone {
                        wrapper_id,
                        queue_name,
                        status: MlTaskStatus::Succeed,
                    },
                );
            }
            PoolJob::RawRunnable {
                task_id,
                mut runnable,
            } => {
                runnable.run();
                let _auto = runnable.auto_delete();
                drop(runnable);
                Self::push_done_event(core, DoneEvent::RawDone { task_id });
            }
        }
    }

    fn push_done_event(core: &Arc<RunnerCore>, event: DoneEvent) {
        let mut dq = core.done_queue.lock().expect("done_queue mutex poisoned");
        dq.push_back(event);
        core.done_cv.notify_all();
    }

    fn handle_user_done(
        core: &Arc<RunnerCore>,
        task_id: TaskId,
        target: TargetId,
        status: MlTaskStatus,
        slot: RunnerHandle,
    ) {
        let affinity = {
            let mut state = core.state.lock().expect("state mutex poisoned");
            let Some(record) = state.running_tasks.remove(&task_id) else {
                return;
            };
            Self::remove_object_task_locked(&mut state, TaskOwner::Object(target), task_id, true);

            if state.shutting_down {
                if state.running_tasks.is_empty() {
                    state.deleted = true;
                }
                return;
            }

            if status != MlTaskStatus::Succeed {
                return;
            }

            match record.kind {
                TaskKind::User { affinity, .. } => affinity,
                _ => return,
            }
        };

        // Unlocked before invoking UI callback, mirroring `locker.unlock()` in C++.
        match affinity {
            TargetAffinity::RunnerThread => slot.run_ui_callback(),
            TargetAffinity::CustomThread(invoker) => {
                invoker(Box::new(move || slot.run_ui_callback()));
            }
        }
    }

    fn handle_serial_wrapper_done(
        core: &Arc<RunnerCore>,
        wrapper_id: TaskId,
        queue_name: String,
        status: MlTaskStatus,
    ) {
        let mut state = core.state.lock().expect("state mutex poisoned");
        if state.running_tasks.remove(&wrapper_id).is_none() {
            return;
        }
        Self::remove_object_task_locked(&mut state, TaskOwner::Runner, wrapper_id, false);

        if state.shutting_down {
            if state.running_tasks.is_empty() {
                state.deleted = true;
            }
            return;
        }

        if status == MlTaskStatus::Succeed {
            let mut serial_tasks = core
                .serial_tasks
                .lock()
                .expect("serial_tasks mutex poisoned");
            Self::process_queue_locked(core, &mut state, &mut serial_tasks, &queue_name);
        }
    }

    fn handle_raw_done(core: &Arc<RunnerCore>, task_id: TaskId) {
        let mut state = core.state.lock().expect("state mutex poisoned");
        if state.running_tasks.remove(&task_id).is_none() {
            return;
        }
        Self::remove_object_task_locked(&mut state, TaskOwner::Runner, task_id, false);
        if state.shutting_down && state.running_tasks.is_empty() {
            state.deleted = true;
        }
    }
}

impl Drop for ThreadRunner {
    fn drop(&mut self) {
        {
            let mut pool = self.core.pool.lock().expect("pool mutex poisoned");
            pool.shutting_down = true;
            self.core.pool_cv.notify_all();
        }
        let handles = {
            let mut guard = self
                .core
                .worker_handles
                .lock()
                .expect("worker_handles mutex poisoned");
            std::mem::take(&mut *guard)
        };
        for handle in handles {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;

    #[test]
    fn test_default_thread_count_clamping_and_defaults() {
        assert_eq!(compute_default_max_thread_count(0), 1);
        assert_eq!(compute_default_max_thread_count(1), 1);
        assert_eq!(compute_default_max_thread_count(2), 1);
        assert_eq!(compute_default_max_thread_count(3), 2);
        assert_eq!(compute_default_max_thread_count(5), 4);
        assert_eq!(compute_default_max_thread_count(32), 4);

        let runner = ThreadRunner::new();
        assert!((1..=4).contains(&runner.max_thread_count()));
        assert_eq!(runner.quality_of_service(), QualityOfService::Eco);
        assert_eq!(MlTaskStatus::ML_TASK_STATUS_SUCCEED, MlTaskStatus::Succeed);
        assert_eq!(MlTaskStatus::ML_TASK_STATUS_CANCELED, MlTaskStatus::Canceled);
    }

    #[test]
    fn test_run_on_thread_and_custom_affinity() {
        let runner = ThreadRunner::new();
        let result = Arc::new(Mutex::new(0i32));
        let result_ui = Arc::clone(&result);

        #[derive(Default)]
        struct Ctx {
            computed: i32,
        }

        let task_id = runner.run_on_thread::<Ctx, _, _>(
            101,
            |ctx| {
                ctx.computed = 42;
            },
            move |id, ctx| {
                assert_ne!(id, INVALID_TASK_ID);
                *result_ui.lock().unwrap() = ctx.computed;
            },
            None,
        );
        assert_ne!(task_id, INVALID_TASK_ID);
        assert!(runner.is_target_connected(101));

        runner
            .wait_until_idle(Duration::from_millis(500))
            .expect("runner did not go idle in time");
        assert_eq!(*result.lock().unwrap(), 42);
        assert_eq!(runner.running_task_count(), 0);
        assert!(!runner.is_target_connected(101));

        let dispatched_count = Arc::new(AtomicU32::new(0));
        let dispatched_clone = Arc::clone(&dispatched_count);
        let invoker: UiInvoker = Arc::new(move |cb| {
            dispatched_clone.fetch_add(1, Ordering::SeqCst);
            cb();
        });

        runner.run_on_thread_with_affinity::<Ctx, _, _>(
            202,
            TargetAffinity::CustomThread(invoker),
            |ctx| {
                ctx.computed = 99;
            },
            |_id, ctx| {
                assert_eq!(ctx.computed, 99);
            },
            None,
        );
        runner
            .wait_until_idle(Duration::from_millis(500))
            .expect("custom affinity task timed out");
        assert_eq!(dispatched_count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn test_serial_queue_fifo_and_cancel_task() {
        let runner = ThreadRunner::new();
        runner.set_max_thread_count(0);

        let log = Arc::new(Mutex::new(Vec::<u32>::new()));
        let mut ids = Vec::new();
        for seq in 1..=4u32 {
            let log_ml = Arc::clone(&log);
            let id = runner.run_on_thread::<(), _, _>(
                7,
                move |_| {
                    log_ml.lock().unwrap().push(seq);
                },
                |_, _| {},
                Some("ml_serial"),
            );
            ids.push(id);
        }

        // Task 3 is still pending in the serial queue while workers are paused at 0 threads.
        assert!(runner.try_cancel_task(7, ids[2]).unwrap());
        assert_eq!(
            runner.try_cancel_task(7, INVALID_TASK_ID),
            Err(VlcError::InvalidArg("task_id must not be 0".into()))
        );

        runner.set_max_thread_count(2);
        runner
            .wait_until_idle(Duration::from_millis(500))
            .expect("serial queue did not drain");
        assert_eq!(*log.lock().unwrap(), vec![1, 2, 4]);
        assert!(!runner.is_target_connected(7));
    }

    #[test]
    fn test_target_destroyed_and_runner_destroy() {
        let runner = ThreadRunner::new();
        runner.set_max_thread_count(0);

        let ran_a = Arc::new(AtomicU32::new(0));
        let ran_b = Arc::new(AtomicU32::new(0));

        let ra = Arc::clone(&ran_a);
        runner.run_on_thread::<(), _, _>(
            10,
            move |_| {
                ra.fetch_add(1, Ordering::SeqCst);
            },
            |_, _| {},
            None,
        );
        let ra2 = Arc::clone(&ran_a);
        runner.run_on_thread::<(), _, _>(
            10,
            move |_| {
                ra2.fetch_add(1, Ordering::SeqCst);
            },
            |_, _| {},
            Some("q1"),
        );

        let rb = Arc::clone(&ran_b);
        runner.run_on_thread::<(), _, _>(
            20,
            move |_| {
                rb.fetch_add(1, Ordering::SeqCst);
            },
            |_, _| {},
            None,
        );

        runner.run_on_thread_target_destroyed(10);
        assert!(!runner.is_target_connected(10));
        assert!(runner.is_target_connected(20));

        runner.destroy();
        assert!(runner.is_shutting_down());
        assert_eq!(
            runner.run_on_thread::<(), _, _>(30, |_| {}, |_, _| {}, None),
            INVALID_TASK_ID
        );
        assert!(runner.is_deleted());
        assert_eq!(runner.running_task_count(), 0);
        assert_eq!(ran_a.load(Ordering::SeqCst), 0);
        assert_eq!(ran_b.load(Ordering::SeqCst), 0);
    }
}
