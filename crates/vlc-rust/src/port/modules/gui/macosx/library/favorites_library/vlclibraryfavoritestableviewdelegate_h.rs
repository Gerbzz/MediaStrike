//! Pure-Rust port of `videolan/vlc` upstream file:
//! `modules/gui/macosx/library/favorites-library/VLCLibraryFavoritesTableViewDelegate.h`
//!
//! Copyright (C) 2025 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Upstream license: GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later).

use std::ops::{Deref, DerefMut};
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Lightweight represented library item passed to group header views and table cells.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryRepresentedItem {
    pub item_id: u64,
    pub title: String,
    pub detail: String,
    pub metadata: VlcMeta,
}

impl VlcLibraryRepresentedItem {
    /// Creates a new represented library item with an identifier, title, and detail string.
    pub fn new(item_id: u64, title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            item_id,
            title: title.into(),
            detail: detail.into(),
            metadata: VlcMeta::new(),
        }
    }
}

/// Pure-Rust representation of `VLCLibraryHeaderView` referenced by the inherited
/// `detailTableHeaderView` property on `VLCLibraryMasterDetailViewTableViewDelegate`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryHeaderView {
    pub represented_item: Option<VlcLibraryRepresentedItem>,
    pub internal_padding_added_for_content_view: bool,
    pub hides_title: bool,
    pub shows_background: bool,
    pub resolved_title: String,
    pub resolved_detail: String,
}

impl Default for VlcLibraryHeaderView {
    fn default() -> Self {
        Self {
            represented_item: None,
            internal_padding_added_for_content_view: false,
            hides_title: false,
            shows_background: true,
            resolved_title: String::new(),
            resolved_detail: String::new(),
        }
    }
}

impl VlcLibraryHeaderView {
    /// Updates the header view's represented item and resolved title/detail text,
    /// falling back to `fallback_title` / `fallback_detail` when item strings are empty.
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

/// Base delegate properties inherited from `VLCLibraryTableViewDelegate`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryTableViewDelegateBase {
    pub cell_view_identifier: String,
    pub shows_mark_unplayed_actions: bool,
}

impl VlcLibraryTableViewDelegateBase {
    /// Creates a new base delegate configuration.
    pub fn new(cell_view_identifier: impl Into<String>, shows_mark_unplayed_actions: bool) -> Self {
        Self {
            cell_view_identifier: cell_view_identifier.into(),
            shows_mark_unplayed_actions,
        }
    }
}

/// Role of a table view participating in a master-detail library view pair.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MasterDetailTableRole {
    Master,
    Detail,
    Other,
}

/// Pure-Rust equivalent of `@protocol VLCLibraryGroupHeaderDelegate`.
pub trait VlcLibraryGroupHeaderDelegate {
    /// Updates the header associated with `table_view_role` using `represented_item`
    /// or `fallback_title` / `fallback_detail`.
    ///
    /// Returns `Ok(true)` if the detail header view was updated, or `Ok(false)` if
    /// the call was ignored (e.g., non-detail role or unset/expired weak header).
    fn update_header_for_table_view(
        &mut self,
        table_view_role: MasterDetailTableRole,
        represented_item: Option<VlcLibraryRepresentedItem>,
        fallback_title: &str,
        fallback_detail: &str,
    ) -> VlcResult<bool>;
}

/// Pure-Rust superclass state mirroring
/// `VLCLibraryMasterDetailViewTableViewDelegate : VLCLibraryTableViewDelegate<VLCLibraryGroupHeaderDelegate>`.
#[derive(Debug, Clone, Default)]
pub struct VlcLibraryMasterDetailViewTableViewDelegate {
    pub base: VlcLibraryTableViewDelegateBase,
    detail_table_header_view: Option<Weak<Mutex<VlcLibraryHeaderView>>>,
}

impl VlcLibraryMasterDetailViewTableViewDelegate {
    /// Creates a new `VlcLibraryMasterDetailViewTableViewDelegate` with default settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a delegate initialized with explicit `VLCLibraryTableViewDelegate` base state.
    pub fn with_base(base: VlcLibraryTableViewDelegateBase) -> Self {
        Self {
            base,
            detail_table_header_view: None,
        }
    }

    /// Sets the weak `detailTableHeaderView` property from a strong reference.
    pub fn set_detail_table_header_view(
        &mut self,
        header_view: Option<&Arc<Mutex<VlcLibraryHeaderView>>>,
    ) {
        self.detail_table_header_view = header_view.map(Arc::downgrade);
    }

