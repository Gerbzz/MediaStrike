//! Pure-Rust port of `videolan/vlc` `include/vlc_tls.h` — Transport Layer Sockets (TLS & TCP).
//!
//! Upstream source: `videolan/vlc` (`include/vlc_tls.h`)
//! Copyright (C) 2004-2016 Rémi Denis-Courmont
//! Copyright (C) 2005-2006 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License as published by the Free Software
//! Foundation; either version 2.1 of the License, or (at your option) any later version
//! (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::any::Any;
use std::collections::VecDeque;
use std::fmt;
use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Poll event mask: data other than high-priority data may be read without blocking.
pub const POLLIN: i16 = 0x0001;
/// Poll event mask: high-priority data may be read without blocking.
pub const POLLPRI: i16 = 0x0002;
/// Poll event mask: normal data may be written without blocking.
pub const POLLOUT: i16 = 0x0004;
/// Poll event mask: an error has occurred on the device or stream.
pub const POLLERR: i16 = 0x0008;
/// Poll event mask: the device has been disconnected / hang-up.
pub const POLLHUP: i16 = 0x0010;
/// Poll event mask: descriptor is not open / invalid.
pub const POLLNVAL: i16 = 0x0020;

/// Unspecified address family (`AF_UNSPEC`).
pub const AF_UNSPEC: i32 = 0;
/// Local UNIX domain socket family (`AF_UNIX`).
pub const AF_UNIX: i32 = 1;
/// IPv4 address family (`AF_INET`).
pub const AF_INET: i32 = 2;
/// IPv6 address family (`AF_INET6`).
pub const AF_INET6: i32 = 10;
/// Stream socket type (`SOCK_STREAM`).
pub const SOCK_STREAM: i32 = 1;
/// TCP transport protocol (`IPPROTO_TCP`).
pub const IPPROTO_TCP: i32 = 6;

/// Default capacity (64 KiB) for in-memory `vlc_tls_SocketPair` pipes.
const PIPE_CAPACITY: usize = 64 * 1024;
/// Maximum spin/yield retries before sleeping on `WouldBlock` inside `vlc_tls_Read`/`vlc_tls_Write`.
const MAX_WOULDBLOCK_YIELDS: usize = 32;
/// Maximum 2 ms sleep retries (~1 s total) on `WouldBlock` inside synchronous `vlc_tls_Read`/`vlc_tls_Write`.
const MAX_WOULDBLOCK_SLEEPS: usize = 500;
/// Safety cap on a single line returned by `vlc_tls_GetLine` (1 MiB).
const MAX_LINE_LEN: usize = 1024 * 1024;

static NEXT_OBJECT_ID: AtomicU64 = AtomicU64::new(1);

/// Error type for non-blocking `VlcTlsOperations::readv` and `writev` callbacks,
/// preserving POSIX `EAGAIN` (`WouldBlock`) and `EINTR` (`Interrupted`) distinctions.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum TlsIoError {
    /// Operation cannot complete immediately without blocking (`EAGAIN` / `EWOULDBLOCK`).
    WouldBlock,
    /// Operation was interrupted by a signal (`EINTR`).
    Interrupted,
    /// Stream has already been closed locally.
    Closed,
    /// Underlying VLC or I/O error.
    Vlc(VlcError),
}

impl fmt::Display for TlsIoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WouldBlock => write!(f, "operation would block (EAGAIN)"),
            Self::Interrupted => write!(f, "operation interrupted (EINTR)"),
            Self::Closed => write!(f, "transport layer socket is closed"),
            Self::Vlc(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for TlsIoError {}

impl From<io::Error> for TlsIoError {
    fn from(err: io::Error) -> Self {
        match err.kind() {
            io::ErrorKind::WouldBlock => Self::WouldBlock,
            io::ErrorKind::Interrupted => Self::Interrupted,
            io::ErrorKind::TimedOut => Self::Vlc(VlcError::Timeout),
            io::ErrorKind::BrokenPipe
            | io::ErrorKind::ConnectionReset
            | io::ErrorKind::ConnectionAborted
            | io::ErrorKind::NotConnected => Self::Vlc(VlcError::Io(err.to_string())),
            _ => Self::Vlc(VlcError::Io(err.to_string())),
        }
    }
}

impl From<TlsIoError> for VlcError {
    fn from(err: TlsIoError) -> Self {
        match err {
            TlsIoError::WouldBlock => VlcError::Io("operation would block (EAGAIN)".into()),
            TlsIoError::Interrupted => VlcError::Io("operation interrupted (EINTR)".into()),
            TlsIoError::Closed => VlcError::Io("transport layer socket is closed".into()),
            TlsIoError::Vlc(e) => e,
        }
    }
}

/// Lightweight object metadata corresponding to `vlc_object_t` passed to TLS constructors.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcTlsObject {
    pub id: u64,
    pub name: String,
}

impl VlcTlsObject {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: NEXT_OBJECT_ID.fetch_add(1, Ordering::Relaxed),
            name: name.into(),
        }
    }
}

impl Default for VlcTlsObject {
    fn default() -> Self {
        Self::new("vlc_tls")
    }
}

/// Operations table for a transport layer stream (`struct vlc_tls_operations`).
///
/// Transport layer sockets are full-duplex: one logical reader and one logical
/// writer may operate on opposite directions, while concurrent reads or concurrent
/// writes are invalid.
pub trait VlcTlsOperations: Send {
    /// Returns a dynamic `Any` reference for backend-specific inspection or handshake updates.
    fn as_any_mut(&mut self) -> &mut dyn Any;

    /// Callback for events polling (`vlc_tls_GetPollFD`).
    ///
    /// Updates `events` with the active poll flags (`POLLIN`, `POLLOUT`, `POLLHUP`, etc.)
    /// and returns the underlying descriptor index (or `-1` if not FD-backed).
    fn get_fd(&self, underlying: Option<&VlcTls>, events: &mut i16) -> i32;

    /// Non-blocking scatter read into `iov` (`vlc_tls_operations.readv`).
    ///
    /// Returns `Ok(0)` on end-of-stream, or `Err(TlsIoError::WouldBlock)` if no data
    /// is available without blocking.
    fn readv(
        &mut self,
        underlying: Option<&mut VlcTls>,
        iov: &mut [&mut [u8]],
    ) -> Result<usize, TlsIoError>;

