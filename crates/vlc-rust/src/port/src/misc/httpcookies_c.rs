//! Pure-Rust port of `videolan/vlc` `src/misc/httpcookies.c` (HTTP cookie utilities).
//!
//! Upstream provenance:
//! - File: `src/misc/httpcookies.c` (and `include/vlc_http.h`)
//! - Copyright (C) 2014 VLC authors and VideoLAN
//! - Author: Antti Ajanki <antti.ajanki@iki.fi>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;
use std::sync::Mutex;

/// Parsed HTTP cookie entry (`http_cookie_t`).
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
#[derive(Debug, Default)]
pub struct VlcHttpCookieJar {
    cookies: Mutex<Vec<HttpCookie>>,
}

#[allow(non_camel_case_types)]
pub type vlc_http_cookie_jar_t = VlcHttpCookieJar;

impl VlcHttpCookieJar {
    /// Creates an empty cookie jar (`vlc_http_cookies_new`).
    pub fn new() -> Self {
        Self {
            cookies: Mutex::new(Vec::new()),
        }
    }

    /// Parses a `Set-Cookie` header value and stores it in the jar if valid for `(host, path)`.
    pub fn store(&self, cookies: &str, host: &str, path: &str) -> bool {
        let Some(cookie) = cookie_parse(cookies, host, path) else {
            return false;
        };

        // Check if a cookie from host should be added to the cookie jar.
        // Prevents top-level domains (without '.') and mismatched domains.
        if !cookie.domain.contains('.') || !cookie_domain_matches(&cookie, host) {
            return false;
        }

        let mut guard = self
            .cookies
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if let Some(pos) = guard.iter().position(|iter| {
            cookie.domain.eq_ignore_ascii_case(&iter.domain)
                && cookie.path == iter.path
                && cookie.name == iter.name
        }) {
            // Remove previous value for this cookie.
            guard.remove(pos);
        }

        guard.push(cookie);
        true
    }

    /// Returns semicolon-separated `NAME=VALUE` pairs matching `(secure, host, path)`,
    /// or `None` if no stored cookies match.
    pub fn fetch(&self, secure: bool, host: &str, path: &str) -> Option<String> {
        let guard = self
            .cookies
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let mut buf = String::new();
        let mut any = false;

        for cookie in guard.iter() {
            if cookie_should_be_sent(cookie, secure, host, path) {
                if any {
                    buf.push_str("; ");
                }
                buf.push_str(&cookie.name);
                buf.push('=');
                if let Some(val) = &cookie.value {
                    buf.push_str(val);
                }
                any = true;
            }
        }

        if any { Some(buf) } else { None }
    }

    /// Returns the number of cookies currently stored in the jar.
    pub fn len(&self) -> usize {
        self.cookies
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .len()
    }

    /// Returns `true` if the jar contains no cookies.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Removes all cookies from the jar.
    pub fn clear(&self) {
        self.cookies
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clear();
    }
}

/// Allocates and initializes a new cookie jar (`vlc_http_cookies_new`).
pub fn vlc_http_cookies_new() -> VlcHttpCookieJar {
    VlcHttpCookieJar::new()
}

/// Destroys a cookie jar (`vlc_http_cookies_destroy`).
pub fn vlc_http_cookies_destroy(_jar: VlcHttpCookieJar) {}

/// Parses an incoming `Set-Cookie` header value and appends the cookie to `jar` if appropriate.
pub fn vlc_http_cookies_store(
    jar: &VlcHttpCookieJar,
    cookies: &str,
    host: &str,
    path: &str,
) -> bool {
    jar.store(cookies, host, path)
}

/// Returns semicolon-separated `NAME=VALUE` pairs matching the given request parameters.
pub fn vlc_http_cookies_fetch(
    jar: &VlcHttpCookieJar,
    secure: bool,
    host: &str,
    path: &str,
) -> Option<String> {
    jar.fetch(secure, host, path)
}

