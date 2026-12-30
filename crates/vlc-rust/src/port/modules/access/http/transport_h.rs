//! Pure-Rust port of `videolan/vlc` `modules/access/http/transport.h`
//! (HTTP/TLS TCP transport layer declarations).
//!
//! Upstream source: `videolan/vlc` — `modules/access/http/transport.h`
//! (along with its upstream behavioral contracts in `ports.c`, `connmgr.c`,
//! and `tunnel.c`).
//! Copyright © 2015, 2019 Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version, or (at your option) GPL-2.0-or-later, matching
//! upstream VLC.

use std::collections::VecDeque;
use std::fmt;

use crate::prelude::*;

/// Default TCP port for plain HTTP (`80`).
pub const VLC_HTTP_DEFAULT_PORT: u16 = 80;

/// Default TCP port for HTTPS (`443`).
pub const VLC_HTTPS_DEFAULT_PORT: u16 = 443;

/// ALPN protocol list offered for HTTP/2 + HTTP/1.1 TLS connections (`{"h2", "http/1.1"}`).
pub const VLC_HTTPS_ALPN_H2: &[&str] = &["h2", "http/1.1"];

/// ALPN protocol list offered when HTTP/2 is disabled (`{"http/1.1"}`).
pub const VLC_HTTPS_ALPN_H1: &[&str] = &["http/1.1"];

/// Maximum header block size accepted while reading a proxy `CONNECT` response.
const MAX_CONNECT_HEADER_BYTES: usize = 64 * 1024;

/// Sorted ascending list of well-known service ports blocked for HTTP access
/// (mirrors `blocked_ports[]` in `modules/access/http/ports.c`).
pub const BLOCKED_PORTS: &[u16] = &[
    1,    // tcpmux
    7,    // echo
    9,    // discard
    11,   // systat
    13,   // daytime
    15,   // netstat
    17,   // QOTD
    19,   // character generator
    20,   // FTP data
    21,   // FTP access
    22,   // SSH
    23,   // Telnet
    25,   // SMTP
    37,   // time
    42,   // name
    43,   // nicname
    53,   // DNS
    77,   // priv-rjs
    79,   // finger
    87,   // ttylink
    95,   // supdup
    101,  // hostriame
    102,  // iso-tsap
    103,  // gppitnp
    104,  // acr-nema
    109,  // POP2
    110,  // POP3
    111,  // Sun RPC
    113,  // auth
    115,  // SFTP
    117,  // UUCP path service
    119,  // NNTP (i.e. Usenet)
    123,  // NTP
    135,  // DCE endpoint resolution
    139,  // NetBIOS
    143,  // IMAP2
    179,  // BGP
    389,  // LDAP
    465,  // SMTP/TLS
    512,  // remote exec
    513,  // remote login
    514,  // remote shell
    515,  // printer
    526,  // tempo
    530,  // courier
    531,  // chat
    532,  // netnews
    540,  // UUCP
    556,  // remotefs
    563,  // NNTP/TLS
    587,  // Submission (i.e. first hop SMTP)
    601,  // rsyslog
    636,  // LDAP/TLS
    993,  // LDAP/TLS (IMAPS)
    995,  // POP3/TLS
    2049, // NFS
    3659, // Apple SASL
    4045, // NFS RPC lockd
    6000, // X11
    6665, // IRC
    6666, // IRC
    6667, // IRC
    6668, // IRC
    6669, // IRC
];

/// Log severity level for HTTP transport diagnostics.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcHttpLogLevel {
    Error,
    Debug,
}

/// Logger interface corresponding to the opaque `void *ctx` passed to `vlc_https_connect_proxy`.
pub trait VlcHttpLogger {
    fn log(&mut self, level: VlcHttpLogLevel, msg: &str);
}

/// In-memory logger context for recording transport diagnostics.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct VlcHttpLogCtx {
    pub entries: Vec<(VlcHttpLogLevel, String)>,
}

impl VlcHttpLogCtx {
    pub fn new() -> Self {
        Self::default()
    }
}

impl VlcHttpLogger for VlcHttpLogCtx {
    fn log(&mut self, level: VlcHttpLogLevel, msg: &str) {
        self.entries.push((level, msg.to_owned()));
    }
}

/// Bidirectional stream transport corresponding to `struct vlc_tls`.
pub trait VlcTls: Send {
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    fn write(&mut self, buf: &[u8]) -> VlcResult<usize>;
    fn shutdown(&mut self, duplex: bool) -> VlcResult<()>;

