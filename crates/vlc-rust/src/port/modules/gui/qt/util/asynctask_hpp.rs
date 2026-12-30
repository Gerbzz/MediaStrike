//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/asynctask.hpp`.
//!
//! Copyright (C) 2020 VLC authors and VideoLAN
//!
//! Upstream provenance: `modules/gui/qt/util/asynctask.hpp` (GPL-2.0-or-later).
//!
//! Provides asynchronous background task execution on a priority [`ThreadPool`]
//! with completion delivery on a main/UI-thread [`MainThreadDispatcher`],
//! cancellation via [`AsyncTask::abandon`], single-consumption result retrieval
//! via [`AsyncTask::take_result`], and RAII cancellation via [`TaskHandle`].

use std::collections::VecDeque;
use std::marker::PhantomData;
use std::ops::Deref;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Opaque identifier for a queued runnable in [`ThreadPool`], used by
/// [`ThreadPool::try_take`] to cancel work before execution starts.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct RunnableId(pub u64);

/// Runnable unit submitted to [`ThreadPool`], mirroring `QRunnable`.
pub trait QRunnable: Send + 'static {
    /// Executes the runnable body on a worker thread.
    fn run(&mut self);
}

/// Main/UI-thread event queue corresponding to `QMetaObject::invokeMethod`
/// target dispatch on the Qt main thread.
#[derive(Default)]
pub struct MainThreadDispatcher {
    queue: Mutex<VecDeque<Box<dyn FnOnce() + Send>>>,
}

impl MainThreadDispatcher {
    /// Creates an empty main-thread dispatcher.
    pub fn new() -> Self {
        Self::default()
    }

    /// Posts a callback to execute on the main/UI thread.
    pub fn post<F>(&self, callback: F)
    where
        F: FnOnce() + Send + 'static,
    {
        let mut q = self.queue.lock().expect("main-thread queue poisoned");
        q.push_back(Box::new(callback));
    }

    /// Returns the number of queued callbacks awaiting main-thread dispatch.
    pub fn pending_count(&self) -> usize {
        self.queue
            .lock()
            .expect("main-thread queue poisoned")
            .len()
    }

    /// Processes all currently queued callbacks once in FIFO order and returns
    /// the number of callbacks executed.
    pub fn process_events(&self) -> usize {
        let pending: Vec<Box<dyn FnOnce() + Send>> = {
            let mut q = self.queue.lock().expect("main-thread queue poisoned");
            q.drain(..).collect()
        };
        let count = pending.len();
        for cb in pending {
            cb();
        }
        count
    }

    /// Processes queued callbacks until the queue becomes empty, returning the
    /// total number of callbacks executed.
    pub fn process_all_events(&self) -> usize {
        let mut total = 0;
        loop {
            let n = self.process_events();
            if n == 0 {
                break;
            }
            total += n;
        }
        total
    }
}

struct QueuedRunnable {
    id: RunnableId,
    priority: i32,
    seq: u64,
    runnable: Box<dyn QRunnable>,
}

struct ThreadPoolInner {
    queue: Vec<QueuedRunnable>,
    next_id: u64,
    next_seq: u64,
    active_count: usize,
    shutdown: bool,
}

/// Priority-ordered worker thread pool mirroring `QThreadPool` (`start` and `tryTake`).
///
/// When created with `max_thread_count == 0`, no OS worker threads are spawned
/// and queued tasks can be inspected, cancelled with [`ThreadPool::try_take`],
/// or executed deterministically via [`ThreadPool::run_next`].
pub struct ThreadPool {
    inner: Arc<(Mutex<ThreadPoolInner>, Condvar)>,
    dispatcher: Arc<MainThreadDispatcher>,
    workers: Vec<JoinHandle<()>>,
}

impl ThreadPool {
    /// Creates a thread pool with `max_thread_count` worker threads delivering
    /// completions to `dispatcher`.
    pub fn new(max_thread_count: usize, dispatcher: Arc<MainThreadDispatcher>) -> Self {
        let inner = Arc::new((
            Mutex::new(ThreadPoolInner {
                queue: Vec::new(),
                next_id: 1,
                next_seq: 1,
                active_count: 0,
                shutdown: false,
            }),
            Condvar::new(),
        ));

        let mut workers = Vec::with_capacity(max_thread_count);
        for idx in 0..max_thread_count {
            let shared = Arc::clone(&inner);
            let handle = thread::Builder::new()
                .name(format!("vlc-asynctask-{idx}"))
                .spawn(move || Self::worker_loop(shared))
                .expect("failed to spawn ThreadPool worker thread");
            workers.push(handle);
        }

        Self {
            inner,
            dispatcher,
            workers,
        }
    }

