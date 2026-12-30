//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/mpd/MPD.h` (and its
//! header-level contract with `MPD.cpp`, `Profile.hpp`, `ProgramInformation.h`,
//! and `BasePlaylist.hpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/demux/dash/mpd/MPD.h`
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

use crate::prelude::*;

/// MPEG-DASH profile identifier (`dash::mpd::Profile::Name`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ProfileName {
    #[default]
    Unknown,
    Full,
    IsoOnDemand,
    IsoMain,
    IsoLive,
    Mpeg2TsMain,
    Mpeg2TsSimple,
}

/// Mapping table between `ProfileName` and MPEG-DASH URN strings (`Profile.cpp`).
const PROFILE_URN_MAP: &[(ProfileName, &str)] = &[
    (ProfileName::Full, "urn:mpeg:dash:profile:full:2011"),
    (ProfileName::IsoOnDemand, "urn:mpeg:dash:profile:isoff-on-demand:2011"),
    (
        ProfileName::IsoOnDemand,
        "urn:mpeg:mpegB:profile:dash:isoff-basic-on-demand:cm",
    ),
    (ProfileName::IsoOnDemand, "urn:mpeg:dash:profile:isoff-ondemand:2011"),
    (ProfileName::IsoMain, "urn:mpeg:dash:profile:isoff-main:2011"),
    (ProfileName::IsoLive, "urn:mpeg:dash:profile:isoff-live:2011"),
    (ProfileName::Mpeg2TsMain, "urn:mpeg:dash:profile:mp2t-main:2011"),
    (ProfileName::Mpeg2TsSimple, "urn:mpeg:dash:profile:mp2t-simple:2011"),
];

/// MPEG-DASH profile wrapper (`dash::mpd::Profile`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Profile {
    kind: ProfileName,
}

impl Profile {
    /// Constructs a [`Profile`] from a [`ProfileName`].
    pub const fn new(kind: ProfileName) -> Self {
        Self { kind }
    }

    /// Parses a [`Profile`] from a DASH profile URN string.
    pub fn from_urn(urn: &str) -> Self {
        Self {
            kind: Self::name_by_urn(urn),
        }
    }

    /// Resolves a DASH URN string to a [`ProfileName`].
    pub fn name_by_urn(urn: &str) -> ProfileName {
        let trimmed = urn.trim();
        for &(name, candidate) in PROFILE_URN_MAP {
            if trimmed == candidate {
                return name;
            }
        }
        ProfileName::Unknown
    }

    /// Returns the underlying [`ProfileName`].
    pub const fn name(self) -> ProfileName {
        self.kind
    }

    /// Returns the canonical URN string for this profile, if known.
    pub fn as_urn(self) -> &'static str {
        for &(name, urn) in PROFILE_URN_MAP {
            if name == self.kind {
                return urn;
            }
        }
        ""
    }
}

impl From<ProfileName> for Profile {
    fn from(kind: ProfileName) -> Self {
        Self::new(kind)
    }
}

impl From<Profile> for ProfileName {
    fn from(profile: Profile) -> Self {
        profile.kind
    }
}

impl From<&str> for Profile {
    fn from(urn: &str) -> Self {
        Self::from_urn(urn)
    }
}

impl fmt::Display for Profile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_urn())
    }
}

/// Descriptive program metadata in a DASH MPD (`dash::mpd::ProgramInformation`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ProgramInformation {
    more_information_url: String,
    title: String,
    source: String,
    copyright: String,
}

impl ProgramInformation {
    /// Creates an empty [`ProgramInformation`].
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

/// Base adaptive playlist state (`adaptive::playlist::BasePlaylist`).
#[derive(Debug, Clone, Eq, PartialEq)]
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
    base_urls: Vec<String>,
    playlist_url: String,
    playlist_type: String,
    min_buffer_time: VlcTick,
    max_buffer_time: VlcTick,
    needs_updates: bool,
}

impl Default for BasePlaylist {
    fn default() -> Self {
        Self::new()
    }
}

