//! Interruptible DNS resolution for Linux (`vlc_getaddrinfo_i11e`).
//!
//! Pure-Rust port of `videolan/vlc` `src/linux/getaddrinfo.c`.
//!
//! Copyright (C) 2016 Rémi Denis-Courmont (upstream VLC C implementation).
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::thread;

use crate::prelude::*;

/// Size of `portbuf` in `src/linux/getaddrinfo.c` (`char portbuf[6];` — max 5 digits + NUL).
pub const PORT_BUF_SIZE: usize = 6;

/// Asynchronous `getaddrinfo_a` mode flags (`<netdb.h>`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum GaiMode {
    Wait = 0,
    #[default]
    NoWait = 1,
}

/// Address family (`AF_*`) matching `<sys/socket.h>`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum AddressFamily {
    #[default]
    Unspec = 0,
    Inet = 2,
    Inet6 = 10,
}

impl AddressFamily {
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Unspec),
            2 => Some(Self::Inet),
            10 => Some(Self::Inet6),
            _ => None,
        }
    }
}

/// Socket type (`SOCK_*`) matching `<sys/socket.h>`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum SocketType {
    #[default]
    Any = 0,
    Stream = 1,
    Dgram = 2,
    Raw = 3,
}

impl SocketType {
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Any),
            1 => Some(Self::Stream),
            2 => Some(Self::Dgram),
            3 => Some(Self::Raw),
            _ => None,
        }
    }
}

/// IP transport protocol (`IPPROTO_*`) matching `<netinet/in.h>`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum IpProtocol {
    #[default]
    Any = 0,
    Tcp = 6,
    Udp = 17,
}

impl IpProtocol {
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Any),
            6 => Some(Self::Tcp),
            17 => Some(Self::Udp),
            _ => None,
        }
    }
}

/// `addrinfo` resolution flags (`AI_*` from `<netdb.h>`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct AiFlags(pub u32);

impl AiFlags {
    pub const NONE: Self = Self(0);
    pub const AI_PASSIVE: Self = Self(0x0001);
    pub const AI_CANONNAME: Self = Self(0x0002);
    pub const AI_NUMERICHOST: Self = Self(0x0004);
    pub const AI_V4MAPPED: Self = Self(0x0008);
    pub const AI_ALL: Self = Self(0x0010);
    pub const AI_ADDRCONFIG: Self = Self(0x0020);
    pub const AI_NUMERICSERV: Self = Self(0x0400);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// `getaddrinfo` / `getaddrinfo_a` error codes (`EAI_*` from `<netdb.h>`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum EaiError {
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
    InProgress = -100,
    Canceled = -101,
    NotCanceled = -102,
    AllDone = -103,
    Intr = -104,
    IdnEncode = -105,
}

impl EaiError {
    pub const fn code(self) -> i32 {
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
            -100 => Some(Self::InProgress),
            -101 => Some(Self::Canceled),
            -102 => Some(Self::NotCanceled),
            -103 => Some(Self::AllDone),
            -104 => Some(Self::Intr),
            -105 => Some(Self::IdnEncode),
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
            Self::InProgress => "Processing request in progress",
            Self::Canceled => "Request canceled",
            Self::NotCanceled => "Request not canceled",
            Self::AllDone => "All requests done",
            Self::Intr => "Interrupted by a signal",
            Self::IdnEncode => "Parameter string not correctly encoded",
        }
    }
}

impl fmt::Display for EaiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.message(), self.code())
    }
}

impl std::error::Error for EaiError {}

impl From<EaiError> for VlcError {
    fn from(err: EaiError) -> Self {
        match err {
            EaiError::Memory => Self::NoMem,
            EaiError::NoName | EaiError::Service => Self::NotFound(err.to_string()),
            EaiError::BadFlags | EaiError::Family | EaiError::SockType | EaiError::IdnEncode => {
                Self::InvalidArg(err.to_string())
            }
            EaiError::System | EaiError::Again | EaiError::Fail => Self::Io(err.to_string()),
            _ => Self::Generic(err.to_string()),
        }
    }
}

