//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/mpd/MPD.cpp`
//! (and associated `MPD.h` / `Profile` / `ProgramInformation` / `BasePlaylist` contracts).
//!
//! Upstream provenance:
//! - Source: `modules/demux/dash/mpd/MPD.cpp` (~87 LOC)
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

use crate::prelude::*;

/// MPEG-DASH MPD profile identifiers (`dash::mpd::Profile::Name`).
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

const PROFILE_URN_MAP: &[(ProfileName, &str)] = &[
    (ProfileName::Full, "urn:mpeg:dash:profile:full:2011"),
    (
        ProfileName::IsoOnDemand,
        "urn:mpeg:dash:profile:isoff-on-demand:2011",
    ),
    (
        ProfileName::IsoOnDemand,
        "urn:mpeg:mpegB:profile:dash:isoff-basic-on-demand:cm",
    ),
    (
        ProfileName::IsoOnDemand,
        "urn:mpeg:dash:profile:isoff-ondemand:2011",
    ),
    (ProfileName::IsoMain, "urn:mpeg:dash:profile:isoff-main:2011"),
    (ProfileName::IsoLive, "urn:mpeg:dash:profile:isoff-live:2011"),
    (
        ProfileName::Mpeg2TsMain,
        "urn:mpeg:dash:profile:mp2t-main:2011",
    ),
    (
        ProfileName::Mpeg2TsSimple,
        "urn:mpeg:dash:profile:mp2t-simple:2011",
    ),
];

/// MPEG-DASH profile wrapper (`dash::mpd::Profile`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Profile {
    kind: ProfileName,
}

impl Profile {
    /// Creates a `Profile` from a typed `ProfileName`.
    pub const fn new(kind: ProfileName) -> Self {
        Self { kind }
    }

    /// Parses a `Profile` from a DASH profile URN string.
    pub fn from_urn(urn: &str) -> Self {
        let trimmed = urn.trim();
        for &(name, candidate) in PROFILE_URN_MAP {
            if trimmed == candidate {
                return Self { kind: name };
            }
        }
        Self {
            kind: ProfileName::Unknown,
        }
    }

    /// Returns the underlying `ProfileName`.
    pub const fn name(self) -> ProfileName {
        self.kind
    }

    /// Returns the canonical URN string for this profile, or `""` when `Unknown`.
    pub fn as_urn(self) -> &'static str {
        if self.kind == ProfileName::Unknown {
            return "";
        }
        for &(name, urn) in PROFILE_URN_MAP {
            if name == self.kind {
                return urn;
            }
        }
        ""
    }
}

impl From<ProfileName> for Profile {
    fn from(value: ProfileName) -> Self {
        Self::new(value)
    }
}

impl From<&str> for Profile {
    fn from(value: &str) -> Self {
        Self::from_urn(value)
    }
}

impl fmt::Display for Profile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_urn())
    }
}

/// Optional `<ProgramInformation>` metadata block in an MPD (`dash::mpd::ProgramInformation`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ProgramInformation {
    more_information_url: String,
    title: String,
    source: String,
    copyright: String,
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

/// Base adaptive playlist state inherited by `MPD` (`adaptive::playlist::BasePlaylist`).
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
    pub base_urls: Vec<String>,
    pub playlist_url: String,
    pub playlist_type: String,
    pub min_buffer_time: VlcTick,
    pub max_buffer_time: VlcTick,
    pub needs_updates: bool,
}

impl Default for BasePlaylist {
    fn default() -> Self {
        Self {
            duration: 0,
            playback_start: 0,
            availability_end_time: 0,
            availability_start_time: 0,
            min_update_period: vlc_tick_from_sec(2),
            max_segment_duration: 0,
            time_shift_buffer_depth: 0,
            suggested_presentation_delay: 0,
            presentation_start_offset: 0,
            base_urls: Vec::new(),
            playlist_url: String::new(),
            playlist_type: String::new(),
            min_buffer_time: 0,
            max_buffer_time: 0,
            needs_updates: true,
        }
    }
}

