//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/http/HTTPConnection.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/http/HTTPConnection.hpp`
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Copyright (C) 2014 - 2015 VideoLAN and VLC Authors
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::HashMap;
use std::io::Read;

/// Maximum number of HTTP redirections followed per request
/// (`adaptive::http::MAX_REDIRECTS`).
pub const MAX_REDIRECTS: u32 = 3;

/// Status returned by [`AbstractConnection::request`]
/// (`adaptive::http::RequestStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RequestStatus {
    Success,
    Redirection,
    Unauthorized,
    NotFound,
    #[default]
    GenericError,
}

/// Byte range `[bytes_start, bytes_end]` for HTTP `Range` requests
/// (`adaptive::http::BytesRange`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct BytesRange {
    bytes_start: usize,
    bytes_end: usize,
}

impl Default for BytesRange {
    /// Constructs an invalid byte range (`bytes_start = 2`, `bytes_end = 1`),
    /// matching `BytesRange::BytesRange()`.
    fn default() -> Self {
        Self::invalid()
    }
}

impl BytesRange {
    /// Constructs an invalid sentinel byte range (`start = 2`, `end = 1`).
    pub const fn invalid() -> Self {
        Self {
            bytes_start: 2,
            bytes_end: 1,
        }
    }

    /// Constructs a byte range `[start, end]`, matching `BytesRange::BytesRange(size_t, size_t)`.
    pub const fn new(start: usize, end: usize) -> Self {
        Self {
            bytes_start: start,
            bytes_end: end,
        }
    }

    /// Returns `true` when the range is valid (`end >= start`, or `end == 0` for open-ended).
    pub const fn is_valid(&self) -> bool {
        if self.bytes_end < self.bytes_start {
            self.bytes_end == 0
        } else {
            true
        }
    }

    /// Returns the inclusive start byte offset (`BytesRange::getStartByte() const`).
    pub const fn get_start_byte(&self) -> usize {
        self.bytes_start
    }

    /// Returns the end byte offset (`BytesRange::getEndByte() const`).
    pub const fn get_end_byte(&self) -> usize {
        self.bytes_end
    }
}

/// Parsed connection target parameters (`adaptive::http::ConnectionParams`
/// and `adaptive::http::BackendPrefInterface`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ConnectionParams {
    uri: String,
    scheme: String,
    hostname: String,
    path: String,
    port: u16,
    use_access: bool,
}

impl Default for ConnectionParams {
    fn default() -> Self {
        Self {
            uri: String::new(),
            scheme: String::new(),
            hostname: String::new(),
            path: String::new(),
            port: 0,
            use_access: false,
        }
    }
}

impl ConnectionParams {
    /// Constructs and parses connection parameters from `uri`
    /// (`ConnectionParams::ConnectionParams(const std::string &)`).
    pub fn new(uri: impl Into<String>) -> Self {
        let mut params = Self {
            uri: uri.into(),
            ..Self::default()
        };
        params.parse();
        params
    }

    /// Returns the full URL string (`ConnectionParams::getUrl() const`).
    pub fn get_url(&self) -> &str {
        &self.uri
    }

    /// Returns the lowercase URL scheme (`ConnectionParams::getScheme() const`).
    pub fn get_scheme(&self) -> &str {
        &self.scheme
    }

    /// Returns the target hostname (`ConnectionParams::getHostname() const`).
    pub fn get_hostname(&self) -> &str {
        &self.hostname
    }

    /// Returns the path + optional query string (`ConnectionParams::getPath() const`).
    pub fn get_path(&self) -> &str {
        &self.path
    }

    /// Returns the resolved port (`80` for `http`, `443` for `https` by default)
    /// (`ConnectionParams::getPort() const`).
    pub const fn get_port(&self) -> u16 {
        self.port
    }

    /// Returns `true` when the scheme is neither `http` nor `https`
    /// (`ConnectionParams::isLocal() const`).
    pub fn is_local(&self) -> bool {
        self.scheme != "http" && self.scheme != "https"
    }

    /// Returns whether regular access stream fallback is preferred
    /// (`BackendPrefInterface::usesAccess() const`).
    pub const fn uses_access(&self) -> bool {
        self.use_access
    }

    /// Sets whether regular access stream fallback should be used
    /// (`BackendPrefInterface::setUseAccess(bool)`).
    pub fn set_use_access(&mut self, use_access: bool) {
        self.use_access = use_access;
    }

