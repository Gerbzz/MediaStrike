//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/DASHManager.h`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/dash/DASHManager.h` (with companion contract from `DASHManager.cpp`)
//! - Copyright © 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: LGPL-2.1-or-later (GNU Lesser General Public License v2.1 or later)

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Canonical MIME type for MPEG-DASH Media Presentation Descriptions (`DASHManager::mimeMatched`).
pub const DASH_MIME_TYPE: &str = "application/dash+xml";

/// XML namespaces recognized by `DASHManager::isDASH` on root `<MPD>` elements.
pub const DASH_MPD_NAMESPACES: [&str; 4] = [
    "urn:mpeg:dash:schema:mpd:2011",
    "urn:mpeg:DASH:schema:MPD:2011",
    "urn:mpeg:schema:dash:mpd:2011",
    "urn:mpeg:mpegB:schema:DASH:MPD:DIS2011",
];

/// Minimum interval enforced between consecutive MPD playlist updates (5 seconds).
pub const DASH_MIN_UPDATE_INTERVAL: VlcTick = vlc_tick_from_sec(5);

/// Numeric control identifier corresponding to `DEMUX_GET_META`.
pub const DEMUX_GET_META: i32 = 0x0100;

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

/// Minimal XML node representation (`adaptive::xml::Node`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XmlNode {
    pub name: String,
    pub namespace: String,
    pub attributes: HashMap<String, String>,
    pub children: Vec<XmlNode>,
}

impl XmlNode {
    pub fn new(name: impl Into<String>, namespace: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            namespace: namespace.into(),
            attributes: HashMap::new(),
            children: Vec::new(),
        }
    }

    /// Mirrors `adaptive::xml::Node::matches(name, namespace)`.
    pub fn matches(&self, name: &str, namespace: &str) -> bool {
        self.name == name && self.namespace == namespace
    }
}

/// DASH `<ProgramInformation>` metadata (`dash::mpd::ProgramInformation`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProgramInformation {
    pub title: String,
    pub source: String,
    pub copyright: String,
    pub more_information_url: String,
}

/// DASH Media Presentation Description state (`dash::mpd::MPD` / `BasePlaylist`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mpd {
    pub url: String,
    pub min_update_period: VlcTick,
    pub live: bool,
    pub low_latency: bool,
    pub program_info: Option<ProgramInformation>,
    pub revision: u64,
}

impl Default for Mpd {
    fn default() -> Self {
        Self {
            url: String::new(),
            min_update_period: VLC_TICK_INVALID,
            live: false,
            low_latency: false,
            program_info: None,
            revision: 0,
        }
    }
}

impl Mpd {
    pub fn is_live(&self) -> bool {
        self.live
    }

    pub fn is_low_latency(&self) -> bool {
        self.low_latency
    }

    pub fn update_with(&mut self, incoming: Mpd) {
        self.min_update_period = incoming.min_update_period;
        self.live = incoming.live;
        self.low_latency = incoming.low_latency;
        if incoming.program_info.is_some() {
            self.program_info = incoming.program_info;
        }
        if !incoming.url.is_empty() {
            self.url = incoming.url;
        }
        self.revision = self.revision.saturating_add(1);
    }
}

/// Demuxer instance descriptor (`demux_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DemuxHandle {
    pub url: String,
}

impl DemuxHandle {
    pub fn new(url: impl Into<String>) -> Self {
        Self { url: url.into() }
    }
}

/// Shared adaptive streaming resources (`adaptive::SharedResources`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SharedResources {
    pub cache_enabled: bool,
}

/// Stream factory descriptor (`adaptive::AbstractStreamFactory`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AbstractStreamFactory {
    pub name: String,
}

