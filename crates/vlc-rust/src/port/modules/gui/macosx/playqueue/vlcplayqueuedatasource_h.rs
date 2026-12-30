//! Pure-Rust port of `modules/gui/macosx/playqueue/VLCPlayQueueDataSource.h`
//! from `videolan/vlc` (macOS X interface module).
//!
//! Upstream copyright & license:
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Author: Felix Paul Kühne
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! compatible with VLC's LGPL-2.1-or-later / GPL-2.0-or-later provenance.

use std::fmt;

use crate::prelude::{VlcError, VlcResult};

/// Sentinel value representing no selected row in an AppKit `NSTableView` (`NSInteger -1`).
pub const VLC_NO_SELECTION: isize = -1;

/// Default reuse identifier for play-queue table cell views.
pub const VLC_PLAY_QUEUE_CELL_IDENTIFIER: &str = "VLCPlayQueueCellIdentifier";

/// Drop target positioning mode (`NSTableViewDropOperation`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TableViewDropOperation {
    /// Drop onto the target row itself.
    On,
    /// Drop above (between) rows at the proposed index.
    Above,
}

/// Drag-and-drop operation kind (`NSDragOperation`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DragOperation {
    None,
    Copy,
    Move,
}

/// Row swipe action edge (`NSTableRowActionEdge`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TableRowActionEdge {
    Leading,
    Trailing,
}

/// Half-open index range `(index, count)` corresponding to `NSRange`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlayQueueRange {
    pub index: usize,
    pub count: usize,
}

impl PlayQueueRange {
    pub const fn new(index: usize, count: usize) -> Self {
        Self { index, count }
    }

    pub const fn end(&self) -> Option<usize> {
        self.index.checked_add(self.count)
    }
}

/// Normalized drop target computed by `validate_drop`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ValidatedDrop {
    pub row: isize,
    pub drop_operation: TableViewDropOperation,
    pub drag_operation: DragOperation,
}

/// Abstraction over the forward-declared `@class VLCPlayQueueController`.
pub trait PlayQueueController {
    /// Total number of items currently in the play queue model.
    fn number_of_play_queue_items(&self) -> usize;

    /// Zero-based index of the currently active play-queue item, if any.
    fn current_play_queue_index(&self) -> Option<usize>;

    /// Returns the unique item identifier at `row`, if present.
    fn item_unique_id_at(&self, row: usize) -> Option<i64>;

    /// Moves the item identified by `unique_id` to `position`.
    fn move_item_with_id(&mut self, unique_id: i64, position: usize) -> VlcResult<()>;

    /// Removes the items at the specified indices.
    fn remove_items_at_indices(&mut self, indices: &[usize]) -> VlcResult<()>;
}

/// Pure-Rust equivalent of AppKit's `NSTableViewDataSource` contract used by
/// `VLCPlayQueueDataSource`.
pub trait TableViewDataSource {
    /// Returns the number of rows managed for the table view.
    fn number_of_rows(&self) -> usize;

    /// Validates and normalizes a proposed drag-and-drop target row and operation.
    fn validate_drop(
        &self,
        proposed_row: isize,
        proposed_drop_operation: TableViewDropOperation,
    ) -> ValidatedDrop;

    /// Accepts a drop containing an internal play-queue item unique ID at `row`.
    fn accept_internal_drop(
        &mut self,
        unique_id: i64,
        row: isize,
        drop_operation: TableViewDropOperation,
    ) -> VlcResult<bool>;
}

/// Pure-Rust equivalent of AppKit's `NSTableViewDelegate` contract used by
/// `VLCPlayQueueDataSource`.
pub trait TableViewDelegate {
    /// Returns whether `row` represents the currently playing queue item.
    fn is_current_play_queue_row(&self, row: usize) -> bool;

    /// Returns whether trailing swipe-to-remove action is available for `row`.
    fn supports_trailing_remove_action(&self, row: usize) -> bool;
}

/// Pure-Rust port of `@interface VLCPlayQueueDataSource : NSObject <NSTableViewDataSource, NSTableViewDelegate>`.
pub struct VlcPlayQueueDataSource {
    controller: Option<Box<dyn PlayQueueController>>,
    selected_row: isize,
    cached_row_count: usize,
    drag_drop_hidden: bool,
    reload_count: usize,
    last_inserted_range: Option<PlayQueueRange>,
    last_updated_range: Option<PlayQueueRange>,
    visible_scroll_row: Option<usize>,
}

