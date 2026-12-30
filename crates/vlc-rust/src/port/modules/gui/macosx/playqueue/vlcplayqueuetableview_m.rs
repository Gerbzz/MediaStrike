//! Pure-Rust port of `modules/gui/macosx/playqueue/VLCPlayQueueTableView.m` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/playqueue/VLCPlayQueueTableView.m`
//! - Copyright (C) 2003-2019 VLC authors and VideoLAN
//! - Authors: Derk-Jan Hartman, Benjamin Pracht, Felix Paul Kühne, David Fuhrmann
//! - License: GPL-2.0-or-later (compatible with upstream VLC GPL-2.0-or-later / LGPL-2.1-or-later provenance)
//!
//! Implements the macOS play-queue `NSTableView` subclass behavior: lazy context-menu
//! controller initialization, hit-test-based row selection on right-click, keyboard
//! delete/backspace item removal and enter/return playback triggers, and first-responder
//! display invalidation.

use std::collections::BTreeSet;

use crate::prelude::*;

/// AppKit `NSBackspaceCharacter` (`0x0008`).
pub const NS_BACKSPACE_CHARACTER: u16 = 0x0008;
/// AppKit `NSEnterCharacter` (`0x0003`).
pub const NS_ENTER_CHARACTER: u16 = 0x0003;
/// AppKit `NSCarriageReturnCharacter` (`0x000D`).
pub const NS_CARRIAGE_RETURN_CHARACTER: u16 = 0x000D;
/// AppKit `NSDeleteCharacter` (`0x007F`).
pub const NS_DELETE_CHARACTER: u16 = 0x007F;
/// AppKit `NSDeleteFunctionKey` (`0xF728`).
pub const NS_DELETE_FUNCTION_KEY: u16 = 0xF728;
/// AppKit `NSDeleteCharFunctionKey` (`0xF73E`).
pub const NS_DELETE_CHAR_FUNCTION_KEY: u16 = 0xF73E;

/// Context menu target corresponding to `VLCPlayQueueContextMenuTarget`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayQueueContextMenuTarget {
    /// Context menu invoked over a valid row (`VLCPlayQueueContextMenuTargetRow`).
    Row,
    /// Context menu invoked over empty table background (`VLCPlayQueueContextMenuTargetBackground`).
    Background,
}

/// 2D point in window or view coordinates (`NSPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct TablePoint {
    pub x: f64,
    pub y: f64,
}

impl TablePoint {
    /// Creates a new point from `(x, y)` coordinates.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Mouse/context-menu event input mirroring `NSEvent` location data.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlayQueueMouseEvent {
    pub location_in_window: TablePoint,
}

impl PlayQueueMouseEvent {
    /// Creates a mouse event at the given window-space point.
    pub const fn new(location_in_window: TablePoint) -> Self {
        Self { location_in_window }
    }
}

/// Keyboard event input mirroring `NSEvent.characters`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PlayQueueKeyEvent {
    pub characters: String,
}

impl PlayQueueKeyEvent {
    /// Creates a key event from its UTF-8 string payload.
    pub fn new(characters: impl Into<String>) -> Self {
        Self {
            characters: characters.into(),
        }
    }

    /// Creates a key event from a single AppKit UTF-16 `unichar` code unit.
    pub fn from_unichar(code_unit: u16) -> Self {
        let characters = String::from_utf16_lossy(&[code_unit]);
        Self { characters }
    }

    /// Evaluates the first UTF-16 code unit (`[characters characterAtIndex:0]`), or `0` if empty.
    pub fn first_unichar(&self) -> u16 {
        self.characters.encode_utf16().next().unwrap_or(0)
    }
}

/// Representation of the context menu prepared by `VLCPlayQueueMenuController` (`NSMenu`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlayQueueMenu {
    pub target: VlcPlayQueueContextMenuTarget,
    pub bound_table_id: Option<usize>,
}

/// Collaborator interface mirroring `VLCPlayQueueMenuController`.
pub trait PlayQueueMenuController {
    /// Binds this menu controller to the owning table view (`self.menuController.playQueueTableView = self`).
    fn set_play_queue_table_view(&mut self, table_id: usize);

    /// Returns the currently bound table view identifier, if set.
    fn play_queue_table_view(&self) -> Option<usize>;

    /// Prepares the context menu for the specified target (`prepareForContextMenuTarget:`).
    fn prepare_for_context_menu_target(&mut self, target: VlcPlayQueueContextMenuTarget);

