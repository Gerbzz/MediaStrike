//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/audio-library/VLCLibraryMusicViewController.m`
//! (and its paired header `VLCLibraryMusicViewController.h`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Licensed under the GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`), compatible with MediaStrike's upstream VLC
//! `LGPL-2.1-or-later` / `GPL-2.0-or-later` provenance.

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Placeholder width/height constraint constant (`149.` pt) used in
/// `-[VLCLibraryMusicViewController initWithLibraryWindow:]`.
pub const PLACEHOLDER_IMAGE_VIEW_SIZE_PT: f64 = 149.0;

/// Spacing & dimension constants mirrored from `VLCUIUnits`.
pub const UI_UNIT_LARGE_SPACING: f64 = 16.0;
pub const UI_UNIT_MEDIUM_SPACING: f64 = 8.0;
pub const UI_UNIT_LIBRARY_WINDOW_CONTROLS_BAR_HEIGHT: f64 = 48.0;

/// Placeholder image name mirrored from `NSImage.VLCPlaceholderMusicImage`.
pub const VLC_PLACEHOLDER_MUSIC_IMAGE: &str = "VLCPlaceholderMusicImage";

/// Localized empty-music placeholder message.
pub const MUSIC_PLACEHOLDER_MESSAGE: &str =
    "Your music will appear here.\nGo to the Browse section to add music you love.";

/// Notification posted when a music carousel's loaded items change
/// (`VLCLibraryMusicCarouselItemsChangedNotification`).
pub const VLC_LIBRARY_MUSIC_CAROUSEL_ITEMS_CHANGED_NOTIFICATION: &str =
    "VLCLibraryMusicCarouselItemsChangedNotification";

/// Library model reset/update/delete notification names observed by music carousels.
pub const VLC_LIBRARY_MODEL_RECENTLY_ADDED_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentlyAddedAudioMediaListReset";
pub const VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentAudioMediaListReset";
pub const VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelRecentAudioMediaItemUpdated";
pub const VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelRecentAudioMediaItemDeleted";
pub const VLC_LIBRARY_MODEL_FAVORITE_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelFavoriteAudioMediaListReset";
pub const VLC_LIBRARY_MODEL_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelMediaItemUpdated";
pub const VLC_LIBRARY_MODEL_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelMediaItemDeleted";
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelAudioMediaListReset";
pub const VLC_LIBRARY_MODEL_PLAYLIST_ADDED: &str =
    "VLCLibraryModelPlaylistAdded";
pub const VLC_LIBRARY_MODEL_PLAYLIST_UPDATED: &str =
    "VLCLibraryModelPlaylistUpdated";
pub const VLC_LIBRARY_MODEL_PLAYLIST_DELETED: &str =
    "VLCLibraryModelPlaylistDeleted";
pub const VLC_LIBRARY_MODEL_GENRE_LIST_RESET: &str =
    "VLCLibraryModelGenreListReset";
pub const VLC_LIBRARY_MODEL_GENRE_UPDATED: &str =
    "VLCLibraryModelGenreUpdated";
pub const VLC_LIBRARY_MODEL_GENRE_DELETED: &str =
    "VLCLibraryModelGenreDeleted";
pub const NS_CONTROL_TEXT_DID_CHANGE_NOTIFICATION: &str =
    "NSControlTextDidChangeNotification";

/// Audio search provider identifiers mirrored from `VLCLibrarySearchProvider.audioProviders`.
pub const AUDIO_SEARCH_PROVIDER_NAMES: [&str; 4] = [
    "Artists",
    "Albums",
    "Songs",
    "Genres",
];

/// Playlist type enum mirroring `enum vlc_ml_playlist_type_t` (`VLC_ML_PLAYLIST_TYPE_AUDIO_ONLY`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlPlaylistType {
    All,
    Audio,
    Video,
    AudioOnly,
    VideoOnly,
}

/// Media library parent group categories (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown,
    Album,
    Artist,
    Show,
    Genre,
    Group,
    Folder,
    Playlist,
    AudioLibrary,
    RecentAudios,
    RecentVideos,
    VideoLibrary,
    RecentlyAddedVideos,
    RecentlyAddedAudios,
    FavoriteAudios,
    MostPlayedAudios,
    AllFavorites,
}

/// Sidebar library segment identifiers (`VLCLibrarySegmentType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(isize)]
pub enum VlcLibrarySegmentType {
    #[default]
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
    PlaylistsMusicOnlySub = 12,
    PlaylistsVideoOnlySub = 13,
    Browse = 16,
    BrowseBookmarkedLocationSub = 17,
    Streams = 18,
    History = 19,
    Search = 20,
    HighSentinel = 21,
}

/// Carousel item presentation style (`VLCLibraryMusicCarouselItemStyle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryMusicCarouselItemStyle {
    #[default]
    Artwork,
    Compact,
}

