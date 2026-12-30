//! Pure-Rust port of `videolan/vlc` upstream file:
//! `modules/gui/macosx/library/VLCLibrarySectionedTableViewDelegate.h`
//!
//! Copyright (C) 2025 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Upstream license: GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (`GPL-2.0-or-later`; project-wide VLC provenance: `LGPL-2.1-or-later` / `GPL-2.0-or-later`).
//!
//! Upstream Objective-C declaration:
//! ```objc
//! #import "library/VLCLibraryTableViewDelegate.h"
//!
//! @interface VLCLibrarySectionedTableViewDelegate : VLCLibraryTableViewDelegate
//!
//! @property (readwrite) CGFloat rowHeight;
//!
//! @end
//! ```

use std::fmt;

use crate::prelude::*;

/// Upstream VLC source path for this header.
pub const UPSTREAM_HEADER_PATH: &str =
    "modules/gui/macosx/library/VLCLibrarySectionedTableViewDelegate.h";

/// Objective-C `#import` superclass header path.
pub const SUPERCLASS_HEADER_PATH: &str = "library/VLCLibraryTableViewDelegate.h";

/// Objective-C class name declared by this `@interface`.
pub const DELEGATE_CLASS_NAME: &str = "VLCLibrarySectionedTableViewDelegate";

/// Objective-C superclass name inherited by this `@interface`.
pub const DELEGATE_SUPERCLASS_NAME: &str = "VLCLibraryTableViewDelegate";

/// Default table row height (`VLCUIUnits.mediumTableViewRowHeight = 50`).
pub const DEFAULT_MEDIUM_TABLE_VIEW_ROW_HEIGHT: f64 = 50.0;

/// Default section header view height (`VLCLibraryHeaderViewHeight = 66.f`).
pub const SECTION_HEADER_VIEW_HEIGHT: f64 = 66.0;

/// Default reuse identifier for section header views (`VLCLibraryHeaderViewIdentifier`).
pub const SECTION_HEADER_VIEW_IDENTIFIER: &str = "VLCLibraryHeaderView";

/// Lightweight represented item passed to section header views
/// (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryRepresentedItem {
    pub item_id: u64,
    pub title: String,
    pub detail: String,
    pub meta: VlcMeta,
}

impl VlcLibraryRepresentedItem {
    /// Creates a new represented library item with title and detail strings.
    pub fn new(item_id: u64, title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            item_id,
            title: title.into(),
            detail: detail.into(),
            meta: VlcMeta::new(),
        }
    }
}

/// Pure-Rust representation of `VLCLibraryHeaderView` rendered for header rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibrarySectionHeaderView {
    pub identifier: String,
    pub represented_item: Option<VlcLibraryRepresentedItem>,
    pub resolved_title: String,
    pub resolved_detail: String,
}

impl Default for VlcLibrarySectionHeaderView {
    fn default() -> Self {
        Self {
            identifier: SECTION_HEADER_VIEW_IDENTIFIER.to_owned(),
            represented_item: None,
            resolved_title: String::new(),
            resolved_detail: String::new(),
        }
    }
}

impl VlcLibrarySectionHeaderView {
    /// Updates the header view with an optional represented item and fallback strings.
    pub fn update_with_represented_item(
        &mut self,
        represented_item: Option<VlcLibraryRepresentedItem>,
        fallback_title: Option<&str>,
        fallback_detail: Option<&str>,
    ) {
        if let Some(ref item) = represented_item {
            self.resolved_title = if item.title.is_empty() {
                fallback_title.unwrap_or_default().to_owned()
            } else {
                item.title.clone()
            };
            self.resolved_detail = if item.detail.is_empty() {
                fallback_detail.unwrap_or_default().to_owned()
            } else {
                item.detail.clone()
            };
        } else {
            self.resolved_title = fallback_title.unwrap_or_default().to_owned();
            self.resolved_detail = fallback_detail.unwrap_or_default().to_owned();
        }
        self.represented_item = represented_item;
    }
}

