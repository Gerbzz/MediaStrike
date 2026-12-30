//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/favorites-library/VLCLibraryFavoritesDataSource.h`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/library/favorites-library/VLCLibraryFavoritesDataSource.h` (~59 LOC)
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Authors: Claudio Cambra `<developer@claudiocambra.com>`
//! - License: GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later
//!   version (`GPL-2.0-or-later`; project-wide `LGPL-2.1-or-later` / `GPL-2.0-or-later`).
//!
//! This module provides a 100% self-contained pure-Rust representation of the
//! notification name, `VLCLibraryFavoritesSection` enum, protocol traits, weak UI
//! and model handles, and `VLCLibraryFavoritesDataSource` interface declared in
//! the upstream header.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fmt;
use std::rc::{Rc, Weak};

use crate::prelude::*;

/// Notification name posted when the displayed favorites collection changes
/// (`VLCLibraryFavoritesDataSourceDisplayedCollectionChangedNotification`).
pub const VLC_LIBRARY_FAVORITES_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION: &str =
    "VLCLibraryFavoritesDataSourceDisplayedCollectionChangedNotification";

/// Sentinel row index mirroring Objective-C `NSNotFound` when returned as signed
/// `NSInteger` (`isize`) from `rowForLibraryItem:`.
pub const VLC_FAVORITES_ROW_NOT_FOUND: isize = -1;

/// Number of concrete favorites sections (excluding `VLCLibraryFavoritesSectionCount`).
pub const VLC_LIBRARY_FAVORITES_SECTION_COUNT: usize = 6;

/// Supplementary detail view kind for standard media items.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind";
/// Supplementary detail view kind for audio group items (artists and genres).
pub const VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewKind";
/// Supplementary detail view kind for media item lists (albums).
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewKind";

/// Pure-Rust port of `typedef NS_ENUM(NSUInteger, VLCLibraryFavoritesSection)`.
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum VlcLibraryFavoritesSection {
    /// Combined view of all favorited items (`VLCLibraryFavoritesSectionAllFavorites = 0`).
    #[default]
    AllFavorites = 0,
    /// Favorited video media items (`VLCLibraryFavoritesSectionVideoMedia`).
    VideoMedia = 1,
    /// Favorited audio media items (`VLCLibraryFavoritesSectionAudioMedia`).
    AudioMedia = 2,
    /// Favorited albums (`VLCLibraryFavoritesSectionAlbums`).
    Albums = 3,
    /// Favorited artists (`VLCLibraryFavoritesSectionArtists`).
    Artists = 4,
    /// Favorited genres (`VLCLibraryFavoritesSectionGenres`).
    Genres = 5,
    /// Upper-bound / count sentinel (`VLCLibraryFavoritesSectionCount`).
    Count = 6,
}

impl VlcLibraryFavoritesSection {
    /// All concrete favorites sections in declaration order (excluding [`Self::Count`]).
    pub const ALL_SECTIONS: [Self; VLC_LIBRARY_FAVORITES_SECTION_COUNT] = [
        Self::AllFavorites,
        Self::VideoMedia,
        Self::AudioMedia,
        Self::Albums,
        Self::Artists,
        Self::Genres,
    ];

    /// Converts a raw `usize` (`NSUInteger`) into a [`VlcLibraryFavoritesSection`].
    pub const fn from_raw(raw: usize) -> Option<Self> {
        match raw {
            0 => Some(Self::AllFavorites),
            1 => Some(Self::VideoMedia),
            2 => Some(Self::AudioMedia),
            3 => Some(Self::Albums),
            4 => Some(Self::Artists),
            5 => Some(Self::Genres),
            6 => Some(Self::Count),
            _ => None,
        }
    }

    /// Returns the numeric discriminant matching the upstream `NSUInteger` enum.
    pub const fn as_raw(self) -> usize {
        self as usize
    }

    /// Returns `true` for concrete sections and `false` for the [`Self::Count`] sentinel.
    pub const fn is_valid_section(self) -> bool {
        !matches!(self, Self::Count)
    }

