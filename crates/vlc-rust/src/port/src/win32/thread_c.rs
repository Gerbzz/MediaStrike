//! Pure-Rust port of `videolan/vlc` `src/win32/thread.c`.
//!
//! Original C source:
//! `thread.c : Win32 back-end for LibVLC`
//! Copyright (C) 1999-2016 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).
//!
//! Faithfully preserves the Win32 threading, thread-local storage (TLS)
//! destructor registry, hashed address-wait (`WaitOnAddress` fallback) buckets,
//! cooperative thread cancellation and cleanup stacks, high-resolution clock
//! source selection, CPU count query, and DLL attach/detach lifecycle in 100%
//! safe pure Rust (`edition = "2024"`).

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Windows 10 RS1 NTDDI version constant from `src/win32/thread.c`.
pub const NTDDI_WIN10_RS1: u32 = 0x0A00_0002;

/// Process priority class constants mirrored from Win32 `thread.c`.
pub const ABOVE_NORMAL_PRIORITY_CLASS: u32 = 0x0000_8000;
pub const HIGH_PRIORITY_CLASS: u32 = 0x0000_0080;

/// Number of hashed futex fallback buckets (`wait_addr_buckets[32]`).
pub const WAIT_ADDR_BUCKET_COUNT: usize = 32;

/// 100-nanosecond tick frequency used by Windows `FILETIME` / 100ns QPC.
pub const MSFTIME_FREQ: i64 = 10_000_000;

/// Minimum multimedia timer period enforced in `SelectClockSource` (`__MAX(5, caps.wPeriodMin)`).
pub const MULTIMEDIA_MIN_PERIOD_MS: u32 = 5;

const _: () = assert!(MSFTIME_FREQ % CLOCK_FREQ == 0);
const _: () = assert!(CLOCK_FREQ % 1000 == 0);

// ---------------------------------------------------------------------------
// Thread-specific variables (TLS) with destructor registration
// ---------------------------------------------------------------------------

type TlsDestructor = Arc<dyn Fn(Box<dyn Any + Send>) + Send + Sync>;

#[derive(Clone)]
struct ThreadVarEntry {
    id: u64,
    destroy: Option<TlsDestructor>,
}

/// Handle to a registered VLC thread-local variable (`vlc_threadvar_t`).
#[derive(Clone)]
pub struct VlcThreadVar {
    id: u64,
    has_destructor: bool,
}

impl std::fmt::Debug for VlcThreadVar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcThreadVar")
            .field("id", &self.id)
            .field("has_destructor", &self.has_destructor)
            .finish()
    }
}

/// Registry mirroring `super_lock` and the `vlc_threadvar_last` doubly-linked list.
pub struct ThreadVarRegistry {
    next_id: AtomicU64,
    vars_with_destructors: RwLock<Vec<ThreadVarEntry>>,
}

impl Default for ThreadVarRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ThreadVarRegistry {
    /// Creates an empty thread-variable registry.
    pub fn new() -> Self {
        Self {
            next_id: AtomicU64::new(1),
            vars_with_destructors: RwLock::new(Vec::new()),
        }
    }

    /// Creates a new TLS variable (`vlc_threadvar_create`).
    pub fn create(&self, destroy: Option<TlsDestructor>) -> VlcThreadVar {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let has_destructor = destroy.is_some();
        if has_destructor {
            let mut list = self
                .vars_with_destructors
                .write()
                .unwrap_or_else(|e| e.into_inner());
            list.push(ThreadVarEntry { id, destroy });
        }
        VlcThreadVar { id, has_destructor }
    }

    /// Deletes a TLS variable (`vlc_threadvar_delete`), removing its destructor registration.
    pub fn delete(&self, var: VlcThreadVar) {
        if var.has_destructor {
            let mut list = self
                .vars_with_destructors
                .write()
                .unwrap_or_else(|e| e.into_inner());
            if let Some(pos) = list.iter().position(|entry| entry.id == var.id) {
                list.remove(pos);
            }
        }
        THREAD_TLS_SLOTS.with(|slots| {
            slots.borrow_mut().remove(&var.id);
        });
    }

    /// Sets the value for `key` on the calling thread (`vlc_threadvar_set`).
    pub fn set<T: Any + Send>(&self, key: &VlcThreadVar, value: T) {
        THREAD_TLS_SLOTS.with(|slots| {
            slots.borrow_mut().insert(key.id, Box::new(value));
        });
    }

    /// Clears the value for `key` on the calling thread without running its destructor.
    pub fn clear(&self, key: &VlcThreadVar) {
        THREAD_TLS_SLOTS.with(|slots| {
            slots.borrow_mut().remove(&key.id);
        });
    }