    /// Replaces the path component and recomposes the full URL
    /// (`ConnectionParams::setPath(const std::string &)`).
    pub fn set_path(&mut self, new_path: impl Into<String>) {
        let new_path = new_path.into();
        let mut composed = String::new();
        if !self.scheme.is_empty() {
            composed.push_str(&self.scheme);
            composed.push_str("://");
        }
        if !self.hostname.is_empty() {
            if self.hostname.contains(':') && !self.hostname.starts_with('[') {
                composed.push('[');
                composed.push_str(&self.hostname);
                composed.push(']');
            } else {
                composed.push_str(&self.hostname);
            }
            let default_port = match self.scheme.as_str() {
                "https" => 443,
                "http" => 80,
                _ => 0,
            };
            if self.port != 0 && self.port != default_port {
                composed.push(':');
                composed.push_str(&self.port.to_string());
            }
        }
        if !new_path.is_empty() && !new_path.starts_with('/') && !composed.is_empty() {
            composed.push('/');
        }
        composed.push_str(&new_path);
        self.path = new_path;
        self.uri = composed;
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
            raw
        };

        let (authority, path_and_query) = match rest.find(['/', '?', '#']) {
            Some(pos) => (&rest[..pos], &rest[pos..]),
            None => (rest, ""),
        };

        // Strip optional query fragment terminator `#` from path, preserving `?query`.
        let path_part = match path_and_query.find('#') {
            Some(hash_pos) => &path_and_query[..hash_pos],
            None => path_and_query,
        };
        if !path_part.is_empty() {
            self.path = path_part.to_string();
        }

        // Only treat authority as host[:port] when a scheme was present or authority is non-empty
        // and not a bare path.
        if !self.scheme.is_empty() || !authority.is_empty() {
            let host_port = match authority.rfind('@') {
                Some(at_pos) => &authority[at_pos + 1..],
                None => authority,
            };

            if host_port.starts_with('[') {
                if let Some(close_bracket) = host_port.find(']') {
                    self.hostname = host_port[1..close_bracket].to_string();
                    let after = &host_port[close_bracket + 1..];
                    if let Some(port_str) = after.strip_prefix(':') {
                        if let Ok(p) = port_str.parse::<u16>() {
                            self.port = p;
                        }
                    }
                } else {
                    self.hostname = host_port.to_string();
                }
            } else if let Some(colon_pos) = host_port.rfind(':') {
                let candidate_port = &host_port[colon_pos + 1..];
                if let Ok(p) = candidate_port.parse::<u16>() {
                    self.hostname = host_port[..colon_pos].to_string();
                    self.port = p;
                } else {
                    self.hostname = host_port.to_string();
                }
            } else {
                self.hostname = host_port.to_string();
            }
        }

        if self.port == 0 {
            self.port = if self.scheme == "https" { 443 } else { 80 };
        }
    }
}

/// Safe Rust representation of a VLC object context (`vlc_object_t *`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcObject {
    pub name: String,
    pub http_user_agent: String,
    pub http_referrer: String,
}

impl VlcObject {
    /// Creates a named VLC object context.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            http_user_agent: String::new(),
            http_referrer: String::new(),
        }
    }

    /// Reads an inherited string variable (mirrors `var_InheritString`).
    pub fn inherit_string(&self, key: &str) -> Option<&str> {
        let val = match key {
            "http-user-agent" => &self.http_user_agent,
            "http-referrer" => &self.http_referrer,
            _ => return None,
        };
        if val.is_empty() { None } else { Some(val.as_str()) }
    }
}

/// Safe Rust representation of cookie/authentication storage (`adaptive::http::AuthStorage`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AuthStorage {
    cookies: HashMap<String, String>,
}

impl AuthStorage {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_cookie(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.cookies.insert(key.into(), value.into());
    }

    pub fn get_cookie(&self, key: &str) -> Option<&str> {
        self.cookies.get(key).map(String::as_str)
    }
}

/// Buffered stream handle representing VLC `stream_t *`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct StreamHandle {
    data: Vec<u8>,
    cursor: usize,
    content_type: String,
    total_size: Option<usize>,
}

impl StreamHandle {
    /// Creates an in-memory stream handle for deterministic reading and seeking.
    pub fn from_bytes(data: Vec<u8>, content_type: impl Into<String>) -> Self {
        let len = data.len();
        Self {
            data,
            cursor: 0,
            content_type: content_type.into(),
            total_size: Some(len),
        }
    }

    /// Returns the stream's reported content type (`stream_ContentType`).
    pub fn content_type(&self) -> &str {
        &self.content_type
    }

