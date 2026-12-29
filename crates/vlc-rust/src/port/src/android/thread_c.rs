//! Pure-Rust port of `videolan/vlc` `src/android/thread.c` (Android pthread back-end for LibVLC).
//!
//! Original C source: `src/android/thread.c`
//! Copyright (C) 1999-2016 VLC authors and VideoLAN
//! Authors: Jean-Marc Dressler, Samuel Hocevar, Gildas Bazin, Clément Sténac, Rémi Denis-Courmont.
//!
//! Licensed under the GNU Lesser General Public License as published by the Free Software
//! Foundation; either version 2.1 of the License, or (at your option) any later version
//! (LGPL-2.1-or-later / GPL-2.0-or-later as distributed with VLC).

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Maximum number of destructor passes on thread exit (POSIX `PTHREAD_DESTRUCTOR_ITERATIONS`).
pub const VLC_THREADVAR_DESTRUCTOR_ITERATIONS: usize = 4;

/// Nominal monotonic clock precision in microseconds (`vlc_clock_prec`) when initialized.
pub const DEFAULT_CLOCK_PRECISION_US: u32 = 1;

/// Signals blocked around `vlc_clone_attr` thread creation in upstream `src/android/thread.c`.
/// (`SIGHUP` is explicitly excluded via `sigdelset(&set, SIGHUP)`.)
pub const VLC_THREAD_BLOCKED_SIGNALS: [&str; 4] = ["SIGINT", "SIGQUIT", "SIGTERM", "SIGPIPE"];

/// Monotonic time origin so `vlc_tick_now()` always yields values `>= VLC_TICK_0`.
static MONOTONIC_EPOCH: OnceLock<Instant> = OnceLock::new();

/// Cached monotonic clock precision in microseconds (`vlc_clock_prec`).
static VLC_CLOCK_PREC_US: OnceLock<u32> = OnceLock::new();

/// Monotonic thread ID allocator for `vlc_thread_id()`.
static NEXT_THREAD_ID: AtomicU64 = AtomicU64::new(1);

/// Monotonic TLS key allocator for `vlc_threadvar_t`.
static NEXT_THREADVAR_KEY: AtomicU64 = AtomicU64::new(1);

type ErasedDestructor = Arc<dyn Fn(Box<dyn Any + Send>) + Send + Sync>;

/// Global registry of active `vlc_threadvar` keys and their optional exit destructors.
static THREADVAR_REGISTRY: OnceLock<Mutex<HashMap<u64, Option<ErasedDestructor>>>> = OnceLock::new();

fn threadvar_registry() -> &'static Mutex<HashMap<u64, Option<ErasedDestructor>>> {
    THREADVAR_REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Initializes `vlc_clock_prec` once, mirroring `vlc_clock_setup_once`.
fn vlc_clock_setup_once() -> u32 {
    *VLC_CLOCK_PREC_US.get_or_init(|| {
        // Ensure monotonic epoch is also anchored on first clock setup.
        let _ = MONOTONIC_EPOCH.get_or_init(Instant::now);
        DEFAULT_CLOCK_PRECISION_US
    })
}

/// Returns the cached monotonic clock precision in microseconds (`vlc_clock_prec`).
pub fn vlc_clock_prec() -> u32 {
    vlc_clock_setup_once()
}

/// POSIX-like timespec representation for `vlc_tick_to_timespec` / `vlc_tick_from_timespec`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcTimespec {
    pub tv_sec: i64,
    pub tv_nsec: i64,
}

/// Converts a `VlcTick` (microseconds) to a normalized `VlcTimespec`.
pub const fn vlc_tick_to_timespec(tick: VlcTick) -> VlcTimespec {
    let mut sec = tick / CLOCK_FREQ;
    let mut rem_us = tick % CLOCK_FREQ;
    if rem_us < 0 {
        sec = sec.saturating_sub(1);
        rem_us += CLOCK_FREQ;
    }
    VlcTimespec {
        tv_sec: sec,
        tv_nsec: rem_us * 1_000,
    }
}

