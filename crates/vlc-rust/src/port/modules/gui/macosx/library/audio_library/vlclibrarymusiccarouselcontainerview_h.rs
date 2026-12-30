//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/audio-library/VLCLibraryMusicCarouselContainerView.h`
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Upstream author: Claudio Cambra <developer@claudiocambra.com>
//! Upstream license: GPL-2.0-or-later
//!
//! Declares the music carousel container view interface, item style enum,
//! notification name, and typed pure-Rust equivalents of the Cocoa/MediaLibrary
//! configuration and state contracts used by the macOS audio library UI.

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Notification emitted when the music carousel container updates its loaded items
/// in response to a collection-change notification.
///
/// Mirrors `VLCLibraryMusicCarouselItemsChangedNotification`.
pub const VLCLibraryMusicCarouselItemsChangedNotification: &str =
    "VLCLibraryMusicCarouselItemsChangedNotification";

/// Notification emitted by the underlying music carousel data source after reload.
///
/// Mirrors `VLCLibraryMusicCarouselDataSourceReloaded`.
pub const VLCLibraryMusicCarouselDataSourceReloaded: &str =
    "VLCLibraryMusicCarouselDataSourceReloaded";

/// Default collection view item identifier for artwork-style carousel items.
pub const VLCLibraryCarouselCollectionViewItemIdentifier: &str =
    "VLCLibraryCarouselCollectionViewItemIdentifier";

/// Collection view item identifier for compact-style music carousel items.
pub const VLCLibraryMusicCompactCarouselCollectionViewItemIdentifier: &str =
    "VLCLibraryMusicCompactCarouselCollectionViewItemIdentifier";

/// Visual presentation style for items displayed in `VLCLibraryMusicCarouselContainerView`.
///
/// Mirrors `NS_ENUM(NSUInteger, VLCLibraryMusicCarouselItemStyle)`.
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VLCLibraryMusicCarouselItemStyle {
    /// Standard artwork-focused carousel cards.
    #[default]
    Artwork = 0,
    /// Compact horizontal list/row carousel cards.
    Compact = 1,
}

impl TryFrom<usize> for VLCLibraryMusicCarouselItemStyle {
    type Error = VlcError;

    fn try_from(value: usize) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Artwork),
            1 => Ok(Self::Compact),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid VLCLibraryMusicCarouselItemStyle discriminant: {value}"
            ))),
        }
    }
}

impl fmt::Display for VLCLibraryMusicCarouselItemStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Artwork => f.write_str("artwork"),
            Self::Compact => f.write_str("compact"),
        }
    }
}

/// Library navigation segment identifiers mirroring `VLCLibrarySegmentType`
/// from `modules/gui/macosx/library/VLCLibrarySegment.h`.
#[repr(isize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VLCLibrarySegmentType {
    LowSentinelSegment = -1,
    #[default]
    HomeSegmentType = 0,
    FavoritesSegmentType = 1,
    HeaderSegmentType = 2,
    VideoSegmentType = 3,
    ShowsVideoSubSegmentType = 4,
    MoviesVideoSubSegmentType = 5,
    MusicSegmentType = 6,
    ArtistsMusicSubSegmentType = 7,
    AlbumsMusicSubSegmentType = 8,
    SongsMusicSubSegmentType = 9,
    GenresMusicSubSegmentType = 10,
    PlaylistsSegmentType = 11,
    PlaylistsMusicOnlyPlaylistsSubSegmentType = 12,
    PlaylistsVideoOnlyPlaylistsSubSegmentType = 13,
    // Persisted segment IDs 14 and 15 belonged to Groups upstream.
    BrowseSegmentType = 16,
    BrowseBookmarkedLocationSubSegmentType = 17,
    StreamsSegmentType = 18,
    HistorySegmentType = 19,
    SearchSegmentType = 20,
    HighSentinelSegment = 21,
}

impl VLCLibrarySegmentType {
    /// Returns `true` when this segment can be opened by clicking the carousel header.
    pub const fn is_navigable(self) -> bool {
        !matches!(self, Self::LowSentinelSegment | Self::HighSentinelSegment)
    }
}

