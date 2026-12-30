//! Pure-Rust port of `videolan/vlc` `modules/access/http/tunnel_test.c`.
//!
//! Upstream provenance:
//! - Source: `modules/access/http/tunnel_test.c` (HTTP CONNECT tunnel test)
//! - Copyright (C) 2015 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This self-contained module provides the HTTP CONNECT proxy URL parser,
//! Basic credential encoder, HTTP/1.1 `CONNECT` request builder and validator,
//! loopback mock proxy server, and `vlc_https_connect_proxy` client probe
//! matching the test scenarios of `tunnel_test.c`.

use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::prelude::*;

/// Upstream VLC test module identifier (`vlc_module_name`).
pub const VLC_MODULE_NAME: &str = "test_http_tunnel";

/// Default HTTPS destination port when `0` is passed to `vlc_https_connect_proxy`.
pub const DEFAULT_HTTPS_PORT: u16 = 443;

/// Fixed request receive buffer size used by `proxy_client_process` in `tunnel_test.c`.
pub const PROXY_BUFFER_SIZE: usize = 1024;

/// Listen backlog passed to `listen()` in `tunnel_test.c`.
pub const PROXY_LISTEN_BACKLOG: usize = 255;

/// Expected target host verified by the mock proxy server in `tunnel_test.c`.
pub const TEST_TARGET_HOST: &str = "www.example.com";

/// Expected `Proxy-Authorization` header (`Aladdin:open sesame` in Basic auth).
pub const EXPECTED_PROXY_AUTH_HEADER: &str =
    "\r\nProxy-Authorization: Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==\r\n";

/// Response returned by the mock proxy server in `tunnel_test.c`.
pub const MOCK_PROXY_ERROR_RESPONSE: &[u8] = b"HTTP/1.1 500 Failure\r\n\r\n";

const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_millis(250);
const DEFAULT_IO_TIMEOUT: Duration = Duration::from_millis(250);

/// Parsed HTTP/HTTPS proxy URL components (`vlc_url_t` subset).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyUrl {
    pub scheme: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: String,
    pub port: u16,
}

/// Parsed HTTP/1.x `CONNECT` request as validated by `proxy_client_process`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectRequest {
    pub host: String,
    pub port: u16,
    pub http_minor_version: u8,
    pub host_header_host: String,
    pub host_header_port: u16,
    pub proxy_authorization: Option<String>,
}

/// Result of a successful HTTP `CONNECT` tunnel negotiation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TunnelConnection {
    pub status_code: u16,
    pub reason: String,
    pub http2: bool,
}

/// Percent-decodes URL userinfo/components (e.g. `open%20sesame` -> `open sesame`).
pub fn percent_decode(input: &str) -> VlcResult<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(VlcError::InvalidArg(format!(
                    "truncated percent-encoding in '{input}'"
                )));
            }
            let hi = hex_nibble(bytes[i + 1]).ok_or_else(|| {
                VlcError::InvalidArg(format!("invalid hex digit in '{input}'"))
            })?;
            let lo = hex_nibble(bytes[i + 2]).ok_or_else(|| {
                VlcError::InvalidArg(format!("invalid hex digit in '{input}'"))
            })?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }

    String::from_utf8(out)
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 after percent-decode: {e}")))
}

/// Percent-encodes URL userinfo bytes (space and non-unreserved ASCII).
pub fn percent_encode_userinfo(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(hex_upper(byte >> 4));
            out.push(hex_upper(byte & 0x0f));
        }
    }
    out
}

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

const fn hex_upper(nibble: u8) -> char {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    HEX[(nibble & 0x0f) as usize] as char
}

