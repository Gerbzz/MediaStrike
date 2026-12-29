//! Pure-Rust port of `videolan/vlc` `src/os2/netconf.c`.
//!
//! Upstream provenance:
//! - File: `src/os2/netconf.c` (`vlc_getProxyUrl` for OS/2)
//! - Copyright (C) 2013 KO Myung-Hun `<komh@chollian.net>`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! On OS/2, VLC does not resolve a system-wide network proxy URL automatically;
//! `vlc_getProxyUrl` accepts the target URL for API parity with `vlc_network.h`
//! (`include/vlc_network.h`) and always returns `None` (`NULL` in C).

#[allow(unused_imports)]
use crate::prelude::*;

/// Determines the network proxy server to use for `url` on OS/2.
///
/// Mirrors `char *vlc_getProxyUrl(const char *url)` declared in
/// `include/vlc_network.h` and implemented in `src/os2/netconf.c`.
/// OS/2 has no automatic system proxy lookup here, so `url` is unused and
/// `None` is always returned.
#[inline]
pub fn vlc_get_proxy_url(url: &str) -> Option<String> {
    let _ = url;
    None
}

/// Exact-name C API alias for [`vlc_get_proxy_url`].
#[inline]
#[allow(non_snake_case)]
pub fn vlc_getProxyUrl(url: &str) -> Option<String> {
    vlc_get_proxy_url(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os2_proxy_url_returns_none_for_http_and_https() {
        assert_eq!(vlc_get_proxy_url("http://example.com/stream.ts"), None);
        assert_eq!(
            vlc_get_proxy_url("https://streams.videolan.org:8443/live/index.m3u8"),
            None
        );
    }

    #[test]
    fn os2_proxy_url_returns_none_for_empty_and_other_schemes() {
        assert_eq!(vlc_get_proxy_url(""), None);
        assert_eq!(vlc_get_proxy_url("rtsp://127.0.0.1:554/live"), None);
        assert_eq!(vlc_get_proxy_url("ftp://files.example.org/pub/media.mkv"), None);
        assert_eq!(vlc_get_proxy_url("not a valid url"), None);
    }

    #[test]
    fn os2_c_symbol_alias_matches_rust_api() {
        let samples = [
            "",
            "http://localhost:8080/video",
            "https://example.org/watch?v=123&lang=en",
            "mms://media.example.net/radio",
        ];
        for url in samples {
            assert_eq!(vlc_getProxyUrl(url), vlc_get_proxy_url(url));
            assert!(vlc_getProxyUrl(url).is_none());
        }
    }
}
