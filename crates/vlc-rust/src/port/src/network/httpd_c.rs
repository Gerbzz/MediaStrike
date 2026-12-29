//! Pure-Rust port of VideoLAN VLC `src/network/httpd.c` (builtin HTTP/RTSP server).
//!
//! Upstream source: `videolan/vlc` `src/network/httpd.c` (~2140 LOC) and
//! `include/vlc_httpd.h`.
//!
//! # License / Provenance
//! Preserves upstream VLC provenance:
//! Copyright (C) 2004-2006 VLC authors and VideoLAN
//! Copyright (C) 2004-2007 Rémi Denis-Courmont
//! Authors: Laurent Aimar <fenrir@via.ecp.fr>, Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use crate::prelude::*;

use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Client I/O buffer size (matches `HTTPD_CL_BUFSIZE` in `httpd.c`).
#[cfg(windows)]
pub const HTTPD_CL_BUFSIZE: usize = 1_000_000;

/// Client I/O buffer size (matches `HTTPD_CL_BUFSIZE` in `httpd.c`).
#[cfg(not(windows))]
pub const HTTPD_CL_BUFSIZE: usize = 10_000;

/// Maximum incoming request body size accepted by `httpd_ClientRecv` (`65536`).
pub const HTTPD_MAX_BODY_SIZE: usize = 65_536;

/// Default circular stream buffer size (`5_000_000` bytes / 5 MB).
pub const HTTPD_STREAM_BUFFER_SIZE: usize = 5_000_000;

/// Keyframe frame flag (`BLOCK_FLAG_TYPE_I`) checked by `httpd_StreamSend`.
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;

/// Server banner version string used in `OPTIONS` responses.
pub const VLC_HTTPD_VERSION: &str = "4.0.0";

/// Total number of `HttpdMsgType` variants (`HTTPD_MSG_MAX`).
pub const HTTPD_MSG_MAX: usize = 12;

/// HTTP/RTSP message type (`HTTPD_MSG_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum HttpdMsgType {
    #[default]
    None = 0,
    Answer = 1,
    Get = 2,
    Head = 3,
    Post = 4,
    Options = 5,
    Describe = 6,
    Setup = 7,
    Play = 8,
    Pause = 9,
    GetParameter = 10,
    Teardown = 11,
}

impl HttpdMsgType {
    /// Converts this message type to its dispatch table index (`0..HTTPD_MSG_MAX`).
    pub const fn as_index(self) -> usize {
        self as usize
    }

    /// Converts an integer message code into `HttpdMsgType`.
    pub const fn from_index(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(Self::None),
            1 => Some(Self::Answer),
            2 => Some(Self::Get),
            3 => Some(Self::Head),
            4 => Some(Self::Post),
            5 => Some(Self::Options),
            6 => Some(Self::Describe),
            7 => Some(Self::Setup),
            8 => Some(Self::Play),
            9 => Some(Self::Pause),
            10 => Some(Self::GetParameter),
            11 => Some(Self::Teardown),
            _ => None,
        }
    }
}

/// Protocol identifier (`HTTPD_PROTO_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum HttpdProto {
    #[default]
    None = 0,
    /// `HTTP/1.x`
    Http = 1,
    /// `RTSP/1.x`
    Rtsp = 2,
    /// `HTTP/0.x` or unrecognized request line pending parsing.
    Http0 = 3,
}

/// Internal state of an `HttpdClient` connection (`HTTPD_CLIENT_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum HttpdClientState {
    #[default]
    Receiving,
    ReceiveDone,
    Sending,
    SendDone,
    Waiting,
    Dead,
    TlsHsIn,
    TlsHsOut,
}

/// Single HTTP/RTSP header name-value pair (`httpd_header`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct HttpdHeader {
    pub name: String,
    pub value: String,
}

impl HttpdHeader {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }
}

/// Parsed or outgoing HTTP/RTSP message (`httpd_message_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct HttpdMessage {
    pub msg_type: HttpdMsgType,
    pub proto: HttpdProto,
    pub version: u8,
    pub status: u16,
    pub url: Option<String>,
    pub args: Option<Vec<u8>>,
    pub headers: Vec<HttpdHeader>,
    pub body_offset: i64,
    pub body: Vec<u8>,
}

impl HttpdMessage {
    /// Initializes an empty message (`httpd_MsgInit`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets all message fields (`httpd_MsgClean`).
    pub fn clean(&mut self) {
        *self = Self::default();
    }

    /// Looks up a header value case-insensitively (`httpd_MsgGet`).
    pub fn get(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case(name))
            .map(|h| h.value.as_str())
    }

    /// Appends a header (`httpd_MsgAdd`).
    pub fn add(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.headers.push(HttpdHeader::new(name, value));
    }

    /// Serializes the response status line and headers into wire bytes
    /// (mirrors header serialization in `httpd_ClientSend`).
    pub fn serialize_response_header(&self) -> Vec<u8> {
        let reason = httpd_reason_from_code(self.status);
        let proto_prefix = if self.proto == HttpdProto::Http {
            "HTTP/1"
        } else {
            "RTSP/1"
        };
        let mut out = String::with_capacity(128 + self.headers.len() * 32);
        out.push_str(&format!(
            "{proto_prefix}.{} {} {reason}\r\n",
            self.version, self.status
        ));
        for h in &self.headers {
            out.push_str(&h.name);
            out.push_str(": ");
            out.push_str(&h.value);
            out.push_str("\r\n");
        }
        out.push_str("\r\n");
        out.into_bytes()
    }
}

/// Endpoint address metadata exposed to callbacks (`httpd_ClientIP` / `httpd_ServerIP`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ClientEndpointInfo {
    pub peer_addr: Option<SocketAddr>,
    pub local_addr: Option<SocketAddr>,
}

/// Context passed into URL callbacks representing per-client state.
#[derive(Debug, Clone, Default)]
pub struct HttpdClientContext {
    pub stream_mode: bool,
    pub keyframe_wait_to_pass: i64,
    pub endpoint: ClientEndpointInfo,
    pub query_headers: Vec<HttpdHeader>,
}

impl HttpdClientContext {
    pub fn new() -> Self {
        Self {
            stream_mode: false,
            keyframe_wait_to_pass: -1,
            endpoint: ClientEndpointInfo::default(),
            query_headers: Vec::new(),
        }
    }

    /// Returns the client's remote IP string if available (`httpd_ClientIP`).
    pub fn client_ip(&self) -> Option<(String, u16)> {
        self.endpoint
            .peer_addr
            .map(|a| (a.ip().to_string(), a.port()))
    }

    /// Returns the server's local IP string if available (`httpd_ServerIP`).
    pub fn server_ip(&self) -> Option<(String, u16)> {
        self.endpoint
            .local_addr
            .map(|a| (a.ip().to_string(), a.port()))
    }

    /// Looks up a header on the client's active query.
    pub fn query_header(&self, name: &str) -> Option<&str> {
        self.query_headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case(name))
            .map(|h| h.value.as_str())
    }
}

/// Callback signature matching `httpd_callback_t`.
pub type HttpdCallback = Arc<
    dyn Fn(&mut HttpdClientContext, &mut HttpdMessage, &HttpdMessage) -> VlcResult<()>
        + Send
        + Sync,
>;

/// File-fill callback signature matching `httpd_file_callback_t`.
pub type HttpdFileCallback = Arc<dyn Fn(Option<&[u8]>) -> VlcResult<Vec<u8>> + Send + Sync>;

/// CGI-style handler callback signature matching `httpd_handler_callback_t`.
pub type HttpdHandlerCallback = Arc<
    dyn Fn(&str, Option<&[u8]>, HttpdMsgType, &[u8], &str) -> VlcResult<Vec<u8>> + Send + Sync,
>;

/// Status reason table matching `http_reason[]` in `httpd.c` (sorted by code).
const HTTP_REASON_TABLE: &[(u16, &str)] = &[
    (200, "OK"),
    (301, "Moved permanently"),
    (401, "Unauthorized"),
    (403, "Forbidden"),
    (404, "Not found"),
    (405, "Method not allowed"),
    (454, "Session not found"),
    (455, "Method not valid in this State"),
    (456, "Header field not valid for resource"),
    (457, "Invalid range"),
    (459, "Aggregate operation not allowed"),
    (460, "Non-aggregate operation not allowed"),
    (461, "Unsupported transport"),
    (500, "Internal server error"),
    (501, "Not implemented"),
    (503, "Service unavailable"),
    (505, "Protocol version not supported"),
    (551, "Option not supported"),
];

