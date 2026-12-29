//! Pure-Rust port of `videolan/vlc` `src/os2/getaddrinfo.c` (~306 LOC).
//!
//! Upstream file: `src/os2/getaddrinfo.c`
//! Original authors: KO Myung-Hun, Rémi Denis-Courmont (VideoLAN team)
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!          GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Provides an IPv4-only `getnameinfo` / `getaddrinfo` replacement layer with
//! OS/2-compatible flag validation, `h_errno` error mapping, numeric host and
//! service parsing, and TCP/UDP `AddrInfo` chain construction in safe pure Rust.

use std::fmt;
use std::net::{Ipv4Addr, SocketAddrV4, ToSocketAddrs};

use crate::prelude::{VlcError, VlcResult};

// ---------------------------------------------------------------------------
// Name / Address Info Flags & Socket Constants
// ---------------------------------------------------------------------------

/// Return numeric form of the host address rather than a hostname.
pub const NI_NUMERICHOST: i32 = 0x01;
/// Return numeric form of the service (port) rather than a service name.
pub const NI_NUMERICSERV: i32 = 0x02;
/// Return only the hostname part for local hosts.
pub const NI_NOFQDN: i32 = 0x04;
/// Return an error if the hostname cannot be determined.
pub const NI_NAMEREQD: i32 = 0x08;
/// Service is a datagram (UDP) service rather than a stream (TCP) service.
pub const NI_DGRAM: i32 = 0x10;

/// Valid `getnameinfo` flags mask (`_NI_MASK`).
pub const NI_MASK: i32 = NI_NUMERICHOST | NI_NUMERICSERV | NI_NOFQDN | NI_NAMEREQD | NI_DGRAM;

/// Socket address is intended for `bind` (`INADDR_ANY` when `node` is `None`).
pub const AI_PASSIVE: i32 = 0x01;
/// Request canonical name of the host (`ai_canonname`).
pub const AI_CANONNAME: i32 = 0x02;
/// `node` must be a numeric network address string (no DNS lookup).
pub const AI_NUMERICHOST: i32 = 0x04;

/// Valid `getaddrinfo` flags mask (`_AI_MASK`).
pub const AI_MASK: i32 = AI_PASSIVE | AI_CANONNAME | AI_NUMERICHOST;

/// Unspecified address family.
pub const AF_UNSPEC: i32 = 0;
/// IPv4 address family.
pub const AF_INET: i32 = 2;

/// Stream socket type (TCP).
pub const SOCK_STREAM: i32 = 1;
/// Datagram socket type (UDP).
pub const SOCK_DGRAM: i32 = 2;
/// Raw socket type.
pub const SOCK_RAW: i32 = 3;

/// Unspecified protocol.
pub const IPPROTO_UNSPEC: i32 = 0;
/// Transmission Control Protocol.
pub const IPPROTO_TCP: i32 = 6;
/// User Datagram Protocol.
pub const IPPROTO_UDP: i32 = 17;

/// Wildcard IPv4 address in host byte order (`0.0.0.0`).
pub const INADDR_ANY: u32 = 0x0000_0000;
/// Loopback IPv4 address in host byte order (`127.0.0.1`).
pub const INADDR_LOOPBACK: u32 = 0x7f00_0001;
/// Sentinel returned by `inet_addr` on invalid input (`255.255.255.255`).
pub const INADDR_NONE: u32 = 0xffff_ffff;

// ---------------------------------------------------------------------------
// EAI_* and h_errno Constants & Error Types
// ---------------------------------------------------------------------------

