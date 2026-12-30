//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryCollectionViewDataSource.h`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/library/VLCLibraryCollectionViewDataSource.h` (~52 LOC)
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (upstream macOS interface module; compatible with
//!   VLC's LGPL-2.1-or-later / GPL-2.0-or-later licensing)
//!
//! This module provides the pure-Rust trait and supporting value types corresponding
//! to the Objective-C `@protocol VLCLibraryCollectionViewDataSource`, which extends
//! `NSCollectionViewDataSource` and `VLCLibraryDataSource` for macOS media library
//! collection views.

use std::collections::HashSet;

use crate::prelude::*;

/// Aspect ratio mode for collection view items, mirroring
/// `VLCLibraryCollectionViewItemAspectRatio` from `views/VLCUIUnits.h`.
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CollectionViewItemAspectRatio {
    /// Standard square/poster item aspect ratio (`VLCLibraryCollectionViewItemAspectRatioDefaultItem`).
    #[default]
    DefaultItem = 0,
    /// Widescreen video item aspect ratio (`VLCLibraryCollectionViewItemAspectRatioVideoItem`).
    VideoItem = 1,
}

impl CollectionViewItemAspectRatio {
    /// Converts a raw integer discriminant into a [`CollectionViewItemAspectRatio`].
    pub const fn from_raw(raw: usize) -> Option<Self> {
        match raw {
            0 => Some(Self::DefaultItem),
            1 => Some(Self::VideoItem),
            _ => None,
        }
    }

    /// Returns the numeric discriminant matching the upstream `NSUInteger` enum.
    pub const fn as_raw(self) -> usize {
        self as usize
    }
}

/// Section-and-item coordinate mirroring `NSIndexPath` for `NSCollectionView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct CollectionIndexPath {
    /// Zero-based section index.
    pub section: usize,
    /// Zero-based item index within `section`.
    pub item: usize,
}

impl CollectionIndexPath {
    /// Creates a new [`CollectionIndexPath`] for the given `section` and `item`.
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Lightweight handle representing a target `NSCollectionView` instance.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct CollectionViewRef {
    /// Stable runtime identifier for the collection view.
    pub id: u64,
    /// Optional AppKit accessibility/user-interface identifier string.
    pub identifier: String,
}

impl CollectionViewRef {
    /// Creates a new [`CollectionViewRef`] with a numeric ID and identifier label.
    pub fn new(id: u64, identifier: impl Into<String>) -> Self {
        Self {
            id,
            identifier: identifier.into(),
        }
    }
}

/// Pure-Rust mirror of `@protocol VLCMediaLibraryItemProtocol`.
pub trait MediaLibraryItemProtocol {
    /// Unique persistent identifier of the media library item (`libraryID`).
    fn library_id(&self) -> i64;

    /// Primary display title for collection view presentation (`displayString`).
    fn display_string(&self) -> &str;

    /// Secondary detail text (`detailString`).
    fn detail_string(&self) -> &str {
        ""
    }

    /// Total duration of the item in VLC ticks, or [`VLC_TICK_INVALID`] if unknown.
    fn duration(&self) -> VlcTick {
        VLC_TICK_INVALID
    }
}

/// Pure-Rust representation of `@class VLCLibraryRepresentedItem`, pairing a library
/// item's identity and metadata with its collection view location and aspect ratio.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryRepresentedItem {
    /// Library item identifier.
    pub library_id: i64,
    /// Primary display title.
    pub display_string: String,
    /// Secondary detail label.
    pub detail_string: String,
    /// Duration in VLC ticks (`VLC_TICK_INVALID` when inapplicable).
    pub duration: VlcTick,
    /// Associated metadata fields.
    pub meta: VlcMeta,
    /// Optional index path where the item appears in the collection view.
    pub index_path: Option<CollectionIndexPath>,
    /// Visual aspect ratio hint for layout sizing.
    pub aspect_ratio: CollectionViewItemAspectRatio,
}

impl LibraryRepresentedItem {
    /// Constructs a [`LibraryRepresentedItem`] from any [`MediaLibraryItemProtocol`] implementor.
    pub fn from_library_item<T: MediaLibraryItemProtocol + ?Sized>(
        item: &T,
        index_path: Option<CollectionIndexPath>,
        aspect_ratio: CollectionViewItemAspectRatio,
    ) -> Self {
        Self {
            library_id: item.library_id(),
            display_string: item.display_string().to_owned(),
            detail_string: item.detail_string().to_owned(),
            duration: item.duration(),
            meta: VlcMeta::new(),
            index_path,
            aspect_ratio,
        }
    }
}

