//! Pure-Rust port of `videolan/vlc` `modules/misc/webservices/musicbrainz.h`.
//!
//! Copyright (C) 2019 VideoLabs, VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use crate::prelude::*;

/// Default MusicBrainz webservice hostname (`MUSICBRAINZ_DEFAULT_SERVER`).
pub const MUSICBRAINZ_DEFAULT_SERVER: &str = "musicbrainz.org";

/// Default Cover Art Archive hostname (`COVERARTARCHIVE_DEFAULT_SERVER`).
pub const COVERARTARCHIVE_DEFAULT_SERVER: &str = "coverartarchive.org";

/// Single track entry within a MusicBrainz release (`musicbrainz_track_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MusicbrainzTrack {
    /// 1-based track position (`i_index`).
    pub index: u32,
    /// Track title (`psz_title`).
    pub title: Option<String>,
    /// Primary track artist credit (`psz_artist`).
    pub artist: Option<String>,
}

impl MusicbrainzTrack {
    /// Creates a new track record.
    pub fn new(index: u32, title: Option<String>, artist: Option<String>) -> Self {
        Self {
            index,
            title,
            artist,
        }
    }
}

/// C-style type alias for [`MusicbrainzTrack`].
pub type musicbrainz_track_t = MusicbrainzTrack;

/// MusicBrainz release metadata and track list (`musicbrainz_release_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MusicbrainzRelease {
    /// Release MBID (`psz_id`).
    pub id: Option<String>,
    /// Release-group MBID (`psz_group_id`).
    pub group_id: Option<String>,
    /// Release title (`psz_title`).
    pub title: Option<String>,
    /// Combined release artist credits (`psz_artist`).
    pub artist: Option<String>,
    /// Release date (`psz_date`), following MusicBrainz MMD-2.0
    /// `def_incomplete-date`: `[0-9]{4}(-[0-9]{2})?(-[0-9]{2})?`.
    pub date: Option<String>,
    /// Front cover art URL (`psz_coverart_url`).
    pub coverart_url: Option<String>,
    /// Ordered tracks on the selected medium (`i_tracks` / `p_tracks`).
    pub tracks: Vec<MusicbrainzTrack>,
}

impl MusicbrainzRelease {
    /// Number of tracks in this release (`i_tracks`).
    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    /// Returns `true` if `date` is `Some` and satisfies the MMD-2.0
    /// `def_incomplete-date` format (`YYYY`, `YYYY-MM`, or `YYYY-MM-DD`).
    pub fn has_valid_incomplete_date(&self) -> bool {
        self.date
            .as_deref()
            .is_some_and(is_valid_incomplete_date)
    }

    /// Converts available release fields into a [`VlcMeta`] map.
    pub fn to_meta(&self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        if let Some(title) = &self.title {
            meta.set("album", title.clone());
        }
        if let Some(artist) = &self.artist {
            meta.set("artist", artist.clone());
        }
        if let Some(date) = &self.date {
            meta.set("date", date.clone());
        }
        if let Some(cover) = &self.coverart_url {
            meta.set("artwork_url", cover.clone());
        }
        if let Some(id) = &self.id {
            meta.set("musicbrainz_albumid", id.clone());
        }
        if let Some(group_id) = &self.group_id {
            meta.set("musicbrainz_releasegroupid", group_id.clone());
        }
        meta
    }
}

/// C-style type alias for [`MusicbrainzRelease`].
pub type musicbrainz_release_t = MusicbrainzRelease;

/// Collection of MusicBrainz releases matching a lookup (`musicbrainz_recording_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MusicbrainzRecording {
    /// Matched releases (`i_release` / `p_releases`).
    pub releases: Vec<MusicbrainzRelease>,
}

impl MusicbrainzRecording {
    /// Creates an empty recording result.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of releases (`i_release`).
    pub fn release_count(&self) -> usize {
        self.releases.len()
    }

    /// Returns `true` when no releases were found.
    pub fn is_empty(&self) -> bool {
        self.releases.is_empty()
    }
}

/// C-style type alias for [`MusicbrainzRecording`].
pub type musicbrainz_recording_t = MusicbrainzRecording;

/// Configuration for MusicBrainz and Cover Art Archive queries (`musicbrainz_config_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MusicbrainzConfig {
    /// MusicBrainz API server hostname (`psz_mb_server`). Uses [`MUSICBRAINZ_DEFAULT_SERVER`] when `None`.
    pub mb_server: Option<String>,
    /// Cover Art Archive hostname (`psz_coverart_server`). Uses [`COVERARTARCHIVE_DEFAULT_SERVER`] when `None`.
    pub coverart_server: Option<String>,
}

