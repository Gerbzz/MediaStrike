//! Pure-Rust port of `videolan/vlc` `modules/access/srt.c` (SRT access module).
//!
//! Upstream source: `modules/access/srt.c` (~572 LOC), with shared parameter
//! definitions from `modules/access/srt_common.h` and URL query parsing from
//! `modules/access/srt_common.c`.
//!
//! Copyright (C) 2017-2018, Collabora Ltd.
//! Copyright (C) 2018, Haivision Systems Inc.
//! Authors: Justin Kim <justin.kim@collabora.com>,
//!          Roman Diouskine <rdiouskine@haivision.com>
//!
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later),
//! matching upstream `videolan/vlc` provenance.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// SRT parameter names (`srt_common.h`).
pub const SRT_PARAM_LATENCY: &str = "latency";
pub const SRT_PARAM_PASSPHRASE: &str = "passphrase";
pub const SRT_PARAM_PAYLOAD_SIZE: &str = "payload-size";
pub const SRT_PARAM_BANDWIDTH_OVERHEAD_LIMIT: &str = "bandwidth-overhead-limit";
pub const SRT_PARAM_CHUNK_SIZE: &str = "chunk-size";
pub const SRT_PARAM_POLL_TIMEOUT: &str = "poll-timeout";
pub const SRT_PARAM_KEY_LENGTH: &str = "key-length";
pub const SRT_PARAM_STREAMID: &str = "streamid";
pub const SRT_PARAM_MODE: &str = "mode";

/// VLC core caching variable queried by `STREAM_GET_PTS_DELAY`.
pub const VLC_VAR_NETWORK_CACHING: &str = "network-caching";
pub const DEFAULT_NETWORK_CACHING_MS: i32 = 1_000;

/// SRT mode names (`srt_common.h`).
pub const SRT_MODE_CALLER_TEXT: &str = "caller";
pub const SRT_MODE_LISTENER_TEXT: &str = "listener";

/// Default libsrt live constants (`srt/srt.h` & `srt_common.h`).
pub const SRT_LIVE_DEF_PLSIZE: usize = 1316;
pub const SRT_LIVE_MAX_PLSIZE: usize = 1456;
pub const SRT_LIVE_DEF_LATENCY_MS: i32 = 120;

pub const SRT_DEFAULT_BANDWIDTH_OVERHEAD_LIMIT: i32 = 25;
pub const SRT_DEFAULT_CHUNK_SIZE: usize = SRT_LIVE_DEF_PLSIZE;
pub const SRT_DEFAULT_PORT: u16 = 9000;
pub const SRT_MIN_CHUNKS_TRYREAD: usize = 10;
pub const SRT_MAX_CHUNKS_TRYREAD: usize = 100;
pub const SRT_DEFAULT_POLL_TIMEOUT: i32 = -1;
pub const SRT_DEFAULT_LATENCY: i32 = SRT_LIVE_DEF_LATENCY_MS;
pub const SRT_DEFAULT_PAYLOAD_SIZE: i32 = SRT_LIVE_DEF_PLSIZE as i32;
pub const SRT_DEFAULT_KEY_LENGTH: i32 = 16;

/// Allowed crypto key lengths in bytes (`srt_key_lengths`).
pub const SRT_KEY_LENGTHS: [i32; 3] = [16, 24, 32];
pub const SRT_KEY_LENGTH_NAMES: [&str; 3] = ["16 bytes", "24 bytes", "32 bytes"];

/// Mode dropdown values & labels (`srt_mode_values` / `srt_mode_names`).
pub const SRT_MODE_NAMES: [&str; 2] = [SRT_MODE_CALLER_TEXT, SRT_MODE_LISTENER_TEXT];
pub const SRT_MODE_VALUES: [SrtMode; 2] = [SrtMode::Caller, SrtMode::Listener];

/// Invalid socket sentinel (`SRT_INVALID_SOCK`).
pub const SRT_INVALID_SOCK: SrtSocketId = -1;

/// Epoll event bitflags (`SRT_EPOLL_IN`, `SRT_EPOLL_OUT`, `SRT_EPOLL_ERR`).
pub const SRT_EPOLL_IN: u32 = 0x01;
pub const SRT_EPOLL_OUT: u32 = 0x04;
pub const SRT_EPOLL_ERR: u32 = 0x08;

/// Socket identifier mirroring `SRTSOCKET`.
pub type SrtSocketId = i32;

/// Epoll descriptor identifier (`i_poll_id`).
pub type SrtPollId = i32;

/// SRT connection mode (`srt_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum SrtMode {
    #[default]
    Caller = 0,
    Listener = 1,
}

impl SrtMode {
    /// Converts from integer option value.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Caller),
            1 => Some(Self::Listener),
            _ => None,
        }
    }

    /// Converts to integer option value.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Returns the mode label string (`"caller"` or `"listener"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Caller => SRT_MODE_CALLER_TEXT,
            Self::Listener => SRT_MODE_LISTENER_TEXT,
        }
    }
}

/// SRT socket lifecycle state (`SRT_SOCKSTATUS`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SrtSockStatus {
    #[default]
    Init,
    Opened,
    Listening,
    Connecting,
    Connected,
    Broken,
    Closing,
    Closed,
    NonExist,
}

/// SRT error codes checked by `srt.c` (`srt_getlasterror`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SrtErrno {
    #[default]
    Success,
    AsyncRcv,
    AsyncSnd,
    Timeout,
    ConnLost,
    InvalidSock,
    System(i32),
}

impl SrtErrno {
    /// Human-readable reason string matching `srt_getlasterror_str()`.
    pub fn description(self) -> &'static str {
        match self {
            Self::Success => "Success",
            Self::AsyncRcv => "Operation not supported: no data available (SRT_EASYNCRCV)",
            Self::AsyncSnd => "Operation not supported: no buffer space (SRT_EASYNCSND)",
            Self::Timeout => "Connection timed out (SRT_ETIMEOUT)",
            Self::ConnLost => "Connection was broken",
            Self::InvalidSock => "Invalid socket",
            Self::System(_) => "SRT socket error",
        }
    }
}

