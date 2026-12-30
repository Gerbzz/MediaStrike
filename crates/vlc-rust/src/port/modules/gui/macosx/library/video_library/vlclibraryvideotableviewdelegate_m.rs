//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/video-library/VLCLibraryVideoTableViewDelegate.m`
//! (and its paired interface `VLCLibraryVideoTableViewDelegate.h`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/library/video-library/VLCLibraryVideoTableViewDelegate.m`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (within VideoLAN VLC media player; LGPL-2.1-or-later / GPL-2.0-or-later)

use crate::prelude::*;

/// Reuse identifier assigned in `-[VLCLibraryVideoTableViewDelegate init]`.
pub const VLC_VIDEO_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER: &str =
    "VLCVideoLibraryTableViewCellIdentifier";

/// Video library table row height (`VLCUIUnits.videoLibraryTableViewRowHeight` = `42`).
pub const VLC_UI_UNITS_VIDEO_LIBRARY_TABLE_VIEW_ROW_HEIGHT: f64 = 42.0;

/// Fixed height of a library section header view (`VLCLibraryHeaderViewHeight` = `66.f`).
pub const VLC_LIBRARY_HEADER_VIEW_HEIGHT: f64 = 66.0;

/// Reuse identifier for section header views (`VLCLibraryHeaderViewIdentifier`).
pub const VLC_LIBRARY_HEADER_VIEW_IDENTIFIER: &str = "VLCLibraryHeaderView";

/// Geometric rectangle matching AppKit `NSRect` / `NSZeroRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl NsRect {
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    };
}

/// Pure-Rust representation of `VLCLibraryRepresentedItem` metadata passed to table cells and headers.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryRepresentedItem {
    pub display_string: Option<String>,
    pub primary_detail_string: Option<String>,
    pub parent_type: u32,
    pub meta: VlcMeta,
}

impl VlcLibraryRepresentedItem {
    pub fn new(
        display_string: Option<impl Into<String>>,
        primary_detail_string: Option<impl Into<String>>,
    ) -> Self {
        Self {
            display_string: display_string.map(Into::into),
            primary_detail_string: primary_detail_string.map(Into::into),
            parent_type: 0,
            meta: VlcMeta::new(),
        }
    }
}

/// Pure-Rust representation of `VLCLibraryHeaderView` used for section header rows.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHeaderView {
    pub identifier: String,
    pub frame: NsRect,
    pub represented_item: Option<VlcLibraryRepresentedItem>,
    pub title: String,
    pub detail: String,
    pub play_enabled: bool,
    pub queue_enabled: bool,
}

impl Default for VlcLibraryHeaderView {
    fn default() -> Self {
        Self::new_with_frame(NsRect::ZERO)
    }
}

impl VlcLibraryHeaderView {
    pub fn new_with_frame(frame: NsRect) -> Self {
        Self {
            identifier: String::new(),
            frame,
            represented_item: None,
            title: String::new(),
            detail: String::new(),
            play_enabled: false,
            queue_enabled: false,
        }
    }

    /// Mirrors `-[VLCLibraryHeaderView updateWithRepresentedItem:fallbackTitle:fallbackDetail:]`.
    pub fn update_with_represented_item(
        &mut self,
        represented_item: Option<VlcLibraryRepresentedItem>,
        fallback_title: Option<&str>,
        fallback_detail: Option<&str>,
    ) {
        self.represented_item = represented_item;
        match &self.represented_item {
            None => {
                self.title = fallback_title.unwrap_or("").to_string();
                self.detail = fallback_detail.unwrap_or("").to_string();
                self.play_enabled = false;
                self.queue_enabled = false;
            }
            Some(item) => {
                self.title = item
                    .display_string
                    .as_deref()
                    .or(fallback_title)
                    .unwrap_or("")
                    .to_string();
                self.detail = item
                    .primary_detail_string
                    .as_deref()
                    .or(fallback_detail)
                    .unwrap_or("")
                    .to_string();
                self.play_enabled = true;
                self.queue_enabled = true;
            }
        }
    }
}

/// Pure-Rust representation of `VLCLibraryTableCellView` used for non-header video rows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryTableCellView {
    pub identifier: String,
    pub represented_item: Option<VlcLibraryRepresentedItem>,
    pub shows_mark_unplayed_button: bool,
}

