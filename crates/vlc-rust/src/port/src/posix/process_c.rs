// SPDX-License-Identifier: LGPL-2.1-or-later
//! Pure-Rust port of `videolan/vlc` `src/posix/process.c` (and `include/vlc_process.h`).
//!
//! Copyright © 2025 Videolabs, VideoLAN and VLC authors
//! Upstream author: Gabriel Lafond Thenaille <gabriel@videolabs.io>
//!
//! Implements managed child-process spawning with redirected standard input/output,
//! timed I/O (`vlc_process_fd_Read` / `vlc_process_fd_Write`), non-blocking abort/kill
//! (`vlc_process_Kill`), and clean termination/reaping (`vlc_process_Terminate`).

use std::collections::VecDeque;
use std::io::{ErrorKind, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Compile-time capability flag matching `HAVE_VLC_PROCESS_SPAWN == 1` in `src/posix/process.c`.
pub const HAVE_VLC_PROCESS_SPAWN: i32 = 1;

/// Sentinel invalid file descriptor (`-1`), matching `process->fd = -1`.
pub const VLC_PROCESS_INVALID_FD: i32 = -1;

/// Sentinel invalid process ID (`0`), matching `process->pid = 0`.
pub const VLC_PROCESS_INVALID_PID: u32 = 0;

/// Socket/pipe shutdown mode (`SHUT_RDWR`).
pub const VLC_PROCESS_SHUT_RDWR: i32 = 2;

/// Poll event mask: data ready to read (`POLLIN`).
pub const VLC_PROCESS_POLLIN: u16 = 0x0001;

/// Poll event mask: ready to write (`POLLOUT`).
pub const VLC_PROCESS_POLLOUT: u16 = 0x0004;

/// Poll event mask: error condition (`POLLERR`).
pub const VLC_PROCESS_POLLERR: u16 = 0x0008;

/// Poll event mask: hang-up (`POLLHUP`).
pub const VLC_PROCESS_POLLHUP: u16 = 0x0010;

/// Bounded buffer size (64 KiB) for the in-process stdin write queue.
const WRITE_BUFFER_CAP: usize = 64 * 1024;

/// Read chunk size (8 KiB) for the background stdout reader pump.
const READ_CHUNK_SIZE: usize = 8 * 1024;

/// Synthetic monotonically increasing descriptor allocator (never returns `-1`).
static NEXT_SYNTHETIC_FD: AtomicI32 = AtomicI32::new(3);

fn allocate_synthetic_fd() -> i32 {
    loop {
        let current = NEXT_SYNTHETIC_FD.load(Ordering::Relaxed);
        let next = if current >= i32::MAX - 1 { 3 } else { current + 1 };
        if NEXT_SYNTHETIC_FD
            .compare_exchange_weak(current, next, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
        {
            return current;
        }
    }
}

fn lock_unpoison<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn wait_unpoison<'a, T>(cv: &Condvar, guard: MutexGuard<'a, T>) -> MutexGuard<'a, T> {
    cv.wait(guard).unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn wait_timeout_unpoison<'a, T>(
    cv: &Condvar,
    guard: MutexGuard<'a, T>,
    dur: Duration,
) -> (MutexGuard<'a, T>, bool) {
    match cv.wait_timeout(guard, dur) {
        Ok((g, res)) => (g, res.timed_out()),
        Err(poisoned) => {
            let (g, res) = poisoned.into_inner();
            (g, res.timed_out())
        }
    }
}

/// Timeout classification matching POSIX `poll(..., timeout_ms)` / `vlc_poll_i11e`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PollTimeout {
    /// `timeout_ms < 0`: wait indefinitely until I/O readiness or shutdown.
    Infinite,
    /// `timeout_ms == 0`: return immediately if not already ready.
    Immediate,
    /// `timeout_ms > 0`: wait up to the specified duration.
    Millis(u64),
}

impl PollTimeout {
    /// Converts a `VlcTick` millisecond timeout (`vlc_tick_t timeout_ms`) to `PollTimeout`.
    pub const fn from_vlc_tick_ms(timeout_ms: VlcTick) -> Self {
        if timeout_ms < 0 {
            Self::Infinite
        } else if timeout_ms == 0 {
            Self::Immediate
        } else {
            Self::Millis(timeout_ms as u64)
        }
    }
}

