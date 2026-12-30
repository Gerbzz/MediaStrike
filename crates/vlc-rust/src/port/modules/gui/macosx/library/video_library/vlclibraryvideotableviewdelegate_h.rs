//! Pure-Rust port of `videolan/vlc` upstream header:
//! `modules/gui/macosx/library/video-library/VLCLibraryVideoTableViewDelegate.h`
//!
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Upstream license: GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (`GPL-2.0-or-later`; project-wide VLC provenance: `LGPL-2.1-or-later` / `GPL-2.0-or-later`).
//!
//! Upstream Objective-C declaration:
//! ```objc
//! #import <Cocoa/Cocoa.h>
//!
//! #import "library/VLCLibrarySectionedTableViewDelegate.h"
//!
//! NS_ASSUME_NONNULL_BEGIN
//!
//! @interface VLCLibraryVideoTableViewDelegate : VLCLibrarySectionedTableViewDelegate
//!
//! @end
//!
//! NS_ASSUME_NONNULL_END
//! ```

use std::fmt;

use crate::prelude::*;

/// Upstream VLC source path for this header.
pub const UPSTREAM_HEADER_PATH: &str =
    "modules/gui/macosx/library/video-library/VLCLibraryVideoTableViewDelegate.h";

/// Objective-C `#import` superclass header path.
pub const SUPERCLASS_HEADER_PATH: &str = "library/VLCLibrarySectionedTableViewDelegate.h";

/// Objective-C class name declared by this `@interface`.
pub const DELEGATE_CLASS_NAME: &str = "VLCLibraryVideoTableViewDelegate";

/// Objective-C superclass name inherited by this `@interface`.
pub const DELEGATE_SUPERCLASS_NAME: &str = "VLCLibrarySectionedTableViewDelegate";

/// Default cell view reuse identifier configured by `VLCLibraryVideoTableViewDelegate`.
pub const VIDEO_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER: &str =
    "VLCVideoLibraryTableViewCellIdentifier";

/// Default video library table row height (`VLCUIUnits.videoLibraryTableViewRowHeight = 42`).
pub const VIDEO_LIBRARY_TABLE_VIEW_ROW_HEIGHT: f64 = 42.0;

/// Default section header view height inherited from `VLCLibrarySectionedTableViewDelegate`
/// (`VLCLibraryHeaderViewHeight = 66.f`).
pub const SECTION_HEADER_VIEW_HEIGHT: f64 = 66.0;

/// Default reuse identifier for section header views (`VLCLibraryHeaderViewIdentifier`).
pub const SECTION_HEADER_VIEW_IDENTIFIER: &str = "VLCLibraryHeaderView";

/// Lightweight represented item passed to video library table and section header views
/// (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryVideoRepresentedItem {
    pub item_id: u64,
    pub title: String,
    pub detail: String,
    pub category: EsCategory,
    pub last_played_tick: VlcTick,
    pub meta: VlcMeta,
}

impl VlcLibraryVideoRepresentedItem {
    /// Creates a new represented video library item with title and detail strings.
    pub fn new(item_id: u64, title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            item_id,
            title: title.into(),
            detail: detail.into(),
            category: EsCategory::Video,
            last_played_tick: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    /// Returns `true` if a valid playback timestamp has been recorded.
    pub const fn has_been_played(&self) -> bool {
        self.last_played_tick > VLC_TICK_INVALID
    }
}

/// Pure-Rust representation of `VLCLibraryHeaderView` rendered for video section header rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryVideoSectionHeaderView {
    pub identifier: String,
    pub represented_item: Option<VlcLibraryVideoRepresentedItem>,
    pub resolved_title: String,
    pub resolved_detail: String,
}

impl Default for VlcLibraryVideoSectionHeaderView {
    fn default() -> Self {
        Self {
            identifier: SECTION_HEADER_VIEW_IDENTIFIER.to_owned(),
            represented_item: None,
            resolved_title: String::new(),
            resolved_detail: String::new(),
        }
    }
}

