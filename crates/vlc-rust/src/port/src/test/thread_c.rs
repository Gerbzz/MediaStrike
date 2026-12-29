//! Pure-Rust port of `videolan/vlc` `src/test/thread.c`.
//!
//! Upstream provenance:
//! - File: `src/test/thread.c` ("Test for thread API")
//! - Copyright (C) 2020 Marvin Scholz
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!
//! Provides safe Rust implementations and test scenarios mirroring VLC's thread
//! creation, cooperative cancellation, cleanup stacks, condition variables
//! (wait, timedwait, broadcast), latches, and microsecond tick sleep APIs.

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::{VlcError, VlcResult, VlcTick, vlc_tick_from_ms, vlc_tick_from_sec};

/// Magic data payload passed to spawned test threads (`thread_data_magic`).
pub const THREAD_DATA_MAGIC: i32 = 0x1234;

/// Magic return value expected from completed test threads (`thread_return_magic`).
pub const THREAD_RETURN_MAGIC: i32 = 0x4321;

/// Number of worker threads used in the condition broadcast test (`ARRAY_SIZE(threads)`).
pub const COND_BROADCAST_THREAD_COUNT: usize = 20;

/// Default timeout/sleep duration used in upstream `thread.c` (`VLC_TICK_FROM_MS(25)`).
pub const DEFAULT_TIMEOUT_TICK: VlcTick = vlc_tick_from_ms(25);

/// Long sleep duration used in cancellation tests (`VLC_TICK_FROM_SEC(10)`).
pub const LONG_SLEEP_TICK: VlcTick = vlc_tick_from_sec(10);

static MONOTONIC_EPOCH: OnceLock<Instant> = OnceLock::new();

/// Returns a monotonic VLC tick timestamp in microseconds (`vlc_tick_now`).
pub fn vlc_tick_now() -> VlcTick {
    let origin = MONOTONIC_EPOCH.get_or_init(Instant::now);
    let elapsed_us = origin.elapsed().as_micros();
    let clamped = i64::try_from(elapsed_us).unwrap_or(i64::MAX - 1);
    1_i64.saturating_add(clamped)
}

/// Sleeps for at least `delay` microseconds (`vlc_tick_sleep`).
pub fn vlc_tick_sleep(delay: VlcTick) {
    if delay <= 0 {
        return;
    }
    let deadline = vlc_tick_now().saturating_add(delay);
    loop {
        let now = vlc_tick_now();
        if now >= deadline {
            break;
        }
        let remaining_us = (deadline - now) as u64;
        thread::sleep(Duration::from_micros(remaining_us));
    }
}

/// Sentinel error indicating cooperative thread cancellation (`VLC_THREAD_CANCELED`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Canceled;

/// Outcome of joining a [`VlcThread`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ThreadExit<T> {
    /// Thread finished normally and returned `T`.
    Returned(T),
    /// Thread was cancelled before normal completion (`VLC_THREAD_CANCELED`).
    Canceled,
}

/// RAII cleanup handler mimicking `vlc_cleanup_push` / `vlc_cleanup_pop`.
///
/// If dropped without calling [`CleanupGuard::pop`], the registered cleanup
/// callback runs automatically (e.g., when a thread exits early due to cancellation).
pub struct CleanupGuard<F: FnOnce()> {
    callback: Option<F>,
}

impl<F: FnOnce()> CleanupGuard<F> {
    fn new(callback: F) -> Self {
        Self {
            callback: Some(callback),
        }
    }

    /// Pops the cleanup handler (`vlc_cleanup_pop`), executing it only if `execute` is `true`.
    pub fn pop(mut self, execute: bool) {
        if let Some(cb) = self.callback.take() {
            if execute {
                cb();
            }
        }
    }
}

impl<F: FnOnce()> Drop for CleanupGuard<F> {
    fn drop(&mut self) {
        if let Some(cb) = self.callback.take() {
            cb();
        }
    }
}

/// Per-thread cancellation and wake-up context passed to spawned [`VlcThread`] closures.
#[derive(Clone)]
pub struct ThreadContext {
    canceled: Arc<AtomicBool>,
    wake_mutex: Arc<Mutex<()>>,
    wake_cond: Arc<Condvar>,
}

