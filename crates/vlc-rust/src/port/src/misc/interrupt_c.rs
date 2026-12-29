//! Pure-Rust port of `videolan/vlc` `src/misc/interrupt.c` (and `src/misc/interrupt.h` /
//! `include/vlc_interrupt.h`).
//!
//! Copyright (C) 2015 Rémi Denis-Courmont
//! Copyright (C) 2023 Videolabs
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::{self, IoSlice, IoSliceMut, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};
use std::thread;
use std::time::{Duration, Instant};

use crate::prelude::*;

/// POSIX `EINTR` status code returned by interruptible waits when interrupted.
pub const EINTR: i32 = 4;

/// Poll event flags matching `<poll.h>`.
pub const POLLIN: u16 = 0x0001;
pub const POLLPRI: u16 = 0x0002;
pub const POLLOUT: u16 = 0x0004;
pub const POLLERR: u16 = 0x0008;
pub const POLLHUP: u16 = 0x0010;
pub const POLLNVAL: u16 = 0x0020;

/// Socket message flags matching `<sys/socket.h>`.
pub const MSG_OOB: i32 = 0x1;
pub const MSG_PEEK: i32 = 0x2;
pub const MSG_EOR: i32 = 0x8;

static PROCESS_EPOCH: OnceLock<Instant> = OnceLock::new();
static NEXT_WAKER_ID: AtomicUsize = AtomicUsize::new(1);
static NEXT_FORWARD_ID: AtomicUsize = AtomicUsize::new(1);

thread_local! {
    static VLC_INTERRUPT_VAR: RefCell<Option<Arc<VlcInterrupt>>> = const { RefCell::new(None) };
}

/// Returns the current monotonic VLC tick in microseconds (`vlc_tick_now()`).
pub fn vlc_tick_now() -> VlcTick {
    let epoch = PROCESS_EPOCH.get_or_init(Instant::now);
    let elapsed = Instant::now().saturating_duration_since(*epoch);
    let us = i64::try_from(elapsed.as_micros()).unwrap_or(i64::MAX - VLC_TICK_0);
    VLC_TICK_0.saturating_add(us)
}

/// Sleeps until the monotonic timestamp `deadline` (`vlc_tick_wait()`).
pub fn vlc_tick_wait(deadline: VlcTick) {
    loop {
        let now = vlc_tick_now();
        if now >= deadline {
            break;
        }
        let remaining_us = (deadline - now) as u64;
        thread::sleep(Duration::from_micros(remaining_us));
    }
}

