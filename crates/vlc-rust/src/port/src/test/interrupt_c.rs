//! Pure-Rust port of `videolan/vlc` `src/test/interrupt.c`.
//!
//! Original upstream file: `src/test/interrupt.c`
//! Copyright (C) 2015 Rémi Denis-Courmont
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[allow(unused_imports)]
use crate::prelude::*;

/// Upstream module identifier (`const char vlc_module_name[] = "test_interrupt"`).
pub const VLC_MODULE_NAME: &str = "test_interrupt";

/// POSIX/VLC error codes exercised by `src/test/interrupt.c`.
pub const EINTR: i32 = 4;
pub const EBADF: i32 = 9;
pub const EAGAIN: i32 = 11;
pub const ENOTSUP: i32 = 95;

/// Poll event flags matching `struct pollfd`.
pub const POLLIN: u16 = 0x0001;
pub const POLLOUT: u16 = 0x0004;
pub const POLLERR: u16 = 0x0008;
pub const POLLHUP: u16 = 0x0010;

type InterruptCallback = Arc<dyn Fn() + Send + Sync>;

struct InterruptState {
    interrupted: bool,
    callback: Option<InterruptCallback>,
    forward_tag: usize,
}

/// Thread-safe interruption context (`vlc_interrupt_t`).
pub struct VlcInterrupt {
    state: Mutex<InterruptState>,
    cond: Condvar,
    interrupted_flag: AtomicBool,
    killed: AtomicBool,
}

impl std::fmt::Debug for VlcInterrupt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcInterrupt")
            .field("interrupted", &self.interrupted_flag.load(Ordering::Relaxed))
            .field("killed", &self.killed.load(Ordering::Relaxed))
            .finish()
    }
}

impl VlcInterrupt {
    /// Creates an initialized interruption context (`vlc_interrupt_create`).
    pub fn create() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(InterruptState {
                interrupted: false,
                callback: None,
                forward_tag: 0,
            }),
            cond: Condvar::new(),
            interrupted_flag: AtomicBool::new(false),
            killed: AtomicBool::new(false),
        })
    }

    /// Raises an interruption on this context (`vlc_interrupt_raise`).
    pub fn raise(&self) {
        let mut state = self.state.lock().unwrap();
        state.interrupted = true;
        self.interrupted_flag.store(true, Ordering::SeqCst);
        self.cond.notify_all();
        if let Some(cb) = state.callback.as_ref() {
            cb();
        }
    }

    /// Marks the interruption context as irreversibly killed and raises it (`vlc_interrupt_kill`).
    pub fn kill(&self) {
        self.killed.store(true, Ordering::SeqCst);
        self.raise();
    }

    /// Returns whether this context was killed.
    pub fn is_killed(&self) -> bool {
        self.killed.load(Ordering::SeqCst)
    }

    /// Returns whether an interruption is currently pending on this context.
    pub fn is_interrupted(&self) -> bool {
        self.interrupted_flag.load(Ordering::SeqCst)
    }

    fn prepare(&self, cb: InterruptCallback, forward_tag: usize) {
        let mut state = self.state.lock().unwrap();
        assert!(
            state.callback.is_none(),
            "interrupt callback already registered on context"
        );
        state.callback = Some(Arc::clone(&cb));
        state.forward_tag = forward_tag;
        if state.interrupted {
            cb();
        }
    }

    fn finish(&self) -> Result<(), i32> {
        let mut state = self.state.lock().unwrap();
        state.callback = None;
        state.forward_tag = 0;
        if state.interrupted {
            state.interrupted = false;
            self.interrupted_flag.store(false, Ordering::SeqCst);
            Err(EINTR)
        } else {
            Ok(())
        }
    }
}

thread_local! {
    static VLC_INTERRUPT_VAR: RefCell<Option<Arc<VlcInterrupt>>> = const { RefCell::new(None) };
    static LAST_ERRNO: Cell<i32> = const { Cell::new(0) };
    static CANCEL_DISABLED: Cell<bool> = const { Cell::new(false) };
    static THREAD_CANCEL_STATE: RefCell<Option<Arc<ThreadCancelState>>> = const { RefCell::new(None) };
}

fn set_last_errno(err: i32) {
    LAST_ERRNO.with(|e| e.set(err));
}

/// Returns the thread-local errno value from the most recent i11e operation.
pub fn vlc_last_errno() -> i32 {
    LAST_ERRNO.with(|e| e.get())
}

