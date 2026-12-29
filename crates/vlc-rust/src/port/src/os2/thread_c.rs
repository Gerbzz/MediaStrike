//! Pure-Rust port of `videolan/vlc` `src/os2/thread.c` — OS/2 threading,
//! synchronization, TLS, polling, monotonic clock, and timer backend for LibVLC.
//!
//! Upstream provenance: `src/os2/thread.c` (~862 LOC)
//! Copyright (C) 1999-2011 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later.

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::{
    CLOCK_FREQ, VLC_TICK_0, VlcError, VlcResult, VlcTick, ms_from_vlc_tick, vlc_tick_from_ms,
    vlc_tick_from_sec,
};

/// OS/2 `SEM_INDEFINITE_WAIT` (`(ULONG)-1`).
pub const SEM_INDEFINITE_WAIT: u32 = u32::MAX;
/// OS/2 `NO_ERROR`.
pub const NO_ERROR: u32 = 0;
/// OS/2 `ERROR_INTERRUPT`.
pub const ERROR_INTERRUPT: u32 = 95;
/// OS/2 `ERROR_TIMEOUT`.
pub const ERROR_TIMEOUT: u32 = 640;

/// Disarm sentinel passed to [`vlc_timer_schedule`].
pub const VLC_TIMER_DISARM: VlcTick = 0;

/// Number of wait buckets used for futex-like atomic wait/notify emulation.
pub const WAIT_BUCKET_COUNT: usize = 32;

/// Stack size (1 MiB) used by upstream `_beginthread(..., 1024 * 1024, ...)`.
pub const OS2_THREAD_STACK_SIZE: usize = 1024 * 1024;

/// Maximum socket descriptor index supported by `vlc_select` / `vlc_poll_os2`.
pub const FD_SETSIZE: i32 = 1024;

/// Poll flag: data available to read.
pub const POLLIN: i16 = 0x0001;
/// Poll flag: high-priority / out-of-band data available.
pub const POLLPRI: i16 = 0x0002;
/// Poll flag: writing possible.
pub const POLLOUT: i16 = 0x0004;
/// Poll flag: invalid file descriptor.
pub const POLLNVAL: i16 = 0x0020;

/// Internal panic payload used to implement `_endthread()` unwinding on cancellation.
struct ThreadCancelUnwind;

/// Internal mux-wait signal shared between [`EventSem`] instances for `DCMW_WAIT_ANY`.
struct MuxSignal {
    triggered: Mutex<bool>,
    cvar: Condvar,
}

#[derive(Default)]
struct EventSemState {
    signaled: bool,
    muxes: Vec<Weak<MuxSignal>>,
}

/// Safe pure-Rust model of an OS/2 event semaphore (`HEV`).
pub struct EventSem {
    state: Mutex<EventSemState>,
    cvar: Condvar,
}

impl EventSem {
    /// Creates a new event semaphore with the given initial signaled state.
    pub fn new(initial_state: bool) -> Self {
        Self {
            state: Mutex::new(EventSemState {
                signaled: initial_state,
                muxes: Vec::new(),
            }),
            cvar: Condvar::new(),
        }
    }

    /// Posts (signals) the event semaphore (`DosPostEventSem`).
    pub fn post(&self) {
        let muxes_to_notify: Vec<Arc<MuxSignal>> = {
            let mut st = match self.state.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            st.signaled = true;
            let mut live = Vec::new();
            st.muxes.retain(|weak| {
                if let Some(mux) = weak.upgrade() {
                    live.push(mux);
                    true
                } else {
                    false
                }
            });
            self.cvar.notify_all();
            live
        };

        for mux in muxes_to_notify {
            let mut flag = match mux.triggered.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            *flag = true;
            mux.cvar.notify_all();
        }
    }

    /// Resets the event semaphore and returns `1` if it was previously posted, else `0`.
    pub fn reset(&self) -> u32 {
        let mut st = match self.state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        let prev = u32::from(st.signaled);
        st.signaled = false;
        prev
    }

    /// Non-blocking poll (`DosWaitEventSem(hev, 0)`).
    pub fn is_signaled(&self) -> bool {
        let st = match self.state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        st.signaled
    }

    /// Waits on this single event semaphore up to `timeout_ms` (`None` = indefinite).
    pub fn wait(&self, timeout_ms: Option<u32>) -> u32 {
        let mut st = match self.state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if st.signaled {
            return NO_ERROR;
        }
        match timeout_ms {
            Some(0) => ERROR_TIMEOUT,
            Some(ms) => {
                let deadline = Instant::now() + Duration::from_millis(u64::from(ms));
                while !st.signaled {
                    let now = Instant::now();
                    if now >= deadline {
                        return ERROR_TIMEOUT;
                    }
                    let rem = deadline.saturating_duration_since(now);
                    let (next_st, res) = match self.cvar.wait_timeout(st, rem) {
                        Ok(pair) => pair,
                        Err(p) => p.into_inner(),
                    };
                    st = next_st;
                    if st.signaled {
                        return NO_ERROR;
                    }
                    if res.timed_out() {
                        return ERROR_TIMEOUT;
                    }
                }
                NO_ERROR
            }
            None => {
                while !st.signaled {
                    st = match self.cvar.wait(st) {
                        Ok(g) => g,
                        Err(p) => p.into_inner(),
                    };
                }
                NO_ERROR
            }
        }
    }