    fn worker_loop(shared: Arc<(Mutex<ThreadPoolInner>, Condvar)>) {
        let (lock, cvar) = &*shared;
        loop {
            let mut item = {
                let mut guard = lock.lock().expect("ThreadPool mutex poisoned");
                loop {
                    if guard.shutdown {
                        return;
                    }
                    if let Some(next) = pop_highest_priority(&mut guard.queue) {
                        guard.active_count += 1;
                        break next;
                    }
                    let (next_guard, _) = cvar
                        .wait_timeout(guard, Duration::from_millis(25))
                        .expect("ThreadPool condvar wait poisoned");
                    guard = next_guard;
                }
            };

            item.runnable.run();

            let mut guard = lock.lock().expect("ThreadPool mutex poisoned");
            guard.active_count = guard.active_count.saturating_sub(1);
            cvar.notify_all();
        }
    }

    /// Returns the associated main-thread event dispatcher.
    pub fn dispatcher(&self) -> &Arc<MainThreadDispatcher> {
        &self.dispatcher
    }

    /// Enqueues a runnable with the given `priority` (higher runs earlier;
    /// equal priorities preserve FIFO order).
    pub fn start<R: QRunnable>(&self, runnable: R, priority: i32) -> RunnableId {
        self.start_boxed(Box::new(runnable), priority)
    }

    /// Enqueues a boxed runnable with the given `priority`.
    pub fn start_boxed(&self, runnable: Box<dyn QRunnable>, priority: i32) -> RunnableId {
        let (lock, cvar) = &*self.inner;
        let mut guard = lock.lock().expect("ThreadPool mutex poisoned");
        let id = RunnableId(guard.next_id);
        guard.next_id = guard.next_id.wrapping_add(1);
        let seq = guard.next_seq;
        guard.next_seq = guard.next_seq.wrapping_add(1);

        guard.queue.push(QueuedRunnable {
            id,
            priority,
            seq,
            runnable,
        });
        cvar.notify_one();
        id
    }

    /// Attempts to remove a queued runnable before a worker thread starts it,
    /// mirroring `QThreadPool::tryTake`.
    ///
    /// Returns `true` if the runnable was removed from the queue (so `run()`
    /// will never be called), or `false` if it has already started or finished.
    pub fn try_take(&self, id: RunnableId) -> bool {
        let (lock, _) = &*self.inner;
        let mut guard = lock.lock().expect("ThreadPool mutex poisoned");
        if let Some(pos) = guard.queue.iter().position(|item| item.id == id) {
            guard.queue.swap_remove(pos);
            true
        } else {
            false
        }
    }

    /// Returns the number of runnables currently waiting in the queue.
    pub fn queued_count(&self) -> usize {
        let (lock, _) = &*self.inner;
        lock.lock().expect("ThreadPool mutex poisoned").queue.len()
    }

    /// Returns the number of runnables currently executing on worker threads.
    pub fn active_count(&self) -> usize {
        let (lock, _) = &*self.inner;
        lock.lock()
            .expect("ThreadPool mutex poisoned")
            .active_count
    }

    /// Pops and runs the highest-priority queued runnable on the calling thread.
    /// Returns `true` if a runnable was executed, or `false` if the queue was empty.
    pub fn run_next(&self) -> bool {
        let (lock, cvar) = &*self.inner;
        let mut item = {
            let mut guard = lock.lock().expect("ThreadPool mutex poisoned");
            match pop_highest_priority(&mut guard.queue) {
                Some(next) => {
                    guard.active_count += 1;
                    next
                }
                None => return false,
            }
        };

        item.runnable.run();

        let mut guard = lock.lock().expect("ThreadPool mutex poisoned");
        guard.active_count = guard.active_count.saturating_sub(1);
        cvar.notify_all();
        true
    }

