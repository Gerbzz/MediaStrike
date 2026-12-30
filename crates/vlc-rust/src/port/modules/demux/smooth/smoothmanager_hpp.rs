//! Pure-Rust port of `videolan/vlc` `modules/demux/smooth/SmoothManager.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/smooth/SmoothManager.hpp` (and contract from `SmoothManager.cpp`)
//! - Copyright © 2015 VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GPL-2.0-or-later.
//!
//! Manages Microsoft Smooth Streaming (`application/vnd.ms-sstr+xml`) adaptive
//! playlist updates, update scheduling, stream reactivation, and manifest detection.

use std::collections::HashMap;

use crate::prelude::*;

/// Expected XML root element name for Smooth Streaming manifests.
pub const SMOOTH_ROOT_ELEMENT: &str = "SmoothStreamingMedia";

/// Official MIME type for Microsoft Smooth Streaming client manifests.
pub const SMOOTH_MIME_TYPE: &str = "application/vnd.ms-sstr+xml";

/// Minimum delay between Smooth Streaming manifest updates (5 seconds).
pub const SMOOTH_MIN_UPDATE_PERIOD: VlcTick = vlc_tick_from_sec(5);

/// Maximum consecutive failed playlist updates before `PlaylistManager::needsUpdate` stops retrying.
pub const SMOOTH_MAX_FAILED_UPDATES: u32 = 3;

/// Adaptation logic selection mirroring `adaptive::logic::AbstractAdaptationLogic::LogicType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LogicType {
    #[default]
    Default = 0,
    AlwaysBest,
    AlwaysLowest,
    RateBased,
    FixedRate,
    Predictive,
    NearOptimal,
}

/// Minimal XML DOM node mirroring `adaptive::xml::Node` for manifest identification.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XmlNode {
    pub name: String,
    pub attributes: HashMap<String, String>,
    pub children: Vec<XmlNode>,
}

impl XmlNode {
    /// Creates a new XML node with the given element tag name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            attributes: HashMap::new(),
            children: Vec::new(),
        }
    }

    /// Returns the XML element name (`xml::Node::getName`).
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// Smooth Streaming playlist manifest mirroring `smooth::playlist::Manifest`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmoothManifest {
    pub url: String,
    pub live: bool,
    pub needs_updates: bool,
    pub min_update_period: VlcTick,
    pub revision: u64,
    pub meta: VlcMeta,
}

impl SmoothManifest {
    /// Creates a new Smooth Streaming manifest descriptor.
    pub fn new(url: impl Into<String>, live: bool) -> Self {
        Self {
            url: url.into(),
            live,
            needs_updates: live,
            min_update_period: 0,
            revision: 0,
            meta: VlcMeta::new(),
        }
    }

    /// Returns `true` if the manifest represents a live presentation (`Manifest::isLive`).
    pub fn is_live(&self) -> bool {
        self.live
    }

    /// Returns `true` if the playlist supports periodic updates (`BasePlaylist::needsUpdates`).
    pub fn needs_updates(&self) -> bool {
        self.needs_updates
    }

    /// Merges a freshly fetched manifest snapshot into the current playlist (`BasePlaylist::updateWith`).
    pub fn update_with(&mut self, newer: &SmoothManifest) {
        self.live = newer.live;
        self.needs_updates = newer.needs_updates;
        self.min_update_period = newer.min_update_period;
        self.revision = newer.revision.max(self.revision.saturating_add(1));
        for (k, v) in &newer.meta.fields {
            self.meta.set(k.clone(), v.clone());
        }
    }
}

/// Adaptive elementary stream state mirroring the `AbstractStream` contract used by `SmoothManager`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmoothStream {
    pub id: String,
    pub category: EsCategory,
    pub valid: bool,
    pub disabled: bool,
    pub selected: bool,
    pub min_ahead_time: VlcTick,
    pub last_resume_pos: VlcTick,
}

impl SmoothStream {
    /// Creates a new stream descriptor.
    pub fn new(id: impl Into<String>, category: EsCategory) -> Self {
        Self {
            id: id.into(),
            category,
            valid: true,
            disabled: false,
            selected: true,
            min_ahead_time: 0,
            last_resume_pos: VLC_TICK_INVALID,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.valid
    }

    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub fn is_selected(&self) -> bool {
        self.selected
    }

    pub fn get_min_ahead_time(&self) -> VlcTick {
        self.min_ahead_time
    }

    /// Reactivates a disabled stream at `resume_pos` (`AbstractStream::reactivate`).
    pub fn reactivate(&mut self, resume_pos: VlcTick) -> bool {
        if !self.valid {
            return false;
        }
        self.disabled = false;
        self.last_resume_pos = resume_pos;
        true
    }
}

/// Abstraction for fetching an updated Smooth Streaming manifest (`SmoothManager::fetchManifest`).
pub trait ManifestFetcher {
    /// Retrieves and parses the Smooth Streaming manifest from `url`.
    fn fetch_manifest(&mut self, url: &str) -> VlcResult<SmoothManifest>;
}

/// Smooth Streaming playlist manager (`smooth::SmoothManager` extending `adaptive::PlaylistManager`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmoothManager {
    pub playlist: SmoothManifest,
    pub logic_type: LogicType,
    pub streams: Vec<SmoothStream>,
    pub next_playlist_update: Option<i64>,
    pub failed_updates: u32,
    pub resume_position: VlcTick,
    pub last_error: Option<VlcError>,
}

