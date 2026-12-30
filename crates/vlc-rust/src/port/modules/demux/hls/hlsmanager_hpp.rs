//! Pure-Rust port of `videolan/vlc` `modules/demux/hls/HLSManager.hpp`.
//!
//! Copyright © 2015 VideoLAN and VLC authors
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).
//!
//! Provides `HLSManager` (subclass of `adaptive::PlaylistManager` in C++) along
//! with its self-contained configuration, playlist descriptor, adaptation logic
//! selector, stream factory trait, and `#EXTM3U` / `#EXT-X-*` HTTP Live
//! Streaming detection logic.

use std::fmt;
use std::io::{Read, Seek, SeekFrom};

use crate::prelude::*;

/// Required HLS playlist header prefix (`#EXTM3U`).
pub const HLS_M3U8_HEADER: &[u8; 7] = b"#EXTM3U";

/// Tag prefix scanned by `HLSManager::is_http_live_streaming`.
pub const HLS_EXT_X_PREFIX: &[u8; 6] = b"EXT-X-";

/// Maximum number of leading bytes inspected when probing a stream for HLS.
pub const HLS_PEEK_LIMIT: usize = 8192;

/// Recognized `#EXT-X-*` tags checked during HLS playlist probing.
pub const HLS_KNOWN_TAGS: [&str; 9] = [
    "TARGETDURATION",
    "MEDIA-SEQUENCE",
    "KEY",
    "ALLOW-CACHE",
    "ENDLIST",
    "STREAM-INF",
    "MEDIA",
    "DISCONTINUITY",
    "VERSION",
];

/// Adaptation logic selection (`adaptive::logic::AbstractAdaptationLogic::LogicType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum LogicType {
    #[default]
    Default = 0,
    AlwaysBest = 1,
    AlwaysLowest = 2,
    RateBased = 3,
    FixedRate = 4,
    Predictive = 5,
    NearOptimal = 6,
}

impl LogicType {
    /// Converts a raw integer option value into a `LogicType`.
    pub const fn from_i64(value: i64) -> Option<Self> {
        match value {
            0 => Some(Self::Default),
            1 => Some(Self::AlwaysBest),
            2 => Some(Self::AlwaysLowest),
            3 => Some(Self::RateBased),
            4 => Some(Self::FixedRate),
            5 => Some(Self::Predictive),
            6 => Some(Self::NearOptimal),
            _ => None,
        }
    }

    /// Returns the VLC string identifier for this adaptation logic type.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::AlwaysBest => "highest",
            Self::AlwaysLowest => "lowest",
            Self::RateBased => "rate",
            Self::FixedRate => "fixedrate",
            Self::Predictive => "predictive",
            Self::NearOptimal => "nearoptimal",
        }
    }
}

impl fmt::Display for LogicType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Demuxer descriptor passed to `HLSManager` (`demux_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemuxDescriptor {
    pub url: String,
    pub mime_type: Option<String>,
    pub can_seek: bool,
    pub meta: VlcMeta,
}

impl DemuxDescriptor {
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            mime_type: None,
            can_seek: true,
            meta: VlcMeta::new(),
        }
    }
}

/// Shared adaptive streaming resources (`adaptive::SharedResources`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedResources {
    pub user_agent: String,
    pub max_connections: usize,
    pub connection_timeout: VlcTick,
}

impl Default for SharedResources {
    fn default() -> Self {
        Self {
            user_agent: String::from("VLC/MediaStrike"),
            max_connections: 4,
            connection_timeout: vlc_tick_from_sec(10),
        }
    }
}

/// HLS playlist model (`hls::playlist::M3U8`, derived from `BasePlaylist`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct M3U8 {
    pub url: String,
    pub target_duration: VlcTick,
    pub media_sequence: u64,
    pub version: u32,
    pub end_list: bool,
    pub allow_cache: bool,
    pub max_bitrate: u64,
    pub min_update_period: VlcTick,
    pub meta: VlcMeta,
}

impl Default for M3U8 {
    fn default() -> Self {
        Self {
            url: String::new(),
            target_duration: VLC_TICK_INVALID,
            media_sequence: 0,
            version: 1,
            end_list: false,
            allow_cache: true,
            max_bitrate: 0,
            min_update_period: vlc_tick_from_sec(2),
            meta: VlcMeta::new(),
        }
    }
}

impl M3U8 {
    /// Creates a new `M3U8` playlist associated with a base URL.
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            ..Self::default()
        }
    }

    /// Mirrors `M3U8::isLive() const`: an HLS playlist is live until `#EXT-X-ENDLIST` is seen.
    pub const fn is_live(&self) -> bool {
        !self.end_list
    }
}

