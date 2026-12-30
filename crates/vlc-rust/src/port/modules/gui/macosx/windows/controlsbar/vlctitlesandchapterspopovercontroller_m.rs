//! Pure-Rust port of `videolan/vlc` macOS `VLCTitlesAndChaptersPopoverController`.
//!
//! Upstream source:
//! `modules/gui/macosx/windows/controlsbar/VLCTitlesAndChaptersPopoverController.m`
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Author: Claudio Cambra <developer@claudiocambra.com>
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version.

use std::fmt;

use crate::prelude::*;

/// Notification emitted when the current media's title list changes.
pub const VLC_PLAYER_TITLE_LIST_CHANGED: &str = "VLCPlayerTitleListChanged";
/// Notification emitted when the selected title changes.
pub const VLC_PLAYER_TITLE_SELECTION_CHANGED: &str = "VLCPlayerTitleSelectionChanged";
/// Notification emitted when the selected chapter changes.
pub const VLC_PLAYER_CHAPTER_SELECTION_CHANGED: &str = "VLCPlayerChapterSelectionChanged";

/// Table column identifier for the title or chapter name.
pub const COLUMN_ID_NAME: &str = "name";
/// Table column identifier for the chapter duration.
pub const COLUMN_ID_DURATION: &str = "duration";

/// Localized default segment label for titles.
pub const LABEL_TITLES: &str = "Titles";
/// Localized default segment label for chapters.
pub const LABEL_CHAPTERS: &str = "Chapters";
/// Localized default column header title for chapter duration.
pub const LABEL_DURATION: &str = "Duration";

/// Default table row height in points matching AppKit popover table metrics.
pub const DEFAULT_ROW_HEIGHT: f64 = 24.0;
/// Default medium vertical stack spacing in points (`VLCUIUnits.mediumSpacing`).
pub const DEFAULT_MEDIUM_SPACING: f64 = 8.0;
/// Default minimum popover content width in points (`VLCUIUnits.playbackSettingsPopoverMinimumContentWidth`).
pub const DEFAULT_MINIMUM_CONTENT_WIDTH: f64 = 260.0;
/// Default maximum visible table rows before scrolling.
pub const DEFAULT_MAX_VISIBLE_ROWS: usize = 12;

/// Segmented control indices matching upstream `VLCPlaybackNavigationSegment`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(isize)]
pub enum VlcPlaybackNavigationSegment {
    Titles = 0,
    #[default]
    Chapters = 1,
}

impl VlcPlaybackNavigationSegment {
    /// Returns the zero-based segment index.
    pub const fn as_index(self) -> usize {
        match self {
            Self::Titles => 0,
            Self::Chapters => 1,
        }
    }

    /// Converts a segment index to `VlcPlaybackNavigationSegment`.
    pub fn from_index(index: usize) -> VlcResult<Self> {
        match index {
            0 => Ok(Self::Titles),
            1 => Ok(Self::Chapters),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid playback navigation segment index: {index}"
            ))),
        }
    }
}

/// Format a positive `VlcTick` duration into `M:SS` or `H:MM:SS` display text.
pub fn format_duration_tick(duration: VlcTick) -> String {
    if duration <= VLC_TICK_INVALID {
        return "0:00".to_string();
    }
    let total_secs = sec_from_vlc_tick(duration).max(0);
    let hours = total_secs / 3600;
    let minutes = (total_secs % 3600) / 60;
    let seconds = total_secs % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// A chapter entry exposed by `VLCPlayerChapter`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayerChapter {
    pub name: String,
    pub duration_string: String,
    pub duration: VlcTick,
}

impl VlcPlayerChapter {
    /// Creates a chapter with an explicit display duration string.
    pub fn new(name: impl Into<String>, duration_string: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            duration_string: duration_string.into(),
            duration: VLC_TICK_INVALID,
        }
    }

    /// Creates a chapter from a `VlcTick` duration, formatting `duration_string`.
    pub fn from_tick(name: impl Into<String>, duration: VlcTick) -> Self {
        Self {
            name: name.into(),
            duration_string: format_duration_tick(duration),
            duration,
        }
    }
}

/// A title entry exposed by `VLCPlayerTitle`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlayerTitle {
    pub name: String,
    pub chapters: Vec<VlcPlayerChapter>,
}

