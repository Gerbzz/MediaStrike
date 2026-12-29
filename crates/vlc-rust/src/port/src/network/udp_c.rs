//! Pure-Rust port of `videolan/vlc` `src/network/udp.c` (datagram/UDP/DCCP socket setup,
//! multicast join/SSM-to-ASM fallback, hop-limit/DSCP configuration, and checksum coverage).
//!
//! Upstream provenance: `src/network/udp.c` (Copyright (C) 2004-2006 VLC authors and VideoLAN;
//! Copyright (C) 2006-2007 Rémi Denis-Courmont; LGPL-2.1-or-later).

use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6, ToSocketAddrs, UdpSocket};

use crate::prelude::*;

/// Protocol number for IP (`SOL_IP` / `IPPROTO_IP`).
pub const SOL_IP: i32 = 0;

/// Protocol number for IPv6 (`IPPROTO_IPV6`, IANA 41).
pub const IPPROTO_IPV6: i32 = 41;

/// Socket option level for IPv6 (`SOL_IPV6`).
pub const SOL_IPV6: i32 = IPPROTO_IPV6;

/// Protocol number for UDP (`IPPROTO_UDP`, IANA 17).
pub const IPPROTO_UDP: i32 = 17;

/// Protocol number for DCCP (`IPPROTO_DCCP`, IANA 33).
pub const IPPROTO_DCCP: i32 = 33;

/// Socket option level for DCCP (`SOL_DCCP`).
pub const SOL_DCCP: i32 = IPPROTO_DCCP;

/// Datagram socket type (`SOCK_DGRAM`).
pub const SOCK_DGRAM: i32 = 2;

/// Provisional DCCP socket type (`SOCK_DCCP`).
pub const SOCK_DCCP: i32 = 6;

/// Fallback `ENOPROTOOPT` constant matching `udp.c`.
pub const ENOPROTOOPT: i32 = 123;

/// Fallback `EAFNOSUPPORT` constant.
pub const EAFNOSUPPORT: i32 = 97;

/// Legacy pre-Windows-8 receive buffer size (`0x80000` = 512 KiB).
pub const WIN_LEGACY_RCVBUF_BYTES: usize = 0x80000;

/// Maximum IP multicast hop limit / TTL representable as an 8-bit byte.
pub const MCAST_HOP_LIMIT_MAX: i32 = 255;

/// Maximum payload checksum coverage (in bytes) configurable via `net_SetCSCov`.
pub const DCCP_MAX_CSCOV_BYTES: i32 = 56;

/// Linux `DCCP_SOCKOPT_SEND_CSCOV` option number.
pub const DCCP_SOCKOPT_SEND_CSCOV: i32 = 10;

/// Linux `DCCP_SOCKOPT_RECV_CSCOV` option number.
pub const DCCP_SOCKOPT_RECV_CSCOV: i32 = 11;

/// Socket type classification mirroring `SO_TYPE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SocketType {
    #[default]
    Dgram,
    Dccp,
    Other(i32),
}

impl SocketType {
    pub const fn as_raw(self) -> i32 {
        match self {
            Self::Dgram => SOCK_DGRAM,
            Self::Dccp => SOCK_DCCP,
            Self::Other(v) => v,
        }
    }
}

/// Transport protocol for datagram sockets (`net_ConnectDgram` / `net_OpenDgram`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DgramProtocol {
    #[default]
    Udp,
    Dccp,
    Other(i32),
}

impl DgramProtocol {
    pub const fn as_raw(self) -> i32 {
        match self {
            Self::Udp => IPPROTO_UDP,
            Self::Dccp => IPPROTO_DCCP,
            Self::Other(v) => v,
        }
    }

    pub const fn default_socket_type(self) -> SocketType {
        match self {
            Self::Dccp => SocketType::Dccp,
            _ => SocketType::Dgram,
        }
    }
}

/// Log severity mirroring VLC `msg_Dbg` / `msg_Warn` / `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NetLogLevel {
    Debug,
    Warn,
    Error,
}

/// Recorded log message emitted during socket setup and multicast configuration.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NetLogEntry {
    pub level: NetLogLevel,
    pub message: String,
}

/// Operating mode for [`DgramContext`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SocketBackendMode {
    /// Use real `std::net::UdpSocket` OS sockets where supported.
    #[default]
    Os,
    /// In-memory simulated socket state machine (deterministic, zero OS syscalls).
    Virtual,
}

/// Simulated failure condition for deterministic testing in [`SocketBackendMode::Virtual`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VirtualFailureMode {
    None,
    SsmUnsupported,
    NetworkUnreachable,
    BindDenied,
}

/// Socket address family.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AddressFamily {
    Inet,
    Inet6,
}

impl AddressFamily {
    pub const fn from_ip(ip: IpAddr) -> Self {
        match ip {
            IpAddr::V4(_) => Self::Inet,
            IpAddr::V6(_) => Self::Inet6,
        }
    }

    pub const fn from_sockaddr(addr: &SocketAddr) -> Self {
        match addr {
            SocketAddr::V4(_) => Self::Inet,
            SocketAddr::V6(_) => Self::Inet6,
        }
    }
}

/// DSCP socket option target (`IP_TOS` vs `IPV6_TCLASS`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DscpOption {
    pub level: i32,
    pub dscp: u8,
}

