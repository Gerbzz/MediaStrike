//! Pure-Rust port of `videolan/vlc` `src/network/tls.c`
//!
//! Transport Layer Session (TLS) credentials, handshake state machine, and
//! TCP-over-TLS connection setup API.
//!
//! Upstream provenance:
//! - Source: `src/network/tls.c` (and public API contract in `include/vlc_tls.h`)
//! - Copyright © 2004-2016 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::any::Any;
use std::fmt;
use std::io::{IoSlice, IoSliceMut, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Default `"ipv4-timeout"` value in milliseconds (matches VLC core default).
pub const DEFAULT_IPV4_TIMEOUT_MS: i64 = 5_000;

/// Poll event mask bits mirroring POSIX `poll(2)`.
pub const POLLIN: u16 = 0x0001;
pub const POLLOUT: u16 = 0x0004;
pub const POLLERR: u16 = 0x0008;
pub const POLLHUP: u16 = 0x0010;

/// Socket type and protocol constants mirroring `<sys/socket.h>` / `<netinet/in.h>`.
pub const SOCK_STREAM: i32 = 1;
pub const IPPROTO_TCP: i32 = 6;

/// Poll event bitmask passed to [`VlcTlsOps::get_fd`] and [`TlsRuntime::poll_i11e`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct PollEvents(pub u16);

impl PollEvents {
    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn new(bits: u16) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u16 {
        self.0
    }

    pub const fn contains(self, flag: u16) -> bool {
        (self.0 & flag) == flag
    }

    pub fn insert(&mut self, flag: u16) {
        self.0 |= flag;
    }

    pub fn remove(&mut self, flag: u16) {
        self.0 &= !flag;
    }
}

/// Pure-Rust representation of `struct pollfd`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PollFd {
    pub fd: i32,
    pub events: PollEvents,
    pub revents: PollEvents,
}

/// Address resolution hints mirroring `struct addrinfo`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AddrInfoHints {
    pub ai_socktype: i32,
    pub ai_protocol: i32,
}

impl AddrInfoHints {
    pub const fn tcp_stream() -> Self {
        Self {
            ai_socktype: SOCK_STREAM,
            ai_protocol: IPPROTO_TCP,
        }
    }
}

impl Default for AddrInfoHints {
    fn default() -> Self {
        Self::tcp_stream()
    }
}

/// Handshake progression state returned by TLS backend `handshake` callbacks.
///
/// Mirrors the C return convention in `src/network/tls.c`:
/// - `0` -> [`HandshakeStatus::Complete`]
/// - `1` -> [`HandshakeStatus::WantRead`] (`POLLIN`)
/// - `2` -> [`HandshakeStatus::WantWrite`] (`POLLOUT`)
/// - `< 0` -> `Err(...)`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HandshakeStatus {
    Complete,
    WantRead,
    WantWrite,
}

impl HandshakeStatus {
    /// Converts from VLC's C handshake return integer (`0`, `1`, `2`).
    pub fn from_c_code(val: i32) -> VlcResult<Self> {
        match val {
            0 => Ok(Self::Complete),
            1 => Ok(Self::WantRead),
            2 => Ok(Self::WantWrite),
            _ if val < 0 => Err(VlcError::Generic(format!(
                "TLS handshake failed with code {val}"
            ))),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid TLS handshake state {val} (expected <= 2)"
            ))),
        }
    }

    pub const fn to_c_code(self) -> i32 {
        match self {
            Self::Complete => 0,
            Self::WantRead => 1,
            Self::WantWrite => 2,
        }
    }
}

/// Non-blocking transport I/O error distinguishing `EAGAIN` (`WouldBlock`) from fatal errors.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum TlsIoError {
    WouldBlock,
    Interrupted,
    Vlc(VlcError),
}

impl fmt::Display for TlsIoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WouldBlock => write!(f, "resource temporarily unavailable (EAGAIN)"),
            Self::Interrupted => write!(f, "operation interrupted"),
            Self::Vlc(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for TlsIoError {}

impl From<VlcError> for TlsIoError {
    fn from(value: VlcError) -> Self {
        Self::Vlc(value)
    }
}

impl From<TlsIoError> for VlcError {
    fn from(value: TlsIoError) -> Self {
        match value {
            TlsIoError::WouldBlock => VlcError::Io("EAGAIN".into()),
            TlsIoError::Interrupted => VlcError::Io("EINTR".into()),
            TlsIoError::Vlc(err) => err,
        }
    }
}

impl From<std::io::Error> for TlsIoError {
    fn from(err: std::io::Error) -> Self {
        match err.kind() {
            std::io::ErrorKind::WouldBlock => Self::WouldBlock,
            std::io::ErrorKind::Interrupted => Self::Interrupted,
            _ => Self::Vlc(VlcError::Io(err.to_string())),
        }
    }
}

/// Log severity level matching `msg_Dbg` and `msg_Err` calls in `src/network/tls.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TlsLogLevel {
    Debug,
    Error,
}

/// Recorded log message emitted during TLS setup and handshake.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TlsLogEntry {
    pub level: TlsLogLevel,
    pub message: String,
}

/// Probing function signature for `"tls server"` modules (`int (*probe)(vlc_tls_server_t *, const char *, const char *)`).
pub type TlsServerProbe =
    Arc<dyn Fn(&mut VlcTlsServer, &str, &str) -> VlcResult<()> + Send + Sync>;

/// Probing function signature for `"tls client"` modules (`int (*probe)(vlc_tls_client_t *)`).
pub type TlsClientProbe = Arc<dyn Fn(&mut VlcTlsClient) -> VlcResult<()> + Send + Sync>;

/// Registered `"tls server"` plugin descriptor.
#[derive(Clone)]
pub struct TlsServerPlugin {
    pub name: String,
    pub probe: TlsServerProbe,
}

impl fmt::Debug for TlsServerPlugin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TlsServerPlugin")
            .field("name", &self.name)
            .finish()
    }
}

/// Registered `"tls client"` plugin descriptor.
#[derive(Clone)]
pub struct TlsClientPlugin {
    pub name: String,
    pub probe: TlsClientProbe,
}