/// Pure-Rust representation of POSIX `struct pollfd`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PollFd {
    pub fd: i32,
    pub events: u16,
    pub revents: u16,
}

impl PollFd {
    pub const fn new(fd: i32, events: u16) -> Self {
        Self {
            fd,
            events,
            revents: 0,
        }
    }
}

#[derive(Debug, Default)]
struct ReadQueue {
    buf: VecDeque<u8>,
    eof: bool,
    err: Option<String>,
    shutdown: bool,
}

#[derive(Debug, Default)]
struct WriteQueue {
    buf: VecDeque<u8>,
    closed: bool,
    err: Option<String>,
    shutdown: bool,
}

/// Shared communication channel backing `VlcProcess` I/O and shutdown signalling.
///
/// Supports one concurrent reader and one concurrent writer, plus concurrent `shutdown()`
/// from `vlc_process_Kill` without deadlocks.
#[derive(Debug, Default)]
pub struct ProcessIoState {
    read_lock: Mutex<ReadQueue>,
    read_cv: Condvar,
    write_lock: Mutex<WriteQueue>,
    write_cv: Condvar,
}

impl ProcessIoState {
    /// Creates an empty, open `ProcessIoState` pair.
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Signals `SHUT_RDWR`, unblocking all in-flight and future reads (EOS) and writes (`EPIPE`).
    pub fn shutdown(&self) {
        {
            let mut rq = lock_unpoison(&self.read_lock);
            rq.shutdown = true;
            self.read_cv.notify_all();
        }
        {
            let mut wq = lock_unpoison(&self.write_lock);
            wq.shutdown = true;
            self.write_cv.notify_all();
        }
    }

    /// Returns whether `shutdown()` has been requested.
    pub fn is_shutdown(&self) -> bool {
        lock_unpoison(&self.read_lock).shutdown && lock_unpoison(&self.write_lock).shutdown
    }

    /// Appends bytes into the readable stdout queue (used by the reader pump or tests).
    pub fn push_readable(&self, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        let mut rq = lock_unpoison(&self.read_lock);
        if !rq.shutdown {
            rq.buf.extend(data);
            self.read_cv.notify_all();
        }
    }

    /// Marks the readable stdout stream as having reached EOF.
    pub fn mark_read_eof(&self) {
        let mut rq = lock_unpoison(&self.read_lock);
        rq.eof = true;
        self.read_cv.notify_all();
    }

    /// Marks the readable stdout stream as failed with an I/O error and EOF.
    pub fn mark_read_error(&self, msg: String) {
        let mut rq = lock_unpoison(&self.read_lock);
        rq.err = Some(msg);
        rq.eof = true;
        self.read_cv.notify_all();
    }

    /// Drains currently buffered bytes from the writable stdin queue (used in tests/pumps).
    pub fn drain_written(&self) -> Vec<u8> {
        let mut wq = lock_unpoison(&self.write_lock);
        let out: Vec<u8> = wq.buf.drain(..).collect();
        self.write_cv.notify_all();
        out
    }

    /// Marks the writable stdin pipe as closed (`EPIPE`).
    pub fn mark_write_closed(&self, err: Option<String>) {
        let mut wq = lock_unpoison(&self.write_lock);
        wq.closed = true;
        if err.is_some() {
            wq.err = err;
        }
        self.write_cv.notify_all();
    }

