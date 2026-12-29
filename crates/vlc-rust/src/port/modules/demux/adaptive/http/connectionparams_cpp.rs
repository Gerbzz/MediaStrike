//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/http/ConnectionParams.cpp`
//! (and its matching header declarations in `ConnectionParams.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2016 - VideoLAN and VLC Authors.
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later)
//! / GNU General Public License (GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

use std::fmt::Write as _;

/// HTTP request status reported by adaptive transport operations
/// (`adaptive::http::RequestStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RequestStatus {
    Success,
    Redirection,
    Unauthorized,
    NotFound,
    GenericError,
}

/// Backend preference interface used to force fallback on regular access
/// through the hybrid connection factory (`adaptive::http::BackendPrefInterface`).
pub trait BackendPrefInterface {
    fn uses_access(&self) -> bool;
    fn set_use_access(&mut self, use_access: bool);
}

/// Parsed connection parameters for an adaptive HTTP/HTTPS or local URI
/// (`adaptive::http::ConnectionParams`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ConnectionParams {
    uri: String,
    scheme: String,
    hostname: String,
    path: String,
    port: u16,
    use_access: bool,
}

impl BackendPrefInterface for ConnectionParams {
    fn uses_access(&self) -> bool {
        self.use_access
    }

    fn set_use_access(&mut self, use_access: bool) {
        self.use_access = use_access;
    }
}

impl From<&str> for ConnectionParams {
    fn from(uri: &str) -> Self {
        Self::from_uri(uri)
    }
}

impl From<String> for ConnectionParams {
    fn from(uri: String) -> Self {
        Self::from_uri(uri)
    }
}

impl ConnectionParams {
    /// Creates an empty `ConnectionParams` (`ConnectionParams::ConnectionParams()`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates and parses `ConnectionParams` from a URI string
    /// (`ConnectionParams::ConnectionParams(const std::string &uri)`).
    pub fn from_uri(uri: impl Into<String>) -> Self {
        let mut params = Self {
            uri: uri.into(),
            ..Self::default()
        };
        params.parse();
        params
    }

    /// Returns the full URI (`ConnectionParams::getUrl`).
    pub fn get_url(&self) -> &str {
        &self.uri
    }

    /// Returns the lowercased URI scheme (`ConnectionParams::getScheme`).
    pub fn get_scheme(&self) -> &str {
        &self.scheme
    }

    /// Returns the parsed hostname (`ConnectionParams::getHostname`).
    pub fn get_hostname(&self) -> &str {
        &self.hostname
    }

    /// Returns the parsed path including query string if present (`ConnectionParams::getPath`).
    pub fn get_path(&self) -> &str {
        &self.path
    }

    /// Updates the path component and recomposes the full URI (`ConnectionParams::setPath`).
    pub fn set_path(&mut self, new_path: &str) {
        let mut composed = String::new();

        if !self.scheme.is_empty() {
            composed.push_str(&self.scheme);
            composed.push(':');
        }

        if !self.hostname.is_empty() {
            composed.push_str("//");

            let port_to_emit = if (self.port != 80 && self.scheme == "http")
                || (self.port != 443 && self.scheme == "https")
            {
                self.port
            } else {
                0
            };

            if self.hostname.contains(':') {
                composed.push('[');
                composed.push_str(&self.hostname);
                composed.push(']');
            } else {
                composed.push_str(&self.hostname);
            }

            if port_to_emit != 0 {
                let _ = write!(composed, ":{port_to_emit}");
            }
        }

        composed.push_str(new_path);

        self.path = new_path.to_owned();
        self.uri = composed;
    }

    /// Returns the resolved TCP port (`ConnectionParams::getPort`).
    pub fn get_port(&self) -> u16 {
        self.port
    }

    /// Returns `true` when the scheme is neither `"http"` nor `"https"` (`ConnectionParams::isLocal`).
    pub fn is_local(&self) -> bool {
        self.scheme != "http" && self.scheme != "https"
    }

    /// Returns whether regular VLC access fallback is preferred (`BackendPrefInterface::usesAccess`).
    pub fn uses_access(&self) -> bool {
        self.use_access
    }