/// Creates a new interruption context (`vlc_interrupt_create`).
pub fn vlc_interrupt_create() -> Arc<VlcInterrupt> {
    VlcInterrupt::create()
}

/// Validates and destroys an interruption context (`vlc_interrupt_destroy`).
pub fn vlc_interrupt_destroy(ctx: Arc<VlcInterrupt>) {
    let has_cb = ctx.state.lock().unwrap().callback.is_some();
    assert!(
        !has_cb,
        "cannot destroy interrupt context while callback is registered"
    );
    drop(ctx);
}

/// Sets the calling thread's interruption context and returns the previous one (`vlc_interrupt_set`).
pub fn vlc_interrupt_set(new_ctx: Option<Arc<VlcInterrupt>>) -> Option<Arc<VlcInterrupt>> {
    VLC_INTERRUPT_VAR.with(|slot| std::mem::replace(&mut *slot.borrow_mut(), new_ctx))
}

/// Returns a clone of the calling thread's current interruption context, if any.
pub fn vlc_interrupt_get() -> Option<Arc<VlcInterrupt>> {
    VLC_INTERRUPT_VAR.with(|slot| slot.borrow().clone())
}

/// Raises an interruption through the given context (`vlc_interrupt_raise`).
pub fn vlc_interrupt_raise(ctx: &VlcInterrupt) {
    ctx.raise();
}

/// Marks the given context as killed and raises an interruption (`vlc_interrupt_kill`).
pub fn vlc_interrupt_kill(ctx: &VlcInterrupt) {
    ctx.kill();
}

/// Checks if the calling thread's interruption context has been killed (`vlc_killed`).
pub fn vlc_killed() -> bool {
    vlc_interrupt_get().is_some_and(|ctx| ctx.is_killed())
}

/// Registers a custom interrupt handler on the calling thread's context (`vlc_interrupt_register`).
pub fn vlc_interrupt_register<F>(cb: F)
where
    F: Fn() + Send + Sync + 'static,
{
    if let Some(ctx) = vlc_interrupt_get() {
        ctx.prepare(Arc::new(cb), 0);
    }
}

/// Unregisters the custom interrupt handler and returns `Err(EINTR)` if interrupted (`vlc_interrupt_unregister`).
pub fn vlc_interrupt_unregister() -> Result<(), i32> {
    if let Some(ctx) = vlc_interrupt_get() {
        ctx.finish()
    } else {
        Ok(())
    }
}

/// Forwarding state paired between `vlc_interrupt_forward_start` and `vlc_interrupt_forward_stop`.
#[derive(Default, Debug)]
pub struct VlcInterruptForward {
    to: Option<Arc<VlcInterrupt>>,
    from: Option<Arc<VlcInterrupt>>,
}

/// Enables forwarding of interruptions from the calling thread's context to `to` (`vlc_interrupt_forward_start`).
pub fn vlc_interrupt_forward_start(
    to: Option<&Arc<VlcInterrupt>>,
    data: &mut VlcInterruptForward,
) {
    data.to = None;
    data.from = None;

    let Some(from) = vlc_interrupt_get() else {
        return;
    };
    let to = to
        .expect("vlc_interrupt_forward_start requires a target context when caller has an active context")
        .clone();
    assert!(
        !Arc::ptr_eq(&from, &to),
        "cannot forward an interrupt context to itself"
    );

    data.to = Some(Arc::clone(&to));
    data.from = Some(Arc::clone(&from));

    let tag = Arc::as_ptr(&to) as usize;
    let to_cb = Arc::clone(&to);
    let from_cb = Arc::clone(&from);
    from.prepare(
        Arc::new(move || {
            if from_cb.is_killed() {
                to_cb.kill();
            } else {
                to_cb.raise();
            }
        }),
        tag,
    );
}

/// Undoes `vlc_interrupt_forward_start` and dequeues any forwarded interruption (`vlc_interrupt_forward_stop`).
pub fn vlc_interrupt_forward_stop(data: &mut VlcInterruptForward) -> Result<(), i32> {
    let Some(from) = data.from.take() else {
        data.to = None;
        return Ok(());
    };
    let to = data.to.take();
    let expected_tag = to.as_ref().map_or(0, |t| Arc::as_ptr(t) as usize);
    {
        let state = from.state.lock().unwrap();
        assert_eq!(state.forward_tag, expected_tag);
    }
    from.finish()
}