impl MusicbrainzConfig {
    /// Creates a configuration explicitly populated with the default servers.
    pub fn with_defaults() -> Self {
        Self {
            mb_server: Some(MUSICBRAINZ_DEFAULT_SERVER.to_owned()),
            coverart_server: Some(COVERARTARCHIVE_DEFAULT_SERVER.to_owned()),
        }
    }

    /// Returns the configured MusicBrainz server or [`MUSICBRAINZ_DEFAULT_SERVER`].
    pub fn effective_mb_server(&self) -> &str {
        self.mb_server
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(MUSICBRAINZ_DEFAULT_SERVER)
    }

    /// Returns the configured Cover Art Archive server or [`COVERARTARCHIVE_DEFAULT_SERVER`].
    pub fn effective_coverart_server(&self) -> &str {
        self.coverart_server
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(COVERARTARCHIVE_DEFAULT_SERVER)
    }
}

/// C-style type alias for [`MusicbrainzConfig`].
pub type musicbrainz_config_t = MusicbrainzConfig;

/// Cover Art Archive lookup result (`coverartarchive_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CoverArtArchive {
    /// Resolved artwork URL (`psz_url`).
    pub url: Option<String>,
}

impl CoverArtArchive {
    /// Creates a new cover art archive result.
    pub fn new(url: Option<String>) -> Self {
        Self { url }
    }
}

/// C-style type alias for [`CoverArtArchive`].
pub type coverartarchive_t = CoverArtArchive;

/// Lookup backend contract corresponding to the query functions declared in `musicbrainz.h`.
pub trait MusicbrainzLookup {
    /// Queries MusicBrainz for releases matching an audio CD Table of Contents (`toc`).
    fn lookup_recording_by_toc(
        &mut self,
        cfg: &MusicbrainzConfig,
        toc: &str,
    ) -> VlcResult<MusicbrainzRecording>;

    /// Queries MusicBrainz for releases matching a MusicBrainz `disc_id`.
    fn lookup_recording_by_discid(
        &mut self,
        cfg: &MusicbrainzConfig,
        disc_id: &str,
    ) -> VlcResult<MusicbrainzRecording>;

    /// Queries Cover Art Archive for a release-group MBID (`group_id`).
    fn lookup_releasegroup_coverart(
        &mut self,
        cfg: &MusicbrainzConfig,
        group_id: &str,
    ) -> VlcResult<CoverArtArchive>;
}

/// Validates the MusicBrainz MMD-2.0 `def_incomplete-date` pattern:
/// `[0-9]{4}(-[0-9]{2})?(-[0-9]{2})?`.
pub fn is_valid_incomplete_date(date: &str) -> bool {
    let b = date.as_bytes();
    let has_year = b.len() >= 4 && b[0..4].iter().all(u8::is_ascii_digit);
    match b.len() {
        4 => has_year,
        7 => has_year && b[4] == b'-' && b[5..7].iter().all(u8::is_ascii_digit),
        10 => {
            has_year
                && b[4] == b'-'
                && b[5..7].iter().all(u8::is_ascii_digit)
                && b[7] == b'-'
                && b[8..10].iter().all(u8::is_ascii_digit)
        }
        _ => false,
    }
}

/// Builds the MusicBrainz WS/2 discid JSON lookup URL for `disc_id` and optional query `tail`.
pub fn musicbrainz_build_discid_json_url(
    server: Option<&str>,
    disc_id: &str,
    tail: Option<&str>,
) -> VlcResult<String> {
    if disc_id.is_empty() {
        return Err(VlcError::InvalidArg("disc_id must not be empty".to_owned()));
    }
    let host = server
        .filter(|s| !s.is_empty())
        .unwrap_or(MUSICBRAINZ_DEFAULT_SERVER);
    let mut url = format!(
        "https://{host}/ws/2/discid/{disc_id}?fmt=json&inc=artist-credits+recordings+release-groups&cdstubs=no"
    );
    if let Some(extra) = tail.filter(|s| !s.is_empty()) {
        url.push('&');
        url.push_str(extra);
    }
    Ok(url)
}

/// Builds the Cover Art Archive release-group API URL for `group_id`.
pub fn coverartarchive_build_releasegroup_url(
    server: Option<&str>,
    group_id: &str,
) -> VlcResult<String> {
    if group_id.is_empty() {
        return Err(VlcError::InvalidArg("group_id must not be empty".to_owned()));
    }
    let host = server
        .filter(|s| !s.is_empty())
        .unwrap_or(COVERARTARCHIVE_DEFAULT_SERVER);
    Ok(format!("https://{host}/release-group/{group_id}"))
}