/// Hints passed to `vlc_getaddrinfo_i11e` (`struct addrinfo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AddrInfoHints {
    pub flags: AiFlags,
    pub family: AddressFamily,
    pub socktype: SocketType,
    pub protocol: IpProtocol,
}

/// Resolved endpoint entry (`struct addrinfo`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AddrInfo {
    pub flags: AiFlags,
    pub family: AddressFamily,
    pub socktype: SocketType,
    pub protocol: IpProtocol,
    pub addr: SocketAddr,
    pub canonname: Option<String>,
}

#[derive(Debug)]
struct SemInner {
    count: Mutex<u32>,
    cvar: Condvar,
}

/// Pure-Rust interruptible counting semaphore mirroring `vlc_sem_t`.
#[derive(Debug, Clone)]
pub struct VlcSemaphore {
    inner: Arc<SemInner>,
}

impl VlcSemaphore {
    /// Initializes a semaphore with `initial` permits (`vlc_sem_init`).
    pub fn new(initial: u32) -> Self {
        Self {
            inner: Arc::new(SemInner {
                count: Mutex::new(initial),
                cvar: Condvar::new(),
            }),
        }
    }

    /// Increments the semaphore and wakes a waiter (`vlc_sem_post`).
    pub fn post(&self) {
        let mut count = self.inner.count.lock().unwrap_or_else(|e| e.into_inner());
        *count = count.saturating_add(1);
        self.inner.cvar.notify_one();
    }

    /// Uninterruptible wait (`vlc_sem_wait`).
    pub fn wait(&self) {
        let mut count = self.inner.count.lock().unwrap_or_else(|e| e.into_inner());
        while *count == 0 {
            count = self
                .inner
                .cvar
                .wait(count)
                .unwrap_or_else(|e| e.into_inner());
        }
        *count -= 1;
    }

    /// Interruptible wait (`vlc_sem_wait_i11e`).
    ///
    /// Returns `true` if woken because `token` was interrupted, or `false` if a
    /// semaphore permit was acquired.
    pub fn wait_i11e(&self, token: &InterruptToken) -> bool {
        token.register(&self.inner);

        let mut count = self.inner.count.lock().unwrap_or_else(|e| e.into_inner());
        while *count == 0 {
            if token.is_interrupted() {
                return true;
            }
            count = self
                .inner
                .cvar
                .wait(count)
                .unwrap_or_else(|e| e.into_inner());
        }
        *count -= 1;
        false
    }
}

#[derive(Debug, Default)]
struct InterruptState {
    interrupted: AtomicBool,
    waiters: Mutex<Vec<Weak<SemInner>>>,
}

/// Cooperative interrupt handle mirroring `vlc_interrupt_t` for `vlc_sem_wait_i11e`.
#[derive(Debug, Clone, Default)]
pub struct InterruptToken {
    inner: Arc<InterruptState>,
}

impl InterruptToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_interrupted(&self) -> bool {
        self.inner.interrupted.load(Ordering::SeqCst)
    }

    /// Marks this token interrupted and wakes any blocked `wait_i11e` callers.
    pub fn interrupt(&self) {
        self.inner.interrupted.store(true, Ordering::SeqCst);
        let waiters = {
            let mut guard = self.inner.waiters.lock().unwrap_or_else(|e| e.into_inner());
            guard.retain(|w| w.strong_count() > 0);
            guard.clone()
        };
        for weak in waiters {
            if let Some(sem) = weak.upgrade() {
                let _guard = sem.count.lock().unwrap_or_else(|e| e.into_inner());
                sem.cvar.notify_all();
            }
        }
    }

    fn register(&self, sem: &Arc<SemInner>) {
        let mut guard = self.inner.waiters.lock().unwrap_or_else(|e| e.into_inner());
        guard.retain(|w| w.strong_count() > 0);
        guard.push(Arc::downgrade(sem));
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum GaiPhase {
    Queued,
    InProgress,
    Canceled,
    Done,
}

struct GaiInner {
    phase: Mutex<GaiPhase>,
    cvar: Condvar,
    result: Mutex<Option<Result<Vec<AddrInfo>, EaiError>>>,
}

/// Asynchronous lookup control block mirroring glibc `struct gaicb`.
#[derive(Clone)]
pub struct GaiRequest {
    pub name: Option<String>,
    pub service: Option<String>,
    pub hints: AddrInfoHints,
    inner: Arc<GaiInner>,
}

impl fmt::Debug for GaiRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GaiRequest")
            .field("name", &self.name)
            .field("service", &self.service)
            .field("hints", &self.hints)
            .finish()
    }
}

