//! Pure-Rust port of `videolan/vlc` upstream header:
//! `modules/demux/hls/playlist/M3U8.hpp`
//!
//! Upstream provenance:
//! - Copyright © 2015 - VideoLAN and VLC Authors
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GPL-2.0-or-later.
//!
//! Declares the HLS `M3U8` playlist model (`hls::playlist::M3U8`), extending
//! the adaptive playlist contract (`adaptive::playlist::BasePlaylist`) with
//! HLS-specific liveness resolution and default refresh interval.

use crate::prelude::*;

/// Default minimum playlist reload interval for HLS M3U8 playlists (5 seconds).
pub const M3U8_DEFAULT_MIN_UPDATE_PERIOD: VlcTick = vlc_tick_from_sec(5);

/// Representation-level liveness state queried by `M3U8::is_live()`.
///
/// Mirrors the `HLSRepresentation` attributes inspected when determining
/// whether an M3U8 playlist is live or VOD/event-completed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HlsRepresentationInfo {
    pub id: String,
    pub initialized: bool,
    pub live: bool,
    pub bandwidth: u64,
}

impl HlsRepresentationInfo {
    pub fn new(id: impl Into<String>, initialized: bool, live: bool) -> Self {
        Self {
            id: id.into(),
            initialized,
            live,
            bandwidth: 0,
        }
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    pub fn is_live(&self) -> bool {
        self.live
    }
}

/// Adaptation set containing HLS representations within a playlist period.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HlsAdaptationSet {
    pub id: String,
    pub representations: Vec<HlsRepresentationInfo>,
}

impl HlsAdaptationSet {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            representations: Vec::new(),
        }
    }

    pub fn add_representation(&mut self, rep: HlsRepresentationInfo) {
        self.representations.push(rep);
    }

    pub fn get_representations(&self) -> &[HlsRepresentationInfo] {
        &self.representations
    }
}

/// Period node in an adaptive / HLS playlist.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HlsPeriod {
    pub id: String,
    pub start: VlcTick,
    pub duration: VlcTick,
    pub adaptation_sets: Vec<HlsAdaptationSet>,
}

impl HlsPeriod {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            start: VLC_TICK_INVALID,
            duration: VLC_TICK_INVALID,
            adaptation_sets: Vec::new(),
        }
    }

    pub fn add_adaptation_set(&mut self, set: HlsAdaptationSet) {
        self.adaptation_sets.push(set);
    }

    pub fn get_adaptation_sets(&self) -> &[HlsAdaptationSet] {
        &self.adaptation_sets
    }
}

/// Virtual playlist interface corresponding to `adaptive::playlist::BasePlaylist`.
pub trait AdaptivePlaylist {
    fn is_live(&self) -> bool;
    fn is_low_latency(&self) -> bool;
    fn needs_updates(&self) -> bool;
    fn min_update_period(&self) -> VlcTick;
    fn playlist_url(&self) -> &str;
}

/// Self-contained representation of `adaptive::playlist::BasePlaylist` state
/// inherited by `hls::playlist::M3U8`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BasePlaylist {
    pub duration: VlcTick,
    pub playback_start: i64,
    pub availability_end_time: VlcTick,
    pub availability_start_time: VlcTick,
    pub min_update_period: VlcTick,
    pub max_segment_duration: VlcTick,
    pub time_shift_buffer_depth: VlcTick,
    pub suggested_presentation_delay: VlcTick,
    pub presentation_start_offset: VlcTick,
    pub periods: Vec<HlsPeriod>,
    pub base_urls: Vec<String>,
    pub playlist_url: String,
    pub playlist_type: String,
    pub min_buffer_time: VlcTick,
    pub max_buffer_time: VlcTick,
    pub needs_updates: bool,
    pub low_latency: bool,
}

impl Default for BasePlaylist {
    fn default() -> Self {
        Self {
            duration: VLC_TICK_INVALID,
            playback_start: 0,
            availability_end_time: VLC_TICK_INVALID,
            availability_start_time: VLC_TICK_INVALID,
            min_update_period: VLC_TICK_INVALID,
            max_segment_duration: VLC_TICK_INVALID,
            time_shift_buffer_depth: VLC_TICK_INVALID,
            suggested_presentation_delay: VLC_TICK_INVALID,
            presentation_start_offset: VLC_TICK_INVALID,
            periods: Vec::new(),
            base_urls: Vec::new(),
            playlist_url: String::new(),
            playlist_type: String::new(),
            min_buffer_time: VLC_TICK_INVALID,
            max_buffer_time: VLC_TICK_INVALID,
            needs_updates: false,
            low_latency: false,
        }
    }
}

