//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/http/HTTPConnection.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/http/HTTPConnection.cpp` (and `HTTPConnection.hpp` interfaces)
//! - Copyright (C) 2010-2011 Klagenfurt University, 2014-2015 VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Maximum number of HTTP redirections followed by adaptive HTTP connections (`MAX_REDIRECTS`).
pub const MAX_REDIRECTS: u32 = 3;

/// Status returned by an adaptive HTTP request (`adaptive::http::RequestStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RequestStatus {
    Success,
    Redirection,
    Unauthorized,
    NotFound,
    GenericError,
}

/// Inclusive byte range (`adaptive::http::BytesRange`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct BytesRange {
    bytes_start: usize,
    bytes_end: usize,
    valid: bool,
}

impl BytesRange {
    /// Creates a valid byte range `[start, end]` (when `end == 0`, open-ended from `start`).
    pub const fn new(start: usize, end: usize) -> Self {
        Self {
            bytes_start: start,
            bytes_end: end,
            valid: true,
        }
    }

    /// Creates an open-ended byte range starting at `start` (`bytes=<start>-`).
    pub const fn from_start(start: usize) -> Self {
        Self {
            bytes_start: start,
            bytes_end: 0,
            valid: true,
        }
    }

    pub const fn is_valid(self) -> bool {
        self.valid
    }

    pub const fn get_start_byte(self) -> usize {
        self.bytes_start
    }

    pub const fn get_end_byte(self) -> usize {
        self.bytes_end
    }
}

/// Parsed connection endpoint and backend preference (`adaptive::http::ConnectionParams`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ConnectionParams {
    uri: String,
    scheme: String,
    hostname: String,
    path: String,
    port: u16,
    use_access: bool,
}

impl ConnectionParams {
    /// Parses a full URI or relative path into scheme, hostname, port, and path components.
    pub fn new(uri: impl Into<String>) -> Self {
        let mut params = Self {
            uri: uri.into(),
            ..Self::default()
        };
        params.parse();
        params
    }

    fn parse(&mut self) {
        self.scheme.clear();
        self.hostname.clear();
        self.path.clear();
        self.port = 0;

        let raw = self.uri.as_str();
        let rest = if let Some(idx) = raw.find("://") {
            self.scheme = raw[..idx].to_ascii_lowercase();
            &raw[idx + 3..]
        } else {
            self.path = raw.to_string();
            return;
        };

        let (authority, path_part) = match rest.find('/') {
            Some(slash_idx) => (&rest[..slash_idx], &rest[slash_idx..]),
            None => (rest, "/"),
        };
        self.path = path_part.to_string();

        // Strip optional userinfo (`user:pass@host`) when extracting host and port.
        let host_port = authority
            .rsplit_once('@')
            .map(|(_, hp)| hp)
            .unwrap_or(authority);

        if let Some(after_open) = host_port.strip_prefix('[') {
            if let Some(close_idx) = after_open.find(']') {
                self.hostname = after_open[..close_idx].to_string();
                let tail = &after_open[close_idx + 1..];
                if let Some(port_str) = tail.strip_prefix(':') {
                    self.port = port_str.parse::<u16>().unwrap_or(0);
                }
            } else {
                self.hostname = host_port.to_string();
            }
        } else if let Some((host, port_str)) = host_port.rsplit_once(':') {
            self.hostname = host.to_string();
            self.port = port_str.parse::<u16>().unwrap_or(0);
        } else {
            self.hostname = host_port.to_string();
        }
    }

    pub fn get_url(&self) -> &str {
        &self.uri
    }

    pub fn get_scheme(&self) -> &str {
        &self.scheme
    }

    pub fn get_hostname(&self) -> &str {
        &self.hostname
    }

    pub fn get_path(&self) -> &str {
        &self.path
    }

    pub const fn get_port(&self) -> u16 {
        self.port
    }

    pub fn is_local(&self) -> bool {
        self.scheme == "file" || (self.scheme.is_empty() && self.hostname.is_empty())
    }

    pub const fn uses_access(&self) -> bool {
        self.use_access
    }

    pub fn set_use_access(&mut self, use_access: bool) {
        self.use_access = use_access;
    }

    /// Updates the path component and rebuilds the full URI.
    pub fn set_path(&mut self, path: impl Into<String>) {
        let new_path = path.into();
        self.path = if new_path.is_empty() || new_path.starts_with('/') {
            new_path
        } else {
            format!("/{new_path}")
        };
        if self.scheme.is_empty() {
            self.uri = self.path.clone();
            return;
        }
        let host_fmt = if self.hostname.contains(':') {
            format!("[{}]", self.hostname)
        } else {
            self.hostname.clone()
        };
        if self.port != 0 {
            self.uri = format!("{}://{}:{}{}", self.scheme, host_fmt, self.port, self.path);
        } else {
            self.uri = format!("{}://{}{}", self.scheme, host_fmt, self.path);
        }
    }
}

/// Cookie jar / auth storage handle (`adaptive::http::AuthStorage`).
#[derive(Debug, Clone, Default)]
pub struct AuthStorage {
    cookies: Arc<Mutex<HashMap<String, String>>>,
}

