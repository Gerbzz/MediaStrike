//! Pure-Rust port of `videolan/vlc` `modules/access/http/resource.h`
//! (HTTP resource common declarations, authentication challenges, redirects, and lifecycle).
//!
//! Upstream provenance: `videolan/vlc` — `modules/access/http/resource.h`
//! Copyright (C) 2015 Rémi Denis-Courmont
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`) / `GPL-2.0-or-later`, matching upstream VLC.

use std::any::Any;
use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Default TCP port for unencrypted `http://` resources.
pub const VLC_HTTP_DEFAULT_PORT: u32 = 80;

/// Default TCP port for TLS-encrypted `https://` resources.
pub const VLC_HTTPS_DEFAULT_PORT: u32 = 443;

/// Default chunk size (64 KiB) yielded by [`vlc_http_res_read`].
pub const VLC_HTTP_RES_DEFAULT_READ_CHUNK: usize = 65_536;

/// HTTP header message (`struct vlc_http_msg`) used for requests and responses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcHttpMsg {
    /// HTTP status code for responses (e.g. `200`, `302`, `401`), or `0` for requests.
    pub status: i32,
    /// HTTP request method (`"GET"`, `"HEAD"`, etc.) when representing a request.
    pub method: Option<String>,
    /// URI scheme (`"http"` or `"https"`) when representing a request.
    pub scheme: Option<String>,
    /// Request authority (`host` or `host:port`).
    pub authority: Option<String>,
    /// Request path and optional query string.
    pub path: Option<String>,
    /// Case-preserving HTTP header `(name, value)` pairs.
    pub headers: Vec<(String, String)>,
    /// Response body payload bytes.
    pub body: Vec<u8>,
    /// Current read cursor offset into `body`.
    read_offset: usize,
    /// Chunk size limit per [`vlc_http_res_read`] call.
    chunk_size: usize,
}

/// C-style type alias matching `struct vlc_http_msg`.
#[allow(non_camel_case_types)]
pub type vlc_http_msg = VlcHttpMsg;

impl VlcHttpMsg {
    /// Creates a new outgoing HTTP request message (`vlc_http_req_create`).
    pub fn new_request(
        method: impl Into<String>,
        scheme: impl Into<String>,
        authority: impl Into<String>,
        path: impl Into<String>,
    ) -> Self {
        Self {
            status: 0,
            method: Some(method.into()),
            scheme: Some(scheme.into()),
            authority: Some(authority.into()),
            path: Some(path.into()),
            headers: Vec::new(),
            body: Vec::new(),
            read_offset: 0,
            chunk_size: VLC_HTTP_RES_DEFAULT_READ_CHUNK,
        }
    }

    /// Creates a new incoming HTTP response message with `status` and `body`.
    pub fn new_response(status: i32, body: Vec<u8>) -> Self {
        Self {
            status,
            method: None,
            scheme: None,
            authority: None,
            path: None,
            headers: Vec::new(),
            body,
            read_offset: 0,
            chunk_size: VLC_HTTP_RES_DEFAULT_READ_CHUNK,
        }
    }

    /// Appends a header `(name, value)` pair.
    pub fn add_header(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.headers.push((name.into(), value.into()));
    }

    /// Builder-style helper to append a header `(name, value)` pair.
    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.add_header(name, value);
        self
    }

    /// Sets the chunk size (minimum 1 byte) returned by [`VlcHttpMsg::read_chunk`].
    pub fn set_chunk_size(&mut self, chunk_size: usize) {
        self.chunk_size = chunk_size.max(1);
    }

    /// Returns the first header value matching `name` (ASCII case-insensitive).
    pub fn get_header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Returns all header values matching `name` (ASCII case-insensitive).
    pub fn get_headers(&self, name: &str) -> Vec<&str> {
        self.headers
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
            .collect()
    }

    /// Returns the HTTP status code (`vlc_http_msg_get_status`).
    pub const fn get_status(&self) -> i32 {
        self.status
    }

    /// Reads the next payload chunk (`vlc_http_msg_read`), returning `None` at EOF.
    pub fn read_chunk(&mut self) -> Option<VlcFrame> {
        if self.read_offset >= self.body.len() {
            return None;
        }
        let end = self
            .read_offset
            .saturating_add(self.chunk_size.max(1))
            .min(self.body.len());
        let frame = VlcFrame::new(self.body[self.read_offset..end].to_vec());
        self.read_offset = end;
        Some(frame)
    }

    /// Adds an HTTP Basic `Authorization` header (`vlc_http_msg_add_creds_basic`).
    pub fn add_creds_basic(&mut self, proxy: bool, username: &str, password: &str) {
        let raw = format!("{username}:{password}");
        let encoded = base64_encode(raw.as_bytes());
        let header_name = if proxy {
            "Proxy-Authorization"
        } else {
            "Authorization"
        };
        self.add_header(header_name, format!("Basic {encoded}"));
    }
}

