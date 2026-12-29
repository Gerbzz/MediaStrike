//! Pure-Rust port of `videolan/vlc` `src/network/stream.c` (transport-layer stream abstraction).
//!
//! Upstream provenance:
//! - Source: `src/network/stream.c` (and declarations from `include/vlc_tls.h`)
//! - Copyright © 2004-2016 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements the full-duplex transport-layer stream abstraction (`VlcTls` / `vlc_tls_t`),
//! interruptible read/write/line helpers (`vlc_tls_read`, `vlc_tls_write`, `vlc_tls_get_line`),
//! socket-backed transport streams (`VlcTlsSocket`), deferred fast-open connect semantics
//! (`ConnectWrite` / `defer_connect`), socket pairs, and TCP hostname resolution/connection.

use std::collections::VecDeque;
use std::fmt;
use std::io::{ErrorKind, IoSlice, IoSliceMut, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Arc;

use crate::prelude::*;

/// Growth chunk size (in bytes) used by `vlc_tls_get_line`, matching `linesize += 1024`.
pub const LINE_BUF_CHUNK: usize = 1024;

/// Poll readiness flag: data available to read (`POLLIN`).
pub const POLLIN: i16 = 0x0001;
/// Poll readiness flag: ready for writing (`POLLOUT`).
pub const POLLOUT: i16 = 0x0004;
/// Poll readiness flag: error condition (`POLLERR`).
pub const POLLERR: i16 = 0x0008;
/// Poll readiness flag: hangup (`POLLHUP`).
pub const POLLHUP: i16 = 0x0010;

/// Unspecified address family (`AF_UNSPEC`).
pub const AF_UNSPEC: i32 = 0;
/// IPv4 address family (`AF_INET`).
pub const AF_INET: i32 = 2;
/// IPv6 address family (`AF_INET6`).
pub const AF_INET6: i32 = 10;

/// Stream socket type (`SOCK_STREAM`).
pub const SOCK_STREAM: i32 = 1;
/// TCP protocol number (`IPPROTO_TCP`).
pub const IPPROTO_TCP: i32 = 6;

static NEXT_STREAM_ID: AtomicI32 = AtomicI32::new(1);

fn alloc_stream_id() -> i32 {
    NEXT_STREAM_ID.fetch_add(1, Ordering::Relaxed)
}

/// Low-level transport I/O error classification mirroring POSIX `errno` handling in `stream.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum TlsIoError {
    /// Operation would block (`EAGAIN` / `EWOULDBLOCK`).
    WouldBlock,
    /// Interrupted by signal or cancellation (`EINTR`).
    Interrupted,
    /// Connection reset or broken pipe.
    ConnectionReset,
    /// Socket is not yet connected (`ENOTCONN`).
    NotConnected,
    /// Operation timed out (`ETIMEDOUT`).
    TimedOut,
    /// Address already in use (`EADDRINUSE`).
    AddrInUse,
    /// Any other fatal I/O error.
    Other(String),
}

impl TlsIoError {
    /// Returns `true` when `stream.c` treats the error as transient (`EINTR` or `EAGAIN`).
    pub const fn is_retryable(&self) -> bool {
        matches!(self, Self::WouldBlock | Self::Interrupted)
    }
}

impl fmt::Display for TlsIoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WouldBlock => write!(f, "operation would block (EAGAIN)"),
            Self::Interrupted => write!(f, "interrupted (EINTR)"),
            Self::ConnectionReset => write!(f, "connection reset"),
            Self::NotConnected => write!(f, "transport endpoint is not connected"),
            Self::TimedOut => write!(f, "connection timed out"),
            Self::AddrInUse => write!(f, "address already in use"),
            Self::Other(msg) => write!(f, "{msg}"),
        }
    }
}

impl From<std::io::Error> for TlsIoError {
    fn from(err: std::io::Error) -> Self {
        match err.kind() {
            ErrorKind::WouldBlock => Self::WouldBlock,
            ErrorKind::Interrupted => Self::Interrupted,
            ErrorKind::ConnectionReset
            | ErrorKind::ConnectionAborted
            | ErrorKind::BrokenPipe => Self::ConnectionReset,
            ErrorKind::NotConnected => Self::NotConnected,
            ErrorKind::TimedOut => Self::TimedOut,
            ErrorKind::AddrInUse => Self::AddrInUse,
            _ => Self::Other(err.to_string()),
        }
    }
}

impl From<TlsIoError> for VlcError {
    fn from(err: TlsIoError) -> Self {
        match err {
            TlsIoError::TimedOut => Self::Timeout,
            other => Self::Io(other.to_string()),
        }
    }
}