impl BasePlaylist {
    /// Initializes a [`BasePlaylist`] with invalid/unset tick defaults.
    pub fn new() -> Self {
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
            base_urls: Vec::new(),
            playlist_url: String::new(),
            playlist_type: String::new(),
            min_buffer_time: VLC_TICK_INVALID,
            max_buffer_time: VLC_TICK_INVALID,
            needs_updates: false,
        }
    }

    /// Sets the playlist presentation type (`"static"` or `"dynamic"`).
    pub fn set_type(&mut self, playlist_type: impl Into<String>) {
        self.playlist_type = playlist_type.into();
    }

    /// Returns the playlist presentation type string.
    pub fn playlist_type(&self) -> &str {
        &self.playlist_type
    }

    pub fn set_min_buffering(&mut self, min_buffer_time: VlcTick) {
        self.min_buffer_time = min_buffer_time;
    }

    pub fn set_max_buffering(&mut self, max_buffer_time: VlcTick) {
        self.max_buffer_time = max_buffer_time;
    }

    pub const fn get_min_buffering(&self) -> VlcTick {
        self.min_buffer_time
    }

    pub const fn get_max_buffering(&self) -> VlcTick {
        self.max_buffer_time
    }

    pub fn add_base_url(&mut self, url: impl Into<String>) {
        self.base_urls.push(url.into());
    }

    pub fn base_urls(&self) -> &[String] {
        &self.base_urls
    }

    pub fn set_playlist_url(&mut self, url: impl Into<String>) {
        self.playlist_url = url.into();
    }

    pub fn playlist_url(&self) -> &str {
        &self.playlist_url
    }

    /// Resolves the canonical URL segment from the base URL list or playlist URL.
    pub fn get_url_segment(&self) -> &str {
        self.base_urls
            .first()
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.playlist_url)
    }

    pub fn set_needs_updates(&mut self, needs_updates: bool) {
        self.needs_updates = needs_updates;
    }

    pub const fn needs_updates(&self) -> bool {
        self.needs_updates
    }

    /// Base implementation of `BasePlaylist::isLive()`.
    pub fn is_live(&self) -> bool {
        false
    }

    /// Base implementation of `BasePlaylist::isLowLatency()`.
    pub fn is_low_latency(&self) -> bool {
        false
    }

    /// Formats a debug summary mirroring `BasePlaylist::debug()`.
    pub fn debug_summary(&self) -> String {
        format!(
            "BasePlaylist type={:?} duration={}s minBufferTime={} maxBufferTime={} baseUrl={}",
            self.playlist_type,
            sec_from_vlc_tick(self.duration),
            self.min_buffer_time,
            self.max_buffer_time,
            self.get_url_segment()
        )
    }
}

/// Virtual playlist interface overridden by [`Mpd`].
pub trait Playlist {
    fn is_live(&self) -> bool;
    fn is_low_latency(&self) -> bool;
    fn debug_summary(&self) -> String;
}

/// MPEG-DASH Media Presentation Description (`dash::mpd::MPD`).
///
/// Mirrors `modules/demux/dash/mpd/MPD.h`, inheriting `BasePlaylist` fields
/// and overriding `isLive`, `isLowLatency`, and `debug`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Mpd {
    pub base: BasePlaylist,
    pub program_info: Option<ProgramInformation>,
    profile: Profile,
    low_latency: bool,
}

/// Upstream C++ class-name alias for [`Mpd`].
#[allow(non_camel_case_types)]
pub type MPD = Mpd;

impl Mpd {
    /// Creates a new [`Mpd`] with the given [`Profile`], `program_info = None`,
    /// and `low_latency = false`.
    pub fn new(profile: Profile) -> Self {
        Self {
            base: BasePlaylist::new(),
            program_info: None,
            profile,
            low_latency: false,
        }
    }

    /// Creates a new [`Mpd`] wrapping an existing [`BasePlaylist`] and [`Profile`].
    pub fn with_base(base: BasePlaylist, profile: Profile) -> Self {
        Self {
            base,
            program_info: None,
            profile,
            low_latency: false,
        }
    }

    /// Returns the MPD's [`Profile`] (`MPD::getProfile()`).
    pub const fn get_profile(&self) -> Profile {
        self.profile
    }

    /// Returns `true` if the MPD represents a live presentation (`MPD::isLive()`).
    ///
    /// Matches upstream `MPD.cpp`:
    /// - When `type` is empty, checks whether `profile == Profile(Profile::Name::ISOLive)`.
    /// - Otherwise returns `type != "static"`.
    pub fn is_live(&self) -> bool {
        let playlist_type = self.base.playlist_type();
        if playlist_type.is_empty() {
            self.profile == Profile::new(ProfileName::IsoLive)
        } else {
            playlist_type != "static"
        }
    }