impl VlcLibraryVideoSectionHeaderView {
    /// Updates the header view with an optional represented item and fallback strings.
    pub fn update_with_represented_item(
        &mut self,
        represented_item: Option<VlcLibraryVideoRepresentedItem>,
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

/// Pure-Rust representation of `NSView<VLCLibraryTableCellViewProtocol>` for video rows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryVideoTableCellView {
    pub identifier: String,
    pub row: usize,
    pub shows_mark_unplayed_actions: bool,
    pub represented_item: Option<VlcLibraryVideoRepresentedItem>,
    pub meta: VlcMeta,
}

impl VlcLibraryVideoTableCellView {
    /// Creates a new cell view descriptor with the given reuse identifier.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            row: 0,
            shows_mark_unplayed_actions: false,
            represented_item: None,
            meta: VlcMeta::new(),
        }
    }
}

/// Pure-Rust representation of `VLCLibrarySectionedHeaderRowView : NSTableRowView`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VlcLibraryVideoSectionedHeaderRowView {
    pub wants_layer: bool,
    pub masks_to_bounds: bool,
}

impl Default for VlcLibraryVideoSectionedHeaderRowView {
    fn default() -> Self {
        Self {
            wants_layer: true,
            masks_to_bounds: false,
        }
    }
}

/// View kind returned for a row in the sectioned video library table view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcLibraryVideoRowViewKind {
    Header(VlcLibraryVideoSectionHeaderView),
    Cell(VlcLibraryVideoTableCellView),
}

/// Pure-Rust equivalent of `@protocol VLCLibrarySectionedTableViewDataSource`
/// consumed by `VLCLibraryVideoTableViewDelegate` via its superclass.
pub trait VlcLibraryVideoSectionedTableViewDataSource {
    /// Returns `true` if `row` is a section header row.
    fn is_header_row(&self, row: isize) -> VlcResult<bool>;

    /// Returns the display title for `row`.
    fn title_for_row(&self, row: isize) -> VlcResult<String>;

    /// Optional represented item associated with a header row.
    fn represented_item_for_header_row(&self, _row: isize) -> Option<VlcLibraryVideoRepresentedItem> {
        None
    }

    /// Optional represented item associated with a video library item row.
    fn represented_item_for_row(&self, _row: isize) -> Option<VlcLibraryVideoRepresentedItem> {
        None
    }
}

/// Inherited delegate contract corresponding to
/// `VLCLibrarySectionedTableViewDelegate : VLCLibraryTableViewDelegate`.
pub trait VlcLibrarySectionedTableViewDelegateContract {
    /// Returns the Objective-C class name of the concrete delegate.
    fn class_name(&self) -> &'static str;

    /// Returns the Objective-C superclass name of the concrete delegate.
    fn superclass_name(&self) -> &'static str;

    /// Returns `@property (readwrite, assign) NSString *cellViewIdentifier;`.
    fn cell_view_identifier(&self) -> &str;

    /// Sets `@property (readwrite, assign) NSString *cellViewIdentifier;`.
    fn set_cell_view_identifier(&mut self, identifier: impl Into<String>);

    /// Returns `@property (readwrite) BOOL showsMarkUnplayedActions;`.
    fn shows_mark_unplayed_actions(&self) -> bool;

    /// Sets `@property (readwrite) BOOL showsMarkUnplayedActions;`.
    fn set_shows_mark_unplayed_actions(&mut self, shows: bool);

    /// Returns `@property (readwrite) CGFloat rowHeight;`.
    fn row_height(&self) -> f64;

    /// Sets `@property (readwrite) CGFloat rowHeight;`.
    fn set_row_height(&mut self, row_height: f64) -> VlcResult<()>;

    /// Equivalent to `- (NSView<VLCLibraryTableCellViewProtocol> *)makeCellView;`.
    fn make_cell_view(&self) -> VlcLibraryVideoTableCellView;

    /// Equivalent to `- (void)configureCellView:(NSView<VLCLibraryTableCellViewProtocol> *)cellView;`.
    fn configure_cell_view(&self, cell_view: &mut VlcLibraryVideoTableCellView);
}

/// Pure-Rust port of
/// `@interface VLCLibraryVideoTableViewDelegate : VLCLibrarySectionedTableViewDelegate`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryVideoTableViewDelegate {
    cell_view_identifier: String,
    shows_mark_unplayed_actions: bool,
    row_height: f64,
}

impl Default for VlcLibraryVideoTableViewDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryVideoTableViewDelegate {
    /// Creates a new `VlcLibraryVideoTableViewDelegate` configured with
    /// `VIDEO_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER` and
    /// `VIDEO_LIBRARY_TABLE_VIEW_ROW_HEIGHT` (`42.0`).
    pub fn new() -> Self {
        Self {
            cell_view_identifier: VIDEO_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER.to_owned(),
            shows_mark_unplayed_actions: false,
            row_height: VIDEO_LIBRARY_TABLE_VIEW_ROW_HEIGHT,
        }
    }

    /// Creates a delegate with a validated custom `row_height`.
    pub fn with_row_height(row_height: f64) -> VlcResult<Self> {
        let mut delegate = Self::new();
        delegate.set_row_height(row_height)?;
        Ok(delegate)
    }

    /// Creates a delegate with explicit inherited superclass properties and validation.
    pub fn with_config(
        cell_view_identifier: impl Into<String>,
        shows_mark_unplayed_actions: bool,
        row_height: f64,
    ) -> VlcResult<Self> {
        let identifier = cell_view_identifier.into();
        validate_cell_view_identifier(&identifier)?;
        validate_row_height(row_height)?;
        Ok(Self {
            cell_view_identifier: identifier,
            shows_mark_unplayed_actions,
            row_height,
        })
    }

    /// Validates that the configured reuse identifier and row height are valid.
    pub fn validate(&self) -> VlcResult<()> {
        validate_cell_view_identifier(&self.cell_view_identifier)?;
        validate_row_height(self.row_height)?;
        Ok(())
    }

    /// Mirrors inherited `-[VLCLibrarySectionedTableViewDelegate tableView:heightOfRow:]`.
    pub fn height_of_row(
        &self,
        data_source: Option<&dyn VlcLibraryVideoSectionedTableViewDataSource>,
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

    /// Mirrors inherited `-[VLCLibrarySectionedTableViewDelegate tableView:shouldSelectRow:]`.
    pub fn should_select_row(
        &self,
        data_source: Option<&dyn VlcLibraryVideoSectionedTableViewDataSource>,
        row: isize,
    ) -> VlcResult<bool> {
        validate_row_index(row)?;
        if let Some(ds) = data_source {
            return Ok(!ds.is_header_row(row)?);
        }
        Ok(true)
    }

    /// Mirrors inherited `-[VLCLibrarySectionedTableViewDelegate tableView:isGroupRow:]`.
    pub fn is_group_row(
        &self,
        data_source: Option<&dyn VlcLibraryVideoSectionedTableViewDataSource>,
        row: isize,
    ) -> VlcResult<bool> {
        validate_row_index(row)?;
        if let Some(ds) = data_source {
            return ds.is_header_row(row);
        }
        Ok(false)
    }

    /// Mirrors inherited `-[VLCLibrarySectionedTableViewDelegate tableView:viewForTableColumn:row:]`.
    pub fn view_for_row(
        &self,
        data_source: Option<&dyn VlcLibraryVideoSectionedTableViewDataSource>,
        row: isize,
    ) -> VlcResult<VlcLibraryVideoRowViewKind> {
        validate_row_index(row)?;
        if let Some(ds) = data_source {
            if ds.is_header_row(row)? {
                let title = ds.title_for_row(row)?;
                let represented_item = ds.represented_item_for_header_row(row);
                let mut header = VlcLibraryVideoSectionHeaderView::default();
                header.update_with_represented_item(represented_item, Some(&title), None);
                return Ok(VlcLibraryVideoRowViewKind::Header(header));
            }

            let mut cell = self.make_cell_view();
            cell.row = row as usize;
            cell.represented_item = ds.represented_item_for_row(row);
            self.configure_cell_view(&mut cell);
            return Ok(VlcLibraryVideoRowViewKind::Cell(cell));
        }

        let mut cell = self.make_cell_view();
        cell.row = row as usize;
        self.configure_cell_view(&mut cell);
        Ok(VlcLibraryVideoRowViewKind::Cell(cell))
    }

    /// Mirrors inherited `-[VLCLibrarySectionedTableViewDelegate tableView:rowViewForRow:]`.
    pub fn row_view_for_row(
        &self,
        data_source: Option<&dyn VlcLibraryVideoSectionedTableViewDataSource>,
        row: isize,
    ) -> VlcResult<Option<VlcLibraryVideoSectionedHeaderRowView>> {
        validate_row_index(row)?;
        if let Some(ds) = data_source
            && ds.is_header_row(row)?
        {
            return Ok(Some(VlcLibraryVideoSectionedHeaderRowView::default()));
        }
        Ok(None)
    }
}

impl VlcLibrarySectionedTableViewDelegateContract for VlcLibraryVideoTableViewDelegate {
    fn class_name(&self) -> &'static str {
        DELEGATE_CLASS_NAME
    }

