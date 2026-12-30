//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryWindowPersistentPreferences.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryWindowPersistentPreferences.m`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License as published by the Free Software Foundation;
//!   either version 2 of the License, or (at your option) any later version (GPL-2.0-or-later).

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

use crate::prelude::*;

/// Preference key namespace prefix (`VLCLibraryWindowPreferencePrefix`).
pub const VLC_LIBRARY_WINDOW_PREFERENCE_PREFIX: &str = "VLCLibraryWindow";

/// Preference key for the Home library view mode (`VLCLibraryHomeLibraryViewModePreferenceKey`).
pub const VLC_LIBRARY_HOME_LIBRARY_VIEW_MODE_PREFERENCE_KEY: &str = "HomeLibraryViewMode";
/// Preference key for the Favorites library view mode (`VLCLibraryFavoritesLibraryViewModePreferenceKey`).
pub const VLC_LIBRARY_FAVORITES_LIBRARY_VIEW_MODE_PREFERENCE_KEY: &str =
    "FavoritesLibraryViewMode";
/// Preference key for the History library view mode (`VLCLibraryHistoryLibraryViewModePreferenceKey`).
pub const VLC_LIBRARY_HISTORY_LIBRARY_VIEW_MODE_PREFERENCE_KEY: &str = "HistoryLibraryViewMode";
/// Preference key for the Video library view mode (`VLCLibraryVideoLibraryViewModePreferenceKey`).
pub const VLC_LIBRARY_VIDEO_LIBRARY_VIEW_MODE_PREFERENCE_KEY: &str = "VideoLibraryViewMode";
/// Preference key for the Shows library view mode (`VLCLibraryShowsLibraryViewModePreferenceKey`).
pub const VLC_LIBRARY_SHOWS_LIBRARY_VIEW_MODE_PREFERENCE_KEY: &str = "ShowsLibraryViewMode";
/// Preference key for the Movies library view mode (`VLCLibraryMoviesLibraryViewModePreferenceKey`).
pub const VLC_LIBRARY_MOVIES_LIBRARY_VIEW_MODE_PREFERENCE_KEY: &str = "MoviesLibraryViewMode";
/// Preference key for the Album library view mode (`VLCLibraryAlbumLibraryViewModePreferenceKey`).
pub const VLC_LIBRARY_ALBUM_LIBRARY_VIEW_MODE_PREFERENCE_KEY: &str = "AlbumLibraryViewMode";
/// Preference key for the Genre library view mode (`VLCLibraryGenreLibraryViewModePreferenceKey`).
pub const VLC_LIBRARY_GENRE_LIBRARY_VIEW_MODE_PREFERENCE_KEY: &str = "GenreLibraryViewMode";
/// Preference key for the Songs library view mode (`VLCLibrarySongsLibraryViewModePreferenceKey`).
pub const VLC_LIBRARY_SONGS_LIBRARY_VIEW_MODE_PREFERENCE_KEY: &str = "SongsLibraryViewMode";
/// Preference key for the Artist library view mode (`VLCLibraryArtistLibraryViewModePreferenceKey`).
pub const VLC_LIBRARY_ARTIST_LIBRARY_VIEW_MODE_PREFERENCE_KEY: &str = "ArtistLibraryViewMode";
/// Preference key for the Playlist library view mode (`VLCLibraryPlaylistLibraryViewModePreferenceKey`).
pub const VLC_LIBRARY_PLAYLIST_LIBRARY_VIEW_MODE_PREFERENCE_KEY: &str =
    "PlaylistLibraryViewMode";
/// Preference key for the Music-only playlist library view mode
/// (`VLCLibraryMusicOnlyPlaylistLibraryViewModePreferenceKey`).
pub const VLC_LIBRARY_MUSIC_ONLY_PLAYLIST_LIBRARY_VIEW_MODE_PREFERENCE_KEY: &str =
    "MusicOnlyPlaylistLibraryViewMode";
/// Preference key for the Video-only playlist library view mode
/// (`VLCLibraryVideoOnlyPlaylistLibraryViewModePreferenceKey`).
pub const VLC_LIBRARY_VIDEO_ONLY_PLAYLIST_LIBRARY_VIEW_MODE_PREFERENCE_KEY: &str =
    "VideoOnlyPlaylistLibraryViewMode";