/// Converts a `VlcTimespec` into a `VlcTick` (microseconds).
pub const fn vlc_tick_from_timespec(ts: VlcTimespec) -> VlcTick {
    ts.tv_sec
        .saturating_mul(CLOCK_FREQ)
        .saturating_add(ts.tv_nsec / 1_000)
}

/// Internal sentinel payload used to unwind a cancelled VLC thread cleanly without `unsafe`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct VlcThreadCanceled;

/// Result produced when joining a `VlcThread<T>`.
/// Replaces the raw `(void *)-1` `VLC_THREAD_CANCELED` sentinel safely at the type level.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcThreadOutcome<T> {
    Completed(T),
    Canceled,
}

impl<T> VlcThreadOutcome<T> {
    /// Returns `true` if the thread exited via `vlc_cancel` / `vlc_testcancel`.
    pub const fn is_canceled(&self) -> bool {
        matches!(self, Self::Canceled)
    }

    /// Extracts the completed return value, or `None` if canceled.
    pub fn into_completed(self) -> Option<T> {
        match self {
            Self::Completed(v) => Some(v),
            Self::Canceled => None,
        }
    }
}

/// Shared cancellation and wakeup state corresponding to `struct vlc_thread` fields
/// (`killed`, `killable`, and `vlc_atomic_notify_one` / `vlc_atomic_timedwait`).
#[derive(Debug)]
pub struct VlcThreadControl {
    thread_id: u64,
    killed: AtomicBool,
    killable: AtomicBool,
    wake_lock: Mutex<()>,
    wake_cond: Condvar,
}

impl VlcThreadControl {
    fn new() -> Self {
        Self {
            thread_id: NEXT_THREAD_ID.fetch_add(1, Ordering::Relaxed),
            killed: AtomicBool::new(false),
            killable: AtomicBool::new(true),
            wake_lock: Mutex::new(()),
            wake_cond: Condvar::new(),
        }
    }

    /// Returns the numeric thread identifier assigned to this VLC thread.
    pub fn id(&self) -> u64 {
        self.thread_id
    }

    /// Marks the thread as cancelled and wakes any `vlc_tick_wait` sleeper.
    pub fn cancel(&self) {
        self.killed.store(true, Ordering::Release);
        let _guard = self.wake_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.wake_cond.notify_one();
    }

    /// Returns whether cancellation has been requested for this thread.
    pub fn is_killed(&self) -> bool {
        self.killed.load(Ordering::Acquire)
    }

    /// Returns whether cancellation is currently enabled on this thread.
    pub fn is_killable(&self) -> bool {
        self.killable.load(Ordering::Acquire)
    }
}

/// Clonable handle to a VLC thread's cancellation control block.
pub type VlcThreadHandle = Arc<VlcThreadControl>;

/// Owned joinable VLC thread (`vlc_thread_t`).
#[derive(Debug)]
pub struct VlcThread<T> {
    handle: Option<JoinHandle<VlcThreadOutcome<T>>>,
    control: VlcThreadHandle,
}

impl<T> VlcThread<T> {
    /// Returns a clonable cancellation handle for this thread.
    pub fn control(&self) -> VlcThreadHandle {
        Arc::clone(&self.control)
    }

    /// Returns the numeric thread identifier.
    pub fn id(&self) -> u64 {
        self.control.id()
    }
}

/// Per-thread storage table dropped automatically when an OS thread exits.
struct ThreadVarTable {
    entries: HashMap<u64, Box<dyn Any + Send>>,
}

impl ThreadVarTable {
    fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }
}

impl Drop for ThreadVarTable {
    fn drop(&mut self) {
        for _ in 0..VLC_THREADVAR_DESTRUCTOR_ITERATIONS {
            let drained = std::mem::take(&mut self.entries);
            if drained.is_empty() {
                break;
            }

            let destructors: HashMap<u64, Option<ErasedDestructor>> = {
                let reg = threadvar_registry()
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                drained
                    .keys()
                    .filter_map(|k| reg.get(k).map(|d| (*k, d.clone())))
                    .collect()
            };

            for (key, value) in drained {
                if let Some(Some(destr)) = destructors.get(&key) {
                    destr(value);
                }
            }
        }
    }
}

