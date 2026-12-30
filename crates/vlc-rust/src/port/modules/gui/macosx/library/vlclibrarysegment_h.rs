//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCLibrarySegment.h`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!   (compatible with MediaStrike's `LGPL-2.1-or-later` / `GPL-2.0-or-later` upstream provenance).
//!
//! Declares [`VlcLibrarySegmentType`], [`VlcLibrarySegment`], the bookmark
//! notification/preference keys, and pure-Rust representations of the forward-declared
//! `@class VLCLibraryAbstractSegmentViewController` and `@protocol VLCMediaLibraryItemProtocol`.

use std::fmt;

use crate::prelude::*;

/// User-defaults key storing bookmarked browse locations (`VLCLibraryBookmarkedLocationsKey`).
pub const VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY: &str = "VLCLibraryBookmarkedLocations";

/// Notification name posted when bookmarked locations change (`VLCLibraryBookmarkedLocationsChanged`).
pub const VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED: &str = "VLCLibraryBookmarkedLocationsChanged";

/// Sentinel view-mode value matching AppKit's unconfigured `VLCLibrarySmallestSentinelViewModeSegment`.
pub const VLC_LIBRARY_UNSET_VIEW_MODE: isize = -1;

/// Segment identifiers persisted for macOS window restoration (`VLCLibrarySegmentType`).
///
/// Upstream comment: `// Window restoration stores these numeric values.`
/// Persisted segment IDs `14` and `15` previously belonged to Groups and are intentionally unused.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(isize)]
pub enum VlcLibrarySegmentType {
    /// Lower sentinel (`VLCLibraryLowSentinelSegment = -1`).
    LowSentinel = -1,
    /// Home library view (`VLCLibraryHomeSegmentType = 0`).
    Home = 0,
    /// Favorites library view (`VLCLibraryFavoritesSegmentType = 1`).
    Favorites = 1,
    /// Non-interactive sidebar section header (`VLCLibraryHeaderSegmentType = 2`).
    Header = 2,
    /// Video library root view (`VLCLibraryVideoSegmentType = 3`).
    Video = 3,
    /// Video shows sub-segment (`VLCLibraryShowsVideoSubSegmentType = 4`).
    ShowsVideoSub = 4,
    /// Video movies sub-segment (`VLCLibraryMoviesVideoSubSegmentType = 5`).
    MoviesVideoSub = 5,
    /// Music library root view (`VLCLibraryMusicSegmentType = 6`).
    Music = 6,
    /// Music artists sub-segment (`VLCLibraryArtistsMusicSubSegmentType = 7`).
    ArtistsMusicSub = 7,
    /// Music albums sub-segment (`VLCLibraryAlbumsMusicSubSegmentType = 8`).
    AlbumsMusicSub = 8,
    /// Music songs sub-segment (`VLCLibrarySongsMusicSubSegmentType = 9`).
    SongsMusicSub = 9,
    /// Music genres sub-segment (`VLCLibraryGenresMusicSubSegmentType = 10`).
    GenresMusicSub = 10,
    /// Playlists library root view (`VLCLibraryPlaylistsSegmentType = 11`).
    Playlists = 11,
    /// Music-only playlists sub-segment (`VLCLibraryPlaylistsMusicOnlyPlaylistsSubSegmentType = 12`).
    PlaylistsMusicOnlyPlaylistsSub = 12,
    /// Video-only playlists sub-segment (`VLCLibraryPlaylistsVideoOnlyPlaylistsSubSegmentType = 13`).
    PlaylistsVideoOnlyPlaylistsSub = 13,
    // Persisted segment IDs 14 and 15 belonged to Groups.
    /// Local/network media source browser (`VLCLibraryBrowseSegmentType = 16`).
    Browse = 16,
    /// Bookmarked location sub-segment (`VLCLibraryBrowseBookmarkedLocationSubSegmentType = 17`).
    BrowseBookmarkedLocationSub = 17,
    /// Streams/services discovery view (`VLCLibraryStreamsSegmentType = 18`).
    Streams = 18,
    /// Playback history view (`VLCLibraryHistorySegmentType = 19`).
    History = 19,
    /// Global library search view (`VLCLibrarySearchSegmentType = 20`).
    Search = 20,
    /// Upper sentinel (`VLCLibraryHighSentinelSegment = 21`).
    HighSentinel = 21,
}

impl VlcLibrarySegmentType {
    /// Returns the raw `NSInteger` numeric discriminant used for window restoration.
    pub const fn as_raw(self) -> isize {
        self as isize
    }

    /// Decodes a numeric `NSInteger` discriminant into a [`VlcLibrarySegmentType`].
    ///
    /// Returns `None` for retired IDs (`14`, `15`) and out-of-range values.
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

