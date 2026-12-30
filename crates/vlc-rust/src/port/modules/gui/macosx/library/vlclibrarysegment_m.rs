//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibrarySegment.m`
//! (and its paired declarations in `VLCLibrarySegment.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibrarySegment.m`
//! - Copyright (C) 2023-2024 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)

use std::fmt;
use std::path::Path;

use crate::prelude::*;

/// Defaults key used to persist bookmarked browse locations (`VLCLibraryBookmarkedLocationsKey`).
pub const VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY: &str = "VLCLibraryBookmarkedLocations";

/// Notification identifier emitted when bookmarked locations change (`VLCLibraryBookmarkedLocationsChanged`).
pub const VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED: &str = "VLCLibraryBookmarkedLocationsChanged";

/// Bitmask controlling visibility of toolbar controls for a library segment
/// (`VLCLibraryWindowToolbarDisplayFlags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcLibraryWindowToolbarDisplayFlags(pub usize);

impl VlcLibraryWindowToolbarDisplayFlags {
    pub const NONE: Self = Self(0);
    pub const NAVIGATION_BUTTONS: Self = Self(1 << 0);
    pub const TOGGLE_VIEW_MODE_SEGMENT_BUTTON: Self = Self(1 << 1);
    pub const SORT_ORDER_BUTTON: Self = Self(1 << 2);
    pub const LIBRARY_SEARCH_BAR: Self = Self(1 << 3);
    pub const CLEAR_HISTORY_BUTTON: Self = Self(1 << 4);
    pub const BACK_BUTTON: Self = Self(1 << 5);

    pub const STANDARD_LIBRARY_VIEW: Self = Self(
        Self::SORT_ORDER_BUTTON.0
            | Self::LIBRARY_SEARCH_BAR.0
            | Self::TOGGLE_VIEW_MODE_SEGMENT_BUTTON.0,
    );

    pub const MEDIA_SOURCE_VIEW: Self = Self(
        Self::NAVIGATION_BUTTONS.0 | Self::TOGGLE_VIEW_MODE_SEGMENT_BUTTON.0,
    );

    pub const fn bits(self) -> usize {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Numeric segment identifiers persisted across window restoration (`VLCLibrarySegmentType`).
///
/// Numeric discriminants 14 and 15 are intentionally skipped because they historically belonged
/// to removed Group segments.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(isize)]
pub enum VlcLibrarySegmentType {
    LowSentinel = -1,
    Home = 0,
    Favorites = 1,
    Header = 2,
    Video = 3,
    ShowsVideoSub = 4,
    MoviesVideoSub = 5,
    Music = 6,
    ArtistsMusicSub = 7,
    AlbumsMusicSub = 8,
    SongsMusicSub = 9,
    GenresMusicSub = 10,
    Playlists = 11,
    PlaylistsMusicOnlyPlaylistsSub = 12,
    PlaylistsVideoOnlyPlaylistsSub = 13,
    Browse = 16,
    BrowseBookmarkedLocationSub = 17,
    Streams = 18,
    History = 19,
    Search = 20,
    HighSentinel = 21,
}

impl VlcLibrarySegmentType {
    /// Converts a raw integer discriminant into a `VlcLibrarySegmentType` if it maps to a defined variant.
    pub const fn from_raw(value: isize) -> Option<Self> {
        match value {
            -1 => Some(Self::LowSentinel),
            0 => Some(Self::Home),
            1 => Some(Self::Favorites),
            2 => Some(Self::Header),
            3 => Some(Self::Video),
            4 => Some(Self::ShowsVideoSub),
            5 => Some(Self::MoviesVideoSub),
            6 => Some(Self::Music),
            7 => Some(Self::ArtistsMusicSub),
            8 => Some(Self::AlbumsMusicSub),
            9 => Some(Self::SongsMusicSub),
            10 => Some(Self::GenresMusicSub),
            11 => Some(Self::Playlists),
            12 => Some(Self::PlaylistsMusicOnlyPlaylistsSub),
            13 => Some(Self::PlaylistsVideoOnlyPlaylistsSub),
            16 => Some(Self::Browse),
            17 => Some(Self::BrowseBookmarkedLocationSub),
            18 => Some(Self::Streams),
            19 => Some(Self::History),
            20 => Some(Self::Search),
            21 => Some(Self::HighSentinel),
            _ => None,
        }
    }

    /// Returns `true` if `value` lies strictly between the low and high sentinels.
    pub const fn is_valid_segment_value(value: isize) -> bool {
        value > (Self::LowSentinel as isize) && value < (Self::HighSentinel as isize)
    }
}

/// View mode segments (`VLCLibraryViewModeSegment`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(isize)]
pub enum VlcLibraryViewModeSegment {
    SmallestSentinel = -1,
    Grid = 0,
    List = 1,
    LargestSentinel = 2,
}

impl Default for VlcLibraryViewModeSegment {
    fn default() -> Self {
        Self::Grid
    }
}

impl VlcLibraryViewModeSegment {
    pub const fn from_raw(value: isize) -> Option<Self> {
        match value {
            -1 => Some(Self::SmallestSentinel),
            0 => Some(Self::Grid),
            1 => Some(Self::List),
            2 => Some(Self::LargestSentinel),
            _ => None,
        }
    }
}

/// Media library media types (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// Media library media subtypes (`vlc_ml_media_subtype_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaSubType {
    #[default]
    Unknown,
    ShowEpisode,
    Movie,
    AlbumTrack,
}

/// Playlist filtering modes (`vlc_ml_playlist_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlPlaylistType {
    #[default]
    All,
    Audio,
    Video,
    AudioOnly,
    VideoOnly,
}

/// View controller class identifier associated with a segment.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLibraryViewControllerKind {
    Home,
    Search,
    Favorites,
    History,
    Video,
    Audio,
    Music,
    Playlist,
    MediaSource,
}

/// Action invoked by `presentLibraryViewUsingController:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLibraryPresentationAction {
    PresentHomeView,
    PresentSearchView,
    PresentFavoritesView,
    PresentHistoryView,
    PresentVideoView,
    PresentShowsView,
    PresentMoviesView,
    PresentAudioView,
    PresentMusicView,
    PresentPlaylistsView(VlcMlPlaylistType),
    PresentBrowseView,
    PresentStreamsView,
}

/// Preference slot in `VLCLibraryWindowPersistentPreferences` used by a segment.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLibraryViewModePreferenceKey {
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

