//! Pure-Rust port of `videolan/vlc` `modules/access/gopher.c` (Gopher input access module).
//!
//! Upstream source: `modules/access/gopher.c` (~172 LOC)
//! Upstream copyright:
//! - Copyright (C) 2003-2004 VLC authors and VideoLAN
//! - Copyright (C) 2019-2020 Vincenzo "KatolaZ" Nicosia
//!
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later) /
//! GNU General Public License (GPL-2.0-or-later), matching upstream `videolan/vlc`.

use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::time::Duration;

use crate::prelude::*;

/// Default TCP port for the Gopher protocol (RFC 1436).
pub const GOPHER_DEFAULT_PORT: u16 = 70;

/// Default `network-caching` delay in milliseconds when not overridden.
pub const DEFAULT_NETWORK_CACHING_MS: i64 = 1000;

/// Upstream VLC module metadata constants (`vlc_module_begin`).
pub const MODULE_NAME: &str = "gopher";
pub const MODULE_DESCRIPTION: &str = "Gopher input";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_CAPABILITY_SCORE: i32 = 0;
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_INPUT_ACCESS";
pub const MODULE_SHORTCUT: &str = "gopher";

/// Maximum path length (`<= 3` bytes, e.g. `""`, `"/"`, `"/1"`, `"/1/"`) that
/// causes `gopher.c` to request the root resource `"\r\n"` instead of stripping
/// the leading `'/'` and 1-byte Gopher item type.
pub const GOPHER_ROOT_PATH_MAX_LEN: usize = 3;

/// Configuration options inherited by the Gopher access module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GopherConfig {
    /// Network caching duration in milliseconds (`var_InheritInteger(..., "network-caching")`).
    pub network_caching_ms: i64,
    /// Optional TCP connection timeout.
    pub connect_timeout: Option<Duration>,
}

impl Default for GopherConfig {
    fn default() -> Self {
        Self {
            network_caching_ms: DEFAULT_NETWORK_CACHING_MS,
            connect_timeout: None,
        }
    }
}

/// Parsed Gopher target URL matching `vlc_UrlParse` fields used by `gopher.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GopherUrl {
    /// Parsed scheme (if present, lowercased).
    pub scheme: String,
    /// Target hostname (without IPv6 brackets).
    pub host: String,
    /// Target TCP port (`GOPHER_DEFAULT_PORT` when omitted or `0`).
    pub port: u16,
    /// Raw URL path starting with `'/'`, if present (excluding `?query` / `#fragment`).
    pub path: Option<String>,
}