/// SRT socket options configured in `srt_schedule_reconnect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SrtSockOpt {
    SndSyn,
    RcvSyn,
    TsbpdMode,
    Sender,
    Latency,
    PbKeyLen,
    Passphrase,
    StreamId,
    Ipv6Only,
    ReuseAddr,
}

/// Typed value passed to `SrtTransport::setsockopt`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SrtSockOptValue {
    Bool(bool),
    Int(i32),
    Str(String),
}

/// Resolved endpoint address (`struct addrinfo` subset needed by `srt.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SrtResolvedAddr {
    pub host: String,
    pub port: u16,
    pub is_ipv6: bool,
    pub passive: bool,
}

/// Parsed URL parameters (`srt_params_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SrtParams {
    pub latency: i32,
    pub passphrase: Option<String>,
    pub key_length: i32,
    pub payload_size: i32,
    pub bandwidth_overhead_limit: i32,
    pub streamid: Option<String>,
    pub mode: SrtMode,
}

impl Default for SrtParams {
    fn default() -> Self {
        Self {
            latency: -1,
            passphrase: None,
            key_length: SRT_DEFAULT_KEY_LENGTH,
            payload_size: SRT_DEFAULT_PAYLOAD_SIZE,
            bandwidth_overhead_limit: SRT_DEFAULT_BANDWIDTH_OVERHEAD_LIMIT,
            streamid: None,
            mode: SrtMode::Caller,
        }
    }
}

/// Parsed host/port from an SRT URL (`vlc_UrlParse` subset).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SrtParsedUrl {
    pub scheme: String,
    pub host: String,
    pub port: u16,
    pub query: Option<String>,
}

/// Inheritable module configuration (`var_InheritInteger` / `var_InheritString`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SrtModuleConfig {
    pub network_caching_ms: i32,
    pub poll_timeout_ms: i32,
    pub latency_ms: i32,
    pub passphrase: String,
    pub key_length: i32,
    pub streamid: String,
    pub mode: SrtMode,
}

impl Default for SrtModuleConfig {
    fn default() -> Self {
        Self {
            network_caching_ms: DEFAULT_NETWORK_CACHING_MS,
            poll_timeout_ms: SRT_DEFAULT_POLL_TIMEOUT,
            latency_ms: SRT_DEFAULT_LATENCY,
            passphrase: String::new(),
            key_length: SRT_DEFAULT_KEY_LENGTH,
            streamid: String::new(),
            mode: SrtMode::Caller,
        }
    }
}

/// Stream control queries handled by `Control()` in `modules/access/srt.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum StreamControlQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetPtsDelay,
    Other(i32),
}

/// Response returned by `Control()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlResponse {
    Bool(bool),
    PtsDelay(VlcTick),
}

/// VLC module descriptor metadata (`vlc_module_begin() ... vlc_module_end()`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SrtModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
    pub default_port: u16,
    pub default_poll_timeout: i32,
    pub default_latency: i32,
    pub default_key_length: i32,
    pub default_mode: SrtMode,
}

pub const SRT_MODULE_DESCRIPTOR: SrtModuleDescriptor = SrtModuleDescriptor {
    shortname: "SRT",
    description: "SRT input",
    capability: "access",
    score: 0,
    shortcut: "srt",
    default_port: SRT_DEFAULT_PORT,
    default_poll_timeout: SRT_DEFAULT_POLL_TIMEOUT,
    default_latency: SRT_DEFAULT_LATENCY,
    default_key_length: SRT_DEFAULT_KEY_LENGTH,
    default_mode: SrtMode::Caller,
};

/// Abstract safe-Rust backend representing libsrt + OS name resolution + interrupt state.
///
/// This mirrors the C libsrt calls in `modules/access/srt.c` (`srt_startup`,
/// `srt_cleanup`, `srt_create_socket`, `srt_close`, `srt_setsockopt`,
/// `srt_connect`, `srt_bind`, `srt_listen`, `srt_accept`, `srt_recvmsg`,
/// `srt_getsockstate`, `srt_epoll_*`, `vlc_getaddrinfo`, `vlc_killed`)
/// without requiring FFI or `unsafe` code.
pub trait SrtTransport: Send + Sync {
    fn startup(&mut self) -> VlcResult<()>;
    fn cleanup(&mut self);

    fn resolve_addr(
        &self,
        host: Option<&str>,
        port: u16,
        passive: bool,
    ) -> VlcResult<SrtResolvedAddr>;

    fn epoll_create(&mut self) -> VlcResult<SrtPollId>;
    fn epoll_release(&mut self, poll_id: SrtPollId);
    fn epoll_add_usock(&mut self, poll_id: SrtPollId, sock: SrtSocketId, events: u32)
        -> VlcResult<()>;
    fn epoll_remove_usock(&mut self, poll_id: SrtPollId, sock: SrtSocketId);
    fn epoll_wait(&mut self, poll_id: SrtPollId, timeout_ms: i32) -> Result<Vec<SrtSocketId>, SrtErrno>;

    fn create_socket(&mut self) -> VlcResult<SrtSocketId>;
    fn close(&mut self, sock: SrtSocketId);
    fn setsockopt(
        &mut self,
        sock: SrtSocketId,
        opt: SrtSockOpt,
        val: SrtSockOptValue,
    ) -> VlcResult<()>;
    fn connect(&mut self, sock: SrtSocketId, addr: &SrtResolvedAddr) -> VlcResult<()>;
    fn bind(&mut self, sock: SrtSocketId, addr: &SrtResolvedAddr) -> VlcResult<()>;
    fn listen(&mut self, sock: SrtSocketId, backlog: i32) -> VlcResult<()>;
    fn accept(&mut self, sock: SrtSocketId) -> Result<SrtSocketId, SrtErrno>;
    fn getsockstate(&self, sock: SrtSocketId) -> SrtSockStatus;
    fn recvmsg(&mut self, sock: SrtSocketId, max_len: usize) -> Result<Vec<u8>, SrtErrno>;
    fn last_error(&self) -> SrtErrno;
    fn is_killed(&self) -> bool;
}

/// Shared interrupt state mirroring `p_sys->lock`, `p_sys->i_poll_id`,
/// `p_sys->sock`, and `p_sys->b_interrupted` in `srt.c`.
#[derive(Debug, Default)]
pub struct SrtInterruptState {
    pub poll_id: SrtPollId,
    pub sock: SrtSocketId,
    pub interrupted: bool,
}

