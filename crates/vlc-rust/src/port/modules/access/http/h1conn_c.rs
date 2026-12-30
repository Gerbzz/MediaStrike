//! Pure-Rust port of `videolan/vlc` `modules/access/http/h1conn.c`
//! (HTTP/1.x connection and stream handling).
//!
//! Upstream provenance:
//! - Source file: `modules/access/http/h1conn.c` (Copyright © 2015 Rémi Denis-Courmont)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::cell::RefCell;
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::rc::Rc;

use crate::prelude::*;

/// Increment step when growing the HTTP header receive buffer (matches C `2048`).
pub const VLC_HTTP_HEADER_CHUNK_SIZE: usize = 2048;

/// Maximum permitted HTTP response header size in bytes (matches C `65536`).
pub const VLC_HTTP_MAX_HEADER_SIZE: usize = 65536;

/// Default read chunk size per `stream_read` call (matches C `2048`).
pub const VLC_HTTP_READ_CHUNK_SIZE: usize = 2048;

/// Sentinel indicating unknown HTTP payload length (matches C `UINTMAX_MAX`).
pub const VLC_HTTP_CONTENT_LENGTH_UNKNOWN: u64 = u64::MAX;

/// Header termination sequence `\r\n\r\n`.
const HTTP_HEADER_END: [u8; 4] = *b"\r\n\r\n";

/// Computes how many bytes can safely be read from the socket while scanning for
/// the `\r\n\r\n` header terminator without over-reading into the response body.
///
/// Mirrors `vlc_http_can_read` in `modules/access/http/h1conn.c`.
pub fn vlc_http_can_read(buf: &[u8]) -> usize {
    let len = buf.len();
    for i in (1..=4).rev() {
        if len >= i && buf[len - i..] == HTTP_HEADER_END[..i] {
            return 4 - i;
        }
    }
    4
}

/// Extracts the minor HTTP/1.x version digit from a status/message line.
///
/// Returns `0` for `"HTTP/1.0 ..."`, `1` for `"HTTP/1.1 ..."`, or `-1` if the
/// prefix does not match `"HTTP/1.<digit>"`.
///
/// Mirrors `vlc_http_minor` in `modules/access/http/h1conn.c`.
pub fn vlc_http_minor(msg: &[u8]) -> i32 {
    let Some(rest) = msg.strip_prefix(b"HTTP/1.") else {
        return -1;
    };
    match rest.first() {
        Some(b) if b.is_ascii_digit() => (b - b'0') as i32,
        _ => -1,
    }
}

/// Diagnostics callback sink for HTTP/1.x connection events (`vlc_http_dbg` / `vlc_http_err`).
pub trait VlcHttpLogSink {
    fn debug(&mut self, msg: &str);
    fn error(&mut self, msg: &str);
}

/// Default no-op or buffered context mirroring opaque `void *ctx` in `h1conn.c`.
#[derive(Debug, Default, Clone)]
pub struct VlcHttpContext {
    pub logs: Vec<String>,
    pub capture_logs: bool,
}

impl VlcHttpContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capture() -> Self {
        Self {
            logs: Vec::new(),
            capture_logs: true,
        }
    }
}

impl VlcHttpLogSink for VlcHttpContext {
    fn debug(&mut self, msg: &str) {
        if self.capture_logs {
            self.logs.push(format!("dbg: {msg}"));
        }
    }

    fn error(&mut self, msg: &str) {
        if self.capture_logs {
            self.logs.push(format!("err: {msg}"));
        }
    }
}

/// Transport abstraction mirroring `vlc_tls_t` (`vlc_tls_Read`, `vlc_tls_Write`,
/// `vlc_tls_Shutdown`, `vlc_tls_Close`).
pub trait VlcTls {
    /// Reads up to `buf.len()` bytes. When `waitall` is `true`, blocks/loops until
    /// `buf.len()` bytes are read or EOF is reached (returning `< buf.len()` on EOF).
    fn read(&mut self, buf: &mut [u8], waitall: bool) -> VlcResult<usize>;

    /// Writes `buf` and returns the number of bytes written.
    fn write(&mut self, buf: &[u8]) -> VlcResult<usize>;

    /// Shuts down the TLS/TCP session (`duplex = true` closes both directions).
    fn shutdown(&mut self, duplex: bool) -> VlcResult<()>;

    /// Closes the underlying transport handle.
    fn close(&mut self);
}

/// Standard `std::net::TcpStream` implementation of [`VlcTls`] for plain HTTP/1.x.
#[derive(Debug)]
pub struct TcpVlcTls {
    stream: Option<TcpStream>,
}

impl TcpVlcTls {
    pub fn new(stream: TcpStream) -> Self {
        Self {
            stream: Some(stream),
        }
    }

    pub fn connect(addr: &SocketAddr) -> VlcResult<Self> {
        let stream = TcpStream::connect(addr)
            .map_err(|e| VlcError::Io(format!("socket connect error: {e}")))?;
        Ok(Self::new(stream))
    }
}

impl VlcTls for TcpVlcTls {
    fn read(&mut self, buf: &mut [u8], waitall: bool) -> VlcResult<usize> {
        let stream = self
            .stream
            .as_mut()
            .ok_or_else(|| VlcError::Io("stream closed".into()))?;

        if !waitall {
            loop {
                match stream.read(buf) {
                    Ok(n) => return Ok(n),
                    Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                    Err(e) => return Err(VlcError::Io(format!("socket read error: {e}"))),
                }
            }
        }

        let mut total = 0;
        while total < buf.len() {
            match stream.read(&mut buf[total..]) {
                Ok(0) => break,
                Ok(n) => total += n,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => return Err(VlcError::Io(format!("socket read error: {e}"))),
            }
        }
        Ok(total)
    }

