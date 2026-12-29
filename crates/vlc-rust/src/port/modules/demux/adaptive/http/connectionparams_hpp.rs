//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/http/ConnectionParams.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/http/ConnectionParams.hpp` (Copyright (C) 2016 VideoLAN and VLC Authors)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later.
//!
//! Provides HTTP request status codes, the hybrid-connection backend preference
//! interface (`BackendPrefInterface`), and parsed `ConnectionParams` URI state for
//! adaptive streaming (`adaptive::http`).

use std::fmt;

use crate::prelude::*;

/// Outcome classification for an HTTP adaptive transport request
/// (`adaptive::http::RequestStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RequestStatus {
    Success,
    Redirection,
    Unauthorized,
    NotFound,
    GenericError,
}

impl RequestStatus {
    /// Returns `true` when the request completed with `RequestStatus::Success`.
    pub const fn is_success(self) -> bool {
        matches!(self, Self::Success)
    }
}

impl fmt::Display for RequestStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Success => "Success",
            Self::Redirection => "Redirection",
            Self::Unauthorized => "Unauthorized",
            Self::NotFound => "NotFound",
            Self::GenericError => "GenericError",
        };
        f.write_str(label)
    }
}

/// Interface to force fallback on regular VLC access through a hybrid
/// connection factory (`adaptive::http::BackendPrefInterface`).
pub trait BackendPrefInterface {
    /// Returns whether regular access fallback is requested (`usesAccess()`).
    fn uses_access(&self) -> bool;

    /// Sets whether regular access fallback should be used (`setUseAccess(bool)`).
    fn set_use_access(&mut self, use_access: bool);
}

/// Default concrete state backing `BackendPrefInterface`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct BackendPref {
    use_access: bool,
}

impl BackendPref {
    /// Creates a new `BackendPref` with `use_access` initialized to `false`.
    pub const fn new() -> Self {
        Self { use_access: false }
    }
}

impl BackendPrefInterface for BackendPref {
    fn uses_access(&self) -> bool {
        self.use_access
    }

    fn set_use_access(&mut self, use_access: bool) {
        self.use_access = use_access;
    }
}

/// Parsed HTTP/local URI connection parameters for adaptive streaming
/// (`adaptive::http::ConnectionParams`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ConnectionParams {
    backend_pref: BackendPref,
    uri: String,
    scheme: String,
    hostname: String,
    path: String,
    port: u16,
}

impl Default for ConnectionParams {
    fn default() -> Self {
        Self::new()
    }
}

impl ConnectionParams {
    /// Constructs empty `ConnectionParams` (`ConnectionParams()`).
    pub fn new() -> Self {
        Self {
            backend_pref: BackendPref::new(),
            uri: String::new(),
            scheme: String::new(),
            hostname: String::new(),
            path: String::new(),
            port: 0,
        }
    }

    /// Constructs and parses `ConnectionParams` from a URI string
    /// (`ConnectionParams(const std::string &)`).
    pub fn from_uri(uri: impl Into<String>) -> Self {
        let mut params = Self {
            backend_pref: BackendPref::new(),
            uri: uri.into(),
            scheme: String::new(),
            hostname: String::new(),
            path: String::new(),
            port: 0,
        };
        params.parse();
        params
    }

    /// Returns the full URI string (`getUrl()`).
    pub fn url(&self) -> &str {
        &self.uri
    }

    /// Returns the lowercased URI scheme (`getScheme()`).
    pub fn scheme(&self) -> &str {
        &self.scheme
    }

    /// Returns the parsed hostname (`getHostname()`).
    pub fn hostname(&self) -> &str {
        &self.hostname
    }

    /// Returns the path and optional `?query` component (`getPath()`).
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Returns `true` when the scheme is neither `"http"` nor `"https"` (`isLocal()`).
    pub fn is_local(&self) -> bool {
        self.scheme != "http" && self.scheme != "https"
    }

    /// Replaces the path (and optional query) component and recomposes `uri` (`setPath()`).
    pub fn set_path(&mut self, path: impl AsRef<str>) {
        let new_path = path.as_ref();
        let mut composed = String::new();

        if !self.scheme.is_empty() {
            composed.push_str(&self.scheme);
            composed.push_str("://");
        }

        if !self.hostname.is_empty() {
            if self.hostname.contains(':') {
                composed.push('[');
                composed.push_str(&self.hostname);
                composed.push(']');
            } else {
                composed.push_str(&self.hostname);
            }

            if self.port != 0
                && ((self.port != 80 && self.scheme == "http")
                    || (self.port != 443 && self.scheme == "https"))
            {
                composed.push(':');
                composed.push_str(&self.port.to_string());
            }

            if !new_path.is_empty()
                && !new_path.starts_with('/')
                && !new_path.starts_with('?')
                && !new_path.starts_with('#')
            {
                composed.push('/');
            }
        }

        composed.push_str(new_path);

        self.path = new_path.to_owned();
        self.uri = composed;
    }

    /// Returns the resolved TCP port (`getPort()`).
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Returns whether regular access fallback is requested (`usesAccess()`).
    pub fn uses_access(&self) -> bool {
        self.backend_pref.uses_access()
    }

    /// Sets whether regular access fallback should be used (`setUseAccess(bool)`).
    pub fn set_use_access(&mut self, use_access: bool) {
        self.backend_pref.set_use_access(use_access);
    }

