//! Pure-Rust port of `videolan/vlc` `include/vlc_httpd.h` — built-in HTTP/RTSP server API.
//!
//! Upstream source: `include/vlc_httpd.h`
//! Copyright (C) 2004-2006 VLC authors and VideoLAN
//! Authors: Laurent Aimar <fenrir@via.ecp.fr>
//!
//! Licensed under the GNU Lesser General Public License as published by the Free Software
//! Foundation; either version 2.1 of the License, or (at your option) any later version.

use std::fmt;
use std::net::SocketAddr;

use crate::prelude::*;

/// Message type: none / uninitialized (`HTTPD_MSG_NONE`).
pub const HTTPD_MSG_NONE: u8 = 0;
/// Message type: server response (`HTTPD_MSG_ANSWER`).
pub const HTTPD_MSG_ANSWER: u8 = 1;
/// HTTP GET request (`HTTPD_MSG_GET`).
pub const HTTPD_MSG_GET: u8 = 2;
/// HTTP HEAD request (`HTTPD_MSG_HEAD`).
pub const HTTPD_MSG_HEAD: u8 = 3;
/// HTTP POST request (`HTTPD_MSG_POST`).
pub const HTTPD_MSG_POST: u8 = 4;
/// RTSP OPTIONS request (`HTTPD_MSG_OPTIONS`).
pub const HTTPD_MSG_OPTIONS: u8 = 5;
/// RTSP DESCRIBE request (`HTTPD_MSG_DESCRIBE`).
pub const HTTPD_MSG_DESCRIBE: u8 = 6;
/// RTSP SETUP request (`HTTPD_MSG_SETUP`).
pub const HTTPD_MSG_SETUP: u8 = 7;
/// RTSP PLAY request (`HTTPD_MSG_PLAY`).
pub const HTTPD_MSG_PLAY: u8 = 8;
/// RTSP PAUSE request (`HTTPD_MSG_PAUSE`).
pub const HTTPD_MSG_PAUSE: u8 = 9;
/// RTSP GET_PARAMETER request (`HTTPD_MSG_GETPARAMETER`).
pub const HTTPD_MSG_GETPARAMETER: u8 = 10;
/// RTSP TEARDOWN request (`HTTPD_MSG_TEARDOWN`).
pub const HTTPD_MSG_TEARDOWN: u8 = 11;
/// Total count of message types (`HTTPD_MSG_MAX`).
pub const HTTPD_MSG_MAX: usize = 12;

/// Protocol: none (`HTTPD_PROTO_NONE`).
pub const HTTPD_PROTO_NONE: u8 = 0;
/// Protocol: HTTP/1.x (`HTTPD_PROTO_HTTP`).
pub const HTTPD_PROTO_HTTP: u8 = 1;
/// Protocol: RTSP/1.x (`HTTPD_PROTO_RTSP`).
pub const HTTPD_PROTO_RTSP: u8 = 2;
/// Protocol: HTTP/0.x (`HTTPD_PROTO_HTTP0`).
pub const HTTPD_PROTO_HTTP0: u8 = 3;

/// HTTP / RTSP message types matching the anonymous enum in `include/vlc_httpd.h`.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum HttpdMsgType {
    #[default]
    None = HTTPD_MSG_NONE,
    Answer = HTTPD_MSG_ANSWER,
    Get = HTTPD_MSG_GET,
    Head = HTTPD_MSG_HEAD,
    Post = HTTPD_MSG_POST,
    Options = HTTPD_MSG_OPTIONS,
    Describe = HTTPD_MSG_DESCRIBE,
    Setup = HTTPD_MSG_SETUP,
    Play = HTTPD_MSG_PLAY,
    Pause = HTTPD_MSG_PAUSE,
    GetParameter = HTTPD_MSG_GETPARAMETER,
    Teardown = HTTPD_MSG_TEARDOWN,
}

impl HttpdMsgType {
    /// Total number of valid message discriminants (`HTTPD_MSG_MAX`).
    pub const COUNT: usize = HTTPD_MSG_MAX;

    /// Converts a raw C `uint8_t` / `int` message code into `HttpdMsgType`.
    pub const fn from_u8(val: u8) -> Option<Self> {
        match val {
            HTTPD_MSG_NONE => Some(Self::None),
            HTTPD_MSG_ANSWER => Some(Self::Answer),
            HTTPD_MSG_GET => Some(Self::Get),
            HTTPD_MSG_HEAD => Some(Self::Head),
            HTTPD_MSG_POST => Some(Self::Post),
            HTTPD_MSG_OPTIONS => Some(Self::Options),
            HTTPD_MSG_DESCRIBE => Some(Self::Describe),
            HTTPD_MSG_SETUP => Some(Self::Setup),
            HTTPD_MSG_PLAY => Some(Self::Play),
            HTTPD_MSG_PAUSE => Some(Self::Pause),
            HTTPD_MSG_GETPARAMETER => Some(Self::GetParameter),
            HTTPD_MSG_TEARDOWN => Some(Self::Teardown),
            _ => None,
        }
    }

    /// Returns the raw numeric code matching C `HTTPD_MSG_*`.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Returns the table index (`0..HTTPD_MSG_MAX`).
    pub const fn as_index(self) -> usize {
        self as usize
    }

