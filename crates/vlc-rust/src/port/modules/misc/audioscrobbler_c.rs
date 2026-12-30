//! Pure-Rust port of `videolan/vlc` `modules/misc/audioscrobbler.c`.
//!
//! Last.fm Submissions protocol version 1.2 client (`audioscrobbler` interface plugin).
//!
//! Provenance: Ported from `videolan/vlc` (`modules/misc/audioscrobbler.c`),
//! Copyright © 2006-2011 the VideoLAN team (Rafaël Carré, Ilkka Ollakka),
//! licensed under the GNU General Public License version 2 or later
//! (`GPL-2.0-or-later`).

use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use crate::prelude::*;

/// Maximum number of unsubmitted played songs kept in the queue (`QUEUE_MAX`).
pub const QUEUE_MAX: usize = 50;

/// Fatal audioscrobbler error code used when the plugin must be unloaded (`VLC_AUDIOSCROBBLER_EFATAL`).
pub const VLC_AUDIOSCROBBLER_EFATAL: i32 = -69;

/// Default scrobbler host (`scrobbler-url` module option default).
pub const DEFAULT_SCROBBLER_URL: &str = "post.audioscrobbler.com";

/// Audioscrobbler Submissions protocol version (`p=1.2`).
pub const PROTOCOL_VERSION: &str = "1.2";

/// Default client identifier (`CLIENT_NAME` / `PACKAGE`).
pub const DEFAULT_CLIENT_NAME: &str = "vlc";

/// Default client version (`CLIENT_VERSION` / `VERSION`).
pub const DEFAULT_CLIENT_VERSION: &str = "4.0.0";

/// Length of an MD5 hex digest / Last.fm session token (32 hex chars).
pub const AUTH_TOKEN_LEN: usize = 32;

/// Minimum track length in seconds eligible for scrobbling (`< 30s` skipped).
pub const MIN_TRACK_LENGTH_SEC: i64 = 30;

/// Minimum playback duration in seconds when a track is longer than 480s.
pub const MIN_LISTEN_TIME_SEC: i64 = 240;

/// Maximum retry backoff interval in minutes (`120`).
pub const MAX_BACKOFF_MINUTES: u32 = 120;

/// Module configuration option keys and descriptions.
pub const OPT_USERNAME: &str = "lastfm-username";
pub const OPT_PASSWORD: &str = "lastfm-password";
pub const OPT_SCROBBLER_URL: &str = "scrobbler-url";
pub const MODULE_CAPABILITY: &str = "interface";
pub const MODULE_SCORE: i32 = 0;

/// Player state subset observed by `player_on_state_changed`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PlayerState {
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// Configuration options for the audioscrobbler session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioscrobblerConfig {
    pub username: String,
    pub password: String,
    pub scrobbler_url: String,
    pub client_name: String,
    pub client_version: String,
}

impl Default for AudioscrobblerConfig {
    fn default() -> Self {
        Self {
            username: String::new(),
            password: String::new(),
            scrobbler_url: DEFAULT_SCROBBLER_URL.to_string(),
            client_name: DEFAULT_CLIENT_NAME.to_string(),
            client_version: DEFAULT_CLIENT_VERSION.to_string(),
        }
    }
}

/// Metadata for a song being played or queued for submission (`audioscrobbler_song_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioscrobblerSong {
    /// URI-encoded track artist (`psz_a`).
    pub artist: Option<String>,
    /// URI-encoded track title (`psz_t`).
    pub title: Option<String>,
    /// URI-encoded track album (`psz_b`).
    pub album: Option<String>,
    /// URI-encoded track number (`psz_n`).
    pub track_number: Option<String>,
    /// Track length in seconds (`i_l`).
    pub length_sec: i32,
    /// URI-encoded MusicBrainz track ID (`psz_m`).
    pub musicbrainz_id: Option<String>,
    /// Unix epoch timestamp when playback started (`date`).
    pub date: u64,
    /// Local VLC tick when playback started (`i_start`).
    pub start_tick: VlcTick,
}

impl AudioscrobblerSong {
    /// Clears heap-allocated metadata strings (`DeleteSong`).
    pub fn clear_metadata(&mut self) {
        self.artist = None;
        self.title = None;
        self.album = None;
        self.track_number = None;
        self.musicbrainz_id = None;
    }

    /// Resets all fields of the song record.
    pub fn reset(&mut self) {
        self.clear_metadata();
        self.length_sec = 0;
        self.date = 0;
        self.start_tick = VLC_TICK_INVALID;
    }

    /// Returns `true` if both mandatory fields (`artist` and `title`) are non-empty.
    pub fn has_mandatory_meta(&self) -> bool {
        self.artist.as_deref().is_some_and(|s| !s.is_empty())
            && self.title.as_deref().is_some_and(|s| !s.is_empty())
    }
}