    /// Sets whether regular VLC access fallback is preferred (`BackendPrefInterface::setUseAccess`).
    pub fn set_use_access(&mut self, use_access: bool) {
        self.use_access = use_access;
    }

    /// Parses `self.uri` following `vlc_UrlParse` semantics (`ConnectionParams::parse`).
    fn parse(&mut self) {
        let parsed = parse_vlc_url(&self.uri);

        if let Some(protocol) = parsed.protocol {
            self.scheme = protocol.to_ascii_lowercase();
        }
        if let Some(path) = parsed.path {
            self.path = path;
        }
        if let Some(option) = parsed.option {
            self.path.push('?');
            self.path.push_str(&option);
        }

        self.port = if parsed.port != 0 {
            parsed.port
        } else if self.scheme == "https" {
            443
        } else {
            80
        };

        if let Some(host) = parsed.host {
            self.hostname = host;
        }
    }
}

#[derive(Default)]
struct ParsedVlcUrl {
    protocol: Option<String>,
    host: Option<String>,
    port: u16,
    path: Option<String>,
    option: Option<String>,
}

const URI_HEX: &[u8; 16] = b"0123456789ABCDEF";

fn is_uri_alnum(b: u8) -> bool {
    b.is_ascii_lowercase() || b.is_ascii_uppercase() || b.is_ascii_digit()
}

fn is_uri_safe(b: u8) -> bool {
    is_uri_alnum(b) || matches!(b, b'-' | b'.' | b'_' | b'~')
}

fn is_uri_subdelim(b: u8) -> bool {
    matches!(
        b,
        b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b';' | b'='
    )
}

fn is_uri_hex(b: u8) -> bool {
    b.is_ascii_hexdigit()
}

fn hex_to_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Converts a UTF-8 IRI string into an ASCII-safe URI by percent-encoding
/// non-ASCII bytes (`vlc_iri2uri` in `src/text/url.c`).
fn iri_to_uri(iri: &str) -> String {
    let mut out = String::with_capacity(iri.len());
    for &b in iri.as_bytes() {
        if b < 128 {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(URI_HEX[(b >> 4) as usize] as char);
            out.push(URI_HEX[(b & 0x0f) as usize] as char);
        }
    }
    out
}

/// Validates a URI component against RFC 3986 unreserved/sub-delim/percent-encoded
/// characters plus `extras` (`vlc_uri_component_validate` in `src/text/url.c`).
fn validate_uri_component(s: &str, extras: &[u8]) -> bool {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if is_uri_safe(b) || is_uri_subdelim(b) || extras.contains(&b) {
            i += 1;
            continue;
        }
        if b == b'%' && i + 2 < bytes.len() && is_uri_hex(bytes[i + 1]) && is_uri_hex(bytes[i + 2])
        {
            i += 3;
            continue;
        }
        return false;
    }
    true
}

