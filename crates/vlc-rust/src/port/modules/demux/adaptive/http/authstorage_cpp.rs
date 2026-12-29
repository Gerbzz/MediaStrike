//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/http/AuthStorage.cpp`
//! (with its paired declaration `modules/demux/adaptive/http/AuthStorage.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2017 - VideoLabs and VideoLAN Authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published
//! by the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

#[allow(unused_imports)]
use crate::prelude::*;
use std::sync::{Arc, Mutex};

/// Variable name checked via `var_InheritBool` in `AuthStorage::AuthStorage`.
pub const VAR_HTTP_FORWARD_COOKIES: &str = "http-forward-cookies";

/// Variable name checked via `var_InheritAddress` in `AuthStorage::AuthStorage`.
pub const VAR_HTTP_COOKIES: &str = "http-cookies";

/// Inherited VLC object settings inspected by [`AuthStorage::new`].
///
/// Mirrors `var_InheritBool(p_obj, "http-forward-cookies")` and
/// `var_InheritAddress(p_obj, "http-cookies")`.
#[derive(Debug, Clone, Default)]
pub struct AuthStorageContext {
    pub http_forward_cookies: bool,
    pub http_cookies: Option<Arc<VlcHttpCookieJar>>,
}

impl AuthStorageContext {
    /// Creates an object context with cookie forwarding configuration and optional shared jar.
    pub fn new(http_forward_cookies: bool, http_cookies: Option<Arc<VlcHttpCookieJar>>) -> Self {
        Self {
            http_forward_cookies,
            http_cookies,
        }
    }
}

/// Minimal self-contained connection parameters used by [`AuthStorage`]
/// (`adaptive::http::ConnectionParams`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConnectionParams {
    uri: String,
    scheme: String,
    hostname: String,
    path: String,
    port: u16,
    use_access: bool,
}

impl ConnectionParams {
    /// Parses a URI into connection parameters (`ConnectionParams::ConnectionParams(uri)`).
    pub fn new(uri: impl Into<String>) -> Self {
        let uri = uri.into();
        let mut params = Self {
            uri,
            scheme: String::new(),
            hostname: String::new(),
            path: "/".to_owned(),
            port: 0,
            use_access: false,
        };
        params.parse();
        params
    }

    /// Constructs connection parameters directly from `hostname` and `path`.
    pub fn from_host_and_path(hostname: impl Into<String>, path: impl Into<String>) -> Self {
        let hostname = hostname.into();
        let path = path.into();
        let normalized_path = if path.is_empty() {
            "/".to_owned()
        } else {
            path
        };
        Self {
            uri: format!("https://{hostname}{normalized_path}"),
            scheme: "https".to_owned(),
            hostname,
            path: normalized_path,
            port: 443,
            use_access: false,
        }
    }

    fn parse(&mut self) {
        let mut rest = self.uri.as_str();
        if let Some((scheme, after_scheme)) = rest.split_once("://") {
            self.scheme = scheme.to_ascii_lowercase();
            rest = after_scheme;
        }

        let (authority, path_part) = match rest.find('/') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, "/"),
        };
        self.path = if path_part.is_empty() {
            "/".to_owned()
        } else {
            path_part.to_owned()
        };

        let host_port = authority
            .rsplit_once('@')
            .map_or(authority, |(_, hp)| hp);

        if let Some(after_open) = host_port.strip_prefix('[') {
            if let Some((ipv6, after_close)) = after_open.split_once(']') {
                self.hostname = ipv6.to_owned();
                if let Some(port_str) = after_close.strip_prefix(':') {
                    self.port = port_str.parse::<u16>().unwrap_or(0);
                }
            } else {
                self.hostname = host_port.to_owned();
            }
        } else if let Some((host, port_str)) = host_port.rsplit_once(':') {
            self.hostname = host.to_owned();
            self.port = port_str.parse::<u16>().unwrap_or(0);
        } else {
            self.hostname = host_port.to_owned();
        }

        if self.port == 0 {
            self.port = match self.scheme.as_str() {
                "http" => 80,
                "https" => 443,
                _ => 0,
            };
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

    pub fn set_path(&mut self, path: impl Into<String>) {
        self.path = path.into();
    }

    pub fn get_port(&self) -> u16 {
        self.port
    }

    pub fn is_local(&self) -> bool {
        self.scheme != "http" && self.scheme != "https"
    }

    pub fn uses_access(&self) -> bool {
        self.use_access
    }

    pub fn set_use_access(&mut self, use_access: bool) {
        self.use_access = use_access;
    }
}

