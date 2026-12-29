//! Pure-Rust port of `videolan/vlc` `include/vlc_process.h`.
//!
//! Upstream provenance:
//! - File: `include/vlc_process.h`
//! - License: `LGPL-2.1-or-later`
//! - Copyright © 2025 Videolabs, VideoLAN and VLC authors
//! - Authors: Gabriel Lafond Thenaille <gabriel@videolabs.io>
//!
//! Provides cross-platform subprocess spawning with piped standard input/output,
//! timeout-bounded read/write I/O (`fd_read` / `fd_write`), non-blocking I/O
//! cancellation via [`VlcProcess::kill`], and cleanup via [`VlcProcess::terminate`].

use std::collections::VecDeque;
use std::ffi::OsStr;
use std::io::{self, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Internal capacity of the buffered pipe queues between the OS pipes and callers.
const PIPE_BUFFER_CAPACITY: usize = 64 * 1024;

/// Chunk size used by the internal reader/writer pump threads.
const PUMP_CHUNK_SIZE: usize = 8192;

#[derive(Debug, Default)]
struct ReadBufferState {
    buf: VecDeque<u8>,
    eof: bool,
    err: Option<String>,
    killed: bool,
    closed: bool,
}

#[derive(Debug)]
struct ReadShared {
    inner: Mutex<ReadBufferState>,
    cv: Condvar,
}

impl ReadShared {
    fn new() -> Self {
        Self {
            inner: Mutex::new(ReadBufferState::default()),
            cv: Condvar::new(),
        }
    }
}

#[derive(Debug, Default)]
struct WriteBufferState {
    buf: VecDeque<u8>,
    broken_pipe: bool,
    err: Option<String>,
    killed: bool,
    closed: bool,
}

#[derive(Debug)]
struct WriteShared {
    inner: Mutex<WriteBufferState>,
    cv: Condvar,
}

impl WriteShared {
    fn new() -> Self {
        Self {
            inner: Mutex::new(WriteBufferState::default()),
            cv: Condvar::new(),
        }
    }
}

/// Managed subprocess with redirected stdin/stdout and timeout-aware I/O
/// (`struct vlc_process`).
///
/// Mirrors the C `vlc_process` lifecycle:
/// - [`VlcProcess::spawn`] starts the child process with piped stdin and stdout.
/// - [`VlcProcess::fd_read`] and [`VlcProcess::fd_write`] may be called
///   concurrently from at most one reader thread and one writer thread.
/// - [`VlcProcess::kill`] signals termination and shuts down the I/O channels
///   so blocked reads return `Ok(0)` (EOF) and writes fail with a broken pipe.
/// - [`VlcProcess::terminate`] closes remaining handles, waits for the child to
///   exit, and returns its exit code.
#[derive(Debug)]
pub struct VlcProcess {
    pid: u32,
    child: Mutex<Option<Child>>,
    read_shared: Arc<ReadShared>,
    write_shared: Arc<WriteShared>,
    reader_thread: Mutex<Option<JoinHandle<()>>>,
    writer_thread: Mutex<Option<JoinHandle<()>>>,
    killed: AtomicBool,
    terminated: AtomicBool,
}

/// C-style type alias matching `struct vlc_process`.
pub type vlc_process = VlcProcess;

impl VlcProcess {
    /// Spawn a new process with input and output redirection (`vlc_process_Spawn`).
    ///
    /// Creates and starts a new `VlcProcess` for the specified executable `path`
    /// with the given `args`. Sets up pipes to allow writing to the process's
    /// standard input and reading from its standard output (stderr is inherited).
    pub fn spawn<S, I>(path: impl AsRef<OsStr>, args: I) -> VlcResult<Self>
    where
        S: AsRef<OsStr>,
        I: IntoIterator<Item = S>,
    {
        let path_ref = path.as_ref();
        if path_ref.is_empty() {
            return Err(VlcError::InvalidArg("process path cannot be empty".into()));
        }

        let mut cmd = Command::new(path_ref);
        cmd.args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());

        let mut child = cmd.spawn().map_err(map_spawn_error)?;
        let pid = child.id();

        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| VlcError::Io("failed to capture child stdout".into()))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| VlcError::Io("failed to capture child stdin".into()))?;

        let read_shared = Arc::new(ReadShared::new());
        let write_shared = Arc::new(WriteShared::new());

        let read_shared_bg = Arc::clone(&read_shared);
        let reader_handle = thread::Builder::new()
            .name(format!("vlc-proc-out-{pid}"))
            .spawn(move || stdout_pump(stdout, read_shared_bg))
            .map_err(|e| VlcError::Io(format!("failed to spawn stdout pump: {e}")))?;

        let write_shared_bg = Arc::clone(&write_shared);
        let writer_handle = thread::Builder::new()
            .name(format!("vlc-proc-in-{pid}"))
            .spawn(move || stdin_pump(stdin, write_shared_bg))
            .map_err(|e| VlcError::Io(format!("failed to spawn stdin pump: {e}")))?;

        Ok(Self {
            pid,
            child: Mutex::new(Some(child)),
            read_shared,
            write_shared,
            reader_thread: Mutex::new(Some(reader_handle)),
            writer_thread: Mutex::new(Some(writer_handle)),
            killed: AtomicBool::new(false),
            terminated: AtomicBool::new(false),
        })
    }

    /// Returns the operating-system process identifier assigned at spawn time.
    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// Returns `true` if [`VlcProcess::kill`] has been invoked on this process.
    pub fn is_killed(&self) -> bool {
        self.killed.load(Ordering::Acquire)
    }

    /// Kill the process and abort its I/O channels (`vlc_process_Kill`).
    ///
    /// Sends a termination signal to the child process and shuts down the
    /// internal communication channels so any in-flight or subsequent
    /// [`VlcProcess::fd_read`] reports end-of-stream (`Ok(0)`) and
    /// [`VlcProcess::fd_write`] fails with a broken pipe (`EPIPE`).
    ///
    /// This does not reap or finalize the process; [`VlcProcess::terminate`]
    /// must still be called (or `Drop` will perform cleanup). Safe to call
    /// multiple times.
    pub fn kill(&self) {
        self.killed.store(true, Ordering::Release);

        if let Ok(mut guard) = self.child.lock()
            && let Some(child) = guard.as_mut()
        {
            let _ = child.kill();
        }

        if let Ok(mut r) = self.read_shared.inner.lock() {
            r.killed = true;
            self.read_shared.cv.notify_all();
        }

        if let Ok(mut w) = self.write_shared.inner.lock() {
            w.killed = true;
            w.buf.clear();
            self.write_shared.cv.notify_all();
        }
    }

    /// Stop the process, close its I/O channels, and wait for its termination
    /// (`vlc_process_Terminate`).
    ///
    /// If `kill_process` is `true`, calls [`VlcProcess::kill`] before closing
    /// channels and waiting for exit. Returns the child's exit status code.
    pub fn terminate(&self, kill_process: bool) -> VlcResult<i32> {
        if self.terminated.swap(true, Ordering::AcqRel) {
            return Err(VlcError::InvalidArg(
                "vlc_process already terminated".into(),
            ));
        }
        self.terminate_inner(kill_process)
    }

    fn terminate_inner(&self, kill_process: bool) -> VlcResult<i32> {
        if kill_process {
            self.kill();
        }

        // Signal the writer pump to close stdin (flushing queued writes unless
        // already killed) and join it so the child observes EOF on stdin.
        {
            let mut w = self
                .write_shared
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("write lock poisoned".into()))?;
            w.closed = true;
            if w.killed {
                w.buf.clear();
            }
            self.write_shared.cv.notify_all();
        }
        if let Ok(mut wh) = self.writer_thread.lock()
            && let Some(handle) = wh.take()
        {
            let _ = handle.join();
        }

        let child_opt = self
            .child
            .lock()
            .map_err(|_| VlcError::Generic("child lock poisoned".into()))?
            .take();

        let status = match child_opt {
            Some(mut child) => child.wait().map_err(map_io_error)?,
            None => {
                return Err(VlcError::InvalidArg(
                    "child process handle already consumed".into(),
                ));
            }
        };

        // Mark reader closed and wait for the stdout pump to finish draining.
        {
            let mut r = self
                .read_shared
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("read lock poisoned".into()))?;
            r.closed = true;
            self.read_shared.cv.notify_all();
        }
        if !self.is_killed()
            && let Ok(mut rh) = self.reader_thread.lock()
            && let Some(handle) = rh.take()
        {
            let _ = handle.join();
        }

        Ok(exit_status_to_code(status))
    }

    /// Read data from the process's standard output with a timeout
    /// (`vlc_process_fd_Read`).
    ///
    /// Attempts to read up to `buf.len()` bytes into `buf`, waiting up to
    /// `timeout_ms` milliseconds for data to become available. A negative
    /// `timeout_ms` waits indefinitely; `0` checks without blocking.
    ///
    /// Returns `Ok(0)` on end-of-stream (or after [`VlcProcess::kill`]),
    /// `Err(VlcError::Timeout)` if the timeout expires, or `Err(VlcError::Io)`
    /// on I/O failure.
    pub fn fd_read(&self, buf: &mut [u8], timeout_ms: VlcTick) -> VlcResult<usize> {
        if self.is_killed() {
            return Ok(0);
        }
        if buf.is_empty() {
            return Ok(0);
        }

        let deadline = timeout_deadline(timeout_ms);
        let mut state = self
            .read_shared
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("read lock poisoned".into()))?;

        loop {
            if state.killed || state.closed {
                return Ok(0);
            }
            if !state.buf.is_empty() {
                let n = buf.len().min(state.buf.len());
                for slot in &mut buf[..n] {
                    *slot = state.buf.pop_front().unwrap_or(0);
                }
                self.read_shared.cv.notify_all();
                return Ok(n);
            }
            if state.eof {
                return Ok(0);
            }
            if let Some(ref err_msg) = state.err {
                return Err(VlcError::Io(err_msg.clone()));
            }

            if timeout_ms == 0 {
                return Err(VlcError::Timeout);
            }

            state = match deadline {
                None => self
                    .read_shared
                    .cv
                    .wait(state)
                    .map_err(|_| VlcError::Generic("read lock poisoned".into()))?,
                Some(dl) => {
                    let remaining = dl.saturating_duration_since(Instant::now());
                    if remaining.is_zero() {
                        return Err(VlcError::Timeout);
                    }
                    let (next_state, _) = self
                        .read_shared
                        .cv
                        .wait_timeout(state, remaining)
                        .map_err(|_| VlcError::Generic("read lock poisoned".into()))?;
                    next_state
                }
            };
        }
    }

    /// Write data to the process's standard input with a timeout
    /// (`vlc_process_fd_Write`).
    ///
    /// Attempts to write up to `buf.len()` bytes from `buf`, waiting up to
    /// `timeout_ms` milliseconds for buffer capacity. A negative `timeout_ms`
    /// waits indefinitely; `0` checks without blocking.
    ///
    /// Fails with `VlcError::Io` (`EPIPE` / broken pipe) after
    /// [`VlcProcess::kill`] or if the child closes its stdin.
    pub fn fd_write(&self, buf: &[u8], timeout_ms: VlcTick) -> VlcResult<usize> {
        if self.is_killed() {
            return Err(VlcError::Io("broken pipe (EPIPE)".into()));
        }

        let deadline = timeout_deadline(timeout_ms);
        let mut state = self
            .write_shared
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("write lock poisoned".into()))?;

        loop {
            if state.killed || state.closed || state.broken_pipe {
                return Err(VlcError::Io("broken pipe (EPIPE)".into()));
            }
            if let Some(ref err_msg) = state.err {
                return Err(VlcError::Io(err_msg.clone()));
            }
            if buf.is_empty() {
                return Ok(0);
            }

            let avail = PIPE_BUFFER_CAPACITY.saturating_sub(state.buf.len());
            if avail > 0 {
                let n = avail.min(buf.len());
                state.buf.extend(&buf[..n]);
                self.write_shared.cv.notify_all();
                return Ok(n);
            }

            if timeout_ms == 0 {
                return Err(VlcError::Timeout);
            }

            state = match deadline {
                None => self
                    .write_shared
                    .cv
                    .wait(state)
                    .map_err(|_| VlcError::Generic("write lock poisoned".into()))?,
                Some(dl) => {
                    let remaining = dl.saturating_duration_since(Instant::now());
                    if remaining.is_zero() {
                        return Err(VlcError::Timeout);
                    }
                    let (next_state, _) = self
                        .write_shared
                        .cv
                        .wait_timeout(state, remaining)
                        .map_err(|_| VlcError::Generic("write lock poisoned".into()))?;
                    next_state
                }
            };
        }
    }
}