/// Edge insets mirroring `NSEdgeInsets`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct EdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl EdgeInsets {
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }

    /// Mirrors `+[VLCUIUnits libraryViewScrollViewContentInsets]`.
    pub fn library_view_scroll_view_content_insets(safe_top_inset: f64) -> Self {
        let controls_bar_padding = UI_UNIT_LARGE_SPACING * 2.0;
        Self::new(
            UI_UNIT_MEDIUM_SPACING + safe_top_inset,
            UI_UNIT_MEDIUM_SPACING,
            UI_UNIT_LIBRARY_WINDOW_CONTROLS_BAR_HEIGHT + controls_bar_padding,
            UI_UNIT_MEDIUM_SPACING,
        )
    }

    /// Mirrors `+[VLCUIUnits libraryViewScrollViewScrollerInsets]`.
    pub fn library_view_scroll_view_scroller_insets(safe_top_inset: f64) -> Self {
        let content = Self::library_view_scroll_view_content_insets(safe_top_inset);
        Self::new(
            -content.top + safe_top_inset,
            -content.left,
            -content.bottom,
            -content.right,
        )
    }
}

/// Auto Layout anchor attribute mirrored from `NSLayoutConstraint`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LayoutAttribute {
    Width,
    Height,
    Top,
    Bottom,
    Leading,
    Trailing,
}

/// Auto Layout constraint record mirrored from `NSLayoutConstraint`.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutConstraint {
    pub first_view: String,
    pub first_attribute: LayoutAttribute,
    pub second_view: Option<String>,
    pub second_attribute: Option<LayoutAttribute>,
    pub constant: f64,
    pub active: bool,
}

impl LayoutConstraint {
    pub fn equal_to_constant(
        view: impl Into<String>,
        attribute: LayoutAttribute,
        constant: f64,
    ) -> Self {
        Self {
            first_view: view.into(),
            first_attribute: attribute,
            second_view: None,
            second_attribute: None,
            constant,
            active: false,
        }
    }

    pub fn equal_to_anchor(
        first_view: impl Into<String>,
        first_attribute: LayoutAttribute,
        second_view: impl Into<String>,
        second_attribute: LayoutAttribute,
        constant: f64,
        active: bool,
    ) -> Self {
        Self {
            first_view: first_view.into(),
            first_attribute,
            second_view: Some(second_view.into()),
            second_attribute: Some(second_attribute),
            constant,
            active,
        }
    }
}

/// Stack view orientation mirrored from `NSUserInterfaceLayoutOrientation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum StackOrientation {
    Horizontal,
    Vertical,
}

/// Stack view distribution mirrored from `NSStackViewDistribution`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum StackDistribution {
    GravityAreas,
    Fill,
    FillEqually,
    FillProportionally,
    EqualSpacing,
    EqualCentering,
}

/// Scroll view border type mirrored from `NSBorderType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ScrollViewBorderType {
    NoBorder,
    LineBorder,
    BezelBorder,
    GrooveBorder,
}

/// Lightweight notification descriptor mirrored from `NSNotificationCenter` observer registration.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NotificationObserver {
    pub name: String,
    pub selector: String,
    pub object_tag: Option<String>,
}

/// Lightweight notification payload mirrored from `NSNotification`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Notification {
    pub name: String,
    pub object_tag: Option<String>,
}

impl Notification {
    pub fn new(name: impl Into<String>, object_tag: Option<String>) -> Self {
        Self {
            name: name.into(),
            object_tag,
        }
    }
}

/// Read-only snapshot of `VLCLibraryModel` lists queried by the music carousels.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcLibraryModelSnapshot {
    pub recently_added_audio_media: Vec<String>,
    pub recent_audio_media: Vec<String>,
    pub favorite_audio_media: Vec<String>,
    pub most_played_audio_media: Vec<String>,
    pub audio_only_playlists: Option<Vec<String>>,
    pub genres: Vec<String>,
}

impl VlcLibraryModelSnapshot {
    pub fn list_of_playlists_of_type(&self, playlist_type: VlcMlPlaylistType) -> Option<&[String]> {
        match playlist_type {
            VlcMlPlaylistType::AudioOnly => self.audio_only_playlists.as_deref(),
            _ => None,
        }
    }
}

/// Callback closure mirroring `VLCLibraryMusicCarouselItemsProvider`.
#[derive(Clone)]
pub struct CarouselItemsProvider {
    callback: Arc<dyn Fn(&VlcLibraryModelSnapshot) -> Vec<String> + Send + Sync>,
}

impl CarouselItemsProvider {
    pub fn new<F>(f: F) -> Self
    where
        F: Fn(&VlcLibraryModelSnapshot) -> Vec<String> + Send + Sync + 'static,
    {
        Self {
            callback: Arc::new(f),
        }
    }

    pub fn fetch(&self, model: &VlcLibraryModelSnapshot) -> Vec<String> {
        (self.callback)(model)
    }
}

impl fmt::Debug for CarouselItemsProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CarouselItemsProvider(<fn>)")
    }
}