/// Converts an integer interrupt status (`0` or `EINTR`) into `VlcResult<()>`.
pub fn i11e_status_to_vlc_result(code: i32) -> VlcResult<()> {
    match code {
        0 => Ok(()),
        EINTR => Err(VlcError::Io("interrupted (EINTR)".to_string())),
        other => Err(VlcError::Generic(format!("interrupt status {other}"))),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CallbackTag {
    Generic,
    Sem,
    Wait,
    Forward(usize),
    Poll,
}

type InterruptCallback = Arc<dyn Fn() + Send + Sync>;

struct InterruptState {
    interrupted: bool,
    callback: Option<InterruptCallback>,
    callback_tag: Option<CallbackTag>,
}

/// Interruption context (`struct vlc_interrupt` / `vlc_interrupt_t`).
pub struct VlcInterrupt {
    state: Mutex<InterruptState>,
    killed: AtomicBool,
}

impl Default for VlcInterrupt {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for VlcInterrupt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        f.debug_struct("VlcInterrupt")
            .field("interrupted", &state.interrupted)
            .field("killed", &self.killed.load(Ordering::SeqCst))
            .field("has_callback", &state.callback.is_some())
            .finish()
    }
}

impl VlcInterrupt {
    /// Creates an initialized interruption context.
    pub fn new() -> Self {
        Self {
            state: Mutex::new(InterruptState {
                interrupted: false,
                callback: None,
                callback_tag: None,
            }),
            killed: AtomicBool::new(false),
        }
    }

    /// Returns `true` if `vlc_interrupt_kill` has been called on this context.
    pub fn is_killed(&self) -> bool {
        self.killed.load(Ordering::SeqCst)
    }

    /// Returns `true` if an interruption is currently pending on this context.
    pub fn is_interrupted(&self) -> bool {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.interrupted
    }

    /// Raises an interruption on this context (`vlc_interrupt_raise()`).
    pub fn raise(&self) {
        vlc_interrupt_raise(self);
    }

    /// Marks this context as killed and raises an interruption (`vlc_interrupt_kill()`).
    pub fn kill(&self) {
        vlc_interrupt_kill(self);
    }
}

/// Initializes an interruption context (`vlc_interrupt_init()`).
pub fn vlc_interrupt_init(ctx: &VlcInterrupt) {
    let mut state = ctx.state.lock().unwrap_or_else(|e| e.into_inner());
    state.interrupted = false;
    state.callback = None;
    state.callback_tag = None;
    ctx.killed.store(false, Ordering::SeqCst);
}

/// Allocates and initializes an interruption context (`vlc_interrupt_create()`).
pub fn vlc_interrupt_create() -> Arc<VlcInterrupt> {
    Arc::new(VlcInterrupt::new())
}

/// Deinitializes an interruption context (`vlc_interrupt_deinit()`).
///
/// The context must have no registered callback and shall no longer be used.
pub fn vlc_interrupt_deinit(ctx: &VlcInterrupt) {
    let state = ctx.state.lock().unwrap_or_else(|e| e.into_inner());
    assert!(
        state.callback.is_none(),
        "vlc_interrupt_deinit called while callback is still registered"
    );
}

/// Deinitializes and drops an interruption context (`vlc_interrupt_destroy()`).
pub fn vlc_interrupt_destroy(ctx: Arc<VlcInterrupt>) {
    vlc_interrupt_deinit(&ctx);
    drop(ctx);
}

/// Raises an interruption through `ctx`, invoking any registered wake callback
/// under the context lock (`vlc_interrupt_raise()`).
pub fn vlc_interrupt_raise(ctx: &VlcInterrupt) {
    let mut state = ctx.state.lock().unwrap_or_else(|e| e.into_inner());
    state.interrupted = true;
    if let Some(ref cb) = state.callback {
        cb();
    }
}

/// Sets the interruption context for the calling thread and returns the
/// previous context (`vlc_interrupt_set()`).
pub fn vlc_interrupt_set(newctx: Option<Arc<VlcInterrupt>>) -> Option<Arc<VlcInterrupt>> {
    VLC_INTERRUPT_VAR.with(|cell| cell.replace(newctx))
}

/// Returns the interruption context currently attached to the calling thread.
pub fn vlc_interrupt_current() -> Option<Arc<VlcInterrupt>> {
    VLC_INTERRUPT_VAR.with(|cell| cell.borrow().clone())
}

/// RAII guard that attaches an interruption context for the current scope and
/// restores the previous context on drop.
pub struct VlcInterruptGuard {
    previous: Option<Arc<VlcInterrupt>>,
}

impl VlcInterruptGuard {
    /// Attaches `ctx` to the calling thread, saving the previous context.
    pub fn new(ctx: Option<Arc<VlcInterrupt>>) -> Self {
        Self {
            previous: vlc_interrupt_set(ctx),
        }
    }
}

impl Drop for VlcInterruptGuard {
    fn drop(&mut self) {
        vlc_interrupt_set(self.previous.take());
    }
}

fn assert_current_ctx(ctx: &Arc<VlcInterrupt>) {
    let is_current = VLC_INTERRUPT_VAR.with(|cell| {
        cell.borrow()
            .as_ref()
            .is_some_and(|cur| Arc::ptr_eq(cur, ctx))
    });
    assert!(is_current, "interrupt context does not match calling thread");
}

/// Prepares `ctx` to enter an interruptible wait (`vlc_interrupt_prepare()`).
fn vlc_interrupt_prepare_tagged(
    ctx: &Arc<VlcInterrupt>,
    cb: InterruptCallback,
    tag: CallbackTag,
) {
    assert_current_ctx(ctx);

    let mut state = ctx.state.lock().unwrap_or_else(|e| e.into_inner());
    assert!(
        state.callback.is_none(),
        "vlc_interrupt_prepare called with callback already registered"
    );
    state.callback = Some(Arc::clone(&cb));
    state.callback_tag = Some(tag);

    if state.interrupted {
        cb();
    }
}

/// Cleans up after an interruptible wait (`vlc_interrupt_finish()`).
///
/// Waits for any ongoing callback invocation to finish under the context lock,
/// clears the callback, and returns `EINTR` if an interruption occurred or `0`
/// otherwise.
fn vlc_interrupt_finish(ctx: &Arc<VlcInterrupt>) -> i32 {
    assert_current_ctx(ctx);

    let mut ret = 0;
    let mut state = ctx.state.lock().unwrap_or_else(|e| e.into_inner());
    state.callback = None;
    state.callback_tag = None;
    if state.interrupted {
        ret = EINTR;
        state.interrupted = false;
    }
    ret
}

struct InterruptCleanupGuard {
    ctx: Option<Arc<VlcInterrupt>>,
}

impl InterruptCleanupGuard {
    fn new(ctx: Arc<VlcInterrupt>) -> Self {
        Self { ctx: Some(ctx) }
    }

    fn finish(mut self) -> i32 {
        if let Some(ctx) = self.ctx.take() {
            vlc_interrupt_finish(&ctx)
        } else {
            0
        }
    }
}

impl Drop for InterruptCleanupGuard {
    fn drop(&mut self) {
        if let Some(ctx) = self.ctx.take() {
            let _ = vlc_interrupt_finish(&ctx);
        }
    }
}

/// Registers a custom interrupt handler for the calling thread
/// (`vlc_interrupt_register()`).
///
/// If the calling thread has no interruption context, this is a no-op.
pub fn vlc_interrupt_register(cb: InterruptCallback) {
    if let Some(ctx) = vlc_interrupt_current() {
        vlc_interrupt_prepare_tagged(&ctx, cb, CallbackTag::Generic);
    }
}

/// Convenience wrapper for `vlc_interrupt_register()` accepting any closure.
pub fn vlc_interrupt_register_fn<F>(cb: F)
where
    F: Fn() + Send + Sync + 'static,
{
    vlc_interrupt_register(Arc::new(cb));
}

/// Unregisters the custom interrupt handler for the calling thread
/// (`vlc_interrupt_unregister()`).
///
/// Returns `EINTR` if an interruption occurred, or `0` otherwise.
pub fn vlc_interrupt_unregister() -> i32 {
    match vlc_interrupt_current() {
        Some(ctx) => vlc_interrupt_finish(&ctx),
        None => 0,
    }
}

/// Marks `ctx` as killed (irreversible) and raises an interruption
/// (`vlc_interrupt_kill()`).
pub fn vlc_interrupt_kill(ctx: &VlcInterrupt) {
    ctx.killed.store(true, Ordering::SeqCst);
    vlc_interrupt_raise(ctx);
}

/// Returns `true` if the calling thread's interruption context has been killed
/// (`vlc_killed()`).
pub fn vlc_killed() -> bool {
    VLC_INTERRUPT_VAR.with(|cell| {
        cell.borrow()
            .as_ref()
            .is_some_and(|ctx| ctx.killed.load(Ordering::SeqCst))
    })
}

/// Pure-Rust counting semaphore (`vlc_sem_t`) supporting interruptible waits.
#[derive(Debug)]
pub struct VlcSem {
    count: Mutex<usize>,
    cond: Condvar,
}

impl Default for VlcSem {
    fn default() -> Self {
        Self::new(0)
    }
}

impl VlcSem {
    /// Creates a new semaphore with `initial` permits.
    pub fn new(initial: usize) -> Self {
        Self {
            count: Mutex::new(initial),
            cond: Condvar::new(),
        }
    }

    /// Creates a new `Arc`-wrapped semaphore with `initial` permits.
    pub fn new_shared(initial: usize) -> Arc<Self> {
        Arc::new(Self::new(initial))
    }

    /// Increments the semaphore count and wakes one waiting thread (`vlc_sem_post()`).
    pub fn post(&self) {
        let mut count = self.count.lock().unwrap_or_else(|e| e.into_inner());
        *count = count.saturating_add(1);
        self.cond.notify_one();
    }

    /// Decrements the semaphore count, blocking until a permit is available
    /// (`vlc_sem_wait()`).
    pub fn wait(&self) {
        let mut count = self.count.lock().unwrap_or_else(|e| e.into_inner());
        while *count == 0 {
            count = self.cond.wait(count).unwrap_or_else(|e| e.into_inner());
        }
        *count -= 1;
    }

    /// Attempts to decrement the semaphore count without blocking.
    pub fn try_wait(&self) -> bool {
        let mut count = self.count.lock().unwrap_or_else(|e| e.into_inner());
        if *count > 0 {
            *count -= 1;
            true
        } else {
            false
        }
    }

    /// Waits up to `timeout` for a permit, returning `true` if acquired.
    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut count = self.count.lock().unwrap_or_else(|e| e.into_inner());
        while *count == 0 {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let (guard, res) = self
                .cond
                .wait_timeout(count, deadline - now)
                .unwrap_or_else(|e| e.into_inner());
            count = guard;
            if res.timed_out() && *count == 0 {
                return false;
            }
        }
        *count -= 1;
        true
    }

    /// Returns the current permit count.
    pub fn count(&self) -> usize {
        *self.count.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Interruptible variant of `VlcSem::wait()` (`vlc_sem_wait_i11e()`).
///
/// Returns `EINTR` if interrupted, or `0` otherwise.
pub fn vlc_sem_wait_i11e(sem: &Arc<VlcSem>) -> i32 {
    let Some(ctx) = vlc_interrupt_current() else {
        sem.wait();
        return 0;
    };

    let sem_wake = Arc::clone(sem);
    vlc_interrupt_prepare_tagged(
        &ctx,
        Arc::new(move || sem_wake.post()),
        CallbackTag::Sem,
    );

    let guard = InterruptCleanupGuard::new(ctx);
    sem.wait();
    guard.finish()
}

/// Interruptible variant of `vlc_tick_wait()` (`vlc_mwait_i11e()`).
///
/// Waits until `deadline` or until the calling thread's interruption context
/// is raised. Returns `EINTR` if interrupted, `0` once `deadline` is reached.
pub fn vlc_mwait_i11e(deadline: VlcTick) -> i32 {
    let Some(ctx) = vlc_interrupt_current() else {
        vlc_tick_wait(deadline);
        return 0;
    };

    let wait = Arc::new(Condvar::new());
    let wait_wake = Arc::clone(&wait);
    vlc_interrupt_prepare_tagged(
        &ctx,
        Arc::new(move || wait_wake.notify_one()),
        CallbackTag::Wait,
    );

    let cleanup = InterruptCleanupGuard::new(Arc::clone(&ctx));
    {
        let mut state = ctx.state.lock().unwrap_or_else(|e| e.into_inner());
        while !state.interrupted {
            let now = vlc_tick_now();
            if now >= deadline {
                break;
            }
            let remaining = Duration::from_micros((deadline - now) as u64);
            let (new_state, wait_res) = wait
                .wait_timeout(state, remaining)
                .unwrap_or_else(|e| e.into_inner());
            state = new_state;
            if wait_res.timed_out() {
                break;
            }
        }
    }
    cleanup.finish()
}

/// Interruptible variant of `vlc_tick_sleep()` (`vlc_msleep_i11e()`).
///
/// Waits for `delay` microseconds or until interrupted. Returns `EINTR` if
/// interrupted, `0` once the timeout expires.
pub fn vlc_msleep_i11e(delay: VlcTick) -> i32 {
    vlc_mwait_i11e(vlc_tick_now().saturating_add(delay))
}

/// State token for `vlc_interrupt_forward_start()` /
/// `vlc_interrupt_forward_stop()`, replacing C's `void *data[2]`.
#[derive(Debug, Default)]
pub struct VlcInterruptForward {
    to: Option<Arc<VlcInterrupt>>,
    from: Option<Arc<VlcInterrupt>>,
    id: usize,
}

impl VlcInterruptForward {
    /// Creates an empty forwarding token.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the target interruption context if forwarding is active.
    pub fn target(&self) -> Option<&Arc<VlcInterrupt>> {
        self.to.as_ref()
    }

    /// Returns the source interruption context if forwarding is active.
    pub fn source(&self) -> Option<&Arc<VlcInterrupt>> {
        self.from.as_ref()
    }
}

/// Enables forwarding of interruptions from the calling thread's context to
/// `to` (`vlc_interrupt_forward_start()`).
pub fn vlc_interrupt_forward_start(to: &Arc<VlcInterrupt>, data: &mut VlcInterruptForward) {
    data.to = None;
    data.from = None;
    data.id = 0;

    let Some(from) = vlc_interrupt_current() else {
        return;
    };

    assert!(
        !Arc::ptr_eq(&from, to),
        "cannot forward interruption context to itself"
    );

    let id = NEXT_FORWARD_ID.fetch_add(1, Ordering::Relaxed);
    data.to = Some(Arc::clone(to));
    data.from = Some(Arc::clone(&from));
    data.id = id;

    let to_target = Arc::clone(to);
    let from_weak = Arc::downgrade(&from);
    vlc_interrupt_prepare_tagged(
        &from,
        Arc::new(move || {
            let killed = from_weak
                .upgrade()
                .is_some_and(|src| src.killed.load(Ordering::SeqCst));
            if killed {
                vlc_interrupt_kill(&to_target);
            } else {
                vlc_interrupt_raise(&to_target);
            }
        }),
        CallbackTag::Forward(id),
    );
}

/// Undoes `vlc_interrupt_forward_start()` (`vlc_interrupt_forward_stop()`).
///
/// Returns `EINTR` if an interruption was raised on the calling thread's
/// context, or `0` otherwise.
pub fn vlc_interrupt_forward_stop(data: &mut VlcInterruptForward) -> i32 {
    let Some(from) = data.from.take() else {
        return 0;
    };
    let expected_id = data.id;
    data.to = None;
    data.id = 0;

    {
        let state = from.state.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(
            state.callback_tag,
            Some(CallbackTag::Forward(expected_id)),
            "mismatched callback on vlc_interrupt_forward_stop"
        );
    }

    vlc_interrupt_finish(&from)
}

/// Descriptor entry matching `struct pollfd`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PollFd {
    pub fd: i32,
    pub events: u16,
    pub revents: u16,
}

#[derive(Debug, Default)]
struct WakeState {
    interrupt_woken: bool,
    source_woken: bool,
}

/// Synchronization primitive used to wake `vlc_poll_i11e_requests()` from
/// either `VlcInterrupt` or a `PollSource`.
#[derive(Debug)]
pub struct WakeSignal {
    id: usize,
    state: Mutex<WakeState>,
    cond: Condvar,
}

impl Default for WakeSignal {
    fn default() -> Self {
        Self::new()
    }
}

impl WakeSignal {
    /// Creates a new `WakeSignal`.
    pub fn new() -> Self {
        Self {
            id: NEXT_WAKER_ID.fetch_add(1, Ordering::Relaxed),
            state: Mutex::new(WakeState::default()),
            cond: Condvar::new(),
        }
    }

    /// Returns the unique identifier of this wake signal.
    pub fn id(&self) -> usize {
        self.id
    }

    /// Signals that an interrupt occurred.
    pub fn notify_interrupt(&self) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.interrupt_woken = true;
        self.cond.notify_all();
    }

    /// Signals that a poll source changed readiness state.
    pub fn notify_source(&self) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.source_woken = true;
        self.cond.notify_all();
    }

    /// Returns `true` if `notify_interrupt()` was called.
    pub fn is_interrupt_woken(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .interrupt_woken
    }

    /// Waits up to `timeout` (or indefinitely if `None`) for either an
    /// interrupt or a source readiness wakeup. Returns `true` if woken by a
    /// signal, `false` on timeout.
    pub fn wait(&self, timeout: Option<Duration>) -> bool {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.interrupt_woken {
            return true;
        }
        if st.source_woken {
            st.source_woken = false;
            return true;
        }
        match timeout {
            None => {
                while !st.interrupt_woken && !st.source_woken {
                    st = self.cond.wait(st).unwrap_or_else(|e| e.into_inner());
                }
                st.source_woken = false;
                true
            }
            Some(dur) => {
                let deadline = Instant::now() + dur;
                while !st.interrupt_woken && !st.source_woken {
                    let now = Instant::now();
                    if now >= deadline {
                        return false;
                    }
                    let (guard, res) = self
                        .cond
                        .wait_timeout(st, deadline - now)
                        .unwrap_or_else(|e| e.into_inner());
                    st = guard;
                    if res.timed_out() && !st.interrupt_woken && !st.source_woken {
                        return false;
                    }
                }
                st.source_woken = false;
                true
            }
        }
    }
}