/// Releases a [`MusicbrainzRecording`] (`musicbrainz_recording_release`).
pub fn musicbrainz_recording_release(recording: MusicbrainzRecording) {
    drop(recording);
}

/// Looks up a MusicBrainz recording by CD TOC (`musicbrainz_lookup_recording_by_toc`).
pub fn musicbrainz_lookup_recording_by_toc<L: MusicbrainzLookup + ?Sized>(
    lookup: &mut L,
    cfg: &MusicbrainzConfig,
    toc: &str,
) -> VlcResult<MusicbrainzRecording> {
    if toc.is_empty() {
        return Err(VlcError::InvalidArg("toc must not be empty".to_owned()));
    }
    lookup.lookup_recording_by_toc(cfg, toc)
}

/// Looks up a MusicBrainz recording by DiscID (`musicbrainz_lookup_recording_by_discid`).
pub fn musicbrainz_lookup_recording_by_discid<L: MusicbrainzLookup + ?Sized>(
    lookup: &mut L,
    cfg: &MusicbrainzConfig,
    disc_id: &str,
) -> VlcResult<MusicbrainzRecording> {
    if disc_id.is_empty() {
        return Err(VlcError::InvalidArg("disc_id must not be empty".to_owned()));
    }
    lookup.lookup_recording_by_discid(cfg, disc_id)
}

/// Releases a [`CoverArtArchive`] (`musicbrainz_release_covert_art`).
pub fn musicbrainz_release_covert_art(cover_art: CoverArtArchive) {
    drop(cover_art);
}

/// Looks up Cover Art Archive metadata for a release group (`coverartarchive_lookup_releasegroup`).
pub fn coverartarchive_lookup_releasegroup<L: MusicbrainzLookup + ?Sized>(
    lookup: &mut L,
    cfg: &MusicbrainzConfig,
    id: &str,
) -> VlcResult<CoverArtArchive> {
    if id.is_empty() {
        return Err(VlcError::InvalidArg("releasegroup id must not be empty".to_owned()));
    }
    lookup.lookup_releasegroup_coverart(cfg, id)
}

