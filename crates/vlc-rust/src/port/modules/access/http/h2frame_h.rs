//! Pure-Rust port of `videolan/vlc` `modules/access/http/h2frame.h`.
//!
//! Copyright (C) 2015 Rémi Denis-Courmont (upstream C original)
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

use std::fmt;

use crate::prelude::{VlcError, VlcResult};

/// Fixed 9-byte HTTP/2 frame header length.
pub const VLC_H2_FRAME_HEADER_LEN: usize = 9;

// ---------------------------------------------------------------------------
// Local client settings (`h2frame.h` "Our settings")
// ---------------------------------------------------------------------------

/// Header (compression) table size.
pub const VLC_H2_MAX_HEADER_TABLE: u32 = 4096;
/// Concurrent peer-initiated streams.
pub const VLC_H2_MAX_STREAMS: u32 = 0;
/// Initial congestion window size.
pub const VLC_H2_INIT_WINDOW: u32 = 1_048_575;
/// Frame size.
pub const VLC_H2_MAX_FRAME: u32 = 1_048_576;
/// Header (decompressed) list size.
pub const VLC_H2_MAX_HEADER_LIST: u32 = 65_536;

// ---------------------------------------------------------------------------
// Protocol default settings (`h2frame.h` "Protocol default settings")
// ---------------------------------------------------------------------------

pub const VLC_H2_DEFAULT_MAX_HEADER_TABLE: u32 = 4096;
pub const VLC_H2_DEFAULT_INIT_WINDOW: u32 = 65_535;
pub const VLC_H2_MIN_MAX_FRAME: u32 = 16_384;
pub const VLC_H2_DEFAULT_MAX_FRAME: u32 = 16_384;
pub const VLC_H2_MAX_MAX_FRAME: u32 = 16_777_215;

/// Maximum number of headers accepted in a single header block.
pub const VLC_H2_MAX_HEADERS: usize = 255;

// ---------------------------------------------------------------------------
// HTTP/2 frame type & flag constants (RFC 7540)
// ---------------------------------------------------------------------------

pub const VLC_H2_FRAME_DATA: u8 = 0x00;
pub const VLC_H2_FRAME_HEADERS: u8 = 0x01;
pub const VLC_H2_FRAME_PRIORITY: u8 = 0x02;
pub const VLC_H2_FRAME_RST_STREAM: u8 = 0x03;
pub const VLC_H2_FRAME_SETTINGS: u8 = 0x04;
pub const VLC_H2_FRAME_PUSH_PROMISE: u8 = 0x05;
pub const VLC_H2_FRAME_PING: u8 = 0x06;
pub const VLC_H2_FRAME_GOAWAY: u8 = 0x07;
pub const VLC_H2_FRAME_WINDOW_UPDATE: u8 = 0x08;
pub const VLC_H2_FRAME_CONTINUATION: u8 = 0x09;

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

// ---------------------------------------------------------------------------
// Error codes (`enum vlc_h2_error`)
// ---------------------------------------------------------------------------

pub const VLC_H2_NO_ERROR: u32 = VlcH2Error::NoError as u32;
pub const VLC_H2_PROTOCOL_ERROR: u32 = VlcH2Error::ProtocolError as u32;
pub const VLC_H2_INTERNAL_ERROR: u32 = VlcH2Error::InternalError as u32;
pub const VLC_H2_FLOW_CONTROL_ERROR: u32 = VlcH2Error::FlowControlError as u32;
pub const VLC_H2_SETTINGS_TIMEOUT: u32 = VlcH2Error::SettingsTimeout as u32;
pub const VLC_H2_STREAM_CLOSED: u32 = VlcH2Error::StreamClosed as u32;
pub const VLC_H2_FRAME_SIZE_ERROR: u32 = VlcH2Error::FrameSizeError as u32;
pub const VLC_H2_REFUSED_STREAM: u32 = VlcH2Error::RefusedStream as u32;
pub const VLC_H2_CANCEL: u32 = VlcH2Error::Cancel as u32;
pub const VLC_H2_COMPRESSION_ERROR: u32 = VlcH2Error::CompressionError as u32;
pub const VLC_H2_CONNECT_ERROR: u32 = VlcH2Error::ConnectError as u32;
pub const VLC_H2_ENHANCE_YOUR_CALM: u32 = VlcH2Error::EnhanceYourCalm as u32;
pub const VLC_H2_INADEQUATE_SECURITY: u32 = VlcH2Error::InadequateSecurity as u32;
pub const VLC_H2_HTTP_1_1_REQUIRED: u32 = VlcH2Error::Http11Required as u32;

/// HTTP/2 error codes (`enum vlc_h2_error`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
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
    /// Returns the human-readable description matching `vlc_h2_strerror`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoError => "No error",
            Self::ProtocolError => "Protocol error",
            Self::InternalError => "Internal error",
            Self::FlowControlError => "Flow control error",
            Self::SettingsTimeout => "Settings time-out",
            Self::StreamClosed => "Stream closed",
            Self::FrameSizeError => "Frame size error",
            Self::RefusedStream => "Refused stream",
            Self::Cancel => "Cancellation",
            Self::CompressionError => "Compression error",
            Self::ConnectError => "CONNECT error",
            Self::EnhanceYourCalm => "Excessive load",
            Self::InadequateSecurity => "Inadequate security",
            Self::Http11Required => "Required HTTP/1.1",
        }
    }
}

impl From<VlcH2Error> for u32 {
    fn from(err: VlcH2Error) -> Self {
        err as u32
    }
}

impl TryFrom<u32> for VlcH2Error {
    type Error = VlcError;

    fn try_from(code: u32) -> Result<Self, Self::Error> {
        match code {
            0x0 => Ok(Self::NoError),
            0x1 => Ok(Self::ProtocolError),
            0x2 => Ok(Self::InternalError),
            0x3 => Ok(Self::FlowControlError),
            0x4 => Ok(Self::SettingsTimeout),
            0x5 => Ok(Self::StreamClosed),
            0x6 => Ok(Self::FrameSizeError),
            0x7 => Ok(Self::RefusedStream),
            0x8 => Ok(Self::Cancel),
            0x9 => Ok(Self::CompressionError),
            0xa => Ok(Self::ConnectError),
            0xb => Ok(Self::EnhanceYourCalm),
            0xc => Ok(Self::InadequateSecurity),
            0xd => Ok(Self::Http11Required),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown HTTP/2 error code 0x{code:x}"
            ))),
        }
    }
}