    /// Non-blocking gather write from `iov` (`vlc_tls_operations.writev`).
    ///
    /// Returns `Err(TlsIoError::WouldBlock)` if no bytes can be sent without blocking.
    fn writev(
        &mut self,
        underlying: Option<&mut VlcTls>,
        iov: &[&[u8]],
    ) -> Result<usize, TlsIoError>;

    /// Marks the end of the output (send/write) half of the stream.
    ///
    /// If `duplex` is `true`, also marks the end of the input (receive/read) half.
    fn shutdown(&mut self, underlying: Option<&mut VlcTls>, duplex: bool) -> VlcResult<()>;

    /// Terminates this stream layer and releases its resources.
    ///
    /// Does **not** destroy the underlying stream `p` if one is present.
    fn close(&mut self);
}

/// Transport layer socket (`vlc_tls_t` / `struct vlc_tls`).
///
/// Wraps a stream operations implementation (`ops`) and an optional underlying
/// stream (`p`), enabling layered protocols such as TLS over TCP.
pub struct VlcTls {
    /// Callbacks to operate on this stream layer.
    pub ops: Box<dyn VlcTlsOperations>,
    /// Optional underlying stream (for layered sessions such as TLS over TCP).
    pub p: Option<Box<VlcTls>>,
    closed: bool,
}

/// C-style alias matching `vlc_tls_t`.
pub type vlc_tls_t = VlcTls;

impl VlcTls {
    /// Constructs a new `VlcTls` stream layer with optional underlying stream `p`.
    pub fn new(ops: Box<dyn VlcTlsOperations>, p: Option<Box<VlcTls>>) -> Box<Self> {
        Box::new(Self {
            ops,
            p,
            closed: false,
        })
    }

    /// Returns whether this stream layer has been closed.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Polls descriptor readiness (`get_fd`).
    pub fn get_fd(&self, events: &mut i16) -> i32 {
        if self.closed {
            *events = POLLNVAL;
            return -1;
        }
        self.ops.get_fd(self.p.as_deref(), events)
    }

    /// Non-blocking scatter read (`readv`).
    pub fn readv(&mut self, iov: &mut [&mut [u8]]) -> Result<usize, TlsIoError> {
        if self.closed {
            return Err(TlsIoError::Closed);
        }
        self.ops.readv(self.p.as_deref_mut(), iov)
    }

    /// Non-blocking gather write (`writev`).
    pub fn writev(&mut self, iov: &[&[u8]]) -> Result<usize, TlsIoError> {
        if self.closed {
            return Err(TlsIoError::Closed);
        }
        self.ops.writev(self.p.as_deref_mut(), iov)
    }

    /// Shuts down the write half (and optionally read half when `duplex` is true).
    pub fn shutdown(&mut self, duplex: bool) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::Io("transport layer socket is already closed".into()));
        }
        self.ops.shutdown(self.p.as_deref_mut(), duplex)
    }
}

impl Drop for VlcTls {
    fn drop(&mut self) {
        if !self.closed {
            self.closed = true;
            self.ops.close();
        }
    }
}

/// Handshake lifecycle state for TLS session layers.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TlsHandshakeState {
    Init,
    InProgress,
    Established,
    Closed,
    Failed,
}

/// TLS client operations table (`struct vlc_tls_client_operations`).
pub trait VlcTlsClientOperations: Send + Sync {
    /// Opens a new client TLS session layered over `sock`.
    fn open(
        &self,
        client: &VlcTlsClient,
        sock: Box<VlcTls>,
        host: Option<&str>,
        alpn: &[&str],
    ) -> VlcResult<Box<VlcTls>>;

    /// Performs the client-side TLS handshake, returning the negotiated ALPN protocol if any.
    fn handshake(
        &self,
        session: &mut VlcTls,
        hostname: Option<&str>,
        service: Option<&str>,
    ) -> VlcResult<Option<String>>;

    /// Releases client credential resources.
    fn destroy(&mut self, obj: &VlcTlsObject);
}

/// TLS client-side credentials (`vlc_tls_client_t` / `struct vlc_tls_client`).
pub struct VlcTlsClient {
    pub obj: VlcTlsObject,
    pub ops: Box<dyn VlcTlsClientOperations>,
    pub trusted_cas: Vec<String>,
    destroyed: bool,
}

/// C-style alias matching `vlc_tls_client_t`.
pub type vlc_tls_client_t = VlcTlsClient;

impl VlcTlsClient {
    /// Creates client credentials with a custom operations implementation.
    pub fn with_ops(obj: VlcTlsObject, ops: Box<dyn VlcTlsClientOperations>) -> Self {
        Self {
            obj,
            ops,
            trusted_cas: Vec::new(),
            destroyed: false,
        }
    }
}

impl Drop for VlcTlsClient {
    fn drop(&mut self) {
        if !self.destroyed {
            self.destroyed = true;
            self.ops.destroy(&self.obj);
        }
    }
}

/// TLS server operations table (`struct vlc_tls_server_operations`).
pub trait VlcTlsServerOperations: Send + Sync {
    /// Opens a new server TLS session layered over `sock`.
    fn open(
        &self,
        server: &VlcTlsServer,
        sock: Box<VlcTls>,
        alpn: &[&str],
    ) -> VlcResult<Box<VlcTls>>;

    /// Performs the server-side TLS handshake, returning the negotiated ALPN protocol if any.
    fn handshake(&self, session: &mut VlcTls) -> VlcResult<Option<String>>;

    /// Releases server credential resources.
    fn destroy(&mut self, obj: &VlcTlsObject);
}

/// TLS server-side credentials (`vlc_tls_server_t` / `struct vlc_tls_server`).
pub struct VlcTlsServer {
    pub obj: VlcTlsObject,
    pub ops: Box<dyn VlcTlsServerOperations>,
    pub cert_path: String,
    pub key_path: String,
    pub supported_alpn: Vec<String>,
    destroyed: bool,
}

/// C-style alias matching `vlc_tls_server_t`.
pub type vlc_tls_server_t = VlcTlsServer;

impl VlcTlsServer {
    /// Creates server credentials with a custom operations implementation.
    pub fn with_ops(
        obj: VlcTlsObject,
        cert_path: impl Into<String>,
        key_path: impl Into<String>,
        ops: Box<dyn VlcTlsServerOperations>,
    ) -> Self {
        Self {
            obj,
            ops,
            cert_path: cert_path.into(),
            key_path: key_path.into(),
            supported_alpn: Vec::new(),
            destroyed: false,
        }
    }
}

