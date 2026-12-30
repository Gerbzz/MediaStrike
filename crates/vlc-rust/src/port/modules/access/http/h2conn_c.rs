//! Pure-Rust port of `videolan/vlc` `modules/access/http/h2conn.c`
//! (HTTP/2 connection and stream state machine).
//!
//! Upstream provenance:
//! - Source file: `modules/access/http/h2conn.c` (with protocol constants/types from `h2frame.h` and `conn.h`)
//! - Copyright (C) 2015 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::VecDeque;
use std::io;
use std::sync::{Arc, Condvar, Mutex};

use crate::prelude::{VlcError, VlcFrame, VlcResult};

/// Default HTTP/2 initial receive window size advertised by VLC (`VLC_H2_INIT_WINDOW`).
pub const VLC_H2_INIT_WINDOW: usize = 1_048_575;
/// Default HTTP/2 initial send congestion window (`VLC_H2_DEFAULT_INIT_WINDOW`).
pub const VLC_H2_DEFAULT_INIT_WINDOW: u32 = 65_535;
/// Minimum allowed `SETTINGS_MAX_FRAME_SIZE` (`VLC_H2_MIN_MAX_FRAME`).
pub const VLC_H2_MIN_MAX_FRAME: u32 = 16_384;
/// Default `SETTINGS_MAX_FRAME_SIZE` (`VLC_H2_DEFAULT_MAX_FRAME`).
pub const VLC_H2_DEFAULT_MAX_FRAME: u32 = 16_384;
/// Maximum allowed `SETTINGS_MAX_FRAME_SIZE` (`VLC_H2_MAX_MAX_FRAME`).
pub const VLC_H2_MAX_MAX_FRAME: u32 = 16_777_215;

/// Local settings advertised in initial SETTINGS frame (`h2frame.h`).
pub const VLC_H2_MAX_HEADER_TABLE: u32 = 4096;
pub const VLC_H2_MAX_STREAMS: u32 = 0;
pub const VLC_H2_MAX_FRAME: u32 = 1_048_576;
pub const VLC_H2_MAX_HEADER_LIST: u32 = 65_536;

/// Maximum client-initiated stream ID check used in `vlc_h2_stream_open` (`0x7ffffff`).
pub const VLC_H2_MAX_OPEN_STREAM_ID: u32 = 0x07ff_ffff;
/// Sentinel assigned to `next_id` after receiving GOAWAY (`0x80000000`).
pub const VLC_H2_NO_NEW_STREAMS_ID: u32 = 0x8000_0000;
/// Target threshold for connection-level receive window maintenance (`1 << 30`).
pub const VLC_H2_CONN_WINDOW_CREDIT: u32 = 1 << 30;

/// HTTP/2 error codes (`enum vlc_h2_error`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VlcH2Error {
    NoError = 0x0,
    ProtocolError = 0x1,
    InternalError = 0x2,
    FlowControlError = 0x3,
    SettingsTimeout = 0x4,
    StreamClosed = 0x5,
    FrameSizeError = 0x6,
    RefusedStream = 0x7,
    Cancel = 0x8,
    CompressionError = 0x9,
    ConnectError = 0xa,
    EnhanceYourCalm = 0xb,
    InadequateSecurity = 0xc,
    Http11Required = 0xd,
}

impl VlcH2Error {
    /// Converts a raw 32-bit HTTP/2 error code into [`VlcH2Error`] if known.
    pub const fn from_u32(code: u32) -> Option<Self> {
        match code {
            0x0 => Some(Self::NoError),
            0x1 => Some(Self::ProtocolError),
            0x2 => Some(Self::InternalError),
            0x3 => Some(Self::FlowControlError),
            0x4 => Some(Self::SettingsTimeout),
            0x5 => Some(Self::StreamClosed),
            0x6 => Some(Self::FrameSizeError),
            0x7 => Some(Self::RefusedStream),
            0x8 => Some(Self::Cancel),
            0x9 => Some(Self::CompressionError),
            0xa => Some(Self::ConnectError),
            0xb => Some(Self::EnhanceYourCalm),
            0xc => Some(Self::InadequateSecurity),
            0xd => Some(Self::Http11Required),
            _ => None,
        }
    }
}

/// Returns a human-readable description matching `vlc_h2_strerror`.
pub const fn vlc_h2_strerror(code: u32) -> &'static str {
    match code {
        0x0 => "No error",
        0x1 => "Protocol error",
        0x2 => "Internal error",
        0x3 => "Flow control error",
        0x4 => "Settings timeout",
        0x5 => "Stream closed",
        0x6 => "Frame size error",
        0x7 => "Refused stream",
        0x8 => "Cancelled",
        0x9 => "Compression error",
        0xa => "Connect error",
        0xb => "Enhance your calm",
        0xc => "Inadequate security",
        0xd => "HTTP/1.1 required",
        _ => "Unknown error",
    }
}

/// HTTP/2 setting identifiers (`enum vlc_h2_setting`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u16)]
pub enum VlcH2Setting {
    HeaderTableSize = 0x0001,
    EnablePush = 0x0002,
    MaxConcurrentStreams = 0x0003,
    InitialWindowSize = 0x0004,
    MaxFrameSize = 0x0005,
    MaxHeaderListSize = 0x0006,
}

impl VlcH2Setting {
    /// Converts a raw 16-bit HTTP/2 setting ID into [`VlcH2Setting`] if known.
    pub const fn from_u16(id: u16) -> Option<Self> {
        match id {
            0x0001 => Some(Self::HeaderTableSize),
            0x0002 => Some(Self::EnablePush),
            0x0003 => Some(Self::MaxConcurrentStreams),
            0x0004 => Some(Self::InitialWindowSize),
            0x0005 => Some(Self::MaxFrameSize),
            0x0006 => Some(Self::MaxHeaderListSize),
            _ => None,
        }
    }
}

/// Returns the canonical HTTP/2 setting name matching `vlc_h2_setting_name`.
pub const fn vlc_h2_setting_name(id: u16) -> &'static str {
    match id {
        0x0001 => "Header table size",
        0x0002 => "Enable push",
        0x0003 => "Max concurrent streams",
        0x0004 => "Initial window size",
        0x0005 => "Max frame size",
        0x0006 => "Max header list size",
        _ => "Unknown setting",
    }
}