    /// Returns the wire method name if this message is an HTTP/RTSP request.
    pub const fn method_name(self) -> Option<&'static str> {
        match self {
            Self::None | Self::Answer => None,
            Self::Get => Some("GET"),
            Self::Head => Some("HEAD"),
            Self::Post => Some("POST"),
            Self::Options => Some("OPTIONS"),
            Self::Describe => Some("DESCRIBE"),
            Self::Setup => Some("SETUP"),
            Self::Play => Some("PLAY"),
            Self::Pause => Some("PAUSE"),
            Self::GetParameter => Some("GET_PARAMETER"),
            Self::Teardown => Some("TEARDOWN"),
        }
    }

    /// Parses a wire method token into `(HttpdMsgType, HttpdProto)`.
    pub fn from_method_name(method: &str) -> Option<(Self, HttpdProto)> {
        match method {
            "GET" => Some((Self::Get, HttpdProto::Http)),
            "HEAD" => Some((Self::Head, HttpdProto::Http)),
            "POST" => Some((Self::Post, HttpdProto::Http)),
            "OPTIONS" => Some((Self::Options, HttpdProto::Rtsp)),
            "DESCRIBE" => Some((Self::Describe, HttpdProto::Rtsp)),
            "SETUP" => Some((Self::Setup, HttpdProto::Rtsp)),
            "PLAY" => Some((Self::Play, HttpdProto::Rtsp)),
            "PAUSE" => Some((Self::Pause, HttpdProto::Rtsp)),
            "GET_PARAMETER" => Some((Self::GetParameter, HttpdProto::Rtsp)),
            "TEARDOWN" => Some((Self::Teardown, HttpdProto::Rtsp)),
            _ => None,
        }
    }

    /// Returns the protocol family normally associated with this request type.
    pub const fn default_proto(self) -> HttpdProto {
        match self {
            Self::None | Self::Answer => HttpdProto::None,
            Self::Get | Self::Head | Self::Post => HttpdProto::Http,
            Self::Options
            | Self::Describe
            | Self::Setup
            | Self::Play
            | Self::Pause
            | Self::GetParameter
            | Self::Teardown => HttpdProto::Rtsp,
        }
    }
}

impl fmt::Display for HttpdMsgType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => f.write_str("NONE"),
            Self::Answer => f.write_str("ANSWER"),
            _ => f.write_str(self.method_name().unwrap_or("UNKNOWN")),
        }
    }
}

/// Wire protocol family matching the `HTTPD_PROTO_*` enum in `include/vlc_httpd.h`.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum HttpdProto {
    #[default]
    None = HTTPD_PROTO_NONE,
    /// HTTP/1.x
    Http = HTTPD_PROTO_HTTP,
    /// RTSP/1.x
    Rtsp = HTTPD_PROTO_RTSP,
    /// HTTP/0.x
    Http0 = HTTPD_PROTO_HTTP0,
}

impl HttpdProto {
    /// Converts a raw numeric code (`HTTPD_PROTO_*`) into `HttpdProto`.
    pub const fn from_u8(val: u8) -> Option<Self> {
        match val {
            HTTPD_PROTO_NONE => Some(Self::None),
            HTTPD_PROTO_HTTP => Some(Self::Http),
            HTTPD_PROTO_RTSP => Some(Self::Rtsp),
            HTTPD_PROTO_HTTP0 => Some(Self::Http0),
            _ => None,
        }
    }

    /// Returns the raw numeric code matching C `HTTPD_PROTO_*`.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Returns the canonical protocol prefix string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "NONE",
            Self::Http => "HTTP",
            Self::Rtsp => "RTSP",
            Self::Http0 => "HTTP/0.x",
        }
    }
}

impl fmt::Display for HttpdProto {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Transport/protocol mode for a listening `HttpdHost`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HttpdHostKind {
    /// Plain HTTP server (`vlc_http_HostNew`).
    Http,
    /// TLS-encrypted HTTPS server (`vlc_https_HostNew`).
    Https,
    /// RTSP server (`vlc_rtsp_HostNew`).
    Rtsp,
}

/// Connection lifecycle state for an `HttpdClient`.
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

/// Single HTTP/RTSP header key-value pair (`httpd_header`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct HttpdHeader {
    pub name: String,
    pub value: String,
}

impl HttpdHeader {
    /// Creates a new header pair.
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }
}

/// Opaque identifier for a connected client (`httpd_client_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct HttpdClientId(pub u64);

/// Opaque identifier for a registered URL (`httpd_url_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct HttpdUrlId(pub u64);

/// Opaque identifier for a high-level served file (`httpd_file_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct HttpdFileId(pub u64);

/// Opaque identifier for a high-level request handler (`httpd_handler_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct HttpdHandlerId(pub u64);

/// Opaque identifier for a URL redirect (`httpd_redirect_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct HttpdRedirectId(pub u64);

/// Opaque identifier for an HTTP/RTSP stream endpoint (`httpd_stream_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct HttpdStreamId(pub u64);

/// HTTP/RTSP request or response message (`httpd_message_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HttpdMessage {
    /// Associated client identifier (`cl`; `None` if internal / not via a socket).
    pub client: Option<HttpdClientId>,
    /// Message type (`i_type`).
    pub msg_type: HttpdMsgType,
    /// Protocol family (`i_proto`).
    pub proto: HttpdProto,
    /// Minor protocol version (`i_version`, e.g. `0` or `1` for HTTP/1.0 vs 1.1).
    pub version: u8,
    /// Status code for an answer (`i_status`, e.g. `200`, `404`).
    pub status: i32,
    /// Request path/URL for a query (`psz_url`).
    pub url: Option<String>,
    /// Query arguments (`psz_args`).
    pub args: Option<Vec<u8>>,
    /// Message headers (`p_headers` / `i_headers`).
    pub headers: Vec<HttpdHeader>,
    /// Current streaming/send offset within `body` (`i_body_offset`).
    pub body_offset: i64,
    /// Message body payload (`p_body` / `i_body`).
    pub body: Vec<u8>,
}

impl HttpdMessage {
    /// Creates a blank initialized `HttpdMessage`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a query message with method, URL, and default protocol/version.
    pub fn new_query(msg_type: HttpdMsgType, url: impl Into<String>) -> Self {
        Self {
            msg_type,
            proto: msg_type.default_proto(),
            version: 1,
            url: Some(url.into()),
            ..Self::default()
        }
    }

