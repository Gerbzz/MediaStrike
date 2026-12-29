//! Pure-Rust port of `videolan/vlc` `src/misc/executor.c` (and `include/vlc_executor.h`).
//!
//! Upstream provenance:
//! - File: `src/misc/executor.c` (Copyright (C) 2020 Videolabs, VLC authors and VideoLAN)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements [`VlcExecutor`] (upstream `vlc_executor_t`), a dynamically scaling
//! bounded thread pool for executing queued [`VlcRunnable`] tasks with support
//! for task cancellation ([`VlcExecutor::cancel`]), idle synchronization
//! ([`VlcExecutor::wait_idle`]), and deterministic shutdown ([`VlcExecutor::delete`]).

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::prelude::*;

/// Name assigned to spawned executor worker threads (`"vlc-exec-runner"`).
pub const EXECUTOR_THREAD_NAME: &str = "vlc-exec-runner";

static NEXT_RUNNABLE_ID: AtomicU64 = AtomicU64::new(1);

/// Opaque handle identifying a submitted [`VlcRunnable`], used for cancellation
/// via [`VlcExecutor::cancel`] (analogous to passing `struct vlc_runnable *` in C).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcRunnableHandle {
    id: u64,
}

impl VlcRunnableHandle {
    /// Returns the unique numeric identifier of this runnable handle.
    pub const fn id(self) -> u64 {
        self.id
    }
}

/// A task encapsulating work to be executed once on a [`VlcExecutor`] thread
/// (upstream `struct vlc_runnable`).
pub struct VlcRunnable {
    id: u64,
    run: Box<dyn FnOnce() + Send + 'static>,
}

impl VlcRunnable {
    /// Creates a new runnable from a closure or function (`run` callback).
    pub fn new<F>(run: F) -> Self
    where
        F: FnOnce() + Send + 'static,
    {
        Self {
            id: NEXT_RUNNABLE_ID.fetch_add(1, Ordering::Relaxed),
            run: Box::new(run),
        }
    }

    /// Creates a new runnable from an explicit `userdata` value and callback,
    /// mirroring `struct vlc_runnable { run, userdata }`.
    pub fn with_userdata<T, F>(userdata: T, run: F) -> Self
    where
        T: Send + 'static,
        F: FnOnce(T) + Send + 'static,
    {
        Self::new(move || run(userdata))
    }

    /// Returns the [`VlcRunnableHandle`] that identifies this runnable once submitted.
    pub const fn handle(&self) -> VlcRunnableHandle {
        VlcRunnableHandle { id: self.id }
    }
}

impl fmt::Debug for VlcRunnable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcRunnable").field("id", &self.id).finish()
    }
}

struct QueuedRunnable {
    id: u64,
    run: Box<dyn FnOnce() + Send + 'static>,
}

/// Per-thread tracking structure (upstream `struct vlc_executor_thread`).
struct ExecutorThread {
    id: u64,
    handle: Option<JoinHandle<()>>,
    current_task: Option<u64>,
}

/// Mutex-protected state of [`VlcExecutor`] (upstream `struct vlc_executor`).
struct ExecutorState {
    max_threads: usize,
    threads: Vec<ExecutorThread>,
    unfinished: usize,
    queue: VecDeque<QueuedRunnable>,
    closing: bool,
}

struct ExecutorInner {
    lock: Mutex<ExecutorState>,
    idle_wait: Condvar,
    queue_wait: Condvar,
    next_thread_id: AtomicU64,
}

/// Bounded dynamic thread-pool executor (upstream `vlc_executor_t`).
///
/// Spawns one worker thread immediately on creation so that [`Self::submit`]
/// never fails due to thread creation errors, and scales up to `max_threads`
/// when `unfinished > nthreads`.
pub struct VlcExecutor {
    inner: Arc<ExecutorInner>,
}

impl fmt::Debug for VlcExecutor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = self.inner.lock.lock().unwrap_or_else(|e| e.into_inner());
        f.debug_struct("VlcExecutor")
            .field("max_threads", &state.max_threads)
            .field("nthreads", &state.threads.len())
            .field("unfinished", &state.unfinished)
            .field("queued", &state.queue.len())
            .field("closing", &state.closing)
            .finish()
    }
}

