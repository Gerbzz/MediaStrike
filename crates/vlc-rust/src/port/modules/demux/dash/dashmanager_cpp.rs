//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/DASHManager.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/dash/DASHManager.cpp` (~187 LOC)
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Official MIME type for MPEG-DASH Media Presentation Description documents.
pub const DASH_MIME_TYPE: &str = "application/dash+xml";

/// Minimum MPD refresh interval enforced by `DASHManager::scheduleNextUpdate` (5 seconds).
pub const MIN_UPDATE_INTERVAL_SEC: i64 = 5;

/// Recognized MPEG-DASH MPD XML namespaces (`DASHManager::isDASH`).
pub const DASH_MPD_NAMESPACES: [&str; 4] = [
    "urn:mpeg:dash:schema:mpd:2011",
    "urn:mpeg:DASH:schema:MPD:2011",
    "urn:mpeg:schema:dash:mpd:2011",
    "urn:mpeg:mpegB:schema:DASH:MPD:DIS2011",
];

/// Standard `VlcMeta` field keys populated from MPD `ProgramInformation`.
pub const META_TITLE: &str = "title";
pub const META_PUBLISHER: &str = "publisher";
pub const META_COPYRIGHT: &str = "copyright";
pub const META_URL: &str = "url";

/// Adaptation logic selection (`adaptive::logic::AbstractAdaptationLogic::LogicType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LogicType {
    #[default]
    Default,
    AlwaysBest,
    AlwaysLowest,
    RateBased,
    FixedRate,
    Predictive,
    NearOptimal,
}

/// Resource chunk classification passed to HTTP retrieval (`adaptive::http::ChunkType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ChunkType {
    Playlist,
    Segment,
    Init,
    Index,
}

/// Minimal XML node representation (`adaptive::xml::Node`) for MPD namespace matching.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XmlNode {
    pub name: String,
    pub namespace: Option<String>,
    pub children: Vec<XmlNode>,
}

impl XmlNode {
    pub fn new(name: impl Into<String>, namespace: Option<String>) -> Self {
        Self {
            name: name.into(),
            namespace,
            children: Vec::new(),
        }
    }

    /// Mirrors `xml::Node::matches(name, namespace)`.
    pub fn matches(&self, name: &str, ns: &str) -> bool {
        self.name == name && self.namespace.as_deref() == Some(ns)
    }
}

/// MPD `<ProgramInformation>` metadata (`dash::mpd::ProgramInformation`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ProgramInformation {
    pub more_information_url: String,
    pub title: String,
    pub source: String,
    pub copyright: String,
}

impl ProgramInformation {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn more_information_url(&self) -> &str {
        &self.more_information_url
    }

    pub fn set_more_information_url(&mut self, url: impl Into<String>) {
        self.more_information_url = url.into();
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn set_source(&mut self, source: impl Into<String>) {
        self.source = source.into();
    }

    pub fn copyright(&self) -> &str {
        &self.copyright
    }

    pub fn set_copyright(&mut self, copyright: impl Into<String>) {
        self.copyright = copyright.into();
    }
}

/// MPEG-DASH Media Presentation Description (`dash::mpd::MPD`) state used by `DashManager`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Mpd {
    pub min_update_period: VlcTick,
    pub program_info: Option<ProgramInformation>,
    pub is_live: bool,
    pub revision: u64,
}

impl Mpd {
    /// Mirrors `MPD::updateWith(newmpd)` by merging updated playlist properties.
    pub fn update_with(&mut self, new_mpd: Mpd) {
        self.min_update_period = new_mpd.min_update_period;
        if new_mpd.program_info.is_some() {
            self.program_info = new_mpd.program_info;
        }
        self.is_live = new_mpd.is_live;
        self.revision = self.revision.saturating_add(1).max(new_mpd.revision);
    }
}

/// Demux control queries handled or forwarded by `DashManager::do_control`.
#[derive(Debug)]
pub enum DemuxControlQuery<'a> {
    /// `DEMUX_GET_META`: populate metadata from MPD `ProgramInformation`.
    GetMeta(&'a mut VlcMeta),
    /// Other demux controls forwarded to base `PlaylistManager::doControl`.
    Other { query_id: i32 },
}