/// Stream factory contract (`adaptive::AbstractStreamFactory`).
pub trait AbstractStreamFactory: fmt::Debug {
    /// Returns a human-readable factory name (e.g. `"hls"`).
    fn factory_name(&self) -> &'static str;

    /// Returns whether this factory can build streams of the given category.
    fn supports_category(&self, category: EsCategory) -> bool;
}

/// Default HLS stream factory implementation.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct HlsStreamFactory;

impl AbstractStreamFactory for HlsStreamFactory {
    fn factory_name(&self) -> &'static str {
        "hls"
    }

    fn supports_category(&self, category: EsCategory) -> bool {
        matches!(
            category,
            EsCategory::Video | EsCategory::Audio | EsCategory::Spu | EsCategory::Data
        )
    }
}

/// Lifecycle state of a `PlaylistManager` / `HLSManager`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ManagerState {
    #[default]
    Created,
    Initialized,
    Started,
    Stopped,
}

/// Base playlist manager contract (`adaptive::PlaylistManager`).
pub trait PlaylistManager {
    /// Initializes internal periods, streams, and adaptation logic.
    fn init(&mut self, preparse: bool) -> VlcResult<()>;

    /// Starts playlist buffering and demux scheduling.
    fn start(&mut self) -> VlcResult<()>;

    /// Returns `true` if the manager is currently running.
    fn started(&self) -> bool;

    /// Stops playback and buffering cleanly.
    fn stop(&mut self);

    /// Returns `true` when the playlist requires a reload (typically live playlists).
    fn needs_update(&self) -> bool;

    /// Performs a playlist update step and advances `last_update`.
    fn update_playlist(&mut self, now: VlcTick) -> VlcResult<bool>;

    /// Schedules the next playlist refresh timestamp.
    fn schedule_next_update(&mut self, now: VlcTick);

    /// Preparses playlist metadata prior to active playback.
    fn preparse_playlist(&mut self) -> VlcResult<()>;
}

/// HLS-specific playlist manager (`hls::HLSManager : public adaptive::PlaylistManager`).
#[derive(Debug)]
pub struct HLSManager<F: AbstractStreamFactory = HlsStreamFactory> {
    demux: DemuxDescriptor,
    resources: SharedResources,
    playlist: M3U8,
    stream_factory: F,
    logic_type: LogicType,
    state: ManagerState,
    preparsing: bool,
    live_paused: bool,
    failed_updates: u32,
    next_playlist_update: VlcTick,
    last_update: VlcTick,
    current_time: VlcTick,
}

impl<F: AbstractStreamFactory> HLSManager<F> {
    /// Constructs a new `HLSManager` mirroring `HLSManager::HLSManager(...)`.
    pub fn new(
        demux: DemuxDescriptor,
        resources: SharedResources,
        playlist: M3U8,
        stream_factory: F,
        logic_type: LogicType,
    ) -> Self {
        Self {
            demux,
            resources,
            playlist,
            stream_factory,
            logic_type,
            state: ManagerState::Created,
            preparsing: false,
            live_paused: false,
            failed_updates: 0,
            next_playlist_update: VLC_TICK_INVALID,
            last_update: VLC_TICK_INVALID,
            current_time: VLC_TICK_0,
        }
    }

    /// Inspects up to `HLS_PEEK_LIMIT` bytes to determine whether the payload
    /// is an HTTP Live Streaming (`#EXTM3U` + `#EXT-X-<tag>`) playlist.
    ///
    /// Mirrors `HLSManager::isHTTPLiveStreaming(stream_t *)`.
    pub fn is_http_live_streaming(data: &[u8]) -> bool {
        if data.len() < HLS_M3U8_HEADER.len() || &data[..7] != HLS_M3U8_HEADER {
            return false;
        }

        let limit = data.len().min(HLS_PEEK_LIMIT);
        let mut cursor = &data[HLS_M3U8_HEADER.len()..limit];

        while !cursor.is_empty() {
            let first = cursor[0];
            cursor = &cursor[1..];
            if first != b'#' {
                continue;
            }

            if cursor.len() < HLS_EXT_X_PREFIX.len() {
                continue;
            }

            if &cursor[..HLS_EXT_X_PREFIX.len()] != HLS_EXT_X_PREFIX {
                continue;
            }

            cursor = &cursor[HLS_EXT_X_PREFIX.len()..];

            for tag in HLS_KNOWN_TAGS {
                let tag_bytes = tag.as_bytes();
                if cursor.len() >= tag_bytes.len() && &cursor[..tag_bytes.len()] == tag_bytes {
                    return true;
                }
            }
        }

        false
    }