    /// Returns the prepared `NSMenu` representation (`playQueueMenu`).
    fn play_queue_menu(&self) -> &PlayQueueMenu;
}

/// Default in-memory implementation of `VLCPlayQueueMenuController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DefaultPlayQueueMenuController {
    table_id: Option<usize>,
    menu: PlayQueueMenu,
}

impl Default for DefaultPlayQueueMenuController {
    fn default() -> Self {
        Self {
            table_id: None,
            menu: PlayQueueMenu {
                target: VlcPlayQueueContextMenuTarget::Background,
                bound_table_id: None,
            },
        }
    }
}

impl PlayQueueMenuController for DefaultPlayQueueMenuController {
    fn set_play_queue_table_view(&mut self, table_id: usize) {
        self.table_id = Some(table_id);
        self.menu.bound_table_id = Some(table_id);
    }

    fn play_queue_table_view(&self) -> Option<usize> {
        self.table_id
    }

    fn prepare_for_context_menu_target(&mut self, target: VlcPlayQueueContextMenuTarget) {
        self.menu.target = target;
        self.menu.bound_table_id = self.table_id;
    }

    fn play_queue_menu(&self) -> &PlayQueueMenu {
        &self.menu
    }
}

/// Collaborator interface mirroring `VLCPlayQueueController` operations invoked by `VLCPlayQueueTableView`.
pub trait PlayQueueController {
    /// Removes all items at the given index set (`removeItemsAtIndexes:`).
    fn remove_items_at_indexes(&mut self, indexes: &BTreeSet<usize>);

    /// Starts playback of the item at `index` (`playItemAtIndex:`).
    fn play_item_at_index(&mut self, index: usize) -> VlcResult<()>;
}

/// Outcome of handling `keyDown:` in `VlcPlayQueueTableView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum KeyDownOutcome {
    /// Delete or backspace triggered `removeItemsAtIndexes:` with the selected row indexes.
    RemovedItems(BTreeSet<usize>),
    /// Enter or carriage return triggered `playItemAtIndex:` for the selected row.
    PlayedItem(usize),
    /// Unhandled key forwarded to `[super keyDown:event]`.
    ForwardedToSuper(u16),
}

fn default_menu_controller_factory() -> Box<dyn PlayQueueMenuController> {
    Box::new(DefaultPlayQueueMenuController::default())
}

/// Pure-Rust representation of `VLCPlayQueueTableView` (`NSTableView` subclass).
pub struct VlcPlayQueueTableView {
    id: usize,
    row_count: usize,
    row_height: f64,
    frame_origin: TablePoint,
    table_width: f64,
    selected_row_indexes: BTreeSet<usize>,
    last_selected_row: Option<usize>,
    is_first_responder: bool,
    needs_display: bool,
    menu_controller: Option<Box<dyn PlayQueueMenuController>>,
    menu_controller_factory: fn() -> Box<dyn PlayQueueMenuController>,
}

impl Default for VlcPlayQueueTableView {
    fn default() -> Self {
        Self::new(0, 0, 20.0, 400.0)
    }
}

impl VlcPlayQueueTableView {
    /// Creates a new play-queue table view with the given geometry and row count.
    pub fn new(id: usize, row_count: usize, row_height: f64, table_width: f64) -> Self {
        Self {
            id,
            row_count,
            row_height: if row_height > 0.0 { row_height } else { 20.0 },
            frame_origin: TablePoint::default(),
            table_width: if table_width >= 0.0 { table_width } else { 0.0 },
            selected_row_indexes: BTreeSet::new(),
            last_selected_row: None,
            is_first_responder: false,
            needs_display: false,
            menu_controller: None,
            menu_controller_factory: default_menu_controller_factory,
        }
    }

    /// Sets a custom factory used to lazily construct the `VLCPlayQueueMenuController`.
    pub fn set_menu_controller_factory(
        &mut self,
        factory: fn() -> Box<dyn PlayQueueMenuController>,
    ) {
        self.menu_controller_factory = factory;
    }

    /// Returns the table view identifier.
    pub const fn id(&self) -> usize {
        self.id
    }

    /// Updates the table's window-space origin for `convertPoint:fromView:nil`.
    pub fn set_frame_origin(&mut self, origin: TablePoint) {
        self.frame_origin = origin;
    }

    /// Updates the total number of rows and prunes any out-of-range selected indexes.
    pub fn set_row_count(&mut self, row_count: usize) {
        self.row_count = row_count;
        self.selected_row_indexes.retain(|&idx| idx < row_count);
        if let Some(last) = self.last_selected_row {
            if last >= row_count {
                self.last_selected_row = self.selected_row_indexes.iter().next_back().copied();
            }
        }
    }

