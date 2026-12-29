//! Pure-Rust port of `videolan/vlc` `include/vlc_threads.h` — portable threads,
//! synchronization primitives, cooperative cancellation, thread-local storage,
//! monotonic tick clocks, and asynchronous timers.
//!
//! Upstream source: `videolan/vlc` `include/vlc_threads.h`
//! License: LGPL-2.1-or-later / GPL-2.0-or-later (preserving upstream VLC provenance).

use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Whether LibVLC threads map to POSIX threads on this target.
pub const LIBVLC_USE_PTHREAD: bool = cfg!(all(unix, not(target_os = "android")));

/// Whether LibVLC thread cancellation cleanup uses POSIX semantics on this target.
pub const LIBVLC_USE_PTHREAD_CLEANUP: bool = cfg!(unix);

/// Sentinel value representing a canceled thread (`VLC_THREAD_CANCELED`).
pub const VLC_THREAD_CANCELED: usize = usize::MAX;

/// Hard minimum sleep threshold (10 ms = 1 tick at 100 Hz).
pub const VLC_HARD_MIN_SLEEP: VlcTick = vlc_tick_from_ms(10);

/// Soft minimum sleep threshold (9 seconds).
pub const VLC_SOFT_MIN_SLEEP: VlcTick = vlc_tick_from_sec(9);

/// Timer value to disarm an armed timer (`VLC_TIMER_DISARM`).
pub const VLC_TIMER_DISARM: VlcTick = 0;

/// Timer interval indicating a one-shot timer (`VLC_TIMER_FIRE_ONCE`).
pub const VLC_TIMER_FIRE_ONCE: VlcTick = 0;

/// Maximum length of an OS thread name on Linux (16 bytes including NUL -> 15 bytes).
pub const VLC_THREAD_NAME_MAX_LEN: usize = 15;

// ---------------------------------------------------------------------------
// Thread IDs, names, and cooperative cancellation
// ---------------------------------------------------------------------------

static NEXT_THREAD_ID: AtomicU64 = AtomicU64::new(1);

struct ThreadCancelState {
    id: u64,
    enabled: bool,
    cancelled: Arc<AtomicBool>,
    was_canceled: bool,
    name: Option<String>,
    cleanup_stack: Vec<VlcCleanupItem>,
}

impl ThreadCancelState {
    fn new() -> Self {
        Self {
            id: NEXT_THREAD_ID.fetch_add(1, Ordering::Relaxed),
            enabled: true,
            cancelled: Arc::new(AtomicBool::new(false)),
            was_canceled: false,
            name: None,
            cleanup_stack: Vec::new(),
        }
    }
}

thread_local! {
    static THREAD_STATE: RefCell<ThreadCancelState> = RefCell::new(ThreadCancelState::new());
}

/// Entry stored on the thread-local cancellation cleanup stack (`vlc_cleanup_t`).
pub struct VlcCleanupItem {
    routine: Box<dyn FnOnce()>,
}

impl VlcCleanupItem {
    /// Creates a new cleanup item wrapping `routine`.
    pub fn new<F>(routine: F) -> Self
    where
        F: FnOnce() + 'static,
    {
        Self {
            routine: Box::new(routine),
        }
    }

    fn run(self) {
        (self.routine)();
    }
}

/// Returns a non-zero unique identifier for the calling thread (`vlc_thread_id`).
#[must_use]
pub fn vlc_thread_id() -> u64 {
    THREAD_STATE
        .try_with(|cell| cell.borrow().id)
        .unwrap_or(1)
}

/// Checks and truncates a thread name to `VLC_THREAD_NAME_MAX_LEN` UTF-8 boundary bytes.
#[must_use]
pub fn check_name_length(thread_name: &str) -> &str {
    if thread_name.len() <= VLC_THREAD_NAME_MAX_LEN {
        return thread_name;
    }
    let mut end = VLC_THREAD_NAME_MAX_LEN;
    while end > 0 && !thread_name.is_char_boundary(end) {
        end -= 1;
    }
    &thread_name[..end]
}

/// Sets the name of the calling thread (`vlc_thread_set_name`).
///
/// Matches VLC's 16-byte (including NUL) Linux limit by storing up to 15 bytes.
pub fn vlc_thread_set_name(name: &str) {
    let truncated = check_name_length(name).to_owned();
    let _ = THREAD_STATE.try_with(|cell| {
        cell.borrow_mut().name = Some(truncated);
    });
}

/// Returns the thread name set via [`vlc_thread_set_name`], if any.
#[must_use]
pub fn vlc_thread_get_name() -> Option<String> {
    THREAD_STATE
        .try_with(|cell| cell.borrow().name.clone())
        .ok()
        .flatten()
}

/// Disables thread cancellation for the calling thread and returns the previous state (`vlc_savecancel`).
pub fn vlc_savecancel() -> i32 {
    THREAD_STATE
        .try_with(|cell| {
            let mut st = cell.borrow_mut();
            let prev = if st.enabled { 1 } else { 0 };
            st.enabled = false;
            prev
        })
        .unwrap_or(1)
}

/// Restores the cancellation state previously returned by [`vlc_savecancel`] (`vlc_restorecancel`).
pub fn vlc_restorecancel(state: i32) {
    let _ = THREAD_STATE.try_with(|cell| {
        cell.borrow_mut().enabled = state != 0;
    });
}

/// Registers a thread cancellation cleanup handler (`vlc_control_cancel` push).
pub fn vlc_control_cancel_push<F>(routine: F)
where
    F: FnOnce() + 'static,
{
    let _ = THREAD_STATE.try_with(|cell| {
        cell.borrow_mut()
            .cleanup_stack
            .push(VlcCleanupItem::new(routine));
    });
}

/// Unregisters the most recently pushed cancellation cleanup handler without running it (`vlc_control_cancel` pop).
pub fn vlc_control_cancel_pop() {
    let _ = THREAD_STATE.try_with(|cell| {
        let _ = cell.borrow_mut().cleanup_stack.pop();
    });
}

/// Runs all registered cancellation cleanup handlers in LIFO order.
fn run_cleanup_stack() {
    let items: Vec<VlcCleanupItem> = THREAD_STATE
        .try_with(|cell| std::mem::take(&mut cell.borrow_mut().cleanup_stack))
        .unwrap_or_default();
    for item in items.into_iter().rev() {
        item.run();
    }
}

/// Issues an explicit deferred cancellation point (`vlc_testcancel`).
///
/// Returns `true` if cancellation is enabled and the current thread has been
/// marked as canceled (after running registered cleanup handlers in LIFO order).
pub fn vlc_testcancel() -> bool {
    let should_cancel = THREAD_STATE
        .try_with(|cell| {
            let mut st = cell.borrow_mut();
            if st.enabled && st.cancelled.load(Ordering::Acquire) {
                st.was_canceled = true;
                true
            } else {
                false
            }
        })
        .unwrap_or(false);
    if should_cancel {
        run_cleanup_stack();
    }
    should_cancel
}