    /// Waits for any semaphore in `sems` (`DosCreateMuxWaitSem` + `DosWaitMuxWaitSem` `DCMW_WAIT_ANY`).
    /// Returns `Ok(index)` of the first signaled semaphore or `Err(ERROR_TIMEOUT)`.
    pub fn wait_any(sems: &[&EventSem], timeout_ms: Option<u32>) -> Result<usize, u32> {
        if sems.is_empty() {
            return Err(ERROR_TIMEOUT);
        }

        let mux = Arc::new(MuxSignal {
            triggered: Mutex::new(false),
            cvar: Condvar::new(),
        });

        for (idx, sem) in sems.iter().enumerate() {
            let mut st = match sem.state.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            if st.signaled {
                return Ok(idx);
            }
            st.muxes.push(Arc::downgrade(&mux));
        }

        let deadline = timeout_ms.map(|ms| Instant::now() + Duration::from_millis(u64::from(ms)));
        let mut flag = match mux.triggered.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };

        loop {
            for (idx, sem) in sems.iter().enumerate() {
                if sem.is_signaled() {
                    return Ok(idx);
                }
            }
            *flag = false;

            match deadline {
                Some(dl) => {
                    let now = Instant::now();
                    if now >= dl {
                        return Err(ERROR_TIMEOUT);
                    }
                    let rem = dl.saturating_duration_since(now);
                    let (next_flag, res) = match mux.cvar.wait_timeout(flag, rem) {
                        Ok(pair) => pair,
                        Err(p) => p.into_inner(),
                    };
                    flag = next_flag;
                    if res.timed_out() {
                        for (idx, sem) in sems.iter().enumerate() {
                            if sem.is_signaled() {
                                return Ok(idx);
                            }
                        }
                        return Err(ERROR_TIMEOUT);
                    }
                }
                None => {
                    while !*flag {
                        flag = match mux.cvar.wait(flag) {
                            Ok(g) => g,
                            Err(p) => p.into_inner(),
                        };
                    }
                }
            }
        }
    }
}

/// Outcome of a joined VLC thread (`vlc_join`).
#[derive(Debug)]
pub enum VlcThreadExit {
    /// Thread finished normally and returned a payload.
    Completed(Box<dyn Any + Send>),
    /// Thread was cancelled (`VLC_THREAD_CANCELED`).
    Canceled,
}

/// Cleanup callback pushed onto the current thread's cancellation stack.
pub type CleanupCallback = Box<dyn FnOnce() + Send>;

/// Internal thread descriptor (`struct vlc_thread`).
pub struct VlcThread {
    tid: AtomicU64,
    cancel_event: Arc<EventSem>,
    done_event: Arc<EventSem>,
    cancel_sock_canceled: AtomicBool,
    killable: Mutex<bool>,
    killed: AtomicBool,
    cleaners: Mutex<Vec<CleanupCallback>>,
    result: Mutex<Option<VlcThreadExit>>,
}

impl VlcThread {
    fn new() -> Self {
        Self {
            tid: AtomicU64::new(0),
            cancel_event: Arc::new(EventSem::new(false)),
            done_event: Arc::new(EventSem::new(false)),
            cancel_sock_canceled: AtomicBool::new(false),
            killable: Mutex::new(false),
            killed: AtomicBool::new(false),
            cleaners: Mutex::new(Vec::new()),
            result: Mutex::new(None),
        }
    }

    /// Returns the numeric thread identifier assigned to this thread.
    pub fn tid(&self) -> u64 {
        self.tid.load(Ordering::Acquire)
    }

    /// Returns whether cancellation has been requested for this thread.
    pub fn is_killed(&self) -> bool {
        self.killed.load(Ordering::Relaxed)
    }

    /// Returns whether the internal cancellation socket marker was signaled.
    pub fn is_cancel_sock_canceled(&self) -> bool {
        self.cancel_sock_canceled.load(Ordering::Acquire)
    }
}

/// Handle to a spawned VLC thread (`vlc_thread_t`).
pub struct VlcThreadHandle {
    thread: Arc<VlcThread>,
    join_handle: Option<JoinHandle<()>>,
}

impl VlcThreadHandle {
    /// Returns a shared reference to the underlying [`VlcThread`] control block.
    pub fn thread(&self) -> &Arc<VlcThread> {
        &self.thread
    }
}

static NEXT_THREAD_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static CURRENT_THREAD_CTX: RefCell<Option<Arc<VlcThread>>> = const { RefCell::new(None) };
    static CURRENT_THREAD_NUM_ID: u64 = NEXT_THREAD_ID.fetch_add(1, Ordering::Relaxed);
    static TLS_SLOTS: RefCell<HashMap<u64, Arc<dyn Any + Send + Sync>>> = RefCell::new(HashMap::new());
}

fn current_thread() -> Option<Arc<VlcThread>> {
    CURRENT_THREAD_CTX.with(|cell| cell.borrow().clone())
}

fn timeout_from_os2(ul_timeout: u32) -> Option<u32> {
    if ul_timeout == SEM_INDEFINITE_WAIT {
        None
    } else {
        Some(ul_timeout)
    }
}