impl SrtInterruptState {
    pub fn new() -> Self {
        Self {
            poll_id: -1,
            sock: SRT_INVALID_SOCK,
            interrupted: false,
        }
    }
}

/// Internal stream state (`stream_sys_t` in `modules/access/srt.c`).
#[derive(Debug, Clone)]
pub struct SrtStreamSys {
    pub sock: SrtSocketId,
    pub poll_id: SrtPollId,
    pub interrupt_state: Arc<Mutex<SrtInterruptState>>,
    pub host: String,
    pub port: u16,
    /// Number of `SRT_LIVE_MAX_PLSIZE` chunks to allocate in the next read.
    pub chunks: usize,
}

impl SrtStreamSys {
    fn new(host: String, port: u16) -> Self {
        Self {
            sock: SRT_INVALID_SOCK,
            poll_id: -1,
            interrupt_state: Arc::new(Mutex::new(SrtInterruptState::new())),
            host,
            port,
            chunks: 0,
        }
    }
}

/// Pure-Rust SRT access stream (`stream_t` + `stream_sys_t` + diagnostic log).
pub struct SrtAccessStream<T: SrtTransport> {
    pub url: String,
    pub config: SrtModuleConfig,
    pub sys: SrtStreamSys,
    pub transport: T,
    pub logs: Vec<String>,
    opened: bool,
}

impl<T: SrtTransport> SrtAccessStream<T> {
    /// Opens an SRT access stream (`Open` in `modules/access/srt.c`).
    pub fn open(url: impl Into<String>, config: SrtModuleConfig, mut transport: T) -> VlcResult<Self> {
        let url = url.into();
        let mut logs = Vec::new();

        transport.startup()?;

        let parsed = match parse_srt_url_endpoint(&url) {
            Ok(parsed) => parsed,
            Err(err) => {
                logs.push(format!("Failed to parse input URL ({url}): {err}"));
                transport.cleanup();
                return Err(err);
            }
        };

        let port = if parsed.port != 0 {
            parsed.port
        } else {
            SRT_DEFAULT_PORT
        };

        let mut sys = SrtStreamSys::new(parsed.host, port);

        match transport.epoll_create() {
            Ok(poll_id) if poll_id >= 0 => {
                sys.poll_id = poll_id;
            }
            Ok(_) | Err(_) => {
                logs.push("Failed to create poll id for SRT socket.".to_string());
                transport.cleanup();
                return Err(VlcError::Generic(
                    "Failed to create poll id for SRT socket".to_string(),
                ));
            }
        }

        sys.sock = SRT_INVALID_SOCK;
        if let Ok(mut guard) = sys.interrupt_state.lock() {
            guard.poll_id = sys.poll_id;
            guard.sock = sys.sock;
            guard.interrupted = false;
        }

        let mut stream = Self {
            url,
            config,
            sys,
            transport,
            logs,
            opened: true,
        };

        if !stream.schedule_reconnect() {
            stream.logs.push("Failed to schedule connect".to_string());
            if stream.sys.sock != SRT_INVALID_SOCK {
                stream.transport.close(stream.sys.sock);
                stream.sys.sock = SRT_INVALID_SOCK;
            }
            if stream.sys.poll_id >= 0 {
                stream.transport.epoll_release(stream.sys.poll_id);
                stream.sys.poll_id = -1;
            }
            stream.transport.cleanup();
            stream.opened = false;
            return Err(VlcError::Generic("Failed to schedule SRT connect".to_string()));
        }

        Ok(stream)
    }

    /// Closes the SRT access stream (`Close` in `modules/access/srt.c`).
    pub fn close(&mut self) {
        if !self.opened {
            return;
        }
        if self.sys.poll_id >= 0 && self.sys.sock != SRT_INVALID_SOCK {
            self.transport
                .epoll_remove_usock(self.sys.poll_id, self.sys.sock);
        }
        if self.sys.sock != SRT_INVALID_SOCK {
            self.transport.close(self.sys.sock);
            self.sys.sock = SRT_INVALID_SOCK;
        }
        if self.sys.poll_id >= 0 {
            self.transport.epoll_release(self.sys.poll_id);
            self.sys.poll_id = -1;
        }
        if let Ok(mut guard) = self.sys.interrupt_state.lock() {
            guard.poll_id = -1;
            guard.sock = SRT_INVALID_SOCK;
            guard.interrupted = false;
        }
        self.transport.cleanup();
        self.opened = false;
    }

    /// Returns whether the stream is currently open.
    pub fn is_open(&self) -> bool {
        self.opened
    }

    /// Returns an interrupt handle that invokes `srt_wait_interrupted` logic
    /// safely from another thread or callback.
    pub fn interrupt_handle(&self) -> Arc<Mutex<SrtInterruptState>> {
        Arc::clone(&self.sys.interrupt_state)
    }

    /// Handles stream control queries (`Control` in `modules/access/srt.c`).
    pub fn control(&self, query: StreamControlQuery) -> VlcResult<StreamControlResponse> {
        match query {
            StreamControlQuery::CanSeek
            | StreamControlQuery::CanFastSeek
            | StreamControlQuery::CanPause
            | StreamControlQuery::CanControlPace => Ok(StreamControlResponse::Bool(false)),
            StreamControlQuery::GetPtsDelay => Ok(StreamControlResponse::PtsDelay(
                vlc_tick_from_ms(i64::from(self.config.network_caching_ms)),
            )),
            StreamControlQuery::Other(code) => Err(VlcError::Generic(format!(
                "Unsupported SRT stream control query: {code}"
            ))),
        }
    }

    /// Interrupt callback matching `srt_wait_interrupted` in `modules/access/srt.c`.
    ///
    /// Marks `b_interrupted = true` and removes the active socket from the epoll set
    /// so `epoll_wait` wakes up immediately.
    pub fn wait_interrupted(&mut self) {
        srt_wait_interrupted(&self.sys.interrupt_state, &mut self.transport, &mut self.logs);
    }