    /// Returns the reported stream size (`vlc_stream_GetSize`).
    pub const fn size(&self) -> Option<usize> {
        self.total_size
    }

    /// Seeks to `offset` (`vlc_stream_Seek`).
    pub fn seek(&mut self, offset: usize) -> VlcResult<()> {
        if offset > self.data.len() {
            return Err(VlcError::InvalidArg(format!(
                "seek offset {offset} exceeds stream size {}",
                self.data.len()
            )));
        }
        self.cursor = offset;
        Ok(())
    }

    /// Reads up to `out.len()` bytes (`vlc_stream_Read`).
    pub fn read_bytes(&mut self, out: &mut [u8]) -> VlcResult<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        let mut slice = &self.data[self.cursor..];
        let n = slice
            .read(out)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        self.cursor += n;
        Ok(n)
    }
}

/// Plumbing source stream adapter (`adaptive::ChunksSourceStream`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ChunksSourceStream {
    active: bool,
}

impl ChunksSourceStream {
    pub const fn new() -> Self {
        Self { active: false }
    }

    /// Resets internal chunk stream state (`ChunksSourceStream::Reset()`).
    pub fn reset(&mut self) {
        self.active = false;
    }

    /// Returns whether a stream has been created and not yet reset.
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Creates a `StreamHandle` backed by the given payload (`ChunksSourceStream::makeStream()`).
    pub fn make_stream(&mut self, payload: Vec<u8>, content_type: &str) -> StreamHandle {
        self.active = true;
        StreamHandle::from_bytes(payload, content_type)
    }
}

/// Underlying libvlc HTTP source (`adaptive::http::LibVLCHTTPSource`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibVLCHttpSource {
    object: VlcObject,
    initialized: bool,
    total_read: usize,
    range: BytesRange,
    username: Option<String>,
    password: Option<String>,
    last_params: ConnectionParams,
    response_headers: HashMap<String, String>,
    response_status: Option<u16>,
    response_body: Vec<u8>,
}

impl LibVLCHttpSource {
    /// Creates a new `LibVLCHttpSource` bound to `object`.
    pub fn new(object: VlcObject) -> Self {
        Self {
            object,
            initialized: true,
            total_read: 0,
            range: BytesRange::invalid(),
            username: None,
            password: None,
            last_params: ConnectionParams::default(),
            response_headers: HashMap::new(),
            response_status: None,
            response_body: Vec::new(),
        }
    }

    /// Returns whether the HTTP manager is initialized (`isInitialized() const`).
    pub const fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Resets active HTTP resource state (`reset()`).
    pub fn reset(&mut self) {
        self.total_read = 0;
        self.range = BytesRange::invalid();
        self.response_headers.clear();
        self.response_status = None;
        self.response_body.clear();
    }

    /// Sets Basic authentication credentials (`setCredentials`).
    pub fn set_credentials(&mut self, username: Option<String>, password: Option<String>) {
        self.username = username;
        self.password = password;
    }

    /// Returns the associated VLC object context.
    pub const fn object(&self) -> &VlcObject {
        &self.object
    }

    /// Returns the configured Basic authentication username, if any.
    pub fn username(&self) -> Option<&str> {
        self.username.as_deref()
    }

    /// Returns the configured Basic authentication password, if any.
    pub fn password(&self) -> Option<&str> {
        self.password.as_deref()
    }

    /// Returns total bytes read across blocks (`getTotalRead() const`).
    pub const fn get_total_read(&self) -> usize {
        self.total_read
    }

    /// Records bytes read from the source stream.
    pub fn record_read(&mut self, bytes: usize) {
        self.total_read = self.total_read.saturating_add(bytes);
    }

    /// Returns the final location parameters (after redirect parsing) (`getFinalLocation() const`).
    pub const fn get_final_location(&self) -> &ConnectionParams {
        &self.last_params
    }

    /// Returns the response header value for `key` (case-insensitive lookup).
    pub fn get_response_header(&self, key: &str) -> Option<&str> {
        self.response_headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }

    /// Returns the response payload size (`getSize() const`).
    pub fn get_size(&self) -> usize {
        self.response_body.len()
    }

    /// Formats standard request headers (`Accept-Encoding`, `Cache-Control`, and `Range`).
    pub fn format_request_headers(&self) -> Vec<(String, String)> {
        let mut headers = vec![
            ("Accept-Encoding".to_string(), "deflate, gzip".to_string()),
            ("Cache-Control".to_string(), "no-cache".to_string()),
        ];
        if self.range.is_valid() {
            let range_val = if self.range.get_end_byte() > 0 {
                format!(
                    "bytes={}-{}",
                    self.range.get_start_byte(),
                    self.range.get_end_byte()
                )
            } else {
                format!("bytes={}-", self.range.get_start_byte())
            };
            headers.push(("Range".to_string(), range_val));
        }
        headers
    }

