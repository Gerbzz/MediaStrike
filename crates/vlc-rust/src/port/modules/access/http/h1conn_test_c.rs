//! Pure-Rust port of `videolan/vlc` `modules/access/http/h1conn_test.c`
//! (and the self-contained HTTP/1.x connection, chunked stream, message, and
//! in-memory TLS socket-pair primitives required to run the full test suite).
//!
//! Upstream provenance:
//! - Source file: `modules/access/http/h1conn_test.c` (with supporting contracts
//!   from `modules/access/http/h1conn.c`, `modules/access/http/chunked.c`,
//!   `modules/access/http/message.c`, `modules/access/http/conn.h`, and
//!   `modules/access/http/message.h`).
//! - Copyright (C) 2015 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::prelude::{VlcError, VlcFrame, VlcResult};

/// Module name exported by upstream `h1conn_test.c` (`vlc_module_name`).
pub const VLC_MODULE_NAME: &str = "test_h1conn";

/// Maximum HTTP/1.x header block size accepted by `vlc_https_headers_recv` (64 KiB).
pub const VLC_H1_MAX_HEADER_BYTES: usize = 65536;

/// Header read chunk increment in `vlc_https_headers_recv`.
const HEADER_BUF_STEP: usize = 2048;

/// Read buffer size used by `vlc_h1_stream_read`.
const H1_READ_CHUNK_SIZE: usize = 2048;

/// Read buffer size used by `vlc_chunked_read`.
const CHUNKED_READ_SIZE: usize = 1536;

/// Shared directional byte pipe between two paired TLS endpoints.
#[derive(Debug, Default)]
struct PipeHalf {
    buf: VecDeque<u8>,
    write_closed: bool,
    read_closed: bool,
}

#[derive(Debug, Default)]
struct TlsPairShared {
    a_to_b: Mutex<PipeHalf>,
    b_to_a: Mutex<PipeHalf>,
}

/// Endpoint side within an in-memory `vlc_tls_SocketPair`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum EndpointSide {
    A,
    B,
}

/// In-memory duplex stream endpoint mirroring `vlc_tls_t`.
#[derive(Debug, Clone)]
pub struct VlcTlsEndpoint {
    shared: Arc<TlsPairShared>,
    side: EndpointSide,
}

impl VlcTlsEndpoint {
    /// Creates a connected pair of in-memory TLS endpoints (`vlc_tls_SocketPair`).
    pub fn socket_pair() -> (Self, Self) {
        let shared = Arc::new(TlsPairShared::default());
        (
            Self {
                shared: Arc::clone(&shared),
                side: EndpointSide::A,
            },
            Self {
                shared,
                side: EndpointSide::B,
            },
        )
    }

    fn tx(&self) -> &Mutex<PipeHalf> {
        match self.side {
            EndpointSide::A => &self.shared.a_to_b,
            EndpointSide::B => &self.shared.b_to_a,
        }
    }

    fn rx(&self) -> &Mutex<PipeHalf> {
        match self.side {
            EndpointSide::A => &self.shared.b_to_a,
            EndpointSide::B => &self.shared.a_to_b,
        }
    }

    /// Writes `data` to the peer (`vlc_tls_Write`).
    pub fn write(&self, data: &[u8]) -> VlcResult<usize> {
        let mut pipe = self
            .tx()
            .lock()
            .map_err(|_| VlcError::Io("tls tx lock poisoned".into()))?;
        if pipe.write_closed || pipe.read_closed {
            return Err(VlcError::Io("broken pipe".into()));
        }
        pipe.buf.extend(data);
        Ok(data.len())
    }

    /// Reads up to `max_len` bytes (`vlc_tls_Read`).
    ///
    /// When `wait_all` is `true`, requires `max_len` bytes to be available
    /// unless EOF/short read occurs, returning `Err` on short read when `max_len > 0`
    /// and fewer than `max_len` bytes remain.
    pub fn read(&self, max_len: usize, wait_all: bool) -> VlcResult<Vec<u8>> {
        if max_len == 0 {
            return Ok(Vec::new());
        }
        let mut pipe = self
            .rx()
            .lock()
            .map_err(|_| VlcError::Io("tls rx lock poisoned".into()))?;
        if pipe.read_closed {
            return Ok(Vec::new());
        }
        let available = pipe.buf.len();
        if available == 0 {
            return Ok(Vec::new());
        }
        if wait_all && available < max_len {
            pipe.buf.clear();
            return Err(VlcError::Io("unexpected EOF during wait_all read".into()));
        }
        let take = available.min(max_len);
        let out: Vec<u8> = pipe.buf.drain(..take).collect();
        Ok(out)
    }

