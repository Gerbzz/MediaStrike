//! Pure-Rust port of `videolan/vlc` `modules/access_output/shout.c`.
//!
//! Upstream provenance:
//! - Source: `modules/access_output/shout.c` (IceCAST / Shoutcast access output module)
//! - Copyright (C) 2005 VLC authors and VideoLAN
//! - Authors: Daniel Fischer, Derk-Jan Hartman
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! This module forwards Ogg or MP3 audio/muxed streams to a Shoutcast (ICY) or
//! Icecast 2.x (HTTP `SOURCE`) server, handling URL/bind@path parsing, stream
//! metadata and audio info configuration, ICY -> HTTP protocol fallback on
//! connection, pacing control queries, and mid-stream reconnect on write errors.

use std::collections::HashMap;
use std::fmt;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Configuration prefix matching `#define SOUT_CFG_PREFIX "sout-shout-"`.
pub const SOUT_CFG_PREFIX: &str = "sout-shout-";

/// Default Shoutcast/Icecast TCP port (`if (url.i_port <= 0) url.i_port = 8000;`).
pub const SHOUT_DEFAULT_PORT: u16 = 8000;

/// Default connection retry wait interval (`VLC_TICK_FROM_SEC(30)`).
pub const SHOUT_RETRY_DELAY: VlcTick = vlc_tick_from_sec(30);

/// Default user-agent string (`"VLC media player " VERSION`).
pub const SHOUT_DEFAULT_AGENT: &str = "VLC media player 4.0.0-dev";

/// Module option descriptions matching `shout.c` module descriptor.
pub const MODULE_DESCRIPTION: &str = "IceCAST output";
pub const MODULE_SHORTNAME: &str = "Shoutcast";
pub const MODULE_CAPABILITY: &str = "sout access";
pub const MODULE_SHORTCUT: &str = "shout";

pub const NAME_TEXT: &str = "Stream name";
pub const NAME_LONGTEXT: &str =
    "Name to give to this stream/channel on the shoutcast/icecast server.";
pub const DEFAULT_NAME: &str = "VLC media player - Live stream";

pub const DESCRIPTION_TEXT: &str = "Stream description";
pub const DESCRIPTION_LONGTEXT: &str =
    "Description of the stream content or information about your channel.";
pub const DEFAULT_DESCRIPTION: &str = "Live stream from VLC media player";

pub const MP3_TEXT: &str = "Stream MP3";
pub const MP3_LONGTEXT: &str = "You normally have to feed the shoutcast module with Ogg streams. \
    It is also possible to stream MP3 instead, so you can forward MP3 streams to the \
    shoutcast/icecast server.";
pub const DEFAULT_MP3: bool = false;

pub const GENRE_TEXT: &str = "Genre description";
pub const GENRE_LONGTEXT: &str = "Genre of the content.";
pub const DEFAULT_GENRE: &str = "Alternative";

pub const URL_TEXT: &str = "URL description";
pub const URL_LONGTEXT: &str = "URL with information about the stream or your channel.";
pub const DEFAULT_URL: &str = "https://www.videolan.org/vlc";

pub const BITRATE_TEXT: &str = "Bitrate";
pub const BITRATE_LONGTEXT: &str = "Bitrate information of the transcoded stream.";

pub const SAMPLERATE_TEXT: &str = "Samplerate";
pub const SAMPLERATE_LONGTEXT: &str = "Samplerate information of the transcoded stream.";

pub const CHANNELS_TEXT: &str = "Number of channels";
pub const CHANNELS_LONGTEXT: &str = "Number of channels information of the transcoded stream.";

pub const QUALITY_TEXT: &str = "Ogg Vorbis Quality";
pub const QUALITY_LONGTEXT: &str = "Ogg Vorbis Quality information of the transcoded stream.";

pub const PUBLIC_TEXT: &str = "Stream public";
pub const PUBLIC_LONGTEXT: &str = "Make the server publicly available on the 'Yellow Pages' \
    (directory listing of streams) on the icecast/shoutcast website. Requires the bitrate \
    information specified for shoutcast. Requires Ogg streaming for icecast.";
pub const DEFAULT_PUBLIC: bool = false;

/// Exported `ppsz_sout_options` list from `shout.c`.
pub const SOUT_OPTIONS: &[&str] = &[
    "name",
    "description",
    "mp3",
    "genre",
    "url",
    "bitrate",
    "samplerate",
    "channels",
    "quality",
    "public",
];

/// Streaming protocol (`SHOUT_PROTOCOL_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ShoutProtocol {
    /// Icecast 2.x HTTP `SOURCE` protocol (`SHOUT_PROTOCOL_HTTP`).
    Http = 0,
    /// Legacy XAudioCast protocol (`SHOUT_PROTOCOL_XAUDIOCAST`).
    XAudioCast = 1,
    /// Shoutcast ICY protocol (`SHOUT_PROTOCOL_ICY`).
    #[default]
    Icy = 2,
}

