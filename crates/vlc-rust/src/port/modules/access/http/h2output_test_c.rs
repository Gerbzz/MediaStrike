//! Pure-Rust port of `videolan/vlc` `modules/access/http/h2output_test.c`.
//!
//! Upstream source: `modules/access/http/h2output_test.c`
//! Copyright (C) 2015 Rémi Denis-Courmont
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Self-contained test harness and HTTP/2 send queue implementation exercising
//! `vlc_h2_output_create`, `vlc_h2_output_send_prio`, `vlc_h2_output_send`,
//! `vlc_h2_output_destroy`, HTTP/2 client connection preface transmission,
//! priority vs. normal queue ordering, batched frame lists, and write failure
//! propagation.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::prelude::{VlcError, VlcResult};

/// Module name matching `const char vlc_module_name[] = "test_h2output";`.
pub const VLC_MODULE_NAME: &str = "test_h2output";

/// HTTP/2 client connection preface (`"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n"`).
pub const HTTP2_PREFACE: &[u8; 24] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

/// Maximum send queue depth in bytes (`VLC_H2_MAX_QUEUE = 1u << 24`, 16 MiB).
pub const VLC_H2_MAX_QUEUE: usize = 1 << 24;

/// Maximum single HTTP/2 frame payload size (`VLC_H2_MAX_MAX_FRAME`).
pub const VLC_H2_MAX_MAX_FRAME: usize = 16_777_215;

/// HTTP/2 DATA frame type (`VLC_H2_FRAME_DATA`).
const VLC_H2_FRAME_DATA: u8 = 0x00;

/// HTTP/2 END_STREAM flag.
const VLC_H2_FLAG_END_STREAM: u8 = 0x01;

/// Bounded wait duration for semaphore tests so assertions never deadlock.
const TEST_WAIT_TIMEOUT: Duration = Duration::from_millis(500);

/// Pure-Rust representation of `struct vlc_h2_frame` (9-byte header + payload).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct H2Frame {
    pub data: Vec<u8>,
}

impl H2Frame {
    /// Builds an HTTP/2 DATA frame (`vlc_h2_frame_data`).
    pub fn data(stream_id: u32, buf: &[u8], eos: bool) -> VlcResult<Self> {
        if (stream_id >> 31) != 0 {
            return Err(VlcError::InvalidArg(
                "HTTP/2 stream_id must fit in 31 bits".into(),
            ));
        }
        let length = buf.len();
        if length > VLC_H2_MAX_MAX_FRAME {
            return Err(VlcError::InvalidArg(
                "HTTP/2 frame payload exceeds maximum frame size".into(),
            ));
        }

        let mut data = Vec::with_capacity(9 + length);
        data.push(((length >> 16) & 0xff) as u8);
        data.push(((length >> 8) & 0xff) as u8);
        data.push((length & 0xff) as u8);
        data.push(VLC_H2_FRAME_DATA);
        data.push(if eos { VLC_H2_FLAG_END_STREAM } else { 0 });
        data.extend_from_slice(&stream_id.to_be_bytes());
        data.extend_from_slice(buf);

        Ok(Self { data })
    }

    /// Total serialized frame size in bytes (`vlc_h2_frame_size`).
    pub fn size(&self) -> usize {
        if self.data.len() < 9 {
            return self.data.len();
        }
        let payload_len =
            ((self.data[0] as usize) << 16) | ((self.data[1] as usize) << 8) | (self.data[2] as usize);
        9 + payload_len
    }
}

/// Counting semaphore mirroring `vlc_sem_t` (`vlc_sem_init`, `vlc_sem_post`, `vlc_sem_wait`).
#[derive(Debug)]
pub struct Semaphore {
    count: Mutex<usize>,
    cv: Condvar,
}

impl Semaphore {
    /// Creates a semaphore initialized to `initial` permits (`vlc_sem_init`).
    pub fn new(initial: usize) -> Self {
        Self {
            count: Mutex::new(initial),
            cv: Condvar::new(),
        }
    }

    /// Resets the permit count to `value` (mirrors re-calling `vlc_sem_init`).
    pub fn reset(&self, value: usize) {
        let mut guard = self.count.lock().unwrap_or_else(|e| e.into_inner());
        *guard = value;
    }

    /// Increments the semaphore and wakes one waiter (`vlc_sem_post`).
    pub fn post(&self) {
        let mut guard = self.count.lock().unwrap_or_else(|e| e.into_inner());
        *guard = guard.saturating_add(1);
        self.cv.notify_one();
    }