    fn parse(&mut self) {
        self.scheme.clear();
        self.hostname.clear();
        self.path.clear();

        let without_fragment = match self.uri.find('#') {
            Some(idx) => &self.uri[..idx],
            None => self.uri.as_str(),
        };

        let mut explicit_port: Option<u16> = None;

        if let Some((raw_scheme, rest)) = split_scheme(without_fragment) {
            self.scheme = raw_scheme.to_ascii_lowercase();

            if let Some(after_slashes) = rest.strip_prefix("//") {
                let auth_end = after_slashes.find(['/', '?']).unwrap_or(after_slashes.len());
                let authority = &after_slashes[..auth_end];
                let tail = &after_slashes[auth_end..];

                let host_port = match authority.rsplit_once('@') {
                    Some((_userinfo, hp)) => hp,
                    None => authority,
                };

                parse_host_port(host_port, &mut self.hostname, &mut explicit_port);
                self.path.push_str(tail);
            } else {
                self.path.push_str(rest);
            }
        } else {
            self.path.push_str(without_fragment);
        }

        self.port = match explicit_port {
            Some(p) if p != 0 => p,
            _ => {
                if self.scheme == "https" {
                    443
                } else {
                    80
                }
            }
        };
    }
}

impl BackendPrefInterface for ConnectionParams {
    fn uses_access(&self) -> bool {
        self.uses_access()
    }

    fn set_use_access(&mut self, use_access: bool) {
        self.set_use_access(use_access);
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

fn is_valid_scheme(candidate: &str) -> bool {
    let mut bytes = candidate.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}

fn split_scheme(input: &str) -> Option<(&str, &str)> {
    let colon = input.find(':')?;
    let candidate = &input[..colon];
    let rest = &input[colon + 1..];

    // Avoid treating Windows drive prefixes like `C:\foo` as a URI scheme.
    if candidate.len() == 1 && !rest.starts_with("//") {
        return None;
    }

    if is_valid_scheme(candidate) {
        Some((candidate, rest))
    } else {
        None
    }
}

fn parse_port_u16(port_str: &str) -> Option<u16> {
    if !port_str.is_empty() && port_str.bytes().all(|b| b.is_ascii_digit()) {
        port_str.parse::<u16>().ok()
    } else {
        None
    }
}

fn parse_host_port(host_port: &str, hostname: &mut String, explicit_port: &mut Option<u16>) {
    if host_port.is_empty() {
        return;
    }

    if let Some(after_open) = host_port.strip_prefix('[') {
        if let Some(close_idx) = after_open.find(']') {
            hostname.push_str(&after_open[..close_idx]);
            let remainder = &after_open[close_idx + 1..];
            if let Some(port_str) = remainder.strip_prefix(':') {
                if let Some(parsed) = parse_port_u16(port_str) {
                    *explicit_port = Some(parsed);
                }
            }
            return;
        }
    }

    if host_port.bytes().filter(|&b| b == b':').count() == 1 {
        if let Some((host, port_str)) = host_port.split_once(':') {
            hostname.push_str(host);
            if let Some(parsed) = parse_port_u16(port_str) {
                *explicit_port = Some(parsed);
            }
            return;
        }
    }

    hostname.push_str(host_port);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_https_url_with_explicit_port_and_query() {
        let params = ConnectionParams::from_uri(
            "HTTPS://user:secret@cdn.example.org:8443/live/manifest.mpd?token=abc#frag",
        );

        assert_eq!(params.scheme(), "https");
        assert_eq!(params.hostname(), "cdn.example.org");
        assert_eq!(params.port(), 8443);
        assert_eq!(params.path(), "/live/manifest.mpd?token=abc");
        assert!(!params.is_local());
        assert!(!params.uses_access());
    }

    #[test]
    fn defaults_ports_and_handles_ipv6_and_set_path() {
        let mut http_default = ConnectionParams::from_uri("http://example.com/a/init.mp4");
        assert_eq!(http_default.port(), 80);
        http_default.set_path("/b/seg-1.m4s?q=1");
        assert_eq!(http_default.path(), "/b/seg-1.m4s?q=1");
        assert_eq!(http_default.url(), "http://example.com/b/seg-1.m4s?q=1");

        let mut ipv6 = ConnectionParams::from_uri("https://[::1]:9443/init.mp4");
        assert_eq!(ipv6.hostname(), "::1");
        assert_eq!(ipv6.port(), 9443);
        ipv6.set_path("/media/seg.m4s");
        assert_eq!(ipv6.url(), "https://[::1]:9443/media/seg.m4s");

        let https_default = ConnectionParams::from_uri("https://example.com");
        assert_eq!(https_default.port(), 443);
        assert_eq!(https_default.path(), "");
    }

    #[test]
    fn handles_local_paths_and_file_uris() {
        let mut file_uri = ConnectionParams::from_uri("file:///media/stream.mpd");
        assert!(file_uri.is_local());
        assert_eq!(file_uri.scheme(), "file");
        assert_eq!(file_uri.hostname(), "");
        assert_eq!(file_uri.path(), "/media/stream.mpd");
        file_uri.set_path("/media/other.mpd");
        assert_eq!(file_uri.url(), "file:///media/other.mpd");

        let raw_path = ConnectionParams::from_uri("/var/tmp/playlist.m3u8");
        assert!(raw_path.is_local());
        assert_eq!(raw_path.scheme(), "");
        assert_eq!(raw_path.path(), "/var/tmp/playlist.m3u8");
    }

    #[test]
    fn tracks_backend_pref_and_request_status() {
        let mut params = ConnectionParams::new();
        assert!(!params.uses_access());
        BackendPrefInterface::set_use_access(&mut params, true);
        assert!(params.uses_access());

        let mut pref = BackendPref::new();
        assert!(!pref.uses_access());
        pref.set_use_access(true);
        assert!(pref.uses_access());

        assert!(RequestStatus::Success.is_success());
        assert!(!RequestStatus::NotFound.is_success());
        assert_eq!(RequestStatus::Redirection.to_string(), "Redirection");
    }
}
