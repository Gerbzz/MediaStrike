//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryMasterDetailViewTableViewDataSource.h`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryMasterDetailViewTableViewDataSource.h`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later);
//!   compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later licensing.
//!
//! Faithfully mirrors the `VLCLibraryMasterDetailViewTableViewDataSource` Objective-C
//! protocol (`@protocol VLCLibraryMasterDetailViewTableViewDataSource <VLCLibraryTableViewDataSource>`),
//! including its required `masterTableView` / `detailTableView` weak properties, optional
//! nullable weak `headerDelegate` (`VLCLibraryGroupHeaderDelegate`), and optional
//! `updateHeaderInTableView:forMasterSelection:` method in safe pure Rust.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use crate::prelude::*;

/// Parent group category for a library view (`VLCMediaLibraryParentGroupType` from
/// `VLCLibraryDataTypes.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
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

/// Identifies whether a table view acts as the master or detail pane.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcTableViewRole {
    Master,
    Detail,
}

/// Protocol surface for media library items (`VLCMediaLibraryItemProtocol`).
pub trait VlcMediaLibraryItemProtocol {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
    fn primary_detail_string(&self) -> &str;
    fn secondary_detail_string(&self) -> &str;
    fn duration(&self) -> VlcTick;
    fn media_items(&self) -> &[VlcMediaLibraryItem];
    fn item_kind(&self) -> &str;
}

/// Concrete pure-Rust media library item implementing [`VlcMediaLibraryItemProtocol`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryItem {
    pub library_id: i64,
    pub item_kind: String,
    pub display_string: String,
    pub primary_detail_string: String,
    pub secondary_detail_string: String,
    pub duration: VlcTick,
    pub media_items: Vec<VlcMediaLibraryItem>,
}

impl VlcMediaLibraryItem {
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
            secondary_detail_string: String::new(),
            duration: VLC_TICK_INVALID,
            media_items: Vec::new(),
        }
    }

    pub fn with_secondary_detail(mut self, detail: impl Into<String>) -> Self {
        self.secondary_detail_string = detail.into();
        self
    }

    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }

    pub fn with_media_items(mut self, items: Vec<VlcMediaLibraryItem>) -> Self {
        self.media_items = items;
        self
    }
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }

    fn primary_detail_string(&self) -> &str {
        &self.primary_detail_string
    }

    fn secondary_detail_string(&self) -> &str {
        &self.secondary_detail_string
    }

    fn duration(&self) -> VlcTick {
        self.duration
    }

    fn media_items(&self) -> &[VlcMediaLibraryItem] {
        &self.media_items
    }

    fn item_kind(&self) -> &str {
        &self.item_kind
    }
}

/// Pair of a media library item and its parent grouping context (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcMediaLibraryItem,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

impl VlcLibraryRepresentedItem {
    pub fn new(item: VlcMediaLibraryItem, parent_type: VlcMediaLibraryParentGroupType) -> Self {
        Self { item, parent_type }
    }
}

/// Pure-Rust representation of an `NSTableView` participating in a master-detail layout.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcTableViewState {
    pub role: VlcTableViewRole,
    pub selected_row: Option<usize>,
    pub reload_count: u64,
    pub header_title: String,
    pub header_detail: String,
}

impl VlcTableViewState {
    pub fn new(role: VlcTableViewRole) -> Self {
        Self {
            role,
            selected_row: None,
            reload_count: 0,
            header_title: String::new(),
            header_detail: String::new(),
        }
    }

    /// Selects a row index (`None` clears the selection).
    pub fn select_row(&mut self, row: Option<usize>) {
        self.selected_row = row;
    }

    /// Increments the reload counter (`-[NSTableView reloadData]`).
    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }
}

/// Base library data source lifecycle protocol (`VLCLibraryDataSource`).
pub trait VlcLibraryDataSource {
    fn connect(&mut self) {}
    fn disconnect(&mut self) {}
}

/// Table view data source protocol (`VLCLibraryTableViewDataSource`).
pub trait VlcLibraryTableViewDataSource: VlcLibraryDataSource {
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType;

    fn row_for_library_item(&self, library_item: &dyn VlcMediaLibraryItemProtocol) -> Option<usize>;

