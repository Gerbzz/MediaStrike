//! Pure-Rust port of `videolan/vlc` `include/vlc_interrupt.h`.
//!
//! Upstream provenance:
//! - Source: `include/vlc_interrupt.h` (~238 LOC)
//! - Copyright (C) 2015 Remlab T:mi
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides thread-scoped interruptible sleep, synchronization, polling, and
//! I/O wrappers along with thread-safe interruption context signaling and
//! cross-thread interruption forwarding.

use std::cell::RefCell;
use std::fmt;
use std::io::{ErrorKind, IoSlice, IoSliceMut, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Standard success status returned by interruptible wait/unregister functions.
pub const VLC_SUCCESS: i32 = 0;

/// Standard interruption error code (`EINTR`) returned when a wait is interrupted.
pub const VLC_EINTR: i32 = 4;

/// Poll event mask: data other than high-priority data may be read without blocking.
pub const POLLIN: u16 = 0x0001;
/// Poll event mask: high-priority data may be read without blocking.
pub const POLLPRI: u16 = 0x0002;
/// Poll event mask: normal data may be written without blocking.
pub const POLLOUT: u16 = 0x0004;
/// Poll event mask: an error has occurred (output only in `revents`).
pub const POLLERR: u16 = 0x0008;
/// Poll event mask: device/peer disconnected (output only in `revents`).
pub const POLLHUP: u16 = 0x0010;
/// Poll event mask: descriptor is invalid (output only in `revents`).
pub const POLLNVAL: u16 = 0x0020;

/// Callback invoked when an interruption is raised on a context.
pub type InterruptCallback = Arc<dyn Fn() + Send + Sync + 'static>;

struct InterruptState {
    interrupted: bool,
    callback: Option<InterruptCallback>,
}

struct VlcInterruptInner {
    state: Mutex<InterruptState>,
    killed: AtomicBool,
}

/// Thread-attachable interruption context (`vlc_interrupt_t`).
///
/// Cloning `VlcInterrupt` produces a handle to the same underlying context so
/// another thread can call [`vlc_interrupt_raise`] or [`vlc_interrupt_kill`],
/// while at most one thread at a time should attach it via [`vlc_interrupt_set`].
#[derive(Clone)]
pub struct VlcInterrupt {
    inner: Arc<VlcInterruptInner>,
}

impl PartialEq for VlcInterrupt {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl Eq for VlcInterrupt {}

impl fmt::Debug for VlcInterrupt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let killed = self.inner.killed.load(Ordering::SeqCst);
        let (interrupted, has_callback) = match self.inner.state.try_lock() {
            Ok(guard) => (guard.interrupted, guard.callback.is_some()),
            Err(_) => (false, false),
        };
        f.debug_struct("VlcInterrupt")
            .field("interrupted", &interrupted)
            .field("killed", &killed)
            .field("has_callback", &has_callback)
            .finish()
    }
}

impl Default for VlcInterrupt {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcInterrupt {
    /// Creates a new, un-interrupted, non-killed interruption context.
    pub fn new() -> Self {
        Self {
            inner: Arc::new(VlcInterruptInner {
                state: Mutex::new(InterruptState {
                    interrupted: false,
                    callback: None,
                }),
                killed: AtomicBool::new(false),
            }),
        }
    }

    /// Returns `true` if [`vlc_interrupt_kill`] has been called on this context.
    pub fn is_killed(&self) -> bool {
        self.inner.killed.load(Ordering::SeqCst)
    }

    /// Prepares the context for an interruptible wait by registering `cb`.
    ///
    /// If an interruption is already pending, `cb` is invoked immediately.
    fn prepare(&self, cb: InterruptCallback) {
        let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        assert!(
            state.callback.is_none(),
            "vlc_interrupt callback already registered"
        );
        if state.interrupted {
            cb();
        }
        state.callback = Some(cb);
    }