impl fmt::Debug for TlsClientPlugin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TlsClientPlugin")
            .field("name", &self.name)
            .finish()
    }
}

/// Lightweight VLC object/module host context for `vlc_tls_ServerCreate` / `vlc_tls_ClientCreate`.
#[derive(Clone)]
pub struct TlsObjectContext {
    pub object_name: String,
    ipv4_timeout_ms: i64,
    server_plugins: Vec<TlsServerPlugin>,
    client_plugins: Vec<TlsClientPlugin>,
    logs: Arc<Mutex<Vec<TlsLogEntry>>>,
}

impl fmt::Debug for TlsObjectContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TlsObjectContext")
            .field("object_name", &self.object_name)
            .field("ipv4_timeout_ms", &self.ipv4_timeout_ms)
            .field("server_plugins", &self.server_plugins.len())
            .field("client_plugins", &self.client_plugins.len())
            .finish()
    }
}

impl Default for TlsObjectContext {
    fn default() -> Self {
        Self::new("vlc")
    }
}

impl TlsObjectContext {
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            ipv4_timeout_ms: DEFAULT_IPV4_TIMEOUT_MS,
            server_plugins: Vec::new(),
            client_plugins: Vec::new(),
            logs: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn set_ipv4_timeout_ms(&mut self, timeout_ms: i64) {
        self.ipv4_timeout_ms = timeout_ms.max(0);
    }

    pub fn ipv4_timeout_ms(&self) -> i64 {
        self.ipv4_timeout_ms
    }

    pub fn register_server_plugin(&mut self, name: impl Into<String>, probe: TlsServerProbe) {
        self.server_plugins.push(TlsServerPlugin {
            name: name.into(),
            probe,
        });
    }

    pub fn register_client_plugin(&mut self, name: impl Into<String>, probe: TlsClientProbe) {
        self.client_plugins.push(TlsClientPlugin {
            name: name.into(),
            probe,
        });
    }

    pub fn child(&self, object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            ipv4_timeout_ms: self.ipv4_timeout_ms,
            server_plugins: self.server_plugins.clone(),
            client_plugins: self.client_plugins.clone(),
            logs: Arc::clone(&self.logs),
        }
    }

    pub fn msg_dbg(&self, message: impl Into<String>) {
        if let Ok(mut guard) = self.logs.lock() {
            guard.push(TlsLogEntry {
                level: TlsLogLevel::Debug,
                message: message.into(),
            });
        }
    }

    pub fn msg_err(&self, message: impl Into<String>) {
        if let Ok(mut guard) = self.logs.lock() {
            guard.push(TlsLogEntry {
                level: TlsLogLevel::Error,
                message: message.into(),
            });
        }
    }

    pub fn logs(&self) -> Vec<TlsLogEntry> {
        match self.logs.lock() {
            Ok(guard) => guard.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }
}

/// Transport layer socket callbacks (`struct vlc_tls_operations`).
pub trait VlcTlsOps: Send {
    fn get_fd(&self, events: &mut PollEvents) -> i32;
    fn readv(&mut self, bufs: &mut [&mut [u8]]) -> Result<usize, TlsIoError>;
    fn writev(&mut self, bufs: &[&[u8]]) -> Result<usize, TlsIoError>;
    fn shutdown(&mut self, duplex: bool) -> VlcResult<()>;
    fn close(&mut self);
}

/// Thread-safe handle to a [`VlcTls`] stream (`vlc_tls_t *`).
pub type VlcTlsHandle = Arc<Mutex<VlcTls>>;

/// Transport layer socket (`vlc_tls_t`).
pub struct VlcTls {
    ops: Box<dyn VlcTlsOps>,
    /// Underlying stream (`struct vlc_tls *p`), if layered (e.g. TLS over TCP).
    pub p: Option<VlcTlsHandle>,
    closed: bool,
}

impl fmt::Debug for VlcTls {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcTls")
            .field("has_parent", &self.p.is_some())
            .field("closed", &self.closed)
            .finish()
    }
}

impl VlcTls {
    pub fn new(ops: Box<dyn VlcTlsOps>) -> Self {
        Self {
            ops,
            p: None,
            closed: false,
        }
    }

    pub fn with_parent(ops: Box<dyn VlcTlsOps>, parent: VlcTlsHandle) -> Self {
        Self {
            ops,
            p: Some(parent),
            closed: false,
        }
    }

    pub fn into_handle(self) -> VlcTlsHandle {
        Arc::new(Mutex::new(self))
    }

    pub fn get_poll_fd(&self, events: &mut PollEvents) -> i32 {
        self.ops.get_fd(events)
    }

    pub fn get_fd(&self) -> i32 {
        let mut events = PollEvents::empty();
        self.get_poll_fd(&mut events)
    }

    pub fn readv(&mut self, bufs: &mut [&mut [u8]]) -> Result<usize, TlsIoError> {
        self.ops.readv(bufs)
    }

    pub fn writev(&mut self, bufs: &[&[u8]]) -> Result<usize, TlsIoError> {
        self.ops.writev(bufs)
    }

    pub fn shutdown(&mut self, duplex: bool) -> VlcResult<()> {
        self.ops.shutdown(duplex)
    }

    /// Terminates this stream layer without destroying `self.p`.
    pub fn close(&mut self) {
        if !self.closed {
            self.closed = true;
            self.ops.close();
        }
    }
}

/// Pure-Rust `std::net::TcpStream` implementation of [`VlcTlsOps`].
pub struct StdTcpTlsStream {
    stream: TcpStream,
    logical_fd: i32,
}

impl StdTcpTlsStream {
    pub fn new(stream: TcpStream, logical_fd: i32) -> Self {
        Self { stream, logical_fd }
    }
}

impl VlcTlsOps for StdTcpTlsStream {
    fn get_fd(&self, _events: &mut PollEvents) -> i32 {
        self.logical_fd
    }

    fn readv(&mut self, bufs: &mut [&mut [u8]]) -> Result<usize, TlsIoError> {
        let mut slices: Vec<IoSliceMut<'_>> =
            bufs.iter_mut().map(|b| IoSliceMut::new(b)).collect();
        self.stream.read_vectored(&mut slices).map_err(Into::into)
    }