impl Default for VlcPlayQueueDataSource {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VlcPlayQueueDataSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcPlayQueueDataSource")
            .field("connected", &self.controller.is_some())
            .field("selected_row", &self.selected_row)
            .field("cached_row_count", &self.cached_row_count)
            .field("drag_drop_hidden", &self.drag_drop_hidden)
            .field("reload_count", &self.reload_count)
            .field("last_inserted_range", &self.last_inserted_range)
            .field("last_updated_range", &self.last_updated_range)
            .field("visible_scroll_row", &self.visible_scroll_row)
            .finish()
    }
}

impl VlcPlayQueueDataSource {
    /// Creates an unconnected `VlcPlayQueueDataSource` with no selected row.
    pub fn new() -> Self {
        Self {
            controller: None,
            selected_row: VLC_NO_SELECTION,
            cached_row_count: 0,
            drag_drop_hidden: false,
            reload_count: 0,
            last_inserted_range: None,
            last_updated_range: None,
            visible_scroll_row: None,
        }
    }

    /// Equivalent to `@property (readonly) NSInteger selectedRow`.
    pub fn selected_row(&self) -> isize {
        self.selected_row
    }

    /// Updates the current table selection index (`VLC_NO_SELECTION` clears selection).
    pub fn set_selected_row(&mut self, row: isize) -> VlcResult<()> {
        if row < VLC_NO_SELECTION {
            return Err(VlcError::InvalidArg(format!(
                "selected row {row} cannot be less than {VLC_NO_SELECTION}"
            )));
        }
        if row >= 0 && (row as usize) >= self.cached_row_count {
            return Err(VlcError::InvalidArg(format!(
                "selected row {row} exceeds row count {}",
                self.cached_row_count
            )));
        }
        self.selected_row = row;
        Ok(())
    }

    /// Returns `true` when a play-queue controller has been connected.
    pub fn is_connected(&self) -> bool {
        self.controller.is_some()
    }

    /// Returns whether the empty-queue drag-and-drop overlay should be hidden.
    pub fn is_drag_drop_hidden(&self) -> bool {
        self.drag_drop_hidden
    }

    /// Returns the number of full table reloads performed via `play_queue_updated`.
    pub fn reload_count(&self) -> usize {
        self.reload_count
    }

    /// Returns the most recent inserted range recorded by `play_queue_items_inserted_at_index`.
    pub fn last_inserted_range(&self) -> Option<PlayQueueRange> {
        self.last_inserted_range
    }

    /// Returns the most recent updated range recorded by `play_queue_items_updated_at_index`.
    pub fn last_updated_range(&self) -> Option<PlayQueueRange> {
        self.last_updated_range
    }

    /// Returns the row last scrolled into view via `scroll_to_current_play_queue_item`.
    pub fn visible_scroll_row(&self) -> Option<usize> {
        self.visible_scroll_row
    }

    /// Equivalent to `- (void)connectToPlayQueueController:(VLCPlayQueueController *)playQueueController`.
    pub fn connect_to_play_queue_controller(&mut self, controller: Box<dyn PlayQueueController>) {
        self.controller = Some(controller);
        self.selected_row = VLC_NO_SELECTION;
        self.play_queue_updated();
    }

    /// Equivalent to `- (void)playQueueItemsInsertedAtIndex:(NSUInteger)index count:(NSUInteger)count`.
    pub fn play_queue_items_inserted_at_index(
        &mut self,
        index: usize,
        count: usize,
    ) -> VlcResult<()> {
        self.update_item_count();
        if count == 0 {
            return Ok(());
        }

        let total = self.cached_row_count;
        if count > total || index > total - count {
            return Err(VlcError::InvalidArg(format!(
                "inserted play queue rows ({index}..+{count}) exceed model count {total}"
            )));
        }

        self.last_inserted_range = Some(PlayQueueRange::new(index, count));
        Ok(())
    }

    /// Equivalent to `- (void)playQueueItemsUpdatedAtIndex:(NSUInteger)index count:(NSUInteger)count`.
    pub fn play_queue_items_updated_at_index(
        &mut self,
        index: usize,
        count: usize,
    ) -> VlcResult<()> {
        if count == 0 {
            return Ok(());
        }

        let total = self.current_model_count();
        if count > total || index > total - count {
            return Err(VlcError::InvalidArg(format!(
                "updated play queue rows ({index}..+{count}) exceed model count {total}"
            )));
        }

        self.cached_row_count = total;
        self.last_updated_range = Some(PlayQueueRange::new(index, count));
        Ok(())
    }

