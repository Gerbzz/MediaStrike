//! Pure-Rust port of `videolan/vlc` `src/network/rootbind.c`.
//!
//! Original C source:
//! - `src/network/rootbind.c`: bind to reserved ports through the root wrapper
//! - Copyright (C) 2005-2008 Remi Denis-Courmont
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GPL-2.0-or-later.
//!
//! In VLC, `rootwrap_bind` allows an unprivileged child process to request a
//! bound privileged TCP socket (ports < 1024) from the `vlc-rootwrap` helper
//! over a Unix domain socket passed via the `VLC_ROOTWRAP_SOCK` environment
//! variable, receiving the bound descriptor via `SCM_RIGHTS` ancillary data.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};
use std::sync::{Mutex, OnceLock};

use crate::prelude::*;

/// Environment variable carrying the rootwrap IPC socket descriptor (`VLC_ROOTWRAP_SOCK`).
pub const VLC_ROOTWRAP_SOCK_ENV: &str = "VLC_ROOTWRAP_SOCK";

/// Mirrors `#if !defined(_WIN32) && !defined(__OS2__)` -> `#define ENABLE_ROOTWRAP 1`.
pub const ENABLE_ROOTWRAP: bool = !cfg!(any(windows, target_os = "os2"));

/// POSIX `AF_INET`.
pub const AF_INET: i32 = 2;
/// POSIX `AF_INET6` (Linux ABI value; platform-specific on non-Linux hosts).
pub const AF_INET6: i32 = 10;
/// POSIX `SOCK_STREAM`.
pub const SOCK_STREAM: i32 = 1;
/// POSIX `IPPROTO_TCP`.
pub const IPPROTO_TCP: i32 = 6;
/// POSIX `SOL_SOCKET`.
pub const SOL_SOCKET: i32 = 1;
/// POSIX `SCM_RIGHTS`.
pub const SCM_RIGHTS: i32 = 1;
/// `MSG_NOSIGNAL` fallback flag.
pub const MSG_NOSIGNAL: i32 = 0x4000;

/// Minimum `struct sockaddr_in` byte length.
pub const SOCKADDR_IN_SIZE: usize = 16;
/// Minimum `struct sockaddr_in6` byte length.
pub const SOCKADDR_IN6_SIZE: usize = 28;
/// Standard `struct sockaddr_storage` wire buffer size.
pub const SOCKADDR_STORAGE_SIZE: usize = 128;

/// Standard POSIX `errno` values used by `rootbind.c`.
pub const EACCES: i32 = 13;
pub const EINVAL: i32 = 22;
pub const EAFNOSUPPORT: i32 = 97;

/// Size of `struct cmsghdr` on the target pointer width (`len: usize`, `level: i32`, `type: i32`, aligned).
const CMSGHDR_SIZE: usize = cmsg_align(std::mem::size_of::<usize>() + 2 * std::mem::size_of::<i32>());

/// Global mutex mirroring `static pthread_mutex_t mutex = PTHREAD_MUTEX_INITIALIZER;`.
static ROOTWRAP_MUTEX: OnceLock<Mutex<()>> = OnceLock::new();

fn rootwrap_mutex() -> &'static Mutex<()> {
    ROOTWRAP_MUTEX.get_or_init(|| Mutex::new(()))
}

/// Aligns a control message length to pointer size (`CMSG_ALIGN`).
pub const fn cmsg_align(len: usize) -> usize {
    let align = std::mem::size_of::<isize>();
    (len + align - 1) & !(align - 1)
}

/// Computes `CMSG_LEN(len)` = `CMSG_ALIGN(sizeof(struct cmsghdr)) + len`.
pub const fn cmsg_len(len: usize) -> usize {
    CMSGHDR_SIZE + len
}

/// Computes `CMSG_SPACE(len)` = `CMSG_ALIGN(sizeof(struct cmsghdr)) + CMSG_ALIGN(len)`.
pub const fn cmsg_space(len: usize) -> usize {
    CMSGHDR_SIZE + cmsg_align(len)
}