    /// Reads up to `out.len()` bytes from the process output channel with `timeout_ms`.
    pub fn read(&self, out: &mut [u8], timeout_ms: VlcTick) -> VlcResult<usize> {
        let mut rq = lock_unpoison(&self.read_lock);

        if rq.shutdown {
            return Ok(0);
        }
        if out.is_empty() {
            return Ok(0);
        }

        let timeout = PollTimeout::from_vlc_tick_ms(timeout_ms);
        match timeout {
            PollTimeout::Immediate => {
                if rq.buf.is_empty() && !rq.eof && !rq.shutdown {
                    return Err(VlcError::Timeout);
                }
            }
            PollTimeout::Infinite => {
                while rq.buf.is_empty() && !rq.eof && !rq.shutdown {
                    rq = wait_unpoison(&self.read_cv, rq);
                }
            }
            PollTimeout::Millis(ms) => {
                let deadline = Instant::now() + Duration::from_millis(ms);
                while rq.buf.is_empty() && !rq.eof && !rq.shutdown {
                    let now = Instant::now();
                    if now >= deadline {
                        return Err(VlcError::Timeout);
                    }
                    let (guard, timed_out) =
                        wait_timeout_unpoison(&self.read_cv, rq, deadline - now);
                    rq = guard;
                    if timed_out && rq.buf.is_empty() && !rq.eof && !rq.shutdown {
                        return Err(VlcError::Timeout);
                    }
                }
            }
        }

        if rq.shutdown {
            return Ok(0);
        }
        if !rq.buf.is_empty() {
            let to_copy = out.len().min(rq.buf.len());
            for slot in out.iter_mut().take(to_copy) {
                if let Some(byte) = rq.buf.pop_front() {
                    *slot = byte;
                }
            }
            return Ok(to_copy);
        }
        if let Some(ref err) = rq.err {
            return Err(VlcError::Io(err.clone()));
        }
        Ok(0)
    }

    /// Writes up to `data.len()` bytes into the process input channel with `timeout_ms`.
    pub fn write(&self, data: &[u8], timeout_ms: VlcTick) -> VlcResult<usize> {
        let mut wq = lock_unpoison(&self.write_lock);

        if wq.shutdown || wq.closed {
            return Err(VlcError::Io(
                wq.err
                    .clone()
                    .unwrap_or_else(|| "broken pipe (EPIPE)".to_owned()),
            ));
        }
        if data.is_empty() {
            return Ok(0);
        }

        let timeout = PollTimeout::from_vlc_tick_ms(timeout_ms);
        match timeout {
            PollTimeout::Immediate => {
                if wq.buf.len() >= WRITE_BUFFER_CAP && !wq.shutdown && !wq.closed {
                    return Err(VlcError::Timeout);
                }
            }
            PollTimeout::Infinite => {
                while wq.buf.len() >= WRITE_BUFFER_CAP && !wq.shutdown && !wq.closed {
                    wq = wait_unpoison(&self.write_cv, wq);
                }
            }
            PollTimeout::Millis(ms) => {
                let deadline = Instant::now() + Duration::from_millis(ms);
                while wq.buf.len() >= WRITE_BUFFER_CAP && !wq.shutdown && !wq.closed {
                    let now = Instant::now();
                    if now >= deadline {
                        return Err(VlcError::Timeout);
                    }
                    let (guard, timed_out) =
                        wait_timeout_unpoison(&self.write_cv, wq, deadline - now);
                    wq = guard;
                    if timed_out && wq.buf.len() >= WRITE_BUFFER_CAP && !wq.shutdown && !wq.closed {
                        return Err(VlcError::Timeout);
                    }
                }
            }
        }

        if wq.shutdown || wq.closed {
            return Err(VlcError::Io(
                wq.err
                    .clone()
                    .unwrap_or_else(|| "broken pipe (EPIPE)".to_owned()),
            ));
        }

        let avail = WRITE_BUFFER_CAP.saturating_sub(wq.buf.len());
        let to_write = data.len().min(avail);
        wq.buf.extend(&data[..to_write]);
        self.write_cv.notify_all();
        Ok(to_write)
    }
}

/// Validates and builds the `argv` array (`[path, argv[0], ..., argv[argc - 1]]`)
/// matching `src/posix/process.c`.
pub fn build_process_argv(path: &str, argv: &[&str]) -> VlcResult<Vec<String>> {
    if path.is_empty() {
        return Err(VlcError::InvalidArg(
            "vlc_process_Spawn: path must not be empty".to_owned(),
        ));
    }
    let mut args = Vec::with_capacity(argv.len() + 1);
    args.push(path.to_owned());
    for &arg in argv {
        args.push(arg.to_owned());
    }
    Ok(args)
}

