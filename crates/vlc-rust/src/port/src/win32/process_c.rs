//! Pure-Rust port of `videolan/vlc` `src/win32/process.c` (Win32 process management).
//!
//! Upstream provenance:
//! - Source: `src/win32/process.c` (Copyright © 2025 Videolabs, VideoLAN and VLC authors)
//! - Author: Gabriel Lafond Thenaille <gabriel@videolabs.io>
//! - License: LGPL-2.1-or-later
//!
//! Provides the `VlcProcess` process-spawning, termination, kill/abort, and
//! timeout-aware I/O abstractions along with a faithful safe-Rust model of the
//! Win32 overlapped-I/O polling, cancellation, and error-mapping state machine.

use std::collections::VecDeque;
use std::io::{ErrorKind, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Upstream `HAVE_VLC_PROCESS_SPAWN` feature assertion constant.
pub const HAVE_VLC_PROCESS_SPAWN: bool = true;

/// Exit code passed to `TerminateProcess` in `vlc_process_Kill`.
pub const PROCESS_KILL_EXIT_CODE: u32 = 15;

/// Default bounded pipe buffer size used for non-blocking/timed safe I/O.
pub const PIPE_BUFFER_CAPACITY: usize = 65_536;

/// Win32 error codes referenced by `src/win32/process.c`.
pub const ERROR_HANDLE_EOF: u32 = 38;
pub const ERROR_BROKEN_PIPE: u32 = 109;
pub const ERROR_NO_DATA: u32 = 232;
pub const ERROR_PIPE_NOT_CONNECTED: u32 = 233;
pub const ERROR_OPERATION_ABORTED: u32 = 995;
pub const ERROR_IO_PENDING: u32 = 997;

/// Win32 `WaitForSingleObjectEx` status codes referenced by `src/win32/process.c`.
pub const WAIT_OBJECT_0: u32 = 0x0000_0000;
pub const WAIT_IO_COMPLETION: u32 = 0x0000_00C0;
pub const WAIT_TIMEOUT: u32 = 0x0000_0102;
pub const WAIT_FAILED: u32 = 0xFFFF_FFFF;

/// Errno-like result codes produced by the Win32 overlapped poll/cancel logic.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Win32Errno {
    /// `VLC_SUCCESS` (`0`).
    Success,
    /// `EPIPE` (broken pipe / disconnected write end).
    Epipe,
    /// `EINVAL` (invalid handle or unexpected I/O error).
    Einval,
    /// `ENOMEM` (failed handle duplication or allocation).
    Enomem,
    /// `EINTR` (interrupted via APC / `vlc_interrupt`).
    Eintr,
    /// `ETIMEDOUT` (overlapped wait timed out).
    Etimedout,
}

impl Win32Errno {
    /// Numeric VLC/errno representation.
    pub const fn as_raw(self) -> i32 {
        match self {
            Self::Success => 0,
            Self::Epipe => 32,
            Self::Einval => 22,
            Self::Enomem => 12,
            Self::Eintr => 4,
            Self::Etimedout => 110,
        }
    }

    /// Converts a non-success status into `VlcError`.
    pub fn to_vlc_error(self) -> VlcError {
        match self {
            Self::Success => VlcError::Generic("unexpected success code".to_string()),
            Self::Epipe => VlcError::Io("broken pipe (EPIPE)".to_string()),
            Self::Einval => VlcError::InvalidArg("invalid process handle or state (EINVAL)".to_string()),
            Self::Enomem => VlcError::NoMem,
            Self::Eintr => VlcError::Io("operation interrupted (EINTR)".to_string()),
            Self::Etimedout => VlcError::Timeout,
        }
    }
}

/// Safe-Rust representation of `vlc_interrupt` APC wake registration
/// (`vlc_process_WindowsPoll_i11e_wake` / `vlc_process_WindowsPoll_i11e_wake_self`).
#[derive(Debug, Default)]
pub struct InterruptToken {
    interrupted: AtomicBool,
    wakers: Mutex<Vec<Arc<Condvar>>>,
}

impl InterruptToken {
    /// Creates an un-interrupted wake token.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a `Condvar` to be notified when `interrupt()` is triggered.
    pub fn register_waker(&self, cv: Arc<Condvar>) {
        if let Ok(mut guard) = self.wakers.lock() {
            guard.push(cv);
        }
    }

