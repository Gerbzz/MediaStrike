//! Pure-Rust port of `videolan/vlc` `modules/access/http/h2conn_test.c`.
//!
//! Upstream source: `modules/access/http/h2conn_test.c` (HTTP/2 connection tests).
//! Original copyright (C) 2015 Rémi Denis-Courmont.
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later, matching upstream VLC provenance.
//!
//! This module is 100% self-contained safe pure Rust using `std` and `crate::prelude::*`,
//! providing an in-memory HTTP/2 frame codec, connection/stream state machine, and the full
//! deterministic test harness ported from `h2conn_test.c`.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use crate::prelude::*;

/// Upstream module name (`vlc_module_name`).
pub const VLC_MODULE_NAME: &str = "test_h2conn";

/// HTTP/2 client connection preface (RFC 7540 Section 3.5, 24 bytes).
pub const VLC_H2_PREFACE: &[u8; 24] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

/// Default maximum HTTP/2 frame payload size (`VLC_H2_DEFAULT_MAX_FRAME`).
pub const VLC_H2_DEFAULT_MAX_FRAME: u32 = 16_384;

/// Configured maximum HTTP/2 frame payload size (`VLC_H2_MAX_FRAME`).
pub const VLC_H2_MAX_FRAME: u32 = 1_048_576;

/// Initial stream receive congestion window (`VLC_H2_INIT_WINDOW`).
pub const VLC_H2_INIT_WINDOW: usize = 1_048_575;

/// Default protocol initial window size (`VLC_H2_DEFAULT_INIT_WINDOW`).
pub const VLC_H2_DEFAULT_INIT_WINDOW: u32 = 65_535;

/// Maximum valid 31-bit HTTP/2 stream identifier.
pub const VLC_H2_MAX_STREAM_ID: u32 = 0x7fff_ffff;

/// HTTP/2 frame flags.
pub mod frame_flags {
    pub const NONE: u8 = 0x00;
    pub const END_STREAM: u8 = 0x01;
    pub const ACK: u8 = 0x01;
    pub const END_HEADERS: u8 = 0x04;
}

/// HTTP/2 frame types matching the anonymous enum in `h2conn_test.c`.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum H2FrameType {
    Data = 0,
    Headers = 1,
    Priority = 2,
    RstStream = 3,
    Settings = 4,
    PushPromise = 5,
    Ping = 6,
    Goaway = 7,
    WindowUpdate = 8,
    Continuation = 9,
}

impl TryFrom<u8> for H2FrameType {
    type Error = VlcError;

    fn try_from(value: u8) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Data),
            1 => Ok(Self::Headers),
            2 => Ok(Self::Priority),
            3 => Ok(Self::RstStream),
            4 => Ok(Self::Settings),
            5 => Ok(Self::PushPromise),
            6 => Ok(Self::Ping),
            7 => Ok(Self::Goaway),
            8 => Ok(Self::WindowUpdate),
            9 => Ok(Self::Continuation),
            other => Err(VlcError::InvalidArg(format!(
                "unknown HTTP/2 frame type: {other}"
            ))),
        }
    }
}

/// HTTP/2 error codes (`enum vlc_h2_error`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum H2Error {
    NoError = 0,
    ProtocolError = 1,
    InternalError = 2,
    FlowControlError = 3,
    SettingsTimeout = 4,
    StreamClosed = 5,
    FrameSizeError = 6,
    RefusedStream = 7,
    Cancel = 8,
    CompressionError = 9,
    ConnectError = 10,
    EnhanceYourCalm = 11,
    InadequateSecurity = 12,
    Http11Required = 13,
}

impl H2Error {
    /// Returns a human-readable name matching `vlc_h2_strerror`.
    pub const fn strerror(self) -> &'static str {
        match self {
            Self::NoError => "NO_ERROR",
            Self::ProtocolError => "PROTOCOL_ERROR",
            Self::InternalError => "INTERNAL_ERROR",
            Self::FlowControlError => "FLOW_CONTROL_ERROR",
            Self::SettingsTimeout => "SETTINGS_TIMEOUT",
            Self::StreamClosed => "STREAM_CLOSED",
            Self::FrameSizeError => "FRAME_SIZE_ERROR",
            Self::RefusedStream => "REFUSED_STREAM",
            Self::Cancel => "CANCEL",
            Self::CompressionError => "COMPRESSION_ERROR",
            Self::ConnectError => "CONNECT_ERROR",
            Self::EnhanceYourCalm => "ENHANCE_YOUR_CALM",
            Self::InadequateSecurity => "INADEQUATE_SECURITY",
            Self::Http11Required => "HTTP_1_1_REQUIRED",
        }
    }

    pub const fn from_code(code: u32) -> Option<Self> {
        match code {
            0 => Some(Self::NoError),
            1 => Some(Self::ProtocolError),
            2 => Some(Self::InternalError),
            3 => Some(Self::FlowControlError),
            4 => Some(Self::SettingsTimeout),
            5 => Some(Self::StreamClosed),
            6 => Some(Self::FrameSizeError),
            7 => Some(Self::RefusedStream),
            8 => Some(Self::Cancel),
            9 => Some(Self::CompressionError),
            10 => Some(Self::ConnectError),
            11 => Some(Self::EnhanceYourCalm),
            12 => Some(Self::InadequateSecurity),
            13 => Some(Self::Http11Required),
            _ => None,
        }
    }
}

/// HTTP/2 settings identifiers (`enum vlc_h2_setting`).
#[repr(u16)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum H2Setting {
    HeaderTableSize = 0x0001,
    EnablePush = 0x0002,
    MaxConcurrentStreams = 0x0003,
    InitialWindowSize = 0x0004,
    MaxFrameSize = 0x0005,
    MaxHeaderListSize = 0x0006,
}

/// Serialized HTTP/2 frame (`struct vlc_h2_frame`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct H2Frame {
    data: Vec<u8>,
}

