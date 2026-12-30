//! Pure-Rust port of `videolan/vlc` `modules/access/udp.c` (raw UDP input module).
//!
//! Upstream provenance: `modules/access/udp.c`
//! Copyright (C) 2001-2005 VLC authors and VideoLAN
//! Copyright (C) 2007 Remi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`), matching the upstream `videolan/vlc` source file.

use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::Duration;

use crate::prelude::*;

/// Buffer can hold max theoretical IPv4 UDP datagram content minus anticipated MTU.
/// IPv6 headers are larger than IPv4; IPv6 jumbograms are ignored.
pub const MRU: usize = 65_507;

/// Default local UDP bind port when omitted from the location string.
pub const DEFAULT_BIND_PORT: i32 = 1234;

/// Default remote server UDP port when omitted from the location string.
pub const DEFAULT_SERVER_PORT: i32 = 0;

/// Default `udp-timeout` value in seconds (`-1` = infinite / blocking wait).
pub const DEFAULT_UDP_TIMEOUT_SEC: i32 = -1;

/// Default `network-caching` value in milliseconds.
pub const DEFAULT_NETWORK_CACHING_MS: i64 = 1_000;

/// Upstream VLC module metadata constants (`vlc_module_begin()`).
pub const MODULE_SHORTNAME: &str = "UDP";
pub const MODULE_DESCRIPTION: &str = "UDP input";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUTS: &[&str] = &["udp", "udpstream", "udp4", "udp6"];
pub const OPTION_UDP_TIMEOUT: &str = "udp-timeout";
pub const OPTION_UDP_BUFFER_OBSOLETE: &str = "udp-buffer";
pub const OPTION_NETWORK_CACHING: &str = "network-caching";

/// Parsed `[serveraddr[:serverport]][@[bindaddr]:[bindport]]` endpoint specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UdpLocation {
    pub server_addr: String,
    pub server_port: i32,
    pub bind_addr: String,
    pub bind_port: i32,
}

impl Default for UdpLocation {
    fn default() -> Self {
        Self {
            server_addr: String::new(),
            server_port: DEFAULT_SERVER_PORT,
            bind_addr: String::new(),
            bind_port: DEFAULT_BIND_PORT,
        }
    }
}

/// Configuration for opening a [`UdpAccess`] stream (`Open()`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UdpOpenConfig {
    pub location: String,
    pub preparsing: bool,
    pub udp_timeout_sec: i32,
    pub network_caching_ms: i64,
}

impl Default for UdpOpenConfig {
    fn default() -> Self {
        Self {
            location: String::new(),
            preparsing: false,
            udp_timeout_sec: DEFAULT_UDP_TIMEOUT_SEC,
            network_caching_ms: DEFAULT_NETWORK_CACHING_MS,
        }
    }
}

/// Stream control queries handled by `Control()` in `modules/access/udp.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum StreamQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetPtsDelay,
    Other(i32),
}

/// Typed reply returned by [`UdpAccess::control`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlValue {
    Bool(bool),
    Tick(VlcTick),
}

/// C-compatible `atoi` helper used by the location port parser.
pub fn c_atoi(s: &str) -> i32 {
    let trimmed = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let mut chars = trimmed.chars().peekable();
    let negative = match chars.peek().copied() {
        Some('-') => {
            chars.next();
            true
        }
        Some('+') => {
            chars.next();
            false
        }
        _ => false,
    };

    let mut acc: i64 = 0;
    let mut any_digit = false;
    for ch in chars {
        let Some(digit) = ch.to_digit(10) else {
            break;
        };
        any_digit = true;
        acc = acc.saturating_mul(10).saturating_add(i64::from(digit));
    }

    if !any_digit {
        return 0;
    }

    if negative {
        (-acc).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
    } else {
        acc.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
    }
}

