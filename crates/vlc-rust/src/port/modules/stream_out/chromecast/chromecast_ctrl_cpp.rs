//! Pure-Rust port of `videolan/vlc` `modules/stream_out/chromecast/chromecast_ctrl.cpp`
//! (with companion controller definitions from `chromecast.h` and `chromecast_common.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/stream_out/chromecast/chromecast_ctrl.cpp` (~1343 LOC)
//! - Copyright © 2014-2015 VideoLAN
//! - Authors: Adrien Maglo, Jean-Baptiste Kempf, Steve Lhomme, Hugo Beauzée-Luyssen
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)

use std::collections::VecDeque;
use std::fmt;
use std::io::Read;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Deadline regarding pings sent from receiver (milliseconds).
pub const PING_WAIT_TIME: i64 = 6_000;
/// Number of unanswered ping retries before marking the connection dead.
pub const PING_WAIT_RETRIES: u8 = 1;

/// Packet framing header length in bytes (big-endian `u32` payload length).
pub const PACKET_HEADER_LEN: usize = 4;
/// Maximum Chromecast packet size in bytes (`10 * 1024`).
pub const PACKET_MAX_LEN: usize = 10 * 1024;
/// Default Chromecast TLS control port.
pub const CHROMECAST_CONTROL_PORT: u16 = 8009;
/// Default local HTTP stream port.
pub const HTTP_PORT: u16 = 8010;
/// Maximum artwork size accepted by `httpd_file_fill` (10 MB).
pub const MAX_ARTWORK_SIZE: usize = 10_000_000;

/// Default media receiver application ID (`DEFAULT_MEDIA_RECEIVER_APPLICATION_ID`).
pub const APP_ID: &str = "CC1AD845";
/// Default receiver transport destination ID.
pub const DEFAULT_CHROMECAST_RECEIVER: &str = "receiver-0";
/// Alias preserving upstream macro spelling `DEFAULT_CHOMECAST_RECEIVER`.
pub const DEFAULT_CHOMECAST_RECEIVER: &str = DEFAULT_CHROMECAST_RECEIVER;

/// Shared VLC variable name bridging sout and demux-filter (`CC_SHARED_VAR_NAME`).
pub const CC_SHARED_VAR_NAME: &str = "cc_sout";

/// Cast v2 namespace URNs.
pub const NAMESPACE_MEDIA: &str = "urn:x-cast:com.google.cast.media";
pub const NAMESPACE_DEVICEAUTH: &str = "urn:x-cast:com.google.cast.tp.deviceauth";
pub const NAMESPACE_CONNECTION: &str = "urn:x-cast:com.google.cast.tp.connection";
pub const NAMESPACE_HEARTBEAT: &str = "urn:x-cast:com.google.cast.tp.heartbeat";
pub const NAMESPACE_RECEIVER: &str = "urn:x-cast:com.google.cast.receiver";

/// Metadata key corresponding to `vlc_meta_ArtworkURL`.
pub const VLC_META_ARTWORK_URL: &str = "artwork_url";

/// Pacing status codes from `chromecast_common.h`.
pub const CC_PACE_ERR: i32 = -2;
pub const CC_PACE_ERR_RETRY: i32 = -1;
pub const CC_PACE_OK: i32 = 0;
pub const CC_PACE_OK_WAIT: i32 = 1;
pub const CC_PACE_OK_ENDED: i32 = 2;

/// Invalid Chromecast request ID sentinel (`ChromecastCommunication::kInvalidId`).
pub const K_INVALID_ID: u32 = 0;

/// Interval between `PLAYER_GET_STATUS` polls while playing (4 seconds).
pub const PLAYBACK_STATUS_POLL_INTERVAL: VlcTick = vlc_tick_from_sec(4);
/// Pacing condition wait timeout (500 ms).
pub const PACE_WAIT_TIMEOUT_MS: u64 = 500;

/// Typed result of `pace()` matching `CC_PACE_*` return codes.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PaceResult {
    Err,
    ErrRetry,
    Ok,
    OkWait,
    OkEnded,
}

impl PaceResult {
    pub const fn to_code(self) -> i32 {
        match self {
            Self::Err => CC_PACE_ERR,
            Self::ErrRetry => CC_PACE_ERR_RETRY,
            Self::Ok => CC_PACE_OK,
            Self::OkWait => CC_PACE_OK_WAIT,
            Self::OkEnded => CC_PACE_OK_ENDED,
        }
    }

    pub const fn from_code(code: i32) -> Option<Self> {
        match code {
            CC_PACE_ERR => Some(Self::Err),
            CC_PACE_ERR_RETRY => Some(Self::ErrRetry),
            CC_PACE_OK => Some(Self::Ok),
            CC_PACE_OK_WAIT => Some(Self::OkWait),
            CC_PACE_OK_ENDED => Some(Self::OkEnded),
            _ => None,
        }
    }
}

/// Chromecast controller state machine (`enum States`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum States {
    /// An authentication request has been sent.
    Authenticating,
    /// We are sending a connection request.
    Connecting,
    /// Connected to the Chromecast, but the receiver app is not running.
    Connected,
    /// Launching the media receiver app.
    Launching,
    /// The application is ready, but idle.
    Ready,
    /// The Chromecast rejected the media.
    LoadFailed,
    /// A media session is being initiated.
    Loading,
    Buffering,
    Playing,
    Paused,
    Stopping,
    Stopped,
    /// Something went wrong and the connection is dead.
    Dead,
    /// Another playback started on the same cast device.
    TakenOver,
}

impl States {
    /// Exact string representation matching `StateToStr(States s)`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Authenticating => "Authenticating",
            Self::Connecting => "Connecting",
            Self::Connected => "Connected",
            Self::Launching => "Launching",
            Self::Ready => "Ready",
            Self::LoadFailed => "LoadFailed",
            Self::Loading => "Loading",
            Self::Buffering => "Buffering",
            Self::Playing => "Playing",
            Self::Paused => "Paused",
            Self::Stopping => "Stopping",
            Self::Stopped => "Stopped",
            Self::Dead => "Dead",
            Self::TakenOver => "TakenOver",
        }
    }

    /// Mirrors `intf_sys_t::isStateError()`.
    pub const fn is_error(self) -> bool {
        matches!(self, Self::LoadFailed | Self::Dead | Self::TakenOver)
    }

    /// Mirrors `intf_sys_t::isStatePlaying()`.
    pub const fn is_playing(self) -> bool {
        matches!(
            self,
            Self::Loading | Self::Buffering | Self::Playing | Self::Paused
        )
    }

    /// Mirrors `intf_sys_t::isStateReady()`.
    pub const fn is_ready(self) -> bool {
        !matches!(
            self,
            Self::Connected
                | Self::Launching
                | Self::Authenticating
                | Self::Connecting
                | Self::Stopping
                | Self::Stopped
                | Self::Dead
        )
    }
}

impl fmt::Display for States {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Queueable control thread commands (`intf_sys_t::QueueableMessages`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QueueableMessages {
    Stop,
}

/// Events pushed from Chromecast controller to the demux/input (`enum cc_input_event` + `union cc_input_arg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CcInputEvent {
    Eof(bool),
    Retry,
}

/// Log severity emitted by `ChromecastCtrlJson` and controller diagnostics.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

/// Diagnostic log sink for controller events.
pub trait Logger: Send {
    fn log(&mut self, level: LogLevel, msg: &str);
}

/// Default no-op logger (or stderr logger when testing).
#[derive(Debug, Default)]
pub struct NullLogger;

impl Logger for NullLogger {
    fn log(&mut self, _level: LogLevel, _msg: &str) {}
}

/// Monotonic clock source for deterministic tick calculations and testing.
pub trait ClockSource: Send + Sync {
    fn tick_now(&self) -> VlcTick;
}

/// Standard monotonic `Instant`-backed VLC tick clock starting at `VLC_TICK_0`.
#[derive(Debug)]
pub struct MonotonicClock {
    origin: Instant,
}

impl Default for MonotonicClock {
    fn default() -> Self {
        Self::new()
    }
}

impl MonotonicClock {
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}

impl ClockSource for MonotonicClock {
    fn tick_now(&self) -> VlcTick {
        let elapsed = self.origin.elapsed();
        let us = elapsed.as_micros();
        let capped = i64::try_from(us).unwrap_or(i64::MAX - VLC_TICK_0);
        VLC_TICK_0.saturating_add(capped)
    }
}

// ============================================================================
// JSON Stream Reader & Parser (ports `struct chromecast_ctrl_json` & json_* helpers)
// ============================================================================

/// Reader context mirroring `struct chromecast_ctrl_json`, `json_read`, and `json_parse_error`.
pub struct ChromecastCtrlJson<'a> {
    bytes: &'a [u8],
    pos: usize,
    errors: Vec<String>,
}

impl<'a> ChromecastCtrlJson<'a> {
    pub fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
            errors: Vec::new(),
        }
    }

    /// Mirrors `json_read(void *data, void *buf, size_t size)`.
    pub fn read(&mut self, buf: &mut [u8]) -> usize {
        let remaining = self.bytes.len().saturating_sub(self.pos);
        let to_copy = buf.len().min(remaining);
        buf[..to_copy].copy_from_slice(&self.bytes[self.pos..self.pos + to_copy]);
        self.pos += to_copy;
        to_copy
    }

    /// Mirrors `json_parse_error(void *data, const char *msg)`.
    pub fn parse_error(&mut self, msg: &str) {
        self.errors.push(msg.to_string());
    }

    pub fn errors(&self) -> &[String] {
        &self.errors
    }
}

