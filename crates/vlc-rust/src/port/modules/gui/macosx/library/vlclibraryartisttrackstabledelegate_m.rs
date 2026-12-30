//! Pure-Rust port of `videolan/vlc` source file:
//! `modules/gui/macosx/library/VLCLibraryArtistTracksTableDelegate.m`
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Upstream author: Claudio Cambra <developer@claudiocambra.com>
//!
//! Licensed under the GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`; upstream VLC macOS interface module, alongside
//! `LGPL-2.1-or-later` / `GPL-2.0-or-later` project provenance).
//!
//! Implements `VLCLibraryArtistTracksTableDelegate`, a subclass of
//! `VLCLibrarySectionedTableViewDelegate` for displaying sectioned artist tracks:
//! - Non-header rows return `VLCLibraryTrackRowView` and a
//!   `VLCLibrarySongTableCellView` populated via superclass column-cell lookup.
//! - Header rows return a plain `NSTableRowView` embedding a full-width
//!   transparent `VLCLibraryHeaderView` pinned to the superview edges, and
//!   return `None` (`nil`) for individual column cell views.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Upstream VLC source path for this implementation.
pub const UPSTREAM_SOURCE_PATH: &str =
    "modules/gui/macosx/library/VLCLibraryArtistTracksTableDelegate.m";

/// Objective-C class name implemented by this module.
pub const DELEGATE_CLASS_NAME: &str = "VLCLibraryArtistTracksTableDelegate";

/// Objective-C superclass name inherited by this delegate.
pub const DELEGATE_SUPERCLASS_NAME: &str = "VLCLibrarySectionedTableViewDelegate";

/// Default cell view reuse identifier inherited from `VLCLibraryTableViewDelegate`.
pub const DEFAULT_CELL_VIEW_IDENTIFIER: &str = "VLCLibraryTableViewCellIdentifier";

/// Default nib/cell identifier for `VLCLibrarySongTableCellView`.
pub const SONG_CELL_IDENTIFIER: &str = "VLCAudioLibrarySongCellIdentifier";

/// Default medium table row height (`VLCUIUnits.mediumTableViewRowHeight`).
pub const DEFAULT_MEDIUM_ROW_HEIGHT: f64 = 50.0;

/// Zero-origin, zero-extent rectangle corresponding to Cocoa `NSZeroRect`.
pub const NS_ZERO_RECT: NsRect = NsRect {
    x: 0.0,
    y: 0.0,
    width: 0.0,
    height: 0.0,
};

/// Pure-Rust representation of an AppKit `NSRect`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Auto Layout edge constraints created by `-[NSView applyConstraintsToFillSuperview]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SuperviewFillConstraints {
    pub top_inset: i32,
    pub leading_inset: i32,
    pub bottom_inset: i32,
    pub trailing_inset: i32,
    pub active: bool,
}

impl SuperviewFillConstraints {
    /// Zero-inset active constraints pinning all four edges to the superview.
    pub const fn fill() -> Self {
        Self {
            top_inset: 0,
            leading_inset: 0,
            bottom_inset: 0,
            trailing_inset: 0,
            active: true,
        }
    }
}