    fn write(&mut self, buf: &[u8]) -> VlcResult<usize> {
        let stream = self
            .stream
            .as_mut()
            .ok_or_else(|| VlcError::Io("stream closed".into()))?;
        let mut total = 0;
        while total < buf.len() {
            match stream.write(&buf[total..]) {
                Ok(0) => return Err(VlcError::Io("socket write returned 0 bytes".into())),
                Ok(n) => total += n,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => return Err(VlcError::Io(format!("socket write error: {e}"))),
            }
        }
        Ok(total)
    }

    fn shutdown(&mut self, duplex: bool) -> VlcResult<()> {
        if let Some(stream) = self.stream.as_ref() {
            let how = if duplex {
                std::net::Shutdown::Both
            } else {
                std::net::Shutdown::Write
            };
            let _ = stream.shutdown(how);
        }
        Ok(())
    }

    fn close(&mut self) {
        self.stream = None;
    }
}

/// Receives HTTP/1.x response line and headers up to `\r\n\r\n`, capped at
/// [`VLC_HTTP_MAX_HEADER_SIZE`].
///
/// Mirrors `vlc_https_headers_recv` in `modules/access/http/h1conn.c`.
pub fn vlc_https_headers_recv<T: VlcTls>(tls: &mut T) -> VlcResult<Vec<u8>> {
    let mut buf = Vec::new();
    let mut capacity: usize = 0;

    loop {
        let canread = vlc_http_can_read(&buf);
        if canread == 0 {
            break;
        }

        if buf.len() + canread >= capacity {
            capacity += VLC_HTTP_HEADER_CHUNK_SIZE;
            if capacity > VLC_HTTP_MAX_HEADER_SIZE {
                return Err(VlcError::Io(
                    "HTTP headers exceed maximum size (65536 bytes)".into(),
                ));
            }
            buf.reserve(capacity.saturating_sub(buf.capacity()));
        }

        let mut tmp = [0u8; 4];
        let val = tls.read(&mut tmp[..canread], true)?;
        if val != canread {
            return Err(VlcError::Io(
                "unexpected EOF while receiving HTTP headers".into(),
            ));
        }
        buf.extend_from_slice(&tmp[..canread]);
    }

    Ok(buf)
}

/// Returns `true` if `b` is an HTTP token character (`tchar` per RFC 7230 §3.2.6).
fn is_http_tchar(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'!' | b'#'
                | b'$'
                | b'%'
                | b'&'
                | b'\''
                | b'*'
                | b'+'
                | b'-'
                | b'.'
                | b'^'
                | b'_'
                | b'`'
                | b'|'
                | b'~'
        )
}

/// Finds the following token in an HTTP header field value.
///
/// Mirrors `vlc_http_next_token` in `modules/access/http/message.h`.
pub fn vlc_http_next_token(s: &str) -> Option<&str> {
    let bytes = s.as_bytes();
    let mut idx = 0;

    // Skip current token
    while idx < bytes.len() && is_http_tchar(bytes[idx]) {
        idx += 1;
    }

    // Skip delimiters (OWS and commas)
    while idx < bytes.len() && matches!(bytes[idx], b' ' | b'\t' | b',') {
        idx += 1;
    }

    if idx < bytes.len() {
        Some(&s[idx..])
    } else {
        None
    }
}

/// Finds the first occurrence of `token` in a comma/OWS-delimited HTTP field value,
/// returning a slice starting at that token.
fn find_token_in_value<'a>(value: &'a str, token: &str) -> Option<&'a str> {
    let mut cur = value.trim_start_matches([' ', '\t', ',']);
    while !cur.is_empty() {
        let len = cur
            .as_bytes()
            .iter()
            .take_while(|&&b| is_http_tchar(b))
            .count();
        if len > 0 {
            let candidate = &cur[..len];
            if candidate.eq_ignore_ascii_case(token) {
                return Some(cur);
            }
            cur = &cur[len..];
        } else {
            // Skip unexpected non-token separator characters until next delimiter/token.
            let skip = cur
                .as_bytes()
                .iter()
                .take_while(|&&b| !is_http_tchar(b) && b != b',' && b != b' ' && b != b'\t')
                .count();
            if skip == 0 {
                break;
            }
            cur = &cur[skip..];
        }
        cur = cur.trim_start_matches([' ', '\t', ',']);
    }
    None
}

/// Pure-Rust representation of `struct vlc_http_msg` for HTTP/1.x requests & responses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcHttpMsg {
    pub status: Option<i32>,
    pub method: Option<String>,
    pub scheme: Option<String>,
    pub authority: Option<String>,
    pub path: Option<String>,
    pub headers: Vec<(String, String)>,
}

impl VlcHttpMsg {
    /// Creates an HTTP request message (`vlc_http_req_create`).
    pub fn new_request(
        method: impl Into<String>,
        scheme: Option<impl Into<String>>,
        authority: Option<impl Into<String>>,
        path: Option<impl Into<String>>,
    ) -> Self {
        Self {
            status: None,
            method: Some(method.into()),
            scheme: scheme.map(Into::into),
            authority: authority.map(Into::into),
            path: path.map(Into::into),
            headers: Vec::new(),
        }
    }

    /// Creates an HTTP response message (`vlc_http_resp_create`).
    pub fn new_response(status: i32) -> Self {
        Self {
            status: Some(status),
            method: None,
            scheme: None,
            authority: None,
            path: None,
            headers: Vec::new(),
        }
    }

    /// Appends a header field (`vlc_http_msg_add_header`).
    pub fn add_header(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.headers.push((name.into(), value.into()));
    }

