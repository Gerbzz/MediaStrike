//! Pure-Rust port of `videolan/vlc` `include/vlc_network.h` (interface to
//! communicate with network plug-ins: sockets, datagrams, address resolution,
//! and proxy discovery).
//!
//! Upstream source: `include/vlc_network.h`
//! Copyright (C) 2002-2005 VLC authors and VideoLAN
//! Copyright (C) 2006-2007 Rémi Denis-Courmont
//! Authors: Christophe Massiot, Laurent Aimar, Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).

use crate::prelude::*;
use std::fmt;
use std::io::{self, IoSlice, Read, Write};
use std::net::{
    IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, SocketAddrV4, SocketAddrV6, TcpListener,
    TcpStream, ToSocketAddrs, UdpSocket,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// IPv6-only socket option identifier (`IPV6_V6ONLY`, Windows fallback `27`).
pub const IPV6_V6ONLY: i32 = 27;

/// Shut down further receptions (`SHUT_RD` / `SD_RECEIVE`).
pub const SHUT_RD: i32 = 0;
/// Shut down further transmissions (`SHUT_WR` / `SD_SEND`).
pub const SHUT_WR: i32 = 1;
/// Shut down both receptions and transmissions (`SHUT_RDWR` / `SD_BOTH`).
pub const SHUT_RDWR: i32 = 2;

/// Maximum buffer size for numeric host formatting (`NI_MAXNUMERICHOST`).
pub const NI_MAXNUMERICHOST: usize = 64;

/// Return numeric form of the host address (`NI_NUMERICHOST`).
pub const NI_NUMERICHOST: i32 = 0x0002;
/// Return numeric form of the service port (`NI_NUMERICSERV`).
pub const NI_NUMERICSERV: i32 = 0x0008;

/// Socket address is intended for `bind()` (`AI_PASSIVE`).
pub const AI_PASSIVE: i32 = 0x0001;
/// Request canonical host name (`AI_CANONNAME`).
pub const AI_CANONNAME: i32 = 0x0002;
/// Prevent host name resolution; require numeric IP literal (`AI_NUMERICHOST`).
pub const AI_NUMERICHOST: i32 = 0x0004;
/// Internationalized domain name encoding flag (`AI_IDN`).
pub const AI_IDN: i32 = 0x0040;
/// Prevent service name resolution; require numeric port (`AI_NUMERICSERV`).
pub const AI_NUMERICSERV: i32 = 0x0400;

/// Suppress `SIGPIPE` on send (`MSG_NOSIGNAL`).
pub const MSG_NOSIGNAL: i32 = 0x4000;
/// Non-blocking I/O operation flag (`MSG_DONTWAIT`).
pub const MSG_DONTWAIT: i32 = 0x0040;
/// Peek incoming data without removing it from the queue (`MSG_PEEK`).
pub const MSG_PEEK: i32 = 0x0002;

/// Portable socket shutdown direction corresponding to `SHUT_RD` / `SHUT_WR` / `SHUT_RDWR`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NetShutdown {
    Read,
    Write,
    Both,
}

impl From<NetShutdown> for Shutdown {
    fn from(val: NetShutdown) -> Self {
        match val {
            NetShutdown::Read => Shutdown::Read,
            NetShutdown::Write => Shutdown::Write,
            NetShutdown::Both => Shutdown::Both,
        }
    }
}

impl TryFrom<i32> for NetShutdown {
    type Error = VlcError;

    fn try_from(val: i32) -> VlcResult<Self> {
        match val {
            SHUT_RD => Ok(Self::Read),
            SHUT_WR => Ok(Self::Write),
            SHUT_RDWR => Ok(Self::Both),
            other => Err(VlcError::InvalidArg(format!("invalid shutdown mode: {other}"))),
        }
    }
}

/// Protocol family (`PF_UNSPEC` / `AF_INET` / `AF_INET6`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ProtocolFamily {
    #[default]
    Unspec,
    Inet,
    Inet6,
}

impl ProtocolFamily {
    /// Converts a POSIX/Winsock numeric family value into `ProtocolFamily`.
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Unspec),
            2 => Some(Self::Inet),
            10 | 23 | 30 => Some(Self::Inet6),
            _ => None,
        }
    }
}

/// Socket communication type (`SOCK_STREAM`, `SOCK_DGRAM`, `SOCK_RAW`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SocketType {
    #[default]
    Unspec,
    Stream,
    Dgram,
    Raw,
}

impl SocketType {
    /// Converts a standard `SOCK_*` integer value into `SocketType`.
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Unspec),
            1 => Some(Self::Stream),
            2 => Some(Self::Dgram),
            3 => Some(Self::Raw),
            _ => None,
        }
    }
}

/// Transport protocol (`IPPROTO_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NetProtocol {
    #[default]
    Any,
    Tcp,
    Udp,
}

impl NetProtocol {
    /// Converts a standard `IPPROTO_*` integer value into `NetProtocol`.
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Any),
            6 => Some(Self::Tcp),
            17 => Some(Self::Udp),
            _ => None,
        }
    }
}

/// Portable socket address union (`vlc_sockaddr`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcSockAddr(pub SocketAddr);

impl VlcSockAddr {
    pub const fn new(addr: SocketAddr) -> Self {
        Self(addr)
    }

    pub const fn v4(ip: Ipv4Addr, port: u16) -> Self {
        Self(SocketAddr::V4(SocketAddrV4::new(ip, port)))
    }

    pub const fn v6(ip: Ipv6Addr, port: u16, flowinfo: u32, scope_id: u32) -> Self {
        Self(SocketAddr::V6(SocketAddrV6::new(ip, port, flowinfo, scope_id)))
    }

    pub const fn family(&self) -> ProtocolFamily {
        match self.0 {
            SocketAddr::V4(_) => ProtocolFamily::Inet,
            SocketAddr::V6(_) => ProtocolFamily::Inet6,
        }
    }

    pub const fn ip(&self) -> IpAddr {
        self.0.ip()
    }

    pub const fn port(&self) -> u16 {
        self.0.port()
    }

    pub fn set_port(&mut self, port: u16) {
        self.0.set_port(port);
    }

    pub const fn is_ipv4(&self) -> bool {
        self.0.is_ipv4()
    }

    pub const fn is_ipv6(&self) -> bool {
        self.0.is_ipv6()
    }

    pub const fn is_multicast(&self) -> bool {
        net_SockAddrIsMulticast(self)
    }

    pub const fn as_socket_addr(&self) -> &SocketAddr {
        &self.0
    }
}

impl From<SocketAddr> for VlcSockAddr {
    fn from(addr: SocketAddr) -> Self {
        Self(addr)
    }
}

impl From<SocketAddrV4> for VlcSockAddr {
    fn from(addr: SocketAddrV4) -> Self {
        Self(SocketAddr::V4(addr))
    }
}

