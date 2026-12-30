//! Pure-Rust port of `videolan/vlc` `modules/access/http/h2frame_test.c`.
//!
//! HTTP/2 frame formatting and parser state-machine test suite.
//!
//! Upstream provenance:
//! - Source: `modules/access/http/h2frame_test.c` (Copyright (C) 2015 Rémi Denis-Courmont)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#![allow(dead_code)]

use std::fmt;

use crate::prelude::*;

/// Dummy stream identifier used across frame tests (`STREAM_ID`).
pub const STREAM_ID: u32 = 0x7654_3210;

/// Test PING payload value (`PING_VALUE`).
pub const PING_VALUE: u64 = 0x1122_3344_5566_7788;

/// Test DATA payload (`MESSAGE`, matching C `sizeof("Hello world!")` including NUL).
pub const MESSAGE: &[u8] = b"Hello world!\0";

/// Test response headers (`resp_hdrv`).
pub const RESP_HDRV: &[(&str, &str)] = &[
    (":status", "200"),
    ("cache-control", "private"),
    ("date", "Mon, 21 Oct 2013 20:13:22 GMT"),
    ("location", "https://www.example.com"),
    ("content-encoding", "gzip"),
    (
        "set-cookie",
        "foo=ASDJKHQKBZXOQWEOPIUAXQWEOIU; max-age=3600; version=1",
    ),
];

// --- HTTP/2 settings and protocol constants (from h2frame.h) ---

pub const VLC_H2_MAX_HEADER_TABLE: u32 = 4096;
pub const VLC_H2_MAX_STREAMS: u32 = 0;
pub const VLC_H2_INIT_WINDOW: u32 = 1_048_575;
pub const VLC_H2_MAX_FRAME: usize = 1_048_576;
pub const VLC_H2_MAX_HEADER_LIST: u32 = 65_536;

pub const VLC_H2_DEFAULT_MAX_HEADER_TABLE: u32 = 4096;
pub const VLC_H2_DEFAULT_INIT_WINDOW: u32 = 65_535;
pub const VLC_H2_MIN_MAX_FRAME: usize = 16_384;
pub const VLC_H2_DEFAULT_MAX_FRAME: usize = 16_384;
pub const VLC_H2_MAX_MAX_FRAME: usize = 16_777_215;
pub const VLC_H2_MAX_HEADERS: usize = 255;

/// HTTP/2 frame types.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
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

impl VlcH2FrameType {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x0 => Some(Self::Data),
            0x1 => Some(Self::Headers),
            0x2 => Some(Self::Priority),
            0x3 => Some(Self::RstStream),
            0x4 => Some(Self::Settings),
            0x5 => Some(Self::PushPromise),
            0x6 => Some(Self::Ping),
            0x7 => Some(Self::Goaway),
            0x8 => Some(Self::WindowUpdate),
            0x9 => Some(Self::Continuation),
            _ => None,
        }
    }
}

pub const VLC_H2_DATA_END_STREAM: u8 = 0x01;
pub const VLC_H2_DATA_PADDED: u8 = 0x08;

pub const VLC_H2_HEADERS_END_STREAM: u8 = 0x01;
pub const VLC_H2_HEADERS_END_HEADERS: u8 = 0x04;
pub const VLC_H2_HEADERS_PADDED: u8 = 0x08;
pub const VLC_H2_HEADERS_PRIORITY: u8 = 0x20;

pub const VLC_H2_SETTINGS_ACK: u8 = 0x01;
pub const VLC_H2_PUSH_PROMISE_END_HEADERS: u8 = 0x04;
pub const VLC_H2_PUSH_PROMISE_PADDED: u8 = 0x08;
pub const VLC_H2_PING_ACK: u8 = 0x01;
pub const VLC_H2_CONTINUATION_END_HEADERS: u8 = 0x04;

/// HTTP/2 error codes (`enum vlc_h2_error`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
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
    pub fn as_u32(self) -> u32 {
        self as u32
    }
}

/// Human-readable description of an HTTP/2 error code (`vlc_h2_strerror`).
pub fn vlc_h2_strerror(code: u32) -> &'static str {
    match code {
        0x0 => "No error",
        0x1 => "Protocol error",
        0x2 => "Internal error",
        0x3 => "Flow control error",
        0x4 => "Settings time-out",
        0x5 => "Stream closed",
        0x6 => "Frame size error",
        0x7 => "Refused stream",
        0x8 => "Cancellation",
        0x9 => "Compression error",
        0xa => "CONNECT error",
        0xb => "Excessive load",
        0xc => "Inadequate security",
        0xd => "Required HTTP/1.1",
        _ => "Unknown error",
    }
}

/// HTTP/2 settings identifiers (`enum vlc_h2_setting`).
#[repr(u16)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcH2Setting {
    HeaderTableSize = 0x0001,
    EnablePush = 0x0002,
    MaxConcurrentStreams = 0x0003,
    InitialWindowSize = 0x0004,
    MaxFrameSize = 0x0005,
    MaxHeaderListSize = 0x0006,
}

/// Human-readable name of an HTTP/2 setting identifier (`vlc_h2_setting_name`).
pub fn vlc_h2_setting_name(id: u16) -> &'static str {
    match id {
        0x0001 => "Header table size",
        0x0002 => "Enable push",
        0x0003 => "Concurrent streams",
        0x0004 => "Initial window size",
        0x0005 => "Frame size",
        0x0006 => "Header list size",
        _ => "Unknown setting",
    }
}

/// Owned HTTP/2 wire frame (`struct vlc_h2_frame`) with optional chained continuation.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcH2Frame {
    pub next: Option<Box<VlcH2Frame>>,
    pub data: Vec<u8>,
}