/// Pure-Rust representation of `NSView<VLCLibraryTableCellViewProtocol>`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryTableCellView {
    pub identifier: String,
    pub row: usize,
    pub shows_mark_unplayed_actions: bool,
    pub meta: VlcMeta,
}

impl VlcLibraryTableCellView {
    /// Creates a new cell view descriptor with the given reuse identifier.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            row: 0,
            shows_mark_unplayed_actions: false,
            meta: VlcMeta::new(),
        }
    }
}

/// Pure-Rust representation of `VLCLibrarySectionedHeaderRowView : NSTableRowView`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VlcLibrarySectionedHeaderRowView {
    pub wants_layer: bool,
    pub masks_to_bounds: bool,
}

impl Default for VlcLibrarySectionedHeaderRowView {
    fn default() -> Self {
        Self {
            wants_layer: true,
            masks_to_bounds: false,
        }
    }
}

/// View kind returned for a row in a sectioned library table view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcLibraryRowViewKind {
    Header(VlcLibrarySectionHeaderView),
    Cell(VlcLibraryTableCellView),
}

/// Pure-Rust equivalent of `@protocol VLCLibrarySectionedTableViewDataSource`.
pub trait VlcLibrarySectionedTableViewDataSource {
    /// Returns `true` if `row` is a section header row.
    fn is_header_row(&self, row: isize) -> VlcResult<bool>;

    /// Returns the display title for `row`.
    fn title_for_row(&self, row: isize) -> VlcResult<String>;

    /// Optional represented item associated with a header row.
    fn represented_item_for_header_row(&self, _row: isize) -> Option<VlcLibraryRepresentedItem> {
        None
    }
}

/// Abstract delegate contract corresponding to the Objective-C superclass
/// `@interface VLCLibraryTableViewDelegate : NSObject <NSTableViewDelegate>`.
pub trait VlcLibraryTableViewDelegate {
    /// Returns the Objective-C class name of the concrete delegate.
    fn class_name(&self) -> &'static str {
        DELEGATE_SUPERCLASS_NAME
    }

    /// Returns `@property (readwrite, assign) NSString *cellViewIdentifier;`.
    fn cell_view_identifier(&self) -> &str;

    /// Sets `@property (readwrite, assign) NSString *cellViewIdentifier;`.
    fn set_cell_view_identifier(&mut self, identifier: impl Into<String>);

    /// Returns `@property (readwrite) BOOL showsMarkUnplayedActions;`.
    fn shows_mark_unplayed_actions(&self) -> bool;

    /// Sets `@property (readwrite) BOOL showsMarkUnplayedActions;`.
    fn set_shows_mark_unplayed_actions(&mut self, shows: bool);

    /// Equivalent to `- (NSView<VLCLibraryTableCellViewProtocol> *)makeCellView;`.
    fn make_cell_view(&self) -> VlcLibraryTableCellView;

    /// Equivalent to `- (void)configureCellView:(NSView<VLCLibraryTableCellViewProtocol> *)cellView;`.
    fn configure_cell_view(&self, cell_view: &mut VlcLibraryTableCellView);
}

/// Pure-Rust port of `@interface VLCLibrarySectionedTableViewDelegate : VLCLibraryTableViewDelegate`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibrarySectionedTableViewDelegate {
    cell_view_identifier: String,
    shows_mark_unplayed_actions: bool,
    row_height: f64,
}

impl Default for VlcLibrarySectionedTableViewDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibrarySectionedTableViewDelegate {
    /// Creates a new `VlcLibrarySectionedTableViewDelegate` with default row height
    /// (`VLCUIUnits.mediumTableViewRowHeight = 50.0`).
    pub fn new() -> Self {
        Self {
            cell_view_identifier: String::new(),
            shows_mark_unplayed_actions: false,
            row_height: DEFAULT_MEDIUM_TABLE_VIEW_ROW_HEIGHT,
        }
    }

    /// Creates a delegate with a validated custom `row_height`.
    pub fn with_row_height(row_height: f64) -> VlcResult<Self> {
        let mut delegate = Self::new();
        delegate.set_row_height(row_height)?;
        Ok(delegate)
    }