/// Parsed HTTP URL components (`vlc_url_t` subset used for `p_nowp_url` and `p_submit_url`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedUrl {
    pub scheme: String,
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl ParsedUrl {
    /// Parses an HTTP/HTTPS URL into host, port, and path.
    ///
    /// Mirrors VLC's `vlc_UrlParse` validation in `Handshake()` where `psz_host`
    /// must be non-empty and `i_port != 0`.
    pub fn parse(raw: &str) -> VlcResult<Self> {
        let trimmed = raw.trim();
        let (scheme, rest) = if let Some(r) = trimmed.strip_prefix("http://") {
            ("http".to_string(), r)
        } else if let Some(r) = trimmed.strip_prefix("https://") {
            ("https".to_string(), r)
        } else {
            return Err(VlcError::InvalidArg(format!("unsupported URL scheme: {trimmed}")));
        };

        let (authority, path) = match rest.find('/') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, "/"),
        };

        if authority.is_empty() {
            return Err(VlcError::InvalidArg("missing host in URL".to_string()));
        }

        let (host, port) = if let Some(colon_idx) = authority.rfind(':') {
            let host_part = &authority[..colon_idx];
            let port_part = &authority[colon_idx + 1..];
            let parsed_port: u16 = port_part
                .parse()
                .map_err(|_| VlcError::InvalidArg(format!("invalid port: {port_part}")))?;
            (host_part.to_string(), parsed_port)
        } else {
            let default_port = if scheme == "https" { 443 } else { 80 };
            (authority.to_string(), default_port)
        };

        if host.is_empty() || port == 0 {
            return Err(VlcError::InvalidArg("invalid host or zero port".to_string()));
        }

        Ok(Self {
            scheme,
            host,
            port,
            path: if path.is_empty() { "/".to_string() } else { path.to_string() },
        })
    }
}

/// Handshake outcome mapped from `Handshake()` return codes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandshakeOutcome {
    /// Handshake succeeded (`VLC_SUCCESS`).
    Success,
    /// Missing credentials (`VLC_EINVAL`).
    InvalidConfig(String),
    /// Fatal protocol rejection (`VLC_AUDIOSCROBBLER_EFATAL`: `BADAUTH`, `BANNED`, `BADTIME`).
    Fatal(String),
    /// Transient server/network/protocol error (`VLC_EGENERIC`).
    RetryableError(String),
}

/// Parsed handshake payload returned by the Last.fm server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandshakeResponse {
    pub auth_token: String,
    pub now_playing_url: ParsedUrl,
    pub submit_url: ParsedUrl,
}

/// Parsed HTTP response for now-playing or track submission requests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubmissionResponse {
    Ok,
    Failed(String),
    BadSession,
    Unexpected(String),
}

/// Exponential backoff timer (`HandleInterval`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct BackoffState {
    pub next_exchange: VlcTick,
    pub interval_minutes: u32,
}

impl Default for BackoffState {
    fn default() -> Self {
        Self {
            next_exchange: VLC_TICK_INVALID,
            interval_minutes: 0,
        }
    }
}

impl BackoffState {
    /// Doubles the retry interval from 1 minute up to 120 minutes (`HandleInterval`).
    pub fn handle_interval(&mut self, now_tick: VlcTick) {
        if self.interval_minutes == 0 {
            self.interval_minutes = 1;
        } else {
            self.interval_minutes = self.interval_minutes.saturating_mul(2).min(MAX_BACKOFF_MINUTES);
        }
        self.next_exchange =
            now_tick.saturating_add((self.interval_minutes as i64) * vlc_tick_from_sec(60));
    }

    /// Resets backoff state after a successful exchange.
    pub fn reset(&mut self) {
        self.interval_minutes = 0;
        self.next_exchange = VLC_TICK_INVALID;
    }

    /// Returns `true` if `now_tick` has reached or passed `next_exchange` (or no wait is scheduled).
    pub fn is_ready(&self, now_tick: VlcTick) -> bool {
        self.next_exchange == VLC_TICK_INVALID || now_tick >= self.next_exchange
    }
}

/// Result of a single session worker step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionStepResult {
    /// Waiting for backoff timer to elapse before next network attempt.
    WaitingBackoff { next_exchange: VlcTick },
    /// Nothing queued and no now-playing update pending.
    Idle,
    /// Handshake failed fatally (`BADAUTH`, `BANNED`, `BADTIME`, or missing credentials).
    FatalStop(HandshakeOutcome),
    /// Handshake failed transiently; backoff updated.
    HandshakeRetry(String),
    /// Now-playing notification submitted successfully.
    NowPlayingSubmitted,
    /// Queued tracks submitted successfully.
    QueueSubmitted { count: usize },
    /// Submission failed transiently or session expired; backoff updated.
    SubmissionRetry(String),
}

