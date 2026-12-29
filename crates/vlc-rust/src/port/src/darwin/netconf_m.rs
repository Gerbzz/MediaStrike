//! Pure-Rust port of `videolan/vlc` `src/darwin/netconf.m` (Darwin network proxy configuration).
//!
//! Upstream provenance:
//! - File: `src/darwin/netconf.m`
//! - Copyright (C) 2013-2018 VLC authors and VideoLAN
//! - Author: Felix Paul Kühne <fkuehne # videolan org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;

use crate::prelude::*;

/// `kCFNetworkProxiesHTTPProxy` key equivalent.
pub const K_CF_NETWORK_PROXIES_HTTP_PROXY: &str = "HTTPProxy";
/// `kCFNetworkProxiesHTTPPort` key equivalent.
pub const K_CF_NETWORK_PROXIES_HTTP_PORT: &str = "HTTPPort";
/// `kCFNetworkProxiesHTTPSProxy` key equivalent.
pub const K_CF_NETWORK_PROXIES_HTTPS_PROXY: &str = "HTTPSProxy";
/// `kCFNetworkProxiesHTTPSPort` key equivalent.
pub const K_CF_NETWORK_PROXIES_HTTPS_PORT: &str = "HTTPSPort";
/// `kCFNetworkProxiesRTSPProxy` key equivalent.
pub const K_CF_NETWORK_PROXIES_RTSP_PROXY: &str = "RTSPProxy";
/// `kCFNetworkProxiesRTSPPort` key equivalent.
pub const K_CF_NETWORK_PROXIES_RTSP_PORT: &str = "RTSPPort";
/// `kCFNetworkProxiesFTPProxy` key equivalent.
pub const K_CF_NETWORK_PROXIES_FTP_PROXY: &str = "FTPProxy";
/// `kCFNetworkProxiesFTPPort` key equivalent.
pub const K_CF_NETWORK_PROXIES_FTP_PORT: &str = "FTPPort";

/// Compile-time equivalent of `TARGET_OS_IPHONE`.
pub const TARGET_OS_IPHONE: bool = cfg!(target_os = "ios");

/// Supported URL schemes handled by `vlc_getProxyUrl` in `src/darwin/netconf.m`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ProxyScheme {
    Http,
    Https,
    Rtsp,
    Ftp,
}

impl ProxyScheme {
    /// Matches a URL scheme case-insensitively (`caseInsensitiveCompare:` in `netconf.m`).
    pub fn from_scheme_str(scheme: &str) -> Option<Self> {
        if scheme.eq_ignore_ascii_case("http") {
            Some(Self::Http)
        } else if scheme.eq_ignore_ascii_case("https") {
            Some(Self::Https)
        } else if scheme.eq_ignore_ascii_case("rtsp") {
            Some(Self::Rtsp)
        } else if scheme.eq_ignore_ascii_case("ftp") {
            Some(Self::Ftp)
        } else {
            None
        }
    }

    /// Returns the CFNetwork proxy `(host_key, port_key)` pair for this scheme.
    pub const fn cf_network_keys(self) -> (&'static str, &'static str) {
        match self {
            Self::Http => (K_CF_NETWORK_PROXIES_HTTP_PROXY, K_CF_NETWORK_PROXIES_HTTP_PORT),
            Self::Https => (K_CF_NETWORK_PROXIES_HTTPS_PROXY, K_CF_NETWORK_PROXIES_HTTPS_PORT),
            Self::Rtsp => (K_CF_NETWORK_PROXIES_RTSP_PROXY, K_CF_NETWORK_PROXIES_RTSP_PORT),
            Self::Ftp => (K_CF_NETWORK_PROXIES_FTP_PROXY, K_CF_NETWORK_PROXIES_FTP_PORT),
        }
    }
}

/// Typed host/port proxy entry corresponding to `proxyHost` (`NSString`) and `proxyPort` (`NSNumber`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ProxyEndpoint {
    pub host: String,
    pub port: Option<i32>,
}