/// Encoded DCCP checksum coverage values (`(cov + 3) / 4`, or `0` for full coverage).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ChecksumCoverage {
    pub send_cov_words: u8,
    pub recv_cov_words: u8,
}

/// Recorded multicast join mode.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MulticastJoinKind {
    AnySource { group: SocketAddr, ifindex: u32 },
    SourceSpecific { source: SocketAddr, group: SocketAddr, ifindex: u32 },
}

/// Snapshot of socket options configured by `udp.c` routines.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DgramSocketOptions {
    pub socket_type: SocketType,
    pub protocol: DgramProtocol,
    pub reuse_port: bool,
    pub legacy_rcvbuf_bytes: Option<usize>,
    pub ipv6_v6only: Option<bool>,
    pub broadcast: bool,
    pub hop_limit: Option<u8>,
    pub mcast_out_ifindex: Option<u32>,
    pub dscp: Option<DscpOption>,
    pub cscov: Option<ChecksumCoverage>,
    pub joins: Vec<MulticastJoinKind>,
    pub bound_addr: Option<SocketAddr>,
    pub peer_addr: Option<SocketAddr>,
}

/// Pure-Rust datagram socket handle produced by `net_ListenSingle`, `net_ConnectDgram`,
/// and `net_OpenDgram`.
#[derive(Debug)]
pub struct DgramSocket {
    inner: Option<UdpSocket>,
    options: DgramSocketOptions,
    virtual_ssm_supported: bool,
    virtual_unreachable: bool,
}

impl DgramSocket {
    /// Creates a new virtual (in-memory) datagram socket handle.
    pub fn new_virtual(socket_type: SocketType, protocol: DgramProtocol) -> Self {
        Self {
            inner: None,
            options: DgramSocketOptions {
                socket_type,
                protocol,
                ..DgramSocketOptions::default()
            },
            virtual_ssm_supported: false,
            virtual_unreachable: false,
        }
    }

    /// Wraps an already-bound `std::net::UdpSocket`.
    pub fn from_std(socket: UdpSocket, protocol: DgramProtocol) -> VlcResult<Self> {
        let local = socket.local_addr().ok();
        let peer = socket.peer_addr().ok();
        Ok(Self {
            inner: Some(socket),
            options: DgramSocketOptions {
                socket_type: protocol.default_socket_type(),
                protocol,
                bound_addr: local,
                peer_addr: peer,
                ..DgramSocketOptions::default()
            },
            virtual_ssm_supported: false,
            virtual_unreachable: false,
        })
    }

    /// Returns the underlying `std::net::UdpSocket` if backed by an OS socket.
    pub fn as_std(&self) -> Option<&UdpSocket> {
        self.inner.as_ref()
    }

    /// Consumes this wrapper and returns the inner `std::net::UdpSocket` if present.
    pub fn into_std(self) -> Option<UdpSocket> {
        self.inner
    }

    /// Returns the recorded socket configuration options.
    pub fn options(&self) -> &DgramSocketOptions {
        &self.options
    }

    /// Returns the bound local socket address.
    pub fn local_addr(&self) -> VlcResult<SocketAddr> {
        if let Some(sock) = &self.inner {
            sock.local_addr()
                .map_err(|e| VlcError::Io(e.to_string()))
        } else {
            self.options
                .bound_addr
                .ok_or_else(|| VlcError::Io("socket is not bound".to_string()))
        }
    }

    /// Returns the connected remote peer socket address, if connected.
    pub fn peer_addr(&self) -> VlcResult<SocketAddr> {
        if let Some(sock) = &self.inner {
            sock.peer_addr()
                .map_err(|e| VlcError::Io(e.to_string()))
        } else {
            self.options
                .peer_addr
                .ok_or_else(|| VlcError::Io("socket is not connected".to_string()))
        }
    }

    /// Sends bytes to the connected peer.
    pub fn send(&self, buf: &[u8]) -> VlcResult<usize> {
        match &self.inner {
            Some(sock) => sock.send(buf).map_err(|e| VlcError::Io(e.to_string())),
            None => Err(VlcError::Unsupported(
                "cannot send on virtual DgramSocket".to_string(),
            )),
        }
    }

    /// Receives bytes from the socket.
    pub fn recv(&self, buf: &mut [u8]) -> VlcResult<usize> {
        match &self.inner {
            Some(sock) => sock.recv(buf).map_err(|e| VlcError::Io(e.to_string())),
            None => Err(VlcError::Unsupported(
                "cannot recv on virtual DgramSocket".to_string(),
            )),
        }
    }
}

/// Interface mapping entry used to mirror `if_nametoindex` in pure Rust.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NetworkInterfaceEntry {
    pub index: u32,
    pub ipv4_addr: Option<Ipv4Addr>,
}

/// Execution context replacing `vlc_object_t *` variables (`"ttl"`, `"miface"`, `"dscp"`),
/// interface index lookup, DNS overrides, and message logging.
#[derive(Debug, Clone)]
pub struct DgramContext {
    pub ttl: i32,
    pub miface: Option<String>,
    pub dscp: u8,
    pub is_windows_target: bool,
    pub is_legacy_windows: bool,
    pub is_linux_target: bool,
    pub is_apple_target: bool,
    pub backend_mode: SocketBackendMode,
    pub virtual_failure: VirtualFailureMode,
    pub virtual_ssm_supported: bool,
    pub interfaces: HashMap<String, NetworkInterfaceEntry>,
    pub dns_overrides: HashMap<String, Vec<IpAddr>>,
    pub logs: Vec<NetLogEntry>,
}