    /// Reads a single LF-terminated line (`vlc_tls_GetLine`), stripping trailing `\r\n` or `\n`.
    pub fn get_line(&self) -> Option<String> {
        let mut pipe = self.rx().lock().ok()?;
        if pipe.read_closed || pipe.buf.is_empty() {
            return None;
        }
        let mut bytes = Vec::new();
        let mut saw_newline = false;
        while let Some(b) = pipe.buf.pop_front() {
            if b == b'\n' {
                saw_newline = true;
                break;
            }
            bytes.push(b);
        }
        if !saw_newline {
            return None;
        }
        if bytes.last() == Some(&b'\r') {
            bytes.pop();
        }
        String::from_utf8(bytes).ok()
    }

    /// Drains all currently buffered bytes sent by the peer (test inspection helper).
    pub fn drain_received(&self) -> Vec<u8> {
        match self.rx().lock() {
            Ok(mut pipe) => pipe.buf.drain(..).collect(),
            Err(_) => Vec::new(),
        }
    }

    /// Shuts down the write side and, if `duplex`, also the read side (`vlc_tls_Shutdown`).
    pub fn shutdown(&self, duplex: bool) {
        if let Ok(mut tx) = self.tx().lock() {
            tx.write_closed = true;
        }
        if duplex && let Ok(mut rx) = self.rx().lock() {
            rx.read_closed = true;
        }
    }

    /// Closes both directions (`vlc_tls_Close` / `vlc_tls_SessionDelete`).
    pub fn close(&self) {
        self.shutdown(true);
    }
}

/// Result of reading a block from an HTTP stream or message (`vlc_http_msg_read` /
/// `vlc_http_stream_read`), distinguishing `NULL` (EOF) from `vlc_http_error`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcHttpRead {
    Data(VlcFrame),
    Eof,
    Error,
}

/// Checks how many bytes can still be safely read before overshooting `\r\n\r\n`
/// (`vlc_http_can_read` in `h1conn.c`).
pub fn vlc_http_can_read(buf: &[u8]) -> usize {
    const END: [u8; 4] = *b"\r\n\r\n";
    let len = buf.len();
    for i in (1..=4).rev() {
        if len >= i && buf[len - i..] == END[..i] {
            return 4 - i;
        }
    }
    4
}

/// Receives HTTP/1.x status line and headers up to `\r\n\r\n` (`vlc_https_headers_recv`).
pub fn vlc_https_headers_recv(tls: &VlcTlsEndpoint) -> Option<String> {
    let mut buf = Vec::new();
    let mut capacity = 0usize;

    loop {
        let canread = vlc_http_can_read(&buf);
        if canread == 0 {
            break;
        }
        if buf.len() + canread >= capacity {
            capacity += HEADER_BUF_STEP;
            if capacity > VLC_H1_MAX_HEADER_BYTES {
                return None;
            }
        }
        let chunk = tls.read(canread, true).ok()?;
        if chunk.len() != canread {
            return None;
        }
        buf.extend_from_slice(&chunk);
    }

    String::from_utf8(buf).ok()
}

/// Parses the HTTP/1.x minor version from a response status line (`vlc_http_minor`).
pub fn vlc_http_minor(msg: &str) -> i32 {
    let rest = match msg.strip_prefix("HTTP/1.") {
        Some(r) => r,
        None => return -1,
    };
    let first = match rest.bytes().next() {
        Some(b) if b.is_ascii_digit() => (b - b'0') as i32,
        _ => return -1,
    };
    first
}

fn is_http_token_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&c)
}

fn http_token_len(s: &str) -> usize {
    s.bytes().take_while(|&b| is_http_token_char(b)).count()
}

fn http_quoted_len(s: &str) -> usize {
    let bytes = s.as_bytes();
    if bytes.first() != Some(&b'"') {
        return 0;
    }
    let mut i = 1usize;
    while i < bytes.len() {
        let c = bytes[i];
        i += 1;
        if c == b'"' {
            return i;
        }
        if c == b'\\' {
            if i >= bytes.len() {
                return 0;
            }
            let q = bytes[i];
            i += 1;
            if q < 32 && q != b'\t' {
                return 0;
            }
        }
    }
    0
}

/// Finds the next token in a comma-separated HTTP header field (`vlc_http_next_token`).
pub fn vlc_http_next_token(value: &str) -> Option<&str> {
    let idx = value.find([',', '"'])?;
    let mut rest = &value[idx..];
    if rest.starts_with('"') {
        let qlen = http_quoted_len(rest);
        let skip = if qlen == 0 { rest.len() } else { qlen };
        rest = &rest[skip..];
    }
    let trimmed = rest.trim_start_matches(['\t', ' ', ',']);
    if trimmed.is_empty() && !rest.is_empty() {
        // Reached end of header value after trailing separators/quoted-string.
        Some(trimmed)
    } else if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

/// Looks up a token inside an HTTP header field value (case-insensitive).
fn vlc_http_get_token<'a>(mut value: Option<&'a str>, token: &str) -> Option<&'a str> {
    while let Some(cur) = value {
        let tlen = http_token_len(cur);
        if tlen == token.len() && cur[..tlen].eq_ignore_ascii_case(token) {
            return Some(cur);
        }
        value = vlc_http_next_token(cur);
    }
    None
}