/// Transport/dispatcher trait implemented by an HTTP connection manager (`struct vlc_http_mgr`).
pub trait VlcHttpRequestDispatcher: Send + Sync {
    /// Sends `req` to `(secure, host, port)` and returns the final non-1xx response.
    fn send_request(
        &mut self,
        secure: bool,
        host: &str,
        port: u32,
        req: &VlcHttpMsg,
    ) -> VlcResult<VlcHttpMsg>;
}

/// HTTP connection manager (`struct vlc_http_mgr`) holding cookies and request dispatch state.
pub struct VlcHttpMgr {
    cookies: Vec<(String, String)>,
    dispatcher: Option<Box<dyn VlcHttpRequestDispatcher>>,
    queued_responses: VecDeque<VlcResult<VlcHttpMsg>>,
    sent_requests: Vec<VlcHttpMsg>,
}

/// C-style type alias matching `struct vlc_http_mgr`.
#[allow(non_camel_case_types)]
pub type vlc_http_mgr = VlcHttpMgr;

impl fmt::Debug for VlcHttpMgr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcHttpMgr")
            .field("cookies", &self.cookies.len())
            .field("has_dispatcher", &self.dispatcher.is_some())
            .field("queued_responses", &self.queued_responses.len())
            .field("sent_requests", &self.sent_requests.len())
            .finish()
    }
}

impl Default for VlcHttpMgr {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcHttpMgr {
    /// Creates a new HTTP connection manager.
    pub fn new() -> Self {
        Self {
            cookies: Vec::new(),
            dispatcher: None,
            queued_responses: VecDeque::new(),
            sent_requests: Vec::new(),
        }
    }

    /// Attaches a custom request dispatcher to this manager.
    pub fn with_dispatcher(mut self, dispatcher: Box<dyn VlcHttpRequestDispatcher>) -> Self {
        self.dispatcher = Some(dispatcher);
        self
    }

    /// Replaces the request dispatcher on this manager.
    pub fn set_dispatcher(&mut self, dispatcher: Box<dyn VlcHttpRequestDispatcher>) {
        self.dispatcher = Some(dispatcher);
    }

    /// Enqueues a deterministic response for subsequent requests when no custom dispatcher is set.
    pub fn push_response(&mut self, response: VlcResult<VlcHttpMsg>) {
        self.queued_responses.push_back(response);
    }

    /// Adds a cookie `(name, value)` to be included in outgoing `Cookie` headers.
    pub fn add_cookie(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.cookies.push((name.into(), value.into()));
    }

    /// Returns the slice of outgoing requests recorded by this manager.
    pub fn sent_requests(&self) -> &[VlcHttpMsg] {
        &self.sent_requests
    }

    /// Formats the `Cookie` header value if any cookies are stored.
    pub fn format_cookie_header(&self) -> Option<String> {
        if self.cookies.is_empty() {
            return None;
        }
        let joined: Vec<String> = self
            .cookies
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        Some(joined.join("; "))
    }

    /// Dispatches `req` through the attached dispatcher or queued responses (`vlc_http_mgr_request`).
    pub fn request(
        &mut self,
        secure: bool,
        host: &str,
        port: u32,
        req: &VlcHttpMsg,
    ) -> VlcResult<VlcHttpMsg> {
        self.sent_requests.push(req.clone());
        if let Some(dispatcher) = self.dispatcher.as_mut() {
            return dispatcher.send_request(secure, host, port, req);
        }
        self.queued_responses.pop_front().unwrap_or_else(|| {
            Err(VlcError::Unsupported(
                "no HTTP dispatcher or queued response in VlcHttpMgr".to_owned(),
            ))
        })
    }
}

/// Callback interface (`struct vlc_http_resource_cbs`) invoked to customize requests and validate responses.
pub trait VlcHttpResourceCbs: Send + Sync {
    /// Formats or augments the outgoing HTTP request before dispatch (`request_format`).
    fn request_format(
        &self,
        res: &VlcHttpResource,
        req: &mut VlcHttpMsg,
        opaque: Option<&mut dyn Any>,
    ) -> VlcResult<()>;

    /// Validates the incoming final HTTP response (`response_validate`).
    fn response_validate(
        &self,
        res: &VlcHttpResource,
        resp: &VlcHttpMsg,
        opaque: Option<&mut dyn Any>,
    ) -> VlcResult<()>;
}

/// C-style type alias matching `struct vlc_http_resource_cbs`.
#[allow(non_camel_case_types)]
pub type vlc_http_resource_cbs = dyn VlcHttpResourceCbs;

/// Default no-op callback implementation accepting all requests and responses.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct DefaultHttpResourceCbs;

impl VlcHttpResourceCbs for DefaultHttpResourceCbs {
    fn request_format(
        &self,
        _res: &VlcHttpResource,
        _req: &mut VlcHttpMsg,
        _opaque: Option<&mut dyn Any>,
    ) -> VlcResult<()> {
        Ok(())
    }

