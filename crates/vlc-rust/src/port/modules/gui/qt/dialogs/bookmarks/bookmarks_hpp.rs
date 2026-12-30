//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/bookmarks/bookmarks.hpp`.
//!
//! Preserves upstream `videolan/vlc` LGPL-2.1-or-later / GPL-2.0-or-later provenance
//! (originally authored by Antoine Lejeune for the VideoLAN Qt bookmarks dialog).

use std::collections::BTreeSet;

use crate::prelude::*;

/// Header guard constant mirroring `#define QVLC_BOOKMARKS_H_ 1`.
pub const QVLC_BOOKMARKS_H_: i32 = 1;

/// Default Qt window role assigned to the bookmarks dialog.
pub const BOOKMARKS_WINDOW_ROLE: &str = "vlc-bookmarks";

/// Default dialog title for [`BookmarksDialog`].
pub const BOOKMARKS_DIALOG_TITLE: &str = "Edit Bookmarks";

/// Settings persistence key used for saving/restoring dialog geometry.
pub const BOOKMARKS_SETTINGS_KEY: &str = "Bookmarks";

/// Default bookmarks dialog width in logical pixels.
pub const BOOKMARKS_DEFAULT_WIDTH: u32 = 435;

/// Default bookmarks dialog height in logical pixels.
pub const BOOKMARKS_DEFAULT_HEIGHT: u32 = 280;

/// Simplified VLC player lifecycle state (`vlc_player_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

impl PlayerState {
    /// Returns `true` when bookmark creation is permitted (`state != Stopping && state != Stopped`).
    pub const fn can_create_bookmark(self) -> bool {
        !matches!(self, Self::Stopped | Self::Stopping)
    }
}

/// Qt interface context handle mirroring `qt_intf_t` parameters used by [`BookmarksDialog`].
#[derive(Debug, Clone, PartialEq)]
pub struct QtIntf {
    pub opacity: f32,
    pub player_state: PlayerState,
    pub current_time: VlcTick,
    pub current_media_title: String,
    pub has_media_library: bool,
}

impl Default for QtIntf {
    fn default() -> Self {
        Self {
            opacity: 1.0,
            player_state: PlayerState::Stopped,
            current_time: VLC_TICK_INVALID,
            current_media_title: String::new(),
            has_media_library: true,
        }
    }
}

/// Row/column index into a Qt item model (`QModelIndex`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct QModelIndex {
    pub row: Option<usize>,
    pub column: usize,
}

impl Default for QModelIndex {
    fn default() -> Self {
        Self::invalid()
    }
}

impl QModelIndex {
    /// Constructs an invalid `QModelIndex`.
    pub const fn invalid() -> Self {
        Self {
            row: None,
            column: 0,
        }
    }

    /// Constructs a valid `QModelIndex` pointing to `(row, column)`.
    pub const fn new(row: usize, column: usize) -> Self {
        Self {
            row: Some(row),
            column,
        }
    }

    /// Returns `true` when this index addresses a valid model row.
    pub const fn is_valid(&self) -> bool {
        self.row.is_some()
    }
}

/// Pure-Rust representation of a Qt push button (`QPushButton`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QPushButton {
    pub text: String,
    pub tooltip: String,
    pub enabled: bool,
}

impl QPushButton {
    /// Creates an enabled button with display text and tooltip.
    pub fn new(text: impl Into<String>, tooltip: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            tooltip: tooltip.into(),
            enabled: true,
        }
    }

    /// Updates the enabled state (`QWidget::setEnabled`).
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Returns `true` if the button is enabled.
    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }
}

/// Single media-library bookmark item managed by [`MLBookmarkModel`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BookmarkEntry {
    pub id: u64,
    pub name: String,
    pub time: VlcTick,
    pub description: String,
}

/// Media-library bookmark list model mirroring `MLBookmarkModel`.
#[derive(Debug, Clone, PartialEq)]
pub struct MLBookmarkModel {
    next_id: u64,
    entries: Vec<BookmarkEntry>,
    player_state: PlayerState,
    current_time: VlcTick,
    active_bookmark_id: Option<u64>,
    has_media_library: bool,
}

impl Default for MLBookmarkModel {
    fn default() -> Self {
        Self::new()
    }
}