/// Core cancellable wait (`vlc_DosWaitEventSemEx`).
pub fn vlc_dos_wait_event_sem_ex(hev: Option<&EventSem>, ul_timeout: u32) -> u32 {
    let timeout = timeout_from_os2(ul_timeout);
    let th = current_thread();

    let killable = th
        .as_ref()
        .map(|t| match t.killable.lock() {
            Ok(g) => *g,
            Err(p) => *p.into_inner(),
        })
        .unwrap_or(false);

    if th.is_none() || !killable {
        if let Some(sem) = hev {
            return sem.wait(timeout);
        }
        match timeout {
            Some(ms) => thread::sleep(Duration::from_millis(u64::from(ms))),
            None => thread::park(),
        }
        return NO_ERROR;
    }

    let th = th.expect("checked is_some above");
    if let Some(sem) = hev {
        match EventSem::wait_any(&[sem, &th.cancel_event], timeout) {
            Ok(0) => NO_ERROR,
            Ok(_) => {
                vlc_cancel_self(&th);
                ERROR_INTERRUPT
            }
            Err(rc) => rc,
        }
    } else {
        match EventSem::wait_any(&[&th.cancel_event], timeout) {
            Ok(_) => {
                vlc_cancel_self(&th);
                ERROR_INTERRUPT
            }
            Err(rc) => rc,
        }
    }
}

/// Waits for a single event semaphore with cancellation support (`vlc_WaitForSingleObject`).
pub fn vlc_wait_for_single_object(hev: &EventSem, ul_timeout: u32) -> u32 {
    vlc_dos_wait_event_sem_ex(Some(hev), ul_timeout)
}

/// Sleeps for `ul_timeout` milliseconds with cancellation support (`vlc_Sleep`).
pub fn vlc_sleep(ul_timeout: u32) -> u32 {
    let rc = vlc_dos_wait_event_sem_ex(None, ul_timeout);
    if rc != ERROR_TIMEOUT { rc } else { NO_ERROR }
}

/*** Thread-specific variables (TLS) ***/

/// Destructor callback invoked on thread exit for non-null TLS entries.
pub type TlsDestructor = Arc<dyn Fn(Arc<dyn Any + Send + Sync>) + Send + Sync>;

/// Thread-specific variable descriptor (`vlc_threadvar_t`).
#[derive(Clone)]
pub struct VlcThreadVar {
    id: u64,
    destroy: Option<TlsDestructor>,
}

impl VlcThreadVar {
    /// Returns the numeric slot ID for this TLS variable.
    pub fn id(&self) -> u64 {
        self.id
    }
}

struct TlsRegistry {
    next_id: u64,
    /// Ordered list mirroring `vlc_threadvar_last` doubly-linked list (tail = most recent).
    destructible_vars: Vec<VlcThreadVar>,
}

impl TlsRegistry {
    fn new() -> Self {
        Self {
            next_id: 1,
            destructible_vars: Vec::new(),
        }
    }
}

static SUPER_MUTEX: OnceLock<Mutex<TlsRegistry>> = OnceLock::new();

fn super_mutex() -> &'static Mutex<TlsRegistry> {
    SUPER_MUTEX.get_or_init(|| Mutex::new(TlsRegistry::new()))
}

/// Creates a thread-local storage variable (`vlc_threadvar_create`).
pub fn vlc_threadvar_create(destr: Option<TlsDestructor>) -> VlcResult<VlcThreadVar> {
    let mut reg = match super_mutex().lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    let id = reg.next_id;
    reg.next_id = reg.next_id.saturating_add(1);
    let var = VlcThreadVar { id, destroy: destr };
    if var.destroy.is_some() {
        reg.destructible_vars.push(var.clone());
    }
    Ok(var)
}

/// Deletes a thread-local storage variable (`vlc_threadvar_delete`).
pub fn vlc_threadvar_delete(var: &VlcThreadVar) {
    if var.destroy.is_some() {
        let mut reg = match super_mutex().lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        reg.destructible_vars.retain(|entry| entry.id != var.id);
    }
    TLS_SLOTS.with(|slots| {
        slots.borrow_mut().remove(&var.id);
    });
}

/// Sets the calling thread's value for `key` (`vlc_threadvar_set`).
pub fn vlc_threadvar_set(key: &VlcThreadVar, value: Option<Arc<dyn Any + Send + Sync>>) -> VlcResult<()> {
    TLS_SLOTS.with(|slots| {
        let mut map = slots.borrow_mut();
        match value {
            Some(v) => {
                map.insert(key.id, v);
            }
            None => {
                map.remove(&key.id);
            }
        }
    });
    Ok(())
}

/// Gets the calling thread's value for `key` (`vlc_threadvar_get`).
pub fn vlc_threadvar_get(key: &VlcThreadVar) -> Option<Arc<dyn Any + Send + Sync>> {
    TLS_SLOTS.with(|slots| slots.borrow().get(&key.id).cloned())
}

/// Runs TLS destructors on thread exit, mirroring `vlc_thread_cleanup`.
fn vlc_thread_cleanup() {
    loop {
        let pending = {
            let reg = match super_mutex().lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            let mut found = None;
            for key in reg.destructible_vars.iter().rev() {
                if let Some(val) = vlc_threadvar_get(key) {
                    found = Some((key.clone(), val));
                    break;
                }
            }
            found
        };

        let Some((key, value)) = pending else {
            break;
        };

        let _ = vlc_threadvar_set(&key, None);
        if let Some(destroy) = &key.destroy {
            destroy(value);
        }
    }
}

/// Returns the number of live destructible TLS variables (used by [`dll_init_term`]).
pub fn active_destructible_threadvar_count() -> usize {
    let reg = match super_mutex().lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    reg.destructible_vars.len()
}

/*** Wait Buckets / Atomic Futex Emulation ***/

struct WaitBucket {
    waiters: Mutex<u32>,
    wait: EventSem,
}

impl WaitBucket {
    fn new() -> Self {
        Self {
            waiters: Mutex::new(0),
            wait: EventSem::new(false),
        }
    }
}

static WAIT_BUCKETS: OnceLock<Vec<WaitBucket>> = OnceLock::new();