/// Invalid value for `ai_flags` or `flags`.
pub const EAI_BADFLAGS: i32 = -1;
/// Name or service is not known.
pub const EAI_NONAME: i32 = -2;
/// Temporary failure in name resolution.
pub const EAI_AGAIN: i32 = -3;
/// Non-recoverable failure in name resolution.
pub const EAI_FAIL: i32 = -4;
/// No address associated with hostname.
pub const EAI_NODATA: i32 = -5;
/// Address family not supported.
pub const EAI_FAMILY: i32 = -6;
/// Socket type not supported.
pub const EAI_SOCKTYPE: i32 = -7;
/// Service not supported for socket type.
pub const EAI_SERVICE: i32 = -8;
/// Memory allocation failure.
pub const EAI_MEMORY: i32 = -10;
/// System error returned in `errno`.
pub const EAI_SYSTEM: i32 = -11;
/// Argument buffer overflow.
pub const EAI_OVERFLOW: i32 = -12;

/// Legacy `h_errno`: Authoritative answer host not found.
pub const HOST_NOT_FOUND: i32 = 1;
/// Legacy `h_errno`: Non-authoritative host not found / try again.
pub const TRY_AGAIN: i32 = 2;
/// Legacy `h_errno`: Non-recoverable name server error.
pub const NO_RECOVERY: i32 = 3;
/// Legacy `h_errno`: Valid name, no data record of requested type.
pub const NO_DATA: i32 = 4;
/// Legacy `h_errno`: Alias for `NO_DATA`.
pub const NO_ADDRESS: i32 = NO_DATA;

/// Typed error mirroring `EAI_*` return codes from `getaddrinfo` / `getnameinfo`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GaiError {
    BadFlags,
    NoName,
    Again,
    Fail,
    NoData,
    Family,
    SockType,
    Service,
    Memory,
    System,
    Overflow,
}

impl GaiError {
    /// Convert to the standard `EAI_*` integer error code.
    pub const fn code(self) -> i32 {
        match self {
            Self::BadFlags => EAI_BADFLAGS,
            Self::NoName => EAI_NONAME,
            Self::Again => EAI_AGAIN,
            Self::Fail => EAI_FAIL,
            Self::NoData => EAI_NODATA,
            Self::Family => EAI_FAMILY,
            Self::SockType => EAI_SOCKTYPE,
            Self::Service => EAI_SERVICE,
            Self::Memory => EAI_MEMORY,
            Self::System => EAI_SYSTEM,
            Self::Overflow => EAI_OVERFLOW,
        }
    }

    /// Construct from a legacy `EAI_*` code, if recognized.
    pub const fn from_code(code: i32) -> Option<Self> {
        match code {
            EAI_BADFLAGS => Some(Self::BadFlags),
            EAI_NONAME => Some(Self::NoName),
            EAI_AGAIN => Some(Self::Again),
            EAI_FAIL => Some(Self::Fail),
            EAI_NODATA => Some(Self::NoData),
            EAI_FAMILY => Some(Self::Family),
            EAI_SOCKTYPE => Some(Self::SockType),
            EAI_SERVICE => Some(Self::Service),
            EAI_MEMORY => Some(Self::Memory),
            EAI_SYSTEM => Some(Self::System),
            EAI_OVERFLOW => Some(Self::Overflow),
            _ => None,
        }
    }

    /// Human-readable error description (`gai_strerror` equivalent).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BadFlags => "Bad value for ai_flags",
            Self::NoName => "Name or service not known",
            Self::Again => "Temporary failure in name resolution",
            Self::Fail => "Non-recoverable failure in name resolution",
            Self::NoData => "No address associated with hostname",
            Self::Family => "Address family not supported",
            Self::SockType => "Socket type not supported",
            Self::Service => "Service not supported for socket type",
            Self::Memory => "Memory allocation failure",
            Self::System => "System error",
            Self::Overflow => "Argument buffer overflow",
        }
    }
}

impl fmt::Display for GaiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::error::Error for GaiError {}

impl From<GaiError> for VlcError {
    fn from(err: GaiError) -> Self {
        match err {
            GaiError::BadFlags | GaiError::Service | GaiError::Overflow => {
                VlcError::InvalidArg(err.to_string())
            }
            GaiError::NoName | GaiError::NoData => VlcError::NotFound(err.to_string()),
            GaiError::Family | GaiError::SockType => VlcError::Unsupported(err.to_string()),
            GaiError::Memory => VlcError::NoMem,
            GaiError::Again | GaiError::Fail | GaiError::System => VlcError::Io(err.to_string()),
        }
    }
}

