//! Pure-Rust port of `videolan/vlc` `modules/access/ftp.c` (FTP / FTPS / FTPES access & sout module).
//!
//! Upstream provenance:
//! - Source: `modules/access/ftp.c` (~1582 LOC) in `videolan/vlc`
//! - Copyright (C) 2001-2006 VLC authors and VideoLAN
//! - Copyright (C) 2006 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements:
//! - FTP, implicit FTPS (`ftps://`), and explicit FTPES (`ftpes://`) connection & login state machines
//! - RFC 959 / RFC 2428 command/reply framing (`SendCommand`, `RecvReply`, `RecvAnswer`, `EPSV`/`PASV`)
//! - RFC 1738 URL parsing and control-character sanitization
//! - RFC 3659 `MLST`/`MLSD` fact iteration and `ftp_mktime` timestamp parsing
//! - Unix (`ls -l`) and DOS (IIS) `LIST` entry parsing, plus `NLST` fallback
//! - Directory listing URI construction and stream input/output access control

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read as IoRead, Write as IoWrite};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};

use crate::prelude::*;

/// Default TCP port for plain FTP and explicit FTPES.
pub const IPPORT_FTP: u16 = 21;
/// Default TCP port for implicit FTPS.
pub const IPPORT_FTPS: u16 = 990;

/// Module shortname matching `set_shortname("FTP")`.
pub const MODULE_SHORTNAME: &str = "FTP";
/// Input module description.
pub const IN_DESCRIPTION: &str = "FTP input";
/// Upload output module description.
pub const OUT_DESCRIPTION: &str = "FTP upload output";

/// VLC option names and defaults declared by `modules/access/ftp.c`.
pub const OPT_FTP_USER: &str = "ftp-user";
pub const OPT_FTP_PWD: &str = "ftp-pwd";
pub const OPT_FTP_ACCOUNT: &str = "ftp-account";
pub const DEFAULT_FTP_ACCOUNT: &str = "anonymous";
pub const OPT_NETWORK_CACHING: &str = "network-caching";
pub const DEFAULT_NETWORK_CACHING_MS: i64 = 1_000;

/// Shortcuts registered by the FTP module.
pub const FTP_SHORTCUTS: [&str; 3] = ["ftp", "ftps", "ftpes"];

/// Minimum length of an RFC 3659 Section 2.3 `time-val` (`YYYYMMDDHHMMSS`).
const RFC3659_TIMEVAL_MIN: usize = 14;

/// TLS mode (`enum tls_mode_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TlsMode {
    #[default]
    None = 0,
    /// Implicit TLS (`ftps`).
    Implicit = 1,
    /// Explicit TLS via `AUTH TLS` (`ftpes`).
    Explicit = 2,
}

impl TlsMode {
    /// Determines TLS mode from an access scheme (`readTLSMode`).
    pub fn from_scheme(access: &str) -> Self {
        if access.starts_with("ftps") {
            Self::Implicit
        } else if access.starts_with("ftpes") {
            Self::Explicit
        } else {
            Self::None
        }
    }

    /// Returns the default port for this TLS mode.
    pub const fn default_port(self) -> u16 {
        match self {
            Self::Implicit => IPPORT_FTPS,
            Self::None | Self::Explicit => IPPORT_FTP,
        }
    }

    /// Returns the URL scheme string for this TLS mode.
    pub const fn scheme(self) -> &'static str {
        match self {
            Self::None => "ftp",
            Self::Implicit => "ftps",
            Self::Explicit => "ftpes",
        }
    }

    /// Returns the TLS session label for the command channel.
    pub const fn cmd_session_name(self) -> Option<&'static str> {
        match self {
            Self::Implicit => Some("ftps"),
            Self::Explicit => Some("ftpes"),
            Self::None => None,
        }
    }

    /// Returns the TLS session label for the data channel.
    pub const fn data_session_name(self) -> Option<&'static str> {
        match self {
            Self::Implicit => Some("ftps-data"),
            Self::Explicit => Some("ftpes-data"),
            Self::None => None,
        }
    }
}

/// Server capabilities discovered via `FEAT` (`ftp_features_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FtpFeatures {
    pub unicode: bool,
    pub authtls: bool,
    pub mlst: bool,
    pub list: bool,
}

impl FtpFeatures {
    /// Inspects a single `FEAT` response line (`FeaturesCheck`).
    pub fn check_feature(&mut self, feature: &str) {
        if contains_ascii_ignore_case(feature, "UTF8") {
            self.unicode = true;
        } else if contains_ascii_ignore_case(feature, "AUTH TLS") {
            self.authtls = true;
        }
        if contains_ascii_ignore_case(feature, "MLST") {
            self.mlst = true;
        }
    }
}

/// Directory entry type (`ITEM_TYPE_*` constants in VLC).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ItemType {
    #[default]
    Unknown,
    File,
    Directory,
}

/// Parsed URL fields (`vlc_url_t` subset used by `ftp.c`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct FtpUrl {
    pub protocol: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: String,
    pub port: u16,
    /// Path relative to the server's default directory (leading `/` stripped as per RFC 1738 §3.2).
    pub path: Option<String>,
}

/// Credentials passed to or retrieved by the FTP login flow.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FtpCredentials {
    pub username: Option<String>,
    pub password: Option<String>,
    pub account: String,
}

impl Default for FtpCredentials {
    fn default() -> Self {
        Self {
            username: None,
            password: None,
            account: DEFAULT_FTP_ACCOUNT.to_string(),
        }
    }
}

/// Provider abstraction for interactive/keystore credentials (`vlc_credential_get`).
pub trait CredentialProvider {
    /// Returns the next candidate credentials, or `None` if cancelled/exhausted.
    fn next_credentials(&mut self, host: &str, attempt: usize) -> Option<FtpCredentials>;
    /// Called when authentication succeeds (`vlc_credential_store`).
    fn store_credentials(&mut self, _creds: &FtpCredentials) {}
}

/// Static credential provider using URL and module option values.
#[derive(Debug, Clone)]
pub struct StaticCredentialProvider {
    initial: Option<FtpCredentials>,
}

impl StaticCredentialProvider {
    pub fn new(username: Option<String>, password: Option<String>, account: Option<String>) -> Self {
        Self {
            initial: Some(FtpCredentials {
                username,
                password,
                account: account.unwrap_or_else(|| DEFAULT_FTP_ACCOUNT.to_string()),
            }),
        }
    }
}

impl CredentialProvider for StaticCredentialProvider {
    fn next_credentials(&mut self, _host: &str, attempt: usize) -> Option<FtpCredentials> {
        if attempt == 0 {
            self.initial.take()
        } else {
            None
        }
    }
}

/// Diagnostic sink matching VLC `msg_Dbg` / `msg_Info` / `msg_Warn` / `msg_Err`.
pub trait FtpLogger {
    fn log(&mut self, level: LogLevel, msg: &str);
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

/// No-op default logger.
#[derive(Debug, Default)]
pub struct NullLogger;

impl FtpLogger for NullLogger {
    fn log(&mut self, _level: LogLevel, _msg: &str) {}
}

/// Transport channel abstraction mirroring `vlc_tls_t`.
pub trait FtpChannel {
    fn write_all_bytes(&mut self, buf: &[u8]) -> VlcResult<usize>;
    fn read_line_crlf(&mut self) -> VlcResult<Option<String>>;
    fn read_bytes(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    fn peer_ip_string(&self) -> Option<String>;
    fn local_ipv4(&self) -> Option<[u8; 4]>;
    fn close(&mut self);
}

/// Factory/connector abstraction mirroring `vlc_tls_SocketOpenTCP` and `vlc_tls_ClientSessionCreate`.
pub trait FtpTransport {
    type Channel: FtpChannel;