impl AuthStorage {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_cookie(&self, name: impl Into<String>, value: impl Into<String>) {
        if let Ok(mut guard) = self.cookies.lock() {
            guard.insert(name.into(), value.into());
        }
    }

    pub fn get_cookie(&self, name: &str) -> Option<String> {
        self.cookies
            .lock()
            .ok()
            .and_then(|guard| guard.get(name).cloned())
    }
}

/// Credential lookup provenance order mirroring `vlc_credential::i_get_order`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum CredentialOrder {
    None = 0,
    FromUri = 1,
    MemoryKeystore = 2,
    Keystore = 3,
    UserDialog = 4,
}

/// Result of querying `vlc_credential_get`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Credential {
    pub username: Option<String>,
    pub password: Option<String>,
    pub realm: Option<String>,
    pub auth_type: Option<String>,
    pub order: CredentialOrder,
    pub from_keystore: bool,
    pub store: bool,
}

/// Status returned when acquiring credentials.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CredentialLookup {
    Found,
    NotFound,
    Interrupted,
}

/// Abstraction over VLC credential lookup and memory keystore caching.
pub trait CredentialProvider {
    fn get_credential(
        &mut self,
        url: &str,
        auth_type: Option<&str>,
        realm: Option<&str>,
        prompt_title: Option<&str>,
        prompt_message: Option<&str>,
        credential: &mut Credential,
    ) -> CredentialLookup;

    fn store_in_memory_keystore(&mut self, _url: &str, _credential: &Credential) {}
}

/// Default credential provider returning no credentials unless populated.
#[derive(Debug, Default)]
pub struct NullCredentialProvider;

impl CredentialProvider for NullCredentialProvider {
    fn get_credential(
        &mut self,
        _url: &str,
        _auth_type: Option<&str>,
        _realm: Option<&str>,
        _prompt_title: Option<&str>,
        _prompt_message: Option<&str>,
        _credential: &mut Credential,
    ) -> CredentialLookup {
        CredentialLookup::NotFound
    }
}

/// Outgoing HTTP request metadata formatted by `LibVLCHTTPSource::formatRequest`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HttpRequest {
    pub url: String,
    pub user_agent: Option<String>,
    pub referer: Option<String>,
    pub headers: Vec<(String, String)>,
}

impl HttpRequest {
    pub fn add_header(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.headers.push((key.into(), value.into()));
    }

    pub fn header(&self, key: &str) -> Option<&str> {
        self.headers
            .iter()
            .rev()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }
}

/// Incoming HTTP response metadata used by `LibVLCHTTPSource`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: i32,
    pub headers: Vec<(String, String)>,
    pub content_size: usize,
    pub basic_realm: Option<String>,
    pub redirect_location: Option<String>,
}

impl HttpResponse {
    pub fn get_header(&self, key: &str) -> Option<&str> {
        self.headers
            .iter()
            .rev()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }
}

/// Abstract HTTP resource handle mirroring `struct vlc_http_resource`.
pub trait HttpResourceHandle {
    fn set_login(&mut self, username: Option<&str>, password: Option<&str>);
    fn open(&mut self, req: &HttpRequest) -> VlcResult<()>;
    fn response(&self) -> Option<&HttpResponse>;
    fn read_block(&mut self) -> VlcResult<Option<VlcFrame>>;
}

/// Abstract HTTP manager mirroring `vlc_http_mgr`.
pub trait HttpResourceManager {
    fn create_resource(
        &mut self,
        url: &str,
        user_agent: Option<&str>,
        referer: Option<&str>,
    ) -> VlcResult<Box<dyn HttpResourceHandle>>;
}

/// Parses an HTTP `Content-Range` header of the form `bytes <start>-<end>...`.
pub fn parse_content_range_bytes(header: &str) -> Option<(usize, usize)> {
    let rest = header.trim().strip_prefix("bytes ")?.trim_start();
    let dash_idx = rest.find('-')?;
    let start_str = rest[..dash_idx].trim();
    if start_str.is_empty() || !start_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let start = start_str.parse::<usize>().ok()?;

    let after_dash = &rest[dash_idx + 1..];
    let end_digits_len = after_dash
        .bytes()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if end_digits_len == 0 {
        return None;
    }
    let end = after_dash[..end_digits_len].parse::<usize>().ok()?;
    Some((start, end))
}

/// Shared state for `AbstractConnection` subclasses.
#[derive(Debug, Clone)]
pub struct AbstractConnectionState {
    pub location_params: ConnectionParams,
    pub params: ConnectionParams,
    pub available: bool,
    pub content_length: usize,
    pub content_type: String,
    pub bytes_range: BytesRange,
    pub bytes_read: usize,
}

impl Default for AbstractConnectionState {
    fn default() -> Self {
        Self {
            location_params: ConnectionParams::default(),
            params: ConnectionParams::default(),
            available: true,
            content_length: 0,
            content_type: String::new(),
            bytes_range: BytesRange::default(),
            bytes_read: 0,
        }
    }
}

