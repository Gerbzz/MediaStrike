//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/windows/controlsbar/VLCBookmarksPopoverController.m`.
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Upstream license: GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`; compatible with `LGPL-2.1-or-later` crate metadata).

use crate::prelude::*;

/// Notification emitted when the bookmarks data source contents change.
pub const VLC_BOOKMARKS_DID_CHANGE_NOTIFICATION: &str = "VLCBookmarksDidChangeNotification";
/// Notification emitted when player capabilities (such as seekability) change.
pub const VLC_PLAYER_CAPABILITIES_CHANGED: &str = "VLCPlayerCapabilitiesChanged";
/// Notification emitted when playback time or position changes.
pub const VLC_PLAYER_TIME_AND_POSITION_CHANGED: &str = "VLCPlayerTimeAndPositionChanged";

/// Table column identifier for the bookmark name (`VLCBookmarksTableViewNameTableColumnIdentifier`).
pub const VLC_BOOKMARKS_TABLE_VIEW_NAME_COLUMN_ID: &str = "name";
/// Table column identifier for the bookmark timestamp (`VLCBookmarksTableViewTimeTableColumnIdentifier`).
pub const VLC_BOOKMARKS_TABLE_VIEW_TIME_COLUMN_ID: &str = "time_offset";

/// Localized UI strings used by `VLCBookmarksPopoverController`.
pub const BOOKMARKS_ACCESSIBILITY_LABEL: &str = "Bookmarks";
pub const BOOKMARKS_NAME_COLUMN_TITLE: &str = "Name";
pub const BOOKMARKS_TIME_COLUMN_TITLE: &str = "Time";
pub const ADD_BOOKMARK_BUTTON_TITLE: &str = "Add Bookmark";
pub const MANAGE_BOOKMARKS_BUTTON_TITLE: &str = "Manage Bookmarks\u{2026}";
pub const EMPTY_NO_BOOKMARKS_TEXT: &str = "No bookmarks yet";
pub const EMPTY_UNAVAILABLE_MEDIA_TEXT: &str = "Bookmarks are unavailable for this media";

/// Spacing and sizing constants from `VLCUIUnits` and `VLCPlaybackPopoverTableView`.
pub const UI_SMALL_SPACING: f64 = 4.0;
pub const UI_MEDIUM_SPACING: f64 = 8.0;
pub const UI_LARGE_SPACING: f64 = 16.0;
pub const UI_EXTRA_LARGE_SPACING: f64 = UI_LARGE_SPACING + UI_MEDIUM_SPACING;
pub const PLAYBACK_POPOVER_ROW_HEIGHT: f64 = UI_EXTRA_LARGE_SPACING;
pub const PLAYBACK_SETTINGS_POPOVER_MINIMUM_CONTENT_WIDTH: f64 = UI_SMALL_SPACING * 75.0;
pub const PLAYBACK_POPOVER_NAME_COLUMN_WIDTH: f64 = UI_SMALL_SPACING * 55.0;
pub const PLAYBACK_POPOVER_TIME_COLUMN_WIDTH: f64 = UI_SMALL_SPACING * 19.0;
pub const MAX_VISIBLE_BOOKMARK_ROWS: usize = 12;

/// Notification kinds observed by `VlcBookmarksPopoverController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PopoverNotification {
    BookmarksDidChange,
    PlayerCapabilitiesChanged,
    PlayerTimeAndPositionChanged,
    Other(String),
}

impl PopoverNotification {
    /// Returns the canonical upstream notification name string.
    pub fn name(&self) -> &str {
        match self {
            Self::BookmarksDidChange => VLC_BOOKMARKS_DID_CHANGE_NOTIFICATION,
            Self::PlayerCapabilitiesChanged => VLC_PLAYER_CAPABILITIES_CHANGED,
            Self::PlayerTimeAndPositionChanged => VLC_PLAYER_TIME_AND_POSITION_CHANGED,
            Self::Other(s) => s.as_str(),
        }
    }
}

