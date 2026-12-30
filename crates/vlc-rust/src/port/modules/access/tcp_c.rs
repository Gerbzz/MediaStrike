//! Pure-Rust port of `videolan/vlc` `modules/access/tcp.c` (TCP input module).
//!
//! Upstream source: `modules/access/tcp.c` (~120 LOC)
//! Upstream copyright:
//! - Copyright (C) 2003-2004 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//!
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later) /
//! GNU General Public License (GPL-2.0-or-later), matching upstream `videolan/vlc`.

use std::io::{self, Read};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::time::Duration;

use crate::prelude::*;

/// Upstream VLC module metadata constants (`vlc_module_begin`).
pub const MODULE_NAME: &str = "tcp";
pub const MODULE_SHORTNAME: &str = "TCP";
pub const MODULE_DESCRIPTION: &str = "TCP input";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_CAPABILITY_SCORE: i32 = 0;
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_INPUT_ACCESS";
pub const MODULE_SHORTCUT: &str = "tcp";

/// Configuration variable name queried in `Control(STREAM_GET_PTS_DELAY)`.
pub const OPT_NETWORK_CACHING: &str = "network-caching";

/// Default `network-caching` delay in milliseconds when not overridden.
pub const DEFAULT_NETWORK_CACHING_MS: i64 = 1000;

/// Configuration options inherited by the TCP access module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TcpConfig {
    /// Network caching duration in milliseconds (`var_InheritInteger(..., "network-caching")`).
    pub network_caching_ms: i64,
    /// Optional TCP connection timeout.
    pub connect_timeout: Option<Duration>,
    /// Optional socket read timeout.
    pub read_timeout: Option<Duration>,
}

impl Default for TcpConfig {
    fn default() -> Self {
        Self {
            network_caching_ms: DEFAULT_NETWORK_CACHING_MS,
            connect_timeout: None,
            read_timeout: None,
        }
    }
}

/// Parsed TCP target URL matching the `vlc_UrlParse` fields checked in `tcp.c`.
///
/// Unlike protocols with a well-known default port, `tcp.c` requires both a
/// non-empty host (`url.psz_host != NULL`) and a non-zero port (`url.i_port != 0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TcpUrl {
    /// Parsed URL scheme (lowercased, e.g. `"tcp"`).
    pub scheme: String,
    /// Target hostname or IP address (without IPv6 brackets).
    pub host: String,
    /// Target TCP port (guaranteed non-zero).
    pub port: u16,
    /// Optional path portion if present in the input URL.
    pub path: Option<String>,
}

impl TcpUrl {
    /// Formats `host:port` suitable for socket connection and error diagnostics,
    /// bracketing IPv6 literals when needed.
    pub fn socket_addr_string(&self) -> String {
        if self.host.contains(':') {
            format!("[{}]:{}", self.host, self.port)
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }
}

/// Parses and validates a TCP input URL according to `Open()` in `tcp.c`:
/// - Must contain a non-empty scheme separator `"://"`.
/// - Must resolve a non-empty `host`.
/// - Must specify a non-zero TCP `port` (`url.i_port != 0`).
pub fn parse_tcp_url(raw_url: &str) -> VlcResult<TcpUrl> {
    let trimmed = raw_url.trim();
    let (raw_scheme, rest) = trimmed
        .split_once("://")
        .ok_or_else(|| VlcError::InvalidArg(format!("invalid location: {raw_url}")))?;

    let scheme = raw_scheme.to_ascii_lowercase();
    if scheme.is_empty() {
        return Err(VlcError::InvalidArg(format!("invalid location: {raw_url}")));
    }

    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let tail = &rest[authority_end..];

    // Strip optional userinfo (`user[:pass]@`).
    let host_port = match authority.rsplit_once('@') {
        Some((_, hp)) => hp,
        None => authority,
    };

    if host_port.is_empty() {
        return Err(VlcError::InvalidArg(format!("invalid location: {raw_url}")));
    }

    let (host, port) = parse_host_and_required_port(host_port, raw_url)?;

    let path = if tail.starts_with('/') {
        let path_end = tail.find(['?', '#']).unwrap_or(tail.len());
        Some(tail[..path_end].to_owned())
    } else {
        None
    };

    Ok(TcpUrl {
        scheme,
        host,
        port,
        path,
    })
}

fn parse_host_and_required_port(host_port: &str, raw_url: &str) -> VlcResult<(String, u16)> {
    let (host_str, port_str) = if let Some(after_bracket) = host_port.strip_prefix('[') {
        let (ipv6, remainder) = after_bracket
            .split_once(']')
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid location: {raw_url}")))?;
        let port_part = remainder
            .strip_prefix(':')
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid location: {raw_url}")))?;
        (ipv6, port_part)
    } else {
        let (h, p) = host_port
            .rsplit_once(':')
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid location: {raw_url}")))?;
        (h, p)
    };

    if host_str.is_empty() || port_str.is_empty() {
        return Err(VlcError::InvalidArg(format!("invalid location: {raw_url}")));
    }

    let port: u16 = port_str
        .parse()
        .map_err(|_| VlcError::InvalidArg(format!("invalid location: {raw_url}")))?;
    if port == 0 {
        return Err(VlcError::InvalidArg(format!("invalid location: {raw_url}")));
    }

    Ok((host_str.to_owned(), port))
}

/// Stream control queries handled by `Control()` in `tcp.c`.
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

/// Responses produced by `TcpAccess::control`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamControlResponse {
    Bool(bool),
    PtsDelay(VlcTick),
    Ack,
}

