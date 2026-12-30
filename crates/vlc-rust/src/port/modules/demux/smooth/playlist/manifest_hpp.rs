//! Pure-Rust port of `videolan/vlc` `modules/demux/smooth/playlist/Manifest.hpp`
//! (and default initialization / `isLive()` contract from `Manifest.cpp`).
//!
//! Upstream provenance:
//! - Source: `modules/demux/smooth/playlist/Manifest.hpp`
//! - Copyright (C) 2015 - VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later

use crate::prelude::*;

/// XML namespace string for Microsoft Smooth Streaming manifests.
///
/// Mirrors `smooth::playlist::NS_SMOOTH` in `modules/demux/smooth/playlist/Manifest.hpp`.
pub const NS_SMOOTH: &str = "";

/// Default Smooth Streaming timescale (100-nanosecond ticks per second).
///
/// Matches `Timescale(10000000)` installed by `Manifest::Manifest`.
pub const DEFAULT_SMOOTH_TIMESCALE: u64 = 10_000_000;

/// Default minimum manifest update period (`5` seconds) for Smooth Streaming.
///
/// Matches `minUpdatePeriod = VLC_TICK_FROM_SEC(5)` in `Manifest::Manifest`.
pub const DEFAULT_MIN_UPDATE_PERIOD: VlcTick = vlc_tick_from_sec(5);

/// Lightweight safe handle representing an upstream `vlc_object_t *` owner.
#[derive(Debug, Clone, Default, Eq, PartialEq, Hash)]
pub struct VlcObjectRef {
    pub id: u64,
    pub name: String,
}

impl VlcObjectRef {
    /// Creates a new object reference handle.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }
}

/// Microsoft Smooth Streaming manifest playlist model.
///
/// Mirrors `class smooth::playlist::Manifest : public adaptive::playlist::BasePlaylist`
/// from `modules/demux/smooth/playlist/Manifest.hpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// Total presentation duration (`BasePlaylist::duration`).
    pub duration: VlcTick,
    /// Wall-clock playback start timestamp (`BasePlaylist::playbackStart`).
    pub playback_start: i64,
    /// Live availability end time (`BasePlaylist::availabilityEndTime`).
    pub availability_end_time: VlcTick,
    /// Live availability start time (`BasePlaylist::availabilityStartTime`).
    pub availability_start_time: VlcTick,
    /// Minimum manifest refresh interval (`BasePlaylist::minUpdatePeriod`).
    pub min_update_period: VlcTick,
    /// Maximum segment duration (`BasePlaylist::maxSegmentDuration`).
    pub max_segment_duration: VlcTick,
    /// DVR window length (`BasePlaylist::timeShiftBufferDepth`).
    pub time_shift_buffer_depth: VlcTick,
    /// Suggested presentation delay (`BasePlaylist::suggestedPresentationDelay`).
    pub suggested_presentation_delay: VlcTick,
    /// Presentation start offset (`BasePlaylist::presentationStartOffset`).
    pub presentation_start_offset: VlcTick,
    /// Inheritable Smooth timescale attribute (`TimescaleAttr`, defaults to 10,000,000).
    timescale: u64,
    /// Optional owning VLC object reference (`BasePlaylist::p_object`).
    vlc_object: Option<VlcObjectRef>,
    /// Registered base URLs (`BasePlaylist::baseUrls`).
    base_urls: Vec<String>,
    /// Manifest source URL (`BasePlaylist::playlistUrl`).
    playlist_url: String,
    /// Playlist type label (`BasePlaylist::type`).
    playlist_type: String,
    /// Minimum buffering duration (`BasePlaylist::minBufferTime`).
    min_buffer_time: VlcTick,
    /// Maximum buffering duration (`BasePlaylist::maxBufferTime`).
    max_buffer_time: VlcTick,
    /// Whether periodic manifest updates are required (`BasePlaylist::b_needsUpdates`).
    b_needs_updates: bool,
    /// Whether this Smooth Streaming manifest represents a live presentation (`Manifest::b_live`).
    b_live: bool,
}