/// HTTP request or response message (`struct vlc_http_msg`).
#[derive(Debug)]
pub struct VlcHttpMsg {
    status: i32,
    method: Option<String>,
    scheme: Option<String>,
    authority: Option<String>,
    path: Option<String>,
    headers: Vec<(String, String)>,
    payload: Option<VlcHttpStream>,
}

impl VlcHttpMsg {
    /// Creates an HTTP request (`vlc_http_req_create`).
    pub fn req_create(
        method: &str,
        scheme: Option<&str>,
        authority: Option<&str>,
        path: Option<&str>,
    ) -> Self {
        Self {
            status: -1,
            method: Some(method.to_string()),
            scheme: scheme.map(ToString::to_string),
            authority: authority.map(ToString::to_string),
            path: path.map(ToString::to_string),
            headers: Vec::new(),
            payload: None,
        }
    }

    /// Creates an HTTP response (`vlc_http_resp_create`).
    pub fn resp_create(status: u16) -> Self {
        Self {
            status: i32::from(status),
            method: None,
            scheme: None,
            authority: None,
            path: None,
            headers: Vec::new(),
            payload: None,
        }
    }

    /// Returns the HTTP response status code, or negative for requests (`vlc_http_msg_get_status`).
    pub fn status(&self) -> i32 {
        self.status
    }

    /// Adds a header field (`vlc_http_msg_add_header`).
    pub fn add_header(&mut self, name: &str, value: &str) {
        self.headers.push((name.to_string(), value.to_string()));
    }

    /// Looks up a header field case-insensitively, folding multiple matches (`vlc_http_msg_get_header`).
    pub fn get_header(&self, name: &str) -> Option<String> {
        let mut folded: Option<String> = None;
        for (k, v) in &self.headers {
            if k.eq_ignore_ascii_case(name) {
                match &mut folded {
                    Some(existing) => {
                        existing.push_str(", ");
                        existing.push_str(v);
                    }
                    None => folded = Some(v.clone()),
                }
            }
        }
        folded
    }

    /// Looks up a token in a header field (`vlc_http_msg_get_token`).
    pub fn get_token(&self, field: &str, token: &str) -> Option<String> {
        let header = self.get_header(field)?;
        vlc_http_get_token(Some(header.as_str()), token).map(ToString::to_string)
    }

    /// Determines payload length in bytes, or `u64::MAX` if unknown (`vlc_http_msg_get_size`).
    pub fn get_size(&self) -> u64 {
        if (self.status / 100) == 1
            || self.status == 204
            || self.status == 205
            || self.status == 304
        {
            return 0;
        }
        if self.get_header("Transfer-Encoding").is_some() {
            return u64::MAX;
        }
        match self.get_header("Content-Length") {
            None => {
                if self.status < 0 {
                    0
                } else {
                    u64::MAX
                }
            }
            Some(val) => val.trim().parse::<u64>().unwrap_or(u64::MAX),
        }
    }

    /// Formats an HTTP/1.1 message header (`vlc_http_msg_format`).
    pub fn format(&self, proxied: bool, chunked: bool) -> Vec<u8> {
        let mut out = String::new();
        if self.status < 0 {
            let method = self.method.as_deref().unwrap_or("GET");
            let authority = self.authority.as_deref().unwrap_or("");
            out.push_str(method);
            out.push(' ');
            if proxied {
                let scheme = self.scheme.as_deref().unwrap_or("http");
                out.push_str(scheme);
                out.push_str("://");
                out.push_str(authority);
            }
            out.push_str(self.path.as_deref().unwrap_or(authority));
            out.push_str(" HTTP/1.1\r\nHost: ");
            out.push_str(authority);
            out.push_str("\r\n");
        } else {
            out.push_str(&format!("HTTP/1.1 {:03} .\r\n", self.status));
        }

        for (name, val) in &self.headers {
            out.push_str(name);
            out.push_str(": ");
            out.push_str(val);
            out.push_str("\r\n");
        }

        if chunked {
            out.push_str("Transfer-Encoding: chunked\r\n");
        }
        out.push_str("\r\n");
        out.into_bytes()
    }

    /// Parses an HTTP/1.x response header block (`vlc_http_msg_headers`).
    pub fn parse_headers(msg: &str) -> Option<Self> {
        let after_prefix = msg.strip_prefix("HTTP/1.")?;
        let mut chars = after_prefix.bytes();
        let _minor = chars.next()?;
        if !_minor.is_ascii_digit() || chars.next() != Some(b' ') {
            return None;
        }
        let rest = &after_prefix[2..];
        let code_end = rest.find(' ')?;
        let code_str = &rest[..code_end];
        if code_str.len() != 3 || !code_str.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let code: u16 = code_str.parse().ok()?;
        let mut resp = Self::resp_create(code);

        let first_crlf = msg.find("\r\n")?;
        let mut pos = first_crlf + 2;

        while &msg[pos..] != "\r\n" {
            let mut search_from = pos;
            let eol = loop {
                let rel = msg[search_from..].find("\r\n")?;
                let candidate = search_from + rel;
                let next = &msg.as_bytes()[candidate + 2..];
                if next.starts_with(b" ") || next.starts_with(b"\t") {
                    search_from = candidate + 2;
                    continue;
                }
                break candidate;
            };

            let line = &msg[pos..eol];
            let colon = line.find(':')?;
            if colon == 0 {
                return None;
            }
            let name = &line[..colon];
            let value = line[colon + 1..].trim_start_matches([' ', '\t']);
            resp.add_header(name, value);
            pos = eol + 2;
            if pos + 2 > msg.len() {
                return None;
            }
        }

        Some(resp)
    }