impl AbstractConnectionState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks the connection in use for `params_` when currently available.
    pub fn prepare(&mut self, params: &ConnectionParams) -> bool {
        if !self.available {
            return false;
        }
        self.params = params.clone();
        self.location_params = ConnectionParams::default();
        self.available = false;
        true
    }

    pub const fn get_content_length(&self) -> usize {
        self.content_length
    }

    pub const fn get_bytes_read(&self) -> usize {
        self.bytes_read
    }

    pub fn get_content_type(&self) -> &str {
        &self.content_type
    }

    pub const fn get_redirection(&self) -> &ConnectionParams {
        &self.location_params
    }
}

/// Common connection contract (`adaptive::http::AbstractConnection`).
pub trait AbstractConnection {
    fn prepare(&mut self, params: &ConnectionParams) -> bool;
    fn can_reuse(&self, params: &ConnectionParams) -> bool;
    fn request(&mut self, path: &str, range: BytesRange) -> RequestStatus;
    fn read(&mut self, buffer: &mut [u8]) -> VlcResult<usize>;
    fn get_content_length(&self) -> usize;
    fn get_bytes_read(&self) -> usize;
    fn get_content_type(&self) -> &str;
    fn get_redirection(&self) -> &ConnectionParams;
    fn set_used(&mut self, used: bool);
}

/// Pure-Rust port of `adaptive::http::LibVLCHTTPSource`.
pub struct LibVLCHTTPSource {
    total_read: usize,
    http_mgr: Option<Box<dyn HttpResourceManager>>,
    range: BytesRange,
    http_res: Option<Box<dyn HttpResourceHandle>>,
    current_request: Option<HttpRequest>,
    username: Option<String>,
    password: Option<String>,
    last_params: ConnectionParams,
    _auth_storage: AuthStorage,
}

impl LibVLCHTTPSource {
    pub fn new(http_mgr: Option<Box<dyn HttpResourceManager>>, auth_storage: AuthStorage) -> Self {
        Self {
            total_read: 0,
            http_mgr,
            range: BytesRange::default(),
            http_res: None,
            current_request: None,
            username: None,
            password: None,
            last_params: ConnectionParams::default(),
            _auth_storage: auth_storage,
        }
    }

    pub fn read_next_block(&mut self) -> Option<VlcFrame> {
        let res = self.http_res.as_mut()?;
        match res.read_block() {
            Ok(Some(block)) => {
                self.total_read += block.data.len();
                Some(block)
            }
            Ok(None) | Err(_) => None,
        }
    }

    pub fn reset(&mut self) {
        if self.http_res.is_some() {
            self.http_res = None;
            self.current_request = None;
            self.total_read = 0;
        }
    }

    /// Formats outgoing request headers (`Accept-Encoding`, `Cache-Control`, `Range`).
    pub fn format_request(&self, req: &mut HttpRequest) -> VlcResult<()> {
        req.add_header("Accept-Encoding", "deflate, gzip");
        req.add_header("Cache-Control", "no-cache");
        if self.range.is_valid() {
            if self.range.get_end_byte() > 0 {
                req.add_header(
                    "Range",
                    format!(
                        "bytes={}-{}",
                        self.range.get_start_byte(),
                        self.range.get_end_byte()
                    ),
                );
            } else {
                req.add_header("Range", format!("bytes={}-", self.range.get_start_byte()));
            }
        }
        Ok(())
    }

    /// Validates an HTTP 206 Partial Content response against the requested byte range.
    pub fn validate_response(&self, resp: &HttpResponse) -> VlcResult<()> {
        if resp.status == 206 {
            let content_range = resp.get_header("Content-Range").ok_or_else(|| {
                VlcError::Unsupported(
                    "multipart/byteranges 206 response without Content-Range".to_string(),
                )
            })?;
            let (start, end) = parse_content_range_bytes(content_range).ok_or_else(|| {
                VlcError::InvalidArg(format!("invalid Content-Range header: {content_range}"))
            })?;
            if start != self.range.get_start_byte()
                || start > end
                || (self.range.get_end_byte() > self.range.get_start_byte()
                    && self.range.get_end_byte() != end)
            {
                return Err(VlcError::InvalidArg(
                    "206 Content-Range does not match requested byte range".to_string(),
                ));
            }
        }
        Ok(())
    }

    pub fn set_credentials(&mut self, username: Option<&str>, password: Option<&str>) {
        self.username = username.map(ToOwned::to_owned);
        self.password = password.map(ToOwned::to_owned);
    }

    pub fn is_initialized(&self) -> bool {
        self.http_mgr.is_some()
    }

    pub const fn get_total_read(&self) -> usize {
        self.total_read
    }

    pub fn get_response_header(&self, key: &str) -> Option<&str> {
        self.http_res
            .as_ref()
            .and_then(|res| res.response())
            .and_then(|resp| resp.get_header(key))
    }

    pub const fn get_final_location(&self) -> &ConnectionParams {
        &self.last_params
    }

    pub fn get_size(&self) -> usize {
        self.http_res
            .as_ref()
            .and_then(|res| res.response())
            .map(|resp| resp.content_size)
            .unwrap_or(0)
    }

