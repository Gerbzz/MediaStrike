//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibrarySectionedTableViewDataSource.h`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/library/VLCLibrarySectionedTableViewDataSource.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (and compatible LGPL-2.1-or-later / GPL-2.0-or-later MediaStrike provenance)
//!
//! Defines the pure-Rust equivalent of the Objective-C
//! `@protocol VLCLibrarySectionedTableViewDataSource <VLCLibraryTableViewDataSource>`
//! interface for sectioned macOS library table views, along with the associated
//! `VLCLibraryRepresentedItem` model and parent `VLCLibraryTableViewDataSource`
//! contract.

use crate::prelude::*;

/// Cocoa `NSInteger` signed index type (`isize` on 32/64-bit targets).
pub type NsInteger = isize;

/// Sentinel value matching Cocoa `NSNotFound` when a row lookup finds no match.
pub const NS_NOT_FOUND: NsInteger = -1;

/// Parent group category matching `VLCMediaLibraryParentGroupType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown,
    Video,
    Audio,
    Album,
    Artist,
    Genre,
    Playlist,
    Group,
}

/// Pure-Rust representation of `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub library_id: i64,
    pub display_string: String,
    pub parent_type: VlcMediaLibraryParentGroupType,
    pub meta: VlcMeta,
}

impl VlcLibraryRepresentedItem {
    /// Creates a new represented library item with empty metadata.
    pub fn new(
        library_id: i64,
        display_string: impl Into<String>,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            parent_type,
            meta: VlcMeta::new(),
        }
    }

    /// Attaches a metadata key/value pair and returns the updated item.
    pub fn with_meta(mut self, key: impl Into<String>, val: impl Into<String>) -> Self {
        self.meta.set(key, val);
        self
    }
}

/// Base table view data source trait mirroring `@protocol VLCLibraryTableViewDataSource`.
pub trait VlcLibraryTableViewDataSource {
    /// Returns the active parent group type (`currentParentType`).
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType;

    /// Returns the total number of rows exposed by the data source.
    fn row_count(&self) -> usize;

    /// Returns the row index for a given library item ID, or [`NS_NOT_FOUND`] if absent.
    fn row_for_library_item_id(&self, library_item_id: i64) -> NsInteger;

    /// Returns the represented library item at `row`, or an error if out of range / not an item.
    fn library_item_at_row(&self, row: NsInteger) -> VlcResult<VlcLibraryRepresentedItem>;

    /// Optional parent item associated with the table view (`parentItemForTableView:`).
    fn parent_item(&self) -> Option<VlcLibraryRepresentedItem> {
        None
    }

    /// Optional represented item lookup at `row` (`representedItemAtRow:forTableView:`).
    fn represented_item_at_row(&self, row: NsInteger) -> Option<VlcLibraryRepresentedItem> {
        self.library_item_at_row(row).ok()
    }
}

/// Sectioned table view data source trait mirroring
/// `@protocol VLCLibrarySectionedTableViewDataSource <VLCLibraryTableViewDataSource>`.
pub trait VlcLibrarySectionedTableViewDataSource: VlcLibraryTableViewDataSource {
    /// Returns `true` if `row` is a section header row (`- (BOOL)isHeaderRow:(NSInteger)row`).
    fn is_header_row(&self, row: NsInteger) -> bool;

    /// Returns the display title for `row` (`- (NSString *)titleForRow:(NSInteger)row`).
    fn title_for_row(&self, row: NsInteger) -> String;

    /// Optional method returning the represented item for a header row, if any
    /// (`- (nullable VLCLibraryRepresentedItem *)representedItemForHeaderRow:(NSInteger)row`).
    fn represented_item_for_header_row(&self, _row: NsInteger) -> Option<VlcLibraryRepresentedItem> {
        None
    }
}

/// A single row in a sectioned library table view.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SectionedTableRow {
    Header {
        title: String,
        represented_item: Option<VlcLibraryRepresentedItem>,
    },
    Item(VlcLibraryRepresentedItem),
}