/// Counting semaphore (`vlc_sem_t`).
#[derive(Debug)]
pub struct VlcSem {
    count: Mutex<usize>,
    cond: Condvar,
}

impl VlcSem {
    /// Initializes a semaphore with `initial` permits (`vlc_sem_init`).
    pub fn new(initial: usize) -> Self {
        Self {
            count: Mutex::new(initial),
            cond: Condvar::new(),
        }
    }

    /// Increments the semaphore count and wakes one waiting thread (`vlc_sem_post`).
    pub fn post(&self) {
        let mut count = self.count.lock().unwrap();
        *count = count.saturating_add(1);
        self.cond.notify_one();
    }

    /// Decrements the semaphore count, blocking if zero (`vlc_sem_wait`).
    pub fn wait(&self) {
        let mut count = self.count.lock().unwrap();
        while *count == 0 {
            count = self.cond.wait(count).unwrap();
        }
        *count -= 1;
    }

    /// Attempts to decrement the semaphore without blocking.
    pub fn try_wait(&self) -> bool {
        let mut count = self.count.lock().unwrap();
        if *count > 0 {
            *count -= 1;
            true
        } else {
            false
        }
    }
}

/// Interruptible variant of `vlc_sem_wait` (`vlc_sem_wait_i11e`).
pub fn vlc_sem_wait_i11e(sem: &Arc<VlcSem>) -> Result<(), i32> {
    let Some(ctx) = vlc_interrupt_get() else {
        sem.wait();
        set_last_errno(0);
        return Ok(());
    };

    let sem_wake = Arc::clone(sem);
    ctx.prepare(
        Arc::new(move || {
            sem_wake.post();
        }),
        0,
    );
    sem.wait();
    let res = ctx.finish();
    if let Err(err) = res {
        set_last_errno(err);
    } else {
        set_last_errno(0);
    }
    res
}

static CLOCK_EPOCH: OnceLock<Instant> = OnceLock::new();

/// Monotonic microsecond clock (`vlc_tick_now`) strictly greater than `VLC_TICK_0`.
pub fn vlc_tick_now() -> VlcTick {
    let epoch = CLOCK_EPOCH.get_or_init(Instant::now);
    let elapsed_us = i64::try_from(epoch.elapsed().as_micros()).unwrap_or(i64::MAX / 2);
    VLC_TICK_0.saturating_add(1_000).saturating_add(elapsed_us)
}

/// Interruptible wait until monotonic `deadline` (`vlc_mwait_i11e`).
pub fn vlc_mwait_i11e(deadline: VlcTick) -> Result<(), i32> {
    let Some(ctx) = vlc_interrupt_get() else {
        let now = vlc_tick_now();
        if deadline > now {
            thread::sleep(Duration::from_micros((deadline - now) as u64));
        }
        set_last_errno(0);
        return Ok(());
    };

    let ctx_wake = Arc::clone(&ctx);
    ctx.prepare(
        Arc::new(move || {
            ctx_wake.cond.notify_all();
        }),
        0,
    );

    {
        let mut state = ctx.state.lock().unwrap();
        while !state.interrupted {
            let now = vlc_tick_now();
            if deadline <= now {
                break;
            }
            let rem_us = (deadline - now) as u64;
            let (guard, wait_res) = ctx
                .cond
                .wait_timeout(state, Duration::from_micros(rem_us))
                .unwrap();
            state = guard;
            if wait_res.timed_out() {
                break;
            }
        }
    }

    let res = ctx.finish();
    set_last_errno(res.err().unwrap_or(0));
    res
}

/// Interruptible sleep for `delay` microseconds (`vlc_msleep_i11e`).
pub fn vlc_msleep_i11e(delay: VlcTick) -> Result<(), i32> {
    vlc_mwait_i11e(vlc_tick_now().saturating_add(delay))
}

struct ChannelState {
    buf: VecDeque<u8>,
    closed: bool,
}

struct Channel {
    state: Mutex<ChannelState>,
    cond: Condvar,
}

impl Channel {
    fn new() -> Self {
        Self {
            state: Mutex::new(ChannelState {
                buf: VecDeque::new(),
                closed: false,
            }),
            cond: Condvar::new(),
        }
    }
}

/// Full-duplex in-memory socket-pair endpoint modeling `fds[0]` / `fds[1]`.
pub struct VlcFd {
    rx: Arc<Channel>,
    tx: Arc<Channel>,
    closed: AtomicBool,
}