/// Parsed HTTP cookie entry stored in [`VlcHttpCookieJar`] (`http_cookie_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpCookie {
    pub name: String,
    pub value: Option<String>,
    pub domain: String,
    pub path: String,
    pub host_only: bool,
    pub secure: bool,
}

/// Thread-safe HTTP cookie jar (`vlc_http_cookie_jar_t`).
///
/// Mirrors `vlc_http_cookies_new`, `vlc_http_cookies_store`, and
/// `vlc_http_cookies_fetch` from VLC's HTTP cookie utility.
#[derive(Debug, Default)]
pub struct VlcHttpCookieJar {
    cookies: Mutex<Vec<HttpCookie>>,
}

impl VlcHttpCookieJar {
    /// Creates an empty cookie jar (`vlc_http_cookies_new`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses a `Set-Cookie` header value and stores it in the jar if valid for `(host, path)`
    /// (`vlc_http_cookies_store`).
    pub fn store(&self, cookie_header: &str, host: &str, path: &str) -> bool {
        let Some(cookie) = parse_cookie(cookie_header, host, path) else {
            return false;
        };

        // Mirrors VLC's check preventing top-level domain cookies and domain mismatches.
        if !cookie.domain.contains('.') || !cookie_domain_matches(&cookie, host) {
            return false;
        }

        let mut guard = match self.cookies.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };

        if let Some(pos) = guard.iter().position(|existing| {
            cookie.domain.eq_ignore_ascii_case(&existing.domain)
                && cookie.path == existing.path
                && cookie.name == existing.name
        }) {
            guard.remove(pos);
        }

        guard.push(cookie);
        true
    }

    /// Fetches all matching cookies formatted as semicolon-separated `NAME=VALUE` pairs
    /// (`vlc_http_cookies_fetch`). Returns `None` when no cookies match.
    pub fn fetch(&self, secure: bool, host: &str, path: &str) -> Option<String> {
        let guard = match self.cookies.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };

        let mut out = String::new();
        for cookie in guard.iter() {
            if cookie_should_be_sent(cookie, secure, host, path) {
                if !out.is_empty() {
                    out.push_str("; ");
                }
                out.push_str(&cookie.name);
                out.push('=');
                if let Some(val) = &cookie.value {
                    out.push_str(val);
                }
            }
        }

        if out.is_empty() {
            None
        } else {
            Some(out)
        }
    }

    /// Returns the number of cookies currently held in the jar.
    pub fn len(&self) -> usize {
        let guard = match self.cookies.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.len()
    }

    /// Returns `true` when the jar contains no cookies.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

fn cookie_get_attribute_value(cookie: &str, attr: &str) -> Option<String> {
    for part in cookie.split(';').skip(1) {
        let trimmed = part.trim_start_matches(' ');
        if trimmed.len() > attr.len()
            && trimmed.as_bytes()[..attr.len()].eq_ignore_ascii_case(attr.as_bytes())
            && trimmed.as_bytes()[attr.len()] == b'='
        {
            return Some(trimmed[attr.len() + 1..].to_owned());
        }
    }
    None
}

fn cookie_has_attribute(cookie: &str, attr: &str) -> bool {
    for part in cookie.split(';').skip(1) {
        let trimmed = part.trim_start_matches(' ');
        if trimmed.len() >= attr.len()
            && trimmed.as_bytes()[..attr.len()].eq_ignore_ascii_case(attr.as_bytes())
            && (trimmed.len() == attr.len() || trimmed.as_bytes()[attr.len()] == b'=')
        {
            return true;
        }
    }
    false
}

fn cookie_get_domain(cookie: &str) -> Option<String> {
    let domain = cookie_get_attribute_value(cookie, "domain")?;
    Some(domain.trim_start_matches('.').to_owned())
}