impl VlcH2Frame {
    /// Allocates a new 9-byte HTTP/2 frame header followed by `length` zeroed payload bytes.
    pub fn alloc(frame_type: u8, flags: u8, stream_id: u32, length: usize) -> Option<Box<Self>> {
        if (stream_id >> 31) != 0 || length > VLC_H2_MAX_MAX_FRAME {
            return None;
        }
        let mut data = vec![0u8; 9 + length];
        data[0] = ((length >> 16) & 0xff) as u8;
        data[1] = ((length >> 8) & 0xff) as u8;
        data[2] = (length & 0xff) as u8;
        data[3] = frame_type;
        data[4] = flags;
        data[5..9].copy_from_slice(&stream_id.to_be_bytes());
        Some(Box::new(Self { next: None, data }))
    }

    pub fn payload_length(&self) -> usize {
        ((self.data[0] as usize) << 16) | ((self.data[1] as usize) << 8) | (self.data[2] as usize)
    }

    pub fn size(&self) -> usize {
        9 + self.payload_length()
    }

    pub fn frame_type(&self) -> u8 {
        self.data[3]
    }

    pub fn flags(&self) -> u8 {
        self.data[4]
    }

    pub fn stream_id(&self) -> u32 {
        u32::from_be_bytes([self.data[5], self.data[6], self.data[7], self.data[8]]) & 0x7FFF_FFFF
    }

    pub fn payload(&self) -> &[u8] {
        &self.data[9..]
    }

    pub fn payload_mut(&mut self) -> &mut [u8] {
        &mut self.data[9..]
    }
}

pub fn vlc_h2_frame_size(f: &VlcH2Frame) -> usize {
    f.size()
}

/// Extracts DATA frame payload slice, stripping optional padding (`vlc_h2_frame_data_get`).
pub fn vlc_h2_frame_data_get(f: &VlcH2Frame) -> VlcResult<&[u8]> {
    if f.frame_type() != VlcH2FrameType::Data as u8 {
        return Err(VlcError::InvalidArg("frame is not DATA".to_string()));
    }
    let len = f.payload_length();
    let ptr = f.payload();
    if len > ptr.len() {
        return Err(VlcError::InvalidArg("truncated frame buffer".to_string()));
    }
    if (f.flags() & VLC_H2_DATA_PADDED) != 0 {
        if len < 1 {
            return Err(VlcError::InvalidArg("missing pad length".to_string()));
        }
        let pad = ptr[0] as usize;
        if len < 1 + pad {
            return Err(VlcError::InvalidArg("pad exceeds payload".to_string()));
        }
        Ok(&ptr[1..len - pad])
    } else {
        Ok(&ptr[..len])
    }
}

// --- Minimal self-contained HPACK literal encoder/decoder for frame tests ---

fn hpack_encode_int(out: &mut Vec<u8>, prefix_bits: u8, prefix_mask: u8, mut val: usize) {
    let max_prefix = (1usize << prefix_bits) - 1;
    if val < max_prefix {
        out.push(prefix_mask | (val as u8));
        return;
    }
    out.push(prefix_mask | (max_prefix as u8));
    val -= max_prefix;
    while val >= 128 {
        out.push(((val & 0x7f) as u8) | 0x80);
        val >>= 7;
    }
    out.push(val as u8);
}

fn hpack_encode_str(out: &mut Vec<u8>, s: &[u8]) {
    hpack_encode_int(out, 7, 0x00, s.len());
    out.extend_from_slice(s);
}

fn hpack_encode_headers(headers: &[(&str, &str)]) -> Vec<u8> {
    let mut out = Vec::new();
    for &(name, value) in headers {
        // Literal Header Field without Indexing (0x00, new name)
        out.push(0x00);
        hpack_encode_str(&mut out, name.as_bytes());
        hpack_encode_str(&mut out, value.as_bytes());
    }
    out
}

fn hpack_decode_int(buf: &[u8], pos: &mut usize, prefix_bits: u8) -> Result<usize, ()> {
    if *pos >= buf.len() {
        return Err(());
    }
    let max_prefix = (1usize << prefix_bits) - 1;
    let first = (buf[*pos] as usize) & max_prefix;
    *pos += 1;
    if first < max_prefix {
        return Ok(first);
    }
    let mut val = max_prefix;
    let mut shift = 0u32;
    loop {
        if *pos >= buf.len() || shift > 28 {
            return Err(());
        }
        let b = buf[*pos];
        *pos += 1;
        val = val
            .checked_add(((b & 0x7f) as usize) << shift)
            .ok_or(())?;
        if (b & 0x80) == 0 {
            return Ok(val);
        }
        shift += 7;
    }
}

fn hpack_decode_str(buf: &[u8], pos: &mut usize) -> Result<String, ()> {
    if *pos >= buf.len() {
        return Err(());
    }
    let huffman = (buf[*pos] & 0x80) != 0;
    if huffman {
        return Err(());
    }
    let len = hpack_decode_int(buf, pos, 7)?;
    let end = pos.checked_add(len).ok_or(())?;
    if end > buf.len() {
        return Err(());
    }
    let s = std::str::from_utf8(&buf[*pos..end]).map_err(|_| ())?;
    *pos = end;
    Ok(s.to_string())
}

fn hpack_decode_headers(buf: &[u8]) -> Result<Vec<(String, String)>, ()> {
    let mut pos = 0usize;
    let mut out = Vec::new();
    while pos < buf.len() {
        let b = buf[pos];
        if (b & 0x80) != 0 {
            // Indexed representation not emitted by our test encoder; reject invalid index 0.
            let _idx = hpack_decode_int(buf, &mut pos, 7)?;
            return Err(());
        } else if (b & 0x40) != 0 {
            let idx = hpack_decode_int(buf, &mut pos, 6)?;
            if idx != 0 {
                return Err(());
            }
            let name = hpack_decode_str(buf, &mut pos)?;
            let val = hpack_decode_str(buf, &mut pos)?;
            out.push((name, val));
        } else if (b & 0x20) != 0 {
            let _size = hpack_decode_int(buf, &mut pos, 5)?;
        } else {
            let idx = hpack_decode_int(buf, &mut pos, 4)?;
            if idx != 0 {
                return Err(());
            }
            let name = hpack_decode_str(buf, &mut pos)?;
            let val = hpack_decode_str(buf, &mut pos)?;
            out.push((name, val));
        }
        if out.len() > VLC_H2_MAX_HEADERS {
            return Err(());
        }
    }
    Ok(out)
}

