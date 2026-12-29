//! Pure-Rust port of `videolan/vlc` `include/vlc_executor.h` (and its task-pool
//! semantics from `src/misc/executor.c`).
//!
//! Upstream file: `include/vlc_executor.h`
//! Copyright (C) 2020 Videolabs, VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

static NEXT_EXECUTOR_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_RUNNABLE_ID: AtomicU64 = AtomicU64::new(1);

const STATUS_PENDING: u8 = 0;
const STATUS_QUEUED: u8 = 1;
const STATUS_RUNNING: u8 = 2;
const STATUS_COMPLETED: u8 = 3;
const STATUS_CANCELED: u8 = 4;

/// Lifecycle state of a [`VlcRunnable`] submitted to a [`VlcExecutor`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RunnableStatus {
    /// Constructed and not yet submitted to an executor.
    Pending,
    /// Queued in an executor waiting for an available worker thread.
    Queued,
    /// Claimed by a worker thread and currently executing.
    Running,
    /// Execution finished on a worker thread.
    Completed,
    /// Canceled via [`VlcExecutor::cancel`] (or executor shutdown) before starting.
    Canceled,
}

impl RunnableStatus {
    const fn from_u8(v: u8) -> Self {
        match v {
            STATUS_QUEUED => Self::Queued,
            STATUS_RUNNING => Self::Running,
            STATUS_COMPLETED => Self::Completed,
            STATUS_CANCELED => Self::Canceled,
            _ => Self::Pending,
        }
    }

    const fn as_u8(self) -> u8 {
        match self {
            Self::Pending => STATUS_PENDING,
            Self::Queued => STATUS_QUEUED,
            Self::Running => STATUS_RUNNING,
            Self::Completed => STATUS_COMPLETED,
            Self::Canceled => STATUS_CANCELED,
        }
    }
}

type TaskFn = Box<dyn FnOnce() + Send + 'static>;

struct RunnableInner {
    id: u64,
    executor_id: AtomicU64,
    status: AtomicU8,
    task: Mutex<Option<TaskFn>>,
}

impl RunnableInner {
    fn status(&self) -> RunnableStatus {
        RunnableStatus::from_u8(self.status.load(Ordering::Acquire))
    }

    fn set_status(&self, status: RunnableStatus) {
        self.status.store(status.as_u8(), Ordering::Release);
    }

    fn take_task(&self) -> Option<TaskFn> {
        let mut guard = self.task.lock().unwrap_or_else(|e| e.into_inner());
        guard.take()
    }
}

/// Encapsulates a task to be executed by a [`VlcExecutor`] (`struct vlc_runnable`).
///
/// Mirrors the C `vlc_runnable` contract: a runnable is intended to be submitted
/// at most once, executes its callback at most once (zero times if canceled while
/// still queued), and retains a handle so callers can query its [`RunnableStatus`]
/// or cancel it with [`VlcExecutor::cancel`].
#[derive(Clone)]
pub struct VlcRunnable {
    inner: Arc<RunnableInner>,
}

impl VlcRunnable {
    /// Creates a new runnable from a closure (`FnOnce() + Send + 'static`).
    pub fn new<F>(run: F) -> Self
    where
        F: FnOnce() + Send + 'static,
    {
        Self {
            inner: Arc::new(RunnableInner {
                id: NEXT_RUNNABLE_ID.fetch_add(1, Ordering::Relaxed),
                executor_id: AtomicU64::new(0),
                status: AtomicU8::new(STATUS_PENDING),
                task: Mutex::new(Some(Box::new(run))),
            }),
        }
    }

    /// Creates a new runnable from a function pointer and typed `userdata`,
    /// mirroring C `run(void *userdata)` / `void *userdata` in safe Rust.
    pub fn with_userdata<T>(userdata: T, run: fn(T)) -> Self
    where
        T: Send + 'static,
    {
        Self::new(move || run(userdata))
    }

    /// Returns the unique monotonic identifier of this runnable.
    pub fn id(&self) -> u64 {
        self.inner.id
    }

    /// Returns the current lifecycle status of this runnable.
    pub fn status(&self) -> RunnableStatus {
        self.inner.status()
    }
}