thread_local! {
    static CURRENT_THREAD: RefCell<Option<VlcThreadHandle>> = const { RefCell::new(None) };
    static FALLBACK_THREAD_ID: u64 = NEXT_THREAD_ID.fetch_add(1, Ordering::Relaxed);
    static THREADVAR_TABLE: RefCell<ThreadVarTable> = RefCell::new(ThreadVarTable::new());
}

/// Guard that clears `CURRENT_THREAD` when `joinable_thread` returns or unwinds.
struct CurrentThreadGuard;

impl Drop for CurrentThreadGuard {
    fn drop(&mut self) {
        let _ = CURRENT_THREAD.try_with(|slot| {
            *slot.borrow_mut() = None;
        });
    }
}

/// Returns the current thread's numeric ID (`vlc_thread_id()`).
pub fn vlc_thread_id() -> u64 {
    let vlc_id = CURRENT_THREAD
        .try_with(|slot| slot.borrow().as_ref().map(|c| c.id()))
        .ok()
        .flatten();
    vlc_id.unwrap_or_else(|| FALLBACK_THREAD_ID.with(|id| *id))
}

/// Formats a fatal thread error diagnostic matching `vlc_thread_fatal_print`.
pub fn vlc_thread_fatal_format(
    action: &str,
    error: &VlcError,
    thread_id: u64,
    file: &str,
    line: u32,
    function: &str,
) -> String {
    format!(
        "LibVLC fatal error {action} ({error:?}) in thread {thread_id} at {file}:{line} in {function}\n Error message: {error}\n"
    )
}

/// Logs a fatal thread error diagnostic to stderr (`vlc_thread_fatal_print`).
pub fn vlc_thread_fatal_print(
    action: &str,
    error: &VlcError,
    function: &str,
    file: &str,
    line: u32,
) {
    let msg = vlc_thread_fatal_format(action, error, vlc_thread_id(), file, line, function);
    eprint!("{msg}");
}

/// Initializes platform threading subsystem (`vlc_threads_setup`).
/// No-op on Android backend, matching upstream `src/android/thread.c`.
pub fn vlc_threads_setup() {}

/// Entry wrapper for `vlc_clone`, setting thread-local `CURRENT_THREAD` and catching
/// `VlcThreadCanceled` unwinds cleanly without hijacking user return values.
fn joinable_thread<F, T>(control: VlcThreadHandle, entry: F) -> VlcThreadOutcome<T>
where
    F: FnOnce() -> T,
{
    CURRENT_THREAD.with(|slot| {
        *slot.borrow_mut() = Some(control);
    });
    let _guard = CurrentThreadGuard;

    match panic::catch_unwind(AssertUnwindSafe(entry)) {
        Ok(result) => VlcThreadOutcome::Completed(result),
        Err(payload) => {
            if payload.is::<VlcThreadCanceled>() {
                VlcThreadOutcome::Canceled
            } else {
                panic::resume_unwind(payload);
            }
        }
    }
}

/// Spawns a joinable VLC thread with cancellation support (`vlc_clone_attr` / `vlc_clone`).
pub fn vlc_clone<F, T>(entry: F) -> VlcResult<VlcThread<T>>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    let control = Arc::new(VlcThreadControl::new());
    let worker_control = Arc::clone(&control);

    let handle = thread::Builder::new()
        .spawn(move || joinable_thread(worker_control, entry))
        .map_err(|e| VlcError::Io(format!("vlc_clone failed: {e}")))?;

    Ok(VlcThread {
        handle: Some(handle),
        control,
    })
}