    /// Waits up to `timeout` until all queued and active runnables have finished.
    pub fn wait_for_done(&self, timeout: Duration) -> bool {
        let (lock, cvar) = &*self.inner;
        let deadline = Instant::now() + timeout;
        let mut guard = lock.lock().expect("ThreadPool mutex poisoned");
        while !guard.queue.is_empty() || guard.active_count > 0 {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let remaining = deadline.saturating_duration_since(now);
            let (next_guard, _) = cvar
                .wait_timeout(guard, remaining)
                .expect("ThreadPool condvar wait poisoned");
            guard = next_guard;
        }
        true
    }
}

impl Drop for ThreadPool {
    fn drop(&mut self) {
        {
            let (lock, cvar) = &*self.inner;
            let mut guard = lock.lock().expect("ThreadPool mutex poisoned");
            guard.shutdown = true;
            cvar.notify_all();
        }
        for handle in self.workers.drain(..) {
            let _ = handle.join();
        }
    }
}

fn pop_highest_priority(queue: &mut Vec<QueuedRunnable>) -> Option<QueuedRunnable> {
    if queue.is_empty() {
        return None;
    }
    let mut best_idx = 0;
    for i in 1..queue.len() {
        let cand = &queue[i];
        let best = &queue[best_idx];
        if cand.priority > best.priority
            || (cand.priority == best.priority && cand.seq < best.seq)
        {
            best_idx = i;
        }
    }
    Some(queue.swap_remove(best_idx))
}

/// Base signal carrier corresponding to `BaseAsyncTask` (`QObject` with
/// `signals: void result()`).
#[derive(Default)]
pub struct BaseAsyncTask {
    slots: Mutex<Vec<Arc<Mutex<Box<dyn FnMut() + Send>>>>>,
    emitted_count: AtomicUsize,
}

impl BaseAsyncTask {
    /// Creates a new `BaseAsyncTask`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Connects a slot to the `result()` signal.
    pub fn connect_result<F>(&self, slot: F)
    where
        F: FnMut() + Send + 'static,
    {
        let mut slots = self.slots.lock().expect("BaseAsyncTask slots poisoned");
        slots.push(Arc::new(Mutex::new(Box::new(slot))));
    }

    /// Emits the `result()` signal, invoking all connected slots without holding
    /// the slot registry lock.
    pub fn emit_result(&self) {
        let snapshot: Vec<Arc<Mutex<Box<dyn FnMut() + Send>>>> = {
            let slots = self.slots.lock().expect("BaseAsyncTask slots poisoned");
            slots.clone()
        };
        self.emitted_count.fetch_add(1, Ordering::SeqCst);
        for slot in snapshot {
            let mut cb = slot.lock().expect("BaseAsyncTask slot poisoned");
            cb();
        }
    }

    /// Returns the number of times the `result()` signal has been emitted.
    pub fn emitted_count(&self) -> usize {
        self.emitted_count.load(Ordering::SeqCst)
    }
}

/// Work trait corresponding to `virtual T AsyncTask<T>::execute() = 0`.
pub trait AsyncTaskWork<T>: Send + 'static {
    /// Executes the task work on a worker thread and returns its result.
    fn execute(&mut self) -> T;
}

struct FnOnceWork<F, T> {
    func: Option<F>,
    _marker: PhantomData<fn() -> T>,
}

impl<F, T> AsyncTaskWork<T> for FnOnceWork<F, T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    fn execute(&mut self) -> T {
        let f = self
            .func
            .take()
            .expect("AsyncTask closure executed more than once");
        f()
    }
}

/// Observable lifecycle state of an [`AsyncTask`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TaskLifecycleState {
    /// Constructed, not yet submitted to a [`ThreadPool`].
    Created,
    /// Submitted to a [`ThreadPool`] and waiting for a worker thread.
    Queued,
    /// Currently executing [`AsyncTaskWork::execute`] on a worker thread.
    Running,
    /// Worker finished `execute()` and posted completion to [`MainThreadDispatcher`].
    CompletedPendingDispatch,
    /// Main-thread completion ran and `result()` was emitted.
    Completed,
    /// Cancelled via `abandon()` while execution was still in flight or pending dispatch.
    Abandoned,
    /// Retired via `deleteLater()` (either removed before run or abandoned + completed).
    Deleted,
}

