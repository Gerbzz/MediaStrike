//! Pure-Rust port of `videolan/vlc` `modules/access_output/srt.c`
//! (SRT - Secure Reliable Transport - `sout access` output module).
//!
//! Upstream provenance:
//! - Source: `modules/access_output/srt.c` (with shared declarations from
//!   `modules/access/srt_common.h` and `modules/access/srt_common.c`)
//! - Copyright (C) 2017-2018, Collabora Ltd.
//! - Copyright (C) 2018, Haivision Systems Inc.
//! - Authors: Justin Kim <justin.kim@collabora.com>,
//!   Roman Diouskine <rdiouskine@haivision.com>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Upstream module short name (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "SRT";
/// Upstream module description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "SRT stream output";
/// Upstream subcategory identifier (`set_subcategory(SUBCAT_SOUT_ACO)`).
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_SOUT_ACO";
/// Upstream capability string (`set_capability`).
pub const MODULE_CAPABILITY: &str = "sout access";
/// Upstream capability score (`set_capability`).
pub const MODULE_SCORE: i32 = 0;
/// Upstream module shortcut (`add_shortcut("srt")`).
pub const MODULE_SHORTCUT: &str = "srt";

/// Static descriptor mirroring the `vlc_module_begin() ... vlc_module_end()` block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
}

/// Module descriptor constant for `access_output/srt`.
pub const MODULE_DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
    shortname: MODULE_SHORTNAME,
    description: MODULE_DESCRIPTION,
    subcategory: MODULE_SUBCATEGORY,
    capability: MODULE_CAPABILITY,
    score: MODULE_SCORE,
    shortcut: MODULE_SHORTCUT,
};

// SRT parameter names (from `srt_common.h`).
pub const SRT_PARAM_LATENCY: &str = "latency";
pub const SRT_PARAM_PASSPHRASE: &str = "passphrase";
pub const SRT_PARAM_PAYLOAD_SIZE: &str = "payload-size";
pub const SRT_PARAM_BANDWIDTH_OVERHEAD_LIMIT: &str = "bandwidth-overhead-limit";
pub const SRT_PARAM_CHUNK_SIZE: &str = "chunk-size";
pub const SRT_PARAM_POLL_TIMEOUT: &str = "poll-timeout";
pub const SRT_PARAM_KEY_LENGTH: &str = "key-length";
pub const SRT_PARAM_STREAMID: &str = "streamid";
pub const SRT_PARAM_MODE: &str = "mode";

// SRT mode strings (from `srt_common.h`).
pub const SRT_MODE_CALLER_TEXT: &str = "caller";
pub const SRT_MODE_LISTENER_TEXT: &str = "listener";

// libsrt constants referenced by `srt_common.h` and `srt.c`.
/// Default live payload size in bytes (`SRT_LIVE_DEF_PLSIZE`, 7 * 188-byte TS packets).
pub const SRT_LIVE_DEF_PLSIZE: i32 = 1316;
/// Maximum live payload size in bytes (`SRT_LIVE_MAX_PLSIZE`).
pub const SRT_LIVE_MAX_PLSIZE: usize = 1456;
/// Default live latency in milliseconds (`SRT_LIVE_DEF_LATENCY_MS`).
pub const SRT_LIVE_DEF_LATENCY_MS: i32 = 120;

pub const SRT_DEFAULT_BANDWIDTH_OVERHEAD_LIMIT: i32 = 25;
pub const SRT_DEFAULT_CHUNK_SIZE: i32 = SRT_LIVE_DEF_PLSIZE;
pub const SRT_DEFAULT_PORT: u16 = 9000;
pub const SRT_DEFAULT_POLL_TIMEOUT: i32 = -1;
pub const SRT_DEFAULT_LATENCY: i32 = SRT_LIVE_DEF_LATENCY_MS;
pub const SRT_DEFAULT_PAYLOAD_SIZE: i32 = SRT_LIVE_DEF_PLSIZE;
pub const SRT_DEFAULT_KEY_LENGTH: i32 = 16;

pub const SRT_KEY_LENGTH_TEXT: &str = "Crypto key length in bytes";
pub const SRT_KEY_LENGTHS: [i32; 3] = [16, 24, 32];
pub const SRT_KEY_LENGTH_NAMES: [&str; 3] = ["16 bytes", "24 bytes", "32 bytes"];

/// Socket handle identifier (`SRTSOCKET`).
pub type SrtSocketId = i32;
/// Invalid socket sentinel (`SRT_INVALID_SOCK`).
pub const SRT_INVALID_SOCK: SrtSocketId = -1;
/// Generic SRT error return value (`SRT_ERROR`).
pub const SRT_ERROR: i32 = -1;

/// Epoll event flag for write readiness (`SRT_EPOLL_OUT`).
pub const SRT_EPOLL_OUT: u32 = 0x4;
/// Epoll event flag for error conditions (`SRT_EPOLL_ERR`).
pub const SRT_EPOLL_ERR: u32 = 0x8;

/// SRT connection mode (`srt_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SrtMode {
    #[default]
    Caller,
    Listener,
}

/// SRT socket lifecycle state (`SRT_SOCKSTATUS`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SrtSockStatus {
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

/// Typed SRT socket options (`SRT_SOCKOPT`) configured in `srt_schedule_reconnect`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SrtSockOpt {
    SndSyn(bool),
    RcvSyn(bool),
    TsbpdMode(i32),
    Sender(i32),
    Latency(i32),
    PbKeyLen(i32),
    Passphrase(String),
    StreamId(String),
    PayloadSize(i32),
    OheadBw(i32),
}

/// Parsed URL query parameters (`srt_params_t`).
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
            key_length: -1,
            payload_size: -1,
            bandwidth_overhead_limit: -1,
            streamid: None,
            mode: SrtMode::Caller,
        }
    }
}