/// Joins a `VlcThread<T>` and releases its handle (`vlc_join`).
pub fn vlc_join<T>(mut thread: VlcThread<T>) -> VlcResult<VlcThreadOutcome<T>> {
    let Some(handle) = thread.handle.take() else {
        return Err(VlcError::InvalidArg("thread already joined".to_owned()));
    };
    handle.join().map_err(|payload| {
        let detail = if let Some(s) = payload.downcast_ref::<&str>() {
            (*s).to_owned()
        } else if let Some(s) = payload.downcast_ref::<String>() {
            s.clone()
        } else {
            "unknown thread panic".to_owned()
        };
        VlcError::Generic(format!("vlc_join panicked: {detail}"))
    })
}

/// Requests asynchronous cancellation of the target thread (`vlc_cancel`).
pub fn vlc_cancel<T>(thread: &VlcThread<T>) {
    thread.control.cancel();
}

/// Requests asynchronous cancellation via a `VlcThreadHandle`.
pub fn vlc_cancel_handle(handle: &VlcThreadHandle) {
    handle.cancel();
}

/// Disables cancellation on the calling VLC thread and returns the previous state (`vlc_savecancel`).
/// Threads not created by `vlc_clone` return `true` (cannot be cancelled), matching upstream C.
pub fn vlc_savecancel() -> bool {
    CURRENT_THREAD
        .try_with(|slot| {
            let borrow = slot.borrow();
            match borrow.as_ref() {
                None => true,
                Some(ctrl) => ctrl.killable.swap(false, Ordering::AcqRel),
            }
        })
        .unwrap_or(true)
}

/// Restores cancellation state previously returned by `vlc_savecancel` (`vlc_restorecancel`).
pub fn vlc_restorecancel(state: bool) {
    let _ = CURRENT_THREAD.try_with(|slot| {
        if let Some(ctrl) = slot.borrow().as_ref() {
            ctrl.killable.store(state, Ordering::Release);
        }
    });
}

/// Returns `true` if the current thread is a killable VLC thread with a pending cancellation.
pub fn vlc_is_canceled() -> bool {
    CURRENT_THREAD
        .try_with(|slot| {
            slot.borrow()
                .as_ref()
                .is_some_and(|ctrl| ctrl.is_killable() && ctrl.is_killed())
        })
        .unwrap_or(false)
}

/// Cancellation point (`vlc_testcancel`).
/// If called inside a killable VLC thread that has been cancelled, unwinds to `joinable_thread`
/// and resolves `vlc_join` with `VlcThreadOutcome::Canceled`.
pub fn vlc_testcancel() {
    if vlc_is_canceled() {
        panic::panic_any(VlcThreadCanceled);
    }
}

/// Typed thread-local variable handle (`vlc_threadvar_t`).
pub struct VlcThreadVar<T: Send + 'static> {
    key: u64,
    _marker: std::marker::PhantomData<fn() -> T>,
}

impl<T: Send + 'static> Copy for VlcThreadVar<T> {}

impl<T: Send + 'static> Clone for VlcThreadVar<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Send + 'static> std::fmt::Debug for VlcThreadVar<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcThreadVar")
            .field("key", &self.key)
            .finish()
    }
}

/// Creates a thread-local storage key with an optional thread-exit destructor (`vlc_threadvar_create`).
pub fn vlc_threadvar_create<T: Send + 'static>(
    destructor: Option<Arc<dyn Fn(T) + Send + Sync>>,
) -> VlcThreadVar<T> {
    let key = NEXT_THREADVAR_KEY.fetch_add(1, Ordering::Relaxed);
    let erased: Option<ErasedDestructor> = destructor.map(|d| {
        Arc::new(move |boxed: Box<dyn Any + Send>| {
            if let Ok(val) = boxed.downcast::<T>() {
                d(*val);
            }
        }) as ErasedDestructor
    });

    let mut reg = threadvar_registry()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    reg.insert(key, erased);

    VlcThreadVar {
        key,
        _marker: std::marker::PhantomData,
    }
}

/// Deletes a thread-local storage key (`vlc_threadvar_delete`), preventing future destructor calls.
pub fn vlc_threadvar_delete<T: Send + 'static>(var: VlcThreadVar<T>) {
    {
        let mut reg = threadvar_registry()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        reg.remove(&var.key);
    }
    let _ = THREADVAR_TABLE.try_with(|table| {
        table.borrow_mut().entries.remove(&var.key);
    });
}