struct AsyncTaskState<T> {
    started: bool,
    running: bool,
    abandoned: bool,
    completed: bool,
    deleted: bool,
    result_ready: bool,
    result: Option<T>,
    runnable_id: Option<RunnableId>,
    thread_pool: Option<Arc<ThreadPool>>,
    on_delete: Option<Box<dyn FnOnce() + Send>>,
}

struct AsyncTaskShared<T: Send + 'static> {
    base: BaseAsyncTask,
    work: Mutex<Option<Box<dyn AsyncTaskWork<T>>>>,
    state: Mutex<AsyncTaskState<T>>,
}

/// Internal runnable bridge corresponding to `AsyncTask<T>::Runnable`.
pub struct TaskRunnable<T: Send + 'static> {
    shared: Arc<AsyncTaskShared<T>>,
}

impl<T: Send + 'static> QRunnable for TaskRunnable<T> {
    fn run(&mut self) {
        {
            let mut st = self
                .shared
                .state
                .lock()
                .expect("AsyncTask state mutex poisoned");
            st.running = true;
        }

        let mut work = {
            self.shared
                .work
                .lock()
                .expect("AsyncTask work mutex poisoned")
                .take()
                .expect("AsyncTask work missing in TaskRunnable::run")
        };

        let value = work.execute();

        {
            let mut slot = self
                .shared
                .work
                .lock()
                .expect("AsyncTask work mutex poisoned");
            *slot = Some(work);
        }

        let dispatcher = {
            let mut st = self
                .shared
                .state
                .lock()
                .expect("AsyncTask state mutex poisoned");
            st.running = false;
            st.result = Some(value);
            st.result_ready = true;
            st.thread_pool
                .as_ref()
                .map(|pool| Arc::clone(pool.dispatcher()))
        };

        if let Some(dispatcher) = dispatcher {
            let shared = Arc::clone(&self.shared);
            dispatcher.post(move || {
                // Check on the main thread to avoid a race with abandon() between
                // posting to the dispatcher and executing this callback.
                let (should_emit, dropped_result, on_delete) = {
                    let mut st = shared
                        .state
                        .lock()
                        .expect("AsyncTask state mutex poisoned");
                    st.completed = true;
                    if st.abandoned {
                        st.deleted = true;
                        (false, st.result.take(), st.on_delete.take())
                    } else {
                        (true, None, None)
                    }
                };

                drop(dropped_result);
                if should_emit {
                    shared.base.emit_result();
                }
                if let Some(cb) = on_delete {
                    cb();
                }
            });
        }
    }
}

/// Asynchronous task executed on a [`ThreadPool`] with main-thread result
/// notification and safe cancellation, corresponding to `AsyncTask<T>`.
pub struct AsyncTask<T: Send + 'static> {
    shared: Arc<AsyncTaskShared<T>>,
}

impl<T: Send + 'static> Clone for AsyncTask<T> {
    fn clone(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
        }
    }
}

