//! Pure-Rust port of `videolan/vlc` `modules/stream_out/rtsp.c`.
//!
//! Upstream provenance:
//! - File: `modules/stream_out/rtsp.c` (and declarations in `modules/stream_out/rtp.h`)
//! - Copyright (C) 2003-2004, 2010 VLC authors and VideoLAN
//! - Copyright (C) 2007 Rémi Denis-Courmont
//! - Authors: Laurent Aimar, Pierre Ynard
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements RTSP server session/track management and request handling
//! (`DESCRIBE`, `SETUP`, `PLAY`, `PAUSE`, `GET_PARAMETER`, `TEARDOWN`) for the
//! RTP stream output module.

use std::sync::Mutex;

use crate::prelude::*;

/// Maximum RTSP track index (`if (rtsp->track_id > 999)` in `RtspAddId`).
pub const MAX_TRACK_ID: u32 = 999;

/// Length of `"/trackID=999"` (`TRACK_PATH_SIZE`).
pub const TRACK_PATH_SIZE: usize = "/trackID=999".len();

/// Default RTP client/multicast base port from RFC 3551.
pub const DEFAULT_RTP_PORT: u16 = 5004;

/// Server product string reported in the RTSP `Server` header.
pub const VLC_SERVER_BANNER: &str = "VLC/4.0.0";

/// HTTP/RTSP wire protocol classification (`HTTPD_PROTO_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtspProto {
    Rtsp,
    Http,
    Other(u16),
}

/// RTSP/HTTPD message type (`HTTPD_MSG_*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RtspMethod {
    Describe,
    Setup,
    Play,
    Pause,
    GetParameter,
    Teardown,
    Answer,
    Other(String),
}

