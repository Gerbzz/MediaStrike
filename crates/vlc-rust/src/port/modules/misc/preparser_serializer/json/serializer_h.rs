// SPDX-License-Identifier: LGPL-2.1-or-later
//! Pure-Rust port of `videolan/vlc` `modules/misc/preparser_serializer/json/serializer.h`.
//!
//! Copyright © 2025 Videolabs, VideoLAN and VLC authors
//! Upstream author: Gabriel Lafond Thenaille <gabriel@videolabs.io>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).
//!
//! Declares the buffered serializer/deserializer state (`SerdesSys`),
//! buffer I/O helpers (`serdes_buf_*`), and JSON message codec entry points
//! (`to_json_vlc_preparser_msg` / `from_json_vlc_preparser_msg`) for VLC's
//! preparser IPC protocol.

use std::fmt::{self, Write as _};

use crate::prelude::*;

/// Default buffer capacity used by the upstream JSON serdes module (`1 << 18` = 256 KiB).
pub const SERDES_BUFFER_SIZE: usize = 1 << 18;

/// Stream segment type flags matching `VLC_PREPARSER_MSG_SERDES_TYPE_*` in `vlc_preparser_ipc.h`.
pub const VLC_PREPARSER_MSG_SERDES_TYPE_DATA: i32 = 0x1;
pub const VLC_PREPARSER_MSG_SERDES_TYPE_ATTACHMENT: i32 = 0x2;
pub const VLC_PREPARSER_MSG_SERDES_TYPE_END_DATA: i32 = 0x4;
pub const VLC_PREPARSER_MSG_SERDES_TYPE_END_ATTACHMENT: i32 = 0x8;

/// Preparser IPC request kind (`enum vlc_preparser_msg_req_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPreparserMsgReqType {
    #[default]
    Parse = 0,
    Thumbnail = 1,
    ThumbnailToFiles = 2,
}

impl VlcPreparserMsgReqType {
    /// Converts a string tag into a `VlcPreparserMsgReqType`.
    pub fn from_tag(tag: &str) -> Option<Self> {
        match tag {
            "parse" => Some(Self::Parse),
            "thumbnail" => Some(Self::Thumbnail),
            "thumbnail_to_files" => Some(Self::ThumbnailToFiles),
            _ => None,
        }
    }

    /// Returns the canonical JSON string tag for this request type.
    pub const fn as_tag(self) -> &'static str {
        match self {
            Self::Parse => "parse",
            Self::Thumbnail => "thumbnail",
            Self::ThumbnailToFiles => "thumbnail_to_files",
        }
    }
}

/// Top-level preparser message direction (`VLC_PREPARSER_MSG_TYPE_REQ` / `RES`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPreparserMsgType {
    #[default]
    Req = 0,
    Res = 1,
}

impl VlcPreparserMsgType {
    /// Converts a string tag into a `VlcPreparserMsgType`.
    pub fn from_tag(tag: &str) -> Option<Self> {
        match tag {
            "req" => Some(Self::Req),
            "res" => Some(Self::Res),
            _ => None,
        }
    }

    /// Returns the canonical JSON string tag for this message type.
    pub const fn as_tag(self) -> &'static str {
        match self {
            Self::Req => "req",
            Self::Res => "res",
        }
    }
}

/// Preparser IPC request payload (`struct vlc_preparser_msg_req`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcPreparserMsgReq {
    pub req_type: VlcPreparserMsgReqType,
    pub options: i32,
    pub seek_pos: VlcTick,
    pub hw_dec: bool,
    pub outputs_path: Vec<String>,
    pub uri: Option<String>,
}

/// Preparser IPC response payload (`struct vlc_preparser_msg_res`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcPreparserMsgRes {
    pub req_type: VlcPreparserMsgReqType,
    pub status: i32,
    pub result: Vec<bool>,
    pub attachments: Vec<Vec<u8>>,
}