    /// Returns `true` if this variant is a range-bounding sentinel.
    pub const fn is_sentinel(self) -> bool {
        matches!(self, Self::LowSentinel | Self::HighSentinel)
    }

    /// Returns `true` if this segment lies strictly between the low and high sentinels.
    pub const fn is_valid_segment(self) -> bool {
        let raw = self.as_raw();
        raw > Self::LowSentinel.as_raw() && raw < Self::HighSentinel.as_raw()
    }
}

impl TryFrom<isize> for VlcLibrarySegmentType {
    type Error = VlcError;

    fn try_from(value: isize) -> VlcResult<Self> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown VLCLibrarySegmentType value: {value}"))
        })
    }
}

impl From<VlcLibrarySegmentType> for isize {
    fn from(value: VlcLibrarySegmentType) -> Self {
        value.as_raw()
    }
}

impl fmt::Display for VlcLibrarySegmentType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}({})", self.as_raw())
    }
}

/// Minimal pure-Rust representation of AppKit's `NSImage` returned by `displayImage`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsImage {
    /// System symbol or asset image name.
    pub name: String,
    /// Optional accessibility description.
    pub accessibility_description: Option<String>,
    /// Whether the image is rendered as a template image (`isTemplate`).
    pub is_template: bool,
}

impl NsImage {
    /// Creates an image descriptor with a symbol/asset name and optional accessibility label.
    pub fn new(
        name: impl Into<String>,
        accessibility_description: Option<impl Into<String>>,
    ) -> Self {
        Self {
            name: name.into(),
            accessibility_description: accessibility_description.map(Into::into),
            is_template: false,
        }
    }

    /// Marks the image as a template image (`image.template = YES`).
    pub fn with_template(mut self, is_template: bool) -> Self {
        self.is_template = is_template;
        self
    }
}

/// Classification of media library items used by [`VlcLibrarySegment::segment_for_library_item`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMediaLibraryItemKind {
    /// `VLCMediaLibraryAlbum`.
    Album,
    /// `VLCMediaLibraryArtist`.
    Artist,
    /// `VLCMediaLibraryGenre`.
    Genre,
    /// `VLCMediaLibraryMediaItem` with `VLC_ML_MEDIA_TYPE_AUDIO`.
    AudioMedia,
    /// `VLCMediaLibraryMediaItem` with `VLC_ML_MEDIA_TYPE_VIDEO` and `VLC_ML_MEDIA_SUBTYPE_SHOW_EPISODE`.
    VideoShowEpisode,
    /// `VLCMediaLibraryMediaItem` with `VLC_ML_MEDIA_TYPE_VIDEO` and `VLC_ML_MEDIA_SUBTYPE_MOVIE`.
    VideoMovie,
    /// `VLCMediaLibraryMediaItem` with `VLC_ML_MEDIA_TYPE_VIDEO` and any other subtype.
    VideoOther,
    /// Any other unrecognized `VLCMediaLibraryItemProtocol` object.
    Other,
}

/// Pure-Rust counterpart of the forward-declared `@protocol VLCMediaLibraryItemProtocol`.
pub trait VlcMediaLibraryItemProtocol {
    /// Returns the concrete media library item category used for segment dispatch.
    fn item_kind(&self) -> VlcMediaLibraryItemKind;

    /// Returns the human-readable item title (`displayString`).
    fn display_string(&self) -> &str;
}

/// Concrete media library item descriptor implementing [`VlcMediaLibraryItemProtocol`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryItem {
    /// Concrete item classification.
    pub kind: VlcMediaLibraryItemKind,
    /// Display string of the item.
    pub display_string: String,
}

impl VlcMediaLibraryItem {
    /// Creates a new [`VlcMediaLibraryItem`].
    pub fn new(kind: VlcMediaLibraryItemKind, display_string: impl Into<String>) -> Self {
        Self {
            kind,
            display_string: display_string.into(),
        }
    }
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryItem {
    fn item_kind(&self) -> VlcMediaLibraryItemKind {
        self.kind
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }
}

/// Pure-Rust counterpart of the forward-declared `@class VLCLibraryAbstractSegmentViewController`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryAbstractSegmentViewController {
    /// Objective-C class name associated with the view controller.
    pub controller_class: String,
    /// Segment type that instantiated this controller.
    pub segment_type: VlcLibrarySegmentType,
    /// Whether `presentLibraryViewUsingController:` has presented this controller.
    pub is_presented: bool,
    /// Number of times this controller has been presented.
    pub presented_count: usize,
}