impl VlcPlayerTitle {
    /// Creates a title with its child chapters.
    pub fn new(name: impl Into<String>, chapters: Vec<VlcPlayerChapter>) -> Self {
        Self {
            name: name.into(),
            chapters,
        }
    }

    /// Returns the number of chapters belonging to this title (`chapterCount`).
    pub fn chapter_count(&self) -> usize {
        self.chapters.len()
    }
}

/// Notification subscription recorded during controller initialization.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcNotificationSubscription {
    pub notification_name: &'static str,
    pub selector_name: &'static str,
}

/// UI metric constants equivalent to `VLCUIUnits` values used by the popover.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcPopoverUiUnits {
    pub medium_spacing: f64,
    pub playback_settings_popover_minimum_content_width: f64,
    pub row_height: f64,
    pub max_visible_rows: usize,
}

impl Default for VlcPopoverUiUnits {
    fn default() -> Self {
        Self {
            medium_spacing: DEFAULT_MEDIUM_SPACING,
            playback_settings_popover_minimum_content_width: DEFAULT_MINIMUM_CONTENT_WIDTH,
            row_height: DEFAULT_ROW_HEIGHT,
            max_visible_rows: DEFAULT_MAX_VISIBLE_ROWS,
        }
    }
}

/// 2D size used for popover content fitting.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcPopoverSize {
    pub width: f64,
    pub height: f64,
}

/// Popover presentation state owned by `VLCPlaybackSettingsPopoverController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPopoverState {
    pub visible: bool,
    pub content_size: VlcPopoverSize,
    pub close_count: usize,
}

impl Default for VlcPopoverState {
    fn default() -> Self {
        Self {
            visible: false,
            content_size: VlcPopoverSize::default(),
            close_count: 0,
        }
    }
}

impl VlcPopoverState {
    /// Opens the popover for display.
    pub fn open(&mut self) {
        self.visible = true;
    }

    /// Closes the popover (`[self.popover close]`).
    pub fn close(&mut self) {
        self.visible = false;
        self.close_count += 1;
    }
}

/// Segmented control state (`NSSegmentedControl`) switching between titles and chapters.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcSegmentedControl {
    pub labels: [String; 2],
    pub selected_segment: VlcPlaybackNavigationSegment,
    pub hidden: bool,
    pub fill_equally: bool,
}

impl Default for VlcSegmentedControl {
    fn default() -> Self {
        Self {
            labels: [LABEL_TITLES.to_string(), LABEL_CHAPTERS.to_string()],
            selected_segment: VlcPlaybackNavigationSegment::Chapters,
            hidden: false,
            fill_equally: true,
        }
    }
}

impl VlcSegmentedControl {
    /// Returns the display label for the specified segment (`labelForSegment:`).
    pub fn label_for_segment(&self, segment: VlcPlaybackNavigationSegment) -> &str {
        &self.labels[segment.as_index()]
    }
}

/// Column metadata for `VLCPlaybackPopoverTableView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcTableColumn {
    pub identifier: String,
    pub title: String,
    pub hidden: bool,
}

/// Table view state modeling `VLCPlaybackPopoverTableView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlaybackPopoverTableView {
    pub columns: Vec<VlcTableColumn>,
    pub accessibility_label: String,
    pub row_height: f64,
    pub max_visible_rows: usize,
    pub row_count: usize,
    pub selected_row: Option<usize>,
    pub scrolled_to_row: Option<usize>,
    pub reload_count: usize,
    pub size_to_fit_count: usize,
}

impl VlcPlaybackPopoverTableView {
    /// Initializes a two-column table with the given name and time column identifiers.
    pub fn new(
        name_column: impl Into<String>,
        time_column: impl Into<String>,
        row_height: f64,
        max_visible_rows: usize,
    ) -> Self {
        Self {
            columns: vec![
                VlcTableColumn {
                    identifier: name_column.into(),
                    title: String::new(),
                    hidden: false,
                },
                VlcTableColumn {
                    identifier: time_column.into(),
                    title: LABEL_DURATION.to_string(),
                    hidden: false,
                },
            ],
            accessibility_label: String::new(),
            row_height,
            max_visible_rows: max_visible_rows.max(1),
            row_count: 0,
            selected_row: None,
            scrolled_to_row: None,
            reload_count: 0,
            size_to_fit_count: 0,
        }
    }