/// Abstraction over HTTP playlist retrieval, DOM parsing, and `IsoffMainParser`.
pub trait PlaylistUpdateSource {
    /// Mirrors `Retrieve::HTTP(resources, ChunkType::Playlist, url)`.
    fn retrieve_http(&mut self, chunk_type: ChunkType, url: &str) -> Option<VlcFrame>;

    /// Mirrors `xml::DOMParser::parse` + `getRootNode`.
    fn parse_dom(&mut self, data: &[u8]) -> Option<XmlNode>;

    /// Mirrors `IsoffMainParser::parse` with `base_dir` (e.g. `Helper::getDirectoryPath(url) + "/"`).
    fn parse_mpd(&mut self, root: &XmlNode, raw_data: &[u8], base_dir: &str) -> Option<Mpd>;
}

/// Extracts directory prefix with trailing `/` (`Helper::getDirectoryPath(url).append("/")`).
pub fn directory_path_with_slash(url: &str) -> String {
    let without_query = url.split(['?', '#']).next().unwrap_or(url);
    match without_query.rfind('/') {
        Some(idx) => format!("{}/", &without_query[..idx]),
        None => "/".to_string(),
    }
}

/// Returns current wall-clock Unix timestamp in seconds (`time(nullptr)`).
fn current_unix_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Pure-Rust port of `dash::DASHManager` (extending `adaptive::PlaylistManager`).
#[derive(Debug, Clone)]
pub struct DashManager {
    pub demux_url: String,
    pub logic_type: LogicType,
    pub playlist: Option<Mpd>,
    pub min_ahead_time: VlcTick,
    pub next_playlist_update: i64,
    pub base_needs_update: bool,
    pub debug_logs: Vec<String>,
}

impl DashManager {
    /// Mirrors `DASHManager::DASHManager(demux_, res, mpd, factory, type)`.
    pub fn new(
        demux_url: impl Into<String>,
        mpd: Option<Mpd>,
        logic_type: LogicType,
    ) -> Self {
        let base_needs_update = mpd.as_ref().is_some_and(|m| m.is_live);
        Self {
            demux_url: demux_url.into(),
            logic_type,
            playlist: mpd,
            min_ahead_time: VLC_TICK_INVALID,
            next_playlist_update: 0,
            base_needs_update,
            debug_logs: Vec::new(),
        }
    }

    /// Mirrors `PlaylistManager::getMinAheadTime() const`.
    pub fn min_ahead_time(&self) -> VlcTick {
        self.min_ahead_time
    }

    /// Mirrors `DASHManager::scheduleNextUpdate()` using the system clock.
    pub fn schedule_next_update(&mut self) {
        self.schedule_next_update_at(current_unix_seconds());
    }

    /// Deterministic version of `DASHManager::scheduleNextUpdate()` for a given `now` (Unix seconds).
    pub fn schedule_next_update_at(&mut self, now_sec: i64) {
        let mut minbuffer = self.min_ahead_time() / 2;

        if let Some(ref playlist) = self.playlist {
            if playlist.min_update_period > minbuffer {
                minbuffer = playlist.min_update_period;
            }
        }

        minbuffer = minbuffer.max(vlc_tick_from_sec(MIN_UPDATE_INTERVAL_SEC));
        self.next_playlist_update = now_sec.saturating_add(sec_from_vlc_tick(minbuffer));

        let delta = self.next_playlist_update.saturating_sub(now_sec);
        self.debug_logs
            .push(format!("Updated MPD, next update in {delta}s"));
    }

    /// Mirrors `DASHManager::needsUpdate() const` using the system clock.
    pub fn needs_update(&self) -> bool {
        self.needs_update_at(current_unix_seconds())
    }

    /// Deterministic version of `DASHManager::needsUpdate() const` for a given `now` (Unix seconds).
    pub fn needs_update_at(&self, now_sec: i64) -> bool {
        if self.next_playlist_update != 0 && now_sec < self.next_playlist_update {
            return false;
        }

        // Delegates to PlaylistManager::needsUpdate()
        self.base_needs_update || self.playlist.as_ref().is_some_and(|m| m.is_live)
    }