/// Transport abstraction allowing deterministic unit testing alongside real TCP HTTP.
pub trait ScrobblerTransport {
    /// Performs an HTTP GET against the given URL and returns the raw response body.
    fn http_get(&mut self, url: &str) -> VlcResult<String>;
    /// Sends a pre-formatted HTTP POST request to `(host, port)` and returns the raw response.
    fn send_raw_http(&mut self, host: &str, port: u16, request: &[u8]) -> VlcResult<String>;
}

/// Standard-library TCP transport implementing VLC's plain HTTP socket flow.
#[derive(Debug, Clone, Copy)]
pub struct TcpScrobblerTransport {
    pub timeout: Duration,
}

impl Default for TcpScrobblerTransport {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(15),
        }
    }
}

impl ScrobblerTransport for TcpScrobblerTransport {
    fn http_get(&mut self, raw_url: &str) -> VlcResult<String> {
        let parsed = ParsedUrl::parse(raw_url)?;
        let req = format!(
            "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {}/{}\r\nConnection: close\r\n\r\n",
            parsed.path, parsed.host, DEFAULT_CLIENT_NAME, DEFAULT_CLIENT_VERSION
        );
        let raw_resp = self.send_raw_http(&parsed.host, parsed.port, req.as_bytes())?;
        if let Some((_, body)) = raw_resp.split_once("\r\n\r\n") {
            Ok(body.to_string())
        } else if let Some((_, body)) = raw_resp.split_once("\n\n") {
            Ok(body.to_string())
        } else {
            Ok(raw_resp)
        }
    }

    fn send_raw_http(&mut self, host: &str, port: u16, request: &[u8]) -> VlcResult<String> {
        let mut stream = TcpStream::connect((host, port))
            .map_err(|e| VlcError::Io(format!("TCP connect to {host}:{port} failed: {e}")))?;
        let _ = stream.set_read_timeout(Some(self.timeout));
        let _ = stream.set_write_timeout(Some(self.timeout));
        stream
            .write_all(request)
            .map_err(|e| VlcError::Io(format!("TCP write failed: {e}")))?;

        let mut buf = [0u8; 1024];
        let mut out = Vec::new();
        loop {
            match stream.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    out.extend_from_slice(&buf[..n]);
                    if out.len() >= 64 * 1024 {
                        break;
                    }
                }
                Err(e) => {
                    if out.is_empty() {
                        return Err(VlcError::Io(format!("TCP read failed: {e}")));
                    }
                    break;
                }
            }
        }
        Ok(String::from_utf8_lossy(&out).into_owned())
    }
}

/// Core audioscrobbler state machine (`intf_sys_t`).
#[derive(Debug, Clone)]
pub struct AudioscrobblerState {
    pub config: AudioscrobblerConfig,
    pub queue: Vec<AudioscrobblerSong>,
    pub submit_url: Option<ParsedUrl>,
    pub nowp_url: Option<ParsedUrl>,
    pub auth_token: String,
    pub current_song: AudioscrobblerSong,
    pub time_pause: VlcTick,
    pub time_total_pauses: VlcTick,
    pub submit_nowp: bool,
    pub meta_read: bool,
    pub handshaked: bool,
    pub backoff: BackoffState,
}

impl AudioscrobblerState {
    /// Creates a new audioscrobbler state with the supplied configuration.
    pub fn new(config: AudioscrobblerConfig) -> Self {
        Self {
            config,
            queue: Vec::with_capacity(QUEUE_MAX),
            submit_url: None,
            nowp_url: None,
            auth_token: String::new(),
            current_song: AudioscrobblerSong::default(),
            time_pause: 0,
            time_total_pauses: 0,
            submit_nowp: false,
            meta_read: false,
            handshaked: false,
            backoff: BackoffState::default(),
        }
    }

    /// Reads metadata from `VlcMeta` into `current_song` (`ReadMetaData`).
    ///
    /// Returns `true` when mandatory `artist` and `title` fields were present and
    /// `submit_nowp` was armed; returns `false` and clears `current_song` otherwise.
    pub fn read_meta_data(&mut self, meta: &VlcMeta, duration: VlcTick) -> bool {
        self.meta_read = true;

        let Some(artist) = get_meta_any(meta, &["artist", "Artist"]) else {
            self.current_song.clear_metadata();
            return false;
        };
        let Some(title) = get_meta_any(meta, &["title", "Title"]) else {
            self.current_song.clear_metadata();
            return false;
        };

        self.current_song.artist = Some(vlc_uri_encode(artist));
        self.current_song.title = Some(vlc_uri_encode(title));
        self.submit_nowp = true;

        self.current_song.album =
            get_meta_any(meta, &["album", "Album"]).map(vlc_uri_encode);
        self.current_song.musicbrainz_id = get_meta_any(
            meta,
            &["track_id", "musicbrainz_trackid", "TrackID"],
        )
        .map(vlc_uri_encode);
        self.current_song.track_number =
            get_meta_any(meta, &["track_number", "track_num", "TrackNum"]).map(vlc_uri_encode);

        self.current_song.length_sec = sec_from_vlc_tick(duration) as i32;
        true
    }