/// Trait implemented by safe I/O endpoints that support interruptible polling.
pub trait PollSource {
    /// Returns the currently active `POLL*` events matching `requested`.
    fn poll_events(&self, requested: u16) -> u16;

    /// Registers a `WakeSignal` to be notified on readiness changes.
    fn register_waker(&self, waker: &Arc<WakeSignal>);

    /// Unregisters a previously registered `WakeSignal` by `id`.
    fn unregister_waker(&self, id: usize);
}

/// Poll request pairing a `PollSource` with requested and returned event masks.
pub struct PollRequest<'a> {
    pub source: &'a dyn PollSource,
    pub events: u16,
    pub revents: u16,
}

impl<'a> PollRequest<'a> {
    /// Creates a new poll request for `source` with `events`.
    pub fn new(source: &'a dyn PollSource, events: u16) -> Self {
        Self {
            source,
            events,
            revents: 0,
        }
    }
}

struct SourceWakerGuard<'a, 'b> {
    requests: &'a mut [PollRequest<'b>],
    waker_id: usize,
}

impl<'a, 'b> Drop for SourceWakerGuard<'a, 'b> {
    fn drop(&mut self) {
        for req in self.requests.iter() {
            req.source.unregister_waker(self.waker_id);
        }
    }
}

fn interrupted_io_error() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, "VLC I/O interrupted (EINTR)")
}

