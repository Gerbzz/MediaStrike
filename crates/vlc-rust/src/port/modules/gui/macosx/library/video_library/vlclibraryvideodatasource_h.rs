//! Pure-Rust port of `modules/gui/macosx/library/video-library/VLCLibraryVideoDataSource.h`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/video-library/VLCLibraryVideoDataSource.h`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Author: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later);
//!   compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later licensing.
//!
//! This module declares the pure-Rust equivalent of `VLCLibraryVideoDataSource`,
//! its notification constant (`VLCLibraryVideoDataSourceDisplayedCollectionChangedNotification`),
//! the Cocoa/AppKit data-source protocols it conforms to
//! (`VLCLibraryConnectableDataSource`, `VLCLibrarySectionedTableViewDataSource`,
//! and `VLCLibraryCollectionViewDataSource`), and its sectioned video/recents
//! collection and flattened table-view backing model.

use std::collections::BTreeSet;

use crate::prelude::*;

/// Notification emitted when the displayed video collection changes
/// (`VLCLibraryVideoDataSourceDisplayedCollectionChangedNotification`).
pub const VLC_LIBRARY_VIDEO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION: &str =
    "VLCLibraryVideoDataSourceDisplayedCollectionChangedNotification";

/// Supplementary detail view kind identifier used by video collection views
/// (`VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind`).
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind";

/// Parent group category for a media library item or section
/// (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown,
    RecentVideos,
    VideoLibrary,
    AudioRoot,
    VideoRoot,
    Album,
    Artist,
    Genre,
    Playlist,
    Group,
    Show,
    Folder,
}

/// Collection view item aspect ratio (`VLCLibraryCollectionViewItemAspectRatio`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryCollectionViewItemAspectRatio {
    #[default]
    DefaultItem,
    VideoItem,
}

/// Identifies a section and item index inside a collection view (`NSIndexPath`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct VlcIndexPath {
    pub section: usize,
    pub item: usize,
}

impl VlcIndexPath {
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Protocol surface for media library items (`VLCMediaLibraryItemProtocol`).
pub trait VlcMediaLibraryItemProtocol {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
    fn primary_detail_string(&self) -> &str;
    fn item_kind(&self) -> &str;
    fn media_items(&self) -> &[VlcMediaLibraryMediaItem];
}

/// Concrete pure-Rust media library item (`VLCMediaLibraryMediaItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub item_kind: String,
    pub display_string: String,
    pub primary_detail_string: String,
    pub duration: VlcTick,
    pub media_items: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcMediaLibraryMediaItem {
    pub fn new(
        library_id: i64,
        item_kind: impl Into<String>,
        display_string: impl Into<String>,
        primary_detail_string: impl Into<String>,
    ) -> Self {
        Self {
            library_id,
            item_kind: item_kind.into(),
            display_string: display_string.into(),
            primary_detail_string: primary_detail_string.into(),
            duration: VLC_TICK_INVALID,
            media_items: Vec::new(),
        }
    }

    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }

    pub fn with_media_items(mut self, media_items: Vec<VlcMediaLibraryMediaItem>) -> Self {
        self.media_items = media_items;
        self
    }
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryMediaItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }

    fn primary_detail_string(&self) -> &str {
        &self.primary_detail_string
    }

    fn item_kind(&self) -> &str {
        &self.item_kind
    }

    fn media_items(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.media_items
    }
}

/// Wrapper pairing a library item with its parent grouping context
/// (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcMediaLibraryMediaItem,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

impl VlcLibraryRepresentedItem {
    pub fn new(item: VlcMediaLibraryMediaItem, parent_type: VlcMediaLibraryParentGroupType) -> Self {
        Self { item, parent_type }
    }
}

/// Pure-Rust representation of `VLCLibraryModel` providing recent and video media lists.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryModel {
    pub recent_media: Vec<VlcMediaLibraryMediaItem>,
    pub video_media: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcLibraryModel {
    pub fn new(
        recent_media: Vec<VlcMediaLibraryMediaItem>,
        video_media: Vec<VlcMediaLibraryMediaItem>,
    ) -> Self {
        Self {
            recent_media,
            video_media,
        }
    }

    pub fn list_of_recent_media(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.recent_media
    }

    pub fn list_of_video_media(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.video_media
    }
}