    /// Computes `visibleContentHeight` based on current row count and row height.
    pub fn visible_content_height(&self) -> f64 {
        let visible_rows = self.row_count.clamp(1, self.max_visible_rows);
        visible_rows as f64 * self.row_height
    }

    /// Reloads table row count (`reloadData`).
    pub fn reload_data(&mut self, row_count: usize) {
        self.row_count = row_count;
        self.reload_count += 1;
        if let Some(selected) = self.selected_row {
            if selected >= row_count {
                self.selected_row = None;
            }
        }
    }

    /// Resizes columns to fit (`sizeToFit`).
    pub fn size_to_fit(&mut self) {
        self.size_to_fit_count += 1;
    }

    /// Selects a single row (`selectRowIndexes:byExtendingSelection:NO`).
    pub fn select_row(&mut self, index: usize) {
        if index < self.row_count {
            self.selected_row = Some(index);
        }
    }

    /// Clears the current selection (`deselectAll:nil`).
    pub fn deselect_all(&mut self) {
        self.selected_row = None;
    }

    /// Records scrolling to make the specified row visible (`scrollRowToVisible:`).
    pub fn scroll_row_to_visible(&mut self, index: usize) {
        if index < self.row_count {
            self.scrolled_to_row = Some(index);
        }
    }
}

/// Stack and constraint state created in `loadView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcTitlesAndChaptersLayout {
    pub view_loaded: bool,
    pub stack_vertical: bool,
    pub stack_spacing: f64,
    pub minimum_content_width: f64,
    pub scroll_height: f64,
}

impl Default for VlcTitlesAndChaptersLayout {
    fn default() -> Self {
        Self {
            view_loaded: false,
            stack_vertical: true,
            stack_spacing: DEFAULT_MEDIUM_SPACING,
            minimum_content_width: DEFAULT_MINIMUM_CONTENT_WIDTH,
            scroll_height: DEFAULT_ROW_HEIGHT,
        }
    }
}

/// Abstract player controller interface required by `VLCTitlesAndChaptersPopoverController`.
pub trait VlcPlayerNavigationBackend {
    /// Returns the list of titles for the currently loaded media (`titlesOfCurrentMedia`).
    fn titles_of_current_media(&self) -> &[VlcPlayerTitle];

    /// Returns the currently selected title index, if any (`selectedTitleIndex`).
    fn selected_title_index(&self) -> Option<usize>;

    /// Selects a new title index (`setSelectedTitleIndex:`).
    fn set_selected_title_index(&mut self, index: usize);

    /// Returns the currently selected chapter index, if any (`selectedChapterIndex`).
    fn selected_chapter_index(&self) -> Option<usize>;

    /// Selects a new chapter index (`setSelectedChapterIndex:`).
    fn set_selected_chapter_index(&mut self, index: usize);
}

/// Concrete in-memory `VLCPlayerController` model for playback title/chapter navigation.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcPlayerNavigationState {
    pub titles: Vec<VlcPlayerTitle>,
    pub selected_title_index: Option<usize>,
    pub selected_chapter_index: Option<usize>,
}

impl VlcPlayerNavigationBackend for VlcPlayerNavigationState {
    fn titles_of_current_media(&self) -> &[VlcPlayerTitle] {
        &self.titles
    }

    fn selected_title_index(&self) -> Option<usize> {
        self.selected_title_index
    }

    fn set_selected_title_index(&mut self, index: usize) {
        if index < self.titles.len() {
            self.selected_title_index = Some(index);
            self.selected_chapter_index = if self.titles[index].chapters.is_empty() {
                None
            } else {
                Some(0)
            };
        }
    }

    fn selected_chapter_index(&self) -> Option<usize> {
        self.selected_chapter_index
    }

    fn set_selected_chapter_index(&mut self, index: usize) {
        if let Some(title_idx) = self.selected_title_index {
            if let Some(title) = self.titles.get(title_idx) {
                if index < title.chapters.len() {
                    self.selected_chapter_index = Some(index);
                }
            }
        }
    }
}

