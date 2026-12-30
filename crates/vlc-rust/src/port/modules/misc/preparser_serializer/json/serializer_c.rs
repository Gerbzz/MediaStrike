// SPDX-License-Identifier: LGPL-2.1-or-later
//! Pure-Rust port of `videolan/vlc` `modules/misc/preparser_serializer/json/serializer.c`.
//!
//! Preparser IPC message JSON serializer/deserializer buffer I/O, framing
//! (`\n` in text mode, `\0` + trailing binary attachment payload in binary
//! mode), and lifecycle operations.
//!
//! Upstream provenance:
//! - Source: `modules/misc/preparser_serializer/json/serializer.c` (~432 LOC)
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later
//! - Copyright © 2025 Videolabs, VideoLAN and VLC authors
//! - Original author: Gabriel Lafond Thenaille <gabriel@videolabs.io>

use std::fmt::{self, Write as _};

use crate::prelude::*;

/// Module description from `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "Preparser Message Serializer/Deserializer";
/// Module capability string from `set_callback_preparser_msg_serdes`.
pub const MODULE_CAPABILITY: &str = "preparser msg serdes";
/// Module priority from `set_callback_preparser_msg_serdes(serdes_Open, 50)`.
pub const MODULE_PRIORITY: i32 = 50;

/// Internal I/O buffer capacity (`SERDES_BUFFER_SIZE = 1 << 18`).
pub const SERDES_BUFFER_SIZE: usize = 1 << 18;

/// Currently reading or writing JSON message data.
pub const VLC_PREPARSER_MSG_SERDES_TYPE_DATA: i32 = 0x1;
/// Currently reading or writing binary attachment data.
pub const VLC_PREPARSER_MSG_SERDES_TYPE_ATTACHMENT: i32 = 0x2;
/// Reached `\0` end-of-data delimiter during `eod` buffered read.
pub const VLC_PREPARSER_MSG_SERDES_TYPE_END_DATA: i32 = 0x4;
/// Reached end of binary attachment data.
pub const VLC_PREPARSER_MSG_SERDES_TYPE_END_ATTACHMENT: i32 = 0x8;

/// Transport-level error returned by `SerdesCallbacks` (`write` / `read`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SerdesIoError {
    /// Transient interruption (`errno == EINTR`), retried by buffer loops.
    Interrupted,
    /// OS / errno-style negative error code (`-errno`).
    Errno(i32),
    /// Generic VLC error.
    Vlc(VlcError),
}

impl From<SerdesIoError> for VlcError {
    fn from(err: SerdesIoError) -> Self {
        match err {
            SerdesIoError::Interrupted => VlcError::Io("interrupted (EINTR)".to_owned()),
            SerdesIoError::Errno(code) => VlcError::Io(format!("errno {code}")),
            SerdesIoError::Vlc(e) => e,
        }
    }
}

/// Low-level byte transport callbacks (`struct vlc_preparser_msg_serdes_cbs`).
pub trait SerdesCallbacks {
    /// Write up to `data.len()` bytes. Returns bytes written (`>= 0`) or error.
    fn write(&mut self, data: &[u8]) -> Result<usize, SerdesIoError>;
    /// Read up to `buf.len()` bytes into `buf`. Returns bytes read (`0` on EOF) or error.
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, SerdesIoError>;
}

/// Preparser message top-level discriminator (`enum vlc_preparser_msg::type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PreparserMsgType {
    Req = 0,
    Res = 1,
}

/// Preparser request/response subtype (`enum vlc_preparser_msg_req_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PreparserMsgReqType {
    Parse = 0,
    Thumbnail = 1,
    ThumbnailToFiles = 2,
}

/// Thumbnailer request parameters (`struct vlc_thumbnailer_arg`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcThumbnailerArg {
    pub seek_pos: f64,
    pub seek_time: VlcTick,
    pub hw_dec: bool,
}

/// Thumbnail output descriptor (`struct vlc_thumbnailer_output`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcThumbnailerOutput {
    pub format: VlcFourcc,
    pub width: i32,
    pub height: i32,
    pub crop: bool,
    pub creat_mode: u32,
}

/// Preparser request payload (`struct vlc_preparser_msg_req`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPreparserMsgReq {
    pub req_type: PreparserMsgReqType,
    pub options: i32,
    pub arg: VlcThumbnailerArg,
    pub outputs_path: Vec<String>,
    pub outputs: Vec<VlcThumbnailerOutput>,
    pub uri: Option<String>,
}

impl Default for VlcPreparserMsgReq {
    fn default() -> Self {
        Self {
            req_type: PreparserMsgReqType::Parse,
            options: 0,
            arg: VlcThumbnailerArg::default(),
            outputs_path: Vec::new(),
            outputs: Vec::new(),
            uri: None,
        }
    }
}

/// Preparser response payload (`struct vlc_preparser_msg_res`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPreparserMsgRes {
    pub req_type: PreparserMsgReqType,
    pub attachments: Vec<Vec<u8>>,
    pub result: Vec<bool>,
    pub status: i32,
    pub item_uri: Option<String>,
    pub item_meta: VlcMeta,
    pub item_duration: VlcTick,
}

impl Default for VlcPreparserMsgRes {
    fn default() -> Self {
        Self {
            req_type: PreparserMsgReqType::Parse,
            attachments: Vec::new(),
            result: Vec::new(),
            status: 0,
            item_uri: None,
            item_meta: VlcMeta::new(),
            item_duration: VLC_TICK_INVALID,
        }
    }
}