/// Base collection view data-source contract mirroring `NSCollectionViewDataSource`.
pub trait CollectionViewDataSource {
    /// Returns the number of sections in `collection_view`.
    fn number_of_sections(&self, _collection_view: &CollectionViewRef) -> usize {
        1
    }

    /// Returns the number of items in `section` of `collection_view`.
    fn number_of_items_in_section(
        &self,
        collection_view: &CollectionViewRef,
        section: usize,
    ) -> usize;
}

/// Base lifecycle protocol mirroring `@protocol VLCLibraryDataSource`
/// (`modules/gui/macosx/library/VLCLibraryDataSource.h`).
pub trait LibraryDataSource {
    /// Optional hook called when the data source connects to its backing model/notifications.
    fn connect(&mut self) {}

    /// Optional hook called when the data source disconnects from its backing model/notifications.
    fn disconnect(&mut self) {}
}

/// Pure-Rust port of `@protocol VLCLibraryCollectionViewDataSource`.
///
/// Mirrors `<NSCollectionViewDataSource, VLCLibraryDataSource>` and declares the
/// supplementary detail view kind, item lookup by index path, reverse index-path
/// lookup by item, batch represented-item construction, reload trigger, and
/// optional per-section item aspect ratio query.
pub trait VlcLibraryCollectionViewDataSource:
    CollectionViewDataSource + LibraryDataSource
{
    /// Concrete media library item type served by this data source.
    type Item: MediaLibraryItemProtocol;

    /// Kind string for the supplementary detail view (`supplementaryDetailViewKind`).
    fn supplementary_detail_view_kind(&self) -> &str;

    /// Resolves the library item at `index_path` for `collection_view`
    /// (`libraryItemAtIndexPath:forCollectionView:`).
    fn library_item_at_index_path(
        &self,
        index_path: CollectionIndexPath,
        collection_view: &CollectionViewRef,
    ) -> VlcResult<&Self::Item>;

    /// Resolves the index path for `library_item`, if present in this data source
    /// (`indexPathForLibraryItem:`).
    fn index_path_for_library_item(&self, library_item: &Self::Item) -> Option<CollectionIndexPath>;

    /// Builds represented items for every valid path in `index_paths` for `collection_view`
    /// (`representedItemsAtIndexPaths:forCollectionView:`).
    fn represented_items_at_index_paths(
        &self,
        index_paths: &HashSet<CollectionIndexPath>,
        collection_view: &CollectionViewRef,
    ) -> Vec<LibraryRepresentedItem>;

    /// Refreshes cached model state and notifies attached collection views (`reloadData`).
    fn reload_data(&mut self);

    /// Optional per-section aspect ratio override
    /// (`collectionView:aspectRatioForSection:`).
    fn aspect_ratio_for_section(
        &self,
        _collection_view: &CollectionViewRef,
        _section: isize,
    ) -> CollectionViewItemAspectRatio {
        CollectionViewItemAspectRatio::DefaultItem
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    struct MockLibraryItem {
        id: i64,
        title: String,
        subtitle: String,
        duration: VlcTick,
    }

    impl MediaLibraryItemProtocol for MockLibraryItem {
        fn library_id(&self) -> i64 {
            self.id
        }

        fn display_string(&self) -> &str {
            &self.title
        }

        fn detail_string(&self) -> &str {
            &self.subtitle
        }

        fn duration(&self) -> VlcTick {
            self.duration
        }
    }

    struct MockCollectionDataSource {
        connected: bool,
        reload_count: usize,
        detail_kind: String,
        sections: Vec<Vec<MockLibraryItem>>,
        video_section: Option<isize>,
    }

    impl MockCollectionDataSource {
        fn new(detail_kind: &str, sections: Vec<Vec<MockLibraryItem>>) -> Self {
            Self {
                connected: false,
                reload_count: 0,
                detail_kind: detail_kind.to_owned(),
                sections,
                video_section: None,
            }
        }
    }

    impl LibraryDataSource for MockCollectionDataSource {
        fn connect(&mut self) {
            self.connected = true;
        }

        fn disconnect(&mut self) {
            self.connected = false;
        }
    }

    impl CollectionViewDataSource for MockCollectionDataSource {
        fn number_of_sections(&self, _collection_view: &CollectionViewRef) -> usize {
            self.sections.len()
        }

        fn number_of_items_in_section(
            &self,
            _collection_view: &CollectionViewRef,
            section: usize,
        ) -> usize {
            self.sections.get(section).map_or(0, Vec::len)
        }
    }

    impl VlcLibraryCollectionViewDataSource for MockCollectionDataSource {
        type Item = MockLibraryItem;

        fn supplementary_detail_view_kind(&self) -> &str {
            &self.detail_kind
        }

        fn library_item_at_index_path(
            &self,
            index_path: CollectionIndexPath,
            _collection_view: &CollectionViewRef,
        ) -> VlcResult<&Self::Item> {
            self.sections
                .get(index_path.section)
                .and_then(|items| items.get(index_path.item))
                .ok_or_else(|| {
                    VlcError::NotFound(format!(
                        "no library item at section {} item {}",
                        index_path.section, index_path.item
                    ))
                })
        }

        fn index_path_for_library_item(
            &self,
            library_item: &Self::Item,
        ) -> Option<CollectionIndexPath> {
            for (section_idx, items) in self.sections.iter().enumerate() {
                for (item_idx, candidate) in items.iter().enumerate() {
                    if candidate.library_id() == library_item.library_id() {
                        return Some(CollectionIndexPath::new(section_idx, item_idx));
                    }
                }
            }
            None
        }

        fn represented_items_at_index_paths(
            &self,
            index_paths: &HashSet<CollectionIndexPath>,
            collection_view: &CollectionViewRef,
        ) -> Vec<LibraryRepresentedItem> {
            let mut sorted_paths: Vec<CollectionIndexPath> = index_paths.iter().copied().collect();
            sorted_paths.sort();

            let mut represented = Vec::with_capacity(sorted_paths.len());
            for path in sorted_paths {
                if let Ok(item) = self.library_item_at_index_path(path, collection_view) {
                    let ratio = self.aspect_ratio_for_section(collection_view, path.section as isize);
                    represented.push(LibraryRepresentedItem::from_library_item(
                        item,
                        Some(path),
                        ratio,
                    ));
                }
            }
            represented
        }

        fn reload_data(&mut self) {
            self.reload_count += 1;
        }

        fn aspect_ratio_for_section(
            &self,
            _collection_view: &CollectionViewRef,
            section: isize,
        ) -> CollectionViewItemAspectRatio {
            if self.video_section == Some(section) {
                CollectionViewItemAspectRatio::VideoItem
            } else {
                CollectionViewItemAspectRatio::DefaultItem
            }
        }
    }

    struct MinimalDefaultAspectSource;

    impl LibraryDataSource for MinimalDefaultAspectSource {}

    impl CollectionViewDataSource for MinimalDefaultAspectSource {
        fn number_of_items_in_section(
            &self,
            _collection_view: &CollectionViewRef,
            _section: usize,
        ) -> usize {
            0
        }
    }

    impl VlcLibraryCollectionViewDataSource for MinimalDefaultAspectSource {
        type Item = MockLibraryItem;

        fn supplementary_detail_view_kind(&self) -> &str {
            "VLCMinimalDetailKind"
        }

        fn library_item_at_index_path(
            &self,
            _index_path: CollectionIndexPath,
            _collection_view: &CollectionViewRef,
        ) -> VlcResult<&Self::Item> {
            Err(VlcError::NotFound("empty source".to_owned()))
        }

        fn index_path_for_library_item(
            &self,
            _library_item: &Self::Item,
        ) -> Option<CollectionIndexPath> {
            None
        }

        fn represented_items_at_index_paths(
            &self,
            _index_paths: &HashSet<CollectionIndexPath>,
            _collection_view: &CollectionViewRef,
        ) -> Vec<LibraryRepresentedItem> {
            Vec::new()
        }

        fn reload_data(&mut self) {}
    }

    #[test]
    fn aspect_ratio_variants_and_defaults() {
        assert_eq!(CollectionViewItemAspectRatio::default(), CollectionViewItemAspectRatio::DefaultItem);
        assert_eq!(CollectionViewItemAspectRatio::DefaultItem.as_raw(), 0);
        assert_eq!(CollectionViewItemAspectRatio::VideoItem.as_raw(), 1);
        assert_eq!(
            CollectionViewItemAspectRatio::from_raw(0),
            Some(CollectionViewItemAspectRatio::DefaultItem)
        );
        assert_eq!(
            CollectionViewItemAspectRatio::from_raw(1),
            Some(CollectionViewItemAspectRatio::VideoItem)
        );
        assert_eq!(CollectionViewItemAspectRatio::from_raw(2), None);

        let minimal = MinimalDefaultAspectSource;
        let cv = CollectionViewRef::new(1, "MinimalCV");
        assert_eq!(minimal.number_of_sections(&cv), 1);
        assert_eq!(
            minimal.aspect_ratio_for_section(&cv, 0),
            CollectionViewItemAspectRatio::DefaultItem
        );
    }

    #[test]
    fn index_path_ordering_and_hashing() {
        let p0 = CollectionIndexPath::new(0, 1);
        let p1 = CollectionIndexPath::new(0, 2);
        let p2 = CollectionIndexPath::new(1, 0);
        assert!(p0 < p1);
        assert!(p1 < p2);

        let mut set = HashSet::new();
        assert!(set.insert(p0));
        assert!(!set.insert(CollectionIndexPath::new(0, 1)));
        assert!(set.insert(p2));
        assert_eq!(set.len(), 2);
    }

    #[test]
    fn datasource_lifecycle_and_lookup() {
        let album_item = MockLibraryItem {
            id: 101,
            title: "Kind of Blue".to_owned(),
            subtitle: "Miles Davis".to_owned(),
            duration: vlc_tick_from_sec(2700),
        };
        let video_item = MockLibraryItem {
            id: 202,
            title: "Big Buck Bunny".to_owned(),
            subtitle: "1080p".to_owned(),
            duration: vlc_tick_from_sec(596),
        };

        let mut ds = MockCollectionDataSource::new(
            "VLCLibraryCollectionViewAlbumSupplementaryDetailView",
            vec![vec![album_item.clone()], vec![video_item.clone()]],
        );
        ds.video_section = Some(1);

        let cv = CollectionViewRef::new(42, "LibraryGrid");
        assert!(!ds.connected);
        ds.connect();
        assert!(ds.connected);
        ds.reload_data();
        assert_eq!(ds.reload_count, 1);
        assert_eq!(
            ds.supplementary_detail_view_kind(),
            "VLCLibraryCollectionViewAlbumSupplementaryDetailView"
        );
        assert_eq!(ds.number_of_sections(&cv), 2);
        assert_eq!(ds.number_of_items_in_section(&cv, 0), 1);
        assert_eq!(ds.number_of_items_in_section(&cv, 1), 1);

        let found = ds
            .library_item_at_index_path(CollectionIndexPath::new(1, 0), &cv)
            .expect("video item must resolve");
        assert_eq!(found.library_id(), 202);
        assert_eq!(
            ds.index_path_for_library_item(&album_item),
            Some(CollectionIndexPath::new(0, 0))
        );
        assert_eq!(
            ds.aspect_ratio_for_section(&cv, 1),
            CollectionViewItemAspectRatio::VideoItem
        );

        ds.disconnect();
        assert!(!ds.connected);
    }

    #[test]
    fn represented_items_and_out_of_bounds_errors() {
        let item_a = MockLibraryItem {
            id: 1,
            title: "Track A".to_owned(),
            subtitle: "Artist A".to_owned(),
            duration: vlc_tick_from_ms(185_000),
        };
        let item_b = MockLibraryItem {
            id: 2,
            title: "Clip B".to_owned(),
            subtitle: "4K".to_owned(),
            duration: vlc_tick_from_sec(45),
        };

        let mut ds = MockCollectionDataSource::new(
            "VLCLibraryDetailKind",
            vec![vec![item_a], vec![item_b]],
        );
        ds.video_section = Some(1);
        let cv = CollectionViewRef::new(7, "MainCollection");

        let mut paths = HashSet::new();
        paths.insert(CollectionIndexPath::new(1, 0));
        paths.insert(CollectionIndexPath::new(0, 0));
        paths.insert(CollectionIndexPath::new(9, 9));

        let represented = ds.represented_items_at_index_paths(&paths, &cv);
        assert_eq!(represented.len(), 2);
        assert_eq!(represented[0].library_id, 1);
        assert_eq!(
            represented[0].aspect_ratio,
            CollectionViewItemAspectRatio::DefaultItem
        );
        assert_eq!(represented[1].library_id, 2);
        assert_eq!(
            represented[1].aspect_ratio,
            CollectionViewItemAspectRatio::VideoItem
        );

        let err = ds
            .library_item_at_index_path(CollectionIndexPath::new(9, 9), &cv)
            .expect_err("out-of-bounds index path must return NotFound");
        assert!(matches!(err, VlcError::NotFound(_)));
    }
}