/// Persistent view-mode preferences backing `VLCLibraryWindowPersistentPreferences`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryWindowPersistentPreferences {
    pub home_library_view_mode: VlcLibraryViewModeSegment,
    pub favorites_library_view_mode: VlcLibraryViewModeSegment,
    pub history_library_view_mode: VlcLibraryViewModeSegment,
    pub video_library_view_mode: VlcLibraryViewModeSegment,
    pub shows_library_view_mode: VlcLibraryViewModeSegment,
    pub movies_library_view_mode: VlcLibraryViewModeSegment,
    pub album_library_view_mode: VlcLibraryViewModeSegment,
    pub genre_library_view_mode: VlcLibraryViewModeSegment,
    pub songs_library_view_mode: VlcLibraryViewModeSegment,
    pub artist_library_view_mode: VlcLibraryViewModeSegment,
    pub playlist_library_view_mode: VlcLibraryViewModeSegment,
    pub music_only_playlist_library_view_mode: VlcLibraryViewModeSegment,
    pub video_only_playlist_library_view_mode: VlcLibraryViewModeSegment,
    pub browse_library_view_mode: VlcLibraryViewModeSegment,
    pub stream_library_view_mode: VlcLibraryViewModeSegment,
    pub search_library_view_mode: VlcLibraryViewModeSegment,
}

impl VlcLibraryWindowPersistentPreferences {
    pub fn get(&self, key: VlcLibraryViewModePreferenceKey) -> VlcLibraryViewModeSegment {
        match key {
            VlcLibraryViewModePreferenceKey::Home => self.home_library_view_mode,
            VlcLibraryViewModePreferenceKey::Favorites => self.favorites_library_view_mode,
            VlcLibraryViewModePreferenceKey::History => self.history_library_view_mode,
            VlcLibraryViewModePreferenceKey::Video => self.video_library_view_mode,
            VlcLibraryViewModePreferenceKey::Shows => self.shows_library_view_mode,
            VlcLibraryViewModePreferenceKey::Movies => self.movies_library_view_mode,
            VlcLibraryViewModePreferenceKey::Album => self.album_library_view_mode,
            VlcLibraryViewModePreferenceKey::Genre => self.genre_library_view_mode,
            VlcLibraryViewModePreferenceKey::Songs => self.songs_library_view_mode,
            VlcLibraryViewModePreferenceKey::Artist => self.artist_library_view_mode,
            VlcLibraryViewModePreferenceKey::Playlist => self.playlist_library_view_mode,
            VlcLibraryViewModePreferenceKey::MusicOnlyPlaylist => {
                self.music_only_playlist_library_view_mode
            }
            VlcLibraryViewModePreferenceKey::VideoOnlyPlaylist => {
                self.video_only_playlist_library_view_mode
            }
            VlcLibraryViewModePreferenceKey::Browse => self.browse_library_view_mode,
            VlcLibraryViewModePreferenceKey::Stream => self.stream_library_view_mode,
            VlcLibraryViewModePreferenceKey::Search => self.search_library_view_mode,
        }
    }

    pub fn set(
        &mut self,
        key: VlcLibraryViewModePreferenceKey,
        view_mode: VlcLibraryViewModeSegment,
    ) {
        match key {
            VlcLibraryViewModePreferenceKey::Home => self.home_library_view_mode = view_mode,
            VlcLibraryViewModePreferenceKey::Favorites => {
                self.favorites_library_view_mode = view_mode
            }
            VlcLibraryViewModePreferenceKey::History => self.history_library_view_mode = view_mode,
            VlcLibraryViewModePreferenceKey::Video => self.video_library_view_mode = view_mode,
            VlcLibraryViewModePreferenceKey::Shows => self.shows_library_view_mode = view_mode,
            VlcLibraryViewModePreferenceKey::Movies => self.movies_library_view_mode = view_mode,
            VlcLibraryViewModePreferenceKey::Album => self.album_library_view_mode = view_mode,
            VlcLibraryViewModePreferenceKey::Genre => self.genre_library_view_mode = view_mode,
            VlcLibraryViewModePreferenceKey::Songs => self.songs_library_view_mode = view_mode,
            VlcLibraryViewModePreferenceKey::Artist => self.artist_library_view_mode = view_mode,
            VlcLibraryViewModePreferenceKey::Playlist => {
                self.playlist_library_view_mode = view_mode
            }
            VlcLibraryViewModePreferenceKey::MusicOnlyPlaylist => {
                self.music_only_playlist_library_view_mode = view_mode
            }
            VlcLibraryViewModePreferenceKey::VideoOnlyPlaylist => {
                self.video_only_playlist_library_view_mode = view_mode
            }
            VlcLibraryViewModePreferenceKey::Browse => self.browse_library_view_mode = view_mode,
            VlcLibraryViewModePreferenceKey::Stream => self.stream_library_view_mode = view_mode,
            VlcLibraryViewModePreferenceKey::Search => self.search_library_view_mode = view_mode,
        }
    }
}

/// Platform-independent image specification capturing macOS 11+ SF Symbols and legacy fallbacks.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibrarySegmentImage {
    pub symbol_name: &'static str,
    pub accessibility_description: &'static str,
    pub fallback_image_name: &'static str,
    pub fallback_is_template: bool,
}

impl VlcLibrarySegmentImage {
    const fn new(
        symbol_name: &'static str,
        accessibility_description: &'static str,
        fallback_image_name: &'static str,
        fallback_is_template: bool,
    ) -> Self {
        Self {
            symbol_name,
            accessibility_description,
            fallback_image_name,
            fallback_is_template,
        }
    }
}

/// Descriptor for a bookmarked browse location (`VLCLibrarySegmentBookmarkedLocation`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibrarySegmentBookmarkedLocation {
    pub segment_type: VlcLibrarySegmentType,
    pub name: String,
    pub mrl: String,
}

impl VlcLibrarySegmentBookmarkedLocation {
    pub fn new(
        segment_type: VlcLibrarySegmentType,
        name: impl Into<String>,
        mrl: impl Into<String>,
    ) -> Self {
        Self {
            segment_type,
            name: name.into(),
            mrl: mrl.into(),
        }
    }
}

/// Minimal media source node representation used by `default_bookmarked_locations`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaSourceNode {
    pub mrl: String,
    pub children: Vec<VlcMediaSourceNode>,
}