    /// Creates an answer message with HTTP/RTSP status code.
    pub fn new_answer(proto: HttpdProto, status: i32) -> Self {
        Self {
            msg_type: HttpdMsgType::Answer,
            proto,
            version: 1,
            status,
            ..Self::default()
        }
    }

    /// Resets all message fields to their initial empty state (`httpd_MsgInit` / `httpd_MsgClean`).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Appends a header `(name, value)` to the message (`httpd_MsgAdd`).
    pub fn add_header(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.headers.push(HttpdHeader::new(name, value));
    }

    /// Looks up the first header matching `name` case-insensitively (`httpd_MsgGet`).
    pub fn get_header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case(name))
            .map(|h| h.value.as_str())
    }

    /// Looks up the first header matching `name` case-insensitively, returning `""` if absent.
    ///
    /// Matches the documented contract in `include/vlc_httpd.h`:
    /// `/* return "" if not found. The string is not allocated */`
    pub fn get_header_or_empty(&self, name: &str) -> &str {
        self.get_header(name).unwrap_or("")
    }

    /// Sets the message body and resets `body_offset` to `0`.
    pub fn set_body(&mut self, data: impl Into<Vec<u8>>) {
        self.body = data.into();
        self.body_offset = 0;
    }

    /// Returns the number of headers (`i_headers`).
    pub fn headers_len(&self) -> usize {
        self.headers.len()
    }

    /// Returns the body byte length (`i_body`).
    pub fn body_len(&self) -> usize {
        self.body.len()
    }

    /// Returns `args` as UTF-8 if present and valid UTF-8.
    pub fn args_str(&self) -> Option<&str> {
        self.args.as_deref().and_then(|b| std::str::from_utf8(b).ok())
    }
}

/// Appends a header `(name, value)` to `msg` (`httpd_MsgAdd`).
pub fn httpd_msg_add(msg: &mut HttpdMessage, name: &str, value: &str) {
    msg.add_header(name, value);
}

/// Returns the first header value matching `name` case-insensitively, or `""` if not found (`httpd_MsgGet`).
pub fn httpd_msg_get<'a>(msg: &'a HttpdMessage, name: &str) -> &'a str {
    msg.get_header_or_empty(name)
}

/// Connected HTTP/RTSP client state (`httpd_client_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct HttpdClient {
    pub id: HttpdClientId,
    pub peer_addr: Option<SocketAddr>,
    pub server_addr: Option<SocketAddr>,
    pub stream_mode: bool,
    pub state: HttpdClientState,
    pub timeout_date: VlcTick,
    pub keyframe_wait_to_pass: i64,
    pub query: HttpdMessage,
    pub answer: HttpdMessage,
}

impl HttpdClient {
    /// Creates a new client record with peer and local socket addresses.
    pub fn new(
        id: HttpdClientId,
        peer_addr: Option<SocketAddr>,
        server_addr: Option<SocketAddr>,
    ) -> Self {
        Self {
            id,
            peer_addr,
            server_addr,
            stream_mode: false,
            state: HttpdClientState::Receiving,
            timeout_date: VLC_TICK_INVALID,
            keyframe_wait_to_pass: -1,
            query: HttpdMessage::new(),
            answer: HttpdMessage::new(),
        }
    }

    /// Returns the peer IP string and port (`httpd_ClientIP`).
    pub fn client_ip(&self) -> Option<(String, u16)> {
        self.peer_addr.map(|addr| (addr.ip().to_string(), addr.port()))
    }

    /// Returns the local server IP string and port (`httpd_ServerIP`).
    pub fn server_ip(&self) -> Option<(String, u16)> {
        self.server_addr.map(|addr| (addr.ip().to_string(), addr.port()))
    }
}

/// Returns the client's peer IP address and port (`httpd_ClientIP`).
pub fn httpd_client_ip(cl: &HttpdClient) -> Option<(String, u16)> {
    cl.client_ip()
}

/// Returns the server socket's local IP address and port for `cl` (`httpd_ServerIP`).
pub fn httpd_server_ip(cl: &HttpdClient) -> Option<(String, u16)> {
    cl.server_ip()
}

/// Callback invoked for a matched URL and message type (`httpd_callback_t`).
pub type HttpdCallback = Box<
    dyn FnMut(Option<&HttpdClient>, &mut HttpdMessage, &HttpdMessage) -> VlcResult<()>
        + Send
        + Sync,
>;

/// Metadata for a high-level served file (`httpd_file_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HttpdFileInfo {
    pub id: HttpdFileId,
    pub url: String,
    pub mime: String,
    pub user: String,
    pub password: String,
}

/// Callback generating payload bytes for a served file (`httpd_file_callback_t`).
pub type HttpdFileCallback =
    Box<dyn FnMut(&HttpdFileInfo, Option<&[u8]>) -> VlcResult<Vec<u8>> + Send + Sync>;

struct HttpdFileEntry {
    info: HttpdFileInfo,
    url_id: HttpdUrlId,
    callback: HttpdFileCallback,
}

impl fmt::Debug for HttpdFileEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpdFileEntry")
            .field("info", &self.info)
            .field("url_id", &self.url_id)
            .field("callback", &"<callback>")
            .finish()
    }
}

/// Metadata for a high-level request handler (`httpd_handler_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HttpdHandlerInfo {
    pub id: HttpdHandlerId,
    pub url: String,
    pub user: String,
    pub password: String,
}

/// Borrowed request arguments passed to `HttpdHandlerCallback`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct HttpdHandlerRequest<'a> {
    pub url: &'a str,
    pub request: Option<&'a [u8]>,
    pub msg_type: HttpdMsgType,
    pub body: &'a [u8],
    pub remote_addr: Option<&'a str>,
    pub remote_host: Option<&'a str>,
}