/// Cooperative cancellation handle corresponding to `vlc_killed()` / `vlc_interrupt_t`.
#[derive(Debug, Clone, Default)]
pub struct InterruptContext {
    killed: Arc<AtomicBool>,
}

impl InterruptContext {
    /// Creates an active, uncancelled interrupt context.
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks the context as killed/interrupted (`vlc_interrupt_kill`).
    pub fn kill(&self) {
        self.killed.store(true, Ordering::Release);
    }

    /// Clears the killed flag.
    pub fn reset(&self) {
        self.killed.store(false, Ordering::Release);
    }

    /// Returns `true` if cancellation was requested (`vlc_killed()`).
    pub fn is_killed(&self) -> bool {
        self.killed.load(Ordering::Acquire)
    }
}

/// Address resolution descriptor mirroring `struct addrinfo` fields used in `stream.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcAddrInfo {
    pub ai_family: i32,
    pub ai_socktype: i32,
    pub ai_protocol: i32,
    pub ai_addr: SocketAddr,
}

impl VlcAddrInfo {
    /// Constructs a TCP stream `VlcAddrInfo` for the given socket address.
    pub fn tcp(addr: SocketAddr) -> Self {
        let family = match addr {
            SocketAddr::V4(_) => AF_INET,
            SocketAddr::V6(_) => AF_INET6,
        };
        Self {
            ai_family: family,
            ai_socktype: SOCK_STREAM,
            ai_protocol: IPPROTO_TCP,
            ai_addr: addr,
        }
    }
}

/// Operations vtable mirroring `struct vlc_tls_operations`.
pub trait VlcTlsOps: Send {
    /// Returns the logical stream descriptor and updates `events` (`get_fd`).
    fn get_poll_fd(&self, events: &mut i16) -> i32;

    /// Non-blocking scatter-gather read (`readv`).
    fn readv(&mut self, iov: &mut [&mut [u8]]) -> Result<usize, TlsIoError>;

    /// Non-blocking scatter-gather write (`writev`).
    fn writev(&mut self, iov: &[&[u8]]) -> Result<usize, TlsIoError>;

    /// Shuts down write half or both halves (`shutdown`).
    fn shutdown(&mut self, duplex: bool) -> VlcResult<()>;

    /// Closes this stream layer without destroying any underlying layer (`close`).
    fn close(&mut self) -> VlcResult<()>;

    /// Waits for readiness events (`vlc_poll_i11e` integration hook).
    fn poll_wait(&mut self, _events: i16, _timeout_ms: i32) -> Result<(), TlsIoError> {
        Ok(())
    }
}

/// Transport-layer full-duplex byte stream (`vlc_tls_t`).
pub struct VlcTls {
    ops: Box<dyn VlcTlsOps>,
    underlying: Option<Box<VlcTls>>,
    interrupt: InterruptContext,
    closed: bool,
}

impl VlcTls {
    /// Wraps a `VlcTlsOps` implementation into a `VlcTls` stream.
    pub fn new(ops: Box<dyn VlcTlsOps>) -> Self {
        Self {
            ops,
            underlying: None,
            interrupt: InterruptContext::new(),
            closed: false,
        }
    }

    /// Wraps a `VlcTlsOps` layer stacked on top of an underlying `VlcTls` stream (`vlc_tls.p`).
    pub fn with_underlying(ops: Box<dyn VlcTlsOps>, underlying: VlcTls) -> Self {
        Self {
            ops,
            underlying: Some(Box::new(underlying)),
            interrupt: InterruptContext::new(),
            closed: false,
        }
    }

    /// Attaches an `InterruptContext` for `vlc_killed()` / `vlc_poll_i11e()` checks.
    pub fn set_interrupt(&mut self, interrupt: InterruptContext) {
        self.interrupt = interrupt;
    }

    /// Returns the attached `InterruptContext`.
    pub fn interrupt(&self) -> &InterruptContext {
        &self.interrupt
    }

    /// Returns `true` if the associated interrupt context has been killed.
    pub fn is_killed(&self) -> bool {
        self.interrupt.is_killed()
    }

    /// Returns a reference to the underlying stream (`p`), if layered.
    pub fn underlying(&self) -> Option<&VlcTls> {
        self.underlying.as_deref()
    }

    /// Returns a mutable reference to the underlying stream (`p`), if layered.
    pub fn underlying_mut(&mut self) -> Option<&mut VlcTls> {
        self.underlying.as_deref_mut()
    }