    fn response_validate(
        &self,
        _res: &VlcHttpResource,
        _resp: &VlcHttpMsg,
        _opaque: Option<&mut dyn Any>,
    ) -> VlcResult<()> {
        Ok(())
    }
}

/// Function-pointer callback adapter mirroring C `struct vlc_http_resource_cbs`.
pub struct VlcHttpResourceFnCbs {
    /// Formats outgoing requests. Return `Ok(())` on success or `Err(_)` to abort.
    pub request_format: fn(&VlcHttpResource, &mut VlcHttpMsg, Option<&mut dyn Any>) -> VlcResult<()>,
    /// Validates incoming responses. Return `Ok(())` on success or `Err(_)` to reject.
    pub response_validate: fn(&VlcHttpResource, &VlcHttpMsg, Option<&mut dyn Any>) -> VlcResult<()>,
}

impl fmt::Debug for VlcHttpResourceFnCbs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcHttpResourceFnCbs").finish_non_exhaustive()
    }
}

impl VlcHttpResourceCbs for VlcHttpResourceFnCbs {
    fn request_format(
        &self,
        res: &VlcHttpResource,
        req: &mut VlcHttpMsg,
        opaque: Option<&mut dyn Any>,
    ) -> VlcResult<()> {
        (self.request_format)(res, req, opaque)
    }

    fn response_validate(
        &self,
        res: &VlcHttpResource,
        resp: &VlcHttpMsg,
        opaque: Option<&mut dyn Any>,
    ) -> VlcResult<()> {
        (self.response_validate)(res, resp, opaque)
    }
}

/// Remote HTTP resource identified by a URL (`struct vlc_http_resource`).
#[derive(Clone)]
pub struct VlcHttpResource {
    /// Resource formatting and validation callbacks (`cbs`).
    pub cbs: Arc<dyn VlcHttpResourceCbs>,
    /// Cached final HTTP response once opened (`response`).
    pub response: Option<VlcHttpMsg>,
    /// Shared HTTP connection manager (`manager`).
    pub manager: Option<Arc<Mutex<VlcHttpMgr>>>,
    /// `true` for `https://`, `false` for `http://` (`secure`).
    pub secure: bool,
    /// Whether content negotiation (`Accept-Language`) is enabled (`negotiate`).
    pub negotiate: bool,
    /// Sticky failure marker set when opening the resource failed (`failure`).
    pub failure: bool,
    /// Target hostname without IPv6 brackets (`host`).
    pub host: String,
    /// Explicit TCP port (`0` if omitted in URI, matching `vlc_url_t.i_port`) (`port`).
    pub port: u32,
    /// HTTP authority string (`host` or `host:port`, bracketed for IPv6) (`authority`).
    pub authority: String,
    /// Request path and optional query string (`path`).
    pub path: String,
    /// Optional Basic-auth username (`username`).
    pub username: Option<String>,
    /// Optional Basic-auth password (`password`).
    pub password: Option<String>,
    /// Optional `User-Agent` string (`agent`).
    pub agent: Option<String>,
    /// Optional `Referer` URL (`referrer`).
    pub referrer: Option<String>,
    /// Optional OAuth/Bearer token (`bearer`).
    pub bearer: Option<String>,
}

/// C-style type alias matching `struct vlc_http_resource`.
#[allow(non_camel_case_types)]
pub type vlc_http_resource = VlcHttpResource;

impl fmt::Debug for VlcHttpResource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcHttpResource")
            .field("secure", &self.secure)
            .field("negotiate", &self.negotiate)
            .field("failure", &self.failure)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("authority", &self.authority)
            .field("path", &self.path)
            .field("has_username", &self.username.is_some())
            .field("has_bearer", &self.bearer.is_some())
            .field("agent", &self.agent)
            .field("referrer", &self.referrer)
            .field("has_response", &self.response.is_some())
            .finish()
    }
}

/// Initializes an HTTP resource (`vlc_http_res_init`).
///
/// Parses `uri` (supporting `http://` and `https://`), extracts host, port,
/// authority, path/query, and optional userinfo credentials, and binds `cbs`,
/// `mgr`, optional `ua` (`User-Agent`), and optional `ref_url` (`Referer`).
pub fn vlc_http_res_init(
    cbs: Arc<dyn VlcHttpResourceCbs>,
    mgr: Option<Arc<Mutex<VlcHttpMgr>>>,
    uri: &str,
    ua: Option<&str>,
    ref_url: Option<&str>,
) -> VlcResult<VlcHttpResource> {
    let parsed = parse_http_uri(uri)?;
    let authority = format_http_authority(&parsed.host, parsed.port);

    Ok(VlcHttpResource {
        cbs,
        response: None,
        manager: mgr,
        secure: parsed.secure,
        negotiate: true,
        failure: false,
        host: parsed.host,
        port: parsed.port,
        authority,
        path: parsed.path,
        username: parsed.username,
        password: parsed.password,
        agent: ua.map(ToOwned::to_owned),
        referrer: ref_url.map(ToOwned::to_owned),
        bearer: None,
    })
}