/// Pure-Rust representation of `VLCLibraryMusicCarouselContainerView` as driven by
/// `VLCLibraryMusicViewController`.
#[derive(Debug, Clone)]
pub struct MusicCarouselEntry {
    pub title: String,
    pub parent_type: VlcMediaLibraryParentGroupType,
    pub library_segment: VlcLibrarySegmentType,
    pub items_provider: CarouselItemsProvider,
    pub reset_notifications: Vec<String>,
    pub number_of_rows: usize,
    pub item_style: VlcLibraryMusicCarouselItemStyle,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub connected: bool,
    pub has_loaded_items: bool,
    pub hidden: bool,
}

impl MusicCarouselEntry {
    pub fn new(
        title: impl Into<String>,
        parent_type: VlcMediaLibraryParentGroupType,
        library_segment: VlcLibrarySegmentType,
        items_provider: CarouselItemsProvider,
        reset_notifications: Vec<String>,
        number_of_rows: usize,
        item_style: VlcLibraryMusicCarouselItemStyle,
    ) -> Self {
        Self {
            title: title.into(),
            parent_type,
            library_segment,
            items_provider,
            reset_notifications,
            number_of_rows,
            item_style,
            translates_autoresizing_mask_into_constraints: true,
            connected: false,
            has_loaded_items: false,
            hidden: true,
        }
    }

    pub fn connect(&mut self) {
        self.connected = true;
    }

    pub fn disconnect(&mut self) {
        self.connected = false;
    }
}

/// Pure-Rust port of `VLCLibraryMusicDocumentView` (`isFlipped` = `YES`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryMusicDocumentView {
    pub translates_autoresizing_mask_into_constraints: bool,
    pub subviews: Vec<String>,
}

impl Default for VlcLibraryMusicDocumentView {
    fn default() -> Self {
        Self {
            translates_autoresizing_mask_into_constraints: true,
            subviews: Vec::new(),
        }
    }
}

impl VlcLibraryMusicDocumentView {
    /// Port of `-[VLCLibraryMusicDocumentView isFlipped]`.
    pub const fn is_flipped(&self) -> bool {
        true
    }

    pub fn add_subview(&mut self, view_id: impl Into<String>) {
        self.subviews.push(view_id.into());
    }
}

/// Stack view state constructed in `-[VLCLibraryMusicViewController setupScrollView]`.
#[derive(Debug, Clone, PartialEq)]
pub struct MusicStackView {
    pub translates_autoresizing_mask_into_constraints: bool,
    pub orientation: StackOrientation,
    pub alignment: LayoutAttribute,
    pub distribution: StackDistribution,
    pub detaches_hidden_views: bool,
    pub spacing: f64,
    pub arranged_subviews: Vec<String>,
}

impl Default for MusicStackView {
    fn default() -> Self {
        Self {
            translates_autoresizing_mask_into_constraints: true,
            orientation: StackOrientation::Horizontal,
            alignment: LayoutAttribute::Leading,
            distribution: StackDistribution::GravityAreas,
            detaches_hidden_views: false,
            spacing: 0.0,
            arranged_subviews: Vec::new(),
        }
    }
}

/// Scroll view state constructed in `-[VLCLibraryMusicViewController setupScrollView]`.
#[derive(Debug, Clone, PartialEq)]
pub struct MusicScrollView {
    pub translates_autoresizing_mask_into_constraints: bool,
    pub has_horizontal_scroller: bool,
    pub has_vertical_scroller: bool,
    pub autohides_scrollers: bool,
    pub draws_background: bool,
    pub border_type: ScrollViewBorderType,
    pub automatically_adjusts_content_insets: bool,
    pub content_insets: EdgeInsets,
    pub scroller_insets: EdgeInsets,
    pub document_view: VlcLibraryMusicDocumentView,
    pub stack_view: MusicStackView,
}

/// Representation of `VLCLibraryPage` wrapping the music scroll view.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryPage {
    pub view: MusicScrollView,
    pub shows_page_title: bool,
    pub superview_tag: Option<String>,
}

/// Representation of `VLCLibrarySearchViewController` scoped to audio search providers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibrarySearchViewController {
    pub providers: Vec<String>,
    pub presented_in_container: Option<String>,
    pub last_query: Option<String>,
}

impl VlcLibrarySearchViewController {
    pub fn with_audio_providers() -> Self {
        Self {
            providers: AUDIO_SEARCH_PROVIDER_NAMES
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            presented_in_container: None,
            last_query: None,
        }
    }

    pub fn present_in_container(&mut self, container: &str) {
        self.presented_in_container = Some(container.to_string());
    }

    pub fn dismiss_from_container(&mut self) {
        self.presented_in_container = None;
    }

    pub fn search_for_string(&mut self, query: &str) {
        self.last_query = Some(query.to_string());
    }
}

/// Tracks which view is currently mounted inside `libraryTargetView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibraryTargetContent {
    None,
    Placeholder,
    LibraryPage,
    SearchOverlay,
}