/// Pure-Rust representation of `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCLibraryRepresentedItem {
    pub item_id: String,
    pub title: String,
    pub detail: Option<String>,
    pub parent_type: String,
    pub track_number: Option<u32>,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl VLCLibraryRepresentedItem {
    /// Creates a represented library item with an identifier and display title.
    pub fn new(item_id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            item_id: item_id.into(),
            title: title.into(),
            detail: None,
            parent_type: String::new(),
            track_number: None,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Protocol equivalent of `VLCLibrarySectionedTableViewDataSource`.
pub trait VLCLibrarySectionedTableViewDataSource {
    /// Returns `true` if `row` represents a section header row.
    fn is_header_row(&self, row: isize) -> bool;

    /// Returns the fallback title for `row`, if available.
    fn title_for_row(&self, row: isize) -> Option<String>;

    /// Returns the represented item for a section header row, if available.
    fn represented_item_for_header_row(&self, row: isize) -> Option<VLCLibraryRepresentedItem> {
        let _ = row;
        None
    }

    /// Returns the represented item for a track/content row, if available.
    fn represented_item_for_row(&self, row: isize) -> Option<VLCLibraryRepresentedItem> {
        let _ = row;
        None
    }

    /// Returns the total number of rows in the sectioned table.
    fn number_of_rows(&self) -> usize;
}

/// Pure-Rust representation of `VLCLibraryHeaderView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCLibraryHeaderView {
    pub frame: NsRect,
    pub shows_background: bool,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub represented_item: Option<VLCLibraryRepresentedItem>,
    pub fallback_title: Option<String>,
    pub fallback_detail: Option<String>,
    pub fill_constraints: Option<SuperviewFillConstraints>,
}

impl VLCLibraryHeaderView {
    /// Equivalent to `-[VLCLibraryHeaderView initWithFrame:showsBackground:]`.
    pub fn init_with_frame(frame: NsRect, shows_background: bool) -> Self {
        Self {
            frame,
            shows_background,
            translates_autoresizing_mask_into_constraints: true,
            represented_item: None,
            fallback_title: None,
            fallback_detail: None,
            fill_constraints: None,
        }
    }

    /// Equivalent to
    /// `-[VLCLibraryHeaderView updateWithRepresentedItem:fallbackTitle:fallbackDetail:]`.
    pub fn update_with_represented_item(
        &mut self,
        represented_item: Option<VLCLibraryRepresentedItem>,
        fallback_title: Option<String>,
        fallback_detail: Option<String>,
    ) {
        self.represented_item = represented_item;
        self.fallback_title = fallback_title;
        self.fallback_detail = fallback_detail;
    }

    /// Equivalent to `-[NSView applyConstraintsToFillSuperview]`.
    pub fn apply_constraints_to_fill_superview(&mut self) {
        self.fill_constraints = Some(SuperviewFillConstraints::fill());
    }

    /// Resolves the effective header title (represented item title or fallback title).
    pub fn resolved_title(&self) -> Option<&str> {
        self.represented_item
            .as_ref()
            .map(|item| item.title.as_str())
            .filter(|title| !title.is_empty())
            .or(self.fallback_title.as_deref())
    }
}

/// Pure-Rust representation of `VLCLibraryTrackRowView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCLibraryTrackRowView {
    pub row: usize,
    pub selected: bool,
    pub emphasized: bool,
}

impl VLCLibraryTrackRowView {
    /// Allocates a track row view for the given zero-based `row`.
    pub const fn new(row: usize) -> Self {
        Self {
            row,
            selected: false,
            emphasized: false,
        }
    }
}

/// Pure-Rust representation of a plain `NSTableRowView` hosting a header subview.
#[derive(Debug, Clone, PartialEq)]
pub struct NsTableRowView {
    pub row: usize,
    pub header_subviews: Vec<VLCLibraryHeaderView>,
}

impl NsTableRowView {
    /// Allocates an empty `NSTableRowView` for `row`.
    pub fn new(row: usize) -> Self {
        Self {
            row,
            header_subviews: Vec::new(),
        }
    }

    /// Equivalent to `-[NSView addSubview:]` for header views in group rows.
    pub fn add_header_subview(&mut self, view: VLCLibraryHeaderView) {
        self.header_subviews.push(view);
    }
}

/// Result of `-[VLCLibraryArtistTracksTableDelegate tableView:rowViewForRow:]`.
#[derive(Debug, Clone, PartialEq)]
pub enum ArtistTracksRowView {
    /// Standard track row (`VLCLibraryTrackRowView`).
    Track(VLCLibraryTrackRowView),
    /// Section header row (`NSTableRowView` containing a full-width `VLCLibraryHeaderView`).
    SectionHeader(NsTableRowView),
}