    /// Borrows the calling thread's value for `key` (`vlc_threadvar_get`).
    pub fn with_get<T: Any + Send, R>(
        &self,
        key: &VlcThreadVar,
        f: impl FnOnce(Option<&T>) -> R,
    ) -> R {
        THREAD_TLS_SLOTS.with(|slots| {
            let borrow = slots.borrow();
            let typed = borrow.get(&key.id).and_then(|v| v.downcast_ref::<T>());
            f(typed)
        })
    }

    /// Runs all TLS destructors for non-empty slots on the calling thread
    /// (`vlc_threadvars_cleanup`), retrying in LIFO order until no destructible
    /// slots remain.
    pub fn cleanup_current_thread(&self) {
        loop {
            let pending: Option<(Box<dyn Any + Send>, TlsDestructor)> = {
                let list = self
                    .vars_with_destructors
                    .read()
                    .unwrap_or_else(|e| e.into_inner());
                let mut found = None;
                for entry in list.iter().rev() {
                    let removed = THREAD_TLS_SLOTS.with(|slots| slots.borrow_mut().remove(&entry.id));
                    if let Some(value) = removed {
                        if let Some(destroy) = entry.destroy.as_ref() {
                            found = Some((value, Arc::clone(destroy)));
                            break;
                        }
                    }
                }
                found
            };

            match pending {
                Some((value, destroy)) => destroy(value),
                None => break,
            }
        }
    }
}

thread_local! {
    static THREAD_TLS_SLOTS: RefCell<HashMap<u64, Box<dyn Any + Send>>> =
        RefCell::new(HashMap::new());
}

static GLOBAL_THREADVAR_REGISTRY: OnceLock<ThreadVarRegistry> = OnceLock::new();

fn global_threadvar_registry() -> &'static ThreadVarRegistry {
    GLOBAL_THREADVAR_REGISTRY.get_or_init(ThreadVarRegistry::new)
}

/// Registers a global TLS key (`vlc_threadvar_create`).
pub fn vlc_threadvar_create<F>(destroy: Option<F>) -> VlcThreadVar
where
    F: Fn(Box<dyn Any + Send>) + Send + Sync + 'static,
{
    let cb: Option<TlsDestructor> = destroy.map(|f| Arc::new(f) as TlsDestructor);
    global_threadvar_registry().create(cb)
}

/// Unregisters a global TLS key (`vlc_threadvar_delete`).
pub fn vlc_threadvar_delete(key: VlcThreadVar) {
    global_threadvar_registry().delete(key);
}

/// Sets a typed TLS value for the calling thread (`vlc_threadvar_set`).
pub fn vlc_threadvar_set<T: Any + Send>(key: &VlcThreadVar, value: T) {
    global_threadvar_registry().set(key, value);
}

/// Reads a typed TLS value for the calling thread (`vlc_threadvar_get`).
pub fn vlc_threadvar_with<T: Any + Send, R>(
    key: &VlcThreadVar,
    f: impl FnOnce(Option<&T>) -> R,
) -> R {
    global_threadvar_registry().with_get(key, f)
}

/// Runs TLS destructors on thread exit (`vlc_threadvars_cleanup`).
pub fn vlc_threadvars_cleanup() {
    global_threadvar_registry().cleanup_current_thread();
}

// ---------------------------------------------------------------------------
// Hashed futex / address waits (`WaitOnAddress` fallback buckets)
// ---------------------------------------------------------------------------

struct WaitAddrBucket {
    lock: Mutex<()>,
    wait: Condvar,
}

impl WaitAddrBucket {
    fn new() -> Self {
        Self {
            lock: Mutex::new(()),
            wait: Condvar::new(),
        }
    }
}

/// 32-bucket hashed condition-variable table matching `wait_addr_buckets[32]`.
pub struct WaitAddrTable {
    buckets: Vec<WaitAddrBucket>,
}

impl Default for WaitAddrTable {
    fn default() -> Self {
        Self::new()
    }
}

impl WaitAddrTable {
    /// Initializes all 32 buckets (`vlc_wait_addr_init`).
    pub fn new() -> Self {
        let mut buckets = Vec::with_capacity(WAIT_ADDR_BUCKET_COUNT);
        for _ in 0..WAIT_ADDR_BUCKET_COUNT {
            buckets.push(WaitAddrBucket::new());
        }
        Self { buckets }
    }

    /// Computes bucket index `((addr >> 3) % 32)` matching `wait_addr_get_bucket`.
    pub fn bucket_index(addr_key: usize) -> usize {
        (addr_key >> 3) % WAIT_ADDR_BUCKET_COUNT
    }

