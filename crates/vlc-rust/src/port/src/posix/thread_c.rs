//! Pure-Rust port of `videolan/vlc` `src/posix/thread.c`.
//!
//! Original C header & provenance:
//!   `thread.c : pthread back-end for LibVLC`
//!   Copyright (C) 1999-2009 VLC authors and VideoLAN
//!   Authors: Jean-Marc Dressler, Samuel Hocevar, Gildas Bazin,
//!            Clément Sténac, Rémi Denis-Courmont
//!   License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!            / GPL-2.0-or-later.
//!
//! Provides safe, pure-Rust equivalents of the POSIX threading, thread-local
//! storage, cooperative cancellation, monotonic tick clock/sleep, trace, and
//! CPU-count primitives defined in `src/posix/thread.c`.

use std::any::Any;
use std::backtrace::{Backtrace, BacktraceStatus};
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write;
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Once, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Default thread stack size matching `#define VLC_STACKSIZE (128 * sizeof(void *) * 1024)`.
pub const VLC_STACKSIZE: usize = 128 * std::mem::size_of::<usize>() * 1024;

/// Maximum bounded clock precision fallback in microseconds when estimating
/// monotonic clock resolution without POSIX `clock_getres`.
const MAX_CLOCK_PREC_US: u32 = 1_000;

static VLC_CLOCK_ONCE: Once = Once::new();
static VLC_CLOCK_PREC: AtomicU32 = AtomicU32::new(0);
static MONOTONIC_ORIGIN: OnceLock<Instant> = OnceLock::new();
static NEXT_THREAD_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_TLS_KEY_ID: AtomicU64 = AtomicU64::new(1);

/// Internal marker payload used to unwind a thread cleanly at `vlc_testcancel()`.
#[derive(Debug)]
struct VlcCancelUnwind;

/// Computes rounded microsecond clock precision from a nanosecond resolution
/// matching `(res.tv_nsec + 500) / 1000`.
pub const fn clock_prec_from_nsec(tv_nsec: u64) -> u32 {
    let us = tv_nsec.saturating_add(500) / 1_000;
    if us > u32::MAX as u64 {
        u32::MAX
    } else {
        us as u32
    }
}

/// One-time monotonic clock precision setup matching `vlc_clock_setup_once`.
pub fn vlc_clock_setup_once() {
    VLC_CLOCK_ONCE.call_once(|| {
        let mut min_delta_ns: Option<u128> = None;
        let t0 = Instant::now();
        for _ in 0..256 {
            let t1 = Instant::now();
            if t1 > t0 {
                min_delta_ns = Some(t1.duration_since(t0).as_nanos());
                break;
            }
        }
        let prec = match min_delta_ns {
            Some(ns) => clock_prec_from_nsec(ns.min(u64::MAX as u128) as u64).min(MAX_CLOCK_PREC_US),
            None => 0,
        };
        VLC_CLOCK_PREC.store(prec, Ordering::Relaxed);
    });
}

/// Returns the cached monotonic clock precision in microseconds (`vlc_clock_prec`).
pub fn vlc_clock_precision_us() -> u32 {
    vlc_clock_setup_once();
    VLC_CLOCK_PREC.load(Ordering::Relaxed)
}

/// Formats a trace location line matching `vlc_trace`.
pub fn vlc_format_trace(fn_name: &str, file: &str, line: u32) -> String {
    format!("at {file}:{line} in {fn_name}")
}

/// Prints a backtrace to standard error for debugging purposes (`vlc_trace`).
pub fn vlc_trace(fn_name: &str, file: &str, line: u32) {
    let mut stderr = std::io::stderr().lock();
    let _ = writeln!(stderr, "{}", vlc_format_trace(fn_name, file, line));
    let bt = Backtrace::capture();
    if bt.status() == BacktraceStatus::Captured {
        let _ = writeln!(stderr, "{bt}");
    }
    let _ = stderr.flush();
}

/// Formats a fatal threading diagnostic matching `vlc_thread_fatal`.
pub fn vlc_format_thread_fatal(
    action: &str,
    error: i32,
    function: &str,
    file: &str,
    line: u32,
) -> String {
    format!(
        "LibVLC fatal error {action} ({error}) in thread {} {}",
        vlc_thread_id(),
        vlc_format_trace(function, file, line)
    )
}