impl BasePlaylist {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_type(&mut self, playlist_type: impl Into<String>) {
        self.playlist_type = playlist_type.into();
    }

    pub fn playlist_type(&self) -> &str {
        &self.playlist_type
    }

    pub fn set_min_buffering(&mut self, min: VlcTick) {
        self.min_buffer_time = min;
    }

    pub fn set_max_buffering(&mut self, max: VlcTick) {
        self.max_buffer_time = max;
    }

    pub const fn min_buffering(&self) -> VlcTick {
        self.min_buffer_time
    }

    pub const fn max_buffering(&self) -> VlcTick {
        self.max_buffer_time
    }

    pub fn add_base_url(&mut self, url: impl Into<String>) {
        self.base_urls.push(url.into());
    }

    pub fn set_playlist_url(&mut self, url: impl Into<String>) {
        self.playlist_url = url.into();
    }

    pub const fn needs_updates(&self) -> bool {
        self.needs_updates
    }

    /// Resolves the canonical URL segment mirroring `BasePlaylist::getUrlSegment()`.
    pub fn url_segment(&self) -> String {
        let base = self.base_urls.first().map(String::as_str).unwrap_or("");
        if !has_url_scheme(base) && !self.playlist_url.is_empty() {
            prepend_url(&self.playlist_url, base)
        } else {
            base.to_string()
        }
    }
}

/// Checks whether a URL string begins with an explicit `<scheme>://` prefix.
fn has_url_scheme(url: &str) -> bool {
    if let Some(idx) = url.find("://") {
        let scheme = &url[..idx];
        !scheme.is_empty()
            && scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
    } else {
        false
    }
}

/// Prepends `base_playlist_url` ahead of a relative `segment` URL.
fn prepend_url(base_playlist_url: &str, segment: &str) -> String {
    if segment.is_empty() {
        return base_playlist_url.to_string();
    }
    let clean_base = base_playlist_url
        .split(['?', '#'])
        .next()
        .unwrap_or(base_playlist_url);

    if segment.starts_with('/') {
        if let Some(scheme_end) = clean_base.find("://") {
            let after_scheme = &clean_base[scheme_end + 3..];
            if let Some(path_start) = after_scheme.find('/') {
                let origin = &clean_base[..scheme_end + 3 + path_start];
                return format!("{origin}{segment}");
            }
            return format!("{clean_base}{segment}");
        }
        return segment.to_string();
    }

    if let Some(last_slash) = clean_base.rfind('/') {
        let scheme_pos = clean_base.find("://");
        let after_scheme_slash = scheme_pos.map(|p| p + 2).unwrap_or(0);
        if last_slash > after_scheme_slash {
            return format!("{}{}", &clean_base[..=last_slash], segment);
        }
        return format!("{clean_base}/{segment}");
    }

    segment.to_string()
}

/// MPEG-DASH Media Presentation Description (`dash::mpd::MPD`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mpd {
    pub playlist: BasePlaylist,
    pub program_info: Option<ProgramInformation>,
    profile: Profile,
    low_latency: bool,
}

impl Mpd {
    /// Constructs a new `Mpd` with the given `Profile`, `program_info = None`,
    /// and `low_latency = false`, matching `MPD::MPD(vlc_object_t *, Profile)`.
    pub fn new(profile: Profile) -> Self {
        Self {
            playlist: BasePlaylist::new(),
            program_info: None,
            profile,
            low_latency: false,
        }
    }