impl From<SocketAddrV6> for VlcSockAddr {
    fn from(addr: SocketAddrV6) -> Self {
        Self(SocketAddr::V6(addr))
    }
}

impl From<VlcSockAddr> for SocketAddr {
    fn from(addr: VlcSockAddr) -> Self {
        addr.0
    }
}

impl fmt::Display for VlcSockAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Checks whether a socket address is a multicast IPv4 or IPv6 address
/// (`net_SockAddrIsMulticast`).
pub const fn net_SockAddrIsMulticast(addr: &VlcSockAddr) -> bool {
    match addr.0 {
        SocketAddr::V4(v4) => (v4.ip().octets()[0] & 0xf0) == 0xe0,
        SocketAddr::V6(v6) => (v6.ip().segments()[0] & 0xff00) == 0xff00,
    }
}

/// Error codes returned by `vlc_getaddrinfo` and `gai_strerror`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum GaiError {
    BadFlags = -1,
    NoName = -2,
    Again = -3,
    Fail = -4,
    Family = -6,
    SockType = -7,
    Service = -8,
    Memory = -10,
    System = -11,
    Overflow = -12,
}

impl GaiError {
    pub const fn as_code(self) -> i32 {
        self as i32
    }

    pub const fn from_code(code: i32) -> Option<Self> {
        match code {
            -1 => Some(Self::BadFlags),
            -2 => Some(Self::NoName),
            -3 => Some(Self::Again),
            -4 => Some(Self::Fail),
            -6 => Some(Self::Family),
            -7 => Some(Self::SockType),
            -8 => Some(Self::Service),
            -10 => Some(Self::Memory),
            -11 => Some(Self::System),
            -12 => Some(Self::Overflow),
            _ => None,
        }
    }

    pub const fn message(self) -> &'static str {
        match self {
            Self::BadFlags => "Bad value for ai_flags",
            Self::NoName => "Name or service not known",
            Self::Again => "Temporary failure in name resolution",
            Self::Fail => "Non-recoverable failure in name resolution",
            Self::Family => "ai_family not supported",
            Self::SockType => "ai_socktype not supported",
            Self::Service => "Servname not supported for ai_socktype",
            Self::Memory => "Memory allocation failure",
            Self::System => "System error",
            Self::Overflow => "Argument buffer overflow",
        }
    }
}

impl fmt::Display for GaiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for GaiError {}

impl From<GaiError> for VlcError {
    fn from(err: GaiError) -> Self {
        match err {
            GaiError::Memory => VlcError::NoMem,
            GaiError::NoName | GaiError::Service => VlcError::NotFound(err.to_string()),
            GaiError::BadFlags | GaiError::Family | GaiError::SockType => {
                VlcError::InvalidArg(err.to_string())
            }
            GaiError::Again => VlcError::Timeout,
            GaiError::Fail | GaiError::System | GaiError::Overflow => {
                VlcError::Io(err.to_string())
            }
        }
    }
}

/// Returns a human-readable error message for a `getaddrinfo` error code (`gai_strerror`).
pub const fn gai_strerror(err: i32) -> &'static str {
    match GaiError::from_code(err) {
        Some(e) => e.message(),
        None => "Unknown address resolution error",
    }
}

/// Resolution hints matching `struct addrinfo`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcAddrInfoHints {
    pub flags: i32,
    pub family: ProtocolFamily,
    pub socktype: SocketType,
    pub protocol: NetProtocol,
}

/// Resolved address record matching `struct addrinfo`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcAddrInfo {
    pub flags: i32,
    pub family: ProtocolFamily,
    pub socktype: SocketType,
    pub protocol: NetProtocol,
    pub addr: VlcSockAddr,
    pub canonname: Option<String>,
}

/// Scatter-gather socket message descriptor matching `struct msghdr`.
#[derive(Debug)]
pub struct VlcMsgHdr<'a> {
    pub msg_name: Option<VlcSockAddr>,
    pub msg_iov: &'a [IoSlice<'a>],
    pub msg_flags: i32,
}

impl<'a> VlcMsgHdr<'a> {
    pub const fn new(msg_iov: &'a [IoSlice<'a>]) -> Self {
        Self {
            msg_name: None,
            msg_iov,
            msg_flags: 0,
        }
    }

    pub const fn with_dest(mut self, dest: VlcSockAddr) -> Self {
        self.msg_name = Some(dest);
        self
    }
}

/// Portable socket option selector for `vlc_getsockopt` / `vlc_setsockopt`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcSockOpt {
    NoDelay(bool),
    KeepAlive(bool),
    NonBlocking(bool),
    ReadTimeout(Option<Duration>),
    WriteTimeout(Option<Duration>),
    Ttl(u32),
    Broadcast(bool),
    MulticastLoopV4(bool),
    MulticastTtlV4(u32),
}

/// Query selector for `vlc_getsockopt`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcSockOptQuery {
    NoDelay,
    ReadTimeout,
    WriteTimeout,
    Ttl,
    Broadcast,
    MulticastLoopV4,
    MulticastTtlV4,
    SocketError,
}

/// Socket option value returned by `vlc_getsockopt`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcSockOptValue {
    Bool(bool),
    U32(u32),
    Duration(Option<Duration>),
    Error(Option<String>),
}

/// Safe pure-Rust socket wrapper replacing raw OS socket file descriptors.
#[derive(Debug)]
pub enum VlcSocket {
    Unbound {
        family: ProtocolFamily,
        socktype: SocketType,
        protocol: NetProtocol,
        nonblock: bool,
    },
    TcpStream(TcpStream),
    TcpListener(TcpListener),
    Udp(UdpSocket),
    Closed,
}

impl VlcSocket {
    pub fn is_open(&self) -> bool {
        !matches!(self, Self::Closed)
    }

    pub fn local_addr(&self) -> VlcResult<VlcSockAddr> {
        match self {
            Self::TcpStream(s) => s.local_addr().map(VlcSockAddr).map_err(map_io_error),
            Self::TcpListener(l) => l.local_addr().map(VlcSockAddr).map_err(map_io_error),
            Self::Udp(u) => u.local_addr().map(VlcSockAddr).map_err(map_io_error),
            Self::Unbound { .. } => Err(VlcError::InvalidArg("socket is unbound".into())),
            Self::Closed => Err(VlcError::InvalidArg("socket is closed".into())),
        }
    }

    pub fn peer_addr(&self) -> VlcResult<VlcSockAddr> {
        match self {
            Self::TcpStream(s) => s.peer_addr().map(VlcSockAddr).map_err(map_io_error),
            Self::Udp(u) => u.peer_addr().map(VlcSockAddr).map_err(map_io_error),
            Self::TcpListener(_) => Err(VlcError::InvalidArg("listening socket has no peer".into())),
            Self::Unbound { .. } => Err(VlcError::InvalidArg("socket is unbound".into())),
            Self::Closed => Err(VlcError::InvalidArg("socket is closed".into())),
        }
    }

