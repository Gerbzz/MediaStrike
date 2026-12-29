//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/http/AuthStorage.hpp`
//! (and its associated `AuthStorage.cpp` / RFC 6265 cookie-jar contract).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2017 - VideoLabs and VideoLAN Authors
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later)
//! or GNU General Public License (GPL-2.0-or-later), as distributed by VideoLAN.

use crate::prelude::*;
use std::sync::{Arc, Mutex};

/// Default cookie forwarding variable name (`"http-forward-cookies"`).
pub const HTTP_FORWARD_COOKIES_VAR: &str = "http-forward-cookies";

/// Default cookie jar variable name (`"http-cookies"`).
pub const HTTP_COOKIES_VAR: &str = "http-cookies";

/// Minimal connection parameters (`adaptive::http::ConnectionParams`) required
/// by [`AuthStorage`] to scope HTTP cookies by hostname and request path.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConnectionParams {
    uri: String,
    scheme: String,
    hostname: String,
    path: String,
    port: u16,
}

impl ConnectionParams {
    /// Creates empty connection parameters.
    pub fn empty() -> Self {
        Self::default()
    }

    /// Parses a URL string into scheme, hostname, port, and path components.
    pub fn new(uri: impl Into<String>) -> Self {
        let uri = uri.into();
        let mut params = Self {
            uri,
            scheme: String::new(),
            hostname: String::new(),
            path: "/".to_owned(),
            port: 0,
        };
        params.parse();
        params
    }

    /// Constructs connection parameters directly from a hostname and path.
    pub fn from_host_path(hostname: impl Into<String>, path: impl Into<String>) -> Self {
        let hostname = hostname.into();
        let mut path = path.into();
        if path.is_empty() {
            path = "/".to_owned();
        }
        Self {
            uri: format!("http://{hostname}{path}"),
            scheme: "http".to_owned(),
            hostname,
            path,
            port: 80,
        }
    }

    fn parse(&mut self) {
        let mut rest = self.uri.as_str();
        if let Some(idx) = rest.find("://") {
            self.scheme = rest[..idx].to_ascii_lowercase();
            rest = &rest[idx + 3..];
        }

        let (authority, path_part) = match rest.find('/') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, "/"),
        };

        self.path = match path_part.find(['?', '#']) {
            Some(idx) if idx == 0 => "/".to_owned(),
            Some(idx) => path_part[..idx].to_owned(),
            None => path_part.to_owned(),
        };

        let host_port = match authority.rfind('@') {
            Some(idx) => &authority[idx + 1..],
            None => authority,
        };

        if let Some(stripped) = host_port.strip_prefix('[') {
            if let Some(end_bracket) = stripped.find(']') {
                self.hostname = stripped[..end_bracket].to_owned();
                let after = &stripped[end_bracket + 1..];
                if let Some(port_str) = after.strip_prefix(':') {
                    self.port = port_str.parse::<u16>().unwrap_or(0);
                }
            } else {
                self.hostname = host_port.to_owned();
            }
        } else if let Some(colon_idx) = host_port.rfind(':') {
            if let Ok(port) = host_port[colon_idx + 1..].parse::<u16>() {
                self.hostname = host_port[..colon_idx].to_owned();
                self.port = port;
            } else {
                self.hostname = host_port.to_owned();
            }
        } else {
            self.hostname = host_port.to_owned();
        }

        if self.port == 0 {
            self.port = match self.scheme.as_str() {
                "https" => 443,
                "http" => 80,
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
}

/// A single RFC 6265 HTTP cookie stored in [`VlcHttpCookieJar`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcHttpCookie {
    pub name: String,
    pub value: String,
    pub domain: String,
    pub path: String,
    pub host_only: bool,
    pub secure: bool,
    pub http_only: bool,
}

/// Pure-Rust representation of VLC's `vlc_http_cookie_jar_t` (RFC 6265).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcHttpCookieJar {
    cookies: Vec<VlcHttpCookie>,
}

/// C-name compatibility alias for `vlc_http_cookie_jar_t`.
pub type vlc_http_cookie_jar_t = VlcHttpCookieJar;

impl VlcHttpCookieJar {
    /// Creates an empty cookie jar (`vlc_http_cookies_new`).
    pub fn new() -> Self {
        Self {
            cookies: Vec::new(),
        }
    }

    /// Returns the number of cookies currently stored.
    pub fn len(&self) -> usize {
        self.cookies.len()
    }

    /// Returns `true` if the jar contains no cookies.
    pub fn is_empty(&self) -> bool {
        self.cookies.is_empty()
    }