    /// Negotiated ALPN protocol token (e.g. `"h2"` or `"http/1.1"`), if any.
    fn alpn(&self) -> Option<&str> {
        None
    }

    /// Writes the entire slice `buf`, returning an error on zero-byte progress.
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

/// C-style alias corresponding to `struct vlc_tls`.
#[allow(non_camel_case_types)]
pub type vlc_tls = dyn VlcTls;

/// TLS client credentials and session factory corresponding to `struct vlc_tls_client`.
pub trait VlcTlsClient: Send {
    /// Opens a TCP connection to `(name, port)` and performs a TLS handshake with `service` and `alpn`.
    fn open_tls(
        &mut self,
        name: &str,
        port: u16,
        service: &str,
        alpn: &[&str],
    ) -> VlcResult<(Box<dyn VlcTls>, Option<String>)>;

    /// Opens a plain TCP socket transport to `(name, port)` (`vlc_tls_SocketOpenTCP`).
    fn open_tcp(&mut self, name: &str, port: u16) -> VlcResult<Box<dyn VlcTls>>;

    /// Upgrades an existing socket/tunnel `sock` to a TLS client session (`vlc_tls_ClientSessionCreate`).
    fn client_session_create(
        &mut self,
        sock: Box<dyn VlcTls>,
        name: &str,
        service: &str,
        alpn: &[&str],
    ) -> VlcResult<(Box<dyn VlcTls>, Option<String>)>;
}

/// C-style alias corresponding to `struct vlc_tls_client`.
#[allow(non_camel_case_types)]
pub type vlc_tls_client = dyn VlcTlsClient;

/// Deterministic in-memory `VlcTls` stream for unit tests and buffered protocol framing.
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

/// Proxy URL scheme supported by `vlc_https_connect_proxy`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ProxyScheme {
    Http,
    Https,
}

impl fmt::Display for ProxyScheme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http => f.write_str("http"),
            Self::Https => f.write_str("https"),
        }
    }
}

/// Parsed HTTP/HTTPS proxy URL components (`vlc_UrlParse` subset for proxy tunneling).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ParsedProxyUrl {
    pub scheme: ProxyScheme,
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
}

/// Parses a proxy URL (`http://...` or `https://...`) into host, port, and optional Basic credentials.
pub fn parse_proxy_url(proxy: &str) -> VlcResult<ParsedProxyUrl> {
    let trimmed = proxy.trim();
    let (scheme_raw, rest) = trimmed
        .split_once("://")
        .ok_or_else(|| VlcError::InvalidArg(format!("proxy URL missing scheme: {proxy:?}")))?;

    let scheme = if scheme_raw.eq_ignore_ascii_case("https") {
        ProxyScheme::Https
    } else if scheme_raw.eq_ignore_ascii_case("http") {
        ProxyScheme::Http
    } else {
        return Err(VlcError::Unsupported(format!(
            "unsupported proxy URL scheme: {scheme_raw:?}"
        )));
    };

    let authority_end = rest
        .find(['/', '?', '#'])
        .unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty() {
        return Err(VlcError::InvalidArg("proxy URL missing host".into()));
    }

    let (userinfo, hostport) = match authority.rsplit_once('@') {
        Some((u, hp)) => (Some(u), hp),
        None => (None, authority),
    };

    let (username, password) = match userinfo {
        Some(u) => match u.split_once(':') {
            Some((user, pass)) => (Some(user.to_owned()), Some(pass.to_owned())),
            None => (Some(u.to_owned()), None),
        },
        None => (None, None),
    };

    let default_port = match scheme {
        ProxyScheme::Https => VLC_HTTPS_DEFAULT_PORT,
        ProxyScheme::Http => VLC_HTTP_DEFAULT_PORT,
    };

    let (host, port) = parse_host_port(hostport, default_port)?;
    validate_hostname(&host)?;

    Ok(ParsedProxyUrl {
        scheme,
        host,
        port,
        username,
        password,
    })
}

