//! Pure-Rust port of `videolan/vlc` [`modules/demux/smooth/SmoothManager.cpp`].
//!
//! Upstream provenance:
//! - Source: `modules/demux/smooth/SmoothManager.cpp` (with class interface from
//!   `modules/demux/smooth/SmoothManager.hpp`)
//! - Copyright © 2015 - VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Manages Microsoft Smooth Streaming playlist updates, update scheduling
//! based on buffered ahead time and `minUpdatePeriod`, live stream
//! reactivation, manifest retrieval/parsing, and Smooth Streaming root-tag /
//! MIME-type detection.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Expected XML root element name for Microsoft Smooth Streaming manifests.
pub const SMOOTH_ROOT_ELEMENT: &str = "SmoothStreamingMedia";

/// Canonical MIME type for Smooth Streaming client manifests.
pub const SMOOTH_MIME_TYPE: &str = "application/vnd.ms-sstr+xml";

/// Minimum playlist refresh interval enforced by `SmoothManager::scheduleNextUpdate`.
pub const MIN_UPDATE_INTERVAL: VlcTick = vlc_tick_from_sec(5);

/// Maximum consecutive failed playlist updates before `PlaylistManager::needsUpdate` stops retrying.
pub const MAX_FAILED_UPDATES: i32 = 3;

/// Adaptation logic strategy (`adaptive::logic::AbstractAdaptationLogic::LogicType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AdaptationLogicType {
    #[default]
    Default,
    AlwaysBest,
    AlwaysLowest,
    RateBased,
    FixedRate,
    Predictive,
    NearOptimal,
}

/// Adaptive HTTP retrieval chunk kind (`adaptive::http::ChunkType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ChunkType {
    Init,
    Segment,
    Index,
    Playlist,
}

/// Lightweight parsed XML DOM node mirroring `adaptive::xml::Node`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XmlNode {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<XmlNode>,
}