// --- Frame constructors (from h2frame.h / h2frame.c) ---

pub fn vlc_h2_frame_headers(
    stream_id: u32,
    mtu: usize,
    eos: bool,
    headers: &[(&str, &str)],
) -> Option<Box<VlcH2Frame>> {
    if mtu == 0 {
        return None;
    }
    let payload = hpack_encode_headers(headers);
    let mut flags = if eos { VLC_H2_HEADERS_END_STREAM } else { 0 };

    if payload.len() <= mtu {
        flags |= VLC_H2_HEADERS_END_HEADERS;
        let mut f = VlcH2Frame::alloc(VlcH2FrameType::Headers as u8, flags, stream_id, payload.len())?;
        f.payload_mut().copy_from_slice(&payload);
        return Some(f);
    }

    let mut head: Option<Box<VlcH2Frame>> = None;

    let mut chunks = payload.chunks(mtu).peekable();
    let mut first = true;
    let mut frames = Vec::new();
    while let Some(chunk) = chunks.next() {
        let is_last = chunks.peek().is_none();
        let frame_type = if first {
            VlcH2FrameType::Headers as u8
        } else {
            VlcH2FrameType::Continuation as u8
        };
        let mut fflags = if first { flags } else { 0 };
        if is_last {
            fflags |= VLC_H2_CONTINUATION_END_HEADERS;
        }
        let mut n = VlcH2Frame::alloc(frame_type, fflags, stream_id, chunk.len())?;
        n.payload_mut().copy_from_slice(chunk);
        frames.push(n);
        first = false;
    }

    while let Some(mut node) = frames.pop() {
        node.next = head;
        head = Some(node);
    }
    head
}

pub fn vlc_h2_frame_data(
    stream_id: u32,
    buf: Option<&[u8]>,
    len: usize,
    eos: bool,
) -> Option<Box<VlcH2Frame>> {
    let flags = if eos { VLC_H2_DATA_END_STREAM } else { 0 };
    let mut f = VlcH2Frame::alloc(VlcH2FrameType::Data as u8, flags, stream_id, len)?;
    if len > 0 {
        let src = buf?;
        if src.len() < len {
            return None;
        }
        f.payload_mut().copy_from_slice(&src[..len]);
    }
    Some(f)
}

pub fn vlc_h2_frame_rst_stream(stream_id: u32, error_code: u32) -> Option<Box<VlcH2Frame>> {
    let mut f = VlcH2Frame::alloc(VlcH2FrameType::RstStream as u8, 0, stream_id, 4)?;
    f.payload_mut().copy_from_slice(&error_code.to_be_bytes());
    Some(f)
}

pub fn vlc_h2_frame_settings() -> Option<Box<VlcH2Frame>> {
    let entries: &[(u16, u32)] = &[
        // HEADER_TABLE_SIZE omitted when equal to VLC_H2_DEFAULT_MAX_HEADER_TABLE (4096)
        (VlcH2Setting::EnablePush as u16, 0),
        (VlcH2Setting::MaxConcurrentStreams as u16, VLC_H2_MAX_STREAMS),
        (VlcH2Setting::InitialWindowSize as u16, VLC_H2_INIT_WINDOW),
        (VlcH2Setting::MaxFrameSize as u16, VLC_H2_MAX_FRAME as u32),
        (VlcH2Setting::MaxHeaderListSize as u16, VLC_H2_MAX_HEADER_LIST),
    ];
    let mut f = VlcH2Frame::alloc(VlcH2FrameType::Settings as u8, 0, 0, entries.len() * 6)?;
    let p = f.payload_mut();
    for (idx, &(id, val)) in entries.iter().enumerate() {
        let off = idx * 6;
        p[off..off + 2].copy_from_slice(&id.to_be_bytes());
        p[off + 2..off + 6].copy_from_slice(&val.to_be_bytes());
    }
    Some(f)
}

pub fn vlc_h2_frame_settings_ack() -> Option<Box<VlcH2Frame>> {
    VlcH2Frame::alloc(
        VlcH2FrameType::Settings as u8,
        VLC_H2_SETTINGS_ACK,
        0,
        0,
    )
}

pub fn vlc_h2_frame_ping(opaque: u64) -> Option<Box<VlcH2Frame>> {
    let mut f = VlcH2Frame::alloc(VlcH2FrameType::Ping as u8, 0, 0, 8)?;
    f.payload_mut().copy_from_slice(&opaque.to_ne_bytes());
    Some(f)
}

pub fn vlc_h2_frame_pong(opaque: u64) -> Option<Box<VlcH2Frame>> {
    let mut f = VlcH2Frame::alloc(VlcH2FrameType::Ping as u8, VLC_H2_PING_ACK, 0, 8)?;
    f.payload_mut().copy_from_slice(&opaque.to_ne_bytes());
    Some(f)
}

pub fn vlc_h2_frame_goaway(last_stream_id: u32, error_code: u32) -> Option<Box<VlcH2Frame>> {
    let mut f = VlcH2Frame::alloc(VlcH2FrameType::Goaway as u8, 0, 0, 8)?;
    let p = f.payload_mut();
    p[0..4].copy_from_slice(&last_stream_id.to_be_bytes());
    p[4..8].copy_from_slice(&error_code.to_be_bytes());
    Some(f)
}

pub fn vlc_h2_frame_window_update(stream_id: u32, credit: u32) -> Option<Box<VlcH2Frame>> {
    if (stream_id >> 31) != 0 {
        return None;
    }
    let mut f = VlcH2Frame::alloc(VlcH2FrameType::WindowUpdate as u8, 0, stream_id, 4)?;
    f.payload_mut().copy_from_slice(&credit.to_be_bytes());
    Some(f)
}

// --- Parser callbacks & state machine (from h2frame.h / h2frame.c) ---

/// Opaque stream handle returned by `stream_lookup`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct StreamToken(pub usize);