    /// Validates an HTTP `206 Partial Content` `Content-Range` header against `self.range`
    /// (`LibVLCHTTPSource::validateResponse`).
    pub fn validate_content_range(&self, status: u16, content_range: Option<&str>) -> bool {
        if status != 206 {
            return true;
        }
        let Some(header) = content_range else {
            // Multipart/byteranges without a single Content-Range is unsupported.
            return false;
        };
        let Some(rest) = header.trim().strip_prefix("bytes ") else {
            return false;
        };
        let range_spec = rest.split('/').next().unwrap_or("");
        let mut parts = range_spec.splitn(2, '-');
        let Some(start_str) = parts.next() else {
            return false;
        };
        let Some(end_str) = parts.next() else {
            return false;
        };
        let Ok(start) = start_str.trim().parse::<usize>() else {
            return false;
        };
        let Ok(end) = end_str.trim().parse::<usize>() else {
            return false;
        };

        if start != self.range.get_start_byte() || start > end {
            return false;
        }
        if self.range.get_end_byte() > self.range.get_start_byte()
            && self.range.get_end_byte() != end
        {
            return false;
        }
        true
    }

    /// Prepares a request with target `params` and `range` (`create`).
    pub fn create(&mut self, params: &ConnectionParams, range: BytesRange) -> VlcResult<()> {
        if !self.initialized {
            return Err(VlcError::Generic(
                "HTTP source is not initialized".to_string(),
            ));
        }
        self.range = range;
        self.last_params = params.clone();
        Ok(())
    }

    /// Stages a synthetic/cached HTTP response on the source for pure-Rust execution or testing.
    pub fn stage_response(
        &mut self,
        status: u16,
        headers: HashMap<String, String>,
        body: Vec<u8>,
    ) {
        self.response_status = Some(status);
        self.response_headers = headers;
        self.response_body = body;
    }

    /// Evaluates the current staged response into a [`RequestStatus`] (`connect`).
    pub fn connect(&mut self) -> RequestStatus {
        let Some(status) = self.response_status else {
            return RequestStatus::GenericError;
        };

        let content_range = self.get_response_header("Content-Range").map(str::to_string);
        if !self.validate_content_range(status, content_range.as_deref()) {
            return RequestStatus::GenericError;
        }

        if status == 401 {
            return RequestStatus::Unauthorized;
        }
        if status == 404 {
            return RequestStatus::NotFound;
        }
        if status >= 400 {
            return RequestStatus::GenericError;
        }

        if (300..400).contains(&status) {
            if let Some(location) = self.get_response_header("Location").map(str::to_string) {
                let loc = ConnectionParams::new(location);
                if loc.get_scheme().is_empty() {
                    self.last_params.set_path(loc.get_path());
                } else {
                    self.last_params = loc;
                }
                return RequestStatus::Redirection;
            }
        }

        RequestStatus::Success
    }
}

/// Shared protected state for [`AbstractConnection`] implementations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AbstractConnectionState {
    pub p_object: VlcObject,
    pub locationparams: ConnectionParams,
    pub params: ConnectionParams,
    pub available: bool,
    pub content_length: usize,
    pub content_type: String,
    pub bytes_range: BytesRange,
    pub bytes_read: usize,
}

impl AbstractConnectionState {
    /// Initializes a connection state (`AbstractConnection::AbstractConnection(vlc_object_t *)`).
    pub fn new(p_object: VlcObject) -> Self {
        Self {
            p_object,
            locationparams: ConnectionParams::default(),
            params: ConnectionParams::default(),
            available: true,
            content_length: 0,
            content_type: String::new(),
            bytes_range: BytesRange::invalid(),
            bytes_read: 0,
        }
    }

    /// Prepares the connection for a request (`AbstractConnection::prepare`).
    pub fn prepare(&mut self, params: &ConnectionParams) -> bool {
        if !self.available {
            return false;
        }
        self.params = params.clone();
        self.locationparams = ConnectionParams::default();
        self.available = false;
        true
    }
}

/// Polymorphic HTTP connection interface (`adaptive::http::AbstractConnection`).
pub trait AbstractConnection {
    /// Prepares this connection for `params`, returning `false` if already in use.
    fn prepare(&mut self, params: &ConnectionParams) -> bool;