/// Module configuration options inherited via `var_InheritInteger` / `var_InheritString`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SrtAccessConfig {
    pub poll_timeout: i32,
    pub latency: i32,
    pub passphrase: String,
    pub payload_size: i32,
    pub bandwidth_overhead_limit: i32,
    pub key_length: i32,
    pub streamid: String,
}

impl Default for SrtAccessConfig {
    fn default() -> Self {
        Self {
            poll_timeout: SRT_DEFAULT_POLL_TIMEOUT,
            latency: SRT_DEFAULT_LATENCY,
            passphrase: String::new(),
            payload_size: SRT_DEFAULT_PAYLOAD_SIZE,
            bandwidth_overhead_limit: SRT_DEFAULT_BANDWIDTH_OVERHEAD_LIMIT,
            key_length: SRT_DEFAULT_KEY_LENGTH,
            streamid: String::new(),
        }
    }
}

impl SrtAccessConfig {
    /// Populates configuration values from a VLC variable map (`var_Inherit*`).
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let mut cfg = Self::default();
        if let Some(v) = inherit_int(vars, SRT_PARAM_POLL_TIMEOUT) {
            cfg.poll_timeout = v;
        }
        if let Some(v) = inherit_int(vars, SRT_PARAM_LATENCY) {
            cfg.latency = v;
        }
        if let Some(v) = inherit_str(vars, SRT_PARAM_PASSPHRASE) {
            cfg.passphrase = v;
        }
        if let Some(v) = inherit_int(vars, SRT_PARAM_PAYLOAD_SIZE) {
            cfg.payload_size = v;
        }
        if let Some(v) = inherit_int(vars, SRT_PARAM_BANDWIDTH_OVERHEAD_LIMIT) {
            cfg.bandwidth_overhead_limit = v;
        }
        if let Some(v) = inherit_int(vars, SRT_PARAM_KEY_LENGTH) {
            cfg.key_length = v;
        }
        if let Some(v) = inherit_str(vars, SRT_PARAM_STREAMID) {
            cfg.streamid = v;
        }
        cfg
    }
}

fn inherit_int(vars: &HashMap<String, VlcValue>, key: &str) -> Option<i32> {
    match vars.get(key)? {
        VlcValue::Int(i) => i32::try_from(*i).ok(),
        VlcValue::Bool(b) => Some(i32::from(*b)),
        VlcValue::String(s) => Some(c_atoi(s)),
        _ => None,
    }
}

fn inherit_str(vars: &HashMap<String, VlcValue>, key: &str) -> Option<String> {
    match vars.get(key)? {
        VlcValue::String(s) => Some(s.clone()),
        _ => None,
    }
}

/// Access output control queries (`enum access_out_query_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AccessOutQuery {
    ControlsPace,
    Unsupported(i32),
}

/// Typed reply returned by [`SrtAccessOut::control`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AccessOutControlValue {
    Bool(bool),
}

/// Resolved network destination (`vlc_getaddrinfo` result).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ResolvedEndpoint {
    pub host: String,
    pub port: u16,
}

/// Pure-Rust port of C `atoi` used for port and query parameter parsing.
pub fn c_atoi(input: &str) -> i32 {
    let bytes = input.as_bytes();
    let mut idx = 0usize;
    while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
        idx += 1;
    }
    if idx >= bytes.len() {
        return 0;
    }
    let mut sign: i64 = 1;
    if bytes[idx] == b'-' {
        sign = -1;
        idx += 1;
    } else if bytes[idx] == b'+' {
        idx += 1;
    }
    let mut acc: i64 = 0;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        acc = acc.saturating_mul(10).saturating_add((bytes[idx] - b'0') as i64);
        idx += 1;
    }
    (sign.saturating_mul(acc)).clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// Parses destination host and port from `p_access->psz_path`, matching `srt_schedule_reconnect`.
pub fn parse_destination(path: &str) -> VlcResult<(String, u16)> {
    if path.is_empty() {
        return Err(VlcError::InvalidArg("empty SRT destination path".to_owned()));
    }

    let search_start = if path.starts_with('[') {
        path.find(']').unwrap_or(0)
    } else {
        0
    };

    if let Some(rel_colon) = path[search_start..].find(':') {
        let colon_idx = search_start + rel_colon;
        let host = path[..colon_idx].to_owned();
        let raw_port = c_atoi(&path[colon_idx + 1..]);
        let port = u16::try_from(raw_port).unwrap_or(SRT_DEFAULT_PORT);
        Ok((host, port))
    } else {
        Ok((path.to_owned(), SRT_DEFAULT_PORT))
    }
}

/// Parses SRT query parameters from a URL string (`srt_parse_url` in `srt_common.c`).
pub fn srt_parse_url(url: &str) -> Option<SrtParams> {
    if url.is_empty() {
        return None;
    }
    let query_start = url.find('?')?;
    let query = &url[query_start + 1..];
    if query.is_empty() {
        return None;
    }

    let mut params = SrtParams::default();
    let mut parsed_count = 0usize;

    for token in query.split('&') {
        if token.is_empty() {
            continue;
        }
        if parsed_count >= 32 {
            break;
        }
        let Some(eq_idx) = token.find('=') else {
            continue;
        };
        let key = &token[..eq_idx];
        let val = &token[eq_idx + 1..];
        if key.is_empty() || val.is_empty() {
            continue;
        }
        parsed_count += 1;

        match key {
            SRT_PARAM_LATENCY => {
                let temp = c_atoi(val);
                if temp >= 0 {
                    params.latency = temp;
                }
            }
            SRT_PARAM_PASSPHRASE => {
                params.passphrase = Some(val.to_owned());
            }
            SRT_PARAM_STREAMID => {
                params.streamid = Some(val.to_owned());
            }
            SRT_PARAM_PAYLOAD_SIZE => {
                let temp = c_atoi(val);
                if temp >= 0 {
                    params.payload_size = temp;
                }
            }
            SRT_PARAM_KEY_LENGTH => {
                let temp = c_atoi(val);
                if SRT_KEY_LENGTHS.contains(&temp) {
                    params.key_length = temp;
                }
            }
            SRT_PARAM_BANDWIDTH_OVERHEAD_LIMIT => {
                let temp = c_atoi(val);
                if temp >= 0 {
                    params.bandwidth_overhead_limit = temp;
                }
            }
            SRT_PARAM_MODE => {
                params.mode = if val == SRT_MODE_LISTENER_TEXT {
                    SrtMode::Listener
                } else {
                    SrtMode::Caller
                };
            }
            _ => {}
        }
    }

    if parsed_count > 0 { Some(params) } else { None }
}

