//! Pure-Rust port of `videolan/vlc` `modules/access/http/h2frame.c`
//! (and matching declarations from `modules/access/http/h2frame.h`).
//!
//! Copyright (C) 2015 Rémi Denis-Courmont
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or (at
//! your option) any later version.

use crate::prelude::*;

/* ------------------------------------------------------------------------- */
/* Protocol & implementation constants (from h2frame.h / h2frame.c)          */
/* ------------------------------------------------------------------------- */

/// Header (compression) table size advertised in SETTINGS.
pub const VLC_H2_MAX_HEADER_TABLE: usize = 4096;
/// Concurrent peer-initiated streams advertised in SETTINGS (0 = push disabled).
pub const VLC_H2_MAX_STREAMS: u32 = 0;
/// Initial congestion window size advertised in SETTINGS.
pub const VLC_H2_INIT_WINDOW: u32 = 1_048_575;
/// Maximum frame payload size advertised in SETTINGS.
pub const VLC_H2_MAX_FRAME: usize = 1_048_576;
/// Maximum decompressed header list size advertised in SETTINGS.
pub const VLC_H2_MAX_HEADER_LIST: usize = 65_536;

/// HTTP/2 protocol default header table size.
pub const VLC_H2_DEFAULT_MAX_HEADER_TABLE: usize = 4096;
/// HTTP/2 protocol default initial flow-control window size.
pub const VLC_H2_DEFAULT_INIT_WINDOW: u32 = 65_535;
/// HTTP/2 minimum legal `SETTINGS_MAX_FRAME_SIZE`.
pub const VLC_H2_MIN_MAX_FRAME: usize = 16_384;
/// HTTP/2 protocol default maximum frame payload size.
pub const VLC_H2_DEFAULT_MAX_FRAME: usize = 16_384;
/// HTTP/2 protocol hard maximum frame payload size (`2^24 - 1`).
pub const VLC_H2_MAX_MAX_FRAME: usize = 16_777_215;

/// Maximum number of decoded header fields per header block.
pub const VLC_H2_MAX_HEADERS: usize = 255;

/// Maximum accumulated compressed header block size across HEADERS + CONTINUATION.
pub const VLC_H2_MAX_HEADER_BLOCK_SIZE: usize = 65_536;

/// HTTP/2 fixed frame header length in bytes.
pub const VLC_H2_FRAME_HEADER_LEN: usize = 9;

/* ------------------------------------------------------------------------- */
/* Frame types & flags                                                       */
/* ------------------------------------------------------------------------- */

/// HTTP/2 frame type codes (RFC 7540 Section 6).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum VlcH2FrameType {
    Data = 0x00,
    Headers = 0x01,
    Priority = 0x02,
    RstStream = 0x03,
    Settings = 0x04,
    PushPromise = 0x05,
    Ping = 0x06,
    Goaway = 0x07,
    WindowUpdate = 0x08,
    Continuation = 0x09,
}

impl VlcH2FrameType {
    /// Convert a raw wire frame type byte into `VlcH2FrameType`, if known.
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x00 => Some(Self::Data),
            0x01 => Some(Self::Headers),
            0x02 => Some(Self::Priority),
            0x03 => Some(Self::RstStream),
            0x04 => Some(Self::Settings),
            0x05 => Some(Self::PushPromise),
            0x06 => Some(Self::Ping),
            0x07 => Some(Self::Goaway),
            0x08 => Some(Self::WindowUpdate),
            0x09 => Some(Self::Continuation),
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

/* ------------------------------------------------------------------------- */
/* Error codes & settings identifiers                                        */
/* ------------------------------------------------------------------------- */

/// HTTP/2 error codes (`enum vlc_h2_error`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VlcH2Error {
    NoError = 0x00,
    ProtocolError = 0x01,
    InternalError = 0x02,
    FlowControlError = 0x03,
    SettingsTimeout = 0x04,
    StreamClosed = 0x05,
    FrameSizeError = 0x06,
    RefusedStream = 0x07,
    Cancel = 0x08,
    CompressionError = 0x09,
    ConnectError = 0x0a,
    EnhanceYourCalm = 0x0b,
    InadequateSecurity = 0x0c,
    Http11Required = 0x0d,
}

impl VlcH2Error {
    pub const fn as_u32(self) -> u32 {
        self as u32
    }
}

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

/// HTTP/2 SETTINGS parameter identifiers (`enum vlc_h2_setting`).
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

pub const VLC_H2_SETTING_HEADER_TABLE_SIZE: u16 = VlcH2Setting::HeaderTableSize as u16;
pub const VLC_H2_SETTING_ENABLE_PUSH: u16 = VlcH2Setting::EnablePush as u16;
pub const VLC_H2_SETTING_MAX_CONCURRENT_STREAMS: u16 = VlcH2Setting::MaxConcurrentStreams as u16;
pub const VLC_H2_SETTING_INITIAL_WINDOW_SIZE: u16 = VlcH2Setting::InitialWindowSize as u16;
pub const VLC_H2_SETTING_MAX_FRAME_SIZE: u16 = VlcH2Setting::MaxFrameSize as u16;
pub const VLC_H2_SETTING_MAX_HEADER_LIST_SIZE: u16 = VlcH2Setting::MaxHeaderListSize as u16;

/// Returns the human-readable name for a frame type (`vlc_h2_type_name`).
pub const fn vlc_h2_type_name(frame_type: u8) -> &'static str {
    match frame_type {
        0 => "DATA",
        1 => "HEADERS",
        2 => "PRIORITY",
        3 => "RST_STREAM",
        4 => "SETTINGS",
        5 => "PUSH_PROMISE",
        6 => "PING",
        7 => "GOAWAY",
        8 => "WINDOW_UPDATE",
        9 => "CONTINUATION",
        _ => "<unknown>",
    }
}

/// Returns the human-readable name for an HTTP/2 setting ID (`vlc_h2_setting_name`).
pub const fn vlc_h2_setting_name(id: u16) -> &'static str {
    match id {
        VLC_H2_SETTING_HEADER_TABLE_SIZE => "Header table size",
        VLC_H2_SETTING_ENABLE_PUSH => "Enable push",
        VLC_H2_SETTING_MAX_CONCURRENT_STREAMS => "Concurrent streams",
        VLC_H2_SETTING_INITIAL_WINDOW_SIZE => "Initial window size",
        VLC_H2_SETTING_MAX_FRAME_SIZE => "Frame size",
        VLC_H2_SETTING_MAX_HEADER_LIST_SIZE => "Header list size",
        _ => "Unknown setting",
    }
}