/// Interruptible variant of `poll()` over a slice of `PollFd` entries
/// (`vlc_poll_i11e()`).
///
/// Without OS raw-fd `poll(2)`, this awaits timeout or `VlcInterrupt` wakeup
/// (returning `Err(Interrupted)` on interruption or `Ok(0)` on timeout). For
/// full event-driven readiness multiplexing on pure-Rust endpoints, use
/// [`vlc_poll_i11e_requests`].
pub fn vlc_poll_i11e(fds: &mut [PollFd], timeout_ms: i32) -> io::Result<usize> {
    for fd in fds.iter_mut() {
        fd.revents = 0;
    }

    let timeout = if timeout_ms < 0 {
        None
    } else {
        Some(Duration::from_millis(timeout_ms as u64))
    };

    let Some(ctx) = vlc_interrupt_current() else {
        if let Some(dur) = timeout {
            if !dur.is_zero() {
                thread::sleep(dur);
            }
        }
        return Ok(0);
    };

    let wake = Arc::new(WakeSignal::new());
    let wake_cb = Arc::clone(&wake);
    vlc_interrupt_prepare_tagged(
        &ctx,
        Arc::new(move || wake_cb.notify_interrupt()),
        CallbackTag::Poll,
    );
    let cleanup = InterruptCleanupGuard::new(ctx);

    if timeout != Some(Duration::ZERO) {
        let _ = wake.wait(timeout);
    }

    if cleanup.finish() == EINTR {
        Err(interrupted_io_error())
    } else {
        Ok(0)
    }
}

