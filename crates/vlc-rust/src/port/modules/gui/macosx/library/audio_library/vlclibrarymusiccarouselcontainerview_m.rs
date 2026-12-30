//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/audio-library/VLCLibraryMusicCarouselContainerView.m`
//! (and its paired header `VLCLibraryMusicCarouselContainerView.h`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2026 VLC authors and VideoLAN (Claudio Cambra).
//! Licensed under the GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`), compatible with MediaStrike's upstream VLC
//! `LGPL-2.1-or-later` / `GPL-2.0-or-later` provenance.

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Notification posted when a music carousel's loaded items change
/// (`VLCLibraryMusicCarouselItemsChangedNotification`).
pub const VLC_LIBRARY_MUSIC_CAROUSEL_ITEMS_CHANGED_NOTIFICATION: &str =
    "VLCLibraryMusicCarouselItemsChangedNotification";

/// Notification name emitted by `VLCLibraryMusicCarouselDataSource` when reloaded
/// (`VLCLibraryMusicCarouselDataSourceReloaded`).
pub const VLC_LIBRARY_MUSIC_CAROUSEL_DATA_SOURCE_RELOADED: &str =
    "VLCLibraryMusicCarouselDataSourceReloaded";

/// Default artwork carousel collection view item identifier
/// (`VLCLibraryCarouselCollectionViewItemIdentifier`).
pub const VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCarouselCollectionViewItemIdentifier";

/// Compact music carousel collection view item identifier
/// (`VLCLibraryMusicCompactCarouselCollectionViewItemIdentifier`).
pub const VLC_LIBRARY_MUSIC_COMPACT_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryMusicCompactCarouselCollectionViewItemIdentifier";

/// Default number of rows when constructed via the convenience initializer.
pub const DEFAULT_CAROUSEL_ROWS: usize = 1;

/// 2D size mirroring macOS `NSSize` / `CGSize`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CarouselSize {
    pub width: f64,
    pub height: f64,
}

impl CarouselSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Static item size returned by `+[VLCLibraryMusicCompactCarouselCollectionViewItem itemSize]`.
pub const COMPACT_CAROUSEL_ITEM_SIZE: CarouselSize = CarouselSize::new(220.0, 54.0);

/// Display style for items inside `VlcLibraryMusicCarouselContainerView`
/// (`VLCLibraryMusicCarouselItemStyle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryMusicCarouselItemStyle {
    #[default]
    Artwork,
    Compact,
}

/// Sidebar library segment identifiers (`VLCLibrarySegmentType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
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
    PlaylistsMusicOnlySub = 12,
    PlaylistsVideoOnlySub = 13,
    Browse = 16,
    BrowseBookmarkedLocationSub = 17,
    Streams = 18,
    History = 19,
    Search = 20,
    HighSentinel = 21,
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

/// Callback block type mirroring `VLCLibraryMusicCarouselItemsProvider`.
///
/// Returning `None` preserves existing items while a model cache loads;
/// returning `Some(vec)` replaces the displayed items (possibly empty).
#[derive(Clone)]
pub struct VlcLibraryMusicCarouselItemsProvider {
    callback: Arc<dyn Fn() -> Option<Vec<String>> + Send + Sync>,
}

impl VlcLibraryMusicCarouselItemsProvider {
    pub fn new<F>(f: F) -> Self
    where
        F: Fn() -> Option<Vec<String>> + Send + Sync + 'static,
    {
        Self {
            callback: Arc::new(f),
        }
    }

    pub fn fetch(&self) -> Option<Vec<String>> {
        (self.callback)()
    }
}

impl Default for VlcLibraryMusicCarouselItemsProvider {
    fn default() -> Self {
        Self::new(|| Some(Vec::new()))
    }
}

impl fmt::Debug for VlcLibraryMusicCarouselItemsProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("VlcLibraryMusicCarouselItemsProvider(<fn>)")
    }
}

/// Data source state mirroring `VLCLibraryMusicCarouselDataSource`.
#[derive(Debug, Clone)]
pub struct VlcLibraryMusicCarouselDataSource {
    pub parent_type: VlcMediaLibraryParentGroupType,
    pub items_provider: VlcLibraryMusicCarouselItemsProvider,
    pub reset_notifications: Vec<String>,
    pub item_identifier: String,
    pub collection_view_attached: bool,
}