    /// Creates a delegate initialized with inherited `VLCLibraryTableViewDelegate` state
    /// and a validated `row_height`.
    pub fn with_base(
        cell_view_identifier: impl Into<String>,
        shows_mark_unplayed_actions: bool,
        row_height: f64,
    ) -> VlcResult<Self> {
        validate_row_height(row_height)?;
        Ok(Self {
            cell_view_identifier: cell_view_identifier.into(),
            shows_mark_unplayed_actions,
            row_height,
        })
    }

    /// Returns the Objective-C superclass name declared in `@interface`.
    pub const fn superclass_name(&self) -> &'static str {
        DELEGATE_SUPERCLASS_NAME
    }

    /// Returns `@property (readwrite) CGFloat rowHeight;`.
    pub const fn row_height(&self) -> f64 {
        self.row_height
    }

    /// Sets `@property (readwrite) CGFloat rowHeight;`, rejecting non-finite or negative heights.
    pub fn set_row_height(&mut self, row_height: f64) -> VlcResult<()> {
        validate_row_height(row_height)?;
        self.row_height = row_height;
        Ok(())
    }

    /// Mirrors `-[VLCLibrarySectionedTableViewDelegate tableView:heightOfRow:]`.
    pub fn height_of_row(
        &self,
        data_source: Option<&dyn VlcLibrarySectionedTableViewDataSource>,
        row: isize,
    ) -> VlcResult<f64> {
        validate_row_index(row)?;
        if let Some(ds) = data_source
            && ds.is_header_row(row)?
        {
            return Ok(SECTION_HEADER_VIEW_HEIGHT);
        }
        Ok(self.row_height)
    }

    /// Mirrors `-[VLCLibrarySectionedTableViewDelegate tableView:shouldSelectRow:]`.
    pub fn should_select_row(
        &self,
        data_source: Option<&dyn VlcLibrarySectionedTableViewDataSource>,
        row: isize,
    ) -> VlcResult<bool> {
        validate_row_index(row)?;
        if let Some(ds) = data_source {
            return Ok(!ds.is_header_row(row)?);
        }
        Ok(true)
    }

    /// Mirrors `-[VLCLibrarySectionedTableViewDelegate tableView:isGroupRow:]`.
    pub fn is_group_row(
        &self,
        data_source: Option<&dyn VlcLibrarySectionedTableViewDataSource>,
        row: isize,
    ) -> VlcResult<bool> {
        validate_row_index(row)?;
        if let Some(ds) = data_source {
            return ds.is_header_row(row);
        }
        Ok(false)
    }

    /// Mirrors `-[VLCLibrarySectionedTableViewDelegate tableView:viewForTableColumn:row:]`.
    pub fn view_for_row(
        &self,
        data_source: Option<&dyn VlcLibrarySectionedTableViewDataSource>,
        row: isize,
    ) -> VlcResult<VlcLibraryRowViewKind> {
        validate_row_index(row)?;
        if let Some(ds) = data_source
            && ds.is_header_row(row)?
        {
            let title = ds.title_for_row(row)?;
            let represented_item = ds.represented_item_for_header_row(row);
            let mut header = VlcLibrarySectionHeaderView::default();
            header.update_with_represented_item(represented_item, Some(&title), None);
            return Ok(VlcLibraryRowViewKind::Header(header));
        }

        let mut cell = self.make_cell_view();
        cell.row = row as usize;
        self.configure_cell_view(&mut cell);
        Ok(VlcLibraryRowViewKind::Cell(cell))
    }

    /// Mirrors `-[VLCLibrarySectionedTableViewDelegate tableView:rowViewForRow:]`.
    pub fn row_view_for_row(
        &self,
        data_source: Option<&dyn VlcLibrarySectionedTableViewDataSource>,
        row: isize,
    ) -> VlcResult<Option<VlcLibrarySectionedHeaderRowView>> {
        validate_row_index(row)?;
        if let Some(ds) = data_source
            && ds.is_header_row(row)?
        {
            return Ok(Some(VlcLibrarySectionedHeaderRowView::default()));
        }
        Ok(None)
    }
}