/// Reports a fatal error from the threading layer and aborts/panics (`vlc_thread_fatal`).
pub fn vlc_thread_fatal(
    action: &str,
    error: i32,
    function: &str,
    file: &str,
    line: u32,
) -> ! {
    let canc = vlc_savecancel();
    let msg = vlc_format_thread_fatal(action, error, function, file, line);
    {
        let mut stderr = std::io::stderr().lock();
        let _ = writeln!(stderr, "{msg}");
        let _ = stderr.flush();
    }
    vlc_trace(function, file, line);
    let _ = vlc_restorecancel(canc);
    panic!("{msg}");
}

/// Checked helper corresponding to `VLC_THREAD_ASSERT(action)` returning `VlcResult<()>`.
pub fn vlc_thread_assert(
    action: &str,
    val: i32,
    function: &str,
    file: &str,
    line: u32,
) -> VlcResult<()> {
    if val == 0 {
        Ok(())
    } else {
        Err(VlcError::Generic(vlc_format_thread_fatal(
            action, val, function, file, line,
        )))
    }
}

/// Destructor callback invoked when a thread exits while holding a TLS slot value.
pub type VlcThreadVarDestructor = Arc<dyn Fn(Arc<dyn Any + Send + Sync>) + Send + Sync>;

/// Thread-local storage key handle (`vlc_threadvar_t`).
#[derive(Clone)]
pub struct VlcThreadVar {
    id: u64,
    alive: Arc<AtomicBool>,
    destructor: Option<VlcThreadVarDestructor>,
}

impl std::fmt::Debug for VlcThreadVar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcThreadVar")
            .field("id", &self.id)
            .field("alive", &self.alive.load(Ordering::Relaxed))
            .field("has_destructor", &self.destructor.is_some())
            .finish()
    }
}

impl VlcThreadVar {
    /// Returns `true` if this key has not been deleted via `vlc_threadvar_delete`.
    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }

    /// Returns the numeric key identifier.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Typed convenience wrapper around `vlc_threadvar_set`.
    pub fn set_typed<T: Send + Sync + 'static>(&self, value: T) -> VlcResult<()> {
        vlc_threadvar_set(self, Arc::new(value))
    }

    /// Typed convenience wrapper around `vlc_threadvar_get`.
    pub fn get_typed<T: Send + Sync + 'static>(&self) -> Option<Arc<T>> {
        vlc_threadvar_get(self).and_then(|v| Arc::downcast::<T>(v).ok())
    }
}

struct TlsSlot {
    value: Arc<dyn Any + Send + Sync>,
    alive: Arc<AtomicBool>,
    destructor: Option<VlcThreadVarDestructor>,
}

struct TlsMap(RefCell<HashMap<u64, TlsSlot>>);

impl Default for TlsMap {
    fn default() -> Self {
        Self(RefCell::new(HashMap::new()))
    }
}

impl Drop for TlsMap {
    fn drop(&mut self) {
        let entries: Vec<TlsSlot> = self.0.get_mut().drain().map(|(_, v)| v).collect();
        for slot in entries {
            if slot.alive.load(Ordering::Acquire) {
                if let Some(destr) = slot.destructor {
                    destr(slot.value);
                }
            }
        }
    }
}

/// Cancellation state (`PTHREAD_CANCEL_ENABLE` / `PTHREAD_CANCEL_DISABLE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcCancelState {
    #[default]
    Enabled,
    Disabled,
}

struct ThreadContext {
    id: u64,
    name: Option<String>,
    cancel_state: VlcCancelState,
    cancel_pending: Arc<AtomicBool>,
}

impl ThreadContext {
    fn new_current() -> Self {
        Self {
            id: NEXT_THREAD_ID.fetch_add(1, Ordering::Relaxed),
            name: thread::current().name().map(str::to_owned),
            cancel_state: VlcCancelState::Enabled,
            cancel_pending: Arc::new(AtomicBool::new(false)),
        }
    }
}

thread_local! {
    static TLS_SLOTS: TlsMap = TlsMap::default();
    static THREAD_CTX: RefCell<ThreadContext> = RefCell::new(ThreadContext::new_current());
}

