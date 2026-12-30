//! Pure-Rust port of `videolan/vlc` `modules/access/satip.c` (SAT>IP input module).
//!
//! Upstream provenance:
//! - Original file: `modules/access/satip.c`
//! - Copyright (C) 2016 VLC authors and VideoLAN, jusst technologies GmbH,
//!   Videolabs SAS, Julian Scheel
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::VecDeque;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::{BufReader, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Default RTSP TCP port (`RTSP_DEFAULT_PORT`).
pub const RTSP_DEFAULT_PORT: u16 = 554;
/// Maximum UDP/RTP receive buffer size (`RTSP_RECEIVE_BUFFER`).
pub const RTSP_RECEIVE_BUFFER: usize = 2048;
/// Standard RTP header size in bytes (`RTP_HEADER_SIZE`).
pub const RTP_HEADER_SIZE: usize = 12;
/// Batch receive vector length (`VLEN`).
pub const VLEN: usize = 100;
/// Default RTSP session keepalive interval in seconds (`KEEPALIVE_INTERVAL`).
pub const KEEPALIVE_INTERVAL: u64 = 60;
/// Safety margin subtracted from server keepalive timeout (`KEEPALIVE_MARGIN`).
pub const KEEPALIVE_MARGIN: u64 = 5;
/// Maximum length of the UDP address field including NUL (`UDP_ADDRESS_LEN`).
pub const UDP_ADDRESS_LEN: usize = 16;
/// Maximum length of the RTSP session ID buffer including NUL (`char session_id[64]`).
pub const SESSION_ID_LEN: usize = 64;
/// Maximum line length accepted by `read_line_timeout` (`1 << 16`).
pub const READLN_MAX_LEN: usize = 1 << 16;
/// Fallback timeout in milliseconds for interrupted RTSP header reads.
pub const RTSP_READLN_TIMEOUT_MS: u64 = 5000;
/// Timeout in milliseconds for sending RTSP TEARDOWN.
pub const RTSP_TEARDOWN_TIMEOUT_MS: u64 = 5000;
/// Post-TEARDOWN compatibility sleep in milliseconds.
pub const TEARDOWN_COMPAT_SLEEP_MS: i64 = 150;
/// Post-SETUP compatibility sleep in milliseconds before PLAY.
pub const SETUP_COMPAT_SLEEP_MS: i64 = 50;
/// Receive inactivity timeout (`RECV_TIMEOUT = VLC_TICK_FROM_SEC(2)`).
pub const RECV_TIMEOUT: VlcTick = vlc_tick_from_sec(2);
/// Module capability score declared by `set_capability("access", 201)`.
pub const SATIP_CAPABILITY_SCORE: i32 = 201;
/// Module shortname and shortcuts.
pub const SATIP_SHORTNAME: &str = "satip";
pub const SATIP_SHORTCUTS: [&str; 2] = ["rtsp", "satip"];
/// User-Agent sent in RTSP requests (`SATIP_USERAGENT`).
pub const SATIP_USERAGENT: &str = concat!("LibVLC/", env!("CARGO_PKG_VERSION"), " (SatIP)");

/// RTSP session state machine (`enum rtsp_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RtspState {
    #[default]
    Idle,
    Describe,
    Setup,
    Play,
    Running,
}

/// RTSP response status (`enum rtsp_result`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RtspResult {
    Ok,
    Status(u16),
}

impl RtspResult {
    pub const RTSP_RESULT_OK: u16 = 200;

    pub const fn from_code(code: u16) -> Self {
        if code == Self::RTSP_RESULT_OK {
            Self::Ok
        } else {
            Self::Status(code)
        }
    }

    pub const fn code(self) -> u16 {
        match self {
            Self::Ok => Self::RTSP_RESULT_OK,
            Self::Status(code) => code,
        }
    }

    pub const fn is_ok(self) -> bool {
        matches!(self, Self::Ok)
    }
}

/// Module configuration variables matching `satip-multicast`, `satip-host`, and `live-caching`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SatipConfig {
    pub multicast: bool,
    pub host: String,
    pub live_caching_ms: i64,
}

impl Default for SatipConfig {
    fn default() -> Self {
        Self {
            multicast: false,
            host: String::new(),
            live_caching_ms: 1000,
        }
    }
}

/// Stream control queries handled by `satip_control`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamQuery {
    CanControlPace,
    CanSeek,
    CanPause,
    GetPtsDelay,
    Other(i32),
}

/// Result returned by `satip_control`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamQueryResult {
    Bool(bool),
    Tick(VlcTick),
}

/// Parsed URL components for SAT>IP / RTSP URL handling.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ParsedSatipUrl {
    pub protocol: Option<String>,
    pub host: Option<String>,
    pub port: u16,
    pub path_and_query: String,
}