impl XmlNode {
    /// Creates an empty XML node with the given element name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            attributes: Vec::new(),
            children: Vec::new(),
        }
    }

    /// Returns the element name (`xml::Node::getName()`).
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// Looks up an attribute value by name.
    pub fn get_attribute(&self, key: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// Parses the root element (name and attributes) from an XML byte buffer.
///
/// Mirrors the `vlc_stream_MemoryNew` + `xml::DOMParser::parse(true)` +
/// `getRootNode()` sequence used by `SmoothManager::fetchManifest`.
pub fn parse_xml_root_node(data: &[u8]) -> VlcResult<XmlNode> {
    let text = std::str::from_utf8(data)
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 in XML manifest: {e}")))?;
    let mut rest = text.strip_prefix('\u{FEFF}').unwrap_or(text);

    loop {
        rest = rest.trim_start();
        if let Some(after_pi) = rest.strip_prefix("<?") {
            let Some(end) = after_pi.find("?>") else {
                return Err(VlcError::Generic("unterminated XML processing instruction".into()));
            };
            rest = &after_pi[end + 2..];
        } else if let Some(after_comment) = rest.strip_prefix("<!--") {
            let Some(end) = after_comment.find("-->") else {
                return Err(VlcError::Generic("unterminated XML comment".into()));
            };
            rest = &after_comment[end + 3..];
        } else if let Some(after_decl) = rest.strip_prefix("<!") {
            let Some(end) = after_decl.find('>') else {
                return Err(VlcError::Generic("unterminated XML declaration".into()));
            };
            rest = &after_decl[end + 1..];
        } else {
            break;
        }
    }

    let after_lt = rest
        .strip_prefix('<')
        .ok_or_else(|| VlcError::Generic("missing XML root element".into()))?;
    if after_lt.starts_with('/') {
        return Err(VlcError::Generic("unexpected closing XML tag at root".into()));
    }

    let name_end = after_lt
        .find(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
        .ok_or_else(|| VlcError::Generic("unterminated XML root opening tag".into()))?;
    let name = &after_lt[..name_end];
    if name.is_empty() {
        return Err(VlcError::Generic("empty XML root element name".into()));
    }

    let mut node = XmlNode::new(name);
    let mut attr_rest = &after_lt[name_end..];

    loop {
        attr_rest = attr_rest.trim_start();
        if attr_rest.is_empty() {
            return Err(VlcError::Generic("unterminated XML root tag attributes".into()));
        }
        if attr_rest.starts_with('>') || attr_rest.starts_with("/>") {
            break;
        }

        let eq_pos = attr_rest
            .find('=')
            .ok_or_else(|| VlcError::Generic("malformed XML attribute".into()))?;
        let attr_name = attr_rest[..eq_pos].trim();
        if attr_name.is_empty() {
            return Err(VlcError::Generic("empty XML attribute name".into()));
        }

        let after_eq = attr_rest[eq_pos + 1..].trim_start();
        let mut chars = after_eq.chars();
        let quote = chars
            .next()
            .filter(|&c| c == '"' || c == '\'')
            .ok_or_else(|| VlcError::Generic("expected quoted XML attribute value".into()))?;
        let val_start = &after_eq[quote.len_utf8()..];
        let val_end = val_start
            .find(quote)
            .ok_or_else(|| VlcError::Generic("unterminated XML attribute value".into()))?;
        let attr_val = &val_start[..val_end];
        node.attributes
            .push((attr_name.to_string(), attr_val.to_string()));
        attr_rest = &val_start[val_end + quote.len_utf8()..];
    }

    Ok(node)
}

/// Playlist manifest contract mirroring `smooth::playlist::Manifest` / `BasePlaylist`.
pub trait SmoothManifest {
    /// Returns `true` if this manifest describes a live stream (`Manifest::isLive`).
    fn is_live(&self) -> bool;

    /// Returns `true` if playlist updates are enabled (`BasePlaylist::needsUpdates`).
    fn needs_updates(&self) -> bool;

    /// Returns the manifest's minimum update period (`BasePlaylist::minUpdatePeriod`).
    fn min_update_period(&self) -> VlcTick;

    /// Merges timeline/segment updates from a newly fetched manifest (`updateWith`).
    fn update_with(&mut self, other: &Self);

    /// Emits release-mode diagnostic dump (`playlist->debug()`).
    fn debug_log(&self) {}
}

/// Concrete Smooth Streaming manifest representation.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BasicManifest {
    pub live: bool,
    pub updates_enabled: bool,
    pub min_update_period: VlcTick,
    pub revision: u64,
    pub duration: VlcTick,
}

impl SmoothManifest for BasicManifest {
    fn is_live(&self) -> bool {
        self.live
    }

    fn needs_updates(&self) -> bool {
        self.updates_enabled
    }

    fn min_update_period(&self) -> VlcTick {
        self.min_update_period
    }

    fn update_with(&mut self, other: &Self) {
        self.live = other.live;
        self.updates_enabled = other.updates_enabled;
        self.min_update_period = other.min_update_period;
        self.revision = other.revision;
        self.duration = other.duration;
    }
}

/// Stream abstraction mirroring `adaptive::AbstractStream` methods used by `SmoothManager`.
pub trait SmoothStream {
    fn is_valid(&self) -> bool;
    fn is_disabled(&self) -> bool;
    fn is_selected(&self) -> bool;
    fn get_min_ahead_time(&self) -> VlcTick;
    fn reactivate(&mut self, resume_time: VlcTick) -> bool;
}

/// Concrete Smooth Streaming track/stream state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BasicSmoothStream {
    pub valid: bool,
    pub disabled: bool,
    pub selected: bool,
    pub min_ahead_time: VlcTick,
    pub reactivated_at: Option<VlcTick>,
}

impl Default for BasicSmoothStream {
    fn default() -> Self {
        Self {
            valid: true,
            disabled: false,
            selected: true,
            min_ahead_time: 0,
            reactivated_at: None,
        }
    }
}