/// Callback interface mirroring `struct vlc_h2_parser_cbs`.
pub trait VlcH2ParserCbs {
    fn setting(&mut self, id: u16, value: u32);
    fn settings_done(&mut self) -> i32;
    fn ping(&mut self, opaque: u64) -> i32;
    fn error(&mut self, code: u32);
    fn reset(&mut self, last_seq: u32, code: u32) -> i32;
    fn window_status(&mut self, rcwd: &mut u32);
    fn window_update(&mut self, credit: u32);

    fn stream_lookup(&mut self, id: u32) -> Option<StreamToken>;
    fn stream_error(&mut self, id: u32, code: u32) -> i32;
    fn stream_headers(&mut self, stream: StreamToken, headers: &[(String, String)]);
    fn stream_data(&mut self, stream: StreamToken, frame: Box<VlcH2Frame>) -> i32;
    fn stream_end(&mut self, stream: StreamToken);
    fn stream_reset(&mut self, stream: StreamToken, code: u32) -> i32;
    fn stream_window_update(&mut self, stream: StreamToken, credit: u32);
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum ParserState {
    Preface,
    Generic,
    HeadersBlock,
    Failed,
}

/// HTTP/2 incoming frames parser (`struct vlc_h2_parser`).
pub struct VlcH2Parser<C: VlcH2ParserCbs> {
    pub cbs: C,
    state: ParserState,
    headers_sid: u32,
    headers_eos: bool,
    headers_buf: Vec<u8>,
    rcwd_size: u32,
}

impl<C: VlcH2ParserCbs> VlcH2Parser<C> {
    pub fn init(cbs: C) -> Self {
        Self {
            cbs,
            state: ParserState::Preface,
            headers_sid: 0,
            headers_eos: false,
            headers_buf: Vec::new(),
            rcwd_size: VLC_H2_DEFAULT_INIT_WINDOW,
        }
    }

    fn parse_error(&mut self, code: VlcH2Error) -> i32 {
        self.cbs.error(code.as_u32());
        -1
    }

    fn stream_error(&mut self, id: u32, code: VlcH2Error) -> i32 {
        self.cbs.stream_error(id, code.as_u32())
    }

    fn headers_start(&mut self, sid: u32, eos: bool) {
        assert_ne!(sid, 0);
        assert_eq!(self.headers_sid, 0);
        self.state = ParserState::HeadersBlock;
        self.headers_sid = sid;
        self.headers_eos = eos;
        self.headers_buf.clear();
    }

    fn headers_append(&mut self, data: &[u8]) -> i32 {
        assert_ne!(self.headers_sid, 0);
        if self.headers_buf.len().saturating_add(data.len()) > 65_536 {
            return self.parse_error(VlcH2Error::InternalError);
        }
        self.headers_buf.extend_from_slice(data);
        0
    }

    fn headers_end(&mut self) -> i32 {
        let decoded = match hpack_decode_headers(&self.headers_buf) {
            Ok(h) => h,
            Err(()) => return self.parse_error(VlcH2Error::CompressionError),
        };
        let mut val = 0;
        if let Some(stream) = self.cbs.stream_lookup(self.headers_sid) {
            self.cbs.stream_headers(stream, &decoded);
            if self.headers_eos {
                self.cbs.stream_end(stream);
            }
        } else {
            val = self.stream_error(self.headers_sid, VlcH2Error::RefusedStream);
        }
        self.state = ParserState::Generic;
        self.headers_sid = 0;
        val
    }

    fn parse_frame_data(&mut self, f: Box<VlcH2Frame>, mut len: usize, id: u32) -> i32 {
        let flags = f.flags();
        if id == 0 {
            return self.parse_error(VlcH2Error::ProtocolError);
        }
        if len > VLC_H2_MAX_FRAME {
            return self.stream_error(id, VlcH2Error::FrameSizeError);
        }
        if (flags & VLC_H2_DATA_PADDED) != 0 {
            let payload = f.payload();
            if len < 1 || payload.is_empty() || len < 1 + payload[0] as usize {
                return self.stream_error(id, VlcH2Error::FrameSizeError);
            }
            len -= 1 + payload[0] as usize;
        }
        if len > self.rcwd_size as usize {
            return self.parse_error(VlcH2Error::FlowControlError);
        }
        self.rcwd_size -= len as u32;
        self.cbs.window_status(&mut self.rcwd_size);

        let Some(stream) = self.cbs.stream_lookup(id) else {
            return self.stream_error(id, VlcH2Error::StreamClosed);
        };
        let ret = self.cbs.stream_data(stream, f);
        if (flags & VLC_H2_DATA_END_STREAM) != 0 {
            self.cbs.stream_end(stream);
        }
        ret
    }

    fn parse_frame_headers(&mut self, f: Box<VlcH2Frame>, mut len: usize, id: u32) -> i32 {
        let flags = f.flags();
        let mut offset = 0usize;
        let payload = f.payload();

        if id == 0 {
            return self.parse_error(VlcH2Error::ProtocolError);
        }
        if len > VLC_H2_MAX_FRAME {
            return self.parse_error(VlcH2Error::FrameSizeError);
        }
        if (flags & VLC_H2_HEADERS_PADDED) != 0 {
            if len < 1 || payload.len() <= offset || len < 1 + payload[offset] as usize {
                return self.parse_error(VlcH2Error::FrameSizeError);
            }
            len -= 1 + payload[offset] as usize;
            offset += 1;
        }
        if (flags & VLC_H2_HEADERS_PRIORITY) != 0 {
            if len < 5 {
                return self.parse_error(VlcH2Error::FrameSizeError);
            }
            offset += 5;
            len -= 5;
        }

        let end = offset.saturating_add(len);
        if end > payload.len() {
            return self.parse_error(VlcH2Error::FrameSizeError);
        }

        self.headers_start(id, (flags & VLC_H2_HEADERS_END_STREAM) != 0);
        let mut ret = self.headers_append(&payload[offset..end]);
        if ret == 0 && (flags & VLC_H2_HEADERS_END_HEADERS) != 0 {
            ret = self.headers_end();
        }
        ret
    }

