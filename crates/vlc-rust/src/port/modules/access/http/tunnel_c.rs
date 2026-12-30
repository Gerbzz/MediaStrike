//! Pure-Rust port of `videolan/vlc` `modules/access/http/tunnel.c` (HTTP CONNECT).
//!
//! Upstream provenance:
//! - Source file: `modules/access/http/tunnel.c`
//! - Copyright (C) 2015 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Default HTTPS target port when `port == 0` is passed to [`vlc_https_connect_proxy`].
pub const DEFAULT_HTTPS_PORT: u16 = 443;

/// Default HTTP proxy port when no explicit port is given in an `http://` proxy URL.
pub const DEFAULT_HTTP_PROXY_PORT: u16 = 80;

/// Header name sent on `CONNECT` requests to advertise ALPN preferences.
pub const TUNNEL_ALPN_HEADER_NAME: &str = "ALPN";

/// Header value sent on `CONNECT` requests (`h2, http%2F1.1`).
pub const TUNNEL_ALPN_HEADER_VALUE: &str = "h2, http%2F1.1";

/// ALPN protocol list offered during the inner TLS handshake after `CONNECT`.
pub const TUNNEL_ALPN_PROTOCOLS: [&str; 2] = ["h2", "http/1.1"];

/// Default User-Agent string mirroring `PACKAGE_NAME "/" PACKAGE_VERSION`.
pub const DEFAULT_TUNNEL_USER_AGENT: &str = concat!("VLC/", env!("CARGO_PKG_VERSION"));

/// Maximum HTTP response header block size accepted when reading a `CONNECT` reply.
const MAX_TUNNEL_HEADER_BYTES: usize = 64 * 1024;

/// Abstract TLS / socket transport matching VLC's `vlc_tls_t` and `vlc_tls_operations`.
pub trait VlcTls {
    /// Returns the underlying pollable file descriptor and updates desired poll `events`.
    fn poll_fd(&self, events: &mut i16) -> VlcResult<i32>;

    /// Reads bytes into scatter-gather buffers (`ops->readv`).
    fn read_vectored(&mut self, iov: &mut [&mut [u8]]) -> VlcResult<usize>;

    /// Writes bytes from scatter-gather buffers (`ops->writev`).
    fn write_vectored(&mut self, iov: &[&[u8]]) -> VlcResult<usize>;

    /// Shuts down the transport (`vlc_tls_Shutdown`).
    fn shutdown(&mut self, duplex: bool) -> VlcResult<()>;

    /// Closes the transport (`vlc_tls_Close`).
    fn close(&mut self) -> VlcResult<()>;
}

/// Non-owning proxy TLS adapter mirroring `vlc_tls_proxy_t` / `vlc_tls_proxy_ops`.
///
/// Mirrors the C behavior where `vlc_tls_ProxyClose` releases only the proxy wrapper
/// without closing the wrapped `sock` so `vlc_tls_ClientSessionCreate` can upgrade it.
#[derive(Debug)]
pub struct VlcTlsProxy<S: VlcTls> {
    sock: S,
    wrapper_closed: bool,
}

impl<S: VlcTls> VlcTlsProxy<S> {
    /// Creates a new `VlcTlsProxy` wrapping `sock`.
    pub fn new(sock: S) -> Self {
        Self {
            sock,
            wrapper_closed: false,
        }
    }

    /// Returns a shared reference to the wrapped transport.
    pub fn inner(&self) -> &S {
        &self.sock
    }

    /// Returns a mutable reference to the wrapped transport.
    pub fn inner_mut(&mut self) -> &mut S {
        &mut self.sock
    }

    /// Consumes the proxy wrapper and returns the underlying transport (`vlc_http_conn_release`).
    pub fn into_inner(self) -> S {
        self.sock
    }

    /// Returns whether [`VlcTls::close`] has been called on the proxy wrapper.
    pub const fn is_wrapper_closed(&self) -> bool {
        self.wrapper_closed
    }
}

impl<S: VlcTls> VlcTls for VlcTlsProxy<S> {
    fn poll_fd(&self, events: &mut i16) -> VlcResult<i32> {
        self.sock.poll_fd(events)
    }