fn queue_push(state: &mut ExecutorState, queue_wait: &Condvar, runnable: QueuedRunnable) {
    state.queue.push_back(runnable);
    queue_wait.notify_one();
}

fn queue_take_locked<'a>(
    mut state: MutexGuard<'a, ExecutorState>,
    queue_wait: &Condvar,
) -> (MutexGuard<'a, ExecutorState>, Option<QueuedRunnable>) {
    while !state.closing && state.queue.is_empty() {
        state = queue_wait.wait(state).unwrap_or_else(|e| e.into_inner());
    }

    if state.closing {
        return (state, None);
    }

    let runnable = state
        .queue
        .pop_front()
        .expect("executor queue must be non-empty when not closing");
    (state, Some(runnable))
}

fn thread_run(inner: Arc<ExecutorInner>, thread_id: u64) {
    let mut state = inner.lock.lock().unwrap_or_else(|e| e.into_inner());

    loop {
        let (next_state, maybe_task) = queue_take_locked(state, &inner.queue_wait);
        state = next_state;

        let Some(task) = maybe_task else {
            break;
        };

        if let Some(entry) = state.threads.iter_mut().find(|t| t.id == thread_id) {
            entry.current_task = Some(task.id);
        }

        // Execute the user-provided runnable without holding the executor lock.
        drop(state);
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(task.run));

        state = inner.lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = state.threads.iter_mut().find(|t| t.id == thread_id) {
            entry.current_task = None;
        }

        debug_assert!(state.unfinished > 0);
        state.unfinished = state.unfinished.saturating_sub(1);
        if state.unfinished == 0 {
            inner.idle_wait.notify_all();
        }
    }
}

fn spawn_thread_locked(inner: &Arc<ExecutorInner>, state: &mut ExecutorState) -> VlcResult<()> {
    debug_assert!(state.threads.len() < state.max_threads);

    let thread_id = inner.next_thread_id.fetch_add(1, Ordering::Relaxed);
    let thread_inner = Arc::clone(inner);

    let handle = std::thread::Builder::new()
        .name(EXECUTOR_THREAD_NAME.to_owned())
        .spawn(move || thread_run(thread_inner, thread_id))
        .map_err(|err| VlcError::Generic(format!("failed to spawn executor thread: {err}")))?;

    state.threads.push(ExecutorThread {
        id: thread_id,
        handle: Some(handle),
        current_task: None,
    });

    Ok(())
}

impl VlcExecutor {
    /// Creates a new executor with up to `max_threads` worker threads
    /// (upstream `vlc_executor_New`).
    ///
    /// Spawns one initial thread immediately so subsequent [`Self::submit`]
    /// calls always have at least one active runner.
    pub fn new(max_threads: usize) -> VlcResult<Self> {
        if max_threads == 0 {
            return Err(VlcError::InvalidArg(
                "max_threads must be greater than 0".to_owned(),
            ));
        }

        let inner = Arc::new(ExecutorInner {
            lock: Mutex::new(ExecutorState {
                max_threads,
                threads: Vec::with_capacity(1),
                unfinished: 0,
                queue: VecDeque::new(),
                closing: false,
            }),
            idle_wait: Condvar::new(),
            queue_wait: Condvar::new(),
            next_thread_id: AtomicU64::new(1),
        });

        {
            let mut state = inner.lock.lock().unwrap_or_else(|e| e.into_inner());
            spawn_thread_locked(&inner, &mut state)?;
        }

        Ok(Self { inner })
    }

    /// Submits a runnable for execution (upstream `vlc_executor_Submit`).
    ///
    /// Returns a [`VlcRunnableHandle`] that may be passed to [`Self::cancel`].
    /// Returns [`VlcError::InvalidArg`] if the executor is already closing.
    pub fn submit(&self, runnable: VlcRunnable) -> VlcResult<VlcRunnableHandle> {
        let handle = runnable.handle();
        let mut state = self.inner.lock.lock().unwrap_or_else(|e| e.into_inner());

        if state.closing {
            return Err(VlcError::InvalidArg(
                "cannot submit a runnable to a closing executor".to_owned(),
            ));
        }

        queue_push(
            &mut state,
            &self.inner.queue_wait,
            QueuedRunnable {
                id: runnable.id,
                run: runnable.run,
            },
        );

        state.unfinished += 1;
        if state.unfinished > state.threads.len() && state.threads.len() < state.max_threads {
            // If spawning an extra thread fails, this is not fatal because at
            // least one worker thread already exists.
            let _ = spawn_thread_locked(&self.inner, &mut state);
        }

        Ok(handle)
    }