/// Encodes `username:password` using standard RFC 4648 Base64 for HTTP Basic auth.
pub fn encode_basic_credentials(username: &str, password: &str) -> String {
    const TABLE: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    let mut raw = Vec::with_capacity(username.len() + 1 + password.len());
    raw.extend_from_slice(username.as_bytes());
    raw.push(b':');
    raw.extend_from_slice(password.as_bytes());

    let mut encoded = String::with_capacity(raw.len().div_ceil(3) * 4);
    for chunk in raw.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        encoded.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        encoded.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            encoded.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            encoded.push('=');
        }
        if chunk.len() > 2 {
            encoded.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            encoded.push('=');
        }
    }
    encoded
}

/// Parses a proxy URL into scheme, optional decoded userinfo, host, and port.
pub fn parse_proxy_url(raw: &str) -> VlcResult<ProxyUrl> {
    let (scheme_raw, rest) = raw
        .split_once("://")
        .ok_or_else(|| VlcError::InvalidArg(format!("proxy URL missing scheme: '{raw}'")))?;

    if scheme_raw.is_empty() {
        return Err(VlcError::InvalidArg("proxy URL has empty scheme".into()));
    }
    let scheme = scheme_raw.to_ascii_lowercase();

    let authority = match rest.find(['/', '?', '#']) {
        Some(idx) => &rest[..idx],
        None => rest,
    };

    if authority.is_empty() {
        return Err(VlcError::InvalidArg(format!("proxy URL missing host: '{raw}'")));
    }

    let (userinfo_opt, hostport) = match authority.rsplit_once('@') {
        Some((userinfo, hp)) => (Some(userinfo), hp),
        None => (None, authority),
    };

    let (username, password) = match userinfo_opt {
        Some(ui) => match ui.split_once(':') {
            Some((u, p)) => (Some(percent_decode(u)?), Some(percent_decode(p)?)),
            None => (Some(percent_decode(ui)?), None),
        },
        None => (None, None),
    };

    let default_port = match scheme.as_str() {
        "http" => 80,
        "https" => DEFAULT_HTTPS_PORT,
        _ => 0,
    };

    let (host, port) = parse_host_port(hostport, default_port)?;
    if host.is_empty() {
        return Err(VlcError::InvalidArg(format!("proxy URL has empty host: '{raw}'")));
    }

    Ok(ProxyUrl {
        scheme,
        username,
        password,
        host,
        port,
    })
}

fn parse_host_port(hostport: &str, default_port: u16) -> VlcResult<(String, u16)> {
    if let Some(after_open) = hostport.strip_prefix('[') {
        let close_idx = after_open.find(']').ok_or_else(|| {
            VlcError::InvalidArg(format!("unclosed IPv6 literal in '{hostport}'"))
        })?;
        let host = &after_open[..close_idx];
        let remainder = &after_open[close_idx + 1..];
        if remainder.is_empty() {
            return Ok((host.to_string(), default_port));
        }
        let port_str = remainder.strip_prefix(':').ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid trailing characters after IPv6 host: '{hostport}'"))
        })?;
        let port = parse_port(port_str)?;
        Ok((host.to_string(), port))
    } else if let Some((host, port_str)) = hostport.rsplit_once(':') {
        if host.contains(':') {
            return Err(VlcError::InvalidArg(format!(
                "unbracketed IPv6 address in '{hostport}'"
            )));
        }
        let port = parse_port(port_str)?;
        Ok((host.to_string(), port))
    } else {
        Ok((hostport.to_string(), default_port))
    }
}

fn parse_port(port_str: &str) -> VlcResult<u16> {
    if port_str.is_empty() {
        return Err(VlcError::InvalidArg("empty port number".into()));
    }
    let port: u16 = port_str
        .parse()
        .map_err(|_| VlcError::InvalidArg(format!("invalid port '{port_str}'")))?;
    if port == 0 {
        return Err(VlcError::InvalidArg("port 0 is invalid".into()));
    }
    Ok(port)
}