/// IPC message body (`union { req; res; }`).
#[derive(Debug, Clone, PartialEq)]
pub enum VlcPreparserMsgBody {
    Req(VlcPreparserMsgReq),
    Res(VlcPreparserMsgRes),
}

/// Preparser IPC message (`struct vlc_preparser_msg`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPreparserMsg {
    pub msg_type: PreparserMsgType,
    pub req_type: PreparserMsgReqType,
    pub body: VlcPreparserMsgBody,
}

impl VlcPreparserMsg {
    /// Initialize a preparser message (`vlc_preparser_msg_Init`).
    pub fn init(msg_type: PreparserMsgType, req_type: PreparserMsgReqType) -> Self {
        let body = match msg_type {
            PreparserMsgType::Req => VlcPreparserMsgBody::Req(VlcPreparserMsgReq {
                req_type,
                ..Default::default()
            }),
            PreparserMsgType::Res => VlcPreparserMsgBody::Res(VlcPreparserMsgRes {
                req_type,
                ..Default::default()
            }),
        };
        Self {
            msg_type,
            req_type,
            body,
        }
    }

    /// Clean internal allocations (`vlc_preparser_msg_Clean`).
    pub fn clean(&mut self) {
        match &mut self.body {
            VlcPreparserMsgBody::Req(req) => {
                req.outputs_path.clear();
                req.outputs.clear();
                req.uri = None;
            }
            VlcPreparserMsgBody::Res(res) => {
                res.attachments.clear();
                res.result.clear();
                res.item_uri = None;
                res.item_meta.fields.clear();
            }
        }
    }
}

/// JSON value node mirroring `modules/demux/json/json.h` (`struct json_value`).
#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    Null,
    Boolean(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(JsonObject),
}

/// JSON object member (`struct json_member`).
#[derive(Debug, Clone, PartialEq)]
pub struct JsonMember {
    pub name: String,
    pub value: JsonValue,
}

/// JSON object (`struct json_object`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct JsonObject {
    pub members: Vec<JsonMember>,
}

impl JsonObject {
    pub fn get(&self, name: &str) -> Option<&JsonValue> {
        self.members
            .iter()
            .find(|m| m.name == name)
            .map(|m| &m.value)
    }