/// Representation of an RTSP request or response (`httpd_message_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtspMessage {
    pub proto: RtspProto,
    pub version: u32,
    pub msg_type: RtspMethod,
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Default for RtspMessage {
    fn default() -> Self {
        Self {
            proto: RtspProto::Rtsp,
            version: 0,
            msg_type: RtspMethod::Answer,
            status: 0,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }
}

impl RtspMessage {
    /// Creates a new RTSP request message.
    pub fn request(method: RtspMethod) -> Self {
        Self {
            proto: RtspProto::Rtsp,
            version: 0,
            msg_type: method,
            status: 0,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    /// Creates an empty RTSP answer message.
    pub fn answer() -> Self {
        Self {
            proto: RtspProto::Rtsp,
            version: 0,
            msg_type: RtspMethod::Answer,
            status: 0,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    /// Case-insensitive header lookup (`httpd_MsgGet`).
    pub fn get_header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Appends a header (`httpd_MsgAdd`).
    pub fn add_header(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.headers.push((name.into(), value.into()));
    }
}

/// Connection endpoint metadata for an RTSP client (`httpd_client_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtspClientInfo {
    pub client_ip: String,
    pub server_ip: String,
    pub server_port: u16,
}

impl RtspClientInfo {
    pub fn new(
        client_ip: impl Into<String>,
        server_ip: impl Into<String>,
        server_port: u16,
    ) -> Self {
        Self {
            client_ip: client_ip.into(),
            server_ip: server_ip.into(),
            server_port,
        }
    }
}

/// Registered media track descriptor (`rtsp_stream_id_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtspStreamId {
    pub handle: u64,
    pub sout_id: Option<u64>,
    pub url_path: String,
    pub track_id: u32,
    pub ssrc: u32,
    pub clock_rate: u32,
    pub mcast_fd: Option<i32>,
}

/// Per-session unicast track state (`rtsp_strack_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtspStrack {
    pub stream_id_handle: u64,
    pub track_id: u32,
    pub clock_rate: u32,
    pub sout_id: Option<u64>,
    pub setup_fd: Option<i32>,
    pub rtp_fd: Option<i32>,
    pub ssrc: u32,
    pub seq_init: u16,
}

/// Unicast RTSP client session (`rtsp_session_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtspSession {
    pub id: u64,
    pub last_seen: VlcTick,
    pub tracks: Vec<RtspStrack>,
}

/// Platform/RTP backend hooks required by the RTSP handler.
pub trait RtspBackend {
    /// Current monotonic clock tick (`vlc_tick_now`).
    fn now_ticks(&self) -> VlcTick;

    /// Current UTC Unix timestamp in seconds (`time`).
    fn unix_timestamp_secs(&self) -> i64;

    /// Inherited `ttl` stream-output option (`var_InheritInteger(owner, "ttl")`).
    fn inherit_ttl(&self) -> i32 {
        1
    }

    /// Resolves client IP (`httpd_ClientIP`).
    fn client_ip(&self, client: &RtspClientInfo) -> Option<String> {
        Some(client.client_ip.clone())
    }

    /// Resolves server IP and port (`httpd_ServerIP`).
    fn server_ip(&self, client: &RtspClientInfo) -> Option<(String, u16)> {
        Some((client.server_ip.clone(), client.server_port))
    }

    /// Generates SDP payload for `DESCRIBE` (`SDPGenerate`).
    fn sdp_generate(&mut self, control_url: &str) -> Option<String>;

    /// Opens a connected UDP socket (`net_ConnectDgram` + `net_GetSockAddress`).
    /// Returns `(fd, local_src_ip, local_src_port)`.
    fn net_connect_dgram(&mut self, host: &str, port: u16) -> Option<(i32, String, u16)>;

    /// Queries multicast peer destination `(dst_ip, dst_port)` (`net_GetPeerAddress`).
    fn net_get_peer_address(&self, fd: i32) -> Option<(String, u16)>;

    /// Closes a network socket (`net_Close`).
    fn net_close(&mut self, fd: i32);

    /// Duplicates a setup socket for RTP output (`dup_socket`).
    fn dup_socket(&mut self, fd: i32) -> Option<i32>;

    /// Attaches an RTP sink and returns its initial sequence number (`rtp_add_sink`).
    fn rtp_add_sink(&mut self, sout_id: u64, fd: i32, rtcp_mux: bool) -> u16;

    /// Detaches an RTP sink (`rtp_del_sink`).
    fn rtp_del_sink(&mut self, sout_id: u64, fd: i32);

    /// Reads the current RTP sequence number (`rtp_get_seq`).
    fn rtp_get_seq(&self, sout_id: u64) -> u16;

    /// Reads current RTP timestamp and NPT `(ts, npt)` (`rtp_get_ts`).
    fn rtp_get_ts(&self, sout_id: Option<u64>) -> (VlcTick, VlcTick);

    /// Converts a VLC tick timestamp into a 32-bit RTP timestamp (`rtp_compute_ts`).
    fn rtp_compute_ts(&self, clock_rate: u32, pts: VlcTick) -> u32;
}

#[derive(Debug)]
struct RtspStreamInner {
    path: String,
    user: Option<String>,
    pwd: Option<String>,
    next_track_id: u32,
    next_id_handle: u64,
    ids: Vec<RtspStreamId>,
    sessions: Vec<RtspSession>,
    timeout: VlcTick,
    next_timer_deadline: Option<VlcTick>,
    rng_state: u64,
}

/// RTSP server stream state (`rtsp_stream_t`).
#[derive(Debug)]
pub struct RtspStream {
    inner: Mutex<RtspStreamInner>,
}

/// Configuration for [`RtspStream::setup`].
#[derive(Debug, Clone, Default)]
pub struct RtspConfig {
    pub path: Option<String>,
    pub timeout_sec: i64,
    pub user: Option<String>,
    pub pwd: Option<String>,
    pub rng_seed: Option<u64>,
}

impl RtspStream {
    /// Creates and initializes an RTSP stream controller (`RtspSetup`).
    pub fn setup(config: RtspConfig) -> Self {
        let timeout = vlc_tick_from_sec(config.timeout_sec.max(0));
        let path = match config.path {
            Some(p) if !p.is_empty() => p,
            Some(p) => p,
            None => "/".to_string(),
        };
        let rng_state = config.rng_seed.unwrap_or(0x9E37_79B9_7F4A_7C15);

        Self {
            inner: Mutex::new(RtspStreamInner {
                path,
                user: config.user,
                pwd: config.pwd,
                next_track_id: 0,
                next_id_handle: 1,
                ids: Vec::new(),
                sessions: Vec::new(),
                timeout,
                next_timer_deadline: None,
                rng_state: if rng_state == 0 {
                    0x9E37_79B9_7F4A_7C15
                } else {
                    rng_state
                },
            }),
        }
    }

    /// Returns the configured RTSP base path.
    pub fn path(&self) -> String {
        self.lock_inner().path.clone()
    }

    /// Returns configured HTTP/RTSP authentication credentials, if any.
    pub fn credentials(&self) -> (Option<String>, Option<String>) {
        let inner = self.lock_inner();
        (inner.user.clone(), inner.pwd.clone())
    }

    /// Returns the currently scheduled session-timeout timer deadline, if armed.
    pub fn timer_deadline(&self) -> Option<VlcTick> {
        self.lock_inner().next_timer_deadline
    }

    /// Returns the number of active unicast sessions.
    pub fn session_count(&self) -> usize {
        self.lock_inner().sessions.len()
    }

    /// Returns the number of registered track IDs.
    pub fn track_id_count(&self) -> usize {
        self.lock_inner().ids.len()
    }

    /// Tears down all active sessions and tracks (`RtspUnsetup`).
    pub fn unsetup(&self, backend: &mut dyn RtspBackend) {
        let mut inner = self.lock_inner();
        let sessions = std::mem::take(&mut inner.sessions);
        for mut ses in sessions {
            close_session_tracks(&mut ses, backend);
        }
        inner.ids.clear();
        inner.next_timer_deadline = None;
    }

    /// Registers a new media track on the RTSP stream (`RtspAddId`).
    pub fn add_id(
        &self,
        sout_id: Option<u64>,
        ssrc: u32,
        clock_rate: u32,
        mcast_fd: Option<i32>,
    ) -> VlcResult<RtspStreamId> {
        let mut inner = self.lock_inner();
        if inner.next_track_id > MAX_TRACK_ID {
            return Err(VlcError::Generic("RTSP: too many IDs!".to_string()));
        }

        let track_id = inner.next_track_id;
        let handle = inner.next_id_handle;
        let url_path = rtsp_append_track_path(track_id, &inner.path);

        let id = RtspStreamId {
            handle,
            sout_id,
            url_path,
            track_id,
            ssrc,
            clock_rate,
            mcast_fd,
        };

        inner.next_track_id += 1;
        inner.next_id_handle += 1;
        inner.ids.push(id.clone());
        Ok(id)
    }

    /// Unregisters a track ID and closes matching tracks across all sessions (`RtspDelId`).
    pub fn del_id(&self, stream_id_handle: u64, backend: &mut dyn RtspBackend) {
        let mut inner = self.lock_inner();
        inner.ids.retain(|id| id.handle != stream_id_handle);
        for ses in &mut inner.sessions {
            let mut idx = 0;
            while idx < ses.tracks.len() {
                if ses.tracks[idx].stream_id_handle == stream_id_handle {
                    rtsp_track_close(&mut ses.tracks[idx], backend);
                    ses.tracks.remove(idx);
                } else {
                    idx += 1;
                }
            }
        }
    }

    /// Expires stale sessions whose `last_seen + timeout < now` (`RtspTimeOut`).
    pub fn expire_timeouts(&self, now: VlcTick, backend: &mut dyn RtspBackend) {
        let mut inner = self.lock_inner();
        if inner.timeout == 0 {
            return;
        }
        let timeout = inner.timeout;
        let mut i = inner.sessions.len();
        while i > 0 {
            i -= 1;
            if inner.sessions[i].last_seen.saturating_add(timeout) < now {
                let mut ses = inner.sessions.remove(i);
                close_session_tracks(&mut ses, backend);
            }
        }
        update_timer_locked(&mut inner);
    }

    /// Aggregate RTSP callback (`RtspCallback`, `id = None`).
    pub fn callback(
        &self,
        client: &RtspClientInfo,
        query: &RtspMessage,
        backend: &mut dyn RtspBackend,
    ) -> VlcResult<RtspMessage> {
        self.handle_request(None, client, query, backend)
    }

    /// Non-aggregate RTSP callback (`RtspCallbackId`, `id = Some(stream_id_handle)`).
    pub fn callback_id(
        &self,
        stream_id_handle: u64,
        client: &RtspClientInfo,
        query: &RtspMessage,
        backend: &mut dyn RtspBackend,
    ) -> VlcResult<RtspMessage> {
        let id = {
            let inner = self.lock_inner();
            inner
                .ids
                .iter()
                .find(|entry| entry.handle == stream_id_handle)
                .cloned()
        };
        let Some(id) = id else {
            return Err(VlcError::NotFound(format!(
                "RTSP stream id {stream_id_handle} not found"
            )));
        };
        self.handle_request(Some(&id), client, query, backend)
    }

    /// Core RTSP request dispatcher (`RtspHandler`).
    pub fn handle_request(
        &self,
        id: Option<&RtspStreamId>,
        client: &RtspClientInfo,
        query: &RtspMessage,
        backend: &mut dyn RtspBackend,
    ) -> VlcResult<RtspMessage> {
        let base_path = self.lock_inner().path.clone();
        let control = build_control_url(client, &base_path, backend);

        let mut answer = RtspMessage {
            proto: RtspProto::Rtsp,
            version: 0,
            msg_type: RtspMethod::Answer,
            status: 0,
            headers: Vec::new(),
            body: Vec::new(),
        };

        answer.add_header("Server", VLC_SERVER_BANNER);
        answer.add_header("Date", format_rfc1123_gmt(backend.unix_timestamp_secs()));

        let mut session_hdr: Option<String> = None;

        if query.proto != RtspProto::Rtsp {
            answer.status = 505;
        } else if let Some(req_hdr) = query.get_header("Require") {
            answer.status = 551;
            answer.add_header("Unsupported", req_hdr);
        } else {
            match &query.msg_type {
                RtspMethod::Describe => {
                    if id.is_some() {
                        answer.status = 460;
                    } else {
                        answer.status = 200;
                        answer.add_header("Content-Type", "application/sdp");
                        answer.add_header("Content-Base", &control);
                        if let Some(sdp) = backend.sdp_generate(&control) {
                            answer.body = sdp.into_bytes();
                        } else {
                            answer.status = 500;
                        }
                    }
                }

                RtspMethod::Setup => {
                    let Some(track_id_obj) = id else {
                        answer.status = 459;
                        return Ok(finalize_answer(
                            answer,
                            session_hdr.as_deref(),
                            self.lock_inner().timeout,
                            query,
                        ));
                    };

                    session_hdr = query.get_header("Session").map(ToString::to_string);
                    answer.status = 461;

                    let mut tpt_opt = query.get_header("Transport");
                    while let Some(tpt_raw) = tpt_opt {
                        tpt_opt = transport_next(tpt_raw);

                        let Some(parsed) = parse_transport_choice(tpt_raw) else {
                            if let Some(bad_status) = transport_choice_forbidden(tpt_raw) {
                                answer.status = bad_status;
                            }
                            continue;
                        };
                        if let Some(bad_status) = parsed.override_status {
                            answer.status = bad_status;
                            continue;
                        }

                        if parsed.multicast {
                            let Some(mcast_fd) = track_id_obj.mcast_fd else {
                                continue;
                            };
                            let Some((dst, dport)) = backend.net_get_peer_address(mcast_fd) else {
                                continue;
                            };
                            if parsed.multicast_port_set
                                && (u32::from(dport) != parsed.mloport
                                    || u32::from(dport) + 1 != parsed.mhiport)
                            {
                                answer.status = 551;
                                continue;
                            }

                            let mut ttl = backend.inherit_ttl();
                            if ttl <= 0 {
                                ttl = 1;
                            }

                            if session_hdr.is_none() {
                                let dummy = self.lock_inner().next_mrand48();
                                session_hdr = Some(format!("{dummy}"));
                            }

                            answer.status = 200;
                            answer.add_header(
                                "Transport",
                                format!(
                                    "RTP/AVP/UDP;destination={dst};port={dport}-{};ttl={ttl};mode=play",
                                    dport + 1
                                ),
                            );
                        } else {
                            let Some(cip) = backend.client_ip(client) else {
                                answer.status = 500;
                                continue;
                            };
                            let Ok(loport_u16) = u16::try_from(parsed.loport) else {
                                answer.status = 461;
                                continue;
                            };
                            let Some((fd, mut src, sport)) =
                                backend.net_connect_dgram(&cip, loport_u16)
                            else {
                                answer.status = 500;
                                continue;
                            };

                            let ssrc = {
                                let mut inner = self.lock_inner();
                                let now = backend.now_ticks();

                                let ses_idx = if let Some(ref existing) = session_hdr {
                                    match find_session_index(&inner.sessions, existing) {
                                        Some(idx) => idx,
                                        None => {
                                            answer.status = 454;
                                            drop(inner);
                                            backend.net_close(fd);
                                            continue;
                                        }
                                    }
                                } else {
                                    let idx = create_session_locked(&mut inner);
                                    session_hdr = Some(format!("{:x}", inner.sessions[idx].id));
                                    idx
                                };

                                mark_session_alive_locked(&mut inner, ses_idx, now);

                                let tr_idx = inner.sessions[ses_idx]
                                    .tracks
                                    .iter()
                                    .position(|tr| tr.stream_id_handle == track_id_obj.handle);

                                match tr_idx {
                                    None => {
                                        let ssrc = track_id_obj.ssrc;
                                        inner.sessions[ses_idx].tracks.push(RtspStrack {
                                            stream_id_handle: track_id_obj.handle,
                                            track_id: track_id_obj.track_id,
                                            clock_rate: track_id_obj.clock_rate,
                                            sout_id: track_id_obj.sout_id,
                                            setup_fd: Some(fd),
                                            rtp_fd: None,
                                            ssrc,
                                            seq_init: 0,
                                        });
                                        Some(ssrc)
                                    }
                                    Some(idx)
                                        if inner.sessions[ses_idx].tracks[idx]
                                            .setup_fd
                                            .is_none() =>
                                    {
                                        let tr = &mut inner.sessions[ses_idx].tracks[idx];
                                        tr.setup_fd = Some(fd);
                                        Some(tr.ssrc)
                                    }
                                    Some(_) => {
                                        answer.status = 455;
                                        None
                                    }
                                }
                            };

                            let Some(ssrc) = ssrc else {
                                backend.net_close(fd);
                                break;
                            };

                            let srv_ip = backend
                                .server_ip(client)
                                .map(|(ip, _)| ip)
                                .unwrap_or_default();
                            if src != srv_ip {
                                if let Some(pos) = src.find('%') {
                                    src.truncate(pos);
                                }
                            } else {
                                src.clear();
                            }

                            let source_part = if src.is_empty() {
                                String::new()
                            } else {
                                format!(";source={src}")
                            };
                            answer.add_header(
                                "Transport",
                                format!(
                                    "RTP/AVP/UDP;unicast{source_part};client_port={}-{};server_port={}-{};ssrc={ssrc:08X};mode=play",
                                    parsed.loport,
                                    parsed.loport + 1,
                                    sport,
                                    sport.saturating_add(1),
                                ),
                            );
                            answer.status = 200;
                        }
                        break;
                    }
                }

                RtspMethod::Play => {
                    answer.status = 200;
                    session_hdr = query.get_header("Session").map(ToString::to_string);

                    let mut range_err = false;
                    if let Some(range) = query.get_header("Range") {
                        if let Some(after_npt) = range.strip_prefix("npt=") {
                            let start = parse_npt(after_npt);
                            let end = match range.find('-') {
                                Some(pos) if pos + 1 < range.len() => {
                                    parse_npt(&range[pos + 1..])
                                }
                                _ => -1,
                            };
                            if end >= 0 && end < start {
                                answer.status = 457;
                                range_err = true;
                            } else if start > 0 || end >= 0 {
                                answer.status = 456;
                                range_err = true;
                            }
                        } else {
                            answer.status = 501;
                            range_err = true;
                        }
                    }

                    if !range_err {
                        let mut found_ses = false;
                        let mut npt_val: VlcTick = 0;

                        {
                            let mut inner = self.lock_inner();
                            if let Some(ses_idx) = session_hdr
                                .as_deref()
                                .and_then(|s| find_session_index(&inner.sessions, s))
                            {
                                found_ses = true;
                                let now = backend.now_ticks();
                                mark_session_alive_locked(&mut inner, ses_idx, now);

                                let (ts, npt) = backend.rtp_get_ts(None);
                                npt_val = npt;

                                let mut rtp_info_parts = Vec::new();
                                for tr in &mut inner.sessions[ses_idx].tracks {
                                    if id.is_none_or(|target| target.handle == tr.stream_id_handle)
                                    {
                                        let Some(setup_fd) = tr.setup_fd else {
                                            continue;
                                        };
                                        let seq = if tr.rtp_fd.is_none() {
                                            if let Some(sout_id) = tr.sout_id {
                                                let Some(dup_fd) = backend.dup_socket(setup_fd)
                                                else {
                                                    continue;
                                                };
                                                tr.rtp_fd = Some(dup_fd);
                                                backend.rtp_add_sink(sout_id, dup_fd, false)
                                            } else {
                                                tr.seq_init
                                            }
                                        } else if let Some(sout_id) = tr.sout_id {
                                            backend.rtp_get_seq(sout_id)
                                        } else {
                                            tr.seq_init
                                        };

                                        let url = rtsp_append_track_path(tr.track_id, &control);
                                        let rtptime = backend.rtp_compute_ts(tr.clock_rate, ts);
                                        rtp_info_parts.push(format!(
                                            "url={url};seq={seq};rtptime={rtptime}"
                                        ));
                                    }
                                }

                                if !rtp_info_parts.is_empty() {
                                    answer.add_header("RTP-Info", rtp_info_parts.join(", "));
                                }
                            }
                        }

                        if found_ses {
                            let f_npt = npt_val as f64 / CLOCK_FREQ as f64;
                            answer.add_header("Range", format!("npt={f_npt:.6}-"));
                        }

                        if query.get_header("Scale").is_some() {
                            answer.add_header("Scale", "1.");
                        }
                    }
                }

                RtspMethod::Pause => {
                    if let Some(track_id_obj) = id {
                        answer.status = 200;
                        session_hdr = query.get_header("Session").map(ToString::to_string);

                        let mut inner = self.lock_inner();
                        if let Some(ses_idx) = session_hdr
                            .as_deref()
                            .and_then(|s| find_session_index(&inner.sessions, s))
                        {
                            let mut found = false;
                            for tr in &mut inner.sessions[ses_idx].tracks {
                                if tr.stream_id_handle == track_id_obj.handle {
                                    if tr.setup_fd.is_none() {
                                        break;
                                    }
                                    found = true;
                                    if let Some(rfd) = tr.rtp_fd.take() {
                                        if let Some(sout_id) = tr.sout_id {
                                            backend.rtp_del_sink(sout_id, rfd);
                                        }
                                    }
                                    break;
                                }
                            }
                            if !found {
                                answer.status = 455;
                            }
                            let now = backend.now_ticks();
                            mark_session_alive_locked(&mut inner, ses_idx, now);
                        }
                    } else {
                        answer.status = 405;
                        answer.add_header("Allow", "DESCRIBE, TEARDOWN, PLAY, GET_PARAMETER");
                    }
                }

                RtspMethod::GetParameter => {
                    if !query.body.is_empty() {
                        answer.status = 451;
                    } else {
                        session_hdr = query.get_header("Session").map(ToString::to_string);
                        answer.status = 200;
                        let mut inner = self.lock_inner();
                        if let Some(ses_idx) = session_hdr
                            .as_deref()
                            .and_then(|s| find_session_index(&inner.sessions, s))
                        {
                            let now = backend.now_ticks();
                            mark_session_alive_locked(&mut inner, ses_idx, now);
                        }
                    }
                }

                RtspMethod::Teardown => {
                    answer.status = 200;
                    session_hdr = query.get_header("Session").map(ToString::to_string);

                    let mut inner = self.lock_inner();
                    if let Some(ses_idx) = session_hdr
                        .as_deref()
                        .and_then(|s| find_session_index(&inner.sessions, s))
                    {
                        if let Some(track_id_obj) = id {
                            let now = backend.now_ticks();
                            let tracks = &mut inner.sessions[ses_idx].tracks;
                            let mut idx = 0;
                            while idx < tracks.len() {
                                if tracks[idx].stream_id_handle == track_id_obj.handle {
                                    rtsp_track_close(&mut tracks[idx], backend);
                                    tracks.remove(idx);
                                } else {
                                    idx += 1;
                                }
                            }
                            mark_session_alive_locked(&mut inner, ses_idx, now);
                        } else {
                            let mut ses = inner.sessions.remove(ses_idx);
                            close_session_tracks(&mut ses, backend);
                            update_timer_locked(&mut inner);
                        }
                    }
                }

                RtspMethod::Answer | RtspMethod::Other(_) => {
                    return Err(VlcError::Generic("unsupported RTSP method".to_string()));
                }
            }
        }

        let timeout = self.lock_inner().timeout;
        Ok(finalize_answer(
            answer,
            session_hdr.as_deref(),
            timeout,
            query,
        ))
    }

    fn lock_inner(&self) -> std::sync::MutexGuard<'_, RtspStreamInner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl RtspStreamInner {
    fn next_rand_u64(&mut self) -> u64 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        if x == 0 {
            x = 0x9E37_79B9_7F4A_7C15;
        }
        self.rng_state = x;
        x
    }

    fn next_mrand48(&mut self) -> u32 {
        (self.next_rand_u64() >> 16) as u32
    }
}