/// Recorded update operation applied to a table view (`NSTableView`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum TableViewUpdate {
    FullReload,
    ReloadRows(Vec<usize>),
}

/// Pure-Rust representation of an attached `NSTableView` (`tableView` property).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcTableViewState {
    pub reload_count: u64,
    pub updates: Vec<TableViewUpdate>,
}

impl VlcTableViewState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
        self.updates.push(TableViewUpdate::FullReload);
    }

    pub fn reload_data_for_rows(&mut self, rows: Vec<usize>) {
        self.updates.push(TableViewUpdate::ReloadRows(rows));
    }
}

/// Recorded update operation applied to a collection view (`NSCollectionView`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum CollectionViewUpdate {
    FullReload,
    ReloadItems(Vec<VlcIndexPath>),
    DeleteItems(Vec<VlcIndexPath>),
}

/// Pure-Rust representation of an attached `NSCollectionView` (`collectionView` property).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcCollectionViewState {
    pub reload_count: u64,
    pub layout_reset_count: u64,
    pub updates: Vec<CollectionViewUpdate>,
}

impl VlcCollectionViewState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset_layout(&mut self) {
        self.layout_reset_count = self.layout_reset_count.saturating_add(1);
    }

    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
        self.updates.push(CollectionViewUpdate::FullReload);
    }

    pub fn reload_items_at_index_paths(&mut self, index_paths: Vec<VlcIndexPath>) {
        self.updates
            .push(CollectionViewUpdate::ReloadItems(index_paths));
    }

    pub fn delete_items_at_index_paths(&mut self, index_paths: Vec<VlcIndexPath>) {
        self.updates
            .push(CollectionViewUpdate::DeleteItems(index_paths));
    }
}

/// Represents one row in the flattened video table view model
/// (`VLCLibraryVideoFlattenedRow`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcLibraryVideoFlattenedRow {
    pub is_header: bool,
    pub parent_type: VlcMediaLibraryParentGroupType,
    pub item_index: Option<usize>,
}

impl VlcLibraryVideoFlattenedRow {
    pub const fn header_for_group(group: VlcMediaLibraryParentGroupType) -> Self {
        Self {
            is_header: true,
            parent_type: group,
            item_index: None,
        }
    }

    pub const fn item_at_index(index: usize, group: VlcMediaLibraryParentGroupType) -> Self {
        Self {
            is_header: false,
            parent_type: group,
            item_index: Some(index),
        }
    }
}

/// Base library data source lifecycle protocol (`VLCLibraryDataSource`).
pub trait VlcLibraryDataSource {
    fn connect(&mut self) {}
    fn disconnect(&mut self) {}
}

/// Connectable library data source protocol (`VLCLibraryConnectableDataSource`).
pub trait VlcLibraryConnectableDataSource: VlcLibraryDataSource {
    fn connect(&mut self);
    fn disconnect(&mut self);
}

/// Table view data source protocol (`VLCLibraryTableViewDataSource`).
pub trait VlcLibraryTableViewDataSource: VlcLibraryDataSource {
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType;

    fn row_for_library_item(&self, library_item: &dyn VlcMediaLibraryItemProtocol) -> Option<usize>;

    fn library_item_at_row(&self, row: usize) -> Option<&VlcMediaLibraryMediaItem>;

    fn number_of_rows_in_table_view(&self) -> usize;

    fn represented_item_at_row(&self, row: usize) -> Option<VlcLibraryRepresentedItem> {
        let item = self.library_item_at_row(row)?;
        Some(VlcLibraryRepresentedItem::new(
            item.clone(),
            self.current_parent_type(),
        ))
    }
}

/// Sectioned flat table view data source protocol
/// (`VLCLibrarySectionedTableViewDataSource`).
pub trait VlcLibrarySectionedTableViewDataSource: VlcLibraryTableViewDataSource {
    fn is_header_row(&self, row: usize) -> bool;

    fn title_for_row(&self, row: usize) -> String;

    fn represented_item_for_header_row(&self, _row: usize) -> Option<VlcLibraryRepresentedItem> {
        None
    }
}