/// HTTP/2 wire frame types (RFC 7540 Section 6).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum VlcH2FrameType {
    Data = 0x0,
    Headers = 0x1,
    Priority = 0x2,
    RstStream = 0x3,
    Settings = 0x4,
    PushPromise = 0x5,
    Ping = 0x6,
    Goaway = 0x7,
    WindowUpdate = 0x8,
    Continuation = 0x9,
}

/// HTTP/2 wire frame (`struct vlc_h2_frame`), storing the 9-byte header and payload.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcH2Frame {
    pub data: Vec<u8>,
}

impl VlcH2Frame {
    /// Builds a raw HTTP/2 frame from header fields and payload.
    pub fn from_parts(frame_type: u8, flags: u8, stream_id: u32, payload: &[u8]) -> Option<Self> {
        let len = payload.len();
        if len > VLC_H2_MAX_MAX_FRAME as usize {
            return None;
        }
        let mut data = Vec::with_capacity(9 + len);
        data.push(((len >> 16) & 0xff) as u8);
        data.push(((len >> 8) & 0xff) as u8);
        data.push((len & 0xff) as u8);
        data.push(frame_type);
        data.push(flags);
        let sid = stream_id & 0x7fff_ffff;
        data.extend_from_slice(&sid.to_be_bytes());
        data.extend_from_slice(payload);
        Some(Self { data })
    }

    /// Returns the total frame byte size (`sizeof(header) + payload_len`).
    pub fn frame_size(&self) -> usize {
        self.data.len()
    }

    /// Returns the 24-bit payload length encoded in the frame header.
    pub fn payload_len(&self) -> usize {
        if self.data.len() < 3 {
            return 0;
        }
        ((self.data[0] as usize) << 16) | ((self.data[1] as usize) << 8) | (self.data[2] as usize)
    }

    /// Returns the 8-bit frame type byte.
    pub fn frame_type(&self) -> u8 {
        self.data.get(3).copied().unwrap_or(0)
    }

    /// Returns the 8-bit frame flags byte.
    pub fn flags(&self) -> u8 {
        self.data.get(4).copied().unwrap_or(0)
    }

    /// Returns the 31-bit stream identifier from bytes `5..9`.
    pub fn stream_id(&self) -> u32 {
        if self.data.len() < 9 {
            return 0;
        }
        u32::from_be_bytes([self.data[5], self.data[6], self.data[7], self.data[8]]) & 0x7fff_ffff
    }

    /// Constructs a DATA frame (`vlc_h2_frame_data`).
    pub fn data(stream_id: u32, payload: &[u8], eos: bool) -> Option<Self> {
        let flags = if eos { 0x01 } else { 0x00 };
        Self::from_parts(VlcH2FrameType::Data as u8, flags, stream_id, payload)
    }

    /// Extracts DATA payload slice (`vlc_h2_frame_data_get`), stripping optional padding.
    pub fn data_get(&self) -> &[u8] {
        if self.data.len() < 9 {
            return &[];
        }
        let plen = self.payload_len().min(self.data.len() - 9);
        let payload = &self.data[9..9 + plen];
        if (self.flags() & 0x08) != 0 {
            if let Some((&pad_len, rest)) = payload.split_first() {
                let pad = pad_len as usize;
                if pad <= rest.len() {
                    return &rest[..rest.len() - pad];
                }
            }
            return &[];
        }
        payload
    }

    /// Constructs a RST_STREAM frame (`vlc_h2_frame_rst_stream`).
    pub fn rst_stream(stream_id: u32, error_code: u32) -> Option<Self> {
        Self::from_parts(
            VlcH2FrameType::RstStream as u8,
            0x00,
            stream_id,
            &error_code.to_be_bytes(),
        )
    }

    /// Constructs our initial SETTINGS frame (`vlc_h2_frame_settings`).
    pub fn settings() -> Option<Self> {
        let mut payload = Vec::with_capacity(24);
        let entries: [(u16, u32); 4] = [
            (VlcH2Setting::MaxConcurrentStreams as u16, VLC_H2_MAX_STREAMS),
            (
                VlcH2Setting::InitialWindowSize as u16,
                VLC_H2_INIT_WINDOW as u32,
            ),
            (VlcH2Setting::MaxFrameSize as u16, VLC_H2_MAX_FRAME),
            (
                VlcH2Setting::MaxHeaderListSize as u16,
                VLC_H2_MAX_HEADER_LIST,
            ),
        ];
        for (id, val) in entries {
            payload.extend_from_slice(&id.to_be_bytes());
            payload.extend_from_slice(&val.to_be_bytes());
        }
        Self::from_parts(VlcH2FrameType::Settings as u8, 0x00, 0, &payload)
    }

    /// Constructs a SETTINGS ACK frame (`vlc_h2_frame_settings_ack`).
    pub fn settings_ack() -> Option<Self> {
        Self::from_parts(VlcH2FrameType::Settings as u8, 0x01, 0, &[])
    }

    /// Constructs a PING ACK frame (`vlc_h2_frame_pong`).
    pub fn pong(opaque: u64) -> Option<Self> {
        Self::from_parts(
            VlcH2FrameType::Ping as u8,
            0x01,
            0,
            &opaque.to_be_bytes(),
        )
    }

    /// Constructs a GOAWAY frame (`vlc_h2_frame_goaway`).
    pub fn goaway(last_stream_id: u32, error_code: u32) -> Option<Self> {
        let mut payload = [0u8; 8];
        payload[..4].copy_from_slice(&(last_stream_id & 0x7fff_ffff).to_be_bytes());
        payload[4..].copy_from_slice(&error_code.to_be_bytes());
        Self::from_parts(VlcH2FrameType::Goaway as u8, 0x00, 0, &payload)
    }

