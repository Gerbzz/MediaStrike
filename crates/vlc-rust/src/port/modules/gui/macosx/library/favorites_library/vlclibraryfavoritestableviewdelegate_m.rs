//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/favorites-library/VLCLibraryFavoritesTableViewDelegate.m`.
//!
//! Copyright (C) 2025 VLC authors and VideoLAN
//! Upstream Author: Claudio Cambra <developer@claudiocambra.com>
//!
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later),
//! matching the upstream `VLCLibraryFavoritesTableViewDelegate.m` / `.h` provenance.

use std::collections::HashMap;
use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// Cell identifier used when rendering `VLCMediaLibraryAlbum` rows.
/// Matches `VLCAudioLibraryCellIdentifier` in `VLCLibraryAlbumTableCellView.m`.
pub const VLC_AUDIO_LIBRARY_CELL_IDENTIFIER: &str = "VLCAudioLibraryCellIdentifier";

/// Default cell identifier used for non-album library rows.
/// Matches `VLCLibraryTableCellViewIdentifier` in `VLCLibraryTableCellView.m`.
pub const VLC_LIBRARY_TABLE_CELL_VIEW_IDENTIFIER: &str = "VLCLibraryTableCellViewIdentifier";

/// Default minimum height for `VLCLibraryAlbumTableCellView` rows in points.
/// Matches `VLCLibraryAlbumTableCellViewDefaultHeight` (`168.0`).
pub const VLC_LIBRARY_ALBUM_TABLE_CELL_VIEW_DEFAULT_HEIGHT: f64 = 168.0;

/// Default single-track row height inside an album table cell view.
pub const VLC_LIBRARY_INTERNAL_MEDIA_ITEM_ROW_HEIGHT: f64 = 32.0;

/// Intercell spacing between tracks inside an album table cell view.
pub const VLC_LIBRARY_INTERNAL_MEDIA_ITEM_INTERCELL_SPACING: f64 = 2.0;

/// Opaque identifier distinguishing `NSTableView` instances (e.g., master vs. detail).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct TableViewId(pub u64);

/// Parent group context mirroring `VLCMediaLibraryParentGroupType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown = 0,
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

/// Discriminator matching Objective-C class checks (`isKindOfClass:`) on `id<VLCMediaLibraryItemProtocol>`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMediaLibraryItemKind {
    MediaItem,
    Album,
    Artist,
    Genre,
    Show,
    Playlist,
    Group,
    Folder,
}

/// Album metadata used for row-height computation and album cell rendering.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryAlbum {
    pub id: i64,
    pub title: String,
    pub artist_name: String,
    pub year: u32,
    pub number_of_tracks: usize,
    pub duration: VlcTick,
    pub is_favorite: bool,
}

impl VlcMediaLibraryAlbum {
    pub fn new(id: i64, title: impl Into<String>, number_of_tracks: usize) -> Self {
        Self {
            id,
            title: title.into(),
            artist_name: String::new(),
            year: 0,
            number_of_tracks,
            duration: VLC_TICK_INVALID,
            is_favorite: false,
        }
    }
}

/// Layout metrics mirroring the nib-cached geometry used in
/// `+[VLCLibraryAlbumTableCellView heightForAlbum:]`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct AlbumCellLayoutMetrics {
    pub default_height: f64,
    pub large_spacing: f64,
    pub medium_spacing: f64,
    pub small_spacing: f64,
    pub album_name_height: f64,
    pub artist_name_height: f64,
    pub artwork_height: f64,
    pub summary_height: f64,
    pub year_height: f64,
    pub track_row_height: f64,
    pub track_intercell_spacing: f64,
}

impl Default for AlbumCellLayoutMetrics {
    fn default() -> Self {
        Self {
            default_height: VLC_LIBRARY_ALBUM_TABLE_CELL_VIEW_DEFAULT_HEIGHT,
            large_spacing: 16.0,
            medium_spacing: 8.0,
            small_spacing: 4.0,
            album_name_height: 22.0,
            artist_name_height: 18.0,
            artwork_height: 112.0,
            summary_height: 16.0,
            year_height: 14.0,
            track_row_height: VLC_LIBRARY_INTERNAL_MEDIA_ITEM_ROW_HEIGHT,
            track_intercell_spacing: VLC_LIBRARY_INTERNAL_MEDIA_ITEM_INTERCELL_SPACING,
        }
    }
}