impl MLBookmarkModel {
    /// Creates an empty bookmark model.
    pub fn new() -> Self {
        Self {
            next_id: 1,
            entries: Vec::new(),
            player_state: PlayerState::Stopped,
            current_time: VLC_TICK_INVALID,
            active_bookmark_id: None,
            has_media_library: true,
        }
    }

    /// Attaches player state and media-library availability from [`QtIntf`].
    pub fn attach_intf(&mut self, intf: &QtIntf) {
        self.player_state = intf.player_state;
        self.current_time = intf.current_time;
        self.has_media_library = intf.has_media_library;
    }

    /// Updates the associated player state.
    pub fn set_player_state(&mut self, state: PlayerState) {
        self.player_state = state;
    }

    /// Returns the associated player state.
    pub const fn player_state(&self) -> PlayerState {
        self.player_state
    }

    /// Updates the current playback timestamp (`vlc_tick_t`).
    pub fn set_current_time(&mut self, tick: VlcTick) {
        self.current_time = tick;
    }

    /// Returns the current playback timestamp (`vlc_tick_t`).
    pub const fn current_time(&self) -> VlcTick {
        self.current_time
    }

    /// Returns the number of bookmark rows (`QAbstractItemModel::rowCount`).
    pub fn row_count(&self) -> usize {
        self.entries.len()
    }

    /// Returns an immutable slice of all stored bookmarks.
    pub fn entries(&self) -> &[BookmarkEntry] {
        &self.entries
    }

    /// Inserts an explicit bookmark entry, returning its assigned row index.
    pub fn insert_entry(&mut self, name: impl Into<String>, time: VlcTick, description: impl Into<String>) -> usize {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let entry = BookmarkEntry {
            id,
            name: name.into(),
            time,
            description: description.into(),
        };
        self.entries.push(entry);
        self.entries.len() - 1
    }

    /// Adds a bookmark at the current player time (`MLBookmarkModel::add`).
    pub fn add(&mut self) -> VlcResult<usize> {
        if !self.has_media_library {
            return Err(VlcError::NoObj);
        }
        if !self.player_state.can_create_bookmark() {
            return Err(VlcError::InvalidArg(
                "cannot add bookmark while player is stopped or stopping".to_string(),
            ));
        }
        let tick = if self.current_time <= VLC_TICK_INVALID {
            VLC_TICK_0
        } else {
            self.current_time
        };
        let sec = sec_from_vlc_tick(tick.max(0));
        let name = format!("Bookmark #{} ({}s)", self.next_id, sec);
        Ok(self.insert_entry(name, tick, String::new()))
    }

    /// Removes bookmarks matching the provided model indexes (`MLBookmarkModel::remove`).
    pub fn remove(&mut self, indexes: &[QModelIndex]) -> usize {
        let rows: BTreeSet<usize> = indexes.iter().filter_map(|idx| idx.row).collect();
        if rows.is_empty() {
            return 0;
        }
        let mut removed = 0usize;
        for &row in rows.iter().rev() {
            if row < self.entries.len() {
                let entry = self.entries.remove(row);
                if self.active_bookmark_id == Some(entry.id) {
                    self.active_bookmark_id = None;
                }
                removed += 1;
            }
        }
        removed
    }

    /// Removes all bookmarks from the model (`MLBookmarkModel::clear`).
    pub fn clear(&mut self) {
        self.entries.clear();
        self.active_bookmark_id = None;
    }

    /// Activates/seeks to the bookmark at `index` (`MLBookmarkModel::select`).
    pub fn select(&mut self, index: &QModelIndex) -> VlcResult<BookmarkEntry> {
        let Some(row) = index.row else {
            return Err(VlcError::InvalidArg("invalid QModelIndex".to_string()));
        };
        let Some(entry) = self.entries.get(row).cloned() else {
            return Err(VlcError::NotFound(format!("bookmark row {row} out of range")));
        };
        self.active_bookmark_id = Some(entry.id);
        self.current_time = entry.time;
        Ok(entry)
    }

    /// Returns the most recently activated bookmark, if still present.
    pub fn active_bookmark(&self) -> Option<&BookmarkEntry> {
        let id = self.active_bookmark_id?;
        self.entries.iter().find(|e| e.id == id)
    }
}

/// Tree view and selection state mirroring `QTreeView` as configured in `BookmarksDialog`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QTreeView {
    pub root_is_decorated: bool,
    pub alternating_row_colors: bool,
    pub sorting_enabled: bool,
    selected_rows: BTreeSet<usize>,
}