fn parse_host_port(hostport: &str, default_port: u16) -> VlcResult<(String, u16)> {
    if let Some(after_open) = hostport.strip_prefix('[') {
        let close_idx = after_open
            .find(']')
            .ok_or_else(|| VlcError::InvalidArg(format!("unclosed IPv6 host: {hostport:?}")))?;
        let host = &after_open[..close_idx];
        let rem = &after_open[close_idx + 1..];
        let port = if rem.is_empty() {
            default_port
        } else if let Some(port_str) = rem.strip_prefix(':') {
            parse_port_str(port_str, default_port)?
        } else {
            return Err(VlcError::InvalidArg(format!(
                "unexpected trailing characters after IPv6 host: {hostport:?}"
            )));
        };
        return Ok((host.to_owned(), port));
    }

    if let Some((host, port_str)) = hostport.rsplit_once(':') {
        if host.contains(':') {
            // Unbracketed IPv6 literal without explicit port.
            return Ok((hostport.to_owned(), default_port));
        }
        let port = parse_port_str(port_str, default_port)?;
        Ok((host.to_owned(), port))
    } else {
        Ok((hostport.to_owned(), default_port))
    }
}

fn parse_port_str(port_str: &str, default_port: u16) -> VlcResult<u16> {
    if port_str.is_empty() {
        return Ok(default_port);
    }
    let port: u16 = port_str
        .parse()
        .map_err(|_| VlcError::InvalidArg(format!("invalid proxy TCP port: {port_str:?}")))?;
    Ok(if port == 0 { default_port } else { port })
}

fn validate_hostname(name: &str) -> VlcResult<()> {
    if name.is_empty()
        || name
            .bytes()
            .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
    {
        return Err(VlcError::InvalidArg(format!(
            "invalid hostname: {name:?}"
        )));
    }
    Ok(())
}

fn resolve_https_port(port: u32) -> VlcResult<u16> {
    if port > u16::MAX as u32 {
        return Err(VlcError::InvalidArg(format!(
            "TCP port out of range: {port}"
        )));
    }
    Ok(if port == 0 {
        VLC_HTTPS_DEFAULT_PORT
    } else {
        port as u16
    })
}

/// Formats an authority string (`host:port` or `[ipv6]:port`) for HTTP `CONNECT`.
pub fn format_authority(hostname: &str, port: u16) -> String {
    if hostname.contains(':') && !hostname.starts_with('[') {
        format!("[{hostname}]:{port}")
    } else {
        format!("{hostname}:{port}")
    }
}

/// Checks whether a TCP port is on the HTTP special blocked-port list (`vlc_http_port_blocked`).
///
/// Any port value greater than `65535` or listed in [`BLOCKED_PORTS`] is blocked.
pub fn vlc_http_port_blocked(port: u32) -> bool {
    if port > u16::MAX as u32 {
        return true;
    }
    BLOCKED_PORTS.binary_search(&(port as u16)).is_ok()
}

/// Connects to an HTTPS origin directly using TLS with ALPN (`vlc_https_connect`).
///
/// - If `port == 0`, defaults to `443` ([`VLC_HTTPS_DEFAULT_PORT`]).
/// - When `*two` is `true`, offers `["h2", "http/1.1"]` via ALPN; otherwise offers `["http/1.1"]`.
/// - On success, updates `*two` to `true` iff the server negotiated `"h2"`.
pub fn vlc_https_connect(
    creds: &mut dyn VlcTlsClient,
    name: &str,
    port: u32,
    two: &mut bool,
) -> VlcResult<Box<dyn VlcTls>> {
    validate_hostname(name)?;
    let resolved_port = resolve_https_port(port)?;
    let alpn = if *two {
        VLC_HTTPS_ALPN_H2
    } else {
        VLC_HTTPS_ALPN_H1
    };

    let (tls, negotiated) = creds.open_tls(name, resolved_port, "https", alpn)?;
    let effective_alpn = negotiated.as_deref().or_else(|| tls.alpn());
    *two = effective_alpn == Some("h2");
    Ok(tls)
}