/// Collection view data source protocol (`VLCLibraryCollectionViewDataSource`).
pub trait VlcLibraryCollectionViewDataSource: VlcLibraryDataSource {
    fn supplementary_detail_view_kind(&self) -> Option<&str>;

    fn library_item_at_index_path(
        &self,
        index_path: VlcIndexPath,
    ) -> Option<&VlcMediaLibraryMediaItem>;

    fn index_path_for_library_item(
        &self,
        library_item: &dyn VlcMediaLibraryItemProtocol,
    ) -> Option<VlcIndexPath>;

    fn represented_items_at_index_paths(
        &self,
        index_paths: &BTreeSet<VlcIndexPath>,
    ) -> Vec<VlcLibraryRepresentedItem>;

    fn reload_data(&mut self) -> VlcResult<()>;

    fn number_of_sections_in_collection_view(&self) -> usize {
        1
    }

    fn number_of_items_in_section(&self, section: usize) -> usize;

    fn aspect_ratio_for_section(
        &self,
        _section: usize,
    ) -> VlcLibraryCollectionViewItemAspectRatio {
        VlcLibraryCollectionViewItemAspectRatio::DefaultItem
    }
}

/// Video library data source bridging `VLCLibraryModel` with `NSCollectionView`
/// and sectioned `NSTableView` (`VLCLibraryVideoDataSource`).
#[derive(Debug, Clone, Default)]
pub struct VlcLibraryVideoDataSource {
    library_model: Option<VlcLibraryModel>,
    collection_view: Option<VlcCollectionViewState>,
    table_view: Option<VlcTableViewState>,
    recents_array: Vec<VlcMediaLibraryMediaItem>,
    library_array: Vec<VlcMediaLibraryMediaItem>,
    flattened_rows: Vec<VlcLibraryVideoFlattenedRow>,
    connected: bool,
    notifications_posted: Vec<String>,
}