    /// Returns the poll handle and updates `events` (`vlc_tls_GetPollFD`).
    pub fn get_poll_fd(&self, events: &mut i16) -> i32 {
        self.ops.get_poll_fd(events)
    }

    /// Returns the underlying descriptor (`vlc_tls_GetFD`).
    pub fn get_fd(&self) -> i32 {
        let mut events = 0i16;
        self.get_poll_fd(&mut events)
    }

    /// Receives data through the transport stream (`vlc_tls_Read`).
    pub fn read(&mut self, buf: &mut [u8], waitall: bool) -> VlcResult<usize> {
        vlc_tls_read(self, buf, waitall)
    }

    /// Sends data through the transport stream (`vlc_tls_Write`).
    pub fn write(&mut self, buf: &[u8]) -> VlcResult<usize> {
        vlc_tls_write(self, buf)
    }

    /// Receives a single `\n`- or `\r\n`-terminated line as UTF-8 (`vlc_tls_GetLine`).
    pub fn get_line(&mut self) -> VlcResult<String> {
        vlc_tls_get_line(self)
    }

    /// Receives a single `\n`- or `\r\n`-terminated line as raw bytes.
    pub fn get_line_bytes(&mut self) -> VlcResult<Vec<u8>> {
        vlc_tls_get_line_bytes(self)
    }

    /// Shuts down the stream (`vlc_tls_Shutdown`).
    pub fn shutdown(&mut self, duplex: bool) -> VlcResult<()> {
        self.ops.shutdown(duplex)
    }

    /// Destroys only this layer, returning the underlying stream if present (`vlc_tls_SessionDelete`).
    pub fn session_delete(mut self) -> Option<VlcTls> {
        if !self.closed {
            let _ = self.ops.close();
            self.closed = true;
        }
        self.underlying.take().map(|b| *b)
    }

    /// Closes this layer and every underlying layer down the chain (`vlc_tls_Close`).
    pub fn close(mut self) -> VlcResult<()> {
        let mut first_err = None;
        let mut current = Some(self);
        while let Some(mut layer) = current {
            let next = layer.underlying.take().map(|b| *b);
            if !layer.closed {
                if let Err(err) = layer.ops.close() {
                    if first_err.is_none() {
                        first_err = Some(err);
                    }
                }
                layer.closed = true;
            }
            current = next;
        }
        match first_err {
            Some(err) => Err(err),
            None => Ok(()),
        }
    }
}

impl Drop for VlcTls {
    fn drop(&mut self) {
        if !self.closed {
            let _ = self.ops.close();
            self.closed = true;
        }
    }
}

fn vlc_poll_i11e(session: &mut VlcTls, events: i16, timeout_ms: i32) -> VlcResult<()> {
    if session.is_killed() {
        return Err(VlcError::Io("interrupted (EINTR)".to_string()));
    }
    session.ops.poll_wait(events, timeout_ms).map_err(Into::into)
}

/// Receives data through a `VlcTls` stream (`vlc_tls_Read` in `src/network/stream.c`).
///
/// When `waitall` is `false`, returns as soon as any non-zero amount of data is read (or `0` at EOF).
/// When `waitall` is `true`, loops until `buf.len()` bytes are read or EOF/fatal error occurs.
pub fn vlc_tls_read(session: &mut VlcTls, buf: &mut [u8], waitall: bool) -> VlcResult<usize> {
    let mut events = POLLIN;
    let _fd = session.get_poll_fd(&mut events);
    let mut rcvd = 0usize;

    loop {
        if session.is_killed() {
            return Err(VlcError::Io("interrupted (EINTR)".to_string()));
        }

        let remaining_len = buf.len() - rcvd;
        let res = {
            let mut iov = [&mut buf[rcvd..]];
            session.ops.readv(&mut iov)
        };

        match res {
            Ok(val) => {
                let n = val.min(remaining_len);
                if n > 0 {
                    if !waitall {
                        return Ok(n);
                    }
                    rcvd += n;
                }
                if rcvd == buf.len() || n == 0 {
                    return Ok(rcvd);
                }
            }
            Err(err) => {
                if session.is_killed() {
                    return Err(VlcError::Io("interrupted (EINTR)".to_string()));
                }
                if !err.is_retryable() {
                    return if rcvd > 0 { Ok(rcvd) } else { Err(err.into()) };
                }
            }
        }

        vlc_poll_i11e(session, events, -1)?;
    }
}