/// Formats an HTTP/1.1 `CONNECT` request matching VLC's `tunnel.c` layout.
pub fn format_connect_request(
    hostname: &str,
    port: u16,
    username: Option<&str>,
    password: Option<&str>,
) -> String {
    let authority = if hostname.contains(':') && !hostname.starts_with('[') {
        format!("[{hostname}]:{port}")
    } else {
        format!("{hostname}:{port}")
    };

    let mut req = format!(
        "CONNECT {authority} HTTP/1.1\r\n\
         Host: {authority}\r\n\
         ALPN: h2, http%2F1.1\r\n\
         User-Agent: VLC/4.0.0-dev\r\n"
    );

    if let Some(user) = username {
        let pass = password.unwrap_or("");
        let token = encode_basic_credentials(user, pass);
        req.push_str(&format!("Proxy-Authorization: Basic {token}\r\n"));
    }

    req.push_str("\r\n");
    req
}

/// Parses an HTTP `CONNECT` request buffer up to the `\r\n\r\n` header terminator.
pub fn parse_connect_request(raw: &str) -> VlcResult<ConnectRequest> {
    let header_end = raw
        .find("\r\n\r\n")
        .ok_or_else(|| VlcError::InvalidArg("incomplete HTTP request headers".into()))?;
    let header_block = &raw[..header_end];

    let mut lines = header_block.split("\r\n");
    let request_line = lines
        .next()
        .ok_or_else(|| VlcError::InvalidArg("missing HTTP request line".into()))?;

    let mut req_parts = request_line.split(' ');
    let method = req_parts.next().unwrap_or("");
    let target = req_parts
        .next()
        .ok_or_else(|| VlcError::InvalidArg("missing CONNECT target".into()))?;
    let version = req_parts
        .next()
        .ok_or_else(|| VlcError::InvalidArg("missing HTTP version".into()))?;
    if req_parts.next().is_some() || method != "CONNECT" {
        return Err(VlcError::InvalidArg(format!(
            "expected CONNECT request line, got '{request_line}'"
        )));
    }

    let minor_str = version.strip_prefix("HTTP/1.").ok_or_else(|| {
        VlcError::InvalidArg(format!("expected HTTP/1.x version, got '{version}'"))
    })?;
    let http_minor_version: u8 = minor_str
        .parse()
        .map_err(|_| VlcError::InvalidArg(format!("invalid HTTP minor version '{version}'")))?;

    let (host, port) = parse_host_port(target, 0)?;
    if port == 0 {
        return Err(VlcError::InvalidArg("CONNECT target missing port".into()));
    }

    // `tunnel_test.c` requires the `Host:` header immediately after the request line.
    let second_line = lines
        .next()
        .ok_or_else(|| VlcError::InvalidArg("missing Host header".into()))?;
    let host_value = second_line
        .strip_prefix("Host: ")
        .ok_or_else(|| VlcError::InvalidArg(format!("expected Host header, got '{second_line}'")))?;
    let (host_header_host, host_header_port) = parse_host_port(host_value, 0)?;
    if host_header_port == 0 {
        return Err(VlcError::InvalidArg("Host header missing port".into()));
    }

    let mut proxy_authorization = None;
    for line in lines {
        if let Some(val) = line.strip_prefix("Proxy-Authorization: ") {
            proxy_authorization = Some(val.to_string());
        }
    }

    Ok(ConnectRequest {
        host,
        port,
        http_minor_version,
        host_header_host,
        host_header_port,
        proxy_authorization,
    })
}