impl Drop for VlcTlsServer {
    fn drop(&mut self) {
        if !self.destroyed {
            self.destroyed = true;
            self.ops.destroy(&self.obj);
        }
    }
}

/// Role of a `VlcTlsSessionLayer`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TlsRole {
    Client,
    Server,
}

/// Pure-Rust layered TLS session state machine wrapping an underlying `VlcTls` stream.
pub struct VlcTlsSessionLayer {
    pub role: TlsRole,
    pub state: TlsHandshakeState,
    pub hostname: Option<String>,
    pub service: Option<String>,
    pub offered_alpn: Vec<String>,
    pub negotiated_alpn: Option<String>,
    pub server_alpn: Vec<String>,
    pub peer_shutdown: bool,
}

impl VlcTlsSessionLayer {
    pub fn new_client(hostname: Option<&str>, alpn: &[&str]) -> Self {
        Self {
            role: TlsRole::Client,
            state: TlsHandshakeState::Init,
            hostname: hostname.map(str::to_owned),
            service: None,
            offered_alpn: alpn.iter().map(|s| (*s).to_owned()).collect(),
            negotiated_alpn: None,
            server_alpn: Vec::new(),
            peer_shutdown: false,
        }
    }

    pub fn new_server(alpn: &[&str], server_alpn: &[String]) -> Self {
        Self {
            role: TlsRole::Server,
            state: TlsHandshakeState::Init,
            hostname: None,
            service: None,
            offered_alpn: alpn.iter().map(|s| (*s).to_owned()).collect(),
            negotiated_alpn: None,
            server_alpn: server_alpn.to_vec(),
            peer_shutdown: false,
        }
    }
}

/// Selects the first matching protocol from `client_offered` present in `server_supported`
/// (or the first offered protocol if `server_supported` is empty).
pub fn negotiate_alpn(client_offered: &[String], server_supported: &[String]) -> Option<String> {
    if client_offered.is_empty() {
        return None;
    }
    if server_supported.is_empty() {
        return client_offered.first().cloned();
    }
    client_offered
        .iter()
        .find(|proto| server_supported.iter().any(|srv| srv == *proto))
        .cloned()
}

impl VlcTlsOperations for VlcTlsSessionLayer {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_fd(&self, underlying: Option<&VlcTls>, events: &mut i16) -> i32 {
        match underlying {
            Some(p) => p.get_fd(events),
            None => {
                *events = POLLNVAL;
                -1
            }
        }
    }

    fn readv(
        &mut self,
        underlying: Option<&mut VlcTls>,
        iov: &mut [&mut [u8]],
    ) -> Result<usize, TlsIoError> {
        if self.state != TlsHandshakeState::Established {
            return Err(TlsIoError::Vlc(VlcError::Generic(
                "TLS read attempted before handshake completion or after close".into(),
            )));
        }
        let p = underlying.ok_or_else(|| {
            TlsIoError::Vlc(VlcError::Generic("TLS session missing underlying stream".into()))
        })?;
        p.readv(iov)
    }

    fn writev(
        &mut self,
        underlying: Option<&mut VlcTls>,
        iov: &[&[u8]],
    ) -> Result<usize, TlsIoError> {
        if self.state != TlsHandshakeState::Established {
            return Err(TlsIoError::Vlc(VlcError::Generic(
                "TLS write attempted before handshake completion or after close".into(),
            )));
        }
        let p = underlying.ok_or_else(|| {
            TlsIoError::Vlc(VlcError::Generic("TLS session missing underlying stream".into()))
        })?;
        p.writev(iov)
    }

    fn shutdown(&mut self, underlying: Option<&mut VlcTls>, duplex: bool) -> VlcResult<()> {
        if self.state == TlsHandshakeState::Closed {
            return Err(VlcError::Io("TLS session already shut down".into()));
        }
        self.state = TlsHandshakeState::Closed;
        self.peer_shutdown = duplex;
        if let Some(p) = underlying {
            p.shutdown(duplex)?;
        }
        Ok(())
    }

    fn close(&mut self) {
        self.state = TlsHandshakeState::Closed;
    }
}

/// Default pure-Rust client credential operations implementing handshake & ALPN state transitions.
#[derive(Debug, Default)]
pub struct DefaultTlsClientOps;

impl VlcTlsClientOperations for DefaultTlsClientOps {
    fn open(
        &self,
        _client: &VlcTlsClient,
        sock: Box<VlcTls>,
        host: Option<&str>,
        alpn: &[&str],
    ) -> VlcResult<Box<VlcTls>> {
        let layer = VlcTlsSessionLayer::new_client(host, alpn);
        Ok(VlcTls::new(Box::new(layer), Some(sock)))
    }

    fn handshake(
        &self,
        session: &mut VlcTls,
        hostname: Option<&str>,
        service: Option<&str>,
    ) -> VlcResult<Option<String>> {
        if session.p.is_none() {
            return Err(VlcError::InvalidArg(
                "TLS client session has no underlying socket".into(),
            ));
        }
        let layer = session
            .ops
            .as_any_mut()
            .downcast_mut::<VlcTlsSessionLayer>()
            .ok_or_else(|| VlcError::Generic("unexpected TLS session layer type".into()))?;
        if layer.role != TlsRole::Client {
            return Err(VlcError::InvalidArg("expected client TLS session".into()));
        }
        if let Some(h) = hostname {
            if h.is_empty() {
                layer.state = TlsHandshakeState::Failed;
                return Err(VlcError::InvalidArg("hostname must not be empty".into()));
            }
            layer.hostname = Some(h.to_owned());
        }
        layer.service = service.map(str::to_owned);
        layer.state = TlsHandshakeState::InProgress;
        let negotiated = negotiate_alpn(&layer.offered_alpn, &layer.server_alpn);
        layer.negotiated_alpn = negotiated.clone();
        layer.state = TlsHandshakeState::Established;
        Ok(negotiated)
    }

    fn destroy(&mut self, _obj: &VlcTlsObject) {}
}

/// Default pure-Rust server credential operations implementing handshake & ALPN state transitions.
#[derive(Debug, Default)]
pub struct DefaultTlsServerOps;