    fn read_vectored(&mut self, iov: &mut [&mut [u8]]) -> VlcResult<usize> {
        self.sock.read_vectored(iov)
    }

    fn write_vectored(&mut self, iov: &[&[u8]]) -> VlcResult<usize> {
        self.sock.write_vectored(iov)
    }

    fn shutdown(&mut self, duplex: bool) -> VlcResult<()> {
        self.sock.shutdown(duplex)
    }

    fn close(&mut self) -> VlcResult<()> {
        // Mirrors `vlc_tls_ProxyClose`: only destroys the proxy wrapper, leaving `sock` open.
        self.wrapper_closed = true;
        Ok(())
    }
}

/// Supported proxy transport schemes in [`vlc_https_connect_proxy`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ProxyProtocol {
    Http,
    Https,
}

impl ProxyProtocol {
    /// Parses a URL scheme case-insensitively (`http` or `https`).
    pub fn parse(scheme: &str) -> VlcResult<Self> {
        if scheme.eq_ignore_ascii_case("https") {
            Ok(Self::Https)
        } else if scheme.eq_ignore_ascii_case("http") {
            Ok(Self::Http)
        } else {
            Err(VlcError::Unsupported(format!(
                "unsupported proxy protocol: {scheme}"
            )))
        }
    }

    /// Returns the default TCP port for this proxy scheme.
    pub const fn default_port(self) -> u16 {
        match self {
            Self::Http => DEFAULT_HTTP_PROXY_PORT,
            Self::Https => DEFAULT_HTTPS_PORT,
        }
    }
}

/// Parsed HTTP/HTTPS proxy URL mirroring the subset of `vlc_url_t` used by `tunnel.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ProxyUrl {
    pub protocol: ProxyProtocol,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: String,
    pub port: u16,
}

impl ProxyUrl {
    /// Parses a proxy URL string (`http://[user[:pass]@]host[:port]` or `https://...`).
    pub fn parse(proxy: &str) -> VlcResult<Self> {
        let trimmed = proxy.trim();
        let (scheme_raw, rest) = trimmed
            .split_once("://")
            .ok_or_else(|| VlcError::InvalidArg("proxy URL missing scheme".into()))?;

        if scheme_raw.is_empty() {
            return Err(VlcError::InvalidArg("proxy URL has empty scheme".into()));
        }
        let protocol = ProxyProtocol::parse(scheme_raw)?;

        // Strip any trailing path/query/fragment after authority.
        let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let authority = &rest[..authority_end];
        if authority.is_empty() {
            return Err(VlcError::InvalidArg("proxy URL missing host".into()));
        }

        let (userinfo_opt, hostport) = match authority.rsplit_once('@') {
            Some((u, hp)) => (Some(u), hp),
            None => (None, authority),
        };

        let (username, password) = match userinfo_opt {
            Some(userinfo) => match userinfo.split_once(':') {
                Some((u, p)) => (Some(percent_decode(u)), Some(percent_decode(p))),
                None => (Some(percent_decode(userinfo)), None),
            },
            None => (None, None),
        };

        let (host, port) = parse_host_and_port(hostport, protocol.default_port())?;
        if host.is_empty() {
            return Err(VlcError::InvalidArg("proxy URL has empty host".into()));
        }

        Ok(Self {
            protocol,
            username,
            password,
            host,
            port,
        })
    }
}

/// Outgoing HTTP `CONNECT` request representation (`struct vlc_http_msg`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HttpConnectRequest {
    pub method: String,
    pub authority: String,
    pub headers: Vec<(String, String)>,
}

impl HttpConnectRequest {
    /// Builds a `CONNECT` request matching `vlc_http_tunnel_open`.
    pub fn new(
        hostname: &str,
        port: u16,
        username: Option<&str>,
        password: Option<&str>,
        user_agent: Option<&str>,
    ) -> VlcResult<Self> {
        let authority = format_http_authority(hostname, port)?;
        let mut headers = Vec::with_capacity(4);
        headers.push(("Host".to_string(), authority.clone()));
        headers.push((
            TUNNEL_ALPN_HEADER_NAME.to_string(),
            TUNNEL_ALPN_HEADER_VALUE.to_string(),
        ));
        headers.push((
            "User-Agent".to_string(),
            user_agent.unwrap_or(DEFAULT_TUNNEL_USER_AGENT).to_string(),
        ));

        if let Some(user) = username {
            let encoded = encode_basic_credentials(user, password);
            headers.push((
                "Proxy-Authorization".to_string(),
                format!("Basic {encoded}"),
            ));
        }

        Ok(Self {
            method: "CONNECT".to_string(),
            authority,
            headers,
        })
    }