    /// Returns the canonical Objective-C enumerator symbol name.
    pub const fn symbol_name(self) -> &'static str {
        match self {
            Self::AllFavorites => "VLCLibraryFavoritesSectionAllFavorites",
            Self::VideoMedia => "VLCLibraryFavoritesSectionVideoMedia",
            Self::AudioMedia => "VLCLibraryFavoritesSectionAudioMedia",
            Self::Albums => "VLCLibraryFavoritesSectionAlbums",
            Self::Artists => "VLCLibraryFavoritesSectionArtists",
            Self::Genres => "VLCLibraryFavoritesSectionGenres",
            Self::Count => "VLCLibraryFavoritesSectionCount",
        }
    }

    /// Human-readable section title used in headers and collection view section headings.
    pub const fn title(self) -> &'static str {
        match self {
            Self::AllFavorites => "All Favorites",
            Self::VideoMedia => "Favorite Videos",
            Self::AudioMedia => "Favorite Music",
            Self::Albums => "Favorite Albums",
            Self::Artists => "Favorite Artists",
            Self::Genres => "Favorite Genres",
            Self::Count => "",
        }
    }

    /// Master-detail fallback title used when updating the detail header for a selected section.
    pub const fn master_header_title(self) -> &'static str {
        match self {
            Self::AllFavorites => "All Favorites",
            Self::VideoMedia => "Favorite Videos",
            Self::AudioMedia => "Favorite Audio",
            Self::Albums => "Favorite Albums",
            Self::Artists => "Favorite Artists",
            Self::Genres => "Favorite Genres",
            Self::Count => "Favorites",
        }
    }

    /// Maps this section to its corresponding [`VlcMediaLibraryParentGroupType`].
    pub const fn parent_group_type(self) -> VlcMediaLibraryParentGroupType {
        match self {
            Self::AllFavorites => VlcMediaLibraryParentGroupType::AllFavorites,
            Self::VideoMedia => VlcMediaLibraryParentGroupType::VideoLibrary,
            Self::AudioMedia => VlcMediaLibraryParentGroupType::AudioLibrary,
            Self::Albums => VlcMediaLibraryParentGroupType::Album,
            Self::Artists => VlcMediaLibraryParentGroupType::Artist,
            Self::Genres => VlcMediaLibraryParentGroupType::Genre,
            Self::Count => VlcMediaLibraryParentGroupType::Unknown,
        }
    }

    /// Returns `true` if this section presents audio groups (artists or genres).
    pub const fn is_audio_group_section(self) -> bool {
        matches!(self, Self::Artists | Self::Genres)
    }

    /// Returns `true` if this section presents a media track list (albums).
    pub const fn is_media_list_section(self) -> bool {
        matches!(self, Self::Albums)
    }
}

impl TryFrom<usize> for VlcLibraryFavoritesSection {
    type Error = VlcError;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid VLCLibraryFavoritesSection value: {value}"))
        })
    }
}

impl fmt::Display for VlcLibraryFavoritesSection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.symbol_name())
    }
}

/// Parent group classification associated with represented library items.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown,
    AllFavorites,
    VideoLibrary,
    AudioLibrary,
    Album,
    Artist,
    Genre,
}

/// Aspect ratio mode for collection view items (`VLCLibraryCollectionViewItemAspectRatio`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CollectionViewItemAspectRatio {
    #[default]
    DefaultItem = 0,
    VideoItem = 1,
}

/// Section-and-item coordinate mirroring `NSIndexPath` for `NSCollectionView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct CollectionIndexPath {
    pub section: usize,
    pub item: usize,
}

impl CollectionIndexPath {
    /// Creates a new [`CollectionIndexPath`].
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Pure-Rust mirror of `@protocol VLCMediaLibraryItemProtocol`.
pub trait MediaLibraryItemProtocol {
    /// Unique persistent identifier of the media library item (`libraryID`).
    fn library_id(&self) -> i64;

    /// Primary display title (`displayString`).
    fn display_string(&self) -> &str;

    /// Secondary detail text (`primaryDetailString` / `detailString`).
    fn detail_string(&self) -> &str {
        ""
    }

    /// Total duration of the item in VLC ticks, or [`VLC_TICK_INVALID`] if unknown.
    fn duration(&self) -> VlcTick {
        VLC_TICK_INVALID
    }
}

/// Concrete media library item entry implementing [`MediaLibraryItemProtocol`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibraryItemEntry {
    pub library_id: i64,
    pub display_string: String,
    pub detail_string: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl LibraryItemEntry {
    /// Creates a new [`LibraryItemEntry`] with an ID and display string.
    pub fn new(library_id: i64, display_string: impl Into<String>) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            detail_string: String::new(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    /// Attaches detail text to the entry.
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail_string = detail.into();
        self
    }

    /// Attaches duration in VLC ticks to the entry.
    pub const fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }
}

impl MediaLibraryItemProtocol for LibraryItemEntry {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }

    fn detail_string(&self) -> &str {
        &self.detail_string
    }

    fn duration(&self) -> VlcTick {
        self.duration
    }
}

/// Pure-Rust representation of `@class VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibraryRepresentedItem {
    pub item: LibraryItemEntry,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

impl LibraryRepresentedItem {
    /// Pairs a library item entry with its parent group type.
    pub fn new(item: LibraryItemEntry, parent_type: VlcMediaLibraryParentGroupType) -> Self {
        Self { item, parent_type }
    }
}