impl SmoothStream for BasicSmoothStream {
    fn is_valid(&self) -> bool {
        self.valid
    }

    fn is_disabled(&self) -> bool {
        self.disabled
    }

    fn is_selected(&self) -> bool {
        self.selected
    }

    fn get_min_ahead_time(&self) -> VlcTick {
        self.min_ahead_time
    }

    fn reactivate(&mut self, resume_time: VlcTick) -> bool {
        if !self.valid {
            return false;
        }
        self.disabled = false;
        self.reactivated_at = Some(resume_time);
        true
    }
}

/// Retrieval and manifest-parsing backend for `SmoothManager::fetchManifest`.
pub trait ManifestSource<M: SmoothManifest> {
    /// Downloads the playlist bytes (`Retrieve::HTTP(resources, ChunkType::Playlist, url)`).
    fn retrieve_http(&mut self, chunk_type: ChunkType, url: &str) -> VlcResult<VlcFrame>;

    /// Parses a `Manifest` from the parsed XML root node (`ManifestParser::parse`).
    fn parse_manifest(&mut self, root: &XmlNode, playlist_url: &str) -> VlcResult<M>;
}

/// Microsoft Smooth Streaming playlist manager (`smooth::SmoothManager`).
#[derive(Debug, Clone)]
pub struct SmoothManager<M: SmoothManifest, S: SmoothStream, F: ManifestSource<M>> {
    pub playlist_url: String,
    pub logic_type: AdaptationLogicType,
    pub playlist: M,
    pub streams: Vec<S>,
    pub fetcher: F,
    /// Scheduled Unix epoch second for the next manifest refresh (`0` = unset).
    pub next_playlist_update: i64,
    /// Consecutive playlist update failure count (`PlaylistManager::failedupdates`).
    pub failed_updates: i32,
    /// Current continuous resume position passed to `AbstractStream::reactivate`.
    pub resume_position: VlcTick,
    /// Most recent debug message emitted by `schedule_next_update`.
    pub last_debug_log: Option<String>,
}

impl<M: SmoothManifest, S: SmoothStream, F: ManifestSource<M>> SmoothManager<M, S, F> {
    /// Constructs a new `SmoothManager` (`SmoothManager::SmoothManager`).
    pub fn new(
        playlist_url: impl Into<String>,
        playlist: M,
        fetcher: F,
        logic_type: AdaptationLogicType,
    ) -> Self {
        Self {
            playlist_url: playlist_url.into(),
            logic_type,
            playlist,
            streams: Vec::new(),
            fetcher,
            next_playlist_update: 0,
            failed_updates: 0,
            resume_position: VLC_TICK_INVALID,
            last_debug_log: None,
        }
    }

    /// Registers a managed stream (`PlaylistManager::streams`).
    pub fn add_stream(&mut self, stream: S) {
        self.streams.push(stream);
    }

    /// Returns the smallest positive `min_ahead_time` across active selected streams
    /// (`PlaylistManager::getMinAheadTime`).
    pub fn get_min_ahead_time(&self) -> VlcTick {
        let mut minbuffer: VlcTick = 0;
        for st in &self.streams {
            if st.is_valid() && !st.is_disabled() && st.is_selected() {
                let m = st.get_min_ahead_time();
                if m > 0 && (m < minbuffer || minbuffer == 0) {
                    minbuffer = m;
                }
            }
        }
        minbuffer
    }

    /// Retrieves and parses a fresh manifest (`SmoothManager::fetchManifest`).
    pub fn fetch_manifest(&mut self) -> VlcResult<M> {
        if self.playlist_url.is_empty() {
            return Err(VlcError::InvalidArg("empty playlist URL".to_string()));
        }

        let block = self
            .fetcher
            .retrieve_http(ChunkType::Playlist, &self.playlist_url)?;
        if block.data.is_empty() {
            return Err(VlcError::Eof);
        }

        let root = parse_xml_root_node(&block.data)?;
        self.fetcher.parse_manifest(&root, &self.playlist_url)
    }