impl ParsedSatipUrl {
    /// Parses a lowercased SAT>IP or RTSP URL into protocol, host, port, and path/query.
    pub fn parse(raw_url: &str) -> Self {
        let lowered = raw_url.to_ascii_lowercase();
        let (protocol, rest) = match lowered.find("://") {
            Some(idx) => (Some(lowered[..idx].to_string()), &lowered[idx + 3..]),
            None => (None, lowered.as_str()),
        };

        let (authority, path_and_query) = match rest.find(['/', '?', '#']) {
            Some(idx) => (&rest[..idx], rest[idx..].to_string()),
            None => (rest, String::new()),
        };

        let authority = authority
            .rsplit_once('@')
            .map(|(_, hostport)| hostport)
            .unwrap_or(authority);

        let (host, port) = if authority.starts_with('[') {
            if let Some(end_bracket) = authority.find(']') {
                let host_part = &authority[1..end_bracket];
                let after = &authority[end_bracket + 1..];
                let parsed_port = after
                    .strip_prefix(':')
                    .and_then(|p| p.parse::<u16>().ok())
                    .filter(|&p| p > 0)
                    .unwrap_or(RTSP_DEFAULT_PORT);
                (
                    if host_part.is_empty() {
                        None
                    } else {
                        Some(host_part.to_string())
                    },
                    parsed_port,
                )
            } else {
                (None, RTSP_DEFAULT_PORT)
            }
        } else if let Some((h, p)) = authority.rsplit_once(':') {
            let parsed_port = p
                .parse::<u16>()
                .ok()
                .filter(|&val| val > 0)
                .unwrap_or(RTSP_DEFAULT_PORT);
            (
                if h.is_empty() {
                    None
                } else {
                    Some(h.to_string())
                },
                parsed_port,
            )
        } else {
            (
                if authority.is_empty() {
                    None
                } else {
                    Some(authority.to_string())
                },
                RTSP_DEFAULT_PORT,
            )
        };

        Self {
            protocol,
            host,
            port,
            path_and_query,
        }
    }

    /// Recomposes the URL into a standard URI string (`vlc_uri_compose`).
    pub fn compose(&self) -> VlcResult<String> {
        let host = self
            .host
            .as_deref()
            .filter(|h| !h.is_empty())
            .ok_or_else(|| VlcError::InvalidArg("missing host in SAT>IP URL".into()))?;

        let mut out = String::new();
        if let Some(proto) = self.protocol.as_deref().filter(|p| !p.is_empty()) {
            out.push_str(proto);
            out.push_str("://");
        }
        if host.contains(':') && !host.starts_with('[') {
            out.push('[');
            out.push_str(host);
            out.push(']');
        } else {
            out.push_str(host);
        }
        if self.port > 0 {
            out.push(':');
            out.push_str(&self.port.to_string());
        }
        if !self.path_and_query.is_empty() {
            if !self.path_and_query.starts_with(['/', '?', '#']) {
                out.push('/');
            }
            out.push_str(&self.path_and_query);
        }
        Ok(out)
    }
}

/// Core SAT>IP RTSP/RTP protocol state (`access_sys_t` data fields).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SatipState {
    pub content_base: Option<String>,
    pub control: Option<String>,
    pub session_id: String,
    pub stream_id: u16,
    pub keepalive_interval: u64,
    pub udp_address: String,
    pub udp_port: u16,
    pub state: RtspState,
    pub cseq: i32,
    pub last_seq_nr: u16,
    pub woken: bool,
}

impl Default for SatipState {
    fn default() -> Self {
        Self {
            content_base: None,
            control: None,
            session_id: String::new(),
            stream_id: 0,
            keepalive_interval: KEEPALIVE_INTERVAL - KEEPALIVE_MARGIN,
            udp_address: String::new(),
            udp_port: 0,
            state: RtspState::Idle,
            cseq: 0,
            last_seq_nr: 0,
            woken: false,
        }
    }
}

impl SatipState {
    /// Parses an RTSP `Session:` header value (`parse_session`).
    ///
    /// Extracts the session identifier (truncated to `SESSION_ID_LEN - 1` bytes)
    /// and updates `keepalive_interval` when a `timeout=` parameter is present.
    pub fn parse_session(&mut self, request_line: &str) {
        let mut parts = request_line.split(';');
        let Some(first) = parts.next() else {
            return;
        };
        self.session_id = truncate_ascii_or_utf8(first, SESSION_ID_LEN - 1);

        for tok in parts {
            if let Some(raw_timeout) = tok.strip_prefix("timeout=") {
                let parsed = atoi_prefix(raw_timeout);
                if parsed > 5 {
                    self.keepalive_interval = (parsed as u64).saturating_sub(KEEPALIVE_MARGIN);
                } else if parsed > 0 {
                    self.keepalive_interval = 1;
                } else {
                    self.keepalive_interval = 0;
                }
            }
        }
    }