impl H2Frame {
    /// Builds a raw HTTP/2 frame with a 9-byte header and payload.
    pub fn new(
        frame_type: H2FrameType,
        flags: u8,
        stream_id: u32,
        payload: &[u8],
    ) -> VlcResult<Self> {
        let len = payload.len();
        if len > 0x00ff_ffff {
            return Err(VlcError::InvalidArg(format!(
                "HTTP/2 frame payload too large: {len}"
            )));
        }
        let sid = stream_id & VLC_H2_MAX_STREAM_ID;
        let mut data = Vec::with_capacity(9 + len);
        data.push(((len >> 16) & 0xff) as u8);
        data.push(((len >> 8) & 0xff) as u8);
        data.push((len & 0xff) as u8);
        data.push(frame_type as u8);
        data.push(flags);
        data.extend_from_slice(&sid.to_be_bytes());
        data.extend_from_slice(payload);
        Ok(Self { data })
    }

    /// Wraps already-serialized frame bytes (header + payload).
    pub fn from_raw(data: Vec<u8>) -> VlcResult<Self> {
        if data.len() < 9 {
            return Err(VlcError::InvalidArg(
                "HTTP/2 frame shorter than 9-byte header".to_owned(),
            ));
        }
        let declared = ((data[0] as usize) << 16) | ((data[1] as usize) << 8) | (data[2] as usize);
        if data.len() != 9 + declared {
            return Err(VlcError::InvalidArg(format!(
                "HTTP/2 frame length mismatch: header declares {declared}, buffer has {}",
                data.len() - 9
            )));
        }
        Ok(Self { data })
    }

    /// Encodes a `HEADERS` frame using literal header fields without indexing (`vlc_h2_frame_headers`).
    pub fn headers(
        stream_id: u32,
        mtu: u32,
        eos: bool,
        headers: &[(&str, &str)],
    ) -> VlcResult<Self> {
        let mut payload = Vec::new();
        for &(name, value) in headers {
            // Literal Header Field without Indexing - New Name (RFC 7541 Section 6.2.2)
            payload.push(0x00);
            encode_hpack_str(&mut payload, name.as_bytes())?;
            encode_hpack_str(&mut payload, value.as_bytes())?;
        }
        if payload.len() > mtu as usize {
            return Err(VlcError::InvalidArg(format!(
                "header block ({}) exceeds mtu ({mtu})",
                payload.len()
            )));
        }
        let mut flags = frame_flags::END_HEADERS;
        if eos {
            flags |= frame_flags::END_STREAM;
        }
        Self::new(H2FrameType::Headers, flags, stream_id, &payload)
    }

    /// Encodes a `DATA` frame (`vlc_h2_frame_data`).
    pub fn data(stream_id: u32, payload: &[u8], eos: bool) -> VlcResult<Self> {
        let flags = if eos {
            frame_flags::END_STREAM
        } else {
            frame_flags::NONE
        };
        Self::new(H2FrameType::Data, flags, stream_id, payload)
    }

    /// Encodes a `RST_STREAM` frame (`vlc_h2_frame_rst_stream`).
    pub fn rst_stream(stream_id: u32, error: H2Error) -> Self {
        let payload = (error as u32).to_be_bytes();
        Self::new(H2FrameType::RstStream, frame_flags::NONE, stream_id, &payload)
            .expect("4-byte RST_STREAM payload always fits")
    }

    /// Encodes an initial `SETTINGS` frame (`vlc_h2_frame_settings`).
    pub fn settings() -> Self {
        let mut payload = Vec::with_capacity(18);
        push_setting(&mut payload, H2Setting::EnablePush, 0);
        push_setting(
            &mut payload,
            H2Setting::InitialWindowSize,
            VLC_H2_INIT_WINDOW as u32,
        );
        push_setting(&mut payload, H2Setting::MaxFrameSize, VLC_H2_MAX_FRAME);
        Self::new(H2FrameType::Settings, frame_flags::NONE, 0, &payload)
            .expect("SETTINGS payload always fits")
    }

    /// Encodes a `SETTINGS` ACK frame (`vlc_h2_frame_settings_ack`).
    pub fn settings_ack() -> Self {
        Self::new(H2FrameType::Settings, frame_flags::ACK, 0, &[])
            .expect("empty SETTINGS ACK payload always fits")
    }

    /// Encodes a `PING` frame (`vlc_h2_frame_ping`).
    pub fn ping(opaque: u64) -> Self {
        let payload = opaque.to_be_bytes();
        Self::new(H2FrameType::Ping, frame_flags::NONE, 0, &payload)
            .expect("8-byte PING payload always fits")
    }

    /// Encodes a `PING` ACK / pong frame (`vlc_h2_frame_pong`).
    pub fn pong(opaque: u64) -> Self {
        let payload = opaque.to_be_bytes();
        Self::new(H2FrameType::Ping, frame_flags::ACK, 0, &payload)
            .expect("8-byte PONG payload always fits")
    }

    /// Encodes a `GOAWAY` frame (`vlc_h2_frame_goaway`).
    pub fn goaway(last_stream_id: u32, error: H2Error) -> Self {
        let mut payload = Vec::with_capacity(8);
        payload.extend_from_slice(&(last_stream_id & VLC_H2_MAX_STREAM_ID).to_be_bytes());
        payload.extend_from_slice(&(error as u32).to_be_bytes());
        Self::new(H2FrameType::Goaway, frame_flags::NONE, 0, &payload)
            .expect("8-byte GOAWAY payload always fits")
    }

    /// Encodes a `WINDOW_UPDATE` frame (`vlc_h2_frame_window_update`).
    pub fn window_update(stream_id: u32, credit: u32) -> Self {
        let payload = (credit & VLC_H2_MAX_STREAM_ID).to_be_bytes();
        Self::new(
            H2FrameType::WindowUpdate,
            frame_flags::NONE,
            stream_id,
            &payload,
        )
        .expect("4-byte WINDOW_UPDATE payload always fits")
    }

    /// Total serialized frame length including the 9-byte header (`vlc_h2_frame_size`).
    pub fn size(&self) -> usize {
        self.data.len()
    }

    /// Payload length in bytes.
    pub fn payload_len(&self) -> usize {
        self.data.len().saturating_sub(9)
    }