    /// Constructs a WINDOW_UPDATE frame (`vlc_h2_frame_window_update`).
    pub fn window_update(stream_id: u32, credit: u32) -> Option<Self> {
        let inc = credit & 0x7fff_ffff;
        Self::from_parts(
            VlcH2FrameType::WindowUpdate as u8,
            0x00,
            stream_id,
            &inc.to_be_bytes(),
        )
    }
}

/// Decoded HTTP header message (`struct vlc_http_msg`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcHttpMsg {
    pub headers: Vec<(String, String)>,
}

impl VlcHttpMsg {
    /// Creates an HTTP message from header key/value pairs (`vlc_http_msg_h2_headers`).
    pub fn from_h2_headers(hdrs: &[(&str, &str)]) -> Option<Self> {
        let headers = hdrs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        Some(Self { headers })
    }

    /// Encodes headers into a HEADERS frame (`vlc_http_msg_h2_frame`).
    pub fn to_h2_frame(&self, stream_id: u32, eos: bool) -> Option<VlcH2Frame> {
        let mut payload = Vec::new();
        for (name, value) in &self.headers {
            let nb = name.as_bytes();
            let vb = value.as_bytes();
            payload.push(0x00);
            if nb.len() > u8::MAX as usize || vb.len() > u8::MAX as usize {
                return None;
            }
            payload.push(nb.len() as u8);
            payload.extend_from_slice(nb);
            payload.push(vb.len() as u8);
            payload.extend_from_slice(vb);
        }
        let flags = 0x04 | if eos { 0x01 } else { 0x00 };
        VlcH2Frame::from_parts(VlcH2FrameType::Headers as u8, flags, stream_id, &payload)
    }
}

/// Stream-level POSIX/VLC error mapping used by `vlc_h2_stream_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum H2StreamErrno {
    Proto,
    ConnReset,
    Intr,
    NoMem,
}

impl From<H2StreamErrno> for VlcError {
    fn from(value: H2StreamErrno) -> Self {
        match value {
            H2StreamErrno::Proto => Self::Io("HTTP/2 protocol error (EPROTO)".to_string()),
            H2StreamErrno::ConnReset => {
                Self::Io("HTTP/2 connection/stream reset (ECONNRESET)".to_string())
            }
            H2StreamErrno::Intr => Self::Io("HTTP/2 operation interrupted (EINTR)".to_string()),
            H2StreamErrno::NoMem => Self::NoMem,
        }
    }
}

/// Outbound frame sink mirroring `struct vlc_h2_output`.
pub trait H2FrameOutput: Send + Sync {
    fn send(&self, frame: VlcH2Frame) -> Result<(), ()>;
    fn send_prio(&self, frame: VlcH2Frame) -> Result<(), ()>;
    fn destroy(&self) {}
}

/// Recorded outbound queue item with priority metadata.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QueuedFrame {
    pub frame: VlcH2Frame,
    pub priority: bool,
}

/// Thread-safe in-memory [`H2FrameOutput`] useful for testing and bridged I/O.
#[derive(Debug, Default)]
pub struct BufferedH2Output {
    frames: Mutex<VecDeque<QueuedFrame>>,
    closed: Mutex<bool>,
}

impl BufferedH2Output {
    pub fn new() -> Self {
        Self::default()
    }

    /// Pops the next queued frame, returning priority frames first if any exist.
    pub fn pop_next(&self) -> Option<QueuedFrame> {
        let mut q = self.frames.lock().ok()?;
        if let Some(pos) = q.iter().position(|f| f.priority) {
            q.remove(pos)
        } else {
            q.pop_front()
        }
    }