/// Minimal local media source descriptor used to populate default bookmarked locations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaSource {
    pub root_node: VlcMediaSourceNode,
    /// Mirrors `preparseInputNodeWithinTree:` returning an error if preparse fails.
    pub preparse_error: Option<String>,
}

impl VlcMediaSource {
    pub fn preparse_input_node_within_tree(&self) -> VlcResult<()> {
        match &self.preparse_error {
            Some(msg) => Err(VlcError::Generic(msg.clone())),
            None => Ok(()),
        }
    }
}

/// Input descriptor for `VlcLibrarySegment::for_library_item` (`id<VLCMediaLibraryItemProtocol>`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcLibraryItemKind {
    Album,
    Artist,
    Genre,
    MediaItem {
        media_type: VlcMlMediaType,
        media_sub_type: VlcMlMediaSubType,
        display_string: String,
    },
    Unknown {
        display_string: String,
    },
}

/// Represented object passed to `VlcLibrarySegment::with_represented_object`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcSegmentRepresentedObject {
    SegmentType(isize),
    BookmarkedLocation(VlcLibrarySegmentBookmarkedLocation),
}

/// Collects default bookmarked location MRLs from local media sources (`defaultBookmarkedLocations()`).
pub fn default_bookmarked_locations(local_media_sources: &[VlcMediaSource]) -> Vec<String> {
    let mut location_mrls = Vec::new();
    for media_source in local_media_sources {
        if media_source.preparse_input_node_within_tree().is_err() {
            continue;
        }
        for node in &media_source.root_node.children {
            location_mrls.push(node.mrl.clone());
        }
    }
    location_mrls
}

/// Decodes `%XX` percent-encoded sequences in a URL/MRL component.
pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Converts a `file://` MRL (or bare path) into a decoded filesystem path for existence checks.
pub fn file_mrl_to_path(mrl: &str) -> Option<String> {
    let raw_path = if let Some(rest) = mrl.strip_prefix("file://localhost/") {
        format!("/{rest}")
    } else if let Some(rest) = mrl.strip_prefix("file:///") {
        format!("/{rest}")
    } else if let Some(rest) = mrl.strip_prefix("file://") {
        rest.to_string()
    } else if mrl.contains("://") {
        return None;
    } else {
        mrl.to_string()
    };

    let without_query = raw_path.split(['?', '#']).next().unwrap_or(&raw_path);
    Some(percent_decode(without_query))
}

/// Extracts `lastPathComponent` from an MRL and removes percent encoding.
pub fn mrl_last_path_component_decoded(mrl: &str) -> String {
    let trimmed = mrl.split(['?', '#']).next().unwrap_or(mrl).trim_end_matches('/');
    let component = trimmed.rsplit('/').next().unwrap_or(trimmed);
    percent_decode(component)
}

/// Configuration for building the top-level library segment list and Browse bookmarks.
#[derive(Debug, Clone, Default)]
pub struct VlcLibrarySegmentBuildConfig {
    pub should_use_media_library: bool,
    pub stored_bookmarked_locations: Option<Vec<String>>,
    pub local_media_sources: Vec<VlcMediaSource>,
}

/// Result of resolving bookmarked locations for `VLCLibraryBrowseSegment`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcResolvedBookmarks {
    pub locations: Vec<String>,
    pub updated: bool,
}

/// Pure-Rust representation of `VLCLibrarySegment` and its subclasses.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibrarySegment {
    segment_type: VlcLibrarySegmentType,
    display_string: String,
    search_field_placeholder: Option<String>,
    display_image: Option<VlcLibrarySegmentImage>,
    library_view_controller_class: Option<VlcLibraryViewControllerKind>,
    presentation_action: Option<VlcLibraryPresentationAction>,
    view_mode_preference_key: Option<VlcLibraryViewModePreferenceKey>,
    toolbar_display_flags: VlcLibraryWindowToolbarDisplayFlags,
    media_library_required: bool,
    child_nodes: Vec<VlcLibrarySegment>,
    bookmarked_location: Option<VlcLibrarySegmentBookmarkedLocation>,
}

impl VlcLibrarySegment {
    fn base(segment_type: VlcLibrarySegmentType, display_string: impl Into<String>) -> Self {
        Self {
            segment_type,
            display_string: display_string.into(),
            search_field_placeholder: None,
            display_image: None,
            library_view_controller_class: None,
            presentation_action: None,
            view_mode_preference_key: None,
            toolbar_display_flags: VlcLibraryWindowToolbarDisplayFlags::NONE,
            media_library_required: false,
            child_nodes: Vec::new(),
            bookmarked_location: None,
        }
    }

    /// Constructs a `VLCLibraryHeaderSegment` with the given section title.
    pub fn header(display_string: impl Into<String>) -> Self {
        Self::base(VlcLibrarySegmentType::Header, display_string)
    }

    /// Constructs a `VLCLibraryHomeSegment`.
    pub fn home() -> Self {
        let mut seg = Self::base(VlcLibrarySegmentType::Home, "Home");
        seg.display_image = Some(VlcLibrarySegmentImage::new(
            "house",
            "Home icon",
            "VLCBWHomeImage",
            true,
        ));
        seg.media_library_required = true;
        seg.library_view_controller_class = Some(VlcLibraryViewControllerKind::Home);
        seg.presentation_action = Some(VlcLibraryPresentationAction::PresentHomeView);
        seg.view_mode_preference_key = Some(VlcLibraryViewModePreferenceKey::Home);
        seg
    }

    /// Constructs a `VLCLibrarySearchSegment`.
    pub fn search() -> Self {
        let mut seg = Self::base(VlcLibrarySegmentType::Search, "Search");
        seg.display_image = Some(VlcLibrarySegmentImage::new(
            "magnifyingglass",
            "Search",
            "NSImageNameTouchBarSearchTemplate",
            false,
        ));
        seg.media_library_required = true;
        seg.library_view_controller_class = Some(VlcLibraryViewControllerKind::Search);
        seg.presentation_action = Some(VlcLibraryPresentationAction::PresentSearchView);
        seg.view_mode_preference_key = Some(VlcLibraryViewModePreferenceKey::Search);
        seg.toolbar_display_flags =
            VlcLibraryWindowToolbarDisplayFlags::TOGGLE_VIEW_MODE_SEGMENT_BUTTON;
        seg
    }