/// Ancillary control message header mirroring `struct cmsghdr`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CmsgHeader {
    pub cmsg_len: usize,
    pub cmsg_level: i32,
    pub cmsg_type: i32,
    pub data: Vec<u8>,
}

impl CmsgHeader {
    /// Constructs a `SOL_SOCKET` / `SCM_RIGHTS` control message carrying a descriptor.
    pub fn scm_rights(fd: i32) -> Self {
        let payload = fd.to_ne_bytes().to_vec();
        Self {
            cmsg_len: cmsg_len(payload.len()),
            cmsg_level: SOL_SOCKET,
            cmsg_type: SCM_RIGHTS,
            data: payload,
        }
    }
}

/// Errors produced by `rootwrap_bind` and `recv_fd`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RootbindError {
    /// Permission denied (`EACCES`), e.g. missing `VLC_ROOTWRAP_SOCK` or non-TCP socket.
    AccessDenied,
    /// Invalid argument (`EINVAL`), e.g. truncated `sockaddr` length.
    InvalidArgument(String),
    /// Unsupported address family or family mismatch (`EAFNOSUPPORT`).
    AddressFamilyNotSupported(i32),
    /// Error code (`errno`) returned by the rootwrap daemon in `recv_fd`.
    RemoteErrno(i32),
    /// Underlying IPC send/receive or mutex error.
    Transport(String),
}

impl RootbindError {
    /// Returns the corresponding POSIX `errno` value.
    pub fn errno(&self) -> i32 {
        match self {
            Self::AccessDenied => EACCES,
            Self::InvalidArgument(_) => EINVAL,
            Self::AddressFamilyNotSupported(_) => EAFNOSUPPORT,
            Self::RemoteErrno(e) => *e,
            Self::Transport(_) => EACCES,
        }
    }
}

impl fmt::Display for RootbindError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AccessDenied => write!(f, "rootwrap permission denied (EACCES)"),
            Self::InvalidArgument(msg) => write!(f, "invalid sockaddr argument (EINVAL): {msg}"),
            Self::AddressFamilyNotSupported(fam) => {
                write!(f, "address family not supported (EAFNOSUPPORT): {fam}")
            }
            Self::RemoteErrno(e) => write!(f, "rootwrap helper failed with errno {e}"),
            Self::Transport(msg) => write!(f, "rootwrap transport error: {msg}"),
        }
    }
}

impl std::error::Error for RootbindError {}

impl From<RootbindError> for VlcError {
    fn from(err: RootbindError) -> Self {
        match err {
            RootbindError::InvalidArgument(msg) => VlcError::InvalidArg(msg),
            RootbindError::AddressFamilyNotSupported(fam) => {
                VlcError::Unsupported(format!("address family {fam} not supported"))
            }
            other => VlcError::Io(other.to_string()),
        }
    }
}

/// Zero-padded 128-byte `struct sockaddr_storage` wire representation sent to `vlc-rootwrap`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SockAddrStorage {
    pub bytes: [u8; SOCKADDR_STORAGE_SIZE],
    pub len: usize,
}

impl SockAddrStorage {
    /// Encodes a standard `SocketAddr` into a `SockAddrStorage` buffer using network byte order
    /// for port and IP fields and host-native `sa_family` encoding.
    pub fn from_socket_addr(addr: SocketAddr) -> Self {
        let mut bytes = [0u8; SOCKADDR_STORAGE_SIZE];
        match addr {
            SocketAddr::V4(v4) => {
                let fam = (AF_INET as u16).to_ne_bytes();
                bytes[0..2].copy_from_slice(&fam);
                bytes[2..4].copy_from_slice(&v4.port().to_be_bytes());
                bytes[4..8].copy_from_slice(&v4.ip().octets());
                Self {
                    bytes,
                    len: SOCKADDR_IN_SIZE,
                }
            }
            SocketAddr::V6(v6) => {
                let fam = (AF_INET6 as u16).to_ne_bytes();
                bytes[0..2].copy_from_slice(&fam);
                bytes[2..4].copy_from_slice(&v6.port().to_be_bytes());
                bytes[4..8].copy_from_slice(&v6.flowinfo().to_be_bytes());
                bytes[8..24].copy_from_slice(&v6.ip().octets());
                bytes[24..28].copy_from_slice(&v6.scope_id().to_ne_bytes());
                Self {
                    bytes,
                    len: SOCKADDR_IN6_SIZE,
                }
            }
        }
    }