    /// Schedules a new SRT caller connect or listener bind/listen/accept
    /// (`srt_schedule_reconnect` in `modules/access/srt.c`).
    pub fn schedule_reconnect(&mut self) -> bool {
        let mut latency = self.config.latency_ms;
        let mut passphrase = if self.config.passphrase.is_empty() {
            None
        } else {
            Some(self.config.passphrase.clone())
        };
        let mut streamid = if self.config.streamid.is_empty() {
            None
        } else {
            Some(self.config.streamid.clone())
        };

        let mut params = SrtParams {
            mode: self.config.mode,
            ..SrtParams::default()
        };

        if !self.url.is_empty() {
            if let Some(parsed_params) = srt_parse_url(&self.url) {
                if parsed_params.latency != -1 {
                    latency = parsed_params.latency;
                }
                if parsed_params.passphrase.is_some() {
                    passphrase = parsed_params.passphrase.clone();
                }
                if parsed_params.streamid.is_some() {
                    streamid = parsed_params.streamid.clone();
                }
                params.mode = parsed_params.mode;
                params.key_length = parsed_params.key_length;
                params.payload_size = parsed_params.payload_size;
                params.bandwidth_overhead_limit = parsed_params.bandwidth_overhead_limit;
            }
        }

        let mut resolved_caller: Option<SrtResolvedAddr> = None;
        if params.mode != SrtMode::Listener {
            match self
                .transport
                .resolve_addr(Some(self.sys.host.as_str()), self.sys.port, false)
            {
                Ok(addr) => resolved_caller = Some(addr),
                Err(err) => {
                    self.logs.push(format!(
                        "Cannot resolve [{}]:{} (reason: {err})",
                        self.sys.host, self.sys.port
                    ));
                    return false;
                }
            }
        }

        // Always start with a fresh socket
        if self.sys.sock != SRT_INVALID_SOCK {
            self.transport
                .epoll_remove_usock(self.sys.poll_id, self.sys.sock);
            self.transport.close(self.sys.sock);
            self.sys.sock = SRT_INVALID_SOCK;
        }

        let sock = match self.transport.create_socket() {
            Ok(sock) if sock != SRT_INVALID_SOCK => sock,
            _ => {
                self.logs.push("Failed to open socket.".to_string());
                self.sync_interrupt_state();
                return false;
            }
        };
        self.sys.sock = sock;
        self.sync_interrupt_state();

        let mut failed = false;

        // Make SRT non-blocking
        let _ = self
            .transport
            .setsockopt(sock, SrtSockOpt::SndSyn, SrtSockOptValue::Bool(false));
        let _ = self
            .transport
            .setsockopt(sock, SrtSockOpt::RcvSyn, SrtSockOptValue::Bool(false));

        // Make sure TSBPD mode is enabled (SRT mode)
        let _ = self
            .transport
            .setsockopt(sock, SrtSockOpt::TsbpdMode, SrtSockOptValue::Int(1));

        // This is an access module so it is always a receiver
        let _ = self
            .transport
            .setsockopt(sock, SrtSockOpt::Sender, SrtSockOptValue::Int(0));

        // Set latency
        self.set_socket_option(
            SRT_PARAM_LATENCY,
            sock,
            SrtSockOpt::Latency,
            SrtSockOptValue::Int(latency),
        );

        // Set passphrase
        if let Some(ref pass) = passphrase {
            if !pass.is_empty() {
                let key_len = self.config.key_length;
                self.set_socket_option(
                    SRT_PARAM_KEY_LENGTH,
                    sock,
                    SrtSockOpt::PbKeyLen,
                    SrtSockOptValue::Int(key_len),
                );
                self.set_socket_option(
                    SRT_PARAM_PASSPHRASE,
                    sock,
                    SrtSockOpt::Passphrase,
                    SrtSockOptValue::Str(pass.clone()),
                );
            }
        }

        // Set stream id
        if let Some(ref sid) = streamid {
            if !sid.is_empty() {
                self.set_socket_option(
                    SRT_PARAM_STREAMID,
                    sock,
                    SrtSockOpt::StreamId,
                    SrtSockOptValue::Str(sid.clone()),
                );
            }
        }

        self.logs.push(format!(
            "SRT mode={} host='{}' port={}",
            params.mode.as_i32(),
            self.sys.host,
            self.sys.port
        ));

        match params.mode {
            SrtMode::Caller => {
                self.logs.push(format!(
                    "Schedule SRT connect (dest address: {}, port: {}).",
                    self.sys.host, self.sys.port
                ));
                if let Some(ref addr) = resolved_caller {
                    if let Err(err) = self.transport.connect(sock, addr) {
                        self.logs.push(format!(
                            "Failed to connect to server (reason: {err})"
                        ));
                        failed = true;
                    } else if let Err(err) = self.transport.epoll_add_usock(
                        self.sys.poll_id,
                        sock,
                        SRT_EPOLL_ERR | SRT_EPOLL_IN,
                    ) {
                        self.logs.push(format!("epoll add failed: {err}"));
                        failed = true;
                    }
                } else {
                    failed = true;
                }
            }
            SrtMode::Listener => {
                self.logs.push("Binding for SRT listener.".to_string());
                let node = if self.sys.host.is_empty() {
                    None
                } else {
                    Some(self.sys.host.as_str())
                };
                match self.transport.resolve_addr(node, self.sys.port, true) {
                    Err(err) => {
                        self.logs
                            .push(format!("Cannot resolve local address (reason: {err})"));
                        failed = true;
                    }
                    Ok(res_local) => {
                        if res_local.is_ipv6 {
                            let _ = self.transport.setsockopt(
                                sock,
                                SrtSockOpt::Ipv6Only,
                                SrtSockOptValue::Int(0),
                            );
                        }
                        let _ = self.transport.setsockopt(
                            sock,
                            SrtSockOpt::ReuseAddr,
                            SrtSockOptValue::Int(1),
                        );

                        if let Err(err) = self.transport.bind(sock, &res_local) {
                            self.logs
                                .push(format!("Failed to bind socket (reason: {err})"));
                            failed = true;
                        } else if let Err(err) = self.transport.listen(sock, 1) {
                            self.logs
                                .push(format!("Failed to listen on socket (reason: {err})"));
                            failed = true;
                        } else if let Err(err) = self.transport.epoll_add_usock(
                            self.sys.poll_id,
                            sock,
                            SRT_EPOLL_ERR | SRT_EPOLL_IN,
                        ) {
                            self.logs.push(format!("epoll add failed: {err}"));
                            failed = true;
                        } else {
                            // Try to accept a caller (non-blocking).
                            match self.transport.accept(sock) {
                                Err(serr) => {
                                    if serr != SrtErrno::AsyncRcv
                                        && serr != SrtErrno::AsyncSnd
                                        && serr != SrtErrno::Timeout
                                    {
                                        self.logs.push(format!(
                                            "srt_accept() temporary error: {}",
                                            serr.description()
                                        ));
                                    }
                                }
                                Ok(accepted) => {
                                    self.transport
                                        .epoll_remove_usock(self.sys.poll_id, sock);
                                    self.transport.close(sock);
                                    self.sys.sock = accepted;
                                    self.sync_interrupt_state();
                                    let _ = self.transport.epoll_add_usock(
                                        self.sys.poll_id,
                                        accepted,
                                        SRT_EPOLL_ERR | SRT_EPOLL_IN,
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }

        if failed {
            if self.sys.sock != SRT_INVALID_SOCK {
                self.transport
                    .epoll_remove_usock(self.sys.poll_id, self.sys.sock);
                self.transport.close(self.sys.sock);
                self.sys.sock = SRT_INVALID_SOCK;
                self.sync_interrupt_state();
            }
            return false;
        }

        // Reset the number of chunks to allocate as the bitrate of the stream may have changed.
        self.sys.chunks = SRT_MIN_CHUNKS_TRYREAD;
        true
    }

    /// Reads the next SRT block (`BlockSRT` in `modules/access/srt.c`).
    ///
    /// SRT does not have an EOF concept for live streams, so `eof` is left
    /// untouched (matching `VLC_UNUSED(eof)` in C). Returns `Ok(None)` when
    /// interrupted, killed, or when no data was available on this poll turn.
    pub fn block_srt(&mut self, _eof: &mut bool) -> VlcResult<Option<VlcFrame>> {
        if self.transport.is_killed() {
            return Ok(None);
        }

        if self.sys.chunks == 0 {
            self.sys.chunks = SRT_MIN_CHUNKS_TRYREAD;
        }

        let chunk_size = SRT_LIVE_MAX_PLSIZE;
        let bufsize = chunk_size * self.sys.chunks;
        let mut buffer = Vec::with_capacity(bufsize);

        let poll_timeout = self.config.poll_timeout_ms;

        while let Ok(ready) = self.transport.epoll_wait(self.sys.poll_id, poll_timeout) {
            if ready.is_empty() || ready[0] != self.sys.sock {
                if self.sys.sock != SRT_INVALID_SOCK {
                    self.transport.close(self.sys.sock);
                    self.sys.sock = SRT_INVALID_SOCK;
                    self.sync_interrupt_state();
                }
            }

            match self.transport.getsockstate(self.sys.sock) {
                SrtSockStatus::Listening => {
                    match self.transport.accept(self.sys.sock) {
                        Err(_) => {
                            // No pending connection yet: keep waiting.
                            continue;
                        }
                        Ok(accepted) => {
                            self.transport
                                .epoll_remove_usock(self.sys.poll_id, self.sys.sock);
                            self.transport.close(self.sys.sock);
                            self.sys.sock = accepted;
                            self.sync_interrupt_state();
                            let _ = self.transport.epoll_add_usock(
                                self.sys.poll_id,
                                self.sys.sock,
                                SRT_EPOLL_ERR | SRT_EPOLL_IN,
                            );
                            continue;
                        }
                    }
                }
                SrtSockStatus::Connected => {
                    // Good to go
                }
                SrtSockStatus::Broken | SrtSockStatus::NonExist | SrtSockStatus::Closed => {
                    if !self.schedule_reconnect() {
                        self.logs.push("Failed to schedule connect".to_string());
                    }
                    continue;
                }
                _ => {
                    // Not ready
                    continue;
                }
            }

            // Try to get as much data as possible out of libsrt; if data remains,
            // increase the chunk count on the next iteration up to SRT_MAX_CHUNKS_TRYREAD.
            buffer.clear();
            while bufsize.saturating_sub(buffer.len()) >= chunk_size {
                let avail = bufsize - buffer.len();
                match self.transport.recvmsg(self.sys.sock, avail) {
                    Ok(chunk) if !chunk.is_empty() => {
                        buffer.extend_from_slice(&chunk);
                    }
                    _ => break,
                }
            }

            let rem = bufsize.saturating_sub(buffer.len());
            if rem < chunk_size && self.sys.chunks < SRT_MAX_CHUNKS_TRYREAD {
                self.sys.chunks += 1;
            }

            break;
        }

        // Re-add the socket to the poll if we were interrupted during wait
        let was_interrupted = if let Ok(mut guard) = self.sys.interrupt_state.lock() {
            let interrupted = guard.interrupted;
            guard.interrupted = false;
            interrupted
        } else {
            false
        };

        if was_interrupted && self.sys.poll_id >= 0 && self.sys.sock != SRT_INVALID_SOCK {
            let _ = self.transport.epoll_add_usock(
                self.sys.poll_id,
                self.sys.sock,
                SRT_EPOLL_ERR | SRT_EPOLL_IN,
            );
        }

        if buffer.is_empty() {
            Ok(None)
        } else {
            Ok(Some(VlcFrame::new(buffer)))
        }
    }

    fn set_socket_option(
        &mut self,
        srt_param: &str,
        sock: SrtSocketId,
        opt: SrtSockOpt,
        val: SrtSockOptValue,
    ) {
        if let Err(err) = self.transport.setsockopt(sock, opt, val) {
            self.logs.push(format!(
                "Failed to set socket option {srt_param} (reason: {err})"
            ));
        }
    }

    fn sync_interrupt_state(&self) {
        if let Ok(mut guard) = self.sys.interrupt_state.lock() {
            guard.poll_id = self.sys.poll_id;
            guard.sock = self.sys.sock;
        }
    }
}

impl<T: SrtTransport> Drop for SrtAccessStream<T> {
    fn drop(&mut self) {
        self.close();
    }
}

/// Standalone interrupt helper (`srt_wait_interrupted` in `modules/access/srt.c`).
pub fn srt_wait_interrupted<T: SrtTransport>(
    interrupt_state: &Arc<Mutex<SrtInterruptState>>,
    transport: &mut T,
    logs: &mut Vec<String>,
) {
    if let Ok(mut guard) = interrupt_state.lock() {
        if guard.poll_id >= 0 && guard.sock != SRT_INVALID_SOCK {
            guard.interrupted = true;
            logs.push("Waking up srt_epoll_wait".to_string());
            transport.epoll_remove_usock(guard.poll_id, guard.sock);
        }
    }
}

/// Parses `scheme://host:port?query` into host, port, and query components
/// (matching the `vlc_UrlParse` usage in `Open()`).
pub fn parse_srt_url_endpoint(url: &str) -> VlcResult<SrtParsedUrl> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err(VlcError::InvalidArg("empty SRT URL".to_string()));
    }

    let (scheme, rest) = match trimmed.split_once("://") {
        Some((s, r)) if !s.is_empty() => (s.to_string(), r),
        _ => return Err(VlcError::InvalidArg(format!("missing scheme in URL: {url}"))),
    };

    let (authority_and_path, query) = match rest.split_once('?') {
        Some((before, q)) => (before, Some(q.to_string())),
        None => (rest, None),
    };

    let authority = authority_and_path.split('/').next().unwrap_or("");
    let authority_no_user = authority.rsplit('@').next().unwrap_or(authority);

    let (host, port) = if let Some(after_open) = authority_no_user.strip_prefix('[') {
        let (ipv6_host, tail) = after_open.split_once(']').ok_or_else(|| {
            VlcError::InvalidArg(format!("unterminated IPv6 host in URL: {url}"))
        })?;
        let port = if let Some(port_str) = tail.strip_prefix(':') {
            if port_str.is_empty() {
                0
            } else {
                port_str.parse::<u16>().map_err(|_| {
                    VlcError::InvalidArg(format!("invalid port '{port_str}' in URL: {url}"))
                })?
            }
        } else if tail.is_empty() {
            0
        } else {
            return Err(VlcError::InvalidArg(format!("unexpected authority tail in URL: {url}")));
        };
        (ipv6_host.to_string(), port)
    } else if let Some((h, p)) = authority_no_user.rsplit_once(':') {
        let port = if p.is_empty() {
            0
        } else {
            p.parse::<u16>().map_err(|_| {
                VlcError::InvalidArg(format!("invalid port '{p}' in URL: {url}"))
            })?
        };
        (h.to_string(), port)
    } else {
        (authority_no_user.to_string(), 0)
    };

    Ok(SrtParsedUrl {
        scheme,
        host,
        port,
        query,
    })
}

/// Parses SRT query string parameters from a URL (`srt_parse_url` in `srt_common.c`).
///
/// Returns `None` when the URL is empty or has no valid `key=val` pairs.
pub fn srt_parse_url(url: &str) -> Option<SrtParams> {
    if url.is_empty() {
        return None;
    }

    let (_, query) = url.split_once('?')?;
    if query.is_empty() {
        return None;
    }

    let mut params = SrtParams {
        latency: -1,
        passphrase: None,
        key_length: -1,
        payload_size: -1,
        bandwidth_overhead_limit: -1,
        streamid: None,
        mode: SrtMode::Caller,
    };

    let mut parsed_count = 0usize;
    for pair in query.split('&').filter(|s| !s.is_empty()).take(32) {
        let Some((key, val)) = pair.split_once('=') else {
            continue;
        };
        if key.is_empty() || val.is_empty() {
            continue;
        }
        parsed_count += 1;

        match key {
            SRT_PARAM_LATENCY => {
                if let Ok(v) = val.parse::<i32>() {
                    if v >= 0 {
                        params.latency = v;
                    }
                }
            }
            SRT_PARAM_PASSPHRASE => {
                params.passphrase = Some(val.to_string());
            }
            SRT_PARAM_STREAMID => {
                params.streamid = Some(val.to_string());
            }
            SRT_PARAM_PAYLOAD_SIZE => {
                if let Ok(v) = val.parse::<i32>() {
                    if v >= 0 {
                        params.payload_size = v;
                    }
                }
            }
            SRT_PARAM_KEY_LENGTH => {
                if let Ok(v) = val.parse::<i32>() {
                    if SRT_KEY_LENGTHS.contains(&v) {
                        params.key_length = v;
                    }
                }
            }
            SRT_PARAM_BANDWIDTH_OVERHEAD_LIMIT => {
                if let Ok(v) = val.parse::<i32>() {
                    if v >= 0 {
                        params.bandwidth_overhead_limit = v;
                    }
                }
            }
            SRT_PARAM_MODE => {
                if val == SRT_MODE_LISTENER_TEXT {
                    params.mode = SrtMode::Listener;
                } else {
                    params.mode = SrtMode::Caller;
                }
            }
            _ => {}
        }
    }

    if parsed_count > 0 {
        Some(params)
    } else {
        None
    }
}

/// Pure-Rust in-memory mock transport for deterministic unit testing and simulation.
#[derive(Debug, Default)]
pub struct InMemorySrtTransport {
    pub started: bool,
    pub killed: Arc<AtomicBool>,
    pub next_poll_id: SrtPollId,
    pub next_sock_id: SrtSocketId,
    pub polls: HashMap<SrtPollId, HashSet<SrtSocketId>>,
    pub socket_states: HashMap<SrtSocketId, SrtSockStatus>,
    pub socket_opts: HashMap<SrtSocketId, Vec<(SrtSockOpt, SrtSockOptValue)>>,
    pub rx_queues: HashMap<SrtSocketId, VecDeque<Vec<u8>>>,
    pub pending_accepts: HashMap<SrtSocketId, VecDeque<SrtSocketId>>,
    pub connect_target_ipv6: bool,
    pub fail_next_connect: bool,
    pub fail_next_bind: bool,
    pub last_err: SrtErrno,
    pub epoll_wait_calls: usize,
}

impl InMemorySrtTransport {
    pub fn new() -> Self {
        Self {
            next_poll_id: 1,
            next_sock_id: 10,
            last_err: SrtErrno::Success,
            ..Self::default()
        }
    }

    pub fn push_rx(&mut self, sock: SrtSocketId, data: Vec<u8>) {
        self.rx_queues.entry(sock).or_default().push_back(data);
    }

    pub fn queue_accepted_socket(&mut self, listener: SrtSocketId) -> SrtSocketId {
        let accepted = self.next_sock_id;
        self.next_sock_id += 1;
        self.socket_states.insert(accepted, SrtSockStatus::Connected);
        self.pending_accepts
            .entry(listener)
            .or_default()
            .push_back(accepted);
        accepted
    }
}

impl SrtTransport for InMemorySrtTransport {
    fn startup(&mut self) -> VlcResult<()> {
        self.started = true;
        Ok(())
    }

    fn cleanup(&mut self) {
        self.started = false;
    }

    fn resolve_addr(
        &self,
        host: Option<&str>,
        port: u16,
        passive: bool,
    ) -> VlcResult<SrtResolvedAddr> {
        let resolved_host = host.unwrap_or("0.0.0.0").to_string();
        let is_ipv6 = self.connect_target_ipv6 || resolved_host.contains(':');
        Ok(SrtResolvedAddr {
            host: resolved_host,
            port,
            is_ipv6,
            passive,
        })
    }

    fn epoll_create(&mut self) -> VlcResult<SrtPollId> {
        let id = self.next_poll_id;
        self.next_poll_id += 1;
        self.polls.insert(id, HashSet::new());
        Ok(id)
    }

    fn epoll_release(&mut self, poll_id: SrtPollId) {
        self.polls.remove(&poll_id);
    }

    fn epoll_add_usock(
        &mut self,
        poll_id: SrtPollId,
        sock: SrtSocketId,
        _events: u32,
    ) -> VlcResult<()> {
        let set = self
            .polls
            .get_mut(&poll_id)
            .ok_or_else(|| VlcError::NotFound(format!("poll_id {poll_id}")))?;
        set.insert(sock);
        Ok(())
    }

    fn epoll_remove_usock(&mut self, poll_id: SrtPollId, sock: SrtSocketId) {
        if let Some(set) = self.polls.get_mut(&poll_id) {
            set.remove(&sock);
        }
    }

    fn epoll_wait(
        &mut self,
        poll_id: SrtPollId,
        _timeout_ms: i32,
    ) -> Result<Vec<SrtSocketId>, SrtErrno> {
        self.epoll_wait_calls += 1;
        let Some(set) = self.polls.get(&poll_id) else {
            self.last_err = SrtErrno::InvalidSock;
            return Err(SrtErrno::InvalidSock);
        };
        if set.is_empty() {
            self.last_err = SrtErrno::Timeout;
            return Err(SrtErrno::Timeout);
        }
        let mut ready: Vec<SrtSocketId> = set.iter().copied().collect();
        ready.sort_unstable();
        Ok(ready)
    }

    fn create_socket(&mut self) -> VlcResult<SrtSocketId> {
        let sock = self.next_sock_id;
        self.next_sock_id += 1;
        self.socket_states.insert(sock, SrtSockStatus::Opened);
        Ok(sock)
    }

    fn close(&mut self, sock: SrtSocketId) {
        self.socket_states.insert(sock, SrtSockStatus::Closed);
        self.rx_queues.remove(&sock);
    }

    fn setsockopt(
        &mut self,
        sock: SrtSocketId,
        opt: SrtSockOpt,
        val: SrtSockOptValue,
    ) -> VlcResult<()> {
        if !self.socket_states.contains_key(&sock) {
            return Err(VlcError::InvalidArg(format!("unknown socket {sock}")));
        }
        self.socket_opts.entry(sock).or_default().push((opt, val));
        Ok(())
    }

    fn connect(&mut self, sock: SrtSocketId, _addr: &SrtResolvedAddr) -> VlcResult<()> {
        if self.fail_next_connect {
            self.fail_next_connect = false;
            self.last_err = SrtErrno::ConnLost;
            return Err(VlcError::Io("connect failed".to_string()));
        }
        self.socket_states.insert(sock, SrtSockStatus::Connected);
        Ok(())
    }

    fn bind(&mut self, sock: SrtSocketId, _addr: &SrtResolvedAddr) -> VlcResult<()> {
        if self.fail_next_bind {
            self.fail_next_bind = false;
            self.last_err = SrtErrno::InvalidSock;
            return Err(VlcError::Io("bind failed".to_string()));
        }
        self.socket_states.insert(sock, SrtSockStatus::Opened);
        Ok(())
    }

    fn listen(&mut self, sock: SrtSocketId, _backlog: i32) -> VlcResult<()> {
        self.socket_states.insert(sock, SrtSockStatus::Listening);
        Ok(())
    }

    fn accept(&mut self, sock: SrtSocketId) -> Result<SrtSocketId, SrtErrno> {
        if let Some(q) = self.pending_accepts.get_mut(&sock) {
            if let Some(accepted) = q.pop_front() {
                return Ok(accepted);
            }
        }
        self.last_err = SrtErrno::AsyncRcv;
        Err(SrtErrno::AsyncRcv)
    }

    fn getsockstate(&self, sock: SrtSocketId) -> SrtSockStatus {
        self.socket_states
            .get(&sock)
            .copied()
            .unwrap_or(SrtSockStatus::NonExist)
    }

    fn recvmsg(&mut self, sock: SrtSocketId, max_len: usize) -> Result<Vec<u8>, SrtErrno> {
        let Some(q) = self.rx_queues.get_mut(&sock) else {
            self.last_err = SrtErrno::AsyncRcv;
            return Err(SrtErrno::AsyncRcv);
        };
        let Some(mut front) = q.pop_front() else {
            self.last_err = SrtErrno::AsyncRcv;
            return Err(SrtErrno::AsyncRcv);
        };
        if front.len() > max_len {
            let tail = front.split_off(max_len);
            q.push_front(tail);
        }
        Ok(front)
    }

    fn last_error(&self) -> SrtErrno {
        self.last_err
    }

    fn is_killed(&self) -> bool {
        self.killed.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_parsing_extracts_endpoint_and_query_params() {
        let parsed = parse_srt_url_endpoint(
            "srt://[::1]:4200?latency=250&passphrase=secretkey123&key-length=24&mode=listener&streamid=live/cam1",
        )
        .expect("valid IPv6 SRT URL");
        assert_eq!(parsed.scheme, "srt");
        assert_eq!(parsed.host, "::1");
        assert_eq!(parsed.port, 4200);

        let params = srt_parse_url(
            "srt://[::1]:4200?latency=250&passphrase=secretkey123&key-length=24&mode=listener&streamid=live/cam1",
        )
        .expect("query params present");
        assert_eq!(params.latency, 250);
        assert_eq!(params.passphrase.as_deref(), Some("secretkey123"));
        assert_eq!(params.key_length, 24);
        assert_eq!(params.mode, SrtMode::Listener);
        assert_eq!(params.streamid.as_deref(), Some("live/cam1"));

        let default_port_url = parse_srt_url_endpoint("srt://stream.example.com").unwrap();
        assert_eq!(default_port_url.port, 0);
        assert!(srt_parse_url("srt://stream.example.com").is_none());
    }

    #[test]
    fn open_control_and_close_lifecycle() {
        let transport = InMemorySrtTransport::new();
        let config = SrtModuleConfig {
            network_caching_ms: 350,
            passphrase: "my-secret-passphrase".to_string(),
            key_length: 32,
            streamid: "ingest-1".to_string(),
            ..SrtModuleConfig::default()
        };

        let mut stream =
            SrtAccessStream::open("srt://127.0.0.1", config, transport).expect("open succeeds");
        assert!(stream.is_open());
        assert_eq!(stream.sys.port, SRT_DEFAULT_PORT);
        assert_eq!(stream.sys.chunks, SRT_MIN_CHUNKS_TRYREAD);
        assert_ne!(stream.sys.sock, SRT_INVALID_SOCK);

        assert_eq!(
            stream.control(StreamControlQuery::CanSeek).unwrap(),
            StreamControlResponse::Bool(false)
        );
        assert_eq!(
            stream.control(StreamControlQuery::CanPause).unwrap(),
            StreamControlResponse::Bool(false)
        );
        assert_eq!(
            stream.control(StreamControlQuery::GetPtsDelay).unwrap(),
            StreamControlResponse::PtsDelay(vlc_tick_from_ms(350))
        );
        assert!(stream.control(StreamControlQuery::Other(999)).is_err());

        let opts = stream
            .transport
            .socket_opts
            .get(&stream.sys.sock)
            .expect("socket options recorded");
        assert!(opts.contains(&(SrtSockOpt::TsbpdMode, SrtSockOptValue::Int(1))));
        assert!(opts.contains(&(SrtSockOpt::Sender, SrtSockOptValue::Int(0))));
        assert!(opts.contains(&(SrtSockOpt::PbKeyLen, SrtSockOptValue::Int(32))));

        stream.close();
        assert!(!stream.is_open());
        assert!(!stream.transport.started);
        assert_eq!(stream.sys.sock, SRT_INVALID_SOCK);
    }

    #[test]
    fn block_srt_reads_and_adapts_chunk_count() {
        let transport = InMemorySrtTransport::new();
        let mut stream =
            SrtAccessStream::open("srt://127.0.0.1:9001", SrtModuleConfig::default(), transport)
                .expect("open succeeds");

        let sock = stream.sys.sock;
        // Push enough chunks to saturate 10 * SRT_LIVE_MAX_PLSIZE so chunks increments to 11.
        for i in 0..SRT_MIN_CHUNKS_TRYREAD {
            stream
                .transport
                .push_rx(sock, vec![(i as u8) + 1; SRT_LIVE_MAX_PLSIZE]);
        }

        let mut eof = false;
        let frame = stream
            .block_srt(&mut eof)
            .expect("block_srt ok")
            .expect("frame returned");
        assert!(!eof);
        assert_eq!(frame.data.len(), SRT_MIN_CHUNKS_TRYREAD * SRT_LIVE_MAX_PLSIZE);
        assert_eq!(stream.sys.chunks, SRT_MIN_CHUNKS_TRYREAD + 1);

        // Killed flag immediately returns None without polling.
        stream.transport.killed.store(true, Ordering::Relaxed);
        let before_calls = stream.transport.epoll_wait_calls;
        assert!(stream.block_srt(&mut eof).unwrap().is_none());
        assert_eq!(stream.transport.epoll_wait_calls, before_calls);
    }

    #[test]
    fn listener_accept_swap_and_interrupt_recovery() {
        let mut transport = InMemorySrtTransport::new();
        transport.connect_target_ipv6 = true;
        let mut stream = SrtAccessStream::open(
            "srt://[::]:9100?mode=listener",
            SrtModuleConfig::default(),
            transport,
        )
        .expect("listener opens");

        let listener_sock = stream.sys.sock;
        assert_eq!(
            stream.transport.getsockstate(listener_sock),
            SrtSockStatus::Listening
        );

        // Queue an incoming connection, then call block_srt to accept and read from it.
        let accepted_sock = stream.transport.queue_accepted_socket(listener_sock);
        stream
            .transport
            .push_rx(accepted_sock, b"hello-srt".to_vec());

        let mut eof = false;
        let frame = stream
            .block_srt(&mut eof)
            .expect("block_srt ok")
            .expect("accepted socket delivered data");
        assert_eq!(frame.data, b"hello-srt");
        assert_eq!(stream.sys.sock, accepted_sock);
        assert_eq!(
            stream.transport.getsockstate(listener_sock),
            SrtSockStatus::Closed
        );

        // Trigger interrupt: removes socket from epoll; block_srt exits cleanly and re-adds it.
        stream.wait_interrupted();
        assert!(
            stream.sys.interrupt_state.lock().unwrap().interrupted,
            "interrupted flag set"
        );
        assert!(stream.block_srt(&mut eof).unwrap().is_none());
        assert!(
            !stream.sys.interrupt_state.lock().unwrap().interrupted,
            "interrupted flag cleared after recovery"
        );
        assert!(stream
            .transport
            .polls
            .get(&stream.sys.poll_id)
            .unwrap()
            .contains(&accepted_sock));
    }
}
