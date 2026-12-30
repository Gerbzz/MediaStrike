//! Pure-Rust port of `videolan/vlc` `modules/access/http.c` (HTTP input module).
//!
//! Upstream provenance:
//! - Original file: `modules/access/http.c` (~937 LOC)
//! - Copyright (C) 2001-2008 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Christophe Massiot, Rémi Denis-Courmont, Antoine Cellerier
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Ported to safe, self-contained pure Rust (`edition = "2024"`) using `std` and
//! `crate::prelude::*`.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read as IoRead, Write as IoWrite};
use std::net::TcpStream;
use std::time::Duration;

use crate::prelude::*;

/// Upstream `MODULE_STRING` for the legacy HTTP access module.
pub const MODULE_STRING: &str = "oldhttp";

/// Module descriptor metadata mirroring `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "HTTP input";
pub const MODULE_SHORTNAME: &str = "HTTP(S)";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUTS: &[&str] = &["http", "unsv", "itpc", "icyx"];

/// Option name and help strings from `vlc_module_begin()`.
pub const OPT_HTTP_RECONNECT: &str = "http-reconnect";
pub const RECONNECT_TEXT: &str = "Auto re-connect";
pub const RECONNECT_LONGTEXT: &str =
    "Automatically try to reconnect to the stream in case of a sudden disconnect.";
pub const OPT_HTTP_PROXY_PWD: &str = "http-proxy-pwd";
pub const OPT_NETWORK_CACHING: &str = "network-caching";

/// Default HTTP port when none is specified in the URL.
pub const HTTP_DEFAULT_PORT: u16 = 80;

/// Default User-Agent string matching `"VLC/" PACKAGE_VERSION " LibVLC/" PACKAGE_VERSION`.
pub const DEFAULT_USER_AGENT: &str = "VLC/4.0.0-dev LibVLC/4.0.0-dev";

/// Metadata keys matching `vlc_meta_*` constants used by `http.c`.
pub const META_TITLE: &str = "Title";
pub const META_GENRE: &str = "Genre";
pub const META_NOW_PLAYING: &str = "NowPlaying";

/// HTTP status codes handled specifically by `Open` / `Connect`.
pub const HTTP_STATUS_MOVED_PERMANENTLY: i32 = 301;
pub const HTTP_STATUS_FOUND: i32 = 302;
pub const HTTP_STATUS_SEE_OTHER: i32 = 303;
pub const HTTP_STATUS_TEMPORARY_REDIRECT: i32 = 307;
pub const HTTP_STATUS_UNAUTHORIZED: i32 = 401;
pub const HTTP_STATUS_ERROR_THRESHOLD: i32 = 400;

/// Stream control queries corresponding to `STREAM_*` in `Control()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    CanDownload,
    GetPtsDelay,
    GetSize,
    SetPauseState(bool),
    GetContentType,
}

/// Typed response returned by `HttpAccess::control`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamControlValue {
    Bool(bool),
    Tick(VlcTick),
    Size(u64),
    ContentType(String),
    Ack,
}

/// Result of a single `HttpAccess::read` call.
///
/// Mirrors C `Read()` return values:
/// - `Data(n)` for `n >= 0` (`0` = EOF / unrecoverable read failure)
/// - `Retry` for `-1` (`EINTR` / `EAGAIN` or successful auto-reconnect)
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ReadOutcome {
    Data(usize),
    Retry,
}

/// Outcome of opening an HTTP stream (`Open()`).
#[derive(Debug)]
pub enum OpenOutcome {
    /// Stream opened cleanly (`VLC_SUCCESS`).
    Opened(Box<HttpAccess>),
    /// Server responded with 301/302/303/307 and a `Location` header (`VLC_ACCESS_REDIRECT`).
    Redirect { location: String },
}

/// Parsed URL fields corresponding to `vlc_url_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcUrl {
    pub protocol: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: Option<String>,
    pub port: u16,
    pub path: Option<String>,
    pub option: Option<String>,
}

impl VlcUrl {
    /// Parses a URL string into `VlcUrl`, matching `vlc_UrlParse` behavior for HTTP URLs.
    pub fn parse(input: &str) -> VlcResult<Self> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg("empty URL".to_owned()));
        }

        let (protocol, rest) = match trimmed.find("://") {
            Some(idx) if idx > 0 => (
                Some(trimmed[..idx].to_ascii_lowercase()),
                &trimmed[idx + 3..],
            ),
            _ => return Err(VlcError::InvalidArg("missing URL scheme".to_owned())),
        };

        // Strip fragment if present.
        let rest = match rest.find('#') {
            Some(idx) => &rest[..idx],
            None => rest,
        };

        // Split authority from path+query.
        let (authority, path_and_query) = match rest.find(['/', '?']) {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, ""),
        };

        // Split path and query (`psz_path` and `psz_option`).
        let (path, option) = if path_and_query.is_empty() {
            (None, None)
        } else if let Some(qidx) = path_and_query.find('?') {
            let p = &path_and_query[..qidx];
            let q = &path_and_query[qidx + 1..];
            (
                if p.is_empty() { None } else { Some(p.to_owned()) },
                Some(q.to_owned()),
            )
        } else {
            (Some(path_and_query.to_owned()), None)
        };

        // Split optional `user[:pass]@host[:port]`.
        let (userinfo, hostport) = match authority.rfind('@') {
            Some(idx) => (Some(&authority[..idx]), &authority[idx + 1..]),
            None => (None, authority),
        };

        let (username, password) = match userinfo {
            Some(ui) => match ui.find(':') {
                Some(cidx) => (
                    Some(ui[..cidx].to_owned()),
                    Some(ui[cidx + 1..].to_owned()),
                ),
                None => (Some(ui.to_owned()), None),
            },
            None => (None, None),
        };

        // Parse host and optional `:port`, handling bracketed IPv6 literals.
        let (host_str, port) = if hostport.starts_with('[') {
            let close = hostport
                .find(']')
                .ok_or_else(|| VlcError::InvalidArg("unclosed IPv6 host bracket".to_owned()))?;
            let h = &hostport[1..close];
            let tail = &hostport[close + 1..];
            let p = if let Some(port_part) = tail.strip_prefix(':') {
                if port_part.is_empty() {
                    0
                } else {
                    port_part
                        .parse::<u16>()
                        .map_err(|_| VlcError::InvalidArg("invalid URL port".to_owned()))?
                }
            } else if tail.is_empty() {
                0
            } else {
                return Err(VlcError::InvalidArg("invalid authority suffix".to_owned()));
            };
            (h, p)
        } else {
            match hostport.rfind(':') {
                Some(cidx) => {
                    let h = &hostport[..cidx];
                    let port_part = &hostport[cidx + 1..];
                    let p = if port_part.is_empty() {
                        0
                    } else {
                        port_part
                            .parse::<u16>()
                            .map_err(|_| VlcError::InvalidArg("invalid URL port".to_owned()))?
                    };
                    (h, p)
                }
                None => (hostport, 0),
            }
        };

        if host_str.is_empty() {
            return Err(VlcError::InvalidArg("missing URL host".to_owned()));
        }

        Ok(Self {
            protocol,
            username,
            password,
            host: Some(host_str.to_owned()),
            port,
            path,
            option,
        })
    }

    /// Clears URL fields (`vlc_UrlClean`).
    pub fn clean(&mut self) {
        *self = Self::default();
    }
}