    /// Parses an RTSP `Transport:` header value (`parse_transport`).
    pub fn parse_transport(&mut self, request_line: &str) -> VlcResult<()> {
        let mut parts = request_line.split(';');
        let Some(proto) = parts.next() else {
            return Err(VlcError::Generic("missing RTSP Transport profile".into()));
        };
        if !proto.starts_with("RTP/AVP") {
            return Err(VlcError::Generic(format!(
                "unexpected RTSP Transport profile: {proto}"
            )));
        }

        let Some(mode) = parts.next() else {
            return Ok(());
        };
        if !mode.starts_with("multicast") {
            return Ok(());
        }

        for tok in parts {
            if let Some(dest) = tok.strip_prefix("destination=") {
                self.udp_address = truncate_ascii_or_utf8(dest, UDP_ADDRESS_LEN - 1);
            } else if let Some(port_spec) = tok.strip_prefix("port=") {
                let clipped = truncate_ascii_or_utf8(port_spec, 5);
                let base_port = clipped.split('-').next().unwrap_or("");
                self.udp_port = parse_port(base_port)?;
            }
        }

        Ok(())
    }

    /// Validates an incoming RTP packet's 16-bit sequence number (`check_rtp_seq`).
    ///
    /// Returns `Err` for duplicate or out-of-order packets so the caller drops them.
    /// Sequence gaps return `Ok(())` after advancing `last_seq_nr`, matching upstream.
    pub fn check_rtp_seq(&mut self, rtp_packet: &[u8]) -> VlcResult<()> {
        if rtp_packet.len() < RTP_HEADER_SIZE {
            return Err(VlcError::InvalidArg(
                "RTP packet shorter than 12-byte header".into(),
            ));
        }

        let seq_nr = u16::from_be_bytes([rtp_packet[2], rtp_packet[3]]);
        if seq_nr == self.last_seq_nr {
            return Err(VlcError::Generic(format!(
                "Received duplicate packet (seq_nr={seq_nr})"
            )));
        } else if seq_nr < self.last_seq_nr.wrapping_add(1) {
            return Err(VlcError::Generic(format!(
                "Received out of order packet (seq_nr={seq_nr} < {})",
                self.last_seq_nr
            )));
        }

        // Matches `++sys->last_seq_nr > 1 && seq_nr > sys->last_seq_nr`
        self.last_seq_nr = self.last_seq_nr.wrapping_add(1);
        self.last_seq_nr = seq_nr;
        Ok(())
    }

    /// Returns the next CSeq value and increments the internal counter.
    pub fn next_cseq(&mut self) -> i32 {
        let current = self.cseq;
        self.cseq = self.cseq.wrapping_add(1);
        current
    }

    /// Builds the RTSP `SETUP` request text.
    pub fn format_setup_request(&mut self, setup_url: &str, multicast: bool) -> String {
        let cseq = self.next_cseq();
        let transport = if multicast {
            "RTP/AVP;multicast".to_string()
        } else {
            format!(
                "RTP/AVP;unicast;client_port={}-{}",
                self.udp_port,
                self.udp_port.saturating_add(1)
            )
        };
        format!(
            "SETUP {setup_url} RTSP/1.0\r\n\
             CSeq: {cseq}\r\n\
             User-Agent: {SATIP_USERAGENT}\r\n\
             Transport: {transport}\r\n\r\n"
        )
    }

    /// Builds the RTSP `PLAY` request text.
    pub fn format_play_request(&mut self) -> VlcResult<String> {
        let control = self
            .control
            .as_deref()
            .ok_or_else(|| VlcError::Generic("missing RTSP control URL".into()))?
            .to_string();
        let session = self.session_id.clone();
        let cseq = self.next_cseq();
        Ok(format!(
            "PLAY {control} RTSP/1.0\r\n\
             CSeq: {cseq}\r\n\
             User-Agent: {SATIP_USERAGENT}\r\n\
             Session: {session}\r\n\r\n"
        ))
    }

    /// Builds the RTSP `OPTIONS` keepalive request text.
    pub fn format_options_request(&mut self) -> VlcResult<String> {
        let control = self
            .control
            .as_deref()
            .ok_or_else(|| VlcError::Generic("missing RTSP control URL".into()))?
            .to_string();
        let session = self.session_id.clone();
        let cseq = self.next_cseq();
        Ok(format!(
            "OPTIONS {control} RTSP/1.0\r\n\
             CSeq: {cseq}\r\n\
             Session: {session}\r\n\r\n"
        ))
    }

    /// Builds the RTSP `TEARDOWN` request text.
    pub fn format_teardown_request(&mut self) -> VlcResult<String> {
        let control = self
            .control
            .as_deref()
            .ok_or_else(|| VlcError::Generic("missing RTSP control URL".into()))?
            .to_string();
        let session = self.session_id.clone();
        let cseq = self.next_cseq();
        Ok(format!(
            "TEARDOWN {control} RTSP/1.0\r\n\
             CSeq: {cseq}\r\n\
             Session: {session}\r\n\r\n"
        ))
    }
}

/// Thread-safe killable frame queue mirroring `vlc_queue_t` + `sys->woken`.
#[derive(Debug, Default)]
pub struct SatipQueue {
    inner: Mutex<QueueInner>,
    cv: Condvar,
}

#[derive(Debug, Default)]
struct QueueInner {
    items: VecDeque<VlcFrame>,
    killed: bool,
}

impl SatipQueue {
    pub fn new() -> Self {
        Self::default()
    }