impl StreamControlResponse {
    /// Converts the control response into a `VlcValue`.
    pub fn into_vlc_value(self) -> VlcValue {
        match self {
            Self::Bool(b) => VlcValue::Bool(b),
            Self::PtsDelay(tick) => VlcValue::Int(tick),
            Self::Ack => VlcValue::Void,
        }
    }
}

/// Transport abstraction mirroring the `vlc_tls_t` socket operations used by `tcp.c`
/// (`vlc_tls_SocketOpenTCP`, `vlc_tls_Read`, `vlc_tls_SessionDelete`).
pub trait TcpTransport {
    /// Reads up to `buf.len()` bytes from the socket (`vlc_tls_Read(..., false)`).
    /// Returns `Ok(0)` at end-of-stream.
    fn read_bytes(&mut self, buf: &mut [u8]) -> io::Result<usize>;

    /// Closes and releases the transport session (`vlc_tls_SessionDelete`).
    fn close_session(&mut self) -> io::Result<()>;
}

/// Live TCP socket transport backed by `std::net::TcpStream`.
#[derive(Debug)]
pub struct StdTcpTransport {
    stream: TcpStream,
    closed: bool,
}

impl StdTcpTransport {
    /// Connects a TCP socket to `(host, port)` (`vlc_tls_SocketOpenTCP`).
    pub fn connect(
        host: &str,
        port: u16,
        connect_timeout: Option<Duration>,
        read_timeout: Option<Duration>,
    ) -> VlcResult<Self> {
        let stream = match connect_timeout {
            Some(dur) => {
                let addrs = (host, port)
                    .to_socket_addrs()
                    .map_err(|e| VlcError::Io(format!("cannot resolve {host}:{port}: {e}")))?;
                let mut last_err = None;
                let mut connected = None;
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
                    let detail = last_err
                        .map(|e| e.to_string())
                        .unwrap_or_else(|| "no resolved addresses".to_owned());
                    VlcError::Io(format!("cannot connect to {host}:{port}: {detail}"))
                })?
            }
            None => TcpStream::connect((host, port))
                .map_err(|e| VlcError::Io(format!("cannot connect to {host}:{port}: {e}")))?,
        };

        if let Some(dur) = read_timeout {
            stream
                .set_read_timeout(Some(dur))
                .map_err(|e| VlcError::Io(format!("cannot set read timeout: {e}")))?;
        }

        Ok(Self {
            stream,
            closed: false,
        })
    }
}

impl TcpTransport for StdTcpTransport {
    fn read_bytes(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.stream.read(buf)
    }