/// Pure-Rust implementation of VLC's `block_bytestream_t` used by `srt.c`.
#[derive(Debug, Default, Clone)]
pub struct BlockBytestream {
    blocks: VecDeque<VlcFrame>,
    head_offset: usize,
    total_bytes: usize,
}

impl BlockBytestream {
    /// Initializes an empty bytestream (`block_BytestreamInit`).
    pub fn init() -> Self {
        Self::default()
    }

    /// Appends a frame to the bytestream (`block_BytestreamPush`).
    pub fn push(&mut self, frame: VlcFrame) {
        if frame.data.is_empty() {
            return;
        }
        self.total_bytes = self.total_bytes.saturating_add(frame.data.len());
        self.blocks.push_back(frame);
    }

    /// Returns the number of unread bytes (`block_BytestreamRemaining`).
    pub fn remaining(&self) -> usize {
        self.total_bytes
    }

    /// Reads `len` contiguous bytes from the front (`block_GetBytes`).
    pub fn get_bytes(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        if len > self.total_bytes {
            return Err(VlcError::Generic(format!(
                "insufficient bytes in bytestream: requested {len}, remaining {}",
                self.total_bytes
            )));
        }
        let mut out = Vec::with_capacity(len);
        let mut needed = len;
        while needed > 0 {
            let Some(front) = self.blocks.front() else {
                return Err(VlcError::Generic("bytestream unexpectedly empty".to_owned()));
            };
            let avail = front.data.len().saturating_sub(self.head_offset);
            let take = avail.min(needed);
            out.extend_from_slice(&front.data[self.head_offset..self.head_offset + take]);
            self.head_offset += take;
            self.total_bytes -= take;
            needed -= take;
            if self.head_offset >= front.data.len() {
                self.blocks.pop_front();
                self.head_offset = 0;
            }
        }
        Ok(out)
    }

    /// Discards all queued blocks (`block_BytestreamEmpty`).
    pub fn empty(&mut self) {
        self.blocks.clear();
        self.head_offset = 0;
        self.total_bytes = 0;
    }

    /// Releases bytestream resources (`block_BytestreamRelease`).
    pub fn release(&mut self) {
        self.empty();
    }
}

/// Abstract transport interface for `libsrt` and `vlc_getaddrinfo` calls in `srt.c`.
pub trait SrtTransport: Send + Sync {
    fn startup(&self);
    fn cleanup(&self);
    fn resolve(&self, host: &str, port: u16) -> Result<ResolvedEndpoint, String>;
    fn epoll_create(&self) -> Result<i32, String>;
    fn epoll_release(&self, poll_id: i32);
    fn epoll_add_usock(&self, poll_id: i32, sock: SrtSocketId, events: u32) -> Result<(), String>;
    fn epoll_remove_usock(&self, poll_id: i32, sock: SrtSocketId) -> Result<(), String>;
    fn epoll_wait(&self, poll_id: i32, timeout_ms: i32) -> Result<Vec<SrtSocketId>, String>;
    fn create_socket(&self) -> Result<SrtSocketId, String>;
    fn close(&self, sock: SrtSocketId);
    fn set_sockopt(&self, sock: SrtSocketId, level: i32, opt: SrtSockOpt) -> Result<(), String>;
    fn connect(&self, sock: SrtSocketId, endpoint: &ResolvedEndpoint) -> Result<(), String>;
    fn get_sock_state(&self, sock: SrtSocketId) -> SrtSockStatus;
    fn sendmsg2(&self, sock: SrtSocketId, data: &[u8], flags: i32) -> Result<usize, String>;
    fn last_error_str(&self) -> String;
}

/// Internal state of [`LoopbackSrtTransport`] for deterministic in-memory operation and testing.
#[derive(Debug, Default)]
pub struct LoopbackSocketRecord {
    pub state: SrtSockStatus,
    pub options: Vec<SrtSockOpt>,
    pub endpoint: Option<ResolvedEndpoint>,
    pub sent_packets: Vec<Vec<u8>>,
}

impl Default for SrtSockStatus {
    fn default() -> Self {
        Self::Init
    }
}

#[derive(Debug)]
struct LoopbackInner {
    started: u32,
    next_poll_id: i32,
    next_sock_id: SrtSocketId,
    polls: HashMap<i32, HashMap<SrtSocketId, u32>>,
    sockets: HashMap<SrtSocketId, LoopbackSocketRecord>,
    last_error: String,
    fail_epoll_create: bool,
    fail_create_socket: bool,
    fail_resolve: bool,
    fail_connect: bool,
    fail_payload_size: bool,
    fail_send: bool,
    scripted_epoll_results: VecDeque<Result<Vec<SrtSocketId>, String>>,
}

impl Default for LoopbackInner {
    fn default() -> Self {
        Self {
            started: 0,
            next_poll_id: 1,
            next_sock_id: 100,
            polls: HashMap::new(),
            sockets: HashMap::new(),
            last_error: String::new(),
            fail_epoll_create: false,
            fail_create_socket: false,
            fail_resolve: false,
            fail_connect: false,
            fail_payload_size: false,
            fail_send: false,
            scripted_epoll_results: VecDeque::new(),
        }
    }
}

/// Deterministic in-memory [`SrtTransport`] recording socket options, connections, and payloads.
#[derive(Debug, Clone, Default)]
pub struct LoopbackSrtTransport {
    inner: Arc<Mutex<LoopbackInner>>,
}