/// Pure-Rust representation of `VLCLibrarySectionedHeaderRowView : NSTableRowView`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct VlcLibrarySectionedHeaderRowView {
    pub wants_layer: bool,
    pub layer_masks_to_bounds: bool,
}

impl Default for VlcLibrarySectionedHeaderRowView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibrarySectionedHeaderRowView {
    pub const fn new() -> Self {
        Self {
            wants_layer: true,
            layer_masks_to_bounds: false,
        }
    }
}

/// View returned by `tableView:viewForTableColumn:row:`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcLibraryTableViewItemView {
    Header(VlcLibraryHeaderView),
    Cell(VlcLibraryTableCellView),
}

/// Minimal `NSTableColumn` descriptor passed to delegate queries.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcTableColumn {
    pub identifier: String,
}

/// Base `VLCLibraryTableViewDataSource` contract.
pub trait LibraryTableViewDataSource {
    fn number_of_rows(&self) -> usize;
    fn library_item_at_row(&self, row: isize) -> Option<VlcLibraryRepresentedItem>;

    fn represented_item_at_row(&self, row: isize) -> Option<VlcLibraryRepresentedItem> {
        self.library_item_at_row(row)
    }

    /// Mirrors `[tableView.dataSource conformsToProtocol:@protocol(VLCLibrarySectionedTableViewDataSource)]`.
    fn as_sectioned(&self) -> Option<&dyn LibrarySectionedTableViewDataSource> {
        None
    }
}

/// Sectioned `VLCLibrarySectionedTableViewDataSource` contract.
pub trait LibrarySectionedTableViewDataSource: LibraryTableViewDataSource {
    fn is_header_row(&self, row: isize) -> bool;
    fn title_for_row(&self, row: isize) -> String;

    /// Optional selector `-[VLCLibrarySectionedTableViewDataSource representedItemForHeaderRow:]`.
    fn represented_item_for_header_row(&self, _row: isize) -> Option<VlcLibraryRepresentedItem> {
        None
    }
}

/// Lightweight `NSTableView` model holding the active data source and reusable view pools.
pub struct VlcTableView<'a> {
    pub data_source: Option<&'a dyn LibraryTableViewDataSource>,
    pub reusable_header_views: Vec<VlcLibraryHeaderView>,
    pub reusable_cell_views: Vec<VlcLibraryTableCellView>,
}

impl<'a> Default for VlcTableView<'a> {
    fn default() -> Self {
        Self::new(None)
    }
}

impl<'a> VlcTableView<'a> {
    pub fn new(data_source: Option<&'a dyn LibraryTableViewDataSource>) -> Self {
        Self {
            data_source,
            reusable_header_views: Vec::new(),
            reusable_cell_views: Vec::new(),
        }
    }

    /// Mirrors `-[NSTableView makeViewWithIdentifier:owner:]` for header views.
    pub fn make_header_view_with_identifier(
        &mut self,
        identifier: &str,
    ) -> Option<VlcLibraryHeaderView> {
        let pos = self
            .reusable_header_views
            .iter()
            .position(|v| v.identifier == identifier)?;
        Some(self.reusable_header_views.remove(pos))
    }

    /// Mirrors `-[NSTableView makeViewWithIdentifier:owner:]` for regular cell views.
    pub fn make_cell_view_with_identifier(
        &mut self,
        identifier: &str,
    ) -> Option<VlcLibraryTableCellView> {
        let pos = self
            .reusable_cell_views
            .iter()
            .position(|v| v.identifier == identifier)?;
        Some(self.reusable_cell_views.remove(pos))
    }
}

/// Pure-Rust port of `VLCLibraryVideoTableViewDelegate : VLCLibrarySectionedTableViewDelegate`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryVideoTableViewDelegate {
    pub cell_view_identifier: String,
    pub row_height: f64,
    pub shows_mark_unplayed_actions: bool,
}

/// Type alias matching the upstream Objective-C class identifier.
pub type VLCLibraryVideoTableViewDelegate = VlcLibraryVideoTableViewDelegate;

impl Default for VlcLibraryVideoTableViewDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryVideoTableViewDelegate {
    /// Mirrors `-[VLCLibraryVideoTableViewDelegate init]`:
    /// initializes superclass defaults and sets `cellViewIdentifier` to
    /// `"VLCVideoLibraryTableViewCellIdentifier"` and `rowHeight` to
    /// `VLCUIUnits.videoLibraryTableViewRowHeight` (`42.0`).
    pub fn new() -> Self {
        Self {
            cell_view_identifier: VLC_VIDEO_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER.to_string(),
            row_height: VLC_UI_UNITS_VIDEO_LIBRARY_TABLE_VIEW_ROW_HEIGHT,
            shows_mark_unplayed_actions: false,
        }
    }