impl Drop for VlcProcess {
    fn drop(&mut self) {
        if !self.terminated.swap(true, Ordering::AcqRel) {
            let _ = self.terminate_inner(true);
        }
    }
}

/// Spawn a new process with input and output redirection (`vlc_process_Spawn`).
pub fn vlc_process_Spawn<S: AsRef<OsStr>>(
    path: impl AsRef<OsStr>,
    args: &[S],
) -> VlcResult<VlcProcess> {
    VlcProcess::spawn(path, args)
}

/// Snake-case alias for [`vlc_process_Spawn`].
pub fn vlc_process_spawn<S: AsRef<OsStr>>(
    path: impl AsRef<OsStr>,
    args: &[S],
) -> VlcResult<VlcProcess> {
    VlcProcess::spawn(path, args)
}

/// Kill a process and abort its I/O (`vlc_process_Kill`).
pub fn vlc_process_Kill(process: &VlcProcess) {
    process.kill();
}

/// Snake-case alias for [`vlc_process_Kill`].
pub fn vlc_process_kill(process: &VlcProcess) {
    process.kill();
}

/// Stop a `VlcProcess` and wait for its termination (`vlc_process_Terminate`).
pub fn vlc_process_Terminate(process: &VlcProcess, kill_process: bool) -> VlcResult<i32> {
    process.terminate(kill_process)
}