/// Destroys an HTTP resource (`vlc_http_res_destroy`).
///
/// Releases all underlying buffers and cached response state held by `res`.
pub fn vlc_http_res_destroy(mut res: VlcHttpResource) {
    res.response = None;
    res.manager = None;
    res.bearer = None;
    res.password = None;
    res.username = None;
    res.agent = None;
    res.referrer = None;
    drop(res);
}

fn build_request(res: &VlcHttpResource, opaque: Option<&mut dyn Any>) -> VlcResult<VlcHttpMsg> {
    let scheme = if res.secure { "https" } else { "http" };
    let mut req = VlcHttpMsg::new_request("GET", scheme, &res.authority, &res.path);

    req.add_header("Accept", "*/*");
    if res.negotiate {
        req.add_header("Accept-Language", "en_US");
    }

    if let (Some(user), Some(pass)) = (res.username.as_deref(), res.password.as_deref()) {
        req.add_creds_basic(false, user, pass);
    } else if let Some(token) = res.bearer.as_deref() {
        req.add_header("Authorization", format!("Bearer {token}"));
    }

    if let Some(ua) = res.agent.as_deref() {
        req.add_header("User-Agent", ua);
    }

    if let Some(referrer) = res.referrer.as_deref() {
        req.add_header("Referer", referrer);
    }

    if let Some(mgr) = res.manager.as_ref() {
        let guard = mgr
            .lock()
            .map_err(|_| VlcError::Generic("HTTP manager lock poisoned".to_owned()))?;
        if let Some(cookie_hdr) = guard.format_cookie_header() {
            req.add_header("Cookie", cookie_hdr);
        }
    }

    let cbs = Arc::clone(&res.cbs);
    cbs.request_format(res, &mut req, opaque)?;
    Ok(req)
}

/// Opens an HTTP resource and returns its validated final response (`vlc_http_res_open`).
///
/// Automatically retries once without `Accept-Language` content negotiation if
/// the server responds with `406 Not Acceptable` while `res.negotiate` is `true`.
pub fn vlc_http_res_open(
    res: &mut VlcHttpResource,
    mut opaque: Option<&mut dyn Any>,
) -> VlcResult<VlcHttpMsg> {
    loop {
        let req = build_request(res, opaque.as_deref_mut())?;
        let mgr = res.manager.as_ref().ok_or_else(|| {
            VlcError::NoObj
        })?;

        let resp = {
            let mut guard = mgr
                .lock()
                .map_err(|_| VlcError::Generic("HTTP manager lock poisoned".to_owned()))?;
            guard.request(res.secure, &res.host, res.port, &req)?
        };

        let status = resp.get_status();
        if !(200..599).contains(&status) {
            return Err(VlcError::Io(format!(
                "unexpected HTTP status code {status}"
            )));
        }

        if status == 406 && res.negotiate {
            res.negotiate = false;
            continue;
        }

        let cbs = Arc::clone(&res.cbs);
        cbs.response_validate(res, &resp, opaque)?;
        return Ok(resp);
    }
}

/// Returns the HTTP status code for `res`, opening the resource lazily if needed (`vlc_http_res_get_status`).
///
/// Returns `-1` if opening fails or a prior failure was latched.
pub fn vlc_http_res_get_status(res: &mut VlcHttpResource) -> i32 {
    if res.response.is_none() {
        if res.failure {
            return -1;
        }
        match vlc_http_res_open(res, None) {
            Ok(resp) => res.response = Some(resp),
            Err(_) => {
                res.failure = true;
                return -1;
            }
        }
    }
    res.response
        .as_ref()
        .map_or(-1, VlcHttpMsg::get_status)
}

/// Gets redirection URL if the resource response indicates a redirect (`vlc_http_res_get_redirect`).
///
/// Handles MMS (`Pragma: features` -> `mmsh://`), ICY (`Icy-Name` / `Icy-Genre` -> `icyx://`),
/// and `201` / `3xx` `Location` headers (excluding `304`, `305`, `306`), resolving
/// relative targets against the resource URL and stripping any `#fragment`.
pub fn vlc_http_res_get_redirect(res: &mut VlcHttpResource) -> Option<String> {
    let status = vlc_http_res_get_status(res);
    if status < 0 {
        return None;
    }

    let resp = res.response.as_ref()?;

    if (status / 100) == 2 && !res.secure {
        if let Some(pragma) = resp.get_header("Pragma")
            && pragma.eq_ignore_ascii_case("features")
        {
            return Some(format!("mmsh://{}{}", res.authority, res.path));
        }

        if resp.get_header("Icy-Name").is_some() || resp.get_header("Icy-Genre").is_some() {
            return Some(format!("icyx://{}{}", res.authority, res.path));
        }
    }

    if status != 201 && (status / 100) != 3 {
        return None;
    }
    if matches!(status, 304 | 305 | 306) {
        return None;
    }

    let location = resp.get_header("Location")?.trim();
    if location.is_empty() {
        return None;
    }

    let scheme = if res.secure { "https" } else { "http" };
    let base = format!("{scheme}://{}{}", res.authority, res.path);
    let mut resolved = resolve_uri_reference(&base, location)?;
    if let Some(hash_idx) = resolved.find('#') {
        resolved.truncate(hash_idx);
    }
    Some(resolved)
}

