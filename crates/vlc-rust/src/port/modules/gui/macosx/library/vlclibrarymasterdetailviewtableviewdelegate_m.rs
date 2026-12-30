//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryMasterDetailViewTableViewDelegate.m`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/library/VLCLibraryMasterDetailViewTableViewDelegate.m`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC distribution terms)

use crate::prelude::{VlcError, VlcResult};

/// Opaque identifier for an `NSTableView` instance in the macOS library UI model.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct TableViewId(pub u64);

/// Minimal pure-Rust representation of `VLCLibraryRepresentedItem` passed to
/// header updates.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub item_id: i64,
    pub title: String,
    pub detail: String,
    pub position_in_parent: isize,
}

impl VlcLibraryRepresentedItem {
    /// Creates a new represented item snapshot.
    pub fn new(
        item_id: i64,
        title: impl Into<String>,
        detail: impl Into<String>,
        position_in_parent: isize,
    ) -> Self {
        Self {
            item_id,
            title: title.into(),
            detail: detail.into(),
            position_in_parent,
        }
    }
}

/// Pure-Rust representation of `VLCLibraryHeaderView` state updated by
/// `VLCLibraryMasterDetailViewTableViewDelegate`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcLibraryHeaderView {
    pub represented_item: Option<VlcLibraryRepresentedItem>,
    pub title: String,
    pub detail: String,
    pub internal_padding_added_for_content_view: bool,
    pub hides_title: bool,
    pub update_count: usize,
}

impl VlcLibraryHeaderView {
    /// Creates a default header view without internal content-view padding.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a padded header view (`+[VLCLibraryHeaderView paddedHeaderView]`).
    pub fn padded() -> Self {
        Self {
            internal_padding_added_for_content_view: true,
            ..Self::default()
        }
    }

    /// Mirrors `-[VLCLibraryHeaderView updateWithRepresentedItem:fallbackTitle:fallbackDetail:]`.
    pub fn update_with_represented_item(
        &mut self,
        represented_item: Option<VlcLibraryRepresentedItem>,
        fallback_title: Option<&str>,
        fallback_detail: Option<&str>,
    ) {
        self.title = match &represented_item {
            Some(item) if !item.title.is_empty() => item.title.clone(),
            _ => fallback_title.unwrap_or_default().to_owned(),
        };
        self.detail = match &represented_item {
            Some(item) if !item.detail.is_empty() => item.detail.clone(),
            _ => fallback_detail.unwrap_or_default().to_owned(),
        };
        self.represented_item = represented_item;
        self.update_count = self.update_count.saturating_add(1);
    }
}

/// Notification payload corresponding to `NSTableViewSelectionDidChangeNotification`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TableViewSelectionNotification {
    pub object: Option<TableViewId>,
}

impl TableViewSelectionNotification {
    /// Creates a notification originating from the given table view.
    pub const fn new(table_view: TableViewId) -> Self {
        Self {
            object: Some(table_view),
        }
    }

    /// Creates an invalid notification whose `object` is nil/absent.
    pub const fn empty() -> Self {
        Self { object: None }
    }
}

/// Protocol counterpart for `VLCLibraryMasterDetailViewTableViewDataSource`.
pub trait VlcLibraryMasterDetailViewTableViewDataSource {
    /// Returns the identifier of `masterTableView`.
    fn master_table_view_id(&self) -> TableViewId;

    /// Returns the identifier of `detailTableView`.
    fn detail_table_view_id(&self) -> TableViewId;

    /// Mirrors `[masterDetailViewDataSource.detailTableView reloadData]`.
    fn reload_detail_table_data(&mut self);

    /// Mirrors `[masterDetailViewDataSource respondsToSelector:@selector(updateHeaderInTableView:forMasterSelection:)]`.
    fn supports_update_header_in_table_view(&self) -> bool {
        false
    }

    /// Mirrors `[masterDetailViewDataSource updateHeaderInTableView:forMasterSelection:]`.
    fn update_header_in_table_view(
        &mut self,
        _detail_table_view: TableViewId,
        _master_table_view: TableViewId,
    ) {
    }
}

/// Result of checking `tableView.dataSource` conformance to
/// `@protocol(VLCLibraryMasterDetailViewTableViewDataSource)`.
pub enum TableViewDataSource<'a> {
    /// No data source assigned (`nil`).
    None,
    /// A data source that does not conform to `VLCLibraryMasterDetailViewTableViewDataSource`.
    NonConforming,
    /// A conforming `VLCLibraryMasterDetailViewTableViewDataSource`.
    MasterDetail(&'a mut dyn VlcLibraryMasterDetailViewTableViewDataSource),
}