/// Snake-case alias for [`vlc_process_Terminate`].
pub fn vlc_process_terminate(process: &VlcProcess, kill_process: bool) -> VlcResult<i32> {
    process.terminate(kill_process)
}

/// Read data from the process's standard output with a timeout (`vlc_process_fd_Read`).
pub fn vlc_process_fd_Read(
    process: &VlcProcess,
    buf: &mut [u8],
    timeout_ms: VlcTick,
) -> VlcResult<usize> {
    process.fd_read(buf, timeout_ms)
}

/// Snake-case alias for [`vlc_process_fd_Read`].
pub fn vlc_process_fd_read(
    process: &VlcProcess,
    buf: &mut [u8],
    timeout_ms: VlcTick,
) -> VlcResult<usize> {
    process.fd_read(buf, timeout_ms)
}

/// Write data to the process's standard input with a timeout (`vlc_process_fd_Write`).
pub fn vlc_process_fd_Write(
    process: &VlcProcess,
    buf: &[u8],
    timeout_ms: VlcTick,
) -> VlcResult<usize> {
    process.fd_write(buf, timeout_ms)
}

/// Snake-case alias for [`vlc_process_fd_Write`].
pub fn vlc_process_fd_write(
    process: &VlcProcess,
    buf: &[u8],
    timeout_ms: VlcTick,
) -> VlcResult<usize> {
    process.fd_write(buf, timeout_ms)
}

