//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCLibraryWindowPersistentPreferences.h`
//!
//! Upstream provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - Licensed under GNU General Public License v2.0 or later (GPL-2.0-or-later);
//!   compatible with crate-level LGPL-2.1-or-later / GPL-2.0-or-later provenance.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::prelude::*;

/// Preference key prefix used by `VLCLibraryWindowPersistentPreferences`.
pub const VLC_LIBRARY_WINDOW_PREFERENCE_PREFIX: &str = "VLCLibraryWindow";

/// View mode segment values imported from `VLCLibraryWindow.h` (`VLCLibraryViewModeSegment`).
#[repr(isize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum VLCLibraryViewModeSegment {
    /// Lower sentinel bound (`VLCLibrarySmallestSentinelViewModeSegment = -1`).
    SmallestSentinel = -1,
    /// Grid collection view mode (`VLCLibraryGridViewModeSegment = 0`).
    #[default]
    Grid = 0,
    /// List/table view mode (`VLCLibraryListViewModeSegment = 1`).
    List = 1,
    /// Upper sentinel bound (`VLCLibraryLargestSentinelViewModeSegment = 2`).
    LargestSentinel = 2,
}

impl VLCLibraryViewModeSegment {
    /// Returns `true` when the segment represents a usable view mode strictly
    /// between [`Self::SmallestSentinel`] and [`Self::LargestSentinel`].
    pub const fn is_valid(self) -> bool {
        let raw = self as isize;
        raw > (Self::SmallestSentinel as isize) && raw < (Self::LargestSentinel as isize)
    }

    /// Converts a raw `isize` integer into a [`VLCLibraryViewModeSegment`] if it
    /// matches one of the declared C enum variants.
    pub const fn from_raw(raw: isize) -> Option<Self> {
        match raw {
            -1 => Some(Self::SmallestSentinel),
            0 => Some(Self::Grid),
            1 => Some(Self::List),
            2 => Some(Self::LargestSentinel),
            _ => None,
        }
    }

    /// Resolves a raw persisted integer into a valid view mode, falling back to
    /// [`Self::Grid`] if the value is out of bounds or a sentinel.
    pub const fn from_raw_or_default(raw: isize) -> Self {
        match Self::from_raw(raw) {
            Some(mode) if mode.is_valid() => mode,
            _ => Self::Grid,
        }
    }
}

impl TryFrom<isize> for VLCLibraryViewModeSegment {
    type Error = VlcError;

    fn try_from(value: isize) -> VlcResult<Self> {
        match Self::from_raw(value) {
            Some(mode) if mode.is_valid() => Ok(mode),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid library view mode segment: {value}"
            ))),
        }
    }
}

/// Identifies each library section whose view mode is persisted by
/// [`VLCLibraryWindowPersistentPreferences`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VLCLibraryViewModeKey {
    Home,
    Favorites,
    History,
    Video,
    Shows,
    Movies,
    Album,
    Genre,
    Songs,
    Artist,
    Playlist,
    MusicOnlyPlaylist,
    VideoOnlyPlaylist,
    Browse,
    Stream,
    Search,
}

impl VLCLibraryViewModeKey {
    /// All 16 persisted library view mode preference keys in header declaration order.
    pub const ALL: [Self; 16] = [
        Self::Home,
        Self::Favorites,
        Self::History,
        Self::Video,
        Self::Shows,
        Self::Movies,
        Self::Album,
        Self::Genre,
        Self::Songs,
        Self::Artist,
        Self::Playlist,
        Self::MusicOnlyPlaylist,
        Self::VideoOnlyPlaylist,
        Self::Browse,
        Self::Stream,
        Self::Search,
    ];