    /// Updates `cell_view_identifier`, rejecting empty identifiers.
    pub fn set_cell_view_identifier(&mut self, identifier: impl Into<String>) -> VlcResult<()> {
        let identifier = identifier.into();
        if identifier.is_empty() {
            return Err(VlcError::InvalidArg(
                "cell_view_identifier must not be empty".to_string(),
            ));
        }
        self.cell_view_identifier = identifier;
        Ok(())
    }

    /// Updates `row_height`, rejecting non-finite or negative heights.
    pub fn set_row_height(&mut self, row_height: f64) -> VlcResult<()> {
        if !row_height.is_finite() || row_height < 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid video library table row height: {row_height}"
            )));
        }
        self.row_height = row_height;
        Ok(())
    }

    /// Inherited `-[VLCLibraryTableViewDelegate tableView:viewForTableColumn:row:]`.
    fn cell_view_for_row(
        &self,
        table_view: &mut VlcTableView<'_>,
        row: isize,
    ) -> Option<VlcLibraryTableViewItemView> {
        let data_source = table_view.data_source?;
        let represented_item = data_source.represented_item_at_row(row);

        let mut cell_view = table_view
            .make_cell_view_with_identifier(&self.cell_view_identifier)
            .unwrap_or_else(|| VlcLibraryTableCellView {
                identifier: self.cell_view_identifier.clone(),
                represented_item: None,
                shows_mark_unplayed_button: false,
            });

        cell_view.shows_mark_unplayed_button = self.shows_mark_unplayed_actions;
        cell_view.represented_item = represented_item;
        Some(VlcLibraryTableViewItemView::Cell(cell_view))
    }

    /// Inherited `-[VLCLibrarySectionedTableViewDelegate tableView:viewForTableColumn:row:]`.
    pub fn view_for_table_column_row(
        &self,
        table_view: &mut VlcTableView<'_>,
        _table_column: Option<&VlcTableColumn>,
        row: isize,
    ) -> Option<VlcLibraryTableViewItemView> {
        let is_header = table_view
            .data_source
            .and_then(|ds| ds.as_sectioned())
            .map(|sds| sds.is_header_row(row))
            .unwrap_or(false);

        if !is_header {
            return self.cell_view_for_row(table_view, row);
        }

        let mut header_view = table_view
            .make_header_view_with_identifier(VLC_LIBRARY_HEADER_VIEW_IDENTIFIER)
            .unwrap_or_else(|| {
                let mut hv = VlcLibraryHeaderView::new_with_frame(NsRect::ZERO);
                hv.identifier = VLC_LIBRARY_HEADER_VIEW_IDENTIFIER.to_string();
                hv
            });

        let (title, represented_item) = match table_view.data_source.and_then(|ds| ds.as_sectioned())
        {
            Some(sds) => (
                sds.title_for_row(row),
                sds.represented_item_for_header_row(row),
            ),
            None => return None,
        };

        header_view.update_with_represented_item(represented_item, Some(&title), None);
        Some(VlcLibraryTableViewItemView::Header(header_view))
    }

    /// Inherited `-[VLCLibrarySectionedTableViewDelegate tableView:heightOfRow:]`.
    pub fn height_of_row(&self, table_view: &VlcTableView<'_>, row: isize) -> f64 {
        if let Some(sectioned) = table_view.data_source.and_then(|ds| ds.as_sectioned()) {
            if sectioned.is_header_row(row) {
                return VLC_LIBRARY_HEADER_VIEW_HEIGHT;
            }
        }
        self.row_height
    }

    /// Inherited `-[VLCLibrarySectionedTableViewDelegate tableView:shouldSelectRow:]`.
    pub fn should_select_row(&self, table_view: &VlcTableView<'_>, row: isize) -> bool {
        if let Some(sectioned) = table_view.data_source.and_then(|ds| ds.as_sectioned()) {
            return !sectioned.is_header_row(row);
        }
        true
    }

    /// Inherited `-[VLCLibrarySectionedTableViewDelegate tableView:isGroupRow:]`.
    pub fn is_group_row(&self, table_view: &VlcTableView<'_>, row: isize) -> bool {
        if let Some(sectioned) = table_view.data_source.and_then(|ds| ds.as_sectioned()) {
            return sectioned.is_header_row(row);
        }
        false
    }

    /// Inherited `-[VLCLibrarySectionedTableViewDelegate tableView:rowViewForRow:]`.
    pub fn row_view_for_row(
        &self,
        table_view: &VlcTableView<'_>,
        row: isize,
    ) -> Option<VlcLibrarySectionedHeaderRowView> {
        if let Some(sectioned) = table_view.data_source.and_then(|ds| ds.as_sectioned()) {
            if sectioned.is_header_row(row) {
                return Some(VlcLibrarySectionedHeaderRowView::new());
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    enum MockVideoRow {
        Header {
            title: String,
            represented: Option<VlcLibraryRepresentedItem>,
        },
        Video(VlcLibraryRepresentedItem),
    }

    struct MockVideoSectionedDataSource {
        rows: Vec<MockVideoRow>,
    }

    impl LibraryTableViewDataSource for MockVideoSectionedDataSource {
        fn number_of_rows(&self) -> usize {
            self.rows.len()
        }

        fn library_item_at_row(&self, row: isize) -> Option<VlcLibraryRepresentedItem> {
            let idx = usize::try_from(row).ok()?;
            match self.rows.get(idx)? {
                MockVideoRow::Header { represented, .. } => represented.clone(),
                MockVideoRow::Video(item) => Some(item.clone()),
            }
        }

        fn as_sectioned(&self) -> Option<&dyn LibrarySectionedTableViewDataSource> {
            Some(self)
        }
    }

    impl LibrarySectionedTableViewDataSource for MockVideoSectionedDataSource {
        fn is_header_row(&self, row: isize) -> bool {
            let Ok(idx) = usize::try_from(row) else {
                return false;
            };
            matches!(self.rows.get(idx), Some(MockVideoRow::Header { .. }))
        }

        fn title_for_row(&self, row: isize) -> String {
            let Ok(idx) = usize::try_from(row) else {
                return String::new();
            };
            match self.rows.get(idx) {
                Some(MockVideoRow::Header { title, .. }) => title.clone(),
                _ => String::new(),
            }
        }

        fn represented_item_for_header_row(&self, row: isize) -> Option<VlcLibraryRepresentedItem> {
            let idx = usize::try_from(row).ok()?;
            match self.rows.get(idx)? {
                MockVideoRow::Header { represented, .. } => represented.clone(),
                MockVideoRow::Video(_) => None,
            }
        }
    }

    struct MockPlainVideoDataSource {
        items: Vec<VlcLibraryRepresentedItem>,
    }

    impl LibraryTableViewDataSource for MockPlainVideoDataSource {
        fn number_of_rows(&self) -> usize {
            self.items.len()
        }

        fn library_item_at_row(&self, row: isize) -> Option<VlcLibraryRepresentedItem> {
            let idx = usize::try_from(row).ok()?;
            self.items.get(idx).cloned()
        }
    }

    #[test]
    fn init_sets_video_library_defaults() {
        let delegate = VlcLibraryVideoTableViewDelegate::new();
        assert_eq!(
            delegate.cell_view_identifier,
            VLC_VIDEO_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER
        );
        assert_eq!(
            delegate.cell_view_identifier,
            "VLCVideoLibraryTableViewCellIdentifier"
        );
        assert_eq!(
            delegate.row_height,
            VLC_UI_UNITS_VIDEO_LIBRARY_TABLE_VIEW_ROW_HEIGHT
        );
        assert_eq!(delegate.row_height, 42.0);
        assert!(!delegate.shows_mark_unplayed_actions);
        assert_eq!(delegate, VlcLibraryVideoTableViewDelegate::default());
    }

    #[test]
    fn setters_validate_inputs() {
        let mut delegate = VlcLibraryVideoTableViewDelegate::new();
        assert!(delegate.set_row_height(64.0).is_ok());
        assert_eq!(delegate.row_height, 64.0);
        assert!(delegate.set_row_height(-0.5).is_err());
        assert!(delegate.set_row_height(f64::NAN).is_err());
        assert!(delegate.set_row_height(f64::INFINITY).is_err());
        assert_eq!(delegate.row_height, 64.0);

        assert!(delegate
            .set_cell_view_identifier("CustomVideoCell")
            .is_ok());
        assert_eq!(delegate.cell_view_identifier, "CustomVideoCell");
        assert!(delegate.set_cell_view_identifier("").is_err());
        assert_eq!(delegate.cell_view_identifier, "CustomVideoCell");
    }

    #[test]
    fn sectioned_video_table_delegation_and_cell_reuse() {
        let mut delegate = VlcLibraryVideoTableViewDelegate::new();
        delegate.shows_mark_unplayed_actions = true;

        let ds = MockVideoSectionedDataSource {
            rows: vec![
                MockVideoRow::Header {
                    title: "Movies".to_string(),
                    represented: None,
                },
                MockVideoRow::Video(VlcLibraryRepresentedItem::new(
                    Some("Big Buck Bunny"),
                    Some("09:56"),
                )),
            ],
        };
        let mut table = VlcTableView::new(Some(&ds));
        table.reusable_cell_views.push(VlcLibraryTableCellView {
            identifier: VLC_VIDEO_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER.to_string(),
            represented_item: None,
            shows_mark_unplayed_button: false,
        });

        // Header row keeps header height and non-selectable group behavior.
        assert_eq!(delegate.height_of_row(&table, 0), VLC_LIBRARY_HEADER_VIEW_HEIGHT);
        assert!(!delegate.should_select_row(&table, 0));
        assert!(delegate.is_group_row(&table, 0));
        assert_eq!(
            delegate.row_view_for_row(&table, 0),
            Some(VlcLibrarySectionedHeaderRowView {
                wants_layer: true,
                layer_masks_to_bounds: false,
            })
        );
        match delegate.view_for_table_column_row(&mut table, None, 0) {
            Some(VlcLibraryTableViewItemView::Header(hv)) => {
                assert_eq!(hv.identifier, VLC_LIBRARY_HEADER_VIEW_IDENTIFIER);
                assert_eq!(hv.title, "Movies");
            }
            other => panic!("expected header view, got {other:?}"),
        }

        // Video row uses 42.0 row height and reuses the pooled video cell view.
        assert_eq!(delegate.height_of_row(&table, 1), 42.0);
        assert!(delegate.should_select_row(&table, 1));
        assert!(!delegate.is_group_row(&table, 1));
        assert!(delegate.row_view_for_row(&table, 1).is_none());

        match delegate.view_for_table_column_row(&mut table, None, 1) {
            Some(VlcLibraryTableViewItemView::Cell(cv)) => {
                assert_eq!(cv.identifier, VLC_VIDEO_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER);
                assert!(cv.shows_mark_unplayed_button);
                assert_eq!(
                    cv.represented_item
                        .as_ref()
                        .and_then(|item| item.display_string.as_deref()),
                    Some("Big Buck Bunny")
                );
            }
            other => panic!("expected video cell view, got {other:?}"),
        }
        assert!(table.reusable_cell_views.is_empty());
    }

    #[test]
    fn non_sectioned_and_empty_datasource_fallback() {
        let delegate = VlcLibraryVideoTableViewDelegate::new();
        let mut empty_table = VlcTableView::new(None);
        assert!(delegate
            .view_for_table_column_row(&mut empty_table, None, 0)
            .is_none());
        assert_eq!(delegate.height_of_row(&empty_table, 0), 42.0);
        assert!(delegate.should_select_row(&empty_table, 0));
        assert!(!delegate.is_group_row(&empty_table, 0));
        assert!(delegate.row_view_for_row(&empty_table, 0).is_none());

        let plain_ds = MockPlainVideoDataSource {
            items: vec![VlcLibraryRepresentedItem::new(
                Some("Sintel"),
                Some("14:48"),
            )],
        };
        let mut plain_table = VlcTableView::new(Some(&plain_ds));
        assert_eq!(delegate.height_of_row(&plain_table, 0), 42.0);
        assert!(delegate.should_select_row(&plain_table, 0));
        assert!(!delegate.is_group_row(&plain_table, 0));

        match delegate.view_for_table_column_row(&mut plain_table, None, 0) {
            Some(VlcLibraryTableViewItemView::Cell(cv)) => {
                assert_eq!(cv.identifier, VLC_VIDEO_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER);
                assert_eq!(
                    cv.represented_item
                        .as_ref()
                        .and_then(|item| item.display_string.as_deref()),
                    Some("Sintel")
                );
            }
            other => panic!("expected cell view, got {other:?}"),
        }
    }
}