    /// Finishes an interruptible wait, clears the registered callback, and
    /// consumes any pending interruption.
    ///
    /// Returns [`VLC_EINTR`] if an interruption occurred, otherwise [`VLC_SUCCESS`].
    fn finish(&self) -> i32 {
        let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        state.callback = None;
        if state.interrupted {
            state.interrupted = false;
            VLC_EINTR
        } else {
            VLC_SUCCESS
        }
    }

    /// Checks and consumes any pending interruption without registering a callback.
    fn consume_interrupted(&self) -> bool {
        let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.interrupted {
            state.interrupted = false;
            true
        } else {
            false
        }
    }
}

thread_local! {
    static VLC_INTERRUPT_VAR: RefCell<Option<VlcInterrupt>> = const { RefCell::new(None) };
}

fn current_interrupt() -> Option<VlcInterrupt> {
    VLC_INTERRUPT_VAR.with(|cell| cell.borrow().clone())
}

fn eintr_error() -> VlcError {
    VlcError::Io("interrupted (EINTR)".to_owned())
}

fn map_io_error(err: std::io::Error) -> VlcError {
    VlcError::Io(err.to_string())
}

/// Returns the current monotonic timestamp in VLC ticks (`VlcTick`, microseconds).
pub fn vlc_tick_now() -> VlcTick {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    let origin = ORIGIN.get_or_init(Instant::now);
    let elapsed = origin.elapsed();
    let micros = i64::try_from(elapsed.as_micros()).unwrap_or(i64::MAX - VLC_TICK_0);
    VLC_TICK_0.saturating_add(micros)
}

/// Counting semaphore (`vlc_sem_t`) compatible with [`vlc_sem_wait_i11e`].
#[derive(Clone, Debug)]
pub struct VlcSem {
    inner: Arc<(Mutex<u32>, Condvar)>,
}

impl Default for VlcSem {
    fn default() -> Self {
        Self::new(0)
    }
}

impl VlcSem {
    /// Creates a new semaphore with an initial count.
    pub fn new(initial_count: u32) -> Self {
        Self {
            inner: Arc::new((Mutex::new(initial_count), Condvar::new())),
        }
    }

    /// Increments the semaphore count and wakes one waiting thread (`vlc_sem_post`).
    pub fn post(&self) {
        let (lock, cond) = &*self.inner;
        let mut count = lock.lock().unwrap_or_else(|e| e.into_inner());
        *count = count.saturating_add(1);
        cond.notify_one();
    }

    /// Blocks until the semaphore count is greater than zero, then decrements it (`vlc_sem_wait`).
    pub fn wait(&self) {
        let (lock, cond) = &*self.inner;
        let mut count = lock.lock().unwrap_or_else(|e| e.into_inner());
        while *count == 0 {
            count = cond.wait(count).unwrap_or_else(|e| e.into_inner());
        }
        *count -= 1;
    }

    /// Attempts to decrement the semaphore without blocking.
    pub fn try_wait(&self) -> bool {
        let (lock, _) = &*self.inner;
        let mut count = lock.lock().unwrap_or_else(|e| e.into_inner());
        if *count > 0 {
            *count -= 1;
            true
        } else {
            false
        }
    }

    /// Returns the current semaphore count snapshot.
    pub fn count(&self) -> u32 {
        let (lock, _) = &*self.inner;
        *lock.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Poll file descriptor entry (`struct pollfd`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PollFd {
    pub fd: i32,
    pub events: u16,
    pub revents: u16,
}

impl PollFd {
    /// Creates a new `PollFd` for `fd` and requested `events`.
    pub const fn new(fd: i32, events: u16) -> Self {
        Self {
            fd,
            events,
            revents: 0,
        }
    }
}

/// Mutable scatter-gather message header (`struct msghdr`) for [`vlc_recvmsg_i11e`].
pub struct MsgHdr<'a> {
    pub name: Option<SocketAddr>,
    pub iov: &'a mut [IoSliceMut<'a>],
    pub flags: i32,
}

/// Immutable scatter-gather message header (`const struct msghdr`) for [`vlc_sendmsg_i11e`].
pub struct MsgHdrRef<'a> {
    pub name: Option<SocketAddr>,
    pub iov: &'a [IoSlice<'a>],
    pub flags: i32,
}