    /// Returns the partial preference key suffix matching upstream constants.
    pub const fn partial_key(self) -> &'static str {
        match self {
            Self::Home => "HomeLibraryViewMode",
            Self::Favorites => "FavoritesLibraryViewMode",
            Self::History => "HistoryLibraryViewMode",
            Self::Video => "VideoLibraryViewMode",
            Self::Shows => "ShowsLibraryViewMode",
            Self::Movies => "MoviesLibraryViewMode",
            Self::Album => "AlbumLibraryViewMode",
            Self::Genre => "GenreLibraryViewMode",
            Self::Songs => "SongsLibraryViewMode",
            Self::Artist => "ArtistLibraryViewMode",
            Self::Playlist => "PlaylistLibraryViewMode",
            Self::MusicOnlyPlaylist => "MusicOnlyPlaylistLibraryViewMode",
            Self::VideoOnlyPlaylist => "VideoOnlyPlaylistLibraryViewMode",
            Self::Browse => "BrowseLibraryViewMode",
            Self::Stream => "StreamLibraryViewMode",
            Self::Search => "SearchLibraryViewMode",
        }
    }

    /// Returns the full namespaced preference key (`"VLCLibraryWindow.<PartialKey>"`).
    pub fn full_key(self) -> String {
        format!(
            "{VLC_LIBRARY_WINDOW_PREFERENCE_PREFIX}.{}",
            self.partial_key()
        )
    }
}

/// Pure-Rust representation of `@interface VLCLibraryWindowPersistentPreferences`.
///
/// Stores per-section [`VLCLibraryViewModeSegment`] preferences keyed by
/// `"VLCLibraryWindow.<SectionKey>"`, defaulting invalid or unset entries to
/// [`VLCLibraryViewModeSegment::Grid`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VLCLibraryWindowPersistentPreferences {
    store: HashMap<String, isize>,
}

