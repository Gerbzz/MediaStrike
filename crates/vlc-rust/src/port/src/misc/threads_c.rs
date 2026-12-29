//! Pure-Rust port of `videolan/vlc` `src/misc/threads.c` (generic thread
//! synchronization primitives: global locks, futex-style mutexes, condition
//! variables, semaphores, latches, FIFO queued mutexes, and one-time init).
//!
//! Upstream provenance:
//! - Source: `src/misc/threads.c` (and declarations in `include/vlc_threads.h`,
//!   `src/misc/threads.h`)
//! - Copyright (C) 2009-2016 Rémi Denis-Courmont / VideoLAN authors
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GPL-2.0-or-later

use std::collections::VecDeque;
use std::mem::{align_of, size_of};
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::prelude::{VLC_TICK_0, VlcError, VlcResult, VlcTick};

/// Standard POSIX-style status codes returned by C-compatible thread helpers.
pub const VLC_EBUSY: i32 = 16;
pub const VLC_EAGAIN: i32 = 11;
pub const VLC_EOVERFLOW: i32 = 75;
pub const VLC_ETIMEDOUT: i32 = 110;

/// Global mutex slot indices matching `enum { VLC_AVCODEC_MUTEX, ... }` in `include/vlc_threads.h`.
pub const VLC_AVCODEC_MUTEX: usize = 0;
pub const VLC_GCRYPT_MUTEX: usize = 1;
pub const VLC_XLIB_MUTEX: usize = 2;
pub const VLC_MOSAIC_MUTEX: usize = 3;
pub const VLC_MTA_MUTEX: usize = 4;
pub const VLC_MAX_MUTEX: usize = 5;

/// Typed identifier for LibVLC global mutexes.
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcGlobalMutexId {
    Avcodec = VLC_AVCODEC_MUTEX,
    Gcrypt = VLC_GCRYPT_MUTEX,
    Xlib = VLC_XLIB_MUTEX,
    Mosaic = VLC_MOSAIC_MUTEX,
    Mta = VLC_MTA_MUTEX,
}

/// C++-view storage equivalent of `struct vlc_suuint` from `src/misc/threads.c`.
#[repr(transparent)]
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VlcSuuint {
    pub value: u32,
}

const _: () = {
    assert!(size_of::<AtomicU32>() <= size_of::<VlcSuuint>());
    assert!(align_of::<AtomicU32>() <= align_of::<VlcSuuint>());
};

/// Monotonic process clock origin for `vlc_tick_now()`.
static TICK_ORIGIN: OnceLock<Instant> = OnceLock::new();

/// Counter for assigning non-zero unique thread identifiers.
static NEXT_THREAD_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static CURRENT_THREAD_ID: u64 = NEXT_THREAD_ID.fetch_add(1, Ordering::Relaxed);
    static CANCEL_ENABLED: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

/// Returns a non-zero unique identifier for the calling thread (`vlc_thread_id`).
pub fn vlc_thread_id() -> u64 {
    CURRENT_THREAD_ID.with(|&id| id)
}

/// Returns the current monotonic timestamp in VLC ticks (`vlc_tick_now`).
pub fn vlc_tick_now() -> VlcTick {
    let origin = TICK_ORIGIN.get_or_init(Instant::now);
    let elapsed_us = Instant::now().saturating_duration_since(*origin).as_micros();
    let clamped = i64::try_from(elapsed_us).unwrap_or(i64::MAX - VLC_TICK_0);
    VLC_TICK_0.saturating_add(clamped)
}

/// Disables thread cancellation for the calling thread and returns previous state (`vlc_savecancel`).
pub fn vlc_savecancel() -> i32 {
    CANCEL_ENABLED.with(|cell| {
        let prev = cell.get();
        cell.set(false);
        i32::from(prev)
    })
}

/// Restores the calling thread's cancellation state (`vlc_restorecancel`).
pub fn vlc_restorecancel(state: i32) {
    CANCEL_ENABLED.with(|cell| {
        cell.set(state != 0);
    });
}

/// Safe pure-Rust futex-style atomic word (`vlc_atomic_wait` / `vlc_atomic_notify_*`).
///
/// The internal `park_lock` serializes waiter checks and notifications so a store
/// followed by `notify_one`/`notify_all` can never miss a concurrent waiter.
#[derive(Debug)]
struct AtomicWaitSlot {
    value: AtomicU32,
    park_lock: Mutex<()>,
    park_cv: Condvar,
}

