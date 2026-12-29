//! Pure-Rust port of `videolan/vlc` `src/test/executor.c`.
//!
//! Upstream provenance:
//! - File: `src/test/executor.c` (Copyright (C) 2020 Videolabs, VLC authors and VideoLAN)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Ports the complete VLC executor test suite (`test_single_runnable`,
//! `test_multiple_runnables`, `test_blocking_delete`, `test_cancel`, and
//! `test_task_chain`) along with a self-contained pure-Rust `VlcExecutor`
//! implementation matching `vlc_executor_New`, `vlc_executor_Submit`,
//! `vlc_executor_Cancel`, `vlc_executor_WaitIdle`, and `vlc_executor_Delete`.

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Name assigned to spawned executor worker threads (`"vlc-exec-runner"`).
pub const EXECUTOR_THREAD_NAME: &str = "vlc-exec-runner";

/// Number of runnables submitted in `test_multiple_runnables`.
pub const MULTIPLE_RUNNABLES_COUNT: usize = 300;

/// Default delay (in milliseconds) used by `test_blocking_delete` in upstream VLC.
pub const DEFAULT_BLOCKING_DELAY_MS: i64 = 100;

/// Number of tasks submitted in `test_cancel`.
pub const CANCEL_TASK_COUNT: usize = 40;

/// Default task delay (in milliseconds) used by `test_cancel` in upstream VLC.
pub const DEFAULT_CANCEL_TASK_DELAY_MS: i64 = 100;

/// Default wait duration before cancellation (in milliseconds) used by `test_cancel`.
pub const DEFAULT_CANCEL_WAIT_MS: i64 = 150;

/// Default array size used by `test_task_chain` (`0..100`).
pub const TASK_CHAIN_COUNT: usize = 100;

static NEXT_RUNNABLE_ID: AtomicU64 = AtomicU64::new(1);

/// Sleeps for `delay` VLC ticks (microseconds) when `delay > 0` (`vlc_tick_sleep`).
pub fn vlc_tick_sleep(delay: VlcTick) {
    if delay > 0 {
        std::thread::sleep(Duration::from_micros(delay as u64));
    }
}

/// Opaque handle identifying a submitted [`VlcRunnable`] for cancellation
/// via [`VlcExecutor::cancel`].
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

/// Task submitted to [`VlcExecutor`] (upstream `struct vlc_runnable`).
pub struct VlcRunnable {
    id: u64,
    run: Box<dyn FnOnce() + Send + 'static>,
}

impl VlcRunnable {
    /// Creates a runnable from a `Send + 'static` closure.
    pub fn new<F>(run: F) -> Self
    where
        F: FnOnce() + Send + 'static,
    {
        Self {
            id: NEXT_RUNNABLE_ID.fetch_add(1, Ordering::Relaxed),
            run: Box::new(run),
        }
    }

    /// Creates a runnable with explicit `userdata`, mirroring `struct vlc_runnable`.
    pub fn with_userdata<T, F>(userdata: T, run: F) -> Self
    where
        T: Send + 'static,
        F: FnOnce(T) + Send + 'static,
    {
        Self::new(move || run(userdata))
    }

    /// Returns the cancellation handle for this runnable.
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

struct ExecutorThread {
    id: u64,
    handle: Option<JoinHandle<()>>,
    current_task: Option<u64>,
}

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
    /// Creates a new executor with up to `max_threads` threads (`vlc_executor_New`).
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

    /// Submits a runnable for execution (`vlc_executor_Submit`).
    pub fn submit(&self, runnable: VlcRunnable) -> VlcResult<VlcRunnableHandle> {
        let handle = runnable.handle();
        let mut state = self.inner.lock.lock().unwrap_or_else(|e| e.into_inner());

        if state.closing {
            return Err(VlcError::InvalidArg(
                "cannot submit a runnable to a closing executor".to_owned(),
            ));
        }

        state.queue.push_back(QueuedRunnable {
            id: runnable.id,
            run: runnable.run,
        });
        self.inner.queue_wait.notify_one();

        state.unfinished += 1;
        if state.unfinished > state.threads.len() && state.threads.len() < state.max_threads {
            let _ = spawn_thread_locked(&self.inner, &mut state);
        }

        Ok(handle)
    }