/// HTTP authentication state corresponding to `vlc_http_auth_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HttpAuth {
    pub realm: Option<String>,
    pub domain: Option<String>,
    pub nonce: Option<String>,
    pub opaque: Option<String>,
    pub stale: Option<String>,
    pub algorithm: Option<String>,
    pub qop: Option<String>,
    pub qop_chosen: Option<String>,
    pub cnonce: Option<String>,
    pub i_nonce: u32,
}

impl HttpAuth {
    /// Initializes auth state (`vlc_http_auth_Init`).
    pub fn init(&mut self) {
        *self = Self::default();
    }

    /// Resets auth state (`vlc_http_auth_Deinit`).
    pub fn deinit(&mut self) {
        self.init();
    }

    /// Parses a `WWW-Authenticate` or `Proxy-Authenticate` header value.
    pub fn parse_www_authenticate_header(&mut self, header: &str) {
        let trimmed = header.trim();
        if let Some(rest) = strip_prefix_ascii_ci(trimmed, "Basic") {
            if rest.is_empty() || rest.starts_with(char::is_whitespace) {
                let params = parse_auth_params(rest);
                self.realm = params.get("realm").cloned();
                self.nonce = None;
                self.i_nonce = 0;
            }
            return;
        }

        if let Some(rest) = strip_prefix_ascii_ci(trimmed, "Digest") {
            if rest.is_empty() || rest.starts_with(char::is_whitespace) {
                let params = parse_auth_params(rest);
                if let Some(r) = params.get("realm") {
                    self.realm = Some(r.clone());
                }
                if let Some(d) = params.get("domain") {
                    self.domain = Some(d.clone());
                }
                if let Some(n) = params.get("nonce") {
                    if self.nonce.as_deref() != Some(n.as_str()) {
                        self.i_nonce = 0;
                    }
                    self.nonce = Some(n.clone());
                }
                if let Some(o) = params.get("opaque") {
                    self.opaque = Some(o.clone());
                }
                if let Some(s) = params.get("stale") {
                    self.stale = Some(s.clone());
                }
                if let Some(a) = params.get("algorithm") {
                    self.algorithm = Some(a.clone());
                }
                if let Some(q) = params.get("qop") {
                    self.qop = Some(q.clone());
                    self.qop_chosen = q
                        .split(',')
                        .map(|part| part.trim())
                        .find(|part| part.eq_ignore_ascii_case("auth"))
                        .map(str::to_owned);
                }
            }
        }
    }

    /// Parses `Authentication-Info` / `Proxy-Authentication-Info` (`AuthCheckReply`).
    pub fn parse_authentication_info_header(
        &mut self,
        header: &str,
        _method: &str,
        path: Option<&str>,
        username: Option<&str>,
        password: Option<&str>,
    ) -> VlcResult<()> {
        let params = parse_auth_params(header);

        if let Some(nextnonce) = params.get("nextnonce") {
            self.nonce = Some(nextnonce.clone());
            self.i_nonce = 0;
        }

        if let Some(rspauth) = params.get("rspauth") {
            if let (Some(user), Some(pass), Some(nonce), Some(realm)) =
                (username, password, self.nonce.as_deref(), self.realm.as_deref())
            {
                let uri = path.unwrap_or("/");
                let ha1 = md5_hex(format!("{user}:{realm}:{pass}").as_bytes());
                let ha2 = md5_hex(format!(":{uri}").as_bytes());
                let expected = if let (Some(qop), Some(cnonce)) = (
                    params.get("qop").or(self.qop_chosen.as_ref()),
                    params.get("cnonce").or(self.cnonce.as_ref()),
                ) {
                    let nc = params
                        .get("nc")
                        .cloned()
                        .unwrap_or_else(|| format!("{:08x}", self.i_nonce));
                    md5_hex(format!("{ha1}:{nonce}:{nc}:{cnonce}:{qop}:{ha2}").as_bytes())
                } else {
                    md5_hex(format!("{ha1}:{nonce}:{ha2}").as_bytes())
                };

                if !rspauth.eq_ignore_ascii_case(&expected) {
                    return Err(VlcError::Generic(
                        "HTTP Authentication-Info rspauth mismatch".to_owned(),
                    ));
                }
            }
        }

        Ok(())
    }

    /// Formats an `Authorization` or `Proxy-Authorization` header value.
    pub fn format_authorization_header(
        &mut self,
        method: &str,
        path: Option<&str>,
        username: &str,
        password: &str,
    ) -> Option<String> {
        if let Some(nonce) = self.nonce.clone() {
            let realm = self.realm.as_deref().unwrap_or("");
            let uri = path.filter(|p| !p.is_empty()).unwrap_or("/");
            let algo = self.algorithm.as_deref().unwrap_or("MD5");
            if !algo.eq_ignore_ascii_case("MD5") && !algo.eq_ignore_ascii_case("MD5-sess") {
                return None;
            }

            self.i_nonce = self.i_nonce.saturating_add(1);
            let nc = format!("{:08x}", self.i_nonce);
            let cnonce = self
                .cnonce
                .clone()
                .unwrap_or_else(|| "0a4f113b".to_owned());
            self.cnonce = Some(cnonce.clone());

            let mut ha1 = md5_hex(format!("{username}:{realm}:{password}").as_bytes());
            if algo.eq_ignore_ascii_case("MD5-sess") {
                ha1 = md5_hex(format!("{ha1}:{nonce}:{cnonce}").as_bytes());
            }
            let ha2 = md5_hex(format!("{method}:{uri}").as_bytes());

            let response = if let Some(qop) = self.qop_chosen.as_deref() {
                md5_hex(format!("{ha1}:{nonce}:{nc}:{cnonce}:{qop}:{ha2}").as_bytes())
            } else {
                md5_hex(format!("{ha1}:{nonce}:{ha2}").as_bytes())
            };

            let mut header = format!(
                "Digest username=\"{username}\", realm=\"{realm}\", nonce=\"{nonce}\", uri=\"{uri}\", response=\"{response}\""
            );
            if let Some(alg) = self.algorithm.as_deref() {
                header.push_str(&format!(", algorithm={alg}"));
            }
            if let Some(opaque) = self.opaque.as_deref() {
                header.push_str(&format!(", opaque=\"{opaque}\""));
            }
            if let Some(qop) = self.qop_chosen.as_deref() {
                header.push_str(&format!(", qop={qop}, nc={nc}, cnonce=\"{cnonce}\""));
            }
            Some(header)
        } else {
            let token = base64_encode(format!("{username}:{password}").as_bytes());
            Some(format!("Basic {token}"))
        }
    }
}