    /// Looks up a header field case-insensitively, folding repeated fields with `", "`
    /// (`vlc_http_msg_get_header`).
    pub fn get_header(&self, name: &str) -> Option<String> {
        let mut matched = Vec::new();
        for (k, v) in &self.headers {
            if k.eq_ignore_ascii_case(name) {
                matched.push(v.as_str());
            }
        }
        if matched.is_empty() {
            None
        } else {
            Some(matched.join(", "))
        }
    }

    /// Looks up a token within a header field (`vlc_http_msg_get_token`).
    pub fn get_token(&self, field: &str, token: &str) -> Option<String> {
        let val = self.get_header(field)?;
        find_token_in_value(&val, token).map(|s| s.to_string())
    }

    /// Returns the response status code, or negative if this message is a request.
    pub fn get_status(&self) -> i32 {
        self.status.unwrap_or(-1)
    }

    /// Determines total payload length in bytes, or [`VLC_HTTP_CONTENT_LENGTH_UNKNOWN`]
    /// if unknown or chunked (`vlc_http_msg_get_size`).
    pub fn get_size(&self) -> u64 {
        if self.get_header("Transfer-Encoding").is_some() {
            return VLC_HTTP_CONTENT_LENGTH_UNKNOWN;
        }
        if let Some(cl) = self.get_header("Content-Length") {
            if let Ok(n) = cl.trim().parse::<u64>() {
                return n;
            }
        }
        if let Some(status) = self.status {
            if (100..200).contains(&status) || status == 204 || status == 304 {
                return 0;
            }
        }
        VLC_HTTP_CONTENT_LENGTH_UNKNOWN
    }

    /// Serializes an HTTP/1.1 request/response header block (`vlc_http_msg_format`).
    pub fn format(&self, proxied: bool, chunked: bool) -> VlcResult<Vec<u8>> {
        let mut out = String::new();
        if let Some(status) = self.status {
            out.push_str(&format!("HTTP/1.1 {status} OK\r\n"));
        } else {
            let method = self
                .method
                .as_deref()
                .ok_or_else(|| VlcError::InvalidArg("HTTP request missing method".into()))?;
            let path = self.path.as_deref().unwrap_or("/");
            if proxied {
                if let (Some(scheme), Some(authority)) =
                    (self.scheme.as_deref(), self.authority.as_deref())
                {
                    out.push_str(&format!("{method} {scheme}://{authority}{path} HTTP/1.1\r\n"));
                } else if let Some(authority) = self.authority.as_deref() {
                    out.push_str(&format!("{method} {authority}{path} HTTP/1.1\r\n"));
                } else {
                    out.push_str(&format!("{method} {path} HTTP/1.1\r\n"));
                }
            } else {
                out.push_str(&format!("{method} {path} HTTP/1.1\r\n"));
            }

            if let Some(authority) = self.authority.as_deref() {
                if !self
                    .headers
                    .iter()
                    .any(|(k, _)| k.eq_ignore_ascii_case("Host"))
                {
                    out.push_str(&format!("Host: {authority}\r\n"));
                }
            }
        }

        for (k, v) in &self.headers {
            out.push_str(&format!("{k}: {v}\r\n"));
        }

        if chunked {
            out.push_str("Transfer-Encoding: chunked\r\n");
        }

        out.push_str("\r\n");
        Ok(out.into_bytes())
    }

    /// Parses an HTTP/1.x response header block (`vlc_http_msg_headers`).
    pub fn parse_headers(raw: &[u8]) -> VlcResult<Self> {
        let text = std::str::from_utf8(raw)
            .map_err(|_| VlcError::InvalidArg("HTTP headers are not valid UTF-8".into()))?;

        let header_block = text.strip_suffix("\r\n\r\n").unwrap_or(text);
        let mut lines = header_block.split("\r\n");

        let start_line = lines
            .next()
            .ok_or_else(|| VlcError::InvalidArg("empty HTTP header block".into()))?;

        if vlc_http_minor(start_line.as_bytes()) < 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid HTTP/1.x status line: {start_line}"
            )));
        }

        let mut parts = start_line.splitn(3, ' ');
        let _version = parts.next();
        let status_str = parts
            .next()
            .ok_or_else(|| VlcError::InvalidArg("missing HTTP status code".into()))?;

        if status_str.len() != 3 || !status_str.bytes().all(|b| b.is_ascii_digit()) {
            return Err(VlcError::InvalidArg(format!(
                "invalid HTTP status code: {status_str}"
            )));
        }
        let status: i32 = status_str
            .parse()
            .map_err(|_| VlcError::InvalidArg("invalid HTTP status code".into()))?;

        let mut msg = Self::new_response(status);
        for line in lines {
            if line.is_empty() {
                continue;
            }
            let (name, val) = line
                .split_once(':')
                .ok_or_else(|| VlcError::InvalidArg(format!("malformed header line: {line}")))?;
            if name.is_empty() || !name.bytes().all(is_http_tchar) {
                return Err(VlcError::InvalidArg(format!("invalid header name: {name}")));
            }
            let trimmed_val = val.trim_matches(|c| c == ' ' || c == '\t');
            msg.add_header(name, trimmed_val);
        }

        Ok(msg)
    }
}