/// Constructs the front cover art URL for a Cover Art Archive release group
/// (`coverartarchive_make_releasegroup_arturl`).
pub fn coverartarchive_make_releasegroup_arturl(
    server: Option<&str>,
    group_id: &str,
) -> VlcResult<String> {
    if group_id.is_empty() {
        return Err(VlcError::InvalidArg("group_id must not be empty".to_owned()));
    }
    let host = server
        .filter(|s| !s.is_empty())
        .unwrap_or(COVERARTARCHIVE_DEFAULT_SERVER);
    Ok(format!("https://{host}/release-group/{group_id}/front"))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockLookup {
        last_query: Option<String>,
    }

    impl MusicbrainzLookup for MockLookup {
        fn lookup_recording_by_toc(
            &mut self,
            cfg: &MusicbrainzConfig,
            toc: &str,
        ) -> VlcResult<MusicbrainzRecording> {
            let url = musicbrainz_build_discid_json_url(
                Some(cfg.effective_mb_server()),
                "-",
                Some(toc),
            )?;
            self.last_query = Some(url);
            Ok(MusicbrainzRecording {
                releases: vec![MusicbrainzRelease {
                    id: Some("rel-1".to_owned()),
                    group_id: Some("rg-1".to_owned()),
                    title: Some("Sample Album".to_owned()),
                    artist: Some("Sample Artist".to_owned()),
                    date: Some("2019-05-17".to_owned()),
                    coverart_url: Some(coverartarchive_make_releasegroup_arturl(
                        Some(cfg.effective_coverart_server()),
                        "rg-1",
                    )?),
                    tracks: vec![MusicbrainzTrack::new(
                        1,
                        Some("Track One".to_owned()),
                        Some("Sample Artist".to_owned()),
                    )],
                }],
            })
        }

        fn lookup_recording_by_discid(
            &mut self,
            cfg: &MusicbrainzConfig,
            disc_id: &str,
        ) -> VlcResult<MusicbrainzRecording> {
            let url = musicbrainz_build_discid_json_url(
                Some(cfg.effective_mb_server()),
                disc_id,
                None,
            )?;
            self.last_query = Some(url);
            Ok(MusicbrainzRecording::new())
        }

        fn lookup_releasegroup_coverart(
            &mut self,
            cfg: &MusicbrainzConfig,
            group_id: &str,
        ) -> VlcResult<CoverArtArchive> {
            let url = coverartarchive_build_releasegroup_url(
                Some(cfg.effective_coverart_server()),
                group_id,
            )?;
            self.last_query = Some(url.clone());
            Ok(CoverArtArchive::new(Some(url)))
        }
    }

    #[test]
    fn default_servers_and_config() {
        assert_eq!(MUSICBRAINZ_DEFAULT_SERVER, "musicbrainz.org");
        assert_eq!(COVERARTARCHIVE_DEFAULT_SERVER, "coverartarchive.org");

        let empty_cfg = MusicbrainzConfig::default();
        assert_eq!(empty_cfg.effective_mb_server(), "musicbrainz.org");
        assert_eq!(empty_cfg.effective_coverart_server(), "coverartarchive.org");

        let defaults_cfg = MusicbrainzConfig::with_defaults();
        assert_eq!(defaults_cfg.mb_server.as_deref(), Some("musicbrainz.org"));
        assert_eq!(
            defaults_cfg.coverart_server.as_deref(),
            Some("coverartarchive.org")
        );

        let custom_cfg = MusicbrainzConfig {
            mb_server: Some("mb.example.org".to_owned()),
            coverart_server: Some(String::new()),
        };
        assert_eq!(custom_cfg.effective_mb_server(), "mb.example.org");
        assert_eq!(custom_cfg.effective_coverart_server(), "coverartarchive.org");
    }

    #[test]
    fn releasegroup_url_and_arturl_construction() {
        let default_art = coverartarchive_make_releasegroup_arturl(None, "abc-123").unwrap();
        assert_eq!(
            default_art,
            "https://coverartarchive.org/release-group/abc-123/front"
        );

        let custom_art =
            coverartarchive_make_releasegroup_arturl(Some("caa.local"), "abc-123").unwrap();
        assert_eq!(
            custom_art,
            "https://caa.local/release-group/abc-123/front"
        );

        assert!(matches!(
            coverartarchive_make_releasegroup_arturl(None, ""),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            coverartarchive_build_releasegroup_url(None, ""),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn incomplete_date_validation() {
        assert!(is_valid_incomplete_date("2019"));
        assert!(is_valid_incomplete_date("2019-05"));
        assert!(is_valid_incomplete_date("2019-05-17"));

        assert!(!is_valid_incomplete_date(""));
        assert!(!is_valid_incomplete_date("201"));
        assert!(!is_valid_incomplete_date("2019-5"));
        assert!(!is_valid_incomplete_date("2019-05-1"));
        assert!(!is_valid_incomplete_date("2019/05/17"));
        assert!(!is_valid_incomplete_date("abcd-01-01"));
    }

    #[test]
    fn lookup_dispatch_validation_and_release() {
        let mut mock = MockLookup { last_query: None };
        let cfg = MusicbrainzConfig::default();

        assert!(matches!(
            musicbrainz_lookup_recording_by_toc(&mut mock, &cfg, ""),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            musicbrainz_lookup_recording_by_discid(&mut mock, &cfg, ""),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            coverartarchive_lookup_releasegroup(&mut mock, &cfg, ""),
            Err(VlcError::InvalidArg(_))
        ));

        let rec = musicbrainz_lookup_recording_by_toc(&mut mock, &cfg, "toc=1+2+150").unwrap();
        assert_eq!(rec.release_count(), 1);
        assert!(!rec.is_empty());
        assert!(rec.releases[0].has_valid_incomplete_date());
        assert_eq!(rec.releases[0].track_count(), 1);
        assert_eq!(
            mock.last_query.as_deref(),
            Some("https://musicbrainz.org/ws/2/discid/-?fmt=json&inc=artist-credits+recordings+release-groups&cdstubs=no&toc=1+2+150")
        );

        let meta = rec.releases[0].to_meta();
        assert_eq!(meta.get("album"), Some("Sample Album"));
        assert_eq!(meta.get("musicbrainz_releasegroupid"), Some("rg-1"));
        musicbrainz_recording_release(rec);

        let disc_rec =
            musicbrainz_lookup_recording_by_discid(&mut mock, &cfg, "Ieldkpt72").unwrap();
        assert!(disc_rec.is_empty());
        assert_eq!(
            mock.last_query.as_deref(),
            Some("https://musicbrainz.org/ws/2/discid/Ieldkpt72?fmt=json&inc=artist-credits+recordings+release-groups&cdstubs=no")
        );
        musicbrainz_recording_release(disc_rec);

        let art = coverartarchive_lookup_releasegroup(&mut mock, &cfg, "rg-1").unwrap();
        assert_eq!(
            art.url.as_deref(),
            Some("https://coverartarchive.org/release-group/rg-1")
        );
        musicbrainz_release_covert_art(art);
    }
}
