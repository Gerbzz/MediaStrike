//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/audio-library/VLCLibraryAudioGroupDataSource.h`
//!
//! Upstream copyright and license provenance:
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Author: Claudio Cambra <developer@claudiocambra.com>
//! Licensed under GPL-2.0-or-later (and compatible with VLC's LGPL-2.1-or-later
//! / GPL-2.0-or-later module licensing).

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::prelude::*;

/// Supplementary view kind for collection view section headers (`NSCollectionElementKindSectionHeader`).
pub const VLC_COLLECTION_ELEMENT_KIND_SECTION_HEADER: &str = "NSCollectionElementKindSectionHeader";

/// Identifier for `VLCLibraryHeaderView` registered in `setupCollectionView:`.
pub const VLC_LIBRARY_HEADER_VIEW_IDENTIFIER: &str = "VLCLibraryHeaderViewIdentifier";

/// Supplementary detail view kind exposed by `VLCLibraryCollectionViewDataSource`.
pub const VLC_LIBRARY_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewKind";

/// Parent group categories mirroring `VLCMediaLibraryParentGroupType`.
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

/// Section/item coordinate mirroring `NSIndexPath` for collection view queries.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct VlcLibraryIndexPath {
    pub section: usize,
    pub item: usize,
}

impl VlcLibraryIndexPath {
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Lightweight represented item descriptor mirroring `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub library_id: i64,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

impl VlcLibraryRepresentedItem {
    pub const fn new(library_id: i64, parent_type: VlcMediaLibraryParentGroupType) -> Self {
        Self {
            library_id,
            parent_type,
        }
    }
}

/// Pure-Rust representation of `VLCMediaLibraryAlbum`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibraryAlbum {
    pub library_id: i64,
    pub title: String,
    pub summary: String,
    pub artist_name: String,
    pub genre_string: String,
    pub artist_id: i64,
    pub duration: VlcTick,
    pub year: u32,
    pub number_of_tracks: u32,
    pub number_of_present_tracks: u32,
    pub media_item_ids: Vec<i64>,
}

impl VlcMediaLibraryAlbum {
    pub fn new(library_id: i64, title: impl Into<String>, artist_name: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            artist_name: artist_name.into(),
            ..Self::default()
        }
    }

    pub fn with_duration_ms(mut self, duration_ms: i64) -> Self {
        self.duration = vlc_tick_from_ms(duration_ms.max(0));
        self
    }

    pub const fn duration_ms(&self) -> i64 {
        ms_from_vlc_tick(self.duration)
    }
}

/// Trait mirroring `@protocol VLCMediaLibraryAudioGroupProtocol`.
pub trait VlcMediaLibraryAudioGroup {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
    fn number_of_tracks(&self) -> u32;
    fn albums(&self) -> &[VlcMediaLibraryAlbum];
    fn matching_parent_type(&self) -> VlcMediaLibraryParentGroupType;
}

/// Concrete audio group model implementing `VlcMediaLibraryAudioGroup`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcAudioGroupEntry {
    pub library_id: i64,
    pub name: String,
    pub number_of_tracks: u32,
    pub albums: Vec<VlcMediaLibraryAlbum>,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

impl VlcAudioGroupEntry {
    pub fn new(
        library_id: i64,
        name: impl Into<String>,
        parent_type: VlcMediaLibraryParentGroupType,
        albums: Vec<VlcMediaLibraryAlbum>,
    ) -> Self {
        let number_of_tracks = albums
            .iter()
            .map(|album| album.number_of_tracks.max(album.media_item_ids.len() as u32))
            .sum();
        Self {
            library_id,
            name: name.into(),
            number_of_tracks,
            albums,
            parent_type,
        }
    }
}

impl VlcMediaLibraryAudioGroup for VlcAudioGroupEntry {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.name
    }

    fn number_of_tracks(&self) -> u32 {
        self.number_of_tracks
    }

    fn albums(&self) -> &[VlcMediaLibraryAlbum] {
        &self.albums
    }

    fn matching_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        self.parent_type
    }
}

/// Pure-Rust handle mirroring an attached `NSTableView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcTableViewHandle {
    pub name: String,
    pub reload_count: u64,
    pub reloaded_rows: Vec<usize>,
}

impl VlcTableViewHandle {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            reload_count: 0,
            reloaded_rows: Vec::new(),
        }
    }

    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }

    pub fn reload_row(&mut self, row: usize) {
        self.reloaded_rows.push(row);
    }
}

/// Pure-Rust handle mirroring an attached `NSCollectionView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcCollectionViewHandle {
    pub name: String,
    pub valid: bool,
    pub registered_supplementary_views: BTreeSet<(String, String)>,
    pub reload_count: u64,
}