/// Writes an HTTP/1.1 chunked payload block (`vlc_https_chunked_write`).
///
/// When `data` is non-empty, writes `<hex-len>\r\n<data>\r\n`. When `eos` is
/// `true`, appends the terminating `0\r\n\r\n` chunk.
pub fn vlc_https_chunked_write<T: VlcTls>(
    tls: &mut T,
    data: &[u8],
    eos: bool,
) -> VlcResult<usize> {
    if !data.is_empty() {
        let prefix = format!("{:x}\r\n", data.len());
        let w = tls.write(prefix.as_bytes())?;
        if w < prefix.len() {
            return Err(VlcError::Io("short write on chunk header".into()));
        }
        let w = tls.write(data)?;
        if w < data.len() {
            return Err(VlcError::Io("short write on chunk payload".into()));
        }
        let w = tls.write(b"\r\n")?;
        if w < 2 {
            return Err(VlcError::Io("short write on chunk trailer CRLF".into()));
        }
    }

    if eos {
        let w = tls.write(b"0\r\n\r\n")?;
        if w < 5 {
            return Err(VlcError::Io("short write on chunked terminator".into()));
        }
    }

    Ok(data.len())
}

/// Incremental HTTP/1.1 chunked transfer-encoding decoder state (`vlc_chunked_open`).
#[derive(Debug, Clone, Eq, PartialEq)]
enum ChunkReadPhase {
    ReadSize,
    ReadData { remaining: usize },
    ReadChunkCrlf,
    ReadTrailers,
    Eof,
}

#[derive(Debug, Clone)]
struct VlcChunkedState {
    phase: ChunkReadPhase,
}

impl VlcChunkedState {
    fn new() -> Self {
        Self {
            phase: ChunkReadPhase::ReadSize,
        }
    }

    fn read_line<T: VlcTls>(tls: &mut T) -> VlcResult<Vec<u8>> {
        let mut line = Vec::new();
        let mut byte = [0u8; 1];
        loop {
            if line.len() >= 4096 {
                return Err(VlcError::Io("chunked line exceeds 4096 bytes".into()));
            }
            let n = tls.read(&mut byte, true)?;
            if n == 0 {
                return Err(VlcError::Io("unexpected EOF in chunked stream".into()));
            }
            line.push(byte[0]);
            if line.ends_with(b"\r\n") {
                line.truncate(line.len() - 2);
                return Ok(line);
            }
        }
    }

    fn read_frame<T: VlcTls>(&mut self, tls: &mut T) -> VlcResult<Option<VlcFrame>> {
        loop {
            match self.phase {
                ChunkReadPhase::ReadSize => {
                    let line = Self::read_line(tls)?;
                    let size_part = line
                        .split(|&b| b == b';')
                        .next()
                        .unwrap_or(&[])
                        .trim_ascii();
                    let size_str = std::str::from_utf8(size_part).map_err(|_| {
                        VlcError::InvalidArg("non-UTF-8 chunk size".into())
                    })?;
                    let chunk_len = usize::from_str_radix(size_str, 16).map_err(|_| {
                        VlcError::InvalidArg(format!("invalid chunk size: {size_str}"))
                    })?;
                    if chunk_len == 0 {
                        self.phase = ChunkReadPhase::ReadTrailers;
                    } else {
                        self.phase = ChunkReadPhase::ReadData {
                            remaining: chunk_len,
                        };
                    }
                }
                ChunkReadPhase::ReadData { remaining } => {
                    let to_read = remaining.min(VLC_HTTP_READ_CHUNK_SIZE);
                    let mut buf = vec![0u8; to_read];
                    let n = tls.read(&mut buf, false)?;
                    if n == 0 {
                        return Err(VlcError::Io(
                            "connection reset by peer while reading chunk".into(),
                        ));
                    }
                    buf.truncate(n);
                    let new_rem = remaining - n;
                    if new_rem == 0 {
                        self.phase = ChunkReadPhase::ReadChunkCrlf;
                    } else {
                        self.phase = ChunkReadPhase::ReadData { remaining: new_rem };
                    }
                    return Ok(Some(VlcFrame::new(buf)));
                }
                ChunkReadPhase::ReadChunkCrlf => {
                    let mut crlf = [0u8; 2];
                    let n = tls.read(&mut crlf, true)?;
                    if n != 2 || crlf != *b"\r\n" {
                        return Err(VlcError::Io("missing CRLF after HTTP chunk".into()));
                    }
                    self.phase = ChunkReadPhase::ReadSize;
                }
                ChunkReadPhase::ReadTrailers => {
                    let line = Self::read_line(tls)?;
                    if line.is_empty() {
                        self.phase = ChunkReadPhase::Eof;
                        return Ok(None);
                    }
                }
                ChunkReadPhase::Eof => return Ok(None),
            }
        }
    }
}

/// Pure-Rust port of `struct vlc_h1_conn` in `modules/access/http/h1conn.c`.
///
/// Manages an HTTP/1.x connection and its single active request/response stream,
/// supporting HTTP/1.1 keep-alive connection reuse, `Connection: close`,
/// `Content-Length`, and `Transfer-Encoding: chunked`.
pub struct VlcH1Conn<T: VlcTls, C: VlcHttpLogSink = VlcHttpContext> {
    tls: Option<T>,
    content_length: u64,
    connection_close: bool,
    active: bool,
    released: bool,
    proxy: bool,
    chunked_read: Option<VlcChunkedState>,
    opaque: C,
}