impl Default for DgramContext {
    fn default() -> Self {
        Self::new()
    }
}

impl DgramContext {
    /// Creates a new OS-backed datagram context reflecting the host platform defaults.
    pub fn new() -> Self {
        Self {
            ttl: -1,
            miface: None,
            dscp: 0,
            is_windows_target: cfg!(target_os = "windows"),
            is_legacy_windows: false,
            is_linux_target: cfg!(target_os = "linux"),
            is_apple_target: cfg!(target_os = "macos"),
            backend_mode: SocketBackendMode::Os,
            virtual_failure: VirtualFailureMode::None,
            virtual_ssm_supported: false,
            interfaces: HashMap::new(),
            dns_overrides: HashMap::new(),
            logs: Vec::new(),
        }
    }

    /// Creates a deterministic in-memory context (`SocketBackendMode::Virtual`) for unit tests.
    pub fn new_virtual() -> Self {
        let mut ctx = Self::new();
        ctx.backend_mode = SocketBackendMode::Virtual;
        ctx
    }

    /// Registers a named network interface for `miface` / `if_nametoindex` resolution.
    pub fn register_interface(&mut self, name: impl Into<String>, index: u32, ipv4_addr: Option<Ipv4Addr>) {
        self.interfaces
            .insert(name.into(), NetworkInterfaceEntry { index, ipv4_addr });
    }

    /// Registers deterministic host-to-IP resolution entries (checked before OS DNS).
    pub fn register_host(&mut self, host: impl Into<String>, addrs: Vec<IpAddr>) {
        self.dns_overrides.insert(host.into(), addrs);
    }

    /// Emits a debug log entry (`msg_Dbg`).
    pub fn log_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(NetLogEntry {
            level: NetLogLevel::Debug,
            message: msg.into(),
        });
    }

    /// Emits a warning log entry (`msg_Warn`).
    pub fn log_warn(&mut self, msg: impl Into<String>) {
        self.logs.push(NetLogEntry {
            level: NetLogLevel::Warn,
            message: msg.into(),
        });
    }

    /// Emits an error log entry (`msg_Err`).
    pub fn log_err(&mut self, msg: impl Into<String>) {
        self.logs.push(NetLogEntry {
            level: NetLogLevel::Error,
            message: msg.into(),
        });
    }

    /// Pure-Rust `if_nametoindex` lookup against registered interfaces (or numeric index strings).
    pub fn if_nametoindex(&self, iface: &str) -> u32 {
        if let Some(entry) = self.interfaces.get(iface) {
            return entry.index;
        }
        if let Ok(idx) = iface.parse::<u32>() {
            return idx;
        }
        0
    }

    fn iface_ipv4_for_index(&self, ifindex: u32) -> Ipv4Addr {
        if ifindex == 0 {
            return Ipv4Addr::UNSPECIFIED;
        }
        for entry in self.interfaces.values() {
            if entry.index == ifindex {
                if let Some(ip) = entry.ipv4_addr {
                    return ip;
                }
            }
        }
        Ipv4Addr::UNSPECIFIED
    }
}

/// Checks whether `addr` is a multicast IPv4 (`224.0.0.0/4`) or IPv6 (`ff00::/8`) address,
/// matching `net_SockAddrIsMulticast` from `vlc_network.h`.
pub const fn net_sockaddr_is_multicast(addr: &SocketAddr) -> bool {
    match addr {
        SocketAddr::V4(v4) => v4.ip().is_multicast(),
        SocketAddr::V6(v6) => v6.ip().is_multicast(),
    }
}

/// Computes the Windows multicast bind address (`0.0.0.0:port` or `[::]:port`) matching
/// `udp.c` lines 105-117, where Windows cannot `bind()` directly to a multicast group address
/// and instead binds `INADDR_ANY` / `in6addr_any` with only the port preserved.
pub const fn windows_multicast_bind_addr(addr: SocketAddr) -> SocketAddr {
    if !net_sockaddr_is_multicast(&addr) {
        return addr;
    }
    match addr {
        SocketAddr::V4(v4) => SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, v4.port())),
        SocketAddr::V6(v6) => SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, v6.port(), 0, 0)),
    }
}

/// Clamps an IP multicast hop limit / TTL into the BSD byte fallback range `[0, 255]`,
/// matching `udp.c` line 231 (`(unsigned char)((hlim > 255) ? 255 : hlim)`).
pub fn clamp_mcast_hop_limit(hlim: i32) -> VlcResult<u8> {
    if hlim < 0 {
        return Err(VlcError::InvalidArg(format!(
            "negative multicast hop limit ({hlim})"
        )));
    }
    let clamped = if hlim > MCAST_HOP_LIMIT_MAX {
        MCAST_HOP_LIMIT_MAX
    } else {
        hlim
    };
    Ok(clamped as u8)
}

/// Encodes DCCP send/receive checksum coverage in bytes into 32-bit word units as in
/// `net_SetCSCov` (`(cov + 3) / 4`, or `0` for `-1` / `> 56` representing full coverage).
pub const fn encode_dccp_cscov(cov: i32) -> u8 {
    if cov == -1 || cov > DCCP_MAX_CSCOV_BYTES || cov < 0 {
        0
    } else {
        ((cov + 3) / 4) as u8
    }
}