    /// Convenience helper to submit a closure directly without constructing a
    /// [`VlcRunnable`] manually.
    pub fn submit_fn<F>(&self, run: F) -> VlcResult<VlcRunnableHandle>
    where
        F: FnOnce() + Send + 'static,
    {
        self.submit(VlcRunnable::new(run))
    }

    /// Cancels a previously submitted runnable if it is still queued
    /// (upstream `vlc_executor_Cancel`).
    ///
    /// Returns `true` if the runnable was removed from the queue before execution
    /// started, or `false` if it was already taken by a worker thread, completed,
    /// or already canceled.
    pub fn cancel(&self, handle: VlcRunnableHandle) -> bool {
        let mut state = self.inner.lock.lock().unwrap_or_else(|e| e.into_inner());

        let pos = state.queue.iter().position(|item| item.id == handle.id);
        if let Some(idx) = pos {
            state.queue.remove(idx);
            debug_assert!(state.unfinished > 0);
            state.unfinished = state.unfinished.saturating_sub(1);
            if state.unfinished == 0 {
                self.inner.idle_wait.notify_all();
            }
            true
        } else {
            false
        }
    }

    /// Blocks until all submitted tasks are completed or canceled
    /// (upstream `vlc_executor_WaitIdle`).
    pub fn wait_idle(&self) {
        let mut state = self.inner.lock.lock().unwrap_or_else(|e| e.into_inner());
        while state.unfinished > 0 {
            state = self
                .inner
                .idle_wait
                .wait(state)
                .unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Waits up to `timeout` for all submitted tasks to complete or be canceled.
    ///
    /// Returns `true` if the executor became idle, or `false` if `timeout` elapsed.
    pub fn wait_idle_timeout(&self, timeout: Duration) -> bool {
        let mut state = self.inner.lock.lock().unwrap_or_else(|e| e.into_inner());
        let deadline = std::time::Instant::now() + timeout;
        while state.unfinished > 0 {
            let now = std::time::Instant::now();
            if now >= deadline {
                return false;
            }
            let (next_state, wait_res) = self
                .inner
                .idle_wait
                .wait_timeout(state, deadline - now)
                .unwrap_or_else(|e| e.into_inner());
            state = next_state;
            if wait_res.timed_out() && state.unfinished > 0 {
                return false;
            }
        }
        true
    }

    /// Deletes the executor after joining all worker threads
    /// (upstream `vlc_executor_Delete`).
    ///
    /// # Panics
    ///
    /// Panics if unstarted tasks remain in the queue on entry (matching upstream
    /// `assert(vlc_list_is_empty(&executor->queue))`) or if unfinished tasks
    /// remain after joining all threads. Call [`Self::wait_idle`] or cancel all
    /// queued tasks beforehand.
    pub fn delete(self) {
        let threads = {
            let mut state = self.inner.lock.lock().unwrap_or_else(|e| e.into_inner());
            assert!(
                state.queue.is_empty(),
                "all queued tasks must be started or canceled before deleting executor"
            );
            state.closing = true;
            self.inner.queue_wait.notify_all();
            std::mem::take(&mut state.threads)
        };

        for mut thread in threads {
            if let Some(handle) = thread.handle.take() {
                let _ = handle.join();
            }
        }

        let state = self.inner.lock.lock().unwrap_or_else(|e| e.into_inner());
        assert!(
            state.queue.is_empty(),
            "queue must still be empty after executor shutdown"
        );
        assert_eq!(
            state.unfinished, 0,
            "unfinished task count must be zero after executor shutdown"
        );
    }

    /// Returns the configured maximum number of worker threads.
    pub fn max_threads(&self) -> usize {
        self.inner
            .lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .max_threads
    }

    /// Returns the current number of spawned worker threads.
    pub fn thread_count(&self) -> usize {
        self.inner
            .lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .threads
            .len()
    }

    /// Returns the number of unfinished tasks (queued plus currently executing).
    pub fn unfinished_count(&self) -> usize {
        self.inner
            .lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .unfinished
    }

    /// Returns the number of pending tasks still waiting in the queue.
    pub fn queued_count(&self) -> usize {
        self.inner
            .lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .queue
            .len()
    }

    /// Returns `true` if executor shutdown has been initiated.
    pub fn is_closing(&self) -> bool {
        self.inner
            .lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .closing
    }

    /// Returns the handles of tasks currently executing on worker threads.
    pub fn current_tasks(&self) -> Vec<VlcRunnableHandle> {
        self.inner
            .lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .threads
            .iter()
            .filter_map(|t| t.current_task.map(|id| VlcRunnableHandle { id }))
            .collect()
    }
}

impl Drop for VlcExecutor {
    fn drop(&mut self) {
        let threads = {
            let mut state = self.inner.lock.lock().unwrap_or_else(|e| e.into_inner());
            if state.closing && state.threads.is_empty() {
                return;
            }

            state.closing = true;
            if !state.queue.is_empty() {
                let dropped = state.queue.len();
                state.queue.clear();
                state.unfinished = state.unfinished.saturating_sub(dropped);
                if state.unfinished == 0 {
                    self.inner.idle_wait.notify_all();
                }
            }
            self.inner.queue_wait.notify_all();
            std::mem::take(&mut state.threads)
        };

        for mut thread in threads {
            if let Some(handle) = thread.handle.take() {
                let _ = handle.join();
            }
        }
    }
}

/// C-API alias for [`VlcExecutor::new`] (`vlc_executor_New`).
pub fn vlc_executor_new(max_threads: usize) -> VlcResult<VlcExecutor> {
    VlcExecutor::new(max_threads)
}

/// C-API alias for [`VlcExecutor::submit`] (`vlc_executor_Submit`).
pub fn vlc_executor_submit(
    executor: &VlcExecutor,
    runnable: VlcRunnable,
) -> VlcResult<VlcRunnableHandle> {
    executor.submit(runnable)
}

/// C-API alias for [`VlcExecutor::cancel`] (`vlc_executor_Cancel`).
pub fn vlc_executor_cancel(executor: &VlcExecutor, handle: VlcRunnableHandle) -> bool {
    executor.cancel(handle)
}

/// C-API alias for [`VlcExecutor::wait_idle`] (`vlc_executor_WaitIdle`).
pub fn vlc_executor_wait_idle(executor: &VlcExecutor) {
    executor.wait_idle();
}

/// C-API alias for [`VlcExecutor::delete`] (`vlc_executor_Delete`).
pub fn vlc_executor_delete(executor: VlcExecutor) {
    executor.delete();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    struct Gate {
        state: Mutex<(usize, bool)>,
        cv: Condvar,
    }

    impl Gate {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                state: Mutex::new((0, false)),
                cv: Condvar::new(),
            })
        }