    /// Frame type byte decoded as `H2FrameType`.
    pub fn frame_type(&self) -> VlcResult<H2FrameType> {
        H2FrameType::try_from(self.data[3])
    }

    /// Frame flags byte.
    pub fn flags(&self) -> u8 {
        self.data[4]
    }

    /// 31-bit stream identifier.
    pub fn stream_id(&self) -> u32 {
        u32::from_be_bytes([self.data[5], self.data[6], self.data[7], self.data[8]])
            & VLC_H2_MAX_STREAM_ID
    }

    /// Frame payload slice (`vlc_h2_frame_data_get`).
    pub fn payload(&self) -> &[u8] {
        &self.data[9..]
    }

    /// Full serialized frame wire bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }
}

fn push_setting(buf: &mut Vec<u8>, id: H2Setting, val: u32) {
    buf.extend_from_slice(&(id as u16).to_be_bytes());
    buf.extend_from_slice(&val.to_be_bytes());
}

fn encode_hpack_int(buf: &mut Vec<u8>, prefix_bits: u8, value: usize) {
    let max_prefix = (1usize << prefix_bits) - 1;
    if value < max_prefix {
        buf.push(value as u8);
        return;
    }
    buf.push(max_prefix as u8);
    let mut rem = value - max_prefix;
    while rem >= 128 {
        buf.push(((rem & 0x7f) | 0x80) as u8);
        rem >>= 7;
    }
    buf.push(rem as u8);
}

fn decode_hpack_int(input: &[u8], pos: &mut usize, prefix_bits: u8) -> VlcResult<usize> {
    if *pos >= input.len() {
        return Err(VlcError::InvalidArg("truncated HPACK integer".to_owned()));
    }
    let mask = (1u8 << prefix_bits) - 1;
    let first = input[*pos] & mask;
    *pos += 1;
    if first < mask {
        return Ok(first as usize);
    }
    let mut val = mask as usize;
    let mut shift = 0u32;
    loop {
        if *pos >= input.len() {
            return Err(VlcError::InvalidArg(
                "truncated HPACK integer continuation".to_owned(),
            ));
        }
        let b = input[*pos];
        *pos += 1;
        val = val
            .checked_add(((b & 0x7f) as usize) << shift)
            .ok_or_else(|| VlcError::InvalidArg("HPACK integer overflow".to_owned()))?;
        if (b & 0x80) == 0 {
            return Ok(val);
        }
        shift += 7;
        if shift > 28 {
            return Err(VlcError::InvalidArg("HPACK integer too large".to_owned()));
        }
    }
}

fn encode_hpack_str(buf: &mut Vec<u8>, bytes: &[u8]) -> VlcResult<()> {
    // Plain (uncompressed, H=0) HPACK string literal.
    encode_hpack_int(buf, 7, bytes.len());
    buf.extend_from_slice(bytes);
    Ok(())
}

fn decode_hpack_str(input: &[u8], pos: &mut usize) -> VlcResult<String> {
    if *pos >= input.len() {
        return Err(VlcError::InvalidArg("truncated HPACK string".to_owned()));
    }
    if (input[*pos] & 0x80) != 0 {
        return Err(VlcError::Unsupported(
            "Huffman-encoded HPACK strings are not used in this test module".to_owned(),
        ));
    }
    let len = decode_hpack_int(input, pos, 7)?;
    if *pos + len > input.len() {
        return Err(VlcError::InvalidArg(
            "truncated HPACK string payload".to_owned(),
        ));
    }
    let s = std::str::from_utf8(&input[*pos..*pos + len])
        .map_err(|_| VlcError::InvalidArg("non-UTF8 header field".to_owned()))?
        .to_owned();
    *pos += len;
    Ok(s)
}

fn decode_header_block(payload: &[u8]) -> VlcResult<Vec<(String, String)>> {
    let mut pos = 0usize;
    let mut out = Vec::new();
    while pos < payload.len() {
        let marker = payload[pos];
        if marker != 0x00 {
            return Err(VlcError::Unsupported(format!(
                "unsupported HPACK header representation: 0x{marker:02x}"
            )));
        }
        pos += 1;
        let name = decode_hpack_str(payload, &mut pos)?;
        let value = decode_hpack_str(payload, &mut pos)?;
        out.push((name, value));
    }
    Ok(out)
}

/// Read outcome from an HTTP/2 stream (`block_t *` / `NULL` / `vlc_http_error`).
#[derive(Debug, Clone, PartialEq)]
pub enum StreamRead {
    Data(VlcFrame),
    Eos,
    Error,
}

/// HTTP request/response message (`struct vlc_http_msg`).
#[derive(Debug)]
pub struct HttpMsg {
    status: Option<u16>,
    method: Option<String>,
    scheme: Option<String>,
    authority: Option<String>,
    path: Option<String>,
    headers: Vec<(String, String)>,
    stream: Option<H2StreamHandle>,
}

impl HttpMsg {
    /// Creates an HTTP request (`vlc_http_req_create`).
    pub fn req_create(method: &str, scheme: &str, authority: &str, path: &str) -> Self {
        Self {
            status: None,
            method: Some(method.to_owned()),
            scheme: Some(scheme.to_owned()),
            authority: Some(authority.to_owned()),
            path: Some(path.to_owned()),
            headers: Vec::new(),
            stream: None,
        }
    }

    /// Creates an HTTP response (`vlc_http_resp_create`).
    pub fn resp_create(status: u16) -> Self {
        Self {
            status: Some(status),
            method: None,
            scheme: None,
            authority: None,
            path: None,
            headers: Vec::new(),
            stream: None,
        }
    }

    /// Adds a header field (`vlc_http_msg_add_header`).
    pub fn add_header(&mut self, name: &str, value: &str) {
        self.headers
            .push((name.to_ascii_lowercase(), value.to_owned()));
    }

    /// Sets the `User-Agent` (for requests) or `Server` (for responses) header (`vlc_http_msg_add_agent`).
    pub fn add_agent(&mut self, agent: &str) {
        let field = if self.status.is_some() {
            "server"
        } else {
            "user-agent"
        };
        self.add_header(field, agent);
    }