    /// Constructs a `VLCLibraryFavoritesSegment`.
    pub fn favorites() -> Self {
        let mut seg = Self::base(VlcLibrarySegmentType::Favorites, "Favorites");
        seg.search_field_placeholder = Some("Search your favorites".to_owned());
        seg.display_image = Some(VlcLibrarySegmentImage::new(
            "heart",
            "Favorites icon",
            "VLCBWHomeImage",
            true,
        ));
        seg.media_library_required = true;
        seg.library_view_controller_class = Some(VlcLibraryViewControllerKind::Favorites);
        seg.presentation_action = Some(VlcLibraryPresentationAction::PresentFavoritesView);
        seg.view_mode_preference_key = Some(VlcLibraryViewModePreferenceKey::Favorites);
        seg.toolbar_display_flags = VlcLibraryWindowToolbarDisplayFlags::STANDARD_LIBRARY_VIEW;
        seg
    }

    /// Constructs a `VLCLibraryHistorySegment`.
    pub fn history() -> Self {
        let mut seg = Self::base(VlcLibrarySegmentType::History, "History");
        seg.search_field_placeholder = Some("Search your history".to_owned());
        seg.display_image = Some(VlcLibrarySegmentImage::new(
            "clock.arrow.circlepath",
            "History icon",
            "NSImageNameRefreshTemplate",
            false,
        ));
        seg.media_library_required = true;
        seg.library_view_controller_class = Some(VlcLibraryViewControllerKind::History);
        seg.presentation_action = Some(VlcLibraryPresentationAction::PresentHistoryView);
        seg.view_mode_preference_key = Some(VlcLibraryViewModePreferenceKey::History);
        seg.toolbar_display_flags = VlcLibraryWindowToolbarDisplayFlags(
            VlcLibraryWindowToolbarDisplayFlags::TOGGLE_VIEW_MODE_SEGMENT_BUTTON.0
                | VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR.0
                | VlcLibraryWindowToolbarDisplayFlags::CLEAR_HISTORY_BUTTON.0,
        );
        seg
    }

    /// Constructs a `VLCLibraryVideoMoviesSubSegment`.
    pub fn video_movies_sub() -> Self {
        let mut seg = Self::base(VlcLibrarySegmentType::MoviesVideoSub, "Movies");
        seg.search_field_placeholder = Some("Search your movies".to_owned());
        seg.display_image = Some(VlcLibrarySegmentImage::new(
            "film",
            "Movies icon",
            "VLCSidebarMovieImage",
            true,
        ));
        seg.media_library_required = true;
        seg.library_view_controller_class = Some(VlcLibraryViewControllerKind::Video);
        seg.presentation_action = Some(VlcLibraryPresentationAction::PresentMoviesView);
        seg.view_mode_preference_key = Some(VlcLibraryViewModePreferenceKey::Movies);
        seg.toolbar_display_flags = VlcLibraryWindowToolbarDisplayFlags::STANDARD_LIBRARY_VIEW;
        seg
    }

    /// Constructs a `VLCLibraryVideoShowsSubSegment`.
    pub fn video_shows_sub() -> Self {
        let mut seg = Self::base(VlcLibrarySegmentType::ShowsVideoSub, "Shows");
        seg.search_field_placeholder = Some("Search your shows".to_owned());
        seg.display_image = Some(VlcLibrarySegmentImage::new(
            "tv",
            "Shows icon",
            "VLCSidebarMovieImage",
            true,
        ));
        seg.media_library_required = true;
        seg.library_view_controller_class = Some(VlcLibraryViewControllerKind::Video);
        seg.presentation_action = Some(VlcLibraryPresentationAction::PresentShowsView);
        seg.view_mode_preference_key = Some(VlcLibraryViewModePreferenceKey::Shows);
        seg.toolbar_display_flags = VlcLibraryWindowToolbarDisplayFlags::STANDARD_LIBRARY_VIEW;
        seg
    }

    /// Constructs a `VLCLibraryVideoSegment`.
    pub fn video() -> Self {
        let mut seg = Self::base(VlcLibrarySegmentType::Video, "Videos");
        seg.search_field_placeholder = Some("Search your videos".to_owned());
        seg.display_image = Some(VlcLibrarySegmentImage::new(
            "film.stack",
            "Video icon",
            "VLCSidebarMovieImage",
            true,
        ));
        seg.media_library_required = true;
        seg.library_view_controller_class = Some(VlcLibraryViewControllerKind::Video);
        seg.presentation_action = Some(VlcLibraryPresentationAction::PresentVideoView);
        seg.view_mode_preference_key = Some(VlcLibraryViewModePreferenceKey::Video);
        seg.toolbar_display_flags = VlcLibraryWindowToolbarDisplayFlags::STANDARD_LIBRARY_VIEW;
        seg.child_nodes = vec![Self::video_shows_sub(), Self::video_movies_sub()];
        seg
    }

    /// Constructs a `VLCLibraryMusicArtistSubSegment`.
    pub fn music_artists_sub() -> Self {
        let mut seg = Self::base(VlcLibrarySegmentType::ArtistsMusicSub, "Artists");
        seg.search_field_placeholder = Some("Search your artists".to_owned());
        seg.display_image = Some(VlcLibrarySegmentImage::new(
            "music.mic",
            "Music artists icon",
            "VLCSidebarMusicImage",
            true,
        ));
        seg.media_library_required = true;
        seg.library_view_controller_class = Some(VlcLibraryViewControllerKind::Audio);
        seg.presentation_action = Some(VlcLibraryPresentationAction::PresentAudioView);
        seg.view_mode_preference_key = Some(VlcLibraryViewModePreferenceKey::Artist);
        seg.toolbar_display_flags = VlcLibraryWindowToolbarDisplayFlags::STANDARD_LIBRARY_VIEW;
        seg
    }

    /// Constructs a `VLCLibraryMusicAlbumSubSegment`.
    pub fn music_albums_sub() -> Self {
        let mut seg = Self::base(VlcLibrarySegmentType::AlbumsMusicSub, "Albums");
        seg.search_field_placeholder = Some("Search your albums".to_owned());
        seg.display_image = Some(VlcLibrarySegmentImage::new(
            "square.stack",
            "Music albums icon",
            "VLCSidebarMusicImage",
            true,
        ));
        seg.media_library_required = true;
        seg.library_view_controller_class = Some(VlcLibraryViewControllerKind::Audio);
        seg.presentation_action = Some(VlcLibraryPresentationAction::PresentAudioView);
        seg.view_mode_preference_key = Some(VlcLibraryViewModePreferenceKey::Album);
        seg.toolbar_display_flags = VlcLibraryWindowToolbarDisplayFlags::STANDARD_LIBRARY_VIEW;
        seg
    }