fn cookie_domain_matches(cookie: &HttpCookie, host: &str) -> bool {
    if host.is_empty() {
        return false;
    }
    if cookie.domain.eq_ignore_ascii_case(host) {
        return true;
    }
    if cookie.host_only {
        return false;
    }

    let mut is_suffix = false;
    let mut has_dot_before_suffix = false;
    if host.len() > cookie.domain.len() {
        let idx = host.len() - cookie.domain.len();
        if host.is_char_boundary(idx) {
            is_suffix = host[idx..].eq_ignore_ascii_case(&cookie.domain);
            has_dot_before_suffix = host.as_bytes()[idx - 1] == b'.';
        }
    }

    let host_is_ipv4 = host.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    let host_is_ipv6 = host.contains(':');
    is_suffix && has_dot_before_suffix && !(host_is_ipv4 || host_is_ipv6)
}

fn cookie_path_matches(cookie: &HttpCookie, uri_path: &str) -> bool {
    if cookie.path == uri_path {
        return true;
    }
    if uri_path.len() > cookie.path.len() && uri_path.starts_with(&cookie.path) {
        return cookie.path.ends_with('/')
            || uri_path.as_bytes().get(cookie.path.len()) == Some(&b'/');
    }
    false
}

fn cookie_should_be_sent(cookie: &HttpCookie, secure: bool, host: &str, path: &str) -> bool {
    let protocol_ok = secure || !cookie.secure;
    let domain_ok = cookie_domain_matches(cookie, host);
    let path_ok = cookie_path_matches(cookie, path);
    protocol_ok && domain_ok && path_ok
}

fn cookie_default_path(request_path: &str) -> String {
    if !request_path.starts_with('/') {
        return "/".to_owned();
    }
    let without_query = request_path.split('?').next().unwrap_or(request_path);
    match without_query.rfind('/') {
        Some(0) | None => "/".to_owned(),
        Some(idx) => without_query[..idx].to_owned(),
    }
}

fn parse_cookie(raw: &str, host: &str, path: &str) -> Option<HttpCookie> {
    let name_val = raw.split(';').next()?;
    let (name, value) = match name_val.split_once('=') {
        Some((n, v)) => (n.to_owned(), Some(v.to_owned())),
        None => (name_val.to_owned(), None),
    };

    if name.is_empty() {
        return None;
    }

    let (domain, host_only) = match cookie_get_domain(raw) {
        Some(d) => (d, false),
        None => (host.to_owned(), true),
    };

    let cookie_path = cookie_get_attribute_value(raw, "path")
        .unwrap_or_else(|| cookie_default_path(path));

    let secure = cookie_has_attribute(raw, "secure");

    Some(HttpCookie {
        name,
        value,
        domain,
        path: cookie_path,
        host_only,
        secure,
    })
}

/// Adaptive HTTP cookie authentication storage (`adaptive::http::AuthStorage`).
///
/// Mirrors `AuthStorage.cpp`:
/// - On construction, inherits `"http-forward-cookies"` and `"http-cookies"` from the
///   parent VLC object context; if forwarding is disabled, `p_cookies_jar` stays `None`.
/// - `add_cookie` delegates to `vlc_http_cookies_store` when a jar is present.
/// - `get_cookie` delegates to `vlc_http_cookies_fetch` when a jar is present, returning
///   an empty `String` otherwise.
/// - `get_jar` exposes the underlying jar handle.
#[derive(Debug, Clone, Default)]
pub struct AuthStorage {
    cookies_jar: Option<Arc<VlcHttpCookieJar>>,
}

impl AuthStorage {
    /// Constructs an `AuthStorage` from a VLC object context (`AuthStorage::AuthStorage`).
    ///
    /// When `obj` is `None` or `obj.http_forward_cookies` is `false`, the jar is `None`.
    pub fn new(obj: Option<&AuthStorageContext>) -> Self {
        let cookies_jar = match obj {
            Some(ctx) if ctx.http_forward_cookies => ctx.http_cookies.clone(),
            _ => None,
        };
        Self { cookies_jar }
    }

    /// Constructs an `AuthStorage` directly wrapping an optional cookie jar handle.
    pub fn with_jar(cookies_jar: Option<Arc<VlcHttpCookieJar>>) -> Self {
        Self { cookies_jar }
    }

