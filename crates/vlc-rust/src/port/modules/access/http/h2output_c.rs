//! Pure-Rust port of `videolan/vlc` `modules/access/http/h2output.c`
//! (HTTP/2 prioritized send queue and background output thread).
//!
//! Upstream provenance:
//! - Source file: `videolan/vlc` `modules/access/http/h2output.c`
//! - Header file: `videolan/vlc` `modules/access/http/h2output.h`
//! - Copyright © 2015 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::VecDeque;
use std::io::{self, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::prelude::*;

/// Maximum total queued byte depth across priority and normal send queues
/// (`VLC_H2_MAX_QUEUE = 1u << 24`, 16 MiB).
pub const VLC_H2_MAX_QUEUE: usize = 1 << 24;

/// Fixed 9-byte HTTP/2 frame header size.
pub const VLC_H2_FRAME_HEADER_SIZE: usize = 9;

/// Maximum 24-bit HTTP/2 frame payload length (`(1 << 24) - 1`).
pub const VLC_H2_MAX_FRAME_PAYLOAD: usize = (1 << 24) - 1;

/// HTTP/2 client connection preface sent before any frames when `client = true`
/// (`http2_hello` in `h2output.c`).
pub const HTTP2_CLIENT_PREFACE: &[u8; 24] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

/// Serialized HTTP/2 frame buffer (`struct vlc_h2_frame`).
///
/// Wire layout: 9-byte header (24-bit big-endian payload length, 8-bit frame
/// type, 8-bit flags, 31-bit big-endian stream ID) followed by payload bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcH2Frame {
    pub data: Vec<u8>,
}

impl VlcH2Frame {
    /// Builds a serialized HTTP/2 frame from header fields and payload bytes.
    pub fn new(frame_type: u8, flags: u8, stream_id: u32, payload: &[u8]) -> VlcResult<Self> {
        if payload.len() > VLC_H2_MAX_FRAME_PAYLOAD {
            return Err(VlcError::InvalidArg(format!(
                "HTTP/2 frame payload exceeds maximum 24-bit length: {}",
                payload.len()
            )));
        }

        let len = payload.len();
        let masked_stream_id = stream_id & 0x7FFF_FFFF;
        let mut data = Vec::with_capacity(VLC_H2_FRAME_HEADER_SIZE + len);
        data.push(((len >> 16) & 0xFF) as u8);
        data.push(((len >> 8) & 0xFF) as u8);
        data.push((len & 0xFF) as u8);
        data.push(frame_type);
        data.push(flags);
        data.extend_from_slice(&masked_stream_id.to_be_bytes());
        data.extend_from_slice(payload);

        Ok(Self { data })
    }

    /// Wraps pre-serialized HTTP/2 frame bytes.
    pub fn from_raw(data: Vec<u8>) -> Self {
        Self { data }
    }

    /// Returns the decoded 24-bit payload length from the frame header.
    pub fn payload_length(&self) -> usize {
        if self.data.len() < 3 {
            return 0;
        }
        ((self.data[0] as usize) << 16)
            | ((self.data[1] as usize) << 8)
            | (self.data[2] as usize)
    }

    /// Returns the total serialized frame size in bytes (`vlc_h2_frame_size`).
    pub fn size(&self) -> usize {
        vlc_h2_frame_size(self)
    }
}

/// Computes the byte size of an HTTP/2 frame (`vlc_h2_frame_size`), bounded by
/// the underlying buffer length so malformed headers cannot cause out-of-bounds reads.
pub fn vlc_h2_frame_size(frame: &VlcH2Frame) -> usize {
    if frame.data.len() >= VLC_H2_FRAME_HEADER_SIZE {
        (VLC_H2_FRAME_HEADER_SIZE + frame.payload_length()).min(frame.data.len())
    } else {
        frame.data.len()
    }
}

/// Write error categories mirroring `writev` / `errno` handling in `vlc_https_send`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcH2TlsWriteError {
    /// Non-blocking transport would block (`EAGAIN` / `EWOULDBLOCK`).
    WouldBlock,
    /// Write was interrupted (`EINTR`) and should be retried.
    Interrupted,
    /// Fatal transport write or poll failure.
    Fatal(String),
}