/// Connects to an HTTPS origin through an HTTP/HTTPS proxy using `CONNECT` (`vlc_https_connect_proxy`).
///
/// - If `port == 0`, defaults to `443` ([`VLC_HTTPS_DEFAULT_PORT`]).
/// - Parses `proxy` (`http://` or `https://`), opens a transport socket to the proxy,
///   sends an HTTP/1.1 `CONNECT <authority>` request (with optional Basic proxy credentials),
///   verifies a `2xx` tunnel response, and upgrades the tunnel via [`VlcTlsClient::client_session_create`].
/// - Updates `*two` to `true` iff the inner origin TLS session negotiated `"h2"`.
pub fn vlc_https_connect_proxy(
    mut ctx: Option<&mut dyn VlcHttpLogger>,
    creds: &mut dyn VlcTlsClient,
    name: &str,
    port: u32,
    two: &mut bool,
    proxy: &str,
) -> VlcResult<Box<dyn VlcTls>> {
    validate_hostname(name)?;
    let resolved_port = resolve_https_port(port)?;
    let parsed = parse_proxy_url(proxy)?;

    let mut sock = match parsed.scheme {
        ProxyScheme::Https => {
            let mut ptwo = false;
            let s = vlc_https_connect(creds, &parsed.host, parsed.port as u32, &mut ptwo)?;
            if ptwo {
                let mut s = s;
                let _ = s.shutdown(true);
                return Err(VlcError::Unsupported(
                    "HTTP/2 proxy tunneling is not supported yet".into(),
                ));
            }
            s
        }
        ProxyScheme::Http => creds.open_tcp(&parsed.host, parsed.port)?,
    };

    let connect_req = format_http_connect_request(
        name,
        resolved_port,
        parsed.username.as_deref(),
        parsed.password.as_deref(),
    );

    if let Err(err) = sock.write_all(connect_req.as_bytes()) {
        let _ = sock.shutdown(true);
        return Err(err);
    }

    match read_connect_response(&mut *sock) {
        Ok(status) if (200..300).contains(&status) => {}
        Ok(status) => {
            if let Some(logger) = ctx.as_deref_mut() {
                logger.log(
                    VlcHttpLogLevel::Error,
                    &format!("HTTP proxy CONNECT to {name}:{resolved_port} failed with status {status}"),
                );
            }
            let _ = sock.shutdown(true);
            return Err(VlcError::Io(format!(
                "HTTP proxy CONNECT failed with status {status}"
            )));
        }
        Err(err) => {
            if let Some(logger) = ctx.as_deref_mut() {
                logger.log(
                    VlcHttpLogLevel::Error,
                    &format!("HTTP proxy CONNECT error for {name}:{resolved_port}: {err}"),
                );
            }
            let _ = sock.shutdown(true);
            return Err(err);
        }
    }

    let alpn = if *two {
        VLC_HTTPS_ALPN_H2
    } else {
        VLC_HTTPS_ALPN_H1
    };

    let (tls, negotiated) = creds.client_session_create(sock, name, "https", alpn)?;
    let effective_alpn = negotiated.as_deref().or_else(|| tls.alpn());
    *two = effective_alpn == Some("h2");
    if let Some(logger) = ctx.as_deref_mut() {
        logger.log(
            VlcHttpLogLevel::Debug,
            &format!(
                "established HTTPS tunnel via {}://{}:{} (h2={})",
                parsed.scheme, parsed.host, parsed.port, *two
            ),
        );
    }
    Ok(tls)
}

/// Formats an HTTP/1.1 `CONNECT` tunnel request matching `vlc_http_tunnel_open` in `tunnel.c`.
pub fn format_http_connect_request(
    hostname: &str,
    port: u16,
    username: Option<&str>,
    password: Option<&str>,
) -> String {
    let authority = format_authority(hostname, port);
    let mut req = format!(
        "CONNECT {authority} HTTP/1.1\r\n\
         Host: {authority}\r\n\
         ALPN: h2, http%2F1.1\r\n\
         User-Agent: MediaStrike/VLC\r\n"
    );

    if let Some(user) = username {
        let raw_creds = format!("{user}:{}", password.unwrap_or(""));
        let encoded = encode_base64(raw_creds.as_bytes());
        req.push_str(&format!("Proxy-Authorization: Basic {encoded}\r\n"));
    }

    req.push_str("\r\n");
    req
}

fn read_connect_response(sock: &mut dyn VlcTls) -> VlcResult<u16> {
    loop {
        let status_line = read_crlf_line(sock, MAX_CONNECT_HEADER_BYTES)?
            .ok_or_else(|| VlcError::Io("unexpected EOF reading proxy CONNECT status".into()))?;
        let mut parts = status_line.splitn(3, ' ');
        let version = parts.next().unwrap_or("");
        let code_str = parts.next().unwrap_or("");
        if !version.starts_with("HTTP/1.") {
            return Err(VlcError::InvalidArg(format!(
                "invalid proxy CONNECT status line: {status_line:?}"
            )));
        }
        let status: u16 = code_str.parse().map_err(|_| {
            VlcError::InvalidArg(format!("invalid proxy CONNECT status code: {code_str:?}"))
        })?;

        let mut total_bytes = status_line.len();
        loop {
            let line = read_crlf_line(sock, MAX_CONNECT_HEADER_BYTES)?
                .ok_or_else(|| VlcError::Io("unexpected EOF inside proxy CONNECT headers".into()))?;
            total_bytes += line.len();
            if total_bytes > MAX_CONNECT_HEADER_BYTES {
                return Err(VlcError::InvalidArg(
                    "proxy CONNECT response headers exceeded limit".into(),
                ));
            }
            if line.is_empty() {
                break;
            }
        }

        // Skip interim 1xx informational responses (mirrors `vlc_http_msg_get_final`).
        if status / 100 != 1 {
            return Ok(status);
        }
    }
}