impl VlcFd {
    /// Closes this endpoint and notifies the peer of EOF.
    pub fn close(&self) {
        if !self.closed.swap(true, Ordering::SeqCst) {
            let mut tx = self.tx.state.lock().unwrap();
            tx.closed = true;
            self.tx.cond.notify_all();
            let mut rx = self.rx.state.lock().unwrap();
            rx.closed = true;
            self.rx.cond.notify_all();
        }
    }

    fn poll_events(&self, events: u16) -> u16 {
        if self.closed.load(Ordering::SeqCst) {
            return POLLERR | POLLHUP;
        }
        let mut revents = 0u16;
        if (events & POLLIN) != 0 {
            let rx = self.rx.state.lock().unwrap();
            if !rx.buf.is_empty() {
                revents |= POLLIN;
            } else if rx.closed {
                revents |= POLLHUP;
            }
        }
        if (events & POLLOUT) != 0 {
            let tx = self.tx.state.lock().unwrap();
            if tx.closed {
                revents |= POLLERR;
            } else {
                revents |= POLLOUT;
            }
        }
        revents
    }
}

impl Drop for VlcFd {
    fn drop(&mut self) {
        self.close();
    }
}

/// Creates a connected pair of stream endpoints (`vlc_socketpair(PF_LOCAL, SOCK_STREAM, 0, fds, false)`).
pub fn vlc_socketpair() -> VlcResult<(VlcFd, VlcFd)> {
    let ch_0_to_1 = Arc::new(Channel::new());
    let ch_1_to_0 = Arc::new(Channel::new());
    let fd0 = VlcFd {
        rx: Arc::clone(&ch_1_to_0),
        tx: Arc::clone(&ch_0_to_1),
        closed: AtomicBool::new(false),
    };
    let fd1 = VlcFd {
        rx: ch_0_to_1,
        tx: ch_1_to_0,
        closed: AtomicBool::new(false),
    };
    Ok((fd0, fd1))
}

/// Closes a `VlcFd` endpoint (`vlc_close`).
pub fn vlc_close(fd: VlcFd) {
    fd.close();
}

/// Poll descriptor matching `struct pollfd`.
pub struct PollFd<'a> {
    pub fd: &'a VlcFd,
    pub events: u16,
    pub revents: u16,
}

