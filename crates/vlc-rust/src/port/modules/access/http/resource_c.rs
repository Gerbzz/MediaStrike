//! Pure-Rust port of `videolan/vlc` `modules/access/http/resource.c`.
//!
//! Upstream source: `modules/access/http/resource.c` (and accompanying declarations
//! in `modules/access/http/resource.h`).
//! Original copyright (C) 2015 Rémi Denis-Courmont.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), matching upstream `videolan/vlc` provenance.

use std::collections::VecDeque;

use crate::prelude::*;

/// Minimal HTTP cookie entry stored in [`HttpCookieJar`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpCookie {
    pub domain: String,
    pub path: String,
    pub name: String,
    pub value: String,
    pub secure: bool,
}

/// Self-contained HTTP cookie jar mirroring `vlc_http_cookie_jar_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HttpCookieJar {
    cookies: Vec<HttpCookie>,
}

impl HttpCookieJar {
    /// Creates an empty cookie jar.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or replaces a cookie by `(domain, path, name)`.
    pub fn insert(&mut self, cookie: HttpCookie) {
        if let Some(existing) = self.cookies.iter_mut().find(|c| {
            c.domain.eq_ignore_ascii_case(&cookie.domain)
                && c.path == cookie.path
                && c.name == cookie.name
        }) {
            *existing = cookie;
        } else {
            self.cookies.push(cookie);
        }
    }

    /// Returns all stored cookies.
    pub fn cookies(&self) -> &[HttpCookie] {
        &self.cookies
    }

    /// Parses `Set-Cookie` headers from a response and stores them for `(host, path)`.
    pub fn store_from_headers<'a>(
        &mut self,
        set_cookie_values: impl Iterator<Item = &'a str>,
        host: &str,
        request_path: &str,
    ) {
        let default_path = default_cookie_path(request_path);
        for raw in set_cookie_values {
            let mut parts = raw.split(';');
            let Some(nv) = parts.next() else {
                continue;
            };
            let Some((name, value)) = nv.split_once('=') else {
                continue;
            };
            let name = name.trim();
            if name.is_empty() {
                continue;
            }
            let value = value.trim();

            let mut domain = host.to_ascii_lowercase();
            let mut path = default_path.clone();
            let mut secure = false;

            for attr in parts {
                let attr = attr.trim();
                if attr.eq_ignore_ascii_case("secure") {
                    secure = true;
                } else if let Some((k, v)) = attr.split_once('=') {
                    let k = k.trim();
                    let v = v.trim();
                    if k.eq_ignore_ascii_case("domain") && !v.is_empty() {
                        domain = v.trim_start_matches('.').to_ascii_lowercase();
                    } else if k.eq_ignore_ascii_case("path") && v.starts_with('/') {
                        path = v.to_string();
                    }
                }
            }

            self.insert(HttpCookie {
                domain,
                path,
                name: name.to_string(),
                value: value.to_string(),
                secure,
            });
        }
    }

    /// Formats a `Cookie` header value matching `(secure, host, path)`.
    pub fn format_cookie_header(&self, secure: bool, host: &str, path: &str) -> Option<String> {
        let host_lower = host.to_ascii_lowercase();
        let mut pairs = Vec::new();
        for c in &self.cookies {
            if c.secure && !secure {
                continue;
            }
            if !domain_matches(&host_lower, &c.domain) {
                continue;
            }
            if !path_matches(path, &c.path) {
                continue;
            }
            pairs.push(format!("{}={}", c.name, c.value));
        }
        if pairs.is_empty() {
            None
        } else {
            Some(pairs.join("; "))
        }
    }
}

fn default_cookie_path(request_path: &str) -> String {
    let path_only = request_path.split('?').next().unwrap_or("/");
    if !path_only.starts_with('/') {
        return "/".to_string();
    }
    match path_only.rfind('/') {
        Some(0) | None => "/".to_string(),
        Some(idx) => path_only[..idx].to_string(),
    }
}

fn domain_matches(host: &str, domain: &str) -> bool {
    if host == domain {
        return true;
    }
    host.ends_with(domain)
        && host.len() > domain.len()
        && host.as_bytes()[host.len() - domain.len() - 1] == b'.'
}

fn path_matches(request_path: &str, cookie_path: &str) -> bool {
    let req_only = request_path.split('?').next().unwrap_or("/");
    if req_only == cookie_path {
        return true;
    }
    if !req_only.starts_with(cookie_path) {
        return false;
    }
    cookie_path.ends_with('/') || req_only.as_bytes().get(cookie_path.len()) == Some(&b'/')
}

/// Parsed HTTP `WWW-Authenticate` challenge (`scheme` + key/value parameters).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpAuthChallenge {
    pub scheme: String,
    pub params: Vec<(String, String)>,
}

/// Self-contained HTTP request/response message mirroring `struct vlc_http_msg`.
#[derive(Debug, Clone, PartialEq)]
pub struct HttpMessage {
    pub method: Option<String>,
    pub scheme: Option<String>,
    pub authority: Option<String>,
    pub path: Option<String>,
    pub status: i32,
    pub headers: Vec<(String, String)>,
    pub body_chunks: VecDeque<VlcFrame>,
    pub final_message: Option<Box<HttpMessage>>,
}

impl HttpMessage {
    /// Creates an outbound HTTP request (`vlc_http_req_create`).
    pub fn new_request(
        method: impl Into<String>,
        scheme: impl Into<String>,
        authority: impl Into<String>,
        path: impl Into<String>,
    ) -> Self {
        Self {
            method: Some(method.into()),
            scheme: Some(scheme.into()),
            authority: Some(authority.into()),
            path: Some(path.into()),
            status: 0,
            headers: Vec::new(),
            body_chunks: VecDeque::new(),
            final_message: None,
        }
    }