/// Preparser IPC message (`struct vlc_preparser_msg`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcPreparserMsgPayload {
    Req(VlcPreparserMsgReq),
    Res(VlcPreparserMsgRes),
}

impl Default for VlcPreparserMsgPayload {
    fn default() -> Self {
        Self::Req(VlcPreparserMsgReq::default())
    }
}

/// Complete preparser message mirroring `struct vlc_preparser_msg`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcPreparserMsg {
    pub msg_type: VlcPreparserMsgType,
    pub req_type: VlcPreparserMsgReqType,
    pub payload: VlcPreparserMsgPayload,
}

impl VlcPreparserMsg {
    /// Initializes a new request message (`vlc_preparser_msg_Init` for `REQ`).
    pub fn new_req(req_type: VlcPreparserMsgReqType) -> Self {
        Self {
            msg_type: VlcPreparserMsgType::Req,
            req_type,
            payload: VlcPreparserMsgPayload::Req(VlcPreparserMsgReq {
                req_type,
                ..VlcPreparserMsgReq::default()
            }),
        }
    }

    /// Initializes a new response message (`vlc_preparser_msg_Init` for `RES`).
    pub fn new_res(req_type: VlcPreparserMsgReqType) -> Self {
        Self {
            msg_type: VlcPreparserMsgType::Res,
            req_type,
            payload: VlcPreparserMsgPayload::Res(VlcPreparserMsgRes {
                req_type,
                ..VlcPreparserMsgRes::default()
            }),
        }
    }
}

/// JSON value node mirroring `enum json_type` / `struct json_value` (`modules/demux/json/json.h`).
#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    Null,
    Boolean(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(JsonObject),
}

/// JSON object member mirroring `struct json_member`.
#[derive(Debug, Clone, PartialEq)]
pub struct JsonMember {
    pub name: String,
    pub value: JsonValue,
}

/// JSON object mirroring `struct json_object`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct JsonObject {
    pub members: Vec<JsonMember>,
}

impl JsonObject {
    /// Creates an empty `JsonObject`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or replaces a member by name.
    pub fn insert(&mut self, name: impl Into<String>, value: JsonValue) {
        let name = name.into();
        if let Some(existing) = self.members.iter_mut().find(|m| m.name == name) {
            existing.value = value;
        } else {
            self.members.push(JsonMember { name, value });
        }
    }

    /// Looks up a member value (`json_get`).
    pub fn get(&self, name: &str) -> Option<&JsonValue> {
        self.members
            .iter()
            .find(|m| m.name == name)
            .map(|m| &m.value)
    }