    fn open_tcp(&mut self, host: &str, port: u16) -> VlcResult<Self::Channel>;

    fn upgrade_tls(
        &mut self,
        _channel: Self::Channel,
        _host: &str,
        _session_name: &str,
    ) -> VlcResult<Self::Channel> {
        Err(VlcError::Unsupported(
            "TLS upgrade requires a configured TLS provider".to_string(),
        ))
    }
}

/// Standard-library TCP channel for plain FTP connections.
pub struct StdTcpChannel {
    reader: Option<BufReader<TcpStream>>,
    peer_ip: Option<String>,
    local_v4: Option<[u8; 4]>,
}

impl StdTcpChannel {
    pub fn connect(host: &str, port: u16) -> VlcResult<Self> {
        let stream = TcpStream::connect((host, port))
            .map_err(|e| VlcError::Io(format!("TCP connect to {host}:{port} failed: {e}")))?;
        let peer_ip = stream.peer_addr().ok().map(|a| a.ip().to_string());
        let local_v4 = stream.local_addr().ok().and_then(|a| match a.ip() {
            IpAddr::V4(v4) => Some(v4.octets()),
            IpAddr::V6(_) => None,
        });
        Ok(Self {
            reader: Some(BufReader::new(stream)),
            peer_ip,
            local_v4,
        })
    }
}

impl FtpChannel for StdTcpChannel {
    fn write_all_bytes(&mut self, buf: &[u8]) -> VlcResult<usize> {
        let reader = self
            .reader
            .as_mut()
            .ok_or_else(|| VlcError::Io("channel closed".to_string()))?;
        reader
            .get_mut()
            .write_all(buf)
            .map_err(|e| VlcError::Io(format!("write failed: {e}")))?;
        Ok(buf.len())
    }

    fn read_line_crlf(&mut self) -> VlcResult<Option<String>> {
        let reader = self
            .reader
            .as_mut()
            .ok_or_else(|| VlcError::Io("channel closed".to_string()))?;
        let mut line = String::new();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| VlcError::Io(format!("read_line failed: {e}")))?;
        if n == 0 {
            return Ok(None);
        }
        while line.ends_with('\n') || line.ends_with('\r') {
            line.pop();
        }
        Ok(Some(line))
    }

    fn read_bytes(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let reader = self
            .reader
            .as_mut()
            .ok_or_else(|| VlcError::Io("channel closed".to_string()))?;
        reader
            .read(buf)
            .map_err(|e| VlcError::Io(format!("read failed: {e}")))
    }

    fn peer_ip_string(&self) -> Option<String> {
        self.peer_ip.clone()
    }

    fn local_ipv4(&self) -> Option<[u8; 4]> {
        self.local_v4
    }

    fn close(&mut self) {
        self.reader = None;
    }
}

/// Standard-library TCP transport (plain FTP only).
#[derive(Debug, Default)]
pub struct StdTcpTransport;

impl FtpTransport for StdTcpTransport {
    type Channel = StdTcpChannel;

    fn open_tcp(&mut self, host: &str, port: u16) -> VlcResult<Self::Channel> {
        StdTcpChannel::connect(host, port)
    }
}

/// Parsed FTP directory entry produced by `DirRead`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DirEntry {
    pub uri: String,
    pub name: String,
    pub item_type: ItemType,
    pub size: Option<u64>,
    pub mtime: Option<i64>,
}

/// Parsed Unix/DOS `LIST` entry.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ParsedListEntry {
    pub item_type: ItemType,
    pub size: u64,
    pub filename: String,
}

/// Stream control queries mirroring VLC's `STREAM_*` enum.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum StreamControl {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    CanDownload,
    GetSize,
    GetPtsDelay,
    SetPauseState(bool),
}

/// Stream control responses.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum StreamControlReply {
    Bool(bool),
    Size(u64),
    PtsDelay(VlcTick),
    Ack,
}

/// FTP access state (`struct access_sys_t`).
pub struct FtpAccess<T: FtpTransport, L: FtpLogger = NullLogger> {
    pub url: FtpUrl,
    pub features: FtpFeatures,
    pub tlsmode: TlsMode,
    pub cmd: Option<T::Channel>,
    pub data: Option<T::Channel>,
    pub epsv_ip: Option<String>,
    pub out: bool,
    pub offset: u64,
    pub size: Option<u64>,
    pub is_directory: bool,
    pub network_caching_ms: i64,
    pub transport: T,
    pub logger: L,
}

/// Checks for ASCII case-insensitive substring match without allocating.
fn contains_ascii_ignore_case(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack
        .as_bytes()
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
}

/// Sanitizes protocol arguments against RFC 1738 / Telnet IAC injection (`HasControlChar`).
pub fn has_control_char(s: &str) -> bool {
    s.bytes()
        .any(|b| (b < 0x20 && b != b'\t') || b == 0x7F || b == 0xFF)
}

/// Validates path character set matching `(features.unicode ? IsUTF8 : IsASCII)`.
pub fn is_valid_ftp_path(path: &str, unicode: bool) -> bool {
    if unicode {
        true // Rust `&str` is guaranteed valid UTF-8.
    } else {
        path.is_ascii()
    }
}

/// Percent-decodes a URI component (`vlc_uri_decode`).
pub fn uri_decode(input: &str) -> VlcResult<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).map_err(|_| VlcError::InvalidArg("non-UTF8 URI path".to_string()))
}

/// Percent-encodes a filename for FTP directory URI generation (`vlc_uri_encode`).
pub fn uri_encode(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Parses a URL in `vlc_UrlParseFixup` style into `FtpUrl`.
pub fn parse_url_fixup(raw: &str) -> VlcResult<FtpUrl> {
    let trimmed = raw.trim_start_matches('/');
    let (protocol, rest) = if let Some(idx) = trimmed.find("://") {
        (&trimmed[..idx], &trimmed[idx + 3..])
    } else {
        ("ftp", trimmed)
    };

    let (authority, path_part) = match rest.find('/') {
        Some(idx) => (&rest[..idx], Some(&rest[idx..])),
        None => (rest, None),
    };

    let (userinfo, hostport) = match authority.rfind('@') {
        Some(idx) => (Some(&authority[..idx]), &authority[idx + 1..]),
        None => (None, authority),
    };

    let (username, password) = match userinfo {
        Some(ui) => match ui.find(':') {
            Some(idx) => (
                Some(uri_decode(&ui[..idx])?),
                Some(uri_decode(&ui[idx + 1..])?),
            ),
            None => (Some(uri_decode(ui)?), None),
        },
        None => (None, None),
    };

    let (host, port) = if hostport.starts_with('[') {
        let close = hostport
            .find(']')
            .ok_or_else(|| VlcError::InvalidArg("unclosed IPv6 host bracket".to_string()))?;
        let h = &hostport[1..close];
        let after = &hostport[close + 1..];
        let p = if let Some(port_str) = after.strip_prefix(':') {
            port_str
                .parse::<u16>()
                .map_err(|_| VlcError::InvalidArg("invalid port".to_string()))?
        } else if after.is_empty() {
            0
        } else {
            return Err(VlcError::InvalidArg("invalid host suffix".to_string()));
        };
        (h.to_string(), p)
    } else if let Some(colon) = hostport.rfind(':') {
        let h = &hostport[..colon];
        let p = hostport[colon + 1..]
            .parse::<u16>()
            .map_err(|_| VlcError::InvalidArg("invalid port".to_string()))?;
        (h.to_string(), p)
    } else {
        (hostport.to_string(), 0)
    };

    Ok(FtpUrl {
        protocol: protocol.to_ascii_lowercase(),
        username,
        password,
        host,
        port,
        path: path_part.map(|s| s.to_string()),
    })
}

/// Parses and validates an FTP URL according to `parseURL` in `modules/access/ftp.c`.
pub fn parse_url(raw_path: &str, mode: TlsMode) -> VlcResult<FtpUrl> {
    if raw_path.is_empty() {
        return Err(VlcError::Generic("empty FTP URL".to_string()));
    }

    let mut url = parse_url_fixup(raw_path)?;
    if url.host.is_empty() {
        return Err(VlcError::Generic("missing FTP host".to_string()));
    }

    if url.port == 0 {
        url.port = mode.default_port();
    }

    if let Some(ref raw_p) = url.path {
        // RFC 1738 §3.2: strip the separating '/' so path is relative to login home.
        let mut p = raw_p.strip_prefix('/').unwrap_or(raw_p.as_str());
        if let Some(type_idx) = p.find(";type=") {
            let type_char = p.as_bytes().get(type_idx + 6).copied();
            p = &p[..type_idx];
            match type_char {
                Some(b'i' | b'I') => {}
                _ => {
                    return Err(VlcError::Generic(
                        "unsupported FTP ;type= parameter (only image/binary 'i' is supported)"
                            .to_string(),
                    ));
                }
            }
        }
        let decoded = uri_decode(p)?;
        if has_control_char(&decoded) {
            return Err(VlcError::Generic("invalid control characters in FTP path".to_string()));
        }
        url.path = Some(decoded);
    }

    Ok(url)
}

/// Iterator over an RFC 3659 `MLST`/`MLSD` facts prefix (`mlst_facts_iter`).
pub struct MlstFactsIter<'a> {
    rest: &'a str,
}