/// Interactive or keystore credential descriptor mirroring `vlc_credential`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HttpCredential {
    pub username: Option<String>,
    pub password: Option<String>,
    pub realm: Option<String>,
    pub authtype: Option<String>,
}

impl HttpCredential {
    pub fn init(url: &VlcUrl) -> Self {
        Self {
            username: url.username.clone(),
            password: url.password.clone(),
            realm: None,
            authtype: None,
        }
    }
}

/// Abstraction over `vlc_credential_get` / `vlc_credential_store` and proxy/var lookup.
pub trait HttpEnvironment {
    /// Looks up a proxy URL for `url` (`vlc_getProxyUrl`).
    fn get_proxy_url(&self, _url: &str) -> Option<String> {
        None
    }

    /// Reads boolean configuration option (`var_InheritBool`).
    fn inherit_bool(&self, _name: &str) -> bool {
        false
    }

    /// Reads integer configuration option (`var_InheritInteger`).
    fn inherit_integer(&self, name: &str) -> i64 {
        if name == OPT_NETWORK_CACHING {
            1000
        } else {
            0
        }
    }

    /// Reads string configuration option (`var_InheritString`).
    fn inherit_string(&self, _name: &str) -> Option<String> {
        None
    }

    /// Fetches credentials (`vlc_credential_get`). Returns `Ok(true)` if obtained,
    /// `Ok(false)` if unavailable/cancelled, or `Err(VlcError::Generic("EINTR"))` if interrupted.
    fn get_credential(
        &mut self,
        _credential: &mut HttpCredential,
        _prompt_title: Option<&str>,
        _prompt_realm: Option<&str>,
    ) -> VlcResult<bool> {
        Ok(false)
    }

    /// Stores validated credentials (`vlc_credential_store`).
    fn store_credential(&mut self, _credential: &HttpCredential) {}
}

/// Default non-interactive environment using standard VLC defaults.
#[derive(Debug, Clone, Default)]
pub struct DefaultHttpEnvironment {
    pub reconnect: bool,
    pub network_caching_ms: i64,
    pub proxy_url: Option<String>,
    pub proxy_password: Option<String>,
}

impl HttpEnvironment for DefaultHttpEnvironment {
    fn get_proxy_url(&self, _url: &str) -> Option<String> {
        self.proxy_url.clone()
    }

    fn inherit_bool(&self, name: &str) -> bool {
        name == OPT_HTTP_RECONNECT && self.reconnect
    }

    fn inherit_integer(&self, name: &str) -> i64 {
        if name == OPT_NETWORK_CACHING {
            if self.network_caching_ms > 0 {
                self.network_caching_ms
            } else {
                1000
            }
        } else {
            0
        }
    }

    fn inherit_string(&self, name: &str) -> Option<String> {
        if name == OPT_HTTP_PROXY_PWD {
            self.proxy_password.clone()
        } else {
            None
        }
    }
}

/// Transport error classification matching `ReadData` (`EINTR`/`EAGAIN` vs fatal I/O).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportError {
    WouldBlockOrInterrupted,
    Io(String),
}

/// Safe transport abstraction mirroring `vlc_tls_t` socket operations used by `http.c`.
pub trait HttpTransport: Send {
    /// Writes the entire buffer (`vlc_tls_Write`).
    fn write_all_bytes(&mut self, buf: &[u8]) -> Result<usize, TransportError>;

    /// Reads up to `buf.len()` bytes (`vlc_tls_Read`). Returns `Ok(0)` on EOF.
    fn read_bytes(&mut self, buf: &mut [u8]) -> Result<usize, TransportError>;

    /// Reads a CRLF/LF-terminated header line without trailing line endings (`vlc_tls_GetLine`).
    /// Returns `Ok(None)` on EOF before any bytes are read.
    fn read_line(&mut self) -> Result<Option<String>, TransportError>;

    /// Closes the transport (`vlc_tls_Close`).
    fn close(&mut self);
}

/// Connector factory mirroring `vlc_tls_SocketOpenTCP`.
pub trait HttpConnector {
    fn connect_tcp(&mut self, host: &str, port: u16) -> VlcResult<Box<dyn HttpTransport>>;
}

/// Standard `std::net::TcpStream` connector.
#[derive(Debug, Clone)]
pub struct StdTcpConnector {
    pub timeout: Option<Duration>,
}

impl Default for StdTcpConnector {
    fn default() -> Self {
        Self {
            timeout: Some(Duration::from_secs(10)),
        }
    }
}

impl HttpConnector for StdTcpConnector {
    fn connect_tcp(&mut self, host: &str, port: u16) -> VlcResult<Box<dyn HttpTransport>> {
        let addr = format!("{host}:{port}");
        let stream = TcpStream::connect(&addr)
            .map_err(|e| VlcError::Io(format!("cannot connect to {addr}: {e}")))?;
        let _ = stream.set_read_timeout(self.timeout);
        let _ = stream.set_write_timeout(self.timeout);
        Ok(Box::new(TcpHttpTransport::new(stream)))
    }
}

/// `TcpStream`-backed `HttpTransport`.
pub struct TcpHttpTransport {
    reader: BufReader<TcpStream>,
}

impl TcpHttpTransport {
    pub fn new(stream: TcpStream) -> Self {
        Self {
            reader: BufReader::new(stream),
        }
    }
}

impl HttpTransport for TcpHttpTransport {
    fn write_all_bytes(&mut self, buf: &[u8]) -> Result<usize, TransportError> {
        self.reader
            .get_mut()
            .write_all(buf)
            .map_err(|e| TransportError::Io(e.to_string()))?;
        Ok(buf.len())
    }

    fn read_bytes(&mut self, buf: &mut [u8]) -> Result<usize, TransportError> {
        match self.reader.read(buf) {
            Ok(n) => Ok(n),
            Err(e)
                if e.kind() == std::io::ErrorKind::Interrupted
                    || e.kind() == std::io::ErrorKind::WouldBlock =>
            {
                Err(TransportError::WouldBlockOrInterrupted)
            }
            Err(e) => Err(TransportError::Io(e.to_string())),
        }
    }

    fn read_line(&mut self) -> Result<Option<String>, TransportError> {
        let mut line = Vec::new();
        match self.reader.read_until(b'\n', &mut line) {
            Ok(0) => Ok(None),
            Ok(_) => {
                while matches!(line.last(), Some(b'\n' | b'\r')) {
                    line.pop();
                }
                Ok(Some(String::from_utf8_lossy(&line).into_owned()))
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::Interrupted
                    || e.kind() == std::io::ErrorKind::WouldBlock =>
            {
                Err(TransportError::WouldBlockOrInterrupted)
            }
            Err(e) => Err(TransportError::Io(e.to_string())),
        }
    }

    fn close(&mut self) {
        let _ = self.reader.get_mut().shutdown(std::net::Shutdown::Both);
    }
}

/// Core HTTP access state mirroring `access_sys_t` + `stream_t` fields used by `http.c`.
pub struct HttpAccess {
    pub stream: Option<Box<dyn HttpTransport>>,

