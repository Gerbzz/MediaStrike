//! Pure-Rust port of `videolan/vlc` `modules/demux/hls/playlist/M3U8.cpp`
//! (and its paired `M3U8.hpp` class interface).
//!
//! Upstream provenance:
//! - Source path: `modules/demux/hls/playlist/M3U8.cpp`
//! - Copyright © 2015 - VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Default minimum playlist update period for an HLS `M3U8` playlist (5 seconds).
/// Mirrors `minUpdatePeriod = VLC_TICK_FROM_SEC(5);` in `M3U8::M3U8`.
pub const M3U8_DEFAULT_MIN_UPDATE_PERIOD: VlcTick = vlc_tick_from_sec(5);

/// Representation state inspected by [`M3u8::is_live`].
///
/// Mirrors the `HLSRepresentation` methods queried by `M3U8::isLive()`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HlsRepresentation {
    pub id: String,
    pub playlist_url: String,
    loaded: bool,
    live: bool,
}

impl HlsRepresentation {
    /// Creates an uninitialized, non-live HLS representation.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            playlist_url: String::new(),
            loaded: false,
            live: false,
        }
    }

    /// Creates an HLS representation with explicit initialization and live state.
    pub fn with_state(id: impl Into<String>, initialized: bool, live: bool) -> Self {
        Self {
            id: id.into(),
            playlist_url: String::new(),
            loaded: initialized,
            live,
        }
    }

    /// Sets the media playlist URL for this representation.
    pub fn set_playlist_url(&mut self, url: impl Into<String>) {
        self.playlist_url = url.into();
    }

    /// Returns the media playlist URL for this representation.
    pub fn playlist_url(&self) -> &str {
        &self.playlist_url
    }

    /// Sets whether this representation has been loaded/initialized.
    pub fn set_initialized(&mut self, initialized: bool) {
        self.loaded = initialized;
    }

    /// Returns `true` if the representation has been loaded (`HLSRepresentation::initialized()`).
    pub fn initialized(&self) -> bool {
        self.loaded
    }

    /// Sets whether this representation represents a live media playlist.
    pub fn set_live(&mut self, live: bool) {
        self.live = live;
    }

    /// Returns `true` if this representation is live (`HLSRepresentation::isLive()`).
    pub fn is_live(&self) -> bool {
        self.live
    }
}

/// Adaptation set container holding HLS representations within a period.
///
/// Mirrors `adaptive::playlist::BaseAdaptationSet` usage in `M3U8::isLive()`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct M3u8AdaptationSet {
    pub description: String,
    pub lang: String,
    representations: Vec<HlsRepresentation>,
}

impl M3u8AdaptationSet {
    /// Creates an empty adaptation set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends an [`HlsRepresentation`] to this adaptation set.
    pub fn add_representation(&mut self, rep: HlsRepresentation) {
        self.representations.push(rep);
    }

    /// Returns all representations in this adaptation set (`getRepresentations()`).
    pub fn get_representations(&self) -> &[HlsRepresentation] {
        &self.representations
    }

    /// Returns mutable access to all representations in this adaptation set.
    pub fn get_representations_mut(&mut self) -> &mut Vec<HlsRepresentation> {
        &mut self.representations
    }
}

/// Period container holding adaptation sets within an `M3u8` playlist.
///
/// Mirrors `adaptive::playlist::BasePeriod` usage in `M3U8::isLive()`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct M3u8Period {
    pub duration: VlcTick,
    pub start_time: VlcTick,
    adaptation_sets: Vec<M3u8AdaptationSet>,
}

impl M3u8Period {
    /// Creates an empty period.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends an [`M3u8AdaptationSet`] to this period.
    pub fn add_adaptation_set(&mut self, set: M3u8AdaptationSet) {
        self.adaptation_sets.push(set);
    }

    /// Returns all adaptation sets in this period (`getAdaptationSets()`).
    pub fn get_adaptation_sets(&self) -> &[M3u8AdaptationSet] {
        &self.adaptation_sets
    }

    /// Returns mutable access to all adaptation sets in this period.
    pub fn get_adaptation_sets_mut(&mut self) -> &mut Vec<M3u8AdaptationSet> {
        &mut self.adaptation_sets
    }
}