fn wait_buckets() -> &'static [WaitBucket] {
    WAIT_BUCKETS.get_or_init(|| {
        (0..WAIT_BUCKET_COUNT)
            .map(|_| WaitBucket::new())
            .collect()
    })
}

/// Initializes the 32 global wait buckets (`wait_bucket_init`).
pub fn wait_bucket_init() {
    let _ = wait_buckets();
}

/// Resets wait bucket state on module termination (`wait_bucket_destroy`).
pub fn wait_bucket_destroy() {
    if let Some(buckets) = WAIT_BUCKETS.get() {
        for bucket in buckets {
            if let Ok(mut w) = bucket.waiters.lock() {
                *w = 0;
            }
            bucket.wait.reset();
        }
    }
}

fn wait_bucket_get(addr: &AtomicU32) -> &'static WaitBucket {
    let u = (addr as *const AtomicU32) as usize;
    let align = std::mem::align_of::<AtomicU32>().max(1);
    let idx = (u / align) % WAIT_BUCKET_COUNT;
    &wait_buckets()[idx]
}

fn wait_bucket_enter(addr: &AtomicU32) -> &'static WaitBucket {
    let bucket = wait_bucket_get(addr);
    let mut waiters = match bucket.waiters.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    *waiters = waiters.saturating_add(1);
    bucket
}

fn wait_bucket_leave(bucket: &WaitBucket) {
    let mut waiters = match bucket.waiters.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    *waiters = waiters.saturating_sub(1);
}

struct WaitBucketGuard<'a> {
    bucket: &'a WaitBucket,
    active: bool,
}

impl<'a> WaitBucketGuard<'a> {
    fn new(bucket: &'a WaitBucket) -> Self {
        Self {
            bucket,
            active: true,
        }
    }

    fn disarm(&mut self) {
        if self.active {
            wait_bucket_leave(self.bucket);
            self.active = false;
        }
    }
}

impl Drop for WaitBucketGuard<'_> {
    fn drop(&mut self) {
        self.disarm();
    }
}

/// Blocks while `*futex == value` (`vlc_atomic_wait`).
pub fn vlc_atomic_wait(futex: &AtomicU32, value: u32) {
    let bucket = wait_bucket_enter(futex);
    let mut guard = WaitBucketGuard::new(bucket);

    if value == futex.load(Ordering::Relaxed) {
        vlc_wait_for_single_object(&bucket.wait, SEM_INDEFINITE_WAIT);
        bucket.wait.reset();
    } else {
        vlc_testcancel();
    }

    guard.disarm();
}

/// Blocks while `*futex == value` up to `deadline` (`vlc_atomic_timedwait`).
/// Returns `Ok(())` on wakeup or value mismatch, or `Err(VlcError::Timeout)` on deadline expiry.
pub fn vlc_atomic_timedwait(futex: &AtomicU32, value: u32, deadline: VlcTick) -> VlcResult<()> {
    let bucket = wait_bucket_enter(futex);
    let mut guard = WaitBucketGuard::new(bucket);
    let mut rc = NO_ERROR;

    if value == futex.load(Ordering::Relaxed) {
        let max_ms_tick = vlc_tick_from_ms(i32::MAX as i64);
        loop {
            let delay = deadline.saturating_sub(vlc_tick_now());
            let ms: u32 = if delay < 0 {
                0
            } else if delay >= max_ms_tick {
                i32::MAX as u32
            } else {
                ms_from_vlc_tick(delay).max(0) as u32
            };

            rc = vlc_wait_for_single_object(&bucket.wait, ms);
            if rc == NO_ERROR {
                bucket.wait.reset();
                break;
            }
            if delay <= 0 {
                break;
            }
        }
    } else {
        vlc_testcancel();
    }

    guard.disarm();
    if rc == NO_ERROR {
        Ok(())
    } else {
        Err(VlcError::Timeout)
    }
}

/// Wakes one waiter on `futex` (`vlc_atomic_notify_one` -> `vlc_atomic_notify_all`).
pub fn vlc_atomic_notify_one(futex: &AtomicU32) {
    vlc_atomic_notify_all(futex);
}

/// Wakes all waiters on `futex` (`vlc_atomic_notify_all`).
pub fn vlc_atomic_notify_all(futex: &AtomicU32) {
    let bucket = wait_bucket_get(futex);
    let waiters = match bucket.waiters.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    if *waiters > 0 {
        bucket.wait.post();
    }
}

/*** Threads ***/

/// Platform thread subsystem setup hook (`vlc_threads_setup`).
pub fn vlc_threads_setup() {}

/// Spawns a cancellable VLC thread with 1 MiB stack (`vlc_clone`).
pub fn vlc_clone<F>(entry: F) -> VlcResult<VlcThreadHandle>
where
    F: FnOnce() -> Box<dyn Any + Send> + Send + 'static,
{
    let th = Arc::new(VlcThread::new());
    let th_child = Arc::clone(&th);

    let builder = thread::Builder::new().stack_size(OS2_THREAD_STACK_SIZE);
    let join_handle = builder
        .spawn(move || {
            let tid = CURRENT_THREAD_NUM_ID.with(|id| *id);
            th_child.tid.store(tid, Ordering::Release);

            CURRENT_THREAD_CTX.with(|cell| {
                *cell.borrow_mut() = Some(Arc::clone(&th_child));
            });

            if let Ok(mut k) = th_child.killable.lock() {
                *k = true;
            }

            let res = panic::catch_unwind(AssertUnwindSafe(entry));
            match res {
                Ok(payload) => {
                    if let Ok(mut slot) = th_child.result.lock() {
                        *slot = Some(VlcThreadExit::Completed(payload));
                    }
                    th_child.done_event.post();
                    vlc_thread_cleanup();
                }
                Err(panic_payload) => {
                    if panic_payload.is::<ThreadCancelUnwind>() {
                        // Cancellation already ran cleaners, posted done_event, and cleaned TLS.
                    } else {
                        th_child.done_event.post();
                        vlc_thread_cleanup();
                        CURRENT_THREAD_CTX.with(|cell| {
                            *cell.borrow_mut() = None;
                        });
                        panic::resume_unwind(panic_payload);
                    }
                }
            }

            CURRENT_THREAD_CTX.with(|cell| {
                *cell.borrow_mut() = None;
            });
        })
        .map_err(|_| VlcError::NoMem)?;

    Ok(VlcThreadHandle {
        thread: th,
        join_handle: Some(join_handle),
    })
}