/// Reference in-memory sectioned data source model implementing
/// [`VlcLibrarySectionedTableViewDataSource`] and [`VlcLibraryTableViewDataSource`].
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcSectionedTableViewDataSourceModel {
    parent_type: VlcMediaLibraryParentGroupType,
    parent_item: Option<VlcLibraryRepresentedItem>,
    rows: Vec<SectionedTableRow>,
}

impl VlcSectionedTableViewDataSourceModel {
    /// Creates an empty sectioned table view data source for `parent_type`.
    pub fn new(parent_type: VlcMediaLibraryParentGroupType) -> Self {
        Self {
            parent_type,
            parent_item: None,
            rows: Vec::new(),
        }
    }

    /// Sets an optional parent represented item for this table view.
    pub fn set_parent_item(&mut self, parent_item: Option<VlcLibraryRepresentedItem>) {
        self.parent_item = parent_item;
    }

    /// Appends a section header row and all of its child items.
    pub fn push_section(
        &mut self,
        title: impl Into<String>,
        header_item: Option<VlcLibraryRepresentedItem>,
        items: impl IntoIterator<Item = VlcLibraryRepresentedItem>,
    ) {
        self.rows.push(SectionedTableRow::Header {
            title: title.into(),
            represented_item: header_item,
        });
        for item in items {
            self.rows.push(SectionedTableRow::Item(item));
        }
    }

    /// Returns a slice of all flattened rows in the sectioned table.
    pub fn rows(&self) -> &[SectionedTableRow] {
        &self.rows
    }

    fn row_entry(&self, row: NsInteger) -> Option<&SectionedTableRow> {
        let index = usize::try_from(row).ok()?;
        self.rows.get(index)
    }
}

impl VlcLibraryTableViewDataSource for VlcSectionedTableViewDataSourceModel {
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        self.parent_type
    }

    fn row_count(&self) -> usize {
        self.rows.len()
    }

    fn row_for_library_item_id(&self, library_item_id: i64) -> NsInteger {
        for (idx, row) in self.rows.iter().enumerate() {
            if let SectionedTableRow::Item(item) = row {
                if item.library_id == library_item_id {
                    return NsInteger::try_from(idx).unwrap_or(NS_NOT_FOUND);
                }
            }
        }
        NS_NOT_FOUND
    }

    fn library_item_at_row(&self, row: NsInteger) -> VlcResult<VlcLibraryRepresentedItem> {
        match self.row_entry(row) {
            Some(SectionedTableRow::Item(item)) => Ok(item.clone()),
            Some(SectionedTableRow::Header { .. }) => Err(VlcError::InvalidArg(format!(
                "row {row} is a section header, not a library item"
            ))),
            None => Err(VlcError::NotFound(format!("row {row} out of bounds"))),
        }
    }

    fn parent_item(&self) -> Option<VlcLibraryRepresentedItem> {
        self.parent_item.clone()
    }

    fn represented_item_at_row(&self, row: NsInteger) -> Option<VlcLibraryRepresentedItem> {
        match self.row_entry(row)? {
            SectionedTableRow::Item(item) => Some(item.clone()),
            SectionedTableRow::Header {
                represented_item, ..
            } => represented_item.clone(),
        }
    }
}

impl VlcLibrarySectionedTableViewDataSource for VlcSectionedTableViewDataSourceModel {
    fn is_header_row(&self, row: NsInteger) -> bool {
        matches!(self.row_entry(row), Some(SectionedTableRow::Header { .. }))
    }

    fn title_for_row(&self, row: NsInteger) -> String {
        match self.row_entry(row) {
            Some(SectionedTableRow::Header { title, .. }) => title.clone(),
            Some(SectionedTableRow::Item(item)) => item.display_string.clone(),
            None => String::new(),
        }
    }

