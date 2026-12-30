//! Pure-Rust port of `videolan/vlc` source file
//! `modules/gui/macosx/panels/bookmarks/VLCBookmarksTableViewDelegate.m`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra `<developer@claudiocambra.com>`
//! - License: GPL-2.0-or-later (GNU General Public License v2 or later) /
//!   LGPL-2.1-or-later provenance for associated VLC core headers.
//!
//! Implements `VLCBookmarksTableViewDelegate`, which holds a reference to its
//! parent `VLCBookmarksWindowController` and updates row-dependent bookmark
//! window buttons whenever `tableViewSelectionDidChange:` fires.

#![allow(dead_code)]

use std::fmt;

use crate::prelude::*;

/// AppKit `NSTableView` sentinel value indicating that no row is selected.
pub const NS_TABLE_VIEW_NO_SELECTION: isize = -1;

/// Notification name delivered when an `NSTableView` selection changes.
pub const NS_TABLE_VIEW_SELECTION_DID_CHANGE_NOTIFICATION: &str =
    "NSTableViewSelectionDidChangeNotification";

/// Controller interface expected by [`VlcBookmarksTableViewDelegate`], mirroring
/// `-[VLCBookmarksWindowController toggleRowDependentButtonsEnabled:]`.
pub trait BookmarksWindowController {
    /// Enables or disables bookmark window buttons that depend on a selected row
    /// (e.g. remove / edit bookmark actions).
    fn toggle_row_dependent_buttons_enabled(&mut self, enabled: bool);
}

/// Pure-Rust model of `VLCBookmarksWindowController` tracking row-dependent
/// button state updated by [`VlcBookmarksTableViewDelegate`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcBookmarksWindowController {
    /// Whether row-dependent bookmark window buttons are currently enabled.
    pub row_dependent_buttons_enabled: bool,
    /// Number of times `toggleRowDependentButtonsEnabled:` has been invoked.
    pub toggle_count: usize,
}

impl VlcBookmarksWindowController {
    /// Creates a new controller state with row-dependent buttons initially disabled.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new controller state with an explicit initial button state.
    pub fn with_buttons_enabled(enabled: bool) -> Self {
        Self {
            row_dependent_buttons_enabled: enabled,
            toggle_count: 0,
        }
    }
}

impl BookmarksWindowController for VlcBookmarksWindowController {
    fn toggle_row_dependent_buttons_enabled(&mut self, enabled: bool) {
        self.row_dependent_buttons_enabled = enabled;
        self.toggle_count = self.toggle_count.saturating_add(1);
    }
}

/// Minimal pure-Rust representation of AppKit's `NSTableView` selection state
/// inspected in `tableViewSelectionDidChange:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsTableView {
    /// Mirrors `NSTableView.selectedRow` (`-1` when no row is selected).
    pub selected_row: isize,
}

impl Default for NsTableView {
    fn default() -> Self {
        Self {
            selected_row: NS_TABLE_VIEW_NO_SELECTION,
        }
    }
}

impl NsTableView {
    /// Creates a table view with no row selected (`selected_row = -1`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a table view with the given `selected_row` value.
    pub fn with_selected_row(selected_row: isize) -> Self {
        Self { selected_row }
    }

    /// Returns the currently selected row index (`-1` if none).
    pub const fn selected_row(&self) -> isize {
        self.selected_row
    }

    /// Sets the selected row index (`-1` clears selection).
    pub fn set_selected_row(&mut self, selected_row: isize) {
        self.selected_row = selected_row;
    }

    /// Clears the current row selection (`selected_row = -1`).
    pub fn clear_selection(&mut self) {
        self.selected_row = NS_TABLE_VIEW_NO_SELECTION;
    }

    /// Returns `true` when `selected_row >= 0`, matching upstream's check:
    /// `const BOOL enableRowDependentBookmarkWindowButtons = tableView.selectedRow >= 0;`.
    pub const fn has_selected_row(&self) -> bool {
        self.selected_row >= 0
    }
}

/// Minimal pure-Rust representation of `NSNotification` carrying an optional
/// sender `object`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsNotification<T> {
    /// Notification name (e.g. [`NS_TABLE_VIEW_SELECTION_DID_CHANGE_NOTIFICATION`]).
    pub name: String,
    /// Optional notification object (`notification.object` in Objective-C).
    pub object: Option<T>,
}

impl<T> NsNotification<T> {
    /// Constructs a notification with the given name and optional object.
    pub fn new(name: impl Into<String>, object: Option<T>) -> Self {
        Self {
            name: name.into(),
            object,
        }
    }
}

impl NsNotification<NsTableView> {
    /// Constructs an `NSTableViewSelectionDidChangeNotification` for `table_view`.
    pub fn selection_did_change(table_view: Option<NsTableView>) -> Self {
        Self::new(NS_TABLE_VIEW_SELECTION_DID_CHANGE_NOTIFICATION, table_view)
    }
}

/// Pure-Rust port of the Cocoa `<NSTableViewDelegate>` method implemented by
/// `VLCBookmarksTableViewDelegate`.
pub trait NsTableViewDelegate {
    /// Mirrors `- (void)tableViewSelectionDidChange:(NSNotification *)notification;`.
    ///
    /// Enforces the upstream `NSParameterAssert(notification)` and
    /// `NSParameterAssert(tableView)` preconditions by returning
    /// `Err(VlcError::InvalidArg(_))` if either is missing, and returns the
    /// computed `enableRowDependentBookmarkWindowButtons` flag on success.
    fn table_view_selection_did_change(
        &mut self,
        notification: Option<&NsNotification<NsTableView>>,
    ) -> VlcResult<bool>;
}