/// Sends all bytes in `buf` through a `VlcTls` stream (`vlc_tls_Write` in `src/network/stream.c`).
pub fn vlc_tls_write(session: &mut VlcTls, buf: &[u8]) -> VlcResult<usize> {
    let mut events = POLLOUT;
    let _fd = session.get_poll_fd(&mut events);
    let mut sent = 0usize;

    loop {
        if session.is_killed() {
            return Err(VlcError::Io("interrupted (EINTR)".to_string()));
        }

        let remaining_len = buf.len() - sent;
        let res = {
            let iov = [&buf[sent..]];
            session.ops.writev(&iov)
        };

        match res {
            Ok(val) => {
                let n = val.min(remaining_len);
                sent += n;
                if sent == buf.len() || n == 0 {
                    return Ok(sent);
                }
            }
            Err(err) => {
                if session.is_killed() {
                    return Err(VlcError::Io("interrupted (EINTR)".to_string()));
                }
                if !err.is_retryable() {
                    return if sent > 0 { Ok(sent) } else { Err(err.into()) };
                }
            }
        }

        vlc_poll_i11e(session, events, -1)?;
    }
}

/// Receives a single line terminated by `\n` or `\r\n` as raw bytes (`vlc_tls_GetLine` core).
pub fn vlc_tls_get_line_bytes(session: &mut VlcTls) -> VlcResult<Vec<u8>> {
    let mut line = Vec::with_capacity(LINE_BUF_CHUNK);
    let mut byte = [0u8; 1];

    loop {
        if line.len() == line.capacity() {
            line.reserve(LINE_BUF_CHUNK);
        }

        let n = vlc_tls_read(session, &mut byte, false)?;
        if n == 0 {
            return Err(VlcError::Eof);
        }

        line.push(byte[0]);
        if byte[0] == b'\n' {
            break;
        }
    }

    let len = line.len();
    if len >= 2 && line[len - 2] == b'\r' {
        line.truncate(len - 2);
    } else {
        line.truncate(len - 1);
    }
    Ok(line)
}

/// Receives a single line terminated by `\n` or `\r\n` as a `String` (`vlc_tls_GetLine`).
pub fn vlc_tls_get_line(session: &mut VlcTls) -> VlcResult<String> {
    let bytes = vlc_tls_get_line_bytes(session)?;
    String::from_utf8(bytes)
        .map_err(|e| VlcError::InvalidArg(format!("non-UTF-8 line from transport stream: {e}")))
}

/// Returns the poll handle and updates `events` (`vlc_tls_GetPollFD`).
pub fn vlc_tls_get_poll_fd(session: &VlcTls, events: &mut i16) -> i32 {
    session.get_poll_fd(events)
}

/// Returns the underlying stream handle (`vlc_tls_GetFD`).
pub fn vlc_tls_get_fd(session: &VlcTls) -> i32 {
    session.get_fd()
}

/// Shuts down the stream (`vlc_tls_Shutdown`).
pub fn vlc_tls_shutdown(session: &mut VlcTls, duplex: bool) -> VlcResult<()> {
    session.shutdown(duplex)
}

/// Deletes only the top `VlcTls` session layer, returning the underlying layer (`vlc_tls_SessionDelete`).
pub fn vlc_tls_session_delete(session: VlcTls) -> Option<VlcTls> {
    session.session_delete()
}

/// Closes a `VlcTls` stream and all underlying layers (`vlc_tls_Close`).
pub fn vlc_tls_close(session: VlcTls) -> VlcResult<()> {
    session.close()
}

/// Connection lifecycle state for `VlcTlsSocket`, capturing `vlc_tls_socket_ops` vs
/// `vlc_tls_socket_fastopen_ops` in `src/network/stream.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SocketConnectState {
    /// Connected socket using normal `vlc_tls_socket_ops`.
    Connected,
    /// Unconnected socket deferred until first write (`vlc_tls_socket_fastopen_ops`).
    DeferredFastOpen,
    /// Closed socket.
    Closed,
}

/// Socket-backed transport stream (`vlc_tls_socket_t` in `src/network/stream.c`).
pub struct VlcTlsSocket {
    id: i32,
    stream: Option<TcpStream>,
    peer: Option<SocketAddr>,
    state: SocketConnectState,
    nodelay: bool,
}

impl VlcTlsSocket {
    /// Wraps an already connected `TcpStream` (`vlc_tls_SocketOpen`).
    pub fn from_stream(stream: TcpStream) -> Self {
        let peer = stream.peer_addr().ok();
        Self {
            id: alloc_stream_id(),
            stream: Some(stream),
            peer,
            state: SocketConnectState::Connected,
            nodelay: false,
        }
    }