impl VlcCollectionViewHandle {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            valid: true,
            registered_supplementary_views: BTreeSet::new(),
            reload_count: 0,
        }
    }

    pub fn register_supplementary_view(&mut self, kind: &str, identifier: &str) {
        self.registered_supplementary_views
            .insert((kind.to_owned(), identifier.to_owned()));
    }

    pub fn has_supplementary_view(&self, kind: &str, identifier: &str) -> bool {
        self.registered_supplementary_views
            .contains(&(kind.to_owned(), identifier.to_owned()))
    }

    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }
}

/// Trait mirroring `@protocol VLCLibraryDataSource`.
pub trait VlcLibraryDataSource {
    fn connect(&mut self);
    fn disconnect(&mut self);
}

/// Trait mirroring `@protocol VLCLibraryTableViewDataSource`.
pub trait VlcLibraryTableViewDataSource: VlcLibraryDataSource {
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType;
    fn number_of_rows(&self) -> usize;
    fn row_for_library_item(&self, library_id: i64) -> Option<usize>;
    fn album_at_row(&self, row: usize) -> Option<&VlcMediaLibraryAlbum>;
}

/// Trait mirroring `@protocol VLCLibraryCollectionViewDataSource`.
pub trait VlcLibraryCollectionViewDataSource: VlcLibraryDataSource {
    fn supplementary_detail_view_kind(&self) -> &str;
    fn number_of_sections(&self) -> usize;
    fn number_of_items_in_section(&self, section: usize) -> usize;
    fn library_item_at_index_path(&self, index_path: VlcLibraryIndexPath) -> Option<i64>;
    fn index_path_for_library_item(&self, library_id: i64) -> Option<VlcLibraryIndexPath>;
    fn represented_items_at_index_paths(
        &self,
        index_paths: &[VlcLibraryIndexPath],
    ) -> Vec<VlcLibraryRepresentedItem>;
    fn reload_data(&mut self);
}

/// Pure-Rust port of `@interface VLCLibraryAudioGroupDataSource`.
#[derive(Clone, Default)]
pub struct VlcLibraryAudioGroupDataSource {
    represented_audio_group: Option<Arc<dyn VlcMediaLibraryAudioGroup + Send + Sync>>,
    represented_list_of_albums: Vec<VlcMediaLibraryAlbum>,
    table_views: Vec<VlcTableViewHandle>,
    collection_view: Option<VlcCollectionViewHandle>,
    current_parent_type: VlcMediaLibraryParentGroupType,
    connected: bool,
}

impl std::fmt::Debug for VlcLibraryAudioGroupDataSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcLibraryAudioGroupDataSource")
            .field(
                "represented_audio_group_id",
                &self.represented_audio_group.as_ref().map(|g| g.library_id()),
            )
            .field(
                "represented_list_of_albums_len",
                &self.represented_list_of_albums.len(),
            )
            .field("table_views", &self.table_views)
            .field("collection_view", &self.collection_view)
            .field("current_parent_type", &self.current_parent_type)
            .field("connected", &self.connected)
            .finish()
    }
}

impl VlcLibraryAudioGroupDataSource {
    /// Initializes a new audio group data source and marks its notification wiring connected.
    pub fn new() -> Self {
        let mut instance = Self::default();
        instance.connect();
        instance
    }

    /// Mirrors `+ (void)setupCollectionView:(NSCollectionView *)collectionView;`.
    pub fn setup_collection_view(collection_view: &mut VlcCollectionViewHandle) -> VlcResult<()> {
        if !collection_view.valid {
            return Err(VlcError::InvalidArg(
                "Collection view must be valid".to_owned(),
            ));
        }
        collection_view.register_supplementary_view(
            VLC_COLLECTION_ELEMENT_KIND_SECTION_HEADER,
            VLC_LIBRARY_HEADER_VIEW_IDENTIFIER,
        );
        Ok(())
    }

    /// Returns the currently represented audio group, if any.
    pub fn represented_audio_group(
        &self,
    ) -> Option<&Arc<dyn VlcMediaLibraryAudioGroup + Send + Sync>> {
        self.represented_audio_group.as_ref()
    }

    /// Sets `representedAudioGroup`, refreshes `representedListOfAlbums`, and reloads views.
    pub fn set_represented_audio_group(
        &mut self,
        group: Option<Arc<dyn VlcMediaLibraryAudioGroup + Send + Sync>>,
    ) {
        self.represented_audio_group = group;
        self.reload_data();
    }

    /// Returns the cached list of albums (`representedListOfAlbums`, read-only).
    pub fn represented_list_of_albums(&self) -> &[VlcMediaLibraryAlbum] {
        &self.represented_list_of_albums
    }

    /// Returns the attached table views (`tableViews`).
    pub fn table_views(&self) -> &[VlcTableViewHandle] {
        &self.table_views
    }