    /// Looks up a header field case-insensitively (`vlc_http_msg_get_header`).
    pub fn get_header(&self, name: &str) -> Option<&str> {
        let needle = name.to_ascii_lowercase();
        self.headers
            .iter()
            .rev()
            .find(|(k, _)| k == &needle)
            .map(|(_, v)| v.as_str())
    }

    /// Returns the HTTP response status code, or `None` for requests (`vlc_http_msg_get_status`).
    pub fn get_status(&self) -> Option<u16> {
        self.status
    }

    /// Returns the request method (`vlc_http_msg_get_method`).
    pub fn get_method(&self) -> Option<&str> {
        self.method.as_deref()
    }

    /// Returns the request scheme (`vlc_http_msg_get_scheme`).
    pub fn get_scheme(&self) -> Option<&str> {
        self.scheme.as_deref()
    }

    /// Returns the request authority (`vlc_http_msg_get_authority`).
    pub fn get_authority(&self) -> Option<&str> {
        self.authority.as_deref()
    }

    /// Returns the request path (`vlc_http_msg_get_path`).
    pub fn get_path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    /// Serializes this message into an HTTP/2 `HEADERS` frame (`vlc_http_msg_h2_frame`).
    pub fn to_h2_frame(&self, stream_id: u32, eos: bool) -> VlcResult<H2Frame> {
        let mut pairs: Vec<(&str, &str)> = Vec::new();
        let status_str;
        if let Some(code) = self.status {
            status_str = code.to_string();
            pairs.push((":status", &status_str));
        } else {
            if let Some(m) = self.method.as_deref() {
                pairs.push((":method", m));
            }
            if let Some(s) = self.scheme.as_deref() {
                pairs.push((":scheme", s));
            }
            if let Some(a) = self.authority.as_deref() {
                pairs.push((":authority", a));
            }
            if let Some(p) = self.path.as_deref() {
                pairs.push((":path", p));
            }
        }
        for (k, v) in &self.headers {
            pairs.push((k.as_str(), v.as_str()));
        }
        H2Frame::headers(stream_id, VLC_H2_DEFAULT_MAX_FRAME, eos, &pairs)
    }

    /// Parses an HTTP/2 header list into an `HttpMsg` (`vlc_http_msg_h2_headers`).
    pub fn from_h2_headers(headers: &[(String, String)]) -> VlcResult<Self> {
        let mut msg = Self {
            status: None,
            method: None,
            scheme: None,
            authority: None,
            path: None,
            headers: Vec::new(),
            stream: None,
        };
        for (name, value) in headers {
            match name.as_str() {
                ":status" => {
                    let code: u16 = value.parse().map_err(|_| {
                        VlcError::InvalidArg(format!("invalid :status header: {value}"))
                    })?;
                    msg.status = Some(code);
                }
                ":method" => msg.method = Some(value.clone()),
                ":scheme" => msg.scheme = Some(value.clone()),
                ":authority" => msg.authority = Some(value.clone()),
                ":path" => msg.path = Some(value.clone()),
                _ => msg.headers.push((name.clone(), value.clone())),
            }
        }
        if msg.status.is_none() && msg.method.is_none() {
            return Err(VlcError::InvalidArg(
                "HTTP/2 header block missing :status and :method".to_owned(),
            ));
        }
        Ok(msg)
    }

    /// Reads the next continuation/final response headers (`vlc_http_msg_iterate`).
    pub fn iterate(mut self) -> Option<Self> {
        let stream = self.stream.take()?;
        stream.get_initial()
    }

    /// Reads the next payload frame from the attached stream (`vlc_http_msg_read`).
    pub fn read(&self) -> StreamRead {
        match &self.stream {
            Some(s) => s.read(),
            None => StreamRead::Eos,
        }
    }

    /// Writes payload data to the attached stream (`vlc_http_msg_write`).
    pub fn write(&self, frame: Option<VlcFrame>, eos: bool) -> VlcResult<()> {
        let stream = self
            .stream
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("message has no attached stream".to_owned()))?;
        let payload = frame.as_ref().map_or(&[][..], |f| f.data.as_slice());
        stream.write(payload, eos)?;
        Ok(())
    }

    /// Destroys the message and closes any attached stream (`vlc_http_msg_destroy`).
    pub fn destroy(mut self) {
        if let Some(s) = self.stream.take() {
            s.close(false);
        }
    }
}

impl Drop for HttpMsg {
    fn drop(&mut self) {
        if let Some(s) = self.stream.take() {
            s.close(false);
        }
    }
}

#[derive(Debug, Default)]
struct DuplexPipe {
    to_peer: VecDeque<u8>,
    from_peer: VecDeque<u8>,
    shutdown: bool,
}

/// External peer endpoint representing `external_tls` from `vlc_tls_SocketPair`.
#[derive(Clone, Debug)]
pub struct H2PeerEndpoint {
    pipe: Rc<RefCell<DuplexPipe>>,
    conn_weak: Option<Rc<RefCell<H2ConnInner>>>,
}

impl H2PeerEndpoint {
    fn new_pair() -> (Self, Rc<RefCell<DuplexPipe>>) {
        let pipe = Rc::new(RefCell::new(DuplexPipe::default()));
        (
            Self {
                pipe: Rc::clone(&pipe),
                conn_weak: None,
            },
            pipe,
        )
    }

    /// Reads exactly `len` bytes emitted by the HTTP/2 connection (`vlc_tls_Read`).
    pub fn read_exact(&self, len: usize) -> VlcResult<Vec<u8>> {
        let mut p = self.pipe.borrow_mut();
        if p.to_peer.len() < len {
            return Err(VlcError::Io(format!(
                "short read: wanted {len} bytes, only {} available",
                p.to_peer.len()
            )));
        }
        let mut out = Vec::with_capacity(len);
        for _ in 0..len {
            if let Some(b) = p.to_peer.pop_front() {
                out.push(b);
            }
        }
        Ok(out)
    }