/// Interruptible readiness poll over pure-Rust [`PollRequest`] sources.
pub fn vlc_poll_i11e_requests(
    requests: &mut [PollRequest<'_>],
    timeout_ms: i32,
) -> io::Result<usize> {
    let ctx = vlc_interrupt_current();
    let wake = Arc::new(WakeSignal::new());
    let waker_id = wake.id();

    let cleanup = if let Some(ref c) = ctx {
        let wake_cb = Arc::clone(&wake);
        vlc_interrupt_prepare_tagged(
            c,
            Arc::new(move || wake_cb.notify_interrupt()),
            CallbackTag::Poll,
        );
        Some(InterruptCleanupGuard::new(Arc::clone(c)))
    } else {
        None
    };

    for req in requests.iter() {
        req.source.register_waker(&wake);
    }
    let guard = SourceWakerGuard { requests, waker_id };

    let deadline = if timeout_ms < 0 {
        None
    } else {
        Some(Instant::now() + Duration::from_millis(timeout_ms as u64))
    };

    let mut ready_count = 0usize;
    loop {
        if wake.is_interrupt_woken() {
            break;
        }

        ready_count = 0;
        for req in guard.requests.iter_mut() {
            let rev = req.source.poll_events(req.events);
            req.revents = rev;
            if rev != 0 {
                ready_count += 1;
            }
        }

        if ready_count > 0 || timeout_ms == 0 {
            break;
        }

        let remaining = match deadline {
            None => None,
            Some(dl) => {
                let now = Instant::now();
                if now >= dl {
                    break;
                }
                Some(dl - now)
            }
        };

        if !wake.wait(remaining) {
            // Re-scan once after timeout before returning.
            ready_count = 0;
            for req in guard.requests.iter_mut() {
                let rev = req.source.poll_events(req.events);
                req.revents = rev;
                if rev != 0 {
                    ready_count += 1;
                }
            }
            break;
        }
    }

    drop(guard);

    if let Some(c) = cleanup {
        if c.finish() == EINTR {
            return Err(interrupted_io_error());
        }
    }

    Ok(ready_count)
}

fn vlc_poll_file<P: PollSource>(source: &P, mask: u16) -> io::Result<u16> {
    let mut reqs = [PollRequest::new(source, mask)];
    let _ = vlc_poll_i11e_requests(&mut reqs, -1)?;
    Ok(reqs[0].revents)
}

fn notify_wakers(wakers: &mut Vec<(usize, Weak<WakeSignal>)>) {
    wakers.retain(|(_, w)| {
        if let Some(sig) = w.upgrade() {
            sig.notify_source();
            true
        } else {
            false
        }
    });
}

#[derive(Debug)]
struct PipeShared {
    buf: VecDeque<u8>,
    capacity: usize,
    readers: usize,
    writers: usize,
    wakers: Vec<(usize, Weak<WakeSignal>)>,
}

#[derive(Debug)]
struct PipeState {
    shared: Mutex<PipeShared>,
    cond: Condvar,
}

/// Safe in-memory readable pipe endpoint supporting `Read`, `read_vectored`,
/// and [`PollSource`].
#[derive(Debug)]
pub struct PipeReader {
    pipe: Arc<PipeState>,
    nonblocking: bool,
}

/// Safe in-memory writable pipe endpoint supporting `Write`, `write_vectored`,
/// and [`PollSource`].
#[derive(Debug)]
pub struct PipeWriter {
    pipe: Arc<PipeState>,
    nonblocking: bool,
}

/// Creates a connected `(PipeReader, PipeWriter)` pair with the given buffer
/// capacity in bytes (equivalent to `vlc_pipe()`).
pub fn pipe_pair(capacity: usize) -> (PipeReader, PipeWriter) {
    let cap = capacity.max(1);
    let pipe = Arc::new(PipeState {
        shared: Mutex::new(PipeShared {
            buf: VecDeque::with_capacity(cap),
            capacity: cap,
            readers: 1,
            writers: 1,
            wakers: Vec::new(),
        }),
        cond: Condvar::new(),
    });
    (
        PipeReader {
            pipe: Arc::clone(&pipe),
            nonblocking: false,
        },
        PipeWriter {
            pipe,
            nonblocking: false,
        },
    )
}

impl PipeReader {
    /// Enables or disables non-blocking mode on this reader.
    pub fn set_nonblocking(&mut self, nonblocking: bool) {
        self.nonblocking = nonblocking;
    }
}

impl PipeWriter {
    /// Enables or disables non-blocking mode on this writer.
    pub fn set_nonblocking(&mut self, nonblocking: bool) {
        self.nonblocking = nonblocking;
    }
}

impl Drop for PipeReader {
    fn drop(&mut self) {
        let mut st = self.pipe.shared.lock().unwrap_or_else(|e| e.into_inner());
        st.readers = st.readers.saturating_sub(1);
        self.pipe.cond.notify_all();
        notify_wakers(&mut st.wakers);
    }
}

impl Drop for PipeWriter {
    fn drop(&mut self) {
        let mut st = self.pipe.shared.lock().unwrap_or_else(|e| e.into_inner());
        st.writers = st.writers.saturating_sub(1);
        self.pipe.cond.notify_all();
        notify_wakers(&mut st.wakers);
    }
}

impl Read for PipeReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.read_vectored(&mut [IoSliceMut::new(buf)])
    }

    fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
        if bufs.iter().all(|b| b.is_empty()) {
            return Ok(0);
        }

        let mut st = self.pipe.shared.lock().unwrap_or_else(|e| e.into_inner());
        while st.buf.is_empty() {
            if st.writers == 0 {
                return Ok(0);
            }
            if self.nonblocking {
                return Err(io::Error::from(io::ErrorKind::WouldBlock));
            }
            st = self.pipe.cond.wait(st).unwrap_or_else(|e| e.into_inner());
        }

        let mut total = 0usize;
        for slice in bufs.iter_mut() {
            if st.buf.is_empty() {
                break;
            }
            let to_copy = slice.len().min(st.buf.len());
            for byte in slice.iter_mut().take(to_copy) {
                if let Some(b) = st.buf.pop_front() {
                    *byte = b;
                    total += 1;
                }
            }
        }

        if total > 0 {
            self.pipe.cond.notify_all();
            notify_wakers(&mut st.wakers);
        }
        Ok(total)
    }
}