    /// Evaluates whether the current song qualifies for scrobbling and pushes it onto `queue`
    /// (`AddToQueue`).
    ///
    /// Returns `true` if the song was queued, `false` if skipped. Always clears `current_song`
    /// metadata afterwards.
    pub fn add_to_queue(&mut self, now_tick: VlcTick) -> bool {
        let queued = self.try_queue_current_song(now_tick);
        self.current_song.clear_metadata();
        queued
    }

    fn try_queue_current_song(&mut self, now_tick: VlcTick) -> bool {
        if !self.current_song.has_mandatory_meta() {
            return false;
        }

        let elapsed_ticks = now_tick
            .saturating_sub(self.current_song.start_tick)
            .saturating_sub(self.time_total_pauses);
        let played_time = sec_from_vlc_tick(elapsed_ticks);

        // HACK from upstream: if preparsing failed, fall back to actual played time.
        if self.current_song.length_sec == 0 {
            self.current_song.length_sec = played_time as i32;
        }

        if (self.current_song.length_sec as i64) < MIN_TRACK_LENGTH_SEC {
            return false;
        }

        if played_time < MIN_LISTEN_TIME_SEC
            && played_time < ((self.current_song.length_sec as i64) / 2)
        {
            return false;
        }

        if self.queue.len() >= QUEUE_MAX {
            return false;
        }

        let song = AudioscrobblerSong {
            artist: self.current_song.artist.take(),
            title: self.current_song.title.take(),
            album: self.current_song.album.take(),
            track_number: self.current_song.track_number.take(),
            length_sec: self.current_song.length_sec,
            musicbrainz_id: self.current_song.musicbrainz_id.take(),
            date: self.current_song.date,
            start_tick: self.current_song.start_tick,
        };
        self.queue.push(song);
        true
    }

    /// Playlist item change callback (`playlist_on_current_index_changed`).
    pub fn on_playlist_item_changed(
        &mut self,
        has_video: bool,
        meta: Option<&VlcMeta>,
        duration: VlcTick,
        preparsed: bool,
        now_tick: VlcTick,
        now_epoch_sec: u64,
    ) {
        self.meta_read = false;

        let Some(meta) = meta else {
            return;
        };
        if has_video {
            return;
        }

        self.time_total_pauses = 0;
        self.time_pause = 0;
        self.current_song.date = now_epoch_sec;
        self.current_song.start_tick = now_tick;

        if preparsed {
            self.read_meta_data(meta, duration);
        }
    }

    /// Player state change callback (`player_on_state_changed`).
    pub fn on_player_state_changed(
        &mut self,
        state: PlayerState,
        has_video: bool,
        meta: Option<&VlcMeta>,
        duration: VlcTick,
        now_tick: VlcTick,
    ) {
        if has_video {
            return;
        }

        if !self.meta_read && matches!(state, PlayerState::Playing | PlayerState::Paused | PlayerState::Stopping) {
            if let Some(meta) = meta {
                self.read_meta_data(meta, duration);
            }
            return;
        }

        match state {
            PlayerState::Stopped => {
                self.add_to_queue(now_tick);
            }
            PlayerState::Paused => {
                self.time_pause = now_tick;
            }
            PlayerState::Playing => {
                if self.time_pause > 0 {
                    self.time_total_pauses = self
                        .time_total_pauses
                        .saturating_add(now_tick.saturating_sub(self.time_pause));
                    self.time_pause = 0;
                }
            }
            PlayerState::Started | PlayerState::Stopping => {}
        }
    }

    /// Executes the handshake using the provided `transport` (`Handshake`).
    pub fn perform_handshake(
        &mut self,
        transport: &mut dyn ScrobblerTransport,
        now_epoch_sec: u64,
    ) -> HandshakeOutcome {
        let url = match build_handshake_url(&self.config, now_epoch_sec) {
            Ok(u) => u,
            Err(outcome) => return outcome,
        };

        let body = match transport.http_get(&url) {
            Ok(b) if !b.is_empty() => b,
            Ok(_) => return HandshakeOutcome::RetryableError("empty handshake response".to_string()),
            Err(e) => return HandshakeOutcome::RetryableError(e.to_string()),
        };

        match parse_handshake_response(&body) {
            Ok(parsed) => {
                self.auth_token = parsed.auth_token;
                self.nowp_url = Some(parsed.now_playing_url);
                self.submit_url = Some(parsed.submit_url);
                self.handshaked = true;
                self.backoff.reset();
                HandshakeOutcome::Success
            }
            Err(outcome) => outcome,
        }
    }

