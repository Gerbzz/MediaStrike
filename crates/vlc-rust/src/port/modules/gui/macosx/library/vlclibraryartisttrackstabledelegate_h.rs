//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCLibraryArtistTracksTableDelegate.h`
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Upstream author: Claudio Cambra <developer@claudiocambra.com>
//! License: GPL-2.0-or-later (compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance).

use std::ops::{Deref, DerefMut};

use crate::prelude::*;

/// Default cell view reuse identifier initialized by `VLCLibraryTableViewDelegate`.
pub const DEFAULT_TABLE_CELL_VIEW_IDENTIFIER: &str = "VLCLibraryTableViewCellIdentifier";

/// Default song cell view identifier used by `VLCLibraryArtistTracksTableDelegate`.
pub const VLC_LIBRARY_SONG_TABLE_CELL_VIEW_IDENTIFIER: &str = "VLCLibrarySongTableCellView";

/// Default header view identifier from `VLCLibraryHeaderView`.
pub const VLC_LIBRARY_HEADER_VIEW_IDENTIFIER: &str = "VLCLibraryHeaderView";

/// Default row height from `VLCUIUnits.mediumTableViewRowHeight` (`50.0` pt).
pub const DEFAULT_MEDIUM_TABLE_VIEW_ROW_HEIGHT: f64 = 50.0;

/// Header row height from `VLCLibraryHeaderViewHeight` (`66.0` pt).
pub const VLC_LIBRARY_HEADER_VIEW_HEIGHT: f64 = 66.0;

/// Lightweight pure-Rust representation of a `VLCLibraryRepresentedItem`
/// attached to a table row or section header.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryRepresentedItemRef {
    pub library_id: i64,
    pub title: String,
    pub detail: Option<String>,
    pub meta: VlcMeta,
}

impl VlcLibraryRepresentedItemRef {
    /// Creates a new represented item reference.
    pub fn new(library_id: i64, title: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            detail: None,
            meta: VlcMeta::new(),
        }
    }

    /// Attaches optional secondary detail text (e.g. album subtitle or year).
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

/// Kind of cell view produced by a library table delegate.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum VlcLibraryTableCellViewKind {
    #[default]
    DefaultTableCell,
    SongTableCell,
    HeaderView,
}

/// Pure-Rust representation of `NSView<VLCLibraryTableCellViewProtocol>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryTableCellViewDescriptor {
    pub identifier: String,
    pub kind: VlcLibraryTableCellViewKind,
    pub shows_mark_unplayed_button: bool,
    pub represented_item: Option<VlcLibraryRepresentedItemRef>,
}

impl Default for VlcLibraryTableCellViewDescriptor {
    fn default() -> Self {
        Self {
            identifier: DEFAULT_TABLE_CELL_VIEW_IDENTIFIER.to_string(),
            kind: VlcLibraryTableCellViewKind::DefaultTableCell,
            shows_mark_unplayed_button: false,
            represented_item: None,
        }
    }
}

impl VlcLibraryTableCellViewDescriptor {
    /// Creates a cell view descriptor of the given kind and identifier.
    pub fn new(kind: VlcLibraryTableCellViewKind, identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            kind,
            shows_mark_unplayed_button: false,
            represented_item: None,
        }
    }
}

/// Kind of row view returned by `NSTableViewDelegate::tableView:rowViewForRow:`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum VlcLibraryTableRowViewKind {
    #[default]
    TrackRow,
    SectionHeaderRow,
}

/// Pure-Rust descriptor for the `NSTableRowView` returned for a table row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryTableRowViewDescriptor {
    pub kind: VlcLibraryTableRowViewKind,
    pub shows_header_background: bool,
    pub header_title: Option<String>,
    pub header_detail: Option<String>,
    pub represented_item: Option<VlcLibraryRepresentedItemRef>,
}

impl VlcLibraryTableRowViewDescriptor {
    /// Creates a track row view descriptor (`VLCLibraryTrackRowView`).
    pub fn track_row() -> Self {
        Self {
            kind: VlcLibraryTableRowViewKind::TrackRow,
            shows_header_background: false,
            header_title: None,
            header_detail: None,
            represented_item: None,
        }
    }

    /// Creates a section header row view descriptor embedding a `VLCLibraryHeaderView`.
    pub fn section_header_row(
        represented_item: Option<VlcLibraryRepresentedItemRef>,
        fallback_title: Option<String>,
        fallback_detail: Option<String>,
        shows_header_background: bool,
    ) -> Self {
        Self {
            kind: VlcLibraryTableRowViewKind::SectionHeaderRow,
            shows_header_background,
            header_title: fallback_title,
            header_detail: fallback_detail,
            represented_item,
        }
    }
}