/// Target object category for a registered notification observer.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ObserverTarget {
    DataSource,
    PlayerController,
}

/// Record of an `NSNotificationCenter` observer registration.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ObserverRegistration {
    pub notification: &'static str,
    pub selector: &'static str,
    pub target: ObserverTarget,
}

/// Bookmark entry mirrored from `VLCBookmark` (`vlc_ml_bookmark_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcBookmark {
    pub media_library_item_id: i64,
    /// Bookmark offset in milliseconds.
    pub bookmark_time_ms: i64,
    pub bookmark_name: String,
    pub bookmark_description: String,
}

impl VlcBookmark {
    pub fn new(
        media_library_item_id: i64,
        bookmark_time_ms: i64,
        bookmark_name: impl Into<String>,
        bookmark_description: impl Into<String>,
    ) -> Self {
        Self {
            media_library_item_id,
            bookmark_time_ms,
            bookmark_name: bookmark_name.into(),
            bookmark_description: bookmark_description.into(),
        }
    }
}

/// Data source state mirrored from `VLCBookmarksTableViewDataSource`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct BookmarksDataSource {
    pub library_item_id: i64,
    pub bookmarks: Vec<VlcBookmark>,
    pub can_add_bookmark: bool,
    pub add_requests: usize,
}

impl BookmarksDataSource {
    pub fn new(library_item_id: i64, can_add_bookmark: bool, bookmarks: Vec<VlcBookmark>) -> Self {
        Self {
            library_item_id,
            bookmarks,
            can_add_bookmark,
            add_requests: 0,
        }
    }

    /// Returns the bookmark at `row`, returning `None` for negative or out-of-bounds indices.
    pub fn bookmark_for_row(&self, row: isize) -> Option<&VlcBookmark> {
        if row < 0 {
            return None;
        }
        self.bookmarks.get(row as usize)
    }

    /// Records a request to add a bookmark for the current playback position.
    pub fn add_bookmark(&mut self) {
        self.add_requests += 1;
    }
}

/// Player controller state needed by `VlcBookmarksPopoverController`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PlayerControllerState {
    pub seekable: bool,
    pub last_seek_time: Option<VlcTick>,
    pub seek_history: Vec<VlcTick>,
}

impl PlayerControllerState {
    pub fn new(seekable: bool) -> Self {
        Self {
            seekable,
            last_seek_time: None,
            seek_history: Vec::new(),
        }
    }

    /// Mirrors `[VLCPlayerController setTimeFast:]`.
    pub fn set_time_fast(&mut self, time: VlcTick) {
        self.last_seek_time = Some(time);
        self.seek_history.push(time);
    }
}

/// Column configuration for `VLCPlaybackPopoverTableView`.
#[derive(Debug, Clone, PartialEq)]
pub struct TableColumnSpec {
    pub identifier: &'static str,
    pub title: &'static str,
    pub editable: bool,
    pub width: f64,
    pub autoresizing: bool,
    pub right_aligned: bool,
    pub truncate_tail: bool,
}

/// State of `VLCPlaybackPopoverTableView`.
#[derive(Debug, Clone, PartialEq)]
pub struct PopoverTableState {
    pub accessibility_label: &'static str,
    pub name_column: TableColumnSpec,
    pub time_column: TableColumnSpec,
    pub row_height: f64,
    pub intercell_spacing_height: f64,
    pub enabled: bool,
    pub selected_row: Option<usize>,
    pub row_count: usize,
    pub reload_count: usize,
    pub fit_count: usize,
}