    /// Serializes this `CONNECT` request as an HTTP/1.1 wire message.
    pub fn to_http1_bytes(&self) -> Vec<u8> {
        let mut out = format!("{} {} HTTP/1.1\r\n", self.method, self.authority);
        for (name, value) in &self.headers {
            out.push_str(name);
            out.push_str(": ");
            out.push_str(value);
            out.push_str("\r\n");
        }
        out.push_str("\r\n");
        out.into_bytes()
    }
}

/// Parsed HTTP response to a `CONNECT` tunnel request (`struct vlc_http_msg`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HttpConnectResponse {
    pub version_minor: u8,
    pub status: u16,
    pub reason: String,
    pub headers: HashMap<String, String>,
}

impl HttpConnectResponse {
    /// Returns `true` for `1xx` interim status codes (`100..=199`).
    pub const fn is_interim(&self) -> bool {
        self.status >= 100 && self.status < 200
    }

    /// Returns `true` for `2xx` success status codes (`(status / 100) == 2`).
    pub const fn is_success(&self) -> bool {
        (self.status / 100) == 2
    }

    /// Looks up a response header case-insensitively.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .get(&name.to_ascii_lowercase())
            .map(|s| s.as_str())
    }
}

impl fmt::Display for HttpConnectResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HTTP/1.{} {} {}", self.version_minor, self.status, self.reason)
    }
}

/// Connector interface required by [`vlc_https_connect_proxy`] to dial proxies and upgrade TLS.
pub trait TlsProxyConnector {
    /// Concrete TLS / TCP transport type.
    type Stream: VlcTls;

    /// Connects to an HTTPS proxy (`vlc_https_connect`).
    ///
    /// Sets `two` to `true` if ALPN negotiated HTTP/2 with the proxy.
    fn connect_https(
        &mut self,
        host: &str,
        port: u16,
        two: &mut bool,
    ) -> VlcResult<Self::Stream>;

    /// Connects to a plaintext HTTP proxy over TCP (`vlc_tls_SocketOpenTCP`).
    fn open_tcp(&mut self, host: &str, port: u16) -> VlcResult<Self::Stream>;

    /// Upgrades an established tunnel socket to an end-to-end TLS session
    /// (`vlc_tls_ClientSessionCreate`), returning `(tls_stream, negotiated_alpn)`.
    fn upgrade_tls(
        &mut self,
        sock: Self::Stream,
        hostname: &str,
        service: &str,
        alpn: &[&str],
    ) -> VlcResult<(Self::Stream, Option<String>)>;
}

/// Formats `hostname` and `port` into an HTTP authority (`vlc_http_authority`).
///
/// IPv6 literals are bracketed as `[addr]:port`.
pub fn format_http_authority(hostname: &str, port: u16) -> VlcResult<String> {
    if hostname.is_empty() {
        return Err(VlcError::InvalidArg("hostname must not be empty".into()));
    }
    if hostname
        .bytes()
        .any(|b| b.is_ascii_control() || b == b' ' || b == b'/' || b == b'@')
    {
        return Err(VlcError::InvalidArg(format!(
            "invalid characters in hostname: {hostname}"
        )));
    }
    if port == 0 {
        return Err(VlcError::InvalidArg("port must be non-zero".into()));
    }

    if hostname.starts_with('[') && hostname.ends_with(']') {
        Ok(format!("{hostname}:{port}"))
    } else if hostname.contains(':') {
        Ok(format!("[{hostname}]:{port}"))
    } else {
        Ok(format!("{hostname}:{port}"))
    }
}