/// Sets the calling thread's value for a `VlcThreadVar` (`vlc_threadvar_set`).
pub fn vlc_threadvar_set<T: Send + 'static>(var: &VlcThreadVar<T>, value: T) -> VlcResult<()> {
    let exists = threadvar_registry()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .contains_key(&var.key);
    if !exists {
        return Err(VlcError::InvalidArg("deleted threadvar key".to_owned()));
    }

    THREADVAR_TABLE.with(|table| {
        table.borrow_mut().entries.insert(var.key, Box::new(value));
    });
    Ok(())
}

/// Gets a cloned copy of the calling thread's value for `var` (`vlc_threadvar_get`).
pub fn vlc_threadvar_get<T: Clone + Send + 'static>(var: &VlcThreadVar<T>) -> Option<T> {
    vlc_threadvar_with(var, |opt| opt.cloned())
}

/// Borrows the calling thread's value for `var` without requiring `Clone`.
pub fn vlc_threadvar_with<T: Send + 'static, R>(
    var: &VlcThreadVar<T>,
    f: impl FnOnce(Option<&T>) -> R,
) -> R {
    THREADVAR_TABLE.with(|table| {
        let borrow = table.borrow();
        let val = borrow
            .entries
            .get(&var.key)
            .and_then(|boxed| boxed.downcast_ref::<T>());
        f(val)
    })
}

/// Returns the current monotonic timestamp in VLC ticks (`vlc_tick_now`).
pub fn vlc_tick_now() -> VlcTick {
    let epoch = MONOTONIC_EPOCH.get_or_init(Instant::now);
    let elapsed_us = epoch.elapsed().as_micros();
    let clamped = elapsed_us.min((i64::MAX - VLC_TICK_0) as u128) as i64;
    VLC_TICK_0.saturating_add(clamped)
}

/// Waits until monotonic `deadline` (`vlc_tick_wait`).
/// If called from a killable VLC thread, acts as a cancellation point and wakes promptly
/// when `vlc_cancel` is invoked.
pub fn vlc_tick_wait(deadline: VlcTick) {
    let ctrl = CURRENT_THREAD
        .try_with(|slot| slot.borrow().clone())
        .ok()
        .flatten();

    if let Some(ctrl) = ctrl {
        if ctrl.is_killable() {
            loop {
                vlc_testcancel();
                let now = vlc_tick_now();
                let remaining = deadline.saturating_sub(now);
                if remaining <= 0 {
                    break;
                }
                let guard = ctrl.wake_lock.lock().unwrap_or_else(|e| e.into_inner());
                if ctrl.is_killed() {
                    drop(guard);
                    vlc_testcancel();
                    return;
                }
                let (_guard, wait_res) = ctrl
                    .wake_cond
                    .wait_timeout(guard, Duration::from_micros(remaining as u64))
                    .unwrap_or_else(|e| e.into_inner());
                if wait_res.timed_out() && vlc_tick_now() >= deadline {
                    break;
                }
            }
            return;
        }
    }

    let prec = i64::from(vlc_clock_setup_once());
    let adjusted_deadline = deadline.saturating_sub(prec);
    let now = vlc_tick_now();
    let remaining = adjusted_deadline.saturating_sub(now);
    if remaining > 0 {
        thread::sleep(Duration::from_micros(remaining as u64));
    }
}

/// Sleeps for `delay` VLC ticks (`vlc_tick_sleep`).
pub fn vlc_tick_sleep(delay: VlcTick) {
    if delay <= 0 {
        vlc_testcancel();
        return;
    }
    vlc_tick_wait(vlc_tick_now().saturating_add(delay));
}

/// Returns the number of online logical CPUs (`vlc_GetCPUCount`).
pub fn vlc_get_cpu_count() -> u32 {
    thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(1)
}