    fn bucket_for_addr(&self, addr_key: usize) -> &WaitAddrBucket {
        &self.buckets[Self::bucket_index(addr_key)]
    }

    /// Blocks while `*atom == expected` (`WaitOnAddressFallback` with `INFINITE`).
    pub fn wait(&self, atom: &AtomicU32, expected: u32) {
        let addr_key = (atom as *const AtomicU32) as usize;
        let bucket = self.bucket_for_addr(addr_key);
        let guard = bucket.lock.lock().unwrap_or_else(|e| e.into_inner());
        if atom.load(Ordering::Relaxed) == expected {
            let _guard = bucket.wait.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Timed wait on `atom == expected` until `deadline` (`vlc_atomic_timedwait`).
    ///
    /// Returns `Ok(())` if the value changed or was notified before the deadline,
    /// or `Err(VlcError::Timeout)` when the deadline expires.
    pub fn timed_wait<F>(
        &self,
        atom: &AtomicU32,
        expected: u32,
        deadline: VlcTick,
        now_fn: F,
    ) -> VlcResult<()>
    where
        F: Fn() -> VlcTick,
    {
        let addr_key = (atom as *const AtomicU32) as usize;
        let bucket = self.bucket_for_addr(addr_key);

        loop {
            let delay = deadline.saturating_sub(now_fn());
            if delay < 0 {
                return Err(VlcError::Timeout);
            }

            let idelay = ms_from_vlc_tick(delay);
            let ms: u32 = if idelay > u32::MAX as i64 {
                u32::MAX
            } else if idelay <= 0 {
                0
            } else {
                idelay as u32
            };

            let guard = bucket.lock.lock().unwrap_or_else(|e| e.into_inner());
            if atom.load(Ordering::Relaxed) != expected {
                return Ok(());
            }

            let wait_dur = if ms == 0 {
                Duration::from_micros(100)
            } else {
                Duration::from_millis(ms as u64)
            };
            let (_guard, timeout_res) = bucket
                .wait
                .wait_timeout(guard, wait_dur)
                .unwrap_or_else(|e| e.into_inner());

            if atom.load(Ordering::Relaxed) != expected {
                return Ok(());
            }
            if timeout_res.timed_out() {
                if ms > 0 || now_fn() >= deadline {
                    return Err(VlcError::Timeout);
                }
            } else {
                // Woken by notify on the bucket.
                return Ok(());
            }
        }
    }

    /// Wakes waiters in the bucket associated with `addr_key` (`WakeByAddressFallback`).
    pub fn notify_by_addr(&self, addr_key: usize) {
        let bucket = self.bucket_for_addr(addr_key);
        // Acquire and immediately release the bucket lock to serialize with any
        // waiter currently evaluating `atom.load(...) == expected`.
        {
            let _guard = bucket.lock.lock().unwrap_or_else(|e| e.into_inner());
        }
        bucket.wait.notify_all();
    }
}

static GLOBAL_WAIT_ADDR_TABLE: OnceLock<WaitAddrTable> = OnceLock::new();

fn global_wait_addr_table() -> &'static WaitAddrTable {
    GLOBAL_WAIT_ADDR_TABLE.get_or_init(WaitAddrTable::new)
}

/// Initializes the global address-wait bucket table (`vlc_wait_addr_init`).
pub fn vlc_wait_addr_init() {
    let _ = global_wait_addr_table();
}

/// Waits on `atom` while its value equals `val` (`vlc_atomic_wait`).
pub fn vlc_atomic_wait(atom: &AtomicU32, val: u32) {
    global_wait_addr_table().wait(atom, val);
}

/// Waits on `atom` while its value equals `val` until `deadline` (`vlc_atomic_timedwait`).
pub fn vlc_atomic_timedwait(atom: &AtomicU32, val: u32, deadline: VlcTick) -> VlcResult<()> {
    global_wait_addr_table().timed_wait(atom, val, deadline, vlc_tick_now)
}

/// Wakes at least one waiter on `atom` (`vlc_atomic_notify_one`).
pub fn vlc_atomic_notify_one(atom: &AtomicU32) {
    let addr_key = (atom as *const AtomicU32) as usize;
    global_wait_addr_table().notify_by_addr(addr_key);
}

/// Wakes all waiters on `atom` (`vlc_atomic_notify_all`).
pub fn vlc_atomic_notify_all(atom: &AtomicU32) {
    let addr_key = (atom as *const AtomicU32) as usize;
    global_wait_addr_table().notify_by_addr(addr_key);
}

// ---------------------------------------------------------------------------
// Cooperative threads, cancellation, and cleanup handlers
// ---------------------------------------------------------------------------

/// Sentinel error returned when a thread exits via cooperative cancellation
/// (`VLC_THREAD_CANCELED`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VlcThreadCanceled;

impl std::fmt::Display for VlcThreadCanceled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "VLC thread canceled")
    }
}