    fn library_item_at_row(
        &self,
        row: usize,
        table_view: Option<&VlcTableViewState>,
    ) -> Option<&VlcMediaLibraryItem>;

    fn number_of_rows_in_table_view(&self, table_view: &VlcTableViewState) -> usize;

    fn parent_item_for_table_view(
        &self,
        _table_view: &VlcTableViewState,
    ) -> Option<&VlcMediaLibraryItem> {
        None
    }

    fn represented_item_at_row(
        &self,
        row: usize,
        table_view: &VlcTableViewState,
    ) -> Option<VlcLibraryRepresentedItem> {
        let item = self.library_item_at_row(row, Some(table_view))?;
        Some(VlcLibraryRepresentedItem::new(
            item.clone(),
            self.current_parent_type(),
        ))
    }
}

/// Group header delegate protocol (`VLCLibraryGroupHeaderDelegate`).
pub trait VlcLibraryGroupHeaderDelegate {
    fn update_header_for_table_view(
        &mut self,
        table_view: &mut VlcTableViewState,
        represented_item: Option<&VlcLibraryRepresentedItem>,
        fallback_title: &str,
        fallback_detail: &str,
    );
}

/// Master-detail table view data source protocol
/// (`VLCLibraryMasterDetailViewTableViewDataSource`).
///
/// Mirrors the upstream Cocoa protocol:
/// - `@property (readwrite, weak) NSTableView *masterTableView;`
/// - `@property (readwrite, weak) NSTableView *detailTableView;`
/// - `@optional @property (readwrite, weak, nullable) id<VLCLibraryGroupHeaderDelegate> headerDelegate;`
/// - `@optional - (void)updateHeaderInTableView:(NSTableView *)detailTableView forMasterSelection:(NSTableView *)masterTableView;`
pub trait VlcLibraryMasterDetailViewTableViewDataSource: VlcLibraryTableViewDataSource {
    fn master_table_view(&self) -> Option<Rc<RefCell<VlcTableViewState>>>;
    fn set_master_table_view(&mut self, table_view: Option<&Rc<RefCell<VlcTableViewState>>>);

    fn detail_table_view(&self) -> Option<Rc<RefCell<VlcTableViewState>>>;
    fn set_detail_table_view(&mut self, table_view: Option<&Rc<RefCell<VlcTableViewState>>>);

    fn header_delegate(&self) -> Option<Rc<RefCell<dyn VlcLibraryGroupHeaderDelegate>>> {
        None
    }

    fn set_header_delegate(
        &mut self,
        _header_delegate: Option<&Rc<RefCell<dyn VlcLibraryGroupHeaderDelegate>>>,
    ) {
    }

    fn update_header_in_table_view(
        &mut self,
        _detail_table_view: &mut VlcTableViewState,
        _master_table_view: &VlcTableViewState,
    ) {
    }
}

/// Default [`VlcLibraryGroupHeaderDelegate`] implementation that writes the resolved
/// title and detail text into `VlcTableViewState` and records the most recent update.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcLibraryGroupHeaderState {
    pub last_title: String,
    pub last_detail: String,
    pub last_represented_id: Option<i64>,
    pub update_count: u64,
}

impl VlcLibraryGroupHeaderState {
    pub fn new() -> Self {
        Self::default()
    }
}

impl VlcLibraryGroupHeaderDelegate for VlcLibraryGroupHeaderState {
    fn update_header_for_table_view(
        &mut self,
        table_view: &mut VlcTableViewState,
        represented_item: Option<&VlcLibraryRepresentedItem>,
        fallback_title: &str,
        fallback_detail: &str,
    ) {
        let (title, detail, item_id) = match represented_item {
            Some(rep) => {
                let title = if rep.item.display_string.is_empty() {
                    fallback_title.to_string()
                } else {
                    rep.item.display_string.clone()
                };
                let detail = if rep.item.primary_detail_string.is_empty() {
                    fallback_detail.to_string()
                } else {
                    rep.item.primary_detail_string.clone()
                };
                (title, detail, Some(rep.item.library_id))
            }
            None => (fallback_title.to_string(), fallback_detail.to_string(), None),
        };

        table_view.header_title = title.clone();
        table_view.header_detail = detail.clone();
        self.last_title = title;
        self.last_detail = detail;
        self.last_represented_id = item_id;
        self.update_count = self.update_count.saturating_add(1);
    }
}