/// Opens an HTTP `CONNECT` tunnel over `transport` (`vlc_http_tunnel_open`).
///
/// Sends `CONNECT <hostname>:<port> HTTP/1.1` with `ALPN: h2, http%2F1.1`,
/// `User-Agent`, and optional Basic `Proxy-Authorization`, skips any `1xx`
/// interim responses, and succeeds only if the final status code is `2xx`.
pub fn vlc_http_tunnel_open<T: VlcTls>(
    transport: &mut T,
    hostname: &str,
    port: u16,
    username: Option<&str>,
    password: Option<&str>,
) -> VlcResult<HttpConnectResponse> {
    let req = HttpConnectRequest::new(hostname, port, username, password, None)?;
    let wire = req.to_http1_bytes();
    write_all_tls(transport, &wire)?;

    let mut buffer = Vec::with_capacity(512);
    loop {
        let resp = read_next_http_response(transport, &mut buffer)?;
        if resp.is_interim() {
            continue;
        }
        if !resp.is_success() {
            return Err(VlcError::Io(format!(
                "HTTP CONNECT tunnel rejected with status {} ({})",
                resp.status, resp.reason
            )));
        }
        return Ok(resp);
    }
}

/// Connects to `hostname:port` via an HTTP or HTTPS proxy (`vlc_https_connect_proxy`).
///
/// - Defaults `port` to `443` if `port == 0`.
/// - Parses `proxy` (`http://` or `https://`).
/// - Rejects HTTP/2 proxies (`ptwo == true`) since HTTP/2 proxy tunneling is not yet supported.
/// - Runs [`vlc_http_tunnel_open`] through a [`VlcTlsProxy`] adapter.
/// - Unwraps the underlying socket and upgrades it via `connector.upgrade_tls` with ALPN
///   `["h2", "http/1.1"]` when `*two` is true, or `["http/1.1"]` when `*two` is false.
/// - Updates `*two` to reflect whether `"h2"` was negotiated.
pub fn vlc_https_connect_proxy<C: TlsProxyConnector>(
    connector: &mut C,
    hostname: &str,
    port: u16,
    two: &mut bool,
    proxy: &str,
) -> VlcResult<C::Stream> {
    let target_port = if port == 0 { DEFAULT_HTTPS_PORT } else { port };
    let url = ProxyUrl::parse(proxy)?;

    let mut ptwo = false;
    let sock = match url.protocol {
        ProxyProtocol::Https => connector.connect_https(&url.host, url.port, &mut ptwo)?,
        ProxyProtocol::Http => connector.open_tcp(&url.host, url.port)?,
    };

    if ptwo {
        let mut sock = sock;
        let _ = sock.close();
        return Err(VlcError::Unsupported(
            "HTTP/2 proxy tunneling is not supported yet".into(),
        ));
    }

    let mut psock = VlcTlsProxy::new(sock);
    let tunnel_res = vlc_http_tunnel_open(
        &mut psock,
        hostname,
        target_port,
        url.username.as_deref(),
        url.password.as_deref(),
    );
    let _ = psock.close();
    let mut sock = psock.into_inner();

    if let Err(err) = tunnel_res {
        let _ = sock.close();
        return Err(err);
    }

    let alpn_slice = &TUNNEL_ALPN_PROTOCOLS[usize::from(!*two)..];
    match connector.upgrade_tls(sock, hostname, "https", alpn_slice) {
        Ok((tls, alp)) => {
            *two = alp.as_deref() == Some("h2");
            Ok(tls)
        }
        Err(err) => Err(err),
    }
}

/// Encodes `username` and optional `password` as RFC 7617 Basic credentials.
pub fn encode_basic_credentials(username: &str, password: Option<&str>) -> String {
    let pass = password.unwrap_or("");
    let raw = format!("{username}:{pass}");
    base64_encode(raw.as_bytes())
}