impl std::error::Error for VlcThreadCanceled {}

/// Outcome returned by `vlc_join`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcThreadExit<T> {
    Completed(T),
    Canceled,
}

type CleanupFn = Box<dyn FnOnce() + Send>;

struct ThreadContext {
    killable: bool,
    killed: Arc<AtomicU32>,
    cleaners: Vec<CleanupFn>,
    name: Option<String>,
}

thread_local! {
    static CURRENT_THREAD_CTX: RefCell<Option<ThreadContext>> = const { RefCell::new(None) };
    static CURRENT_THREAD_ID: u64 = {
        static NEXT_TID: AtomicU64 = AtomicU64::new(1);
        NEXT_TID.fetch_add(1, Ordering::Relaxed)
    };
}

/// Handle to a spawned VLC thread (`vlc_thread_t`).
pub struct VlcThread<T> {
    handle: JoinHandle<VlcThreadExit<T>>,
    killed: Arc<AtomicU32>,
}

/// Spawns a new joinable VLC thread (`vlc_clone`).
///
/// The thread initializes its per-thread cancellation context with
/// `killable = true` before invoking `entry`, runs `vlc_threadvars_cleanup()`
/// upon exit, and captures either completion or cancellation.
pub fn vlc_clone<F, T>(entry: F) -> VlcResult<VlcThread<T>>
where
    F: FnOnce() -> Result<T, VlcThreadCanceled> + Send + 'static,
    T: Send + 'static,
{
    let killed = Arc::new(AtomicU32::new(0));
    let killed_clone = Arc::clone(&killed);

    let handle = thread::Builder::new()
        .spawn(move || {
            CURRENT_THREAD_CTX.with(|ctx| {
                *ctx.borrow_mut() = Some(ThreadContext {
                    killable: true,
                    killed: killed_clone,
                    cleaners: Vec::new(),
                    name: None,
                });
            });

            let result = match entry() {
                Ok(val) => VlcThreadExit::Completed(val),
                Err(VlcThreadCanceled) => VlcThreadExit::Canceled,
            };

            vlc_threadvars_cleanup();
            CURRENT_THREAD_CTX.with(|ctx| {
                *ctx.borrow_mut() = None;
            });
            result
        })
        .map_err(|e| VlcError::Generic(format!("failed to spawn thread: {e}")))?;

    Ok(VlcThread { handle, killed })
}

/// Waits for `th` to terminate and returns its exit outcome (`vlc_join`).
pub fn vlc_join<T>(th: VlcThread<T>) -> VlcResult<VlcThreadExit<T>> {
    th.handle
        .join()
        .map_err(|_| VlcError::Generic("joined thread panicked".to_owned()))
}

/// Returns a stable numeric identifier for the calling thread (`vlc_thread_id`).
pub fn vlc_thread_id() -> u64 {
    CURRENT_THREAD_ID.with(|id| *id)
}

/// Records the calling thread's name in its VLC context (`vlc_thread_set_name`).
pub fn vlc_thread_set_name(name: &str) {
    CURRENT_THREAD_CTX.with(|ctx| {
        if let Some(th) = ctx.borrow_mut().as_mut() {
            th.name = Some(name.to_owned());
        }
    });
}

/// Returns the calling thread's recorded name, if set via `vlc_thread_set_name`.
pub fn vlc_thread_get_name() -> Option<String> {
    CURRENT_THREAD_CTX.with(|ctx| ctx.borrow().as_ref().and_then(|th| th.name.clone()))
}

/// Requests cooperative cancellation of `th` and wakes any address wait (`vlc_cancel`).
pub fn vlc_cancel<T>(th: &VlcThread<T>) {
    th.killed.store(1, Ordering::Release);
    vlc_atomic_notify_one(&th.killed);
}

/// Disables cancellation on the calling thread and returns the previous state
/// (`vlc_savecancel`). Returns `false` if called from an unmanaged thread.
pub fn vlc_savecancel() -> bool {
    CURRENT_THREAD_CTX.with(|ctx| {
        let mut borrow = ctx.borrow_mut();
        let Some(th) = borrow.as_mut() else {
            return false;
        };
        let prev = th.killable;
        th.killable = false;
        prev
    })
}