    fn parse_frame_priority(&mut self, _f: Box<VlcH2Frame>, len: usize, id: u32) -> i32 {
        if id == 0 {
            return self.parse_error(VlcH2Error::ProtocolError);
        }
        if len != 5 {
            return self.stream_error(id, VlcH2Error::FrameSizeError);
        }
        0
    }

    fn parse_frame_rst_stream(&mut self, f: Box<VlcH2Frame>, len: usize, id: u32) -> i32 {
        if id == 0 {
            return self.parse_error(VlcH2Error::ProtocolError);
        }
        if len != 4 || f.payload().len() < 4 {
            return self.parse_error(VlcH2Error::FrameSizeError);
        }
        let p = f.payload();
        let code = u32::from_be_bytes([p[0], p[1], p[2], p[3]]);
        match self.cbs.stream_lookup(id) {
            None => 0,
            Some(stream) => self.cbs.stream_reset(stream, code),
        }
    }

    fn parse_frame_settings(&mut self, f: Box<VlcH2Frame>, len: usize, id: u32) -> i32 {
        if id != 0 {
            return self.parse_error(VlcH2Error::ProtocolError);
        }
        if len % 6 != 0 || len > VLC_H2_MAX_FRAME {
            return self.parse_error(VlcH2Error::FrameSizeError);
        }
        if (f.flags() & VLC_H2_SETTINGS_ACK) != 0 {
            if len != 0 {
                return self.parse_error(VlcH2Error::FrameSizeError);
            }
            return 0;
        }
        let p = f.payload();
        if len > p.len() {
            return self.parse_error(VlcH2Error::FrameSizeError);
        }
        for chunk in p[..len].chunks_exact(6) {
            let sid = u16::from_be_bytes([chunk[0], chunk[1]]);
            let val = u32::from_be_bytes([chunk[2], chunk[3], chunk[4], chunk[5]]);
            self.cbs.setting(sid, val);
        }
        self.cbs.settings_done()
    }

    fn parse_frame_push_promise(&mut self, f: Box<VlcH2Frame>, mut len: usize, id: u32) -> i32 {
        if id == 0 {
            return self.parse_error(VlcH2Error::ProtocolError);
        }
        if len > VLC_H2_MAX_FRAME {
            return self.parse_error(VlcH2Error::FrameSizeError);
        }
        if (f.flags() & VLC_H2_PUSH_PROMISE_PADDED) != 0 {
            let p = f.payload();
            if len < 1 || p.is_empty() || len < 1 + p[0] as usize {
                return self.parse_error(VlcH2Error::FrameSizeError);
            }
            len -= 1 + p[0] as usize;
        }
        let _ = len;
        self.parse_error(VlcH2Error::ProtocolError)
    }

    fn parse_frame_ping(&mut self, f: Box<VlcH2Frame>, len: usize, id: u32) -> i32 {
        if id != 0 {
            return self.parse_error(VlcH2Error::ProtocolError);
        }
        if len != 8 || f.payload().len() < 8 {
            return self.parse_error(VlcH2Error::FrameSizeError);
        }
        if (f.flags() & VLC_H2_PING_ACK) != 0 {
            return 0;
        }
        let p = f.payload();
        let opaque = u64::from_ne_bytes([p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]]);
        self.cbs.ping(opaque)
    }

    fn parse_frame_goaway(&mut self, f: Box<VlcH2Frame>, len: usize, id: u32) -> i32 {
        if id != 0 {
            return self.parse_error(VlcH2Error::ProtocolError);
        }
        if len < 8 || len > VLC_H2_MAX_FRAME || f.payload().len() < 8 {
            return self.parse_error(VlcH2Error::FrameSizeError);
        }
        let p = f.payload();
        let last_id = u32::from_be_bytes([p[0], p[1], p[2], p[3]]) & 0x7FFF_FFFF;
        let code = u32::from_be_bytes([p[4], p[5], p[6], p[7]]);
        self.cbs.reset(last_id, code)
    }

    fn parse_frame_window_update(&mut self, f: Box<VlcH2Frame>, len: usize, id: u32) -> i32 {
        if len != 4 || f.payload().len() < 4 {
            if id == 0 {
                return self.parse_error(VlcH2Error::FrameSizeError);
            }
            return self.stream_error(id, VlcH2Error::FrameSizeError);
        }
        let p = f.payload();
        let credit = u32::from_be_bytes([p[0], p[1], p[2], p[3]]) & 0x7FFF_FFFF;
        if credit == 0 {
            if id == 0 {
                return self.parse_error(VlcH2Error::ProtocolError);
            }
            return self.stream_error(id, VlcH2Error::ProtocolError);
        }
        if id == 0 {
            self.cbs.window_update(credit);
        } else if let Some(stream) = self.cbs.stream_lookup(id) {
            self.cbs.stream_window_update(stream, credit);
        }
        0
    }

    fn parse_frame_continuation(&mut self, f: Box<VlcH2Frame>, len: usize, id: u32) -> i32 {
        if id == 0 || id != self.headers_sid {
            return self.parse_error(VlcH2Error::ProtocolError);
        }
        if len > VLC_H2_MAX_FRAME {
            return self.parse_error(VlcH2Error::FrameSizeError);
        }
        let payload = f.payload();
        if len > payload.len() {
            return self.parse_error(VlcH2Error::FrameSizeError);
        }
        let flags = f.flags();
        let mut ret = self.headers_append(&payload[..len]);
        if ret == 0 && (flags & VLC_H2_CONTINUATION_END_HEADERS) != 0 {
            ret = self.headers_end();
        }
        ret
    }

    fn parse_frame_unknown(&mut self, _f: Box<VlcH2Frame>, len: usize, id: u32) -> i32 {
        if len > VLC_H2_MAX_FRAME {
            if id == 0 {
                return self.parse_error(VlcH2Error::FrameSizeError);
            }
            return self.stream_error(id, VlcH2Error::FrameSizeError);
        }
        0
    }