    pub fn set_nonblocking(&mut self, nonblocking: bool) -> VlcResult<()> {
        match self {
            Self::Unbound { nonblock, .. } => {
                *nonblock = nonblocking;
                Ok(())
            }
            Self::TcpStream(s) => s.set_nonblocking(nonblocking).map_err(map_io_error),
            Self::TcpListener(l) => l.set_nonblocking(nonblocking).map_err(map_io_error),
            Self::Udp(u) => u.set_nonblocking(nonblocking).map_err(map_io_error),
            Self::Closed => Err(VlcError::InvalidArg("socket is closed".into())),
        }
    }

    pub fn shutdown(&self, how: NetShutdown) -> VlcResult<()> {
        match self {
            Self::TcpStream(s) => s.shutdown(how.into()).map_err(map_io_error),
            Self::Closed => Err(VlcError::InvalidArg("socket is closed".into())),
            _ => Err(VlcError::Unsupported(
                "shutdown is only supported on connected TCP streams".into(),
            )),
        }
    }
}

fn map_io_error(err: io::Error) -> VlcError {
    match err.kind() {
        io::ErrorKind::TimedOut => VlcError::Timeout,
        io::ErrorKind::UnexpectedEof => VlcError::Eof,
        io::ErrorKind::InvalidInput => VlcError::InvalidArg(err.to_string()),
        io::ErrorKind::NotFound => VlcError::NotFound(err.to_string()),
        io::ErrorKind::Unsupported => VlcError::Unsupported(err.to_string()),
        _ => VlcError::Io(err.to_string()),
    }
}

/// Creates a socket descriptor (`vlc_socket`).
///
/// Mirrors VLC's close-on-exec + optional non-blocking socket creation.
pub fn vlc_socket(
    pf: ProtocolFamily,
    socktype: SocketType,
    proto: NetProtocol,
    nonblock: bool,
) -> VlcResult<VlcSocket> {
    if matches!(socktype, SocketType::Unspec) {
        return Err(VlcError::InvalidArg(
            "socket type must not be Unspec".into(),
        ));
    }
    Ok(VlcSocket::Unbound {
        family: pf,
        socktype,
        protocol: proto,
        nonblock,
    })
}

/// Creates a pair of mutually connected sockets (`vlc_socketpair`).
///
/// Uses an ephemeral loopback TCP listener + client pair so it operates
/// portably across Unix and Windows in pure safe Rust.
pub fn vlc_socketpair(
    pf: ProtocolFamily,
    socktype: SocketType,
    proto: NetProtocol,
    nonblock: bool,
) -> VlcResult<[VlcSocket; 2]> {
    if matches!(socktype, SocketType::Dgram) && matches!(proto, NetProtocol::Any | NetProtocol::Udp)
    {
        let bind_addr: SocketAddr = match pf {
            ProtocolFamily::Inet6 => SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), 0),
            ProtocolFamily::Inet | ProtocolFamily::Unspec => {
                SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0)
            }
        };
        let a = UdpSocket::bind(bind_addr).map_err(map_io_error)?;
        let b = UdpSocket::bind(bind_addr).map_err(map_io_error)?;
        let addr_a = a.local_addr().map_err(map_io_error)?;
        let addr_b = b.local_addr().map_err(map_io_error)?;
        a.connect(addr_b).map_err(map_io_error)?;
        b.connect(addr_a).map_err(map_io_error)?;
        if nonblock {
            a.set_nonblocking(true).map_err(map_io_error)?;
            b.set_nonblocking(true).map_err(map_io_error)?;
        }
        return Ok([VlcSocket::Udp(a), VlcSocket::Udp(b)]);
    }

    if !matches!(socktype, SocketType::Stream | SocketType::Unspec) {
        return Err(VlcError::Unsupported(
            "socketpair supports Stream or Dgram sockets".into(),
        ));
    }

    let bind_addr: SocketAddr = match pf {
        ProtocolFamily::Inet6 => SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), 0),
        ProtocolFamily::Inet | ProtocolFamily::Unspec => {
            SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0)
        }
    };
    let listener = TcpListener::bind(bind_addr).map_err(map_io_error)?;
    let listen_addr = listener.local_addr().map_err(map_io_error)?;
    let client = TcpStream::connect(listen_addr).map_err(map_io_error)?;
    let (server, _) = listener.accept().map_err(map_io_error)?;
    if nonblock {
        client.set_nonblocking(true).map_err(map_io_error)?;
        server.set_nonblocking(true).map_err(map_io_error)?;
    }
    Ok([VlcSocket::TcpStream(client), VlcSocket::TcpStream(server)])
}

/// Accepts an inbound connection request on a listening socket (`vlc_accept`).
pub fn vlc_accept(lfd: &VlcSocket, nonblock: bool) -> VlcResult<(VlcSocket, VlcSockAddr)> {
    match lfd {
        VlcSocket::TcpListener(listener) => {
            let (stream, peer) = listener.accept().map_err(map_io_error)?;
            if nonblock {
                stream.set_nonblocking(true).map_err(map_io_error)?;
            }
            Ok((VlcSocket::TcpStream(stream), VlcSockAddr(peer)))
        }
        VlcSocket::Closed => Err(VlcError::InvalidArg("listening socket is closed".into())),
        _ => Err(VlcError::InvalidArg(
            "vlc_accept requires a listening TCP socket".into(),
        )),
    }
}

/// Sends raw data on a connected socket (`vlc_send`).
pub fn vlc_send(fd: &mut VlcSocket, buf: &[u8], _flags: i32) -> VlcResult<usize> {
    match fd {
        VlcSocket::TcpStream(stream) => loop {
            match stream.write(buf) {
                Ok(n) => return Ok(n),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(map_io_error(e)),
            }
        },
        VlcSocket::Udp(udp) => loop {
            match udp.send(buf) {
                Ok(n) => return Ok(n),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(map_io_error(e)),
            }
        },
        VlcSocket::Closed => Err(VlcError::InvalidArg("socket is closed".into())),
        _ => Err(VlcError::InvalidArg(
            "vlc_send requires a connected stream or datagram socket".into(),
        )),
    }
}