/// RAII cancellation cleanup guard matching `vlc_cleanup_push` / `vlc_cleanup_pop`.
///
/// Unlike a normal drop guard, calling [`VlcCleanupGuard::pop`] disarms the
/// handler without running it (matching `pthread_cleanup_pop(0)`). If dropped
/// prematurely (for example, on early return or unwind), the cleanup handler runs.
pub struct VlcCleanupGuard<F: FnOnce()> {
    routine: Option<F>,
}

impl<F: FnOnce()> VlcCleanupGuard<F> {
    /// Pushes a cleanup routine onto the current scope.
    pub fn push(routine: F) -> Self {
        Self {
            routine: Some(routine),
        }
    }

    /// Pops and disarms the cleanup routine without executing it (`vlc_cleanup_pop`).
    pub fn pop(mut self) {
        self.routine = None;
    }
}

impl<F: FnOnce()> Drop for VlcCleanupGuard<F> {
    fn drop(&mut self) {
        if let Some(routine) = self.routine.take() {
            routine();
        }
    }
}

/// Convenience helper matching `vlc_cleanup_push(routine, arg)`.
pub fn vlc_cleanup_push<F: FnOnce()>(routine: F) -> VlcCleanupGuard<F> {
    VlcCleanupGuard::push(routine)
}

/// Convenience helper matching `vlc_cleanup_pop()`.
pub fn vlc_cleanup_pop<F: FnOnce()>(guard: VlcCleanupGuard<F>) {
    guard.pop();
}

// ---------------------------------------------------------------------------
// Thread handles: vlc_thread_t, vlc_clone, vlc_cancel, vlc_join
// ---------------------------------------------------------------------------

/// Outcome of joining a [`VlcThread`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcThreadExit<T = ()> {
    /// Thread completed normally with return value `T`.
    Finished(T),
    /// Thread was canceled via [`vlc_cancel`] (`VLC_THREAD_CANCELED`).
    Canceled,
    /// Thread panicked before completion.
    Panicked,
}

/// Thread handle (`vlc_thread_t`).
pub struct VlcThread<T = ()> {
    handle: Option<JoinHandle<VlcThreadExit<T>>>,
    cancel_flag: Arc<AtomicBool>,
}

impl<T> VlcThread<T> {
    /// Marks this thread as canceled (`vlc_cancel`).
    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::Release);
    }

    /// Returns `true` if cancellation has been requested for this thread.
    #[must_use]
    pub fn is_cancel_requested(&self) -> bool {
        self.cancel_flag.load(Ordering::Acquire)
    }

    /// Waits for this thread to finish and returns its exit outcome (`vlc_join`).
    pub fn join(mut self) -> VlcThreadExit<T> {
        let Some(handle) = self.handle.take() else {
            return VlcThreadExit::Canceled;
        };
        match handle.join() {
            Ok(res) => res,
            Err(_) => VlcThreadExit::Panicked,
        }
    }
}

/// Creates and starts a new thread (`vlc_clone`).
pub fn vlc_clone<F, T>(entry: F) -> VlcResult<VlcThread<T>>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let thread_cancel = Arc::clone(&cancel_flag);
    let handle = thread::Builder::new()
        .spawn(move || {
            let _ = THREAD_STATE.try_with(|cell| {
                let mut st = cell.borrow_mut();
                st.enabled = true;
                st.cancelled = thread_cancel;
                st.was_canceled = false;
                st.cleanup_stack.clear();
            });
            let result = entry();
            let canceled = THREAD_STATE
                .try_with(|cell| {
                    let st = cell.borrow();
                    st.was_canceled
                        || (st.enabled && st.cancelled.load(Ordering::Acquire))
                })
                .unwrap_or(false);
            if canceled {
                run_cleanup_stack();
                VlcThreadExit::Canceled
            } else {
                VlcThreadExit::Finished(result)
            }
        })
        .map_err(|e| VlcError::Io(format!("vlc_clone failed: {e}")))?;

    Ok(VlcThread {
        handle: Some(handle),
        cancel_flag,
    })
}

/// Marks a thread as canceled (`vlc_cancel`).
pub fn vlc_cancel<T>(th: &VlcThread<T>) {
    th.cancel();
}

/// Waits for a thread to complete and returns its outcome (`vlc_join`).
pub fn vlc_join<T>(th: VlcThread<T>) -> VlcThreadExit<T> {
    th.join()
}

// ---------------------------------------------------------------------------
// Mutual exclusion locks (`vlc_mutex_t`, `VlcMutex`, `VlcMutexLocker`)
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct VlcMutexState {
    locked: bool,
    recursive: bool,
    recursion: u32,
    owner: u64,
}

impl VlcMutexState {
    const fn new(recursive: bool) -> Self {
        Self {
            locked: false,
            recursive,
            recursion: 0,
            owner: 0,
        }
    }
}

/// Mutual exclusion lock (`vlc_mutex_t`) supporting fast and recursive modes
/// as well as ownership inspection (`vlc_mutex_held`).
pub struct VlcMutex {
    inner: Mutex<VlcMutexState>,
    unblocked: Condvar,
}

/// Static initializer for [`VlcMutex`] (`VLC_STATIC_MUTEX`).
pub const VLC_STATIC_MUTEX: VlcMutex = VlcMutex::new();

impl VlcMutex {
    /// Creates a new fast (non-recursive) mutex (`VLC_STATIC_MUTEX`).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            inner: Mutex::new(VlcMutexState::new(false)),
            unblocked: Condvar::new(),
        }
    }

    /// Creates a new recursive mutex.
    #[must_use]
    pub const fn new_recursive() -> Self {
        Self {
            inner: Mutex::new(VlcMutexState::new(true)),
            unblocked: Condvar::new(),
        }
    }

    /// Re-initializes as a fast mutex (`vlc_mutex_init`).
    pub fn init(&mut self) {
        *self = Self::new();
    }

    /// Re-initializes as a recursive mutex (`vlc_mutex_init_recursive`).
    pub fn init_recursive(&mut self) {
        *self = Self::new_recursive();
    }

    /// Returns `true` if this mutex was initialized as recursive.
    #[must_use]
    pub fn is_recursive(&self) -> bool {
        let state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        state.recursive
    }

    /// Acquires the mutex, blocking until available (`vlc_mutex_lock`).
    ///
    /// # Panics
    /// Panics if a fast (non-recursive) mutex is recursively locked by the same thread.
    pub fn lock(&self) {
        let tid = vlc_thread_id();
        let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if state.locked && state.owner == tid {
            assert!(
                state.recursive,
                "vlc_mutex_lock: recursive locking of non-recursive mutex"
            );
            state.recursion = state
                .recursion
                .checked_add(1)
                .expect("vlc_mutex_lock: recursion count overflow");
            return;
        }
        while state.locked {
            state = self.unblocked.wait(state).unwrap_or_else(|e| e.into_inner());
        }
        state.locked = true;
        state.owner = tid;
        state.recursion = 1;
    }

    /// Tries to acquire the mutex without blocking (`vlc_mutex_trylock`).
    #[must_use]
    pub fn try_lock(&self) -> bool {
        let tid = vlc_thread_id();
        let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if !state.locked {
            state.locked = true;
            state.owner = tid;
            state.recursion = 1;
            return true;
        }
        if state.owner == tid && state.recursive {
            if let Some(next) = state.recursion.checked_add(1) {
                state.recursion = next;
                return true;
            }
        }
        false
    }

    /// Releases the mutex (`vlc_mutex_unlock`).
    ///
    /// # Panics
    /// Panics if the calling thread does not currently hold the mutex.
    pub fn unlock(&self) {
        let tid = vlc_thread_id();
        let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        assert!(
            state.locked && state.owner == tid,
            "vlc_mutex_unlock: mutex not held by calling thread"
        );
        state.recursion -= 1;
        if state.recursion == 0 {
            state.locked = false;
            state.owner = 0;
            self.unblocked.notify_one();
        }
    }

    /// Returns `true` if the calling thread currently holds this mutex (`vlc_mutex_held`).
    #[must_use]
    pub fn is_held(&self) -> bool {
        let tid = vlc_thread_id();
        let state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        state.locked && state.owner == tid
    }

    /// Acquires the mutex and returns an RAII [`VlcMutexLocker`] guard.
    pub fn locker(&self) -> VlcMutexLocker<'_> {
        VlcMutexLocker::new(self)
    }
}