    /// Waits up to `timeout` for a permit, returning `Ok(())` when acquired.
    pub fn wait_timeout(&self, timeout: Duration) -> VlcResult<()> {
        let mut guard = self.count.lock().unwrap_or_else(|e| e.into_inner());
        let deadline = std::time::Instant::now() + timeout;
        while *guard == 0 {
            let now = std::time::Instant::now();
            if now >= deadline {
                return Err(VlcError::Timeout);
            }
            let (next_guard, wait_res) = self
                .cv
                .wait_timeout(guard, deadline.saturating_duration_since(now))
                .unwrap_or_else(|e| e.into_inner());
            guard = next_guard;
            if wait_res.timed_out() && *guard == 0 {
                return Err(VlcError::Timeout);
            }
        }
        *guard -= 1;
        Ok(())
    }

    /// Returns the current number of available permits.
    pub fn available(&self) -> usize {
        *self.count.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Transport abstraction mirroring `struct vlc_tls` / `struct vlc_tls_operations`.
pub trait TlsTransport: Send + Sync {
    /// Mirrors `vlc_tls_operations::get_fd` (`fd_callback`).
    fn get_fd(&self, events: &mut i16) -> i32;

    /// Mirrors `vlc_tls_operations::writev` (`send_callback`).
    fn writev(&self, buf: &[u8]) -> VlcResult<usize>;
}

/// Mutable state for the fake TLS transport from `h2output_test.c`.
#[derive(Debug)]
struct FakeTlsInner {
    counter: u8,
    send_failure: bool,
    expect_hello: bool,
}

/// Pure-Rust port of `fake_tls`, `fake_ops`, `fd_callback`, `send_callback`, and `rx`.
#[derive(Debug)]
pub struct FakeTls {
    inner: Mutex<FakeTlsInner>,
    rx: Semaphore,
}

impl Default for FakeTls {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeTls {
    /// Creates a new fake TLS test endpoint with default initial state:
    /// `counter = 0`, `send_failure = false`, `expect_hello = true`, `rx = 0`.
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(FakeTlsInner {
                counter: 0,
                send_failure: false,
                expect_hello: true,
            }),
            rx: Semaphore::new(0),
        }
    }

    /// Resets `rx` semaphore (`vlc_sem_init(&rx, 0)`).
    pub fn reset_rx(&self) {
        self.rx.reset(0);
    }

    /// Sets `expect_hello` flag.
    pub fn set_expect_hello(&self, expect: bool) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.expect_hello = expect;
    }

    /// Returns current `expect_hello` flag.
    pub fn expect_hello(&self) -> bool {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).expect_hello
    }

    /// Sets `send_failure` flag.
    pub fn set_send_failure(&self, fail: bool) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.send_failure = fail;
    }

    /// Sets expected frame payload counter byte.
    pub fn set_counter(&self, counter: u8) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.counter = counter;
    }

    /// Returns current expected frame payload counter byte.
    pub fn counter(&self) -> u8 {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).counter
    }

    /// Waits for `rx` semaphore with bounded timeout.
    pub fn wait_rx(&self) -> VlcResult<()> {
        self.rx.wait_timeout(TEST_WAIT_TIMEOUT)
    }

    /// Returns current available permits on `rx`.
    pub fn rx_count(&self) -> usize {
        self.rx.available()
    }
}

impl TlsTransport for FakeTls {
    fn get_fd(&self, _events: &mut i16) -> i32 {
        // Mirrors `fileno(stderr)` in `fd_callback` (standard error fd = 2).
        2
    }

    fn writev(&self, buf: &[u8]) -> VlcResult<usize> {
        let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut p = buf;

        if state.expect_hello {
            assert!(
                p.len() >= HTTP2_PREFACE.len(),
                "expected 24-byte HTTP/2 preface, got {} bytes",
                p.len()
            );
            assert_eq!(
                &p[..HTTP2_PREFACE.len()],
                HTTP2_PREFACE,
                "invalid HTTP/2 connection preface"
            );

            state.expect_hello = false;
            self.rx.post();

            if p.len() == HTTP2_PREFACE.len() {
                return if state.send_failure {
                    Err(VlcError::Io("EIO".into()))
                } else {
                    Ok(p.len())
                };
            }

            p = &p[HTTP2_PREFACE.len()..];
        }

        assert_eq!(
            p.len(),
            9 + 1,
            "expected 10-byte HTTP/2 DATA frame, got {} bytes",
            p.len()
        );
        assert_eq!(
            p[9], state.counter,
            "unexpected frame payload byte: got {}, expected {}",
            p[9], state.counter
        );

        if state.send_failure {
            self.rx.post();
            Err(VlcError::Io("EIO".into()))
        } else {
            state.counter = state.counter.wrapping_add(1);
            self.rx.post();
            Ok(p.len())
        }
    }
}