impl VlcLibraryMusicCarouselDataSource {
    pub fn new(
        parent_type: VlcMediaLibraryParentGroupType,
        items_provider: VlcLibraryMusicCarouselItemsProvider,
        reset_notifications: Vec<String>,
        item_identifier: impl Into<String>,
    ) -> Self {
        Self {
            parent_type,
            items_provider,
            reset_notifications,
            item_identifier: item_identifier.into(),
            collection_view_attached: false,
        }
    }
}

/// Header view state (`VLCLibraryHomeViewSectionHeaderView`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct CarouselHeaderView {
    pub title: String,
    pub navigable: bool,
    pub item_count: usize,
}

/// Collection view delegate settings (`VLCLibraryCollectionViewDelegate`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CarouselCollectionViewDelegate {
    pub static_item_size: Option<CarouselSize>,
}

/// Collection view state (`VLCLibraryCarouselView`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct CarouselCollectionView {
    pub registered_identifiers: Vec<String>,
    pub has_data_source: bool,
}

impl CarouselCollectionView {
    pub fn register_item_identifier(&mut self, identifier: impl Into<String>) {
        let id = identifier.into();
        if !self.registered_identifiers.iter().any(|existing| existing == &id) {
            self.registered_identifiers.push(id);
        }
    }
}

/// Lightweight notification payload mirroring `NSNotification`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CarouselNotification {
    pub name: String,
}

impl CarouselNotification {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

/// Navigation sidebar target mirroring `VLCLibraryWindowNavigationSidebarViewController`.
pub trait LibraryNavigationSidebar {
    fn select_segment(&mut self, segment: VlcLibrarySegmentType);
}

/// In-memory navigation sidebar recorder for callers and tests.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct RecordingNavigationSidebar {
    pub selected_segments: Vec<VlcLibrarySegmentType>,
}

impl RecordingNavigationSidebar {
    pub fn current_segment(&self) -> Option<VlcLibrarySegmentType> {
        self.selected_segments.last().copied()
    }
}

impl LibraryNavigationSidebar for RecordingNavigationSidebar {
    fn select_segment(&mut self, segment: VlcLibrarySegmentType) {
        self.selected_segments.push(segment);
    }
}

/// Pure-Rust representation of `VLCLibraryMusicCarouselContainerView`.
#[derive(Debug, Clone)]
pub struct VlcLibraryMusicCarouselContainerView {
    library_segment: VlcLibrarySegmentType,
    maximum_compact_rows: usize,
    has_loaded_items: bool,
    pub header_view: CarouselHeaderView,
    pub collection_view: CarouselCollectionView,
    pub collection_view_delegate: CarouselCollectionViewDelegate,
    pub hidden: bool,
    pub number_of_rows: usize,
    pub item_height: Option<f64>,
    pub data_source: VlcLibraryMusicCarouselDataSource,
    pub posted_notifications: Vec<CarouselNotification>,
}

impl VlcLibraryMusicCarouselContainerView {
    /// Mirrors `initWithTitle:parentType:librarySegment:itemsProvider:resetNotifications:`
    /// with `numberOfRows = 1`.
    pub fn new(
        title: impl Into<String>,
        parent_type: VlcMediaLibraryParentGroupType,
        library_segment: VlcLibrarySegmentType,
        items_provider: VlcLibraryMusicCarouselItemsProvider,
        reset_notifications: Vec<String>,
    ) -> Self {
        Self::with_number_of_rows(
            title,
            parent_type,
            library_segment,
            items_provider,
            reset_notifications,
            DEFAULT_CAROUSEL_ROWS,
        )
    }

    /// Mirrors `initWithTitle:parentType:librarySegment:itemsProvider:resetNotifications:numberOfRows:`
    /// with `itemStyle = VLCLibraryMusicCarouselItemStyleArtwork`.
    pub fn with_number_of_rows(
        title: impl Into<String>,
        parent_type: VlcMediaLibraryParentGroupType,
        library_segment: VlcLibrarySegmentType,
        items_provider: VlcLibraryMusicCarouselItemsProvider,
        reset_notifications: Vec<String>,
        number_of_rows: usize,
    ) -> Self {
        Self::with_item_style(
            title,
            parent_type,
            library_segment,
            items_provider,
            reset_notifications,
            number_of_rows,
            VlcLibraryMusicCarouselItemStyle::Artwork,
        )
    }