impl ThreadContext {
    fn new() -> Self {
        Self {
            canceled: Arc::new(AtomicBool::new(false)),
            wake_mutex: Arc::new(Mutex::new(())),
            wake_cond: Arc::new(Condvar::new()),
        }
    }

    /// Returns `true` if cancellation has been requested for this thread.
    pub fn is_canceled(&self) -> bool {
        self.canceled.load(Ordering::Acquire)
    }

    /// Cooperative cancellation point (`vlc_testcancel`).
    pub fn test_cancel(&self) -> Result<(), Canceled> {
        if self.is_canceled() {
            Err(Canceled)
        } else {
            Ok(())
        }
    }

    /// Cancellable sleep for `delay` microseconds (`vlc_tick_sleep` / `sleep`).
    pub fn sleep(&self, delay: VlcTick) -> Result<(), Canceled> {
        self.test_cancel()?;
        if delay <= 0 {
            return Ok(());
        }
        let deadline = vlc_tick_now().saturating_add(delay);
        let mut guard = self.wake_mutex.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if self.is_canceled() {
                return Err(Canceled);
            }
            let now = vlc_tick_now();
            if now >= deadline {
                return Ok(());
            }
            let remaining = Duration::from_micros((deadline - now) as u64);
            let (next_guard, _) = self
                .wake_cond
                .wait_timeout(guard, remaining)
                .unwrap_or_else(|e| e.into_inner());
            guard = next_guard;
        }
    }

    /// Registers a cleanup callback on the current scope (`vlc_cleanup_push`).
    pub fn cleanup_push<F: FnOnce()>(&self, callback: F) -> CleanupGuard<F> {
        CleanupGuard::new(callback)
    }
}

/// Safe wrapper modeling `vlc_thread_t` with cooperative cancellation and join support.
pub struct VlcThread<T> {
    ctx: ThreadContext,
    handle: JoinHandle<Result<T, Canceled>>,
}

impl<T: Send + 'static> VlcThread<T> {
    /// Spawns a new thread (`vlc_clone`).
    pub fn spawn<F>(f: F) -> VlcResult<Self>
    where
        F: FnOnce(&ThreadContext) -> Result<T, Canceled> + Send + 'static,
    {
        let ctx = ThreadContext::new();
        let thread_ctx = ctx.clone();
        let handle = thread::Builder::new()
            .spawn(move || f(&thread_ctx))
            .map_err(|e| VlcError::Io(format!("vlc_clone failed: {e}")))?;
        Ok(Self { ctx, handle })
    }

    /// Requests cancellation of the thread and wakes any cancellable sleep (`vlc_cancel`).
    pub fn cancel(&self) {
        self.ctx.canceled.store(true, Ordering::Release);
        let _guard = self.ctx.wake_mutex.lock().unwrap_or_else(|e| e.into_inner());
        self.ctx.wake_cond.notify_all();
    }

    /// Waits for the thread to terminate and returns its [`ThreadExit`] (`vlc_join`).
    pub fn join(self) -> VlcResult<ThreadExit<T>> {
        match self.handle.join() {
            Ok(Ok(val)) => Ok(ThreadExit::Returned(val)),
            Ok(Err(Canceled)) => Ok(ThreadExit::Canceled),
            Err(_) => Err(VlcError::Generic("joined thread panicked".to_owned())),
        }
    }
}

/// Safe mutex wrapper mirroring `vlc_mutex_t`.
#[derive(Debug, Default)]
pub struct VlcMutex<T> {
    inner: Mutex<T>,
}

impl<T> VlcMutex<T> {
    /// Initializes a mutex wrapping `value` (`vlc_mutex_init`).
    pub fn new(value: T) -> Self {
        Self {
            inner: Mutex::new(value),
        }
    }

    /// Acquires the mutex (`vlc_mutex_lock`).
    pub fn lock(&self) -> VlcResult<MutexGuard<'_, T>> {
        self.inner
            .lock()
            .map_err(|_| VlcError::Generic("vlc_mutex_t poisoned".to_owned()))
    }
}