    /// Sends a serialized frame from the peer into the HTTP/2 connection (`conn_send`).
    pub fn send_frame(&self, frame: H2Frame) -> VlcResult<()> {
        {
            let mut p = self.pipe.borrow_mut();
            if p.shutdown {
                return Err(VlcError::Io("peer endpoint shut down".to_owned()));
            }
            p.from_peer.extend(frame.as_bytes());
        }
        if let Some(conn) = &self.conn_weak {
            H2ConnInner::pump_incoming(conn)?;
        }
        Ok(())
    }

    /// Shuts down the external peer endpoint (`vlc_tls_Shutdown`).
    pub fn shutdown(&self) {
        self.pipe.borrow_mut().shutdown = true;
    }
}

#[derive(Debug)]
struct H2StreamState {
    id: u32,
    recv_end: bool,
    recv_err: bool,
    recv_hdr: Option<HttpMsg>,
    recv_cwnd: usize,
    recv_queue: VecDeque<H2Frame>,
}

impl H2StreamState {
    fn new(id: u32) -> Self {
        Self {
            id,
            recv_end: false,
            recv_err: false,
            recv_hdr: None,
            recv_cwnd: VLC_H2_INIT_WINDOW,
            recv_queue: VecDeque::new(),
        }
    }
}

#[derive(Debug)]
struct H2ConnInner {
    pipe: Rc<RefCell<DuplexPipe>>,
    streams: Vec<H2StreamState>,
    next_id: u32,
    released: bool,
    max_send_frame: u32,
    init_send_cwnd: u32,
    send_cwnd: u64,
}

impl H2ConnInner {
    fn queue_bytes(&self, bytes: &[u8]) {
        let mut p = self.pipe.borrow_mut();
        if !p.shutdown {
            p.to_peer.extend(bytes);
        }
    }

    fn queue_frame(&self, frame: &H2Frame) {
        self.queue_bytes(frame.as_bytes());
    }

    fn stream_error(&self, id: u32, code: H2Error) {
        self.queue_frame(&H2Frame::rst_stream(id, code));
    }

    fn find_stream_mut(&mut self, id: u32) -> Option<&mut H2StreamState> {
        self.streams.iter_mut().find(|s| s.id == id)
    }

    fn pump_incoming(conn_rc: &Rc<RefCell<Self>>) -> VlcResult<()> {
        loop {
            let frame_bytes = {
                let conn = conn_rc.borrow();
                let mut pipe = conn.pipe.borrow_mut();
                if pipe.from_peer.len() < 9 {
                    break;
                }
                let hdr: Vec<u8> = pipe.from_peer.iter().take(9).copied().collect();
                let len = ((hdr[0] as usize) << 16) | ((hdr[1] as usize) << 8) | (hdr[2] as usize);
                if pipe.from_peer.len() < 9 + len {
                    break;
                }
                let mut full = Vec::with_capacity(9 + len);
                for _ in 0..(9 + len) {
                    if let Some(b) = pipe.from_peer.pop_front() {
                        full.push(b);
                    }
                }
                full
            };
            let frame = H2Frame::from_raw(frame_bytes)?;
            conn_rc.borrow_mut().handle_frame(frame)?;
        }
        Ok(())
    }

    fn handle_frame(&mut self, frame: H2Frame) -> VlcResult<()> {
        let ftype = frame.frame_type()?;
        let flags = frame.flags();
        let sid = frame.stream_id();
        let payload = frame.payload();

        match ftype {
            H2FrameType::Settings => {
                if (flags & frame_flags::ACK) == 0 {
                    for chunk in payload.chunks_exact(6) {
                        let id = u16::from_be_bytes([chunk[0], chunk[1]]);
                        let val = u32::from_be_bytes([chunk[2], chunk[3], chunk[4], chunk[5]]);
                        if id == H2Setting::InitialWindowSize as u16 {
                            self.init_send_cwnd = val;
                            self.send_cwnd = val as u64;
                        } else if id == H2Setting::MaxFrameSize as u16
                            && (16_384..=16_777_215).contains(&val)
                        {
                            self.max_send_frame = val;
                        }
                    }
                    self.queue_frame(&H2Frame::settings_ack());
                }
            }
            H2FrameType::Ping => {
                if (flags & frame_flags::ACK) == 0 && payload.len() == 8 {
                    let opaque = u64::from_be_bytes([
                        payload[0], payload[1], payload[2], payload[3], payload[4], payload[5],
                        payload[6], payload[7],
                    ]);
                    self.queue_frame(&H2Frame::pong(opaque));
                }
            }
            H2FrameType::Goaway => {
                if payload.len() >= 4 {
                    let last_seq =
                        u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]])
                            & VLC_H2_MAX_STREAM_ID;
                    self.queue_frame(&H2Frame::goaway(0, H2Error::NoError));
                    // Prevent adding new streams on this end (`conn->next_id = 0x80000000`).
                    self.next_id = VLC_H2_MAX_STREAM_ID + 1;
                    for s in &mut self.streams {
                        if s.id > last_seq {
                            s.recv_end = true;
                            s.recv_err = true;
                        }
                    }
                }
            }
            H2FrameType::WindowUpdate => {
                if payload.len() == 4 {
                    let credit =
                        u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]])
                            & VLC_H2_MAX_STREAM_ID;
                    if sid == 0 {
                        self.send_cwnd = self.send_cwnd.saturating_add(credit as u64);
                    }
                }
            }
            H2FrameType::RstStream => {
                if let Some(s) = self.find_stream_mut(sid) {
                    s.recv_end = true;
                    s.recv_err = true;
                }
                // Unknown/nonexistent stream RST_STREAM is ignored per spec/test.
            }
            H2FrameType::Headers => {
                if let Some(s) = self.find_stream_mut(sid) {
                    let parsed = decode_header_block(payload)?;
                    let msg = HttpMsg::from_h2_headers(&parsed)?;
                    s.recv_hdr = Some(msg);
                    if (flags & frame_flags::END_STREAM) != 0 {
                        s.recv_end = true;
                    }
                } else {
                    self.stream_error(sid, H2Error::StreamClosed);
                }
            }
            H2FrameType::Data => {
                let eos = (flags & frame_flags::END_STREAM) != 0;
                if let Some(s) = self.find_stream_mut(sid) {
                    if s.recv_end {
                        self.stream_error(sid, H2Error::StreamClosed);
                    } else if payload.len() > s.recv_cwnd {
                        s.recv_end = true;
                        s.recv_err = true;
                        self.stream_error(sid, H2Error::FlowControlError);
                    } else {
                        s.recv_queue.push_back(frame);
                        if eos {
                            s.recv_end = true;
                        }
                    }
                } else {
                    self.stream_error(sid, H2Error::StreamClosed);
                }
            }
            H2FrameType::Priority | H2FrameType::PushPromise | H2FrameType::Continuation => {}
        }
        Ok(())
    }
}

