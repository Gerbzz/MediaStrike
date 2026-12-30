//! Pure-Rust port of `videolan/vlc` upstream file:
//! `modules/gui/macosx/library/VLCLibraryMasterDetailViewTableViewDelegate.h`
//!
//! Copyright (C) 2024 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Upstream license: GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later).

use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Default height of `VLCLibraryHeaderView` in points (`VLCLibraryHeaderViewHeight`).
pub const VLC_LIBRARY_HEADER_VIEW_HEIGHT: f64 = 56.0;

/// Default reuse identifier for `VLCLibraryHeaderView` (`VLCLibraryHeaderViewIdentifier`).
pub const VLC_LIBRARY_HEADER_VIEW_IDENTIFIER: &str = "VLCLibraryHeaderViewIdentifier";

/// Lightweight represented library item passed to group header views.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryRepresentedItem {
    pub item_id: u64,
    pub title: String,
    pub detail: String,
    pub metadata: VlcMeta,
}

impl VlcLibraryRepresentedItem {
    /// Creates a new represented library item with title and detail strings.
    pub fn new(item_id: u64, title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            item_id,
            title: title.into(),
            detail: detail.into(),
            metadata: VlcMeta::new(),
        }
    }
}

/// Pure-Rust representation of `VLCLibraryHeaderView` (forward-declared as
/// `@class VLCLibraryHeaderView;` in the upstream header).
#[derive(Debug, Clone, PartialEq)]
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
    /// Equivalent to `+[VLCLibraryHeaderView paddedHeaderView]`.
    pub fn padded_header_view() -> Self {
        Self {
            internal_padding_added_for_content_view: true,
            ..Self::default()
        }
    }

    /// Equivalent to `-[VLCLibraryHeaderView initWithFrame:showsBackground:]`.
    pub fn with_shows_background(shows_background: bool) -> Self {
        Self {
            shows_background,
            ..Self::default()
        }
    }

    /// Equivalent to
    /// `-[VLCLibraryHeaderView initWithFrame:withInternalPaddingAddedForContentView:]`.
    pub fn with_internal_padding(internal_padding_added_for_content_view: bool) -> Self {
        Self {
            internal_padding_added_for_content_view,
            ..Self::default()
        }
    }

    /// Updates the header view's represented item and resolved title/detail text,
    /// mirroring `-[VLCLibraryHeaderView updateWithRepresentedItem:fallbackTitle:fallbackDetail:]`.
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
    /// Returns `Ok(true)` if the header view was updated, `Ok(false)` if the call was
    /// ignored (e.g., not the detail table view or weak header reference is unset/expired).
    fn update_header_for_table_view(
        &mut self,
        table_view_role: MasterDetailTableRole,
        represented_item: Option<VlcLibraryRepresentedItem>,
        fallback_title: &str,
        fallback_detail: &str,
    ) -> VlcResult<bool>;
}

/// Pure-Rust port of `@interface VLCLibraryMasterDetailViewTableViewDelegate
/// : VLCLibraryTableViewDelegate<VLCLibraryGroupHeaderDelegate>`.
#[derive(Debug, Clone, Default)]
pub struct VlcLibraryMasterDetailViewTableViewDelegate {
    /// Inherited properties from `VLCLibraryTableViewDelegate`.
    pub base: VlcLibraryTableViewDelegateBase,
    /// Weak reference corresponding to:
    /// `@property (readwrite, weak) VLCLibraryHeaderView *detailTableHeaderView;`
    detail_table_header_view: Option<Weak<Mutex<VlcLibraryHeaderView>>>,
}

impl VlcLibraryMasterDetailViewTableViewDelegate {
    /// Creates a new `VlcLibraryMasterDetailViewTableViewDelegate` with default base settings
    /// and a `None` (`nil`) weak `detail_table_header_view`.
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
    /// Passing `None` clears the property.
    pub fn set_detail_table_header_view(
        &mut self,
        header_view: Option<&Arc<Mutex<VlcLibraryHeaderView>>>,
    ) {
        self.detail_table_header_view = header_view.map(Arc::downgrade);
    }

    /// Attempts to upgrade and return the weak `detailTableHeaderView` reference.
    /// Returns `None` if unset or if the underlying `VlcLibraryHeaderView` was dropped.
    pub fn detail_table_header_view(&self) -> Option<Arc<Mutex<VlcLibraryHeaderView>>> {
        self.detail_table_header_view
            .as_ref()
            .and_then(Weak::upgrade)
    }