/// Preference key for the Browse library view mode (`VLCLibraryBrowseLibraryViewModePreferenceKey`).
pub const VLC_LIBRARY_BROWSE_LIBRARY_VIEW_MODE_PREFERENCE_KEY: &str = "BrowseLibraryViewMode";
/// Preference key for the Stream library view mode (`VLCLibraryStreamLibraryViewModePreferenceKey`).
pub const VLC_LIBRARY_STREAM_LIBRARY_VIEW_MODE_PREFERENCE_KEY: &str = "StreamLibraryViewMode";
/// Preference key for the Search library view mode (`VLCLibrarySearchLibraryViewModePreferenceKey`).
pub const VLC_LIBRARY_SEARCH_LIBRARY_VIEW_MODE_PREFERENCE_KEY: &str = "SearchLibraryViewMode";

/// Lower sentinel matching `VLCLibrarySmallestSentinelViewModeSegment = -1`.
pub const VLC_LIBRARY_SMALLEST_SENTINEL_VIEW_MODE_SEGMENT: i64 = -1;
/// Raw segment value matching `VLCLibraryGridViewModeSegment = 0`.
pub const VLC_LIBRARY_GRID_VIEW_MODE_SEGMENT: i64 = 0;
/// Raw segment value matching `VLCLibraryListViewModeSegment = 1`.
pub const VLC_LIBRARY_LIST_VIEW_MODE_SEGMENT: i64 = 1;
/// Upper sentinel matching `VLCLibraryLargestSentinelViewModeSegment = 2`.
pub const VLC_LIBRARY_LARGEST_SENTINEL_VIEW_MODE_SEGMENT: i64 = 2;

/// Library presentation mode (`VLCLibraryViewModeSegment`).
#[repr(i64)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryViewModeSegment {
    /// Grid collection view (`VLCLibraryGridViewModeSegment`).
    #[default]
    Grid = VLC_LIBRARY_GRID_VIEW_MODE_SEGMENT,
    /// Table/list view (`VLCLibraryListViewModeSegment`).
    List = VLC_LIBRARY_LIST_VIEW_MODE_SEGMENT,
}

impl VlcLibraryViewModeSegment {
    /// Returns the raw integer representation matching `NSInteger`.
    pub const fn to_raw(self) -> i64 {
        self as i64
    }

    /// Returns `true` if `raw` lies strictly between the smallest and largest sentinels.
    pub const fn is_valid_raw(raw: i64) -> bool {
        raw > VLC_LIBRARY_SMALLEST_SENTINEL_VIEW_MODE_SEGMENT
            && raw < VLC_LIBRARY_LARGEST_SENTINEL_VIEW_MODE_SEGMENT
    }

    /// Converts a raw integer to a valid segment, returning `None` if out of bounds.
    pub const fn from_raw(raw: i64) -> Option<Self> {
        if !Self::is_valid_raw(raw) {
            return None;
        }
        match raw {
            VLC_LIBRARY_GRID_VIEW_MODE_SEGMENT => Some(Self::Grid),
            VLC_LIBRARY_LIST_VIEW_MODE_SEGMENT => Some(Self::List),
            _ => None,
        }
    }

    /// Converts a raw integer to a valid segment, falling back to [`Self::Grid`]
    /// when outside `(SMALLEST_SENTINEL, LARGEST_SENTINEL)`, matching
    /// `-[VLCLibraryWindowPersistentPreferences libraryViewModePreferenceWithKey:]`.
    pub const fn from_raw_or_default(raw: i64) -> Self {
        match Self::from_raw(raw) {
            Some(seg) => seg,
            None => Self::Grid,
        }
    }
}

impl TryFrom<i64> for VlcLibraryViewModeSegment {
    type Error = VlcError;

    fn try_from(value: i64) -> VlcResult<Self> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "library view mode {value} out of valid range ({}..{})",
                VLC_LIBRARY_SMALLEST_SENTINEL_VIEW_MODE_SEGMENT + 1,
                VLC_LIBRARY_LARGEST_SENTINEL_VIEW_MODE_SEGMENT
            ))
        })
    }
}

impl From<VlcLibraryViewModeSegment> for i64 {
    fn from(seg: VlcLibraryViewModeSegment) -> Self {
        seg.to_raw()
    }
}

/// Enumerates every library section with a persistent view mode preference.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLibraryPreferenceSection {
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

impl VlcLibraryPreferenceSection {
    /// All 16 sections in declaration order matching `VLCLibraryWindowPersistentPreferences.m`.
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