    /// Creates an HTTP response with the given status code.
    pub fn new_response(status: i32) -> Self {
        Self {
            method: None,
            scheme: None,
            authority: None,
            path: None,
            status,
            headers: Vec::new(),
            body_chunks: VecDeque::new(),
            final_message: None,
        }
    }

    /// Appends a header (`vlc_http_msg_add_header`).
    pub fn add_header(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.headers.push((name.into(), value.into()));
    }

    /// Returns the first header value matching `name` ASCII case-insensitively
    /// (`vlc_http_msg_get_header`).
    pub fn get_header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Returns all header values matching `name` ASCII case-insensitively.
    pub fn get_headers<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> {
        self.headers
            .iter()
            .filter(move |(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Adds Basic authentication credentials (`vlc_http_msg_add_creds_basic`).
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

    /// Adds a `User-Agent` header (`vlc_http_msg_add_agent`).
    pub fn add_agent(&mut self, agent: &str) {
        self.add_header("User-Agent", agent);
    }

    /// Attaches matching cookies from `jar` onto this request (`vlc_http_msg_add_cookies`).
    pub fn add_cookies(&mut self, jar: &HttpCookieJar) {
        let secure = self
            .scheme
            .as_deref()
            .is_some_and(|s| s.eq_ignore_ascii_case("https"));
        let authority = self.authority.as_deref().unwrap_or("");
        let host = extract_host_from_authority(authority);
        let path = self.path.as_deref().unwrap_or("/");
        if let Some(cookie_hdr) = jar.format_cookie_header(secure, host, path) {
            self.add_header("Cookie", cookie_hdr);
        }
    }

    /// Extracts `Set-Cookie` headers into `jar` (`vlc_http_msg_get_cookies`).
    pub fn get_cookies(&self, jar: &mut HttpCookieJar, host: &str, path: &str) {
        jar.store_from_headers(self.get_headers("Set-Cookie"), host, path);
    }

    /// Resolves past 1xx informational interim responses (`vlc_http_msg_get_final`).
    pub fn get_final(mut self) -> Option<Self> {
        while (100..200).contains(&self.status) {
            self = *self.final_message?;
        }
        Some(self)
    }

    /// Returns the HTTP response status code (`vlc_http_msg_get_status`).
    pub fn get_status(&self) -> i32 {
        self.status
    }

    /// Appends a response body frame chunk (test/transport helper).
    pub fn push_body_chunk(&mut self, frame: VlcFrame) {
        self.body_chunks.push_back(frame);
    }

    /// Reads the next payload frame from the message (`vlc_http_msg_read`).
    pub fn read(&mut self) -> Option<VlcFrame> {
        self.body_chunks.pop_front()
    }

    /// Parses all `WWW-Authenticate` challenges from the response headers.
    pub fn auth_challenges(&self) -> Vec<HttpAuthChallenge> {
        let mut challenges = Vec::new();
        for header in self.get_headers("WWW-Authenticate") {
            challenges.extend(parse_www_authenticate(header));
        }
        challenges
    }

    /// Extracts the `realm` parameter of a `Basic` challenge (`vlc_http_msg_get_basic_realm`).
    pub fn get_basic_realm(&self) -> Option<String> {
        self.auth_challenges()
            .into_iter()
            .find(|c| c.scheme.eq_ignore_ascii_case("Basic"))
            .and_then(|c| {
                c.params
                    .into_iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("realm"))
                    .map(|(_, v)| v)
            })
    }

    /// Checks whether the `index`-th `Bearer` challenge exists
    /// (`vlc_http_msg_has_bearer_challenge`).
    pub fn has_bearer_challenge(&self, index: u32) -> bool {
        self.auth_challenges()
            .into_iter()
            .filter(|c| c.scheme.eq_ignore_ascii_case("Bearer"))
            .nth(index as usize)
            .is_some()
    }

    /// Gets parameter `param` from the `index`-th `Bearer` challenge
    /// (`vlc_http_msg_get_bearer_param`).
    pub fn get_bearer_param(&self, index: u32, param: &str) -> Option<String> {
        self.auth_challenges()
            .into_iter()
            .filter(|c| c.scheme.eq_ignore_ascii_case("Bearer"))
            .nth(index as usize)
            .and_then(|c| {
                c.params
                    .into_iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(param))
                    .map(|(_, v)| v)
            })
    }
}

fn extract_host_from_authority(authority: &str) -> &str {
    if let Some(rest) = authority.strip_prefix('[') {
        rest.split(']').next().unwrap_or(rest)
    } else if let Some((h, _)) = authority.split_once(':') {
        h
    } else {
        authority
    }
}

/// Transport & cookie manager trait mirroring `struct vlc_http_mgr`.
pub trait HttpManager {
    /// Returns the cookie jar if configured (`vlc_http_mgr_get_jar`).
    fn cookie_jar(&self) -> Option<&HttpCookieJar>;

    /// Returns a mutable reference to the cookie jar if configured.
    fn cookie_jar_mut(&mut self) -> Option<&mut HttpCookieJar>;

    /// Sends an HTTP request and returns the response (`vlc_http_mgr_request`).
    fn request(
        &mut self,
        secure: bool,
        host: &str,
        port: u16,
        req: &HttpMessage,
        idempotent: bool,
        non_blocking: bool,
    ) -> VlcResult<HttpMessage>;
}

/// Resource lifecycle callbacks mirroring `struct vlc_http_resource_cbs`.
pub trait HttpResourceCallbacks {
    /// Allows callers to inject custom request headers before sending (`request_format`).
    fn request_format(&self, res: &HttpResourceMeta, req: &mut HttpMessage) -> VlcResult<()>;