    /// Constructs a `SockAddrStorage` from a raw `sockaddr` slice, mirroring `memset` + bounded `memcpy`.
    pub fn from_raw(raw: &[u8]) -> Result<Self, RootbindError> {
        if raw.len() < 2 {
            return Err(RootbindError::InvalidArgument(
                "sockaddr shorter than sa_family".to_owned(),
            ));
        }
        let mut bytes = [0u8; SOCKADDR_STORAGE_SIZE];
        let copy_len = raw.len().min(SOCKADDR_STORAGE_SIZE);
        bytes[..copy_len].copy_from_slice(&raw[..copy_len]);
        Ok(Self {
            bytes,
            len: raw.len(),
        })
    }

    /// Reads the `sa_family` field from the first two bytes.
    pub fn family(&self) -> u16 {
        u16::from_ne_bytes([self.bytes[0], self.bytes[1]])
    }

    /// Decodes the `SockAddrStorage` back into a `SocketAddr` if it holds IPv4 or IPv6 data.
    pub fn to_socket_addr(&self) -> Result<SocketAddr, RootbindError> {
        let fam = self.family() as i32;
        match fam {
            AF_INET => {
                if self.len < SOCKADDR_IN_SIZE {
                    return Err(RootbindError::InvalidArgument(
                        "sockaddr_in truncated".to_owned(),
                    ));
                }
                let port = u16::from_be_bytes([self.bytes[2], self.bytes[3]]);
                let ip = Ipv4Addr::new(self.bytes[4], self.bytes[5], self.bytes[6], self.bytes[7]);
                Ok(SocketAddr::V4(SocketAddrV4::new(ip, port)))
            }
            AF_INET6 => {
                if self.len < SOCKADDR_IN6_SIZE {
                    return Err(RootbindError::InvalidArgument(
                        "sockaddr_in6 truncated".to_owned(),
                    ));
                }
                let port = u16::from_be_bytes([self.bytes[2], self.bytes[3]]);
                let flowinfo = u32::from_be_bytes([
                    self.bytes[4],
                    self.bytes[5],
                    self.bytes[6],
                    self.bytes[7],
                ]);
                let mut octets = [0u8; 16];
                octets.copy_from_slice(&self.bytes[8..24]);
                let scope_id = u32::from_ne_bytes([
                    self.bytes[24],
                    self.bytes[25],
                    self.bytes[26],
                    self.bytes[27],
                ]);
                Ok(SocketAddr::V6(SocketAddrV6::new(
                    Ipv6Addr::from(octets),
                    port,
                    flowinfo,
                    scope_id,
                )))
            }
            other => Err(RootbindError::AddressFamilyNotSupported(other)),
        }
    }
}

impl From<SocketAddr> for SockAddrStorage {
    fn from(addr: SocketAddr) -> Self {
        Self::from_socket_addr(addr)
    }
}

impl From<(IpAddr, u16)> for SockAddrStorage {
    fn from((ip, port): (IpAddr, u16)) -> Self {
        Self::from_socket_addr(SocketAddr::new(ip, port))
    }
}