    pub fn create(
        &mut self,
        params: &ConnectionParams,
        ua: &str,
        referer: &str,
        range: BytesRange,
    ) -> VlcResult<()> {
        let mgr = self
            .http_mgr
            .as_mut()
            .ok_or_else(|| VlcError::Generic("HTTP manager not initialized".to_string()))?;

        self.range = range;
        self.last_params = params.clone();

        let ua_opt = if ua.is_empty() { None } else { Some(ua) };
        let ref_opt = if referer.is_empty() {
            None
        } else {
            Some(referer)
        };
        let resource = mgr.create_resource(params.get_url(), ua_opt, ref_opt)?;

        let mut req = HttpRequest {
            url: params.get_url().to_string(),
            user_agent: ua_opt.map(ToOwned::to_owned),
            referer: ref_opt.map(ToOwned::to_owned),
            headers: Vec::new(),
        };
        self.format_request(&mut req)?;

        self.http_res = Some(resource);
        self.current_request = Some(req);
        Ok(())
    }

    pub fn connect(&mut self, cred_provider: &mut dyn CredentialProvider) -> RequestStatus {
        {
            let (Some(res), Some(req)) = (self.http_res.as_mut(), self.current_request.as_ref())
            else {
                return RequestStatus::GenericError;
            };

            if self.username.is_some() || self.password.is_some() {
                res.set_login(self.username.as_deref(), self.password.as_deref());
            }

            if res.open(req).is_err() {
                return RequestStatus::GenericError;
            }
        }

        let Some(resp) = self.http_res.as_ref().and_then(|r| r.response()) else {
            return RequestStatus::GenericError;
        };
        if self.validate_response(resp).is_err() {
            return RequestStatus::GenericError;
        }

        let mut status = resp.status;
        if status < 0 {
            return RequestStatus::GenericError;
        }

        if status == 401 {
            let realm_opt = resp.basic_realm.clone();
            if let Some(realm) = realm_opt {
                let mut crd = Credential {
                    username: None,
                    password: None,
                    realm: Some(realm.clone()),
                    auth_type: Some("Basic".to_string()),
                    order: CredentialOrder::None,
                    from_keystore: false,
                    store: false,
                };
                let url = self.last_params.get_url().to_string();
                let lookup = cred_provider.get_credential(
                    &url,
                    Some("Basic"),
                    Some(&realm),
                    Some("HTTP authentication"),
                    Some(&format!(
                        "Please enter a valid login name and a password for realm {realm}."
                    )),
                    &mut crd,
                );

                if lookup == CredentialLookup::Found {
                    self.set_credentials(crd.username.as_deref(), crd.password.as_deref());
                    if self.abort_and_login().is_ok() {
                        status = self
                            .http_res
                            .as_ref()
                            .and_then(|r| r.response())
                            .map(|resp| resp.status)
                            .unwrap_or(-1);
                    }
                }

                if status > 0 && status < 400 && crd.order > CredentialOrder::MemoryKeystore {
                    // Force caching into memory keystore (matching upstream HTTPConnection.cpp).
                    crd.from_keystore = false;
                    crd.store = false;
                    cred_provider.store_in_memory_keystore(&url, &crd);
                }
            }
        }

        if status == 401 {
            return RequestStatus::Unauthorized;
        }
        if status >= 400 {
            return RequestStatus::GenericError;
        }

        let redir_opt = self
            .http_res
            .as_ref()
            .and_then(|r| r.response())
            .and_then(|resp| resp.redirect_location.clone());
        if let Some(redir) = redir_opt {
            let loc = ConnectionParams::new(redir);
            if loc.get_scheme().is_empty() {
                self.last_params.set_path(loc.get_path());
            } else {
                self.last_params = loc;
            }
            return RequestStatus::Redirection;
        }

        RequestStatus::Success
    }

    pub fn abort_and_login(&mut self) -> VlcResult<()> {
        {
            let (Some(res), Some(req)) = (self.http_res.as_mut(), self.current_request.as_ref())
            else {
                return Err(VlcError::Generic("no active HTTP resource".to_string()));
            };
            res.set_login(self.username.as_deref(), self.password.as_deref());
            res.open(req)?;
        }
        let resp = self
            .http_res
            .as_ref()
            .and_then(|res| res.response())
            .ok_or_else(|| VlcError::Generic("missing response after login".to_string()))?;
        self.validate_response(resp)
    }
}

/// Optional stream decompression filter (`vlc_stream_FilterNew(..., "inflate")`).
pub trait InflateFilter {
    fn inflate_chunk(&mut self, compressed: &[u8]) -> VlcResult<Vec<u8>>;
}

/// Pure-Rust port of `adaptive::http::LibVLCHTTPConnection`.
pub struct LibVLCHTTPConnection {
    state: AbstractConnectionState,
    useragent: String,
    referer: String,
    source: LibVLCHTTPSource,
    cred_provider: Box<dyn CredentialProvider>,
    inflate_filter: Option<Box<dyn InflateFilter>>,
    inflate_enabled: bool,
    stream_active: bool,
    buffered_chunk: Vec<u8>,
    buffered_offset: usize,
}

