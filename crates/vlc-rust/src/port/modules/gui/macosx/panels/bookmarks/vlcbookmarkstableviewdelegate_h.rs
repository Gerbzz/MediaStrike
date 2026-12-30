//! Pure-Rust port of `videolan/vlc` header
//! `modules/gui/macosx/panels/bookmarks/VLCBookmarksTableViewDelegate.h`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (GNU General Public License v2 or later)
//!
//! Declares the pure-Rust interface corresponding to the macOS Cocoa
//! `VLCBookmarksTableViewDelegate` (`NSObject <NSTableViewDelegate>`) and the
//! forward-declared `VLCBookmarksWindowController` contract.

#![allow(dead_code)]

use std::fmt;

use crate::prelude::*;

/// Forward-declared controller abstraction mirroring `@class VLCBookmarksWindowController`.
///
/// Implementations receive table selection notifications and manage bookmark
/// row state without depending on Cocoa/AppKit or sibling unported modules.
pub trait BookmarksWindowController {
    /// Called when the bookmarks table view selection has changed.
    fn bookmarks_selection_did_change(&mut self, selected_row: Option<usize>);

    /// Returns whether the bookmark row at `row` is eligible to be selected.
    fn should_select_bookmark_row(&self, row: usize) -> bool {
        let _ = row;
        true
    }
}

/// Pure-Rust representation of the forward-declared `VLCBookmarksWindowController`
/// class referenced in `VLCBookmarksTableViewDelegate.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcBookmarksWindowController {
    /// Optional identifier or window title associated with the controller.
    pub identifier: String,
    /// Number of bookmark entries currently managed by the window controller.
    pub bookmark_count: usize,
    /// Currently selected row index in the bookmarks table, if any.
    pub selected_row: Option<usize>,
    /// Timestamp (`vlc_tick_t`) of the active bookmark selection, if known.
    pub selected_timestamp: VlcTick,
    /// Count of selection-change notifications observed by this controller.
    pub selection_change_count: usize,
}

impl Default for VlcBookmarksWindowController {
    fn default() -> Self {
        Self {
            identifier: String::from("VLCBookmarksWindowController"),
            bookmark_count: 0,
            selected_row: None,
            selected_timestamp: VLC_TICK_INVALID,
            selection_change_count: 0,
        }
    }
}

impl VlcBookmarksWindowController {
    /// Creates a new controller handle with the given identifier and bookmark count.
    pub fn new(identifier: impl Into<String>, bookmark_count: usize) -> Self {
        Self {
            identifier: identifier.into(),
            bookmark_count,
            selected_row: None,
            selected_timestamp: VLC_TICK_INVALID,
            selection_change_count: 0,
        }
    }

    /// Updates the managed bookmark count and clears an out-of-bounds selection.
    pub fn set_bookmark_count(&mut self, count: usize) {
        self.bookmark_count = count;
        if let Some(row) = self.selected_row {
            if row >= count {
                self.selected_row = None;
                self.selected_timestamp = VLC_TICK_INVALID;
            }
        }
    }
}

impl BookmarksWindowController for VlcBookmarksWindowController {
    fn bookmarks_selection_did_change(&mut self, selected_row: Option<usize>) {
        self.selected_row = selected_row.filter(|&row| row < self.bookmark_count);
        if self.selected_row.is_none() {
            self.selected_timestamp = VLC_TICK_INVALID;
        }
        self.selection_change_count = self.selection_change_count.saturating_add(1);
    }

    fn should_select_bookmark_row(&self, row: usize) -> bool {
        row < self.bookmark_count
    }
}

/// Pure-Rust interface mirroring Cocoa's `<NSTableViewDelegate>` protocol
/// surface used by `VLCBookmarksTableViewDelegate`.
pub trait NsTableViewDelegate {
    /// Mirrors `tableViewSelectionDidChange:` notification handling.
    fn table_view_selection_did_change(&mut self, selected_row: Option<usize>);

    /// Mirrors `tableView:shouldSelectRow:` delegate query.
    fn table_view_should_select_row(&self, row: usize) -> bool;

    /// Mirrors `tableViewSelectionIsChanging:` notification handling.
    fn table_view_selection_is_changing(&mut self, pending_row: Option<usize>) {
        let _ = pending_row;
    }
}

/// Pure-Rust port of `@interface VLCBookmarksTableViewDelegate : NSObject <NSTableViewDelegate>`.
#[derive(Clone, PartialEq, Eq)]
pub struct VlcBookmarksTableViewDelegate<C = VlcBookmarksWindowController> {
    controller: C,
    last_notified_row: Option<usize>,
}