impl AtomicWaitSlot {
    const fn new(initial: u32) -> Self {
        Self {
            value: AtomicU32::new(initial),
            park_lock: Mutex::new(()),
            park_cv: Condvar::new(),
        }
    }

    fn init(&self, initial: u32) {
        self.value.store(initial, Ordering::Relaxed);
    }

    fn load(&self, order: Ordering) -> u32 {
        self.value.load(order)
    }

    fn store(&self, val: u32, order: Ordering) {
        self.value.store(val, order);
    }

    fn swap(&self, val: u32, order: Ordering) -> u32 {
        self.value.swap(val, order)
    }

    fn fetch_add(&self, val: u32, order: Ordering) -> u32 {
        self.value.fetch_add(val, order)
    }

    fn compare_exchange(
        &self,
        current: u32,
        new: u32,
        success: Ordering,
        failure: Ordering,
    ) -> Result<u32, u32> {
        self.value.compare_exchange(current, new, success, failure)
    }

    fn compare_exchange_weak(
        &self,
        current: u32,
        new: u32,
        success: Ordering,
        failure: Ordering,
    ) -> Result<u32, u32> {
        self.value
            .compare_exchange_weak(current, new, success, failure)
    }

    fn wait(&self, expected: u32) {
        let mut guard = self.park_lock.lock().unwrap_or_else(|e| e.into_inner());
        while self.value.load(Ordering::Acquire) == expected {
            guard = self.park_cv.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
    }

    fn timed_wait(&self, expected: u32, deadline: VlcTick) -> bool {
        let mut guard = self.park_lock.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if self.value.load(Ordering::Acquire) != expected {
                return true;
            }
            let now = vlc_tick_now();
            if deadline <= now {
                return false;
            }
            let remaining = (deadline - now) as u64;
            let (next_guard, wait_res) = self
                .park_cv
                .wait_timeout(guard, Duration::from_micros(remaining))
                .unwrap_or_else(|e| e.into_inner());
            guard = next_guard;
            if wait_res.timed_out()
                && self.value.load(Ordering::Acquire) == expected
                && vlc_tick_now() >= deadline
            {
                return false;
            }
        }
    }

    fn notify_one(&self) {
        let _guard = self.park_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.park_cv.notify_one();
    }

    fn notify_all(&self) {
        let _guard = self.park_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.park_cv.notify_all();
    }
}

/// Global mutexes (`vlc_global_mutex`).
static GLOBAL_MUTEXES: [VlcMutex; VLC_MAX_MUTEX] = [
    VlcMutex::new(),
    VlcMutex::new(),
    VlcMutex::new(),
    VlcMutex::new(),
    VlcMutex::new(),
];

/// Acquires or releases one of the process-wide LibVLC global mutexes (`vlc_global_mutex`).
pub fn vlc_global_mutex(n: usize, acquire: bool) {
    assert!(n < VLC_MAX_MUTEX, "invalid global mutex index {n}");
    let lock = &GLOBAL_MUTEXES[n];
    if acquire {
        vlc_mutex_lock(lock);
    } else {
        vlc_mutex_unlock(lock);
    }
}

/// Acquires a global mutex by slot index (`vlc_global_lock`).
pub fn vlc_global_lock(n: usize) {
    vlc_global_mutex(n, true);
}

/// Releases a global mutex by slot index (`vlc_global_unlock`).
pub fn vlc_global_unlock(n: usize) {
    vlc_global_mutex(n, false);
}

/// Mutual exclusion lock (`vlc_mutex_t`) implementing Drepper's 3-state algorithm
/// (`0` = free, `1` = locked uncontended, `2` = contended) with optional recursion.
#[derive(Debug)]
pub struct VlcMutex {
    value: AtomicWaitSlot,
    recursion: AtomicU32,
    owner: AtomicU64,
}

pub const VLC_STATIC_MUTEX: VlcMutex = VlcMutex::new();

impl Default for VlcMutex {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcMutex {
    const fn init_state(recursive: bool) -> Self {
        Self {
            value: AtomicWaitSlot::new(0),
            recursion: AtomicU32::new(if recursive { 1 } else { 0 }),
            owner: AtomicU64::new(0),
        }
    }

    /// Creates a non-recursive mutex (`VLC_STATIC_MUTEX`).
    pub const fn new() -> Self {
        Self::init_state(false)
    }

    /// Creates a recursive mutex.
    pub const fn new_recursive() -> Self {
        Self::init_state(true)
    }

    fn init_common(&self, recursive: bool) {
        self.value.init(0);
        self.recursion
            .store(if recursive { 1 } else { 0 }, Ordering::Relaxed);
        self.owner.store(0, Ordering::Relaxed);
    }