    /// Executes one iteration of the `Run()` worker loop deterministically.
    pub fn step_session(
        &mut self,
        transport: &mut dyn ScrobblerTransport,
        now_tick: VlcTick,
        now_epoch_sec: u64,
    ) -> SessionStepResult {
        if !self.backoff.is_ready(now_tick) {
            return SessionStepResult::WaitingBackoff {
                next_exchange: self.backoff.next_exchange,
            };
        }

        if self.queue.is_empty() && !self.submit_nowp {
            return SessionStepResult::Idle;
        }

        if !self.handshaked {
            match self.perform_handshake(transport, now_epoch_sec) {
                HandshakeOutcome::Success => {}
                fatal @ (HandshakeOutcome::InvalidConfig(_) | HandshakeOutcome::Fatal(_)) => {
                    return SessionStepResult::FatalStop(fatal);
                }
                HandshakeOutcome::RetryableError(reason) => {
                    self.backoff.handle_interval(now_tick);
                    return SessionStepResult::HandshakeRetry(reason);
                }
            }
        }

        let is_nowp = self.submit_nowp;
        let (target_url, payload) = if is_nowp {
            let Some(url) = self.nowp_url.clone() else {
                self.handshaked = false;
                self.backoff.handle_interval(now_tick);
                return SessionStepResult::SubmissionRetry("missing now-playing URL".to_string());
            };
            let payload = match build_now_playing_payload(&self.auth_token, &self.current_song) {
                Ok(p) => p,
                Err(e) => return SessionStepResult::SubmissionRetry(e.to_string()),
            };
            (url, payload)
        } else {
            let Some(url) = self.submit_url.clone() else {
                self.handshaked = false;
                self.backoff.handle_interval(now_tick);
                return SessionStepResult::SubmissionRetry("missing submission URL".to_string());
            };
            let payload = build_submission_payload(&self.auth_token, &self.queue);
            (url, payload)
        };

        let user_agent = format!("{}/{}", self.config.client_name, self.config.client_version);
        let request = build_http_post_request(&target_url, &payload, &user_agent);

        let raw_response = match transport.send_raw_http(&target_url.host, target_url.port, request.as_bytes()) {
            Ok(resp) if !resp.is_empty() => resp,
            Ok(_) => {
                self.backoff.handle_interval(now_tick);
                return SessionStepResult::SubmissionRetry("empty server response".to_string());
            }
            Err(e) => {
                self.handshaked = false;
                self.backoff.handle_interval(now_tick);
                return SessionStepResult::SubmissionRetry(e.to_string());
            }
        };

        match parse_submission_response(&raw_response) {
            SubmissionResponse::Ok => {
                self.backoff.reset();
                if is_nowp {
                    self.submit_nowp = false;
                    SessionStepResult::NowPlayingSubmitted
                } else {
                    let count = self.queue.len();
                    self.queue.clear();
                    SessionStepResult::QueueSubmitted { count }
                }
            }
            SubmissionResponse::Failed(msg) => {
                self.backoff.handle_interval(now_tick);
                SessionStepResult::SubmissionRetry(msg)
            }
            SubmissionResponse::BadSession => {
                self.handshaked = false;
                self.backoff.handle_interval(now_tick);
                SessionStepResult::SubmissionRetry("BADSESSION".to_string())
            }
            SubmissionResponse::Unexpected(msg) => {
                self.handshaked = false;
                self.backoff.handle_interval(now_tick);
                SessionStepResult::SubmissionRetry(msg)
            }
        }
    }
}

/// Computes the Last.fm 1.2 handshake authentication token:
/// `md5(md5(password) + timestamp)`.
pub fn compute_auth_token(password: &str, timestamp_sec: u64) -> String {
    let password_md5 = md5_hex(password.as_bytes());
    let combined = format!("{password_md5}{timestamp_sec}");
    md5_hex(combined.as_bytes())
}

/// Builds the Last.fm 1.2 handshake URL (`Handshake()`).
pub fn build_handshake_url(
    config: &AudioscrobblerConfig,
    timestamp_sec: u64,
) -> Result<String, HandshakeOutcome> {
    if config.username.is_empty() || config.password.is_empty() {
        return Err(HandshakeOutcome::InvalidConfig(
            "lastfm-username or lastfm-password is empty".to_string(),
        ));
    }

    let token = compute_auth_token(&config.password, timestamp_sec);
    Ok(format!(
        "http://{}/?hs=true&p={}&c={}&v={}&u={}&t={}&a={}",
        config.scrobbler_url,
        PROTOCOL_VERSION,
        config.client_name,
        config.client_version,
        config.username,
        timestamp_sec,
        token
    ))
}