/// Transport write/poll abstraction mirroring `vlc_tls_t` usage in `h2output.c`.
pub trait VlcH2Tls: Send + 'static {
    /// Writes bytes from `buf` to the underlying session.
    ///
    /// - `Ok(n)` with `n > 0`: `n` bytes were written.
    /// - `Ok(0)`: connection closed / EOF.
    /// - `Err(VlcH2TlsWriteError::WouldBlock)`: wait via [`VlcH2Tls::wait_writable`].
    /// - `Err(VlcH2TlsWriteError::Interrupted)`: retry immediately.
    /// - `Err(VlcH2TlsWriteError::Fatal(_))`: unrecoverable I/O error.
    fn write(&mut self, buf: &[u8]) -> Result<usize, VlcH2TlsWriteError>;

    /// Waits up to `timeout` for the transport to become writable (`POLLOUT`).
    fn wait_writable(&mut self, timeout: Duration) -> Result<bool, VlcH2TlsWriteError> {
        let _ = timeout;
        Ok(true)
    }
}

impl VlcH2Tls for TcpStream {
    fn write(&mut self, buf: &[u8]) -> Result<usize, VlcH2TlsWriteError> {
        match Write::write(self, buf) {
            Ok(n) => Ok(n),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Err(VlcH2TlsWriteError::WouldBlock),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {
                Err(VlcH2TlsWriteError::Interrupted)
            }
            Err(e) => Err(VlcH2TlsWriteError::Fatal(e.to_string())),
        }
    }

    fn wait_writable(&mut self, timeout: Duration) -> Result<bool, VlcH2TlsWriteError> {
        thread::sleep(timeout.min(Duration::from_millis(2)));
        Ok(true)
    }
}

fn https_send_with_cancel<T: VlcH2Tls + ?Sized>(
    tls: &mut T,
    buf: &[u8],
    cancel: Option<&AtomicBool>,
) -> VlcResult<usize> {
    let mut count = 0usize;

    while count < buf.len() {
        match tls.write(&buf[count..]) {
            Ok(0) => break,
            Ok(n) => {
                count += n;
            }
            Err(VlcH2TlsWriteError::Interrupted) => {
                if cancel.is_some_and(|flag| flag.load(Ordering::Acquire)) {
                    return Err(VlcError::Io("HTTP/2 output cancelled".to_string()));
                }
                continue;
            }
            Err(VlcH2TlsWriteError::WouldBlock) => {
                if cancel.is_some_and(|flag| flag.load(Ordering::Acquire)) {
                    return Err(VlcError::Io("HTTP/2 output cancelled".to_string()));
                }
                match tls.wait_writable(Duration::from_millis(2)) {
                    Ok(_) | Err(VlcH2TlsWriteError::WouldBlock) | Err(VlcH2TlsWriteError::Interrupted) => {}
                    Err(VlcH2TlsWriteError::Fatal(msg)) => {
                        return if count > 0 {
                            Ok(count)
                        } else {
                            Err(VlcError::Io(msg))
                        };
                    }
                }
            }
            Err(VlcH2TlsWriteError::Fatal(msg)) => {
                return if count > 0 {
                    Ok(count)
                } else {
                    Err(VlcError::Io(msg))
                };
            }
        }
    }

    Ok(count)
}

/// Sends bytes to a TLS connection, handling partial writes, `EINTR`, and `EAGAIN`.
///
/// Mirrors `vlc_https_send` in `modules/access/http/h2output.c`.
pub fn vlc_https_send<T: VlcH2Tls + ?Sized>(tls: &mut T, buf: &[u8]) -> VlcResult<usize> {
    https_send_with_cancel(tls, buf, None)
}

