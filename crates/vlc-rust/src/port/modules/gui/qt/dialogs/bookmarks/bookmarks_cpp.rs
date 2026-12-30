//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/bookmarks/bookmarks.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/dialogs/bookmarks/bookmarks.cpp`
//! - Copyright (C) 2007-2008 the VideoLAN team
//! - Author: Antoine Lejeune <phytos@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later)

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Default window title for the bookmarks dialog (`qtr("Edit Bookmarks")`).
pub const BOOKMARKS_WINDOW_TITLE: &str = "Edit Bookmarks";
/// Window role set on the bookmarks tool dialog.
pub const BOOKMARKS_WINDOW_ROLE: &str = "vlc-bookmarks";
/// Config key used when saving/restoring dialog geometry.
pub const BOOKMARKS_CONFIG_NAME: &str = "Bookmarks";
/// Default dialog dimensions (`QSize(435, 280)`).
pub const BOOKMARKS_DEFAULT_SIZE: Size = Size {
    width: 435,
    height: 280,
};
/// Interface variable name for window opacity.
pub const QT_OPACITY_VAR: &str = "qt-opacity";
/// Default window opacity when `qt-opacity` is unset.
pub const QT_OPACITY_DEFAULT: f32 = 1.0;

/// Player playback state corresponding to `enum vlc_player_state`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// Qt window flags used by `BookmarksDialog` (`Qt::Tool`, etc.).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowFlag {
    Tool,
}

/// Box layout orientation (`Qt::Vertical`, `Qt::Horizontal`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Orientation {
    Horizontal,
    Vertical,
}

/// Sort order for `QTreeView::sortByColumn`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SortOrder {
    #[default]
    AscendingOrder,
    DescendingOrder,
}

/// Button roles in `QDialogButtonBox`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ButtonRole {
    ActionRole,
    ResetRole,
    RejectRole,
}

/// Item view selection mode (`QAbstractItemView::SelectionMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SelectionMode {
    NoSelection,
    SingleSelection,
    MultiSelection,
    ExtendedSelection,
    ContiguousSelection,
}

/// Item view selection behavior (`QAbstractItemView::SelectionBehavior`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SelectionBehavior {
    SelectItems,
    SelectRows,
    SelectColumns,
}

/// Bitmask mirroring `QAbstractItemView::EditTriggers`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct EditTriggers(pub u32);

impl EditTriggers {
    pub const NONE: Self = Self(0);
    pub const SELECTED_CLICKED: Self = Self(1 << 0);
    pub const DOUBLE_CLICKED: Self = Self(1 << 1);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }
}

/// 2D widget size (`QSize`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

/// 2D widget position (`QPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// Stored window geometry for `restoreWidgetPosition` / `saveWidgetPosition`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WidgetGeometry {
    pub size: Size,
    pub pos: Point,
}

/// Push-button state (`QPushButton`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PushButton {
    pub text: String,
    pub tooltip: String,
    pub role: ButtonRole,
    pub enabled: bool,
}

impl PushButton {
    pub fn new(text: impl Into<String>, tooltip: impl Into<String>, role: ButtonRole) -> Self {
        Self {
            text: text.into(),
            tooltip: tooltip.into(),
            role,
            enabled: true,
        }
    }
}

/// Model index (`QModelIndex`) identifying a row/column pair.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct ModelIndex {
    pub row: usize,
    pub column: usize,
}

impl ModelIndex {
    pub const fn new(row: usize, column: usize) -> Self {
        Self { row, column }
    }
}

/// Individual media bookmark record exposed by `MLBookmarkModel`.
#[derive(Debug, Clone, PartialEq)]
pub struct BookmarkEntry {
    pub id: u64,
    pub name: String,
    pub time: VlcTick,
    pub position: f64,
    pub description: String,
}

/// Pure-Rust representation of `MLBookmarkModel` interactions driven by `BookmarksDialog`.
#[derive(Debug, Clone)]
pub struct BookmarkModel {
    player_state: VlcPlayerState,
    media_lib_id: Option<u64>,
    current_time: VlcTick,
    current_position: f64,
    bookmarks: Vec<BookmarkEntry>,
    selected_bookmark_id: Option<u64>,
    next_id: u64,
    sort_column: i32,
    sort_order: SortOrder,
}

