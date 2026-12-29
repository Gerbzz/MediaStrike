//! Pure-Rust port of `videolan/vlc` `src/network/getaddrinfo.c`.
//!
//! Upstream provenance:
//! - Source: `src/network/getaddrinfo.c` (and declarations in `include/vlc_network.h`)
//! - Copyright (C) 2005 VLC authors and VideoLAN
//! - Copyright (C) 2002-2007 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Provides portable host/service name resolution (`vlc_getaddrinfo`,
//! `vlc_getaddrinfo_i11e`) and address-to-name formatting (`vlc_getnameinfo`)
//! preserving VLC's integer port validation, empty-node normalization, and
//! `[ipv6]` bracket stripping extensions.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6, ToSocketAddrs};
use std::str::FromStr;

use crate::prelude::*;

/// Maximum host name length accepted by `vlc_getaddrinfo` bracket stripping (`NI_MAXHOST`).
pub const NI_MAXHOST: usize = 1025;

/// Maximum numeric host string buffer length (`NI_MAXNUMERICHOST` in `vlc_network.h`).
pub const NI_MAXNUMERICHOST: usize = 64;

/// Maximum service name buffer length (`NI_MAXSERV`).
pub const NI_MAXSERV: usize = 32;

/// Return numeric host address string rather than performing reverse DNS (`NI_NUMERICHOST`).
pub const NI_NUMERICHOST: u32 = 0x01;
/// Return numeric port number rather than service name (`NI_NUMERICSERV`).
pub const NI_NUMERICSERV: u32 = 0x02;
/// Return only the hostname portion for local hosts (`NI_NOFQDN`).
pub const NI_NOFQDN: u32 = 0x04;
/// Fail with `EaiError::Noname` if the hostname cannot be resolved (`NI_NAMEREQD`).
pub const NI_NAMEREQD: u32 = 0x08;
/// Service is a datagram (UDP) service (`NI_DGRAM`).
pub const NI_DGRAM: u32 = 0x10;

const NI_KNOWN_FLAGS: u32 =
    NI_NUMERICHOST | NI_NUMERICSERV | NI_NOFQDN | NI_NAMEREQD | NI_DGRAM;

/// Socket address is intended for `bind()` when `node` is `None` (`AI_PASSIVE`).
pub const AI_PASSIVE: u32 = 0x01;
/// Populate `canonname` in the first returned `AddrInfo` (`AI_CANONNAME`).
pub const AI_CANONNAME: u32 = 0x02;
/// Restrict `node` to numeric IPv4/IPv6 literals without DNS lookup (`AI_NUMERICHOST`).
pub const AI_NUMERICHOST: u32 = 0x04;
/// Restrict service to numeric port values (`AI_NUMERICSERV`).
pub const AI_NUMERICSERV: u32 = 0x08;
/// Return IPv4-mapped IPv6 addresses when no native IPv6 address matches (`AI_V4MAPPED`).
pub const AI_V4MAPPED: u32 = 0x10;
/// Return both IPv6 and IPv4-mapped IPv6 addresses when used with `AI_V4MAPPED` (`AI_ALL`).
pub const AI_ALL: u32 = 0x20;
/// Return addresses matching locally configured address families (`AI_ADDRCONFIG`).
pub const AI_ADDRCONFIG: u32 = 0x40;
/// Enable internationalized domain name encoding (`AI_IDN`).
pub const AI_IDN: u32 = 0x80;

const AI_KNOWN_FLAGS: u32 = AI_PASSIVE
    | AI_CANONNAME
    | AI_NUMERICHOST
    | AI_NUMERICSERV
    | AI_V4MAPPED
    | AI_ALL
    | AI_ADDRCONFIG
    | AI_IDN;

