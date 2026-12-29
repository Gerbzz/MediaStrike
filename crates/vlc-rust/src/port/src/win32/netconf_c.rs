//! Pure-Rust port of `videolan/vlc` `src/win32/netconf.c` (Network configuration).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `src/win32/netconf.c`
//! - Copyright (C) 2001-2008 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! On Windows, VLC resolves the HTTP proxy URL from the `"http-proxy"` and
//! `"http-proxy-pwd"` configuration variables, merging a separate password into
//! the parsed proxy URI when the proxy URI does not already carry one.
//! (The legacy Windows Internet Settings registry fallback is `#if 0` disabled
//! in upstream `src/win32/netconf.c` and is therefore not queried here.)

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{OnceLock, RwLock};

use crate::prelude::*;

/// Configuration key for the HTTP proxy URL (`"http-proxy"`).
pub const CONFIG_HTTP_PROXY: &str = "http-proxy";

/// Configuration key for the HTTP proxy password (`"http-proxy-pwd"`).
pub const CONFIG_HTTP_PROXY_PWD: &str = "http-proxy-pwd";

/// Read-only configuration lookup abstraction mirroring `config_GetPsz`.
pub trait ConfigLookup {
    /// Looks up a string configuration option by name.
    ///
    /// Returns `None` when the option is unset or empty, matching VLC's
    /// `config_GetPsz` semantics.
    fn config_get_psz(&self, name: &str) -> Option<String>;
}

impl ConfigLookup for VlcMeta {
    fn config_get_psz(&self, name: &str) -> Option<String> {
        self.get(name)
            .filter(|v| !v.is_empty())
            .map(ToOwned::to_owned)
    }
}

impl ConfigLookup for HashMap<String, String> {
    fn config_get_psz(&self, name: &str) -> Option<String> {
        self.get(name)
            .filter(|v| !v.is_empty())
            .cloned()
    }
}

/// Simple key-value configuration store implementing [`ConfigLookup`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NetConfigStore {
    entries: HashMap<String, String>,
}

impl NetConfigStore {
    /// Creates an empty configuration store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets or clears a string configuration option.
    pub fn set(&mut self, key: impl Into<String>, value: Option<&str>) {
        let key = key.into();
        match value {
            Some(v) => {
                self.entries.insert(key, v.to_owned());
            }
            None => {
                self.entries.remove(&key);
            }
        }
    }
}

impl ConfigLookup for NetConfigStore {
    fn config_get_psz(&self, name: &str) -> Option<String> {
        self.entries.config_get_psz(name)
    }
}

static GLOBAL_NET_CONFIG: OnceLock<RwLock<HashMap<String, String>>> = OnceLock::new();

fn global_config() -> &'static RwLock<HashMap<String, String>> {
    GLOBAL_NET_CONFIG.get_or_init(|| RwLock::new(HashMap::new()))
}

struct GlobalConfigLookup;

impl ConfigLookup for GlobalConfigLookup {
    fn config_get_psz(&self, name: &str) -> Option<String> {
        netconf_get_config(name)
    }
}

/// Sets or clears a process-wide network configuration value used by [`vlc_getProxyUrl`].
pub fn netconf_set_config(name: &str, value: Option<&str>) {
    if let Ok(mut guard) = global_config().write() {
        match value {
            Some(v) => {
                guard.insert(name.to_owned(), v.to_owned());
            }
            None => {
                guard.remove(name);
            }
        }
    }
}

/// Reads a process-wide network configuration value used by [`vlc_getProxyUrl`].
pub fn netconf_get_config(name: &str) -> Option<String> {
    global_config()
        .read()
        .ok()
        .and_then(|guard| guard.get(name).filter(|v| !v.is_empty()).cloned())
}

/// Decomposed URI / IRI representation mirroring `vlc_url_t` (`include/vlc_url.h`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcUrl {
    pub protocol: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: Option<String>,
    pub port: u32,
    pub path: Option<String>,
    pub option: Option<String>,
    pub fragment: Option<String>,
}

const URI_HEX: &[u8; 16] = b"0123456789ABCDEF";

const fn is_uri_alnum(b: u8) -> bool {
    b.is_ascii_alphanumeric()
}

const fn is_uri_safe(b: u8) -> bool {
    is_uri_alnum(b) || matches!(b, b'-' | b'.' | b'_' | b'~')
}

const fn is_uri_subdelim(b: u8) -> bool {
    matches!(
        b,
        b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b';' | b'='
    )
}

const fn hex_to_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Converts a UTF-8 IRI into an ASCII URI by percent-encoding non-ASCII octets (RFC 3987 §3.1).
fn iri_to_uri(iri: &str) -> String {
    let mut uri = String::with_capacity(iri.len());
    for &b in iri.as_bytes() {
        if b < 128 {
            uri.push(b as char);
        } else {
            uri.push('%');
            uri.push(URI_HEX[(b >> 4) as usize] as char);
            uri.push(URI_HEX[(b & 0x0F) as usize] as char);
        }
    }
    uri
}