    fn close_session(&mut self) -> io::Result<()> {
        if !self.closed {
            self.closed = true;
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

/// Pure-Rust representation of the VLC TCP `stream_t` access module.
#[derive(Debug)]
pub struct TcpAccess<T: TcpTransport = StdTcpTransport> {
    url: TcpUrl,
    config: TcpConfig,
    transport: T,
    paused: bool,
    closed: bool,
}

impl TcpAccess<StdTcpTransport> {
    /// Opens a raw TCP input stream, mirroring `Open(vlc_object_t *)`.
    pub fn open(raw_url: &str, config: TcpConfig) -> VlcResult<Self> {
        let parsed = parse_tcp_url(raw_url)?;
        let transport = StdTcpTransport::connect(
            &parsed.host,
            parsed.port,
            config.connect_timeout,
            config.read_timeout,
        )?;
        Ok(Self::from_connected(parsed, config, transport))
    }
}

impl<T: TcpTransport> TcpAccess<T> {
    /// Opens a TCP access stream using a caller-supplied transport (useful for
    /// custom socket wrappers or deterministic unit tests), performing the exact
    /// URL validation from `Open()`.
    pub fn open_with_transport(
        raw_url: &str,
        config: TcpConfig,
        transport: T,
    ) -> VlcResult<Self> {
        let parsed = parse_tcp_url(raw_url)?;
        Ok(Self::from_connected(parsed, config, transport))
    }

    fn from_connected(url: TcpUrl, config: TcpConfig, transport: T) -> Self {
        Self {
            url,
            config,
            transport,
            paused: false,
            closed: false,
        }
    }

    /// Returns the parsed TCP URL.
    pub fn url(&self) -> &TcpUrl {
        &self.url
    }

    /// Returns the active module configuration.
    pub fn config(&self) -> &TcpConfig {
        &self.config
    }

    /// Returns whether the stream is currently marked paused.
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Returns whether `close` has been called.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Reads bytes from the TCP stream (`Read(stream_t *, void *, size_t)`).
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if self.closed {
            return Err(VlcError::Generic("tcp stream is closed".to_owned()));
        }
        self.transport
            .read_bytes(buf)
            .map_err(|e| VlcError::Io(format!("tcp read error: {e}")))
    }

    /// Reads up to `max_len` bytes into a `VlcFrame`, returning `Ok(None)` on EOF.
    pub fn read_frame(&mut self, max_len: usize) -> VlcResult<Option<VlcFrame>> {
        if max_len == 0 {
            if self.closed {
                return Err(VlcError::Generic("tcp stream is closed".to_owned()));
            }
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
                // `tcp.c`: /* Nothing to do */
                self.paused = paused;
                Ok(StreamControlResponse::Ack)
            }
            StreamControlQuery::Unsupported(code) => Err(VlcError::Generic(format!(
                "unsupported tcp stream control query: {code}"
            ))),
        }
    }

    /// Closes the TCP transport session (`Close(vlc_object_t *)`).
    pub fn close(&mut self) -> VlcResult<()> {
        if !self.closed {
            self.closed = true;
            self.transport
                .close_session()
                .map_err(|e| VlcError::Io(format!("tcp close error: {e}")))?;
        }
        Ok(())
    }

    /// Closes the stream if open and returns the underlying transport.
    pub fn into_inner(mut self) -> T {
        let _ = self.close();
        self.transport
    }
}

impl<T: TcpTransport> Read for TcpAccess<T> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.closed {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "tcp stream is closed",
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
        closed: bool,
        close_calls: usize,
    }

    impl MockTransport {
        fn new(bytes: &[u8]) -> Self {
            Self {
                rx: Cursor::new(bytes.to_vec()),
                closed: false,
                close_calls: 0,
            }
        }
    }

    impl TcpTransport for MockTransport {
        fn read_bytes(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.rx.read(buf)
        }

        fn close_session(&mut self) -> io::Result<()> {
            self.closed = true;
            self.close_calls += 1;
            Ok(())
        }
    }