impl Write for PipeWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.write_vectored(&[IoSlice::new(buf)])
    }

    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        if bufs.iter().all(|b| b.is_empty()) {
            return Ok(0);
        }

        let mut st = self.pipe.shared.lock().unwrap_or_else(|e| e.into_inner());
        while st.buf.len() >= st.capacity {
            if st.readers == 0 {
                return Err(io::Error::from(io::ErrorKind::BrokenPipe));
            }
            if self.nonblocking {
                return Err(io::Error::from(io::ErrorKind::WouldBlock));
            }
            st = self.pipe.cond.wait(st).unwrap_or_else(|e| e.into_inner());
        }

        if st.readers == 0 {
            return Err(io::Error::from(io::ErrorKind::BrokenPipe));
        }

        let mut total = 0usize;
        for slice in bufs.iter() {
            let space = st.capacity.saturating_sub(st.buf.len());
            if space == 0 {
                break;
            }
            let to_write = slice.len().min(space);
            st.buf.extend(&slice[..to_write]);
            total += to_write;
        }

        if total > 0 {
            self.pipe.cond.notify_all();
            notify_wakers(&mut st.wakers);
        }
        Ok(total)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl PollSource for PipeReader {
    fn poll_events(&self, requested: u16) -> u16 {
        let st = self.pipe.shared.lock().unwrap_or_else(|e| e.into_inner());
        let mut revents = 0;
        if !st.buf.is_empty() && (requested & POLLIN) != 0 {
            revents |= POLLIN;
        }
        if st.writers == 0 {
            revents |= POLLHUP;
        }
        revents
    }

    fn register_waker(&self, waker: &Arc<WakeSignal>) {
        let mut st = self.pipe.shared.lock().unwrap_or_else(|e| e.into_inner());
        st.wakers.push((waker.id(), Arc::downgrade(waker)));
    }

    fn unregister_waker(&self, id: usize) {
        let mut st = self.pipe.shared.lock().unwrap_or_else(|e| e.into_inner());
        st.wakers.retain(|(wid, _)| *wid != id);
    }
}

impl PollSource for PipeWriter {
    fn poll_events(&self, requested: u16) -> u16 {
        let st = self.pipe.shared.lock().unwrap_or_else(|e| e.into_inner());
        let mut revents = 0;
        if st.readers == 0 {
            revents |= POLLERR;
        } else if st.buf.len() < st.capacity && (requested & POLLOUT) != 0 {
            revents |= POLLOUT;
        }
        revents
    }

    fn register_waker(&self, waker: &Arc<WakeSignal>) {
        let mut st = self.pipe.shared.lock().unwrap_or_else(|e| e.into_inner());
        st.wakers.push((waker.id(), Arc::downgrade(waker)));
    }

    fn unregister_waker(&self, id: usize) {
        let mut st = self.pipe.shared.lock().unwrap_or_else(|e| e.into_inner());
        st.wakers.retain(|(wid, _)| *wid != id);
    }
}

/// Interruptible vectored read (`vlc_readv_i11e()`).
pub fn vlc_readv_i11e<R: Read + PollSource>(
    reader: &mut R,
    iov: &mut [IoSliceMut<'_>],
) -> io::Result<usize> {
    let _ = vlc_poll_file(reader, POLLIN)?;
    reader.read_vectored(iov)
}

/// Interruptible vectored write (`vlc_writev_i11e()`).
pub fn vlc_writev_i11e<W: Write + PollSource>(
    writer: &mut W,
    iov: &[IoSlice<'_>],
) -> io::Result<usize> {
    let _ = vlc_poll_file(writer, POLLOUT)?;
    writer.write_vectored(iov)
}

/// Interruptible read (`vlc_read_i11e()`).
pub fn vlc_read_i11e<R: Read + PollSource>(reader: &mut R, buf: &mut [u8]) -> io::Result<usize> {
    let mut iov = [IoSliceMut::new(buf)];
    vlc_readv_i11e(reader, &mut iov)
}

/// Interruptible write (`vlc_write_i11e()`).
pub fn vlc_write_i11e<W: Write + PollSource>(writer: &mut W, buf: &[u8]) -> io::Result<usize> {
    let iov = [IoSlice::new(buf)];
    vlc_writev_i11e(writer, &iov)
}

/// Mutable message header matching `struct msghdr` for `vlc_recvmsg_i11e()`.
pub struct VlcMsgHdrMut<'a, 'b> {
    pub name: Option<SocketAddr>,
    pub iov: &'b mut [IoSliceMut<'a>],
    pub flags: i32,
}

/// Const message header matching `struct msghdr` for `vlc_sendmsg_i11e()`.
pub struct VlcMsgHdr<'a, 'b> {
    pub name: Option<SocketAddr>,
    pub iov: &'b [IoSlice<'a>],
    pub flags: i32,
}

/// Runs a non-blocking socket operation in a loop while watching the current
/// thread's `VlcInterrupt` context for immediate wakeup.
fn run_socket_op_i11e<T, F>(mut op: F) -> io::Result<T>
where
    F: FnMut() -> io::Result<T>,
{
    let Some(ctx) = vlc_interrupt_current() else {
        return op();
    };

    let wake = Arc::new(WakeSignal::new());
    let wake_cb = Arc::clone(&wake);
    vlc_interrupt_prepare_tagged(
        &ctx,
        Arc::new(move || wake_cb.notify_interrupt()),
        CallbackTag::Poll,
    );
    let cleanup = InterruptCleanupGuard::new(ctx);

    let res = loop {
        if wake.is_interrupt_woken() {
            break Err(interrupted_io_error());
        }
        match op() {
            Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                let _ = wake.wait(Some(Duration::from_millis(2)));
            }
            other => break other,
        }
    };

    if cleanup.finish() == EINTR {
        return Err(interrupted_io_error());
    }
    res
}

/// Trait abstracting socket message send/receive operations for
/// `vlc_recvmsg_i11e`, `vlc_sendmsg_i11e`, `vlc_recvfrom_i11e`, and
/// `vlc_sendto_i11e`.
pub trait InterruptibleSocket {
    fn recv_msg(&self, msg: &mut VlcMsgHdrMut<'_, '_>, flags: i32) -> io::Result<usize>;
    fn send_msg(&self, msg: &VlcMsgHdr<'_, '_>, flags: i32) -> io::Result<usize>;
}