impl VlcLibraryAbstractSegmentViewController {
    /// Creates a new unpresented controller instance for `segment_type`.
    pub fn new(
        controller_class: impl Into<String>,
        segment_type: VlcLibrarySegmentType,
    ) -> Self {
        Self {
            controller_class: controller_class.into(),
            segment_type,
            is_presented: false,
            presented_count: 0,
        }
    }
}

/// Behavioral contract declared by `@interface VLCLibrarySegment : NSTreeNode`.
pub trait LibrarySegment {
    /// Segment identifier (`segmentType`).
    fn segment_type(&self) -> VlcLibrarySegmentType;

    /// Localized display label (`displayString`).
    fn display_string(&self) -> &str;

    /// Optional search bar placeholder (`searchFieldPlaceholder`).
    fn search_field_placeholder(&self) -> Option<&str>;

    /// Sidebar icon (`displayImage`).
    fn display_image(&self) -> &NsImage;

    /// Number of direct child nodes (`childCount`).
    fn child_count(&self) -> isize;

    /// View controller class name (`libraryViewControllerClass`).
    fn library_view_controller_class(&self) -> Option<&str>;

    /// Current persisted view mode (`viewMode`).
    fn view_mode(&self) -> isize;

    /// Updates the persisted view mode (`setViewMode:`).
    fn set_view_mode(&mut self, view_mode: isize);

    /// Toolbar visibility bitmask (`toolbarDisplayFlags`).
    fn toolbar_display_flags(&self) -> usize;

    /// Whether VLC's medialibrary must be active to use this segment (`mediaLibraryRequired`).
    fn media_library_required(&self) -> bool;

    /// Instantiates the segment's view controller (`newLibraryViewController`).
    fn new_library_view_controller(&self) -> Option<VlcLibraryAbstractSegmentViewController>;

    /// Presents the segment's view using `controller` (`presentLibraryViewUsingController:`).
    fn present_library_view_using_controller(
        &self,
        controller: &mut VlcLibraryAbstractSegmentViewController,
    ) -> VlcResult<()>;
}

/// Safe pure-Rust port of `@interface VLCLibrarySegment : NSTreeNode`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibrarySegment {
    segment_type: VlcLibrarySegmentType,
    display_string: String,
    search_field_placeholder: Option<String>,
    display_image: NsImage,
    child_nodes: Vec<VlcLibrarySegment>,
    library_view_controller_class: Option<&'static str>,
    view_mode: isize,
    toolbar_display_flags: usize,
    media_library_required: bool,
}

impl VlcLibrarySegment {
    /// Builds the top-level sidebar segment hierarchy (`+ (NSArray<VLCLibrarySegment*> *)librarySegments`).
    ///
    /// When `should_use_media_library` is `true`, includes the Home and Library sections;
    /// always includes the Explore section (`Browse`, `Streams`).
    pub fn library_segments(should_use_media_library: bool) -> Vec<Self> {
        let mut segments = Vec::new();

        if should_use_media_library {
            let library_types = [
                VlcLibrarySegmentType::Home,
                VlcLibrarySegmentType::Header,
                VlcLibrarySegmentType::Search,
                VlcLibrarySegmentType::Video,
                VlcLibrarySegmentType::Music,
                VlcLibrarySegmentType::Playlists,
                VlcLibrarySegmentType::Favorites,
                VlcLibrarySegmentType::History,
            ];
            for seg_type in library_types {
                if seg_type == VlcLibrarySegmentType::Header {
                    segments.push(Self::header_segment("Library"));
                } else if let Some(seg) = Self::segment_with_segment_type(seg_type) {
                    segments.push(seg);
                }
            }
        }

        segments.push(Self::header_segment("Explore"));
        if let Some(browse) = Self::segment_with_segment_type(VlcLibrarySegmentType::Browse) {
            segments.push(browse);
        }
        if let Some(streams) = Self::segment_with_segment_type(VlcLibrarySegmentType::Streams) {
            segments.push(streams);
        }

        segments
    }

    /// Creates a concrete sidebar header segment (`VLCLibraryHeaderSegment`).
    pub fn header_segment(display_string: impl Into<String>) -> Self {
        Self {
            segment_type: VlcLibrarySegmentType::Header,
            display_string: display_string.into(),
            search_field_placeholder: None,
            display_image: NsImage::default(),
            child_nodes: Vec::new(),
            library_view_controller_class: None,
            view_mode: VLC_LIBRARY_UNSET_VIEW_MODE,
            toolbar_display_flags: 0,
            media_library_required: false,
        }
    }