impl VlcLibraryTableViewDelegate for VlcLibrarySectionedTableViewDelegate {
    fn class_name(&self) -> &'static str {
        DELEGATE_CLASS_NAME
    }

    fn cell_view_identifier(&self) -> &str {
        &self.cell_view_identifier
    }

    fn set_cell_view_identifier(&mut self, identifier: impl Into<String>) {
        self.cell_view_identifier = identifier.into();
    }

    fn shows_mark_unplayed_actions(&self) -> bool {
        self.shows_mark_unplayed_actions
    }

    fn set_shows_mark_unplayed_actions(&mut self, shows: bool) {
        self.shows_mark_unplayed_actions = shows;
    }

    fn make_cell_view(&self) -> VlcLibraryTableCellView {
        VlcLibraryTableCellView::new(self.cell_view_identifier.clone())
    }

    fn configure_cell_view(&self, cell_view: &mut VlcLibraryTableCellView) {
        cell_view.identifier = self.cell_view_identifier.clone();
        cell_view.shows_mark_unplayed_actions = self.shows_mark_unplayed_actions;
    }
}

impl fmt::Display for VlcLibrarySectionedTableViewDelegate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{DELEGATE_CLASS_NAME} : {DELEGATE_SUPERCLASS_NAME} (cell_id={:?}, shows_mark_unplayed={}, row_height={})",
            self.cell_view_identifier, self.shows_mark_unplayed_actions, self.row_height
        )
    }
}

fn validate_row_height(row_height: f64) -> VlcResult<()> {
    if !row_height.is_finite() || row_height < 0.0 {
        return Err(VlcError::InvalidArg(format!(
            "invalid rowHeight {row_height} in {DELEGATE_CLASS_NAME}"
        )));
    }
    Ok(())
}