/// Returns the human-readable description for an HTTP/2 error code (`vlc_h2_strerror`).
pub const fn vlc_h2_strerror(code: u32) -> &'static str {
    match code {
        VLC_H2_NO_ERROR => "No error",
        VLC_H2_PROTOCOL_ERROR => "Protocol error",
        VLC_H2_INTERNAL_ERROR => "Internal error",
        VLC_H2_FLOW_CONTROL_ERROR => "Flow control error",
        VLC_H2_SETTINGS_TIMEOUT => "Settings time-out",
        VLC_H2_STREAM_CLOSED => "Stream closed",
        VLC_H2_FRAME_SIZE_ERROR => "Frame size error",
        VLC_H2_REFUSED_STREAM => "Refused stream",
        VLC_H2_CANCEL => "Cancellation",
        VLC_H2_COMPRESSION_ERROR => "Compression error",
        VLC_H2_CONNECT_ERROR => "CONNECT error",
        VLC_H2_ENHANCE_YOUR_CALM => "Excessive load",
        VLC_H2_INADEQUATE_SECURITY => "Inadequate security",
        VLC_H2_HTTP_1_1_REQUIRED => "Required HTTP/1.1",
        _ => "Unknown error",
    }
}

/* ------------------------------------------------------------------------- */
/* VlcH2Frame                                                                */
/* ------------------------------------------------------------------------- */

/// Serialized HTTP/2 frame (`struct vlc_h2_frame`): 9-byte header + payload.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcH2Frame {
    pub data: Vec<u8>,
}

impl VlcH2Frame {
    /// Allocates an HTTP/2 frame with the given header fields and zero-initialized payload
    /// (`vlc_h2_frame_alloc`).
    pub fn alloc(frame_type: u8, flags: u8, stream_id: u32, length: usize) -> VlcResult<Self> {
        if (stream_id >> 31) != 0 {
            return Err(VlcError::InvalidArg(
                "HTTP/2 stream_id must fit in 31 bits".into(),
            ));
        }
        if length > VLC_H2_MAX_MAX_FRAME {
            return Err(VlcError::InvalidArg(format!(
                "HTTP/2 frame length {length} exceeds maximum {VLC_H2_MAX_MAX_FRAME}"
            )));
        }

        let mut data = vec![0u8; VLC_H2_FRAME_HEADER_LEN + length];
        data[0] = ((length >> 16) & 0xff) as u8;
        data[1] = ((length >> 8) & 0xff) as u8;
        data[2] = (length & 0xff) as u8;
        data[3] = frame_type;
        data[4] = flags;
        data[5..9].copy_from_slice(&stream_id.to_be_bytes());

        Ok(Self { data })
    }

    /// Wraps raw wire bytes (9-byte header + payload) into a `VlcH2Frame`, validating
    /// that the buffer contains at least 9 bytes and matches the encoded payload length.
    pub fn from_wire_bytes(data: Vec<u8>) -> VlcResult<Self> {
        if data.len() < VLC_H2_FRAME_HEADER_LEN {
            return Err(VlcError::InvalidArg(
                "HTTP/2 frame buffer shorter than 9-byte header".into(),
            ));
        }
        let encoded_len =
            ((data[0] as usize) << 16) | ((data[1] as usize) << 8) | (data[2] as usize);
        if data.len() - VLC_H2_FRAME_HEADER_LEN != encoded_len {
            return Err(VlcError::InvalidArg(format!(
                "HTTP/2 frame payload size {} does not match header length {}",
                data.len() - VLC_H2_FRAME_HEADER_LEN,
                encoded_len
            )));
        }
        Ok(Self { data })
    }

    /// Returns the 24-bit payload length (`vlc_h2_frame_length`).
    #[inline]
    pub fn length(&self) -> usize {
        ((self.data[0] as usize) << 16)
            | ((self.data[1] as usize) << 8)
            | (self.data[2] as usize)
    }

    /// Returns total serialized frame size in bytes (`vlc_h2_frame_size`).
    #[inline]
    pub fn size(&self) -> usize {
        VLC_H2_FRAME_HEADER_LEN + self.length()
    }

    /// Returns the frame type byte (`vlc_h2_frame_type`).
    #[inline]
    pub fn frame_type(&self) -> u8 {
        self.data[3]
    }

    /// Returns the frame flags byte (`vlc_h2_frame_flags`).
    #[inline]
    pub fn flags(&self) -> u8 {
        self.data[4]
    }

    /// Returns the 31-bit stream identifier (`vlc_h2_frame_id`).
    #[inline]
    pub fn stream_id(&self) -> u32 {
        u32::from_be_bytes([self.data[5], self.data[6], self.data[7], self.data[8]]) & 0x7FFF_FFFF
    }

    /// Returns an immutable slice of the frame payload (`vlc_h2_frame_payload`).
    #[inline]
    pub fn payload(&self) -> &[u8] {
        &self.data[VLC_H2_FRAME_HEADER_LEN..]
    }

    /// Returns a mutable slice of the frame payload (`vlc_h2_frame_payload`).
    #[inline]
    pub fn payload_mut(&mut self) -> &mut [u8] {
        &mut self.data[VLC_H2_FRAME_HEADER_LEN..]
    }

    /// Extracts the unpadded application payload of a validated `DATA` frame
    /// (`vlc_h2_frame_data_get`).
    pub fn data_get(&self) -> VlcResult<&[u8]> {
        if self.frame_type() != VlcH2FrameType::Data as u8 {
            return Err(VlcError::InvalidArg("frame is not an HTTP/2 DATA frame".into()));
        }

        let mut len = self.length();
        let mut ptr = self.payload();

        if (self.flags() & VLC_H2_DATA_PADDED) != 0 {
            if len < 1 {
                return Err(VlcError::InvalidArg("padded DATA frame missing pad length".into()));
            }
            let pad = ptr[0] as usize;
            if len < 1 + pad {
                return Err(VlcError::InvalidArg("DATA frame padding exceeds payload".into()));
            }
            len -= 1 + pad;
            ptr = &ptr[1..];
        }

        Ok(&ptr[..len])
    }

    /// Formats a diagnostic debug line matching `vlc_h2_frame_dump`.
    pub fn dump_string(&self, msg: &str) -> String {
        let len = self.length();
        let ftype = self.frame_type();
        let flags = self.flags();
        let sid = self.stream_id();
        let name = vlc_h2_type_name(ftype);

        if sid != 0 {
            format!(
                "{msg} {name} (0x{ftype:02x}) frame of {len} bytes, flags 0x{flags:02x}, stream {sid}"
            )
        } else {
            format!(
                "{msg} {name} (0x{ftype:02x}) frame of {len} bytes, flags 0x{flags:02x}, global"
            )
        }
    }
}

/// Returns total serialized frame size (`vlc_h2_frame_size`).
#[inline]
pub fn vlc_h2_frame_size(frame: &VlcH2Frame) -> usize {
    frame.size()
}

/// Extracts the unpadded payload slice from a DATA frame (`vlc_h2_frame_data_get`).
#[inline]
pub fn vlc_h2_frame_data_get(frame: &VlcH2Frame) -> VlcResult<&[u8]> {
    frame.data_get()
}

/// Formats a frame dump message (`vlc_h2_frame_dump`).
#[inline]
pub fn vlc_h2_frame_dump(frame: &VlcH2Frame, msg: &str) -> String {
    frame.dump_string(msg)
}

/* ------------------------------------------------------------------------- */
/* Self-contained HPACK codec (RFC 7541 subset for standalone compilation)    */
/* ------------------------------------------------------------------------- */