/// Media library parent group categories mirroring `VLCMediaLibraryParentGroupType`
/// from `modules/gui/macosx/library/VLCLibraryDataTypes.h`.
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VLCMediaLibraryParentGroupType {
    #[default]
    Unknown = 0,
    Album = 1,
    Artist = 2,
    Show = 3,
    Genre = 4,
    Group = 5,
    Folder = 6,
    Playlist = 7,
    AudioLibrary = 8,
    RecentAudios = 9,
    RecentVideos = 10,
    VideoLibrary = 11,
    RecentlyAddedVideos = 12,
    RecentlyAddedAudios = 13,
    FavoriteAudios = 14,
    MostPlayedAudios = 15,
    AllFavorites = 16,
}

/// Pure-Rust representation of a media library item rendered inside the music carousel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCLibraryMusicCarouselItem {
    pub library_id: i64,
    pub title: String,
    pub subtitle: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl VLCLibraryMusicCarouselItem {
    /// Creates a carousel item with explicit library identifier, display strings, and duration.
    pub fn new(
        library_id: i64,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        duration: VlcTick,
    ) -> Self {
        Self {
            library_id,
            title: title.into(),
            subtitle: subtitle.into(),
            duration,
            meta: VlcMeta::new(),
        }
    }
}

/// Snapshot of audio library collections passed to a `VLCLibraryMusicCarouselItemsProvider`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VLCLibraryMusicCarouselModel {
    pub recent_audios: Vec<VLCLibraryMusicCarouselItem>,
    pub recently_added_audios: Vec<VLCLibraryMusicCarouselItem>,
    pub favorite_audios: Vec<VLCLibraryMusicCarouselItem>,
    pub most_played_audios: Vec<VLCLibraryMusicCarouselItem>,
    pub cache_ready: bool,
}

/// Callback type mirroring `VLCLibraryMusicCarouselItemsProvider`.
///
/// Returning `None` keeps existing items visible while the underlying model cache
/// finishes loading. Returning `Some(Vec::new())` clears the carousel and marks it empty.
pub type VLCLibraryMusicCarouselItemsProvider = Arc<
    dyn Fn(&VLCLibraryMusicCarouselModel) -> Option<Vec<VLCLibraryMusicCarouselItem>>
        + Send
        + Sync,
>;

/// Pure-Rust port of `@interface VLCLibraryMusicCarouselContainerView`.
///
/// Note: Upstream marks `init`, `initWithFrame:`, and `initWithCoder:` as
/// `NS_UNAVAILABLE`, so `Default` is intentionally not implemented.
pub struct VLCLibraryMusicCarouselContainerView {
    title: String,
    parent_type: VLCMediaLibraryParentGroupType,
    library_segment: VLCLibrarySegmentType,
    items_provider: VLCLibraryMusicCarouselItemsProvider,
    reset_notifications: Vec<String>,
    number_of_rows: usize,
    maximum_compact_rows: usize,
    item_style: VLCLibraryMusicCarouselItemStyle,
    item_identifier: &'static str,
    has_loaded_items: bool,
    hidden: bool,
    navigable: bool,
    items: Vec<VLCLibraryMusicCarouselItem>,
}

impl fmt::Debug for VLCLibraryMusicCarouselContainerView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VLCLibraryMusicCarouselContainerView")
            .field("title", &self.title)
            .field("parent_type", &self.parent_type)
            .field("library_segment", &self.library_segment)
            .field("reset_notifications", &self.reset_notifications)
            .field("number_of_rows", &self.number_of_rows)
            .field("maximum_compact_rows", &self.maximum_compact_rows)
            .field("item_style", &self.item_style)
            .field("item_identifier", &self.item_identifier)
            .field("has_loaded_items", &self.has_loaded_items)
            .field("hidden", &self.hidden)
            .field("navigable", &self.navigable)
            .field("item_count", &self.items.len())
            .finish()
    }
}