    /// Attempts to upgrade and return the weak `detailTableHeaderView` reference.
    pub fn detail_table_header_view(&self) -> Option<Arc<Mutex<VlcLibraryHeaderView>>> {
        self.detail_table_header_view
            .as_ref()
            .and_then(Weak::upgrade)
    }

    /// Clears the weak `detailTableHeaderView` reference.
    pub fn clear_detail_table_header_view(&mut self) {
        self.detail_table_header_view = None;
    }

    /// Returns `true` if `detailTableHeaderView` is currently set and still alive.
    pub fn has_live_detail_table_header_view(&self) -> bool {
        self.detail_table_header_view
            .as_ref()
            .is_some_and(|weak| weak.strong_count() > 0)
    }
}

impl VlcLibraryGroupHeaderDelegate for VlcLibraryMasterDetailViewTableViewDelegate {
    fn update_header_for_table_view(
        &mut self,
        table_view_role: MasterDetailTableRole,
        represented_item: Option<VlcLibraryRepresentedItem>,
        fallback_title: &str,
        fallback_detail: &str,
    ) -> VlcResult<bool> {
        if table_view_role != MasterDetailTableRole::Detail {
            return Ok(false);
        }

        let Some(header_arc) = self.detail_table_header_view() else {
            return Ok(false);
        };

        let mut header = header_arc
            .lock()
            .map_err(|_| VlcError::Generic("detail_table_header_view mutex poisoned".to_owned()))?;

        header.update_with_represented_item(
            represented_item,
            Some(fallback_title),
            Some(fallback_detail),
        );
        Ok(true)
    }
}

/// Pure-Rust port of `@interface VLCLibraryFavoritesTableViewDelegate : VLCLibraryMasterDetailViewTableViewDelegate`.
#[derive(Debug, Clone, Default)]
pub struct VlcLibraryFavoritesTableViewDelegate {
    /// Inherited superclass state from `VLCLibraryMasterDetailViewTableViewDelegate`.
    pub master_detail: VlcLibraryMasterDetailViewTableViewDelegate,
}

impl VlcLibraryFavoritesTableViewDelegate {
    /// Creates a new `VlcLibraryFavoritesTableViewDelegate` with default inherited state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a favorites table view delegate wrapping an explicit superclass instance.
    pub fn with_master_detail(master_detail: VlcLibraryMasterDetailViewTableViewDelegate) -> Self {
        Self { master_detail }
    }

    /// Creates a favorites table view delegate initialized with base table delegate options.
    pub fn with_table_delegate_base(base: VlcLibraryTableViewDelegateBase) -> Self {
        Self {
            master_detail: VlcLibraryMasterDetailViewTableViewDelegate::with_base(base),
        }
    }

    /// Returns a shared reference to the inherited `VLCLibraryMasterDetailViewTableViewDelegate`.
    pub fn as_master_detail(&self) -> &VlcLibraryMasterDetailViewTableViewDelegate {
        &self.master_detail
    }

    /// Returns a mutable reference to the inherited `VLCLibraryMasterDetailViewTableViewDelegate`.
    pub fn as_master_detail_mut(&mut self) -> &mut VlcLibraryMasterDetailViewTableViewDelegate {
        &mut self.master_detail
    }

    /// Sets the inherited weak `detailTableHeaderView` property.
    pub fn set_detail_table_header_view(
        &mut self,
        header_view: Option<&Arc<Mutex<VlcLibraryHeaderView>>>,
    ) {
        self.master_detail.set_detail_table_header_view(header_view);
    }

    /// Upgrades and returns the inherited weak `detailTableHeaderView` reference, if alive.
    pub fn detail_table_header_view(&self) -> Option<Arc<Mutex<VlcLibraryHeaderView>>> {
        self.master_detail.detail_table_header_view()
    }

    /// Clears the inherited weak `detailTableHeaderView` reference.
    pub fn clear_detail_table_header_view(&mut self) {
        self.master_detail.clear_detail_table_header_view();
    }

    /// Returns `true` if the inherited `detailTableHeaderView` is set and alive.
    pub fn has_live_detail_table_header_view(&self) -> bool {
        self.master_detail.has_live_detail_table_header_view()
    }

    /// Returns the inherited `cellViewIdentifier`.
    pub fn cell_view_identifier(&self) -> &str {
        &self.master_detail.base.cell_view_identifier
    }

    /// Sets the inherited `cellViewIdentifier`.
    pub fn set_cell_view_identifier(&mut self, identifier: impl Into<String>) {
        self.master_detail.base.cell_view_identifier = identifier.into();
    }