    fn writev(&mut self, bufs: &[&[u8]]) -> Result<usize, TlsIoError> {
        let slices: Vec<IoSlice<'_>> = bufs.iter().map(|b| IoSlice::new(b)).collect();
        self.stream.write_vectored(&slices).map_err(Into::into)
    }

    fn shutdown(&mut self, duplex: bool) -> VlcResult<()> {
        let how = if duplex {
            Shutdown::Both
        } else {
            Shutdown::Write
        };
        self.stream
            .shutdown(how)
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn close(&mut self) {
        let _ = self.stream.shutdown(Shutdown::Both);
    }
}

/// Client-side TLS credential operations (`struct vlc_tls_client_operations`).
pub trait VlcTlsClientOps: Send + Sync {
    fn open(
        &self,
        crd: &VlcTlsClient,
        sock: VlcTlsHandle,
        host: Option<&str>,
        alpn: &[&str],
    ) -> VlcResult<VlcTls>;

    fn handshake(
        &self,
        session: &VlcTlsHandle,
        host: Option<&str>,
        service: Option<&str>,
    ) -> VlcResult<(HandshakeStatus, Option<String>)>;

    fn destroy(&self, crd: &mut VlcTlsClient);
}

/// TLS client-side credentials (`vlc_tls_client_t`).
pub struct VlcTlsClient {
    pub ctx: TlsObjectContext,
    ops: Option<Arc<dyn VlcTlsClientOps>>,
    pub sys: Option<Box<dyn Any + Send + Sync>>,
    destroyed: bool,
}

impl fmt::Debug for VlcTlsClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcTlsClient")
            .field("ctx", &self.ctx)
            .field("has_ops", &self.ops.is_some())
            .field("has_sys", &self.sys.is_some())
            .field("destroyed", &self.destroyed)
            .finish()
    }
}

impl VlcTlsClient {
    fn new(ctx: TlsObjectContext) -> Self {
        Self {
            ctx,
            ops: None,
            sys: None,
            destroyed: false,
        }
    }

    pub fn set_ops(&mut self, ops: Arc<dyn VlcTlsClientOps>) {
        self.ops = Some(ops);
    }

    pub fn clear_objres(&mut self) {
        self.ops = None;
        self.sys = None;
    }

    fn destroy_inner(&mut self) {
        if self.destroyed {
            return;
        }
        self.destroyed = true;
        if let Some(ops) = self.ops.take() {
            ops.destroy(self);
        }
        self.clear_objres();
    }
}

impl Drop for VlcTlsClient {
    fn drop(&mut self) {
        self.destroy_inner();
    }
}

/// Server-side TLS credential operations (`struct vlc_tls_server_operations`).
pub trait VlcTlsServerOps: Send + Sync {
    fn open(
        &self,
        crd: &VlcTlsServer,
        sock: VlcTlsHandle,
        alpn: &[&str],
    ) -> VlcResult<VlcTls>;

    fn handshake(&self, session: &VlcTlsHandle) -> VlcResult<(HandshakeStatus, Option<String>)>;

    fn destroy(&self, crd: &mut VlcTlsServer);
}

/// TLS server-side credentials (`vlc_tls_server_t`).
pub struct VlcTlsServer {
    pub ctx: TlsObjectContext,
    ops: Option<Arc<dyn VlcTlsServerOps>>,
    pub sys: Option<Box<dyn Any + Send + Sync>>,
    destroyed: bool,
}

impl fmt::Debug for VlcTlsServer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcTlsServer")
            .field("ctx", &self.ctx)
            .field("has_ops", &self.ops.is_some())
            .field("has_sys", &self.sys.is_some())
            .field("destroyed", &self.destroyed)
            .finish()
    }
}

impl VlcTlsServer {
    fn new(ctx: TlsObjectContext) -> Self {
        Self {
            ctx,
            ops: None,
            sys: None,
            destroyed: false,
        }
    }

    pub fn set_ops(&mut self, ops: Arc<dyn VlcTlsServerOps>) {
        self.ops = Some(ops);
    }

    pub fn clear_objres(&mut self) {
        self.ops = None;
        self.sys = None;
    }

    fn destroy_inner(&mut self) {
        if self.destroyed {
            return;
        }
        self.destroyed = true;
        if let Some(ops) = self.ops.take() {
            ops.destroy(self);
        }
        self.clear_objres();
    }
}

impl Drop for VlcTlsServer {
    fn drop(&mut self) {
        self.destroy_inner();
    }
}

/// System/runtime abstraction for clocks, interruptible polling, DNS resolution,
/// and non-blocking socket creation.
pub trait TlsRuntime: Send + Sync {
    fn tick_now(&self) -> VlcTick;
    fn is_killed(&self) -> bool;
    fn poll_i11e(&self, fds: &mut [PollFd], timeout_ms: i64) -> VlcResult<usize>;
    fn getaddrinfo_i11e(
        &self,
        host: &str,
        port: u16,
        hints: &AddrInfoHints,
    ) -> VlcResult<Vec<SocketAddr>>;
    fn socket_open_addr_info(
        &self,
        addr: SocketAddr,
        defer_connect: bool,
    ) -> VlcResult<VlcTlsHandle>;
}

/// Standard-library implementation of [`TlsRuntime`].
pub struct StdTlsRuntime {
    epoch: Instant,
    killed: Arc<AtomicBool>,
    next_fd: Mutex<i32>,
}

impl Default for StdTlsRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl StdTlsRuntime {
    pub fn new() -> Self {
        Self {
            epoch: Instant::now(),
            killed: Arc::new(AtomicBool::new(false)),
            next_fd: Mutex::new(1),
        }
    }

    pub fn kill_switch(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.killed)
    }
}

impl TlsRuntime for StdTlsRuntime {
    fn tick_now(&self) -> VlcTick {
        let us = self.epoch.elapsed().as_micros();
        let clamped = i64::try_from(us).unwrap_or(i64::MAX - VLC_TICK_0);
        VLC_TICK_0.saturating_add(clamped)
    }

    fn is_killed(&self) -> bool {
        self.killed.load(Ordering::Acquire)
    }

