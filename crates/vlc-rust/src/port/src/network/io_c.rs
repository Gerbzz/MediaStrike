//! Pure-Rust port of `videolan/vlc` `src/network/io.c` (network I/O functions).
//!
//! Upstream provenance: `src/network/io.c`
//! Copyright (C) 2004-2005, 2007 VLC authors and VideoLAN
//! Copyright (C) 2005-2006 Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), matching upstream VideoLAN VLC licensing.

use std::io::{self, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Windows Winsock `WSAEMSGSIZE` error code for truncated datagram reads.
pub const WSAEMSGSIZE_CODE: i32 = 10040;

/// Default `"ipv4-timeout"` configuration value in milliseconds.
pub const DEFAULT_IPV4_TIMEOUT_MS: i64 = 5_000;

/// Linux/VLC `SOL_DCCP` socket option level constant from `src/network/io.c`.
pub const SOL_DCCP: i32 = 269;

/// Windows `PROTECTION_LEVEL_UNRESTRICTED` constant for IPv6 sockets.
pub const PROTECTION_LEVEL_UNRESTRICTED: i32 = 10;

/// POSIX `EAFNOSUPPORT` equivalents checked by `net_Socket` to suppress noise.
#[cfg(windows)]
const EAFNOSUPPORT_CODE: i32 = 10047;
#[cfg(not(windows))]
const EAFNOSUPPORT_CODE: i32 = 97;

/// Address family matching `AF_*` values passed to `net_Socket`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AddressFamily {
    #[default]
    Unspec,
    Inet,
    Inet6,
    Other(i32),
}

impl AddressFamily {
    /// Derives the address family from a resolved [`SocketAddr`].
    pub const fn from_socket_addr(addr: &SocketAddr) -> Self {
        match addr {
            SocketAddr::V4(_) => Self::Inet,
            SocketAddr::V6(_) => Self::Inet6,
        }
    }
}

/// Socket type matching `SOCK_*` values passed to `net_Socket` / `net_Connect` / `net_Listen`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SocketType {
    #[default]
    Stream,
    Dgram,
    Raw,
    Dccp,
    Other(i32),
}

/// Network protocol matching `IPPROTO_*` values passed to `net_Socket` / `net_Connect` / `net_Listen`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SocketProtocol {
    #[default]
    Unspec,
    Tcp,
    Udp,
    Dccp,
    Other(i32),
}

/// Socket options applied by `net_Socket`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SocketOptions {
    pub reuse_addr: bool,
    pub ipv6_only: bool,
    pub ipv6_protection_unrestricted: bool,
    pub dccp_service: Option<Vec<u8>>,
}

/// Descriptor specification produced by [`net_socket`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SocketSpec {
    pub family: AddressFamily,
    pub socktype: SocketType,
    pub protocol: SocketProtocol,
    pub options: SocketOptions,
    pub nonblocking: bool,
}

/// Log severity corresponding to `msg_Dbg`, `msg_Warn`, and `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NetLogLevel {
    Debug,
    Warn,
    Error,
}

/// Diagnostic log message emitted by network I/O operations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NetLogEntry {
    pub level: NetLogLevel,
    pub message: String,
}

/// Execution context replacing `vlc_object_t *` for config variables, logging, and cancellation.
#[derive(Debug, Clone)]
pub struct NetContext {
    pub ipv4_timeout_ms: i64,
    pub dccp_service: Option<String>,
    killed: Arc<AtomicBool>,
    logs: Arc<Mutex<Vec<NetLogEntry>>>,
}

impl Default for NetContext {
    fn default() -> Self {
        Self::new()
    }
}