/// Interruptible poll (`vlc_poll_i11e`).
///
/// Returns `Ok(ready_count)` on readiness/timeout or `Err(EINTR)` (setting `vlc_last_errno()`)
/// if interrupted.
pub fn vlc_poll_i11e(mut fds: Option<&mut [PollFd<'_>]>, timeout_ms: i32) -> Result<usize, i32> {
    let ctx = vlc_interrupt_get();

    if let Some(ref ctx) = ctx {
        let ctx_wake = Arc::clone(ctx);
        ctx.prepare(
            Arc::new(move || {
                ctx_wake.cond.notify_all();
            }),
            0,
        );
    }

    let start = Instant::now();
    let timeout_dur = if timeout_ms < 0 {
        None
    } else {
        Some(Duration::from_millis(timeout_ms as u64))
    };

    let mut ready_count = 0usize;
    loop {
        if ctx.as_ref().is_some_and(|c| c.is_interrupted()) {
            break;
        }

        if let Some(slice) = fds.as_deref_mut() {
            ready_count = 0;
            for pfd in slice.iter_mut() {
                pfd.revents = pfd.fd.poll_events(pfd.events);
                if pfd.revents != 0 {
                    ready_count += 1;
                }
            }
            if ready_count > 0 {
                break;
            }
        }

        if timeout_ms == 0 {
            break;
        }

        let remaining = match timeout_dur {
            Some(total) => match total.checked_sub(start.elapsed()) {
                Some(rem) if !rem.is_zero() => rem,
                _ => break,
            },
            None => Duration::from_millis(1),
        };

        if let Some(ref ctx) = ctx {
            let step = remaining.min(Duration::from_millis(1));
            let state = ctx.state.lock().unwrap();
            if state.interrupted {
                break;
            }
            let _ = ctx.cond.wait_timeout(state, step).unwrap();
        } else {
            let step = remaining.min(Duration::from_millis(1));
            thread::sleep(step);
        }
    }

    if let Some(ctx) = ctx {
        if let Err(err) = ctx.finish() {
            set_last_errno(err);
            return Err(err);
        }
    }

    set_last_errno(0);
    Ok(ready_count)
}

/// Interruptible write (`vlc_write_i11e`).
pub fn vlc_write_i11e(fd: &VlcFd, buf: &[u8]) -> Result<usize, i32> {
    if fd.closed.load(Ordering::SeqCst) {
        set_last_errno(EBADF);
        return Err(EBADF);
    }

    if let Some(ctx) = vlc_interrupt_get() {
        let tx_wake = Arc::clone(&fd.tx);
        ctx.prepare(
            Arc::new(move || {
                let _g = tx_wake.state.lock().unwrap();
                tx_wake.cond.notify_all();
            }),
            0,
        );
        if ctx.is_interrupted() {
            let err = ctx.finish().err().unwrap_or(EINTR);
            set_last_errno(err);
            return Err(err);
        }
        let mut tx = fd.tx.state.lock().unwrap();
        if tx.closed {
            drop(tx);
            let _ = ctx.finish();
            set_last_errno(EBADF);
            return Err(EBADF);
        }
        tx.buf.extend(buf.iter().copied());
        fd.tx.cond.notify_all();
        drop(tx);
        if let Err(err) = ctx.finish() {
            set_last_errno(err);
            return Err(err);
        }
        set_last_errno(0);
        return Ok(buf.len());
    }

    let mut tx = fd.tx.state.lock().unwrap();
    if tx.closed {
        set_last_errno(EBADF);
        return Err(EBADF);
    }
    tx.buf.extend(buf.iter().copied());
    fd.tx.cond.notify_all();
    set_last_errno(0);
    Ok(buf.len())
}

/// Interruptible read (`vlc_read_i11e`).
pub fn vlc_read_i11e(fd: &VlcFd, buf: &mut [u8]) -> Result<usize, i32> {
    if fd.closed.load(Ordering::SeqCst) {
        set_last_errno(EBADF);
        return Err(EBADF);
    }

    let ctx = vlc_interrupt_get();
    if let Some(ref ctx) = ctx {
        let rx_wake = Arc::clone(&fd.rx);
        ctx.prepare(
            Arc::new(move || {
                let _g = rx_wake.state.lock().unwrap();
                rx_wake.cond.notify_all();
            }),
            0,
        );
    }

    let mut read_len = 0usize;
    {
        let mut rx = fd.rx.state.lock().unwrap();
        loop {
            if ctx.as_ref().is_some_and(|c| c.is_interrupted()) {
                break;
            }
            if !rx.buf.is_empty() || rx.closed || buf.is_empty() {
                break;
            }
            rx = fd.rx.cond.wait(rx).unwrap();
        }
        let interrupted = ctx.as_ref().is_some_and(|c| c.is_interrupted());
        if !interrupted {
            while read_len < buf.len() {
                let Some(byte) = rx.buf.pop_front() else {
                    break;
                };
                buf[read_len] = byte;
                read_len += 1;
            }
        }
    }

    if let Some(ctx) = ctx {
        if let Err(err) = ctx.finish() {
            set_last_errno(err);
            return Err(err);
        }
    }

    set_last_errno(0);
    Ok(read_len)
}

/// Interruptible datagram/stream send (`vlc_sendto_i11e`).
pub fn vlc_sendto_i11e(fd: &VlcFd, buf: &[u8], _flags: i32) -> Result<usize, i32> {
    vlc_write_i11e(fd, buf)
}

/// Interruptible datagram/stream receive (`vlc_recvfrom_i11e`).
pub fn vlc_recvfrom_i11e(fd: &VlcFd, buf: &mut [u8], _flags: i32) -> Result<usize, i32> {
    vlc_read_i11e(fd, buf)
}

/// Interruptible accept (`vlc_accept_i11e`).
///
/// Always fails with `Err(EINTR)` when interrupted, or `Err(ENOTSUP)` on a non-listening stream pair.
pub fn vlc_accept_i11e(fd: &VlcFd, _nonblock: bool) -> Result<VlcFd, i32> {
    let mut pollfd = [PollFd {
        fd,
        events: POLLIN,
        revents: 0,
    }];
    vlc_poll_i11e(Some(&mut pollfd), 0)?;
    set_last_errno(ENOTSUP);
    Err(ENOTSUP)
}

/// Cooperative cancellation state for worker threads (modeling `vlc_clone`/`vlc_cancel`).
#[derive(Debug)]
pub struct ThreadCancelState {
    canceled: Mutex<bool>,
    cond: Condvar,
}

impl ThreadCancelState {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            canceled: Mutex::new(false),
            cond: Condvar::new(),
        })
    }

    fn request_cancel(&self) {
        let mut canceled = self.canceled.lock().unwrap();
        *canceled = true;
        self.cond.notify_all();
    }

    fn is_canceled(&self) -> bool {
        *self.canceled.lock().unwrap()
    }
}