/// Protocol equivalent of `VLCLibraryTableCellViewProtocol`.
pub trait VLCLibraryTableCellViewProtocol {
    /// Returns the cell reuse identifier.
    fn identifier(&self) -> &str;

    /// Sets the cell reuse identifier.
    fn set_identifier(&mut self, identifier: impl Into<String>);

    /// Returns the currently bound represented item, if any.
    fn represented_item(&self) -> Option<&VLCLibraryRepresentedItem>;

    /// Sets the represented item displayed by this cell view.
    fn set_represented_item(&mut self, represented_item: Option<VLCLibraryRepresentedItem>);
}

/// Pure-Rust representation of `VLCLibrarySongTableCellView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCLibrarySongTableCellView {
    pub identifier: String,
    pub owner_class: &'static str,
    pub represented_item: Option<VLCLibraryRepresentedItem>,
    pub shows_mark_unplayed_button: bool,
}

impl VLCLibrarySongTableCellView {
    /// Equivalent to `+[VLCLibrarySongTableCellView fromNibWithOwner:]`.
    pub fn from_nib_with_owner(owner_class: &'static str) -> Self {
        Self {
            identifier: SONG_CELL_IDENTIFIER.to_owned(),
            owner_class,
            represented_item: None,
            shows_mark_unplayed_button: false,
        }
    }
}

impl VLCLibraryTableCellViewProtocol for VLCLibrarySongTableCellView {
    fn identifier(&self) -> &str {
        &self.identifier
    }

    fn set_identifier(&mut self, identifier: impl Into<String>) {
        self.identifier = identifier.into();
    }

    fn represented_item(&self) -> Option<&VLCLibraryRepresentedItem> {
        self.represented_item.as_ref()
    }

    fn set_represented_item(&mut self, represented_item: Option<VLCLibraryRepresentedItem>) {
        self.represented_item = represented_item;
    }
}

/// Pure-Rust descriptor for an AppKit `NSTableColumn`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsTableColumn {
    pub identifier: String,
    pub title: String,
}

impl NsTableColumn {
    /// Creates a table column descriptor.
    pub fn new(identifier: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            title: title.into(),
        }
    }
}

/// Pure-Rust table view context bundling a sectioned data source and cell reuse pool.
pub struct NsTableView<'a> {
    pub data_source: &'a dyn VLCLibrarySectionedTableViewDataSource,
    reusable_cells: HashMap<String, Vec<VLCLibrarySongTableCellView>>,
}

impl<'a> NsTableView<'a> {
    /// Creates a table view bound to `data_source`.
    pub fn new(data_source: &'a dyn VLCLibrarySectionedTableViewDataSource) -> Self {
        Self {
            data_source,
            reusable_cells: HashMap::new(),
        }
    }

    /// Enqueues a cell view into the reuse pool by its identifier.
    pub fn enqueue_reusable_cell(&mut self, cell: VLCLibrarySongTableCellView) {
        self.reusable_cells
            .entry(cell.identifier.clone())
            .or_default()
            .push(cell);
    }

    /// Equivalent to `-[NSTableView makeViewWithIdentifier:owner:]`.
    pub fn make_view_with_identifier(&mut self, identifier: &str) -> Option<VLCLibrarySongTableCellView> {
        self.reusable_cells
            .get_mut(identifier)
            .and_then(|pool| pool.pop())
    }
}

/// Pure-Rust implementation of `VLCLibraryArtistTracksTableDelegate`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCLibraryArtistTracksTableDelegate {
    pub cell_view_identifier: String,
    pub shows_mark_unplayed_actions: bool,
    pub row_height: f64,
}

impl Default for VLCLibraryArtistTracksTableDelegate {
    fn default() -> Self {
        Self {
            cell_view_identifier: DEFAULT_CELL_VIEW_IDENTIFIER.to_owned(),
            shows_mark_unplayed_actions: false,
            row_height: DEFAULT_MEDIUM_ROW_HEIGHT,
        }
    }
}