/// Protocol counterpart for `VLCLibraryGroupHeaderDelegate`.
pub trait VlcLibraryGroupHeaderDelegate {
    /// Updates the detail table header view for the given represented item and fallbacks.
    fn update_header_for_table_view(
        &mut self,
        table_view: TableViewId,
        data_source: TableViewDataSource<'_>,
        represented_item: Option<VlcLibraryRepresentedItem>,
        fallback_title: &str,
        fallback_detail: &str,
    );
}

/// Pure-Rust port of `VLCLibraryMasterDetailViewTableViewDelegate`.
///
/// Coordinates master/detail table selection updates and routes group header
/// updates to `detail_table_header_view`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcLibraryMasterDetailViewTableViewDelegate {
    pub detail_table_header_view: Option<VlcLibraryHeaderView>,
}

impl VlcLibraryMasterDetailViewTableViewDelegate {
    /// Creates a delegate with no header view attached.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a delegate with an attached `detailTableHeaderView`.
    pub fn with_header_view(detail_table_header_view: VlcLibraryHeaderView) -> Self {
        Self {
            detail_table_header_view: Some(detail_table_header_view),
        }
    }

    /// Mirrors `-[VLCLibraryMasterDetailViewTableViewDelegate tableViewSelectionDidChange:]`.
    ///
    /// Validates `notification` and its `NSTableView` object (mirroring
    /// `NSParameterAssert(notification)` and `NSAssert(tableView, ...)`), checks
    /// that `tableView.dataSource` conforms to
    /// `VLCLibraryMasterDetailViewTableViewDataSource`, and when the selection
    /// changed on `masterTableView`, reloads `detailTableView` and invokes
    /// `updateHeaderInTableView:forMasterSelection:` if supported.
    pub fn table_view_selection_did_change(
        &self,
        notification: Option<&TableViewSelectionNotification>,
        data_source: TableViewDataSource<'_>,
    ) -> VlcResult<()> {
        let notification = notification.ok_or_else(|| {
            VlcError::InvalidArg("notification must not be null".to_owned())
        })?;
        let table_view = notification.object.ok_or_else(|| {
            VlcError::InvalidArg("Must be a valid table view".to_owned())
        })?;

        let master_detail_data_source = match data_source {
            TableViewDataSource::MasterDetail(ds) => ds,
            TableViewDataSource::None | TableViewDataSource::NonConforming => return Ok(()),
        };

        if table_view == master_detail_data_source.master_table_view_id() {
            master_detail_data_source.reload_detail_table_data();
            if master_detail_data_source.supports_update_header_in_table_view() {
                let detail_table_view = master_detail_data_source.detail_table_view_id();
                master_detail_data_source
                    .update_header_in_table_view(detail_table_view, table_view);
            }
        }

        Ok(())
    }
}