/// Window/environment state mirroring the `VLCLibraryWindow` surface used by
/// `VLCLibraryMusicViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryWindowState {
    pub safe_top_inset: f64,
    pub embedded_video_playback_active: bool,
    pub is_music_controller_active: bool,
    pub search_query: String,
    pub library_target_view_tag: String,
    pub target_content: LibraryTargetContent,
    pub library_content_underlaps_navigation_sidebar: bool,
    pub displayed_placeholder: Option<(String, Vec<LayoutConstraint>, String)>,
    pub displayed_page_shows_title: Option<bool>,
    pub segmented_control_updates: usize,
    pub toolbar_display_flags_updates: usize,
}

impl Default for LibraryWindowState {
    fn default() -> Self {
        Self {
            safe_top_inset: 0.0,
            embedded_video_playback_active: false,
            is_music_controller_active: true,
            search_query: String::new(),
            library_target_view_tag: "libraryTargetView".to_string(),
            target_content: LibraryTargetContent::None,
            library_content_underlaps_navigation_sidebar: true,
            displayed_placeholder: None,
            displayed_page_shows_title: None,
            segmented_control_updates: 0,
            toolbar_display_flags_updates: 0,
        }
    }
}

impl LibraryWindowState {
    pub fn display_library_placeholder_view(
        &mut self,
        image_name: &str,
        constraints: Vec<LayoutConstraint>,
        message: &str,
    ) {
        self.displayed_placeholder =
            Some((image_name.to_string(), constraints, message.to_string()));
        self.target_content = LibraryTargetContent::Placeholder;
    }

    pub fn display_library_page(&mut self, page: &mut VlcLibraryPage) {
        page.superview_tag = Some(self.library_target_view_tag.clone());
        self.displayed_page_shows_title = Some(page.shows_page_title);
        self.target_content = LibraryTargetContent::LibraryPage;
    }
}

/// Pure-Rust port of `VLCLibraryMusicViewController`.
#[derive(Debug, Clone)]
pub struct VlcLibraryMusicViewController {
    pub connected: bool,
    pub is_showing_search_overlay: bool,
    pub placeholder_image_view_size_constraints: Vec<LayoutConstraint>,
    pub library_page: VlcLibraryPage,
    pub carousels: Vec<MusicCarouselEntry>,
    pub scroll_view_constraints: Vec<LayoutConstraint>,
    pub carousel_width_constraints: Vec<LayoutConstraint>,
    pub search_view_controller: Option<VlcLibrarySearchViewController>,
    pub observers: Vec<NotificationObserver>,
    pub empty_library_superview_tag: Option<String>,
}

impl VlcLibraryMusicViewController {
    /// Port of `-[VLCLibraryMusicViewController initWithLibraryWindow:]`.
    pub fn new(library_window: &LibraryWindowState) -> Self {
        let placeholder_image_view_size_constraints = vec![
            LayoutConstraint::equal_to_constant(
                "placeholderImageView",
                LayoutAttribute::Width,
                PLACEHOLDER_IMAGE_VIEW_SIZE_PT,
            ),
            LayoutConstraint::equal_to_constant(
                "placeholderImageView",
                LayoutAttribute::Height,
                PLACEHOLDER_IMAGE_VIEW_SIZE_PT,
            ),
        ];

        let mut observers = vec![NotificationObserver {
            name: NS_CONTROL_TEXT_DID_CHANGE_NOTIFICATION.to_string(),
            selector: "librarySearchFieldDidChange:".to_string(),
            object_tag: None,
        }];

        let carousels = Self::build_carousels(&mut observers);
        let (mut library_page, scroll_view_constraints, carousel_width_constraints) =
            Self::build_scroll_view(&carousels, library_window.safe_top_inset);

        // Attach arranged subview width constraints and carousel references consistently.
        let mut attached_carousels = carousels;
        for carousel in &mut attached_carousels {
            carousel.translates_autoresizing_mask_into_constraints = false;
            library_page
                .view
                .stack_view
                .arranged_subviews
                .push(carousel.title.clone());
        }

        Self {
            connected: false,
            is_showing_search_overlay: false,
            placeholder_image_view_size_constraints,
            library_page,
            carousels: attached_carousels,
            scroll_view_constraints,
            carousel_width_constraints,
            search_view_controller: None,
            observers,
            empty_library_superview_tag: None,
        }
    }