/// Percent-decodes a URI component (`vlc_uri_decode` in `src/text/url.c`).
fn decode_uri_component(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_to_nibble(bytes[i + 1])?;
            let lo = hex_to_nibble(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Pure-Rust equivalent of `vlc_UrlParse` (`src/text/url.c`) for the fields
/// consumed by `ConnectionParams::parse`.
fn parse_vlc_url(input: &str) -> ParsedVlcUrl {
    let mut parsed = ParsedVlcUrl::default();
    let ascii = iri_to_uri(input);
    let bytes = ascii.as_bytes();

    // 1. URI scheme
    let mut pos = 0;
    while pos < bytes.len()
        && (is_uri_alnum(bytes[pos]) || matches!(bytes[pos], b'+' | b'-' | b'.'))
    {
        pos += 1;
    }
    let mut cur = if pos < bytes.len() && bytes[pos] == b':' {
        parsed.protocol = Some(ascii[..pos].to_owned());
        &ascii[pos + 1..]
    } else {
        ascii.as_str()
    };

    // 2. Fragment (stripped, unused by ConnectionParams)
    if let Some(frag_idx) = cur.find('#') {
        cur = &cur[..frag_idx];
    }

    // 3. Query parameters
    if let Some(q_idx) = cur.find('?') {
        let opt = &cur[q_idx + 1..];
        cur = &cur[..q_idx];
        if !validate_uri_component(opt, b":@/?") {
            return parsed;
        }
        parsed.option = Some(opt.to_owned());
    }

    // 4. Authority + Path
    if let Some(after_slashes) = cur.strip_prefix("//") {
        let (authority, raw_path) = match after_slashes.find('/') {
            Some(slash_idx) => (&after_slashes[..slash_idx], Some(&after_slashes[slash_idx..])),
            None => (after_slashes, None),
        };
        parsed.path = raw_path.map(str::to_owned);

        let host_port = match authority.rfind('@') {
            Some(at_idx) => &authority[at_idx + 1..],
            None => authority,
        };

        let (raw_host, port_str) = match host_port
            .starts_with('[')
            .then(|| host_port.rfind(']'))
            .flatten()
        {
            Some(end_bracket) => {
                let inner = &host_port[1..end_bracket];
                let rest = &host_port[end_bracket + 1..];
                (Some(inner.to_owned()), rest.strip_prefix(':'))
            }
            None => {
                let (h, p) = match host_port.find(':') {
                    Some(colon) => (&host_port[..colon], Some(&host_port[colon + 1..])),
                    None => (host_port, None),
                };
                (decode_uri_component(h), p)
            }
        };

        if let Some(h) = raw_host {
            if validate_uri_component(&h, b":") {
                parsed.host = Some(h);
            }
        }

        if let Some(p_str) = port_str {
            if !p_str.is_empty() && p_str.bytes().all(|b| b.is_ascii_digit()) {
                if let Ok(port_val) = p_str.parse::<u32>() {
                    parsed.port = port_val as u16;
                }
            }
        }
    } else {
        parsed.path = Some(cur.to_owned());
    }

    // 5. Path validation (vlc_UrlParse)
    if let Some(ref p) = parsed.path {
        if !validate_uri_component(p, b"/@:[]") {
            parsed.path = None;
        }
    }

    parsed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_http_https_defaults_and_query() {
        let p_http = ConnectionParams::from_uri("HTTP://Example.COM/live/master.mpd?token=abc#frag");
        assert_eq!(p_http.get_scheme(), "http");
        assert_eq!(p_http.get_hostname(), "Example.COM");
        assert_eq!(p_http.get_path(), "/live/master.mpd?token=abc");
        assert_eq!(p_http.get_port(), 80);
        assert!(!p_http.is_local());

        let p_https = ConnectionParams::from_uri("https://cdn.example.org/stream/index.m3u8");
        assert_eq!(p_https.get_scheme(), "https");
        assert_eq!(p_https.get_hostname(), "cdn.example.org");
        assert_eq!(p_https.get_path(), "/stream/index.m3u8");
        assert_eq!(p_https.get_port(), 443);
        assert!(!p_https.is_local());
    }

    #[test]
    fn set_path_omits_default_ports_and_preserves_custom_ports() {
        let mut p1 = ConnectionParams::from_uri("http://example.com:80/a/init.mp4?old=1");
        p1.set_path("/a/seg-01.m4s");
        assert_eq!(p1.get_path(), "/a/seg-01.m4s");
        assert_eq!(p1.get_url(), "http://example.com/a/seg-01.m4s");

        let mut p2 = ConnectionParams::from_uri("https://[::1]:8443/manifest.mpd");
        assert_eq!(p2.get_hostname(), "::1");
        assert_eq!(p2.get_port(), 8443);
        p2.set_path("/media/seg-02.m4s");
        assert_eq!(p2.get_url(), "https://[::1]:8443/media/seg-02.m4s");

        let mut p3 = ConnectionParams::from_uri("http://user:pass@example.com:8080/old");
        p3.set_path("/new");
        assert_eq!(p3.get_url(), "http://example.com:8080/new");
    }

    #[test]
    fn local_scheme_and_access_preference() {
        let mut local = ConnectionParams::from_uri("file:///var/media/playlist.m3u8");
        assert!(local.is_local());
        assert_eq!(local.get_scheme(), "file");
        assert_eq!(local.get_hostname(), "");
        assert_eq!(local.get_path(), "/var/media/playlist.m3u8");
        assert!(!local.uses_access());

        local.set_use_access(true);
        assert!(local.uses_access());

        local.set_path("/var/media/segment1.ts");
        assert_eq!(local.get_url(), "file:/var/media/segment1.ts");
    }
}