impl GaiRequest {
    pub fn new(name: Option<String>, service: Option<String>, hints: AddrInfoHints) -> Self {
        Self {
            name,
            service,
            hints,
            inner: Arc::new(GaiInner {
                phase: Mutex::new(GaiPhase::Queued),
                cvar: Condvar::new(),
                result: Mutex::new(None),
            }),
        }
    }

    /// Marks the request as currently executing if still queued; returns `false` if already canceled.
    fn try_begin(&self) -> bool {
        let mut phase = self.inner.phase.lock().unwrap_or_else(|e| e.into_inner());
        match *phase {
            GaiPhase::Queued => {
                *phase = GaiPhase::InProgress;
                true
            }
            GaiPhase::Canceled => false,
            GaiPhase::InProgress | GaiPhase::Done => false,
        }
    }

    fn complete(&self, res: Result<Vec<AddrInfo>, EaiError>) {
        {
            let mut slot = self.inner.result.lock().unwrap_or_else(|e| e.into_inner());
            *slot = Some(res);
        }
        {
            let mut phase = self.inner.phase.lock().unwrap_or_else(|e| e.into_inner());
            *phase = GaiPhase::Done;
            self.inner.cvar.notify_all();
        }
    }
}

/// Formats `port` into a decimal service string, enforcing `char portbuf[6]` (`PORT_BUF_SIZE`).
///
/// Mirrors `snprintf(portbuf, sizeof(portbuf), "%u", port) >= sizeof(portbuf)` returning
/// `EAI_NONAME` when `port != 0` requires 6 or more bytes (i.e. `port >= 100_000`).
pub fn format_port(port: u32) -> Result<Option<String>, EaiError> {
    if port == 0 {
        return Ok(None);
    }
    let formatted = port.to_string();
    if formatted.len() >= PORT_BUF_SIZE {
        return Err(EaiError::NoName);
    }
    Ok(Some(formatted))
}

/// Completion callback mirroring `vlc_getaddrinfo_notify(union sigval val)`.
pub fn vlc_getaddrinfo_notify(sem: &VlcSemaphore) {
    sem.post();
}

/// Attempts to cancel an asynchronous lookup (`gai_cancel`).
pub fn gai_cancel(req: &GaiRequest) -> EaiError {
    let mut phase = req.inner.phase.lock().unwrap_or_else(|e| e.into_inner());
    match *phase {
        GaiPhase::Queued => {
            *phase = GaiPhase::Canceled;
            {
                let mut slot = req.inner.result.lock().unwrap_or_else(|e| e.into_inner());
                if slot.is_none() {
                    *slot = Some(Err(EaiError::Canceled));
                }
            }
            req.inner.cvar.notify_all();
            EaiError::Canceled
        }
        GaiPhase::InProgress => EaiError::NotCanceled,
        GaiPhase::Canceled => EaiError::Canceled,
        GaiPhase::Done => EaiError::AllDone,
    }
}

/// Blocks until the asynchronous request is no longer in progress (`gai_suspend`).
pub fn gai_suspend(req: &GaiRequest) {
    let mut phase = req.inner.phase.lock().unwrap_or_else(|e| e.into_inner());
    while matches!(*phase, GaiPhase::Queued | GaiPhase::InProgress) {
        phase = req
            .inner
            .cvar
            .wait(phase)
            .unwrap_or_else(|e| e.into_inner());
    }
}

