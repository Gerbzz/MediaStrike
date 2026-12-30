//! Pure-Rust port of `videolan/vlc` `modules/demux/hls/HLSManager.cpp`
//! (and its interface `modules/demux/hls/HLSManager.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright © 2015 VideoLAN and VLC authors.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later).

use std::fmt;

use crate::prelude::*;

/// Required playlist header signature checked at stream offset 0 (`"#EXTM3U"`).
pub const HLS_M3U8_HEADER: &[u8] = b"#EXTM3U";

/// Byte length of [`HLS_M3U8_HEADER`].
pub const HLS_M3U8_HEADER_LEN: usize = 7;

/// Maximum number of bytes peeked from the input stream when probing for HLS tags.
pub const HLS_PEEK_MAX_BYTES: usize = 8192;

/// Prefix following `'#'` for HTTP Live Streaming extension tags (`"EXT-X-"`).
pub const HLS_EXT_X_PREFIX: &[u8] = b"EXT-X-";

/// Recognized HLS `#EXT-X-*` tag suffixes checked by [`HlsManager::is_http_live_streaming`].
///
/// Mirrors the `ext[]` table in `HLSManager::isHTTPLiveStreaming`
/// (RFC / Pantos draft-pantos-http-live-streaming-04).
pub const HLS_EXT_TAGS: &[&[u8]] = &[
    b"TARGETDURATION",
    b"MEDIA-SEQUENCE",
    b"KEY",
    b"ALLOW-CACHE",
    b"ENDLIST",
    b"STREAM-INF",
    b"MEDIA",
    b"DISCONTINUITY",
    b"VERSION",
];

/// Adaptation logic selection (`adaptive::logic::AbstractAdaptationLogic::LogicType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum AdaptationLogicType {
    #[default]
    Default = 0,
    AlwaysBest = 1,
    AlwaysLowest = 2,
    RateBased = 3,
    FixedRate = 4,
    Predictive = 5,
    NearOptimal = 6,
}

/// Safe abstraction over VLC's `vlc_stream_Peek(stream_t *, const uint8_t **, size_t)`.
pub trait StreamPeek {
    /// Returns a slice of up to `max_bytes` peeked from the current stream position
    /// without advancing the read cursor.
    fn peek(&mut self, max_bytes: usize) -> VlcResult<&[u8]>;
}

impl StreamPeek for &[u8] {
    fn peek(&mut self, max_bytes: usize) -> VlcResult<&[u8]> {
        let len = self.len().min(max_bytes);
        Ok(&self[..len])
    }
}

impl StreamPeek for Vec<u8> {
    fn peek(&mut self, max_bytes: usize) -> VlcResult<&[u8]> {
        let len = self.len().min(max_bytes);
        Ok(&self[..len])
    }
}

/// Lightweight descriptor for an M3U8 playlist passed to [`HlsManager::new`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HlsPlaylistDescriptor {
    pub url: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub is_live: bool,
}

impl Default for HlsPlaylistDescriptor {
    fn default() -> Self {
        Self {
            url: String::new(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            is_live: false,
        }
    }
}

impl HlsPlaylistDescriptor {
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            ..Self::default()
        }
    }
}

/// Pure-Rust port of `hls::HLSManager` (subclass of `adaptive::PlaylistManager`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HlsManager {
    demux_name: String,
    resources_tag: String,
    playlist: HlsPlaylistDescriptor,
    stream_factory_tag: String,
    logic_type: AdaptationLogicType,
}

/// Upstream C++ class name alias for `hls::HLSManager`.
pub type HLSManager = HlsManager;

impl HlsManager {
    /// Constructs a new `HLSManager` wrapping the given demux, shared resources,
    /// M3U8 playlist descriptor, stream factory, and adaptation logic type.
    pub fn new(
        demux_name: impl Into<String>,
        resources_tag: impl Into<String>,
        playlist: HlsPlaylistDescriptor,
        stream_factory_tag: impl Into<String>,
        logic_type: AdaptationLogicType,
    ) -> Self {
        Self {
            demux_name: demux_name.into(),
            resources_tag: resources_tag.into(),
            playlist,
            stream_factory_tag: stream_factory_tag.into(),
            logic_type,
        }
    }

    pub fn demux_name(&self) -> &str {
        &self.demux_name
    }

    pub fn resources_tag(&self) -> &str {
        &self.resources_tag
    }

    pub fn playlist(&self) -> &HlsPlaylistDescriptor {
        &self.playlist
    }

    pub fn stream_factory_tag(&self) -> &str {
        &self.stream_factory_tag
    }

    pub fn logic_type(&self) -> AdaptationLogicType {
        self.logic_type
    }

    /// Probes a peekable stream to determine whether it begins with an HLS M3U8 playlist.
    ///
    /// Mirrors `HLSManager::isHTTPLiveStreaming(stream_t *s)`:
    /// 1. Peeks [`HLS_M3U8_HEADER_LEN`] (7) bytes and checks for `"#EXTM3U"`.
    /// 2. Peeks up to [`HLS_PEEK_MAX_BYTES`] (8192) bytes.
    /// 3. Scans the bytes following `"#EXTM3U"` for `"#EXT-X-"` followed by any tag in
    ///    [`HLS_EXT_TAGS`].
    pub fn is_http_live_streaming<S: StreamPeek + ?Sized>(stream: &mut S) -> bool {
        let Ok(head) = stream.peek(HLS_M3U8_HEADER_LEN) else {
            return false;
        };
        if head.len() < HLS_M3U8_HEADER_LEN || &head[..HLS_M3U8_HEADER_LEN] != HLS_M3U8_HEADER {
            return false;
        }

        let Ok(buf) = stream.peek(HLS_PEEK_MAX_BYTES) else {
            return false;
        };
        if buf.len() < HLS_M3U8_HEADER_LEN {
            return false;
        }

        Self::is_http_live_streaming_bytes(&buf[..buf.len().min(HLS_PEEK_MAX_BYTES)])
    }