/// Safe typed control arguments replacing C++ `(int, va_list)` in `doControl`.
#[derive(Debug)]
pub enum DemuxControl<'a> {
    GetMeta(&'a mut VlcMeta),
    CanSeek(&'a mut bool),
    CanPause(&'a mut bool),
    CanControlPace(&'a mut bool),
    Custom { query: i32 },
}

/// Base playlist manager contract (`adaptive::PlaylistManager`).
pub trait PlaylistManager {
    fn needs_update(&self) -> bool;
    fn update_playlist(&mut self) -> bool;
    fn schedule_next_update(&mut self);
    fn do_control(&mut self, control: DemuxControl<'_>) -> VlcResult<()>;
}

/// Pure-Rust port of `dash::DASHManager`.
///
/// Manages MPEG-DASH MPD lifecycle: update scheduling, playlist refresh,
/// MPD namespace/MIME probing, and demux metadata control queries.
#[derive(Debug, Clone)]
pub struct DASHManager {
    pub demux: DemuxHandle,
    pub resources: SharedResources,
    pub mpd: Mpd,
    pub stream_factory: AbstractStreamFactory,
    pub logic_type: LogicType,
    pub next_playlist_update: i64,
    pub min_ahead_time: VlcTick,
    pub failed_updates: u32,
    pub playlist_needs_update: bool,
}

/// Idiomatic PascalCase alias for [`DASHManager`].
pub type DashManager = DASHManager;

impl DASHManager {
    /// Constructs a new `DASHManager` mirroring the C++ constructor signature.
    pub fn new(
        demux: DemuxHandle,
        resources: SharedResources,
        mpd: Mpd,
        stream_factory: AbstractStreamFactory,
        logic_type: LogicType,
    ) -> Self {
        let playlist_needs_update = mpd.is_live();
        Self {
            demux,
            resources,
            mpd,
            stream_factory,
            logic_type,
            next_playlist_update: 0,
            min_ahead_time: 0,
            failed_updates: 0,
            playlist_needs_update,
        }
    }

    /// Returns whether the MPD playlist currently requires an update at `now_sec` (Unix epoch seconds).
    pub fn needs_update_at(&self, now_sec: i64) -> bool {
        if self.next_playlist_update != 0 && now_sec < self.next_playlist_update {
            return false;
        }
        self.base_needs_update()
    }

    /// Base `PlaylistManager::needsUpdate()` predicate.
    fn base_needs_update(&self) -> bool {
        self.playlist_needs_update && self.mpd.is_live()
    }

    /// Computes and stores the next playlist update timestamp relative to `now_sec`.
    pub fn schedule_next_update_at(&mut self, now_sec: i64) {
        let mut minbuffer = self.min_ahead_time / 2;
        if self.mpd.min_update_period > minbuffer {
            minbuffer = self.mpd.min_update_period;
        }
        if minbuffer < DASH_MIN_UPDATE_INTERVAL {
            minbuffer = DASH_MIN_UPDATE_INTERVAL;
        }
        self.next_playlist_update = now_sec.saturating_add(sec_from_vlc_tick(minbuffer));
    }

    /// Updates the MPD playlist when an update is scheduled, invoking `fetcher` with the demux URL.
    pub fn update_playlist_with<F>(&mut self, mut fetcher: F) -> bool
    where
        F: FnMut(&str) -> VlcResult<Option<Mpd>>,
    {
        if self.next_playlist_update != 0 {
            let url = if !self.demux.url.is_empty() {
                self.demux.url.as_str()
            } else {
                self.mpd.url.as_str()
            };
            match fetcher(url) {
                Ok(Some(new_mpd)) => {
                    self.mpd.update_with(new_mpd);
                }
                Ok(None) => {}
                Err(_) => {
                    self.failed_updates = self.failed_updates.saturating_add(1);
                    return false;
                }
            }
        }
        true
    }

    /// Checks whether an XML root node represents an MPEG-DASH `<MPD>` document (`DASHManager::isDASH`).
    pub fn is_dash(root: Option<&XmlNode>) -> bool {
        let Some(node) = root else {
            return false;
        };
        DASH_MPD_NAMESPACES
            .iter()
            .any(|ns| node.matches("MPD", ns))
    }

    /// Checks whether a MIME content type string matches MPEG-DASH (`DASHManager::mimeMatched`).
    pub fn mime_matched(mime: &str) -> bool {
        mime == DASH_MIME_TYPE
    }

    /// Handles demux control queries (`DASHManager::doControl`).
    pub fn do_control(&mut self, control: DemuxControl<'_>) -> VlcResult<()> {
        match control {
            DemuxControl::GetMeta(p_meta) => {
                if let Some(info) = &self.mpd.program_info {
                    let mut meta = VlcMeta::new();
                    if !info.title.is_empty() {
                        meta.set("title", info.title.as_str());
                    }
                    if !info.source.is_empty() {
                        meta.set("publisher", info.source.as_str());
                    }
                    if !info.copyright.is_empty() {
                        meta.set("copyright", info.copyright.as_str());
                    }
                    if !info.more_information_url.is_empty() {
                        meta.set("url", info.more_information_url.as_str());
                    }
                    for (k, v) in meta.fields {
                        p_meta.set(k, v);
                    }
                }
                Ok(())
            }
            DemuxControl::CanSeek(flag)
            | DemuxControl::CanPause(flag)
            | DemuxControl::CanControlPace(flag) => {
                *flag = true;
                Ok(())
            }
            DemuxControl::Custom { query } => {
                if query == DEMUX_GET_META {
                    Err(VlcError::InvalidArg(
                        "DEMUX_GET_META requires DemuxControl::GetMeta(meta)".to_string(),
                    ))
                } else {
                    Err(VlcError::Unsupported(format!(
                        "unsupported demux control query: {query}"
                    )))
                }
            }
        }
    }

    fn current_unix_sec() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }
}

impl PlaylistManager for DASHManager {
    fn needs_update(&self) -> bool {
        self.needs_update_at(Self::current_unix_sec())
    }

    fn update_playlist(&mut self) -> bool {
        self.update_playlist_with(|_| Ok(None))
    }

    fn schedule_next_update(&mut self) {
        self.schedule_next_update_at(Self::current_unix_sec());
    }

    fn do_control(&mut self, control: DemuxControl<'_>) -> VlcResult<()> {
        DASHManager::do_control(self, control)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_manager(live: bool, min_update_period: VlcTick) -> DASHManager {
        let mut mpd = Mpd::default();
        mpd.url = "https://example.invalid/stream.mpd".to_string();
        mpd.live = live;
        mpd.min_update_period = min_update_period;
        DASHManager::new(
            DemuxHandle::new("https://example.invalid/stream.mpd"),
            SharedResources::default(),
            mpd,
            AbstractStreamFactory::default(),
            LogicType::RateBased,
        )
    }

    #[test]
    fn mime_matched_accepts_only_dash_xml() {
        assert!(DASHManager::mime_matched("application/dash+xml"));
        assert!(!DASHManager::mime_matched("application/vnd.apple.mpegurl"));
        assert!(!DASHManager::mime_matched("APPLICATION/DASH+XML"));
        assert!(!DASHManager::mime_matched(""));
    }

    #[test]
    fn is_dash_validates_mpd_tag_and_namespaces() {
        assert!(!DASHManager::is_dash(None));
        for ns in DASH_MPD_NAMESPACES {
            let node = XmlNode::new("MPD", ns);
            assert!(DASHManager::is_dash(Some(&node)));
        }
        let wrong_tag = XmlNode::new("Playlist", DASH_MPD_NAMESPACES[0]);
        assert!(!DASHManager::is_dash(Some(&wrong_tag)));
        let wrong_ns = XmlNode::new("MPD", "urn:example:unknown");
        assert!(!DASHManager::is_dash(Some(&wrong_ns)));
    }

    #[test]
    fn schedule_and_needs_update_respect_minimum_and_ahead_time() {
        let mut mgr = make_manager(true, vlc_tick_from_sec(2));
        mgr.min_ahead_time = vlc_tick_from_sec(6);
        // min(ahead/2=3s, minUpdatePeriod=2s) clamped to 5s minimum
        mgr.schedule_next_update_at(1_000);
        assert_eq!(mgr.next_playlist_update, 1_005);
        assert!(!mgr.needs_update_at(1_004));
        assert!(mgr.needs_update_at(1_005));

        // Larger min_ahead_time / 2 (12s) overrides 5s minimum
        mgr.min_ahead_time = vlc_tick_from_sec(24);
        mgr.schedule_next_update_at(2_000);
        assert_eq!(mgr.next_playlist_update, 2_012);
        assert!(!mgr.needs_update_at(2_011));
        assert!(mgr.needs_update_at(2_012));

        // Larger MPD minimumUpdatePeriod (30s) wins
        mgr.mpd.min_update_period = vlc_tick_from_sec(30);
        mgr.schedule_next_update_at(3_000);
        assert_eq!(mgr.next_playlist_update, 3_030);
    }

    #[test]
    fn do_control_get_meta_exports_program_information() {
        let mut mgr = make_manager(false, VLC_TICK_INVALID);
        mgr.mpd.program_info = Some(ProgramInformation {
            title: "Live Concert".to_string(),
            source: "Example Broadcast".to_string(),
            copyright: "CC-BY-4.0".to_string(),
            more_information_url: "https://example.invalid/info".to_string(),
        });

        let mut meta = VlcMeta::new();
        mgr.do_control(DemuxControl::GetMeta(&mut meta))
            .expect("DEMUX_GET_META should succeed");

        assert_eq!(meta.get("title"), Some("Live Concert"));
        assert_eq!(meta.get("publisher"), Some("Example Broadcast"));
        assert_eq!(meta.get("copyright"), Some("CC-BY-4.0"));
        assert_eq!(meta.get("url"), Some("https://example.invalid/info"));

        let mut can_seek = false;
        mgr.do_control(DemuxControl::CanSeek(&mut can_seek))
            .expect("DEMUX_CAN_SEEK should succeed");
        assert!(can_seek);
    }
}