/// Strips optional `[...]` brackets from an IPv6 address literal.
pub fn strip_ipv6_brackets(addr: &str) -> &str {
    if addr.starts_with('[') && addr.ends_with(']') && addr.len() >= 2 {
        &addr[1..addr.len() - 1]
    } else {
        addr
    }
}

/// Splits an address segment of the form `addr[:port]` respecting `[ipv6]` brackets.
fn split_addr_and_port(segment: &str, default_port: i32) -> (&str, i32) {
    let search_from = if segment.starts_with('[') {
        match segment.find(']') {
            Some(idx) => idx,
            None => return (segment, default_port),
        }
    } else {
        0
    };

    if let Some(rel_colon) = segment[search_from..].find(':') {
        let colon_idx = search_from + rel_colon;
        let addr = &segment[..colon_idx];
        let port = c_atoi(&segment[colon_idx + 1..]);
        (addr, port)
    } else {
        (segment, default_port)
    }
}

/// Parses `[serveraddr[:serverport]][@[bindaddr]:[bindport]]` identically to `Open()`.
pub fn parse_udp_location(location: &str) -> UdpLocation {
    let (server_part, bind_part) = match location.find('@') {
        Some(at_idx) => (&location[..at_idx], Some(&location[at_idx + 1..])),
        None => (location, None),
    };

    let (bind_addr, bind_port) = match bind_part {
        Some(part) => split_addr_and_port(part, DEFAULT_BIND_PORT),
        None => ("", DEFAULT_BIND_PORT),
    };

    let (server_addr, server_port) = split_addr_and_port(server_part, DEFAULT_SERVER_PORT);

    UdpLocation {
        server_addr: server_addr.to_string(),
        server_port,
        bind_addr: bind_addr.to_string(),
        bind_port,
    }
}

/// Abstraction over a UDP datagram socket for poll + receive + close.
pub trait DatagramTransport {
    /// Polls up to `timeout_ms` (`< 0` = infinite, `0` = non-blocking, `> 0` = ms)
    /// and receives the next datagram into `buf`.
    ///
    /// Returns:
    /// - `Ok(Some(n))` when a datagram of `n` bytes was read.
    /// - `Ok(None)` when the poll/read timed out (`receive time-out`).
    /// - `Err(e)` on I/O or socket failure.
    fn poll_and_recv(&mut self, buf: &mut [u8], timeout_ms: i32) -> VlcResult<Option<usize>>;

    /// Closes the underlying socket resources.
    fn close(&mut self) {}
}

/// Standard library `std::net::UdpSocket` transport backing [`UdpAccess`].
#[derive(Debug)]
pub struct StdUdpTransport {
    socket: UdpSocket,
    last_timeout_ms: Option<i32>,
}

impl StdUdpTransport {
    /// Wraps an already-bound `std::net::UdpSocket`.
    pub fn from_socket(socket: UdpSocket) -> Self {
        Self {
            socket,
            last_timeout_ms: None,
        }
    }

    /// Returns a reference to the underlying `UdpSocket`.
    pub fn socket(&self) -> &UdpSocket {
        &self.socket
    }