    /// Replaces the attached table views and reloads them.
    pub fn set_table_views(&mut self, table_views: Vec<VlcTableViewHandle>) {
        self.table_views = table_views;
        self.reload_table_views();
    }

    /// Returns the attached collection view (`collectionView`), if set.
    pub fn collection_view(&self) -> Option<&VlcCollectionViewHandle> {
        self.collection_view.as_ref()
    }

    /// Sets the attached collection view and reloads it.
    pub fn set_collection_view(&mut self, collection_view: Option<VlcCollectionViewHandle>) {
        self.collection_view = collection_view;
        self.reload_collection_view();
    }

    /// Returns whether notification observers are currently connected.
    pub const fn is_connected(&self) -> bool {
        self.connected
    }

    /// Finds the album row containing the given media item ID (`rowContainingMediaItem:`).
    pub fn row_containing_media_item(&self, media_item_id: i64) -> Option<usize> {
        self.represented_list_of_albums
            .iter()
            .position(|album| album.media_item_ids.contains(&media_item_id))
    }

    /// Replaces an album at `row` and marks that row reloaded in attached table views.
    pub fn handle_album_update(
        &mut self,
        album: VlcMediaLibraryAlbum,
        row: usize,
    ) -> VlcResult<()> {
        let count = self.represented_list_of_albums.len();
        let slot = self.represented_list_of_albums.get_mut(row).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "album row {row} out of bounds (count = {count})"
            ))
        })?;
        *slot = album;
        for table_view in &mut self.table_views {
            table_view.reload_row(row);
        }
        self.reload_collection_view();
        Ok(())
    }

    /// Triggers a reload on all attached table views.
    pub fn reload_table_views(&mut self) {
        for table_view in &mut self.table_views {
            table_view.reload_data();
        }
    }

    /// Triggers a reload on the attached collection view, if present.
    pub fn reload_collection_view(&mut self) {
        if let Some(collection_view) = &mut self.collection_view {
            collection_view.reload_data();
        }
    }
}

impl VlcLibraryDataSource for VlcLibraryAudioGroupDataSource {
    fn connect(&mut self) {
        self.connected = true;
        self.reload_data();
    }

    fn disconnect(&mut self) {
        self.connected = false;
    }
}

impl VlcLibraryTableViewDataSource for VlcLibraryAudioGroupDataSource {
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        self.current_parent_type
    }

    fn number_of_rows(&self) -> usize {
        self.represented_list_of_albums.len()
    }

    fn row_for_library_item(&self, library_id: i64) -> Option<usize> {
        self.represented_list_of_albums
            .iter()
            .position(|album| album.library_id == library_id)
    }

    fn album_at_row(&self, row: usize) -> Option<&VlcMediaLibraryAlbum> {
        self.represented_list_of_albums.get(row)
    }
}

impl VlcLibraryCollectionViewDataSource for VlcLibraryAudioGroupDataSource {
    fn supplementary_detail_view_kind(&self) -> &str {
        VLC_LIBRARY_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND
    }

    fn number_of_sections(&self) -> usize {
        self.represented_list_of_albums.len()
    }

    fn number_of_items_in_section(&self, section: usize) -> usize {
        self.represented_list_of_albums
            .get(section)
            .map_or(0, |album| album.media_item_ids.len())
    }

    fn library_item_at_index_path(&self, index_path: VlcLibraryIndexPath) -> Option<i64> {
        self.represented_list_of_albums
            .get(index_path.section)
            .and_then(|album| album.media_item_ids.get(index_path.item))
            .copied()
    }

    fn index_path_for_library_item(&self, library_id: i64) -> Option<VlcLibraryIndexPath> {
        for (section, album) in self.represented_list_of_albums.iter().enumerate() {
            if let Some(item) = album.media_item_ids.iter().position(|&id| id == library_id) {
                return Some(VlcLibraryIndexPath::new(section, item));
            }
        }
        None
    }

    fn represented_items_at_index_paths(
        &self,
        index_paths: &[VlcLibraryIndexPath],
    ) -> Vec<VlcLibraryRepresentedItem> {
        index_paths
            .iter()
            .filter_map(|&path| {
                self.library_item_at_index_path(path).map(|library_id| {
                    VlcLibraryRepresentedItem::new(library_id, self.current_parent_type)
                })
            })
            .collect()
    }