impl Default for PopoverTableState {
    fn default() -> Self {
        Self {
            accessibility_label: BOOKMARKS_ACCESSIBILITY_LABEL,
            name_column: TableColumnSpec {
                identifier: VLC_BOOKMARKS_TABLE_VIEW_NAME_COLUMN_ID,
                title: BOOKMARKS_NAME_COLUMN_TITLE,
                editable: false,
                width: PLAYBACK_POPOVER_NAME_COLUMN_WIDTH,
                autoresizing: true,
                right_aligned: false,
                truncate_tail: true,
            },
            time_column: TableColumnSpec {
                identifier: VLC_BOOKMARKS_TABLE_VIEW_TIME_COLUMN_ID,
                title: BOOKMARKS_TIME_COLUMN_TITLE,
                editable: false,
                width: PLAYBACK_POPOVER_TIME_COLUMN_WIDTH,
                autoresizing: false,
                right_aligned: true,
                truncate_tail: false,
            },
            row_height: PLAYBACK_POPOVER_ROW_HEIGHT,
            intercell_spacing_height: 2.0,
            enabled: false,
            selected_row: None,
            row_count: 0,
            reload_count: 0,
            fit_count: 0,
        }
    }
}

impl PopoverTableState {
    pub fn deselect_all(&mut self) {
        self.selected_row = None;
    }

    pub fn reload_data(&mut self, row_count: usize) {
        self.row_count = row_count;
        self.reload_count += 1;
    }

    pub fn size_to_fit(&mut self) {
        self.fit_count += 1;
    }

    /// Mirrors `-[VLCPlaybackPopoverTableView visibleContentHeight]`, capping at 12 rows.
    pub fn visible_content_height(&self) -> f64 {
        let visible_rows = self.row_count.min(MAX_VISIBLE_BOOKMARK_ROWS);
        let row_step = self.row_height + self.intercell_spacing_height;
        (visible_rows as f64) * row_step
    }

    pub fn selected_row_index(&self) -> isize {
        match self.selected_row {
            Some(idx) if idx < self.row_count => idx as isize,
            _ => -1,
        }
    }
}

/// Text label state (`_emptyLabel`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LabelState {
    pub text: String,
    pub hidden: bool,
    pub uses_secondary_label_color: bool,
}

impl Default for LabelState {
    fn default() -> Self {
        Self {
            text: String::new(),
            hidden: false,
            uses_secondary_label_color: true,
        }
    }
}

/// Button state (`_add` and `manage`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ButtonState {
    pub title: &'static str,
    pub enabled: bool,
}

/// Scroll view state (`_scrollView` and `_scrollHeight`).
#[derive(Debug, Clone, PartialEq)]
pub struct ScrollViewState {
    pub hidden: bool,
    pub height_constant: f64,
    pub draws_background: bool,
    pub has_vertical_scroller: bool,
    pub autohides_scrollers: bool,
}

impl Default for ScrollViewState {
    fn default() -> Self {
        Self {
            hidden: false,
            height_constant: PLAYBACK_POPOVER_ROW_HEIGHT,
            draws_background: false,
            has_vertical_scroller: true,
            autohides_scrollers: true,
        }
    }
}

/// Popover presentation state owned/referenced via `VLCPlaybackSettingsPopoverController`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PopoverPresentationState {
    pub shown: bool,
    pub is_active_content_controller: bool,
    pub content_size: (f64, f64),
    pub anchor_attached: bool,
}

impl PopoverPresentationState {
    /// Mirrors `-[VLCPlaybackSettingsPopoverController isPopoverVisible]`.
    pub fn is_visible(&self) -> bool {
        self.shown && self.is_active_content_controller
    }

    pub fn close(&mut self) {
        self.shown = false;
    }
}

/// Activated Auto Layout constraints constructed in `loadView` and `installPopoverContent:`.
#[derive(Debug, Clone, PartialEq)]
pub struct PopoverLayoutConstraints {
    pub minimum_content_width: f64,
    pub content_inset: f64,
    pub stack_spacing: f64,
    pub footer_spacing: f64,
    pub scroll_height: f64,
    pub scroll_view_matches_stack_width: bool,
    pub separator_matches_stack_width: bool,
    pub footer_matches_stack_width: bool,
    pub installed: bool,
}