    /// Probes an in-memory byte slice using the exact `HLSManager::isHTTPLiveStreaming`
    /// header and 8 KiB tag scan rules.
    pub fn is_http_live_streaming_bytes(data: &[u8]) -> bool {
        let window = &data[..data.len().min(HLS_PEEK_MAX_BYTES)];
        if window.len() < HLS_M3U8_HEADER_LEN || &window[..HLS_M3U8_HEADER_LEN] != HLS_M3U8_HEADER {
            return false;
        }

        let rest = &window[HLS_M3U8_HEADER_LEN..];
        let mut i = 0;
        while i < rest.len() {
            if rest[i] != b'#' {
                i += 1;
                continue;
            }
            i += 1;

            let after_hash = &rest[i..];
            if !after_hash.starts_with(HLS_EXT_X_PREFIX) {
                continue;
            }

            i += HLS_EXT_X_PREFIX.len();
            let after_prefix = &rest[i..];
            if HLS_EXT_TAGS.iter().any(|tag| after_prefix.starts_with(tag)) {
                return true;
            }
        }

        false
    }
}

impl fmt::Display for AdaptationLogicType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Default => "Default",
            Self::AlwaysBest => "AlwaysBest",
            Self::AlwaysLowest => "AlwaysLowest",
            Self::RateBased => "RateBased",
            Self::FixedRate => "FixedRate",
            Self::Predictive => "Predictive",
            Self::NearOptimal => "NearOptimal",
        };
        f.write_str(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FailingPeekStream;

    impl StreamPeek for FailingPeekStream {
        fn peek(&mut self, _max_bytes: usize) -> VlcResult<&[u8]> {
            Err(VlcError::Io("peek failed".to_string()))
        }
    }

    #[test]
    fn detects_valid_hls_playlists_for_all_recognized_tags() {
        for tag in HLS_EXT_TAGS {
            let tag_str = std::str::from_utf8(tag).expect("ASCII tag");
            let mut playlist = format!("#EXTM3U\n#EXT-X-{tag_str}:1\n").into_bytes();
            assert!(
                HlsManager::is_http_live_streaming(&mut playlist),
                "expected tag {tag_str} to be recognized as HLS"
            );
        }
    }

    #[test]
    fn rejects_plain_m3u_without_hls_tags_or_missing_header() {
        let mut plain_m3u = b"#EXTM3U\n#EXTINF:123,Sample Track\nhttp://example.com/a.mp3\n".as_slice();
        assert!(!HlsManager::is_http_live_streaming(&mut plain_m3u));

        let mut no_header = b"#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:10\n".as_slice();
        assert!(!HlsManager::is_http_live_streaming(&mut no_header));

        let mut too_short = b"#EXTM3".as_slice();
        assert!(!HlsManager::is_http_live_streaming(&mut too_short));

        let mut failing = FailingPeekStream;
        assert!(!HlsManager::is_http_live_streaming(&mut failing));
    }

    #[test]
    fn enforces_8192_byte_peek_window_and_handles_nested_hashes() {
        let mut past_limit = Vec::with_capacity(HLS_PEEK_MAX_BYTES + 64);
        past_limit.extend_from_slice(b"#EXTM3U\n");
        past_limit.resize(HLS_PEEK_MAX_BYTES, b' ');
        past_limit.extend_from_slice(b"#EXT-X-TARGETDURATION:6\n");
        assert!(!HlsManager::is_http_live_streaming(&mut past_limit));

        let mut nested = b"#EXTM3U\n#EXT-X-#EXT-X-KEY:METHOD=NONE\n".as_slice();
        assert!(HlsManager::is_http_live_streaming(&mut nested));

        let mut trailing_prefix = b"#EXTM3U\n#EXT-X-".as_slice();
        assert!(!HlsManager::is_http_live_streaming(&mut trailing_prefix));
    }

    #[test]
    fn constructs_hls_manager_with_playlist_and_logic_type() {
        let mut playlist = HlsPlaylistDescriptor::new("https://example.com/master.m3u8");
        playlist.duration = vlc_tick_from_sec(120);
        playlist.meta.set("title", "Live Stream");

        let mgr = HLSManager::new(
            "adaptive",
            "shared",
            playlist,
            "hls-factory",
            AdaptationLogicType::RateBased,
        );

        assert_eq!(mgr.demux_name(), "adaptive");
        assert_eq!(mgr.resources_tag(), "shared");
        assert_eq!(mgr.stream_factory_tag(), "hls-factory");
        assert_eq!(mgr.logic_type(), AdaptationLogicType::RateBased);
        assert_eq!(mgr.playlist().url, "https://example.com/master.m3u8");
        assert_eq!(sec_from_vlc_tick(mgr.playlist().duration), 120);
        assert_eq!(mgr.playlist().meta.get("title"), Some("Live Stream"));
    }
}