impl<T: Send + 'static> AsyncTask<T> {
    /// Creates a new `AsyncTask<T>` from an [`AsyncTaskWork<T>`] implementation.
    pub fn new<W: AsyncTaskWork<T>>(work: W) -> Self {
        Self {
            shared: Arc::new(AsyncTaskShared {
                base: BaseAsyncTask::new(),
                work: Mutex::new(Some(Box::new(work))),
                state: Mutex::new(AsyncTaskState {
                    started: false,
                    running: false,
                    abandoned: false,
                    completed: false,
                    deleted: false,
                    result_ready: false,
                    result: None,
                    runnable_id: None,
                    thread_pool: None,
                    on_delete: None,
                }),
            }),
        }
    }

    /// Creates a new `AsyncTask<T>` from a `FnOnce() -> T` closure.
    pub fn from_fn<F>(func: F) -> Self
    where
        F: FnOnce() -> T + Send + 'static,
    {
        Self::new(FnOnceWork {
            func: Some(func),
            _marker: PhantomData,
        })
    }

    /// Returns a reference to the underlying [`BaseAsyncTask`] signal emitter.
    pub fn base(&self) -> &BaseAsyncTask {
        &self.shared.base
    }

    /// Connects a slot to the `result()` signal emitted on the main thread.
    pub fn connect_result<F>(&self, slot: F)
    where
        F: FnMut() + Send + 'static,
    {
        self.shared.base.connect_result(slot);
    }

    /// Registers an optional callback invoked when `deleteLater()` retires this task.
    pub fn set_on_delete<F>(&self, callback: F)
    where
        F: FnOnce() + Send + 'static,
    {
        let mut st = self
            .shared
            .state
            .lock()
            .expect("AsyncTask state mutex poisoned");
        if st.deleted {
            drop(st);
            callback();
        } else {
            st.on_delete = Some(Box::new(callback));
        }
    }

    /// Starts the task on `thread_pool` with the specified `priority` (`0` by default in Qt).
    pub fn start(&self, thread_pool: &Arc<ThreadPool>, priority: i32) -> VlcResult<RunnableId> {
        let mut st = self
            .shared
            .state
            .lock()
            .map_err(|_| VlcError::Generic("task state mutex poisoned".into()))?;
        if st.started || st.abandoned || st.deleted {
            return Err(VlcError::InvalidArg(
                "task has already been started or abandoned".into(),
            ));
        }

        let runnable = TaskRunnable {
            shared: Arc::clone(&self.shared),
        };
        let id = thread_pool.start(runnable, priority);
        st.started = true;
        st.runnable_id = Some(id);
        st.thread_pool = Some(Arc::clone(thread_pool));
        Ok(id)
    }

    /// Abandons the task (cancels queued execution if possible and requests deletion).
    ///
    /// Mirrors `AsyncTask<T>::abandon()`:
    /// - If `try_take` succeeds, `run()` will never be called and the task transitions
    ///   immediately to `Deleted`.
    /// - Otherwise marks `abandoned = true`; if `completed` is already `true`, deletes
    ///   immediately, else deletion happens inside the main-thread completion callback.
    pub fn abandon(&self) -> VlcResult<()> {
        self.abandon_internal(false)
    }

    fn abandon_if_active(&self) -> VlcResult<()> {
        self.abandon_internal(true)
    }

    fn abandon_internal(&self, allow_noop: bool) -> VlcResult<()> {
        let (runnable_id, thread_pool) = {
            let st = self
                .shared
                .state
                .lock()
                .map_err(|_| VlcError::Generic("task state mutex poisoned".into()))?;
            if !st.started {
                if allow_noop {
                    return Ok(());
                }
                return Err(VlcError::InvalidArg(
                    "cannot abandon task before start()".into(),
                ));
            }
            if st.abandoned || st.deleted {
                if allow_noop {
                    return Ok(());
                }
                return Err(VlcError::InvalidArg("task already abandoned".into()));
            }
            (st.runnable_id, st.thread_pool.clone())
        };

        let removed = match (runnable_id, thread_pool.as_ref()) {
            (Some(id), Some(pool)) => pool.try_take(id),
            _ => false,
        };

        let (dropped_result, on_delete) = {
            let mut st = self
                .shared
                .state
                .lock()
                .map_err(|_| VlcError::Generic("task state mutex poisoned".into()))?;
            if st.abandoned || st.deleted {
                if allow_noop {
                    return Ok(());
                }
                return Err(VlcError::InvalidArg("task already abandoned".into()));
            }
            st.abandoned = true;
            if removed || st.completed {
                st.deleted = true;
                (st.result.take(), st.on_delete.take())
            } else {
                (None, None)
            }
        };

        drop(dropped_result);
        if let Some(cb) = on_delete {
            cb();
        }
        Ok(())
    }

    /// Consumes and returns the task result on the main thread after `result()` fires.
    pub fn take_result(&self) -> VlcResult<T> {
        let mut st = self
            .shared
            .state
            .lock()
            .map_err(|_| VlcError::Generic("task state mutex poisoned".into()))?;
        if st.abandoned || st.deleted {
            return Err(VlcError::InvalidArg(
                "cannot take result from abandoned or deleted task".into(),
            ));
        }
        if !st.completed {
            return Err(VlcError::InvalidArg(
                "cannot take result before task completion".into(),
            ));
        }
        st.result
            .take()
            .ok_or_else(|| VlcError::InvalidArg("task result has already been taken".into()))
    }

    /// Returns whether `start()` has been called.
    pub fn is_started(&self) -> bool {
        self.shared
            .state
            .lock()
            .expect("AsyncTask state mutex poisoned")
            .started
    }

    /// Returns whether `execute()` is currently running on a worker thread.
    pub fn is_running(&self) -> bool {
        self.shared
            .state
            .lock()
            .expect("AsyncTask state mutex poisoned")
            .running
    }

    /// Returns whether `abandon()` has been called.
    pub fn is_abandoned(&self) -> bool {
        self.shared
            .state
            .lock()
            .expect("AsyncTask state mutex poisoned")
            .abandoned
    }

    /// Returns whether main-thread completion has executed.
    pub fn is_completed(&self) -> bool {
        self.shared
            .state
            .lock()
            .expect("AsyncTask state mutex poisoned")
            .completed
    }

    /// Returns whether `deleteLater()` has retired this task.
    pub fn is_deleted(&self) -> bool {
        self.shared
            .state
            .lock()
            .expect("AsyncTask state mutex poisoned")
            .deleted
    }

    /// Returns the current [`TaskLifecycleState`] snapshot.
    pub fn lifecycle_state(&self) -> TaskLifecycleState {
        let st = self
            .shared
            .state
            .lock()
            .expect("AsyncTask state mutex poisoned");
        if st.deleted {
            TaskLifecycleState::Deleted
        } else if st.abandoned {
            TaskLifecycleState::Abandoned
        } else if st.completed {
            TaskLifecycleState::Completed
        } else if st.result_ready {
            TaskLifecycleState::CompletedPendingDispatch
        } else if st.running {
            TaskLifecycleState::Running
        } else if st.started {
            TaskLifecycleState::Queued
        } else {
            TaskLifecycleState::Created
        }
    }
}

