//! Pure-Rust port of `modules/gui/macosx/playqueue/VLCPlayQueueMenuController.h`.
//!
//! Upstream provenance: `videolan/vlc` (`modules/gui/macosx/playqueue/VLCPlayQueueMenuController.h`),
//! Copyright (C) 2002-2019 VLC authors and VideoLAN, licensed under GPL-2.0-or-later
//! (within the MediaStrike pure-Rust port alongside LGPL-2.1-or-later / GPL-2.0-or-later upstream sources).

use std::sync::{Arc, Weak};

use crate::prelude::{VlcError, VlcResult};

/// Context menu target kind for the macOS play queue table view.
///
/// Mirrors `VLCPlayQueueContextMenuTarget` (`NS_ENUM(NSUInteger, VLCPlayQueueContextMenuTarget)`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum VLCPlayQueueContextMenuTarget {
    /// Context menu invoked on a play queue row (`VLCPlayQueueContextMenuTargetRow`).
    #[default]
    Row = 0,
    /// Context menu invoked on the empty table background (`VLCPlayQueueContextMenuTargetBackground`).
    Background = 1,
}

impl VLCPlayQueueContextMenuTarget {
    /// Returns the raw `NSUInteger`-equivalent discriminant.
    pub const fn as_usize(self) -> usize {
        self as usize
    }

    /// Converts from a raw `NSUInteger`-equivalent discriminant, returning `None` if unknown.
    pub const fn from_usize(value: usize) -> Option<Self> {
        match value {
            0 => Some(Self::Row),
            1 => Some(Self::Background),
            _ => None,
        }
    }
}

impl TryFrom<usize> for VLCPlayQueueContextMenuTarget {
    type Error = VlcError;

    fn try_from(value: usize) -> VlcResult<Self> {
        Self::from_usize(value).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "invalid VLCPlayQueueContextMenuTarget discriminant: {value}"
            ))
        })
    }
}

/// Lightweight pure-Rust representation of `NSTableView` state referenced by
/// `VLCPlayQueueMenuController::playQueueTableView`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PlayQueueTableView {
    /// Number of rows currently displayed in the play queue table.
    pub row_count: usize,
    /// Row index under the pointer when a context menu was triggered, if any.
    pub clicked_row: Option<usize>,
    /// Currently selected row indices.
    pub selected_rows: Vec<usize>,
}

impl PlayQueueTableView {
    /// Creates an empty table view model.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` if `clicked_row` points to a valid row within `0..row_count`.
    pub fn has_valid_clicked_row(&self) -> bool {
        matches!(self.clicked_row, Some(row) if row < self.row_count)
    }
}

/// Single entry inside [`PlayQueueMenu`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlayQueueMenuItem {
    /// Stable identifier for the menu action.
    pub id: String,
    /// Display title of the menu item.
    pub title: String,
    /// Whether the menu item requires a row target rather than background.
    pub requires_row: bool,
    /// Whether the menu item is currently enabled.
    pub enabled: bool,
}

impl PlayQueueMenuItem {
    /// Constructs a new menu item.
    pub fn new(id: impl Into<String>, title: impl Into<String>, requires_row: bool) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            requires_row,
            enabled: true,
        }
    }
}

/// Pure-Rust representation of `NSMenu` exposed by
/// `@property (readonly) NSMenu *playQueueMenu`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlayQueueMenu {
    /// Menu title.
    pub title: String,
    /// Menu items managed by the controller.
    pub items: Vec<PlayQueueMenuItem>,
    /// Last context target this menu was prepared for.
    pub prepared_target: Option<VLCPlayQueueContextMenuTarget>,
}