impl GopherUrl {
    /// Formats `host:port` suitable for socket connection and diagnostics,
    /// bracketing IPv6 literals when needed.
    pub fn socket_addr_string(&self) -> String {
        if self.host.contains(':') {
            format!("[{}]:{}", self.host, self.port)
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }

    /// Builds the Gopher selector wire request (`b"\r\n"` or `b"<selector>\r\n"`).
    pub fn build_request(&self) -> Vec<u8> {
        build_gopher_request(self.path.as_deref())
    }
}

/// Parses a Gopher URL according to the validation rules in `gopher.c`:
/// - Must contain a scheme separator `"://"` and a non-empty host.
/// - If `port` is omitted or `0`, defaults to `GOPHER_DEFAULT_PORT` (`70`).
/// - Strips `?query` and `#fragment` when isolating `path`.
pub fn parse_gopher_url(raw_url: &str) -> VlcResult<GopherUrl> {
    let (raw_scheme, rest) = raw_url
        .split_once("://")
        .ok_or_else(|| VlcError::InvalidArg(format!("invalid location: {raw_url}")))?;

    let scheme = raw_scheme.to_ascii_lowercase();
    if scheme.is_empty() {
        return Err(VlcError::InvalidArg(format!("invalid location: {raw_url}")));
    }

    // Separate authority from path / query / fragment.
    let authority_end = rest
        .find(['/', '?', '#'])
        .unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let tail = &rest[authority_end..];

    // Drop optional userinfo (`user[:pass]@`).
    let host_port = match authority.rsplit_once('@') {
        Some((_, hp)) => hp,
        None => authority,
    };

    if host_port.is_empty() {
        return Err(VlcError::InvalidArg(format!("invalid location: {raw_url}")));
    }

    let (host, port) = parse_host_port(host_port, raw_url)?;

    let path = if tail.starts_with('/') {
        let path_end = tail.find(['?', '#']).unwrap_or(tail.len());
        Some(tail[..path_end].to_string())
    } else {
        None
    };

    Ok(GopherUrl {
        scheme,
        host,
        port,
        path,
    })
}

fn parse_host_port(host_port: &str, raw_url: &str) -> VlcResult<(String, u16)> {
    let (host_str, port_str) = if let Some(after_bracket) = host_port.strip_prefix('[') {
        let (ipv6, remainder) = after_bracket
            .split_once(']')
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid location: {raw_url}")))?;
        if remainder.is_empty() {
            (ipv6, None)
        } else if let Some(port_part) = remainder.strip_prefix(':') {
            (ipv6, Some(port_part))
        } else {
            return Err(VlcError::InvalidArg(format!("invalid location: {raw_url}")));
        }
    } else if let Some((h, p)) = host_port.split_once(':') {
        (h, Some(p))
    } else {
        (host_port, None)
    };

    if host_str.is_empty() {
        return Err(VlcError::InvalidArg(format!("invalid location: {raw_url}")));
    }

    let port = match port_str {
        None | Some("") => GOPHER_DEFAULT_PORT,
        Some(p) => {
            let parsed: u16 = p
                .parse()
                .map_err(|_| VlcError::InvalidArg(format!("invalid port in location: {raw_url}")))?;
            if parsed == 0 {
                GOPHER_DEFAULT_PORT
            } else {
                parsed
            }
        }
    };

    Ok((host_str.to_string(), port))
}

/// Constructs the exact Gopher protocol request bytes sent in `Open()`.
///
/// Matches `gopher.c`:
/// - If `path` is `None` or `path.len() <= 3` (e.g. `"/"`, `"/1"`, `"/1/"`),
///   requests the root resource `"\r\n"`.
/// - Otherwise strips the leading 2 bytes (`'/'` and the 1-byte resource type)
///   and appends `"\r\n"`.
pub fn build_gopher_request(path: Option<&str>) -> Vec<u8> {
    match path {
        None => b"\r\n".to_vec(),
        Some(p) => {
            let bytes = p.as_bytes();
            if bytes.len() <= GOPHER_ROOT_PATH_MAX_LEN {
                b"\r\n".to_vec()
            } else {
                let selector = &bytes[2..];
                let mut req = Vec::with_capacity(selector.len() + 2);
                req.extend_from_slice(selector);
                req.extend_from_slice(b"\r\n");
                req
            }
        }
    }
}

/// Stream control queries handled by `Control()` in `gopher.c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamControlQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetPtsDelay,
    SetPauseState(bool),
    Unsupported(i32),
}

/// Responses produced by `GopherAccess::control`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamControlResponse {
    Bool(bool),
    PtsDelay(VlcTick),
    Ack,
}

impl StreamControlResponse {
    /// Converts the control response to `VlcValue` when applicable.
    pub fn into_vlc_value(self) -> VlcValue {
        match self {
            Self::Bool(b) => VlcValue::Bool(b),
            Self::PtsDelay(t) => VlcValue::Int(t),
            Self::Ack => VlcValue::Void,
        }
    }
}

/// Transport abstraction mirroring the `vlc_tls_t` socket operations used in `gopher.c`
/// (`vlc_tls_SocketOpenTCP`, `vlc_tls_Write`, `vlc_tls_Read`, `vlc_tls_SessionDelete`).
pub trait GopherTransport {
    /// Reads up to `buf.len()` bytes from the stream (`vlc_tls_Read(..., false)`).
    fn read_bytes(&mut self, buf: &mut [u8]) -> io::Result<usize>;

    /// Writes the full `data` slice to the stream (`vlc_tls_Write`).
    fn write_all_bytes(&mut self, data: &[u8]) -> io::Result<()>;