/// Lightweight handle representing an `NSCollectionView` instance.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CollectionViewRef {
    pub id: u64,
    pub identifier: String,
    pub selection_index_paths: BTreeSet<CollectionIndexPath>,
    pub reload_count: usize,
}

impl CollectionViewRef {
    /// Creates a new [`CollectionViewRef`].
    pub fn new(id: u64, identifier: impl Into<String>) -> Self {
        Self {
            id,
            identifier: identifier.into(),
            selection_index_paths: BTreeSet::new(),
            reload_count: 0,
        }
    }
}

/// Lightweight handle representing an `NSTableView` instance.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TableViewRef {
    pub id: u64,
    pub identifier: String,
    pub selected_row: isize,
    pub reload_count: usize,
}

impl Default for TableViewRef {
    fn default() -> Self {
        Self {
            id: 0,
            identifier: String::new(),
            selected_row: VLC_FAVORITES_ROW_NOT_FOUND,
            reload_count: 0,
        }
    }
}

impl TableViewRef {
    /// Creates a new [`TableViewRef`] with no row selected (`-1`).
    pub fn new(id: u64, identifier: impl Into<String>) -> Self {
        Self {
            id,
            identifier: identifier.into(),
            selected_row: VLC_FAVORITES_ROW_NOT_FOUND,
            reload_count: 0,
        }
    }
}

/// Backing favorites model mirroring the favorites collections exposed by `VLCLibraryModel`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibraryFavoritesModel {
    pub all_favorites: Vec<LibraryItemEntry>,
    pub favorite_video_media: Vec<LibraryItemEntry>,
    pub favorite_audio_media: Vec<LibraryItemEntry>,
    pub favorite_albums: Vec<LibraryItemEntry>,
    pub favorite_artists: Vec<LibraryItemEntry>,
    pub favorite_genres: Vec<LibraryItemEntry>,
}

impl LibraryFavoritesModel {
    /// Creates an empty [`LibraryFavoritesModel`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the items stored for `section`.
    pub fn items_for_section(&self, section: VlcLibraryFavoritesSection) -> &[LibraryItemEntry] {
        match section {
            VlcLibraryFavoritesSection::AllFavorites => &self.all_favorites,
            VlcLibraryFavoritesSection::VideoMedia => &self.favorite_video_media,
            VlcLibraryFavoritesSection::AudioMedia => &self.favorite_audio_media,
            VlcLibraryFavoritesSection::Albums => &self.favorite_albums,
            VlcLibraryFavoritesSection::Artists => &self.favorite_artists,
            VlcLibraryFavoritesSection::Genres => &self.favorite_genres,
            VlcLibraryFavoritesSection::Count => &[],
        }
    }

    /// Replaces the items stored for a concrete `section`.
    pub fn set_items_for_section(
        &mut self,
        section: VlcLibraryFavoritesSection,
        items: Vec<LibraryItemEntry>,
    ) -> VlcResult<()> {
        match section {
            VlcLibraryFavoritesSection::AllFavorites => self.all_favorites = items,
            VlcLibraryFavoritesSection::VideoMedia => self.favorite_video_media = items,
            VlcLibraryFavoritesSection::AudioMedia => self.favorite_audio_media = items,
            VlcLibraryFavoritesSection::Albums => self.favorite_albums = items,
            VlcLibraryFavoritesSection::Artists => self.favorite_artists = items,
            VlcLibraryFavoritesSection::Genres => self.favorite_genres = items,
            VlcLibraryFavoritesSection::Count => {
                return Err(VlcError::InvalidArg(
                    "cannot assign items to VLCLibraryFavoritesSectionCount".to_string(),
                ));
            }
        }
        Ok(())
    }
}

/// Pure-Rust mirror of `@protocol VLCLibraryGroupHeaderDelegate`.
pub trait VlcLibraryGroupHeaderDelegate {
    /// Updates the group header for `table_view` with an optional represented item and fallback strings.
    fn update_header_for_table_view(
        &mut self,
        table_view: Option<&TableViewRef>,
        represented_item: Option<&LibraryRepresentedItem>,
        fallback_title: &str,
        fallback_detail: &str,
    );
}

/// Pure-Rust mirror of `@protocol VLCLibraryCollectionViewDataSource`.
pub trait VlcLibraryCollectionViewDataSource {
    /// Returns the supplementary detail view kind for the current collection view selection.
    fn supplementary_detail_view_kind(&self) -> &str;

    /// Returns the number of visible sections in the collection view.
    fn number_of_sections(&self) -> usize;

    /// Returns the number of items in `section`.
    fn number_of_items_in_section(&self, section: usize) -> usize;