    fn poll_i11e(&self, fds: &mut [PollFd], timeout_ms: i64) -> VlcResult<usize> {
        if self.is_killed() {
            return Err(VlcError::Io("poll interrupted".into()));
        }
        if timeout_ms <= 0 || fds.is_empty() {
            return Ok(0);
        }
        // Portable safe-Rust fallback yielding briefly before retrying non-blocking I/O.
        let slice_ms = timeout_ms.min(5) as u64;
        std::thread::sleep(Duration::from_millis(slice_ms));
        for pfd in fds.iter_mut() {
            pfd.revents = pfd.events;
        }
        Ok(fds.len())
    }

    fn getaddrinfo_i11e(
        &self,
        host: &str,
        port: u16,
        hints: &AddrInfoHints,
    ) -> VlcResult<Vec<SocketAddr>> {
        if self.is_killed() {
            return Err(VlcError::Io("name resolution interrupted".into()));
        }
        if hints.ai_socktype != SOCK_STREAM || hints.ai_protocol != IPPROTO_TCP {
            return Err(VlcError::Unsupported(
                "only TCP SOCK_STREAM resolution is supported".into(),
            ));
        }
        let addrs: Vec<SocketAddr> = (host, port)
            .to_socket_addrs()
            .map_err(|e| VlcError::Io(e.to_string()))?
            .collect();
        if addrs.is_empty() {
            return Err(VlcError::NotFound(format!("no addresses for {host}:{port}")));
        }
        Ok(addrs)
    }

    fn socket_open_addr_info(
        &self,
        addr: SocketAddr,
        _defer_connect: bool,
    ) -> VlcResult<VlcTlsHandle> {
        let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        let _ = stream.set_nonblocking(true);
        let fd = {
            let mut guard = self.next_fd.lock().unwrap_or_else(|p| p.into_inner());
            let id = *guard;
            *guard = guard.saturating_add(1);
            id
        };
        Ok(VlcTls::new(Box::new(StdTcpTlsStream::new(stream, fd))).into_handle())
    }
}

/// RAII equivalent of `vlc_cleanup_push(cleanup_tls, session)` / `vlc_cleanup_pop()`.
struct SessionCleanupGuard {
    session: Option<VlcTlsHandle>,
}

impl SessionCleanupGuard {
    fn new(session: VlcTlsHandle) -> Self {
        Self {
            session: Some(session),
        }
    }

    fn disarm(&mut self) -> Option<VlcTlsHandle> {
        self.session.take()
    }
}

impl Drop for SessionCleanupGuard {
    fn drop(&mut self) {
        if let Some(session) = self.session.take() {
            vlc_tls_session_delete(&session);
        }
    }
}

/// Allocates server TLS credentials (`vlc_tls_ServerCreate`).
///
/// If `key_path` is `None`, `cert_path` is used for both certificate and private key.
pub fn vlc_tls_server_create(
    obj: &TlsObjectContext,
    cert_path: &str,
    key_path: Option<&str>,
) -> VlcResult<VlcTlsServer> {
    let mut srv = VlcTlsServer::new(obj.child("tls server"));
    let key_path = key_path.unwrap_or(cert_path);

    for plugin in &obj.server_plugins {
        if (plugin.probe)(&mut srv, cert_path, key_path).is_ok() && srv.ops.is_some() {
            return Ok(srv);
        }
        srv.clear_objres();
    }

    srv.ctx.msg_err("TLS server plugin not available");
    Err(VlcError::NotFound("TLS server plugin not available".into()))
}

/// Releases server-side TLS credentials (`vlc_tls_ServerDelete`).
pub fn vlc_tls_server_delete(crd: Option<VlcTlsServer>) {
    if let Some(mut crd) = crd {
        crd.destroy_inner();
    }
}

/// Allocates TLS client-side credentials (`vlc_tls_ClientCreate`).
pub fn vlc_tls_client_create(obj: &TlsObjectContext) -> VlcResult<VlcTlsClient> {
    let mut crd = VlcTlsClient::new(obj.child("tls client"));

    for plugin in &obj.client_plugins {
        if (plugin.probe)(&mut crd).is_ok() && crd.ops.is_some() {
            return Ok(crd);
        }
        crd.clear_objres();
    }

    crd.ctx.msg_err("TLS client plugin not available");
    Err(VlcError::NotFound("TLS client plugin not available".into()))
}

/// Releases TLS client-side credentials (`vlc_tls_ClientDelete`).
pub fn vlc_tls_client_delete(crd: Option<VlcTlsClient>) {
    if let Some(mut crd) = crd {
        crd.destroy_inner();
    }
}

/// Destroys a TLS session without closing its underlying stream `p` (`vlc_tls_SessionDelete`).
pub fn vlc_tls_session_delete(session: &VlcTlsHandle) {
    let mut guard = match session.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.close();
}

/// Closes a TLS stream and recursively deletes all underlying streams in `p` (`vlc_tls_Close`).
pub fn vlc_tls_close(session: VlcTlsHandle) {
    let mut current = Some(session);
    while let Some(node) = current {
        let parent = {
            let mut guard = match node.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            let parent = guard.p.take();
            guard.close();
            parent
        };
        current = parent;
    }
}

/// Queries the underlying poll file descriptor and updates `events` (`vlc_tls_GetPollFD`).
pub fn vlc_tls_get_poll_fd(tls: &VlcTlsHandle, events: &mut PollEvents) -> VlcResult<i32> {
    let guard = tls
        .lock()
        .map_err(|_| VlcError::Generic("TLS stream lock poisoned".into()))?;
    Ok(guard.get_poll_fd(events))
}

/// Queries the underlying file descriptor (`vlc_tls_GetFD`).
pub fn vlc_tls_get_fd(tls: &VlcTlsHandle) -> VlcResult<i32> {
    let mut events = PollEvents::empty();
    vlc_tls_get_poll_fd(tls, &mut events)
}

/// Sends a clean TLS/transport shutdown notification (`vlc_tls_Shutdown`).
pub fn vlc_tls_shutdown(tls: &VlcTlsHandle, duplex: bool) -> VlcResult<()> {
    let mut guard = tls
        .lock()
        .map_err(|_| VlcError::Generic("TLS stream lock poisoned".into()))?;
    guard.shutdown(duplex)
}