    /// Triggers an interrupt and wakes all registered waiters.
    pub fn interrupt(&self) {
        self.interrupted.store(true, Ordering::Release);
        if let Ok(guard) = self.wakers.lock() {
            for cv in guard.iter() {
                cv.notify_all();
            }
        }
    }

    /// Clears the interrupted flag.
    pub fn reset(&self) {
        self.interrupted.store(false, Ordering::Release);
    }

    /// Returns `true` if an interrupt has been signaled.
    pub fn is_interrupted(&self) -> bool {
        self.interrupted.load(Ordering::Acquire)
    }
}

/// Maps the result of a failed Win32 overlapped operation to a `Win32Errno`,
/// directly matching `vlc_process_WindowsMapIoResult`.
pub fn windows_map_io_result(
    error: u32,
    bytes: &mut u32,
    is_read: bool,
    dflt: Win32Errno,
) -> Win32Errno {
    if is_read {
        if error == ERROR_BROKEN_PIPE || error == ERROR_HANDLE_EOF {
            *bytes = 0;
            return Win32Errno::Success;
        }
    } else if error == ERROR_BROKEN_PIPE
        || error == ERROR_NO_DATA
        || error == ERROR_PIPE_NOT_CONNECTED
    {
        return Win32Errno::Epipe;
    }
    dflt
}

/// Outcome of an overlapped Win32 query (`GetOverlappedResult`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum OverlappedResult {
    /// Operation completed with `bytes` transferred.
    Completed(u32),
    /// Operation failed with Win32 `GetLastError()` code and partial `bytes`.
    Failed { error: u32, bytes: u32 },
}

/// Abstraction over Win32 overlapped handle operations so `windows_cancel_poll`
/// and `windows_poll` can be executed and verified deterministically in safe Rust.
pub trait OverlappedChannel {
    /// Duplicates the current thread handle for interrupt wake registration (`DuplicateHandle`).
    fn duplicate_thread_handle(&mut self) -> bool;

    /// Closes the duplicated thread handle (`CloseHandle`).
    fn close_thread_handle(&mut self);

    /// Waits on the overlapped event (`WaitForSingleObjectEx(..., timeout_ms, TRUE)`).
    fn wait_event(&mut self, timeout_ms: VlcTick) -> u32;

    /// Queries the overlapped transfer result (`GetOverlappedResult`).
    fn get_overlapped_result(&mut self, wait: bool) -> OverlappedResult;

    /// Cancels the pending overlapped I/O (`CancelIoEx`).
    fn cancel_io(&mut self);
}

/// Cancels a pending overlapped operation and waits for its completion,
/// directly matching `vlc_process_WindowsCancelPoll`.
pub fn windows_cancel_poll<C: OverlappedChannel>(
    channel: &mut C,
    bytes: &mut u32,
    size: u32,
    is_read: bool,
    cancel_err: Win32Errno,
) -> Win32Errno {
    channel.cancel_io();
    match channel.get_overlapped_result(true) {
        OverlappedResult::Completed(n) => {
            *bytes = n;
            Win32Errno::Success
        }
        OverlappedResult::Failed {
            error,
            bytes: partial,
        } => {
            *bytes = partial;
            if error == ERROR_OPERATION_ABORTED {
                if *bytes > 0 && *bytes <= size {
                    return Win32Errno::Success;
                }
                *bytes = 0;
                return cancel_err;
            }
            windows_map_io_result(error, bytes, is_read, Win32Errno::Einval)
        }
    }
}

