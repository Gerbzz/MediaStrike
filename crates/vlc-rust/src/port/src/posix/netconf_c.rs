//! Pure-Rust port of `videolan/vlc` `src/posix/netconf.c` (POSIX network proxy configuration).
//!
//! Upstream provenance:
//! - Source file: `src/posix/netconf.c`
//! - Copyright (C) 2013 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later) compatible.

use std::io::Read;
use std::process::{Command, Stdio};

use crate::prelude::*;

/// Helper executable invoked to resolve proxy settings on POSIX (`"proxy"`).
pub const PROXY_HELPER_BIN: &str = "proxy";

/// Maximum number of bytes read from the proxy helper's standard output (`char buf[1024]`).
pub const PROXY_BUF_SIZE: usize = 1024;

/// Case-insensitive prefix indicating direct connection without a proxy (`"direct://"`).
pub const DIRECT_PROXY_PREFIX: &[u8; 9] = b"direct://";

/// Fallback environment variable name checked when the helper fails or returns unparseable output.
pub const HTTP_PROXY_ENV: &str = "http_proxy";

/// Parsed outcome from the external proxy resolver helper output buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProxyLookup {
    /// Helper explicitly reported `"direct://"` (case-insensitive): bypass proxy, no env fallback.
    Direct,
    /// Helper returned a newline-terminated proxy URL on the first line.
    Proxy(String),
    /// Helper output was missing a newline or could not be parsed; fall back to `http_proxy`.
    Fallback,
}

/// Parses up to [`PROXY_BUF_SIZE`] bytes captured from the `"proxy"` helper's stdout,
/// mirroring the exact C logic in `vlc_getProxyUrl`:
///
/// 1. If `buf.len() >= 9` and starts with `"direct://"` (ASCII case-insensitive),
///    returns [`ProxyLookup::Direct`].
/// 2. Otherwise, searches for the first `b'\n'`. If present, truncates at the first NUL byte
///    before `'\n'` (matching C `strdup` after `*end = '\0'`) and returns [`ProxyLookup::Proxy`].
/// 3. Otherwise, returns [`ProxyLookup::Fallback`].
pub fn parse_proxy_output(buf: &[u8]) -> ProxyLookup {
    let bounded = &buf[..buf.len().min(PROXY_BUF_SIZE)];

    if bounded.len() >= DIRECT_PROXY_PREFIX.len()
        && bounded[..DIRECT_PROXY_PREFIX.len()].eq_ignore_ascii_case(DIRECT_PROXY_PREFIX)
    {
        return ProxyLookup::Direct;
    }

    if let Some(newline_pos) = bounded.iter().position(|&b| b == b'\n') {
        let line = &bounded[..newline_pos];
        let c_slice = match line.iter().position(|&b| b == 0) {
            Some(nul_pos) => &line[..nul_pos],
            None => line,
        };
        let proxy = String::from_utf8_lossy(c_slice).into_owned();
        return ProxyLookup::Proxy(proxy);
    }

    ProxyLookup::Fallback
}

/// Resolves the final proxy URL from optional helper output bytes and an optional `http_proxy`
/// environment variable value.
pub fn resolve_proxy_with_fallback(
    helper_output: Option<&[u8]>,
    http_proxy_env: Option<&str>,
) -> Option<String> {
    if let Some(bytes) = helper_output {
        match parse_proxy_output(bytes) {
            ProxyLookup::Direct => return None,
            ProxyLookup::Proxy(url) => return Some(url),
            ProxyLookup::Fallback => {}
        }
    }

    http_proxy_env.map(str::to_owned)
}

/// Determines the proxy URL for `url` using the POSIX `proxy` helper (e.g. libproxy's `proxy`
/// CLI) and falling back to the `http_proxy` environment variable.
///
/// Direct pure-Rust port of `vlc_getProxyUrl(const char *url)` from `src/posix/netconf.c`.
/// Returns `None` if a direct connection should be used or no proxy is configured.
pub fn vlc_get_proxy_url(url: &str) -> Option<String> {
    let mut child = match Command::new(PROXY_HELPER_BIN)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
    {
        Ok(child) => child,
        Err(_) => return std::env::var(HTTP_PROXY_ENV).ok(),
    };

    let mut buf = [0u8; PROXY_BUF_SIZE];
    let mut len = 0usize;

    if let Some(mut stdout) = child.stdout.take() {
        while len < buf.len() {
            match stdout.read(&mut buf[len..]) {
                Ok(0) => break,
                Ok(n) => len += n,
                Err(ref err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
    }

    let _ = child.wait();

    let env_proxy = || std::env::var(HTTP_PROXY_ENV).ok();
    match parse_proxy_output(&buf[..len]) {
        ProxyLookup::Direct => None,
        ProxyLookup::Proxy(proxy) => Some(proxy),
        ProxyLookup::Fallback => env_proxy(),
    }
}

/// Upstream C-named wrapper for [`vlc_get_proxy_url`] (`vlc_getProxyUrl`).
pub fn vlc_getProxyUrl(url: &str) -> Option<String> {
    vlc_get_proxy_url(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_prefix_is_case_insensitive_and_skips_env_fallback() {
        assert_eq!(parse_proxy_output(b"direct://\n"), ProxyLookup::Direct);
        assert_eq!(parse_proxy_output(b"DIRECT://example"), ProxyLookup::Direct);
        assert_eq!(parse_proxy_output(b"DiReCt://"), ProxyLookup::Direct);

        let resolved = resolve_proxy_with_fallback(
            Some(b"DIRECT://\n"),
            Some("http://fallback-proxy:8080"),
        );
        assert_eq!(resolved, None);
    }

    #[test]
    fn extracts_first_newline_terminated_proxy_and_stops_at_nul() {
        assert_eq!(
            parse_proxy_output(b"http://proxy.local:3128\nhttp://secondary:3128\n"),
            ProxyLookup::Proxy("http://proxy.local:3128".to_string())
        );
        assert_eq!(
            parse_proxy_output(b"socks5://127.0.0.1:1080\0ignored\n"),
            ProxyLookup::Proxy("socks5://127.0.0.1:1080".to_string())
        );
        assert_eq!(
            resolve_proxy_with_fallback(
                Some(b"http://proxy.local:3128\n"),
                Some("http://env-proxy:8080"),
            ),
            Some("http://proxy.local:3128".to_string())
        );
    }

    #[test]
    fn missing_newline_or_overflow_triggers_http_proxy_fallback() {
        assert_eq!(parse_proxy_output(b""), ProxyLookup::Fallback);
        assert_eq!(parse_proxy_output(b"direct:/"), ProxyLookup::Fallback);
        assert_eq!(
            parse_proxy_output(b"http://unterminated"),
            ProxyLookup::Fallback
        );
        assert_eq!(
            parse_proxy_output(&[b'x'; PROXY_BUF_SIZE]),
            ProxyLookup::Fallback
        );

        assert_eq!(
            resolve_proxy_with_fallback(Some(b"http://unterminated"), Some("http://env:8080")),
            Some("http://env:8080".to_string())
        );
        assert_eq!(resolve_proxy_with_fallback(None, None), None);
    }

    #[test]
    fn bounds_check_ignores_bytes_past_proxy_buf_size() {
        let mut oversized = vec![b'a'; PROXY_BUF_SIZE];
        oversized.extend_from_slice(b"\n");
        assert_eq!(parse_proxy_output(&oversized), ProxyLookup::Fallback);
    }
}