    /// Returns the partial preference key for this section.
    pub const fn preference_key(self) -> &'static str {
        match self {
            Self::Home => VLC_LIBRARY_HOME_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            Self::Favorites => VLC_LIBRARY_FAVORITES_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            Self::History => VLC_LIBRARY_HISTORY_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            Self::Video => VLC_LIBRARY_VIDEO_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            Self::Shows => VLC_LIBRARY_SHOWS_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            Self::Movies => VLC_LIBRARY_MOVIES_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            Self::Album => VLC_LIBRARY_ALBUM_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            Self::Genre => VLC_LIBRARY_GENRE_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            Self::Songs => VLC_LIBRARY_SONGS_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            Self::Artist => VLC_LIBRARY_ARTIST_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            Self::Playlist => VLC_LIBRARY_PLAYLIST_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            Self::MusicOnlyPlaylist => {
                VLC_LIBRARY_MUSIC_ONLY_PLAYLIST_LIBRARY_VIEW_MODE_PREFERENCE_KEY
            }
            Self::VideoOnlyPlaylist => {
                VLC_LIBRARY_VIDEO_ONLY_PLAYLIST_LIBRARY_VIEW_MODE_PREFERENCE_KEY
            }
            Self::Browse => VLC_LIBRARY_BROWSE_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            Self::Stream => VLC_LIBRARY_STREAM_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            Self::Search => VLC_LIBRARY_SEARCH_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
        }
    }
}

/// Persistent preferences store for `VLCLibraryWindow` view modes
/// (`VLCLibraryWindowPersistentPreferences`).
///
/// Mirrors `NSUserDefaults.standardUserDefaults` storage using an in-process
/// key-value map keyed by `VLCLibraryWindow.<PartialKey>`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcLibraryWindowPersistentPreferences {
    defaults: BTreeMap<String, i64>,
}

static SHARED_INSTANCE: OnceLock<Mutex<VlcLibraryWindowPersistentPreferences>> = OnceLock::new();