impl fmt::Display for VlcH2Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Returns the string description for an HTTP/2 error code (`vlc_h2_strerror`).
pub fn vlc_h2_strerror(code: u32) -> &'static str {
    match VlcH2Error::try_from(code) {
        Ok(err) => err.as_str(),
        Err(_) => "Unknown error",
    }
}

// ---------------------------------------------------------------------------
// Settings identifiers (`enum vlc_h2_setting`)
// ---------------------------------------------------------------------------

pub const VLC_H2_SETTING_HEADER_TABLE_SIZE: u16 = VlcH2Setting::HeaderTableSize as u16;
pub const VLC_H2_SETTING_ENABLE_PUSH: u16 = VlcH2Setting::EnablePush as u16;
pub const VLC_H2_SETTING_MAX_CONCURRENT_STREAMS: u16 = VlcH2Setting::MaxConcurrentStreams as u16;
pub const VLC_H2_SETTING_INITIAL_WINDOW_SIZE: u16 = VlcH2Setting::InitialWindowSize as u16;
pub const VLC_H2_SETTING_MAX_FRAME_SIZE: u16 = VlcH2Setting::MaxFrameSize as u16;
pub const VLC_H2_SETTING_MAX_HEADER_LIST_SIZE: u16 = VlcH2Setting::MaxHeaderListSize as u16;

/// HTTP/2 settings identifiers (`enum vlc_h2_setting`).
#[repr(u16)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcH2Setting {
    HeaderTableSize = 0x0001,
    EnablePush = 0x0002,
    MaxConcurrentStreams = 0x0003,
    InitialWindowSize = 0x0004,
    MaxFrameSize = 0x0005,
    MaxHeaderListSize = 0x0006,
}

impl VlcH2Setting {
    /// Returns the human-readable setting name matching `vlc_h2_setting_name`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::HeaderTableSize => "Header table size",
            Self::EnablePush => "Enable push",
            Self::MaxConcurrentStreams => "Concurrent streams",
            Self::InitialWindowSize => "Initial window size",
            Self::MaxFrameSize => "Frame size",
            Self::MaxHeaderListSize => "Header list size",
        }
    }
}

impl From<VlcH2Setting> for u16 {
    fn from(setting: VlcH2Setting) -> Self {
        setting as u16
    }
}

impl TryFrom<u16> for VlcH2Setting {
    type Error = VlcError;

    fn try_from(id: u16) -> Result<Self, Self::Error> {
        match id {
            0x0001 => Ok(Self::HeaderTableSize),
            0x0002 => Ok(Self::EnablePush),
            0x0003 => Ok(Self::MaxConcurrentStreams),
            0x0004 => Ok(Self::InitialWindowSize),
            0x0005 => Ok(Self::MaxFrameSize),
            0x0006 => Ok(Self::MaxHeaderListSize),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown HTTP/2 setting id 0x{id:04x}"
            ))),
        }
    }
}

impl fmt::Display for VlcH2Setting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Returns the string name for an HTTP/2 setting identifier (`vlc_h2_setting_name`).
pub fn vlc_h2_setting_name(id: u16) -> &'static str {
    match VlcH2Setting::try_from(id) {
        Ok(setting) => setting.as_str(),
        Err(_) => "Unknown setting",
    }
}

// ---------------------------------------------------------------------------
// Frame representation (`struct vlc_h2_frame`)
// ---------------------------------------------------------------------------

/// Intrusively linked HTTP/2 serialized frame (`struct vlc_h2_frame`).
///
/// `data` stores the 9-byte HTTP/2 frame header followed immediately by the
/// frame payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcH2Frame {
    pub next: Option<Box<VlcH2Frame>>,
    pub data: Vec<u8>,
}

impl VlcH2Frame {
    /// Allocates and initializes a frame with a 9-byte HTTP/2 header and zeroed payload.
    pub fn alloc(frame_type: u8, flags: u8, stream_id: u32, length: usize) -> VlcResult<Self> {
        if (stream_id >> 31) != 0 {
            return Err(VlcError::InvalidArg(
                "HTTP/2 stream_id reserved bit must be zero".to_owned(),
            ));
        }
        if length > VLC_H2_MAX_MAX_FRAME as usize {
            return Err(VlcError::InvalidArg(format!(
                "HTTP/2 frame payload length {length} exceeds maximum {VLC_H2_MAX_MAX_FRAME}"
            )));
        }

        let mut data = vec![0u8; VLC_H2_FRAME_HEADER_LEN + length];
        data[0] = ((length >> 16) & 0xff) as u8;
        data[1] = ((length >> 8) & 0xff) as u8;
        data[2] = (length & 0xff) as u8;
        data[3] = frame_type;
        data[4] = flags;
        data[5..9].copy_from_slice(&stream_id.to_be_bytes());

        Ok(Self { next: None, data })
    }

    /// Returns the 24-bit payload length encoded in the frame header.
    pub fn payload_length(&self) -> usize {
        if self.data.len() < 3 {
            return 0;
        }
        ((self.data[0] as usize) << 16) | ((self.data[1] as usize) << 8) | (self.data[2] as usize)
    }

    /// Returns the frame type byte (`data[3]`).
    pub fn frame_type(&self) -> u8 {
        self.data.get(3).copied().unwrap_or(0)
    }

    /// Returns the frame flags byte (`data[4]`).
    pub fn flags(&self) -> u8 {
        self.data.get(4).copied().unwrap_or(0)
    }

    /// Returns the 31-bit stream identifier (`data[5..9] & 0x7FFF_FFFF`).
    pub fn stream_id(&self) -> u32 {
        if self.data.len() < VLC_H2_FRAME_HEADER_LEN {
            return 0;
        }
        u32::from_be_bytes([self.data[5], self.data[6], self.data[7], self.data[8]]) & 0x7FFF_FFFF
    }

    /// Returns the frame payload slice after the 9-byte header.
    pub fn payload(&self) -> &[u8] {
        if self.data.len() <= VLC_H2_FRAME_HEADER_LEN {
            &[]
        } else {
            &self.data[VLC_H2_FRAME_HEADER_LEN..]
        }
    }