impl NetContext {
    /// Creates a new default network I/O context.
    pub fn new() -> Self {
        Self {
            ipv4_timeout_ms: DEFAULT_IPV4_TIMEOUT_MS,
            dccp_service: None,
            killed: Arc::new(AtomicBool::new(false)),
            logs: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Sets the `"ipv4-timeout"` value in milliseconds.
    pub fn with_ipv4_timeout_ms(mut self, timeout_ms: i64) -> Self {
        self.ipv4_timeout_ms = timeout_ms;
        self
    }

    /// Sets the `"dccp-service"` string variable.
    pub fn with_dccp_service(mut self, service: impl Into<String>) -> Self {
        self.dccp_service = Some(service.into());
        self
    }

    /// Signals cancellation (`vlc_killed()`).
    pub fn kill(&self) {
        self.killed.store(true, Ordering::SeqCst);
    }

    /// Clears the cancellation flag.
    pub fn reset_kill(&self) {
        self.killed.store(false, Ordering::SeqCst);
    }

    /// Returns `true` if the operation has been cancelled (`vlc_killed()`).
    pub fn is_killed(&self) -> bool {
        self.killed.load(Ordering::SeqCst)
    }

    /// Returns `"ipv4-timeout"` converted to `VlcTick`.
    pub const fn ipv4_timeout_tick(&self) -> VlcTick {
        vlc_tick_from_ms(self.ipv4_timeout_ms)
    }

    /// Records a log entry on the context.
    pub fn log(&self, level: NetLogLevel, message: impl Into<String>) {
        if let Ok(mut guard) = self.logs.lock() {
            guard.push(NetLogEntry {
                level,
                message: message.into(),
            });
        }
    }

    /// Drains and returns all recorded log entries.
    pub fn take_logs(&self) -> Vec<NetLogEntry> {
        match self.logs.lock() {
            Ok(mut guard) => std::mem::take(&mut *guard),
            Err(_) => Vec::new(),
        }
    }
}

/// Computes the 4-byte-aligned length `(len + 3) & !3` used for `DCCP_SOCKOPT_SERVICE`.
pub const fn dccp_service_padded_len(len: usize) -> usize {
    len.saturating_add(3) & !3
}

/// Encodes `"dccp-service"` padded to a 4-byte boundary with zero bytes.
pub fn pad_dccp_service(service: &str) -> Vec<u8> {
    let raw = service.as_bytes();
    let padded_len = dccp_service_padded_len(raw.len());
    let mut buf = vec![0u8; padded_len];
    let copy_len = raw.len().min(padded_len);
    buf[..copy_len].copy_from_slice(&raw[..copy_len]);
    buf
}

/// Computes remaining poll timeout in milliseconds, clamping `now` to `deadline` as in `net_Connect`.
pub const fn remaining_timeout_ms(now: VlcTick, deadline: VlcTick) -> i64 {
    let clamped_now = if now > deadline { deadline } else { now };
    ms_from_vlc_tick(deadline.saturating_sub(clamped_now))
}

/// Returns `true` if `err` corresponds to `EAFNOSUPPORT`.
pub fn is_address_family_unsupported(err: &io::Error) -> bool {
    err.raw_os_error() == Some(EAFNOSUPPORT_CODE)
}

/// Returns `true` if `err` corresponds to Windows `WSAEMSGSIZE` (truncated datagram).
pub fn is_message_too_long(err: &io::Error) -> bool {
    err.raw_os_error() == Some(WSAEMSGSIZE_CODE)
}

/// Port of `net_Socket`: configures socket options for a non-blocking, close-on-exec socket.
///
/// Configures `SO_REUSEADDR`, `IPV6_V6ONLY` (and `IPV6_PROTECTION_LEVEL` on Windows)
/// for `AddressFamily::Inet6`, and `DCCP_SOCKOPT_SERVICE` when `socktype` is DCCP.
pub fn net_socket(
    ctx: &NetContext,
    family: AddressFamily,
    socktype: SocketType,
    protocol: SocketProtocol,
) -> VlcResult<SocketSpec> {
    if matches!(family, AddressFamily::Other(v) if v < 0) {
        return Err(VlcError::InvalidArg("invalid address family".to_string()));
    }

    let is_ipv6 = family == AddressFamily::Inet6;
    let is_dccp = matches!(socktype, SocketType::Dccp | SocketType::Other(SOL_DCCP));
    let dccp_service = if is_dccp {
        ctx.dccp_service.as_deref().map(pad_dccp_service)
    } else {
        None
    };

    Ok(SocketSpec {
        family,
        socktype,
        protocol,
        options: SocketOptions {
            reuse_addr: true,
            ipv6_only: is_ipv6,
            ipv6_protection_unrestricted: cfg!(windows) && is_ipv6,
            dccp_service,
        },
        nonblocking: true,
    })
}

/// Port of `net_Connect`: resolves `host:serv` and connects with `"ipv4-timeout"` and cancellation.
pub fn net_connect(
    ctx: &NetContext,
    host: &str,
    serv: u16,
    socktype: SocketType,
    proto: SocketProtocol,
) -> VlcResult<TcpStream> {
    if socktype != SocketType::Stream {
        return Err(VlcError::Unsupported(
            "net_connect in pure std supports stream sockets only".to_string(),
        ));
    }

    let addrs: Vec<SocketAddr> = (host, serv)
        .to_socket_addrs()
        .map_err(|e| {
            ctx.log(
                NetLogLevel::Error,
                format!("cannot resolve {host} port {serv} : {e}"),
            );
            VlcError::Io(format!("cannot resolve {host}:{serv}: {e}"))
        })?
        .collect();

    if addrs.is_empty() {
        ctx.log(
            NetLogLevel::Error,
            format!("cannot resolve {host} port {serv} : no addresses"),
        );
        return Err(VlcError::NotFound(format!("{host}:{serv}")));
    }

    let timeout_tick = ctx.ipv4_timeout_tick();
    let timeout_ms = ms_from_vlc_tick(timeout_tick);
    let mut last_err: Option<VlcError> = None;

    for addr in addrs {
        if ctx.is_killed() {
            return Err(VlcError::Io("connection interrupted".to_string()));
        }

        let family = AddressFamily::from_socket_addr(&addr);
        if let Err(err) = net_socket(ctx, family, socktype, proto) {
            ctx.log(NetLogLevel::Debug, format!("socket error: {err}"));
            last_err = Some(err);
            continue;
        }

        let start = Instant::now();
        let attempt = if timeout_ms > 0 {
            let dur = Duration::from_millis(timeout_ms as u64);
            TcpStream::connect_timeout(&addr, dur)
        } else {
            TcpStream::connect(addr)
        };

        if ctx.is_killed() {
            return Err(VlcError::Io("connection interrupted".to_string()));
        }

        match attempt {
            Ok(stream) => {
                ctx.log(
                    NetLogLevel::Debug,
                    format!("connection succeeded (peer = {addr})"),
                );
                return Ok(stream);
            }
            Err(err) => {
                if err.kind() == ErrorKind::TimedOut
                    || (timeout_ms > 0 && start.elapsed() >= Duration::from_millis(timeout_ms as u64))
                {
                    ctx.log(NetLogLevel::Warn, "connection timed out");
                    last_err = Some(VlcError::Timeout);
                } else if is_address_family_unsupported(&err) {
                    ctx.log(NetLogLevel::Debug, format!("socket error: {err}"));
                    last_err = Some(VlcError::Io(err.to_string()));
                } else {
                    ctx.log(NetLogLevel::Error, format!("connection failed: {err}"));
                    last_err = Some(VlcError::Io(err.to_string()));
                }
            }
        }
    }

    Err(last_err.unwrap_or_else(|| VlcError::Io("connection failed".to_string())))
}

/// Port of `net_Listen`: resolves `host:port` (or wildcard if `host` is `None`) and binds listeners.
pub fn net_listen(
    ctx: &NetContext,
    host: Option<&str>,
    port: u16,
    socktype: SocketType,
    protocol: SocketProtocol,
) -> VlcResult<Vec<TcpListener>> {
    if socktype != SocketType::Stream {
        return Err(VlcError::Unsupported(
            "net_listen in pure std supports stream listeners only".to_string(),
        ));
    }

    let display_host = host.unwrap_or("*");
    ctx.log(
        NetLogLevel::Debug,
        format!("net: listening to {display_host} port {port}"),
    );

    let addrs: Vec<SocketAddr> = match host {
        Some(h) => (h, port).to_socket_addrs().map_err(|e| {
            ctx.log(
                NetLogLevel::Error,
                format!("Cannot resolve {h} port {port} : {e}"),
            );
            VlcError::Io(format!("cannot resolve {h}:{port}: {e}"))
        })?.collect(),
        None => {
            let mut list = Vec::new();
            if let Ok(iter) = ("0.0.0.0", port).to_socket_addrs() {
                list.extend(iter);
            }
            if let Ok(iter) = ("::", port).to_socket_addrs() {
                list.extend(iter);
            }
            if list.is_empty() {
                ctx.log(
                    NetLogLevel::Error,
                    format!("Cannot resolve  port {port} : no wildcard address"),
                );
                return Err(VlcError::Io(format!("cannot resolve wildcard port {port}")));
            }
            list
        }
    };

    let mut listeners = Vec::new();

    for addr in addrs {
        let family = AddressFamily::from_socket_addr(&addr);
        if let Err(err) = net_socket(ctx, family, socktype, protocol) {
            ctx.log(NetLogLevel::Debug, format!("socket error: {err}"));
            continue;
        }

        match TcpListener::bind(addr) {
            Ok(listener) => listeners.push(listener),
            Err(err) => {
                if !is_address_family_unsupported(&err) {
                    ctx.log(NetLogLevel::Error, format!("socket bind error: {err}"));
                } else {
                    ctx.log(NetLogLevel::Debug, format!("socket bind skipped: {err}"));
                }
            }
        }
    }

    if listeners.is_empty() {
        Err(VlcError::Io(format!(
            "failed to bind any socket on {display_host}:{port}"
        )))
    } else {
        Ok(listeners)
    }
}

/// Port of `net_ListenTCP` macro (`SOCK_STREAM`, `IPPROTO_TCP`).
pub fn net_listen_tcp(
    ctx: &NetContext,
    host: Option<&str>,
    port: u16,
) -> VlcResult<Vec<TcpListener>> {
    net_listen(ctx, host, port, SocketType::Stream, SocketProtocol::Tcp)
}

/// Port of `net_ListenClose`: closes and drops all listening sockets in `listeners`.
pub fn net_listen_close(listeners: Vec<TcpListener>) {
    drop(listeners);
}

/// Abstraction over a listening socket for round-robin [`net_accept_from`].
pub trait AcceptSource {
    type Stream;

    /// Attempts to accept one pending connection (may return `WouldBlock` if none ready).
    fn try_accept(&mut self) -> io::Result<Self::Stream>;

    /// Stable identifier for diagnostic logging.
    fn id(&self) -> usize;
}

impl AcceptSource for TcpListener {
    type Stream = TcpStream;

    fn try_accept(&mut self) -> io::Result<Self::Stream> {
        self.accept().map(|(stream, _addr)| stream)
    }

    fn id(&self) -> usize {
        self.local_addr().map(|a| a.port() as usize).unwrap_or(0)
    }
}

/// Port of `net_Accept` round-robin scheduling over a slice of [`AcceptSource`] listeners.
///
/// When listener at index `i` accepts a connection, `listeners[i..]` is rotated left by 1
/// so that listener `i` moves to the end (`listeners[n - 1]`), giving the remaining sockets
/// priority on the next accept call.
pub fn net_accept_from<L: AcceptSource>(
    ctx: &NetContext,
    listeners: &mut [L],
) -> VlcResult<L::Stream> {
    if listeners.is_empty() {
        return Err(VlcError::InvalidArg(
            "net_accept_from requires at least one listener".to_string(),
        ));
    }

    loop {
        if ctx.is_killed() {
            return Err(VlcError::Io("accept interrupted".to_string()));
        }

        let n = listeners.len();
        for i in 0..n {
            if ctx.is_killed() {
                return Err(VlcError::Io("accept interrupted".to_string()));
            }

            let listener_id = listeners[i].id();
            match listeners[i].try_accept() {
                Ok(stream) => {
                    ctx.log(
                        NetLogLevel::Debug,
                        format!("accepted socket (from listener {listener_id})"),
                    );
                    listeners[i..].rotate_left(1);
                    return Ok(stream);
                }
                Err(err) => {
                    if err.kind() != ErrorKind::WouldBlock && err.kind() != ErrorKind::Interrupted {
                        ctx.log(
                            NetLogLevel::Error,
                            format!("accept failed (from socket {listener_id}): {err}"),
                        );
                    }
                }
            }
        }

        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Port of `net_Accept` for `TcpListener` sets.
///
/// Uses direct blocking `accept()` when `listeners.len() == 1` and non-blocking round-robin
/// polling when multiple listeners are provided.
pub fn net_accept(ctx: &NetContext, listeners: &mut [TcpListener]) -> VlcResult<TcpStream> {
    if listeners.is_empty() {
        return Err(VlcError::InvalidArg(
            "net_accept requires at least one listener".to_string(),
        ));
    }

    if listeners.len() == 1 {
        if ctx.is_killed() {
            return Err(VlcError::Io("accept interrupted".to_string()));
        }
        return match listeners[0].accept() {
            Ok((stream, _)) => {
                ctx.log(NetLogLevel::Debug, "accepted socket");
                Ok(stream)
            }
            Err(err) => {
                ctx.log(NetLogLevel::Error, format!("accept failed: {err}"));
                Err(VlcError::Io(err.to_string()))
            }
        };
    }

    for listener in listeners.iter() {
        if let Err(err) = listener.set_nonblocking(true) {
            ctx.log(
                NetLogLevel::Error,
                format!("failed to set nonblocking listener: {err}"),
            );
            return Err(VlcError::Io(err.to_string()));
        }
    }

    net_accept_from(ctx, listeners)
}

/// Port of `net_Read`: reads until `buf` is filled, EOF is reached, or an error occurs.
///
/// Retries on `Interrupted` (`EINTR`) and `WouldBlock` (`EAGAIN`). If a fatal read error
/// occurs after some bytes were already received, returns `Ok(rd)` (matching upstream
/// `return rd ? (ssize_t)rd : -1;`). If `ctx.is_killed()` becomes true, returns an error.
pub fn net_read<R: Read>(ctx: &NetContext, reader: &mut R, buf: &mut [u8]) -> VlcResult<usize> {
    if buf.is_empty() {
        return if ctx.is_killed() {
            Err(VlcError::Io("read interrupted".to_string()))
        } else {
            Ok(0)
        };
    }

    let mut rd = 0usize;

    while rd < buf.len() {
        if ctx.is_killed() {
            return Err(VlcError::Io("read interrupted".to_string()));
        }

        let remaining = buf.len() - rd;
        match reader.read(&mut buf[rd..]) {
            Ok(0) => break,
            Ok(n) => {
                debug_assert!(n <= remaining);
                rd += n;
            }
            Err(err) => {
                if err.kind() == ErrorKind::Interrupted || err.kind() == ErrorKind::WouldBlock {
                    continue;
                }
                if is_message_too_long(&err) {
                    ctx.log(
                        NetLogLevel::Warn,
                        format!("read truncated to {remaining} bytes"),
                    );
                    rd += remaining;
                    break;
                }
                ctx.log(NetLogLevel::Error, format!("read error: {err}"));
                return if rd > 0 {
                    Ok(rd)
                } else {
                    Err(VlcError::Io(err.to_string()))
                };
            }
        }
    }

    Ok(rd)
}

/// Port of `net_Write`: writes until all bytes of `buf` are sent or an error occurs.
///
/// Retries on `Interrupted` (`EINTR`) and `WouldBlock` (`EAGAIN`). If a fatal write error
/// occurs after some bytes were already written, returns `Ok(written)` (matching upstream
/// `return written ? (ssize_t)written : -1;`). If `ctx.is_killed()` becomes true, returns an error.
pub fn net_write<W: Write>(ctx: &NetContext, writer: &mut W, buf: &[u8]) -> VlcResult<usize> {
    if buf.is_empty() {
        return if ctx.is_killed() {
            Err(VlcError::Io("write interrupted".to_string()))
        } else {
            Ok(0)
        };
    }

    let mut written = 0usize;

    while written < buf.len() {
        if ctx.is_killed() {
            return Err(VlcError::Io("write interrupted".to_string()));
        }

        let remaining = buf.len() - written;
        match writer.write(&buf[written..]) {
            Ok(0) => break,
            Ok(n) => {
                debug_assert!(n <= remaining);
                written += n;
            }
            Err(err) => {
                if err.kind() == ErrorKind::Interrupted || err.kind() == ErrorKind::WouldBlock {
                    continue;
                }
                ctx.log(NetLogLevel::Error, format!("write error: {err}"));
                return if written > 0 {
                    Ok(written)
                } else {
                    Err(VlcError::Io(err.to_string()))
                };
            }
        }
    }

    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct ScriptedReader {
        steps: VecDeque<io::Result<Vec<u8>>>,
    }

    impl Read for ScriptedReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            match self.steps.pop_front() {
                None => Ok(0),
                Some(Ok(chunk)) => {
                    let n = chunk.len().min(buf.len());
                    buf[..n].copy_from_slice(&chunk[..n]);
                    Ok(n)
                }
                Some(Err(err)) => Err(err),
            }
        }
    }

    struct ScriptedWriter {
        steps: VecDeque<io::Result<usize>>,
        written: Vec<u8>,
    }

    impl Write for ScriptedWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            match self.steps.pop_front() {
                None => Ok(0),
                Some(Ok(n)) => {
                    let take = n.min(buf.len());
                    self.written.extend_from_slice(&buf[..take]);
                    Ok(take)
                }
                Some(Err(err)) => Err(err),
            }
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    struct MockListener {
        id: usize,
        outcomes: VecDeque<io::Result<usize>>,
    }

    impl AcceptSource for MockListener {
        type Stream = usize;

        fn try_accept(&mut self) -> io::Result<Self::Stream> {
            self.outcomes
                .pop_front()
                .unwrap_or_else(|| Err(io::Error::from(ErrorKind::WouldBlock)))
        }

        fn id(&self) -> usize {
            self.id
        }
    }

    #[test]
    fn net_socket_options_and_dccp_padding() {
        assert_eq!(dccp_service_padded_len(0), 0);
        assert_eq!(dccp_service_padded_len(1), 4);
        assert_eq!(dccp_service_padded_len(4), 4);
        assert_eq!(dccp_service_padded_len(5), 8);
        assert_eq!(pad_dccp_service("video"), b"video\0\0\0");

        let ctx = NetContext::new().with_dccp_service("vlc");
        let v6 = net_socket(&ctx, AddressFamily::Inet6, SocketType::Stream, SocketProtocol::Tcp)
            .expect("ipv6 socket spec");
        assert!(v6.options.reuse_addr);
        assert!(v6.options.ipv6_only);
        assert_eq!(v6.options.ipv6_protection_unrestricted, cfg!(windows));
        assert!(v6.options.dccp_service.is_none());

        let dccp = net_socket(&ctx, AddressFamily::Inet, SocketType::Dccp, SocketProtocol::Dccp)
            .expect("dccp socket spec");
        assert_eq!(dccp.options.dccp_service.as_deref(), Some(b"vlc\0".as_slice()));
    }

    #[test]
    fn timeout_clamping_matches_connect_deadline() {
        let ctx = NetContext::new().with_ipv4_timeout_ms(250);
        assert_eq!(ctx.ipv4_timeout_tick(), vlc_tick_from_ms(250));
        let deadline = VLC_TICK_0 + ctx.ipv4_timeout_tick();
        assert_eq!(remaining_timeout_ms(VLC_TICK_0, deadline), 250);
        assert_eq!(remaining_timeout_ms(deadline + 10_000, deadline), 0);
    }

    #[test]
    fn net_read_handles_eintr_eagain_partial_and_eof() {
        let ctx = NetContext::new();
        let mut reader = ScriptedReader {
            steps: VecDeque::from([
                Err(io::Error::from(ErrorKind::Interrupted)),
                Ok(b"ab".to_vec()),
                Err(io::Error::from(ErrorKind::WouldBlock)),
                Ok(b"cde".to_vec()),
            ]),
        };
        let mut buf = [0u8; 5];
        let n = net_read(&ctx, &mut reader, &mut buf).expect("full read");
        assert_eq!(n, 5);
        assert_eq!(&buf, b"abcde");

        let mut partial_err_reader = ScriptedReader {
            steps: VecDeque::from([
                Ok(b"hi".to_vec()),
                Err(io::Error::from(ErrorKind::BrokenPipe)),
            ]),
        };
        let mut buf2 = [0u8; 8];
        let n2 = net_read(&ctx, &mut partial_err_reader, &mut buf2)
            .expect("partial read before error returns bytes read");
        assert_eq!(n2, 2);
        assert_eq!(&buf2[..2], b"hi");

        let mut fail_immediately = ScriptedReader {
            steps: VecDeque::from([Err(io::Error::from(ErrorKind::ConnectionReset))]),
        };
        assert!(net_read(&ctx, &mut fail_immediately, &mut buf2).is_err());
    }

    #[test]
    fn net_write_handles_retries_partial_and_kill() {
        let ctx = NetContext::new();
        let mut writer = ScriptedWriter {
            steps: VecDeque::from([
                Err(io::Error::from(ErrorKind::WouldBlock)),
                Ok(3),
                Err(io::Error::from(ErrorKind::Interrupted)),
                Ok(5),
            ]),
            written: Vec::new(),
        };
        let n = net_write(&ctx, &mut writer, b"mediastk").expect("full write");
        assert_eq!(n, 8);
        assert_eq!(writer.written, b"mediastk");

        ctx.kill();
        assert!(net_write(&ctx, &mut writer, b"x").is_err());
    }

    #[test]
    fn net_accept_from_rotates_ready_listener_to_end() {
        let ctx = NetContext::new();
        let mut listeners = vec![
            MockListener {
                id: 10,
                outcomes: VecDeque::from([Err(io::Error::from(ErrorKind::WouldBlock))]),
            },
            MockListener {
                id: 20,
                outcomes: VecDeque::from([Ok(200)]),
            },
            MockListener {
                id: 30,
                outcomes: VecDeque::from([Ok(300)]),
            },
        ];

        let accepted = net_accept_from(&ctx, &mut listeners).expect("accept from id 20");
        assert_eq!(accepted, 200);
        let order: Vec<usize> = listeners.iter().map(|l| l.id).collect();
        assert_eq!(order, vec![10, 30, 20]);
    }
}