impl Default for BookmarkModel {
    fn default() -> Self {
        Self {
            player_state: VlcPlayerState::Stopped,
            media_lib_id: None,
            current_time: VLC_TICK_INVALID,
            current_position: 0.0,
            bookmarks: Vec::new(),
            selected_bookmark_id: None,
            next_id: 1,
            sort_column: -1,
            sort_order: SortOrder::AscendingOrder,
        }
    }
}

impl BookmarkModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_player_state(&mut self, state: VlcPlayerState) {
        self.player_state = state;
    }

    pub fn player_state(&self) -> VlcPlayerState {
        self.player_state
    }

    pub fn set_media_library(&mut self, media_lib_id: Option<u64>) {
        self.media_lib_id = media_lib_id;
    }

    pub fn media_library(&self) -> Option<u64> {
        self.media_lib_id
    }

    pub fn set_playback_position(&mut self, time: VlcTick, position: f64) {
        self.current_time = time;
        self.current_position = position.clamp(0.0, 1.0);
    }

    pub fn current_time(&self) -> VlcTick {
        self.current_time
    }

    pub fn current_position(&self) -> f64 {
        self.current_position
    }

    pub fn row_count(&self) -> usize {
        self.bookmarks.len()
    }

    pub fn entries(&self) -> &[BookmarkEntry] {
        &self.bookmarks
    }

    pub fn selected_bookmark_id(&self) -> Option<u64> {
        self.selected_bookmark_id
    }

    /// Adds a bookmark at the current player time/position (`MLBookmarkModel::add`).
    pub fn add(&mut self) -> VlcResult<u64> {
        if matches!(
            self.player_state,
            VlcPlayerState::Stopped | VlcPlayerState::Stopping
        ) {
            return Err(VlcError::Generic(
                "cannot create bookmark when player is stopped or stopping".to_string(),
            ));
        }

        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let time = if self.current_time == VLC_TICK_INVALID {
            VLC_TICK_0
        } else {
            self.current_time
        };

        self.bookmarks.push(BookmarkEntry {
            id,
            name: format!("Bookmark {id}"),
            time,
            position: self.current_position,
            description: String::new(),
        });
        Ok(id)
    }

    /// Removes bookmarks for the supplied model indexes (`MLBookmarkModel::remove`).
    pub fn remove(&mut self, indexes: &[ModelIndex]) -> usize {
        let mut unique_rows = BTreeSet::new();
        for idx in indexes {
            if idx.row < self.bookmarks.len() {
                unique_rows.insert(idx.row);
            }
        }

        let removed = unique_rows.len();
        for row in unique_rows.into_iter().rev() {
            let entry = self.bookmarks.remove(row);
            if self.selected_bookmark_id == Some(entry.id) {
                self.selected_bookmark_id = None;
            }
        }
        removed
    }

    /// Clears all bookmarks (`MLBookmarkModel::clear`).
    pub fn clear(&mut self) {
        self.bookmarks.clear();
        self.selected_bookmark_id = None;
    }

    /// Activates/seeks to the bookmark at `index` (`MLBookmarkModel::select`).
    pub fn select(&mut self, index: ModelIndex) -> VlcResult<&BookmarkEntry> {
        let Some(entry) = self.bookmarks.get(index.row) else {
            return Err(VlcError::NotFound(format!(
                "bookmark row {} out of range",
                index.row
            )));
        };

        self.selected_bookmark_id = Some(entry.id);
        self.current_time = entry.time;
        self.current_position = entry.position;

        Ok(&self.bookmarks[index.row])
    }

    /// Sorts bookmarks by column (`-1` preserves default model order).
    pub fn sort(&mut self, column: i32, order: SortOrder) {
        self.sort_column = column;
        self.sort_order = order;

        match column {
            0 => self.bookmarks.sort_by(|a, b| a.name.cmp(&b.name)),
            1 => self.bookmarks.sort_by(|a, b| a.time.cmp(&b.time)),
            2 => self.bookmarks.sort_by(|a, b| {
                a.position
                    .partial_cmp(&b.position)
                    .unwrap_or(std::cmp::Ordering::Equal)
            }),
            3 => self
                .bookmarks
                .sort_by(|a, b| a.description.cmp(&b.description)),
            _ => return,
        }

        if order == SortOrder::DescendingOrder {
            self.bookmarks.reverse();
        }
    }
}