    /// Constructs a `VLCLibraryMusicSongSubSegment`.
    pub fn music_songs_sub() -> Self {
        let mut seg = Self::base(VlcLibrarySegmentType::SongsMusicSub, "Songs");
        seg.search_field_placeholder = Some("Search your songs".to_owned());
        seg.display_image = Some(VlcLibrarySegmentImage::new(
            "music.note",
            "Music songs icon",
            "VLCSidebarMusicImage",
            true,
        ));
        seg.media_library_required = true;
        seg.library_view_controller_class = Some(VlcLibraryViewControllerKind::Audio);
        seg.presentation_action = Some(VlcLibraryPresentationAction::PresentAudioView);
        seg.view_mode_preference_key = Some(VlcLibraryViewModePreferenceKey::Songs);
        seg.toolbar_display_flags = VlcLibraryWindowToolbarDisplayFlags::STANDARD_LIBRARY_VIEW;
        seg
    }

    /// Constructs a `VLCLibraryMusicGenreSubSegment`.
    pub fn music_genres_sub() -> Self {
        let mut seg = Self::base(VlcLibrarySegmentType::GenresMusicSub, "Genres");
        seg.search_field_placeholder = Some("Search your genres".to_owned());
        seg.display_image = Some(VlcLibrarySegmentImage::new(
            "guitars",
            "Music genres icon",
            "VLCSidebarMusicImage",
            true,
        ));
        seg.media_library_required = true;
        seg.library_view_controller_class = Some(VlcLibraryViewControllerKind::Audio);
        seg.presentation_action = Some(VlcLibraryPresentationAction::PresentAudioView);
        seg.view_mode_preference_key = Some(VlcLibraryViewModePreferenceKey::Genre);
        seg.toolbar_display_flags = VlcLibraryWindowToolbarDisplayFlags::STANDARD_LIBRARY_VIEW;
        seg
    }

    /// Constructs a `VLCLibraryMusicSegment`.
    pub fn music() -> Self {
        let mut seg = Self::base(VlcLibrarySegmentType::Music, "Music");
        seg.search_field_placeholder = Some("Search your music".to_owned());
        seg.display_image = Some(VlcLibrarySegmentImage::new(
            "music.note",
            "Music icon",
            "VLCSidebarMusicImage",
            true,
        ));
        seg.media_library_required = true;
        seg.library_view_controller_class = Some(VlcLibraryViewControllerKind::Music);
        seg.presentation_action = Some(VlcLibraryPresentationAction::PresentMusicView);
        seg.child_nodes = vec![
            Self::music_artists_sub(),
            Self::music_albums_sub(),
            Self::music_songs_sub(),
            Self::music_genres_sub(),
        ];
        seg
    }

    /// Constructs a `VLCLibraryPlaylistMusicPlaylistSubSegment`.
    pub fn playlists_music_only_sub() -> Self {
        let mut seg = Self::base(
            VlcLibrarySegmentType::PlaylistsMusicOnlyPlaylistsSub,
            "Music playlists",
        );
        seg.search_field_placeholder = Some("Search your music playlists".to_owned());
        seg.display_image = Some(VlcLibrarySegmentImage::new(
            "music.note.list",
            "Music playlists icon",
            "VLCSidebarMusicImage",
            true,
        ));
        seg.media_library_required = true;
        seg.library_view_controller_class = Some(VlcLibraryViewControllerKind::Playlist);
        seg.presentation_action = Some(VlcLibraryPresentationAction::PresentPlaylistsView(
            VlcMlPlaylistType::AudioOnly,
        ));
        seg.view_mode_preference_key = Some(VlcLibraryViewModePreferenceKey::MusicOnlyPlaylist);
        seg.toolbar_display_flags = VlcLibraryWindowToolbarDisplayFlags::STANDARD_LIBRARY_VIEW;
        seg
    }

    /// Constructs a `VLCLibraryPlaylistVideoPlaylistSubSegment`.
    pub fn playlists_video_only_sub() -> Self {
        let mut seg = Self::base(
            VlcLibrarySegmentType::PlaylistsVideoOnlyPlaylistsSub,
            "Video playlists",
        );
        seg.search_field_placeholder = Some("Search your video playlists".to_owned());
        seg.display_image = Some(VlcLibrarySegmentImage::new(
            "list.and.film",
            "Video playlists icon",
            "VLCSidebarMovieImage",
            true,
        ));
        seg.media_library_required = true;
        seg.library_view_controller_class = Some(VlcLibraryViewControllerKind::Playlist);
        seg.presentation_action = Some(VlcLibraryPresentationAction::PresentPlaylistsView(
            VlcMlPlaylistType::VideoOnly,
        ));
        seg.view_mode_preference_key = Some(VlcLibraryViewModePreferenceKey::VideoOnlyPlaylist);
        seg.toolbar_display_flags = VlcLibraryWindowToolbarDisplayFlags::STANDARD_LIBRARY_VIEW;
        seg
    }

    /// Constructs a `VLCLibraryPlaylistSegment`.
    pub fn playlists() -> Self {
        let mut seg = Self::base(VlcLibrarySegmentType::Playlists, "Playlists");
        seg.search_field_placeholder = Some("Search your playlists".to_owned());
        seg.display_image = Some(VlcLibrarySegmentImage::new(
            "list.triangle",
            "Playlists icon",
            "NSImageNameListViewTemplate",
            true,
        ));
        seg.media_library_required = true;
        seg.library_view_controller_class = Some(VlcLibraryViewControllerKind::Playlist);
        seg.presentation_action = Some(VlcLibraryPresentationAction::PresentPlaylistsView(
            VlcMlPlaylistType::All,
        ));
        seg.view_mode_preference_key = Some(VlcLibraryViewModePreferenceKey::Playlist);
        seg.toolbar_display_flags = VlcLibraryWindowToolbarDisplayFlags::STANDARD_LIBRARY_VIEW;
        seg.child_nodes = vec![
            Self::playlists_music_only_sub(),
            Self::playlists_video_only_sub(),
        ];
        seg
    }