fn uri_component_validate(s: &str, extras: &str) -> bool {
    let bytes = s.as_bytes();
    let extra_bytes = extras.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if is_uri_safe(b) || is_uri_subdelim(b) || extra_bytes.contains(&b) {
            i += 1;
            continue;
        }
        if b == b'%'
            && i + 2 < bytes.len()
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit()
        {
            i += 3;
            continue;
        }
        return false;
    }
    true
}

/// Percent-decodes a single URI component (`vlc_uri_decode`).
pub fn vlc_uri_decode(input: &str) -> VlcResult<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hi = bytes.get(i + 1).copied().and_then(hex_to_nibble);
            let lo = bytes.get(i + 2).copied().and_then(hex_to_nibble);
            match (hi, lo) {
                (Some(a), Some(b)) => {
                    out.push((a << 4) | b);
                    i += 3;
                }
                _ => {
                    return Err(VlcError::InvalidArg(
                        "invalid percent-encoding in URI component".to_owned(),
                    ));
                }
            }
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| {
        VlcError::InvalidArg("decoded URI component is not valid UTF-8".to_owned())
    })
}

/// Percent-encodes a single URI component using RFC 3986 unreserved characters (`vlc_uri_encode`).
pub fn vlc_uri_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if is_uri_safe(b) {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(URI_HEX[(b >> 4) as usize] as char);
            out.push(URI_HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}

/// Parses a URI or IRI into a [`VlcUrl`] structure (`vlc_UrlParse`).
pub fn vlc_url_parse(input: &str) -> VlcResult<VlcUrl> {
    let buf = iri_to_uri(input);
    let mut cur: &str = &buf;
    let mut url = VlcUrl::default();

    // URI scheme
    let scheme_len = cur
        .as_bytes()
        .iter()
        .position(|&b| !(is_uri_alnum(b) || matches!(b, b'+' | b'-' | b'.')))
        .unwrap_or(cur.len());
    if cur.as_bytes().get(scheme_len) == Some(&b':') {
        url.protocol = Some(cur[..scheme_len].to_owned());
        cur = &cur[scheme_len + 1..];
    }

    // Fragment
    if let Some((before, frag)) = cur.split_once('#') {
        cur = before;
        if uri_component_validate(frag, "/?") {
            url.fragment = Some(frag.to_owned());
        }
    }

    // Query parameters
    if let Some((before, opt)) = cur.split_once('?') {
        cur = before;
        if !uri_component_validate(opt, ":@/?") {
            return Err(VlcError::InvalidArg(
                "invalid URI query component".to_owned(),
            ));
        }
        url.option = Some(opt.to_owned());
    }

    // Authority
    if let Some(after_slashes) = cur.strip_prefix("//") {
        cur = after_slashes;

        let (authority, path_opt) = match cur.find('/') {
            Some(pos) => (&cur[..pos], Some(&cur[pos..])),
            None => (cur, None),
        };
        if let Some(p) = path_opt {
            url.path = Some(p.to_owned());
        }

        // User name and optional password
        let host_port = if let Some((userinfo, rest)) = authority.rsplit_once('@') {
            if let Some((user_raw, pass_raw)) = userinfo.split_once(':') {
                url.username = Some(vlc_uri_decode(user_raw)?);
                url.password = Some(vlc_uri_decode(pass_raw)?);
            } else {
                url.username = Some(vlc_uri_decode(userinfo)?);
            }
            rest
        } else {
            authority
        };

        // Host name (with IPv6 bracket handling) and optional port
        let (host_str, port_str_opt) = if let Some(after_open) = host_port.strip_prefix('[') {
            if let Some((inner, after_close)) = after_open.rsplit_once(']') {
                (inner.to_owned(), after_close.strip_prefix(':'))
            } else {
                match host_port.split_once(':') {
                    Some((h, p)) => (vlc_uri_decode(h)?, Some(p)),
                    None => (vlc_uri_decode(host_port)?, None),
                }
            }
        } else {
            match host_port.split_once(':') {
                Some((h, p)) => (vlc_uri_decode(h)?, Some(p)),
                None => (vlc_uri_decode(host_port)?, None),
            }
        };

        if !uri_component_validate(&host_str, ":") {
            return Err(VlcError::InvalidArg("invalid URI host".to_owned()));
        }
        url.host = Some(host_str);

        if let Some(port_str) = port_str_opt {
            if !port_str.is_empty() {
                if !port_str.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(VlcError::InvalidArg("invalid URI port".to_owned()));
                }
                url.port = port_str
                    .parse::<u32>()
                    .map_err(|_| VlcError::InvalidArg("URI port out of range".to_owned()))?;
            }
        }
    } else {
        url.path = Some(cur.to_owned());
    }

    if let Some(ref p) = url.path {
        if !uri_component_validate(p, "/@:[]") {
            return Err(VlcError::InvalidArg("invalid URI path".to_owned()));
        }
    }

    Ok(url)
}