impl VLCLibraryMusicCarouselContainerView {
    /// Mirrors `-initWithTitle:parentType:librarySegment:itemsProvider:resetNotifications:`.
    ///
    /// Defaults to `number_of_rows = 1` and `VLCLibraryMusicCarouselItemStyle::Artwork`.
    pub fn init_with_title(
        title: impl Into<String>,
        parent_type: VLCMediaLibraryParentGroupType,
        library_segment: VLCLibrarySegmentType,
        items_provider: VLCLibraryMusicCarouselItemsProvider,
        reset_notifications: Vec<String>,
    ) -> Self {
        Self::init_with_title_and_rows(
            title,
            parent_type,
            library_segment,
            items_provider,
            reset_notifications,
            1,
        )
    }

    /// Mirrors `-initWithTitle:parentType:librarySegment:itemsProvider:resetNotifications:numberOfRows:`.
    ///
    /// Defaults to `VLCLibraryMusicCarouselItemStyle::Artwork`.
    pub fn init_with_title_and_rows(
        title: impl Into<String>,
        parent_type: VLCMediaLibraryParentGroupType,
        library_segment: VLCLibrarySegmentType,
        items_provider: VLCLibraryMusicCarouselItemsProvider,
        reset_notifications: Vec<String>,
        number_of_rows: usize,
    ) -> Self {
        Self::init_with_title_rows_and_style(
            title,
            parent_type,
            library_segment,
            items_provider,
            reset_notifications,
            number_of_rows,
            VLCLibraryMusicCarouselItemStyle::Artwork,
        )
    }

    /// Designated initializer mirroring
    /// `-initWithTitle:parentType:librarySegment:itemsProvider:resetNotifications:numberOfRows:itemStyle:`.
    pub fn init_with_title_rows_and_style(
        title: impl Into<String>,
        parent_type: VLCMediaLibraryParentGroupType,
        library_segment: VLCLibrarySegmentType,
        items_provider: VLCLibraryMusicCarouselItemsProvider,
        reset_notifications: Vec<String>,
        number_of_rows: usize,
        item_style: VLCLibraryMusicCarouselItemStyle,
    ) -> Self {
        let (maximum_compact_rows, item_identifier) = match item_style {
            VLCLibraryMusicCarouselItemStyle::Artwork => {
                (0, VLCLibraryCarouselCollectionViewItemIdentifier)
            }
            VLCLibraryMusicCarouselItemStyle::Compact => (
                number_of_rows,
                VLCLibraryMusicCompactCarouselCollectionViewItemIdentifier,
            ),
        };

        Self {
            title: title.into(),
            parent_type,
            library_segment,
            items_provider,
            reset_notifications,
            number_of_rows,
            maximum_compact_rows,
            item_style,
            item_identifier,
            has_loaded_items: false,
            hidden: true,
            navigable: library_segment != VLCLibrarySegmentType::LowSentinelSegment,
            items: Vec::new(),
        }
    }

    /// Mirrors `@property (readonly) BOOL hasLoadedItems;`.
    pub const fn has_loaded_items(&self) -> bool {
        self.has_loaded_items
    }

    /// Returns the section header title configured for this carousel container.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns the media library parent group type used by the data source.
    pub const fn parent_type(&self) -> VLCMediaLibraryParentGroupType {
        self.parent_type
    }

    /// Returns the target library segment opened when navigating from the header.
    pub const fn library_segment(&self) -> VLCLibrarySegmentType {
        self.library_segment
    }

    /// Returns the notification names that trigger a data source reset/reload.
    pub fn reset_notifications(&self) -> &[String] {
        &self.reset_notifications
    }

    /// Returns the active number of carousel rows.
    pub const fn number_of_rows(&self) -> usize {
        self.number_of_rows
    }

    /// Returns the configured item presentation style.
    pub const fn item_style(&self) -> VLCLibraryMusicCarouselItemStyle {
        self.item_style
    }