impl Default for VlcMutex {
    fn default() -> Self {
        Self::new()
    }
}

/// Initializes a fast mutex (`vlc_mutex_init`).
pub fn vlc_mutex_init(m: &mut VlcMutex) {
    m.init();
}

/// Initializes a recursive mutex (`vlc_mutex_init_recursive`).
pub fn vlc_mutex_init_recursive(m: &mut VlcMutex) {
    m.init_recursive();
}

/// Acquires a mutex (`vlc_mutex_lock`).
pub fn vlc_mutex_lock(m: &VlcMutex) {
    m.lock();
}

/// Tries to acquire a mutex without blocking (`vlc_mutex_trylock`).
pub fn vlc_mutex_trylock(m: &VlcMutex) -> VlcResult<()> {
    if m.try_lock() {
        Ok(())
    } else {
        Err(VlcError::Generic("mutex busy (EBUSY)".into()))
    }
}

/// Releases a mutex (`vlc_mutex_unlock`).
pub fn vlc_mutex_unlock(m: &VlcMutex) {
    m.unlock();
}

/// Checks whether the calling thread holds `m` (`vlc_mutex_held`).
#[must_use]
pub fn vlc_mutex_held(m: &VlcMutex) -> bool {
    m.is_held()
}

/// Asserts that `m` is locked by the calling thread (`vlc_mutex_assert`).
pub fn vlc_mutex_assert(m: &VlcMutex) {
    assert!(vlc_mutex_held(m), "vlc_mutex_assert: mutex is not held");
}

/// RAII mutex guard (`vlc_mutex_locker`).
#[must_use = "if unused the VlcMutexLocker will immediately unlock"]
pub struct VlcMutexLocker<'a> {
    lock: &'a VlcMutex,
}

impl<'a> VlcMutexLocker<'a> {
    /// Acquires `m` and unlocks it automatically when dropped.
    pub fn new(m: &'a VlcMutex) -> Self {
        m.lock();
        Self { lock: m }
    }
}

impl Drop for VlcMutexLocker<'_> {
    fn drop(&mut self) {
        self.lock.unlock();
    }
}

// ---------------------------------------------------------------------------
// Condition variables (`vlc_cond_t`, `VlcCond`)
// ---------------------------------------------------------------------------

struct CondWaiter {
    notified: Mutex<bool>,
    cv: Condvar,
}

struct CondState {
    waiters: VecDeque<Arc<CondWaiter>>,
}

impl CondState {
    const fn new() -> Self {
        Self {
            waiters: VecDeque::new(),
        }
    }
}

/// Condition variable (`vlc_cond_t`) compatible with [`VlcMutex`].
pub struct VlcCond {
    state: Mutex<CondState>,
}

/// Static initializer for [`VlcCond`] (`VLC_STATIC_COND`).
pub const VLC_STATIC_COND: VlcCond = VlcCond::new();

impl VlcCond {
    /// Creates a new condition variable.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: Mutex::new(CondState::new()),
        }
    }

    /// Re-initializes a condition variable (`vlc_cond_init`).
    pub fn init(&mut self) {
        *self = Self::new();
    }

    /// Wakes up one waiting thread, if any (`vlc_cond_signal`).
    pub fn signal(&self) {
        let mut waiters = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(waiter) = waiters.waiters.pop_front() {
            let mut notified = waiter.notified.lock().unwrap_or_else(|e| e.into_inner());
            *notified = true;
            waiter.cv.notify_one();
        }
    }

    /// Wakes up all waiting threads (`vlc_cond_broadcast`).
    pub fn broadcast(&self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        while let Some(waiter) = state.waiters.pop_front() {
            let mut notified = waiter.notified.lock().unwrap_or_else(|e| e.into_inner());
            *notified = true;
            waiter.cv.notify_one();
        }
    }

    /// Atomically unlocks `mutex`, waits until signaled, and re-locks `mutex` (`vlc_cond_wait`).
    ///
    /// # Panics
    /// Panics if `mutex` is not held by the calling thread or if `mutex` is recursive.
    pub fn wait(&self, mutex: &VlcMutex) {
        assert!(
            mutex.is_held(),
            "vlc_cond_wait: mutex must be held by calling thread"
        );
        assert!(
            !mutex.is_recursive(),
            "vlc_cond_wait: mutex must not be recursive"
        );

        let waiter = Arc::new(CondWaiter {
            notified: Mutex::new(false),
            cv: Condvar::new(),
        });

        {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            state.waiters.push_back(Arc::clone(&waiter));
        }

        mutex.unlock();

        {
            let mut notified = waiter.notified.lock().unwrap_or_else(|e| e.into_inner());
            while !*notified {
                notified = waiter.cv.wait(notified).unwrap_or_else(|e| e.into_inner());
            }
        }

        mutex.lock();
    }

    /// Atomically unlocks `mutex`, waits until signaled or `deadline` passes,
    /// and re-locks `mutex` (`vlc_cond_timedwait`).
    ///
    /// Returns `Ok(())` if signaled or `Err(VlcError::Timeout)` on deadline expiry.
    pub fn timedwait(&self, mutex: &VlcMutex, deadline: VlcTick) -> VlcResult<()> {
        assert!(
            mutex.is_held(),
            "vlc_cond_timedwait: mutex must be held by calling thread"
        );
        assert!(
            !mutex.is_recursive(),
            "vlc_cond_timedwait: mutex must not be recursive"
        );

        let waiter = Arc::new(CondWaiter {
            notified: Mutex::new(false),
            cv: Condvar::new(),
        });

        {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            state.waiters.push_back(Arc::clone(&waiter));
        }

        mutex.unlock();

        let mut signaled = false;
        {
            let mut notified = waiter.notified.lock().unwrap_or_else(|e| e.into_inner());
            while !*notified {
                let now = vlc_tick_now();
                if now >= deadline {
                    break;
                }
                let rem = Duration::from_micros((deadline - now) as u64);
                let (guard, timeout_res) = waiter
                    .cv
                    .wait_timeout(notified, rem)
                    .unwrap_or_else(|e| e.into_inner());
                notified = guard;
                if timeout_res.timed_out() && !*notified && vlc_tick_now() >= deadline {
                    break;
                }
            }
            if *notified {
                signaled = true;
            }
        }

        if !signaled {
            // Lock order matches signal/broadcast: state -> waiter.notified.
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let notified = waiter.notified.lock().unwrap_or_else(|e| e.into_inner());
            if *notified {
                signaled = true;
            } else if let Some(pos) = state
                .waiters
                .iter()
                .position(|w| Arc::ptr_eq(w, &waiter))
            {
                state.waiters.remove(pos);
            }
        }

        mutex.lock();

        if signaled {
            Ok(())
        } else {
            Err(VlcError::Timeout)
        }
    }
}