    /// Returns the library item at `index_path`, if valid.
    fn library_item_at_index_path(&self, index_path: CollectionIndexPath) -> Option<&LibraryItemEntry>;

    /// Returns the collection index path for `library_item`, if present in visible sections.
    fn index_path_for_library_item(
        &self,
        library_item: &dyn MediaLibraryItemProtocol,
    ) -> Option<CollectionIndexPath>;

    /// Builds [`LibraryRepresentedItem`] wrappers for all valid coordinates in `index_paths`.
    fn represented_items_at_index_paths(
        &self,
        index_paths: &BTreeSet<CollectionIndexPath>,
    ) -> Vec<LibraryRepresentedItem>;

    /// Reloads data from the underlying model.
    fn reload_data(&mut self);

    /// Returns the aspect ratio hint for `section`.
    fn aspect_ratio_for_section(&self, section: usize) -> CollectionViewItemAspectRatio;
}

/// Pure-Rust mirror of `@protocol VLCLibraryMasterDetailViewTableViewDataSource`.
pub trait VlcLibraryMasterDetailViewTableViewDataSource {
    /// Upgrades and returns the weak `masterTableView` reference if still alive.
    fn master_table_view(&self) -> Option<Rc<RefCell<TableViewRef>>>;

    /// Sets the weak `masterTableView` reference.
    fn set_master_table_view(&mut self, table_view: Option<Weak<RefCell<TableViewRef>>>);

    /// Upgrades and returns the weak `detailTableView` reference if still alive.
    fn detail_table_view(&self) -> Option<Rc<RefCell<TableViewRef>>>;

    /// Sets the weak `detailTableView` reference.
    fn set_detail_table_view(&mut self, table_view: Option<Weak<RefCell<TableViewRef>>>);

    /// Updates the detail table view header for the current master table view selection.
    fn update_header_in_table_view_for_master_selection(&mut self);
}

/// Pure-Rust port of `@interface VLCLibraryFavoritesDataSource`.
///
/// Conforms to [`VlcLibraryCollectionViewDataSource`] and
/// [`VlcLibraryMasterDetailViewTableViewDataSource`], maintains weak references to
/// the backing model, views, and header delegate, and exposes `reload_data`,
/// `row_for_library_item`, and `update_header_for_master_selection`.
pub struct VlcLibraryFavoritesDataSource {
    library_model: Option<Weak<RefCell<LibraryFavoritesModel>>>,
    collection_view: Option<Weak<RefCell<CollectionViewRef>>>,
    master_table_view: Option<Weak<RefCell<TableViewRef>>>,
    detail_table_view: Option<Weak<RefCell<TableViewRef>>>,
    header_delegate: Option<Weak<RefCell<dyn VlcLibraryGroupHeaderDelegate>>>,
    all_favorites: Vec<LibraryItemEntry>,
    favorite_video_media: Vec<LibraryItemEntry>,
    favorite_audio_media: Vec<LibraryItemEntry>,
    favorite_albums: Vec<LibraryItemEntry>,
    favorite_artists: Vec<LibraryItemEntry>,
    favorite_genres: Vec<LibraryItemEntry>,
    visible_section_mapping: Vec<VlcLibraryFavoritesSection>,
    displayed_collection_notifications: usize,
}

impl VlcLibraryFavoritesDataSource {
    /// Creates a new [`VlcLibraryFavoritesDataSource`] with unset weak properties.
    pub fn new() -> Self {
        Self {
            library_model: None,
            collection_view: None,
            master_table_view: None,
            detail_table_view: None,
            header_delegate: None,
            all_favorites: Vec::new(),
            favorite_video_media: Vec::new(),
            favorite_audio_media: Vec::new(),
            favorite_albums: Vec::new(),
            favorite_artists: Vec::new(),
            favorite_genres: Vec::new(),
            visible_section_mapping: Vec::new(),
            displayed_collection_notifications: 0,
        }
    }

    /// Returns the upgraded weak `libraryModel` reference, if still alive.
    pub fn library_model(&self) -> Option<Rc<RefCell<LibraryFavoritesModel>>> {
        self.library_model.as_ref().and_then(Weak::upgrade)
    }

    /// Sets the weak `libraryModel` property.
    pub fn set_library_model(&mut self, library_model: Option<Weak<RefCell<LibraryFavoritesModel>>>) {
        self.library_model = library_model;
    }

    /// Returns the upgraded weak `collectionView` reference, if still alive.
    pub fn collection_view(&self) -> Option<Rc<RefCell<CollectionViewRef>>> {
        self.collection_view.as_ref().and_then(Weak::upgrade)
    }