const FALLBACK_REASONS: [&str; 5] = [
    "Continue",
    "OK",
    "Found",
    "Client error",
    "Server error",
];

/// Returns the HTTP/RTSP reason phrase for a status code (`httpd_ReasonFromCode`).
pub fn httpd_reason_from_code(code: u16) -> &'static str {
    if let Ok(idx) = HTTP_REASON_TABLE.binary_search_by_key(&code, |&(c, _)| c) {
        return HTTP_REASON_TABLE[idx].1;
    }
    if (100..600).contains(&code) {
        return FALLBACK_REASONS[((code / 100) - 1) as usize];
    }
    "Unknown"
}

/// Encodes XML special characters (`vlc_xml_encode`).
pub fn xml_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Builds the XHTML error document returned by `httpd_HtmlError`.
pub fn httpd_html_error(code: u16, url: Option<&str>) -> String {
    let errname = httpd_reason_from_code(code);
    let url_part = match url {
        Some(u) => format!(" ({})", xml_encode(u)),
        None => " ()".to_string(),
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"ascii\" ?>\n\
         <!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.0 Strict//EN\"\
         \"http://www.w3.org/TR/xhtml10/DTD/xhtml10strict.dtd\">\n\
         <html lang=\"en\">\n\
         <head>\n\
         <title>{errname}</title>\n\
         </head>\n\
         <body>\n\
         <h1>{code} {errname}{url_part}</h1>\n\
         <hr />\n\
         <a href=\"http://www.videolan.org\">VideoLAN</a>\n\
         </body>\n\
         </html>\n"
    )
}

/// Maps a URL file extension to a MIME type (`vlc_mime_Ext2Mime` equivalent).
pub fn ext_to_mime(url: &str) -> &'static str {
    let path = url.split('?').next().unwrap_or(url);
    let ext = match path.rsplit('.').next() {
        Some(e) if path.contains('.') => e,
        _ => return "application/octet-stream",
    };
    match ext.to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html",
        "css" => "text/css",
        "js" | "mjs" => "application/javascript",
        "json" => "application/json",
        "xml" => "application/xml",
        "txt" => "text/plain",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "mp3" => "audio/mpeg",
        "ogg" | "oga" => "audio/ogg",
        "ogv" => "video/ogg",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "ts" => "video/mp2t",
        "m3u8" => "application/vnd.apple.mpegurl",
        "mpd" => "application/dash+xml",
        "asf" => "video/x-ms-asf-stream",
        "avi" => "video/x-msvideo",
        "mkv" => "video/x-matroska",
        _ => "application/octet-stream",
    }
}

/// Decodes a standard Base64 string (`vlc_b64_decode` equivalent).
pub fn base64_decode(input: &str) -> Option<Vec<u8>> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }

    let bytes: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if bytes.is_empty() || bytes.len() % 4 != 0 {
        return None;
    }

    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    for chunk in bytes.chunks_exact(4) {
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        out.push((a << 2) | (b >> 4));

        if chunk[2] != b'=' {
            let c = val(chunk[2])?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3])?;
                out.push((c << 6) | d);
            }
        } else if chunk[3] != b'=' {
            return None;
        }
    }
    Some(out)
}

/// Verifies HTTP Basic authentication (`httpdAuthOk`).
pub fn httpd_auth_ok(user: &str, pass: &str, auth_header: Option<&str>) -> bool {
    if user.is_empty() && pass.is_empty() {
        return true;
    }
    let Some(raw) = auth_header else {
        return false;
    };
    if raw.len() < 5 || !raw[..5].eq_ignore_ascii_case("BASIC") {
        return false;
    }
    let b64 = raw[5..].trim_start_matches(' ');
    let Some(decoded) = base64_decode(b64) else {
        return false;
    };
    let Ok(creds) = String::from_utf8(decoded) else {
        return false;
    };
    let Some((given_user, given_pass)) = creds.split_once(':') else {
        return false;
    };
    given_user == user && given_pass == pass
}

/// Method lookup table matching `msg_type[]` in `httpd.c`.
const MSG_TYPE_TABLE: &[(&str, HttpdMsgType, HttpdProto)] = &[
    ("OPTIONS", HttpdMsgType::Options, HttpdProto::Rtsp),
    ("DESCRIBE", HttpdMsgType::Describe, HttpdProto::Rtsp),
    ("SETUP", HttpdMsgType::Setup, HttpdProto::Rtsp),
    ("PLAY", HttpdMsgType::Play, HttpdProto::Rtsp),
    ("PAUSE", HttpdMsgType::Pause, HttpdProto::Rtsp),
    ("GET_PARAMETER", HttpdMsgType::GetParameter, HttpdProto::Rtsp),
    ("TEARDOWN", HttpdMsgType::Teardown, HttpdProto::Rtsp),
    ("GET", HttpdMsgType::Get, HttpdProto::Http),
    ("HEAD", HttpdMsgType::Head, HttpdProto::Http),
    ("POST", HttpdMsgType::Post, HttpdProto::Http),
];

/// Registered URL route and its per-method callbacks (`httpd_url_t`).
pub struct HttpdUrl {
    host: Option<Weak<HttpdHostInner>>,
    pub url: String,
    pub user: String,
    pub password: String,
    catches: Mutex<[Option<HttpdCallback>; HTTPD_MSG_MAX]>,
}

impl HttpdUrl {
    /// Creates a standalone `HttpdUrl` (or registered via `HttpdHost::url_new`).
    pub fn standalone(
        url: impl Into<String>,
        user: Option<&str>,
        password: Option<&str>,
    ) -> Self {
        Self {
            host: None,
            url: url.into(),
            user: user.unwrap_or("").to_string(),
            password: password.unwrap_or("").to_string(),
            catches: Mutex::new(std::array::from_fn(|_| None)),
        }
    }

    /// Registers a callback for a given message type (`httpd_UrlCatch`).
    pub fn catch(&self, msg_type: HttpdMsgType, cb: HttpdCallback) -> VlcResult<()> {
        let mut catches = self
            .catches
            .lock()
            .map_err(|_| VlcError::Generic("url lock poisoned".into()))?;
        catches[msg_type.as_index()] = Some(cb);
        Ok(())
    }

    /// Invokes the callback registered for `query.msg_type` (`httpd_UrlCatchCall`).
    pub fn call(
        &self,
        ctx: &mut HttpdClientContext,
        answer: &mut HttpdMessage,
        query: &HttpdMessage,
    ) -> VlcResult<()> {
        let cb = {
            let catches = self
                .catches
                .lock()
                .map_err(|_| VlcError::Generic("url lock poisoned".into()))?;
            catches[query.msg_type.as_index()].clone()
        };
        match cb {
            Some(func) => func(ctx, answer, query),
            None => Err(VlcError::Generic("no callback for message type".into())),
        }
    }

    /// Unregisters this URL from its parent host if attached (`httpd_UrlDelete`).
    pub fn delete(&self) {
        if let Some(weak) = &self.host {
            if let Some(host) = weak.upgrade() {
                host.remove_url(&self.url);
            }
        }
    }
}

impl Drop for HttpdUrl {
    fn drop(&mut self) {
        self.delete();
    }
}

/// Static/generated file handler (`httpd_file_t`).
pub struct HttpdFile {
    pub url: Arc<HttpdUrl>,
    pub mime: String,
    pf_fill: HttpdFileCallback,
}

impl HttpdFile {
    /// Registers a new file resource on `host` (`httpd_FileNew`).
    pub fn new(
        host: &HttpdHost,
        url: &str,
        mime: Option<&str>,
        user: Option<&str>,
        password: Option<&str>,
        pf_fill: HttpdFileCallback,
    ) -> VlcResult<Arc<Self>> {
        let resolved_mime = match mime {
            Some(m) if !m.is_empty() => m.to_string(),
            _ => ext_to_mime(url).to_string(),
        };
        let url_entry = host.url_new(url, user, password)?;
        let file = Arc::new(Self {
            url: Arc::clone(&url_entry),
            mime: resolved_mime,
            pf_fill,
        });

        for msg in [HttpdMsgType::Head, HttpdMsgType::Get, HttpdMsgType::Post] {
            let f = Arc::clone(&file);
            url_entry.catch(
                msg,
                Arc::new(move |ctx, answer, query| f.handle_callback(ctx, answer, query)),
            )?;
        }

        Ok(file)
    }