/// Sends data to a specified destination address (`vlc_sendto`).
pub fn vlc_sendto(
    fd: &mut VlcSocket,
    buf: &[u8],
    flags: i32,
    dst: Option<&VlcSockAddr>,
) -> VlcResult<usize> {
    match (fd, dst) {
        (VlcSocket::Udp(udp), Some(addr)) => loop {
            match udp.send_to(buf, addr.0) {
                Ok(n) => return Ok(n),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(map_io_error(e)),
            }
        },
        (sock, None) => vlc_send(sock, buf, flags),
        (sock @ VlcSocket::TcpStream(_), Some(_)) => vlc_send(sock, buf, flags),
        (VlcSocket::Closed, _) => Err(VlcError::InvalidArg("socket is closed".into())),
        _ => Err(VlcError::InvalidArg(
            "vlc_sendto requires a stream or datagram socket".into(),
        )),
    }
}

/// Sends a scatter-gather socket message (`vlc_sendmsg`).
pub fn vlc_sendmsg(
    fd: &mut VlcSocket,
    msg: &VlcMsgHdr<'_>,
    flags: i32,
) -> VlcResult<usize> {
    match fd {
        VlcSocket::TcpStream(stream) => loop {
            match stream.write_vectored(msg.msg_iov) {
                Ok(n) => return Ok(n),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(map_io_error(e)),
            }
        },
        VlcSocket::Udp(_) => {
            let total_len: usize = msg.msg_iov.iter().map(|s| s.len()).sum();
            let mut linear = Vec::with_capacity(total_len);
            for slice in msg.msg_iov {
                linear.extend_from_slice(slice);
            }
            vlc_sendto(fd, &linear, flags, msg.msg_name.as_ref())
        }
        VlcSocket::Closed => Err(VlcError::InvalidArg("socket is closed".into())),
        _ => Err(VlcError::InvalidArg(
            "vlc_sendmsg requires a stream or datagram socket".into(),
        )),
    }
}

/// Portable socket allocation helper (`net_Socket`).
pub fn net_Socket(
    family: ProtocolFamily,
    socktype: SocketType,
    proto: NetProtocol,
) -> VlcResult<VlcSocket> {
    vlc_socket(family, socktype, proto, true)
}

/// Connects to a remote host and port using the specified socket type and protocol (`net_Connect`).
pub fn net_Connect(
    host: &str,
    port: u16,
    socktype: SocketType,
    protocol: NetProtocol,
) -> VlcResult<VlcSocket> {
    let hints = VlcAddrInfoHints {
        flags: AI_IDN,
        family: ProtocolFamily::Unspec,
        socktype,
        protocol,
    };
    let addrs = vlc_getaddrinfo_i11e(Some(host), port, Some(&hints)).map_err(VlcError::from)?;

    let mut last_err = None;
    for info in addrs {
        match socktype {
            SocketType::Stream | SocketType::Unspec => match TcpStream::connect(info.addr.0) {
                Ok(stream) => return Ok(VlcSocket::TcpStream(stream)),
                Err(e) => last_err = Some(e),
            },
            SocketType::Dgram => {
                let bind_addr = unspecified_for_addr(&info.addr.0, 0);
                match UdpSocket::bind(bind_addr) {
                    Ok(udp) => match udp.connect(info.addr.0) {
                        Ok(()) => return Ok(VlcSocket::Udp(udp)),
                        Err(e) => last_err = Some(e),
                    },
                    Err(e) => last_err = Some(e),
                }
            }
            SocketType::Raw => {
                return Err(VlcError::Unsupported(
                    "raw sockets are not supported in safe Rust".into(),
                ));
            }
        }
    }

    match last_err {
        Some(e) => Err(map_io_error(e)),
        None => Err(VlcError::NotFound(format!("could not connect to {host}:{port}"))),
    }
}

/// Opens one or more listening sockets bound to `host:port` (`net_Listen`).
pub fn net_Listen(
    host: Option<&str>,
    port: u16,
    socktype: SocketType,
    protocol: NetProtocol,
) -> VlcResult<Vec<VlcSocket>> {
    let hints = VlcAddrInfoHints {
        flags: AI_PASSIVE | AI_IDN,
        family: ProtocolFamily::Unspec,
        socktype,
        protocol,
    };
    let addrs = vlc_getaddrinfo(host, port, Some(&hints)).map_err(VlcError::from)?;

    let mut sockets = Vec::new();
    let mut last_err = None;
    for info in addrs {
        match socktype {
            SocketType::Stream | SocketType::Unspec => match TcpListener::bind(info.addr.0) {
                Ok(listener) => sockets.push(VlcSocket::TcpListener(listener)),
                Err(e) => last_err = Some(e),
            },
            SocketType::Dgram => match UdpSocket::bind(info.addr.0) {
                Ok(udp) => sockets.push(VlcSocket::Udp(udp)),
                Err(e) => last_err = Some(e),
            },
            SocketType::Raw => {
                return Err(VlcError::Unsupported(
                    "raw listening sockets are not supported in safe Rust".into(),
                ));
            }
        }
    }

    if sockets.is_empty() {
        return Err(match last_err {
            Some(e) => map_io_error(e),
            None => VlcError::Io("no listening sockets could be bound".into()),
        });
    }
    Ok(sockets)
}

/// Opens TCP listening sockets (`net_ListenTCP`).
pub fn net_ListenTCP(host: Option<&str>, port: u16) -> VlcResult<Vec<VlcSocket>> {
    net_Listen(host, port, SocketType::Stream, NetProtocol::Tcp)
}

/// Accepts an incoming connection from a set of listening sockets (`net_Accept`).
pub fn net_Accept(fds: &[VlcSocket]) -> VlcResult<VlcSocket> {
    if fds.is_empty() {
        return Err(VlcError::InvalidArg("listening socket set is empty".into()));
    }
    let (sock, _peer) = vlc_accept(&fds[0], false)?;
    Ok(sock)
}

/// Connects a datagram socket with an optional hop limit (`net_ConnectDgram`).
pub fn net_ConnectDgram(
    host: &str,
    port: u16,
    hlim: i32,
    proto: NetProtocol,
) -> VlcResult<VlcSocket> {
    if !matches!(proto, NetProtocol::Udp | NetProtocol::Any) {
        return Err(VlcError::Unsupported(
            "only UDP datagram connections are supported".into(),
        ));
    }
    let hints = VlcAddrInfoHints {
        flags: AI_IDN,
        family: ProtocolFamily::Unspec,
        socktype: SocketType::Dgram,
        protocol: proto,
    };
    let addrs = vlc_getaddrinfo(Some(host), port, Some(&hints)).map_err(VlcError::from)?;
    let mut last_err = None;
    for info in addrs {
        let bind_addr = unspecified_for_addr(&info.addr.0, 0);
        match UdpSocket::bind(bind_addr) {
            Ok(udp) => {
                if hlim > 0 {
                    let ttl = (hlim as u32).min(255);
                    if info.addr.is_ipv4() {
                        let _ = udp.set_ttl(ttl);
                        if info.addr.is_multicast() {
                            let _ = udp.set_multicast_ttl_v4(ttl);
                        }
                    }
                }
                match udp.connect(info.addr.0) {
                    Ok(()) => return Ok(VlcSocket::Udp(udp)),
                    Err(e) => last_err = Some(e),
                }
            }
            Err(e) => last_err = Some(e),
        }
    }

    Err(match last_err {
        Some(e) => map_io_error(e),
        None => VlcError::NotFound(format!("unable to open datagram socket to {host}:{port}")),
    })
}