    /// Attaches an HTTP stream as this message's payload (`vlc_http_msg_attach`).
    pub fn attach(&mut self, stream: VlcHttpStream) {
        assert!(self.payload.is_none());
        self.payload = Some(stream);
    }

    /// Reads the initial response headers from a stream (`vlc_http_msg_get_initial`).
    pub fn get_initial(mut stream: VlcHttpStream) -> Option<Self> {
        let msg = stream.read_headers();
        if msg.is_none() {
            stream.close(false);
        }
        msg
    }

    /// Discards the current headers and reads the next set of response headers (`vlc_http_msg_iterate`).
    pub fn iterate(mut self) -> Option<Self> {
        let mut stream = self.payload.take()?;
        let next = stream.read_headers();
        if next.is_none() {
            // Re-attach so Drop closes the stream, matching upstream vlc_http_msg_destroy(m).
            self.payload = Some(stream);
        }
        next
    }

    /// Reads the next payload block from this message (`vlc_http_msg_read`).
    pub fn read(&mut self) -> VlcHttpRead {
        match &mut self.payload {
            None => VlcHttpRead::Eof,
            Some(stream) => stream.read(),
        }
    }

    /// Writes payload data (and optional end-of-stream marker) (`vlc_http_msg_write`).
    pub fn write(&mut self, frame: Option<VlcFrame>, eos: bool) -> VlcResult<()> {
        let stream = self
            .payload
            .as_mut()
            .ok_or_else(|| VlcError::Generic("message has no attached payload stream".into()))?;

        match frame {
            None => {
                if eos {
                    stream.write(&[], true)?;
                }
                Ok(())
            }
            Some(f) => {
                let written = stream.write(&f.data, eos)?;
                if written < f.data.len() {
                    return Err(VlcError::Io("short write on http stream".into()));
                }
                Ok(())
            }
        }
    }

    /// Destroys the message and closes its attached stream if any (`vlc_http_msg_destroy`).
    pub fn destroy(self) {
        drop(self);
    }
}

impl Drop for VlcHttpMsg {
    fn drop(&mut self) {
        if let Some(stream) = self.payload.take() {
            stream.close(false);
        }
    }
}

/// Chunked transfer-encoding writer (`vlc_https_chunked_write`).
pub fn vlc_https_chunked_write(
    tls: &VlcTlsEndpoint,
    data: &[u8],
    eos: bool,
) -> VlcResult<usize> {
    if !data.is_empty() {
        let hdr = format!("{:x}\r\n", data.len());
        if tls.write(hdr.as_bytes())? < hdr.len() {
            return Err(VlcError::Io("failed writing chunk header".into()));
        }
        if tls.write(data)? < data.len() {
            return Err(VlcError::Io("failed writing chunk payload".into()));
        }
        if tls.write(b"\r\n")? < 2 {
            return Err(VlcError::Io("failed writing chunk trailer".into()));
        }
    }

    if eos && tls.write(b"0\r\n\r\n")? < 5 {
        return Err(VlcError::Io("failed writing terminating chunk".into()));
    }

    Ok(data.len())
}

#[derive(Debug)]
struct VlcH1ConnInner {
    tls: Option<VlcTlsEndpoint>,
    content_length: u64,
    connection_close: bool,
    active: bool,
    released: bool,
    proxy: bool,
}

impl VlcH1ConnInner {
    fn stream_fatal(&mut self) {
        if let Some(tls) = self.tls.take() {
            tls.shutdown(true);
            tls.close();
        }
    }

    fn destroy_if_done(&mut self) {
        if !self.active && self.released {
            if let Some(tls) = self.tls.take() {
                tls.shutdown(true);
                tls.close();
            }
        }
    }
}

/// HTTP/1.x connection handle (`struct vlc_http_conn` / `vlc_h1_conn`).
#[derive(Debug, Clone)]
pub struct VlcH1Conn {
    inner: Arc<Mutex<VlcH1ConnInner>>,
}

impl VlcH1Conn {
    /// Creates an HTTP/1.x connection over a TLS endpoint (`vlc_h1_conn_create`).
    pub fn create(tls: VlcTlsEndpoint, proxy: bool) -> Self {
        Self {
            inner: Arc::new(Mutex::new(VlcH1ConnInner {
                tls: Some(tls),
                content_length: 0,
                connection_close: false,
                active: false,
                released: false,
                proxy,
            })),
        }
    }