    /* From URI */
    pub url: VlcUrl,
    pub username: Option<String>,
    pub password: Option<String>,
    pub auth: HttpAuth,

    /* Proxy */
    pub b_proxy: bool,
    pub proxy: VlcUrl,
    pub proxy_auth: HttpAuth,
    pub proxy_passbuf: Option<String>,

    /* Response & ICY state */
    pub i_code: i32,
    pub mime: Option<String>,
    pub location: Option<String>,
    pub b_icecast: bool,

    pub i_icy_meta: i32,
    pub i_icy_offset: u64,
    pub icy_name: Option<String>,
    pub icy_genre: Option<String>,
    pub icy_title: Option<String>,

    pub offset: u64,
    pub size: u64,

    pub b_reconnect: bool,
    pub b_has_size: bool,

    /* Stream/module context */
    pub access_name: String,
    pub network_caching_ms: i64,
    pub user_agent: String,
    pub meta: VlcMeta,
    pub icy_headers: HashMap<String, String>,
}

impl std::fmt::Debug for HttpAccess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpAccess")
            .field("connected", &self.stream.is_some())
            .field("url", &self.url)
            .field("b_proxy", &self.b_proxy)
            .field("i_code", &self.i_code)
            .field("mime", &self.mime)
            .field("location", &self.location)
            .field("b_icecast", &self.b_icecast)
            .field("i_icy_meta", &self.i_icy_meta)
            .field("i_icy_offset", &self.i_icy_offset)
            .field("offset", &self.offset)
            .field("size", &self.size)
            .field("b_reconnect", &self.b_reconnect)
            .field("b_has_size", &self.b_has_size)
            .field("access_name", &self.access_name)
            .finish()
    }
}

impl HttpAccess {
    /// Opens an HTTP access stream, mirroring `Open(vlc_object_t *)`.
    pub fn open<E: HttpEnvironment, C: HttpConnector>(
        psz_url: &str,
        access_name: &str,
        env: &mut E,
        connector: &mut C,
    ) -> VlcResult<OpenOutcome> {
        let mut url = VlcUrl::parse(psz_url)
            .map_err(|_| VlcError::Generic("invalid URL".to_owned()))?;
        if url.host.is_none() {
            return Err(VlcError::Generic("invalid URL".to_owned()));
        }
        if url.port == 0 {
            url.port = HTTP_DEFAULT_PORT;
        }

        let mut credential = HttpCredential::init(&url);

        let mut b_proxy = false;
        let mut proxy = VlcUrl::default();
        let mut proxy_passbuf = None;

        if let Some(proxy_url) = env.get_proxy_url(psz_url) {
            b_proxy = true;
            proxy = VlcUrl::parse(&proxy_url)
                .map_err(|_| VlcError::Generic("invalid proxy host".to_owned()))?;
            if let Some(pwd) = env.inherit_string(OPT_HTTP_PROXY_PWD) {
                proxy.password = Some(pwd.clone());
                proxy_passbuf = Some(pwd);
            }
            if proxy
                .host
                .as_deref()
                .is_none_or(|h| h.is_empty())
            {
                return Err(VlcError::Generic("invalid proxy host".to_owned()));
            }
            if proxy.port == 0 {
                proxy.port = HTTP_DEFAULT_PORT;
            }
        }

        let b_reconnect = env.inherit_bool(OPT_HTTP_RECONNECT);
        let network_caching_ms = env.inherit_integer(OPT_NETWORK_CACHING);

        if env.get_credential(&mut credential, None, None)? {
            url.username = credential.username.clone();
            url.password = credential.password.clone();
        }

        let mut access = Box::new(Self {
            stream: None,
            url,
            username: None,
            password: None,
            auth: HttpAuth::default(),
            b_proxy,
            proxy,
            proxy_auth: HttpAuth::default(),
            proxy_passbuf,
            i_code: 0,
            mime: None,
            location: None,
            b_icecast: false,
            i_icy_meta: 0,
            i_icy_offset: 0,
            icy_name: None,
            icy_genre: None,
            icy_title: None,
            offset: 0,
            size: 0,
            b_reconnect,
            b_has_size: false,
            access_name: access_name.to_owned(),
            network_caching_ms,
            user_agent: DEFAULT_USER_AGENT.to_owned(),
            meta: VlcMeta::new(),
            icy_headers: HashMap::new(),
        });

        // Connect + 401 authentication retry loop matching `connect:` in `Open()`.
        let mut auth_attempts = 0u32;
        loop {
            if let Err(err) = access.connect(connector) {
                access.disconnect();
                return Err(err);
            }

            if access.i_code == HTTP_STATUS_UNAUTHORIZED {
                let Some(realm) = access.auth.realm.clone() else {
                    access.disconnect();
                    return Err(VlcError::Generic(
                        "authentication failed without realm".to_owned(),
                    ));
                };

                // First Digest challenge when username/password are already known and i_nonce == 0.
                if access.url.username.is_some()
                    && access.url.password.is_some()
                    && access.auth.nonce.is_some()
                    && access.auth.i_nonce == 0
                {
                    access.disconnect_socket_only();
                    continue;
                }

                auth_attempts += 1;
                if auth_attempts > 4 {
                    access.disconnect();
                    return Err(VlcError::Generic("authentication failed".to_owned()));
                }

                access.username = None;
                access.password = None;

                credential.realm = Some(realm.clone());
                credential.authtype = Some(if access.auth.nonce.is_some() {
                    "Digest".to_owned()
                } else {
                    "Basic".to_owned()
                });

                if env.get_credential(&mut credential, Some("HTTP authentication"), Some(&realm))? {
                    access.username = credential.username.clone();
                    access.password = credential.password.clone();
                    access.url.username = access.username.clone();
                    access.url.password = access.password.clone();
                    access.disconnect();
                    continue;
                } else {
                    access.disconnect();
                    return Err(VlcError::Generic("authentication failed".to_owned()));
                }
            } else {
                env.store_credential(&credential);
                break;
            }
        }

        if matches!(
            access.i_code,
            HTTP_STATUS_MOVED_PERMANENTLY
                | HTTP_STATUS_FOUND
                | HTTP_STATUS_SEE_OTHER
                | HTTP_STATUS_TEMPORARY_REDIRECT
        ) {
            if let Some(loc) = access.location.take() {
                access.disconnect();
                return Ok(OpenOutcome::Redirect { location: loc });
            }
        }

        Ok(OpenOutcome::Opened(access))
    }