impl VlcLibraryWindowPersistentPreferences {
    /// Creates an isolated preferences instance with empty user defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the process-wide shared preferences singleton
    /// (`+[VLCLibraryWindowPersistentPreferences sharedInstance]`).
    pub fn shared_instance() -> &'static Mutex<Self> {
        SHARED_INSTANCE.get_or_init(|| Mutex::new(Self::new()))
    }

    /// Builds the fully-qualified user-defaults key (`fullLibraryWindowKey:`).
    pub fn full_library_window_key(partial_key: &str) -> String {
        format!("{VLC_LIBRARY_WINDOW_PREFERENCE_PREFIX}.{partial_key}")
    }

    /// Reads the integer stored for `full_library_window_key(key)` (or `0` when absent,
    /// matching `-[NSUserDefaults integerForKey:]`) and clamps out-of-range sentinel
    /// values back to [`VlcLibraryViewModeSegment::Grid`] (`libraryViewModePreferenceWithKey:`).
    pub fn library_view_mode_preference_with_key(&self, key: &str) -> VlcLibraryViewModeSegment {
        let full_key = Self::full_library_window_key(key);
        let raw_value = self
            .defaults
            .get(&full_key)
            .copied()
            .unwrap_or(VLC_LIBRARY_GRID_VIEW_MODE_SEGMENT);
        VlcLibraryViewModeSegment::from_raw_or_default(raw_value)
    }

    /// Stores `view_mode` under `full_library_window_key(key)`
    /// (`setLibraryWindowViewModePreferenceWithKey:value:`).
    pub fn set_library_window_view_mode_preference_with_key(
        &mut self,
        key: &str,
        view_mode: VlcLibraryViewModeSegment,
    ) {
        let full_key = Self::full_library_window_key(key);
        self.defaults.insert(full_key, view_mode.to_raw());
    }

    /// Validates a raw integer against the sentinel bounds (matching the
    /// `NSParameterAssert` precondition in `setLibraryWindowViewModePreferenceWithKey:value:`)
    /// before storing it.
    pub fn try_set_library_window_view_mode_preference_raw(
        &mut self,
        key: &str,
        raw_view_mode: i64,
    ) -> VlcResult<()> {
        let segment = VlcLibraryViewModeSegment::try_from(raw_view_mode)?;
        self.set_library_window_view_mode_preference_with_key(key, segment);
        Ok(())
    }

    /// Directly inserts a raw integer under the full key for testing or migrating
    /// legacy/corrupt defaults values.
    pub fn insert_raw_default_for_key(&mut self, key: &str, raw_value: i64) {
        let full_key = Self::full_library_window_key(key);
        self.defaults.insert(full_key, raw_value);
    }

    /// Returns a read-only view of the underlying `NSUserDefaults`-equivalent map.
    pub fn raw_defaults(&self) -> &BTreeMap<String, i64> {
        &self.defaults
    }

    /// Returns the view mode for the given [`VlcLibraryPreferenceSection`].
    pub fn view_mode(&self, section: VlcLibraryPreferenceSection) -> VlcLibraryViewModeSegment {
        self.library_view_mode_preference_with_key(section.preference_key())
    }

    /// Sets the view mode for the given [`VlcLibraryPreferenceSection`].
    pub fn set_view_mode(
        &mut self,
        section: VlcLibraryPreferenceSection,
        view_mode: VlcLibraryViewModeSegment,
    ) {
        self.set_library_window_view_mode_preference_with_key(section.preference_key(), view_mode);
    }

    pub fn home_library_view_mode(&self) -> VlcLibraryViewModeSegment {
        self.library_view_mode_preference_with_key(
            VLC_LIBRARY_HOME_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
        )
    }

    pub fn set_home_library_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment) {
        self.set_library_window_view_mode_preference_with_key(
            VLC_LIBRARY_HOME_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            view_mode,
        );
    }

    pub fn favorites_library_view_mode(&self) -> VlcLibraryViewModeSegment {
        self.library_view_mode_preference_with_key(
            VLC_LIBRARY_FAVORITES_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
        )
    }

    pub fn set_favorites_library_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment) {
        self.set_library_window_view_mode_preference_with_key(
            VLC_LIBRARY_FAVORITES_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            view_mode,
        );
    }

    pub fn history_library_view_mode(&self) -> VlcLibraryViewModeSegment {
        self.library_view_mode_preference_with_key(
            VLC_LIBRARY_HISTORY_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
        )
    }

    pub fn set_history_library_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment) {
        self.set_library_window_view_mode_preference_with_key(
            VLC_LIBRARY_HISTORY_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            view_mode,
        );
    }

    pub fn video_library_view_mode(&self) -> VlcLibraryViewModeSegment {
        self.library_view_mode_preference_with_key(
            VLC_LIBRARY_VIDEO_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
        )
    }

    pub fn set_video_library_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment) {
        self.set_library_window_view_mode_preference_with_key(
            VLC_LIBRARY_VIDEO_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            view_mode,
        );
    }

    pub fn shows_library_view_mode(&self) -> VlcLibraryViewModeSegment {
        self.library_view_mode_preference_with_key(
            VLC_LIBRARY_SHOWS_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
        )
    }

    pub fn set_shows_library_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment) {
        self.set_library_window_view_mode_preference_with_key(
            VLC_LIBRARY_SHOWS_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            view_mode,
        );
    }

    pub fn movies_library_view_mode(&self) -> VlcLibraryViewModeSegment {
        self.library_view_mode_preference_with_key(
            VLC_LIBRARY_MOVIES_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
        )
    }

    pub fn set_movies_library_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment) {
        self.set_library_window_view_mode_preference_with_key(
            VLC_LIBRARY_MOVIES_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            view_mode,
        );
    }

    pub fn album_library_view_mode(&self) -> VlcLibraryViewModeSegment {
        self.library_view_mode_preference_with_key(
            VLC_LIBRARY_ALBUM_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
        )
    }

    pub fn set_album_library_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment) {
        self.set_library_window_view_mode_preference_with_key(
            VLC_LIBRARY_ALBUM_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            view_mode,
        );
    }

    pub fn genre_library_view_mode(&self) -> VlcLibraryViewModeSegment {
        self.library_view_mode_preference_with_key(
            VLC_LIBRARY_GENRE_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
        )
    }

    pub fn set_genre_library_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment) {
        self.set_library_window_view_mode_preference_with_key(
            VLC_LIBRARY_GENRE_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            view_mode,
        );
    }

    pub fn songs_library_view_mode(&self) -> VlcLibraryViewModeSegment {
        self.library_view_mode_preference_with_key(
            VLC_LIBRARY_SONGS_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
        )
    }

    pub fn set_songs_library_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment) {
        self.set_library_window_view_mode_preference_with_key(
            VLC_LIBRARY_SONGS_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            view_mode,
        );
    }

    pub fn artist_library_view_mode(&self) -> VlcLibraryViewModeSegment {
        self.library_view_mode_preference_with_key(
            VLC_LIBRARY_ARTIST_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
        )
    }

    pub fn set_artist_library_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment) {
        self.set_library_window_view_mode_preference_with_key(
            VLC_LIBRARY_ARTIST_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            view_mode,
        );
    }

    pub fn playlist_library_view_mode(&self) -> VlcLibraryViewModeSegment {
        self.library_view_mode_preference_with_key(
            VLC_LIBRARY_PLAYLIST_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
        )
    }

    pub fn set_playlist_library_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment) {
        self.set_library_window_view_mode_preference_with_key(
            VLC_LIBRARY_PLAYLIST_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            view_mode,
        );
    }

    pub fn music_only_playlist_library_view_mode(&self) -> VlcLibraryViewModeSegment {
        self.library_view_mode_preference_with_key(
            VLC_LIBRARY_MUSIC_ONLY_PLAYLIST_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
        )
    }

    pub fn set_music_only_playlist_library_view_mode(
        &mut self,
        view_mode: VlcLibraryViewModeSegment,
    ) {
        self.set_library_window_view_mode_preference_with_key(
            VLC_LIBRARY_MUSIC_ONLY_PLAYLIST_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            view_mode,
        );
    }

    pub fn video_only_playlist_library_view_mode(&self) -> VlcLibraryViewModeSegment {
        self.library_view_mode_preference_with_key(
            VLC_LIBRARY_VIDEO_ONLY_PLAYLIST_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
        )
    }

    pub fn set_video_only_playlist_library_view_mode(
        &mut self,
        view_mode: VlcLibraryViewModeSegment,
    ) {
        self.set_library_window_view_mode_preference_with_key(
            VLC_LIBRARY_VIDEO_ONLY_PLAYLIST_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            view_mode,
        );
    }

    pub fn browse_library_view_mode(&self) -> VlcLibraryViewModeSegment {
        self.library_view_mode_preference_with_key(
            VLC_LIBRARY_BROWSE_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
        )
    }

    pub fn set_browse_library_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment) {
        self.set_library_window_view_mode_preference_with_key(
            VLC_LIBRARY_BROWSE_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            view_mode,
        );
    }

    pub fn stream_library_view_mode(&self) -> VlcLibraryViewModeSegment {
        self.library_view_mode_preference_with_key(
            VLC_LIBRARY_STREAM_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
        )
    }

    pub fn set_stream_library_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment) {
        self.set_library_window_view_mode_preference_with_key(
            VLC_LIBRARY_STREAM_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            view_mode,
        );
    }

    pub fn search_library_view_mode(&self) -> VlcLibraryViewModeSegment {
        self.library_view_mode_preference_with_key(
            VLC_LIBRARY_SEARCH_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
        )
    }

    pub fn set_search_library_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment) {
        self.set_library_window_view_mode_preference_with_key(
            VLC_LIBRARY_SEARCH_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
            view_mode,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_key_formatting_and_default_values() {
        assert_eq!(
            VlcLibraryWindowPersistentPreferences::full_library_window_key(
                VLC_LIBRARY_HOME_LIBRARY_VIEW_MODE_PREFERENCE_KEY
            ),
            "VLCLibraryWindow.HomeLibraryViewMode"
        );

        let prefs = VlcLibraryWindowPersistentPreferences::new();
        for section in VlcLibraryPreferenceSection::ALL {
            assert_eq!(prefs.view_mode(section), VlcLibraryViewModeSegment::Grid);
        }
    }

    #[test]
    fn round_trip_all_sixteen_preference_accessors() {
        let mut prefs = VlcLibraryWindowPersistentPreferences::new();

        prefs.set_home_library_view_mode(VlcLibraryViewModeSegment::List);
        prefs.set_favorites_library_view_mode(VlcLibraryViewModeSegment::List);
        prefs.set_history_library_view_mode(VlcLibraryViewModeSegment::List);
        prefs.set_video_library_view_mode(VlcLibraryViewModeSegment::List);
        prefs.set_shows_library_view_mode(VlcLibraryViewModeSegment::List);
        prefs.set_movies_library_view_mode(VlcLibraryViewModeSegment::List);
        prefs.set_album_library_view_mode(VlcLibraryViewModeSegment::List);
        prefs.set_genre_library_view_mode(VlcLibraryViewModeSegment::List);
        prefs.set_songs_library_view_mode(VlcLibraryViewModeSegment::List);
        prefs.set_artist_library_view_mode(VlcLibraryViewModeSegment::List);
        prefs.set_playlist_library_view_mode(VlcLibraryViewModeSegment::List);
        prefs.set_music_only_playlist_library_view_mode(VlcLibraryViewModeSegment::List);
        prefs.set_video_only_playlist_library_view_mode(VlcLibraryViewModeSegment::List);
        prefs.set_browse_library_view_mode(VlcLibraryViewModeSegment::List);
        prefs.set_stream_library_view_mode(VlcLibraryViewModeSegment::List);
        prefs.set_search_library_view_mode(VlcLibraryViewModeSegment::List);

        assert_eq!(prefs.home_library_view_mode(), VlcLibraryViewModeSegment::List);
        assert_eq!(prefs.favorites_library_view_mode(), VlcLibraryViewModeSegment::List);
        assert_eq!(prefs.history_library_view_mode(), VlcLibraryViewModeSegment::List);
        assert_eq!(prefs.video_library_view_mode(), VlcLibraryViewModeSegment::List);
        assert_eq!(prefs.shows_library_view_mode(), VlcLibraryViewModeSegment::List);
        assert_eq!(prefs.movies_library_view_mode(), VlcLibraryViewModeSegment::List);
        assert_eq!(prefs.album_library_view_mode(), VlcLibraryViewModeSegment::List);
        assert_eq!(prefs.genre_library_view_mode(), VlcLibraryViewModeSegment::List);
        assert_eq!(prefs.songs_library_view_mode(), VlcLibraryViewModeSegment::List);
        assert_eq!(prefs.artist_library_view_mode(), VlcLibraryViewModeSegment::List);
        assert_eq!(prefs.playlist_library_view_mode(), VlcLibraryViewModeSegment::List);
        assert_eq!(
            prefs.music_only_playlist_library_view_mode(),
            VlcLibraryViewModeSegment::List
        );
        assert_eq!(
            prefs.video_only_playlist_library_view_mode(),
            VlcLibraryViewModeSegment::List
        );
        assert_eq!(prefs.browse_library_view_mode(), VlcLibraryViewModeSegment::List);
        assert_eq!(prefs.stream_library_view_mode(), VlcLibraryViewModeSegment::List);
        assert_eq!(prefs.search_library_view_mode(), VlcLibraryViewModeSegment::List);
        assert_eq!(prefs.raw_defaults().len(), 16);
    }

    #[test]
    fn sentinel_bounds_validation_and_fallback() {
        let mut prefs = VlcLibraryWindowPersistentPreferences::new();

        for invalid in [
            VLC_LIBRARY_SMALLEST_SENTINEL_VIEW_MODE_SEGMENT,
            -99,
            VLC_LIBRARY_LARGEST_SENTINEL_VIEW_MODE_SEGMENT,
            42,
        ] {
            assert!(matches!(
                prefs.try_set_library_window_view_mode_preference_raw(
                    VLC_LIBRARY_VIDEO_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
                    invalid,
                ),
                Err(VlcError::InvalidArg(_))
            ));

            prefs.insert_raw_default_for_key(
                VLC_LIBRARY_VIDEO_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
                invalid,
            );
            assert_eq!(
                prefs.video_library_view_mode(),
                VlcLibraryViewModeSegment::Grid
            );
        }

        assert!(prefs
            .try_set_library_window_view_mode_preference_raw(
                VLC_LIBRARY_VIDEO_LIBRARY_VIEW_MODE_PREFERENCE_KEY,
                VLC_LIBRARY_LIST_VIEW_MODE_SEGMENT,
            )
            .is_ok());
        assert_eq!(
            prefs.video_library_view_mode(),
            VlcLibraryViewModeSegment::List
        );
    }

    #[test]
    fn shared_instance_persists_updates() {
        let shared = VlcLibraryWindowPersistentPreferences::shared_instance();
        {
            let mut guard = shared.lock().expect("shared preferences mutex");
            guard.set_album_library_view_mode(VlcLibraryViewModeSegment::List);
        }
        let guard = shared.lock().expect("shared preferences mutex");
        assert_eq!(
            guard.album_library_view_mode(),
            VlcLibraryViewModeSegment::List
        );
    }
}