/// Allocates a thread-specific data key (`vlc_threadvar_create`).
pub fn vlc_threadvar_create(destr: Option<VlcThreadVarDestructor>) -> VlcResult<VlcThreadVar> {
    let id = NEXT_TLS_KEY_ID.fetch_add(1, Ordering::Relaxed);
    Ok(VlcThreadVar {
        id,
        alive: Arc::new(AtomicBool::new(true)),
        destructor: destr,
    })
}

/// Deletes a thread-specific data key (`vlc_threadvar_delete`).
pub fn vlc_threadvar_delete(tls: &mut VlcThreadVar) {
    tls.alive.store(false, Ordering::Release);
    let id = tls.id;
    let _ = TLS_SLOTS.try_with(|map| {
        map.0.borrow_mut().remove(&id);
    });
}

/// Stores a thread-local value for the given key (`vlc_threadvar_set`).
pub fn vlc_threadvar_set(key: &VlcThreadVar, value: Arc<dyn Any + Send + Sync>) -> VlcResult<()> {
    if !key.is_alive() {
        return Err(VlcError::InvalidArg("threadvar key has been deleted".into()));
    }
    let id = key.id;
    let slot = TlsSlot {
        value,
        alive: Arc::clone(&key.alive),
        destructor: key.destructor.clone(),
    };
    TLS_SLOTS
        .try_with(|map| {
            map.0.borrow_mut().insert(id, slot);
        })
        .map_err(|_| VlcError::Generic("TLS storage unavailable during thread teardown".into()))
}

/// Retrieves the thread-local value associated with `key` (`vlc_threadvar_get`).
pub fn vlc_threadvar_get(key: &VlcThreadVar) -> Option<Arc<dyn Any + Send + Sync>> {
    if !key.is_alive() {
        return None;
    }
    let id = key.id;
    TLS_SLOTS
        .try_with(|map| {
            let borrowed = map.0.borrow();
            borrowed
                .get(&id)
                .filter(|slot| slot.alive.load(Ordering::Acquire))
                .map(|slot| Arc::clone(&slot.value))
        })
        .ok()
        .flatten()
}

/// Global threading subsystem initialization hook (`vlc_threads_setup`).
///
/// On POSIX this is a no-op since pthreads requires no process-wide setup.
pub fn vlc_threads_setup() {}

/// Thread creation attributes (`pthread_attr_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcThreadAttr {
    pub stack_size: usize,
    pub name: Option<String>,
}

impl Default for VlcThreadAttr {
    fn default() -> Self {
        Self {
            stack_size: VLC_STACKSIZE,
            name: None,
        }
    }
}

impl VlcThreadAttr {
    /// Creates default thread attributes with `VLC_STACKSIZE`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the requested thread stack size in bytes.
    pub fn with_stack_size(mut self, stack_size: usize) -> Self {
        self.stack_size = stack_size;
        self
    }

    /// Sets the optional OS/diagnostic thread name.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
}

/// Outcome returned when joining a `VlcThread<T>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcThreadExit<T> {
    Completed(T),
    Cancelled,
}

impl<T> VlcThreadExit<T> {
    /// Returns `true` if the thread terminated due to `vlc_cancel` / `vlc_testcancel`.
    pub fn is_cancelled(&self) -> bool {
        matches!(self, Self::Cancelled)
    }

    /// Extracts the return value if the thread completed normally.
    pub fn into_option(self) -> Option<T> {
        match self {
            Self::Completed(v) => Some(v),
            Self::Cancelled => None,
        }
    }
}

/// Handle to a spawned VLC thread (`vlc_thread_t`).
#[derive(Debug)]
pub struct VlcThread<T = ()> {
    handle: JoinHandle<VlcThreadExit<T>>,
    cancel_pending: Arc<AtomicBool>,
    id: u64,
}

impl<T> VlcThread<T> {
    /// Returns the assigned VLC thread identifier for the spawned thread.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Requests cancellation of this thread (`vlc_cancel`).
    pub fn cancel(&self) {
        self.cancel_pending.store(true, Ordering::Release);
    }

    /// Joins the thread and returns its exit outcome (`vlc_join`).
    pub fn join(self) -> VlcResult<VlcThreadExit<T>> {
        self.handle
            .join()
            .map_err(|_| VlcError::Generic("joined thread panicked".into()))
    }
}