/// Performs one step of a server-side TLS handshake (`vlc_tls_SessionHandshake`).
pub fn vlc_tls_session_handshake(
    crd: &VlcTlsServer,
    tls: &VlcTlsHandle,
) -> VlcResult<(HandshakeStatus, Option<String>)> {
    let ops = crd
        .ops
        .as_ref()
        .ok_or_else(|| VlcError::InvalidArg("TLS server has no operations table".into()))?;
    ops.handshake(tls)
}

/// Initiates a client TLS session and drives its non-blocking handshake until completion,
/// cancellation, error, or `"ipv4-timeout"` expiration (`vlc_tls_ClientSessionCreate`).
///
/// On success, returns `(session, negotiated_alpn)` with `session.p = Some(sock)`.
/// On failure, `session` is deleted without closing `sock`, matching upstream `tls.c`.
pub fn vlc_tls_client_session_create(
    crd: &VlcTlsClient,
    sock: VlcTlsHandle,
    host: Option<&str>,
    service: Option<&str>,
    alpn: &[&str],
    runtime: &dyn TlsRuntime,
) -> VlcResult<(VlcTlsHandle, Option<String>)> {
    let ops = crd
        .ops
        .as_ref()
        .cloned()
        .ok_or_else(|| VlcError::InvalidArg("TLS client has no operations table".into()))?;

    let mut session = ops.open(crd, sock.clone(), host, alpn)?;
    session.p = Some(sock.clone());
    let session_handle = session.into_handle();

    let mut guard = SessionCleanupGuard::new(session_handle.clone());
    let mut deadline = runtime.tick_now();
    deadline = deadline.saturating_add(vlc_tick_from_ms(crd.ctx.ipv4_timeout_ms()));

    loop {
        let (status, alp) = match ops.handshake(&session_handle, host, service) {
            Ok(res) => res,
            Err(err) => {
                crd.ctx.msg_err("TLS session handshake error");
                return Err(err);
            }
        };

        if status == HandshakeStatus::Complete {
            let disarmed = guard
                .disarm()
                .ok_or_else(|| VlcError::Generic("TLS session missing after handshake".into()))?;
            return Ok((disarmed, alp));
        }

        if runtime.is_killed() {
            return Err(VlcError::Io("TLS session handshake interrupted".into()));
        }

        let mut now = runtime.tick_now();
        if now > deadline {
            now = deadline;
        }

        let mut events = match status {
            HandshakeStatus::WantRead => PollEvents::new(POLLIN),
            HandshakeStatus::WantWrite => PollEvents::new(POLLOUT),
            HandshakeStatus::Complete => unreachable!(),
        };

        let fd = vlc_tls_get_poll_fd(&sock, &mut events)?;
        let mut ufd = [PollFd {
            fd,
            events,
            revents: PollEvents::empty(),
        }];

        let timeout_ms = ms_from_vlc_tick(deadline.saturating_sub(now));
        let poll_res = runtime.poll_i11e(&mut ufd, timeout_ms);
        if let Ok(0) = poll_res {
            crd.ctx.msg_err("TLS session handshake timeout");
            return Err(VlcError::Timeout);
        }
    }
}

/// Creates a TLS server session without performing network I/O (`vlc_tls_ServerSessionCreate`).
pub fn vlc_tls_server_session_create(
    crd: &VlcTlsServer,
    sock: VlcTlsHandle,
    alpn: &[&str],
) -> VlcResult<VlcTlsHandle> {
    let ops = crd
        .ops
        .as_ref()
        .ok_or_else(|| VlcError::InvalidArg("TLS server has no operations table".into()))?;

    let mut session = ops.open(crd, sock.clone(), alpn)?;
    session.p = Some(sock);
    Ok(session.into_handle())
}