    /// Returns a snapshot of all currently queued frames.
    pub fn snapshot(&self) -> Vec<QueuedFrame> {
        self.frames
            .lock()
            .map(|q| q.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Forces future sends to fail (simulates broken send thread).
    pub fn close(&self) {
        if let Ok(mut closed) = self.closed.lock() {
            *closed = true;
        }
    }
}

impl H2FrameOutput for BufferedH2Output {
    fn send(&self, frame: VlcH2Frame) -> Result<(), ()> {
        let closed = self.closed.lock().map(|c| *c).unwrap_or(true);
        if closed {
            return Err(());
        }
        let mut q = self.frames.lock().map_err(|_| ())?;
        q.push_back(QueuedFrame {
            frame,
            priority: false,
        });
        Ok(())
    }

    fn send_prio(&self, frame: VlcH2Frame) -> Result<(), ()> {
        let closed = self.closed.lock().map(|c| *c).unwrap_or(true);
        if closed {
            return Err(());
        }
        let mut q = self.frames.lock().map_err(|_| ())?;
        q.push_back(QueuedFrame {
            frame,
            priority: true,
        });
        Ok(())
    }
}

/// Abstract TLS byte reader mirroring `vlc_tls_t` for `vlc_https_recv` / `vlc_h2_frame_recv`.
pub trait H2TlsReader {
    fn read_tls(&mut self, buf: &mut [u8]) -> io::Result<usize>;
}

impl<R: io::Read> H2TlsReader for R {
    fn read_tls(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.read(buf)
    }
}

/// Receives TLS data (`vlc_https_recv`), retrying `EINTR` / `EAGAIN` (`WouldBlock`)
/// until `buf` is filled, EOF occurs, or an unrecoverable I/O error is hit.
pub fn vlc_https_recv<R: H2TlsReader + ?Sized>(
    tls: &mut R,
    buf: &mut [u8],
) -> Result<usize, io::Error> {
    let mut offset = 0usize;
    while offset < buf.len() {
        match tls.read_tls(&mut buf[offset..]) {
            Ok(0) => break,
            Ok(n) => offset += n,
            Err(err)
                if err.kind() == io::ErrorKind::Interrupted
                    || err.kind() == io::ErrorKind::WouldBlock =>
            {
                continue;
            }
            Err(err) => {
                if offset > 0 {
                    return Ok(offset);
                }
                return Err(err);
            }
        }
    }
    Ok(offset)
}

/// Receives one full HTTP/2 frame over TLS (`vlc_h2_frame_recv`).
///
/// Reads up to 9 header bytes; returns `None` if fewer than 3 bytes are received
/// or if the remaining payload cannot be fully read.
pub fn vlc_h2_frame_recv<R: H2TlsReader + ?Sized>(tls: &mut R) -> Option<VlcH2Frame> {
    let mut header = [0u8; 9];
    let r = vlc_https_recv(tls, &mut header).ok()?;
    if r < 3 {
        return None;
    }

    let total_len =
        9usize + (((header[0] as usize) << 16) | ((header[1] as usize) << 8) | (header[2] as usize));
    if total_len < r {
        return None;
    }

    let mut data = vec![0u8; total_len];
    data[..r].copy_from_slice(&header[..r]);

    let rem = total_len - r;
    if rem > 0 {
        let got = vlc_https_recv(tls, &mut data[r..]).ok()?;
        if got < rem {
            return None;
        }
    }

    Some(VlcH2Frame { data })
}

#[derive(Debug)]
struct StreamState {
    id: u32,
    interrupted: bool,
    recv_end: bool,
    recv_err: Option<H2StreamErrno>,
    recv_hdr: Option<VlcHttpMsg>,
    recv_cwnd: usize,
    recv_queue: VecDeque<VlcH2Frame>,
    recv_wait: Arc<Condvar>,
    send_cwnd: i64,
    send_wait: Arc<Condvar>,
}

impl StreamState {
    fn new(id: u32, init_send_cwnd: u32) -> Self {
        Self {
            id,
            interrupted: false,
            recv_end: false,
            recv_err: None,
            recv_hdr: None,
            recv_cwnd: VLC_H2_INIT_WINDOW,
            recv_queue: VecDeque::new(),
            recv_wait: Arc::new(Condvar::new()),
            send_cwnd: init_send_cwnd as i64,
            send_wait: Arc::new(Condvar::new()),
        }
    }
}

#[derive(Debug)]
struct ConnState {
    /// Open streams ordered newest-first (mirroring `conn->streams` linked list).
    streams: Vec<StreamState>,
    next_id: u32,
    released: bool,
    destroyed: bool,
    max_send_frame: u32,
    init_send_cwnd: u32,
    send_cwnd: i64,
}

impl ConnState {
    fn new() -> Self {
        Self {
            streams: Vec::new(),
            next_id: 1,
            released: false,
            destroyed: false,
            max_send_frame: VLC_H2_DEFAULT_MAX_FRAME,
            init_send_cwnd: VLC_H2_DEFAULT_INIT_WINDOW,
            send_cwnd: VLC_H2_DEFAULT_INIT_WINDOW as i64,
        }
    }

    fn find_stream_mut(&mut self, id: u32) -> Option<&mut StreamState> {
        self.streams.iter_mut().find(|s| s.id == id)
    }

    fn find_stream(&self, id: u32) -> Option<&StreamState> {
        self.streams.iter().find(|s| s.id == id)
    }
}

struct ConnShared {
    lock: Mutex<ConnState>,
    send_wait: Condvar,
    out: Arc<dyn H2FrameOutput>,
}

impl ConnShared {
    fn queue(&self, frame: Option<VlcH2Frame>) -> Result<(), ()> {
        let f = frame.ok_or(())?;
        self.out.send(f)
    }

    fn queue_prio(&self, frame: Option<VlcH2Frame>) -> Result<(), ()> {
        let f = frame.ok_or(())?;
        self.out.send_prio(f)
    }

    fn stream_error(&self, id: u32, code: u32) -> Result<(), ()> {
        self.queue(VlcH2Frame::rst_stream(id, code))
    }

    fn destroy(&self) {
        let should_destroy = {
            let mut st = match self.lock.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            if st.destroyed {
                false
            } else {
                st.destroyed = true;
                true
            }
        };
        if should_destroy {
            let _ = self.queue(VlcH2Frame::goaway(0, VlcH2Error::NoError as u32));
            self.out.destroy();
        }
    }
}

/// Safe pure-Rust HTTP/2 connection (`struct vlc_h2_conn`).
#[derive(Clone)]
pub struct VlcH2Conn {
    shared: Arc<ConnShared>,
}

/// Safe pure-Rust HTTP/2 stream handle (`struct vlc_h2_stream`).
pub struct VlcH2Stream {
    shared: Arc<ConnShared>,
    id: u32,
    recv_wait: Arc<Condvar>,
    send_wait: Arc<Condvar>,
    closed: bool,
}

impl VlcH2Conn {
    /// Creates an HTTP/2 client connection (`vlc_h2_conn_create`) and queues
    /// the initial `SETTINGS` frame on `out`.
    pub fn create(out: Arc<dyn H2FrameOutput>) -> VlcResult<Self> {
        let shared = Arc::new(ConnShared {
            lock: Mutex::new(ConnState::new()),
            send_wait: Condvar::new(),
            out,
        });

        if shared.queue(VlcH2Frame::settings()).is_err() {
            shared.out.destroy();
            return Err(VlcError::Io("failed to queue initial SETTINGS frame".to_string()));
        }

        Ok(Self { shared })
    }

    /// Opens a new locally-initiated HTTP/2 stream (`vlc_h2_stream_open`),
    /// allocating an odd stream identifier and queuing the request `HEADERS` frame.
    pub fn stream_open(&self, msg: &VlcHttpMsg, has_data: bool) -> VlcResult<VlcH2Stream> {
        let mut st = self
            .shared
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("connection lock poisoned".to_string()))?;

        if st.released {
            return Err(VlcError::InvalidArg("connection already released".to_string()));
        }
        if st.next_id > VLC_H2_MAX_OPEN_STREAM_ID {
            return Err(VlcError::Unsupported(
                "no more HTTP/2 stream identifiers".to_string(),
            ));
        }

        let id = st.next_id;
        let frame = msg
            .to_h2_frame(id, !has_data)
            .ok_or_else(|| VlcError::InvalidArg("failed to encode HEADERS frame".to_string()))?;

        if self.shared.out.send(frame).is_err() {
            return Err(VlcError::Io("failed to queue stream HEADERS".to_string()));
        }

        st.next_id = id.wrapping_add(2);
        let stream_state = StreamState::new(id, st.init_send_cwnd);
        let recv_wait = Arc::clone(&stream_state.recv_wait);
        let send_wait = Arc::clone(&stream_state.send_wait);
        st.streams.insert(0, stream_state);

        Ok(VlcH2Stream {
            shared: Arc::clone(&self.shared),
            id,
            recv_wait,
            send_wait,
            closed: false,
        })
    }

    /// Releases the owner's reference to the connection (`vlc_h2_conn_release`).
    /// If no streams remain open, destroys the connection immediately (sending `GOAWAY`).
    pub fn release(self) {
        let destroy = {
            let mut st = match self.shared.lock.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            if st.released {
                false
            } else {
                st.released = true;
                st.streams.is_empty()
            }
        };
        if destroy {
            self.shared.destroy();
        }
    }

    /// Returns the number of currently open streams.
    pub fn open_stream_count(&self) -> usize {
        self.shared
            .lock
            .lock()
            .map(|st| st.streams.len())
            .unwrap_or(0)
    }

    /// Returns the current connection send congestion window (`send_cwnd`).
    pub fn send_cwnd(&self) -> i64 {
        self.shared
            .lock
            .lock()
            .map(|st| st.send_cwnd)
            .unwrap_or(0)
    }

    /// Returns the current maximum outbound frame payload size (`max_send_frame`).
    pub fn max_send_frame(&self) -> u32 {
        self.shared
            .lock
            .lock()
            .map(|st| st.max_send_frame)
            .unwrap_or(VLC_H2_DEFAULT_MAX_FRAME)
    }

    /// Returns `next_id` (useful for inspecting stream ID exhaustion or GOAWAY state).
    pub fn next_stream_id(&self) -> u32 {
        self.shared
            .lock
            .lock()
            .map(|st| st.next_id)
            .unwrap_or(VLC_H2_NO_NEW_STREAMS_ID)
    }

    /// Returns whether the connection has been destroyed.
    pub fn is_destroyed(&self) -> bool {
        self.shared
            .lock
            .lock()
            .map(|st| st.destroyed)
            .unwrap_or(true)
    }

    /* ----- Parser callbacks mirroring `vlc_h2_parser_callbacks` ----- */

    /// Applies an incoming peer `SETTINGS` parameter (`vlc_h2_setting`).
    pub fn on_setting(&self, id: u16, value: u32) {
        let mut st = match self.shared.lock.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        match VlcH2Setting::from_u16(id) {
            Some(VlcH2Setting::InitialWindowSize) => {
                let delta = value as i64 - st.init_send_cwnd as i64;
                st.init_send_cwnd = value;
                st.send_cwnd = st.send_cwnd.saturating_add(delta);
                self.shared.send_wait.notify_all();
                for s in &mut st.streams {
                    s.send_cwnd = s.send_cwnd.saturating_add(delta);
                    s.send_wait.notify_all();
                }
            }
            Some(VlcH2Setting::MaxFrameSize) => {
                if (VLC_H2_MIN_MAX_FRAME..=VLC_H2_MAX_MAX_FRAME).contains(&value) {
                    st.max_send_frame = value;
                }
            }
            _ => {}
        }
    }

    /// Acknowledges completion of a peer `SETTINGS` frame (`vlc_h2_settings_done`).
    pub fn on_settings_done(&self) -> Result<(), ()> {
        self.shared.queue(VlcH2Frame::settings_ack())
    }

    /// Responds to a peer `PING` frame with a high-priority `PING` ACK (`vlc_h2_ping`).
    pub fn on_ping(&self, opaque: u64) -> Result<(), ()> {
        self.shared.queue_prio(VlcH2Frame::pong(opaque))
    }

    /// Reports a local connection-level error via `GOAWAY` (`vlc_h2_error`).
    pub fn on_error(&self, code: u32) {
        let _ = self.shared.queue(VlcH2Frame::goaway(0, code));
    }

    /// Handles a peer `GOAWAY` frame (`vlc_h2_reset`), preventing new streams and
    /// resetting all open streams with `id > last_seq` using `REFUSED_STREAM`.
    pub fn on_reset(&self, last_seq: u32, _code: u32) -> Result<(), ()> {
        let _ = self
            .shared
            .queue(VlcH2Frame::goaway(0, VlcH2Error::NoError as u32));

        let mut st = match self.shared.lock.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        st.next_id = VLC_H2_NO_NEW_STREAMS_ID;
        for s in &mut st.streams {
            if s.id > last_seq {
                s.recv_end = true;
                s.recv_err = Some(H2StreamErrno::ConnReset);
                s.recv_wait.notify_all();
            }
        }
        Ok(())
    }

    /// Replenishes the connection-level receive window (`vlc_h2_window_status`).
    pub fn on_window_status(&self, rcwd: &mut u32) {
        if *rcwd < VLC_H2_CONN_WINDOW_CREDIT
            && self
                .shared
                .queue_prio(VlcH2Frame::window_update(0, VLC_H2_CONN_WINDOW_CREDIT))
                .is_ok()
        {
            *rcwd = rcwd.saturating_add(VLC_H2_CONN_WINDOW_CREDIT);
        }
    }

    /// Applies a connection-level `WINDOW_UPDATE` (`vlc_h2_window_update`).
    pub fn on_window_update(&self, credit: u32) {
        let mut st = match self.shared.lock.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        st.send_cwnd = st.send_cwnd.saturating_add(credit as i64);
        self.shared.send_wait.notify_all();
    }

    /// Checks whether a stream ID is currently open (`vlc_h2_stream_lookup`).
    pub fn stream_exists(&self, id: u32) -> bool {
        self.shared
            .lock
            .lock()
            .map(|st| st.find_stream(id).is_some())
            .unwrap_or(false)
    }

    /// Sends a local `RST_STREAM` error (`vlc_h2_stream_error`).
    pub fn on_stream_error(&self, id: u32, code: u32) -> Result<(), ()> {
        self.shared.stream_error(id, code)
    }

    /// Delivers decoded headers to an open stream (`vlc_h2_stream_headers`).
    pub fn on_stream_headers(&self, id: u32, hdrs: &[(&str, &str)]) {
        let mut fatal = false;
        {
            let mut st = match self.shared.lock.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            if let Some(s) = st.find_stream_mut(id) {
                s.recv_hdr = None;
                match VlcHttpMsg::from_h2_headers(hdrs) {
                    Some(msg) => {
                        s.recv_hdr = Some(msg);
                    }
                    None => {
                        s.recv_end = true;
                        s.recv_err = Some(H2StreamErrno::Proto);
                        fatal = true;
                    }
                }
                s.recv_wait.notify_one();
            }
        }
        if fatal {
            let _ = self
                .shared
                .stream_error(id, VlcH2Error::ProtocolError as u32);
        }
    }

    /// Delivers an incoming `DATA` frame to an open stream (`vlc_h2_stream_data`),
    /// enforcing `recv_end` (`STREAM_CLOSED`) and `recv_cwnd` (`FLOW_CONTROL_ERROR`).
    pub fn on_stream_data(&self, id: u32, frame: VlcH2Frame) -> Result<(), ()> {
        enum Action {
            None,
            StreamClosed,
            FlowControlError,
        }
        let action = {
            let mut st = match self.shared.lock.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            if let Some(s) = st.find_stream_mut(id) {
                if s.recv_end {
                    Action::StreamClosed
                } else {
                    let len = frame.data_get().len();
                    if len > s.recv_cwnd {
                        s.recv_end = true;
                        s.recv_err = Some(H2StreamErrno::Proto);
                        s.recv_wait.notify_all();
                        Action::FlowControlError
                    } else {
                        s.recv_queue.push_back(frame);
                        s.recv_wait.notify_one();
                        Action::None
                    }
                }
            } else {
                Action::None
            }
        };

        match action {
            Action::None => Ok(()),
            Action::StreamClosed => self
                .shared
                .stream_error(id, VlcH2Error::StreamClosed as u32),
            Action::FlowControlError => self
                .shared
                .stream_error(id, VlcH2Error::FlowControlError as u32),
        }
    }

    /// Marks end-of-stream received from peer (`vlc_h2_stream_end`).
    pub fn on_stream_end(&self, id: u32) {
        let mut st = match self.shared.lock.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if let Some(s) = st.find_stream_mut(id) {
            s.recv_end = true;
            s.recv_wait.notify_all();
        }
    }

    /// Handles a peer `RST_STREAM` (`vlc_h2_stream_reset`).
    pub fn on_stream_reset(&self, id: u32, _code: u32) -> Result<(), ()> {
        let mut st = match self.shared.lock.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if let Some(s) = st.find_stream_mut(id) {
            s.recv_end = true;
            s.recv_err = Some(H2StreamErrno::ConnReset);
            s.recv_wait.notify_all();
        }
        Ok(())
    }

    /// Applies a stream-level `WINDOW_UPDATE` (`vlc_h2_stream_window_update`).
    pub fn on_stream_window_update(&self, id: u32, credit: u32) {
        let mut st = match self.shared.lock.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if let Some(s) = st.find_stream_mut(id) {
            s.send_cwnd = s.send_cwnd.saturating_add(credit as i64);
            s.send_wait.notify_all();
        }
    }

    /// Terminates all open streams on receive-thread exit (`vlc_h2_recv_thread` cleanup).
    pub fn close_all_streams_on_shutdown(&self) {
        let mut st = match self.shared.lock.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        for s in &mut st.streams {
            s.recv_end = true;
            s.recv_err = Some(H2StreamErrno::ConnReset);
            s.recv_wait.notify_all();
        }
    }
}

impl VlcH2Stream {
    /// Returns this stream's 31-bit HTTP/2 stream identifier.
    pub fn id(&self) -> u32 {
        self.id
    }