    /// Closes / deletes the transport session (`vlc_tls_SessionDelete`).
    fn close_session(&mut self) -> io::Result<()>;
}

/// Live TCP transport backed by `std::net::TcpStream`.
#[derive(Debug)]
pub struct TcpGopherTransport {
    stream: TcpStream,
    closed: bool,
}

impl TcpGopherTransport {
    /// Opens a TCP socket to `(host, port)` (`vlc_tls_SocketOpenTCP`).
    pub fn connect(host: &str, port: u16, timeout: Option<Duration>) -> VlcResult<Self> {
        let stream = match timeout {
            Some(dur) => {
                let mut last_err = None;
                let mut connected = None;
                let addrs = (host, port)
                    .to_socket_addrs()
                    .map_err(|e| VlcError::Io(format!("cannot resolve {host}:{port}: {e}")))?;
                for addr in addrs {
                    match TcpStream::connect_timeout(&addr, dur) {
                        Ok(s) => {
                            connected = Some(s);
                            break;
                        }
                        Err(e) => last_err = Some(e),
                    }
                }
                connected.ok_or_else(|| {
                    let msg = last_err
                        .map(|e| e.to_string())
                        .unwrap_or_else(|| "no resolved addresses".to_string());
                    VlcError::Io(format!("cannot connect to {host}:{port}: {msg}"))
                })?
            }
            None => TcpStream::connect((host, port))
                .map_err(|e| VlcError::Io(format!("cannot connect to {host}:{port}: {e}")))?,
        };

        Ok(Self {
            stream,
            closed: false,
        })
    }
}

impl GopherTransport for TcpGopherTransport {
    fn read_bytes(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.stream.read(buf)
    }

    fn write_all_bytes(&mut self, data: &[u8]) -> io::Result<()> {
        self.stream.write_all(data)
    }

    fn close_session(&mut self) -> io::Result<()> {
        if !self.closed {
            self.closed = true;
            // Ignore NotConnected if peer already closed.
            match self.stream.shutdown(Shutdown::Both) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == io::ErrorKind::NotConnected => Ok(()),
                Err(e) => Err(e),
            }
        } else {
            Ok(())
        }
    }
}

/// Pure-Rust representation of the VLC Gopher `stream_t` access instance.
#[derive(Debug)]
pub struct GopherAccess<T: GopherTransport = TcpGopherTransport> {
    url: GopherUrl,
    config: GopherConfig,
    transport: T,
    paused: bool,
    closed: bool,
    sent_request: Vec<u8>,
}

impl GopherAccess<TcpGopherTransport> {
    /// Opens a Gopher access stream over TCP, mirroring `Open(vlc_object_t *)`.
    pub fn open(raw_url: &str, config: GopherConfig) -> VlcResult<Self> {
        let parsed = parse_gopher_url(raw_url)?;
        let transport =
            TcpGopherTransport::connect(&parsed.host, parsed.port, config.connect_timeout)?;
        Self::open_connected(parsed, config, transport)
    }
}

impl<T: GopherTransport> GopherAccess<T> {
    /// Opens a Gopher access stream with a caller-provided transport (useful for
    /// custom sockets or deterministic unit tests), performing the exact `Open()`
    /// URL validation and request write handshake.
    pub fn open_with_transport(
        raw_url: &str,
        config: GopherConfig,
        transport: T,
    ) -> VlcResult<Self> {
        let parsed = parse_gopher_url(raw_url)?;
        Self::open_connected(parsed, config, transport)
    }

    fn open_connected(
        url: GopherUrl,
        config: GopherConfig,
        mut transport: T,
    ) -> VlcResult<Self> {
        let request = url.build_request();
        if let Err(err) = transport.write_all_bytes(&request) {
            let _ = transport.close_session();
            return Err(VlcError::Io(format!(
                "failed sending gopher request to {}: {err}",
                url.socket_addr_string()
            )));
        }

        Ok(Self {
            url,
            config,
            transport,
            paused: false,
            closed: false,
            sent_request: request,
        })
    }

    /// Returns the parsed Gopher URL.
    pub fn url(&self) -> &GopherUrl {
        &self.url
    }

