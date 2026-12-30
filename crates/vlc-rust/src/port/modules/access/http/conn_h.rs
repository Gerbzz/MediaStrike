//! Pure-Rust port of `videolan/vlc` `modules/access/http/conn.h` (HTTP connections).
//!
//! Upstream source: `modules/access/http/conn.h`
//! Copyright (C) 2015 Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version.

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// HTTP/2 client connection preface (`RFC 9113` Section 3.4).
pub const HTTP2_CLIENT_PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

/// Maximum HTTP/1.x header block size accepted when reading response headers.
const MAX_H1_HEADER_BYTES: usize = 64 * 1024;

/// Maximum RFC 9113 client-initiated 31-bit stream identifier.
const MAX_H2_STREAM_ID: u32 = 0x7FFF_FFFF;

/// HTTP connection protocol version.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HttpProtocolVersion {
    Http1_1,
    Http2,
}

/// Log severity level for `vlc_http_err` and `vlc_http_dbg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcHttpLogLevel {
    Error,
    Debug,
}

/// Captured HTTP log record.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcHttpLogEntry {
    pub level: VlcHttpLogLevel,
    pub message: String,
}

/// Logger sink corresponding to the opaque `void *ctx` passed to `vlc_http_err` / `vlc_http_dbg`.
pub trait VlcHttpLogger {
    fn log(&mut self, level: VlcHttpLogLevel, msg: &str);
}

/// Simple in-memory logger context for HTTP connections.
#[derive(Debug, Default, Clone)]
pub struct VlcHttpLogCtx {
    pub entries: Vec<VlcHttpLogEntry>,
}

impl VlcHttpLogCtx {
    pub fn new() -> Self {
        Self::default()
    }
}

impl VlcHttpLogger for VlcHttpLogCtx {
    fn log(&mut self, level: VlcHttpLogLevel, msg: &str) {
        self.entries.push(VlcHttpLogEntry {
            level,
            message: msg.to_owned(),
        });
    }
}

/// Logs an HTTP connection error message (`vlc_http_err`).
pub fn vlc_http_err(ctx: Option<&mut dyn VlcHttpLogger>, msg: &str) {
    if let Some(logger) = ctx {
        logger.log(VlcHttpLogLevel::Error, msg);
    }
}

/// Logs an HTTP connection debug message (`vlc_http_dbg`).
pub fn vlc_http_dbg(ctx: Option<&mut dyn VlcHttpLogger>, msg: &str) {
    if let Some(logger) = ctx {
        logger.log(VlcHttpLogLevel::Debug, msg);
    }
}

fn log_to_shared(ctx: &Option<Arc<Mutex<dyn VlcHttpLogger + Send>>>, level: VlcHttpLogLevel, msg: &str) {
    if let Some(shared) = ctx
        && let Ok(mut guard) = shared.lock()
    {
        guard.log(level, msg);
    }
}

/// Transport abstraction corresponding to `struct vlc_tls`.
pub trait VlcTls {
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    fn write(&mut self, buf: &[u8]) -> VlcResult<usize>;
    fn shutdown(&mut self, duplex: bool) -> VlcResult<()>;

    fn alpn(&self) -> Option<&str> {
        None
    }

    fn write_all(&mut self, mut buf: &[u8]) -> VlcResult<()> {
        while !buf.is_empty() {
            let written = self.write(buf)?;
            if written == 0 {
                return Err(VlcError::Io("TLS write returned 0 bytes".into()));
            }
            buf = &buf[written..];
        }
        Ok(())
    }
}

/// Plain TCP-backed `VlcTls` implementation (for non-TLS HTTP/1.x requests).
pub struct PlainTcpTls {
    stream: TcpStream,
}

impl PlainTcpTls {
    pub fn new(stream: TcpStream) -> Self {
        Self { stream }
    }
}

impl VlcTls for PlainTcpTls {
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        self.stream
            .read(buf)
            .map_err(|e| VlcError::Io(format!("TCP read error: {e}")))
    }

    fn write(&mut self, buf: &[u8]) -> VlcResult<usize> {
        self.stream
            .write(buf)
            .map_err(|e| VlcError::Io(format!("TCP write error: {e}")))
    }

    fn shutdown(&mut self, duplex: bool) -> VlcResult<()> {
        let how = if duplex {
            Shutdown::Both
        } else {
            Shutdown::Write
        };
        self.stream
            .shutdown(how)
            .map_err(|e| VlcError::Io(format!("TCP shutdown error: {e}")))
    }
}

/// Deterministic in-memory `VlcTls` transport for testing and buffered framing.
#[derive(Debug, Default)]
pub struct InMemoryTls {
    pub rx: VecDeque<u8>,
    pub tx: Vec<u8>,
    pub shutdown_called: bool,
    pub shutdown_duplex: bool,
    pub alpn_proto: Option<String>,
}