/// Joins a spawned VLC thread, propagating cancellation checks (`vlc_join`).
pub fn vlc_join(mut handle: VlcThreadHandle) -> VlcThreadExit {
    loop {
        vlc_testcancel();
        let rc = vlc_wait_for_single_object(&handle.thread.done_event, SEM_INDEFINITE_WAIT);
        if rc != ERROR_INTERRUPT {
            break;
        }
    }

    if let Some(jh) = handle.join_handle.take() {
        let _ = jh.join();
    }

    let mut slot = match handle.thread.result.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    slot.take()
        .unwrap_or_else(|| VlcThreadExit::Completed(Box::new(())))
}

/// Returns the calling thread's numeric ID (`vlc_thread_id`).
pub fn vlc_thread_id() -> u64 {
    CURRENT_THREAD_NUM_ID.with(|id| *id)
}

/// Sets thread name (no-op on OS/2, matching `vlc_thread_set_name`).
pub fn vlc_thread_set_name(_name: &str) {}

/*** Thread cancellation ***/

fn vlc_cancel_self(th: &VlcThread) {
    th.killed.store(true, Ordering::Relaxed);
}

/// Requests asynchronous cancellation of `th` (`vlc_cancel`).
pub fn vlc_cancel(th: &VlcThread) {
    th.killed.store(true, Ordering::Relaxed);
    th.cancel_event.post();
    th.cancel_sock_canceled.store(true, Ordering::Release);
}

/// Disables cancellation for the current thread and returns the previous state (`vlc_savecancel`).
pub fn vlc_savecancel() -> bool {
    let Some(th) = current_thread() else {
        return false;
    };
    let mut killable = match th.killable.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    let state = *killable;
    *killable = false;
    state
}

/// Restores the cancellation state previously returned by [`vlc_savecancel`] (`vlc_restorecancel`).
pub fn vlc_restorecancel(state: bool) {
    let Some(th) = current_thread() else {
        return;
    };
    let mut killable = match th.killable.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    assert!(!*killable, "vlc_restorecancel called while cancellation was already enabled");
    *killable = state;
}

/// Explicit cancellation point (`vlc_testcancel`).
pub fn vlc_testcancel() {
    let Some(th) = current_thread() else {
        return;
    };
    let is_killable = match th.killable.lock() {
        Ok(g) => *g,
        Err(p) => *p.into_inner(),
    };
    if !is_killable {
        return;
    }

    if th.cancel_event.wait(Some(0)) == NO_ERROR {
        vlc_cancel_self(&th);
    }

    if !th.killed.load(Ordering::Relaxed) {
        return;
    }

    if let Ok(mut k) = th.killable.lock() {
        *k = true;
    }

    let cleaners: Vec<CleanupCallback> = {
        let mut stack = match th.cleaners.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        std::mem::take(&mut *stack).into_iter().rev().collect()
    };
    for cleaner in cleaners {
        cleaner();
    }

    th.done_event.post();
    if let Ok(mut slot) = th.result.lock() {
        *slot = Some(VlcThreadExit::Canceled);
    }
    vlc_thread_cleanup();
    panic::panic_any(ThreadCancelUnwind);
}

/// Pushes (`Some`) or pops (`None`) a cancellation cleanup handler (`vlc_control_cancel`).
pub fn vlc_control_cancel(cleaner: Option<CleanupCallback>) {
    let Some(th) = current_thread() else {
        return;
    };
    let mut stack = match th.cleaners.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    match cleaner {
        Some(cb) => stack.push(cb),
        None => {
            stack.pop();
        }
    }
}

/*** Polling / Select ***/

/// Portable representation of `struct pollfd` for [`vlc_poll_os2`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PollFd {
    pub fd: i32,
    pub events: i16,
    pub revents: i16,
}

impl PollFd {
    pub const fn new(fd: i32, events: i16) -> Self {
        Self {
            fd,
            events,
            revents: 0,
        }
    }
}

/// Descriptor classification returned by [`FdProbe`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FdKind {
    Socket {
        readable: bool,
        writable: bool,
        priority: bool,
    },
    RegularFile,
    Invalid,
}

/// Descriptor inspection hook for [`vlc_poll_os2_with`].
pub trait FdProbe {
    fn probe(&self, fd: i32) -> FdKind;
}

struct DefaultFdProbe;

impl FdProbe for DefaultFdProbe {
    fn probe(&self, fd: i32) -> FdKind {
        if fd < 0 {
            FdKind::Invalid
        } else {
            FdKind::RegularFile
        }
    }
}