/// Error codes returned by `vlc_getaddrinfo` and `vlc_getnameinfo` (`EAI_*`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum EaiError {
    /// Temporary failure in name resolution (`EAI_AGAIN`).
    Again,
    /// Invalid value for flags (`EAI_BADFLAGS`).
    BadFlags,
    /// Non-recoverable failure in name resolution (`EAI_FAIL`).
    Fail,
    /// Address family not supported (`EAI_FAMILY`).
    Family,
    /// Memory allocation failure (`EAI_MEMORY`).
    Memory,
    /// Name or service not known (`EAI_NONAME`).
    Noname,
    /// Service not supported for socket type or port out of range (`EAI_SERVICE`).
    Service,
    /// Socket type not supported (`EAI_SOCKTYPE`).
    SockType,
    /// Argument buffer overflow (`EAI_OVERFLOW`).
    Overflow,
    /// System / I/O error (`EAI_SYSTEM`).
    System(String),
}

impl EaiError {
    /// Human-readable error description mirroring `gai_strerror()`.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Again => "Temporary failure in name resolution",
            Self::BadFlags => "Invalid value for ai_flags",
            Self::Fail => "Non-recoverable failure in name resolution",
            Self::Family => "ai_family not supported",
            Self::Memory => "Memory allocation failure",
            Self::Noname => "Name or service not known",
            Self::Service => "Servname not supported for ai_socktype",
            Self::SockType => "ai_socktype not supported",
            Self::Overflow => "Argument buffer overflow",
            Self::System(msg) => msg.as_str(),
        }
    }
}

impl fmt::Display for EaiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::error::Error for EaiError {}

impl From<EaiError> for VlcError {
    fn from(err: EaiError) -> Self {
        match err {
            EaiError::Memory => VlcError::NoMem,
            EaiError::Noname => VlcError::NotFound(err.to_string()),
            EaiError::BadFlags
            | EaiError::Family
            | EaiError::Service
            | EaiError::SockType
            | EaiError::Overflow => VlcError::InvalidArg(err.to_string()),
            EaiError::Again | EaiError::Fail | EaiError::System(_) => {
                VlcError::Io(err.to_string())
            }
        }
    }
}

/// Human-readable error description matching `gai_strerror()` in `vlc_network.h`.
pub fn gai_strerror(err: &EaiError) -> &str {
    err.as_str()
}

/// Address family filter (`ai_family`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AddressFamily {
    #[default]
    Unspecified,
    Inet,
    Inet6,
}

/// Socket type filter (`ai_socktype`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SocketType {
    #[default]
    Any,
    Stream,
    Dgram,
    Raw,
}

/// IP protocol filter (`ai_protocol`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum IpProtocol {
    #[default]
    Any,
    Tcp,
    Udp,
}

/// Hints passed to `vlc_getaddrinfo` (`struct addrinfo` input fields).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct AddrInfoHints {
    pub flags: u32,
    pub family: AddressFamily,
    pub socktype: SocketType,
    pub protocol: IpProtocol,
}

/// Resolved socket address entry returned by `vlc_getaddrinfo` (`struct addrinfo`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AddrInfo {
    pub flags: u32,
    pub family: AddressFamily,
    pub socktype: SocketType,
    pub protocol: IpProtocol,
    pub addr: SocketAddr,
    pub canonname: Option<String>,
}

/// Output produced by `vlc_getnameinfo`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NameInfo {
    pub host: Option<String>,
    pub port: Option<u16>,
}

/// Formats a `SocketAddr` into host and/or numeric port (`vlc_getnameinfo`).
///
/// Mirrors `vlc_getnameinfo()` in `src/network/getaddrinfo.c`:
/// - `NI_NUMERICSERV` is always enforced so the port is returned numerically.
/// - When `want_host` is `true`, formats the IPv4 or IPv6 address (including any
///   non-zero IPv6 `scope_id`). If `NI_NAMEREQD` is set without `NI_NUMERICHOST`,
///   returns `EaiError::Noname` since reverse DNS is not performed.
pub fn vlc_getnameinfo(
    addr: &SocketAddr,
    want_host: bool,
    want_port: bool,
    flags: u32,
) -> Result<NameInfo, EaiError> {
    vlc_getnameinfo_into(addr, want_host.then_some(usize::MAX), want_port, flags)
}