fn cookie_get_attribute_value(cookie: &str, attr: &str) -> Option<String> {
    let attr_bytes = attr.as_bytes();
    let mut rest = cookie;
    while let Some(semi) = rest.find(';') {
        // Skip ';' and leading ASCII spaces.
        rest = rest[semi + 1..].trim_start_matches(' ');
        let rest_bytes = rest.as_bytes();

        if rest_bytes.len() > attr_bytes.len()
            && rest_bytes[..attr_bytes.len()].eq_ignore_ascii_case(attr_bytes)
            && rest_bytes[attr_bytes.len()] == b'='
        {
            let after_eq = &rest[attr_bytes.len() + 1..];
            let value_len = after_eq.find(';').unwrap_or(after_eq.len());
            return Some(after_eq[..value_len].to_owned());
        }
    }
    None
}

fn cookie_has_attribute(cookie: &str, attr: &str) -> bool {
    let attr_bytes = attr.as_bytes();
    let mut rest = cookie;
    while let Some(semi) = rest.find(';') {
        // Skip ';' and leading ASCII spaces.
        rest = rest[semi + 1..].trim_start_matches(' ');
        let rest_bytes = rest.as_bytes();

        if rest_bytes.len() >= attr_bytes.len()
            && rest_bytes[..attr_bytes.len()].eq_ignore_ascii_case(attr_bytes)
            && matches!(rest_bytes.get(attr_bytes.len()), None | Some(b'=') | Some(b';'))
        {
            return true;
        }
    }
    false
}

/// Gets the domain where the cookie is stored, stripping leading dots.
fn cookie_get_domain(cookie: &str) -> Option<String> {
    let domain = cookie_get_attribute_value(cookie, "domain")?;
    if domain.starts_with('.') {
        Some(domain.trim_start_matches('.').to_owned())
    } else {
        Some(domain)
    }
}

fn cookie_domain_matches(cookie: &HttpCookie, host: &str) -> bool {
    // Note: upstream TODO notes punycode conversion before comparing.
    if cookie.domain.eq_ignore_ascii_case(host) {
        return true;
    } else if cookie.host_only {
        return false;
    }

    let host_bytes = host.as_bytes();
    let domain_bytes = cookie.domain.as_bytes();
    let mut is_suffix = false;
    let mut has_dot_before_suffix = false;

    if host_bytes.len() > domain_bytes.len() {
        let i = host_bytes.len() - domain_bytes.len();
        is_suffix = host_bytes[i..].eq_ignore_ascii_case(domain_bytes);
        has_dot_before_suffix = host_bytes[i - 1] == b'.';
    }

    let host_is_ipv4 = host.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    let host_is_ipv6 = host.as_bytes().contains(&b':');
    is_suffix && has_dot_before_suffix && !(host_is_ipv4 || host_is_ipv6)
}

fn cookie_get_path(cookie: &str) -> Option<String> {
    cookie_get_attribute_value(cookie, "path")
}

fn cookie_path_matches(cookie: &HttpCookie, uripath: &str) -> bool {
    if cookie.path == uripath {
        return true;
    }

    let path_bytes = uripath.as_bytes();
    let prefix_bytes = cookie.path.as_bytes();
    let prefix_len = prefix_bytes.len();

    path_bytes.len() > prefix_len
        && path_bytes.starts_with(prefix_bytes)
        && ((prefix_len > 0 && path_bytes[prefix_len - 1] == b'/')
            || path_bytes[prefix_len] == b'/')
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
        None | Some(0) => "/".to_owned(),
        Some(idx) => without_query[..idx].to_owned(),
    }
}