    /// Returns the collection view item reuse identifier selected for `item_style`.
    pub const fn item_identifier(&self) -> &'static str {
        self.item_identifier
    }

    /// Returns whether the container view is currently hidden (true when `item_count == 0`).
    pub const fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// Returns whether the section header navigation action is enabled.
    pub const fn is_navigable(&self) -> bool {
        self.navigable
    }

    /// Returns the notification name observed for collection updates.
    pub const fn displayed_collection_changed_notification(&self) -> &'static str {
        VLCLibraryMusicCarouselDataSourceReloaded
    }

    /// Returns the currently displayed carousel items.
    pub fn items(&self) -> &[VLCLibraryMusicCarouselItem] {
        &self.items
    }

    /// Evaluates the configured `items_provider` against `model` and updates container state.
    ///
    /// Returns `Some(VLCLibraryMusicCarouselItemsChangedNotification)` when items were
    /// updated, or `None` when the provider returned `None` to keep current items visible.
    pub fn reload_items(&mut self, model: &VLCLibraryMusicCarouselModel) -> Option<&'static str> {
        let fetched = (self.items_provider)(model)?;
        self.items = fetched;
        self.displayed_collection_changed(self.items.len(), true)
    }

    /// Updates row count, visibility, and loaded flag after a collection change.
    ///
    /// Returns `Some(VLCLibraryMusicCarouselItemsChangedNotification)` when
    /// `from_notification` is `true`.
    pub fn displayed_collection_changed(
        &mut self,
        item_count: usize,
        from_notification: bool,
    ) -> Option<&'static str> {
        if self.maximum_compact_rows > 0 {
            let clamped = item_count.min(self.maximum_compact_rows).max(1);
            if self.number_of_rows != clamped {
                self.number_of_rows = clamped;
            }
        }
        self.hidden = item_count == 0;
        if from_notification {
            self.has_loaded_items = true;
            Some(VLCLibraryMusicCarouselItemsChangedNotification)
        } else {
            None
        }
    }

    /// Resolves the destination segment when the user activates the header action.
    ///
    /// Returns `Err(VlcError::InvalidArg)` when `library_segment` is
    /// `VLCLibrarySegmentType::LowSentinelSegment` or non-navigable.
    pub fn open_library(&self) -> VlcResult<VLCLibrarySegmentType> {
        if self.library_segment == VLCLibrarySegmentType::LowSentinelSegment
            || !self.library_segment.is_navigable()
        {
            return Err(VlcError::InvalidArg(
                "cannot open library for sentinel segment".to_string(),
            ));
        }
        Ok(self.library_segment)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_item(id: i64, title: &str) -> VLCLibraryMusicCarouselItem {
        VLCLibraryMusicCarouselItem::new(id, title, "Artist", vlc_tick_from_sec(180))
    }

    #[test]
    fn item_style_and_notification_constants() {
        assert_eq!(
            VLCLibraryMusicCarouselItemsChangedNotification,
            "VLCLibraryMusicCarouselItemsChangedNotification"
        );
        assert_eq!(VLCLibraryMusicCarouselItemStyle::Artwork as usize, 0);
        assert_eq!(VLCLibraryMusicCarouselItemStyle::Compact as usize, 1);
        assert_eq!(
            VLCLibraryMusicCarouselItemStyle::try_from(0),
            Ok(VLCLibraryMusicCarouselItemStyle::Artwork)
        );
        assert_eq!(
            VLCLibraryMusicCarouselItemStyle::try_from(1),
            Ok(VLCLibraryMusicCarouselItemStyle::Compact)
        );
        assert!(VLCLibraryMusicCarouselItemStyle::try_from(2).is_err());
    }

    #[test]
    fn designated_and_convenience_initializers_match_defaults() {
        let provider: VLCLibraryMusicCarouselItemsProvider = Arc::new(|_| Some(Vec::new()));
        let default_view = VLCLibraryMusicCarouselContainerView::init_with_title(
            "Recent",
            VLCMediaLibraryParentGroupType::RecentAudios,
            VLCLibrarySegmentType::AlbumsMusicSubSegmentType,
            Arc::clone(&provider),
            vec!["Reset".to_string()],
        );
        assert_eq!(default_view.number_of_rows(), 1);
        assert_eq!(
            default_view.item_style(),
            VLCLibraryMusicCarouselItemStyle::Artwork
        );
        assert_eq!(
            default_view.item_identifier(),
            VLCLibraryCarouselCollectionViewItemIdentifier
        );
        assert!(!default_view.has_loaded_items());
        assert!(default_view.is_hidden());
        assert!(default_view.is_navigable());

        let compact_view = VLCLibraryMusicCarouselContainerView::init_with_title_rows_and_style(
            "Most Played",
            VLCMediaLibraryParentGroupType::MostPlayedAudios,
            VLCLibrarySegmentType::SongsMusicSubSegmentType,
            provider,
            Vec::new(),
            3,
            VLCLibraryMusicCarouselItemStyle::Compact,
        );
        assert_eq!(compact_view.number_of_rows(), 3);
        assert_eq!(
            compact_view.item_style(),
            VLCLibraryMusicCarouselItemStyle::Compact
        );
        assert_eq!(
            compact_view.item_identifier(),
            VLCLibraryMusicCompactCarouselCollectionViewItemIdentifier
        );
    }

    #[test]
    fn compact_row_clamping_and_reload_transitions() {
        let provider: VLCLibraryMusicCarouselItemsProvider = Arc::new(|model| {
            if !model.cache_ready {
                None
            } else {
                Some(model.recent_audios.clone())
            }
        });

        let mut view = VLCLibraryMusicCarouselContainerView::init_with_title_rows_and_style(
            "Compact Carousel",
            VLCMediaLibraryParentGroupType::RecentAudios,
            VLCLibrarySegmentType::MusicSegmentType,
            provider,
            Vec::new(),
            3,
            VLCLibraryMusicCarouselItemStyle::Compact,
        );

        let mut model = VLCLibraryMusicCarouselModel {
            recent_audios: vec![sample_item(1, "Track 1")],
            cache_ready: false,
            ..VLCLibraryMusicCarouselModel::default()
        };
        assert_eq!(view.reload_items(&model), None);
        assert!(!view.has_loaded_items());
        assert!(view.is_hidden());

        model.cache_ready = true;
        model.recent_audios = vec![sample_item(1, "Track 1"), sample_item(2, "Track 2")];
        assert_eq!(
            view.reload_items(&model),
            Some(VLCLibraryMusicCarouselItemsChangedNotification)
        );
        assert!(view.has_loaded_items());
        assert!(!view.is_hidden());
        assert_eq!(view.number_of_rows(), 2);

        model.recent_audios.clear();
        assert_eq!(
            view.reload_items(&model),
            Some(VLCLibraryMusicCarouselItemsChangedNotification)
        );
        assert!(view.is_hidden());
        assert_eq!(view.number_of_rows(), 1);
    }

    #[test]
    fn navigation_sentinel_guard() {
        let provider: VLCLibraryMusicCarouselItemsProvider = Arc::new(|_| None);
        let sentinel_view = VLCLibraryMusicCarouselContainerView::init_with_title_and_rows(
            "No Link",
            VLCMediaLibraryParentGroupType::AudioLibrary,
            VLCLibrarySegmentType::LowSentinelSegment,
            Arc::clone(&provider),
            Vec::new(),
            2,
        );
        assert!(!sentinel_view.is_navigable());
        assert!(sentinel_view.open_library().is_err());

        let albums_view = VLCLibraryMusicCarouselContainerView::init_with_title(
            "Albums",
            VLCMediaLibraryParentGroupType::Album,
            VLCLibrarySegmentType::AlbumsMusicSubSegmentType,
            provider,
            Vec::new(),
        );
        assert_eq!(
            albums_view.open_library(),
            Ok(VLCLibrarySegmentType::AlbumsMusicSubSegmentType)
        );
    }
}