    /// Removes all cookies from the jar.
    pub fn clear(&mut self) {
        self.cookies.clear();
    }

    /// Returns a slice of stored cookies for inspection.
    pub fn cookies(&self) -> &[VlcHttpCookie] {
        &self.cookies
    }

    /// Parses a `Set-Cookie` header value and stores or updates the cookie
    /// for `(host, request_path)` (`vlc_http_cookies_store`).
    pub fn store(&mut self, cookie_header: &str, host: &str, request_path: &str) -> bool {
        let host_lc = host.trim().to_ascii_lowercase();
        if host_lc.is_empty() {
            return false;
        }

        let mut parts = cookie_header.split(';');
        let Some(name_value) = parts.next() else {
            return false;
        };
        let Some(eq_idx) = name_value.find('=') else {
            return false;
        };

        let name = name_value[..eq_idx].trim();
        let value = name_value[eq_idx + 1..].trim();
        if name.is_empty() {
            return false;
        }

        let mut domain = host_lc.clone();
        let mut host_only = true;
        let mut path = default_cookie_path(request_path);
        let mut secure = false;
        let mut http_only = false;
        let mut expired = false;

        for attr in parts {
            let attr = attr.trim();
            if attr.is_empty() {
                continue;
            }
            if let Some(eq) = attr.find('=') {
                let attr_name = attr[..eq].trim().to_ascii_lowercase();
                let attr_val = attr[eq + 1..].trim();
                match attr_name.as_str() {
                    "domain" => {
                        let dom = attr_val.trim_start_matches('.').to_ascii_lowercase();
                        if dom.is_empty() || !domain_matches(&host_lc, &dom) {
                            return false;
                        }
                        domain = dom;
                        host_only = false;
                    }
                    "path" => {
                        if attr_val.starts_with('/') {
                            path = attr_val.to_owned();
                        } else {
                            path = default_cookie_path(request_path);
                        }
                    }
                    "max-age" => {
                        if let Ok(secs) = attr_val.parse::<i64>() {
                            if secs <= 0 {
                                expired = true;
                            }
                        }
                    }
                    _ => {}
                }
            } else {
                match attr.to_ascii_lowercase().as_str() {
                    "secure" => secure = true,
                    "httponly" => http_only = true,
                    _ => {}
                }
            }
        }

        self.cookies
            .retain(|c| !(c.name == name && c.domain == domain && c.path == path));

        if expired {
            return true;
        }

        self.cookies.push(VlcHttpCookie {
            name: name.to_owned(),
            value: value.to_owned(),
            domain,
            path,
            host_only,
            secure,
            http_only,
        });
        true
    }

    /// Returns a `"; "`-separated `NAME=VALUE` cookie header string matching
    /// `(secure, host, request_path)` (`vlc_http_cookies_fetch`).
    pub fn fetch(&self, secure: bool, host: &str, request_path: &str) -> String {
        let host_lc = host.trim().to_ascii_lowercase();
        if host_lc.is_empty() {
            return String::new();
        }
        let req_path = if request_path.is_empty() {
            "/"
        } else {
            request_path
        };

        let mut matched = Vec::new();
        for cookie in &self.cookies {
            if cookie.secure && !secure {
                continue;
            }
            let dom_ok = if cookie.host_only {
                host_lc == cookie.domain
            } else {
                domain_matches(&host_lc, &cookie.domain)
            };
            if !dom_ok || !path_matches(req_path, &cookie.path) {
                continue;
            }
            matched.push(format!("{}={}", cookie.name, cookie.value));
        }

        matched.join("; ")
    }
}

fn default_cookie_path(request_path: &str) -> String {
    if !request_path.starts_with('/') {
        return "/".to_owned();
    }
    let path_only = match request_path.find(['?', '#']) {
        Some(idx) => &request_path[..idx],
        None => request_path,
    };
    match path_only.rfind('/') {
        Some(0) | None => "/".to_owned(),
        Some(idx) => path_only[..idx].to_owned(),
    }
}

fn domain_matches(host: &str, domain: &str) -> bool {
    if host == domain {
        return true;
    }
    if host.len() <= domain.len() {
        return false;
    }
    // RFC 6265: suffix match requires a '.' label boundary and non-IP host.
    let is_ipv4 = host.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    if is_ipv4 || host.contains(':') {
        return false;
    }
    host.ends_with(domain) && host.as_bytes()[host.len() - domain.len() - 1] == b'.'
}

fn path_matches(request_path: &str, cookie_path: &str) -> bool {
    if request_path == cookie_path {
        return true;
    }
    if !request_path.starts_with(cookie_path) {
        return false;
    }
    cookie_path.ends_with('/')
        || request_path.as_bytes().get(cookie_path.len()) == Some(&b'/')
}