/// Converts a legacy `h_errno` error value into a `GaiError` (`gai_error_from_herrno`).
pub const fn gai_error_from_herrno(h_errno: i32) -> GaiError {
    match h_errno {
        HOST_NOT_FOUND => GaiError::NoName,
        NO_DATA => GaiError::NoData,
        NO_RECOVERY => GaiError::Fail,
        TRY_AGAIN => GaiError::Again,
        _ => GaiError::System,
    }
}

// ---------------------------------------------------------------------------
// Socket Address & AddrInfo Types
// ---------------------------------------------------------------------------

/// IPv4 socket address structure (`struct sockaddr_in` / `vlc_sockaddr` subset).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SockAddrIn {
    /// Address family (`AF_INET`).
    pub sin_family: i32,
    /// Port number in network byte order (big-endian).
    pub sin_port_be: u16,
    /// IPv4 address in network byte order (big-endian).
    pub sin_addr_be: u32,
}

impl SockAddrIn {
    /// Size of an IPv4 socket address in bytes (matching POSIX `sizeof(struct sockaddr_in)`).
    pub const STRUCT_SIZE: usize = 16;

    /// Construct from host-order IPv4 `u32` and host-order port `u16`.
    pub const fn from_host_order(ip: u32, port: u16) -> Self {
        Self {
            sin_family: AF_INET,
            sin_port_be: port.to_be(),
            sin_addr_be: ip.to_be(),
        }
    }

    /// Construct from big-endian IPv4 address and port (as used by `makeipv4info`).
    pub const fn from_network_order(sin_addr_be: u32, sin_port_be: u16) -> Self {
        Self {
            sin_family: AF_INET,
            sin_port_be,
            sin_addr_be,
        }
    }

    /// Convert to `std::net::SocketAddrV4`.
    pub const fn to_socket_addr_v4(self) -> SocketAddrV4 {
        SocketAddrV4::new(
            Ipv4Addr::from_bits(u32::from_be(self.sin_addr_be)),
            u16::from_be(self.sin_port_be),
        )
    }

    /// Construct from `std::net::SocketAddrV4`.
    pub const fn from_socket_addr_v4(addr: SocketAddrV4) -> Self {
        Self {
            sin_family: AF_INET,
            sin_port_be: addr.port().to_be(),
            sin_addr_be: addr.ip().to_bits().to_be(),
        }
    }
}

/// Hints passed to `getaddrinfo` (`const struct addrinfo *hints`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AddrInfoHints {
    pub ai_flags: i32,
    pub ai_family: i32,
    pub ai_socktype: i32,
    pub ai_protocol: i32,
}

/// Linked address info node (`struct addrinfo`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AddrInfo {
    pub ai_flags: i32,
    pub ai_family: i32,
    pub ai_socktype: i32,
    pub ai_protocol: i32,
    pub ai_addrlen: usize,
    pub ai_addr: SockAddrIn,
    pub ai_canonname: Option<String>,
    pub ai_next: Option<Box<AddrInfo>>,
}

impl AddrInfo {
    /// Collect this linked list of `AddrInfo` nodes into a flat `Vec` (preserving order).
    pub fn into_vec(mut self) -> Vec<AddrInfo> {
        let mut out = Vec::new();
        loop {
            let next = self.ai_next.take();
            out.push(self);
            match next {
                Some(n) => self = *n,
                None => break,
            }
        }
        out
    }

    /// Iterate over all nodes in the `ai_next` chain.
    pub fn iter(&self) -> AddrInfoIter<'_> {
        AddrInfoIter { cur: Some(self) }
    }
}

/// Iterator over a linked `AddrInfo` list.
pub struct AddrInfoIter<'a> {
    cur: Option<&'a AddrInfo>,
}