impl ShoutProtocol {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::XAudioCast => "xaudiocast",
            Self::Icy => "icy",
        }
    }
}

/// Content format (`SHOUT_FORMAT_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ShoutFormat {
    /// Ogg container (`SHOUT_FORMAT_OGG`).
    #[default]
    Ogg = 0,
    /// MP3 stream (`SHOUT_FORMAT_MP3`).
    Mp3 = 1,
}

impl ShoutFormat {
    pub const fn mime_type(self) -> &'static str {
        match self {
            Self::Ogg => "application/ogg",
            Self::Mp3 => "audio/mpeg",
        }
    }
}

/// Content usage hint (`SHOUT_USAGE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ShoutUsage {
    #[default]
    Audio = 0x01,
    Visual = 0x02,
    Text = 0x04,
}

/// Metadata field keys (`SHOUT_META_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ShoutMetaKey {
    Name,
    Description,
    Genre,
    Url,
}

impl ShoutMetaKey {
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Description => "description",
            Self::Genre => "genre",
            Self::Url => "url",
        }
    }
}

/// Audio info field keys (`SHOUT_AI_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ShoutAudioInfoKey {
    Bitrate,
    Samplerate,
    Channels,
    Quality,
}

impl ShoutAudioInfoKey {
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::Bitrate => "bitrate",
            Self::Samplerate => "samplerate",
            Self::Channels => "channels",
            Self::Quality => "quality",
        }
    }
}

/// Status/error codes corresponding to `SHOUTERR_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ShoutStatus {
    Success = 0,
    Insane = -1,
    NoConnect = -2,
    NoLogin = -3,
    Socket = -4,
    Malloc = -5,
    Metadata = -6,
    Connected = -7,
    Unconnected = -8,
    Unsupported = -9,
    Busy = -10,
}

impl fmt::Display for ShoutStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::Success => "success",
            Self::Insane => "invalid parameters",
            Self::NoConnect => "cannot connect to server",
            Self::NoLogin => "server login failed",
            Self::Socket => "socket error",
            Self::Malloc => "out of memory",
            Self::Metadata => "metadata update failed",
            Self::Connected => "already connected",
            Self::Unconnected => "not connected",
            Self::Unsupported => "unsupported operation",
            Self::Busy => "socket busy",
        };
        write!(f, "{msg}")
    }
}

/// Diagnostic log level emitted by the module (`msg_Dbg`, `msg_Warn`, `msg_Err`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ShoutLogLevel {
    Debug,
    Warn,
    Error,
}

/// Log entry captured by `ShoutAccessOut` for diagnostics and testing.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ShoutLogEntry {
    pub level: ShoutLogLevel,
    pub message: String,
}

/// Parsed destination URL (`vlc_url_t` subset used by `shout.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ShoutUrl {
    pub protocol: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl Default for ShoutUrl {
    fn default() -> Self {
        Self {
            protocol: None,
            username: None,
            password: None,
            host: String::new(),
            port: SHOUT_DEFAULT_PORT,
            path: "/".to_owned(),
        }
    }
}

/// Parses a VLC `sout-shout` destination path, including backward compatibility
/// with `bind@path` / schemeless `host:port/mount` syntax (`"//%s"` fallback).
pub fn parse_shout_url(raw_path: &str) -> VlcResult<ShoutUrl> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Err(VlcError::InvalidArg("empty shout destination".to_owned()));
    }

    if let Some(parsed) = try_parse_url(trimmed)? {
        if !parsed.host.is_empty() {
            return Ok(parsed);
        }
    }

    // Backward compatibility with bind@path or schemeless host:port/mount syntax:
    // upstream prepends "//" and re-parses when url.psz_host == NULL.
    let prefixed = format!("//{trimmed}");
    let parsed = try_parse_url(&prefixed)?
        .ok_or_else(|| VlcError::InvalidArg(format!("invalid shout URL: {raw_path}")))?;
    if parsed.host.is_empty() {
        return Err(VlcError::InvalidArg(format!(
            "missing host in shout URL: {raw_path}"
        )));
    }
    Ok(parsed)
}

fn try_parse_url(input: &str) -> VlcResult<Option<ShoutUrl>> {
    let (protocol, rest) = if let Some(idx) = input.find("://") {
        let proto = &input[..idx];
        if proto.is_empty()
            || !proto
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.')
        {
            return Ok(None);
        }
        (Some(proto.to_owned()), &input[idx + 3..])
    } else if let Some(stripped) = input.strip_prefix("//") {
        (None, stripped)
    } else {
        // Without "://" or "//", host is absent (mirrors vlc_UrlParse).
        return Ok(None);
    };

    let (authority, path_part) = match rest.find('/') {
        Some(slash_idx) => (&rest[..slash_idx], &rest[slash_idx..]),
        None => (rest, "/"),
    };

    let (userinfo, hostport) = match authority.rsplit_once('@') {
        Some((u, hp)) => (Some(u), hp),
        None => (None, authority),
    };

    let (username, password) = match userinfo {
        Some(ui) => match ui.split_once(':') {
            Some((u, p)) => (
                non_empty_string(u),
                Some(p.to_owned()),
            ),
            None => (non_empty_string(ui), None),
        },
        None => (None, None),
    };

    let (host, port) = parse_host_port(hostport)?;
    let path = if path_part.is_empty() {
        "/".to_owned()
    } else {
        path_part.to_owned()
    };

    Ok(Some(ShoutUrl {
        protocol,
        username,
        password,
        host,
        port: if port == 0 { SHOUT_DEFAULT_PORT } else { port },
        path,
    }))
}

