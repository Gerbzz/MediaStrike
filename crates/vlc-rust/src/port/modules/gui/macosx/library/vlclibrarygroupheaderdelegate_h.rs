//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCLibraryGroupHeaderDelegate.h`
//!
//! Copyright (C) 2025 VLC authors and VideoLAN
//! Upstream author: Claudio Cambra <developer@claudiocambra.com>
//!
//! Licensed under the GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`; upstream VLC macOS interface module, alongside
//! `LGPL-2.1-or-later` / `GPL-2.0-or-later` project provenance).
//!
//! In upstream Objective-C, this header declares:
//! ```objc
//! #import <Cocoa/Cocoa.h>
//!
//! @class VLCLibraryRepresentedItem;
//!
//! NS_ASSUME_NONNULL_BEGIN
//!
//! @protocol VLCLibraryGroupHeaderDelegate <NSObject>
//!
//! - (void)updateHeaderForTableView:(NSTableView *)tableView
//!              withRepresentedItem:(nullable VLCLibraryRepresentedItem *)representedItem
//!                    fallbackTitle:(NSString *)fallbackTitle
//!                   fallbackDetail:(NSString *)fallbackDetail;
//!
//! @end
//!
//! NS_ASSUME_NONNULL_END
//! ```

use std::collections::HashSet;
use std::fmt;

use crate::prelude::*;

/// Upstream VLC source path for this header.
pub const UPSTREAM_HEADER_PATH: &str =
    "modules/gui/macosx/library/VLCLibraryGroupHeaderDelegate.h";

/// Objective-C `@protocol` name declared by this header.
pub const PROTOCOL_NAME: &str = "VLCLibraryGroupHeaderDelegate";

/// Pure-Rust handle representing an AppKit `NSTableView *` passed to
/// `updateHeaderForTableView:withRepresentedItem:fallbackTitle:fallbackDetail:`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct VLCLibraryTableViewRef {
    /// Stable runtime identifier for the table view instance.
    pub id: u64,
    /// Optional AppKit interface/accessibility identifier string.
    pub identifier: String,
}

impl VLCLibraryTableViewRef {
    /// Creates a new table view reference with a numeric ID and identifier string.
    pub fn new(id: u64, identifier: impl Into<String>) -> Self {
        Self {
            id,
            identifier: identifier.into(),
        }
    }
}

impl fmt::Display for VLCLibraryTableViewRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.identifier.is_empty() {
            write!(f, "NSTableView(#{})", self.id)
        } else {
            write!(f, "NSTableView(#{}: {})", self.id, self.identifier)
        }
    }
}

/// Pure-Rust representation of the forward-declared `@class VLCLibraryRepresentedItem`
/// passed as a nullable parameter in `VLCLibraryGroupHeaderDelegate`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCLibraryRepresentedItem {
    /// Persistent media library identifier of the represented item.
    pub library_id: i64,
    /// Primary display title string (`displayString`).
    pub display_string: String,
    /// Secondary detail string (`detailString`).
    pub detail_string: String,
    /// Parent group classification discriminant (`VLCMediaLibraryParentGroupType`).
    pub parent_type: u32,
    /// Zero-based position in parent, or `-1` when unspecified (`NSNotFound`).
    pub position_in_parent: isize,
    /// Duration of the represented item in VLC ticks (`VLC_TICK_INVALID` if unknown).
    pub duration: VlcTick,
    /// Associated VLC metadata key/value fields.
    pub meta: VlcMeta,
}

impl VLCLibraryRepresentedItem {
    /// Creates a new [`VLCLibraryRepresentedItem`] with primary and detail strings.
    pub fn new(
        library_id: i64,
        display_string: impl Into<String>,
        detail_string: impl Into<String>,
    ) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            detail_string: detail_string.into(),
            parent_type: 0,
            position_in_parent: -1,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    /// Attaches a parent group type and position within the parent container.
    pub fn with_parent(mut self, parent_type: u32, position_in_parent: isize) -> Self {
        self.parent_type = parent_type;
        self.position_in_parent = position_in_parent;
        self
    }

    /// Attaches a duration in VLC ticks.
    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }
}