    fn represented_item_for_header_row(&self, row: NsInteger) -> Option<VlcLibraryRepresentedItem> {
        match self.row_entry(row)? {
            SectionedTableRow::Header {
                represented_item, ..
            } => represented_item.clone(),
            SectionedTableRow::Item(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MinimalSectionedDataSource {
        titles: Vec<(bool, String)>,
    }

    impl VlcLibraryTableViewDataSource for MinimalSectionedDataSource {
        fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
            VlcMediaLibraryParentGroupType::Video
        }

        fn row_count(&self) -> usize {
            self.titles.len()
        }

        fn row_for_library_item_id(&self, _library_item_id: i64) -> NsInteger {
            NS_NOT_FOUND
        }

        fn library_item_at_row(&self, row: NsInteger) -> VlcResult<VlcLibraryRepresentedItem> {
            Err(VlcError::NotFound(format!("no item at row {row}")))
        }
    }

    impl VlcLibrarySectionedTableViewDataSource for MinimalSectionedDataSource {
        fn is_header_row(&self, row: NsInteger) -> bool {
            usize::try_from(row)
                .ok()
                .and_then(|idx| self.titles.get(idx))
                .is_some_and(|(is_header, _)| *is_header)
        }

        fn title_for_row(&self, row: NsInteger) -> String {
            usize::try_from(row)
                .ok()
                .and_then(|idx| self.titles.get(idx))
                .map(|(_, title)| title.clone())
                .unwrap_or_default()
        }
    }

    #[test]
    fn header_rows_and_titles_resolve_accurately() {
        let mut model = VlcSectionedTableViewDataSourceModel::new(VlcMediaLibraryParentGroupType::Album);
        let album_header =
            VlcLibraryRepresentedItem::new(100, "Discovery", VlcMediaLibraryParentGroupType::Album)
                .with_meta("artist", "Daft Punk");
        let track_1 =
            VlcLibraryRepresentedItem::new(101, "One More Time", VlcMediaLibraryParentGroupType::Audio);
        let track_2 =
            VlcLibraryRepresentedItem::new(102, "Aerodynamic", VlcMediaLibraryParentGroupType::Audio);

        model.push_section("Discovery (2001)", Some(album_header.clone()), [track_1, track_2]);

        assert_eq!(model.row_count(), 3);
        assert!(model.is_header_row(0));
        assert!(!model.is_header_row(1));
        assert!(!model.is_header_row(2));
        assert!(!model.is_header_row(-1));
        assert!(!model.is_header_row(99));

        assert_eq!(model.title_for_row(0), "Discovery (2001)");
        assert_eq!(model.title_for_row(1), "One More Time");
        assert_eq!(model.title_for_row(2), "Aerodynamic");
        assert_eq!(model.title_for_row(-5), "");

        assert_eq!(model.represented_item_for_header_row(0), Some(album_header));
        assert_eq!(model.represented_item_for_header_row(1), None);
    }

    #[test]
    fn base_table_datasource_contract_handles_item_and_error_rows() {
        let mut model = VlcSectionedTableViewDataSourceModel::new(VlcMediaLibraryParentGroupType::Playlist);
        let parent =
            VlcLibraryRepresentedItem::new(1, "Favorites", VlcMediaLibraryParentGroupType::Playlist);
        model.set_parent_item(Some(parent.clone()));

        let item =
            VlcLibraryRepresentedItem::new(42, "Clip.mkv", VlcMediaLibraryParentGroupType::Video);
        model.push_section("Recent", None, [item.clone()]);

        assert_eq!(model.current_parent_type(), VlcMediaLibraryParentGroupType::Playlist);
        assert_eq!(model.parent_item(), Some(parent));
        assert_eq!(model.row_for_library_item_id(42), 1);
        assert_eq!(model.row_for_library_item_id(999), NS_NOT_FOUND);
        assert_eq!(model.library_item_at_row(1), Ok(item));
        assert!(matches!(
            model.library_item_at_row(0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            model.library_item_at_row(-1),
            Err(VlcError::NotFound(_))
        ));
        assert_eq!(model.represented_item_for_header_row(0), None);
    }

    #[test]
    fn optional_header_represented_item_defaults_to_none() {
        let ds = MinimalSectionedDataSource {
            titles: vec![(true, "Movies".to_string()), (false, "Trailer.mp4".to_string())],
        };

        assert!(ds.is_header_row(0));
        assert!(!ds.is_header_row(1));
        assert_eq!(ds.title_for_row(0), "Movies");
        assert_eq!(ds.title_for_row(1), "Trailer.mp4");
        assert_eq!(ds.represented_item_for_header_row(0), None);
        assert_eq!(ds.parent_item(), None);
    }
}