impl Default for VlcCond {
    fn default() -> Self {
        Self::new()
    }
}

/// Initializes a condition variable (`vlc_cond_init`).
pub fn vlc_cond_init(cond: &mut VlcCond) {
    cond.init();
}

/// Wakes up one thread waiting on `cond` (`vlc_cond_signal`).
pub fn vlc_cond_signal(cond: &VlcCond) {
    cond.signal();
}

/// Wakes up all threads waiting on `cond` (`vlc_cond_broadcast`).
pub fn vlc_cond_broadcast(cond: &VlcCond) {
    cond.broadcast();
}

/// Waits on `cond` while releasing and re-acquiring `mutex` (`vlc_cond_wait`).
pub fn vlc_cond_wait(cond: &VlcCond, mutex: &VlcMutex) {
    cond.wait(mutex);
}

/// Waits on `cond` up to absolute `deadline` (`vlc_cond_timedwait`).
pub fn vlc_cond_timedwait(cond: &VlcCond, mutex: &VlcMutex, deadline: VlcTick) -> VlcResult<()> {
    cond.timedwait(mutex, deadline)
}

// ---------------------------------------------------------------------------
// Semaphores (`vlc_sem_t`, `VlcSem`)
// ---------------------------------------------------------------------------

/// Counting semaphore (`vlc_sem_t`).
pub struct VlcSem {
    count: Mutex<u32>,
    cv: Condvar,
}

impl VlcSem {
    /// Creates a semaphore initialized to `count` (`vlc_sem_init`).
    #[must_use]
    pub const fn new(count: u32) -> Self {
        Self {
            count: Mutex::new(count),
            cv: Condvar::new(),
        }
    }

    /// Re-initializes the semaphore with `count`.
    pub fn init(&mut self, count: u32) {
        *self = Self::new(count);
    }

    /// Increments the semaphore counter (`vlc_sem_post`).
    ///
    /// Returns an error on `u32` overflow (`EOVERFLOW`).
    pub fn post(&self) -> VlcResult<()> {
        let mut count = self.count.lock().unwrap_or_else(|e| e.into_inner());
        let Some(next) = count.checked_add(1) else {
            return Err(VlcError::Generic("semaphore overflow (EOVERFLOW)".into()));
        };
        *count = next;
        self.cv.notify_one();
        Ok(())
    }

    /// Waits until the semaphore is non-zero and decrements it (`vlc_sem_wait`).
    pub fn wait(&self) {
        let mut count = self.count.lock().unwrap_or_else(|e| e.into_inner());
        while *count == 0 {
            count = self.cv.wait(count).unwrap_or_else(|e| e.into_inner());
        }
        *count -= 1;
    }

    /// Attempts to decrement the semaphore without blocking (`vlc_sem_trywait`).
    pub fn try_wait(&self) -> VlcResult<()> {
        let mut count = self.count.lock().unwrap_or_else(|e| e.into_inner());
        if *count > 0 {
            *count -= 1;
            Ok(())
        } else {
            Err(VlcError::Generic("semaphore unavailable (EAGAIN)".into()))
        }
    }

    /// Waits up to absolute `deadline` for the semaphore to become non-zero (`vlc_sem_timedwait`).
    pub fn timedwait(&self, deadline: VlcTick) -> VlcResult<()> {
        let mut count = self.count.lock().unwrap_or_else(|e| e.into_inner());
        while *count == 0 {
            let now = vlc_tick_now();
            if now >= deadline {
                return Err(VlcError::Timeout);
            }
            let rem = Duration::from_micros((deadline - now) as u64);
            let (guard, timeout_res) = self
                .cv
                .wait_timeout(count, rem)
                .unwrap_or_else(|e| e.into_inner());
            count = guard;
            if *count == 0 && timeout_res.timed_out() && vlc_tick_now() >= deadline {
                return Err(VlcError::Timeout);
            }
        }
        *count -= 1;
        Ok(())
    }
}

impl Default for VlcSem {
    fn default() -> Self {
        Self::new(0)
    }
}

/// Initializes a semaphore (`vlc_sem_init`).
pub fn vlc_sem_init(sem: &mut VlcSem, count: u32) {
    sem.init(count);
}

/// Increments a semaphore (`vlc_sem_post`).
pub fn vlc_sem_post(sem: &VlcSem) -> VlcResult<()> {
    sem.post()
}

/// Waits on a semaphore (`vlc_sem_wait`).
pub fn vlc_sem_wait(sem: &VlcSem) {
    sem.wait();
}

/// Tries to decrement a semaphore without blocking (`vlc_sem_trywait`).
pub fn vlc_sem_trywait(sem: &VlcSem) -> VlcResult<()> {
    sem.try_wait()
}

/// Waits on a semaphore until `deadline` (`vlc_sem_timedwait`).
pub fn vlc_sem_timedwait(sem: &VlcSem, deadline: VlcTick) -> VlcResult<()> {
    sem.timedwait(deadline)
}

// ---------------------------------------------------------------------------
// Latches (`vlc_latch_t`, `VlcLatch`)
// ---------------------------------------------------------------------------

/// Downward synchronization counter (`vlc_latch_t`).
pub struct VlcLatch {
    value: Mutex<usize>,
    cv: Condvar,
}

impl VlcLatch {
    /// Creates a latch with initial downward counter `value` (`vlc_latch_init`).
    #[must_use]
    pub const fn new(value: usize) -> Self {
        Self {
            value: Mutex::new(value),
            cv: Condvar::new(),
        }
    }

    /// Re-initializes the latch with `value`.
    pub fn init(&mut self, value: usize) {
        *self = Self::new(value);
    }

    /// Decrements the latch counter by `n` (`vlc_latch_count_down`).
    ///
    /// # Panics
    /// Panics if `n` exceeds the remaining latch value (negative result is UB in C).
    pub fn count_down(&self, n: usize) {
        let mut val = self.value.lock().unwrap_or_else(|e| e.into_inner());
        assert!(n <= *val, "vlc_latch_count_down: counter underflow");
        *val -= n;
        if *val == 0 {
            self.cv.notify_all();
        }
    }