    fn parse_preface(&mut self, f: Box<VlcH2Frame>, len: usize, id: u32) -> i32 {
        if len > VLC_H2_DEFAULT_MAX_FRAME
            || f.frame_type() != VlcH2FrameType::Settings as u8
            || (f.flags() & VLC_H2_SETTINGS_ACK) != 0
        {
            return self.parse_error(VlcH2Error::ProtocolError);
        }
        self.state = ParserState::Generic;
        self.parse_frame_settings(f, len, id)
    }

    fn parse_generic(&mut self, f: Box<VlcH2Frame>, len: usize, id: u32) -> i32 {
        assert_eq!(self.headers_sid, 0);
        match VlcH2FrameType::from_u8(f.frame_type()) {
            Some(VlcH2FrameType::Data) => self.parse_frame_data(f, len, id),
            Some(VlcH2FrameType::Headers) => self.parse_frame_headers(f, len, id),
            Some(VlcH2FrameType::Priority) => self.parse_frame_priority(f, len, id),
            Some(VlcH2FrameType::RstStream) => self.parse_frame_rst_stream(f, len, id),
            Some(VlcH2FrameType::Settings) => self.parse_frame_settings(f, len, id),
            Some(VlcH2FrameType::PushPromise) => self.parse_frame_push_promise(f, len, id),
            Some(VlcH2FrameType::Ping) => self.parse_frame_ping(f, len, id),
            Some(VlcH2FrameType::Goaway) => self.parse_frame_goaway(f, len, id),
            Some(VlcH2FrameType::WindowUpdate) => self.parse_frame_window_update(f, len, id),
            Some(VlcH2FrameType::Continuation) => self.parse_frame_continuation(f, len, id),
            None => self.parse_frame_unknown(f, len, id),
        }
    }

    fn parse_headers_block(&mut self, f: Box<VlcH2Frame>, len: usize, id: u32) -> i32 {
        assert_ne!(self.headers_sid, 0);
        if f.frame_type() != VlcH2FrameType::Continuation as u8 {
            return self.parse_error(VlcH2Error::ProtocolError);
        }
        self.parse_frame_continuation(f, len, id)
    }

    /// Consumes and parses a frame chain (`vlc_h2_parse`). Returns 0 on success, -1 on error.
    pub fn parse(&mut self, mut frame: Option<Box<VlcH2Frame>>) -> i32 {
        let mut ret = 0;
        while let Some(mut f) = frame {
            frame = f.next.take();
            let len = f.payload_length();
            let id = f.stream_id();
            ret = match self.state {
                ParserState::Preface => self.parse_preface(f, len, id),
                ParserState::Generic => self.parse_generic(f, len, id),
                ParserState::HeadersBlock => self.parse_headers_block(f, len, id),
                ParserState::Failed => -1,
            };
            if ret != 0 {
                self.state = ParserState::Failed;
            }
        }
        ret
    }
}

// --- Frame formatting mutators & test builders (from h2frame_test.c) ---

pub fn resize(mut f: Box<VlcH2Frame>, size: usize) -> Box<VlcH2Frame> {
    f.data[0] = ((size >> 16) & 0xff) as u8;
    f.data[1] = ((size >> 8) & 0xff) as u8;
    f.data[2] = (size & 0xff) as u8;
    f
}

pub fn retype(mut f: Box<VlcH2Frame>, frame_type: u8) -> Box<VlcH2Frame> {
    f.data[3] = frame_type;
    f
}

pub fn reflag(mut f: Box<VlcH2Frame>, flags: u8) -> Box<VlcH2Frame> {
    f.data[4] = flags;
    f
}

pub fn globalize(mut f: Box<VlcH2Frame>) -> Box<VlcH2Frame> {
    f.data[5..9].fill(0);
    f
}

pub fn localize(mut f: Box<VlcH2Frame>) -> Box<VlcH2Frame> {
    f.data[5] = ((STREAM_ID >> 24) & 0xff) as u8;
    f.data[6] = ((STREAM_ID >> 16) & 0xff) as u8;
    f.data[7] = ((STREAM_ID >> 8) & 0xff) as u8;
    f.data[8] = (STREAM_ID & 0xff) as u8;
    f
}

pub fn response(eos: bool) -> Box<VlcH2Frame> {
    // Use ridiculously small MTU (16) to test headers fragmentation.
    vlc_h2_frame_headers(STREAM_ID, 16, eos, RESP_HDRV).expect("response headers frame")
}

pub fn data(eos: bool) -> Box<VlcH2Frame> {
    vlc_h2_frame_data(STREAM_ID, Some(MESSAGE), MESSAGE.len(), eos).expect("data frame")
}

pub fn priority() -> Box<VlcH2Frame> {
    localize(resize(retype(data(false), 0x2), 5))
}

pub fn rst_stream() -> Box<VlcH2Frame> {
    vlc_h2_frame_rst_stream(STREAM_ID, VlcH2Error::Cancel.as_u32()).expect("rst_stream frame")
}

pub fn ping() -> Box<VlcH2Frame> {
    vlc_h2_frame_ping(PING_VALUE).expect("ping frame")
}

pub fn goaway() -> Box<VlcH2Frame> {
    vlc_h2_frame_goaway(0, VlcH2Error::NoError.as_u32()).expect("goaway frame")
}

pub fn unknown() -> Box<VlcH2Frame> {
    retype(ping(), 200)
}

// --- Test harness callbacks & runner (mirroring h2frame_test.c) ---

const STREAM_COOKIE: StreamToken = StreamToken(1);

#[derive(Debug, Default)]
pub struct TestCallbacks {
    pub settings: u32,
    pub settings_acked: u32,
    pub pings: u32,
    pub remote_error: u32,
    pub stream_header_tables: u32,
    pub stream_blocks: u32,
    pub stream_ends: u32,
    pub log_lines: Vec<String>,
}

impl TestCallbacks {
    pub fn new() -> Self {
        Self {
            remote_error: u32::MAX,
            ..Self::default()
        }
    }
}

impl fmt::Display for TestCallbacks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "settings={} acked={} pings={} hdrs={} blocks={} ends={}",
            self.settings,
            self.settings_acked,
            self.pings,
            self.stream_header_tables,
            self.stream_blocks,
            self.stream_ends
        )
    }
}