    /// Submits a closure directly without constructing a [`VlcRunnable`] manually.
    pub fn submit_fn<F>(&self, run: F) -> VlcResult<VlcRunnableHandle>
    where
        F: FnOnce() + Send + 'static,
    {
        self.submit(VlcRunnable::new(run))
    }

    /// Cancels a queued runnable before it begins executing (`vlc_executor_Cancel`).
    pub fn cancel(&self, handle: VlcRunnableHandle) -> bool {
        let mut state = self.inner.lock.lock().unwrap_or_else(|e| e.into_inner());

        if let Some(idx) = state.queue.iter().position(|item| item.id == handle.id) {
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

    /// Waits until all submitted tasks are completed or canceled (`vlc_executor_WaitIdle`).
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
    pub fn wait_idle_timeout(&self, timeout: Duration) -> bool {
        let mut state = self.inner.lock.lock().unwrap_or_else(|e| e.into_inner());
        let deadline = Instant::now() + timeout;
        while state.unfinished > 0 {
            let now = Instant::now();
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

    /// Deletes the executor after joining all worker threads (`vlc_executor_Delete`).
    ///
    /// # Panics
    ///
    /// Panics if queued unstarted tasks remain when `delete` is called or if
    /// unfinished tasks remain after all worker threads join.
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
        assert!(state.queue.is_empty());
        assert_eq!(state.unfinished, 0);
    }

    /// Returns the number of spawned worker threads.
    pub fn thread_count(&self) -> usize {
        self.inner
            .lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .threads
            .len()
    }

    /// Returns the number of unfinished tasks (queued + running).
    pub fn unfinished_count(&self) -> usize {
        self.inner
            .lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .unfinished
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

#[derive(Debug, Default)]
struct TestDataState {
    started: usize,
    ended: usize,
    delay: VlcTick,
}

/// Shared synchronization counter state used by the executor tests
/// (upstream `struct data`).
#[derive(Debug)]
pub struct TestData {
    state: Mutex<TestDataState>,
    cond: Condvar,
}

impl TestData {
    /// Initializes a new [`TestData`] with zero counters and zero delay (`InitData`).
    pub fn new() -> Arc<Self> {
        Self::with_delay(0)
    }

    /// Initializes a new [`TestData`] with an explicit task execution `delay`.
    pub fn with_delay(delay: VlcTick) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(TestDataState {
                started: 0,
                ended: 0,
                delay,
            }),
            cond: Condvar::new(),
        })
    }

    /// Returns `(started, ended)` atomically under the internal mutex.
    pub fn counts(&self) -> (usize, usize) {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        (guard.started, guard.ended)
    }

    /// Returns the number of started tasks.
    pub fn started(&self) -> usize {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).started
    }

    /// Returns the number of completed tasks.
    pub fn ended(&self) -> usize {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).ended
    }

    /// Returns the configured execution delay in VLC ticks.
    pub fn delay(&self) -> VlcTick {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).delay
    }

    /// Waits up to `timeout` until `started >= target`.
    pub fn wait_started(&self, target: usize, timeout: Duration) -> bool {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let deadline = Instant::now() + timeout;
        while guard.started < target {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let (next, wait_res) = self
                .cond
                .wait_timeout(guard, deadline - now)
                .unwrap_or_else(|e| e.into_inner());
            guard = next;
            if wait_res.timed_out() && guard.started < target {
                return false;
            }
        }
        true
    }

    /// Waits up to `timeout` until `ended >= target`.
    pub fn wait_ended(&self, target: usize, timeout: Duration) -> bool {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let deadline = Instant::now() + timeout;
        while guard.ended < target {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let (next, wait_res) = self
                .cond
                .wait_timeout(guard, deadline - now)
                .unwrap_or_else(|e| e.into_inner());
            guard = next;
            if wait_res.timed_out() && guard.ended < target {
                return false;
            }
        }
        true
    }
}

/// Task callback mirroring upstream `RunIncrement`.
///
/// Increments `started`, optionally sleeps for `data.delay`, then increments
/// `ended` and signals the condition variable.
pub fn run_increment(data: &TestData) {
    let delay = {
        let mut guard = data.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.started += 1;
        data.cond.notify_all();
        guard.delay
    };

    if delay > 0 {
        vlc_tick_sleep(delay);
    }

    {
        let mut guard = data.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.ended += 1;
        data.cond.notify_all();
    }
}