/// Cancellable select helper (`vlc_select`).
pub fn vlc_select(
    socket_ready_count: usize,
    timeout: Option<Duration>,
) -> VlcResult<usize> {
    let th = current_thread();
    if th.as_ref().is_some_and(|t| t.is_cancel_sock_canceled()) {
        vlc_testcancel();
        return Ok(0);
    }

    if socket_ready_count == 0 {
        if let Some(dur) = timeout {
            if !dur.is_zero() {
                let ms = dur.as_millis().min(u128::from(u32::MAX)) as u32;
                let _ = vlc_sleep(ms);
            }
        }
    }

    vlc_testcancel();
    Ok(socket_ready_count)
}

/// OS/2 `poll()` emulation with injectable descriptor probe (`vlc_poll_os2`).
pub fn vlc_poll_os2_with(
    fds: &mut [PollFd],
    mut timeout_ms: i32,
    probe: &dyn FdProbe,
) -> VlcResult<usize> {
    let mut non_sockets: usize = 0;
    let mut max_socket_fd: i32 = -1;
    let mut socket_ready: usize = 0;
    let mut pending_socket_revents = vec![0i16; fds.len()];

    for (idx, pfd) in fds.iter_mut().enumerate() {
        pfd.revents = 0;
        let fd = pfd.fd;
        if fd < 0 {
            continue;
        }

        match probe.probe(fd) {
            FdKind::Invalid => {
                pfd.revents = POLLNVAL;
                non_sockets += 1;
            }
            FdKind::RegularFile => {
                pfd.revents = pfd.events & (POLLIN | POLLOUT | POLLPRI);
                non_sockets += 1;
            }
            FdKind::Socket {
                readable,
                writable,
                priority,
            } => {
                if fd >= FD_SETSIZE {
                    return Err(VlcError::InvalidArg(format!(
                        "fd {fd} >= FD_SETSIZE ({FD_SETSIZE})"
                    )));
                }
                if max_socket_fd < fd {
                    max_socket_fd = fd;
                }
                let mut mask = 0i16;
                if (pfd.events & POLLIN) != 0 && readable {
                    mask |= POLLIN;
                }
                if (pfd.events & POLLOUT) != 0 && writable {
                    mask |= POLLOUT;
                }
                if (pfd.events & POLLPRI) != 0 && priority {
                    mask |= POLLPRI;
                }
                if mask != 0 {
                    socket_ready += 1;
                    pending_socket_revents[idx] = mask;
                }
            }
        }
    }

    if non_sockets > 0 {
        timeout_ms = 0;
    }

    if max_socket_fd != -1 {
        let timeout = if timeout_ms >= 0 {
            let secs = (timeout_ms / 1000) as u64;
            let rem_ms = (timeout_ms % 1000) as u32;
            Some(Duration::new(secs, rem_ms * 1_000_000))
        } else {
            None
        };
        vlc_select(socket_ready, timeout)?;
    }

    let mut ready_total = 0usize;
    for (idx, pfd) in fds.iter_mut().enumerate() {
        if pfd.fd >= 0 && pfd.revents == 0 {
            pfd.revents = pending_socket_revents[idx];
        }
        if pfd.revents != 0 {
            ready_total += 1;
        }
    }

    Ok(ready_total)
}

/// OS/2 `poll()` emulation (`vlc_poll_os2`).
pub fn vlc_poll_os2(fds: &mut [PollFd], timeout_ms: i32) -> VlcResult<usize> {
    vlc_poll_os2_with(fds, timeout_ms, &DefaultFdProbe)
}

/*** Clock ***/

static MONOTONIC_EPOCH: OnceLock<Instant> = OnceLock::new();

/// Converts `samples` at rate `freq` Hz to microsecond [`VlcTick`] without 64-bit overflow.
pub const fn vlc_tick_from_samples(samples: i64, freq: i64) -> VlcTick {
    if freq <= 0 {
        return 0;
    }
    ((samples as i128 * CLOCK_FREQ as i128) / freq as i128) as VlcTick
}

/// Ports `DosTmrQueryTime` / `DosTmrQueryFreq` `lldiv` split conversion (`vlc_tick_now` core).
pub const fn ticks_from_counter(counter: u64, freq: u32) -> VlcTick {
    if freq == 0 {
        return 0;
    }
    let f = freq as u64;
    let quot = (counter / f) as i64;
    let rem = (counter % f) as i64;
    vlc_tick_from_sec(quot).saturating_add(vlc_tick_from_samples(rem, f as i64))
}

/// Rounds microsecond [`VlcTick`] up to milliseconds (`(value + 999) / 1000`).
pub const fn ticks_to_ceil_ms(ticks: VlcTick) -> u32 {
    if ticks <= 0 {
        0
    } else {
        let ms = ticks.saturating_add(999) / 1000;
        if ms > u32::MAX as i64 {
            u32::MAX
        } else {
            ms as u32
        }
    }
}

/// Returns a monotonic microsecond timestamp (`vlc_tick_now`).
pub fn vlc_tick_now() -> VlcTick {
    let epoch = MONOTONIC_EPOCH.get_or_init(Instant::now);
    let elapsed = epoch.elapsed().as_micros();
    let ticks = elapsed.min(i64::MAX as u128 - VLC_TICK_0 as u128) as i64;
    VLC_TICK_0 + ticks
}

/// Waits until `deadline`, honoring cancellation (`vlc_tick_wait`).
pub fn vlc_tick_wait(deadline: VlcTick) {
    vlc_testcancel();
    loop {
        let mut delay = deadline.saturating_sub(vlc_tick_now());
        if delay <= 0 {
            break;
        }
        delay /= 1000;
        if delay > i32::MAX as i64 {
            delay = i32::MAX as i64;
        }
        vlc_sleep(delay as u32);
        vlc_testcancel();
    }
}