/// Handle to an open HTTP/2 stream (`struct vlc_http_stream`).
#[derive(Clone, Debug)]
pub struct H2StreamHandle {
    conn: Rc<RefCell<H2ConnInner>>,
    id: u32,
}

impl H2StreamHandle {
    /// Returns the 31-bit stream ID.
    pub fn id(&self) -> u32 {
        self.id
    }

    /// Reads the next response header block (`vlc_http_stream_read_headers`).
    pub fn read_headers(&self) -> Option<HttpMsg> {
        let mut conn = self.conn.borrow_mut();
        let s = conn.find_stream_mut(self.id)?;
        let mut msg = s.recv_hdr.take()?;
        msg.stream = Some(self.clone());
        Some(msg)
    }

    /// Convenience equivalent to `vlc_http_msg_get_initial(s)`.
    pub fn get_initial(&self) -> Option<HttpMsg> {
        self.read_headers()
    }

    /// Writes payload bytes (`vlc_http_stream_write`).
    pub fn write(&self, data: &[u8], eos: bool) -> VlcResult<usize> {
        if data.is_empty() && !eos {
            return Ok(0);
        }
        let conn = self.conn.borrow();
        let frame = H2Frame::data(self.id, data, eos)?;
        conn.queue_frame(&frame);
        Ok(data.len())
    }

    /// Reads the next data block from the stream (`vlc_http_stream_read`).
    pub fn read(&self) -> StreamRead {
        let mut conn = self.conn.borrow_mut();
        let Some(s) = conn.find_stream_mut(self.id) else {
            return StreamRead::Error;
        };
        if let Some(frame) = s.recv_queue.pop_front() {
            let payload = frame.payload().to_vec();
            let len = payload.len();
            s.recv_cwnd = s.recv_cwnd.saturating_sub(len);
            let credit = VLC_H2_INIT_WINDOW.saturating_sub(s.recv_cwnd);
            if credit >= (VLC_H2_INIT_WINDOW / 2) {
                let id = s.id;
                s.recv_cwnd += credit;
                conn.queue_frame(&H2Frame::window_update(id, credit as u32));
            }
            return StreamRead::Data(VlcFrame::new(payload));
        }
        if s.recv_err {
            StreamRead::Error
        } else if s.recv_end {
            StreamRead::Eos
        } else {
            StreamRead::Error
        }
    }

    /// Closes the stream and emits `RST_STREAM` (`vlc_http_stream_close`).
    pub fn close(self, _abort: bool) {
        let mut conn = self.conn.borrow_mut();
        if let Some(pos) = conn.streams.iter().position(|s| s.id == self.id) {
            let s = conn.streams.remove(pos);
            let code = if s.recv_hdr.is_some() || !s.recv_queue.is_empty() || !s.recv_end {
                H2Error::Cancel
            } else {
                H2Error::NoError
            };
            conn.stream_error(s.id, code);
        }
    }
}

/// HTTP/2 client connection (`struct vlc_h2_conn` / `vlc_http_conn`).
#[derive(Debug)]
pub struct H2Conn {
    inner: Rc<RefCell<H2ConnInner>>,
}

impl H2Conn {
    /// Creates an HTTP/2 connection attached to a duplex pipe (`vlc_h2_conn_create`).
    pub fn create(peer: &mut H2PeerEndpoint) -> Self {
        let inner = Rc::new(RefCell::new(H2ConnInner {
            pipe: Rc::clone(&peer.pipe),
            streams: Vec::new(),
            next_id: 1,
            released: false,
            max_send_frame: VLC_H2_DEFAULT_MAX_FRAME,
            init_send_cwnd: VLC_H2_DEFAULT_INIT_WINDOW,
            send_cwnd: VLC_H2_DEFAULT_INIT_WINDOW as u64,
        }));
        peer.conn_weak = Some(Rc::clone(&inner));
        {
            let guard = inner.borrow();
            guard.queue_bytes(VLC_H2_PREFACE);
            guard.queue_frame(&H2Frame::settings());
        }
        Self { inner }
    }

    /// Opens a new client-initiated stream (`vlc_h2_stream_open`).
    pub fn stream_open(&self, msg: &HttpMsg, has_data: bool) -> Option<H2StreamHandle> {
        let mut conn = self.inner.borrow_mut();
        assert!(!conn.released, "stream_open called after conn release");
        if conn.next_id > VLC_H2_MAX_STREAM_ID {
            return None;
        }
        let id = conn.next_id;
        conn.next_id += 2;
        let frame = msg.to_h2_frame(id, !has_data).ok()?;
        conn.queue_frame(&frame);
        conn.streams.push(H2StreamState::new(id));
        Some(H2StreamHandle {
            conn: Rc::clone(&self.inner),
            id,
        })
    }

    /// Releases the connection handle (`vlc_http_conn_release`).
    pub fn release(self) {
        self.inner.borrow_mut().released = true;
    }

    /// Returns the number of currently open streams on this connection.
    pub fn open_stream_count(&self) -> usize {
        self.inner.borrow().streams.len()
    }

    /// Returns the negotiated maximum outbound frame size.
    pub fn max_send_frame(&self) -> u32 {
        self.inner.borrow().max_send_frame
    }