    /// Allows callers to validate response headers/status after receipt (`response_validate`).
    fn response_validate(&self, res: &HttpResourceMeta, resp: &HttpMessage) -> VlcResult<()>;
}

/// Default no-op callback implementation.
#[derive(Debug, Default, Copy, Clone)]
pub struct NoopHttpResourceCallbacks;

impl HttpResourceCallbacks for NoopHttpResourceCallbacks {
    fn request_format(&self, _res: &HttpResourceMeta, _req: &mut HttpMessage) -> VlcResult<()> {
        Ok(())
    }

    fn response_validate(&self, _res: &HttpResourceMeta, _resp: &HttpMessage) -> VlcResult<()> {
        Ok(())
    }
}

/// Metadata fields of `struct vlc_http_resource` exposed to callbacks and accessors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResourceMeta {
    pub secure: bool,
    pub negotiate: bool,
    pub failure: bool,
    pub host: String,
    pub port: u16,
    pub authority: String,
    pub path: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub agent: Option<String>,
    pub referrer: Option<String>,
    pub bearer: Option<String>,
    /// Locale language used for `Accept-Language` when `negotiate` is true
    /// (defaults to `"en_US"`, matching `vlc_gettext("C")` fallback in `resource.c`).
    pub accept_language: String,
}

/// Pure-Rust representation of `struct vlc_http_resource`.
pub struct VlcHttpResource {
    meta: HttpResourceMeta,
    cbs: Box<dyn HttpResourceCallbacks>,
    response: Option<HttpMessage>,
    manager: Box<dyn HttpManager>,
}