/// C-name alias for [`vlc_get_cpu_count`].
#[allow(non_snake_case)]
pub fn vlc_GetCPUCount() -> u32 {
    vlc_get_cpu_count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn timespec_roundtrip_and_negative_ticks() {
        let pos = vlc_tick_from_ms(1_250) + 7;
        let ts = vlc_tick_to_timespec(pos);
        assert_eq!(ts, VlcTimespec { tv_sec: 1, tv_nsec: 250_007_000 });
        assert_eq!(vlc_tick_from_timespec(ts), pos);

        let neg = -1_500_000 - 250;
        let neg_ts = vlc_tick_to_timespec(neg);
        assert_eq!(neg_ts, VlcTimespec { tv_sec: -2, tv_nsec: 499_750_000 });
        assert_eq!(vlc_tick_from_timespec(neg_ts), neg);
    }

    #[test]
    fn monotonic_clock_and_cpu_count() {
        let t1 = vlc_tick_now();
        assert!(t1 >= VLC_TICK_0);
        vlc_tick_wait(t1); // Already elapsed deadline returns immediately.
        let t2 = vlc_tick_now();
        assert!(t2 >= t1);
        assert!(vlc_clock_prec() >= 1);
        assert!(vlc_get_cpu_count() >= 1);
        assert_eq!(vlc_GetCPUCount(), vlc_get_cpu_count());
    }

    #[test]
    fn clone_join_and_save_restore_cancel() {
        // Non-VLC thread save/restore is safe and returns true.
        assert!(vlc_savecancel());
        vlc_restorecancel(false);
        vlc_testcancel(); // Must not cancel non-VLC thread.

        let th = vlc_clone(|| {
            let prev = vlc_savecancel();
            assert!(prev);
            vlc_testcancel();
            vlc_restorecancel(prev);
            42_i32
        })
        .expect("vlc_clone should succeed");

        let outcome = vlc_join(th).expect("vlc_join should succeed");
        assert_eq!(outcome, VlcThreadOutcome::Completed(42));
    }

    #[test]
    fn cancel_wakes_and_terminates_killable_thread() {
        let ready = Arc::new((Mutex::new(false), Condvar::new()));
        let ready_worker = Arc::clone(&ready);

        let th = vlc_clone(move || {
            {
                let (lock, cvar) = &*ready_worker;
                let mut started = lock.lock().unwrap();
                *started = true;
                cvar.notify_one();
            }
            // Wait up to 2s; cancellation wakes this immediately.
            vlc_tick_wait(vlc_tick_now() + vlc_tick_from_sec(2));
            99_u32
        })
        .expect("vlc_clone should succeed");

        {
            let (lock, cvar) = &*ready;
            let mut started = lock.lock().unwrap();
            while !*started {
                let (g, res) = cvar.wait_timeout(started, Duration::from_millis(500)).unwrap();
                started = g;
                assert!(!res.timed_out(), "worker failed to start");
            }
        }

        vlc_cancel(&th);
        let outcome = vlc_join(th).expect("vlc_join should succeed");
        assert_eq!(outcome, VlcThreadOutcome::Canceled);
    }

    #[test]
    fn threadvar_set_get_and_exit_destructor() {
        let destroyed = Arc::new(AtomicUsize::new(0));
        let destroyed_cb = Arc::clone(&destroyed);
        let key = vlc_threadvar_create::<usize>(Some(Arc::new(move |val| {
            destroyed_cb.fetch_add(val, Ordering::SeqCst);
        })));

        // Store on a worker thread so ThreadVarTable::drop runs on thread exit.
        vlc_threadvar_set(&key, 10).expect("set on main test thread");
        assert_eq!(vlc_threadvar_get(&key), Some(10));

        let th = vlc_clone(move || {
            vlc_threadvar_set(&key, 7).expect("set on worker thread");
            assert_eq!(vlc_threadvar_get(&key), Some(7));
        })
        .expect("spawn worker");
        assert_eq!(vlc_join(th).unwrap(), VlcThreadOutcome::Completed(()));
        assert_eq!(destroyed.load(Ordering::SeqCst), 7);

        vlc_threadvar_delete(key);
    }
}