/// Callback handling dynamic requests (`httpd_handler_callback_t`).
pub type HttpdHandlerCallback = Box<
    dyn FnMut(&HttpdHandlerInfo, &HttpdHandlerRequest<'_>) -> VlcResult<Vec<u8>> + Send + Sync,
>;

struct HttpdHandlerEntry {
    info: HttpdHandlerInfo,
    url_id: HttpdUrlId,
    callback: HttpdHandlerCallback,
}

impl fmt::Debug for HttpdHandlerEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpdHandlerEntry")
            .field("info", &self.info)
            .field("url_id", &self.url_id)
            .field("callback", &"<callback>")
            .finish()
    }
}

/// URL redirect entry (`httpd_redirect_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HttpdRedirect {
    pub id: HttpdRedirectId,
    pub url_dst: String,
    pub url_src: String,
    url_id: HttpdUrlId,
}

/// Stream endpoint descriptor and buffered stream state (`httpd_stream_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct HttpdStream {
    pub id: HttpdStreamId,
    pub url: String,
    pub mime: String,
    pub user: String,
    pub password: String,
    pub header: Vec<u8>,
    pub packets: Vec<VlcFrame>,
    pub http_headers: Vec<HttpdHeader>,
    url_id: HttpdUrlId,
}

impl HttpdStream {
    /// Sets the stream initialization header (`httpd_StreamHeader`).
    pub fn set_header(&mut self, data: &[u8]) -> VlcResult<()> {
        self.header.clear();
        self.header.extend_from_slice(data);
        Ok(())
    }

    /// Appends an encoded media frame/block to the stream (`httpd_StreamSend`).
    pub fn send(&mut self, frame: &VlcFrame) -> VlcResult<()> {
        self.packets.push(frame.clone());
        Ok(())
    }

    /// Replaces custom HTTP response headers advertised by this stream (`httpd_StreamSetHTTPHeaders`).
    pub fn set_http_headers(&mut self, headers: &[HttpdHeader]) -> VlcResult<()> {
        self.http_headers = headers.to_vec();
        Ok(())
    }

    /// Concatenates the stream header followed by all queued packet payloads.
    pub fn collect_payload(&self) -> Vec<u8> {
        let packet_bytes: usize = self.packets.iter().map(|p| p.data.len()).sum();
        let mut out = Vec::with_capacity(self.header.len() + packet_bytes);
        out.extend_from_slice(&self.header);
        for pkt in &self.packets {
            out.extend_from_slice(&pkt.data);
        }
        out
    }
}

/// Registered URL entry with per-message-type callbacks (`httpd_url_t`).
pub struct HttpdUrl {
    pub id: HttpdUrlId,
    pub url: String,
    pub user: String,
    pub password: String,
    catches: [Option<HttpdCallback>; HTTPD_MSG_MAX],
}

impl fmt::Debug for HttpdUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let caught: Vec<HttpdMsgType> = (0..HTTPD_MSG_MAX)
            .filter_map(|idx| {
                if self.catches[idx].is_some() {
                    HttpdMsgType::from_u8(idx as u8)
                } else {
                    None
                }
            })
            .collect();
        f.debug_struct("HttpdUrl")
            .field("id", &self.id)
            .field("url", &self.url)
            .field("user", &self.user)
            .field("caught_msgs", &caught)
            .finish()
    }
}

impl HttpdUrl {
    fn new(id: HttpdUrlId, url: String, user: String, password: String) -> Self {
        Self {
            id,
            url,
            user,
            password,
            catches: std::array::from_fn(|_| None),
        }
    }

    /// Registers a callback for `msg_type` (`httpd_UrlCatch`).
    pub fn catch(&mut self, msg_type: HttpdMsgType, cb: HttpdCallback) -> VlcResult<()> {
        let idx = msg_type.as_index();
        if idx >= HTTPD_MSG_MAX {
            return Err(VlcError::InvalidArg(format!("invalid httpd msg type: {idx}")));
        }
        self.catches[idx] = Some(cb);
        Ok(())
    }

    /// Unregisters any callback for `msg_type`.
    pub fn clear_catch(&mut self, msg_type: HttpdMsgType) -> VlcResult<()> {
        let idx = msg_type.as_index();
        if idx >= HTTPD_MSG_MAX {
            return Err(VlcError::InvalidArg(format!("invalid httpd msg type: {idx}")));
        }
        self.catches[idx] = None;
        Ok(())
    }

    /// Returns `true` if a callback is registered for `msg_type`.
    pub fn has_catch(&self, msg_type: HttpdMsgType) -> bool {
        let idx = msg_type.as_index();
        idx < HTTPD_MSG_MAX && self.catches[idx].is_some()
    }

    /// Returns `true` if HTTP Basic authentication is configured for this URL.
    pub fn requires_auth(&self) -> bool {
        !self.user.is_empty() || !self.password.is_empty()
    }
}

/// Built-in HTTP/HTTPS/RTSP server host (`httpd_host_t`).
#[derive(Debug)]
pub struct HttpdHost {
    pub kind: HttpdHostKind,
    pub bind_addr: Option<String>,
    pub port: u16,
    pub timeout_sec: u32,
    next_id: u64,
    urls: Vec<HttpdUrl>,
    files: Vec<HttpdFileEntry>,
    handlers: Vec<HttpdHandlerEntry>,
    redirects: Vec<HttpdRedirect>,
    streams: Vec<HttpdStream>,
}

impl HttpdHost {
    fn new(kind: HttpdHostKind, bind_addr: Option<&str>, port: u16) -> VlcResult<Self> {
        Ok(Self {
            kind,
            bind_addr: bind_addr.map(str::to_owned),
            port,
            timeout_sec: 10,
            next_id: 1,
            urls: Vec::new(),
            files: Vec::new(),
            handlers: Vec::new(),
            redirects: Vec::new(),
            streams: Vec::new(),
        })
    }

    /// Creates a plain HTTP host (`vlc_http_HostNew`).
    pub fn new_http(bind_addr: Option<&str>, port: u16) -> VlcResult<Self> {
        Self::new(HttpdHostKind::Http, bind_addr, port)
    }