impl<'a> MlstFactsIter<'a> {
    pub fn new(facts: &'a str) -> Self {
        Self { rest: facts }
    }
}

impl<'a> Iterator for MlstFactsIter<'a> {
    type Item = (&'a str, Option<&'a str>);

    fn next(&mut self) -> Option<Self::Item> {
        if self.rest.is_empty() {
            return None;
        }
        let fact = match self.rest.find(';') {
            Some(idx) => {
                let f = &self.rest[..idx];
                self.rest = &self.rest[idx + 1..];
                f
            }
            None => {
                let f = self.rest;
                self.rest = "";
                f
            }
        };
        if fact.is_empty() {
            return None;
        }
        match fact.find('=') {
            Some(eq) => Some((&fact[..eq], Some(&fact[eq + 1..]))),
            None => Some((fact, None)),
        }
    }
}

/// Parses an RFC 3659 Section 2.3 `time-val` (`YYYYMMDDHHMMSS[.sss...]`) into seconds since UNIX epoch (`ftp_mktime`).
pub fn ftp_mktime(timeval: &str) -> Option<i64> {
    let bytes = timeval.as_bytes();
    if bytes.len() < RFC3659_TIMEVAL_MIN {
        return None;
    }
    if !bytes[..RFC3659_TIMEVAL_MIN].iter().all(|b| b.is_ascii_digit()) {
        return None;
    }

    if bytes.len() > RFC3659_TIMEVAL_MIN {
        if bytes[RFC3659_TIMEVAL_MIN] != b'.' {
            return None;
        }
        let frac = &bytes[RFC3659_TIMEVAL_MIN + 1..];
        if frac.is_empty() || !frac.iter().all(|b| b.is_ascii_digit()) {
            return None;
        }
    }

    let year: i64 = timeval[0..4].parse().ok()?;
    let mon: i64 = timeval[4..6].parse().ok()?;
    let mday: i64 = timeval[6..8].parse().ok()?;
    let hour: i64 = timeval[8..10].parse().ok()?;
    let min: i64 = timeval[10..12].parse().ok()?;
    let sec: i64 = timeval[12..14].parse().ok()?;

    if !(1000..=9999).contains(&year)
        || !(1..=12).contains(&mon)
        || !(1..=31).contains(&mday)
        || !(0..=23).contains(&hour)
        || !(0..=59).contains(&min)
        || !(0..=60).contains(&sec)
    {
        return None;
    }

    let days = days_from_civil(year, mon, mday);
    Some(days * 86_400 + hour * 3_600 + min * 60 + sec)
}

/// Converts a Gregorian `(year, month, day)` in UTC to days since `1970-01-01` (Howard Hinnant algorithm).
const fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m_adj = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * m_adj + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Skips leading `' '` / `'\t'` and the following whitespace-delimited token (`SkipToken`).
fn skip_token(s: &str) -> &str {
    let s = s.trim_start_matches([' ', '\t']);
    match s.find([' ', '\t']) {
        Some(idx) => &s[idx..],
        None => "",
    }
}

/// Parses a Unix `ls -l` style `LIST` line (`ParseListUnixEntry`).
pub fn parse_list_unix_entry(line: &str) -> Option<ParsedListEntry> {
    let bytes = line.as_bytes();
    if bytes.len() < 11 {
        return None;
    }

    let mut is_link = false;
    let item_type = match bytes[0] {
        b'd' => ItemType::Directory,
        b'-' => ItemType::File,
        b'l' => {
            is_link = true;
            ItemType::Unknown
        }
        _ => return None,
    };

    if bytes[10] != b' ' && bytes[10] != b'\t' {
        return None;
    }

    let mut p = &line[10..];
    p = skip_token(p); // link count
    p = skip_token(p); // owner
    p = skip_token(p); // group

    p = p.trim_start_matches([' ', '\t']);
    let size_end = p
        .bytes()
        .position(|b| !b.is_ascii_digit())
        .unwrap_or(p.len());
    if size_end == 0 {
        return None;
    }
    let size: u64 = p[..size_end].parse().ok()?;
    p = skip_token(p);

    p = skip_token(p); // month
    p = skip_token(p); // day
    p = skip_token(p); // time or year

    p = p.trim_start_matches([' ', '\t']);
    if p.is_empty() {
        return None;
    }

    let filename = if is_link {
        match p.rfind(" -> ") {
            Some(idx) => p[..idx].to_string(),
            None => p.to_string(),
        }
    } else {
        p.to_string()
    };

    Some(ParsedListEntry {
        item_type,
        size,
        filename,
    })
}

/// Parses a DOS/IIS style `LIST` line (`ParseListDosEntry`).
pub fn parse_list_dos_entry(line: &str) -> Option<ParsedListEntry> {
    let mut p = line;
    let (_mm, rest) = take_uint_max(p, 2)?;
    let rest = rest.strip_prefix('-')?;
    let (_dd, rest) = take_uint_max(rest, 2)?;
    let rest = rest.strip_prefix('-')?;
    let (_yy, rest) = take_uint_max(rest, 4)?;

    let rest = rest.trim_start_matches([' ', '\t']);
    let (_hh, rest) = take_uint_max(rest, 2)?;
    let rest = rest.strip_prefix(':')?;
    let (_mi, rest) = take_uint_max(rest, 2)?;

    p = rest;
    if p.starts_with('A') || p.starts_with('P') {
        p = p
            .strip_prefix("AM")
            .or_else(|| p.strip_prefix("PM"))?;
    }

    p = p.trim_start_matches([' ', '\t']);
    let (item_type, size) = if p.starts_with("<DIR>") {
        (ItemType::Directory, 0)
    } else {
        let len = p
            .bytes()
            .position(|b| !b.is_ascii_digit())
            .unwrap_or(p.len());
        if len == 0 {
            return None;
        }
        let sz: u64 = p[..len].parse().ok()?;
        (ItemType::File, sz)
    };

    p = skip_token(p);
    p = p.trim_start_matches([' ', '\t']);
    if p.is_empty() {
        return None;
    }

    Some(ParsedListEntry {
        item_type,
        size,
        filename: p.to_string(),
    })
}