    /// Mirrors `initWithTitle:parentType:librarySegment:itemsProvider:resetNotifications:numberOfRows:itemStyle:`.
    pub fn with_item_style(
        title: impl Into<String>,
        parent_type: VlcMediaLibraryParentGroupType,
        library_segment: VlcLibrarySegmentType,
        items_provider: VlcLibraryMusicCarouselItemsProvider,
        reset_notifications: Vec<String>,
        number_of_rows: usize,
        item_style: VlcLibraryMusicCarouselItemStyle,
    ) -> Self {
        let mut header_view = CarouselHeaderView {
            title: title.into(),
            navigable: library_segment != VlcLibrarySegmentType::LowSentinel,
            item_count: 0,
        };
        let mut collection_view = CarouselCollectionView::default();
        let mut collection_view_delegate = CarouselCollectionViewDelegate::default();
        let mut maximum_compact_rows = 0usize;
        let mut item_height = None;

        let mut item_identifier = VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER;
        if item_style == VlcLibraryMusicCarouselItemStyle::Compact {
            maximum_compact_rows = number_of_rows;
            item_identifier = VLC_LIBRARY_MUSIC_COMPACT_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER;
            collection_view.register_item_identifier(item_identifier);
            let item_size = COMPACT_CAROUSEL_ITEM_SIZE;
            collection_view_delegate.static_item_size = Some(item_size);
            item_height = Some(item_size.height);
        }

        let mut data_source = VlcLibraryMusicCarouselDataSource::new(
            parent_type,
            items_provider,
            reset_notifications,
            item_identifier,
        );
        data_source.collection_view_attached = true;
        collection_view.has_data_source = true;
        header_view.item_count = 0;

        Self {
            library_segment,
            maximum_compact_rows,
            has_loaded_items: false,
            header_view,
            collection_view,
            collection_view_delegate,
            hidden: true,
            number_of_rows,
            item_height,
            data_source,
            posted_notifications: Vec::new(),
        }
    }

    pub fn has_loaded_items(&self) -> bool {
        self.has_loaded_items
    }

    pub fn library_segment(&self) -> VlcLibrarySegmentType {
        self.library_segment
    }

    pub fn maximum_compact_rows(&self) -> usize {
        self.maximum_compact_rows
    }