impl AlbumCellLayoutMetrics {
    /// Computes `+[VLCLibraryAlbumTableCellView heightForAlbum:]`.
    pub fn height_for_album(&self, album: &VlcMediaLibraryAlbum) -> f64 {
        let artwork_and_secondary_labels_height = self.large_spacing
            + self.artwork_height
            + self.medium_spacing
            + self.summary_height
            + self.small_spacing
            + self.year_height
            + self.large_spacing;

        let tracks_height = (album.number_of_tracks as f64)
            * (self.track_row_height + self.track_intercell_spacing);

        let title_and_table_view_height = self.large_spacing
            + self.album_name_height
            + self.small_spacing
            + self.artist_name_height
            + self.medium_spacing
            + tracks_height
            + self.large_spacing;

        title_and_table_view_height
            .max(artwork_and_secondary_labels_height)
            .max(self.default_height)
    }
}

/// Pure-Rust representation of `id<VLCMediaLibraryItemProtocol>`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryItem {
    pub id: i64,
    pub kind: VlcMediaLibraryItemKind,
    pub display_string: String,
    pub primary_detail_string: String,
    pub secondary_detail_string: String,
    pub duration: VlcTick,
    pub is_favorite: bool,
    pub album: Option<VlcMediaLibraryAlbum>,
    pub meta: VlcMeta,
}

impl VlcMediaLibraryItem {
    pub fn new(id: i64, kind: VlcMediaLibraryItemKind, display_string: impl Into<String>) -> Self {
        Self {
            id,
            kind,
            display_string: display_string.into(),
            primary_detail_string: String::new(),
            secondary_detail_string: String::new(),
            duration: VLC_TICK_INVALID,
            is_favorite: false,
            album: None,
            meta: VlcMeta::new(),
        }
    }

    pub fn from_album(album: VlcMediaLibraryAlbum) -> Self {
        Self {
            id: album.id,
            kind: VlcMediaLibraryItemKind::Album,
            display_string: album.title.clone(),
            primary_detail_string: album.artist_name.clone(),
            secondary_detail_string: if album.year > 0 {
                album.year.to_string()
            } else {
                String::new()
            },
            duration: album.duration,
            is_favorite: album.is_favorite,
            album: Some(album),
            meta: VlcMeta::new(),
        }
    }

    /// Mirrors `[libraryItem isKindOfClass:VLCMediaLibraryAlbum.class]`.
    pub fn is_album(&self) -> bool {
        self.kind == VlcMediaLibraryItemKind::Album || self.album.is_some()
    }

    /// Returns the album payload if this item is a `VLCMediaLibraryAlbum`.
    pub fn as_album(&self) -> Option<VlcMediaLibraryAlbum> {
        if let Some(album) = &self.album {
            Some(album.clone())
        } else if self.kind == VlcMediaLibraryItemKind::Album {
            let mut album = VlcMediaLibraryAlbum::new(self.id, self.display_string.clone(), 0);
            album.artist_name = self.primary_detail_string.clone();
            album.duration = self.duration;
            album.is_favorite = self.is_favorite;
            Some(album)
        } else {
            None
        }
    }
}

/// Pure-Rust representation of `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcMediaLibraryItem,
    pub parent_type: VlcMediaLibraryParentGroupType,
    pub parent_item: Option<Box<VlcMediaLibraryItem>>,
    pub position_in_parent: isize,
}

impl VlcLibraryRepresentedItem {
    /// Mirrors `-[VLCLibraryRepresentedItem initWithItem:parentType:]`.
    pub fn new(item: VlcMediaLibraryItem, parent_type: VlcMediaLibraryParentGroupType) -> Self {
        Self {
            item,
            parent_type,
            parent_item: None,
            position_in_parent: 0,
        }
    }

    /// Mirrors `-[VLCLibraryRepresentedItem initWithItem:parentType:parentItem:positionInParent:]`.
    pub fn with_parent(
        item: VlcMediaLibraryItem,
        parent_type: VlcMediaLibraryParentGroupType,
        parent_item: Option<VlcMediaLibraryItem>,
        position_in_parent: isize,
    ) -> Self {
        Self {
            item,
            parent_type,
            parent_item: parent_item.map(Box::new),
            position_in_parent,
        }
    }
}