fn read_crlf_line(sock: &mut dyn VlcTls, max_len: usize) -> VlcResult<Option<String>> {
    let mut raw = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        let n = sock.read(&mut byte)?;
        if n == 0 {
            if raw.is_empty() {
                return Ok(None);
            }
            return Err(VlcError::Io("unexpected EOF while reading CRLF line".into()));
        }
        if byte[0] == b'\n' {
            if raw.last() == Some(&b'\r') {
                raw.pop();
            }
            let s = String::from_utf8(raw)
                .map_err(|_| VlcError::InvalidArg("invalid UTF-8 in HTTP header line".into()))?;
            return Ok(Some(s));
        }
        if raw.len() >= max_len {
            return Err(VlcError::InvalidArg(
                "HTTP header line exceeded maximum length".into(),
            ));
        }
        raw.push(byte[0]);
    }
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct MockTlsClient {
        negotiated_alpn: Option<String>,
        proxy_response: Vec<u8>,
        recorded_connect: Arc<Mutex<Option<(String, u16, Vec<String>)>>>,
        recorded_tcp: Arc<Mutex<Option<(String, u16)>>>,
        captured_proxy_tx: Arc<Mutex<Vec<u8>>>,
    }

    impl MockTlsClient {
        fn new(negotiated_alpn: Option<&str>, proxy_response: &[u8]) -> Self {
            Self {
                negotiated_alpn: negotiated_alpn.map(str::to_owned),
                proxy_response: proxy_response.to_vec(),
                recorded_connect: Arc::new(Mutex::new(None)),
                recorded_tcp: Arc::new(Mutex::new(None)),
                captured_proxy_tx: Arc::new(Mutex::new(Vec::new())),
            }
        }
    }

    struct CaptureTls {
        inner: InMemoryTls,
        captured_tx: Arc<Mutex<Vec<u8>>>,
    }

    impl VlcTls for CaptureTls {
        fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            self.inner.read(buf)
        }

        fn write(&mut self, buf: &[u8]) -> VlcResult<usize> {
            let n = self.inner.write(buf)?;
            if let Ok(mut guard) = self.captured_tx.lock() {
                guard.extend_from_slice(&buf[..n]);
            }
            Ok(n)
        }

        fn shutdown(&mut self, duplex: bool) -> VlcResult<()> {
            self.inner.shutdown(duplex)
        }

        fn alpn(&self) -> Option<&str> {
            self.inner.alpn()
        }
    }

    impl VlcTlsClient for MockTlsClient {
        fn open_tls(
            &mut self,
            name: &str,
            port: u16,
            _service: &str,
            alpn: &[&str],
        ) -> VlcResult<(Box<dyn VlcTls>, Option<String>)> {
            *self.recorded_connect.lock().unwrap() = Some((
                name.to_owned(),
                port,
                alpn.iter().map(|s| (*s).to_owned()).collect(),
            ));
            let mut tls = InMemoryTls::new();
            tls.alpn_proto = self.negotiated_alpn.clone();
            Ok((Box::new(tls), self.negotiated_alpn.clone()))
        }

        fn open_tcp(&mut self, name: &str, port: u16) -> VlcResult<Box<dyn VlcTls>> {
            *self.recorded_tcp.lock().unwrap() = Some((name.to_owned(), port));
            Ok(Box::new(CaptureTls {
                inner: InMemoryTls::with_rx(&self.proxy_response),
                captured_tx: Arc::clone(&self.captured_proxy_tx),
            }))
        }

        fn client_session_create(
            &mut self,
            _sock: Box<dyn VlcTls>,
            name: &str,
            _service: &str,
            alpn: &[&str],
        ) -> VlcResult<(Box<dyn VlcTls>, Option<String>)> {
            *self.recorded_connect.lock().unwrap() = Some((
                name.to_owned(),
                0,
                alpn.iter().map(|s| (*s).to_owned()).collect(),
            ));
            let mut tls = InMemoryTls::new();
            tls.alpn_proto = self.negotiated_alpn.clone();
            Ok((Box::new(tls), self.negotiated_alpn.clone()))
        }
    }

    #[test]
    fn blocked_ports_match_upstream_list() {
        assert!(BLOCKED_PORTS.windows(2).all(|w| w[0] < w[1]));

        assert!(!vlc_http_port_blocked(0));
        assert!(!vlc_http_port_blocked(80));
        assert!(!vlc_http_port_blocked(443));
        assert!(!vlc_http_port_blocked(8080));
        assert!(!vlc_http_port_blocked(65535));

        for &p in &[1u32, 22, 25, 110, 465, 587, 993, 995, 2049, 6000, 6665, 6669] {
            assert!(vlc_http_port_blocked(p), "expected port {p} to be blocked");
        }
        assert!(vlc_http_port_blocked(65536));
        assert!(vlc_http_port_blocked(u32::MAX));
    }

    #[test]
    fn https_connect_default_port_and_alpn() {
        let mut client = MockTlsClient::new(Some("h2"), b"");
        let mut two = true;
        let _tls = vlc_https_connect(&mut client, "media.example.org", 0, &mut two).unwrap();
        assert!(two);
        assert_eq!(
            *client.recorded_connect.lock().unwrap(),
            Some((
                "media.example.org".to_owned(),
                443,
                vec!["h2".to_owned(), "http/1.1".to_owned()],
            ))
        );

        let mut h1_client = MockTlsClient::new(Some("http/1.1"), b"");
        let mut two = true;
        let _tls = vlc_https_connect(&mut h1_client, "media.example.org", 8443, &mut two).unwrap();
        assert!(!two);

        let mut no_h2_client = MockTlsClient::new(Some("http/1.1"), b"");
        let mut two = false;
        let _tls = vlc_https_connect(&mut no_h2_client, "media.example.org", 443, &mut two).unwrap();
        assert!(!two);
        assert_eq!(
            *no_h2_client.recorded_connect.lock().unwrap(),
            Some((
                "media.example.org".to_owned(),
                443,
                vec!["http/1.1".to_owned()],
            ))
        );
    }

    #[test]
    fn https_connect_rejects_invalid_inputs() {
        let mut client = MockTlsClient::new(None, b"");
        let mut two = true;
        assert!(matches!(
            vlc_https_connect(&mut client, "", 443, &mut two),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlc_https_connect(&mut client, "example.org", 70_000, &mut two),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn https_connect_proxy_http_tunnel_succeeds() {
        let mut client = MockTlsClient::new(
            Some("h2"),
            b"HTTP/1.1 200 Connection Established\r\nProxy-Agent: test\r\n\r\n",
        );
        let mut log_ctx = VlcHttpLogCtx::new();
        let mut two = true;

        let _tls = vlc_https_connect_proxy(
            Some(&mut log_ctx),
            &mut client,
            "cdn.example.net",
            0,
            &mut two,
            "http://alice:s3cr3t@proxy.local:8080",
        )
        .unwrap();

        assert!(two);
        assert_eq!(
            *client.recorded_tcp.lock().unwrap(),
            Some(("proxy.local".to_owned(), 8080))
        );

        let sent = String::from_utf8(client.captured_proxy_tx.lock().unwrap().clone()).unwrap();
        assert!(sent.starts_with("CONNECT cdn.example.net:443 HTTP/1.1\r\n"));
        assert!(sent.contains("Host: cdn.example.net:443\r\n"));
        assert!(sent.contains("Proxy-Authorization: Basic YWxpY2U6czNjcjN0\r\n"));
        assert!(!log_ctx.entries.is_empty());
    }

    #[test]
    fn https_connect_proxy_rejects_non_2xx_and_bad_schemes() {
        let mut client = MockTlsClient::new(
            Some("http/1.1"),
            b"HTTP/1.1 407 Proxy Authentication Required\r\n\r\n",
        );
        let mut log_ctx = VlcHttpLogCtx::new();
        let mut two = true;

        let err = vlc_https_connect_proxy(
            Some(&mut log_ctx),
            &mut client,
            "cdn.example.net",
            443,
            &mut two,
            "http://proxy.local:3128",
        );
        assert!(matches!(err, Err(VlcError::Io(_))));
        assert!(log_ctx
            .entries
            .iter()
            .any(|(lvl, _)| *lvl == VlcHttpLogLevel::Error));

        let bad_scheme = vlc_https_connect_proxy(
            None,
            &mut client,
            "cdn.example.net",
            443,
            &mut two,
            "socks5://proxy.local:1080",
        );
        assert!(matches!(bad_scheme, Err(VlcError::Unsupported(_))));
    }
}