    /// Enqueues a received media block (`vlc_queue_Enqueue`).
    pub fn enqueue(&self, frame: VlcFrame) {
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.items.push_back(frame);
        self.cv.notify_one();
    }

    /// Dequeues the next block, blocking until available or killed (`vlc_queue_DequeueKillable`).
    pub fn dequeue_killable(&self) -> Option<VlcFrame> {
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        loop {
            if let Some(frame) = guard.items.pop_front() {
                return Some(frame);
            }
            if guard.killed {
                return None;
            }
            guard = match self.cv.wait(guard) {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
        }
    }

    /// Non-blocking dequeue helper.
    pub fn try_dequeue(&self) -> Option<VlcFrame> {
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.items.pop_front()
    }

    /// Marks the queue as woken/killed and wakes all waiting consumers (`vlc_queue_Kill`).
    pub fn kill(&self) {
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.killed = true;
        self.cv.notify_all();
    }

    /// Returns whether `kill()` has been called.
    pub fn is_killed(&self) -> bool {
        let guard = match self.inner.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.killed
    }

    /// Drains and returns all remaining queued blocks (`vlc_queue_DequeueAll`).
    pub fn dequeue_all(&self) -> Vec<VlcFrame> {
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.items.drain(..).collect()
    }
}

/// Live SAT>IP access session (`stream_t` + `access_sys_t`).
pub struct SatipAccess {
    pub config: SatipConfig,
    pub state: SatipState,
    tcp_stream: Option<TcpStream>,
    /// Held open for the lifetime of the SAT>IP session.
    #[allow(dead_code)]
    udp_socket: Option<UdpSocket>,
    /// Held open to reserve the adjacent odd RTCP port.
    #[allow(dead_code)]
    rtcp_socket: Option<UdpSocket>,
    queue: Arc<SatipQueue>,
    stop_flag: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl SatipAccess {
    /// Opens a SAT>IP stream, negotiates RTSP SETUP/PLAY, and starts the RTP worker thread (`satip_open`).
    pub fn open(url: &str, config: SatipConfig) -> VlcResult<Self> {
        let parsed = ParsedSatipUrl::parse(url);
        let url_host = parsed
            .host
            .clone()
            .filter(|h| !h.is_empty())
            .ok_or_else(|| VlcError::InvalidArg(format!("malformed URL: {url}")))?;

        let connect_host = if config.host.is_empty() {
            url_host
        } else {
            config.host.clone()
        };

        let addr = format!("{connect_host}:{}", parsed.port);
        let mut tcp_stream = TcpStream::connect(&addr)
            .map_err(|e| VlcError::Io(format!("Failed to connect to RTSP server {addr}: {e}")))?;
        let _ = tcp_stream.set_read_timeout(Some(Duration::from_millis(RTSP_READLN_TIMEOUT_MS)));
        let _ = tcp_stream.set_write_timeout(Some(Duration::from_millis(RTSP_TEARDOWN_TIMEOUT_MS)));

        let mut state = SatipState {
            content_base: Some(format!("rtsp://{connect_host}:{}/", parsed.port)),
            state: RtspState::Setup,
            ..SatipState::default()
        };

        let setup_url = build_setup_url(&parsed, &connect_host)?;
        let mut udp_socket = None;
        let mut rtcp_socket = None;

        if !config.multicast {
            let (rtp_sock, rtcp_sock, port) = bind_adjacent_udp_ports()?;
            state.udp_port = port;
            udp_socket = Some(rtp_sock);
            rtcp_socket = Some(rtcp_sock);
        }

        let setup_req = state.format_setup_request(&setup_url, config.multicast);
        if let Err(err) = write_all_rtsp(&mut tcp_stream, setup_req.as_bytes()) {
            return Err(err);
        }

        let mut interrupted = false;
        let setup_res = rtsp_handle_stream(&mut state, &mut tcp_stream, Some(&mut interrupted))?;
        if !setup_res.is_ok() {
            let _ = send_teardown(&mut state, &mut tcp_stream);
            return Err(VlcError::Generic(format!(
                "Failed to setup RTSP session (status {})",
                setup_res.code()
            )));
        }

        state.control = Some(format!(
            "{}stream={}",
            state.content_base.as_deref().unwrap_or(""),
            state.stream_id
        ));

        if interrupted {
            let _ = send_teardown(&mut state, &mut tcp_stream);
            return Err(VlcError::Generic(
                "SETUP was interrupted, abort startup".into(),
            ));
        }

        thread::sleep(Duration::from_millis(SETUP_COMPAT_SLEEP_MS as u64));

        if config.multicast {
            let rtp_addr = format!("{}:{}", state.udp_address, state.udp_port);
            let rtcp_addr = format!(
                "{}:{}",
                state.udp_address,
                state.udp_port.saturating_add(1)
            );
            udp_socket = Some(UdpSocket::bind(&rtp_addr).map_err(|e| {
                VlcError::Io(format!("Failed to open UDP socket {rtp_addr}: {e}"))
            })?);
            rtcp_socket = Some(UdpSocket::bind(&rtcp_addr).map_err(|e| {
                VlcError::Io(format!("Failed to open RTCP socket {rtcp_addr}: {e}"))
            })?);
        }

        state.state = RtspState::Play;
        let play_req = state.format_play_request()?;
        write_all_rtsp(&mut tcp_stream, play_req.as_bytes())?;
        let play_res = rtsp_handle_stream(&mut state, &mut tcp_stream, None)?;
        if !play_res.is_ok() {
            let _ = send_teardown(&mut state, &mut tcp_stream);
            return Err(VlcError::Generic(format!(
                "Failed to play RTSP session (status {})",
                play_res.code()
            )));
        }
        state.state = RtspState::Running;

        let queue = Arc::new(SatipQueue::new());
        let stop_flag = Arc::new(AtomicBool::new(false));

        let worker_udp = udp_socket
            .as_ref()
            .ok_or_else(|| VlcError::Generic("missing UDP socket".into()))?
            .try_clone()
            .map_err(|e| VlcError::Io(format!("failed to clone UDP socket: {e}")))?;
        let _ = worker_udp.set_read_timeout(Some(Duration::from_millis(20)));

        let worker_tcp = tcp_stream
            .try_clone()
            .map_err(|e| VlcError::Io(format!("failed to clone TCP socket: {e}")))?;

        let worker_queue = Arc::clone(&queue);
        let worker_stop = Arc::clone(&stop_flag);
        let worker_state = state.clone();

        let worker = thread::Builder::new()
            .name("vlc-satip".to_string())
            .spawn(move || {
                satip_worker_loop(
                    worker_state,
                    worker_tcp,
                    worker_udp,
                    worker_queue,
                    worker_stop,
                );
            })
            .map_err(|e| VlcError::Io(format!("Failed to create worker thread: {e}")))?;

        Ok(Self {
            config,
            state,
            tcp_stream: Some(tcp_stream),
            udp_socket,
            rtcp_socket,
            queue,
            stop_flag,
            worker: Some(worker),
        })
    }

    /// Reads the next TS payload block from the receive queue (`satip_block`).
    ///
    /// Returns `Ok(None)` when EOF has been reached (queue killed).
    pub fn next_block(&mut self) -> VlcResult<Option<VlcFrame>> {
        let block = self.queue.dequeue_killable();
        if block.is_none() {
            self.state.woken = true;
        }
        Ok(block)
    }

    /// Handles stream control queries (`satip_control`).
    pub fn control(&self, query: StreamQuery) -> VlcResult<StreamQueryResult> {
        satip_control(&self.config, query)
    }

    /// Tears down the RTSP session, stops the worker thread, and drains queued blocks (`satip_close`).
    pub fn close(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        self.queue.kill();

        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }

        if let Some(tcp) = self.tcp_stream.as_mut() {
            let _ = send_teardown(&mut self.state, tcp);
        }

        let _ = self.queue.dequeue_all();
        self.udp_socket = None;
        self.rtcp_socket = None;
        self.tcp_stream = None;
        self.state.content_base = None;
        self.state.control = None;
        self.state.state = RtspState::Idle;
    }
}

impl Drop for SatipAccess {
    fn drop(&mut self) {
        if self.worker.is_some() || self.tcp_stream.is_some() {
            self.close();
        }
    }
}

/// Evaluates `satip_control` queries without requiring an active network connection.
pub fn satip_control(config: &SatipConfig, query: StreamQuery) -> VlcResult<StreamQueryResult> {
    match query {
        StreamQuery::CanControlPace | StreamQuery::CanSeek | StreamQuery::CanPause => {
            Ok(StreamQueryResult::Bool(false))
        }
        StreamQuery::GetPtsDelay => Ok(StreamQueryResult::Tick(vlc_tick_from_ms(
            config.live_caching_ms,
        ))),
        StreamQuery::Other(code) => Err(VlcError::Unsupported(format!(
            "unsupported stream control query: {code}"
        ))),
    }
}

/// Substitutes `sat.ip` and `satip://` when constructing the RTSP `SETUP` target URI.
pub fn build_setup_url(parsed: &ParsedSatipUrl, resolved_host: &str) -> VlcResult<String> {
    let mut setup_url = parsed.clone();
    if setup_url
        .host
        .as_deref()
        .is_some_and(|h| h.len() >= 6 && h[..6].eq_ignore_ascii_case("sat.ip"))
    {
        setup_url.host = Some(resolved_host.to_string());
    }
    let replace_proto = match setup_url.protocol.as_deref() {
        None => true,
        Some(proto) => proto.len() >= 5 && proto[..5].eq_ignore_ascii_case("satip"),
    };
    if replace_proto {
        setup_url.protocol = Some("rtsp".to_string());
    }
    setup_url.compose()
}

/// Parses an integer port string into a valid `u16` (`parse_port`).
pub fn parse_port(s: &str) -> VlcResult<u16> {
    let trimmed = s.trim();
    let p = trimmed
        .parse::<i32>()
        .map_err(|_| VlcError::InvalidArg(format!("invalid port: {s}")))?;
    if p < 0 || p > u16::MAX as i32 {
        return Err(VlcError::InvalidArg(format!("port out of range: {p}")));
    }
    Ok(p as u16)
}

/// Reads a `\n`-terminated line (stripping trailing `\r\n`), handling interrupts (`net_readln_timeout`).
///
/// If an `ErrorKind::Interrupted` occurs, `interrupted` is set to `true` and reading
/// continues up to `timeout` before returning an error.
pub fn read_line_timeout<R: Read>(
    reader: &mut BufReader<R>,
    timeout: Duration,
    interrupted: Option<&mut bool>,
) -> VlcResult<Option<String>> {
    let mut buf = Vec::new();
    let mut intr = false;
    let deadline = Instant::now() + timeout;
    let mut intr_flag = interrupted;

    loop {
        let mut byte = [0u8; 1];
        match reader.read(&mut byte) {
            Ok(0) => {
                if buf.is_empty() {
                    return Ok(None);
                }
                break;
            }
            Ok(_) => {
                if buf.len() >= READLN_MAX_LEN {
                    return Err(VlcError::Generic("RTSP header line exceeds 64 KiB".into()));
                }
                buf.push(byte[0]);
                if byte[0] == b'\n' {
                    break;
                }
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => {
                intr = true;
                if let Some(flag) = intr_flag.as_mut() {
                    **flag = true;
                }
                if Instant::now() >= deadline {
                    return Err(VlcError::Timeout);
                }
            }
            Err(e)
                if intr
                    && (e.kind() == ErrorKind::WouldBlock || e.kind() == ErrorKind::TimedOut) =>
            {
                if Instant::now() >= deadline {
                    return Err(VlcError::Timeout);
                }
            }
            Err(e) => {
                return Err(VlcError::Io(format!("read error: {e}")));
            }
        }
    }

    if buf.last() == Some(&b'\n') {
        buf.pop();
    }
    if buf.last() == Some(&b'\r') {
        buf.pop();
    }

    let line = String::from_utf8_lossy(&buf).into_owned();
    Ok(Some(line))
}

/// Parses an RTSP response from any `Read` source (`rtsp_handle`).
pub fn rtsp_handle_reader<R: Read>(
    state: &mut SatipState,
    reader: &mut BufReader<R>,
    mut interrupted: Option<&mut bool>,
) -> VlcResult<RtspResult> {
    let mut rtsp_code: u16 = 0;
    let mut have_header = false;
    let mut content_length: usize = 0;

    while !have_header {
        let mut local_intr = false;
        let line_opt = read_line_timeout(
            reader,
            Duration::from_millis(RTSP_READLN_TIMEOUT_MS),
            Some(&mut local_intr),
        )?;
        if local_intr {
            if let Some(flag) = interrupted.as_mut() {
                **flag = true;
            }
        }
        let Some(line) = line_opt else {
            break;
        };

        if let Some(rest) = line.strip_prefix("RTSP/1.0 ") {
            let parsed = atoi_prefix(rest);
            if parsed > 0 && parsed <= u16::MAX as i32 {
                rtsp_code = parsed as u16;
            }
        } else if let Some(rest) = line.strip_prefix("Content-Base:") {
            state.content_base = Some(rest.trim_start_matches(' ').to_string());
        } else if let Some(rest) = line.strip_prefix("Content-Length:") {
            let val = rest.trim_start_matches(' ');
            let parsed = atoi_prefix(val);
            if parsed > 0 {
                content_length = parsed as usize;
            }
        } else if let Some(rest) = line.strip_prefix("Session:") {
            let val = rest.trim_start_matches(' ');
            state.parse_session(val);
        } else if let Some(rest) = line.strip_prefix("Transport:") {
            let val = rest.trim_start_matches(' ');
            state.parse_transport(val)?;
        } else if let Some(rest) = line.strip_prefix("com.ses.streamID:") {
            let val = rest.trim_start_matches(' ');
            let parsed = atoi_prefix(val);
            if parsed >= 0 && parsed <= u16::MAX as i32 {
                state.stream_id = parsed as u16;
            }
        } else if line.is_empty() {
            have_header = true;
        }
    }

    let mut discard = [0u8; 512];
    let mut remaining = content_length;
    while remaining > 0 {
        let to_read = remaining.min(discard.len());
        match reader.read(&mut discard[..to_read]) {
            Ok(0) => break,
            Ok(n) => remaining -= n,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(VlcError::Io(format!("RTSP body discard error: {e}"))),
        }
    }

    Ok(RtspResult::from_code(rtsp_code))
}

fn rtsp_handle_stream(
    state: &mut SatipState,
    stream: &mut TcpStream,
    interrupted: Option<&mut bool>,
) -> VlcResult<RtspResult> {
    let cloned = stream
        .try_clone()
        .map_err(|e| VlcError::Io(format!("failed to clone TCP stream: {e}")))?;
    let mut reader = BufReader::new(cloned);
    rtsp_handle_reader(state, &mut reader, interrupted)
}

fn write_all_rtsp(stream: &mut TcpStream, data: &[u8]) -> VlcResult<()> {
    stream
        .write_all(data)
        .map_err(|e| VlcError::Io(format!("RTSP write failed: {e}")))
}

fn send_teardown(state: &mut SatipState, stream: &mut TcpStream) -> VlcResult<()> {
    if state.session_id.is_empty() {
        return Ok(());
    }

    let msg = state.format_teardown_request()?;
    let _ = stream.set_write_timeout(Some(Duration::from_millis(RTSP_TEARDOWN_TIMEOUT_MS)));
    write_all_rtsp(stream, msg.as_bytes())?;

    let res = rtsp_handle_stream(state, stream, None)?;
    if !res.is_ok() {
        return Err(VlcError::Generic(format!(
            "Failed to teardown RTSP session (status {})",
            res.code()
        )));
    }

    // Drain any trailing empty bytes sent by certain SAT>IP servers after TEARDOWN.
    let _ = stream.set_nonblocking(true);
    let mut discard = [0u8; 32];
    while let Ok(n) = stream.read(&mut discard) {
        if n == 0 {
            break;
        }
    }
    let _ = stream.set_nonblocking(false);

    thread::sleep(Duration::from_millis(TEARDOWN_COMPAT_SLEEP_MS as u64));
    Ok(())
}

/// Binds two adjacent UDP ports (even for RTP, odd for RTCP) starting from a randomized offset.
pub fn bind_adjacent_udp_ports() -> VlcResult<(UdpSocket, UdpSocket, u16)> {
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u8(1);
    let rnd = (hasher.finish() & 0xff) as u16;
    let mut port = 9000 + (rnd * 2);

    loop {
        let rtp_addr = SocketAddr::from(([0, 0, 0, 0], port));
        match UdpSocket::bind(rtp_addr) {
            Ok(rtp_sock) => {
                let rtcp_addr = SocketAddr::from(([0, 0, 0, 0], port + 1));
                match UdpSocket::bind(rtcp_addr) {
                    Ok(rtcp_sock) => return Ok((rtp_sock, rtcp_sock, port)),
                    Err(_) => {
                        drop(rtp_sock);
                    }
                }
            }
            Err(_) => {}
        }

        if port >= 65534 {
            return Err(VlcError::Generic(
                "Could not open two adjacent ports for RTP and RTCP data".into(),
            ));
        }
        port += 2;
    }
}

/// Processes a single raw RTP datagram, validating sequence and stripping the 12-byte RTP header.
pub fn process_rtp_packet(state: &mut SatipState, packet: &[u8]) -> VlcResult<VlcFrame> {
    state.check_rtp_seq(packet)?;
    Ok(VlcFrame::new(packet[RTP_HEADER_SIZE..].to_vec()))
}

fn satip_worker_loop(
    mut state: SatipState,
    mut tcp_stream: TcpStream,
    udp_socket: UdpSocket,
    queue: Arc<SatipQueue>,
    stop_flag: Arc<AtomicBool>,
) {
    let recv_timeout = Duration::from_micros(RECV_TIMEOUT.max(0) as u64);
    let mut last_recv = Instant::now();
    let mut next_keepalive = Instant::now() + Duration::from_secs(state.keepalive_interval);
    let mut buf = [0u8; RTSP_RECEIVE_BUFFER];

    while !stop_flag.load(Ordering::Relaxed) && last_recv.elapsed() < recv_timeout {
        match udp_socket.recv(&mut buf) {
            Ok(len) if len >= RTP_HEADER_SIZE => {
                if let Ok(frame) = process_rtp_packet(&mut state, &buf[..len]) {
                    last_recv = Instant::now();
                    queue.enqueue(frame);
                }
            }
            Ok(_) => {}
            Err(e)
                if e.kind() == ErrorKind::WouldBlock
                    || e.kind() == ErrorKind::TimedOut
                    || e.kind() == ErrorKind::Interrupted => {}
            Err(_) => break,
        }

        if state.keepalive_interval > 0 && Instant::now() > next_keepalive {
            if let Ok(req) = state.format_options_request() {
                if write_all_rtsp(&mut tcp_stream, req.as_bytes()).is_ok() {
                    let _ = rtsp_handle_stream(&mut state, &mut tcp_stream, None);
                }
            }
            next_keepalive = Instant::now() + Duration::from_secs(state.keepalive_interval);
        }
    }

    queue.kill();
}

fn truncate_ascii_or_utf8(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

fn atoi_prefix(s: &str) -> i32 {
    let trimmed = s.trim_start();
    let mut end = 0;
    for (idx, ch) in trimmed.char_indices() {
        if idx == 0 && (ch == '+' || ch == '-') {
            end = idx + ch.len_utf8();
        } else if ch.is_ascii_digit() {
            end = idx + ch.len_utf8();
        } else {
            break;
        }
    }
    if end == 0 {
        return 0;
    }
    trimmed[..end].parse::<i32>().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_url_parsing_and_setup_url_rewrite() {
        let parsed = ParsedSatipUrl::parse("SATIP://sat.ip/?src=1&freq=11494&POL=H");
        assert_eq!(parsed.protocol.as_deref(), Some("satip"));
        assert_eq!(parsed.host.as_deref(), Some("sat.ip"));
        assert_eq!(parsed.port, RTSP_DEFAULT_PORT);
        assert_eq!(parsed.path_and_query, "/?src=1&freq=11494&pol=h");

        let setup_url = build_setup_url(&parsed, "192.168.1.50").unwrap();
        assert_eq!(
            setup_url,
            "rtsp://192.168.1.50:554/?src=1&freq=11494&pol=h"
        );
    }

    #[test]
    fn test_parse_session_and_transport() {
        let mut state = SatipState::default();
        state.parse_session("1234567890ABCDEF;timeout=60");
        assert_eq!(state.session_id, "1234567890ABCDEF");
        assert_eq!(state.keepalive_interval, 55);

        state.parse_session("short;timeout=4");
        assert_eq!(state.session_id, "short");
        assert_eq!(state.keepalive_interval, 1);

        assert!(state.parse_transport("RTP/AVP;unicast;client_port=9000-9001").is_ok());
        assert_eq!(state.udp_port, 0);

        assert!(
            state
                .parse_transport("RTP/AVP;multicast;destination=239.255.0.1;port=5004-5005")
                .is_ok()
        );
        assert_eq!(state.udp_address, "239.255.0.1");
        assert_eq!(state.udp_port, 5004);

        assert!(state.parse_transport("HTTP/1.1;multicast").is_err());
        assert!(parse_port("70000").is_err());
    }

    #[test]
    fn test_rtp_sequence_validation_and_payload_strip() {
        let mut state = SatipState::default();
        let make_pkt = |seq: u16, payload: &[u8]| -> Vec<u8> {
            let mut pkt = vec![0x80, 0x21, (seq >> 8) as u8, (seq & 0xff) as u8];
            pkt.extend_from_slice(&[0u8; 8]);
            pkt.extend_from_slice(payload);
            pkt
        };

        let f1 = process_rtp_packet(&mut state, &make_pkt(10, b"ts1")).unwrap();
        assert_eq!(f1.data, b"ts1");
        assert!(process_rtp_packet(&mut state, &make_pkt(10, b"dup")).is_err());
        assert!(process_rtp_packet(&mut state, &make_pkt(9, b"ooo")).is_err());

        // Gap jumps from 10 -> 15 and still succeeds.
        let f2 = process_rtp_packet(&mut state, &make_pkt(15, b"gap")).unwrap();
        assert_eq!(f2.data, b"gap");

        // Wrap-around from 65535 -> 0 succeeds.
        state.last_seq_nr = u16::MAX;
        let f3 = process_rtp_packet(&mut state, &make_pkt(0, b"wrap")).unwrap();
        assert_eq!(f3.data, b"wrap");
    }

    #[test]
    fn test_rtsp_handle_reader_parses_headers_and_body() {
        let raw = b"RTSP/1.0 200 OK\r\n\
CSeq: 0\r\n\
Content-Base: rtsp://192.168.1.50:554/\r\n\
Session: ABCDEF01;timeout=45\r\n\
Transport: RTP/AVP;multicast;destination=239.1.2.3;port=5500-5501\r\n\
com.ses.streamID: 7\r\n\
Content-Length: 4\r\n\
\r\n\
BODY";

        let mut reader = BufReader::new(Cursor::new(&raw[..]));
        let mut state = SatipState::default();
        let res = rtsp_handle_reader(&mut state, &mut reader, None).unwrap();

        assert_eq!(res, RtspResult::Ok);
        assert_eq!(state.content_base.as_deref(), Some("rtsp://192.168.1.50:554/"));
        assert_eq!(state.session_id, "ABCDEF01");
        assert_eq!(state.keepalive_interval, 40);
        assert_eq!(state.udp_address, "239.1.2.3");
        assert_eq!(state.udp_port, 5500);
        assert_eq!(state.stream_id, 7);

        let mut leftover = Vec::new();
        reader.read_to_end(&mut leftover).unwrap();
        assert!(leftover.is_empty());
    }

    #[test]
    fn test_queue_and_stream_control() {
        let queue = SatipQueue::new();
        queue.enqueue(VlcFrame::new(vec![0x47, 0x00, 0x11, 0x10]));
        let popped = queue.dequeue_killable().unwrap();
        assert_eq!(popped.data, vec![0x47, 0x00, 0x11, 0x10]);

        queue.kill();
        assert!(queue.is_killed());
        assert!(queue.dequeue_killable().is_none());

        let cfg = SatipConfig {
            multicast: false,
            host: "192.168.1.50".into(),
            live_caching_ms: 300,
        };
        assert_eq!(
            satip_control(&cfg, StreamQuery::CanSeek).unwrap(),
            StreamQueryResult::Bool(false)
        );
        assert_eq!(
            satip_control(&cfg, StreamQuery::GetPtsDelay).unwrap(),
            StreamQueryResult::Tick(vlc_tick_from_ms(300))
        );
        assert!(satip_control(&cfg, StreamQuery::Other(999)).is_err());
    }
}