impl LoopbackSrtTransport {
    pub fn new() -> Self {
        Self::default()
    }

    /// Configures scripted epoll failure/readiness outcomes for testing interrupts or timeouts.
    pub fn push_epoll_result(&self, result: Result<Vec<SrtSocketId>, String>) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.scripted_epoll_results.push_back(result);
        }
    }

    pub fn set_fail_epoll_create(&self, fail: bool) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.fail_epoll_create = fail;
        }
    }

    pub fn set_fail_create_socket(&self, fail: bool) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.fail_create_socket = fail;
        }
    }

    pub fn set_fail_resolve(&self, fail: bool) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.fail_resolve = fail;
        }
    }

    pub fn set_fail_connect(&self, fail: bool) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.fail_connect = fail;
        }
    }

    pub fn set_fail_payload_size(&self, fail: bool) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.fail_payload_size = fail;
        }
    }

    pub fn set_fail_send(&self, fail: bool) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.fail_send = fail;
        }
    }

    pub fn set_socket_state(&self, sock: SrtSocketId, state: SrtSockStatus) {
        if let Ok(mut inner) = self.inner.lock() {
            if let Some(rec) = inner.sockets.get_mut(&sock) {
                rec.state = state;
            }
        }
    }

    /// Returns all packets transmitted over `sock`.
    pub fn sent_packets(&self, sock: SrtSocketId) -> Vec<Vec<u8>> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.sockets.get(&sock).map(|r| r.sent_packets.clone()))
            .unwrap_or_default()
    }

    /// Returns the socket options applied to `sock`.
    pub fn socket_options(&self, sock: SrtSocketId) -> Vec<SrtSockOpt> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.sockets.get(&sock).map(|r| r.options.clone()))
            .unwrap_or_default()
    }

    /// Returns whether `sock` is currently registered in `poll_id`.
    pub fn is_in_poll(&self, poll_id: i32, sock: SrtSocketId) -> bool {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.polls.get(&poll_id).map(|m| m.contains_key(&sock)))
            .unwrap_or(false)
    }

    /// Returns the current active startup reference count (`srt_startup` minus `srt_cleanup`).
    pub fn startup_refcount(&self) -> u32 {
        self.inner.lock().map(|g| g.started).unwrap_or(0)
    }
}

impl SrtTransport for LoopbackSrtTransport {
    fn startup(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.started = inner.started.saturating_add(1);
        }
    }

    fn cleanup(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.started = inner.started.saturating_sub(1);
        }
    }

    fn resolve(&self, host: &str, port: u16) -> Result<ResolvedEndpoint, String> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "transport lock poisoned".to_owned())?;
        if inner.fail_resolve {
            inner.last_error = format!("Name or service not known: [{host}]:{port}");
            return Err(inner.last_error.clone());
        }
        Ok(ResolvedEndpoint {
            host: host.to_owned(),
            port,
        })
    }

    fn epoll_create(&self) -> Result<i32, String> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "transport lock poisoned".to_owned())?;
        if inner.fail_epoll_create {
            inner.last_error = "epoll create failed".to_owned();
            return Err(inner.last_error.clone());
        }
        let id = inner.next_poll_id;
        inner.next_poll_id += 1;
        inner.polls.insert(id, HashMap::new());
        Ok(id)
    }

    fn epoll_release(&self, poll_id: i32) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.polls.remove(&poll_id);
        }
    }

    fn epoll_add_usock(&self, poll_id: i32, sock: SrtSocketId, events: u32) -> Result<(), String> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "transport lock poisoned".to_owned())?;
        let Some(poll) = inner.polls.get_mut(&poll_id) else {
            inner.last_error = format!("invalid poll id {poll_id}");
            return Err(inner.last_error.clone());
        };
        poll.insert(sock, events);
        Ok(())
    }

    fn epoll_remove_usock(&self, poll_id: i32, sock: SrtSocketId) -> Result<(), String> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "transport lock poisoned".to_owned())?;
        if let Some(poll) = inner.polls.get_mut(&poll_id) {
            poll.remove(&sock);
        }
        Ok(())
    }

    fn epoll_wait(&self, poll_id: i32, _timeout_ms: i32) -> Result<Vec<SrtSocketId>, String> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "transport lock poisoned".to_owned())?;
        if let Some(scripted) = inner.scripted_epoll_results.pop_front() {
            if let Err(ref e) = scripted {
                inner.last_error = e.clone();
            }
            return scripted;
        }
        let Some(poll) = inner.polls.get(&poll_id) else {
            inner.last_error = format!("invalid poll id {poll_id}");
            return Err(inner.last_error.clone());
        };
        let ready: Vec<SrtSocketId> = poll
            .iter()
            .filter_map(|(&sock, &ev)| {
                let connected = inner
                    .sockets
                    .get(&sock)
                    .is_some_and(|s| s.state == SrtSockStatus::Connected);
                if connected && (ev & SRT_EPOLL_OUT) != 0 {
                    Some(sock)
                } else {
                    None
                }
            })
            .collect();
        if ready.is_empty() {
            inner.last_error = "epoll wait timed out".to_owned();
            Err(inner.last_error.clone())
        } else {
            Ok(ready)
        }
    }

    fn create_socket(&self) -> Result<SrtSocketId, String> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "transport lock poisoned".to_owned())?;
        if inner.fail_create_socket {
            inner.last_error = "socket creation failed".to_owned();
            return Err(inner.last_error.clone());
        }
        let sock = inner.next_sock_id;
        inner.next_sock_id += 1;
        inner.sockets.insert(
            sock,
            LoopbackSocketRecord {
                state: SrtSockStatus::Opened,
                ..Default::default()
            },
        );
        Ok(sock)
    }

    fn close(&self, sock: SrtSocketId) {
        if let Ok(mut inner) = self.inner.lock() {
            for poll in inner.polls.values_mut() {
                poll.remove(&sock);
            }
            if let Some(rec) = inner.sockets.get_mut(&sock) {
                rec.state = SrtSockStatus::Closed;
            }
        }
    }

    fn set_sockopt(&self, sock: SrtSocketId, _level: i32, opt: SrtSockOpt) -> Result<(), String> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "transport lock poisoned".to_owned())?;
        if matches!(opt, SrtSockOpt::PayloadSize(_)) && inner.fail_payload_size {
            inner.last_error = "invalid payload size".to_owned();
            return Err(inner.last_error.clone());
        }
        let Some(rec) = inner.sockets.get_mut(&sock) else {
            inner.last_error = format!("invalid socket {sock}");
            return Err(inner.last_error.clone());
        };
        rec.options.push(opt);
        Ok(())
    }

    fn connect(&self, sock: SrtSocketId, endpoint: &ResolvedEndpoint) -> Result<(), String> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "transport lock poisoned".to_owned())?;
        if inner.fail_connect {
            inner.last_error = format!("connection refused: {}:{}", endpoint.host, endpoint.port);
            return Err(inner.last_error.clone());
        }
        let Some(rec) = inner.sockets.get_mut(&sock) else {
            inner.last_error = format!("invalid socket {sock}");
            return Err(inner.last_error.clone());
        };
        rec.endpoint = Some(endpoint.clone());
        rec.state = SrtSockStatus::Connected;
        Ok(())
    }

    fn get_sock_state(&self, sock: SrtSocketId) -> SrtSockStatus {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.sockets.get(&sock).map(|r| r.state))
            .unwrap_or(SrtSockStatus::NonExist)
    }

    fn sendmsg2(&self, sock: SrtSocketId, data: &[u8], _flags: i32) -> Result<usize, String> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "transport lock poisoned".to_owned())?;
        if inner.fail_send {
            inner.last_error = "connection broken during send".to_owned();
            return Err(inner.last_error.clone());
        }
        let Some(rec) = inner.sockets.get_mut(&sock) else {
            inner.last_error = format!("invalid socket {sock}");
            return Err(inner.last_error.clone());
        };
        if rec.state != SrtSockStatus::Connected {
            inner.last_error = "socket is not connected".to_owned();
            return Err(inner.last_error.clone());
        }
        rec.sent_packets.push(data.to_vec());
        Ok(data.len())
    }

    fn last_error_str(&self) -> String {
        self.inner
            .lock()
            .map(|g| g.last_error.clone())
            .unwrap_or_else(|_| "lock poisoned".to_owned())
    }
}