/// Opaque forwarding token (`void *data[2]` in C) for
/// [`vlc_interrupt_forward_start`] / [`vlc_interrupt_forward_stop`].
#[derive(Default, Debug)]
pub struct VlcInterruptForward {
    from: Option<VlcInterrupt>,
}

impl VlcInterruptForward {
    /// Creates an empty forwarding state token.
    pub const fn new() -> Self {
        Self { from: None }
    }
}

/// RAII guard that attaches a [`VlcInterrupt`] to the current thread on creation
/// and restores the previous context on drop.
pub struct VlcInterruptGuard {
    prev: Option<VlcInterrupt>,
}

impl VlcInterruptGuard {
    /// Attaches `ctx` to the current thread via [`vlc_interrupt_set`].
    pub fn new(ctx: Option<VlcInterrupt>) -> Self {
        Self {
            prev: vlc_interrupt_set(ctx),
        }
    }
}

impl Drop for VlcInterruptGuard {
    fn drop(&mut self) {
        vlc_interrupt_set(self.prev.take());
    }
}

/// Interruptible variant of `vlc_sem_wait()`.
///
/// Waits on `sem`. If the calling thread has an interruption context (set by
/// [`vlc_interrupt_set`]) and another thread invokes [`vlc_interrupt_raise`] on
/// that context, the semaphore is incremented and [`VLC_EINTR`] is returned.
///
/// Returns [`VLC_EINTR`] if the semaphore was woken due to an interruption,
/// otherwise [`VLC_SUCCESS`] (`0`).
pub fn vlc_sem_wait_i11e(sem: &VlcSem) -> i32 {
    let Some(ctx) = current_interrupt() else {
        sem.wait();
        return VLC_SUCCESS;
    };

    let sem_wake = sem.clone();
    ctx.prepare(Arc::new(move || sem_wake.post()));
    sem.wait();
    ctx.finish()
}

/// Interruptible variant of `vlc_tick_wait()`.
///
/// Waits until `deadline` (in [`VlcTick`] microseconds) or until the calling
/// thread's interruption context is raised.
///
/// Returns [`VLC_EINTR`] if an interruption occurred, otherwise [`VLC_SUCCESS`] (`0`).
pub fn vlc_mwait_i11e(deadline: VlcTick) -> i32 {
    let Some(ctx) = current_interrupt() else {
        loop {
            let now = vlc_tick_now();
            if now >= deadline {
                return VLC_SUCCESS;
            }
            let remaining = (deadline - now) as u64;
            std::thread::sleep(Duration::from_micros(remaining));
        }
    };

    let wake = Arc::new(Condvar::new());
    let wake_cb = Arc::clone(&wake);
    ctx.prepare(Arc::new(move || wake_cb.notify_all()));

    {
        let mut state = ctx.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if state.interrupted {
                break;
            }
            let now = vlc_tick_now();
            if now >= deadline {
                break;
            }
            let remaining = (deadline - now) as u64;
            let (guard, timeout_res) = wake
                .wait_timeout(state, Duration::from_micros(remaining))
                .unwrap_or_else(|e| e.into_inner());
            state = guard;
            if timeout_res.timed_out() && vlc_tick_now() >= deadline {
                break;
            }
        }
    }

    ctx.finish()
}

/// Interruptible variant of `vlc_tick_sleep()`.
///
/// Waits for `delay` microseconds or until the calling thread's interruption
/// context is raised.
///
/// Returns [`VLC_EINTR`] if an interruption occurred, otherwise [`VLC_SUCCESS`] (`0`).
#[inline]
pub fn vlc_msleep_i11e(delay: VlcTick) -> i32 {
    vlc_mwait_i11e(vlc_tick_now().saturating_add(delay))
}