    /// Returns `true` if this connection can be reused for `params`.
    fn can_reuse(&self, params: &ConnectionParams) -> bool;

    /// Executes an HTTP request for `path` and optional `range`.
    fn request(&mut self, path: &str, range: BytesRange) -> RequestStatus;

    /// Reads up to `buffer.len()` bytes into `buffer`.
    fn read(&mut self, buffer: &mut [u8]) -> VlcResult<usize>;

    /// Returns the expected content length in bytes (`0` if unknown).
    fn get_content_length(&self) -> usize;

    /// Returns the total bytes read so far for the active request.
    fn get_bytes_read(&self) -> usize;

    /// Returns the response `Content-Type` string.
    fn get_content_type(&self) -> &str;

    /// Returns the redirection target parameters when [`RequestStatus::Redirection`] occurred.
    fn get_redirection(&self) -> &ConnectionParams;

    /// Marks the connection as currently used (`true`) or available for reuse (`false`).
    fn set_used(&mut self, used: bool);
}

/// Adaptive HTTP connection backed by libvlc's HTTP resource stack
/// (`adaptive::http::LibVLCHTTPConnection`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibVLCHttpConnection {
    state: AbstractConnectionState,
    useragent: String,
    referer: String,
    source: LibVLCHttpSource,
    source_stream: ChunksSourceStream,
    stream: Option<StreamHandle>,
    auth_storage: AuthStorage,
}

impl LibVLCHttpConnection {
    /// Creates a new `LibVLCHttpConnection`
    /// (`LibVLCHTTPConnection::LibVLCHTTPConnection(vlc_object_t *, AuthStorage *)`).
    pub fn new(p_object: VlcObject, auth_storage: AuthStorage) -> Self {
        let useragent = p_object
            .inherit_string("http-user-agent")
            .unwrap_or_default()
            .to_string();
        let referer = p_object
            .inherit_string("http-referrer")
            .unwrap_or_default()
            .to_string();
        let source = LibVLCHttpSource::new(p_object.clone());
        Self {
            state: AbstractConnectionState::new(p_object),
            useragent,
            referer,
            source,
            source_stream: ChunksSourceStream::new(),
            stream: None,
            auth_storage,
        }
    }

    /// Returns the configured HTTP `User-Agent` string.
    pub fn user_agent(&self) -> &str {
        &self.useragent
    }

    /// Returns the configured HTTP `Referer` string.
    pub fn referer(&self) -> &str {
        &self.referer
    }

    /// Returns a mutable reference to the underlying [`LibVLCHttpSource`] (for response staging).
    pub fn source_mut(&mut self) -> &mut LibVLCHttpSource {
        &mut self.source
    }

    /// Returns a reference to the underlying [`LibVLCHttpSource`].
    pub const fn source(&self) -> &LibVLCHttpSource {
        &self.source
    }

    /// Returns a reference to the attached [`AuthStorage`].
    pub const fn auth_storage(&self) -> &AuthStorage {
        &self.auth_storage
    }

    /// Resets per-request stream state (`LibVLCHTTPConnection::reset()`).
    pub fn reset(&mut self) {
        self.source.reset();
        self.source_stream.reset();
        self.stream = None;
        self.state.bytes_range = BytesRange::invalid();
        self.state.content_type.clear();
        self.state.bytes_read = 0;
        self.state.content_length = 0;
    }
}

impl AbstractConnection for LibVLCHttpConnection {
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

        // Preserve any pre-staged response only if caller staged it before calling `request`,
        // otherwise reset clears previous transfer state.
        let staged_status = self.source.response_status;
        let staged_headers = self.source.response_headers.clone();
        let staged_body = self.source.response_body.clone();

        self.reset();

        self.state.params.set_path(path);
        self.state.bytes_range = range;

        if self.source.create(&self.state.params, range).is_err() {
            return RequestStatus::GenericError;
        }

        if let Some(code) = staged_status {
            self.source.stage_response(code, staged_headers, staged_body);
        }

        let status = self.source.connect();
        if status != RequestStatus::Success {
            if status == RequestStatus::Redirection {
                self.state.locationparams = self.source.get_final_location().clone();
            }
            return status;
        }

        let content_type = self
            .source
            .get_response_header("Content-Type")
            .unwrap_or_default()
            .to_string();
        let content_encoding = self
            .source
            .get_response_header("Content-Encoding")
            .unwrap_or_default()
            .to_string();