/// Minimal self-contained JSON DOM matching VLC's `json_value` / `json_object`.
#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    /// Mirrors `json_get(const struct json_object *obj, const char *key)`.
    pub fn get(&self, key: &str) -> Option<&JsonValue> {
        match self {
            Self::Object(entries) => entries
                .iter()
                .rev()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v),
            _ => None,
        }
    }

    /// Mirrors `json_get_str(const struct json_object *obj, const char *key)`.
    pub fn get_str(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(Self::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Mirrors `json_get_str_view(const struct json_object *obj, const char *key)`.
    pub fn get_str_view(&self, key: &str) -> &str {
        self.get_str(key).unwrap_or("")
    }

    /// Mirrors `json_get_num(const struct json_object *obj, const char *key)`.
    pub fn get_num(&self, key: &str) -> f64 {
        match self.get(key) {
            Some(Self::Number(n)) => *n,
            _ => 0.0,
        }
    }

    pub fn as_array(&self) -> Option<&[JsonValue]> {
        match self {
            Self::Array(items) => Some(items.as_slice()),
            _ => None,
        }
    }

    pub fn is_object(&self) -> bool {
        matches!(self, Self::Object(_))
    }
}

/// Recursive-descent JSON parser reading through `ChromecastCtrlJson`.
pub fn parse_json_from_reader(reader: &mut ChromecastCtrlJson<'_>) -> Result<JsonValue, String> {
    let mut raw = Vec::new();
    let mut chunk = [0u8; 256];
    loop {
        let n = reader.read(&mut chunk);
        if n == 0 {
            break;
        }
        raw.extend_from_slice(&chunk[..n]);
    }
    let text = match std::str::from_utf8(&raw) {
        Ok(s) => s,
        Err(e) => {
            let msg = format!("invalid UTF-8 in JSON payload: {e}");
            reader.parse_error(&msg);
            return Err(msg);
        }
    };
    match parse_json_str(text) {
        Ok(val) => Ok(val),
        Err(err) => {
            reader.parse_error(&err);
            Err(err)
        }
    }
}

/// Parses a JSON document string into `JsonValue`.
pub fn parse_json_str(input: &str) -> Result<JsonValue, String> {
    let mut parser = JsonParser {
        bytes: input.as_bytes(),
        pos: 0,
    };
    parser.skip_ws();
    let val = parser.parse_value(0)?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(format!("trailing bytes at offset {}", parser.pos));
    }
    Ok(val)
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    const MAX_DEPTH: usize = 64;

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn next(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.pos += 1;
        Some(b)
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, String> {
        if depth > Self::MAX_DEPTH {
            return Err("JSON nesting depth exceeded".to_string());
        }
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(depth + 1),
            Some(b'[') => self.parse_array(depth + 1),
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b't') => self.parse_literal(b"true", JsonValue::Bool(true)),
            Some(b'f') => self.parse_literal(b"false", JsonValue::Bool(false)),
            Some(b'n') => self.parse_literal(b"null", JsonValue::Null),
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            Some(b) => Err(format!(
                "unexpected character '{}' at offset {}",
                b as char, self.pos
            )),
            None => Err("unexpected end of JSON input".to_string()),
        }
    }

    fn parse_literal(&mut self, expected: &[u8], value: JsonValue) -> Result<JsonValue, String> {
        if self.bytes[self.pos..].starts_with(expected) {
            self.pos += expected.len();
            Ok(value)
        } else {
            Err(format!("invalid literal at offset {}", self.pos))
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonValue, String> {
        self.next(); // '{'
        self.skip_ws();
        let mut entries = Vec::new();
        if self.peek() == Some(b'}') {
            self.next();
            return Ok(JsonValue::Object(entries));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(format!("expected object key string at offset {}", self.pos));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.next() != Some(b':') {
                return Err(format!("expected ':' after key at offset {}", self.pos));
            }
            let value = self.parse_value(depth)?;
            entries.push((key, value));
            self.skip_ws();
            match self.next() {
                Some(b',') => continue,
                Some(b'}') => break,
                _ => return Err(format!("expected ',' or '}}' at offset {}", self.pos)),
            }
        }
        Ok(JsonValue::Object(entries))
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonValue, String> {
        self.next(); // '['
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.next();
            return Ok(JsonValue::Array(items));
        }
        loop {
            let value = self.parse_value(depth)?;
            items.push(value);
            self.skip_ws();
            match self.next() {
                Some(b',') => continue,
                Some(b']') => break,
                _ => return Err(format!("expected ',' or ']' at offset {}", self.pos)),
            }
        }
        Ok(JsonValue::Array(items))
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.next() != Some(b'"') {
            return Err(format!("expected '\"' at offset {}", self.pos));
        }
        let mut out = String::new();
        while let Some(b) = self.next() {
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = self
                        .next()
                        .ok_or_else(|| "unterminated string escape".to_string())?;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            if (0xD800..=0xDBFF).contains(&code) {
                                if self.bytes.get(self.pos..self.pos + 2) != Some(b"\\u") {
                                    return Err("unpaired high surrogate in JSON string".to_string());
                                }
                                self.pos += 2;
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err("invalid low surrogate in JSON string".to_string());
                                }
                                let combined = 0x10000
                                    + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                                let ch = char::from_u32(combined)
                                    .ok_or_else(|| "invalid Unicode scalar".to_string())?;
                                out.push(ch);
                            } else {
                                let ch = char::from_u32(code as u32)
                                    .ok_or_else(|| "invalid Unicode scalar".to_string())?;
                                out.push(ch);
                            }
                        }
                        other => {
                            return Err(format!("invalid escape '\\{}'", other as char));
                        }
                    }
                }
                0x00..=0x1F => {
                    return Err("unescaped control character in JSON string".to_string());
                }
                first => {
                    // Preserve UTF-8 multi-byte sequences intact.
                    let start = self.pos - 1;
                    let width = if first < 0x80 {
                        1
                    } else if first & 0xE0 == 0xC0 {
                        2
                    } else if first & 0xF0 == 0xE0 {
                        3
                    } else if first & 0xF8 == 0xF0 {
                        4
                    } else {
                        return Err("invalid UTF-8 lead byte in JSON string".to_string());
                    };
                    let end = start + width;
                    if end > self.bytes.len() {
                        return Err("truncated UTF-8 sequence in JSON string".to_string());
                    }
                    let slice = std::str::from_utf8(&self.bytes[start..end])
                        .map_err(|e| format!("invalid UTF-8 in JSON string: {e}"))?;
                    out.push_str(slice);
                    self.pos = end;
                }
            }
        }
        Err("unterminated JSON string".to_string())
    }

    fn parse_hex4(&mut self) -> Result<u16, String> {
        if self.pos + 4 > self.bytes.len() {
            return Err("truncated \\uXXXX escape".to_string());
        }
        let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
            .map_err(|_| "invalid hex escape".to_string())?;
        let val = u16::from_str_radix(hex, 16).map_err(|_| "invalid hex escape".to_string())?;
        self.pos += 4;
        Ok(val)
    }

    fn parse_number(&mut self) -> Result<JsonValue, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(format!("invalid number at offset {start}")),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(format!("invalid fractional number at offset {start}"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(format!("invalid exponent in number at offset {start}"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let num_str = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| "invalid number bytes".to_string())?;
        let num: f64 = num_str
            .parse()
            .map_err(|e| format!("failed to parse number '{num_str}': {e}"))?;
        if !num.is_finite() {
            return Err("non-finite JSON number".to_string());
        }
        Ok(JsonValue::Number(num))
    }
}

// ============================================================================
// CastChannel Protobuf Wire Codec (`CastMessage` & `DeviceAuthMessage`)
// ============================================================================

/// Payload type enum in `castchannel.CastMessage`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CastPayloadType {
    #[default]
    String = 0,
    Binary = 1,
}

/// Pure-Rust representation of `castchannel::CastMessage`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CastMessage {
    pub protocol_version: u32,
    pub source_id: String,
    pub destination_id: String,
    pub namespace: String,
    pub payload_type: CastPayloadType,
    pub payload_utf8: String,
    pub payload_binary: Vec<u8>,
}

impl Default for CastMessage {
    fn default() -> Self {
        Self {
            protocol_version: 0,
            source_id: String::new(),
            destination_id: String::new(),
            namespace: String::new(),
            payload_type: CastPayloadType::String,
            payload_utf8: String::new(),
            payload_binary: Vec::new(),
        }
    }
}

impl CastMessage {
    pub fn new_string(
        namespace: impl Into<String>,
        source_id: impl Into<String>,
        destination_id: impl Into<String>,
        payload_utf8: impl Into<String>,
    ) -> Self {
        Self {
            protocol_version: 0,
            source_id: source_id.into(),
            destination_id: destination_id.into(),
            namespace: namespace.into(),
            payload_type: CastPayloadType::String,
            payload_utf8: payload_utf8.into(),
            payload_binary: Vec::new(),
        }
    }

    pub fn new_binary(
        namespace: impl Into<String>,
        source_id: impl Into<String>,
        destination_id: impl Into<String>,
        payload_binary: Vec<u8>,
    ) -> Self {
        Self {
            protocol_version: 0,
            source_id: source_id.into(),
            destination_id: destination_id.into(),
            namespace: namespace.into(),
            payload_type: CastPayloadType::Binary,
            payload_utf8: String::new(),
            payload_binary,
        }
    }

    /// Decodes a `castchannel::CastMessage` from protobuf wire bytes (`ParseFromArray`).
    pub fn parse_from_bytes(data: &[u8]) -> Result<Self, String> {
        let mut msg = Self::default();
        let mut pos = 0usize;
        while pos < data.len() {
            let tag = read_varint(data, &mut pos)?;
            let field_num = tag >> 3;
            let wire_type = tag & 0x07;
            match (field_num, wire_type) {
                (1, 0) => msg.protocol_version = read_varint(data, &mut pos)? as u32,
                (2, 2) => msg.source_id = read_pb_string(data, &mut pos)?,
                (3, 2) => msg.destination_id = read_pb_string(data, &mut pos)?,
                (4, 2) => msg.namespace = read_pb_string(data, &mut pos)?,
                (5, 0) => {
                    let v = read_varint(data, &mut pos)?;
                    msg.payload_type = match v {
                        0 => CastPayloadType::String,
                        1 => CastPayloadType::Binary,
                        _ => return Err(format!("unknown CastMessage payload_type: {v}")),
                    };
                }
                (6, 2) => msg.payload_utf8 = read_pb_string(data, &mut pos)?,
                (7, 2) => msg.payload_binary = read_pb_bytes(data, &mut pos)?.to_vec(),
                (_, wt) => skip_pb_field(data, &mut pos, wt)?,
            }
        }
        Ok(msg)
    }