fn cookie_parse(value: &str, host: &str, path: &str) -> Option<HttpCookie> {
    let name_value_part = value.split(';').next().unwrap_or(value);
    let (name, cookie_value) = match name_value_part.split_once('=') {
        Some((n, v)) => (n.to_owned(), Some(v.to_owned())),
        None => (name_value_part.to_owned(), None),
    };

    // Cookie name is a token; it cannot be empty.
    if name.is_empty() {
        return None;
    }

    let (domain, host_only) = match cookie_get_domain(value) {
        Some(d) => (d, false),
        None => (host.to_owned(), true),
    };

    let cookie_path = cookie_get_path(value).unwrap_or_else(|| cookie_default_path(path));
    let secure = cookie_has_attribute(value, "secure");

    Some(HttpCookie {
        name,
        value: cookie_value,
        domain,
        path: cookie_path,
        host_only,
        secure,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_fetch_and_replace() {
        let jar = vlc_http_cookies_new();
        assert_eq!(vlc_http_cookies_fetch(&jar, false, "example.com", "/"), None);

        assert!(vlc_http_cookies_store(
            &jar,
            "foo=bar; path=/app; domain=.example.com",
            "sub.example.com",
            "/app/index.html"
        ));
        assert_eq!(
            vlc_http_cookies_fetch(&jar, false, "other.example.com", "/app/page"),
            Some("foo=bar".to_owned())
        );
        assert_eq!(
            vlc_http_cookies_fetch(&jar, false, "other.example.com", "/apple"),
            None
        );

        // Replacing same (domain, path, name) updates the stored value without duplicating.
        assert!(vlc_http_cookies_store(
            &jar,
            "foo=baz; path=/app; domain=Example.COM",
            "sub.example.com",
            "/app/index.html"
        ));
        assert_eq!(jar.len(), 1);
        assert_eq!(
            vlc_http_cookies_fetch(&jar, false, "example.com", "/app"),
            Some("foo=baz".to_owned())
        );
    }

    #[test]
    fn host_only_and_secure_flags() {
        let jar = vlc_http_cookies_new();
        assert!(vlc_http_cookies_store(
            &jar,
            "sid=123; Secure; HttpOnly",
            "api.example.com",
            "/v1/items?page=2"
        ));

        // Secure cookie should not be sent over non-secure connections.
        assert_eq!(
            vlc_http_cookies_fetch(&jar, false, "api.example.com", "/v1/other"),
            None
        );
        // Host-only cookie matches exact host (case-insensitively) and default path "/v1".
        assert_eq!(
            vlc_http_cookies_fetch(&jar, true, "API.EXAMPLE.COM", "/v1/other"),
            Some("sid=123".to_owned())
        );
        // Host-only cookie must not match subdomains.
        assert_eq!(
            vlc_http_cookies_fetch(&jar, true, "sub.api.example.com", "/v1/other"),
            None
        );
    }

    #[test]
    fn rejects_invalid_domains_and_empty_names() {
        let jar = vlc_http_cookies_new();
        // Empty cookie name is rejected.
        assert!(!vlc_http_cookies_store(
            &jar,
            "=novalue; domain=example.com",
            "example.com",
            "/"
        ));
        // Top-level domain without dot is rejected.
        assert!(!vlc_http_cookies_store(
            &jar,
            "a=b; domain=.com",
            "example.com",
            "/"
        ));
        // Domain mismatch is rejected.
        assert!(!vlc_http_cookies_store(
            &jar,
            "a=b; domain=other.com",
            "example.com",
            "/"
        ));
        // IP address subdomain matching is rejected.
        assert!(vlc_http_cookies_store(
            &jar,
            "ip=1; domain=1.1",
            "1.1",
            "/"
        ));
        assert_eq!(
            vlc_http_cookies_fetch(&jar, false, "192.168.1.1", "/"),
            None
        );
        assert_eq!(
            vlc_http_cookies_fetch(&jar, false, "1.1", "/"),
            Some("ip=1".to_owned())
        );
    }

    #[test]
    fn default_path_and_valueless_cookie() {
        assert_eq!(cookie_default_path("relative"), "/");
        assert_eq!(cookie_default_path("/"), "/");
        assert_eq!(cookie_default_path("/single"), "/");
        assert_eq!(cookie_default_path("/a/b/c?x=1/2"), "/a/b");

        let jar = vlc_http_cookies_new();
        assert!(vlc_http_cookies_store(&jar, "flag", "example.org", "/dir/file"));
        assert_eq!(
            vlc_http_cookies_fetch(&jar, false, "example.org", "/dir/other"),
            Some("flag=".to_owned())
        );
        vlc_http_cookies_destroy(jar);
    }
}