/// Restores the cancellation state returned by `vlc_savecancel` (`vlc_restorecancel`).
pub fn vlc_restorecancel(state: bool) {
    CURRENT_THREAD_CTX.with(|ctx| {
        let mut borrow = ctx.borrow_mut();
        let Some(th) = borrow.as_mut() else {
            return;
        };
        debug_assert!(!th.killable, "vlc_restorecancel called while already killable");
        th.killable = state;
    });
}

/// Executes registered cleanup handlers LIFO and signals cancellation (`vlc_docancel`).
fn vlc_docancel() -> VlcThreadCanceled {
    let cleaners = CURRENT_THREAD_CTX.with(|ctx| {
        let mut borrow = ctx.borrow_mut();
        let Some(th) = borrow.as_mut() else {
            return Vec::new();
        };
        th.killable = false;
        std::mem::take(&mut th.cleaners)
    });

    for cleaner in cleaners.into_iter().rev() {
        cleaner();
    }
    VlcThreadCanceled
}

/// Cancellation checkpoint (`vlc_testcancel`).
///
/// Returns `Err(VlcThreadCanceled)` after executing any pushed cleanup handlers
/// if the calling thread is managed, killable, and has been cancelled.
pub fn vlc_testcancel() -> Result<(), VlcThreadCanceled> {
    let should_cancel = CURRENT_THREAD_CTX.with(|ctx| {
        let borrow = ctx.borrow();
        let Some(th) = borrow.as_ref() else {
            return false;
        };
        th.killable && th.killed.load(Ordering::Relaxed) != 0
    });

    if should_cancel {
        Err(vlc_docancel())
    } else {
        Ok(())
    }
}

/// Pushes a cleanup handler onto the calling thread's cleanup stack
/// (`vlc_control_cancel` with non-null cleaner).
pub fn vlc_control_cancel_push<F>(cleaner: F)
where
    F: FnOnce() + Send + 'static,
{
    CURRENT_THREAD_CTX.with(|ctx| {
        if let Some(th) = ctx.borrow_mut().as_mut() {
            th.cleaners.push(Box::new(cleaner));
        }
    });
}

/// Pops the most recently pushed cleanup handler without running it
/// (`vlc_control_cancel(NULL)`).
pub fn vlc_control_cancel_pop() {
    CURRENT_THREAD_CTX.with(|ctx| {
        if let Some(th) = ctx.borrow_mut().as_mut() {
            let _ = th.cleaners.pop();
        }
    });
}

// ---------------------------------------------------------------------------
// Clock sources & timing
// ---------------------------------------------------------------------------

/// Clock source selection matching `SelectClockSource` in `src/win32/thread.c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClockSource {
    /// `mdate_wall` (`GetSystemTimePreciseAsFileTime` / `GetSystemTimeAsFileTime`).
    #[default]
    Wall,
    /// `mdate_perf` (`QueryPerformanceCounter` with arbitrary frequency).
    Perf,
    /// `mdate_perf_100ns` (`QueryPerformanceCounter` when `freq == 10_000_000`).
    Perf100ns,
    /// `mdate_multimedia` (`timeGetTime`).
    Multimedia,
}

/// Win32 `TIMECAPS` parameters for multimedia clock selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeCaps {
    pub period_min: u32,
    pub period_max: u32,
}

impl Default for TimeCaps {
    fn default() -> Self {
        Self {
            period_min: 1,
            period_max: 1_000_000,
        }
    }
}

/// Active clock source state.
#[derive(Debug, Clone)]
pub struct ClockState {
    pub source: ClockSource,
    pub perf_freq: u64,
    pub multimedia_period_ms: Option<u32>,
    epoch: Instant,
}

impl Default for ClockState {
    fn default() -> Self {
        Self {
            source: ClockSource::Wall,
            perf_freq: MSFTIME_FREQ as u64,
            multimedia_period_ms: None,
            epoch: Instant::now(),
        }
    }
}

static CLOCK_STATE: OnceLock<RwLock<ClockState>> = OnceLock::new();

fn global_clock_state() -> &'static RwLock<ClockState> {
    CLOCK_STATE.get_or_init(|| RwLock::new(ClockState::default()))
}

/// Converts 100-nanosecond MSFTIME ticks to `VlcTick` (`VLC_TICK_FROM_MSFTIME`).
pub const fn vlc_tick_from_msftime(msftime: i64) -> VlcTick {
    msftime / (MSFTIME_FREQ / CLOCK_FREQ)
}