    /// Closes the stream and releases all resources (`Close()`).
    pub fn close(mut self) {
        self.url.clean();
        if self.b_proxy {
            self.proxy.clean();
        }
        self.mime = None;
        self.location = None;
        self.icy_name = None;
        self.icy_genre = None;
        self.icy_title = None;
        self.username = None;
        self.password = None;
        self.proxy_passbuf = None;
        self.disconnect();
    }

    /// Builds the HTTP/1.0 GET request bytes as performed by `Connect()`.
    pub fn build_request(&mut self) -> Vec<u8> {
        let mut req = String::new();
        req.push_str("GET ");
        if self.b_proxy {
            let host = self.url.host.as_deref().unwrap_or("");
            req.push_str(&format!("http://{host}:{}", self.url.port));
        }
        match self.url.path.as_deref() {
            None | Some("") => req.push('/'),
            Some(p) => req.push_str(p),
        }
        if let Some(opt) = self.url.option.as_deref() {
            req.push('?');
            req.push_str(opt);
        }
        req.push_str(" HTTP/1.0\r\n");

        let host = self.url.host.as_deref().unwrap_or("");
        if self.url.port != HTTP_DEFAULT_PORT {
            req.push_str(&format!("Host: {host}:{}\r\n", self.url.port));
        } else {
            req.push_str(&format!("Host: {host}\r\n"));
        }

        req.push_str(&format!("User-Agent: {}\r\n", self.user_agent));

        if let (Some(user), Some(pass)) = (self.url.username.clone(), self.url.password.clone()) {
            if let Some(auth_hdr) = self.auth.format_authorization_header(
                "GET",
                self.url.path.as_deref(),
                &user,
                &pass,
            ) {
                req.push_str(&format!("Authorization: {auth_hdr}\r\n"));
            }
        }

        if self.b_proxy {
            if let (Some(user), Some(pass)) =
                (self.proxy.username.clone(), self.proxy.password.clone())
            {
                if let Some(auth_hdr) = self.proxy_auth.format_authorization_header(
                    "GET",
                    self.url.path.as_deref(),
                    &user,
                    &pass,
                ) {
                    req.push_str(&format!("Proxy-Authorization: {auth_hdr}\r\n"));
                }
            }
        }

        req.push_str("Icy-MetaData: 1\r\n\r\n");
        req.into_bytes()
    }

    /// Connects to the server or proxy, sends the GET request, and parses response headers (`Connect()`).
    pub fn connect<C: HttpConnector>(&mut self, connector: &mut C) -> VlcResult<()> {
        self.location = None;
        self.mime = None;
        self.icy_genre = None;
        self.icy_name = None;
        self.icy_title = None;
        self.i_icy_meta = 0;
        self.i_icy_offset = 0;
        self.b_has_size = false;
        self.offset = 0;
        self.size = 0;

        let req = self.build_request();

        let (srv_host, srv_port) = if self.b_proxy {
            (
                self.proxy.host.clone().unwrap_or_default(),
                self.proxy.port,
            )
        } else {
            (self.url.host.clone().unwrap_or_default(), self.url.port)
        };

        debug_assert!(self.stream.is_none());
        let mut transport = connector.connect_tcp(&srv_host, srv_port)?;

        let write_res = transport.write_all_bytes(&req);
        match write_res {
            Ok(written) if written >= req.len() => {}
            _ => {
                transport.close();
                return Err(VlcError::Io("failed to send request".to_owned()));
            }
        }
        self.stream = Some(transport);

        // Read status line
        let status_line = match self.read_header_line() {
            Ok(Some(line)) => line,
            _ => {
                self.disconnect();
                return Err(VlcError::Io("failed to read answer".to_owned()));
            }
        };

        if status_line.starts_with("HTTP/1.") {
            let code_str = status_line.get(9..).unwrap_or("");
            self.i_code = parse_leading_i32(code_str);
        } else if status_line.starts_with("ICY") {
            let code_str = status_line.get(4..).unwrap_or("");
            self.i_code = parse_leading_i32(code_str);
            self.b_icecast = true;
            self.b_reconnect = true;
        } else {
            self.disconnect();
            return Err(VlcError::Generic(format!(
                "invalid HTTP reply '{status_line}'"
            )));
        }

        if self.i_code != HTTP_STATUS_UNAUTHORIZED && self.i_code >= HTTP_STATUS_ERROR_THRESHOLD {
            self.disconnect();
            return Err(VlcError::Generic(format!("HTTP error: {status_line}")));
        }

        // Read response headers until empty line
        loop {
            let line = match self.read_header_line() {
                Ok(Some(l)) => l,
                _ => {
                    self.disconnect();
                    return Err(VlcError::Io("failed to read answer".to_owned()));
                }
            };

            if line.is_empty() {
                break;
            }

            let Some((raw_name, raw_val)) = line.split_once(':') else {
                self.disconnect();
                return Err(VlcError::Generic(format!("malformed header line: {line}")));
            };

            let name = raw_name;
            let value = raw_val.trim_matches(|c| c == ' ' || c == '\t');

            if let Err(err) = self.handle_response_header(name, value) {
                self.disconnect();
                return Err(err);
            }
        }

        Ok(())
    }

    fn read_header_line(&mut self) -> Result<Option<String>, TransportError> {
        let Some(stream) = self.stream.as_mut() else {
            return Err(TransportError::Io("not connected".to_owned()));
        };
        stream.read_line()
    }