    /// Returns the local bound socket address.
    pub fn local_addr(&self) -> VlcResult<SocketAddr> {
        self.socket
            .local_addr()
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    /// Opens and configures a UDP socket equivalent to `net_OpenDgram(..., IPPROTO_UDP)`.
    pub fn open(
        bind_addr: &str,
        bind_port: i32,
        server_addr: &str,
        server_port: i32,
        timeout_ms: i32,
    ) -> VlcResult<Self> {
        let bind_port_u16 = u16::try_from(bind_port).map_err(|_| {
            VlcError::InvalidArg(format!("invalid UDP bind port: {bind_port}"))
        })?;
        let server_port_u16 = u16::try_from(server_port).map_err(|_| {
            VlcError::InvalidArg(format!("invalid UDP server port: {server_port}"))
        })?;

        let server_host = strip_ipv6_brackets(server_addr);
        let resolved_server = if server_host.is_empty() {
            None
        } else {
            let addr = (server_host, server_port_u16)
                .to_socket_addrs()
                .map_err(|e| VlcError::Io(format!("cannot resolve server '{server_addr}': {e}")))?
                .next()
                .ok_or_else(|| {
                    VlcError::NotFound(format!("no socket address found for '{server_addr}'"))
                })?;
            Some(addr)
        };

        let bind_host = strip_ipv6_brackets(bind_addr);
        let bind_sock = if bind_host.is_empty() {
            match resolved_server {
                Some(SocketAddr::V6(_)) => SocketAddr::from(([0u16; 8], bind_port_u16)),
                _ => SocketAddr::from((Ipv4Addr::UNSPECIFIED, bind_port_u16)),
            }
        } else {
            (bind_host, bind_port_u16)
                .to_socket_addrs()
                .map_err(|e| VlcError::Io(format!("cannot resolve bind '{bind_addr}': {e}")))?
                .next()
                .ok_or_else(|| {
                    VlcError::NotFound(format!("no bind socket address found for '{bind_addr}'"))
                })?
        };

        let socket = UdpSocket::bind(bind_sock)
            .map_err(|e| VlcError::Io(format!("cannot bind UDP socket {bind_sock}: {e}")))?;

        if let Some(server_sock) = resolved_server {
            match server_sock.ip() {
                IpAddr::V4(v4) if v4.is_multicast() => {
                    let iface = match bind_sock.ip() {
                        IpAddr::V4(b4) => b4,
                        IpAddr::V6(_) => Ipv4Addr::UNSPECIFIED,
                    };
                    socket
                        .join_multicast_v4(&v4, &iface)
                        .map_err(|e| VlcError::Io(format!("join_multicast_v4 failed: {e}")))?;
                }
                IpAddr::V6(v6) if v6.is_multicast() => {
                    socket
                        .join_multicast_v6(&v6, 0)
                        .map_err(|e| VlcError::Io(format!("join_multicast_v6 failed: {e}")))?;
                }
                _ if server_port_u16 > 0 => {
                    socket
                        .connect(server_sock)
                        .map_err(|e| VlcError::Io(format!("UDP connect failed: {e}")))?;
                }
                _ => {}
            }
        }

        let mut transport = Self::from_socket(socket);
        transport.apply_timeout(timeout_ms)?;
        Ok(transport)
    }

    fn apply_timeout(&mut self, timeout_ms: i32) -> VlcResult<()> {
        if self.last_timeout_ms == Some(timeout_ms) {
            return Ok(());
        }
        if timeout_ms == 0 {
            self.socket
                .set_nonblocking(true)
                .map_err(|e| VlcError::Io(e.to_string()))?;
            self.socket
                .set_read_timeout(None)
                .map_err(|e| VlcError::Io(e.to_string()))?;
        } else {
            self.socket
                .set_nonblocking(false)
                .map_err(|e| VlcError::Io(e.to_string()))?;
            let duration = if timeout_ms > 0 {
                Some(Duration::from_millis(timeout_ms as u64))
            } else {
                None
            };
            self.socket
                .set_read_timeout(duration)
                .map_err(|e| VlcError::Io(e.to_string()))?;
        }
        self.last_timeout_ms = Some(timeout_ms);
        Ok(())
    }
}

impl DatagramTransport for StdUdpTransport {
    fn poll_and_recv(&mut self, buf: &mut [u8], timeout_ms: i32) -> VlcResult<Option<usize>> {
        self.apply_timeout(timeout_ms)?;
        match self.socket.recv(buf) {
            Ok(n) => Ok(Some(n)),
            Err(e)
                if e.kind() == ErrorKind::TimedOut || e.kind() == ErrorKind::WouldBlock =>
            {
                Ok(None)
            }
            Err(e) => Err(VlcError::Io(e.to_string())),
        }
    }
}

/// Pure-Rust representation of `access_sys_t` + `stream_t` state for `modules/access/udp.c`.
#[derive(Debug)]
pub struct UdpAccess<T: DatagramTransport = StdUdpTransport> {
    transport: T,
    timeout_ms: i32,
    length: usize,
    offset: usize,
    buf: Vec<u8>,
    location: UdpLocation,
    network_caching_ms: i64,
    closed: bool,
}

impl UdpAccess<StdUdpTransport> {
    /// Opens a live UDP input stream from [`UdpOpenConfig`] (`Open()`).
    pub fn open(config: UdpOpenConfig) -> VlcResult<Self> {
        if config.preparsing {
            return Err(VlcError::Generic(
                "cannot open UDP access during preparsing".into(),
            ));
        }

        let location = parse_udp_location(&config.location);
        let timeout_ms = normalize_timeout_ms(config.udp_timeout_sec);

        let transport = StdUdpTransport::open(
            &location.bind_addr,
            location.bind_port,
            &location.server_addr,
            location.server_port,
            timeout_ms,
        )?;

        Ok(Self::with_transport(
            transport,
            location,
            timeout_ms,
            config.network_caching_ms,
        ))
    }
}

impl<T: DatagramTransport> UdpAccess<T> {
    /// Constructs a [`UdpAccess`] instance with a custom [`DatagramTransport`].
    pub fn with_transport(
        transport: T,
        location: UdpLocation,
        timeout_ms: i32,
        network_caching_ms: i64,
    ) -> Self {
        Self {
            transport,
            timeout_ms,
            length: 0,
            offset: 0,
            buf: vec![0u8; MRU],
            location,
            network_caching_ms,
            closed: false,
        }
    }