impl ProxyEndpoint {
    /// Creates a new proxy endpoint with an optional port.
    pub fn new(host: impl Into<String>, port: Option<i32>) -> Self {
        Self {
            host: host.into(),
            port,
        }
    }

    /// Matches Objective-C `proxyPort.intValue` (`0` when `proxyPort` is `nil`).
    pub fn port_int_value(&self) -> i32 {
        self.port.unwrap_or(0)
    }
}

/// Pure-Rust representation of the dictionary returned by `CFNetworkCopySystemProxySettings()`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DarwinProxySettings {
    pub http: Option<ProxyEndpoint>,
    pub https: Option<ProxyEndpoint>,
    pub rtsp: Option<ProxyEndpoint>,
    pub ftp: Option<ProxyEndpoint>,
}

impl DarwinProxySettings {
    /// Creates an empty proxy settings dictionary.
    pub fn new() -> Self {
        Self::default()
    }

    /// Constructs settings from a CFNetwork-style key/value string dictionary.
    pub fn from_cf_dictionary(dict: &HashMap<String, String>) -> Self {
        Self {
            http: Self::endpoint_from_dict(dict, ProxyScheme::Http),
            https: Self::endpoint_from_dict(dict, ProxyScheme::Https),
            rtsp: Self::endpoint_from_dict(dict, ProxyScheme::Rtsp),
            ftp: Self::endpoint_from_dict(dict, ProxyScheme::Ftp),
        }
    }

    /// Reads standard proxy environment variables (`http_proxy`, `https_proxy`, `rtsp_proxy`, `ftp_proxy`)
    /// into a `DarwinProxySettings` snapshot.
    pub fn from_env() -> Self {
        Self {
            http: parse_env_proxy(&["http_proxy", "HTTP_PROXY"]),
            https: parse_env_proxy(&["https_proxy", "HTTPS_PROXY"]),
            rtsp: parse_env_proxy(&["rtsp_proxy", "RTSP_PROXY"]),
            ftp: parse_env_proxy(&["ftp_proxy", "FTP_PROXY"]),
        }
    }

    /// Looks up the proxy host and port for a given [`ProxyScheme`].
    pub fn endpoint_for(&self, scheme: ProxyScheme) -> Option<&ProxyEndpoint> {
        match scheme {
            ProxyScheme::Http => self.http.as_ref(),
            ProxyScheme::Https => self.https.as_ref(),
            ProxyScheme::Rtsp => self.rtsp.as_ref(),
            ProxyScheme::Ftp => self.ftp.as_ref(),
        }
    }

    fn endpoint_from_dict(dict: &HashMap<String, String>, scheme: ProxyScheme) -> Option<ProxyEndpoint> {
        let (host_key, port_key) = scheme.cf_network_keys();
        let host = dict.get(host_key)?;
        if host.is_empty() {
            return None;
        }
        let port = dict.get(port_key).and_then(|v| v.trim().parse::<i32>().ok());
        Some(ProxyEndpoint::new(host.clone(), port))
    }
}

/// Pure-Rust equivalent of `CFNetworkCopySystemProxySettings()`.
///
/// On iOS/watchOS/tvOS targets (`TARGET_OS_IPHONE`), upstream returns `NULL` directly without
/// querying `CFNetworkCopySystemProxySettings`.
pub fn copy_system_proxy_settings() -> Option<DarwinProxySettings> {
    if TARGET_OS_IPHONE {
        None
    } else {
        Some(DarwinProxySettings::from_env())
    }
}

/// Extracts the RFC 3986 scheme component from `url` (mirroring `NSURL.scheme`).
pub fn extract_url_scheme(url: &str) -> Option<&str> {
    let trimmed = url.trim();
    let colon_idx = trimmed.find(':')?;
    if colon_idx == 0 {
        return None;
    }
    let scheme = &trimmed[..colon_idx];
    let mut bytes = scheme.bytes();
    let first = bytes.next()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    if !bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.')) {
        return None;
    }
    Some(scheme)
}