/// Pure-Rust trait mirroring `@protocol VLCLibrarySectionedTableViewDataSource`.
pub trait VlcLibrarySectionedTableDataSource {
    /// Returns `true` if `row` is a section header row rather than a track row.
    fn is_header_row(&self, row: isize) -> bool;

    /// Returns the fallback title for `row`.
    fn title_for_row(&self, row: isize) -> Option<String>;

    /// Returns the optional represented item for a header `row`.
    fn represented_item_for_header_row(&self, row: isize) -> Option<VlcLibraryRepresentedItemRef> {
        let _ = row;
        None
    }

    /// Returns the optional represented item for a non-header content `row`.
    fn represented_item_for_row(&self, row: isize) -> Option<VlcLibraryRepresentedItemRef> {
        let _ = row;
        None
    }
}

/// Pure-Rust interface contract corresponding to `VLCLibraryTableViewDelegate`.
pub trait VlcLibraryTableViewDelegateContract {
    /// Identifier applied when instantiating or reusing cell views.
    fn cell_view_identifier(&self) -> &str;

    /// Whether cell views and swipe actions expose mark-as-unplayed controls.
    fn shows_mark_unplayed_actions(&self) -> bool;

    /// Instantiates a fresh cell view descriptor (`-makeCellView`).
    fn make_cell_view(&self) -> VlcLibraryTableCellViewDescriptor;

    /// Applies delegate configuration to an instantiated cell view (`-configureCellView:`).
    fn configure_cell_view(&self, cell_view: &mut VlcLibraryTableCellViewDescriptor);
}

/// Pure-Rust representation of the superclass
/// `@interface VLCLibrarySectionedTableViewDelegate : VLCLibraryTableViewDelegate`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibrarySectionedTableViewDelegate {
    /// Reuse identifier (`@property (readwrite, assign) NSString *cellViewIdentifier`).
    pub cell_view_identifier: String,
    /// Unplayed badge/action flag (`@property (readwrite) BOOL showsMarkUnplayedActions`).
    pub shows_mark_unplayed_actions: bool,
    /// Content row height (`@property (readwrite) CGFloat rowHeight`).
    pub row_height: f64,
}

impl Default for VlcLibrarySectionedTableViewDelegate {
    fn default() -> Self {
        Self {
            cell_view_identifier: DEFAULT_TABLE_CELL_VIEW_IDENTIFIER.to_string(),
            shows_mark_unplayed_actions: false,
            row_height: DEFAULT_MEDIUM_TABLE_VIEW_ROW_HEIGHT,
        }
    }
}

impl VlcLibrarySectionedTableViewDelegate {
    /// Creates a new sectioned table view delegate with upstream defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// Validates and updates `row_height`, rejecting non-finite or non-positive values.
    pub fn try_set_row_height(&mut self, row_height: f64) -> VlcResult<()> {
        if !row_height.is_finite() || row_height <= 0.0 {
            return Err(VlcError::InvalidArg(
                "rowHeight must be a positive finite number".to_string(),
            ));
        }
        self.row_height = row_height;
        Ok(())
    }

    /// Computes the height of `row` using the sectioned data source.
    pub fn height_of_row<D: VlcLibrarySectionedTableDataSource>(
        &self,
        data_source: &D,
        row: isize,
    ) -> f64 {
        if data_source.is_header_row(row) {
            VLC_LIBRARY_HEADER_VIEW_HEIGHT
        } else {
            self.row_height
        }
    }

    /// Returns whether `row` can be selected (`NO` for section headers, `YES` otherwise).
    pub fn should_select_row<D: VlcLibrarySectionedTableDataSource>(
        &self,
        data_source: &D,
        row: isize,
    ) -> bool {
        !data_source.is_header_row(row)
    }

    /// Returns whether `row` is a group/header row.
    pub fn is_group_row<D: VlcLibrarySectionedTableDataSource>(
        &self,
        data_source: &D,
        row: isize,
    ) -> bool {
        data_source.is_header_row(row)
    }
}

impl VlcLibraryTableViewDelegateContract for VlcLibrarySectionedTableViewDelegate {
    fn cell_view_identifier(&self) -> &str {
        &self.cell_view_identifier
    }

    fn shows_mark_unplayed_actions(&self) -> bool {
        self.shows_mark_unplayed_actions
    }

    fn make_cell_view(&self) -> VlcLibraryTableCellViewDescriptor {
        VlcLibraryTableCellViewDescriptor::new(
            VlcLibraryTableCellViewKind::DefaultTableCell,
            &self.cell_view_identifier,
        )
    }