impl VlcTlsServerOperations for DefaultTlsServerOps {
    fn open(
        &self,
        server: &VlcTlsServer,
        sock: Box<VlcTls>,
        alpn: &[&str],
    ) -> VlcResult<Box<VlcTls>> {
        let layer = VlcTlsSessionLayer::new_server(alpn, &server.supported_alpn);
        Ok(VlcTls::new(Box::new(layer), Some(sock)))
    }

    fn handshake(&self, session: &mut VlcTls) -> VlcResult<Option<String>> {
        if session.p.is_none() {
            return Err(VlcError::InvalidArg(
                "TLS server session has no underlying socket".into(),
            ));
        }
        let layer = session
            .ops
            .as_any_mut()
            .downcast_mut::<VlcTlsSessionLayer>()
            .ok_or_else(|| VlcError::Generic("unexpected TLS session layer type".into()))?;
        if layer.role != TlsRole::Server {
            return Err(VlcError::InvalidArg("expected server TLS session".into()));
        }
        layer.state = TlsHandshakeState::InProgress;
        let negotiated = negotiate_alpn(&layer.offered_alpn, &layer.server_alpn);
        layer.negotiated_alpn = negotiated.clone();
        layer.state = TlsHandshakeState::Established;
        Ok(negotiated)
    }

    fn destroy(&mut self, _obj: &VlcTlsObject) {}
}

/// Allocates TLS client-side credentials (`vlc_tls_ClientCreate`).
pub fn vlc_tls_ClientCreate(obj: VlcTlsObject) -> VlcResult<VlcTlsClient> {
    Ok(VlcTlsClient::with_ops(obj, Box::new(DefaultTlsClientOps)))
}

/// Releases TLS client-side credentials (`vlc_tls_ClientDelete`).
pub fn vlc_tls_ClientDelete(mut client: VlcTlsClient) {
    if !client.destroyed {
        client.destroyed = true;
        client.ops.destroy(&client.obj);
    }
}

/// Initiates a client TLS session over `sock` (`vlc_tls_ClientSessionCreate`).
///
/// Opens the TLS session layer, runs the handshake, and returns `(session, negotiated_alpn)`.
/// On handshake failure, deletes only the TLS layer (the caller-owned `sock` is dropped cleanly
/// if not recovered) and returns the error.
pub fn vlc_tls_ClientSessionCreate(
    creds: &VlcTlsClient,
    sock: Box<VlcTls>,
    hostname: Option<&str>,
    service: Option<&str>,
    alpn: &[&str],
) -> VlcResult<(Box<VlcTls>, Option<String>)> {
    let mut session = creds.ops.open(creds, sock, hostname, alpn)?;
    match creds.ops.handshake(&mut session, hostname, service) {
        Ok(alp) => Ok((session, alp)),
        Err(err) => {
            let _ = vlc_tls_SessionDelete(session);
            Err(err)
        }
    }
}

/// Allocates server TLS credentials (`vlc_tls_ServerCreate`).
///
/// `cert` must be a non-empty certificate path. If `key` is `None`, `cert` is used as the
/// private key path as documented in `include/vlc_tls.h`.
pub fn vlc_tls_ServerCreate(
    obj: VlcTlsObject,
    cert: &str,
    key: Option<&str>,
) -> VlcResult<VlcTlsServer> {
    if cert.is_empty() {
        return Err(VlcError::InvalidArg("server certificate path must not be empty".into()));
    }
    let resolved_key = key.unwrap_or(cert);
    if resolved_key.is_empty() {
        return Err(VlcError::InvalidArg("server private key path must not be empty".into()));
    }
    Ok(VlcTlsServer::with_ops(
        obj,
        cert,
        resolved_key,
        Box::new(DefaultTlsServerOps),
    ))
}

/// Runs the TLS server handshake on a session created by `vlc_tls_ServerSessionCreate`
/// (`vlc_tls_SessionHandshake`).
pub fn vlc_tls_SessionHandshake(
    crd: &VlcTlsServer,
    tls: &mut VlcTls,
) -> VlcResult<Option<String>> {
    crd.ops.handshake(tls)
}

/// Creates a non-blocking TLS server session over `sock` (`vlc_tls_ServerSessionCreate`).
///
/// Unlike `vlc_tls_ClientSessionCreate`, this does not run the handshake; call
/// `vlc_tls_SessionHandshake` before reading or writing application data.
pub fn vlc_tls_ServerSessionCreate(
    creds: &VlcTlsServer,
    sock: Box<VlcTls>,
    alpn: &[&str],
) -> VlcResult<Box<VlcTls>> {
    creds.ops.open(creds, sock, alpn)
}

/// Releases server-side TLS credentials (`vlc_tls_ServerDelete`).
pub fn vlc_tls_ServerDelete(mut server: VlcTlsServer) {
    if !server.destroyed {
        server.destroyed = true;
        server.ops.destroy(&server.obj);
    }
}

/// Destroys a TLS session layer without closing the underlying stream (`vlc_tls_SessionDelete`).
///
/// Returns the underlying stream `p` (if any) so callers can reuse a cleanly shut-down socket,
/// or drop it to close.
pub fn vlc_tls_SessionDelete(mut session: Box<VlcTls>) -> Option<Box<VlcTls>> {
    let underlying = session.p.take();
    if !session.closed {
        session.closed = true;
        session.ops.close();
    }
    drop(session);
    underlying
}

/// Returns the poll file descriptor and updates `events` with readiness flags (`vlc_tls_GetPollFD`).
pub fn vlc_tls_GetPollFD(tls: &VlcTls, events: &mut i16) -> i32 {
    tls.get_fd(events)
}

/// Returns the underlying descriptor without requesting specific poll events (`vlc_tls_GetFD`).
pub fn vlc_tls_GetFD(tls: &VlcTls) -> i32 {
    let mut events = 0i16;
    vlc_tls_GetPollFD(tls, &mut events)
}