fn validate_row_index(row: isize) -> VlcResult<()> {
    if row < 0 {
        return Err(VlcError::InvalidArg(format!(
            "negative row index {row} in {DELEGATE_CLASS_NAME}"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockSectionedDataSource {
        rows: Vec<(bool, String, Option<VlcLibraryRepresentedItem>)>,
    }

    impl VlcLibrarySectionedTableViewDataSource for MockSectionedDataSource {
        fn is_header_row(&self, row: isize) -> VlcResult<bool> {
            let idx = usize::try_from(row)
                .map_err(|_| VlcError::InvalidArg(format!("negative row {row}")))?;
            self.rows
                .get(idx)
                .map(|entry| entry.0)
                .ok_or_else(|| VlcError::NotFound(format!("row {row} out of range")))
        }

        fn title_for_row(&self, row: isize) -> VlcResult<String> {
            let idx = usize::try_from(row)
                .map_err(|_| VlcError::InvalidArg(format!("negative row {row}")))?;
            self.rows
                .get(idx)
                .map(|entry| entry.1.clone())
                .ok_or_else(|| VlcError::NotFound(format!("row {row} out of range")))
        }

        fn represented_item_for_header_row(&self, row: isize) -> Option<VlcLibraryRepresentedItem> {
            usize::try_from(row)
                .ok()
                .and_then(|idx| self.rows.get(idx))
                .and_then(|entry| entry.2.clone())
        }
    }

    #[test]
    fn default_properties_and_provenance_match_upstream() {
        let delegate = VlcLibrarySectionedTableViewDelegate::new();
        assert_eq!(delegate.class_name(), "VLCLibrarySectionedTableViewDelegate");
        assert_eq!(delegate.superclass_name(), "VLCLibraryTableViewDelegate");
        assert_eq!(delegate.row_height(), DEFAULT_MEDIUM_TABLE_VIEW_ROW_HEIGHT);
        assert_eq!(delegate.row_height(), 50.0);
        assert_eq!(
            UPSTREAM_HEADER_PATH,
            "modules/gui/macosx/library/VLCLibrarySectionedTableViewDelegate.h"
        );
        assert_eq!(
            SUPERCLASS_HEADER_PATH,
            "library/VLCLibraryTableViewDelegate.h"
        );
        assert_eq!(delegate, VlcLibrarySectionedTableViewDelegate::default());
    }

    #[test]
    fn row_height_property_updates_and_rejects_invalid_values() {
        let mut delegate = VlcLibrarySectionedTableViewDelegate::with_row_height(72.5)
            .expect("valid initial height");
        assert_eq!(delegate.row_height(), 72.5);

        delegate.set_row_height(100.0).expect("valid updated height");
        assert_eq!(delegate.row_height(), 100.0);

        assert!(matches!(
            delegate.set_row_height(-1.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            delegate.set_row_height(f64::NAN),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            delegate.set_row_height(f64::INFINITY),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(delegate.row_height(), 100.0);
    }

    #[test]
    fn sectioned_data_source_controls_header_and_item_row_behavior() {
        let mut delegate = VlcLibrarySectionedTableViewDelegate::with_base(
            "VLCLibraryTableCellView",
            true,
            64.0,
        )
        .expect("valid base delegate");
        delegate.set_row_height(56.0).expect("valid row height");

        let ds = MockSectionedDataSource {
            rows: vec![
                (
                    true,
                    "Albums".to_owned(),
                    Some(VlcLibraryRepresentedItem::new(7, "Albums", "3 items")),
                ),
                (false, "Track 1".to_owned(), None),
            ],
        };

        assert_eq!(
            delegate.height_of_row(Some(&ds), 0).expect("header height"),
            SECTION_HEADER_VIEW_HEIGHT
        );
        assert_eq!(
            delegate.height_of_row(Some(&ds), 1).expect("item height"),
            56.0
        );

        assert!(!delegate.should_select_row(Some(&ds), 0).expect("header select"));
        assert!(delegate.should_select_row(Some(&ds), 1).expect("item select"));

        assert!(delegate.is_group_row(Some(&ds), 0).expect("header group"));
        assert!(!delegate.is_group_row(Some(&ds), 1).expect("item group"));

        let header_view = delegate.view_for_row(Some(&ds), 0).expect("header view");
        match header_view {
            VlcLibraryRowViewKind::Header(header) => {
                assert_eq!(header.identifier, SECTION_HEADER_VIEW_IDENTIFIER);
                assert_eq!(header.resolved_title, "Albums");
                assert_eq!(header.resolved_detail, "3 items");
            }
            VlcLibraryRowViewKind::Cell(_) => panic!("expected header view for row 0"),
        }

        let item_view = delegate.view_for_row(Some(&ds), 1).expect("cell view");
        match item_view {
            VlcLibraryRowViewKind::Cell(cell) => {
                assert_eq!(cell.identifier, "VLCLibraryTableCellView");
                assert_eq!(cell.row, 1);
                assert!(cell.shows_mark_unplayed_actions);
            }
            VlcLibraryRowViewKind::Header(_) => panic!("expected cell view for row 1"),
        }

        assert!(delegate.row_view_for_row(Some(&ds), 0).expect("header rowView").is_some());
        assert!(delegate.row_view_for_row(Some(&ds), 1).expect("item rowView").is_none());
    }

    #[test]
    fn fallback_without_sectioned_data_source_and_negative_row_rejection() {
        let mut delegate = VlcLibrarySectionedTableViewDelegate::new();
        delegate.set_cell_view_identifier("DefaultCell");
        delegate.set_shows_mark_unplayed_actions(false);

        assert_eq!(
            delegate.height_of_row(None, 0).expect("fallback height"),
            DEFAULT_MEDIUM_TABLE_VIEW_ROW_HEIGHT
        );
        assert!(delegate.should_select_row(None, 0).expect("fallback select"));
        assert!(!delegate.is_group_row(None, 0).expect("fallback group"));
        assert!(delegate.row_view_for_row(None, 0).expect("fallback rowView").is_none());

        assert!(matches!(
            delegate.height_of_row(None, -1),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            delegate.view_for_row(None, -2),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