impl LibVLCHTTPConnection {
    pub fn new(
        http_mgr: Option<Box<dyn HttpResourceManager>>,
        auth_storage: AuthStorage,
        useragent: impl Into<String>,
        referer: impl Into<String>,
    ) -> Self {
        Self::with_providers(
            http_mgr,
            auth_storage,
            useragent,
            referer,
            Box::new(NullCredentialProvider),
            None,
        )
    }

    pub fn with_providers(
        http_mgr: Option<Box<dyn HttpResourceManager>>,
        auth_storage: AuthStorage,
        useragent: impl Into<String>,
        referer: impl Into<String>,
        cred_provider: Box<dyn CredentialProvider>,
        inflate_filter: Option<Box<dyn InflateFilter>>,
    ) -> Self {
        Self {
            state: AbstractConnectionState::new(),
            useragent: useragent.into(),
            referer: referer.into(),
            source: LibVLCHTTPSource::new(http_mgr, auth_storage),
            cred_provider,
            inflate_filter,
            inflate_enabled: false,
            stream_active: false,
            buffered_chunk: Vec::new(),
            buffered_offset: 0,
        }
    }

    pub fn reset(&mut self) {
        self.source.reset();
        self.stream_active = false;
        self.inflate_enabled = false;
        self.buffered_chunk.clear();
        self.buffered_offset = 0;
        self.state.bytes_range = BytesRange::default();
        self.state.content_type.clear();
        self.state.bytes_read = 0;
        self.state.content_length = 0;
    }

    pub fn state(&self) -> &AbstractConnectionState {
        &self.state
    }
}

impl AbstractConnection for LibVLCHTTPConnection {
    fn prepare(&mut self, params: &ConnectionParams) -> bool {
        self.state.prepare(params)
    }

    fn can_reuse(&self, params: &ConnectionParams) -> bool {
        if !self.state.available {
            return false;
        }
        self.state.params.get_hostname() == params.get_hostname()
            && self.state.params.get_scheme() == params.get_scheme()
            && self.state.params.get_port() == params.get_port()
    }

    fn request(&mut self, path: &str, range: BytesRange) -> RequestStatus {
        if !self.source.is_initialized() {
            return RequestStatus::GenericError;
        }

        self.reset();

        // Set new path for this query.
        self.state.params.set_path(path);
        self.state.bytes_range = range;

        if self
            .source
            .create(&self.state.params, &self.useragent, &self.referer, range)
            .is_err()
        {
            return RequestStatus::GenericError;
        }

        let mut crd = Credential {
            username: None,
            password: None,
            realm: None,
            auth_type: None,
            order: CredentialOrder::None,
            from_keystore: false,
            store: false,
        };
        let lookup = self.cred_provider.get_credential(
            self.state.params.get_url(),
            None,
            None,
            None,
            None,
            &mut crd,
        );
        match lookup {
            CredentialLookup::Found => {
                self.source
                    .set_credentials(crd.username.as_deref(), crd.password.as_deref());
            }
            CredentialLookup::Interrupted => return RequestStatus::GenericError,
            CredentialLookup::NotFound => {}
        }

        let status = self.source.connect(self.cred_provider.as_mut());
        if status != RequestStatus::Success {
            if status == RequestStatus::Redirection {
                self.state.location_params = self.source.get_final_location().clone();
            }
            return status;
        }

        self.stream_active = true;
        self.state.content_length = self.source.get_size();

        if let Some(ct) = self.source.get_response_header("Content-Type") {
            self.state.content_type = ct.to_string();
        }

        if let Some(enc) = self.source.get_response_header("Content-Encoding") {
            let lower = enc.to_ascii_lowercase();
            if (lower.contains("deflate") || lower.contains("gzip"))
                && self.inflate_filter.is_some()
            {
                self.inflate_enabled = true;
                self.state.content_length = 0;
            }
        }

        RequestStatus::Success
    }

    fn read(&mut self, buffer: &mut [u8]) -> VlcResult<usize> {
        if !self.stream_active {
            return Err(VlcError::Generic("stream is not open".to_string()));
        }
        if buffer.is_empty() {
            return Ok(0);
        }

        let mut written = 0usize;
        while written < buffer.len() {
            if self.buffered_offset < self.buffered_chunk.len() {
                let avail = self.buffered_chunk.len() - self.buffered_offset;
                let to_copy = avail.min(buffer.len() - written);
                buffer[written..written + to_copy].copy_from_slice(
                    &self.buffered_chunk[self.buffered_offset..self.buffered_offset + to_copy],
                );
                self.buffered_offset += to_copy;
                written += to_copy;
                continue;
            }

            let Some(block) = self.source.read_next_block() else {
                break;
            };
            self.buffered_chunk = if self.inflate_enabled {
                if let Some(filter) = self.inflate_filter.as_mut() {
                    filter.inflate_chunk(&block.data)?
                } else {
                    block.data
                }
            } else {
                block.data
            };
            self.buffered_offset = 0;
        }

        self.state.bytes_read = self.source.get_total_read();
        Ok(written)
    }

    fn get_content_length(&self) -> usize {
        self.state.get_content_length()
    }

    fn get_bytes_read(&self) -> usize {
        self.state.get_bytes_read()
    }