/// Bounded variant of `vlc_getnameinfo` that enforces an optional `hostlen`
/// capacity (including the trailing NUL byte, matching C `getnameinfo`).
pub fn vlc_getnameinfo_into(
    addr: &SocketAddr,
    host_max_len: Option<usize>,
    want_port: bool,
    flags: u32,
) -> Result<NameInfo, EaiError> {
    if (flags & !NI_KNOWN_FLAGS) != 0 {
        return Err(EaiError::BadFlags);
    }

    let _effective_flags = flags | NI_NUMERICSERV;

    let host = match host_max_len {
        Some(max_len) => {
            if (flags & NI_NUMERICHOST) == 0 && (flags & NI_NAMEREQD) != 0 {
                return Err(EaiError::Noname);
            }
            let formatted = format_numeric_host(addr);
            if formatted.len() + 1 > max_len {
                return Err(EaiError::Overflow);
            }
            Some(formatted)
        }
        None => None,
    };

    let port = if want_port { Some(addr.port()) } else { None };

    Ok(NameInfo { host, port })
}

/// Applies VLC's host string normalization rules from `vlc_getaddrinfo()`:
/// - Strips surrounding `[` and `]` around IPv6 literals when the inner length
///   is in `1..=NI_MAXHOST` (matching `strlen(node + 1) <= sizeof(hostbuf)` and
///   `node[len] == ']'` in `getaddrinfo.c`).
/// - Treats an empty string (including `"[]"`) as `None` (unspecified host).
pub fn normalize_node(node: Option<&str>) -> Option<&str> {
    let mut s = node?;

    if s.as_bytes().first() == Some(&b'[') {
        let rest_len = s.len() - 1;
        if rest_len > 0 && rest_len <= NI_MAXHOST && s.as_bytes().get(rest_len) == Some(&b']') {
            s = &s[1..rest_len];
        }
    }

    if s.is_empty() { None } else { Some(s) }
}

/// Resolves a host name or literal address and numeric port into socket addresses.
///
/// Mirrors `vlc_getaddrinfo()` in `src/network/getaddrinfo.c`:
/// - `port > 65535` returns `Err(EaiError::Service)`.
/// - `node` is normalized via [`normalize_node`] (empty string -> `None`,
///   `[ipv6]` -> `ipv6`).
/// - Supports `AI_PASSIVE`, `AI_NUMERICHOST`, `AI_CANONNAME`, `AI_V4MAPPED`,
///   `AI_ALL`, and `AddressFamily` / `SocketType` / `IpProtocol` filtering.
pub fn vlc_getaddrinfo(
    node: Option<&str>,
    port: u32,
    hints: Option<&AddrInfoHints>,
) -> Result<Vec<AddrInfo>, EaiError> {
    if port > 65_535 {
        return Err(EaiError::Service);
    }
    let port_u16 = port as u16;

    let hints = hints.copied().unwrap_or_default();
    if (hints.flags & !AI_KNOWN_FLAGS) != 0 {
        return Err(EaiError::BadFlags);
    }

    let (eff_socktype, eff_protocol) = resolve_socktype_protocol(hints.socktype, hints.protocol)?;
    let normalized = normalize_node(node);

    let resolved: Vec<SocketAddr> = match normalized {
        None => {
            // POSIX getaddrinfo(NULL, NULL, ...) requires at least one of node or service.
            if port == 0 {
                return Err(EaiError::Noname);
            }
            unspecified_or_loopback_addrs(
                hints.family,
                port_u16,
                (hints.flags & AI_PASSIVE) != 0,
            )
        }
        Some(host) => {
            if let Some((ip, scope_id)) = parse_ip_literal(host) {
                filter_literal_ip(ip, scope_id, port_u16, hints.family, hints.flags)?
            } else if (hints.flags & AI_NUMERICHOST) != 0 {
                return Err(EaiError::Noname);
            } else {
                resolve_via_system(host, port_u16, hints.family, hints.flags)?
            }
        }
    };

    if resolved.is_empty() {
        return Err(EaiError::Noname);
    }

    let want_canon = (hints.flags & AI_CANONNAME) != 0;
    let out = resolved
        .into_iter()
        .enumerate()
        .map(|(idx, addr)| AddrInfo {
            flags: hints.flags,
            family: family_of(&addr),
            socktype: eff_socktype,
            protocol: eff_protocol,
            addr,
            canonname: if want_canon && idx == 0 {
                normalized.map(str::to_owned)
            } else {
                None
            },
        })
        .collect();

    Ok(out)
}