    /// Mirrors `-[VLCLibraryMusicCarouselContainerView displayedCollectionChangedNotification]`.
    pub fn displayed_collection_changed_notification(&self) -> &'static str {
        VLC_LIBRARY_MUSIC_CAROUSEL_DATA_SOURCE_RELOADED
    }

    /// Mirrors `-[VLCLibraryMusicCarouselContainerView displayedCollectionChanged:]`.
    pub fn displayed_collection_changed(&mut self, notification: Option<&CarouselNotification>) {
        let item_count = self.header_view.item_count;
        if self.maximum_compact_rows > 0 {
            let clamped_rows = item_count.min(self.maximum_compact_rows).max(1);
            if self.number_of_rows != clamped_rows {
                self.number_of_rows = clamped_rows;
            }
        }
        self.hidden = item_count == 0;
        if notification.is_some() {
            self.has_loaded_items = true;
            self.posted_notifications.push(CarouselNotification::new(
                VLC_LIBRARY_MUSIC_CAROUSEL_ITEMS_CHANGED_NOTIFICATION,
            ));
        }
    }

    /// Mirrors `-[VLCLibraryMusicCarouselContainerView openLibrary:]`.
    pub fn open_library(&self, navigation_controller: &mut dyn LibraryNavigationSidebar) {
        if self.library_segment == VlcLibrarySegmentType::LowSentinel {
            return;
        }
        navigation_controller.select_segment(self.library_segment);
    }

    /// Checked variant returning a `VlcResult` when navigation is blocked on the sentinel segment.
    pub fn try_open_library(
        &self,
        navigation_controller: &mut dyn LibraryNavigationSidebar,
    ) -> VlcResult<()> {
        if self.library_segment == VlcLibrarySegmentType::LowSentinel {
            return Err(VlcError::InvalidArg(
                "cannot navigate to LowSentinel library segment".to_string(),
            ));
        }
        navigation_controller.select_segment(self.library_segment);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_artwork_initializer_sets_expected_state() {
        let provider = VlcLibraryMusicCarouselItemsProvider::new(|| Some(vec!["Album A".into()]));
        let view = VlcLibraryMusicCarouselContainerView::new(
            "Albums",
            VlcMediaLibraryParentGroupType::Album,
            VlcLibrarySegmentType::AlbumsMusicSub,
            provider,
            vec!["CacheReset".into()],
        );

        assert_eq!(view.header_view.title, "Albums");
        assert!(view.header_view.navigable);
        assert!(view.hidden);
        assert!(!view.has_loaded_items());
        assert_eq!(view.number_of_rows, 1);
        assert_eq!(view.maximum_compact_rows(), 0);
        assert_eq!(view.item_height, None);
        assert_eq!(
            view.data_source.item_identifier,
            VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER
        );
        assert!(view.data_source.collection_view_attached);
        assert!(view.collection_view.has_data_source);
        assert_eq!(
            view.displayed_collection_changed_notification(),
            VLC_LIBRARY_MUSIC_CAROUSEL_DATA_SOURCE_RELOADED
        );
    }

    #[test]
    fn compact_style_registers_compact_item_and_static_size() {
        let view = VlcLibraryMusicCarouselContainerView::with_item_style(
            "Recent Songs",
            VlcMediaLibraryParentGroupType::RecentAudios,
            VlcLibrarySegmentType::SongsMusicSub,
            VlcLibraryMusicCarouselItemsProvider::default(),
            Vec::new(),
            3,
            VlcLibraryMusicCarouselItemStyle::Compact,
        );

        assert_eq!(view.maximum_compact_rows(), 3);
        assert_eq!(view.number_of_rows, 3);
        assert_eq!(
            view.data_source.item_identifier,
            VLC_LIBRARY_MUSIC_COMPACT_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER
        );
        assert_eq!(
            view.collection_view.registered_identifiers,
            vec![VLC_LIBRARY_MUSIC_COMPACT_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER.to_string()]
        );
        assert_eq!(
            view.collection_view_delegate.static_item_size,
            Some(COMPACT_CAROUSEL_ITEM_SIZE)
        );
        assert_eq!(view.item_height, Some(54.0));
    }

    #[test]
    fn displayed_collection_changed_clamps_compact_rows_and_emits_notification() {
        let mut view = VlcLibraryMusicCarouselContainerView::with_item_style(
            "Favorites",
            VlcMediaLibraryParentGroupType::FavoriteAudios,
            VlcLibrarySegmentType::Favorites,
            VlcLibraryMusicCarouselItemsProvider::default(),
            Vec::new(),
            3,
            VlcLibraryMusicCarouselItemStyle::Compact,
        );

        view.header_view.item_count = 0;
        view.displayed_collection_changed(None);
        assert!(view.hidden);
        assert_eq!(view.number_of_rows, 1);
        assert!(!view.has_loaded_items());
        assert!(view.posted_notifications.is_empty());

        view.header_view.item_count = 2;
        let reload = CarouselNotification::new(VLC_LIBRARY_MUSIC_CAROUSEL_DATA_SOURCE_RELOADED);
        view.displayed_collection_changed(Some(&reload));
        assert!(!view.hidden);
        assert_eq!(view.number_of_rows, 2);
        assert!(view.has_loaded_items());
        assert_eq!(
            view.posted_notifications,
            vec![CarouselNotification::new(
                VLC_LIBRARY_MUSIC_CAROUSEL_ITEMS_CHANGED_NOTIFICATION
            )]
        );

        view.header_view.item_count = 12;
        view.displayed_collection_changed(Some(&reload));
        assert_eq!(view.number_of_rows, 3);
        assert_eq!(view.posted_notifications.len(), 2);
    }

    #[test]
    fn open_library_skips_low_sentinel_and_selects_valid_segment() {
        let mut sidebar = RecordingNavigationSidebar::default();

        let sentinel_view = VlcLibraryMusicCarouselContainerView::new(
            "Unnavigable",
            VlcMediaLibraryParentGroupType::AudioLibrary,
            VlcLibrarySegmentType::LowSentinel,
            VlcLibraryMusicCarouselItemsProvider::default(),
            Vec::new(),
        );
        assert!(!sentinel_view.header_view.navigable);
        sentinel_view.open_library(&mut sidebar);
        assert!(sidebar.selected_segments.is_empty());
        assert!(sentinel_view.try_open_library(&mut sidebar).is_err());

        let artists_view = VlcLibraryMusicCarouselContainerView::new(
            "Artists",
            VlcMediaLibraryParentGroupType::Artist,
            VlcLibrarySegmentType::ArtistsMusicSub,
            VlcLibraryMusicCarouselItemsProvider::default(),
            Vec::new(),
        );
        assert!(artists_view.header_view.navigable);
        assert!(artists_view.try_open_library(&mut sidebar).is_ok());
        assert_eq!(
            sidebar.current_segment(),
            Some(VlcLibrarySegmentType::ArtistsMusicSub)
        );
    }
}
