//! Pure-Rust port of `videolan/vlc` `modules/access/http/h2output.h`
//! (HTTP/2 send queue declarations).
//!
//! Upstream source: `modules/access/http/h2output.h`
//! Copyright (C) 2015 Rémi Denis-Courmont
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU Lesser General Public License for more details.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Maximum total queued byte depth across priority and normal send queues
/// (`VLC_H2_MAX_QUEUE`, 16 MiB).
pub const VLC_H2_MAX_QUEUE: usize = 1 << 24;

/// HTTP/2 client connection preface sent before frames when `client == true`.
pub const HTTP2_CLIENT_PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

/// Serialized outgoing HTTP/2 frame (or singly-linked batch of frames),
/// mirroring `struct vlc_h2_frame`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcH2Frame {
    pub data: Vec<u8>,
    pub next: Option<Box<VlcH2Frame>>,
}

/// C-style type alias matching `struct vlc_h2_frame`.
#[allow(non_camel_case_types)]
pub type vlc_h2_frame = VlcH2Frame;

impl Drop for VlcH2Frame {
    fn drop(&mut self) {
        // Iteratively unlink chained frames to avoid deep recursion on drop.
        let mut next = self.next.take();
        while let Some(mut node) = next {
            next = node.next.take();
        }
    }
}

impl VlcH2Frame {
    /// Creates a single serialized HTTP/2 frame buffer.
    pub fn new(data: Vec<u8>) -> Self {
        Self { data, next: None }
    }

    /// Attaches a subsequent frame to this frame chain (`f->next`).
    pub fn with_next(mut self, next: VlcH2Frame) -> Self {
        self.append(next);
        self
    }

    /// Appends `next` to the tail of this frame chain.
    pub fn append(&mut self, next: VlcH2Frame) {
        let mut tail = self;
        while let Some(ref mut next_box) = tail.next {
            tail = next_box;
        }
        tail.next = Some(Box::new(next));
    }

    /// Byte length of this single frame (`vlc_h2_frame_size`).
    pub fn size(&self) -> usize {
        self.data.len()
    }

    /// Total serialized byte length across the entire `next` chain.
    pub fn chain_size(&self) -> usize {
        let mut total = self.data.len();
        let mut cur = self.next.as_deref();
        while let Some(node) = cur {
            total = total.saturating_add(node.data.len());
            cur = node.next.as_deref();
        }
        total
    }

    fn into_payloads(mut self) -> VlcResult<(Vec<Vec<u8>>, usize)> {
        let mut payloads = Vec::new();
        let mut total_len: usize = 0;

        total_len = total_len
            .checked_add(self.data.len())
            .ok_or(VlcError::NoMem)?;
        payloads.push(std::mem::take(&mut self.data));

        let mut cur = self.next.take();
        while let Some(mut node) = cur {
            cur = node.next.take();
            total_len = total_len
                .checked_add(node.data.len())
                .ok_or(VlcError::NoMem)?;
            payloads.push(std::mem::take(&mut node.data));
        }

        Ok((payloads, total_len))
    }
}

/// Write-side TLS transport abstraction corresponding to `struct vlc_tls`.
pub trait VlcTls: Send {
    /// Writes up to `buf.len()` bytes to the underlying transport.
    fn write(&mut self, buf: &[u8]) -> VlcResult<usize>;

    /// Writes the entire `buf` slice unless an I/O error or zero-write EOF occurs.
    fn write_all(&mut self, mut buf: &[u8]) -> VlcResult<()> {
        while !buf.is_empty() {
            let written = self.write(buf)?;
            if written == 0 {
                return Err(VlcError::Io("TLS write returned 0 bytes".into()));
            }
            buf = &buf[written..];
        }
        Ok(())
    }
}

/// Deterministic in-memory `VlcTls` transport backed by a shared byte buffer.
#[derive(Debug, Clone, Default)]
pub struct InMemoryTls {
    tx: Arc<Mutex<Vec<u8>>>,
}

impl InMemoryTls {
    /// Creates a new empty in-memory TLS write sink.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a shared handle to all bytes written through this transport.
    pub fn tx_buffer(&self) -> Arc<Mutex<Vec<u8>>> {
        Arc::clone(&self.tx)
    }