    /// Equivalent to `- (void)playQueueUpdated`.
    pub fn play_queue_updated(&mut self) {
        self.update_item_count();
        if self.selected_row >= 0 && (self.selected_row as usize) >= self.cached_row_count {
            self.selected_row = VLC_NO_SELECTION;
        }
        self.reload_count = self.reload_count.saturating_add(1);
    }

    /// Equivalent to `- (void)scrollToCurrentPlayQueueItem`.
    pub fn scroll_to_current_play_queue_item(&mut self) -> Option<usize> {
        let current = self
            .controller
            .as_ref()
            .and_then(|ctrl| ctrl.current_play_queue_index())
            .filter(|&idx| idx < self.current_model_count());
        self.visible_scroll_row = current;
        current
    }

    /// Removes the item at `row` using the connected controller if available.
    pub fn remove_item_at_row(&mut self, row: usize) -> VlcResult<()> {
        let ctrl = self.controller.as_mut().ok_or(VlcError::NoObj)?;
        if row >= ctrl.number_of_play_queue_items() {
            return Err(VlcError::InvalidArg(format!(
                "row {row} out of play queue bounds"
            )));
        }
        ctrl.remove_items_at_indices(&[row])?;
        self.play_queue_updated();
        Ok(())
    }

    fn current_model_count(&self) -> usize {
        self.controller
            .as_ref()
            .map_or(0, |ctrl| ctrl.number_of_play_queue_items())
    }

    fn update_item_count(&mut self) {
        let count = self.current_model_count();
        self.cached_row_count = count;
        self.drag_drop_hidden = count > 0;
    }
}

impl TableViewDataSource for VlcPlayQueueDataSource {
    fn number_of_rows(&self) -> usize {
        self.current_model_count()
    }

    fn validate_drop(
        &self,
        proposed_row: isize,
        proposed_drop_operation: TableViewDropOperation,
    ) -> ValidatedDrop {
        let total = self.current_model_count() as isize;
        let (mut row, mut drop_op) = if proposed_row < 0 {
            (total, TableViewDropOperation::Above)
        } else {
            (proposed_row.min(total), proposed_drop_operation)
        };

        // Never drop onto a row, only between rows.
        if drop_op == TableViewDropOperation::On {
            row = (row + 1).min(total);
            drop_op = TableViewDropOperation::Above;
        }

        ValidatedDrop {
            row,
            drop_operation: drop_op,
            drag_operation: DragOperation::Copy,
        }
    }

    fn accept_internal_drop(
        &mut self,
        unique_id: i64,
        row: isize,
        drop_operation: TableViewDropOperation,
    ) -> VlcResult<bool> {
        let validated = self.validate_drop(row, drop_operation);
        let target_pos = usize::try_from(validated.row)
            .map_err(|_| VlcError::InvalidArg("negative drop position".to_string()))?;
        let ctrl = self.controller.as_mut().ok_or(VlcError::NoObj)?;
        ctrl.move_item_with_id(unique_id, target_pos)?;
        self.play_queue_updated();
        Ok(true)
    }
}

impl TableViewDelegate for VlcPlayQueueDataSource {
    fn is_current_play_queue_row(&self, row: usize) -> bool {
        self.controller
            .as_ref()
            .and_then(|ctrl| ctrl.current_play_queue_index())
            == Some(row)
    }