/// Interruptible variant of `vlc_getaddrinfo`.
///
/// Mirrors the fallback in `src/network/getaddrinfo.c` (used on Windows, OS/2,
/// Android, and Apple targets), delegating directly to [`vlc_getaddrinfo`].
pub fn vlc_getaddrinfo_i11e(
    node: Option<&str>,
    port: u32,
    hints: Option<&AddrInfoHints>,
) -> Result<Vec<AddrInfo>, EaiError> {
    vlc_getaddrinfo(node, port, hints)
}

/// Convenience wrapper returning [`VlcResult<Vec<AddrInfo>>`] using [`VlcError`].
pub fn vlc_getaddrinfo_vlc(
    node: Option<&str>,
    port: u32,
    hints: Option<&AddrInfoHints>,
) -> VlcResult<Vec<AddrInfo>> {
    vlc_getaddrinfo(node, port, hints).map_err(VlcError::from)
}

/// Convenience wrapper returning [`VlcResult<NameInfo>>`] using [`VlcError`].
pub fn vlc_getnameinfo_vlc(
    addr: &SocketAddr,
    want_host: bool,
    want_port: bool,
    flags: u32,
) -> VlcResult<NameInfo> {
    vlc_getnameinfo(addr, want_host, want_port, flags).map_err(VlcError::from)
}

fn format_numeric_host(addr: &SocketAddr) -> String {
    match addr {
        SocketAddr::V4(v4) => v4.ip().to_string(),
        SocketAddr::V6(v6) => {
            if v6.scope_id() != 0 {
                format!("{}%{}", v6.ip(), v6.scope_id())
            } else {
                v6.ip().to_string()
            }
        }
    }
}

fn family_of(addr: &SocketAddr) -> AddressFamily {
    match addr {
        SocketAddr::V4(_) => AddressFamily::Inet,
        SocketAddr::V6(_) => AddressFamily::Inet6,
    }
}

fn resolve_socktype_protocol(
    socktype: SocketType,
    protocol: IpProtocol,
) -> Result<(SocketType, IpProtocol), EaiError> {
    match (socktype, protocol) {
        (SocketType::Stream, IpProtocol::Udp) | (SocketType::Dgram, IpProtocol::Tcp) => {
            Err(EaiError::SockType)
        }
        (SocketType::Stream, IpProtocol::Any) | (SocketType::Any, IpProtocol::Tcp) => {
            Ok((SocketType::Stream, IpProtocol::Tcp))
        }
        (SocketType::Dgram, IpProtocol::Any) | (SocketType::Any, IpProtocol::Udp) => {
            Ok((SocketType::Dgram, IpProtocol::Udp))
        }
        other => Ok(other),
    }
}

fn unspecified_or_loopback_addrs(
    family: AddressFamily,
    port: u16,
    passive: bool,
) -> Vec<SocketAddr> {
    let v4 = if passive {
        Ipv4Addr::UNSPECIFIED
    } else {
        Ipv4Addr::LOCALHOST
    };
    let v6 = if passive {
        Ipv6Addr::UNSPECIFIED
    } else {
        Ipv6Addr::LOCALHOST
    };

    match family {
        AddressFamily::Unspecified => vec![
            SocketAddr::V4(SocketAddrV4::new(v4, port)),
            SocketAddr::V6(SocketAddrV6::new(v6, port, 0, 0)),
        ],
        AddressFamily::Inet => vec![SocketAddr::V4(SocketAddrV4::new(v4, port))],
        AddressFamily::Inet6 => vec![SocketAddr::V6(SocketAddrV6::new(v6, port, 0, 0))],
    }
}