    /// Port of `-[VLCLibraryMusicViewController setupCarousels]`.
    fn build_carousels(observers: &mut Vec<NotificationObserver>) -> Vec<MusicCarouselEntry> {
        let carousels = vec![
            MusicCarouselEntry::new(
                "Recently added",
                VlcMediaLibraryParentGroupType::RecentlyAddedAudios,
                VlcLibrarySegmentType::LowSentinel,
                CarouselItemsProvider::new(|model| model.recently_added_audio_media.clone()),
                vec![VLC_LIBRARY_MODEL_RECENTLY_ADDED_AUDIO_MEDIA_LIST_RESET.to_string()],
                2,
                VlcLibraryMusicCarouselItemStyle::Artwork,
            ),
            MusicCarouselEntry::new(
                "Recently played",
                VlcMediaLibraryParentGroupType::RecentAudios,
                VlcLibrarySegmentType::LowSentinel,
                CarouselItemsProvider::new(|model| model.recent_audio_media.clone()),
                vec![
                    VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET.to_string(),
                    VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_UPDATED.to_string(),
                    VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_DELETED.to_string(),
                ],
                1,
                VlcLibraryMusicCarouselItemStyle::Artwork,
            ),
            MusicCarouselEntry::new(
                "Favorites",
                VlcMediaLibraryParentGroupType::FavoriteAudios,
                VlcLibrarySegmentType::LowSentinel,
                CarouselItemsProvider::new(|model| model.favorite_audio_media.clone()),
                vec![
                    VLC_LIBRARY_MODEL_FAVORITE_AUDIO_MEDIA_LIST_RESET.to_string(),
                    VLC_LIBRARY_MODEL_MEDIA_ITEM_UPDATED.to_string(),
                    VLC_LIBRARY_MODEL_MEDIA_ITEM_DELETED.to_string(),
                ],
                3,
                VlcLibraryMusicCarouselItemStyle::Compact,
            ),
            MusicCarouselEntry::new(
                "Most played",
                VlcMediaLibraryParentGroupType::MostPlayedAudios,
                VlcLibrarySegmentType::LowSentinel,
                CarouselItemsProvider::new(|model| model.most_played_audio_media.clone()),
                vec![
                    VLC_LIBRARY_MODEL_AUDIO_MEDIA_LIST_RESET.to_string(),
                    VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET.to_string(),
                    VLC_LIBRARY_MODEL_MEDIA_ITEM_UPDATED.to_string(),
                    VLC_LIBRARY_MODEL_MEDIA_ITEM_DELETED.to_string(),
                ],
                1,
                VlcLibraryMusicCarouselItemStyle::Artwork,
            ),
            MusicCarouselEntry::new(
                "Playlists",
                VlcMediaLibraryParentGroupType::Unknown,
                VlcLibrarySegmentType::PlaylistsMusicOnlySub,
                CarouselItemsProvider::new(|model| {
                    model
                        .list_of_playlists_of_type(VlcMlPlaylistType::AudioOnly)
                        .map(|items| items.to_vec())
                        .unwrap_or_default()
                }),
                vec![
                    VLC_LIBRARY_MODEL_PLAYLIST_ADDED.to_string(),
                    VLC_LIBRARY_MODEL_PLAYLIST_UPDATED.to_string(),
                    VLC_LIBRARY_MODEL_PLAYLIST_DELETED.to_string(),
                ],
                1,
                VlcLibraryMusicCarouselItemStyle::Artwork,
            ),
            MusicCarouselEntry::new(
                "Genres",
                VlcMediaLibraryParentGroupType::Unknown,
                VlcLibrarySegmentType::GenresMusicSub,
                CarouselItemsProvider::new(|model| model.genres.clone()),
                vec![
                    VLC_LIBRARY_MODEL_GENRE_LIST_RESET.to_string(),
                    VLC_LIBRARY_MODEL_GENRE_UPDATED.to_string(),
                    VLC_LIBRARY_MODEL_GENRE_DELETED.to_string(),
                ],
                3,
                VlcLibraryMusicCarouselItemStyle::Compact,
            ),
        ];

        for carousel in &carousels {
            observers.push(NotificationObserver {
                name: VLC_LIBRARY_MUSIC_CAROUSEL_ITEMS_CHANGED_NOTIFICATION.to_string(),
                selector: "carouselItemsChanged:".to_string(),
                object_tag: Some(carousel.title.clone()),
            });
        }

        carousels
    }