    /// Returns the configured poll timeout in milliseconds (`< 0` = infinite).
    pub fn timeout_ms(&self) -> i32 {
        self.timeout_ms
    }

    /// Returns the number of unread buffered bytes remaining from an oversized datagram.
    pub fn buffered_len(&self) -> usize {
        self.length
    }

    /// Returns the parsed UDP location descriptor.
    pub fn location(&self) -> &UdpLocation {
        &self.location
    }

    /// Returns whether [`UdpAccess::close`] has been called.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Returns a shared reference to the underlying transport.
    pub fn transport(&self) -> &T {
        &self.transport
    }

    /// Handles stream control queries (`Control()` in `modules/access/udp.c`).
    pub fn control(&self, query: StreamQuery) -> VlcResult<StreamControlValue> {
        match query {
            StreamQuery::CanSeek
            | StreamQuery::CanFastSeek
            | StreamQuery::CanPause
            | StreamQuery::CanControlPace => Ok(StreamControlValue::Bool(false)),
            StreamQuery::GetPtsDelay => {
                Ok(StreamControlValue::Tick(vlc_tick_from_ms(self.network_caching_ms)))
            }
            StreamQuery::Other(code) => Err(VlcError::Generic(format!(
                "unsupported UDP stream control query: {code}"
            ))),
        }
    }