/// Appends `/trackID=<n>` to a base RTSP path (`RtspAppendTrackPath`).
pub fn rtsp_append_track_path(track_id: u32, base: &str) -> String {
    let sep = if base.ends_with('/') { "" } else { "/" };
    format!("{base}{sep}trackID={track_id}")
}

/// Advances to the next comma-separated transport option (`transport_next`).
pub fn transport_next(str_in: &str) -> Option<&str> {
    let comma_pos = str_in.find(',')?;
    let rest = &str_in[comma_pos + 1..];
    let trimmed = rest.trim_start_matches(['\r', '\n', '\t', ' ']);
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

/// Advances to the next semicolon-separated transport parameter within the current
/// comma-delimited transport option (`parameter_next`).
pub fn parameter_next(str_in: &str) -> Option<&str> {
    for (idx, ch) in str_in.char_indices() {
        if ch == ',' {
            return None;
        }
        if ch == ';' {
            return Some(&str_in[idx + 1..]);
        }
    }
    None
}

/// Parses an RTSP Normal Play Time (`npt=`) value into VLC ticks (`ParseNPT`).
///
/// Supports `HH:MM:SS(.frac)` and `SS(.frac)` prefixes using `"C"` locale rules
/// (stopping before `-` or trailing delimiters just like `sscanf`). Returns `-1`
/// for negative or invalid inputs.
pub fn parse_npt(str_in: &str) -> VlcTick {
    let s = str_in.trim_start_matches(|c: char| c.is_ascii_whitespace());
    if s.is_empty() {
        return -1;
    }

    let sec = if let Some(hms_sec) = parse_hms_npt(s) {
        hms_sec
    } else if let Some((val, _)) = scan_float_prefix(s) {
        val
    } else {
        return -1;
    };

    if !sec.is_finite() || sec < 0.0 {
        -1
    } else {
        (sec * CLOCK_FREQ as f64) as VlcTick
    }
}

fn parse_hms_npt(s: &str) -> Option<f64> {
    let (hour, rest) = scan_uint_prefix(s)?;
    let rest = rest.strip_prefix(':')?;
    let (min, rest) = scan_uint_prefix(rest)?;
    let rest = rest.strip_prefix(':')?;
    let (sec, _) = scan_float_prefix(rest)?;
    Some((hour as f64 * 60.0 + min as f64) * 60.0 + sec)
}

fn scan_uint_prefix(s: &str) -> Option<(u64, &str)> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == start {
        return None;
    }
    let val = s[start..i].parse::<u64>().ok()?;
    Some((val, &s[i..]))
}