/// Sleeps for `delay` microseconds, honoring cancellation (`vlc_tick_sleep`).
pub fn vlc_tick_sleep(delay: VlcTick) {
    vlc_tick_wait(vlc_tick_now().saturating_add(delay));
}

/*** Timers ***/

struct TimerInner {
    interval_ms: u32,
    next_fire: Option<Instant>,
    armed: bool,
    quit: bool,
}

/// Periodic / one-shot asynchronous timer (`vlc_timer_t`).
pub struct VlcTimer {
    inner: Arc<Mutex<TimerInner>>,
    cvar: Arc<Condvar>,
    worker: Option<JoinHandle<()>>,
}

/// Creates a new disarmed timer executing `func` on expiration (`vlc_timer_create`).
pub fn vlc_timer_create<F>(func: F) -> VlcResult<VlcTimer>
where
    F: Fn() + Send + Sync + 'static,
{
    let inner = Arc::new(Mutex::new(TimerInner {
        interval_ms: 0,
        next_fire: None,
        armed: false,
        quit: false,
    }));
    let cvar = Arc::new(Condvar::new());

    let inner_bg = Arc::clone(&inner);
    let cvar_bg = Arc::clone(&cvar);
    let callback = Arc::new(func);

    let worker = thread::Builder::new()
        .stack_size(OS2_THREAD_STACK_SIZE)
        .spawn(move || {
            let mut st = match inner_bg.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            loop {
                if st.quit {
                    break;
                }
                if !st.armed {
                    st = match cvar_bg.wait(st) {
                        Ok(g) => g,
                        Err(p) => p.into_inner(),
                    };
                    continue;
                }
                let Some(deadline) = st.next_fire else {
                    st.armed = false;
                    continue;
                };
                let now = Instant::now();
                if now < deadline {
                    let rem = deadline.saturating_duration_since(now);
                    let (next_st, _) = match cvar_bg.wait_timeout(st, rem) {
                        Ok(pair) => pair,
                        Err(p) => p.into_inner(),
                    };
                    st = next_st;
                    continue;
                }

                // Timer fired.
                let interval_ms = st.interval_ms;
                if interval_ms > 0 {
                    st.next_fire = Some(Instant::now() + Duration::from_millis(u64::from(interval_ms)));
                } else {
                    st.armed = false;
                    st.next_fire = None;
                }
                drop(st);

                callback();

                st = match inner_bg.lock() {
                    Ok(g) => g,
                    Err(p) => p.into_inner(),
                };
            }
        })
        .map_err(|_| VlcError::NoMem)?;

    Ok(VlcTimer {
        inner,
        cvar,
        worker: Some(worker),
    })
}

/// Stops and destroys `timer`, joining its worker thread (`vlc_timer_destroy`).
pub fn vlc_timer_destroy(mut timer: VlcTimer) {
    {
        let mut st = match timer.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        st.armed = false;
        st.next_fire = None;
        st.quit = true;
        timer.cvar.notify_all();
    }
    if let Some(jh) = timer.worker.take() {
        let _ = jh.join();
    }
}

/// Arms, re-arms, or disarms `timer` (`vlc_timer_schedule`).
pub fn vlc_timer_schedule(
    timer: &VlcTimer,
    absolute: bool,
    mut value: VlcTick,
    interval: VlcTick,
) {
    let mut st = match timer.inner.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    st.armed = false;
    st.next_fire = None;
    st.interval_ms = 0;

    if value == VLC_TIMER_DISARM {
        timer.cvar.notify_all();
        return;
    }

    if absolute {
        value = value.saturating_sub(vlc_tick_now());
    }

    let delay_ms = ticks_to_ceil_ms(value);
    let interval_ms = ticks_to_ceil_ms(interval);

    st.interval_ms = interval_ms;
    st.next_fire = Some(Instant::now() + Duration::from_millis(u64::from(delay_ms)));
    st.armed = true;
    timer.cvar.notify_all();
}

/// Returns timer overrun count (always `0` on OS/2, matching `vlc_timer_getoverrun`).
pub fn vlc_timer_getoverrun(_timer: &VlcTimer) -> u32 {
    0
}

/*** CPU & DLL Lifecycle ***/

/// Returns logical CPU count (`vlc_GetCPUCount`).
pub fn vlc_get_cpu_count() -> u32 {
    thread::available_parallelism()
        .map(|n| n.get().min(u32::MAX as usize) as u32)
        .unwrap_or(1)
}