    /// Returns the mutable frame payload slice after the 9-byte header.
    pub fn payload_mut(&mut self) -> &mut [u8] {
        if self.data.len() <= VLC_H2_FRAME_HEADER_LEN {
            &mut []
        } else {
            &mut self.data[VLC_H2_FRAME_HEADER_LEN..]
        }
    }
}

/// Returns the total serialized size in bytes of an HTTP/2 frame (`vlc_h2_frame_size`).
pub fn vlc_h2_frame_size(frame: &VlcH2Frame) -> usize {
    if frame.data.len() < 3 {
        frame.data.len()
    } else {
        VLC_H2_FRAME_HEADER_LEN + frame.payload_length()
    }
}

fn h2_type_name(frame_type: u8) -> &'static str {
    match frame_type {
        VLC_H2_FRAME_DATA => "DATA",
        VLC_H2_FRAME_HEADERS => "HEADERS",
        VLC_H2_FRAME_PRIORITY => "PRIORITY",
        VLC_H2_FRAME_RST_STREAM => "RST_STREAM",
        VLC_H2_FRAME_SETTINGS => "SETTINGS",
        VLC_H2_FRAME_PUSH_PROMISE => "PUSH_PROMISE",
        VLC_H2_FRAME_PING => "PING",
        VLC_H2_FRAME_GOAWAY => "GOAWAY",
        VLC_H2_FRAME_WINDOW_UPDATE => "WINDOW_UPDATE",
        VLC_H2_FRAME_CONTINUATION => "CONTINUATION",
        _ => "<unknown>",
    }
}

/// Formats a diagnostic summary of an HTTP/2 frame (`vlc_h2_frame_dump`).
pub fn vlc_h2_frame_dump(frame: &VlcH2Frame, msg: &str) -> String {
    let len = frame.payload_length();
    let frame_type = frame.frame_type();
    let flags = frame.flags();
    let sid = frame.stream_id();
    let name = h2_type_name(frame_type);

    if sid != 0 {
        format!(
            "{msg} {name} (0x{frame_type:02x}) frame of {len} bytes, flags 0x{flags:02x}, stream {sid}"
        )
    } else {
        format!("{msg} {name} (0x{frame_type:02x}) frame of {len} bytes, flags 0x{flags:02x}, global")
    }
}