/// Polls an overlapped Win32 I/O operation with interrupt and timeout handling,
/// directly matching `vlc_process_WindowsPoll`.
pub fn windows_poll<C: OverlappedChannel>(
    channel: &mut C,
    interrupt: &InterruptToken,
    bytes: &mut u32,
    size: u32,
    is_read: bool,
    timeout_ms: VlcTick,
) -> Win32Errno {
    if !channel.duplicate_thread_handle() {
        return windows_cancel_poll(channel, bytes, size, is_read, Win32Errno::Enomem);
    }

    let wait_result = channel.wait_event(timeout_ms);
    let interrupted = interrupt.is_interrupted();
    channel.close_thread_handle();

    if interrupted {
        return windows_cancel_poll(channel, bytes, size, is_read, Win32Errno::Eintr);
    }

    match wait_result {
        WAIT_OBJECT_0 => match channel.get_overlapped_result(false) {
            OverlappedResult::Completed(n) => {
                *bytes = n;
                Win32Errno::Success
            }
            OverlappedResult::Failed {
                error,
                bytes: partial,
            } => {
                *bytes = partial;
                windows_map_io_result(error, bytes, is_read, Win32Errno::Einval)
            }
        },
        WAIT_TIMEOUT => windows_cancel_poll(channel, bytes, size, is_read, Win32Errno::Etimedout),
        WAIT_IO_COMPLETION => windows_cancel_poll(channel, bytes, size, is_read, Win32Errno::Eintr),
        _ => windows_cancel_poll(channel, bytes, size, is_read, Win32Errno::Einval),
    }
}

struct PipeBufferInner {
    queue: VecDeque<u8>,
    eof: bool,
    closed: bool,
    error: Option<VlcError>,
}

struct PipeBufferState {
    lock: Mutex<PipeBufferInner>,
    cv: Arc<Condvar>,
}

impl PipeBufferState {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            lock: Mutex::new(PipeBufferInner {
                queue: VecDeque::new(),
                eof: false,
                closed: false,
                error: None,
            }),
            cv: Arc::new(Condvar::new()),
        })
    }

    fn close(&self) {
        if let Ok(mut guard) = self.lock.lock() {
            guard.closed = true;
        }
        self.cv.notify_all();
    }
}

fn reader_worker(mut stream: Box<dyn Read + Send>, state: Arc<PipeBufferState>) {
    let mut chunk = [0u8; 4096];
    loop {
        {
            let mut guard = match state.lock.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            while !guard.closed && guard.queue.len() >= PIPE_BUFFER_CAPACITY {
                guard = match state.cv.wait(guard) {
                    Ok(g) => g,
                    Err(_) => return,
                };
            }
            if guard.closed {
                return;
            }
        }

        match stream.read(&mut chunk) {
            Ok(0) => {
                if let Ok(mut guard) = state.lock.lock() {
                    guard.eof = true;
                }
                state.cv.notify_all();
                return;
            }
            Ok(n) => {
                if let Ok(mut guard) = state.lock.lock() {
                    guard.queue.extend(&chunk[..n]);
                }
                state.cv.notify_all();
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) if e.kind() == ErrorKind::BrokenPipe => {
                if let Ok(mut guard) = state.lock.lock() {
                    guard.eof = true;
                }
                state.cv.notify_all();
                return;
            }
            Err(e) => {
                if let Ok(mut guard) = state.lock.lock() {
                    guard.error = Some(VlcError::Io(e.to_string()));
                }
                state.cv.notify_all();
                return;
            }
        }
    }
}

fn writer_worker(mut stream: Box<dyn Write + Send>, state: Arc<PipeBufferState>) {
    loop {
        let next_chunk: Vec<u8> = {
            let mut guard = match state.lock.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            while !guard.closed && guard.queue.is_empty() {
                guard = match state.cv.wait(guard) {
                    Ok(g) => g,
                    Err(_) => return,
                };
            }
            if guard.closed && guard.queue.is_empty() {
                return;
            }
            let n = guard.queue.len().min(4096);
            guard.queue.drain(..n).collect()
        };

        let mut offset = 0;
        while offset < next_chunk.len() {
            match stream.write(&next_chunk[offset..]) {
                Ok(0) => {
                    if let Ok(mut guard) = state.lock.lock() {
                        guard.error = Some(Win32Errno::Epipe.to_vlc_error());
                    }
                    state.cv.notify_all();
                    return;
                }
                Ok(n) => {
                    offset += n;
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) if e.kind() == ErrorKind::BrokenPipe => {
                    if let Ok(mut guard) = state.lock.lock() {
                        guard.error = Some(Win32Errno::Epipe.to_vlc_error());
                    }
                    state.cv.notify_all();
                    return;
                }
                Err(e) => {
                    if let Ok(mut guard) = state.lock.lock() {
                        guard.error = Some(VlcError::Io(e.to_string()));
                    }
                    state.cv.notify_all();
                    return;
                }
            }
        }
        let _ = stream.flush();
        state.cv.notify_all();
    }
}