    /// Decrements the latch counter by `n` and waits until it reaches zero (`vlc_latch_count_down_and_wait`).
    pub fn count_down_and_wait(&self, n: usize) {
        let mut val = self.value.lock().unwrap_or_else(|e| e.into_inner());
        assert!(n <= *val, "vlc_latch_count_down_and_wait: counter underflow");
        *val -= n;
        if *val == 0 {
            self.cv.notify_all();
            return;
        }
        while *val > 0 {
            val = self.cv.wait(val).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Returns `true` if the latch value equals zero (`vlc_latch_is_ready`).
    #[must_use]
    pub fn is_ready(&self) -> bool {
        *self.value.lock().unwrap_or_else(|e| e.into_inner()) == 0
    }

    /// Waits until the latch value reaches zero (`vlc_latch_wait`).
    pub fn wait(&self) {
        let mut val = self.value.lock().unwrap_or_else(|e| e.into_inner());
        while *val > 0 {
            val = self.cv.wait(val).unwrap_or_else(|e| e.into_inner());
        }
    }
}

/// Initializes a latch (`vlc_latch_init`).
pub fn vlc_latch_init(latch: &mut VlcLatch, value: usize) {
    latch.init(value);
}

/// Decrements a latch by `n` (`vlc_latch_count_down`).
pub fn vlc_latch_count_down(latch: &VlcLatch, n: usize) {
    latch.count_down(n);
}

/// Decrements a latch by `n` and waits until ready (`vlc_latch_count_down_and_wait`).
pub fn vlc_latch_count_down_and_wait(latch: &VlcLatch, n: usize) {
    latch.count_down_and_wait(n);
}

/// Checks if a latch is ready (`vlc_latch_is_ready`).
#[must_use]
pub fn vlc_latch_is_ready(latch: &VlcLatch) -> bool {
    latch.is_ready()
}

/// Waits on a latch until its counter reaches zero (`vlc_latch_wait`).
pub fn vlc_latch_wait(latch: &VlcLatch) {
    latch.wait();
}

// ---------------------------------------------------------------------------
// One-time initialization (`vlc_once_t`, `VlcOnce`)
// ---------------------------------------------------------------------------

const ONCE_UNINIT: u32 = 0;
const ONCE_RUNNING: u32 = 1;
const ONCE_CONTENDED: u32 = 2;
const ONCE_DONE: u32 = 3;

/// One-time initialization primitive (`vlc_once_t`).
pub struct VlcOnce {
    value: AtomicU32,
    wait_lock: Mutex<()>,
    wait_cv: Condvar,
}

/// Static initializer for [`VlcOnce`] (`VLC_STATIC_ONCE`).
pub const VLC_STATIC_ONCE: VlcOnce = VlcOnce::new();

impl VlcOnce {
    /// Creates a new uninitialized [`VlcOnce`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            value: AtomicU32::new(ONCE_UNINIT),
            wait_lock: Mutex::new(()),
            wait_cv: Condvar::new(),
        }
    }

    /// Begins one-time initialization (`vlc_once_begin`).
    ///
    /// Matches VLC's contract:
    /// - Returns `false` on the first call (caller must perform initialization and
    ///   then invoke [`VlcOnce::complete`]).
    /// - Returns `true` on subsequent calls (waiting if initialization is still
    ///   in progress on another thread).
    pub fn begin(&self) -> bool {
        // Fast path matching `vlc_once_begin_inline`.
        if self.value.load(Ordering::Acquire) >= ONCE_DONE {
            return true;
        }

        let mut guard = self.wait_lock.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            let cur = self.value.load(Ordering::Acquire);
            if cur >= ONCE_DONE {
                return true;
            }
            if cur == ONCE_UNINIT {
                self.value.store(ONCE_RUNNING, Ordering::Release);
                return false;
            }
            let _ = self.value.compare_exchange(
                ONCE_RUNNING,
                ONCE_CONTENDED,
                Ordering::AcqRel,
                Ordering::Acquire,
            );
            guard = self.wait_cv.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Completes an ongoing one-time initialization (`vlc_once_complete`).
    ///
    /// # Panics
    /// Panics if initialization has not begun or has already completed.
    pub fn complete(&self) {
        let _guard = self.wait_lock.lock().unwrap_or_else(|e| e.into_inner());
        let cur = self.value.load(Ordering::Acquire);
        assert!(
            cur == ONCE_RUNNING || cur == ONCE_CONTENDED,
            "vlc_once_complete: invalid state {cur}"
        );
        self.value.store(ONCE_DONE, Ordering::Release);
        self.wait_cv.notify_all();
    }

    /// Executes `cb` at most once across all threads (`vlc_once`).
    pub fn call_once<F: FnOnce()>(&self, cb: F) {
        if !self.begin() {
            struct PanicResetGuard<'a>(&'a VlcOnce, bool);
            impl Drop for PanicResetGuard<'_> {
                fn drop(&mut self) {
                    if !self.1 {
                        let _g = self.0.wait_lock.lock().unwrap_or_else(|e| e.into_inner());
                        self.0.value.store(ONCE_UNINIT, Ordering::Release);
                        self.0.wait_cv.notify_all();
                    }
                }
            }
            let mut guard = PanicResetGuard(self, false);
            cb();
            guard.1 = true;
            self.complete();
        }
    }
}

impl Default for VlcOnce {
    fn default() -> Self {
        Self::new()
    }
}

/// Begins a one-time initialization (`vlc_once_begin`).
pub fn vlc_once_begin(once: &VlcOnce) -> bool {
    once.begin()
}

/// Completes a one-time initialization (`vlc_once_complete`).
pub fn vlc_once_complete(once: &VlcOnce) {
    once.complete();
}

/// Executes `cb` exactly once using `once` (`vlc_once`).
pub fn vlc_once<F: FnOnce()>(once: &VlcOnce, cb: F) {
    once.call_once(cb);
}

// ---------------------------------------------------------------------------
// Thread-specific variables (`vlc_threadvar_t`, `VlcThreadVar`)
// ---------------------------------------------------------------------------

static NEXT_THREADVAR_ID: AtomicU64 = AtomicU64::new(1);

struct ThreadVarEntry {
    value: Box<dyn Any>,
    destructor: Option<Arc<dyn Fn(Box<dyn Any>) + Send + Sync>>,
    alive: Arc<AtomicBool>,
}

struct ThreadVarStorage {
    entries: HashMap<u64, ThreadVarEntry>,
}

impl ThreadVarStorage {
    fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }
}

impl Drop for ThreadVarStorage {
    fn drop(&mut self) {
        // Mirror POSIX PTHREAD_DESTRUCTOR_ITERATIONS in case destructors set keys.
        for _ in 0..4 {
            if self.entries.is_empty() {
                break;
            }
            let drained = std::mem::take(&mut self.entries);
            for (_id, entry) in drained {
                if entry.alive.load(Ordering::Acquire) {
                    if let Some(dtor) = entry.destructor {
                        dtor(entry.value);
                    }
                }
            }
        }
    }
}