    #[test]
    fn url_parsing_requires_host_and_nonzero_port() {
        let v4 = parse_tcp_url("tcp://192.0.2.10:8080").unwrap();
        assert_eq!(v4.scheme, "tcp");
        assert_eq!(v4.host, "192.0.2.10");
        assert_eq!(v4.port, 8080);
        assert_eq!(v4.path, None);
        assert_eq!(v4.socket_addr_string(), "192.0.2.10:8080");

        let v6 = parse_tcp_url("TCP://user:pass@[2001:db8::1]:9000/stream?x=1").unwrap();
        assert_eq!(v6.scheme, "tcp");
        assert_eq!(v6.host, "2001:db8::1");
        assert_eq!(v6.port, 9000);
        assert_eq!(v6.path.as_deref(), Some("/stream"));
        assert_eq!(v6.socket_addr_string(), "[2001:db8::1]:9000");

        // `tcp.c` rejects missing host, missing port, and port 0.
        assert!(parse_tcp_url("192.0.2.10:8080").is_err());
        assert!(parse_tcp_url("tcp://example.com").is_err());
        assert!(parse_tcp_url("tcp://example.com:0").is_err());
        assert!(parse_tcp_url("tcp://:8080").is_err());
        assert!(parse_tcp_url("tcp://[::1]").is_err());
        assert!(parse_tcp_url("tcp://[::1:8080").is_err());
        assert!(parse_tcp_url("tcp://example.com:99999").is_err());
    }

    #[test]
    fn open_read_and_read_frame_lifecycle() {
        let payload = b"TS\x47\x00\x01\x02\x03\x04";
        let transport = MockTransport::new(payload);
        let mut access = TcpAccess::open_with_transport(
            "tcp://127.0.0.1:4242",
            TcpConfig::default(),
            transport,
        )
        .unwrap();

        assert_eq!(access.url().port, 4242);
        assert!(!access.is_closed());

        let mut head = [0u8; 2];
        assert_eq!(access.read(&mut head).unwrap(), 2);
        assert_eq!(&head, b"TS");

        let frame = access.read_frame(16).unwrap().unwrap();
        assert_eq!(frame.data, &payload[2..]);

        // EOF returns 0 / None.
        assert_eq!(access.read(&mut head).unwrap(), 0);
        assert!(access.read_frame(16).unwrap().is_none());
    }

    #[test]
    fn control_queries_match_upstream_tcp_c() {
        let cfg = TcpConfig {
            network_caching_ms: 1750,
            connect_timeout: None,
            read_timeout: None,
        };
        let mut access = TcpAccess::open_with_transport(
            "tcp://stream.local:5000",
            cfg,
            MockTransport::new(b""),
        )
        .unwrap();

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

        let pts_delay = access.control(StreamControlQuery::GetPtsDelay).unwrap();
        assert_eq!(
            pts_delay,
            StreamControlResponse::PtsDelay(vlc_tick_from_ms(1750))
        );
        assert_eq!(pts_delay.into_vlc_value(), VlcValue::Int(1_750_000));

        assert_eq!(
            access.control(StreamControlQuery::SetPauseState(true)).unwrap(),
            StreamControlResponse::Ack
        );
        assert!(access.is_paused());

        assert!(matches!(
            access.control(StreamControlQuery::Unsupported(42)),
            Err(VlcError::Generic(_))
        ));
    }

    #[test]
    fn close_deletes_session_and_rejects_subsequent_reads() {
        let mut access = TcpAccess::open_with_transport(
            "tcp://stream.local:5000",
            TcpConfig::default(),
            MockTransport::new(b"abc"),
        )
        .unwrap();

        access.close().unwrap();
        access.close().unwrap();
        assert!(access.is_closed());

        assert!(matches!(
            access.read(&mut [0u8; 4]),
            Err(VlcError::Generic(_))
        ));
        assert!(access.read_frame(0).is_err());
        assert!(Read::read(&mut access, &mut [0u8; 4]).is_err());

        let inner = access.into_inner();
        assert!(inner.closed);
        assert_eq!(inner.close_calls, 1);
    }
}