/// Pure-Rust controller mirroring `VLCTitlesAndChaptersPopoverController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcTitlesAndChaptersPopoverController {
    pub selector: VlcSegmentedControl,
    pub table: VlcPlaybackPopoverTableView,
    pub layout: VlcTitlesAndChaptersLayout,
    pub popover: VlcPopoverState,
    pub ui_units: VlcPopoverUiUnits,
    pub titles: Vec<VlcPlayerTitle>,
    pub chapters: Vec<VlcPlayerChapter>,
    pub subscriptions: Vec<VlcNotificationSubscription>,
}

impl Default for VlcTitlesAndChaptersPopoverController {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for VlcTitlesAndChaptersPopoverController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VlcTitlesAndChaptersPopoverController(mode={:?}, titles={}, chapters={}, visible={})",
            self.selector.selected_segment,
            self.titles.len(),
            self.chapters.len(),
            self.popover.visible
        )
    }
}

impl VlcTitlesAndChaptersPopoverController {
    /// Port of `-[VLCTitlesAndChaptersPopoverController initWithPlayerController:]`.
    pub fn new() -> Self {
        Self::with_ui_units(VlcPopoverUiUnits::default())
    }

    /// Creates the controller with explicit UI metric constants.
    pub fn with_ui_units(ui_units: VlcPopoverUiUnits) -> Self {
        let subscriptions = vec![
            VlcNotificationSubscription {
                notification_name: VLC_PLAYER_TITLE_LIST_CHANGED,
                selector_name: "playbackChanged:",
            },
            VlcNotificationSubscription {
                notification_name: VLC_PLAYER_TITLE_SELECTION_CHANGED,
                selector_name: "playbackChanged:",
            },
            VlcNotificationSubscription {
                notification_name: VLC_PLAYER_CHAPTER_SELECTION_CHANGED,
                selector_name: "chapterSelectionChanged:",
            },
        ];

        let table = VlcPlaybackPopoverTableView::new(
            COLUMN_ID_NAME,
            COLUMN_ID_DURATION,
            ui_units.row_height,
            ui_units.max_visible_rows,
        );

        let layout = VlcTitlesAndChaptersLayout {
            view_loaded: false,
            stack_vertical: true,
            stack_spacing: ui_units.medium_spacing,
            minimum_content_width: ui_units.playback_settings_popover_minimum_content_width,
            scroll_height: table.row_height,
        };

        Self {
            selector: VlcSegmentedControl::default(),
            table,
            layout,
            popover: VlcPopoverState::default(),
            ui_units,
            titles: Vec::new(),
            chapters: Vec::new(),
            subscriptions,
        }
    }

    /// Port of `-[VLCTitlesAndChaptersPopoverController loadView]`.
    pub fn load_view(&mut self) {
        self.selector = VlcSegmentedControl {
            labels: [LABEL_TITLES.to_string(), LABEL_CHAPTERS.to_string()],
            selected_segment: VlcPlaybackNavigationSegment::Chapters,
            hidden: false,
            fill_equally: true,
        };

        self.table = VlcPlaybackPopoverTableView::new(
            COLUMN_ID_NAME,
            COLUMN_ID_DURATION,
            self.ui_units.row_height,
            self.ui_units.max_visible_rows,
        );

        self.layout = VlcTitlesAndChaptersLayout {
            view_loaded: true,
            stack_vertical: true,
            stack_spacing: self.ui_units.medium_spacing,
            minimum_content_width: self.ui_units.playback_settings_popover_minimum_content_width,
            scroll_height: self.table.row_height,
        };
    }

    /// Port of `-[VLCTitlesAndChaptersPopoverController viewDidLayout]`.
    pub fn view_did_layout(&mut self) {
        self.table.size_to_fit();
    }

    /// Port of `-[VLCTitlesAndChaptersPopoverController showingChapters]`.
    pub fn showing_chapters(&self) -> bool {
        self.selector.selected_segment == VlcPlaybackNavigationSegment::Chapters
    }

    /// Returns whether the popover is currently visible (`self.isPopoverVisible`).
    pub fn is_popover_visible(&self) -> bool {
        self.popover.visible
    }