impl<'a> Iterator for AddrInfoIter<'a> {
    type Item = &'a AddrInfo;

    fn next(&mut self) -> Option<Self::Item> {
        let node = self.cur?;
        self.cur = node.ai_next.as_deref();
        Some(node)
    }
}

/// Releases an `AddrInfo` list (`freeaddrinfo` equivalent; automatic in Rust).
pub fn freeaddrinfo(res: Option<Box<AddrInfo>>) {
    drop(res);
}

// ---------------------------------------------------------------------------
// Host Resolution Abstraction (gethostbyname equivalent)
// ---------------------------------------------------------------------------

/// Minimal `struct hostent` representation for IPv4 resolution.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HostEnt {
    pub h_name: String,
    pub h_addrtype: i32,
    pub h_length: usize,
    /// Primary IPv4 address in network byte order (big-endian).
    pub h_addr_be: u32,
}

/// Trait abstracting `gethostbyname` so callers can use either the system
/// resolver or deterministic/mocked lookup tables in tests.
pub trait HostResolver {
    fn gethostbyname(&self, name: &str) -> Result<HostEnt, i32>;
}

/// Default system host resolver backed by `std::net::ToSocketAddrs`.
#[derive(Debug, Copy, Clone, Default)]
pub struct SystemHostResolver;

impl HostResolver for SystemHostResolver {
    fn gethostbyname(&self, name: &str) -> Result<HostEnt, i32> {
        let addrs = (name, 0u16).to_socket_addrs().map_err(|_| HOST_NOT_FOUND)?;
        for addr in addrs {
            if let std::net::SocketAddr::V4(v4) = addr {
                return Ok(HostEnt {
                    h_name: name.to_string(),
                    h_addrtype: AF_INET,
                    h_length: 4,
                    h_addr_be: v4.ip().to_bits().to_be(),
                });
            }
        }
        Err(NO_DATA)
    }
}

// ---------------------------------------------------------------------------
// Output of getnameinfo
// ---------------------------------------------------------------------------

/// Resolved host and service strings returned by [`getnameinfo`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NameInfo {
    pub host: Option<String>,
    pub service: Option<String>,
}

// ---------------------------------------------------------------------------
// Ported Core Functions
// ---------------------------------------------------------------------------

/// Non-thread-safe-replacement, safe pure-Rust IPv4-only `getnameinfo`.
///
/// Mirrors `getnameinfo()` in `src/os2/getaddrinfo.c`:
/// - Validates `salen >= SockAddrIn::STRUCT_SIZE` and `sa.sin_family == AF_INET`.
/// - Rejects any unknown flag bit outside `NI_MASK`.
/// - When `want_host` is true: if `NI_NUMERICHOST` is unset and `NI_NAMEREQD` is set,
///   returns `Err(GaiError::NoName)`; otherwise formats the IPv4 address as
///   dotted-decimal `%u.%u.%u.%u` (avoiding `inet_ntoa`).
/// - When `want_serv` is true: formats the port number as `%u`.
pub fn getnameinfo(
    sa: &SockAddrIn,
    salen: usize,
    want_host: bool,
    want_serv: bool,
    flags: i32,
) -> Result<NameInfo, GaiError> {
    if salen < SockAddrIn::STRUCT_SIZE || sa.sin_family != AF_INET {
        return Err(GaiError::Family);
    }
    if (flags & !NI_MASK) != 0 {
        return Err(GaiError::BadFlags);
    }

    let host = if want_host {
        if (flags & NI_NUMERICHOST) == 0 && (flags & NI_NAMEREQD) != 0 {
            return Err(GaiError::NoName);
        }
        let ipv4 = u32::from_be(sa.sin_addr_be);
        Some(format!(
            "{}.{}.{}.{}",
            ipv4 >> 24,
            (ipv4 >> 16) & 0xff,
            (ipv4 >> 8) & 0xff,
            ipv4 & 0xff
        ))
    } else {
        None
    };

    let service = if want_serv {
        let port = u16::from_be(sa.sin_port_be);
        Some(format!("{port}"))
    } else {
        None
    };

    Ok(NameInfo { host, service })
}