impl Default for Manifest {
    fn default() -> Self {
        Self::new(None)
    }
}

impl Manifest {
    /// Constructs a new Smooth Streaming [`Manifest`] with default Smooth attributes.
    ///
    /// Mirrors `Manifest::Manifest(vlc_object_t *)`:
    /// - Sets `min_update_period` to 5 seconds (`vlc_tick_from_sec(5)`).
    /// - Sets default timescale to `10_000_000` (100ns units).
    /// - Initializes `b_live` to `false`.
    pub fn new(vlc_object: Option<VlcObjectRef>) -> Self {
        Self {
            duration: 0,
            playback_start: 0,
            availability_end_time: 0,
            availability_start_time: 0,
            min_update_period: DEFAULT_MIN_UPDATE_PERIOD,
            max_segment_duration: 0,
            time_shift_buffer_depth: 0,
            suggested_presentation_delay: 0,
            presentation_start_offset: 0,
            timescale: DEFAULT_SMOOTH_TIMESCALE,
            vlc_object,
            base_urls: Vec::new(),
            playlist_url: String::new(),
            playlist_type: String::new(),
            min_buffer_time: 0,
            max_buffer_time: 0,
            b_needs_updates: true,
            b_live: false,
        }
    }

    /// Returns `true` if the manifest represents a live stream.
    ///
    /// Mirrors `bool Manifest::isLive() const override`.
    pub const fn is_live(&self) -> bool {
        self.b_live
    }

    /// Sets the live flag (mirrors `friend class ManifestParser` mutating `b_live`).
    pub fn set_live(&mut self, live: bool) {
        self.b_live = live;
    }

    /// Returns `true` when low-latency mode applies (`BasePlaylist::isLowLatency`).
    pub const fn is_low_latency(&self) -> bool {
        false
    }

    /// Returns the manifest timescale (defaults to `10_000_000` / 100ns ticks).
    pub const fn timescale(&self) -> u64 {
        self.timescale
    }

    /// Updates the manifest timescale; ignores zero to keep division valid.
    pub fn set_timescale(&mut self, timescale: u64) -> VlcResult<()> {
        if timescale == 0 {
            return Err(VlcError::InvalidArg(
                "manifest timescale must be non-zero".to_string(),
            ));
        }
        self.timescale = timescale;
        Ok(())
    }

    /// Converts a Smooth Streaming tick value in the manifest's `timescale` into a [`VlcTick`].
    pub fn scale_to_tick(&self, units: u64) -> VlcTick {
        let ts = self.timescale.max(1) as u128;
        let scaled = (units as u128).saturating_mul(CLOCK_FREQ as u128) / ts;
        i64::try_from(scaled).unwrap_or(i64::MAX)
    }

    /// Returns the owning VLC object reference, if present (`BasePlaylist::getVLCObject`).
    pub fn vlc_object(&self) -> Option<&VlcObjectRef> {
        self.vlc_object.as_ref()
    }

    /// Sets the playlist type tag (`BasePlaylist::setType`).
    pub fn set_type(&mut self, kind: impl Into<String>) {
        self.playlist_type = kind.into();
    }

    /// Returns the playlist type tag.
    pub fn playlist_type(&self) -> &str {
        &self.playlist_type
    }

    /// Sets the minimum buffering duration (`BasePlaylist::setMinBuffering`).
    pub fn set_min_buffering(&mut self, min: VlcTick) {
        self.min_buffer_time = min;
    }

    /// Returns the minimum buffering duration (`BasePlaylist::getMinBuffering`).
    pub const fn min_buffering(&self) -> VlcTick {
        self.min_buffer_time
    }

    /// Sets the maximum buffering duration (`BasePlaylist::setMaxBuffering`).
    pub fn set_max_buffering(&mut self, max: VlcTick) {
        self.max_buffer_time = max;
    }

    /// Returns the maximum buffering duration (`BasePlaylist::getMaxBuffering`).
    pub const fn max_buffering(&self) -> VlcTick {
        self.max_buffer_time
    }