/// Retrieves the final status/result of a completed or canceled request (`gai_error`).
pub fn gai_error(req: &GaiRequest) -> Result<Vec<AddrInfo>, EaiError> {
    let phase = *req.inner.phase.lock().unwrap_or_else(|e| e.into_inner());
    debug_assert_ne!(phase, GaiPhase::InProgress);
    if phase == GaiPhase::InProgress || phase == GaiPhase::Queued {
        return Err(EaiError::InProgress);
    }

    let slot = req.inner.result.lock().unwrap_or_else(|e| e.into_inner());
    match slot.as_ref() {
        Some(res) => res.clone(),
        None => Err(if phase == GaiPhase::Canceled {
            EaiError::Canceled
        } else {
            EaiError::Fail
        }),
    }
}

/// Dispatches an asynchronous `getaddrinfo_a(GAI_NOWAIT, ...)` lookup using `resolver`.
pub fn getaddrinfo_a_with<F>(
    req: &GaiRequest,
    done: &VlcSemaphore,
    resolver: F,
) -> Result<(), EaiError>
where
    F: FnOnce(Option<&str>, Option<&str>, &AddrInfoHints) -> Result<Vec<AddrInfo>, EaiError>
        + Send
        + 'static,
{
    let req_clone = req.clone();
    let done_clone = done.clone();

    thread::Builder::new()
        .name("vlc-getaddrinfo".to_string())
        .spawn(move || {
            if req_clone.try_begin() {
                let res = resolver(
                    req_clone.name.as_deref(),
                    req_clone.service.as_deref(),
                    &req_clone.hints,
                );
                req_clone.complete(res);
            } else {
                let mut slot = req_clone
                    .inner
                    .result
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                if slot.is_none() {
                    *slot = Some(Err(EaiError::Canceled));
                }
                req_clone.inner.cvar.notify_all();
            }
            vlc_getaddrinfo_notify(&done_clone);
        })
        .map(|_| ())
        .map_err(|_| EaiError::System)
}

/// Interruptible DNS resolution mirroring `vlc_getaddrinfo_i11e` in `src/linux/getaddrinfo.c`.
///
/// Resolves `name` and `port` using `hints`. If `interrupt` is provided and triggered while
/// waiting on the resolution semaphore, cancels pending lookup state cleanly and returns.
pub fn vlc_getaddrinfo_i11e(
    name: Option<&str>,
    port: u32,
    hints: Option<&AddrInfoHints>,
    interrupt: Option<&InterruptToken>,
) -> Result<Vec<AddrInfo>, EaiError> {
    vlc_getaddrinfo_i11e_with(name, port, hints, interrupt, resolve_addrinfo)
}

/// `VlcResult` convenience wrapper around [`vlc_getaddrinfo_i11e`].
pub fn vlc_getaddrinfo_i11e_vlc(
    name: Option<&str>,
    port: u32,
    hints: Option<&AddrInfoHints>,
    interrupt: Option<&InterruptToken>,
) -> VlcResult<Vec<AddrInfo>> {
    vlc_getaddrinfo_i11e(name, port, hints, interrupt).map_err(VlcError::from)
}

/// Parameterized variant of [`vlc_getaddrinfo_i11e`] accepting a custom resolution backend.
pub fn vlc_getaddrinfo_i11e_with<F>(
    name: Option<&str>,
    port: u32,
    hints: Option<&AddrInfoHints>,
    interrupt: Option<&InterruptToken>,
    resolver: F,
) -> Result<Vec<AddrInfo>, EaiError>
where
    F: FnOnce(Option<&str>, Option<&str>, &AddrInfoHints) -> Result<Vec<AddrInfo>, EaiError>
        + Send
        + 'static,
{
    let service = format_port(port)?;
    let hints = hints.copied().unwrap_or_default();
    let req = GaiRequest::new(name.map(str::to_string), service, hints);
    let done = VlcSemaphore::new(0);

    getaddrinfo_a_with(&req, &done, resolver)?;

    match interrupt {
        Some(token) => {
            let _interrupted = done.wait_i11e(token);
        }
        None => done.wait(),
    }

    if gai_cancel(&req) == EaiError::Canceled {
        done.wait();
    }

    gai_suspend(&req);
    gai_error(&req)
}