/// Pure-Rust representation of `NSView<VLCLibraryTableCellViewProtocol>`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryTableCellView {
    pub identifier: String,
    pub represented_item: Option<VlcLibraryRepresentedItem>,
    pub from_super_fallback: bool,
}

impl VlcLibraryTableCellView {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            represented_item: None,
            from_super_fallback: false,
        }
    }

    /// Mirrors `-[cellView setRepresentedItem:representedItem]`.
    pub fn set_represented_item(&mut self, represented_item: VlcLibraryRepresentedItem) {
        self.represented_item = Some(represented_item);
    }
}

/// Minimal `NSTableColumn` descriptor passed to `tableView:viewForTableColumn:row:`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcTableColumn {
    pub identifier: String,
}

impl VlcTableColumn {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
        }
    }
}

/// Notification payload mirroring `NSNotification` for `tableViewSelectionDidChange:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TableSelectionNotification {
    pub table_view_id: TableViewId,
    pub selected_row: Option<isize>,
}

/// Protocol mirroring `VLCLibraryTableViewDataSource`.
pub trait VlcLibraryTableViewDataSource {
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType;

    fn library_item_at_row(
        &self,
        row: isize,
        table_view_id: TableViewId,
    ) -> Option<VlcMediaLibraryItem>;

    fn row_for_library_item(&self, item: &VlcMediaLibraryItem) -> Option<isize> {
        let _ = item;
        None
    }
}

/// Favorites-specific operations on `VLCLibraryFavoritesDataSource`.
pub trait VlcLibraryFavoritesDataSourceOps: VlcLibraryTableViewDataSource {
    fn master_table_view_id(&self) -> Option<TableViewId>;
    fn update_header_for_master_selection(&mut self);
    fn header_update_count(&self) -> usize;
}

/// Concrete in-memory `VLCLibraryFavoritesDataSource` model for table view delegation.
#[derive(Debug, Clone)]
pub struct VlcLibraryFavoritesDataSource {
    pub master_table_view_id: Option<TableViewId>,
    pub detail_table_view_id: Option<TableViewId>,
    pub parent_type: VlcMediaLibraryParentGroupType,
    pub master_items: Vec<VlcMediaLibraryItem>,
    pub detail_items: Vec<VlcMediaLibraryItem>,
    pub header_update_count: usize,
}

impl VlcLibraryFavoritesDataSource {
    pub fn new(
        master_table_view_id: TableViewId,
        detail_table_view_id: Option<TableViewId>,
    ) -> Self {
        Self {
            master_table_view_id: Some(master_table_view_id),
            detail_table_view_id,
            parent_type: VlcMediaLibraryParentGroupType::AllFavorites,
            master_items: Vec::new(),
            detail_items: Vec::new(),
            header_update_count: 0,
        }
    }
}

impl VlcLibraryTableViewDataSource for VlcLibraryFavoritesDataSource {
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        self.parent_type
    }

    fn library_item_at_row(
        &self,
        row: isize,
        table_view_id: TableViewId,
    ) -> Option<VlcMediaLibraryItem> {
        if row < 0 {
            return None;
        }
        let idx = row as usize;
        if Some(table_view_id) == self.master_table_view_id {
            self.master_items.get(idx).cloned()
        } else if Some(table_view_id) == self.detail_table_view_id {
            self.detail_items.get(idx).cloned()
        } else {
            None
        }
    }

    fn row_for_library_item(&self, item: &VlcMediaLibraryItem) -> Option<isize> {
        self.master_items
            .iter()
            .position(|candidate| candidate.id == item.id && candidate.kind == item.kind)
            .map(|idx| idx as isize)
    }
}

impl VlcLibraryFavoritesDataSourceOps for VlcLibraryFavoritesDataSource {
    fn master_table_view_id(&self) -> Option<TableViewId> {
        self.master_table_view_id
    }

    fn update_header_for_master_selection(&mut self) {
        self.header_update_count += 1;
    }

    fn header_update_count(&self) -> usize {
        self.header_update_count
    }
}

/// Generic `VLCLibraryTableViewDataSource` implementation (non-favorites data source).
#[derive(Debug, Clone)]
pub struct GenericLibraryTableViewDataSource {
    pub parent_type: VlcMediaLibraryParentGroupType,
    pub items_by_table: HashMap<TableViewId, Vec<VlcMediaLibraryItem>>,
}