    /// Updates the playlist if any active selected stream has `< 1` tick ahead
    /// (`SmoothManager::updatePlaylist()`).
    pub fn update_playlist(&mut self) -> bool {
        let mut b_playlist_empty = false;
        // Trigger full playlist update in case we cannot get next segment from atom.
        for st in &self.streams {
            let m = st.get_min_ahead_time();
            if !st.is_valid() || st.is_disabled() || !st.is_selected() {
                continue;
            } else if m < 1 {
                b_playlist_empty = true;
                break;
            }
        }
        self.update_playlist_with_force(b_playlist_empty)
    }

    /// Updates the playlist from the remote manifest when `force_manifest` and
    /// `next_playlist_update != 0` (`SmoothManager::updatePlaylist(bool forcemanifest)`).
    pub fn update_playlist_with_force(&mut self, force_manifest: bool) -> bool {
        // Timelines updates should be inlined in tfrf atoms.
        // We'll just care about pruning live timeline then.
        if force_manifest && self.next_playlist_update != 0 {
            match self.fetch_manifest() {
                Ok(new_manifest) => {
                    self.playlist.update_with(&new_manifest);
                    if cfg!(not(debug_assertions)) {
                        self.playlist.debug_log();
                    }
                }
                Err(_) => return false,
            }
        }
        true
    }

    /// Schedules the next manifest update using the current wall-clock time
    /// (`SmoothManager::scheduleNextUpdate`).
    pub fn schedule_next_update(&mut self) {
        self.schedule_next_update_at(current_unix_seconds());
    }

    /// Deterministic core of `SmoothManager::scheduleNextUpdate` for an explicit
    /// Unix timestamp `now_secs`.
    pub fn schedule_next_update_at(&mut self, now_secs: i64) {
        let mut minbuffer = self.get_min_ahead_time() / 2;

        let min_period = self.playlist.min_update_period();
        if min_period > minbuffer {
            minbuffer = min_period;
        }

        if minbuffer < MIN_UPDATE_INTERVAL {
            minbuffer = MIN_UPDATE_INTERVAL;
        }

        self.next_playlist_update = now_secs.saturating_add(sec_from_vlc_tick(minbuffer));
        let delta = self.next_playlist_update.saturating_sub(now_secs);
        self.last_debug_log = Some(format!("Updated playlist, next update in {delta}s"));
    }

    /// Checks whether the playlist currently needs an update using the current
    /// wall-clock time (`SmoothManager::needsUpdate`).
    pub fn needs_update(&self) -> bool {
        self.needs_update_at(current_unix_seconds())
    }

    /// Deterministic core of `SmoothManager::needsUpdate` for an explicit Unix
    /// timestamp `now_secs`.
    pub fn needs_update_at(&self, now_secs: i64) -> bool {
        if self.next_playlist_update != 0 && now_secs < self.next_playlist_update {
            return false;
        }

        self.playlist.needs_updates()
            && self.playlist.is_live()
            && self.failed_updates < MAX_FAILED_UPDATES
    }

    /// Reactivates the stream at `stream_index`, refreshing a live manifest first
    /// (`SmoothManager::reactivateStream`).
    pub fn reactivate_stream(&mut self, stream_index: usize) -> bool {
        if self.playlist.is_live() {
            let _ = self.update_playlist_with_force(true);
        }
        match self.streams.get_mut(stream_index) {
            Some(stream) => stream.reactivate(self.resume_position),
            None => false,
        }
    }

    /// Returns `true` if `root` is a Smooth Streaming manifest root node
    /// (`SmoothManager::isSmoothStreaming`).
    pub fn is_smooth_streaming(root: &XmlNode) -> bool {
        root.get_name() == SMOOTH_ROOT_ELEMENT
    }