/// Recursive array-doubling task state mirroring upstream `struct doubler_task`.
#[derive(Clone)]
pub struct DoublerTask {
    executor: Arc<ExecutorInner>,
    array: Arc<Vec<AtomicI32>>,
    offset: usize,
    count: usize,
}

impl DoublerTask {
    /// Submits a recursive doubler task over `array[offset..offset + count]`
    /// (upstream `SpawnDoublerTask`).
    pub fn spawn(
        executor: &VlcExecutor,
        array: Arc<Vec<AtomicI32>>,
        offset: usize,
        count: usize,
    ) -> VlcResult<VlcRunnableHandle> {
        spawn_doubler_inner(&executor.inner, array, offset, count)
    }

    /// Executes one step of the recursive doubler task (upstream `DoublerRun`).
    pub fn run(self) {
        if self.count == 0 {
            return;
        }
        if self.count == 1 {
            let prev = self.array[self.offset].load(Ordering::Relaxed);
            self.array[self.offset].store(prev * 2, Ordering::Relaxed);
        } else {
            let half = self.count / 2;
            spawn_doubler_inner(&self.executor, Arc::clone(&self.array), self.offset, half)
                .expect("left half doubler spawn must succeed");
            spawn_doubler_inner(
                &self.executor,
                Arc::clone(&self.array),
                self.offset + half,
                self.count - half,
            )
            .expect("right half doubler spawn must succeed");
        }
    }
}

fn spawn_doubler_inner(
    inner: &Arc<ExecutorInner>,
    array: Arc<Vec<AtomicI32>>,
    offset: usize,
    count: usize,
) -> VlcResult<VlcRunnableHandle> {
    let task = DoublerTask {
        executor: Arc::clone(inner),
        array,
        offset,
        count,
    };
    let runnable = VlcRunnable::with_userdata(task, DoublerTask::run);
    let handle = runnable.handle();

    let mut state = inner.lock.lock().unwrap_or_else(|e| e.into_inner());
    if state.closing {
        return Err(VlcError::InvalidArg(
            "cannot submit doubler task to a closing executor".to_owned(),
        ));
    }

    state.queue.push_back(QueuedRunnable {
        id: runnable.id,
        run: runnable.run,
    });
    inner.queue_wait.notify_one();

    state.unfinished += 1;
    if state.unfinished > state.threads.len() && state.threads.len() < state.max_threads {
        let _ = spawn_thread_locked(inner, &mut state);
    }

    Ok(handle)
}

/// Ports `test_single_runnable()` from `src/test/executor.c`.
pub fn test_single_runnable() {
    let executor = vlc_executor_new(1).expect("executor creation should succeed");
    let data = TestData::new();

    let data_clone = Arc::clone(&data);
    let runnable = VlcRunnable::with_userdata(data_clone, |d| run_increment(&d));
    vlc_executor_submit(&executor, runnable).expect("submit should succeed");

    assert!(
        data.wait_ended(1, Duration::from_secs(2)),
        "single runnable did not finish in time"
    );
    assert_eq!(data.ended(), 1);

    vlc_executor_delete(executor);
}

/// Ports `test_multiple_runnables()` from `src/test/executor.c`.
pub fn test_multiple_runnables(count: usize) {
    let executor = vlc_executor_new(3).expect("executor creation should succeed");
    let shared_data = TestData::new();

    for _ in 0..count {
        let data_clone = Arc::clone(&shared_data);
        let runnable = VlcRunnable::with_userdata(data_clone, |d| run_increment(&d));
        vlc_executor_submit(&executor, runnable).expect("submit should succeed");
    }

    assert!(
        shared_data.wait_ended(count, Duration::from_secs(2)),
        "multiple runnables did not finish in time"
    );
    assert_eq!(shared_data.ended(), count);

    vlc_executor_delete(executor);
}

/// Ports `test_blocking_delete()` from `src/test/executor.c` with configurable `delay`.
pub fn test_blocking_delete_with_delay(delay: VlcTick) {
    let executor = vlc_executor_new(1).expect("executor creation should succeed");
    let data = TestData::with_delay(delay);

    let data_clone = Arc::clone(&data);
    let runnable = VlcRunnable::with_userdata(data_clone, |d| run_increment(&d));
    vlc_executor_submit(&executor, runnable).expect("submit should succeed");

    assert!(
        data.wait_started(1, Duration::from_secs(2)),
        "runnable did not start in time"
    );

    vlc_executor_delete(executor);

    assert_eq!(data.ended(), 1);
}