/// Reference pure-Rust master-detail table view data source preserving Cocoa weak
/// references to `masterTableView`, `detailTableView`, and `headerDelegate`.
pub struct VlcMasterDetailViewTableViewDataSource {
    pub connected: bool,
    pub parent_type: VlcMediaLibraryParentGroupType,
    pub master_items: Vec<VlcMediaLibraryItem>,
    pub fallback_title: String,
    pub fallback_detail: String,
    master_table_view: Weak<RefCell<VlcTableViewState>>,
    detail_table_view: Weak<RefCell<VlcTableViewState>>,
    header_delegate: Option<Weak<RefCell<dyn VlcLibraryGroupHeaderDelegate>>>,
}

impl VlcMasterDetailViewTableViewDataSource {
    pub fn new(parent_type: VlcMediaLibraryParentGroupType) -> Self {
        Self {
            connected: false,
            parent_type,
            master_items: Vec::new(),
            fallback_title: String::new(),
            fallback_detail: String::new(),
            master_table_view: Weak::new(),
            detail_table_view: Weak::new(),
            header_delegate: None,
        }
    }

    pub fn with_fallback_header(
        mut self,
        title: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        self.fallback_title = title.into();
        self.fallback_detail = detail.into();
        self
    }

    pub fn set_master_items(&mut self, items: Vec<VlcMediaLibraryItem>) {
        self.master_items = items;
    }

    /// Resolves the weak `master_table_view` and `detail_table_view` handles and runs
    /// [`VlcLibraryMasterDetailViewTableViewDataSource::update_header_in_table_view`].
    pub fn refresh_header_from_bound_views(&mut self) -> VlcResult<()> {
        let master_rc = self
            .master_table_view()
            .ok_or(VlcError::NoObj)?;
        let detail_rc = self
            .detail_table_view()
            .ok_or(VlcError::NoObj)?;

        if Rc::ptr_eq(&master_rc, &detail_rc) {
            return Err(VlcError::InvalidArg(
                "master_table_view and detail_table_view cannot alias the same table view"
                    .to_string(),
            ));
        }

        let master_ref = master_rc.borrow();
        let mut detail_ref = detail_rc.borrow_mut();
        self.update_header_in_table_view(&mut detail_ref, &master_ref);
        Ok(())
    }

    fn selected_master_item(&self, master_table_view: &VlcTableViewState) -> Option<&VlcMediaLibraryItem> {
        let selected_row = master_table_view.selected_row?;
        self.master_items.get(selected_row)
    }
}

impl VlcLibraryDataSource for VlcMasterDetailViewTableViewDataSource {
    fn connect(&mut self) {
        self.connected = true;
    }

    fn disconnect(&mut self) {
        self.connected = false;
    }
}

impl VlcLibraryTableViewDataSource for VlcMasterDetailViewTableViewDataSource {
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        self.parent_type
    }

    fn row_for_library_item(&self, library_item: &dyn VlcMediaLibraryItemProtocol) -> Option<usize> {
        let target_id = library_item.library_id();
        self.master_items
            .iter()
            .position(|item| item.library_id == target_id)
    }

    fn library_item_at_row(
        &self,
        row: usize,
        table_view: Option<&VlcTableViewState>,
    ) -> Option<&VlcMediaLibraryItem> {
        let role = table_view.map(|tv| tv.role).unwrap_or(VlcTableViewRole::Master);
        match role {
            VlcTableViewRole::Master => self.master_items.get(row),
            VlcTableViewRole::Detail => {
                let master_rc = self.master_table_view()?;
                let master = master_rc.borrow();
                let selected_row = master.selected_row?;
                self.master_items
                    .get(selected_row)
                    .and_then(|parent| parent.media_items.get(row))
            }
        }
    }

    fn number_of_rows_in_table_view(&self, table_view: &VlcTableViewState) -> usize {
        match table_view.role {
            VlcTableViewRole::Master => self.master_items.len(),
            VlcTableViewRole::Detail => table_view
                .selected_row
                .and_then(|row| self.master_items.get(row))
                .or_else(|| {
                    self.master_table_view()
                        .and_then(|rc| rc.borrow().selected_row)
                        .and_then(|row| self.master_items.get(row))
                })
                .map_or(0, |parent| parent.media_items.len()),
        }
    }

    fn parent_item_for_table_view(
        &self,
        table_view: &VlcTableViewState,
    ) -> Option<&VlcMediaLibraryItem> {
        match table_view.role {
            VlcTableViewRole::Master => None,
            VlcTableViewRole::Detail => {
                let master_rc = self.master_table_view()?;
                let master = master_rc.borrow();
                self.selected_master_item(&master)
            }
        }
    }
}