impl Default for PopoverLayoutConstraints {
    fn default() -> Self {
        Self {
            minimum_content_width: PLAYBACK_SETTINGS_POPOVER_MINIMUM_CONTENT_WIDTH,
            content_inset: UI_LARGE_SPACING,
            stack_spacing: UI_MEDIUM_SPACING,
            footer_spacing: UI_MEDIUM_SPACING,
            scroll_height: PLAYBACK_POPOVER_ROW_HEIGHT,
            scroll_view_matches_stack_width: false,
            separator_matches_stack_width: false,
            footer_matches_stack_width: false,
            installed: false,
        }
    }
}

/// Pure-Rust controller mirroring `VLCBookmarksPopoverController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcBookmarksPopoverController {
    pub player_controller: PlayerControllerState,
    pub data_source: Option<BookmarksDataSource>,
    pub observers: Vec<ObserverRegistration>,
    pub table: PopoverTableState,
    pub scroll_view: ScrollViewState,
    pub empty_label: LabelState,
    pub add_button: ButtonState,
    pub manage_button: ButtonState,
    pub popover: PopoverPresentationState,
    pub layout: PopoverLayoutConstraints,
    pub view_loaded: bool,
    pub manage_window_open_requests: usize,
}

impl VlcBookmarksPopoverController {
    /// Mirrors `-[VLCBookmarksPopoverController initWithPlayerController:]`.
    pub fn new(
        player_controller: PlayerControllerState,
        data_source: Option<BookmarksDataSource>,
    ) -> Self {
        let mut observers = Vec::with_capacity(3);
        if data_source.is_some() {
            observers.push(ObserverRegistration {
                notification: VLC_BOOKMARKS_DID_CHANGE_NOTIFICATION,
                selector: "playbackChanged:",
                target: ObserverTarget::DataSource,
            });
        }
        observers.push(ObserverRegistration {
            notification: VLC_PLAYER_CAPABILITIES_CHANGED,
            selector: "playbackChanged:",
            target: ObserverTarget::PlayerController,
        });
        observers.push(ObserverRegistration {
            notification: VLC_PLAYER_TIME_AND_POSITION_CHANGED,
            selector: "updateAddButton:",
            target: ObserverTarget::PlayerController,
        });

        let has_data_source = data_source.is_some();

        Self {
            player_controller,
            data_source,
            observers,
            table: PopoverTableState::default(),
            scroll_view: ScrollViewState::default(),
            empty_label: LabelState::default(),
            add_button: ButtonState {
                title: ADD_BOOKMARK_BUTTON_TITLE,
                enabled: false,
            },
            manage_button: ButtonState {
                title: MANAGE_BOOKMARKS_BUTTON_TITLE,
                enabled: has_data_source,
            },
            popover: PopoverPresentationState::default(),
            layout: PopoverLayoutConstraints::default(),
            view_loaded: false,
            manage_window_open_requests: 0,
        }
    }

    /// Mirrors `-[VLCBookmarksPopoverController loadView]`.
    pub fn load_view(&mut self) {
        self.table = PopoverTableState::default();
        self.scroll_view = ScrollViewState {
            hidden: false,
            height_constant: self.table.row_height,
            draws_background: false,
            has_vertical_scroller: true,
            autohides_scrollers: true,
        };
        self.empty_label = LabelState::default();
        self.add_button = ButtonState {
            title: ADD_BOOKMARK_BUTTON_TITLE,
            enabled: false,
        };
        self.manage_button = ButtonState {
            title: MANAGE_BOOKMARKS_BUTTON_TITLE,
            enabled: self.data_source.is_some(),
        };
        self.layout = PopoverLayoutConstraints {
            minimum_content_width: PLAYBACK_SETTINGS_POPOVER_MINIMUM_CONTENT_WIDTH,
            content_inset: UI_LARGE_SPACING,
            stack_spacing: UI_MEDIUM_SPACING,
            footer_spacing: UI_MEDIUM_SPACING,
            scroll_height: self.table.row_height,
            scroll_view_matches_stack_width: true,
            separator_matches_stack_width: true,
            footer_matches_stack_width: true,
            installed: true,
        };
        self.view_loaded = true;
    }