/// Synchronous `getaddrinfo` backend using safe `std::net` resolution.
pub fn resolve_addrinfo(
    name: Option<&str>,
    service: Option<&str>,
    hints: &AddrInfoHints,
) -> Result<Vec<AddrInfo>, EaiError> {
    let known_flags = AiFlags::AI_PASSIVE.0
        | AiFlags::AI_CANONNAME.0
        | AiFlags::AI_NUMERICHOST.0
        | AiFlags::AI_V4MAPPED.0
        | AiFlags::AI_ALL.0
        | AiFlags::AI_ADDRCONFIG.0
        | AiFlags::AI_NUMERICSERV.0;
    if (hints.flags.0 & !known_flags) != 0 {
        return Err(EaiError::BadFlags);
    }

    match (hints.socktype, hints.protocol) {
        (SocketType::Stream, IpProtocol::Udp) | (SocketType::Dgram, IpProtocol::Tcp) => {
            return Err(EaiError::SockType);
        }
        _ => {}
    }

    let port: u16 = match service {
        None => 0,
        Some(s) => s.parse::<u16>().map_err(|_| EaiError::Service)?,
    };

    let (out_socktype, out_protocol) = match (hints.socktype, hints.protocol) {
        (SocketType::Any, IpProtocol::Any) => (SocketType::Stream, IpProtocol::Tcp),
        (SocketType::Any, IpProtocol::Tcp) => (SocketType::Stream, IpProtocol::Tcp),
        (SocketType::Any, IpProtocol::Udp) => (SocketType::Dgram, IpProtocol::Udp),
        (SocketType::Stream, IpProtocol::Any) => (SocketType::Stream, IpProtocol::Tcp),
        (SocketType::Dgram, IpProtocol::Any) => (SocketType::Dgram, IpProtocol::Udp),
        (st, proto) => (st, proto),
    };

    let want_canon = hints.flags.contains(AiFlags::AI_CANONNAME);
    let mut results = Vec::new();

    match name {
        None => {
            let passive = hints.flags.contains(AiFlags::AI_PASSIVE);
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

            match hints.family {
                AddressFamily::Inet => {
                    results.push(make_entry(
                        SocketAddr::V4(SocketAddrV4::new(v4, port)),
                        out_socktype,
                        out_protocol,
                        None,
                    ));
                }
                AddressFamily::Inet6 => {
                    results.push(make_entry(
                        SocketAddr::V6(SocketAddrV6::new(v6, port, 0, 0)),
                        out_socktype,
                        out_protocol,
                        None,
                    ));
                }
                AddressFamily::Unspec => {
                    results.push(make_entry(
                        SocketAddr::V6(SocketAddrV6::new(v6, port, 0, 0)),
                        out_socktype,
                        out_protocol,
                        None,
                    ));
                    results.push(make_entry(
                        SocketAddr::V4(SocketAddrV4::new(v4, port)),
                        out_socktype,
                        out_protocol,
                        None,
                    ));
                }
            }
        }
        Some("") => return Err(EaiError::NoName),
        Some(host) => {
            if let Ok(ip) = host.parse::<IpAddr>() {
                let mapped = map_ip_for_family(ip, port, hints)?;
                let canon = if want_canon {
                    Some(ip.to_string())
                } else {
                    None
                };
                results.push(make_entry(mapped, out_socktype, out_protocol, canon));
            } else {
                if hints.flags.contains(AiFlags::AI_NUMERICHOST) {
                    return Err(EaiError::NoName);
                }

                let addrs: Vec<SocketAddr> = (host, port)
                    .to_socket_addrs()
                    .map_err(|e| match e.kind() {
                        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => {
                            EaiError::Again
                        }
                        _ => EaiError::NoName,
                    })?
                    .collect();

                let mut v4_fallback = Vec::new();
                for addr in addrs {
                    match (addr, hints.family) {
                        (SocketAddr::V4(_), AddressFamily::Unspec | AddressFamily::Inet)
                        | (SocketAddr::V6(_), AddressFamily::Unspec | AddressFamily::Inet6) => {
                            let canon = if want_canon && results.is_empty() {
                                Some(host.to_string())
                            } else {
                                None
                            };
                            results.push(make_entry(addr, out_socktype, out_protocol, canon));
                        }
                        (SocketAddr::V4(v4), AddressFamily::Inet6)
                            if hints.flags.contains(AiFlags::AI_V4MAPPED) =>
                        {
                            let mapped = SocketAddr::V6(SocketAddrV6::new(
                                v4.ip().to_ipv6_mapped(),
                                v4.port(),
                                0,
                                0,
                            ));
                            v4_fallback.push(mapped);
                        }
                        _ => {}
                    }
                }

                if hints.family == AddressFamily::Inet6
                    && hints.flags.contains(AiFlags::AI_V4MAPPED)
                    && (results.is_empty() || hints.flags.contains(AiFlags::AI_ALL))
                {
                    for mapped in v4_fallback {
                        let canon = if want_canon && results.is_empty() {
                            Some(host.to_string())
                        } else {
                            None
                        };
                        results.push(make_entry(mapped, out_socktype, out_protocol, canon));
                    }
                }

                if results.is_empty() {
                    return Err(EaiError::NoName);
                }
            }
        }
    }

    Ok(results)
}