impl VlcLibraryVideoDataSource {
    /// Creates a new disconnected video data source with empty backing arrays.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_connected(&self) -> bool {
        self.connected
    }

    pub fn library_model(&self) -> Option<&VlcLibraryModel> {
        self.library_model.as_ref()
    }

    pub fn library_model_mut(&mut self) -> Option<&mut VlcLibraryModel> {
        self.library_model.as_mut()
    }

    pub fn set_library_model(&mut self, library_model: Option<VlcLibraryModel>) {
        self.library_model = library_model;
    }

    pub fn collection_view(&self) -> Option<&VlcCollectionViewState> {
        self.collection_view.as_ref()
    }

    pub fn collection_view_mut(&mut self) -> Option<&mut VlcCollectionViewState> {
        self.collection_view.as_mut()
    }

    pub fn set_collection_view(&mut self, collection_view: Option<VlcCollectionViewState>) {
        self.collection_view = collection_view;
    }

    pub fn table_view(&self) -> Option<&VlcTableViewState> {
        self.table_view.as_ref()
    }

    pub fn table_view_mut(&mut self) -> Option<&mut VlcTableViewState> {
        self.table_view.as_mut()
    }

    pub fn set_table_view(&mut self, table_view: Option<VlcTableViewState>) {
        self.table_view = table_view;
    }

    pub fn recents_array(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.recents_array
    }

    pub fn library_array(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.library_array
    }

    pub fn flattened_rows(&self) -> &[VlcLibraryVideoFlattenedRow] {
        &self.flattened_rows
    }

    pub fn notifications_posted(&self) -> &[String] {
        &self.notifications_posted
    }

    /// Reloads both recent and library media arrays from `library_model`,
    /// rebuilds the flattened table rows, reloads attached views, and records
    /// `VLCLibraryVideoDataSourceDisplayedCollectionChangedNotification`.
    pub fn reload_data(&mut self) {
        let Some(model) = self.library_model.as_ref() else {
            return;
        };

        if let Some(cv) = self.collection_view.as_mut() {
            cv.reset_layout();
        }

        self.recents_array = model.list_of_recent_media().to_vec();
        self.library_array = model.list_of_video_media().to_vec();

        self.rebuild_flattened_rows();

        if let Some(tv) = self.table_view.as_mut() {
            tv.reload_data();
        }
        if let Some(cv) = self.collection_view.as_mut() {
            cv.reload_data();
        }

        self.post_collection_changed_notification();
    }

    /// Returns `true` when at least one recent video item is loaded.
    pub fn recent_items_present(&self) -> bool {
        !self.recents_array.is_empty()
    }

    /// Maps a collection-view section index to its corresponding video group.
    pub fn row_to_video_group(&self, section: usize) -> VlcMediaLibraryParentGroupType {
        match (self.recent_items_present(), section) {
            (true, 0) => VlcMediaLibraryParentGroupType::RecentVideos,
            (true, 1) | (false, 0) => VlcMediaLibraryParentGroupType::VideoLibrary,
            _ => VlcMediaLibraryParentGroupType::Unknown,
        }
    }

    /// Maps a video group back to its collection-view section index.
    pub fn video_group_to_row(&self, video_group: VlcMediaLibraryParentGroupType) -> Option<usize> {
        match (self.recent_items_present(), video_group) {
            (true, VlcMediaLibraryParentGroupType::RecentVideos) => Some(0),
            (true, VlcMediaLibraryParentGroupType::VideoLibrary) => Some(1),
            (false, VlcMediaLibraryParentGroupType::VideoLibrary) => Some(0),
            _ => None,
        }
    }

    /// Returns the display title for a video group section.
    pub fn title_for_video_group(&self, video_group: VlcMediaLibraryParentGroupType) -> &'static str {
        match video_group {
            VlcMediaLibraryParentGroupType::RecentVideos => "Recents",
            VlcMediaLibraryParentGroupType::VideoLibrary => "Library",
            _ => "",
        }
    }

    /// Returns the parent group type associated with a flattened table row.
    pub fn parent_type_for_row(&self, row: usize) -> VlcMediaLibraryParentGroupType {
        self.flattened_rows
            .get(row)
            .map(|r| r.parent_type)
            .unwrap_or(VlcMediaLibraryParentGroupType::Unknown)
    }

    /// Updates a single media item inside the specified video group.
    pub fn reload_data_for_media_item(
        &mut self,
        media_item: VlcMediaLibraryMediaItem,
        group: VlcMediaLibraryParentGroupType,
    ) -> bool {
        let Some(item_index) = self.index_of_media_item(media_item.library_id, group) else {
            return false;
        };
        let flat_row = self.flattened_row_index_for_item_index(item_index, group);

        if let Some(target_array) = self.array_for_group_mut(group) {
            target_array[item_index] = media_item;
        }
        self.rebuild_flattened_rows();

        if let (Some(section), Some(cv)) =
            (self.video_group_to_row(group), self.collection_view.as_mut())
        {
            cv.reload_items_at_index_paths(vec![VlcIndexPath::new(section, item_index)]);
        }

        if let (Some(flat_idx), Some(tv)) = (flat_row, self.table_view.as_mut()) {
            tv.reload_data_for_rows(vec![flat_idx]);
        }

        self.post_collection_changed_notification();
        true
    }

    /// Removes a single media item from the specified video group.
    pub fn delete_data_for_media_item(
        &mut self,
        library_id: i64,
        group: VlcMediaLibraryParentGroupType,
    ) -> bool {
        let Some(item_index) = self.index_of_media_item(library_id, group) else {
            return false;
        };
        let flat_row = self.flattened_row_index_for_item_index(item_index, group);
        let section_before = self.video_group_to_row(group);

        if let Some(target_array) = self.array_for_group_mut(group) {
            target_array.remove(item_index);
        }
        self.rebuild_flattened_rows();

        if let (Some(section), Some(cv)) = (section_before, self.collection_view.as_mut()) {
            cv.delete_items_at_index_paths(vec![VlcIndexPath::new(section, item_index)]);
        }

        if let (Some(flat_idx), Some(tv)) = (flat_row, self.table_view.as_mut()) {
            tv.reload_data_for_rows(vec![flat_idx]);
        }

        self.post_collection_changed_notification();
        true
    }

    fn array_for_group(&self, group: VlcMediaLibraryParentGroupType) -> &[VlcMediaLibraryMediaItem] {
        match group {
            VlcMediaLibraryParentGroupType::RecentVideos => &self.recents_array,
            VlcMediaLibraryParentGroupType::VideoLibrary => &self.library_array,
            _ => &[],
        }
    }

    fn array_for_group_mut(
        &mut self,
        group: VlcMediaLibraryParentGroupType,
    ) -> Option<&mut Vec<VlcMediaLibraryMediaItem>> {
        match group {
            VlcMediaLibraryParentGroupType::RecentVideos => Some(&mut self.recents_array),
            VlcMediaLibraryParentGroupType::VideoLibrary => Some(&mut self.library_array),
            _ => None,
        }
    }

    fn index_of_media_item(
        &self,
        library_id: i64,
        group: VlcMediaLibraryParentGroupType,
    ) -> Option<usize> {
        self.array_for_group(group)
            .iter()
            .position(|item| item.library_id == library_id)
    }

    fn flattened_row_index_for_item_index(
        &self,
        item_index: usize,
        group: VlcMediaLibraryParentGroupType,
    ) -> Option<usize> {
        self.flattened_rows.iter().position(|flat_row| {
            !flat_row.is_header
                && flat_row.parent_type == group
                && flat_row.item_index == Some(item_index)
        })
    }

    fn rebuild_flattened_rows(&mut self) {
        let mut rows = Vec::new();

        if !self.recents_array.is_empty() {
            rows.push(VlcLibraryVideoFlattenedRow::header_for_group(
                VlcMediaLibraryParentGroupType::RecentVideos,
            ));
            for i in 0..self.recents_array.len() {
                rows.push(VlcLibraryVideoFlattenedRow::item_at_index(
                    i,
                    VlcMediaLibraryParentGroupType::RecentVideos,
                ));
            }
        }

        if !self.library_array.is_empty() {
            rows.push(VlcLibraryVideoFlattenedRow::header_for_group(
                VlcMediaLibraryParentGroupType::VideoLibrary,
            ));
            for i in 0..self.library_array.len() {
                rows.push(VlcLibraryVideoFlattenedRow::item_at_index(
                    i,
                    VlcMediaLibraryParentGroupType::VideoLibrary,
                ));
            }
        }

        self.flattened_rows = rows;
    }

    fn post_collection_changed_notification(&mut self) {
        self.notifications_posted.push(
            VLC_LIBRARY_VIDEO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION.to_string(),
        );
    }
}