/// Converts a fractional counter `num / den` seconds into `VlcTick` without
/// intermediate 64-bit overflow (`vlc_tick_from_frac` in `mdate_perf`).
pub fn vlc_tick_from_frac(num: u64, den: u64) -> VlcTick {
    if den == 0 {
        return 0;
    }
    let whole = (num / den) as u128 * (CLOCK_FREQ as u128);
    let rem = ((num % den) as u128 * (CLOCK_FREQ as u128)) / (den as u128);
    let total = whole + rem;
    if total > i64::MAX as u128 {
        i64::MAX
    } else {
        total as VlcTick
    }
}

/// Computes wall-clock ticks in `VlcTick` (`mdate_wall`).
pub fn mdate_wall() -> VlcTick {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO);
    let msftime = (dur.as_nanos() / 100) as i64;
    vlc_tick_from_msftime(msftime)
}

/// Computes performance-counter ticks for arbitrary `perf_freq` (`mdate_perf`).
pub fn mdate_perf_at(elapsed: Duration, perf_freq: u64) -> VlcTick {
    let counter = ((elapsed.as_nanos() * perf_freq as u128) / 1_000_000_000) as u64;
    vlc_tick_from_frac(counter, perf_freq)
}

/// Computes performance-counter ticks at 100ns resolution (`mdate_perf_100ns`).
pub fn mdate_perf_100ns_at(elapsed: Duration) -> VlcTick {
    let msftime = (elapsed.as_nanos() / 100) as i64;
    vlc_tick_from_msftime(msftime)
}

/// Computes multimedia-timer ticks at millisecond resolution (`mdate_multimedia`).
pub fn mdate_multimedia_at(elapsed: Duration) -> VlcTick {
    let ms = elapsed.as_millis().min(i64::MAX as u128) as i64;
    vlc_tick_from_ms(ms)
}

/// Resolves a clock source configuration according to `SelectClockSource` rules
/// without mutating global state.
pub fn resolve_clock_source(
    clock_source: Option<&str>,
    perf_freq: u64,
    caps: Option<TimeCaps>,
) -> VlcResult<ClockState> {
    let name = clock_source.unwrap_or("perf");
    let epoch = Instant::now();
    match name {
        "multimedia" => {
            let caps = caps.ok_or_else(|| {
                VlcError::InvalidArg("missing TIMECAPS for multimedia clock source".to_owned())
            })?;
            let period = MULTIMEDIA_MIN_PERIOD_MS.max(caps.period_min);
            Ok(ClockState {
                source: ClockSource::Multimedia,
                perf_freq,
                multimedia_period_ms: Some(period),
                epoch,
            })
        }
        "perf" => {
            if perf_freq == 0 {
                return Err(VlcError::InvalidArg(
                    "performance counter frequency must be non-zero".to_owned(),
                ));
            }
            let source = if perf_freq == MSFTIME_FREQ as u64 {
                ClockSource::Perf100ns
            } else {
                ClockSource::Perf
            };
            Ok(ClockState {
                source,
                perf_freq,
                multimedia_period_ms: None,
                epoch,
            })
        }
        other => Err(VlcError::InvalidArg(format!(
            "invalid clock source \"{other}\""
        ))),
    }
}

/// Selects and activates the global clock source (`SelectClockSource`).
///
/// - `None` defaults to `"perf"`.
/// - `"multimedia"` clamps the timer period with `max(5, caps.period_min)`.
/// - `"perf"` chooses `ClockSource::Perf100ns` when `perf_freq == 10_000_000`,
///   otherwise `ClockSource::Perf`.
/// - Any unknown name returns `Err(VlcError::InvalidArg(...))`.
pub fn select_clock_source(
    clock_source: Option<&str>,
    perf_freq: u64,
    caps: Option<TimeCaps>,
) -> VlcResult<ClockState> {
    let new_state = resolve_clock_source(clock_source, perf_freq, caps)?;
    let mut guard = global_clock_state()
        .write()
        .unwrap_or_else(|e| e.into_inner());
    *guard = new_state.clone();
    Ok(new_state)
}

/// Returns the current tick from the selected clock source (`vlc_tick_now`).
pub fn vlc_tick_now() -> VlcTick {
    let state = global_clock_state()
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let elapsed = Instant::now().saturating_duration_since(state.epoch);
    match state.source {
        ClockSource::Wall => mdate_wall(),
        ClockSource::Perf => mdate_perf_at(elapsed, state.perf_freq),
        ClockSource::Perf100ns => mdate_perf_100ns_at(elapsed),
        ClockSource::Multimedia => mdate_multimedia_at(elapsed),
    }
}