/// Interruptible variant of `poll()` with a caller-provided readiness probe.
///
/// Clears `revents` on all `fds`, polls `poll_fn` for immediate readiness, and
/// otherwise sleeps in interruptible slices until `poll_fn` reports ready
/// descriptors, `timeout_ms` expires, or the thread's interruption context is
/// raised.
pub fn vlc_poll_fn_i11e<F>(fds: &mut [PollFd], timeout_ms: i32, mut poll_fn: F) -> VlcResult<usize>
where
    F: FnMut(&mut [PollFd]) -> usize,
{
    for pfd in fds.iter_mut() {
        pfd.revents = 0;
    }

    if current_interrupt().is_some_and(|ctx| ctx.consume_interrupted()) {
        return Err(eintr_error());
    }

    let ready = poll_fn(fds);
    if ready > 0 || timeout_ms == 0 {
        return Ok(ready);
    }

    if timeout_ms < 0 {
        // Infinite wait until either an interrupt occurs or `poll_fn` reports readiness.
        loop {
            if let Some(ctx) = current_interrupt() {
                let wake = Arc::new(Condvar::new());
                let wake_cb = Arc::clone(&wake);
                ctx.prepare(Arc::new(move || wake_cb.notify_all()));
                {
                    let state = ctx.inner.state.lock().unwrap_or_else(|e| e.into_inner());
                    if !state.interrupted {
                        let slice = if fds.is_empty() {
                            Duration::from_secs(3600)
                        } else {
                            Duration::from_millis(5)
                        };
                        let _ = wake.wait_timeout(state, slice);
                    }
                }
                if ctx.finish() == VLC_EINTR {
                    return Err(eintr_error());
                }
            } else {
                std::thread::sleep(Duration::from_millis(5));
            }

            for pfd in fds.iter_mut() {
                pfd.revents = 0;
            }
            let ready = poll_fn(fds);
            if ready > 0 {
                return Ok(ready);
            }
        }
    }

    let deadline = vlc_tick_now().saturating_add(vlc_tick_from_ms(i64::from(timeout_ms)));
    loop {
        let now = vlc_tick_now();
        if now >= deadline {
            return Ok(0);
        }
        let step_deadline = if fds.is_empty() {
            deadline
        } else {
            deadline.min(now.saturating_add(vlc_tick_from_ms(5)))
        };
        if vlc_mwait_i11e(step_deadline) == VLC_EINTR {
            return Err(eintr_error());
        }
        if !fds.is_empty() {
            for pfd in fds.iter_mut() {
                pfd.revents = 0;
            }
            let ready = poll_fn(fds);
            if ready > 0 {
                return Ok(ready);
            }
        }
    }
}

/// Interruptible variant of `poll()` (`vlc_poll_i11e`).
///
/// Clears `revents`, checks for any pending interruption, and waits up to
/// `timeout_ms` milliseconds (`-1` for infinite wait until interrupted).
/// Returns `Ok(0)` on timeout or `Err(VlcError::Io(...))` when interrupted.
pub fn vlc_poll_i11e(fds: &mut [PollFd], timeout_ms: i32) -> VlcResult<usize> {
    vlc_poll_fn_i11e(fds, timeout_ms, |_| 0)
}