impl GenericLibraryTableViewDataSource {
    pub fn new(parent_type: VlcMediaLibraryParentGroupType) -> Self {
        Self {
            parent_type,
            items_by_table: HashMap::new(),
        }
    }
}

impl VlcLibraryTableViewDataSource for GenericLibraryTableViewDataSource {
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        self.parent_type
    }

    fn library_item_at_row(
        &self,
        row: isize,
        table_view_id: TableViewId,
    ) -> Option<VlcMediaLibraryItem> {
        if row < 0 {
            return None;
        }
        self.items_by_table
            .get(&table_view_id)
            .and_then(|items| items.get(row as usize))
            .cloned()
    }
}

/// Distinguishes `tableView.dataSource` runtime types checked via
/// `isKindOfClass:` and `conformsToProtocol:`.
pub enum TableViewDataSource {
    None,
    NonVlc,
    Library(Box<dyn VlcLibraryTableViewDataSource>),
    Favorites(Box<dyn VlcLibraryFavoritesDataSourceOps>),
}

impl fmt::Debug for TableViewDataSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => write!(f, "TableViewDataSource::None"),
            Self::NonVlc => write!(f, "TableViewDataSource::NonVlc"),
            Self::Library(_) => write!(f, "TableViewDataSource::Library(..)"),
            Self::Favorites(_) => write!(f, "TableViewDataSource::Favorites(..)"),
        }
    }
}

impl TableViewDataSource {
    /// Mirrors `[tableView.dataSource conformsToProtocol:@protocol(VLCLibraryTableViewDataSource)]`.
    pub fn as_vlc_data_source(&self) -> Option<&dyn VlcLibraryTableViewDataSource> {
        match self {
            Self::Library(ds) => Some(ds.as_ref()),
            Self::Favorites(ds) => Some(ds.as_ref()),
            Self::None | Self::NonVlc => None,
        }
    }

    /// Mirrors `[tableView.dataSource isKindOfClass:VLCLibraryFavoritesDataSource.class]`.
    pub fn as_favorites_data_source_mut(&mut self) -> Option<&mut dyn VlcLibraryFavoritesDataSourceOps> {
        match self {
            Self::Favorites(ds) => Some(ds.as_mut()),
            Self::None | Self::NonVlc | Self::Library(_) => None,
        }
    }
}

/// Pure-Rust representation of `NSTableView` as used by `VLCLibraryFavoritesTableViewDelegate`.
#[derive(Debug)]
pub struct VlcTableView {
    pub id: TableViewId,
    pub row_height: f64,
    pub data_source: TableViewDataSource,
    pub registered_cell_identifiers: Vec<String>,
}

impl VlcTableView {
    pub fn new(id: TableViewId, row_height: f64) -> Self {
        Self {
            id,
            row_height,
            data_source: TableViewDataSource::None,
            registered_cell_identifiers: vec![
                VLC_AUDIO_LIBRARY_CELL_IDENTIFIER.to_string(),
                VLC_LIBRARY_TABLE_CELL_VIEW_IDENTIFIER.to_string(),
            ],
        }
    }

    /// Mirrors `[tableView makeViewWithIdentifier:cellIdentifier owner:self]`.
    pub fn make_view_with_identifier(&self, identifier: &str) -> Option<VlcLibraryTableCellView> {
        if self.registered_cell_identifiers.iter().any(|id| id == identifier) {
            Some(VlcLibraryTableCellView::new(identifier))
        } else {
            None
        }
    }
}

/// Superclass contract mirroring `VLCLibraryMasterDetailViewTableViewDelegate`.
pub trait MasterDetailSuperDelegate {
    fn super_table_view_selection_did_change(&mut self, notification: &TableSelectionNotification);

    fn super_view_for_table_column(
        &mut self,
        table_view: &VlcTableView,
        table_column: &VlcTableColumn,
        row: isize,
    ) -> Option<VlcLibraryTableCellView>;
}

/// Default superclass behavior for `VLCLibraryMasterDetailViewTableViewDelegate`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DefaultMasterDetailSuperDelegate {
    pub selection_change_count: usize,
    pub view_fallback_count: usize,
    pub last_selection_table: Option<TableViewId>,
}

impl MasterDetailSuperDelegate for DefaultMasterDetailSuperDelegate {
    fn super_table_view_selection_did_change(&mut self, notification: &TableSelectionNotification) {
        self.selection_change_count += 1;
        self.last_selection_table = Some(notification.table_view_id);
    }