    /// Creates a TLS-enabled HTTPS host (`vlc_https_HostNew`).
    pub fn new_https(bind_addr: Option<&str>, port: u16) -> VlcResult<Self> {
        Self::new(HttpdHostKind::Https, bind_addr, port)
    }

    /// Creates an RTSP host (`vlc_rtsp_HostNew`).
    pub fn new_rtsp(bind_addr: Option<&str>, port: u16) -> VlcResult<Self> {
        Self::new(HttpdHostKind::Rtsp, bind_addr, port)
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    fn has_url(&self, url: &str) -> bool {
        self.urls.iter().any(|u| u.url == url)
            || self.files.iter().any(|f| f.info.url == url)
            || self.handlers.iter().any(|h| h.info.url == url)
            || self.redirects.iter().any(|r| r.url_src == url)
            || self.streams.iter().any(|s| s.url == url)
    }

    /// Registers a new URL on this host (`httpd_UrlNew`).
    pub fn url_new(
        &mut self,
        url: &str,
        user: Option<&str>,
        password: Option<&str>,
    ) -> VlcResult<HttpdUrlId> {
        if url.is_empty() {
            return Err(VlcError::InvalidArg("url must not be empty".to_owned()));
        }
        if self.has_url(url) {
            return Err(VlcError::Generic(format!(
                "cannot add '{url}' (url already defined)"
            )));
        }
        let id = HttpdUrlId(self.alloc_id());
        self.urls.push(HttpdUrl::new(
            id,
            url.to_owned(),
            user.unwrap_or("").to_owned(),
            password.unwrap_or("").to_owned(),
        ));
        Ok(id)
    }

    /// Registers a callback for `msg_type` on `url_id` (`httpd_UrlCatch`).
    pub fn url_catch(
        &mut self,
        url_id: HttpdUrlId,
        msg_type: HttpdMsgType,
        cb: HttpdCallback,
    ) -> VlcResult<()> {
        let entry = self
            .urls
            .iter_mut()
            .find(|u| u.id == url_id)
            .ok_or_else(|| VlcError::NotFound(format!("httpd url {:?} not found", url_id.0)))?;
        entry.catch(msg_type, cb)
    }

    /// Deletes a registered URL from this host (`httpd_UrlDelete`).
    pub fn url_delete(&mut self, url_id: HttpdUrlId) -> VlcResult<()> {
        let pos = self
            .urls
            .iter()
            .position(|u| u.id == url_id)
            .ok_or_else(|| VlcError::NotFound(format!("httpd url {:?} not found", url_id.0)))?;
        self.urls.remove(pos);
        Ok(())
    }

    /// Looks up a registered URL entry by ID.
    pub fn url(&self, url_id: HttpdUrlId) -> Option<&HttpdUrl> {
        self.urls.iter().find(|u| u.id == url_id)
    }

    /// Registers a high-level static/generated file endpoint (`httpd_FileNew`).
    pub fn file_new(
        &mut self,
        url: &str,
        mime: Option<&str>,
        user: Option<&str>,
        password: Option<&str>,
        callback: HttpdFileCallback,
    ) -> VlcResult<HttpdFileId> {
        let url_id = self.url_new(url, user, password)?;
        let id = HttpdFileId(self.alloc_id());
        self.files.push(HttpdFileEntry {
            info: HttpdFileInfo {
                id,
                url: url.to_owned(),
                mime: mime.unwrap_or("application/octet-stream").to_owned(),
                user: user.unwrap_or("").to_owned(),
                password: password.unwrap_or("").to_owned(),
            },
            url_id,
            callback,
        });
        Ok(id)
    }

    /// Removes a served file endpoint (`httpd_FileDelete`).
    pub fn file_delete(&mut self, file_id: HttpdFileId) -> VlcResult<HttpdFileInfo> {
        let pos = self
            .files
            .iter()
            .position(|f| f.info.id == file_id)
            .ok_or_else(|| VlcError::NotFound(format!("httpd file {} not found", file_id.0)))?;
        let entry = self.files.remove(pos);
        let _ = self.url_delete(entry.url_id);
        Ok(entry.info)
    }

    /// Registers a high-level dynamic request handler (`httpd_HandlerNew`).
    pub fn handler_new(
        &mut self,
        url: &str,
        user: Option<&str>,
        password: Option<&str>,
        callback: HttpdHandlerCallback,
    ) -> VlcResult<HttpdHandlerId> {
        let url_id = self.url_new(url, user, password)?;
        let id = HttpdHandlerId(self.alloc_id());
        self.handlers.push(HttpdHandlerEntry {
            info: HttpdHandlerInfo {
                id,
                url: url.to_owned(),
                user: user.unwrap_or("").to_owned(),
                password: password.unwrap_or("").to_owned(),
            },
            url_id,
            callback,
        });
        Ok(id)
    }

    /// Removes a high-level request handler (`httpd_HandlerDelete`).
    pub fn handler_delete(&mut self, handler_id: HttpdHandlerId) -> VlcResult<HttpdHandlerInfo> {
        let pos = self
            .handlers
            .iter()
            .position(|h| h.info.id == handler_id)
            .ok_or_else(|| {
                VlcError::NotFound(format!("httpd handler {} not found", handler_id.0))
            })?;
        let entry = self.handlers.remove(pos);
        let _ = self.url_delete(entry.url_id);
        Ok(entry.info)
    }

    /// Registers an HTTP 301 redirect from `url_src` to `url_dst` (`httpd_RedirectNew`).
    pub fn redirect_new(&mut self, url_dst: &str, url_src: &str) -> VlcResult<HttpdRedirectId> {
        if url_dst.is_empty() {
            return Err(VlcError::InvalidArg(
                "redirect destination must not be empty".to_owned(),
            ));
        }
        let url_id = self.url_new(url_src, None, None)?;
        let id = HttpdRedirectId(self.alloc_id());
        self.redirects.push(HttpdRedirect {
            id,
            url_dst: url_dst.to_owned(),
            url_src: url_src.to_owned(),
            url_id,
        });
        Ok(id)
    }

    /// Removes a registered redirect (`httpd_RedirectDelete`).
    pub fn redirect_delete(&mut self, redirect_id: HttpdRedirectId) -> VlcResult<()> {
        let pos = self
            .redirects
            .iter()
            .position(|r| r.id == redirect_id)
            .ok_or_else(|| {
                VlcError::NotFound(format!("httpd redirect {} not found", redirect_id.0))
            })?;
        let entry = self.redirects.remove(pos);
        let _ = self.url_delete(entry.url_id);
        Ok(())
    }

    /// Registers a media stream endpoint (`httpd_StreamNew`).
    pub fn stream_new(
        &mut self,
        url: &str,
        mime: Option<&str>,
        user: Option<&str>,
        password: Option<&str>,
    ) -> VlcResult<HttpdStreamId> {
        let url_id = self.url_new(url, user, password)?;
        let id = HttpdStreamId(self.alloc_id());
        self.streams.push(HttpdStream {
            id,
            url: url.to_owned(),
            mime: mime.unwrap_or("application/octet-stream").to_owned(),
            user: user.unwrap_or("").to_owned(),
            password: password.unwrap_or("").to_owned(),
            header: Vec::new(),
            packets: Vec::new(),
            http_headers: Vec::new(),
            url_id,
        });
        Ok(id)
    }

    /// Deletes a registered media stream endpoint (`httpd_StreamDelete`).
    pub fn stream_delete(&mut self, stream_id: HttpdStreamId) -> VlcResult<()> {
        let pos = self
            .streams
            .iter()
            .position(|s| s.id == stream_id)
            .ok_or_else(|| {
                VlcError::NotFound(format!("httpd stream {} not found", stream_id.0))
            })?;
        let entry = self.streams.remove(pos);
        let _ = self.url_delete(entry.url_id);
        Ok(())
    }

    /// Sets the initialization header on a stream (`httpd_StreamHeader`).
    pub fn stream_header(&mut self, stream_id: HttpdStreamId, data: &[u8]) -> VlcResult<()> {
        let stream = self.stream_mut(stream_id)?;
        stream.set_header(data)
    }

    /// Sends a media frame/block onto a stream (`httpd_StreamSend`).
    pub fn stream_send(&mut self, stream_id: HttpdStreamId, block: &VlcFrame) -> VlcResult<()> {
        let stream = self.stream_mut(stream_id)?;
        stream.send(block)
    }

    /// Sets custom HTTP headers on a stream (`httpd_StreamSetHTTPHeaders`).
    pub fn stream_set_http_headers(
        &mut self,
        stream_id: HttpdStreamId,
        headers: &[HttpdHeader],
    ) -> VlcResult<()> {
        let stream = self.stream_mut(stream_id)?;
        stream.set_http_headers(headers)
    }

    /// Returns a reference to a registered stream.
    pub fn stream(&self, stream_id: HttpdStreamId) -> Option<&HttpdStream> {
        self.streams.iter().find(|s| s.id == stream_id)
    }

    /// Returns a mutable reference to a registered stream.
    pub fn stream_mut(&mut self, stream_id: HttpdStreamId) -> VlcResult<&mut HttpdStream> {
        self.streams
            .iter_mut()
            .find(|s| s.id == stream_id)
            .ok_or_else(|| VlcError::NotFound(format!("httpd stream {} not found", stream_id.0)))
    }

    /// Returns the number of registered URLs on this host.
    pub fn url_count(&self) -> usize {
        self.urls.len()
    }

    /// Dispatches an incoming `HttpdMessage` query against registered endpoints and builds an answer.
    pub fn dispatch(
        &mut self,
        client: Option<&HttpdClient>,
        query: &HttpdMessage,
    ) -> VlcResult<HttpdMessage> {
        let target_url = query.url.as_deref().unwrap_or("");
        let proto = if query.proto != HttpdProto::None {
            query.proto
        } else {
            match self.kind {
                HttpdHostKind::Http | HttpdHostKind::Https => HttpdProto::Http,
                HttpdHostKind::Rtsp => HttpdProto::Rtsp,
            }
        };

        let mut answer = HttpdMessage::new_answer(proto, 404);
        answer.client = client.map(|c| c.id);

        if let Some(redirect) = self.redirects.iter().find(|r| r.url_src == target_url) {
            answer.status = 301;
            answer.add_header("Location", redirect.url_dst.clone());
            answer.add_header("Content-Length", "0");
            return Ok(answer);
        }

        if let Some(file_entry) = self.files.iter_mut().find(|f| f.info.url == target_url) {
            if !check_basic_auth(&file_entry.info.user, &file_entry.info.password, query) {
                return Ok(unauthorized_answer(proto, answer.client));
            }
            let payload = (file_entry.callback)(&file_entry.info, query.args.as_deref())?;
            answer.status = 200;
            answer.add_header("Content-Type", file_entry.info.mime.clone());
            answer.add_header("Content-Length", payload.len().to_string());
            if query.msg_type != HttpdMsgType::Head {
                answer.set_body(payload);
            }
            return Ok(answer);
        }

        if let Some(handler_entry) = self.handlers.iter_mut().find(|h| h.info.url == target_url) {
            if !check_basic_auth(&handler_entry.info.user, &handler_entry.info.password, query) {
                return Ok(unauthorized_answer(proto, answer.client));
            }
            let remote_addr_owned = client.and_then(|c| c.client_ip().map(|(ip, _)| ip));
            let req = HttpdHandlerRequest {
                url: target_url,
                request: query.args.as_deref(),
                msg_type: query.msg_type,
                body: &query.body,
                remote_addr: remote_addr_owned.as_deref(),
                remote_host: remote_addr_owned.as_deref(),
            };
            let payload = (handler_entry.callback)(&handler_entry.info, &req)?;
            answer.status = 200;
            answer.add_header("Content-Length", payload.len().to_string());
            if query.msg_type != HttpdMsgType::Head {
                answer.set_body(payload);
            }
            return Ok(answer);
        }

        if let Some(stream) = self.streams.iter().find(|s| s.url == target_url) {
            if !check_basic_auth(&stream.user, &stream.password, query) {
                return Ok(unauthorized_answer(proto, answer.client));
            }
            let payload = stream.collect_payload();
            answer.status = 200;
            answer.add_header("Content-Type", stream.mime.clone());
            for hdr in &stream.http_headers {
                answer.add_header(hdr.name.clone(), hdr.value.clone());
            }
            if query.msg_type != HttpdMsgType::Head {
                answer.set_body(payload);
            }
            return Ok(answer);
        }

        if let Some(url_entry) = self.urls.iter_mut().find(|u| u.url == target_url) {
            if !check_basic_auth(&url_entry.user, &url_entry.password, query) {
                return Ok(unauthorized_answer(proto, answer.client));
            }
            let idx = query.msg_type.as_index();
            if idx < HTTPD_MSG_MAX {
                if let Some(cb) = url_entry.catches[idx].as_mut() {
                    answer.status = 200;
                    cb(client, &mut answer, query)?;
                    return Ok(answer);
                }
            }
            answer.status = 405;
            return Ok(answer);
        }

        Ok(answer)
    }
}

/// Creates a plain HTTP host (`vlc_http_HostNew`).
pub fn vlc_http_host_new(bind_addr: Option<&str>, port: u16) -> VlcResult<HttpdHost> {
    HttpdHost::new_http(bind_addr, port)
}

/// Creates a TLS-enabled HTTPS host (`vlc_https_HostNew`).
pub fn vlc_https_host_new(bind_addr: Option<&str>, port: u16) -> VlcResult<HttpdHost> {
    HttpdHost::new_https(bind_addr, port)
}

/// Creates an RTSP host (`vlc_rtsp_HostNew`).
pub fn vlc_rtsp_host_new(bind_addr: Option<&str>, port: u16) -> VlcResult<HttpdHost> {
    HttpdHost::new_rtsp(bind_addr, port)
}

/// Deletes an `HttpdHost` (`httpd_HostDelete`).
pub fn httpd_host_delete(host: HttpdHost) {
    drop(host);
}

fn unauthorized_answer(proto: HttpdProto, client: Option<HttpdClientId>) -> HttpdMessage {
    let mut answer = HttpdMessage::new_answer(proto, 401);
    answer.client = client;
    answer.add_header("WWW-Authenticate", "Basic realm=\"VLC stream\"");
    answer.add_header("Content-Length", "0");
    answer
}

fn check_basic_auth(user: &str, password: &str, query: &HttpdMessage) -> bool {
    if user.is_empty() && password.is_empty() {
        return true;
    }
    let Some(auth) = query.get_header("Authorization") else {
        return false;
    };
    let Some(encoded) = auth
        .strip_prefix("Basic ")
        .or_else(|| auth.strip_prefix("basic "))
    else {
        return false;
    };
    let Some(decoded) = decode_base64(encoded.trim()) else {
        return false;
    };
    let Ok(creds) = std::str::from_utf8(&decoded) else {
        return false;
    };
    let expected = format!("{user}:{password}");
    creds == expected
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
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

    let bytes = input.as_bytes();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn msg_type_and_proto_constants_match_upstream() {
        assert_eq!(HTTPD_MSG_NONE, 0);
        assert_eq!(HTTPD_MSG_TEARDOWN, 11);
        assert_eq!(HTTPD_MSG_MAX, 12);
        assert_eq!(HttpdMsgType::COUNT, HTTPD_MSG_MAX);

        for raw in 0..(HTTPD_MSG_MAX as u8) {
            let ty = HttpdMsgType::from_u8(raw).expect("valid msg type");
            assert_eq!(ty.as_u8(), raw);
        }
        assert!(HttpdMsgType::from_u8(HTTPD_MSG_MAX as u8).is_none());

        assert_eq!(
            HttpdMsgType::from_method_name("GET_PARAMETER"),
            Some((HttpdMsgType::GetParameter, HttpdProto::Rtsp))
        );
        assert_eq!(
            HttpdMsgType::from_method_name("POST"),
            Some((HttpdMsgType::Post, HttpdProto::Http))
        );
        assert_eq!(HttpdProto::from_u8(HTTPD_PROTO_HTTP0), Some(HttpdProto::Http0));
    }

    #[test]
    fn message_headers_are_case_insensitive_and_body_resets_offset() {
        let mut msg = HttpdMessage::new_query(HttpdMsgType::Get, "/stream.ts");
        httpd_msg_add(&mut msg, "Content-Type", "video/mp2t");
        httpd_msg_add(&mut msg, "User-Agent", "MediaStrike/1.0");

        assert_eq!(httpd_msg_get(&msg, "content-type"), "video/mp2t");
        assert_eq!(httpd_msg_get(&msg, "USER-AGENT"), "MediaStrike/1.0");
        assert_eq!(httpd_msg_get(&msg, "X-Missing"), "");
        assert_eq!(msg.headers_len(), 2);

        msg.body_offset = 42;
        msg.set_body(b"hello".to_vec());
        assert_eq!(msg.body_offset, 0);
        assert_eq!(msg.body_len(), 5);

        msg.reset();
        assert_eq!(msg.msg_type, HttpdMsgType::None);
        assert_eq!(msg.headers_len(), 0);
        assert_eq!(msg.body_len(), 0);
    }

    #[test]
    fn url_catch_dispatch_and_duplicate_rejection() {
        let mut host = vlc_http_host_new(Some("127.0.0.1"), 8080).unwrap();
        let url_id = host.url_new("/status", None, None).unwrap();
        assert!(host.url_new("/status", None, None).is_err());

        host.url_catch(
            url_id,
            HttpdMsgType::Get,
            Box::new(|client, answer, query| {
                assert_eq!(query.url.as_deref(), Some("/status"));
                assert!(client.is_some());
                answer.add_header("Content-Type", "text/plain");
                answer.set_body(b"ok".to_vec());
                Ok(())
            }),
        )
        .unwrap();

        let client = HttpdClient::new(
            HttpdClientId(7),
            Some("127.0.0.1:50001".parse().unwrap()),
            Some("127.0.0.1:8080".parse().unwrap()),
        );
        assert_eq!(
            httpd_client_ip(&client),
            Some(("127.0.0.1".to_owned(), 50001))
        );
        assert_eq!(
            httpd_server_ip(&client),
            Some(("127.0.0.1".to_owned(), 8080))
        );

        let query = HttpdMessage::new_query(HttpdMsgType::Get, "/status");
        let answer = host.dispatch(Some(&client), &query).unwrap();
        assert_eq!(answer.status, 200);
        assert_eq!(answer.body, b"ok");
        assert_eq!(httpd_msg_get(&answer, "content-type"), "text/plain");

        let post_query = HttpdMessage::new_query(HttpdMsgType::Post, "/status");
        let post_answer = host.dispatch(Some(&client), &post_query).unwrap();
        assert_eq!(post_answer.status, 405);

        host.url_delete(url_id).unwrap();
        assert_eq!(host.url_count(), 0);
        httpd_host_delete(host);
    }

    #[test]
    fn high_level_redirect_file_stream_and_basic_auth() {
        let mut host = vlc_rtsp_host_new(None, 8554).unwrap();
        let redir_id = host.redirect_new("/live.ts", "/").unwrap();
        let stream_id = host
            .stream_new("/live.ts", Some("video/mp2t"), Some("vlc"), Some("secret"))
            .unwrap();
        host.stream_header(stream_id, b"HDR").unwrap();
        host.stream_send(stream_id, &VlcFrame::new(b"PKT1".to_vec()))
            .unwrap();
        host.stream_set_http_headers(
            stream_id,
            &[HttpdHeader::new("Cache-Control", "no-store")],
        )
        .unwrap();

        let redir_resp = host
            .dispatch(None, &HttpdMessage::new_query(HttpdMsgType::Get, "/"))
            .unwrap();
        assert_eq!(redir_resp.status, 301);
        assert_eq!(httpd_msg_get(&redir_resp, "Location"), "/live.ts");

        // Missing auth -> 401
        let unauth = host
            .dispatch(None, &HttpdMessage::new_query(HttpdMsgType::Get, "/live.ts"))
            .unwrap();
        assert_eq!(unauth.status, 401);

        // Valid Basic auth ("vlc:secret" -> "dmxjOnNlY3JldA==") -> 200 + payload
        let mut authed_q = HttpdMessage::new_query(HttpdMsgType::Get, "/live.ts");
        authed_q.add_header("Authorization", "Basic dmxjOnNlY3JldA==");
        let authed = host.dispatch(None, &authed_q).unwrap();
        assert_eq!(authed.status, 200);
        assert_eq!(httpd_msg_get(&authed, "Cache-Control"), "no-store");
        assert_eq!(authed.body, b"HDRPKT1");

        host.redirect_delete(redir_id).unwrap();
        host.stream_delete(stream_id).unwrap();
    }

    #[test]
    fn file_and_handler_endpoints_dispatch_and_delete() {
        let mut host = vlc_https_host_new(Some("0.0.0.0"), 8443).unwrap();
        let file_id = host
            .file_new(
                "/playlist.m3u",
                Some("audio/x-mpegurl"),
                None,
                None,
                Box::new(|info, req| {
                    let prefix = req
                        .and_then(|b| std::str::from_utf8(b).ok())
                        .unwrap_or("default");
                    Ok(format!("#EXTM3U\n# {}\n{}\n", info.mime, prefix).into_bytes())
                }),
            )
            .unwrap();

        let handler_id = host
            .handler_new(
                "/echo",
                None,
                None,
                Box::new(|_info, req| {
                    let mut out = Vec::new();
                    out.extend_from_slice(req.url.as_bytes());
                    out.push(b':');
                    out.extend_from_slice(req.body);
                    Ok(out)
                }),
            )
            .unwrap();

        let mut file_q = HttpdMessage::new_query(HttpdMsgType::Get, "/playlist.m3u");
        file_q.args = Some(b"ch1".to_vec());
        let file_resp = host.dispatch(None, &file_q).unwrap();
        assert_eq!(file_resp.status, 200);
        assert_eq!(httpd_msg_get(&file_resp, "Content-Type"), "audio/x-mpegurl");
        assert_eq!(file_resp.body, b"#EXTM3U\n# audio/x-mpegurl\nch1\n");

        let head_resp = host
            .dispatch(None, &HttpdMessage::new_query(HttpdMsgType::Head, "/playlist.m3u"))
            .unwrap();
        assert_eq!(head_resp.status, 200);
        assert!(head_resp.body.is_empty());

        let mut echo_q = HttpdMessage::new_query(HttpdMsgType::Post, "/echo");
        echo_q.set_body(b"ping".to_vec());
        let echo_resp = host.dispatch(None, &echo_q).unwrap();
        assert_eq!(echo_resp.status, 200);
        assert_eq!(echo_resp.body, b"/echo:ping");

        let removed_file = host.file_delete(file_id).unwrap();
        assert_eq!(removed_file.url, "/playlist.m3u");
        let removed_handler = host.handler_delete(handler_id).unwrap();
        assert_eq!(removed_handler.url, "/echo");
        assert_eq!(host.url_count(), 0);
    }
}