impl VLCLibraryArtistTracksTableDelegate {
    /// Creates a new `VLCLibraryArtistTracksTableDelegate`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Validates that `row` is non-negative and within the data source's row count.
    fn validate_row(
        &self,
        data_source: &dyn VLCLibrarySectionedTableViewDataSource,
        row: isize,
    ) -> VlcResult<usize> {
        if row < 0 {
            return Err(VlcError::InvalidArg(format!(
                "negative row index {row} in {DELEGATE_CLASS_NAME}"
            )));
        }
        let idx = row as usize;
        let total = data_source.number_of_rows();
        if idx >= total {
            return Err(VlcError::InvalidArg(format!(
                "row index {idx} out of bounds (number_of_rows={total}) in {DELEGATE_CLASS_NAME}"
            )));
        }
        Ok(idx)
    }

    /// Port of `-[VLCLibraryArtistTracksTableDelegate tableView:rowViewForRow:]`.
    ///
    /// For non-header rows, returns `VLCLibraryTrackRowView`.
    /// For header rows, constructs a plain `NSTableRowView`, creates a transparent
    /// `VLCLibraryHeaderView` (`showsBackground:NO`), updates it with the data source's
    /// header represented item and fallback title, adds it as a subview, and pins it
    /// to fill the superview edges instead of the column content inset.
    pub fn row_view_for_row(
        &self,
        table_view: &NsTableView<'_>,
        row: isize,
    ) -> VlcResult<ArtistTracksRowView> {
        let idx = self.validate_row(table_view.data_source, row)?;
        let data_source = table_view.data_source;

        if !data_source.is_header_row(row) {
            return Ok(ArtistTracksRowView::Track(VLCLibraryTrackRowView::new(idx)));
        }

        let mut row_view = NsTableRowView::new(idx);
        let mut header = VLCLibraryHeaderView::init_with_frame(NS_ZERO_RECT, false);
        header.translates_autoresizing_mask_into_constraints = false;
        header.update_with_represented_item(
            data_source.represented_item_for_header_row(row),
            data_source.title_for_row(row),
            None,
        );
        // Use the group row's edges instead of the table column's content inset.
        header.apply_constraints_to_fill_superview();
        row_view.add_header_subview(header);
        Ok(ArtistTracksRowView::SectionHeader(row_view))
    }

    /// Port of `-[VLCLibraryArtistTracksTableDelegate tableView:viewForTableColumn:row:]`.
    ///
    /// Returns `Ok(None)` (`nil`) for section header rows because headers are hosted
    /// directly inside the `NSTableRowView` returned by [`Self::row_view_for_row`].
    /// For track rows, delegates to the `VLCLibrarySectionedTableViewDelegate` /
    /// `VLCLibraryTableViewDelegate` cell creation, configuration, and item binding flow.
    pub fn view_for_table_column_row(
        &self,
        table_view: &mut NsTableView<'_>,
        _column: Option<&NsTableColumn>,
        row: isize,
    ) -> VlcResult<Option<VLCLibrarySongTableCellView>> {
        let _idx = self.validate_row(table_view.data_source, row)?;

        if table_view.data_source.is_header_row(row) {
            return Ok(None);
        }

        let mut cell_view = match table_view.make_view_with_identifier(&self.cell_view_identifier) {
            Some(reused) => reused,
            None => {
                let mut created = self.make_cell_view();
                created.set_identifier(self.cell_view_identifier.clone());
                created
            }
        };

        self.configure_cell_view(&mut cell_view);

        let represented_item = table_view.data_source.represented_item_for_row(row);
        cell_view.set_represented_item(represented_item);

        Ok(Some(cell_view))
    }