    /// Serializes this `CastMessage` into protobuf wire bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        write_pb_varint_field(&mut out, 1, self.protocol_version as u64);
        if !self.source_id.is_empty() {
            write_pb_bytes_field(&mut out, 2, self.source_id.as_bytes());
        }
        if !self.destination_id.is_empty() {
            write_pb_bytes_field(&mut out, 3, self.destination_id.as_bytes());
        }
        if !self.namespace.is_empty() {
            write_pb_bytes_field(&mut out, 4, self.namespace.as_bytes());
        }
        write_pb_varint_field(&mut out, 5, self.payload_type as u64);
        if !self.payload_utf8.is_empty() {
            write_pb_bytes_field(&mut out, 6, self.payload_utf8.as_bytes());
        }
        if !self.payload_binary.is_empty() {
            write_pb_bytes_field(&mut out, 7, &self.payload_binary);
        }
        out
    }

    /// Encodes a length-prefixed Cast v2 TCP/TLS frame (`[u32 BE][CastMessage]`).
    pub fn encode_framed(&self) -> Vec<u8> {
        let payload = self.encode();
        let len_bytes = (payload.len() as u32).to_be_bytes();
        let mut frame = Vec::with_capacity(PACKET_HEADER_LEN + payload.len());
        frame.extend_from_slice(&len_bytes);
        frame.extend_from_slice(&payload);
        frame
    }
}

/// Pure-Rust representation of `castchannel::DeviceAuthMessage`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceAuthMessage {
    pub challenge: Option<Vec<u8>>,
    pub response: Option<Vec<u8>>,
    pub error_type: Option<i32>,
}

impl DeviceAuthMessage {
    /// Decodes a `DeviceAuthMessage` from `payload_binary` (`ParseFromString`).
    pub fn parse_from_bytes(data: &[u8]) -> Result<Self, String> {
        let mut auth = Self::default();
        let mut pos = 0usize;
        while pos < data.len() {
            let tag = read_varint(data, &mut pos)?;
            let field_num = tag >> 3;
            let wire_type = tag & 0x07;
            match (field_num, wire_type) {
                (1, 2) => auth.challenge = Some(read_pb_bytes(data, &mut pos)?.to_vec()),
                (2, 2) => auth.response = Some(read_pb_bytes(data, &mut pos)?.to_vec()),
                (3, 2) => {
                    let err_bytes = read_pb_bytes(data, &mut pos)?;
                    auth.error_type = Some(parse_auth_error(err_bytes)?);
                }
                (_, wt) => skip_pb_field(data, &mut pos, wt)?,
            }
        }
        Ok(auth)
    }

    /// Serializes this `DeviceAuthMessage` into protobuf wire bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        if let Some(ch) = &self.challenge {
            write_pb_bytes_field(&mut out, 1, ch);
        }
        if let Some(resp) = &self.response {
            write_pb_bytes_field(&mut out, 2, resp);
        }
        if let Some(err) = self.error_type {
            let mut sub = Vec::new();
            write_pb_varint_field(&mut sub, 1, err as u64);
            write_pb_bytes_field(&mut out, 3, &sub);
        }
        out
    }
}

fn parse_auth_error(data: &[u8]) -> Result<i32, String> {
    let mut pos = 0usize;
    let mut err_type = 0i32;
    while pos < data.len() {
        let tag = read_varint(data, &mut pos)?;
        let field_num = tag >> 3;
        let wire_type = tag & 0x07;
        match (field_num, wire_type) {
            (1, 0) => err_type = read_varint(data, &mut pos)? as i32,
            (_, wt) => skip_pb_field(data, &mut pos, wt)?,
        }
    }
    Ok(err_type)
}

fn read_varint(data: &[u8], pos: &mut usize) -> Result<u64, String> {
    let mut value = 0u64;
    let mut shift = 0u32;
    for _ in 0..10 {
        let b = *data
            .get(*pos)
            .ok_or_else(|| "truncated protobuf varint".to_string())?;
        *pos += 1;
        value |= ((b & 0x7F) as u64) << shift;
        if (b & 0x80) == 0 {
            return Ok(value);
        }
        shift += 7;
    }
    Err("malformed protobuf varint (too long)".to_string())
}

fn read_pb_bytes<'a>(data: &'a [u8], pos: &mut usize) -> Result<&'a [u8], String> {
    let len = read_varint(data, pos)? as usize;
    let end = pos
        .checked_add(len)
        .ok_or_else(|| "protobuf length overflow".to_string())?;
    if end > data.len() {
        return Err("truncated protobuf length-delimited field".to_string());
    }
    let slice = &data[*pos..end];
    *pos = end;
    Ok(slice)
}

fn read_pb_string(data: &[u8], pos: &mut usize) -> Result<String, String> {
    let bytes = read_pb_bytes(data, pos)?;
    std::str::from_utf8(bytes)
        .map(|s| s.to_string())
        .map_err(|e| format!("invalid UTF-8 in protobuf string field: {e}"))
}

fn skip_pb_field(data: &[u8], pos: &mut usize, wire_type: u64) -> Result<(), String> {
    match wire_type {
        0 => {
            let _ = read_varint(data, pos)?;
            Ok(())
        }
        1 => {
            if *pos + 8 > data.len() {
                return Err("truncated 64-bit protobuf field".to_string());
            }
            *pos += 8;
            Ok(())
        }
        2 => {
            let _ = read_pb_bytes(data, pos)?;
            Ok(())
        }
        5 => {
            if *pos + 4 > data.len() {
                return Err("truncated 32-bit protobuf field".to_string());
            }
            *pos += 4;
            Ok(())
        }
        _ => Err(format!("unsupported protobuf wire type: {wire_type}")),
    }
}

fn write_varint(out: &mut Vec<u8>, mut val: u64) {
    loop {
        let mut byte = (val & 0x7F) as u8;
        val >>= 7;
        if val != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if val == 0 {
            break;
        }
    }
}

fn write_pb_varint_field(out: &mut Vec<u8>, field_num: u32, val: u64) {
    write_varint(out, ((field_num as u64) << 3) | 0);
    write_varint(out, val);
}

fn write_pb_bytes_field(out: &mut Vec<u8>, field_num: u32, bytes: &[u8]) {
    write_varint(out, ((field_num as u64) << 3) | 2);
    write_varint(out, bytes.len() as u64);
    out.extend_from_slice(bytes);
}

// ============================================================================
// Transport, HTTP Artwork & Interrupt Abstractions
// ============================================================================

/// Outcome of `ChromecastComm::receive`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ReceiveOutcome {
    /// Read `n` bytes into the caller buffer.
    Bytes(usize),
    /// Timed out waiting for data.
    Timeout,
    /// Interrupted (`EINTR`) before completing the read.
    Interrupted,
}

/// Abstract Chromecast communication channel (`ChromecastCommunication`).
pub trait ChromecastComm: Send {
    fn server_base_url(&self) -> String;
    fn msg_auth(&mut self) -> u32;
    fn msg_ping(&mut self) -> u32;
    fn msg_pong(&mut self) -> u32;
    fn msg_connect(&mut self, destination_id: &str) -> u32;
    fn msg_receiver_launch_app(&mut self) -> u32;
    fn msg_receiver_get_status(&mut self) -> u32;
    fn msg_receiver_close(&mut self, destination_id: &str) -> u32;
    fn msg_player_load(
        &mut self,
        destination_id: &str,
        mime: &str,
        meta: Option<&VlcMeta>,
        input_length: VlcTick,
    ) -> u32;
    fn msg_player_play(&mut self, destination_id: &str, media_session_id: i64) -> u32;
    fn msg_player_stop(&mut self, destination_id: &str, media_session_id: i64) -> u32;
    fn msg_player_pause(&mut self, destination_id: &str, media_session_id: i64) -> u32;
    fn msg_player_get_status(&mut self, destination_id: &str) -> u32;
    fn receive(&mut self, buf: &mut [u8], timeout_ms: i64) -> Result<ReceiveOutcome, VlcError>;
}

/// Factory for creating/re-initializing `ChromecastComm` instances during `reinit()`.
pub trait ChromecastCommFactory<C: ChromecastComm>: Send {
    fn create(
        &mut self,
        stream_path: &str,
        stream_port: u16,
        device_addr: &str,
        device_port: u16,
    ) -> Result<C, VlcError>;
}

/// HTTP server registration handle (`httpd_info_t` + `httpd_FileNew`).
pub trait HttpdService: Send {
    fn bind_url(&mut self, path: &str) -> Result<(), String>;
    fn register_file(&mut self, path: &str, content_type: &str) -> Result<u64, String>;
    fn unregister_file(&mut self, file_id: u64);
    fn unbind_url(&mut self, path: &str);
}

/// Stream opener for reading local artwork (`vlc_stream_NewURL` + `vlc_stream_GetSize` + `vlc_stream_Read`).
pub trait ArtworkStreamOpener: Send {
    /// Returns `(total_size, reader)` for `url`.
    fn open(&mut self, url: &str) -> Result<(u64, Box<dyn Read + Send>), VlcError>;
}

/// HTTP root & file tracking matching `intf_sys_t::httpd_info_t`.
#[derive(Debug, Clone)]
pub struct HttpdInfo {
    pub port: u16,
    pub root: String,
    pub url_bound: bool,
}