/// Creates and starts a new thread with explicit `VlcThreadAttr` (`vlc_clone_attr`).
///
/// Matches the POSIX behavior of configuring `VLC_STACKSIZE` (default 1 MiB on
/// 64-bit, 512 KiB on 32-bit) and installing per-thread cancellation state.
pub fn vlc_clone_attr<F, T>(attr: &VlcThreadAttr, entry: F) -> VlcResult<VlcThread<T>>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    let id = NEXT_THREAD_ID.fetch_add(1, Ordering::Relaxed);
    let cancel_pending = Arc::new(AtomicBool::new(false));
    let cancel_for_child = Arc::clone(&cancel_pending);
    let thread_name = attr.name.clone();

    let mut builder = thread::Builder::new();
    if attr.stack_size > 0 {
        builder = builder.stack_size(attr.stack_size);
    }
    if let Some(ref name) = thread_name {
        builder = builder.name(name.clone());
    }

    let handle = builder
        .spawn(move || {
            THREAD_CTX.with(|ctx| {
                let mut ctx = ctx.borrow_mut();
                ctx.id = id;
                ctx.name = thread_name;
                ctx.cancel_state = VlcCancelState::Enabled;
                ctx.cancel_pending = cancel_for_child;
            });

            match panic::catch_unwind(AssertUnwindSafe(entry)) {
                Ok(val) => VlcThreadExit::Completed(val),
                Err(payload) => {
                    if payload.is::<VlcCancelUnwind>() {
                        VlcThreadExit::Cancelled
                    } else {
                        panic::resume_unwind(payload);
                    }
                }
            }
        })
        .map_err(|e| VlcError::Io(format!("failed to spawn thread: {e}")))?;

    Ok(VlcThread {
        handle,
        cancel_pending,
        id,
    })
}

/// Creates and starts a new thread with default `VlcThreadAttr` (`vlc_clone`).
pub fn vlc_clone<F, T>(entry: F) -> VlcResult<VlcThread<T>>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    vlc_clone_attr(&VlcThreadAttr::default(), entry)
}

/// Waits for `th` to terminate and returns its exit status (`vlc_join`).
pub fn vlc_join<T>(th: VlcThread<T>) -> VlcResult<VlcThreadExit<T>> {
    th.join()
}

/// Returns a unique numeric identifier for the calling thread (`vlc_thread_id`).
pub fn vlc_thread_id() -> u64 {
    THREAD_CTX
        .try_with(|ctx| ctx.borrow().id)
        .unwrap_or(0)
}

/// Sets the calling thread's diagnostic name (`vlc_thread_set_name`).
pub fn vlc_thread_set_name(name: &str) {
    let _ = THREAD_CTX.try_with(|ctx| {
        ctx.borrow_mut().name = Some(name.to_owned());
    });
}

/// Returns the calling thread's diagnostic name if set.
pub fn vlc_thread_name() -> Option<String> {
    THREAD_CTX
        .try_with(|ctx| ctx.borrow().name.clone())
        .ok()
        .flatten()
}

/// Requests cancellation of the target thread (`vlc_cancel`).
pub fn vlc_cancel<T>(th: &VlcThread<T>) {
    th.cancel();
}

/// Disables cancellation for the calling thread and returns its previous state
/// (`vlc_savecancel`).
pub fn vlc_savecancel() -> VlcCancelState {
    THREAD_CTX
        .try_with(|ctx| {
            let mut ctx = ctx.borrow_mut();
            let prev = ctx.cancel_state;
            ctx.cancel_state = VlcCancelState::Disabled;
            prev
        })
        .unwrap_or(VlcCancelState::Disabled)
}

/// Restores a previously saved cancellation state (`vlc_restorecancel`).
///
/// Mirrors the debug assertion in `thread.c`: restoring cancellation while it
/// is not currently disabled returns `Err(VlcError::InvalidArg(...))`.
pub fn vlc_restorecancel(state: VlcCancelState) -> VlcResult<()> {
    THREAD_CTX
        .try_with(|ctx| {
            let mut ctx = ctx.borrow_mut();
            let old = ctx.cancel_state;
            ctx.cancel_state = state;
            if old != VlcCancelState::Disabled {
                Err(VlcError::InvalidArg(
                    "restoring cancellation while not disabled".into(),
                ))
            } else {
                Ok(())
            }
        })
        .unwrap_or(Ok(()))
}