impl Default for QTreeView {
    fn default() -> Self {
        Self::new()
    }
}

impl QTreeView {
    /// Creates a `QTreeView` with the defaults configured by `BookmarksDialog`.
    pub fn new() -> Self {
        Self {
            root_is_decorated: false,
            alternating_row_colors: true,
            sorting_enabled: true,
            selected_rows: BTreeSet::new(),
        }
    }

    /// Selects a single row, optionally keeping existing multi-selection (`ExtendedSelection`).
    pub fn select_row(&mut self, row: usize, extend: bool) {
        if !extend {
            self.selected_rows.clear();
        }
        self.selected_rows.insert(row);
    }

    /// Deselects a single row.
    pub fn deselect_row(&mut self, row: usize) {
        self.selected_rows.remove(&row);
    }

    /// Clears the current selection.
    pub fn clear_selection(&mut self) {
        self.selected_rows.clear();
    }

    /// Returns `true` when at least one row is selected (`QItemSelectionModel::hasSelection`).
    pub fn has_selection(&self) -> bool {
        !self.selected_rows.is_empty()
    }

    /// Returns selected row indexes (`QItemSelectionModel::selectedIndexes`).
    pub fn selected_indexes(&self) -> Vec<QModelIndex> {
        self.selected_rows
            .iter()
            .map(|&row| QModelIndex::new(row, 0))
            .collect()
    }
}

/// Base dialog frame state mirroring `QVLCFrame`.
#[derive(Debug, Clone, PartialEq)]
pub struct QVlcFrame {
    pub title: String,
    pub window_role: String,
    pub opacity: f32,
    pub width: u32,
    pub height: u32,
    pub visible: bool,
    pub update_count: u64,
    pub saved_settings_key: Option<String>,
}

impl Default for QVlcFrame {
    fn default() -> Self {
        Self {
            title: BOOKMARKS_DIALOG_TITLE.to_string(),
            window_role: BOOKMARKS_WINDOW_ROLE.to_string(),
            opacity: 1.0,
            width: BOOKMARKS_DEFAULT_WIDTH,
            height: BOOKMARKS_DEFAULT_HEIGHT,
            visible: false,
            update_count: 0,
            saved_settings_key: None,
        }
    }
}

impl QVlcFrame {
    /// Toggles visibility of the frame (`QVLCFrame::toggleVisible`).
    pub fn toggle_visible(&mut self) {
        self.visible = !self.visible;
    }

    /// Closes/hides the frame (`QWidget::close`).
    pub fn close(&mut self) {
        self.visible = false;
    }

    /// Triggers a visual/model repaint request (`QWidget::update`).
    pub fn update(&mut self) {
        self.update_count = self.update_count.saturating_add(1);
    }

    /// Restores widget geometry (`QVLCFrame::restoreWidgetPosition`).
    pub fn restore_widget_position(&mut self, key: &str, default_width: u32, default_height: u32) {
        if self.saved_settings_key.as_deref() != Some(key) {
            self.width = default_width;
            self.height = default_height;
        }
    }

    /// Saves widget geometry (`QVLCFrame::saveWidgetPosition`).
    pub fn save_widget_position(&mut self, key: impl Into<String>) {
        self.saved_settings_key = Some(key.into());
    }
}

/// Pure-Rust representation of `class BookmarksDialog : public QVLCFrame`
/// from `modules/gui/qt/dialogs/bookmarks/bookmarks.hpp`.
#[derive(Debug, Clone, PartialEq)]
pub struct BookmarksDialog {
    frame: QVlcFrame,
    intf: QtIntf,
    bookmarks_list: QTreeView,
    clear_button: QPushButton,
    del_button: QPushButton,
    add_button: QPushButton,
    m_model: MLBookmarkModel,
}