    /// Appends a base URL entry (`BasePlaylist::addBaseUrl`).
    pub fn add_base_url(&mut self, url: impl Into<String>) {
        self.base_urls.push(url.into());
    }

    /// Returns all registered base URLs.
    pub fn base_urls(&self) -> &[String] {
        &self.base_urls
    }

    /// Sets the source playlist URL (`BasePlaylist::setPlaylistUrl`).
    pub fn set_playlist_url(&mut self, url: impl Into<String>) {
        self.playlist_url = url.into();
    }

    /// Returns the source playlist URL.
    pub fn playlist_url(&self) -> &str {
        &self.playlist_url
    }

    /// Returns whether periodic playlist refreshes are needed (`BasePlaylist::needsUpdates`).
    pub const fn needs_updates(&self) -> bool {
        self.b_needs_updates
    }

    /// Sets whether periodic playlist refreshes are needed.
    pub fn set_needs_updates(&mut self, needs_updates: bool) {
        self.b_needs_updates = needs_updates;
    }

    /// Merges live metadata from an updated [`Manifest`] snapshot (`BasePlaylist::updateWith`).
    pub fn update_with(&mut self, updated: &Manifest) {
        self.availability_end_time = updated.availability_end_time;
        self.b_live = updated.b_live;
        if updated.duration > 0 {
            self.duration = updated.duration;
        }
        if updated.time_shift_buffer_depth > 0 {
            self.time_shift_buffer_depth = updated.time_shift_buffer_depth;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_defaults_match_upstream_constructor() {
        let manifest = Manifest::default();
        assert_eq!(NS_SMOOTH, "");
        assert!(!manifest.is_live());
        assert!(!manifest.is_low_latency());
        assert_eq!(manifest.min_update_period, vlc_tick_from_sec(5));
        assert_eq!(manifest.timescale(), 10_000_000);
        assert!(manifest.needs_updates());
    }

    #[test]
    fn manifest_live_flag_and_timescale_conversion() {
        let mut manifest = Manifest::new(Some(VlcObjectRef::new(42, "smooth")));
        assert_eq!(manifest.vlc_object().map(|o| o.id), Some(42));

        manifest.set_live(true);
        assert!(manifest.is_live());

        // 20_000_000 ticks at 10_000_000 Hz = 2 seconds = 2_000_000 VLC ticks.
        assert_eq!(manifest.scale_to_tick(20_000_000), vlc_tick_from_sec(2));

        assert!(manifest.set_timescale(0).is_err());
        assert!(manifest.set_timescale(1_000).is_ok());
        assert_eq!(manifest.scale_to_tick(250), vlc_tick_from_ms(250));
    }

    #[test]
    fn manifest_update_with_and_buffering_bounds() {
        let mut base = Manifest::default();
        base.set_playlist_url("https://example.invalid/Manifest");
        base.add_base_url("https://cdn.example.invalid/");
        base.set_min_buffering(vlc_tick_from_sec(2));
        base.set_max_buffering(vlc_tick_from_sec(30));

        assert_eq!(base.playlist_url(), "https://example.invalid/Manifest");
        assert_eq!(base.base_urls(), &["https://cdn.example.invalid/"]);
        assert_eq!(base.min_buffering(), vlc_tick_from_sec(2));
        assert_eq!(base.max_buffering(), vlc_tick_from_sec(30));

        let mut updated = Manifest::default();
        updated.set_live(true);
        updated.availability_end_time = vlc_tick_from_sec(120);
        updated.duration = vlc_tick_from_sec(600);
        updated.time_shift_buffer_depth = vlc_tick_from_sec(60);

        base.update_with(&updated);
        assert!(base.is_live());
        assert_eq!(base.availability_end_time, vlc_tick_from_sec(120));
        assert_eq!(base.duration, vlc_tick_from_sec(600));
        assert_eq!(base.time_shift_buffer_depth, vlc_tick_from_sec(60));
    }
}