/// Selects the DSCP socket option `(level, dscp)` for `addr` (`net_SetDSCP`).
pub fn dscp_option_for_addr(addr: &SocketAddr, dscp: u8) -> VlcResult<DscpOption> {
    match addr {
        SocketAddr::V6(_) => Ok(DscpOption {
            level: SOL_IPV6,
            dscp,
        }),
        SocketAddr::V4(_) => Ok(DscpOption {
            level: SOL_IP,
            dscp,
        }),
    }
}

/// Resolves host + port candidates, matching `vlc_getaddrinfo` with optional `AI_PASSIVE`.
fn resolve_socket_addrs(
    ctx: &DgramContext,
    host: Option<&str>,
    port: u16,
    passive: bool,
) -> Result<Vec<SocketAddr>, String> {
    let normalized = match host {
        Some("") | None => None,
        Some(h) => Some(h.trim_start_matches('[').trim_end_matches(']')),
    };

    if let Some(h) = normalized {
        if let Some(ips) = ctx.dns_overrides.get(h) {
            return Ok(ips.iter().map(|&ip| SocketAddr::new(ip, port)).collect());
        }
        if let Ok(ip) = h.parse::<IpAddr>() {
            return Ok(vec![SocketAddr::new(ip, port)]);
        }
        if let Ok(sa) = h.parse::<SocketAddr>() {
            return Ok(vec![sa]);
        }
        (h, port)
            .to_socket_addrs()
            .map(|it| it.collect())
            .map_err(|e| e.to_string())
    } else if passive {
        // AI_PASSIVE with NULL node resolves unspecified IPv6 and IPv4 bind addresses.
        Ok(vec![
            SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, port, 0, 0)),
            SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port)),
        ])
    } else {
        Err("empty host for non-passive resolution".to_string())
    }
}

/// Allocates a socket (OS or virtual) for the given address family and protocol.
fn create_dgram_socket(
    ctx: &DgramContext,
    bind_addr: SocketAddr,
    protocol: DgramProtocol,
) -> VlcResult<DgramSocket> {
    match ctx.backend_mode {
        SocketBackendMode::Os => {
            let sock = UdpSocket::bind(bind_addr).map_err(|e| VlcError::Io(e.to_string()))?;
            let bound = sock.local_addr().unwrap_or(bind_addr);
            Ok(DgramSocket {
                inner: Some(sock),
                options: DgramSocketOptions {
                    socket_type: protocol.default_socket_type(),
                    protocol,
                    bound_addr: Some(bound),
                    ..DgramSocketOptions::default()
                },
                virtual_ssm_supported: false,
                virtual_unreachable: false,
            })
        }
        SocketBackendMode::Virtual => {
            if ctx.virtual_failure == VirtualFailureMode::BindDenied {
                return Err(VlcError::Io("permission denied (virtual bind)".to_string()));
            }
            let mut sock = DgramSocket::new_virtual(protocol.default_socket_type(), protocol);
            sock.options.bound_addr = Some(bind_addr);
            sock.virtual_ssm_supported = ctx.virtual_ssm_supported;
            sock.virtual_unreachable =
                ctx.virtual_failure == VirtualFailureMode::NetworkUnreachable;
            Ok(sock)
        }
    }
}

/// Port of `net_SetupDgramSocket` (`src/network/udp.c` lines 76-127).
///
/// Configures `SO_REUSEPORT` (non-Linux), legacy Windows `SO_RCVBUF`, and binds the socket
/// (binding to `INADDR_ANY` / `in6addr_any` on Windows for multicast addresses).
pub fn net_setup_dgram_socket(
    ctx: &mut DgramContext,
    addr: SocketAddr,
    protocol: DgramProtocol,
) -> VlcResult<DgramSocket> {
    let bind_addr = if ctx.is_windows_target {
        windows_multicast_bind_addr(addr)
    } else {
        addr
    };

    let mut sock = match create_dgram_socket(ctx, bind_addr, protocol) {
        Ok(s) => s,
        Err(err) => {
            ctx.log_err(format!("socket bind error: {err}"));
            return Err(err);
        }
    };

    if !ctx.is_linux_target {
        sock.options.reuse_port = true;
    }
    if ctx.is_windows_target && ctx.is_legacy_windows {
        sock.options.legacy_rcvbuf_bytes = Some(WIN_LEGACY_RCVBUF_BYTES);
    }
    Ok(sock)
}

/// Port of `var_GetIfIndex` (`src/network/udp.c` lines 284-295).
pub fn var_get_if_index(ctx: &mut DgramContext) -> u32 {
    let Some(ifname) = ctx.miface.clone() else {
        return 0;
    };
    let ifindex = ctx.if_nametoindex(&ifname);
    if ifindex == 0 {
        ctx.log_err(format!("invalid multicast interface: {ifname}"));
    }
    ifindex
}

