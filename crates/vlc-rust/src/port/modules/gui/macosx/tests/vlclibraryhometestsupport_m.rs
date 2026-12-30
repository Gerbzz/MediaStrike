//! Pure-Rust port of `modules/gui/macosx/tests/VLCLibraryHomeTestSupport.m` from `videolan/vlc`.
//!
//! Upstream source: `modules/gui/macosx/tests/VLCLibraryHomeTestSupport.m`
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Author: Claudio Cambra <developer@claudiocambra.com>
//! License: GPL-2.0-or-later (compatible with upstream VLC macOS GUI test support)
//!
//! Provides stubbed Home media-service test dependencies (`VLCLibraryCarouselCollectionViewItem`,
//! `VLCLibraryRepresentedItem`, and shared collection-view/bookmark identifiers) so Home Browse
//! tests can inspect represented items and parent context while guarding against unexpected
//! playback, menu, carousel view-loading, or filesystem actions.

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Sentinel matching Foundation's `NSNotFound` (`NSIntegerMax`).
pub const NS_NOT_FOUND: isize = isize::MAX;

/// Shared carousel collection view item identifier.
///
/// Upstream: `VLCLibraryCarouselCollectionViewItemIdentifier`
pub const VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCarouselCollectionViewItemIdentifier";

/// UserDefaults key for bookmarked locations.
///
/// Upstream: `VLCLibraryBookmarkedLocationsKey`
pub const VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY: &str = "VLCLibraryBookmarkedLocations";

/// Notification name emitted when bookmarked locations change.
///
/// Upstream: `VLCLibraryBookmarkedLocationsChanged`
pub const VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED: &str = "VLCLibraryBookmarkedLocationsChanged";

/// Supplementary detail view kind for audio groups.
///
/// Upstream: `VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewKind`
pub const VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewIdentifier";

/// Supplementary detail view kind for media item lists.
///
/// Upstream: `VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewKind`
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewIdentifier";

/// Supplementary detail view kind for individual media items.
///
/// Upstream: `VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind`
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier";

/// Parent group classification mirrored from `VLCMediaLibraryParentGroupType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum VlcMediaLibraryParentGroupType {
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

/// Placeholder input event passed to `open_context_menu`, corresponding to `NSEvent`.
#[derive(Debug, Clone, Copy, Default, Eq, PartialEq)]
pub struct VlcEvent {
    pub timestamp_ticks: VlcTick,
}

/// Protocol for locally manipulable library items (`VLCLocallyManipulableItemProtocol`).
pub trait VlcLocallyManipulableItem {
    fn reveal_in_finder(&self) -> VlcResult<()>;
    fn move_to_trash(&self) -> VlcResult<()>;
}

/// Common trait expected for media library items (`VLCMediaLibraryItemProtocol`).
pub trait VlcMediaLibraryItem: VlcLocallyManipulableItem + fmt::Debug + Send + Sync {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
}

/// Lightweight media item record corresponding to `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub display_string: String,
    pub mrl: String,
}

impl VlcMediaLibraryMediaItem {
    /// Creates a new media item stub with the given library ID, display string, and MRL.
    pub fn new(
        library_id: i64,
        display_string: impl Into<String>,
        mrl: impl Into<String>,
    ) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            mrl: mrl.into(),
        }
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryMediaItem {
    fn reveal_in_finder(&self) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "reveal_in_finder is disabled in Home test support".to_string(),
        ))
    }

    fn move_to_trash(&self) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "move_to_trash is disabled in Home test support".to_string(),
        ))
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryMediaItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }
}

/// Test-guard implementation of `VLCLibraryCarouselCollectionViewItem`.
///
/// The shared carousel registers its media item even when Browse supplies all displayed cards.
/// This test support stub rejects unexpected view loading, activation, and context-menu
/// requests with explicit errors matching the upstream `NSInternalInconsistencyException` guards.
#[derive(Debug, Clone, Default)]
pub struct VlcLibraryCarouselCollectionViewItem {
    pub represented_item: Option<VlcLibraryRepresentedItem>,
}

impl VlcLibraryCarouselCollectionViewItem {
    /// Creates a new carousel collection view item test stub.
    pub fn new() -> Self {
        Self::default()
    }

    /// Rejects unexpected carousel view loading in Home Browse tests.
    pub fn load_view(&mut self) -> VlcResult<()> {
        Err(VlcError::Generic(
            "Home Browse tests unexpectedly loaded a media carousel item".to_string(),
        ))
    }