    /// Interrupts any blocked waiter on this stream (`vlc_h2_stream_wake_up`).
    pub fn interrupt(&self) {
        let mut st = match self.shared.lock.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if let Some(s) = st.find_stream_mut(self.id) {
            s.interrupted = true;
            s.recv_wait.notify_all();
            s.send_wait.notify_all();
        }
        self.shared.send_wait.notify_all();
    }

    /// Waits for response headers (`vlc_h2_stream_wait`).
    pub fn wait_headers(&self) -> Option<VlcHttpMsg> {
        let mut st = self.shared.lock.lock().ok()?;
        if let Some(s) = st.find_stream_mut(self.id) {
            s.interrupted = false;
        }
        loop {
            let (has_hdr, done) = match st.find_stream(self.id) {
                Some(s) => (s.recv_hdr.is_some(), s.recv_end || s.interrupted),
                None => return None,
            };
            if has_hdr || done {
                break;
            }
            st = self.recv_wait.wait(st).ok()?;
        }
        st.find_stream_mut(self.id).and_then(|s| s.recv_hdr.take())
    }

    /// Writes payload bytes as HTTP/2 `DATA` frames (`vlc_h2_stream_write`),
    /// respecting `max_send_frame`, stream `send_cwnd`, and connection `send_cwnd`.
    pub fn write(&self, data: &[u8], eos: bool) -> VlcResult<usize> {
        if data.is_empty() && !eos {
            return Ok(0);
        }

        let mut st = self
            .shared
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("connection lock poisoned".to_string()))?;