/// Gets the MIME `Content-Type` string when status is `2xx` (`vlc_http_res_get_type`).
pub fn vlc_http_res_get_type(res: &mut VlcHttpResource) -> Option<String> {
    let status = vlc_http_res_get_status(res);
    if !(200..300).contains(&status) {
        return None;
    }
    res.response
        .as_ref()
        .and_then(|resp| resp.get_header("Content-Type"))
        .map(ToOwned::to_owned)
}

/// Reads the next data block from an HTTP resource when status is `2xx` (`vlc_http_res_read`).
pub fn vlc_http_res_read(res: &mut VlcHttpResource) -> Option<VlcFrame> {
    let status = vlc_http_res_get_status(res);
    if !(200..300).contains(&status) {
        return None;
    }
    res.response.as_mut().and_then(VlcHttpMsg::read_chunk)
}

/// Sets or clears Basic authentication credentials (`vlc_http_res_set_login`).
///
/// Clears any existing Bearer token and discards a cached `401` response so the
/// next access retries with the updated credentials.
pub fn vlc_http_res_set_login(
    res: &mut VlcHttpResource,
    username: Option<&str>,
    password: Option<&str>,
) -> VlcResult<()> {
    let (user, pass) = match username {
        Some(u) => (Some(u.to_owned()), Some(password.unwrap_or("").to_owned())),
        None => (None, None),
    };

    res.username = user;
    res.password = pass;
    res.bearer = None;

    if res
        .response
        .as_ref()
        .is_some_and(|resp| resp.get_status() == 401)
    {
        res.response = None;
        res.failure = false;
    }

    Ok(())
}

/// Returns the Basic authentication realm from a `401` `WWW-Authenticate` header (`vlc_http_res_get_basic_realm`).
pub fn vlc_http_res_get_basic_realm(res: &mut VlcHttpResource) -> Option<String> {
    if vlc_http_res_get_status(res) != 401 {
        return None;
    }
    let resp = res.response.as_ref()?;
    for hdr in resp.get_headers("WWW-Authenticate") {
        for challenge in parse_auth_challenges(hdr) {
            if challenge.scheme.eq_ignore_ascii_case("Basic")
                && let Some(realm) = challenge.get_param("realm")
            {
                return Some(realm.to_owned());
            }
        }
    }
    None
}

/// Returns `true` if a `401` response contains a `Bearer` challenge at `index` (`vlc_http_res_has_bearer_challenge`).
pub fn vlc_http_res_has_bearer_challenge(res: &mut VlcHttpResource, index: u32) -> bool {
    if vlc_http_res_get_status(res) != 401 {
        return false;
    }
    let Some(resp) = res.response.as_ref() else {
        return false;
    };
    collect_bearer_challenges(resp)
        .get(index as usize)
        .is_some()
}

/// Returns parameter `param` from the `index`-th `Bearer` challenge in a `401` response (`vlc_http_res_get_bearer_param`).
pub fn vlc_http_res_get_bearer_param(
    res: &mut VlcHttpResource,
    index: u32,
    param: &str,
) -> Option<String> {
    if vlc_http_res_get_status(res) != 401 {
        return None;
    }
    let resp = res.response.as_ref()?;
    let challenges = collect_bearer_challenges(resp);
    let challenge = challenges.get(index as usize)?;
    challenge.get_param(param).map(ToOwned::to_owned)
}

/// Sets an OAuth2/Bearer token for subsequent requests (`vlc_http_res_set_bearer`).
pub fn vlc_http_res_set_bearer(res: &mut VlcHttpResource, token: &str) -> VlcResult<()> {
    vlc_http_res_set_login(res, None, None)?;
    res.bearer = Some(token.to_owned());
    Ok(())
}

// ---------------------------------------------------------------------------
// Internal URI, Authority, Base64, and RFC 7235 WWW-Authenticate helpers
// ---------------------------------------------------------------------------

struct ParsedHttpUri {
    secure: bool,
    host: String,
    port: u32,
    path: String,
    username: Option<String>,
    password: Option<String>,
}