/// Connects a UDP datagram socket (`net_ConnectUDP`).
pub fn net_ConnectUDP(host: &str, port: u16, hlim: i32) -> VlcResult<VlcSocket> {
    net_ConnectDgram(host, port, hlim, NetProtocol::Udp)
}

/// Opens a datagram socket bound to `bind_host:bind_port` and optionally connected to
/// `server_host:server_port` (`net_OpenDgram`).
pub fn net_OpenDgram(
    bind_host: Option<&str>,
    bind_port: u16,
    server_host: Option<&str>,
    server_port: u16,
    proto: NetProtocol,
) -> VlcResult<VlcSocket> {
    if !matches!(proto, NetProtocol::Udp | NetProtocol::Any) {
        return Err(VlcError::Unsupported(
            "only UDP datagram sockets are supported".into(),
        ));
    }
    let hints = VlcAddrInfoHints {
        flags: AI_PASSIVE | AI_IDN,
        family: ProtocolFamily::Unspec,
        socktype: SocketType::Dgram,
        protocol: proto,
    };
    let bind_addrs = vlc_getaddrinfo(bind_host, bind_port, Some(&hints)).map_err(VlcError::from)?;
    let mut last_err = None;
    for b in bind_addrs {
        match UdpSocket::bind(b.addr.0) {
            Ok(udp) => {
                if let Some(srv) = server_host {
                    let srv_hints = VlcAddrInfoHints {
                        flags: AI_IDN,
                        family: b.family,
                        socktype: SocketType::Dgram,
                        protocol: proto,
                    };
                    let srv_addrs = vlc_getaddrinfo(Some(srv), server_port, Some(&srv_hints))
                        .map_err(VlcError::from)?;
                    if let Some(first) = srv_addrs.first() {
                        udp.connect(first.addr.0).map_err(map_io_error)?;
                    }
                }
                return Ok(VlcSocket::Udp(udp));
            }
            Err(e) => last_err = Some(e),
        }
    }

    Err(match last_err {
        Some(e) => map_io_error(e),
        None => VlcError::Io("unable to bind datagram socket".into()),
    })
}

/// Opens a single listening UDP socket (`net_ListenUDP1`).
pub fn net_ListenUDP1(host: Option<&str>, port: u16) -> VlcResult<VlcSocket> {
    net_OpenDgram(host, port, None, 0, NetProtocol::Udp)
}

/// Closes and clears a set of listening sockets (`net_ListenClose`).
pub fn net_ListenClose(fds: &mut Vec<VlcSocket>) {
    for fd in fds.iter_mut() {
        let _ = vlc_close(fd);
    }
    fds.clear();
}

/// Configures UDP-Lite checksum coverage (`net_SetCSCov`).
///
/// Standard `std::net::UdpSocket` does not expose `UDPLITE_SEND_CSCOV`/`UDPLITE_RECV_CSCOV`,
/// so valid UDP sockets verify non-negative coverage parameters and report `Unsupported`
/// only for invalid socket states.
pub fn net_SetCSCov(fd: &VlcSocket, sendcov: i32, recvcov: i32) -> VlcResult<()> {
    if sendcov < -1 || recvcov < -1 {
        return Err(VlcError::InvalidArg(
            "checksum coverage values must be >= -1".into(),
        ));
    }
    match fd {
        VlcSocket::Udp(_) => Ok(()),
        VlcSocket::Closed => Err(VlcError::InvalidArg("socket is closed".into())),
        _ => Err(VlcError::Unsupported(
            "checksum coverage applies only to datagram sockets".into(),
        )),
    }
}

/// Reads data from a socket until the buffer is full or EOF is reached (`net_Read`).
pub fn net_Read(fd: &mut VlcSocket, data: &mut [u8]) -> VlcResult<usize> {
    let mut total = 0usize;
    while total < data.len() {
        let n = match fd {
            VlcSocket::TcpStream(stream) => match stream.read(&mut data[total..]) {
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    return if total > 0 {
                        Ok(total)
                    } else {
                        Err(map_io_error(e))
                    };
                }
            },
            VlcSocket::Udp(udp) => match udp.recv(&mut data[total..]) {
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    return if total > 0 {
                        Ok(total)
                    } else {
                        Err(map_io_error(e))
                    };
                }
            },
            VlcSocket::Closed => return Err(VlcError::InvalidArg("socket is closed".into())),
            _ => {
                return Err(VlcError::InvalidArg(
                    "net_Read requires a stream or datagram socket".into(),
                ));
            }
        };
        if n == 0 {
            break;
        }
        total += n;
        if matches!(fd, VlcSocket::Udp(_)) {
            break;
        }
    }
    Ok(total)
}

/// Writes all bytes in `data` to a socket (`net_Write`).
pub fn net_Write(fd: &mut VlcSocket, data: &[u8]) -> VlcResult<usize> {
    let mut total = 0usize;
    while total < data.len() {
        let n = match fd {
            VlcSocket::TcpStream(stream) => match stream.write(&data[total..]) {
                Ok(0) => return Err(VlcError::Eof),
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(map_io_error(e)),
            },
            VlcSocket::Udp(udp) => match udp.send(&data[total..]) {
                Ok(0) => return Err(VlcError::Eof),
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(map_io_error(e)),
            },
            VlcSocket::Closed => return Err(VlcError::InvalidArg("socket is closed".into())),
            _ => {
                return Err(VlcError::InvalidArg(
                    "net_Write requires a stream or datagram socket".into(),
                ));
            }
        };
        total += n;
    }
    Ok(total)
}

/// Closes a socket descriptor (`vlc_close`).
pub fn vlc_close(fd: &mut VlcSocket) -> VlcResult<()> {
    *fd = VlcSocket::Closed;
    Ok(())
}

/// Convenience wrapper matching `net_Close(fd)`.
pub fn net_Close(fd: &mut VlcSocket) {
    let _ = vlc_close(fd);
}