    /// Executes the file callback (`httpd_FileCallBack`).
    pub fn handle_callback(
        &self,
        ctx: &mut HttpdClientContext,
        answer: &mut HttpdMessage,
        query: &HttpdMessage,
    ) -> VlcResult<()> {
        answer.proto = HttpdProto::Http;
        answer.version = 1;
        answer.msg_type = HttpdMsgType::Answer;
        answer.status = 200;

        answer.add("Content-type", &self.mime);
        answer.add("Cache-Control", "no-cache");

        let body = (self.pf_fill)(query.args.as_deref())?;
        if query.msg_type != HttpdMsgType::Head {
            answer.body = body;
        } else {
            answer.body.clear();
        }

        if ctx.query_header("Connection").is_some() || query.get("Connection").is_some() {
            answer.add("Connection", "close");
        }
        answer.add("Content-Length", answer.body.len().to_string());
        Ok(())
    }
}

/// CGI-style raw HTTP handler (`httpd_handler_t`).
pub struct HttpdHandler {
    pub url: Arc<HttpdUrl>,
    pf_fill: HttpdHandlerCallback,
}

impl HttpdHandler {
    /// Registers a new handler on `host` (`httpd_HandlerNew`).
    pub fn new(
        host: &HttpdHost,
        url: &str,
        user: Option<&str>,
        password: Option<&str>,
        pf_fill: HttpdHandlerCallback,
    ) -> VlcResult<Arc<Self>> {
        let url_entry = host.url_new(url, user, password)?;
        let handler = Arc::new(Self {
            url: Arc::clone(&url_entry),
            pf_fill,
        });

        for msg in [HttpdMsgType::Head, HttpdMsgType::Get, HttpdMsgType::Post] {
            let h = Arc::clone(&handler);
            url_entry.catch(
                msg,
                Arc::new(move |ctx, answer, query| h.handle_callback(ctx, answer, query)),
            )?;
        }

        Ok(handler)
    }

    /// Executes the CGI handler callback (`httpd_HandlerCallBack`).
    pub fn handle_callback(
        &self,
        ctx: &mut HttpdClientContext,
        answer: &mut HttpdMessage,
        query: &HttpdMessage,
    ) -> VlcResult<()> {
        answer.proto = HttpdProto::None;
        answer.msg_type = HttpdMsgType::Answer;
        answer.status = 0;

        let remote_addr = ctx
            .client_ip()
            .map(|(ip, _)| ip)
            .unwrap_or_default();
        let req_url = query.url.as_deref().unwrap_or("");

        let raw = (self.pf_fill)(
            req_url,
            query.args.as_deref(),
            query.msg_type,
            &query.body,
            &remote_addr,
        );

        let mut payload = match raw {
            Ok(data) if !data.is_empty() => data,
            _ => {
                let msg = "Internal Server Error";
                answer.body = format!(
                    "HTTP/1.0 500 \r\nContent-Length: {}\r\n\r\n{msg}",
                    msg.len()
                )
                .into_bytes();
                return Ok(());
            }
        };

        if query.msg_type == HttpdMsgType::Head {
            if let Some(pos) = find_subslice(&payload, b"\r\n\r\n") {
                payload.truncate(pos + 4);
            }
        }

        if !payload.starts_with(b"HTTP/1.") {
            let (status, rest): (u16, &[u8]) = if payload.starts_with(b"Status: ") {
                let after = &payload[8..];
                let line_end = after
                    .iter()
                    .position(|&b| b == b'\r' || b == b'\n')
                    .unwrap_or(after.len());
                let code_str = String::from_utf8_lossy(&after[..line_end]);
                let parsed = code_str.trim().parse::<u16>().unwrap_or(200);
                let mut skip = 8 + line_end;
                if skip < payload.len() && payload[skip] == b'\r' {
                    skip += 1;
                }
                if skip < payload.len() && payload[skip] == b'\n' {
                    skip += 1;
                }
                (parsed, &payload[skip..])
            } else {
                (200, payload.as_slice())
            };

            let reason = httpd_reason_from_code(status);
            let mut full = format!("HTTP/1.0 {status:03} {reason}\r\n").into_bytes();
            full.extend_from_slice(rest);
            payload = full;
        }

        answer.body = payload;
        Ok(())
    }
}

/// HTTP/RTSP 301 redirect resource (`httpd_redirect_t`).
pub struct HttpdRedirect {
    pub url: Arc<HttpdUrl>,
    pub dst: String,
}

impl HttpdRedirect {
    /// Registers a 301 redirect from `url_src` to `url_dst` (`httpd_RedirectNew`).
    pub fn new(host: &HttpdHost, url_dst: &str, url_src: &str) -> VlcResult<Arc<Self>> {
        let url_entry = host.url_new(url_src, None, None)?;
        let rdir = Arc::new(Self {
            url: Arc::clone(&url_entry),
            dst: url_dst.to_string(),
        });

        for msg in [
            HttpdMsgType::Head,
            HttpdMsgType::Get,
            HttpdMsgType::Post,
            HttpdMsgType::Describe,
        ] {
            let r = Arc::clone(&rdir);
            url_entry.catch(
                msg,
                Arc::new(move |ctx, answer, query| r.handle_callback(ctx, answer, query)),
            )?;
        }

        Ok(rdir)
    }

    /// Generates the 301 redirect response (`httpd_RedirectCallBack`).
    pub fn handle_callback(
        &self,
        ctx: &mut HttpdClientContext,
        answer: &mut HttpdMessage,
        query: &HttpdMessage,
    ) -> VlcResult<()> {
        answer.proto = HttpdProto::Http;
        answer.version = 1;
        answer.msg_type = HttpdMsgType::Answer;
        answer.status = 301;

        answer.body = httpd_html_error(301, Some(&self.dst)).into_bytes();
        answer.add("Location", &self.dst);
        answer.add("Content-Length", answer.body.len().to_string());

        if ctx.query_header("Connection").is_some() || query.get("Connection").is_some() {
            answer.add("Connection", "close");
        }
        Ok(())
    }
}

struct HttpdStreamInner {
    mime: String,
    header: Vec<u8>,
    has_keyframes: bool,
    last_keyframe_seen_pos: i64,
    buffer: Vec<u8>,
    buffer_pos: i64,
    buffer_last_pos: i64,
    http_headers: Vec<HttpdHeader>,
}

/// Circular-buffered streaming endpoint (`httpd_stream_t`).
pub struct HttpdStream {
    pub url: Arc<HttpdUrl>,
    inner: Mutex<HttpdStreamInner>,
}

impl HttpdStream {
    /// Creates a new stream registered on `host` with the default 5 MB ring buffer (`httpd_StreamNew`).
    pub fn new(
        host: &HttpdHost,
        url: &str,
        mime: Option<&str>,
        user: Option<&str>,
        password: Option<&str>,
    ) -> VlcResult<Arc<Self>> {
        Self::with_buffer_size(host, url, mime, user, password, HTTPD_STREAM_BUFFER_SIZE)
    }

    /// Creates a new stream with an explicit circular buffer size (must be > 0).
    pub fn with_buffer_size(
        host: &HttpdHost,
        url: &str,
        mime: Option<&str>,
        user: Option<&str>,
        password: Option<&str>,
        buffer_size: usize,
    ) -> VlcResult<Arc<Self>> {
        if buffer_size == 0 {
            return Err(VlcError::InvalidArg("stream buffer_size must be > 0".into()));
        }
        let resolved_mime = match mime {
            Some(m) if !m.is_empty() => m.to_string(),
            _ => ext_to_mime(url).to_string(),
        };
        let url_entry = host.url_new(url, user, password)?;
        let stream = Arc::new(Self {
            url: Arc::clone(&url_entry),
            inner: Mutex::new(HttpdStreamInner {
                mime: resolved_mime,
                header: Vec::new(),
                has_keyframes: false,
                last_keyframe_seen_pos: 0,
                buffer: vec![0u8; buffer_size],
                // Initialized to 1 so i_body_offset can never be 0 during active streaming.
                buffer_pos: 1,
                buffer_last_pos: 1,
                http_headers: Vec::new(),
            }),
        });

        for msg in [HttpdMsgType::Head, HttpdMsgType::Get, HttpdMsgType::Post] {
            let s = Arc::clone(&stream);
            url_entry.catch(
                msg,
                Arc::new(move |ctx, answer, query| s.handle_callback(ctx, answer, query)),
            )?;
        }

        Ok(stream)
    }