/// Ports `test_cancel()` from `src/test/executor.c` with configurable timing and task count.
pub fn test_cancel_with_params(
    task_count: usize,
    task_delay: VlcTick,
    wait_before_cancel: VlcTick,
) -> (usize, usize) {
    let executor = vlc_executor_new(4).expect("executor creation should succeed");
    let shared_data = TestData::with_delay(task_delay);

    let mut handles = Vec::with_capacity(task_count);
    for _ in 0..task_count {
        let data_clone = Arc::clone(&shared_data);
        let runnable = VlcRunnable::with_userdata(data_clone, |d| run_increment(&d));
        let handle = vlc_executor_submit(&executor, runnable).expect("submit should succeed");
        handles.push(handle);
    }

    if wait_before_cancel > 0 {
        vlc_tick_sleep(wait_before_cancel);
    }

    let mut canceled = 0usize;
    for handle in handles {
        if vlc_executor_cancel(&executor, handle) {
            canceled += 1;
        }
    }

    assert!(canceled + shared_data.started() <= task_count);

    vlc_executor_delete(executor);

    let (started, ended) = shared_data.counts();
    assert_eq!(started, ended);
    assert_eq!(canceled + ended, task_count);
    (canceled, ended)
}

/// Ports `test_task_chain()` from `src/test/executor.c` for `0..count`.
pub fn test_task_chain(count: usize) -> Vec<i32> {
    let executor = vlc_executor_new(4).expect("executor creation should succeed");
    let array = Arc::new((0..count as i32).map(AtomicI32::new).collect::<Vec<_>>());

    DoublerTask::spawn(&executor, Arc::clone(&array), 0, count)
        .expect("initial doubler spawn must succeed");

    assert!(
        executor.wait_idle_timeout(Duration::from_secs(2)),
        "task chain did not reach idle in time"
    );
    vlc_executor_delete(executor);

    let result: Vec<i32> = array
        .iter()
        .map(|cell| cell.load(Ordering::Relaxed))
        .collect();
    for (i, &val) in result.iter().enumerate() {
        assert_eq!(val, 2 * i as i32);
    }
    result
}

/// Runs the full upstream `src/test/executor.c` suite (`main(void)`).
pub fn run_all_executor_tests() {
    test_single_runnable();
    test_multiple_runnables(MULTIPLE_RUNNABLES_COUNT);
    test_blocking_delete_with_delay(vlc_tick_from_ms(DEFAULT_BLOCKING_DELAY_MS));
    test_cancel_with_params(
        CANCEL_TASK_COUNT,
        vlc_tick_from_ms(DEFAULT_CANCEL_TASK_DELAY_MS),
        vlc_tick_from_ms(DEFAULT_CANCEL_WAIT_MS),
    );
    test_task_chain(TASK_CHAIN_COUNT);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_and_multiple_runnables_complete() {
        test_single_runnable();
        test_multiple_runnables(MULTIPLE_RUNNABLES_COUNT);
    }

    #[test]
    fn blocking_delete_waits_for_active_task() {
        test_blocking_delete_with_delay(vlc_tick_from_ms(1));
    }

    #[test]
    fn cancel_partitions_started_and_queued_tasks() {
        let (canceled, ended) =
            test_cancel_with_params(CANCEL_TASK_COUNT, vlc_tick_from_ms(1), vlc_tick_from_ms(1));
        assert_eq!(canceled + ended, CANCEL_TASK_COUNT);
    }

    #[test]
    fn task_chain_doubles_all_elements() {
        let result = test_task_chain(TASK_CHAIN_COUNT);
        assert_eq!(result.len(), TASK_CHAIN_COUNT);
        assert_eq!(result[0], 0);
        assert_eq!(result[TASK_CHAIN_COUNT - 1], 2 * (TASK_CHAIN_COUNT as i32 - 1));
    }

    #[test]
    fn zero_threads_and_empty_chain_edge_cases() {
        assert!(matches!(
            vlc_executor_new(0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(test_task_chain(0).is_empty());
    }
}
