//! Pure-Rust port of `videolan/vlc` `src/emscripten/netconf.c`.
//!
//! Upstream provenance:
//! - File: `src/emscripten/netconf.c` (`vlc_getProxyUrl` for Emscripten)
//! - Copyright (C) 2021 - VideoLabs, VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! In Emscripten/WebAssembly builds, network requests are mediated by the host
//! browser environment, which handles proxy resolution itself. Accordingly,
//! `vlc_getProxyUrl` accepts the target URL for API parity with `vlc_network.h`
//! and always returns `None` (no explicit proxy URL).

use crate::prelude::*;

/// Determines the network proxy server to use for `url` on Emscripten.
///
/// Mirrors `char *vlc_getProxyUrl(const char *url)` declared in
/// `include/vlc_network.h` and implemented in `src/emscripten/netconf.c`.
/// Emscripten delegates proxy configuration to the host browser, so this
/// function ignores `url` and always returns `None`.
#[inline]
pub fn vlc_get_proxy_url(url: &str) -> Option<String> {
    let _ = url;
    None
}

/// Exact-name C API alias for [`vlc_get_proxy_url`].
#[inline]
pub fn vlc_getProxyUrl(url: &str) -> Option<String> {
    vlc_get_proxy_url(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_url_returns_none_for_http_and_https() {
        assert_eq!(vlc_get_proxy_url("http://example.com/media.ts"), None);
        assert_eq!(
            vlc_get_proxy_url("https://streams.videolan.org:8443/live/playlist.m3u8"),
            None
        );
    }

    #[test]
    fn proxy_url_returns_none_for_empty_and_other_schemes() {
        assert_eq!(vlc_get_proxy_url(""), None);
        assert_eq!(vlc_get_proxy_url("rtsp://127.0.0.1:554/stream"), None);
        assert_eq!(vlc_get_proxy_url("ftp://files.example.org/pub/video.mkv"), None);
    }

    #[test]
    fn c_symbol_alias_matches_rust_api() {
        let urls = [
            "",
            "http://localhost:8080/stream",
            "https://example.org/video.mp4?token=abc",
        ];
        for url in urls {
            assert_eq!(vlc_getProxyUrl(url), vlc_get_proxy_url(url));
            assert!(vlc_getProxyUrl(url).is_none());
        }
    }
}