        if let Some(s) = st.find_stream_mut(self.id) {
            s.interrupted = false;
        }

        let mut offset = 0usize;
        let mut err: Option<H2StreamErrno> = None;

        loop {
            let remaining = data.len() - offset;
            let mut size = remaining.min(st.max_send_frame as usize);

            let (stream_cwnd, interrupted) = match st.find_stream(self.id) {
                Some(s) => (s.send_cwnd, s.interrupted),
                None => {
                    err = Some(H2StreamErrno::ConnReset);
                    break;
                }
            };

            let avail_stream = if stream_cwnd <= 0 {
                0usize
            } else {
                stream_cwnd as usize
            };
            if size > avail_stream {
                size = avail_stream;
            }
            if size == 0 && remaining > 0 {
                if interrupted {
                    err = Some(H2StreamErrno::Intr);
                    break;
                }
                st = self
                    .send_wait
                    .wait(st)
                    .map_err(|_| VlcError::Generic("connection lock poisoned".to_string()))?;
                continue;
            }

            let avail_conn = if st.send_cwnd <= 0 {
                0usize
            } else {
                st.send_cwnd as usize
            };
            if size > avail_conn {
                size = avail_conn;
            }
            if size == 0 && remaining > 0 {
                if interrupted {
                    err = Some(H2StreamErrno::Intr);
                    break;
                }
                st = self
                    .shared
                    .send_wait
                    .wait(st)
                    .map_err(|_| VlcError::Generic("connection lock poisoned".to_string()))?;
                continue;
            }

            let end = eos && remaining == size;
            let frame = match VlcH2Frame::data(self.id, &data[offset..offset + size], end) {
                Some(f) => f,
                None => {
                    err = Some(H2StreamErrno::NoMem);
                    break;
                }
            };

            if self.shared.out.send(frame).is_err() {
                err = Some(H2StreamErrno::ConnReset);
                break;
            }

            offset += size;
            st.send_cwnd = st.send_cwnd.saturating_sub(size as i64);
            if let Some(s) = st.find_stream_mut(self.id) {
                s.send_cwnd = s.send_cwnd.saturating_sub(size as i64);
            }

            if offset >= data.len() {
                break;
            }
        }