/// Resolves the proxy URL using an explicit `DarwinProxySettings` snapshot and target flag.
///
/// Mirrors the exact control flow of `vlc_getProxyUrl` in `src/darwin/netconf.m`:
/// - Returns `None` if `url` is `None`.
/// - Returns `None` when `target_os_iphone` is `true` (`#if !TARGET_OS_IPHONE`).
/// - Returns `None` if `proxy_settings` is `None`.
/// - Extracts `scheme` from `url` and matches `http`, `https`, `rtsp`, or `ftp` case-insensitively.
/// - Returns `None` if the matching `proxyHost` is missing.
/// - Formats `"{scheme}://{proxyHost}:{proxyPort.intValue}"`.
pub fn resolve_proxy_url(
    url: Option<&str>,
    proxy_settings: Option<&DarwinProxySettings>,
    target_os_iphone: bool,
) -> Option<String> {
    let raw_url = url?;
    if target_os_iphone {
        return None;
    }
    let settings = proxy_settings?;
    let scheme_str = extract_url_scheme(raw_url)?;
    let scheme = ProxyScheme::from_scheme_str(scheme_str)?;
    let endpoint = settings.endpoint_for(scheme)?;
    Some(format!(
        "{}://{}:{}",
        scheme_str,
        endpoint.host,
        endpoint.port_int_value()
    ))
}

/// Result-returning variant of [`resolve_proxy_url`] using [`VlcResult`].
pub fn resolve_proxy_url_checked(
    url: Option<&str>,
    proxy_settings: Option<&DarwinProxySettings>,
    target_os_iphone: bool,
) -> VlcResult<Option<String>> {
    let Some(raw_url) = url else {
        return Err(VlcError::InvalidArg("url must not be null".to_owned()));
    };
    if target_os_iphone {
        return Ok(None);
    }
    Ok(resolve_proxy_url(Some(raw_url), proxy_settings, false))
}

/// Determines the network proxy server to use (if any) for `url`.
///
/// Pure-Rust port of `char *vlc_getProxyUrl(const char *url)` from `src/darwin/netconf.m`.
pub fn vlc_getProxyUrl(url: Option<&str>) -> Option<String> {
    if url.is_none() || TARGET_OS_IPHONE {
        return None;
    }
    let settings = copy_system_proxy_settings();
    resolve_proxy_url(url, settings.as_ref(), TARGET_OS_IPHONE)
}

/// Snake-case Rust alias for [`vlc_getProxyUrl`].
pub fn vlc_get_proxy_url(url: Option<&str>) -> Option<String> {
    vlc_getProxyUrl(url)
}

fn parse_env_proxy(names: &[&str]) -> Option<ProxyEndpoint> {
    for &name in names {
        if let Ok(val) = std::env::var(name) {
            let trimmed = val.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(endpoint) = parse_proxy_spec(trimmed) {
                return Some(endpoint);
            }
        }
    }
    None
}