    fn configure_cell_view(&self, cell_view: &mut VlcLibraryTableCellViewDescriptor) {
        if cell_view.kind == VlcLibraryTableCellViewKind::DefaultTableCell {
            cell_view.shows_mark_unplayed_button = self.shows_mark_unplayed_actions;
        }
    }
}

/// Pure-Rust port of
/// `@interface VLCLibraryArtistTracksTableDelegate : VLCLibrarySectionedTableViewDelegate`
/// declared in `modules/gui/macosx/library/VLCLibraryArtistTracksTableDelegate.h`.
///
/// Inherits `rowHeight`, `cellViewIdentifier`, `showsMarkUnplayedActions`, and
/// sectioned table view delegate behavior from [`VlcLibrarySectionedTableViewDelegate`],
/// specializing artist track lists with song cell views and borderless header rows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcLibraryArtistTracksTableDelegate {
    base: VlcLibrarySectionedTableViewDelegate,
}

impl VlcLibraryArtistTracksTableDelegate {
    /// Creates a new `VlcLibraryArtistTracksTableDelegate` with default settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a delegate wrapping an existing [`VlcLibrarySectionedTableViewDelegate`].
    pub fn from_base(base: VlcLibrarySectionedTableViewDelegate) -> Self {
        Self { base }
    }

    /// Builder method setting the content row height (`rowHeight`).
    pub fn with_row_height(mut self, row_height: f64) -> VlcResult<Self> {
        self.base.try_set_row_height(row_height)?;
        Ok(self)
    }

    /// Builder method setting `cellViewIdentifier`.
    pub fn with_cell_view_identifier(mut self, identifier: impl Into<String>) -> Self {
        self.base.cell_view_identifier = identifier.into();
        self
    }

    /// Builder method setting `showsMarkUnplayedActions`.
    pub fn with_shows_mark_unplayed_actions(mut self, shows: bool) -> Self {
        self.base.shows_mark_unplayed_actions = shows;
        self
    }

    /// Returns a shared reference to the inherited `VLCLibrarySectionedTableViewDelegate` state.
    pub fn base(&self) -> &VlcLibrarySectionedTableViewDelegate {
        &self.base
    }

    /// Returns a mutable reference to the inherited `VLCLibrarySectionedTableViewDelegate` state.
    pub fn base_mut(&mut self) -> &mut VlcLibrarySectionedTableViewDelegate {
        &mut self.base
    }

    /// Consumes `self` and returns the inner `VLCLibrarySectionedTableViewDelegate`.
    pub fn into_base(self) -> VlcLibrarySectionedTableViewDelegate {
        self.base
    }

    /// Returns the inherited `rowHeight` property.
    pub fn row_height(&self) -> f64 {
        self.base.row_height
    }

    /// Updates the inherited `rowHeight` property.
    pub fn set_row_height(&mut self, row_height: f64) -> VlcResult<()> {
        self.base.try_set_row_height(row_height)
    }

    /// Returns the inherited `cellViewIdentifier` property.
    pub fn cell_view_identifier(&self) -> &str {
        &self.base.cell_view_identifier
    }

    /// Sets the inherited `cellViewIdentifier` property.
    pub fn set_cell_view_identifier(&mut self, identifier: impl Into<String>) {
        self.base.cell_view_identifier = identifier.into();
    }

    /// Returns the inherited `showsMarkUnplayedActions` property.
    pub fn shows_mark_unplayed_actions(&self) -> bool {
        self.base.shows_mark_unplayed_actions
    }

    /// Sets the inherited `showsMarkUnplayedActions` property.
    pub fn set_shows_mark_unplayed_actions(&mut self, shows: bool) {
        self.base.shows_mark_unplayed_actions = shows;
    }

    /// Mirrors `- (NSTableRowView *)tableView:(NSTableView *)tableView rowViewForRow:(NSInteger)row`.
    ///
    /// Returns a `TrackRow` (`VLCLibraryTrackRowView`) for track rows and a
    /// `SectionHeaderRow` containing a backgroundless `VLCLibraryHeaderView` for header rows.
    pub fn row_view_for_row<D: VlcLibrarySectionedTableDataSource>(
        &self,
        data_source: &D,
        row: isize,
    ) -> VlcLibraryTableRowViewDescriptor {
        if !data_source.is_header_row(row) {
            return VlcLibraryTableRowViewDescriptor::track_row();
        }

        VlcLibraryTableRowViewDescriptor::section_header_row(
            data_source.represented_item_for_header_row(row),
            data_source.title_for_row(row),
            None,
            false,
        )
    }