/// Parses a Last.fm 1.2 handshake HTTP response body (`Handshake()`).
pub fn parse_handshake_response(body: &str) -> Result<HandshakeResponse, HandshakeOutcome> {
    if let Some(idx) = body.find("FAILED ") {
        let reason = body[idx + 7..].lines().next().unwrap_or("").trim().to_string();
        return Err(HandshakeOutcome::RetryableError(format!(
            "last.fm handshake failed: {reason}"
        )));
    }
    if body.contains("BADAUTH") {
        return Err(HandshakeOutcome::Fatal(
            "last.fm username or password is incorrect".to_string(),
        ));
    }
    if body.contains("BANNED") {
        return Err(HandshakeOutcome::Fatal(
            "client version has been banned by last.fm".to_string(),
        ));
    }
    if body.contains("BADTIME") {
        return Err(HandshakeOutcome::Fatal(
            "system clock is too far shifted from server time".to_string(),
        ));
    }

    let ok_idx = body
        .find("OK")
        .ok_or_else(|| HandshakeOutcome::RetryableError("protocol error: missing OK".to_string()))?;
    let after_ok = &body[ok_idx..];
    let nl_idx = after_ok
        .find('\n')
        .ok_or_else(|| HandshakeOutcome::RetryableError("protocol error: missing newline after OK".to_string()))?;
    let after_nl = &after_ok[nl_idx + 1..];
    if after_nl.len() < AUTH_TOKEN_LEN || !after_nl.is_char_boundary(AUTH_TOKEN_LEN) {
        return Err(HandshakeOutcome::RetryableError(
            "protocol error: invalid or truncated auth token".to_string(),
        ));
    }
    let auth_token = after_nl[..AUTH_TOKEN_LEN].to_string();
    let mut rest = &after_nl[AUTH_TOKEN_LEN..];

    let now_idx = rest
        .find("http://")
        .ok_or_else(|| HandshakeOutcome::RetryableError("protocol error: missing now-playing URL".to_string()))?;
    rest = &rest[now_idx..];
    let now_end = rest.find('\n').unwrap_or(rest.len());
    let now_raw = rest[..now_end].trim_end_matches('\r');
    if now_raw.len() <= 7 {
        return Err(HandshakeOutcome::RetryableError("protocol error: invalid now-playing URL".to_string()));
    }
    let now_playing_url = ParsedUrl::parse(now_raw)
        .map_err(|e| HandshakeOutcome::RetryableError(format!("invalid now-playing URL: {e}")))?;

    rest = &rest[now_end..];
    let sub_idx = rest
        .find("http://")
        .ok_or_else(|| HandshakeOutcome::RetryableError("protocol error: missing submission URL".to_string()))?;
    rest = &rest[sub_idx..];
    let sub_end = rest.find('\n').unwrap_or(rest.len());
    let sub_raw = rest[..sub_end].trim_end_matches('\r');
    if sub_raw.len() <= 7 {
        return Err(HandshakeOutcome::RetryableError("protocol error: invalid submission URL".to_string()));
    }
    let submit_url = ParsedUrl::parse(sub_raw)
        .map_err(|e| HandshakeOutcome::RetryableError(format!("invalid submission URL: {e}")))?;

    Ok(HandshakeResponse {
        auth_token,
        now_playing_url,
        submit_url,
    })
}

/// Formats the URL-encoded form body for a Now-Playing submission (`Run()`).
pub fn build_now_playing_payload(
    auth_token: &str,
    song: &AudioscrobblerSong,
) -> VlcResult<String> {
    let artist = song
        .artist
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| VlcError::InvalidArg("missing song artist".to_string()))?;
    let title = song
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| VlcError::InvalidArg("missing song title".to_string()))?;

    let mut payload = String::new();
    let _ = write!(
        payload,
        "s={auth_token}&a={artist}&t={title}&b={}&l={}&n={}&m={}",
        song.album.as_deref().unwrap_or(""),
        song.length_sec,
        song.track_number.as_deref().unwrap_or(""),
        song.musicbrainz_id.as_deref().unwrap_or("")
    );
    Ok(payload)
}

/// Formats the URL-encoded form body for a batch track submission (`Run()`).
///
/// Note: Upstream `modules/misc/audioscrobbler.c` emits `&b=%5B{i}%5D=`,
/// `&n=%5B{i}%5D=`, and `&m=%5B{i}%5D=` verbatim for optional fields.
pub fn build_submission_payload(auth_token: &str, queue: &[AudioscrobblerSong]) -> String {
    let mut payload = format!("s={auth_token}");
    for (idx, song) in queue.iter().enumerate() {
        let artist = song.artist.as_deref().unwrap_or("");
        let title = song.title.as_deref().unwrap_or("");
        let album = song.album.as_deref().unwrap_or("");
        let track_num = song.track_number.as_deref().unwrap_or("");
        let mbid = song.musicbrainz_id.as_deref().unwrap_or("");
        let _ = write!(
            payload,
            "&a%5B{idx}%5D={artist}&t%5B{idx}%5D={title}&i%5B{idx}%5D={}&o%5B{idx}%5D=P&r%5B{idx}%5D=&l%5B{idx}%5D={}&b=%5B{idx}%5D={album}&n=%5B{idx}%5D={track_num}&m=%5B{idx}%5D={mbid}",
            song.date, song.length_sec
        );
    }
    payload
}