    /// Creates a deferred-connect socket targeting `peer` (`defer_connect = true`).
    pub fn new_deferred(peer: SocketAddr, nodelay: bool) -> Self {
        Self {
            id: alloc_stream_id(),
            stream: None,
            peer: Some(peer),
            state: SocketConnectState::DeferredFastOpen,
            nodelay,
        }
    }

    /// Returns the current socket connection state.
    pub fn state(&self) -> SocketConnectState {
        self.state
    }

    /// Returns the peer address if known.
    pub fn peer_addr(&self) -> Option<SocketAddr> {
        self.peer
    }

    fn connect_now(&mut self) -> Result<(), TlsIoError> {
        let peer = self.peer.ok_or(TlsIoError::NotConnected)?;
        let tcp = TcpStream::connect(peer).map_err(TlsIoError::from)?;
        if self.nodelay {
            let _ = tcp.set_nodelay(true);
        }
        let _ = tcp.set_nonblocking(true);
        self.stream = Some(tcp);
        self.state = SocketConnectState::Connected;
        Ok(())
    }
}

impl VlcTlsOps for VlcTlsSocket {
    fn get_poll_fd(&self, _events: &mut i16) -> i32 {
        self.id
    }

    fn readv(&mut self, iov: &mut [&mut [u8]]) -> Result<usize, TlsIoError> {
        let stream = self.stream.as_mut().ok_or(TlsIoError::NotConnected)?;
        let mut slices: Vec<IoSliceMut<'_>> = iov.iter_mut().map(|b| IoSliceMut::new(b)).collect();
        stream.read_vectored(&mut slices).map_err(TlsIoError::from)
    }

    fn writev(&mut self, iov: &[&[u8]]) -> Result<usize, TlsIoError> {
        if self.state == SocketConnectState::DeferredFastOpen {
            // Mirrors `vlc_tls_ConnectWrite`: switch to normal ops immediately,
            // do not retry deferred connect on subsequent writes.
            self.state = SocketConnectState::Connected;
            if self.stream.is_none() {
                self.connect_now()?;
            }
        }
        let stream = self.stream.as_mut().ok_or(TlsIoError::NotConnected)?;
        let slices: Vec<IoSlice<'_>> = iov.iter().map(|b| IoSlice::new(b)).collect();
        stream.write_vectored(&slices).map_err(TlsIoError::from)
    }

    fn shutdown(&mut self, duplex: bool) -> VlcResult<()> {
        let stream = self
            .stream
            .as_ref()
            .ok_or_else(|| VlcError::from(TlsIoError::NotConnected))?;
        let how = if duplex {
            Shutdown::Both
        } else {
            Shutdown::Write
        };
        stream
            .shutdown(how)
            .map_err(|e| VlcError::Io(format!("socket shutdown failed: {e}")))
    }

    fn close(&mut self) -> VlcResult<()> {
        if let Some(stream) = self.stream.take() {
            let _ = stream.shutdown(Shutdown::Both);
        }
        self.state = SocketConnectState::Closed;
        Ok(())
    }

    fn poll_wait(&mut self, _events: i16, _timeout_ms: i32) -> Result<(), TlsIoError> {
        if self.stream.is_none() && self.state == SocketConnectState::Closed {
            return Err(TlsIoError::NotConnected);
        }
        std::thread::yield_now();
        Ok(())
    }
}

/// Creates a transport-layer stream from an open `TcpStream` (`vlc_tls_SocketOpen`).
pub fn vlc_tls_socket_open(stream: TcpStream) -> VlcTls {
    VlcTls::new(Box::new(VlcTlsSocket::from_stream(stream)))
}

/// Creates a connected pair of transport-layer TCP sockets (`vlc_tls_SocketPair`).
pub fn vlc_tls_socket_pair(family: i32, protocol: i32) -> VlcResult<[VlcTls; 2]> {
    if protocol != 0 && protocol != IPPROTO_TCP {
        return Err(VlcError::Unsupported(format!(
            "unsupported socket pair protocol: {protocol}"
        )));
    }
    let bind_addr = match family {
        AF_UNSPEC | AF_INET => "127.0.0.1:0",
        AF_INET6 => "[::1]:0",
        _ => {
            return Err(VlcError::Unsupported(format!(
                "unsupported socket pair family: {family}"
            )));
        }
    };

    let listener = TcpListener::bind(bind_addr)
        .map_err(|e| VlcError::Io(format!("socket pair bind failed: {e}")))?;
    let local_addr = listener
        .local_addr()
        .map_err(|e| VlcError::Io(format!("socket pair local_addr failed: {e}")))?;

    let client = TcpStream::connect(local_addr)
        .map_err(|e| VlcError::Io(format!("socket pair connect failed: {e}")))?;
    let (server, _) = listener
        .accept()
        .map_err(|e| VlcError::Io(format!("socket pair accept failed: {e}")))?;

    let _ = client.set_nonblocking(true);
    let _ = server.set_nonblocking(true);

    Ok([vlc_tls_socket_open(client), vlc_tls_socket_open(server)])
}

