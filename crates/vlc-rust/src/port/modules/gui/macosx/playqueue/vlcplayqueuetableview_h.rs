//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/playqueue/VLCPlayQueueTableView.h`
//!
//! Upstream source: `modules/gui/macosx/playqueue/VLCPlayQueueTableView.h`
//! Copyright (C) 2003-2019 VLC authors and VideoLAN
//! Authors: Derk-Jan Hartman <hartman at videolan dot org>
//!          Benjamin Pracht <bigben at videolan dot org>
//!          Felix Paul Kühne <fkuehne at videolan dot org>
//!          David Fuhrmann <dfuhrmann # videolan.org>
//! License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//! compatible with VLC's `LGPL-2.1-or-later` / `GPL-2.0-or-later` licensing.

use std::collections::BTreeSet;

#[allow(unused_imports)]
use crate::prelude::*;

/// AppKit `NSBackspaceCharacter` (`0x0008`).
pub const NS_BACKSPACE_CHARACTER: u16 = 0x0008;
/// AppKit `NSDeleteCharacter` (`0x007f`).
pub const NS_DELETE_CHARACTER: u16 = 0x007F;
/// AppKit `NSEnterCharacter` (`0x0003`).
pub const NS_ENTER_CHARACTER: u16 = 0x0003;
/// AppKit `NSCarriageReturnCharacter` (`0x000d`).
pub const NS_CARRIAGE_RETURN_CHARACTER: u16 = 0x000D;
/// AppKit `NSDeleteFunctionKey` (`0xf728`).
pub const NS_DELETE_FUNCTION_KEY: u16 = 0xF728;
/// AppKit `NSDeleteCharFunctionKey` (`0xf73e`).
pub const NS_DELETE_CHAR_FUNCTION_KEY: u16 = 0xF73E;

/// Context menu target kind dispatched by `VLCPlayQueueTableView` when
/// resolving a right-click (`menuForEvent:`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlayQueueContextMenuTarget {
    /// Context menu opened over a concrete play-queue row.
    Row,
    /// Context menu opened over empty table background (`row == -1`).
    #[default]
    Background,
}

/// Logical action produced by `VLCPlayQueueTableView` key handling (`keyDown:`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PlayQueueTableKeyAction {
    /// Delete/backspace removes the currently selected row indices.
    RemoveSelected(BTreeSet<usize>),
    /// Enter/return plays the primary selected item index, if any.
    PlayItem(Option<usize>),
    /// Any unhandled key character is forwarded to `NSTableView` (`[super keyDown:event]`).
    ForwardToSuper(Option<u16>),
}

/// Pure-Rust base state model for Cocoa's `NSTableView` superclass.
#[derive(Debug, Clone, PartialEq)]
pub struct NsTableViewState {
    pub row_count: usize,
    pub row_height: f64,
    pub selected_rows: BTreeSet<usize>,
    pub selected_row: Option<usize>,
    pub is_first_responder: bool,
    pub needs_display: bool,
}

impl Default for NsTableViewState {
    fn default() -> Self {
        Self {
            row_count: 0,
            row_height: 17.0,
            selected_rows: BTreeSet::new(),
            selected_row: None,
            is_first_responder: false,
            needs_display: false,
        }
    }
}