    /// Reads up to `out.len()` bytes (`Read()` in `modules/access/udp.c`).
    ///
    /// Preserves upstream scatter-gather semantics:
    /// 1. Drains any leftover buffered bytes from a previous datagram larger than `out.len()`.
    /// 2. Otherwise polls and receives the next datagram.
    ///    - Timeout returns `Ok(0)` (`receive time-out`).
    ///    - Empty 0-byte UDP payload returns `Err(VlcError::Io(_))` (does *not* mean EOF).
    ///    - Oversized datagram stores the tail in `self.buf` for subsequent `read` calls.
    pub fn read(&mut self, out: &mut [u8]) -> VlcResult<usize> {
        if self.closed {
            return Err(VlcError::Generic("UDP access is closed".into()));
        }

        if self.length > 0 {
            let to_copy = out.len().min(self.length);
            out[..to_copy].copy_from_slice(&self.buf[self.offset..self.offset + to_copy]);
            self.offset += to_copy;
            self.length -= to_copy;
            return Ok(to_copy);
        }

        if out.len() >= MRU {
            return match self.transport.poll_and_recv(out, self.timeout_ms)? {
                None => Ok(0),
                Some(0) => Err(VlcError::Io("empty UDP datagram payload".into())),
                Some(val) => Ok(val),
            };
        }

        match self.transport.poll_and_recv(&mut self.buf[..MRU], self.timeout_ms)? {
            None => Ok(0),
            Some(0) => Err(VlcError::Io("empty UDP datagram payload".into())),
            Some(val) => {
                let first = val.min(out.len());
                out[..first].copy_from_slice(&self.buf[..first]);
                if val > first {
                    self.offset = first;
                    self.length = val - first;
                } else {
                    self.offset = 0;
                    self.length = 0;
                }
                Ok(first)
            }
        }
    }