    /// Mirrors `- (NSView *)tableView:(NSTableView *)tableView viewForTableColumn:(NSTableColumn *)column row:(NSInteger)row`.
    ///
    /// Returns `None` for header rows because the header view is hosted directly inside
    /// `row_view_for_row`; otherwise constructs and configures a song cell view populated
    /// with the row's represented item.
    pub fn view_for_table_column_and_row<D: VlcLibrarySectionedTableDataSource>(
        &self,
        data_source: &D,
        row: isize,
    ) -> Option<VlcLibraryTableCellViewDescriptor> {
        if data_source.is_header_row(row) {
            return None;
        }

        let mut cell = self.make_cell_view();
        cell.identifier = self.base.cell_view_identifier.clone();
        self.configure_cell_view(&mut cell);
        cell.represented_item = data_source.represented_item_for_row(row);
        Some(cell)
    }

    /// Delegates row height resolution to [`VlcLibrarySectionedTableViewDelegate::height_of_row`].
    pub fn height_of_row<D: VlcLibrarySectionedTableDataSource>(
        &self,
        data_source: &D,
        row: isize,
    ) -> f64 {
        self.base.height_of_row(data_source, row)
    }

    /// Delegates row selection eligibility to [`VlcLibrarySectionedTableViewDelegate::should_select_row`].
    pub fn should_select_row<D: VlcLibrarySectionedTableDataSource>(
        &self,
        data_source: &D,
        row: isize,
    ) -> bool {
        self.base.should_select_row(data_source, row)
    }

    /// Delegates group-row classification to [`VlcLibrarySectionedTableViewDelegate::is_group_row`].
    pub fn is_group_row<D: VlcLibrarySectionedTableDataSource>(
        &self,
        data_source: &D,
        row: isize,
    ) -> bool {
        self.base.is_group_row(data_source, row)
    }
}

impl VlcLibraryTableViewDelegateContract for VlcLibraryArtistTracksTableDelegate {
    fn cell_view_identifier(&self) -> &str {
        self.base.cell_view_identifier()
    }

    fn shows_mark_unplayed_actions(&self) -> bool {
        self.base.shows_mark_unplayed_actions()
    }

    fn make_cell_view(&self) -> VlcLibraryTableCellViewDescriptor {
        VlcLibraryTableCellViewDescriptor::new(
            VlcLibraryTableCellViewKind::SongTableCell,
            VLC_LIBRARY_SONG_TABLE_CELL_VIEW_IDENTIFIER,
        )
    }

    fn configure_cell_view(&self, cell_view: &mut VlcLibraryTableCellViewDescriptor) {
        self.base.configure_cell_view(cell_view);
    }
}