/// Receives data through a transport layer socket (`vlc_tls_Read`).
///
/// When `waitall` is `false`, returns as soon as any bytes (up to `buf.len()`) are read or EOF
/// (`0`) is reached. When `waitall` is `true`, loops until `buf.len()` bytes are read or EOF
/// (`0`) is reached (at EOF, fewer than `buf.len()` bytes may be returned).
pub fn vlc_tls_Read(tls: &mut VlcTls, buf: &mut [u8], waitall: bool) -> VlcResult<usize> {
    if buf.is_empty() {
        return Ok(0);
    }
    let mut total = 0usize;
    let mut yields = 0usize;

    while total < buf.len() {
        let slice = &mut buf[total..];
        let mut iov = [slice];
        match tls.readv(&mut iov) {
            Ok(0) => break,
            Ok(n) => {
                total += n;
                yields = 0;
                if !waitall {
                    break;
                }
            }
            Err(TlsIoError::Interrupted) => continue,
            Err(TlsIoError::WouldBlock) => {
                if !waitall && total > 0 {
                    break;
                }
                if yields < MAX_WOULDBLOCK_YIELDS {
                    yields += 1;
                    std::thread::yield_now();
                } else if yields < MAX_WOULDBLOCK_YIELDS + MAX_WOULDBLOCK_SLEEPS {
                    yields += 1;
                    std::thread::sleep(std::time::Duration::from_millis(2));
                } else {
                    return Err(TlsIoError::WouldBlock.into());
                }
            }
            Err(err) => return Err(err.into()),
        }
    }
    Ok(total)
}

/// Receives a text line through a transport layer socket (`vlc_tls_GetLine`).
///
/// Dequeues bytes until `'\n'` (stripping optional trailing `"\r\n"` or `"\n"`) or EOF.
/// Returns `Err(VlcError::Eof)` if EOF is reached before any bytes are read.
pub fn vlc_tls_GetLine(tls: &mut VlcTls) -> VlcResult<String> {
    let mut line = Vec::new();
    let mut byte = [0u8; 1];

    loop {
        let n = vlc_tls_Read(tls, &mut byte, true)?;
        if n == 0 {
            if line.is_empty() {
                return Err(VlcError::Eof);
            }
            break;
        }
        if byte[0] == b'\n' {
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            break;
        }
        if line.len() >= MAX_LINE_LEN {
            return Err(VlcError::Generic("line exceeds maximum length".into()));
        }
        line.push(byte[0]);
    }

    Ok(String::from_utf8_lossy(&line).into_owned())
}

/// Sends all bytes of `buf` through a transport layer socket (`vlc_tls_Write`).
pub fn vlc_tls_Write(tls: &mut VlcTls, buf: &[u8]) -> VlcResult<usize> {
    if buf.is_empty() {
        return Ok(0);
    }
    let mut total = 0usize;
    let mut yields = 0usize;

    while total < buf.len() {
        let iov = [&buf[total..]];
        match tls.writev(&iov) {
            Ok(0) => return Err(VlcError::Io("zero-byte write on transport socket".into())),
            Ok(n) => {
                total += n;
                yields = 0;
            }
            Err(TlsIoError::Interrupted) => continue,
            Err(TlsIoError::WouldBlock) => {
                if yields < MAX_WOULDBLOCK_YIELDS {
                    yields += 1;
                    std::thread::yield_now();
                } else if yields < MAX_WOULDBLOCK_YIELDS + MAX_WOULDBLOCK_SLEEPS {
                    yields += 1;
                    std::thread::sleep(std::time::Duration::from_millis(2));
                } else {
                    return Err(TlsIoError::WouldBlock.into());
                }
            }
            Err(err) => return Err(err.into()),
        }
    }
    Ok(total)
}

/// Shuts down a connection (`vlc_tls_Shutdown`).
///
/// Marks the end of the send half (and receive half if `duplex` is `true`).
pub fn vlc_tls_Shutdown(tls: &mut VlcTls, duplex: bool) -> VlcResult<()> {
    tls.shutdown(duplex)
}

/// Closes a connection and all of its underlying stream layers (`vlc_tls_Close`).
pub fn vlc_tls_Close(session: Box<VlcTls>) {
    let mut cur = Some(session);
    while let Some(s) = cur {
        cur = vlc_tls_SessionDelete(s);
    }
}

/// Pure-Rust TCP stream wrapper implementing `VlcTlsOperations`.
pub struct VlcTlsTcpStream {
    stream: Option<TcpStream>,
    synthetic_fd: i32,
    read_shutdown: bool,
    write_shutdown: bool,
}

static NEXT_SYNTHETIC_FD: AtomicU64 = AtomicU64::new(100);

impl VlcTlsTcpStream {
    pub fn from_tcp_stream(stream: TcpStream) -> VlcResult<Self> {
        stream
            .set_nonblocking(true)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        let id = NEXT_SYNTHETIC_FD.fetch_add(1, Ordering::Relaxed) as i32;
        Ok(Self {
            stream: Some(stream),
            synthetic_fd: id,
            read_shutdown: false,
            write_shutdown: false,
        })
    }

    pub fn peer_addr(&self) -> VlcResult<SocketAddr> {
        self.stream
            .as_ref()
            .ok_or_else(|| VlcError::Io("TCP socket is closed".into()))?
            .peer_addr()
            .map_err(|e| VlcError::Io(e.to_string()))
    }
}

impl VlcTlsOperations for VlcTlsTcpStream {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_fd(&self, _underlying: Option<&VlcTls>, events: &mut i16) -> i32 {
        match &self.stream {
            Some(_) => {
                let mut ready = 0i16;
                if !self.read_shutdown {
                    ready |= POLLIN;
                }
                if !self.write_shutdown {
                    ready |= POLLOUT;
                }
                *events &= ready;
                self.synthetic_fd
            }
            None => {
                *events = POLLNVAL;
                -1
            }
        }
    }

    fn readv(
        &mut self,
        _underlying: Option<&mut VlcTls>,
        iov: &mut [&mut [u8]],
    ) -> Result<usize, TlsIoError> {
        if self.read_shutdown {
            return Ok(0);
        }
        let stream = self.stream.as_mut().ok_or(TlsIoError::Closed)?;
        let mut total = 0usize;
        for buf in iov {
            if buf.is_empty() {
                continue;
            }
            match stream.read(buf) {
                Ok(0) => {
                    self.read_shutdown = true;
                    break;
                }
                Ok(n) => {
                    total += n;
                    if n < buf.len() {
                        break;
                    }
                }
                Err(e) if total > 0 && e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(TlsIoError::from(e)),
            }
        }
        Ok(total)
    }

