//! Interruptible DNS resolution for POSIX (`src/posix/getaddrinfo.c`).
//!
//! Pure-Rust port of `videolan/vlc` `src/posix/getaddrinfo.c`
//! (Copyright (C) 2016 Rémi Denis-Courmont).
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later, matching upstream VLC.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::thread;

use crate::prelude::*;

/// POSIX `getaddrinfo` error codes (`<netdb.h>`).
pub const EAI_BADFLAGS: i32 = -1;
pub const EAI_NONAME: i32 = -2;
pub const EAI_AGAIN: i32 = -3;
pub const EAI_FAIL: i32 = -4;
pub const EAI_FAMILY: i32 = -6;
pub const EAI_SOCKTYPE: i32 = -7;
pub const EAI_SERVICE: i32 = -8;
pub const EAI_MEMORY: i32 = -10;
pub const EAI_SYSTEM: i32 = -11;
pub const EAI_OVERFLOW: i32 = -12;

/// Address family constants.
pub const AF_UNSPEC: i32 = 0;
pub const AF_INET: i32 = 2;
pub const AF_INET6: i32 = 10;

/// Socket type constants.
pub const SOCK_STREAM: i32 = 1;
pub const SOCK_DGRAM: i32 = 2;

/// IP protocol constants.
pub const IPPROTO_TCP: i32 = 6;
pub const IPPROTO_UDP: i32 = 17;

/// `addrinfo::ai_flags` bitmask constants.
pub const AI_PASSIVE: u32 = 0x0001;
pub const AI_CANONNAME: u32 = 0x0002;
pub const AI_NUMERICHOST: u32 = 0x0004;
pub const AI_NUMERICSERV: u32 = 0x0400;

const KNOWN_AI_FLAGS: u32 = AI_PASSIVE | AI_CANONNAME | AI_NUMERICHOST | AI_NUMERICSERV;

/// Typed error returned by [`vlc_getaddrinfo_i11e`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum GaiError {
    BadFlags,
    NoName,
    Again,
    Fail,
    Family,
    SockType,
    Service,
    Memory,
    System(i32),
    Overflow,
    Interrupted,
}

impl GaiError {
    /// Returns the corresponding POSIX `EAI_*` integer error code.
    pub const fn code(&self) -> i32 {
        match self {
            Self::BadFlags => EAI_BADFLAGS,
            Self::NoName => EAI_NONAME,
            Self::Again => EAI_AGAIN,
            Self::Fail => EAI_FAIL,
            Self::Family => EAI_FAMILY,
            Self::SockType => EAI_SOCKTYPE,
            Self::Service => EAI_SERVICE,
            Self::Memory => EAI_MEMORY,
            Self::System(_) | Self::Interrupted => EAI_SYSTEM,
            Self::Overflow => EAI_OVERFLOW,
        }
    }
}

impl fmt::Display for GaiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadFlags => write!(f, "invalid value for ai_flags"),
            Self::NoName => write!(f, "name or service not known"),
            Self::Again => write!(f, "temporary failure in name resolution"),
            Self::Fail => write!(f, "non-recoverable failure in name resolution"),
            Self::Family => write!(f, "ai_family not supported"),
            Self::SockType => write!(f, "ai_socktype not supported"),
            Self::Service => write!(f, "servname not supported for ai_socktype"),
            Self::Memory => write!(f, "memory allocation failure"),
            Self::System(errno) => write!(f, "system error ({errno})"),
            Self::Overflow => write!(f, "argument buffer overflow"),
            Self::Interrupted => write!(f, "name resolution interrupted"),
        }
    }
}

impl std::error::Error for GaiError {}

impl From<GaiError> for VlcError {
    fn from(err: GaiError) -> Self {
        match err {
            GaiError::Memory => VlcError::NoMem,
            GaiError::BadFlags | GaiError::Family | GaiError::SockType | GaiError::Service => {
                VlcError::InvalidArg(err.to_string())
            }
            GaiError::NoName => VlcError::NotFound(err.to_string()),
            GaiError::Interrupted => VlcError::Generic(err.to_string()),
            GaiError::Again | GaiError::Fail | GaiError::System(_) | GaiError::Overflow => {
                VlcError::Io(err.to_string())
            }
        }
    }
}

/// Pure-Rust equivalent of `struct addrinfo` input hints.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct AddrInfoHints {
    pub flags: u32,
    pub family: i32,
    pub socktype: i32,
    pub protocol: i32,
}

/// Pure-Rust equivalent of a resolved `struct addrinfo` entry.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AddrInfo {
    pub flags: u32,
    pub family: i32,
    pub socktype: i32,
    pub protocol: i32,
    pub addr: SocketAddr,
    pub canonname: Option<String>,
}