impl<T: VlcTls, C: VlcHttpLogSink> VlcH1Conn<T, C> {
    /// Creates an HTTP/1.x connection (`vlc_h1_conn_create`).
    pub fn new(opaque: C, tls: T, proxy: bool) -> Self {
        Self {
            tls: Some(tls),
            content_length: 0,
            connection_close: false,
            active: false,
            released: false,
            proxy,
            chunked_read: None,
            opaque,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn is_released(&self) -> bool {
        self.released
    }

    pub fn is_open(&self) -> bool {
        self.tls.is_some()
    }

    pub fn content_length(&self) -> u64 {
        self.content_length
    }

    pub fn connection_close(&self) -> bool {
        self.connection_close
    }

    pub fn context(&self) -> &C {
        &self.opaque
    }

    /// Shuts down and closes the underlying transport on fatal stream/protocol errors
    /// (`vlc_h1_stream_fatal`).
    fn stream_fatal(&mut self) {
        if let Some(mut tls) = self.tls.take() {
            self.opaque.debug("connection failed");
            let _ = tls.shutdown(true);
            tls.close();
        }
    }

    /// Destroys the connection transport when `!active && released` (`vlc_h1_conn_destroy`).
    fn destroy_inner(&mut self) {
        debug_assert!(!self.active);
        debug_assert!(self.released);

        if let Some(mut tls) = self.tls.take() {
            let _ = tls.shutdown(true);
            tls.close();
        }
    }

    /// Opens an HTTP/1.x stream by formatting and transmitting `req`
    /// (`vlc_h1_stream_open`).
    pub fn stream_open(&mut self, req: &VlcHttpMsg, has_data: bool) -> VlcResult<()> {
        if self.active || self.tls.is_none() {
            return Err(VlcError::InvalidArg(
                "HTTP/1.x connection is busy or closed".into(),
            ));
        }

        let payload = req.format(self.proxy, has_data)?;
        if let Ok(text) = std::str::from_utf8(&payload) {
            self.opaque.debug(&format!("outgoing request:\n{text}"));
        }

        let write_res = match self.tls.as_mut() {
            Some(tls) => tls.write(&payload),
            None => unreachable!(),
        };

        match write_res {
            Ok(n) if n >= payload.len() => {
                self.active = true;
                self.content_length = 0;
                self.connection_close = false;
                self.chunked_read = None;
                Ok(())
            }
            Ok(_) => {
                self.stream_fatal();
                Err(VlcError::Io("short write on outgoing HTTP request".into()))
            }
            Err(e) => {
                self.stream_fatal();
                Err(e)
            }
        }
    }

    /// Waits for and parses the next HTTP/1.x response header block
    /// (`vlc_h1_stream_wait`).
    pub fn stream_wait(&mut self) -> VlcResult<VlcHttpMsg> {
        assert!(self.active, "vlc_h1_stream_wait called on inactive stream");

        let payload = {
            let Some(tls) = self.tls.as_mut() else {
                return Err(VlcError::Io("HTTP/1.x connection closed".into()));
            };
            match vlc_https_headers_recv(tls) {
                Ok(p) => p,
                Err(e) => {
                    self.stream_fatal();
                    return Err(e);
                }
            }
        };

        if let Ok(text) = std::str::from_utf8(&payload) {
            self.opaque.debug(&format!("incoming response:\n{text}"));
        }

        let minor = vlc_http_minor(&payload);
        let resp = match VlcHttpMsg::parse_headers(&payload) {
            Ok(r) if minor >= 0 => r,
            Ok(_) => {
                self.stream_fatal();
                return Err(VlcError::InvalidArg("invalid HTTP/1.x minor version".into()));
            }
            Err(e) => {
                self.stream_fatal();
                return Err(e);
            }
        };

        self.content_length = resp.get_size();
        self.connection_close = false;

        if minor >= 1 {
            if resp.get_token("Connection", "close").is_some() {
                self.connection_close = true;
            }

            if let Some(te_tok) = resp.get_token("Transfer-Encoding", "chunked") {
                if vlc_http_next_token(&te_tok).is_some() {
                    self.stream_fatal();
                    return Err(VlcError::Unsupported(
                        "unsupported HTTP/1.1 Transfer-Encoding".into(),
                    ));
                }
                debug_assert_eq!(self.content_length, VLC_HTTP_CONTENT_LENGTH_UNKNOWN);
                self.chunked_read = Some(VlcChunkedState::new());
            }
        } else {
            self.connection_close = true;
        }

        Ok(resp)
    }

    /// Writes request body payload using HTTP/1.1 chunked encoding
    /// (`vlc_h1_stream_write`).
    pub fn stream_write(&mut self, data: &[u8], eos: bool) -> VlcResult<usize> {
        assert!(self.active, "vlc_h1_stream_write called on inactive stream");

        let Some(tls) = self.tls.as_mut() else {
            return Err(VlcError::Io("broken pipe (EPIPE)".into()));
        };

        vlc_https_chunked_write(tls, data, eos)
    }

    /// Reads the next response payload frame, returning `Ok(None)` at EOF
    /// (`vlc_h1_stream_read`).
    pub fn stream_read(&mut self) -> VlcResult<Option<VlcFrame>> {
        assert!(self.active, "vlc_h1_stream_read called on inactive stream");

        let Some(tls) = self.tls.as_mut() else {
            return Err(VlcError::Io("HTTP/1.x connection closed".into()));
        };

        if let Some(chunked) = self.chunked_read.as_mut() {
            return chunked.read_frame(tls);
        }

        let mut size = VLC_HTTP_READ_CHUNK_SIZE;
        if (size as u64) > self.content_length {
            size = self.content_length as usize;
        }
        if size == 0 {
            return Ok(None);
        }

        let mut buf = vec![0u8; size];
        let val = tls.read(&mut buf, false)?;
        if val == 0 {
            if self.content_length != VLC_HTTP_CONTENT_LENGTH_UNKNOWN {
                return Err(VlcError::Io("connection reset by peer (ECONNRESET)".into()));
            }
            return Ok(None);
        }

        buf.truncate(val);
        if self.content_length != VLC_HTTP_CONTENT_LENGTH_UNKNOWN {
            self.content_length -= val as u64;
        }

        Ok(Some(VlcFrame::new(buf)))
    }

    /// Closes the active stream (`vlc_h1_stream_close`).
    ///
    /// Forces connection teardown when `abort` is `true`, the server sent
    /// `Connection: close` (or HTTP/1.0), or unread `Content-Length` bytes remain.
    /// If the connection handle has already been released, destroys the connection.
    pub fn stream_close(&mut self, mut abort: bool) {
        assert!(self.active, "vlc_h1_stream_close called on inactive stream");

        if self.connection_close {
            // Server requested closing the connection after this stream.
            abort = true;
        }

        if self.content_length > 0 && self.content_length != VLC_HTTP_CONTENT_LENGTH_UNKNOWN {
            // Client left some data to be read, so pipelining is impossible.
            abort = true;
        }

        if abort {
            // Shut the underlying connection down and prevent reuse.
            self.stream_fatal();
        }

        self.active = false;
        self.chunked_read = None;

        if self.released {
            self.destroy_inner();
        }
    }

    /// Releases caller ownership of the connection (`vlc_h1_conn_release`).
    ///
    /// If no stream is currently active, tears down the connection immediately;
    /// otherwise teardown is deferred until [`Self::stream_close`].
    pub fn release(&mut self) {
        assert!(!self.released, "vlc_h1_conn_release called twice");
        self.released = true;

        if !self.active {
            self.destroy_inner();
        }
    }
}

impl<T: VlcTls, C: VlcHttpLogSink> Drop for VlcH1Conn<T, C> {
    fn drop(&mut self) {
        if let Some(mut tls) = self.tls.take() {
            let _ = tls.shutdown(true);
            tls.close();
        }
    }
}

/// Shared connection handle mirroring `struct vlc_http_conn *` returned by
/// `vlc_h1_conn_create`.
pub struct VlcH1ConnHandle<T: VlcTls, C: VlcHttpLogSink = VlcHttpContext> {
    inner: Rc<RefCell<VlcH1Conn<T, C>>>,
}

impl<T: VlcTls, C: VlcHttpLogSink> Clone for VlcH1ConnHandle<T, C> {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
        }
    }
}