    fn supports_trailing_remove_action(&self, row: usize) -> bool {
        self.controller
            .as_ref()
            .and_then(|ctrl| ctrl.item_unique_id_at(row))
            .is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockPlayQueueController {
        items: Vec<i64>,
        current_index: Option<usize>,
    }

    impl MockPlayQueueController {
        fn new(items: Vec<i64>, current_index: Option<usize>) -> Self {
            Self {
                items,
                current_index,
            }
        }
    }

    impl PlayQueueController for MockPlayQueueController {
        fn number_of_play_queue_items(&self) -> usize {
            self.items.len()
        }

        fn current_play_queue_index(&self) -> Option<usize> {
            self.current_index
        }

        fn item_unique_id_at(&self, row: usize) -> Option<i64> {
            self.items.get(row).copied()
        }

        fn move_item_with_id(&mut self, unique_id: i64, position: usize) -> VlcResult<()> {
            let from = self
                .items
                .iter()
                .position(|&id| id == unique_id)
                .ok_or_else(|| VlcError::NotFound(format!("item {unique_id}")))?;
            let item = self.items.remove(from);
            let clamped = position.min(self.items.len());
            self.items.insert(clamped, item);
            Ok(())
        }

        fn remove_items_at_indices(&mut self, indices: &[usize]) -> VlcResult<()> {
            let mut sorted = indices.to_vec();
            sorted.sort_unstable_by(|a, b| b.cmp(a));
            for idx in sorted {
                if idx >= self.items.len() {
                    return Err(VlcError::InvalidArg(format!("index {idx} out of range")));
                }
                self.items.remove(idx);
            }
            Ok(())
        }
    }

    #[test]
    fn connect_and_initial_state() {
        let mut ds = VlcPlayQueueDataSource::new();
        assert_eq!(ds.selected_row(), VLC_NO_SELECTION);
        assert!(!ds.is_connected());
        assert!(!ds.is_drag_drop_hidden());
        assert_eq!(ds.number_of_rows(), 0);

        let ctrl = MockPlayQueueController::new(vec![101, 102, 103], Some(1));
        ds.connect_to_play_queue_controller(Box::new(ctrl));

        assert!(ds.is_connected());
        assert!(ds.is_drag_drop_hidden());
        assert_eq!(ds.number_of_rows(), 3);
        assert_eq!(ds.reload_count(), 1);
        assert!(ds.is_current_play_queue_row(1));
        assert!(!ds.is_current_play_queue_row(0));
        assert!(ds.supports_trailing_remove_action(2));
        assert!(!ds.supports_trailing_remove_action(3));
    }

    #[test]
    fn insert_and_update_range_validation() {
        let mut ds = VlcPlayQueueDataSource::new();
        let ctrl = MockPlayQueueController::new(vec![10, 20, 30, 40], Some(0));
        ds.connect_to_play_queue_controller(Box::new(ctrl));

        assert_eq!(ds.play_queue_items_inserted_at_index(2, 2), Ok(()));
        assert_eq!(ds.last_inserted_range(), Some(PlayQueueRange::new(2, 2)));

        assert_eq!(ds.play_queue_items_updated_at_index(1, 3), Ok(()));
        assert_eq!(ds.last_updated_range(), Some(PlayQueueRange::new(1, 3)));

        // Zero-count updates are treated as valid no-ops.
        assert_eq!(ds.play_queue_items_inserted_at_index(99, 0), Ok(()));
        assert_eq!(ds.play_queue_items_updated_at_index(99, 0), Ok(()));

        // Out-of-bounds ranges are rejected.
        assert!(matches!(
            ds.play_queue_items_inserted_at_index(3, 2),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            ds.play_queue_items_updated_at_index(2, 3),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn selection_and_scroll_to_current() {
        let mut ds = VlcPlayQueueDataSource::new();
        let ctrl = MockPlayQueueController::new(vec![1, 2, 3], Some(2));
        ds.connect_to_play_queue_controller(Box::new(ctrl));

        assert_eq!(ds.set_selected_row(1), Ok(()));
        assert_eq!(ds.selected_row(), 1);
        assert_eq!(ds.scroll_to_current_play_queue_item(), Some(2));
        assert_eq!(ds.visible_scroll_row(), Some(2));

        assert!(matches!(
            ds.set_selected_row(5),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            ds.set_selected_row(-2),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn validate_and_accept_drop_normalizes_rows() {
        let mut ds = VlcPlayQueueDataSource::new();
        let ctrl = MockPlayQueueController::new(vec![11, 22, 33], Some(0));
        ds.connect_to_play_queue_controller(Box::new(ctrl));

        let end_drop = ds.validate_drop(-1, TableViewDropOperation::On);
        assert_eq!(
            end_drop,
            ValidatedDrop {
                row: 3,
                drop_operation: TableViewDropOperation::Above,
                drag_operation: DragOperation::Copy,
            }
        );

        let on_row_drop = ds.validate_drop(1, TableViewDropOperation::On);
        assert_eq!(
            on_row_drop,
            ValidatedDrop {
                row: 2,
                drop_operation: TableViewDropOperation::Above,
                drag_operation: DragOperation::Copy,
            }
        );

        assert_eq!(
            ds.accept_internal_drop(11, 2, TableViewDropOperation::Above),
            Ok(true)
        );
        assert_eq!(ds.reload_count(), 2);
        assert_eq!(ds.remove_item_at_row(0), Ok(()));
        assert_eq!(ds.number_of_rows(), 2);
    }
}