impl Deref for VlcLibraryArtistTracksTableDelegate {
    type Target = VlcLibrarySectionedTableViewDelegate;

    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl DerefMut for VlcLibraryArtistTracksTableDelegate {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

impl From<VlcLibrarySectionedTableViewDelegate> for VlcLibraryArtistTracksTableDelegate {
    fn from(base: VlcLibrarySectionedTableViewDelegate) -> Self {
        Self::from_base(base)
    }
}

impl AsRef<VlcLibrarySectionedTableViewDelegate> for VlcLibraryArtistTracksTableDelegate {
    fn as_ref(&self) -> &VlcLibrarySectionedTableViewDelegate {
        &self.base
    }
}

impl AsMut<VlcLibrarySectionedTableViewDelegate> for VlcLibraryArtistTracksTableDelegate {
    fn as_mut(&mut self) -> &mut VlcLibrarySectionedTableViewDelegate {
        &mut self.base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockArtistTracksDataSource {
        rows: Vec<MockRow>,
    }

    enum MockRow {
        Header {
            title: String,
            item: Option<VlcLibraryRepresentedItemRef>,
        },
        Track {
            item: VlcLibraryRepresentedItemRef,
        },
    }

    impl VlcLibrarySectionedTableDataSource for MockArtistTracksDataSource {
        fn is_header_row(&self, row: isize) -> bool {
            usize::try_from(row)
                .ok()
                .and_then(|idx| self.rows.get(idx))
                .is_some_and(|entry| matches!(entry, MockRow::Header { .. }))
        }

        fn title_for_row(&self, row: isize) -> Option<String> {
            usize::try_from(row)
                .ok()
                .and_then(|idx| self.rows.get(idx))
                .map(|entry| match entry {
                    MockRow::Header { title, .. } => title.clone(),
                    MockRow::Track { item } => item.title.clone(),
                })
        }

        fn represented_item_for_header_row(
            &self,
            row: isize,
        ) -> Option<VlcLibraryRepresentedItemRef> {
            usize::try_from(row)
                .ok()
                .and_then(|idx| self.rows.get(idx))
                .and_then(|entry| match entry {
                    MockRow::Header { item, .. } => item.clone(),
                    MockRow::Track { .. } => None,
                })
        }

        fn represented_item_for_row(&self, row: isize) -> Option<VlcLibraryRepresentedItemRef> {
            usize::try_from(row)
                .ok()
                .and_then(|idx| self.rows.get(idx))
                .and_then(|entry| match entry {
                    MockRow::Track { item } => Some(item.clone()),
                    MockRow::Header { .. } => None,
                })
        }
    }

    #[test]
    fn defaults_and_inherited_properties_match_superclass() {
        let mut delegate = VlcLibraryArtistTracksTableDelegate::new();
        assert_eq!(
            delegate.cell_view_identifier(),
            DEFAULT_TABLE_CELL_VIEW_IDENTIFIER
        );
        assert!(!delegate.shows_mark_unplayed_actions());
        assert_eq!(delegate.row_height(), DEFAULT_MEDIUM_TABLE_VIEW_ROW_HEIGHT);

        delegate.set_row_height(64.0).expect("positive row height");
        delegate.set_cell_view_identifier("CustomArtistTrackCell");
        delegate.set_shows_mark_unplayed_actions(true);

        assert_eq!(delegate.row_height(), 64.0);
        assert_eq!(delegate.cell_view_identifier(), "CustomArtistTrackCell");
        assert!(delegate.shows_mark_unplayed_actions());
    }

    #[test]
    fn invalid_row_height_is_rejected() {
        let mut delegate = VlcLibraryArtistTracksTableDelegate::new();
        assert!(matches!(
            delegate.set_row_height(0.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            delegate.set_row_height(-12.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            delegate.set_row_height(f64::NAN),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(delegate.row_height(), DEFAULT_MEDIUM_TABLE_VIEW_ROW_HEIGHT);
    }

    #[test]
    fn header_and_track_rows_resolve_views_and_selection_rules() {
        let album_item = VlcLibraryRepresentedItemRef::new(10, "Album One").with_detail("2026");
        let track_item = VlcLibraryRepresentedItemRef::new(101, "Opening Track");
        let data_source = MockArtistTracksDataSource {
            rows: vec![
                MockRow::Header {
                    title: "Album One".to_string(),
                    item: Some(album_item.clone()),
                },
                MockRow::Track {
                    item: track_item.clone(),
                },
            ],
        };

        let delegate = VlcLibraryArtistTracksTableDelegate::new()
            .with_row_height(52.0)
            .expect("valid height");

        // Header row behavior
        assert!(delegate.is_group_row(&data_source, 0));
        assert!(!delegate.should_select_row(&data_source, 0));
        assert_eq!(
            delegate.height_of_row(&data_source, 0),
            VLC_LIBRARY_HEADER_VIEW_HEIGHT
        );
        let header_row_view = delegate.row_view_for_row(&data_source, 0);
        assert_eq!(
            header_row_view,
            VlcLibraryTableRowViewDescriptor::section_header_row(
                Some(album_item),
                Some("Album One".to_string()),
                None,
                false,
            )
        );
        assert!(delegate.view_for_table_column_and_row(&data_source, 0).is_none());

        // Track row behavior
        assert!(!delegate.is_group_row(&data_source, 1));
        assert!(delegate.should_select_row(&data_source, 1));
        assert_eq!(delegate.height_of_row(&data_source, 1), 52.0);
        assert_eq!(
            delegate.row_view_for_row(&data_source, 1),
            VlcLibraryTableRowViewDescriptor::track_row()
        );
        let track_cell = delegate
            .view_for_table_column_and_row(&data_source, 1)
            .expect("track row produces a cell view");
        assert_eq!(track_cell.kind, VlcLibraryTableCellViewKind::SongTableCell);
        assert_eq!(track_cell.identifier, DEFAULT_TABLE_CELL_VIEW_IDENTIFIER);
        assert_eq!(track_cell.represented_item, Some(track_item));
    }

    #[test]
    fn make_cell_view_produces_song_table_cell() {
        let delegate = VlcLibraryArtistTracksTableDelegate::new();
        let mut cell = delegate.make_cell_view();
        assert_eq!(cell.kind, VlcLibraryTableCellViewKind::SongTableCell);
        assert_eq!(cell.identifier, VLC_LIBRARY_SONG_TABLE_CELL_VIEW_IDENTIFIER);
        delegate.configure_cell_view(&mut cell);
        assert!(!cell.shows_mark_unplayed_button);
    }
}