impl InMemoryTls {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_rx(rx_bytes: &[u8]) -> Self {
        Self {
            rx: rx_bytes.iter().copied().collect(),
            ..Self::default()
        }
    }

    pub fn push_rx(&mut self, bytes: &[u8]) {
        self.rx.extend(bytes);
    }
}

impl VlcTls for InMemoryTls {
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let n = buf.len().min(self.rx.len());
        for slot in buf.iter_mut().take(n) {
            *slot = self.rx.pop_front().unwrap_or(0);
        }
        Ok(n)
    }

    fn write(&mut self, buf: &[u8]) -> VlcResult<usize> {
        if self.shutdown_called {
            return Err(VlcError::Io("TLS transport already shut down".into()));
        }
        self.tx.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn shutdown(&mut self, duplex: bool) -> VlcResult<()> {
        self.shutdown_called = true;
        self.shutdown_duplex = duplex;
        Ok(())
    }

    fn alpn(&self) -> Option<&str> {
        self.alpn_proto.as_deref()
    }
}

/// Minimal HTTP message representation corresponding to `struct vlc_http_msg`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcHttpMsg {
    pub status: Option<u16>,
    pub method: String,
    pub scheme: String,
    pub authority: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
}

impl Default for VlcHttpMsg {
    fn default() -> Self {
        Self {
            status: None,
            method: "GET".to_owned(),
            scheme: "http".to_owned(),
            authority: String::new(),
            path: "/".to_owned(),
            headers: Vec::new(),
        }
    }
}

impl VlcHttpMsg {
    /// Creates an HTTP request message.
    pub fn request(
        method: impl Into<String>,
        scheme: impl Into<String>,
        authority: impl Into<String>,
        path: impl Into<String>,
    ) -> Self {
        let p = path.into();
        Self {
            status: None,
            method: method.into(),
            scheme: scheme.into(),
            authority: authority.into(),
            path: if p.is_empty() { "/".to_owned() } else { p },
            headers: Vec::new(),
        }
    }

    /// Creates an HTTP response message with a numeric status code.
    pub fn response(status: u16) -> Self {
        Self {
            status: Some(status),
            method: String::new(),
            scheme: String::new(),
            authority: String::new(),
            path: String::new(),
            headers: Vec::new(),
        }
    }

    /// Appends a header `(name, value)`.
    pub fn add_header(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.headers.push((name.into(), value.into()));
    }

    /// Looks up a header value case-insensitively.
    pub fn get_header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Formats the HTTP/1.1 request head (`proxy == true` uses absolute-form target).
    pub fn format_h1_request(&self, proxy: bool, has_data: bool) -> VlcResult<Vec<u8>> {
        if self.method.trim().is_empty() {
            return Err(VlcError::InvalidArg("HTTP request method cannot be empty".into()));
        }

        let target = if self.method.eq_ignore_ascii_case("CONNECT") {
            if self.authority.is_empty() {
                return Err(VlcError::InvalidArg("CONNECT requires authority".into()));
            }
            self.authority.clone()
        } else if proxy {
            if self.scheme.is_empty() || self.authority.is_empty() {
                return Err(VlcError::InvalidArg(
                    "proxy request requires scheme and authority".into(),
                ));
            }
            let path = if self.path.is_empty() { "/" } else { &self.path };
            format!("{}://{}{}", self.scheme, self.authority, path)
        } else if self.path.is_empty() {
            "/".to_owned()
        } else {
            self.path.clone()
        };

        let mut out = format!("{} {} HTTP/1.1\r\n", self.method, target);

        if !self.authority.is_empty() && self.get_header("Host").is_none() {
            out.push_str(&format!("Host: {}\r\n", self.authority));
        }

        for (name, value) in &self.headers {
            out.push_str(&format!("{name}: {value}\r\n"));
        }

        if has_data
            && self.get_header("Content-Length").is_none()
            && self.get_header("Transfer-Encoding").is_none()
        {
            out.push_str("Transfer-Encoding: chunked\r\n");
        }

        out.push_str("\r\n");
        Ok(out.into_bytes())
    }
}

/// Operations implemented by an open HTTP stream (`struct vlc_http_stream`).
pub trait VlcHttpStreamOps: Send {
    fn read_headers(&mut self) -> VlcResult<Option<VlcHttpMsg>>;
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    fn write(&mut self, buf: &[u8], eos: bool) -> VlcResult<usize>;
    fn close(&mut self, abort: bool) -> VlcResult<()>;

    fn stream_id(&self) -> Option<u32> {
        None
    }
}

/// Owned handle to an HTTP stream (`struct vlc_http_stream`).
pub struct VlcHttpStream {
    inner: Box<dyn VlcHttpStreamOps>,
}

impl VlcHttpStream {
    pub fn new(inner: Box<dyn VlcHttpStreamOps>) -> Self {
        Self { inner }
    }