fn parse_http_uri(uri: &str) -> VlcResult<ParsedHttpUri> {
    let trimmed = uri.trim();
    if trimmed.is_empty() {
        return Err(VlcError::InvalidArg("HTTP URI must not be empty".to_owned()));
    }

    let scheme_end = trimmed.find("://").ok_or_else(|| {
        VlcError::InvalidArg(format!("URI missing scheme separator '://': {uri}"))
    })?;
    let scheme = &trimmed[..scheme_end];
    let secure = if scheme.eq_ignore_ascii_case("https") {
        true
    } else if scheme.eq_ignore_ascii_case("http") {
        false
    } else {
        return Err(VlcError::Unsupported(format!(
            "unsupported HTTP URI scheme: {scheme}"
        )));
    };

    let after_scheme = &trimmed[scheme_end + 3..];
    let (authority_raw, path_raw) = match after_scheme.find(['/', '?', '#']) {
        Some(idx) => (&after_scheme[..idx], &after_scheme[idx..]),
        None => (after_scheme, ""),
    };

    if authority_raw.is_empty() {
        return Err(VlcError::InvalidArg(format!("URI missing host: {uri}")));
    }

    let (username, password, hostport) = match authority_raw.rsplit_once('@') {
        Some((userinfo, hp)) => {
            let (u, p) = match userinfo.split_once(':') {
                Some((user, pass)) => (Some(user.to_owned()), Some(pass.to_owned())),
                None => (Some(userinfo.to_owned()), None),
            };
            (u, p, hp)
        }
        None => (None, None, authority_raw),
    };

    let (host, port) = parse_host_and_port(hostport, uri)?;

    // Strip any fragment (#...) and normalize path/query matching resource.c.
    let without_fragment = match path_raw.find('#') {
        Some(idx) => &path_raw[..idx],
        None => path_raw,
    };
    let path = if without_fragment.is_empty() {
        "/".to_owned()
    } else if without_fragment.starts_with('?') {
        format!("/{without_fragment}")
    } else {
        without_fragment.to_owned()
    };

    Ok(ParsedHttpUri {
        secure,
        host,
        port,
        path,
        username,
        password,
    })
}

fn parse_host_and_port(hostport: &str, full_uri: &str) -> VlcResult<(String, u32)> {
    if let Some(after_bracket) = hostport.strip_prefix('[') {
        let close_idx = after_bracket.find(']').ok_or_else(|| {
            VlcError::InvalidArg(format!("unclosed IPv6 host bracket in URI: {full_uri}"))
        })?;
        let ipv6 = &after_bracket[..close_idx];
        if ipv6.is_empty() {
            return Err(VlcError::InvalidArg(format!(
                "empty IPv6 host in URI: {full_uri}"
            )));
        }
        let tail = &after_bracket[close_idx + 1..];
        let port = if tail.is_empty() {
            0
        } else if let Some(port_str) = tail.strip_prefix(':') {
            parse_port_number(port_str)?
        } else {
            return Err(VlcError::InvalidArg(format!(
                "invalid authority suffix in URI: {tail}"
            )));
        };
        Ok((ipv6.to_owned(), port))
    } else if let Some((h, port_str)) = hostport.rsplit_once(':') {
        if h.is_empty() {
            return Err(VlcError::InvalidArg(format!("empty host in URI: {full_uri}")));
        }
        let port = if port_str.is_empty() {
            0
        } else {
            parse_port_number(port_str)?
        };
        Ok((h.to_owned(), port))
    } else {
        if hostport.is_empty() {
            return Err(VlcError::InvalidArg(format!("empty host in URI: {full_uri}")));
        }
        Ok((hostport.to_owned(), 0))
    }
}

fn parse_port_number(port_str: &str) -> VlcResult<u32> {
    let port: u32 = port_str
        .parse()
        .map_err(|_| VlcError::InvalidArg(format!("invalid TCP port: {port_str}")))?;
    if port == 0 || port > u16::MAX as u32 {
        return Err(VlcError::InvalidArg(format!(
            "TCP port out of range (1..=65535): {port}"
        )));
    }
    Ok(port)
}

fn format_http_authority(host: &str, port: u32) -> String {
    let is_ipv6 = host.contains(':') && !host.starts_with('[');
    match (is_ipv6, port) {
        (true, 0) => format!("[{host}]"),
        (true, p) => format!("[{host}]:{p}"),
        (false, 0) => host.to_owned(),
        (false, p) => format!("{host}:{p}"),
    }
}

fn resolve_uri_reference(base: &str, reference: &str) -> Option<String> {
    if reference.starts_with("http://")
        || reference.starts_with("https://")
        || reference.contains("://")
    {
        return Some(reference.to_owned());
    }

    let scheme_end = base.find("://")?;
    let base_scheme = &base[..scheme_end];
    let rest = &base[scheme_end + 3..];
    let (base_auth, base_path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };

    if let Some(net_path) = reference.strip_prefix("//") {
        return Some(format!("{base_scheme}://{net_path}"));
    }

    if reference.starts_with('/') {
        return Some(format!("{base_scheme}://{base_auth}{reference}"));
    }

    if reference.starts_with('?') {
        let base_no_query = base_path.split('?').next().unwrap_or(base_path);
        return Some(format!("{base_scheme}://{base_auth}{base_no_query}{reference}"));
    }

    if reference.starts_with('#') {
        return Some(base.to_owned());
    }

    let base_no_query = base_path.split('?').next().unwrap_or(base_path);
    let dir_end = base_no_query.rfind('/').map_or(0, |idx| idx + 1);
    let combined = format!("{}{}", &base_no_query[..dir_end], reference);
    let normalized = remove_dot_segments(&combined);
    Some(format!("{base_scheme}://{base_auth}{normalized}"))
}