    fn superclass_name(&self) -> &'static str {
        DELEGATE_SUPERCLASS_NAME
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

    fn row_height(&self) -> f64 {
        self.row_height
    }

    fn set_row_height(&mut self, row_height: f64) -> VlcResult<()> {
        validate_row_height(row_height)?;
        self.row_height = row_height;
        Ok(())
    }

    fn make_cell_view(&self) -> VlcLibraryVideoTableCellView {
        VlcLibraryVideoTableCellView::new(self.cell_view_identifier.clone())
    }

    fn configure_cell_view(&self, cell_view: &mut VlcLibraryVideoTableCellView) {
        cell_view.identifier = self.cell_view_identifier.clone();
        cell_view.shows_mark_unplayed_actions = self.shows_mark_unplayed_actions;
    }
}

impl fmt::Display for VlcLibraryVideoTableViewDelegate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{DELEGATE_CLASS_NAME} : {DELEGATE_SUPERCLASS_NAME} (cell_id={:?}, shows_mark_unplayed={}, row_height={})",
            self.cell_view_identifier, self.shows_mark_unplayed_actions, self.row_height
        )
    }
}

fn validate_cell_view_identifier(identifier: &str) -> VlcResult<()> {
    if identifier.trim().is_empty() {
        return Err(VlcError::InvalidArg(format!(
            "empty cellViewIdentifier in {DELEGATE_CLASS_NAME}"
        )));
    }
    Ok(())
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

    struct MockVideoSectionedDataSource {
        rows: Vec<(bool, String, Option<VlcLibraryVideoRepresentedItem>)>,
    }

    impl VlcLibraryVideoSectionedTableViewDataSource for MockVideoSectionedDataSource {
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

        fn represented_item_for_header_row(
            &self,
            row: isize,
        ) -> Option<VlcLibraryVideoRepresentedItem> {
            usize::try_from(row)
                .ok()
                .and_then(|idx| self.rows.get(idx))
                .filter(|entry| entry.0)
                .and_then(|entry| entry.2.clone())
        }

        fn represented_item_for_row(&self, row: isize) -> Option<VlcLibraryVideoRepresentedItem> {
            usize::try_from(row)
                .ok()
                .and_then(|idx| self.rows.get(idx))
                .filter(|entry| !entry.0)
                .and_then(|entry| entry.2.clone())
        }
    }

    #[test]
    fn defaults_and_upstream_provenance_match_declaration() {
        let delegate = VlcLibraryVideoTableViewDelegate::new();
        assert_eq!(delegate.class_name(), "VLCLibraryVideoTableViewDelegate");
        assert_eq!(
            delegate.superclass_name(),
            "VLCLibrarySectionedTableViewDelegate"
        );
        assert_eq!(
            UPSTREAM_HEADER_PATH,
            "modules/gui/macosx/library/video-library/VLCLibraryVideoTableViewDelegate.h"
        );
        assert_eq!(
            SUPERCLASS_HEADER_PATH,
            "library/VLCLibrarySectionedTableViewDelegate.h"
        );
        assert_eq!(
            delegate.cell_view_identifier(),
            "VLCVideoLibraryTableViewCellIdentifier"
        );
        assert_eq!(delegate.row_height(), 42.0);
        assert!(!delegate.shows_mark_unplayed_actions());
        assert!(delegate.validate().is_ok());
        assert_eq!(delegate, VlcLibraryVideoTableViewDelegate::default());
    }

    #[test]
    fn config_validation_rejects_invalid_row_height_and_blank_identifier() {
        assert!(matches!(
            VlcLibraryVideoTableViewDelegate::with_row_height(-2.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VlcLibraryVideoTableViewDelegate::with_row_height(f64::NAN),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VlcLibraryVideoTableViewDelegate::with_config("   ", true, 42.0),
            Err(VlcError::InvalidArg(_))
        ));

        let mut delegate = VlcLibraryVideoTableViewDelegate::with_config(
            VIDEO_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER,
            true,
            48.0,
        )
        .expect("valid config");
        assert_eq!(delegate.row_height(), 48.0);
        assert!(delegate.shows_mark_unplayed_actions());

        delegate.set_row_height(42.0).expect("valid row height");
        assert_eq!(delegate.row_height(), VIDEO_LIBRARY_TABLE_VIEW_ROW_HEIGHT);
    }

    #[test]
    fn sectioned_video_data_source_routes_header_and_video_rows() {
        let mut delegate = VlcLibraryVideoTableViewDelegate::new();
        delegate.set_shows_mark_unplayed_actions(true);

        let mut video_item = VlcLibraryVideoRepresentedItem::new(101, "Big Buck Bunny", "09:56");
        video_item.last_played_tick = vlc_tick_from_sec(120);

        let ds = MockVideoSectionedDataSource {
            rows: vec![
                (
                    true,
                    "Movies".to_owned(),
                    Some(VlcLibraryVideoRepresentedItem::new(1, "Movies", "1 video")),
                ),
                (false, "Big Buck Bunny".to_owned(), Some(video_item.clone())),
            ],
        };

        assert_eq!(
            delegate.height_of_row(Some(&ds), 0).expect("header height"),
            SECTION_HEADER_VIEW_HEIGHT
        );
        assert_eq!(
            delegate.height_of_row(Some(&ds), 1).expect("video height"),
            VIDEO_LIBRARY_TABLE_VIEW_ROW_HEIGHT
        );

        assert!(!delegate.should_select_row(Some(&ds), 0).expect("header select"));
        assert!(delegate.should_select_row(Some(&ds), 1).expect("video select"));
        assert!(delegate.is_group_row(Some(&ds), 0).expect("header group"));
        assert!(!delegate.is_group_row(Some(&ds), 1).expect("video group"));

        match delegate.view_for_row(Some(&ds), 0).expect("header view") {
            VlcLibraryVideoRowViewKind::Header(header) => {
                assert_eq!(header.identifier, SECTION_HEADER_VIEW_IDENTIFIER);
                assert_eq!(header.resolved_title, "Movies");
                assert_eq!(header.resolved_detail, "1 video");
            }
            VlcLibraryVideoRowViewKind::Cell(_) => panic!("expected header view at row 0"),
        }

        match delegate.view_for_row(Some(&ds), 1).expect("cell view") {
            VlcLibraryVideoRowViewKind::Cell(cell) => {
                assert_eq!(cell.identifier, VIDEO_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER);
                assert_eq!(cell.row, 1);
                assert!(cell.shows_mark_unplayed_actions);
                let item = cell.represented_item.expect("video item attached");
                assert_eq!(item, video_item);
                assert!(item.has_been_played());
            }
            VlcLibraryVideoRowViewKind::Header(_) => panic!("expected cell view at row 1"),
        }

        assert!(delegate.row_view_for_row(Some(&ds), 0).expect("header rowView").is_some());
        assert!(delegate.row_view_for_row(Some(&ds), 1).expect("video rowView").is_none());
    }

    #[test]
    fn fallback_without_data_source_and_negative_row_rejection() {
        let delegate = VlcLibraryVideoTableViewDelegate::new();
        assert_eq!(
            delegate.height_of_row(None, 0).expect("fallback height"),
            VIDEO_LIBRARY_TABLE_VIEW_ROW_HEIGHT
        );
        assert!(delegate.should_select_row(None, 0).expect("fallback select"));
        assert!(!delegate.is_group_row(None, 0).expect("fallback group"));
        assert!(delegate.row_view_for_row(None, 0).expect("fallback rowView").is_none());

        assert!(matches!(
            delegate.height_of_row(None, -1),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            delegate.view_for_row(None, -1),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