    /// Constructs a `VLCLibraryBrowseBookmarkedLocationSubSegment`.
    pub fn browse_bookmarked_location(descriptor: VlcLibrarySegmentBookmarkedLocation) -> Self {
        let mut seg = Self::base(descriptor.segment_type, descriptor.name.clone());
        seg.search_field_placeholder = Some("Search this location".to_owned());
        seg.display_image = Some(VlcLibrarySegmentImage::new(
            "folder",
            "Bookmarked location icon",
            "NSImageNameFolder",
            true,
        ));
        seg.library_view_controller_class = Some(VlcLibraryViewControllerKind::MediaSource);
        seg.presentation_action = Some(VlcLibraryPresentationAction::PresentBrowseView);
        seg.view_mode_preference_key = Some(VlcLibraryViewModePreferenceKey::Browse);
        seg.toolbar_display_flags = VlcLibraryWindowToolbarDisplayFlags::MEDIA_SOURCE_VIEW;
        seg.bookmarked_location = Some(descriptor);
        seg
    }

    /// Constructs a `VLCLibraryBrowseSegment` checking filesystem paths via `std::path::Path::exists`.
    pub fn browse(
        stored_bookmarked_locations: Option<&[String]>,
        local_media_sources: &[VlcMediaSource],
    ) -> (Self, VlcResolvedBookmarks) {
        Self::browse_with_path_exists(stored_bookmarked_locations, local_media_sources, |p| {
            Path::new(p).exists()
        })
    }

    /// Constructs a `VLCLibraryBrowseSegment` using a caller-supplied path-existence predicate.
    ///
    /// Mirrors `VLCLibraryBrowseSegment`'s `init`: if `stored_bookmarked_locations` is `None`,
    /// populates defaults via `default_bookmarked_locations`, filters out non-existent entries,
    /// builds child nodes, and reports whether the bookmark list changed.
    pub fn browse_with_path_exists<F>(
        stored_bookmarked_locations: Option<&[String]>,
        local_media_sources: &[VlcMediaSource],
        path_exists: F,
    ) -> (Self, VlcResolvedBookmarks)
    where
        F: Fn(&str) -> bool,
    {
        let mut seg = Self::base(VlcLibrarySegmentType::Browse, "Browse");
        seg.search_field_placeholder = Some("Search this location".to_owned());
        seg.display_image = Some(VlcLibrarySegmentImage::new(
            "folder",
            "Browse icon",
            "NSImageNameFolder",
            true,
        ));
        seg.library_view_controller_class = Some(VlcLibraryViewControllerKind::MediaSource);
        seg.presentation_action = Some(VlcLibraryPresentationAction::PresentBrowseView);
        seg.view_mode_preference_key = Some(VlcLibraryViewModePreferenceKey::Browse);
        seg.toolbar_display_flags = VlcLibraryWindowToolbarDisplayFlags::MEDIA_SOURCE_VIEW;

        let (bookmarked_locations, initially_seeded) = match stored_bookmarked_locations {
            Some(existing) => (existing.to_vec(), false),
            None => (default_bookmarked_locations(local_media_sources), true),
        };

        let mut nodes = Vec::new();
        let mut remaining = Vec::with_capacity(bookmarked_locations.len());

        for location_mrl in &bookmarked_locations {
            let exists = file_mrl_to_path(location_mrl).is_some_and(|p| path_exists(&p));
            if !exists {
                continue;
            }
            remaining.push(location_mrl.clone());
            let location_name = mrl_last_path_component_decoded(location_mrl);
            let descriptor = VlcLibrarySegmentBookmarkedLocation::new(
                VlcLibrarySegmentType::BrowseBookmarkedLocationSub,
                location_name,
                location_mrl.clone(),
            );
            nodes.push(Self::browse_bookmarked_location(descriptor));
        }

        let pruned = remaining.len() != bookmarked_locations.len();
        seg.child_nodes = nodes;

        (
            seg,
            VlcResolvedBookmarks {
                locations: remaining,
                updated: initially_seeded || pruned,
            },
        )
    }

    /// Constructs a `VLCLibraryStreamsSegment`.
    pub fn streams() -> Self {
        let mut seg = Self::base(VlcLibrarySegmentType::Streams, "Streams");
        seg.search_field_placeholder = Some("Search your streams".to_owned());
        seg.display_image = Some(VlcLibrarySegmentImage::new(
            "antenna.radiowaves.left.and.right",
            "Streams icon",
            "NSImageNameActionTemplate",
            true,
        ));
        seg.library_view_controller_class = Some(VlcLibraryViewControllerKind::MediaSource);
        seg.presentation_action = Some(VlcLibraryPresentationAction::PresentStreamsView);
        seg.view_mode_preference_key = Some(VlcLibraryViewModePreferenceKey::Stream);
        seg.toolbar_display_flags = VlcLibraryWindowToolbarDisplayFlags::MEDIA_SOURCE_VIEW;
        seg
    }

    /// Constructs the full ordered sidebar segment list (`+[VLCLibrarySegment librarySegments]`).
    pub fn library_segments(config: &VlcLibrarySegmentBuildConfig) -> (Vec<Self>, VlcResolvedBookmarks) {
        let mut segments = Vec::new();
        if config.should_use_media_library {
            segments.push(Self::home());
            segments.push(Self::header("Library"));
            segments.push(Self::search());
            segments.push(Self::video());
            segments.push(Self::music());
            segments.push(Self::playlists());
            segments.push(Self::favorites());
            segments.push(Self::history());
        }

        segments.push(Self::header("Explore"));
        let (browse, resolved) = Self::browse(
            config.stored_bookmarked_locations.as_deref(),
            &config.local_media_sources,
        );
        segments.push(browse);
        segments.push(Self::streams());

        (segments, resolved)
    }