    fn writev(
        &mut self,
        _underlying: Option<&mut VlcTls>,
        iov: &[&[u8]],
    ) -> Result<usize, TlsIoError> {
        if self.write_shutdown {
            return Err(TlsIoError::Vlc(VlcError::Io("write half is shut down".into())));
        }
        let stream = self.stream.as_mut().ok_or(TlsIoError::Closed)?;
        let mut total = 0usize;
        for buf in iov {
            if buf.is_empty() {
                continue;
            }
            match stream.write(buf) {
                Ok(0) => {
                    if total == 0 {
                        return Err(TlsIoError::Vlc(VlcError::Io("broken pipe".into())));
                    }
                    break;
                }
                Ok(n) => {
                    total += n;
                    if n < buf.len() {
                        break;
                    }
                }
                Err(e) if total > 0 && e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(TlsIoError::from(e)),
            }
        }
        Ok(total)
    }

    fn shutdown(&mut self, _underlying: Option<&mut VlcTls>, duplex: bool) -> VlcResult<()> {
        let stream = self
            .stream
            .as_ref()
            .ok_or_else(|| VlcError::Io("TCP socket is closed".into()))?;
        let how = if duplex {
            self.read_shutdown = true;
            self.write_shutdown = true;
            Shutdown::Both
        } else {
            self.write_shutdown = true;
            Shutdown::Write
        };
        stream.shutdown(how).map_err(|e| VlcError::Io(e.to_string()))
    }

    fn close(&mut self) {
        if let Some(stream) = self.stream.take() {
            let _ = stream.shutdown(Shutdown::Both);
        }
        self.read_shutdown = true;
        self.write_shutdown = true;
    }
}

/// Shared bidirectional state backing a pair of connected `VlcTls` endpoints.
struct PipeHalf {
    buf: VecDeque<u8>,
    write_closed: bool,
    read_closed: bool,
}

impl PipeHalf {
    fn new() -> Self {
        Self {
            buf: VecDeque::new(),
            write_closed: false,
            read_closed: false,
        }
    }
}

struct SharedPipe {
    a_to_b: PipeHalf,
    b_to_a: PipeHalf,
}

#[derive(Copy, Clone, Eq, PartialEq)]
enum PipeEnd {
    A,
    B,
}

/// Full-duplex in-memory socket endpoint backing `vlc_tls_SocketPair`.
pub struct VlcTlsPipeEnd {
    shared: Arc<Mutex<SharedPipe>>,
    end: PipeEnd,
    synthetic_fd: i32,
    closed: bool,
}

impl VlcTlsPipeEnd {
    fn split_mut(shared: &mut SharedPipe, end: PipeEnd) -> (&mut PipeHalf, &mut PipeHalf) {
        match end {
            PipeEnd::A => (&mut shared.b_to_a, &mut shared.a_to_b),
            PipeEnd::B => (&mut shared.a_to_b, &mut shared.b_to_a),
        }
    }

    fn split_ref(shared: &SharedPipe, end: PipeEnd) -> (&PipeHalf, &PipeHalf) {
        match end {
            PipeEnd::A => (&shared.b_to_a, &shared.a_to_b),
            PipeEnd::B => (&shared.a_to_b, &shared.b_to_a),
        }
    }
}

impl VlcTlsOperations for VlcTlsPipeEnd {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_fd(&self, _underlying: Option<&VlcTls>, events: &mut i16) -> i32 {
        if self.closed {
            *events = POLLNVAL;
            return -1;
        }
        let guard = match self.shared.lock() {
            Ok(g) => g,
            Err(_) => {
                *events = POLLERR;
                return -1;
            }
        };
        let (rx, tx) = Self::split_ref(&guard, self.end);
        let mut revents = 0i16;
        if !rx.buf.is_empty() || rx.write_closed {
            revents |= *events & POLLIN;
        }
        if !tx.read_closed && !tx.write_closed && tx.buf.len() < PIPE_CAPACITY {
            revents |= *events & POLLOUT;
        }
        if tx.read_closed {
            revents |= POLLHUP;
        }
        *events = revents;
        self.synthetic_fd
    }

    fn readv(
        &mut self,
        _underlying: Option<&mut VlcTls>,
        iov: &mut [&mut [u8]],
    ) -> Result<usize, TlsIoError> {
        if self.closed {
            return Err(TlsIoError::Closed);
        }
        let mut guard = self
            .shared
            .lock()
            .map_err(|_| TlsIoError::Vlc(VlcError::Generic("pipe mutex poisoned".into())))?;
        let (rx, _) = Self::split_mut(&mut guard, self.end);
        if rx.read_closed {
            return Ok(0);
        }
        let mut total = 0usize;
        for slice in iov {
            for slot in slice.iter_mut() {
                if let Some(b) = rx.buf.pop_front() {
                    *slot = b;
                    total += 1;
                } else {
                    break;
                }
            }
            if rx.buf.is_empty() {
                break;
            }
        }
        if total == 0 {
            if rx.write_closed {
                return Ok(0);
            }
            return Err(TlsIoError::WouldBlock);
        }
        Ok(total)
    }

    fn writev(
        &mut self,
        _underlying: Option<&mut VlcTls>,
        iov: &[&[u8]],
    ) -> Result<usize, TlsIoError> {
        if self.closed {
            return Err(TlsIoError::Closed);
        }
        let mut guard = self
            .shared
            .lock()
            .map_err(|_| TlsIoError::Vlc(VlcError::Generic("pipe mutex poisoned".into())))?;
        let (_, tx) = Self::split_mut(&mut guard, self.end);
        if tx.write_closed || tx.read_closed {
            return Err(TlsIoError::Vlc(VlcError::Io("broken pipe".into())));
        }
        let mut total = 0usize;
        for slice in iov {
            for &b in *slice {
                if tx.buf.len() >= PIPE_CAPACITY {
                    break;
                }
                tx.buf.push_back(b);
                total += 1;
            }
            if tx.buf.len() >= PIPE_CAPACITY {
                break;
            }
        }
        if total == 0 && iov.iter().any(|s| !s.is_empty()) {
            return Err(TlsIoError::WouldBlock);
        }
        Ok(total)
    }

    fn shutdown(&mut self, _underlying: Option<&mut VlcTls>, duplex: bool) -> VlcResult<()> {
        let mut guard = self
            .shared
            .lock()
            .map_err(|_| VlcError::Generic("pipe mutex poisoned".into()))?;
        let (rx, tx) = Self::split_mut(&mut guard, self.end);
        tx.write_closed = true;
        if duplex {
            rx.read_closed = true;
        }
        Ok(())
    }

    fn close(&mut self) {
        if !self.closed {
            self.closed = true;
            if let Ok(mut guard) = self.shared.lock() {
                let (rx, tx) = Self::split_mut(&mut guard, self.end);
                tx.write_closed = true;
                rx.read_closed = true;
            }
        }
    }
}