/// Safe condition variable wrapper mirroring `vlc_cond_t`.
#[derive(Debug, Default)]
pub struct VlcCond {
    inner: Condvar,
}

impl VlcCond {
    /// Initializes a condition variable (`vlc_cond_init`).
    pub fn new() -> Self {
        Self {
            inner: Condvar::new(),
        }
    }

    /// Wakes one thread waiting on this condition variable (`vlc_cond_signal`).
    pub fn signal(&self) {
        self.inner.notify_one();
    }

    /// Wakes all threads waiting on this condition variable (`vlc_cond_broadcast`).
    pub fn broadcast(&self) {
        self.inner.notify_all();
    }

    /// Atomically releases `guard` and waits for a signal (`vlc_cond_wait`).
    pub fn wait<'a, T>(&self, guard: MutexGuard<'a, T>) -> VlcResult<MutexGuard<'a, T>> {
        self.inner
            .wait(guard)
            .map_err(|_| VlcError::Generic("vlc_cond_wait mutex poisoned".to_owned()))
    }

    /// Atomically releases `guard` and waits until `deadline` or wakeup (`vlc_cond_timedwait`).
    ///
    /// Returns `Err(VlcError::Timeout)` if the monotonic deadline expires.
    pub fn timedwait<'a, T>(
        &self,
        guard: MutexGuard<'a, T>,
        deadline: VlcTick,
    ) -> VlcResult<MutexGuard<'a, T>> {
        let now = vlc_tick_now();
        if now >= deadline {
            return Err(VlcError::Timeout);
        }
        let remaining = Duration::from_micros((deadline - now) as u64);
        let (next_guard, wait_res) = self
            .inner
            .wait_timeout(guard, remaining)
            .map_err(|_| VlcError::Generic("vlc_cond_timedwait mutex poisoned".to_owned()))?;
        if wait_res.timed_out() {
            drop(next_guard);
            while vlc_tick_now() < deadline {
                thread::yield_now();
            }
            return Err(VlcError::Timeout);
        }
        Ok(next_guard)
    }

    /// Waits on `guard` until `deadline` or until `predicate` returns `true`.
    pub fn wait_until<'a, T, P>(
        &self,
        mut guard: MutexGuard<'a, T>,
        deadline: VlcTick,
        mut predicate: P,
    ) -> VlcResult<MutexGuard<'a, T>>
    where
        P: FnMut(&T) -> bool,
    {
        while !predicate(&*guard) {
            let now = vlc_tick_now();
            if now >= deadline {
                return Err(VlcError::Timeout);
            }
            let remaining = Duration::from_micros((deadline - now) as u64);
            let (next_guard, wait_res) = self
                .inner
                .wait_timeout(guard, remaining)
                .map_err(|_| VlcError::Generic("vlc_cond_timedwait mutex poisoned".to_owned()))?;
            guard = next_guard;
            if wait_res.timed_out() && !predicate(&*guard) {
                drop(guard);
                while vlc_tick_now() < deadline {
                    thread::yield_now();
                }
                return Err(VlcError::Timeout);
            }
        }
        Ok(guard)
    }
}

/// Thread-synchronization latch mirroring `vlc_latch_t`.
#[derive(Debug)]
pub struct VlcLatch {
    count: Mutex<usize>,
    cond: Condvar,
}

impl VlcLatch {
    /// Initializes a latch with an initial counter (`vlc_latch_init`).
    pub fn new(count: usize) -> Self {
        Self {
            count: Mutex::new(count),
            cond: Condvar::new(),
        }
    }

    /// Returns `true` when the latch counter has reached zero (`vlc_latch_is_ready`).
    pub fn is_ready(&self) -> bool {
        let guard = self.count.lock().unwrap_or_else(|e| e.into_inner());
        *guard == 0
    }

    /// Decrements the latch counter by `n`, waking waiters if it reaches zero (`vlc_latch_count_down`).
    pub fn count_down(&self, n: usize) {
        let mut guard = self.count.lock().unwrap_or_else(|e| e.into_inner());
        *guard = guard.saturating_sub(n);
        if *guard == 0 {
            self.cond.notify_all();
        }
    }