fn take_uint_max(s: &str, max_digits: usize) -> Option<(u32, &str)> {
    let s = s.trim_start_matches([' ', '\t']);
    let count = s
        .bytes()
        .take(max_digits)
        .take_while(|b| b.is_ascii_digit())
        .count();
    if count == 0 {
        return None;
    }
    let val: u32 = s[..count].parse().ok()?;
    Some((val, &s[count..]))
}

/// Parses an `EPSV` passive response (`229 Entering Extended Passive Mode (|||port|)`).
pub fn parse_epsv_response(arg: &str) -> VlcResult<u16> {
    let open = arg
        .find('(')
        .ok_or_else(|| VlcError::Generic("cannot parse EPSV response: missing '('".to_string()))?;
    let after_open = &arg.as_bytes()[open + 1..];
    if after_open.len() < 4 {
        return Err(VlcError::Generic("cannot parse EPSV response: too short".to_string()));
    }
    // Skip 3 delimiter bytes (`(%*3c%u`)
    let rest = &after_open[3..];
    let digits_len = rest
        .iter()
        .position(|b| !b.is_ascii_digit())
        .unwrap_or(rest.len());
    if digits_len == 0 {
        return Err(VlcError::Generic("cannot parse EPSV port".to_string()));
    }
    let port_str = std::str::from_utf8(&rest[..digits_len])
        .map_err(|_| VlcError::Generic("invalid EPSV port".to_string()))?;
    let port: u16 = port_str
        .parse()
        .map_err(|_| VlcError::Generic("invalid EPSV port".to_string()))?;
    Ok(port)
}

/// Parses a `PASV` response (`227 Entering Passive Mode (a1,a2,a3,a4,p1,p2)`).
pub fn parse_pasv_response(
    arg: &str,
    expected_ipv4: Option<[u8; 4]>,
) -> VlcResult<([u8; 4], u16)> {
    let open = arg
        .find('(')
        .ok_or_else(|| VlcError::Generic("cannot parse PASV response: missing '('".to_string()))?;
    let inner = &arg[open + 1..];
    let end = inner.find(')').unwrap_or(inner.len());
    let nums: Vec<u8> = inner[..end]
        .split(',')
        .take(6)
        .map(|part| part.trim().parse::<u8>())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| VlcError::Generic("cannot parse PASV address tuple".to_string()))?;
    if nums.len() < 6 {
        return Err(VlcError::Generic("incomplete PASV address tuple".to_string()));
    }

    let ip = [nums[0], nums[1], nums[2], nums[3]];
    if let Some(expected) = expected_ipv4 {
        if ip != expected {
            return Err(VlcError::Generic(
                "PASV IPv4 address does not match command connection".to_string(),
            ));
        }
    }

    let port = ((nums[4] as u16) << 8) | (nums[5] as u16);
    Ok((ip, port))
}

/// Builds the full item URI for `DirRead`.
pub fn build_dir_entry_uri(
    tlsmode: TlsMode,
    url: &FtpUrl,
    encoded_filename: &str,
) -> String {
    let mut uri = String::new();
    uri.push_str(tlsmode.scheme());
    uri.push_str("://");

    if url.host.contains(':') {
        uri.push('[');
        uri.push_str(&url.host);
        uri.push(']');
    } else {
        uri.push_str(&url.host);
    }

    if url.port != tlsmode.default_port() {
        uri.push(':');
        uri.push_str(&url.port.to_string());
    }

    uri.push('/');
    if let Some(ref base_path) = url.path {
        uri.push_str(base_path);
    }
    uri.push_str(encoded_filename);
    uri
}

impl<T: FtpTransport, L: FtpLogger> FtpAccess<T, L> {
    /// Creates a new `FtpAccess` instance (`InOpen` / `OutOpen` setup before `connect`).
    pub fn new(
        scheme: &str,
        raw_url: &str,
        out: bool,
        transport: T,
        logger: L,
    ) -> VlcResult<Self> {
        let tlsmode = TlsMode::from_scheme(scheme);
        let url = parse_url(raw_url, tlsmode)?;
        if out && url.path.is_none() {
            return Err(VlcError::Generic("no filename specified for FTP upload".to_string()));
        }
        Ok(Self {
            url,
            features: FtpFeatures::default(),
            tlsmode,
            cmd: None,
            data: None,
            epsv_ip: None,
            out,
            offset: 0,
            size: None,
            is_directory: false,
            network_caching_ms: DEFAULT_NETWORK_CACHING_MS,
            transport,
            logger,
        })
    }

    /// Sends an FTP command over the control channel (`ftp_SendCommand`), masking secrets.
    pub fn send_command(&mut self, command: &str) -> VlcResult<()> {
        if command.starts_with("PASS ") || command.starts_with("ACCT ") {
            let prefix = &command[..4];
            self.logger
                .log(LogLevel::Debug, &format!("sending request: \"{prefix} XXXX\" (XX bytes)"));
        } else {
            self.logger.log(
                LogLevel::Debug,
                &format!("sending request: \"{command}\" ({} bytes)", command.len() + 2),
            );
        }

        let cmd = self
            .cmd
            .as_mut()
            .ok_or_else(|| VlcError::Io("command channel not connected".to_string()))?;
        let mut wire = Vec::with_capacity(command.len() + 2);
        wire.extend_from_slice(command.as_bytes());
        wire.extend_from_slice(b"\r\n");
        let written = cmd.write_all_bytes(&wire)?;
        if written != wire.len() {
            self.logger.log(LogLevel::Error, "request failure");
            return Err(VlcError::Io("incomplete FTP command write".to_string()));
        }
        Ok(())
    }

    /// Reads one CRLF-terminated line from the control channel (`ftp_GetLine`).
    fn get_cmd_line(&mut self) -> VlcResult<String> {
        let cmd = self
            .cmd
            .as_mut()
            .ok_or_else(|| VlcError::Io("command channel not connected".to_string()))?;
        match cmd.read_line_crlf()? {
            Some(line) => Ok(line),
            None => {
                self.logger.log(LogLevel::Error, "response failure");
                Err(VlcError::Eof)
            }
        }
    }

    /// Receives a single or multi-line FTP reply (`ftp_RecvReply`).
    pub fn recv_reply<F>(&mut self, mut cb: F) -> VlcResult<(u16, String)>
    where
        F: FnMut(&str),
    {
        let mut resp = self.get_cmd_line()?;
        let bytes = resp.as_bytes();
        if bytes.len() < 4
            || !bytes[0..3].iter().all(|b| b.is_ascii_digit())
            || (bytes[3] != b'-' && bytes[3] != b' ')
        {
            self.logger.log(LogLevel::Error, "malformatted response");
            return Err(VlcError::Generic("malformatted FTP response".to_string()));
        }

        let code: u16 = resp[0..3]
            .parse()
            .map_err(|_| VlcError::Generic("invalid FTP reply code".to_string()))?;
        self.logger
            .log(LogLevel::Debug, &format!("received response: \"{resp}\""));

        if bytes[3] == b'-' {
            let mut prefix_bytes = resp.clone().into_bytes();
            prefix_bytes[3] = b' ';
            let prefix = String::from_utf8_lossy(&prefix_bytes[..4]).into_owned();
            resp = String::from_utf8_lossy(&prefix_bytes).into_owned();

            loop {
                let line = self.get_cmd_line()?;
                if line.starts_with(&prefix) {
                    break;
                }
                cb(&line);
            }
        }

        Ok((code, resp))
    }