    /// Opens an HTTP/1.x request stream (`vlc_h1_stream_open` / `vlc_http_stream_open`).
    pub fn stream_open(&self, req: &VlcHttpMsg, has_data: bool) -> Option<VlcHttpStream> {
        let mut guard = self.inner.lock().ok()?;
        if guard.active || guard.tls.is_none() {
            return None;
        }
        let payload = req.format(guard.proxy, has_data);
        let write_ok = match &guard.tls {
            Some(tls) => matches!(tls.write(&payload), Ok(n) if n == payload.len()),
            None => false,
        };
        if !write_ok {
            guard.stream_fatal();
            return None;
        }
        guard.active = true;
        guard.content_length = 0;
        guard.connection_close = false;
        Some(VlcHttpStream::RawH1(Arc::clone(&self.inner)))
    }

    /// Releases the connection reference (`vlc_http_conn_release`).
    pub fn release(self) {
        if let Ok(mut guard) = self.inner.lock() {
            assert!(!guard.released);
            guard.released = true;
            if !guard.active {
                guard.destroy_if_done();
            }
        }
    }
}

/// Chunked-decoding wrapper stream (`struct vlc_chunked_stream`).
#[derive(Debug)]
pub struct VlcChunkedStream {
    parent: Box<VlcHttpStream>,
    tls: VlcTlsEndpoint,
    chunk_length: u64,
    eof: bool,
    error: bool,
}

impl VlcChunkedStream {
    fn open(parent: VlcHttpStream, tls: VlcTlsEndpoint) -> Self {
        Self {
            parent: Box::new(parent),
            tls,
            chunk_length: 0,
            eof: false,
            error: false,
        }
    }

    fn fatal(&mut self) -> VlcHttpRead {
        self.error = true;
        VlcHttpRead::Error
    }

    fn read(&mut self) -> VlcHttpRead {
        if self.eof {
            return VlcHttpRead::Eof;
        }
        if self.error {
            return VlcHttpRead::Error;
        }

        if self.chunk_length == 0 {
            let Some(line) = self.tls.get_line() else {
                return self.fatal();
            };
            let hex_part = line.split(';').next().unwrap_or("").trim();
            if hex_part.is_empty() {
                return self.fatal();
            }
            match u64::from_str_radix(hex_part, 16) {
                Ok(len) if len != u64::MAX => self.chunk_length = len,
                _ => return self.fatal(),
            }
        }

        let mut result = VlcHttpRead::Eof;
        if self.chunk_length > 0 {
            let size = (CHUNKED_READ_SIZE as u64).min(self.chunk_length) as usize;
            match self.tls.read(size, false) {
                Ok(data) if !data.is_empty() => {
                    self.chunk_length -= data.len() as u64;
                    result = VlcHttpRead::Data(VlcFrame::new(data));
                }
                _ => return self.fatal(),
            }
        } else {
            self.eof = true;
        }

        if self.chunk_length == 0 {
            match self.tls.read(2, true) {
                Ok(crlf) if crlf.as_slice() == b"\r\n" => {}
                _ => {
                    self.error = true;
                    if matches!(result, VlcHttpRead::Eof) {
                        return VlcHttpRead::Error;
                    }
                }
            }
        }

        result
    }

    fn close(mut self, abort: bool) {
        if !self.eof {
            self.error = true;
        }
        self.parent.close(abort || self.error);
    }
}

/// HTTP stream handle (`struct vlc_http_stream`).
#[derive(Debug)]
pub enum VlcHttpStream {
    RawH1(Arc<Mutex<VlcH1ConnInner>>),
    Chunked(VlcChunkedStream),
}

impl VlcHttpStream {
    /// Reads the next response header block (`vlc_http_stream_read_headers`).
    pub fn read_headers(&mut self) -> Option<VlcHttpMsg> {
        match self {
            Self::RawH1(conn_arc) => {
                let mut guard = conn_arc.lock().ok()?;
                assert!(guard.active);
                let tls = guard.tls.as_ref()?.clone();
                let payload = match vlc_https_headers_recv(&tls) {
                    Some(p) => p,
                    None => {
                        guard.stream_fatal();
                        return None;
                    }
                };
                let minor = vlc_http_minor(&payload);
                let mut resp = match VlcHttpMsg::parse_headers(&payload) {
                    Some(r) => r,
                    None => {
                        guard.stream_fatal();
                        return None;
                    }
                };
                assert!(minor >= 0);

                guard.content_length = resp.get_size();
                guard.connection_close = false;

                let mut attached_stream = VlcHttpStream::RawH1(Arc::clone(conn_arc));
                if minor >= 1 {
                    if resp.get_token("Connection", "close").is_some() {
                        guard.connection_close = true;
                    }
                    if let Some(te) = resp.get_token("Transfer-Encoding", "chunked") {
                        if let Some(next_tok) = vlc_http_next_token(&te)
                            && !next_tok.is_empty()
                        {
                            guard.stream_fatal();
                            return None;
                        }
                        assert_eq!(guard.content_length, u64::MAX);
                        attached_stream =
                            VlcHttpStream::Chunked(VlcChunkedStream::open(attached_stream, tls));
                    }
                } else {
                    guard.connection_close = true;
                }

                resp.attach(attached_stream);
                Some(resp)
            }
            Self::Chunked(_) => None,
        }
    }