/// Buffer-bounded `getnameinfo` variant matching C `snprintf(..., hostlen/servlen)`
/// overflow checks (`EAI_OVERFLOW` when formatted output does not fit including NUL).
pub fn getnameinfo_buf(
    sa: &SockAddrIn,
    salen: usize,
    host_buf_len: Option<usize>,
    serv_buf_len: Option<usize>,
    flags: i32,
) -> Result<NameInfo, GaiError> {
    let info = getnameinfo(sa, salen, host_buf_len.is_some(), serv_buf_len.is_some(), flags)?;

    if let (Some(h), Some(max_len)) = (&info.host, host_buf_len) {
        if h.len() >= max_len {
            return Err(GaiError::Overflow);
        }
    }
    if let (Some(s), Some(max_len)) = (&info.service, serv_buf_len) {
        if s.len() >= max_len {
            return Err(GaiError::Overflow);
        }
    }

    Ok(info)
}

/// Internal builder matching `makeaddrinfo()` in `src/os2/getaddrinfo.c`.
fn makeaddrinfo(
    af: i32,
    socktype: i32,
    protocol: i32,
    addr: SockAddrIn,
    addrlen: usize,
    canonname: Option<&str>,
) -> AddrInfo {
    AddrInfo {
        ai_flags: 0,
        ai_family: af,
        ai_socktype: socktype,
        ai_protocol: protocol,
        ai_addrlen: addrlen,
        ai_addr: addr,
        ai_canonname: canonname.map(str::to_string),
        ai_next: None,
    }
}

/// Internal builder matching `makeipv4info()` in `src/os2/getaddrinfo.c`.
fn makeipv4info(
    socktype: i32,
    protocol: i32,
    ip_be: u32,
    port_be: u16,
    name: Option<&str>,
) -> AddrInfo {
    let addr = SockAddrIn::from_network_order(ip_be, port_be);
    makeaddrinfo(
        AF_INET,
        socktype,
        protocol,
        addr,
        SockAddrIn::STRUCT_SIZE,
        name,
    )
}

/// Parse a numeric IPv4 literal (`inet_addr` equivalent), returning network-byte-order `u32`.
pub fn parse_ipv4_be(node: &str) -> Option<u32> {
    let ip: Ipv4Addr = node.parse().ok()?;
    Some(ip.to_bits().to_be())
}

/// Parse a numeric port string matching `strtoul(service, &end, 0)` with
/// `end[0] == '\0' && d <= 65535`, returning host-byte-order `u16`.
fn parse_service_port(service: &str) -> Result<u16, GaiError> {
    if service.is_empty() {
        return Err(GaiError::Service);
    }
    let trimmed = service.trim_start();
    if trimmed.is_empty() {
        return Err(GaiError::Service);
    }
    // C `strtoul` rejects non-digit characters via `end[0] != '\0'`.
    let body = trimmed.strip_prefix('+').unwrap_or(trimmed);
    if body.is_empty() {
        return Err(GaiError::Service);
    }

    let (radix, digits) = if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        if hex.is_empty() {
            return Err(GaiError::Service);
        }
        (16, hex)
    } else if body.starts_with('0') && body.len() > 1 {
        (8, &body[1..])
    } else {
        (10, body)
    };

    let val = u32::from_str_radix(digits, radix).map_err(|_| GaiError::Service)?;
    if val > 65_535 {
        return Err(GaiError::Service);
    }
    Ok(val as u16)
}

/// IPv4-only `getaddrinfo` using the default [`SystemHostResolver`].
pub fn getaddrinfo(
    node: Option<&str>,
    service: Option<&str>,
    hints: Option<&AddrInfoHints>,
) -> Result<Option<Box<AddrInfo>>, GaiError> {
    getaddrinfo_with_resolver(node, service, hints, &SystemHostResolver)
}