    /// Returns whether the presentation is live (`MPD::isLive()`).
    ///
    /// When `playlist.playlist_type` is empty, checks whether `profile == ProfileName::IsoLive`;
    /// otherwise returns `playlist.playlist_type != "static"`.
    pub fn is_live(&self) -> bool {
        if self.playlist.playlist_type.is_empty() {
            self.profile == Profile::new(ProfileName::IsoLive)
        } else {
            self.playlist.playlist_type != "static"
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

    /// Returns the MPD profile (`MPD::getProfile()`).
    pub const fn get_profile(&self) -> Profile {
        self.profile
    }

    /// Formats the diagnostic lines produced by `MPD::debug()`.
    pub fn debug_messages(&self) -> Vec<String> {
        vec![
            format!(
                "MPD profile={} mediaPresentationDuration={} minBufferTime={}",
                self.get_profile(),
                sec_from_vlc_tick(self.playlist.duration),
                self.playlist.min_buffer_time
            ),
            format!("BaseUrl={}", self.playlist.url_segment()),
        ]
    }

    /// Returns the combined diagnostic summary string for `MPD::debug()`.
    pub fn debug(&self) -> String {
        self.debug_messages().join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mpd_constructor_defaults_and_low_latency_toggle() {
        let mut mpd = Mpd::new(Profile::new(ProfileName::IsoOnDemand));
        assert!(mpd.program_info.is_none());
        assert!(!mpd.is_low_latency());
        assert_eq!(mpd.get_profile().name(), ProfileName::IsoOnDemand);
        assert_eq!(mpd.playlist.min_update_period, vlc_tick_from_sec(2));

        mpd.set_low_latency(true);
        assert!(mpd.is_low_latency());
        mpd.set_low_latency(false);
        assert!(!mpd.is_low_latency());
    }

    #[test]
    fn mpd_is_live_matches_upstream_rules() {
        let live_profile_mpd = Mpd::new(Profile::new(ProfileName::IsoLive));
        assert!(live_profile_mpd.is_live());

        let on_demand_mpd = Mpd::new(Profile::new(ProfileName::IsoOnDemand));
        assert!(!on_demand_mpd.is_live());

        let mut explicit_static = Mpd::new(Profile::new(ProfileName::IsoLive));
        explicit_static.playlist.set_type("static");
        assert!(!explicit_static.is_live());

        let mut explicit_dynamic = Mpd::new(Profile::new(ProfileName::IsoMain));
        explicit_dynamic.playlist.set_type("dynamic");
        assert!(explicit_dynamic.is_live());
    }

    #[test]
    fn profile_urn_parsing_and_formatting() {
        let p_live = Profile::from_urn("urn:mpeg:dash:profile:isoff-live:2011");
        assert_eq!(p_live.name(), ProfileName::IsoLive);
        assert_eq!(
            p_live.to_string(),
            "urn:mpeg:dash:profile:isoff-live:2011"
        );

        let p_ondemand_alias =
            Profile::from_urn("urn:mpeg:mpegB:profile:dash:isoff-basic-on-demand:cm");
        assert_eq!(p_ondemand_alias.name(), ProfileName::IsoOnDemand);
        assert_eq!(
            p_ondemand_alias.as_urn(),
            "urn:mpeg:dash:profile:isoff-on-demand:2011"
        );

        let p_unknown = Profile::from_urn("urn:example:custom");
        assert_eq!(p_unknown.name(), ProfileName::Unknown);
        assert_eq!(p_unknown.as_urn(), "");
    }

    #[test]
    fn mpd_debug_formats_metrics_and_resolved_base_url() {
        let mut mpd = Mpd::new(Profile::new(ProfileName::IsoMain));
        mpd.playlist.duration = vlc_tick_from_sec(120);
        mpd.playlist.set_min_buffering(vlc_tick_from_sec(4));
        mpd.playlist
            .set_playlist_url("https://cdn.example.com/dash/manifest.mpd");
        mpd.playlist.add_base_url("media/");

        let msgs = mpd.debug_messages();
        assert_eq!(msgs.len(), 2);
        assert_eq!(
            msgs[0],
            format!(
                "MPD profile=urn:mpeg:dash:profile:isoff-main:2011 mediaPresentationDuration=120 minBufferTime={}",
                vlc_tick_from_sec(4)
            )
        );
        assert_eq!(msgs[1], "BaseUrl=https://cdn.example.com/dash/media/");
    }
}