    fn handle_response_header(&mut self, name: &str, value: &str) -> VlcResult<()> {
        if name.eq_ignore_ascii_case("Content-Length") {
            let parsed = parse_leading_u64(value);
            if parsed > self.size {
                self.b_has_size = true;
                self.size = parsed;
            }
        } else if name.eq_ignore_ascii_case("Location") {
            let new_loc = if value.starts_with('/') {
                let host = self.url.host.as_deref().unwrap_or("");
                if self.url.port == HTTP_DEFAULT_PORT {
                    format!("http://{host}{value}")
                } else {
                    format!("http://{host}:{}{value}", self.url.port)
                }
            } else {
                value.to_owned()
            };
            self.location = Some(new_loc);
        } else if name.eq_ignore_ascii_case("Content-Type") {
            self.mime = Some(value.to_owned());
        } else if name.eq_ignore_ascii_case("Content-Encoding") {
            // Logged in C; stored in icy_headers only if needed for inspection.
        } else if name.eq_ignore_ascii_case("Server") {
            if strip_prefix_ascii_ci(value, "Icecast").is_some()
                || strip_prefix_ascii_ci(value, "Nanocaster").is_some()
            {
                self.b_reconnect = true;
                self.b_icecast = true;
            }
        } else if name.eq_ignore_ascii_case("Icy-MetaInt") {
            let mut metaint = parse_leading_i32(value);
            if metaint < 0 {
                metaint = 0;
            }
            self.i_icy_meta = metaint;
            if self.i_icy_meta > 1 {
                self.i_icy_offset = self.i_icy_meta as u64;
                self.b_icecast = true;
            }
        } else if name.eq_ignore_ascii_case("Icy-Name") {
            let decoded = vlc_xml_decode(&ensure_utf8(value.as_bytes()));
            self.meta.set(META_TITLE, decoded.clone());
            self.icy_name = Some(decoded);
            self.b_icecast = true;
            self.b_reconnect = true;
        } else if name.eq_ignore_ascii_case("Icy-Genre") {
            let decoded = vlc_xml_decode(&ensure_utf8(value.as_bytes()));
            self.meta.set(META_GENRE, decoded.clone());
            self.icy_genre = Some(decoded);
        } else if strip_prefix_ascii_ci(name, "Icy-Notice").is_some()
            || strip_prefix_ascii_ci(name, "icy-").is_some()
            || strip_prefix_ascii_ci(name, "ice-").is_some()
            || strip_prefix_ascii_ci(name, "x-audiocast").is_some()
        {
            self.icy_headers
                .insert(name.to_ascii_lowercase(), value.to_owned());
        } else if name.eq_ignore_ascii_case("www-authenticate") {
            self.auth.parse_www_authenticate_header(value);
        } else if name.eq_ignore_ascii_case("proxy-authenticate") {
            self.proxy_auth.parse_www_authenticate_header(value);
        } else if name.eq_ignore_ascii_case("authentication-info") {
            self.auth.parse_authentication_info_header(
                value,
                "",
                self.url.path.as_deref(),
                self.url.username.as_deref(),
                self.url.password.as_deref(),
            )?;
        } else if name.eq_ignore_ascii_case("proxy-authentication-info") {
            self.proxy_auth.parse_authentication_info_header(
                value,
                "",
                self.proxy.path.as_deref(),
                self.proxy.username.as_deref(),
                self.proxy.password.as_deref(),
            )?;
        }

        Ok(())
    }

    /// Closes the socket without wiping `auth` (used during Digest challenge-response).
    fn disconnect_socket_only(&mut self) {
        if let Some(mut s) = self.stream.take() {
            s.close();
        }
    }

    /// Disconnects the socket and resets authentication state (`Disconnect()`).
    pub fn disconnect(&mut self) {
        self.disconnect_socket_only();
        self.auth.deinit();
        self.proxy_auth.deinit();
    }

    /// Low-level socket read corresponding to `ReadData()`.
    fn read_data(&mut self, buf: &mut [u8]) -> VlcResult<Option<usize>> {
        let Some(stream) = self.stream.as_mut() else {
            return Err(VlcError::Generic("not connected".to_owned()));
        };
        match stream.read_bytes(buf) {
            Ok(n) => Ok(Some(n)),
            Err(TransportError::WouldBlockOrInterrupted) => Ok(None),
            Err(TransportError::Io(msg)) => Err(VlcError::Io(msg)),
        }
    }

    /// Reads up to `buf.len()` bytes from the HTTP/ICY stream (`Read()`).
    pub fn read<C: HttpConnector>(&mut self, buf: &mut [u8], connector: &mut C) -> ReadOutcome {
        if self.stream.is_none() {
            return ReadOutcome::Data(0);
        }

        let mut chunk_len = buf.len();
        if self.i_icy_meta > 0 {
            let max_rem = (u64::MAX - self.offset).min(chunk_len as u64) as usize;
            chunk_len = max_rem;

            if self.offset.saturating_add(chunk_len as u64) > self.i_icy_offset {
                chunk_len = self.i_icy_offset.saturating_sub(self.offset) as usize;
            }
        }

        let read_n = match self.read_data(&mut buf[..chunk_len]) {
            Ok(Some(n)) => n,
            Ok(None) => return ReadOutcome::Retry,
            Err(_) => return ReadOutcome::Data(0),
        };

        if read_n == 0 {
            self.disconnect();
            if self.b_reconnect && self.connect(connector).is_ok() {
                return ReadOutcome::Retry;
            }
            return ReadOutcome::Data(0);
        }

        self.offset += read_n as u64;

        if self.i_icy_meta > 0 && self.offset == self.i_icy_offset {
            if self.read_icy_meta().is_err() {
                return ReadOutcome::Data(0);
            }
            self.i_icy_offset = self.offset + self.i_icy_meta as u64;
        }

        ReadOutcome::Data(read_n)
    }

    /// Reads and parses inline ICY metadata block (`ReadICYMeta()`).
    pub fn read_icy_meta(&mut self) -> VlcResult<()> {
        let mut len_byte = [0u8; 1];
        match self.read_data(&mut len_byte)? {
            Some(1) => {}
            _ => return Err(VlcError::Generic("failed to read ICY meta length".to_owned())),
        }

        let size = (len_byte[0] as usize) << 4;
        let mut meta_buf = vec![0u8; size];
        let mut filled = 0usize;

        while filled < size {
            match self.read_data(&mut meta_buf[filled..])? {
                Some(n) if n > 0 => filled += n,
                _ => return Err(VlcError::Generic("truncated ICY metadata".to_owned())),
            }
        }

        let meta_str = ensure_utf8(&meta_buf);
        if let Some(title) = parse_icy_stream_title(&meta_str) {
            if self.icy_title.as_deref() != Some(title.as_str()) {
                self.meta.set(META_NOW_PLAYING, title.clone());
                self.icy_title = Some(title);
            }
        }

        Ok(())
    }

    /// Seeks in the HTTP stream (`Seek()`). Always returns `Err` for legacy `http.c`.
    pub fn seek(&mut self, _pos: u64) -> VlcResult<()> {
        Err(VlcError::Generic("seek unsupported on legacy HTTP access".to_owned()))
    }

    /// Queries or updates stream capabilities and properties (`Control()`).
    pub fn control(&mut self, query: StreamQuery) -> VlcResult<StreamControlValue> {
        match query {
            StreamQuery::CanSeek | StreamQuery::CanFastSeek => Ok(StreamControlValue::Bool(false)),
            StreamQuery::CanPause | StreamQuery::CanControlPace | StreamQuery::CanDownload => {
                Ok(StreamControlValue::Bool(true))
            }
            StreamQuery::GetPtsDelay => {
                Ok(StreamControlValue::Tick(vlc_tick_from_ms(self.network_caching_ms)))
            }
            StreamQuery::GetSize => {
                if !self.b_has_size {
                    return Err(VlcError::Generic("unknown stream size".to_owned()));
                }
                Ok(StreamControlValue::Size(self.size))
            }
            StreamQuery::SetPauseState(_) => Ok(StreamControlValue::Ack),
            StreamQuery::GetContentType => {
                let ct = if self.b_icecast && self.mime.is_none() {
                    "audio/mpeg".to_owned()
                } else if self.access_name.eq_ignore_ascii_case("itpc") {
                    "application/rss+xml".to_owned()
                } else if self.access_name.eq_ignore_ascii_case("unsv")
                    && self
                        .mime
                        .as_deref()
                        .is_some_and(|m| m.eq_ignore_ascii_case("misc/ultravox"))
                {
                    "video/nsa".to_owned()
                } else if let Some(mime) = &self.mime {
                    mime.clone()
                } else {
                    return Err(VlcError::Generic("unknown content type".to_owned()));
                };
                Ok(StreamControlValue::ContentType(ct))
            }
        }
    }
}