        if offset == 0 {
            if let Some(e) = err {
                return Err(e.into());
            }
        }
        Ok(offset)
    }

    /// Reads the next incoming `DATA` payload (`vlc_h2_stream_read`),
    /// returning `Ok(None)` on clean EOF or `Err(...)` on stream error.
    pub fn read(&self) -> VlcResult<Option<VlcFrame>> {
        let mut st = self
            .shared
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("connection lock poisoned".to_string()))?;

        if let Some(s) = st.find_stream_mut(self.id) {
            s.interrupted = false;
        }

        loop {
            let (has_data, done, recv_err) = match st.find_stream(self.id) {
                Some(s) => (
                    !s.recv_queue.is_empty(),
                    s.recv_end || s.interrupted,
                    s.recv_err,
                ),
                None => return Ok(None),
            };
            if has_data {
                break;
            }
            if done {
                return match recv_err {
                    Some(e) => Err(e.into()),
                    None => Ok(None),
                };
            }
            st = self
                .recv_wait
                .wait(st)
                .map_err(|_| VlcError::Generic("connection lock poisoned".to_string()))?;
        }

        let s = st
            .find_stream_mut(self.id)
            .ok_or_else(|| VlcError::Generic("stream disappeared".to_string()))?;
        let frame = s
            .recv_queue
            .pop_front()
            .ok_or_else(|| VlcError::Generic("receive queue unexpectedly empty".to_string()))?;
        let payload = frame.data_get().to_vec();
        let len = payload.len();

        s.recv_cwnd = s.recv_cwnd.saturating_sub(len);
        let credit = VLC_H2_INIT_WINDOW.saturating_sub(s.recv_cwnd);
        if credit >= (VLC_H2_INIT_WINDOW / 2)
            && self
                .shared
                .queue(VlcH2Frame::window_update(self.id, credit as u32))
                .is_ok()
        {
            s.recv_cwnd = s.recv_cwnd.saturating_add(credit);
        }

        Ok(Some(VlcFrame::new(payload)))
    }

    /// Closes the stream (`vlc_h2_stream_close`), sending `RST_STREAM` (`NO_ERROR` or `CANCEL`)
    /// and destroying the connection if it was already released and this was the last stream.
    pub fn close(mut self, _aborted: bool) {
        self.close_inner();
    }

    fn close_inner(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;

        let (destroy, code) = {
            let mut st = match self.shared.lock.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            let mut code = VlcH2Error::NoError as u32;
            if let Some(pos) = st.streams.iter().position(|s| s.id == self.id) {
                let s = st.streams.remove(pos);
                if s.recv_hdr.is_some() || !s.recv_queue.is_empty() || !s.recv_end {
                    code = VlcH2Error::Cancel as u32;
                }
            }
            let destroy = st.streams.is_empty() && st.released;
            (destroy, code)
        };

        let _ = self.shared.stream_error(self.id, code);
        if destroy {
            self.shared.destroy();
        }
    }
}