fn spawn_stdout_reader(mut stdout: ChildStdout, io: Arc<ProcessIoState>) -> JoinHandle<()> {
    thread::spawn(move || {
        let mut buf = [0u8; READ_CHUNK_SIZE];
        loop {
            match stdout.read(&mut buf) {
                Ok(0) => {
                    io.mark_read_eof();
                    break;
                }
                Ok(n) => {
                    io.push_readable(&buf[..n]);
                    if lock_unpoison(&io.read_lock).shutdown {
                        break;
                    }
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => {
                    io.mark_read_error(e.to_string());
                    break;
                }
            }
        }
    })
}

fn spawn_stdin_writer(mut stdin: ChildStdin, io: Arc<ProcessIoState>) -> JoinHandle<()> {
    thread::spawn(move || {
        loop {
            let chunk: Vec<u8> = {
                let mut wq = lock_unpoison(&io.write_lock);
                while wq.buf.is_empty() && !wq.shutdown && !wq.closed {
                    wq = wait_unpoison(&io.write_cv, wq);
                }
                if wq.shutdown || (wq.closed && wq.buf.is_empty()) {
                    drop(stdin);
                    return;
                }
                let data: Vec<u8> = wq.buf.drain(..).collect();
                io.write_cv.notify_all();
                data
            };

            let mut offset = 0usize;
            while offset < chunk.len() {
                match stdin.write(&chunk[offset..]) {
                    Ok(0) => {
                        io.mark_write_closed(Some("broken pipe (EPIPE)".to_owned()));
                        drop(stdin);
                        return;
                    }
                    Ok(n) => offset += n,
                    Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                    Err(e) => {
                        io.mark_write_closed(Some(e.to_string()));
                        drop(stdin);
                        return;
                    }
                }
            }

            if let Err(e) = stdin.flush() {
                if e.kind() != ErrorKind::Interrupted {
                    io.mark_write_closed(Some(e.to_string()));
                    drop(stdin);
                    return;
                }
            }
        }
    })
}

/// Managed child process (`struct vlc_process`).
#[derive(Debug)]
pub struct VlcProcess {
    /// Pid of the linked process (`pid_t pid`).
    pid: AtomicU32,
    /// File descriptor / handle of the communication channel (`int fd`).
    fd: AtomicI32,
    /// Underlying OS child process handle (`None` for in-memory test channels or after terminate).
    child: Mutex<Option<Child>>,
    /// Shared I/O state for timed reads, timed writes, and kill/shutdown signalling.
    io: Arc<ProcessIoState>,
    /// Background pipe pump threads `(reader, writer)`.
    io_threads: Mutex<(Option<JoinHandle<()>>, Option<JoinHandle<()>>)>,
}

/// C-style alias matching `struct vlc_process`.
pub type vlc_process = VlcProcess;

impl VlcProcess {
    /// Spawns a new child process at `path` with `argv` and redirected stdin/stdout.
    pub fn spawn(path: &str, argv: &[&str]) -> VlcResult<Self> {
        let full_args = build_process_argv(path, argv)?;

        let mut cmd = Command::new(&full_args[0]);
        if full_args.len() > 1 {
            cmd.args(&full_args[1..]);
        }
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());

        let mut child = cmd.spawn().map_err(|e| match e.kind() {
            ErrorKind::NotFound => VlcError::NotFound(format!("{path}: {e}")),
            _ => VlcError::Io(format!("spawn {path}: {e}")),
        })?;

        let pid = child.id();
        let stdout = child.stdout.take().ok_or_else(|| {
            let _ = child.kill();
            let _ = child.wait();
            VlcError::Generic("failed to capture child stdout".to_owned())
        })?;
        let stdin = child.stdin.take().ok_or_else(|| {
            let _ = child.kill();
            let _ = child.wait();
            VlcError::Generic("failed to capture child stdin".to_owned())
        })?;

        let io = ProcessIoState::new();
        let reader = spawn_stdout_reader(stdout, Arc::clone(&io));
        let writer = spawn_stdin_writer(stdin, Arc::clone(&io));
        let fd = allocate_synthetic_fd();

        Ok(Self {
            pid: AtomicU32::new(pid),
            fd: AtomicI32::new(fd),
            child: Mutex::new(Some(child)),
            io,
            io_threads: Mutex::new((Some(reader), Some(writer))),
        })
    }

    /// Creates a `VlcProcess` backed by an in-memory `ProcessIoState` (useful for tests/loopback).
    pub fn from_in_memory(pid: u32) -> (Self, Arc<ProcessIoState>) {
        let io = ProcessIoState::new();
        let fd = allocate_synthetic_fd();
        let proc = Self {
            pid: AtomicU32::new(pid),
            fd: AtomicI32::new(fd),
            child: Mutex::new(None),
            io: Arc::clone(&io),
            io_threads: Mutex::new((None, None)),
        };
        (proc, io)
    }

    /// Returns the process ID (`0` once terminated).
    pub fn pid(&self) -> u32 {
        self.pid.load(Ordering::Acquire)
    }

    /// Returns the communication descriptor (`-1` once closed).
    pub fn fd(&self) -> i32 {
        self.fd.load(Ordering::Acquire)
    }

    /// Returns `true` if the communication channel has been shut down.
    pub fn is_shutdown(&self) -> bool {
        self.io.is_shutdown()
    }

    /// Sends a termination signal to the child process and shuts down I/O.
    ///
    /// Idempotent; safe to call concurrently with `read()` or `write()`.
    pub fn kill(&self) {
        if let Some(ref mut child) = *lock_unpoison(&self.child) {
            let _ = child.kill();
        }
        self.io.shutdown();
    }

    /// Reads up to `buf.len()` bytes from child stdout, waiting up to `timeout_ms` ms.
    pub fn read(&self, buf: &mut [u8], timeout_ms: VlcTick) -> VlcResult<usize> {
        if self.fd.load(Ordering::Acquire) == VLC_PROCESS_INVALID_FD {
            return Err(VlcError::InvalidArg("process fd is closed".to_owned()));
        }
        self.io.read(buf, timeout_ms)
    }

    /// Writes up to `buf.len()` bytes to child stdin, waiting up to `timeout_ms` ms.
    pub fn write(&self, buf: &[u8], timeout_ms: VlcTick) -> VlcResult<usize> {
        if self.fd.load(Ordering::Acquire) == VLC_PROCESS_INVALID_FD {
            return Err(VlcError::InvalidArg("process fd is closed".to_owned()));
        }
        self.io.write(buf, timeout_ms)
    }

    fn terminate_inner(&self, kill_process: bool) -> i32 {
        if kill_process {
            self.kill();
        }

        self.io.shutdown();
        self.fd.store(VLC_PROCESS_INVALID_FD, Ordering::Release);

        let (reader, writer) = {
            let mut threads = lock_unpoison(&self.io_threads);
            (threads.0.take(), threads.1.take())
        };

        if let Some(w) = writer {
            let _ = w.join();
        }

        let status = match lock_unpoison(&self.child).take() {
            Some(mut child) => match child.wait() {
                Ok(exit_status) => exit_status.code().unwrap_or(-1),
                Err(_) => -1,
            },
            None => 0,
        };

        if let Some(r) = reader {
            let _ = r.join();
        }

        self.pid.store(VLC_PROCESS_INVALID_PID, Ordering::Release);
        status
    }

    /// Closes communication channels, optionally kills the child, waits for exit, and returns
    /// its exit status (or `-1` on error/signal termination).
    pub fn terminate(self, kill_process: bool) -> i32 {
        self.terminate_inner(kill_process)
    }
}