    /// Sets the stream initialization header sent at the start of each connection (`httpd_StreamHeader`).
    pub fn set_header(&self, data: &[u8]) -> VlcResult<()> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("stream lock poisoned".into()))?;
        inner.header = data.to_vec();
        Ok(())
    }

    /// Appends raw bytes into the circular ring buffer (`httpd_AppendData`).
    fn append_data(inner: &mut HttpdStreamInner, data: &[u8]) {
        let buf_len = inner.buffer.len();
        let mut pos = (inner.buffer_pos as usize) % buf_len;
        let mut remaining = data;
        while !remaining.is_empty() {
            let copy_len = remaining.len().min(buf_len - pos);
            inner.buffer[pos..pos + copy_len].copy_from_slice(&remaining[..copy_len]);
            pos = (pos + copy_len) % buf_len;
            remaining = &remaining[copy_len..];
        }
        inner.buffer_pos += data.len() as i64;
    }

    /// Pushes a media frame into the circular stream buffer (`httpd_StreamSend`).
    pub fn send(&self, frame: &VlcFrame) -> VlcResult<()> {
        if frame.data.is_empty() {
            return Ok(());
        }
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("stream lock poisoned".into()))?;
        inner.buffer_last_pos = inner.buffer_pos;
        if (frame.flags & BLOCK_FLAG_TYPE_I) != 0 {
            inner.has_keyframes = true;
            inner.last_keyframe_seen_pos = inner.buffer_pos;
        }
        Self::append_data(&mut inner, &frame.data);
        Ok(())
    }

    /// Replaces custom HTTP headers attached to stream responses (`httpd_StreamSetHTTPHeaders`).
    pub fn set_http_headers(&self, headers: &[HttpdHeader]) -> VlcResult<()> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("stream lock poisoned".into()))?;
        inner.http_headers = headers.to_vec();
        Ok(())
    }

    /// Produces either the initial HTTP stream response or the next circular buffer chunk
    /// (`httpd_StreamCallBack`).
    pub fn handle_callback(
        &self,
        ctx: &mut HttpdClientContext,
        answer: &mut HttpdMessage,
        query: &HttpdMessage,
    ) -> VlcResult<()> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("stream lock poisoned".into()))?;

        if answer.body_offset > 0 {
            if answer.body_offset >= inner.buffer_pos {
                return Err(VlcError::Generic("no stream data available yet".into()));
            }

            if ctx.keyframe_wait_to_pass >= 0 {
                if inner.last_keyframe_seen_pos <= ctx.keyframe_wait_to_pass {
                    return Err(VlcError::Generic("waiting for next keyframe".into()));
                }
                answer.body_offset = inner.last_keyframe_seen_pos;
                ctx.keyframe_wait_to_pass = -1;
            }

            let buf_size = inner.buffer.len() as i64;
            if answer.body_offset + buf_size < inner.buffer_pos {
                // Client fell behind the ring buffer; jump to latest write boundary.
                answer.body_offset = inner.buffer_last_pos;
            }

            let pos = (answer.body_offset as usize) % inner.buffer.len();
            let mut write_len = inner.buffer_pos - answer.body_offset;
            if write_len > HTTPD_CL_BUFSIZE as i64 {
                write_len = HTTPD_CL_BUFSIZE as i64;
            } else if write_len <= 0 {
                return Err(VlcError::Generic("no stream data available".into()));
            }

            let contig = (inner.buffer.len() - pos) as i64;
            let chunk_len = write_len.min(contig) as usize;

            answer.proto = HttpdProto::Http;
            answer.version = 0;
            answer.msg_type = HttpdMsgType::Answer;
            answer.body = inner.buffer[pos..pos + chunk_len].to_vec();
            answer.body_offset += chunk_len as i64;
            return Ok(());
        }

        answer.proto = HttpdProto::Http;
        answer.version = 0;
        answer.msg_type = HttpdMsgType::Answer;
        answer.status = 200;

        let mut has_content_type = false;
        let mut has_cache_control = false;
        for h in &inner.http_headers {
            if !h.name.eq_ignore_ascii_case("Content-Length") {
                answer.add(&h.name, &h.value);
                if h.name.eq_ignore_ascii_case("Content-Type") {
                    has_content_type = true;
                } else if h.name.eq_ignore_ascii_case("Cache-Control") {
                    has_cache_control = true;
                }
            }
        }

        if query.msg_type != HttpdMsgType::Head {
            ctx.stream_mode = true;
            if !inner.header.is_empty() {
                answer.body = inner.header.clone();
            }
            answer.body_offset = inner.buffer_last_pos;
            ctx.keyframe_wait_to_pass = if inner.has_keyframes {
                inner.last_keyframe_seen_pos
            } else {
                -1
            };
        } else {
            answer.add("Content-Length", "0");
            answer.body_offset = 0;
        }

        if inner.mime == "video/x-ms-asf-stream" {
            answer.add("Content-type", "application/octet-stream");
            answer.add("Server", "Cougar 4.1.0.3921");
            answer.add("Pragma", "no-cache");
            answer.add("Pragma", "client-id=16384");
            answer.add("Pragma", "features=\"broadcast\"");

            let xplaystream = query.headers.iter().any(|h| {
                h.name.eq_ignore_ascii_case("Pragma") && h.value.contains("xPlayStrm=1")
            });
            if !xplaystream {
                answer.body_offset = 0;
            }
        } else if !has_content_type {
            answer.add("Content-type", &inner.mime);
        }

        if !has_cache_control {
            answer.add("Cache-Control", "no-cache");
        }
        answer.add("Connection", "close");
        Ok(())
    }
}

/// Per-connection HTTP/RTSP client protocol state machine (`httpd_client_t`).
pub struct HttpdClient {
    pub state: HttpdClientState,
    pub matched_url: Option<Arc<HttpdUrl>>,
    pub ctx: HttpdClientContext,
    pub timeout_date: VlcTick,
    pub query: HttpdMessage,
    pub answer: HttpdMessage,
    recv_buf: Vec<u8>,
    expected_body_len: usize,
    send_buf: Vec<u8>,
    send_pos: usize,
    need_build_answer_header: bool,
    immediate_raw_reply: Vec<u8>,
}

impl HttpdClient {
    /// Creates a new client in `Receiving` state (`httpd_ClientNew`).
    pub fn new(endpoint: ClientEndpointInfo, timeout_date: VlcTick) -> Self {
        Self {
            state: HttpdClientState::Receiving,
            matched_url: None,
            ctx: HttpdClientContext {
                stream_mode: false,
                keyframe_wait_to_pass: -1,
                endpoint,
                query_headers: Vec::new(),
            },
            timeout_date,
            query: HttpdMessage::new(),
            answer: HttpdMessage::new(),
            recv_buf: Vec::new(),
            expected_body_len: 0,
            send_buf: Vec::new(),
            send_pos: 0,
            need_build_answer_header: false,
            immediate_raw_reply: Vec::new(),
        }
    }