/// Pure-Rust representation of the `QTreeView` and its `QItemSelectionModel` in `BookmarksDialog`.
#[derive(Debug, Clone)]
pub struct BookmarksTreeView {
    pub root_is_decorated: bool,
    pub alternating_row_colors: bool,
    pub sort_column: i32,
    pub sort_order: SortOrder,
    pub sorting_enabled: bool,
    pub selection_mode: SelectionMode,
    pub selection_behavior: SelectionBehavior,
    pub edit_triggers: EditTriggers,
    pub size: Size,
    selected_rows: BTreeSet<usize>,
}

impl Default for BookmarksTreeView {
    fn default() -> Self {
        Self {
            root_is_decorated: false,
            alternating_row_colors: true,
            sort_column: -1,
            sort_order: SortOrder::AscendingOrder,
            sorting_enabled: true,
            selection_mode: SelectionMode::ExtendedSelection,
            selection_behavior: SelectionBehavior::SelectRows,
            edit_triggers: EditTriggers::SELECTED_CLICKED.union(EditTriggers::DOUBLE_CLICKED),
            size: Size {
                width: 256,
                height: 192,
            },
            selected_rows: BTreeSet::new(),
        }
    }
}

impl BookmarksTreeView {
    pub fn has_selection(&self) -> bool {
        !self.selected_rows.is_empty()
    }

    pub fn selected_indexes(&self) -> Vec<ModelIndex> {
        self.selected_rows
            .iter()
            .map(|&row| ModelIndex::new(row, 0))
            .collect()
    }

    pub fn set_selected_rows(&mut self, rows: &[usize], row_count: usize) {
        self.selected_rows.clear();
        for &row in rows {
            if row < row_count {
                self.selected_rows.insert(row);
            }
        }
    }

    pub fn clear_selection(&mut self) {
        self.selected_rows.clear();
    }
}

/// Lightweight Qt interface context (`qt_intf_t`) supplying opacity, player, media library, and
/// persistent widget position storage.
#[derive(Debug, Clone)]
pub struct QtIntf {
    pub qt_opacity: f32,
    pub player_state: VlcPlayerState,
    pub media_lib_id: Option<u64>,
    pub widget_positions: Arc<Mutex<HashMap<String, WidgetGeometry>>>,
}