impl<T: VlcTls, C: VlcHttpLogSink> VlcH1ConnHandle<T, C> {
    /// Creates a new shared HTTP/1.x connection (`vlc_h1_conn_create`).
    pub fn create(ctx: C, tls: T, proxy: bool) -> Self {
        Self {
            inner: Rc::new(RefCell::new(VlcH1Conn::new(ctx, tls, proxy))),
        }
    }

    /// Opens a stream on this connection (`vlc_http_stream_open`).
    pub fn stream_open(&self, req: &VlcHttpMsg, has_data: bool) -> VlcResult<VlcH1Stream<T, C>> {
        self.inner.borrow_mut().stream_open(req, has_data)?;
        Ok(VlcH1Stream {
            conn: Rc::clone(&self.inner),
            closed: false,
        })
    }

    /// Releases the caller's reference to the connection (`vlc_http_conn_release`).
    pub fn release(self) {
        self.inner.borrow_mut().release();
    }

    pub fn is_open(&self) -> bool {
        self.inner.borrow().is_open()
    }

    pub fn is_active(&self) -> bool {
        self.inner.borrow().is_active()
    }

    pub fn is_released(&self) -> bool {
        self.inner.borrow().is_released()
    }
}

/// Active HTTP/1.x stream handle mirroring `struct vlc_http_stream *`.
pub struct VlcH1Stream<T: VlcTls, C: VlcHttpLogSink = VlcHttpContext> {
    conn: Rc<RefCell<VlcH1Conn<T, C>>>,
    closed: bool,
}

impl<T: VlcTls, C: VlcHttpLogSink> VlcH1Stream<T, C> {
    /// Reads response headers (`vlc_http_stream_read_headers` / `vlc_h1_stream_wait`).
    pub fn read_headers(&mut self) -> VlcResult<VlcHttpMsg> {
        self.conn.borrow_mut().stream_wait()
    }

    /// Writes chunked request payload (`vlc_http_stream_write` / `vlc_h1_stream_write`).
    pub fn write(&mut self, data: &[u8], eos: bool) -> VlcResult<usize> {
        self.conn.borrow_mut().stream_write(data, eos)
    }

    /// Reads next response payload block (`vlc_http_stream_read` / `vlc_h1_stream_read`).
    pub fn read(&mut self) -> VlcResult<Option<VlcFrame>> {
        self.conn.borrow_mut().stream_read()
    }

    /// Closes the stream (`vlc_http_stream_close` / `vlc_h1_stream_close`).
    pub fn close(mut self, abort: bool) {
        self.closed = true;
        self.conn.borrow_mut().stream_close(abort);
    }
}

impl<T: VlcTls, C: VlcHttpLogSink> Drop for VlcH1Stream<T, C> {
    fn drop(&mut self) {
        if !self.closed && self.conn.borrow().is_active() {
            self.conn.borrow_mut().stream_close(true);
        }
    }
}

/// Creates a shared HTTP/1.x connection (`vlc_h1_conn_create`).
pub fn vlc_h1_conn_create<T: VlcTls, C: VlcHttpLogSink>(
    ctx: C,
    tls: T,
    proxy: bool,
) -> VlcH1ConnHandle<T, C> {
    VlcH1ConnHandle::create(ctx, tls, proxy)
}