impl VlcHttpResource {
    /// Initializes an HTTP resource from a URI, User-Agent, and Referer (`vlc_http_res_init`).
    pub fn init(
        cbs: Box<dyn HttpResourceCallbacks>,
        manager: Box<dyn HttpManager>,
        uri: &str,
        ua: Option<&str>,
        referrer: Option<&str>,
    ) -> VlcResult<Self> {
        let url = vlc_url_parse(uri)?;
        let protocol = url
            .protocol
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| VlcError::InvalidArg("missing URI protocol".into()))?;
        let host = url
            .host
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| VlcError::InvalidArg("missing URI host".into()))?;

        let secure = if protocol.eq_ignore_ascii_case("https") {
            true
        } else if protocol.eq_ignore_ascii_case("http") {
            false
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported HTTP scheme: {protocol}"
            )));
        };

        let authority = vlc_http_authority(host, url.port);
        let base_path = url.path.as_deref().unwrap_or("/");
        let path = match url.option.as_deref() {
            Some(opt) => format!("{base_path}?{opt}"),
            None => base_path.to_string(),
        };

        Ok(Self {
            meta: HttpResourceMeta {
                secure,
                negotiate: true,
                failure: false,
                host: host.to_string(),
                port: url.port,
                authority,
                path,
                username: url.username,
                password: url.password,
                agent: ua.map(str::to_string),
                referrer: referrer.map(str::to_string),
                bearer: None,
                accept_language: "en_US".to_string(),
            },
            cbs,
            response: None,
            manager,
        })
    }

    /// Returns an immutable view of the resource metadata.
    pub fn meta(&self) -> &HttpResourceMeta {
        &self.meta
    }

    /// Returns an immutable reference to the underlying manager.
    pub fn manager(&self) -> &dyn HttpManager {
        &*self.manager
    }

    /// Returns a mutable reference to the underlying manager.
    pub fn manager_mut(&mut self) -> &mut dyn HttpManager {
        &mut *self.manager
    }

    /// Builds an outbound HTTP `GET` request (`vlc_http_res_req`).
    fn build_request(&self) -> VlcResult<HttpMessage> {
        let mut req = HttpMessage::new_request(
            "GET",
            if self.meta.secure { "https" } else { "http" },
            &self.meta.authority,
            &self.meta.path,
        );

        /* Content negotiation */
        req.add_header("Accept", "*/*");

        if self.meta.negotiate {
            let lang = if self.meta.accept_language == "C" {
                "en_US"
            } else {
                self.meta.accept_language.as_str()
            };
            req.add_header("Accept-Language", lang);
        }

        /* Authentication */
        if let (Some(username), Some(password)) = (&self.meta.username, &self.meta.password) {
            req.add_creds_basic(false, username, password);
        } else if let Some(bearer) = &self.meta.bearer {
            req.add_header("Authorization", format!("Bearer {bearer}"));
        }

        /* Request context */
        if let Some(agent) = &self.meta.agent {
            req.add_agent(agent);
        }

        if let Some(referrer) = &self.meta.referrer {
            req.add_header("Referer", referrer);
        }

        if let Some(jar) = self.manager.cookie_jar() {
            req.add_cookies(jar);
        }

        self.cbs.request_format(&self.meta, &mut req)?;
        Ok(req)
    }

    /// Opens the HTTP resource, handling cookies, 406 content-negotiation retry,
    /// status range checks, and response validation (`vlc_http_res_open`).
    pub fn open(&mut self) -> VlcResult<HttpMessage> {
        loop {
            let req = self.build_request()?;

            let resp = self.manager.request(
                self.meta.secure,
                &self.meta.host,
                self.meta.port,
                &req,
                true,
                false,
            )?;

            let Some(resp) = resp.get_final() else {
                return Err(VlcError::Io("missing final HTTP response".into()));
            };

            if let Some(jar) = self.manager.cookie_jar_mut() {
                resp.get_cookies(jar, &self.meta.host, &self.meta.path);
            }

            let status = resp.get_status();
            if !(200..599).contains(&status) {
                return Err(VlcError::Io(format!("HTTP status out of range: {status}")));
            }

            if status == 406 && self.meta.negotiate {
                /* Not Acceptable: Content negotiation failed. Drop Accept-* and retry. */
                self.meta.negotiate = false;
                continue;
            }

            self.cbs.response_validate(&self.meta, &resp)?;
            return Ok(resp);
        }
    }

    /// Lazily opens the resource if needed and returns its HTTP status code, or `-1`
    /// on failure (`vlc_http_res_get_status`).
    pub fn get_status(&mut self) -> i32 {
        if self.response.is_none() {
            if self.meta.failure {
                return -1;
            }

            match self.open() {
                Ok(resp) => {
                    self.response = Some(resp);
                }
                Err(_) => {
                    self.meta.failure = true;
                    return -1;
                }
            }
        }
        self.response
            .as_ref()
            .map(HttpMessage::get_status)
            .unwrap_or(-1)
    }

    /// Checks whether the resource yielded a redirect or legacy stream scheme
    /// (`mmsh://`, `icyx://`) and returns the resolved target URL without fragment
    /// (`vlc_http_res_get_redirect`).
    pub fn get_redirect(&mut self) -> Option<String> {
        let status = self.get_status();
        if status < 0 {
            return None;
        }

        let resp = self.response.as_ref()?;

        if (status / 100) == 2 && !self.meta.secure {
            /* HACK: Seems like an MMS server. Redirect to MMSH scheme. */
            if resp
                .get_header("Pragma")
                .is_some_and(|pragma| pragma.eq_ignore_ascii_case("features"))
            {
                return Some(format!("mmsh://{}{}", self.meta.authority, self.meta.path));
            }

            /* HACK: Seems like an ICY server. Redirect to ICYX scheme. */
            if resp.get_header("Icy-Name").is_some() || resp.get_header("Icy-Genre").is_some() {
                return Some(format!("icyx://{}{}", self.meta.authority, self.meta.path));
            }
        }

        /* Location header is only meaningful for 201 and 3xx */
        if status != 201 && (status / 100) != 3 {
            return None;
        }
        if matches!(status, 304 | 305 | 306) {
            return None;
        }

        let location = resp.get_header("Location")?;
        let base = format!(
            "http{}://{}{}",
            if self.meta.secure { "s" } else { "" },
            self.meta.authority,
            self.meta.path
        );

        let fixed = vlc_uri_fixup(location);
        let mut abs = vlc_uri_resolve(&base, &fixed)?;

        /* NOTE: The anchor is discarded if it is present as VLC does not support
         * HTML anchors so far. */
        if let Some(hash_idx) = abs.find('#') {
            abs.truncate(hash_idx);
        }
        Some(abs)
    }

    /// Returns the `Content-Type` header if the response status is 2xx
    /// (`vlc_http_res_get_type`).
    pub fn get_type(&mut self) -> Option<String> {
        let status = self.get_status();
        if !(200..300).contains(&status) {
            return None;
        }
        self.response
            .as_ref()
            .and_then(|resp| resp.get_header("Content-Type"))
            .map(str::to_string)
    }

    /// Reads the next data block from a 2xx response (`vlc_http_res_read`).
    pub fn read(&mut self) -> Option<VlcFrame> {
        let status = self.get_status();
        if !(200..300).contains(&status) {
            return None;
        }
        self.response.as_mut().and_then(HttpMessage::read)
    }

    /// Updates Basic login credentials and clears any cached `401` response
    /// (`vlc_http_res_set_login`).
    pub fn set_login(
        &mut self,
        username: Option<&str>,
        password: Option<&str>,
    ) -> VlcResult<()> {
        let (user, pass) = match username {
            Some(u) => (Some(u.to_string()), Some(password.unwrap_or("").to_string())),
            None => (None, None),
        };

        self.meta.username = user;
        self.meta.password = pass;
        self.meta.bearer = None;

        if self
            .response
            .as_ref()
            .is_some_and(|resp| resp.get_status() == 401)
        {
            self.response = None;
        }

        Ok(())
    }

    /// Returns the Basic authentication realm if the status is `401`
    /// (`vlc_http_res_get_basic_realm`).
    pub fn get_basic_realm(&mut self) -> Option<String> {
        if self.get_status() != 401 {
            return None;
        }
        self.response.as_ref().and_then(HttpMessage::get_basic_realm)
    }

    /// Returns `true` if status is `401` and the `index`-th `Bearer` challenge exists
    /// (`vlc_http_res_has_bearer_challenge`).
    pub fn has_bearer_challenge(&mut self, index: u32) -> bool {
        if self.get_status() != 401 {
            return false;
        }
        self.response
            .as_ref()
            .is_some_and(|resp| resp.has_bearer_challenge(index))
    }

    /// Returns a parameter from the `index`-th `Bearer` challenge when status is `401`
    /// (`vlc_http_res_get_bearer_param`).
    pub fn get_bearer_param(&mut self, index: u32, param: &str) -> Option<String> {
        if self.get_status() != 401 {
            return None;
        }
        self.response
            .as_ref()
            .and_then(|resp| resp.get_bearer_param(index, param))
    }

    /// Configures a Bearer token, clearing Basic credentials and any cached `401`
    /// response (`vlc_http_res_set_bearer`).
    pub fn set_bearer(&mut self, token: &str) -> VlcResult<()> {
        self.set_login(None, None)?;
        self.meta.bearer = Some(token.to_string());
        Ok(())
    }

    /// Explicitly destroys the resource (`vlc_http_res_destroy`).
    pub fn destroy(self) {
        drop(self);
    }
}