/// Safe-Rust port of `struct vlc_process` from `src/win32/process.c`.
///
/// Manages a spawned child process with redirected standard input and output,
/// supporting concurrent single-reader / single-writer timeout I/O and
/// prompt cancellation via [`VlcProcess::kill`].
pub struct VlcProcess {
    pid: u32,
    child: Mutex<Option<Child>>,
    reader_state: Arc<PipeBufferState>,
    writer_state: Arc<PipeBufferState>,
    reader_thread: Option<JoinHandle<()>>,
    writer_thread: Option<JoinHandle<()>>,
    killed: AtomicBool,
    interrupt: Arc<InterruptToken>,
}

impl VlcProcess {
    /// Spawns a new process with piped stdin and stdout and inherited stderr,
    /// matching `vlc_process_Spawn(path, argc, argv)`.
    pub fn spawn(path: &str, args: &[&str]) -> VlcResult<Self> {
        if path.is_empty() {
            return Err(VlcError::InvalidArg("process path must not be empty".to_string()));
        }

        let mut cmd = Command::new(path);
        cmd.args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());

        let mut child = cmd.spawn().map_err(|e| match e.kind() {
            ErrorKind::NotFound => VlcError::NotFound(format!("executable not found: {path}")),
            _ => VlcError::Io(format!("failed to spawn `{path}`: {e}")),
        })?;