    /// Returns whether low-latency mode is enabled (`MPD::isLowLatency()`).
    pub const fn is_low_latency(&self) -> bool {
        self.low_latency
    }

    /// Sets low-latency mode (`MPD::setLowLatency(bool)`).
    pub fn set_low_latency(&mut self, low_latency: bool) {
        self.low_latency = low_latency;
    }

    /// Formats the diagnostic summary mirroring `MPD::debug()`.
    pub fn debug(&self) -> String {
        format!(
            "MPD profile={} mediaPresentationDuration={} minBufferTime={} BaseUrl={} ({})",
            self.get_profile(),
            sec_from_vlc_tick(self.base.duration),
            self.base.get_min_buffering(),
            self.base.get_url_segment(),
            self.base.debug_summary()
        )
    }
}

impl Playlist for Mpd {
    fn is_live(&self) -> bool {
        Mpd::is_live(self)
    }

    fn is_low_latency(&self) -> bool {
        Mpd::is_low_latency(self)
    }

    fn debug_summary(&self) -> String {
        Mpd::debug(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_urn_roundtrip_and_unknown() {
        let iso_live = Profile::from_urn("urn:mpeg:dash:profile:isoff-live:2011");
        assert_eq!(iso_live.name(), ProfileName::IsoLive);
        assert_eq!(iso_live.as_urn(), "urn:mpeg:dash:profile:isoff-live:2011");

        let on_demand_alias =
            Profile::from_urn("urn:mpeg:mpegB:profile:dash:isoff-basic-on-demand:cm");
        assert_eq!(on_demand_alias.name(), ProfileName::IsoOnDemand);
        assert_eq!(
            on_demand_alias.as_urn(),
            "urn:mpeg:dash:profile:isoff-on-demand:2011"
        );

        let unknown = Profile::from_urn("urn:example:unknown");
        assert_eq!(unknown.name(), ProfileName::Unknown);
        assert_eq!(unknown.as_urn(), "");
    }

    #[test]
    fn mpd_is_live_follows_type_then_profile() {
        let mut live_by_profile = MPD::new(Profile::new(ProfileName::IsoLive));
        assert!(live_by_profile.is_live());

        // Explicit "static" overrides an ISO Live profile.
        live_by_profile.base.set_type("static");
        assert!(!live_by_profile.is_live());

        // Non-live profile with empty type is static; "dynamic" makes it live.
        let mut vod = MPD::new(Profile::new(ProfileName::IsoOnDemand));
        assert!(!vod.is_live());
        vod.base.set_type("dynamic");
        assert!(vod.is_live());
    }

    #[test]
    fn mpd_low_latency_and_program_info_state() {
        let mut mpd = Mpd::new(Profile::new(ProfileName::IsoMain));
        assert!(!mpd.is_low_latency());
        assert!(mpd.program_info.is_none());

        mpd.set_low_latency(true);
        assert!(mpd.is_low_latency());

        let mut info = ProgramInformation::new();
        info.set_title("Test Stream");
        info.set_source("MediaStrike");
        info.set_copyright("LGPL-2.1-or-later");
        info.set_more_information_url("https://example.invalid/info");
        mpd.program_info = Some(info);

        let attached = mpd.program_info.as_ref().expect("program_info must exist");
        assert_eq!(attached.title(), "Test Stream");
        assert_eq!(attached.source(), "MediaStrike");
        assert_eq!(attached.copyright(), "LGPL-2.1-or-later");
        assert_eq!(attached.more_information_url(), "https://example.invalid/info");
    }

    #[test]
    fn mpd_debug_formats_profile_duration_and_url() {
        let mut mpd = Mpd::new(Profile::new(ProfileName::Full));
        mpd.base.duration = vlc_tick_from_sec(120);
        mpd.base.set_min_buffering(vlc_tick_from_ms(2500));
        mpd.base.add_base_url("https://cdn.example.invalid/dash/");

        let summary = Playlist::debug_summary(&mpd);
        assert!(summary.contains("urn:mpeg:dash:profile:full:2011"));
        assert!(summary.contains("mediaPresentationDuration=120"));
        assert!(summary.contains("minBufferTime=2500000"));
        assert!(summary.contains("https://cdn.example.invalid/dash/"));
    }
}