/// Creates a transport-layer stream from a `VlcAddrInfo` (`vlc_tls_SocketOpenAddrInfo`).
pub fn vlc_tls_socket_open_addr_info(
    info: &VlcAddrInfo,
    defer_connect: bool,
) -> VlcResult<VlcTls> {
    let nodelay = info.ai_socktype == SOCK_STREAM && info.ai_protocol == IPPROTO_TCP;
    if defer_connect {
        return Ok(VlcTls::new(Box::new(VlcTlsSocket::new_deferred(
            info.ai_addr,
            nodelay,
        ))));
    }

    let mut sock = VlcTlsSocket::new_deferred(info.ai_addr, nodelay);
    sock.connect_now().map_err(VlcError::from)?;
    Ok(VlcTls::new(Box::new(sock)))
}

/// Resolves `name:port` and establishes a TCP transport stream (`vlc_tls_SocketOpenTCP`).
pub fn vlc_tls_socket_open_tcp(name: &str, port: u16) -> VlcResult<VlcTls> {
    vlc_tls_socket_open_tcp_with_interrupt(name, port, InterruptContext::new())
}

/// Resolves `name:port` and establishes a TCP transport stream with cooperative interruption.
pub fn vlc_tls_socket_open_tcp_with_interrupt(
    name: &str,
    port: u16,
    interrupt: InterruptContext,
) -> VlcResult<VlcTls> {
    if name.is_empty() {
        return Err(VlcError::InvalidArg("hostname must not be empty".to_string()));
    }
    if interrupt.is_killed() {
        return Err(VlcError::Io("interrupted (EINTR)".to_string()));
    }

    let addrs = (name, port)
        .to_socket_addrs()
        .map_err(|e| VlcError::Io(format!("cannot resolve {name} port {port}: {e}")))?;

    let mut last_err = None;
    for addr in addrs {
        if interrupt.is_killed() {
            return Err(VlcError::Io("interrupted (EINTR)".to_string()));
        }
        let info = VlcAddrInfo::tcp(addr);
        match vlc_tls_socket_open_addr_info(&info, false) {
            Ok(mut tls) => {
                tls.set_interrupt(interrupt);
                return Ok(tls);
            }
            Err(err) => {
                last_err = Some(err);
            }
        }
    }

    Err(last_err.unwrap_or_else(|| {
        VlcError::NotFound(format!("no addresses resolved for {name}:{port}"))
    }))
}

/// Scriptable deterministic in-memory transport step for `MemoryTlsStream` tests and adapters.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum IoStep {
    /// Deliver bytes or write up to `usize` bytes.
    Data(Vec<u8>),
    /// Simulate transient `EAGAIN` / `WouldBlock`.
    WouldBlock,
    /// Simulate transient `EINTR` / `Interrupted`.
    Interrupted,
    /// Simulate a fatal I/O error.
    Error(TlsIoError),
}

/// Deterministic in-memory `VlcTlsOps` implementation for testing `stream.c` state machines.
pub struct MemoryTlsStream {
    id: i32,
    read_steps: VecDeque<IoStep>,
    write_steps: VecDeque<Result<usize, TlsIoError>>,
    written: Vec<u8>,
    deferred_connect: bool,
    connected: bool,
    connect_attempts: usize,
    shutdown_duplex: Option<bool>,
    closed: bool,
    log: Option<Arc<std::sync::Mutex<Vec<String>>>>,
    label: String,
}

impl MemoryTlsStream {
    /// Creates an already connected in-memory stream.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            id: alloc_stream_id(),
            read_steps: VecDeque::new(),
            write_steps: VecDeque::new(),
            written: Vec::new(),
            deferred_connect: false,
            connected: true,
            connect_attempts: 0,
            shutdown_duplex: None,
            closed: false,
            log: None,
            label: label.into(),
        }
    }

    /// Creates an unconnected deferred-connect stream (`defer_connect = true`).
    pub fn new_deferred(label: impl Into<String>) -> Self {
        let mut s = Self::new(label);
        s.deferred_connect = true;
        s.connected = false;
        s
    }

    /// Attaches a shared event log to observe close/shutdown ordering.
    pub fn with_log(mut self, log: Arc<std::sync::Mutex<Vec<String>>>) -> Self {
        self.log = Some(log);
        self
    }

    /// Enqueues a read step (`Data`, `WouldBlock`, `Interrupted`, or `Error`).
    pub fn push_read_step(&mut self, step: IoStep) {
        self.read_steps.push_back(step);
    }

    /// Enqueues a write outcome (`Ok(max_bytes_accepted)` or `Err(TlsIoError)`).
    pub fn push_write_step(&mut self, step: Result<usize, TlsIoError>) {
        self.write_steps.push_back(step);
    }

    fn record(&self, msg: &str) {
        if let Some(log) = &self.log {
            if let Ok(mut guard) = log.lock() {
                guard.push(format!("{}:{msg}", self.label));
            }
        }
    }
}