/// Composes a [`VlcUrl`] back into a URI string (`vlc_uri_compose`).
///
/// Matches upstream `src/text/url.c`: percent-encodes `username` and `password`,
/// only emitting `:password` when `username` is present, and wraps IPv6 hosts
/// containing `:` in `[...]`.
pub fn vlc_uri_compose(uri: &VlcUrl) -> String {
    let mut out = String::new();

    if let Some(ref proto) = uri.protocol {
        let _ = write!(out, "{proto}:");
    }

    if let Some(ref host) = uri.host {
        out.push_str("//");

        if let Some(ref user) = uri.username {
            out.push_str(&vlc_uri_encode(user));
            if let Some(ref pass) = uri.password {
                out.push(':');
                out.push_str(&vlc_uri_encode(pass));
            }
            out.push('@');
        }

        if host.contains(':') {
            if uri.port != 0 {
                let _ = write!(out, "[{host}]:{}", uri.port);
            } else {
                let _ = write!(out, "[{host}]");
            }
        } else if uri.port != 0 {
            let _ = write!(out, "{host}:{}", uri.port);
        } else {
            out.push_str(host);
        }
    }

    if let Some(ref path) = uri.path {
        out.push_str(path);
    }
    if let Some(ref option) = uri.option {
        let _ = write!(out, "?{option}");
    }
    if let Some(ref fragment) = uri.fragment {
        let _ = write!(out, "#{fragment}");
    }

    out
}

/// Determines the network proxy URL to use for `psz_url` using the supplied
/// configuration source (faithful port of `vlc_getProxyUrl` in `src/win32/netconf.c`).
///
/// `psz_url` is accepted for API parity with `vlc_getProxyUrl(const char *psz_url)`
/// and intentionally unused on Win32.
pub fn vlc_get_proxy_url_with_config<C: ConfigLookup + ?Sized>(
    psz_url: Option<&str>,
    config: &C,
) -> Option<String> {
    let _ = psz_url;

    let proxy = config.config_get_psz(CONFIG_HTTP_PROXY)?;
    let Some(proxy_pwd) = config.config_get_psz(CONFIG_HTTP_PROXY_PWD) else {
        return Some(proxy);
    };

    let mut parsed = vlc_url_parse(&proxy).ok()?;
    if parsed.password.is_none() {
        parsed.password = Some(proxy_pwd);
    }

    Some(vlc_uri_compose(&parsed))
}

/// Determines the network proxy URL using the process-wide network configuration
/// (`vlc_getProxyUrl` in `src/win32/netconf.c`).
pub fn vlc_getProxyUrl(psz_url: Option<&str>) -> Option<String> {
    vlc_get_proxy_url_with_config(psz_url, &GlobalConfigLookup)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_proxy_returns_none() {
        let cfg = NetConfigStore::new();
        assert_eq!(
            vlc_get_proxy_url_with_config(Some("https://example.com/stream"), &cfg),
            None
        );
    }

    #[test]
    fn proxy_without_password_returns_raw_proxy() {
        let mut cfg = NetConfigStore::new();
        cfg.set(CONFIG_HTTP_PROXY, Some("http://proxy.internal:8080"));
        assert_eq!(
            vlc_get_proxy_url_with_config(Some("http://example.com"), &cfg).as_deref(),
            Some("http://proxy.internal:8080")
        );
    }

    #[test]
    fn proxy_pwd_is_injected_and_encoded_when_username_present() {
        let mut cfg = NetConfigStore::new();
        cfg.set(CONFIG_HTTP_PROXY, Some("http://alice@proxy.internal:8080"));
        cfg.set(CONFIG_HTTP_PROXY_PWD, Some("p@ss!word"));
        assert_eq!(
            vlc_get_proxy_url_with_config(None, &cfg).as_deref(),
            Some("http://alice:p%40ss%21word@proxy.internal:8080")
        );
    }

    #[test]
    fn existing_password_in_proxy_url_is_preserved() {
        let mut cfg = NetConfigStore::new();
        cfg.set(
            CONFIG_HTTP_PROXY,
            Some("http://alice:original@proxy.internal:3128"),
        );
        cfg.set(CONFIG_HTTP_PROXY_PWD, Some("override"));
        assert_eq!(
            vlc_get_proxy_url_with_config(Some("http://media.test"), &cfg).as_deref(),
            Some("http://alice:original@proxy.internal:3128")
        );
    }

    #[test]
    fn ipv6_proxy_and_invalid_proxy_handling() {
        let mut cfg = NetConfigStore::new();
        cfg.set(CONFIG_HTTP_PROXY, Some("http://user@[::1]:8888"));
        cfg.set(CONFIG_HTTP_PROXY_PWD, Some("secret"));
        assert_eq!(
            vlc_get_proxy_url_with_config(None, &cfg).as_deref(),
            Some("http://user:secret@[::1]:8888")
        );

        cfg.set(CONFIG_HTTP_PROXY, Some("http://proxy.internal:notaport"));
        assert_eq!(vlc_get_proxy_url_with_config(None, &cfg), None);
    }
}