impl VlcLibraryDataSource for VlcLibraryVideoDataSource {
    fn connect(&mut self) {
        VlcLibraryConnectableDataSource::connect(self);
    }

    fn disconnect(&mut self) {
        VlcLibraryConnectableDataSource::disconnect(self);
    }
}

impl VlcLibraryConnectableDataSource for VlcLibraryVideoDataSource {
    fn connect(&mut self) {
        self.connected = true;
        self.reload_data();
    }

    fn disconnect(&mut self) {
        self.connected = false;
    }
}

impl VlcLibraryTableViewDataSource for VlcLibraryVideoDataSource {
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        VlcMediaLibraryParentGroupType::VideoLibrary
    }

    fn row_for_library_item(&self, library_item: &dyn VlcMediaLibraryItemProtocol) -> Option<usize> {
        let target_id = library_item.library_id();
        self.flattened_rows.iter().position(|flat_row| {
            if flat_row.is_header {
                return false;
            }
            let Some(idx) = flat_row.item_index else {
                return false;
            };
            self.array_for_group(flat_row.parent_type)
                .get(idx)
                .is_some_and(|item| item.library_id == target_id)
        })
    }

    fn library_item_at_row(&self, row: usize) -> Option<&VlcMediaLibraryMediaItem> {
        let flat_row = self.flattened_rows.get(row)?;
        if flat_row.is_header {
            return None;
        }
        let idx = flat_row.item_index?;
        self.array_for_group(flat_row.parent_type).get(idx)
    }

    fn number_of_rows_in_table_view(&self) -> usize {
        self.flattened_rows.len()
    }
}