    /// Sets the weak `collectionView` property.
    pub fn set_collection_view(&mut self, collection_view: Option<Weak<RefCell<CollectionViewRef>>>) {
        self.collection_view = collection_view;
    }

    /// Returns the upgraded weak `headerDelegate` reference, if still alive.
    pub fn header_delegate(&self) -> Option<Rc<RefCell<dyn VlcLibraryGroupHeaderDelegate>>> {
        self.header_delegate.as_ref().and_then(Weak::upgrade)
    }

    /// Sets the nullable weak `headerDelegate` property.
    pub fn set_header_delegate(
        &mut self,
        header_delegate: Option<Weak<RefCell<dyn VlcLibraryGroupHeaderDelegate>>>,
    ) {
        self.header_delegate = header_delegate;
    }

    /// Returns the cached items for `section`.
    pub fn items_for_section(&self, section: VlcLibraryFavoritesSection) -> &[LibraryItemEntry] {
        match section {
            VlcLibraryFavoritesSection::AllFavorites => &self.all_favorites,
            VlcLibraryFavoritesSection::VideoMedia => &self.favorite_video_media,
            VlcLibraryFavoritesSection::AudioMedia => &self.favorite_audio_media,
            VlcLibraryFavoritesSection::Albums => &self.favorite_albums,
            VlcLibraryFavoritesSection::Artists => &self.favorite_artists,
            VlcLibraryFavoritesSection::Genres => &self.favorite_genres,
            VlcLibraryFavoritesSection::Count => &[],
        }
    }

    /// Returns the ordered list of currently visible [`VlcLibraryFavoritesSection`]s.
    pub fn visible_sections(&self) -> &[VlcLibraryFavoritesSection] {
        &self.visible_section_mapping
    }

    /// Maps a visible section index to its [`VlcLibraryFavoritesSection`], returning
    /// [`VlcLibraryFavoritesSection::Count`] if out of bounds.
    pub fn section_for_visible_index(&self, visible_index: usize) -> VlcLibraryFavoritesSection {
        self.visible_section_mapping
            .get(visible_index)
            .copied()
            .unwrap_or(VlcLibraryFavoritesSection::Count)
    }

    /// Returns the visible section index for `section`, if currently visible.
    pub fn visible_index_for_section(&self, section: VlcLibraryFavoritesSection) -> Option<usize> {
        self.visible_section_mapping.iter().position(|&s| s == section)
    }

    /// Number of `VLCLibraryFavoritesDataSourceDisplayedCollectionChangedNotification`
    /// events emitted by `reload_data`.
    pub const fn displayed_collection_notifications(&self) -> usize {
        self.displayed_collection_notifications
    }

    /// Reloads favorites data from `libraryModel`, recomputes visible sections,
    /// refreshes header and attached views, and records a displayed-collection change
    /// notification (`- (void)reloadData;`).
    pub fn reload_data(&mut self) {
        let Some(model_rc) = self.library_model() else {
            return;
        };

        if let Some(cv_rc) = self.collection_view() {
            cv_rc.borrow_mut().selection_index_paths.clear();
        }

        {
            let model = model_rc.borrow();
            self.all_favorites = model.all_favorites.clone();
            self.favorite_video_media = model.favorite_video_media.clone();
            self.favorite_audio_media = model.favorite_audio_media.clone();
            self.favorite_albums = model.favorite_albums.clone();
            self.favorite_artists = model.favorite_artists.clone();
            self.favorite_genres = model.favorite_genres.clone();
        }

        self.update_visible_section_mapping();
        self.update_header_for_master_selection();

        if let Some(master_rc) = self.master_table_view() {
            master_rc.borrow_mut().reload_count += 1;
        }
        if let Some(detail_rc) = self.detail_table_view() {
            detail_rc.borrow_mut().reload_count += 1;
        }
        if let Some(cv_rc) = self.collection_view() {
            cv_rc.borrow_mut().reload_count += 1;
        }

        self.displayed_collection_notifications += 1;
    }

    /// Searches visible sections for `library_item` by `library_id`, returning its
    /// zero-based row index within the matching section or [`VLC_FAVORITES_ROW_NOT_FOUND`]
    /// (`- (NSInteger)rowForLibraryItem:(id<VLCMediaLibraryItemProtocol>)libraryItem;`).
    pub fn row_for_library_item(&self, library_item: &dyn MediaLibraryItemProtocol) -> isize {
        let target_id = library_item.library_id();
        for &section in &self.visible_section_mapping {
            if let Some(idx) = self
                .items_for_section(section)
                .iter()
                .position(|entry| entry.library_id() == target_id)
            {
                return idx as isize;
            }
        }
        VLC_FAVORITES_ROW_NOT_FOUND
    }