/// Resolves `addrs` via a provided transport opener and sends an HTTP/1.x request
/// over the first working connection, respecting `idempotent` retry semantics.
///
/// Mirrors the address-loop and idempotency logic of `vlc_h1_request` in
/// `modules/access/http/h1conn.c`.
pub fn vlc_h1_request_with_addrs<T, C, F>(
    mut ctx: C,
    hostname: &str,
    addrs: &[SocketAddr],
    proxy: bool,
    req: &VlcHttpMsg,
    idempotent: bool,
    has_data: bool,
    keep_conn: bool,
    mut open_socket: F,
) -> VlcResult<(VlcH1Stream<T, C>, Option<VlcH1ConnHandle<T, C>>)>
where
    T: VlcTls,
    C: VlcHttpLogSink + Clone,
    F: FnMut(&SocketAddr, bool) -> VlcResult<T>,
{
    ctx.debug(&format!("resolving {hostname} ..."));

    let mut last_err = VlcError::Io(format!("all addresses failed for {hostname}"));

    for addr in addrs {
        let tcp = match open_socket(addr, idempotent) {
            Ok(t) => t,
            Err(e) => {
                ctx.error(&format!("socket error: {e}"));
                last_err = e;
                continue;
            }
        };

        let conn = vlc_h1_conn_create(ctx.clone(), tcp, proxy);
        match conn.stream_open(req, has_data) {
            Ok(stream) => {
                let returned_conn = if keep_conn {
                    Some(conn)
                } else {
                    conn.release();
                    None
                };
                return Ok((stream, returned_conn));
            }
            Err(e) => {
                last_err = e;
                conn.release();
                if !idempotent {
                    // If the request is nonidempotent, it cannot be resent.
                    break;
                }
            }
        }
    }

    Err(last_err)
}