    fn super_view_for_table_column(
        &mut self,
        table_view: &VlcTableView,
        table_column: &VlcTableColumn,
        _row: isize,
    ) -> Option<VlcLibraryTableCellView> {
        self.view_fallback_count += 1;
        let _ = table_view;
        let mut cell = VlcLibraryTableCellView::new(format!("super:{}", table_column.identifier));
        cell.from_super_fallback = true;
        Some(cell)
    }
}

/// Pure-Rust port of `VLCLibraryFavoritesTableViewDelegate`.
///
/// Subclass of `VLCLibraryMasterDetailViewTableViewDelegate` that:
/// 1. Updates the favorites header when selection changes in the favorites master table view.
/// 2. Creates album (`VLCAudioLibraryCellIdentifier`) or generic (`VLCLibraryTableCellViewIdentifier`)
///    table cells populated with a `VLCLibraryRepresentedItem`.
/// 3. Computes dynamic row heights for album items using `VLCLibraryAlbumTableCellView::heightForAlbum`.
#[derive(Debug)]
pub struct VlcLibraryFavoritesTableViewDelegate<S = DefaultMasterDetailSuperDelegate> {
    pub super_delegate: S,
    pub album_layout_metrics: AlbumCellLayoutMetrics,
}

impl Default for VlcLibraryFavoritesTableViewDelegate<DefaultMasterDetailSuperDelegate> {
    fn default() -> Self {
        Self::new(DefaultMasterDetailSuperDelegate::default())
    }
}

impl<S: MasterDetailSuperDelegate> VlcLibraryFavoritesTableViewDelegate<S> {
    pub fn new(super_delegate: S) -> Self {
        Self {
            super_delegate,
            album_layout_metrics: AlbumCellLayoutMetrics::default(),
        }
    }

    /// Mirrors `-[VLCLibraryFavoritesTableViewDelegate tableViewSelectionDidChange:]`.
    pub fn table_view_selection_did_change(
        &mut self,
        notification: &TableSelectionNotification,
        table_view: &mut VlcTableView,
    ) -> VlcResult<()> {
        if notification.table_view_id != table_view.id {
            return Err(VlcError::InvalidArg(
                "notification object table view ID does not match tableView".to_string(),
            ));
        }

        self.super_delegate
            .super_table_view_selection_did_change(notification);

        let table_id = table_view.id;
        let Some(favorites_data_source) = table_view.data_source.as_favorites_data_source_mut()
        else {
            return Ok(());
        };

        if favorites_data_source.master_table_view_id() == Some(table_id) {
            favorites_data_source.update_header_for_master_selection();
        }

        Ok(())
    }

    /// Mirrors `-[VLCLibraryFavoritesTableViewDelegate tableView:viewForTableColumn:row:]`.
    pub fn table_view_view_for_table_column(
        &mut self,
        table_view: &VlcTableView,
        table_column: &VlcTableColumn,
        row: isize,
    ) -> Option<VlcLibraryTableCellView> {
        let Some(vlc_data_source) = table_view.data_source.as_vlc_data_source() else {
            return self
                .super_delegate
                .super_view_for_table_column(table_view, table_column, row);
        };

        let library_item = vlc_data_source.library_item_at_row(row, table_view.id)?;

        let represented_item =
            VlcLibraryRepresentedItem::new(library_item.clone(), vlc_data_source.current_parent_type());

        let is_album = library_item.is_album();
        let cell_identifier = if is_album {
            VLC_AUDIO_LIBRARY_CELL_IDENTIFIER
        } else {
            VLC_LIBRARY_TABLE_CELL_VIEW_IDENTIFIER
        };

        let Some(mut cell_view) = table_view.make_view_with_identifier(cell_identifier) else {
            return self
                .super_delegate
                .super_view_for_table_column(table_view, table_column, row);
        };

        cell_view.set_represented_item(represented_item);
        Some(cell_view)
    }