impl HttpdInfo {
    /// Mirrors `httpd_info_t::httpd_info_t(httpd_host_t*, int port)`.
    /// Retries up to 3 times generating `/chromecast/<tick>/<rand>` and binding via `HttpdService`.
    pub fn new(
        httpd: &mut dyn HttpdService,
        port: u16,
        clock: &dyn ClockSource,
    ) -> Result<Self, VlcError> {
        static NEXT_NONCE: AtomicU64 = AtomicU64::new(0x5EED_CAFE_BABE_0001);

        for attempt in 0..3u64 {
            let tick = clock.tick_now();
            // SplitMix-style deterministic mixing avoiding external RNG crates.
            let mut x = NEXT_NONCE
                .fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed)
                ^ (tick as u64).wrapping_add(attempt);
            x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            let rand_val = x ^ (x >> 31);

            let root = format!("/chromecast/{tick}/{rand_val}");
            if httpd.bind_url(&root).is_ok() {
                return Ok(Self {
                    port,
                    root,
                    url_bound: true,
                });
            }
        }
        Err(VlcError::Generic("unable to bind to http path".to_string()))
    }

    pub fn release(&mut self, httpd: &mut dyn HttpdService) {
        if self.url_bound {
            httpd.unbind_url(&self.root);
            self.url_bound = false;
        }
    }
}

/// Callback invoked for input events (`on_input_event_itf`).
pub type InputEventCallback = Box<dyn FnMut(CcInputEvent) + Send>;
/// Callback invoked when Chromecast pause state changes (`on_paused_changed_itf`).
pub type PausedChangedCallback = Box<dyn FnMut(bool) + Send>;

// ============================================================================
// Controller State & Thread-Safe `IntfSys` (ports `intf_sys_t`)
// ============================================================================

struct ControllerInner<C: ChromecastComm> {
    device_port: u16,
    mime: String,
    device_addr: String,
    device_name: String,

    app_transport_id: String,
    last_request_id: u32,
    media_session_id: i64,

    on_input_event: Option<InputEventCallback>,
    on_paused_changed: Option<PausedChangedCallback>,

    communication: Option<C>,
    msg_queue: VecDeque<QueueableMessages>,
    state: States,
    retry_on_fail: bool,
    played_once: bool,
    paused_once: bool,
    request_stop: bool,
    request_load: bool,
    paused: bool,
    input_length: VlcTick,
    input_eof: bool,
    cc_eof: bool,
    pace: bool,
    interrupted: bool,

    meta: Option<VlcMeta>,

    httpd: HttpdInfo,
    httpd_file_id: Option<u64>,
    art_http_ip: String,
    art_url: Option<String>,
    art_idx: u32,

    cc_time_last_request_date: VlcTick,
    cc_time_date: VlcTick,
    cc_time: VlcTick,

    ping_retries_left: u8,
}

/// Pure-Rust port of `intf_sys_t` managing Chromecast playback, pacing,
/// artwork hosting, and the Cast v2 protocol state machine.
pub struct IntfSys<C: ChromecastComm> {
    inner: Mutex<ControllerInner<C>>,
    state_changed_cond: Condvar,
    pace_cond: Condvar,
    killed: AtomicBool,
    clock: Arc<dyn ClockSource>,
    logger: Mutex<Box<dyn Logger>>,
}

impl<C: ChromecastComm> IntfSys<C> {
    /// Constructs a new `IntfSys` controller, mirroring `intf_sys_t::intf_sys_t`.
    pub fn new(
        device_addr: impl Into<String>,
        device_port: u16,
        device_name: Option<String>,
        local_port: u16,
        communication: C,
        httpd: &mut dyn HttpdService,
        clock: Arc<dyn ClockSource>,
        logger: Box<dyn Logger>,
    ) -> Result<Self, VlcError> {
        let httpd_info = HttpdInfo::new(httpd, local_port, clock.as_ref())?;
        let art_http_ip = communication.server_base_url();

        let inner = ControllerInner {
            device_port,
            mime: String::new(),
            device_addr: device_addr.into(),
            device_name: device_name.unwrap_or_else(|| "Unknown".to_string()),
            app_transport_id: String::new(),
            last_request_id: 0,
            media_session_id: 0,
            on_input_event: None,
            on_paused_changed: None,
            communication: Some(communication),
            msg_queue: VecDeque::new(),
            state: States::Authenticating,
            retry_on_fail: false,
            played_once: false,
            paused_once: false,
            request_stop: false,
            request_load: false,
            paused: false,
            input_length: VLC_TICK_INVALID,
            input_eof: false,
            cc_eof: false,
            pace: false,
            interrupted: false,
            meta: None,
            httpd: httpd_info,
            httpd_file_id: None,
            art_http_ip,
            art_url: None,
            art_idx: 0,
            cc_time_last_request_date: VLC_TICK_INVALID,
            cc_time_date: VLC_TICK_INVALID,
            cc_time: VLC_TICK_INVALID,
            ping_retries_left: PING_WAIT_RETRIES,
        };

        Ok(Self {
            inner: Mutex::new(inner),
            state_changed_cond: Condvar::new(),
            pace_cond: Condvar::new(),
            killed: AtomicBool::new(false),
            clock,
            logger: Mutex::new(logger),
        })
    }

    fn log(&self, level: LogLevel, msg: &str) {
        if let Ok(mut log) = self.logger.lock() {
            log.log(level, msg);
        }
    }

    /// Marks the controller as killed (mirrors `vlc_killed()` / `vlc_interrupt_kill()`).
    pub fn mark_killed(&self) {
        self.killed.store(true, Ordering::Release);
        self.interrupt_wake_up();
    }

    pub fn is_killed(&self) -> bool {
        self.killed.load(Ordering::Acquire)
    }