impl VlcLibraryMasterDetailViewTableViewDataSource for VlcMasterDetailViewTableViewDataSource {
    fn master_table_view(&self) -> Option<Rc<RefCell<VlcTableViewState>>> {
        self.master_table_view.upgrade()
    }

    fn set_master_table_view(&mut self, table_view: Option<&Rc<RefCell<VlcTableViewState>>>) {
        self.master_table_view = table_view.map(Rc::downgrade).unwrap_or_default();
    }

    fn detail_table_view(&self) -> Option<Rc<RefCell<VlcTableViewState>>> {
        self.detail_table_view.upgrade()
    }

    fn set_detail_table_view(&mut self, table_view: Option<&Rc<RefCell<VlcTableViewState>>>) {
        self.detail_table_view = table_view.map(Rc::downgrade).unwrap_or_default();
    }

    fn header_delegate(&self) -> Option<Rc<RefCell<dyn VlcLibraryGroupHeaderDelegate>>> {
        self.header_delegate.as_ref().and_then(Weak::upgrade)
    }

    fn set_header_delegate(
        &mut self,
        header_delegate: Option<&Rc<RefCell<dyn VlcLibraryGroupHeaderDelegate>>>,
    ) {
        self.header_delegate = header_delegate.map(Rc::downgrade);
    }