fn map_ip_for_family(
    ip: IpAddr,
    port: u16,
    hints: &AddrInfoHints,
) -> Result<SocketAddr, EaiError> {
    match (ip, hints.family) {
        (IpAddr::V4(v4), AddressFamily::Unspec | AddressFamily::Inet) => {
            Ok(SocketAddr::V4(SocketAddrV4::new(v4, port)))
        }
        (IpAddr::V4(v4), AddressFamily::Inet6) if hints.flags.contains(AiFlags::AI_V4MAPPED) => {
            Ok(SocketAddr::V6(SocketAddrV6::new(
                v4.to_ipv6_mapped(),
                port,
                0,
                0,
            )))
        }
        (IpAddr::V6(v6), AddressFamily::Unspec | AddressFamily::Inet6) => {
            Ok(SocketAddr::V6(SocketAddrV6::new(v6, port, 0, 0)))
        }
        _ => Err(EaiError::NoName),
    }
}

fn make_entry(
    addr: SocketAddr,
    socktype: SocketType,
    protocol: IpProtocol,
    canonname: Option<String>,
) -> AddrInfo {
    let family = match addr {
        SocketAddr::V4(_) => AddressFamily::Inet,
        SocketAddr::V6(_) => AddressFamily::Inet6,
    };
    AddrInfo {
        flags: AiFlags::NONE,
        family,
        socktype,
        protocol,
        addr,
        canonname,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_port_formatting_and_overflow() {
        assert_eq!(format_port(0), Ok(None));
        assert_eq!(format_port(80), Ok(Some("80".to_string())));
        assert_eq!(format_port(65535), Ok(Some("65535".to_string())));
        assert_eq!(format_port(99_999), Ok(Some("99999".to_string())));
        assert_eq!(format_port(100_000), Err(EaiError::NoName));

        assert_eq!(
            vlc_getaddrinfo_i11e(Some("127.0.0.1"), 100_000, None, None),
            Err(EaiError::NoName)
        );
        assert_eq!(
            vlc_getaddrinfo_i11e(Some("127.0.0.1"), 70_000, None, None),
            Err(EaiError::Service)
        );
    }

    #[test]
    fn test_numeric_and_passive_resolution() {
        let hints_v4 = AddrInfoHints {
            flags: AiFlags::AI_NUMERICHOST.union(AiFlags::AI_CANONNAME),
            family: AddressFamily::Inet,
            socktype: SocketType::Stream,
            protocol: IpProtocol::Tcp,
        };
        let res = vlc_getaddrinfo_i11e(Some("127.0.0.1"), 8080, Some(&hints_v4), None).unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].addr, "127.0.0.1:8080".parse().unwrap());
        assert_eq!(res[0].canonname.as_deref(), Some("127.0.0.1"));

        let hints_mapped = AddrInfoHints {
            flags: AiFlags::AI_NUMERICHOST.union(AiFlags::AI_V4MAPPED),
            family: AddressFamily::Inet6,
            socktype: SocketType::Dgram,
            protocol: IpProtocol::Any,
        };
        let mapped =
            vlc_getaddrinfo_i11e(Some("127.0.0.1"), 5353, Some(&hints_mapped), None).unwrap();
        assert_eq!(mapped[0].family, AddressFamily::Inet6);
        assert_eq!(mapped[0].protocol, IpProtocol::Udp);
        assert!(matches!(mapped[0].addr, SocketAddr::V6(_)));

        assert_eq!(
            vlc_getaddrinfo_i11e(Some("example.com"), 80, Some(&hints_v4), None),
            Err(EaiError::NoName)
        );

        let passive_hints = AddrInfoHints {
            flags: AiFlags::AI_PASSIVE,
            family: AddressFamily::Inet,
            ..Default::default()
        };
        let passive = vlc_getaddrinfo_i11e(None, 9000, Some(&passive_hints), None).unwrap();
        assert_eq!(passive[0].addr, "0.0.0.0:9000".parse().unwrap());

        let bad_hints = AddrInfoHints {
            socktype: SocketType::Stream,
            protocol: IpProtocol::Udp,
            ..Default::default()
        };
        assert_eq!(
            vlc_getaddrinfo_i11e(Some("127.0.0.1"), 80, Some(&bad_hints), None),
            Err(EaiError::SockType)
        );
    }

    #[test]
    fn test_interruptible_wait_and_cancel_state_machine() {
        let sem = VlcSemaphore::new(0);
        let token = InterruptToken::new();
        token.interrupt();
        assert!(sem.wait_i11e(&token));

        let sem_bg = VlcSemaphore::new(0);
        let token_bg = InterruptToken::new();
        let token_trigger = token_bg.clone();
        let ready = Arc::new((Mutex::new(false), Condvar::new()));
        let ready_clone = Arc::clone(&ready);

        let handle = thread::spawn(move || {
            let (lock, cvar) = &*ready_clone;
            let mut started = lock.lock().unwrap();
            while !*started {
                started = cvar.wait(started).unwrap();
            }
            token_trigger.interrupt();
        });

        {
            let (lock, cvar) = &*ready;
            let mut started = lock.lock().unwrap();
            *started = true;
            cvar.notify_one();
        }
        assert!(sem_bg.wait_i11e(&token_bg));
        handle.join().unwrap();

        let req_queued = GaiRequest::new(Some("localhost".to_string()), None, AddrInfoHints::default());
        assert_eq!(gai_cancel(&req_queued), EaiError::Canceled);
        assert_eq!(gai_error(&req_queued), Err(EaiError::Canceled));

        let req_in_prog = GaiRequest::new(Some("localhost".to_string()), None, AddrInfoHints::default());
        assert!(req_in_prog.try_begin());
        assert_eq!(gai_cancel(&req_in_prog), EaiError::NotCanceled);
        req_in_prog.complete(Ok(Vec::new()));
        assert_eq!(gai_cancel(&req_in_prog), EaiError::AllDone);
        gai_suspend(&req_in_prog);
        assert_eq!(gai_error(&req_in_prog), Ok(Vec::new()));
    }

    #[test]
    fn test_eai_error_codes_and_vlc_conversion() {
        assert_eq!(EaiError::NoName.code(), -2);
        assert_eq!(EaiError::InProgress.code(), -100);
        assert_eq!(EaiError::Canceled.code(), -101);
        assert_eq!(EaiError::NotCanceled.code(), -102);
        assert_eq!(EaiError::AllDone.code(), -103);
        assert_eq!(EaiError::Intr.code(), -104);
        assert_eq!(EaiError::from_code(-101), Some(EaiError::Canceled));
        assert_eq!(EaiError::from_code(999), None);

        let vlc_err = vlc_getaddrinfo_i11e_vlc(Some(""), 80, None, None).unwrap_err();
        assert!(matches!(vlc_err, VlcError::NotFound(_)));
        assert_eq!(VlcError::from(EaiError::Memory), VlcError::NoMem);
    }
}