    /// Returns the number of rows in the table.
    pub const fn row_count(&self) -> usize {
        self.row_count
    }

    /// Converts a point from window coordinates (`fromView:nil`) into view-local coordinates.
    pub fn convert_point_from_window(&self, window_point: TablePoint) -> TablePoint {
        TablePoint {
            x: window_point.x - self.frame_origin.x,
            y: window_point.y - self.frame_origin.y,
        }
    }

    /// Returns the row index at the given view-local point (`rowAtPoint:`), or `None` (`-1`).
    pub fn row_at_point(&self, point: TablePoint) -> Option<usize> {
        if self.row_count == 0
            || self.row_height <= 0.0
            || point.x < 0.0
            || point.x > self.table_width
            || point.y < 0.0
        {
            return None;
        }
        let row = (point.y / self.row_height).floor();
        if !row.is_finite() || row < 0.0 {
            return None;
        }
        let row_idx = row as usize;
        if row_idx < self.row_count {
            Some(row_idx)
        } else {
            None
        }
    }

    /// Returns the currently active selected row (`selectedRow`), or `None` (`-1`) if empty.
    pub fn selected_row(&self) -> Option<usize> {
        self.last_selected_row
            .filter(|idx| self.selected_row_indexes.contains(idx))
            .or_else(|| self.selected_row_indexes.iter().next_back().copied())
    }

    /// Returns the selected row index set (`selectedRowIndexes`).
    pub fn selected_row_indexes(&self) -> &BTreeSet<usize> {
        &self.selected_row_indexes
    }

    /// Updates selected rows (`selectRowIndexes:byExtendingSelection:`).
    pub fn select_row_indexes(&mut self, indexes: &BTreeSet<usize>, extend_selection: bool) {
        if !extend_selection {
            self.selected_row_indexes.clear();
            self.last_selected_row = None;
        }
        for &idx in indexes {
            if idx < self.row_count {
                self.selected_row_indexes.insert(idx);
                self.last_selected_row = Some(idx);
            }
        }
    }

    /// Returns whether `menuController` has already been lazily initialized.
    pub fn has_menu_controller(&self) -> bool {
        self.menu_controller.is_some()
    }

    /// Returns the current `needsDisplay` flag.
    pub const fn needs_display(&self) -> bool {
        self.needs_display
    }

    /// Clears the `needsDisplay` flag after rendering.
    pub fn clear_needs_display(&mut self) {
        self.needs_display = false;
    }

    /// Returns whether this table view is currently the first responder.
    pub const fn is_first_responder(&self) -> bool {
        self.is_first_responder
    }

    /// Handles context-menu requests (`menuForEvent:`).
    ///
    /// Lazily creates `menuController` if `None`, binds `playQueueTableView`, hit-tests the
    /// mouse location, selects the clicked row if not already in `selectedRowIndexes`, prepares
    /// the menu for `Row` or `Background`, and returns the resulting `PlayQueueMenu`.
    pub fn menu_for_event(&mut self, event: &PlayQueueMouseEvent) -> &PlayQueueMenu {
        if self.menu_controller.is_none() {
            let mut controller = (self.menu_controller_factory)();
            controller.set_play_queue_table_view(self.id);
            self.menu_controller = Some(controller);
        }

        let pt = self.convert_point_from_window(event.location_in_window);
        let row = self.row_at_point(pt);
        if let Some(row_idx) = row {
            if !self.selected_row_indexes.contains(&row_idx) {
                let mut single = BTreeSet::new();
                single.insert(row_idx);
                self.select_row_indexes(&single, false);
            }
        }

        let target = if row.is_some() {
            VlcPlayQueueContextMenuTarget::Row
        } else {
            VlcPlayQueueContextMenuTarget::Background
        };

        let controller = self
            .menu_controller
            .as_mut()
            .expect("menu_controller was initialized above");
        controller.prepare_for_context_menu_target(target);
        controller.play_queue_menu()
    }