thread_local! {
    static THREAD_VARS: RefCell<ThreadVarStorage> = RefCell::new(ThreadVarStorage::new());
}

/// Thread-specific variable key (`vlc_threadvar_t`) with optional thread-exit destructor.
pub struct VlcThreadVar<T: 'static> {
    id: u64,
    alive: Arc<AtomicBool>,
    destructor: Option<Arc<dyn Fn(Box<dyn Any>) + Send + Sync>>,
    _marker: std::marker::PhantomData<fn() -> T>,
}

impl<T: 'static> VlcThreadVar<T> {
    /// Creates a new thread-specific variable key (`vlc_threadvar_create`).
    pub fn create<D>(destructor: Option<D>) -> VlcResult<Self>
    where
        D: Fn(T) + Send + Sync + 'static,
    {
        let id = NEXT_THREADVAR_ID.fetch_add(1, Ordering::Relaxed);
        let wrapped_dtor: Option<Arc<dyn Fn(Box<dyn Any>) + Send + Sync>> =
            destructor.map(|d| -> Arc<dyn Fn(Box<dyn Any>) + Send + Sync> {
                Arc::new(move |boxed: Box<dyn Any>| {
                    if let Ok(val) = boxed.downcast::<T>() {
                        d(*val);
                    }
                })
            });
        Ok(Self {
            id,
            alive: Arc::new(AtomicBool::new(true)),
            destructor: wrapped_dtor,
            _marker: std::marker::PhantomData,
        })
    }

    /// Sets the value for the calling thread (`vlc_threadvar_set`).
    ///
    /// Passing `None` clears the thread-specific value for the calling thread.
    pub fn set(&self, value: Option<T>) -> VlcResult<()> {
        if !self.alive.load(Ordering::Acquire) {
            return Err(VlcError::InvalidArg("threadvar has been deleted".into()));
        }
        THREAD_VARS
            .try_with(|cell| {
                let mut storage = cell.borrow_mut();
                match value {
                    Some(v) => {
                        storage.entries.insert(
                            self.id,
                            ThreadVarEntry {
                                value: Box::new(v),
                                destructor: self.destructor.clone(),
                                alive: Arc::clone(&self.alive),
                            },
                        );
                    }
                    None => {
                        storage.entries.remove(&self.id);
                    }
                }
            })
            .map_err(|_| VlcError::Generic("thread-local storage unavailable".into()))
    }

    /// Borrows the calling thread's value for this key, if set.
    pub fn with<R>(&self, f: impl FnOnce(Option<&T>) -> R) -> R {
        if !self.alive.load(Ordering::Acquire) {
            return f(None);
        }
        let mut f = Some(f);
        match THREAD_VARS.try_with(|cell| {
            let storage = cell.borrow();
            let val = storage
                .entries
                .get(&self.id)
                .and_then(|e| e.value.downcast_ref::<T>());
            let func = f.take().expect("threadvar closure invoked once");
            func(val)
        }) {
            Ok(r) => r,
            Err(_) => {
                let func = f.take().expect("threadvar closure not yet invoked");
                func(None)
            }
        }
    }

    /// Gets a clone of the calling thread's value (`vlc_threadvar_get`).
    #[must_use]
    pub fn get(&self) -> Option<T>
    where
        T: Clone,
    {
        self.with(|v| v.cloned())
    }

    /// Deallocates the thread-specific key (`vlc_threadvar_delete`).
    pub fn delete(self) {
        self.alive.store(false, Ordering::Release);
    }
}

impl<T: 'static> Drop for VlcThreadVar<T> {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Release);
    }
}

/// Allocates a thread-specific variable (`vlc_threadvar_create`).
pub fn vlc_threadvar_create<T: 'static, D>(destr: Option<D>) -> VlcResult<VlcThreadVar<T>>
where
    D: Fn(T) + Send + Sync + 'static,
{
    VlcThreadVar::create(destr)
}

/// Deallocates a thread-specific variable (`vlc_threadvar_delete`).
pub fn vlc_threadvar_delete<T: 'static>(key: VlcThreadVar<T>) {
    key.delete();
}

/// Sets a thread-specific variable for the calling thread (`vlc_threadvar_set`).
pub fn vlc_threadvar_set<T: 'static>(key: &VlcThreadVar<T>, value: Option<T>) -> VlcResult<()> {
    key.set(value)
}

/// Gets a clone of a thread-specific variable for the calling thread (`vlc_threadvar_get`).
#[must_use]
pub fn vlc_threadvar_get<T: Clone + 'static>(key: &VlcThreadVar<T>) -> Option<T> {
    key.get()
}

// ---------------------------------------------------------------------------
// Monotonic clock & sleep (`vlc_tick_now`, `vlc_tick_wait`, `vlc_tick_sleep`)
// ---------------------------------------------------------------------------

static CLOCK_ORIGIN: OnceLock<Instant> = OnceLock::new();

/// Precision monotonic clock in microseconds (`vlc_tick_now`).
///
/// Always returns a value `>= VLC_TICK_0` (never `VLC_TICK_INVALID`).
#[must_use]
pub fn vlc_tick_now() -> VlcTick {
    let origin = CLOCK_ORIGIN.get_or_init(Instant::now);
    let elapsed_us = origin.elapsed().as_micros();
    let clamped = elapsed_us.min((i64::MAX - VLC_TICK_0) as u128) as i64;
    VLC_TICK_0 + clamped
}

/// Waits until an absolute monotonic `deadline` (`vlc_tick_wait`).
pub fn vlc_tick_wait(deadline: VlcTick) {
    let now = vlc_tick_now();
    if deadline > now {
        thread::sleep(Duration::from_micros((deadline - now) as u64));
    }
}

/// Sleeps for a relative interval `delay` in microseconds (`vlc_tick_sleep`).
pub fn vlc_tick_sleep(delay: VlcTick) {
    if delay > 0 {
        thread::sleep(Duration::from_micros(delay as u64));
    }
}

// ---------------------------------------------------------------------------
// Asynchronous/threaded timers (`vlc_timer_t`, `VlcTimer`)
// ---------------------------------------------------------------------------

struct TimerState {
    armed: bool,
    next_fire_tick: VlcTick,
    interval: VlcTick,
    overruns: u32,
    destroyed: bool,
}

struct TimerShared {
    state: Mutex<TimerState>,
    cv: Condvar,
}

/// Asynchronous threaded timer (`vlc_timer_t`) with serialized callback execution.
pub struct VlcTimer {
    shared: Arc<TimerShared>,
    worker: Option<JoinHandle<()>>,
}