impl Default for PlayQueueMenu {
    fn default() -> Self {
        Self {
            title: String::from("Play Queue"),
            items: vec![
                PlayQueueMenuItem::new("play", "Play", true),
                PlayQueueMenuItem::new("remove", "Remove Selected", true),
                PlayQueueMenuItem::new("reveal_in_finder", "Reveal in Finder", true),
                PlayQueueMenuItem::new("add_files", "Add File...", false),
                PlayQueueMenuItem::new("clear", "Clear Play Queue", false),
            ],
            prepared_target: None,
        }
    }
}

impl PlayQueueMenu {
    /// Creates a new [`PlayQueueMenu`] with default play queue context actions.
    pub fn new() -> Self {
        Self::default()
    }

    /// Updates menu item enablement for the specified context menu target.
    pub fn update_for_target(
        &mut self,
        target: VLCPlayQueueContextMenuTarget,
        has_rows: bool,
    ) {
        self.prepared_target = Some(target);
        for item in &mut self.items {
            item.enabled = match target {
                VLCPlayQueueContextMenuTarget::Row => true,
                VLCPlayQueueContextMenuTarget::Background => {
                    if item.requires_row {
                        false
                    } else if item.id == "clear" {
                        has_rows
                    } else {
                        true
                    }
                }
            };
        }
    }
}

/// Trait interface matching the Objective-C `@interface VLCPlayQueueMenuController`.
pub trait VlcPlayQueueMenuControlling {
    /// Mirrors `- (void)prepareForContextMenuTarget:(VLCPlayQueueContextMenuTarget)target;`.
    fn prepare_for_context_menu_target(&mut self, target: VLCPlayQueueContextMenuTarget);
}

/// Pure-Rust port of `@interface VLCPlayQueueMenuController : NSObject`.
///
/// Manages the play queue context menu (`play_queue_menu`) and holds a weak reference
/// to the associated table view (`play_queue_table_view`).
#[derive(Debug, Default)]
pub struct VLCPlayQueueMenuController {
    /// Mirrors `@property (readwrite, weak, nonatomic) NSTableView *playQueueTableView;`.
    play_queue_table_view: Weak<PlayQueueTableView>,
    /// Mirrors `@property (readonly) NSMenu *playQueueMenu;`.
    play_queue_menu: PlayQueueMenu,
    /// Tracks the most recent context menu target prepared via
    /// [`Self::prepare_for_context_menu_target`].
    last_target: Option<VLCPlayQueueContextMenuTarget>,
}

impl VLCPlayQueueMenuController {
    /// Creates a new `VLCPlayQueueMenuController` with an empty menu and no attached table view.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a strong reference to the attached table view if it is still alive.
    pub fn play_queue_table_view(&self) -> Option<Arc<PlayQueueTableView>> {
        self.play_queue_table_view.upgrade()
    }

    /// Sets (or clears) the weak reference to the play queue table view.
    pub fn set_play_queue_table_view(&mut self, table_view: Option<&Arc<PlayQueueTableView>>) {
        self.play_queue_table_view = match table_view {
            Some(tv) => Arc::downgrade(tv),
            None => Weak::new(),
        };
    }

    /// Returns a read-only reference to the controller's `NSMenu` model.
    pub fn play_queue_menu(&self) -> &PlayQueueMenu {
        &self.play_queue_menu
    }

    /// Returns the most recent [`VLCPlayQueueContextMenuTarget`] passed to
    /// [`Self::prepare_for_context_menu_target`].
    pub fn last_target(&self) -> Option<VLCPlayQueueContextMenuTarget> {
        self.last_target
    }

    /// Prepares the context menu for the given target (`Row` or `Background`).
    ///
    /// Mirrors `- (void)prepareForContextMenuTarget:(VLCPlayQueueContextMenuTarget)target;`.
    pub fn prepare_for_context_menu_target(&mut self, target: VLCPlayQueueContextMenuTarget) {
        let has_rows = self
            .play_queue_table_view()
            .is_some_and(|tv| tv.row_count > 0);
        self.last_target = Some(target);
        self.play_queue_menu.update_for_target(target, has_rows);
    }
}