    /// Initializes or resets a fast (non-recursive) mutex (`vlc_mutex_init`).
    pub fn init(&self) {
        self.init_common(false);
    }

    /// Initializes or resets a recursive mutex (`vlc_mutex_init_recursive`).
    pub fn init_recursive(&self) {
        self.init_common(true);
    }

    /// Returns `true` if the calling thread currently holds this mutex (`vlc_mutex_held`).
    pub fn held(&self) -> bool {
        vlc_thread_id() == self.owner.load(Ordering::Relaxed)
    }

    /// Attempts to acquire the mutex without blocking (`vlc_mutex_trylock`).
    ///
    /// Returns `0` on success or `VLC_EBUSY` if held by another thread.
    pub fn trylock(&self) -> i32 {
        let recursion = self.recursion.load(Ordering::Relaxed);
        if recursion != 0 {
            if self.held() {
                let next = recursion
                    .checked_add(1)
                    .expect("recursive mutex count overflow");
                self.recursion.store(next, Ordering::Relaxed);
                return 0;
            }
        } else {
            assert!(
                !self.held(),
                "non-recursive mutex already held by current thread"
            );
        }

        if self
            .value
            .compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
        {
            self.owner.store(vlc_thread_id(), Ordering::Relaxed);
            return 0;
        }

        VLC_EBUSY
    }

    /// Acquires the mutex, blocking if necessary (`vlc_mutex_lock`).
    pub fn lock(&self) {
        if self.trylock() == 0 {
            return;
        }

        let canc = vlc_savecancel();
        while self.value.swap(2, Ordering::Acquire) != 0 {
            self.value.wait(2);
        }
        vlc_restorecancel(canc);

        self.owner.store(vlc_thread_id(), Ordering::Relaxed);
    }

    /// Releases the mutex (`vlc_mutex_unlock`).
    pub fn unlock(&self) {
        assert!(self.held(), "vlc_mutex_unlock called without holding mutex");

        let recursion = self.recursion.load(Ordering::Relaxed);
        if recursion > 1 {
            self.recursion.store(recursion - 1, Ordering::Relaxed);
            return;
        }

        self.owner.store(0, Ordering::Relaxed);

        match self.value.swap(0, Ordering::Release) {
            2 => self.value.notify_one(),
            1 => {}
            _ => unreachable!("vlc_mutex_unlock on unlocked mutex state"),
        }
    }

    /// Locks the mutex and returns an RAII guard that unlocks on drop.
    pub fn lock_guard(&self) -> VlcMutexGuard<'_> {
        self.lock();
        VlcMutexGuard { mutex: self }
    }
}

/// RAII guard for [`VlcMutex`].
#[derive(Debug)]
pub struct VlcMutexGuard<'a> {
    mutex: &'a VlcMutex,
}

impl Drop for VlcMutexGuard<'_> {
    fn drop(&mut self) {
        self.mutex.unlock();
    }
}

pub fn vlc_mutex_init(mtx: &VlcMutex) {
    mtx.init();
}

pub fn vlc_mutex_init_recursive(mtx: &VlcMutex) {
    mtx.init_recursive();
}

pub fn vlc_mutex_held(mtx: &VlcMutex) -> bool {
    mtx.held()
}

pub fn vlc_mutex_lock(mtx: &VlcMutex) {
    mtx.lock();
}

pub fn vlc_mutex_trylock(mtx: &VlcMutex) -> i32 {
    mtx.trylock()
}

pub fn vlc_mutex_unlock(mtx: &VlcMutex) {
    mtx.unlock();
}

/// Per-waiter synchronization slot (`struct vlc_cond_waiter`).
#[derive(Debug)]
struct CondWaiter {
    value: AtomicWaitSlot,
}

impl CondWaiter {
    fn new() -> Self {
        Self {
            value: AtomicWaitSlot::new(0),
        }
    }

    fn signal(&self) {
        self.value.fetch_add(1, Ordering::Relaxed);
        self.value.notify_one();
    }
}

/// Condition variable (`vlc_cond_t`) supporting signaling without holding the
/// caller's mutex, mirroring `threads.c`.
#[derive(Debug)]
pub struct VlcCond {
    waiters: Mutex<VecDeque<Arc<CondWaiter>>>,
}

pub const VLC_STATIC_COND: VlcCond = VlcCond::new();