impl SmoothManager {
    /// Constructs a new `SmoothManager` for the given manifest and adaptation logic type.
    pub fn new(playlist: SmoothManifest, logic_type: LogicType) -> Self {
        Self {
            playlist,
            logic_type,
            streams: Vec::new(),
            next_playlist_update: None,
            failed_updates: 0,
            resume_position: VLC_TICK_INVALID,
            last_error: None,
        }
    }

    /// Returns `true` if `root` is a Smooth Streaming manifest root node (`SmoothStreamingMedia`).
    pub fn is_smooth_streaming(root: &XmlNode) -> bool {
        root.name() == SMOOTH_ROOT_ELEMENT
    }

    /// Returns `true` if `mime` matches the Smooth Streaming manifest MIME type.
    pub fn mime_matched(mime: &str) -> bool {
        mime == SMOOTH_MIME_TYPE
    }

    /// Returns `true` if the playlist should be updated at Unix timestamp `now_sec`.
    ///
    /// Mirrors `SmoothManager::needsUpdate()`: respects `next_playlist_update` before
    /// delegating to `PlaylistManager::needsUpdate()` (`needs_updates && is_live && failed_updates < 3`).
    pub fn needs_update(&self, now_sec: i64) -> bool {
        if let Some(next_update) = self.next_playlist_update {
            if next_update != 0 && now_sec < next_update {
                return false;
            }
        }

        self.playlist.needs_updates()
            && self.playlist.is_live()
            && self.failed_updates < SMOOTH_MAX_FAILED_UPDATES
    }

    /// Computes the minimum buffered ahead time across valid, enabled, selected streams.
    pub fn get_min_ahead_time(&self) -> VlcTick {
        let mut min_buffer: VlcTick = 0;
        for st in &self.streams {
            if st.is_valid() && !st.is_disabled() && st.is_selected() {
                let m = st.get_min_ahead_time();
                if m > 0 && (m < min_buffer || min_buffer == 0) {
                    min_buffer = m;
                }
            }
        }
        min_buffer
    }

    /// Schedules the next playlist update relative to Unix timestamp `now_sec`.
    ///
    /// Mirrors `SmoothManager::scheduleNextUpdate()`:
    /// uses `max(min_ahead_time / 2, playlist.min_update_period, 5s)`.
    pub fn schedule_next_update(&mut self, now_sec: i64) -> VlcTick {
        let mut min_buffer = self.get_min_ahead_time() / 2;

        if self.playlist.min_update_period > min_buffer {
            min_buffer = self.playlist.min_update_period;
        }

        if min_buffer < SMOOTH_MIN_UPDATE_PERIOD {
            min_buffer = SMOOTH_MIN_UPDATE_PERIOD;
        }

        let delay_sec = sec_from_vlc_tick(min_buffer);
        self.next_playlist_update = Some(now_sec.saturating_add(delay_sec));
        min_buffer
    }

    /// Updates the playlist if any active selected stream is starved (`min_ahead_time < 1`).
    ///
    /// Mirrors `SmoothManager::updatePlaylist()`.
    pub fn update_playlist(&mut self, fetcher: &mut dyn ManifestFetcher) -> bool {
        let mut playlist_empty = false;
        for st in &self.streams {
            if !st.is_valid() || st.is_disabled() || !st.is_selected() {
                continue;
            }
            if st.get_min_ahead_time() < 1 {
                playlist_empty = true;
                break;
            }
        }
        self.update_playlist_with_force(playlist_empty, fetcher)
    }

    /// Reactivates a stream by index, refreshing a live manifest first (`SmoothManager::reactivateStream`).
    pub fn reactivate_stream(
        &mut self,
        stream_index: usize,
        fetcher: &mut dyn ManifestFetcher,
    ) -> bool {
        if self.playlist.is_live() {
            let _ = self.update_playlist_with_force(true, fetcher);
        }
        let resume_pos = self.resume_position;
        match self.streams.get_mut(stream_index) {
            Some(stream) => stream.reactivate(resume_pos),
            None => false,
        }
    }

    /// Internal manifest update helper (`SmoothManager::updatePlaylist(bool)`).
    fn update_playlist_with_force(
        &mut self,
        force_manifest: bool,
        fetcher: &mut dyn ManifestFetcher,
    ) -> bool {
        let has_scheduled_update = self.next_playlist_update.is_some_and(|ts| ts != 0);
        if force_manifest && has_scheduled_update {
            match self.fetch_manifest(fetcher) {
                Ok(new_manifest) => {
                    self.playlist.update_with(&new_manifest);
                    self.failed_updates = 0;
                    self.last_error = None;
                }
                Err(err) => {
                    self.failed_updates = self.failed_updates.saturating_add(1);
                    self.last_error = Some(err);
                    return false;
                }
            }
        }
        true
    }