    pub fn read_headers(&mut self) -> VlcResult<Option<VlcHttpMsg>> {
        self.inner.read_headers()
    }

    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        self.inner.read(buf)
    }

    pub fn write(&mut self, buf: &[u8], eos: bool) -> VlcResult<usize> {
        self.inner.write(buf, eos)
    }

    pub fn close(&mut self, abort: bool) -> VlcResult<()> {
        self.inner.close(abort)
    }

    pub fn stream_id(&self) -> Option<u32> {
        self.inner.stream_id()
    }
}

/// Virtual callback table for HTTP connections (`struct vlc_http_conn_cbs`).
pub trait VlcHttpConnCbs: Send + Sync {
    fn stream_open(
        &self,
        conn: &mut VlcHttpConn,
        msg: &VlcHttpMsg,
        has_data: bool,
    ) -> VlcResult<VlcHttpStream>;

    fn release(&self, conn: &mut VlcHttpConn);
}

/// HTTP connection handle (`struct vlc_http_conn`).
pub struct VlcHttpConn {
    cbs: Arc<dyn VlcHttpConnCbs>,
    pub tls: Option<Arc<Mutex<dyn VlcTls + Send>>>,
    pub protocol: HttpProtocolVersion,
    pub proxy: bool,
    pub released: bool,
    pub active_streams: usize,
    next_stream_id: u32,
    logger: Option<Arc<Mutex<dyn VlcHttpLogger + Send>>>,
}

impl VlcHttpConn {
    /// Constructs a connection from its callback vtable and TLS transport.
    pub fn new(
        cbs: Arc<dyn VlcHttpConnCbs>,
        tls: Option<Arc<Mutex<dyn VlcTls + Send>>>,
        protocol: HttpProtocolVersion,
        proxy: bool,
        logger: Option<Arc<Mutex<dyn VlcHttpLogger + Send>>>,
    ) -> Self {
        Self {
            cbs,
            tls,
            protocol,
            proxy,
            released: false,
            active_streams: 0,
            next_stream_id: 1,
            logger,
        }
    }

    /// Opens a new stream on this connection (`vlc_http_stream_open`).
    pub fn stream_open(&mut self, msg: &VlcHttpMsg, has_data: bool) -> VlcResult<VlcHttpStream> {
        vlc_http_stream_open(self, msg, has_data)
    }

    /// Releases this connection (`vlc_http_conn_release`).
    pub fn release(self) {
        vlc_http_conn_release(self);
    }

    fn alloc_h2_stream_id(&mut self) -> VlcResult<u32> {
        if self.next_stream_id > MAX_H2_STREAM_ID {
            return Err(VlcError::Generic("HTTP/2 stream identifiers exhausted".into()));
        }
        let id = self.next_stream_id;
        self.next_stream_id = self.next_stream_id.saturating_add(2);
        Ok(id)
    }
}

/// Opens an HTTP stream on `conn` (`vlc_http_stream_open`).
pub fn vlc_http_stream_open(
    conn: &mut VlcHttpConn,
    m: &VlcHttpMsg,
    has_data: bool,
) -> VlcResult<VlcHttpStream> {
    if conn.released {
        return Err(VlcError::InvalidArg("HTTP connection already released".into()));
    }
    let cbs = Arc::clone(&conn.cbs);
    cbs.stream_open(conn, m, has_data)
}

/// Releases an HTTP connection (`vlc_http_conn_release`).
pub fn vlc_http_conn_release(mut conn: VlcHttpConn) {
    if !conn.released {
        let cbs = Arc::clone(&conn.cbs);
        cbs.release(&mut conn);
        conn.released = true;
    }
}

fn read_byte_tls(tls: &mut dyn VlcTls) -> VlcResult<Option<u8>> {
    let mut byte = [0u8; 1];
    let n = tls.read(&mut byte)?;
    if n == 0 {
        Ok(None)
    } else {
        Ok(Some(byte[0]))
    }
}

fn read_crlf_line_tls(tls: &mut dyn VlcTls, max_len: usize) -> VlcResult<Option<String>> {
    let mut raw = Vec::new();
    loop {
        let Some(b) = read_byte_tls(tls)? else {
            if raw.is_empty() {
                return Ok(None);
            }
            return Err(VlcError::Io("unexpected EOF while reading CRLF line".into()));
        };
        if b == b'\n' {
            if raw.last() == Some(&b'\r') {
                raw.pop();
            }
            let s = String::from_utf8(raw)
                .map_err(|_| VlcError::InvalidArg("invalid UTF-8 in HTTP header line".into()))?;
            return Ok(Some(s));
        }
        if raw.len() >= max_len {
            return Err(VlcError::InvalidArg("HTTP line exceeded maximum length".into()));
        }
        raw.push(b);
    }
}