/// Resolved group header display state produced when handling a
/// `VLCLibraryGroupHeaderDelegate` update.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCLibraryGroupHeaderState {
    /// Optional represented item currently backing the header.
    pub represented_item: Option<VLCLibraryRepresentedItem>,
    /// Effective header title shown in the UI.
    pub title: String,
    /// Effective header detail text shown in the UI.
    pub detail: String,
    /// Last fallback title passed to the delegate.
    pub fallback_title: String,
    /// Last fallback detail passed to the delegate.
    pub fallback_detail: String,
}

impl VLCLibraryGroupHeaderState {
    /// Creates an empty group header state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Updates the header state using `represented_item` when provided, or falling
    /// back to `fallback_title` and `fallback_detail` when `represented_item` is `None`.
    pub fn apply_update(
        &mut self,
        represented_item: Option<&VLCLibraryRepresentedItem>,
        fallback_title: &str,
        fallback_detail: &str,
    ) {
        self.fallback_title.clear();
        self.fallback_title.push_str(fallback_title);
        self.fallback_detail.clear();
        self.fallback_detail.push_str(fallback_detail);

        match represented_item {
            Some(item) => {
                self.represented_item = Some(item.clone());
                self.title.clear();
                if item.display_string.is_empty() {
                    self.title.push_str(fallback_title);
                } else {
                    self.title.push_str(&item.display_string);
                }

                self.detail.clear();
                if item.detail_string.is_empty() {
                    self.detail.push_str(fallback_detail);
                } else {
                    self.detail.push_str(&item.detail_string);
                }
            }
            None => {
                self.represented_item = None;
                self.title.clear();
                self.title.push_str(fallback_title);
                self.detail.clear();
                self.detail.push_str(fallback_detail);
            }
        }
    }
}

/// Pure-Rust port of `@protocol VLCLibraryGroupHeaderDelegate <NSObject>`.
///
/// Mirrors the Objective-C protocol contract:
/// `updateHeaderForTableView:withRepresentedItem:fallbackTitle:fallbackDetail:`.
pub trait VLCLibraryGroupHeaderDelegate {
    /// Returns the Objective-C protocol name implemented by this delegate.
    fn protocol_name(&self) -> &'static str {
        PROTOCOL_NAME
    }

    /// Updates the group header associated with `table_view` using an optional
    /// `represented_item` and non-null `fallback_title` / `fallback_detail` strings.
    fn update_header_for_table_view(
        &mut self,
        table_view: &VLCLibraryTableViewRef,
        represented_item: Option<&VLCLibraryRepresentedItem>,
        fallback_title: &str,
        fallback_detail: &str,
    ) -> VlcResult<()>;
}

/// Stateful pure-Rust implementation of [`VLCLibraryGroupHeaderDelegate`] that tracks
/// registered target table views (by numeric ID) and maintains the resolved
/// [`VLCLibraryGroupHeaderState`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCLibraryGroupHeaderController {
    registered_table_ids: HashSet<u64>,
    last_table_view: Option<VLCLibraryTableViewRef>,
    header_state: VLCLibraryGroupHeaderState,
    update_count: u64,
}

impl VLCLibraryGroupHeaderController {
    /// Creates a controller that accepts updates from any table view unless
    /// specific table view IDs are registered via [`Self::register_table_view`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a table view ID so updates from unregistered table views are ignored,
    /// mirroring view-controller table-view ownership checks in VLC macOS library views.
    pub fn register_table_view(&mut self, table_view_id: u64) {
        self.registered_table_ids.insert(table_view_id);
    }

    /// Removes a previously registered table view ID.
    pub fn unregister_table_view(&mut self, table_view_id: u64) -> bool {
        self.registered_table_ids.remove(&table_view_id)
    }

    /// Returns whether `table_view` is accepted by this controller.
    pub fn accepts_table_view(&self, table_view: &VLCLibraryTableViewRef) -> bool {
        self.registered_table_ids.is_empty() || self.registered_table_ids.contains(&table_view.id)
    }

    /// Returns the most recently updated table view reference, if any.
    pub fn last_table_view(&self) -> Option<&VLCLibraryTableViewRef> {
        self.last_table_view.as_ref()
    }