impl Drop for VlcH2Stream {
    fn drop(&mut self) {
        self.close_inner();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct ChunkedReader {
        chunks: VecDeque<io::Result<Vec<u8>>>,
    }

    impl H2TlsReader for ChunkedReader {
        fn read_tls(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            while let Some(front) = self.chunks.front_mut() {
                match front {
                    Ok(data) if data.is_empty() => {
                        self.chunks.pop_front();
                    }
                    Ok(data) => {
                        let n = buf.len().min(data.len());
                        buf[..n].copy_from_slice(&data[..n]);
                        data.drain(..n);
                        return Ok(n);
                    }
                    Err(_) => {
                        let err = self.chunks.pop_front().expect("front exists").unwrap_err();
                        return Err(err);
                    }
                }
            }
            Ok(0)
        }
    }

    #[test]
    fn error_and_setting_tables_match_rfc() {
        assert_eq!(vlc_h2_strerror(VlcH2Error::NoError as u32), "No error");
        assert_eq!(
            vlc_h2_strerror(VlcH2Error::FlowControlError as u32),
            "Flow control error"
        );
        assert_eq!(vlc_h2_strerror(0x9999), "Unknown error");
        assert_eq!(
            vlc_h2_setting_name(VlcH2Setting::InitialWindowSize as u16),
            "Initial window size"
        );
        assert_eq!(
            vlc_h2_setting_name(VlcH2Setting::MaxFrameSize as u16),
            "Max frame size"
        );
        assert_eq!(vlc_h2_setting_name(0xffff), "Unknown setting");
    }

    #[test]
    fn stream_lifecycle_headers_data_window_and_release() {
        let out = Arc::new(BufferedH2Output::new());
        let conn = VlcH2Conn::create(out.clone()).expect("conn create");

        // Initial SETTINGS frame queued on creation.
        let init_frame = out.pop_next().expect("initial settings");
        assert_eq!(init_frame.frame.frame_type(), VlcH2FrameType::Settings as u8);
        assert!(!init_frame.priority);

        let req = VlcHttpMsg::from_h2_headers(&[(":method", "GET"), (":path", "/test")]).unwrap();
        let s1 = conn.stream_open(&req, false).expect("stream 1");
        assert_eq!(s1.id(), 1);
        assert!(conn.stream_exists(1));
        assert_eq!(conn.next_stream_id(), 3);

        let hdr_frame = out.pop_next().expect("headers frame");
        assert_eq!(hdr_frame.frame.frame_type(), VlcH2FrameType::Headers as u8);
        assert_eq!(hdr_frame.frame.stream_id(), 1);
        assert_eq!(hdr_frame.frame.flags() & 0x01, 0x01); // EOS because has_data=false

        conn.on_stream_headers(1, &[(":status", "200"), ("content-type", "text/plain")]);
        let resp = s1.wait_headers().expect("response headers");
        assert_eq!(resp.headers[0], (":status".to_string(), "200".to_string()));

        // Push DATA > 50% of VLC_H2_INIT_WINDOW to verify WINDOW_UPDATE credit emission.
        let big_len = (VLC_H2_INIT_WINDOW / 2) + 64;
        let payload = vec![0xab; big_len];
        let data_frame = VlcH2Frame::data(1, &payload, true).unwrap();
        conn.on_stream_data(1, data_frame).expect("stream data");
        conn.on_stream_end(1);

        let read_blk = s1.read().expect("read ok").expect("data frame");
        assert_eq!(read_blk.data.len(), big_len);
        assert!(s1.read().expect("eof ok").is_none());

        let win_upd = out.pop_next().expect("window update");
        assert_eq!(win_upd.frame.frame_type(), VlcH2FrameType::WindowUpdate as u8);
        assert_eq!(win_upd.frame.stream_id(), 1);

        // Release connection while stream is open -> not destroyed yet; closing last stream destroys it.
        conn.clone().release();
        assert!(!conn.is_destroyed());

        s1.close(false);
        assert!(conn.is_destroyed());

        let rst = out.pop_next().expect("rst_stream");
        assert_eq!(rst.frame.frame_type(), VlcH2FrameType::RstStream as u8);
        let goaway = out.pop_next().expect("goaway");
        assert_eq!(goaway.frame.frame_type(), VlcH2FrameType::Goaway as u8);
    }

    #[test]
    fn settings_flow_control_and_goaway_reset() {
        let out = Arc::new(BufferedH2Output::new());
        let conn = VlcH2Conn::create(out.clone()).expect("conn create");
        let _ = out.pop_next();

        let req = VlcHttpMsg::from_h2_headers(&[(":method", "POST")]).unwrap();
        let s1 = conn.stream_open(&req, true).unwrap();
        let s3 = conn.stream_open(&req, true).unwrap();
        let _ = out.pop_next();
        let _ = out.pop_next();

        // Update MAX_FRAME_SIZE and INITIAL_WINDOW_SIZE (shrinking by 535 bytes).
        conn.on_setting(VlcH2Setting::MaxFrameSize as u16, 32_768);
        assert_eq!(conn.max_send_frame(), 32_768);
        conn.on_setting(VlcH2Setting::MaxFrameSize as u16, 1024); // Out of range, ignored.
        assert_eq!(conn.max_send_frame(), 32_768);

        conn.on_setting(VlcH2Setting::InitialWindowSize as u16, 65_000);
        assert_eq!(conn.send_cwnd(), 65_000);

        // Write 10 bytes on stream 1 with EOS.
        let written = s1.write(b"hello-http", true).expect("write succeeds");
        assert_eq!(written, 10);
        let sent = out.pop_next().expect("data sent");
        assert_eq!(sent.frame.frame_type(), VlcH2FrameType::Data as u8);
        assert_eq!(sent.frame.data_get(), b"hello-http");
        assert_eq!(sent.frame.flags() & 0x01, 0x01);

        // Priority PING ACK and connection window maintenance.
        conn.on_ping(0x0102_0304_0506_0708).unwrap();
        let mut rcwd = 100u32;
        conn.on_window_status(&mut rcwd);
        assert_eq!(rcwd, 100 + VLC_H2_CONN_WINDOW_CREDIT);

        let prio_pong = out.pop_next().expect("pong");
        assert!(prio_pong.priority);
        assert_eq!(prio_pong.frame.frame_type(), VlcH2FrameType::Ping as u8);

        // GOAWAY with last_seq=1 leaves stream 1 intact and resets stream 3.
        conn.on_reset(1, VlcH2Error::NoError as u32).unwrap();
        assert_eq!(conn.next_stream_id(), VLC_H2_NO_NEW_STREAMS_ID);
        assert!(s3.read().is_err());

        s1.close(false);
        s3.close(false);
        conn.release();
    }

    #[test]
    fn frame_recv_handles_interrupted_and_fragmented_tls_reads() {
        let frame = VlcH2Frame::data(5, b"vlc-rust-h2", true).unwrap();
        let raw = frame.data.clone();

        let mut reader = ChunkedReader {
            chunks: VecDeque::from(vec![
                Ok(raw[..4].to_vec()),
                Err(io::Error::new(io::ErrorKind::Interrupted, "eintr")),
                Ok(raw[4..9].to_vec()),
                Err(io::Error::new(io::ErrorKind::WouldBlock, "eagain")),
                Ok(raw[9..].to_vec()),
            ]),
        };

        let received = vlc_h2_frame_recv(&mut reader).expect("decoded frame");
        assert_eq!(received.stream_id(), 5);
        assert_eq!(received.data_get(), b"vlc-rust-h2");
        assert_eq!(received.flags() & 0x01, 0x01);

        // Fewer than 3 bytes returns None.
        let mut short_reader = ChunkedReader {
            chunks: VecDeque::from(vec![Ok(vec![0x00, 0x01])]),
        };
        assert!(vlc_h2_frame_recv(&mut short_reader).is_none());
    }
}