        self.source_stream.reset();
        let body = self.source.response_body.clone();
        let stream = self.source_stream.make_stream(body, &content_type);
        self.state.content_type = content_type;

        if content_encoding.contains("deflate") || content_encoding.contains("gzip") {
            self.state.content_length = 0;
        } else {
            self.state.content_length = self.source.get_size();
        }
        self.stream = Some(stream);

        RequestStatus::Success
    }

    fn read(&mut self, buffer: &mut [u8]) -> VlcResult<usize> {
        let Some(stream) = self.stream.as_mut() else {
            return Err(VlcError::Generic("no active HTTP stream".to_string()));
        };
        let n = stream.read_bytes(buffer)?;
        self.source.record_read(n);
        self.state.bytes_read = self.source.get_total_read();
        Ok(n)
    }

    fn get_content_length(&self) -> usize {
        self.state.content_length
    }

    fn get_bytes_read(&self) -> usize {
        self.state.bytes_read
    }

    fn get_content_type(&self) -> &str {
        &self.state.content_type
    }

    fn get_redirection(&self) -> &ConnectionParams {
        &self.state.locationparams
    }

    fn set_used(&mut self, used: bool) {
        self.state.available = !used;
        if self.state.available {
            self.reset();
        }
    }
}

/// Adaptive connection backed by a generic VLC `stream_t` URL stream
/// (`adaptive::http::StreamUrlConnection`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct StreamUrlConnection {
    state: AbstractConnectionState,
    p_streamurl: Option<StreamHandle>,
    staged_stream: Option<StreamHandle>,
}

impl StreamUrlConnection {
    /// Creates a new `StreamUrlConnection` (`StreamUrlConnection::StreamUrlConnection(vlc_object_t *)`).
    pub fn new(p_object: VlcObject) -> Self {
        Self {
            state: AbstractConnectionState::new(p_object),
            p_streamurl: None,
            staged_stream: None,
        }
    }

    /// Attaches a stream handle to be opened on the next `request()` call.
    pub fn stage_stream(&mut self, stream: StreamHandle) {
        self.staged_stream = Some(stream);
    }

    /// Resets stream and byte-accounting state (`StreamUrlConnection::reset()`).
    pub fn reset(&mut self) {
        self.p_streamurl = None;
        self.state.bytes_read = 0;
        self.state.content_length = 0;
        self.state.content_type.clear();
        self.state.bytes_range = BytesRange::invalid();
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
        self.state.params.set_path(path);

        let Some(mut stream) = self.staged_stream.take() else {
            return RequestStatus::GenericError;
        };

        self.state.content_type = stream.content_type().to_string();

        if range.is_valid() && range.get_end_byte() > 0 {
            if stream.seek(range.get_start_byte()).is_err() {
                return RequestStatus::GenericError;
            }
            self.state.bytes_range = range;
            self.state.content_length = range
                .get_end_byte()
                .saturating_sub(range.get_start_byte())
                .saturating_add(1);
        }

        if let Some(stream_size) = stream.size() {
            if !range.is_valid() || self.state.content_length > stream_size {
                self.state.content_length = stream_size;
            }
        }

        self.p_streamurl = Some(stream);
        RequestStatus::Success
    }