impl NsTableViewState {
    /// Creates an `NSTableView` state with the given row count and row height.
    pub fn new(row_count: usize, row_height: f64) -> VlcResult<Self> {
        if !row_height.is_finite() || row_height <= 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "row_height must be positive and finite, got {row_height}"
            )));
        }
        Ok(Self {
            row_count,
            row_height,
            ..Self::default()
        })
    }

    /// Mirrors `-[NSTableView rowAtPoint:]` using view-local vertical offset `y`.
    /// Returns `None` (`-1` in AppKit) when `y` is outside `[0, row_count * row_height)`.
    pub fn row_at_point(&self, y: f64) -> Option<usize> {
        if !y.is_finite() || y < 0.0 || self.row_height <= 0.0 || !self.row_height.is_finite() {
            return None;
        }
        let idx = (y / self.row_height).floor() as usize;
        if idx < self.row_count {
            Some(idx)
        } else {
            None
        }
    }

    /// Mirrors `-[NSTableView selectRowIndexes:byExtendingSelection:]`.
    pub fn select_row_indexes<I>(&mut self, indexes: I, extending: bool)
    where
        I: IntoIterator<Item = usize>,
    {
        if !extending {
            self.selected_rows.clear();
            self.selected_row = None;
        }
        for idx in indexes {
            if idx < self.row_count {
                self.selected_rows.insert(idx);
                self.selected_row = Some(idx);
            }
        }
    }

    /// Updates `row_count` and prunes any out-of-range row selections.
    pub fn set_row_count(&mut self, row_count: usize) {
        self.row_count = row_count;
        self.selected_rows.retain(|&idx| idx < row_count);
        if let Some(sel) = self.selected_row {
            if sel >= row_count {
                self.selected_row = self.selected_rows.iter().next_back().copied();
            }
        }
    }

    /// Mirrors `-[NSView setNeedsDisplay:]`.
    pub fn set_needs_display(&mut self, needs_display: bool) {
        self.needs_display = needs_display;
    }
}

/// Pure-Rust port of `@interface VLCPlayQueueTableView : NSTableView`
/// declared in `modules/gui/macosx/playqueue/VLCPlayQueueTableView.h`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VLCPlayQueueTableView {
    table_view: NsTableViewState,
    last_context_menu_target: Option<PlayQueueContextMenuTarget>,
    has_menu_controller: bool,
}

impl VLCPlayQueueTableView {
    /// Creates a new `VLCPlayQueueTableView` with default `NSTableView` state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a `VLCPlayQueueTableView` configured with `row_count` rows of height `row_height`.
    pub fn with_rows(row_count: usize, row_height: f64) -> VlcResult<Self> {
        Ok(Self {
            table_view: NsTableViewState::new(row_count, row_height)?,
            last_context_menu_target: None,
            has_menu_controller: false,
        })
    }

    /// Returns a shared reference to the underlying `NSTableView` state.
    pub fn table_view(&self) -> &NsTableViewState {
        &self.table_view
    }

    /// Returns a mutable reference to the underlying `NSTableView` state.
    pub fn table_view_mut(&mut self) -> &mut NsTableViewState {
        &mut self.table_view
    }

    /// Returns whether the lazy `VLCPlayQueueMenuController` has been initialized.
    pub fn has_menu_controller(&self) -> bool {
        self.has_menu_controller
    }

    /// Returns the most recent context menu target resolved by `prepare_menu_for_point`.
    pub fn last_context_menu_target(&self) -> Option<PlayQueueContextMenuTarget> {
        self.last_context_menu_target
    }

    /// Mirrors `- (BOOL)acceptsFirstResponder`.
    pub const fn accepts_first_responder(&self) -> bool {
        true
    }

    /// Mirrors `- (BOOL)becomeFirstResponder`.
    pub fn become_first_responder(&mut self) -> bool {
        self.table_view.is_first_responder = true;
        self.table_view.set_needs_display(true);
        true
    }

    /// Mirrors `- (BOOL)resignFirstResponder`.
    pub fn resign_first_responder(&mut self) -> bool {
        self.table_view.is_first_responder = false;
        self.table_view.set_needs_display(true);
        true
    }

    /// Mirrors `- (NSMenu *)menuForEvent:(NSEvent *)event` row hit-testing and
    /// selection update semantics.
    pub fn prepare_menu_for_point(&mut self, y_in_view: f64) -> PlayQueueContextMenuTarget {
        self.has_menu_controller = true;
        let row = self.table_view.row_at_point(y_in_view);
        if let Some(row_idx) = row {
            if !self.table_view.selected_rows.contains(&row_idx) {
                self.table_view.select_row_indexes([row_idx], false);
            }
        }
        let target = match row {
            Some(_) => PlayQueueContextMenuTarget::Row,
            None => PlayQueueContextMenuTarget::Background,
        };
        self.last_context_menu_target = Some(target);
        target
    }