fn h2_frame_send_with_cancel<T: VlcH2Tls + ?Sized>(
    tls: &mut T,
    frame: VlcH2Frame,
    cancel: Option<&AtomicBool>,
) -> VlcResult<()> {
    let len = vlc_h2_frame_size(&frame);
    let sent = https_send_with_cancel(tls, &frame.data[..len], cancel)?;
    if sent == len {
        Ok(())
    } else {
        Err(VlcError::Io(format!(
            "short write sending HTTP/2 frame: wrote {sent} of {len} bytes"
        )))
    }
}

/// Sends one HTTP/2 frame through TLS and consumes the frame.
///
/// Mirrors `vlc_h2_frame_send` in `modules/access/http/h2output.c`.
pub fn vlc_h2_frame_send<T: VlcH2Tls + ?Sized>(tls: &mut T, frame: VlcH2Frame) -> VlcResult<()> {
    h2_frame_send_with_cancel(tls, frame, None)
}

/// FIFO frame queue mirroring `struct vlc_h2_queue`.
#[derive(Debug, Default)]
struct VlcH2Queue {
    frames: VecDeque<VlcH2Frame>,
}

impl VlcH2Queue {
    fn new() -> Self {
        Self {
            frames: VecDeque::new(),
        }
    }

    fn push_batch(&mut self, frames: Vec<VlcH2Frame>) {
        self.frames.extend(frames);
    }

    fn pop_front(&mut self) -> Option<VlcH2Frame> {
        self.frames.pop_front()
    }

    fn drain_all(&mut self) -> VecDeque<VlcH2Frame> {
        std::mem::take(&mut self.frames)
    }
}

#[derive(Debug)]
struct OutputState {
    prio: VlcH2Queue,
    queue: VlcH2Queue,
    size: usize,
    failed: bool,
    closing: bool,
}

impl OutputState {
    fn new() -> Self {
        Self {
            prio: VlcH2Queue::new(),
            queue: VlcH2Queue::new(),
            size: 0,
            failed: false,
            closing: false,
        }
    }
}

#[derive(Debug)]
struct SharedOutput {
    state: Mutex<OutputState>,
    wait: Condvar,
    closing_flag: AtomicBool,
}

impl SharedOutput {
    fn new() -> Self {
        Self {
            state: Mutex::new(OutputState::new()),
            wait: Condvar::new(),
            closing_flag: AtomicBool::new(false),
        }
    }
}

/// Asynchronous prioritized HTTP/2 frame send queue (`struct vlc_h2_output`).
#[derive(Debug)]
pub struct VlcH2Output {
    shared: Arc<SharedOutput>,
    thread: Option<JoinHandle<()>>,
}

impl VlcH2Output {
    /// Creates an HTTP/2 send queue and spawns its background sender thread.
    ///
    /// When `client` is `true`, the sender thread writes the 24-byte HTTP/2
    /// client connection preface (`HTTP2_CLIENT_PREFACE`) before draining
    /// queued frames.
    ///
    /// Mirrors `vlc_h2_output_create`.
    pub fn create<T: VlcH2Tls>(tls: T, client: bool) -> VlcResult<Self> {
        let shared = Arc::new(SharedOutput::new());
        let worker_shared = Arc::clone(&shared);
        let thread_name = if client { "vlc-h2-csend" } else { "vlc-h2-send" };

        let handle = thread::Builder::new()
            .name(thread_name.to_string())
            .spawn(move || run_output_thread(tls, client, worker_shared))
            .map_err(|e| VlcError::Io(format!("failed to spawn {thread_name} thread: {e}")))?;

        Ok(Self {
            shared,
            thread: Some(handle),
        })
    }

    /// Queues a single frame onto the priority send queue (`vlc_h2_output_send_prio`).
    pub fn send_prio(&self, frame: VlcH2Frame) -> VlcResult<()> {
        self.queue_frames(true, vec![frame])
    }

    /// Queues a single frame onto the normal send queue (`vlc_h2_output_send`).
    pub fn send(&self, frame: VlcH2Frame) -> VlcResult<()> {
        self.queue_frames(false, vec![frame])
    }

    /// Atomically queues a list of frames onto the priority send queue.
    pub fn send_prio_list(&self, frames: Vec<VlcH2Frame>) -> VlcResult<()> {
        self.queue_frames(true, frames)
    }