    /// Port of `-[VLCLibraryMusicViewController setupScrollView]`.
    fn build_scroll_view(
        carousels: &[MusicCarouselEntry],
        safe_top_inset: f64,
    ) -> (VlcLibraryPage, Vec<LayoutConstraint>, Vec<LayoutConstraint>) {
        let stack_view = MusicStackView {
            translates_autoresizing_mask_into_constraints: false,
            orientation: StackOrientation::Vertical,
            alignment: LayoutAttribute::Leading,
            distribution: StackDistribution::Fill,
            detaches_hidden_views: true,
            spacing: UI_UNIT_LARGE_SPACING,
            arranged_subviews: Vec::new(),
        };

        let mut document_view = VlcLibraryMusicDocumentView {
            translates_autoresizing_mask_into_constraints: false,
            subviews: Vec::new(),
        };
        document_view.add_subview("stackView");

        let mut content_insets = EdgeInsets::library_view_scroll_view_content_insets(safe_top_inset);
        content_insets.left = 0.0;
        content_insets.right = 0.0;

        let mut scroller_insets =
            EdgeInsets::library_view_scroll_view_scroller_insets(safe_top_inset);
        scroller_insets.left = 0.0;
        scroller_insets.right = 0.0;

        let scroll_view = MusicScrollView {
            translates_autoresizing_mask_into_constraints: false,
            has_horizontal_scroller: false,
            has_vertical_scroller: true,
            autohides_scrollers: true,
            draws_background: false,
            border_type: ScrollViewBorderType::NoBorder,
            automatically_adjusts_content_insets: false,
            content_insets,
            scroller_insets,
            document_view,
            stack_view,
        };

        let library_page = VlcLibraryPage {
            view: scroll_view,
            shows_page_title: false,
            superview_tag: None,
        };

        // The carousel scroll views and their arrows extend beyond the row edges.
        let horizontal_padding = 2.0 * UI_UNIT_MEDIUM_SPACING;
        let scroll_view_constraints = vec![
            LayoutConstraint::equal_to_anchor(
                "stackView",
                LayoutAttribute::Top,
                "documentView",
                LayoutAttribute::Top,
                0.0,
                true,
            ),
            LayoutConstraint::equal_to_anchor(
                "stackView",
                LayoutAttribute::Bottom,
                "documentView",
                LayoutAttribute::Bottom,
                0.0,
                true,
            ),
            LayoutConstraint::equal_to_anchor(
                "stackView",
                LayoutAttribute::Leading,
                "documentView",
                LayoutAttribute::Leading,
                horizontal_padding,
                true,
            ),
            LayoutConstraint::equal_to_anchor(
                "stackView",
                LayoutAttribute::Trailing,
                "documentView",
                LayoutAttribute::Trailing,
                -horizontal_padding,
                true,
            ),
            LayoutConstraint::equal_to_anchor(
                "documentView",
                LayoutAttribute::Top,
                "clipView",
                LayoutAttribute::Top,
                0.0,
                true,
            ),
            LayoutConstraint::equal_to_anchor(
                "documentView",
                LayoutAttribute::Leading,
                "clipView",
                LayoutAttribute::Leading,
                0.0,
                true,
            ),
            LayoutConstraint::equal_to_anchor(
                "documentView",
                LayoutAttribute::Trailing,
                "clipView",
                LayoutAttribute::Trailing,
                0.0,
                true,
            ),
        ];

        let carousel_width_constraints = carousels
            .iter()
            .map(|carousel| {
                LayoutConstraint::equal_to_anchor(
                    carousel.title.clone(),
                    LayoutAttribute::Width,
                    "stackView",
                    LayoutAttribute::Width,
                    0.0,
                    true,
                )
            })
            .collect();

        (library_page, scroll_view_constraints, carousel_width_constraints)
    }

    /// Port of `-[VLCLibraryMusicViewController presentMusicView]`.
    pub fn present_music_view(&mut self, library_window: &mut LibraryWindowState) {
        if !self.connected && !library_window.embedded_video_playback_active {
            self.connect();
        }
        self.present_overview(library_window);
    }

    /// Port of `-[VLCLibraryMusicViewController newSearchViewController]`.
    pub fn new_search_view_controller(&self) -> VlcLibrarySearchViewController {
        VlcLibrarySearchViewController::with_audio_providers()
    }

    /// Inherited presentation flow from `-[VLCLibrarySearchOverviewController presentOverview]`.
    pub fn present_overview(&mut self, library_window: &mut LibraryWindowState) {
        let was_showing_search = self.is_showing_search_overlay;
        if !library_window.search_query.is_empty() {
            if self.search_view_controller.is_none() {
                self.search_view_controller = Some(self.new_search_view_controller());
            }
            library_window.library_content_underlaps_navigation_sidebar = false;
            self.library_page.superview_tag = None;
            self.empty_library_superview_tag = None;
            if let Some(search) = self.search_view_controller.as_mut() {
                search.present_in_container(&library_window.library_target_view_tag);
                search.search_for_string(&library_window.search_query);
            }
            self.is_showing_search_overlay = true;
            library_window.target_content = LibraryTargetContent::SearchOverlay;
        } else {
            self.dismiss_search();
            self.present_overview_content(library_window);
        }

        if was_showing_search != self.is_showing_search_overlay {
            library_window.segmented_control_updates += 1;
            library_window.toolbar_display_flags_updates += 1;
        }
    }

    /// Inherited search dismissal from `-[VLCLibrarySearchOverviewController dismissSearch]`.
    pub fn dismiss_search(&mut self) {
        if let Some(search) = self.search_view_controller.as_mut() {
            search.dismiss_from_container();
        }
        self.is_showing_search_overlay = false;
    }

    /// Port of `-[VLCLibraryMusicViewController connect]`.
    pub fn connect(&mut self) {
        self.connected = true;
        for carousel in &mut self.carousels {
            carousel.connect();
        }
    }

    /// Port of `-[VLCLibraryMusicViewController disconnect]`.
    pub fn disconnect(&mut self) {
        self.connected = false;
        self.dismiss_search();
        for carousel in &mut self.carousels {
            carousel.disconnect();
        }
    }