    /// Returns the inherited `showsMarkUnplayedActions` flag.
    pub fn shows_mark_unplayed_actions(&self) -> bool {
        self.master_detail.base.shows_mark_unplayed_actions
    }

    /// Sets the inherited `showsMarkUnplayedActions` flag.
    pub fn set_shows_mark_unplayed_actions(&mut self, shows: bool) {
        self.master_detail.base.shows_mark_unplayed_actions = shows;
    }
}

impl From<VlcLibraryMasterDetailViewTableViewDelegate> for VlcLibraryFavoritesTableViewDelegate {
    fn from(master_detail: VlcLibraryMasterDetailViewTableViewDelegate) -> Self {
        Self::with_master_detail(master_detail)
    }
}

impl Deref for VlcLibraryFavoritesTableViewDelegate {
    type Target = VlcLibraryMasterDetailViewTableViewDelegate;

    fn deref(&self) -> &Self::Target {
        &self.master_detail
    }
}

impl DerefMut for VlcLibraryFavoritesTableViewDelegate {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.master_detail
    }
}

impl VlcLibraryGroupHeaderDelegate for VlcLibraryFavoritesTableViewDelegate {
    fn update_header_for_table_view(
        &mut self,
        table_view_role: MasterDetailTableRole,
        represented_item: Option<VlcLibraryRepresentedItem>,
        fallback_title: &str,
        fallback_detail: &str,
    ) -> VlcResult<bool> {
        self.master_detail.update_header_for_table_view(
            table_view_role,
            represented_item,
            fallback_title,
            fallback_detail,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn favorites_delegate_inherits_weak_detail_header_lifecycle() {
        let mut delegate = VlcLibraryFavoritesTableViewDelegate::new();
        assert!(delegate.detail_table_header_view().is_none());
        assert!(!delegate.has_live_detail_table_header_view());

        let header = Arc::new(Mutex::new(VlcLibraryHeaderView::default()));
        delegate.set_detail_table_header_view(Some(&header));
        assert!(delegate.has_live_detail_table_header_view());
        assert!(delegate.detail_table_header_view().is_some());

        drop(header);
        assert!(!delegate.has_live_detail_table_header_view());
        assert!(delegate.detail_table_header_view().is_none());
    }

    #[test]
    fn favorites_delegate_updates_detail_header_and_ignores_master_role() {
        let mut delegate = VlcLibraryFavoritesTableViewDelegate::with_table_delegate_base(
            VlcLibraryTableViewDelegateBase::new("VLCLibraryTableCellViewIdentifier", false),
        );
        let header = Arc::new(Mutex::new(VlcLibraryHeaderView::default()));
        delegate.set_detail_table_header_view(Some(&header));

        let master_updated = delegate
            .update_header_for_table_view(
                MasterDetailTableRole::Master,
                None,
                "Favorites",
                "0 items",
            )
            .expect("master update should not fail");
        assert!(!master_updated);

        let item = VlcLibraryRepresentedItem::new(7, "Favorite Album", "");
        let detail_updated = delegate
            .update_header_for_table_view(
                MasterDetailTableRole::Detail,
                Some(item.clone()),
                "Fallback Title",
                "12 tracks",
            )
            .expect("detail update should succeed");
        assert!(detail_updated);

        let guard = header.lock().expect("header lock");
        assert_eq!(guard.represented_item, Some(item));
        assert_eq!(guard.resolved_title, "Favorite Album");
        assert_eq!(guard.resolved_detail, "12 tracks");
    }

    #[test]
    fn inherited_table_delegate_properties_and_deref_roundtrip() {
        let mut delegate = VlcLibraryFavoritesTableViewDelegate::new();
        assert_eq!(delegate.cell_view_identifier(), "");
        assert!(!delegate.shows_mark_unplayed_actions());

        delegate.set_cell_view_identifier("VLCAudioLibraryCellIdentifier");
        delegate.set_shows_mark_unplayed_actions(true);

        assert_eq!(delegate.cell_view_identifier(), "VLCAudioLibraryCellIdentifier");
        assert!(delegate.shows_mark_unplayed_actions());
        assert_eq!(
            delegate.as_master_detail().base.cell_view_identifier,
            "VLCAudioLibraryCellIdentifier"
        );
        assert!(delegate.base.shows_mark_unplayed_actions);

        let header = Arc::new(Mutex::new(VlcLibraryHeaderView::default()));
        delegate.set_detail_table_header_view(Some(&header));
        delegate.clear_detail_table_header_view();
        assert!(!delegate.has_live_detail_table_header_view());
    }
}