impl VlcLibrarySectionedTableViewDataSource for VlcLibraryVideoDataSource {
    fn is_header_row(&self, row: usize) -> bool {
        self.flattened_rows.get(row).is_some_and(|r| r.is_header)
    }

    fn title_for_row(&self, row: usize) -> String {
        self.title_for_video_group(self.parent_type_for_row(row))
            .to_string()
    }

    fn represented_item_for_header_row(&self, row: usize) -> Option<VlcLibraryRepresentedItem> {
        if !self.is_header_row(row) {
            return None;
        }
        let parent_type = self.parent_type_for_row(row);
        let group_items = self.array_for_group(parent_type);
        if group_items.is_empty() {
            return None;
        }
        let title = self.title_for_video_group(parent_type);
        let dummy = VlcMediaLibraryMediaItem::new(-1, "group", title, "")
            .with_media_items(group_items.to_vec());
        Some(VlcLibraryRepresentedItem::new(dummy, parent_type))
    }
}

impl VlcLibraryCollectionViewDataSource for VlcLibraryVideoDataSource {
    fn supplementary_detail_view_kind(&self) -> Option<&str> {
        Some(VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND)
    }

    fn library_item_at_index_path(
        &self,
        index_path: VlcIndexPath,
    ) -> Option<&VlcMediaLibraryMediaItem> {
        let group = self.row_to_video_group(index_path.section);
        self.array_for_group(group).get(index_path.item)
    }

    fn index_path_for_library_item(
        &self,
        library_item: &dyn VlcMediaLibraryItemProtocol,
    ) -> Option<VlcIndexPath> {
        let target_id = library_item.library_id();
        if let Some(item_idx) = self
            .recents_array
            .iter()
            .position(|item| item.library_id == target_id)
            && let Some(section) = self.video_group_to_row(VlcMediaLibraryParentGroupType::RecentVideos)
        {
            return Some(VlcIndexPath::new(section, item_idx));
        }
        if let Some(item_idx) = self
            .library_array
            .iter()
            .position(|item| item.library_id == target_id)
            && let Some(section) = self.video_group_to_row(VlcMediaLibraryParentGroupType::VideoLibrary)
        {
            return Some(VlcIndexPath::new(section, item_idx));
        }
        None
    }

    fn represented_items_at_index_paths(
        &self,
        index_paths: &BTreeSet<VlcIndexPath>,
    ) -> Vec<VlcLibraryRepresentedItem> {
        let mut items = Vec::with_capacity(index_paths.len());
        for &index_path in index_paths {
            let parent_type = self.row_to_video_group(index_path.section);
            if let Some(media_item) = self.library_item_at_index_path(index_path) {
                items.push(VlcLibraryRepresentedItem::new(
                    media_item.clone(),
                    parent_type,
                ));
            }
        }
        items
    }

    fn reload_data(&mut self) -> VlcResult<()> {
        VlcLibraryVideoDataSource::reload_data(self);
        Ok(())
    }

    fn number_of_sections_in_collection_view(&self) -> usize {
        if self.recent_items_present() { 2 } else { 1 }
    }

    fn number_of_items_in_section(&self, section: usize) -> usize {
        match self.row_to_video_group(section) {
            VlcMediaLibraryParentGroupType::RecentVideos => self.recents_array.len(),
            VlcMediaLibraryParentGroupType::VideoLibrary => self.library_array.len(),
            _ => 0,
        }
    }