impl VlcLibraryGroupHeaderDelegate for VlcLibraryMasterDetailViewTableViewDelegate {
    /// Mirrors `-[VLCLibraryMasterDetailViewTableViewDelegate updateHeaderForTableView:withRepresentedItem:fallbackTitle:fallbackDetail:]`.
    fn update_header_for_table_view(
        &mut self,
        table_view: TableViewId,
        data_source: TableViewDataSource<'_>,
        represented_item: Option<VlcLibraryRepresentedItem>,
        fallback_title: &str,
        fallback_detail: &str,
    ) {
        let master_detail_data_source = match data_source {
            TableViewDataSource::MasterDetail(ds) => ds,
            TableViewDataSource::None | TableViewDataSource::NonConforming => return,
        };

        if table_view != master_detail_data_source.detail_table_view_id() {
            return;
        }

        if let Some(header_view) = self.detail_table_header_view.as_mut() {
            header_view.update_with_represented_item(
                represented_item,
                Some(fallback_title),
                Some(fallback_detail),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockMasterDetailDataSource {
        master_id: TableViewId,
        detail_id: TableViewId,
        reload_count: usize,
        supports_header_update: bool,
        header_updates: Vec<(TableViewId, TableViewId)>,
    }

    impl MockMasterDetailDataSource {
        fn new(master_id: TableViewId, detail_id: TableViewId, supports_header_update: bool) -> Self {
            Self {
                master_id,
                detail_id,
                reload_count: 0,
                supports_header_update,
                header_updates: Vec::new(),
            }
        }
    }

    impl VlcLibraryMasterDetailViewTableViewDataSource for MockMasterDetailDataSource {
        fn master_table_view_id(&self) -> TableViewId {
            self.master_id
        }

        fn detail_table_view_id(&self) -> TableViewId {
            self.detail_id
        }

        fn reload_detail_table_data(&mut self) {
            self.reload_count += 1;
        }

        fn supports_update_header_in_table_view(&self) -> bool {
            self.supports_header_update
        }

        fn update_header_in_table_view(
            &mut self,
            detail_table_view: TableViewId,
            master_table_view: TableViewId,
        ) {
            self.header_updates.push((detail_table_view, master_table_view));
        }
    }

    #[test]
    fn selection_change_on_master_reloads_detail_and_updates_optional_header() {
        let master = TableViewId(1);
        let detail = TableViewId(2);
        let delegate = VlcLibraryMasterDetailViewTableViewDelegate::new();
        let notif = TableViewSelectionNotification::new(master);

        let mut ds_with_header = MockMasterDetailDataSource::new(master, detail, true);
        delegate
            .table_view_selection_did_change(
                Some(&notif),
                TableViewDataSource::MasterDetail(&mut ds_with_header),
            )
            .expect("valid notification must succeed");
        assert_eq!(ds_with_header.reload_count, 1);
        assert_eq!(ds_with_header.header_updates, vec![(detail, master)]);

        let mut ds_without_header = MockMasterDetailDataSource::new(master, detail, false);
        delegate
            .table_view_selection_did_change(
                Some(&notif),
                TableViewDataSource::MasterDetail(&mut ds_without_header),
            )
            .expect("valid notification must succeed");
        assert_eq!(ds_without_header.reload_count, 1);
        assert!(ds_without_header.header_updates.is_empty());
    }

    #[test]
    fn selection_change_on_detail_or_nonconforming_datasource_is_noop() {
        let master = TableViewId(1);
        let detail = TableViewId(2);
        let delegate = VlcLibraryMasterDetailViewTableViewDelegate::new();
        let mut ds = MockMasterDetailDataSource::new(master, detail, true);

        let detail_notif = TableViewSelectionNotification::new(detail);
        delegate
            .table_view_selection_did_change(
                Some(&detail_notif),
                TableViewDataSource::MasterDetail(&mut ds),
            )
            .expect("detail selection change should succeed without reloading");
        assert_eq!(ds.reload_count, 0);
        assert!(ds.header_updates.is_empty());

        let master_notif = TableViewSelectionNotification::new(master);
        delegate
            .table_view_selection_did_change(
                Some(&master_notif),
                TableViewDataSource::NonConforming,
            )
            .expect("non-conforming data source should safely no-op");
    }

    #[test]
    fn selection_change_rejects_missing_notification_or_table_view() {
        let delegate = VlcLibraryMasterDetailViewTableViewDelegate::new();

        let err_missing_notif = delegate
            .table_view_selection_did_change(None, TableViewDataSource::None)
            .unwrap_err();
        assert!(matches!(err_missing_notif, VlcError::InvalidArg(_)));

        let empty_notif = TableViewSelectionNotification::empty();
        let err_missing_table = delegate
            .table_view_selection_did_change(Some(&empty_notif), TableViewDataSource::None)
            .unwrap_err();
        assert!(matches!(err_missing_table, VlcError::InvalidArg(_)));
    }

    #[test]
    fn update_header_only_applies_to_detail_table_with_conforming_datasource() {
        let master = TableViewId(10);
        let detail = TableViewId(20);
        let mut ds = MockMasterDetailDataSource::new(master, detail, true);
        let mut delegate =
            VlcLibraryMasterDetailViewTableViewDelegate::with_header_view(VlcLibraryHeaderView::padded());

        // Calling with master table view must be ignored.
        delegate.update_header_for_table_view(
            master,
            TableViewDataSource::MasterDetail(&mut ds),
            None,
            "Fallback Title",
            "Fallback Detail",
        );
        assert_eq!(delegate.detail_table_header_view.as_ref().unwrap().update_count, 0);

        // Calling with non-conforming data source must be ignored.
        delegate.update_header_for_table_view(
            detail,
            TableViewDataSource::NonConforming,
            None,
            "Fallback Title",
            "Fallback Detail",
        );
        assert_eq!(delegate.detail_table_header_view.as_ref().unwrap().update_count, 0);

        // Calling with detail table view and conforming data source updates header.
        let item = VlcLibraryRepresentedItem::new(42, "Album", "12 tracks", 0);
        delegate.update_header_for_table_view(
            detail,
            TableViewDataSource::MasterDetail(&mut ds),
            Some(item.clone()),
            "Fallback Title",
            "Fallback Detail",
        );
        let header = delegate.detail_table_header_view.as_ref().unwrap();
        assert_eq!(header.update_count, 1);
        assert_eq!(header.represented_item.as_ref(), Some(&item));
        assert_eq!(header.title, "Album");
        assert_eq!(header.detail, "12 tracks");
    }
}