impl InterruptibleSocket for TcpStream {
    fn recv_msg(&self, msg: &mut VlcMsgHdrMut<'_, '_>, flags: i32) -> io::Result<usize> {
        let has_ctx = vlc_interrupt_current().is_some();
        if has_ctx {
            self.set_nonblocking(true)?;
        }
        let res = run_socket_op_i11e(|| {
            if (flags & MSG_PEEK) != 0 {
                let mut total = 0usize;
                for slice in msg.iov.iter_mut() {
                    if slice.is_empty() {
                        continue;
                    }
                    total = self.peek(slice)?;
                    break;
                }
                Ok(total)
            } else {
                let mut stream = self;
                stream.read_vectored(msg.iov)
            }
        });
        if res.is_ok() {
            msg.name = self.peer_addr().ok();
        }
        res
    }

    fn send_msg(&self, msg: &VlcMsgHdr<'_, '_>, _flags: i32) -> io::Result<usize> {
        let has_ctx = vlc_interrupt_current().is_some();
        if has_ctx {
            self.set_nonblocking(true)?;
        }
        run_socket_op_i11e(|| {
            let mut stream = self;
            stream.write_vectored(msg.iov)
        })
    }
}

impl InterruptibleSocket for UdpSocket {
    fn recv_msg(&self, msg: &mut VlcMsgHdrMut<'_, '_>, flags: i32) -> io::Result<usize> {
        let has_ctx = vlc_interrupt_current().is_some();
        if has_ctx {
            self.set_nonblocking(true)?;
        }
        let peek = (flags & MSG_PEEK) != 0;
        let total_cap: usize = msg.iov.iter().map(|s| s.len()).sum();

        let (n, src) = run_socket_op_i11e(|| {
            if msg.iov.len() == 1 {
                if peek {
                    self.peek_from(&mut msg.iov[0])
                } else {
                    self.recv_from(&mut msg.iov[0])
                }
            } else {
                let mut scratch = vec![0u8; total_cap];
                let (n, addr) = if peek {
                    self.peek_from(&mut scratch)?
                } else {
                    self.recv_from(&mut scratch)?
                };
                let mut offset = 0usize;
                for slice in msg.iov.iter_mut() {
                    if offset >= n {
                        break;
                    }
                    let take = slice.len().min(n - offset);
                    slice[..take].copy_from_slice(&scratch[offset..offset + take]);
                    offset += take;
                }
                Ok((n, addr))
            }
        })?;
        msg.name = Some(src);
        Ok(n)
    }

    fn send_msg(&self, msg: &VlcMsgHdr<'_, '_>, _flags: i32) -> io::Result<usize> {
        let has_ctx = vlc_interrupt_current().is_some();
        if has_ctx {
            self.set_nonblocking(true)?;
        }
        let target = msg.name;
        run_socket_op_i11e(|| {
            if msg.iov.len() == 1 {
                match target {
                    Some(addr) => self.send_to(&msg.iov[0], addr),
                    None => self.send(&msg.iov[0]),
                }
            } else {
                let total_len: usize = msg.iov.iter().map(|s| s.len()).sum();
                let mut gathered = Vec::with_capacity(total_len);
                for slice in msg.iov.iter() {
                    gathered.extend_from_slice(slice);
                }
                match target {
                    Some(addr) => self.send_to(&gathered, addr),
                    None => self.send(&gathered),
                }
            }
        })
    }
}

/// Interruptible variant of `recvmsg()` (`vlc_recvmsg_i11e()`).
pub fn vlc_recvmsg_i11e<S: InterruptibleSocket>(
    sock: &S,
    msg: &mut VlcMsgHdrMut<'_, '_>,
    flags: i32,
) -> io::Result<usize> {
    sock.recv_msg(msg, flags)
}

/// Interruptible variant of `sendmsg()` (`vlc_sendmsg_i11e()`).
pub fn vlc_sendmsg_i11e<S: InterruptibleSocket>(
    sock: &S,
    msg: &VlcMsgHdr<'_, '_>,
    flags: i32,
) -> io::Result<usize> {
    sock.send_msg(msg, flags)
}

/// Interruptible variant of `recvfrom()` (`vlc_recvfrom_i11e()`).
pub fn vlc_recvfrom_i11e<S: InterruptibleSocket>(
    sock: &S,
    buf: &mut [u8],
    flags: i32,
) -> io::Result<(usize, Option<SocketAddr>)> {
    let mut iov = [IoSliceMut::new(buf)];
    let mut msg = VlcMsgHdrMut {
        name: None,
        iov: &mut iov,
        flags: 0,
    };
    let n = vlc_recvmsg_i11e(sock, &mut msg, flags)?;
    Ok((n, msg.name))
}

/// Interruptible variant of `sendto()` (`vlc_sendto_i11e()`).
pub fn vlc_sendto_i11e<S: InterruptibleSocket>(
    sock: &S,
    buf: &[u8],
    flags: i32,
    addr: Option<SocketAddr>,
) -> io::Result<usize> {
    let iov = [IoSlice::new(buf)];
    let msg = VlcMsgHdr {
        name: addr,
        iov: &iov,
        flags: 0,
    };
    vlc_sendmsg_i11e(sock, &msg, flags)
}

/// Interruptible variant of `recv()` (`vlc_recv_i11e()`).
pub fn vlc_recv_i11e<S: InterruptibleSocket>(
    sock: &S,
    buf: &mut [u8],
    flags: i32,
) -> io::Result<usize> {
    vlc_recvfrom_i11e(sock, buf, flags).map(|(n, _)| n)
}

/// Interruptible variant of `send()` (`vlc_send_i11e()`).
pub fn vlc_send_i11e<S: InterruptibleSocket>(
    sock: &S,
    buf: &[u8],
    flags: i32,
) -> io::Result<usize> {
    vlc_sendto_i11e(sock, buf, flags, None)
}