impl VLCLibraryWindowPersistentPreferences {
    /// Creates an empty preferences store (all sections default to [`VLCLibraryViewModeSegment::Grid`]).
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the process-wide shared singleton instance (`+sharedInstance`).
    pub fn shared_instance() -> &'static Mutex<Self> {
        static SHARED: OnceLock<Mutex<VLCLibraryWindowPersistentPreferences>> = OnceLock::new();
        SHARED.get_or_init(|| Mutex::new(Self::new()))
    }

    /// Builds the full preference key for a partial key string.
    pub fn full_library_window_key(partial_key: &str) -> String {
        format!("{VLC_LIBRARY_WINDOW_PREFERENCE_PREFIX}.{partial_key}")
    }

    /// Reads the persisted [`VLCLibraryViewModeSegment`] for `key`, falling back
    /// to [`VLCLibraryViewModeSegment::Grid`] when absent or invalid.
    pub fn view_mode(&self, key: VLCLibraryViewModeKey) -> VLCLibraryViewModeSegment {
        let full_key = key.full_key();
        match self.store.get(&full_key).copied() {
            Some(raw) => VLCLibraryViewModeSegment::from_raw_or_default(raw),
            None => VLCLibraryViewModeSegment::Grid,
        }
    }

    /// Persists a validated [`VLCLibraryViewModeSegment`] for `key`.
    ///
    /// Rejects sentinel values (`SmallestSentinel`, `LargestSentinel`) with
    /// [`VlcError::InvalidArg`], matching the upstream `NSParameterAssert` invariant.
    pub fn set_view_mode(
        &mut self,
        key: VLCLibraryViewModeKey,
        view_mode: VLCLibraryViewModeSegment,
    ) -> VlcResult<()> {
        if !view_mode.is_valid() {
            return Err(VlcError::InvalidArg(format!(
                "view mode {view_mode:?} is outside valid sentinel bounds"
            )));
        }
        self.store.insert(key.full_key(), view_mode as isize);
        Ok(())
    }

    /// Inserts a raw integer directly into the backing store (for testing/deserialization).
    pub fn set_raw_preference(&mut self, key: VLCLibraryViewModeKey, raw_value: isize) {
        self.store.insert(key.full_key(), raw_value);
    }

    /// Returns a read-only view of the underlying key-value preference map.
    pub fn entries(&self) -> &HashMap<String, isize> {
        &self.store
    }

    pub fn home_library_view_mode(&self) -> VLCLibraryViewModeSegment {
        self.view_mode(VLCLibraryViewModeKey::Home)
    }

    pub fn set_home_library_view_mode(
        &mut self,
        mode: VLCLibraryViewModeSegment,
    ) -> VlcResult<()> {
        self.set_view_mode(VLCLibraryViewModeKey::Home, mode)
    }

    pub fn favorites_library_view_mode(&self) -> VLCLibraryViewModeSegment {
        self.view_mode(VLCLibraryViewModeKey::Favorites)
    }

    pub fn set_favorites_library_view_mode(
        &mut self,
        mode: VLCLibraryViewModeSegment,
    ) -> VlcResult<()> {
        self.set_view_mode(VLCLibraryViewModeKey::Favorites, mode)
    }

    pub fn history_library_view_mode(&self) -> VLCLibraryViewModeSegment {
        self.view_mode(VLCLibraryViewModeKey::History)
    }

    pub fn set_history_library_view_mode(
        &mut self,
        mode: VLCLibraryViewModeSegment,
    ) -> VlcResult<()> {
        self.set_view_mode(VLCLibraryViewModeKey::History, mode)
    }

    pub fn video_library_view_mode(&self) -> VLCLibraryViewModeSegment {
        self.view_mode(VLCLibraryViewModeKey::Video)
    }

    pub fn set_video_library_view_mode(
        &mut self,
        mode: VLCLibraryViewModeSegment,
    ) -> VlcResult<()> {
        self.set_view_mode(VLCLibraryViewModeKey::Video, mode)
    }

    pub fn shows_library_view_mode(&self) -> VLCLibraryViewModeSegment {
        self.view_mode(VLCLibraryViewModeKey::Shows)
    }

    pub fn set_shows_library_view_mode(
        &mut self,
        mode: VLCLibraryViewModeSegment,
    ) -> VlcResult<()> {
        self.set_view_mode(VLCLibraryViewModeKey::Shows, mode)
    }

    pub fn movies_library_view_mode(&self) -> VLCLibraryViewModeSegment {
        self.view_mode(VLCLibraryViewModeKey::Movies)
    }

    pub fn set_movies_library_view_mode(
        &mut self,
        mode: VLCLibraryViewModeSegment,
    ) -> VlcResult<()> {
        self.set_view_mode(VLCLibraryViewModeKey::Movies, mode)
    }

    pub fn album_library_view_mode(&self) -> VLCLibraryViewModeSegment {
        self.view_mode(VLCLibraryViewModeKey::Album)
    }

    pub fn set_album_library_view_mode(
        &mut self,
        mode: VLCLibraryViewModeSegment,
    ) -> VlcResult<()> {
        self.set_view_mode(VLCLibraryViewModeKey::Album, mode)
    }

    pub fn genre_library_view_mode(&self) -> VLCLibraryViewModeSegment {
        self.view_mode(VLCLibraryViewModeKey::Genre)
    }

    pub fn set_genre_library_view_mode(
        &mut self,
        mode: VLCLibraryViewModeSegment,
    ) -> VlcResult<()> {
        self.set_view_mode(VLCLibraryViewModeKey::Genre, mode)
    }

    pub fn songs_library_view_mode(&self) -> VLCLibraryViewModeSegment {
        self.view_mode(VLCLibraryViewModeKey::Songs)
    }

    pub fn set_songs_library_view_mode(
        &mut self,
        mode: VLCLibraryViewModeSegment,
    ) -> VlcResult<()> {
        self.set_view_mode(VLCLibraryViewModeKey::Songs, mode)
    }

    pub fn artist_library_view_mode(&self) -> VLCLibraryViewModeSegment {
        self.view_mode(VLCLibraryViewModeKey::Artist)
    }

    pub fn set_artist_library_view_mode(
        &mut self,
        mode: VLCLibraryViewModeSegment,
    ) -> VlcResult<()> {
        self.set_view_mode(VLCLibraryViewModeKey::Artist, mode)
    }

    pub fn playlist_library_view_mode(&self) -> VLCLibraryViewModeSegment {
        self.view_mode(VLCLibraryViewModeKey::Playlist)
    }

    pub fn set_playlist_library_view_mode(
        &mut self,
        mode: VLCLibraryViewModeSegment,
    ) -> VlcResult<()> {
        self.set_view_mode(VLCLibraryViewModeKey::Playlist, mode)
    }

    pub fn music_only_playlist_library_view_mode(&self) -> VLCLibraryViewModeSegment {
        self.view_mode(VLCLibraryViewModeKey::MusicOnlyPlaylist)
    }

    pub fn set_music_only_playlist_library_view_mode(
        &mut self,
        mode: VLCLibraryViewModeSegment,
    ) -> VlcResult<()> {
        self.set_view_mode(VLCLibraryViewModeKey::MusicOnlyPlaylist, mode)
    }

    pub fn video_only_playlist_library_view_mode(&self) -> VLCLibraryViewModeSegment {
        self.view_mode(VLCLibraryViewModeKey::VideoOnlyPlaylist)
    }

    pub fn set_video_only_playlist_library_view_mode(
        &mut self,
        mode: VLCLibraryViewModeSegment,
    ) -> VlcResult<()> {
        self.set_view_mode(VLCLibraryViewModeKey::VideoOnlyPlaylist, mode)
    }

    pub fn browse_library_view_mode(&self) -> VLCLibraryViewModeSegment {
        self.view_mode(VLCLibraryViewModeKey::Browse)
    }

    pub fn set_browse_library_view_mode(
        &mut self,
        mode: VLCLibraryViewModeSegment,
    ) -> VlcResult<()> {
        self.set_view_mode(VLCLibraryViewModeKey::Browse, mode)
    }

    pub fn stream_library_view_mode(&self) -> VLCLibraryViewModeSegment {
        self.view_mode(VLCLibraryViewModeKey::Stream)
    }

    pub fn set_stream_library_view_mode(
        &mut self,
        mode: VLCLibraryViewModeSegment,
    ) -> VlcResult<()> {
        self.set_view_mode(VLCLibraryViewModeKey::Stream, mode)
    }

    pub fn search_library_view_mode(&self) -> VLCLibraryViewModeSegment {
        self.view_mode(VLCLibraryViewModeKey::Search)
    }

    pub fn set_search_library_view_mode(
        &mut self,
        mode: VLCLibraryViewModeSegment,
    ) -> VlcResult<()> {
        self.set_view_mode(VLCLibraryViewModeKey::Search, mode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_mode_segment_sentinel_and_conversion_bounds() {
        assert!(!VLCLibraryViewModeSegment::SmallestSentinel.is_valid());
        assert!(VLCLibraryViewModeSegment::Grid.is_valid());
        assert!(VLCLibraryViewModeSegment::List.is_valid());
        assert!(!VLCLibraryViewModeSegment::LargestSentinel.is_valid());

        assert_eq!(VLCLibraryViewModeSegment::try_from(0), Ok(VLCLibraryViewModeSegment::Grid));
        assert_eq!(VLCLibraryViewModeSegment::try_from(1), Ok(VLCLibraryViewModeSegment::List));
        assert!(VLCLibraryViewModeSegment::try_from(-1).is_err());
        assert!(VLCLibraryViewModeSegment::try_from(2).is_err());
        assert!(VLCLibraryViewModeSegment::try_from(99).is_err());

        assert_eq!(
            VLCLibraryViewModeSegment::from_raw_or_default(-1),
            VLCLibraryViewModeSegment::Grid
        );
        assert_eq!(
            VLCLibraryViewModeSegment::from_raw_or_default(2),
            VLCLibraryViewModeSegment::Grid
        );
    }

    #[test]
    fn all_16_preference_properties_default_and_round_trip() {
        let mut prefs = VLCLibraryWindowPersistentPreferences::new();

        for key in VLCLibraryViewModeKey::ALL {
            assert_eq!(prefs.view_mode(key), VLCLibraryViewModeSegment::Grid);
        }

        prefs.set_home_library_view_mode(VLCLibraryViewModeSegment::List).unwrap();
        prefs.set_favorites_library_view_mode(VLCLibraryViewModeSegment::List).unwrap();
        prefs.set_history_library_view_mode(VLCLibraryViewModeSegment::List).unwrap();
        prefs.set_video_library_view_mode(VLCLibraryViewModeSegment::List).unwrap();
        prefs.set_shows_library_view_mode(VLCLibraryViewModeSegment::List).unwrap();
        prefs.set_movies_library_view_mode(VLCLibraryViewModeSegment::List).unwrap();
        prefs.set_album_library_view_mode(VLCLibraryViewModeSegment::List).unwrap();
        prefs.set_genre_library_view_mode(VLCLibraryViewModeSegment::List).unwrap();
        prefs.set_songs_library_view_mode(VLCLibraryViewModeSegment::List).unwrap();
        prefs.set_artist_library_view_mode(VLCLibraryViewModeSegment::List).unwrap();
        prefs.set_playlist_library_view_mode(VLCLibraryViewModeSegment::List).unwrap();
        prefs
            .set_music_only_playlist_library_view_mode(VLCLibraryViewModeSegment::List)
            .unwrap();
        prefs
            .set_video_only_playlist_library_view_mode(VLCLibraryViewModeSegment::List)
            .unwrap();
        prefs.set_browse_library_view_mode(VLCLibraryViewModeSegment::List).unwrap();
        prefs.set_stream_library_view_mode(VLCLibraryViewModeSegment::List).unwrap();
        prefs.set_search_library_view_mode(VLCLibraryViewModeSegment::List).unwrap();

        assert_eq!(prefs.home_library_view_mode(), VLCLibraryViewModeSegment::List);
        assert_eq!(prefs.favorites_library_view_mode(), VLCLibraryViewModeSegment::List);
        assert_eq!(prefs.history_library_view_mode(), VLCLibraryViewModeSegment::List);
        assert_eq!(prefs.video_library_view_mode(), VLCLibraryViewModeSegment::List);
        assert_eq!(prefs.shows_library_view_mode(), VLCLibraryViewModeSegment::List);
        assert_eq!(prefs.movies_library_view_mode(), VLCLibraryViewModeSegment::List);
        assert_eq!(prefs.album_library_view_mode(), VLCLibraryViewModeSegment::List);
        assert_eq!(prefs.genre_library_view_mode(), VLCLibraryViewModeSegment::List);
        assert_eq!(prefs.songs_library_view_mode(), VLCLibraryViewModeSegment::List);
        assert_eq!(prefs.artist_library_view_mode(), VLCLibraryViewModeSegment::List);
        assert_eq!(prefs.playlist_library_view_mode(), VLCLibraryViewModeSegment::List);
        assert_eq!(
            prefs.music_only_playlist_library_view_mode(),
            VLCLibraryViewModeSegment::List
        );
        assert_eq!(
            prefs.video_only_playlist_library_view_mode(),
            VLCLibraryViewModeSegment::List
        );
        assert_eq!(prefs.browse_library_view_mode(), VLCLibraryViewModeSegment::List);
        assert_eq!(prefs.stream_library_view_mode(), VLCLibraryViewModeSegment::List);
        assert_eq!(prefs.search_library_view_mode(), VLCLibraryViewModeSegment::List);
    }

    #[test]
    fn rejects_sentinel_writes_and_falls_back_on_corrupt_persisted_values() {
        let mut prefs = VLCLibraryWindowPersistentPreferences::new();

        assert!(prefs
            .set_video_library_view_mode(VLCLibraryViewModeSegment::SmallestSentinel)
            .is_err());
        assert!(prefs
            .set_search_library_view_mode(VLCLibraryViewModeSegment::LargestSentinel)
            .is_err());

        prefs.set_raw_preference(VLCLibraryViewModeKey::Album, -1);
        assert_eq!(prefs.album_library_view_mode(), VLCLibraryViewModeSegment::Grid);

        prefs.set_raw_preference(VLCLibraryViewModeKey::Stream, 42);
        assert_eq!(prefs.stream_library_view_mode(), VLCLibraryViewModeSegment::Grid);

        assert_eq!(
            VLCLibraryWindowPersistentPreferences::full_library_window_key("HomeLibraryViewMode"),
            "VLCLibraryWindow.HomeLibraryViewMode"
        );
        assert_eq!(
            VLCLibraryViewModeKey::MusicOnlyPlaylist.full_key(),
            "VLCLibraryWindow.MusicOnlyPlaylistLibraryViewMode"
        );
    }

    #[test]
    fn shared_instance_returns_consistent_singleton() {
        let first = VLCLibraryWindowPersistentPreferences::shared_instance();
        let second = VLCLibraryWindowPersistentPreferences::shared_instance();
        assert!(std::ptr::eq(first, second));
    }
}