    pub fn get_str(&self, name: &str) -> Option<&str> {
        match self.get(name) {
            Some(JsonValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn get_num(&self, name: &str) -> Option<f64> {
        match self.get(name) {
            Some(JsonValue::Number(n)) => Some(*n),
            _ => None,
        }
    }

    pub fn get_bool(&self, name: &str) -> Option<bool> {
        match self.get(name) {
            Some(JsonValue::Boolean(b)) => Some(*b),
            _ => None,
        }
    }

    pub fn get_array(&self, name: &str) -> Option<&[JsonValue]> {
        match self.get(name) {
            Some(JsonValue::Array(arr)) => Some(arr.as_slice()),
            _ => None,
        }
    }

    pub fn get_object(&self, name: &str) -> Option<&JsonObject> {
        match self.get(name) {
            Some(JsonValue::Object(obj)) => Some(obj),
            _ => None,
        }
    }
}

/// Serializer/deserializer internal state (`struct serdes_sys`).
#[derive(Debug, Clone)]
pub struct SerdesSys {
    pub bin_data: bool,
    pub current_type: i32,
    pub error: Option<VlcError>,
    pub attach_data: Vec<u8>,
    pub cap: usize,
    pub size: usize,
    pub buffer: Vec<u8>,
}

impl SerdesSys {
    /// Allocate and initialize `SerdesSys` with `SERDES_BUFFER_SIZE` (or custom cap).
    pub fn with_capacity(bin_data: bool, cap: usize) -> Self {
        Self {
            bin_data,
            current_type: VLC_PREPARSER_MSG_SERDES_TYPE_DATA,
            error: None,
            attach_data: Vec::new(),
            cap,
            size: 0,
            buffer: vec![0u8; cap],
        }
    }

    /// Equivalent to `serdes_set_error(err)`: records `err` only if no error is set yet.
    pub fn set_error(&mut self, err: VlcError) {
        if self.error.is_none() {
            self.error = Some(err);
        }
    }
}

/// Codec interface decoupling `serializer.c` from `toJSON.c` / `fromJSON.c` / `json.c`.
pub trait PreparserJsonCodec {
    fn to_json_vlc_preparser_msg(
        &self,
        sys: &mut SerdesSys,
        cbs: &mut dyn SerdesCallbacks,
        msg: &VlcPreparserMsg,
    );

    fn json_parse(
        &self,
        sys: &mut SerdesSys,
        cbs: &mut dyn SerdesCallbacks,
    ) -> VlcResult<JsonObject>;

    fn from_json_vlc_preparser_msg(
        &self,
        sys: &mut SerdesSys,
        msg: &mut VlcPreparserMsg,
        obj: &JsonObject,
    ) -> bool;
}

/// Default self-contained JSON codec implementing `toJSON`, `json_parse`, and `fromJSON`.
#[derive(Debug, Copy, Clone, Default)]
pub struct DefaultPreparserJsonCodec;

impl PreparserJsonCodec for DefaultPreparserJsonCodec {
    fn to_json_vlc_preparser_msg(
        &self,
        sys: &mut SerdesSys,
        cbs: &mut dyn SerdesCallbacks,
        msg: &VlcPreparserMsg,
    ) {
        if serdes_buf_putc(sys, cbs, b'{').is_err() {
            return;
        }
        let type_str = match msg.msg_type {
            PreparserMsgType::Req => "req",
            PreparserMsgType::Res => "res",
        };
        let req_type_str = match msg.req_type {
            PreparserMsgReqType::Parse => "parse",
            PreparserMsgReqType::Thumbnail => "thumbnail",
            PreparserMsgReqType::ThumbnailToFiles => "thumbnail_to_files",
        };
        if serdes_buf_printf(
            sys,
            cbs,
            format_args!("\"type\":\"{type_str}\",\"req_type\":\"{req_type_str}\""),
        )
        .is_err()
        {
            return;
        }

        match &msg.body {
            VlcPreparserMsgBody::Req(req) => {
                if serdes_buf_printf(sys, cbs, format_args!(",\"options\":{}", req.options))
                    .is_err()
                {
                    return;
                }
                if let Some(uri) = &req.uri {
                    if serdes_buf_puts(sys, cbs, ",\"uri\":").is_err()
                        || write_json_escaped_str(sys, cbs, uri).is_err()
                    {
                        return;
                    }
                }
                if !req.outputs_path.is_empty() {
                    if serdes_buf_puts(sys, cbs, ",\"outputs_path\":[").is_err() {
                        return;
                    }
                    for (idx, path) in req.outputs_path.iter().enumerate() {
                        if idx > 0 && serdes_buf_putc(sys, cbs, b',').is_err() {
                            return;
                        }
                        if write_json_escaped_str(sys, cbs, path).is_err() {
                            return;
                        }
                    }
                    if serdes_buf_putc(sys, cbs, b']').is_err() {
                        return;
                    }
                }
            }
            VlcPreparserMsgBody::Res(res) => {
                if serdes_buf_printf(
                    sys,
                    cbs,
                    format_args!(
                        ",\"status\":{},\"item_duration\":{}",
                        res.status, res.item_duration
                    ),
                )
                .is_err()
                {
                    return;
                }
                if let Some(uri) = &res.item_uri {
                    if serdes_buf_puts(sys, cbs, ",\"item_uri\":").is_err()
                        || write_json_escaped_str(sys, cbs, uri).is_err()
                    {
                        return;
                    }
                }
                if !res.result.is_empty() {
                    if serdes_buf_puts(sys, cbs, ",\"result\":[").is_err() {
                        return;
                    }
                    for (idx, &flag) in res.result.iter().enumerate() {
                        if idx > 0 && serdes_buf_putc(sys, cbs, b',').is_err() {
                            return;
                        }
                        let token = if flag { "true" } else { "false" };
                        if serdes_buf_puts(sys, cbs, token).is_err() {
                            return;
                        }
                    }
                    if serdes_buf_putc(sys, cbs, b']').is_err() {
                        return;
                    }
                }
                if sys.bin_data && !res.attachments.is_empty() {
                    if serdes_buf_puts(sys, cbs, ",\"attachments_sizes\":[").is_err() {
                        return;
                    }
                    for (idx, att) in res.attachments.iter().enumerate() {
                        if idx > 0 && serdes_buf_putc(sys, cbs, b',').is_err() {
                            return;
                        }
                        if serdes_buf_printf(sys, cbs, format_args!("{}", att.len())).is_err() {
                            return;
                        }
                        sys.attach_data.extend_from_slice(att);
                    }
                    if serdes_buf_putc(sys, cbs, b']').is_err() {
                        return;
                    }
                }
            }
        }

        let _ = serdes_buf_putc(sys, cbs, b'}');
    }

    fn json_parse(
        &self,
        sys: &mut SerdesSys,
        cbs: &mut dyn SerdesCallbacks,
    ) -> VlcResult<JsonObject> {
        let mut raw = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            let n = json_read(sys, cbs, &mut chunk);
            if n == 0 {
                break;
            }
            raw.extend_from_slice(&chunk[..n]);
        }
        if let Some(err) = sys.error.clone() {
            return Err(err);
        }
        let text = match std::str::from_utf8(&raw) {
            Ok(s) => s,
            Err(_) => {
                json_parse_error(sys, "invalid UTF-8 in JSON payload");
                return Err(sys
                    .error
                    .clone()
                    .unwrap_or_else(|| VlcError::Generic("invalid UTF-8".to_owned())));
            }
        };
        let mut parser = MiniJsonParser::new(text);
        match parser.parse_root_object() {
            Ok(obj) => Ok(obj),
            Err(msg) => {
                json_parse_error(sys, &msg);
                Err(sys
                    .error
                    .clone()
                    .unwrap_or_else(|| VlcError::Generic(msg)))
            }
        }
    }

    fn from_json_vlc_preparser_msg(
        &self,
        sys: &mut SerdesSys,
        msg: &mut VlcPreparserMsg,
        obj: &JsonObject,
    ) -> bool {
        let Some(type_str) = obj.get_str("type") else {
            sys.set_error(VlcError::Generic("missing 'type' field".to_owned()));
            return true;
        };
        let Some(req_type_str) = obj.get_str("req_type") else {
            sys.set_error(VlcError::Generic("missing 'req_type' field".to_owned()));
            return true;
        };

        let msg_type = match type_str {
            "req" => PreparserMsgType::Req,
            "res" => PreparserMsgType::Res,
            other => {
                sys.set_error(VlcError::Generic(format!("unknown msg type '{other}'")));
                return true;
            }
        };
        let req_type = match req_type_str {
            "parse" => PreparserMsgReqType::Parse,
            "thumbnail" => PreparserMsgReqType::Thumbnail,
            "thumbnail_to_files" => PreparserMsgReqType::ThumbnailToFiles,
            other => {
                sys.set_error(VlcError::Generic(format!("unknown req_type '{other}'")));
                return true;
            }
        };

        *msg = VlcPreparserMsg::init(msg_type, req_type);
        match &mut msg.body {
            VlcPreparserMsgBody::Req(req) => {
                if let Some(options) = obj.get_num("options") {
                    req.options = options as i32;
                }
                if let Some(uri) = obj.get_str("uri") {
                    req.uri = Some(uri.to_owned());
                }
                if let Some(arr) = obj.get_array("outputs_path") {
                    for entry in arr {
                        if let JsonValue::String(path) = entry {
                            req.outputs_path.push(path.clone());
                        }
                    }
                }
            }
            VlcPreparserMsgBody::Res(res) => {
                if let Some(status) = obj.get_num("status") {
                    res.status = status as i32;
                }
                if let Some(dur) = obj.get_num("item_duration") {
                    res.item_duration = dur as VlcTick;
                }
                if let Some(uri) = obj.get_str("item_uri") {
                    res.item_uri = Some(uri.to_owned());
                }
                if let Some(arr) = obj.get_array("result") {
                    for entry in arr {
                        if let JsonValue::Boolean(b) = entry {
                            res.result.push(*b);
                        }
                    }
                }
            }
        }
        false
    }
}

/// Write `data` into the buffered serializer, flushing via `cbs.write` as needed.
///
/// Mirrors `serdes_buf_write` in `serializer.c`.
pub fn serdes_buf_write(
    sys: &mut SerdesSys,
    cbs: &mut dyn SerdesCallbacks,
    mut data: &[u8],
) -> VlcResult<()> {
    if data.is_empty() {
        return Ok(());
    }
    if sys.cap == 0 {
        let err = VlcError::InvalidArg("serdes buffer capacity is zero".to_owned());
        sys.set_error(err.clone());
        return Err(err);
    }

    while !data.is_empty() {
        let left = sys.cap.saturating_sub(sys.size);
        if data.len() <= left {
            sys.buffer[sys.size..sys.size + data.len()].copy_from_slice(data);
            sys.size += data.len();
            return Ok(());
        }
        if left > 0 {
            sys.buffer[sys.size..sys.size + left].copy_from_slice(&data[..left]);
            sys.size += left;
            data = &data[left..];
        }
        match cbs.write(&sys.buffer[..sys.size]) {
            Err(SerdesIoError::Interrupted) => continue,
            Err(err) => {
                let vlc_err: VlcError = err.into();
                sys.set_error(vlc_err.clone());
                return Err(vlc_err);
            }
            Ok(0) => continue,
            Ok(written) if written < sys.size => {
                let remaining = sys.size - written;
                sys.buffer.copy_within(written..sys.size, 0);
                sys.size = remaining;
            }
            Ok(_) => {
                sys.size = 0;
            }
        }
    }
    Ok(())
}

/// Write a UTF-8 string slice into the serializer buffer (`serdes_buf_puts`).
pub fn serdes_buf_puts(
    sys: &mut SerdesSys,
    cbs: &mut dyn SerdesCallbacks,
    data: &str,
) -> VlcResult<()> {
    serdes_buf_write(sys, cbs, data.as_bytes())
}

/// Write a single byte into the serializer buffer (`serdes_buf_putc`).
pub fn serdes_buf_putc(
    sys: &mut SerdesSys,
    cbs: &mut dyn SerdesCallbacks,
    c: u8,
) -> VlcResult<()> {
    if sys.cap == 0 {
        let err = VlcError::InvalidArg("serdes buffer capacity is zero".to_owned());
        sys.set_error(err.clone());
        return Err(err);
    }
    while sys.cap == sys.size {
        match cbs.write(&sys.buffer[..sys.size]) {
            Err(SerdesIoError::Interrupted) => continue,
            Err(err) => {
                let vlc_err: VlcError = err.into();
                sys.set_error(vlc_err.clone());
                return Err(vlc_err);
            }
            Ok(0) => continue,
            Ok(written) if written < sys.size => {
                let remaining = sys.size - written;
                sys.buffer.copy_within(written..sys.size, 0);
                sys.size = remaining;
            }
            Ok(_) => {
                sys.size = 0;
            }
        }
    }
    sys.buffer[sys.size] = c;
    sys.size += 1;
    Ok(())
}

/// Format text directly into the serializer buffer when it fits, or fall back to
/// `serdes_buf_write` (`serdes_buf_printf`).
pub fn serdes_buf_printf(
    sys: &mut SerdesSys,
    cbs: &mut dyn SerdesCallbacks,
    args: fmt::Arguments<'_>,
) -> VlcResult<()> {
    let mut formatted = String::new();
    if formatted.write_fmt(args).is_err() {
        let err = VlcError::Generic("formatting failed".to_owned());
        sys.set_error(err.clone());
        return Err(err);
    }
    let bytes = formatted.as_bytes();
    let left = sys.cap.saturating_sub(sys.size);
    if bytes.len() < left {
        sys.buffer[sys.size..sys.size + bytes.len()].copy_from_slice(bytes);
        sys.size += bytes.len();
        Ok(())
    } else {
        serdes_buf_write(sys, cbs, bytes)
    }
}

/// Flush all pending buffered output via `cbs.write` (`serdes_buf_flush`).
pub fn serdes_buf_flush(
    sys: &mut SerdesSys,
    cbs: &mut dyn SerdesCallbacks,
) -> VlcResult<()> {
    let mut offset = 0usize;
    let mut remaining = sys.size;
    while remaining != 0 {
        match cbs.write(&sys.buffer[offset..offset + remaining]) {
            Err(SerdesIoError::Interrupted) => continue,
            Err(err) => {
                let vlc_err: VlcError = err.into();
                sys.set_error(vlc_err.clone());
                return Err(vlc_err);
            }
            Ok(0) => continue,
            Ok(written) => {
                let step = written.min(remaining);
                offset += step;
                remaining -= step;
            }
        }
    }
    sys.size = 0;
    Ok(())
}

/// Read up to `out.len()` bytes from the internal buffer and/or `cbs.read`
/// (`serdes_buf_read`).
///
/// When `eod` is `true`, stops at the first `NUL` (`b'\0'`) delimiter byte,
/// consumes the delimiter, marks `sys.current_type = VLC_PREPARSER_MSG_SERDES_TYPE_END_DATA`,
/// and retains any trailing bytes in `sys.buffer` for subsequent attachment reads.
pub fn serdes_buf_read(
    sys: &mut SerdesSys,
    cbs: &mut dyn SerdesCallbacks,
    out: &mut [u8],
    eod: bool,
) -> VlcResult<usize> {
    if out.len() > isize::MAX as usize {
        return Err(VlcError::InvalidArg("read size exceeds isize::MAX".to_owned()));
    }

    let mut written = 0usize;
    if eod {
        if sys.cap == 0 {
            let err = VlcError::InvalidArg("serdes buffer capacity is zero".to_owned());
            sys.set_error(err.clone());
            return Err(err);
        }
        loop {
            let out_left = out.len() - written;
            if let Some(used) = sys.buffer[..sys.size].iter().position(|&b| b == 0) {
                if used <= out_left {
                    sys.current_type = VLC_PREPARSER_MSG_SERDES_TYPE_END_DATA;
                    out[written..written + used].copy_from_slice(&sys.buffer[..used]);
                    written += used;
                    let left = sys.size - (used + 1);
                    if left > 0 {
                        sys.buffer.copy_within(used + 1..sys.size, 0);
                    }
                    sys.size = left;
                    return Ok(written);
                }
            }

            if sys.size > out_left {
                if out_left > 0 {
                    out[written..written + out_left].copy_from_slice(&sys.buffer[..out_left]);
                    sys.buffer.copy_within(out_left..sys.size, 0);
                    sys.size -= out_left;
                    written += out_left;
                }
                return Ok(written);
            } else if sys.size != 0 {
                let n = sys.size;
                out[written..written + n].copy_from_slice(&sys.buffer[..n]);
                written += n;
                sys.size = 0;
            }

            match cbs.read(&mut sys.buffer[..sys.cap]) {
                Err(SerdesIoError::Interrupted) => continue,
                Err(err) => {
                    let vlc_err: VlcError = err.into();
                    sys.set_error(vlc_err.clone());
                    return Err(vlc_err);
                }
                Ok(0) => return Ok(written),
                Ok(n) => {
                    sys.size = n.min(sys.cap);
                }
            }
        }
    } else {
        if sys.size != 0 {
            let max = sys.size.min(out.len());
            out[..max].copy_from_slice(&sys.buffer[..max]);
            written += max;
            sys.size -= max;
            if sys.size != 0 {
                sys.buffer.copy_within(max..max + sys.size, 0);
                return Ok(max);
            }
        }
        while written < out.len() {
            match cbs.read(&mut out[written..]) {
                Err(SerdesIoError::Interrupted) => continue,
                Err(err) => {
                    let vlc_err: VlcError = err.into();
                    sys.set_error(vlc_err.clone());
                    return Err(vlc_err);
                }
                Ok(0) => break,
                Ok(n) => {
                    let step = n.min(out.len() - written);
                    written += step;
                }
            }
        }
        Ok(written)
    }
}

/// JSON read callback (`json_read` in `serializer.c`).
pub fn json_read(
    sys: &mut SerdesSys,
    cbs: &mut dyn SerdesCallbacks,
    buf: &mut [u8],
) -> usize {
    if sys.current_type == VLC_PREPARSER_MSG_SERDES_TYPE_END_DATA {
        return 0;
    }
    match serdes_buf_read(sys, cbs, buf, true) {
        Ok(n) => n,
        Err(_) => 0,
    }
}

/// JSON parse error callback (`json_parse_error` in `serializer.c`).
pub fn json_parse_error(sys: &mut SerdesSys, msg: &str) {
    sys.set_error(VlcError::Generic(msg.to_owned()));
}

/// Serializer/deserializer instance (`struct vlc_preparser_msg_serdes`).
#[derive(Debug, Clone)]
pub struct VlcPreparserMsgSerdes<C = DefaultPreparserJsonCodec> {
    pub sys: Option<SerdesSys>,
    pub codec: C,
}

impl VlcPreparserMsgSerdes<DefaultPreparserJsonCodec> {
    /// Open a new JSON preparser serializer/deserializer (`serdes_Open`).
    pub fn open(bin_data: bool) -> VlcResult<Self> {
        Self::open_with_codec(bin_data, DefaultPreparserJsonCodec)
    }
}

impl<C: PreparserJsonCodec> VlcPreparserMsgSerdes<C> {
    /// Open a serializer/deserializer using a custom `PreparserJsonCodec`.
    pub fn open_with_codec(bin_data: bool, codec: C) -> VlcResult<Self> {
        let sys = SerdesSys::with_capacity(bin_data, SERDES_BUFFER_SIZE);
        Ok(Self {
            sys: Some(sys),
            codec,
        })
    }

    /// Serialize `msg` and flush to `cbs` (`serdes_Serialize`).
    pub fn serialize(
        &mut self,
        msg: Option<&VlcPreparserMsg>,
        cbs: &mut dyn SerdesCallbacks,
    ) -> VlcResult<()> {
        let sys = self.sys.as_mut().ok_or(VlcError::NoObj)?;
        let Some(msg) = msg else {
            return Ok(());
        };

        sys.current_type = VLC_PREPARSER_MSG_SERDES_TYPE_DATA;
        sys.error = None;
        sys.attach_data.clear();
        sys.size = 0;

        self.codec.to_json_vlc_preparser_msg(sys, cbs, msg);
        if let Some(err) = sys.error.clone() {
            return Err(err);
        }

        if !sys.bin_data {
            if serdes_buf_putc(sys, cbs, b'\n').is_err() {
                return Err(sys
                    .error
                    .clone()
                    .unwrap_or_else(|| VlcError::Generic("serialize newline failed".to_owned())));
            }
        } else {
            if serdes_buf_putc(sys, cbs, b'\0').is_err() {
                return Err(sys
                    .error
                    .clone()
                    .unwrap_or_else(|| VlcError::Generic("serialize nul failed".to_owned())));
            }
            let attach = std::mem::take(&mut sys.attach_data);
            let write_res = serdes_buf_write(sys, cbs, &attach);
            if write_res.is_err() {
                sys.attach_data.clear();
                return Err(sys
                    .error
                    .clone()
                    .unwrap_or_else(|| VlcError::Generic("serialize attachment failed".to_owned())));
            }
        }
        sys.attach_data.clear();

        if serdes_buf_flush(sys, cbs).is_err() {
            return Err(sys
                .error
                .clone()
                .unwrap_or_else(|| VlcError::Generic("serialize flush failed".to_owned())));
        }
        Ok(())
    }

    /// Deserialize a message from `cbs` into `msg` (`serdes_Deserialize`).
    pub fn deserialize(
        &mut self,
        msg: &mut VlcPreparserMsg,
        cbs: &mut dyn SerdesCallbacks,
    ) -> VlcResult<()> {
        let sys = self.sys.as_mut().ok_or(VlcError::NoObj)?;
        sys.current_type = VLC_PREPARSER_MSG_SERDES_TYPE_DATA;
        sys.error = None;
        sys.attach_data.clear();
        sys.size = 0;

        let obj = match self.codec.json_parse(sys, cbs) {
            Ok(obj) => obj,
            Err(err) => return Err(sys.error.clone().unwrap_or(err)),
        };

        let err = self.codec.from_json_vlc_preparser_msg(sys, msg, &obj);
        drop(obj);
        if err {
            if sys.error.is_none() {
                sys.set_error(VlcError::Generic("JSON message conversion failed".to_owned()));
            }
            return Err(sys
                .error
                .clone()
                .unwrap_or_else(|| VlcError::Generic("JSON message conversion failed".to_owned())));
        }

        Ok(())
    }

    /// Close the serializer/deserializer and release internal buffers (`serdes_Close`).
    pub fn close(&mut self) {
        if let Some(mut sys) = self.sys.take() {
            sys.attach_data.clear();
            sys.buffer.clear();
        }
    }
}

fn write_json_escaped_str(
    sys: &mut SerdesSys,
    cbs: &mut dyn SerdesCallbacks,
    s: &str,
) -> VlcResult<()> {
    serdes_buf_putc(sys, cbs, b'"')?;
    for ch in s.chars() {
        match ch {
            '"' => serdes_buf_puts(sys, cbs, "\\\"")?,
            '\\' => serdes_buf_puts(sys, cbs, "\\\\")?,
            '\n' => serdes_buf_puts(sys, cbs, "\\n")?,
            '\r' => serdes_buf_puts(sys, cbs, "\\r")?,
            '\t' => serdes_buf_puts(sys, cbs, "\\t")?,
            '\x08' => serdes_buf_puts(sys, cbs, "\\b")?,
            '\x0c' => serdes_buf_puts(sys, cbs, "\\f")?,
            c if (c as u32) < 0x20 => {
                serdes_buf_printf(sys, cbs, format_args!("\\u{:04x}", c as u32))?;
            }
            c => {
                let mut utf8 = [0u8; 4];
                let encoded = c.encode_utf8(&mut utf8);
                serdes_buf_write(sys, cbs, encoded.as_bytes())?;
            }
        }
    }
    serdes_buf_putc(sys, cbs, b'"')
}

struct MiniJsonParser<'a> {
    src: &'a [u8],
    pos: usize,
}

impl<'a> MiniJsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            src: input.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.src.len()
            && matches!(self.src[self.pos], b' ' | b'\t' | b'\r' | b'\n')
        {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.src.get(self.pos).copied()
    }