/// Builds a 1-byte HTTP/2 DATA frame on stream 1 (`static struct vlc_h2_frame *frame(unsigned char c)`).
pub fn frame(c: u8) -> H2Frame {
    H2Frame::data(1, &[c], false).expect("valid 1-byte DATA frame on stream 1")
}

/// Collects a sequence of frames into a batch list (`static struct vlc_h2_frame *frame_list(...)`).
pub fn frame_list<I>(frames: I) -> Vec<H2Frame>
where
    I: IntoIterator<Item = H2Frame>,
{
    frames.into_iter().collect()
}

/// Internal queue state for `H2Output` mirroring `struct vlc_h2_output`.
struct OutputState {
    prio: VecDeque<H2Frame>,
    queue: VecDeque<H2Frame>,
    size: usize,
    failed: bool,
    closing: bool,
}

struct OutputShared {
    tls: Arc<dyn TlsTransport>,
    state: Mutex<OutputState>,
    wait: Condvar,
}

/// Pure-Rust port of `struct vlc_h2_output` send queue and background sender thread.
pub struct H2Output {
    shared: Arc<OutputShared>,
    thread: Option<JoinHandle<()>>,
}

impl H2Output {
    /// Creates and starts an HTTP/2 output queue (`vlc_h2_output_create`).
    pub fn create(tls: Arc<dyn TlsTransport>, client: bool) -> VlcResult<Self> {
        let shared = Arc::new(OutputShared {
            tls,
            state: Mutex::new(OutputState {
                prio: VecDeque::new(),
                queue: VecDeque::new(),
                size: 0,
                failed: false,
                closing: false,
            }),
            wait: Condvar::new(),
        });

        let thread_shared = Arc::clone(&shared);
        let thread_name = if client { "vlc-h2-csend" } else { "vlc-h2-send" };
        let handle = thread::Builder::new()
            .name(thread_name.to_string())
            .spawn(move || {
                output_thread_main(thread_shared, client);
            })
            .map_err(|e| VlcError::Io(format!("failed to spawn {thread_name}: {e}")))?;

        Ok(Self {
            shared,
            thread: Some(handle),
        })
    }

    /// Queues a single priority frame (`vlc_h2_output_send_prio`).
    pub fn send_prio(&self, frame: Option<H2Frame>) -> VlcResult<()> {
        match frame {
            Some(f) => self.queue_frames(true, vec![f]),
            None => Err(VlcError::InvalidArg("null frame".into())),
        }
    }

    /// Queues a single normal-priority frame (`vlc_h2_output_send`).
    pub fn send(&self, frame: Option<H2Frame>) -> VlcResult<()> {
        match frame {
            Some(f) => self.queue_frames(false, vec![f]),
            None => Err(VlcError::InvalidArg("null frame".into())),
        }
    }

    /// Queues a linked list/batch of normal-priority frames (`vlc_h2_output_send` with `frame_list`).
    pub fn send_list(&self, frames: Vec<H2Frame>) -> VlcResult<()> {
        if frames.is_empty() {
            return Err(VlcError::InvalidArg("empty frame list".into()));
        }
        self.queue_frames(false, frames)
    }

    fn queue_frames(&self, prio: bool, frames: Vec<H2Frame>) -> VlcResult<()> {
        let total_len: usize = frames.iter().map(H2Frame::size).sum();

        let mut state = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.failed || state.closing {
            return Err(VlcError::Io("HTTP/2 output queue failed or closing".into()));
        }

        let new_size = state.size.saturating_add(total_len);
        if new_size >= VLC_H2_MAX_QUEUE {
            return Err(VlcError::NoMem);
        }

        state.size = new_size;
        let target = if prio { &mut state.prio } else { &mut state.queue };
        for f in frames {
            target.push_back(f);
        }
        self.shared.wait.notify_one();
        Ok(())
    }

    /// Destroys the output queue, flushing remaining frames and joining the sender thread
    /// (`vlc_h2_output_destroy`).
    pub fn destroy(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        {
            let mut state = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
            state.closing = true;
            self.shared.wait.notify_one();
        }

        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }

        let mut state = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        state.prio.clear();
        state.queue.clear();
        state.size = 0;
    }
}

impl Drop for H2Output {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn send_all(tls: &dyn TlsTransport, mut buf: &[u8]) -> VlcResult<()> {
    while !buf.is_empty() {
        let written = tls.writev(buf)?;
        if written == 0 {
            return Err(VlcError::Io("short write (0 bytes)".into()));
        }
        buf = &buf[written..];
    }
    Ok(())
}

fn dequeue_frame(shared: &OutputShared) -> Option<H2Frame> {
    let mut state = shared.state.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if let Some(f) = state.prio.pop_front() {
            let len = f.size();
            state.size = state.size.saturating_sub(len);
            return Some(f);
        }
        if let Some(f) = state.queue.pop_front() {
            let len = f.size();
            state.size = state.size.saturating_sub(len);
            return Some(f);
        }
        if state.closing {
            return None;
        }
        state = shared.wait.wait(state).unwrap_or_else(|e| e.into_inner());
    }
}

fn output_thread_main(shared: Arc<OutputShared>, client: bool) {
    if client && send_all(shared.tls.as_ref(), HTTP2_PREFACE).is_err() {
        let mut state = shared.state.lock().unwrap_or_else(|e| e.into_inner());
        state.failed = true;
        state.prio.clear();
        state.queue.clear();
        state.size = 0;
        return;
    }

    while let Some(frame) = dequeue_frame(&shared) {
        if send_all(shared.tls.as_ref(), &frame.data).is_err() {
            let mut state = shared.state.lock().unwrap_or_else(|e| e.into_inner());
            state.failed = true;
            state.prio.clear();
            state.queue.clear();
            state.size = 0;
            break;
        }
    }
}