fn remove_dot_segments(path: &str) -> String {
    let (path_only, query) = match path.find('?') {
        Some(idx) => (&path[..idx], Some(&path[idx..])),
        None => (path, None),
    };

    let trailing_slash = path_only.ends_with('/');
    let mut stack: Vec<&str> = Vec::new();
    for seg in path_only.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            s => stack.push(s),
        }
    }

    let mut out = String::from("/");
    out.push_str(&stack.join("/"));
    if trailing_slash && !stack.is_empty() {
        out.push('/');
    }
    if let Some(q) = query {
        out.push_str(q);
    }
    out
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

#[derive(Debug, Clone, Eq, PartialEq)]
struct AuthChallenge {
    scheme: String,
    params: Vec<(String, String)>,
}

impl AuthChallenge {
    fn get_param(&self, name: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

fn collect_bearer_challenges(resp: &VlcHttpMsg) -> Vec<AuthChallenge> {
    let mut out = Vec::new();
    for hdr in resp.get_headers("WWW-Authenticate") {
        for ch in parse_auth_challenges(hdr) {
            if ch.scheme.eq_ignore_ascii_case("Bearer") {
                out.push(ch);
            }
        }
    }
    out
}

fn parse_auth_challenges(header: &str) -> Vec<AuthChallenge> {
    let mut challenges = Vec::new();
    let bytes = header.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        while i < bytes.len() && (bytes[i] == b',' || bytes[i].is_ascii_whitespace()) {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }

        let scheme_start = i;
        while i < bytes.len() && is_token_char(bytes[i]) {
            i += 1;
        }
        if i == scheme_start {
            break;
        }
        let scheme = header[scheme_start..i].to_owned();
        let mut params = Vec::new();

        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }

        // Parse comma-separated `key=val` pairs belonging to this challenge.
        loop {
            while i < bytes.len() && (bytes[i] == b',' || bytes[i].is_ascii_whitespace()) {
                i += 1;
            }
            if i >= bytes.len() {
                break;
            }

            let probe_start = i;
            while i < bytes.len() && is_token_char(bytes[i]) {
                i += 1;
            }
            let after_token = skip_ws(bytes, i);
            if after_token >= bytes.len() || bytes[after_token] != b'=' {
                // Next challenge scheme reached without `=`; rewind and start new challenge.
                i = probe_start;
                break;
            }

            let key = header[probe_start..i].to_owned();
            i = skip_ws(bytes, after_token + 1);

            let val = if i < bytes.len() && bytes[i] == b'"' {
                i += 1;
                let mut unescaped = String::new();
                while i < bytes.len() && bytes[i] != b'"' {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        i += 1;
                    }
                    unescaped.push(bytes[i] as char);
                    i += 1;
                }
                if i < bytes.len() && bytes[i] == b'"' {
                    i += 1;
                }
                unescaped
            } else {
                let val_start = i;
                while i < bytes.len() && bytes[i] != b',' && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                header[val_start..i].to_owned()
            };

            params.push((key, val));
            i = skip_ws(bytes, i);
            if i < bytes.len() && bytes[i] == b',' {
                i += 1;
            } else {
                break;
            }
        }

        challenges.push(AuthChallenge { scheme, params });
    }

    challenges
}

fn skip_ws(bytes: &[u8], mut idx: usize) -> usize {
    while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
        idx += 1;
    }
    idx
}