fn encode_hpack_int(out: &mut Vec<u8>, prefix_bits: u8, prefix_mask: u8, mut value: usize) {
    let max_prefix = (1usize << prefix_bits) - 1;
    if value < max_prefix {
        out.push(prefix_mask | (value as u8));
        return;
    }
    out.push(prefix_mask | (max_prefix as u8));
    value -= max_prefix;
    while value >= 128 {
        out.push(((value & 0x7f) as u8) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn encode_hpack_literal_headers(headers: &[(&str, &str)]) -> Vec<u8> {
    let mut out = Vec::new();
    for &(name, value) in headers {
        // RFC 7541 Section 6.2.2: Literal Header Field without Indexing, new name (0x00)
        out.push(0x00);
        encode_hpack_int(&mut out, 7, 0x00, name.len());
        out.extend_from_slice(name.as_bytes());
        encode_hpack_int(&mut out, 7, 0x00, value.len());
        out.extend_from_slice(value.as_bytes());
    }
    out
}

/// Builds a `HEADERS` frame (and linked `CONTINUATION` frames when the encoded
/// header block exceeds `mtu`), matching `vlc_h2_frame_headers`.
pub fn vlc_h2_frame_headers(
    stream_id: u32,
    mtu: u32,
    eos: bool,
    headers: &[(&str, &str)],
) -> VlcResult<VlcH2Frame> {
    if stream_id == 0 || (stream_id >> 31) != 0 {
        return Err(VlcError::InvalidArg(
            "HEADERS stream_id must be a non-zero 31-bit identifier".to_owned(),
        ));
    }
    if mtu == 0 || mtu > VLC_H2_MAX_MAX_FRAME {
        return Err(VlcError::InvalidArg(format!(
            "invalid HTTP/2 MTU {mtu}"
        )));
    }
    if headers.len() > VLC_H2_MAX_HEADERS {
        return Err(VlcError::InvalidArg(format!(
            "header count {} exceeds VLC_H2_MAX_HEADERS ({VLC_H2_MAX_HEADERS})",
            headers.len()
        )));
    }

    let encoded = encode_hpack_literal_headers(headers);
    let mtu_usize = mtu as usize;
    let initial_flags = if eos { VLC_H2_HEADERS_END_STREAM } else { 0 };

    if encoded.len() <= mtu_usize {
        let mut frame = VlcH2Frame::alloc(
            VLC_H2_FRAME_HEADERS,
            initial_flags | VLC_H2_HEADERS_END_HEADERS,
            stream_id,
            encoded.len(),
        )?;
        frame.payload_mut().copy_from_slice(&encoded);
        return Ok(frame);
    }

    let mut chunks = encoded.chunks(mtu_usize).peekable();
    let mut frames = Vec::new();
    let mut idx = 0usize;
    while let Some(chunk) = chunks.next() {
        let is_last = chunks.peek().is_none();
        let (frame_type, mut flags) = if idx == 0 {
            (VLC_H2_FRAME_HEADERS, initial_flags)
        } else {
            (VLC_H2_FRAME_CONTINUATION, 0)
        };
        if is_last {
            flags |= VLC_H2_CONTINUATION_END_HEADERS;
        }
        let mut frame = VlcH2Frame::alloc(frame_type, flags, stream_id, chunk.len())?;
        frame.payload_mut().copy_from_slice(chunk);
        frames.push(frame);
        idx += 1;
    }

    let mut head: Option<VlcH2Frame> = None;
    for mut frame in frames.into_iter().rev() {
        frame.next = head.map(Box::new);
        head = Some(frame);
    }
    head.ok_or_else(|| VlcError::Generic("failed to construct HEADERS frame".to_owned()))
}

/// Builds an HTTP/2 `DATA` frame (`vlc_h2_frame_data`).
pub fn vlc_h2_frame_data(stream_id: u32, buf: &[u8], eos: bool) -> VlcResult<VlcH2Frame> {
    if stream_id == 0 || (stream_id >> 31) != 0 {
        return Err(VlcError::InvalidArg(
            "DATA stream_id must be a non-zero 31-bit identifier".to_owned(),
        ));
    }
    let flags = if eos { VLC_H2_DATA_END_STREAM } else { 0 };
    let mut frame = VlcH2Frame::alloc(VLC_H2_FRAME_DATA, flags, stream_id, buf.len())?;
    if !buf.is_empty() {
        frame.payload_mut().copy_from_slice(buf);
    }
    Ok(frame)
}

/// Builds an HTTP/2 `RST_STREAM` frame (`vlc_h2_frame_rst_stream`).
pub fn vlc_h2_frame_rst_stream(stream_id: u32, error_code: u32) -> VlcResult<VlcH2Frame> {
    if stream_id == 0 || (stream_id >> 31) != 0 {
        return Err(VlcError::InvalidArg(
            "RST_STREAM stream_id must be a non-zero 31-bit identifier".to_owned(),
        ));
    }
    let mut frame = VlcH2Frame::alloc(VLC_H2_FRAME_RST_STREAM, 0, stream_id, 4)?;
    frame.payload_mut().copy_from_slice(&error_code.to_be_bytes());
    Ok(frame)
}

/// Builds the initial HTTP/2 `SETTINGS` frame (`vlc_h2_frame_settings`).
pub fn vlc_h2_frame_settings() -> VlcH2Frame {
    let mut entries: Vec<(u16, u32)> = Vec::with_capacity(6);
    if VLC_H2_MAX_HEADER_TABLE != VLC_H2_DEFAULT_MAX_HEADER_TABLE {
        entries.push((VLC_H2_SETTING_HEADER_TABLE_SIZE, VLC_H2_MAX_HEADER_TABLE));
    }
    entries.push((VLC_H2_SETTING_ENABLE_PUSH, 0));
    entries.push((VLC_H2_SETTING_MAX_CONCURRENT_STREAMS, VLC_H2_MAX_STREAMS));
    if VLC_H2_INIT_WINDOW != VLC_H2_DEFAULT_INIT_WINDOW {
        entries.push((VLC_H2_SETTING_INITIAL_WINDOW_SIZE, VLC_H2_INIT_WINDOW));
    }
    if VLC_H2_MAX_FRAME != VLC_H2_DEFAULT_MAX_FRAME {
        entries.push((VLC_H2_SETTING_MAX_FRAME_SIZE, VLC_H2_MAX_FRAME));
    }
    entries.push((VLC_H2_SETTING_MAX_HEADER_LIST_SIZE, VLC_H2_MAX_HEADER_LIST));

    let mut frame = VlcH2Frame::alloc(VLC_H2_FRAME_SETTINGS, 0, 0, entries.len() * 6)
        .expect("fixed SETTINGS frame fits within VLC_H2_MAX_MAX_FRAME");
    let payload = frame.payload_mut();
    for (i, (id, val)) in entries.into_iter().enumerate() {
        let base = i * 6;
        payload[base..base + 2].copy_from_slice(&id.to_be_bytes());
        payload[base + 2..base + 6].copy_from_slice(&val.to_be_bytes());
    }
    frame
}

/// Builds an empty HTTP/2 `SETTINGS` acknowledgement frame (`vlc_h2_frame_settings_ack`).
pub fn vlc_h2_frame_settings_ack() -> VlcH2Frame {
    VlcH2Frame::alloc(VLC_H2_FRAME_SETTINGS, VLC_H2_SETTINGS_ACK, 0, 0)
        .expect("empty SETTINGS ACK frame is always valid")
}

/// Builds an HTTP/2 `PING` frame (`vlc_h2_frame_ping`).
pub fn vlc_h2_frame_ping(opaque: u64) -> VlcH2Frame {
    let mut frame = VlcH2Frame::alloc(VLC_H2_FRAME_PING, 0, 0, 8)
        .expect("8-byte PING frame is always valid");
    frame.payload_mut().copy_from_slice(&opaque.to_ne_bytes());
    frame
}

/// Builds an HTTP/2 `PING` acknowledgement frame (`vlc_h2_frame_pong`).
pub fn vlc_h2_frame_pong(opaque: u64) -> VlcH2Frame {
    let mut frame = VlcH2Frame::alloc(VLC_H2_FRAME_PING, VLC_H2_PING_ACK, 0, 8)
        .expect("8-byte PONG frame is always valid");
    frame.payload_mut().copy_from_slice(&opaque.to_ne_bytes());
    frame
}

/// Builds an HTTP/2 `GOAWAY` frame (`vlc_h2_frame_goaway`).
pub fn vlc_h2_frame_goaway(last_stream_id: u32, error_code: u32) -> VlcResult<VlcH2Frame> {
    if (last_stream_id >> 31) != 0 {
        return Err(VlcError::InvalidArg(
            "GOAWAY last_stream_id reserved bit must be zero".to_owned(),
        ));
    }
    let mut frame = VlcH2Frame::alloc(VLC_H2_FRAME_GOAWAY, 0, 0, 8)?;
    let payload = frame.payload_mut();
    payload[0..4].copy_from_slice(&last_stream_id.to_be_bytes());
    payload[4..8].copy_from_slice(&error_code.to_be_bytes());
    Ok(frame)
}

/// Builds an HTTP/2 `WINDOW_UPDATE` frame (`vlc_h2_frame_window_update`).
pub fn vlc_h2_frame_window_update(stream_id: u32, credit: u32) -> VlcResult<VlcH2Frame> {
    if (stream_id >> 31) != 0 {
        return Err(VlcError::InvalidArg(
            "WINDOW_UPDATE stream_id reserved bit must be zero".to_owned(),
        ));
    }
    if credit == 0 || (credit >> 31) != 0 {
        return Err(VlcError::InvalidArg(
            "WINDOW_UPDATE credit must be a non-zero 31-bit integer".to_owned(),
        ));
    }
    let mut frame = VlcH2Frame::alloc(VLC_H2_FRAME_WINDOW_UPDATE, 0, stream_id, 4)?;
    frame.payload_mut().copy_from_slice(&credit.to_be_bytes());
    Ok(frame)
}

fn data_payload_range(frame: &VlcH2Frame) -> VlcResult<std::ops::Range<usize>> {
    if frame.data.len() < VLC_H2_FRAME_HEADER_LEN {
        return Err(VlcError::InvalidArg("truncated HTTP/2 frame header".to_owned()));
    }
    if frame.frame_type() != VLC_H2_FRAME_DATA {
        return Err(VlcError::InvalidArg("expected HTTP/2 DATA frame".to_owned()));
    }

    let len = frame.payload_length();
    let payload = frame.payload();
    if payload.len() < len {
        return Err(VlcError::InvalidArg("truncated HTTP/2 DATA payload".to_owned()));
    }

    if (frame.flags() & VLC_H2_DATA_PADDED) != 0 {
        if len < 1 {
            return Err(VlcError::InvalidArg(
                "padded DATA frame missing pad length byte".to_owned(),
            ));
        }
        let pad_len = payload[0] as usize;
        if len < 1 + pad_len {
            return Err(VlcError::InvalidArg(
                "padded DATA frame pad length exceeds payload".to_owned(),
            ));
        }
        Ok((VLC_H2_FRAME_HEADER_LEN + 1)..(VLC_H2_FRAME_HEADER_LEN + len - pad_len))
    } else {
        Ok(VLC_H2_FRAME_HEADER_LEN..(VLC_H2_FRAME_HEADER_LEN + len))
    }
}

/// Extracts the unpadded payload slice from an HTTP/2 `DATA` frame (`vlc_h2_frame_data_get`).
pub fn vlc_h2_frame_data_get(frame: &VlcH2Frame) -> VlcResult<&[u8]> {
    let range = data_payload_range(frame)?;
    Ok(&frame.data[range])
}

/// Mutable variant of `vlc_h2_frame_data_get` (mirroring the C `_Generic` macro).
pub fn vlc_h2_frame_data_get_mut(frame: &mut VlcH2Frame) -> VlcResult<&mut [u8]> {
    let range = data_payload_range(frame)?;
    Ok(&mut frame.data[range])
}

// ---------------------------------------------------------------------------
// Parser callbacks & state machine (`struct vlc_h2_parser_cbs` & `vlc_h2_parser`)
// ---------------------------------------------------------------------------

/// Callbacks invoked by `VlcH2Parser` while parsing incoming HTTP/2 frames
/// (`struct vlc_h2_parser_cbs`).
pub trait VlcH2ParserCallbacks {
    fn setting(&mut self, id: u16, value: u32);
    fn settings_done(&mut self) -> i32;
    fn ping(&mut self, opaque: u64) -> i32;
    fn error(&mut self, code: u32);
    fn reset(&mut self, last_seq: u32, code: u32) -> i32;
    fn window_status(&mut self, rcwd: &mut u32);
    fn window_update(&mut self, credit: u32);

    /// Looks up a stream by ID, returning an opaque stream handle if open.
    fn stream_lookup(&mut self, id: u32) -> Option<usize>;
    fn stream_error(&mut self, id: u32, code: u32) -> i32;
    fn stream_headers(&mut self, stream: usize, headers: &[(&str, &str)]);
    fn stream_data(&mut self, stream: usize, frame: VlcH2Frame) -> i32;
    fn stream_end(&mut self, stream: usize);
    fn stream_reset(&mut self, stream: usize, code: u32) -> i32;
    fn stream_window_update(&mut self, stream: usize, credit: u32);
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum ParserState {
    Preface,
    Generic,
    HeadersBlock,
    Failed,
}

#[derive(Debug, Default)]
struct HeadersBlockState {
    sid: u32,
    eos: bool,
    buf: Vec<u8>,
}

/// HTTP/2 incoming frames parser (`struct vlc_h2_parser`).
pub struct VlcH2Parser<C: VlcH2ParserCallbacks> {
    cbs: C,
    state: ParserState,
    headers: HeadersBlockState,
    rcwd_size: u32,
}

impl<C: VlcH2ParserCallbacks> VlcH2Parser<C> {
    /// Initializes a new parser in the connection-preface state (`vlc_h2_parse_init`).
    pub fn new(cbs: C) -> Self {
        Self {
            cbs,
            state: ParserState::Preface,
            headers: HeadersBlockState::default(),
            rcwd_size: VLC_H2_DEFAULT_INIT_WINDOW,
        }
    }

    /// Consumes the parser and returns the underlying callback handler (`vlc_h2_parse_destroy`).
    pub fn into_callbacks(self) -> C {
        self.cbs
    }

    /// Borrows the underlying callback handler.
    pub fn callbacks(&self) -> &C {
        &self.cbs
    }

    /// Mutably borrows the underlying callback handler.
    pub fn callbacks_mut(&mut self) -> &mut C {
        &mut self.cbs
    }

    /// Returns the current receive congestion window size in bytes.
    pub fn receive_window(&self) -> u32 {
        self.rcwd_size
    }

    /// Parses a frame (and any chained `next` frames) (`vlc_h2_parse`).
    pub fn parse(&mut self, frame: VlcH2Frame) -> i32 {
        let mut current = Some(Box::new(frame));
        let mut ret = 0;

        while let Some(mut f) = current {
            current = f.next.take();
            let len = f.payload_length();
            let id = f.stream_id();
            ret = match self.state {
                ParserState::Preface => self.parse_preface(*f, len, id),
                ParserState::Generic => self.parse_generic(*f, len, id),
                ParserState::HeadersBlock => self.parse_headers_block(*f, len, id),
                ParserState::Failed => -1,
            };
            if ret != 0 {
                self.state = ParserState::Failed;
            }
        }
        ret
    }

    fn parse_error(&mut self, code: u32) -> i32 {
        self.cbs.error(code);
        -1
    }

    fn parse_preface(&mut self, frame: VlcH2Frame, len: usize, id: u32) -> i32 {
        if len > VLC_H2_DEFAULT_MAX_FRAME as usize
            || frame.frame_type() != VLC_H2_FRAME_SETTINGS
            || (frame.flags() & VLC_H2_SETTINGS_ACK) != 0
        {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }
        self.state = ParserState::Generic;
        self.parse_frame_settings(&frame, len, id)
    }

    fn parse_generic(&mut self, frame: VlcH2Frame, len: usize, id: u32) -> i32 {
        match frame.frame_type() {
            VLC_H2_FRAME_DATA => self.parse_frame_data(frame, len, id),
            VLC_H2_FRAME_HEADERS => self.parse_frame_headers(&frame, len, id),
            VLC_H2_FRAME_PRIORITY => self.parse_frame_priority(len, id),
            VLC_H2_FRAME_RST_STREAM => self.parse_frame_rst_stream(&frame, len, id),
            VLC_H2_FRAME_SETTINGS => self.parse_frame_settings(&frame, len, id),
            VLC_H2_FRAME_PUSH_PROMISE => self.parse_frame_push_promise(&frame, len, id),
            VLC_H2_FRAME_PING => self.parse_frame_ping(&frame, len, id),
            VLC_H2_FRAME_GOAWAY => self.parse_frame_goaway(&frame, len, id),
            VLC_H2_FRAME_WINDOW_UPDATE => self.parse_frame_window_update(&frame, len, id),
            VLC_H2_FRAME_CONTINUATION => self.parse_frame_continuation(&frame, len, id),
            _ => self.parse_frame_unknown(len, id),
        }
    }

    fn parse_headers_block(&mut self, frame: VlcH2Frame, len: usize, id: u32) -> i32 {
        if frame.frame_type() != VLC_H2_FRAME_CONTINUATION {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }
        self.parse_frame_continuation(&frame, len, id)
    }

    fn headers_start(&mut self, sid: u32, eos: bool) {
        self.state = ParserState::HeadersBlock;
        self.headers.sid = sid;
        self.headers.eos = eos;
        self.headers.buf.clear();
    }

    fn headers_append(&mut self, data: &[u8]) -> i32 {
        if self.headers.buf.len().checked_add(data.len()).is_none_or(|n| n > 65_536) {
            return self.parse_error(VLC_H2_INTERNAL_ERROR);
        }
        self.headers.buf.extend_from_slice(data);
        0
    }

    fn headers_end(&mut self) -> i32 {
        let decoded = match decode_hpack_literal_block(&self.headers.buf) {
            Ok(h) => h,
            Err(_) => return self.parse_error(VLC_H2_COMPRESSION_ERROR),
        };
        let sid = self.headers.sid;
        let eos = self.headers.eos;

        let val = if let Some(stream) = self.cbs.stream_lookup(sid) {
            let borrowed: Vec<(&str, &str)> = decoded
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            self.cbs.stream_headers(stream, &borrowed);
            if eos {
                self.cbs.stream_end(stream);
            }
            0
        } else {
            self.cbs.stream_error(sid, VLC_H2_REFUSED_STREAM)
        };

        self.state = ParserState::Generic;
        self.headers.sid = 0;
        self.headers.buf.clear();
        val
    }

    fn parse_frame_data(&mut self, frame: VlcH2Frame, mut len: usize, id: u32) -> i32 {
        if id == 0 {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }
        if len > VLC_H2_MAX_FRAME as usize {
            return self.cbs.stream_error(id, VLC_H2_FRAME_SIZE_ERROR);
        }
        let flags = frame.flags();
        let payload = frame.payload();
        if payload.len() < len {
            return self.cbs.stream_error(id, VLC_H2_FRAME_SIZE_ERROR);
        }
        if (flags & VLC_H2_DATA_PADDED) != 0 {
            if len < 1 || len < 1 + (payload[0] as usize) {
                return self.cbs.stream_error(id, VLC_H2_FRAME_SIZE_ERROR);
            }
            len -= 1 + (payload[0] as usize);
        }

        if len > self.rcwd_size as usize {
            return self.parse_error(VLC_H2_FLOW_CONTROL_ERROR);
        }
        self.rcwd_size -= len as u32;
        self.cbs.window_status(&mut self.rcwd_size);

        let Some(stream) = self.cbs.stream_lookup(id) else {
            return self.cbs.stream_error(id, VLC_H2_STREAM_CLOSED);
        };

        let ret = self.cbs.stream_data(stream, frame);
        if (flags & VLC_H2_DATA_END_STREAM) != 0 {
            self.cbs.stream_end(stream);
        }
        ret
    }

    fn parse_frame_headers(&mut self, frame: &VlcH2Frame, mut len: usize, id: u32) -> i32 {
        if id == 0 {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }
        if len > VLC_H2_MAX_FRAME as usize {
            return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
        }
        let flags = frame.flags();
        let mut ptr = frame.payload();
        if ptr.len() < len {
            return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
        }
        ptr = &ptr[..len];

        if (flags & VLC_H2_HEADERS_PADDED) != 0 {
            if len < 1 || len < 1 + (ptr[0] as usize) {
                return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
            }
            let pad = ptr[0] as usize;
            ptr = &ptr[1..len - pad];
            len = ptr.len();
        }

        if (flags & VLC_H2_HEADERS_PRIORITY) != 0 {
            if len < 5 {
                return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
            }
            ptr = &ptr[5..];
        }

        self.headers_start(id, (flags & VLC_H2_HEADERS_END_STREAM) != 0);
        let mut ret = self.headers_append(ptr);
        if ret == 0 && (flags & VLC_H2_HEADERS_END_HEADERS) != 0 {
            ret = self.headers_end();
        }
        ret
    }

    fn parse_frame_priority(&mut self, len: usize, id: u32) -> i32 {
        if id == 0 {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }
        if len != 5 {
            return self.cbs.stream_error(id, VLC_H2_FRAME_SIZE_ERROR);
        }
        0
    }

    fn parse_frame_rst_stream(&mut self, frame: &VlcH2Frame, len: usize, id: u32) -> i32 {
        if id == 0 {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }
        if len != 4 || frame.payload().len() < 4 {
            return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
        }
        let p = frame.payload();
        let code = u32::from_be_bytes([p[0], p[1], p[2], p[3]]);
        match self.cbs.stream_lookup(id) {
            Some(stream) => self.cbs.stream_reset(stream, code),
            None => 0,
        }
    }

    fn parse_frame_settings(&mut self, frame: &VlcH2Frame, len: usize, id: u32) -> i32 {
        if id != 0 {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }
        if len % 6 != 0 || len > VLC_H2_MAX_FRAME as usize {
            return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
        }
        if (frame.flags() & VLC_H2_SETTINGS_ACK) != 0 {
            if len != 0 {
                return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
            }
            return 0;
        }
        let payload = frame.payload();
        if payload.len() < len {
            return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
        }
        for chunk in payload[..len].chunks_exact(6) {
            let setting_id = u16::from_be_bytes([chunk[0], chunk[1]]);
            let value = u32::from_be_bytes([chunk[2], chunk[3], chunk[4], chunk[5]]);
            self.cbs.setting(setting_id, value);
        }
        self.cbs.settings_done()
    }

    fn parse_frame_push_promise(&mut self, frame: &VlcH2Frame, len: usize, id: u32) -> i32 {
        if id == 0 {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }
        if len > VLC_H2_MAX_FRAME as usize {
            return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
        }
        let payload = frame.payload();
        if (frame.flags() & VLC_H2_PUSH_PROMISE_PADDED) != 0
            && (len < 1 || payload.is_empty() || len < 1 + (payload[0] as usize))
        {
            return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
        }
        self.parse_error(VLC_H2_PROTOCOL_ERROR)
    }

    fn parse_frame_ping(&mut self, frame: &VlcH2Frame, len: usize, id: u32) -> i32 {
        if id != 0 {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }
        if len != 8 || frame.payload().len() < 8 {
            return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
        }
        if (frame.flags() & VLC_H2_PING_ACK) != 0 {
            return 0;
        }
        let p = frame.payload();
        let opaque = u64::from_ne_bytes([p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]]);
        self.cbs.ping(opaque)
    }

    fn parse_frame_goaway(&mut self, frame: &VlcH2Frame, len: usize, id: u32) -> i32 {
        if id != 0 {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }
        if len < 8 || len > VLC_H2_MAX_FRAME as usize || frame.payload().len() < 8 {
            return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
        }
        let p = frame.payload();
        let last_id = u32::from_be_bytes([p[0], p[1], p[2], p[3]]) & 0x7FFF_FFFF;
        let code = u32::from_be_bytes([p[4], p[5], p[6], p[7]]);
        self.cbs.reset(last_id, code)
    }

    fn parse_frame_window_update(&mut self, frame: &VlcH2Frame, len: usize, id: u32) -> i32 {
        if len != 4 || frame.payload().len() < 4 {
            if id == 0 {
                return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
            }
            return self.cbs.stream_error(id, VLC_H2_FRAME_SIZE_ERROR);
        }
        let p = frame.payload();
        let credit = u32::from_be_bytes([p[0], p[1], p[2], p[3]]) & 0x7FFF_FFFF;
        if credit == 0 {
            if id == 0 {
                return self.parse_error(VLC_H2_PROTOCOL_ERROR);
            }
            return self.cbs.stream_error(id, VLC_H2_PROTOCOL_ERROR);
        }
        if id == 0 {
            self.cbs.window_update(credit);
        } else if let Some(stream) = self.cbs.stream_lookup(id) {
            self.cbs.stream_window_update(stream, credit);
        }
        0
    }

    fn parse_frame_continuation(&mut self, frame: &VlcH2Frame, len: usize, id: u32) -> i32 {
        if id == 0 || id != self.headers.sid {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }
        if len > VLC_H2_MAX_FRAME as usize {
            return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
        }
        let payload = frame.payload();
        if payload.len() < len {
            return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
        }
        let mut ret = self.headers_append(&payload[..len]);
        if ret == 0 && (frame.flags() & VLC_H2_CONTINUATION_END_HEADERS) != 0 {
            ret = self.headers_end();
        }
        ret
    }

    fn parse_frame_unknown(&mut self, len: usize, id: u32) -> i32 {
        if len > VLC_H2_MAX_FRAME as usize {
            if id == 0 {
                return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
            }
            return self.cbs.stream_error(id, VLC_H2_FRAME_SIZE_ERROR);
        }
        0
    }
}

fn decode_hpack_int(buf: &[u8], pos: &mut usize, prefix_bits: u8) -> Result<usize, ()> {
    if *pos >= buf.len() {
        return Err(());
    }
    let mask = ((1u16 << prefix_bits) - 1) as u8;
    let mut val = (buf[*pos] & mask) as usize;
    *pos += 1;
    if val < mask as usize {
        return Ok(val);
    }
    let mut shift = 0u32;
    loop {
        if *pos >= buf.len() {
            return Err(());
        }
        let b = buf[*pos];
        *pos += 1;
        let add = ((b & 0x7f) as usize)
            .checked_shl(shift)
            .ok_or(())?;
        val = val.checked_add(add).ok_or(())?;
        if (b & 0x80) == 0 {
            return Ok(val);
        }
        shift = shift.checked_add(7).ok_or(())?;
        if shift > 28 {
            return Err(());
        }
    }
}

fn decode_hpack_str(buf: &[u8], pos: &mut usize) -> Result<String, ()> {
    if *pos >= buf.len() {
        return Err(());
    }
    let huffman = (buf[*pos] & 0x80) != 0;
    if huffman {
        return Err(());
    }
    let len = decode_hpack_int(buf, pos, 7)?;
    let end = pos.checked_add(len).ok_or(())?;
    if end > buf.len() {
        return Err(());
    }
    let s = std::str::from_utf8(&buf[*pos..end])
        .map_err(|_| ())?
        .to_owned();
    *pos = end;
    Ok(s)
}

fn decode_hpack_literal_block(buf: &[u8]) -> Result<Vec<(String, String)>, ()> {
    let mut pos = 0usize;
    let mut headers = Vec::new();
    while pos < buf.len() {
        if headers.len() >= VLC_H2_MAX_HEADERS {
            return Err(());
        }
        let first = buf[pos];
        // Support literal header field without indexing (0000xxxx) or never-indexed (0001xxxx)
        // with new name (index == 0).
        if (first & 0xe0) != 0x00 || (first & 0x0f) != 0x00 {
            return Err(());
        }
        pos += 1;
        let name = decode_hpack_str(buf, &mut pos)?;
        let value = decode_hpack_str(buf, &mut pos)?;
        headers.push((name, value));
    }
    Ok(headers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct TestCallbacks {
        settings: Vec<(u16, u32)>,
        settings_done_count: usize,
        pings: Vec<u64>,
        errors: Vec<u32>,
        resets: Vec<(u32, u32)>,
        window_updates: Vec<u32>,
        open_stream: Option<usize>,
        received_headers: Vec<(usize, Vec<(String, String)>)>,
        received_data: Vec<(usize, Vec<u8>)>,
        ended_streams: Vec<usize>,
        stream_errors: Vec<(u32, u32)>,
    }

    impl VlcH2ParserCallbacks for TestCallbacks {
        fn setting(&mut self, id: u16, value: u32) {
            self.settings.push((id, value));
        }

        fn settings_done(&mut self) -> i32 {
            self.settings_done_count += 1;
            0
        }

        fn ping(&mut self, opaque: u64) -> i32 {
            self.pings.push(opaque);
            0
        }

        fn error(&mut self, code: u32) {
            self.errors.push(code);
        }

        fn reset(&mut self, last_seq: u32, code: u32) -> i32 {
            self.resets.push((last_seq, code));
            0
        }

        fn window_status(&mut self, _rcwd: &mut u32) {}

        fn window_update(&mut self, credit: u32) {
            self.window_updates.push(credit);
        }

        fn stream_lookup(&mut self, id: u32) -> Option<usize> {
            self.open_stream.filter(|&s| s as u32 == id)
        }

        fn stream_error(&mut self, id: u32, code: u32) -> i32 {
            self.stream_errors.push((id, code));
            0
        }

        fn stream_headers(&mut self, stream: usize, headers: &[(&str, &str)]) {
            let owned = headers
                .iter()
                .map(|&(k, v)| (k.to_owned(), v.to_owned()))
                .collect();
            self.received_headers.push((stream, owned));
        }

        fn stream_data(&mut self, stream: usize, frame: VlcH2Frame) -> i32 {
            let data = vlc_h2_frame_data_get(&frame).unwrap().to_vec();
            self.received_data.push((stream, data));
            0
        }

        fn stream_end(&mut self, stream: usize) {
            self.ended_streams.push(stream);
        }

        fn stream_reset(&mut self, _stream: usize, _code: u32) -> i32 {
            0
        }

        fn stream_window_update(&mut self, _stream: usize, _credit: u32) {}
    }

    #[test]
    fn error_and_setting_names_match_upstream() {
        assert_eq!(vlc_h2_strerror(VLC_H2_NO_ERROR), "No error");
        assert_eq!(vlc_h2_strerror(VLC_H2_HTTP_1_1_REQUIRED), "Required HTTP/1.1");
        assert_eq!(vlc_h2_strerror(0xdead), "Unknown error");

        assert_eq!(
            vlc_h2_setting_name(VLC_H2_SETTING_HEADER_TABLE_SIZE),
            "Header table size"
        );
        assert_eq!(
            vlc_h2_setting_name(VLC_H2_SETTING_MAX_HEADER_LIST_SIZE),
            "Header list size"
        );
        assert_eq!(vlc_h2_setting_name(0x9999), "Unknown setting");
    }

    #[test]
    fn frame_constructors_and_padded_data_extraction() {
        let settings = vlc_h2_frame_settings();
        assert_eq!(settings.frame_type(), VLC_H2_FRAME_SETTINGS);
        assert_eq!(settings.stream_id(), 0);
        assert_eq!(settings.payload_length(), 30);
        assert_eq!(vlc_h2_frame_size(&settings), 39);

        let ack = vlc_h2_frame_settings_ack();
        assert_eq!(ack.flags(), VLC_H2_SETTINGS_ACK);
        assert_eq!(vlc_h2_frame_size(&ack), 9);

        let data = vlc_h2_frame_data(3, b"hello", true).unwrap();
        assert_eq!(data.stream_id(), 3);
        assert_eq!(data.flags(), VLC_H2_DATA_END_STREAM);
        assert_eq!(vlc_h2_frame_data_get(&data).unwrap(), b"hello");

        let mut padded = VlcH2Frame::alloc(VLC_H2_FRAME_DATA, VLC_H2_DATA_PADDED, 5, 8).unwrap();
        padded.payload_mut().copy_from_slice(&[3, b'a', b'b', b'c', b'd', 0, 0, 0]);
        assert_eq!(vlc_h2_frame_data_get(&padded).unwrap(), b"abcd");
    }

    #[test]
    fn headers_continuation_and_parser_roundtrip() {
        let mut cbs = TestCallbacks::default();
        cbs.open_stream = Some(1);
        let mut parser = VlcH2Parser::new(cbs);

        // Preface requires an un-acked SETTINGS frame first.
        let settings = vlc_h2_frame_settings();
        assert_eq!(parser.parse(settings), 0);
        assert_eq!(parser.callbacks().settings_done_count, 1);
        assert_eq!(parser.callbacks().settings.len(), 5);

        // Force HEADERS + CONTINUATION split with small MTU.
        let hdrs = vlc_h2_frame_headers(
            1,
            8,
            true,
            &[(":method", "GET"), (":path", "/stream.ts")],
        )
        .unwrap();
        assert!(hdrs.next.is_some());
        assert_eq!(parser.parse(hdrs), 0);

        assert_eq!(parser.callbacks().received_headers.len(), 1);
        assert_eq!(
            parser.callbacks().received_headers[0].1,
            vec![
                (":method".to_owned(), "GET".to_owned()),
                (":path".to_owned(), "/stream.ts".to_owned()),
            ]
        );
        assert_eq!(parser.callbacks().ended_streams, vec![1]);

        let data = vlc_h2_frame_data(1, b"payload", false).unwrap();
        assert_eq!(parser.parse(data), 0);
        assert_eq!(parser.callbacks().received_data, vec![(1, b"payload".to_vec())]);

        let missing_stream_data = vlc_h2_frame_data(99, b"drop", false).unwrap();
        assert_eq!(parser.parse(missing_stream_data), 0);
        assert_eq!(
            parser.callbacks().stream_errors,
            vec![(99, VLC_H2_STREAM_CLOSED)]
        );

        let ping = vlc_h2_frame_ping(0x1234_5678_9abc_def0);
        assert_eq!(parser.parse(ping), 0);
        assert_eq!(parser.callbacks().pings, vec![0x1234_5678_9abc_def0]);

        let win = vlc_h2_frame_window_update(0, 1024).unwrap();
        assert_eq!(parser.parse(win), 0);
        assert_eq!(parser.callbacks().window_updates, vec![1024]);

        let goaway = vlc_h2_frame_goaway(1, VLC_H2_NO_ERROR).unwrap();
        assert_eq!(parser.parse(goaway), 0);
        assert_eq!(parser.callbacks().resets, vec![(1, VLC_H2_NO_ERROR)]);
    }

    #[test]
    fn parser_rejects_bad_preface_and_control_frames() {
        let mut parser = VlcH2Parser::new(TestCallbacks::default());
        let bad_preface = vlc_h2_frame_ping(42);
        assert_eq!(parser.parse(bad_preface), -1);
        assert_eq!(parser.callbacks().errors, vec![VLC_H2_PROTOCOL_ERROR]);
    }
}