/// Formats the HTTP/1.1 POST request matching `Run()`.
pub fn build_http_post_request(url: &ParsedUrl, payload: &str, user_agent: &str) -> String {
    format!(
        "POST {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {}\r\nConnection: close\r\nAccept-Encoding: identity\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{}\r\n\r\n",
        url.path,
        url.host,
        user_agent,
        payload.len(),
        payload
    )
}

/// Parses a submission / now-playing HTTP response (`Run()`).
pub fn parse_submission_response(response: &str) -> SubmissionResponse {
    if let Some(idx) = response.find("FAILED") {
        return SubmissionResponse::Failed(response[idx..].trim().to_string());
    }
    if response.contains("BADSESSION") {
        return SubmissionResponse::BadSession;
    }
    if response.contains("OK") {
        return SubmissionResponse::Ok;
    }
    SubmissionResponse::Unexpected(response.trim().to_string())
}

/// Percent-encodes a UTF-8 string according to RFC 3986 (`vlc_uri_encode`).
pub fn vlc_uri_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        let ch = *byte as char;
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '~') {
            out.push(ch);
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

fn get_meta_any<'a>(meta: &'a VlcMeta, keys: &[&str]) -> Option<&'a str> {
    for key in keys {
        if let Some(val) = meta.get(key)
            && !val.is_empty()
        {
            return Some(val);
        }
    }
    None
}