    /// Creates a bookmarked-location child segment (`VLCLibraryBrowseBookmarkedLocationSubSegmentType`).
    pub fn bookmarked_location_segment(name: impl Into<String>) -> Self {
        Self {
            segment_type: VlcLibrarySegmentType::BrowseBookmarkedLocationSub,
            display_string: name.into(),
            search_field_placeholder: Some("Search this location".to_string()),
            display_image: NsImage::new("folder", Some("Bookmarked location icon")),
            child_nodes: Vec::new(),
            library_view_controller_class: Some("VLCLibraryMediaSourceViewController"),
            view_mode: 0,
            toolbar_display_flags: 0,
            media_library_required: false,
        }
    }

    /// Constructs a [`VlcLibrarySegment`] for the given [`VlcLibrarySegmentType`]
    /// (`+ (instancetype)segmentWithSegmentType:(VLCLibrarySegmentType)segmentType`).
    ///
    /// Returns `None` for sentinels, `Header`, and `BrowseBookmarkedLocationSub` (matching
    /// the upstream `switch` default returning `nil`).
    pub fn segment_with_segment_type(segment_type: VlcLibrarySegmentType) -> Option<Self> {
        let segment = match segment_type {
            VlcLibrarySegmentType::Home => Self {
                segment_type,
                display_string: "Home".to_string(),
                search_field_placeholder: None,
                display_image: NsImage::new("house", Some("Home icon")),
                child_nodes: Vec::new(),
                library_view_controller_class: Some("VLCLibraryHomeViewController"),
                view_mode: 0,
                toolbar_display_flags: 0,
                media_library_required: true,
            },
            VlcLibrarySegmentType::Search => Self {
                segment_type,
                display_string: "Search".to_string(),
                search_field_placeholder: None,
                display_image: NsImage::new("magnifyingglass", Some("Search")),
                child_nodes: Vec::new(),
                library_view_controller_class: Some("VLCLibrarySearchViewController"),
                view_mode: 0,
                toolbar_display_flags: 0,
                media_library_required: true,
            },
            VlcLibrarySegmentType::Favorites => Self {
                segment_type,
                display_string: "Favorites".to_string(),
                search_field_placeholder: Some("Search your favorites".to_string()),
                display_image: NsImage::new("heart", Some("Favorites icon")),
                child_nodes: Vec::new(),
                library_view_controller_class: Some("VLCLibraryFavoritesViewController"),
                view_mode: 0,
                toolbar_display_flags: 0,
                media_library_required: true,
            },
            VlcLibrarySegmentType::History => Self {
                segment_type,
                display_string: "History".to_string(),
                search_field_placeholder: Some("Search your history".to_string()),
                display_image: NsImage::new("clock.arrow.circlepath", Some("History icon")),
                child_nodes: Vec::new(),
                library_view_controller_class: Some("VLCLibraryHistoryViewController"),
                view_mode: 0,
                toolbar_display_flags: 0,
                media_library_required: true,
            },
            VlcLibrarySegmentType::ShowsVideoSub => Self {
                segment_type,
                display_string: "Shows".to_string(),
                search_field_placeholder: Some("Search your shows".to_string()),
                display_image: NsImage::new("tv", Some("Shows icon")),
                child_nodes: Vec::new(),
                library_view_controller_class: Some("VLCLibraryVideoViewController"),
                view_mode: 0,
                toolbar_display_flags: 0,
                media_library_required: true,
            },
            VlcLibrarySegmentType::MoviesVideoSub => Self {
                segment_type,
                display_string: "Movies".to_string(),
                search_field_placeholder: Some("Search your movies".to_string()),
                display_image: NsImage::new("film", Some("Movies icon")),
                child_nodes: Vec::new(),
                library_view_controller_class: Some("VLCLibraryVideoViewController"),
                view_mode: 0,
                toolbar_display_flags: 0,
                media_library_required: true,
            },
            VlcLibrarySegmentType::Video => {
                let mut child_nodes = Vec::with_capacity(2);
                if let Some(shows) =
                    Self::segment_with_segment_type(VlcLibrarySegmentType::ShowsVideoSub)
                {
                    child_nodes.push(shows);
                }
                if let Some(movies) =
                    Self::segment_with_segment_type(VlcLibrarySegmentType::MoviesVideoSub)
                {
                    child_nodes.push(movies);
                }
                Self {
                    segment_type,
                    display_string: "Videos".to_string(),
                    search_field_placeholder: Some("Search your videos".to_string()),
                    display_image: NsImage::new("film.stack", Some("Video icon")),
                    child_nodes,
                    library_view_controller_class: Some("VLCLibraryVideoViewController"),
                    view_mode: 0,
                    toolbar_display_flags: 0,
                    media_library_required: true,
                }
            }
            VlcLibrarySegmentType::ArtistsMusicSub => Self {
                segment_type,
                display_string: "Artists".to_string(),
                search_field_placeholder: Some("Search your artists".to_string()),
                display_image: NsImage::new("music.mic", Some("Music artists icon")),
                child_nodes: Vec::new(),
                library_view_controller_class: Some("VLCLibraryAudioViewController"),
                view_mode: 0,
                toolbar_display_flags: 0,
                media_library_required: true,
            },
            VlcLibrarySegmentType::AlbumsMusicSub => Self {
                segment_type,
                display_string: "Albums".to_string(),
                search_field_placeholder: Some("Search your albums".to_string()),
                display_image: NsImage::new("square.stack", Some("Music albums icon")),
                child_nodes: Vec::new(),
                library_view_controller_class: Some("VLCLibraryAudioViewController"),
                view_mode: 0,
                toolbar_display_flags: 0,
                media_library_required: true,
            },
            VlcLibrarySegmentType::SongsMusicSub => Self {
                segment_type,
                display_string: "Songs".to_string(),
                search_field_placeholder: Some("Search your songs".to_string()),
                display_image: NsImage::new("music.note", Some("Music songs icon")),
                child_nodes: Vec::new(),
                library_view_controller_class: Some("VLCLibraryAudioViewController"),
                view_mode: 0,
                toolbar_display_flags: 0,
                media_library_required: true,
            },
            VlcLibrarySegmentType::GenresMusicSub => Self {
                segment_type,
                display_string: "Genres".to_string(),
                search_field_placeholder: Some("Search your genres".to_string()),
                display_image: NsImage::new("guitars", Some("Music genres icon")),
                child_nodes: Vec::new(),
                library_view_controller_class: Some("VLCLibraryAudioViewController"),
                view_mode: 0,
                toolbar_display_flags: 0,
                media_library_required: true,
            },
            VlcLibrarySegmentType::Music => {
                let mut child_nodes = Vec::with_capacity(4);
                for sub_type in [
                    VlcLibrarySegmentType::ArtistsMusicSub,
                    VlcLibrarySegmentType::AlbumsMusicSub,
                    VlcLibrarySegmentType::SongsMusicSub,
                    VlcLibrarySegmentType::GenresMusicSub,
                ] {
                    if let Some(sub) = Self::segment_with_segment_type(sub_type) {
                        child_nodes.push(sub);
                    }
                }
                Self {
                    segment_type,
                    display_string: "Music".to_string(),
                    search_field_placeholder: Some("Search your music".to_string()),
                    display_image: NsImage::new("music.note", Some("Music icon")),
                    child_nodes,
                    library_view_controller_class: Some("VLCLibraryMusicViewController"),
                    view_mode: VLC_LIBRARY_UNSET_VIEW_MODE,
                    toolbar_display_flags: 0,
                    media_library_required: true,
                }
            }
            VlcLibrarySegmentType::PlaylistsMusicOnlyPlaylistsSub => Self {
                segment_type,
                display_string: "Music playlists".to_string(),
                search_field_placeholder: Some("Search your music playlists".to_string()),
                display_image: NsImage::new("music.note.list", Some("Music playlists icon")),
                child_nodes: Vec::new(),
                library_view_controller_class: Some("VLCLibraryPlaylistViewController"),
                view_mode: 0,
                toolbar_display_flags: 0,
                media_library_required: true,
            },
            VlcLibrarySegmentType::PlaylistsVideoOnlyPlaylistsSub => Self {
                segment_type,
                display_string: "Video playlists".to_string(),
                search_field_placeholder: Some("Search your video playlists".to_string()),
                display_image: NsImage::new("list.and.film", Some("Video playlists icon")),
                child_nodes: Vec::new(),
                library_view_controller_class: Some("VLCLibraryPlaylistViewController"),
                view_mode: 0,
                toolbar_display_flags: 0,
                media_library_required: true,
            },
            VlcLibrarySegmentType::Playlists => {
                let mut child_nodes = Vec::with_capacity(2);
                for sub_type in [
                    VlcLibrarySegmentType::PlaylistsMusicOnlyPlaylistsSub,
                    VlcLibrarySegmentType::PlaylistsVideoOnlyPlaylistsSub,
                ] {
                    if let Some(sub) = Self::segment_with_segment_type(sub_type) {
                        child_nodes.push(sub);
                    }
                }
                Self {
                    segment_type,
                    display_string: "Playlists".to_string(),
                    search_field_placeholder: Some("Search your playlists".to_string()),
                    display_image: NsImage::new("list.triangle", Some("Playlists icon")),
                    child_nodes,
                    library_view_controller_class: Some("VLCLibraryPlaylistViewController"),
                    view_mode: 0,
                    toolbar_display_flags: 0,
                    media_library_required: true,
                }
            }
            VlcLibrarySegmentType::Browse => Self {
                segment_type,
                display_string: "Browse".to_string(),
                search_field_placeholder: Some("Search this location".to_string()),
                display_image: NsImage::new("folder", Some("Browse icon")),
                child_nodes: Vec::new(),
                library_view_controller_class: Some("VLCLibraryMediaSourceViewController"),
                view_mode: 0,
                toolbar_display_flags: 0,
                media_library_required: false,
            },
            VlcLibrarySegmentType::Streams => Self {
                segment_type,
                display_string: "Streams".to_string(),
                search_field_placeholder: Some("Search your streams".to_string()),
                display_image: NsImage::new(
                    "antenna.radiowaves.left.and.right",
                    Some("Streams icon"),
                ),
                child_nodes: Vec::new(),
                library_view_controller_class: Some("VLCLibraryMediaSourceViewController"),
                view_mode: 0,
                toolbar_display_flags: 0,
                media_library_required: false,
            },
            VlcLibrarySegmentType::LowSentinel
            | VlcLibrarySegmentType::Header
            | VlcLibrarySegmentType::BrowseBookmarkedLocationSub
            | VlcLibrarySegmentType::HighSentinel => return None,
        };

        Some(segment)
    }