    /// Mirrors `-[VLCBookmarksPopoverController viewDidLayout]`.
    pub fn view_did_layout(&mut self) {
        self.table.size_to_fit();
    }

    /// Returns `true` when the popover is shown with this controller active.
    pub fn is_popover_visible(&self) -> bool {
        self.popover.is_visible()
    }

    /// Mirrors `-[VLCPlaybackSettingsPopoverController prepareForPopover:relativeToView:]`.
    pub fn prepare_for_popover(&mut self) {
        if !self.view_loaded {
            self.load_view();
        }
        self.popover.is_active_content_controller = true;
        self.popover.anchor_attached = true;
        self.refresh();
    }

    /// Mirrors `-[VLCPlaybackSettingsPopoverController showPopover:relativeToView:]`.
    pub fn show_popover(&mut self) {
        if !self.view_loaded {
            self.load_view();
        }
        self.prepare_for_popover();
        self.popover.shown = true;
        self.popover.content_size = self.fitting_size();
    }

    /// Mirrors `-[VLCPlaybackSettingsPopoverController playbackChanged:]`.
    pub fn playback_changed(&mut self, _notification: Option<&PopoverNotification>) {
        if self.is_popover_visible() {
            self.refresh();
        }
    }

    /// Mirrors `-[VLCBookmarksPopoverController updateAddButton:]`.
    ///
    /// When `notification` is `Some(...)` and the popover is not visible, this is a no-op.
    pub fn update_add_button(&mut self, notification: Option<&PopoverNotification>) {
        if notification.is_some() && !self.is_popover_visible() {
            return;
        }
        let can_add = self
            .data_source
            .as_ref()
            .is_some_and(|ds| ds.can_add_bookmark);
        let enabled = can_add && self.player_controller.seekable;
        if self.add_button.enabled != enabled {
            self.add_button.enabled = enabled;
        }
    }

    /// Mirrors `-[VLCBookmarksPopoverController refresh]`.
    pub fn refresh(&mut self) {
        let (has_media, count) = match self.data_source.as_ref() {
            Some(ds) => (ds.library_item_id > 0, ds.bookmarks.len()),
            None => (false, 0),
        };

        self.update_add_button(None);
        self.table.enabled = has_media && self.player_controller.seekable;
        self.table.deselect_all();
        self.table.reload_data(count);

        self.empty_label.text = if has_media {
            EMPTY_NO_BOOKMARKS_TEXT.to_string()
        } else {
            EMPTY_UNAVAILABLE_MEDIA_TEXT.to_string()
        };
        self.empty_label.hidden = count > 0;
        self.scroll_view.hidden = count == 0;

        let visible_height = self.table.visible_content_height();
        self.scroll_view.height_constant = visible_height;
        self.layout.scroll_height = visible_height;

        if self.is_popover_visible() {
            self.popover.content_size = self.fitting_size();
        }
    }

    /// Validates whether a bookmark row can trigger a seek in `goToBookmark:`.
    pub fn is_valid_bookmark_for_seek(
        bookmark: &VlcBookmark,
        data_source_library_item_id: i64,
        player_seekable: bool,
    ) -> bool {
        player_seekable
            && bookmark.media_library_item_id == data_source_library_item_id
            && bookmark.bookmark_time_ms >= 0
            && bookmark.bookmark_time_ms <= ms_from_vlc_tick(i64::MAX)
    }