/// Join handle paired with cooperative cancellation state (`vlc_thread_t`).
pub struct VlcThread<T> {
    handle: JoinHandle<T>,
    cancel_state: Arc<ThreadCancelState>,
}

/// Spawns a thread with attached cooperative cancellation state (`vlc_clone`).
pub fn vlc_clone<F, T>(f: F) -> VlcThread<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    let cancel_state = ThreadCancelState::new();
    let child_cancel = Arc::clone(&cancel_state);
    let handle = thread::spawn(move || {
        THREAD_CANCEL_STATE.with(|slot| {
            *slot.borrow_mut() = Some(child_cancel);
        });
        struct ClearOnDrop;
        impl Drop for ClearOnDrop {
            fn drop(&mut self) {
                THREAD_CANCEL_STATE.with(|slot| {
                    *slot.borrow_mut() = None;
                });
                VLC_INTERRUPT_VAR.with(|slot| {
                    *slot.borrow_mut() = None;
                });
            }
        }
        let _guard = ClearOnDrop;
        f()
    });
    VlcThread {
        handle,
        cancel_state,
    }
}

/// Requests cooperative cancellation of `thread` (`vlc_cancel`).
pub fn vlc_cancel<T>(thread: &VlcThread<T>) {
    thread.cancel_state.request_cancel();
}

/// Joins `thread` and returns its output (`vlc_join`).
pub fn vlc_join<T>(thread: VlcThread<T>) -> T {
    thread.handle.join().expect("worker thread panicked")
}

/// Disables thread cancellation on the current thread and returns the prior state (`vlc_savecancel`).
pub fn vlc_savecancel() -> bool {
    CANCEL_DISABLED.with(|c| c.replace(true))
}

/// Restores thread cancellation state (`vlc_restorecancel`).
pub fn vlc_restorecancel(prev: bool) {
    CANCEL_DISABLED.with(|c| c.set(prev));
}

/// Blocks at a cancellation point until the thread is canceled (`pause()` in `test_thread_cancel`).
pub fn vlc_pause_until_canceled() {
    let state = THREAD_CANCEL_STATE.with(|slot| slot.borrow().clone());
    let Some(state) = state else {
        return;
    };
    if CANCEL_DISABLED.with(|c| c.get()) {
        return;
    }
    let mut canceled = state.canceled.lock().unwrap();
    while !*canceled {
        canceled = state.cond.wait(canceled).unwrap();
    }
}

/// Callback invoked by `test_context_simple` (`interrupt_callback`).
fn interrupt_callback(sem: &VlcSem) {
    sem.post();
}

/// Unreachable callback used to verify `vlc_interrupt_register` is a no-op without context.
fn unreachable_callback() {
    panic!("unreachable_callback invoked without an active interrupt context");
}