    /// Atomically queues a list of frames onto the normal send queue.
    pub fn send_list(&self, frames: Vec<VlcH2Frame>) -> VlcResult<()> {
        self.queue_frames(false, frames)
    }

    /// Returns the total byte depth currently queued across both queues.
    pub fn queued_bytes(&self) -> usize {
        self.shared.state.lock().map(|st| st.size).unwrap_or(0)
    }

    /// Returns `true` if the background sender marked the connection as failed.
    pub fn is_failed(&self) -> bool {
        self.shared.state.lock().map(|st| st.failed).unwrap_or(true)
    }

    /// Returns `true` if shutdown has been initiated.
    pub fn is_closing(&self) -> bool {
        self.shared.closing_flag.load(Ordering::Acquire)
    }

    /// Shuts down the output queue, joins the sender thread, and flushes any
    /// remaining unsent frames (`vlc_h2_output_destroy`).
    pub fn destroy(mut self) {
        self.shutdown_and_join();
    }

    fn queue_frames(&self, priority: bool, frames: Vec<VlcH2Frame>) -> VlcResult<()> {
        if frames.is_empty() {
            return Err(VlcError::InvalidArg(
                "cannot queue an empty HTTP/2 frame list".to_string(),
            ));
        }

        let mut total_len: usize = 0;
        for frame in &frames {
            total_len = total_len
                .checked_add(vlc_h2_frame_size(frame))
                .ok_or(VlcError::NoMem)?;
        }

        let mut st = self
            .shared
            .state
            .lock()
            .map_err(|_| VlcError::Generic("HTTP/2 output mutex poisoned".to_string()))?;

        if st.failed || st.closing {
            return Err(VlcError::Io(
                "HTTP/2 output connection has failed or is closing".to_string(),
            ));
        }

        let new_size = st.size.checked_add(total_len).ok_or(VlcError::NoMem)?;
        if new_size >= VLC_H2_MAX_QUEUE {
            // Queue is full (e.g. peer flooding pings without reading pongs).
            return Err(VlcError::NoMem);
        }

        st.size = new_size;
        if priority {
            st.prio.push_batch(frames);
        } else {
            st.queue.push_batch(frames);
        }
        self.shared.wait.notify_one();
        Ok(())
    }