    /// Returns the exact selector request bytes transmitted during `open`.
    pub fn sent_request(&self) -> &[u8] {
        &self.sent_request
    }

    /// Returns whether the stream is currently marked paused.
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Returns whether `close` has been called.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Reads bytes from the Gopher stream (`Read(stream_t *, void *, size_t)`).
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if self.closed {
            return Err(VlcError::Generic("gopher stream is closed".to_string()));
        }
        self.transport
            .read_bytes(buf)
            .map_err(|e| VlcError::Io(format!("gopher read error: {e}")))
    }

    /// Reads up to `max_len` bytes into a `VlcFrame`, returning `Ok(None)` at EOF.
    pub fn read_frame(&mut self, max_len: usize) -> VlcResult<Option<VlcFrame>> {
        if max_len == 0 {
            return Ok(Some(VlcFrame::new(Vec::new())));
        }
        let mut buf = vec![0u8; max_len];
        let n = self.read(&mut buf)?;
        if n == 0 {
            return Ok(None);
        }
        buf.truncate(n);
        Ok(Some(VlcFrame::new(buf)))
    }

    /// Handles stream control queries (`Control(stream_t *, int, va_list)`).
    pub fn control(&mut self, query: StreamControlQuery) -> VlcResult<StreamControlResponse> {
        match query {
            StreamControlQuery::CanSeek | StreamControlQuery::CanFastSeek => {
                Ok(StreamControlResponse::Bool(false))
            }
            StreamControlQuery::CanPause | StreamControlQuery::CanControlPace => {
                Ok(StreamControlResponse::Bool(true))
            }
            StreamControlQuery::GetPtsDelay => {
                Ok(StreamControlResponse::PtsDelay(vlc_tick_from_ms(
                    self.config.network_caching_ms,
                )))
            }
            StreamControlQuery::SetPauseState(paused) => {
                // `gopher.c`: /* Nothing to do */
                self.paused = paused;
                Ok(StreamControlResponse::Ack)
            }
            StreamControlQuery::Unsupported(code) => Err(VlcError::Generic(format!(
                "unsupported gopher stream control query: {code}"
            ))),
        }
    }

    /// Closes the Gopher transport session (`Close(vlc_object_t *)`).
    pub fn close(&mut self) -> VlcResult<()> {
        if !self.closed {
            self.closed = true;
            self.transport
                .close_session()
                .map_err(|e| VlcError::Io(format!("gopher close error: {e}")))?;
        }
        Ok(())
    }

    /// Releases the inner transport after closing if not already closed.
    pub fn into_inner(mut self) -> T {
        let _ = self.close();
        self.transport
    }
}