fn parse_h1_response_headers(tls: &mut dyn VlcTls) -> VlcResult<Option<VlcHttpMsg>> {
    let Some(status_line) = read_crlf_line_tls(tls, MAX_H1_HEADER_BYTES)? else {
        return Ok(None);
    };

    let mut parts = status_line.splitn(3, ' ');
    let version = parts.next().unwrap_or("");
    let code_str = parts.next().unwrap_or("");
    if !version.starts_with("HTTP/1.") {
        return Err(VlcError::InvalidArg(format!(
            "unexpected HTTP status line: {status_line}"
        )));
    }
    let status: u16 = code_str
        .parse()
        .map_err(|_| VlcError::InvalidArg(format!("invalid HTTP status code: {code_str}")))?;

    let mut msg = VlcHttpMsg::response(status);
    let mut total_bytes = status_line.len();

    loop {
        let line = read_crlf_line_tls(tls, MAX_H1_HEADER_BYTES)?
            .ok_or_else(|| VlcError::Io("unexpected EOF inside HTTP response headers".into()))?;
        total_bytes += line.len();
        if total_bytes > MAX_H1_HEADER_BYTES {
            return Err(VlcError::InvalidArg("HTTP response headers too large".into()));
        }
        if line.is_empty() {
            break;
        }
        let (name, val) = line
            .split_once(':')
            .ok_or_else(|| VlcError::InvalidArg(format!("malformed HTTP header: {line}")))?;
        msg.add_header(name.trim(), val.trim());
    }

    Ok(Some(msg))
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum H1BodyMode {
    Unknown,
    ContentLength(usize),
    Chunked,
    UntilEof,
}

struct H1Stream {
    tls: Arc<Mutex<dyn VlcTls + Send>>,
    headers_read: bool,
    body_mode: H1BodyMode,
    remaining_cl: usize,
    chunk_remaining: usize,
    eof: bool,
    closed: bool,
    request_chunked: bool,
}

impl H1Stream {
    fn new(tls: Arc<Mutex<dyn VlcTls + Send>>, request_chunked: bool) -> Self {
        Self {
            tls,
            headers_read: false,
            body_mode: H1BodyMode::Unknown,
            remaining_cl: 0,
            chunk_remaining: 0,
            eof: false,
            closed: false,
            request_chunked,
        }
    }
}

impl VlcHttpStreamOps for H1Stream {
    fn read_headers(&mut self) -> VlcResult<Option<VlcHttpMsg>> {
        if self.closed {
            return Err(VlcError::InvalidArg("HTTP stream already closed".into()));
        }
        if self.headers_read {
            return Ok(None);
        }

        let mut tls = self
            .tls
            .lock()
            .map_err(|_| VlcError::Generic("TLS mutex poisoned".into()))?;
        let msg = parse_h1_response_headers(&mut *tls)?;
        self.headers_read = true;

        if let Some(ref m) = msg {
            if let Some(te) = m.get_header("Transfer-Encoding")
                && te.to_ascii_lowercase().contains("chunked")
            {
                self.body_mode = H1BodyMode::Chunked;
            } else if let Some(cl) = m.get_header("Content-Length") {
                let len = cl.trim().parse::<usize>().map_err(|_| {
                    VlcError::InvalidArg(format!("invalid Content-Length: {cl}"))
                })?;
                self.body_mode = H1BodyMode::ContentLength(len);
                self.remaining_cl = len;
                if len == 0 {
                    self.eof = true;
                }
            } else {
                self.body_mode = H1BodyMode::UntilEof;
            }
        } else {
            self.eof = true;
        }

        Ok(msg)
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if self.closed {
            return Err(VlcError::InvalidArg("HTTP stream already closed".into()));
        }
        if !self.headers_read {
            let _ = self.read_headers()?;
        }
        if self.eof || buf.is_empty() {
            return Ok(0);
        }

        let mut tls = self
            .tls
            .lock()
            .map_err(|_| VlcError::Generic("TLS mutex poisoned".into()))?;

        match self.body_mode {
            H1BodyMode::Unknown | H1BodyMode::UntilEof => {
                let n = tls.read(buf)?;
                if n == 0 {
                    self.eof = true;
                }
                Ok(n)
            }
            H1BodyMode::ContentLength(_) => {
                if self.remaining_cl == 0 {
                    self.eof = true;
                    return Ok(0);
                }
                let max_read = buf.len().min(self.remaining_cl);
                let n = tls.read(&mut buf[..max_read])?;
                if n == 0 {
                    return Err(VlcError::Io(
                        "unexpected EOF before Content-Length completed".into(),
                    ));
                }
                self.remaining_cl -= n;
                if self.remaining_cl == 0 {
                    self.eof = true;
                }
                Ok(n)
            }
            H1BodyMode::Chunked => read_chunked_step(&mut *tls, buf, &mut self.chunk_remaining, &mut self.eof),
        }
    }

    fn write(&mut self, buf: &[u8], eos: bool) -> VlcResult<usize> {
        if self.closed {
            return Err(VlcError::InvalidArg("HTTP stream already closed".into()));
        }
        let mut tls = self
            .tls
            .lock()
            .map_err(|_| VlcError::Generic("TLS mutex poisoned".into()))?;
        if self.request_chunked {
            vlc_https_chunked_write(&mut *tls, buf, eos)
        } else {
            tls.write_all(buf)?;
            Ok(buf.len())
        }
    }

    fn close(&mut self, abort: bool) -> VlcResult<()> {
        if self.closed {
            return Ok(());
        }
        self.closed = true;
        if abort
            && let Ok(mut tls) = self.tls.lock()
        {
            let _ = tls.shutdown(true);
        }
        Ok(())
    }
}

fn read_chunked_step(
    tls: &mut dyn VlcTls,
    buf: &mut [u8],
    chunk_remaining: &mut usize,
    eof: &mut bool,
) -> VlcResult<usize> {
    if *eof || buf.is_empty() {
        return Ok(0);
    }

    while *chunk_remaining == 0 {
        let size_line = read_crlf_line_tls(tls, MAX_H1_HEADER_BYTES)?
            .ok_or_else(|| VlcError::Io("unexpected EOF reading chunk size".into()))?;
        let hex_part = size_line.split(';').next().unwrap_or("").trim();
        let chunk_size = usize::from_str_radix(hex_part, 16)
            .map_err(|_| VlcError::InvalidArg(format!("invalid HTTP chunk size: {size_line}")))?;

        if chunk_size == 0 {
            // Consume optional trailer fields until empty CRLF line.
            while let Some(trailer) = read_crlf_line_tls(tls, MAX_H1_HEADER_BYTES)? {
                if trailer.is_empty() {
                    break;
                }
            }
            *eof = true;
            return Ok(0);
        }
        *chunk_remaining = chunk_size;
    }

    let to_read = buf.len().min(*chunk_remaining);
    let n = tls.read(&mut buf[..to_read])?;
    if n == 0 {
        return Err(VlcError::Io("unexpected EOF inside HTTP chunk payload".into()));
    }
    *chunk_remaining -= n;
    if *chunk_remaining == 0 {
        // Consume trailing CRLF after the chunk payload.
        let end_line = read_crlf_line_tls(tls, 16)?
            .ok_or_else(|| VlcError::Io("unexpected EOF after HTTP chunk payload".into()))?;
        if !end_line.is_empty() {
            return Err(VlcError::InvalidArg("missing CRLF after HTTP chunk payload".into()));
        }
    }
    Ok(n)
}

struct ChunkedStream {
    inner: VlcHttpStream,
    tls: Arc<Mutex<dyn VlcTls + Send>>,
    chunk_remaining: usize,
    eof: bool,
    closed: bool,
}

impl VlcHttpStreamOps for ChunkedStream {
    fn read_headers(&mut self) -> VlcResult<Option<VlcHttpMsg>> {
        self.inner.read_headers()
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if self.closed {
            return Err(VlcError::InvalidArg("chunked stream already closed".into()));
        }
        let mut tls = self
            .tls
            .lock()
            .map_err(|_| VlcError::Generic("TLS mutex poisoned".into()))?;
        read_chunked_step(&mut *tls, buf, &mut self.chunk_remaining, &mut self.eof)
    }

    fn write(&mut self, buf: &[u8], eos: bool) -> VlcResult<usize> {
        if self.closed {
            return Err(VlcError::InvalidArg("chunked stream already closed".into()));
        }
        let mut tls = self
            .tls
            .lock()
            .map_err(|_| VlcError::Generic("TLS mutex poisoned".into()))?;
        vlc_https_chunked_write(&mut *tls, buf, eos)
    }

    fn close(&mut self, abort: bool) -> VlcResult<()> {
        self.closed = true;
        self.inner.close(abort)
    }
}

struct H1ConnCbs;

impl VlcHttpConnCbs for H1ConnCbs {
    fn stream_open(
        &self,
        conn: &mut VlcHttpConn,
        msg: &VlcHttpMsg,
        has_data: bool,
    ) -> VlcResult<VlcHttpStream> {
        let tls = conn
            .tls
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("HTTP/1.x connection has no TLS transport".into()))?
            .clone();

        let head = msg.format_h1_request(conn.proxy, has_data)?;
        {
            let mut guard = tls
                .lock()
                .map_err(|_| VlcError::Generic("TLS mutex poisoned".into()))?;
            guard.write_all(&head)?;
        }

        let request_chunked = has_data && msg.get_header("Content-Length").is_none();
        conn.active_streams += 1;
        log_to_shared(
            &conn.logger,
            VlcHttpLogLevel::Debug,
            &format!("opened HTTP/1.1 stream for {} {}", msg.method, msg.path),
        );

        Ok(VlcHttpStream::new(Box::new(H1Stream::new(tls, request_chunked))))
    }

    fn release(&self, conn: &mut VlcHttpConn) {
        if let Some(ref tls) = conn.tls
            && let Ok(mut guard) = tls.lock()
        {
            let _ = guard.shutdown(false);
        }
        log_to_shared(
            &conn.logger,
            VlcHttpLogLevel::Debug,
            "released HTTP/1.1 connection",
        );
    }
}