impl VlcH2ParserCbs for TestCallbacks {
    fn setting(&mut self, id: u16, value: u32) {
        self.settings += 1;
        self.log_lines
            .push(format!("* Setting {}: {}", vlc_h2_setting_name(id), value));
        match id {
            0x0001 => assert_eq!(value, VLC_H2_MAX_HEADER_TABLE),
            0x0002 => assert_eq!(value, 0),
            0x0003 => assert_eq!(value, VLC_H2_MAX_STREAMS),
            0x0004 => assert_eq!(value, VLC_H2_INIT_WINDOW),
            0x0005 => assert_eq!(value as usize, VLC_H2_MAX_FRAME),
            0x0006 => assert_eq!(value, VLC_H2_MAX_HEADER_LIST),
            _ => panic!("Known setting expected, got id={id}"),
        }
    }

    fn settings_done(&mut self) -> i32 {
        self.settings_acked += 1;
        0
    }

    fn ping(&mut self, opaque: u64) -> i32 {
        assert_eq!(opaque, PING_VALUE);
        self.pings += 1;
        0
    }

    fn error(&mut self, _code: u32) {}

    fn reset(&mut self, last_seq: u32, code: u32) -> i32 {
        assert_eq!(last_seq, 0);
        self.remote_error = code;
        0
    }

    fn window_status(&mut self, rcwd: &mut u32) {
        *rcwd = (1u32 << 31) - 1;
    }

    fn window_update(&mut self, credit: u32) {
        assert_eq!(credit, 0x1000);
    }

    fn stream_lookup(&mut self, id: u32) -> Option<StreamToken> {
        if id == STREAM_ID {
            Some(STREAM_COOKIE)
        } else {
            None
        }
    }

    fn stream_error(&mut self, id: u32, code: u32) -> i32 {
        if id == STREAM_ID + 2 {
            assert_eq!(code, VlcH2Error::RefusedStream.as_u32());
        } else if id == STREAM_ID + 4 {
            assert_eq!(code, VlcH2Error::ProtocolError.as_u32());
        } else if id == STREAM_ID + 6 {
            assert_eq!(code, VlcH2Error::FrameSizeError.as_u32());
        } else {
            panic!("unexpected stream_error id={id:#x} code={code}");
        }
        0
    }

    fn stream_headers(&mut self, stream: StreamToken, headers: &[(String, String)]) {
        assert_eq!(stream, STREAM_COOKIE);
        assert_eq!(headers.len(), RESP_HDRV.len());
        for (got, &(exp_k, exp_v)) in headers.iter().zip(RESP_HDRV.iter()) {
            assert_eq!(got.0, exp_k);
            assert_eq!(got.1, exp_v);
        }
        self.stream_header_tables += 1;
    }

    fn stream_data(&mut self, stream: StreamToken, frame: Box<VlcH2Frame>) -> i32 {
        assert_eq!(stream, STREAM_COOKIE);
        let buf = vlc_h2_frame_data_get(&frame).expect("valid DATA frame");
        assert_eq!(buf, MESSAGE);
        self.stream_blocks += 1;
        0
    }

    fn stream_end(&mut self, stream: StreamToken) {
        assert_eq!(stream, STREAM_COOKIE);
        self.stream_ends += 1;
    }

    fn stream_reset(&mut self, stream: StreamToken, code: u32) -> i32 {
        assert_eq!(stream, STREAM_COOKIE);
        assert_eq!(code, VlcH2Error::Cancel.as_u32());
        0
    }

    fn stream_window_update(&mut self, stream: StreamToken, _credit: u32) {
        assert_eq!(stream, STREAM_COOKIE);
    }
}

pub fn test_raw_seq(p: &mut VlcH2Parser<TestCallbacks>, frames: Vec<Box<VlcH2Frame>>) -> u32 {
    let mut i = 0;
    for f in frames {
        if p.parse(Some(f)) == 0 {
            i += 1;
        }
    }
    i
}

pub fn test_seq(frames: Vec<Box<VlcH2Frame>>) -> (u32, TestCallbacks) {
    let mut p = VlcH2Parser::init(TestCallbacks::new());
    let init_ok = test_raw_seq(
        &mut p,
        vec![
            vlc_h2_frame_settings().unwrap(),
            vlc_h2_frame_settings_ack().unwrap(),
        ],
    );
    assert_eq!(init_ok, 2);
    assert!(p.cbs.settings >= 1);
    assert_eq!(p.cbs.settings_acked, 1);

    let count = test_raw_seq(&mut p, frames);

    assert_eq!(test_raw_seq(&mut p, vec![goaway()]), 1);
    assert_eq!(p.cbs.remote_error, VlcH2Error::NoError.as_u32());
    (count, p.cbs)
}

pub fn test_bad_seq(frames: Vec<Box<VlcH2Frame>>) -> u32 {
    let mut p = VlcH2Parser::init(TestCallbacks::new());
    let init_ok = test_raw_seq(
        &mut p,
        vec![
            vlc_h2_frame_settings().unwrap(),
            vlc_h2_frame_settings_ack().unwrap(),
        ],
    );
    assert_eq!(init_ok, 2);

    let _ = test_raw_seq(&mut p, frames);
    let after = test_raw_seq(&mut p, vec![goaway()]);
    assert_eq!(after, 0);
    after
}

pub fn test_preface_fail() {
    let mut p = VlcH2Parser::init(TestCallbacks::new());
    assert_eq!(test_raw_seq(&mut p, vec![ping(), ping()]), 0);
}

pub fn test_header_block_fail() {
    let mut hf = response(true);
    let mut pf = ping();
    // Check what happens if non-CONTINUATION frame arrives after HEADERS.
    assert!(hf.next.is_some());
    pf.next = hf.next.take();
    hf.next = Some(pf);
    assert_eq!(test_bad_seq(vec![hf]), 0);
}