impl VlcPlayQueueMenuControlling for VLCPlayQueueMenuController {
    fn prepare_for_context_menu_target(&mut self, target: VLCPlayQueueContextMenuTarget) {
        VLCPlayQueueMenuController::prepare_for_context_menu_target(self, target);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_menu_target_discriminants_and_try_from() {
        assert_eq!(VLCPlayQueueContextMenuTarget::default(), VLCPlayQueueContextMenuTarget::Row);
        assert_eq!(VLCPlayQueueContextMenuTarget::Row.as_usize(), 0);
        assert_eq!(VLCPlayQueueContextMenuTarget::Background.as_usize(), 1);

        assert_eq!(
            VLCPlayQueueContextMenuTarget::try_from(0),
            Ok(VLCPlayQueueContextMenuTarget::Row)
        );
        assert_eq!(
            VLCPlayQueueContextMenuTarget::try_from(1),
            Ok(VLCPlayQueueContextMenuTarget::Background)
        );
        assert!(matches!(
            VLCPlayQueueContextMenuTarget::try_from(2),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn weak_table_view_property_releases_on_drop() {
        let mut controller = VLCPlayQueueMenuController::new();
        assert!(controller.play_queue_table_view().is_none());

        let table_view = Arc::new(PlayQueueTableView {
            row_count: 3,
            clicked_row: Some(1),
            selected_rows: vec![1],
        });
        controller.set_play_queue_table_view(Some(&table_view));
        assert!(controller.play_queue_table_view().is_some());
        assert!(controller.play_queue_table_view().unwrap().has_valid_clicked_row());

        drop(table_view);
        assert!(controller.play_queue_table_view().is_none());
    }

    #[test]
    fn prepare_for_context_menu_target_updates_menu_state() {
        let mut controller = VLCPlayQueueMenuController::new();
        let table_view = Arc::new(PlayQueueTableView {
            row_count: 2,
            clicked_row: Some(0),
            selected_rows: vec![0],
        });
        controller.set_play_queue_table_view(Some(&table_view));

        controller.prepare_for_context_menu_target(VLCPlayQueueContextMenuTarget::Row);
        assert_eq!(controller.last_target(), Some(VLCPlayQueueContextMenuTarget::Row));
        assert_eq!(
            controller.play_queue_menu().prepared_target,
            Some(VLCPlayQueueContextMenuTarget::Row)
        );
        assert!(controller.play_queue_menu().items.iter().all(|item| item.enabled));

        controller.prepare_for_context_menu_target(VLCPlayQueueContextMenuTarget::Background);
        assert_eq!(
            controller.last_target(),
            Some(VLCPlayQueueContextMenuTarget::Background)
        );
        let play_item = controller
            .play_queue_menu()
            .items
            .iter()
            .find(|item| item.id == "play")
            .unwrap();
        let clear_item = controller
            .play_queue_menu()
            .items
            .iter()
            .find(|item| item.id == "clear")
            .unwrap();
        assert!(!play_item.enabled);
        assert!(clear_item.enabled);
    }

    #[test]
    fn background_target_disables_clear_when_table_empty() {
        let mut controller = VLCPlayQueueMenuController::new();
        let empty_table = Arc::new(PlayQueueTableView::new());
        controller.set_play_queue_table_view(Some(&empty_table));

        <VLCPlayQueueMenuController as VlcPlayQueueMenuControlling>::prepare_for_context_menu_target(
            &mut controller,
            VLCPlayQueueContextMenuTarget::Background,
        );

        let clear_item = controller
            .play_queue_menu()
            .items
            .iter()
            .find(|item| item.id == "clear")
            .unwrap();
        let add_item = controller
            .play_queue_menu()
            .items
            .iter()
            .find(|item| item.id == "add_files")
            .unwrap();
        assert!(!clear_item.enabled);
        assert!(add_item.enabled);
    }
}