    /// Checked constructor returning [`VlcError::InvalidArg`] if `segment_type` has no
    /// direct factory mapping.
    pub fn try_with_segment_type(segment_type: VlcLibrarySegmentType) -> VlcResult<Self> {
        Self::segment_with_segment_type(segment_type).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "no standalone VLCLibrarySegment mapping for {segment_type}"
            ))
        })
    }

    /// Resolves the destination segment for a media library item
    /// (`+ (instancetype)segmentForLibraryItem:(id<VLCMediaLibraryItemProtocol>)libraryItem`).
    pub fn segment_for_library_item<T: VlcMediaLibraryItemProtocol + ?Sized>(
        library_item: &T,
    ) -> Option<Self> {
        let seg_type = match library_item.item_kind() {
            VlcMediaLibraryItemKind::Album => VlcLibrarySegmentType::AlbumsMusicSub,
            VlcMediaLibraryItemKind::Artist => VlcLibrarySegmentType::ArtistsMusicSub,
            VlcMediaLibraryItemKind::Genre => VlcLibrarySegmentType::GenresMusicSub,
            VlcMediaLibraryItemKind::AudioMedia => VlcLibrarySegmentType::SongsMusicSub,
            VlcMediaLibraryItemKind::VideoShowEpisode => VlcLibrarySegmentType::ShowsVideoSub,
            VlcMediaLibraryItemKind::VideoMovie => VlcLibrarySegmentType::MoviesVideoSub,
            VlcMediaLibraryItemKind::VideoOther => VlcLibrarySegmentType::Video,
            VlcMediaLibraryItemKind::Other => return None,
        };
        Self::segment_with_segment_type(seg_type)
    }

    /// Returns the segment type (`@property (readonly) VLCLibrarySegmentType segmentType`).
    pub const fn segment_type(&self) -> VlcLibrarySegmentType {
        self.segment_type
    }

    /// Returns the display string (`@property (readonly) NSString *displayString`).
    pub fn display_string(&self) -> &str {
        &self.display_string
    }

    /// Returns the optional search field placeholder (`@property (readonly, nullable) NSString *searchFieldPlaceholder`).
    pub fn search_field_placeholder(&self) -> Option<&str> {
        self.search_field_placeholder.as_deref()
    }

    /// Returns the display image (`@property (readonly) NSImage *displayImage`).
    pub fn display_image(&self) -> &NsImage {
        &self.display_image
    }

    /// Returns the child `NSTreeNode` segments (`childNodes`).
    pub fn child_nodes(&self) -> &[VlcLibrarySegment] {
        &self.child_nodes
    }

    /// Appends a child segment node (e.g. bookmarked locations under `Browse`).
    pub fn add_child_node(&mut self, child: VlcLibrarySegment) {
        self.child_nodes.push(child);
    }

    /// Returns the number of direct child nodes (`@property (readonly) NSInteger childCount`).
    pub fn child_count(&self) -> isize {
        self.child_nodes.len() as isize
    }

    /// Returns the view controller class name (`@property (readonly, nullable) Class libraryViewControllerClass`).
    pub const fn library_view_controller_class(&self) -> Option<&'static str> {
        self.library_view_controller_class
    }

    /// Returns the segment's view mode (`@property (readwrite) NSInteger viewMode`).
    pub const fn view_mode(&self) -> isize {
        self.view_mode
    }

    /// Sets the segment's view mode (`@property (readwrite) NSInteger viewMode`).
    pub fn set_view_mode(&mut self, view_mode: isize) {
        self.view_mode = view_mode;
    }

    /// Returns the toolbar display flags (`@property (readonly) NSUInteger toolbarDisplayFlags`).
    pub const fn toolbar_display_flags(&self) -> usize {
        self.toolbar_display_flags
    }

    /// Returns whether this segment requires the media library (`@property (readonly) BOOL mediaLibraryRequired`).
    pub const fn media_library_required(&self) -> bool {
        self.media_library_required
    }

    /// Overrides the toolbar display flags bitmask and returns `self`.
    pub const fn with_toolbar_display_flags(mut self, flags: usize) -> Self {
        self.toolbar_display_flags = flags;
        self
    }

    /// Instantiates a new view controller for this segment
    /// (`- (nullable VLCLibraryAbstractSegmentViewController *)newLibraryViewController`).
    pub fn new_library_view_controller(&self) -> Option<VlcLibraryAbstractSegmentViewController> {
        self.library_view_controller_class
            .map(|cls| VlcLibraryAbstractSegmentViewController::new(cls, self.segment_type))
    }

    /// Presents the segment's view using `controller`
    /// (`- (void)presentLibraryViewUsingController:(VLCLibraryAbstractSegmentViewController *)controller`).
    pub fn present_library_view_using_controller(
        &self,
        controller: &mut VlcLibraryAbstractSegmentViewController,
    ) -> VlcResult<()> {
        let Some(expected_class) = self.library_view_controller_class else {
            return Err(VlcError::Unsupported(format!(
                "segment {} has no view controller class",
                self.segment_type
            )));
        };

        if controller.controller_class != expected_class {
            return Err(VlcError::InvalidArg(format!(
                "expected controller class {expected_class}, got {}",
                controller.controller_class
            )));
        }

        controller.segment_type = self.segment_type;
        controller.is_presented = true;
        controller.presented_count = controller.presented_count.saturating_add(1);
        Ok(())
    }
}