    /// Returns the current connection-level send congestion window.
    pub fn send_cwnd(&self) -> u64 {
        self.inner.borrow().send_cwnd
    }

    /// Returns the initial stream send congestion window advertised by the peer.
    pub fn init_send_cwnd(&self) -> u32 {
        self.inner.borrow().init_send_cwnd
    }
}

/// Self-contained test harness directly mirroring the static helpers in `h2conn_test.c`.
#[derive(Debug, Default)]
pub struct H2TestHarness {
    conn: Option<H2Conn>,
    external_tls: Option<H2PeerEndpoint>,
}

impl H2TestHarness {
    pub fn new() -> Self {
        Self::default()
    }

    /// `conn_send(f)`
    pub fn conn_send(&self, frame: H2Frame) {
        let tls = self
            .external_tls
            .as_ref()
            .expect("external_tls must be initialized");
        tls.send_frame(frame)
            .expect("external_tls write must succeed");
    }

    /// `conn_expect(wanted)`
    pub fn conn_expect(&self, wanted: H2FrameType) {
        let tls = self
            .external_tls
            .as_ref()
            .expect("external_tls must be initialized");
        loop {
            let hdr = tls.read_exact(9).expect("expected 9-byte HTTP/2 header");
            assert_eq!(hdr[0], 0, "expected payload length < 65536");

            let got = hdr[3];
            assert!(
                wanted as u8 == got || H2FrameType::WindowUpdate as u8 == got,
                "expected frame type {wanted:?} ({}), got {got}",
                wanted as u8
            );

            let len = ((hdr[1] as usize) << 8) | (hdr[2] as usize);
            if len > 0 {
                let payload = tls.read_exact(len).expect("expected frame payload");
                assert_eq!(payload.len(), len);
            }

            if got == wanted as u8 {
                break;
            }
        }
    }

    /// `conn_create()`
    pub fn conn_create(&mut self) {
        let (mut peer, _pipe) = H2PeerEndpoint::new_pair();
        let conn = H2Conn::create(&mut peer);
        self.external_tls = Some(peer);
        self.conn = Some(conn);

        self.conn_send(H2Frame::settings());

        let hello = self
            .external_tls
            .as_ref()
            .unwrap()
            .read_exact(24)
            .expect("expected 24-byte HTTP/2 preface");
        assert_eq!(&hello[..16], b"PRI * HTTP/2.0\r\n");
        assert_eq!(hello.as_slice(), VLC_H2_PREFACE.as_slice());

        self.conn_expect(H2FrameType::Settings);
        self.conn_expect(H2FrameType::Settings);
    }

    /// `conn_destroy()`
    pub fn conn_destroy(&mut self) {
        if let Some(tls) = self.external_tls.take() {
            tls.shutdown();
        }
        if let Some(conn) = self.conn.take() {
            conn.release();
        }
    }

    /// `stream_open(has_data)`
    pub fn stream_open(&self, has_data: bool) -> Option<H2StreamHandle> {
        let verb = if has_data { "POST" } else { "GET" };
        let msg = HttpMsg::req_create(verb, "https", "www.example.com", "/");
        let conn = self.conn.as_ref().expect("conn must be active");
        conn.stream_open(&msg, has_data)
    }

    /// `stream_reply(id, nodata)`
    pub fn stream_reply(&self, id: u32, nodata: bool) {
        let mut msg = HttpMsg::resp_create(200);
        msg.add_agent("VLC-h2-tester");
        let frame = msg
            .to_h2_frame(id, nodata)
            .expect("response header frame must encode");
        self.conn_send(frame);
    }

    /// `stream_continuation(id)`
    pub fn stream_continuation(&self, id: u32) {
        let headers = [(":status", "100")];
        let frame = H2Frame::headers(id, VLC_H2_DEFAULT_MAX_FRAME, false, &headers)
            .expect("100 continuation header frame must encode");
        self.conn_send(frame);
    }

    /// `stream_data(id, str, eos)`
    pub fn stream_data(&self, id: u32, text: &str, eos: bool) {
        let frame =
            H2Frame::data(id, text.as_bytes(), eos).expect("DATA frame must encode");
        self.conn_send(frame);
    }
}