/// Parsed URL components mirroring `vlc_url_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedUrl {
    pub protocol: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: Option<String>,
    pub port: u16,
    pub path: Option<String>,
    pub option: Option<String>,
    pub fragment: Option<String>,
}

/// Parses an absolute or partial URI (`vlc_UrlParse`).
pub fn vlc_url_parse(uri: &str) -> VlcResult<ParsedUrl> {
    if uri.is_empty() {
        return Err(VlcError::InvalidArg("empty URI".into()));
    }

    let (without_frag, fragment) = match uri.find('#') {
        Some(idx) => (&uri[..idx], Some(uri[idx + 1..].to_string())),
        None => (uri, None),
    };

    let (without_query, option) = match without_frag.find('?') {
        Some(idx) => (&without_frag[..idx], Some(without_frag[idx + 1..].to_string())),
        None => (without_frag, None),
    };

    let mut out = ParsedUrl {
        fragment,
        option,
        ..ParsedUrl::default()
    };

    let after_scheme = if let Some(scheme_end) = without_query.find("://") {
        let proto = &without_query[..scheme_end];
        if proto.is_empty() || !is_valid_scheme(proto) {
            return Err(VlcError::InvalidArg(format!("invalid URI scheme: {proto}")));
        }
        out.protocol = Some(proto.to_string());
        &without_query[scheme_end + 3..]
    } else {
        out.path = if without_query.is_empty() {
            None
        } else {
            Some(without_query.to_string())
        };
        return Ok(out);
    };

    let (authority, path) = match after_scheme.find('/') {
        Some(idx) => (&after_scheme[..idx], Some(after_scheme[idx..].to_string())),
        None => (after_scheme, None),
    };
    out.path = path;

    if authority.is_empty() {
        return Ok(out);
    }

    let host_port = if let Some(at_idx) = authority.rfind('@') {
        let userinfo = &authority[..at_idx];
        match userinfo.split_once(':') {
            Some((u, p)) => {
                out.username = Some(u.to_string());
                out.password = Some(p.to_string());
            }
            None => {
                out.username = Some(userinfo.to_string());
            }
        }
        &authority[at_idx + 1..]
    } else {
        authority
    };

    if let Some(rest) = host_port.strip_prefix('[') {
        let close_idx = rest
            .find(']')
            .ok_or_else(|| VlcError::InvalidArg("unterminated IPv6 host literal".into()))?;
        let host = &rest[..close_idx];
        out.host = Some(host.to_string());
        let trailing = &rest[close_idx + 1..];
        if let Some(port_str) = trailing.strip_prefix(':') {
            if !port_str.is_empty() {
                out.port = port_str
                    .parse::<u16>()
                    .map_err(|_| VlcError::InvalidArg(format!("invalid port: {port_str}")))?;
            }
        } else if !trailing.is_empty() {
            return Err(VlcError::InvalidArg(format!(
                "unexpected characters after IPv6 host: {trailing}"
            )));
        }
    } else if let Some((host, port_str)) = host_port.split_once(':') {
        if host.is_empty() {
            return Err(VlcError::InvalidArg("empty host".into()));
        }
        out.host = Some(host.to_string());
        if !port_str.is_empty() {
            out.port = port_str
                .parse::<u16>()
                .map_err(|_| VlcError::InvalidArg(format!("invalid port: {port_str}")))?;
        }
    } else if !host_port.is_empty() {
        out.host = Some(host_port.to_string());
    }

    Ok(out)
}

fn is_valid_scheme(s: &str) -> bool {
    let mut bytes = s.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}

/// Formats an HTTP authority string (`vlc_http_authority`), bracketing IPv6 hosts
/// and appending `:port` when `port != 0`.
pub fn vlc_http_authority(host: &str, port: u16) -> String {
    let bracketed = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host.to_string()
    };

    if port != 0 {
        format!("{bracketed}:{port}")
    } else {
        bracketed
    }
}

/// Percent-encodes characters disallowed in URIs without altering valid URI characters
/// or existing `%XX` triplets (`vlc_uri_fixup`).
pub fn vlc_uri_fixup(uri: &str) -> String {
    let bytes = uri.as_bytes();
    let mut out = String::with_capacity(uri.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'%' {
            if i + 2 < bytes.len()
                && bytes[i + 1].is_ascii_hexdigit()
                && bytes[i + 2].is_ascii_hexdigit()
            {
                out.push('%');
                out.push(bytes[i + 1] as char);
                out.push(bytes[i + 2] as char);
                i += 3;
                continue;
            }
            out.push_str("%25");
            i += 1;
            continue;
        }

        if is_uri_allowed(b) {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(hex_upper(b >> 4));
            out.push(hex_upper(b & 0x0F));
        }
        i += 1;
    }
    out
}

fn is_uri_allowed(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'-' | b'.'
                | b'_'
                | b'~'
                | b':'
                | b'/'
                | b'?'
                | b'#'
                | b'['
                | b']'
                | b'@'
                | b'!'
                | b'$'
                | b'&'
                | b'\''
                | b'('
                | b')'
                | b'*'
                | b'+'
                | b','
                | b';'
                | b'='
        )
}