/// Parses `StreamTitle=...;` from an ICY metadata payload.
pub fn parse_icy_stream_title(meta: &str) -> Option<String> {
    let idx = find_ascii_ci(meta, "StreamTitle=")?;
    let rest = &meta[idx + "StreamTitle=".len()..];
    let raw = if let Some(quote) = rest.chars().next().filter(|&c| c == '\'' || c == '"') {
        let after_quote = &rest[quote.len_utf8()..];
        let closing = format!("{quote};");
        if let Some(end) = after_quote.find(&closing) {
            &after_quote[..end]
        } else if let Some(end) = after_quote.find(';') {
            &after_quote[..end]
        } else {
            after_quote
        }
    } else if let Some(end) = rest.find(';') {
        &rest[..end]
    } else {
        rest
    };

    Some(ensure_utf8(raw.as_bytes()))
}

/// Ensures UTF-8 output (`EnsureUTF8`).
pub fn ensure_utf8(bytes: &[u8]) -> String {
    let trimmed = match bytes.iter().position(|&b| b == 0) {
        Some(nul) => &bytes[..nul],
        None => bytes,
    };
    String::from_utf8_lossy(trimmed).into_owned()
}

/// Decodes basic XML entities (`vlc_xml_decode`).
pub fn vlc_xml_decode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after_amp = &rest[amp..];
        if let Some(semi) = after_amp.find(';') {
            let entity = &after_amp[1..semi];
            let decoded_char = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16).ok().and_then(char::from_u32)
                }
                _ if entity.starts_with('#') => {
                    entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                }
                _ => None,
            };

            if let Some(ch) = decoded_char {
                out.push(ch);
                rest = &after_amp[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = &rest[amp + 1..];
    }

    out.push_str(rest);
    out
}

fn strip_prefix_ascii_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if s.len() >= prefix.len() && s[..prefix.len()].eq_ignore_ascii_case(prefix) {
        Some(&s[prefix.len()..])
    } else {
        None
    }
}

fn find_ascii_ci(haystack: &str, needle: &str) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.len() > h.len() {
        return None;
    }
    h.windows(n.len()).position(|w| w.eq_ignore_ascii_case(n))
}

fn parse_leading_i32(s: &str) -> i32 {
    let s = s.trim_start();
    let mut end = 0usize;
    for (idx, ch) in s.char_indices() {
        if (idx == 0 && (ch == '+' || ch == '-')) || ch.is_ascii_digit() {
            end = idx + ch.len_utf8();
        } else {
            break;
        }
    }
    s[..end].parse::<i32>().unwrap_or(0)
}

fn parse_leading_u64(s: &str) -> u64 {
    let s = s.trim_start();
    let end = s
        .char_indices()
        .take_while(|(_, ch)| ch.is_ascii_digit())
        .map(|(idx, ch)| idx + ch.len_utf8())
        .last()
        .unwrap_or(0);
    s[..end].parse::<u64>().unwrap_or(0)
}