/// Pure-Rust implementation of `VLCBookmarksTableViewDelegate`.
///
/// Mirrors the private `_parentController` ivar and the methods
/// `initWithBookmarksWindowController:` and `tableViewSelectionDidChange:`.
#[derive(Clone, PartialEq, Eq)]
pub struct VlcBookmarksTableViewDelegate<C = VlcBookmarksWindowController> {
    parent_controller: C,
}

impl<C> fmt::Debug for VlcBookmarksTableViewDelegate<C>
where
    C: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcBookmarksTableViewDelegate")
            .field("parent_controller", &self.parent_controller)
            .finish()
    }
}

impl<C> VlcBookmarksTableViewDelegate<C> {
    /// Mirrors `- (instancetype)initWithBookmarksWindowController:(VLCBookmarksWindowController *)controller;`.
    pub fn init_with_bookmarks_window_controller(controller: C) -> Self {
        Self {
            parent_controller: controller,
        }
    }

    /// Fallible constructor enforcing a non-null controller argument.
    pub fn try_init_with_bookmarks_window_controller(controller: Option<C>) -> VlcResult<Self> {
        match controller {
            Some(c) => Ok(Self::init_with_bookmarks_window_controller(c)),
            None => Err(VlcError::InvalidArg(String::from(
                "VLCBookmarksWindowController must not be nil",
            ))),
        }
    }

    /// Returns a shared reference to the parent controller (`_parentController`).
    pub fn parent_controller(&self) -> &C {
        &self.parent_controller
    }

    /// Returns a mutable reference to the parent controller (`_parentController`).
    pub fn parent_controller_mut(&mut self) -> &mut C {
        &mut self.parent_controller
    }

    /// Consumes the delegate and returns the wrapped parent controller.
    pub fn into_parent_controller(self) -> C {
        self.parent_controller
    }

    /// Computes `enableRowDependentBookmarkWindowButtons` from `selected_row`.
    pub const fn should_enable_row_dependent_buttons(selected_row: isize) -> bool {
        selected_row >= 0
    }
}

impl<C> NsTableViewDelegate for VlcBookmarksTableViewDelegate<C>
where
    C: BookmarksWindowController,
{
    fn table_view_selection_did_change(
        &mut self,
        notification: Option<&NsNotification<NsTableView>>,
    ) -> VlcResult<bool> {
        let notification = notification.ok_or_else(|| {
            VlcError::InvalidArg(String::from("notification must not be nil"))
        })?;
        let table_view = notification.object.as_ref().ok_or_else(|| {
            VlcError::InvalidArg(String::from("notification.object (NSTableView) must not be nil"))
        })?;

        let enable_row_dependent_bookmark_window_buttons = table_view.selected_row >= 0;
        self.parent_controller
            .toggle_row_dependent_buttons_enabled(enable_row_dependent_bookmark_window_buttons);

        Ok(enable_row_dependent_bookmark_window_buttons)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_did_change_enables_buttons_for_non_negative_row_and_disables_for_none() {
        let controller = VlcBookmarksWindowController::new();
        let mut delegate =
            VlcBookmarksTableViewDelegate::init_with_bookmarks_window_controller(controller);

        let selected_zero = NsNotification::selection_did_change(Some(NsTableView::with_selected_row(0)));
        assert_eq!(
            delegate.table_view_selection_did_change(Some(&selected_zero)),
            Ok(true)
        );
        assert!(delegate.parent_controller().row_dependent_buttons_enabled);
        assert_eq!(delegate.parent_controller().toggle_count, 1);

        let selected_later = NsNotification::selection_did_change(Some(NsTableView::with_selected_row(4)));
        assert_eq!(
            delegate.table_view_selection_did_change(Some(&selected_later)),
            Ok(true)
        );
        assert!(delegate.parent_controller().row_dependent_buttons_enabled);
        assert_eq!(delegate.parent_controller().toggle_count, 2);

        let deselected = NsNotification::selection_did_change(Some(NsTableView::new()));
        assert_eq!(deselected.object.as_ref().map(|t| t.selected_row()), Some(-1));
        assert_eq!(
            delegate.table_view_selection_did_change(Some(&deselected)),
            Ok(false)
        );
        assert!(!delegate.parent_controller().row_dependent_buttons_enabled);
        assert_eq!(delegate.parent_controller().toggle_count, 3);
    }

    #[test]
    fn selection_did_change_enforces_parameter_assert_preconditions() {
        let controller = VlcBookmarksWindowController::with_buttons_enabled(true);
        let mut delegate =
            VlcBookmarksTableViewDelegate::init_with_bookmarks_window_controller(controller);

        let err_missing_notif = delegate.table_view_selection_did_change(None);
        assert!(matches!(err_missing_notif, Err(VlcError::InvalidArg(_))));
        assert!(delegate.parent_controller().row_dependent_buttons_enabled);
        assert_eq!(delegate.parent_controller().toggle_count, 0);

        let missing_object = NsNotification::selection_did_change(None);
        let err_missing_table = delegate.table_view_selection_did_change(Some(&missing_object));
        assert!(matches!(err_missing_table, Err(VlcError::InvalidArg(_))));
        assert!(delegate.parent_controller().row_dependent_buttons_enabled);
        assert_eq!(delegate.parent_controller().toggle_count, 0);
    }

    #[test]
    fn fallible_init_rejects_none_controller() {
        let res: VlcResult<VlcBookmarksTableViewDelegate> =
            VlcBookmarksTableViewDelegate::try_init_with_bookmarks_window_controller(None);
        assert!(matches!(res, Err(VlcError::InvalidArg(_))));

        let ok_res = VlcBookmarksTableViewDelegate::try_init_with_bookmarks_window_controller(Some(
            VlcBookmarksWindowController::new(),
        ));
        assert!(ok_res.is_ok());
    }
}