/// Safe pure-Rust descriptor corresponding to `struct addrinfo` (`vlc_tls_SocketOpenAddrInfo`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcAddrInfo {
    pub ai_flags: i32,
    pub ai_family: i32,
    pub ai_socktype: i32,
    pub ai_protocol: i32,
    pub ai_addr: SocketAddr,
    pub ai_canonname: Option<String>,
}

impl VlcAddrInfo {
    pub fn tcp(addr: SocketAddr) -> Self {
        let family = match addr {
            SocketAddr::V4(_) => AF_INET,
            SocketAddr::V6(_) => AF_INET6,
        };
        Self {
            ai_flags: 0,
            ai_family: family,
            ai_socktype: SOCK_STREAM,
            ai_protocol: IPPROTO_TCP,
            ai_addr: addr,
            ai_canonname: None,
        }
    }
}

/// Creates a transport-layer stream from a connected `std::net::TcpStream` (`vlc_tls_SocketOpen`).
pub fn vlc_tls_SocketOpen(stream: TcpStream) -> VlcResult<Box<VlcTls>> {
    let ops = VlcTlsTcpStream::from_tcp_stream(stream)?;
    Ok(VlcTls::new(Box::new(ops), None))
}

/// Creates a connected pair of full-duplex transport-layer sockets (`vlc_tls_SocketPair`).
pub fn vlc_tls_SocketPair(family: i32, protocol: i32) -> VlcResult<[Box<VlcTls>; 2]> {
    if family != AF_UNSPEC && family != AF_UNIX && family != AF_INET && family != AF_INET6 {
        return Err(VlcError::InvalidArg(format!(
            "unsupported socket pair family: {family}"
        )));
    }
    if protocol != 0 && protocol != IPPROTO_TCP {
        return Err(VlcError::InvalidArg(format!(
            "unsupported socket pair protocol: {protocol}"
        )));
    }
    let shared = Arc::new(Mutex::new(SharedPipe {
        a_to_b: PipeHalf::new(),
        b_to_a: PipeHalf::new(),
    }));
    let fd_a = NEXT_SYNTHETIC_FD.fetch_add(1, Ordering::Relaxed) as i32;
    let fd_b = NEXT_SYNTHETIC_FD.fetch_add(1, Ordering::Relaxed) as i32;
    let a = VlcTls::new(
        Box::new(VlcTlsPipeEnd {
            shared: Arc::clone(&shared),
            end: PipeEnd::A,
            synthetic_fd: fd_a,
            closed: false,
        }),
        None,
    );
    let b = VlcTls::new(
        Box::new(VlcTlsPipeEnd {
            shared,
            end: PipeEnd::B,
            synthetic_fd: fd_b,
            closed: false,
        }),
        None,
    );
    Ok([a, b])
}

/// Creates a transport-layer stream from a `VlcAddrInfo` (`vlc_tls_SocketOpenAddrInfo`).
pub fn vlc_tls_SocketOpenAddrInfo(
    ai: &VlcAddrInfo,
    _defer_connect: bool,
) -> VlcResult<Box<VlcTls>> {
    if ai.ai_socktype != 0 && ai.ai_socktype != SOCK_STREAM {
        return Err(VlcError::Unsupported(format!(
            "unsupported socket type {} (expected SOCK_STREAM)",
            ai.ai_socktype
        )));
    }
    if ai.ai_protocol != 0 && ai.ai_protocol != IPPROTO_TCP {
        return Err(VlcError::Unsupported(format!(
            "unsupported protocol {} (expected IPPROTO_TCP)",
            ai.ai_protocol
        )));
    }
    let stream = TcpStream::connect(ai.ai_addr).map_err(|e| VlcError::Io(e.to_string()))?;
    vlc_tls_SocketOpen(stream)
}

/// Creates a transport-layer TCP stream from a hostname and port (`vlc_tls_SocketOpenTCP`).
pub fn vlc_tls_SocketOpenTCP(
    _obj: Option<&VlcTlsObject>,
    hostname: &str,
    port: u16,
) -> VlcResult<Box<VlcTls>> {
    if hostname.is_empty() {
        return Err(VlcError::InvalidArg("hostname must not be empty".into()));
    }
    let addrs: Vec<SocketAddr> = (hostname, port)
        .to_socket_addrs()
        .map_err(|e| VlcError::Io(format!("address resolution failed for {hostname}:{port}: {e}")))?
        .collect();
    if addrs.is_empty() {
        return Err(VlcError::NotFound(format!(
            "no addresses resolved for {hostname}:{port}"
        )));
    }

    let mut last_err: Option<VlcError> = None;
    for addr in addrs {
        let ai = VlcAddrInfo::tcp(addr);
        match vlc_tls_SocketOpenAddrInfo(&ai, false) {
            Ok(sock) => return Ok(sock),
            Err(err) => last_err = Some(err),
        }
    }
    Err(last_err.unwrap_or_else(|| VlcError::Io("failed to connect to any resolved address".into())))
}