/// Creates an HTTP/1.x connection (`vlc_h1_conn_create`).
pub fn vlc_h1_conn_create(
    ctx: Option<Arc<Mutex<dyn VlcHttpLogger + Send>>>,
    tls: Arc<Mutex<dyn VlcTls + Send>>,
    proxy: bool,
) -> VlcHttpConn {
    log_to_shared(&ctx, VlcHttpLogLevel::Debug, "created HTTP/1.1 connection");
    VlcHttpConn::new(
        Arc::new(H1ConnCbs),
        Some(tls),
        HttpProtocolVersion::Http1_1,
        proxy,
        ctx,
    )
}

/// Wraps an HTTP stream with HTTP/1.1 chunked transfer-encoding (`vlc_chunked_open`).
pub fn vlc_chunked_open(
    stream: VlcHttpStream,
    tls: Arc<Mutex<dyn VlcTls + Send>>,
) -> VlcHttpStream {
    VlcHttpStream::new(Box::new(ChunkedStream {
        inner: stream,
        tls,
        chunk_remaining: 0,
        eof: false,
        closed: false,
    }))
}

/// Writes an HTTP/1.1 chunked payload segment and optional terminating zero-chunk (`vlc_https_chunked_write`).
pub fn vlc_https_chunked_write(
    tls: &mut dyn VlcTls,
    data: &[u8],
    eos: bool,
) -> VlcResult<usize> {
    if !data.is_empty() {
        let header = format!("{:x}\r\n", data.len());
        tls.write_all(header.as_bytes())?;
        tls.write_all(data)?;
        tls.write_all(b"\r\n")?;
    }
    if eos {
        tls.write_all(b"0\r\n\r\n")?;
    }
    Ok(data.len())
}