    /// Port of `-[VLCLibraryArtistTracksTableDelegate makeCellView]`.
    ///
    /// Instantiates a `VLCLibrarySongTableCellView` owned by this delegate.
    pub fn make_cell_view(&self) -> VLCLibrarySongTableCellView {
        VLCLibrarySongTableCellView::from_nib_with_owner(DELEGATE_CLASS_NAME)
    }

    /// Applies delegate configuration to a cell view (equivalent to `configureCellView:`).
    pub fn configure_cell_view(&self, cell_view: &mut VLCLibrarySongTableCellView) {
        cell_view.shows_mark_unplayed_button = self.shows_mark_unplayed_actions;
    }
}

impl fmt::Display for VLCLibraryArtistTracksTableDelegate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{DELEGATE_CLASS_NAME} : {DELEGATE_SUPERCLASS_NAME} (cell_id={:?}, row_height={})",
            self.cell_view_identifier, self.row_height
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone)]
    enum MockRow {
        Header {
            title: String,
            item: Option<VLCLibraryRepresentedItem>,
        },
        Track {
            item: VLCLibraryRepresentedItem,
        },
    }

    struct MockArtistTracksDataSource {
        rows: Vec<MockRow>,
    }

    impl VLCLibrarySectionedTableViewDataSource for MockArtistTracksDataSource {
        fn is_header_row(&self, row: isize) -> bool {
            if row < 0 {
                return false;
            }
            matches!(self.rows.get(row as usize), Some(MockRow::Header { .. }))
        }

        fn title_for_row(&self, row: isize) -> Option<String> {
            if row < 0 {
                return None;
            }
            match self.rows.get(row as usize) {
                Some(MockRow::Header { title, .. }) => Some(title.clone()),
                Some(MockRow::Track { item }) => Some(item.title.clone()),
                None => None,
            }
        }

        fn represented_item_for_header_row(&self, row: isize) -> Option<VLCLibraryRepresentedItem> {
            if row < 0 {
                return None;
            }
            match self.rows.get(row as usize) {
                Some(MockRow::Header { item, .. }) => item.clone(),
                _ => None,
            }
        }

        fn represented_item_for_row(&self, row: isize) -> Option<VLCLibraryRepresentedItem> {
            if row < 0 {
                return None;
            }
            match self.rows.get(row as usize) {
                Some(MockRow::Track { item }) => Some(item.clone()),
                _ => None,
            }
        }

        fn number_of_rows(&self) -> usize {
            self.rows.len()
        }
    }

    fn sample_data_source() -> MockArtistTracksDataSource {
        let mut album_header = VLCLibraryRepresentedItem::new("album-1", "Kind of Blue");
        album_header.parent_type = "Artist".to_owned();

        let mut track_1 = VLCLibraryRepresentedItem::new("track-1", "So What");
        track_1.track_number = Some(1);
        track_1.duration = vlc_tick_from_sec(562);

        let mut track_2 = VLCLibraryRepresentedItem::new("track-2", "Freddie Freeloader");
        track_2.track_number = Some(2);
        track_2.duration = vlc_tick_from_sec(586);

        MockArtistTracksDataSource {
            rows: vec![
                MockRow::Header {
                    title: "Album Fallback Title".to_owned(),
                    item: Some(album_header),
                },
                MockRow::Track { item: track_1 },
                MockRow::Header {
                    title: "Untitled Bonus Disc".to_owned(),
                    item: None,
                },
                MockRow::Track { item: track_2 },
            ],
        }
    }

    #[test]
    fn header_row_view_embeds_transparent_fill_header_view() {
        let data_source = sample_data_source();
        let table_view = NsTableView::new(&data_source);
        let delegate = VLCLibraryArtistTracksTableDelegate::new();

        let row_view = delegate
            .row_view_for_row(&table_view, 0)
            .expect("header row 0 should succeed");

        match row_view {
            ArtistTracksRowView::SectionHeader(ns_row) => {
                assert_eq!(ns_row.row, 0);
                assert_eq!(ns_row.header_subviews.len(), 1);
                let header = &ns_row.header_subviews[0];
                assert_eq!(header.frame, NS_ZERO_RECT);
                assert!(!header.shows_background);
                assert!(!header.translates_autoresizing_mask_into_constraints);
                assert_eq!(header.fallback_title.as_deref(), Some("Album Fallback Title"));
                assert_eq!(header.fallback_detail, None);
                assert_eq!(header.resolved_title(), Some("Kind of Blue"));
                assert_eq!(header.fill_constraints, Some(SuperviewFillConstraints::fill()));
            }
            ArtistTracksRowView::Track(_) => panic!("expected SectionHeader for row 0"),
        }

        // Row 2 has no represented_item, so resolved_title falls back to title_for_row.
        let fallback_row = delegate
            .row_view_for_row(&table_view, 2)
            .expect("header row 2 should succeed");
        match fallback_row {
            ArtistTracksRowView::SectionHeader(ns_row) => {
                let header = &ns_row.header_subviews[0];
                assert_eq!(header.represented_item, None);
                assert_eq!(header.resolved_title(), Some("Untitled Bonus Disc"));
            }
            ArtistTracksRowView::Track(_) => panic!("expected SectionHeader for row 2"),
        }
    }

    #[test]
    fn track_row_view_returns_vlc_library_track_row_view() {
        let data_source = sample_data_source();
        let table_view = NsTableView::new(&data_source);
        let delegate = VLCLibraryArtistTracksTableDelegate::new();

        let row_view = delegate
            .row_view_for_row(&table_view, 1)
            .expect("track row 1 should succeed");

        assert_eq!(row_view, ArtistTracksRowView::Track(VLCLibraryTrackRowView::new(1)));
    }

    #[test]
    fn view_for_table_column_returns_none_for_header_and_song_cell_for_track() {
        let data_source = sample_data_source();
        let mut table_view = NsTableView::new(&data_source);
        let mut delegate = VLCLibraryArtistTracksTableDelegate::new();
        delegate.shows_mark_unplayed_actions = true;
        let column = NsTableColumn::new("song", "Songs");

        let header_cell = delegate
            .view_for_table_column_row(&mut table_view, Some(&column), 0)
            .expect("header row column query should succeed");
        assert_eq!(header_cell, None);

        let track_cell = delegate
            .view_for_table_column_row(&mut table_view, Some(&column), 1)
            .expect("track row column query should succeed")
            .expect("track row must return a song table cell view");

        assert_eq!(track_cell.identifier(), DEFAULT_CELL_VIEW_IDENTIFIER);
        assert_eq!(track_cell.owner_class, DELEGATE_CLASS_NAME);
        assert!(track_cell.shows_mark_unplayed_button);
        assert_eq!(
            track_cell.represented_item().map(|item| item.title.as_str()),
            Some("So What")
        );

        // Enqueue the cell back into the reuse pool and verify reuse on row 3.
        table_view.enqueue_reusable_cell(track_cell);
        let reused_cell = delegate
            .view_for_table_column_row(&mut table_view, Some(&column), 3)
            .expect("track row 3 should succeed")
            .expect("track row 3 must reuse pooled cell view");
        assert_eq!(
            reused_cell.represented_item().map(|item| item.title.as_str()),
            Some("Freddie Freeloader")
        );
    }

    #[test]
    fn make_cell_view_and_out_of_bounds_validation() {
        let data_source = sample_data_source();
        let mut table_view = NsTableView::new(&data_source);
        let delegate = VLCLibraryArtistTracksTableDelegate::new();

        let fresh_cell = delegate.make_cell_view();
        assert_eq!(fresh_cell.identifier(), SONG_CELL_IDENTIFIER);
        assert_eq!(fresh_cell.owner_class, DELEGATE_CLASS_NAME);
        assert_eq!(fresh_cell.represented_item(), None);

        assert!(matches!(
            delegate.row_view_for_row(&table_view, -1),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            delegate.view_for_table_column_row(&mut table_view, None, 99),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