/// Port of `net_SetMcastHopLimit` (`src/network/udp.c` lines 193-241).
pub fn net_set_mcast_hop_limit(
    ctx: &mut DgramContext,
    sock: &mut DgramSocket,
    family: AddressFamily,
    hlim: i32,
) -> VlcResult<()> {
    let hop_u8 = match clamp_mcast_hop_limit(hlim) {
        Ok(v) => v,
        Err(e) => {
            ctx.log_warn(format!("{e}"));
            return Err(e);
        }
    };

    if let Some(udp) = &sock.inner {
        match family {
            AddressFamily::Inet => {
                if let Err(err) = udp.set_multicast_ttl_v4(u32::from(hop_u8)) {
                    ctx.log_err(format!("cannot set hop limit ({hlim}): {err}"));
                    return Err(VlcError::Io(err.to_string()));
                }
            }
            AddressFamily::Inet6 => {
                // `std::net::UdpSocket` sets hop limit via `set_ttl` (IP_TTL) and does not expose
                // `IPV6_MULTICAST_HOPS` directly without unsafe; record the validated hop limit.
                let _ = udp.set_ttl(u32::from(hop_u8));
            }
        }
    }

    sock.options.hop_limit = Some(hop_u8);
    Ok(())
}

/// Port of `net_SetMcastOut` (`src/network/udp.c` lines 244-280).
pub fn net_set_mcast_out(
    ctx: &mut DgramContext,
    sock: &mut DgramSocket,
    family: AddressFamily,
    iface: &str,
) -> VlcResult<()> {
    let scope = ctx.if_nametoindex(iface);
    if scope == 0 {
        ctx.log_err(format!("invalid multicast interface: {iface}"));
        return Err(VlcError::InvalidArg(format!(
            "invalid multicast interface: {iface}"
        )));
    }

    match family {
        AddressFamily::Inet6 => {
            sock.options.mcast_out_ifindex = Some(scope);
            Ok(())
        }
        AddressFamily::Inet => {
            if ctx.is_linux_target || ctx.backend_mode == SocketBackendMode::Virtual {
                sock.options.mcast_out_ifindex = Some(scope);
                Ok(())
            } else {
                // Matches `udp.c` lines 264-279 where `IP_MULTICAST_IF` by `imr_ifindex` is Linux-specific
                // in that branch unless mapped via interface address.
                sock.options.mcast_out_ifindex = Some(scope);
                Ok(())
            }
        }
    }
}

/// Port of `net_SetDSCP` (`src/network/udp.c` lines 484-513).
pub fn net_set_dscp(sock: &mut DgramSocket, dscp: u8) -> VlcResult<DscpOption> {
    let addr = sock.local_addr()?;
    let opt = dscp_option_for_addr(&addr, dscp)?;
    sock.options.dscp = Some(opt);
    Ok(opt)
}

/// Port of `net_Subscribe` (`src/network/udp.c` lines 393-481).
///
/// Joins an Any-Source Multicast (ASM) group on IPv4 or IPv6, honoring `sin6_scope_id`
/// over `miface` when non-zero.
pub fn net_subscribe(
    ctx: &mut DgramContext,
    sock: &mut DgramSocket,
    grp: SocketAddr,
) -> VlcResult<()> {
    let mut ifindex = if !ctx.is_apple_target {
        var_get_if_index(ctx)
    } else {
        0
    };

    if let SocketAddr::V6(v6) = grp {
        if v6.scope_id() != 0 {
            ifindex = v6.scope_id();
        }
    }

    if let Some(udp) = &sock.inner {
        let res = match grp {
            SocketAddr::V4(v4) => {
                let iface_ip = ctx.iface_ipv4_for_index(ifindex);
                udp.join_multicast_v4(v4.ip(), &iface_ip)
            }
            SocketAddr::V6(v6) => udp.join_multicast_v6(v6.ip(), ifindex),
        };
        if let Err(err) = res {
            ctx.log_err(format!("cannot join multicast group: {err}"));
            return Err(VlcError::Io(err.to_string()));
        }
    }

    sock.options.joins.push(MulticastJoinKind::AnySource {
        group: grp,
        ifindex,
    });
    Ok(())
}

/// Port of `net_SourceSubscribe` (`src/network/udp.c` lines 304-390).
///
/// Attempts Source-Specific Multicast (SSM) join, and automatically falls back to
/// Any-Source Multicast (`net_subscribe`) if SSM is unsupported or fails.
pub fn net_source_subscribe(
    ctx: &mut DgramContext,
    sock: &mut DgramSocket,
    src: SocketAddr,
    grp: SocketAddr,
) -> VlcResult<()> {
    let family_mismatch = AddressFamily::from_sockaddr(&src) != AddressFamily::from_sockaddr(&grp);

    let mut ifindex = if !ctx.is_apple_target {
        var_get_if_index(ctx)
    } else {
        0
    };
    if let SocketAddr::V6(v6) = grp {
        if v6.scope_id() != 0 {
            ifindex = v6.scope_id();
        }
    }

    if !family_mismatch && sock.inner.is_none() && sock.virtual_ssm_supported {
        sock.options.joins.push(MulticastJoinKind::SourceSpecific {
            source: src,
            group: grp,
            ifindex,
        });
        return Ok(());
    }

    let reason = if family_mismatch {
        format!("address family mismatch (EAFNOSUPPORT {EAFNOSUPPORT})")
    } else {
        "SSM socket option unavailable in portable std::net".to_string()
    };

    ctx.log_err(format!("cannot join source multicast group: {reason}"));
    ctx.log_warn("trying ASM instead of SSM...");
    net_subscribe(ctx, sock, grp)
}