    /// Mirrors `DASHManager::updatePlaylist()`.
    pub fn update_playlist<S: PlaylistUpdateSource>(&mut self, source: &mut S) -> bool {
        if self.next_playlist_update != 0 {
            let url = self.demux_url.clone();
            let Some(block) = source.retrieve_http(ChunkType::Playlist, &url) else {
                return false;
            };

            let Some(root) = source.parse_dom(&block.data) else {
                return false;
            };

            let base_dir = directory_path_with_slash(&url);
            if let Some(new_mpd) = source.parse_mpd(&root, &block.data, &base_dir) {
                if let Some(ref mut playlist) = self.playlist {
                    playlist.update_with(new_mpd);
                }
            }
        }

        true
    }

    /// Mirrors `DASHManager::doControl(int i_query, va_list args)`.
    pub fn do_control(&self, query: DemuxControlQuery<'_>) -> VlcResult<()> {
        match query {
            DemuxControlQuery::GetMeta(p_meta) => {
                let mpd = self
                    .playlist
                    .as_ref()
                    .ok_or_else(|| VlcError::Generic("playlist is not an MPD".to_string()))?;

                if let Some(ref info) = mpd.program_info {
                    let mut meta = VlcMeta::new();
                    if !info.title().is_empty() {
                        meta.set(META_TITLE, info.title());
                    }
                    if !info.source().is_empty() {
                        meta.set(META_PUBLISHER, info.source());
                    }
                    if !info.copyright().is_empty() {
                        meta.set(META_COPYRIGHT, info.copyright());
                    }
                    if !info.more_information_url().is_empty() {
                        meta.set(META_URL, info.more_information_url());
                    }

                    // Mirrors `vlc_meta_Merge(p_meta, meta)`.
                    for (k, v) in meta.fields {
                        p_meta.set(k, v);
                    }
                }

                // Base `PlaylistManager::doControl(DEMUX_GET_META, args)` fallback.
                Ok(())
            }
            DemuxControlQuery::Other { query_id } => Err(VlcError::Unsupported(format!(
                "demux control query {query_id} not implemented in standalone DASHManager"
            ))),
        }
    }

    /// Mirrors `DASHManager::isDASH(xml::Node *root)`.
    pub fn is_dash(root: &XmlNode) -> bool {
        DASH_MPD_NAMESPACES
            .iter()
            .any(|ns| root.matches("MPD", ns))
    }