    fn get_content_type(&self) -> &str {
        self.state.get_content_type()
    }

    fn get_redirection(&self) -> &ConnectionParams {
        self.state.get_redirection()
    }

    fn set_used(&mut self, used: bool) {
        self.state.available = !used;
        if self.state.available {
            self.reset();
        }
    }
}

/// Abstract URL stream opened by `vlc_stream_NewURL`.
pub trait StreamUrlHandle {
    fn content_type(&self) -> Option<&str>;
    fn size(&self) -> Option<usize>;
    fn seek(&mut self, offset: usize) -> VlcResult<()>;
    fn attach_inflate_filter(&mut self) -> bool {
        false
    }
    fn read(&mut self, buffer: &mut [u8]) -> VlcResult<usize>;
}

/// Backend opener mirroring `vlc_stream_NewURL`.
pub trait StreamUrlOpener {
    fn open_url(&mut self, url: &str) -> VlcResult<Box<dyn StreamUrlHandle>>;
}

/// Default opener when no stream-access backend is attached.
#[derive(Debug, Default)]
pub struct UnavailableStreamUrlOpener;

impl StreamUrlOpener for UnavailableStreamUrlOpener {
    fn open_url(&mut self, url: &str) -> VlcResult<Box<dyn StreamUrlHandle>> {
        Err(VlcError::NotFound(format!("no stream opener for {url}")))
    }
}

/// Pure-Rust port of `adaptive::http::StreamUrlConnection`.
pub struct StreamUrlConnection {
    state: AbstractConnectionState,
    opener: Box<dyn StreamUrlOpener>,
    stream_url: Option<Box<dyn StreamUrlHandle>>,
}

impl StreamUrlConnection {
    pub fn new(opener: Box<dyn StreamUrlOpener>) -> Self {
        Self {
            state: AbstractConnectionState::new(),
            opener,
            stream_url: None,
        }
    }

    pub fn reset(&mut self) {
        self.stream_url = None;
        self.state.bytes_read = 0;
        self.state.content_length = 0;
        self.state.content_type.clear();
        self.state.bytes_range = BytesRange::default();
    }

    pub fn state(&self) -> &AbstractConnectionState {
        &self.state
    }
}

impl AbstractConnection for StreamUrlConnection {
    fn prepare(&mut self, params: &ConnectionParams) -> bool {
        self.state.prepare(params)
    }

    fn can_reuse(&self, params: &ConnectionParams) -> bool {
        if !self.state.available || !params.uses_access() {
            return false;
        }
        self.state.params.get_hostname() == params.get_hostname()
            && self.state.params.get_scheme() == params.get_scheme()
            && self.state.params.get_port() == params.get_port()
    }

    fn request(&mut self, path: &str, range: BytesRange) -> RequestStatus {
        self.reset();

        // Set new path for this query.
        self.state.params.set_path(path);

        let Ok(mut stream) = self.opener.open_url(self.state.params.get_url()) else {
            return RequestStatus::GenericError;
        };

        if let Some(ct) = stream.content_type() {
            self.state.content_type = ct.to_string();
        }

        let _ = stream.attach_inflate_filter();

        if range.is_valid() && range.get_end_byte() > 0 {
            if stream.seek(range.get_start_byte()).is_err() {
                return RequestStatus::GenericError;
            }
            self.state.bytes_range = range;
            self.state.content_length = range.get_end_byte() - range.get_start_byte() + 1;
        }

        if let Some(size) = stream.size() {
            if !range.is_valid() || self.state.content_length > size {
                self.state.content_length = size;
            }
        }

        self.stream_url = Some(stream);
        RequestStatus::Success
    }

    fn read(&mut self, buffer: &mut [u8]) -> VlcResult<usize> {
        if self.stream_url.is_none() {
            return Err(VlcError::Generic("stream URL is not open".to_string()));
        }
        if buffer.is_empty() {
            return Ok(0);
        }

        let to_read = if self.state.content_length != 0 {
            self.state
                .content_length
                .saturating_sub(self.state.bytes_read)
        } else {
            buffer.len()
        };
        if to_read == 0 {
            return Ok(0);
        }

        let req_len = buffer.len().min(to_read);
        let read_res = match self.stream_url.as_mut() {
            Some(stream) => stream.read(&mut buffer[..req_len]),
            None => return Err(VlcError::Generic("stream URL is not open".to_string())),
        };

        match read_res {
            Ok(n) => {
                self.state.bytes_read += n;
                if n < req_len || self.state.content_length == self.state.bytes_read {
                    self.reset();
                }
                Ok(n)
            }
            Err(err) => {
                self.reset();
                Err(err)
            }
        }
    }

    fn get_content_length(&self) -> usize {
        self.state.get_content_length()
    }

    fn get_bytes_read(&self) -> usize {
        self.state.get_bytes_read()
    }

    fn get_content_type(&self) -> &str {
        self.state.get_content_type()
    }

    fn get_redirection(&self) -> &ConnectionParams {
        self.state.get_redirection()
    }

    fn set_used(&mut self, used: bool) {
        self.state.available = !used;
        if self.state.available && self.state.content_length == self.state.bytes_read {
            self.reset();
        }
    }
}