fn hex_upper(nibble: u8) -> char {
    match nibble & 0x0F {
        0..=9 => (b'0' + (nibble & 0x0F)) as char,
        10..=15 => (b'A' + ((nibble & 0x0F) - 10)) as char,
        _ => unreachable!(),
    }
}

#[derive(Debug, Clone, Default)]
struct UriParts<'a> {
    scheme: Option<&'a str>,
    authority: Option<&'a str>,
    path: &'a str,
    query: Option<&'a str>,
    fragment: Option<&'a str>,
}

fn split_rfc3986(uri: &str) -> UriParts<'_> {
    let (rest, fragment) = match uri.find('#') {
        Some(idx) => (&uri[..idx], Some(&uri[idx + 1..])),
        None => (uri, None),
    };
    let (rest, query) = match rest.find('?') {
        Some(idx) => (&rest[..idx], Some(&rest[idx + 1..])),
        None => (rest, None),
    };

    let (scheme, after_scheme) = if let Some(colon) = rest.find(':') {
        let candidate = &rest[..colon];
        let before_slash = rest.find('/').map(|s| colon < s).unwrap_or(true);
        if before_slash && is_valid_scheme(candidate) {
            (Some(candidate), &rest[colon + 1..])
        } else {
            (None, rest)
        }
    } else {
        (None, rest)
    };

    let (authority, path) = if let Some(after_slashes) = after_scheme.strip_prefix("//") {
        match after_slashes.find('/') {
            Some(idx) => (Some(&after_slashes[..idx]), &after_slashes[idx..]),
            None => (Some(after_slashes), ""),
        }
    } else {
        (None, after_scheme)
    };

    UriParts {
        scheme,
        authority,
        path,
        query,
        fragment,
    }
}

fn remove_dot_segments(input: &str) -> String {
    let mut in_buf = input.to_string();
    let mut out = String::new();

    while !in_buf.is_empty() {
        if let Some(rest) = in_buf.strip_prefix("../") {
            in_buf = rest.to_string();
        } else if let Some(rest) = in_buf.strip_prefix("./") {
            in_buf = rest.to_string();
        } else if let Some(rest) = in_buf.strip_prefix("/./") {
            in_buf = format!("/{rest}");
        } else if in_buf == "/." {
            in_buf = "/".to_string();
        } else if let Some(rest) = in_buf.strip_prefix("/../") {
            in_buf = format!("/{rest}");
            pop_last_segment(&mut out);
        } else if in_buf == "/.." {
            in_buf = "/".to_string();
            pop_last_segment(&mut out);
        } else if in_buf == "." || in_buf == ".." {
            in_buf.clear();
        } else {
            let split_at = if let Some(after_leading) = in_buf.strip_prefix('/') {
                after_leading.find('/').map(|i| i + 1).unwrap_or(in_buf.len())
            } else {
                in_buf.find('/').unwrap_or(in_buf.len())
            };
            out.push_str(&in_buf[..split_at]);
            in_buf.drain(..split_at);
        }
    }

    out
}

fn pop_last_segment(out: &mut String) {
    if let Some(idx) = out.rfind('/') {
        out.truncate(idx);
    } else {
        out.clear();
    }
}

fn merge_paths(base_has_authority: bool, base_path: &str, rel_path: &str) -> String {
    if base_has_authority && base_path.is_empty() {
        format!("/{rel_path}")
    } else if let Some(idx) = base_path.rfind('/') {
        format!("{}{}", &base_path[..=idx], rel_path)
    } else {
        rel_path.to_string()
    }
}