fn parse_auth_params(input: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let bytes = input.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }

        let key_start = i;
        while i < bytes.len() && bytes[i] != b'=' && bytes[i] != b',' {
            i += 1;
        }
        let key = input[key_start..i].trim().to_ascii_lowercase();
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1; // skip '='

        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }

        let val = if i < bytes.len() && bytes[i] == b'"' {
            i += 1;
            let mut v = String::new();
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    v.push(bytes[i + 1] as char);
                    i += 2;
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    v.push(bytes[i] as char);
                    i += 1;
                }
            }
            v
        } else {
            let val_start = i;
            while i < bytes.len() && bytes[i] != b',' {
                i += 1;
            }
            input[val_start..i].trim().to_owned()
        };

        if !key.is_empty() {
            map.insert(key, val);
        }
    }

    map
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// RFC 1321 MD5 digest formatted as lowercase hexadecimal for HTTP Digest authentication.
fn md5_hex(data: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];

    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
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
        for (idx, word) in m.iter_mut().enumerate() {
            let off = idx * 4;
            *word = u32::from_le_bytes([
                chunk[off],
                chunk[off + 1],
                chunk[off + 2],
                chunk[off + 3],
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

    let mut digest = [0u8; 16];
    digest[0..4].copy_from_slice(&a0.to_le_bytes());
    digest[4..8].copy_from_slice(&b0.to_le_bytes());
    digest[8..12].copy_from_slice(&c0.to_le_bytes());
    digest[12..16].copy_from_slice(&d0.to_le_bytes());

    let mut hex = String::with_capacity(32);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MockTransport {
        rx_chunks: VecDeque<Vec<u8>>,
        _sent: Vec<u8>,
        _closed: bool,
    }

    impl MockTransport {
        fn new(response: &[u8]) -> Self {
            Self {
                rx_chunks: VecDeque::from(vec![response.to_vec()]),
                _sent: Vec::new(),
                _closed: false,
            }
        }
    }

    impl HttpTransport for MockTransport {
        fn write_all_bytes(&mut self, buf: &[u8]) -> Result<usize, TransportError> {
            self._sent.extend_from_slice(buf);
            Ok(buf.len())
        }

        fn read_bytes(&mut self, buf: &mut [u8]) -> Result<usize, TransportError> {
            while let Some(front) = self.rx_chunks.front_mut() {
                if front.is_empty() {
                    self.rx_chunks.pop_front();
                    continue;
                }
                let n = buf.len().min(front.len());
                buf[..n].copy_from_slice(&front[..n]);
                front.drain(..n);
                return Ok(n);
            }
            Ok(0)
        }

        fn read_line(&mut self) -> Result<Option<String>, TransportError> {
            let mut raw = Vec::new();
            let mut one = [0u8; 1];
            loop {
                match self.read_bytes(&mut one)? {
                    0 => {
                        if raw.is_empty() {
                            return Ok(None);
                        }
                        break;
                    }
                    _ => {
                        if one[0] == b'\n' {
                            break;
                        }
                        if one[0] != b'\r' {
                            raw.push(one[0]);
                        }
                    }
                }
            }
            Ok(Some(String::from_utf8_lossy(&raw).into_owned()))
        }

        fn close(&mut self) {
            self._closed = true;
        }
    }

    // Keep connector purely safe by storing scripted responses directly.
    struct SafeConnector {
        responses: VecDeque<Vec<u8>>,
        endpoints: Vec<(String, u16)>,
    }

    impl SafeConnector {
        fn new(responses: Vec<Vec<u8>>) -> Self {
            Self {
                responses: responses.into(),
                endpoints: Vec::new(),
            }
        }
    }

    impl HttpConnector for SafeConnector {
        fn connect_tcp(&mut self, host: &str, port: u16) -> VlcResult<Box<dyn HttpTransport>> {
            self.endpoints.push((host.to_owned(), port));
            let resp = self
                .responses
                .pop_front()
                .ok_or_else(|| VlcError::Io("no scripted response".to_owned()))?;
            Ok(Box::new(MockTransport::new(&resp)))
        }
    }

    #[test]
    fn test_url_parse_and_xml_decode() {
        let url = VlcUrl::parse("http://alice:s3cr3t@example.com:8080/live/stream.mp3?bitrate=128#frag")
            .expect("valid URL");
        assert_eq!(url.protocol.as_deref(), Some("http"));
        assert_eq!(url.username.as_deref(), Some("alice"));
        assert_eq!(url.password.as_deref(), Some("s3cr3t"));
        assert_eq!(url.host.as_deref(), Some("example.com"));
        assert_eq!(url.port, 8080);
        assert_eq!(url.path.as_deref(), Some("/live/stream.mp3"));
        assert_eq!(url.option.as_deref(), Some("bitrate=128"));

        assert_eq!(
            vlc_xml_decode("Rock &amp; Roll &#x2605; &#65; &lt;Live&gt;"),
            "Rock & Roll \u{2605} A <Live>"
        );
    }

    #[test]
    fn test_open_redirect_relative_location() {
        let resp = b"HTTP/1.1 302 Found\r\nLocation: /new/feed.xml\r\n\r\n".to_vec();
        let mut env = DefaultHttpEnvironment::default();
        let mut conn = SafeConnector::new(vec![resp]);

        let outcome = HttpAccess::open("http://podcasts.example.org/old", "itpc", &mut env, &mut conn)
            .expect("redirect expected");
        match outcome {
            OpenOutcome::Redirect { location } => {
                assert_eq!(location, "http://podcasts.example.org/new/feed.xml");
            }
            OpenOutcome::Opened(_) => panic!("expected Redirect outcome"),
        }
        assert_eq!(conn.endpoints, vec![("podcasts.example.org".to_owned(), 80)]);
    }

    #[test]
    fn test_icy_metadata_extraction_and_control() {
        let mut payload = Vec::new();
        payload.extend_from_slice(
            b"ICY 200 OK\r\nIcy-Name: Radio &amp; Co\r\nIcy-Genre: Synthwave\r\nIcy-MetaInt: 4\r\n\r\n",
        );
        // 4 bytes of audio data
        payload.extend_from_slice(&[1, 2, 3, 4]);
        // ICY meta block: len = 2 -> 32 bytes
        let mut meta = b"StreamTitle='Night Drive';".to_vec();
        meta.resize(32, 0);
        payload.push(2);
        payload.extend_from_slice(&meta);
        // 4 more bytes of audio data followed by an empty (0-length) ICY meta block
        payload.extend_from_slice(&[5, 6, 7, 8]);
        payload.push(0);

        let mut env = DefaultHttpEnvironment {
            network_caching_ms: 1500,
            ..Default::default()
        };
        let mut conn = SafeConnector::new(vec![payload]);

        let mut access = match HttpAccess::open("http://radio.local:8000/stream", "http", &mut env, &mut conn)
            .expect("open ICY stream")
        {
            OpenOutcome::Opened(a) => a,
            OpenOutcome::Redirect { .. } => panic!("unexpected redirect"),
        };

        assert!(access.b_icecast);
        assert!(access.b_reconnect);
        assert_eq!(access.icy_name.as_deref(), Some("Radio & Co"));
        assert_eq!(access.icy_genre.as_deref(), Some("Synthwave"));
        assert_eq!(
            access.control(StreamQuery::GetContentType).unwrap(),
            StreamControlValue::ContentType("audio/mpeg".to_owned())
        );
        assert_eq!(
            access.control(StreamQuery::GetPtsDelay).unwrap(),
            StreamControlValue::Tick(vlc_tick_from_ms(1500))
        );

        let mut buf = [0u8; 16];
        // First read stops at Icy-MetaInt boundary (4 bytes) and parses inline StreamTitle
        assert_eq!(access.read(&mut buf, &mut conn), ReadOutcome::Data(4));
        assert_eq!(&buf[..4], &[1, 2, 3, 4]);
        assert_eq!(access.icy_title.as_deref(), Some("Night Drive"));
        assert_eq!(access.meta.get(META_NOW_PLAYING), Some("Night Drive"));

        // Second read gets the next 4 audio bytes
        assert_eq!(access.read(&mut buf, &mut conn), ReadOutcome::Data(4));
        assert_eq!(&buf[..4], &[5, 6, 7, 8]);
        access.close();
    }

    #[test]
    fn test_control_itpc_and_unsv_ultravox_and_size() {
        let resp_unsv =
            b"HTTP/1.0 200 OK\r\nContent-Type: misc/ultravox\r\nContent-Length: 4096\r\n\r\n"
                .to_vec();
        let mut env = DefaultHttpEnvironment::default();
        let mut conn = SafeConnector::new(vec![resp_unsv]);

        let mut access = match HttpAccess::open("unsv://stream.example.com/live", "unsv", &mut env, &mut conn)
            .expect("open unsv")
        {
            OpenOutcome::Opened(a) => a,
            _ => panic!("expected Opened"),
        };

        assert_eq!(
            access.control(StreamQuery::GetContentType).unwrap(),
            StreamControlValue::ContentType("video/nsa".to_owned())
        );
        assert_eq!(
            access.control(StreamQuery::GetSize).unwrap(),
            StreamControlValue::Size(4096)
        );
        assert_eq!(
            access.control(StreamQuery::CanSeek).unwrap(),
            StreamControlValue::Bool(false)
        );
        assert!(access.seek(100).is_err());
    }

    #[test]
    fn test_digest_challenge_401_retry_and_md5() {
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");

        let challenge = b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Digest realm=\"testrealm@host.com\", qop=\"auth\", nonce=\"dcd98b7102dd2f0e8b11d0f600bfb0c093\", opaque=\"5ccc069c403ebaf9f0171e9517f40e41\"\r\n\r\n".to_vec();
        let ok_resp = b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 2\r\n\r\nok".to_vec();

        let mut env = DefaultHttpEnvironment::default();
        let mut conn = SafeConnector::new(vec![challenge, ok_resp]);

        let mut access = match HttpAccess::open(
            "http://Mufasa:Circle%20Of%20Life@host.com/dir/index.html",
            "http",
            &mut env,
            &mut conn,
        )
        .expect("401 digest retry should succeed")
        {
            OpenOutcome::Opened(a) => a,
            _ => panic!("expected Opened"),
        };

        assert_eq!(access.i_code, 200);
        assert_eq!(access.auth.i_nonce, 1);
        let mut buf = [0u8; 4];
        assert_eq!(access.read(&mut buf, &mut conn), ReadOutcome::Data(2));
        assert_eq!(&buf[..2], b"ok");
    }
}