impl VlcTlsOps for MemoryTlsStream {
    fn get_poll_fd(&self, _events: &mut i16) -> i32 {
        self.id
    }

    fn readv(&mut self, iov: &mut [&mut [u8]]) -> Result<usize, TlsIoError> {
        if !self.connected {
            return Err(TlsIoError::NotConnected);
        }
        let Some(step) = self.read_steps.pop_front() else {
            return Ok(0); // EOF
        };
        match step {
            IoStep::WouldBlock => Err(TlsIoError::WouldBlock),
            IoStep::Interrupted => Err(TlsIoError::Interrupted),
            IoStep::Error(e) => Err(e),
            IoStep::Data(mut data) => {
                let mut total = 0usize;
                let mut offset = 0usize;
                for slice in iov.iter_mut() {
                    if offset >= data.len() {
                        break;
                    }
                    let take = (data.len() - offset).min(slice.len());
                    slice[..take].copy_from_slice(&data[offset..offset + take]);
                    offset += take;
                    total += take;
                }
                if offset < data.len() {
                    let remainder = data.split_off(offset);
                    self.read_steps.push_front(IoStep::Data(remainder));
                }
                Ok(total)
            }
        }
    }

    fn writev(&mut self, iov: &[&[u8]]) -> Result<usize, TlsIoError> {
        if self.deferred_connect {
            self.deferred_connect = false;
            self.connected = true;
            self.connect_attempts += 1;
            self.record("connect_on_write");
        }
        if !self.connected {
            return Err(TlsIoError::NotConnected);
        }
        let total_avail: usize = iov.iter().map(|s| s.len()).sum();
        let cap = match self.write_steps.pop_front() {
            Some(Ok(limit)) => limit.min(total_avail),
            Some(Err(e)) => return Err(e),
            None => total_avail,
        };

        let mut remaining = cap;
        let mut wrote = 0usize;
        for slice in iov {
            if remaining == 0 {
                break;
            }
            let take = slice.len().min(remaining);
            self.written.extend_from_slice(&slice[..take]);
            wrote += take;
            remaining -= take;
        }
        self.record(&format!("write({wrote})"));
        Ok(wrote)
    }

    fn shutdown(&mut self, duplex: bool) -> VlcResult<()> {
        self.shutdown_duplex = Some(duplex);
        self.record(&format!("shutdown({duplex})"));
        Ok(())
    }