fn is_token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'!' | b'#' | b'$' | b'%' | b'&' | b'\'' | b'*' | b'+' | b'-' | b'.' | b'^' | b'_'
                | b'`' | b'|' | b'~'
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_parses_http_and_https_uris() {
        let mgr = Arc::new(Mutex::new(VlcHttpMgr::new()));
        let res = vlc_http_res_init(
            Arc::new(DefaultHttpResourceCbs),
            Some(Arc::clone(&mgr)),
            "https://alice:secret@[::1]:8443/live/stream.m3u8?token=abc#frag",
            Some("VLC/4.0"),
            Some("https://example.org/"),
        )
        .expect("valid HTTPS URI should initialize");

        assert!(res.secure);
        assert!(res.negotiate);
        assert!(!res.failure);
        assert_eq!(res.host, "::1");
        assert_eq!(res.port, 8443);
        assert_eq!(res.authority, "[::1]:8443");
        assert_eq!(res.path, "/live/stream.m3u8?token=abc");
        assert_eq!(res.username.as_deref(), Some("alice"));
        assert_eq!(res.password.as_deref(), Some("secret"));
        assert_eq!(res.agent.as_deref(), Some("VLC/4.0"));
        assert_eq!(res.referrer.as_deref(), Some("https://example.org/"));

        assert!(
            vlc_http_res_init(
                Arc::new(DefaultHttpResourceCbs),
                None,
                "ftp://example.com/file",
                None,
                None
            )
            .is_err()
        );
    }

    #[test]
    fn open_retries_without_negotiate_on_406_and_reads_chunks() {
        let mgr = Arc::new(Mutex::new(VlcHttpMgr::new()));
        {
            let mut guard = mgr.lock().unwrap();
            guard.add_cookie("session", "xyz");
            guard.push_response(Ok(VlcHttpMsg::new_response(406, Vec::new())));

            let mut ok_resp = VlcHttpMsg::new_response(200, b"abcdef".to_vec())
                .with_header("Content-Type", "video/mp2t");
            ok_resp.set_chunk_size(4);
            guard.push_response(Ok(ok_resp));
        }

        let mut res = vlc_http_res_init(
            Arc::new(DefaultHttpResourceCbs),
            Some(Arc::clone(&mgr)),
            "http://media.example.com/video.ts",
            Some("TestAgent/1.0"),
            None,
        )
        .unwrap();

        assert_eq!(vlc_http_res_get_status(&mut res), 200);
        assert!(!res.negotiate);
        assert_eq!(vlc_http_res_get_type(&mut res).as_deref(), Some("video/mp2t"));

        let f1 = vlc_http_res_read(&mut res).unwrap();
        assert_eq!(f1.data, b"abcd");
        let f2 = vlc_http_res_read(&mut res).unwrap();
        assert_eq!(f2.data, b"ef");
        assert!(vlc_http_res_read(&mut res).is_none());

        let sent = mgr.lock().unwrap().sent_requests().to_vec();
        assert_eq!(sent.len(), 2);
        assert!(sent[0].get_header("Accept-Language").is_some());
        assert!(sent[1].get_header("Accept-Language").is_none());
        assert_eq!(sent[1].get_header("Cookie"), Some("session=xyz"));
        vlc_http_res_destroy(res);
    }

    #[test]
    fn redirect_handles_relative_location_mms_and_icy() {
        let mgr = Arc::new(Mutex::new(VlcHttpMgr::new()));
        mgr.lock().unwrap().push_response(Ok(
            VlcHttpMsg::new_response(302, Vec::new()).with_header("Location", "../next/play.mp4#t=5")
        ));

        let mut res = vlc_http_res_init(
            Arc::new(DefaultHttpResourceCbs),
            Some(Arc::clone(&mgr)),
            "https://cdn.example.com/a/b/old.mp4",
            None,
            None,
        )
        .unwrap();
        assert_eq!(
            vlc_http_res_get_redirect(&mut res).as_deref(),
            Some("https://cdn.example.com/a/next/play.mp4")
        );

        mgr.lock().unwrap().push_response(Ok(
            VlcHttpMsg::new_response(200, Vec::new()).with_header("Pragma", "features")
        ));
        let mut mms = vlc_http_res_init(
            Arc::new(DefaultHttpResourceCbs),
            Some(Arc::clone(&mgr)),
            "http://stream.example.com:1755/live",
            None,
            None,
        )
        .unwrap();
        assert_eq!(
            vlc_http_res_get_redirect(&mut mms).as_deref(),
            Some("mmsh://stream.example.com:1755/live")
        );

        mgr.lock().unwrap().push_response(Ok(
            VlcHttpMsg::new_response(200, Vec::new()).with_header("Icy-Name", "Radio")
        ));
        let mut icy = vlc_http_res_init(
            Arc::new(DefaultHttpResourceCbs),
            Some(Arc::clone(&mgr)),
            "http://radio.example.com:8000/",
            None,
            None,
        )
        .unwrap();
        assert_eq!(
            vlc_http_res_get_redirect(&mut icy).as_deref(),
            Some("icyx://radio.example.com:8000/")
        );
    }

    #[test]
    fn auth_basic_realm_and_bearer_challenges() {
        let mgr = Arc::new(Mutex::new(VlcHttpMgr::new()));
        {
            let mut guard = mgr.lock().unwrap();
            guard.push_response(Ok(VlcHttpMsg::new_response(401, Vec::new()).with_header(
                "WWW-Authenticate",
                r#"Basic realm="Media Vault", Bearer realm="auth.example.com", scope="read:media""#,
            )));
            guard.push_response(Ok(VlcHttpMsg::new_response(200, b"ok".to_vec())));
        }

        let mut res = vlc_http_res_init(
            Arc::new(DefaultHttpResourceCbs),
            Some(Arc::clone(&mgr)),
            "https://vault.example.com/item",
            None,
            None,
        )
        .unwrap();

        assert_eq!(vlc_http_res_get_status(&mut res), 401);
        assert_eq!(
            vlc_http_res_get_basic_realm(&mut res).as_deref(),
            Some("Media Vault")
        );
        assert!(vlc_http_res_has_bearer_challenge(&mut res, 0));
        assert!(!vlc_http_res_has_bearer_challenge(&mut res, 1));
        assert_eq!(
            vlc_http_res_get_bearer_param(&mut res, 0, "scope").as_deref(),
            Some("read:media")
        );

        vlc_http_res_set_bearer(&mut res, "tok123").unwrap();
        assert_eq!(vlc_http_res_get_status(&mut res), 200);
        let reqs = mgr.lock().unwrap();
        assert_eq!(
            reqs.sent_requests()[1].get_header("Authorization"),
            Some("Bearer tok123")
        );
    }
}