    fn update_header_in_table_view(
        &mut self,
        detail_table_view: &mut VlcTableViewState,
        master_table_view: &VlcTableViewState,
    ) {
        let represented = master_table_view
            .selected_row
            .and_then(|row| self.represented_item_at_row(row, master_table_view));

        if let Some(delegate_rc) = self.header_delegate() {
            delegate_rc.borrow_mut().update_header_for_table_view(
                detail_table_view,
                represented.as_ref(),
                &self.fallback_title,
                &self.fallback_detail,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_weak_table_view_and_header_delegate_properties() {
        let mut ds = VlcMasterDetailViewTableViewDataSource::new(VlcMediaLibraryParentGroupType::Album);
        assert!(ds.master_table_view().is_none());
        assert!(ds.detail_table_view().is_none());
        assert!(ds.header_delegate().is_none());

        let master = Rc::new(RefCell::new(VlcTableViewState::new(VlcTableViewRole::Master)));
        let detail = Rc::new(RefCell::new(VlcTableViewState::new(VlcTableViewRole::Detail)));
        let delegate_concrete = Rc::new(RefCell::new(VlcLibraryGroupHeaderState::new()));
        let delegate: Rc<RefCell<dyn VlcLibraryGroupHeaderDelegate>> = delegate_concrete.clone();

        ds.set_master_table_view(Some(&master));
        ds.set_detail_table_view(Some(&detail));
        ds.set_header_delegate(Some(&delegate));

        assert!(ds.master_table_view().is_some());
        assert!(ds.detail_table_view().is_some());
        assert!(ds.header_delegate().is_some());

        drop(master);
        drop(delegate);
        drop(delegate_concrete);
        assert!(ds.master_table_view().is_none());
        assert!(ds.header_delegate().is_none());
        assert!(ds.detail_table_view().is_some());

        ds.set_detail_table_view(None);
        assert!(ds.detail_table_view().is_none());
    }

    #[test]
    fn test_update_header_for_master_selection_and_empty_selection() {
        let mut ds = VlcMasterDetailViewTableViewDataSource::new(VlcMediaLibraryParentGroupType::Album)
            .with_fallback_header("All Albums", "Select an album");

        let track = VlcMediaLibraryItem::new(101, "media", "Track One", "3:00")
            .with_duration(vlc_tick_from_sec(180));
        let album = VlcMediaLibraryItem::new(42, "album", "Kind of Blue", "Miles Davis")
            .with_media_items(vec![track]);
        ds.set_master_items(vec![album]);

        let master = Rc::new(RefCell::new(VlcTableViewState::new(VlcTableViewRole::Master)));
        let detail = Rc::new(RefCell::new(VlcTableViewState::new(VlcTableViewRole::Detail)));
        let delegate_concrete = Rc::new(RefCell::new(VlcLibraryGroupHeaderState::new()));
        let delegate: Rc<RefCell<dyn VlcLibraryGroupHeaderDelegate>> = delegate_concrete.clone();

        ds.set_master_table_view(Some(&master));
        ds.set_detail_table_view(Some(&detail));
        ds.set_header_delegate(Some(&delegate));

        master.borrow_mut().select_row(Some(0));
        ds.refresh_header_from_bound_views().expect("header refresh should succeed");

        assert_eq!(detail.borrow().header_title, "Kind of Blue");
        assert_eq!(detail.borrow().header_detail, "Miles Davis");
        assert_eq!(delegate_concrete.borrow().last_represented_id, Some(42));
        assert_eq!(delegate_concrete.borrow().update_count, 1);

        master.borrow_mut().select_row(None);
        ds.refresh_header_from_bound_views().expect("fallback header refresh should succeed");

        assert_eq!(detail.borrow().header_title, "All Albums");
        assert_eq!(detail.borrow().header_detail, "Select an album");
        assert_eq!(delegate_concrete.borrow().last_represented_id, None);
        assert_eq!(delegate_concrete.borrow().update_count, 2);
    }

    #[test]
    fn test_table_view_data_source_lookup_and_represented_item() {
        let mut ds = VlcMasterDetailViewTableViewDataSource::new(VlcMediaLibraryParentGroupType::Artist);
        assert!(!ds.connected);
        ds.connect();
        assert!(ds.connected);

        let song_a = VlcMediaLibraryItem::new(201, "media", "Song A", "4:00")
            .with_duration(vlc_tick_from_sec(240));
        let song_b = VlcMediaLibraryItem::new(202, "media", "Song B", "2:30")
            .with_duration(vlc_tick_from_sec(150));
        let artist = VlcMediaLibraryItem::new(11, "artist", "Artist X", "2 tracks")
            .with_media_items(vec![song_a.clone(), song_b]);
        ds.set_master_items(vec![artist.clone()]);

        let master = Rc::new(RefCell::new(VlcTableViewState::new(VlcTableViewRole::Master)));
        let detail = Rc::new(RefCell::new(VlcTableViewState::new(VlcTableViewRole::Detail)));
        master.borrow_mut().select_row(Some(0));
        ds.set_master_table_view(Some(&master));
        ds.set_detail_table_view(Some(&detail));

        assert_eq!(ds.row_for_library_item(&artist), Some(0));
        assert_eq!(ds.row_for_library_item(&song_a), None);
        assert_eq!(ds.number_of_rows_in_table_view(&master.borrow()), 1);
        assert_eq!(ds.number_of_rows_in_table_view(&detail.borrow()), 2);

        let parent = ds
            .parent_item_for_table_view(&detail.borrow())
            .expect("detail table should resolve selected master parent");
        assert_eq!(parent.library_id, 11);

        let rep = ds
            .represented_item_at_row(1, &detail.borrow())
            .expect("detail row 1 should exist");
        assert_eq!(rep.parent_type, VlcMediaLibraryParentGroupType::Artist);
        assert_eq!(rep.item.display_string, "Song B");

        ds.disconnect();
        assert!(!ds.connected);
    }

    #[test]
    fn test_refresh_header_from_bound_views_guards_aliasing_and_missing_views() {
        let mut ds = VlcMasterDetailViewTableViewDataSource::new(VlcMediaLibraryParentGroupType::Genre);
        assert_eq!(ds.refresh_header_from_bound_views(), Err(VlcError::NoObj));

        let shared = Rc::new(RefCell::new(VlcTableViewState::new(VlcTableViewRole::Master)));
        ds.set_master_table_view(Some(&shared));
        ds.set_detail_table_view(Some(&shared));

        let err = ds
            .refresh_header_from_bound_views()
            .expect_err("aliased master and detail views must return InvalidArg");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