impl Default for QtIntf {
    fn default() -> Self {
        Self {
            qt_opacity: QT_OPACITY_DEFAULT,
            player_state: VlcPlayerState::Stopped,
            media_lib_id: None,
            widget_positions: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

impl QtIntf {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `var_InheritFloat(p_intf, name)`.
    pub fn var_inherit_float(&self, name: &str) -> f32 {
        match name {
            QT_OPACITY_VAR => self.qt_opacity.clamp(0.0, 1.0),
            _ => 0.0,
        }
    }
}

/// Bookmarks management dialog (`BookmarksDialog` extending `QVLCFrame`).
#[derive(Debug)]
pub struct BookmarksDialog {
    window_flags: Vec<WindowFlag>,
    window_opacity: f32,
    window_title: String,
    window_role: String,
    visible: bool,
    update_count: u64,
    geometry_updated: bool,
    geometry: WidgetGeometry,
    buttons_orientation: Orientation,
    add_button: PushButton,
    del_button: PushButton,
    clear_button: PushButton,
    close_button: PushButton,
    bookmarks_list: BookmarksTreeView,
    model: BookmarkModel,
    widget_positions: Arc<Mutex<HashMap<String, WidgetGeometry>>>,
}

impl BookmarksDialog {
    /// Constructs a `BookmarksDialog` from `qt_intf_t` (`BookmarksDialog::BookmarksDialog`).
    pub fn new(intf: &QtIntf) -> Self {
        let mut model = BookmarkModel::new();
        model.set_player_state(intf.player_state);
        model.set_media_library(intf.media_lib_id);

        let mut bookmarks_list = BookmarksTreeView::default();
        bookmarks_list.sort_column = -1;
        bookmarks_list.sort_order = SortOrder::AscendingOrder;

        let mut dialog = Self {
            window_flags: vec![WindowFlag::Tool],
            window_opacity: intf.var_inherit_float(QT_OPACITY_VAR),
            window_title: BOOKMARKS_WINDOW_TITLE.to_string(),
            window_role: BOOKMARKS_WINDOW_ROLE.to_string(),
            visible: false,
            update_count: 0,
            geometry_updated: false,
            geometry: WidgetGeometry {
                size: BOOKMARKS_DEFAULT_SIZE,
                pos: Point::default(),
            },
            buttons_orientation: Orientation::Vertical,
            add_button: PushButton::new(
                "Create",
                "Create a new bookmark",
                ButtonRole::ActionRole,
            ),
            del_button: PushButton::new(
                "Delete",
                "Delete the selected item",
                ButtonRole::ActionRole,
            ),
            clear_button: PushButton::new(
                "Clear",
                "Delete all the bookmarks",
                ButtonRole::ResetRole,
            ),
            close_button: PushButton::new("&Close", "", ButtonRole::RejectRole),
            bookmarks_list,
            model,
            widget_positions: Arc::clone(&intf.widget_positions),
        };

        dialog.update_buttons();
        dialog.restore_widget_position(
            BOOKMARKS_CONFIG_NAME,
            BOOKMARKS_DEFAULT_SIZE,
            Point::default(),
        );
        dialog.update_geometry();
        dialog
    }

    /// Updates enabled state of Create / Delete / Clear buttons (`BookmarksDialog::updateButtons`).
    pub fn update_buttons(&mut self) {
        let current_state = self.model.player_state();
        self.add_button.enabled = current_state != VlcPlayerState::Stopping
            && current_state != VlcPlayerState::Stopped;

        self.clear_button.enabled = self.model.row_count() > 0;
        self.del_button.enabled = self.bookmarks_list.has_selection();
    }

    /// Slot `BookmarksDialog::add()`.
    pub fn add(&mut self) -> VlcResult<u64> {
        let id = self.model.add()?;
        self.update_buttons();
        Ok(id)
    }

    /// Slot `BookmarksDialog::del()`.
    pub fn del(&mut self) -> usize {
        let selected = self.bookmarks_list.selected_indexes();
        let removed = self.model.remove(&selected);
        self.bookmarks_list.clear_selection();
        self.update_buttons();
        removed
    }

    /// Slot `BookmarksDialog::clear()`.
    pub fn clear(&mut self) {
        self.model.clear();
        self.bookmarks_list.clear_selection();
        self.update_buttons();
    }

    /// Slot `BookmarksDialog::extract()` (upstream placeholder `// TODO`).
    pub fn extract(&mut self) {}

    /// Slot `BookmarksDialog::activateItem(const QModelIndex&)`.
    pub fn activate_item(&mut self, index: ModelIndex) -> VlcResult<&BookmarkEntry> {
        self.model.select(index)
    }

    /// Toggles visibility, refreshing contents before showing (`BookmarksDialog::toggleVisible`).
    pub fn toggle_visible(&mut self) {
        if !self.visible {
            self.update();
        }
        self.visible = !self.visible;
    }

    /// Hides the dialog (`QVLCFrame::close`).
    pub fn close(&mut self) {
        self.visible = false;
    }

    /// Triggers a repaint/update (`QWidget::update`).
    pub fn update(&mut self) {
        self.update_count = self.update_count.saturating_add(1);
    }

    /// Notifies layout geometry recalculation (`QWidget::updateGeometry`).
    pub fn update_geometry(&mut self) {
        self.geometry_updated = true;
    }

    /// Restores saved dialog geometry or falls back to `default_size` / `default_pos`.
    pub fn restore_widget_position(
        &mut self,
        name: &str,
        default_size: Size,
        default_pos: Point,
    ) -> bool {
        if let Ok(store) = self.widget_positions.lock() {
            if let Some(&saved) = store.get(name) {
                self.geometry = saved;
                return true;
            }
        }
        self.geometry = WidgetGeometry {
            size: default_size,
            pos: default_pos,
        };
        false
    }

    /// Persists current dialog geometry (`QVLCFrame::saveWidgetPosition`).
    pub fn save_widget_position(&self, name: &str) {
        if let Ok(mut store) = self.widget_positions.lock() {
            store.insert(name.to_string(), self.geometry);
        }
    }

    /// Updates the player state and refreshes button enablement.
    pub fn set_player_state(&mut self, state: VlcPlayerState) {
        self.model.set_player_state(state);
        self.update_buttons();
    }

    /// Updates current playback timestamp/position on the underlying model.
    pub fn set_playback_position(&mut self, time: VlcTick, position: f64) {
        self.model.set_playback_position(time, position);
    }

    /// Selects tree view rows and emits selection-changed button updates.
    pub fn select_rows(&mut self, rows: &[usize]) {
        self.bookmarks_list
            .set_selected_rows(rows, self.model.row_count());
        self.update_buttons();
    }

    /// Clears tree view selection and refreshes button states.
    pub fn clear_selection(&mut self) {
        self.bookmarks_list.clear_selection();
        self.update_buttons();
    }

    pub fn set_geometry(&mut self, geometry: WidgetGeometry) {
        self.geometry = geometry;
    }

    pub fn geometry(&self) -> WidgetGeometry {
        self.geometry
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn update_count(&self) -> u64 {
        self.update_count
    }

    pub fn geometry_updated(&self) -> bool {
        self.geometry_updated
    }

    pub fn window_flags(&self) -> &[WindowFlag] {
        &self.window_flags
    }

    pub fn window_opacity(&self) -> f32 {
        self.window_opacity
    }

    pub fn window_title(&self) -> &str {
        &self.window_title
    }

    pub fn window_role(&self) -> &str {
        &self.window_role
    }

    pub fn buttons_orientation(&self) -> Orientation {
        self.buttons_orientation
    }

    pub fn add_button(&self) -> &PushButton {
        &self.add_button
    }

    pub fn del_button(&self) -> &PushButton {
        &self.del_button
    }

    pub fn clear_button(&self) -> &PushButton {
        &self.clear_button
    }

    pub fn close_button(&self) -> &PushButton {
        &self.close_button
    }

    pub fn bookmarks_list(&self) -> &BookmarksTreeView {
        &self.bookmarks_list
    }

    pub fn model(&self) -> &BookmarkModel {
        &self.model
    }

    pub fn model_mut(&mut self) -> &mut BookmarkModel {
        &mut self.model
    }
}

impl Drop for BookmarksDialog {
    fn drop(&mut self) {
        self.save_widget_position(BOOKMARKS_CONFIG_NAME);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_dialog_properties_and_button_states() {
        let intf = QtIntf {
            qt_opacity: 0.85,
            player_state: VlcPlayerState::Stopped,
            media_lib_id: Some(42),
            ..QtIntf::default()
        };
        let dialog = BookmarksDialog::new(&intf);

        assert_eq!(dialog.window_flags(), &[WindowFlag::Tool]);
        assert!((dialog.window_opacity() - 0.85).abs() < f32::EPSILON);
        assert_eq!(dialog.window_title(), "Edit Bookmarks");
        assert_eq!(dialog.window_role(), "vlc-bookmarks");
        assert_eq!(dialog.buttons_orientation(), Orientation::Vertical);
        assert_eq!(dialog.geometry().size, BOOKMARKS_DEFAULT_SIZE);
        assert!(dialog.geometry_updated());

        assert!(!dialog.add_button().enabled);
        assert!(!dialog.del_button().enabled);
        assert!(!dialog.clear_button().enabled);
        assert!(dialog.close_button().enabled);
        assert_eq!(dialog.model().media_library(), Some(42));

        let view = dialog.bookmarks_list();
        assert!(!view.root_is_decorated);
        assert!(view.alternating_row_colors);
        assert_eq!(view.sort_column, -1);
        assert!(view.sorting_enabled);
        assert_eq!(view.selection_mode, SelectionMode::ExtendedSelection);
        assert_eq!(view.selection_behavior, SelectionBehavior::SelectRows);
        assert!(view.edit_triggers.contains(EditTriggers::SELECTED_CLICKED));
        assert!(view.edit_triggers.contains(EditTriggers::DOUBLE_CLICKED));
    }

    #[test]
    fn add_select_delete_and_clear_update_buttons() {
        let intf = QtIntf {
            player_state: VlcPlayerState::Playing,
            ..QtIntf::default()
        };
        let mut dialog = BookmarksDialog::new(&intf);

        assert!(dialog.add_button().enabled);
        assert!(!dialog.clear_button().enabled);
        assert!(!dialog.del_button().enabled);

        dialog.set_playback_position(vlc_tick_from_sec(12), 0.25);
        let id1 = dialog.add().expect("add while playing should succeed");
        dialog.set_playback_position(vlc_tick_from_sec(30), 0.60);
        let id2 = dialog.add().expect("second add should succeed");
        assert_ne!(id1, id2);
        assert_eq!(dialog.model().row_count(), 2);
        assert!(dialog.clear_button().enabled);
        assert!(!dialog.del_button().enabled);

        dialog.select_rows(&[0]);
        assert!(dialog.del_button().enabled);

        let activated = dialog
            .activate_item(ModelIndex::new(0, 0))
            .expect("row 0 exists");
        assert_eq!(activated.time, vlc_tick_from_sec(12));
        assert_eq!(dialog.model().current_time(), vlc_tick_from_sec(12));

        assert_eq!(dialog.del(), 1);
        assert_eq!(dialog.model().row_count(), 1);
        assert!(!dialog.del_button().enabled);
        assert!(dialog.clear_button().enabled);

        dialog.clear();
        assert_eq!(dialog.model().row_count(), 0);
        assert!(!dialog.clear_button().enabled);

        dialog.set_player_state(VlcPlayerState::Stopping);
        assert!(!dialog.add_button().enabled);
        assert!(dialog.add().is_err());
    }

    #[test]
    fn toggle_visible_updates_only_when_showing_and_drop_saves_geometry() {
        let intf = QtIntf::new();
        {
            let mut dialog = BookmarksDialog::new(&intf);
            assert!(!dialog.is_visible());
            assert_eq!(dialog.update_count(), 0);

            dialog.toggle_visible();
            assert!(dialog.is_visible());
            assert_eq!(dialog.update_count(), 1);

            dialog.toggle_visible();
            assert!(!dialog.is_visible());
            assert_eq!(dialog.update_count(), 1);

            dialog.toggle_visible();
            assert!(dialog.is_visible());
            assert_eq!(dialog.update_count(), 2);
            dialog.close();
            assert!(!dialog.is_visible());

            dialog.set_geometry(WidgetGeometry {
                size: Size {
                    width: 600,
                    height: 400,
                },
                pos: Point { x: 100, y: 120 },
            });
        }

        let dialog2 = BookmarksDialog::new(&intf);
        assert_eq!(
            dialog2.geometry(),
            WidgetGeometry {
                size: Size {
                    width: 600,
                    height: 400,
                },
                pos: Point { x: 100, y: 120 },
            }
        );
    }

    #[test]
    fn model_sort_and_multi_index_remove() {
        let mut model = BookmarkModel::new();
        model.set_player_state(VlcPlayerState::Paused);

        model.set_playback_position(vlc_tick_from_sec(10), 0.1);
        model.add().expect("add 1");
        model.set_playback_position(vlc_tick_from_sec(50), 0.5);
        model.add().expect("add 2");
        model.set_playback_position(vlc_tick_from_sec(25), 0.25);
        model.add().expect("add 3");

        model.sort(1, SortOrder::DescendingOrder);
        let times: Vec<VlcTick> = model.entries().iter().map(|e| e.time).collect();
        assert_eq!(
            times,
            vec![
                vlc_tick_from_sec(50),
                vlc_tick_from_sec(25),
                vlc_tick_from_sec(10)
            ]
        );

        let removed = model.remove(&[
            ModelIndex::new(0, 0),
            ModelIndex::new(0, 1),
            ModelIndex::new(2, 0),
            ModelIndex::new(99, 0),
        ]);
        assert_eq!(removed, 2);
        assert_eq!(model.row_count(), 1);
        assert_eq!(model.entries()[0].time, vlc_tick_from_sec(25));
    }
}