/// Trait abstracting HPACK header block decoding so callers can plug in a full
/// RFC 7541 decoder or use the built-in `DefaultHpackDecoder`.
pub trait HpackDecoder {
    /// Decodes a compressed HPACK header block into `(name, value)` pairs,
    /// enforcing `max_headers`.
    fn decode(&mut self, data: &[u8], max_headers: usize) -> Result<Vec<(String, String)>, ()>;
}

/// Trait abstracting HPACK header block encoding.
pub trait HpackEncoder {
    /// Encodes `(name, value)` header pairs into an HPACK header block.
    fn encode(&mut self, headers: &[(&str, &str)]) -> Vec<u8>;
}

const HPACK_STATIC_TABLE: &[(&str, &str)] = &[
    (":authority", ""),
    (":method", "GET"),
    (":method", "POST"),
    (":path", "/"),
    (":path", "/index.html"),
    (":scheme", "http"),
    (":scheme", "https"),
    (":status", "200"),
    (":status", "204"),
    (":status", "206"),
    (":status", "304"),
    (":status", "400"),
    (":status", "404"),
    (":status", "500"),
    ("accept-charset", ""),
    ("accept-encoding", "gzip, deflate"),
    ("accept-language", ""),
    ("accept-ranges", ""),
    ("accept", ""),
    ("access-control-allow-origin", ""),
    ("age", ""),
    ("allow", ""),
    ("authorization", ""),
    ("cache-control", ""),
    ("content-disposition", ""),
    ("content-encoding", ""),
    ("content-language", ""),
    ("content-length", ""),
    ("content-location", ""),
    ("content-range", ""),
    ("content-type", ""),
    ("cookie", ""),
    ("date", ""),
    ("etag", ""),
    ("expect", ""),
    ("expires", ""),
    ("from", ""),
    ("host", ""),
    ("if-match", ""),
    ("if-modified-since", ""),
    ("if-none-match", ""),
    ("if-range", ""),
    ("if-unmodified-since", ""),
    ("last-modified", ""),
    ("link", ""),
    ("location", ""),
    ("max-forwards", ""),
    ("proxy-authenticate", ""),
    ("proxy-authorization", ""),
    ("range", ""),
    ("referer", ""),
    ("refresh", ""),
    ("retry-after", ""),
    ("server", ""),
    ("set-cookie", ""),
    ("strict-transport-security", ""),
    ("transfer-encoding", ""),
    ("user-agent", ""),
    ("vary", ""),
    ("via", ""),
    ("www-authenticate", ""),
];