/// Shared interrupt state guarded by `p_sys->lock` in `srt.c`.
#[derive(Debug)]
struct SrtInterruptState {
    sock: SrtSocketId,
    poll_id: i32,
    interrupted: bool,
}

impl Default for SrtInterruptState {
    fn default() -> Self {
        Self {
            sock: SRT_INVALID_SOCK,
            poll_id: -1,
            interrupted: false,
        }
    }
}

/// Interrupt and cancellation handle mirroring `vlc_interrupt_register` + `vlc_killed()`.
#[derive(Debug, Clone, Default)]
pub struct SrtInterruptController {
    killed: Arc<AtomicBool>,
    registered: Arc<AtomicBool>,
    state: Arc<Mutex<SrtInterruptState>>,
}

impl SrtInterruptController {
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks the stream as killed (`vlc_killed()`).
    pub fn kill(&self) {
        self.killed.store(true, Ordering::SeqCst);
    }

    /// Returns whether cancellation has been requested (`vlc_killed()`).
    pub fn is_killed(&self) -> bool {
        self.killed.load(Ordering::SeqCst)
    }

    /// Returns whether `srt_wait_interrupted` is currently registered.
    pub fn is_registered(&self) -> bool {
        self.registered.load(Ordering::SeqCst)
    }

    /// Triggers `srt_wait_interrupted` against the given transport.
    pub fn interrupt<T: SrtTransport>(&self, transport: &T) {
        if let Ok(mut guard) = self.state.lock() {
            if guard.poll_id >= 0 && guard.sock != SRT_INVALID_SOCK {
                guard.interrupted = true;
                let _ = transport.epoll_remove_usock(guard.poll_id, guard.sock);
            }
        }
    }
}

/// SRT stream output instance (`sout_access_out_t` + `sout_access_out_sys_t`).
#[derive(Debug)]
pub struct SrtAccessOut<T: SrtTransport> {
    path: String,
    vars: HashMap<String, VlcValue>,
    transport: T,
    interrupt: SrtInterruptController,
    payload_size: usize,
    block_stream: BlockBytestream,
    closed: bool,
}

impl<T: SrtTransport> SrtAccessOut<T> {
    /// Opens an SRT stream output (`Open` in `modules/access_output/srt.c`).
    pub fn open(
        path: &str,
        mut vars: HashMap<String, VlcValue>,
        transport: T,
        interrupt: SrtInterruptController,
    ) -> VlcResult<Self> {
        // Mirror `var_Create` for dst-port, src-port, dst-addr, src-addr in `Open`.
        vars.entry("dst-port".to_owned())
            .or_insert(VlcValue::Int(0));
        vars.entry("src-port".to_owned())
            .or_insert(VlcValue::Int(0));
        vars.entry("dst-addr".to_owned())
            .or_insert(VlcValue::String(String::new()));
        vars.entry("src-addr".to_owned())
            .or_insert(VlcValue::String(String::new()));

        transport.startup();

        let poll_id = match transport.epoll_create() {
            Ok(id) => id,
            Err(err) => {
                transport.cleanup();
                return Err(VlcError::Generic(format!(
                    "Failed to create poll id for SRT socket (reason: {err})"
                )));
            }
        };

        if let Ok(mut guard) = interrupt.state.lock() {
            guard.poll_id = poll_id;
            guard.sock = SRT_INVALID_SOCK;
            guard.interrupted = false;
        }

        let mut access = Self {
            path: path.to_owned(),
            vars,
            transport,
            interrupt,
            payload_size: SRT_DEFAULT_PAYLOAD_SIZE as usize,
            block_stream: BlockBytestream::init(),
            closed: false,
        };

        if !access.schedule_reconnect() {
            let sock = access.current_sock();
            if sock != SRT_INVALID_SOCK {
                access.transport.close(sock);
            }
            if poll_id != -1 {
                access.transport.epoll_release(poll_id);
            }
            access.block_stream.release();
            access.transport.cleanup();
            access.closed = true;
            return Err(VlcError::Generic("Failed to schedule connect".to_owned()));
        }

        Ok(access)
    }