        let pid = child.id();
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| VlcError::Io("failed to capture child stdout".to_string()))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| VlcError::Io("failed to capture child stdin".to_string()))?;

        Ok(Self::from_parts(
            pid,
            Some(child),
            Box::new(stdout),
            Box::new(stdin),
        ))
    }

    /// Constructs a `VlcProcess` around arbitrary `Read` / `Write` pipe endpoints.
    ///
    /// Useful both internally for [`VlcProcess::spawn`] and for deterministic
    /// in-memory pipe testing without spawning external OS processes.
    pub fn from_io(
        pid: u32,
        reader: Box<dyn Read + Send>,
        writer: Box<dyn Write + Send>,
    ) -> Self {
        Self::from_parts(pid, None, reader, writer)
    }

    fn from_parts(
        pid: u32,
        child: Option<Child>,
        reader: Box<dyn Read + Send>,
        writer: Box<dyn Write + Send>,
    ) -> Self {
        let reader_state = PipeBufferState::new();
        let writer_state = PipeBufferState::new();
        let interrupt = Arc::new(InterruptToken::new());
        interrupt.register_waker(Arc::clone(&reader_state.cv));
        interrupt.register_waker(Arc::clone(&writer_state.cv));

        let r_state = Arc::clone(&reader_state);
        let reader_thread = thread::spawn(move || reader_worker(reader, r_state));

        let w_state = Arc::clone(&writer_state);
        let writer_thread = thread::spawn(move || writer_worker(writer, w_state));

        Self {
            pid,
            child: Mutex::new(child),
            reader_state,
            writer_state,
            reader_thread: Some(reader_thread),
            writer_thread: Some(writer_thread),
            killed: AtomicBool::new(false),
            interrupt,
        }
    }

    /// Returns the OS process identifier (`pid_t`).
    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// Returns `true` if [`VlcProcess::kill`] has been called on this process.
    pub fn is_killed(&self) -> bool {
        self.killed.load(Ordering::Acquire)
    }

    /// Returns the shared interrupt wake token for this process.
    pub fn interrupt_token(&self) -> &Arc<InterruptToken> {
        &self.interrupt
    }

    /// Terminates the process and cancels all pending/future I/O,
    /// matching `vlc_process_Kill`.
    ///
    /// Safe to call multiple times: subsequent `fd_read` calls report EOF (`Ok(0)`)
    /// and `fd_write` calls fail with broken pipe (`EPIPE`).
    pub fn kill(&self) {
        if let Ok(mut guard) = self.child.lock() {
            if let Some(child) = guard.as_mut() {
                let _ = child.kill();
            }
        }
        self.killed.store(true, Ordering::Release);
        self.reader_state.close();
        self.writer_state.close();
    }

    /// Closes pipes, optionally kills the process, waits for exit, and returns
    /// the process exit status, matching `vlc_process_Terminate`.
    pub fn terminate(mut self, kill_process: bool) -> VlcResult<i32> {
        if kill_process {
            self.kill();
        } else {
            self.writer_state.close();
        }

        if let Some(handle) = self.writer_thread.take() {
            let _ = handle.join();
        }

        let mut exit_code = 0;
        let mut wait_err: Option<VlcError> = None;
        if let Ok(mut guard) = self.child.lock() {
            if let Some(mut child) = guard.take() {
                match child.wait() {
                    Ok(status) => {
                        exit_code = status.code().unwrap_or(if kill_process {
                            PROCESS_KILL_EXIT_CODE as i32
                        } else {
                            -1
                        });
                    }
                    Err(e) => {
                        wait_err = Some(VlcError::Io(format!("waitpid failed: {e}")));
                    }
                }
            }
        }

        self.reader_state.close();
        if let Some(handle) = self.reader_thread.take() {
            let _ = handle.join();
        }
        self.pid = 0;

        if let Some(err) = wait_err {
            return Err(err);
        }
        Ok(exit_code)
    }

    /// Reads up to `buf.len()` bytes from the process's stdout within `timeout_ms`,
    /// matching `vlc_process_fd_Read`.
    ///
    /// Returns `Ok(0)` on EOF or after [`VlcProcess::kill`], `Err(VlcError::Timeout)`
    /// on timeout, and `Err(...)` on I/O failure or interrupt.
    pub fn fd_read(&self, buf: &mut [u8], timeout_ms: VlcTick) -> VlcResult<usize> {
        if self.killed.load(Ordering::Acquire) {
            return Ok(0);
        }
        if buf.is_empty() {
            return Ok(0);
        }
        if self.interrupt.is_interrupted() {
            return Err(Win32Errno::Eintr.to_vlc_error());
        }

        let deadline = if timeout_ms < 0 {
            None
        } else {
            Some(Instant::now() + Duration::from_millis(timeout_ms as u64))
        };

        let mut guard = self
            .reader_state
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("reader state mutex poisoned".to_string()))?;

        loop {
            if self.killed.load(Ordering::Acquire) || guard.closed {
                return Ok(0);
            }
            if self.interrupt.is_interrupted() {
                return Err(Win32Errno::Eintr.to_vlc_error());
            }
            if !guard.queue.is_empty() {
                let count = buf.len().min(guard.queue.len());
                for slot in &mut buf[..count] {
                    *slot = guard.queue.pop_front().unwrap_or(0);
                }
                self.reader_state.cv.notify_all();
                return Ok(count);
            }
            if guard.eof {
                return Ok(0);
            }
            if let Some(ref err) = guard.error {
                return Err(err.clone());
            }

            match deadline {
                None => {
                    guard = self
                        .reader_state
                        .cv
                        .wait(guard)
                        .map_err(|_| VlcError::Generic("reader state mutex poisoned".to_string()))?;
                }
                Some(dl) => {
                    let now = Instant::now();
                    if now >= dl {
                        return Err(VlcError::Timeout);
                    }
                    let (next_guard, wait_res) = self
                        .reader_state
                        .cv
                        .wait_timeout(guard, dl - now)
                        .map_err(|_| VlcError::Generic("reader state mutex poisoned".to_string()))?;
                    guard = next_guard;
                    if wait_res.timed_out()
                        && guard.queue.is_empty()
                        && !guard.eof
                        && guard.error.is_none()
                        && !guard.closed
                        && !self.killed.load(Ordering::Acquire)
                        && !self.interrupt.is_interrupted()
                    {
                        return Err(VlcError::Timeout);
                    }
                }
            }
        }
    }

    /// Writes up to `buf.len()` bytes to the process's stdin within `timeout_ms`,
    /// matching `vlc_process_fd_Write`.
    ///
    /// Fails with broken pipe (`EPIPE`) if [`VlcProcess::kill`] has been called.
    pub fn fd_write(&self, buf: &[u8], timeout_ms: VlcTick) -> VlcResult<usize> {
        if self.killed.load(Ordering::Acquire) {
            return Err(Win32Errno::Epipe.to_vlc_error());
        }
        if buf.is_empty() {
            return Ok(0);
        }
        if self.interrupt.is_interrupted() {
            return Err(Win32Errno::Eintr.to_vlc_error());
        }

        let deadline = if timeout_ms < 0 {
            None
        } else {
            Some(Instant::now() + Duration::from_millis(timeout_ms as u64))
        };

        let mut guard = self
            .writer_state
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("writer state mutex poisoned".to_string()))?;

        loop {
            if self.killed.load(Ordering::Acquire) || guard.closed {
                return Err(Win32Errno::Epipe.to_vlc_error());
            }
            if self.interrupt.is_interrupted() {
                return Err(Win32Errno::Eintr.to_vlc_error());
            }
            if let Some(ref err) = guard.error {
                return Err(err.clone());
            }
            if guard.queue.len() < PIPE_BUFFER_CAPACITY {
                let avail = PIPE_BUFFER_CAPACITY - guard.queue.len();
                let count = buf.len().min(avail);
                guard.queue.extend(&buf[..count]);
                self.writer_state.cv.notify_all();
                return Ok(count);
            }

            match deadline {
                None => {
                    guard = self
                        .writer_state
                        .cv
                        .wait(guard)
                        .map_err(|_| VlcError::Generic("writer state mutex poisoned".to_string()))?;
                }
                Some(dl) => {
                    let now = Instant::now();
                    if now >= dl {
                        return Err(VlcError::Timeout);
                    }
                    let (next_guard, wait_res) = self
                        .writer_state
                        .cv
                        .wait_timeout(guard, dl - now)
                        .map_err(|_| VlcError::Generic("writer state mutex poisoned".to_string()))?;
                    guard = next_guard;
                    if wait_res.timed_out()
                        && guard.queue.len() >= PIPE_BUFFER_CAPACITY
                        && guard.error.is_none()
                        && !guard.closed
                        && !self.killed.load(Ordering::Acquire)
                        && !self.interrupt.is_interrupted()
                    {
                        return Err(VlcError::Timeout);
                    }
                }
            }
        }
    }
}