fn parse_proxy_spec(spec: &str) -> Option<ProxyEndpoint> {
    let without_scheme = match spec.find("://") {
        Some(idx) => &spec[idx + 3..],
        None => spec,
    };
    let authority = without_scheme.split('/').next()?.trim();
    if authority.is_empty() {
        return None;
    }
    let host_port = match authority.rsplit_once('@') {
        Some((_, hp)) => hp,
        None => authority,
    };
    if let Some(rest) = host_port.strip_prefix('[') {
        let end_bracket = rest.find(']')?;
        let host = &host_port[..=end_bracket + 1];
        let after = &rest[end_bracket + 1..];
        let port = after
            .strip_prefix(':')
            .and_then(|p| p.parse::<i32>().ok());
        return Some(ProxyEndpoint::new(host, port));
    }
    match host_port.rsplit_once(':') {
        Some(("", _)) => None,
        Some((host, port_str)) => {
            let port = port_str.parse::<i32>().ok();
            Some(ProxyEndpoint::new(host, port))
        }
        None => Some(ProxyEndpoint::new(host_port, None)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_supported_schemes_case_insensitively() {
        let mut dict = HashMap::new();
        dict.insert(K_CF_NETWORK_PROXIES_HTTP_PROXY.to_owned(), "proxy.local".to_owned());
        dict.insert(K_CF_NETWORK_PROXIES_HTTP_PORT.to_owned(), "8080".to_owned());
        dict.insert(K_CF_NETWORK_PROXIES_HTTPS_PROXY.to_owned(), "sec.local".to_owned());
        dict.insert(K_CF_NETWORK_PROXIES_HTTPS_PORT.to_owned(), "8443".to_owned());
        dict.insert(K_CF_NETWORK_PROXIES_RTSP_PROXY.to_owned(), "rtsp.local".to_owned());
        dict.insert(K_CF_NETWORK_PROXIES_RTSP_PORT.to_owned(), "554".to_owned());
        dict.insert(K_CF_NETWORK_PROXIES_FTP_PROXY.to_owned(), "ftp.local".to_owned());
        dict.insert(K_CF_NETWORK_PROXIES_FTP_PORT.to_owned(), "2121".to_owned());

        let settings = DarwinProxySettings::from_cf_dictionary(&dict);

        assert_eq!(
            resolve_proxy_url(Some("http://example.com/a"), Some(&settings), false),
            Some("http://proxy.local:8080".to_owned())
        );
        assert_eq!(
            resolve_proxy_url(Some("HTTPS://example.com/b"), Some(&settings), false),
            Some("HTTPS://sec.local:8443".to_owned())
        );
        assert_eq!(
            resolve_proxy_url(Some("RtSp://stream.example.com/live"), Some(&settings), false),
            Some("RtSp://rtsp.local:554".to_owned())
        );
        assert_eq!(
            resolve_proxy_url(Some("ftp://files.example.com/"), Some(&settings), false),
            Some("ftp://ftp.local:2121".to_owned())
        );
    }

    #[test]
    fn missing_port_defaults_to_zero_and_missing_host_returns_none() {
        let mut settings = DarwinProxySettings::new();
        settings.http = Some(ProxyEndpoint::new("proxy.example", None));

        assert_eq!(
            resolve_proxy_url(Some("http://example.com"), Some(&settings), false),
            Some("http://proxy.example:0".to_owned())
        );
        assert_eq!(
            resolve_proxy_url(Some("https://example.com"), Some(&settings), false),
            None
        );
    }

    #[test]
    fn rejects_null_unsupported_schemes_and_iphone_target() {
        let mut settings = DarwinProxySettings::new();
        settings.http = Some(ProxyEndpoint::new("proxy.example", Some(3128)));

        assert_eq!(vlc_getProxyUrl(None), None);
        assert_eq!(resolve_proxy_url(None, Some(&settings), false), None);
        assert_eq!(resolve_proxy_url(Some("http://example.com"), None, false), None);
        assert_eq!(
            resolve_proxy_url(Some("socks://example.com"), Some(&settings), false),
            None
        );
        assert_eq!(
            resolve_proxy_url(Some("http://example.com"), Some(&settings), true),
            None
        );
        assert_eq!(
            resolve_proxy_url_checked(None, Some(&settings), false),
            Err(VlcError::InvalidArg("url must not be null".to_owned()))
        );
    }

    #[test]
    fn parses_proxy_specs_including_ipv6_and_credentials() {
        assert_eq!(
            parse_proxy_spec("http://user:pass@proxy.corp:3128/"),
            Some(ProxyEndpoint::new("proxy.corp", Some(3128)))
        );
        assert_eq!(
            parse_proxy_spec("http://[::1]:8888"),
            Some(ProxyEndpoint::new("[::1]", Some(8888)))
        );
        assert_eq!(extract_url_scheme("://bad"), None);
        assert_eq!(extract_url_scheme("1bad://host"), None);
    }
}