    /// Clears the weak `detailTableHeaderView` reference.
    pub fn clear_detail_table_header_view(&mut self) {
        self.detail_table_header_view = None;
    }

    /// Returns `true` if `detailTableHeaderView` is currently set and alive.
    pub fn has_live_detail_table_header_view(&self) -> bool {
        self.detail_table_header_view
            .as_ref()
            .is_some_and(|weak| weak.strong_count() > 0)
    }

    /// Returns the inherited `cellViewIdentifier`.
    pub fn cell_view_identifier(&self) -> &str {
        &self.base.cell_view_identifier
    }

    /// Sets the inherited `cellViewIdentifier`.
    pub fn set_cell_view_identifier(&mut self, identifier: impl Into<String>) {
        self.base.cell_view_identifier = identifier.into();
    }

    /// Returns the inherited `showsMarkUnplayedActions` flag.
    pub fn shows_mark_unplayed_actions(&self) -> bool {
        self.base.shows_mark_unplayed_actions
    }

    /// Sets the inherited `showsMarkUnplayedActions` flag.
    pub fn set_shows_mark_unplayed_actions(&mut self, shows: bool) {
        self.base.shows_mark_unplayed_actions = shows;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weak_header_view_lifecycle_mirrors_objc_weak_property() {
        let mut delegate = VlcLibraryMasterDetailViewTableViewDelegate::new();
        assert!(delegate.detail_table_header_view().is_none());
        assert!(!delegate.has_live_detail_table_header_view());

        let header = Arc::new(Mutex::new(VlcLibraryHeaderView::padded_header_view()));
        delegate.set_detail_table_header_view(Some(&header));
        assert!(delegate.has_live_detail_table_header_view());
        assert!(delegate.detail_table_header_view().is_some());

        drop(header);
        assert!(!delegate.has_live_detail_table_header_view());
        assert!(delegate.detail_table_header_view().is_none());
    }

    #[test]
    fn update_header_for_detail_table_view_updates_item_and_fallbacks() {
        let mut delegate = VlcLibraryMasterDetailViewTableViewDelegate::with_base(
            VlcLibraryTableViewDelegateBase::new("VLCLibraryTableCellView", true),
        );
        let header = Arc::new(Mutex::new(VlcLibraryHeaderView::default()));
        delegate.set_detail_table_header_view(Some(&header));

        let item = VlcLibraryRepresentedItem::new(42, "Symphonies", "");
        let updated = delegate
            .update_header_for_table_view(
                MasterDetailTableRole::Detail,
                Some(item.clone()),
                "Unknown Album",
                "0 tracks",
            )
            .expect("update should succeed");

        assert!(updated);
        let guard = header.lock().expect("header lock");
        assert_eq!(guard.represented_item, Some(item));
        assert_eq!(guard.resolved_title, "Symphonies");
        assert_eq!(guard.resolved_detail, "0 tracks");
    }

    #[test]
    fn update_header_ignores_non_detail_table_views_and_cleared_header() {
        let mut delegate = VlcLibraryMasterDetailViewTableViewDelegate::new();
        let header = Arc::new(Mutex::new(VlcLibraryHeaderView::default()));
        delegate.set_detail_table_header_view(Some(&header));

        let updated_master = delegate
            .update_header_for_table_view(
                MasterDetailTableRole::Master,
                None,
                "Fallback",
                "Detail",
            )
            .expect("master role should return Ok(false)");
        assert!(!updated_master);

        delegate.clear_detail_table_header_view();
        let updated_cleared = delegate
            .update_header_for_table_view(
                MasterDetailTableRole::Detail,
                None,
                "Fallback",
                "Detail",
            )
            .expect("cleared weak header should return Ok(false)");
        assert!(!updated_cleared);
    }

    #[test]
    fn inherited_base_properties_roundtrip() {
        let mut delegate = VlcLibraryMasterDetailViewTableViewDelegate::new();
        assert_eq!(delegate.cell_view_identifier(), "");
        assert!(!delegate.shows_mark_unplayed_actions());

        delegate.set_cell_view_identifier("CustomCell");
        delegate.set_shows_mark_unplayed_actions(true);

        assert_eq!(delegate.cell_view_identifier(), "CustomCell");
        assert!(delegate.shows_mark_unplayed_actions());
        assert_eq!(VLC_LIBRARY_HEADER_VIEW_HEIGHT, 56.0);
        assert_eq!(
            VLC_LIBRARY_HEADER_VIEW_IDENTIFIER,
            "VLCLibraryHeaderViewIdentifier"
        );
    }
}