    /// Mirrors `~intf_sys_t()` teardown close messages and HTTP cleanup.
    pub fn teardown(&self, httpd: &mut dyn HttpdService) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let inner = &mut *guard;
        if let Some(comm) = inner.communication.as_mut() {
            match inner.state {
                States::Ready
                | States::Loading
                | States::Buffering
                | States::Playing
                | States::Paused
                | States::Stopping
                | States::Stopped => {
                    comm.msg_receiver_close(&inner.app_transport_id);
                    comm.msg_receiver_close(DEFAULT_CHROMECAST_RECEIVER);
                }
                States::Connecting | States::Connected | States::Launching => {
                    comm.msg_receiver_close(DEFAULT_CHROMECAST_RECEIVER);
                }
                _ => {}
            }
        }
        inner.communication = None;
        if let Some(fid) = inner.httpd_file_id.take() {
            httpd.unregister_file(fid);
        }
        inner.httpd.release(httpd);
    }

    /// Mirrors `intf_sys_t::preservePlaybackOnTeardown()`.
    pub fn preserve_playback_on_teardown(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.state = States::TakenOver;
    }

    /// Mirrors `intf_sys_t::reinit()`.
    pub fn reinit<F: ChromecastCommFactory<C>>(&self, factory: &mut F) -> bool {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        debug_assert_eq!(guard.state, States::Dead);
        if guard.state != States::Dead {
            return false;
        }
        guard.communication = None;

        let stream_path = format!("{}/stream", guard.httpd.root);
        let stream_port = guard.httpd.port;
        let addr = guard.device_addr.clone();
        let port = guard.device_port;

        match factory.create(&stream_path, stream_port, &addr, port) {
            Ok(comm) => {
                guard.art_http_ip = comm.server_base_url();
                guard.communication = Some(comm);
                guard.state = States::Authenticating;
                guard.ping_retries_left = PING_WAIT_RETRIES;
                true
            }
            Err(err) => {
                self.log(
                    LogLevel::Warn,
                    &format!("failed to re-init ChromecastCommunication ({err})"),
                );
                guard.communication = None;
                false
            }
        }
    }

    /// Mirrors `intf_sys_t::httpd_file_fill()`.
    pub fn httpd_file_fill(&self, opener: &mut dyn ArtworkStreamOpener) -> VlcResult<Vec<u8>> {
        let art_url = {
            let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            match &guard.art_url {
                Some(url) => url.clone(),
                None => return Err(VlcError::Generic("no artwork URL configured".to_string())),
            }
        };

        let (size, stream) = opener.open(&art_url)?;
        if size > MAX_ARTWORK_SIZE as u64 {
            self.log(LogLevel::Warn, "art stream is too big or invalid");
            return Err(VlcError::Generic(
                "art stream is too big or invalid".to_string(),
            ));
        }
        let expected = size as usize;
        let mut data = Vec::with_capacity(expected);
        stream
            .take(size)
            .read_to_end(&mut data)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        if data.len() != expected {
            return Err(VlcError::Generic(
                "short read while loading artwork".to_string(),
            ));
        }
        Ok(data)
    }

    /// Mirrors `intf_sys_t::prepareHttpArtwork()`.
    fn prepare_http_artwork_locked(
        &self,
        guard: &mut ControllerInner<C>,
        httpd: Option<&mut dyn HttpdService>,
    ) {
        let psz_art = guard
            .meta
            .as_ref()
            .and_then(|m| m.get(VLC_META_ARTWORK_URL))
            .map(|s| s.to_string());

        let Some(psz_art) = psz_art else {
            return;
        };
        if psz_art.starts_with("http") {
            return;
        }

        let art_root = format!("{}/art", guard.httpd.root);
        let art_subpath = if guard.art_url.as_deref() == Some(psz_art.as_str()) {
            debug_assert_ne!(guard.art_idx, 0);
            format!("{}/{}", art_root, guard.art_idx.saturating_sub(1))
        } else {
            let Some(httpd) = httpd else {
                return;
            };
            let subpath = format!("{}/{}", art_root, guard.art_idx);
            guard.art_idx = guard.art_idx.wrapping_add(1);
            if let Some(old_id) = guard.httpd_file_id.take() {
                httpd.unregister_file(old_id);
            }
            match httpd.register_file(&subpath, "application/octet-stream") {
                Ok(new_id) => {
                    guard.httpd_file_id = Some(new_id);
                    guard.art_url = Some(psz_art);
                }
                Err(_) => return,
            }
            subpath
        };

        let full_url = format!("{}{}", guard.art_http_ip, art_subpath);
        if let Some(meta) = guard.meta.as_mut() {
            meta.set(VLC_META_ARTWORK_URL, full_url);
        }
    }

    /// Mirrors `intf_sys_t::tryLoad()`.
    fn try_load_locked(&self, guard: &mut ControllerInner<C>) {
        if !guard.request_load {
            return;
        }

        if !guard.state.is_ready() {
            if guard.state == States::Dead {
                self.log(LogLevel::Warn, "no Chromecast hook possible");
                guard.request_load = false;
            } else if guard.state == States::Connected {
                self.log(LogLevel::Debug, "Starting the media receiver application");
                // Don't use set_state as we don't want to signal the condition in this case.
                guard.state = States::Launching;
                if let Some(comm) = guard.communication.as_mut() {
                    comm.msg_receiver_launch_app();
                }
            }
            return;
        }

        guard.request_load = false;
        debug_assert!(!guard.app_transport_id.is_empty());

        let app_id = guard.app_transport_id.clone();
        let mime = guard.mime.clone();
        let meta_clone = guard.meta.clone();
        let input_length = guard.input_length;

        if let Some(comm) = guard.communication.as_mut() {
            let req_id = comm.msg_player_load(&app_id, &mime, meta_clone.as_ref(), input_length);
            guard.last_request_id = req_id;
            if req_id != K_INVALID_ID {
                guard.state = States::Loading;
            }
        }
    }

    /// Mirrors `intf_sys_t::setRetryOnFail(bool enabled)`.
    pub fn set_retry_on_fail(&self, enabled: bool) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.retry_on_fail = enabled;
    }

    /// Mirrors `intf_sys_t::setHasInput(const std::string mime_type)`.
    pub fn set_has_input<F: ChromecastCommFactory<C>>(
        &self,
        mime_type: impl Into<String>,
        factory: Option<&mut F>,
        httpd: Option<&mut dyn HttpdService>,
    ) {
        if self.state() == States::Dead {
            if let Some(fac) = factory {
                let _ = self.reinit(fac);
            }
        }

        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        self.log(LogLevel::Debug, "Loading content");

        guard.mime = mime_type.into();
        guard.msg_queue.clear();

        self.prepare_http_artwork_locked(&mut guard, httpd);

        guard.request_stop = false;
        guard.played_once = false;
        guard.paused_once = false;
        guard.paused = false;
        guard.cc_eof = false;
        guard.request_load = true;
        guard.cc_time_last_request_date = VLC_TICK_INVALID;
        guard.cc_time_date = VLC_TICK_INVALID;
        guard.cc_time = VLC_TICK_INVALID;
        guard.media_session_id = 0;

        self.try_load_locked(&mut guard);
        self.state_changed_cond.notify_one();
    }

    pub fn is_state_error(&self) -> bool {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.state.is_error()
    }

    pub fn is_state_playing(&self) -> bool {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.state.is_playing()
    }

    pub fn is_state_ready(&self) -> bool {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.state.is_ready()
    }

    /// Mirrors `intf_sys_t::setPacing(bool do_pace)`.
    pub fn set_pacing(&self, do_pace: bool) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.pace == do_pace {
            return;
        }
        guard.pace = do_pace;
        self.pace_cond.notify_one();
    }

    /// Mirrors `intf_sys_t::interrupt_wake_up()`.
    pub fn interrupt_wake_up(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.interrupted = true;
        self.pace_cond.notify_one();
    }

    fn is_finished_playing_locked(guard: &ControllerInner<C>) -> bool {
        guard.cc_eof || guard.state.is_error() || guard.state == States::Stopped
    }

    /// Mirrors `intf_sys_t::pace()`.
    /// Uses `wait_timeout` bounded by `PACE_WAIT_TIMEOUT_MS` (default 500 ms, or caller-supplied timeout).
    pub fn pace(&self) -> PaceResult {
        self.pace_with_timeout(Duration::from_millis(PACE_WAIT_TIMEOUT_MS))
    }

    /// Bounded variant of `pace()` allowing deterministic short waits in tests.
    pub fn pace_with_timeout(&self, timeout: Duration) -> PaceResult {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.interrupted = false;

        let deadline = Instant::now() + timeout;
        let mut timed_out = false;

        while !Self::is_finished_playing_locked(&guard)
            && (guard.pace || guard.input_eof)
            && !guard.interrupted
            && !timed_out
        {
            let now = Instant::now();
            if now >= deadline {
                timed_out = true;
                break;
            }
            let (new_guard, wait_res) = self
                .pace_cond
                .wait_timeout(guard, deadline - now)
                .unwrap_or_else(|e| e.into_inner());
            guard = new_guard;
            if wait_res.timed_out() {
                timed_out = true;
            }
        }

        if guard.cc_eof {
            PaceResult::OkEnded
        } else if guard.state.is_error() || guard.state == States::Stopped {
            if guard.state == States::LoadFailed && guard.retry_on_fail {
                guard.state = States::Ready;
                return PaceResult::ErrRetry;
            }
            PaceResult::Err
        } else if !timed_out {
            PaceResult::Ok
        } else {
            PaceResult::OkWait
        }
    }

    /// Mirrors `intf_sys_t::sendInputEvent(enum cc_input_event, union cc_input_arg)`.
    pub fn send_input_event(&self, event: CcInputEvent) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let should_emit = match event {
            CcInputEvent::Eof(eof) => {
                if guard.input_eof != eof {
                    guard.input_eof = eof;
                    true
                } else {
                    false
                }
            }
            CcInputEvent::Retry => true,
        };
        if !should_emit {
            return;
        }
        if let Some(mut cb) = guard.on_input_event.take() {
            drop(guard);
            cb(event);
            let mut reg_guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if reg_guard.on_input_event.is_none() {
                reg_guard.on_input_event = Some(cb);
            }
        }
    }

    /// Mirrors `intf_sys_t::processMessage(const castchannel::CastMessage &msg)`.
    pub fn process_message(&self, msg: &CastMessage) -> bool {
        let ns = msg.namespace.as_str();
        self.log(
            LogLevel::Debug,
            &format!(
                "processMessage: {}->{} {}",
                ns, msg.destination_id, msg.payload_utf8
            ),
        );

        if ns == NAMESPACE_DEVICEAUTH {
            self.process_auth_message(msg);
            return true;
        }
        if ns != NAMESPACE_HEARTBEAT
            && ns != NAMESPACE_RECEIVER
            && ns != NAMESPACE_MEDIA
            && ns != NAMESPACE_CONNECTION
        {
            self.log(LogLevel::Warn, &format!("Unknown namespace: {ns}"));
            return true;
        }

        let mut reader = ChromecastCtrlJson::new(&msg.payload_utf8);
        let Ok(json) = parse_json_from_reader(&mut reader) else {
            self.log(LogLevel::Debug, "error: could not parse json!");
            return false;
        };

        if ns == NAMESPACE_HEARTBEAT {
            self.process_heartbeat_message(&json);
            true
        } else if ns == NAMESPACE_RECEIVER {
            self.process_receiver_message(msg, &json)
        } else if ns == NAMESPACE_MEDIA {
            self.process_media_message(msg, &json);
            true
        } else {
            self.process_connection_message(&json);
            true
        }
    }

    /// Mirrors `intf_sys_t::processAuthMessage`.
    pub fn process_auth_message(&self, msg: &CastMessage) {
        let Ok(auth_message) = DeviceAuthMessage::parse_from_bytes(&msg.payload_binary) else {
            self.log(LogLevel::Warn, "Failed to parse the payload");
            return;
        };

        if let Some(err_type) = auth_message.error_type {
            self.log(
                LogLevel::Error,
                &format!("Authentication error: {err_type}"),
            );
        } else if auth_message.response.is_none() {
            self.log(
                LogLevel::Error,
                "Authentication message has no response field",
            );
        } else {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            self.set_state_locked(&mut guard, States::Connecting);
            if let Some(comm) = guard.communication.as_mut() {
                comm.msg_connect(DEFAULT_CHROMECAST_RECEIVER);
                comm.msg_receiver_get_status();
            }
        }
    }

    /// Mirrors `intf_sys_t::processHeartBeatMessage`.
    pub fn process_heartbeat_message(&self, entry: &JsonValue) {
        let msg_type = entry.get_str_view("type");
        if msg_type == "PING" {
            self.log(LogLevel::Debug, "PING received from the Chromecast");
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(comm) = guard.communication.as_mut() {
                comm.msg_pong();
            }
        } else if msg_type == "PONG" {
            self.log(LogLevel::Debug, "PONG received from the Chromecast");
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.ping_retries_left = PING_WAIT_RETRIES;
        } else {
            self.log(
                LogLevel::Warn,
                &format!("Heartbeat command not supported: {msg_type}"),
            );
        }
    }

    /// Mirrors `intf_sys_t::processReceiverMessage`.
    pub fn process_receiver_message(&self, msg: &CastMessage, entry: &JsonValue) -> bool {
        let msg_type = entry.get_str_view("type");
        let mut ret = true;

        if msg_type == "RECEIVER_STATUS" {
            let Some(status) = entry.get("status") else {
                self.log(LogLevel::Error, "receiver message: bad payload");
                return false;
            };
            let mut matched_transport: Option<String> = None;
            if let Some(applications) = status.get("applications").and_then(|v| v.as_array()) {
                for app in applications {
                    let app_id = app.get_str("appId");
                    let transport_id = app.get_str("transportId");
                    if app_id == Some(APP_ID) {
                        if let Some(tid) = transport_id {
                            matched_transport = Some(tid.to_string());
                            break;
                        }
                    }
                }
            }

            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            match guard.state {
                States::Connecting => {
                    if let Some(tid) = matched_transport {
                        self.log(
                            LogLevel::Debug,
                            "Media receiver application was already running",
                        );
                        guard.app_transport_id = tid.clone();
                        if let Some(comm) = guard.communication.as_mut() {
                            comm.msg_connect(&tid);
                        }
                        self.set_state_locked(&mut guard, States::Ready);
                    } else {
                        self.set_state_locked(&mut guard, States::Connected);
                    }
                }
                States::Launching => {
                    if let Some(tid) = matched_transport {
                        self.log(
                            LogLevel::Debug,
                            "Media receiver application has been started.",
                        );
                        guard.app_transport_id = tid.clone();
                        if let Some(comm) = guard.communication.as_mut() {
                            comm.msg_connect(&tid);
                        }
                        self.set_state_locked(&mut guard, States::Ready);
                    }
                }
                States::Loading
                | States::Playing
                | States::Paused
                | States::Ready
                | States::TakenOver
                | States::Dead => {
                    if matched_transport.is_none() {
                        self.log(LogLevel::Warn, "Media receiver application got closed.");
                        self.set_state_locked(&mut guard, States::Stopped);
                        guard.app_transport_id.clear();
                        guard.media_session_id = 0;
                    }
                }
                States::Connected if matched_transport.is_none() => {}
                _ => {
                    self.log(
                        LogLevel::Warn,
                        &format!(
                            "Unexpected RECEIVER_STATUS with state {}. Checking media status",
                            guard.state.as_str()
                        ),
                    );
                    if guard.last_request_id == 0 {
                        let app_id = guard.app_transport_id.clone();
                        if let Some(comm) = guard.communication.as_mut() {
                            guard.last_request_id = comm.msg_player_get_status(&app_id);
                        }
                    }
                }
            }
        } else if msg_type == "LAUNCH_ERROR" {
            let reason = entry.get_str("reason").unwrap_or("unknown");
            self.log(
                LogLevel::Error,
                &format!("Failed to start the MediaPlayer: {reason}"),
            );
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.app_transport_id.clear();
            guard.media_session_id = 0;
            self.set_state_locked(&mut guard, States::Dead);
            ret = false;
        } else {
            self.log(
                LogLevel::Warn,
                &format!("Receiver command not supported: {}", msg.payload_utf8),
            );
        }

        ret
    }

    /// Mirrors `intf_sys_t::processMediaMessage`.
    pub fn process_media_message(&self, msg: &CastMessage, entry: &JsonValue) {
        let msg_type = entry.get_str_view("type");
        let request_id = entry.get_num("requestId") as i64;

        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.last_request_id != 0 && request_id != guard.last_request_id as i64 {
            return;
        }
        guard.last_request_id = 0;

        if msg_type == "MEDIA_STATUS" {
            let Some(status) = entry.get("status") else {
                return;
            };
            let Some(status_arr) = status.as_array() else {
                return;
            };
            if status_arr.is_empty() {
                self.log(
                    LogLevel::Warn,
                    "Bad payload, got a media status message with less than one session Id",
                );
                return;
            }

            let session_obj = &status_arr[0];
            let session_id = session_obj.get_num("mediaSessionId") as i64;
            let new_player_state = session_obj.get_str_view("playerState");
            let idle_reason = session_obj.get_str_view("idleReason");

            self.log(
                LogLevel::Debug,
                &format!("Player state: {new_player_state} sessionId: {session_id}"),
            );

            if session_id != 0 && guard.media_session_id != 0 && guard.media_session_id != session_id
            {
                self.log(
                    LogLevel::Warn,
                    "Ignoring message for a different media session",
                );
                return;
            }

            if new_player_state == "IDLE" || new_player_state.is_empty() {
                if !matches!(
                    guard.state,
                    States::Ready | States::LoadFailed | States::Loading
                ) {
                    if idle_reason == "INTERRUPTED" {
                        self.set_state_locked(&mut guard, States::TakenOver);
                    } else if idle_reason == "ERROR" && guard.state == States::Playing {
                        self.set_state_locked(&mut guard, States::LoadFailed);
                    } else if guard.state == States::Buffering {
                        self.set_state_locked(&mut guard, States::LoadFailed);
                    } else {
                        if idle_reason == "FINISHED" {
                            guard.cc_eof = true;
                        }
                        self.set_state_locked(&mut guard, States::Ready);
                    }
                }
            } else {
                if guard.media_session_id == 0 {
                    guard.media_session_id = session_id;
                    self.log(
                        LogLevel::Debug,
                        &format!("New mediaSessionId: {}", guard.media_session_id),
                    );
                }

                if guard.request_stop {
                    guard.request_stop = false;
                    let app_id = guard.app_transport_id.clone();
                    let sid = guard.media_session_id;
                    if let Some(comm) = guard.communication.as_mut() {
                        guard.last_request_id = comm.msg_player_stop(&app_id, sid);
                    }
                    self.set_state_locked(&mut guard, States::Stopping);
                } else if new_player_state == "PLAYING" {
                    let current_time = Self::time_cc_to_vlc(session_obj.get_num("currentTime"));
                    guard.cc_time = current_time;
                    guard.cc_time_date = self.clock.tick_now();
                    self.set_state_locked(&mut guard, States::Playing);
                } else if new_player_state == "BUFFERING" {
                    if guard.state != States::Buffering {
                        self.set_state_locked(&mut guard, States::Buffering);
                    }
                } else if new_player_state == "PAUSED" {
                    if guard.state != States::Paused {
                        self.set_state_locked(&mut guard, States::Paused);
                    }
                } else if new_player_state == "LOADING" {
                    if guard.state != States::Loading {
                        self.log(LogLevel::Debug, "Chromecast is loading the stream");
                        self.set_state_locked(&mut guard, States::Loading);
                    }
                } else {
                    self.log(
                        LogLevel::Warn,
                        &format!("Unknown Chromecast MEDIA_STATUS state {new_player_state}"),
                    );
                }
            }
        } else if msg_type == "LOAD_FAILED" {
            self.log(LogLevel::Error, "Media load failed");
            self.set_state_locked(&mut guard, States::LoadFailed);
        } else if msg_type == "LOAD_CANCELLED" {
            self.log(LogLevel::Debug, "LOAD canceled by another command");
        } else if msg_type == "INVALID_REQUEST" {
            let reason = entry.get_str("reason").unwrap_or("");
            self.log(
                LogLevel::Debug,
                &format!("We sent an invalid request reason:{reason}"),
            );
        } else {
            self.log(
                LogLevel::Warn,
                &format!("Media command not supported: {}", msg.payload_utf8),
            );
        }
    }

    /// Mirrors `intf_sys_t::processConnectionMessage`.
    pub fn process_connection_message(&self, entry: &JsonValue) {
        let msg_type = entry.get_str_view("type");
        if msg_type == "CLOSE" {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.app_transport_id.clear();
            guard.media_session_id = 0;
            self.set_state_locked(&mut guard, States::Connected);
        } else {
            self.log(
                LogLevel::Warn,
                &format!("Connection command not supported: {msg_type}"),
            );
        }
    }

    /// Mirrors `intf_sys_t::handleMessages()` for one framed packet or timeout event.
    pub fn handle_messages(&self) -> bool {
        let mut packet = [0u8; PACKET_MAX_LEN];
        let mut payload_size: Option<usize> = None;
        let mut received: usize = 0;
        let begin_time = self.clock.tick_now();

        loop {
            let target_len = match payload_size {
                None => PACKET_HEADER_LEN,
                Some(len) => PACKET_HEADER_LEN + len,
            };
            if received == target_len && payload_size.is_some() {
                break;
            }
            let elapsed_sec = sec_from_vlc_tick(self.clock.tick_now() - begin_time);
            let timeout_ms = PING_WAIT_TIME - elapsed_sec;

            let outcome = {
                let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                let Some(comm) = guard.communication.as_mut() else {
                    return false;
                };
                comm.receive(&mut packet[received..target_len], timeout_ms)
            };

            match outcome {
                Ok(ReceiveOutcome::Interrupted) => return true,
                Ok(ReceiveOutcome::Timeout) => {
                    let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    if guard.ping_retries_left == 0 {
                        guard.state = States::Dead;
                        self.log(LogLevel::Warn, "No PING response from the chromecast");
                        return false;
                    }
                    guard.ping_retries_left -= 1;
                    if let Some(comm) = guard.communication.as_mut() {
                        comm.msg_ping();
                        comm.msg_receiver_get_status();
                    }
                    return true;
                }
                Ok(ReceiveOutcome::Bytes(n)) => {
                    if n == 0 {
                        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                        self.set_state_locked(&mut guard, States::Dead);
                        return false;
                    }
                    received += n;
                    if payload_size.is_none() && received >= PACKET_HEADER_LEN {
                        let hdr = [packet[0], packet[1], packet[2], packet[3]];
                        let sz = u32::from_be_bytes(hdr) as usize;
                        if sz > PACKET_MAX_LEN - PACKET_HEADER_LEN {
                            self.log(
                                LogLevel::Error,
                                "Payload size is too long: dropping connection",
                            );
                            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                            guard.state = States::Dead;
                            return false;
                        }
                        payload_size = Some(sz);
                        if received == PACKET_HEADER_LEN + sz {
                            break;
                        }
                    } else if let Some(sz) = payload_size {
                        if received == PACKET_HEADER_LEN + sz {
                            break;
                        }
                    }
                }
                Err(_) => {
                    self.log(
                        LogLevel::Error,
                        "The connection to the Chromecast died (receiving).",
                    );
                    let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    self.set_state_locked(&mut guard, States::Dead);
                    return false;
                }
            }
        }

        let sz = payload_size.unwrap_or(0);
        let Ok(msg) = CastMessage::parse_from_bytes(&packet[PACKET_HEADER_LEN..PACKET_HEADER_LEN + sz])
        else {
            self.log(LogLevel::Warn, "Failed to parse CastMessage protobuf");
            return false;
        };
        self.process_message(&msg)
    }

    /// Processes queued control messages (mirrors the `m_msgQueue` drain in `mainLoop`).
    pub fn drain_message_queue(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        while let Some(msg) = guard.msg_queue.pop_front() {
            match msg {
                QueueableMessages::Stop => self.do_stop_locked(&mut guard),
            }
        }
    }

    /// Runs a single iteration of `mainLoop()` (`handleMessages` + queue drain).
    pub fn step_main_loop(&self) -> bool {
        if self.is_killed() {
            return false;
        }
        if !self.handle_messages() {
            return false;
        }
        self.drain_message_queue();
        true
    }

    /// Sends the initial authentication message and runs the loop until killed or connection closes.
    pub fn run_main_loop(&self) {
        {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(comm) = guard.communication.as_mut() {
                comm.msg_auth();
            }
        }
        while self.step_main_loop() {}
    }

    /// Mirrors `intf_sys_t::doStop()`.
    fn do_stop_locked(&self, guard: &mut ControllerInner<C>) {
        if !guard.state.is_playing() {
            return;
        }
        if guard.media_session_id == 0 {
            guard.request_stop = true;
        } else {
            let app_id = guard.app_transport_id.clone();
            let sid = guard.media_session_id;
            if let Some(comm) = guard.communication.as_mut() {
                guard.last_request_id = comm.msg_player_stop(&app_id, sid);
            }
            self.set_state_locked(guard, States::Stopping);
        }
    }

    /// Mirrors `intf_sys_t::requestPlayerStop()`.
    pub fn request_player_stop(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.msg_queue.clear();
        guard.retry_on_fail = false;
        guard.request_load = false;

        if self.is_killed() {
            if !guard.state.is_playing() {
                return;
            }
            guard.msg_queue.push_back(QueueableMessages::Stop);
        } else {
            self.do_stop_locked(&mut guard);
        }
    }

    /// Mirrors `intf_sys_t::state() const`.
    pub fn state(&self) -> States {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.state
    }

    /// Mirrors `intf_sys_t::timeCCToVLC(double time)`.
    pub fn time_cc_to_vlc(time_sec: f64) -> VlcTick {
        if !time_sec.is_finite() {
            return VLC_TICK_INVALID;
        }
        (time_sec * CLOCK_FREQ as f64).round() as VlcTick
    }

    /// Mirrors `intf_sys_t::timeVLCToCC(vlc_tick_t time)`.
    pub fn time_vlc_to_cc(time: VlcTick) -> String {
        format!("{:.6}", time as f64 / CLOCK_FREQ as f64)
    }

    /// Mirrors `intf_sys_t::setOnInputEventCb`.
    pub fn set_on_input_event_cb(&self, cb: Option<InputEventCallback>) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.on_input_event = cb;
    }

    /// Mirrors `intf_sys_t::setDemuxEnabled`.
    pub fn set_demux_enabled<F: ChromecastCommFactory<C>>(
        &self,
        enabled: bool,
        on_paused_changed: Option<PausedChangedCallback>,
        factory: Option<&mut F>,
    ) {
        let need_reinit = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.on_paused_changed = on_paused_changed;
            enabled && guard.state == States::Dead && !self.is_killed()
        };
        if need_reinit {
            if let Some(fac) = factory {
                let _ = self.reinit(fac);
            }
        }
    }

    /// Mirrors `intf_sys_t::setPauseState(bool paused)`.
    pub fn set_pause_state(&self, paused: bool) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.media_session_id == 0 || paused == guard.paused || guard.communication.is_none() {
            return;
        }
        guard.paused = paused;
        self.log(
            LogLevel::Info,
            &format!("{} state", if paused { "paused" } else { "playing" }),
        );
        let app_id = guard.app_transport_id.clone();
        let sid = guard.media_session_id;
        let current_state = guard.state;
        if let Some(comm) = guard.communication.as_mut() {
            if !paused {
                guard.last_request_id = comm.msg_player_play(&app_id, sid);
            } else if current_state != States::Paused {
                guard.last_request_id = comm.msg_player_pause(&app_id, sid);
            }
        }
    }

    pub fn get_http_stream_port(&self) -> u16 {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.httpd.port
    }

    pub fn get_http_stream_path(&self) -> String {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        format!("{}/stream", guard.httpd.root)
    }

    pub fn get_http_art_root(&self) -> String {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        format!("{}/art", guard.httpd.root)
    }

    pub fn get_device_name(&self) -> String {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.device_name.clone()
    }

    pub fn is_finished_playing(&self) -> bool {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        Self::is_finished_playing_locked(&guard)
    }

    pub fn set_meta(&self, meta: Option<VlcMeta>) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.meta = meta;
    }

    pub fn set_input_length(&self, length: VlcTick) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.input_length = length;
    }

    /// Mirrors `intf_sys_t::getPlaybackTimestamp()`.
    pub fn get_playback_timestamp(&self) -> VlcTick {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        match guard.state {
            States::Buffering | States::Paused => {
                if !guard.played_once {
                    return VLC_TICK_INVALID;
                }
                let now = self.clock.tick_now();
                guard.cc_time + now - guard.cc_time_date
            }
            States::Playing => {
                let now = self.clock.tick_now();
                if guard.last_request_id == 0
                    && now - guard.cc_time_last_request_date > PLAYBACK_STATUS_POLL_INTERVAL
                {
                    guard.cc_time_last_request_date = now;
                    let app_id = guard.app_transport_id.clone();
                    if let Some(comm) = guard.communication.as_mut() {
                        guard.last_request_id = comm.msg_player_get_status(&app_id);
                    }
                }
                guard.cc_time + now - guard.cc_time_date
            }
            _ => VLC_TICK_INVALID,
        }
    }

    /// Mirrors `intf_sys_t::setState(States state)` (must be called with `inner` lock held).
    fn set_state_locked(&self, guard: &mut ControllerInner<C>, state: States) {
        if guard.state == state {
            return;
        }
        self.log(
            LogLevel::Debug,
            &format!(
                "Switching from state {} to {}",
                guard.state.as_str(),
                state.as_str()
            ),
        );
        guard.state = state;

        match guard.state {
            States::Connected | States::Ready => {
                self.try_load_locked(guard);
            }
            States::Paused => {
                if guard.played_once {
                    if let Some(cb) = guard.on_paused_changed.as_mut() {
                        cb(true);
                    }
                }
                guard.paused_once = true;
            }
            States::Playing => {
                if guard.played_once && guard.paused_once {
                    if let Some(cb) = guard.on_paused_changed.as_mut() {
                        cb(false);
                    }
                }
                guard.played_once = true;
            }
            _ => {}
        }

        self.state_changed_cond.notify_one();
        self.pace_cond.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque as StdVecDeque;
    use std::io::Cursor;
    use std::sync::atomic::AtomicI64;

    struct FakeClock {
        now: AtomicI64,
    }

    impl FakeClock {
        fn new(initial: VlcTick) -> Self {
            Self {
                now: AtomicI64::new(initial),
            }
        }

        fn advance(&self, delta: VlcTick) {
            self.now.fetch_add(delta, Ordering::SeqCst);
        }
    }

    impl ClockSource for FakeClock {
        fn tick_now(&self) -> VlcTick {
            self.now.load(Ordering::SeqCst)
        }
    }

    #[derive(Default)]
    struct FakeHttpd {
        bound: Vec<String>,
        files: Vec<(u64, String)>,
        next_file_id: u64,
    }

    impl HttpdService for FakeHttpd {
        fn bind_url(&mut self, path: &str) -> Result<(), String> {
            self.bound.push(path.to_string());
            Ok(())
        }

        fn register_file(&mut self, path: &str, _content_type: &str) -> Result<u64, String> {
            self.next_file_id += 1;
            self.files.push((self.next_file_id, path.to_string()));
            Ok(self.next_file_id)
        }

        fn unregister_file(&mut self, file_id: u64) {
            self.files.retain(|(id, _)| *id != file_id);
        }

        fn unbind_url(&mut self, path: &str) {
            self.bound.retain(|p| p != path);
        }
    }

    #[derive(Default)]
    struct FakeComm {
        sent: Vec<String>,
        next_id: u32,
        rx_chunks: StdVecDeque<Result<Vec<u8>, ReceiveOutcome>>,
    }

    impl FakeComm {
        fn next_req(&mut self) -> u32 {
            self.next_id += 1;
            self.next_id
        }

        fn push_frame(&mut self, msg: &CastMessage) {
            self.rx_chunks.push_back(Ok(msg.encode_framed()));
        }
    }

    impl ChromecastComm for FakeComm {
        fn server_base_url(&self) -> String {
            "http://192.168.1.50:8010".to_string()
        }

        fn msg_auth(&mut self) -> u32 {
            self.sent.push("AUTH".to_string());
            1
        }

        fn msg_ping(&mut self) -> u32 {
            self.sent.push("PING".to_string());
            1
        }

        fn msg_pong(&mut self) -> u32 {
            self.sent.push("PONG".to_string());
            1
        }

        fn msg_connect(&mut self, destination_id: &str) -> u32 {
            self.sent.push(format!("CONNECT:{destination_id}"));
            1
        }

        fn msg_receiver_launch_app(&mut self) -> u32 {
            self.sent.push("LAUNCH".to_string());
            self.next_req()
        }

        fn msg_receiver_get_status(&mut self) -> u32 {
            self.sent.push("RECEIVER_STATUS".to_string());
            self.next_req()
        }

        fn msg_receiver_close(&mut self, destination_id: &str) -> u32 {
            self.sent.push(format!("CLOSE:{destination_id}"));
            1
        }

        fn msg_player_load(
            &mut self,
            destination_id: &str,
            mime: &str,
            _meta: Option<&VlcMeta>,
            _input_length: VlcTick,
        ) -> u32 {
            self.sent.push(format!("LOAD:{destination_id}:{mime}"));
            self.next_req()
        }

        fn msg_player_play(&mut self, destination_id: &str, media_session_id: i64) -> u32 {
            self.sent
                .push(format!("PLAY:{destination_id}:{media_session_id}"));
            self.next_req()
        }

        fn msg_player_stop(&mut self, destination_id: &str, media_session_id: i64) -> u32 {
            self.sent
                .push(format!("STOP:{destination_id}:{media_session_id}"));
            self.next_req()
        }

        fn msg_player_pause(&mut self, destination_id: &str, media_session_id: i64) -> u32 {
            self.sent
                .push(format!("PAUSE:{destination_id}:{media_session_id}"));
            self.next_req()
        }

        fn msg_player_get_status(&mut self, destination_id: &str) -> u32 {
            self.sent.push(format!("PLAYER_STATUS:{destination_id}"));
            self.next_req()
        }

        fn receive(&mut self, buf: &mut [u8], _timeout_ms: i64) -> Result<ReceiveOutcome, VlcError> {
            match self.rx_chunks.pop_front() {
                Some(Ok(mut chunk)) => {
                    let take = buf.len().min(chunk.len());
                    buf[..take].copy_from_slice(&chunk[..take]);
                    if take < chunk.len() {
                        chunk.drain(..take);
                        self.rx_chunks.push_front(Ok(chunk));
                    }
                    Ok(ReceiveOutcome::Bytes(take))
                }
                Some(Err(outcome)) => Ok(outcome),
                None => Ok(ReceiveOutcome::Timeout),
            }
        }
    }

    struct FakeFactory;

    impl ChromecastCommFactory<FakeComm> for FakeFactory {
        fn create(
            &mut self,
            _stream_path: &str,
            _stream_port: u16,
            _device_addr: &str,
            _device_port: u16,
        ) -> Result<FakeComm, VlcError> {
            Ok(FakeComm::default())
        }
    }

    struct FakeArtworkOpener {
        payload: Vec<u8>,
    }

    impl ArtworkStreamOpener for FakeArtworkOpener {
        fn open(&mut self, _url: &str) -> Result<(u64, Box<dyn std::io::Read + Send>), VlcError> {
            Ok((
                self.payload.len() as u64,
                Box::new(Cursor::new(self.payload.clone())),
            ))
        }
    }

    #[test]
    fn test_time_conversions_and_state_predicates() {
        assert_eq!(IntfSys::<FakeComm>::time_cc_to_vlc(1.5), 1_500_000);
        assert_eq!(
            IntfSys::<FakeComm>::time_cc_to_vlc(f64::NAN),
            VLC_TICK_INVALID
        );
        assert_eq!(IntfSys::<FakeComm>::time_vlc_to_cc(2_500_000), "2.500000");

        assert_eq!(States::Authenticating.as_str(), "Authenticating");
        assert_eq!(States::TakenOver.as_str(), "TakenOver");
        assert!(States::LoadFailed.is_error());
        assert!(States::Dead.is_error());
        assert!(!States::Ready.is_error());
        assert!(States::Playing.is_playing());
        assert!(!States::Stopped.is_playing());
        assert!(States::Ready.is_ready());
        assert!(!States::Connecting.is_ready());
        assert_eq!(PaceResult::OkEnded.to_code(), CC_PACE_OK_ENDED);
    }

    #[test]
    fn test_json_reader_and_protobuf_roundtrip() {
        let raw = r#"{"type":"RECEIVER_STATUS","status":{"applications":[{"appId":"CC1AD845","transportId":"session-42"}]}}"#;
        let mut reader = ChromecastCtrlJson::new(raw);
        let parsed = parse_json_from_reader(&mut reader).expect("valid json");
        assert!(reader.errors().is_empty());
        assert_eq!(parsed.get_str_view("type"), "RECEIVER_STATUS");

        let msg = CastMessage::new_string(NAMESPACE_RECEIVER, "sender-0", "receiver-0", raw);
        let framed = msg.encode_framed();
        let len = u32::from_be_bytes([framed[0], framed[1], framed[2], framed[3]]) as usize;
        assert_eq!(len + PACKET_HEADER_LEN, framed.len());
        let decoded = CastMessage::parse_from_bytes(&framed[PACKET_HEADER_LEN..]).unwrap();
        assert_eq!(decoded, msg);

        let auth = DeviceAuthMessage {
            challenge: None,
            response: Some(vec![1, 2, 3, 4]),
            error_type: None,
        };
        let auth_decoded = DeviceAuthMessage::parse_from_bytes(&auth.encode()).unwrap();
        assert_eq!(auth_decoded, auth);
    }

    #[test]
    fn test_cast_state_machine_auth_launch_play_and_timestamp() {
        let clock = Arc::new(FakeClock::new(1_000_000));
        let mut httpd = FakeHttpd::default();
        let mut comm = FakeComm::default();

        let auth_bin = DeviceAuthMessage {
            challenge: None,
            response: Some(vec![0xAA, 0xBB]),
            error_type: None,
        }
        .encode();
        comm.push_frame(&CastMessage::new_binary(
            NAMESPACE_DEVICEAUTH,
            "receiver-0",
            "sender-0",
            auth_bin,
        ));
        comm.push_frame(&CastMessage::new_string(
            NAMESPACE_RECEIVER,
            "receiver-0",
            "sender-0",
            r#"{"type":"RECEIVER_STATUS","status":{"applications":[]}}"#,
        ));
        comm.push_frame(&CastMessage::new_string(
            NAMESPACE_RECEIVER,
            "receiver-0",
            "sender-0",
            r#"{"type":"RECEIVER_STATUS","status":{"applications":[{"appId":"CC1AD845","transportId":"app-1"}]}}"#,
        ));

        let ctrl = IntfSys::new(
            "192.168.1.99",
            CHROMECAST_CONTROL_PORT,
            Some("Living Room".to_string()),
            HTTP_PORT,
            comm,
            &mut httpd,
            clock.clone(),
            Box::new(NullLogger),
        )
        .unwrap();

        assert_eq!(ctrl.state(), States::Authenticating);
        assert!(ctrl.handle_messages());
        assert_eq!(ctrl.state(), States::Connecting);

        assert!(ctrl.handle_messages());
        assert_eq!(ctrl.state(), States::Connected);

        ctrl.set_has_input::<FakeFactory>("video/mp4", None, Some(&mut httpd));
        assert_eq!(ctrl.state(), States::Launching);

        assert!(ctrl.handle_messages());
        assert_eq!(ctrl.state(), States::Loading);

        // Simulate MEDIA_STATUS PLAYING at currentTime = 12.5s for requestId = 3.
        let play_status = CastMessage::new_string(
            NAMESPACE_MEDIA,
            "app-1",
            "sender-0",
            r#"{"type":"MEDIA_STATUS","requestId":3,"status":[{"mediaSessionId":77,"playerState":"PLAYING","currentTime":12.5}]}"#,
        );
        assert!(ctrl.process_message(&play_status));
        assert_eq!(ctrl.state(), States::Playing);

        clock.advance(vlc_tick_from_ms(250));
        assert_eq!(ctrl.get_playback_timestamp(), 12_750_000);

        // Simulate FINISHED -> CC_PACE_OK_ENDED.
        let finished = CastMessage::new_string(
            NAMESPACE_MEDIA,
            "app-1",
            "sender-0",
            r#"{"type":"MEDIA_STATUS","requestId":0,"status":[{"mediaSessionId":77,"playerState":"IDLE","idleReason":"FINISHED"}]}"#,
        );
        assert!(ctrl.process_message(&finished));
        assert_eq!(ctrl.state(), States::Ready);
        assert_eq!(
            ctrl.pace_with_timeout(Duration::from_millis(1)),
            PaceResult::OkEnded
        );

        ctrl.teardown(&mut httpd);
        assert!(httpd.bound.is_empty());
    }

    #[test]
    fn test_artwork_hosting_and_ping_timeout_to_dead() {
        let clock = Arc::new(FakeClock::new(VLC_TICK_0));
        let mut httpd = FakeHttpd::default();
        let comm = FakeComm::default();

        let ctrl = IntfSys::new(
            "192.168.1.99",
            CHROMECAST_CONTROL_PORT,
            None,
            HTTP_PORT,
            comm,
            &mut httpd,
            clock,
            Box::new(NullLogger),
        )
        .unwrap();

        let mut meta = VlcMeta::new();
        meta.set(VLC_META_ARTWORK_URL, "file:///tmp/cover.jpg");
        ctrl.set_meta(Some(meta));
        ctrl.set_has_input::<FakeFactory>("audio/mpeg", None, Some(&mut httpd));
        assert_eq!(httpd.files.len(), 1);

        let mut opener = FakeArtworkOpener {
            payload: vec![10, 20, 30, 40],
        };
        let bytes = ctrl.httpd_file_fill(&mut opener).unwrap();
        assert_eq!(bytes, vec![10, 20, 30, 40]);

        // First timeout consumes PING_WAIT_RETRIES (1 -> 0) and sends PING; second marks Dead.
        assert!(ctrl.handle_messages());
        assert_eq!(ctrl.state(), States::Authenticating);
        assert!(!ctrl.handle_messages());
        assert_eq!(ctrl.state(), States::Dead);

        let mut factory = FakeFactory;
        assert!(ctrl.reinit(&mut factory));
        assert_eq!(ctrl.state(), States::Authenticating);

        ctrl.teardown(&mut httpd);
    }
}