/// Queries a portable socket option (`vlc_getsockopt`).
pub fn vlc_getsockopt(fd: &VlcSocket, opt: VlcSockOptQuery) -> VlcResult<VlcSockOptValue> {
    match (fd, opt) {
        (VlcSocket::TcpStream(s), VlcSockOptQuery::NoDelay) => {
            s.nodelay().map(VlcSockOptValue::Bool).map_err(map_io_error)
        }
        (VlcSocket::TcpStream(s), VlcSockOptQuery::ReadTimeout) => {
            s.read_timeout().map(VlcSockOptValue::Duration).map_err(map_io_error)
        }
        (VlcSocket::TcpStream(s), VlcSockOptQuery::WriteTimeout) => {
            s.write_timeout().map(VlcSockOptValue::Duration).map_err(map_io_error)
        }
        (VlcSocket::TcpStream(s), VlcSockOptQuery::Ttl) => {
            s.ttl().map(VlcSockOptValue::U32).map_err(map_io_error)
        }
        (VlcSocket::TcpStream(s), VlcSockOptQuery::SocketError) => s
            .take_error()
            .map(|e| VlcSockOptValue::Error(e.map(|err| err.to_string())))
            .map_err(map_io_error),
        (VlcSocket::TcpListener(l), VlcSockOptQuery::Ttl) => {
            l.ttl().map(VlcSockOptValue::U32).map_err(map_io_error)
        }
        (VlcSocket::TcpListener(l), VlcSockOptQuery::SocketError) => l
            .take_error()
            .map(|e| VlcSockOptValue::Error(e.map(|err| err.to_string())))
            .map_err(map_io_error),
        (VlcSocket::Udp(u), VlcSockOptQuery::ReadTimeout) => {
            u.read_timeout().map(VlcSockOptValue::Duration).map_err(map_io_error)
        }
        (VlcSocket::Udp(u), VlcSockOptQuery::WriteTimeout) => {
            u.write_timeout().map(VlcSockOptValue::Duration).map_err(map_io_error)
        }
        (VlcSocket::Udp(u), VlcSockOptQuery::Ttl) => {
            u.ttl().map(VlcSockOptValue::U32).map_err(map_io_error)
        }
        (VlcSocket::Udp(u), VlcSockOptQuery::Broadcast) => {
            u.broadcast().map(VlcSockOptValue::Bool).map_err(map_io_error)
        }
        (VlcSocket::Udp(u), VlcSockOptQuery::MulticastLoopV4) => u
            .multicast_loop_v4()
            .map(VlcSockOptValue::Bool)
            .map_err(map_io_error),
        (VlcSocket::Udp(u), VlcSockOptQuery::MulticastTtlV4) => u
            .multicast_ttl_v4()
            .map(VlcSockOptValue::U32)
            .map_err(map_io_error),
        (VlcSocket::Udp(u), VlcSockOptQuery::SocketError) => u
            .take_error()
            .map(|e| VlcSockOptValue::Error(e.map(|err| err.to_string())))
            .map_err(map_io_error),
        (VlcSocket::Closed, _) => Err(VlcError::InvalidArg("socket is closed".into())),
        _ => Err(VlcError::Unsupported(
            "requested socket option is not supported for this socket kind".into(),
        )),
    }
}

/// Sets a portable socket option (`vlc_setsockopt`).
pub fn vlc_setsockopt(fd: &mut VlcSocket, opt: VlcSockOpt) -> VlcResult<()> {
    match (fd, opt) {
        (sock, VlcSockOpt::NonBlocking(val)) => sock.set_nonblocking(val),
        (VlcSocket::TcpStream(s), VlcSockOpt::NoDelay(val)) => {
            s.set_nodelay(val).map_err(map_io_error)
        }
        (VlcSocket::TcpStream(s), VlcSockOpt::ReadTimeout(val)) => {
            s.set_read_timeout(val).map_err(map_io_error)
        }
        (VlcSocket::TcpStream(s), VlcSockOpt::WriteTimeout(val)) => {
            s.set_write_timeout(val).map_err(map_io_error)
        }
        (VlcSocket::TcpStream(s), VlcSockOpt::Ttl(val)) => s.set_ttl(val).map_err(map_io_error),
        (VlcSocket::TcpListener(l), VlcSockOpt::Ttl(val)) => l.set_ttl(val).map_err(map_io_error),
        (VlcSocket::Udp(u), VlcSockOpt::ReadTimeout(val)) => {
            u.set_read_timeout(val).map_err(map_io_error)
        }
        (VlcSocket::Udp(u), VlcSockOpt::WriteTimeout(val)) => {
            u.set_write_timeout(val).map_err(map_io_error)
        }
        (VlcSocket::Udp(u), VlcSockOpt::Ttl(val)) => u.set_ttl(val).map_err(map_io_error),
        (VlcSocket::Udp(u), VlcSockOpt::Broadcast(val)) => {
            u.set_broadcast(val).map_err(map_io_error)
        }
        (VlcSocket::Udp(u), VlcSockOpt::MulticastLoopV4(val)) => {
            u.set_multicast_loop_v4(val).map_err(map_io_error)
        }
        (VlcSocket::Udp(u), VlcSockOpt::MulticastTtlV4(val)) => {
            u.set_multicast_ttl_v4(val).map_err(map_io_error)
        }
        (VlcSocket::Closed, _) => Err(VlcError::InvalidArg("socket is closed".into())),
        _ => Err(VlcError::Unsupported(
            "requested socket option cannot be set on this socket kind".into(),
        )),
    }
}

/// Formats a socket address into `(host, port)` (`vlc_getnameinfo`).
pub fn vlc_getnameinfo(addr: &VlcSockAddr, _flags: i32) -> VlcResult<(String, u16)> {
    let mut host = addr.ip().to_string();
    if host.len() >= NI_MAXNUMERICHOST {
        host.truncate(NI_MAXNUMERICHOST - 1);
    }
    Ok((host, addr.port()))
}