impl Drop for VlcProcess {
    fn drop(&mut self) {
        self.reader_state.close();
        self.writer_state.close();
    }
}

/// C-API compatible wrapper for [`VlcProcess::spawn`] (`vlc_process_Spawn`).
pub fn vlc_process_spawn(path: &str, argv: &[&str]) -> VlcResult<VlcProcess> {
    VlcProcess::spawn(path, argv)
}

/// C-API compatible wrapper for [`VlcProcess::kill`] (`vlc_process_Kill`).
pub fn vlc_process_kill(process: &VlcProcess) {
    process.kill();
}

/// C-API compatible wrapper for [`VlcProcess::terminate`] (`vlc_process_Terminate`).
pub fn vlc_process_terminate(process: VlcProcess, kill_process: bool) -> VlcResult<i32> {
    process.terminate(kill_process)
}

/// C-API compatible wrapper for [`VlcProcess::fd_read`] (`vlc_process_fd_Read`).
pub fn vlc_process_fd_read(
    process: &VlcProcess,
    buf: &mut [u8],
    timeout_ms: VlcTick,
) -> VlcResult<usize> {
    process.fd_read(buf, timeout_ms)
}

/// C-API compatible wrapper for [`VlcProcess::fd_write`] (`vlc_process_fd_Write`).
pub fn vlc_process_fd_write(
    process: &VlcProcess,
    buf: &[u8],
    timeout_ms: VlcTick,
) -> VlcResult<usize> {
    process.fd_write(buf, timeout_ms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    struct MockOverlapped {
        dup_ok: bool,
        wait_status: u32,
        nonblocking_result: OverlappedResult,
        blocking_result: OverlappedResult,
        cancelled: bool,
        handle_closed: bool,
    }

    impl OverlappedChannel for MockOverlapped {
        fn duplicate_thread_handle(&mut self) -> bool {
            self.dup_ok
        }

        fn close_thread_handle(&mut self) {
            self.handle_closed = true;
        }

        fn wait_event(&mut self, _timeout_ms: VlcTick) -> u32 {
            self.wait_status
        }

        fn get_overlapped_result(&mut self, wait: bool) -> OverlappedResult {
            if wait {
                self.blocking_result
            } else {
                self.nonblocking_result
            }
        }

        fn cancel_io(&mut self) {
            self.cancelled = true;
        }
    }

    struct InMemPipe {
        queue: VecDeque<u8>,
        closed: bool,
    }

    struct PipeReaderEnd(Arc<(Mutex<InMemPipe>, Condvar)>);
    struct PipeWriterEnd(Arc<(Mutex<InMemPipe>, Condvar)>);

    fn in_mem_pipe() -> (PipeWriterEnd, PipeReaderEnd) {
        let shared = Arc::new((
            Mutex::new(InMemPipe {
                queue: VecDeque::new(),
                closed: false,
            }),
            Condvar::new(),
        ));
        (PipeWriterEnd(Arc::clone(&shared)), PipeReaderEnd(shared))
    }

    impl Read for PipeReaderEnd {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let (lock, cv) = &*self.0;
            let mut guard = lock.lock().map_err(|_| io::Error::other("poisoned"))?;
            while guard.queue.is_empty() && !guard.closed {
                guard = cv.wait(guard).map_err(|_| io::Error::other("poisoned"))?;
            }
            if guard.queue.is_empty() && guard.closed {
                return Ok(0);
            }
            let n = buf.len().min(guard.queue.len());
            for slot in &mut buf[..n] {
                *slot = guard.queue.pop_front().unwrap_or(0);
            }
            Ok(n)
        }
    }

    impl Write for PipeWriterEnd {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            let (lock, cv) = &*self.0;
            let mut guard = lock.lock().map_err(|_| io::Error::other("poisoned"))?;
            if guard.closed {
                return Err(io::Error::from(ErrorKind::BrokenPipe));
            }
            guard.queue.extend(buf);
            cv.notify_all();
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Drop for PipeWriterEnd {
        fn drop(&mut self) {
            let (lock, cv) = &*self.0;
            if let Ok(mut guard) = lock.lock() {
                guard.closed = true;
            }
            cv.notify_all();
        }
    }

    #[test]
    fn test_windows_map_io_result_parity() {
        let mut bytes = 42;
        assert_eq!(
            windows_map_io_result(ERROR_BROKEN_PIPE, &mut bytes, true, Win32Errno::Einval),
            Win32Errno::Success
        );
        assert_eq!(bytes, 0);

        bytes = 7;
        assert_eq!(
            windows_map_io_result(ERROR_HANDLE_EOF, &mut bytes, true, Win32Errno::Einval),
            Win32Errno::Success
        );
        assert_eq!(bytes, 0);

        assert_eq!(
            windows_map_io_result(ERROR_PIPE_NOT_CONNECTED, &mut bytes, false, Win32Errno::Einval),
            Win32Errno::Epipe
        );
        assert_eq!(
            windows_map_io_result(ERROR_NO_DATA, &mut bytes, false, Win32Errno::Einval),
            Win32Errno::Epipe
        );
        assert_eq!(
            windows_map_io_result(ERROR_NO_DATA, &mut bytes, true, Win32Errno::Einval),
            Win32Errno::Einval
        );
    }

    #[test]
    fn test_windows_poll_and_cancel_state_machine() {
        let token = InterruptToken::new();
        let mut bytes = 0;

        // 1. Successful completion on WAIT_OBJECT_0.
        let mut ok_ch = MockOverlapped {
            dup_ok: true,
            wait_status: WAIT_OBJECT_0,
            nonblocking_result: OverlappedResult::Completed(128),
            blocking_result: OverlappedResult::Completed(128),
            cancelled: false,
            handle_closed: false,
        };
        assert_eq!(
            windows_poll(&mut ok_ch, &token, &mut bytes, 256, true, 50),
            Win32Errno::Success
        );
        assert_eq!(bytes, 128);
        assert!(!ok_ch.cancelled);
        assert!(ok_ch.handle_closed);

        // 2. Timeout with partial aborted transfer (0 < bytes <= size) succeeds.
        let mut partial_ch = MockOverlapped {
            dup_ok: true,
            wait_status: WAIT_TIMEOUT,
            nonblocking_result: OverlappedResult::Completed(0),
            blocking_result: OverlappedResult::Failed {
                error: ERROR_OPERATION_ABORTED,
                bytes: 16,
            },
            cancelled: false,
            handle_closed: false,
        };
        assert_eq!(
            windows_poll(&mut partial_ch, &token, &mut bytes, 64, true, 10),
            Win32Errno::Success
        );
        assert_eq!(bytes, 16);
        assert!(partial_ch.cancelled);

        // 3. Timeout with 0 bytes yields ETIMEDOUT.
        let mut timeout_ch = MockOverlapped {
            dup_ok: true,
            wait_status: WAIT_TIMEOUT,
            nonblocking_result: OverlappedResult::Completed(0),
            blocking_result: OverlappedResult::Failed {
                error: ERROR_OPERATION_ABORTED,
                bytes: 0,
            },
            cancelled: false,
            handle_closed: false,
        };
        assert_eq!(
            windows_poll(&mut timeout_ch, &token, &mut bytes, 64, false, 10),
            Win32Errno::Etimedout
        );
        assert_eq!(bytes, 0);

        // 4. DuplicateHandle failure yields ENOMEM after cancelling I/O.
        let mut dup_fail_ch = MockOverlapped {
            dup_ok: false,
            wait_status: WAIT_OBJECT_0,
            nonblocking_result: OverlappedResult::Completed(0),
            blocking_result: OverlappedResult::Failed {
                error: ERROR_OPERATION_ABORTED,
                bytes: 0,
            },
            cancelled: false,
            handle_closed: false,
        };
        assert_eq!(
            windows_poll(&mut dup_fail_ch, &token, &mut bytes, 64, true, 10),
            Win32Errno::Enomem
        );
        assert!(dup_fail_ch.cancelled);

        // 5. Interrupted wait yields EINTR.
        token.interrupt();
        let mut intr_ch = MockOverlapped {
            dup_ok: true,
            wait_status: WAIT_OBJECT_0,
            nonblocking_result: OverlappedResult::Completed(0),
            blocking_result: OverlappedResult::Failed {
                error: ERROR_OPERATION_ABORTED,
                bytes: 0,
            },
            cancelled: false,
            handle_closed: false,
        };
        assert_eq!(
            windows_poll(&mut intr_ch, &token, &mut bytes, 64, true, 10),
            Win32Errno::Eintr
        );
        assert!(intr_ch.cancelled);
    }

    #[test]
    fn test_vlc_process_io_kill_and_timeout() {
        let (stdin_tx, _stdin_rx) = in_mem_pipe();
        let (mut stdout_tx, stdout_rx) = in_mem_pipe();

        let proc_handle = VlcProcess::from_io(1234, Box::new(stdout_rx), Box::new(stdin_tx));
        assert_eq!(proc_handle.pid(), 1234);
        assert!(!proc_handle.is_killed());

        // Non-blocking read on empty stdout times out immediately.
        let mut read_buf = [0u8; 32];
        assert_eq!(
            vlc_process_fd_read(&proc_handle, &mut read_buf, 0),
            Err(VlcError::Timeout)
        );

        // Write to stdout pipe and read through VlcProcess.
        stdout_tx.write_all(b"vlc-ping").unwrap();
        let n = vlc_process_fd_read(&proc_handle, &mut read_buf, 200).unwrap();
        assert_eq!(&read_buf[..n], b"vlc-ping");

        // Write to stdin through VlcProcess.
        let written = vlc_process_fd_write(&proc_handle, b"cmd", 50).unwrap();
        assert_eq!(written, 3);

        // Kill closes channels: read returns 0 (EOF), write returns EPIPE Io error.
        vlc_process_kill(&proc_handle);
        assert!(proc_handle.is_killed());
        assert_eq!(vlc_process_fd_read(&proc_handle, &mut read_buf, 50), Ok(0));
        assert!(matches!(
            vlc_process_fd_write(&proc_handle, b"after-kill", 50),
            Err(VlcError::Io(_))
        ));

        drop(stdout_tx);
        let status = vlc_process_terminate(proc_handle, true).unwrap();
        assert_eq!(status, 0);
    }

    #[test]
    fn test_vlc_process_spawn_validation() {
        assert_eq!(
            vlc_process_spawn("", &[]).err(),
            Some(VlcError::InvalidArg(
                "process path must not be empty".to_string()
            ))
        );

        let missing = vlc_process_spawn("definitely_nonexistent_vlc_helper_binary_xyz", &[]);
        assert!(missing.is_err());
    }
}