impl Default for VlcCond {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcCond {
    /// Creates an initialized condition variable (`VLC_STATIC_COND`).
    pub const fn new() -> Self {
        Self {
            waiters: Mutex::new(VecDeque::new()),
        }
    }

    /// Resets the condition variable waiter list (`vlc_cond_init`).
    pub fn init(&self) {
        let mut queue = self.waiters.lock().unwrap_or_else(|e| e.into_inner());
        queue.clear();
    }

    /// Wakes one waiting thread, if any (`vlc_cond_signal`).
    pub fn signal(&self) {
        let mut queue = self.waiters.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(waiter) = queue.pop_front() {
            waiter.signal();
        }
    }

    /// Wakes all currently waiting threads (`vlc_cond_broadcast`).
    pub fn broadcast(&self) {
        let mut queue = self.waiters.lock().unwrap_or_else(|e| e.into_inner());
        while let Some(waiter) = queue.pop_front() {
            waiter.signal();
        }
    }

    fn wait_prepare(&self, mutex: &VlcMutex) -> Arc<CondWaiter> {
        let waiter = Arc::new(CondWaiter::new());
        {
            let mut queue = self.waiters.lock().unwrap_or_else(|e| e.into_inner());
            queue.push_front(Arc::clone(&waiter));
        }
        mutex.unlock();
        waiter
    }

    fn wait_finish(&self, waiter: &Arc<CondWaiter>, mutex: &VlcMutex) {
        {
            let mut queue = self.waiters.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(pos) = queue.iter().position(|entry| Arc::ptr_eq(entry, waiter)) {
                queue.remove(pos);
            }
        }
        mutex.lock();
    }

    /// Waits on the condition variable, releasing `mutex` while asleep (`vlc_cond_wait`).
    pub fn wait(&self, mutex: &VlcMutex) {
        assert!(
            mutex.recursion.load(Ordering::Relaxed) <= 1,
            "wait on a multiply locked mutex is not supported"
        );
        let waiter = self.wait_prepare(mutex);
        waiter.value.wait(0);
        self.wait_finish(&waiter, mutex);
    }

    /// Waits on the condition variable until `deadline` (`vlc_cond_timedwait`).
    ///
    /// Returns `0` when signaled or `VLC_ETIMEDOUT` if the deadline expires.
    pub fn timedwait(&self, mutex: &VlcMutex, deadline: VlcTick) -> i32 {
        assert!(
            mutex.recursion.load(Ordering::Relaxed) <= 1,
            "wait on a multiply locked mutex is not supported"
        );
        let waiter = self.wait_prepare(mutex);
        let signaled = waiter.value.timed_wait(0, deadline);
        self.wait_finish(&waiter, mutex);
        if signaled { 0 } else { VLC_ETIMEDOUT }
    }

    /// `VlcResult` wrapper around [`VlcCond::timedwait`].
    pub fn timedwait_result(&self, mutex: &VlcMutex, deadline: VlcTick) -> VlcResult<()> {
        if self.timedwait(mutex, deadline) == 0 {
            Ok(())
        } else {
            Err(VlcError::Timeout)
        }
    }
}

pub fn vlc_cond_init(cond: &VlcCond) {
    cond.init();
}

pub fn vlc_cond_signal(cond: &VlcCond) {
    cond.signal();
}

pub fn vlc_cond_broadcast(cond: &VlcCond) {
    cond.broadcast();
}

pub fn vlc_cond_wait(cond: &VlcCond, mutex: &VlcMutex) {
    cond.wait(mutex);
}

pub fn vlc_cond_timedwait(cond: &VlcCond, mutex: &VlcMutex, deadline: VlcTick) -> i32 {
    cond.timedwait(mutex, deadline)
}

/// Generic counting semaphore (`vlc_sem_t`).
#[derive(Debug)]
pub struct VlcSem {
    value: AtomicWaitSlot,
}

impl Default for VlcSem {
    fn default() -> Self {
        Self::new(0)
    }
}

impl VlcSem {
    /// Creates a semaphore with an initial count.
    pub const fn new(value: u32) -> Self {
        Self {
            value: AtomicWaitSlot::new(value),
        }
    }

    /// Re-initializes the semaphore count (`vlc_sem_init`).
    pub fn init(&self, value: u32) {
        self.value.init(value);
    }

    /// Increments the semaphore and wakes one waiter (`vlc_sem_post`).
    ///
    /// Returns `0` on success or `VLC_EOVERFLOW` if the counter is at `u32::MAX`.
    pub fn post(&self) -> i32 {
        let mut exp = self.value.load(Ordering::Relaxed);
        loop {
            if exp == u32::MAX {
                return VLC_EOVERFLOW;
            }
            match self.value.compare_exchange_weak(
                exp,
                exp + 1,
                Ordering::Release,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(actual) => exp = actual,
            }
        }
        self.value.notify_one();
        0
    }