    /// Takes any immediate error bytes generated during parsing (e.g., 505 / 413).
    pub fn take_immediate_reply(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.immediate_raw_reply)
    }

    /// Feeds incoming bytes incrementally into the parser (`httpd_ClientRecv`).
    /// Returns `true` if progress was made (to refresh the client timeout).
    pub fn feed_bytes(&mut self, incoming: &[u8]) -> bool {
        if incoming.is_empty() || self.state != HttpdClientState::Receiving {
            return false;
        }
        let mut idx = 0;
        let mut progressed = false;

        while idx < incoming.len() && self.state == HttpdClientState::Receiving {
            let b = incoming[idx];
            idx += 1;
            progressed = true;

            if self.query.proto == HttpdProto::None && self.recv_buf.is_empty() {
                if !matches!(b, b'\r' | b'\n' | b'\t' | b' ') {
                    self.recv_buf.push(b);
                }
                continue;
            }

            if self.query.proto == HttpdProto::None {
                self.recv_buf.push(b);
                if self.recv_buf.len() >= 7 {
                    if self.recv_buf.starts_with(b"HTTP/1.") {
                        self.query.proto = HttpdProto::Http;
                        self.query.msg_type = HttpdMsgType::Answer;
                    } else if self.recv_buf.starts_with(b"RTSP/1.") {
                        self.query.proto = HttpdProto::Rtsp;
                        self.query.msg_type = HttpdMsgType::Answer;
                    } else {
                        self.query.proto = HttpdProto::Http0;
                        self.query.msg_type = HttpdMsgType::None;
                    }
                }
                continue;
            }

            if self.expected_body_len != 0 {
                self.query.body.push(b);
                if self.query.body.len() >= self.expected_body_len {
                    self.state = HttpdClientState::ReceiveDone;
                }
                continue;
            }

            self.recv_buf.push(b);

            if self.query.proto == HttpdProto::Http0 && b == b'\n' {
                self.parse_request_line_proto();
                if self.state == HttpdClientState::Dead {
                    break;
                }
            }

            if self.recv_buf.ends_with(b"\n\n") || self.recv_buf.ends_with(b"\r\n\r\n") {
                self.finish_header_block();
            }
        }

        progressed
    }

    /// Handles EOF from the remote peer (`i_len == 0` in `httpd_ClientRecv`).
    pub fn handle_eof(&mut self) {
        if self.query.proto != HttpdProto::None && self.query.msg_type != HttpdMsgType::None {
            self.state = HttpdClientState::ReceiveDone;
        } else {
            self.state = HttpdClientState::Dead;
        }
    }

    fn parse_request_line_proto(&mut self) {
        let line = &self.recv_buf;
        let Some(first_sp) = line.iter().position(|&c| c == b' ') else {
            self.state = HttpdClientState::Dead;
            return;
        };
        let mut pos = first_sp + 1;
        while pos < line.len() && line[pos] == b' ' {
            pos += 1;
        }
        let Some(rel_sp) = line[pos..].iter().position(|&c| c == b' ') else {
            self.state = HttpdClientState::Dead;
            return;
        };
        pos += rel_sp + 1;
        while pos < line.len() && line[pos] == b' ' {
            pos += 1;
        }
        let rest = &line[pos..];
        if rest.len() < 7 {
            self.state = HttpdClientState::Dead;
            return;
        }
        if rest.starts_with(b"HTTP/1.") {
            self.query.proto = HttpdProto::Http;
            self.query.version = parse_leading_u8(&rest[7..]);
        } else if rest.starts_with(b"RTSP/1.") {
            self.query.proto = HttpdProto::Rtsp;
            self.query.version = parse_leading_u8(&rest[7..]);
        } else if rest.starts_with(b"HTTP/") {
            self.immediate_raw_reply
                .extend_from_slice(b"HTTP/1.1 505 Unknown HTTP version\r\n\r\n");
            self.state = HttpdClientState::Dead;
        } else if rest.starts_with(b"RTSP/") {
            self.immediate_raw_reply
                .extend_from_slice(b"RTSP/1.0 505 Unknown RTSP version\r\n\r\n");
            self.state = HttpdClientState::Dead;
        } else {
            self.state = HttpdClientState::Dead;
        }
    }

    fn finish_header_block(&mut self) {
        let raw = String::from_utf8_lossy(&self.recv_buf).into_owned();
        let mut lines = raw.split('\n');
        let first_line = lines.next().unwrap_or("").trim_end_matches('\r');

        if self.query.msg_type == HttpdMsgType::Answer {
            if first_line.len() > 8 {
                let code_part = first_line[8..].trim_start_matches(' ');
                let digits: String = code_part
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect();
                self.query.status = digits.parse::<u16>().unwrap_or(0);
            }
        } else {
            self.query.msg_type = HttpdMsgType::None;
            let mut after_method: Option<&str> = None;
            for &(name, msg_t, proto_t) in MSG_TYPE_TABLE {
                if self.query.proto == proto_t
                    && first_line.starts_with(name)
                    && first_line.as_bytes().get(name.len()) == Some(&b' ')
                {
                    self.query.msg_type = msg_t;
                    after_method = Some(&first_line[name.len() + 1..]);
                    break;
                }
            }

            if let Some(rest) = after_method {
                let trimmed = rest.trim_start_matches(' ');
                let uri_token = trimmed.split(' ').next().unwrap_or("");
                let stripped = strip_scheme_and_authority(uri_token, self.query.proto);
                if self.query.url.is_none() {
                    if let Some((path, args)) = stripped.split_once('?') {
                        self.query.url = Some(path.to_string());
                        self.query.args = Some(args.as_bytes().to_vec());
                    } else {
                        self.query.url = Some(stripped.to_string());
                    }
                }
            } else if first_line.contains("HTTP/1.") {
                self.query.proto = HttpdProto::Http;
            } else if first_line.contains("RTSP/1.") {
                self.query.proto = HttpdProto::Rtsp;
            }
        }

        for raw_line in lines {
            let line = raw_line.trim_end_matches('\r');
            if line.is_empty() {
                continue;
            }
            if let Some((name, val)) = line.split_once(':') {
                let val_trimmed = val.trim_start_matches(' ');
                self.query.add(name, val_trimmed);
                if name.eq_ignore_ascii_case("Content-Length") {
                    self.expected_body_len = val_trimmed.trim().parse::<usize>().unwrap_or(0);
                }
            }
        }

        self.ctx.query_headers = self.query.headers.clone();

        if self.expected_body_len != 0 {
            self.recv_buf.clear();
            if self.expected_body_len < HTTPD_MAX_BODY_SIZE {
                self.query.body.reserve(self.expected_body_len);
            } else {
                match self.query.proto {
                    HttpdProto::Http => self
                        .immediate_raw_reply
                        .extend_from_slice(b"HTTP/1.1 413 Request Entity Too Large\r\n\r\n"),
                    HttpdProto::Rtsp => self
                        .immediate_raw_reply
                        .extend_from_slice(b"RTSP/1.0 413 Request Entity Too Large\r\n\r\n"),
                    _ => {}
                }
                self.state = HttpdClientState::Dead;
            }
        } else {
            self.state = HttpdClientState::ReceiveDone;
        }
    }

    /// Dispatches a completed request in `ReceiveDone` against `urls` (mirrors `httpdLoop`).
    pub fn process_receive_done(&mut self, urls: &[Arc<HttpdUrl>]) {
        if self.state != HttpdClientState::ReceiveDone {
            return;
        }
        self.answer.clean();

        match self.query.msg_type {
            HttpdMsgType::Answer => {
                self.matched_url = None;
                self.state = HttpdClientState::Dead;
            }
            HttpdMsgType::Options => {
                self.answer.msg_type = HttpdMsgType::Answer;
                self.answer.proto = self.query.proto;
                self.answer.status = 200;
                self.answer.add("Server", format!("VLC/{VLC_HTTPD_VERSION}"));
                self.answer.add("Content-Length", "0");

                match self.query.proto {
                    HttpdProto::Http => {
                        self.answer.version = 1;
                        self.answer.add("Allow", "GET,HEAD,POST,OPTIONS");
                    }
                    HttpdProto::Rtsp => {
                        self.answer.version = 0;
                        if let Some(cseq) = self.query.get("Cseq").map(str::to_owned) {
                            self.answer.add("Cseq", cseq);
                        }
                        if let Some(ts) = self.query.get("Timestamp").map(str::to_owned) {
                            self.answer.add("Timestamp", ts);
                        }
                        if let Some(req) = self.query.get("Require").map(str::to_owned) {
                            self.answer.status = 551;
                            self.answer.add("Unsupported", req);
                        }
                        self.answer.add(
                            "Public",
                            "DESCRIBE,SETUP,TEARDOWN,PLAY,PAUSE,GET_PARAMETER",
                        );
                    }
                    _ => {}
                }

                if self.query.get("Connection").is_some() {
                    self.answer.add("Connection", "close");
                }
                self.need_build_answer_header = true;
                self.state = HttpdClientState::Sending;
            }
            HttpdMsgType::None => {
                if self.query.proto == HttpdProto::None {
                    self.matched_url = None;
                    self.state = HttpdClientState::Dead;
                } else {
                    self.answer.proto = self.query.proto;
                    self.answer.msg_type = HttpdMsgType::Answer;
                    self.answer.version = 0;
                    self.answer.status = 501;
                    self.answer.body = httpd_html_error(501, None).into_bytes();
                    self.answer
                        .add("Content-Length", self.answer.body.len().to_string());
                    self.answer.add("Connection", "close");
                    self.need_build_answer_header = true;
                    self.state = HttpdClientState::Sending;
                }
            }
            _ => {
                let mut auth_failed = false;
                let mut answered = false;
                let req_url = self.query.url.as_deref().unwrap_or("");
                let auth_hdr = self.query.get("Authorization").map(str::to_owned);

                for url in urls {
                    if url.url != req_url {
                        continue;
                    }
                    if !httpd_auth_ok(&url.user, &url.password, auth_hdr.as_deref()) {
                        auth_failed = true;
                        break;
                    }
                    if url.call(&mut self.ctx, &mut self.answer, &self.query).is_ok() {
                        self.need_build_answer_header = self.answer.proto != HttpdProto::None;
                        if self.matched_url.is_none() {
                            self.matched_url = Some(Arc::clone(url));
                        }
                        answered = true;
                        break;
                    }
                }

                if !answered {
                    self.answer.proto = self.query.proto;
                    self.answer.msg_type = HttpdMsgType::Answer;
                    self.answer.version = 0;
                    if auth_failed {
                        self.answer
                            .add("WWW-Authenticate", "Basic realm=\"VLC stream\"");
                        self.answer.status = 401;
                    } else {
                        self.answer.status = 404;
                    }
                    self.answer.body =
                        httpd_html_error(self.answer.status, self.query.url.as_deref())
                            .into_bytes();
                    self.answer
                        .add("Content-Length", self.answer.body.len().to_string());
                    self.answer.add("Content-Type", "text/html");
                    if self.query.get("Connection").is_some() {
                        self.answer.add("Connection", "close");
                    }
                    self.need_build_answer_header = true;
                }
                self.state = HttpdClientState::Sending;
            }
        }
    }

    /// Prepares the next chunk of outbound bytes (`httpd_ClientSend` / `HTTPD_CLIENT_WAITING`).
    pub fn next_send_chunk(&mut self) -> &[u8] {
        if self.state == HttpdClientState::Waiting {
            self.poll_waiting();
        }
        if self.state != HttpdClientState::Sending {
            return &[];
        }
        if self.send_pos >= self.send_buf.len() {
            if self.need_build_answer_header {
                self.send_buf = self.answer.serialize_response_header();
                self.send_pos = 0;
                self.need_build_answer_header = false;
            } else {
                if self.answer.body.is_empty() && self.answer.body_offset > 0 {
                    let offset = self.answer.body_offset;
                    self.answer.clean();
                    self.answer.body_offset = offset;
                    if let Some(url) = &self.matched_url {
                        let _ = url.call(&mut self.ctx, &mut self.answer, &self.query);
                    }
                }
                if !self.answer.body.is_empty() {
                    self.send_buf = std::mem::take(&mut self.answer.body);
                    self.send_pos = 0;
                } else {
                    self.finish_send();
                    return &[];
                }
            }
        }
        &self.send_buf[self.send_pos..]
    }

    /// Advances the outbound cursor after `written` bytes were sent.
    pub fn advance_send(&mut self, written: usize) {
        self.send_pos = (self.send_pos + written).min(self.send_buf.len());
        if self.send_pos >= self.send_buf.len() {
            if !self.answer.body.is_empty() {
                self.send_buf = std::mem::take(&mut self.answer.body);
                self.send_pos = 0;
            } else {
                self.finish_send();
            }
        }
    }

    /// Drains all currently queued outbound bytes into a `Vec<u8>` (convenient for testing/keep-alive).
    pub fn drain_send_bytes(&mut self) -> Vec<u8> {
        let mut out = Vec::new();
        while self.state == HttpdClientState::Sending {
            let chunk = self.next_send_chunk().to_vec();
            if chunk.is_empty() {
                break;
            }
            out.extend_from_slice(&chunk);
            self.advance_send(chunk.len());
        }
        out
    }

    fn finish_send(&mut self) {
        self.state = HttpdClientState::SendDone;
        self.process_send_done();
    }

    /// Transitions `SendDone` -> `Receiving`, `Dead`, or `Waiting` (mirrors `httpdLoop`).
    pub fn process_send_done(&mut self) {
        if self.state != HttpdClientState::SendDone {
            return;
        }
        if !self.ctx.stream_mode || self.answer.body_offset == 0 {
            self.matched_url = None;
            let do_close = if self.query.proto != HttpdProto::Http || self.query.version > 0 {
                self.answer
                    .get("Connection")
                    .is_some_and(|v| v.eq_ignore_ascii_case("close"))
            } else {
                true
            };

            if !do_close {
                self.query.clean();
                self.recv_buf.clear();
                self.expected_body_len = 0;
                self.ctx.query_headers.clear();
                self.state = HttpdClientState::Receiving;
            } else {
                self.state = HttpdClientState::Dead;
            }
            self.answer.clean();
        } else {
            let offset = self.answer.body_offset;
            self.answer.clean();
            self.answer.body_offset = offset;
            self.send_buf.clear();
            self.send_pos = 0;
            self.state = HttpdClientState::Waiting;
        }
    }

    /// Polls a streaming callback in `Waiting` state for new data (`HTTPD_CLIENT_WAITING`).
    pub fn poll_waiting(&mut self) {
        if self.state != HttpdClientState::Waiting {
            return;
        }
        let offset = self.answer.body_offset;
        self.answer.clean();
        self.answer.body_offset = offset;
        if let Some(url) = &self.matched_url {
            if url
                .call(&mut self.ctx, &mut self.answer, &self.query)
                .is_ok()
                && self.answer.msg_type != HttpdMsgType::None
            {
                self.send_buf = std::mem::take(&mut self.answer.body);
                self.send_pos = 0;
                self.need_build_answer_header = false;
                self.state = HttpdClientState::Sending;
            }
        }
    }
}