impl LibrarySegment for VlcLibrarySegment {
    fn segment_type(&self) -> VlcLibrarySegmentType {
        VlcLibrarySegment::segment_type(self)
    }

    fn display_string(&self) -> &str {
        VlcLibrarySegment::display_string(self)
    }

    fn search_field_placeholder(&self) -> Option<&str> {
        VlcLibrarySegment::search_field_placeholder(self)
    }

    fn display_image(&self) -> &NsImage {
        VlcLibrarySegment::display_image(self)
    }

    fn child_count(&self) -> isize {
        VlcLibrarySegment::child_count(self)
    }

    fn library_view_controller_class(&self) -> Option<&str> {
        VlcLibrarySegment::library_view_controller_class(self)
    }

    fn view_mode(&self) -> isize {
        VlcLibrarySegment::view_mode(self)
    }

    fn set_view_mode(&mut self, view_mode: isize) {
        VlcLibrarySegment::set_view_mode(self, view_mode);
    }

    fn toolbar_display_flags(&self) -> usize {
        VlcLibrarySegment::toolbar_display_flags(self)
    }

    fn media_library_required(&self) -> bool {
        VlcLibrarySegment::media_library_required(self)
    }

    fn new_library_view_controller(&self) -> Option<VlcLibraryAbstractSegmentViewController> {
        VlcLibrarySegment::new_library_view_controller(self)
    }