    /// `VlcResult` wrapper around [`VlcSem::post`].
    pub fn post_result(&self) -> VlcResult<()> {
        if self.post() == 0 {
            Ok(())
        } else {
            Err(VlcError::InvalidArg("semaphore overflow".to_string()))
        }
    }

    /// Decrements the semaphore, blocking if its value is zero (`vlc_sem_wait`).
    pub fn wait(&self) {
        let mut exp = 1u32;
        loop {
            match self.value.compare_exchange_weak(
                exp,
                exp - 1,
                Ordering::Acquire,
                Ordering::Relaxed,
            ) {
                Ok(_) => return,
                Err(actual) => {
                    if actual == 0 {
                        self.value.wait(0);
                        exp = 1;
                    } else {
                        exp = actual;
                    }
                }
            }
        }
    }

    /// Waits for and decrements the semaphore up to `deadline` (`vlc_sem_timedwait`).
    ///
    /// Returns `0` on success or `VLC_ETIMEDOUT` if the deadline is reached.
    pub fn timedwait(&self, deadline: VlcTick) -> i32 {
        let mut exp = 1u32;
        loop {
            match self.value.compare_exchange_weak(
                exp,
                exp - 1,
                Ordering::Acquire,
                Ordering::Relaxed,
            ) {
                Ok(_) => return 0,
                Err(actual) => {
                    if actual == 0 {
                        if !self.value.timed_wait(0, deadline) {
                            return VLC_ETIMEDOUT;
                        }
                        exp = 1;
                    } else {
                        exp = actual;
                    }
                }
            }
        }
    }

    /// `VlcResult` wrapper around [`VlcSem::timedwait`].
    pub fn timedwait_result(&self, deadline: VlcTick) -> VlcResult<()> {
        if self.timedwait(deadline) == 0 {
            Ok(())
        } else {
            Err(VlcError::Timeout)
        }
    }

    /// Non-blocking decrement (`vlc_sem_trywait`).
    ///
    /// Returns `0` on success or `VLC_EAGAIN` if the semaphore value was zero.
    pub fn trywait(&self) -> i32 {
        let mut exp = self.value.load(Ordering::Relaxed);
        loop {
            if exp == 0 {
                return VLC_EAGAIN;
            }
            match self.value.compare_exchange_weak(
                exp,
                exp - 1,
                Ordering::Acquire,
                Ordering::Relaxed,
            ) {
                Ok(_) => return 0,
                Err(actual) => exp = actual,
            }
        }
    }
}

pub fn vlc_sem_init(sem: &VlcSem, value: u32) {
    sem.init(value);
}

pub fn vlc_sem_post(sem: &VlcSem) -> i32 {
    sem.post()
}

pub fn vlc_sem_wait(sem: &VlcSem) {
    sem.wait();
}

pub fn vlc_sem_timedwait(sem: &VlcSem, deadline: VlcTick) -> i32 {
    sem.timedwait(deadline)
}

pub fn vlc_sem_trywait(sem: &VlcSem) -> i32 {
    sem.trywait()
}

/// Latch readiness states matching `enum { VLC_LATCH_READY, VLC_LATCH_CONTEND, VLC_LATCH_PENDING }`.
pub const VLC_LATCH_READY: u32 = 0;
pub const VLC_LATCH_CONTEND: u32 = 1;
pub const VLC_LATCH_PENDING: u32 = 2;

/// Downward synchronization latch (`vlc_latch_t`).
#[derive(Debug)]
pub struct VlcLatch {
    value: AtomicUsize,
    ready: AtomicWaitSlot,
}

impl Default for VlcLatch {
    fn default() -> Self {
        Self::new(0)
    }
}

impl VlcLatch {
    /// Creates a new latch initialized with `value`.
    pub const fn new(value: usize) -> Self {
        Self {
            value: AtomicUsize::new(value),
            ready: AtomicWaitSlot::new(if value != 0 {
                VLC_LATCH_PENDING
            } else {
                VLC_LATCH_READY
            }),
        }
    }

    /// Initializes the latch counter (`vlc_latch_init`).
    pub fn init(&self, value: usize) {
        self.ready.init(if value != 0 {
            VLC_LATCH_PENDING
        } else {
            VLC_LATCH_READY
        });
        self.value.store(value, Ordering::Relaxed);
    }