fn parse_leading_u8(bytes: &[u8]) -> u8 {
    let mut val: u16 = 0;
    for &b in bytes {
        if !b.is_ascii_digit() {
            break;
        }
        val = val * 10 + (b - b'0') as u16;
        if val > u8::MAX as u16 {
            return u8::MAX;
        }
    }
    val as u8
}

fn strip_scheme_and_authority(uri: &str, proto: HttpdProto) -> &str {
    let (scheme1, scheme2) = if proto == HttpdProto::Http {
        ("http:", "https:")
    } else {
        ("rtsp:", "rtsps:")
    };
    let rest = if uri.len() >= scheme1.len() && uri[..scheme1.len()].eq_ignore_ascii_case(scheme1) {
        &uri[scheme1.len()..]
    } else if uri.len() >= scheme2.len() && uri[..scheme2.len()].eq_ignore_ascii_case(scheme2) {
        &uri[scheme2.len()..]
    } else {
        return uri;
    };

    if let Some(after_slashes) = rest.strip_prefix("//") {
        let idx = after_slashes
            .find(['/', '?', '#'])
            .unwrap_or(after_slashes.len());
        &after_slashes[idx..]
    } else {
        rest
    }
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

struct LiveClient {
    stream: TcpStream,
    client: HttpdClient,
}

struct HttpdHostInner {
    port: u16,
    is_tls: bool,
    timeout_sec: u32,
    ref_count: AtomicUsize,
    stop: Arc<AtomicBool>,
    urls: Mutex<Vec<Arc<HttpdUrl>>>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl HttpdHostInner {
    fn remove_url(&self, target: &str) {
        if let Ok(mut urls) = self.urls.lock() {
            urls.retain(|u| u.url != target);
        }
    }

    fn snapshot_urls(&self) -> Vec<Arc<HttpdUrl>> {
        self.urls.lock().map(|u| u.clone()).unwrap_or_default()
    }
}

static HOST_REGISTRY: OnceLock<Mutex<Vec<Weak<HttpdHostInner>>>> = OnceLock::new();

fn host_registry() -> &'static Mutex<Vec<Weak<HttpdHostInner>>> {
    HOST_REGISTRY.get_or_init(|| Mutex::new(Vec::new()))
}

/// HTTP/RTSP server host (`httpd_host_t`).
#[derive(Clone)]
pub struct HttpdHost {
    inner: Arc<HttpdHostInner>,
}

impl HttpdHost {
    /// Creates or reuses an HTTP host listening on `bind_addr:port` (`vlc_http_HostNew`).
    pub fn http_new(bind_addr: &str, port: u16) -> VlcResult<Self> {
        Self::create(bind_addr, port, false, 10)
    }

    /// Creates or reuses an RTSP host listening on `bind_addr:port` (`vlc_rtsp_HostNew`).
    pub fn rtsp_new(bind_addr: &str, port: u16, timeout_sec: u32) -> VlcResult<Self> {
        Self::create(bind_addr, port, false, timeout_sec)
    }

    /// Creates a headless (non-listening) host router for deterministic testing and embedding.
    pub fn new_headless(port: u16, timeout_sec: u32) -> Self {
        Self {
            inner: Arc::new(HttpdHostInner {
                port,
                is_tls: false,
                timeout_sec,
                ref_count: AtomicUsize::new(1),
                stop: Arc::new(AtomicBool::new(false)),
                urls: Mutex::new(Vec::new()),
                thread: Mutex::new(None),
            }),
        }
    }

    /// Creates or shares a TCP-listening `HttpdHost` (`httpd_HostCreate`).
    pub fn create(
        bind_addr: &str,
        port: u16,
        is_tls: bool,
        timeout_sec: u32,
    ) -> VlcResult<Self> {
        let mut reg = host_registry()
            .lock()
            .map_err(|_| VlcError::Generic("host registry poisoned".into()))?;
        reg.retain(|w| w.strong_count() > 0);

        if port != 0 {
            for weak in reg.iter() {
                if let Some(existing) = weak.upgrade() {
                    if existing.port == port && existing.is_tls == is_tls {
                        existing.ref_count.fetch_add(1, Ordering::Relaxed);
                        return Ok(Self { inner: existing });
                    }
                }
            }
        }

        let listener = TcpListener::bind((bind_addr, port))
            .map_err(|e| VlcError::Io(format!("cannot bind {bind_addr}:{port}: {e}")))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| VlcError::Io(format!("set_nonblocking failed: {e}")))?;
        let actual_port = listener.local_addr().map(|a| a.port()).unwrap_or(port);

        let stop = Arc::new(AtomicBool::new(false));
        let inner = Arc::new(HttpdHostInner {
            port: actual_port,
            is_tls,
            timeout_sec,
            ref_count: AtomicUsize::new(1),
            stop: Arc::clone(&stop),
            urls: Mutex::new(Vec::new()),
            thread: Mutex::new(None),
        });

        let host_weak = Arc::downgrade(&inner);
        let stop_flag = Arc::clone(&stop);
        let handle = thread::Builder::new()
            .name("vlc-httpd".into())
            .spawn(move || {
                host_loop(listener, host_weak, stop_flag);
            })
            .map_err(|e| VlcError::Generic(format!("cannot spawn http host thread: {e}")))?;

        if let Ok(mut slot) = inner.thread.lock() {
            *slot = Some(handle);
        }
        reg.push(Arc::downgrade(&inner));

        Ok(Self { inner })
    }

    /// Returns the TCP port bound by this host.
    pub fn port(&self) -> u16 {
        self.inner.port
    }

    /// Returns the configured idle client timeout in seconds.
    pub fn timeout_sec(&self) -> u32 {
        self.inner.timeout_sec
    }

    /// Registers a new URL on this host (`httpd_UrlNew`).
    pub fn url_new(
        &self,
        url: &str,
        user: Option<&str>,
        password: Option<&str>,
    ) -> VlcResult<Arc<HttpdUrl>> {
        let mut urls = self
            .inner
            .urls
            .lock()
            .map_err(|_| VlcError::Generic("host lock poisoned".into()))?;
        if urls.iter().any(|u| u.url == url) {
            return Err(VlcError::Generic(format!(
                "cannot add '{url}' (url already defined)"
            )));
        }
        let entry = Arc::new(HttpdUrl {
            host: Some(Arc::downgrade(&self.inner)),
            url: url.to_string(),
            user: user.unwrap_or("").to_string(),
            password: password.unwrap_or("").to_string(),
            catches: Mutex::new(std::array::from_fn(|_| None)),
        });
        urls.push(Arc::clone(&entry));
        Ok(entry)
    }

    /// Processes a single raw request/response round-trip through the host's URLs
    /// without requiring a live socket.
    pub fn dispatch_client(&self, client: &mut HttpdClient) -> Vec<u8> {
        let urls = self.inner.snapshot_urls();
        if client.state == HttpdClientState::ReceiveDone {
            client.process_receive_done(&urls);
        }
        client.drain_send_bytes()
    }

    /// Signals the host background thread to stop and joins it (`httpd_HostDelete`).
    pub fn shutdown(&self) {
        self.inner.stop.store(true, Ordering::Release);
        if let Ok(mut slot) = self.inner.thread.lock() {
            if let Some(handle) = slot.take() {
                let _ = handle.join();
            }
        }
    }
}