fn scan_float_prefix(s: &str) -> Option<(f64, usize)> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let num_start = i;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let mut has_digits = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        has_digits = true;
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            has_digits = true;
            i += 1;
        }
    }
    if !has_digits {
        return None;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let exp_pos = i;
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let exp_digits_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp_digits_start {
            i = exp_pos;
        }
    }
    let val = s[num_start..i].parse::<f64>().ok()?;
    Some((val, i))
}

#[derive(Debug, Clone, Copy)]
struct ParsedTransport {
    multicast: bool,
    multicast_port_set: bool,
    loport: u32,
    mloport: u32,
    mhiport: u32,
    override_status: Option<u16>,
}

fn transport_choice_forbidden(tpt: &str) -> Option<u16> {
    let mut cur = tpt.strip_prefix("RTP/AVP")?;
    if let Some(after_udp) = cur.strip_prefix("/UDP") {
        cur = after_udp;
    }
    if !cur.is_empty() && !cur.starts_with(';') && !cur.starts_with(',') {
        return None;
    }
    let mut opt = parameter_next(cur);
    while let Some(param) = opt {
        opt = parameter_next(param);
        let token = param.split([',', ';']).next().unwrap_or("");
        if token.starts_with("destination=") {
            return Some(403);
        }
    }
    None
}