    fn shutdown_and_join(&mut self) {
        self.shared.closing_flag.store(true, Ordering::Release);
        if let Ok(mut st) = self.shared.state.lock() {
            st.closing = true;
            self.shared.wait.notify_all();
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
        if let Ok(mut st) = self.shared.state.lock() {
            st.size = 0;
            let drained_prio = st.prio.drain_all();
            let drained_queue = st.queue.drain_all();
            drop(st);
            drop(drained_prio);
            drop(drained_queue);
        }
    }
}

impl Drop for VlcH2Output {
    fn drop(&mut self) {
        self.shutdown_and_join();
    }
}

/// Dequeues the next frame (priority queue first, then normal queue).
///
/// Mirrors `vlc_h2_output_dequeue` in `modules/access/http/h2output.c`.
fn dequeue_frame(shared: &SharedOutput) -> Option<VlcH2Frame> {
    let mut st = shared.state.lock().ok()?;

    loop {
        if let Some(frame) = st.prio.pop_front() {
            let len = vlc_h2_frame_size(&frame);
            debug_assert!(st.size >= len);
            st.size = st.size.saturating_sub(len);
            return Some(frame);
        }

        if let Some(frame) = st.queue.pop_front() {
            let len = vlc_h2_frame_size(&frame);
            debug_assert!(st.size >= len);
            st.size = st.size.saturating_sub(len);
            return Some(frame);
        }

        if st.closing {
            return None;
        }

        st = shared.wait.wait(st).ok()?;
    }
}

fn mark_failed_and_flush(shared: &SharedOutput) {
    let (drained_prio, drained_queue) = match shared.state.lock() {
        Ok(mut st) => {
            st.failed = true;
            st.size = 0;
            (st.prio.drain_all(), st.queue.drain_all())
        }
        Err(_) => return,
    };
    drop(drained_prio);
    drop(drained_queue);
}

fn run_output_thread<T: VlcH2Tls>(mut tls: T, client: bool, shared: Arc<SharedOutput>) {
    if client {
        match https_send_with_cancel(&mut tls, HTTP2_CLIENT_PREFACE, Some(&shared.closing_flag)) {
            Ok(sent) if sent == HTTP2_CLIENT_PREFACE.len() => {}
            _ => {
                mark_failed_and_flush(&shared);
                return;
            }
        }
    }

    while let Some(frame) = dequeue_frame(&shared) {
        if h2_frame_send_with_cancel(&mut tls, frame, Some(&shared.closing_flag)).is_err() {
            mark_failed_and_flush(&shared);
            break;
        }
    }
}

/// Creates a new HTTP/2 output queue (`vlc_h2_output_create`).
pub fn vlc_h2_output_create<T: VlcH2Tls>(tls: T, client: bool) -> VlcResult<VlcH2Output> {
    VlcH2Output::create(tls, client)
}

/// Queues a frame with priority (`vlc_h2_output_send_prio`).
pub fn vlc_h2_output_send_prio(out: &VlcH2Output, frame: VlcH2Frame) -> VlcResult<()> {
    out.send_prio(frame)
}

/// Queues a frame normally (`vlc_h2_output_send`).
pub fn vlc_h2_output_send(out: &VlcH2Output, frame: VlcH2Frame) -> VlcResult<()> {
    out.send(frame)
}

/// Queues a list of frames atomically with priority.
pub fn vlc_h2_output_send_prio_list(out: &VlcH2Output, frames: Vec<VlcH2Frame>) -> VlcResult<()> {
    out.send_prio_list(frames)
}

/// Queues a list of frames atomically onto the normal queue.
pub fn vlc_h2_output_send_list(out: &VlcH2Output, frames: Vec<VlcH2Frame>) -> VlcResult<()> {
    out.send_list(frames)
}

/// Destroys the HTTP/2 output queue and joins its worker thread (`vlc_h2_output_destroy`).
pub fn vlc_h2_output_destroy(out: VlcH2Output) {
    out.destroy();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    struct Gate {
        lock: Mutex<bool>,
        cv: Condvar,
    }

    impl Gate {
        fn new(open: bool) -> Self {
            Self {
                lock: Mutex::new(open),
                cv: Condvar::new(),
            }
        }

        fn open(&self) {
            if let Ok(mut guard) = self.lock.lock() {
                *guard = true;
                self.cv.notify_all();
            }
        }

        fn wait(&self) {
            if let Ok(mut guard) = self.lock.lock() {
                while !*guard {
                    let (next, res) = self
                        .cv
                        .wait_timeout(guard, Duration::from_millis(500))
                        .expect("gate lock poisoned");
                    guard = next;
                    if res.timed_out() {
                        break;
                    }
                }
            }
        }
    }

    struct MockTls {
        sink: Arc<Mutex<Vec<u8>>>,
        gate: Option<Arc<Gate>>,
        fail_after_writes: Option<usize>,
        write_calls: usize,
    }

    impl MockTls {
        fn new(sink: Arc<Mutex<Vec<u8>>>) -> Self {
            Self {
                sink,
                gate: None,
                fail_after_writes: None,
                write_calls: 0,
            }
        }

        fn with_gate(mut self, gate: Arc<Gate>) -> Self {
            self.gate = Some(gate);
            self
        }

        fn with_fail_after(mut self, writes: usize) -> Self {
            self.fail_after_writes = Some(writes);
            self
        }
    }

    impl VlcH2Tls for MockTls {
        fn write(&mut self, buf: &[u8]) -> Result<usize, VlcH2TlsWriteError> {
            if let Some(gate) = self.gate.take() {
                gate.wait();
            }
            if self
                .fail_after_writes
                .is_some_and(|limit| self.write_calls >= limit)
            {
                return Err(VlcH2TlsWriteError::Fatal("simulated write error".to_string()));
            }
            self.write_calls += 1;
            self.sink
                .lock()
                .expect("sink lock")
                .extend_from_slice(buf);
            Ok(buf.len())
        }
    }

    #[test]
    fn test_constants_and_frame_encoding() {
        assert_eq!(VLC_H2_MAX_QUEUE, 16_777_216);
        assert_eq!(HTTP2_CLIENT_PREFACE.len(), 24);
        assert_eq!(HTTP2_CLIENT_PREFACE, b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n");

        let frame = VlcH2Frame::new(0x01, 0x05, 0x8000_0003, b"abc").expect("valid frame");
        assert_eq!(vlc_h2_frame_size(&frame), 12);
        assert_eq!(frame.payload_length(), 3);
        assert_eq!(&frame.data[0..5], &[0, 0, 3, 0x01, 0x05]);
        // Reserved high bit must be masked off stream ID.
        assert_eq!(&frame.data[5..9], &[0, 0, 0, 3]);
        assert_eq!(&frame.data[9..12], b"abc");
    }

    #[test]
    fn test_client_preface_and_priority_queue_ordering() {
        let sink = Arc::new(Mutex::new(Vec::new()));
        let gate = Arc::new(Gate::new(false));
        let tls = MockTls::new(Arc::clone(&sink)).with_gate(Arc::clone(&gate));

        let out = vlc_h2_output_create(tls, true).expect("create client output");

        let norm1 = VlcH2Frame::new(0x00, 0, 1, b"N1").expect("norm1");
        let norm2 = VlcH2Frame::new(0x00, 0, 1, b"N2").expect("norm2");
        let prio1 = VlcH2Frame::new(0x06, 0, 0, b"P1").expect("prio1");
        let prio2 = VlcH2Frame::new(0x06, 1, 0, b"P2").expect("prio2");

        vlc_h2_output_send(&out, norm1.clone()).expect("send norm1");
        vlc_h2_output_send(&out, norm2.clone()).expect("send norm2");
        vlc_h2_output_send_prio(&out, prio1.clone()).expect("send prio1");
        vlc_h2_output_send_prio(&out, prio2.clone()).expect("send prio2");

        assert_eq!(out.queued_bytes(), 4 * 11);

        gate.open();
        vlc_h2_output_destroy(out);

        let mut expected = Vec::new();
        expected.extend_from_slice(HTTP2_CLIENT_PREFACE);
        expected.extend_from_slice(&prio1.data);
        expected.extend_from_slice(&prio2.data);
        expected.extend_from_slice(&norm1.data);
        expected.extend_from_slice(&norm2.data);

        let recorded = sink.lock().expect("sink lock");
        assert_eq!(*recorded, expected);
    }

    #[test]
    fn test_max_queue_boundary_and_atomic_batch_rejection() {
        let sink = Arc::new(Mutex::new(Vec::new()));
        let gate = Arc::new(Gate::new(false));
        let tls = MockTls::new(Arc::clone(&sink)).with_gate(Arc::clone(&gate));

        let out = vlc_h2_output_create(tls, true).expect("create client output");

        // Fill queue with 16 frames of 1 MiB - 10 bytes each? Let's use 2 large frames
        // summing to VLC_H2_MAX_QUEUE - 10 so exact boundary is tested cleanly.
        let half_payload = (VLC_H2_MAX_QUEUE / 2) - VLC_H2_FRAME_HEADER_SIZE - 5;
        let big_a = VlcH2Frame::new(0x00, 0, 1, &vec![0xAA; half_payload]).expect("big_a");
        let big_b = VlcH2Frame::new(0x00, 0, 1, &vec![0xBB; half_payload]).expect("big_b");
        let pre_total = vlc_h2_frame_size(&big_a) + vlc_h2_frame_size(&big_b);
        assert_eq!(pre_total, VLC_H2_MAX_QUEUE - 10);

        vlc_h2_output_send_list(&out, vec![big_a, big_b]).expect("initial fill succeeds");
        assert_eq!(out.queued_bytes(), VLC_H2_MAX_QUEUE - 10);

        // Batch of [9-byte frame, 9-byte frame] reaches >= VLC_H2_MAX_QUEUE -> reject atomically.
        let small1 = VlcH2Frame::new(0x06, 0, 0, &[]).expect("small1");
        let small2 = VlcH2Frame::new(0x06, 0, 0, &[]).expect("small2");
        assert_eq!(
            vlc_h2_output_send_list(&out, vec![small1, small2]),
            Err(VlcError::NoMem)
        );
        assert_eq!(out.queued_bytes(), VLC_H2_MAX_QUEUE - 10);

        // Single 10-byte frame hits exact VLC_H2_MAX_QUEUE (>= limit) -> rejected.
        let exact_limit = VlcH2Frame::new(0x06, 0, 0, &[1]).expect("exact_limit");
        assert_eq!(vlc_h2_output_send(&out, exact_limit), Err(VlcError::NoMem));

        // Single 9-byte frame reaches VLC_H2_MAX_QUEUE - 1 (< limit) -> accepted.
        let fits = VlcH2Frame::new(0x06, 0, 0, &[]).expect("fits");
        vlc_h2_output_send_prio(&out, fits).expect("VLC_H2_MAX_QUEUE - 1 allowed");
        assert_eq!(out.queued_bytes(), VLC_H2_MAX_QUEUE - 1);

        gate.open();
        vlc_h2_output_destroy(out);
    }

    #[test]
    fn test_transport_failure_flushes_queues_and_rejects_sends() {
        let sink = Arc::new(Mutex::new(Vec::new()));
        let gate = Arc::new(Gate::new(false));
        let tls = MockTls::new(Arc::clone(&sink))
            .with_gate(Arc::clone(&gate))
            .with_fail_after(0);

        let out = vlc_h2_output_create(tls, true).expect("create output");
        let frame = VlcH2Frame::new(0x04, 0, 0, &[]).expect("settings frame");
        vlc_h2_output_send(&out, frame.clone()).expect("queued before failure");
        assert_eq!(out.queued_bytes(), 9);

        gate.open();

        let deadline = Instant::now() + Duration::from_millis(500);
        while !out.is_failed() && Instant::now() < deadline {
            thread::yield_now();
        }
        assert!(out.is_failed());
        assert_eq!(out.queued_bytes(), 0);
        assert!(vlc_h2_output_send(&out, frame).is_err());

        vlc_h2_output_destroy(out);
    }

    #[test]
    fn test_https_send_retries_and_cancellable_wouldblock_destroy() {
        struct ChunkedMockTls {
            out: Vec<u8>,
            step: usize,
        }

        impl VlcH2Tls for ChunkedMockTls {
            fn write(&mut self, buf: &[u8]) -> Result<usize, VlcH2TlsWriteError> {
                self.step += 1;
                match self.step {
                    1 => Err(VlcH2TlsWriteError::Interrupted),
                    2 => Err(VlcH2TlsWriteError::WouldBlock),
                    3 => {
                        let n = buf.len().min(3);
                        self.out.extend_from_slice(&buf[..n]);
                        Ok(n)
                    }
                    _ => {
                        self.out.extend_from_slice(buf);
                        Ok(buf.len())
                    }
                }
            }
        }

        let mut tls = ChunkedMockTls {
            out: Vec::new(),
            step: 0,
        };
        let sent = vlc_https_send(&mut tls, b"HelloHTTP2").expect("send succeeds");
        assert_eq!(sent, 10);
        assert_eq!(tls.out, b"HelloHTTP2");

        struct AlwaysWouldBlockTls;
        impl VlcH2Tls for AlwaysWouldBlockTls {
            fn write(&mut self, _buf: &[u8]) -> Result<usize, VlcH2TlsWriteError> {
                Err(VlcH2TlsWriteError::WouldBlock)
            }
        }

        let out = vlc_h2_output_create(AlwaysWouldBlockTls, true).expect("create");
        vlc_h2_output_destroy(out);
    }
}