    /// Fetches a fresh manifest using `fetcher` (`SmoothManager::fetchManifest`).
    fn fetch_manifest(&mut self, fetcher: &mut dyn ManifestFetcher) -> VlcResult<SmoothManifest> {
        fetcher.fetch_manifest(&self.playlist.url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockFetcher {
        result: VlcResult<SmoothManifest>,
        calls: usize,
    }

    impl ManifestFetcher for MockFetcher {
        fn fetch_manifest(&mut self, _url: &str) -> VlcResult<SmoothManifest> {
            self.calls += 1;
            self.result.clone()
        }
    }

    #[test]
    fn detects_smooth_root_and_mime() {
        let valid_root = XmlNode::new("SmoothStreamingMedia");
        let other_root = XmlNode::new("MPD");

        assert!(SmoothManager::is_smooth_streaming(&valid_root));
        assert!(!SmoothManager::is_smooth_streaming(&other_root));
        assert!(SmoothManager::mime_matched("application/vnd.ms-sstr+xml"));
        assert!(!SmoothManager::mime_matched("application/dash+xml"));
    }

    #[test]
    fn schedule_and_needs_update_respects_floor_and_period() {
        let mut manifest = SmoothManifest::new("https://example.test/Manifest", true);
        manifest.min_update_period = vlc_tick_from_sec(2);

        let mut mgr = SmoothManager::new(manifest, LogicType::RateBased);
        let mut video = SmoothStream::new("video", EsCategory::Video);
        video.min_ahead_time = vlc_tick_from_sec(16); // half is 8s (> 5s floor)
        let mut audio = SmoothStream::new("audio", EsCategory::Audio);
        audio.min_ahead_time = vlc_tick_from_sec(4); // half is 2s -> clamped to 5s floor
        mgr.streams.push(video);
        mgr.streams.push(audio);

        assert!(mgr.needs_update(1000));
        let scheduled = mgr.schedule_next_update(1000);
        assert_eq!(scheduled, vlc_tick_from_sec(5));
        assert_eq!(mgr.next_playlist_update, Some(1005));
        assert!(!mgr.needs_update(1004));
        assert!(mgr.needs_update(1005));

        mgr.playlist.min_update_period = vlc_tick_from_sec(12);
        let scheduled_period = mgr.schedule_next_update(1005);
        assert_eq!(scheduled_period, vlc_tick_from_sec(12));
        assert_eq!(mgr.next_playlist_update, Some(1017));
    }

    #[test]
    fn update_playlist_fetches_only_when_starved_and_scheduled() {
        let manifest = SmoothManifest::new("https://example.test/Manifest", true);
        let mut mgr = SmoothManager::new(manifest, LogicType::Default);
        let mut st = SmoothStream::new("video", EsCategory::Video);
        st.min_ahead_time = 0; // starved (< 1)
        mgr.streams.push(st);

        let mut updated = SmoothManifest::new("https://example.test/Manifest", true);
        updated.revision = 42;
        updated.meta.set("title", "Live Event");

        let mut fetcher = MockFetcher {
            result: Ok(updated),
            calls: 0,
        };

        // Not scheduled yet (`next_playlist_update` is None): returns true without HTTP fetch.
        assert!(mgr.update_playlist(&mut fetcher));
        assert_eq!(fetcher.calls, 0);

        // Once scheduled, starved stream triggers manifest fetch and merges revision/meta.
        mgr.schedule_next_update(500);
        assert!(mgr.update_playlist(&mut fetcher));
        assert_eq!(fetcher.calls, 1);
        assert_eq!(mgr.playlist.revision, 42);
        assert_eq!(mgr.playlist.meta.get("title"), Some("Live Event"));
    }

    #[test]
    fn reactivate_stream_refreshes_live_manifest_and_handles_failure_count() {
        let manifest = SmoothManifest::new("https://example.test/Manifest", true);
        let mut mgr = SmoothManager::new(manifest, LogicType::Predictive);
        mgr.resume_position = vlc_tick_from_sec(30);
        mgr.next_playlist_update = Some(200);

        let mut st = SmoothStream::new("audio", EsCategory::Audio);
        st.disabled = true;
        mgr.streams.push(st);

        let mut failing_fetcher = MockFetcher {
            result: Err(VlcError::Timeout),
            calls: 0,
        };

        // Upstream reactivateStream still reactivates the stream even if manifest refresh fails.
        assert!(mgr.reactivate_stream(0, &mut failing_fetcher));
        assert_eq!(failing_fetcher.calls, 1);
        assert_eq!(mgr.failed_updates, 1);
        assert!(!mgr.streams[0].is_disabled());
        assert_eq!(mgr.streams[0].last_resume_pos, vlc_tick_from_sec(30));
        assert!(!mgr.reactivate_stream(99, &mut failing_fetcher));

        mgr.failed_updates = SMOOTH_MAX_FAILED_UPDATES;
        assert!(!mgr.needs_update(300));
    }
}
