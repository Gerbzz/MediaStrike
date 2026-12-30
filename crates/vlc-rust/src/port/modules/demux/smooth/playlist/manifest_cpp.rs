//! Pure-Rust port of `videolan/vlc` `modules/demux/smooth/playlist/Manifest.cpp`
//! (and its associated declarations in `modules/demux/smooth/playlist/Manifest.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright © 2015 - VideoLAN and VLC Authors
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`) / compatible with `GPL-2.0-or-later` distribution.

use std::fmt;

use crate::prelude::*;

/// Smooth Streaming XML namespace (`NS_SMOOTH`).
pub const NS_SMOOTH: &str = "";

/// Default manifest refresh interval (`minUpdatePeriod = VLC_TICK_FROM_SEC(5)`).
pub const DEFAULT_MIN_UPDATE_PERIOD: VlcTick = vlc_tick_from_sec(5);

/// Default Smooth Streaming timescale: 10,000,000 ticks per second (100 ns units).
pub const DEFAULT_SMOOTH_TIMESCALE: u64 = 10_000_000;

/// Adaptive playlist timescale (`adaptive::Timescale`), expressed in ticks per second.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct Timescale(pub u64);

impl Timescale {
    /// Creates a new [`Timescale`] from units per second.
    pub const fn new(scale: u64) -> Self {
        Self(scale)
    }

    /// Returns the raw units-per-second value.
    pub const fn as_u64(self) -> u64 {
        self.0
    }

    /// Returns `true` when the timescale is non-zero and usable for conversions.
    pub const fn is_valid(self) -> bool {
        self.0 > 0
    }

    /// Converts a scaled timestamp/duration into microsecond [`VlcTick`] units.
    pub fn to_tick(self, scaled: u64) -> VlcResult<VlcTick> {
        if self.0 == 0 {
            return Err(VlcError::InvalidArg("timescale must be non-zero".to_owned()));
        }
        let ticks = (scaled as u128)
            .saturating_mul(CLOCK_FREQ as u128)
            / (self.0 as u128);
        i64::try_from(ticks)
            .map_err(|_| VlcError::InvalidArg("scaled value overflows VlcTick".to_owned()))
    }

    /// Converts a non-negative [`VlcTick`] duration into this timescale's units.
    pub fn from_tick(self, tick: VlcTick) -> VlcResult<u64> {
        if self.0 == 0 {
            return Err(VlcError::InvalidArg("timescale must be non-zero".to_owned()));
        }
        if tick < 0 {
            return Err(VlcError::InvalidArg("tick must be non-negative".to_owned()));
        }
        let scaled = (tick as u128)
            .saturating_mul(self.0 as u128)
            / (CLOCK_FREQ as u128);
        u64::try_from(scaled)
            .map_err(|_| VlcError::InvalidArg("tick value overflows u64 timescale".to_owned()))
    }

    /// Represents the timescale as `1 / scale` in [`VlcRational`] when representable.
    pub fn as_rational(self) -> Option<VlcRational> {
        let den = u32::try_from(self.0).ok()?;
        if den == 0 {
            None
        } else {
            Some(VlcRational::new(1, den))
        }
    }
}

impl Default for Timescale {
    fn default() -> Self {
        Self(DEFAULT_SMOOTH_TIMESCALE)
    }
}

impl fmt::Display for Timescale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/s", self.0)
    }
}

/// Playlist attribute node entry (`adaptive::playlist::AbstractAttr` / `TimescaleAttr`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ManifestAttribute {
    /// Inheritable timescale attribute (`TimescaleAttr`).
    Timescale(Timescale),
    /// Generic named attribute (`key = value`).
    Custom { name: String, value: VlcMeta },
}

/// Microsoft Smooth Streaming manifest (`smooth::playlist::Manifest`).
///
/// Mirrors `Manifest::Manifest(vlc_object_t *)`, `Manifest::~Manifest()`, and
/// `Manifest::isLive() const`, along with the inherited `adaptive::playlist::BasePlaylist`
/// fields used by Smooth playlist consumers.
#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    pub duration: VlcTick,
    pub playback_start: i64,
    pub availability_end_time: VlcTick,
    pub availability_start_time: VlcTick,
    pub min_update_period: VlcTick,
    pub max_segment_duration: VlcTick,
    pub time_shift_buffer_depth: VlcTick,
    pub suggested_presentation_delay: VlcTick,
    pub presentation_start_offset: VlcTick,
    min_buffer_time: VlcTick,
    max_buffer_time: VlcTick,
    base_urls: Vec<String>,
    playlist_url: String,
    playlist_type: String,
    needs_updates: bool,
    b_live: bool,
    attributes: Vec<ManifestAttribute>,
}

impl Manifest {
    /// Constructs a new Smooth Streaming [`Manifest`] with upstream defaults:
    /// - `min_update_period = vlc_tick_from_sec(5)` (5 seconds)
    /// - `Timescale(10_000_000)` (100 ns units) attribute attached
    /// - `b_live = false`
    pub fn new() -> Self {
        let mut manifest = Self {
            duration: VLC_TICK_INVALID,
            playback_start: 0,
            availability_end_time: VLC_TICK_INVALID,
            availability_start_time: VLC_TICK_INVALID,
            min_update_period: DEFAULT_MIN_UPDATE_PERIOD,
            max_segment_duration: VLC_TICK_INVALID,
            time_shift_buffer_depth: VLC_TICK_INVALID,
            suggested_presentation_delay: VLC_TICK_INVALID,
            presentation_start_offset: VLC_TICK_INVALID,
            min_buffer_time: VLC_TICK_INVALID,
            max_buffer_time: VLC_TICK_INVALID,
            base_urls: Vec::new(),
            playlist_url: String::new(),
            playlist_type: String::new(),
            needs_updates: false,
            b_live: false,
            attributes: Vec::new(),
        };
        manifest.add_attribute(ManifestAttribute::Timescale(Timescale::new(
            DEFAULT_SMOOTH_TIMESCALE,
        )));
        manifest
    }

    /// Returns whether this Smooth manifest describes a live stream (`Manifest::isLive()`).
    pub const fn is_live(&self) -> bool {
        self.b_live
    }

    /// Sets the live flag (`b_live`, populated by `ManifestParser` in C++).
    pub fn set_live(&mut self, live: bool) {
        self.b_live = live;
    }

    /// Returns whether low-latency mode is enabled (`BasePlaylist::isLowLatency()`).
    pub const fn is_low_latency(&self) -> bool {
        false
    }

    /// Adds or replaces an attribute on the manifest (`AttrsNode::addAttribute`).
    pub fn add_attribute(&mut self, attr: ManifestAttribute) {
        if let ManifestAttribute::Timescale(_) = attr {
            if let Some(existing) = self
                .attributes
                .iter_mut()
                .find(|a| matches!(a, ManifestAttribute::Timescale(_)))
            {
                *existing = attr;
                return;
            }
        }
        self.attributes.push(attr);
    }

    /// Returns all attached attributes in insertion order.
    pub fn attributes(&self) -> &[ManifestAttribute] {
        &self.attributes
    }

    /// Returns the active [`Timescale`] attribute if present.
    pub fn timescale(&self) -> Option<Timescale> {
        self.attributes.iter().find_map(|attr| match attr {
            ManifestAttribute::Timescale(ts) => Some(*ts),
            ManifestAttribute::Custom { .. } => None,
        })
    }

    /// Returns the configured minimum update period (`minUpdatePeriod`).
    pub const fn min_update_period(&self) -> VlcTick {
        self.min_update_period
    }

    /// Updates the minimum update period (`minUpdatePeriod`).
    pub fn set_min_update_period(&mut self, period: VlcTick) {
        self.min_update_period = period;
    }

    /// Sets the minimum buffering duration (`BasePlaylist::setMinBuffering`).
    pub fn set_min_buffering(&mut self, min_buffer_time: VlcTick) {
        self.min_buffer_time = min_buffer_time;
    }

    /// Returns the minimum buffering duration (`BasePlaylist::getMinBuffering`).
    pub const fn min_buffering(&self) -> VlcTick {
        self.min_buffer_time
    }

    /// Sets the maximum buffering duration (`BasePlaylist::setMaxBuffering`).
    pub fn set_max_buffering(&mut self, max_buffer_time: VlcTick) {
        self.max_buffer_time = max_buffer_time;
    }

    /// Returns the maximum buffering duration (`BasePlaylist::getMaxBuffering`).
    pub const fn max_buffering(&self) -> VlcTick {
        self.max_buffer_time
    }

    /// Sets the playlist presentation type (`BasePlaylist::setType`).
    pub fn set_type(&mut self, playlist_type: impl Into<String>) {
        self.playlist_type = playlist_type.into();
    }

    /// Returns the playlist presentation type.
    pub fn playlist_type(&self) -> &str {
        &self.playlist_type
    }

    /// Appends a base URL (`BasePlaylist::addBaseUrl`).
    pub fn add_base_url(&mut self, url: impl Into<String>) {
        self.base_urls.push(url.into());
    }

    /// Returns all registered base URLs.
    pub fn base_urls(&self) -> &[String] {
        &self.base_urls
    }

    /// Sets the manifest source URL (`BasePlaylist::setPlaylistUrl`).
    pub fn set_playlist_url(&mut self, url: impl Into<String>) {
        self.playlist_url = url.into();
    }

    /// Returns the manifest source URL.
    pub fn playlist_url(&self) -> &str {
        &self.playlist_url
    }

    /// Returns whether the manifest requires periodic updates (`BasePlaylist::needsUpdates`).
    pub const fn needs_updates(&self) -> bool {
        self.needs_updates
    }

    /// Sets whether the manifest requires periodic updates.
    pub fn set_needs_updates(&mut self, needs_updates: bool) {
        self.needs_updates = needs_updates;
    }
}

impl Default for Manifest {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_defaults_match_upstream_constructor() {
        let manifest = Manifest::new();
        assert!(!manifest.is_live());
        assert_eq!(manifest.min_update_period(), vlc_tick_from_sec(5));
        assert_eq!(manifest.min_update_period, 5 * CLOCK_FREQ);
        assert_eq!(
            manifest.timescale(),
            Some(Timescale::new(DEFAULT_SMOOTH_TIMESCALE))
        );
        assert_eq!(NS_SMOOTH, "");
    }

    #[test]
    fn manifest_live_toggle_and_timescale_override() {
        let mut manifest = Manifest::default();
        assert!(!manifest.is_live());

        manifest.set_live(true);
        assert!(manifest.is_live());

        manifest.add_attribute(ManifestAttribute::Timescale(Timescale::new(90_000)));
        assert_eq!(manifest.timescale(), Some(Timescale::new(90_000)));
        // Timescale attribute replacement should not leave duplicate timescale entries.
        let ts_count = manifest
            .attributes()
            .iter()
            .filter(|a| matches!(a, ManifestAttribute::Timescale(_)))
            .count();
        assert_eq!(ts_count, 1);
    }

    #[test]
    fn timescale_100ns_conversions_are_exact() {
        let ts = Timescale::new(DEFAULT_SMOOTH_TIMESCALE);
        assert!(ts.is_valid());
        assert_eq!(ts.as_rational(), Some(VlcRational::new(1, 10_000_000)));
        // 2.5 seconds in 100ns units = 25,000,000 -> 2,500,000 us.
        assert_eq!(ts.to_tick(25_000_000), Ok(2_500_000));
        assert_eq!(ts.from_tick(2_500_000), Ok(25_000_000));

        let zero = Timescale::new(0);
        assert!(!zero.is_valid());
        assert!(zero.to_tick(10).is_err());
        assert!(zero.from_tick(10).is_err());
    }

    #[test]
    fn manifest_metadata_and_buffering_accessors() {
        let mut manifest = Manifest::new();
        manifest.set_playlist_url("https://example.invalid/Smooth.ism/Manifest");
        manifest.add_base_url("https://example.invalid/Smooth.ism/");
        manifest.set_type("dynamic");
        manifest.set_needs_updates(true);
        manifest.set_min_buffering(vlc_tick_from_ms(2_000));
        manifest.set_max_buffering(vlc_tick_from_sec(30));

        assert_eq!(
            manifest.playlist_url(),
            "https://example.invalid/Smooth.ism/Manifest"
        );
        assert_eq!(
            manifest.base_urls(),
            &["https://example.invalid/Smooth.ism/".to_owned()]
        );
        assert_eq!(manifest.playlist_type(), "dynamic");
        assert!(manifest.needs_updates());
        assert_eq!(manifest.min_buffering(), 2_000_000);
        assert_eq!(manifest.max_buffering(), 30_000_000);
        assert!(!manifest.is_low_latency());
    }
}