    fn reload_data(&mut self) {
        if let Some(group) = &self.represented_audio_group {
            self.current_parent_type = group.matching_parent_type();
            self.represented_list_of_albums = group.albums().to_vec();
        } else {
            self.current_parent_type = VlcMediaLibraryParentGroupType::Unknown;
            self.represented_list_of_albums.clear();
        }
        self.reload_table_views();
        self.reload_collection_view();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_group() -> Arc<VlcAudioGroupEntry> {
        let mut album1 = VlcMediaLibraryAlbum::new(10, "Album One", "Artist A").with_duration_ms(180_000);
        album1.number_of_tracks = 2;
        album1.media_item_ids = vec![101, 102];

        let mut album2 = VlcMediaLibraryAlbum::new(20, "Album Two", "Artist A").with_duration_ms(240_000);
        album2.number_of_tracks = 1;
        album2.media_item_ids = vec![201];

        Arc::new(VlcAudioGroupEntry::new(
            1,
            "Artist A",
            VlcMediaLibraryParentGroupType::Artist,
            vec![album1, album2],
        ))
    }

    #[test]
    fn test_setup_collection_view_registers_header() {
        let mut cv = VlcCollectionViewHandle::new("albums_grid");
        assert!(VlcLibraryAudioGroupDataSource::setup_collection_view(&mut cv).is_ok());
        assert!(cv.has_supplementary_view(
            VLC_COLLECTION_ELEMENT_KIND_SECTION_HEADER,
            VLC_LIBRARY_HEADER_VIEW_IDENTIFIER,
        ));

        let mut invalid = VlcCollectionViewHandle::new("invalid");
        invalid.valid = false;
        assert!(matches!(
            VlcLibraryAudioGroupDataSource::setup_collection_view(&mut invalid),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn test_set_represented_audio_group_and_reload() {
        let mut ds = VlcLibraryAudioGroupDataSource::new();
        assert!(ds.is_connected());
        assert_eq!(ds.current_parent_type(), VlcMediaLibraryParentGroupType::Unknown);

        ds.set_table_views(vec![VlcTableViewHandle::new("main_table")]);
        ds.set_collection_view(Some(VlcCollectionViewHandle::new("main_grid")));
        ds.set_represented_audio_group(Some(sample_group()));

        assert_eq!(ds.current_parent_type(), VlcMediaLibraryParentGroupType::Artist);
        assert_eq!(ds.represented_list_of_albums().len(), 2);
        assert_eq!(ds.represented_list_of_albums()[0].duration_ms(), 180_000);
        assert_eq!(ds.table_views()[0].reload_count, 2);
        assert_eq!(ds.collection_view().unwrap().reload_count, 2);
    }

    #[test]
    fn test_table_and_collection_view_data_source_queries() {
        let mut ds = VlcLibraryAudioGroupDataSource::new();
        ds.set_represented_audio_group(Some(sample_group()));

        assert_eq!(ds.number_of_rows(), 2);
        assert_eq!(ds.row_for_library_item(20), Some(1));
        assert_eq!(ds.row_for_library_item(999), None);
        assert_eq!(ds.row_containing_media_item(102), Some(0));
        assert_eq!(ds.row_containing_media_item(201), Some(1));
        assert_eq!(ds.album_at_row(0).map(|a| a.title.as_str()), Some("Album One"));

        assert_eq!(ds.number_of_sections(), 2);
        assert_eq!(ds.number_of_items_in_section(0), 2);
        assert_eq!(ds.number_of_items_in_section(1), 1);
        assert_eq!(
            ds.library_item_at_index_path(VlcLibraryIndexPath::new(0, 1)),
            Some(102)
        );
        assert_eq!(
            ds.index_path_for_library_item(201),
            Some(VlcLibraryIndexPath::new(1, 0))
        );

        let items = ds.represented_items_at_index_paths(&[
            VlcLibraryIndexPath::new(0, 0),
            VlcLibraryIndexPath::new(1, 0),
            VlcLibraryIndexPath::new(5, 0),
        ]);
        assert_eq!(
            items,
            vec![
                VlcLibraryRepresentedItem::new(101, VlcMediaLibraryParentGroupType::Artist),
                VlcLibraryRepresentedItem::new(201, VlcMediaLibraryParentGroupType::Artist),
            ]
        );
    }

    #[test]
    fn test_handle_album_update_bounds_and_disconnect() {
        let mut ds = VlcLibraryAudioGroupDataSource::new();
        ds.set_table_views(vec![VlcTableViewHandle::new("tv")]);
        ds.set_represented_audio_group(Some(sample_group()));

        let replacement = VlcMediaLibraryAlbum::new(10, "Album One (Remastered)", "Artist A");
        assert!(ds.handle_album_update(replacement, 0).is_ok());
        assert_eq!(
            ds.album_at_row(0).map(|a| a.title.as_str()),
            Some("Album One (Remastered)")
        );
        assert_eq!(ds.table_views()[0].reloaded_rows, vec![0]);

        let out_of_bounds = VlcMediaLibraryAlbum::new(99, "Invalid", "Nobody");
        assert!(matches!(
            ds.handle_album_update(out_of_bounds, 5),
            Err(VlcError::InvalidArg(_))
        ));

        ds.disconnect();
        assert!(!ds.is_connected());
    }
}