    /// Receives an answer, collapsing any leading `1xx` preliminary reply (`ftp_RecvAnswer`).
    pub fn recv_answer<F>(&mut self, mut cb: F) -> (u16, u16, Option<String>)
    where
        F: FnMut(&str),
    {
        let mut res = self.recv_reply(&mut cb);
        if let Ok((code, _)) = res {
            if code / 100 == 1 {
                res = self.recv_reply(&mut cb);
            }
        }

        match res {
            Ok((code, text)) => (code / 100, code, Some(text)),
            Err(_) => (0, 500, None),
        }
    }

    /// Receives a command reply without inspecting intermediate lines (`ftp_RecvCommand`).
    pub fn recv_command(&mut self) -> (u16, u16, Option<String>) {
        self.recv_answer(|_| {})
    }

    /// Receives an initial `1xx` reply for data commands (`ftp_RecvCommandInit`).
    pub fn recv_command_init(&mut self) -> VlcResult<u16> {
        let (code, _) = self.recv_reply(|_| {})?;
        Ok(code / 100)
    }

    /// Closes the command channel (`clearCmd`).
    pub fn clear_cmd(&mut self) {
        if let Some(mut ch) = self.cmd.take() {
            ch.close();
        }
    }

    fn upgrade_cmd_tls(&mut self, session_name: &str) -> VlcResult<()> {
        let raw = self
            .cmd
            .take()
            .ok_or_else(|| VlcError::Io("missing command channel for TLS".to_string()))?;
        match self.transport.upgrade_tls(raw, &self.url.host, session_name) {
            Ok(secure) => {
                self.cmd = Some(secure);
                Ok(())
            }
            Err(e) => {
                self.logger.log(
                    LogLevel::Error,
                    "cannot establish FTP/TLS session on command channel",
                );
                Err(e)
            }
        }
    }

    /// Authenticates `USER`/`PASS`/`ACCT` (`LoginUserPwd`).
    /// Returns `Ok(true)` if logged in, `Ok(false)` if rejected (retryable), `Err` on transport/account fatal error.
    pub fn login_user_pwd(
        &mut self,
        user: &str,
        password: Option<&str>,
        account: &str,
    ) -> VlcResult<bool> {
        self.send_command(&format!("USER {user}"))?;
        let (cat, code, _) = self.recv_command();
        if cat == 0 {
            return Err(VlcError::Io("USER command failed".to_string()));
        }

        match cat {
            2 => {
                if code == 232 {
                    self.logger
                        .log(LogLevel::Debug, "user accepted and authenticated");
                } else {
                    self.logger.log(LogLevel::Debug, "user accepted");
                }
                Ok(true)
            }
            3 => {
                self.logger.log(LogLevel::Debug, "password needed");
                let pwd = password.unwrap_or("");
                self.send_command(&format!("PASS {pwd}"))?;
                let (pcat, _, _) = self.recv_command();
                if pcat == 0 {
                    return Err(VlcError::Io("PASS command failed".to_string()));
                }
                match pcat {
                    2 => {
                        self.logger.log(LogLevel::Debug, "password accepted");
                        Ok(true)
                    }
                    3 => {
                        self.logger.log(LogLevel::Debug, "account needed");
                        if has_control_char(account) {
                            self.logger
                                .log(LogLevel::Error, "Invalid chars in the ftp-account");
                            return Err(VlcError::InvalidArg("invalid chars in ftp-account".to_string()));
                        }
                        self.send_command(&format!("ACCT {account}"))?;
                        let (acat, _, _) = self.recv_command();
                        if acat != 2 {
                            self.logger.log(LogLevel::Error, "account rejected");
                            return Err(VlcError::Generic("FTP account rejected".to_string()));
                        }
                        self.logger.log(LogLevel::Debug, "account accepted");
                        Ok(true)
                    }
                    _ => {
                        self.logger.log(LogLevel::Warn, "password rejected");
                        Ok(false)
                    }
                }
            }
            _ => {
                self.logger.log(LogLevel::Warn, "user rejected");
                Ok(false)
            }
        }
    }

    /// Connects, negotiates `FEAT`/TLS/protection, and authenticates (`Login`).
    pub fn login<P: CredentialProvider>(&mut self, creds: &mut P) -> VlcResult<()> {
        let result = self.login_inner(creds);
        if result.is_err() {
            self.clear_cmd();
        }
        result
    }

    fn login_inner<P: CredentialProvider>(&mut self, creds: &mut P) -> VlcResult<()> {
        let ch = self.transport.open_tcp(&self.url.host, self.url.port)?;
        self.cmd = Some(ch);

        if self.tlsmode == TlsMode::Implicit {
            self.upgrade_cmd_tls("ftps")?;
        }

        let mut answer_cat;
        let mut answer_code;
        loop {
            let (cat, code, _) = self.recv_command();
            answer_cat = cat;
            answer_code = code;
            if answer_cat != 1 {
                break;
            }
        }

        if answer_code / 100 != 2 {
            self.logger.log(LogLevel::Error, "connection rejected");
            return Err(VlcError::Generic(format!(
                "FTP connection rejected ({answer_code})"
            )));
        }

        self.logger
            .log(LogLevel::Debug, &format!("connection accepted ({answer_code})"));

        // Query FEAT first
        self.send_command("FEAT")?;
        let mut feats = FtpFeatures::default();
        let (fcat, _, _) = self.recv_answer(|line| feats.check_feature(line));
        self.features = feats;
        if fcat == 0 {
            self.logger
                .log(LogLevel::Error, "cannot get server features");
            return Err(VlcError::Generic("cannot get server features".to_string()));
        }

        if self.tlsmode == TlsMode::Explicit {
            if !self.features.authtls {
                self.logger.log(LogLevel::Error, "Server does not support TLS");
                return Err(VlcError::Unsupported("server does not support AUTH TLS".to_string()));
            }
            self.send_command("AUTH TLS")?;
            let (_, auth_code, _) = self.recv_command();
            if auth_code != 234 {
                self.logger.log(
                    LogLevel::Error,
                    &format!("cannot switch to TLS: server replied with code {auth_code}"),
                );
                return Err(VlcError::Generic(format!("AUTH TLS rejected ({auth_code})")));
            }
            self.upgrade_cmd_tls("ftpes")?;
        }

        if self.tlsmode != TlsMode::None {
            self.send_command("PBSZ 0")?;
            let (_, pbsz_code, _) = self.recv_command();
            if pbsz_code != 200 {
                return Err(VlcError::Generic("PBSZ 0 rejected".to_string()));
            }
            self.send_command("PROT P")?;
            let (_, prot_code, _) = self.recv_command();
            if prot_code != 200 {
                return Err(VlcError::Generic("PROT P rejected".to_string()));
            }
        }

        let mut attempt = 0;
        let mut logged = false;
        while let Some(c) = creds.next_credentials(&self.url.host, attempt) {
            attempt += 1;
            if c.username.as_deref().is_some_and(has_control_char)
                || c.password.as_deref().is_some_and(has_control_char)
            {
                self.logger
                    .log(LogLevel::Error, "Invalid chars in the username/password");
                break;
            }
            let user = c.username.as_deref().unwrap_or(DEFAULT_FTP_ACCOUNT);
            if self.login_user_pwd(user, c.password.as_deref(), &c.account)? {
                creds.store_credentials(&c);
                logged = true;
                break;
            }
        }

        if logged {
            Ok(())
        } else {
            Err(VlcError::Generic("FTP login failed".to_string()))
        }
    }