fn parse_host_port(hostport: &str) -> VlcResult<(String, u16)> {
    if hostport.is_empty() {
        return Ok((String::new(), SHOUT_DEFAULT_PORT));
    }
    if let Some(after_bracket) = hostport.strip_prefix('[') {
        let Some(end_bracket) = after_bracket.find(']') else {
            return Err(VlcError::InvalidArg(format!(
                "unterminated IPv6 host: {hostport}"
            )));
        };
        let host = after_bracket[..end_bracket].to_owned();
        let rem = &after_bracket[end_bracket + 1..];
        let port = if let Some(port_str) = rem.strip_prefix(':') {
            parse_port(port_str)?
        } else if rem.is_empty() {
            SHOUT_DEFAULT_PORT
        } else {
            return Err(VlcError::InvalidArg(format!(
                "unexpected trailing host characters: {hostport}"
            )));
        };
        return Ok((host, port));
    }

    match hostport.rsplit_once(':') {
        Some((h, p)) => {
            let port = if p.is_empty() {
                SHOUT_DEFAULT_PORT
            } else {
                parse_port(p)?
            };
            Ok((h.to_owned(), port))
        }
        None => Ok((hostport.to_owned(), SHOUT_DEFAULT_PORT)),
    }
}

fn parse_port(s: &str) -> VlcResult<u16> {
    let port: i32 = s
        .parse()
        .map_err(|_| VlcError::InvalidArg(format!("invalid port: {s}")))?;
    if port <= 0 {
        Ok(SHOUT_DEFAULT_PORT)
    } else if port > u16::MAX as i32 {
        Err(VlcError::InvalidArg(format!("port out of range: {s}")))
    } else {
        Ok(port as u16)
    }
}

fn non_empty_string(s: &str) -> Option<String> {
    if s.is_empty() {
        None
    } else {
        Some(s.to_owned())
    }
}

/// Configuration options parsed from `sout-shout-*` chain variables.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ShoutConfig {
    pub name: Option<String>,
    pub description: Option<String>,
    pub mp3: bool,
    pub genre: Option<String>,
    pub url: Option<String>,
    pub bitrate: Option<String>,
    pub samplerate: Option<String>,
    pub channels: Option<String>,
    pub quality: Option<String>,
    pub public: bool,
    pub agent: String,
    /// Access name (`"shout"` or `"stream"`), used by `ACCESS_OUT_CONTROLS_PACE`.
    pub access_name: String,
    /// Maximum connection attempts in `open()` (`None` = unlimited retries matching C `while`).
    pub max_connect_attempts: Option<usize>,
    /// Delay between failed `open()` connection rounds (default `SHOUT_RETRY_DELAY` = 30s).
    pub retry_delay: VlcTick,
}

impl Default for ShoutConfig {
    fn default() -> Self {
        Self {
            name: Some(DEFAULT_NAME.to_owned()),
            description: Some(DEFAULT_DESCRIPTION.to_owned()),
            mp3: DEFAULT_MP3,
            genre: Some(DEFAULT_GENRE.to_owned()),
            url: Some(DEFAULT_URL.to_owned()),
            bitrate: None,
            samplerate: None,
            channels: None,
            quality: None,
            public: DEFAULT_PUBLIC,
            agent: SHOUT_DEFAULT_AGENT.to_owned(),
            access_name: MODULE_SHORTCUT.to_owned(),
            max_connect_attempts: None,
            retry_delay: SHOUT_RETRY_DELAY,
        }
    }
}

impl ShoutConfig {
    /// Applies option pairs (e.g. from `config_ChainParse` with `sout-shout-` prefix or raw option names).
    pub fn apply_options<'a, I>(&mut self, options: I)
    where
        I: IntoIterator<Item = (&'a str, &'a VlcValue)>,
    {
        for (raw_key, val) in options {
            let key = raw_key.strip_prefix(SOUT_CFG_PREFIX).unwrap_or(raw_key);
            match key {
                "name" => self.name = value_non_empty_string(val),
                "description" => self.description = value_non_empty_string(val),
                "mp3" => {
                    if let Some(b) = value_as_bool(val) {
                        self.mp3 = b;
                    }
                }
                "genre" => self.genre = value_non_empty_string(val),
                "url" => self.url = value_non_empty_string(val),
                "bitrate" => self.bitrate = value_non_empty_string(val),
                "samplerate" => self.samplerate = value_non_empty_string(val),
                "channels" => self.channels = value_non_empty_string(val),
                "quality" => self.quality = value_non_empty_string(val),
                "public" => {
                    if let Some(b) = value_as_bool(val) {
                        self.public = b;
                    }
                }
                _ => {}
            }
        }
    }
}