    fn close(&mut self) -> VlcResult<()> {
        if !self.closed {
            self.closed = true;
            self.record("close");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn read_waitall_retries_and_partial_error() {
        let mut mem = MemoryTlsStream::new("rx");
        mem.push_read_step(IoStep::WouldBlock);
        mem.push_read_step(IoStep::Data(b"hel".to_vec()));
        mem.push_read_step(IoStep::Interrupted);
        mem.push_read_step(IoStep::Data(b"lo".to_vec()));
        let mut tls = VlcTls::new(Box::new(mem));

        // waitall = false returns first available non-empty chunk after WouldBlock retry.
        let mut buf = [0u8; 8];
        let n = vlc_tls_read(&mut tls, &mut buf, false).unwrap();
        assert_eq!(n, 3);
        assert_eq!(&buf[..3], b"hel");

        // waitall = true gathers remaining bytes across Interrupted retry and stops at EOF.
        let n2 = vlc_tls_read(&mut tls, &mut buf[3..], true).unwrap();
        assert_eq!(n2, 2);
        assert_eq!(&buf[..5], b"hello");

        // Partial read followed by fatal error returns bytes read so far (stream.c line 87).
        let mut mem2 = MemoryTlsStream::new("rx2");
        mem2.push_read_step(IoStep::Data(b"ab".to_vec()));
        mem2.push_read_step(IoStep::Error(TlsIoError::ConnectionReset));
        let mut tls2 = VlcTls::new(Box::new(mem2));
        let mut buf2 = [0u8; 5];
        assert_eq!(vlc_tls_read(&mut tls2, &mut buf2, true).unwrap(), 2);
        assert_eq!(&buf2[..2], b"ab");
        // Next read with 0 buffered bytes surfaces the error.
        let mut mem3 = MemoryTlsStream::new("rx3");
        mem3.push_read_step(IoStep::Error(TlsIoError::ConnectionReset));
        let mut tls3 = VlcTls::new(Box::new(mem3));
        assert!(matches!(
            vlc_tls_read(&mut tls3, &mut buf2, true),
            Err(VlcError::Io(_))
        ));
    }

    #[test]
    fn write_retries_and_partial_error() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let mut mem = MemoryTlsStream::new("tx").with_log(Arc::clone(&log));
        mem.push_write_step(Err(TlsIoError::WouldBlock));
        mem.push_write_step(Ok(2));
        mem.push_write_step(Err(TlsIoError::Interrupted));
        mem.push_write_step(Ok(3));
        let mut tls = VlcTls::new(Box::new(mem));

        let sent = vlc_tls_write(&mut tls, b"abcde").unwrap();
        assert_eq!(sent, 5);

        // Partial write followed by fatal error returns bytes written so far (stream.c line 126).
        let mut mem_err = MemoryTlsStream::new("tx_err");
        mem_err.push_write_step(Ok(2));
        mem_err.push_write_step(Err(TlsIoError::ConnectionReset));
        let mut tls_err = VlcTls::new(Box::new(mem_err));
        assert_eq!(vlc_tls_write(&mut tls_err, b"abcd").unwrap(), 2);
    }

    #[test]
    fn get_line_strips_crlf_and_lf_and_errors_on_eof() {
        let mut mem = MemoryTlsStream::new("lines");
        mem.push_read_step(IoStep::Data(b"HTTP/1.1 200 OK\r\nHost: vlc\npartial".to_vec()));
        let mut tls = VlcTls::new(Box::new(mem));

        assert_eq!(vlc_tls_get_line(&mut tls).unwrap(), "HTTP/1.1 200 OK");
        assert_eq!(vlc_tls_get_line(&mut tls).unwrap(), "Host: vlc");
        // Unterminated trailing fragment hits EOF before '\n' -> returns Err(Eof).
        assert_eq!(vlc_tls_get_line(&mut tls), Err(VlcError::Eof));
    }

    #[test]
    fn deferred_connect_and_layered_close_order() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let base = MemoryTlsStream::new_deferred("sock").with_log(Arc::clone(&log));
        let mut base_tls = VlcTls::new(Box::new(base));

        // Reading before first write on a deferred socket fails with NotConnected.
        let mut scratch = [0u8; 4];
        assert!(matches!(
            vlc_tls_read(&mut base_tls, &mut scratch, false),
            Err(VlcError::Io(_))
        ));

        // First write triggers connect_on_write once, subsequent writes go directly.
        assert_eq!(vlc_tls_write(&mut base_tls, b"GET ").unwrap(), 4);
        assert_eq!(vlc_tls_write(&mut base_tls, b"/").unwrap(), 1);
        vlc_tls_shutdown(&mut base_tls, false).unwrap();

        // Stack a TLS layer over the socket and verify vlc_tls_close closes top-down.
        let top = MemoryTlsStream::new("tls").with_log(Arc::clone(&log));
        let layered = VlcTls::with_underlying(Box::new(top), base_tls);
        vlc_tls_close(layered).unwrap();

        let events = log.lock().unwrap().clone();
        assert_eq!(
            events,
            vec![
                "sock:connect_on_write",
                "sock:write(4)",
                "sock:write(1)",
                "sock:shutdown(false)",
                "tls:close",
                "sock:close",
            ]
        );
    }

    #[test]
    fn interrupt_context_cancels_io_and_resolution() {
        let interrupt = InterruptContext::new();
        interrupt.kill();

        let mut tls = VlcTls::new(Box::new(MemoryTlsStream::new("killed")));
        tls.set_interrupt(interrupt.clone());

        let mut buf = [0u8; 8];
        assert!(matches!(
            vlc_tls_read(&mut tls, &mut buf, true),
            Err(VlcError::Io(_))
        ));
        assert!(matches!(
            vlc_tls_write(&mut tls, b"ping"),
            Err(VlcError::Io(_))
        ));
        assert!(matches!(
            vlc_tls_socket_open_tcp_with_interrupt("localhost", 80, interrupt),
            Err(VlcError::Io(_))
        ));
        assert!(matches!(
            vlc_tls_socket_open_tcp("", 80),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