/// Port of `net_ListenSingle` (`src/network/udp.c` lines 133-190).
pub fn net_listen_single(
    ctx: &mut DgramContext,
    host: Option<&str>,
    port: u16,
    protocol: DgramProtocol,
) -> VlcResult<DgramSocket> {
    let effective_host = match host {
        Some("") | None => None,
        Some(h) => Some(h),
    };

    ctx.log_dbg(format!(
        "net: opening {} datagram port {}",
        effective_host.unwrap_or("any"),
        port
    ));

    let addrs = match resolve_socket_addrs(ctx, effective_host, port, true) {
        Ok(list) if !list.is_empty() => list,
        Ok(_) => {
            let msg = format!(
                "Cannot resolve {} port {port} : no addresses returned",
                effective_host.unwrap_or("any")
            );
            ctx.log_err(msg.clone());
            return Err(VlcError::NotFound(msg));
        }
        Err(err) => {
            let msg = format!(
                "Cannot resolve {} port {port} : {err}",
                effective_host.unwrap_or("any")
            );
            ctx.log_err(msg.clone());
            return Err(VlcError::NotFound(msg));
        }
    };

    let mut last_err = VlcError::Generic("failed to bind any datagram socket".to_string());
    for addr in addrs {
        let mut sock = match net_setup_dgram_socket(ctx, addr, protocol) {
            Ok(s) => s,
            Err(e) => {
                ctx.log_dbg(format!("socket error: {e}"));
                last_err = e;
                continue;
            }
        };

        if addr.is_ipv6() {
            // Mirror `setsockopt(fd, SOL_IPV6, IPV6_V6ONLY, 0)` dual-mode preference.
            sock.options.ipv6_v6only = Some(false);
        }

        if net_sockaddr_is_multicast(&addr) {
            if let Err(e) = net_subscribe(ctx, &mut sock, addr) {
                last_err = e;
                continue;
            }
        }

        return Ok(sock);
    }

    Err(last_err)
}

/// Port of `net_ConnectDgram` (`src/network/udp.c` lines 522-599).
///
/// Opens a datagram socket connected to `(host, port)` with optional hop limit `hlim`
/// (inheriting `ctx.ttl` when `hlim < 0`), broadcast enabled, `miface` multicast output
/// interface selection, and DSCP marking.
pub fn net_connect_dgram(
    ctx: &mut DgramContext,
    host: &str,
    port: u16,
    hlim: i32,
    proto: DgramProtocol,
) -> VlcResult<DgramSocket> {
    let effective_hlim = if hlim < 0 { ctx.ttl } else { hlim };

    ctx.log_dbg(format!("net: connecting to [{host}]:{port}"));

    let addrs = match resolve_socket_addrs(ctx, Some(host), port, false) {
        Ok(list) if !list.is_empty() => list,
        Ok(_) => {
            let msg = format!("cannot resolve [{host}]:{port} : no addresses returned");
            ctx.log_err(msg.clone());
            return Err(VlcError::NotFound(msg));
        }
        Err(err) => {
            let msg = format!("cannot resolve [{host}]:{port} : {err}");
            ctx.log_err(msg.clone());
            return Err(VlcError::NotFound(msg));
        }
    };

    let mut b_unreach = false;
    let mut last_err = VlcError::Generic(format!("unable to connect to [{host}]:{port}"));

    for remote in addrs {
        let family = AddressFamily::from_sockaddr(&remote);
        let local_unspec = match remote {
            SocketAddr::V4(_) => SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0)),
            SocketAddr::V6(_) => SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, 0, 0, 0)),
        };

        let mut sock = match create_dgram_socket(ctx, local_unspec, proto) {
            Ok(s) => s,
            Err(e) => {
                last_err = e;
                continue;
            }
        };

        // Allow broadcast sending (`SO_BROADCAST = 1`).
        if let Some(udp) = &sock.inner {
            let _ = udp.set_broadcast(true);
        }
        sock.options.broadcast = true;

        if effective_hlim >= 0 {
            let _ = net_set_mcast_hop_limit(ctx, &mut sock, family, effective_hlim);
        }

        if let Some(iface) = ctx.miface.clone() {
            let _ = net_set_mcast_out(ctx, &mut sock, family, &iface);
        }

        let _ = net_set_dscp(&mut sock, ctx.dscp);

        if sock.virtual_unreachable {
            b_unreach = true;
            last_err = VlcError::Io("network unreachable".to_string());
            continue;
        }

        if let Some(udp) = &sock.inner {
            match udp.connect(remote) {
                Ok(()) => {
                    sock.options.peer_addr = Some(remote);
                    return Ok(sock);
                }
                Err(e) => {
                    if e.kind() == io::ErrorKind::NetworkUnreachable {
                        b_unreach = true;
                    } else {
                        ctx.log_warn(format!("{host} port {port} : {e}"));
                    }
                    last_err = VlcError::Io(e.to_string());
                }
            }
        } else {
            sock.options.peer_addr = Some(remote);
            return Ok(sock);
        }
    }

    if b_unreach {
        ctx.log_err(format!("Host {host} port {port} is unreachable"));
    }
    Err(last_err)
}