impl<T: GopherTransport> Read for GopherAccess<T> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.closed {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "gopher stream is closed",
            ));
        }
        self.transport.read_bytes(buf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[derive(Debug)]
    struct MockTransport {
        rx: Cursor<Vec<u8>>,
        tx: Vec<u8>,
        fail_write: bool,
        closed: bool,
    }

    impl MockTransport {
        fn new(response: &[u8]) -> Self {
            Self {
                rx: Cursor::new(response.to_vec()),
                tx: Vec::new(),
                fail_write: false,
                closed: false,
            }
        }
    }

    impl GopherTransport for MockTransport {
        fn read_bytes(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.rx.read(buf)
        }

        fn write_all_bytes(&mut self, data: &[u8]) -> io::Result<()> {
            if self.fail_write {
                return Err(io::Error::new(io::ErrorKind::BrokenPipe, "mock write failure"));
            }
            self.tx.extend_from_slice(data);
            Ok(())
        }

        fn close_session(&mut self) -> io::Result<()> {
            self.closed = true;
            Ok(())
        }
    }

    #[test]
    fn url_parsing_and_default_port() {
        let root = parse_gopher_url("gopher://gopher.floodgap.com").unwrap();
        assert_eq!(root.scheme, "gopher");
        assert_eq!(root.host, "gopher.floodgap.com");
        assert_eq!(root.port, 70);
        assert_eq!(root.path, None);
        assert_eq!(root.build_request(), b"\r\n");

        let zero_port = parse_gopher_url("GOPHER://[::1]:0/1/world?ignored#frag").unwrap();
        assert_eq!(zero_port.host, "::1");
        assert_eq!(zero_port.port, 70);
        assert_eq!(zero_port.path.as_deref(), Some("/1/world"));
        assert_eq!(zero_port.socket_addr_string(), "[::1]:70");

        let custom = parse_gopher_url("gopher://user@example.org:7070/0/readme.txt").unwrap();
        assert_eq!(custom.host, "example.org");
        assert_eq!(custom.port, 7070);
        assert_eq!(custom.path.as_deref(), Some("/0/readme.txt"));

        assert!(parse_gopher_url("invalid-no-scheme").is_err());
        assert!(parse_gopher_url("gopher:///1/missing-host").is_err());
    }

    #[test]
    fn selector_request_strips_resource_type_matching_c() {
        // <= 3 bytes -> root resource "\r\n"
        assert_eq!(build_gopher_request(None), b"\r\n");
        assert_eq!(build_gopher_request(Some("")), b"\r\n");
        assert_eq!(build_gopher_request(Some("/")), b"\r\n");
        assert_eq!(build_gopher_request(Some("/1")), b"\r\n");
        assert_eq!(build_gopher_request(Some("/1/")), b"\r\n");

        // > 3 bytes -> strips leading '/' + 1-byte resource type (url.psz_path + 2)
        assert_eq!(build_gopher_request(Some("/1/a")), b"/a\r\n");
        assert_eq!(build_gopher_request(Some("/0/docs/test.txt")), b"/docs/test.txt\r\n");
        assert_eq!(build_gopher_request(Some("/9bin")), b"bin\r\n");
    }

    #[test]
    fn open_read_control_and_close_lifecycle() {
        let payload = b"1About Floodgap\t/gopher/relevance\tgopher.floodgap.com\t70\r\n.\r\n";
        let transport = MockTransport::new(payload);
        let cfg = GopherConfig {
            network_caching_ms: 1500,
            connect_timeout: None,
        };

        let mut access =
            GopherAccess::open_with_transport("gopher://gopher.floodgap.com/1/v2", cfg, transport)
                .unwrap();

        assert_eq!(access.sent_request(), b"/v2\r\n");

        assert_eq!(
            access.control(StreamControlQuery::CanSeek).unwrap(),
            StreamControlResponse::Bool(false)
        );
        assert_eq!(
            access.control(StreamControlQuery::CanFastSeek).unwrap(),
            StreamControlResponse::Bool(false)
        );
        assert_eq!(
            access.control(StreamControlQuery::CanPause).unwrap(),
            StreamControlResponse::Bool(true)
        );
        assert_eq!(
            access.control(StreamControlQuery::CanControlPace).unwrap(),
            StreamControlResponse::Bool(true)
        );
        assert_eq!(
            access.control(StreamControlQuery::GetPtsDelay).unwrap(),
            StreamControlResponse::PtsDelay(vlc_tick_from_ms(1500))
        );
        assert_eq!(
            access.control(StreamControlQuery::SetPauseState(true)).unwrap(),
            StreamControlResponse::Ack
        );
        assert!(access.is_paused());
        assert!(access.control(StreamControlQuery::Unsupported(999)).is_err());

        let frame = access.read_frame(128).unwrap().unwrap();
        assert_eq!(frame.data, payload);
        assert!(access.read_frame(128).unwrap().is_none());

        access.close().unwrap();
        assert!(access.is_closed());
        assert!(access.read(&mut [0u8; 8]).is_err());

        let inner = access.into_inner();
        assert!(inner.closed);
        assert_eq!(inner.tx, b"/v2\r\n");
    }

    #[test]
    fn open_cleans_up_session_on_write_failure() {
        let mut transport = MockTransport::new(b"");
        transport.fail_write = true;

        let err = GopherAccess::open_with_transport(
            "gopher://example.com/0/file.txt",
            GopherConfig::default(),
            transport,
        )
        .unwrap_err();

        assert!(matches!(err, VlcError::Io(_)));
    }
}