/// Interruptible scatter-gather read (`vlc_readv_i11e`).
///
/// Checks the calling thread's interruption context before reading and retries
/// OS `ErrorKind::Interrupted` unless a VLC interruption was raised.
pub fn vlc_readv_i11e<R: Read>(reader: &mut R, iov: &mut [IoSliceMut<'_>]) -> VlcResult<usize> {
    loop {
        if current_interrupt().is_some_and(|ctx| ctx.consume_interrupted()) {
            return Err(eintr_error());
        }
        match reader.read_vectored(iov) {
            Ok(n) => return Ok(n),
            Err(err) if err.kind() == ErrorKind::Interrupted => {
                if current_interrupt().is_some_and(|ctx| ctx.consume_interrupted()) {
                    return Err(eintr_error());
                }
            }
            Err(err) => return Err(map_io_error(err)),
        }
    }
}

/// Interruptible scatter-gather write (`vlc_writev_i11e`).
///
/// Checks the calling thread's interruption context before writing and retries
/// OS `ErrorKind::Interrupted` unless a VLC interruption was raised.
pub fn vlc_writev_i11e<W: Write>(writer: &mut W, iov: &[IoSlice<'_>]) -> VlcResult<usize> {
    loop {
        if current_interrupt().is_some_and(|ctx| ctx.consume_interrupted()) {
            return Err(eintr_error());
        }
        match writer.write_vectored(iov) {
            Ok(n) => return Ok(n),
            Err(err) if err.kind() == ErrorKind::Interrupted => {
                if current_interrupt().is_some_and(|ctx| ctx.consume_interrupted()) {
                    return Err(eintr_error());
                }
            }
            Err(err) => return Err(map_io_error(err)),
        }
    }
}

/// Interruptible read (`vlc_read_i11e`).
pub fn vlc_read_i11e<R: Read>(reader: &mut R, buf: &mut [u8]) -> VlcResult<usize> {
    let mut iov = [IoSliceMut::new(buf)];
    vlc_readv_i11e(reader, &mut iov)
}

/// Interruptible write (`vlc_write_i11e`).
pub fn vlc_write_i11e<W: Write>(writer: &mut W, buf: &[u8]) -> VlcResult<usize> {
    let iov = [IoSlice::new(buf)];
    vlc_writev_i11e(writer, &iov)
}

/// Interruptible socket message receive (`vlc_recvmsg_i11e`).
pub fn vlc_recvmsg_i11e(sock: &UdpSocket, msg: &mut MsgHdr<'_>, _flags: i32) -> VlcResult<usize> {
    if current_interrupt().is_some_and(|ctx| ctx.consume_interrupted()) {
        return Err(eintr_error());
    }

    if msg.iov.len() == 1 {
        let (n, addr) = vlc_recvfrom_i11e(sock, &mut msg.iov[0], msg.flags)?;
        msg.name = Some(addr);
        return Ok(n);
    }

    let total_len: usize = msg.iov.iter().map(|s| s.len()).sum();
    let mut tmp = vec![0u8; total_len];
    let (n, addr) = vlc_recvfrom_i11e(sock, &mut tmp, msg.flags)?;
    let mut offset = 0usize;
    for slice in msg.iov.iter_mut() {
        if offset >= n {
            break;
        }
        let copy_len = slice.len().min(n - offset);
        slice[..copy_len].copy_from_slice(&tmp[offset..offset + copy_len]);
        offset += copy_len;
    }
    msg.name = Some(addr);
    Ok(n)
}

/// Interruptible socket message send (`vlc_sendmsg_i11e`).
pub fn vlc_sendmsg_i11e(sock: &UdpSocket, msg: &MsgHdrRef<'_>, _flags: i32) -> VlcResult<usize> {
    if current_interrupt().is_some_and(|ctx| ctx.consume_interrupted()) {
        return Err(eintr_error());
    }

    let addr = msg
        .name
        .ok_or_else(|| VlcError::InvalidArg("MsgHdrRef::name must be Some(SocketAddr)".to_owned()))?;

    if msg.iov.len() == 1 {
        return vlc_sendto_i11e(sock, &msg.iov[0], msg.flags, addr);
    }

    let total_len: usize = msg.iov.iter().map(|s| s.len()).sum();
    let mut tmp = Vec::with_capacity(total_len);
    for slice in msg.iov {
        tmp.extend_from_slice(slice);
    }
    vlc_sendto_i11e(sock, &tmp, msg.flags, addr)
}

/// Interruptible `recvfrom()` (`vlc_recvfrom_i11e`).
pub fn vlc_recvfrom_i11e(
    sock: &UdpSocket,
    buf: &mut [u8],
    _flags: i32,
) -> VlcResult<(usize, SocketAddr)> {
    loop {
        if current_interrupt().is_some_and(|ctx| ctx.consume_interrupted()) {
            return Err(eintr_error());
        }
        match sock.recv_from(buf) {
            Ok(res) => return Ok(res),
            Err(err) if err.kind() == ErrorKind::Interrupted => {
                if current_interrupt().is_some_and(|ctx| ctx.consume_interrupted()) {
                    return Err(eintr_error());
                }
            }
            Err(err) => return Err(map_io_error(err)),
        }
    }
}

/// Interruptible `sendto()` (`vlc_sendto_i11e`).
pub fn vlc_sendto_i11e(
    sock: &UdpSocket,
    buf: &[u8],
    _flags: i32,
    addr: SocketAddr,
) -> VlcResult<usize> {
    loop {
        if current_interrupt().is_some_and(|ctx| ctx.consume_interrupted()) {
            return Err(eintr_error());
        }
        match sock.send_to(buf, addr) {
            Ok(n) => return Ok(n),
            Err(err) if err.kind() == ErrorKind::Interrupted => {
                if current_interrupt().is_some_and(|ctx| ctx.consume_interrupted()) {
                    return Err(eintr_error());
                }
            }
            Err(err) => return Err(map_io_error(err)),
        }
    }
}

/// Interruptible `recv()` (`vlc_recv_i11e`).
#[inline]
pub fn vlc_recv_i11e<R: Read>(stream: &mut R, buf: &mut [u8], _flags: i32) -> VlcResult<usize> {
    vlc_read_i11e(stream, buf)
}

/// Interruptible `send()` (`vlc_send_i11e`).
#[inline]
pub fn vlc_send_i11e<W: Write>(stream: &mut W, buf: &[u8], _flags: i32) -> VlcResult<usize> {
    vlc_write_i11e(stream, buf)
}

/// Interruptible `accept()` (`vlc_accept_i11e`).
///
/// Accepts a pending connection on `listener` and configures the accepted
/// [`TcpStream`] as non-blocking when `nonblock` is `true`.
pub fn vlc_accept_i11e(
    listener: &TcpListener,
    nonblock: bool,
) -> VlcResult<(TcpStream, SocketAddr)> {
    loop {
        if current_interrupt().is_some_and(|ctx| ctx.consume_interrupted()) {
            return Err(eintr_error());
        }
        match listener.accept() {
            Ok((stream, addr)) => {
                stream.set_nonblocking(nonblock).map_err(map_io_error)?;
                return Ok((stream, addr));
            }
            Err(err) if err.kind() == ErrorKind::Interrupted => {
                if current_interrupt().is_some_and(|ctx| ctx.consume_interrupted()) {
                    return Err(eintr_error());
                }
            }
            Err(err) => return Err(map_io_error(err)),
        }
    }
}

/// Registers a custom interrupt handler for the calling thread.
///
/// The callback must be unregistered with [`vlc_interrupt_unregister`] before
/// thread termination and before any further callback registration.
///
/// If the calling thread has no interruption context, this function has no effect.
pub fn vlc_interrupt_register<F>(cb: F)
where
    F: Fn() + Send + Sync + 'static,
{
    if let Some(ctx) = current_interrupt() {
        ctx.prepare(Arc::new(cb));
    }
}

/// Unregisters the custom interrupt handler for the calling thread.
///
/// Returns [`VLC_EINTR`] if an interruption occurred while registered, or
/// [`VLC_SUCCESS`] (`0`) otherwise (including when no context is attached).
pub fn vlc_interrupt_unregister() -> i32 {
    match current_interrupt() {
        Some(ctx) => ctx.finish(),
        None => VLC_SUCCESS,
    }
}

/// Creates an interruption context (`vlc_interrupt_create`).
pub fn vlc_interrupt_create() -> VlcInterrupt {
    VlcInterrupt::new()
}

/// Destroys an interruption context (`vlc_interrupt_destroy`).
///
/// Panics if a callback is still registered on the context, matching upstream
/// `assert(ctx->callback == NULL)`.
pub fn vlc_interrupt_destroy(ctx: VlcInterrupt) {
    let state = ctx.inner.state.lock().unwrap_or_else(|e| e.into_inner());
    assert!(
        state.callback.is_none(),
        "vlc_interrupt_destroy called with active callback"
    );
    drop(state);
    drop(ctx);
}

/// Sets the interruption context for the calling thread (`vlc_interrupt_set`).
///
/// Returns the previous interruption context, or `None` if none was attached.
pub fn vlc_interrupt_set(newctx: Option<VlcInterrupt>) -> Option<VlcInterrupt> {
    VLC_INTERRUPT_VAR.with(|cell| cell.replace(newctx))
}

/// Raises an interruption through `ctx` (`vlc_interrupt_raise`).
///
/// Thread-safe: sets the pending interruption flag and invokes any currently
/// registered callback while serialized by the context's internal mutex.
pub fn vlc_interrupt_raise(ctx: &VlcInterrupt) {
    let mut state = ctx.inner.state.lock().unwrap_or_else(|e| e.into_inner());
    state.interrupted = true;
    if let Some(cb) = &state.callback {
        cb();
    }
}

/// Marks `ctx` as irreversibly "killed" and raises an interruption (`vlc_interrupt_kill`).
pub fn vlc_interrupt_kill(ctx: &VlcInterrupt) {
    ctx.inner.killed.store(true, Ordering::SeqCst);
    vlc_interrupt_raise(ctx);
}

/// Checks if the calling thread's interruption context was "killed" (`vlc_killed`).
pub fn vlc_killed() -> bool {
    current_interrupt()
        .map(|ctx| ctx.is_killed())
        .unwrap_or(false)
}

/// Enables forwarding of interruptions from the calling thread's context to `to`.
///
/// If the calling thread has no interruption context, this function does nothing.
/// Otherwise, any interruption (or kill) raised on the calling thread's context
/// is forwarded to `to` until [`vlc_interrupt_forward_stop`] is called.
pub fn vlc_interrupt_forward_start(to: &VlcInterrupt, data: &mut VlcInterruptForward) {
    data.from = None;
    let Some(from) = current_interrupt() else {
        return;
    };
    assert!(
        from != *to,
        "vlc_interrupt_forward_start cannot forward a context to itself"
    );

    let target = to.clone();
    let from_inner = Arc::downgrade(&from.inner);
    from.prepare(Arc::new(move || {
        if from_inner
            .upgrade()
            .is_some_and(|inner| inner.killed.load(Ordering::SeqCst))
        {
            vlc_interrupt_kill(&target);
        } else {
            vlc_interrupt_raise(&target);
        }
    }));
    data.from = Some(from);
}

/// Undoes [`vlc_interrupt_forward_start`].
///
/// Must be called after each call to [`vlc_interrupt_forward_start`] before any
/// other interruptible call is made on the same thread.
///
/// Returns [`VLC_EINTR`] if an interruption was raised against the calling
/// thread's context, or [`VLC_SUCCESS`] (`0`) otherwise.
pub fn vlc_interrupt_forward_stop(data: &mut VlcInterruptForward) -> i32 {
    let Some(from) = data.from.take() else {
        return VLC_SUCCESS;
    };
    from.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn test_interrupt_set_raise_register_unregister() {
        let ctx = vlc_interrupt_create();
        assert_eq!(vlc_interrupt_set(Some(ctx.clone())), None);

        let hits = Arc::new(AtomicUsize::new(0));
        let hits_cb = Arc::clone(&hits);
        vlc_interrupt_register(move || {
            hits_cb.fetch_add(1, Ordering::SeqCst);
        });

        assert_eq!(hits.load(Ordering::SeqCst), 0);
        vlc_interrupt_raise(&ctx);
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        assert_eq!(vlc_interrupt_unregister(), VLC_EINTR);

        // Interruption state was consumed by unregister.
        let hits_cb2 = Arc::clone(&hits);
        vlc_interrupt_register(move || {
            hits_cb2.fetch_add(1, Ordering::SeqCst);
        });
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert_eq!(vlc_interrupt_unregister(), VLC_SUCCESS);

        assert_eq!(vlc_interrupt_set(None), Some(ctx.clone()));
        vlc_interrupt_destroy(ctx);
    }

    #[test]
    fn test_pre_raised_and_irreversible_kill() {
        let ctx = vlc_interrupt_create();
        let _guard = VlcInterruptGuard::new(Some(ctx.clone()));

        assert!(!vlc_killed());
        vlc_interrupt_kill(&ctx);
        assert!(vlc_killed());

        // Pre-raised interruption must fire immediately upon register.
        let fired = Arc::new(AtomicBool::new(false));
        let fired_cb = Arc::clone(&fired);
        vlc_interrupt_register(move || {
            fired_cb.store(true, Ordering::SeqCst);
        });
        assert!(fired.load(Ordering::SeqCst));
        assert_eq!(vlc_interrupt_unregister(), VLC_EINTR);

        // Killed state is irreversible even after unregister clears `interrupted`.
        assert!(vlc_killed());
    }

    #[test]
    fn test_sem_wait_i11e_normal_and_interrupted() {
        // Normal wake without interruption.
        let ctx = vlc_interrupt_create();
        let _guard = VlcInterruptGuard::new(Some(ctx.clone()));
        let sem = VlcSem::new(0);
        let sem_post = sem.clone();
        let t1 = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(10));
            sem_post.post();
        });
        assert_eq!(vlc_sem_wait_i11e(&sem), VLC_SUCCESS);
        t1.join().unwrap();

        // Interrupted wake via vlc_interrupt_raise.
        let ctx_raise = ctx.clone();
        let t2 = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(10));
            vlc_interrupt_raise(&ctx_raise);
        });
        assert_eq!(vlc_sem_wait_i11e(&sem), VLC_EINTR);
        t2.join().unwrap();
    }

    #[test]
    fn test_mwait_and_msleep_i11e() {
        let ctx = vlc_interrupt_create();
        let _guard = VlcInterruptGuard::new(Some(ctx.clone()));

        // Short sleep completes normally.
        assert_eq!(vlc_msleep_i11e(vlc_tick_from_ms(5)), VLC_SUCCESS);

        // Long sleep is interrupted quickly.
        let ctx_raise = ctx.clone();
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(15));
            vlc_interrupt_raise(&ctx_raise);
        });
        let start = vlc_tick_now();
        assert_eq!(vlc_msleep_i11e(vlc_tick_from_ms(5_000)), VLC_EINTR);
        let elapsed = vlc_tick_now() - start;
        assert!(elapsed < vlc_tick_from_ms(2_000));
        t.join().unwrap();
    }

    #[test]
    fn test_interrupt_forward_and_io_wrappers() {
        let from_ctx = vlc_interrupt_create();
        let to_ctx = vlc_interrupt_create();
        let _guard = VlcInterruptGuard::new(Some(from_ctx.clone()));

        let mut fwd = VlcInterruptForward::new();
        vlc_interrupt_forward_start(&to_ctx, &mut fwd);

        let ready_sem = VlcSem::new(0);
        let ready_worker = ready_sem.clone();
        let wait_sem = VlcSem::new(0);
        let to_ctx_thread = to_ctx.clone();
        let worker = std::thread::spawn(move || {
            let _g = VlcInterruptGuard::new(Some(to_ctx_thread));
            ready_worker.post();
            vlc_sem_wait_i11e(&wait_sem)
        });

        ready_sem.wait();
        vlc_interrupt_kill(&from_ctx);
        assert_eq!(vlc_interrupt_forward_stop(&mut fwd), VLC_EINTR);
        assert_eq!(worker.join().unwrap(), VLC_EINTR);
        assert!(to_ctx.is_killed());

        // I/O wrappers detect pending interruption and succeed otherwise.
        let mut buf = [0u8; 4];
        let mut cursor = Cursor::new(b"test".to_vec());
        assert_eq!(vlc_read_i11e(&mut cursor, &mut buf).unwrap(), 4);
        assert_eq!(&buf, b"test");

        vlc_interrupt_raise(&from_ctx);
        assert!(vlc_read_i11e(&mut cursor, &mut buf).is_err());

        let mut fds = [PollFd::new(0, POLLIN)];
        assert_eq!(vlc_poll_i11e(&mut fds, 0).unwrap(), 0);
    }
}