/// Faithful port of `test_context_simple(vlc_interrupt_t *ctx)`.
pub fn test_context_simple(ctx: &Arc<VlcInterrupt>, sem: &Arc<VlcSem>, fds: &(VlcFd, VlcFd)) {
    let mut octx = vlc_interrupt_set(Some(Arc::clone(ctx)));
    assert!(octx.is_none());
    octx = vlc_interrupt_set(None);
    assert!(Arc::ptr_eq(octx.as_ref().unwrap(), ctx));
    octx = vlc_interrupt_set(Some(Arc::clone(ctx)));
    assert!(octx.is_none());
    octx = vlc_interrupt_set(Some(Arc::clone(ctx)));
    assert!(Arc::ptr_eq(octx.as_ref().unwrap(), ctx));

    let sem_cb = Arc::clone(sem);
    vlc_interrupt_register(move || interrupt_callback(&sem_cb));
    vlc_interrupt_raise(ctx);
    sem.wait();
    let _ = vlc_interrupt_unregister();

    sem.post();
    assert_eq!(vlc_sem_wait_i11e(sem), Ok(()));

    vlc_interrupt_raise(ctx);
    assert_eq!(vlc_sem_wait_i11e(sem), Err(EINTR));

    sem.post();
    vlc_interrupt_raise(ctx);
    assert_eq!(vlc_sem_wait_i11e(sem), Err(EINTR));
    assert_eq!(vlc_sem_wait_i11e(sem), Ok(()));

    vlc_interrupt_raise(ctx);
    sem.post();
    assert_eq!(vlc_sem_wait_i11e(sem), Err(EINTR));
    assert_eq!(vlc_sem_wait_i11e(sem), Ok(()));

    assert_eq!(vlc_mwait_i11e(1), Ok(()));
    vlc_interrupt_raise(ctx);
    assert_eq!(vlc_mwait_i11e(CLOCK_FREQ * 10_000_000), Err(EINTR));

    assert_eq!(vlc_poll_i11e(None, 1), Ok(0));
    vlc_interrupt_raise(ctx);
    assert_eq!(vlc_poll_i11e(None, 1_000_000_000), Err(EINTR));
    assert_eq!(vlc_last_errno(), EINTR);

    let mut c = [12u8];
    assert_eq!(vlc_write_i11e(&fds.0, &c), Ok(1));
    c[0] = 0;
    assert_eq!(vlc_read_i11e(&fds.1, &mut c), Ok(1));
    assert_eq!(c[0], 12);
    vlc_interrupt_raise(ctx);
    assert_eq!(vlc_read_i11e(&fds.1, &mut c), Err(EINTR));
    assert_eq!(vlc_last_errno(), EINTR);

    c[0] = 42;
    assert_eq!(vlc_sendto_i11e(&fds.0, &c, 0), Ok(1));
    c[0] = 0;
    assert_eq!(vlc_recvfrom_i11e(&fds.1, &mut c, 0), Ok(1));
    assert_eq!(c[0], 42);
    vlc_interrupt_raise(ctx);
    assert_eq!(vlc_recvfrom_i11e(&fds.1, &mut c, 0), Err(EINTR));
    assert_eq!(vlc_last_errno(), EINTR);

    vlc_interrupt_raise(ctx);
    assert!(vlc_accept_i11e(&fds.1, true).is_err());

    octx = vlc_interrupt_set(None);
    assert!(Arc::ptr_eq(octx.as_ref().unwrap(), ctx));
    octx = vlc_interrupt_set(None);
    assert!(octx.is_none());
}

/// Faithful port of `test_thread_simple(void *data)`.
pub fn test_thread_simple(ctx: Arc<VlcInterrupt>, sem: Arc<VlcSem>, fds: Arc<(VlcFd, VlcFd)>) {
    vlc_interrupt_set(Some(Arc::clone(&ctx)));
    assert_eq!(vlc_sem_wait_i11e(&sem), Err(EINTR));
    assert_eq!(vlc_sem_wait_i11e(&sem), Ok(()));
    sem.wait();

    let octx = vlc_interrupt_set(None);
    assert!(Arc::ptr_eq(octx.as_ref().unwrap(), &ctx));

    test_context_simple(&ctx, &sem, &fds);
}

/// Faithful port of `test_thread_cleanup(void *data)`.
pub fn test_thread_cleanup(ctx: Arc<VlcInterrupt>, sem: Arc<VlcSem>, fds: Arc<(VlcFd, VlcFd)>) {
    test_context_simple(&ctx, &sem, &fds);
    // Test context clearing on thread exit without explicit `vlc_interrupt_set(None)`.
    vlc_interrupt_set(Some(ctx));
}

/// Faithful port of `test_thread_cancel(void *data)`.
pub fn test_thread_cancel(ctx: Arc<VlcInterrupt>, sem: Arc<VlcSem>, fds: Arc<(VlcFd, VlcFd)>) {
    let canc = vlc_savecancel();
    test_context_simple(&ctx, &sem, &fds);
    vlc_restorecancel(canc);

    // Test context clearing on cancellation.
    vlc_interrupt_set(Some(ctx));
    vlc_pause_until_canceled();
}