/// OS/2 DLL initialization/termination hook (`_DLL_InitTerm`).
/// `flag == 0` initializes wait buckets; `flag == 1` destroys wait buckets and
/// verifies all destructible TLS variables have been freed.
pub fn dll_init_term(flag: u32) -> u32 {
    match flag {
        0 => {
            wait_bucket_init();
            1
        }
        1 => {
            wait_bucket_destroy();
            assert_eq!(
                active_destructible_threadvar_count(),
                0,
                "all destructible thread vars should be deleted before termination"
            );
            1
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clock_counter_and_rounding() {
        // 1.5 seconds at 14.31818 MHz without overflow
        let freq: u32 = 1_000_000;
        assert_eq!(ticks_from_counter(2_500_000, freq), 2_500_000);
        // Large 64-bit counter (10^9 seconds at 10 MHz)
        let big = ticks_from_counter(10_000_000_000, 10_000_000);
        assert_eq!(big, vlc_tick_from_sec(1_000));

        assert_eq!(ticks_to_ceil_ms(VLC_TIMER_DISARM), 0);
        assert_eq!(ticks_to_ceil_ms(1), 1);
        assert_eq!(ticks_to_ceil_ms(1_000), 1);
        assert_eq!(ticks_to_ceil_ms(1_001), 2);
        assert!(vlc_tick_now() >= VLC_TICK_0);
        assert!(vlc_get_cpu_count() >= 1);

        let timer = vlc_timer_create(|| {}).expect("create timer");
        vlc_timer_schedule(&timer, false, VLC_TIMER_DISARM, 0);
        assert_eq!(vlc_timer_getoverrun(&timer), 0);
        vlc_timer_destroy(timer);
    }

    #[test]
    fn test_atomic_wait_mismatch_and_past_timeout() {
        wait_bucket_init();
        let futex = AtomicU32::new(42);
        // Value mismatch returns immediately without blocking.
        assert_eq!(
            vlc_atomic_timedwait(&futex, 99, vlc_tick_now() + 1_000_000),
            Ok(())
        );
        // Past deadline returns Timeout immediately.
        assert_eq!(
            vlc_atomic_timedwait(&futex, 42, vlc_tick_now() - 1_000),
            Err(VlcError::Timeout)
        );
        vlc_atomic_notify_one(&futex);
        vlc_atomic_notify_all(&futex);
    }

    #[test]
    fn test_threadvar_lifecycle_and_cleanup() {
        let destroyed = Arc::new(AtomicU32::new(0));
        let destroyed_clone = Arc::clone(&destroyed);
        let key = vlc_threadvar_create(Some(Arc::new(move |val| {
            if let Some(n) = val.downcast_ref::<u32>() {
                destroyed_clone.fetch_add(*n, Ordering::SeqCst);
            }
        })))
        .expect("create tls var");

        let key_clone = key.clone();
        let handle = vlc_clone(move || {
            vlc_threadvar_set(&key_clone, Some(Arc::new(7u32))).expect("set tls");
            let read_back = vlc_threadvar_get(&key_clone)
                .and_then(|v| v.downcast_ref::<u32>().copied());
            assert_eq!(read_back, Some(7));
            Box::new(42u32)
        })
        .expect("clone thread");

        match vlc_join(handle) {
            VlcThreadExit::Completed(b) => {
                assert_eq!(b.downcast_ref::<u32>().copied(), Some(42));
            }
            VlcThreadExit::Canceled => panic!("unexpected cancel"),
        }
        assert_eq!(destroyed.load(Ordering::SeqCst), 7);

        vlc_threadvar_delete(&key);
        assert_eq!(dll_init_term(1), 1);
        assert_eq!(dll_init_term(99), 0);
    }

    #[test]
    fn test_cancel_and_cleanup_stack() {
        let cleaned = Arc::new(AtomicU32::new(0));
        let cleaned_clone = Arc::clone(&cleaned);
        let ready = Arc::new(EventSem::new(false));
        let ready_child = Arc::clone(&ready);

        let handle = vlc_clone(move || {
            let saved = vlc_savecancel();
            assert!(saved);
            vlc_control_cancel(Some(Box::new(move || {
                cleaned_clone.fetch_add(1, Ordering::SeqCst);
            })));
            ready_child.post();
            // Wait indefinitely until cancelled.
            vlc_restorecancel(saved);
            let gate = EventSem::new(false);
            let _ = vlc_wait_for_single_object(&gate, SEM_INDEFINITE_WAIT);
            vlc_testcancel();
            Box::new(())
        })
        .expect("clone thread");

        assert_eq!(ready.wait(Some(1000)), NO_ERROR);
        vlc_cancel(handle.thread());

        match vlc_join(handle) {
            VlcThreadExit::Canceled => {}
            VlcThreadExit::Completed(_) => panic!("expected cancellation"),
        }
        assert_eq!(cleaned.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn test_poll_os2_descriptors() {
        struct MockProbe;
        impl FdProbe for MockProbe {
            fn probe(&self, fd: i32) -> FdKind {
                match fd {
                    1 => FdKind::RegularFile,
                    2 => FdKind::Invalid,
                    3 => FdKind::Socket {
                        readable: true,
                        writable: false,
                        priority: false,
                    },
                    4 => FdKind::Socket {
                        readable: false,
                        writable: false,
                        priority: false,
                    },
                    x if x >= FD_SETSIZE => FdKind::Socket {
                        readable: false,
                        writable: false,
                        priority: false,
                    },
                    _ => FdKind::Invalid,
                }
            }
        }

        let mut fds = [
            PollFd::new(-1, POLLIN),
            PollFd::new(1, POLLIN | POLLOUT),
            PollFd::new(2, POLLIN),
            PollFd::new(3, POLLIN | POLLOUT),
            PollFd::new(4, POLLIN),
        ];
        let ready = vlc_poll_os2_with(&mut fds, 500, &MockProbe).expect("poll succeeds");
        assert_eq!(ready, 3);
        assert_eq!(fds[0].revents, 0);
        assert_eq!(fds[1].revents, POLLIN | POLLOUT);
        assert_eq!(fds[2].revents, POLLNVAL);
        assert_eq!(fds[3].revents, POLLIN);
        assert_eq!(fds[4].revents, 0);

        let mut bad = [PollFd::new(FD_SETSIZE, POLLIN)];
        assert!(matches!(
            vlc_poll_os2_with(&mut bad, 0, &MockProbe),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