    fn count_down_ready(&self, n: usize) -> bool {
        let prev = self.value.fetch_sub(n, Ordering::AcqRel);
        assert!(prev >= n, "latch decremented below zero (prev={prev}, n={n})");

        if prev != n {
            return false;
        }

        if self.ready.swap(VLC_LATCH_READY, Ordering::Release) == VLC_LATCH_CONTEND {
            self.ready.notify_all();
        }
        true
    }

    /// Atomically decrements the latch by `n` (`vlc_latch_count_down`).
    pub fn count_down(&self, n: usize) {
        let _ = self.count_down_ready(n);
    }

    /// Atomically decrements the latch by `n` and waits until it reaches zero
    /// (`vlc_latch_count_down_and_wait`).
    pub fn count_down_and_wait(&self, n: usize) {
        if !self.count_down_ready(n) {
            self.wait();
        }
    }

    /// Returns `true` if the latch has reached zero (`vlc_latch_is_ready`).
    pub fn is_ready(&self) -> bool {
        self.ready.load(Ordering::Acquire) == VLC_LATCH_READY
    }

    /// Blocks until the latch reaches zero (`vlc_latch_wait`).
    pub fn wait(&self) {
        match self.ready.compare_exchange(
            VLC_LATCH_PENDING,
            VLC_LATCH_CONTEND,
            Ordering::Acquire,
            Ordering::Acquire,
        ) {
            Ok(_) => {}
            Err(VLC_LATCH_READY) => return,
            Err(expected) => {
                assert_eq!(expected, VLC_LATCH_CONTEND, "unexpected latch state");
            }
        }

        loop {
            self.ready.wait(VLC_LATCH_CONTEND);
            if self.is_ready() {
                break;
            }
        }
    }
}

pub fn vlc_latch_init(latch: &VlcLatch, value: usize) {
    latch.init(value);
}

pub fn vlc_latch_count_down(latch: &VlcLatch, n: usize) {
    latch.count_down(n);
}

pub fn vlc_latch_count_down_and_wait(latch: &VlcLatch, n: usize) {
    latch.count_down_and_wait(n);
}

pub fn vlc_latch_is_ready(latch: &VlcLatch) -> bool {
    latch.is_ready()
}

pub fn vlc_latch_wait(latch: &VlcLatch) {
    latch.wait();
}

/// Strict-FIFO ticket mutex (`vlc_queuedmutex_t` from `src/misc/threads.h`).
#[derive(Debug)]
pub struct VlcQueuedMutex {
    head: AtomicWaitSlot,
    tail: AtomicU32,
    owner: AtomicU64,
}

pub const VLC_STATIC_QUEUEDMUTEX: VlcQueuedMutex = VlcQueuedMutex::new();

impl Default for VlcQueuedMutex {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcQueuedMutex {
    /// Creates an unlocked queued mutex (`VLC_STATIC_QUEUEDMUTEX`).
    pub const fn new() -> Self {
        Self {
            head: AtomicWaitSlot::new(0),
            tail: AtomicU32::new(0),
            owner: AtomicU64::new(0),
        }
    }

    /// Initializes the queued mutex (`vlc_queuedmutex_init`).
    pub fn init(&self) {
        self.head.init(0);
        self.tail.store(0, Ordering::Relaxed);
        self.owner.store(0, Ordering::Relaxed);
    }

    /// Returns `true` if the calling thread currently holds this queued mutex
    /// (`vlc_queuedmutex_held`).
    pub fn held(&self) -> bool {
        vlc_thread_id() == self.owner.load(Ordering::Relaxed)
    }

    /// Acquires the queued mutex in FIFO ticket order (`vlc_queuedmutex_lock`).
    pub fn lock(&self) {
        let ticket = self.tail.fetch_add(1, Ordering::Relaxed);
        loop {
            let head = self.head.load(Ordering::Acquire);
            if head == ticket {
                break;
            }
            self.head.wait(head);
        }
        self.owner.store(vlc_thread_id(), Ordering::Relaxed);
    }

    /// Releases the queued mutex (`vlc_queuedmutex_unlock`).
    pub fn unlock(&self) {
        self.owner.store(0, Ordering::Relaxed);
        self.head.fetch_add(1, Ordering::Release);
        self.head.notify_all();
    }