    /// Probes a seekable byte stream without consuming its read position.
    pub fn is_http_live_streaming_stream<R: Read + Seek>(stream: &mut R) -> VlcResult<bool> {
        let start_pos = stream
            .stream_position()
            .map_err(|e| VlcError::Io(e.to_string()))?;

        let mut buf = vec![0u8; HLS_PEEK_LIMIT];
        let mut read_total = 0usize;
        while read_total < buf.len() {
            match stream.read(&mut buf[read_total..]) {
                Ok(0) => break,
                Ok(n) => read_total += n,
                Err(e) => {
                    let _ = stream.seek(SeekFrom::Start(start_pos));
                    return Err(VlcError::Io(e.to_string()));
                }
            }
        }

        stream
            .seek(SeekFrom::Start(start_pos))
            .map_err(|e| VlcError::Io(e.to_string()))?;

        Ok(Self::is_http_live_streaming(&buf[..read_total]))
    }

    /// Returns the demux descriptor.
    pub fn demux(&self) -> &DemuxDescriptor {
        &self.demux
    }

    /// Returns the shared adaptive resources.
    pub fn resources(&self) -> &SharedResources {
        &self.resources
    }

    /// Returns an immutable reference to the M3U8 playlist.
    pub fn playlist(&self) -> &M3U8 {
        &self.playlist
    }

    /// Returns a mutable reference to the M3U8 playlist.
    pub fn playlist_mut(&mut self) -> &mut M3U8 {
        &mut self.playlist
    }

    /// Returns the active stream factory.
    pub fn stream_factory(&self) -> &F {
        &self.stream_factory
    }

    /// Returns the configured adaptation logic type.
    pub const fn logic_type(&self) -> LogicType {
        self.logic_type
    }

    /// Returns the current lifecycle state.
    pub const fn state(&self) -> ManagerState {
        self.state
    }

    /// Sets live pause state.
    pub fn set_live_pause(&mut self, paused: bool) {
        self.live_paused = paused;
    }

    /// Returns whether live playback is paused.
    pub const fn is_live_paused(&self) -> bool {
        self.live_paused
    }

    /// Returns the number of consecutive failed playlist updates.
    pub const fn failed_updates(&self) -> u32 {
        self.failed_updates
    }

    /// Records a failed playlist update attempt.
    pub fn record_failed_update(&mut self) {
        self.failed_updates = self.failed_updates.saturating_add(1);
    }

    /// Returns the scheduled timestamp for the next playlist update.
    pub const fn next_playlist_update(&self) -> VlcTick {
        self.next_playlist_update
    }

    /// Returns the current playback tick.
    pub const fn current_time(&self) -> VlcTick {
        self.current_time
    }
}

impl<F: AbstractStreamFactory> PlaylistManager for HLSManager<F> {
    fn init(&mut self, preparse: bool) -> VlcResult<()> {
        if self.playlist.url.is_empty() && self.demux.url.is_empty() {
            return Err(VlcError::InvalidArg(String::from(
                "HLSManager requires a non-empty playlist or demux URL",
            )));
        }
        self.preparsing = preparse;
        self.state = ManagerState::Initialized;
        if preparse {
            self.preparse_playlist()?;
        }
        Ok(())
    }

    fn start(&mut self) -> VlcResult<()> {
        match self.state {
            ManagerState::Created => {
                self.init(false)?;
                self.state = ManagerState::Started;
                Ok(())
            }
            ManagerState::Initialized | ManagerState::Started => {
                self.state = ManagerState::Started;
                Ok(())
            }
            ManagerState::Stopped => Err(VlcError::Generic(String::from(
                "cannot restart a stopped HLSManager",
            ))),
        }
    }

    fn started(&self) -> bool {
        self.state == ManagerState::Started
    }