/// Parses an environment string with C `atoi` semantics.
pub fn parse_c_atoi(s: &str) -> i32 {
    let trimmed = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let mut chars = trimmed.chars().peekable();
    let mut neg = false;
    match chars.peek().copied() {
        Some('-') => {
            neg = true;
            chars.next();
        }
        Some('+') => {
            chars.next();
        }
        _ => {}
    }

    let mut acc: i64 = 0;
    let mut has_digit = false;
    for ch in chars {
        if let Some(d) = ch.to_digit(10) {
            has_digit = true;
            acc = acc.saturating_mul(10).saturating_add(i64::from(d));
        } else {
            break;
        }
    }

    if !has_digit {
        return 0;
    }

    let signed = if neg { -acc } else { acc };
    signed.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// Resolves `VLC_ROOTWRAP_SOCK` from an explicit string value (`None` or `"-1"` yields `None`).
pub fn resolve_rootwrap_sock_value(val: Option<&str>) -> Option<i32> {
    let raw = val?;
    let sock = parse_c_atoi(raw);
    if sock == -1 { None } else { Some(sock) }
}

/// Reads `VLC_ROOTWRAP_SOCK` from the process environment.
pub fn rootwrap_sock_from_env() -> Option<i32> {
    let val = std::env::var(VLC_ROOTWRAP_SOCK_ENV).ok();
    resolve_rootwrap_sock_value(val.as_deref())
}

/// Extracts a passed file descriptor from `recv_fd` response payload and ancillary control headers.
///
/// Mirrors `recv_fd(int p)` in `src/network/rootbind.c`.
pub fn parse_scm_rights_fd(
    payload_bytes: &[u8],
    control_msgs: &[CmsgHeader],
) -> Result<i32, RootbindError> {
    if payload_bytes.len() != std::mem::size_of::<i32>() {
        return Err(RootbindError::Transport(format!(
            "recv_fd expected {} payload bytes, got {}",
            std::mem::size_of::<i32>(),
            payload_bytes.len()
        )));
    }

    let val = i32::from_ne_bytes([
        payload_bytes[0],
        payload_bytes[1],
        payload_bytes[2],
        payload_bytes[3],
    ]);

    let min_cmsg_len = cmsg_len(std::mem::size_of::<i32>());
    for cmsg in control_msgs {
        if cmsg.cmsg_level == SOL_SOCKET
            && cmsg.cmsg_type == SCM_RIGHTS
            && cmsg.cmsg_len >= min_cmsg_len
            && cmsg.data.len() >= std::mem::size_of::<i32>()
        {
            let fd = i32::from_ne_bytes([cmsg.data[0], cmsg.data[1], cmsg.data[2], cmsg.data[3]]);
            return Ok(fd);
        }
    }

    Err(RootbindError::RemoteErrno(val))
}

/// Validates `family`, `alen`, `sa_family`, `socktype`, and `protocol` exactly as `rootwrap_bind` does.
pub fn validate_bind_request(
    family: i32,
    socktype: i32,
    protocol: i32,
    addr: &SockAddrStorage,
) -> Result<(), RootbindError> {
    match family {
        AF_INET => {
            if addr.len < SOCKADDR_IN_SIZE {
                return Err(RootbindError::InvalidArgument(
                    "alen smaller than sockaddr_in".to_owned(),
                ));
            }
        }
        AF_INET6 => {
            if addr.len < SOCKADDR_IN6_SIZE {
                return Err(RootbindError::InvalidArgument(
                    "alen smaller than sockaddr_in6".to_owned(),
                ));
            }
        }
        other => return Err(RootbindError::AddressFamilyNotSupported(other)),
    }

    let sa_family = i32::from(addr.family());
    if family != sa_family {
        return Err(RootbindError::AddressFamilyNotSupported(sa_family));
    }

    // Only TCP is implemented at the moment
    if socktype != SOCK_STREAM || (protocol != 0 && protocol != IPPROTO_TCP) {
        return Err(RootbindError::AccessDenied);
    }

    Ok(())
}

/// IPC transport abstraction for sending a `SockAddrStorage` request to `vlc-rootwrap`
/// and receiving the `(status_bytes, ancillary_cmsgs)` reply.
pub trait RootwrapTransport {
    fn exchange(
        &mut self,
        sock_fd: i32,
        ss: &SockAddrStorage,
    ) -> Result<(Vec<u8>, Vec<CmsgHeader>), RootbindError>;
}

/// Default platform transport when no live rootwrap IPC stream is attached.
#[derive(Debug, Default)]
pub struct UnavailableRootwrapTransport;

impl RootwrapTransport for UnavailableRootwrapTransport {
    fn exchange(
        &mut self,
        _sock_fd: i32,
        _ss: &SockAddrStorage,
    ) -> Result<(Vec<u8>, Vec<CmsgHeader>), RootbindError> {
        Err(RootbindError::AccessDenied)
    }
}

/// Executes the full `rootwrap_bind` protocol using an explicit `sock_fd` and `RootwrapTransport`,
/// serialized through the global `ROOTWRAP_MUTEX` just like `rootbind.c`.
pub fn rootwrap_bind_with_transport<T: RootwrapTransport>(
    enable_rootwrap: bool,
    sock_fd: Option<i32>,
    family: i32,
    socktype: i32,
    protocol: i32,
    addr: &SockAddrStorage,
    transport: &mut T,
) -> Result<i32, RootbindError> {
    if !enable_rootwrap {
        return Err(RootbindError::AccessDenied);
    }

    let sock = sock_fd.filter(|&fd| fd != -1).ok_or(RootbindError::AccessDenied)?;

    validate_bind_request(family, socktype, protocol, addr)?;

    let _guard = rootwrap_mutex()
        .lock()
        .map_err(|_| RootbindError::Transport("rootwrap mutex poisoned".to_owned()))?;

    let (payload, cmsgs) = transport.exchange(sock, addr)?;
    parse_scm_rights_fd(&payload, &cmsgs)
}

/// Tries to obtain a bound TCP socket from the root wrapper process (`rootwrap_bind`).
///
/// Reads `VLC_ROOTWRAP_SOCK` from the environment, validates the socket address and TCP
/// parameters, and enforces `ENABLE_ROOTWRAP`.
pub fn rootwrap_bind(
    family: i32,
    socktype: i32,
    protocol: i32,
    addr: &SockAddrStorage,
) -> VlcResult<i32> {
    let sock_fd = rootwrap_sock_from_env();
    let mut transport = UnavailableRootwrapTransport;
    rootwrap_bind_with_transport(
        ENABLE_ROOTWRAP,
        sock_fd,
        family,
        socktype,
        protocol,
        addr,
        &mut transport,
    )
    .map_err(VlcError::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockTransport {
        last_sock: Option<i32>,
        last_addr: Option<SockAddrStorage>,
        response_errno: i32,
        returned_fd: Option<i32>,
        payload_override: Option<Vec<u8>>,
    }

    impl RootwrapTransport for MockTransport {
        fn exchange(
            &mut self,
            sock_fd: i32,
            ss: &SockAddrStorage,
        ) -> Result<(Vec<u8>, Vec<CmsgHeader>), RootbindError> {
            self.last_sock = Some(sock_fd);
            self.last_addr = Some(ss.clone());
            let payload = self
                .payload_override
                .clone()
                .unwrap_or_else(|| self.response_errno.to_ne_bytes().to_vec());
            let cmsgs = match self.returned_fd {
                Some(fd) => vec![CmsgHeader::scm_rights(fd)],
                None => Vec::new(),
            };
            Ok((payload, cmsgs))
        }
    }

    #[test]
    fn cmsg_macros_and_atoi_match_c_semantics() {
        let ptr_align = std::mem::size_of::<isize>();
        assert_eq!(cmsg_align(0), 0);
        assert_eq!(cmsg_align(1), ptr_align);
        assert_eq!(cmsg_align(ptr_align), ptr_align);
        assert_eq!(cmsg_space(4), cmsg_len(0) + ptr_align);
        assert_eq!(cmsg_len(4), cmsg_len(0) + 4);

        assert_eq!(parse_c_atoi("42"), 42);
        assert_eq!(parse_c_atoi("  -1"), -1);
        assert_eq!(parse_c_atoi("7abc"), 7);
        assert_eq!(parse_c_atoi("invalid"), 0);
        assert_eq!(resolve_rootwrap_sock_value(None), None);
        assert_eq!(resolve_rootwrap_sock_value(Some("-1")), None);
        assert_eq!(resolve_rootwrap_sock_value(Some("5")), Some(5));
    }

    #[test]
    fn sockaddr_storage_roundtrip_v4_and_v6() {
        let v4: SocketAddr = "127.0.0.1:80".parse().expect("valid ipv4");
        let ss4 = SockAddrStorage::from_socket_addr(v4);
        assert_eq!(ss4.len, SOCKADDR_IN_SIZE);
        assert_eq!(ss4.family(), AF_INET as u16);
        assert_eq!(ss4.to_socket_addr().unwrap(), v4);

        let v6: SocketAddr = "[::1]:443".parse().expect("valid ipv6");
        let ss6 = SockAddrStorage::from_socket_addr(v6);
        assert_eq!(ss6.len, SOCKADDR_IN6_SIZE);
        assert_eq!(ss6.family(), AF_INET6 as u16);
        assert_eq!(ss6.to_socket_addr().unwrap(), v6);
    }

    #[test]
    fn validate_bind_request_enforces_family_len_and_tcp() {
        let addr_v4 = SockAddrStorage::from_socket_addr("0.0.0.0:80".parse().unwrap());
        assert!(validate_bind_request(AF_INET, SOCK_STREAM, 0, &addr_v4).is_ok());
        assert!(validate_bind_request(AF_INET, SOCK_STREAM, IPPROTO_TCP, &addr_v4).is_ok());

        // Short sockaddr_in -> EINVAL
        let short = SockAddrStorage {
            bytes: addr_v4.bytes,
            len: 8,
        };
        assert_eq!(
            validate_bind_request(AF_INET, SOCK_STREAM, 0, &short)
                .unwrap_err()
                .errno(),
            EINVAL
        );

        // Unsupported family / family mismatch -> EAFNOSUPPORT
        assert_eq!(
            validate_bind_request(99, SOCK_STREAM, 0, &addr_v4)
                .unwrap_err()
                .errno(),
            EAFNOSUPPORT
        );
        assert_eq!(
            validate_bind_request(AF_INET6, SOCK_STREAM, 0, &SockAddrStorage {
                bytes: addr_v4.bytes,
                len: SOCKADDR_IN6_SIZE,
            })
            .unwrap_err()
            .errno(),
            EAFNOSUPPORT
        );

        // Non-TCP -> EACCES
        assert_eq!(
            validate_bind_request(AF_INET, 2, 0, &addr_v4)
                .unwrap_err()
                .errno(),
            EACCES
        );
        assert_eq!(
            validate_bind_request(AF_INET, SOCK_STREAM, 17, &addr_v4)
                .unwrap_err()
                .errno(),
            EACCES
        );
    }

    #[test]
    fn rootwrap_bind_with_transport_success_and_error_paths() {
        let addr = SockAddrStorage::from_socket_addr("0.0.0.0:80".parse().unwrap());

        // Success receiving bound fd via SCM_RIGHTS
        let mut ok_tx = MockTransport {
            last_sock: None,
            last_addr: None,
            response_errno: 0,
            returned_fd: Some(11),
            payload_override: None,
        };
        let fd = rootwrap_bind_with_transport(
            true,
            Some(4),
            AF_INET,
            SOCK_STREAM,
            IPPROTO_TCP,
            &addr,
            &mut ok_tx,
        )
        .expect("should receive fd");
        assert_eq!(fd, 11);
        assert_eq!(ok_tx.last_sock, Some(4));

        // Missing SCM_RIGHTS propagates remote errno
        let mut err_tx = MockTransport {
            last_sock: None,
            last_addr: None,
            response_errno: EACCES,
            returned_fd: None,
            payload_override: None,
        };
        let err = rootwrap_bind_with_transport(
            true,
            Some(4),
            AF_INET,
            SOCK_STREAM,
            0,
            &addr,
            &mut err_tx,
        )
        .unwrap_err();
        assert_eq!(err, RootbindError::RemoteErrno(EACCES));

        // Disabled ENABLE_ROOTWRAP or missing socket returns EACCES
        let disabled = rootwrap_bind_with_transport(
            false,
            Some(4),
            AF_INET,
            SOCK_STREAM,
            0,
            &addr,
            &mut ok_tx,
        )
        .unwrap_err();
        assert_eq!(disabled, RootbindError::AccessDenied);

        let no_sock = rootwrap_bind_with_transport(
            true,
            None,
            AF_INET,
            SOCK_STREAM,
            0,
            &addr,
            &mut ok_tx,
        )
        .unwrap_err();
        assert_eq!(no_sock, RootbindError::AccessDenied);
    }
}