    /// Locks the queued mutex and returns an RAII guard that unlocks on drop.
    pub fn lock_guard(&self) -> VlcQueuedMutexGuard<'_> {
        self.lock();
        VlcQueuedMutexGuard { mutex: self }
    }
}

/// RAII guard for [`VlcQueuedMutex`].
#[derive(Debug)]
pub struct VlcQueuedMutexGuard<'a> {
    mutex: &'a VlcQueuedMutex,
}

impl Drop for VlcQueuedMutexGuard<'_> {
    fn drop(&mut self) {
        self.mutex.unlock();
    }
}

pub fn vlc_queuedmutex_init(m: &VlcQueuedMutex) {
    m.init();
}

pub fn vlc_queuedmutex_held(m: &VlcQueuedMutex) -> bool {
    m.held()
}

pub fn vlc_queuedmutex_lock(m: &VlcQueuedMutex) {
    m.lock();
}

pub fn vlc_queuedmutex_unlock(m: &VlcQueuedMutex) {
    m.unlock();
}

/// One-time initialization states matching `enum { VLC_ONCE_UNDONE, ... }`.
pub const VLC_ONCE_UNDONE: u32 = 0;
pub const VLC_ONCE_DOING: u32 = 1;
pub const VLC_ONCE_CONTEND: u32 = 2;
pub const VLC_ONCE_DONE: u32 = 3;

const _: () = assert!(VLC_ONCE_DONE == 3);

/// One-time initialization primitive (`vlc_once_t`).
#[derive(Debug)]
pub struct VlcOnce {
    value: AtomicWaitSlot,
}

pub const VLC_STATIC_ONCE: VlcOnce = VlcOnce::new();

impl Default for VlcOnce {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcOnce {
    /// Creates an uninitialized one-time guard (`VLC_STATIC_ONCE`).
    pub const fn new() -> Self {
        Self {
            value: AtomicWaitSlot::new(VLC_ONCE_UNDONE),
        }
    }

    /// Begins one-time initialization (`vlc_once_begin`).
    ///
    /// Returns `false` on the first call (caller must run initialization and then
    /// call [`VlcOnce::complete`]), or `true` once initialization has completed.
    pub fn begin(&self) -> bool {
        if self.value.load(Ordering::Acquire) == VLC_ONCE_DONE {
            return true;
        }

        let mut value = match self.value.compare_exchange(
            VLC_ONCE_UNDONE,
            VLC_ONCE_DOING,
            Ordering::Acquire,
            Ordering::Acquire,
        ) {
            Ok(_) => return false,
            Err(actual) => actual,
        };

        assert!(value >= VLC_ONCE_DOING, "invalid vlc_once state");

        if value == VLC_ONCE_DOING {
            value = match self.value.compare_exchange(
                VLC_ONCE_DOING,
                VLC_ONCE_CONTEND,
                Ordering::Acquire,
                Ordering::Acquire,
            ) {
                Ok(_) => VLC_ONCE_CONTEND,
                Err(actual) => actual,
            };
        }

        assert!(value >= VLC_ONCE_CONTEND, "invalid contended vlc_once state");

        while value != VLC_ONCE_DONE {
            self.value.wait(VLC_ONCE_CONTEND);
            value = self.value.load(Ordering::Acquire);
        }

        true
    }

    /// Marks one-time initialization as complete and wakes any waiters (`vlc_once_complete`).
    pub fn complete(&self) {
        match self.value.swap(VLC_ONCE_DONE, Ordering::Release) {
            VLC_ONCE_DOING => {}
            VLC_ONCE_CONTEND => self.value.notify_all(),
            _ => unreachable!("vlc_once_complete called without active initialization"),
        }
    }