impl fmt::Debug for VlcRunnable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcRunnable")
            .field("id", &self.inner.id)
            .field("executor_id", &self.inner.executor_id.load(Ordering::Relaxed))
            .field("status", &self.status())
            .finish()
    }
}

struct ExecutorInner {
    max_threads: usize,
    nthreads: usize,
    unfinished: usize,
    closing: bool,
    threads: Vec<JoinHandle<()>>,
    queue: VecDeque<Arc<RunnableInner>>,
}

struct ExecutorShared {
    id: u64,
    inner: Mutex<ExecutorInner>,
    queue_wait: Condvar,
    idle_wait: Condvar,
}

/// Multi-threaded task executor (`vlc_executor_t` / `struct vlc_executor`).
///
/// Spawns up to `max_threads` worker threads on demand (starting with 1 initial
/// worker thread on creation so [`VlcExecutor::submit`] cannot fail due to initial
/// thread creation) and executes submitted [`VlcRunnable`] tasks in FIFO queue order.
pub struct VlcExecutor {
    shared: Arc<ExecutorShared>,
}

/// Upstream C typedef alias (`typedef struct vlc_executor vlc_executor_t`).
pub type VlcExecutorT = VlcExecutor;

struct TaskFinishGuard<'a> {
    shared: &'a ExecutorShared,
    runnable: &'a Arc<RunnableInner>,
}

impl Drop for TaskFinishGuard<'_> {
    fn drop(&mut self) {
        let mut inner = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
        self.runnable.set_status(RunnableStatus::Completed);
        debug_assert!(inner.unfinished > 0);
        inner.unfinished = inner.unfinished.saturating_sub(1);
        if inner.unfinished == 0 {
            self.shared.idle_wait.notify_all();
        }
    }
}

struct WorkerPanicGuard<'a> {
    shared: &'a Arc<ExecutorShared>,
    clean_exit: bool,
}

impl Drop for WorkerPanicGuard<'_> {
    fn drop(&mut self) {
        if self.clean_exit {
            return;
        }
        let mut inner = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.nthreads = inner.nthreads.saturating_sub(1);
        if !inner.closing && inner.unfinished > 0 && inner.nthreads == 0 {
            let _ = spawn_worker_locked(self.shared, &mut inner);
        }
    }
}

fn queue_take(shared: &ExecutorShared) -> Option<Arc<RunnableInner>> {
    let mut inner = shared.inner.lock().unwrap_or_else(|e| e.into_inner());
    while !inner.closing && inner.queue.is_empty() {
        inner = shared.queue_wait.wait(inner).unwrap_or_else(|e| e.into_inner());
    }
    if inner.closing {
        return None;
    }
    let runnable = inner.queue.pop_front()?;
    runnable.set_status(RunnableStatus::Running);
    Some(runnable)
}

fn worker_loop(shared: Arc<ExecutorShared>) {
    let mut panic_guard = WorkerPanicGuard {
        shared: &shared,
        clean_exit: false,
    };

    while let Some(runnable) = queue_take(&shared) {
        let _task_guard = TaskFinishGuard {
            shared: &shared,
            runnable: &runnable,
        };
        if let Some(task) = runnable.take_task() {
            task();
        }
    }

    panic_guard.clean_exit = true;
}

fn spawn_worker_locked(
    shared: &Arc<ExecutorShared>,
    inner: &mut ExecutorInner,
) -> VlcResult<()> {
    if inner.nthreads >= inner.max_threads {
        return Err(VlcError::InvalidArg(
            "cannot spawn thread beyond max_threads".to_string(),
        ));
    }

    let worker_shared = Arc::clone(shared);
    let handle = thread::Builder::new()
        .name("vlc-exec-runner".to_string())
        .spawn(move || worker_loop(worker_shared))
        .map_err(|e| VlcError::Io(format!("failed to spawn executor thread: {e}")))?;

    inner.nthreads += 1;
    inner.threads.push(handle);
    Ok(())
}