/// HLS M3U8 playlist (`hls::playlist::M3U8`).
///
/// Mirrors `M3U8` (subclass of `adaptive::playlist::BasePlaylist`) from
/// `modules/demux/hls/playlist/M3U8.cpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct M3u8 {
    pub duration: VlcTick,
    pub playback_start: i64,
    pub availability_end_time: VlcTick,
    pub availability_start_time: VlcTick,
    pub min_update_period: VlcTick,
    pub max_segment_duration: VlcTick,
    pub time_shift_buffer_depth: VlcTick,
    pub suggested_presentation_delay: VlcTick,
    pub presentation_start_offset: VlcTick,
    periods: Vec<M3u8Period>,
    base_urls: Vec<String>,
    playlist_url: String,
    playlist_type: String,
    min_buffer_time: VlcTick,
    max_buffer_time: VlcTick,
    needs_updates: bool,
}

/// Upstream-case alias matching `hls::playlist::M3U8`.
pub type M3U8 = M3u8;

impl Default for M3u8 {
    fn default() -> Self {
        Self::new()
    }
}

impl M3u8 {
    /// Constructs a new `M3u8` playlist (`M3U8::M3U8`).
    ///
    /// Initializes `BasePlaylist` defaults and overrides `min_update_period`
    /// to `vlc_tick_from_sec(5)` (`VLC_TICK_FROM_SEC(5)`).
    pub fn new() -> Self {
        Self {
            duration: 0,
            playback_start: 0,
            availability_end_time: 0,
            availability_start_time: 0,
            min_update_period: M3U8_DEFAULT_MIN_UPDATE_PERIOD,
            max_segment_duration: 0,
            time_shift_buffer_depth: 0,
            suggested_presentation_delay: 0,
            presentation_start_offset: 0,
            periods: Vec::new(),
            base_urls: Vec::new(),
            playlist_url: String::new(),
            playlist_type: String::new(),
            min_buffer_time: 0,
            max_buffer_time: 0,
            needs_updates: true,
        }
    }

    /// Determines whether the M3U8 playlist is live (`M3U8::isLive() const`).
    ///
    /// Iterates across every period, adaptation set, and representation:
    /// - Uninitialized representations (`!rep.initialized()`) are ignored.
    /// - Any initialized non-live representation immediately returns `false`
    ///   ("Any non live has higher priority").
    /// - Returns `true` only if at least one initialized representation is live
    ///   and no initialized representation is VOD/non-live.
    pub fn is_live(&self) -> bool {
        let mut b_live = false;
        for period in &self.periods {
            for adapt_set in period.get_adaptation_sets() {
                for rep in adapt_set.get_representations() {
                    if rep.initialized() {
                        if rep.is_live() {
                            b_live = true;
                        } else {
                            return false; // Any non live has higher priority
                        }
                    }
                }
            }
        }
        b_live
    }

    /// Returns whether the playlist uses low-latency mode (`BasePlaylist::isLowLatency`).
    pub fn is_low_latency(&self) -> bool {
        false
    }

    /// Appends a period to the playlist (`BasePlaylist::addPeriod`).
    pub fn add_period(&mut self, period: M3u8Period) {
        self.periods.push(period);
    }

    /// Returns the playlist's periods (`BasePlaylist::getPeriods`).
    pub fn get_periods(&self) -> &[M3u8Period] {
        &self.periods
    }

    /// Returns mutable access to the playlist's periods.
    pub fn get_periods_mut(&mut self) -> &mut Vec<M3u8Period> {
        &mut self.periods
    }

    /// Returns the first period if present (`BasePlaylist::getFirstPeriod`).
    pub fn get_first_period(&self) -> Option<&M3u8Period> {
        self.periods.first()
    }

    /// Appends a base URL (`BasePlaylist::addBaseUrl`).
    pub fn add_base_url(&mut self, url: impl Into<String>) {
        self.base_urls.push(url.into());
    }

    /// Returns the configured base URLs.
    pub fn base_urls(&self) -> &[String] {
        &self.base_urls
    }

    /// Sets the playlist URL (`BasePlaylist::setPlaylistUrl`).
    pub fn set_playlist_url(&mut self, url: impl Into<String>) {
        self.playlist_url = url.into();
    }

    /// Returns the playlist URL.
    pub fn playlist_url(&self) -> &str {
        &self.playlist_url
    }