impl BookmarksDialog {
    /// Constructs a new `BookmarksDialog` (`BookmarksDialog::BookmarksDialog(qt_intf_t *)`).
    pub fn new(intf: QtIntf) -> Self {
        let mut frame = QVlcFrame::default();
        frame.opacity = intf.opacity.clamp(0.0, 1.0);
        frame.restore_widget_position(
            BOOKMARKS_SETTINGS_KEY,
            BOOKMARKS_DEFAULT_WIDTH,
            BOOKMARKS_DEFAULT_HEIGHT,
        );

        let mut m_model = MLBookmarkModel::new();
        m_model.attach_intf(&intf);

        let mut dialog = Self {
            frame,
            intf,
            bookmarks_list: QTreeView::new(),
            clear_button: QPushButton::new("Clear", "Delete all the bookmarks"),
            del_button: QPushButton::new("Delete", "Delete the selected item"),
            add_button: QPushButton::new("Create", "Create a new bookmark"),
            m_model,
        };
        dialog.update_buttons();
        dialog
    }

    /// Toggles dialog visibility, refreshing when becoming visible (`BookmarksDialog::toggleVisible`).
    pub fn toggle_visible(&mut self) {
        if !self.frame.visible {
            self.frame.update();
            self.update_buttons();
        }
        self.frame.toggle_visible();
    }

    /// Returns `true` if the dialog is currently visible.
    pub const fn is_visible(&self) -> bool {
        self.frame.visible
    }

    /// Closes the dialog (`QWidget::close`).
    pub fn close(&mut self) {
        self.frame.close();
    }

    /// Creates a new bookmark at the current playback position (`BookmarksDialog::add`).
    pub fn add(&mut self) -> VlcResult<usize> {
        let row = self.m_model.add()?;
        self.update_buttons();
        Ok(row)
    }

    /// Deletes all currently selected bookmarks (`BookmarksDialog::del`).
    pub fn del(&mut self) -> usize {
        let selected = self.bookmarks_list.selected_indexes();
        let removed = self.m_model.remove(&selected);
        self.bookmarks_list.clear_selection();
        self.update_buttons();
        removed
    }

    /// Deletes all bookmarks (`BookmarksDialog::clear`).
    pub fn clear(&mut self) {
        self.m_model.clear();
        self.bookmarks_list.clear_selection();
        self.update_buttons();
    }

    /// Extracts a snapshot of the current bookmarks (`BookmarksDialog::extract`).
    pub fn extract(&self) -> Vec<BookmarkEntry> {
        self.m_model.entries().to_vec()
    }

    /// Activates the bookmark at `index`, seeking the model (`BookmarksDialog::activateItem`).
    pub fn activate_item(&mut self, index: &QModelIndex) -> VlcResult<BookmarkEntry> {
        let entry = self.m_model.select(index)?;
        self.intf.current_time = entry.time;
        Ok(entry)
    }

    /// Synchronizes button enabled states with player state, row count, and selection
    /// (`BookmarksDialog::updateButtons`).
    pub fn update_buttons(&mut self) {
        let current_state = self.m_model.player_state();
        self.add_button
            .set_enabled(current_state.can_create_bookmark());
        self.clear_button.set_enabled(self.m_model.row_count() > 0);
        self.del_button
            .set_enabled(self.bookmarks_list.has_selection());
    }

    /// Updates player playback state and refreshes button availability.
    pub fn set_player_state(&mut self, state: PlayerState) {
        self.intf.player_state = state;
        self.m_model.set_player_state(state);
        self.update_buttons();
    }

    /// Updates the current player timestamp (`vlc_tick_t`).
    pub fn set_current_time(&mut self, tick: VlcTick) {
        self.intf.current_time = tick;
        self.m_model.set_current_time(tick);
    }

    /// Selects a valid row in `bookmarksList` and updates button states.
    pub fn select_row(&mut self, row: usize, extend: bool) -> VlcResult<()> {
        if row >= self.m_model.row_count() {
            return Err(VlcError::NotFound(format!("bookmark row {row} out of range")));
        }
        self.bookmarks_list.select_row(row, extend);
        self.update_buttons();
        Ok(())
    }

    /// Clears selection in `bookmarksList` and updates button states.
    pub fn clear_selection(&mut self) {
        self.bookmarks_list.clear_selection();
        self.update_buttons();
    }

    /// Returns a reference to the underlying [`QVlcFrame`].
    pub const fn frame(&self) -> &QVlcFrame {
        &self.frame
    }

    /// Returns a reference to the underlying [`MLBookmarkModel`].
    pub const fn model(&self) -> &MLBookmarkModel {
        &self.m_model
    }

    /// Returns a mutable reference to the underlying [`MLBookmarkModel`].
    pub fn model_mut(&mut self) -> &mut MLBookmarkModel {
        &mut self.m_model
    }