#[derive(Debug, Default)]
struct WaitFlags {
    done: bool,
    interrupted: bool,
}

#[derive(Debug, Default)]
struct GaiWaitState {
    flags: Mutex<WaitFlags>,
    cv: Condvar,
}

impl GaiWaitState {
    fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    fn post(&self) {
        let mut guard = match self.flags.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.done = true;
        self.cv.notify_all();
    }

    fn interrupt(&self) {
        let mut guard = match self.flags.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.interrupted = true;
        self.cv.notify_all();
    }

    /// Waits like `vlc_sem_wait_i11e(&req.done)`: returns `true` if `done` was
    /// posted, or `false` if interrupted by `token`.
    fn wait_i11e(self: &Arc<Self>, token: Option<&InterruptToken>) -> bool {
        if let Some(tok) = token {
            if !tok.register_waiter(self) {
                return false;
            }
        }
        let guard = match self.flags.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        let guard = match self.cv.wait_while(guard, |s| !s.done && !s.interrupted) {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.done && !guard.interrupted
    }
}

#[derive(Debug, Default)]
struct InterruptInner {
    interrupted: AtomicBool,
    waiters: Mutex<Vec<Weak<GaiWaitState>>>,
}

/// Cooperative interrupt token mirroring `vlc_interrupt_t` for `vlc_sem_wait_i11e`.
#[derive(Debug, Clone, Default)]
pub struct InterruptToken {
    inner: Arc<InterruptInner>,
}

impl InterruptToken {
    /// Creates an active, un-interrupted token.
    pub fn new() -> Self {
        Self::default()
    }

    /// Signals all current and future waiters on this token to abort promptly.
    pub fn interrupt(&self) {
        self.inner.interrupted.store(true, Ordering::SeqCst);
        let waiters = {
            let mut list = match self.inner.waiters.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            std::mem::take(&mut *list)
        };
        for weak in waiters {
            if let Some(waiter) = weak.upgrade() {
                waiter.interrupt();
            }
        }
    }

    /// Returns `true` if [`Self::interrupt`] has been called.
    pub fn is_interrupted(&self) -> bool {
        self.inner.interrupted.load(Ordering::SeqCst)
    }

    /// Clears the interrupted state so the token may be reused.
    pub fn reset(&self) {
        self.inner.interrupted.store(false, Ordering::SeqCst);
    }