    /// Mirrors `DASHManager::mimeMatched(const std::string &mime)`.
    pub fn mime_matched(mime: &str) -> bool {
        mime == DASH_MIME_TYPE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockSource {
        frame: Option<VlcFrame>,
        root: Option<XmlNode>,
        new_mpd: Option<Mpd>,
        last_base_dir: Option<String>,
    }

    impl PlaylistUpdateSource for MockSource {
        fn retrieve_http(&mut self, chunk_type: ChunkType, _url: &str) -> Option<VlcFrame> {
            assert_eq!(chunk_type, ChunkType::Playlist);
            self.frame.take()
        }

        fn parse_dom(&mut self, _data: &[u8]) -> Option<XmlNode> {
            self.root.take()
        }

        fn parse_mpd(&mut self, _root: &XmlNode, _raw_data: &[u8], base_dir: &str) -> Option<Mpd> {
            self.last_base_dir = Some(base_dir.to_string());
            self.new_mpd.take()
        }
    }

    #[test]
    fn test_is_dash_and_mime_matched() {
        assert!(DashManager::mime_matched("application/dash+xml"));
        assert!(!DashManager::mime_matched("application/vnd.apple.mpegurl"));

        for ns in DASH_MPD_NAMESPACES {
            let node = XmlNode::new("MPD", Some(ns.to_string()));
            assert!(DashManager::is_dash(&node));
        }

        let wrong_name = XmlNode::new("Playlist", Some(DASH_MPD_NAMESPACES[0].to_string()));
        assert!(!DashManager::is_dash(&wrong_name));

        let wrong_ns = XmlNode::new("MPD", Some("urn:example:unknown".to_string()));
        assert!(!DashManager::is_dash(&wrong_ns));
    }

    #[test]
    fn test_schedule_next_update_and_needs_update() {
        let mpd = Mpd {
            min_update_period: vlc_tick_from_sec(2),
            program_info: None,
            is_live: true,
            revision: 1,
        };
        let mut mgr = DashManager::new("https://cdn.example.com/live/manifest.mpd", Some(mpd), LogicType::RateBased);
        mgr.min_ahead_time = vlc_tick_from_sec(6); // half = 3s < 5s minimum

        assert!(mgr.needs_update_at(1_000));

        mgr.schedule_next_update_at(1_000);
        // Enforces minimum 5s interval
        assert_eq!(mgr.next_playlist_update, 1_005);
        assert!(!mgr.needs_update_at(1_004));
        assert!(mgr.needs_update_at(1_005));

        // Larger minUpdatePeriod overrides min_ahead_time / 2 and 5s floor
        if let Some(ref mut p) = mgr.playlist {
            p.min_update_period = vlc_tick_from_sec(12);
        }
        mgr.schedule_next_update_at(2_000);
        assert_eq!(mgr.next_playlist_update, 2_012);
    }

    #[test]
    fn test_update_playlist_flow() {
        let initial_mpd = Mpd {
            min_update_period: vlc_tick_from_sec(5),
            program_info: None,
            is_live: true,
            revision: 1,
        };
        let mut mgr = DashManager::new(
            "https://cdn.example.com/vod/sub/stream.mpd?token=abc",
            Some(initial_mpd),
            LogicType::Default,
        );

        // When next_playlist_update == 0, update_playlist returns true immediately.
        let mut empty_source = MockSource {
            frame: None,
            root: None,
            new_mpd: None,
            last_base_dir: None,
        };
        assert!(mgr.update_playlist(&mut empty_source));

        mgr.schedule_next_update_at(100);
        // HTTP failure returns false.
        assert!(!mgr.update_playlist(&mut empty_source));

        let updated_mpd = Mpd {
            min_update_period: vlc_tick_from_sec(15),
            program_info: Some(ProgramInformation {
                title: "Live Stream".to_string(),
                source: "Broadcast".to_string(),
                copyright: "CC0".to_string(),
                more_information_url: "https://example.com/info".to_string(),
            }),
            is_live: true,
            revision: 2,
        };
        let mut ok_source = MockSource {
            frame: Some(VlcFrame::new(b"<MPD/>".to_vec())),
            root: Some(XmlNode::new("MPD", Some(DASH_MPD_NAMESPACES[0].to_string()))),
            new_mpd: Some(updated_mpd),
            last_base_dir: None,
        };

        assert!(mgr.update_playlist(&mut ok_source));
        assert_eq!(
            ok_source.last_base_dir.as_deref(),
            Some("https://cdn.example.com/vod/sub/")
        );
        let current = mgr.playlist.as_ref().expect("playlist present");
        assert_eq!(current.min_update_period, vlc_tick_from_sec(15));
        assert_eq!(current.revision, 2);
    }

    #[test]
    fn test_do_control_get_meta() {
        let mpd = Mpd {
            min_update_period: vlc_tick_from_sec(5),
            program_info: Some(ProgramInformation {
                more_information_url: "https://example.com/about".to_string(),
                title: "Channel 1".to_string(),
                source: "".to_string(),
                copyright: "Example Corp".to_string(),
            }),
            is_live: false,
            revision: 1,
        };
        let mgr = DashManager::new("https://example.com/a.mpd", Some(mpd), LogicType::AlwaysBest);

        let mut meta = VlcMeta::new();
        mgr.do_control(DemuxControlQuery::GetMeta(&mut meta))
            .expect("DEMUX_GET_META should succeed");

        assert_eq!(meta.get(META_TITLE), Some("Channel 1"));
        assert_eq!(meta.get(META_PUBLISHER), None);
        assert_eq!(meta.get(META_COPYRIGHT), Some("Example Corp"));
        assert_eq!(meta.get(META_URL), Some("https://example.com/about"));

        let no_mpd_mgr = DashManager::new("https://example.com/missing.mpd", None, LogicType::Default);
        let mut meta2 = VlcMeta::new();
        assert!(matches!(
            no_mpd_mgr.do_control(DemuxControlQuery::GetMeta(&mut meta2)),
            Err(VlcError::Generic(_))
        ));
    }
}