    /// Updates the `headerDelegate` for the current `masterTableView` selection
    /// (`- (void)updateHeaderForMasterSelection;`).
    pub fn update_header_for_master_selection(&mut self) {
        let Some(delegate_rc) = self.header_delegate() else {
            return;
        };

        let selected_row = self
            .master_table_view()
            .map(|tv| tv.borrow().selected_row)
            .unwrap_or(VLC_FAVORITES_ROW_NOT_FOUND);

        let detail_tv_snapshot = self.detail_table_view().map(|tv| tv.borrow().clone());

        if selected_row >= 0 {
            let section = self.section_for_visible_index(selected_row as usize);
            let items = self.items_for_section(section);
            let fallback_title = section.master_header_title();
            let fallback_detail = format!("{} items", items.len());
            let group_entry = LibraryItemEntry::new(section.as_raw() as i64, section.title())
                .with_detail(fallback_detail.clone());
            let represented = LibraryRepresentedItem::new(group_entry, section.parent_group_type());
            delegate_rc.borrow_mut().update_header_for_table_view(
                detail_tv_snapshot.as_ref(),
                Some(&represented),
                fallback_title,
                &fallback_detail,
            );
        } else {
            let total_count = self.favorite_video_media.len()
                + self.favorite_audio_media.len()
                + self.favorite_albums.len()
                + self.favorite_artists.len()
                + self.favorite_genres.len();
            let fallback_detail = format!("{total_count} items");
            delegate_rc.borrow_mut().update_header_for_table_view(
                detail_tv_snapshot.as_ref(),
                None,
                "Favorites",
                &fallback_detail,
            );
        }
    }

    fn update_visible_section_mapping(&mut self) {
        let mut visible = Vec::with_capacity(VLC_LIBRARY_FAVORITES_SECTION_COUNT);
        for &section in &VlcLibraryFavoritesSection::ALL_SECTIONS[1..] {
            if !self.items_for_section(section).is_empty() {
                visible.push(section);
            }
        }
        if visible.len() > 1 {
            visible.insert(0, VlcLibraryFavoritesSection::AllFavorites);
        }
        self.visible_section_mapping = visible;
    }
}

impl Default for VlcLibraryFavoritesDataSource {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VlcLibraryFavoritesDataSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcLibraryFavoritesDataSource")
            .field("has_library_model", &self.library_model().is_some())
            .field("has_collection_view", &self.collection_view().is_some())
            .field("has_master_table_view", &self.master_table_view().is_some())
            .field("has_detail_table_view", &self.detail_table_view().is_some())
            .field("has_header_delegate", &self.header_delegate().is_some())
            .field("visible_section_mapping", &self.visible_section_mapping)
            .field(
                "displayed_collection_notifications",
                &self.displayed_collection_notifications,
            )
            .finish()
    }
}

impl VlcLibraryCollectionViewDataSource for VlcLibraryFavoritesDataSource {
    fn supplementary_detail_view_kind(&self) -> &str {
        if let Some(cv_rc) = self.collection_view() {
            let cv = cv_rc.borrow();
            if let Some(first_index_path) = cv.selection_index_paths.iter().next() {
                let section = self.section_for_visible_index(first_index_path.section);
                if section.is_audio_group_section() {
                    return VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND;
                } else if section.is_media_list_section() {
                    return VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND;
                }
            }
        }
        VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
    }

    fn number_of_sections(&self) -> usize {
        self.visible_section_mapping.len()
    }

    fn number_of_items_in_section(&self, section: usize) -> usize {
        let favorites_section = self.section_for_visible_index(section);
        self.items_for_section(favorites_section).len()
    }

    fn library_item_at_index_path(&self, index_path: CollectionIndexPath) -> Option<&LibraryItemEntry> {
        let section = self.section_for_visible_index(index_path.section);
        self.items_for_section(section).get(index_path.item)
    }

    fn index_path_for_library_item(
        &self,
        library_item: &dyn MediaLibraryItemProtocol,
    ) -> Option<CollectionIndexPath> {
        let target_id = library_item.library_id();
        for (visible_idx, &section) in self.visible_section_mapping.iter().enumerate() {
            if let Some(item_idx) = self
                .items_for_section(section)
                .iter()
                .position(|entry| entry.library_id() == target_id)
            {
                return Some(CollectionIndexPath::new(visible_idx, item_idx));
            }
        }
        None
    }

    fn represented_items_at_index_paths(
        &self,
        index_paths: &BTreeSet<CollectionIndexPath>,
    ) -> Vec<LibraryRepresentedItem> {
        let mut out = Vec::with_capacity(index_paths.len());
        for &index_path in index_paths {
            let section = self.section_for_visible_index(index_path.section);
            if let Some(item) = self.library_item_at_index_path(index_path) {
                out.push(LibraryRepresentedItem::new(
                    item.clone(),
                    section.parent_group_type(),
                ));
            }
        }
        out
    }