    /// Looks up a string member (`json_get_str`).
    pub fn get_str(&self, name: &str) -> Option<&str> {
        match self.get(name) {
            Some(JsonValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Looks up a numeric member (`json_get_num`).
    pub fn get_num(&self, name: &str) -> Option<f64> {
        match self.get(name) {
            Some(JsonValue::Number(n)) => Some(*n),
            _ => None,
        }
    }

    /// Looks up a boolean member.
    pub fn get_bool(&self, name: &str) -> Option<bool> {
        match self.get(name) {
            Some(JsonValue::Boolean(b)) => Some(*b),
            _ => None,
        }
    }

    /// Looks up an array member (`json_get_array`).
    pub fn get_array(&self, name: &str) -> Option<&[JsonValue]> {
        match self.get(name) {
            Some(JsonValue::Array(arr)) => Some(arr.as_slice()),
            _ => None,
        }
    }

    /// Looks up a nested object member (`json_get_object`).
    pub fn get_object(&self, name: &str) -> Option<&JsonObject> {
        match self.get(name) {
            Some(JsonValue::Object(obj)) => Some(obj),
            _ => None,
        }
    }
}

/// Transport callbacks mirroring `struct vlc_preparser_msg_serdes_cbs`.
pub trait SerdesIoCallbacks {
    /// Writes bytes from `data` to the underlying transport, returning the byte count written.
    fn write(&mut self, data: &[u8]) -> VlcResult<usize>;

    /// Reads bytes into `buf` from the underlying transport, returning `0` on EOF.
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
}

/// JSON serializer/deserializer runtime state mirroring `struct serdes_sys`.
#[derive(Debug, Clone)]
pub struct SerdesSys {
    /// Whether binary attachment payloads are appended after a NUL byte (`bin_data`).
    pub bin_data: bool,
    /// Current stream segment state (`VLC_PREPARSER_MSG_SERDES_TYPE_*`).
    pub current_type: i32,
    /// First sticky error captured during serialization/deserialization (`None` == `VLC_SUCCESS`).
    pub error: Option<VlcError>,
    /// Accumulated binary attachment payload (`attach_data`).
    pub attach_data: Vec<u8>,
    /// Maximum capacity of the staging I/O buffer (`cap`).
    pub cap: usize,
    /// Staging I/O buffer (`buffer` + `size`, where `buffer.len() == size`).
    pub buffer: Vec<u8>,
}

impl Default for SerdesSys {
    fn default() -> Self {
        Self::new(SERDES_BUFFER_SIZE, false)
    }
}

impl SerdesSys {
    /// Allocates a new `SerdesSys` with the specified buffer capacity and binary mode.
    pub fn new(cap: usize, bin_data: bool) -> Self {
        Self {
            bin_data,
            current_type: VLC_PREPARSER_MSG_SERDES_TYPE_DATA,
            error: None,
            attach_data: Vec::new(),
            cap,
            buffer: Vec::with_capacity(cap),
        }
    }

    /// Returns the number of bytes currently staged in `buffer` (`sys->size`).
    pub fn size(&self) -> usize {
        self.buffer.len()
    }

    /// Records `err` only if no prior error has been set (`serdes_set_error` macro semantics).
    pub fn set_error(&mut self, err: VlcError) {
        if self.error.is_none() {
            self.error = Some(err);
        }
    }

    /// Clears the sticky error and resets staging buffers for a new message.
    pub fn reset_for_message(&mut self) {
        self.current_type = VLC_PREPARSER_MSG_SERDES_TYPE_DATA;
        self.error = None;
        self.attach_data.clear();
        self.buffer.clear();
    }

    /// Drains one flush chunk from `self.buffer` via `cbs.write`.
    fn flush_once(&mut self, cbs: &mut dyn SerdesIoCallbacks) -> VlcResult<()> {
        if self.buffer.is_empty() {
            return Ok(());
        }
        match cbs.write(&self.buffer) {
            Ok(0) => Err(VlcError::Io(
                "serdes write callback made no progress (returned 0 bytes)".to_string(),
            )),
            Ok(written) => {
                let n = written.min(self.buffer.len());
                self.buffer.drain(..n);
                Ok(())
            }
            Err(err) => {
                self.set_error(err.clone());
                Err(err)
            }
        }
    }
}

/// Writes `data` through `sys`'s staging buffer, flushing via `cbs` when full.
///
/// Mirrors `serdes_buf_write(struct serdes_sys *sys, const void *_data, size_t size)`.
pub fn serdes_buf_write(
    sys: &mut SerdesSys,
    cbs: &mut dyn SerdesIoCallbacks,
    mut data: &[u8],
) -> VlcResult<()> {
    if data.is_empty() {
        return Ok(());
    }
    if sys.cap == 0 {
        let err = VlcError::InvalidArg("serdes buffer capacity must be non-zero".to_string());
        sys.set_error(err.clone());
        return Err(err);
    }

    while !data.is_empty() {
        let left = sys.cap.saturating_sub(sys.buffer.len());
        if data.len() <= left {
            sys.buffer.extend_from_slice(data);
            return Ok(());
        }
        if left > 0 {
            sys.buffer.extend_from_slice(&data[..left]);
            data = &data[left..];
        }
        if let Err(err) = sys.flush_once(cbs) {
            sys.set_error(err.clone());
            return Err(err);
        }
    }
    Ok(())
}

/// Writes a UTF-8 string slice through `sys`'s staging buffer.
///
/// Mirrors `serdes_buf_puts(struct serdes_sys *sys, const char *data)`.
pub fn serdes_buf_puts(
    sys: &mut SerdesSys,
    cbs: &mut dyn SerdesIoCallbacks,
    data: &str,
) -> VlcResult<()> {
    serdes_buf_write(sys, cbs, data.as_bytes())
}

/// Writes a single byte through `sys`'s staging buffer.
///
/// Mirrors `serdes_buf_putc(struct serdes_sys *sys, char c)`.
pub fn serdes_buf_putc(
    sys: &mut SerdesSys,
    cbs: &mut dyn SerdesIoCallbacks,
    c: u8,
) -> VlcResult<()> {
    if sys.cap == 0 {
        let err = VlcError::InvalidArg("serdes buffer capacity must be non-zero".to_string());
        sys.set_error(err.clone());
        return Err(err);
    }
    while sys.buffer.len() >= sys.cap {
        if let Err(err) = sys.flush_once(cbs) {
            sys.set_error(err.clone());
            return Err(err);
        }
    }
    sys.buffer.push(c);
    Ok(())
}

/// Formats `args` into `sys`'s staging buffer, flushing through `cbs` as needed.
///
/// Mirrors `serdes_buf_printf(struct serdes_sys *sys, const char *fmt, ...)`.
pub fn serdes_buf_printf(
    sys: &mut SerdesSys,
    cbs: &mut dyn SerdesIoCallbacks,
    args: fmt::Arguments<'_>,
) -> VlcResult<()> {
    let mut formatted = String::new();
    if fmt::write(&mut formatted, args).is_err() {
        let err = VlcError::Generic("failed to format serdes output".to_string());
        sys.set_error(err.clone());
        return Err(err);
    }
    serdes_buf_write(sys, cbs, formatted.as_bytes())
}

/// Flushes all staged bytes in `sys.buffer` via `cbs.write`.
///
/// Mirrors `serdes_buf_flush(struct serdes_sys *sys)`.
pub fn serdes_buf_flush(
    sys: &mut SerdesSys,
    cbs: &mut dyn SerdesIoCallbacks,
) -> VlcResult<()> {
    while !sys.buffer.is_empty() {
        if let Err(err) = sys.flush_once(cbs) {
            sys.set_error(err.clone());
            return Err(err);
        }
    }
    Ok(())
}

/// Reads up to `out.len()` bytes from `sys.buffer` and `cbs.read`.
///
/// When `eod` is `true`, reading stops as soon as a NUL (`'\0'`) message boundary is
/// encountered, consumes that NUL delimiter, preserves trailing bytes in `sys.buffer`,
/// and sets `sys.current_type = VLC_PREPARSER_MSG_SERDES_TYPE_END_DATA`.
///
/// Mirrors `serdes_buf_read(struct serdes_sys *sys, void *_data, size_t size, bool eod)`.
pub fn serdes_buf_read(
    sys: &mut SerdesSys,
    cbs: &mut dyn SerdesIoCallbacks,
    out: &mut [u8],
    eod: bool,
) -> VlcResult<usize> {
    if out.is_empty() {
        return Ok(0);
    }

    if eod {
        let mut written = 0usize;
        let read_cap = sys.cap.max(1);
        let mut scratch = vec![0u8; read_cap];

        loop {
            let avail = out.len() - written;
            if let Some(zero_idx) = sys.buffer.iter().position(|&b| b == 0) {
                if zero_idx <= avail {
                    sys.current_type = VLC_PREPARSER_MSG_SERDES_TYPE_END_DATA;
                    if zero_idx > 0 {
                        out[written..written + zero_idx].copy_from_slice(&sys.buffer[..zero_idx]);
                        written += zero_idx;
                    }
                    sys.buffer.drain(..=zero_idx);
                    return Ok(written);
                } else {
                    out[written..written + avail].copy_from_slice(&sys.buffer[..avail]);
                    sys.buffer.drain(..avail);
                    return Ok(written + avail);
                }
            }

            if sys.buffer.len() >= avail {
                out[written..written + avail].copy_from_slice(&sys.buffer[..avail]);
                sys.buffer.drain(..avail);
                return Ok(written + avail);
            } else if !sys.buffer.is_empty() {
                let n = sys.buffer.len();
                out[written..written + n].copy_from_slice(&sys.buffer);
                written += n;
                sys.buffer.clear();
            }

            match cbs.read(&mut scratch) {
                Ok(0) => return Ok(written),
                Ok(n) => sys.buffer.extend_from_slice(&scratch[..n]),
                Err(err) => {
                    sys.set_error(err.clone());
                    return Err(err);
                }
            }
        }
    } else {
        let mut written = 0usize;
        if !sys.buffer.is_empty() {
            let take = sys.buffer.len().min(out.len());
            out[..take].copy_from_slice(&sys.buffer[..take]);
            sys.buffer.drain(..take);
            written += take;
            if !sys.buffer.is_empty() || written == out.len() {
                return Ok(written);
            }
        }

        while written < out.len() {
            match cbs.read(&mut out[written..]) {
                Ok(0) => break,
                Ok(n) => written += n,
                Err(err) => {
                    sys.set_error(err.clone());
                    return Err(err);
                }
            }
        }
        Ok(written)
    }
}

/// Appends a JSON-escaped string literal (including surrounding quotes) into `out`.
fn push_json_escaped_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Serializes `msg` as JSON into `sys`'s staging buffer (and `sys.attach_data` if
/// `sys.bin_data` is enabled for response attachments).
///
/// Mirrors `toJSON_vlc_preparser_msg(struct serdes_sys *sys, const struct vlc_preparser_msg *msg)`.
pub fn to_json_vlc_preparser_msg(
    sys: &mut SerdesSys,
    cbs: &mut dyn SerdesIoCallbacks,
    msg: &VlcPreparserMsg,
) {
    let mut json = String::with_capacity(128);
    json.push('{');
    let _ = write!(
        json,
        "\"msg_type\":\"{}\",\"req_type\":\"{}\"",
        msg.msg_type.as_tag(),
        msg.req_type.as_tag()
    );

    match &msg.payload {
        VlcPreparserMsgPayload::Req(req) => {
            let _ = write!(json, ",\"options\":{}", req.options);
            let _ = write!(json, ",\"seek_pos\":{}", req.seek_pos);
            let _ = write!(json, ",\"hw_dec\":{}", req.hw_dec);
            if let Some(uri) = &req.uri {
                json.push_str(",\"uri\":");
                push_json_escaped_str(&mut json, uri);
            }
            if !req.outputs_path.is_empty() {
                json.push_str(",\"outputs_path\":[");
                for (i, path) in req.outputs_path.iter().enumerate() {
                    if i > 0 {
                        json.push(',');
                    }
                    push_json_escaped_str(&mut json, path);
                }
                json.push(']');
            }
        }
        VlcPreparserMsgPayload::Res(res) => {
            let _ = write!(json, ",\"status\":{}", res.status);
            if !res.result.is_empty() {
                json.push_str(",\"result\":[");
                for (i, ok) in res.result.iter().enumerate() {
                    if i > 0 {
                        json.push(',');
                    }
                    json.push_str(if *ok { "true" } else { "false" });
                }
                json.push(']');
            }
            if !res.attachments.is_empty() {
                json.push_str(",\"attachment_sizes\":[");
                for (i, att) in res.attachments.iter().enumerate() {
                    if i > 0 {
                        json.push(',');
                    }
                    let _ = write!(json, "{}", att.len());
                    if sys.bin_data {
                        sys.attach_data.extend_from_slice(att);
                    }
                }
                json.push(']');
            }
        }
    }

    json.push('}');
    if let Err(err) = serdes_buf_puts(sys, cbs, &json) {
        sys.set_error(err);
    }
}

/// Deserializes a `JsonObject` into `msg`, recording any error on `sys`.
///
/// Returns `false` on success and `true` on error, matching the C contract of
/// `bool fromJSON_vlc_preparser_msg(struct serdes_sys *sys, struct vlc_preparser_msg *msg, const struct json_object *obj)`.
pub fn from_json_vlc_preparser_msg(
    sys: &mut SerdesSys,
    msg: &mut VlcPreparserMsg,
    obj: &JsonObject,
) -> bool {
    let Some(msg_type_str) = obj.get_str("msg_type") else {
        sys.set_error(VlcError::InvalidArg("missing or invalid 'msg_type'".to_string()));
        return true;
    };
    let Some(msg_type) = VlcPreparserMsgType::from_tag(msg_type_str) else {
        sys.set_error(VlcError::InvalidArg(format!(
            "unknown 'msg_type': {msg_type_str}"
        )));
        return true;
    };

    let Some(req_type_str) = obj.get_str("req_type") else {
        sys.set_error(VlcError::InvalidArg("missing or invalid 'req_type'".to_string()));
        return true;
    };
    let Some(req_type) = VlcPreparserMsgReqType::from_tag(req_type_str) else {
        sys.set_error(VlcError::InvalidArg(format!(
            "unknown 'req_type': {req_type_str}"
        )));
        return true;
    };

    msg.msg_type = msg_type;
    msg.req_type = req_type;

    match msg_type {
        VlcPreparserMsgType::Req => {
            let options = obj.get_num("options").unwrap_or(0.0) as i32;
            let seek_pos = obj.get_num("seek_pos").unwrap_or(0.0) as VlcTick;
            let hw_dec = obj.get_bool("hw_dec").unwrap_or(false);
            let uri = obj.get_str("uri").map(str::to_string);
            let mut outputs_path = Vec::new();
            if let Some(arr) = obj.get_array("outputs_path") {
                for item in arr {
                    match item {
                        JsonValue::String(s) => outputs_path.push(s.clone()),
                        _ => {
                            sys.set_error(VlcError::InvalidArg(
                                "non-string entry in 'outputs_path'".to_string(),
                            ));
                            return true;
                        }
                    }
                }
            }
            msg.payload = VlcPreparserMsgPayload::Req(VlcPreparserMsgReq {
                req_type,
                options,
                seek_pos,
                hw_dec,
                outputs_path,
                uri,
            });
        }
        VlcPreparserMsgType::Res => {
            let status = obj.get_num("status").unwrap_or(0.0) as i32;
            let mut result = Vec::new();
            if let Some(arr) = obj.get_array("result") {
                for item in arr {
                    match item {
                        JsonValue::Boolean(b) => result.push(*b),
                        _ => {
                            sys.set_error(VlcError::InvalidArg(
                                "non-boolean entry in 'result'".to_string(),
                            ));
                            return true;
                        }
                    }
                }
            }
            msg.payload = VlcPreparserMsgPayload::Res(VlcPreparserMsgRes {
                req_type,
                status,
                result,
                attachments: Vec::new(),
            });
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MemTransport {
        written: Vec<u8>,
        read_src: Vec<u8>,
        read_pos: usize,
        max_chunk: usize,
    }

    impl MemTransport {
        fn new(read_src: Vec<u8>, max_chunk: usize) -> Self {
            Self {
                written: Vec::new(),
                read_src,
                read_pos: 0,
                max_chunk: max_chunk.max(1),
            }
        }
    }

    impl SerdesIoCallbacks for MemTransport {
        fn write(&mut self, data: &[u8]) -> VlcResult<usize> {
            let n = data.len().min(self.max_chunk);
            self.written.extend_from_slice(&data[..n]);
            Ok(n)
        }

        fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            let rem = self.read_src.len().saturating_sub(self.read_pos);
            let n = rem.min(buf.len()).min(self.max_chunk);
            if n > 0 {
                buf[..n].copy_from_slice(&self.read_src[self.read_pos..self.read_pos + n]);
                self.read_pos += n;
            }
            Ok(n)
        }
    }

    #[test]
    fn write_putc_printf_and_flush_chunked() {
        let mut sys = SerdesSys::new(8, false);
        let mut io = MemTransport::new(Vec::new(), 3);

        serdes_buf_puts(&mut sys, &mut io, "{\"k\":").unwrap();
        serdes_buf_printf(&mut sys, &mut io, format_args!("{}", 42)).unwrap();
        serdes_buf_putc(&mut sys, &mut io, b'}').unwrap();
        serdes_buf_putc(&mut sys, &mut io, b'\n').unwrap();
        serdes_buf_flush(&mut sys, &mut io).unwrap();

        assert_eq!(sys.size(), 0);
        assert_eq!(io.written, b"{\"k\":42}\n");
        assert!(sys.error.is_none());
    }

    #[test]
    fn read_eod_stops_at_nul_and_preserves_trailing_bytes() {
        let mut sys = SerdesSys::new(16, true);
        let mut io = MemTransport::new(b"{\"a\":1}\0BIN".to_vec(), 4);

        let mut out = [0u8; 32];
        let n = serdes_buf_read(&mut sys, &mut io, &mut out, true).unwrap();
        assert_eq!(&out[..n], b"{\"a\":1}");
        assert_eq!(sys.current_type, VLC_PREPARSER_MSG_SERDES_TYPE_END_DATA);

        let mut tail = [0u8; 8];
        let m = serdes_buf_read(&mut sys, &mut io, &mut tail, false).unwrap();
        assert_eq!(&tail[..m], b"BIN");
    }

    #[test]
    fn sticky_error_keeps_first_failure() {
        let mut sys = SerdesSys::new(16, false);
        sys.set_error(VlcError::NoMem);
        sys.set_error(VlcError::Timeout);
        assert_eq!(sys.error, Some(VlcError::NoMem));
    }

    #[test]
    fn json_roundtrip_req_and_res_object() {
        let mut sys = SerdesSys::new(256, true);
        let mut io = MemTransport::new(Vec::new(), 64);

        let mut req_msg = VlcPreparserMsg::new_req(VlcPreparserMsgReqType::Parse);
        if let VlcPreparserMsgPayload::Req(req) = &mut req_msg.payload {
            req.options = 7;
            req.uri = Some("file:///tmp/movie \"hd\".mkv".to_string());
        }
        to_json_vlc_preparser_msg(&mut sys, &mut io, &req_msg);
        serdes_buf_flush(&mut sys, &mut io).unwrap();

        let text = std::str::from_utf8(&io.written).unwrap();
        assert!(text.contains("\"msg_type\":\"req\""));
        assert!(text.contains("\"req_type\":\"parse\""));
        assert!(text.contains("\\\"hd\\\""));

        let mut obj = JsonObject::new();
        obj.insert("msg_type", JsonValue::String("res".to_string()));
        obj.insert(
            "req_type",
            JsonValue::String("thumbnail_to_files".to_string()),
        );
        obj.insert("status", JsonValue::Number(0.0));
        obj.insert(
            "result",
            JsonValue::Array(vec![JsonValue::Boolean(true), JsonValue::Boolean(false)]),
        );

        let mut decoded = VlcPreparserMsg::default();
        let failed = from_json_vlc_preparser_msg(&mut sys, &mut decoded, &obj);
        assert!(!failed);
        assert_eq!(decoded.msg_type, VlcPreparserMsgType::Res);
        assert_eq!(
            decoded.req_type,
            VlcPreparserMsgReqType::ThumbnailToFiles
        );
        match decoded.payload {
            VlcPreparserMsgPayload::Res(res) => {
                assert_eq!(res.status, 0);
                assert_eq!(res.result, vec![true, false]);
            }
            _ => panic!("expected response payload"),
        }
    }
}