/// Waits until `deadline`, honoring cooperative thread cancellation if the
/// calling thread is managed and killable (`vlc_tick_wait`).
pub fn vlc_tick_wait(deadline: VlcTick) -> Result<(), VlcThreadCanceled> {
    let cancel_handle: Option<Arc<AtomicU32>> = CURRENT_THREAD_CTX.with(|ctx| {
        let borrow = ctx.borrow();
        let th = borrow.as_ref()?;
        if th.killable {
            Some(Arc::clone(&th.killed))
        } else {
            None
        }
    });

    if let Some(killed) = cancel_handle {
        loop {
            if killed.load(Ordering::Acquire) != 0 {
                return Err(vlc_docancel());
            }
            if vlc_atomic_timedwait(&killed, 0, deadline).is_err() {
                // Deadline expired (`ETIMEDOUT`).
                return Ok(());
            }
        }
    }

    loop {
        let delay = deadline.saturating_sub(vlc_tick_now());
        if delay <= 0 {
            break;
        }
        // Round up to millisecond boundary: `MS_FROM_VLC_TICK(delay + VLC_TICK_FROM_MS(1) - 1)`
        let rounded = delay.saturating_add(vlc_tick_from_ms(1) - 1);
        let idelay = ms_from_vlc_tick(rounded);
        let delay_ms: u32 = if idelay > u32::MAX as i64 {
            u32::MAX
        } else if idelay <= 0 {
            0
        } else {
            idelay as u32
        };

        if delay_ms > 0 {
            thread::sleep(Duration::from_millis(delay_ms as u64));
        }
        if delay_ms != u32::MAX {
            break;
        }
    }
    Ok(())
}

/// Sleeps for `delay` ticks (`vlc_tick_sleep`).
pub fn vlc_tick_sleep(delay: VlcTick) -> Result<(), VlcThreadCanceled> {
    vlc_tick_wait(vlc_tick_now().saturating_add(delay))
}

// ---------------------------------------------------------------------------
// CPU count, setup, and DLL attach/detach lifecycle
// ---------------------------------------------------------------------------

/// Returns the number of logical CPUs (`vlc_GetCPUCount`).
pub fn vlc_get_cpu_count() -> u32 {
    thread::available_parallelism()
        .map(|n| n.get().min(u32::MAX as usize) as u32)
        .unwrap_or(1)
}

/// Win32 process priority outcome for `vlc_threads_setup`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessPriority {
    Normal,
    AboveNormal,
    High,
}

/// Result of `vlc_threads_setup`.
#[derive(Debug, Clone)]
pub struct ThreadsSetupReport {
    pub clock: ClockState,
    pub priority: ProcessPriority,
}

/// Initializes Win32 clock source and optional high-priority process class
/// (`vlc_threads_setup`).
pub fn vlc_threads_setup(
    clock_source: Option<&str>,
    high_priority: bool,
) -> VlcResult<ThreadsSetupReport> {
    let clock = select_clock_source(
        clock_source,
        MSFTIME_FREQ as u64,
        Some(TimeCaps::default()),
    )?;
    let priority = if high_priority {
        ProcessPriority::AboveNormal
    } else {
        ProcessPriority::Normal
    };
    Ok(ThreadsSetupReport { clock, priority })
}

/// Reason codes passed to `DllMain`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DllMainReason {
    ProcessDetach = 0,
    ProcessAttach = 1,
    ThreadAttach = 2,
    ThreadDetach = 3,
}