    fn reload_data(&mut self) {
        VlcLibraryFavoritesDataSource::reload_data(self);
    }

    fn aspect_ratio_for_section(&self, section: usize) -> CollectionViewItemAspectRatio {
        if self.section_for_visible_index(section) == VlcLibraryFavoritesSection::VideoMedia {
            CollectionViewItemAspectRatio::VideoItem
        } else {
            CollectionViewItemAspectRatio::DefaultItem
        }
    }
}

impl VlcLibraryMasterDetailViewTableViewDataSource for VlcLibraryFavoritesDataSource {
    fn master_table_view(&self) -> Option<Rc<RefCell<TableViewRef>>> {
        self.master_table_view.as_ref().and_then(Weak::upgrade)
    }

    fn set_master_table_view(&mut self, table_view: Option<Weak<RefCell<TableViewRef>>>) {
        self.master_table_view = table_view;
    }

    fn detail_table_view(&self) -> Option<Rc<RefCell<TableViewRef>>> {
        self.detail_table_view.as_ref().and_then(Weak::upgrade)
    }

    fn set_detail_table_view(&mut self, table_view: Option<Weak<RefCell<TableViewRef>>>) {
        self.detail_table_view = table_view;
    }

    fn update_header_in_table_view_for_master_selection(&mut self) {
        self.update_header_for_master_selection();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockHeaderDelegate {
        calls: Vec<(Option<u64>, Option<VlcMediaLibraryParentGroupType>, String, String)>,
    }

    impl VlcLibraryGroupHeaderDelegate for MockHeaderDelegate {
        fn update_header_for_table_view(
            &mut self,
            table_view: Option<&TableViewRef>,
            represented_item: Option<&LibraryRepresentedItem>,
            fallback_title: &str,
            fallback_detail: &str,
        ) {
            self.calls.push((
                table_view.map(|tv| tv.id),
                represented_item.map(|r| r.parent_type),
                fallback_title.to_string(),
                fallback_detail.to_string(),
            ));
        }
    }

    #[test]
    fn test_favorites_section_enum_and_notification_constant() {
        assert_eq!(
            VLC_LIBRARY_FAVORITES_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
            "VLCLibraryFavoritesDataSourceDisplayedCollectionChangedNotification"
        );

        let expected = [
            (0, VlcLibraryFavoritesSection::AllFavorites, true),
            (1, VlcLibraryFavoritesSection::VideoMedia, true),
            (2, VlcLibraryFavoritesSection::AudioMedia, true),
            (3, VlcLibraryFavoritesSection::Albums, true),
            (4, VlcLibraryFavoritesSection::Artists, true),
            (5, VlcLibraryFavoritesSection::Genres, true),
            (6, VlcLibraryFavoritesSection::Count, false),
        ];
        for (raw, variant, valid) in expected {
            assert_eq!(VlcLibraryFavoritesSection::from_raw(raw), Some(variant));
            assert_eq!(VlcLibraryFavoritesSection::try_from(raw), Ok(variant));
            assert_eq!(variant.as_raw(), raw);
            assert_eq!(variant.is_valid_section(), valid);
        }
        assert_eq!(VlcLibraryFavoritesSection::from_raw(7), None);
        assert!(VlcLibraryFavoritesSection::try_from(7).is_err());
    }

    #[test]
    fn test_reload_data_updates_visible_sections_views_and_notifications() {
        let model = Rc::new(RefCell::new(LibraryFavoritesModel::new()));
        {
            let mut m = model.borrow_mut();
            let v1 = LibraryItemEntry::new(101, "Clip.mkv").with_duration(vlc_tick_from_sec(12));
            let a1 = LibraryItemEntry::new(201, "Album One");
            m.set_items_for_section(VlcLibraryFavoritesSection::VideoMedia, vec![v1.clone()])
                .unwrap();
            m.set_items_for_section(VlcLibraryFavoritesSection::Albums, vec![a1.clone()])
                .unwrap();
            m.set_items_for_section(VlcLibraryFavoritesSection::AllFavorites, vec![v1, a1])
                .unwrap();
        }

        let cv = Rc::new(RefCell::new(CollectionViewRef::new(1, "favoritesCollection")));
        let master = Rc::new(RefCell::new(TableViewRef::new(2, "masterTable")));
        let detail = Rc::new(RefCell::new(TableViewRef::new(3, "detailTable")));

        let mut ds = VlcLibraryFavoritesDataSource::new();
        ds.set_library_model(Some(Rc::downgrade(&model)));
        ds.set_collection_view(Some(Rc::downgrade(&cv)));
        ds.set_master_table_view(Some(Rc::downgrade(&master)));
        ds.set_detail_table_view(Some(Rc::downgrade(&detail)));

        ds.reload_data();

        assert_eq!(
            ds.visible_sections(),
            &[
                VlcLibraryFavoritesSection::AllFavorites,
                VlcLibraryFavoritesSection::VideoMedia,
                VlcLibraryFavoritesSection::Albums,
            ]
        );
        assert_eq!(ds.number_of_sections(), 3);
        assert_eq!(ds.number_of_items_in_section(0), 2);
        assert_eq!(ds.number_of_items_in_section(1), 1);
        assert_eq!(ds.number_of_items_in_section(2), 1);
        assert_eq!(ds.displayed_collection_notifications(), 1);
        assert_eq!(cv.borrow().reload_count, 1);
        assert_eq!(master.borrow().reload_count, 1);
        assert_eq!(detail.borrow().reload_count, 1);
    }

    #[test]
    fn test_row_for_library_item_and_index_path_lookup() {
        let model = Rc::new(RefCell::new(LibraryFavoritesModel::new()));
        let audio = LibraryItemEntry::new(42, "Track 42");
        let missing = LibraryItemEntry::new(999, "Missing");
        model
            .borrow_mut()
            .set_items_for_section(
                VlcLibraryFavoritesSection::AudioMedia,
                vec![LibraryItemEntry::new(41, "Track 41"), audio.clone()],
            )
            .unwrap();

        let mut ds = VlcLibraryFavoritesDataSource::new();
        ds.set_library_model(Some(Rc::downgrade(&model)));
        ds.reload_data();

        assert_eq!(ds.visible_sections(), &[VlcLibraryFavoritesSection::AudioMedia]);
        assert_eq!(ds.row_for_library_item(&audio), 1);
        assert_eq!(ds.row_for_library_item(&missing), VLC_FAVORITES_ROW_NOT_FOUND);
        assert_eq!(
            ds.index_path_for_library_item(&audio),
            Some(CollectionIndexPath::new(0, 1))
        );
        assert_eq!(
            ds.library_item_at_index_path(CollectionIndexPath::new(0, 1))
                .map(MediaLibraryItemProtocol::display_string),
            Some("Track 42")
        );
        assert_eq!(
            ds.aspect_ratio_for_section(0),
            CollectionViewItemAspectRatio::DefaultItem
        );
    }

    #[test]
    fn test_update_header_for_master_selection_and_weak_drop() {
        let model = Rc::new(RefCell::new(LibraryFavoritesModel::new()));
        {
            let mut m = model.borrow_mut();
            m.set_items_for_section(
                VlcLibraryFavoritesSection::VideoMedia,
                vec![LibraryItemEntry::new(1, "Movie")],
            )
            .unwrap();
            m.set_items_for_section(
                VlcLibraryFavoritesSection::AudioMedia,
                vec![
                    LibraryItemEntry::new(2, "Song A"),
                    LibraryItemEntry::new(3, "Song B"),
                ],
            )
            .unwrap();
        }

        let master = Rc::new(RefCell::new(TableViewRef::new(10, "master")));
        let detail = Rc::new(RefCell::new(TableViewRef::new(20, "detail")));
        let delegate = Rc::new(RefCell::new(MockHeaderDelegate::default()));
        let delegate_weak = {
            let trait_rc: Rc<RefCell<dyn VlcLibraryGroupHeaderDelegate>> = delegate.clone();
            Rc::downgrade(&trait_rc)
        };

        let mut ds = VlcLibraryFavoritesDataSource::new();
        ds.set_library_model(Some(Rc::downgrade(&model)));
        ds.set_master_table_view(Some(Rc::downgrade(&master)));
        ds.set_detail_table_view(Some(Rc::downgrade(&detail)));
        ds.set_header_delegate(Some(delegate_weak));

        ds.reload_data();
        assert_eq!(delegate.borrow().calls.len(), 1);
        assert_eq!(
            delegate.borrow().calls[0],
            (Some(20), None, "Favorites".to_string(), "3 items".to_string())
        );

        master.borrow_mut().selected_row = 1; // VideoMedia (after AllFavorites at index 0)
        ds.update_header_for_master_selection();
        assert_eq!(delegate.borrow().calls.len(), 2);
        assert_eq!(
            delegate.borrow().calls[1],
            (
                Some(20),
                Some(VlcMediaLibraryParentGroupType::VideoLibrary),
                "Favorite Videos".to_string(),
                "1 items".to_string()
            )
        );

        drop(delegate);
        assert!(ds.header_delegate().is_none());
        ds.update_header_for_master_selection();
    }
}