impl BasePlaylist {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_live(&self) -> bool {
        false
    }

    pub fn is_low_latency(&self) -> bool {
        self.low_latency
    }

    pub fn set_type(&mut self, playlist_type: impl Into<String>) {
        self.playlist_type = playlist_type.into();
    }

    pub fn set_min_buffering(&mut self, min_buffer_time: VlcTick) {
        self.min_buffer_time = min_buffer_time;
    }

    pub fn set_max_buffering(&mut self, max_buffer_time: VlcTick) {
        self.max_buffer_time = max_buffer_time;
    }

    pub fn get_min_buffering(&self) -> VlcTick {
        self.min_buffer_time
    }

    pub fn get_max_buffering(&self) -> VlcTick {
        self.max_buffer_time
    }

    pub fn add_period(&mut self, period: HlsPeriod) {
        self.periods.push(period);
    }

    pub fn add_base_url(&mut self, url: impl Into<String>) {
        self.base_urls.push(url.into());
    }

    pub fn set_playlist_url(&mut self, url: impl Into<String>) {
        self.playlist_url = url.into();
    }

    pub fn get_periods(&self) -> &[HlsPeriod] {
        &self.periods
    }

    pub fn get_first_period(&self) -> Option<&HlsPeriod> {
        self.periods.first()
    }

    pub fn get_next_period(&self, current_index: usize) -> Option<&HlsPeriod> {
        self.periods.get(current_index.saturating_add(1))
    }

    pub fn needs_updates(&self) -> bool {
        self.needs_updates
    }

    pub fn update_with(&mut self, updated: &BasePlaylist) {
        if !updated.periods.is_empty() {
            self.periods = updated.periods.clone();
        }
        if !updated.base_urls.is_empty() {
            self.base_urls = updated.base_urls.clone();
        }
        if !updated.playlist_url.is_empty() {
            self.playlist_url = updated.playlist_url.clone();
        }
        if updated.duration != VLC_TICK_INVALID {
            self.duration = updated.duration;
        }
        if updated.min_update_period != VLC_TICK_INVALID {
            self.min_update_period = updated.min_update_period;
        }
        self.availability_end_time = updated.availability_end_time;
        self.needs_updates = updated.needs_updates;
        self.low_latency = updated.low_latency;
    }
}

/// HLS M3U8 playlist (`hls::playlist::M3U8` in `modules/demux/hls/playlist/M3U8.hpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct M3U8 {
    pub object_name: String,
    pub base: BasePlaylist,
}

impl Default for M3U8 {
    fn default() -> Self {
        Self::new("hls-m3u8")
    }
}

impl M3U8 {
    /// Constructs a new `M3U8` playlist bound to a VLC object identifier,
    /// initializing `min_update_period` to 5 seconds (`VLC_TICK_FROM_SEC(5)`).
    pub fn new(object_name: impl Into<String>) -> Self {
        let mut base = BasePlaylist::new();
        base.min_update_period = M3U8_DEFAULT_MIN_UPDATE_PERIOD;
        Self {
            object_name: object_name.into(),
            base,
        }
    }

    /// Returns `true` when at least one initialized HLS representation is live
    /// and no initialized representation is non-live.
    ///
    /// Any initialized non-live (VOD / ended) representation takes priority
    /// and causes `is_live()` to return `false`.
    pub fn is_live(&self) -> bool {
        let mut live = false;
        for period in &self.base.periods {
            for adapt_set in &period.adaptation_sets {
                for rep in &adapt_set.representations {
                    if rep.is_initialized() {
                        if rep.is_live() {
                            live = true;
                        } else {
                            return false;
                        }
                    }
                }
            }
        }
        live
    }

    pub fn is_low_latency(&self) -> bool {
        self.base.is_low_latency()
    }

    pub fn set_type(&mut self, playlist_type: impl Into<String>) {
        self.base.set_type(playlist_type);
    }

    pub fn set_min_buffering(&mut self, min_buffer_time: VlcTick) {
        self.base.set_min_buffering(min_buffer_time);
    }