    /// Closes the UDP socket (`Close()` in `modules/access/udp.c`).
    pub fn close(&mut self) {
        if !self.closed {
            self.transport.close();
            self.closed = true;
            self.offset = 0;
            self.length = 0;
        }
    }
}

impl<T: DatagramTransport> Drop for UdpAccess<T> {
    fn drop(&mut self) {
        self.close();
    }
}

/// Converts `udp-timeout` seconds into milliseconds (`> 0` scaled by `1000`).
pub const fn normalize_timeout_ms(udp_timeout_sec: i32) -> i32 {
    if udp_timeout_sec > 0 {
        udp_timeout_sec.saturating_mul(1_000)
    } else {
        udp_timeout_sec
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MockTransport {
        events: VecDeque<VlcResult<Option<Vec<u8>>>>,
        closed: bool,
    }

    impl MockTransport {
        fn new(events: Vec<VlcResult<Option<Vec<u8>>>>) -> Self {
            Self {
                events: VecDeque::from(events),
                closed: false,
            }
        }
    }

    impl DatagramTransport for MockTransport {
        fn poll_and_recv(&mut self, buf: &mut [u8], _timeout_ms: i32) -> VlcResult<Option<usize>> {
            match self.events.pop_front() {
                Some(Ok(Some(pkt))) => {
                    let n = pkt.len().min(buf.len());
                    buf[..n].copy_from_slice(&pkt[..n]);
                    Ok(Some(n))
                }
                Some(Ok(None)) => Ok(None),
                Some(Err(e)) => Err(e),
                None => Ok(None),
            }
        }

        fn close(&mut self) {
            self.closed = true;
        }
    }

    #[test]
    fn test_constants_and_metadata() {
        assert_eq!(MRU, 65_507);
        assert_eq!(DEFAULT_BIND_PORT, 1234);
        assert_eq!(DEFAULT_SERVER_PORT, 0);
        assert_eq!(DEFAULT_UDP_TIMEOUT_SEC, -1);
        assert_eq!(MODULE_SHORTNAME, "UDP");
        assert_eq!(MODULE_CAPABILITY, "access");
        assert_eq!(MODULE_SHORTCUTS, &["udp", "udpstream", "udp4", "udp6"]);
    }

    #[test]
    fn test_parse_udp_location_variants() {
        assert_eq!(
            parse_udp_location(""),
            UdpLocation {
                server_addr: String::new(),
                server_port: 0,
                bind_addr: String::new(),
                bind_port: 1234,
            }
        );

        assert_eq!(
            parse_udp_location("@:5004"),
            UdpLocation {
                server_addr: String::new(),
                server_port: 0,
                bind_addr: String::new(),
                bind_port: 5004,
            }
        );

        assert_eq!(
            parse_udp_location("239.255.1.1:5004@192.168.1.20:4000"),
            UdpLocation {
                server_addr: "239.255.1.1".into(),
                server_port: 5004,
                bind_addr: "192.168.1.20".into(),
                bind_port: 4000,
            }
        );

        assert_eq!(
            parse_udp_location("[ff02::1]:5004@[::]:1235"),
            UdpLocation {
                server_addr: "[ff02::1]".into(),
                server_port: 5004,
                bind_addr: "[::]".into(),
                bind_port: 1235,
            }
        );

        assert_eq!(
            parse_udp_location("[ff02::1]"),
            UdpLocation {
                server_addr: "[ff02::1]".into(),
                server_port: 0,
                bind_addr: String::new(),
                bind_port: 1234,
            }
        );

        assert_eq!(c_atoi("  42abc"), 42);
        assert_eq!(c_atoi("invalid"), 0);
        assert_eq!(strip_ipv6_brackets("[::1]"), "::1");
    }

    #[test]
    fn test_control_queries() {
        let transport = MockTransport::new(vec![]);
        let mut access = UdpAccess::with_transport(transport, UdpLocation::default(), -1, 1_500);

        assert_eq!(
            access.control(StreamQuery::CanSeek),
            Ok(StreamControlValue::Bool(false))
        );
        assert_eq!(
            access.control(StreamQuery::CanFastSeek),
            Ok(StreamControlValue::Bool(false))
        );
        assert_eq!(
            access.control(StreamQuery::CanPause),
            Ok(StreamControlValue::Bool(false))
        );
        assert_eq!(
            access.control(StreamQuery::CanControlPace),
            Ok(StreamControlValue::Bool(false))
        );
        assert_eq!(
            access.control(StreamQuery::GetPtsDelay),
            Ok(StreamControlValue::Tick(vlc_tick_from_ms(1_500)))
        );
        assert!(matches!(
            access.control(StreamQuery::Other(999)),
            Err(VlcError::Generic(_))
        ));
        access.close();
        assert!(access.is_closed());
        assert!(access.transport().closed);
    }

    #[test]
    fn test_read_oversized_buffering_timeout_and_empty_datagram() {
        let payload: Vec<u8> = (0..1_500usize).map(|i| (i % 251) as u8).collect();
        let transport = MockTransport::new(vec![
            Ok(Some(payload.clone())),
            Ok(None),
            Ok(Some(Vec::new())),
        ]);
        let mut access = UdpAccess::with_transport(transport, UdpLocation::default(), 5_000, 1_000);

        let mut chunk = [0u8; 512];
        assert_eq!(access.read(&mut chunk), Ok(512));
        assert_eq!(&chunk[..], &payload[..512]);
        assert_eq!(access.buffered_len(), 988);

        assert_eq!(access.read(&mut chunk), Ok(512));
        assert_eq!(&chunk[..], &payload[512..1024]);
        assert_eq!(access.buffered_len(), 476);

        assert_eq!(access.read(&mut chunk), Ok(476));
        assert_eq!(&chunk[..476], &payload[1024..1500]);
        assert_eq!(access.buffered_len(), 0);

        // Poll timeout returns Ok(0)
        assert_eq!(access.read(&mut chunk), Ok(0));

        // Empty (0-byte) UDP datagram is NOT EOF: returns Err
        assert!(matches!(access.read(&mut chunk), Err(VlcError::Io(_))));
    }

    #[test]
    fn test_open_preparsing_rejected_and_timeout_scaling() {
        let cfg = UdpOpenConfig {
            location: "127.0.0.1:5000".into(),
            preparsing: true,
            ..UdpOpenConfig::default()
        };
        assert!(matches!(UdpAccess::open(cfg), Err(VlcError::Generic(_))));
        assert_eq!(normalize_timeout_ms(-1), -1);
        assert_eq!(normalize_timeout_ms(0), 0);
        assert_eq!(normalize_timeout_ms(5), 5_000);
    }
}