    /// Writes request payload data (`vlc_http_stream_write`).
    pub fn write(&mut self, data: &[u8], eos: bool) -> VlcResult<usize> {
        match self {
            Self::RawH1(conn_arc) => {
                let guard = conn_arc
                    .lock()
                    .map_err(|_| VlcError::Io("conn lock poisoned".into()))?;
                assert!(guard.active);
                let tls = guard
                    .tls
                    .as_ref()
                    .ok_or_else(|| VlcError::Io("EPIPE: connection closed".into()))?;
                vlc_https_chunked_write(tls, data, eos)
            }
            Self::Chunked(_) => Err(VlcError::Unsupported(
                "write on chunked read wrapper".into(),
            )),
        }
    }

    /// Reads the next response payload block (`vlc_http_stream_read`).
    pub fn read(&mut self) -> VlcHttpRead {
        match self {
            Self::RawH1(conn_arc) => {
                let mut guard = match conn_arc.lock() {
                    Ok(g) => g,
                    Err(_) => return VlcHttpRead::Error,
                };
                assert!(guard.active);
                let Some(tls) = guard.tls.as_ref().cloned() else {
                    return VlcHttpRead::Error;
                };

                let size = (H1_READ_CHUNK_SIZE as u64).min(guard.content_length) as usize;
                if size == 0 {
                    return VlcHttpRead::Eof;
                }

                match tls.read(size, false) {
                    Ok(data) if data.is_empty() => {
                        if guard.content_length != u64::MAX {
                            VlcHttpRead::Error
                        } else {
                            VlcHttpRead::Eof
                        }
                    }
                    Ok(data) => {
                        if guard.content_length != u64::MAX {
                            guard.content_length -= data.len() as u64;
                        }
                        VlcHttpRead::Data(VlcFrame::new(data))
                    }
                    Err(_) => VlcHttpRead::Error,
                }
            }
            Self::Chunked(chunked) => chunked.read(),
        }
    }

    /// Closes the stream (`vlc_http_stream_close`).
    pub fn close(self, mut abort: bool) {
        match self {
            Self::RawH1(conn_arc) => {
                if let Ok(mut guard) = conn_arc.lock() {
                    assert!(guard.active);
                    if guard.connection_close {
                        abort = true;
                    }
                    if guard.content_length > 0 && guard.content_length != u64::MAX {
                        abort = true;
                    }
                    if abort {
                        guard.stream_fatal();
                    }
                    guard.active = false;
                    guard.destroy_if_done();
                }
            }
            Self::Chunked(chunked) => chunked.close(abort),
        }
    }
}

/// Ported test harness matching the static fixtures in `h1conn_test.c`.
#[derive(Debug, Default)]
pub struct H1TestHarness {
    conn: Option<VlcH1Conn>,
    external_tls: Option<VlcTlsEndpoint>,
}

impl H1TestHarness {
    pub fn new() -> Self {
        Self::default()
    }

    /// `conn_create()`
    pub fn conn_create(&mut self) {
        let (external_tls, conn_tls) = VlcTlsEndpoint::socket_pair();
        self.external_tls = Some(external_tls);
        self.conn = Some(VlcH1Conn::create(conn_tls, false));
    }

    /// `conn_send_raw()`
    pub fn conn_send_raw(&self, buf: &[u8]) {
        let tls = self
            .external_tls
            .as_ref()
            .expect("external_tls must be initialized");
        let val = tls.write(buf).expect("conn_send_raw write failed");
        assert_eq!(val, buf.len());
    }

    /// `conn_send()`
    pub fn conn_send(&self, s: &str) {
        self.conn_send_raw(s.as_bytes());
    }

    /// `conn_shutdown(duplex)`
    pub fn conn_shutdown(&self, duplex: bool) {
        if let Some(tls) = &self.external_tls {
            tls.shutdown(duplex);
        }
    }

    /// `conn_destroy()`
    pub fn conn_destroy(&mut self) {
        self.conn_shutdown(false);
        if let Some(conn) = self.conn.take() {
            conn.release();
        }
        if let Some(tls) = self.external_tls.take() {
            tls.close();
        }
    }

    /// `stream_open(has_data)`
    pub fn stream_open(&self, has_data: bool) -> Option<VlcHttpStream> {
        let verb = if has_data { "POST" } else { "GET" };
        let req = VlcHttpMsg::req_create(verb, Some("https"), Some("www.example.com"), Some("/"));
        self.conn.as_ref()?.stream_open(&req, has_data)
    }