    /// Computes the fitting popover content size from minimum width and stack layout height.
    pub fn fitting_size(&self) -> VlcPopoverSize {
        let selector_height = if self.selector.hidden { 0.0 } else { 24.0 };
        let spacing = if self.selector.hidden {
            0.0
        } else {
            self.layout.stack_spacing
        };
        VlcPopoverSize {
            width: self.layout.minimum_content_width,
            height: selector_height + spacing + self.layout.scroll_height,
        }
    }

    /// Port of `-[VLCTitlesAndChaptersPopoverController refresh]`.
    pub fn refresh(&mut self, player: &impl VlcPlayerNavigationBackend) {
        self.titles = player.titles_of_current_media().to_vec();
        let index = player.selected_title_index();
        self.chapters = match index {
            Some(idx) if idx < self.titles.len() => self.titles[idx].chapters.clone(),
            _ => Vec::new(),
        };

        let has_titles = self.titles.len() > 1;
        if !has_titles && self.chapters.is_empty() {
            self.popover.close();
            return;
        }

        self.selector.hidden = !has_titles || self.chapters.is_empty();
        if self.selector.hidden {
            self.selector.selected_segment = if has_titles {
                VlcPlaybackNavigationSegment::Titles
            } else {
                VlcPlaybackNavigationSegment::Chapters
            };
        }
        self.show_selected_list(player);
    }

    /// Switches the active segment (when the user clicks the segmented control) and refreshes list UI.
    pub fn select_segment(
        &mut self,
        segment: VlcPlaybackNavigationSegment,
        player: &impl VlcPlayerNavigationBackend,
    ) {
        self.selector.selected_segment = segment;
        self.show_selected_list(player);
    }

    /// Port of `-[VLCTitlesAndChaptersPopoverController showSelectedList:]`.
    pub fn show_selected_list(&mut self, player: &impl VlcPlayerNavigationBackend) {
        self.table.accessibility_label = self
            .selector
            .label_for_segment(self.selector.selected_segment)
            .to_string();

        // The core already includes the duration in each title's display name.
        let hide_duration = !self.showing_chapters();
        if let Some(duration_col) = self.table.columns.last_mut() {
            duration_col.hidden = hide_duration;
        }

        let row_count = self.number_of_rows();
        self.table.reload_data(row_count);
        self.layout.scroll_height = self.table.visible_content_height();

        if self.is_popover_visible() {
            self.popover.content_size = self.fitting_size();
        }
        self.update_selection(player);
    }

    /// Dispatches a player notification matching the three registered observers.
    pub fn handle_notification(
        &mut self,
        notification_name: &str,
        player: &impl VlcPlayerNavigationBackend,
    ) {
        match notification_name {
            VLC_PLAYER_TITLE_LIST_CHANGED | VLC_PLAYER_TITLE_SELECTION_CHANGED => {
                self.playback_changed(player);
            }
            VLC_PLAYER_CHAPTER_SELECTION_CHANGED => {
                self.chapter_selection_changed(player);
            }
            _ => {}
        }
    }

    /// Handles `VLCPlayerTitleListChanged` and `VLCPlayerTitleSelectionChanged` (`playbackChanged:`).
    pub fn playback_changed(&mut self, player: &impl VlcPlayerNavigationBackend) {
        if self.is_popover_visible() {
            self.refresh(player);
        }
    }

    /// Port of `-[VLCTitlesAndChaptersPopoverController chapterSelectionChanged:]`.
    pub fn chapter_selection_changed(&mut self, player: &impl VlcPlayerNavigationBackend) {
        if self.is_popover_visible() && self.showing_chapters() {
            self.update_selection(player);
        }
    }

    /// Port of `-[VLCTitlesAndChaptersPopoverController updateSelection]`.
    pub fn update_selection(&mut self, player: &impl VlcPlayerNavigationBackend) {
        let index = if self.showing_chapters() {
            player.selected_chapter_index()
        } else {
            player.selected_title_index()
        };

        let row_count = self.number_of_rows();
        match index {
            Some(idx) if idx < row_count => {
                self.table.select_row(idx);
                self.table.scroll_row_to_visible(idx);
            }
            _ => {
                self.table.deselect_all();
            }
        }
    }

    /// Port of `-[VLCTitlesAndChaptersPopoverController numberOfRowsInTableView:]`.
    pub fn number_of_rows(&self) -> usize {
        if self.showing_chapters() {
            self.chapters.len()
        } else {
            self.titles.len()
        }
    }