    /// Returns the active SRT socket handle (`p_sys->sock`).
    pub fn current_sock(&self) -> SrtSocketId {
        self.interrupt
            .state
            .lock()
            .map(|g| g.sock)
            .unwrap_or(SRT_INVALID_SOCK)
    }

    /// Returns the active SRT epoll descriptor (`p_sys->i_poll_id`).
    pub fn poll_id(&self) -> i32 {
        self.interrupt.state.lock().map(|g| g.poll_id).unwrap_or(-1)
    }

    /// Returns the negotiated payload chunk size (`p_sys->i_payload_size`).
    pub fn payload_size(&self) -> usize {
        self.payload_size
    }

    /// Returns a reference to the underlying transport.
    pub fn transport(&self) -> &T {
        &self.transport
    }

    /// Returns a read-only reference to the inherited variables.
    pub fn vars(&self) -> &HashMap<String, VlcValue> {
        &self.vars
    }

    /// Interrupt callback matching `srt_wait_interrupted`.
    pub fn wait_interrupted(&self) {
        self.interrupt.interrupt(&self.transport);
    }

    /// Schedules an SRT socket creation, configuration, and connect (`srt_schedule_reconnect`).
    pub fn schedule_reconnect(&mut self) -> bool {
        let cfg = SrtAccessConfig::from_vars(&self.vars);
        let mut i_latency = cfg.latency;
        let mut i_payload_size = if cfg.payload_size <= 0 {
            SRT_DEFAULT_PAYLOAD_SIZE
        } else {
            cfg.payload_size
        };
        let mut passphrase = cfg.passphrase;
        let mut streamid = cfg.streamid;
        let i_max_bandwidth_limit = cfg.bandwidth_overhead_limit;

        let Ok((dst_addr, dst_port)) = parse_destination(&self.path) else {
            return false;
        };

        let Ok(resolved) = self.transport.resolve(&dst_addr, dst_port) else {
            return false;
        };

        let poll_id = self.poll_id();
        let prev_sock = self.current_sock();
        if prev_sock != SRT_INVALID_SOCK {
            let _ = self.transport.epoll_remove_usock(poll_id, prev_sock);
            self.transport.close(prev_sock);
        }

        let Ok(sock) = self.transport.create_socket() else {
            self.set_current_sock(SRT_INVALID_SOCK);
            return false;
        };
        self.set_current_sock(sock);

        if let Some(params) = srt_parse_url(&dst_addr) {
            if params.latency != -1 {
                i_latency = params.latency;
            }
            if params.payload_size != -1 {
                i_payload_size = params.payload_size;
            }
            if let Some(p) = params.passphrase {
                passphrase = p;
            }
            if let Some(s) = params.streamid {
                streamid = s;
            }
        }

        // Make SRT non-blocking and enable TSBPD + sender modes.
        let _ = self.transport.set_sockopt(sock, 0, SrtSockOpt::SndSyn(false));
        let _ = self.transport.set_sockopt(sock, 0, SrtSockOpt::RcvSyn(false));
        let _ = self.transport.set_sockopt(sock, 0, SrtSockOpt::TsbpdMode(1));
        let _ = self.transport.set_sockopt(sock, 0, SrtSockOpt::Sender(1));

        // Set latency.
        let _ = self
            .transport
            .set_sockopt(sock, 0, SrtSockOpt::Latency(i_latency));

        // Set passphrase and key length when configured.
        if !passphrase.is_empty() {
            let key_len = cfg.key_length;
            let _ = self
                .transport
                .set_sockopt(sock, 0, SrtSockOpt::PbKeyLen(key_len));
            let _ = self
                .transport
                .set_sockopt(sock, 0, SrtSockOpt::Passphrase(passphrase));
        }

        // Set streamid when configured.
        if !streamid.is_empty() {
            let _ = self
                .transport
                .set_sockopt(sock, 0, SrtSockOpt::StreamId(streamid));
        }

        // Set maximum payload size (fatal if rejected by SRT).
        if self
            .transport
            .set_sockopt(sock, 0, SrtSockOpt::PayloadSize(i_payload_size))
            .is_err()
        {
            self.fail_reconnect(poll_id, sock);
            return false;
        }
        self.payload_size = usize::try_from(i_payload_size).unwrap_or(SRT_DEFAULT_PAYLOAD_SIZE as usize);

        // Set maximum bandwidth overhead limit.
        let _ = self
            .transport
            .set_sockopt(sock, 0, SrtSockOpt::OheadBw(i_max_bandwidth_limit));
        let _ = self.transport.set_sockopt(sock, 0, SrtSockOpt::Sender(1));

        let _ = self
            .transport
            .epoll_add_usock(poll_id, sock, SRT_EPOLL_ERR | SRT_EPOLL_OUT);

        if self.transport.connect(sock, &resolved).is_err() {
            self.fail_reconnect(poll_id, sock);
            return false;
        }

        true
    }

    fn set_current_sock(&self, sock: SrtSocketId) {
        if let Ok(mut guard) = self.interrupt.state.lock() {
            guard.sock = sock;
        }
    }