fn parse_transport_choice(tpt: &str) -> Option<ParsedTransport> {
    let mut cur = tpt.strip_prefix("RTP/AVP")?;
    if let Some(after_udp) = cur.strip_prefix("/UDP") {
        cur = after_udp;
    }
    if !cur.is_empty() && !cur.starts_with(';') && !cur.starts_with(',') {
        return None;
    }

    let mut multicast = true;
    let mut unsupp = false;
    let mut multicast_port_set = false;
    let mut loport = u32::from(DEFAULT_RTP_PORT);
    let mut mloport = u32::from(DEFAULT_RTP_PORT);
    let mut mhiport = mloport + 1;
    let mut override_status = None;

    let mut opt = parameter_next(cur);
    while let Some(param) = opt {
        opt = parameter_next(param);
        if param.starts_with("multicast") {
            multicast = true;
        } else if param.starts_with("unicast") {
            multicast = false;
        } else if let Some((lo, _hi)) = parse_port_pair(param, "client_port=") {
            loport = lo;
        } else if let Some((lo, hi)) = parse_port_pair(param, "port=") {
            mloport = lo;
            mhiport = hi;
            multicast_port_set = true;
        } else if let Some(mode) = param.strip_prefix("mode=") {
            let mode_prefix_play = mode.get(..4).is_some_and(|m| m.eq_ignore_ascii_case("play"));
            let mode_prefix_quoted = mode
                .get(..6)
                .is_some_and(|m| m.eq_ignore_ascii_case("\"PLAY\""));
            if !mode_prefix_play && !mode_prefix_quoted {
                unsupp = true;
                break;
            }
        } else if param.starts_with("destination=") {
            override_status = Some(403);
            unsupp = true;
        } else {
            unsupp = true;
            break;
        }
    }

    if unsupp && override_status.is_none() {
        return None;
    }

    Some(ParsedTransport {
        multicast,
        multicast_port_set,
        loport,
        mloport,
        mhiport,
        override_status,
    })
}