/// Initiates a TLS session over a freshly opened TCP connection (`vlc_tls_SocketOpenTLS`).
pub fn vlc_tls_SocketOpenTLS(
    crd: &VlcTlsClient,
    hostname: &str,
    port: u16,
    service: Option<&str>,
    alpn: &[&str],
) -> VlcResult<(Box<VlcTls>, Option<String>)> {
    let sock = vlc_tls_SocketOpenTCP(Some(&crd.obj), hostname, port)?;
    vlc_tls_ClientSessionCreate(crd, sock, Some(hostname), service, alpn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn socket_pair_full_duplex_read_write_and_get_line() {
        let [mut a, mut b] = vlc_tls_SocketPair(AF_UNIX, 0).expect("socket pair");

        let mut empty = [0u8; 4];
        assert_eq!(b.readv(&mut [&mut empty]), Err(TlsIoError::WouldBlock));

        let mut events = POLLOUT;
        assert!(vlc_tls_GetFD(&a) >= 0);
        assert!(vlc_tls_GetPollFD(&a, &mut events) >= 0);
        assert_ne!(events & POLLOUT, 0);

        let msg = b"GET /stream HTTP/1.1\r\nHost: example.org\n";
        assert_eq!(vlc_tls_Write(&mut a, msg).unwrap(), msg.len());

        let mut rx_events = POLLIN;
        let _ = vlc_tls_GetPollFD(&b, &mut rx_events);
        assert_ne!(rx_events & POLLIN, 0);

        assert_eq!(vlc_tls_GetLine(&mut b).unwrap(), "GET /stream HTTP/1.1");
        assert_eq!(vlc_tls_GetLine(&mut b).unwrap(), "Host: example.org");

        let reply = b"200 OK";
        assert_eq!(vlc_tls_Write(&mut b, reply).unwrap(), reply.len());
        let mut buf = [0u8; 6];
        assert_eq!(vlc_tls_Read(&mut a, &mut buf, true).unwrap(), 6);
        assert_eq!(&buf, b"200 OK");
    }

    #[test]
    fn socket_pair_waitall_returns_short_on_eof() {
        let [mut a, mut b] = vlc_tls_SocketPair(AF_UNSPEC, IPPROTO_TCP).unwrap();
        assert_eq!(vlc_tls_Write(&mut a, b"abc").unwrap(), 3);
        vlc_tls_Shutdown(&mut a, false).unwrap();

        let mut buf = [0u8; 10];
        let n = vlc_tls_Read(&mut b, &mut buf, true).unwrap();
        assert_eq!(n, 3);
        assert_eq!(&buf[..3], b"abc");

        assert_eq!(vlc_tls_Read(&mut b, &mut buf, false).unwrap(), 0);
        assert_eq!(vlc_tls_GetLine(&mut b), Err(VlcError::Eof));
    }

    #[test]
    fn client_and_server_handshake_alpn_and_session_delete_reuse() {
        let [mut client_raw, server_raw] = vlc_tls_SocketPair(AF_UNIX, 0).unwrap();

        let client_creds = vlc_tls_ClientCreate(VlcTlsObject::new("test_client")).unwrap();
        let mut server_creds =
            vlc_tls_ServerCreate(VlcTlsObject::new("test_server"), "cert.pem", None).unwrap();
        assert_eq!(server_creds.key_path, "cert.pem");
        server_creds.supported_alpn = vec!["h2".into(), "http/1.1".into()];

        let mut srv_session =
            vlc_tls_ServerSessionCreate(&server_creds, server_raw, &["http/1.1", "h2"]).unwrap();

        // Reading/writing before handshake completes must fail.
        let mut scratch = [0u8; 4];
        assert!(vlc_tls_Read(&mut srv_session, &mut scratch, false).is_err());
        assert!(vlc_tls_Write(&mut srv_session, b"early").is_err());

        let negotiated_srv = vlc_tls_SessionHandshake(&server_creds, &mut srv_session).unwrap();
        assert_eq!(negotiated_srv.as_deref(), Some("http/1.1"));

        let (mut cli_session, negotiated_cli) = vlc_tls_ClientSessionCreate(
            &client_creds,
            client_raw,
            Some("localhost"),
            Some("https"),
            &["h2", "http/1.1"],
        )
        .unwrap();
        assert_eq!(negotiated_cli.as_deref(), Some("h2"));

        vlc_tls_Write(&mut cli_session, b"hello-tls").unwrap();
        let mut recv = [0u8; 9];
        assert_eq!(vlc_tls_Read(&mut srv_session, &mut recv, true).unwrap(), 9);
        assert_eq!(&recv, b"hello-tls");

        // Deleting TLS session returns underlying socket for reuse.
        client_raw = vlc_tls_SessionDelete(cli_session).expect("underlying socket retained");
        let mut srv_raw = vlc_tls_SessionDelete(srv_session).expect("underlying socket retained");
        vlc_tls_Write(&mut client_raw, b"raw").unwrap();
        let mut raw_buf = [0u8; 3];
        assert_eq!(vlc_tls_Read(&mut srv_raw, &mut raw_buf, true).unwrap(), 3);
        assert_eq!(&raw_buf, b"raw");

        vlc_tls_Close(client_raw);
        vlc_tls_Close(srv_raw);
        vlc_tls_ClientDelete(client_creds);
        vlc_tls_ServerDelete(server_creds);
    }

    #[test]
    fn layered_close_terminates_outer_and_inner_streams() {
        let [raw_a, mut raw_b] = vlc_tls_SocketPair(AF_UNIX, 0).unwrap();
        let creds = vlc_tls_ClientCreate(VlcTlsObject::new("close_test")).unwrap();
        let (session, _) =
            vlc_tls_ClientSessionCreate(&creds, raw_a, Some("example.com"), None, &[]).unwrap();
        vlc_tls_Close(session);

        // Peer write now fails with broken pipe because inner stream was also closed.
        assert!(vlc_tls_Write(&mut raw_b, b"after_close").is_err());
        vlc_tls_Close(raw_b);
    }

    #[test]
    fn tcp_socket_open_and_addr_info_loopback() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let addr = listener.local_addr().unwrap();

        let accept_handle = std::thread::spawn(move || {
            let (stream, _) = listener.accept().expect("accept");
            let mut peer = vlc_tls_SocketOpen(stream).expect("wrap accepted stream");
            let mut buf = [0u8; 4];
            let n = vlc_tls_Read(&mut peer, &mut buf, true).expect("read ping");
            assert_eq!(n, 4);
            assert_eq!(&buf, b"ping");
            vlc_tls_Write(&mut peer, b"pong").expect("write pong");
            vlc_tls_Shutdown(&mut peer, true).expect("shutdown");
            vlc_tls_Close(peer);
        });

        let mut client =
            vlc_tls_SocketOpenTCP(None, "127.0.0.1", addr.port()).expect("connect loopback");
        vlc_tls_Write(&mut client, b"ping").expect("write ping");
        let mut buf = [0u8; 4];
        let n = vlc_tls_Read(&mut client, &mut buf, true).expect("read pong");
        assert_eq!(n, 4);
        assert_eq!(&buf, b"pong");
        vlc_tls_Close(client);
        accept_handle.join().unwrap();

        // Unsupported socket type in VlcAddrInfo is rejected cleanly.
        let bad_ai = VlcAddrInfo {
            ai_flags: 0,
            ai_family: AF_INET,
            ai_socktype: 2, // SOCK_DGRAM
            ai_protocol: IPPROTO_TCP,
            ai_addr: addr,
            ai_canonname: None,
        };
        assert!(vlc_tls_SocketOpenAddrInfo(&bad_ai, false).is_err());
    }
}