    /// Rejects unexpected carousel item activation in Home Browse tests.
    pub fn play_represented_item(&self) -> VlcResult<()> {
        Err(VlcError::Generic(
            "Home Browse tests unexpectedly activated a media carousel item".to_string(),
        ))
    }

    /// Rejects unexpected carousel context-menu opening in Home Browse tests.
    pub fn open_context_menu(&self, _event: Option<&VlcEvent>) -> VlcResult<()> {
        Err(VlcError::Generic(
            "Home Browse tests unexpectedly requested a media carousel menu".to_string(),
        ))
    }
}

/// Test-guard implementation of `VLCLibraryRepresentedItem`.
///
/// Stores the represented item, parent group type, optional parent item, and parent position
/// while returning an empty parent media array and rejecting playback or filesystem actions.
#[derive(Debug, Clone)]
pub struct VlcLibraryRepresentedItem {
    item: Arc<dyn VlcMediaLibraryItem>,
    parent_type: VlcMediaLibraryParentGroupType,
    parent_item: Option<Arc<dyn VlcMediaLibraryItem>>,
    item_index_in_parent: isize,
    position_in_parent: isize,
}

impl VlcLibraryRepresentedItem {
    /// Initializes a represented item with `parent_item = None` and `position_in_parent = NS_NOT_FOUND`.
    ///
    /// Upstream: `-initWithItem:parentType:`
    pub fn init_with_item(
        item: Arc<dyn VlcMediaLibraryItem>,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Self {
        Self::init_with_item_and_parent(item, parent_type, None, NS_NOT_FOUND)
    }

    /// Initializes a represented item with explicit parent item and position in parent.
    /// `item_index_in_parent` is initialized to `NS_NOT_FOUND`.
    ///
    /// Upstream: `-initWithItem:parentType:parentItem:positionInParent:`
    pub fn init_with_item_and_parent(
        item: Arc<dyn VlcMediaLibraryItem>,
        parent_type: VlcMediaLibraryParentGroupType,
        parent_item: Option<Arc<dyn VlcMediaLibraryItem>>,
        position_in_parent: isize,
    ) -> Self {
        Self {
            item,
            parent_type,
            parent_item,
            item_index_in_parent: NS_NOT_FOUND,
            position_in_parent,
        }
    }

    /// Returns the represented media library item.
    pub fn item(&self) -> &Arc<dyn VlcMediaLibraryItem> {
        &self.item
    }

    /// Returns the parent group type.
    pub fn parent_type(&self) -> VlcMediaLibraryParentGroupType {
        self.parent_type
    }

    /// Returns the optional explicit parent item.
    pub fn parent_item(&self) -> Option<&Arc<dyn VlcMediaLibraryItem>> {
        self.parent_item.as_ref()
    }

    /// Returns `item_index_in_parent` (always initialized to `NS_NOT_FOUND`).
    pub fn item_index_in_parent(&self) -> isize {
        self.item_index_in_parent
    }

    /// Returns `position_in_parent`.
    pub fn position_in_parent(&self) -> isize {
        self.position_in_parent
    }

    /// Returns an empty array of parent media items (`@[]` in upstream).
    ///
    /// Upstream: `-parentMediaArray`
    pub fn parent_media_array(&self) -> Vec<VlcMediaLibraryMediaItem> {
        Vec::new()
    }

    /// Rejects unexpected playback initiation in Home tests.
    ///
    /// Upstream: `-play`
    pub fn play(&self) -> VlcResult<()> {
        Err(VlcError::Generic(
            "Home tests unexpectedly started media playback".to_string(),
        ))
    }

    /// Rejects unexpected queueing in Home tests.
    ///
    /// Upstream: `-queue`
    pub fn queue(&self) -> VlcResult<()> {
        Err(VlcError::Generic(
            "Home tests unexpectedly queued media".to_string(),
        ))
    }

    /// Rejects unexpected Finder reveal in Home tests.
    ///
    /// Upstream: `-revealInFinder`
    pub fn reveal_in_finder(&self) -> VlcResult<()> {
        Err(VlcError::Generic(
            "Home tests unexpectedly revealed media".to_string(),
        ))
    }

    /// Rejects unexpected trash operation in Home tests.
    ///
    /// Upstream: `-moveToTrash`
    pub fn move_to_trash(&self) -> VlcResult<()> {
        Err(VlcError::Generic(
            "Home tests unexpectedly trashed media".to_string(),
        ))
    }
}

impl VlcLocallyManipulableItem for VlcLibraryRepresentedItem {
    fn reveal_in_finder(&self) -> VlcResult<()> {
        VlcLibraryRepresentedItem::reveal_in_finder(self)
    }