fn value_non_empty_string(val: &VlcValue) -> Option<String> {
    match val {
        VlcValue::String(s) if !s.is_empty() => Some(s.clone()),
        VlcValue::String(_) => None,
        VlcValue::Int(i) => Some(i.to_string()),
        VlcValue::Float(f) => Some(f.to_string()),
        VlcValue::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn value_as_bool(val: &VlcValue) -> Option<bool> {
    match val {
        VlcValue::Bool(b) => Some(*b),
        VlcValue::Int(i) => Some(*i != 0),
        VlcValue::String(s) => match s.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Some(true),
            "0" | "false" | "no" | "off" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

/// Parameters held by a `shout_t` handle before and during connection.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ShoutParams {
    pub host: String,
    pub port: u16,
    pub protocol: ShoutProtocol,
    pub password: Option<String>,
    pub mount: String,
    pub user: Option<String>,
    pub agent: String,
    pub format: ShoutFormat,
    pub usage: ShoutUsage,
    pub public: bool,
    pub meta: HashMap<ShoutMetaKey, String>,
    pub audio_info: HashMap<ShoutAudioInfoKey, String>,
}

impl Default for ShoutParams {
    fn default() -> Self {
        Self {
            host: String::new(),
            port: SHOUT_DEFAULT_PORT,
            protocol: ShoutProtocol::Icy,
            password: None,
            mount: "/".to_owned(),
            user: Some("source".to_owned()),
            agent: SHOUT_DEFAULT_AGENT.to_owned(),
            format: ShoutFormat::Ogg,
            usage: ShoutUsage::Audio,
            public: false,
            meta: HashMap::new(),
            audio_info: HashMap::new(),
        }
    }
}

impl ShoutParams {
    /// Builds the `Icecast 2.x` HTTP `SOURCE` request header (`SHOUT_PROTOCOL_HTTP`).
    pub fn build_http_source_request(&self) -> String {
        let mount = if self.mount.starts_with('/') {
            self.mount.as_str()
        } else {
            "/"
        };
        let mut out = format!("SOURCE {mount} HTTP/1.0\r\n");
        let user = self.user.as_deref().unwrap_or("source");
        let pass = self.password.as_deref().unwrap_or("");
        let creds = base64_encode(format!("{user}:{pass}").as_bytes());
        out.push_str(&format!("Authorization: Basic {creds}\r\n"));
        out.push_str(&format!("User-Agent: {}\r\n", self.agent));
        out.push_str(&format!("Content-Type: {}\r\n", self.format.mime_type()));
        out.push_str(&format!(
            "ice-public: {}\r\n",
            if self.public { "1" } else { "0" }
        ));
        if let Some(v) = self.meta.get(&ShoutMetaKey::Name) {
            out.push_str(&format!("ice-name: {v}\r\n"));
        }
        if let Some(v) = self.meta.get(&ShoutMetaKey::Description) {
            out.push_str(&format!("ice-description: {v}\r\n"));
        }
        if let Some(v) = self.meta.get(&ShoutMetaKey::Genre) {
            out.push_str(&format!("ice-genre: {v}\r\n"));
        }
        if let Some(v) = self.meta.get(&ShoutMetaKey::Url) {
            out.push_str(&format!("ice-url: {v}\r\n"));
        }
        if !self.audio_info.is_empty() {
            let mut pairs: Vec<String> = Vec::new();
            for key in [
                ShoutAudioInfoKey::Bitrate,
                ShoutAudioInfoKey::Samplerate,
                ShoutAudioInfoKey::Channels,
                ShoutAudioInfoKey::Quality,
            ] {
                if let Some(v) = self.audio_info.get(&key) {
                    pairs.push(format!("{}={v}", key.as_key()));
                }
            }
            if !pairs.is_empty() {
                out.push_str(&format!("ice-audio-info: {}\r\n", pairs.join(";")));
            }
        }
        out.push_str("\r\n");
        out
    }

    /// Builds the Shoutcast ICY handshake header (`SHOUT_PROTOCOL_ICY`).
    pub fn build_icy_handshake(&self) -> String {
        let pass = self.password.as_deref().unwrap_or("");
        let mut out = format!("{pass}\r\n");
        if let Some(v) = self.meta.get(&ShoutMetaKey::Name) {
            out.push_str(&format!("icy-name:{v}\r\n"));
        }
        if let Some(v) = self.meta.get(&ShoutMetaKey::Genre) {
            out.push_str(&format!("icy-genre:{v}\r\n"));
        }
        if let Some(v) = self.meta.get(&ShoutMetaKey::Url) {
            out.push_str(&format!("icy-url:{v}\r\n"));
        }
        out.push_str(&format!(
            "icy-pub:{}\r\n",
            if self.public { "1" } else { "0" }
        ));
        if let Some(br) = self.audio_info.get(&ShoutAudioInfoKey::Bitrate) {
            out.push_str(&format!("icy-br:{br}\r\n"));
        }
        out.push_str(&format!("content-type:{}\r\n", self.format.mime_type()));
        out.push_str("\r\n");
        out
    }
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Abstract `libshout` transport backend (`shout_t` operations).
pub trait ShoutTransport {
    fn open(&mut self, params: &ShoutParams) -> Result<(), ShoutStatus>;
    fn close(&mut self);
    fn is_connected(&self) -> bool;
    fn send(&mut self, data: &[u8]) -> Result<(), ShoutStatus>;
    fn sync(&mut self);
    fn last_error(&self) -> &str;
    fn sleep(&mut self, delay: VlcTick);
}

/// Pure-Rust `std::net::TcpStream` implementation of the Icecast/Shoutcast wire client.
#[derive(Debug)]
pub struct TcpShoutTransport {
    stream: Option<TcpStream>,
    connected: bool,
    last_error: String,
    connect_timeout: Duration,
    last_sync: Option<Instant>,
}

impl Default for TcpShoutTransport {
    fn default() -> Self {
        Self::new(Duration::from_secs(10))
    }
}

impl TcpShoutTransport {
    pub fn new(connect_timeout: Duration) -> Self {
        Self {
            stream: None,
            connected: false,
            last_error: String::new(),
            connect_timeout,
            last_sync: None,
        }
    }
}

impl ShoutTransport for TcpShoutTransport {
    fn open(&mut self, params: &ShoutParams) -> Result<(), ShoutStatus> {
        self.close();
        let addr = format!("{}:{}", params.host, params.port);
        let mut stream = match TcpStream::connect(&addr) {
            Ok(s) => s,
            Err(e) => {
                self.last_error = format!("connect to {addr} failed: {e}");
                return Err(ShoutStatus::NoConnect);
            }
        };
        let _ = stream.set_read_timeout(Some(self.connect_timeout));
        let _ = stream.set_write_timeout(Some(self.connect_timeout));

        let handshake = match params.protocol {
            ShoutProtocol::Http => params.build_http_source_request(),
            ShoutProtocol::Icy => params.build_icy_handshake(),
            ShoutProtocol::XAudioCast => {
                self.last_error = "XAudioCast protocol unsupported".to_owned();
                return Err(ShoutStatus::Unsupported);
            }
        };

        if let Err(e) = stream.write_all(handshake.as_bytes()) {
            self.last_error = format!("handshake write failed: {e}");
            return Err(ShoutStatus::Socket);
        }

        let mut resp_buf = [0u8; 512];
        let n = match stream.read(&mut resp_buf) {
            Ok(n) if n > 0 => n,
            Ok(_) => {
                self.last_error = "server closed connection during handshake".to_owned();
                return Err(ShoutStatus::NoLogin);
            }
            Err(e) => {
                self.last_error = format!("handshake read failed: {e}");
                return Err(ShoutStatus::Socket);
            }
        };

        let resp = String::from_utf8_lossy(&resp_buf[..n]);
        let ok = match params.protocol {
            ShoutProtocol::Http => resp.starts_with("HTTP/1.0 200") || resp.starts_with("HTTP/1.1 200"),
            ShoutProtocol::Icy => resp.contains("OK2") || resp.starts_with("OK"),
            ShoutProtocol::XAudioCast => false,
        };
        if !ok {
            self.last_error = format!("server rejected login: {}", resp.trim());
            return Err(ShoutStatus::NoLogin);
        }

        self.stream = Some(stream);
        self.connected = true;
        self.last_error.clear();
        self.last_sync = Some(Instant::now());
        Ok(())
    }

    fn close(&mut self) {
        self.stream = None;
        self.connected = false;
        self.last_sync = None;
    }

    fn is_connected(&self) -> bool {
        self.connected
    }

    fn send(&mut self, data: &[u8]) -> Result<(), ShoutStatus> {
        let Some(stream) = self.stream.as_mut() else {
            self.last_error = "not connected".to_owned();
            return Err(ShoutStatus::Unconnected);
        };
        if let Err(e) = stream.write_all(data) {
            self.connected = false;
            self.last_error = format!("socket write failed: {e}");
            return Err(ShoutStatus::Socket);
        }
        Ok(())
    }

    fn sync(&mut self) {
        self.last_sync = Some(Instant::now());
    }

    fn last_error(&self) -> &str {
        &self.last_error
    }

    fn sleep(&mut self, delay: VlcTick) {
        let ms = ms_from_vlc_tick(delay);
        if ms > 0 {
            std::thread::sleep(Duration::from_millis(ms as u64));
        }
    }
}

/// Control queries corresponding to `sout_access_out_query_e` in `shout.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum AccessOutControl {
    /// `ACCESS_OUT_CONTROLS_PACE` -> `bool`.
    ControlsPace,
    /// Any unsupported query identifier.
    Unknown(i32),
}

/// Result of a `Control()` call.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AccessOutControlResult {
    ControlsPace(bool),
}

/// Pure-Rust representation of `sout_access_out_t` + `sout_access_out_sys_t` for `shout.c`.
#[derive(Debug)]
pub struct ShoutAccessOut<T: ShoutTransport> {
    params: ShoutParams,
    transport: T,
    access_name: String,
    logs: Vec<ShoutLogEntry>,
    opened: bool,
}

impl<T: ShoutTransport> ShoutAccessOut<T> {
    /// Opens the shout access output (`Open()` in `shout.c`).
    pub fn open(
        destination: &str,
        config: &ShoutConfig,
        mut transport: T,
    ) -> VlcResult<Self> {
        let url = parse_shout_url(destination)?;
        let mut logs = Vec::new();
        let mut params = ShoutParams {
            host: url.host.clone(),
            port: url.port,
            protocol: ShoutProtocol::Icy,
            password: url.password.clone(),
            mount: url.path.clone(),
            user: url.username.clone(),
            agent: config.agent.clone(),
            format: if config.mp3 {
                ShoutFormat::Mp3
            } else {
                ShoutFormat::Ogg
            },
            usage: ShoutUsage::Audio,
            public: config.public,
            meta: HashMap::new(),
            audio_info: HashMap::new(),
        };

        if let Some(name) = &config.name {
            params.meta.insert(ShoutMetaKey::Name, name.clone());
        }
        if let Some(desc) = &config.description {
            params.meta.insert(ShoutMetaKey::Description, desc.clone());
        }
        if let Some(genre) = &config.genre {
            params.meta.insert(ShoutMetaKey::Genre, genre.clone());
        }
        if let Some(meta_url) = &config.url {
            params.meta.insert(ShoutMetaKey::Url, meta_url.clone());
        }

        // Don't force bitrate to 0; only set when non-empty (shout.c lines 245-264).
        if let Some(bitrate) = &config.bitrate {
            params
                .audio_info
                .insert(ShoutAudioInfoKey::Bitrate, bitrate.clone());
        } else {
            logs.push(ShoutLogEntry {
                level: ShoutLogLevel::Warn,
                message: "no bitrate information specified (required for listing the server as public on the shoutcast website)".to_owned(),
            });
        }

        if let Some(sr) = &config.samplerate {
            params
                .audio_info
                .insert(ShoutAudioInfoKey::Samplerate, sr.clone());
        }
        if let Some(ch) = &config.channels {
            params
                .audio_info
                .insert(ShoutAudioInfoKey::Channels, ch.clone());
        }
        if let Some(q) = &config.quality {
            params
                .audio_info
                .insert(ShoutAudioInfoKey::Quality, q.clone());
        }

        // Connect at startup, cycling through ICY then HTTP (shout.c lines 317-373).
        let mut attempts = 0usize;
        while !transport.is_connected() {
            if let Some(limit) = config.max_connect_attempts {
                if attempts >= limit {
                    break;
                }
            }
            attempts += 1;

            transport.close();
            params.protocol = ShoutProtocol::Icy;
            if transport.open(&params).is_ok() {
                logs.push(ShoutLogEntry {
                    level: ShoutLogLevel::Debug,
                    message: "connected using 'icy' (shoutcast) protocol".to_owned(),
                });
                break;
            }
            logs.push(ShoutLogEntry {
                level: ShoutLogLevel::Warn,
                message: "failed to connect using 'icy' (shoutcast) protocol".to_owned(),
            });

            transport.close();
            params.protocol = ShoutProtocol::Http;
            if transport.open(&params).is_ok() {
                logs.push(ShoutLogEntry {
                    level: ShoutLogLevel::Debug,
                    message: "connected using 'http' (icecast 2.x) protocol".to_owned(),
                });
                break;
            }
            logs.push(ShoutLogEntry {
                level: ShoutLogLevel::Warn,
                message: "failed to connect using 'http' (icecast 2.x) protocol".to_owned(),
            });

            if !transport.is_connected() {
                if let Some(limit) = config.max_connect_attempts {
                    if attempts >= limit {
                        break;
                    }
                }
                logs.push(ShoutLogEntry {
                    level: ShoutLogLevel::Warn,
                    message: "unable to establish connection, retrying...".to_owned(),
                });
                transport.sleep(config.retry_delay);
            }
        }

        if !transport.is_connected() {
            let err_msg = format!(
                "failed to open shout stream to {}:{}{}: {}",
                params.host,
                params.port,
                params.mount,
                transport.last_error()
            );
            logs.push(ShoutLogEntry {
                level: ShoutLogLevel::Error,
                message: err_msg.clone(),
            });
            return Err(VlcError::Generic(err_msg));
        }

        logs.push(ShoutLogEntry {
            level: ShoutLogLevel::Debug,
            message: format!(
                "shout access output opened ({}@{}:{}{})",
                params.user.as_deref().unwrap_or(""),
                params.host,
                params.port,
                params.mount
            ),
        });

        Ok(Self {
            params,
            transport,
            access_name: config.access_name.clone(),
            logs,
            opened: true,
        })
    }

    /// Writes a chain of `VlcFrame`s (`Write()` in `shout.c`).
    ///
    /// Calls `shout_sync()` once at entry, sends each frame, and on send failure
    /// closes and attempts a single `shout_open()` + `shout_sync()` reconnect.
    pub fn write(&mut self, frames: &[VlcFrame]) -> VlcResult<usize> {
        if !self.opened {
            return Err(VlcError::Generic("shout access output is closed".to_owned()));
        }

        let mut total_written = 0usize;
        self.transport.sync();

        for frame in frames {
            match self.transport.send(&frame.data) {
                Ok(()) => {
                    total_written += frame.data.len();
                }
                Err(_) => {
                    let err_detail = self.transport.last_error().to_owned();
                    self.logs.push(ShoutLogEntry {
                        level: ShoutLogLevel::Error,
                        message: format!("cannot write to stream: {err_detail}"),
                    });

                    self.transport.close();
                    self.logs.push(ShoutLogEntry {
                        level: ShoutLogLevel::Warn,
                        message: "server unavailable? trying to reconnect...".to_owned(),
                    });

                    if self.transport.open(&self.params).is_ok() {
                        self.transport.sync();
                        self.logs.push(ShoutLogEntry {
                            level: ShoutLogLevel::Warn,
                            message: "reconnected to server".to_owned(),
                        });
                    } else {
                        self.logs.push(ShoutLogEntry {
                            level: ShoutLogLevel::Error,
                            message: "failed to reconnect to server".to_owned(),
                        });
                        return Err(VlcError::Generic(
                            "failed to reconnect to server".to_owned(),
                        ));
                    }
                }
            }
        }

        Ok(total_written)
    }

    /// Handles `sout_access_out_t::pf_control` (`Control()` in `shout.c`).
    pub fn control(&self, query: AccessOutControl) -> VlcResult<AccessOutControlResult> {
        match query {
            AccessOutControl::ControlsPace => {
                // *pb = strcmp( p_access->psz_access, "stream" );
                Ok(AccessOutControlResult::ControlsPace(
                    self.access_name != "stream",
                ))
            }
            AccessOutControl::Unknown(code) => Err(VlcError::Generic(format!(
                "unsupported access_out control query {code}"
            ))),
        }
    }

    /// Closes the shout connection (`Close()` in `shout.c`).
    pub fn close(&mut self) {
        if self.opened {
            self.transport.close();
            self.opened = false;
            self.logs.push(ShoutLogEntry {
                level: ShoutLogLevel::Debug,
                message: "shout access output closed".to_owned(),
            });
        }
    }

    pub fn params(&self) -> &ShoutParams {
        &self.params
    }

    pub fn logs(&self) -> &[ShoutLogEntry] {
        &self.logs
    }

    pub fn is_open(&self) -> bool {
        self.opened
    }

    pub fn transport(&self) -> &T {
        &self.transport
    }
}

impl<T: ShoutTransport> Drop for ShoutAccessOut<T> {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockTransport {
        connected: bool,
        open_outcomes: Vec<Result<(), ShoutStatus>>,
        send_outcomes: Vec<Result<(), ShoutStatus>>,
        tried_protocols: Vec<ShoutProtocol>,
        sent_chunks: Vec<Vec<u8>>,
        sync_count: usize,
        sleep_calls: Vec<VlcTick>,
        err_msg: String,
    }

    impl ShoutTransport for MockTransport {
        fn open(&mut self, params: &ShoutParams) -> Result<(), ShoutStatus> {
            self.tried_protocols.push(params.protocol);
            let outcome = if self.open_outcomes.is_empty() {
                Ok(())
            } else {
                self.open_outcomes.remove(0)
            };
            match outcome {
                Ok(()) => {
                    self.connected = true;
                    self.err_msg.clear();
                    Ok(())
                }
                Err(status) => {
                    self.connected = false;
                    self.err_msg = status.to_string();
                    Err(status)
                }
            }
        }

        fn close(&mut self) {
            self.connected = false;
        }

        fn is_connected(&self) -> bool {
            self.connected
        }

        fn send(&mut self, data: &[u8]) -> Result<(), ShoutStatus> {
            let outcome = if self.send_outcomes.is_empty() {
                Ok(())
            } else {
                self.send_outcomes.remove(0)
            };
            match outcome {
                Ok(()) => {
                    self.sent_chunks.push(data.to_vec());
                    Ok(())
                }
                Err(status) => {
                    self.connected = false;
                    self.err_msg = status.to_string();
                    Err(status)
                }
            }
        }

        fn sync(&mut self) {
            self.sync_count += 1;
        }

        fn last_error(&self) -> &str {
            &self.err_msg
        }

        fn sleep(&mut self, delay: VlcTick) {
            self.sleep_calls.push(delay);
        }
    }

    #[test]
    fn url_parsing_and_default_port_fallback() {
        // Explicit URL with credentials, custom port, and mount
        let u1 = parse_shout_url("http://dj:secret@ice.example.org:8005/live.ogg").unwrap();
        assert_eq!(u1.username.as_deref(), Some("dj"));
        assert_eq!(u1.password.as_deref(), Some("secret"));
        assert_eq!(u1.host, "ice.example.org");
        assert_eq!(u1.port, 8005);
        assert_eq!(u1.path, "/live.ogg");

        // Schemeless bind@path compatibility ("//%s" fallback) + default port 8000
        let u2 = parse_shout_url("source:hackme@localhost/stream.mp3").unwrap();
        assert_eq!(u2.username.as_deref(), Some("source"));
        assert_eq!(u2.password.as_deref(), Some("hackme"));
        assert_eq!(u2.host, "localhost");
        assert_eq!(u2.port, SHOUT_DEFAULT_PORT);
        assert_eq!(u2.path, "/stream.mp3");
    }

    #[test]
    fn protocol_fallback_icy_to_http_and_retry() {
        let mut cfg = ShoutConfig::default();
        cfg.max_connect_attempts = Some(2);
        cfg.apply_options([
            ("sout-shout-mp3", &VlcValue::Bool(true)),
            ("sout-shout-bitrate", &VlcValue::String("128".to_owned())),
            ("sout-shout-public", &VlcValue::Bool(true)),
        ]);

        // Attempt 1: ICY fails, HTTP fails -> sleeps 30s -> Attempt 2: ICY fails, HTTP succeeds
        let transport = MockTransport {
            open_outcomes: vec![
                Err(ShoutStatus::NoConnect),
                Err(ShoutStatus::NoLogin),
                Err(ShoutStatus::NoConnect),
                Ok(()),
            ],
            ..Default::default()
        };

        let out = ShoutAccessOut::open("localhost:8000/radio", &cfg, transport).unwrap();
        assert_eq!(out.params().protocol, ShoutProtocol::Http);
        assert_eq!(out.params().format, ShoutFormat::Mp3);
        assert!(out.params().public);
        assert_eq!(
            out.params().audio_info.get(&ShoutAudioInfoKey::Bitrate).map(String::as_str),
            Some("128")
        );
        assert_eq!(
            out.transport().tried_protocols,
            vec![
                ShoutProtocol::Icy,
                ShoutProtocol::Http,
                ShoutProtocol::Icy,
                ShoutProtocol::Http,
            ]
        );
        assert_eq!(out.transport().sleep_calls, vec![SHOUT_RETRY_DELAY]);
    }

    #[test]
    fn write_reconnects_on_send_error_and_continues_chain() {
        let mut cfg = ShoutConfig::default();
        cfg.max_connect_attempts = Some(1);

        let transport = MockTransport {
            open_outcomes: vec![Ok(()), Ok(())],
            send_outcomes: vec![Ok(()), Err(ShoutStatus::Socket), Ok(())],
            ..Default::default()
        };

        let mut out = ShoutAccessOut::open("//source:pw@localhost:8000/ogg", &cfg, transport).unwrap();
        let frames = vec![
            VlcFrame::new(b"chunk1".to_vec()),
            VlcFrame::new(b"drop_me".to_vec()),
            VlcFrame::new(b"chunk3".to_vec()),
        ];

        let written = out.write(&frames).unwrap();
        assert_eq!(written, b"chunk1".len() + b"chunk3".len());
        assert_eq!(
            out.transport().sent_chunks,
            vec![b"chunk1".to_vec(), b"chunk3".to_vec()]
        );
        // 1 initial sync + 1 sync after reconnect
        assert_eq!(out.transport().sync_count, 2);
    }

    #[test]
    fn control_pace_and_http_header_formatting() {
        let mut cfg = ShoutConfig::default();
        cfg.max_connect_attempts = Some(1);
        cfg.access_name = "shout".to_owned();
        let out = ShoutAccessOut::open("//u:p@host:8000/mount", &cfg, MockTransport::default()).unwrap();
        assert_eq!(
            out.control(AccessOutControl::ControlsPace).unwrap(),
            AccessOutControlResult::ControlsPace(true)
        );
        assert!(out.control(AccessOutControl::Unknown(99)).is_err());

        let mut stream_cfg = cfg;
        stream_cfg.access_name = "stream".to_owned();
        let stream_out =
            ShoutAccessOut::open("//u:p@host:8000/mount", &stream_cfg, MockTransport::default())
                .unwrap();
        assert_eq!(
            stream_out.control(AccessOutControl::ControlsPace).unwrap(),
            AccessOutControlResult::ControlsPace(false)
        );

        let req = out.params().build_http_source_request();
        assert!(req.starts_with("SOURCE /mount HTTP/1.0\r\n"));
        assert!(req.contains("Authorization: Basic dTpw\r\n"));
        assert!(req.contains("Content-Type: application/ogg\r\n"));
    }
}