    fn read(&mut self, buffer: &mut [u8]) -> VlcResult<usize> {
        let Some(stream) = self.p_streamurl.as_mut() else {
            return Err(VlcError::Generic("stream url is not open".to_string()));
        };

        if buffer.is_empty() {
            return Ok(0);
        }

        let to_read = if self.state.content_length > 0 {
            self.state.content_length.saturating_sub(self.state.bytes_read)
        } else {
            buffer.len()
        };
        if to_read == 0 {
            return Ok(0);
        }

        let max_len = buffer.len().min(to_read);
        let res = stream.read_bytes(&mut buffer[..max_len]);
        match res {
            Ok(n) => {
                self.state.bytes_read = self.state.bytes_read.saturating_add(n);
                if n < max_len || self.state.content_length == self.state.bytes_read {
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
        self.state.content_length
    }

    fn get_bytes_read(&self) -> usize {
        self.state.bytes_read
    }

    fn get_content_type(&self) -> &str {
        &self.state.content_type
    }

    fn get_redirection(&self) -> &ConnectionParams {
        &self.state.locationparams
    }

    fn set_used(&mut self, used: bool) {
        self.state.available = !used;
        if self.state.available && self.state.content_length == self.state.bytes_read {
            self.reset();
        }
    }
}

/// Abstract factory for creating adaptive HTTP connections
/// (`adaptive::http::AbstractConnectionFactory`).
pub trait AbstractConnectionFactory {
    /// Creates a new connection instance suitable for `params`, or `None` if unsupported.
    fn create_connection(
        &self,
        object: &VlcObject,
        params: &ConnectionParams,
    ) -> Option<Box<dyn AbstractConnection>>;
}

/// Connection factory producing [`LibVLCHttpConnection`] instances for HTTP/HTTPS URLs
/// (`adaptive::http::LibVLCHTTPConnectionFactory`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct LibVLCHttpConnectionFactory {
    auth_storage: AuthStorage,
}

impl LibVLCHttpConnectionFactory {
    /// Creates a factory bound to `auth_storage`
    /// (`LibVLCHTTPConnectionFactory::LibVLCHTTPConnectionFactory(AuthStorage *)`).
    pub fn new(auth_storage: AuthStorage) -> Self {
        Self { auth_storage }
    }
}

impl AbstractConnectionFactory for LibVLCHttpConnectionFactory {
    fn create_connection(
        &self,
        object: &VlcObject,
        params: &ConnectionParams,
    ) -> Option<Box<dyn AbstractConnection>> {
        if (params.get_scheme() != "http" && params.get_scheme() != "https")
            || params.get_hostname().is_empty()
        {
            return None;
        }
        Some(Box::new(LibVLCHttpConnection::new(
            object.clone(),
            self.auth_storage.clone(),
        )))
    }
}

/// Connection factory producing [`StreamUrlConnection`] instances
/// (`adaptive::http::StreamUrlConnectionFactory`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct StreamUrlConnectionFactory;

impl StreamUrlConnectionFactory {
    /// Creates a `StreamUrlConnectionFactory` (`StreamUrlConnectionFactory::StreamUrlConnectionFactory()`).
    pub const fn new() -> Self {
        Self
    }
}

impl AbstractConnectionFactory for StreamUrlConnectionFactory {
    fn create_connection(
        &self,
        object: &VlcObject,
        _params: &ConnectionParams,
    ) -> Option<Box<dyn AbstractConnection>> {
        Some(Box::new(StreamUrlConnection::new(object.clone())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_redirects_and_connection_params_parsing() {
        assert_eq!(MAX_REDIRECTS, 3);

        let mut params =
            ConnectionParams::new("https://cdn.example.com:8443/live/seg1.m4s?token=abc");
        assert_eq!(params.get_scheme(), "https");
        assert_eq!(params.get_hostname(), "cdn.example.com");
        assert_eq!(params.get_port(), 8443);
        assert_eq!(params.get_path(), "/live/seg1.m4s?token=abc");
        assert!(!params.is_local());

        params.set_path("/live/seg2.m4s");
        assert_eq!(params.get_path(), "/live/seg2.m4s");
        assert_eq!(params.get_url(), "https://cdn.example.com:8443/live/seg2.m4s");

        let local = ConnectionParams::new("file:///tmp/manifest.mpd");
        assert!(local.is_local());
        assert_eq!(local.get_port(), 80);
    }

    #[test]
    fn prepare_and_connection_reuse_contracts() {
        let obj = VlcObject::new("adaptive-test");
        let http_params = ConnectionParams::new("https://media.example.org/dash/init.mp4");
        let same_origin = ConnectionParams::new("https://media.example.org/dash/seg1.m4s");
        let other_port = ConnectionParams::new("https://media.example.org:8443/dash/seg1.m4s");

        let mut libvlc_conn = LibVLCHttpConnection::new(obj.clone(), AuthStorage::new());
        assert!(libvlc_conn.can_reuse(&http_params) == false);
        assert!(libvlc_conn.prepare(&http_params));
        // Double-prepare while unavailable must fail.
        assert!(!libvlc_conn.prepare(&same_origin));
        assert!(!libvlc_conn.can_reuse(&same_origin));

        libvlc_conn.set_used(false);
        assert!(libvlc_conn.can_reuse(&same_origin));
        assert!(!libvlc_conn.can_reuse(&other_port));

        let mut access_params = same_origin.clone();
        access_params.set_use_access(true);
        let mut stream_conn = StreamUrlConnection::new(obj);
        assert!(stream_conn.prepare(&http_params));
        stream_conn.set_used(false);
        // StreamUrlConnection only allows reuse when params.uses_access() is true.
        assert!(!stream_conn.can_reuse(&same_origin));
        assert!(stream_conn.can_reuse(&access_params));
    }

    #[test]
    fn factories_filter_schemes_and_hostnames() {
        let obj = VlcObject::new("factory-test");
        let http_factory = LibVLCHttpConnectionFactory::new(AuthStorage::new());
        let stream_factory = StreamUrlConnectionFactory::new();

        let file_params = ConnectionParams::new("file:///media/video.ts");
        let empty_host = ConnectionParams::new("http:///missing-host.m3u8");
        let valid_http = ConnectionParams::new("http://vod.example.com/playlist.m3u8");

        assert!(http_factory.create_connection(&obj, &file_params).is_none());
        assert!(http_factory.create_connection(&obj, &empty_host).is_none());
        assert!(http_factory.create_connection(&obj, &valid_http).is_some());
        assert!(stream_factory.create_connection(&obj, &file_params).is_some());
    }

    #[test]
    fn stream_url_and_libvlc_read_and_range_lifecycle() {
        let mut obj = VlcObject::new("http-read-test");
        obj.http_user_agent = "MediaStrike/1.0".to_string();

        // 1. StreamUrlConnection ranged read and automatic reset at completion
        let mut stream_conn = StreamUrlConnection::new(obj.clone());
        assert!(stream_conn.prepare(&ConnectionParams::new("file:///chunk.bin")));
        stream_conn.stage_stream(StreamHandle::from_bytes(
            b"0123456789ABCDEF".to_vec(),
            "video/mp4",
        ));
        assert_eq!(
            stream_conn.request("/chunk.bin", BytesRange::new(4, 9)),
            RequestStatus::Success
        );
        assert_eq!(stream_conn.get_content_length(), 6);
        assert_eq!(stream_conn.get_content_type(), "video/mp4");

        let mut buf = [0u8; 4];
        assert_eq!(stream_conn.read(&mut buf).unwrap(), 4);
        assert_eq!(&buf, b"4567");
        assert_eq!(stream_conn.get_bytes_read(), 4);

        assert_eq!(stream_conn.read(&mut buf).unwrap(), 2);
        assert_eq!(&buf[..2], b"89");
        // After reaching content_length, StreamUrlConnection resets itself.
        assert_eq!(stream_conn.get_content_length(), 0);
        assert_eq!(stream_conn.get_bytes_read(), 0);

        // 2. LibVLCHttpConnection redirect + staged 206 read
        let mut http_conn = LibVLCHttpConnection::new(obj, AuthStorage::new());
        assert_eq!(http_conn.user_agent(), "MediaStrike/1.0");
        assert!(http_conn.prepare(&ConnectionParams::new("https://origin.example/a.m4s")));

        let mut headers = HashMap::new();
        headers.insert("Content-Type".to_string(), "video/iso.segment".to_string());
        headers.insert("Content-Range".to_string(), "bytes 0-3/10".to_string());
        http_conn
            .source_mut()
            .stage_response(206, headers, b"abcd".to_vec());

        assert_eq!(
            http_conn.request("/a.m4s", BytesRange::new(0, 3)),
            RequestStatus::Success
        );
        assert_eq!(http_conn.get_content_length(), 4);
        assert_eq!(http_conn.get_content_type(), "video/iso.segment");

        let mut out = [0u8; 8];
        assert_eq!(http_conn.read(&mut out).unwrap(), 4);
        assert_eq!(&out[..4], b"abcd");
        assert_eq!(http_conn.get_bytes_read(), 4);
    }

    #[test]
    fn libvlc_http_source_range_validation_and_redirects() {
        let mut src = LibVLCHttpSource::new(VlcObject::new("src-test"));
        let params = ConnectionParams::new("https://cdn.example.com/init.mp4");
        src.create(&params, BytesRange::new(100, 199)).unwrap();

        let headers = src.format_request_headers();
        assert!(headers.iter().any(|(k, v)| k == "Range" && v == "bytes=100-199"));
        assert!(src.validate_content_range(206, Some("bytes 100-199/1000")));
        assert!(!src.validate_content_range(206, None));
        assert!(!src.validate_content_range(206, Some("bytes 0-199/1000")));

        let mut redir_headers = HashMap::new();
        redir_headers.insert(
            "Location".to_string(),
            "https://edge.example.com/edge/init.mp4".to_string(),
        );
        src.stage_response(302, redir_headers, Vec::new());
        assert_eq!(src.connect(), RequestStatus::Redirection);
        assert_eq!(
            src.get_final_location().get_hostname(),
            "edge.example.com"
        );
    }
}