/// Resolves a relative or absolute URI reference against `base` per RFC 3986 Section 5.2
/// (`vlc_uri_resolve`).
pub fn vlc_uri_resolve(base: &str, reference: &str) -> Option<String> {
    let b = split_rfc3986(base);
    b.scheme?;
    let r = split_rfc3986(reference);

    let (t_scheme, t_authority, t_path, t_query) = if let Some(r_scheme) = r.scheme {
        (
            Some(r_scheme),
            r.authority,
            remove_dot_segments(r.path),
            r.query,
        )
    } else {
        let t_scheme = b.scheme;
        if r.authority.is_some() {
            (
                t_scheme,
                r.authority,
                remove_dot_segments(r.path),
                r.query,
            )
        } else {
            let t_authority = b.authority;
            if r.path.is_empty() {
                (
                    t_scheme,
                    t_authority,
                    b.path.to_string(),
                    r.query.or(b.query),
                )
            } else {
                let path = if r.path.starts_with('/') {
                    remove_dot_segments(r.path)
                } else {
                    remove_dot_segments(&merge_paths(b.authority.is_some(), b.path, r.path))
                };
                (t_scheme, t_authority, path, r.query)
            }
        }
    };

    let mut result = String::new();
    if let Some(s) = t_scheme {
        result.push_str(s);
        result.push(':');
    }
    if let Some(a) = t_authority {
        result.push_str("//");
        result.push_str(a);
    }
    result.push_str(&t_path);
    if let Some(q) = t_query {
        result.push('?');
        result.push_str(q);
    }
    if let Some(f) = r.fragment {
        result.push('#');
        result.push_str(f);
    }
    Some(result)
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = *chunk.get(1).unwrap_or(&0);
        let b2 = *chunk.get(2).unwrap_or(&0);
        let n = ((b0 as u32) << 16) | ((b1 as u32) << 8) | (b2 as u32);
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn parse_www_authenticate(header: &str) -> Vec<HttpAuthChallenge> {
    let mut challenges = Vec::new();
    let bytes = header.as_bytes();
    let mut pos = 0;

    let skip_ws_commas = |p: &mut usize| {
        while *p < bytes.len() && (bytes[*p].is_ascii_whitespace() || bytes[*p] == b',') {
            *p += 1;
        }
    };

    let skip_ws = |p: &mut usize| {
        while *p < bytes.len() && bytes[*p].is_ascii_whitespace() {
            *p += 1;
        }
    };

    let read_token = |p: &mut usize| -> String {
        let start = *p;
        while *p < bytes.len() && is_http_token_char(bytes[*p]) {
            *p += 1;
        }
        header[start..*p].to_string()
    };

    skip_ws_commas(&mut pos);
    while pos < bytes.len() {
        let scheme = read_token(&mut pos);
        if scheme.is_empty() {
            break;
        }

        let mut challenge = HttpAuthChallenge {
            scheme,
            params: Vec::new(),
        };

        loop {
            skip_ws(&mut pos);
            if pos >= bytes.len() {
                break;
            }
            if bytes[pos] == b',' {
                pos += 1;
                skip_ws_commas(&mut pos);
                if pos >= bytes.len() {
                    break;
                }
                // Peek next token to distinguish parameter (`key = val`) from a new scheme.
                let mut probe = pos;
                let next_tok = read_token(&mut probe);
                if next_tok.is_empty() {
                    break;
                }
                skip_ws(&mut probe);
                if probe < bytes.len() && bytes[probe] == b'=' {
                    // Belongs to current challenge as `key=value`.
                } else {
                    // Starts a new challenge.
                    break;
                }
            }

            let saved = pos;
            let key = read_token(&mut pos);
            if key.is_empty() {
                pos = saved;
                break;
            }
            skip_ws(&mut pos);
            if pos < bytes.len() && bytes[pos] == b'=' {
                pos += 1;
                skip_ws(&mut pos);
                let val = if pos < bytes.len() && bytes[pos] == b'"' {
                    read_quoted_string(header, &mut pos)
                } else {
                    read_token(&mut pos)
                };
                challenge.params.push((key, val));
            } else {
                // token68 parameter without `=`; store under empty key and stop params.
                challenge.params.push((String::new(), key));
                skip_ws(&mut pos);
                if pos < bytes.len() && bytes[pos] == b',' {
                    pos += 1;
                    skip_ws_commas(&mut pos);
                }
                break;
            }
        }

        challenges.push(challenge);
    }

    challenges
}

fn read_quoted_string(input: &str, pos: &mut usize) -> String {
    let bytes = input.as_bytes();
    if *pos >= bytes.len() || bytes[*pos] != b'"' {
        return String::new();
    }
    *pos += 1;
    let mut out = String::new();
    while *pos < bytes.len() {
        let b = bytes[*pos];
        if b == b'\\' && *pos + 1 < bytes.len() {
            out.push(bytes[*pos + 1] as char);
            *pos += 2;
        } else if b == b'"' {
            *pos += 1;
            break;
        } else {
            let ch = input[*pos..].chars().next().unwrap_or(b as char);
            out.push(ch);
            *pos += ch.len_utf8();
        }
    }
    out
}

fn is_http_token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'!' | b'#'
                | b'$'
                | b'%'
                | b'&'
                | b'\''
                | b'*'
                | b'+'
                | b'-'
                | b'.'
                | b'^'
                | b'_'
                | b'`'
                | b'|'
                | b'~'
        )
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    struct MockManager {
        jar: HttpCookieJar,
        requests: Rc<RefCell<Vec<HttpMessage>>>,
        responses: VecDeque<VlcResult<HttpMessage>>,
    }

    impl MockManager {
        fn new(
            responses: Vec<VlcResult<HttpMessage>>,
            requests: Rc<RefCell<Vec<HttpMessage>>>,
        ) -> Self {
            Self {
                jar: HttpCookieJar::new(),
                requests,
                responses: responses.into(),
            }
        }
    }

    impl HttpManager for MockManager {
        fn cookie_jar(&self) -> Option<&HttpCookieJar> {
            Some(&self.jar)
        }

        fn cookie_jar_mut(&mut self) -> Option<&mut HttpCookieJar> {
            Some(&mut self.jar)
        }

        fn request(
            &mut self,
            _secure: bool,
            _host: &str,
            _port: u16,
            req: &HttpMessage,
            _idempotent: bool,
            _non_blocking: bool,
        ) -> VlcResult<HttpMessage> {
            self.requests.borrow_mut().push(req.clone());
            self.responses
                .pop_front()
                .unwrap_or_else(|| Err(VlcError::Eof))
        }
    }

    #[test]
    fn test_init_validation_and_406_negotiation_retry() {
        let reqs = Rc::new(RefCell::new(Vec::new()));
        assert!(VlcHttpResource::init(
            Box::new(NoopHttpResourceCallbacks),
            Box::new(MockManager::new(vec![], Rc::clone(&reqs))),
            "ftp://example.com/file",
            None,
            None,
        )
        .is_err());

        let resp_406 = HttpMessage::new_response(406);
        let mut resp_200 = HttpMessage::new_response(200);
        resp_200.add_header("Content-Type", "video/mp4");
        resp_200.add_header("Set-Cookie", "sid=abc123; Path=/media");
        resp_200.push_body_chunk(VlcFrame::new(b"MP4DATA".to_vec()));

        let mut res = VlcHttpResource::init(
            Box::new(NoopHttpResourceCallbacks),
            Box::new(MockManager::new(
                vec![Ok(resp_406), Ok(resp_200)],
                Rc::clone(&reqs),
            )),
            "https://user:secret@example.com:8443/media/clip.mp4?hd=1",
            Some("VLC/4.0"),
            Some("https://example.com/index.html"),
        )
        .expect("init must succeed");

        assert_eq!(res.get_status(), 200);
        assert!(!res.meta().negotiate);
        assert_eq!(res.get_type().as_deref(), Some("video/mp4"));
        assert_eq!(res.read().map(|f| f.data), Some(b"MP4DATA".to_vec()));
        assert_eq!(
            res.manager()
                .cookie_jar()
                .and_then(|j| j.format_cookie_header(true, "example.com", "/media/next")),
            Some("sid=abc123".to_string())
        );

        let sent = reqs.borrow();
        assert_eq!(sent.len(), 2);
        assert_eq!(sent[0].get_header("Accept"), Some("*/*"));
        assert_eq!(sent[0].get_header("Accept-Language"), Some("en_US"));
        assert_eq!(sent[0].get_header("User-Agent"), Some("VLC/4.0"));
        assert_eq!(
            sent[0].get_header("Referer"),
            Some("https://example.com/index.html")
        );
        assert_eq!(sent[1].get_header("Accept-Language"), None);
    }

    #[test]
    fn test_auth_challenges_basic_and_bearer_reset() {
        let reqs = Rc::new(RefCell::new(Vec::new()));
        let mut r_401_a = HttpMessage::new_response(401);
        r_401_a.add_header(
            "WWW-Authenticate",
            r#"Basic realm="MediaVault", Bearer realm="api", error="invalid_token""#,
        );
        let r_401_b = HttpMessage::new_response(401);
        let r_200_bearer = HttpMessage::new_response(200);

        let mut res = VlcHttpResource::init(
            Box::new(NoopHttpResourceCallbacks),
            Box::new(MockManager::new(
                vec![Ok(r_401_a), Ok(r_401_b), Ok(r_200_bearer)],
                Rc::clone(&reqs),
            )),
            "http://example.com/protected",
            None,
            None,
        )
        .unwrap();

        assert_eq!(res.get_status(), 401);
        assert_eq!(res.get_basic_realm().as_deref(), Some("MediaVault"));
        assert!(res.has_bearer_challenge(0));
        assert!(!res.has_bearer_challenge(1));
        assert_eq!(
            res.get_bearer_param(0, "error").as_deref(),
            Some("invalid_token")
        );

        res.set_login(Some("Aladdin"), Some("open sesame")).unwrap();
        assert_eq!(res.get_status(), 401);

        res.set_bearer("tok_999").unwrap();
        assert_eq!(res.meta().username, None);
        assert_eq!(res.meta().password, None);
        assert_eq!(res.get_status(), 200);

        let sent = reqs.borrow();
        assert_eq!(sent.len(), 3);
        assert_eq!(
            sent[1].get_header("Authorization"),
            Some("Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==")
        );
        assert_eq!(
            sent[2].get_header("Authorization"),
            Some("Bearer tok_999")
        );
    }

    #[test]
    fn test_redirect_resolution_and_legacy_schemes() {
        let reqs = Rc::new(RefCell::new(Vec::new()));
        let mut r_302 = HttpMessage::new_response(302);
        r_302.add_header("Location", "../v2/play list.m3u8?tok=1#anchor");
        let mut res = VlcHttpResource::init(
            Box::new(NoopHttpResourceCallbacks),
            Box::new(MockManager::new(vec![Ok(r_302)], Rc::clone(&reqs))),
            "https://cdn.example.com/a/b/old.m3u8",
            None,
            None,
        )
        .unwrap();
        assert_eq!(
            res.get_redirect().as_deref(),
            Some("https://cdn.example.com/a/v2/play%20list.m3u8?tok=1")
        );
        assert_eq!(res.read(), None);

        let mut r_mms = HttpMessage::new_response(200);
        r_mms.add_header("Pragma", "Features");
        let mut res_mms = VlcHttpResource::init(
            Box::new(NoopHttpResourceCallbacks),
            Box::new(MockManager::new(vec![Ok(r_mms)], Rc::clone(&reqs))),
            "http://stream.example.com:1755/live",
            None,
            None,
        )
        .unwrap();
        assert_eq!(
            res_mms.get_redirect().as_deref(),
            Some("mmsh://stream.example.com:1755/live")
        );

        let mut r_icy = HttpMessage::new_response(200);
        r_icy.add_header("Icy-Name", "Radio Rust");
        let mut res_icy = VlcHttpResource::init(
            Box::new(NoopHttpResourceCallbacks),
            Box::new(MockManager::new(vec![Ok(r_icy)], Rc::clone(&reqs))),
            "http://radio.example.com/stream",
            None,
            None,
        )
        .unwrap();
        assert_eq!(
            res_icy.get_redirect().as_deref(),
            Some("icyx://radio.example.com/stream")
        );
    }

    #[test]
    fn test_sticky_failure_and_ipv6_authority() {
        let reqs = Rc::new(RefCell::new(Vec::new()));
        let mut res = VlcHttpResource::init(
            Box::new(NoopHttpResourceCallbacks),
            Box::new(MockManager::new(
                vec![Ok(HttpMessage::new_response(599))],
                Rc::clone(&reqs),
            )),
            "http://[::1]:8080",
            None,
            None,
        )
        .unwrap();

        assert_eq!(res.meta().authority, "[::1]:8080");
        assert_eq!(res.meta().path, "/");
        assert_eq!(res.get_status(), -1);
        assert!(res.meta().failure);
        assert_eq!(res.get_status(), -1);
        assert_eq!(res.get_type(), None);
        assert_eq!(res.get_redirect(), None);
        assert_eq!(reqs.borrow().len(), 1);
    }
}