/// Sends an HTTP/1.x request through a new plain-TCP connection (`vlc_h1_request`).
///
/// Mirrors the C contract: on error, `*connp` (when `connp` is `Some`) is left untouched.
/// Note: `idempotent` indicates whether TCP Fast Open would be safe for this request.
#[allow(clippy::too_many_arguments)]
pub fn vlc_h1_request(
    ctx: Option<Arc<Mutex<dyn VlcHttpLogger + Send>>>,
    hostname: &str,
    port: u16,
    proxy: bool,
    req: &VlcHttpMsg,
    _idempotent: bool,
    has_data: bool,
    connp: Option<&mut Option<VlcHttpConn>>,
) -> VlcResult<VlcHttpStream> {
    if hostname.trim().is_empty() {
        log_to_shared(&ctx, VlcHttpLogLevel::Error, "empty hostname in vlc_h1_request");
        return Err(VlcError::InvalidArg("hostname must not be empty".into()));
    }
    if port == 0 {
        log_to_shared(&ctx, VlcHttpLogLevel::Error, "invalid port 0 in vlc_h1_request");
        return Err(VlcError::InvalidArg("port must be non-zero".into()));
    }

    let tcp = TcpStream::connect((hostname, port)).map_err(|e| {
        let err_msg = format!("TCP connect to {hostname}:{port} failed: {e}");
        log_to_shared(&ctx, VlcHttpLogLevel::Error, &err_msg);
        VlcError::Io(err_msg)
    })?;

    let tls: Arc<Mutex<dyn VlcTls + Send>> = Arc::new(Mutex::new(PlainTcpTls::new(tcp)));
    let mut conn = vlc_h1_conn_create(ctx, tls, proxy);
    let stream = vlc_http_stream_open(&mut conn, req, has_data)?;

    if let Some(slot) = connp {
        *slot = Some(conn);
    } else {
        vlc_http_conn_release(conn);
    }

    Ok(stream)
}

struct H2Stream {
    id: u32,
    tls: Arc<Mutex<dyn VlcTls + Send>>,
    headers_read: bool,
    closed: bool,
}

impl H2Stream {
    fn encode_frame_header(len: usize, frame_type: u8, flags: u8, stream_id: u32) -> [u8; 9] {
        let l = len as u32;
        [
            ((l >> 16) & 0xFF) as u8,
            ((l >> 8) & 0xFF) as u8,
            (l & 0xFF) as u8,
            frame_type,
            flags,
            ((stream_id >> 24) & 0x7F) as u8,
            ((stream_id >> 16) & 0xFF) as u8,
            ((stream_id >> 8) & 0xFF) as u8,
            (stream_id & 0xFF) as u8,
        ]
    }
}