        fn arrive_and_wait(&self) {
            let mut guard = self.state.lock().unwrap();
            guard.0 += 1;
            self.cv.notify_all();
            let deadline = std::time::Instant::now() + Duration::from_secs(2);
            while !guard.1 {
                let now = std::time::Instant::now();
                assert!(now < deadline, "test gate timed out waiting for release");
                let (next, _) = self.cv.wait_timeout(guard, deadline - now).unwrap();
                guard = next;
            }
        }

        fn wait_arrivals(&self, expected: usize) {
            let mut guard = self.state.lock().unwrap();
            let deadline = std::time::Instant::now() + Duration::from_secs(2);
            while guard.0 < expected {
                let now = std::time::Instant::now();
                assert!(now < deadline, "test gate timed out waiting for arrivals");
                let (next, _) = self.cv.wait_timeout(guard, deadline - now).unwrap();
                guard = next;
            }
        }

        fn release(&self) {
            let mut guard = self.state.lock().unwrap();
            guard.1 = true;
            self.cv.notify_all();
        }
    }

    #[test]
    fn test_new_and_basic_submission() {
        assert!(matches!(
            vlc_executor_new(0),
            Err(VlcError::InvalidArg(_))
        ));

        let executor = vlc_executor_new(2).expect("executor should initialize");
        assert_eq!(executor.max_threads(), 2);
        assert_eq!(executor.thread_count(), 1);
        assert_eq!(executor.unfinished_count(), 0);

        let counter = Arc::new(AtomicUsize::new(0));
        for i in 0..4usize {
            let c = Arc::clone(&counter);
            let runnable = VlcRunnable::with_userdata(i, move |val| {
                c.fetch_add(val + 1, Ordering::SeqCst);
            });
            vlc_executor_submit(&executor, runnable).expect("submit should succeed");
        }

        assert!(executor.wait_idle_timeout(Duration::from_secs(2)));
        assert_eq!(counter.load(Ordering::SeqCst), 1 + 2 + 3 + 4);
        assert_eq!(executor.unfinished_count(), 0);
        assert_eq!(executor.queued_count(), 0);
        assert!(executor.current_tasks().is_empty());

        vlc_executor_delete(executor);
    }

    #[test]
    fn test_cancel_queued_running_and_completed_tasks() {
        let executor = VlcExecutor::new(1).expect("executor should initialize");
        let gate = Gate::new();
        let ran_b = Arc::new(AtomicUsize::new(0));
        let ran_c = Arc::new(AtomicUsize::new(0));

        let gate_task = Arc::clone(&gate);
        let h_a = executor
            .submit_fn(move || gate_task.arrive_and_wait())
            .unwrap();
        gate.wait_arrivals(1);

        let rb = Arc::clone(&ran_b);
        let h_b = executor
            .submit_fn(move || {
                rb.fetch_add(1, Ordering::SeqCst);
            })
            .unwrap();

        let rc = Arc::clone(&ran_c);
        let h_c = executor
            .submit_fn(move || {
                rc.fetch_add(1, Ordering::SeqCst);
            })
            .unwrap();

        // Task A is currently executing on the single worker thread.
        assert!(!vlc_executor_cancel(&executor, h_a));
        assert_eq!(executor.current_tasks(), vec![h_a]);

        // Task B is still queued and can be canceled once.
        assert!(vlc_executor_cancel(&executor, h_b));
        assert!(!vlc_executor_cancel(&executor, h_b));
        assert_eq!(executor.unfinished_count(), 2);

        // Wait timeout expires while gate is held.
        assert!(!executor.wait_idle_timeout(Duration::from_millis(1)));

        gate.release();
        vlc_executor_wait_idle(&executor);

        assert_eq!(ran_b.load(Ordering::SeqCst), 0);
        assert_eq!(ran_c.load(Ordering::SeqCst), 1);
        assert!(!vlc_executor_cancel(&executor, h_c));

        executor.delete();
    }

    #[test]
    fn test_dynamic_thread_scaling_to_max_threads() {
        let executor = VlcExecutor::new(3).expect("executor should initialize");
        assert_eq!(executor.thread_count(), 1);

        let gate = Gate::new();
        for _ in 0..3 {
            let g = Arc::clone(&gate);
            executor.submit_fn(move || g.arrive_and_wait()).unwrap();
        }

        gate.wait_arrivals(3);
        assert_eq!(executor.thread_count(), 3);
        assert_eq!(executor.unfinished_count(), 3);

        gate.release();
        executor.wait_idle();
        assert_eq!(executor.unfinished_count(), 0);
        assert_eq!(executor.thread_count(), 3);

        executor.delete();
    }

    #[test]
    fn test_drop_and_closing_rejects_submit() {
        let executor = VlcExecutor::new(1).expect("executor should initialize");
        let counter = Arc::new(AtomicUsize::new(0));
        let c = Arc::clone(&counter);
        executor
            .submit_fn(move || {
                c.fetch_add(1, Ordering::SeqCst);
            })
            .unwrap();
        executor.wait_idle();
        assert_eq!(counter.load(Ordering::SeqCst), 1);

        // Mark closing to verify submit rejects new tasks while closing, then
        // reset to test RAII Drop shutdown without explicit delete().
        {
            let mut state = executor.inner.lock.lock().unwrap();
            state.closing = true;
        }
        assert!(executor.is_closing());
        assert!(matches!(
            executor.submit_fn(|| {}),
            Err(VlcError::InvalidArg(_))
        ));

        {
            let mut state = executor.inner.lock.lock().unwrap();
            state.closing = false;
        }
        drop(executor);
    }
}