/// Interruptible variant of `vlc_accept()` (`vlc_accept_i11e()`).
pub fn vlc_accept_i11e(
    listener: &TcpListener,
    nonblock: bool,
) -> io::Result<(TcpStream, SocketAddr)> {
    let has_ctx = vlc_interrupt_current().is_some();
    if has_ctx {
        listener.set_nonblocking(true)?;
    }
    let (stream, addr) = run_socket_op_i11e(|| listener.accept())?;
    stream.set_nonblocking(nonblock)?;
    Ok((stream, addr))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_interrupt_lifecycle_register_and_kill() {
        let ctx = vlc_interrupt_create();
        let _guard = VlcInterruptGuard::new(Some(Arc::clone(&ctx)));

        assert!(!vlc_killed());
        assert_eq!(vlc_interrupt_unregister(), 0);

        let hits = Arc::new(AtomicUsize::new(0));
        let hits_cb = Arc::clone(&hits);
        vlc_interrupt_register_fn(move || {
            hits_cb.fetch_add(1, Ordering::SeqCst);
        });
        assert_eq!(hits.load(Ordering::SeqCst), 0);
        assert_eq!(vlc_interrupt_unregister(), 0);

        // Pre-raised interruption triggers callback immediately upon registration.
        vlc_interrupt_raise(&ctx);
        assert!(ctx.is_interrupted());

        let hits_cb2 = Arc::clone(&hits);
        vlc_interrupt_register_fn(move || {
            hits_cb2.fetch_add(1, Ordering::SeqCst);
        });
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert_eq!(vlc_interrupt_unregister(), EINTR);
        assert_eq!(vlc_interrupt_unregister(), 0);

        // Kill is irreversible and raises an interrupt.
        vlc_interrupt_kill(&ctx);
        assert!(vlc_killed());
        assert_eq!(vlc_interrupt_unregister(), EINTR);
        assert!(vlc_killed());

        drop(_guard);
        vlc_interrupt_destroy(ctx);
    }

    #[test]
    fn test_sem_wait_i11e_normal_and_interrupted() {
        let sem = VlcSem::new_shared(1);
        assert_eq!(vlc_sem_wait_i11e(&sem), 0);
        assert_eq!(sem.count(), 0);

        let ctx = vlc_interrupt_create();
        let _guard = VlcInterruptGuard::new(Some(Arc::clone(&ctx)));

        // Pre-interrupted context posts the semaphore during prepare and returns EINTR.
        vlc_interrupt_raise(&ctx);
        assert_eq!(vlc_sem_wait_i11e(&sem), EINTR);
        assert_eq!(sem.count(), 0);

        // Cross-thread raise wakes the waiting semaphore.
        let ctx_other = Arc::clone(&ctx);
        let handle = thread::spawn(move || {
            vlc_interrupt_raise(&ctx_other);
        });
        assert_eq!(vlc_sem_wait_i11e(&sem), EINTR);
        handle.join().expect("thread join");
    }

    #[test]
    fn test_mwait_and_msleep_i11e() {
        // Past deadline returns 0 immediately even without a context.
        assert_eq!(vlc_mwait_i11e(vlc_tick_now() - 100), 0);

        let ctx = vlc_interrupt_create();
        let _guard = VlcInterruptGuard::new(Some(Arc::clone(&ctx)));

        // Long deadline with pending interrupt returns EINTR immediately.
        vlc_interrupt_raise(&ctx);
        let far_deadline = vlc_tick_now() + vlc_tick_from_sec(10);
        assert_eq!(vlc_mwait_i11e(far_deadline), EINTR);
        assert!(i11e_status_to_vlc_result(EINTR).is_err());
        assert!(i11e_status_to_vlc_result(0).is_ok());

        // Short 1ms sleep without interrupt expires cleanly with 0.
        assert_eq!(vlc_msleep_i11e(vlc_tick_from_ms(1)), 0);
    }

    #[test]
    fn test_interrupt_forward_start_stop_and_kill() {
        let outer = vlc_interrupt_create();
        let inner = vlc_interrupt_create();
        let _guard = VlcInterruptGuard::new(Some(Arc::clone(&outer)));

        let mut fwd = VlcInterruptForward::new();
        vlc_interrupt_forward_start(&inner, &mut fwd);

        vlc_interrupt_raise(&outer);
        assert!(inner.is_interrupted());
        assert!(!inner.is_killed());
        assert_eq!(vlc_interrupt_forward_stop(&mut fwd), EINTR);

        // Forwarding a kill propagates kill to `inner`.
        vlc_interrupt_forward_start(&inner, &mut fwd);
        vlc_interrupt_kill(&outer);
        assert!(inner.is_killed());
        assert_eq!(vlc_interrupt_forward_stop(&mut fwd), EINTR);
    }

    #[test]
    fn test_poll_and_pipe_io_i11e() {
        let ctx = vlc_interrupt_create();
        let _guard = VlcInterruptGuard::new(Some(Arc::clone(&ctx)));

        let (mut rx, mut tx) = pipe_pair(64);
        assert_eq!(vlc_write_i11e(&mut tx, b"vlc").expect("write"), 3);

        let mut reqs = [PollRequest::new(&rx, POLLIN)];
        let ready = vlc_poll_i11e_requests(&mut reqs, 0).expect("poll");
        assert_eq!(ready, 1);
        assert_eq!(reqs[0].revents, POLLIN);

        let mut b1 = [0u8; 2];
        let mut b2 = [0u8; 4];
        let mut iov = [IoSliceMut::new(&mut b1), IoSliceMut::new(&mut b2)];
        let n = vlc_readv_i11e(&mut rx, &mut iov).expect("readv");
        assert_eq!(n, 3);
        assert_eq!(&b1, b"vl");
        assert_eq!(&b2[..1], b"c");

        // Pipe is now empty; raising interrupt makes vlc_read_i11e fail with Interrupted.
        vlc_interrupt_raise(&ctx);
        let err = vlc_read_i11e(&mut rx, &mut b2).expect_err("expected EINTR");
        assert_eq!(err.kind(), io::ErrorKind::Interrupted);

        // vlc_poll_i11e returns Ok(0) on 0ms timeout and Interrupted when raised.
        let mut pfds = [PollFd {
            fd: 0,
            events: POLLIN,
            revents: POLLERR,
        }];
        assert_eq!(vlc_poll_i11e(&mut pfds, 0).expect("poll timeout"), 0);
        assert_eq!(pfds[0].revents, 0);

        vlc_interrupt_raise(&ctx);
        let poll_err = vlc_poll_i11e(&mut pfds, 0).expect_err("expected EINTR");
        assert_eq!(poll_err.kind(), io::ErrorKind::Interrupted);
    }
}