/// Pure-Rust RFC 1321 MD5 digest returned as 32 lowercase hexadecimal characters.
pub fn md5_hex(data: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
        5,  9, 14, 20, 5,  9, 14, 20, 5,  9, 14, 20, 5,  9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
        0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
        0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;

    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for (i, word) in m.iter_mut().enumerate() {
            let offset = i * 4;
            *word = u32::from_le_bytes([
                chunk[offset],
                chunk[offset + 1],
                chunk[offset + 2],
                chunk[offset + 3],
            ]);
        }

        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            let sum = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(S[i]));
            a = temp;
        }

        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut out = String::with_capacity(AUTH_TOKEN_LEN);
    for word in [a0, b0, c0, d0] {
        for byte in word.to_le_bytes() {
            let _ = write!(out, "{byte:02x}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MockTransport {
        get_responses: VecDeque<VlcResult<String>>,
        post_responses: VecDeque<VlcResult<String>>,
        captured_gets: Vec<String>,
        captured_posts: Vec<String>,
    }

    impl MockTransport {
        fn new() -> Self {
            Self {
                get_responses: VecDeque::new(),
                post_responses: VecDeque::new(),
                captured_gets: Vec::new(),
                captured_posts: Vec::new(),
            }
        }
    }

    impl ScrobblerTransport for MockTransport {
        fn http_get(&mut self, url: &str) -> VlcResult<String> {
            self.captured_gets.push(url.to_string());
            self.get_responses
                .pop_front()
                .unwrap_or_else(|| Err(VlcError::Eof))
        }

        fn send_raw_http(&mut self, _host: &str, _port: u16, request: &[u8]) -> VlcResult<String> {
            self.captured_posts
                .push(String::from_utf8_lossy(request).into_owned());
            self.post_responses
                .pop_front()
                .unwrap_or_else(|| Err(VlcError::Eof))
        }
    }

    #[test]
    fn md5_and_auth_token_match_rfc1321() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            md5_hex(b"message digest"),
            "f96b697d7cb7938d525a2f31aaf161d0"
        );
        // md5(md5("secret") + "1700000000")
        let token = compute_auth_token("secret", 1_700_000_000);
        assert_eq!(token.len(), AUTH_TOKEN_LEN);
        assert_eq!(
            token,
            md5_hex(format!("{}1700000000", md5_hex(b"secret")).as_bytes())
        );
    }

    #[test]
    fn handshake_response_parses_ok_and_errors() {
        let ok_body = "OK\n0123456789abcdef0123456789abcdef\nhttp://post.audioscrobbler.com:80/np_1.2\nhttp://post2.audioscrobbler.com:80/protocol_1.2\n";
        let parsed = parse_handshake_response(ok_body).expect("valid handshake");
        assert_eq!(parsed.auth_token, "0123456789abcdef0123456789abcdef");
        assert_eq!(parsed.now_playing_url.host, "post.audioscrobbler.com");
        assert_eq!(parsed.now_playing_url.port, 80);
        assert_eq!(parsed.now_playing_url.path, "/np_1.2");
        assert_eq!(parsed.submit_url.host, "post2.audioscrobbler.com");
        assert_eq!(parsed.submit_url.path, "/protocol_1.2");

        assert!(matches!(
            parse_handshake_response("BADAUTH\n"),
            Err(HandshakeOutcome::Fatal(_))
        ));
        assert!(matches!(
            parse_handshake_response("FAILED Temporary server outage\n"),
            Err(HandshakeOutcome::RetryableError(_))
        ));
    }

    #[test]
    fn scrobble_eligibility_respects_length_pauses_and_half_rule() {
        let mut state = AudioscrobblerState::new(AudioscrobblerConfig::default());
        let mut meta = VlcMeta::new();
        meta.set("artist", "Daft Punk");
        meta.set("title", "Around the World");

        // Short song (< 30s) must not be queued.
        state.on_playlist_item_changed(
            false,
            Some(&meta),
            vlc_tick_from_sec(25),
            true,
            vlc_tick_from_sec(10),
            1_700_000_000,
        );
        state.on_player_state_changed(
            PlayerState::Stopped,
            false,
            Some(&meta),
            vlc_tick_from_sec(25),
            vlc_tick_from_sec(35),
        );
        assert_eq!(state.queue.len(), 0);

        // 200s song paused for 50s, total wall time 140s -> played 90s (< 100s half), skipped.
        state.on_playlist_item_changed(
            false,
            Some(&meta),
            vlc_tick_from_sec(200),
            true,
            vlc_tick_from_sec(100),
            1_700_000_100,
        );
        state.on_player_state_changed(PlayerState::Paused, false, None, 0, vlc_tick_from_sec(140));
        state.on_player_state_changed(PlayerState::Playing, false, None, 0, vlc_tick_from_sec(190));
        state.on_player_state_changed(PlayerState::Stopped, false, None, 0, vlc_tick_from_sec(240));
        assert_eq!(state.queue.len(), 0);

        // 200s song played for 110s (>= half), queued with URI-encoded metadata.
        state.on_playlist_item_changed(
            false,
            Some(&meta),
            vlc_tick_from_sec(200),
            true,
            vlc_tick_from_sec(300),
            1_700_000_200,
        );
        state.on_player_state_changed(PlayerState::Stopped, false, None, 0, vlc_tick_from_sec(410));
        assert_eq!(state.queue.len(), 1);
        assert_eq!(state.queue[0].artist.as_deref(), Some("Daft%20Punk"));
        assert_eq!(state.queue[0].title.as_deref(), Some("Around%20the%20World"));
    }

    #[test]
    fn backoff_doubles_and_caps_at_120_minutes() {
        let mut backoff = BackoffState::default();
        let t0 = vlc_tick_from_sec(100);
        backoff.handle_interval(t0);
        assert_eq!(backoff.interval_minutes, 1);
        assert_eq!(backoff.next_exchange, t0 + vlc_tick_from_sec(60));

        for _ in 0..10 {
            backoff.handle_interval(t0);
        }
        assert_eq!(backoff.interval_minutes, MAX_BACKOFF_MINUTES);
        assert_eq!(
            backoff.next_exchange,
            t0 + (MAX_BACKOFF_MINUTES as i64) * vlc_tick_from_sec(60)
        );
    }

    #[test]
    fn session_step_performs_handshake_now_playing_and_queue_submit() {
        let cfg = AudioscrobblerConfig {
            username: "alice".to_string(),
            password: "secret".to_string(),
            ..AudioscrobblerConfig::default()
        };
        let mut state = AudioscrobblerState::new(cfg);
        let mut meta = VlcMeta::new();
        meta.set("artist", "Boards of Canada");
        meta.set("title", "Roygbiv");
        meta.set("album", "Music Has the Right to Children");

        state.on_playlist_item_changed(
            false,
            Some(&meta),
            vlc_tick_from_sec(150),
            true,
            vlc_tick_from_sec(10),
            1_700_000_000,
        );

        let mut transport = MockTransport::new();
        transport.get_responses.push_back(Ok(
            "OK\naaaabbbbccccddddeeeeffff00001111\nhttp://np.example.com:8080/np\nhttp://sub.example.com:8080/sub\n"
                .to_string(),
        ));
        transport.post_responses.push_back(Ok("HTTP/1.1 200 OK\r\n\r\nOK\n".to_string()));
        transport.post_responses.push_back(Ok("HTTP/1.1 200 OK\r\n\r\nOK\n".to_string()));

        // Step 1: handshake + now playing submission.
        let r1 = state.step_session(&mut transport, vlc_tick_from_sec(11), 1_700_000_001);
        assert_eq!(r1, SessionStepResult::NowPlayingSubmitted);
        assert!(state.handshaked);
        assert!(!state.submit_nowp);

        // Song finishes -> queued.
        state.on_player_state_changed(PlayerState::Stopped, false, None, 0, vlc_tick_from_sec(160));
        assert_eq!(state.queue.len(), 1);

        // Step 2: submit queued song.
        let r2 = state.step_session(&mut transport, vlc_tick_from_sec(161), 1_700_000_151);
        assert_eq!(r2, SessionStepResult::QueueSubmitted { count: 1 });
        assert!(state.queue.is_empty());
        assert_eq!(transport.captured_gets.len(), 1);
        assert_eq!(transport.captured_posts.len(), 2);
        assert!(transport.captured_posts[1].contains("POST /sub HTTP/1.1"));
        assert!(transport.captured_posts[1].contains("a%5B0%5D=Boards%20of%20Canada"));
    }
}