/// Adaptive HTTP authentication & cookie storage (`adaptive::http::AuthStorage`).
#[derive(Debug, Clone, Default)]
pub struct AuthStorage {
    p_cookies_jar: Option<Arc<Mutex<VlcHttpCookieJar>>>,
}

impl AuthStorage {
    /// Constructs an `AuthStorage`, mirroring `AuthStorage(vlc_object_t *p_obj)`:
    /// attaches `jar` only when `forward_cookies` (`"http-forward-cookies"`) is enabled.
    pub fn new(forward_cookies: bool, jar: Option<Arc<Mutex<VlcHttpCookieJar>>>) -> Self {
        let p_cookies_jar = if forward_cookies { jar } else { None };
        Self { p_cookies_jar }
    }

    /// Constructs an `AuthStorage` using `VlcMeta` configuration flags.
    pub fn from_meta(meta: &VlcMeta, jar: Option<Arc<Mutex<VlcHttpCookieJar>>>) -> Self {
        let forward_cookies = meta
            .get(HTTP_FORWARD_COOKIES_VAR)
            .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
            .unwrap_or(false);
        Self::new(forward_cookies, jar)
    }

    /// Stores a `Set-Cookie` header value scoped to `params` (`AuthStorage::addCookie`).
    pub fn add_cookie(&self, cookie: &str, params: &ConnectionParams) {
        let Some(jar) = &self.p_cookies_jar else {
            return;
        };
        if let Ok(mut guard) = jar.lock() {
            guard.store(cookie, params.get_hostname(), params.get_path());
        }
    }

    /// Fetches matching cookies as a `Cookie` header value (`AuthStorage::getCookie`).
    pub fn get_cookie(&self, params: &ConnectionParams, secure: bool) -> String {
        let Some(jar) = &self.p_cookies_jar else {
            return String::new();
        };
        match jar.lock() {
            Ok(guard) => guard.fetch(secure, params.get_hostname(), params.get_path()),
            Err(_) => String::new(),
        }
    }

    /// Returns a reference to the underlying cookie jar (`AuthStorage::getJar`).
    pub fn get_jar(&self) -> Option<&Arc<Mutex<VlcHttpCookieJar>>> {
        self.p_cookies_jar.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_forwarding_drops_jar_and_noops() {
        let jar = Arc::new(Mutex::new(VlcHttpCookieJar::new()));
        let storage = AuthStorage::new(false, Some(Arc::clone(&jar)));
        assert!(storage.get_jar().is_none());

        let params = ConnectionParams::new("https://cdn.example.com/live/master.m3u8");
        storage.add_cookie("session=abc123; Path=/live", &params);
        assert_eq!(storage.get_cookie(&params, true), "");
        assert!(jar.lock().expect("lock").is_empty());
    }

    #[test]
    fn add_and_fetch_cookie_respects_domain_path_and_secure() {
        let jar = Arc::new(Mutex::new(VlcHttpCookieJar::new()));
        let mut meta = VlcMeta::new();
        meta.set(HTTP_FORWARD_COOKIES_VAR, "true");
        let storage = AuthStorage::from_meta(&meta, Some(Arc::clone(&jar)));
        assert!(storage.get_jar().is_some());

        let login = ConnectionParams::new("https://media.example.com/vod/seg1.m4s");
        storage.add_cookie(
            "token=xyz; Domain=example.com; Path=/vod; Secure; HttpOnly",
            &login,
        );

        let sub = ConnectionParams::new("https://edge.example.com/vod/seg2.m4s");
        assert_eq!(storage.get_cookie(&sub, false), "");
        assert_eq!(storage.get_cookie(&sub, true), "token=xyz");

        let other_path = ConnectionParams::new("https://edge.example.com/other/seg2.m4s");
        assert_eq!(storage.get_cookie(&other_path, true), "");
    }

    #[test]
    fn cookie_overwrite_and_max_age_zero_expiry() {
        let jar = Arc::new(Mutex::new(VlcHttpCookieJar::new()));
        let storage = AuthStorage::new(true, Some(Arc::clone(&jar)));
        let params = ConnectionParams::from_host_path("stream.local", "/hls/index.m3u8");

        storage.add_cookie("sid=v1; Path=/hls", &params);
        storage.add_cookie("sid=v2; Path=/hls", &params);
        assert_eq!(storage.get_cookie(&params, false), "sid=v2");

        storage.add_cookie("sid=; Path=/hls; Max-Age=0", &params);
        assert_eq!(storage.get_cookie(&params, false), "");
    }
}