    /// Returns a reference to the `bookmarksList` [`QTreeView`].
    pub const fn bookmarks_list(&self) -> &QTreeView {
        &self.bookmarks_list
    }

    /// Returns a reference to `addButton`.
    pub const fn add_button(&self) -> &QPushButton {
        &self.add_button
    }

    /// Returns a reference to `delButton`.
    pub const fn del_button(&self) -> &QPushButton {
        &self.del_button
    }

    /// Returns a reference to `clearButton`.
    pub const fn clear_button(&self) -> &QPushButton {
        &self.clear_button
    }
}

impl Drop for BookmarksDialog {
    fn drop(&mut self) {
        self.frame.save_widget_position(BOOKMARKS_SETTINGS_KEY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_button_states_reflect_stopped_empty_model() {
        let dialog = BookmarksDialog::new(QtIntf::default());
        assert_eq!(QVLC_BOOKMARKS_H_, 1);
        assert_eq!(dialog.frame().title, BOOKMARKS_DIALOG_TITLE);
        assert_eq!(dialog.frame().window_role, BOOKMARKS_WINDOW_ROLE);
        assert_eq!(dialog.frame().width, BOOKMARKS_DEFAULT_WIDTH);
        assert_eq!(dialog.frame().height, BOOKMARKS_DEFAULT_HEIGHT);
        assert!(!dialog.is_visible());
        assert!(!dialog.add_button().is_enabled());
        assert!(!dialog.clear_button().is_enabled());
        assert!(!dialog.del_button().is_enabled());
    }

    #[test]
    fn add_select_delete_and_clear_update_buttons_and_model() {
        let intf = QtIntf {
            opacity: 0.9,
            player_state: PlayerState::Playing,
            current_time: vlc_tick_from_sec(42),
            current_media_title: "Sample".to_string(),
            has_media_library: true,
        };
        let mut dialog = BookmarksDialog::new(intf);
        assert!(dialog.add_button().is_enabled());

        let r0 = dialog.add().expect("add first bookmark");
        dialog.set_current_time(vlc_tick_from_sec(90));
        let r1 = dialog.add().expect("add second bookmark");
        assert_eq!((r0, r1), (0, 1));
        assert_eq!(dialog.model().row_count(), 2);
        assert!(dialog.clear_button().is_enabled());
        assert!(!dialog.del_button().is_enabled());

        dialog.select_row(0, false).expect("select row 0");
        assert!(dialog.del_button().is_enabled());
        let removed = dialog.del();
        assert_eq!(removed, 1);
        assert_eq!(dialog.model().row_count(), 1);
        assert!(!dialog.del_button().is_enabled());
        assert!(dialog.clear_button().is_enabled());

        dialog.clear();
        assert_eq!(dialog.model().row_count(), 0);
        assert!(!dialog.clear_button().is_enabled());
    }

    #[test]
    fn activate_item_and_extract_track_timestamps() {
        let intf = QtIntf {
            player_state: PlayerState::Paused,
            current_time: vlc_tick_from_ms(12_500),
            ..QtIntf::default()
        };
        let mut dialog = BookmarksDialog::new(intf);
        dialog.add().expect("bookmark added while paused");

        let extracted = dialog.extract();
        assert_eq!(extracted.len(), 1);
        assert_eq!(extracted[0].time, vlc_tick_from_ms(12_500));

        let activated = dialog
            .activate_item(&QModelIndex::new(0, 0))
            .expect("activate bookmark 0");
        assert_eq!(activated.time, vlc_tick_from_ms(12_500));
        assert_eq!(
            dialog.model().active_bookmark().map(|b| b.id),
            Some(activated.id)
        );
        assert!(dialog.activate_item(&QModelIndex::invalid()).is_err());
    }

    #[test]
    fn toggle_visible_updates_only_when_showing_and_respects_stopping_state() {
        let mut dialog = BookmarksDialog::new(QtIntf {
            player_state: PlayerState::Stopping,
            ..QtIntf::default()
        });
        assert!(!dialog.add_button().is_enabled());
        assert!(dialog.add().is_err());

        dialog.toggle_visible();
        assert!(dialog.is_visible());
        assert_eq!(dialog.frame().update_count, 1);

        dialog.toggle_visible();
        assert!(!dialog.is_visible());
        assert_eq!(dialog.frame().update_count, 1);
    }
}