    fn move_to_trash(&self) -> VlcResult<()> {
        VlcLibraryRepresentedItem::move_to_trash(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_match_upstream_constants() {
        assert_eq!(
            VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER,
            "VLCLibraryCarouselCollectionViewItemIdentifier"
        );
        assert_eq!(
            VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY,
            "VLCLibraryBookmarkedLocations"
        );
        assert_eq!(
            VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED,
            "VLCLibraryBookmarkedLocationsChanged"
        );
        assert_eq!(
            VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND,
            "VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewIdentifier"
        );
        assert_eq!(
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND,
            "VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewIdentifier"
        );
        assert_eq!(
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND,
            "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier"
        );
    }

    #[test]
    fn carousel_item_guards_reject_unexpected_calls() {
        let mut carousel = VlcLibraryCarouselCollectionViewItem::new();
        assert!(carousel.represented_item.is_none());

        assert_eq!(
            carousel.load_view(),
            Err(VlcError::Generic(
                "Home Browse tests unexpectedly loaded a media carousel item".to_string()
            ))
        );
        assert_eq!(
            carousel.play_represented_item(),
            Err(VlcError::Generic(
                "Home Browse tests unexpectedly activated a media carousel item".to_string()
            ))
        );
        let event = VlcEvent {
            timestamp_ticks: vlc_tick_from_ms(10),
        };
        assert_eq!(
            carousel.open_context_menu(Some(&event)),
            Err(VlcError::Generic(
                "Home Browse tests unexpectedly requested a media carousel menu".to_string()
            ))
        );
    }

    #[test]
    fn represented_item_initializers_preserve_context_and_defaults() {
        let media = Arc::new(VlcMediaLibraryMediaItem::new(
            42,
            "Sample Track",
            "file:///tmp/sample.mp3",
        ));
        let simple = VlcLibraryRepresentedItem::init_with_item(
            media.clone(),
            VlcMediaLibraryParentGroupType::RecentVideos,
        );
        assert_eq!(simple.item().library_id(), 42);
        assert_eq!(simple.item().display_string(), "Sample Track");
        assert_eq!(
            simple.parent_type(),
            VlcMediaLibraryParentGroupType::RecentVideos
        );
        assert!(simple.parent_item().is_none());
        assert_eq!(simple.position_in_parent(), NS_NOT_FOUND);
        assert_eq!(simple.item_index_in_parent(), NS_NOT_FOUND);
        assert!(simple.parent_media_array().is_empty());

        let parent = Arc::new(VlcMediaLibraryMediaItem::new(
            7,
            "Favorites Playlist",
            "vlc://playlist/7",
        ));
        let with_parent = VlcLibraryRepresentedItem::init_with_item_and_parent(
            media,
            VlcMediaLibraryParentGroupType::Playlist,
            Some(parent),
            3,
        );
        assert_eq!(
            with_parent.parent_type(),
            VlcMediaLibraryParentGroupType::Playlist
        );
        assert_eq!(with_parent.parent_item().map(|p| p.library_id()), Some(7));
        assert_eq!(with_parent.position_in_parent(), 3);
        assert_eq!(with_parent.item_index_in_parent(), NS_NOT_FOUND);
    }

    #[test]
    fn represented_item_action_guards_reject_playback_and_fs_actions() {
        let media = Arc::new(VlcMediaLibraryMediaItem::new(1, "Clip", "file:///clip.mp4"));
        let rep = VlcLibraryRepresentedItem::init_with_item(
            media,
            VlcMediaLibraryParentGroupType::VideoLibrary,
        );

        assert_eq!(
            rep.play(),
            Err(VlcError::Generic(
                "Home tests unexpectedly started media playback".to_string()
            ))
        );
        assert_eq!(
            rep.queue(),
            Err(VlcError::Generic(
                "Home tests unexpectedly queued media".to_string()
            ))
        );
        assert_eq!(
            rep.reveal_in_finder(),
            Err(VlcError::Generic(
                "Home tests unexpectedly revealed media".to_string()
            ))
        );
        assert_eq!(
            rep.move_to_trash(),
            Err(VlcError::Generic(
                "Home tests unexpectedly trashed media".to_string()
            ))
        );

        let manipulable: &dyn VlcLocallyManipulableItem = &rep;
        assert!(manipulable.reveal_in_finder().is_err());
        assert!(manipulable.move_to_trash().is_err());
    }
}