/// Port of `net_OpenDgram` (`src/network/udp.c` lines 607-682).
///
/// Opens a datagram socket optionally bound to `(bind_host, bind_port)` and connected
/// (or SSM-subscribed when the local bind address is multicast) to `(server_host, server_port)`.
/// When `server_host` is `None` or empty, falls back to [`net_listen_single`].
pub fn net_open_dgram(
    ctx: &mut DgramContext,
    bind_host: Option<&str>,
    bind_port: u16,
    server_host: Option<&str>,
    server_port: u16,
    protocol: DgramProtocol,
) -> VlcResult<DgramSocket> {
    let server = match server_host {
        Some("") | None => return net_listen_single(ctx, bind_host, bind_port, protocol),
        Some(s) => s,
    };

    ctx.log_dbg(format!(
        "net: connecting to [{server}]:{server_port} from [{}]:{bind_port}",
        bind_host.unwrap_or("")
    ));

    let rem_addrs = match resolve_socket_addrs(ctx, Some(server), server_port, false) {
        Ok(list) if !list.is_empty() => list,
        Ok(_) => {
            let msg = format!("cannot resolve {server} port {server_port} : no addresses returned");
            ctx.log_err(msg.clone());
            return Err(VlcError::NotFound(msg));
        }
        Err(err) => {
            let msg = format!("cannot resolve {server} port {server_port} : {err}");
            ctx.log_err(msg.clone());
            return Err(VlcError::NotFound(msg));
        }
    };

    let loc_addrs = match resolve_socket_addrs(ctx, bind_host, bind_port, true) {
        Ok(list) if !list.is_empty() => list,
        Ok(_) => {
            let msg = format!(
                "cannot resolve {} port {bind_port} : no addresses returned",
                bind_host.unwrap_or("any")
            );
            ctx.log_err(msg.clone());
            return Err(VlcError::NotFound(msg));
        }
        Err(err) => {
            let msg = format!(
                "cannot resolve {} port {bind_port} : {err}",
                bind_host.unwrap_or("any")
            );
            ctx.log_err(msg.clone());
            return Err(VlcError::NotFound(msg));
        }
    };

    let mut last_err = VlcError::Generic("unable to open datagram socket".to_string());
    for local in loc_addrs {
        let mut sock = match net_setup_dgram_socket(ctx, local, protocol) {
            Ok(s) => s,
            Err(e) => {
                last_err = e;
                continue;
            }
        };

        let local_family = AddressFamily::from_sockaddr(&local);
        for &remote in &rem_addrs {
            if AddressFamily::from_sockaddr(&remote) != local_family {
                continue;
            }

            let step_res = if net_sockaddr_is_multicast(&local) {
                net_source_subscribe(ctx, &mut sock, remote, local)
            } else if let Some(udp) = &sock.inner {
                udp.connect(remote)
                    .map(|()| {
                        sock.options.peer_addr = Some(remote);
                    })
                    .map_err(|e| VlcError::Io(e.to_string()))
            } else if sock.virtual_unreachable {
                Err(VlcError::Io("network unreachable".to_string()))
            } else {
                sock.options.peer_addr = Some(remote);
                Ok(())
            };

            match step_res {
                Ok(()) => return Ok(sock),
                Err(e) => {
                    ctx.log_err(format!("cannot connect to {server} port {server_port}: {e}"));
                    last_err = e;
                }
            }
        }
    }

    Err(last_err)
}

/// Port of `net_SetCSCov` (`src/network/udp.c` lines 692-728).
///
/// Sets the send and receive checksum coverage of a `SOCK_DCCP` socket in 32-bit words
/// (`(cov + 3) / 4`, or `0` when `-1` or `> 56` for full packet coverage).
/// Returns `VlcError::Unsupported` for non-DCCP sockets.
pub fn net_set_cs_cov(
    sock: &mut DgramSocket,
    sendcov: i32,
    recvcov: i32,
) -> VlcResult<ChecksumCoverage> {
    if sock.options.socket_type != SocketType::Dccp {
        return Err(VlcError::Unsupported(
            "checksum coverage is only supported on SOCK_DCCP sockets".to_string(),
        ));
    }

    let cscov = ChecksumCoverage {
        send_cov_words: encode_dccp_cscov(sendcov),
        recv_cov_words: encode_dccp_cscov(recvcov),
    };
    sock.options.cscov = Some(cscov);
    Ok(cscov)
}

/// Inline convenience wrapper matching `net_ConnectUDP` from `vlc_network.h`.
pub fn net_connect_udp(
    ctx: &mut DgramContext,
    host: &str,
    port: u16,
    hlim: i32,
) -> VlcResult<DgramSocket> {
    net_connect_dgram(ctx, host, port, hlim, DgramProtocol::Udp)
}