/// Runs the full `main(void)` suite from `src/test/interrupt.c`.
pub fn run_interrupt_suite() -> VlcResult<()> {
    let ctx = vlc_interrupt_create();
    vlc_interrupt_destroy(ctx);

    let sem = Arc::new(VlcSem::new(0));
    let ctx = vlc_interrupt_create();
    let fds = Arc::new(vlc_socketpair()?);

    test_context_simple(&ctx, &sem, &fds);

    let th = vlc_clone({
        let ctx = Arc::clone(&ctx);
        let sem = Arc::clone(&sem);
        let fds = Arc::clone(&fds);
        move || test_thread_simple(ctx, sem, fds)
    });
    vlc_interrupt_raise(&ctx);
    sem.post();
    sem.post();
    vlc_join(th);

    let th = vlc_clone({
        let ctx = Arc::clone(&ctx);
        let sem = Arc::clone(&sem);
        let fds = Arc::clone(&fds);
        move || test_thread_cleanup(ctx, sem, fds)
    });
    vlc_join(th);

    let th = vlc_clone({
        let ctx = Arc::clone(&ctx);
        let sem = Arc::clone(&sem);
        let fds = Arc::clone(&fds);
        move || test_thread_cancel(ctx, sem, fds)
    });
    vlc_cancel(&th);
    vlc_join(th);

    assert_eq!(Arc::strong_count(&ctx), 1);
    vlc_interrupt_destroy(ctx);

    // Tests without interrupt context
    sem.post();
    assert_eq!(vlc_sem_wait_i11e(&sem), Ok(()));
    assert_eq!(vlc_mwait_i11e(1), Ok(()));
    assert_eq!(vlc_poll_i11e(None, 1), Ok(0));

    vlc_interrupt_register(unreachable_callback);
    assert_eq!(vlc_interrupt_unregister(), Ok(()));

    let mut data = VlcInterruptForward::default();
    vlc_interrupt_forward_start(None, &mut data);
    assert_eq!(vlc_interrupt_forward_stop(&mut data), Ok(()));

    drop(fds);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_context_simple_and_io() {
        let sem = Arc::new(VlcSem::new(0));
        let ctx = vlc_interrupt_create();
        let fds = vlc_socketpair().expect("socketpair");
        test_context_simple(&ctx, &sem, &fds);
        assert_eq!(Arc::strong_count(&ctx), 1);
        vlc_interrupt_destroy(ctx);
        vlc_close(fds.1);
        vlc_close(fds.0);
    }

    #[test]
    fn test_multithreaded_simple_cleanup_and_cancel() {
        run_interrupt_suite().expect("full interrupt test suite");
    }

    #[test]
    fn test_without_interrupt_context() {
        assert!(vlc_interrupt_get().is_none());
        let sem = Arc::new(VlcSem::new(0));
        sem.post();
        assert_eq!(vlc_sem_wait_i11e(&sem), Ok(()));
        assert_eq!(vlc_mwait_i11e(1), Ok(()));
        assert_eq!(vlc_poll_i11e(None, 1), Ok(0));

        vlc_interrupt_register(unreachable_callback);
        assert_eq!(vlc_interrupt_unregister(), Ok(()));

        let target = vlc_interrupt_create();
        let mut fwd = VlcInterruptForward::default();
        vlc_interrupt_forward_start(Some(&target), &mut fwd);
        assert_eq!(vlc_interrupt_forward_stop(&mut fwd), Ok(()));
        assert!(!target.is_interrupted());
        vlc_interrupt_destroy(target);
    }

    #[test]
    fn test_kill_and_forwarding_propagation() {
        let from = vlc_interrupt_create();
        let to = vlc_interrupt_create();

        assert!(vlc_interrupt_set(Some(Arc::clone(&from))).is_none());
        assert!(!vlc_killed());

        let mut fwd = VlcInterruptForward::default();
        vlc_interrupt_forward_start(Some(&to), &mut fwd);
        vlc_interrupt_kill(&from);

        assert!(vlc_killed());
        assert!(to.is_killed());
        assert!(to.is_interrupted());
        assert_eq!(vlc_interrupt_forward_stop(&mut fwd), Err(EINTR));

        // Clear remaining state on `to` via unregister on a thread attached to `to`.
        let prev = vlc_interrupt_set(Some(Arc::clone(&to)));
        assert!(Arc::ptr_eq(prev.as_ref().unwrap(), &from));
        assert_eq!(vlc_interrupt_unregister(), Err(EINTR));
        assert!(vlc_killed());
        assert!(vlc_interrupt_set(None).is_some());

        vlc_interrupt_destroy(from);
        vlc_interrupt_destroy(to);
    }
}