impl Drop for VlcProcess {
    fn drop(&mut self) {
        if self.fd.load(Ordering::Acquire) != VLC_PROCESS_INVALID_FD
            || lock_unpoison(&self.child).is_some()
        {
            let _ = self.terminate_inner(true);
        }
    }
}

/// Spawns a new `VlcProcess` (`vlc_process_Spawn`).
pub fn vlc_process_Spawn(path: &str, argv: &[&str]) -> VlcResult<Box<VlcProcess>> {
    VlcProcess::spawn(path, argv).map(Box::new)
}

/// Kills a `VlcProcess` and aborts any in-flight or future I/O (`vlc_process_Kill`).
pub fn vlc_process_Kill(process: &VlcProcess) {
    process.kill();
}

/// Stops a `VlcProcess`, closes its channels, and waits for exit (`vlc_process_Terminate`).
pub fn vlc_process_Terminate(process: Box<VlcProcess>, kill_process: bool) -> i32 {
    process.terminate(kill_process)
}

/// Reads up to `buf.len()` bytes from the process output with timeout (`vlc_process_fd_Read`).
pub fn vlc_process_fd_Read(
    process: &VlcProcess,
    buf: &mut [u8],
    timeout_ms: VlcTick,
) -> VlcResult<usize> {
    process.read(buf, timeout_ms)
}