    fn aspect_ratio_for_section(
        &self,
        _section: usize,
    ) -> VlcLibraryCollectionViewItemAspectRatio {
        VlcLibraryCollectionViewItemAspectRatio::VideoItem
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video_item(id: i64, title: &str) -> VlcMediaLibraryMediaItem {
        VlcMediaLibraryMediaItem::new(id, "video", title, "1080p")
            .with_duration(vlc_tick_from_sec(120))
    }

    #[test]
    fn notification_constant_and_connect_lifecycle() {
        assert_eq!(
            VLC_LIBRARY_VIDEO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
            "VLCLibraryVideoDataSourceDisplayedCollectionChangedNotification"
        );

        let mut ds = VlcLibraryVideoDataSource::new();
        ds.set_library_model(Some(VlcLibraryModel::new(
            vec![video_item(1, "Recent Clip")],
            vec![video_item(2, "Movie A"), video_item(3, "Movie B")],
        )));
        ds.set_collection_view(Some(VlcCollectionViewState::new()));
        ds.set_table_view(Some(VlcTableViewState::new()));

        assert!(!ds.is_connected());
        VlcLibraryConnectableDataSource::connect(&mut ds);
        assert!(ds.is_connected());
        assert_eq!(
            ds.notifications_posted(),
            &[VLC_LIBRARY_VIDEO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION]
        );
        assert_eq!(ds.collection_view().unwrap().reload_count, 1);
        assert_eq!(ds.collection_view().unwrap().layout_reset_count, 1);
        assert_eq!(ds.table_view().unwrap().reload_count, 1);

        VlcLibraryConnectableDataSource::disconnect(&mut ds);
        assert!(!ds.is_connected());
    }

    #[test]
    fn sectioned_table_and_collection_mapping_with_and_without_recents() {
        let mut ds = VlcLibraryVideoDataSource::new();
        ds.set_library_model(Some(VlcLibraryModel::new(
            vec![video_item(10, "Recent 1")],
            vec![video_item(20, "Library 1"), video_item(21, "Library 2")],
        )));
        ds.reload_data();

        assert_eq!(ds.number_of_sections_in_collection_view(), 2);
        assert_eq!(ds.number_of_items_in_section(0), 1);
        assert_eq!(ds.number_of_items_in_section(1), 2);
        assert_eq!(
            ds.library_item_at_index_path(VlcIndexPath::new(1, 1))
                .map(|i| i.library_id),
            Some(21)
        );
        assert_eq!(
            ds.index_path_for_library_item(&video_item(21, "Library 2")),
            Some(VlcIndexPath::new(1, 1))
        );

        // Flattened table: [Header(Recents), Item(10), Header(Library), Item(20), Item(21)]
        assert_eq!(ds.number_of_rows_in_table_view(), 5);
        assert!(ds.is_header_row(0));
        assert_eq!(ds.title_for_row(0), "Recents");
        assert!(!ds.is_header_row(1));
        assert_eq!(ds.library_item_at_row(1).map(|i| i.library_id), Some(10));
        assert!(ds.is_header_row(2));
        assert_eq!(ds.title_for_row(2), "Library");
        assert_eq!(ds.represented_item_for_header_row(2).unwrap().item.media_items.len(), 2);
        assert_eq!(ds.row_for_library_item(&video_item(20, "Library 1")), Some(3));

        // Remove recents and reload: single section maps directly to VideoLibrary.
        ds.set_library_model(Some(VlcLibraryModel::new(
            Vec::new(),
            vec![video_item(20, "Library 1")],
        )));
        ds.reload_data();
        assert_eq!(ds.number_of_sections_in_collection_view(), 1);
        assert_eq!(
            ds.row_to_video_group(0),
            VlcMediaLibraryParentGroupType::VideoLibrary
        );
        assert_eq!(ds.number_of_rows_in_table_view(), 2);
    }

    #[test]
    fn incremental_item_update_and_deletion() {
        let mut ds = VlcLibraryVideoDataSource::new();
        ds.set_library_model(Some(VlcLibraryModel::new(
            vec![video_item(1, "Recent")],
            vec![video_item(2, "Old Title"), video_item(3, "Keep Me")],
        )));
        ds.set_collection_view(Some(VlcCollectionViewState::new()));
        ds.set_table_view(Some(VlcTableViewState::new()));
        ds.reload_data();

        assert!(ds.reload_data_for_media_item(
            video_item(2, "New Title"),
            VlcMediaLibraryParentGroupType::VideoLibrary,
        ));
        assert_eq!(ds.library_item_at_row(3).unwrap().display_string(), "New Title");

        assert!(ds.delete_data_for_media_item(
            2,
            VlcMediaLibraryParentGroupType::VideoLibrary,
        ));
        assert_eq!(ds.library_array().len(), 1);
        assert_eq!(ds.library_item_at_row(3).unwrap().library_id, 3);
        assert_eq!(
            ds.supplementary_detail_view_kind(),
            Some(VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND)
        );
    }
}