/// Runs the complete `main()` test suite from `modules/access/http/h2conn_test.c`.
pub fn run_h2conn_tests() {
    let mut h = H2TestHarness::new();
    let mut sid: u32 = 0;

    // Basic connect + teardown
    h.conn_create();
    h.conn_destroy();

    // Connect + PING
    h.conn_create();
    h.conn_send(H2Frame::ping(42));
    h.conn_expect(H2FrameType::Ping);

    // Test rejected stream (sid = 1)
    sid = if sid == 0 { 1 } else { sid + 2 };
    let s = h.stream_open(false).expect("stream 1 open");
    h.conn_expect(H2FrameType::Headers);
    h.conn_send(H2Frame::rst_stream(sid, H2Error::RefusedStream));
    assert!(s.read_headers().is_none());
    assert_eq!(s.read(), StreamRead::Error);
    s.close(false);
    h.conn_expect(H2FrameType::RstStream);

    // Test accepted stream (sid = 3)
    sid += 2;
    let s = h.stream_open(false).expect("stream 3 open");
    h.stream_reply(sid, false);
    let m = s.get_initial().expect("initial 200 response");
    m.destroy();

    h.stream_data(3, "Hello ", false); // late data
    h.stream_data(3, "world!", true);

    h.conn_expect(H2FrameType::Headers);
    h.conn_expect(H2FrameType::RstStream);
    h.conn_expect(H2FrameType::RstStream);
    h.conn_expect(H2FrameType::RstStream);

    // Test continuation then accepted stream (sid = 5)
    sid += 2;
    let s = h.stream_open(false).expect("stream 5 open");
    h.stream_continuation(sid);
    let m = s.get_initial().expect("100 continuation");
    assert_eq!(m.get_status(), Some(100));
    h.stream_reply(sid, false);
    let m = m.iterate().expect("200 response after 100");
    h.stream_data(sid, "Hello ", false);
    h.stream_data(sid, "world!", true);
    h.stream_data(sid, "Stray message", false); // data after EOS
    assert!(matches!(m.read(), StreamRead::Data(ref f) if f.data == b"Hello "));
    assert!(matches!(m.read(), StreamRead::Data(ref f) if f.data == b"world!"));
    assert_eq!(m.read(), StreamRead::Eos);
    m.destroy();

    h.conn_expect(H2FrameType::Headers);
    h.conn_expect(H2FrameType::RstStream);
    h.conn_expect(H2FrameType::RstStream);

    // Test accepted stream after continuation (sid = 7, sid2 = 9)
    sid += 2;
    let s = h.stream_open(false).expect("stream 7 open");
    h.stream_continuation(sid);
    h.stream_reply(sid, true);
    sid += 2;
    let s2 = h.stream_open(false).expect("stream 9 open");
    h.stream_reply(sid, true);
    let m2 = s2.get_initial().expect("stream 9 response");
    m2.destroy();
    let m = s.get_initial().expect("stream 7 response");
    assert_eq!(m.get_status(), Some(200));
    assert_eq!(m.read(), StreamRead::Eos);
    m.destroy();

    h.conn_expect(H2FrameType::Headers);
    h.conn_expect(H2FrameType::Headers);
    h.conn_expect(H2FrameType::RstStream);
    h.conn_expect(H2FrameType::RstStream);

    // Test stream with request payload (sid = 11)
    sid += 2;
    let s = h.stream_open(true).expect("stream 11 open");
    h.stream_continuation(sid);
    let m = s.get_initial().expect("100 continuation for POST");
    assert!(m.write(Some(VlcFrame::new(b"Hello world!".to_vec())), false).is_ok());
    assert!(m.write(None, true).is_ok());
    h.stream_reply(sid, false);
    let m = m.iterate().expect("200 response for POST");
    m.destroy();

    h.conn_expect(H2FrameType::Headers);
    h.conn_expect(H2FrameType::Data);
    h.conn_expect(H2FrameType::Data);
    h.conn_expect(H2FrameType::RstStream);

    // Test nonexistent stream reset
    h.conn_send(H2Frame::rst_stream(sid + 100, H2Error::RefusedStream));

    // Test multiple streams in non-LIFO order (sid = 13, 15)
    sid += 2;
    let s = h.stream_open(false).expect("stream 13 open");
    sid += 2;
    let s2 = h.stream_open(false).expect("stream 15 open");
    h.stream_reply(sid, false);
    h.stream_reply(sid - 2, true);
    h.stream_data(sid, "Discarded", false);
    let m = s.get_initial().expect("stream 13 response");
    m.destroy();
    let m = s2.get_initial().expect("stream 15 response");
    m.destroy();

    h.conn_expect(H2FrameType::Headers);
    h.conn_expect(H2FrameType::Headers);
    h.conn_expect(H2FrameType::RstStream);
    h.conn_expect(H2FrameType::RstStream);

    // Test graceful connection termination (sid = 17)
    sid += 2;
    let s = h.stream_open(false).expect("stream 17 open");
    h.conn_send(H2Frame::goaway(sid - 2, H2Error::NoError));
    assert!(s.read_headers().is_none());

    // Test stream after connection shut down
    assert!(h.stream_open(false).is_none());

    // Test releasing connection before stream
    h.conn_destroy();
    s.close(false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_upstream_h2conn_test_suite() {
        run_h2conn_tests();
    }

    #[test]
    fn frame_header_encoding_and_error_strings() {
        let f = H2Frame::data(0x8000_0007, b"abc", true).unwrap();
        assert_eq!(f.size(), 12);
        assert_eq!(f.payload_len(), 3);
        assert_eq!(f.frame_type().unwrap(), H2FrameType::Data);
        assert_eq!(f.flags(), frame_flags::END_STREAM);
        assert_eq!(f.stream_id(), 7);
        assert_eq!(f.payload(), b"abc");

        assert_eq!(H2Error::RefusedStream.strerror(), "REFUSED_STREAM");
        assert_eq!(H2Error::from_code(7), Some(H2Error::RefusedStream));
        assert_eq!(H2Error::from_code(99), None);
    }

    #[test]
    fn header_block_roundtrip_for_request_and_response() {
        let mut req = HttpMsg::req_create("POST", "https", "www.example.com", "/upload");
        req.add_agent("VLC-h2-tester");
        let frame = req.to_h2_frame(1, false).unwrap();
        assert_eq!(frame.frame_type().unwrap(), H2FrameType::Headers);
        assert_eq!(frame.flags() & frame_flags::END_STREAM, 0);

        let decoded = decode_header_block(frame.payload()).unwrap();
        let parsed = HttpMsg::from_h2_headers(&decoded).unwrap();
        assert_eq!(parsed.get_method(), Some("POST"));
        assert_eq!(parsed.get_scheme(), Some("https"));
        assert_eq!(parsed.get_authority(), Some("www.example.com"));
        assert_eq!(parsed.get_path(), Some("/upload"));
        assert_eq!(parsed.get_header("User-Agent"), Some("VLC-h2-tester"));
    }

    #[test]
    fn goaway_rejects_newer_streams_and_blocks_new_opens() {
        let mut h = H2TestHarness::new();
        h.conn_create();

        let s1 = h.stream_open(false).unwrap();
        let s3 = h.stream_open(false).unwrap();
        assert_eq!(s1.id(), 1);
        assert_eq!(s3.id(), 3);

        h.conn_send(H2Frame::goaway(1, H2Error::NoError));
        h.conn_expect(H2FrameType::Headers);
        h.conn_expect(H2FrameType::Headers);
        h.conn_expect(H2FrameType::Goaway);

        // Stream 3 (> last_stream_id 1) was reset by GOAWAY.
        assert_eq!(s3.read(), StreamRead::Error);
        // Opening a new stream after GOAWAY returns None.
        assert!(h.stream_open(false).is_none());

        s1.close(false);
        s3.close(false);
        h.conn_destroy();
    }
}