/// Writes up to `buf.len()` bytes to the process input with timeout (`vlc_process_fd_Write`).
pub fn vlc_process_fd_Write(
    process: &VlcProcess,
    buf: &[u8],
    timeout_ms: VlcTick,
) -> VlcResult<usize> {
    process.write(buf, timeout_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_poll_timeout_conversions() {
        assert_eq!(HAVE_VLC_PROCESS_SPAWN, 1);
        assert_eq!(VLC_PROCESS_INVALID_FD, -1);
        assert_eq!(VLC_PROCESS_INVALID_PID, 0);
        assert_eq!(VLC_PROCESS_SHUT_RDWR, 2);
        assert_eq!(PollTimeout::from_vlc_tick_ms(-1), PollTimeout::Infinite);
        assert_eq!(PollTimeout::from_vlc_tick_ms(0), PollTimeout::Immediate);
        assert_eq!(
            PollTimeout::from_vlc_tick_ms(250),
            PollTimeout::Millis(250)
        );
    }

    #[test]
    fn build_argv_and_spawn_validation() {
        let err = build_process_argv("", &["--help"]).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let args = build_process_argv("/usr/bin/vlc", &["-I", "dummy"]).unwrap();
        assert_eq!(args, vec!["/usr/bin/vlc", "-I", "dummy"]);

        let missing = vlc_process_Spawn("__nonexistent_vlc_helper_binary_12345__", &[]);
        assert!(missing.is_err());
    }

    #[test]
    fn in_memory_read_write_and_timeout() {
        let (proc, io) = VlcProcess::from_in_memory(1234);
        assert_eq!(proc.pid(), 1234);
        assert!(proc.fd() >= 3);

        let mut buf = [0u8; 16];
        assert_eq!(
            vlc_process_fd_Read(&proc, &mut buf, 0),
            Err(VlcError::Timeout)
        );

        io.push_readable(b"hello");
        io.mark_read_eof();
        let n = vlc_process_fd_Read(&proc, &mut buf, 10).unwrap();
        assert_eq!(&buf[..n], b"hello");

        let eof_n = vlc_process_fd_Read(&proc, &mut buf, 10).unwrap();
        assert_eq!(eof_n, 0);

        let written = vlc_process_fd_Write(&proc, b"ping", 0).unwrap();
        assert_eq!(written, 4);
        assert_eq!(io.drain_written(), b"ping");

        // Fill write buffer to capacity and verify immediate timeout triggers.
        let full = vec![b'x'; WRITE_BUFFER_CAP];
        assert_eq!(
            vlc_process_fd_Write(&proc, &full, 0).unwrap(),
            WRITE_BUFFER_CAP
        );
        assert_eq!(
            vlc_process_fd_Write(&proc, b"overflow", 0),
            Err(VlcError::Timeout)
        );

        assert_eq!(vlc_process_Terminate(Box::new(proc), false), 0);
    }

    #[test]
    fn kill_aborts_io_and_is_idempotent() {
        let (proc, _io) = VlcProcess::from_in_memory(4242);
        assert!(!proc.is_shutdown());

        vlc_process_Kill(&proc);
        vlc_process_Kill(&proc);
        assert!(proc.is_shutdown());

        let mut buf = [0u8; 8];
        assert_eq!(vlc_process_fd_Read(&proc, &mut buf, 50).unwrap(), 0);
        assert!(matches!(
            vlc_process_fd_Write(&proc, b"data", 50),
            Err(VlcError::Io(_))
        ));

        assert_eq!(vlc_process_Terminate(Box::new(proc), true), 0);
    }
}