fn parse_ip_literal(host: &str) -> Option<(IpAddr, u32)> {
    if let Ok(ip) = IpAddr::from_str(host) {
        return Some((ip, 0));
    }

    if let Some((addr_part, scope_part)) = host.split_once('%') {
        if !scope_part.is_empty() {
            if let (Ok(v6), Ok(scope_id)) =
                (Ipv6Addr::from_str(addr_part), scope_part.parse::<u32>())
            {
                return Some((IpAddr::V6(v6), scope_id));
            }
        }
    }

    None
}

fn filter_literal_ip(
    ip: IpAddr,
    scope_id: u32,
    port: u16,
    family: AddressFamily,
    flags: u32,
) -> Result<Vec<SocketAddr>, EaiError> {
    match (ip, family) {
        (IpAddr::V4(v4), AddressFamily::Unspecified | AddressFamily::Inet) => {
            Ok(vec![SocketAddr::V4(SocketAddrV4::new(v4, port))])
        }
        (IpAddr::V4(v4), AddressFamily::Inet6) => {
            if (flags & AI_V4MAPPED) != 0 {
                Ok(vec![SocketAddr::V6(SocketAddrV6::new(
                    v4.to_ipv6_mapped(),
                    port,
                    0,
                    0,
                ))])
            } else {
                Err(EaiError::Noname)
            }
        }
        (IpAddr::V6(v6), AddressFamily::Unspecified | AddressFamily::Inet6) => {
            Ok(vec![SocketAddr::V6(SocketAddrV6::new(v6, port, 0, scope_id))])
        }
        (IpAddr::V6(_), AddressFamily::Inet) => Err(EaiError::Noname),
    }
}

fn resolve_via_system(
    host: &str,
    port: u16,
    family: AddressFamily,
    flags: u32,
) -> Result<Vec<SocketAddr>, EaiError> {
    let raw: Vec<SocketAddr> = (host, port)
        .to_socket_addrs()
        .map_err(|e| EaiError::System(e.to_string()))?
        .collect();

    Ok(filter_resolved_addrs(raw, family, flags))
}