impl<C> fmt::Debug for VlcBookmarksTableViewDelegate<C>
where
    C: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcBookmarksTableViewDelegate")
            .field("controller", &self.controller)
            .field("last_notified_row", &self.last_notified_row)
            .finish()
    }
}

impl<C> VlcBookmarksTableViewDelegate<C> {
    /// Mirrors `- (instancetype)initWithBookmarksWindowController:(VLCBookmarksWindowController *)controller;`.
    ///
    /// Note: The Objective-C header sits inside `NS_ASSUME_NONNULL_BEGIN` /
    /// `NS_ASSUME_NONNULL_END`, so a non-null controller is required.
    pub fn init_with_bookmarks_window_controller(controller: C) -> Self {
        Self {
            controller,
            last_notified_row: None,
        }
    }

    /// Fallible constructor enforcing the `NS_ASSUME_NONNULL_BEGIN` non-null contract
    /// when receiving an optional controller reference.
    pub fn try_init_with_bookmarks_window_controller(controller: Option<C>) -> VlcResult<Self> {
        match controller {
            Some(ctrl) => Ok(Self::init_with_bookmarks_window_controller(ctrl)),
            None => Err(VlcError::InvalidArg(String::from(
                "VLCBookmarksWindowController must not be null",
            ))),
        }
    }

    /// Returns a shared reference to the bound `VLCBookmarksWindowController`.
    pub fn controller(&self) -> &C {
        &self.controller
    }

    /// Returns a mutable reference to the bound `VLCBookmarksWindowController`.
    pub fn controller_mut(&mut self) -> &mut C {
        &mut self.controller
    }

    /// Returns the most recent row index delivered via selection notification.
    pub fn last_notified_row(&self) -> Option<usize> {
        self.last_notified_row
    }

    /// Consumes the delegate and returns the inner controller.
    pub fn into_controller(self) -> C {
        self.controller
    }
}

impl<C> NsTableViewDelegate for VlcBookmarksTableViewDelegate<C>
where
    C: BookmarksWindowController,
{
    fn table_view_selection_did_change(&mut self, selected_row: Option<usize>) {
        self.last_notified_row = selected_row;
        self.controller.bookmarks_selection_did_change(selected_row);
    }

    fn table_view_should_select_row(&self, row: usize) -> bool {
        self.controller.should_select_bookmark_row(row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_with_controller_requires_non_null_and_preserves_state() {
        let missing: Option<VlcBookmarksWindowController> = None;
        let err = VlcBookmarksTableViewDelegate::try_init_with_bookmarks_window_controller(missing)
            .expect_err("null controller must fail non-null contract");
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let controller = VlcBookmarksWindowController::new("bookmarks-panel", 3);
        let delegate = VlcBookmarksTableViewDelegate::init_with_bookmarks_window_controller(controller);
        assert_eq!(delegate.controller().identifier, "bookmarks-panel");
        assert_eq!(delegate.controller().bookmark_count, 3);
        assert_eq!(delegate.controller().selected_row, None);
        assert_eq!(delegate.controller().selected_timestamp, VLC_TICK_INVALID);
        assert_eq!(delegate.last_notified_row(), None);
    }

    #[test]
    fn delegate_forwards_selection_checks_and_notifications() {
        let controller = VlcBookmarksWindowController::new("bookmarks-panel", 2);
        let mut delegate =
            VlcBookmarksTableViewDelegate::init_with_bookmarks_window_controller(controller);

        assert!(delegate.table_view_should_select_row(0));
        assert!(delegate.table_view_should_select_row(1));
        assert!(!delegate.table_view_should_select_row(2));

        delegate.table_view_selection_did_change(Some(1));
        assert_eq!(delegate.last_notified_row(), Some(1));
        assert_eq!(delegate.controller().selected_row, Some(1));
        assert_eq!(delegate.controller().selection_change_count, 1);

        delegate.table_view_selection_did_change(Some(5));
        assert_eq!(delegate.last_notified_row(), Some(5));
        assert_eq!(delegate.controller().selected_row, None);
        assert_eq!(delegate.controller().selection_change_count, 2);
    }

    #[test]
    fn shrinking_bookmark_count_clears_out_of_bounds_selection() {
        let mut controller = VlcBookmarksWindowController::new("bookmarks-panel", 4);
        controller.selected_timestamp = vlc_tick_from_sec(12);
        let mut delegate =
            VlcBookmarksTableViewDelegate::init_with_bookmarks_window_controller(controller);

        delegate.table_view_selection_did_change(Some(3));
        assert_eq!(delegate.controller().selected_row, Some(3));

        delegate.controller_mut().set_bookmark_count(2);
        assert_eq!(delegate.controller().selected_row, None);
        assert_eq!(delegate.controller().selected_timestamp, VLC_TICK_INVALID);
    }
}