    /// Executes `cb` at most once across all threads (`vlc_once`).
    pub fn call_once<F: FnOnce()>(&self, cb: F) {
        if !self.begin() {
            cb();
            self.complete();
        }
    }
}

pub fn vlc_once_begin(once: &VlcOnce) -> bool {
    once.begin()
}

pub fn vlc_once_complete(once: &VlcOnce) {
    once.complete();
}

pub fn vlc_once<F: FnOnce()>(once: &VlcOnce, cb: F) {
    once.call_once(cb);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;
    use std::thread;

    #[test]
    fn test_mutex_recursive_and_global_locks() {
        let mtx = VlcMutex::new();
        assert!(!vlc_mutex_held(&mtx));
        assert_eq!(vlc_mutex_trylock(&mtx), 0);
        assert!(vlc_mutex_held(&mtx));

        let busy_result = thread::scope(|s| s.spawn(|| vlc_mutex_trylock(&mtx)).join().unwrap());
        assert_eq!(busy_result, VLC_EBUSY);
        vlc_mutex_unlock(&mtx);
        assert!(!vlc_mutex_held(&mtx));

        let rec = VlcMutex::new_recursive();
        vlc_mutex_lock(&rec);
        vlc_mutex_lock(&rec);
        assert!(vlc_mutex_held(&rec));
        vlc_mutex_unlock(&rec);
        assert!(vlc_mutex_held(&rec));
        vlc_mutex_unlock(&rec);
        assert!(!vlc_mutex_held(&rec));

        for idx in 0..VLC_MAX_MUTEX {
            vlc_global_lock(idx);
            vlc_global_unlock(idx);
        }
    }

    #[test]
    fn test_cond_signal_broadcast_and_immediate_timeout() {
        let mtx = VlcMutex::new();
        let cond = VlcCond::new();

        vlc_mutex_lock(&mtx);
        let past_deadline = vlc_tick_now().saturating_sub(1);
        assert_eq!(vlc_cond_timedwait(&cond, &mtx, past_deadline), VLC_ETIMEDOUT);
        assert!(vlc_mutex_held(&mtx));
        vlc_mutex_unlock(&mtx);

        let ready = AtomicBool::new(false);
        thread::scope(|s| {
            let h1 = s.spawn(|| {
                let _g = mtx.lock_guard();
                while !ready.load(Ordering::Acquire) {
                    vlc_cond_wait(&cond, &mtx);
                }
            });
            let h2 = s.spawn(|| {
                let _g = mtx.lock_guard();
                while !ready.load(Ordering::Acquire) {
                    vlc_cond_wait(&cond, &mtx);
                }
            });

            {
                let _g = mtx.lock_guard();
                ready.store(true, Ordering::Release);
                vlc_cond_broadcast(&cond);
            }

            h1.join().unwrap();
            h2.join().unwrap();
        });
    }

    #[test]
    fn test_semaphore_post_trywait_overflow_and_handoff() {
        let sem = VlcSem::new(0);
        assert_eq!(vlc_sem_trywait(&sem), VLC_EAGAIN);
        assert_eq!(
            vlc_sem_timedwait(&sem, vlc_tick_now().saturating_sub(1)),
            VLC_ETIMEDOUT
        );

        assert_eq!(vlc_sem_post(&sem), 0);
        assert_eq!(vlc_sem_trywait(&sem), 0);
        assert_eq!(vlc_sem_trywait(&sem), VLC_EAGAIN);

        let max_sem = VlcSem::new(u32::MAX);
        assert_eq!(vlc_sem_post(&max_sem), VLC_EOVERFLOW);

        thread::scope(|s| {
            let t = s.spawn(|| vlc_sem_wait(&sem));
            assert_eq!(vlc_sem_post(&sem), 0);
            t.join().unwrap();
        });
    }

    #[test]
    fn test_latch_countdown_and_wait() {
        let zero_latch = VlcLatch::new(0);
        assert!(vlc_latch_is_ready(&zero_latch));
        vlc_latch_wait(&zero_latch);

        let latch = VlcLatch::new(3);
        assert!(!vlc_latch_is_ready(&latch));
        vlc_latch_count_down(&latch, 1);
        assert!(!vlc_latch_is_ready(&latch));

        thread::scope(|s| {
            let waiter = s.spawn(|| vlc_latch_count_down_and_wait(&latch, 1));
            vlc_latch_count_down_and_wait(&latch, 1);
            waiter.join().unwrap();
        });

        assert!(vlc_latch_is_ready(&latch));
    }

    #[test]
    fn test_queued_mutex_and_once() {
        let qm = VLC_STATIC_QUEUEDMUTEX;
        assert!(!vlc_queuedmutex_held(&qm));
        vlc_queuedmutex_lock(&qm);
        assert!(vlc_queuedmutex_held(&qm));
        vlc_queuedmutex_unlock(&qm);
        assert!(!vlc_queuedmutex_held(&qm));

        let once = VLC_STATIC_ONCE;
        let counter = AtomicU32::new(0);
        thread::scope(|s| {
            let h1 = s.spawn(|| {
                vlc_once(&once, || {
                    counter.fetch_add(1, Ordering::SeqCst);
                });
            });
            let h2 = s.spawn(|| {
                vlc_once(&once, || {
                    counter.fetch_add(1, Ordering::SeqCst);
                });
            });
            h1.join().unwrap();
            h2.join().unwrap();
        });
        assert_eq!(counter.load(Ordering::SeqCst), 1);
        assert!(vlc_once_begin(&once));
    }
}