    fn stop(&mut self) {
        self.state = ManagerState::Stopped;
        self.preparsing = false;
    }

    fn needs_update(&self) -> bool {
        self.playlist.is_live() && self.state == ManagerState::Started && !self.live_paused
    }

    fn update_playlist(&mut self, now: VlcTick) -> VlcResult<bool> {
        if !self.needs_update() {
            return Ok(false);
        }
        self.last_update = now;
        self.failed_updates = 0;
        self.schedule_next_update(now);
        Ok(true)
    }

    fn schedule_next_update(&mut self, now: VlcTick) {
        let interval = if self.playlist.target_duration > VLC_TICK_INVALID {
            self.playlist.target_duration
        } else if self.playlist.min_update_period > VLC_TICK_INVALID {
            self.playlist.min_update_period
        } else {
            vlc_tick_from_sec(2)
        };
        let backoff_shift = self.failed_updates.min(4);
        let scaled = interval.saturating_mul(1i64 << backoff_shift);
        self.next_playlist_update = now.saturating_add(scaled);
    }

    fn preparse_playlist(&mut self) -> VlcResult<()> {
        if self.playlist.url.is_empty() {
            self.playlist.url = self.demux.url.clone();
        }
        self.preparsing = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn detects_valid_hls_master_and_media_playlists() {
        let master = b"#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-STREAM-INF:BANDWIDTH=1280000\nlow.m3u8\n";
        let media = b"#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXT-X-MEDIA-SEQUENCE:42\n#EXTINF:6.0,\nseg0.ts\n#EXT-X-ENDLIST\n";

        assert!(HLSManager::<HlsStreamFactory>::is_http_live_streaming(master));
        assert!(HLSManager::<HlsStreamFactory>::is_http_live_streaming(media));
    }

    #[test]
    fn rejects_non_hls_and_oversized_offset_playlists() {
        let plain_m3u = b"#EXTM3U\n#EXTINF:123,Sample Artist - Sample title\ntrack.mp3\n";
        assert!(!HLSManager::<HlsStreamFactory>::is_http_live_streaming(plain_m3u));

        let missing_header = b"#EXT-X-TARGETDURATION:10\n";
        assert!(!HLSManager::<HlsStreamFactory>::is_http_live_streaming(
            missing_header
        ));

        let mut past_limit = Vec::from(&b"#EXTM3U\n"[..]);
        past_limit.resize(HLS_PEEK_LIMIT + 32, b' ');
        past_limit.extend_from_slice(b"\n#EXT-X-VERSION:3\n");
        assert!(!HLSManager::<HlsStreamFactory>::is_http_live_streaming(
            &past_limit
        ));
    }

    #[test]
    fn stream_probe_restores_cursor_position() {
        let payload = b"    #EXTM3U\n#EXT-X-ENDLIST\n";
        let mut cursor = Cursor::new(&payload[..]);
        cursor.seek(SeekFrom::Start(4)).expect("seek should succeed");

        let detected = HLSManager::<HlsStreamFactory>::is_http_live_streaming_stream(&mut cursor)
            .expect("probe should succeed");
        assert!(detected);
        assert_eq!(cursor.position(), 4);
    }

    #[test]
    fn lifecycle_and_live_playlist_update_scheduling() {
        let mut m3u8 = M3U8::new("https://example.invalid/live.m3u8");
        m3u8.target_duration = vlc_tick_from_sec(6);
        assert!(m3u8.is_live());

        let mut manager = HLSManager::new(
            DemuxDescriptor::new("https://example.invalid/live.m3u8"),
            SharedResources::default(),
            m3u8,
            HlsStreamFactory,
            LogicType::RateBased,
        );

        assert_eq!(manager.state(), ManagerState::Created);
        assert!(!manager.started());
        assert_eq!(manager.logic_type(), LogicType::RateBased);

        manager.start().expect("start should succeed");
        assert!(manager.started());
        assert!(manager.needs_update());

        let now = vlc_tick_from_sec(100);
        assert!(manager.update_playlist(now).expect("update should succeed"));
        assert_eq!(manager.next_playlist_update(), vlc_tick_from_sec(106));

        manager.playlist_mut().end_list = true;
        assert!(!manager.playlist().is_live());
        assert!(!manager.needs_update());

        manager.stop();
        assert_eq!(manager.state(), ManagerState::Stopped);
        assert!(manager.start().is_err());
    }
}