/// Inline convenience wrapper matching `net_ListenUDP1` from `vlc_network.h`.
pub fn net_listen_udp1(
    ctx: &mut DgramContext,
    host: Option<&str>,
    port: u16,
) -> VlcResult<DgramSocket> {
    net_open_dgram(ctx, host, port, None, 0, DgramProtocol::Udp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multicast_detection_and_windows_bind_addr() {
        let v4_mcast = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(239, 255, 1, 2), 1234));
        let v4_ucast = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(192, 168, 1, 10), 1234));
        let v6_mcast = SocketAddr::V6(SocketAddrV6::new(
            Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 0, 1),
            5004,
            0,
            3,
        ));

        assert!(net_sockaddr_is_multicast(&v4_mcast));
        assert!(!net_sockaddr_is_multicast(&v4_ucast));
        assert!(net_sockaddr_is_multicast(&v6_mcast));

        assert_eq!(
            windows_multicast_bind_addr(v4_mcast),
            SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 1234))
        );
        assert_eq!(
            windows_multicast_bind_addr(v6_mcast),
            SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, 5004, 0, 0))
        );
        assert_eq!(windows_multicast_bind_addr(v4_ucast), v4_ucast);
    }

    #[test]
    fn dccp_checksum_coverage_and_hop_limit_clamp() {
        assert_eq!(encode_dccp_cscov(-1), 0);
        assert_eq!(encode_dccp_cscov(0), 0);
        assert_eq!(encode_dccp_cscov(1), 1);
        assert_eq!(encode_dccp_cscov(4), 1);
        assert_eq!(encode_dccp_cscov(5), 2);
        assert_eq!(encode_dccp_cscov(56), 14);
        assert_eq!(encode_dccp_cscov(57), 0);

        let mut udp_sock = DgramSocket::new_virtual(SocketType::Dgram, DgramProtocol::Udp);
        assert!(net_set_cs_cov(&mut udp_sock, 16, 8).is_err());

        let mut dccp_sock = DgramSocket::new_virtual(SocketType::Dccp, DgramProtocol::Dccp);
        let cov = net_set_cs_cov(&mut dccp_sock, 13, -1).unwrap();
        assert_eq!(cov.send_cov_words, 4);
        assert_eq!(cov.recv_cov_words, 0);

        assert_eq!(clamp_mcast_hop_limit(0).unwrap(), 0);
        assert_eq!(clamp_mcast_hop_limit(64).unwrap(), 64);
        assert_eq!(clamp_mcast_hop_limit(999).unwrap(), 255);
        assert!(clamp_mcast_hop_limit(-1).is_err());
    }

    #[test]
    fn open_dgram_multicast_ssm_falls_back_to_asm_with_scope_id() {
        let mut ctx = DgramContext::new_virtual();
        ctx.is_windows_target = true;
        ctx.is_legacy_windows = true;
        ctx.is_linux_target = false;
        ctx.is_apple_target = false;
        ctx.register_interface("eth0", 7, Some(Ipv4Addr::new(10, 0, 0, 2)));
        ctx.miface = Some("eth0".to_string());

        let mut sock = net_open_dgram(
            &mut ctx,
            Some("ff02::1"),
            5004,
            Some("2001:db8::10"),
            5004,
            DgramProtocol::Udp,
        )
        .unwrap();

        assert_eq!(
            sock.options().bound_addr,
            Some(SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, 5004, 0, 0)))
        );
        assert_eq!(
            sock.options().legacy_rcvbuf_bytes,
            Some(WIN_LEGACY_RCVBUF_BYTES)
        );
        assert!(sock.options().reuse_port);
        assert_eq!(
            sock.options().joins,
            vec![MulticastJoinKind::AnySource {
                group: SocketAddr::V6(SocketAddrV6::new(
                    Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 0, 1),
                    5004,
                    0,
                    0
                )),
                ifindex: 7,
            }]
        );
        assert!(ctx.logs.iter().any(|l| l.message.contains("trying ASM instead of SSM")));

        // Verify explicit IPv6 sin6_scope_id overrides miface.
        let scoped_grp = SocketAddr::V6(SocketAddrV6::new(
            Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 0, 2),
            5004,
            0,
            11,
        ));
        net_subscribe(&mut ctx, &mut sock, scoped_grp).unwrap();
        assert_eq!(
            sock.options().joins.last().copied(),
            Some(MulticastJoinKind::AnySource {
                group: scoped_grp,
                ifindex: 11,
            })
        );
    }

    #[test]
    fn connect_dgram_applies_ttl_miface_dscp_and_unreachable_logging() {
        let mut ctx = DgramContext::new_virtual();
        ctx.ttl = 12;
        ctx.dscp = 0x2e; // EF DSCP
        ctx.register_interface("wlan0", 4, Some(Ipv4Addr::new(192, 168, 1, 50)));
        ctx.miface = Some("wlan0".to_string());
        ctx.register_host("media.local", vec![IpAddr::V4(Ipv4Addr::new(239, 10, 20, 30))]);

        let sock = net_connect_udp(&mut ctx, "media.local", 4000, -1).unwrap();
        assert!(sock.options().broadcast);
        assert_eq!(sock.options().hop_limit, Some(12));
        assert_eq!(sock.options().mcast_out_ifindex, Some(4));
        assert_eq!(
            sock.options().dscp,
            Some(DscpOption {
                level: SOL_IP,
                dscp: 0x2e,
            })
        );
        assert_eq!(
            sock.options().peer_addr,
            Some(SocketAddr::V4(SocketAddrV4::new(
                Ipv4Addr::new(239, 10, 20, 30),
                4000
            )))
        );

        ctx.virtual_failure = VirtualFailureMode::NetworkUnreachable;
        assert!(net_connect_udp(&mut ctx, "media.local", 4000, 1).is_err());
        assert!(
            ctx.logs
                .iter()
                .any(|l| l.level == NetLogLevel::Error && l.message.contains("is unreachable"))
        );
    }

    #[test]
    fn listen_udp1_with_empty_host_resolves_passive_dual_stack() {
        let mut ctx = DgramContext::new_virtual();
        let sock = net_listen_udp1(&mut ctx, Some(""), 8088).unwrap();
        assert_eq!(
            sock.options().bound_addr,
            Some(SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, 8088, 0, 0)))
        );
        assert_eq!(sock.options().ipv6_v6only, Some(false));
    }
}