/// Abstract connection factory (`adaptive::http::AbstractConnectionFactory`).
pub trait AbstractConnectionFactory {
    fn create_connection(&mut self, params: &ConnectionParams)
    -> Option<Box<dyn AbstractConnection>>;
}

/// Factory creating `LibVLCHTTPConnection` instances for HTTP/HTTPS endpoints.
pub struct LibVLCHTTPConnectionFactory {
    auth_storage: AuthStorage,
    useragent: String,
    referer: String,
    mgr_builder: Box<dyn FnMut() -> Option<Box<dyn HttpResourceManager>>>,
}

impl LibVLCHTTPConnectionFactory {
    pub fn new(
        auth_storage: AuthStorage,
        useragent: impl Into<String>,
        referer: impl Into<String>,
        mgr_builder: Box<dyn FnMut() -> Option<Box<dyn HttpResourceManager>>>,
    ) -> Self {
        Self {
            auth_storage,
            useragent: useragent.into(),
            referer: referer.into(),
            mgr_builder,
        }
    }
}

impl AbstractConnectionFactory for LibVLCHTTPConnectionFactory {
    fn create_connection(
        &mut self,
        params: &ConnectionParams,
    ) -> Option<Box<dyn AbstractConnection>> {
        if (params.get_scheme() != "http" && params.get_scheme() != "https")
            || params.get_hostname().is_empty()
        {
            return None;
        }
        let mgr = (self.mgr_builder)();
        Some(Box::new(LibVLCHTTPConnection::new(
            mgr,
            self.auth_storage.clone(),
            self.useragent.clone(),
            self.referer.clone(),
        )))
    }
}

/// Factory creating `StreamUrlConnection` instances.
pub struct StreamUrlConnectionFactory {
    opener_builder: Box<dyn FnMut() -> Box<dyn StreamUrlOpener>>,
}

impl StreamUrlConnectionFactory {
    pub fn new(opener_builder: Box<dyn FnMut() -> Box<dyn StreamUrlOpener>>) -> Self {
        Self { opener_builder }
    }
}

impl Default for StreamUrlConnectionFactory {
    fn default() -> Self {
        Self::new(Box::new(|| Box::new(UnavailableStreamUrlOpener)))
    }
}