    /// Handles keyboard input (`keyDown:`).
    ///
    /// Evaluates only the first character/UTF-16 code unit of `event.characters`:
    /// - Delete / DeleteFunctionKey / DeleteCharFunctionKey / Backspace -> removes selected rows.
    /// - Enter / CarriageReturn -> plays `self.selected_row()` (passing `usize::MAX` for `-1`).
    /// - Any other key -> reports `ForwardedToSuper(key)` (`[super keyDown:event]`).
    pub fn key_down<C: PlayQueueController>(
        &mut self,
        event: &PlayQueueKeyEvent,
        play_queue_controller: &mut C,
    ) -> VlcResult<KeyDownOutcome> {
        let key = event.first_unichar();
        // Mirrors `size_t indexOfSelectedItem = self.selectedRow;` in C/ObjC where `-1` wraps to `SIZE_MAX`.
        let index_of_selected_item = self.selected_row().unwrap_or(usize::MAX);
        let selected_indexes = self.selected_row_indexes.clone();

        match key {
            NS_DELETE_CHARACTER
            | NS_DELETE_FUNCTION_KEY
            | NS_DELETE_CHAR_FUNCTION_KEY
            | NS_BACKSPACE_CHARACTER => {
                play_queue_controller.remove_items_at_indexes(&selected_indexes);
                Ok(KeyDownOutcome::RemovedItems(selected_indexes))
            }
            NS_ENTER_CHARACTER | NS_CARRIAGE_RETURN_CHARACTER => {
                play_queue_controller.play_item_at_index(index_of_selected_item)?;
                Ok(KeyDownOutcome::PlayedItem(index_of_selected_item))
            }
            _ => Ok(KeyDownOutcome::ForwardedToSuper(key)),
        }
    }

    /// Mirrors `- (BOOL)acceptsFirstResponder` (always returns `true`).
    pub const fn accepts_first_responder(&self) -> bool {
        true
    }

    /// Mirrors `- (BOOL)becomeFirstResponder`: marks `needsDisplay = true` and returns `true`.
    pub fn become_first_responder(&mut self) -> bool {
        self.needs_display = true;
        self.is_first_responder = true;
        true
    }