impl Drop for HttpdHost {
    fn drop(&mut self) {
        if self.inner.ref_count.fetch_sub(1, Ordering::Relaxed) <= 1 {
            self.shutdown();
        }
    }
}

fn current_tick() -> VlcTick {
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    let start = START.get_or_init(std::time::Instant::now);
    start.elapsed().as_micros() as VlcTick + VLC_TICK_0
}

fn host_loop(listener: TcpListener, host_weak: Weak<HttpdHostInner>, stop: Arc<AtomicBool>) {
    let mut clients: VecDeque<LiveClient> = VecDeque::new();
    let mut read_tmp = [0u8; 4096];

    while !stop.load(Ordering::Acquire) {
        let Some(host) = host_weak.upgrade() else {
            break;
        };

        while let Ok((stream, peer)) = listener.accept() {
            let _ = stream.set_nonblocking(true);
            let local = stream.local_addr().ok();
            let timeout = current_tick() + vlc_tick_from_sec(host.timeout_sec as i64);
            clients.push_back(LiveClient {
                stream,
                client: HttpdClient::new(
                    ClientEndpointInfo {
                        peer_addr: Some(peer),
                        local_addr: local,
                    },
                    timeout,
                ),
            });
        }

        let now = current_tick();
        let urls = host.snapshot_urls();
        let mut any_waiting = false;
        let mut idx = 0;

        while idx < clients.len() {
            let lc = &mut clients[idx];
            let mut progressed = false;

            match lc.client.state {
                HttpdClientState::Receiving => match lc.stream.read(&mut read_tmp) {
                    Ok(0) => {
                        lc.client.handle_eof();
                        progressed = true;
                    }
                    Ok(n) => {
                        progressed = lc.client.feed_bytes(&read_tmp[..n]);
                        let imm = lc.client.take_immediate_reply();
                        if !imm.is_empty() {
                            let _ = lc.stream.write_all(&imm);
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                    Err(_) => lc.client.state = HttpdClientState::Dead,
                },
                HttpdClientState::Sending => {
                    let chunk = lc.client.next_send_chunk().to_vec();
                    if !chunk.is_empty() {
                        match lc.stream.write(&chunk) {
                            Ok(n) => {
                                lc.client.advance_send(n);
                                progressed = true;
                            }
                            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                            Err(_) => lc.client.state = HttpdClientState::Dead,
                        }
                    }
                }
                HttpdClientState::Waiting => {
                    lc.client.poll_waiting();
                    any_waiting = true;
                }
                _ => {}
            }

            if lc.client.state == HttpdClientState::ReceiveDone {
                lc.client.process_receive_done(&urls);
                progressed = true;
            }
            if lc.client.state == HttpdClientState::SendDone {
                lc.client.process_send_done();
            }

            if progressed {
                lc.client.timeout_date = now + vlc_tick_from_sec(host.timeout_sec as i64);
            }

            let expired = host.timeout_sec > 0 && lc.client.timeout_date < now;
            if lc.client.state == HttpdClientState::Dead || expired {
                clients.remove(idx);
            } else {
                idx += 1;
            }
        }

        let sleep_ms = if any_waiting { 20 } else { 5 };
        thread::sleep(Duration::from_millis(sleep_ms));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reason_codes_and_html_error_escape() {
        assert_eq!(httpd_reason_from_code(200), "OK");
        assert_eq!(httpd_reason_from_code(301), "Moved permanently");
        assert_eq!(httpd_reason_from_code(454), "Session not found");
        assert_eq!(httpd_reason_from_code(551), "Option not supported");
        // Fallback by class when not in explicit table:
        assert_eq!(httpd_reason_from_code(204), "OK");
        assert_eq!(httpd_reason_from_code(418), "Client error");
        assert_eq!(httpd_reason_from_code(502), "Server error");

        let html = httpd_html_error(404, Some("/a<b>&\"c'"));
        assert!(html.contains("<h1>404 Not found (/a&lt;b&gt;&amp;&quot;c&#39;)</h1>"));
    }

    #[test]
    fn basic_auth_and_base64_verification() {
        // Empty user & password allows anonymous access.
        assert!(httpd_auth_ok("", "", None));
        // "vlc:secret" -> "dmxjOnNlY3JldA=="
        assert!(httpd_auth_ok("vlc", "secret", Some("Basic dmxjOnNlY3JldA==")));
        assert!(httpd_auth_ok("vlc", "secret", Some("basic   dmxjOnNlY3JldA==")));
        assert!(!httpd_auth_ok("vlc", "wrong", Some("Basic dmxjOnNlY3JldA==")));
        assert!(!httpd_auth_ok("vlc", "secret", None));
        assert!(!httpd_auth_ok("vlc", "secret", Some("Bearer token")));
    }

    #[test]
    fn file_redirect_handler_and_auth_dispatch() {
        let host = HttpdHost::new_headless(8080, 10);

        let _file = HttpdFile::new(
            &host,
            "/hello.txt",
            None,
            Some("admin"),
            Some("pass"),
            Arc::new(|args| {
                let q = args.map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
                Ok(format!("hi:{q}").into_bytes())
            }),
        )
        .expect("register file");

        let _rdir = HttpdRedirect::new(&host, "/hello.txt", "/old").expect("register redirect");

        let _cgi = HttpdHandler::new(
            &host,
            "/cgi",
            None,
            None,
            Arc::new(|_url, _args, _t, _body, _ip| {
                Ok(b"Status: 202\r\nX-Test: ok\r\n\r\naccepted".to_vec())
            }),
        )
        .expect("register cgi");

        // 1. Unauthorized request to protected file returns 401.
        let mut c1 = HttpdClient::new(ClientEndpointInfo::default(), 100);
        c1.feed_bytes(b"GET /hello.txt?who=rust HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert_eq!(c1.state, HttpdClientState::ReceiveDone);
        let resp1 = String::from_utf8(host.dispatch_client(&mut c1)).unwrap();
        assert!(resp1.starts_with("HTTP/1.0 401 Unauthorized\r\n"));
        assert!(resp1.contains("WWW-Authenticate: Basic realm=\"VLC stream\""));

        // 2. Authorized request ("admin:pass" -> "YWRtaW46cGFzcw==") returns 200 + body.
        let mut c2 = HttpdClient::new(ClientEndpointInfo::default(), 100);
        c2.feed_bytes(
            b"GET http://localhost:8080/hello.txt?who=rust HTTP/1.1\r\nAuthorization: Basic YWRtaW46cGFzcw==\r\nConnection: keep-alive\r\n\r\n",
        );
        let resp2 = String::from_utf8(host.dispatch_client(&mut c2)).unwrap();
        assert!(resp2.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(resp2.contains("Content-type: text/plain\r\n"));
        assert!(resp2.ends_with("\r\n\r\nhi:who=rust"));

        // 3. Redirect returns 301 Location.
        let mut c3 = HttpdClient::new(ClientEndpointInfo::default(), 100);
        c3.feed_bytes(b"GET /old HTTP/1.1\r\n\r\n");
        let resp3 = String::from_utf8(host.dispatch_client(&mut c3)).unwrap();
        assert!(resp3.starts_with("HTTP/1.1 301 Moved permanently\r\n"));
        assert!(resp3.contains("Location: /hello.txt\r\n"));

        // 4. CGI Apache-style Status: 202 rewrite.
        let mut c4 = HttpdClient::new(ClientEndpointInfo::default(), 100);
        c4.feed_bytes(b"GET /cgi HTTP/1.0\r\n\r\n");
        let resp4 = String::from_utf8(host.dispatch_client(&mut c4)).unwrap();
        assert!(resp4.starts_with("HTTP/1.0 202 OK\r\n"));
        assert!(resp4.ends_with("\r\n\r\naccepted"));
    }

    #[test]
    fn stream_circular_buffer_and_keyframe_wait() {
        let host = HttpdHost::new_headless(8081, 10);
        let stream = HttpdStream::with_buffer_size(&host, "/live.ts", None, None, None, 16)
            .expect("register stream");
        stream.set_header(b"HDR").unwrap();
        stream
            .set_http_headers(&[HttpdHeader::new("X-Stream", "VLC")])
            .unwrap();

        let mut f1 = VlcFrame::new(b"1234567890".to_vec());
        f1.flags = BLOCK_FLAG_TYPE_I;
        stream.send(&f1).unwrap();

        let mut c = HttpdClient::new(ClientEndpointInfo::default(), 100);
        c.feed_bytes(b"GET /live.ts HTTP/1.1\r\n\r\n");
        let initial = host.dispatch_client(&mut c);
        let init_str = String::from_utf8_lossy(&initial);
        assert!(init_str.starts_with("HTTP/1.0 200 OK\r\n"));
        assert!(init_str.contains("Content-type: video/mp2t\r\n"));
        assert!(init_str.contains("X-Stream: VLC\r\n"));
        assert!(init_str.ends_with("HDR"));
        assert_eq!(c.state, HttpdClientState::Waiting);

        // Non-keyframe is skipped while client waits for next keyframe.
        let non_kf = VlcFrame::new(b"abcdef".to_vec());
        stream.send(&non_kf).unwrap();
        c.poll_waiting();
        assert_eq!(c.state, HttpdClientState::Waiting);

        // Keyframe unblocks Waiting -> Sending and wraps cleanly across ring end.
        let mut f2 = VlcFrame::new(b"KEYFRAME".to_vec());
        f2.flags = BLOCK_FLAG_TYPE_I;
        stream.send(&f2).unwrap();
        c.poll_waiting();
        assert_eq!(c.state, HttpdClientState::Sending);
        let chunk = c.drain_send_bytes();
        assert_eq!(chunk, b"KEYFRAME");
    }

    #[test]
    fn rtsp_options_and_oversized_body_rejection() {
        let host = HttpdHost::new_headless(554, 10);
        let mut c1 = HttpdClient::new(ClientEndpointInfo::default(), 100);
        c1.feed_bytes(b"OPTIONS rtsp://example.com/stream RTSP/1.0\r\nCseq: 42\r\n\r\n");
        let resp = String::from_utf8(host.dispatch_client(&mut c1)).unwrap();
        assert!(resp.starts_with("RTSP/1.0 200 OK\r\n"));
        assert!(resp.contains("Cseq: 42\r\n"));
        assert!(resp.contains("Public: DESCRIBE,SETUP,TEARDOWN,PLAY,PAUSE,GET_PARAMETER\r\n"));

        let mut c2 = HttpdClient::new(ClientEndpointInfo::default(), 100);
        c2.feed_bytes(b"POST /upload HTTP/1.1\r\nContent-Length: 70000\r\n\r\n");
        assert_eq!(c2.state, HttpdClientState::Dead);
        let imm = String::from_utf8(c2.take_immediate_reply()).unwrap();
        assert!(imm.starts_with("HTTP/1.1 413 Request Entity Too Large"));
    }
}