/// Returns `true` if cancellation is currently enabled and pending for this thread.
pub fn vlc_is_cancel_pending() -> bool {
    THREAD_CTX
        .try_with(|ctx| {
            let ctx = ctx.borrow();
            ctx.cancel_state == VlcCancelState::Enabled
                && ctx.cancel_pending.load(Ordering::Acquire)
        })
        .unwrap_or(false)
}

/// Cooperative cancellation point (`vlc_testcancel`).
///
/// If cancellation is enabled and pending for the calling thread, unwinds the
/// thread cleanly so `vlc_join` observes `VlcThreadExit::Cancelled`.
pub fn vlc_testcancel() {
    if vlc_is_cancel_pending() {
        panic::panic_any(VlcCancelUnwind);
    }
}

/// Converts a `Duration` into `VlcTick` microseconds.
pub fn vlc_tick_from_duration(d: Duration) -> VlcTick {
    d.as_micros().min(i64::MAX as u128) as VlcTick
}

/// Splits a `VlcTick` value into `(tv_sec, tv_nsec)` matching `vlc_tick_to_timespec`.
pub const fn vlc_tick_to_timespec_parts(tick: VlcTick) -> (i64, i64) {
    let sec = tick.div_euclid(CLOCK_FREQ);
    let nsec = tick.rem_euclid(CLOCK_FREQ) * 1_000;
    (sec, nsec)
}

/// Reconstructs a `VlcTick` from `(tv_sec, tv_nsec)` matching `vlc_tick_from_timespec`.
pub const fn vlc_tick_from_timespec_parts(tv_sec: i64, tv_nsec: i64) -> VlcTick {
    tv_sec
        .saturating_mul(CLOCK_FREQ)
        .saturating_add(tv_nsec / 1_000)
}

/// Returns the current monotonic clock timestamp in `VlcTick` (`vlc_tick_now`).
///
/// Guaranteed `>= VLC_TICK_0` (never returns `VLC_TICK_INVALID`).
pub fn vlc_tick_now() -> VlcTick {
    let origin = MONOTONIC_ORIGIN.get_or_init(Instant::now);
    let elapsed = origin.elapsed();
    VLC_TICK_0.saturating_add(vlc_tick_from_duration(elapsed))
}

/// Sleeps until monotonic timestamp `deadline` (`vlc_tick_wait`).
///
/// Subtracts `vlc_clock_precision_us()` before waiting; if the adjusted deadline
/// has already elapsed, returns immediately without invoking the OS sleep timer.
pub fn vlc_tick_wait(deadline: VlcTick) {
    let prec = vlc_clock_precision_us() as i64;
    let adjusted_deadline = deadline.saturating_sub(prec);
    loop {
        let now = vlc_tick_now();
        if now >= adjusted_deadline {
            break;
        }
        let remaining_us = (adjusted_deadline - now) as u64;
        thread::sleep(Duration::from_micros(remaining_us));
    }
}

/// Sleeps for at least `delay` ticks (`vlc_tick_sleep`).
///
/// Non-positive delays return immediately.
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