/// Resolves `name:port`, opens TCP connections across candidate addresses, and initiates
/// a client TLS session (`vlc_tls_SocketOpenTLS`).
pub fn vlc_tls_socket_open_tls(
    creds: &VlcTlsClient,
    name: &str,
    port: u16,
    service: Option<&str>,
    alpn: &[&str],
    runtime: &dyn TlsRuntime,
) -> VlcResult<(VlcTlsHandle, Option<String>)> {
    let hints = AddrInfoHints::tcp_stream();

    creds.ctx.msg_dbg(format!("resolving {name} ..."));

    let addrs = match runtime.getaddrinfo_i11e(name, port, &hints) {
        Ok(list) => list,
        Err(err) => {
            creds
                .ctx
                .msg_err(format!("cannot resolve {name} port {port}: {err}"));
            return Err(err);
        }
    };

    let mut last_err = None;
    for addr in addrs {
        let tcp = match runtime.socket_open_addr_info(addr, true) {
            Ok(sock) => sock,
            Err(err) => {
                creds.ctx.msg_err(format!("socket error: {err}"));
                last_err = Some(err);
                continue;
            }
        };

        match vlc_tls_client_session_create(creds, tcp.clone(), Some(name), service, alpn, runtime)
        {
            Ok((tls, alp)) => return Ok((tls, alp)),
            Err(err) => {
                creds.ctx.msg_err(format!("connection error: {err}"));
                vlc_tls_session_delete(&tcp);
                last_err = Some(err);
            }
        }
    }

    Err(last_err.unwrap_or_else(|| VlcError::Io(format!("unable to connect to {name}:{port}"))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::net::{IpAddr, Ipv4Addr};
    use std::sync::atomic::AtomicUsize;

    struct MockSocketStream {
        id: &'static str,
        fd: i32,
        extra_poll_flag: u16,
        events_log: Arc<Mutex<Vec<String>>>,
    }

    impl VlcTlsOps for MockSocketStream {
        fn get_fd(&self, events: &mut PollEvents) -> i32 {
            events.insert(self.extra_poll_flag);
            self.fd
        }

        fn readv(&mut self, _bufs: &mut [&mut [u8]]) -> Result<usize, TlsIoError> {
            Err(TlsIoError::WouldBlock)
        }

        fn writev(&mut self, bufs: &[&[u8]]) -> Result<usize, TlsIoError> {
            Ok(bufs.iter().map(|b| b.len()).sum())
        }

        fn shutdown(&mut self, duplex: bool) -> VlcResult<()> {
            self.events_log
                .lock()
                .unwrap()
                .push(format!("shutdown:{}:duplex={duplex}", self.id));
            Ok(())
        }

        fn close(&mut self) {
            self.events_log
                .lock()
                .unwrap()
                .push(format!("close:{}", self.id));
        }
    }

    struct MockTlsSessionOps {
        id: &'static str,
        events_log: Arc<Mutex<Vec<String>>>,
    }

    impl VlcTlsOps for MockTlsSessionOps {
        fn get_fd(&self, _events: &mut PollEvents) -> i32 {
            -1
        }

        fn readv(&mut self, _bufs: &mut [&mut [u8]]) -> Result<usize, TlsIoError> {
            Ok(0)
        }

        fn writev(&mut self, bufs: &[&[u8]]) -> Result<usize, TlsIoError> {
            Ok(bufs.iter().map(|b| b.len()).sum())
        }

        fn shutdown(&mut self, duplex: bool) -> VlcResult<()> {
            self.events_log
                .lock()
                .unwrap()
                .push(format!("shutdown:{}:duplex={duplex}", self.id));
            Ok(())
        }

        fn close(&mut self) {
            self.events_log
                .lock()
                .unwrap()
                .push(format!("close:{}", self.id));
        }
    }

    struct MockClientOps {
        steps: Mutex<VecDeque<VlcResult<(HandshakeStatus, Option<String>)>>>,
        events_log: Arc<Mutex<Vec<String>>>,
        destroy_count: Arc<AtomicUsize>,
    }

    impl VlcTlsClientOps for MockClientOps {
        fn open(
            &self,
            _crd: &VlcTlsClient,
            _sock: VlcTlsHandle,
            _host: Option<&str>,
            _alpn: &[&str],
        ) -> VlcResult<VlcTls> {
            Ok(VlcTls::new(Box::new(MockTlsSessionOps {
                id: "tls",
                events_log: Arc::clone(&self.events_log),
            })))
        }

        fn handshake(
            &self,
            _session: &VlcTlsHandle,
            _host: Option<&str>,
            _service: Option<&str>,
        ) -> VlcResult<(HandshakeStatus, Option<String>)> {
            self.steps
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(Ok((HandshakeStatus::Complete, None)))
        }

        fn destroy(&self, _crd: &mut VlcTlsClient) {
            self.destroy_count.fetch_add(1, Ordering::SeqCst);
        }
    }

    struct MockServerOps {
        steps: Mutex<VecDeque<VlcResult<(HandshakeStatus, Option<String>)>>>,
        events_log: Arc<Mutex<Vec<String>>>,
        destroy_count: Arc<AtomicUsize>,
    }

    impl VlcTlsServerOps for MockServerOps {
        fn open(
            &self,
            _crd: &VlcTlsServer,
            _sock: VlcTlsHandle,
            _alpn: &[&str],
        ) -> VlcResult<VlcTls> {
            self.events_log
                .lock()
                .unwrap()
                .push("server_open".to_string());
            Ok(VlcTls::new(Box::new(MockTlsSessionOps {
                id: "srv_tls",
                events_log: Arc::clone(&self.events_log),
            })))
        }

        fn handshake(&self, _session: &VlcTlsHandle) -> VlcResult<(HandshakeStatus, Option<String>)> {
            self.steps
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(Ok((HandshakeStatus::Complete, None)))
        }

        fn destroy(&self, _crd: &mut VlcTlsServer) {
            self.destroy_count.fetch_add(1, Ordering::SeqCst);
        }
    }

    struct MockRuntime {
        now_tick: Mutex<VlcTick>,
        tick_step: VlcTick,
        killed: AtomicBool,
        poll_returns: Mutex<VecDeque<VlcResult<usize>>>,
        poll_recorded: Mutex<Vec<(PollFd, i64)>>,
        resolved_addrs: VlcResult<Vec<SocketAddr>>,
        socket_outcomes: Mutex<VecDeque<VlcResult<VlcTlsHandle>>>,
    }

    impl MockRuntime {
        fn new() -> Self {
            Self {
                now_tick: Mutex::new(VLC_TICK_0),
                tick_step: 0,
                killed: AtomicBool::new(false),
                poll_returns: Mutex::new(VecDeque::new()),
                poll_recorded: Mutex::new(Vec::new()),
                resolved_addrs: Ok(Vec::new()),
                socket_outcomes: Mutex::new(VecDeque::new()),
            }
        }
    }

    impl TlsRuntime for MockRuntime {
        fn tick_now(&self) -> VlcTick {
            let mut guard = self.now_tick.lock().unwrap();
            let current = *guard;
            *guard = current.saturating_add(self.tick_step);
            current
        }

        fn is_killed(&self) -> bool {
            self.killed.load(Ordering::Acquire)
        }

        fn poll_i11e(&self, fds: &mut [PollFd], timeout_ms: i64) -> VlcResult<usize> {
            if let Some(first) = fds.first_mut() {
                first.revents = first.events;
                self.poll_recorded.lock().unwrap().push((*first, timeout_ms));
            }
            self.poll_returns
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(Ok(1))
        }

        fn getaddrinfo_i11e(
            &self,
            _host: &str,
            _port: u16,
            _hints: &AddrInfoHints,
        ) -> VlcResult<Vec<SocketAddr>> {
            self.resolved_addrs.clone()
        }

        fn socket_open_addr_info(
            &self,
            _addr: SocketAddr,
            _defer_connect: bool,
        ) -> VlcResult<VlcTlsHandle> {
            self.socket_outcomes
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or_else(|| Err(VlcError::Io("no mock sockets left".into())))
        }
    }

    #[test]
    fn test_server_and_client_create_probe_and_fallback() {
        let mut ctx = TlsObjectContext::new("root");
        let empty_err = vlc_tls_client_create(&ctx).unwrap_err();
        assert!(matches!(empty_err, VlcError::NotFound(_)));
        assert!(
            ctx.logs()
                .iter()
                .any(|e| e.level == TlsLogLevel::Error && e.message.contains("TLS client plugin"))
        );

        let destroy_srv = Arc::new(AtomicUsize::new(0));
        let destroy_srv_clone = Arc::clone(&destroy_srv);
        let events_log = Arc::new(Mutex::new(Vec::new()));
        let seen_key = Arc::new(Mutex::new(String::new()));
        let seen_key_clone = Arc::clone(&seen_key);

        ctx.register_server_plugin(
            "failing-srv",
            Arc::new(|srv, _cert, _key| {
                srv.sys = Some(Box::new(42_u32));
                Err(VlcError::Unsupported("not available".into()))
            }),
        );
        ctx.register_server_plugin(
            "ok-srv",
            Arc::new(move |srv, cert, key| {
                assert!(srv.sys.is_none(), "objres should be cleared between probes");
                *seen_key_clone.lock().unwrap() = format!("{cert}:{key}");
                srv.set_ops(Arc::new(MockServerOps {
                    steps: Mutex::new(VecDeque::new()),
                    events_log: Arc::new(Mutex::new(Vec::new())),
                    destroy_count: Arc::clone(&destroy_srv_clone),
                }));
                Ok(())
            }),
        );

        let srv = vlc_tls_server_create(&ctx, "/etc/vlc/cert.pem", None).unwrap();
        assert_eq!(
            seen_key.lock().unwrap().as_str(),
            "/etc/vlc/cert.pem:/etc/vlc/cert.pem"
        );
        vlc_tls_server_delete(Some(srv));
        assert_eq!(destroy_srv.load(Ordering::SeqCst), 1);

        let destroy_cli = Arc::new(AtomicUsize::new(0));
        let destroy_cli_clone = Arc::clone(&destroy_cli);
        ctx.register_client_plugin(
            "ok-cli",
            Arc::new(move |crd| {
                crd.set_ops(Arc::new(MockClientOps {
                    steps: Mutex::new(VecDeque::new()),
                    events_log: Arc::clone(&events_log),
                    destroy_count: Arc::clone(&destroy_cli_clone),
                }));
                Ok(())
            }),
        );
        let cli = vlc_tls_client_create(&ctx).unwrap();
        vlc_tls_client_delete(Some(cli));
        assert_eq!(destroy_cli.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn test_client_session_create_handshake_state_machine_and_alpn() {
        let events_log = Arc::new(Mutex::new(Vec::new()));
        let destroy_cli = Arc::new(AtomicUsize::new(0));

        let mut ctx = TlsObjectContext::new("root");
        ctx.set_ipv4_timeout_ms(2_000);
        let client_ops = Arc::new(MockClientOps {
            steps: Mutex::new(VecDeque::from([
                Ok((HandshakeStatus::WantRead, None)),
                Ok((HandshakeStatus::WantWrite, None)),
                Ok((HandshakeStatus::Complete, Some("h2".to_string()))),
            ])),
            events_log: Arc::clone(&events_log),
            destroy_count: Arc::clone(&destroy_cli),
        });
        ctx.register_client_plugin(
            "mock-cli",
            Arc::new(move |crd| {
                crd.set_ops(Arc::clone(&client_ops) as Arc<dyn VlcTlsClientOps>);
                Ok(())
            }),
        );

        let crd = vlc_tls_client_create(&ctx).unwrap();
        let sock = VlcTls::new(Box::new(MockSocketStream {
            id: "tcp",
            fd: 17,
            extra_poll_flag: 0,
            events_log: Arc::clone(&events_log),
        }))
        .into_handle();

        let runtime = MockRuntime::new();
        let (session, alp) = vlc_tls_client_session_create(
            &crd,
            sock,
            Some("example.com"),
            Some("https"),
            &["h2", "http/1.1"],
            &runtime,
        )
        .unwrap();

        assert_eq!(alp.as_deref(), Some("h2"));
        let polls = runtime.poll_recorded.lock().unwrap();
        assert_eq!(polls.len(), 2);
        assert_eq!(polls[0].0.fd, 17);
        assert_eq!(polls[0].0.events, PollEvents::new(POLLIN));
        assert_eq!(polls[0].1, 2_000);
        assert_eq!(polls[1].0.events, PollEvents::new(POLLOUT));

        vlc_tls_close(session);
        assert_eq!(
            *events_log.lock().unwrap(),
            vec!["close:tls".to_string(), "close:tcp".to_string()]
        );
    }

    #[test]
    fn test_client_session_create_timeout_and_kill_preserve_underlying_sock() {
        let events_log = Arc::new(Mutex::new(Vec::new()));
        let mut ctx = TlsObjectContext::new("root");
        ctx.set_ipv4_timeout_ms(1_000);

        let client_ops = Arc::new(MockClientOps {
            steps: Mutex::new(VecDeque::from([Ok((HandshakeStatus::WantRead, None))])),
            events_log: Arc::clone(&events_log),
            destroy_count: Arc::new(AtomicUsize::new(0)),
        });
        ctx.register_client_plugin(
            "mock-cli",
            Arc::new(move |crd| {
                crd.set_ops(Arc::clone(&client_ops) as Arc<dyn VlcTlsClientOps>);
                Ok(())
            }),
        );
        let crd = vlc_tls_client_create(&ctx).unwrap();
        let sock = VlcTls::new(Box::new(MockSocketStream {
            id: "tcp",
            fd: 9,
            extra_poll_flag: 0,
            events_log: Arc::clone(&events_log),
        }))
        .into_handle();

        let runtime = MockRuntime::new();
        runtime.poll_returns.lock().unwrap().push_back(Ok(0));

        let err = vlc_tls_client_session_create(
            &crd,
            sock.clone(),
            Some("timeout.test"),
            Some("https"),
            &[],
            &runtime,
        )
        .unwrap_err();
        assert_eq!(err, VlcError::Timeout);
        assert!(
            ctx.logs()
                .iter()
                .any(|l| l.message == "TLS session handshake timeout")
        );
        // Only TLS session deleted; underlying TCP sock remains open for caller cleanup.
        assert_eq!(*events_log.lock().unwrap(), vec!["close:tls".to_string()]);
        vlc_tls_session_delete(&sock);
        assert_eq!(
            *events_log.lock().unwrap(),
            vec!["close:tls".to_string(), "close:tcp".to_string()]
        );

        // Now verify interruption via vlc_killed() also cleans up the TLS session only.
        events_log.lock().unwrap().clear();
        let client_ops_kill = Arc::new(MockClientOps {
            steps: Mutex::new(VecDeque::from([Ok((HandshakeStatus::WantRead, None))])),
            events_log: Arc::clone(&events_log),
            destroy_count: Arc::new(AtomicUsize::new(0)),
        });
        let mut ctx_kill = TlsObjectContext::new("kill");
        ctx_kill.register_client_plugin(
            "mock-cli",
            Arc::new(move |crd| {
                crd.set_ops(Arc::clone(&client_ops_kill) as Arc<dyn VlcTlsClientOps>);
                Ok(())
            }),
        );
        let crd_kill = vlc_tls_client_create(&ctx_kill).unwrap();
        let sock_kill = VlcTls::new(Box::new(MockSocketStream {
            id: "tcp_kill",
            fd: 10,
            extra_poll_flag: 0,
            events_log: Arc::clone(&events_log),
        }))
        .into_handle();
        let runtime_kill = MockRuntime::new();
        runtime_kill.killed.store(true, Ordering::Release);

        let kill_err = vlc_tls_client_session_create(
            &crd_kill,
            sock_kill,
            Some("killed.test"),
            Some("https"),
            &[],
            &runtime_kill,
        )
        .unwrap_err();
        assert!(matches!(kill_err, VlcError::Io(_)));
        assert_eq!(*events_log.lock().unwrap(), vec!["close:tls".to_string()]);
    }

    #[test]
    fn test_socket_open_tls_addr_failover_and_cleanup() {
        let events_log = Arc::new(Mutex::new(Vec::new()));
        let mut ctx = TlsObjectContext::new("root");
        let client_ops = Arc::new(MockClientOps {
            steps: Mutex::new(VecDeque::from([
                Err(VlcError::Io("reset by peer".into())),
                Ok((HandshakeStatus::Complete, Some("http/1.1".to_string()))),
            ])),
            events_log: Arc::clone(&events_log),
            destroy_count: Arc::new(AtomicUsize::new(0)),
        });
        ctx.register_client_plugin(
            "mock-cli",
            Arc::new(move |crd| {
                crd.set_ops(Arc::clone(&client_ops) as Arc<dyn VlcTlsClientOps>);
                Ok(())
            }),
        );
        let crd = vlc_tls_client_create(&ctx).unwrap();

        let sock2 = VlcTls::new(Box::new(MockSocketStream {
            id: "tcp2",
            fd: 21,
            extra_poll_flag: 0,
            events_log: Arc::clone(&events_log),
        }))
        .into_handle();
        let sock3 = VlcTls::new(Box::new(MockSocketStream {
            id: "tcp3",
            fd: 22,
            extra_poll_flag: 0,
            events_log: Arc::clone(&events_log),
        }))
        .into_handle();

        let mut runtime = MockRuntime::new();
        runtime.resolved_addrs = Ok(vec![
            SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1)), 443),
            SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 0, 2, 2)), 443),
            SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 0, 2, 3)), 443),
        ]);
        *runtime.socket_outcomes.lock().unwrap() = VecDeque::from([
            Err(VlcError::Io("connect refused".into())),
            Ok(sock2),
            Ok(sock3),
        ]);

        let (tls, alp) = vlc_tls_socket_open_tls(
            &crd,
            "media.example.org",
            443,
            Some("https"),
            &["http/1.1"],
            &runtime,
        )
        .unwrap();

        assert_eq!(alp.as_deref(), Some("http/1.1"));
        vlc_tls_close(tls);

        assert_eq!(
            *events_log.lock().unwrap(),
            vec![
                "close:tls".to_string(),
                "close:tcp2".to_string(),
                "close:tls".to_string(),
                "close:tcp3".to_string(),
            ]
        );
    }

    #[test]
    fn test_server_session_create_and_handshake() {
        let events_log = Arc::new(Mutex::new(Vec::new()));
        let destroy_srv = Arc::new(AtomicUsize::new(0));
        let mut ctx = TlsObjectContext::new("root");
        let server_ops = Arc::new(MockServerOps {
            steps: Mutex::new(VecDeque::from([
                Ok((HandshakeStatus::WantRead, None)),
                Ok((HandshakeStatus::Complete, Some("h2".to_string()))),
            ])),
            events_log: Arc::clone(&events_log),
            destroy_count: Arc::clone(&destroy_srv),
        });
        ctx.register_server_plugin(
            "mock-srv",
            Arc::new(move |srv, _cert, _key| {
                srv.set_ops(Arc::clone(&server_ops) as Arc<dyn VlcTlsServerOps>);
                Ok(())
            }),
        );

        let srv = vlc_tls_server_create(&ctx, "cert.pem", Some("key.pem")).unwrap();
        let sock = VlcTls::new(Box::new(MockSocketStream {
            id: "srv_tcp",
            fd: 33,
            extra_poll_flag: 0,
            events_log: Arc::clone(&events_log),
        }))
        .into_handle();

        let session = vlc_tls_server_session_create(&srv, sock, &["h2"]).unwrap();
        assert_eq!(vlc_tls_get_fd(&session).unwrap(), -1);
        assert_eq!(
            vlc_tls_session_handshake(&srv, &session).unwrap(),
            (HandshakeStatus::WantRead, None)
        );
        assert_eq!(
            vlc_tls_session_handshake(&srv, &session).unwrap(),
            (HandshakeStatus::Complete, Some("h2".to_string()))
        );
        vlc_tls_shutdown(&session, true).unwrap();
        vlc_tls_close(session);

        assert_eq!(
            *events_log.lock().unwrap(),
            vec![
                "server_open".to_string(),
                "shutdown:srv_tls:duplex=true".to_string(),
                "close:srv_tls".to_string(),
                "close:srv_tcp".to_string(),
            ]
        );
        assert_eq!(
            HandshakeStatus::from_c_code(2).unwrap().to_c_code(),
            2
        );
    }
}