    /// Returns the current resolved header state.
    pub fn header_state(&self) -> &VLCLibraryGroupHeaderState {
        &self.header_state
    }

    /// Returns the number of applied header updates.
    pub fn update_count(&self) -> u64 {
        self.update_count
    }
}

impl VLCLibraryGroupHeaderDelegate for VLCLibraryGroupHeaderController {
    fn update_header_for_table_view(
        &mut self,
        table_view: &VLCLibraryTableViewRef,
        represented_item: Option<&VLCLibraryRepresentedItem>,
        fallback_title: &str,
        fallback_detail: &str,
    ) -> VlcResult<()> {
        if table_view.id == 0 && table_view.identifier.is_empty() {
            return Err(VlcError::InvalidArg(format!(
                "table_view must have a non-zero id or identifier in {PROTOCOL_NAME}"
            )));
        }

        if !self.accepts_table_view(table_view) {
            return Ok(());
        }

        self.last_table_view = Some(table_view.clone());
        self.header_state
            .apply_update(represented_item, fallback_title, fallback_detail);
        self.update_count = self.update_count.saturating_add(1);
        Ok(())
    }
}

impl fmt::Display for VLCLibraryGroupHeaderController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{PROTOCOL_NAME}Controller(updates={}, title={:?}, detail={:?})",
            self.update_count, self.header_state.title, self.header_state.detail
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_provenance_constants() {
        assert_eq!(
            UPSTREAM_HEADER_PATH,
            "modules/gui/macosx/library/VLCLibraryGroupHeaderDelegate.h"
        );
        assert_eq!(PROTOCOL_NAME, "VLCLibraryGroupHeaderDelegate");
        let controller = VLCLibraryGroupHeaderController::new();
        assert_eq!(controller.protocol_name(), PROTOCOL_NAME);
    }

    #[test]
    fn update_header_with_represented_item_and_fallback() {
        let mut controller = VLCLibraryGroupHeaderController::new();
        let table = VLCLibraryTableViewRef::new(10, "VLCLibraryAudioGroupSelectionTableView");
        let item = VLCLibraryRepresentedItem::new(42, "Kind of Blue", "Miles Davis · 5 tracks")
            .with_parent(1, 0)
            .with_duration(vlc_tick_from_sec(2727));

        controller
            .update_header_for_table_view(&table, Some(&item), "Albums", "No selection")
            .expect("valid header update with item");

        assert_eq!(controller.update_count(), 1);
        assert_eq!(controller.last_table_view(), Some(&table));
        assert_eq!(controller.header_state().title, "Kind of Blue");
        assert_eq!(controller.header_state().detail, "Miles Davis · 5 tracks");
        assert_eq!(controller.header_state().represented_item.as_ref(), Some(&item));

        controller
            .update_header_for_table_view(&table, None, "Albums", "Select an album")
            .expect("valid fallback header update");

        assert_eq!(controller.update_count(), 2);
        assert_eq!(controller.header_state().represented_item, None);
        assert_eq!(controller.header_state().title, "Albums");
        assert_eq!(controller.header_state().detail, "Select an album");
    }

    #[test]
    fn registered_table_filter_ignores_unrelated_tables_and_rejects_empty_ref() {
        let mut controller = VLCLibraryGroupHeaderController::new();
        controller.register_table_view(7);

        let accepted = VLCLibraryTableViewRef::new(7, "DetailTableView");
        let ignored = VLCLibraryTableViewRef::new(99, "OtherTableView");
        let invalid = VLCLibraryTableViewRef::default();

        controller
            .update_header_for_table_view(&ignored, None, "Ignored", "Ignored Detail")
            .expect("unregistered table should be safely ignored");
        assert_eq!(controller.update_count(), 0);

        controller
            .update_header_for_table_view(&accepted, None, "Playlists", "3 items")
            .expect("registered table should update");
        assert_eq!(controller.update_count(), 1);
        assert_eq!(controller.header_state().title, "Playlists");

        let err = controller
            .update_header_for_table_view(&invalid, None, "Fallback", "Detail")
            .expect_err("empty table ref must fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