    pub fn set_max_buffering(&mut self, max_buffer_time: VlcTick) {
        self.base.set_max_buffering(max_buffer_time);
    }

    pub fn get_min_buffering(&self) -> VlcTick {
        self.base.get_min_buffering()
    }

    pub fn get_max_buffering(&self) -> VlcTick {
        self.base.get_max_buffering()
    }

    pub fn add_period(&mut self, period: HlsPeriod) {
        self.base.add_period(period);
    }

    pub fn add_base_url(&mut self, url: impl Into<String>) {
        self.base.add_base_url(url);
    }

    pub fn set_playlist_url(&mut self, url: impl Into<String>) {
        self.base.set_playlist_url(url);
    }

    pub fn get_periods(&self) -> &[HlsPeriod] {
        self.base.get_periods()
    }

    pub fn get_first_period(&self) -> Option<&HlsPeriod> {
        self.base.get_first_period()
    }

    pub fn get_next_period(&self, current_index: usize) -> Option<&HlsPeriod> {
        self.base.get_next_period(current_index)
    }

    pub fn needs_updates(&self) -> bool {
        self.base.needs_updates()
    }

    pub fn min_update_period(&self) -> VlcTick {
        self.base.min_update_period
    }

    pub fn playlist_url(&self) -> &str {
        &self.base.playlist_url
    }

    pub fn update_with(&mut self, updated: &M3U8) {
        self.base.update_with(&updated.base);
    }
}

impl AdaptivePlaylist for M3U8 {
    fn is_live(&self) -> bool {
        M3U8::is_live(self)
    }

    fn is_low_latency(&self) -> bool {
        self.base.is_low_latency()
    }

    fn needs_updates(&self) -> bool {
        self.base.needs_updates()
    }

    fn min_update_period(&self) -> VlcTick {
        self.base.min_update_period
    }

    fn playlist_url(&self) -> &str {
        &self.base.playlist_url
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_m3u8_sets_five_second_update_period_and_not_live() {
        let playlist = M3U8::new("demux_hls");
        assert_eq!(playlist.min_update_period(), vlc_tick_from_sec(5));
        assert_eq!(playlist.object_name, "demux_hls");
        assert!(!playlist.is_live());
    }

    #[test]
    fn is_live_requires_initialized_live_and_no_initialized_vod() {
        let mut playlist = M3U8::default();

        let mut set_live = HlsAdaptationSet::new("video");
        set_live.add_representation(HlsRepresentationInfo::new("1080p", true, true));
        set_live.add_representation(HlsRepresentationInfo::new("uninit_vod", false, false));

        let mut period = HlsPeriod::new("p0");
        period.add_adaptation_set(set_live);
        playlist.add_period(period);

        // Uninitialized non-live representation is ignored; initialized live makes it live.
        assert!(playlist.is_live());

        // Adding an initialized non-live representation overrides liveness to false.
        let mut set_audio = HlsAdaptationSet::new("audio");
        set_audio.add_representation(HlsRepresentationInfo::new("aac", true, false));
        let mut period2 = HlsPeriod::new("p1");
        period2.add_adaptation_set(set_audio);
        playlist.add_period(period2);

        assert!(!playlist.is_live());
    }

    #[test]
    fn base_playlist_metadata_and_period_navigation() {
        let mut playlist = M3U8::new("hls");
        playlist.set_playlist_url("https://example.com/master.m3u8");
        playlist.add_base_url("https://example.com/");
        playlist.set_type("EVENT");
        playlist.set_min_buffering(vlc_tick_from_ms(1500));
        playlist.set_max_buffering(vlc_tick_from_sec(10));
        playlist.add_period(HlsPeriod::new("p0"));
        playlist.add_period(HlsPeriod::new("p1"));

        assert_eq!(playlist.playlist_url(), "https://example.com/master.m3u8");
        assert_eq!(playlist.get_min_buffering(), vlc_tick_from_ms(1500));
        assert_eq!(playlist.get_max_buffering(), vlc_tick_from_sec(10));
        assert_eq!(playlist.get_first_period().map(|p| p.id.as_str()), Some("p0"));
        assert_eq!(playlist.get_next_period(0).map(|p| p.id.as_str()), Some("p1"));
        assert!(playlist.get_next_period(1).is_none());
    }
}