    /// Mirrors `- (BOOL)resignFirstResponder`: marks `needsDisplay = true` and returns `true`.
    pub fn resign_first_responder(&mut self) -> bool {
        self.needs_display = true;
        self.is_first_responder = false;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockPlayQueueController {
        items: Vec<String>,
        removed_batches: Vec<BTreeSet<usize>>,
        played_indexes: Vec<usize>,
    }

    impl MockPlayQueueController {
        fn new(count: usize) -> Self {
            let items = (0..count).map(|i| format!("track-{i}")).collect();
            Self {
                items,
                removed_batches: Vec::new(),
                played_indexes: Vec::new(),
            }
        }
    }

    impl PlayQueueController for MockPlayQueueController {
        fn remove_items_at_indexes(&mut self, indexes: &BTreeSet<usize>) {
            self.removed_batches.push(indexes.clone());
            let mut next = Vec::with_capacity(self.items.len());
            for (idx, item) in self.items.iter().enumerate() {
                if !indexes.contains(&idx) {
                    next.push(item.clone());
                }
            }
            self.items = next;
        }

        fn play_item_at_index(&mut self, index: usize) -> VlcResult<()> {
            if index >= self.items.len() {
                return Err(VlcError::InvalidArg(format!(
                    "play queue index {index} out of bounds (len={})",
                    self.items.len()
                )));
            }
            self.played_indexes.push(index);
            Ok(())
        }
    }

    #[test]
    fn menu_for_event_lazy_init_and_selection_rules() {
        let mut table = VlcPlayQueueTableView::new(42, 5, 20.0, 300.0);
        table.set_frame_origin(TablePoint::new(10.0, 100.0));
        assert!(!table.has_menu_controller());

        // Pre-select rows 1 and 3.
        let initial_sel: BTreeSet<usize> = [1, 3].into_iter().collect();
        table.select_row_indexes(&initial_sel, false);

        // Right-clicking already-selected row 1 (y = 100 + 25 -> local y = 25 -> row 1) keeps multi-selection.
        let menu = table.menu_for_event(&PlayQueueMouseEvent::new(TablePoint::new(50.0, 125.0)));
        assert_eq!(menu.target, VlcPlayQueueContextMenuTarget::Row);
        assert_eq!(menu.bound_table_id, Some(42));
        assert_eq!(table.selected_row_indexes(), &initial_sel);
        assert!(table.has_menu_controller());

        // Right-clicking unselected row 4 (local y = 85 -> row 4) replaces selection with {4}.
        let menu = table.menu_for_event(&PlayQueueMouseEvent::new(TablePoint::new(50.0, 185.0)));
        assert_eq!(menu.target, VlcPlayQueueContextMenuTarget::Row);
        assert_eq!(
            table.selected_row_indexes(),
            &[4].into_iter().collect::<BTreeSet<usize>>()
        );

        // Right-clicking background below rows (local y = 150 -> out of 5*20=100) targets Background without clearing selection.
        let menu = table.menu_for_event(&PlayQueueMouseEvent::new(TablePoint::new(50.0, 250.0)));
        assert_eq!(menu.target, VlcPlayQueueContextMenuTarget::Background);
        assert_eq!(
            table.selected_row_indexes(),
            &[4].into_iter().collect::<BTreeSet<usize>>()
        );
    }

    #[test]
    fn key_down_handles_delete_variants_enter_and_super_forwarding() {
        let mut table = VlcPlayQueueTableView::new(1, 4, 20.0, 300.0);
        let mut controller = MockPlayQueueController::new(4);

        let sel: BTreeSet<usize> = [0, 2].into_iter().collect();
        table.select_row_indexes(&sel, false);

        // Delete character removes selected items.
        let outcome = table
            .key_down(
                &PlayQueueKeyEvent::from_unichar(NS_DELETE_CHARACTER),
                &mut controller,
            )
            .expect("delete should succeed");
        assert_eq!(outcome, KeyDownOutcome::RemovedItems(sel.clone()));
        assert_eq!(controller.items, vec!["track-1", "track-3"]);

        // Test remaining delete/backspace key constants forward to remove_items_at_indexes.
        controller = MockPlayQueueController::new(3);
        for key in [
            NS_DELETE_FUNCTION_KEY,
            NS_DELETE_CHAR_FUNCTION_KEY,
            NS_BACKSPACE_CHARACTER,
        ] {
            let single: BTreeSet<usize> = [0].into_iter().collect();
            table.set_row_count(controller.items.len());
            table.select_row_indexes(&single, false);
            let out = table
                .key_down(&PlayQueueKeyEvent::from_unichar(key), &mut controller)
                .expect("delete variant should succeed");
            assert_eq!(out, KeyDownOutcome::RemovedItems(single));
        }
        assert!(controller.items.is_empty());

        // Carriage return and enter play the selected item.
        controller = MockPlayQueueController::new(3);
        table.set_row_count(3);
        table.select_row_indexes(&[1].into_iter().collect(), false);
        assert_eq!(
            table
                .key_down(
                    &PlayQueueKeyEvent::from_unichar(NS_CARRIAGE_RETURN_CHARACTER),
                    &mut controller
                )
                .expect("carriage return should play"),
            KeyDownOutcome::PlayedItem(1)
        );
        assert_eq!(
            table
                .key_down(
                    &PlayQueueKeyEvent::from_unichar(NS_ENTER_CHARACTER),
                    &mut controller
                )
                .expect("enter should play"),
            KeyDownOutcome::PlayedItem(1)
        );
        assert_eq!(controller.played_indexes, vec![1, 1]);

        // Unhandled key (only first character evaluated) forwards to super.
        let other = table
            .key_down(&PlayQueueKeyEvent::new("ab"), &mut controller)
            .expect("super forwarding should succeed");
        assert_eq!(other, KeyDownOutcome::ForwardedToSuper(b'a' as u16));

        // Empty key event evaluates key=0 and forwards to super.
        let empty = table
            .key_down(&PlayQueueKeyEvent::new(""), &mut controller)
            .expect("empty event should forward to super");
        assert_eq!(empty, KeyDownOutcome::ForwardedToSuper(0));
    }

    #[test]
    fn key_down_enter_without_selection_reports_out_of_bounds_error() {
        let mut table = VlcPlayQueueTableView::new(1, 2, 20.0, 200.0);
        let mut controller = MockPlayQueueController::new(2);

        let err = table
            .key_down(
                &PlayQueueKeyEvent::from_unichar(NS_CARRIAGE_RETURN_CHARACTER),
                &mut controller,
            )
            .expect_err("no selection maps to usize::MAX and should fail bounds check");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn first_responder_transitions_mark_needs_display() {
        let mut table = VlcPlayQueueTableView::default();
        assert!(table.accepts_first_responder());
        assert!(!table.needs_display());
        assert!(!table.is_first_responder());

        assert!(table.become_first_responder());
        assert!(table.needs_display());
        assert!(table.is_first_responder());

        table.clear_needs_display();
        assert!(!table.needs_display());

        assert!(table.resign_first_responder());
        assert!(table.needs_display());
        assert!(!table.is_first_responder());
    }
}