    /// Port of `-[VLCLibraryMusicViewController carouselItemsChanged:]`.
    pub fn carousel_items_changed(
        &mut self,
        _notification: &Notification,
        library_window: &mut LibraryWindowState,
    ) {
        if library_window.is_music_controller_active
            && !library_window.embedded_video_playback_active
            && !self.is_showing_search_overlay
        {
            self.present_overview_content(library_window);
        }
    }

    /// Port of `-[VLCLibraryMusicViewController presentOverviewContent]`.
    pub fn present_overview_content(&mut self, library_window: &mut LibraryWindowState) {
        let mut show_placeholder = true;
        for carousel in &self.carousels {
            if !carousel.has_loaded_items || !carousel.hidden {
                show_placeholder = false;
                break;
            }
        }

        if show_placeholder {
            if self.empty_library_superview_tag.as_deref()
                != Some(library_window.library_target_view_tag.as_str())
            {
                self.library_page.superview_tag = None;
                self.empty_library_superview_tag =
                    Some(library_window.library_target_view_tag.clone());
                library_window.display_library_placeholder_view(
                    VLC_PLACEHOLDER_MUSIC_IMAGE,
                    self.placeholder_image_view_size_constraints.clone(),
                    MUSIC_PLACEHOLDER_MESSAGE,
                );
            }
        } else if self.library_page.superview_tag.as_deref()
            != Some(library_window.library_target_view_tag.as_str())
        {
            self.empty_library_superview_tag = None;
            library_window.display_library_page(&mut self.library_page);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_configures_placeholder_constraints_carousels_and_scroll_view() {
        let window = LibraryWindowState {
            safe_top_inset: 24.0,
            ..LibraryWindowState::default()
        };
        let controller = VlcLibraryMusicViewController::new(&window);

        assert!(!controller.connected);
        assert_eq!(controller.placeholder_image_view_size_constraints.len(), 2);
        assert_eq!(
            controller.placeholder_image_view_size_constraints[0].constant,
            149.0
        );
        assert_eq!(
            controller.placeholder_image_view_size_constraints[1].constant,
            149.0
        );

        assert_eq!(controller.carousels.len(), 6);
        let expected_titles = [
            "Recently added",
            "Recently played",
            "Favorites",
            "Most played",
            "Playlists",
            "Genres",
        ];
        for (carousel, expected_title) in controller.carousels.iter().zip(expected_titles.iter()) {
            assert_eq!(carousel.title, *expected_title);
            assert!(!carousel.translates_autoresizing_mask_into_constraints);
        }

        assert_eq!(controller.carousels[0].number_of_rows, 2);
        assert_eq!(
            controller.carousels[0].parent_type,
            VlcMediaLibraryParentGroupType::RecentlyAddedAudios
        );
        assert_eq!(
            controller.carousels[0].library_segment,
            VlcLibrarySegmentType::LowSentinel
        );
        assert_eq!(controller.carousels[2].number_of_rows, 3);
        assert_eq!(
            controller.carousels[2].item_style,
            VlcLibraryMusicCarouselItemStyle::Compact
        );
        assert_eq!(
            controller.carousels[4].library_segment,
            VlcLibrarySegmentType::PlaylistsMusicOnlySub
        );
        assert_eq!(
            controller.carousels[5].library_segment,
            VlcLibrarySegmentType::GenresMusicSub
        );
        assert_eq!(controller.carousels[5].number_of_rows, 3);
        assert_eq!(
            controller.carousels[5].item_style,
            VlcLibraryMusicCarouselItemStyle::Compact
        );

        let scroll = &controller.library_page.view;
        assert!(!controller.library_page.shows_page_title);
        assert!(scroll.document_view.is_flipped());
        assert!(!scroll.document_view.translates_autoresizing_mask_into_constraints);
        assert!(scroll.has_vertical_scroller);
        assert!(!scroll.has_horizontal_scroller);
        assert!(scroll.autohides_scrollers);
        assert!(!scroll.draws_background);
        assert_eq!(scroll.stack_view.orientation, StackOrientation::Vertical);
        assert_eq!(scroll.stack_view.spacing, 16.0);
        assert_eq!(scroll.stack_view.arranged_subviews.len(), 6);
        assert_eq!(scroll.content_insets, EdgeInsets::new(32.0, 0.0, 80.0, 0.0));
        assert_eq!(
            scroll.scroller_insets,
            EdgeInsets::new(-8.0, 0.0, -80.0, 0.0)
        );
        assert_eq!(controller.scroll_view_constraints.len(), 7);
        assert_eq!(controller.carousel_width_constraints.len(), 6);
        assert_eq!(controller.observers.len(), 7);
    }

    #[test]
    fn present_music_view_connects_and_handles_search_overlay() {
        let mut window = LibraryWindowState::default();
        let mut controller = VlcLibraryMusicViewController::new(&window);

        window.embedded_video_playback_active = true;
        controller.present_music_view(&mut window);
        assert!(!controller.connected);

        window.embedded_video_playback_active = false;
        controller.present_music_view(&mut window);
        assert!(controller.connected);
        assert!(controller.carousels.iter().all(|c| c.connected));
        assert_eq!(window.target_content, LibraryTargetContent::LibraryPage);

        window.search_query = "Miles Davis".to_string();
        controller.present_music_view(&mut window);
        assert!(controller.is_showing_search_overlay);
        assert_eq!(window.target_content, LibraryTargetContent::SearchOverlay);
        assert!(!window.library_content_underlaps_navigation_sidebar);
        assert_eq!(window.segmented_control_updates, 1);
        assert_eq!(window.toolbar_display_flags_updates, 1);
        let search = controller.search_view_controller.as_ref().unwrap();
        assert_eq!(
            search.providers,
            vec!["Artists", "Albums", "Songs", "Genres"]
        );
        assert_eq!(search.last_query.as_deref(), Some("Miles Davis"));

        window.search_query.clear();
        controller.present_music_view(&mut window);
        assert!(!controller.is_showing_search_overlay);
        assert_eq!(window.target_content, LibraryTargetContent::LibraryPage);
        assert_eq!(window.segmented_control_updates, 2);
        assert_eq!(window.toolbar_display_flags_updates, 2);
    }

    #[test]
    fn present_overview_content_switches_between_placeholder_and_library_page() {
        let mut window = LibraryWindowState::default();
        let mut controller = VlcLibraryMusicViewController::new(&window);

        for carousel in &mut controller.carousels {
            carousel.has_loaded_items = true;
            carousel.hidden = true;
        }
        controller.present_overview_content(&mut window);
        assert_eq!(window.target_content, LibraryTargetContent::Placeholder);
        let (image, constraints, message) = window.displayed_placeholder.as_ref().unwrap();
        assert_eq!(image, VLC_PLACEHOLDER_MUSIC_IMAGE);
        assert_eq!(constraints.len(), 2);
        assert_eq!(message, MUSIC_PLACEHOLDER_MESSAGE);

        controller.carousels[2].hidden = false;
        controller.present_overview_content(&mut window);
        assert_eq!(window.target_content, LibraryTargetContent::LibraryPage);
        assert_eq!(window.displayed_page_shows_title, Some(false));
        assert!(controller.empty_library_superview_tag.is_none());
        assert_eq!(
            controller.library_page.superview_tag.as_deref(),
            Some("libraryTargetView")
        );
    }

    #[test]
    fn carousel_items_changed_respects_active_controller_video_and_search_guards() {
        let mut window = LibraryWindowState::default();
        let mut controller = VlcLibraryMusicViewController::new(&window);
        for carousel in &mut controller.carousels {
            carousel.has_loaded_items = true;
            carousel.hidden = true;
        }

        let note = Notification::new(
            VLC_LIBRARY_MUSIC_CAROUSEL_ITEMS_CHANGED_NOTIFICATION,
            Some("Favorites".to_string()),
        );

        window.is_music_controller_active = false;
        controller.carousel_items_changed(&note, &mut window);
        assert_eq!(window.target_content, LibraryTargetContent::None);

        window.is_music_controller_active = true;
        window.embedded_video_playback_active = true;
        controller.carousel_items_changed(&note, &mut window);
        assert_eq!(window.target_content, LibraryTargetContent::None);

        window.embedded_video_playback_active = false;
        controller.is_showing_search_overlay = true;
        controller.carousel_items_changed(&note, &mut window);
        assert_eq!(window.target_content, LibraryTargetContent::None);

        controller.is_showing_search_overlay = false;
        controller.carousel_items_changed(&note, &mut window);
        assert_eq!(window.target_content, LibraryTargetContent::Placeholder);
    }

    #[test]
    fn disconnect_and_items_providers_work_with_library_model_snapshot() {
        let window = LibraryWindowState::default();
        let mut controller = VlcLibraryMusicViewController::new(&window);

        controller.connect();
        assert!(controller.connected);
        assert!(controller.carousels.iter().all(|c| c.connected));

        controller.is_showing_search_overlay = true;
        controller.disconnect();
        assert!(!controller.connected);
        assert!(!controller.is_showing_search_overlay);
        assert!(controller.carousels.iter().all(|c| !c.connected));

        let model = VlcLibraryModelSnapshot {
            recently_added_audio_media: vec!["Track 1".to_string()],
            recent_audio_media: vec!["Track 2".to_string()],
            favorite_audio_media: vec!["Track 3".to_string()],
            most_played_audio_media: vec!["Track 4".to_string()],
            audio_only_playlists: None,
            genres: vec!["Jazz".to_string()],
        };

        assert_eq!(controller.carousels[0].items_provider.fetch(&model), vec!["Track 1"]);
        assert_eq!(controller.carousels[1].items_provider.fetch(&model), vec!["Track 2"]);
        assert_eq!(controller.carousels[2].items_provider.fetch(&model), vec!["Track 3"]);
        assert_eq!(controller.carousels[3].items_provider.fetch(&model), vec!["Track 4"]);
        assert!(controller.carousels[4].items_provider.fetch(&model).is_empty());
        assert_eq!(controller.carousels[5].items_provider.fetch(&model), vec!["Jazz"]);
    }
}