    fn present_library_view_using_controller(
        &self,
        controller: &mut VlcLibraryAbstractSegmentViewController,
    ) -> VlcResult<()> {
        VlcLibrarySegment::present_library_view_using_controller(self, controller)
    }
}

impl fmt::Display for VlcLibrarySegment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VlcLibrarySegment(type={}, label={:?}, children={})",
            self.segment_type,
            self.display_string,
            self.child_nodes.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_window_restoration_enum_values_match_upstream() {
        assert_eq!(
            VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY,
            "VLCLibraryBookmarkedLocations"
        );
        assert_eq!(
            VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED,
            "VLCLibraryBookmarkedLocationsChanged"
        );

        assert_eq!(VlcLibrarySegmentType::LowSentinel.as_raw(), -1);
        assert_eq!(VlcLibrarySegmentType::Home.as_raw(), 0);
        assert_eq!(VlcLibrarySegmentType::PlaylistsVideoOnlyPlaylistsSub.as_raw(), 13);
        // Persisted IDs 14 and 15 belonged to Groups and must remain unassigned.
        assert_eq!(VlcLibrarySegmentType::from_raw(14), None);
        assert_eq!(VlcLibrarySegmentType::from_raw(15), None);
        assert_eq!(VlcLibrarySegmentType::Browse.as_raw(), 16);
        assert_eq!(VlcLibrarySegmentType::Search.as_raw(), 20);
        assert_eq!(VlcLibrarySegmentType::HighSentinel.as_raw(), 21);

        assert!(VlcLibrarySegmentType::LowSentinel.is_sentinel());
        assert!(!VlcLibrarySegmentType::LowSentinel.is_valid_segment());
        assert!(VlcLibrarySegmentType::Browse.is_valid_segment());
        assert_eq!(
            VlcLibrarySegmentType::try_from(16),
            Ok(VlcLibrarySegmentType::Browse)
        );
        assert!(matches!(
            VlcLibrarySegmentType::try_from(14),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn library_segments_hierarchy_respects_media_library_flag() {
        let with_ml = VlcLibrarySegment::library_segments(true);
        assert_eq!(with_ml.len(), 11);
        assert_eq!(with_ml[0].segment_type(), VlcLibrarySegmentType::Home);
        assert_eq!(with_ml[1].display_string(), "Library");
        assert_eq!(with_ml[3].child_count(), 2); // Video -> Shows, Movies
        assert_eq!(with_ml[4].child_count(), 4); // Music -> Artists, Albums, Songs, Genres
        assert_eq!(with_ml[5].child_count(), 2); // Playlists -> Music, Video
        assert_eq!(with_ml[8].display_string(), "Explore");
        assert!(!with_ml[9].media_library_required());

        let without_ml = VlcLibrarySegment::library_segments(false);
        assert_eq!(without_ml.len(), 3);
        assert_eq!(without_ml[0].display_string(), "Explore");
        assert_eq!(without_ml[1].segment_type(), VlcLibrarySegmentType::Browse);
        assert_eq!(without_ml[2].segment_type(), VlcLibrarySegmentType::Streams);
    }

    #[test]
    fn segment_for_library_item_dispatches_to_expected_segments() {
        let cases = [
            (
                VlcMediaLibraryItemKind::Album,
                Some(VlcLibrarySegmentType::AlbumsMusicSub),
            ),
            (
                VlcMediaLibraryItemKind::Artist,
                Some(VlcLibrarySegmentType::ArtistsMusicSub),
            ),
            (
                VlcMediaLibraryItemKind::Genre,
                Some(VlcLibrarySegmentType::GenresMusicSub),
            ),
            (
                VlcMediaLibraryItemKind::AudioMedia,
                Some(VlcLibrarySegmentType::SongsMusicSub),
            ),
            (
                VlcMediaLibraryItemKind::VideoShowEpisode,
                Some(VlcLibrarySegmentType::ShowsVideoSub),
            ),
            (
                VlcMediaLibraryItemKind::VideoMovie,
                Some(VlcLibrarySegmentType::MoviesVideoSub),
            ),
            (
                VlcMediaLibraryItemKind::VideoOther,
                Some(VlcLibrarySegmentType::Video),
            ),
            (VlcMediaLibraryItemKind::Other, None),
        ];

        for (kind, expected) in cases {
            let item = VlcMediaLibraryItem::new(kind, "Sample");
            let seg = VlcLibrarySegment::segment_for_library_item(&item);
            assert_eq!(seg.map(|s| s.segment_type()), expected);
        }
    }

    #[test]
    fn view_controller_creation_presentation_and_view_mode_work() {
        let mut video = VlcLibrarySegment::try_with_segment_type(VlcLibrarySegmentType::Video)
            .expect("Video segment must exist");
        assert_eq!(video.view_mode(), 0);
        video.set_view_mode(2);
        assert_eq!(video.view_mode(), 2);

        let mut controller = video
            .new_library_view_controller()
            .expect("Video segment creates a controller");
        assert_eq!(controller.controller_class, "VLCLibraryVideoViewController");
        assert!(!controller.is_presented);

        video
            .present_library_view_using_controller(&mut controller)
            .expect("matching controller presents cleanly");
        assert!(controller.is_presented);
        assert_eq!(controller.presented_count, 1);

        let streams =
            VlcLibrarySegment::try_with_segment_type(VlcLibrarySegmentType::Streams).unwrap();
        let mismatch = streams.present_library_view_using_controller(&mut controller);
        assert!(matches!(mismatch, Err(VlcError::InvalidArg(_))));

        assert!(VlcLibrarySegment::segment_with_segment_type(
            VlcLibrarySegmentType::Header
        )
        .is_none());
    }
}