    /// Connects, negotiates `EPSV ALL` (falling back to `PASV`), checks path encoding, and sets `TYPE I` (`Connect`).
    pub fn connect<P: CredentialProvider>(&mut self, creds: &mut P) -> VlcResult<()> {
        self.login(creds)?;

        if let Err(e) = self.connect_post_login(creds) {
            self.clear_cmd();
            return Err(e);
        }
        Ok(())
    }

    fn connect_post_login<P: CredentialProvider>(&mut self, creds: &mut P) -> VlcResult<()> {
        self.send_command("EPSV ALL")?;
        let (cat, _, _) = self.recv_command();
        if cat == 2 {
            let peer = self.cmd.as_ref().and_then(|c| c.peer_ip_string());
            self.epsv_ip = peer;
            if self.epsv_ip.is_none() {
                return Err(VlcError::Io("cannot resolve EPSV peer address".to_string()));
            }
        } else {
            self.logger
                .log(LogLevel::Info, "FTP Extended passive mode disabled");
            self.epsv_ip = None;
            self.clear_cmd();
            self.login(creds)?;
        }

        if let Some(ref p) = self.url.path {
            if !is_valid_ftp_path(p, self.features.unicode) {
                self.logger
                    .log(LogLevel::Error, &format!("unsupported path: \"{p}\""));
                return Err(VlcError::Unsupported(format!("unsupported path encoding: {p}")));
            }
        }

        self.send_command("TYPE I")?;
        let (tcat, _, _) = self.recv_command();
        if tcat != 2 {
            self.logger
                .log(LogLevel::Error, "cannot set binary transfer mode");
            return Err(VlcError::Generic("TYPE I failed".to_string()));
        }

        Ok(())
    }

    /// Opens an input stream or directory (`InOpen` after `Connect`).
    pub fn open_input<P: CredentialProvider>(&mut self, creds: &mut P) -> VlcResult<()> {
        self.connect(creds)?;

        let dir = match self.url.path.clone() {
            None => true,
            Some(ref p) if p.is_empty() => true,
            Some(p) => {
                self.send_command(&format!("SIZE {p}"))?;
                let (scat, _, sarg) = self.recv_command();
                if scat == 2 {
                    if let Some(arg) = sarg {
                        if let Some(sz_str) = arg.get(4..) {
                            if let Ok(sz) = sz_str.trim().parse::<u64>() {
                                self.size = Some(sz);
                            }
                        }
                    }
                    false
                } else {
                    self.send_command(&format!("CWD {p}"))?;
                    let (ccat, _, _) = self.recv_command();
                    if ccat == 2 {
                        true
                    } else {
                        self.clear_cmd();
                        return Err(VlcError::NotFound(format!(
                            "file or directory does not exist: {p}"
                        )));
                    }
                }
            }
        };

        self.is_directory = dir;
        if let Err(e) = self.start_stream(0, dir) {
            self.clear_cmd();
            return Err(e);
        }
        Ok(())
    }

    /// Opens an upload stream (`OutOpen` after `Connect`).
    pub fn open_output<P: CredentialProvider>(&mut self, creds: &mut P) -> VlcResult<()> {
        if self.url.path.is_none() {
            return Err(VlcError::Generic("no filename specified".to_string()));
        }
        self.out = true;
        self.connect(creds)?;
        if let Err(e) = self.start_stream(0, false) {
            self.clear_cmd();
            return Err(e);
        }
        Ok(())
    }

    /// Starts the passive data connection and initiates transfer/listing (`ftp_StartStream`).
    pub fn start_stream(&mut self, start: u64, is_directory: bool) -> VlcResult<()> {
        if self.data.is_some() {
            return Err(VlcError::Generic("data stream already open".to_string()));
        }

        let epsv_ip = self.epsv_ip.clone();
        self.send_command(if epsv_ip.is_some() { "EPSV" } else { "PASV" })?;
        let (pcat, _, parg) = self.recv_command();
        if pcat != 2 {
            self.logger
                .log(LogLevel::Error, "cannot set passive mode");
            return Err(VlcError::Generic("passive mode rejected".to_string()));
        }
        let arg = parg.ok_or_else(|| VlcError::Generic("missing passive response".to_string()))?;

        let (ip_str, port) = if let Some(ip) = epsv_ip {
            let port = parse_epsv_response(&arg)?;
            (ip, port)
        } else {
            let expected_v4 = self.cmd.as_ref().and_then(|c| c.local_ipv4());
            let (ip, port) = parse_pasv_response(&arg, expected_v4)?;
            (format!("{}.{}.{}.{}", ip[0], ip[1], ip[2], ip[3]), port)
        };

        self.logger
            .log(LogLevel::Debug, &format!("ip:{ip_str} port:{port}"));

        self.send_command("TYPE I")?;
        let (tcat, _, _) = self.recv_command();
        if tcat != 2 {
            self.logger
                .log(LogLevel::Error, "cannot set binary transfer mode");
            return Err(VlcError::Generic("TYPE I failed".to_string()));
        }

        if start > 0 {
            self.send_command(&format!("REST {start}"))?;
            let (rcat, _, _) = self.recv_command();
            if rcat == 0 || rcat > 3 {
                self.logger
                    .log(LogLevel::Error, "cannot set restart offset");
                return Err(VlcError::Generic("REST failed".to_string()));
            }
        }

        self.logger
            .log(LogLevel::Debug, "waiting for data connection...");
        let data_ch = self.transport.open_tcp(&ip_str, port)?;
        self.data = Some(data_ch);

        if is_directory {
            let mut ok = false;
            if self.features.mlst {
                if self.send_command("MLSD").is_ok()
                    && self.recv_command_init().is_ok_and(|c| c == 1)
                {
                    self.logger
                        .log(LogLevel::Debug, "Using MLST extension to list");
                    ok = true;
                }
            }
            if !ok {
                if self.send_command("LIST").is_ok()
                    && self.recv_command_init().is_ok_and(|c| c == 1)
                {
                    self.features.mlst = false;
                    self.features.list = true;
                    self.logger
                        .log(LogLevel::Debug, "Using LIST command to list directory");
                    ok = true;
                }
            }
            if !ok {
                self.send_command("NLST")?;
                if self.recv_command_init()? != 1 {
                    self.logger
                        .log(LogLevel::Error, "cannot list directory contents");
                    return Err(VlcError::Generic("cannot list directory".to_string()));
                }
                self.features.mlst = false;
                self.features.list = false;
                self.logger
                    .log(LogLevel::Debug, "Falling back to NLST to list directory");
            }
        } else {
            let path = self
                .url
                .path
                .as_deref()
                .ok_or_else(|| VlcError::Generic("missing file path".to_string()))?;
            let verb = if self.out { "STOR" } else { "RETR" };
            self.send_command(&format!("{verb} {path}"))?;
            if self.recv_command_init()? != 1 {
                self.logger.log(LogLevel::Error, "cannot retrieve file");
                return Err(VlcError::Generic(format!("{verb} failed")));
            }
        }

        if let Some(session_name) = self.tlsmode.data_session_name() {
            let raw = self.data.take().ok_or_else(|| VlcError::Io("missing data channel".to_string()))?;
            let secure = self
                .transport
                .upgrade_tls(raw, &self.url.host, session_name)
                .map_err(|_| {
                    self.logger.log(
                        LogLevel::Error,
                        "cannot establish FTP/TLS session for data",
                    );
                    VlcError::Generic("FTP/TLS data handshake failed".to_string())
                })?;
            self.data = Some(secure);
        }

        Ok(())
    }