    /// Constructs a segment matching `segment_type` (`+[VLCLibrarySegment segmentWithSegmentType:]`).
    pub fn with_segment_type(segment_type: VlcLibrarySegmentType) -> Option<Self> {
        match segment_type {
            VlcLibrarySegmentType::Home => Some(Self::home()),
            VlcLibrarySegmentType::Search => Some(Self::search()),
            VlcLibrarySegmentType::Favorites => Some(Self::favorites()),
            VlcLibrarySegmentType::History => Some(Self::history()),
            VlcLibrarySegmentType::Video => Some(Self::video()),
            VlcLibrarySegmentType::ShowsVideoSub => Some(Self::video_shows_sub()),
            VlcLibrarySegmentType::MoviesVideoSub => Some(Self::video_movies_sub()),
            VlcLibrarySegmentType::Music => Some(Self::music()),
            VlcLibrarySegmentType::ArtistsMusicSub => Some(Self::music_artists_sub()),
            VlcLibrarySegmentType::AlbumsMusicSub => Some(Self::music_albums_sub()),
            VlcLibrarySegmentType::SongsMusicSub => Some(Self::music_songs_sub()),
            VlcLibrarySegmentType::GenresMusicSub => Some(Self::music_genres_sub()),
            VlcLibrarySegmentType::Playlists => Some(Self::playlists()),
            VlcLibrarySegmentType::PlaylistsMusicOnlyPlaylistsSub => {
                Some(Self::playlists_music_only_sub())
            }
            VlcLibrarySegmentType::PlaylistsVideoOnlyPlaylistsSub => {
                Some(Self::playlists_video_only_sub())
            }
            VlcLibrarySegmentType::Browse => {
                let (browse, _) = Self::browse_with_path_exists(Some(&[]), &[], |_| false);
                Some(browse)
            }
            VlcLibrarySegmentType::Streams => Some(Self::streams()),
            _ => None,
        }
    }

    /// Resolves the appropriate segment for a media library item (`+[VLCLibrarySegment segmentForLibraryItem:]`).
    pub fn for_library_item(library_item: &VlcLibraryItemKind) -> Option<Self> {
        match library_item {
            VlcLibraryItemKind::Album => {
                Self::with_segment_type(VlcLibrarySegmentType::AlbumsMusicSub)
            }
            VlcLibraryItemKind::Artist => {
                Self::with_segment_type(VlcLibrarySegmentType::ArtistsMusicSub)
            }
            VlcLibraryItemKind::Genre => {
                Self::with_segment_type(VlcLibrarySegmentType::GenresMusicSub)
            }
            VlcLibraryItemKind::MediaItem {
                media_type,
                media_sub_type,
                ..
            } => match media_type {
                VlcMlMediaType::Audio => {
                    Self::with_segment_type(VlcLibrarySegmentType::SongsMusicSub)
                }
                VlcMlMediaType::Video => match media_sub_type {
                    VlcMlMediaSubType::ShowEpisode => {
                        Self::with_segment_type(VlcLibrarySegmentType::ShowsVideoSub)
                    }
                    VlcMlMediaSubType::Movie => {
                        Self::with_segment_type(VlcLibrarySegmentType::MoviesVideoSub)
                    }
                    _ => Self::with_segment_type(VlcLibrarySegmentType::Video),
                },
                VlcMlMediaType::Unknown => None,
            },
            VlcLibraryItemKind::Unknown { .. } => None,
        }
    }

    /// Validates and constructs a segment from a represented object (`-initWithRepresentedObject:`).
    pub fn with_represented_object(model_object: VlcSegmentRepresentedObject) -> VlcResult<Self> {
        match model_object {
            VlcSegmentRepresentedObject::SegmentType(raw) => {
                if !VlcLibrarySegmentType::is_valid_segment_value(raw) {
                    return Err(VlcError::InvalidArg(format!(
                        "VLCLibrarySegment represented object {raw} is outside valid segment range"
                    )));
                }
                let seg_type = VlcLibrarySegmentType::from_raw(raw).ok_or_else(|| {
                    VlcError::InvalidArg(format!("unknown VLCLibrarySegmentType value {raw}"))
                })?;
                match seg_type {
                    VlcLibrarySegmentType::Header => Ok(Self::header("")),
                    other => Self::with_segment_type(other).ok_or_else(|| {
                        VlcError::InvalidArg(format!(
                            "segment type {other:?} requires an explicit represented object"
                        ))
                    }),
                }
            }
            VlcSegmentRepresentedObject::BookmarkedLocation(descriptor) => {
                let raw = descriptor.segment_type as isize;
                if !VlcLibrarySegmentType::is_valid_segment_value(raw) {
                    return Err(VlcError::InvalidArg(format!(
                        "bookmarked location segment type {raw} is outside valid segment range"
                    )));
                }
                Ok(Self::browse_bookmarked_location(descriptor))
            }
        }
    }

    pub const fn segment_type(&self) -> VlcLibrarySegmentType {
        self.segment_type
    }

    pub fn display_string(&self) -> &str {
        &self.display_string
    }

    pub fn search_field_placeholder(&self) -> Option<&str> {
        self.search_field_placeholder.as_deref()
    }

    pub fn display_image(&self) -> Option<&VlcLibrarySegmentImage> {
        self.display_image.as_ref()
    }

    pub fn library_view_controller_class(&self) -> Option<VlcLibraryViewControllerKind> {
        self.library_view_controller_class
    }

    pub fn presentation_action(&self) -> Option<VlcLibraryPresentationAction> {
        self.presentation_action
    }

    pub fn child_nodes(&self) -> &[VlcLibrarySegment] {
        &self.child_nodes
    }

    pub fn child_count(&self) -> usize {
        self.child_nodes.len()
    }

    /// Reads the persisted view mode or returns `SmallestSentinel` when the segment has no preference slot.
    pub fn view_mode(&self, prefs: &VlcLibraryWindowPersistentPreferences) -> VlcLibraryViewModeSegment {
        match self.view_mode_preference_key {
            Some(key) => prefs.get(key),
            None => VlcLibraryViewModeSegment::SmallestSentinel,
        }
    }

    /// Saves `view_mode` into the segment's preference slot if one is configured.
    pub fn set_view_mode(
        &self,
        prefs: &mut VlcLibraryWindowPersistentPreferences,
        view_mode: VlcLibraryViewModeSegment,
    ) {
        if let Some(key) = self.view_mode_preference_key {
            prefs.set(key, view_mode);
        }
    }

    pub const fn toolbar_display_flags(&self) -> VlcLibraryWindowToolbarDisplayFlags {
        self.toolbar_display_flags
    }

    pub const fn media_library_required(&self) -> bool {
        self.media_library_required
    }

    pub fn bookmarked_location(&self) -> Option<&VlcLibrarySegmentBookmarkedLocation> {
        self.bookmarked_location.as_ref()
    }
}