/// Deleter corresponding to `TaskDeleter<T>` in `asynctask.hpp`.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct TaskDeleter;

impl TaskDeleter {
    /// Abandons `task`, mirroring `TaskDeleter<T>::operator()(T *task)`.
    pub fn delete<T: Send + 'static>(&self, task: &AsyncTask<T>) -> VlcResult<()> {
        task.abandon()
    }
}

/// RAII handle to abandon an [`AsyncTask<T>`] on drop, corresponding to
/// `TaskHandle<T>` (`std::unique_ptr<T, TaskDeleter<T>>`).
pub struct TaskHandle<T: Send + 'static> {
    task: Option<AsyncTask<T>>,
}

impl<T: Send + 'static> TaskHandle<T> {
    /// Wraps an [`AsyncTask<T>`] so dropping the handle automatically abandons it.
    pub fn new(task: AsyncTask<T>) -> Self {
        Self { task: Some(task) }
    }

    /// Releases the managed [`AsyncTask<T>`] without calling `abandon()`.
    pub fn into_inner(mut self) -> AsyncTask<T> {
        self.task.take().expect("TaskHandle invariant violated")
    }

    /// Explicitly abandons the managed task and consumes this handle.
    pub fn abandon(mut self) -> VlcResult<()> {
        let task = self.task.take().expect("TaskHandle invariant violated");
        task.abandon()
    }

    /// Abandons the currently held task (if active) and replaces it with `new_task`.
    pub fn replace(&mut self, new_task: AsyncTask<T>) -> VlcResult<()> {
        if let Some(old) = self.task.take() {
            let res = old.abandon_if_active();
            self.task = Some(new_task);
            return res;
        }
        self.task = Some(new_task);
        Ok(())
    }
}

impl<T: Send + 'static> From<AsyncTask<T>> for TaskHandle<T> {
    fn from(task: AsyncTask<T>) -> Self {
        Self::new(task)
    }
}

impl<T: Send + 'static> Deref for TaskHandle<T> {
    type Target = AsyncTask<T>;

    fn deref(&self) -> &Self::Target {
        self.task.as_ref().expect("TaskHandle invariant violated")
    }
}