impl AbstractConnectionFactory for StreamUrlConnectionFactory {
    fn create_connection(
        &mut self,
        _params: &ConnectionParams,
    ) -> Option<Box<dyn AbstractConnection>> {
        let opener = (self.opener_builder)();
        Some(Box::new(StreamUrlConnection::new(opener)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MockResource {
        _login: Option<(Option<String>, Option<String>)>,
        responses: VecDeque<HttpResponse>,
        current_resp: Option<HttpResponse>,
        blocks: VecDeque<Vec<u8>>,
        _last_req: Option<HttpRequest>,
    }

    impl HttpResourceHandle for MockResource {
        fn set_login(&mut self, username: Option<&str>, password: Option<&str>) {
            self._login = Some((
                username.map(ToOwned::to_owned),
                password.map(ToOwned::to_owned),
            ));
        }

        fn open(&mut self, req: &HttpRequest) -> VlcResult<()> {
            self._last_req = Some(req.clone());
            self.current_resp = self.responses.pop_front();
            Ok(())
        }

        fn response(&self) -> Option<&HttpResponse> {
            self.current_resp.as_ref()
        }

        fn read_block(&mut self) -> VlcResult<Option<VlcFrame>> {
            Ok(self.blocks.pop_front().map(VlcFrame::new))
        }
    }

    struct MockManager {
        resource: Option<MockResource>,
    }

    impl HttpResourceManager for MockManager {
        fn create_resource(
            &mut self,
            _url: &str,
            _user_agent: Option<&str>,
            _referer: Option<&str>,
        ) -> VlcResult<Box<dyn HttpResourceHandle>> {
            self.resource
                .take()
                .map(|r| Box::new(r) as Box<dyn HttpResourceHandle>)
                .ok_or_else(|| VlcError::Generic("no mock resource".to_string()))
        }
    }

    struct MockCredProvider {
        _stored: Vec<(String, Credential)>,
    }

    impl CredentialProvider for MockCredProvider {
        fn get_credential(
            &mut self,
            _url: &str,
            auth_type: Option<&str>,
            realm: Option<&str>,
            _prompt_title: Option<&str>,
            _prompt_message: Option<&str>,
            credential: &mut Credential,
        ) -> CredentialLookup {
            if auth_type == Some("Basic") && realm == Some("MediaRealm") {
                credential.username = Some("alice".to_string());
                credential.password = Some("secret".to_string());
                credential.order = CredentialOrder::UserDialog;
                CredentialLookup::Found
            } else {
                CredentialLookup::NotFound
            }
        }

        fn store_in_memory_keystore(&mut self, url: &str, credential: &Credential) {
            self._stored.push((url.to_string(), credential.clone()));
        }
    }

    struct MockStreamHandle {
        data: Vec<u8>,
        pos: usize,
        content_type: String,
    }

    impl StreamUrlHandle for MockStreamHandle {
        fn content_type(&self) -> Option<&str> {
            Some(&self.content_type)
        }

        fn size(&self) -> Option<usize> {
            Some(self.data.len())
        }

        fn seek(&mut self, offset: usize) -> VlcResult<()> {
            if offset > self.data.len() {
                return Err(VlcError::InvalidArg("seek out of range".to_string()));
            }
            self.pos = offset;
            Ok(())
        }

        fn read(&mut self, buffer: &mut [u8]) -> VlcResult<usize> {
            let avail = self.data.len().saturating_sub(self.pos);
            let n = avail.min(buffer.len());
            buffer[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
            Ok(n)
        }
    }

    struct MockStreamOpener {
        payload: Vec<u8>,
    }

    impl StreamUrlOpener for MockStreamOpener {
        fn open_url(&mut self, _url: &str) -> VlcResult<Box<dyn StreamUrlHandle>> {
            Ok(Box::new(MockStreamHandle {
                data: self.payload.clone(),
                pos: 0,
                content_type: "video/mp4".to_string(),
            }))
        }
    }

    #[test]
    fn test_range_formatting_and_206_validation() {
        let mut source = LibVLCHTTPSource::new(None, AuthStorage::new());
        let resp_ok = HttpResponse {
            status: 206,
            headers: vec![("content-range".to_string(), "bytes 10-19/100".to_string())],
            content_size: 10,
            ..HttpResponse::default()
        };
        source.range = BytesRange::new(10, 19);
        assert!(source.validate_response(&resp_ok).is_ok());

        let mut req = HttpRequest::default();
        source.format_request(&mut req).expect("format_request");
        assert_eq!(req.header("Accept-Encoding"), Some("deflate, gzip"));
        assert_eq!(req.header("Cache-Control"), Some("no-cache"));
        assert_eq!(req.header("Range"), Some("bytes=10-19"));

        let resp_bad = HttpResponse {
            status: 206,
            headers: vec![("Content-Range".to_string(), "bytes 11-19/100".to_string())],
            content_size: 9,
            ..HttpResponse::default()
        };
        assert!(source.validate_response(&resp_bad).is_err());
    }

    #[test]
    fn test_401_basic_auth_retry_and_redirect_handling() {
        let res = MockResource {
            _login: None,
            responses: VecDeque::from([
                HttpResponse {
                    status: 401,
                    basic_realm: Some("MediaRealm".to_string()),
                    ..HttpResponse::default()
                },
                HttpResponse {
                    status: 302,
                    redirect_location: Some("/cdn/seg1.m4s".to_string()),
                    ..HttpResponse::default()
                },
            ]),
            current_resp: None,
            blocks: VecDeque::new(),
            _last_req: None,
        };
        let mgr = MockManager {
            resource: Some(res),
        };
        let cred = Box::new(MockCredProvider {
            _stored: Vec::new(),
        });
        let mut conn = LibVLCHTTPConnection::with_providers(
            Some(Box::new(mgr)),
            AuthStorage::new(),
            "MediaStrike/1.0",
            "",
            cred,
            None,
        );

        let params = ConnectionParams::new("https://example.org:8443/live/init.mp4");
        assert!(conn.prepare(&params));
        let status = conn.request("/live/seg1.m4s", BytesRange::default());
        assert_eq!(status, RequestStatus::Redirection);
        assert_eq!(
            conn.get_redirection().get_url(),
            "https://example.org:8443/cdn/seg1.m4s"
        );
    }

    #[test]
    fn test_stream_url_connection_range_read_and_reuse() {
        let mut conn = StreamUrlConnection::new(Box::new(MockStreamOpener {
            payload: b"0123456789ABCDEF".to_vec(),
        }));
        let mut params = ConnectionParams::new("http://cdn.example.com/media.mp4");
        params.set_use_access(true);

        assert!(conn.prepare(&params));
        assert!(!conn.can_reuse(&params));
        assert_eq!(
            conn.request("/segment.mp4", BytesRange::new(4, 9)),
            RequestStatus::Success
        );
        assert_eq!(conn.get_content_length(), 6);
        assert_eq!(conn.get_content_type(), "video/mp4");

        let mut buf = [0u8; 8];
        let n = conn.read(&mut buf).expect("bounded read");
        assert_eq!(n, 6);
        assert_eq!(&buf[..n], b"456789");

        conn.set_used(false);
        assert!(conn.can_reuse(&params));
    }

    #[test]
    fn test_connection_factories() {
        let mut http_factory = LibVLCHTTPConnectionFactory::new(
            AuthStorage::new(),
            "VLC",
            "",
            Box::new(|| None),
        );
        assert!(http_factory
            .create_connection(&ConnectionParams::new("ftp://host/file"))
            .is_none());
        assert!(http_factory
            .create_connection(&ConnectionParams::new("https://"))
            .is_none());
        assert!(http_factory
            .create_connection(&ConnectionParams::new("https://example.com/a.mpd"))
            .is_some());

        let mut url_factory = StreamUrlConnectionFactory::default();
        assert!(url_factory
            .create_connection(&ConnectionParams::new("file:///tmp/a.mpd"))
            .is_some());
    }
}