fn parse_port_pair(param: &str, key: &str) -> Option<(u32, u32)> {
    let rest = param.strip_prefix(key)?;
    let (lo, after_lo) = scan_uint_prefix(rest)?;
    let after_dash = after_lo.strip_prefix('-')?;
    let (hi, _) = scan_uint_prefix(after_dash)?;
    Some((u32::try_from(lo).ok()?, u32::try_from(hi).ok()?))
}

fn finalize_answer(
    mut answer: RtspMessage,
    session: Option<&str>,
    timeout: VlcTick,
    query: &RtspMessage,
) -> RtspMessage {
    if let Some(ses) = session {
        if timeout != 0 {
            answer.add_header(
                "Session",
                format!("{ses};timeout={}", sec_from_vlc_tick(timeout)),
            );
        } else {
            answer.add_header("Session", ses);
        }
    }

    answer.add_header("Content-Length", answer.body.len().to_string());
    answer.add_header("Cache-Control", "no-cache");

    if let Some(cseq) = query.get_header("Cseq") {
        answer.add_header("Cseq", cseq);
    }
    if let Some(ts) = query.get_header("Timestamp") {
        answer.add_header("Timestamp", ts);
    }
    answer
}

fn build_control_url(
    client: &RtspClientInfo,
    path: &str,
    backend: &dyn RtspBackend,
) -> String {
    let (mut ip, port) = backend
        .server_ip(client)
        .unwrap_or_else(|| (client.server_ip.clone(), client.server_port));
    if let Some(pos) = ip.find('%') {
        ip.truncate(pos);
    }
    if ip.contains(':') {
        format!("rtsp://[{ip}]:{port}{path}")
    } else {
        format!("rtsp://{ip}:{port}{path}")
    }
}

/// Formats a UTC Unix timestamp in RFC 1123 GMT format (`Date` header).
pub fn format_rfc1123_gmt(unix_secs: i64) -> String {
    const WDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];

    let days = unix_secs.div_euclid(86_400);
    let secs_of_day = unix_secs.rem_euclid(86_400);

    let hour = secs_of_day / 3_600;
    let min = (secs_of_day % 3_600) / 60;
    let sec = secs_of_day % 60;

    // 1970-01-01 was a Thursday (index 4).
    let wday = (days + 4).rem_euclid(7) as usize;

    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }

    format!(
        "{}, {:02} {} {:04} {:02}:{:02}:{:02} GMT",
        WDAYS[wday],
        day,
        MONS[(month - 1) as usize],
        year,
        hour,
        min,
        sec
    )
}

fn find_session_index(sessions: &[RtspSession], name: &str) -> Option<usize> {
    let trimmed = name.strip_prefix("0x").or_else(|| name.strip_prefix("0X")).unwrap_or(name);
    if trimmed.is_empty() {
        return None;
    }
    let id = u64::from_str_radix(trimmed, 16).ok()?;
    sessions.iter().position(|s| s.id == id)
}

fn create_session_locked(inner: &mut RtspStreamInner) -> usize {
    let id = inner.next_rand_u64();
    inner.sessions.push(RtspSession {
        id,
        last_seen: 0,
        tracks: Vec::new(),
    });
    inner.sessions.len() - 1
}

fn mark_session_alive_locked(inner: &mut RtspStreamInner, ses_idx: usize, now: VlcTick) {
    if inner.timeout == 0 {
        return;
    }
    inner.sessions[ses_idx].last_seen = now;
    update_timer_locked(inner);
}