    fn expect(&mut self, byte: u8) -> Result<(), String> {
        match self.peek() {
            Some(b) if b == byte => {
                self.pos += 1;
                Ok(())
            }
            Some(b) => Err(format!("expected '{}', found '{}'", byte as char, b as char)),
            None => Err(format!("unexpected EOF waiting for '{}'", byte as char)),
        }
    }

    fn parse_root_object(&mut self) -> Result<JsonObject, String> {
        let obj = self.parse_object()?;
        self.skip_ws();
        if self.pos != self.src.len() {
            return Err("trailing characters after JSON object".to_owned());
        }
        Ok(obj)
    }

    fn parse_value(&mut self) -> Result<JsonValue, String> {
        match self.peek() {
            Some(b'{') => self.parse_object().map(JsonValue::Object),
            Some(b'[') => self.parse_array().map(JsonValue::Array),
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b't') => self.parse_literal(b"true", JsonValue::Boolean(true)),
            Some(b'f') => self.parse_literal(b"false", JsonValue::Boolean(false)),
            Some(b'n') => self.parse_literal(b"null", JsonValue::Null),
            Some(b'-' | b'0'..=b'9') => self.parse_number().map(JsonValue::Number),
            Some(b) => Err(format!("unexpected token '{}'", b as char)),
            None => Err("unexpected EOF".to_owned()),
        }
    }

    fn parse_literal(&mut self, lit: &[u8], val: JsonValue) -> Result<JsonValue, String> {
        if self.src[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(val)
        } else {
            Err("invalid literal".to_owned())
        }
    }

    fn parse_object(&mut self) -> Result<JsonObject, String> {
        self.expect(b'{')?;
        let mut members = Vec::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonObject { members });
        }
        loop {
            self.skip_ws();
            let name = self.parse_string()?;
            self.expect(b':')?;
            let value = self.parse_value()?;
            members.push(JsonMember { name, value });
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err("expected ',' or '}' in object".to_owned()),
            }
        }
        Ok(JsonObject { members })
    }

    fn parse_array(&mut self) -> Result<Vec<JsonValue>, String> {
        self.expect(b'[')?;
        let mut entries = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(entries);
        }
        loop {
            let val = self.parse_value()?;
            entries.push(val);
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err("expected ',' or ']' in array".to_owned()),
            }
        }
        Ok(entries)
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut out = String::new();
        while self.pos < self.src.len() {
            let b = self.src[self.pos];
            self.pos += 1;
            if b == b'"' {
                return Ok(out);
            }
            if b == b'\\' {
                let esc = *self
                    .src
                    .get(self.pos)
                    .ok_or_else(|| "unterminated escape".to_owned())?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\x08'),
                    b'f' => out.push('\x0c'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        if self.pos + 4 > self.src.len() {
                            return Err("short \\u escape".to_owned());
                        }
                        let hex = std::str::from_utf8(&self.src[self.pos..self.pos + 4])
                            .map_err(|_| "invalid hex".to_owned())?;
                        let code = u32::from_str_radix(hex, 16)
                            .map_err(|_| "invalid \\u hex digits".to_owned())?;
                        self.pos += 4;
                        let ch = char::from_u32(code)
                            .ok_or_else(|| "invalid unicode scalar".to_owned())?;
                        out.push(ch);
                    }
                    _ => return Err("unknown escape sequence".to_owned()),
                }
            } else {
                let start = self.pos - 1;
                while self.pos < self.src.len()
                    && self.src[self.pos] != b'"'
                    && self.src[self.pos] != b'\\'
                {
                    self.pos += 1;
                }
                let s = std::str::from_utf8(&self.src[start..self.pos])
                    .map_err(|_| "invalid UTF-8 string".to_owned())?;
                out.push_str(s);
            }
        }
        Err("unterminated JSON string".to_owned())
    }

    fn parse_number(&mut self) -> Result<f64, String> {
        let start = self.pos;
        if self.src.get(self.pos) == Some(&b'-') {
            self.pos += 1;
        }
        while self.pos < self.src.len()
            && matches!(
                self.src[self.pos],
                b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-'
            )
        {
            self.pos += 1;
        }
        let s = std::str::from_utf8(&self.src[start..self.pos])
            .map_err(|_| "invalid number".to_owned())?;
        s.parse::<f64>()
            .map_err(|_| format!("invalid JSON number '{s}'"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MockChannel {
        written: Vec<u8>,
        write_steps: VecDeque<Result<usize, SerdesIoError>>,
        read_chunks: VecDeque<Result<Vec<u8>, SerdesIoError>>,
    }

    impl MockChannel {
        fn new() -> Self {
            Self {
                written: Vec::new(),
                write_steps: VecDeque::new(),
                read_chunks: VecDeque::new(),
            }
        }

        fn from_read_chunks(chunks: Vec<Result<Vec<u8>, SerdesIoError>>) -> Self {
            Self {
                written: Vec::new(),
                write_steps: VecDeque::new(),
                read_chunks: chunks.into_iter().collect(),
            }
        }
    }

    impl SerdesCallbacks for MockChannel {
        fn write(&mut self, data: &[u8]) -> Result<usize, SerdesIoError> {
            if let Some(step) = self.write_steps.pop_front() {
                return match step {
                    Ok(max_take) => {
                        let n = max_take.min(data.len());
                        self.written.extend_from_slice(&data[..n]);
                        Ok(n)
                    }
                    Err(e) => Err(e),
                };
            }
            self.written.extend_from_slice(data);
            Ok(data.len())
        }

        fn read(&mut self, buf: &mut [u8]) -> Result<usize, SerdesIoError> {
            match self.read_chunks.pop_front() {
                None => Ok(0),
                Some(Err(e)) => Err(e),
                Some(Ok(chunk)) => {
                    let n = chunk.len().min(buf.len());
                    buf[..n].copy_from_slice(&chunk[..n]);
                    if n < chunk.len() {
                        self.read_chunks.push_front(Ok(chunk[n..].to_vec()));
                    }
                    Ok(n)
                }
            }
        }
    }

    #[test]
    fn test_buf_write_partial_and_eintr_retry() {
        let mut sys = SerdesSys::with_capacity(false, 8);
        let mut cbs = MockChannel::new();
        cbs.write_steps.push_back(Err(SerdesIoError::Interrupted));
        cbs.write_steps.push_back(Ok(0));
        cbs.write_steps.push_back(Ok(3));

        serdes_buf_puts(&mut sys, &mut cbs, "abcdefghij").unwrap();
        serdes_buf_putc(&mut sys, &mut cbs, b'!').unwrap();
        serdes_buf_printf(&mut sys, &mut cbs, format_args!(":{}", 42)).unwrap();
        serdes_buf_flush(&mut sys, &mut cbs).unwrap();

        assert_eq!(cbs.written, b"abcdefghij!:42");
        assert_eq!(sys.size, 0);
        assert!(sys.error.is_none());
    }

    #[test]
    fn test_buf_read_eod_splits_on_nul_and_preserves_trailing() {
        let mut sys = SerdesSys::with_capacity(true, 64);
        let mut cbs = MockChannel::from_read_chunks(vec![
            Err(SerdesIoError::Interrupted),
            Ok(b"{\"ok\":true}\0BIN".to_vec()),
            Ok(b"DATA".to_vec()),
        ]);

        let mut json_buf = [0u8; 32];
        let n = serdes_buf_read(&mut sys, &mut cbs, &mut json_buf, true).unwrap();
        assert_eq!(&json_buf[..n], b"{\"ok\":true}");
        assert_eq!(sys.current_type, VLC_PREPARSER_MSG_SERDES_TYPE_END_DATA);
        // Trailing "BIN" stays buffered in sys.buffer.
        assert_eq!(sys.size, 3);
        assert_eq!(json_read(&mut sys, &mut cbs, &mut json_buf), 0);

        let mut bin_buf = [0u8; 16];
        let n0 = serdes_buf_read(&mut sys, &mut cbs, &mut bin_buf[..2], false).unwrap();
        assert_eq!(&bin_buf[..n0], b"BI");
        assert_eq!(sys.size, 1);
        let n1 = serdes_buf_read(&mut sys, &mut cbs, &mut bin_buf[..1], false).unwrap();
        assert_eq!(&bin_buf[..n1], b"N");
        assert_eq!(sys.size, 0);
        let n2 = serdes_buf_read(&mut sys, &mut cbs, &mut bin_buf, false).unwrap();
        assert_eq!(&bin_buf[..n2], b"DATA");
    }

    #[test]
    fn test_serdes_serialize_deserialize_text_and_binary() {
        // Text mode: newline-delimited JSON
        let mut serdes = VlcPreparserMsgSerdes::open(false).unwrap();
        let mut tx = MockChannel::new();

        // NULL message is a no-op returning Ok(())
        serdes.serialize(None, &mut tx).unwrap();
        assert!(tx.written.is_empty());

        let mut msg = VlcPreparserMsg::init(PreparserMsgType::Req, PreparserMsgReqType::Parse);
        if let VlcPreparserMsgBody::Req(ref mut req) = msg.body {
            req.options = 7;
            req.uri = Some("file:///media/clip \"1\".mkv".to_owned());
        }
        serdes.serialize(Some(&msg), &mut tx).unwrap();
        assert!(tx.written.ends_with(b"\n"));

        let mut rx = MockChannel::from_read_chunks(vec![Ok(tx.written.clone())]);
        let mut decoded =
            VlcPreparserMsg::init(PreparserMsgType::Res, PreparserMsgReqType::Thumbnail);
        serdes.deserialize(&mut decoded, &mut rx).unwrap();
        assert_eq!(decoded, msg);
        serdes.close();

        // Binary mode: NUL delimiter + attachment payload
        let mut bin_serdes = VlcPreparserMsgSerdes::open(true).unwrap();
        let mut bin_tx = MockChannel::new();
        let mut res_msg =
            VlcPreparserMsg::init(PreparserMsgType::Res, PreparserMsgReqType::Parse);
        if let VlcPreparserMsgBody::Res(ref mut res) = res_msg.body {
            res.status = 0;
            res.item_duration = vlc_tick_from_sec(12);
            res.attachments.push(vec![0xDE, 0xAD, 0xBE, 0xEF]);
        }
        bin_serdes.serialize(Some(&res_msg), &mut bin_tx).unwrap();
        let nul_pos = bin_tx.written.iter().position(|&b| b == 0).unwrap();
        assert_eq!(&bin_tx.written[nul_pos + 1..], &[0xDE, 0xAD, 0xBE, 0xEF]);
    }

    #[test]
    fn test_serdes_first_error_wins_and_parse_error() {
        let mut sys = SerdesSys::with_capacity(false, 16);
        sys.set_error(VlcError::NoMem);
        sys.set_error(VlcError::Timeout);
        assert_eq!(sys.error, Some(VlcError::NoMem));

        let mut serdes = VlcPreparserMsgSerdes::open(false).unwrap();
        let mut bad_rx = MockChannel::from_read_chunks(vec![Ok(b"{bad json".to_vec())]);
        let mut msg = VlcPreparserMsg::init(PreparserMsgType::Req, PreparserMsgReqType::Parse);
        let err = serdes.deserialize(&mut msg, &mut bad_rx).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
    }
}