    /// Aborts and closes the active data stream (`ftp_StopStream`).
    pub fn stop_stream(&mut self) -> VlcResult<()> {
        let mut abor_ok = self.send_command("ABOR").is_ok();
        if !abor_ok {
            self.logger.log(LogLevel::Warn, "cannot abort file");
        }

        if let Some(mut d) = self.data.take() {
            d.close();
            if abor_ok {
                // Read final response from RETR/STOR (426 or 226)
                let (cat, _, _) = self.recv_command();
                if cat == 0 {
                    abor_ok = false;
                }
            }
        }

        if abor_ok {
            // Read response from ABOR (226 or 225)
            let _ = self.recv_command();
            Ok(())
        } else {
            Err(VlcError::Generic("failed to stop FTP stream cleanly".to_string()))
        }
    }

    /// Reads bytes from the active data channel (`Read`).
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let Some(data) = self.data.as_mut() else {
            return Ok(0);
        };
        if self.out {
            return Err(VlcError::InvalidArg("cannot read from upload stream".to_string()));
        }
        match data.read_bytes(buf) {
            Ok(n) => {
                self.offset = self.offset.saturating_add(n as u64);
                Ok(n)
            }
            Err(e) => {
                self.logger.log(LogLevel::Error, &format!("receive error: {e}"));
                Ok(0)
            }
        }
    }

    /// Writes frames to the active upload data channel (`Write`).
    pub fn write(&mut self, frames: &[VlcFrame]) -> VlcResult<usize> {
        let data = self
            .data
            .as_mut()
            .ok_or_else(|| VlcError::Io("data channel not open".to_string()))?;
        let mut total = 0usize;
        for frame in frames {
            total += data.write_all_bytes(&frame.data)?;
        }
        Ok(total)
    }

    /// Seeks to `pos` on an input stream (`Seek`).
    pub fn seek(&mut self, pos: u64) -> VlcResult<()> {
        self.seek_common(pos)?;
        self.offset = pos;
        Ok(())
    }

    /// Seeks to `pos` on an output stream (`OutSeek`).
    pub fn out_seek(&mut self, pos: u64) -> VlcResult<()> {
        self.seek_common(pos)
    }

    fn seek_common(&mut self, pos: u64) -> VlcResult<()> {
        self.logger
            .log(LogLevel::Debug, &format!("seeking to {pos}"));
        let _ = self.stop_stream();
        self.start_stream(pos, false)
    }

    /// Handles stream control queries (`Control`).
    pub fn control(&mut self, query: StreamControl) -> VlcResult<StreamControlReply> {
        match query {
            StreamControl::CanSeek => Ok(StreamControlReply::Bool(true)),
            StreamControl::CanFastSeek => Ok(StreamControlReply::Bool(false)),
            StreamControl::CanPause => Ok(StreamControlReply::Bool(true)),
            StreamControl::CanControlPace | StreamControl::CanDownload => {
                Ok(StreamControlReply::Bool(true))
            }
            StreamControl::GetSize => match self.size {
                Some(sz) => Ok(StreamControlReply::Size(sz)),
                None => Err(VlcError::Generic("unknown stream size".to_string())),
            },
            StreamControl::GetPtsDelay => Ok(StreamControlReply::PtsDelay(vlc_tick_from_ms(
                self.network_caching_ms,
            ))),
            StreamControl::SetPauseState(paused) => {
                if !paused {
                    self.seek(self.offset)?;
                }
                Ok(StreamControlReply::Ack)
            }
        }
    }

    /// Reads and parses all remaining directory entries from the data channel (`DirRead`).
    pub fn dir_read(&mut self) -> VlcResult<Vec<DirEntry>> {
        if self.out {
            return Err(VlcError::InvalidArg("cannot dir_read on output stream".to_string()));
        }
        if self.data.is_none() {
            return Err(VlcError::Io("data channel not open".to_string()));
        }

        let mut entries = Vec::new();
        loop {
            let line = match self.data.as_mut().unwrap().read_line_crlf()? {
                Some(l) => l,
                None => break,
            };

            let mut item_type = ItemType::Unknown;
            let mut size: Option<u64> = None;
            let mut mtime: Option<i64> = None;
            let filename: String;

            if self.features.mlst {
                let Some((facts, name)) = line.split_once(' ') else {
                    self.logger
                        .log(LogLevel::Warn, "No filename in MLST list found");
                    continue;
                };
                filename = name.to_string();
                for (key, val_opt) in MlstFactsIter::new(facts) {
                    let Some(val) = val_opt else {
                        self.logger.log(
                            LogLevel::Warn,
                            &format!("Skipping invalid MLST fact '{key}'"),
                        );
                        continue;
                    };
                    if key.eq_ignore_ascii_case("type") {
                        if val.eq_ignore_ascii_case("dir") {
                            item_type = ItemType::Directory;
                        } else if val.eq_ignore_ascii_case("file") {
                            item_type = ItemType::File;
                        }
                    } else if key.eq_ignore_ascii_case("size") {
                        if let Ok(sz) = val.parse::<u64>() {
                            if sz > 0 {
                                size = Some(sz);
                            }
                        }
                    } else if key.eq_ignore_ascii_case("modify") {
                        mtime = ftp_mktime(val);
                    }
                }
            } else if self.features.list {
                let parsed = parse_list_unix_entry(&line)
                    .or_else(|| parse_list_dos_entry(&line));
                let Some(entry) = parsed else {
                    continue;
                };
                item_type = entry.item_type;
                if entry.size > 0 {
                    size = Some(entry.size);
                }
                filename = entry.filename;
            } else {
                filename = line;
            }

            if filename == "." || filename == ".." {
                continue;
            }

            let encoded = uri_encode(&filename);
            let uri = build_dir_entry_uri(self.tlsmode, &self.url, &encoded);
            entries.push(DirEntry {
                uri,
                name: filename,
                item_type,
                size,
                mtime,
            });
        }

        Ok(entries)
    }

    /// Gracefully stops any active stream, sends `QUIT`, and closes channels (`Close`).
    pub fn close(&mut self) {
        self.logger.log(LogLevel::Debug, "stopping stream");
        let _ = self.stop_stream();
        if self.send_command("QUIT").is_err() {
            self.logger.log(LogLevel::Warn, "cannot quit");
        } else {
            let _ = self.recv_command();
        }
        self.clear_cmd();
    }
}

/// Validates a socket address string helper for callers constructing `SocketAddr`.
pub fn parse_ipv4_socket_addr(ip: [u8; 4], port: u16) -> SocketAddr {
    SocketAddr::new(IpAddr::V4(Ipv4Addr::from(ip)), port)
}

/// In-memory FIFO line/byte queue helper useful for deterministic unit testing and protocol simulation.
#[derive(Debug, Default)]
pub struct MemoryFtpChannel {
    pub incoming_lines: VecDeque<String>,
    pub incoming_bytes: VecDeque<u8>,
    pub written: Vec<u8>,
    pub peer_ip: Option<String>,
    pub local_v4: Option<[u8; 4]>,
    pub closed: bool,
}