    /// Mirrors `-[VLCBookmarksPopoverController goToBookmark:]` for an explicit row index.
    ///
    /// Returns `true` if a valid bookmark seek occurred and the popover closed.
    pub fn go_to_bookmark(&mut self, row: isize) -> bool {
        let Some(ds) = self.data_source.as_ref() else {
            return false;
        };
        let Some(bookmark) = ds.bookmark_for_row(row) else {
            return false;
        };
        if !Self::is_valid_bookmark_for_seek(
            bookmark,
            ds.library_item_id,
            self.player_controller.seekable,
        ) {
            return false;
        }

        let target_tick = vlc_tick_from_ms(bookmark.bookmark_time_ms);
        self.player_controller.set_time_fast(target_tick);
        self.popover.close();
        true
    }

    /// Mirrors `-[VLCBookmarksPopoverController goToBookmark:]` using `self.table.selected_row`.
    pub fn go_to_selected_bookmark(&mut self) -> bool {
        let row = self.table.selected_row_index();
        self.go_to_bookmark(row)
    }

    /// Mirrors `-[VLCBookmarksPopoverController addBookmark:]`.
    ///
    /// Returns `true` if the player was seekable and the add request was forwarded.
    pub fn add_bookmark(&mut self) -> bool {
        if !self.player_controller.seekable {
            return false;
        }
        if let Some(ds) = self.data_source.as_mut() {
            ds.add_bookmark();
            return true;
        }
        false
    }

    /// Mirrors `-[VLCBookmarksPopoverController manageBookmarks:]`.
    pub fn manage_bookmarks(&mut self) {
        self.popover.close();
        self.manage_window_open_requests += 1;
    }