    fn fail_reconnect(&self, poll_id: i32, sock: SrtSocketId) {
        if sock != SRT_INVALID_SOCK {
            let _ = self.transport.epoll_remove_usock(poll_id, sock);
            self.transport.close(sock);
            self.set_current_sock(SRT_INVALID_SOCK);
        }
    }

    /// Writes a frame to the SRT socket in `payload_size` chunks (`Write` in `srt.c`).
    pub fn write(&mut self, buffer: Option<VlcFrame>) -> VlcResult<usize> {
        let Some(frame) = buffer else {
            return Ok(0);
        };

        let poll_timeout = inherit_int(&self.vars, SRT_PARAM_POLL_TIMEOUT)
            .unwrap_or(SRT_DEFAULT_POLL_TIMEOUT);
        let mut total_written: usize = 0;

        self.block_stream.push(frame);
        self.interrupt.registered.store(true, Ordering::SeqCst);

        let result: VlcResult<usize> = loop {
            let chunk_size = self.block_stream.remaining().min(self.payload_size);
            if chunk_size == 0 {
                break Ok(total_written);
            }

            if self.interrupt.is_killed() {
                break Err(VlcError::Generic("SRT write interrupted by kill".to_owned()));
            }

            let sock = self.current_sock();
            match self.transport.get_sock_state(sock) {
                SrtSockStatus::Connected => {}
                SrtSockStatus::Broken | SrtSockStatus::NonExist | SrtSockStatus::Closed => {
                    let _ = self.schedule_reconnect();
                    break Err(VlcError::Generic("SRT socket disconnected; reconnect scheduled".to_owned()));
                }
                _ => {
                    break Err(VlcError::Generic("SRT socket not ready".to_owned()));
                }
            }

            let poll_id = self.poll_id();
            let ready = match self.transport.epoll_wait(poll_id, poll_timeout) {
                Ok(socks) => socks,
                Err(_) => {
                    if self.interrupt.is_killed() {
                        break Err(VlcError::Generic("SRT write interrupted by kill".to_owned()));
                    }

                    let mut local_interrupted = false;
                    if let Ok(mut guard) = self.interrupt.state.lock() {
                        if guard.interrupted {
                            let _ = self.transport.epoll_add_usock(
                                guard.poll_id,
                                guard.sock,
                                SRT_EPOLL_ERR | SRT_EPOLL_OUT,
                            );
                            guard.interrupted = false;
                            local_interrupted = true;
                        }
                    }

                    if !local_interrupted {
                        continue;
                    }
                    Vec::new()
                }
            };

            if ready.first().copied() == Some(sock)
                && self.transport.get_sock_state(sock) == SrtSockStatus::Connected
            {
                let Ok(chunk) = self.block_stream.get_bytes(chunk_size) else {
                    break Ok(total_written);
                };
                if let Err(err) = self.transport.sendmsg2(sock, &chunk, 0) {
                    break Err(VlcError::Io(format!("send error: {err}")));
                }
                total_written += chunk_size;
            }
        };

        // `out:` cleanup in `srt.c`.
        self.block_stream.empty();
        self.interrupt.registered.store(false, Ordering::SeqCst);

        if let Ok(mut guard) = self.interrupt.state.lock() {
            if guard.interrupted {
                let _ = self.transport.epoll_add_usock(
                    guard.poll_id,
                    guard.sock,
                    SRT_EPOLL_ERR | SRT_EPOLL_OUT,
                );
                guard.interrupted = false;
            }
        }

        result
    }

    /// Handles `sout_access_out_t::pf_control` (`Control` in `srt.c`).
    pub fn control(&self, query: AccessOutQuery) -> VlcResult<AccessOutControlValue> {
        match query {
            AccessOutQuery::ControlsPace => Ok(AccessOutControlValue::Bool(false)),
            AccessOutQuery::Unsupported(code) => Err(VlcError::Unsupported(format!(
                "unsupported SRT access_output control query {code}"
            ))),
        }
    }

    /// Closes the SRT socket, epoll descriptor, and library state (`Close` in `srt.c`).
    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        let sock = self.current_sock();
        let poll_id = self.poll_id();
        if sock != SRT_INVALID_SOCK {
            let _ = self.transport.epoll_remove_usock(poll_id, sock);
            self.transport.close(sock);
        }
        if poll_id != -1 {
            self.transport.epoll_release(poll_id);
        }
        self.block_stream.release();
        self.transport.cleanup();
    }
}

impl<T: SrtTransport> Drop for SrtAccessOut<T> {
    fn drop(&mut self) {
        self.close();
    }
}

/// Module `Open` callback wrapper.
pub fn open<T: SrtTransport>(
    path: &str,
    vars: HashMap<String, VlcValue>,
    transport: T,
    interrupt: SrtInterruptController,
) -> VlcResult<SrtAccessOut<T>> {
    SrtAccessOut::open(path, vars, transport, interrupt)
}

/// Module `Write` callback wrapper.
pub fn write<T: SrtTransport>(
    access: &mut SrtAccessOut<T>,
    buffer: Option<VlcFrame>,
) -> VlcResult<usize> {
    access.write(buffer)
}

/// Module `Control` callback wrapper.
pub fn control<T: SrtTransport>(
    access: &SrtAccessOut<T>,
    query: AccessOutQuery,
) -> VlcResult<AccessOutControlValue> {
    access.control(query)
}