impl VlcTimer {
    /// Creates and initializes an asynchronous timer (`vlc_timer_create`).
    pub fn create<F>(mut func: F) -> VlcResult<Self>
    where
        F: FnMut() + Send + 'static,
    {
        let shared = Arc::new(TimerShared {
            state: Mutex::new(TimerState {
                armed: false,
                next_fire_tick: 0,
                interval: 0,
                overruns: 0,
                destroyed: false,
            }),
            cv: Condvar::new(),
        });

        let thread_shared = Arc::clone(&shared);
        let worker = thread::Builder::new()
            .spawn(move || {
                loop {
                    let mut st = thread_shared.state.lock().unwrap_or_else(|e| e.into_inner());
                    while !st.destroyed && !st.armed {
                        st = thread_shared.cv.wait(st).unwrap_or_else(|e| e.into_inner());
                    }
                    if st.destroyed {
                        break;
                    }

                    let now = vlc_tick_now();
                    if now < st.next_fire_tick {
                        let rem = Duration::from_micros((st.next_fire_tick - now) as u64);
                        let (guard, _) = thread_shared
                            .cv
                            .wait_timeout(st, rem)
                            .unwrap_or_else(|e| e.into_inner());
                        drop(guard);
                        continue;
                    }

                    let interval = st.interval;
                    if interval > 0 {
                        let elapsed = now - st.next_fire_tick;
                        let missed = (elapsed / interval).clamp(0, u32::MAX as i64) as u32;
                        st.overruns = st.overruns.saturating_add(missed);
                        let step = i64::from(missed) + 1;
                        st.next_fire_tick =
                            st.next_fire_tick.saturating_add(interval.saturating_mul(step));
                    } else {
                        st.armed = false;
                    }
                    drop(st);

                    // Multiple occurrences of a single interval timer are serialized.
                    func();
                }
            })
            .map_err(|e| VlcError::Io(format!("vlc_timer_create failed: {e}")))?;

        Ok(Self {
            shared,
            worker: Some(worker),
        })
    }

    /// Arms or disarms the timer (`vlc_timer_schedule`).
    pub fn schedule(&self, absolute: bool, value: VlcTick, interval: VlcTick) {
        let mut st = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        if value <= VLC_TIMER_DISARM {
            st.armed = false;
            st.interval = 0;
        } else {
            st.armed = true;
            st.next_fire_tick = if absolute {
                value
            } else {
                vlc_tick_now().saturating_add(value)
            };
            st.interval = if interval > 0 { interval } else { 0 };
        }
        self.shared.cv.notify_all();
    }

    /// Disarms the timer (`vlc_timer_disarm`).
    pub fn disarm(&self) {
        self.schedule(false, VLC_TIMER_DISARM, VLC_TIMER_FIRE_ONCE);
    }

    /// Schedules the timer to fire as soon as possible (`vlc_timer_schedule_asap`).
    pub fn schedule_asap(&self, interval: VlcTick) {
        self.schedule(false, 1, interval);
    }

    /// Fetches and resets the timer overrun counter (`vlc_timer_getoverrun`).
    #[must_use]
    pub fn get_overrun(&self) -> u32 {
        let mut st = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        let old = st.overruns;
        st.overruns = 0;
        old
    }

    /// Disarms and destroys the timer, waiting for any active callback to finish (`vlc_timer_destroy`).
    pub fn destroy(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        {
            let mut st = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
            st.destroyed = true;
            st.armed = false;
            self.shared.cv.notify_all();
        }
        if let Some(worker) = self.worker.take() {
            if worker.thread().id() != thread::current().id() {
                let _ = worker.join();
            }
        }
    }
}

impl Drop for VlcTimer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Initializes an asynchronous timer (`vlc_timer_create`).
pub fn vlc_timer_create<F>(func: F) -> VlcResult<VlcTimer>
where
    F: FnMut() + Send + 'static,
{
    VlcTimer::create(func)
}

/// Destroys an initialized timer (`vlc_timer_destroy`).
pub fn vlc_timer_destroy(timer: VlcTimer) {
    timer.destroy();
}

/// Arms or disarms a timer (`vlc_timer_schedule`).
pub fn vlc_timer_schedule(
    timer: &VlcTimer,
    absolute: bool,
    value: VlcTick,
    interval: VlcTick,
) {
    timer.schedule(absolute, value, interval);
}

/// Disarms a timer (`vlc_timer_disarm`).
pub fn vlc_timer_disarm(timer: &VlcTimer) {
    timer.disarm();
}

/// Arms a timer to fire as soon as possible (`vlc_timer_schedule_asap`).
pub fn vlc_timer_schedule_asap(timer: &VlcTimer, interval: VlcTick) {
    timer.schedule_asap(interval);
}

/// Fetches and resets the overrun counter for a timer (`vlc_timer_getoverrun`).
#[must_use]
pub fn vlc_timer_getoverrun(timer: &VlcTimer) -> u32 {
    timer.get_overrun()
}

// ---------------------------------------------------------------------------
// CPU count (`vlc_GetCPUCount`)
// ---------------------------------------------------------------------------

/// Returns the number of available logical CPUs (`vlc_GetCPUCount`).
#[must_use]
#[allow(non_snake_case)]
pub fn vlc_GetCPUCount() -> u32 {
    thread::available_parallelism()
        .map(|n| n.get().min(u32::MAX as usize) as u32)
        .unwrap_or(1)
}

// ---------------------------------------------------------------------------
// Global mutexes (`VLC_*_MUTEX`, `vlc_global_mutex`)
// ---------------------------------------------------------------------------

pub const VLC_AVCODEC_MUTEX: usize = 0;
pub const VLC_GCRYPT_MUTEX: usize = 1;
pub const VLC_XLIB_MUTEX: usize = 2;
pub const VLC_MOSAIC_MUTEX: usize = 3;
pub const VLC_MTA_MUTEX: usize = 4;
pub const VLC_MAX_MUTEX: usize = 5;

/// Typed global mutex identifiers matching the C `VLC_*_MUTEX` enum.
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcGlobalMutexId {
    Avcodec = VLC_AVCODEC_MUTEX,
    Gcrypt = VLC_GCRYPT_MUTEX,
    Xlib = VLC_XLIB_MUTEX,
    Mosaic = VLC_MOSAIC_MUTEX,
    Mta = VLC_MTA_MUTEX,
}

static GLOBAL_MUTEXES: [VlcMutex; VLC_MAX_MUTEX] = [const { VlcMutex::new() }; VLC_MAX_MUTEX];

/// Internal handler for global mutexes (`vlc_global_mutex`).
///
/// # Panics
/// Panics if `index >= VLC_MAX_MUTEX`.
pub fn vlc_global_mutex(index: usize, acquire: bool) {
    assert!(index < VLC_MAX_MUTEX, "invalid global mutex index {index}");
    if acquire {
        GLOBAL_MUTEXES[index].lock();
    } else {
        GLOBAL_MUTEXES[index].unlock();
    }
}

/// Acquires a global mutex (`vlc_global_lock`).
pub fn vlc_global_lock(index: usize) {
    vlc_global_mutex(index, true);
}

/// Releases a global mutex (`vlc_global_unlock`).
pub fn vlc_global_unlock(index: usize) {
    vlc_global_mutex(index, false);
}