    fn register_waiter(&self, waiter: &Arc<GaiWaitState>) -> bool {
        let mut list = match self.inner.waiters.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if self.is_interrupted() {
            return false;
        }
        list.retain(|w| w.strong_count() > 0);
        list.push(Arc::downgrade(waiter));
        true
    }
}

/// Request state mirroring `struct vlc_gai_req`.
struct VlcGaiReq {
    name: Option<String>,
    service: Option<String>,
    hints: Option<AddrInfoHints>,
    result: Mutex<Result<Vec<AddrInfo>, GaiError>>,
    done: Arc<GaiWaitState>,
}

/// Formats `port` into the POSIX 6-byte decimal service buffer equivalent (`"0"`..`"99999"`).
///
/// Mirrors `snprintf(portbuf, sizeof(portbuf), "%u", port) >= sizeof(portbuf)` returning
/// `EAI_NONAME` when `port` does not fit in 5 digits (`port >= 100_000`).
pub fn format_service_port(port: u32) -> Result<Option<String>, GaiError> {
    if port == 0 {
        return Ok(None);
    }
    let formatted = port.to_string();
    // Mirrors `char portbuf[6]` check in `vlc_getaddrinfo_i11e`.
    if formatted.len() >= 6 {
        return Err(GaiError::NoName);
    }
    Ok(Some(formatted))
}

fn validate_hints(hints: Option<&AddrInfoHints>) -> Result<AddrInfoHints, GaiError> {
    let h = hints.copied().unwrap_or_default();
    if (h.flags & !KNOWN_AI_FLAGS) != 0 {
        return Err(GaiError::BadFlags);
    }
    if h.family != AF_UNSPEC && h.family != AF_INET && h.family != AF_INET6 {
        return Err(GaiError::Family);
    }
    if h.socktype != 0 && h.socktype != SOCK_STREAM && h.socktype != SOCK_DGRAM {
        return Err(GaiError::SockType);
    }
    Ok(h)
}

fn effective_protocol(socktype: i32, requested_proto: i32) -> i32 {
    if requested_proto != 0 {
        requested_proto
    } else if socktype == SOCK_STREAM {
        IPPROTO_TCP
    } else if socktype == SOCK_DGRAM {
        IPPROTO_UDP
    } else {
        0
    }
}

fn addr_family(addr: &SocketAddr) -> i32 {
    match addr {
        SocketAddr::V4(_) => AF_INET,
        SocketAddr::V6(_) => AF_INET6,
    }
}

/// Pure-Rust synchronous `getaddrinfo` backend invoked inside `vlc_gai_thread`.
pub fn resolve_getaddrinfo(
    name: Option<&str>,
    service: Option<&str>,
    hints: Option<&AddrInfoHints>,
) -> Result<Vec<AddrInfo>, GaiError> {
    let h = validate_hints(hints)?;

    if name.is_none() && service.is_none() {
        return Err(GaiError::NoName);
    }

    let port: u16 = match service {
        None => 0,
        Some(svc) => svc.parse::<u16>().map_err(|_| GaiError::Service)?,
    };

    let mut addrs: Vec<SocketAddr> = Vec::new();
    let canonname = if (h.flags & AI_CANONNAME) != 0 {
        name.map(|s| s.to_string())
    } else {
        None
    };

    match name {
        None => {
            let passive = (h.flags & AI_PASSIVE) != 0;
            if h.family == AF_UNSPEC || h.family == AF_INET {
                let ip = if passive {
                    IpAddr::V4(Ipv4Addr::UNSPECIFIED)
                } else {
                    IpAddr::V4(Ipv4Addr::LOCALHOST)
                };
                addrs.push(SocketAddr::new(ip, port));
            }
            if h.family == AF_UNSPEC || h.family == AF_INET6 {
                let ip = if passive {
                    IpAddr::V6(Ipv6Addr::UNSPECIFIED)
                } else {
                    IpAddr::V6(Ipv6Addr::LOCALHOST)
                };
                addrs.push(SocketAddr::new(ip, port));
            }
        }
        Some("") => return Err(GaiError::NoName),
        Some(host) => {
            if let Ok(ip) = host.parse::<IpAddr>() {
                addrs.push(SocketAddr::new(ip, port));
            } else if (h.flags & AI_NUMERICHOST) != 0 {
                return Err(GaiError::NoName);
            } else {
                let iter = (host, port)
                    .to_socket_addrs()
                    .map_err(|_| GaiError::NoName)?;
                addrs.extend(iter);
            }
        }
    }

    let socktype = if h.socktype == 0 {
        SOCK_STREAM
    } else {
        h.socktype
    };
    let protocol = effective_protocol(socktype, h.protocol);

    let results: Vec<AddrInfo> = addrs
        .into_iter()
        .filter(|addr| h.family == AF_UNSPEC || addr_family(addr) == h.family)
        .map(|addr| AddrInfo {
            flags: h.flags,
            family: addr_family(&addr),
            socktype,
            protocol,
            addr,
            canonname: canonname.clone(),
        })
        .collect();

    if results.is_empty() {
        Err(GaiError::NoName)
    } else {
        Ok(results)
    }
}

/// Worker entry point mirroring `static void *vlc_gai_thread(void *data)`.
fn vlc_gai_thread<F>(req: Arc<VlcGaiReq>, resolver: F)
where
    F: FnOnce(Option<&str>, Option<&str>, Option<&AddrInfoHints>) -> Result<Vec<AddrInfo>, GaiError>,
{
    let res = resolver(req.name.as_deref(), req.service.as_deref(), req.hints.as_ref());
    {
        let mut guard = match req.result.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        *guard = res;
    }
    req.done.post();
}

/// Interruptible `getaddrinfo` wrapper with a pluggable resolver backend.
///
/// Mirrors `vlc_getaddrinfo_i11e` from `src/posix/getaddrinfo.c`:
/// validates and formats `port`, spawns a worker thread `"vlc-getaddrinfo"`,
/// and waits interruptibly on the completion semaphore.
pub fn vlc_getaddrinfo_i11e_with_resolver<F>(
    name: Option<&str>,
    port: u32,
    hints: Option<&AddrInfoHints>,
    interrupt: Option<&InterruptToken>,
    resolver: F,
) -> Result<Vec<AddrInfo>, GaiError>
where
    F: FnOnce(Option<&str>, Option<&str>, Option<&AddrInfoHints>) -> Result<Vec<AddrInfo>, GaiError>
        + Send
        + 'static,
{
    let service = format_service_port(port)?;

    if let Some(tok) = interrupt {
        if tok.is_interrupted() {
            return Err(GaiError::Interrupted);
        }
    }

    let req = Arc::new(VlcGaiReq {
        name: name.map(str::to_string),
        service,
        hints: hints.copied(),
        result: Mutex::new(Err(GaiError::System(0))),
        done: GaiWaitState::new(),
    });

    let req_worker = Arc::clone(&req);
    let handle = thread::Builder::new()
        .name("vlc-getaddrinfo".to_string())
        .spawn(move || {
            vlc_gai_thread(req_worker, resolver);
        })
        .map_err(|_| GaiError::System(11))?;

    let completed = req.done.wait_i11e(interrupt);
    if !completed {
        return Err(GaiError::Interrupted);
    }

    let _ = handle.join();
    let guard = match req.result.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.clone()
}

/// Interruptible DNS resolution mirroring `int vlc_getaddrinfo_i11e(...)`.
pub fn vlc_getaddrinfo_i11e(
    name: Option<&str>,
    port: u32,
    hints: Option<&AddrInfoHints>,
    interrupt: Option<&InterruptToken>,
) -> Result<Vec<AddrInfo>, GaiError> {
    vlc_getaddrinfo_i11e_with_resolver(name, port, hints, interrupt, resolve_getaddrinfo)
}

/// Convenience wrapper returning [`VlcResult`] for callers using `crate::prelude`.
pub fn vlc_getaddrinfo_i11e_vlc(
    name: Option<&str>,
    port: u32,
    hints: Option<&AddrInfoHints>,
    interrupt: Option<&InterruptToken>,
) -> VlcResult<Vec<AddrInfo>> {
    vlc_getaddrinfo_i11e(name, port, hints, interrupt).map_err(VlcError::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn port_formatting_matches_posix_portbuf() {
        assert_eq!(format_service_port(0), Ok(None));
        assert_eq!(format_service_port(80), Ok(Some("80".to_string())));
        assert_eq!(format_service_port(65535), Ok(Some("65535".to_string())));
        assert_eq!(format_service_port(99999), Ok(Some("99999".to_string())));
        assert_eq!(format_service_port(100_000), Err(GaiError::NoName));
        assert_eq!(vlc_getaddrinfo_i11e(Some("127.0.0.1"), 100_000, None, None), Err(GaiError::NoName));
    }

    #[test]
    fn numeric_ipv4_and_ipv6_resolution() {
        let v4 = vlc_getaddrinfo_i11e(Some("127.0.0.1"), 8080, None, None).unwrap();
        assert_eq!(v4.len(), 1);
        assert_eq!(v4[0].family, AF_INET);
        assert_eq!(v4[0].socktype, SOCK_STREAM);
        assert_eq!(v4[0].protocol, IPPROTO_TCP);
        assert_eq!(v4[0].addr, "127.0.0.1:8080".parse().unwrap());

        let hints = AddrInfoHints {
            flags: AI_NUMERICHOST | AI_CANONNAME,
            family: AF_INET6,
            socktype: SOCK_DGRAM,
            protocol: 0,
        };
        let v6 = vlc_getaddrinfo_i11e(Some("::1"), 5353, Some(&hints), None).unwrap();
        assert_eq!(v6.len(), 1);
        assert_eq!(v6[0].family, AF_INET6);
        assert_eq!(v6[0].socktype, SOCK_DGRAM);
        assert_eq!(v6[0].protocol, IPPROTO_UDP);
        assert_eq!(v6[0].canonname.as_deref(), Some("::1"));
        assert_eq!(v6[0].addr, "[::1]:5353".parse().unwrap());
    }

    #[test]
    fn hints_validation_and_passive_null_name() {
        let bad_flags = AddrInfoHints {
            flags: 0x8000_0000,
            ..Default::default()
        };
        assert_eq!(
            vlc_getaddrinfo_i11e(Some("127.0.0.1"), 80, Some(&bad_flags), None),
            Err(GaiError::BadFlags)
        );

        let passive_v4 = AddrInfoHints {
            flags: AI_PASSIVE,
            family: AF_INET,
            socktype: SOCK_STREAM,
            protocol: 0,
        };
        let res = vlc_getaddrinfo_i11e(None, 554, Some(&passive_v4), None).unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].addr, "0.0.0.0:554".parse().unwrap());
    }

    #[test]
    fn interrupt_aborts_wait_immediately() {
        let token = InterruptToken::new();
        token.interrupt();
        let err = vlc_getaddrinfo_i11e(Some("127.0.0.1"), 80, None, Some(&token));
        assert_eq!(err, Err(GaiError::Interrupted));
        assert_eq!(err.unwrap_err().code(), EAI_SYSTEM);

        // Also verify mid-flight interruption wakes the waiter without hanging.
        let tok2 = InterruptToken::new();
        let tok2_trigger = tok2.clone();
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let gate_worker = Arc::clone(&gate);

        let res = vlc_getaddrinfo_i11e_with_resolver(
            Some("example.invalid"),
            80,
            None,
            Some(&tok2),
            move |_, _, _| {
                tok2_trigger.interrupt();
                let (m, cv) = &*gate_worker;
                let g = m.lock().unwrap();
                let _ = cv.wait_timeout(g, Duration::from_millis(2));
                Err(GaiError::Again)
            },
        );
        assert_eq!(res, Err(GaiError::Interrupted));
    }
}