/// Runs the complete `h2output_test.c` test sequence (`main`), returning `Ok(())` on pass.
pub fn run_h2output_test_suite() -> VlcResult<()> {
    let tls = Arc::new(FakeTls::new());

    // Dummy (non-client, then client with hello preface)
    tls.set_expect_hello(false);
    let out = H2Output::create(tls.clone(), false)?;
    out.destroy();

    tls.reset_rx();
    tls.set_expect_hello(true);
    let out = H2Output::create(tls.clone(), true)?;
    out.destroy();

    // Success
    tls.reset_rx();
    tls.set_expect_hello(false);
    tls.set_send_failure(false);
    tls.set_counter(0);
    let out = H2Output::create(tls.clone(), false)?;
    assert!(out.send_prio(None).is_err());
    out.send_prio(Some(frame(0)))?;
    out.send_prio(Some(frame(1)))?;
    assert!(out.send(None).is_err());
    out.send(Some(frame(2)))?;
    out.send(Some(frame(3)))?;
    out.send_list(frame_list([frame(4), frame(5), frame(6)]))?;
    out.send(Some(frame(7)))?;
    for _ in 0..8 {
        tls.wait_rx()?;
    }
    out.send_prio(Some(frame(8)))?;
    out.send(Some(frame(9)))?;
    out.destroy();

    // Failure
    tls.set_send_failure(true);
    tls.reset_rx();
    tls.set_counter(10);
    let out = H2Output::create(tls.clone(), false)?;
    out.send(Some(frame(10)))?;
    let mut failed_observed = false;
    for step in 0..10_000u32 {
        let byte = 11u8.wrapping_add((step % 245) as u8);
        if out.send(Some(frame(byte))).is_err() {
            failed_observed = true;
            break;
        }
        thread::yield_now();
        if step >= 8 {
            thread::sleep(Duration::from_micros(50));
        }
    }
    assert!(failed_observed, "queue did not transition to failed state");
    assert!(out.send(Some(frame(0))).is_err());
    assert!(out.send_prio(Some(frame(0))).is_err());
    out.destroy();

    // Failure during hello
    tls.reset_rx();
    tls.set_counter(0);
    tls.set_expect_hello(true);
    let out = H2Output::create(tls.clone(), true)?;
    tls.wait_rx()?;
    let mut hello_failed_observed = false;
    for step in 0..10_000u32 {
        let byte = 1u8.wrapping_add((step % 255) as u8);
        if out.send_prio(Some(frame(byte))).is_err() {
            hello_failed_observed = true;
            break;
        }
        thread::yield_now();
        if step >= 8 {
            thread::sleep(Duration::from_micros(50));
        }
    }
    assert!(
        hello_failed_observed,
        "queue did not fail after hello preface error"
    );
    assert!(out.send(Some(frame(0))).is_err());
    assert!(out.send_prio(Some(frame(0))).is_err());
    out.destroy();

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frame_encoding_and_list() {
        assert_eq!(HTTP2_PREFACE.len(), 24);
        assert_eq!(VLC_MODULE_NAME, "test_h2output");

        let f = frame(0x42);
        assert_eq!(f.size(), 10);
        assert_eq!(&f.data[..9], &[0, 0, 1, 0, 0, 0, 0, 0, 1]);
        assert_eq!(f.data[9], 0x42);

        let batch = frame_list([frame(4), frame(5), frame(6)]);
        assert_eq!(batch.len(), 3);
        assert_eq!(batch[0].data[9], 4);
        assert_eq!(batch[1].data[9], 5);
        assert_eq!(batch[2].data[9], 6);

        let tls = FakeTls::new();
        let mut events = 0i16;
        assert_eq!(tls.get_fd(&mut events), 2);
    }

    #[test]
    fn test_dummy_create_and_destroy() {
        let tls = Arc::new(FakeTls::new());

        tls.set_expect_hello(false);
        let out = H2Output::create(tls.clone(), false).expect("non-client create");
        out.destroy();

        tls.reset_rx();
        tls.set_expect_hello(true);
        let out = H2Output::create(tls.clone(), true).expect("client create");
        out.destroy();

        assert!(!tls.expect_hello());
        assert_eq!(tls.rx_count(), 1);
    }

    #[test]
    fn test_send_success_prio_and_normal() {
        let tls = Arc::new(FakeTls::new());
        tls.reset_rx();
        tls.set_expect_hello(false);
        tls.set_send_failure(false);
        tls.set_counter(0);

        let out = H2Output::create(tls.clone(), false).expect("create");
        assert!(out.send_prio(None).is_err());
        out.send_prio(Some(frame(0))).expect("prio 0");
        out.send_prio(Some(frame(1))).expect("prio 1");
        assert!(out.send(None).is_err());
        out.send(Some(frame(2))).expect("normal 2");
        out.send(Some(frame(3))).expect("normal 3");
        out.send_list(frame_list([frame(4), frame(5), frame(6)]))
            .expect("list 4..6");
        out.send(Some(frame(7))).expect("normal 7");

        for _ in 0..8 {
            tls.wait_rx().expect("rx semaphore");
        }
        assert_eq!(tls.counter(), 8);

        out.send_prio(Some(frame(8))).expect("prio 8");
        out.send(Some(frame(9))).expect("normal 9");
        out.destroy();
    }

    #[test]
    fn test_send_failure_and_hello_failure() {
        let tls = Arc::new(FakeTls::new());
        tls.set_send_failure(true);
        tls.set_expect_hello(false);
        tls.reset_rx();
        tls.set_counter(10);

        let out = H2Output::create(tls.clone(), false).expect("create failure");
        out.send(Some(frame(10))).expect("initial frame 10 queues");

        let mut failed = false;
        for step in 0..10_000u32 {
            let b = 11u8.wrapping_add((step % 245) as u8);
            if out.send(Some(frame(b))).is_err() {
                failed = true;
                break;
            }
            thread::yield_now();
            if step >= 8 {
                thread::sleep(Duration::from_micros(50));
            }
        }
        assert!(failed);
        assert!(out.send(Some(frame(0))).is_err());
        assert!(out.send_prio(Some(frame(0))).is_err());
        out.destroy();

        // Failure during hello
        tls.reset_rx();
        tls.set_counter(0);
        tls.set_expect_hello(true);

        let out = H2Output::create(tls.clone(), true).expect("create hello failure");
        tls.wait_rx().expect("hello rx");

        let mut hello_failed = false;
        for step in 0..10_000u32 {
            let b = 1u8.wrapping_add((step % 255) as u8);
            if out.send_prio(Some(frame(b))).is_err() {
                hello_failed = true;
                break;
            }
            thread::yield_now();
            if step >= 8 {
                thread::sleep(Duration::from_micros(50));
            }
        }
        assert!(hello_failed);
        assert!(out.send(Some(frame(0))).is_err());
        assert!(out.send_prio(Some(frame(0))).is_err());
        out.destroy();
    }

    #[test]
    fn test_full_h2output_test_suite() {
        run_h2output_test_suite().expect("full h2output test suite should pass");
    }
}