/// Returns the number of online/available CPU cores (`vlc_GetCPUCount`).
pub fn vlc_GetCPUCount() -> u32 {
    thread::available_parallelism()
        .map(|n| n.get().min(u32::MAX as usize) as u32)
        .unwrap_or(1)
        .max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Barrier;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn constants_clock_prec_and_cpu_count() {
        assert_eq!(VLC_STACKSIZE, 128 * std::mem::size_of::<usize>() * 1024);
        assert!(VLC_STACKSIZE >= 512 * 1024);
        assert!(vlc_GetCPUCount() >= 1);

        assert_eq!(clock_prec_from_nsec(0), 0);
        assert_eq!(clock_prec_from_nsec(499), 0);
        assert_eq!(clock_prec_from_nsec(500), 1);
        assert_eq!(clock_prec_from_nsec(1_499), 1);
        assert_eq!(clock_prec_from_nsec(1_500), 2);

        for tick in [VLC_TICK_0, 1_234_567, -500_000, 0] {
            let (sec, nsec) = vlc_tick_to_timespec_parts(tick);
            assert!((0..1_000_000_000).contains(&nsec));
            assert_eq!(vlc_tick_from_timespec_parts(sec, nsec), tick);
        }
    }

    #[test]
    fn tick_now_monotonic_and_nonblocking_waits() {
        vlc_threads_setup();
        let t1 = vlc_tick_now();
        let t2 = vlc_tick_now();
        assert!(t1 >= VLC_TICK_0);
        assert!(t2 >= t1);

        // Elapsed deadlines and non-positive delays must return immediately.
        vlc_tick_wait(VLC_TICK_INVALID);
        vlc_tick_wait(t1);
        vlc_tick_sleep(0);
        vlc_tick_sleep(-1_000);
        assert!(vlc_clock_precision_us() <= MAX_CLOCK_PREC_US);
    }

    #[test]
    fn threadvar_lifecycle_and_destructor() {
        let destroyed = Arc::new(AtomicUsize::new(0));
        let destroyed_clone = Arc::clone(&destroyed);
        let mut tls = vlc_threadvar_create(Some(Arc::new(move |val| {
            let num = Arc::downcast::<usize>(val).expect("usize payload");
            destroyed_clone.fetch_add(*num, Ordering::SeqCst);
        })))
        .expect("create threadvar");

        let tls_worker = tls.clone();
        let th = vlc_clone(move || {
            assert!(vlc_threadvar_get(&tls_worker).is_none());
            tls_worker.set_typed(7usize).expect("set typed");
            let got = tls_worker.get_typed::<usize>().expect("get typed");
            *got
        })
        .expect("spawn worker");

        assert_eq!(vlc_join(th).expect("join"), VlcThreadExit::Completed(7));
        assert_eq!(destroyed.load(Ordering::SeqCst), 7);

        tls.set_typed(99usize).expect("set on main");
        assert_eq!(*tls.get_typed::<usize>().unwrap(), 99);
        vlc_threadvar_delete(&mut tls);
        assert!(!tls.is_alive());
        assert!(vlc_threadvar_get(&tls).is_none());
        assert!(tls.set_typed(1usize).is_err());
    }

    #[test]
    fn clone_join_thread_id_and_name() {
        let main_id = vlc_thread_id();
        assert_ne!(main_id, 0);

        let attr = VlcThreadAttr::new().with_name("vlc-worker-test");
        let th = vlc_clone_attr(&attr, move || {
            let child_id = vlc_thread_id();
            assert_ne!(child_id, 0);
            assert_ne!(child_id, main_id);
            assert_eq!(vlc_thread_name().as_deref(), Some("vlc-worker-test"));
            vlc_thread_set_name("vlc-renamed");
            assert_eq!(vlc_thread_name().as_deref(), Some("vlc-renamed"));
            42i32
        })
        .expect("clone_attr");

        let spawned_id = th.id();
        assert_ne!(spawned_id, main_id);
        assert_eq!(vlc_join(th).expect("join"), VlcThreadExit::Completed(42));
    }

    #[test]
    fn cooperative_cancellation_and_save_restore() {
        // Restoring when not disabled must return an error.
        assert!(vlc_restorecancel(VlcCancelState::Enabled).is_err());
        let prev = vlc_savecancel();
        assert_eq!(prev, VlcCancelState::Enabled);
        assert!(vlc_restorecancel(prev).is_ok());

        let b1 = Arc::new(Barrier::new(2));
        let b2 = Arc::new(Barrier::new(2));
        let b1_w = Arc::clone(&b1);
        let b2_w = Arc::clone(&b2);

        let th = vlc_clone(move || {
            let saved = vlc_savecancel();
            assert_eq!(saved, VlcCancelState::Enabled);
            b1_w.wait();
            b2_w.wait();

            // Cancellation was requested while disabled, so this must not unwind.
            vlc_testcancel();

            vlc_restorecancel(saved).expect("restore cancel");
            vlc_testcancel();
            999u32
        })
        .expect("spawn cancellable");

        b1.wait();
        vlc_cancel(&th);
        b2.wait();

        assert_eq!(vlc_join(th).expect("join"), VlcThreadExit::Cancelled);
    }
}