/// Pure-Rust equivalent of `proxy_client_process(int fd)` from `tunnel_test.c`.
///
/// Reads an HTTP/1.1 `CONNECT` request until `\r\n\r\n`, verifies target
/// `www.example.com:443`, `Host: www.example.com:443`, and the expected Basic
/// `Proxy-Authorization` header, then writes `HTTP/1.1 500 Failure\r\n\r\n`.
pub fn proxy_client_process<R: Read, W: Write>(
    reader: &mut R,
    writer: &mut W,
) -> VlcResult<ConnectRequest> {
    let mut buf = [0u8; PROXY_BUFFER_SIZE];
    let mut buflen = 0usize;

    let max_len = buf.len() - 1;
    while find_header_end(&buf[..buflen]).is_none() {
        if buflen >= max_len {
            return Err(VlcError::InvalidArg(
                "HTTP request exceeded 1024-byte proxy buffer".into(),
            ));
        }
        let n = reader
            .read(&mut buf[buflen..max_len])
            .map_err(|e| VlcError::Io(format!("proxy recv failed: {e}")))?;
        if n == 0 {
            return Err(VlcError::Eof);
        }
        buflen += n;
    }

    let raw = std::str::from_utf8(&buf[..buflen])
        .map_err(|e| VlcError::InvalidArg(format!("non-UTF-8 proxy request: {e}")))?;
    let parsed = parse_connect_request(raw)?;

    if parsed.host != TEST_TARGET_HOST
        || parsed.port != DEFAULT_HTTPS_PORT
        || parsed.http_minor_version != 1
        || parsed.host_header_host != TEST_TARGET_HOST
        || parsed.host_header_port != DEFAULT_HTTPS_PORT
    {
        return Err(VlcError::InvalidArg(format!(
            "unexpected CONNECT request: {parsed:?}"
        )));
    }

    if !raw.contains(EXPECTED_PROXY_AUTH_HEADER) {
        return Err(VlcError::InvalidArg(
            "missing expected Basic Proxy-Authorization header".into(),
        ));
    }

    writer
        .write_all(MOCK_PROXY_ERROR_RESPONSE)
        .map_err(|e| VlcError::Io(format!("proxy write failed: {e}")))?;
    writer
        .flush()
        .map_err(|e| VlcError::Io(format!("proxy flush failed: {e}")))?;

    Ok(parsed)
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

/// Loopback mock proxy server mirroring `server_socket` and `proxy_thread` in `tunnel_test.c`.
pub struct MockProxyServer {
    listener: Option<TcpListener>,
    addr: SocketAddr,
    connection_count: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    last_error: Arc<std::sync::Mutex<Option<VlcError>>>,
    worker: Option<JoinHandle<()>>,
}

impl MockProxyServer {
    /// Binds a loopback TCP socket (`[::1]:0` preferred, matching `tunnel_test.c`,
    /// falling back to `127.0.0.1:0` if IPv6 loopback is unavailable).
    pub fn bind_loopback() -> VlcResult<Self> {
        let listener = TcpListener::bind(SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), 0))
            .or_else(|_| TcpListener::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0)))
            .map_err(|e| VlcError::Io(format!("failed to bind loopback proxy socket: {e}")))?;

        let addr = listener
            .local_addr()
            .map_err(|e| VlcError::Io(format!("failed to read local proxy address: {e}")))?;

        Ok(Self {
            listener: Some(listener),
            addr,
            connection_count: Arc::new(AtomicUsize::new(0)),
            stop: Arc::new(AtomicBool::new(false)),
            last_error: Arc::new(std::sync::Mutex::new(None)),
            worker: None,
        })
    }

    /// Returns the bound loopback port.
    pub fn port(&self) -> u16 {
        self.addr.port()
    }

    /// Returns the bound socket address.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Builds an HTTP proxy URL pointing to this server with percent-encoded credentials.
    pub fn proxy_url(&self, username: &str, password: &str) -> String {
        let user_enc = percent_encode_userinfo(username);
        let pass_enc = percent_encode_userinfo(password);
        match self.addr {
            SocketAddr::V6(v6) => {
                format!("http://{user_enc}:{pass_enc}@[{}]:{}", v6.ip(), v6.port())
            }
            SocketAddr::V4(v4) => {
                format!("http://{user_enc}:{pass_enc}@{}:{}", v4.ip(), v4.port())
            }
        }
    }

    /// Returns the number of client proxy connections processed so far.
    pub fn connection_count(&self) -> usize {
        self.connection_count.load(Ordering::Acquire)
    }

    /// Returns the last server-side error recorded by the proxy thread, if any.
    pub fn last_error(&self) -> Option<VlcError> {
        self.last_error
            .lock()
            .ok()
            .and_then(|guard| guard.clone())
    }

    /// Starts the background `proxy_thread` accept loop.
    pub fn start(&mut self) -> VlcResult<()> {
        if self.worker.is_some() {
            return Ok(());
        }
        let listener = self
            .listener
            .take()
            .ok_or_else(|| VlcError::Generic("proxy server listener already consumed".into()))?;
        let count = Arc::clone(&self.connection_count);
        let stop = Arc::clone(&self.stop);
        let last_err = Arc::clone(&self.last_error);

        let handle = thread::spawn(move || {
            while !stop.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((mut stream, _peer)) => {
                        if stop.load(Ordering::Acquire) {
                            break;
                        }
                        let _ = stream.set_read_timeout(Some(DEFAULT_IO_TIMEOUT));
                        let _ = stream.set_write_timeout(Some(DEFAULT_IO_TIMEOUT));
                        let mut reader = stream
                            .try_clone()
                            .map_err(|e| VlcError::Io(format!("stream clone failed: {e}")));
                        let res = match &mut reader {
                            Ok(r) => proxy_client_process(r, &mut stream),
                            Err(e) => Err(e.clone()),
                        };
                        let _ = stream.shutdown(Shutdown::Write);
                        if let Err(err) = res {
                            if let Ok(mut guard) = last_err.lock() {
                                *guard = Some(err);
                            }
                        }
                        count.fetch_add(1, Ordering::Release);
                    }
                    Err(err) if err.kind() == ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
        });

        self.worker = Some(handle);
        Ok(())
    }

    /// Signals the proxy thread to stop, wakes `accept()`, and joins cleanly.
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.worker.take() {
            // Wake the blocking `accept()` call with a fast loopback connect.
            let _ = TcpStream::connect_timeout(&self.addr, Duration::from_millis(50));
            let _ = handle.join();
        }
    }
}