impl fmt::Display for VlcLibrarySegment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({:?})", self.display_string, self.segment_type)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_segment_enum_discriminants_and_sentinel_bounds() {
        assert_eq!(VlcLibrarySegmentType::LowSentinel as isize, -1);
        assert_eq!(VlcLibrarySegmentType::Browse as isize, 16);
        assert_eq!(VlcLibrarySegmentType::Search as isize, 20);
        assert_eq!(VlcLibrarySegmentType::HighSentinel as isize, 21);

        // Historical Group IDs 14 and 15 must not resolve to valid variants.
        assert_eq!(VlcLibrarySegmentType::from_raw(14), None);
        assert_eq!(VlcLibrarySegmentType::from_raw(15), None);
        assert!(!VlcLibrarySegmentType::is_valid_segment_value(-1));
        assert!(!VlcLibrarySegmentType::is_valid_segment_value(21));
        assert!(VlcLibrarySegmentType::is_valid_segment_value(0));
    }

    #[test]
    fn test_library_segments_hierarchy_and_media_library_toggle() {
        let cfg_without_ml = VlcLibrarySegmentBuildConfig {
            should_use_media_library: false,
            stored_bookmarked_locations: Some(vec![]),
            local_media_sources: vec![],
        };
        let (no_ml_segs, _) = VlcLibrarySegment::library_segments(&cfg_without_ml);
        assert_eq!(no_ml_segs.len(), 3);
        assert_eq!(no_ml_segs[0].display_string(), "Explore");
        assert_eq!(no_ml_segs[1].segment_type(), VlcLibrarySegmentType::Browse);
        assert_eq!(no_ml_segs[2].segment_type(), VlcLibrarySegmentType::Streams);

        let cfg_with_ml = VlcLibrarySegmentBuildConfig {
            should_use_media_library: true,
            stored_bookmarked_locations: Some(vec![]),
            local_media_sources: vec![],
        };
        let (ml_segs, _) = VlcLibrarySegment::library_segments(&cfg_with_ml);
        assert_eq!(ml_segs.len(), 11);
        assert_eq!(ml_segs[0].segment_type(), VlcLibrarySegmentType::Home);
        assert_eq!(ml_segs[1].display_string(), "Library");
        assert_eq!(ml_segs[3].child_count(), 2); // Video: Shows, Movies
        assert_eq!(ml_segs[4].child_count(), 4); // Music: Artists, Albums, Songs, Genres
        assert_eq!(ml_segs[5].child_count(), 2); // Playlists: Music, Video
    }

    #[test]
    fn test_segment_for_library_item_resolution() {
        let album = VlcLibrarySegment::for_library_item(&VlcLibraryItemKind::Album).unwrap();
        assert_eq!(album.segment_type(), VlcLibrarySegmentType::AlbumsMusicSub);

        let episode = VlcLibrarySegment::for_library_item(&VlcLibraryItemKind::MediaItem {
            media_type: VlcMlMediaType::Video,
            media_sub_type: VlcMlMediaSubType::ShowEpisode,
            display_string: "Pilot".to_owned(),
        })
        .unwrap();
        assert_eq!(episode.segment_type(), VlcLibrarySegmentType::ShowsVideoSub);

        let movie = VlcLibrarySegment::for_library_item(&VlcLibraryItemKind::MediaItem {
            media_type: VlcMlMediaType::Video,
            media_sub_type: VlcMlMediaSubType::Movie,
            display_string: "Film".to_owned(),
        })
        .unwrap();
        assert_eq!(movie.segment_type(), VlcLibrarySegmentType::MoviesVideoSub);

        let unknown = VlcLibrarySegment::for_library_item(&VlcLibraryItemKind::Unknown {
            display_string: "Bad".to_owned(),
        });
        assert!(unknown.is_none());
    }

    #[test]
    fn test_bookmarked_locations_seeding_decoding_and_pruning() {
        let sources = vec![
            VlcMediaSource {
                preparse_error: None,
                root_node: VlcMediaSourceNode {
                    mrl: "file:///".to_owned(),
                    children: vec![
                        VlcMediaSourceNode {
                            mrl: "file:///Users/alice/My%20Movies".to_owned(),
                            children: vec![],
                        },
                        VlcMediaSourceNode {
                            mrl: "file:///Users/alice/MissingDir".to_owned(),
                            children: vec![],
                        },
                    ],
                },
            },
            VlcMediaSource {
                preparse_error: Some("failed".to_owned()),
                root_node: VlcMediaSourceNode {
                    mrl: "file:///ignored".to_owned(),
                    children: vec![VlcMediaSourceNode {
                        mrl: "file:///Users/alice/ShouldSkip".to_owned(),
                        children: vec![],
                    }],
                },
            },
        ];

        let (browse, resolved) =
            VlcLibrarySegment::browse_with_path_exists(None, &sources, |path| {
                path == "/Users/alice/My Movies"
            });

        assert!(resolved.updated);
        assert_eq!(
            resolved.locations,
            vec!["file:///Users/alice/My%20Movies".to_owned()]
        );
        assert_eq!(browse.child_count(), 1);
        assert_eq!(browse.child_nodes()[0].display_string(), "My Movies");
        assert_eq!(
            browse.child_nodes()[0]
                .bookmarked_location()
                .unwrap()
                .mrl,
            "file:///Users/alice/My%20Movies"
        );
    }

    #[test]
    fn test_view_mode_preferences_and_toolbar_flags() {
        let mut prefs = VlcLibraryWindowPersistentPreferences::default();

        let history = VlcLibrarySegment::history();
        assert!(history
            .toolbar_display_flags()
            .contains(VlcLibraryWindowToolbarDisplayFlags::CLEAR_HISTORY_BUTTON));
        assert!(history
            .toolbar_display_flags()
            .contains(VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR));
        history.set_view_mode(&mut prefs, VlcLibraryViewModeSegment::List);
        assert_eq!(history.view_mode(&prefs), VlcLibraryViewModeSegment::List);

        // Music top-level segment has no view mode preference slot -> returns SmallestSentinel.
        let music = VlcLibrarySegment::music();
        assert_eq!(
            music.view_mode(&prefs),
            VlcLibraryViewModeSegment::SmallestSentinel
        );

        // Invalid sentinel represented object returns InvalidArg.
        let err = VlcLibrarySegment::with_represented_object(
            VlcSegmentRepresentedObject::SegmentType(-1),
        );
        assert!(matches!(err, Err(VlcError::InvalidArg(_))));
    }
}