    /// Stores a `Set-Cookie` header value for the endpoint described by `params`
    /// (`AuthStorage::addCookie`).
    pub fn add_cookie(&mut self, cookie: &str, params: &ConnectionParams) {
        if let Some(jar) = &self.cookies_jar {
            jar.store(cookie, params.get_hostname(), params.get_path());
        }
    }

    /// Returns the `Cookie` header value matching `params` and transport security `secure`,
    /// or an empty string when no jar is configured or no cookies match
    /// (`AuthStorage::getCookie`).
    pub fn get_cookie(&self, params: &ConnectionParams, secure: bool) -> String {
        let Some(jar) = &self.cookies_jar else {
            return String::new();
        };
        jar.fetch(secure, params.get_hostname(), params.get_path())
            .unwrap_or_default()
    }

    /// Returns a reference to the underlying cookie jar (`AuthStorage::getJar`).
    pub fn get_jar(&self) -> Option<&Arc<VlcHttpCookieJar>> {
        self.cookies_jar.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_respects_http_forward_cookies_setting() {
        let jar = Arc::new(VlcHttpCookieJar::new());

        let disabled = AuthStorageContext::new(false, Some(Arc::clone(&jar)));
        let auth_disabled = AuthStorage::new(Some(&disabled));
        assert!(auth_disabled.get_jar().is_none());

        let auth_none = AuthStorage::new(None);
        assert!(auth_none.get_jar().is_none());

        let enabled = AuthStorageContext::new(true, Some(Arc::clone(&jar)));
        let auth_enabled = AuthStorage::new(Some(&enabled));
        assert!(auth_enabled.get_jar().is_some());
    }

    #[test]
    fn add_and_get_cookie_noop_without_jar() {
        let mut storage = AuthStorage::new(None);
        let params = ConnectionParams::new("https://cdn.example.com/dash/manifest.mpd");
        storage.add_cookie("session=abc123; Path=/", &params);
        assert_eq!(storage.get_cookie(&params, true), "");
    }

    #[test]
    fn add_and_get_cookie_enforces_domain_path_and_secure_flags() {
        let jar = Arc::new(VlcHttpCookieJar::new());
        let ctx = AuthStorageContext::new(true, Some(Arc::clone(&jar)));
        let mut storage = AuthStorage::new(Some(&ctx));

        let origin = ConnectionParams::new("https://media.example.com/vod/hd/index.mpd");
        storage.add_cookie("token=xyz; Domain=.example.com; Path=/vod; Secure", &origin);
        storage.add_cookie("prefs=dark", &origin);

        // Insecure request omits the Secure cookie, includes host-only default-path cookie.
        assert_eq!(storage.get_cookie(&origin, false), "prefs=dark");
        // Secure request includes both matching cookies.
        assert_eq!(
            storage.get_cookie(&origin, true),
            "token=xyz; prefs=dark"
        );

        // Subdomain matches `.example.com` for `token`, not host-only `prefs`.
        let sibling = ConnectionParams::new("https://edge.example.com/vod/seg1.m4s");
        assert_eq!(storage.get_cookie(&sibling, true), "token=xyz");

        // Unrelated path does not match `/vod`.
        let other_path = ConnectionParams::new("https://edge.example.com/static/logo.png");
        assert_eq!(storage.get_cookie(&other_path, true), "");
    }

    #[test]
    fn replacing_existing_cookie_and_rejecting_tld_cookies() {
        let jar = Arc::new(VlcHttpCookieJar::new());
        let ctx = AuthStorageContext::new(true, Some(Arc::clone(&jar)));
        let mut storage = AuthStorage::new(Some(&ctx));

        let params = ConnectionParams::from_host_and_path("stream.example.org", "/live/seg.ts");
        storage.add_cookie("auth=v1; Path=/live", &params);
        storage.add_cookie("auth=v2; Path=/live", &params);
        assert_eq!(storage.get_cookie(&params, true), "auth=v2");
        assert_eq!(jar.len(), 1);

        // Top-level domain cookie without a dot must be rejected like VLC's cookie jar.
        storage.add_cookie("bad=1; Domain=org; Path=/", &params);
        assert_eq!(jar.len(), 1);
    }
}