    /// Returns `true` if `mime` matches the Smooth Streaming manifest MIME type
    /// (`SmoothManager::mimeMatched`).
    pub fn mime_matched(mime: &str) -> bool {
        mime == SMOOTH_MIME_TYPE
    }
}

fn current_unix_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockFetcher {
        response: VlcResult<Vec<u8>>,
        parsed_manifest: VlcResult<BasicManifest>,
        fetch_count: usize,
    }

    impl MockFetcher {
        fn new(xml: &str, manifest: BasicManifest) -> Self {
            Self {
                response: Ok(xml.as_bytes().to_vec()),
                parsed_manifest: Ok(manifest),
                fetch_count: 0,
            }
        }
    }

    impl ManifestSource<BasicManifest> for MockFetcher {
        fn retrieve_http(&mut self, chunk_type: ChunkType, _url: &str) -> VlcResult<VlcFrame> {
            assert_eq!(chunk_type, ChunkType::Playlist);
            self.fetch_count += 1;
            self.response.clone().map(VlcFrame::new)
        }

        fn parse_manifest(&mut self, root: &XmlNode, _playlist_url: &str) -> VlcResult<BasicManifest> {
            if !SmoothManager::<BasicManifest, BasicSmoothStream, Self>::is_smooth_streaming(root) {
                return Err(VlcError::Unsupported(format!(
                    "unexpected root element: {}",
                    root.get_name()
                )));
            }
            self.parsed_manifest.clone()
        }
    }

    fn make_manager(
        playlist: BasicManifest,
        fetcher: MockFetcher,
    ) -> SmoothManager<BasicManifest, BasicSmoothStream, MockFetcher> {
        SmoothManager::new(
            "https://example.invalid/Manifest",
            playlist,
            fetcher,
            AdaptationLogicType::RateBased,
        )
    }

    #[test]
    fn test_mime_and_root_element_matching() {
        assert!(SmoothManager::<BasicManifest, BasicSmoothStream, MockFetcher>::mime_matched(
            "application/vnd.ms-sstr+xml"
        ));
        assert!(!SmoothManager::<BasicManifest, BasicSmoothStream, MockFetcher>::mime_matched(
            "application/dash+xml"
        ));

        let xml = "\u{FEFF}<?xml version=\"1.0\" encoding=\"utf-8\"?><!-- smooth --><SmoothStreamingMedia MajorVersion=\"2\" MinorVersion=\"1\" IsLive=\"TRUE\"></SmoothStreamingMedia>";
        let root = parse_xml_root_node(xml.as_bytes()).expect("valid XML root");
        assert!(SmoothManager::<BasicManifest, BasicSmoothStream, MockFetcher>::is_smooth_streaming(
            &root
        ));
        assert_eq!(root.get_attribute("IsLive"), Some("TRUE"));

        let dash_root = XmlNode::new("MPD");
        assert!(!SmoothManager::<BasicManifest, BasicSmoothStream, MockFetcher>::is_smooth_streaming(
            &dash_root
        ));
    }

    #[test]
    fn test_schedule_next_update_bounds_and_periods() {
        let fetcher = MockFetcher::new("<SmoothStreamingMedia/>", BasicManifest::default());
        let mut mgr = make_manager(
            BasicManifest {
                live: true,
                updates_enabled: true,
                min_update_period: vlc_tick_from_sec(2),
                revision: 1,
                duration: 0,
            },
            fetcher,
        );
        mgr.add_stream(BasicSmoothStream {
            min_ahead_time: vlc_tick_from_sec(4),
            ..Default::default()
        });

        // min_ahead / 2 = 2s, min_update_period = 2s -> clamped to 5s minimum.
        mgr.schedule_next_update_at(1_000);
        assert_eq!(mgr.next_playlist_update, 1_005);
        assert_eq!(
            mgr.last_debug_log.as_deref(),
            Some("Updated playlist, next update in 5s")
        );

        // min_ahead / 2 = 12s exceeds both 5s minimum and 2s min_update_period.
        mgr.streams[0].min_ahead_time = vlc_tick_from_sec(24);
        mgr.schedule_next_update_at(1_000);
        assert_eq!(mgr.next_playlist_update, 1_012);

        // min_update_period = 20s overrides smaller min_ahead / 2 = 12s.
        mgr.playlist.min_update_period = vlc_tick_from_sec(20);
        mgr.schedule_next_update_at(1_000);
        assert_eq!(mgr.next_playlist_update, 1_020);
    }

    #[test]
    fn test_needs_update_time_gate_and_failure_limit() {
        let fetcher = MockFetcher::new("<SmoothStreamingMedia/>", BasicManifest::default());
        let mut mgr = make_manager(
            BasicManifest {
                live: true,
                updates_enabled: true,
                min_update_period: vlc_tick_from_sec(5),
                revision: 1,
                duration: 0,
            },
            fetcher,
        );

        // When next_playlist_update == 0, delegates to PlaylistManager::needsUpdate().
        assert!(mgr.needs_update_at(500));

        mgr.next_playlist_update = 1_000;
        assert!(!mgr.needs_update_at(999));
        assert!(mgr.needs_update_at(1_000));

        mgr.failed_updates = MAX_FAILED_UPDATES;
        assert!(!mgr.needs_update_at(1_000));

        mgr.failed_updates = 0;
        mgr.playlist.live = false;
        assert!(!mgr.needs_update_at(1_000));
    }

    #[test]
    fn test_update_playlist_and_reactivate_stream() {
        let updated_manifest = BasicManifest {
            live: true,
            updates_enabled: true,
            min_update_period: vlc_tick_from_sec(8),
            revision: 42,
            duration: vlc_tick_from_sec(120),
        };
        let fetcher = MockFetcher::new(
            "<SmoothStreamingMedia MajorVersion=\"2\"/>",
            updated_manifest.clone(),
        );
        let mut mgr = make_manager(
            BasicManifest {
                live: true,
                updates_enabled: true,
                min_update_period: vlc_tick_from_sec(5),
                revision: 1,
                duration: 0,
            },
            fetcher,
        );
        mgr.next_playlist_update = 2_000;
        mgr.resume_position = vlc_tick_from_sec(33);

        // Disabled/invalid/unselected streams with 0 ahead time must not force an update.
        mgr.add_stream(BasicSmoothStream {
            valid: true,
            disabled: true,
            selected: true,
            min_ahead_time: 0,
            reactivated_at: None,
        });
        mgr.add_stream(BasicSmoothStream {
            valid: true,
            disabled: false,
            selected: true,
            min_ahead_time: vlc_tick_from_sec(10),
            reactivated_at: None,
        });
        assert!(mgr.update_playlist());
        assert_eq!(mgr.fetcher.fetch_count, 0);
        assert_eq!(mgr.playlist.revision, 1);

        // Active selected valid stream with < 1 tick ahead triggers fetchManifest & updateWith.
        mgr.streams[1].min_ahead_time = 0;
        assert!(mgr.update_playlist());
        assert_eq!(mgr.fetcher.fetch_count, 1);
        assert_eq!(mgr.playlist.revision, 42);
        assert_eq!(mgr.playlist.min_update_period, vlc_tick_from_sec(8));

        // reactivate_stream refreshes live manifest first and reactivates at resume_position.
        assert!(mgr.reactivate_stream(0));
        assert_eq!(mgr.fetcher.fetch_count, 2);
        assert!(!mgr.streams[0].is_disabled());
        assert_eq!(mgr.streams[0].reactivated_at, Some(vlc_tick_from_sec(33)));

        // Fetch error causes update_playlist_with_force(true) to return false.
        mgr.fetcher.response = Err(VlcError::Io("connection reset".into()));
        assert!(!mgr.update_playlist());
    }
}