/// Resolves `hostname:port`, connects via TCP, and sends an HTTP/1.x request.
///
/// Mirrors `vlc_h1_request` in `modules/access/http/h1conn.c`.
pub fn vlc_h1_request<C: VlcHttpLogSink + Clone>(
    mut ctx: C,
    hostname: &str,
    port: u16,
    proxy: bool,
    req: &VlcHttpMsg,
    idempotent: bool,
    has_data: bool,
    keep_conn: bool,
) -> VlcResult<(VlcH1Stream<TcpVlcTls, C>, Option<VlcH1ConnHandle<TcpVlcTls, C>>)> {
    ctx.debug(&format!("resolving {hostname} ..."));

    let addrs: Vec<SocketAddr> = (hostname, port)
        .to_socket_addrs()
        .map_err(|e| {
            let msg = format!("cannot resolve {hostname}: {e}");
            ctx.error(&msg);
            VlcError::Io(msg)
        })?
        .collect();

    if addrs.is_empty() {
        let msg = format!("cannot resolve {hostname}: no addresses returned");
        ctx.error(&msg);
        return Err(VlcError::NotFound(msg));
    }

    vlc_h1_request_with_addrs(
        ctx,
        hostname,
        &addrs,
        proxy,
        req,
        idempotent,
        has_data,
        keep_conn,
        |addr, _idempotent| TcpVlcTls::connect(addr),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::net::{IpAddr, Ipv4Addr};

    /// Deterministic in-memory transport for testing `VlcH1Conn` & `vlc_h1_request_with_addrs`.
    struct MockTls {
        rx: VecDeque<u8>,
        tx: Vec<u8>,
        fail_write: bool,
        shutdown_called: bool,
        closed: bool,
        max_read_chunk: usize,
    }

    impl MockTls {
        fn new(response_bytes: &[u8]) -> Self {
            Self {
                rx: response_bytes.iter().copied().collect(),
                tx: Vec::new(),
                fail_write: false,
                shutdown_called: false,
                closed: false,
                max_read_chunk: usize::MAX,
            }
        }
    }

    impl VlcTls for MockTls {
        fn read(&mut self, buf: &mut [u8], waitall: bool) -> VlcResult<usize> {
            let limit = if waitall {
                buf.len()
            } else {
                buf.len().min(self.max_read_chunk)
            };
            let mut n = 0;
            while n < limit {
                match self.rx.pop_front() {
                    Some(b) => {
                        buf[n] = b;
                        n += 1;
                    }
                    None => break,
                }
            }
            Ok(n)
        }

        fn write(&mut self, buf: &[u8]) -> VlcResult<usize> {
            if self.fail_write {
                return Err(VlcError::Io("simulated write failure".into()));
            }
            self.tx.extend_from_slice(buf);
            Ok(buf.len())
        }

        fn shutdown(&mut self, _duplex: bool) -> VlcResult<()> {
            self.shutdown_called = true;
            Ok(())
        }

        fn close(&mut self) {
            self.closed = true;
        }
    }

    #[test]
    fn test_can_read_and_http_minor() {
        assert_eq!(vlc_http_can_read(b""), 4);
        assert_eq!(vlc_http_can_read(b"HTTP/1.1 200 OK"), 4);
        assert_eq!(vlc_http_can_read(b"HTTP/1.1 200 OK\r"), 3);
        assert_eq!(vlc_http_can_read(b"HTTP/1.1 200 OK\r\n"), 2);
        assert_eq!(vlc_http_can_read(b"HTTP/1.1 200 OK\r\n\r"), 1);
        assert_eq!(vlc_http_can_read(b"HTTP/1.1 200 OK\r\n\r\n"), 0);
        assert_eq!(vlc_http_can_read(b"\r\r\n\r"), 1);

        assert_eq!(vlc_http_minor(b"HTTP/1.0 200 OK\r\n"), 0);
        assert_eq!(vlc_http_minor(b"HTTP/1.1 200 OK\r\n"), 1);
        assert_eq!(vlc_http_minor(b"HTTP/2.0 200 OK\r\n"), -1);
        assert_eq!(vlc_http_minor(b"GARBAGE"), -1);
    }

    #[test]
    fn test_keep_alive_content_length_and_abort_on_unread_body() {
        let raw_resp = b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\n\r\nhello world\
                         HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\n12345";
        let tls = MockTls::new(raw_resp);
        let mut conn = VlcH1Conn::new(VlcHttpContext::with_capture(), tls, false);

        let req = VlcHttpMsg::new_request("GET", Some("https"), Some("example.com"), Some("/a"));
        conn.stream_open(&req, false).expect("stream_open");
        let resp = conn.stream_wait().expect("stream_wait");
        assert_eq!(resp.get_status(), 200);
        assert_eq!(conn.content_length(), 11);
        assert!(!conn.connection_close());

        let frame = conn.stream_read().expect("read").expect("frame");
        assert_eq!(frame.data, b"hello world");
        assert_eq!(conn.stream_read().expect("eof"), None);

        // Cleanly finished stream keeps connection open for reuse.
        conn.stream_close(false);
        assert!(conn.is_open());
        assert!(!conn.is_active());
        assert!(!conn.context().logs.is_empty());

        // Second request leaves unread bytes -> stream_close must abort & close TLS.
        conn.stream_open(&req, false).expect("second stream_open");
        let resp2 = conn.stream_wait().expect("second stream_wait");
        assert_eq!(resp2.get_status(), 200);
        assert_eq!(conn.content_length(), 5);
        conn.stream_close(false);
        assert!(!conn.is_open());
    }

    #[test]
    fn test_chunked_response_and_deferred_release() {
        let raw_resp = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n\
                         5\r\nhello\r\n6\r\n world\r\n0\r\nX-Trailer: done\r\n\r\n";
        let tls = MockTls::new(raw_resp);
        let conn = vlc_h1_conn_create(VlcHttpContext::new(), tls, false);

        let req = VlcHttpMsg::new_request("POST", Some("http"), Some("example.com"), Some("/chunk"));
        let mut stream = conn.stream_open(&req, true).expect("open");
        assert_eq!(stream.write(b"abc", false).expect("chunk write"), 3);
        assert_eq!(stream.write(b"", true).expect("chunk eos"), 0);

        // Release connection while stream is still active: stays alive until stream_close.
        let conn_obs = conn.clone();
        conn.release();
        assert!(conn_obs.is_released());
        assert!(conn_obs.is_open());

        let resp = stream.read_headers().expect("headers");
        assert_eq!(resp.get_status(), 200);
        assert_eq!(resp.get_size(), VLC_HTTP_CONTENT_LENGTH_UNKNOWN);

        let mut body = Vec::new();
        while let Some(frame) = stream.read().expect("chunk read") {
            body.extend_from_slice(&frame.data);
        }
        assert_eq!(body, b"hello world");

        stream.close(false);
        assert!(!conn_obs.is_open());
    }

    #[test]
    fn test_unsupported_te_and_http10_connection_close() {
        // Transfer-Encoding with extra token after "chunked" must fail fatally.
        let bad_te = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked, gzip\r\n\r\n";
        let mut conn = VlcH1Conn::new(VlcHttpContext::new(), MockTls::new(bad_te), false);
        let req = VlcHttpMsg::new_request("GET", Some("http"), Some("example.com"), Some("/"));
        conn.stream_open(&req, false).unwrap();
        assert!(conn.stream_wait().is_err());
        assert!(!conn.is_open());

        // HTTP/1.0 implies Connection: close.
        let h10 = b"HTTP/1.0 200 OK\r\n\r\nabc";
        let mut conn10 = VlcH1Conn::new(VlcHttpContext::new(), MockTls::new(h10), false);
        conn10.stream_open(&req, false).unwrap();
        let resp10 = conn10.stream_wait().unwrap();
        assert_eq!(resp10.get_status(), 200);
        assert!(conn10.connection_close());
        let f = conn10.stream_read().unwrap().unwrap();
        assert_eq!(f.data, b"abc");
        assert_eq!(conn10.stream_read().unwrap(), None);
        conn10.stream_close(false);
        assert!(!conn10.is_open());
    }

    #[test]
    fn test_request_idempotency_retry_behavior() {
        let addrs = [
            SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080),
            SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 2)), 8080),
        ];
        let req = VlcHttpMsg::new_request("POST", Some("http"), Some("example.com"), Some("/submit"));

        // Non-idempotent: must stop after first write failure and NOT attempt second address.
        let mut attempts = 0usize;
        let res_nonidem = vlc_h1_request_with_addrs(
            VlcHttpContext::new(),
            "example.com",
            &addrs,
            false,
            &req,
            false,
            false,
            false,
            |_addr, _| {
                attempts += 1;
                let mut t = MockTls::new(b"");
                t.fail_write = true;
                Ok(t)
            },
        );
        assert!(res_nonidem.is_err());
        assert_eq!(attempts, 1);

        // Idempotent: retries second address and succeeds.
        let mut attempts_idem = 0usize;
        let res_idem = vlc_h1_request_with_addrs(
            VlcHttpContext::new(),
            "example.com",
            &addrs,
            false,
            &req,
            true,
            false,
            true,
            |_addr, _| {
                attempts_idem += 1;
                let mut t = MockTls::new(b"HTTP/1.1 204 No Content\r\n\r\n");
                if attempts_idem == 1 {
                    t.fail_write = true;
                }
                Ok(t)
            },
        );
        let (mut stream, conn_opt) = res_idem.expect("idempotent retry should succeed");
        assert_eq!(attempts_idem, 2);
        let resp = stream.read_headers().expect("headers");
        assert_eq!(resp.get_status(), 204);
        stream.close(false);
        let conn = conn_opt.expect("keep_conn=true returns connection");
        assert!(conn.is_open());
        conn.release();

        // Also exercise MockTls direct shutdown/close & tx formatting verification.
        let mut m = MockTls::new(b"");
        m.write(b"PING").unwrap();
        assert_eq!(m.tx, b"PING");
        m.shutdown(true).unwrap();
        m.close();
        assert!(m.shutdown_called);
        assert!(m.closed);
    }
}