fn stdout_pump(mut stdout: ChildStdout, shared: Arc<ReadShared>) {
    let mut tmp = [0u8; PUMP_CHUNK_SIZE];
    loop {
        {
            let Ok(mut state) = shared.inner.lock() else {
                return;
            };
            while state.buf.len() >= PIPE_BUFFER_CAPACITY && !state.killed && !state.closed {
                let Ok(next) = shared.cv.wait(state) else {
                    return;
                };
                state = next;
            }
            if state.killed || state.closed {
                return;
            }
        }

        match stdout.read(&mut tmp) {
            Ok(0) => {
                if let Ok(mut state) = shared.inner.lock() {
                    state.eof = true;
                    shared.cv.notify_all();
                }
                return;
            }
            Ok(n) => {
                if let Ok(mut state) = shared.inner.lock() {
                    state.buf.extend(&tmp[..n]);
                    shared.cv.notify_all();
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => {
                if let Ok(mut state) = shared.inner.lock() {
                    state.eof = true;
                    shared.cv.notify_all();
                }
                return;
            }
            Err(e) => {
                if let Ok(mut state) = shared.inner.lock() {
                    state.err = Some(e.to_string());
                    shared.cv.notify_all();
                }
                return;
            }
        }
    }
}

fn stdin_pump(mut stdin: ChildStdin, shared: Arc<WriteShared>) {
    let mut chunk = [0u8; PUMP_CHUNK_SIZE];
    loop {
        let count = {
            let Ok(mut state) = shared.inner.lock() else {
                return;
            };
            while state.buf.is_empty() && !state.killed && !state.closed {
                let Ok(next) = shared.cv.wait(state) else {
                    return;
                };
                state = next;
            }
            if state.killed {
                state.buf.clear();
                return;
            }
            if state.buf.is_empty() && state.closed {
                return;
            }
            let n = state.buf.len().min(PUMP_CHUNK_SIZE);
            for slot in &mut chunk[..n] {
                *slot = state.buf.pop_front().unwrap_or(0);
            }
            shared.cv.notify_all();
            n
        };

        if let Err(e) = stdin.write_all(&chunk[..count]) {
            if let Ok(mut state) = shared.inner.lock() {
                if e.kind() == io::ErrorKind::BrokenPipe {
                    state.broken_pipe = true;
                } else {
                    state.err = Some(e.to_string());
                }
                shared.cv.notify_all();
            }
            return;
        }
    }
}

fn timeout_deadline(timeout_ms: VlcTick) -> Option<Instant> {
    if timeout_ms < 0 {
        None
    } else {
        Some(Instant::now() + Duration::from_millis(timeout_ms as u64))
    }
}

fn map_spawn_error(err: io::Error) -> VlcError {
    match err.kind() {
        io::ErrorKind::NotFound => VlcError::NotFound(err.to_string()),
        io::ErrorKind::InvalidInput => VlcError::InvalidArg(err.to_string()),
        _ => VlcError::Io(err.to_string()),
    }
}

fn map_io_error(err: io::Error) -> VlcError {
    VlcError::Io(err.to_string())
}

#[cfg(unix)]
fn exit_status_to_code(status: std::process::ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    status
        .code()
        .or_else(|| status.signal().map(|sig| 128 + sig))
        .unwrap_or(-1)
}

#[cfg(not(unix))]
fn exit_status_to_code(status: std::process::ExitStatus) -> i32 {
    status.code().unwrap_or(-1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn echo_hello_cmd() -> (&'static str, Vec<&'static str>) {
        #[cfg(windows)]
        {
            ("cmd", vec!["/C", "echo hello_vlc"])
        }
        #[cfg(not(windows))]
        {
            ("/bin/sh", vec!["-c", "echo hello_vlc"])
        }
    }

    fn line_echo_cmd() -> (&'static str, Vec<&'static str>) {
        #[cfg(windows)]
        {
            ("cmd", vec!["/V:ON", "/C", "set /p v=&echo !v!"])
        }
        #[cfg(not(windows))]
        {
            ("/bin/sh", vec!["-c", "read v && echo \"$v\""])
        }
    }

    fn sleep_cmd() -> (&'static str, Vec<&'static str>) {
        #[cfg(windows)]
        {
            // Single-process stdin-blocking command (avoids cmd.exe -> ping.exe orphan grandchild
            // that holds inherited stderr open for 9s after cmd.exe is killed).
            ("findstr", vec!["^"])
        }
        #[cfg(not(windows))]
        {
            ("sleep", vec!["10"])
        }
    }

    #[test]
    fn spawn_rejects_empty_and_missing_paths() {
        let empty = VlcProcess::spawn("", &[] as &[&str]);
        assert!(matches!(empty, Err(VlcError::InvalidArg(_))));

        let missing = vlc_process_Spawn(
            "nonexistent_vlc_process_binary_987654321",
            &[] as &[&str],
        );
        assert!(matches!(
            missing,
            Err(VlcError::NotFound(_)) | Err(VlcError::Io(_))
        ));
    }

    #[test]
    fn spawn_read_stdout_and_terminate_cleanly() {
        let (bin, args) = echo_hello_cmd();
        let proc = vlc_process_Spawn(bin, &args).expect("spawn echo");

        let mut collected = Vec::new();
        let mut buf = [0u8; 64];
        loop {
            let n = vlc_process_fd_Read(&proc, &mut buf, 5_000).expect("fd_read");
            if n == 0 {
                break;
            }
            collected.extend_from_slice(&buf[..n]);
        }

        let text = String::from_utf8_lossy(&collected);
        assert!(text.contains("hello_vlc"), "unexpected stdout: {text:?}");

        let code = vlc_process_Terminate(&proc, false).expect("terminate");
        assert_eq!(code, 0);

        let second = vlc_process_Terminate(&proc, false);
        assert!(matches!(second, Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn fd_write_and_fd_read_roundtrip() {
        let (bin, args) = line_echo_cmd();
        let proc = VlcProcess::spawn(bin, &args).expect("spawn line echo");

        let payload = b"mediastrike_ipc\n";
        let written = vlc_process_fd_Write(&proc, payload, 5_000).expect("fd_write");
        assert_eq!(written, payload.len());

        let mut collected = Vec::new();
        let mut buf = [0u8; 64];
        loop {
            let n = proc.fd_read(&mut buf, 5_000).expect("fd_read");
            if n == 0 {
                break;
            }
            collected.extend_from_slice(&buf[..n]);
        }

        let text = String::from_utf8_lossy(&collected);
        assert!(
            text.contains("mediastrike_ipc"),
            "expected echoed payload, got: {text:?}"
        );

        let code = proc.terminate(false).expect("terminate");
        assert_eq!(code, 0);
    }

    #[test]
    fn timeout_and_kill_unblocks_io() {
        let (bin, args) = sleep_cmd();
        let proc = Arc::new(VlcProcess::spawn(bin, &args).expect("spawn sleeper"));

        let mut buf = [0u8; 16];
        let timed_out = proc.fd_read(&mut buf, 25);
        assert_eq!(timed_out, Err(VlcError::Timeout));

        let reader_proc = Arc::clone(&proc);
        let reader = thread::spawn(move || {
            let mut rbuf = [0u8; 16];
            reader_proc.fd_read(&mut rbuf, 10_000)
        });

        thread::sleep(Duration::from_millis(20));
        vlc_process_Kill(&proc);
        vlc_process_Kill(&proc);
        assert!(proc.is_killed());

        let read_after_kill = reader.join().expect("join reader");
        assert_eq!(read_after_kill, Ok(0));

        let write_after_kill = proc.fd_write(b"data", 1_000);
        assert!(matches!(write_after_kill, Err(VlcError::Io(_))));

        let code = proc.terminate(false).expect("terminate after kill");
        assert_ne!(code, 0);
    }
}