/// Convenience `VlcResult` wrapper over [`getaddrinfo`].
pub fn vlc_getaddrinfo_os2(
    node: Option<&str>,
    service: Option<&str>,
    hints: Option<&AddrInfoHints>,
) -> VlcResult<Vec<AddrInfo>> {
    let head = getaddrinfo(node, service, hints)?;
    Ok(match head {
        Some(b) => b.into_vec(),
        None => Vec::new(),
    })
}

/// IPv4-only `getaddrinfo` implementation parameterized by a [`HostResolver`].
///
/// Faithfully mirrors `getaddrinfo()` in `src/os2/getaddrinfo.c`:
/// - Supports `AF_UNSPEC` and `AF_INET` only.
/// - Supports `SOCK_STREAM` (TCP), `SOCK_DGRAM` (UDP), `SOCK_RAW`, and `0` (both UDP & TCP).
/// - Validates `ai_protocol` consistency when both `ai_socktype` and `ai_protocol` are non-zero.
/// - Uses `INADDR_ANY` (`AI_PASSIVE`) or `INADDR_LOOPBACK` when `node` is `None`.
/// - Parses dotted-quad numeric addresses directly or resolves hostnames via `resolver`.
/// - Parses numeric port numbers (decimal, `0`-octal, `0x`-hex) in `[0, 65535]`.
/// - Builds UDP (`SOCK_DGRAM`) and/or TCP (`SOCK_STREAM`) nodes with TCP placed at the list head
///   when `protocol == 0`, matching upstream linked-list construction order.
pub fn getaddrinfo_with_resolver<R: HostResolver + ?Sized>(
    node: Option<&str>,
    service: Option<&str>,
    hints: Option<&AddrInfoHints>,
    resolver: &R,
) -> Result<Option<Box<AddrInfo>>, GaiError> {
    let mut protocol = 0;
    let mut flags = 0;

    if let Some(h) = hints {
        flags = h.ai_flags;
        if (flags & !AI_MASK) != 0 {
            return Err(GaiError::BadFlags);
        }
        if h.ai_family != AF_UNSPEC && h.ai_family != AF_INET {
            return Err(GaiError::Family);
        }
        match h.ai_socktype {
            SOCK_STREAM => protocol = IPPROTO_TCP,
            SOCK_DGRAM => protocol = IPPROTO_UDP,
            SOCK_RAW | 0 => {}
            _ => return Err(GaiError::SockType),
        }
        if h.ai_protocol != 0 && protocol != 0 && protocol != h.ai_protocol {
            return Err(GaiError::Service);
        }
    }

    let mut canon_name: Option<String> = None;

    let ip_be: u32 = match node {
        None => {
            if (flags & AI_PASSIVE) != 0 {
                INADDR_ANY.to_be()
            } else {
                INADDR_LOOPBACK.to_be()
            }
        }
        Some(node_str) => {
            if let Some(parsed_be) = parse_ipv4_be(node_str) {
                parsed_be
            } else {
                if (flags & AI_NUMERICHOST) != 0 {
                    return Err(gai_error_from_herrno(HOST_NOT_FOUND));
                }
                let entry = resolver
                    .gethostbyname(node_str)
                    .map_err(gai_error_from_herrno)?;
                if entry.h_length != 4 || entry.h_addrtype != AF_INET {
                    return Err(GaiError::Family);
                }
                if (flags & AI_CANONNAME) != 0 {
                    canon_name = Some(entry.h_name);
                }
                entry.h_addr_be
            }
        }
    };

    if (flags & AI_CANONNAME) != 0 && canon_name.is_none() {
        canon_name = node.map(str::to_string);
    }

    let port_be: u16 = match service {
        None => 0,
        Some(svc) => parse_service_port(svc)?.to_be(),
    };

    let mut res: Option<Box<AddrInfo>> = None;

    if protocol == 0 || protocol == IPPROTO_UDP {
        let mut info = makeipv4info(
            SOCK_DGRAM,
            IPPROTO_UDP,
            ip_be,
            port_be,
            canon_name.as_deref(),
        );
        if (flags & AI_PASSIVE) != 0 {
            info.ai_flags |= AI_PASSIVE;
        }
        res = Some(Box::new(info));
    }

    if protocol == 0 || protocol == IPPROTO_TCP {
        let mut info = makeipv4info(
            SOCK_STREAM,
            IPPROTO_TCP,
            ip_be,
            port_be,
            canon_name.as_deref(),
        );
        info.ai_next = res;
        if (flags & AI_PASSIVE) != 0 {
            info.ai_flags |= AI_PASSIVE;
        }
        res = Some(Box::new(info));
    }

    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockResolver;

    impl HostResolver for MockResolver {
        fn gethostbyname(&self, name: &str) -> Result<HostEnt, i32> {
            match name {
                "example.test" => Ok(HostEnt {
                    h_name: "canon.example.test".to_string(),
                    h_addrtype: AF_INET,
                    h_length: 4,
                    h_addr_be: Ipv4Addr::new(93, 184, 216, 34).to_bits().to_be(),
                }),
                "retry.test" => Err(TRY_AGAIN),
                "badfamily.test" => Ok(HostEnt {
                    h_name: "badfamily.test".to_string(),
                    h_addrtype: 10, // non-AF_INET
                    h_length: 16,
                    h_addr_be: 0,
                }),
                _ => Err(HOST_NOT_FOUND),
            }
        }
    }

    #[test]
    fn getnameinfo_formats_ipv4_and_checks_flags_and_overflow() {
        let sa = SockAddrIn::from_host_order(0xc0a8_012a, 8080); // 192.168.1.42:8080
        let ni = getnameinfo(&sa, SockAddrIn::STRUCT_SIZE, true, true, NI_NUMERICHOST | NI_NUMERICSERV)
            .expect("valid numeric getnameinfo");
        assert_eq!(ni.host.as_deref(), Some("192.168.1.42"));
        assert_eq!(ni.service.as_deref(), Some("8080"));

        // NI_NAMEREQD without NI_NUMERICHOST fails with EAI_NONAME.
        assert_eq!(
            getnameinfo(&sa, SockAddrIn::STRUCT_SIZE, true, false, NI_NAMEREQD),
            Err(GaiError::NoName)
        );
        // Invalid flags or short salen.
        assert_eq!(
            getnameinfo(&sa, SockAddrIn::STRUCT_SIZE, true, false, 0x4000),
            Err(GaiError::BadFlags)
        );
        assert_eq!(
            getnameinfo(&sa, SockAddrIn::STRUCT_SIZE - 1, true, false, NI_NUMERICHOST),
            Err(GaiError::Family)
        );
        // Buffer overflow when hostlen <= formatted len (12 bytes).
        assert_eq!(
            getnameinfo_buf(&sa, SockAddrIn::STRUCT_SIZE, Some(12), Some(8), NI_NUMERICHOST),
            Err(GaiError::Overflow)
        );
    }

    #[test]
    fn getaddrinfo_default_node_builds_tcp_then_udp_chain() {
        let head = getaddrinfo_with_resolver(None, Some("554"), None, &MockResolver)
            .expect("loopback resolution")
            .expect("non-empty list");
        let list = head.into_vec();
        assert_eq!(list.len(), 2);

        // TCP comes first (head), UDP second, matching C linked-list prepend order.
        assert_eq!(list[0].ai_socktype, SOCK_STREAM);
        assert_eq!(list[0].ai_protocol, IPPROTO_TCP);
        assert_eq!(list[1].ai_socktype, SOCK_DGRAM);
        assert_eq!(list[1].ai_protocol, IPPROTO_UDP);
        assert_eq!(
            list[0].ai_addr.to_socket_addr_v4(),
            SocketAddrV4::new(Ipv4Addr::LOCALHOST, 554)
        );

        // AI_PASSIVE yields INADDR_ANY (0.0.0.0) and propagates AI_PASSIVE flag.
        let passive_hints = AddrInfoHints {
            ai_flags: AI_PASSIVE,
            ai_family: AF_INET,
            ai_socktype: SOCK_STREAM,
            ai_protocol: IPPROTO_TCP,
        };
        let passive = getaddrinfo_with_resolver(None, Some("0x1bb"), Some(&passive_hints), &MockResolver)
            .expect("passive resolution")
            .expect("single tcp entry")
            .into_vec();
        assert_eq!(passive.len(), 1);
        assert_eq!(passive[0].ai_flags & AI_PASSIVE, AI_PASSIVE);
        assert_eq!(
            passive[0].ai_addr.to_socket_addr_v4(),
            SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 443)
        );
    }

    #[test]
    fn getaddrinfo_host_resolution_canonname_and_error_mapping() {
        let hints = AddrInfoHints {
            ai_flags: AI_CANONNAME,
            ai_family: AF_UNSPEC,
            ai_socktype: SOCK_DGRAM,
            ai_protocol: 0,
        };
        let res = getaddrinfo_with_resolver(Some("example.test"), Some("53"), Some(&hints), &MockResolver)
            .expect("mock DNS lookup")
            .expect("udp entry");
        assert_eq!(res.ai_canonname.as_deref(), Some("canon.example.test"));
        assert_eq!(
            res.ai_addr.to_socket_addr_v4(),
            SocketAddrV4::new(Ipv4Addr::new(93, 184, 216, 34), 53)
        );

        // TRY_AGAIN maps to EAI_AGAIN; bad family in hostent maps to EAI_FAMILY.
        assert_eq!(
            getaddrinfo_with_resolver(Some("retry.test"), None, None, &MockResolver),
            Err(GaiError::Again)
        );
        assert_eq!(
            getaddrinfo_with_resolver(Some("badfamily.test"), None, None, &MockResolver),
            Err(GaiError::Family)
        );

        // AI_NUMERICHOST rejects hostnames without calling resolver.
        let num_hints = AddrInfoHints {
            ai_flags: AI_NUMERICHOST,
            ..Default::default()
        };
        assert_eq!(
            getaddrinfo_with_resolver(Some("example.test"), None, Some(&num_hints), &MockResolver),
            Err(GaiError::NoName)
        );
    }

    #[test]
    fn getaddrinfo_validates_hints_and_service_ports() {
        let bad_socktype = AddrInfoHints {
            ai_socktype: 99,
            ..Default::default()
        };
        assert_eq!(
            getaddrinfo_with_resolver(None, None, Some(&bad_socktype), &MockResolver),
            Err(GaiError::SockType)
        );

        let mismatched_proto = AddrInfoHints {
            ai_socktype: SOCK_STREAM,
            ai_protocol: IPPROTO_UDP,
            ..Default::default()
        };
        assert_eq!(
            getaddrinfo_with_resolver(None, None, Some(&mismatched_proto), &MockResolver),
            Err(GaiError::Service)
        );

        // Out-of-range or non-numeric service string yields EAI_SERVICE.
        assert_eq!(
            getaddrinfo_with_resolver(Some("127.0.0.1"), Some("65536"), None, &MockResolver),
            Err(GaiError::Service)
        );
        assert_eq!(
            getaddrinfo_with_resolver(Some("127.0.0.1"), Some("http"), None, &MockResolver),
            Err(GaiError::Service)
        );

        // herrno helper mapping check.
        assert_eq!(gai_error_from_herrno(HOST_NOT_FOUND).code(), EAI_NONAME);
        assert_eq!(gai_error_from_herrno(NO_DATA).code(), EAI_NODATA);
        assert_eq!(gai_error_from_herrno(NO_RECOVERY).code(), EAI_FAIL);
        assert_eq!(gai_error_from_herrno(TRY_AGAIN).code(), EAI_AGAIN);
        assert_eq!(gai_error_from_herrno(999).code(), EAI_SYSTEM);
    }
}