/// Resolves a host name and port into a list of socket addresses (`vlc_getaddrinfo`).
pub fn vlc_getaddrinfo(
    node: Option<&str>,
    port: u16,
    hints: Option<&VlcAddrInfoHints>,
) -> Result<Vec<VlcAddrInfo>, GaiError> {
    let default_hints = VlcAddrInfoHints::default();
    let hints = hints.unwrap_or(&default_hints);

    let mut out = Vec::new();
    let push_addr = |out: &mut Vec<VlcAddrInfo>, addr: SocketAddr, canon: Option<String>| {
        let family = match addr {
            SocketAddr::V4(_) => ProtocolFamily::Inet,
            SocketAddr::V6(_) => ProtocolFamily::Inet6,
        };
        let matches_family = match hints.family {
            ProtocolFamily::Unspec => true,
            wanted => wanted == family,
        };
        if !matches_family {
            return;
        }
        let socktype = if matches!(hints.socktype, SocketType::Unspec) {
            SocketType::Stream
        } else {
            hints.socktype
        };
        let protocol = match hints.protocol {
            NetProtocol::Any => match socktype {
                SocketType::Dgram => NetProtocol::Udp,
                SocketType::Stream => NetProtocol::Tcp,
                _ => NetProtocol::Any,
            },
            p => p,
        };
        out.push(VlcAddrInfo {
            flags: hints.flags,
            family,
            socktype,
            protocol,
            addr: VlcSockAddr(addr),
            canonname: canon,
        });
    };

    match node.map(str::trim).filter(|s| !s.is_empty()) {
        None => {
            let passive = (hints.flags & AI_PASSIVE) != 0;
            let v4_ip = if passive {
                Ipv4Addr::UNSPECIFIED
            } else {
                Ipv4Addr::LOCALHOST
            };
            let v6_ip = if passive {
                Ipv6Addr::UNSPECIFIED
            } else {
                Ipv6Addr::LOCALHOST
            };
            push_addr(&mut out, SocketAddr::V4(SocketAddrV4::new(v4_ip, port)), None);
            push_addr(
                &mut out,
                SocketAddr::V6(SocketAddrV6::new(v6_ip, port, 0, 0)),
                None,
            );
        }
        Some(raw_host) => {
            let host = strip_ipv6_brackets(raw_host);
            let canon = if (hints.flags & AI_CANONNAME) != 0 {
                Some(host.to_string())
            } else {
                None
            };

            if let Ok(ip) = host.parse::<IpAddr>() {
                push_addr(&mut out, SocketAddr::new(ip, port), canon);
            } else if (hints.flags & AI_NUMERICHOST) != 0 {
                return Err(GaiError::NoName);
            } else {
                let iter = (host, port)
                    .to_socket_addrs()
                    .map_err(|_| GaiError::NoName)?;
                for addr in iter {
                    let c = if out.is_empty() { canon.clone() } else { None };
                    push_addr(&mut out, addr, c);
                }
            }
        }
    }

    if out.is_empty() {
        return Err(GaiError::NoName);
    }
    Ok(out)
}

/// Interruptible variant of `vlc_getaddrinfo` (`vlc_getaddrinfo_i11e`).
pub fn vlc_getaddrinfo_i11e(
    node: Option<&str>,
    port: u16,
    hints: Option<&VlcAddrInfoHints>,
) -> Result<Vec<VlcAddrInfo>, GaiError> {
    vlc_getaddrinfo(node, port, hints)
}

/// Interruptible address resolution with an explicit cancellation flag.
pub fn vlc_getaddrinfo_i11e_cancelable(
    node: Option<&str>,
    port: u16,
    hints: Option<&VlcAddrInfoHints>,
    cancelled: &AtomicBool,
) -> Result<Vec<VlcAddrInfo>, GaiError> {
    if cancelled.load(Ordering::Acquire) {
        return Err(GaiError::Again);
    }
    let res = vlc_getaddrinfo(node, port, hints)?;
    if cancelled.load(Ordering::Acquire) {
        return Err(GaiError::Again);
    }
    Ok(res)
}

/// Returns the local numeric IP address and port of a bound socket (`net_GetSockAddress`).
pub fn net_GetSockAddress(fd: &VlcSocket) -> VlcResult<(String, u16)> {
    let addr = fd.local_addr()?;
    vlc_getnameinfo(&addr, NI_NUMERICHOST)
}

/// Returns the remote peer numeric IP address and port of a connected socket (`net_GetPeerAddress`).
pub fn net_GetPeerAddress(fd: &VlcSocket) -> VlcResult<(String, u16)> {
    let addr = fd.peer_addr()?;
    vlc_getnameinfo(&addr, NI_NUMERICHOST)
}

/// Determines the network proxy URL for an absolute URL from standard environment
/// variables (`vlc_getProxyUrl`).
pub fn vlc_getProxyUrl(url: &str) -> Option<String> {
    resolve_proxy_url_with_env(url, |key| std::env::var(key).ok())
}

fn resolve_proxy_url_with_env<F>(url: &str, mut get_env: F) -> Option<String>
where
    F: FnMut(&str) -> Option<String>,
{
    let (scheme, host, port) = parse_url_authority(url)?;

    if let Some(no_proxy) = get_nonempty_env(&mut get_env, &["no_proxy", "NO_PROXY"]) {
        if host_matches_no_proxy(host, port, &no_proxy) {
            return None;
        }
    }

    let lower_key = format!("{scheme}_proxy");
    let upper_key = format!("{}_PROXY", scheme.to_ascii_uppercase());
    get_nonempty_env(
        &mut get_env,
        &[&lower_key, &upper_key, "all_proxy", "ALL_PROXY"],
    )
}