fn filter_resolved_addrs(
    addrs: Vec<SocketAddr>,
    family: AddressFamily,
    flags: u32,
) -> Vec<SocketAddr> {
    match family {
        AddressFamily::Unspecified => addrs,
        AddressFamily::Inet => addrs
            .into_iter()
            .filter(|a| matches!(a, SocketAddr::V4(_)))
            .collect(),
        AddressFamily::Inet6 => {
            let v6: Vec<SocketAddr> = addrs
                .iter()
                .copied()
                .filter(|a| matches!(a, SocketAddr::V6(_)))
                .collect();

            if (flags & AI_V4MAPPED) != 0 && (v6.is_empty() || (flags & AI_ALL) != 0) {
                let mut combined = v6;
                for a in addrs {
                    if let SocketAddr::V4(v4) = a {
                        combined.push(SocketAddr::V6(SocketAddrV6::new(
                            v4.ip().to_ipv6_mapped(),
                            v4.port(),
                            0,
                            0,
                        )));
                    }
                }
                combined
            } else {
                v6
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_node_handles_brackets_and_empty() {
        assert_eq!(normalize_node(None), None);
        assert_eq!(normalize_node(Some("")), None);
        assert_eq!(normalize_node(Some("[]")), None);
        assert_eq!(normalize_node(Some("[::1]")), Some("::1"));
        assert_eq!(normalize_node(Some("[fe80::1%3]")), Some("fe80::1%3"));
        assert_eq!(normalize_node(Some("[::1")), Some("[::1"));
        assert_eq!(normalize_node(Some("[::1]:80")), Some("[::1]:80"));
        assert_eq!(normalize_node(Some("example.org")), Some("example.org"));
    }

    #[test]
    fn vlc_getaddrinfo_validates_port_and_numeric_literals() {
        // Port > 65535 must fail with EaiError::Service.
        assert_eq!(
            vlc_getaddrinfo(Some("127.0.0.1"), 65_536, None),
            Err(EaiError::Service)
        );

        // Numeric IPv6 in brackets with AI_NUMERICHOST and AI_CANONNAME.
        let hints = AddrInfoHints {
            flags: AI_NUMERICHOST | AI_CANONNAME,
            family: AddressFamily::Inet6,
            socktype: SocketType::Stream,
            protocol: IpProtocol::Any,
        };
        let res = vlc_getaddrinfo_i11e(Some("[::1]"), 8080, Some(&hints)).unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].family, AddressFamily::Inet6);
        assert_eq!(res[0].socktype, SocketType::Stream);
        assert_eq!(res[0].protocol, IpProtocol::Tcp);
        assert_eq!(res[0].addr, "[::1]:8080".parse::<SocketAddr>().unwrap());
        assert_eq!(res[0].canonname.as_deref(), Some("::1"));

        // Non-numeric host rejected immediately when AI_NUMERICHOST is set.
        assert_eq!(
            vlc_getaddrinfo(Some("localhost.invalid"), 80, Some(&hints)),
            Err(EaiError::Noname)
        );
    }

    #[test]
    fn vlc_getaddrinfo_handles_passive_loopback_and_v4mapped() {
        let passive_v4 = AddrInfoHints {
            flags: AI_PASSIVE,
            family: AddressFamily::Inet,
            socktype: SocketType::Dgram,
            protocol: IpProtocol::Any,
        };
        let res = vlc_getaddrinfo(Some(""), 5004, Some(&passive_v4)).unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].addr, "0.0.0.0:5004".parse::<SocketAddr>().unwrap());
        assert_eq!(res[0].protocol, IpProtocol::Udp);

        // Both node=None (after "[]") and port=0 yields Noname.
        assert_eq!(
            vlc_getaddrinfo(Some("[]"), 0, Some(&passive_v4)),
            Err(EaiError::Noname)
        );

        // AI_V4MAPPED maps IPv4 literal into IPv6 when Inet6 is requested.
        let v6_mapped = AddrInfoHints {
            flags: AI_V4MAPPED,
            family: AddressFamily::Inet6,
            ..Default::default()
        };
        let mapped = vlc_getaddrinfo(Some("192.0.2.1"), 443, Some(&v6_mapped)).unwrap();
        assert_eq!(
            mapped[0].addr,
            "[::ffff:192.0.2.1]:443".parse::<SocketAddr>().unwrap()
        );
    }

    #[test]
    fn vlc_getnameinfo_formats_host_port_and_checks_flags() {
        let v4: SocketAddr = "127.0.0.1:554".parse().unwrap();
        let info = vlc_getnameinfo(&v4, true, true, NI_NUMERICHOST).unwrap();
        assert_eq!(info.host.as_deref(), Some("127.0.0.1"));
        assert_eq!(info.port, Some(554));

        // Port-only query (`want_host = false`).
        let port_only = vlc_getnameinfo(&v4, false, true, 0).unwrap();
        assert_eq!(port_only.host, None);
        assert_eq!(port_only.port, Some(554));

        // IPv6 with scope_id preserved.
        let v6 = SocketAddr::V6(SocketAddrV6::new(
            Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1),
            8554,
            0,
            7,
        ));
        let v6_info = vlc_getnameinfo(&v6, true, true, NI_NUMERICHOST).unwrap();
        assert_eq!(v6_info.host.as_deref(), Some("fe80::1%7"));
        assert_eq!(v6_info.port, Some(8554));

        // Overflow & NI_NAMEREQD checks.
        assert_eq!(
            vlc_getnameinfo_into(&v4, Some(4), false, NI_NUMERICHOST),
            Err(EaiError::Overflow)
        );
        assert_eq!(
            vlc_getnameinfo(&v4, true, false, NI_NAMEREQD),
            Err(EaiError::Noname)
        );
    }
}