/// Runs the complete `h2frame_test.c` suite, returning `Ok(())` on success.
pub fn run_h2frame_test_suite() -> VlcResult<()> {
    let (ret, _) = test_seq(vec![]);
    assert_eq!(ret, 0);

    let (ret, cbs) = test_seq(vec![
        ping(),
        vlc_h2_frame_pong(42).ok_or_else(|| VlcError::NoMem)?,
        ping(),
    ]);
    assert_eq!(ret, 3);
    assert_eq!(cbs.pings, 2);
    assert_eq!(cbs.stream_header_tables, 0);
    assert_eq!(cbs.stream_blocks, 0);
    assert_eq!(cbs.stream_ends, 0);

    let (ret, cbs) = test_seq(vec![response(true)]);
    assert_eq!(ret, 1);
    assert_eq!(cbs.pings, 0);
    assert_eq!(cbs.stream_header_tables, 1);
    assert_eq!(cbs.stream_blocks, 0);
    assert_eq!(cbs.stream_ends, 1);

    let (ret, cbs) = test_seq(vec![
        response(false),
        data(true),
        ping(),
        response(false),
        data(false),
        data(true),
        response(false),
        data(false),
        priority(),
        unknown(),
    ]);
    assert_eq!(ret, 10);
    assert_eq!(cbs.pings, 1);
    assert_eq!(cbs.stream_header_tables, 3);
    assert_eq!(cbs.stream_blocks, 4);
    assert_eq!(cbs.stream_ends, 2);

    let (ret, cbs) = test_seq(vec![
        rst_stream(),
        vlc_h2_frame_window_update(0, 0x1000).ok_or(VlcError::NoMem)?,
        vlc_h2_frame_headers(STREAM_ID + 2, VLC_H2_DEFAULT_MAX_FRAME, true, RESP_HDRV)
            .ok_or(VlcError::NoMem)?,
    ]);
    assert_eq!(ret, 3);
    assert_eq!(cbs.pings, 0);
    assert_eq!(cbs.stream_header_tables, 0);
    assert_eq!(cbs.stream_blocks, 0);
    assert_eq!(cbs.stream_ends, 0);

    test_preface_fail();
    test_header_block_fail();

    test_bad_seq(vec![globalize(response(true))]);
    test_bad_seq(vec![resize(reflag(response(true), 0x08), 0)]);
    test_bad_seq(vec![resize(reflag(response(true), 0x20), 4)]);
    test_bad_seq(vec![globalize(data(true))]);
    test_bad_seq(vec![globalize(priority())]);
    test_bad_seq(vec![globalize(rst_stream())]);
    test_bad_seq(vec![localize(vlc_h2_frame_settings().ok_or(VlcError::NoMem)?)]);
    test_bad_seq(vec![resize(vlc_h2_frame_settings().ok_or(VlcError::NoMem)?, 5)]);
    test_bad_seq(vec![resize(ping(), 7)]);
    test_bad_seq(vec![localize(ping())]);
    test_bad_seq(vec![localize(goaway())]);
    test_bad_seq(vec![resize(goaway(), 7)]);
    test_bad_seq(vec![
        vlc_h2_frame_window_update(0, 0).ok_or(VlcError::NoMem)?,
    ]);
    test_bad_seq(vec![resize(
        vlc_h2_frame_window_update(0, 0).ok_or(VlcError::NoMem)?,
        3,
    )]);

    test_seq(vec![resize(
        vlc_h2_frame_window_update(STREAM_ID + 6, 0).ok_or(VlcError::NoMem)?,
        5,
    )]);
    test_seq(vec![
        vlc_h2_frame_window_update(STREAM_ID + 4, 0).ok_or(VlcError::NoMem)?,
    ]);

    assert!(vlc_h2_frame_data(1, None, 1 << 28, false).is_none());

    for i in 0..=u16::MAX {
        assert!(!vlc_h2_setting_name(i).is_empty());
    }
    for i in 0..100u32 {
        assert!(!vlc_h2_strerror(i).is_empty());
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_upstream_main_suite() {
        run_h2frame_test_suite().expect("h2frame_test suite should pass");
    }

    #[test]
    fn test_frame_header_serialization_and_mutators() {
        let mut f = vlc_h2_frame_data(STREAM_ID, Some(MESSAGE), MESSAGE.len(), true).unwrap();
        assert_eq!(f.frame_type(), VlcH2FrameType::Data as u8);
        assert_eq!(f.flags(), VLC_H2_DATA_END_STREAM);
        assert_eq!(f.stream_id(), STREAM_ID);
        assert_eq!(vlc_h2_frame_size(&f), 9 + MESSAGE.len());
        assert_eq!(vlc_h2_frame_data_get(&f).unwrap(), MESSAGE);

        f = globalize(f);
        assert_eq!(f.stream_id(), 0);
        f = localize(f);
        assert_eq!(f.stream_id(), STREAM_ID);
        f = resize(retype(reflag(f, 0x05), 0x09), 3);
        assert_eq!(f.frame_type(), 0x09);
        assert_eq!(f.flags(), 0x05);
        assert_eq!(f.payload_length(), 3);
    }

    #[test]
    fn test_headers_fragmentation_and_continuation_error() {
        let hf = response(true);
        assert!(hf.next.is_some(), "mtu=16 must fragment HEADERS into CONTINUATION");
        assert_eq!(hf.frame_type(), VlcH2FrameType::Headers as u8);
        assert_eq!(
            hf.next.as_ref().unwrap().frame_type(),
            VlcH2FrameType::Continuation as u8
        );
        test_preface_fail();
        test_header_block_fail();
    }

    #[test]
    fn test_setting_names_and_error_strings() {
        assert_eq!(
            vlc_h2_setting_name(VlcH2Setting::HeaderTableSize as u16),
            "Header table size"
        );
        assert_eq!(vlc_h2_setting_name(0xFFFF), "Unknown setting");
        assert_eq!(vlc_h2_strerror(VlcH2Error::NoError.as_u32()), "No error");
        assert_eq!(vlc_h2_strerror(VlcH2Error::Cancel.as_u32()), "Cancellation");
        assert_eq!(vlc_h2_strerror(999), "Unknown error");
        assert!(vlc_h2_frame_data(1, None, 1 << 28, false).is_none());
    }
}