    /// Decrements the latch counter by `n` and waits until the counter reaches zero (`vlc_latch_count_down_and_wait`).
    pub fn count_down_and_wait(&self, n: usize) {
        let mut guard = self.count.lock().unwrap_or_else(|e| e.into_inner());
        *guard = guard.saturating_sub(n);
        if *guard == 0 {
            self.cond.notify_all();
            return;
        }
        while *guard > 0 {
            guard = self.cond.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Waits until the latch counter reaches zero (`vlc_latch_wait`).
    pub fn wait(&self) {
        let mut guard = self.count.lock().unwrap_or_else(|e| e.into_inner());
        while *guard > 0 {
            guard = self.cond.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Waits up to `timeout` for the latch counter to reach zero.
    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        let guard = self.count.lock().unwrap_or_else(|e| e.into_inner());
        let (guard, _) = self
            .cond
            .wait_timeout_while(guard, timeout, |c| *c > 0)
            .unwrap_or_else(|e| e.into_inner());
        *guard == 0
    }
}

/// Shared state for condition variable tests (`struct cond_data`).
pub struct CondData {
    /// Count of threads starting, or `-1` when threads may exit.
    pub state: VlcMutex<isize>,
    /// Signaled when a worker thread has started.
    pub cond_started: VlcCond,
    /// Waited on by worker threads before terminating.
    pub cond_end: VlcCond,
}

impl CondData {
    /// Initializes `CondData` for `count` worker threads (`cond_data_init`).
    pub fn new(count: isize) -> VlcResult<Self> {
        if count <= 0 {
            return Err(VlcError::InvalidArg(
                "CondData count must be positive".to_owned(),
            ));
        }
        Ok(Self {
            state: VlcMutex::new(count),
            cond_started: VlcCond::new(),
            cond_end: VlcCond::new(),
        })
    }
}

fn worker_cond_wait(data: &CondData) -> VlcResult<i32> {
    {
        let mut state = data.state.lock()?;
        *state -= 1;
        data.cond_started.signal();
    }
    {
        let mut state = data.state.lock()?;
        while *state != -1 {
            state = data.cond_end.wait(state)?;
        }
    }
    Ok(THREAD_RETURN_MAGIC)
}

/// Tests simple thread creation and joining (`test__thread_create`).
pub fn run_thread_create() -> VlcResult<()> {
    let data = THREAD_DATA_MAGIC;
    let th = VlcThread::spawn(move |_ctx| {
        assert_eq!(data, THREAD_DATA_MAGIC);
        Ok(THREAD_RETURN_MAGIC)
    })?;
    let exit = th.join()?;
    assert_eq!(exit, ThreadExit::Returned(THREAD_RETURN_MAGIC));
    Ok(())
}

/// Tests simple thread cancellation during a long sleep (`test__thread_cancelation`).
pub fn run_thread_cancelation() -> VlcResult<()> {
    let data = THREAD_DATA_MAGIC;
    let th: VlcThread<()> = VlcThread::spawn(move |ctx| {
        assert_eq!(data, THREAD_DATA_MAGIC);
        loop {
            ctx.sleep(LONG_SLEEP_TICK)?;
        }
    })?;
    th.cancel();
    let exit = th.join()?;
    assert_eq!(exit, ThreadExit::Canceled);
    Ok(())
}

/// Tests thread cancellation with an active cleanup handler (`test__thread_cancelation_with_cleanup`).
pub fn run_thread_cancelation_with_cleanup() -> VlcResult<()> {
    let cleanup_state = Arc::new(AtomicI32::new(0));
    let worker_state = Arc::clone(&cleanup_state);

    let th: VlcThread<()> = VlcThread::spawn(move |ctx| {
        assert_eq!(worker_state.load(Ordering::Acquire), 0);
        let cleanup_target = Arc::clone(&worker_state);
        let _cleanup = ctx.cleanup_push(move || {
            let prev = cleanup_target.swap(1, Ordering::AcqRel);
            assert_eq!(prev, 0);
        });
        loop {
            ctx.test_cancel()?;
            thread::yield_now();
        }
    })?;

    th.cancel();
    let exit = th.join()?;
    assert_eq!(exit, ThreadExit::Canceled);
    assert_eq!(cleanup_state.load(Ordering::Acquire), 1);
    Ok(())
}

/// Tests waiting on a condition variable and signaling a single thread (`test__cond_wait`).
pub fn run_cond_wait() -> VlcResult<()> {
    let data = Arc::new(CondData::new(1)?);
    let worker_data = Arc::clone(&data);

    let th = VlcThread::spawn(move |_ctx| {
        worker_cond_wait(&worker_data).map_err(|_| Canceled)
    })?;

    {
        let mut state = data.state.lock()?;
        while *state != 0 {
            state = data.cond_started.wait(state)?;
        }
        *state = -1;
        data.cond_end.signal();
    }

    let exit = th.join()?;
    assert_eq!(exit, ThreadExit::Returned(THREAD_RETURN_MAGIC));
    Ok(())
}

/// Tests broadcasting a condition variable to wake `thread_count` threads (`test__cond_broadcast`).
pub fn run_cond_broadcast(thread_count: usize) -> VlcResult<()> {
    let data = Arc::new(CondData::new(thread_count as isize)?);
    let mut threads = Vec::with_capacity(thread_count);

    for _ in 0..thread_count {
        let worker_data = Arc::clone(&data);
        let th = VlcThread::spawn(move |_ctx| {
            worker_cond_wait(&worker_data).map_err(|_| Canceled)
        })?;
        threads.push(th);
    }

    {
        let mut state = data.state.lock()?;
        while *state > 0 {
            state = data.cond_started.wait(state)?;
        }
        *state = -1;
        data.cond_end.broadcast();
    }

    for th in threads {
        let exit = th.join()?;
        assert_eq!(exit, ThreadExit::Returned(THREAD_RETURN_MAGIC));
    }
    Ok(())
}

/// Tests waiting on a condition variable until `timeout` expires (`test__cond_wait_timeout`).
pub fn run_cond_wait_timeout(timeout: VlcTick) -> VlcResult<()> {
    let data = Arc::new(CondData::new(1)?);
    let worker_data = Arc::clone(&data);

    let th = VlcThread::spawn(move |_ctx| {
        {
            let mut state = worker_data.state.lock().map_err(|_| Canceled)?;
            *state -= 1;
            worker_data.cond_started.signal();
        }
        {
            let state = worker_data.state.lock().map_err(|_| Canceled)?;
            let now = vlc_tick_now();
            let deadline = now.saturating_add(timeout);
            let res = worker_data
                .cond_end
                .wait_until(state, deadline, |s| *s == -1);
            assert_eq!(res.err(), Some(VlcError::Timeout));
            let elapsed = vlc_tick_now() - now;
            assert!(elapsed >= timeout);
        }
        Ok(THREAD_RETURN_MAGIC)
    })?;

    {
        let mut state = data.state.lock()?;
        while *state != 0 {
            state = data.cond_started.wait(state)?;
        }
    }

    let exit = th.join()?;
    assert_eq!(exit, ThreadExit::Returned(THREAD_RETURN_MAGIC));
    Ok(())
}

/// Tests latch synchronization across single and multi-thread flows (`test__latch`).
pub fn run_latch() -> VlcResult<()> {
    let l0 = VlcLatch::new(0);
    assert!(l0.is_ready());
    l0.wait();
    assert!(l0.is_ready());

    let l5 = VlcLatch::new(5);
    assert!(!l5.is_ready());
    l5.count_down(3);
    assert!(!l5.is_ready());
    l5.count_down_and_wait(2);
    assert!(l5.is_ready());
    l5.wait();
    assert!(l5.is_ready());

    let l2 = Arc::new(VlcLatch::new(2));
    let worker_latch = Arc::clone(&l2);
    let th = VlcThread::spawn(move |_ctx| {
        assert!(!worker_latch.is_ready());
        worker_latch.count_down(1);
        worker_latch.wait();
        assert!(worker_latch.is_ready());
        Ok(())
    })?;

    l2.count_down_and_wait(1);
    let exit = th.join()?;
    assert_eq!(exit, ThreadExit::Returned(()));
    Ok(())
}

/// Tests cancelling a thread blocked in `vlc_tick_sleep` (`test__vlc_tick_sleep_cancelation`).
pub fn run_vlc_tick_sleep_cancelation() -> VlcResult<()> {
    let data = THREAD_DATA_MAGIC;
    let th = VlcThread::spawn(move |ctx| {
        assert_eq!(data, THREAD_DATA_MAGIC);
        ctx.sleep(LONG_SLEEP_TICK)?;
        Ok(THREAD_RETURN_MAGIC)
    })?;
    th.cancel();
    let exit = th.join()?;
    assert_eq!(exit, ThreadExit::Canceled);
    Ok(())
}

/// Tests sleeping for `delay` microseconds (`test__vlc_tick_sleep`).
pub fn run_vlc_tick_sleep(delay: VlcTick) -> VlcResult<()> {
    let now = vlc_tick_now();
    vlc_tick_sleep(delay);
    let elapsed = vlc_tick_now() - now;
    assert!(elapsed >= delay);
    Ok(())
}

/// Runs the full upstream `main` test sequence from `src/test/thread.c`.
pub fn run_all_tests() -> VlcResult<()> {
    run_thread_create()?;
    run_thread_cancelation()?;
    run_thread_cancelation_with_cleanup()?;
    run_cond_wait()?;
    run_cond_wait_timeout(DEFAULT_TIMEOUT_TICK)?;
    run_cond_broadcast(COND_BROADCAST_THREAD_COUNT)?;
    run_latch()?;
    run_vlc_tick_sleep_cancelation()?;
    run_vlc_tick_sleep(DEFAULT_TIMEOUT_TICK)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_create_and_cancel_paths() {
        assert_eq!(THREAD_DATA_MAGIC, 0x1234);
        assert_eq!(THREAD_RETURN_MAGIC, 0x4321);
        assert_eq!(DEFAULT_TIMEOUT_TICK, 25_000);
        assert_eq!(LONG_SLEEP_TICK, 10_000_000);

        run_thread_create().expect("thread create test failed");
        run_thread_cancelation().expect("thread cancelation test failed");
        run_vlc_tick_sleep_cancelation().expect("tick sleep cancelation test failed");
    }

    #[test]
    fn thread_cancelation_and_cleanup_guard() {
        run_thread_cancelation_with_cleanup().expect("cleanup cancelation test failed");

        let ran = Arc::new(AtomicI32::new(0));
        {
            let r1 = Arc::clone(&ran);
            let g1 = CleanupGuard::new(move || {
                r1.fetch_add(1, Ordering::AcqRel);
            });
            g1.pop(false);
        }
        assert_eq!(ran.load(Ordering::Acquire), 0);

        {
            let r2 = Arc::clone(&ran);
            let g2 = CleanupGuard::new(move || {
                r2.fetch_add(1, Ordering::AcqRel);
            });
            g2.pop(true);
        }
        assert_eq!(ran.load(Ordering::Acquire), 1);
    }

    #[test]
    fn cond_wait_and_broadcast_20_threads() {
        assert!(CondData::new(0).is_err());
        run_cond_wait().expect("cond wait test failed");
        run_cond_broadcast(COND_BROADCAST_THREAD_COUNT).expect("cond broadcast test failed");
    }

    #[test]
    fn cond_timedwait_and_tick_sleep_sub_5ms() {
        let short_delay = vlc_tick_from_ms(1);
        run_cond_wait_timeout(short_delay).expect("cond wait timeout test failed");
        run_vlc_tick_sleep(short_delay).expect("vlc tick sleep test failed");
    }

    #[test]
    fn latch_single_and_multi_thread() {
        run_latch().expect("latch test failed");
        let l = VlcLatch::new(1);
        assert!(!l.wait_timeout(Duration::from_micros(100)));
        l.count_down(1);
        assert!(l.wait_timeout(Duration::from_millis(1)));
    }
}