/// Module `Close` callback wrapper.
pub fn close<T: SrtTransport>(mut access: SrtAccessOut<T>) {
    access.close();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_destination_and_url_params() {
        assert_eq!(
            parse_destination("127.0.0.1:9001").unwrap(),
            ("127.0.0.1".to_owned(), 9001)
        );
        assert_eq!(
            parse_destination("[::1]:9500").unwrap(),
            ("[::1]".to_owned(), 9500)
        );
        assert_eq!(
            parse_destination("[fe80::1]").unwrap(),
            ("[fe80::1]".to_owned(), SRT_DEFAULT_PORT)
        );

        let params = srt_parse_url(
            "127.0.0.1?latency=250&payload-size=1200&key-length=24&passphrase=secret&streamid=live/test&bandwidth-overhead-limit=40&mode=listener",
        )
        .expect("url should parse");
        assert_eq!(params.latency, 250);
        assert_eq!(params.payload_size, 1200);
        assert_eq!(params.key_length, 24);
        assert_eq!(params.passphrase.as_deref(), Some("secret"));
        assert_eq!(params.streamid.as_deref(), Some("live/test"));
        assert_eq!(params.bandwidth_overhead_limit, 40);
        assert_eq!(params.mode, SrtMode::Listener);
    }

    #[test]
    fn open_write_chunks_control_and_close() {
        let transport = LoopbackSrtTransport::new();
        let interrupt = SrtInterruptController::new();
        let mut vars = HashMap::new();
        vars.insert(SRT_PARAM_PAYLOAD_SIZE.to_owned(), VlcValue::Int(4));
        vars.insert(SRT_PARAM_LATENCY.to_owned(), VlcValue::Int(180));
        vars.insert(
            SRT_PARAM_PASSPHRASE.to_owned(),
            VlcValue::String("topsecret12".to_owned()),
        );
        vars.insert(SRT_PARAM_KEY_LENGTH.to_owned(), VlcValue::Int(32));
        vars.insert(
            SRT_PARAM_STREAMID.to_owned(),
            VlcValue::String("pub/stream".to_owned()),
        );

        let mut access = open("127.0.0.1:9002", vars, transport.clone(), interrupt).unwrap();
        let sock = access.current_sock();
        assert_ne!(sock, SRT_INVALID_SOCK);
        assert_eq!(access.payload_size(), 4);
        assert_eq!(transport.startup_refcount(), 1);

        let opts = transport.socket_options(sock);
        assert!(opts.contains(&SrtSockOpt::SndSyn(false)));
        assert!(opts.contains(&SrtSockOpt::RcvSyn(false)));
        assert!(opts.contains(&SrtSockOpt::TsbpdMode(1)));
        assert!(opts.contains(&SrtSockOpt::Latency(180)));
        assert!(opts.contains(&SrtSockOpt::PbKeyLen(32)));
        assert!(opts.contains(&SrtSockOpt::Passphrase("topsecret12".to_owned())));
        assert!(opts.contains(&SrtSockOpt::StreamId("pub/stream".to_owned())));
        assert!(opts.contains(&SrtSockOpt::PayloadSize(4)));

        assert_eq!(
            control(&access, AccessOutQuery::ControlsPace).unwrap(),
            AccessOutControlValue::Bool(false)
        );
        assert!(control(&access, AccessOutQuery::Unsupported(99)).is_err());

        let frame = VlcFrame::new(b"abcdefghij".to_vec());
        let written = write(&mut access, Some(frame)).unwrap();
        assert_eq!(written, 10);
        assert_eq!(write(&mut access, None).unwrap(), 0);

        let packets = transport.sent_packets(sock);
        assert_eq!(
            packets,
            vec![b"abcd".to_vec(), b"efgh".to_vec(), b"ij".to_vec()]
        );

        close(access);
        assert_eq!(transport.startup_refcount(), 0);
        assert_eq!(transport.get_sock_state(sock), SrtSockStatus::Closed);
    }

    #[test]
    fn broken_socket_schedules_reconnect_and_interrupt_readds_poll() {
        let transport = LoopbackSrtTransport::new();
        let interrupt = SrtInterruptController::new();
        let mut access =
            open("127.0.0.1:9000", HashMap::new(), transport.clone(), interrupt.clone()).unwrap();
        let first_sock = access.current_sock();
        let poll_id = access.poll_id();

        // Trigger interrupt callback and verify socket is removed from epoll, then re-added on write cleanup.
        access.wait_interrupted();
        assert!(!transport.is_in_poll(poll_id, first_sock));
        transport.push_epoll_result(Err("interrupted".to_owned()));
        let sent = write(&mut access, Some(VlcFrame::new(b"hello".to_vec()))).unwrap();
        assert_eq!(sent, 5);
        assert!(transport.is_in_poll(poll_id, first_sock));
        assert!(!interrupt.is_registered());

        // Broken socket state triggers reconnect to a fresh socket and returns an error for the failed write.
        transport.set_socket_state(first_sock, SrtSockStatus::Broken);
        let err = write(&mut access, Some(VlcFrame::new(b"retry".to_vec()))).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        let second_sock = access.current_sock();
        assert_ne!(second_sock, SRT_INVALID_SOCK);
        assert_ne!(second_sock, first_sock);
        assert_eq!(transport.get_sock_state(second_sock), SrtSockStatus::Connected);

        // Killed flag aborts write cleanly.
        interrupt.kill();
        assert!(write(&mut access, Some(VlcFrame::new(b"drop".to_vec()))).is_err());
    }

    #[test]
    fn open_failure_paths_clean_up_startup_refcount() {
        let transport = LoopbackSrtTransport::new();
        transport.set_fail_epoll_create(true);
        assert!(
            open(
                "127.0.0.1:9000",
                HashMap::new(),
                transport.clone(),
                SrtInterruptController::new(),
            )
            .is_err()
        );
        assert_eq!(transport.startup_refcount(), 0);
        transport.set_fail_epoll_create(false);

        transport.set_fail_payload_size(true);
        assert!(
            open(
                "127.0.0.1:9000",
                HashMap::new(),
                transport.clone(),
                SrtInterruptController::new(),
            )
            .is_err()
        );
        assert_eq!(transport.startup_refcount(), 0);
        transport.set_fail_payload_size(false);

        transport.set_fail_connect(true);
        assert!(
            open(
                "127.0.0.1:9000",
                HashMap::new(),
                transport.clone(),
                SrtInterruptController::new(),
            )
            .is_err()
        );
        assert_eq!(transport.startup_refcount(), 0);
    }
}