impl<T: Send + 'static> Drop for TaskHandle<T> {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            let _ = task.abandon_if_active();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn happy_path_execution_signal_take_result_and_raii_abandon() {
        let dispatcher = Arc::new(MainThreadDispatcher::new());
        let pool = Arc::new(ThreadPool::new(1, Arc::clone(&dispatcher)));

        let deleted = Arc::new(AtomicUsize::new(0));
        let observed = Arc::new(Mutex::new(None));

        let task = AsyncTask::from_fn(|| 21 * 2);
        let deleted_flag = Arc::clone(&deleted);
        task.set_on_delete(move || {
            deleted_flag.fetch_add(1, Ordering::SeqCst);
        });

        let task_for_slot = task.clone();
        let observed_slot = Arc::clone(&observed);
        task.connect_result(move || {
            let val = task_for_slot.take_result().expect("result must be ready");
            assert!(task_for_slot.take_result().is_err());
            *observed_slot.lock().unwrap() = Some(val);
        });

        let handle = TaskHandle::new(task);
        assert_eq!(handle.lifecycle_state(), TaskLifecycleState::Created);
        handle.start(&pool, 0).expect("start succeeds");

        assert!(pool.wait_for_done(Duration::from_millis(200)));
        assert_eq!(
            handle.lifecycle_state(),
            TaskLifecycleState::CompletedPendingDispatch
        );
        assert_eq!(handle.base().emitted_count(), 0);

        assert_eq!(dispatcher.process_events(), 1);
        assert_eq!(handle.base().emitted_count(), 1);
        assert_eq!(*observed.lock().unwrap(), Some(42));
        assert_eq!(handle.lifecycle_state(), TaskLifecycleState::Completed);
        assert_eq!(deleted.load(Ordering::SeqCst), 0);

        let raw_task = handle.clone();
        drop(handle);
        assert_eq!(deleted.load(Ordering::SeqCst), 1);
        assert_eq!(raw_task.lifecycle_state(), TaskLifecycleState::Deleted);
    }

    #[test]
    fn abandon_queued_task_before_execution_cancels_via_try_take() {
        let dispatcher = Arc::new(MainThreadDispatcher::new());
        // 0 worker threads keeps tasks queued deterministically until run_next().
        let pool = Arc::new(ThreadPool::new(0, Arc::clone(&dispatcher)));

        let executed = Arc::new(AtomicUsize::new(0));
        let deleted = Arc::new(AtomicUsize::new(0));

        let exec_flag = Arc::clone(&executed);
        let task = AsyncTask::from_fn(move || {
            exec_flag.fetch_add(1, Ordering::SeqCst);
            99
        });
        let del_flag = Arc::clone(&deleted);
        task.set_on_delete(move || {
            del_flag.fetch_add(1, Ordering::SeqCst);
        });
        task.connect_result(|| unreachable!("result() must not fire after abandon"));

        task.start(&pool, 0).expect("start succeeds");
        assert_eq!(pool.queued_count(), 1);
        assert_eq!(task.lifecycle_state(), TaskLifecycleState::Queued);

        task.abandon().expect("abandon succeeds");
        assert_eq!(pool.queued_count(), 0);
        assert_eq!(task.lifecycle_state(), TaskLifecycleState::Deleted);
        assert_eq!(deleted.load(Ordering::SeqCst), 1);

        assert!(!pool.run_next());
        assert_eq!(dispatcher.process_events(), 0);
        assert_eq!(executed.load(Ordering::SeqCst), 0);
        assert_eq!(task.base().emitted_count(), 0);
    }

    #[test]
    fn abandon_while_running_defers_deletion_and_suppresses_signal() {
        let dispatcher = Arc::new(MainThreadDispatcher::new());
        let pool = Arc::new(ThreadPool::new(1, Arc::clone(&dispatcher)));

        let gate = Arc::new((Mutex::new((false, false)), Condvar::new()));
        let gate_worker = Arc::clone(&gate);
        let deleted = Arc::new(AtomicUsize::new(0));
        let del_flag = Arc::clone(&deleted);

        let task = AsyncTask::from_fn(move || {
            let (lock, cvar) = &*gate_worker;
            let mut st = lock.lock().unwrap();
            st.0 = true; // worker entered execute()
            cvar.notify_all();
            while !st.1 {
                let (next, _) = cvar.wait_timeout(st, Duration::from_millis(200)).unwrap();
                st = next;
                if !st.1 {
                    // Timeout guard so test cannot hang.
                    break;
                }
            }
            123
        });
        task.set_on_delete(move || {
            del_flag.fetch_add(1, Ordering::SeqCst);
        });
        task.connect_result(|| unreachable!("result() must not fire for abandoned task"));

        task.start(&pool, 0).expect("start succeeds");

        // Wait until worker is inside execute().
        {
            let (lock, cvar) = &*gate;
            let mut st = lock.lock().unwrap();
            while !st.0 {
                let (next, res) = cvar.wait_timeout(st, Duration::from_millis(200)).unwrap();
                st = next;
                assert!(!res.timed_out(), "worker did not start in time");
            }
        }

        // Abandon while running: try_take fails, deletion deferred until callback.
        task.abandon().expect("abandon succeeds while running");
        assert_eq!(task.lifecycle_state(), TaskLifecycleState::Abandoned);
        assert_eq!(deleted.load(Ordering::SeqCst), 0);

        // Release worker to complete execute().
        {
            let (lock, cvar) = &*gate;
            let mut st = lock.lock().unwrap();
            st.1 = true;
            cvar.notify_all();
        }

        assert!(pool.wait_for_done(Duration::from_millis(200)));
        assert_eq!(task.lifecycle_state(), TaskLifecycleState::Abandoned);
        assert_eq!(deleted.load(Ordering::SeqCst), 0);

        // Main-thread dispatch observes abandoned == true -> deletes without emitting.
        assert_eq!(dispatcher.process_events(), 1);
        assert_eq!(task.lifecycle_state(), TaskLifecycleState::Deleted);
        assert_eq!(deleted.load(Ordering::SeqCst), 1);
        assert_eq!(task.base().emitted_count(), 0);
    }

    #[test]
    fn abandon_between_worker_finish_and_main_dispatch_suppresses_signal() {
        let dispatcher = Arc::new(MainThreadDispatcher::new());
        let pool = Arc::new(ThreadPool::new(0, Arc::clone(&dispatcher)));

        let deleted = Arc::new(AtomicUsize::new(0));
        let del_flag = Arc::clone(&deleted);

        let task = AsyncTask::from_fn(|| 77);
        task.set_on_delete(move || {
            del_flag.fetch_add(1, Ordering::SeqCst);
        });
        task.connect_result(|| unreachable!("result() must not fire after late abandon"));

        task.start(&pool, 0).expect("start succeeds");
        assert!(pool.run_next());
        assert_eq!(
            task.lifecycle_state(),
            TaskLifecycleState::CompletedPendingDispatch
        );

        // Abandon before main-thread event loop processes the queued callback.
        task.abandon().expect("abandon succeeds");
        assert_eq!(task.lifecycle_state(), TaskLifecycleState::Abandoned);
        assert_eq!(deleted.load(Ordering::SeqCst), 0);

        assert_eq!(dispatcher.process_events(), 1);
        assert_eq!(task.lifecycle_state(), TaskLifecycleState::Deleted);
        assert_eq!(deleted.load(Ordering::SeqCst), 1);
        assert_eq!(task.base().emitted_count(), 0);
    }

    #[test]
    fn priority_scheduling_and_lifecycle_error_guards() {
        let dispatcher = Arc::new(MainThreadDispatcher::new());
        let pool = Arc::new(ThreadPool::new(0, Arc::clone(&dispatcher)));
        let order = Arc::new(Mutex::new(Vec::new()));

        let unstarted = AsyncTask::from_fn(|| 1);
        assert!(unstarted.abandon().is_err());
        assert!(unstarted.take_result().is_err());

        for (label, prio) in [("low", -5), ("high-1", 10), ("mid", 0), ("high-2", 10)] {
            let log = Arc::clone(&order);
            let t = AsyncTask::from_fn(move || {
                log.lock().unwrap().push(label);
            });
            t.start(&pool, prio).expect("start succeeds");
            assert!(t.start(&pool, prio).is_err(), "double start must fail");
        }

        while pool.run_next() {}
        dispatcher.process_all_events();

        assert_eq!(
            *order.lock().unwrap(),
            vec!["high-1", "high-2", "mid", "low"]
        );

        // Verify TaskDeleter works on a started task.
        let deleter_task = AsyncTask::from_fn(|| 5);
        deleter_task.start(&pool, 0).unwrap();
        TaskDeleter.delete(&deleter_task).unwrap();
        assert!(deleter_task.is_deleted());
    }
}
