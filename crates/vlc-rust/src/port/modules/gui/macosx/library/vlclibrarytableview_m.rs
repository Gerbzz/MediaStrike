//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryTableView.m`
//! (and its paired interface `modules/gui/macosx/library/VLCLibraryTableView.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryTableView.m`
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Parent group category mirrored from `VLCMediaLibraryParentGroupType`
/// (`VLCLibraryDataTypes.h` / `vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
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

/// Pure-Rust representation of `id<VLCMediaLibraryItemProtocol>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryItem {
    pub library_id: i64,
    pub display_string: String,
    pub primary_actionable_detail: Option<String>,
    pub secondary_actionable_detail: Option<String>,
    pub duration: VlcTick,
}

impl VlcMediaLibraryItem {
    /// Creates a new media library item descriptor.
    pub fn new(library_id: i64, display_string: impl Into<String>) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            primary_actionable_detail: None,
            secondary_actionable_detail: None,
            duration: VLC_TICK_INVALID,
        }
    }
}

/// Pure-Rust representation of `VLCInputItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputItem {
    pub mrl: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl VlcInputItem {
    /// Creates a new input item with an MRL and display name.
    pub fn new(mrl: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            mrl: mrl.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Pure-Rust port of `VLCLibraryRepresentedItem` (`VLCLibraryRepresentedItem.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcMediaLibraryItem,
    pub parent_type: VlcMediaLibraryParentGroupType,
    pub parent_item: Option<VlcMediaLibraryItem>,
    pub position_in_parent: isize,
}

impl VlcLibraryRepresentedItem {
    /// Equivalent to `-[VLCLibraryRepresentedItem initWithItem:parentType:]`.
    pub fn new(item: VlcMediaLibraryItem, parent_type: VlcMediaLibraryParentGroupType) -> Self {
        Self {
            item,
            parent_type,
            parent_item: None,
            position_in_parent: 0,
        }
    }

    /// Equivalent to
    /// `-[VLCLibraryRepresentedItem initWithItem:parentType:parentItem:positionInParent:]`.
    pub fn with_parent(
        item: VlcMediaLibraryItem,
        parent_type: VlcMediaLibraryParentGroupType,
        parent_item: Option<VlcMediaLibraryItem>,
        position_in_parent: isize,
    ) -> Self {
        Self {
            item,
            parent_type,
            parent_item,
            position_in_parent,
        }
    }
}

/// Minimal pure-Rust model of an `NSMenu` attached to `VLCLibraryTableView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryMenu {
    pub title: String,
    pub has_delegate: bool,
}

/// Pure-Rust representation of `VLCLibraryMenuController`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryMenuController {
    pub library_menu: VlcLibraryMenu,
    pub represented_items: Vec<VlcLibraryRepresentedItem>,
    pub represented_input_items: Vec<VlcInputItem>,
}

impl VlcLibraryMenuController {
    /// Creates an initialized `VLCLibraryMenuController`.
    pub fn new() -> Self {
        Self::default()
    }
}

/// 2D point matching AppKit `NSPoint`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Pointer/mouse event carrying window-space coordinates (`NSEvent`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsEvent {
    pub location_in_window: NsPoint,
}

impl NsEvent {
    pub const fn with_location_in_window(x: f64, y: f64) -> Self {
        Self {
            location_in_window: NsPoint::new(x, y),
        }
    }
}

/// Base table view data source protocol (`NSTableViewDataSource`) with explicit
/// capability downcasts replacing Objective-C `conformsToProtocol:` and `.class ==`.
pub trait VlcTableViewDataSource: fmt::Debug + Send + Sync {
    /// Total number of rows exposed by the data source.
    fn number_of_rows(&self) -> isize;

    /// Returns `Some` if the data source conforms to `VLCLibraryTableViewDataSource`.
    fn as_library_data_source(&self) -> Option<&dyn VlcLibraryTableViewDataSource> {
        None
    }

    /// Returns `Some` if the data source conforms to `VLCLibrarySectionedTableViewDataSource`.
    fn as_sectioned_data_source(&self) -> Option<&dyn VlcLibrarySectionedTableViewDataSource> {
        None
    }

    /// Returns `Some` if the data source is `VLCMediaSourceDataSource`.
    fn as_media_source_data_source(&self) -> Option<&dyn VlcMediaSourceDataSource> {
        None
    }
}

/// Pure-Rust counterpart of `@protocol VLCLibraryTableViewDataSource`.
pub trait VlcLibraryTableViewDataSource: VlcTableViewDataSource {
    /// Active parent group type for items in this table view.
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType;

    /// Returns the row index for `library_item`, or `-1` if absent.
    fn row_for_library_item(&self, library_item: &VlcMediaLibraryItem) -> isize;

    /// Returns the media library item at `row` for `table_view`.
    fn library_item_at_row(
        &self,
        row: isize,
        table_view: &VlcLibraryTableView,
    ) -> Option<VlcMediaLibraryItem>;

    /// Optional selector `parentItemForTableView:`; defaults to `None`.
    fn parent_item_for_table_view(
        &self,
        _table_view: &VlcLibraryTableView,
    ) -> Option<VlcMediaLibraryItem> {
        None
    }
}

/// Pure-Rust counterpart of `@protocol VLCLibrarySectionedTableViewDataSource`.
pub trait VlcLibrarySectionedTableViewDataSource: VlcLibraryTableViewDataSource {
    /// Returns `true` when `row` is a section header row (which suppresses context menus).
    fn is_header_row(&self, row: isize) -> bool;

    /// Title text for `row`.
    fn title_for_row(&self, row: isize) -> String;

    /// Optional represented item for a header row.
    fn represented_item_for_header_row(&self, _row: isize) -> Option<VlcLibraryRepresentedItem> {
        None
    }
}

/// Pure-Rust counterpart of `VLCMediaSourceDataSource`.
pub trait VlcMediaSourceDataSource: VlcTableViewDataSource {
    /// Returns the `VLCInputItem` at `table_view_row`.
    fn media_source_input_item_at_row(&self, table_view_row: isize) -> Option<VlcInputItem>;
}

/// Pure-Rust port of `VLCLibraryTableView` (`NSTableView<NSMenuDelegate>`).
#[derive(Debug)]
pub struct VlcLibraryTableView {
    menu_controller: Option<VlcLibraryMenuController>,
    vlc_data_source_conforming: bool,
    data_source: Option<Arc<dyn VlcTableViewDataSource>>,
    menu: Option<VlcLibraryMenu>,
    number_of_rows: isize,
    clicked_row: isize,
    selected_row_indexes: BTreeSet<usize>,
    row_height: f64,
    view_origin_in_window: NsPoint,
}

impl Default for VlcLibraryTableView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryTableView {
    /// Default row height used for hit-testing in `row_at_point`.
    pub const DEFAULT_ROW_HEIGHT: f64 = 24.0;

    /// Creates a new `VLCLibraryTableView` with empty selection (`clicked_row = -1`).
    pub fn new() -> Self {
        Self {
            menu_controller: None,
            vlc_data_source_conforming: false,
            data_source: None,
            menu: None,
            number_of_rows: 0,
            clicked_row: -1,
            selected_row_indexes: BTreeSet::new(),
            row_height: Self::DEFAULT_ROW_HEIGHT,
            view_origin_in_window: NsPoint::default(),
        }
    }

    /// Port of `-[VLCLibraryTableView setupMenu]`.
    ///
    /// Lazily allocates `_menuController`, attaches `self` as `libraryMenu.delegate`,
    /// and binds `self.menu` to `_menuController.libraryMenu`.
    pub fn setup_menu(&mut self) {
        if self.menu_controller.is_none() {
            let mut controller = VlcLibraryMenuController::new();
            controller.library_menu.has_delegate = true;
            self.menu_controller = Some(controller);
        }

        self.menu = self
            .menu_controller
            .as_ref()
            .map(|c| c.library_menu.clone());
    }

    /// Port of `-[VLCLibraryTableView setDataSource:]`.
    ///
    /// Stores the data source, checks whether it conforms to
    /// `VLCLibraryTableViewDataSource` or is a `VLCMediaSourceDataSource`,
    /// and either configures the library context menu or clears it.
    pub fn set_data_source(&mut self, data_source: Option<Arc<dyn VlcTableViewDataSource>>) {
        self.number_of_rows = data_source
            .as_ref()
            .map(|ds| ds.number_of_rows().max(0))
            .unwrap_or(0);
        self.data_source = data_source;

        let conforms = self.data_source.as_ref().is_some_and(|ds| {
            ds.as_library_data_source().is_some() || ds.as_media_source_data_source().is_some()
        });

        if conforms {
            self.vlc_data_source_conforming = true;
            self.setup_menu();
        } else {
            self.vlc_data_source_conforming = false;
            self.menu = None;
            self.menu_controller = None;
        }
    }

    /// Port of `-[VLCLibraryTableView menuForEvent:]`.
    ///
    /// If the data source conforms to `VLCLibrarySectionedTableViewDataSource`,
    /// suppresses the context menu when clicking outside valid rows or on a
    /// section header row.
    pub fn menu_for_event(&self, event: &NsEvent) -> Option<&VlcLibraryMenu> {
        let Some(sectioned_ds) = self
            .data_source
            .as_ref()
            .and_then(|ds| ds.as_sectioned_data_source())
        else {
            return self.super_menu_for_event();
        };

        let point = self.convert_point_from_window(event.location_in_window);
        let row = self.row_at_point(point);
        if row < 0 || row >= self.number_of_rows || sectioned_ds.is_header_row(row) {
            return None;
        }

        self.super_menu_for_event()
    }

    /// Port of `-[VLCLibraryTableView menuNeedsUpdate:]`.
    ///
    /// Populates `_menuController.representedItems` (for `VLCLibraryTableViewDataSource`)
    /// or `_menuController.representedInputItems` (for `VLCMediaSourceDataSource`)
    /// based on `clickedRow` and `selectedRowIndexes`.
    pub fn menu_needs_update(&mut self) {
        let Some(data_source) = self.data_source.clone() else {
            return;
        };
        if !self.vlc_data_source_conforming {
            return;
        }

        // Right-click on empty space - no represented items, so actions are disabled.
        if self.clicked_row == -1 {
            if let Some(mc) = self.menu_controller.as_mut() {
                mc.represented_items.clear();
            }
            return;
        }

        let mut indices = self.selected_row_indexes.clone();
        let has_selected_indices = !indices.is_empty();
        let clicked_row = self.clicked_row;

        if !has_selected_indices {
            if clicked_row < 0 {
                return;
            }
            indices.insert(clicked_row as usize);
        }

        if let Some(vlc_library_ds) = data_source.as_library_data_source() {
            let parent_type = vlc_library_ds.current_parent_type();
            let parent_item = vlc_library_ds.parent_item_for_table_view(self);
            let mut represented_items = Vec::new();

            if clicked_row >= 0 && indices.contains(&(clicked_row as usize)) {
                for &index in &indices {
                    if let Some(media_item) =
                        vlc_library_ds.library_item_at_row(index as isize, self)
                    {
                        represented_items.push(VlcLibraryRepresentedItem::with_parent(
                            media_item,
                            parent_type,
                            parent_item.clone(),
                            index as isize,
                        ));
                    }
                }
            } else if clicked_row >= 0 {
                if let Some(media_item) = vlc_library_ds.library_item_at_row(clicked_row, self) {
                    represented_items.push(VlcLibraryRepresentedItem::with_parent(
                        media_item,
                        parent_type,
                        parent_item,
                        clicked_row,
                    ));
                }
            }

            if let Some(mc) = self.menu_controller.as_mut() {
                mc.represented_items = represented_items;
            }
        } else if let Some(media_source_ds) = data_source.as_media_source_data_source() {
            let mut media_source_input_items = Vec::with_capacity(indices.len());
            for &index in &indices {
                if let Some(media_source_input_item) =
                    media_source_ds.media_source_input_item_at_row(index as isize)
                {
                    media_source_input_items.push(media_source_input_item);
                }
            }

            if let Some(mc) = self.menu_controller.as_mut() {
                mc.represented_input_items = media_source_input_items;
            }
        }
    }

    /// Converts a window-space point into table-view-local coordinates.
    pub fn convert_point_from_window(&self, location_in_window: NsPoint) -> NsPoint {
        NsPoint::new(
            location_in_window.x - self.view_origin_in_window.x,
            location_in_window.y - self.view_origin_in_window.y,
        )
    }

    /// Returns the row index at view-local `point`, or `-1` if outside rows.
    pub fn row_at_point(&self, point: NsPoint) -> isize {
        if point.x < 0.0 || point.y < 0.0 || self.row_height <= 0.0 {
            return -1;
        }
        let row = (point.y / self.row_height).floor() as isize;
        if row < 0 || row >= self.number_of_rows {
            -1
        } else {
            row
        }
    }

    fn super_menu_for_event(&self) -> Option<&VlcLibraryMenu> {
        self.menu.as_ref()
    }

    /// Reloads row count from the attached data source.
    pub fn reload_data(&mut self) {
        self.number_of_rows = self
            .data_source
            .as_ref()
            .map(|ds| ds.number_of_rows().max(0))
            .unwrap_or(0);
    }

    /// Sets `clickedRow` (`-1` for empty space).
    pub fn set_clicked_row(&mut self, row: isize) {
        self.clicked_row = row;
    }

    /// Returns `clickedRow`.
    pub fn clicked_row(&self) -> isize {
        self.clicked_row
    }

    /// Replaces `selectedRowIndexes`.
    pub fn set_selected_row_indexes(&mut self, indexes: impl IntoIterator<Item = usize>) {
        self.selected_row_indexes = indexes.into_iter().collect();
    }

    /// Returns `selectedRowIndexes`.
    pub fn selected_row_indexes(&self) -> &BTreeSet<usize> {
        &self.selected_row_indexes
    }

    /// Sets `rowHeight` for `row_at_point` hit-testing. Returns `Err` if non-positive or non-finite.
    pub fn set_row_height(&mut self, row_height: f64) -> VlcResult<()> {
        if !row_height.is_finite() || row_height <= 0.0 {
            return Err(VlcError::InvalidArg(
                "row_height must be finite and positive".to_owned(),
            ));
        }
        self.row_height = row_height;
        Ok(())
    }

    /// Sets the view origin in window coordinates for `convert_point_from_window`.
    pub fn set_view_origin_in_window(&mut self, origin: NsPoint) {
        self.view_origin_in_window = origin;
    }

    /// Returns `numberOfRows`.
    pub fn number_of_rows(&self) -> isize {
        self.number_of_rows
    }

    /// Returns whether the active data source conforms to VLC library/media-source protocols.
    pub fn is_vlc_data_source_conforming(&self) -> bool {
        self.vlc_data_source_conforming
    }

    /// Returns the currently bound `NSMenu`, if any.
    pub fn menu(&self) -> Option<&VlcLibraryMenu> {
        self.menu.as_ref()
    }

    /// Returns the internal `VLCLibraryMenuController`, if initialized.
    pub fn menu_controller(&self) -> Option<&VlcLibraryMenuController> {
        self.menu_controller.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct NonVlcDataSource {
        rows: isize,
    }

    impl VlcTableViewDataSource for NonVlcDataSource {
        fn number_of_rows(&self) -> isize {
            self.rows
        }
    }

    #[derive(Debug)]
    struct SectionedLibraryDataSource {
        parent_type: VlcMediaLibraryParentGroupType,
        parent_item: Option<VlcMediaLibraryItem>,
        rows: Vec<(bool, String, Option<VlcMediaLibraryItem>)>,
    }

    impl VlcTableViewDataSource for SectionedLibraryDataSource {
        fn number_of_rows(&self) -> isize {
            self.rows.len() as isize
        }

        fn as_library_data_source(&self) -> Option<&dyn VlcLibraryTableViewDataSource> {
            Some(self)
        }

        fn as_sectioned_data_source(&self) -> Option<&dyn VlcLibrarySectionedTableViewDataSource> {
            Some(self)
        }
    }

    impl VlcLibraryTableViewDataSource for SectionedLibraryDataSource {
        fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
            self.parent_type
        }

        fn row_for_library_item(&self, library_item: &VlcMediaLibraryItem) -> isize {
            self.rows
                .iter()
                .position(|(_, _, item)| item.as_ref() == Some(library_item))
                .map(|idx| idx as isize)
                .unwrap_or(-1)
        }

        fn library_item_at_row(
            &self,
            row: isize,
            _table_view: &VlcLibraryTableView,
        ) -> Option<VlcMediaLibraryItem> {
            if row < 0 {
                return None;
            }
            self.rows
                .get(row as usize)
                .and_then(|(_, _, item)| item.clone())
        }

        fn parent_item_for_table_view(
            &self,
            _table_view: &VlcLibraryTableView,
        ) -> Option<VlcMediaLibraryItem> {
            self.parent_item.clone()
        }
    }

    impl VlcLibrarySectionedTableViewDataSource for SectionedLibraryDataSource {
        fn is_header_row(&self, row: isize) -> bool {
            if row < 0 {
                return false;
            }
            self.rows
                .get(row as usize)
                .map(|(is_header, _, _)| *is_header)
                .unwrap_or(false)
        }

        fn title_for_row(&self, row: isize) -> String {
            if row < 0 {
                return String::new();
            }
            self.rows
                .get(row as usize)
                .map(|(_, title, _)| title.clone())
                .unwrap_or_default()
        }
    }

    #[derive(Debug)]
    struct MockMediaSourceDataSource {
        items: Vec<VlcInputItem>,
    }

    impl VlcTableViewDataSource for MockMediaSourceDataSource {
        fn number_of_rows(&self) -> isize {
            self.items.len() as isize
        }

        fn as_media_source_data_source(&self) -> Option<&dyn VlcMediaSourceDataSource> {
            Some(self)
        }
    }

    impl VlcMediaSourceDataSource for MockMediaSourceDataSource {
        fn media_source_input_item_at_row(&self, table_view_row: isize) -> Option<VlcInputItem> {
            if table_view_row < 0 {
                return None;
            }
            self.items.get(table_view_row as usize).cloned()
        }
    }

    fn make_sectioned_ds() -> Arc<SectionedLibraryDataSource> {
        Arc::new(SectionedLibraryDataSource {
            parent_type: VlcMediaLibraryParentGroupType::Album,
            parent_item: Some(VlcMediaLibraryItem::new(99, "Test Album")),
            rows: vec![
                (true, "Section A".to_owned(), None),
                (false, "Track 1".to_owned(), Some(VlcMediaLibraryItem::new(1, "Track 1"))),
                (false, "Track 2".to_owned(), Some(VlcMediaLibraryItem::new(2, "Track 2"))),
                (false, "Track 3".to_owned(), Some(VlcMediaLibraryItem::new(3, "Track 3"))),
            ],
        })
    }

    #[test]
    fn set_data_source_configures_and_clears_menu_controller() {
        let mut table = VlcLibraryTableView::new();
        assert!(!table.is_vlc_data_source_conforming());
        assert!(table.menu().is_none());

        table.set_data_source(Some(make_sectioned_ds()));
        assert!(table.is_vlc_data_source_conforming());
        assert!(table.menu().is_some());
        assert!(table.menu().is_some_and(|m| m.has_delegate));
        assert_eq!(table.number_of_rows(), 4);

        table.set_data_source(Some(Arc::new(NonVlcDataSource { rows: 2 })));
        assert!(!table.is_vlc_data_source_conforming());
        assert!(table.menu().is_none());
        assert!(table.menu_controller().is_none());
    }

    #[test]
    fn menu_for_event_suppresses_headers_and_out_of_bounds_rows() {
        let mut table = VlcLibraryTableView::new();
        table.set_row_height(20.0).unwrap();
        table.set_view_origin_in_window(NsPoint::new(10.0, 100.0));
        table.set_data_source(Some(make_sectioned_ds()));

        // Row 0 (y_local = 5.0) is a header row -> None
        assert!(table.menu_for_event(&NsEvent::with_location_in_window(15.0, 105.0)).is_none());
        // Row 1 (y_local = 25.0) is a regular row -> Some(menu)
        assert!(table.menu_for_event(&NsEvent::with_location_in_window(15.0, 125.0)).is_some());
        // Out of bounds below/above -> None
        assert!(table.menu_for_event(&NsEvent::with_location_in_window(15.0, 95.0)).is_none());
        assert!(table.menu_for_event(&NsEvent::with_location_in_window(15.0, 205.0)).is_none());
    }

    #[test]
    fn menu_needs_update_handles_empty_clicked_multi_select_and_unselected_click() {
        let mut table = VlcLibraryTableView::new();
        table.set_data_source(Some(make_sectioned_ds()));

        // Multi-select includes clicked_row -> all selected rows populated with positions.
        table.set_selected_row_indexes([1, 3]);
        table.set_clicked_row(3);
        table.menu_needs_update();
        let items = &table.menu_controller().unwrap().represented_items;
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].item.library_id, 1);
        assert_eq!(items[0].position_in_parent, 1);
        assert_eq!(items[1].item.library_id, 3);
        assert_eq!(items[1].position_in_parent, 3);
        assert_eq!(items[0].parent_type, VlcMediaLibraryParentGroupType::Album);
        assert_eq!(items[0].parent_item.as_ref().map(|p| p.library_id), Some(99));

        // Clicking an unselected row while other rows are selected -> only clicked row.
        table.set_clicked_row(2);
        table.menu_needs_update();
        let items = &table.menu_controller().unwrap().represented_items;
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].item.library_id, 2);
        assert_eq!(items[0].position_in_parent, 2);

        // Clicking empty space (-1) clears represented_items.
        table.set_clicked_row(-1);
        table.menu_needs_update();
        assert!(table.menu_controller().unwrap().represented_items.is_empty());
    }

    #[test]
    fn menu_needs_update_populates_media_source_input_items() {
        let mut table = VlcLibraryTableView::new();
        let media_source = Arc::new(MockMediaSourceDataSource {
            items: vec![
                VlcInputItem::new("smb://nas/video1.mkv", "video1.mkv"),
                VlcInputItem::new("smb://nas/video2.mkv", "video2.mkv"),
            ],
        });
        table.set_data_source(Some(media_source));
        assert!(table.is_vlc_data_source_conforming());

        // Empty selection falls back to clicked_row.
        table.set_clicked_row(1);
        table.menu_needs_update();
        let inputs = &table.menu_controller().unwrap().represented_input_items;
        assert_eq!(inputs.len(), 1);
        assert_eq!(inputs[0].mrl, "smb://nas/video2.mkv");
        assert_eq!(inputs[0].name, "video2.mkv");
    }
}