impl Drop for MockProxyServer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Pure-Rust counterpart of `vlc_https_connect_proxy` from `modules/access/http/tunnel.c`
/// as exercised by `tunnel_test.c`.
pub fn vlc_https_connect_proxy(
    hostname: &str,
    port: u16,
    two: &mut bool,
    proxy: &str,
) -> VlcResult<TunnelConnection> {
    vlc_https_connect_proxy_with_timeout(hostname, port, two, proxy, DEFAULT_CONNECT_TIMEOUT)
}

/// Configurable-timeout variant of [`vlc_https_connect_proxy`].
pub fn vlc_https_connect_proxy_with_timeout(
    hostname: &str,
    port: u16,
    two: &mut bool,
    proxy: &str,
    timeout: Duration,
) -> VlcResult<TunnelConnection> {
    if hostname.is_empty() {
        return Err(VlcError::InvalidArg("target hostname cannot be empty".into()));
    }
    let target_port = if port == 0 { DEFAULT_HTTPS_PORT } else { port };
    let parsed_proxy = parse_proxy_url(proxy)?;

    if parsed_proxy.scheme == "https" {
        return Err(VlcError::Unsupported(
            "HTTPS proxy TLS wrapping requires external TLS credentials".into(),
        ));
    }
    if parsed_proxy.scheme != "http" {
        return Err(VlcError::Unsupported(format!(
            "unsupported proxy scheme '{}'",
            parsed_proxy.scheme
        )));
    }

    let ip: IpAddr = parsed_proxy
        .host
        .parse()
        .map_err(|_| VlcError::InvalidArg(format!("unresolvable proxy host '{}'", parsed_proxy.host)))?;
    let proxy_addr = SocketAddr::new(ip, parsed_proxy.port);

    let mut stream = TcpStream::connect_timeout(&proxy_addr, timeout)
        .map_err(|e| VlcError::Io(format!("proxy TCP connect failed: {e}")))?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let req = format_connect_request(
        hostname,
        target_port,
        parsed_proxy.username.as_deref(),
        parsed_proxy.password.as_deref(),
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| VlcError::Io(format!("proxy request write failed: {e}")))?;
    stream
        .flush()
        .map_err(|e| VlcError::Io(format!("proxy request flush failed: {e}")))?;

    let mut resp_buf = [0u8; PROXY_BUFFER_SIZE];
    let mut resp_len = 0usize;
    while find_header_end(&resp_buf[..resp_len]).is_none() {
        if resp_len >= resp_buf.len() {
            return Err(VlcError::InvalidArg("proxy response headers too large".into()));
        }
        let n = stream
            .read(&mut resp_buf[resp_len..])
            .map_err(|e| VlcError::Io(format!("proxy response read failed: {e}")))?;
        if n == 0 {
            return Err(VlcError::Eof);
        }
        resp_len += n;
    }

    let resp_str = std::str::from_utf8(&resp_buf[..resp_len])
        .map_err(|e| VlcError::InvalidArg(format!("non-UTF-8 proxy response: {e}")))?;
    parse_http_tunnel_response(resp_str, *two)
}