    /// Mirrors `-[VLCLibraryFavoritesTableViewDelegate tableView:heightOfRow:]`.
    pub fn table_view_height_of_row(&self, table_view: &VlcTableView, row: isize) -> f64 {
        let Some(vlc_data_source) = table_view.data_source.as_vlc_data_source() else {
            return table_view.row_height;
        };

        let Some(library_item) = vlc_data_source.library_item_at_row(row, table_view.id) else {
            return table_view.row_height;
        };

        if let Some(album) = library_item.as_album() {
            return self.album_layout_metrics.height_for_album(&album);
        }

        table_view.row_height
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_did_change_updates_header_only_for_master_table() {
        let master_id = TableViewId(1);
        let detail_id = TableViewId(2);

        let mut delegate = VlcLibraryFavoritesTableViewDelegate::default();

        let mut master_table = VlcTableView::new(master_id, 44.0);
        master_table.data_source = TableViewDataSource::Favorites(Box::new(
            VlcLibraryFavoritesDataSource::new(master_id, Some(detail_id)),
        ));

        let master_notif = TableSelectionNotification {
            table_view_id: master_id,
            selected_row: Some(0),
        };
        delegate
            .table_view_selection_did_change(&master_notif, &mut master_table)
            .expect("valid master selection notification");

        assert_eq!(delegate.super_delegate.selection_change_count, 1);
        match &master_table.data_source {
            TableViewDataSource::Favorites(ds) => {
                assert_eq!(ds.header_update_count(), 1);
            }
            _ => panic!("expected Favorites data source"),
        }

        let mut detail_table = VlcTableView::new(detail_id, 44.0);
        detail_table.data_source = TableViewDataSource::Favorites(Box::new(
            VlcLibraryFavoritesDataSource::new(master_id, Some(detail_id)),
        ));
        let detail_notif = TableSelectionNotification {
            table_view_id: detail_id,
            selected_row: Some(0),
        };
        delegate
            .table_view_selection_did_change(&detail_notif, &mut detail_table)
            .expect("valid detail selection notification");
        assert_eq!(delegate.super_delegate.selection_change_count, 2);
        match &detail_table.data_source {
            TableViewDataSource::Favorites(ds) => {
                assert_eq!(ds.header_update_count(), 0);
            }
            _ => panic!("expected Favorites data source"),
        }

        let mut non_vlc_table = VlcTableView::new(TableViewId(3), 44.0);
        non_vlc_table.data_source = TableViewDataSource::NonVlc;
        delegate
            .table_view_selection_did_change(
                &TableSelectionNotification {
                    table_view_id: TableViewId(3),
                    selected_row: None,
                },
                &mut non_vlc_table,
            )
            .expect("non-VLC table still calls super and exits cleanly");
        assert_eq!(delegate.super_delegate.selection_change_count, 3);
    }

    #[test]
    fn view_for_table_column_selects_album_and_generic_cell_identifiers() {
        let master_id = TableViewId(10);
        let mut ds = VlcLibraryFavoritesDataSource::new(master_id, None);
        ds.parent_type = VlcMediaLibraryParentGroupType::FavoriteAudios;
        ds.master_items.push(VlcMediaLibraryItem::from_album(
            VlcMediaLibraryAlbum::new(1, "Favorite Album", 12),
        ));
        ds.master_items.push(VlcMediaLibraryItem::new(
            2,
            VlcMediaLibraryItemKind::MediaItem,
            "Favorite Video",
        ));

        let mut table = VlcTableView::new(master_id, 52.0);
        table.data_source = TableViewDataSource::Favorites(Box::new(ds));
        let col = VlcTableColumn::new("main");
        let mut delegate = VlcLibraryFavoritesTableViewDelegate::default();

        // Row 0: Album -> VLCAudioLibraryCellIdentifier
        let album_cell = delegate
            .table_view_view_for_table_column(&table, &col, 0)
            .expect("album cell view");
        assert_eq!(album_cell.identifier, VLC_AUDIO_LIBRARY_CELL_IDENTIFIER);
        assert!(!album_cell.from_super_fallback);
        let rep0 = album_cell.represented_item.expect("represented item set");
        assert_eq!(
            rep0.parent_type,
            VlcMediaLibraryParentGroupType::FavoriteAudios
        );
        assert_eq!(rep0.item.id, 1);

        // Row 1: MediaItem -> VLCLibraryTableCellViewIdentifier
        let media_cell = delegate
            .table_view_view_for_table_column(&table, &col, 1)
            .expect("media cell view");
        assert_eq!(media_cell.identifier, VLC_LIBRARY_TABLE_CELL_VIEW_IDENTIFIER);
        assert!(!media_cell.from_super_fallback);
        assert_eq!(
            media_cell.represented_item.expect("represented item").item.id,
            2
        );

        // Out-of-bounds row returns None directly without super fallback
        assert!(delegate.table_view_view_for_table_column(&table, &col, 99).is_none());
        assert_eq!(delegate.super_delegate.view_fallback_count, 0);
    }

    #[test]
    fn view_for_table_column_falls_back_to_super_when_non_vlc_or_missing_cell() {
        let table_id = TableViewId(20);
        let col = VlcTableColumn::new("col0");
        let mut delegate = VlcLibraryFavoritesTableViewDelegate::default();

        // Non-VLC data source delegates to super
        let mut non_vlc_table = VlcTableView::new(table_id, 40.0);
        non_vlc_table.data_source = TableViewDataSource::NonVlc;
        let fallback1 = delegate
            .table_view_view_for_table_column(&non_vlc_table, &col, 0)
            .expect("super fallback cell");
        assert!(fallback1.from_super_fallback);
        assert_eq!(delegate.super_delegate.view_fallback_count, 1);

        // Missing registered cell identifier delegates to super
        let mut ds = GenericLibraryTableViewDataSource::new(VlcMediaLibraryParentGroupType::Album);
        ds.items_by_table.insert(
            table_id,
            vec![VlcMediaLibraryItem::from_album(VlcMediaLibraryAlbum::new(
                42,
                "Test Album",
                4,
            ))],
        );
        let mut table = VlcTableView::new(table_id, 40.0);
        table.registered_cell_identifiers.clear();
        table.data_source = TableViewDataSource::Library(Box::new(ds));
        let fallback2 = delegate
            .table_view_view_for_table_column(&table, &col, 0)
            .expect("super fallback when makeViewWithIdentifier returns None");
        assert!(fallback2.from_super_fallback);
        assert_eq!(delegate.super_delegate.view_fallback_count, 2);
    }

    #[test]
    fn height_of_row_computes_album_height_and_falls_back_to_table_row_height() {
        let table_id = TableViewId(30);
        let mut ds = VlcLibraryFavoritesDataSource::new(table_id, None);
        ds.master_items.push(VlcMediaLibraryItem::from_album(
            VlcMediaLibraryAlbum::new(100, "Short Album", 1),
        ));
        ds.master_items.push(VlcMediaLibraryItem::from_album(
            VlcMediaLibraryAlbum::new(101, "Double LP", 12),
        ));
        ds.master_items.push(VlcMediaLibraryItem::new(
            102,
            VlcMediaLibraryItemKind::MediaItem,
            "Single Track",
        ));

        let mut table = VlcTableView::new(table_id, 48.0);
        table.data_source = TableViewDataSource::Favorites(Box::new(ds));

        let mut delegate = VlcLibraryFavoritesTableViewDelegate::default();

        // With default layout metrics, a 1-track album is bounded by artwork + secondary labels:
        // 16 + 112 + 8 + 16 + 4 + 14 + 16 = 186.0 (exceeds defaultHeight 168.0).
        assert_eq!(delegate.table_view_height_of_row(&table, 0), 186.0);

        // Long album (12 tracks) expands beyond both artwork and defaultHeight:
        // 16 + 22 + 4 + 18 + 8 + 12 * (32 + 2) + 16 = 492.0.
        let long_height = delegate.table_view_height_of_row(&table, 1);
        assert_eq!(long_height, 492.0);
        assert!(long_height > VLC_LIBRARY_ALBUM_TABLE_CELL_VIEW_DEFAULT_HEIGHT);

        // With compact artwork height (80.0 -> artwork + labels = 154.0, title + 1 track = 118.0),
        // short album clamps to defaultHeight (168.0).
        delegate.album_layout_metrics.artwork_height = 80.0;
        assert_eq!(
            delegate.table_view_height_of_row(&table, 0),
            VLC_LIBRARY_ALBUM_TABLE_CELL_VIEW_DEFAULT_HEIGHT
        );

        // Non-album row uses tableView.rowHeight
        assert_eq!(delegate.table_view_height_of_row(&table, 2), 48.0);

        // Missing row / non-VLC data source uses tableView.rowHeight
        assert_eq!(delegate.table_view_height_of_row(&table, 99), 48.0);
        table.data_source = TableViewDataSource::NonVlc;
        assert_eq!(delegate.table_view_height_of_row(&table, 0), 48.0);
    }
}