/// Acquires a global mutex and returns an RAII [`VlcMutexLocker`].
pub fn vlc_global_locker(id: VlcGlobalMutexId) -> VlcMutexLocker<'static> {
    GLOBAL_MUTEXES[id as usize].locker()
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn constants_clock_and_cpu_count() {
        assert_eq!(VLC_HARD_MIN_SLEEP, 10_000);
        assert_eq!(VLC_SOFT_MIN_SLEEP, 9_000_000);
        assert_eq!(VLC_TIMER_DISARM, 0);
        assert_eq!(VLC_TIMER_FIRE_ONCE, 0);
        assert_eq!(VLC_MAX_MUTEX, 5);
        assert_eq!(check_name_length("abcdefghijklmnopqr"), "abcdefghijklmno");

        let t1 = vlc_tick_now();
        assert!(t1 >= VLC_TICK_0);
        vlc_tick_sleep(vlc_tick_from_ms(2));
        let t2 = vlc_tick_now();
        assert!(t2 >= t1);

        assert!(vlc_GetCPUCount() >= 1);
        let main_id = vlc_thread_id();
        assert_ne!(main_id, 0);
        let th = vlc_clone(vlc_thread_id).unwrap();
        let child_id = match vlc_join(th) {
            VlcThreadExit::Finished(id) => id,
            other => panic!("unexpected thread exit: {other:?}"),
        };
        assert_ne!(child_id, 0);
        assert_ne!(main_id, child_id);
    }

    #[test]
    fn mutex_recursive_and_cond_signal_and_timeout() {
        let mut rec = VLC_STATIC_MUTEX;
        vlc_mutex_init_recursive(&mut rec);
        assert!(!vlc_mutex_held(&rec));
        vlc_mutex_lock(&rec);
        assert!(vlc_mutex_held(&rec));
        assert!(vlc_mutex_trylock(&rec).is_ok());
        vlc_mutex_unlock(&rec);
        assert!(vlc_mutex_held(&rec));
        vlc_mutex_unlock(&rec);
        assert!(!vlc_mutex_held(&rec));

        let shared = Arc::new((VlcMutex::new(), VlcCond::new(), AtomicBool::new(false)));
        let s2 = Arc::clone(&shared);
        let th = vlc_clone(move || {
            let _guard = s2.0.locker();
            s2.2.store(true, Ordering::Release);
            vlc_cond_signal(&s2.1);
        })
        .unwrap();

        vlc_mutex_lock(&shared.0);
        while !shared.2.load(Ordering::Acquire) {
            vlc_cond_wait(&shared.1, &shared.0);
        }
        let deadline = vlc_tick_now() + vlc_tick_from_ms(5);
        let err = vlc_cond_timedwait(&shared.1, &shared.0, deadline);
        assert_eq!(err, Err(VlcError::Timeout));
        vlc_mutex_unlock(&shared.0);
        assert_eq!(vlc_join(th), VlcThreadExit::Finished(()));
    }

    #[test]
    fn semaphore_latch_and_once_semantics() {
        let sem = VlcSem::new(1);
        assert!(vlc_sem_trywait(&sem).is_ok());
        assert!(vlc_sem_trywait(&sem).is_err());
        assert_eq!(
            vlc_sem_timedwait(&sem, vlc_tick_now() + vlc_tick_from_ms(2)),
            Err(VlcError::Timeout)
        );
        vlc_sem_post(&sem).unwrap();
        vlc_sem_wait(&sem);

        let latch = Arc::new(VlcLatch::new(2));
        assert!(!vlc_latch_is_ready(&latch));
        let l2 = Arc::clone(&latch);
        let th = vlc_clone(move || {
            vlc_latch_count_down(&l2, 1);
        })
        .unwrap();
        vlc_latch_count_down_and_wait(&latch, 1);
        assert!(vlc_latch_is_ready(&latch));
        assert_eq!(vlc_join(th), VlcThreadExit::Finished(()));

        static ONCE: VlcOnce = VLC_STATIC_ONCE;
        let counter = Arc::new(AtomicUsize::new(0));
        let mut workers = Vec::new();
        for _ in 0..4 {
            let c = Arc::clone(&counter);
            workers.push(
                vlc_clone(move || {
                    vlc_once(&ONCE, || {
                        c.fetch_add(1, Ordering::SeqCst);
                    });
                })
                .unwrap(),
            );
        }
        for w in workers {
            assert_eq!(vlc_join(w), VlcThreadExit::Finished(()));
        }
        assert_eq!(counter.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn threadvar_destructor_cancellation_and_timer() {
        let destroyed = Arc::new(AtomicUsize::new(0));
        let d2 = Arc::clone(&destroyed);
        let key = Arc::new(
            vlc_threadvar_create::<usize, _>(Some(move |v: usize| {
                d2.fetch_add(v, Ordering::SeqCst);
            }))
            .unwrap(),
        );

        let k2 = Arc::clone(&key);
        let th = vlc_clone(move || {
            vlc_threadvar_set(&k2, Some(42)).unwrap();
            assert_eq!(vlc_threadvar_get(&k2), Some(42));
            let tag = String::from("ok");
            assert_eq!(
                k2.with(move |v| (v.copied(), tag)),
                (Some(42), String::from("ok"))
            );
        })
        .unwrap();
        assert_eq!(vlc_join(th), VlcThreadExit::Finished(()));
        assert_eq!(destroyed.load(Ordering::SeqCst), 42);

        // Cooperative cancellation + cleanup guard.
        let cleaned = Arc::new(AtomicBool::new(false));
        let c2 = Arc::clone(&cleaned);
        let th_cancel = vlc_clone(move || {
            let saved = vlc_savecancel();
            assert!(!vlc_testcancel());
            vlc_restorecancel(saved);
            vlc_control_cancel_push(move || {
                c2.store(true, Ordering::Release);
            });
            while !vlc_testcancel() {
                vlc_tick_sleep(vlc_tick_from_ms(1));
            }
        })
        .unwrap();
        vlc_cancel(&th_cancel);
        assert_eq!(vlc_join(th_cancel), VlcThreadExit::Canceled);
        assert!(cleaned.load(Ordering::Acquire));

        // One-shot timer firing.
        let fired = Arc::new((VlcMutex::new(), VlcCond::new(), AtomicBool::new(false)));
        let f2 = Arc::clone(&fired);
        let timer = vlc_timer_create(move || {
            let _g = f2.0.locker();
            f2.2.store(true, Ordering::Release);
            vlc_cond_signal(&f2.1);
        })
        .unwrap();
        vlc_timer_schedule_asap(&timer, VLC_TIMER_FIRE_ONCE);
        vlc_mutex_lock(&fired.0);
        let deadline = vlc_tick_now() + vlc_tick_from_sec(2);
        while !fired.2.load(Ordering::Acquire) {
            if vlc_cond_timedwait(&fired.1, &fired.0, deadline).is_err() {
                break;
            }
        }
        vlc_mutex_unlock(&fired.0);
        assert!(fired.2.load(Ordering::Acquire));
        assert_eq!(vlc_timer_getoverrun(&timer), 0);
        vlc_timer_destroy(timer);
    }
}