impl FtpChannel for MemoryFtpChannel {
    fn write_all_bytes(&mut self, buf: &[u8]) -> VlcResult<usize> {
        if self.closed {
            return Err(VlcError::Io("channel closed".to_string()));
        }
        self.written.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn read_line_crlf(&mut self) -> VlcResult<Option<String>> {
        if self.closed {
            return Ok(None);
        }
        Ok(self.incoming_lines.pop_front())
    }

    fn read_bytes(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let mut n = 0;
        while n < buf.len() {
            match self.incoming_bytes.pop_front() {
                Some(b) => {
                    buf[n] = b;
                    n += 1;
                }
                None => break,
            }
        }
        Ok(n)
    }

    fn peer_ip_string(&self) -> Option<String> {
        self.peer_ip.clone()
    }

    fn local_ipv4(&self) -> Option<[u8; 4]> {
        self.local_v4
    }

    fn close(&mut self) {
        self.closed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockTransport {
        channels: VecDeque<MemoryFtpChannel>,
        tls_upgraded: Vec<String>,
    }

    impl MockTransport {
        fn new(channels: Vec<MemoryFtpChannel>) -> Self {
            Self {
                channels: VecDeque::from(channels),
                tls_upgraded: Vec::new(),
            }
        }
    }

    impl FtpTransport for MockTransport {
        type Channel = MemoryFtpChannel;

        fn open_tcp(&mut self, _host: &str, _port: u16) -> VlcResult<Self::Channel> {
            self.channels
                .pop_front()
                .ok_or_else(|| VlcError::Io("no mock channel remaining".to_string()))
        }

        fn upgrade_tls(
            &mut self,
            channel: Self::Channel,
            _host: &str,
            session_name: &str,
        ) -> VlcResult<Self::Channel> {
            self.tls_upgraded.push(session_name.to_string());
            Ok(channel)
        }
    }

    #[test]
    fn test_parse_url_modes_and_sanitization() {
        let ftp = parse_url("ftp://example.com//pub/video%20file.mkv;type=i", TlsMode::None)
            .expect("valid ftp url");
        assert_eq!(ftp.host, "example.com");
        assert_eq!(ftp.port, IPPORT_FTP);
        assert_eq!(ftp.path.as_deref(), Some("/pub/video file.mkv"));

        let ftps = parse_url("ftps://[::1]/dir/movie.mp4", TlsMode::Implicit)
            .expect("valid ftps ipv6 url");
        assert_eq!(ftps.host, "::1");
        assert_eq!(ftps.port, IPPORT_FTPS);
        assert_eq!(ftps.path.as_deref(), Some("dir/movie.mp4"));

        // ASCII type=a is rejected
        assert!(parse_url("ftp://example.com/file.txt;type=a", TlsMode::None).is_err());
        // Control char in path is rejected
        assert!(parse_url("ftp://example.com/bad%0d%0apath", TlsMode::None).is_err());
    }

    #[test]
    fn test_ftp_mktime_and_mlst_facts() {
        assert_eq!(ftp_mktime("19700101000000"), Some(0));
        assert_eq!(ftp_mktime("20260422100000.123456"), Some(1_776_852_000));
        assert_eq!(ftp_mktime("20260422100000."), None);
        assert_eq!(ftp_mktime("20260422100000.12a"), None);
        assert_eq!(ftp_mktime("20261322100000"), None);

        let facts: Vec<_> = MlstFactsIter::new("type=file;size=4096;modify=20260422100000;badfact;")
            .collect();
        assert_eq!(
            facts,
            vec![
                ("type", Some("file")),
                ("size", Some("4096")),
                ("modify", Some("20260422100000")),
                ("badfact", None),
            ]
        );
    }

    #[test]
    fn test_unix_and_dos_list_parsers() {
        let unix_dir = parse_list_unix_entry("drwxr-xr-x  2 user group  4096 Apr 22 10:00 my folder")
            .expect("unix dir");
        assert_eq!(unix_dir.item_type, ItemType::Directory);
        assert_eq!(unix_dir.size, 4096);
        assert_eq!(unix_dir.filename, "my folder");

        let unix_link =
            parse_list_unix_entry("lrwxrwxrwx  1 user group    11 Apr 22 10:00 a -> b -> target")
                .expect("unix symlink");
        assert_eq!(unix_link.item_type, ItemType::Unknown);
        assert_eq!(unix_link.filename, "a -> b");

        let dos_dir =
            parse_list_dos_entry("04-22-26  10:00AM       <DIR>          dirname").expect("dos dir");
        assert_eq!(dos_dir.item_type, ItemType::Directory);
        assert_eq!(dos_dir.filename, "dirname");

        let dos_file = parse_list_dos_entry("04-22-2026  22:05                 1234 clip.mkv")
            .expect("dos file");
        assert_eq!(dos_file.item_type, ItemType::File);
        assert_eq!(dos_file.size, 1234);
        assert_eq!(dos_file.filename, "clip.mkv");
    }

    #[test]
    fn test_epsv_and_pasv_parsing() {
        assert_eq!(
            parse_epsv_response("229 Entering Extended Passive Mode (|||6446|)").unwrap(),
            6446
        );
        assert_eq!(
            parse_pasv_response(
                "227 Entering Passive Mode (192,168,1,50,10,20).",
                Some([192, 168, 1, 50]),
            )
            .unwrap(),
            ([192, 168, 1, 50], (10 << 8) | 20)
        );
        assert!(
            parse_pasv_response(
                "227 Entering Passive Mode (10,0,0,1,10,20).",
                Some([192, 168, 1, 50]),
            )
            .is_err()
        );
    }

    #[test]
    fn test_full_ftpes_login_and_mlsd_dir_read() {
        let mut cmd_ch = MemoryFtpChannel {
            peer_ip: Some("::1".to_string()),
            ..Default::default()
        };
        cmd_ch.incoming_lines.extend([
            "220 Welcome".to_string(),
            "211-Features:".to_string(),
            " UTF8".to_string(),
            " AUTH TLS".to_string(),
            " MLST type*;size*;modify*;".to_string(),
            "211 End".to_string(),
            "234 AUTH TLS OK".to_string(),
            "200 PBSZ=0".to_string(),
            "200 PROT P OK".to_string(),
            "331 Password required".to_string(),
            "230 Logged in".to_string(),
            "200 EPSV ALL OK".to_string(),
            "200 Type set to I".to_string(),
            "550 Not a regular file".to_string(), // SIZE
            "250 CWD successful".to_string(),     // CWD
            "229 Entering Extended Passive Mode (|||5001|)".to_string(),
            "200 Type set to I".to_string(),
            "150 Opening MLSD".to_string(),
            "226 Transfer complete".to_string(), // stop_stream RETR/MLSD
            "226 ABOR successful".to_string(),   // stop_stream ABOR
            "221 Goodbye".to_string(),           // close QUIT
        ]);

        let mut data_ch = MemoryFtpChannel::default();
        data_ch.incoming_lines.extend([
            "type=dir;modify=20260422100000; .".to_string(),
            "type=file;size=2048;modify=19700101000000; hello world.mkv".to_string(),
        ]);

        let transport = MockTransport::new(vec![cmd_ch, data_ch]);
        let mut access =
            FtpAccess::new("ftpes", "ftpes://[::1]:2121/media/", false, transport, NullLogger)
                .expect("init access");
        let mut creds = StaticCredentialProvider::new(
            Some("alice".to_string()),
            Some("secret".to_string()),
            None,
        );

        access.open_input(&mut creds).expect("open_input");
        assert!(access.is_directory);
        assert_eq!(access.transport.tls_upgraded, vec!["ftpes", "ftpes-data"]);

        let entries = access.dir_read().expect("dir_read");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "hello world.mkv");
        assert_eq!(entries[0].item_type, ItemType::File);
        assert_eq!(entries[0].size, Some(2048));
        assert_eq!(entries[0].mtime, Some(0));
        assert_eq!(
            entries[0].uri,
            "ftpes://[::1]:2121/media/hello%20world.mkv"
        );

        access.close();
    }
}