fn update_timer_locked(inner: &mut RtspStreamInner) {
    if inner.timeout == 0 {
        return;
    }
    let mut earliest: VlcTick = 0;
    for ses in &inner.sessions {
        if earliest == 0 || ses.last_seen < earliest {
            earliest = ses.last_seen;
        }
    }
    if earliest != 0 {
        inner.next_timer_deadline = Some(earliest.saturating_add(inner.timeout));
    } else {
        inner.next_timer_deadline = None;
    }
}

fn rtsp_track_close(tr: &mut RtspStrack, backend: &mut dyn RtspBackend) {
    if let Some(setup_fd) = tr.setup_fd.take() {
        if let Some(rtp_fd) = tr.rtp_fd.take() {
            if let Some(sout_id) = tr.sout_id {
                backend.rtp_del_sink(sout_id, rtp_fd);
            }
        }
        backend.net_close(setup_fd);
    }
}

fn close_session_tracks(ses: &mut RtspSession, backend: &mut dyn RtspBackend) {
    for tr in &mut ses.tracks {
        rtsp_track_close(tr, backend);
    }
    ses.tracks.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestBackend {
        now: VlcTick,
        unix_secs: i64,
        ttl: i32,
        next_fd: i32,
        closed_fds: Vec<i32>,
        added_sinks: Vec<(u64, i32)>,
        deleted_sinks: Vec<(u64, i32)>,
        sdp: Option<String>,
        mcast_peer: Option<(String, u16)>,
    }

    impl TestBackend {
        fn new() -> Self {
            Self {
                now: vlc_tick_from_sec(100),
                unix_secs: 0, // 1970-01-01 00:00:00 GMT (Thu)
                ttl: 16,
                next_fd: 10,
                closed_fds: Vec::new(),
                added_sinks: Vec::new(),
                deleted_sinks: Vec::new(),
                sdp: Some("v=0\r\ns=Test\r\n".to_string()),
                mcast_peer: Some(("239.0.0.1".to_string(), 5004)),
            }
        }
    }

    impl RtspBackend for TestBackend {
        fn now_ticks(&self) -> VlcTick {
            self.now
        }

        fn unix_timestamp_secs(&self) -> i64 {
            self.unix_secs
        }

        fn inherit_ttl(&self) -> i32 {
            self.ttl
        }

        fn sdp_generate(&mut self, _control_url: &str) -> Option<String> {
            self.sdp.clone()
        }

        fn net_connect_dgram(&mut self, _host: &str, _port: u16) -> Option<(i32, String, u16)> {
            let fd = self.next_fd;
            self.next_fd += 1;
            Some((fd, "127.0.0.1".to_string(), 40000))
        }

        fn net_get_peer_address(&self, _fd: i32) -> Option<(String, u16)> {
            self.mcast_peer.clone()
        }

        fn net_close(&mut self, fd: i32) {
            self.closed_fds.push(fd);
        }

        fn dup_socket(&mut self, _fd: i32) -> Option<i32> {
            let fd = self.next_fd;
            self.next_fd += 1;
            Some(fd)
        }

        fn rtp_add_sink(&mut self, sout_id: u64, fd: i32, _rtcp_mux: bool) -> u16 {
            self.added_sinks.push((sout_id, fd));
            1234
        }

        fn rtp_del_sink(&mut self, sout_id: u64, fd: i32) {
            self.deleted_sinks.push((sout_id, fd));
        }

        fn rtp_get_seq(&self, _sout_id: u64) -> u16 {
            1235
        }

        fn rtp_get_ts(&self, _sout_id: Option<u64>) -> (VlcTick, VlcTick) {
            (vlc_tick_from_sec(2), vlc_tick_from_sec(2))
        }

        fn rtp_compute_ts(&self, clock_rate: u32, pts: VlcTick) -> u32 {
            ((pts as u128 * u128::from(clock_rate)) / CLOCK_FREQ as u128) as u32
        }
    }

    #[test]
    fn test_npt_parsing_and_helpers() {
        assert_eq!(parse_npt("0"), 0);
        assert_eq!(parse_npt("0.5-10.0"), 500_000);
        assert_eq!(parse_npt("1:02:03.5"), vlc_tick_from_sec(3723) + 500_000);
        assert_eq!(parse_npt("-2.0"), -1);
        assert_eq!(parse_npt("invalid"), -1);

        assert_eq!(rtsp_append_track_path(0, "/live"), "/live/trackID=0");
        assert_eq!(rtsp_append_track_path(12, "/live/"), "/live/trackID=12");

        assert_eq!(
            transport_next("RTP/AVP;unicast, RTP/AVP;multicast"),
            Some("RTP/AVP;multicast")
        );
        assert_eq!(transport_next("RTP/AVP;unicast"), None);
        assert_eq!(parameter_next(";unicast;client_port=5000-5001,other"), Some("unicast;client_port=5000-5001,other"));
        assert_eq!(parameter_next("unicast,other"), None);

        assert_eq!(format_rfc1123_gmt(0), "Thu, 01 Jan 1970 00:00:00 GMT");
    }

    #[test]
    fn test_describe_and_method_guards() {
        let rtsp = RtspStream::setup(RtspConfig {
            path: Some("/stream".to_string()),
            timeout_sec: 60,
            ..Default::default()
        });
        let id = rtsp.add_id(Some(1), 0x1122_3344, 90_000, None).unwrap();
        let client = RtspClientInfo::new("192.168.1.50", "fe80::1%eth0", 8554);
        let mut backend = TestBackend::new();

        // DESCRIBE on aggregate URL succeeds with SDP and Content-Base.
        let mut desc = RtspMessage::request(RtspMethod::Describe);
        desc.add_header("Cseq", "1");
        let ans = rtsp.callback(&client, &desc, &mut backend).unwrap();
        assert_eq!(ans.status, 200);
        assert_eq!(ans.get_header("Content-Type"), Some("application/sdp"));
        assert_eq!(
            ans.get_header("Content-Base"),
            Some("rtsp://[fe80::1]:8554/stream")
        );
        assert_eq!(ans.get_header("Cseq"), Some("1"));
        assert_eq!(ans.body, b"v=0\r\ns=Test\r\n");

        // DESCRIBE on non-aggregate URL returns 460.
        let ans_non_agg = rtsp
            .callback_id(id.handle, &client, &desc, &mut backend)
            .unwrap();
        assert_eq!(ans_non_agg.status, 460);

        // SETUP on aggregate URL returns 459.
        let setup_agg = RtspMessage::request(RtspMethod::Setup);
        let ans_setup_agg = rtsp.callback(&client, &setup_agg, &mut backend).unwrap();
        assert_eq!(ans_setup_agg.status, 459);

        // PAUSE on aggregate URL returns 405 with Allow header.
        let pause_agg = RtspMessage::request(RtspMethod::Pause);
        let ans_pause = rtsp.callback(&client, &pause_agg, &mut backend).unwrap();
        assert_eq!(ans_pause.status, 405);
        assert_eq!(
            ans_pause.get_header("Allow"),
            Some("DESCRIBE, TEARDOWN, PLAY, GET_PARAMETER")
        );
    }

    #[test]
    fn test_unicast_setup_play_pause_teardown_and_timeout() {
        let rtsp = RtspStream::setup(RtspConfig {
            path: Some("/vod".to_string()),
            timeout_sec: 10,
            rng_seed: Some(0xDEAD_BEEF_CAFE_BABE),
            ..Default::default()
        });
        let id = rtsp.add_id(Some(42), 0xAABB_CCDD, 90_000, None).unwrap();
        let client = RtspClientInfo::new("10.0.0.2", "10.0.0.1", 554);
        let mut backend = TestBackend::new();

        // Unicast SETUP
        let mut setup = RtspMessage::request(RtspMethod::Setup);
        setup.add_header("Cseq", "2");
        setup.add_header("Transport", "RTP/AVP/UDP;unicast;client_port=6000-6001");
        let setup_ans = rtsp
            .callback_id(id.handle, &client, &setup, &mut backend)
            .unwrap();
        assert_eq!(setup_ans.status, 200);
        let session_full = setup_ans.get_header("Session").unwrap();
        let session_id = session_full.split(';').next().unwrap().to_string();
        assert!(session_full.ends_with(";timeout=10"));
        assert!(
            setup_ans
                .get_header("Transport")
                .unwrap()
                .contains("ssrc=AABBCCDD;mode=play")
        );
        assert_eq!(rtsp.session_count(), 1);

        // PLAY
        let mut play = RtspMessage::request(RtspMethod::Play);
        play.add_header("Cseq", "3");
        play.add_header("Session", &session_id);
        play.add_header("Range", "npt=0.0-");
        let play_ans = rtsp.callback(&client, &play, &mut backend).unwrap();
        assert_eq!(play_ans.status, 200);
        assert!(
            play_ans
                .get_header("RTP-Info")
                .unwrap()
                .contains("seq=1234;rtptime=180000")
        );
        assert_eq!(play_ans.get_header("Range"), Some("npt=2.000000-"));
        assert_eq!(backend.added_sinks.len(), 1);

        // PAUSE track
        let mut pause = RtspMessage::request(RtspMethod::Pause);
        pause.add_header("Session", &session_id);
        let pause_ans = rtsp
            .callback_id(id.handle, &client, &pause, &mut backend)
            .unwrap();
        assert_eq!(pause_ans.status, 200);
        assert_eq!(backend.deleted_sinks.len(), 1);

        // Timeout expiry removes stale session and closes setup socket.
        rtsp.expire_timeouts(vlc_tick_from_sec(115), &mut backend);
        assert_eq!(rtsp.session_count(), 0);
        assert_eq!(backend.closed_fds, vec![10]);
        assert_eq!(rtsp.timer_deadline(), None);
    }

    #[test]
    fn test_max_track_limit_and_teardown() {
        let rtsp = RtspStream::setup(RtspConfig::default());
        for i in 0..=MAX_TRACK_ID {
            assert!(rtsp.add_id(Some(u64::from(i)), i, 48_000, None).is_ok());
        }
        assert!(rtsp.add_id(Some(1000), 1000, 48_000, None).is_err());

        let mut backend = TestBackend::new();
        rtsp.unsetup(&mut backend);
        assert_eq!(rtsp.track_id_count(), 0);
    }

    #[test]
    fn test_duplicate_unicast_setup_returns_455() {
        let rtsp = RtspStream::setup(RtspConfig {
            path: Some("/dup".to_string()),
            timeout_sec: 30,
            rng_seed: Some(0x1234_5678_9ABC_DEF0),
            ..Default::default()
        });
        let id = rtsp.add_id(Some(7), 0x0102_0304, 90_000, None).unwrap();
        let client = RtspClientInfo::new("10.0.0.2", "10.0.0.1", 554);
        let mut backend = TestBackend::new();

        let mut setup1 = RtspMessage::request(RtspMethod::Setup);
        setup1.add_header("Cseq", "1");
        setup1.add_header("Transport", "RTP/AVP/UDP;unicast;client_port=6000-6001");
        let ans1 = rtsp
            .callback_id(id.handle, &client, &setup1, &mut backend)
            .unwrap();
        assert_eq!(ans1.status, 200);
        let session_id = ans1
            .get_header("Session")
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_string();

        let mut setup2 = RtspMessage::request(RtspMethod::Setup);
        setup2.add_header("Cseq", "2");
        setup2.add_header("Session", &session_id);
        setup2.add_header("Transport", "RTP/AVP/UDP;unicast;client_port=6002-6003");
        let ans2 = rtsp
            .callback_id(id.handle, &client, &setup2, &mut backend)
            .unwrap();
        assert_eq!(ans2.status, 455);
        assert_eq!(ans2.get_header("Transport"), None);
        assert_eq!(backend.closed_fds, vec![11]);

        rtsp.unsetup(&mut backend);
        assert_eq!(backend.closed_fds, vec![11, 10]);
    }
}