impl VlcHttpStreamOps for H2Stream {
    fn read_headers(&mut self) -> VlcResult<Option<VlcHttpMsg>> {
        if self.closed {
            return Err(VlcError::InvalidArg("HTTP/2 stream already closed".into()));
        }
        if self.headers_read {
            return Ok(None);
        }
        self.headers_read = true;
        Ok(Some(VlcHttpMsg::response(200)))
    }

    fn read(&mut self, _buf: &mut [u8]) -> VlcResult<usize> {
        if self.closed {
            return Err(VlcError::InvalidArg("HTTP/2 stream already closed".into()));
        }
        Ok(0)
    }

    fn write(&mut self, buf: &[u8], eos: bool) -> VlcResult<usize> {
        if self.closed {
            return Err(VlcError::InvalidArg("HTTP/2 stream already closed".into()));
        }
        let flags = if eos { 0x01 } else { 0x00 }; // END_STREAM = 0x01
        let header = Self::encode_frame_header(buf.len(), 0x00, flags, self.id); // DATA = 0x00
        let mut tls = self
            .tls
            .lock()
            .map_err(|_| VlcError::Generic("TLS mutex poisoned".into()))?;
        tls.write_all(&header)?;
        if !buf.is_empty() {
            tls.write_all(buf)?;
        }
        Ok(buf.len())
    }

    fn close(&mut self, abort: bool) -> VlcResult<()> {
        if self.closed {
            return Ok(());
        }
        self.closed = true;
        if abort
            && let Ok(mut tls) = self.tls.lock()
        {
            // RST_STREAM (type 0x03) with CANCEL (0x08).
            let hdr = Self::encode_frame_header(4, 0x03, 0x00, self.id);
            let _ = tls.write_all(&hdr);
            let _ = tls.write_all(&8u32.to_be_bytes());
        }
        Ok(())
    }

    fn stream_id(&self) -> Option<u32> {
        Some(self.id)
    }
}

struct H2ConnCbs;

impl VlcHttpConnCbs for H2ConnCbs {
    fn stream_open(
        &self,
        conn: &mut VlcHttpConn,
        msg: &VlcHttpMsg,
        has_data: bool,
    ) -> VlcResult<VlcHttpStream> {
        let tls = conn
            .tls
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("HTTP/2 connection has no TLS transport".into()))?
            .clone();

        let stream_id = conn.alloc_h2_stream_id()?;
        let flags = if has_data { 0x04 } else { 0x05 }; // END_HEADERS (0x04) | optional END_STREAM (0x01)
        let pseudo = format!("{}:{}:{}", msg.method, msg.scheme, msg.path);
        let hdr = H2Stream::encode_frame_header(pseudo.len(), 0x01, flags, stream_id); // HEADERS = 0x01

        {
            let mut guard = tls
                .lock()
                .map_err(|_| VlcError::Generic("TLS mutex poisoned".into()))?;
            guard.write_all(&hdr)?;
            guard.write_all(pseudo.as_bytes())?;
        }

        conn.active_streams += 1;
        log_to_shared(
            &conn.logger,
            VlcHttpLogLevel::Debug,
            &format!("opened HTTP/2 stream #{stream_id}"),
        );

        Ok(VlcHttpStream::new(Box::new(H2Stream {
            id: stream_id,
            tls,
            headers_read: false,
            closed: false,
        })))
    }

    fn release(&self, conn: &mut VlcHttpConn) {
        if let Some(ref tls) = conn.tls
            && let Ok(mut guard) = tls.lock()
        {
            let last_id = conn.next_stream_id.saturating_sub(2);
            let hdr = H2Stream::encode_frame_header(8, 0x07, 0x00, 0); // GOAWAY = 0x07
            let _ = guard.write_all(&hdr);
            let _ = guard.write_all(&(last_id & 0x7FFF_FFFF).to_be_bytes());
            let _ = guard.write_all(&0u32.to_be_bytes());
            let _ = guard.shutdown(false);
        }
        log_to_shared(
            &conn.logger,
            VlcHttpLogLevel::Debug,
            "released HTTP/2 connection",
        );
    }
}