impl VlcExecutor {
    /// Creates a new executor with up to `max_threads` worker threads (`vlc_executor_New`).
    ///
    /// Returns [`VlcError::InvalidArg`] if `max_threads == 0`, or [`VlcError::Io`] if
    /// the initial worker thread cannot be spawned.
    pub fn new(max_threads: usize) -> VlcResult<Self> {
        if max_threads == 0 {
            return Err(VlcError::InvalidArg(
                "max_threads must be greater than 0".to_string(),
            ));
        }

        let shared = Arc::new(ExecutorShared {
            id: NEXT_EXECUTOR_ID.fetch_add(1, Ordering::Relaxed),
            inner: Mutex::new(ExecutorInner {
                max_threads,
                nthreads: 0,
                unfinished: 0,
                closing: false,
                threads: Vec::with_capacity(max_threads.min(16)),
                queue: VecDeque::new(),
            }),
            queue_wait: Condvar::new(),
            idle_wait: Condvar::new(),
        });

        {
            let mut inner = shared.inner.lock().unwrap_or_else(|e| e.into_inner());
            spawn_worker_locked(&shared, &mut inner)?;
        }

        Ok(Self { shared })
    }

    /// Submits a [`VlcRunnable`] for asynchronous execution (`vlc_executor_Submit`).
    ///
    /// Rejects submissions after deletion has been requested or if `runnable` has
    /// already been submitted.
    pub fn submit(&self, runnable: &VlcRunnable) -> VlcResult<()> {
        let mut inner = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.closing {
            return Err(VlcError::InvalidArg(
                "cannot submit runnable to a closing executor".to_string(),
            ));
        }
        if runnable
            .inner
            .status
            .compare_exchange(
                STATUS_PENDING,
                STATUS_QUEUED,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_err()
        {
            return Err(VlcError::InvalidArg(
                "runnable has already been submitted".to_string(),
            ));
        }

        runnable
            .inner
            .executor_id
            .store(self.shared.id, Ordering::Release);
        inner.queue.push_back(Arc::clone(&runnable.inner));
        inner.unfinished += 1;
        self.shared.queue_wait.notify_one();

        if inner.unfinished > inner.nthreads && inner.nthreads < inner.max_threads {
            // Matching upstream executor.c: if spawning an additional thread fails
            // when at least one worker thread already exists, execution continues.
            let _ = spawn_worker_locked(&self.shared, &mut inner);
        }

        Ok(())
    }

    /// Convenience helper that wraps a closure into a [`VlcRunnable`], submits it,
    /// and returns the handle so it can be tracked or canceled.
    pub fn submit_fn<F>(&self, run: F) -> VlcResult<VlcRunnable>
    where
        F: FnOnce() + Send + 'static,
    {
        let runnable = VlcRunnable::new(run);
        self.submit(&runnable)?;
        Ok(runnable)
    }

    /// Cancels a previously submitted runnable if it is still queued (`vlc_executor_Cancel`).
    ///
    /// Returns `true` if the runnable was removed from the queue before a worker
    /// thread started executing it, or `false` if it was already running, completed,
    /// canceled, or not submitted to this executor.
    pub fn cancel(&self, runnable: &VlcRunnable) -> bool {
        let removed = {
            let mut inner = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
            if runnable.inner.executor_id.load(Ordering::Acquire) != self.shared.id {
                return false;
            }
            if runnable.status() != RunnableStatus::Queued {
                return false;
            }

            let Some(pos) = inner.queue.iter().position(|item| item.id == runnable.inner.id)
            else {
                return false;
            };

            let entry = inner.queue.remove(pos).expect("position verified");
            entry.set_status(RunnableStatus::Canceled);
            debug_assert!(inner.unfinished > 0);
            inner.unfinished = inner.unfinished.saturating_sub(1);
            if inner.unfinished == 0 {
                self.shared.idle_wait.notify_all();
            }
            Some(entry)
        };

        if let Some(entry) = removed {
            // Drop any captured closure state outside the executor lock.
            drop(entry.take_task());
            true
        } else {
            false
        }
    }

    /// Blocks until all submitted tasks are either completed or canceled (`vlc_executor_WaitIdle`).
    pub fn wait_idle(&self) {
        let mut inner = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
        while inner.unfinished > 0 {
            inner = self
                .shared
                .idle_wait
                .wait(inner)
                .unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Waits for all worker threads to exit and deletes the executor (`vlc_executor_Delete`).
    ///
    /// Callers should normally wait for tasks via [`VlcExecutor::wait_idle`] or cancel
    /// pending tasks via [`VlcExecutor::cancel`] first; any still-queued unstarted tasks
    /// are canceled cleanly during shutdown.
    pub fn delete(mut self) {
        self.shutdown();
    }

    /// Returns the configured maximum number of worker threads.
    pub fn max_threads(&self) -> usize {
        let inner = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.max_threads
    }

    /// Returns the current number of spawned worker threads.
    pub fn thread_count(&self) -> usize {
        let inner = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.nthreads
    }

    /// Returns the number of submitted tasks that have not yet finished or been canceled.
    pub fn unfinished_count(&self) -> usize {
        let inner = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.unfinished
    }

    /// Returns the number of tasks currently waiting in the pending queue.
    pub fn pending_count(&self) -> usize {
        let inner = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.queue.len()
    }

    /// Returns `true` if shutdown/deletion has been initiated.
    pub fn is_closing(&self) -> bool {
        let inner = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.closing
    }

    fn shutdown(&mut self) {
        let (handles, canceled_tasks) = {
            let mut inner = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
            if inner.closing && inner.threads.is_empty() {
                return;
            }
            inner.closing = true;

            let mut drained = Vec::with_capacity(inner.queue.len());
            while let Some(entry) = inner.queue.pop_front() {
                entry.set_status(RunnableStatus::Canceled);
                inner.unfinished = inner.unfinished.saturating_sub(1);
                drained.push(entry);
            }
            if inner.unfinished == 0 {
                self.shared.idle_wait.notify_all();
            }

            self.shared.queue_wait.notify_all();
            (std::mem::take(&mut inner.threads), drained)
        };

        for entry in canceled_tasks {
            drop(entry.take_task());
        }

        for handle in handles {
            let _ = handle.join();
        }
    }
}

impl Drop for VlcExecutor {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl fmt::Debug for VlcExecutor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let inner = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
        f.debug_struct("VlcExecutor")
            .field("id", &self.shared.id)
            .field("max_threads", &inner.max_threads)
            .field("nthreads", &inner.nthreads)
            .field("unfinished", &inner.unfinished)
            .field("queued", &inner.queue.len())
            .field("closing", &inner.closing)
            .finish()
    }
}

/// C-compatible alias for [`VlcExecutor::new`] (`vlc_executor_New`).
pub fn vlc_executor_new(max_threads: u32) -> VlcResult<VlcExecutor> {
    VlcExecutor::new(max_threads as usize)
}

/// C-compatible alias for [`VlcExecutor::delete`] (`vlc_executor_Delete`).
pub fn vlc_executor_delete(executor: VlcExecutor) {
    executor.delete();
}

/// C-compatible alias for [`VlcExecutor::submit`] (`vlc_executor_Submit`).
pub fn vlc_executor_submit(executor: &VlcExecutor, runnable: &VlcRunnable) -> VlcResult<()> {
    executor.submit(runnable)
}

/// C-compatible alias for [`VlcExecutor::cancel`] (`vlc_executor_Cancel`).
pub fn vlc_executor_cancel(executor: &VlcExecutor, runnable: &VlcRunnable) -> bool {
    executor.cancel(runnable)
}

/// C-compatible alias for [`VlcExecutor::wait_idle`] (`vlc_executor_WaitIdle`).
pub fn vlc_executor_wait_idle(executor: &VlcExecutor) {
    executor.wait_idle();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::sync::Barrier;

    #[test]
    fn test_new_rejects_zero_threads_and_starts_single_worker() {
        assert!(matches!(
            VlcExecutor::new(0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlc_executor_new(0),
            Err(VlcError::InvalidArg(_))
        ));

        let exec = vlc_executor_new(4).expect("executor creation should succeed");
        assert_eq!(exec.max_threads(), 4);
        assert_eq!(exec.thread_count(), 1);
        assert_eq!(exec.unfinished_count(), 0);
        assert!(!exec.is_closing());
        vlc_executor_delete(exec);
    }

    #[test]
    fn test_submit_and_wait_idle_runs_all_tasks() {
        let exec = VlcExecutor::new(2).unwrap();
        let sum = Arc::new(AtomicUsize::new(0));

        let mut handles = Vec::new();
        for i in 1..=5usize {
            let sum_ref = Arc::clone(&sum);
            let r = VlcRunnable::with_userdata((i, sum_ref), |(val, acc)| {
                acc.fetch_add(val, Ordering::SeqCst);
            });
            assert_eq!(r.status(), RunnableStatus::Pending);
            vlc_executor_submit(&exec, &r).unwrap();
            handles.push(r);
        }

        vlc_executor_wait_idle(&exec);
        assert_eq!(sum.load(Ordering::SeqCst), 15);
        assert_eq!(exec.unfinished_count(), 0);
        assert_eq!(exec.pending_count(), 0);
        for r in &handles {
            assert_eq!(r.status(), RunnableStatus::Completed);
        }

        exec.delete();
    }

    #[test]
    fn test_cancel_queued_vs_running_and_completed_tasks() {
        let exec = VlcExecutor::new(1).unwrap();
        let started = Arc::new((Mutex::new(false), Condvar::new()));
        let release = Arc::new((Mutex::new(false), Condvar::new()));
        let ran_second = Arc::new(AtomicUsize::new(0));

        let started_c = Arc::clone(&started);
        let release_c = Arc::clone(&release);
        let first = VlcRunnable::new(move || {
            {
                let (lock, cv) = &*started_c;
                let mut g = lock.lock().unwrap();
                *g = true;
                cv.notify_all();
            }
            let (lock, cv) = &*release_c;
            let mut g = lock.lock().unwrap();
            while !*g {
                g = cv.wait(g).unwrap();
            }
        });

        let ran_second_c = Arc::clone(&ran_second);
        let second = VlcRunnable::new(move || {
            ran_second_c.fetch_add(1, Ordering::SeqCst);
        });

        exec.submit(&first).unwrap();
        {
            let (lock, cv) = &*started;
            let mut g = lock.lock().unwrap();
            while !*g {
                g = cv.wait(g).unwrap();
            }
        }

        // First task is actively running on the sole worker, so second remains queued.
        exec.submit(&second).unwrap();
        assert!(!vlc_executor_cancel(&exec, &first));
        assert!(vlc_executor_cancel(&exec, &second));
        assert_eq!(second.status(), RunnableStatus::Canceled);
        // Canceling an already-canceled runnable returns false.
        assert!(!vlc_executor_cancel(&exec, &second));

        {
            let (lock, cv) = &*release;
            let mut g = lock.lock().unwrap();
            *g = true;
            cv.notify_all();
        }

        exec.wait_idle();
        assert_eq!(first.status(), RunnableStatus::Completed);
        assert_eq!(ran_second.load(Ordering::SeqCst), 0);
        assert!(!exec.cancel(&first));
    }

    #[test]
    fn test_scales_worker_threads_up_to_max_threads() {
        let exec = VlcExecutor::new(3).unwrap();
        let barrier = Arc::new(Barrier::new(3));
        let completed = Arc::new(AtomicUsize::new(0));

        let mut runnables = Vec::new();
        for _ in 0..3 {
            let b = Arc::clone(&barrier);
            let c = Arc::clone(&completed);
            runnables.push(
                exec.submit_fn(move || {
                    b.wait();
                    c.fetch_add(1, Ordering::SeqCst);
                })
                .unwrap(),
            );
        }

        exec.wait_idle();
        assert_eq!(exec.thread_count(), 3);
        assert_eq!(completed.load(Ordering::SeqCst), 3);
        for r in &runnables {
            assert_eq!(r.status(), RunnableStatus::Completed);
        }
    }

    #[test]
    fn test_rejects_resubmit_and_foreign_cancel() {
        let exec1 = VlcExecutor::new(1).unwrap();
        let exec2 = VlcExecutor::new(1).unwrap();

        let r = VlcRunnable::new(|| {});
        assert!(!exec2.cancel(&r));

        exec1.submit(&r).unwrap();
        assert!(matches!(exec1.submit(&r), Err(VlcError::InvalidArg(_))));
        assert!(!exec2.cancel(&r));

        exec1.wait_idle();
        assert!(matches!(exec1.submit(&r), Err(VlcError::InvalidArg(_))));
    }
}