    /// Sets the playlist type string (`BasePlaylist::setType`).
    pub fn set_type(&mut self, playlist_type: impl Into<String>) {
        self.playlist_type = playlist_type.into();
    }

    /// Returns the playlist type string.
    pub fn playlist_type(&self) -> &str {
        &self.playlist_type
    }

    /// Sets minimum buffering duration (`BasePlaylist::setMinBuffering`).
    pub fn set_min_buffering(&mut self, min: VlcTick) {
        self.min_buffer_time = min;
    }

    /// Sets maximum buffering duration (`BasePlaylist::setMaxBuffering`).
    pub fn set_max_buffering(&mut self, max: VlcTick) {
        self.max_buffer_time = max;
    }

    /// Returns minimum buffering duration (`BasePlaylist::getMinBuffering`).
    pub fn get_min_buffering(&self) -> VlcTick {
        self.min_buffer_time
    }

    /// Returns maximum buffering duration (`BasePlaylist::getMaxBuffering`).
    pub fn get_max_buffering(&self) -> VlcTick {
        self.max_buffer_time
    }

    /// Returns whether the playlist needs periodic updates (`BasePlaylist::needsUpdates`).
    pub fn needs_updates(&self) -> bool {
        self.needs_updates
    }

    /// Updates whether the playlist needs periodic updates.
    pub fn set_needs_updates(&mut self, needs_updates: bool) {
        self.needs_updates = needs_updates;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_sets_five_second_min_update_period() {
        let m3u8 = M3U8::new();
        assert_eq!(m3u8.min_update_period, vlc_tick_from_sec(5));
        assert_eq!(m3u8.min_update_period, 5_000_000);
        assert!(m3u8.needs_updates());
        assert!(!m3u8.is_live());
    }

    #[test]
    fn is_live_requires_at_least_one_initialized_live_representation() {
        let mut m3u8 = M3u8::new();
        let mut period = M3u8Period::new();
        let mut set = M3u8AdaptationSet::new();

        // Uninitialized representations must be ignored even if live=true or live=false.
        set.add_representation(HlsRepresentation::with_state("uninit_live", false, true));
        set.add_representation(HlsRepresentation::with_state("uninit_vod", false, false));
        period.add_adaptation_set(set);
        m3u8.add_period(period);
        assert!(!m3u8.is_live());

        // Adding an initialized live representation flips playlist to live.
        m3u8.get_periods_mut()[0].get_adaptation_sets_mut()[0]
            .add_representation(HlsRepresentation::with_state("init_live", true, true));
        assert!(m3u8.is_live());
    }

    #[test]
    fn is_live_returns_false_if_any_initialized_representation_is_non_live() {
        let mut m3u8 = M3u8::new();

        let mut period1 = M3u8Period::new();
        let mut set1 = M3u8AdaptationSet::new();
        set1.add_representation(HlsRepresentation::with_state("stream_a", true, true));
        period1.add_adaptation_set(set1);
        m3u8.add_period(period1);

        let mut period2 = M3u8Period::new();
        let mut set2 = M3u8AdaptationSet::new();
        set2.add_representation(HlsRepresentation::with_state("stream_b", true, false));
        set2.add_representation(HlsRepresentation::with_state("stream_c", true, true));
        period2.add_adaptation_set(set2);
        m3u8.add_period(period2);

        // Non-live initialized representation has higher priority across all periods/sets.
        assert!(!m3u8.is_live());
    }

    #[test]
    fn buffering_and_url_metadata_accessors() {
        let mut m3u8 = M3u8::new();
        m3u8.set_playlist_url("https://example.com/master.m3u8");
        m3u8.add_base_url("https://cdn.example.com/");
        m3u8.set_type("VOD");
        m3u8.set_min_buffering(vlc_tick_from_sec(2));
        m3u8.set_max_buffering(vlc_tick_from_sec(30));

        assert_eq!(m3u8.playlist_url(), "https://example.com/master.m3u8");
        assert_eq!(m3u8.base_urls(), &["https://cdn.example.com/"]);
        assert_eq!(m3u8.playlist_type(), "VOD");
        assert_eq!(m3u8.get_min_buffering(), 2_000_000);
        assert_eq!(m3u8.get_max_buffering(), 30_000_000);
        assert!(!m3u8.is_low_latency());
    }
}