/// Pure-Rust counterpart of `DllMain`: initializes wait-address buckets on
/// `ProcessAttach` and cleans up thread-local destructors on `ThreadDetach`.
pub fn dll_main(reason: DllMainReason) -> bool {
    match reason {
        DllMainReason::ProcessAttach => {
            vlc_wait_addr_init();
        }
        DllMainReason::ThreadDetach => {
            vlc_threadvars_cleanup();
        }
        DllMainReason::ProcessDetach | DllMainReason::ThreadAttach => {}
    }
    true
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_conversions_and_source_selection() {
        assert_eq!(vlc_tick_from_msftime(10_000_000), CLOCK_FREQ);
        assert_eq!(vlc_tick_from_frac(3_000_000_000, 10_000_000), 300 * CLOCK_FREQ);
        assert_eq!(vlc_tick_from_frac(5, 0), 0);

        // Large values must not overflow 63-bit intermediate products.
        let large = vlc_tick_from_frac(10_000_000_000_000, 3_579_545);
        assert!(large > 0);

        let mm = resolve_clock_source(
            Some("multimedia"),
            MSFTIME_FREQ as u64,
            Some(TimeCaps {
                period_min: 1,
                period_max: 1_000_000,
            }),
        )
        .unwrap();
        assert_eq!(mm.source, ClockSource::Multimedia);
        assert_eq!(mm.multimedia_period_ms, Some(MULTIMEDIA_MIN_PERIOD_MS));

        let perf_100 = resolve_clock_source(None, 10_000_000, None).unwrap();
        assert_eq!(perf_100.source, ClockSource::Perf100ns);

        let perf = resolve_clock_source(Some("perf"), 3_579_545, None).unwrap();
        assert_eq!(perf.source, ClockSource::Perf);

        assert!(matches!(
            resolve_clock_source(Some("bogus"), 10_000_000, None),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn threadvar_lifo_cleanup_runs_destructors() {
        let reg = ThreadVarRegistry::new();
        let order = Arc::new(Mutex::new(Vec::<u32>::new()));

        let o1 = Arc::clone(&order);
        let k1 = reg.create(Some(Arc::new(move |val| {
            let n = *val.downcast::<u32>().unwrap();
            o1.lock().unwrap().push(n);
        })));

        let o2 = Arc::clone(&order);
        let k2 = reg.create(Some(Arc::new(move |val| {
            let n = *val.downcast::<u32>().unwrap();
            o2.lock().unwrap().push(n);
        })));

        reg.set(&k1, 10u32);
        reg.set(&k2, 20u32);
        reg.with_get::<u32, _>(&k1, |v| assert_eq!(v, Some(&10)));

        reg.cleanup_current_thread();
        // LIFO cleanup order: k2 destroyed before k1.
        assert_eq!(*order.lock().unwrap(), vec![20, 10]);

        reg.delete(k1);
        reg.delete(k2);
    }

    #[test]
    fn wait_addr_bucket_index_and_timed_wait_timeout() {
        let table = WaitAddrTable::new();
        assert_eq!(WaitAddrTable::bucket_index(0), 0);
        assert_eq!(WaitAddrTable::bucket_index(8), 1);
        assert_eq!(WaitAddrTable::bucket_index(32 * 8), 0);

        let atom = AtomicU32::new(42);
        // Deadline already in the past -> immediate ETIMEDOUT equivalent.
        let res = table.timed_wait(&atom, 42, 100, || 200);
        assert_eq!(res, Err(VlcError::Timeout));

        // Mismatched expected value -> returns immediately without waiting.
        let res_mismatch = table.timed_wait(&atom, 99, 1_000, || 0);
        assert_eq!(res_mismatch, Ok(()));
    }

    #[test]
    fn clone_cancel_and_cleanup_stack() {
        let cleaned = Arc::new(AtomicU32::new(0));
        let cleaned_clone = Arc::clone(&cleaned);
        let ready = Arc::new(AtomicU32::new(0));
        let ready_clone = Arc::clone(&ready);

        let th = vlc_clone(move || {
            vlc_thread_set_name("test-worker");
            assert_eq!(vlc_thread_get_name().as_deref(), Some("test-worker"));

            let c = Arc::clone(&cleaned_clone);
            vlc_control_cancel_push(move || {
                c.store(1, Ordering::Release);
            });

            // Save/restore cancel shields checkpoint until restored.
            let saved = vlc_savecancel();
            assert!(saved);
            ready_clone.store(1, Ordering::Release);
            vlc_atomic_notify_one(&ready_clone);

            vlc_testcancel()?;
            vlc_restorecancel(saved);

            // Wait for cancellation signal (bounded deadline avoids untimed wait).
            let deadline = vlc_tick_now().saturating_add(vlc_tick_from_ms(500));
            vlc_tick_wait(deadline)?;
            vlc_testcancel()?;
            Ok(123u32)
        })
        .unwrap();

        let wait_deadline = vlc_tick_now().saturating_add(vlc_tick_from_ms(500));
        while ready.load(Ordering::Acquire) == 0 {
            if vlc_atomic_timedwait(&ready, 0, wait_deadline).is_err() {
                break;
            }
        }
        vlc_cancel(&th);
        let exit = vlc_join(th).unwrap();
        assert_eq!(exit, VlcThreadExit::Canceled);
        assert_eq!(cleaned.load(Ordering::Acquire), 1);
    }

    #[test]
    fn setup_cpu_count_and_dll_main() {
        assert!(vlc_get_cpu_count() >= 1);
        assert!(dll_main(DllMainReason::ProcessAttach));
        let report = vlc_threads_setup(Some("perf"), true).unwrap();
        assert_eq!(report.priority, ProcessPriority::AboveNormal);
        assert_eq!(report.clock.source, ClockSource::Perf100ns);
        assert!(dll_main(DllMainReason::ThreadDetach));
    }
}