    /// Drains bytes written by the client to `external_tls` (for wire verification).
    pub fn drain_client_output(&self) -> Vec<u8> {
        self.external_tls
            .as_ref()
            .map(VlcTlsEndpoint::drain_received)
            .unwrap_or_default()
    }
}

/// Runs the complete `h1conn_test.c` `main()` test sequence.
pub fn run_h1conn_tests() {
    let mut h = H1TestHarness::new();

    // Dummy
    h.conn_create();
    h.conn_destroy();

    // Test rejected connection
    h.conn_create();
    h.conn_shutdown(false);
    if let Some(s) = h.stream_open(false) {
        // Remote read shutdown does not result in an error on some systems.
        s.close(true);
    }
    h.conn_destroy();

    // Test rejected stream
    h.conn_create();
    let mut s = h.stream_open(false).expect("stream_open should succeed");
    h.conn_shutdown(true);

    assert!(s.read_headers().is_none());
    assert_eq!(s.read(), VlcHttpRead::Error);
    assert!(s.read_headers().is_none());
    assert_eq!(s.read(), VlcHttpRead::Error);
    assert!(VlcHttpMsg::get_initial(s).is_none());

    assert!(h.stream_open(false).is_none());
    h.conn_destroy();

    // Test garbage
    h.conn_create();
    let mut s = h.stream_open(false).expect("stream_open should succeed");
    h.conn_send("Go away!\r\n\r\n");
    h.conn_shutdown(true);

    assert!(s.read_headers().is_none());
    assert_eq!(s.read(), VlcHttpRead::Error);
    h.conn_destroy();
    s.close(false);

    // Test HTTP/1.0 stream
    h.conn_create();
    let s = h.stream_open(false).expect("stream_open should succeed");
    h.conn_send("HTTP/1.0 200 OK\r\n\r\n");
    let mut m = VlcHttpMsg::get_initial(s).expect("expected HTTP/1.0 response");

    h.conn_send("Hello world!");
    h.conn_shutdown(true);
    match m.read() {
        VlcHttpRead::Data(b) => assert_eq!(b.data, b"Hello world!"),
        other => panic!("expected Data, got {other:?}"),
    }
    assert_eq!(m.read(), VlcHttpRead::Eof);
    m.destroy();
    h.conn_destroy();

    // Test HTTP/1.1 with closed connection
    h.conn_create();
    let s = h.stream_open(false).expect("stream_open should succeed");
    h.conn_send("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n");
    let mut m = VlcHttpMsg::get_initial(s).expect("expected HTTP/1.1 close response");

    h.conn_send("Hello again!");
    h.conn_shutdown(true);
    match m.read() {
        VlcHttpRead::Data(b) => assert_eq!(b.data, b"Hello again!"),
        other => panic!("expected Data, got {other:?}"),
    }
    assert_eq!(m.read(), VlcHttpRead::Eof);
    m.destroy();
    h.conn_destroy();

    // Test HTTP/1.1 with chunked transfer encoding
    h.conn_create();
    let s = h.stream_open(false).expect("stream_open should succeed");
    h.conn_send(
        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Length: 1000000\r\n\r\n",
    );
    let mut m = VlcHttpMsg::get_initial(s).expect("expected chunked response");

    h.conn_send("C\r\nHello there!\r\n0\r\n\r\n");
    match m.read() {
        VlcHttpRead::Data(b) => assert_eq!(b.data, b"Hello there!"),
        other => panic!("expected Data, got {other:?}"),
    }
    h.conn_destroy(); // test connection release before closing stream
    assert_eq!(m.read(), VlcHttpRead::Eof);
    m.destroy();

    // Test HTTP/1.1 with content length
    h.conn_create();
    let s = h.stream_open(false).expect("stream_open should succeed");
    h.conn_send("HTTP/1.1 200 OK\r\nContent-Length: 8\r\n\r\n");
    let mut m = VlcHttpMsg::get_initial(s).expect("expected content-length response");

    h.conn_send("Bye bye!");
    match m.read() {
        VlcHttpRead::Data(b) => assert_eq!(b.data, b"Bye bye!"),
        other => panic!("expected Data, got {other:?}"),
    }
    assert_eq!(m.read(), VlcHttpRead::Eof);
    m.destroy();
    h.conn_destroy();

    // Test HTTP/1.1 with content length, shortened by error
    h.conn_create();
    let s = h.stream_open(false).expect("stream_open should succeed");
    h.conn_send("HTTP/1.1 200 OK\r\nContent-Length: 12\r\n\r\n");
    let mut m = VlcHttpMsg::get_initial(s).expect("expected content-length response");

    h.conn_send("Hello ");
    match m.read() {
        VlcHttpRead::Data(b) => assert_eq!(b.data, b"Hello "),
        other => panic!("expected Data, got {other:?}"),
    }
    h.conn_shutdown(true);
    assert_eq!(m.read(), VlcHttpRead::Error);
    m.destroy();
    h.conn_destroy();

    // Test HTTP/1.1 with chunked request payload
    h.conn_create();
    let s = h.stream_open(true).expect("stream_open(true) should succeed");
    h.conn_send("HTTP/1.1 100 Continue\r\n\r\n");
    let mut m = VlcHttpMsg::get_initial(s).expect("expected 100 Continue");
    assert_eq!(m.status(), 100);
    let block = VlcFrame::new(b"Message 1\r\n".to_vec());
    m.write(Some(block), false)
        .expect("chunk write should succeed");
    m.write(None, true).expect("chunk eos write should succeed");
    h.conn_send("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nOK");
    let mut m = m.iterate().expect("expected 200 OK after iterate");
    assert_eq!(m.status(), 200);
    match m.read() {
        VlcHttpRead::Data(b) => assert_eq!(b.data, b"OK"),
        other => panic!("expected Data, got {other:?}"),
    }
    assert_eq!(m.read(), VlcHttpRead::Eof);
    m.destroy();
    h.conn_destroy();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_full_h1conn_upstream_suite() {
        assert_eq!(VLC_MODULE_NAME, "test_h1conn");
        run_h1conn_tests();
    }

    #[test]
    fn test_header_boundary_and_minor_version_parsing() {
        assert_eq!(vlc_http_can_read(b"HTTP/1.1 200 OK"), 4);
        assert_eq!(vlc_http_can_read(b"HTTP/1.1 200 OK\r"), 3);
        assert_eq!(vlc_http_can_read(b"HTTP/1.1 200 OK\r\n"), 2);
        assert_eq!(vlc_http_can_read(b"HTTP/1.1 200 OK\r\n\r"), 1);
        assert_eq!(vlc_http_can_read(b"HTTP/1.1 200 OK\r\n\r\n"), 0);

        assert_eq!(vlc_http_minor("HTTP/1.0 200 OK\r\n"), 0);
        assert_eq!(vlc_http_minor("HTTP/1.1 200 OK\r\n"), 1);
        assert_eq!(vlc_http_minor("Go away!\r\n"), -1);

        let parsed = VlcHttpMsg::parse_headers(
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Length: 1000000\r\n\r\n",
        )
        .expect("valid headers should parse");
        assert_eq!(parsed.status(), 200);
        assert_eq!(parsed.get_size(), u64::MAX);
        assert!(parsed.get_token("Transfer-Encoding", "chunked").is_some());
    }

    #[test]
    fn test_rejected_and_garbage_streams() {
        let mut h = H1TestHarness::new();
        h.conn_create();
        let mut s = h.stream_open(false).expect("stream_open");
        h.conn_send("Go away!\r\n\r\n");
        h.conn_shutdown(true);
        assert!(s.read_headers().is_none());
        assert_eq!(s.read(), VlcHttpRead::Error);
        h.conn_destroy();
        s.close(false);
    }

    #[test]
    fn test_chunked_release_before_stream_close() {
        let mut h = H1TestHarness::new();
        h.conn_create();
        let s = h.stream_open(false).expect("stream_open");
        h.conn_send(
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Length: 999\r\n\r\n",
        );
        let mut m = VlcHttpMsg::get_initial(s).expect("get_initial");
        h.conn_send("C\r\nHello there!\r\n0\r\n\r\n");

        match m.read() {
            VlcHttpRead::Data(frame) => assert_eq!(frame.data, b"Hello there!"),
            other => panic!("unexpected read: {other:?}"),
        }
        h.conn_destroy();
        assert_eq!(m.read(), VlcHttpRead::Eof);
        m.destroy();
    }

    #[test]
    fn test_chunked_request_wire_encoding_and_iterate() {
        let mut h = H1TestHarness::new();
        h.conn_create();
        let s = h.stream_open(true).expect("stream_open(true)");
        h.conn_send("HTTP/1.1 100 Continue\r\n\r\n");
        let mut m = VlcHttpMsg::get_initial(s).expect("100 Continue");
        m.write(Some(VlcFrame::new(b"Message 1\r\n".to_vec())), false)
            .expect("chunk write");
        m.write(None, true).expect("eos chunk write");

        let wire = String::from_utf8(h.drain_client_output()).expect("utf8 wire");
        assert!(wire.starts_with("POST / HTTP/1.1\r\nHost: www.example.com\r\n"));
        assert!(wire.contains("Transfer-Encoding: chunked\r\n\r\n"));
        assert!(wire.ends_with("b\r\nMessage 1\r\n\r\n0\r\n\r\n"));

        h.conn_send("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nOK");
        let mut m2 = m.iterate().expect("iterate to 200 OK");
        assert_eq!(m2.status(), 200);
        match m2.read() {
            VlcHttpRead::Data(frame) => assert_eq!(frame.data, b"OK"),
            other => panic!("unexpected read: {other:?}"),
        }
        assert_eq!(m2.read(), VlcHttpRead::Eof);
        m2.destroy();
        h.conn_destroy();
    }
}