    /// Computes an approximate fitting `(width, height)` for popover sizing.
    pub fn fitting_size(&self) -> (f64, f64) {
        let content_width = self.layout.minimum_content_width;
        let top_section_height = if self.scroll_view.hidden {
            PLAYBACK_POPOVER_ROW_HEIGHT
        } else {
            self.scroll_view.height_constant
        };
        let separator_height = 1.0;
        let footer_height = PLAYBACK_POPOVER_ROW_HEIGHT;
        let stack_height = top_section_height
            + self.layout.stack_spacing
            + separator_height
            + self.layout.stack_spacing
            + footer_height;
        (
            content_width + 2.0 * self.layout.content_inset,
            stack_height + 2.0 * self.layout.content_inset,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_observers_and_manage_button_reflect_data_source_presence() {
        let without_ds = VlcBookmarksPopoverController::new(PlayerControllerState::new(true), None);
        assert_eq!(without_ds.observers.len(), 2);
        assert!(!without_ds.manage_button.enabled);

        let ds = BookmarksDataSource::new(42, true, vec![]);
        let with_ds = VlcBookmarksPopoverController::new(PlayerControllerState::new(true), Some(ds));
        assert_eq!(with_ds.observers.len(), 3);
        assert_eq!(
            with_ds.observers[0].notification,
            VLC_BOOKMARKS_DID_CHANGE_NOTIFICATION
        );
        assert!(with_ds.manage_button.enabled);
    }

    #[test]
    fn refresh_updates_empty_states_visibility_and_scroll_height() {
        let ds = BookmarksDataSource::new(0, false, vec![]);
        let mut ctrl =
            VlcBookmarksPopoverController::new(PlayerControllerState::new(true), Some(ds));
        ctrl.load_view();
        ctrl.refresh();

        assert_eq!(ctrl.empty_label.text, EMPTY_UNAVAILABLE_MEDIA_TEXT);
        assert!(!ctrl.empty_label.hidden);
        assert!(ctrl.scroll_view.hidden);
        assert!(!ctrl.table.enabled);
        assert!(!ctrl.add_button.enabled);

        let bookmarks = (0..15)
            .map(|i| VlcBookmark::new(7, i * 1_000, format!("BM {i}"), ""))
            .collect();
        ctrl.data_source = Some(BookmarksDataSource::new(7, true, bookmarks));
        ctrl.table.selected_row = Some(2);
        ctrl.show_popover();

        assert_eq!(ctrl.empty_label.text, EMPTY_NO_BOOKMARKS_TEXT);
        assert!(ctrl.empty_label.hidden);
        assert!(!ctrl.scroll_view.hidden);
        assert!(ctrl.table.enabled);
        assert!(ctrl.add_button.enabled);
        assert_eq!(ctrl.table.selected_row, None);
        let expected_height = (MAX_VISIBLE_BOOKMARK_ROWS as f64)
            * (ctrl.table.row_height + ctrl.table.intercell_spacing_height);
        assert_eq!(ctrl.scroll_view.height_constant, expected_height);
        assert!(ctrl.is_popover_visible());
    }

    #[test]
    fn update_add_button_skips_notifications_when_hidden_unless_nil() {
        let ds = BookmarksDataSource::new(10, true, vec![]);
        let mut ctrl =
            VlcBookmarksPopoverController::new(PlayerControllerState::new(true), Some(ds));
        ctrl.load_view();

        ctrl.update_add_button(Some(&PopoverNotification::PlayerTimeAndPositionChanged));
        assert!(!ctrl.add_button.enabled);

        ctrl.update_add_button(None);
        assert!(ctrl.add_button.enabled);

        ctrl.player_controller.seekable = false;
        ctrl.show_popover();
        assert!(!ctrl.add_button.enabled);

        ctrl.player_controller.seekable = true;
        ctrl.update_add_button(Some(&PopoverNotification::PlayerTimeAndPositionChanged));
        assert!(ctrl.add_button.enabled);
    }

    #[test]
    fn go_to_bookmark_validates_guards_and_seeks_in_ticks() {
        let max_valid_ms = ms_from_vlc_tick(i64::MAX);
        let ds = BookmarksDataSource::new(
            100,
            true,
            vec![
                VlcBookmark::new(999, 5_000, "Wrong Media", ""),
                VlcBookmark::new(100, -1, "Negative Time", ""),
                VlcBookmark::new(100, max_valid_ms + 1, "Overflow Time", ""),
                VlcBookmark::new(100, 12_345, "Valid", ""),
            ],
        );
        let mut ctrl =
            VlcBookmarksPopoverController::new(PlayerControllerState::new(true), Some(ds));
        ctrl.show_popover();

        assert!(!ctrl.go_to_bookmark(-1));
        assert!(!ctrl.go_to_bookmark(0));
        assert!(!ctrl.go_to_bookmark(1));
        assert!(!ctrl.go_to_bookmark(2));
        assert!(ctrl.is_popover_visible());
        assert_eq!(ctrl.player_controller.last_seek_time, None);

        ctrl.player_controller.seekable = false;
        assert!(!ctrl.go_to_bookmark(3));
        assert!(ctrl.is_popover_visible());

        ctrl.player_controller.seekable = true;
        ctrl.table.selected_row = Some(3);
        assert!(ctrl.go_to_selected_bookmark());
        assert_eq!(
            ctrl.player_controller.last_seek_time,
            Some(vlc_tick_from_ms(12_345))
        );
        assert!(!ctrl.is_popover_visible());
    }

    #[test]
    fn add_and_manage_bookmark_actions_honor_seekable_and_close_popover() {
        let ds = BookmarksDataSource::new(5, true, vec![]);
        let mut ctrl =
            VlcBookmarksPopoverController::new(PlayerControllerState::new(false), Some(ds));
        ctrl.show_popover();

        assert!(!ctrl.add_bookmark());
        assert_eq!(ctrl.data_source.as_ref().unwrap().add_requests, 0);

        ctrl.player_controller.seekable = true;
        assert!(ctrl.add_bookmark());
        assert_eq!(ctrl.data_source.as_ref().unwrap().add_requests, 1);

        ctrl.manage_bookmarks();
        assert!(!ctrl.is_popover_visible());
        assert_eq!(ctrl.manage_window_open_requests, 1);
    }
}