fn parse_host_and_port(hostport: &str, default_port: u16) -> VlcResult<(String, u16)> {
    if let Some(rest) = hostport.strip_prefix('[') {
        let (addr, after_bracket) = rest
            .split_once(']')
            .ok_or_else(|| VlcError::InvalidArg("unclosed IPv6 bracket in proxy URL".into()))?;
        let port = if after_bracket.is_empty() {
            default_port
        } else if let Some(port_str) = after_bracket.strip_prefix(':') {
            parse_port(port_str, default_port)?
        } else {
            return Err(VlcError::InvalidArg(
                "unexpected characters after IPv6 host in proxy URL".into(),
            ));
        };
        return Ok((addr.to_string(), port));
    }

    match hostport.rsplit_once(':') {
        Some((host, port_str)) if !host.contains(':') => {
            let port = parse_port(port_str, default_port)?;
            Ok((host.to_string(), port))
        }
        _ => Ok((hostport.to_string(), default_port)),
    }
}

fn parse_port(port_str: &str, default_port: u16) -> VlcResult<u16> {
    if port_str.is_empty() {
        return Ok(default_port);
    }
    let parsed: u16 = port_str
        .parse()
        .map_err(|_| VlcError::InvalidArg(format!("invalid proxy port: {port_str}")))?;
    if parsed == 0 {
        Ok(default_port)
    } else {
        Ok(parsed)
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn write_all_tls<T: VlcTls>(transport: &mut T, mut data: &[u8]) -> VlcResult<()> {
    while !data.is_empty() {
        let written = transport.write_vectored(&[data])?;
        if written == 0 {
            return Err(VlcError::Io("zero-byte write on TLS transport".into()));
        }
        data = &data[written..];
    }
    Ok(())
}

fn read_next_http_response<T: VlcTls>(
    transport: &mut T,
    buffer: &mut Vec<u8>,
) -> VlcResult<HttpConnectResponse> {
    let header_end = loop {
        if let Some((end_idx, sep_len)) = find_header_terminator(buffer) {
            let header_bytes = buffer[..end_idx].to_vec();
            buffer.drain(..end_idx + sep_len);
            break header_bytes;
        }
        if buffer.len() >= MAX_TUNNEL_HEADER_BYTES {
            return Err(VlcError::Io(
                "HTTP CONNECT response headers exceeded size limit".into(),
            ));
        }

        let mut chunk = [0u8; 1024];
        let n = transport.read_vectored(&mut [&mut chunk[..]])?;
        if n == 0 {
            return Err(VlcError::Eof);
        }
        buffer.extend_from_slice(&chunk[..n]);
    };

    parse_http_response_head(&header_end)
}

fn find_header_terminator(buf: &[u8]) -> Option<(usize, usize)> {
    let mut i = 0;
    while i < buf.len() {
        if buf[i..].starts_with(b"\r\n\r\n") {
            return Some((i, 4));
        }
        if buf[i..].starts_with(b"\n\n") {
            return Some((i, 2));
        }
        i += 1;
    }
    None
}

fn parse_http_response_head(raw: &[u8]) -> VlcResult<HttpConnectResponse> {
    let text = std::str::from_utf8(raw)
        .map_err(|_| VlcError::Io("HTTP CONNECT response is not valid UTF-8".into()))?;
    let mut lines = text.split('\n').map(|l| l.trim_end_matches('\r'));
    let status_line = lines
        .next()
        .ok_or_else(|| VlcError::Io("empty HTTP CONNECT response".into()))?;

    let (version_str, rest) = status_line
        .split_once(' ')
        .ok_or_else(|| VlcError::Io(format!("malformed HTTP status line: {status_line}")))?;
    let version_minor = match version_str {
        "HTTP/1.0" => 0,
        "HTTP/1.1" => 1,
        _ => {
            return Err(VlcError::Io(format!(
                "unsupported HTTP version in CONNECT reply: {version_str}"
            )));
        }
    };

    let (code_str, reason) = match rest.trim_start().split_once(' ') {
        Some((c, r)) => (c, r.trim()),
        None => (rest.trim(), ""),
    };
    let status: u16 = code_str
        .parse()
        .map_err(|_| VlcError::Io(format!("invalid HTTP status code: {code_str}")))?;
    if !(100..=599).contains(&status) {
        return Err(VlcError::Io(format!(
            "out-of-range HTTP status code: {status}"
        )));
    }

    let mut headers = HashMap::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        if let Some((name, val)) = line.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), val.trim().to_string());
        }
    }

    Ok(HttpConnectResponse {
        version_minor,
        status,
        reason: reason.to_string(),
        headers,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MockTls {
        rx: VecDeque<u8>,
        tx: Vec<u8>,
        closed: bool,
        shutdown_called: bool,
        read_chunk_cap: usize,
    }

    impl MockTls {
        fn new(response_bytes: &[u8]) -> Self {
            Self {
                rx: response_bytes.iter().copied().collect(),
                tx: Vec::new(),
                closed: false,
                shutdown_called: false,
                read_chunk_cap: 16,
            }
        }
    }

    impl VlcTls for MockTls {
        fn poll_fd(&self, events: &mut i16) -> VlcResult<i32> {
            *events |= 1;
            Ok(42)
        }

        fn read_vectored(&mut self, iov: &mut [&mut [u8]]) -> VlcResult<usize> {
            let mut total = 0usize;
            for slice in iov {
                if self.rx.is_empty() {
                    break;
                }
                let take = slice
                    .len()
                    .min(self.rx.len())
                    .min(self.read_chunk_cap.saturating_sub(total));
                for b in slice.iter_mut().take(take) {
                    *b = self.rx.pop_front().unwrap();
                }
                total += take;
                if total >= self.read_chunk_cap {
                    break;
                }
            }
            Ok(total)
        }

        fn write_vectored(&mut self, iov: &[&[u8]]) -> VlcResult<usize> {
            let mut total = 0usize;
            for slice in iov {
                self.tx.extend_from_slice(slice);
                total += slice.len();
            }
            Ok(total)
        }

        fn shutdown(&mut self, _duplex: bool) -> VlcResult<()> {
            self.shutdown_called = true;
            Ok(())
        }

        fn close(&mut self) -> VlcResult<()> {
            self.closed = true;
            Ok(())
        }
    }

    struct MockConnector {
        proxy_response: Vec<u8>,
        proxy_is_h2: bool,
        negotiated_alpn: Option<String>,
        upgraded_alpn_offered: Vec<String>,
        last_dialed_host: String,
        last_dialed_port: u16,
        last_dialed_https: bool,
        captured_tx: Vec<u8>,
    }

    impl TlsProxyConnector for MockConnector {
        type Stream = MockTls;

        fn connect_https(
            &mut self,
            host: &str,
            port: u16,
            two: &mut bool,
        ) -> VlcResult<Self::Stream> {
            self.last_dialed_host = host.to_string();
            self.last_dialed_port = port;
            self.last_dialed_https = true;
            *two = self.proxy_is_h2;
            Ok(MockTls::new(&self.proxy_response))
        }

        fn open_tcp(&mut self, host: &str, port: u16) -> VlcResult<Self::Stream> {
            self.last_dialed_host = host.to_string();
            self.last_dialed_port = port;
            self.last_dialed_https = false;
            Ok(MockTls::new(&self.proxy_response))
        }

        fn upgrade_tls(
            &mut self,
            sock: Self::Stream,
            _hostname: &str,
            _service: &str,
            alpn: &[&str],
        ) -> VlcResult<(Self::Stream, Option<String>)> {
            self.captured_tx = sock.tx.clone();
            assert!(!sock.closed, "inner socket must stay open across VlcTlsProxy::close");
            assert!(!sock.shutdown_called);
            self.upgraded_alpn_offered = alpn.iter().map(|s| (*s).to_string()).collect();
            Ok((sock, self.negotiated_alpn.clone()))
        }
    }

    #[test]
    fn test_format_http_authority_ipv4_and_ipv6() {
        assert_eq!(
            format_http_authority("example.com", 443).unwrap(),
            "example.com:443"
        );
        assert_eq!(
            format_http_authority("2001:db8::1", 8443).unwrap(),
            "[2001:db8::1]:8443"
        );
        assert_eq!(
            format_http_authority("[::1]", 443).unwrap(),
            "[::1]:443"
        );
        assert!(format_http_authority("", 443).is_err());
        assert!(format_http_authority("example.com", 0).is_err());
    }

    #[test]
    fn test_proxy_url_parse_variants() {
        let u1 = ProxyUrl::parse("http://alice:s%3Aecret@proxy.local:8080/ignored").unwrap();
        assert_eq!(u1.protocol, ProxyProtocol::Http);
        assert_eq!(u1.username.as_deref(), Some("alice"));
        assert_eq!(u1.password.as_deref(), Some("s:ecret"));
        assert_eq!(u1.host, "proxy.local");
        assert_eq!(u1.port, 8080);

        let u2 = ProxyUrl::parse("HTTPS://[::1]").unwrap();
        assert_eq!(u2.protocol, ProxyProtocol::Https);
        assert_eq!(u2.host, "::1");
        assert_eq!(u2.port, 443);
        assert_eq!(u2.username, None);

        assert!(ProxyUrl::parse("socks5://127.0.0.1:1080").is_err());
        assert!(ProxyUrl::parse("http://").is_err());
    }

    #[test]
    fn test_build_connect_request_with_basic_auth() {
        let req = HttpConnectRequest::new(
            "media.example.org",
            443,
            Some("Aladdin"),
            Some("open sesame"),
            Some("VLC/4.0"),
        )
        .unwrap();
        let text = String::from_utf8(req.to_http1_bytes()).unwrap();
        assert!(text.starts_with("CONNECT media.example.org:443 HTTP/1.1\r\n"));
        assert!(text.contains("ALPN: h2, http%2F1.1\r\n"));
        assert!(text.contains("User-Agent: VLC/4.0\r\n"));
        assert!(text.contains("Proxy-Authorization: Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==\r\n"));
    }

    #[test]
    fn test_vlc_http_tunnel_open_with_interim_and_final_response() {
        let raw = b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 Connection Established\r\nProxy-Agent: test\r\n\r\n";
        let mut sock = MockTls::new(raw);
        let resp = vlc_http_tunnel_open(&mut sock, "stream.example", 8443, Some("u"), None).unwrap();
        assert_eq!(resp.status, 200);
        assert_eq!(resp.header("proxy-agent"), Some("test"));

        let sent = String::from_utf8(sock.tx).unwrap();
        assert!(sent.contains("CONNECT stream.example:8443 HTTP/1.1\r\n"));
        // Empty password when password is None (`u:` -> `dTo=`)
        assert!(sent.contains("Proxy-Authorization: Basic dTo=\r\n"));
    }

    #[test]
    fn test_vlc_https_connect_proxy_alpn_and_error_cleanup() {
        let mut connector = MockConnector {
            proxy_response: b"HTTP/1.1 200 OK\r\n\r\n".to_vec(),
            proxy_is_h2: false,
            negotiated_alpn: Some("h2".to_string()),
            upgraded_alpn_offered: Vec::new(),
            last_dialed_host: String::new(),
            last_dialed_port: 0,
            last_dialed_https: false,
            captured_tx: Vec::new(),
        };

        let mut two = true;
        let _tls = vlc_https_connect_proxy(
            &mut connector,
            "target.example",
            0,
            &mut two,
            "https://proxy.example:8443",
        )
        .unwrap();
        assert!(two);
        assert!(connector.last_dialed_https);
        assert_eq!(connector.last_dialed_host, "proxy.example");
        assert_eq!(connector.last_dialed_port, 8443);
        assert_eq!(connector.upgraded_alpn_offered, vec!["h2", "http/1.1"]);
        assert!(String::from_utf8_lossy(&connector.captured_tx).contains("CONNECT target.example:443"));

        // When `*two` is false, only `http/1.1` is offered.
        let mut two_off = false;
        connector.negotiated_alpn = Some("http/1.1".to_string());
        let _tls2 = vlc_https_connect_proxy(
            &mut connector,
            "target.example",
            8443,
            &mut two_off,
            "http://proxy.example",
        )
        .unwrap();
        assert!(!two_off);
        assert!(!connector.last_dialed_https);
        assert_eq!(connector.last_dialed_port, 80);
        assert_eq!(connector.upgraded_alpn_offered, vec!["http/1.1"]);

        // Reject HTTP/2 proxies just like `assert(!ptwo)`.
        connector.proxy_is_h2 = true;
        let mut two_err = true;
        assert!(vlc_https_connect_proxy(
            &mut connector,
            "target.example",
            443,
            &mut two_err,
            "https://proxy.example",
        )
        .is_err());
    }
}