    /// Mirrors `- (void)keyDown:(NSEvent *)event` key dispatch evaluation.
    pub fn evaluate_key_down(&self, characters: &str) -> PlayQueueTableKeyAction {
        let key = characters.encode_utf16().next();
        match key {
            Some(
                NS_DELETE_CHARACTER
                | NS_DELETE_FUNCTION_KEY
                | NS_DELETE_CHAR_FUNCTION_KEY
                | NS_BACKSPACE_CHARACTER,
            ) => PlayQueueTableKeyAction::RemoveSelected(self.table_view.selected_rows.clone()),
            Some(NS_ENTER_CHARACTER | NS_CARRIAGE_RETURN_CHARACTER) => {
                PlayQueueTableKeyAction::PlayItem(self.table_view.selected_row)
            }
            other => PlayQueueTableKeyAction::ForwardToSuper(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_responder_transitions_trigger_redraw() {
        let mut view = VLCPlayQueueTableView::new();
        assert!(view.accepts_first_responder());
        assert!(!view.table_view().is_first_responder);
        assert!(!view.table_view().needs_display);

        assert!(view.become_first_responder());
        assert!(view.table_view().is_first_responder);
        assert!(view.table_view().needs_display);

        view.table_view_mut().set_needs_display(false);
        assert!(view.resign_first_responder());
        assert!(!view.table_view().is_first_responder);
        assert!(view.table_view().needs_display);
    }

    #[test]
    fn prepare_menu_for_point_selects_unselected_row_or_targets_background() {
        let mut view = VLCPlayQueueTableView::with_rows(5, 20.0).expect("valid table");
        view.table_view_mut().select_row_indexes([0, 1], false);

        // Right-clicking an unselected row replaces selection and targets Row.
        let target_row = view.prepare_menu_for_point(65.0);
        assert_eq!(target_row, PlayQueueContextMenuTarget::Row);
        assert!(view.has_menu_controller());
        assert_eq!(view.table_view().selected_rows, BTreeSet::from([3]));
        assert_eq!(view.table_view().selected_row, Some(3));

        // Right-clicking outside row bounds keeps selection and targets Background.
        let target_bg = view.prepare_menu_for_point(120.0);
        assert_eq!(target_bg, PlayQueueContextMenuTarget::Background);
        assert_eq!(
            view.last_context_menu_target(),
            Some(PlayQueueContextMenuTarget::Background)
        );
        assert_eq!(view.table_view().selected_rows, BTreeSet::from([3]));
    }

    #[test]
    fn evaluate_key_down_handles_delete_enter_and_forwarding() {
        let mut view = VLCPlayQueueTableView::with_rows(4, 24.0).expect("valid table");
        view.table_view_mut().select_row_indexes([1, 2], false);

        assert_eq!(
            view.evaluate_key_down("\u{007f}"),
            PlayQueueTableKeyAction::RemoveSelected(BTreeSet::from([1, 2]))
        );
        assert_eq!(
            view.evaluate_key_down("\u{F728}"),
            PlayQueueTableKeyAction::RemoveSelected(BTreeSet::from([1, 2]))
        );
        assert_eq!(
            view.evaluate_key_down("\r"),
            PlayQueueTableKeyAction::PlayItem(Some(2))
        );
        assert_eq!(
            view.evaluate_key_down(" "),
            PlayQueueTableKeyAction::ForwardToSuper(Some(b' ' as u16))
        );
        assert_eq!(
            view.evaluate_key_down(""),
            PlayQueueTableKeyAction::ForwardToSuper(None)
        );
    }

    #[test]
    fn row_count_validation_and_selection_pruning() {
        assert!(VLCPlayQueueTableView::with_rows(3, 0.0).is_err());
        assert!(VLCPlayQueueTableView::with_rows(3, f64::NAN).is_err());

        let mut view = VLCPlayQueueTableView::with_rows(4, 18.0).expect("valid table");
        view.table_view_mut().select_row_indexes([1, 3], false);
        view.table_view_mut().set_row_count(2);
        assert_eq!(view.table_view().selected_rows, BTreeSet::from([1]));
        assert_eq!(view.table_view().selected_row, Some(1));
    }
}