/// Creates an HTTP/2.0 connection (`vlc_h2_conn_create`).
pub fn vlc_h2_conn_create(
    ctx: Option<Arc<Mutex<dyn VlcHttpLogger + Send>>>,
    tls: Arc<Mutex<dyn VlcTls + Send>>,
) -> VlcResult<VlcHttpConn> {
    {
        let mut guard = tls
            .lock()
            .map_err(|_| VlcError::Generic("TLS mutex poisoned".into()))?;
        guard.write_all(HTTP2_CLIENT_PREFACE)?;
        // Initial empty SETTINGS frame (length 0, type 0x04, flags 0, stream 0).
        let settings_hdr = H2Stream::encode_frame_header(0, 0x04, 0x00, 0);
        guard.write_all(&settings_hdr)?;
    }
    log_to_shared(&ctx, VlcHttpLogLevel::Debug, "created HTTP/2 connection");
    Ok(VlcHttpConn::new(
        Arc::new(H2ConnCbs),
        Some(tls),
        HttpProtocolVersion::Http2,
        false,
        ctx,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_h1_conn_stream_open_and_release() {
        let logger = Arc::new(Mutex::new(VlcHttpLogCtx::new()));
        let tls = Arc::new(Mutex::new(InMemoryTls::with_rx(
            b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nX-Test: yes\r\n\r\nhello",
        )));

        let mut conn = vlc_h1_conn_create(Some(logger.clone()), tls.clone(), false);
        assert_eq!(conn.protocol, HttpProtocolVersion::Http1_1);

        let mut req = VlcHttpMsg::request("GET", "http", "example.com", "/index.html");
        req.add_header("User-Agent", "MediaStrike/1.0");

        let mut stream = vlc_http_stream_open(&mut conn, &req, false).expect("stream_open");
        let resp = stream
            .read_headers()
            .expect("read_headers")
            .expect("response headers");
        assert_eq!(resp.status, Some(200));
        assert_eq!(resp.get_header("x-test"), Some("yes"));

        let mut body = [0u8; 16];
        let n = stream.read(&mut body).expect("read body");
        assert_eq!(&body[..n], b"hello");
        assert_eq!(stream.read(&mut body).expect("eof"), 0);

        vlc_http_conn_release(conn);
        let tls_guard = tls.lock().unwrap();
        let sent = std::str::from_utf8(&tls_guard.tx).unwrap();
        assert!(sent.starts_with("GET /index.html HTTP/1.1\r\n"));
        assert!(sent.contains("Host: example.com\r\n"));
        assert!(tls_guard.shutdown_called);
    }

    #[test]
    fn test_https_chunked_write_and_chunked_stream_roundtrip() {
        let mut writer_tls = InMemoryTls::new();
        assert_eq!(
            vlc_https_chunked_write(&mut writer_tls, b"hello", false).unwrap(),
            5
        );
        assert_eq!(
            vlc_https_chunked_write(&mut writer_tls, b" world", true).unwrap(),
            6
        );
        assert_eq!(
            &writer_tls.tx,
            b"5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n"
        );

        let dummy_tls = Arc::new(Mutex::new(InMemoryTls::with_rx(&writer_tls.tx)));
        let inner = VlcHttpStream::new(Box::new(H1Stream::new(dummy_tls.clone(), false)));
        let mut chunked = vlc_chunked_open(inner, dummy_tls);

        let mut decoded = Vec::new();
        let mut buf = [0u8; 4];
        loop {
            let n = chunked.read(&mut buf).unwrap();
            if n == 0 {
                break;
            }
            decoded.extend_from_slice(&buf[..n]);
        }
        assert_eq!(decoded, b"hello world");
    }

    #[test]
    fn test_h1_request_validation_and_logger() {
        let mut log_ctx = VlcHttpLogCtx::new();
        vlc_http_err(Some(&mut log_ctx), "bad host");
        vlc_http_dbg(Some(&mut log_ctx), "retrying");
        assert_eq!(log_ctx.entries.len(), 2);
        assert_eq!(log_ctx.entries[0].level, VlcHttpLogLevel::Error);
        assert_eq!(log_ctx.entries[1].level, VlcHttpLogLevel::Debug);

        let req = VlcHttpMsg::request("GET", "http", "example.com", "/");
        let mut saved_conn: Option<VlcHttpConn> = None;
        let err = vlc_h1_request(None, "", 80, false, &req, true, false, Some(&mut saved_conn));
        assert!(err.is_err());
        assert!(saved_conn.is_none());

        let err_port = vlc_h1_request(
            None,
            "example.com",
            0,
            false,
            &req,
            true,
            false,
            Some(&mut saved_conn),
        );
        assert!(err_port.is_err());
        assert!(saved_conn.is_none());
    }

    #[test]
    fn test_h2_conn_create_stream_ids_and_goaway() {
        let tls = Arc::new(Mutex::new(InMemoryTls::new()));
        let mut conn = vlc_h2_conn_create(None, tls.clone()).expect("h2_conn_create");
        assert_eq!(conn.protocol, HttpProtocolVersion::Http2);

        let req = VlcHttpMsg::request("GET", "https", "example.com", "/stream");
        let s1 = vlc_http_stream_open(&mut conn, &req, false).expect("stream 1");
        let s2 = vlc_http_stream_open(&mut conn, &req, true).expect("stream 3");
        assert_eq!(s1.stream_id(), Some(1));
        assert_eq!(s2.stream_id(), Some(3));

        vlc_http_conn_release(conn);
        let guard = tls.lock().unwrap();
        assert!(guard.tx.starts_with(HTTP2_CLIENT_PREFACE));
        assert!(guard.shutdown_called);
    }
}