    /// Port of `-[VLCTitlesAndChaptersPopoverController tableView:objectValueForTableColumn:row:]`.
    pub fn cell_value(&self, column_index: usize, row: usize) -> Option<&str> {
        if !self.showing_chapters() {
            return self.titles.get(row).map(|title| title.name.as_str());
        }
        let chapter = self.chapters.get(row)?;
        if column_index == 0 {
            Some(chapter.name.as_str())
        } else {
            Some(chapter.duration_string.as_str())
        }
    }

    /// Convenience lookup for cell values by column identifier (`"name"` or `"duration"`).
    pub fn cell_value_by_id(&self, column_id: &str, row: usize) -> Option<&str> {
        let column_index = self
            .table
            .columns
            .iter()
            .position(|col| col.identifier == column_id)?;
        self.cell_value(column_index, row)
    }

    /// Port of `-[VLCTitlesAndChaptersPopoverController goToSelection:]` using the table's `selected_row`.
    pub fn go_to_selection(&mut self, player: &mut impl VlcPlayerNavigationBackend) {
        let Some(row) = self.table.selected_row else {
            return;
        };
        self.go_to_row(row, player);
    }

    /// Navigates to an explicit table row (matching `goToSelection:` once `row` is validated).
    pub fn go_to_row(&mut self, row: usize, player: &mut impl VlcPlayerNavigationBackend) {
        if row >= self.number_of_rows() {
            return;
        }
        if self.showing_chapters() {
            player.set_selected_chapter_index(row);
            self.popover.close();
        } else {
            let has_chapters = self.titles[row].chapter_count() > 0;
            if has_chapters {
                self.selector.selected_segment = VlcPlaybackNavigationSegment::Chapters;
            }
            player.set_selected_title_index(row);
            if !has_chapters {
                self.popover.close();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_player() -> VlcPlayerNavigationState {
        VlcPlayerNavigationState {
            titles: vec![
                VlcPlayerTitle::new(
                    "Title 1 (05:00)",
                    vec![
                        VlcPlayerChapter::from_tick("Intro", vlc_tick_from_sec(90)),
                        VlcPlayerChapter::from_tick("Main", vlc_tick_from_sec(210)),
                    ],
                ),
                VlcPlayerTitle::new("Title 2 (02:00)", Vec::new()),
            ],
            selected_title_index: Some(0),
            selected_chapter_index: Some(1),
        }
    }

    #[test]
    fn test_init_and_load_view_defaults() {
        let mut controller = VlcTitlesAndChaptersPopoverController::new();
        assert_eq!(controller.subscriptions.len(), 3);
        assert_eq!(
            controller.subscriptions[0].notification_name,
            VLC_PLAYER_TITLE_LIST_CHANGED
        );
        assert_eq!(
            controller.subscriptions[1].notification_name,
            VLC_PLAYER_TITLE_SELECTION_CHANGED
        );
        assert_eq!(
            controller.subscriptions[2].notification_name,
            VLC_PLAYER_CHAPTER_SELECTION_CHANGED
        );

        controller.load_view();
        assert!(controller.layout.view_loaded);
        assert!(controller.showing_chapters());
        assert_eq!(controller.table.columns.len(), 2);
        assert_eq!(controller.table.columns[0].identifier, COLUMN_ID_NAME);
        assert_eq!(controller.table.columns[1].identifier, COLUMN_ID_DURATION);
        assert_eq!(controller.table.columns[1].title, LABEL_DURATION);
        assert_eq!(controller.layout.scroll_height, DEFAULT_ROW_HEIGHT);

        controller.view_did_layout();
        assert_eq!(controller.table.size_to_fit_count, 1);
    }

    #[test]
    fn test_refresh_visibility_and_empty_media_closes_popover() {
        let mut controller = VlcTitlesAndChaptersPopoverController::new();
        controller.load_view();
        controller.popover.open();

        // Single title with no chapters -> closes popover.
        let empty_player = VlcPlayerNavigationState {
            titles: vec![VlcPlayerTitle::new("Only Title", Vec::new())],
            selected_title_index: Some(0),
            selected_chapter_index: None,
        };
        controller.refresh(&empty_player);
        assert!(!controller.is_popover_visible());
        assert_eq!(controller.popover.close_count, 1);

        // Multiple titles, current title has no chapters -> hides selector, forces Titles mode, hides Duration column.
        let titles_only_player = VlcPlayerNavigationState {
            titles: vec![
                VlcPlayerTitle::new("Title A", Vec::new()),
                VlcPlayerTitle::new("Title B", Vec::new()),
            ],
            selected_title_index: Some(1),
            selected_chapter_index: None,
        };
        controller.popover.open();
        controller.refresh(&titles_only_player);
        assert!(controller.is_popover_visible());
        assert!(controller.selector.hidden);
        assert!(!controller.showing_chapters());
        assert!(controller.table.columns[1].hidden);
        assert_eq!(controller.number_of_rows(), 2);
        assert_eq!(controller.table.selected_row, Some(1));
        assert_eq!(controller.cell_value(0, 1), Some("Title B"));
    }

    #[test]
    fn test_show_selected_list_and_cell_values() {
        let player = sample_player();
        let mut controller = VlcTitlesAndChaptersPopoverController::new();
        controller.load_view();
        controller.popover.open();
        controller.refresh(&player);

        assert!(!controller.selector.hidden);
        assert!(controller.showing_chapters());
        assert!(!controller.table.columns[1].hidden);
        assert_eq!(controller.table.accessibility_label, LABEL_CHAPTERS);
        assert_eq!(controller.number_of_rows(), 2);
        assert_eq!(controller.cell_value_by_id(COLUMN_ID_NAME, 0), Some("Intro"));
        assert_eq!(
            controller.cell_value_by_id(COLUMN_ID_DURATION, 0),
            Some("1:30")
        );
        assert_eq!(controller.cell_value(1, 1), Some("3:30"));
        assert_eq!(controller.table.selected_row, Some(1));
        assert_eq!(controller.table.scrolled_to_row, Some(1));

        controller.select_segment(VlcPlaybackNavigationSegment::Titles, &player);
        assert!(!controller.showing_chapters());
        assert!(controller.table.columns[1].hidden);
        assert_eq!(controller.table.accessibility_label, LABEL_TITLES);
        assert_eq!(controller.table.selected_row, Some(0));
        assert_eq!(controller.cell_value(0, 1), Some("Title 2 (02:00)"));
    }

    #[test]
    fn test_go_to_selection_and_chapter_notifications() {
        let mut player = sample_player();
        let mut controller = VlcTitlesAndChaptersPopoverController::new();
        controller.load_view();
        controller.popover.open();
        controller.refresh(&player);

        // Selecting a chapter updates player chapter and closes popover.
        controller.table.select_row(0);
        controller.go_to_selection(&mut player);
        assert_eq!(player.selected_chapter_index, Some(0));
        assert!(!controller.is_popover_visible());

        // Notification while popover is closed does not update selection.
        player.selected_chapter_index = Some(1);
        controller.handle_notification(VLC_PLAYER_CHAPTER_SELECTION_CHANGED, &player);
        assert_eq!(controller.table.selected_row, Some(0));

        // Open popover and switch to Titles; selecting a title with chapters switches to Chapters without closing.
        controller.popover.open();
        controller.select_segment(VlcPlaybackNavigationSegment::Titles, &player);
        controller.table.select_row(0);
        controller.go_to_selection(&mut player);
        assert!(controller.showing_chapters());
        assert!(controller.is_popover_visible());
        assert_eq!(player.selected_title_index, Some(0));

        // Selecting a title without chapters updates title and closes popover.
        controller.select_segment(VlcPlaybackNavigationSegment::Titles, &player);
        controller.table.select_row(1);
        controller.go_to_selection(&mut player);
        assert_eq!(player.selected_title_index, Some(1));
        assert!(!controller.is_popover_visible());
    }

    #[test]
    fn test_update_selection_deselects_when_out_of_bounds() {
        let mut player = sample_player();
        let mut controller = VlcTitlesAndChaptersPopoverController::new();
        controller.load_view();
        controller.popover.open();
        controller.refresh(&player);
        assert_eq!(controller.table.selected_row, Some(1));

        player.selected_chapter_index = Some(99);
        controller.chapter_selection_changed(&player);
        assert_eq!(controller.table.selected_row, None);
    }
}