    /// Copies all bytes written so far.
    pub fn snapshot(&self) -> Vec<u8> {
        self.tx.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

impl VlcTls for InMemoryTls {
    fn write(&mut self, buf: &[u8]) -> VlcResult<usize> {
        let mut guard = self
            .tx
            .lock()
            .map_err(|_| VlcError::Generic("TLS buffer mutex poisoned".into()))?;
        guard.extend_from_slice(buf);
        Ok(buf.len())
    }
}

#[derive(Debug, Default)]
struct OutputState {
    prio: VecDeque<Vec<u8>>,
    queue: VecDeque<Vec<u8>>,
    size: usize,
    failed: bool,
    closing: bool,
}

#[derive(Debug)]
struct OutputShared {
    state: Mutex<OutputState>,
    cvar: Condvar,
}

/// Asynchronous HTTP/2 prioritized frame send queue (`struct vlc_h2_output`).
#[derive(Debug)]
pub struct VlcH2Output {
    shared: Arc<OutputShared>,
    client: bool,
    thread: Option<JoinHandle<()>>,
}

/// C-style type alias matching `struct vlc_h2_output`.
#[allow(non_camel_case_types)]
pub type vlc_h2_output = VlcH2Output;

impl VlcH2Output {
    /// Creates and starts an HTTP/2 output queue thread over `tls`.
    ///
    /// When `client` is `true`, the 24-byte HTTP/2 connection preface
    /// (`PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n`) is written before queued frames.
    pub fn create(tls: Box<dyn VlcTls>, client: bool) -> VlcResult<Self> {
        let shared = Arc::new(OutputShared {
            state: Mutex::new(OutputState::default()),
            cvar: Condvar::new(),
        });

        let thread_shared = Arc::clone(&shared);
        let thread_name = if client {
            "vlc-h2-csend"
        } else {
            "vlc-h2-send"
        };

        let handle = thread::Builder::new()
            .name(thread_name.to_owned())
            .spawn(move || output_thread_main(thread_shared, tls, client))
            .map_err(|e| VlcError::Generic(format!("failed to spawn HTTP/2 output thread: {e}")))?;

        Ok(Self {
            shared,
            client,
            thread: Some(handle),
        })
    }

    /// Queues a frame (or frame chain) onto the priority send queue.
    pub fn send_prio(&self, frame: VlcH2Frame) -> VlcResult<()> {
        self.enqueue(frame, true)
    }

    /// Queues a frame (or frame chain) onto the normal send queue.
    pub fn send(&self, frame: VlcH2Frame) -> VlcResult<()> {
        self.enqueue(frame, false)
    }

    /// Returns the total queued byte depth across both queues.
    pub fn queued_bytes(&self) -> usize {
        self.shared
            .state
            .lock()
            .map(|g| g.size)
            .unwrap_or(0)
    }

    /// Returns `true` if the underlying transport has failed asynchronously.
    pub fn is_failed(&self) -> bool {
        self.shared
            .state
            .lock()
            .map(|g| g.failed)
            .unwrap_or(true)
    }

    /// Returns `true` if shutdown has been initiated.
    pub fn is_closing(&self) -> bool {
        self.shared
            .state
            .lock()
            .map(|g| g.closing)
            .unwrap_or(true)
    }

    /// Returns `true` if this output queue was created in client mode.
    pub const fn is_client(&self) -> bool {
        self.client
    }

    /// Signals shutdown, waits for the sender thread to finish, and flushes queues.
    pub fn destroy(mut self) {
        self.shutdown_and_join();
    }

    fn enqueue(&self, frame: VlcH2Frame, priority: bool) -> VlcResult<()> {
        let (payloads, total_len) = frame.into_payloads()?;

        let mut state = self
            .shared
            .state
            .lock()
            .map_err(|_| VlcError::Generic("HTTP/2 output mutex poisoned".into()))?;

        if state.failed || state.closing {
            return Err(VlcError::Io(
                "HTTP/2 output queue is failed or closing".into(),
            ));
        }

        let Some(new_size) = state.size.checked_add(total_len) else {
            return Err(VlcError::NoMem);
        };
        if new_size >= VLC_H2_MAX_QUEUE {
            // Protect against unbounded memory growth from an unresponsive peer.
            return Err(VlcError::NoMem);
        }

        state.size = new_size;
        let target = if priority {
            &mut state.prio
        } else {
            &mut state.queue
        };
        for payload in payloads {
            target.push_back(payload);
        }

        self.shared.cvar.notify_one();
        Ok(())
    }

    fn shutdown_and_join(&mut self) {
        if let Ok(mut state) = self.shared.state.lock() {
            state.closing = true;
            self.shared.cvar.notify_all();
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
        if let Ok(mut state) = self.shared.state.lock() {
            state.prio.clear();
            state.queue.clear();
            state.size = 0;
        }
    }
}

impl Drop for VlcH2Output {
    fn drop(&mut self) {
        self.shutdown_and_join();
    }
}

fn mark_failed(shared: &OutputShared) {
    if let Ok(mut state) = shared.state.lock() {
        state.failed = true;
        state.prio.clear();
        state.queue.clear();
        state.size = 0;
        shared.cvar.notify_all();
    }
}

fn dequeue_next(shared: &OutputShared) -> Option<Vec<u8>> {
    let mut state = shared.state.lock().ok()?;
    loop {
        if state.failed {
            return None;
        }
        if let Some(frame) = state.prio.pop_front() {
            state.size = state.size.saturating_sub(frame.len());
            return Some(frame);
        }
        if let Some(frame) = state.queue.pop_front() {
            state.size = state.size.saturating_sub(frame.len());
            return Some(frame);
        }
        if state.closing {
            return None;
        }
        state = shared.cvar.wait(state).ok()?;
    }
}

fn output_thread_main(shared: Arc<OutputShared>, mut tls: Box<dyn VlcTls>, client: bool) {
    if client && tls.write_all(HTTP2_CLIENT_PREFACE).is_err() {
        mark_failed(&shared);
        return;
    }

    while let Some(frame) = dequeue_next(&shared) {
        if tls.write_all(&frame).is_err() {
            mark_failed(&shared);
            break;
        }
    }
}

/// Queues a frame for priority transmission (`vlc_h2_output_send_prio`).
///
/// Priority frames are always drained before normal frames queued via
/// [`vlc_h2_output_send`].
pub fn vlc_h2_output_send_prio(out: &VlcH2Output, frame: VlcH2Frame) -> VlcResult<()> {
    out.send_prio(frame)
}

/// Queues a frame for normal transmission (`vlc_h2_output_send`).
pub fn vlc_h2_output_send(out: &VlcH2Output, frame: VlcH2Frame) -> VlcResult<()> {
    out.send(frame)
}

/// Allocates and starts an HTTP/2 send queue (`vlc_h2_output_create`).
pub fn vlc_h2_output_create(tls: Box<dyn VlcTls>, client: bool) -> VlcResult<VlcH2Output> {
    VlcH2Output::create(tls, client)
}

/// Stops and destroys an HTTP/2 send queue (`vlc_h2_output_destroy`).
pub fn vlc_h2_output_destroy(out: VlcH2Output) {
    out.destroy();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[derive(Clone)]
    struct GateState {
        entered: Arc<(Mutex<bool>, Condvar)>,
        released: Arc<(Mutex<bool>, Condvar)>,
        tx: Arc<Mutex<Vec<u8>>>,
        gate_on_first_write: bool,
        wrote_first: bool,
    }

    impl GateState {
        fn new() -> Self {
            Self {
                entered: Arc::new((Mutex::new(false), Condvar::new())),
                released: Arc::new((Mutex::new(false), Condvar::new())),
                tx: Arc::new(Mutex::new(Vec::new())),
                gate_on_first_write: true,
                wrote_first: false,
            }
        }

        fn wait_until_entered(&self) -> bool {
            let (lock, cvar) = &*self.entered;
            let mut guard = lock.lock().expect("entered lock");
            while !*guard {
                let (next, res) = cvar
                    .wait_timeout(guard, Duration::from_millis(500))
                    .expect("entered wait");
                guard = next;
                if res.timed_out() {
                    return false;
                }
            }
            true
        }

        fn release(&self) {
            let (lock, cvar) = &*self.released;
            let mut guard = lock.lock().expect("released lock");
            *guard = true;
            cvar.notify_all();
        }
    }

    impl VlcTls for GateState {
        fn write(&mut self, buf: &[u8]) -> VlcResult<usize> {
            self.tx.lock().expect("tx lock").extend_from_slice(buf);
            if self.gate_on_first_write && !self.wrote_first {
                self.wrote_first = true;
                {
                    let (lock, cvar) = &*self.entered;
                    let mut guard = lock.lock().expect("entered lock");
                    *guard = true;
                    cvar.notify_all();
                }
                let (lock, cvar) = &*self.released;
                let mut guard = lock.lock().expect("released lock");
                while !*guard {
                    let (next, res) = cvar
                        .wait_timeout(guard, Duration::from_millis(500))
                        .expect("released wait");
                    guard = next;
                    if res.timed_out() {
                        return Err(VlcError::Timeout);
                    }
                }
            }
            Ok(buf.len())
        }
    }

    struct FailingTls;

    impl VlcTls for FailingTls {
        fn write(&mut self, _buf: &[u8]) -> VlcResult<usize> {
            Err(VlcError::Io("simulated broken pipe".into()))
        }
    }

    #[test]
    fn client_preface_and_server_mode_create_destroy() {
        let client_tls = InMemoryTls::new();
        let client_buf = client_tls.tx_buffer();
        let out = vlc_h2_output_create(Box::new(client_tls), true).expect("create client");
        assert!(out.is_client());
        vlc_h2_output_send(&out, VlcH2Frame::new(b"FRAME1".to_vec())).expect("send frame");
        vlc_h2_output_destroy(out);

        let written = client_buf.lock().expect("tx lock").clone();
        assert_eq!(&written[..24], HTTP2_CLIENT_PREFACE);
        assert_eq!(&written[24..], b"FRAME1");

        let server_tls = InMemoryTls::new();
        let server_buf = server_tls.tx_buffer();
        let server_out = vlc_h2_output_create(Box::new(server_tls), false).expect("create server");
        assert!(!server_out.is_client());
        vlc_h2_output_destroy(server_out);
        assert!(server_buf.lock().expect("tx lock").is_empty());
    }

    #[test]
    fn priority_queue_drains_before_normal_queue() {
        let gate = GateState::new();
        let gate_handle = gate.clone();
        let out = vlc_h2_output_create(Box::new(gate), false).expect("create output");

        vlc_h2_output_send(&out, VlcH2Frame::new(b"[FIRST]".to_vec())).expect("send first");
        assert!(gate_handle.wait_until_entered(), "sender thread entered write");

        // While the sender thread is parked after the first write, queue a normal
        // frame followed by a priority frame; priority must jump ahead of normal.
        vlc_h2_output_send(&out, VlcH2Frame::new(b"[NORMAL]".to_vec())).expect("send normal");
        vlc_h2_output_send_prio(&out, VlcH2Frame::new(b"[PRIO]".to_vec())).expect("send prio");

        gate_handle.release();
        vlc_h2_output_destroy(out);

        let written = gate_handle.tx.lock().expect("tx lock").clone();
        assert_eq!(written, b"[FIRST][PRIO][NORMAL]");
    }

    #[test]
    fn frame_chain_size_and_max_queue_rejection() {
        let chained = VlcH2Frame::new(b"abc".to_vec())
            .with_next(VlcH2Frame::new(b"defgh".to_vec()));
        assert_eq!(chained.size(), 3);
        assert_eq!(chained.chain_size(), 8);

        let gate = GateState::new();
        let gate_handle = gate.clone();
        let out = vlc_h2_output_create(Box::new(gate), false).expect("create output");

        vlc_h2_output_send(&out, VlcH2Frame::new(b"head".to_vec())).expect("send head");
        assert!(gate_handle.wait_until_entered(), "sender thread entered write");

        // Queueing >= VLC_H2_MAX_QUEUE must fail with NoMem without altering queued depth.
        let oversized = VlcH2Frame::new(vec![0u8; VLC_H2_MAX_QUEUE]);
        assert_eq!(vlc_h2_output_send(&out, oversized), Err(VlcError::NoMem));
        assert_eq!(out.queued_bytes(), 0);

        vlc_h2_output_send(&out, chained).expect("send chained");
        assert_eq!(out.queued_bytes(), 8);

        gate_handle.release();
        vlc_h2_output_destroy(out);

        let written = gate_handle.tx.lock().expect("tx lock").clone();
        assert_eq!(written, b"headabcdefgh");
    }

    #[test]
    fn transport_failure_sets_failed_and_rejects_sends() {
        let out = vlc_h2_output_create(Box::new(FailingTls), true).expect("create output");

        // Wait boundedly on the shared condition variable until the preface write fails.
        let (lock, cvar) = (&out.shared.state, &out.shared.cvar);
        let mut guard = lock.lock().expect("state lock");
        while !guard.failed {
            let (next, res) = cvar
                .wait_timeout(guard, Duration::from_millis(500))
                .expect("wait failed");
            guard = next;
            assert!(!res.timed_out(), "timed out waiting for failure flag");
        }
        drop(guard);

        assert!(out.is_failed());
        assert!(matches!(
            vlc_h2_output_send(&out, VlcH2Frame::new(b"x".to_vec())),
            Err(VlcError::Io(_))
        ));
        assert!(matches!(
            vlc_h2_output_send_prio(&out, VlcH2Frame::new(b"y".to_vec())),
            Err(VlcError::Io(_))
        ));
        vlc_h2_output_destroy(out);
    }
}