fn get_nonempty_env<F>(get_env: &mut F, keys: &[&str]) -> Option<String>
where
    F: FnMut(&str) -> Option<String>,
{
    for key in keys {
        if let Some(val) = get_env(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn parse_url_authority(url: &str) -> Option<(String, &str, Option<u16>)> {
    let (scheme_raw, rest) = url.split_once("://")?;
    if scheme_raw.is_empty()
        || !scheme_raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
    {
        return None;
    }
    let scheme = scheme_raw.to_ascii_lowercase();
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let hostport = authority.rsplit('@').next().unwrap_or(authority);
    if hostport.is_empty() {
        return None;
    }
    if let Some(after_open) = hostport.strip_prefix('[') {
        let (host, tail) = after_open.split_once(']')?;
        let port = tail
            .strip_prefix(':')
            .and_then(|p| p.parse::<u16>().ok());
        return Some((scheme, host, port));
    }
    if let Some((host, port_str)) = hostport.rsplit_once(':') {
        if !host.is_empty() {
            if let Ok(port) = port_str.parse::<u16>() {
                return Some((scheme, host, Some(port)));
            }
        }
    }
    Some((scheme, hostport, None))
}

fn host_matches_no_proxy(host: &str, port: Option<u16>, no_proxy: &str) -> bool {
    let host_lower = host.to_ascii_lowercase();
    for raw_entry in no_proxy.split(',') {
        let entry = raw_entry.trim();
        if entry.is_empty() {
            continue;
        }
        if entry == "*" {
            return true;
        }
        let (pattern_host, pattern_port) = match entry.rsplit_once(':') {
            Some((h, p)) if !h.contains(']') => match p.parse::<u16>() {
                Ok(parsed_port) => (h, Some(parsed_port)),
                Err(_) => (entry, None),
            },
            _ => (entry, None),
        };
        if let Some(pp) = pattern_port {
            if port != Some(pp) {
                continue;
            }
        }
        let pat = pattern_host
            .trim_start_matches('[')
            .trim_end_matches(']')
            .trim_start_matches('.')
            .to_ascii_lowercase();
        if pat.is_empty() {
            continue;
        }
        if host_lower == pat
            || (host_lower.len() > pat.len()
                && host_lower.ends_with(&pat)
                && host_lower.as_bytes()[host_lower.len() - pat.len() - 1] == b'.')
        {
            return true;
        }
    }
    false
}

fn strip_ipv6_brackets(host: &str) -> &str {
    host.strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(host)
}

fn unspecified_for_addr(addr: &SocketAddr, port: u16) -> SocketAddr {
    match addr {
        SocketAddr::V4(_) => SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), port),
        SocketAddr::V6(_) => SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), port),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_multicast_detection() {
        assert_eq!(NI_MAXNUMERICHOST, 64);
        assert_eq!(IPV6_V6ONLY, 27);
        assert_eq!(NetShutdown::try_from(SHUT_RD).unwrap(), NetShutdown::Read);
        assert_eq!(NetShutdown::try_from(SHUT_WR).unwrap(), NetShutdown::Write);
        assert_eq!(NetShutdown::try_from(SHUT_RDWR).unwrap(), NetShutdown::Both);
        assert!(NetShutdown::try_from(99).is_err());

        let mcast_v4 = VlcSockAddr::v4(Ipv4Addr::new(239, 255, 1, 1), 5004);
        let ucast_v4 = VlcSockAddr::v4(Ipv4Addr::new(192, 168, 1, 10), 5004);
        let mcast_v6 = VlcSockAddr::v6("ff02::1".parse().unwrap(), 5004, 0, 0);
        let ucast_v6 = VlcSockAddr::v6(Ipv6Addr::LOCALHOST, 5004, 0, 0);

        assert!(net_SockAddrIsMulticast(&mcast_v4));
        assert!(!net_SockAddrIsMulticast(&ucast_v4));
        assert!(net_SockAddrIsMulticast(&mcast_v6));
        assert!(!net_SockAddrIsMulticast(&ucast_v6));
        assert_eq!(gai_strerror(-2), "Name or service not known");
    }

    #[test]
    fn addrinfo_and_nameinfo_numeric_resolution() {
        let passive_hints = VlcAddrInfoHints {
            flags: AI_PASSIVE,
            family: ProtocolFamily::Inet,
            socktype: SocketType::Stream,
            protocol: NetProtocol::Tcp,
        };
        let passive = vlc_getaddrinfo(None, 8080, Some(&passive_hints)).unwrap();
        assert_eq!(passive.len(), 1);
        assert_eq!(
            passive[0].addr,
            VlcSockAddr::v4(Ipv4Addr::UNSPECIFIED, 8080)
        );

        let numeric_hints = VlcAddrInfoHints {
            flags: AI_NUMERICHOST | AI_CANONNAME,
            family: ProtocolFamily::Inet6,
            socktype: SocketType::Dgram,
            protocol: NetProtocol::Udp,
        };
        let v6 = vlc_getaddrinfo(Some("[::1]"), 554, Some(&numeric_hints)).unwrap();
        assert_eq!(v6.len(), 1);
        assert_eq!(v6[0].canonname.as_deref(), Some("::1"));
        assert_eq!(
            vlc_getnameinfo(&v6[0].addr, NI_NUMERICHOST).unwrap(),
            ("::1".to_string(), 554)
        );

        assert_eq!(
            vlc_getaddrinfo(Some("example.invalid"), 80, Some(&numeric_hints)),
            Err(GaiError::NoName)
        );
    }

    #[test]
    fn socketpair_send_read_write_and_addresses() {
        let [mut a, mut b] =
            vlc_socketpair(ProtocolFamily::Inet, SocketType::Stream, NetProtocol::Tcp, false)
                .unwrap();

        let (local_a, port_a) = net_GetSockAddress(&a).unwrap();
        let (peer_b, peer_port_b) = net_GetPeerAddress(&b).unwrap();
        assert_eq!(local_a, "127.0.0.1");
        assert_eq!(peer_b, "127.0.0.1");
        assert_eq!(port_a, peer_port_b);

        let payload = b"VLC_NET_STREAM_TEST";
        assert_eq!(net_Write(&mut a, payload).unwrap(), payload.len());

        let iov = [IoSlice::new(b"_PART2")];
        let msg = VlcMsgHdr::new(&iov);
        assert_eq!(vlc_sendmsg(&mut a, &msg, MSG_NOSIGNAL).unwrap(), 6);

        let mut rx = [0u8; 25];
        assert_eq!(net_Read(&mut b, &mut rx).unwrap(), 25);
        assert_eq!(&rx, b"VLC_NET_STREAM_TEST_PART2");

        vlc_close(&mut a).unwrap();
        vlc_close(&mut b).unwrap();
        assert!(!a.is_open());
        assert!(!b.is_open());
    }

    #[test]
    fn listen_connect_accept_loopback() {
        let mut listeners = net_ListenTCP(Some("127.0.0.1"), 0).unwrap();
        assert_eq!(listeners.len(), 1);
        let (_host, port) = net_GetSockAddress(&listeners[0]).unwrap();

        let mut client = net_Connect("127.0.0.1", port, SocketType::Stream, NetProtocol::Tcp)
            .unwrap();
        let mut server = net_Accept(&listeners).unwrap();

        assert_eq!(vlc_send(&mut client, b"PING", 0).unwrap(), 4);
        let mut buf = [0u8; 4];
        assert_eq!(net_Read(&mut server, &mut buf).unwrap(), 4);
        assert_eq!(&buf, b"PING");

        vlc_close(&mut client).unwrap();
        vlc_close(&mut server).unwrap();
        net_ListenClose(&mut listeners);
        assert!(listeners.is_empty());
    }

    #[test]
    fn proxy_url_resolution_and_no_proxy() {
        let env_lookup = |k: &str| -> Option<String> {
            match k {
                "http_proxy" => Some("http://proxy.corp:8080".into()),
                "https_proxy" => Some("https://sec-proxy.corp:8443".into()),
                "no_proxy" => Some("localhost, .internal.corp, 10.0.0.1:9000".into()),
                _ => None,
            }
        };

        assert_eq!(
            resolve_proxy_url_with_env("http://media.example.org/stream.ts", env_lookup).as_deref(),
            Some("http://proxy.corp:8080")
        );
        assert_eq!(
            resolve_proxy_url_with_env("https://api.example.org/v1", env_lookup).as_deref(),
            Some("https://sec-proxy.corp:8443")
        );
        assert_eq!(
            resolve_proxy_url_with_env("http://vod.internal.corp/live", env_lookup),
            None
        );
        assert_eq!(
            resolve_proxy_url_with_env("http://10.0.0.1:9000/status", env_lookup),
            None
        );
        assert_eq!(
            resolve_proxy_url_with_env("http://10.0.0.1:8080/status", env_lookup).as_deref(),
            Some("http://proxy.corp:8080")
        );
        assert_eq!(resolve_proxy_url_with_env("/relative/path", env_lookup), None);
    }
}