fn hpack_encode_int(prefix_bits: u8, prefix_mask: u8, mut value: usize, out: &mut Vec<u8>) {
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

fn hpack_decode_int(data: &[u8], pos: &mut usize, prefix_bits: u8) -> Result<usize, ()> {
    if *pos >= data.len() {
        return Err(());
    }
    let max_prefix = (1usize << prefix_bits) - 1;
    let first = (data[*pos] as usize) & max_prefix;
    *pos += 1;
    if first < max_prefix {
        return Ok(first);
    }

    let mut value = max_prefix;
    let mut shift = 0u32;
    loop {
        if *pos >= data.len() || shift >= 28 {
            return Err(());
        }
        let b = data[*pos] as usize;
        *pos += 1;
        value = value.checked_add((b & 0x7f) << shift).ok_or(())?;
        if (b & 0x80) == 0 {
            return Ok(value);
        }
        shift += 7;
    }
}

fn hpack_decode_literal_str(data: &[u8], pos: &mut usize) -> Result<String, ()> {
    if *pos >= data.len() {
        return Err(());
    }
    let huffman = (data[*pos] & 0x80) != 0;
    let len = hpack_decode_int(data, pos, 7)?;
    if *pos + len > data.len() {
        return Err(());
    }
    let bytes = &data[*pos..*pos + len];
    *pos += len;
    if huffman {
        return Err(());
    }
    Ok(String::from_utf8_lossy(bytes).into_owned())
}

/// Self-contained RFC 7541 HPACK encoder (literal never-indexed / static-indexed).
#[derive(Debug, Default, Clone)]
pub struct DefaultHpackEncoder;

impl HpackEncoder for DefaultHpackEncoder {
    fn encode(&mut self, headers: &[(&str, &str)]) -> Vec<u8> {
        let mut out = Vec::new();
        for &(name, value) in headers {
            if let Some(idx) = HPACK_STATIC_TABLE
                .iter()
                .position(|&(n, v)| n == name && v == value)
            {
                hpack_encode_int(7, 0x80, idx + 1, &mut out);
                continue;
            }
            if let Some(idx) = HPACK_STATIC_TABLE.iter().position(|&(n, _)| n == name) {
                hpack_encode_int(4, 0x10, idx + 1, &mut out);
            } else {
                out.push(0x10);
                hpack_encode_int(7, 0x00, name.len(), &mut out);
                out.extend_from_slice(name.as_bytes());
            }
            hpack_encode_int(7, 0x00, value.len(), &mut out);
            out.extend_from_slice(value.as_bytes());
        }
        out
    }
}

/// Self-contained RFC 7541 HPACK decoder supporting static + dynamic table and
/// non-Huffman string literals.
#[derive(Debug, Clone)]
pub struct DefaultHpackDecoder {
    max_table_size: usize,
    table_size: usize,
    dynamic_table: Vec<(String, String)>,
}

impl DefaultHpackDecoder {
    pub fn new(max_table_size: usize) -> Self {
        Self {
            max_table_size,
            table_size: 0,
            dynamic_table: Vec::new(),
        }
    }

    fn entry_size(name: &str, value: &str) -> usize {
        name.len() + value.len() + 32
    }

    fn evict_to(&mut self, limit: usize) {
        while self.table_size > limit {
            if let Some((n, v)) = self.dynamic_table.pop() {
                self.table_size = self.table_size.saturating_sub(Self::entry_size(&n, &v));
            } else {
                self.table_size = 0;
                break;
            }
        }
    }

    fn insert_dynamic(&mut self, name: String, value: String) {
        let sz = Self::entry_size(&name, &value);
        if sz > self.max_table_size {
            self.dynamic_table.clear();
            self.table_size = 0;
            return;
        }
        self.evict_to(self.max_table_size - sz);
        self.dynamic_table.insert(0, (name, value));
        self.table_size += sz;
    }

    fn lookup_index(&self, index: usize) -> Result<(&str, &str), ()> {
        if index == 0 {
            return Err(());
        }
        let s_len = HPACK_STATIC_TABLE.len();
        if index <= s_len {
            return Ok(HPACK_STATIC_TABLE[index - 1]);
        }
        let d_idx = index - s_len - 1;
        self.dynamic_table
            .get(d_idx)
            .map(|(n, v)| (n.as_str(), v.as_str()))
            .ok_or(())
    }
}

impl Default for DefaultHpackDecoder {
    fn default() -> Self {
        Self::new(VLC_H2_MAX_HEADER_TABLE)
    }
}

impl HpackDecoder for DefaultHpackDecoder {
    fn decode(&mut self, data: &[u8], max_headers: usize) -> Result<Vec<(String, String)>, ()> {
        let mut out = Vec::new();
        let mut pos = 0usize;

        while pos < data.len() {
            let b = data[pos];
            if (b & 0x80) != 0 {
                // Indexed Header Field Representation
                let idx = hpack_decode_int(data, &mut pos, 7)?;
                let (n, v) = self.lookup_index(idx)?;
                if out.len() >= max_headers {
                    return Err(());
                }
                out.push((n.to_owned(), v.to_owned()));
            } else if (b & 0x40) != 0 {
                // Literal Header Field with Incremental Indexing
                let idx = hpack_decode_int(data, &mut pos, 6)?;
                let name = if idx == 0 {
                    hpack_decode_literal_str(data, &mut pos)?
                } else {
                    self.lookup_index(idx)?.0.to_owned()
                };
                let value = hpack_decode_literal_str(data, &mut pos)?;
                if out.len() >= max_headers {
                    return Err(());
                }
                self.insert_dynamic(name.clone(), value.clone());
                out.push((name, value));
            } else if (b & 0x20) != 0 {
                // Dynamic Table Size Update
                let new_max = hpack_decode_int(data, &mut pos, 5)?;
                if new_max > self.max_table_size {
                    return Err(());
                }
                self.evict_to(new_max);
            } else {
                // Literal Header Field without Indexing / Never Indexed
                let idx = hpack_decode_int(data, &mut pos, 4)?;
                let name = if idx == 0 {
                    hpack_decode_literal_str(data, &mut pos)?
                } else {
                    self.lookup_index(idx)?.0.to_owned()
                };
                let value = hpack_decode_literal_str(data, &mut pos)?;
                if out.len() >= max_headers {
                    return Err(());
                }
                out.push((name, value));
            }
        }

        Ok(out)
    }
}

/* ------------------------------------------------------------------------- */
/* Frame constructors                                                        */
/* ------------------------------------------------------------------------- */

/// Formats a `HEADERS` frame (and `CONTINUATION` frames if the HPACK block
/// exceeds `mtu`) using a custom `HpackEncoder`.
pub fn vlc_h2_frame_headers_with_encoder<E: HpackEncoder>(
    stream_id: u32,
    mtu: usize,
    eos: bool,
    headers: &[(&str, &str)],
    encoder: &mut E,
) -> VlcResult<Vec<VlcH2Frame>> {
    if mtu == 0 {
        return Err(VlcError::InvalidArg("HTTP/2 MTU must be non-zero".into()));
    }

    let mut flags = if eos { VLC_H2_HEADERS_END_STREAM } else { 0 };
    let payload = encoder.encode(headers);
    let mut len = payload.len();

    if len <= mtu {
        flags |= VLC_H2_HEADERS_END_HEADERS;
        let mut frame =
            VlcH2Frame::alloc(VlcH2FrameType::Headers as u8, flags, stream_id, len)?;
        frame.payload_mut().copy_from_slice(&payload);
        return Ok(vec![frame]);
    }

    let mut frames = Vec::with_capacity((len + mtu - 1) / mtu);
    let mut offset = 0usize;
    let mut frame_type = VlcH2FrameType::Headers as u8;

    while len > mtu {
        let mut frame = VlcH2Frame::alloc(frame_type, flags, stream_id, mtu)?;
        frame
            .payload_mut()
            .copy_from_slice(&payload[offset..offset + mtu]);
        frames.push(frame);

        frame_type = VlcH2FrameType::Continuation as u8;
        flags = 0;
        offset += mtu;
        len -= mtu;
    }

    flags |= VLC_H2_CONTINUATION_END_HEADERS;
    let mut last = VlcH2Frame::alloc(frame_type, flags, stream_id, len)?;
    last.payload_mut()
        .copy_from_slice(&payload[offset..offset + len]);
    frames.push(last);

    Ok(frames)
}

/// Formats a `HEADERS` frame chain (`vlc_h2_frame_headers`) using `DefaultHpackEncoder`.
pub fn vlc_h2_frame_headers(
    stream_id: u32,
    mtu: usize,
    eos: bool,
    headers: &[(&str, &str)],
) -> VlcResult<Vec<VlcH2Frame>> {
    let mut enc = DefaultHpackEncoder;
    vlc_h2_frame_headers_with_encoder(stream_id, mtu, eos, headers, &mut enc)
}

/// Formats a `DATA` frame (`vlc_h2_frame_data`).
pub fn vlc_h2_frame_data(stream_id: u32, buf: &[u8], eos: bool) -> VlcResult<VlcH2Frame> {
    let flags = if eos { VLC_H2_DATA_END_STREAM } else { 0 };
    let mut frame = VlcH2Frame::alloc(VlcH2FrameType::Data as u8, flags, stream_id, buf.len())?;
    if !buf.is_empty() {
        frame.payload_mut().copy_from_slice(buf);
    }
    Ok(frame)
}

/// Formats a `RST_STREAM` frame (`vlc_h2_frame_rst_stream`).
pub fn vlc_h2_frame_rst_stream(stream_id: u32, error_code: u32) -> VlcResult<VlcH2Frame> {
    let mut frame = VlcH2Frame::alloc(VlcH2FrameType::RstStream as u8, 0, stream_id, 4)?;
    frame.payload_mut().copy_from_slice(&error_code.to_be_bytes());
    Ok(frame)
}

/// Formats our initial `SETTINGS` frame (`vlc_h2_frame_settings`).
pub fn vlc_h2_frame_settings() -> VlcResult<VlcH2Frame> {
    const {
        assert!(VLC_H2_INIT_WINDOW < 2_147_483_648);
        assert!(VLC_H2_MAX_FRAME >= 16_384 && VLC_H2_MAX_FRAME < 16_777_216);
    }

    let mut pairs: Vec<(u16, u32)> = Vec::with_capacity(6);
    if VLC_H2_MAX_HEADER_TABLE != VLC_H2_DEFAULT_MAX_HEADER_TABLE {
        pairs.push((VLC_H2_SETTING_HEADER_TABLE_SIZE, VLC_H2_MAX_HEADER_TABLE as u32));
    }
    pairs.push((VLC_H2_SETTING_ENABLE_PUSH, 0));
    pairs.push((VLC_H2_SETTING_MAX_CONCURRENT_STREAMS, VLC_H2_MAX_STREAMS));
    if VLC_H2_INIT_WINDOW != VLC_H2_DEFAULT_INIT_WINDOW {
        pairs.push((VLC_H2_SETTING_INITIAL_WINDOW_SIZE, VLC_H2_INIT_WINDOW));
    }
    if VLC_H2_MAX_FRAME != VLC_H2_DEFAULT_MAX_FRAME {
        pairs.push((VLC_H2_SETTING_MAX_FRAME_SIZE, VLC_H2_MAX_FRAME as u32));
    }
    pairs.push((VLC_H2_SETTING_MAX_HEADER_LIST_SIZE, VLC_H2_MAX_HEADER_LIST as u32));

    let mut frame = VlcH2Frame::alloc(VlcH2FrameType::Settings as u8, 0, 0, pairs.len() * 6)?;
    let p = frame.payload_mut();
    for (i, &(id, val)) in pairs.iter().enumerate() {
        let off = i * 6;
        p[off..off + 2].copy_from_slice(&id.to_be_bytes());
        p[off + 2..off + 6].copy_from_slice(&val.to_be_bytes());
    }
    Ok(frame)
}

/// Formats an empty `SETTINGS` ACK frame (`vlc_h2_frame_settings_ack`).
pub fn vlc_h2_frame_settings_ack() -> VlcResult<VlcH2Frame> {
    VlcH2Frame::alloc(VlcH2FrameType::Settings as u8, VLC_H2_SETTINGS_ACK, 0, 0)
}

/// Formats a `PING` frame (`vlc_h2_frame_ping`).
pub fn vlc_h2_frame_ping(opaque: u64) -> VlcResult<VlcH2Frame> {
    let mut frame = VlcH2Frame::alloc(VlcH2FrameType::Ping as u8, 0, 0, 8)?;
    frame.payload_mut().copy_from_slice(&opaque.to_ne_bytes());
    Ok(frame)
}

/// Formats a `PING` ACK (`pong`) frame (`vlc_h2_frame_pong`).
pub fn vlc_h2_frame_pong(opaque: u64) -> VlcResult<VlcH2Frame> {
    let mut frame = VlcH2Frame::alloc(VlcH2FrameType::Ping as u8, VLC_H2_PING_ACK, 0, 8)?;
    frame.payload_mut().copy_from_slice(&opaque.to_ne_bytes());
    Ok(frame)
}

/// Formats a `GOAWAY` frame (`vlc_h2_frame_goaway`).
pub fn vlc_h2_frame_goaway(last_stream_id: u32, error_code: u32) -> VlcResult<VlcH2Frame> {
    let mut frame = VlcH2Frame::alloc(VlcH2FrameType::Goaway as u8, 0, 0, 8)?;
    let p = frame.payload_mut();
    p[0..4].copy_from_slice(&last_stream_id.to_be_bytes());
    p[4..8].copy_from_slice(&error_code.to_be_bytes());
    Ok(frame)
}

/// Formats a `WINDOW_UPDATE` frame (`vlc_h2_frame_window_update`).
pub fn vlc_h2_frame_window_update(stream_id: u32, credit: u32) -> VlcResult<VlcH2Frame> {
    let mut frame =
        VlcH2Frame::alloc(VlcH2FrameType::WindowUpdate as u8, 0, stream_id, 4)?;
    frame.payload_mut().copy_from_slice(&credit.to_be_bytes());
    Ok(frame)
}

/* ------------------------------------------------------------------------- */
/* Parser callbacks & state machine                                          */
/* ------------------------------------------------------------------------- */

/// Callbacks invoked by `VlcH2Parser` (`struct vlc_h2_parser_cbs`).
pub trait VlcH2ParserCallbacks {
    type StreamHandle: Copy;

    fn setting(&mut self, id: u16, value: u32);
    fn settings_done(&mut self) -> VlcResult<()>;
    fn ping(&mut self, opaque: u64) -> VlcResult<()>;
    fn error(&mut self, code: u32);
    fn reset(&mut self, last_seq: u32, code: u32) -> VlcResult<()>;
    fn window_status(&mut self, rcwd: &mut u32);
    fn window_update(&mut self, credit: u32);

    fn stream_lookup(&mut self, id: u32) -> Option<Self::StreamHandle>;
    fn stream_error(&mut self, id: u32, code: u32) -> VlcResult<()>;
    fn stream_headers(&mut self, stream: Self::StreamHandle, headers: &[(String, String)]);
    fn stream_data(&mut self, stream: Self::StreamHandle, frame: VlcH2Frame) -> VlcResult<()>;
    fn stream_end(&mut self, stream: Self::StreamHandle);
    fn stream_reset(&mut self, stream: Self::StreamHandle, code: u32) -> VlcResult<()>;
    fn stream_window_update(&mut self, stream: Self::StreamHandle, credit: u32);
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum ParserState {
    Preface,
    Generic,
    HeadersBlock,
    Failed,
}

#[derive(Debug, Clone)]
struct HeadersAccum<D> {
    sid: u32,
    eos: bool,
    buf: Vec<u8>,
    decoder: D,
}

/// HTTP/2 incoming frames parser (`struct vlc_h2_parser`).
#[derive(Debug)]
pub struct VlcH2Parser<C, D = DefaultHpackDecoder> {
    cbs: C,
    state: ParserState,
    headers: HeadersAccum<D>,
    rcwd_size: u32,
}

impl<C: VlcH2ParserCallbacks> VlcH2Parser<C, DefaultHpackDecoder> {
    /// Initializes a new parser with the built-in `DefaultHpackDecoder`
    /// (`vlc_h2_parse_init`).
    pub fn new(cbs: C) -> Self {
        Self::with_decoder(cbs, DefaultHpackDecoder::new(VLC_H2_MAX_HEADER_TABLE))
    }
}

impl<C: VlcH2ParserCallbacks, D: HpackDecoder> VlcH2Parser<C, D> {
    /// Initializes a new parser with a custom `HpackDecoder`.
    pub fn with_decoder(cbs: C, decoder: D) -> Self {
        Self {
            cbs,
            state: ParserState::Preface,
            headers: HeadersAccum {
                sid: 0,
                eos: false,
                buf: Vec::new(),
                decoder,
            },
            rcwd_size: VLC_H2_DEFAULT_INIT_WINDOW,
        }
    }

    /// Returns a reference to the callback state.
    pub fn callbacks(&self) -> &C {
        &self.cbs
    }

    /// Returns a mutable reference to the callback state.
    pub fn callbacks_mut(&mut self) -> &mut C {
        &mut self.cbs
    }

    /// Returns the current connection-level receive congestion window in bytes.
    pub fn rcwd_size(&self) -> u32 {
        self.rcwd_size
    }

    fn parse_error(&mut self, code: u32) -> VlcResult<()> {
        self.cbs.error(code);
        Err(VlcError::Generic(format!(
            "HTTP/2 connection error: {} ({code})",
            vlc_h2_strerror(code)
        )))
    }

    fn stream_error(&mut self, id: u32, code: u32) -> VlcResult<()> {
        self.cbs.stream_error(id, code)
    }

    fn parse_headers_start(&mut self, sid: u32, eos: bool) {
        debug_assert!(sid != 0);
        debug_assert!(self.headers.sid == 0);

        self.state = ParserState::HeadersBlock;
        self.headers.sid = sid;
        self.headers.eos = eos;
        self.headers.buf.clear();
    }

    fn parse_headers_append(&mut self, data: &[u8]) -> VlcResult<()> {
        debug_assert!(self.headers.sid != 0);

        match self.headers.buf.len().checked_add(data.len()) {
            Some(newlen) if newlen <= VLC_H2_MAX_HEADER_BLOCK_SIZE => {
                self.headers.buf.extend_from_slice(data);
                Ok(())
            }
            _ => self.parse_error(VLC_H2_INTERNAL_ERROR),
        }
    }

    fn parse_headers_end(&mut self) -> VlcResult<()> {
        let decoded = match self
            .headers
            .decoder
            .decode(&self.headers.buf, VLC_H2_MAX_HEADERS)
        {
            Ok(list) if list.len() <= VLC_H2_MAX_HEADERS => list,
            _ => return self.parse_error(VLC_H2_COMPRESSION_ERROR),
        };

        let sid = self.headers.sid;
        let eos = self.headers.eos;

        let res = if let Some(s) = self.cbs.stream_lookup(sid) {
            self.cbs.stream_headers(s, &decoded);
            if eos {
                self.cbs.stream_end(s);
            }
            Ok(())
        } else {
            // Receive the whole fragmented header block before emitting REFUSED_STREAM
            // so the HPACK decoder state remains synchronized.
            self.stream_error(sid, VLC_H2_REFUSED_STREAM)
        };

        self.state = ParserState::Generic;
        self.headers.sid = 0;
        self.headers.buf.clear();
        res
    }

    fn parse_frame_data(&mut self, frame: VlcH2Frame, len: usize, id: u32) -> VlcResult<()> {
        if id == 0 {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }
        if len > VLC_H2_MAX_FRAME {
            return self.stream_error(id, VLC_H2_FRAME_SIZE_ERROR);
        }

        let flags = frame.flags();
        let mut effective_len = len;
        if (flags & VLC_H2_DATA_PADDED) != 0 {
            let ptr = frame.payload();
            if effective_len < 1 || effective_len < 1 + (ptr[0] as usize) {
                return self.stream_error(id, VLC_H2_FRAME_SIZE_ERROR);
            }
            effective_len -= 1 + (ptr[0] as usize);
        }

        if effective_len > (self.rcwd_size as usize) {
            return self.parse_error(VLC_H2_FLOW_CONTROL_ERROR);
        }

        self.rcwd_size -= effective_len as u32;
        self.cbs.window_status(&mut self.rcwd_size);

        let Some(s) = self.cbs.stream_lookup(id) else {
            return self.stream_error(id, VLC_H2_STREAM_CLOSED);
        };

        let ret = self.cbs.stream_data(s, frame);
        if (flags & VLC_H2_DATA_END_STREAM) != 0 {
            self.cbs.stream_end(s);
        }
        ret
    }

    fn parse_frame_headers(&mut self, frame: VlcH2Frame, len: usize, id: u32) -> VlcResult<()> {
        if id == 0 {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }
        if len > VLC_H2_MAX_FRAME {
            return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
        }

        let flags = frame.flags();
        let mut slice = frame.payload();

        if (flags & VLC_H2_HEADERS_PADDED) != 0 {
            if slice.is_empty() || slice.len() < 1 + (slice[0] as usize) {
                return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
            }
            let pad = slice[0] as usize;
            let new_len = slice.len() - 1 - pad;
            slice = &slice[1..1 + new_len];
        }

        if (flags & VLC_H2_HEADERS_PRIORITY) != 0 {
            // Ignore priorities for now as we do not upload anything.
            if slice.len() < 5 {
                return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
            }
            slice = &slice[5..];
        }

        self.parse_headers_start(id, (flags & VLC_H2_HEADERS_END_STREAM) != 0);
        self.parse_headers_append(slice)?;

        if (flags & VLC_H2_HEADERS_END_HEADERS) != 0 {
            self.parse_headers_end()?;
        }
        Ok(())
    }

    fn parse_frame_priority(&mut self, _frame: VlcH2Frame, len: usize, id: u32) -> VlcResult<()> {
        if id == 0 {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }
        if len != 5 {
            return self.stream_error(id, VLC_H2_FRAME_SIZE_ERROR);
        }
        Ok(())
    }

    fn parse_frame_rst_stream(&mut self, frame: VlcH2Frame, len: usize, id: u32) -> VlcResult<()> {
        if id == 0 {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }
        if len != 4 {
            return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
        }

        let p = frame.payload();
        let code = u32::from_be_bytes([p[0], p[1], p[2], p[3]]);

        if let Some(s) = self.cbs.stream_lookup(id) {
            return self.cbs.stream_reset(s, code);
        }
        Ok(())
    }

    fn parse_frame_settings(&mut self, frame: VlcH2Frame, len: usize, id: u32) -> VlcResult<()> {
        if id != 0 {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }
        if (len % 6) != 0 || len > VLC_H2_MAX_FRAME {
            return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
        }

        if (frame.flags() & VLC_H2_SETTINGS_ACK) != 0 {
            if len != 0 {
                return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
            }
            // Ignore ACKs for now as we never change settings.
            return Ok(());
        }

        for chunk in frame.payload().chunks_exact(6) {
            let sid = u16::from_be_bytes([chunk[0], chunk[1]]);
            let val = u32::from_be_bytes([chunk[2], chunk[3], chunk[4], chunk[5]]);
            self.cbs.setting(sid, val);
        }

        self.cbs.settings_done()
    }

    fn parse_frame_push_promise(
        &mut self,
        frame: VlcH2Frame,
        len: usize,
        id: u32,
    ) -> VlcResult<()> {
        if id == 0 {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }
        if len > VLC_H2_MAX_FRAME {
            return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
        }
        if (frame.flags() & VLC_H2_PUSH_PROMISE_PADDED) != 0 {
            let ptr = frame.payload();
            if len < 1 || len < 1 + (ptr[0] as usize) {
                return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
            }
        }

        // Not permitted by our settings.
        self.parse_error(VLC_H2_PROTOCOL_ERROR)
    }

    fn parse_frame_ping(&mut self, frame: VlcH2Frame, len: usize, id: u32) -> VlcResult<()> {
        if id != 0 {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }
        if len != 8 {
            return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
        }
        if (frame.flags() & VLC_H2_PING_ACK) != 0 {
            return Ok(());
        }

        let p = frame.payload();
        let opaque = u64::from_ne_bytes([p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]]);
        self.cbs.ping(opaque)
    }

    fn parse_frame_goaway(&mut self, frame: VlcH2Frame, len: usize, id: u32) -> VlcResult<()> {
        if id != 0 {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }
        if len < 8 || len > VLC_H2_MAX_FRAME {
            return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
        }

        let p = frame.payload();
        let last_id = u32::from_be_bytes([p[0], p[1], p[2], p[3]]) & 0x7FFF_FFFF;
        let code = u32::from_be_bytes([p[4], p[5], p[6], p[7]]);
        self.cbs.reset(last_id, code)
    }

    fn parse_frame_window_update(
        &mut self,
        frame: VlcH2Frame,
        len: usize,
        id: u32,
    ) -> VlcResult<()> {
        if len != 4 {
            if id == 0 {
                return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
            }
            return self.stream_error(id, VLC_H2_FRAME_SIZE_ERROR);
        }

        let p = frame.payload();
        let credit = u32::from_be_bytes([p[0], p[1], p[2], p[3]]) & 0x7FFF_FFFF;
        if credit == 0 {
            if id == 0 {
                return self.parse_error(VLC_H2_PROTOCOL_ERROR);
            }
            return self.stream_error(id, VLC_H2_PROTOCOL_ERROR);
        }

        if id == 0 {
            self.cbs.window_update(credit);
        } else if let Some(s) = self.cbs.stream_lookup(id) {
            self.cbs.stream_window_update(s, credit);
        }
        Ok(())
    }

    fn parse_frame_continuation(
        &mut self,
        frame: VlcH2Frame,
        len: usize,
        id: u32,
    ) -> VlcResult<()> {
        if id == 0 || id != self.headers.sid {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }
        if len > VLC_H2_MAX_FRAME {
            return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
        }

        let flags = frame.flags();
        self.parse_headers_append(frame.payload())?;

        if (flags & VLC_H2_CONTINUATION_END_HEADERS) != 0 {
            self.parse_headers_end()?;
        }
        Ok(())
    }

    fn parse_frame_unknown(&mut self, _frame: VlcH2Frame, len: usize, id: u32) -> VlcResult<()> {
        if len > VLC_H2_MAX_FRAME {
            if id == 0 {
                return self.parse_error(VLC_H2_FRAME_SIZE_ERROR);
            }
            return self.stream_error(id, VLC_H2_FRAME_SIZE_ERROR);
        }
        Ok(())
    }

    fn parse_preface(&mut self, frame: VlcH2Frame, len: usize, id: u32) -> VlcResult<()> {
        if len > VLC_H2_DEFAULT_MAX_FRAME
            || frame.frame_type() != VlcH2FrameType::Settings as u8
            || (frame.flags() & VLC_H2_SETTINGS_ACK) != 0
        {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }

        self.state = ParserState::Generic;
        self.parse_frame_settings(frame, len, id)
    }

    fn parse_generic(&mut self, frame: VlcH2Frame, len: usize, id: u32) -> VlcResult<()> {
        debug_assert!(self.headers.sid == 0);

        match VlcH2FrameType::from_u8(frame.frame_type()) {
            Some(VlcH2FrameType::Data) => self.parse_frame_data(frame, len, id),
            Some(VlcH2FrameType::Headers) => self.parse_frame_headers(frame, len, id),
            Some(VlcH2FrameType::Priority) => self.parse_frame_priority(frame, len, id),
            Some(VlcH2FrameType::RstStream) => self.parse_frame_rst_stream(frame, len, id),
            Some(VlcH2FrameType::Settings) => self.parse_frame_settings(frame, len, id),
            Some(VlcH2FrameType::PushPromise) => self.parse_frame_push_promise(frame, len, id),
            Some(VlcH2FrameType::Ping) => self.parse_frame_ping(frame, len, id),
            Some(VlcH2FrameType::Goaway) => self.parse_frame_goaway(frame, len, id),
            Some(VlcH2FrameType::WindowUpdate) => self.parse_frame_window_update(frame, len, id),
            Some(VlcH2FrameType::Continuation) => self.parse_frame_continuation(frame, len, id),
            None => self.parse_frame_unknown(frame, len, id),
        }
    }

    fn parse_headers_block(&mut self, frame: VlcH2Frame, len: usize, id: u32) -> VlcResult<()> {
        debug_assert!(self.headers.sid != 0);

        if frame.frame_type() != VlcH2FrameType::Continuation as u8 {
            return self.parse_error(VLC_H2_PROTOCOL_ERROR);
        }
        self.parse_frame_continuation(frame, len, id)
    }

    /// Parses a single incoming HTTP/2 frame.
    pub fn parse_frame(&mut self, frame: VlcH2Frame) -> VlcResult<()> {
        let len = frame.length();
        let id = frame.stream_id();

        let res = match self.state {
            ParserState::Preface => self.parse_preface(frame, len, id),
            ParserState::Generic => self.parse_generic(frame, len, id),
            ParserState::HeadersBlock => self.parse_headers_block(frame, len, id),
            ParserState::Failed => Err(VlcError::Generic("HTTP/2 parser in failed state".into())),
        };

        if res.is_err() {
            self.state = ParserState::Failed;
        }
        res
    }

    /// Parses a sequence of incoming HTTP/2 frames (`vlc_h2_parse`).
    pub fn parse<I: IntoIterator<Item = VlcH2Frame>>(&mut self, frames: I) -> VlcResult<()> {
        let mut last = Ok(());
        for frame in frames {
            last = self.parse_frame(frame);
        }
        last
    }
}

/// Initializes an HTTP/2 parser (`vlc_h2_parse_init`).
pub fn vlc_h2_parse_init<C: VlcH2ParserCallbacks>(cbs: C) -> VlcH2Parser<C, DefaultHpackDecoder> {
    VlcH2Parser::new(cbs)
}

/// Feeds a sequence of frames into the parser (`vlc_h2_parse`).
pub fn vlc_h2_parse<C: VlcH2ParserCallbacks, D: HpackDecoder, I: IntoIterator<Item = VlcH2Frame>>(
    parser: &mut VlcH2Parser<C, D>,
    frames: I,
) -> VlcResult<()> {
    parser.parse(frames)
}

/// Destroys an HTTP/2 parser (`vlc_h2_parse_destroy`).
pub fn vlc_h2_parse_destroy<C, D>(_parser: VlcH2Parser<C, D>) {}

/* ------------------------------------------------------------------------- */
/* Unit tests                                                                */
/* ------------------------------------------------------------------------- */

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockCallbacks {
        settings: Vec<(u16, u32)>,
        settings_done_count: usize,
        pings: Vec<u64>,
        errors: Vec<u32>,
        resets: Vec<(u32, u32)>,
        window_updates: Vec<u32>,
        stream_errors: Vec<(u32, u32)>,
        stream_headers: Vec<(u32, Vec<(String, String)>)>,
        stream_data: Vec<(u32, Vec<u8>)>,
        stream_ended: Vec<u32>,
        stream_resets: Vec<(u32, u32)>,
        stream_window_updates: Vec<(u32, u32)>,
        known_streams: Vec<u32>,
    }

    impl VlcH2ParserCallbacks for MockCallbacks {
        type StreamHandle = u32;

        fn setting(&mut self, id: u16, value: u32) {
            self.settings.push((id, value));
        }

        fn settings_done(&mut self) -> VlcResult<()> {
            self.settings_done_count += 1;
            Ok(())
        }

        fn ping(&mut self, opaque: u64) -> VlcResult<()> {
            self.pings.push(opaque);
            Ok(())
        }

        fn error(&mut self, code: u32) {
            self.errors.push(code);
        }

        fn reset(&mut self, last_seq: u32, code: u32) -> VlcResult<()> {
            self.resets.push((last_seq, code));
            Ok(())
        }

        fn window_status(&mut self, rcwd: &mut u32) {
            if *rcwd < 32_768 {
                *rcwd += 32_768;
            }
        }

        fn window_update(&mut self, credit: u32) {
            self.window_updates.push(credit);
        }

        fn stream_lookup(&mut self, id: u32) -> Option<Self::StreamHandle> {
            self.known_streams.contains(&id).then_some(id)
        }

        fn stream_error(&mut self, id: u32, code: u32) -> VlcResult<()> {
            self.stream_errors.push((id, code));
            Ok(())
        }

        fn stream_headers(&mut self, stream: Self::StreamHandle, headers: &[(String, String)]) {
            self.stream_headers.push((stream, headers.to_vec()));
        }

        fn stream_data(&mut self, stream: Self::StreamHandle, frame: VlcH2Frame) -> VlcResult<()> {
            let bytes = vlc_h2_frame_data_get(&frame)?.to_vec();
            self.stream_data.push((stream, bytes));
            Ok(())
        }

        fn stream_end(&mut self, stream: Self::StreamHandle) {
            self.stream_ended.push(stream);
        }

        fn stream_reset(&mut self, stream: Self::StreamHandle, code: u32) -> VlcResult<()> {
            self.stream_resets.push((stream, code));
            Ok(())
        }

        fn stream_window_update(&mut self, stream: Self::StreamHandle, credit: u32) {
            self.stream_window_updates.push((stream, credit));
        }
    }

    #[test]
    fn settings_and_strings() {
        let f = vlc_h2_frame_settings().unwrap();
        assert_eq!(f.frame_type(), VlcH2FrameType::Settings as u8);
        assert_eq!(f.stream_id(), 0);
        assert_eq!(f.length(), 30);
        assert_eq!(vlc_h2_frame_size(&f), 39);
        assert_eq!(vlc_h2_type_name(f.frame_type()), "SETTINGS");
        assert_eq!(vlc_h2_setting_name(VLC_H2_SETTING_ENABLE_PUSH), "Enable push");
        assert_eq!(vlc_h2_strerror(VLC_H2_FLOW_CONTROL_ERROR), "Flow control error");
        assert_eq!(vlc_h2_strerror(999), "Unknown error");

        let ack = vlc_h2_frame_settings_ack().unwrap();
        assert_eq!(ack.flags(), VLC_H2_SETTINGS_ACK);
        assert_eq!(ack.length(), 0);
    }

    #[test]
    fn preface_validation_and_headers_continuation_roundtrip() {
        let mut cbs = MockCallbacks::default();
        cbs.known_streams.push(1);
        let mut parser = vlc_h2_parse_init(cbs);

        // First frame must be non-ACK SETTINGS.
        let preface = vlc_h2_frame_settings().unwrap();
        vlc_h2_parse(&mut parser, [preface]).unwrap();
        assert_eq!(parser.callbacks().settings_done_count, 1);
        assert_eq!(parser.callbacks().settings.len(), 5);

        // Fragment HEADERS across a tiny MTU to force HEADERS + CONTINUATION frames.
        let hdrs = [
            (":status", "200"),
            ("content-type", "application/octet-stream"),
            ("x-custom-header", "mediastrike-value"),
        ];
        let frames = vlc_h2_frame_headers(1, 8, true, &hdrs).unwrap();
        assert!(frames.len() >= 2);
        assert_eq!(frames[0].frame_type(), VlcH2FrameType::Headers as u8);
        assert_eq!(frames[0].flags() & VLC_H2_HEADERS_END_HEADERS, 0);
        assert_ne!(frames[0].flags() & VLC_H2_HEADERS_END_STREAM, 0);
        assert_eq!(
            frames.last().unwrap().frame_type(),
            VlcH2FrameType::Continuation as u8
        );
        assert_ne!(
            frames.last().unwrap().flags() & VLC_H2_CONTINUATION_END_HEADERS,
            0
        );

        vlc_h2_parse(&mut parser, frames).unwrap();
        assert_eq!(parser.callbacks().stream_headers.len(), 1);
        assert_eq!(parser.callbacks().stream_headers[0].0, 1);
        assert_eq!(parser.callbacks().stream_headers[0].1[0], (":status".into(), "200".into()));
        assert_eq!(
            parser.callbacks().stream_headers[0].1[2],
            ("x-custom-header".into(), "mediastrike-value".into())
        );
        assert_eq!(parser.callbacks().stream_ended, vec![1]);
        vlc_h2_parse_destroy(parser);
    }

    #[test]
    fn padded_data_and_preface_error() {
        // Padded DATA frame extraction via vlc_h2_frame_data_get.
        let mut padded = VlcH2Frame::alloc(
            VlcH2FrameType::Data as u8,
            VLC_H2_DATA_PADDED | VLC_H2_DATA_END_STREAM,
            3,
            8,
        )
        .unwrap();
        padded.payload_mut().copy_from_slice(&[2, b'h', b'i', b'!', b'!', b'!', 0, 0]);
        assert_eq!(vlc_h2_frame_data_get(&padded).unwrap(), b"hi!!!");

        // Non-SETTINGS first frame triggers PROTOCOL_ERROR and transitions to Failed.
        let mut parser = vlc_h2_parse_init(MockCallbacks::default());
        let ping = vlc_h2_frame_ping(0x1122_3344_5566_7788).unwrap();
        assert!(vlc_h2_parse(&mut parser, [ping]).is_err());
        assert_eq!(parser.callbacks().errors, vec![VLC_H2_PROTOCOL_ERROR]);

        // Subsequent frames fail immediately without invoking callbacks again.
        let settings = vlc_h2_frame_settings().unwrap();
        assert!(vlc_h2_parse(&mut parser, [settings]).is_err());
        assert_eq!(parser.callbacks().errors.len(), 1);
    }

    #[test]
    fn control_frames_and_window_updates() {
        let mut cbs = MockCallbacks::default();
        cbs.known_streams.push(5);
        let mut parser = vlc_h2_parse_init(cbs);

        let preface = vlc_h2_frame_settings().unwrap();
        let ping = vlc_h2_frame_ping(42).unwrap();
        let pong = vlc_h2_frame_pong(99).unwrap();
        let wu_conn = vlc_h2_frame_window_update(0, 1024).unwrap();
        let wu_stream = vlc_h2_frame_window_update(5, 2048).unwrap();
        let rst = vlc_h2_frame_rst_stream(5, VLC_H2_CANCEL).unwrap();
        let goaway = vlc_h2_frame_goaway(5, VLC_H2_NO_ERROR).unwrap();

        vlc_h2_parse(
            &mut parser,
            [preface, ping, pong, wu_conn, wu_stream, rst, goaway],
        )
        .unwrap();

        assert_eq!(parser.callbacks().pings, vec![42]);
        assert_eq!(parser.callbacks().window_updates, vec![1024]);
        assert_eq!(parser.callbacks().stream_window_updates, vec![(5, 2048)]);
        assert_eq!(parser.callbacks().stream_resets, vec![(5, VLC_H2_CANCEL)]);
        assert_eq!(parser.callbacks().resets, vec![(5, VLC_H2_NO_ERROR)]);
    }
}