/// Parses an HTTP/1.x status line from a `CONNECT` proxy response.
pub fn parse_http_tunnel_response(raw: &str, http2: bool) -> VlcResult<TunnelConnection> {
    let status_line = raw
        .split("\r\n")
        .next()
        .ok_or_else(|| VlcError::InvalidArg("empty proxy response".into()))?;
    let mut parts = status_line.splitn(3, ' ');
    let version = parts.next().unwrap_or("");
    if !version.starts_with("HTTP/1.") {
        return Err(VlcError::InvalidArg(format!(
            "unexpected proxy response version '{version}'"
        )));
    }
    let code_str = parts
        .next()
        .ok_or_else(|| VlcError::InvalidArg(format!("missing status code in '{status_line}'")))?;
    let status_code: u16 = code_str
        .parse()
        .map_err(|_| VlcError::InvalidArg(format!("invalid HTTP status code '{code_str}'")))?;
    let reason = parts.next().unwrap_or("").to_string();

    if (status_code / 100) != 2 {
        return Err(VlcError::Generic(format!(
            "HTTP CONNECT tunnel rejected with {status_code} {reason}"
        )));
    }

    Ok(TunnelConnection {
        status_code,
        reason,
        http2,
    })
}

/// Runs the full `tunnel_test.c` test sequence and returns the observed `connection_count`.
pub fn run_tunnel_test() -> VlcResult<usize> {
    let mut two = false;

    // 1. Test bad URLs ("/test" and "ftp://proxy.example.com/").
    if vlc_https_connect_proxy(TEST_TARGET_HOST, 0, &mut two, "/test").is_ok() {
        return Err(VlcError::Generic("expected '/test' proxy URL to fail".into()));
    }
    if vlc_https_connect_proxy(TEST_TARGET_HOST, 0, &mut two, "ftp://proxy.example.com/").is_ok() {
        return Err(VlcError::Generic(
            "expected 'ftp://proxy.example.com/' proxy URL to fail".into(),
        ));
    }

    // 2. Bind and start the loopback mock proxy server.
    let mut server = MockProxyServer::bind_loopback()?;
    let url = server.proxy_url("Aladdin", "open sesame");
    server.start()?;

    // 3. Test proxy error (mock proxy validates request and returns HTTP 500).
    let res = vlc_https_connect_proxy(TEST_TARGET_HOST, 0, &mut two, &url);
    server.stop();

    if res.is_ok() {
        return Err(VlcError::Generic("expected HTTP 500 proxy error to fail".into()));
    }
    if let Some(err) = server.last_error() {
        return Err(err);
    }

    let count = server.connection_count();
    if count == 0 {
        return Err(VlcError::Generic("expected connection_count > 0".into()));
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn bad_proxy_urls_are_rejected() {
        let mut two = false;
        assert!(matches!(
            vlc_https_connect_proxy(TEST_TARGET_HOST, 0, &mut two, "/test"),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlc_https_connect_proxy(TEST_TARGET_HOST, 0, &mut two, "ftp://proxy.example.com/"),
            Err(VlcError::Unsupported(_))
        ));
        assert!(matches!(
            parse_proxy_url("http://"),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            parse_proxy_url("http://[::1"),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn proxy_url_percent_decodes_and_formats_basic_auth() {
        let parsed = parse_proxy_url("http://Aladdin:open%20sesame@[::1]:8443")
            .expect("valid IPv6 proxy URL with credentials");
        assert_eq!(parsed.scheme, "http");
        assert_eq!(parsed.username.as_deref(), Some("Aladdin"));
        assert_eq!(parsed.password.as_deref(), Some("open sesame"));
        assert_eq!(parsed.host, "::1");
        assert_eq!(parsed.port, 8443);

        let token = encode_basic_credentials(
            parsed.username.as_deref().unwrap(),
            parsed.password.as_deref().unwrap(),
        );
        assert_eq!(token, "QWxhZGRpbjpvcGVuIHNlc2FtZQ==");

        let req = format_connect_request(
            TEST_TARGET_HOST,
            DEFAULT_HTTPS_PORT,
            parsed.username.as_deref(),
            parsed.password.as_deref(),
        );
        assert!(req.starts_with("CONNECT www.example.com:443 HTTP/1.1\r\nHost: www.example.com:443\r\n"));
        assert!(req.contains(EXPECTED_PROXY_AUTH_HEADER));
    }

    #[test]
    fn proxy_client_process_validates_request_and_writes_500() {
        let raw_req = format_connect_request(
            TEST_TARGET_HOST,
            DEFAULT_HTTPS_PORT,
            Some("Aladdin"),
            Some("open sesame"),
        );
        let mut reader = Cursor::new(raw_req.into_bytes());
        let mut writer = Vec::new();

        let parsed = proxy_client_process(&mut reader, &mut writer)
            .expect("proxy_client_process should accept canonical CONNECT request");
        assert_eq!(parsed.host, TEST_TARGET_HOST);
        assert_eq!(parsed.port, DEFAULT_HTTPS_PORT);
        assert_eq!(parsed.http_minor_version, 1);
        assert_eq!(writer, MOCK_PROXY_ERROR_RESPONSE);

        // Missing Proxy-Authorization must fail validation.
        let unauth_req = format_connect_request(TEST_TARGET_HOST, DEFAULT_HTTPS_PORT, None, None);
        let mut unauth_reader = Cursor::new(unauth_req.into_bytes());
        let mut unauth_writer = Vec::new();
        assert!(proxy_client_process(&mut unauth_reader, &mut unauth_writer).is_err());
    }

    #[test]
    fn loopback_tunnel_test_end_to_end() {
        let count = run_tunnel_test().expect("loopback tunnel test should complete cleanly");
        assert_eq!(count, 1);
    }

    #[test]
    fn closed_port_fails_connection_fast() {
        // Bind then immediately drop a loopback listener to obtain an unlistening port.
        let probe = TcpListener::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0))
            .expect("ephemeral loopback bind");
        let closed_addr = probe.local_addr().expect("local addr");
        drop(probe);

        let url = format!("http://Aladdin:open%20sesame@{}:{}", closed_addr.ip(), closed_addr.port());
        let mut two = false;
        let res = vlc_https_connect_proxy_with_timeout(
            TEST_TARGET_HOST,
            0,
            &mut two,
            &url,
            Duration::from_millis(2),
        );
        assert!(matches!(res, Err(VlcError::Io(_))));
    }
}
