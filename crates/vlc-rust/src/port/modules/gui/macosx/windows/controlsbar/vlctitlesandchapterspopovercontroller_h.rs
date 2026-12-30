//! Pure-Rust port of `modules/gui/macosx/windows/controlsbar/VLCTitlesAndChaptersPopoverController.h`
//! from `videolan/vlc`.
//!
//! Upstream header:
//! - Path: `modules/gui/macosx/windows/controlsbar/VLCTitlesAndChaptersPopoverController.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License as published by the Free Software Foundation;
//!   either version 2 of the License, or (at your option) any later version (GPL-2.0-or-later),
//!   compatible with VLC's LGPL-2.1-or-later / GPL-2.0-or-later provenance.
//!
//! Upstream Objective-C declaration:
//! ```objc
//! #import "VLCPlaybackSettingsPopoverController.h"
//!
//! NS_ASSUME_NONNULL_BEGIN
//!
//! @interface VLCTitlesAndChaptersPopoverController : VLCPlaybackSettingsPopoverController <NSTableViewDataSource>
//! @end
//!
//! NS_ASSUME_NONNULL_END
//! ```
//!
//! In Rust, `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END` non-nullability is enforced
//! statically by value types and validated constructors, while nullable references (`popover`,
//! `anchor`, selected indices, and table cell values) are modeled explicitly via `Option`.

use crate::prelude::*;

/// Upstream VLC source path for this header.
pub const UPSTREAM_HEADER_PATH: &str =
    "modules/gui/macosx/windows/controlsbar/VLCTitlesAndChaptersPopoverController.h";

/// Upstream superclass header imported by `VLCTitlesAndChaptersPopoverController.h`.
pub const UPSTREAM_SUPERCLASS_HEADER: &str = "VLCPlaybackSettingsPopoverController.h";

/// Upstream AppKit protocol adopted by `VLCTitlesAndChaptersPopoverController`.
pub const UPSTREAM_TABLE_DATASOURCE_PROTOCOL: &str = "NSTableViewDataSource";

/// Default column identifier for the title/chapter name column.
pub const NAME_COLUMN_ID: &str = "name";

/// Default column identifier for the chapter duration column.
pub const DURATION_COLUMN_ID: &str = "duration";

/// Presentation lifecycle state of a macOS controls-bar popover.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PopoverVisibility {
    /// Popover is closed / not currently displayed.
    #[default]
    Hidden,
    /// `prepareForPopover:relativeToView:` has configured target state prior to display.
    Prepared,
    /// `showPopover:relativeToView:` has presented the popover on screen.
    Visible,
}

/// Active navigation segment displayed in the titles-and-chapters popover.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaybackNavigationSegment {
    /// Lists titles of the current media (`VLCPlaybackNavigationTitles`).
    Titles,
    /// Lists chapters of the currently selected title (`VLCPlaybackNavigationChapters`).
    #[default]
    Chapters,
}

/// Non-null descriptor for the player controller context passed to `initWithPlayerController:`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlayerControllerRef {
    pub identifier: String,
    pub seekable: bool,
}

impl PlayerControllerRef {
    /// Creates a validated non-null player controller reference.
    pub fn new(identifier: impl Into<String>, seekable: bool) -> VlcResult<Self> {
        let identifier = identifier.into();
        if identifier.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "playerController identifier must not be empty".to_string(),
            ));
        }
        Ok(Self {
            identifier,
            seekable,
        })
    }
}

/// Lightweight attachment metadata for a popover and its anchor view.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PopoverAttachment {
    pub popover_id: String,
    pub anchor_view_id: String,
}

impl PopoverAttachment {
    /// Creates a validated `(NSPopover, NSView)` attachment pair.
    pub fn new(
        popover_id: impl Into<String>,
        anchor_view_id: impl Into<String>,
    ) -> VlcResult<Self> {
        let popover_id = popover_id.into();
        let anchor_view_id = anchor_view_id.into();
        if popover_id.trim().is_empty() || anchor_view_id.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "popover and anchor identifiers must not be empty".to_string(),
            ));
        }
        Ok(Self {
            popover_id,
            anchor_view_id,
        })
    }
}

/// Chapter metadata entry corresponding to `VLCPlayerChapter`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ChapterEntry {
    pub name: String,
    pub duration_string: String,
    pub time: VlcTick,
    pub duration: VlcTick,
}

impl ChapterEntry {
    /// Creates a new chapter entry with explicit display strings and VLC tick timestamps.
    pub fn new(
        name: impl Into<String>,
        duration_string: impl Into<String>,
        time: VlcTick,
        duration: VlcTick,
    ) -> Self {
        Self {
            name: name.into(),
            duration_string: duration_string.into(),
            time,
            duration,
        }
    }
}

/// Title metadata entry corresponding to `VLCPlayerTitle`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TitleEntry {
    pub name: String,
    pub length: VlcTick,
    pub chapters: Vec<ChapterEntry>,
}

impl TitleEntry {
    /// Creates a new title entry with its associated chapter list.
    pub fn new(
        name: impl Into<String>,
        length: VlcTick,
        chapters: Vec<ChapterEntry>,
    ) -> Self {
        Self {
            name: name.into(),
            length,
            chapters,
        }
    }

    /// Returns the number of chapters in this title (`chapterCount`).
    pub fn chapter_count(&self) -> usize {
        self.chapters.len()
    }
}

/// Descriptor for a column in the popover's `NSTableView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TableColumnDescriptor {
    pub identifier: String,
    pub title: String,
    pub hidden: bool,
}

impl TableColumnDescriptor {
    /// Creates a visible table column descriptor.
    pub fn new(identifier: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            title: title.into(),
            hidden: false,
        }
    }
}

/// Inherited superclass contract from `VLCPlaybackSettingsPopoverController`.
pub trait PlaybackSettingsPopoverController {
    /// Returns the non-null `playerController` associated with this popover controller.
    fn player_controller(&self) -> &PlayerControllerRef;

    /// Returns the weak/nullable popover attachment if currently bound.
    fn popover_attachment(&self) -> Option<&PopoverAttachment>;

    /// Returns `true` when the popover is currently visible (`isPopoverVisible`).
    fn is_popover_visible(&self) -> bool;

    /// Mirrors `- (void)prepareForPopover:(NSPopover *)popover relativeToView:(NSView *)anchor`.
    fn prepare_for_popover(&mut self, attachment: PopoverAttachment) -> VlcResult<()>;

    /// Mirrors `- (void)showPopover:(NSPopover *)popover relativeToView:(NSView *)anchor`.
    fn show_popover(&mut self, attachment: PopoverAttachment) -> VlcResult<()>;

    /// Closes the popover and clears active presentation state.
    fn close_popover(&mut self);

    /// Mirrors `- (void)refresh`.
    fn refresh(&mut self);

    /// Mirrors `- (enum es_format_category_e)delayCategory`.
    fn delay_category(&self) -> EsCategory {
        EsCategory::Unknown
    }
}

/// Pure-Rust representation of AppKit's `<NSTableViewDataSource>` protocol
/// methods implemented by `VLCTitlesAndChaptersPopoverController`.
pub trait TableViewDataSource {
    /// Mirrors `- (NSInteger)numberOfRowsInTableView:(NSTableView *)tableView`.
    fn number_of_rows_in_table_view(&self) -> usize;

    /// Mirrors `- (id)tableView:(NSTableView *)tableView objectValueForTableColumn:(NSTableColumn *)column row:(NSInteger)row`.
    fn object_value_for_table_column(&self, column_id: &str, row: usize) -> Option<&str>;
}

/// Base state inherited from `VLCPlaybackSettingsPopoverController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaybackSettingsPopoverBase {
    player_controller: PlayerControllerRef,
    attachment: Option<PopoverAttachment>,
    visibility: PopoverVisibility,
    refresh_count: u64,
    delay_category: EsCategory,
}

impl PlaybackSettingsPopoverBase {
    /// Initializes the base controller with a non-null `VLCPlayerController`.
    pub fn init_with_player_controller(player_controller: PlayerControllerRef) -> Self {
        Self {
            player_controller,
            attachment: None,
            visibility: PopoverVisibility::Hidden,
            refresh_count: 0,
            delay_category: EsCategory::Unknown,
        }
    }

    /// Returns the current presentation lifecycle state.
    pub const fn visibility(&self) -> PopoverVisibility {
        self.visibility
    }

    /// Returns how many times `refresh` has been invoked on this controller.
    pub const fn refresh_count(&self) -> u64 {
        self.refresh_count
    }

    /// Sets the elementary-stream delay category reported by `delayCategory`.
    pub fn set_delay_category(&mut self, category: EsCategory) {
        self.delay_category = category;
    }

    /// Updates the seekable capability flag on the attached player controller snapshot.
    pub fn set_player_seekable(&mut self, seekable: bool) {
        self.player_controller.seekable = seekable;
    }
}

impl PlaybackSettingsPopoverController for PlaybackSettingsPopoverBase {
    fn player_controller(&self) -> &PlayerControllerRef {
        &self.player_controller
    }

    fn popover_attachment(&self) -> Option<&PopoverAttachment> {
        self.attachment.as_ref()
    }

    fn is_popover_visible(&self) -> bool {
        self.visibility == PopoverVisibility::Visible
    }

    fn prepare_for_popover(&mut self, attachment: PopoverAttachment) -> VlcResult<()> {
        self.attachment = Some(attachment);
        self.visibility = PopoverVisibility::Prepared;
        self.refresh();
        Ok(())
    }

    fn show_popover(&mut self, attachment: PopoverAttachment) -> VlcResult<()> {
        self.prepare_for_popover(attachment)?;
        self.visibility = PopoverVisibility::Visible;
        Ok(())
    }

    fn close_popover(&mut self) {
        self.visibility = PopoverVisibility::Hidden;
        self.attachment = None;
    }

    fn refresh(&mut self) {
        self.refresh_count = self.refresh_count.saturating_add(1);
    }

    fn delay_category(&self) -> EsCategory {
        self.delay_category
    }
}

/// Pure-Rust representation of
/// `@interface VLCTitlesAndChaptersPopoverController : VLCPlaybackSettingsPopoverController <NSTableViewDataSource>`.
///
/// The Objective-C header exposes the subclass relationship to
/// `VLCPlaybackSettingsPopoverController` and conformance to `NSTableViewDataSource`
/// without declaring extra public `@property` or method signatures.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcTitlesAndChaptersPopoverController {
    base: PlaybackSettingsPopoverBase,
    titles: Vec<TitleEntry>,
    selected_title_index: Option<usize>,
    selected_chapter_index: Option<usize>,
    selected_segment: PlaybackNavigationSegment,
    selector_hidden: bool,
    columns: [TableColumnDescriptor; 2],
}

impl VlcTitlesAndChaptersPopoverController {
    /// Mirrors `-[VLCTitlesAndChaptersPopoverController initWithPlayerController:]`.
    pub fn init_with_player_controller(player_controller: PlayerControllerRef) -> Self {
        Self {
            base: PlaybackSettingsPopoverBase::init_with_player_controller(player_controller),
            titles: Vec::new(),
            selected_title_index: None,
            selected_chapter_index: None,
            selected_segment: PlaybackNavigationSegment::Chapters,
            selector_hidden: true,
            columns: [
                TableColumnDescriptor::new(NAME_COLUMN_ID, "Name"),
                TableColumnDescriptor::new(DURATION_COLUMN_ID, "Duration"),
            ],
        }
    }

    /// Returns a shared reference to the inherited `VLCPlaybackSettingsPopoverController` state.
    pub const fn as_base(&self) -> &PlaybackSettingsPopoverBase {
        &self.base
    }

    /// Returns a mutable reference to the inherited `VLCPlaybackSettingsPopoverController` state.
    pub fn as_base_mut(&mut self) -> &mut PlaybackSettingsPopoverBase {
        &mut self.base
    }

    /// Consumes the subclass wrapper and returns the inherited base state.
    pub fn into_base(self) -> PlaybackSettingsPopoverBase {
        self.base
    }

    /// Replaces the current media's title list and refreshes popover navigation state.
    pub fn set_titles(
        &mut self,
        titles: Vec<TitleEntry>,
        selected_title_index: Option<usize>,
        selected_chapter_index: Option<usize>,
    ) {
        self.titles = titles;
        self.selected_title_index =
            selected_title_index.filter(|&idx| idx < self.titles.len());
        self.selected_chapter_index = selected_chapter_index
            .filter(|&idx| idx < self.active_chapters().len());
        self.refresh();
    }

    /// Returns all titles of the current media (`titlesOfCurrentMedia`).
    pub fn titles(&self) -> &[TitleEntry] {
        &self.titles
    }

    /// Returns the chapters of the currently selected title, or an empty slice.
    pub fn active_chapters(&self) -> &[ChapterEntry] {
        self.selected_title_index
            .and_then(|idx| self.titles.get(idx))
            .map(|title| title.chapters.as_slice())
            .unwrap_or(&[])
    }

    /// Returns the currently selected title index, if any.
    pub const fn selected_title_index(&self) -> Option<usize> {
        self.selected_title_index
    }

    /// Returns the currently selected chapter index, if any.
    pub const fn selected_chapter_index(&self) -> Option<usize> {
        self.selected_chapter_index
    }

    /// Returns the active segment (`Titles` or `Chapters`).
    pub const fn selected_segment(&self) -> PlaybackNavigationSegment {
        self.selected_segment
    }

    /// Switches the active segment (`Titles` or `Chapters`) and updates column visibility.
    pub fn set_selected_segment(&mut self, segment: PlaybackNavigationSegment) {
        self.selected_segment = segment;
        self.sync_column_visibility();
    }

    /// Returns `true` when the segment selector is hidden (only one list is non-empty).
    pub const fn is_selector_hidden(&self) -> bool {
        self.selector_hidden
    }

    /// Returns `true` when the popover is currently displaying chapters (`showingChapters`).
    pub const fn showing_chapters(&self) -> bool {
        matches!(self.selected_segment, PlaybackNavigationSegment::Chapters)
    }

    /// Returns the table column descriptors (`name`, `duration`).
    pub fn table_columns(&self) -> &[TableColumnDescriptor; 2] {
        &self.columns
    }

    /// Activates the row at `row` in the currently displayed list (`goToSelection:`).
    ///
    /// Selecting a chapter updates `selected_chapter_index` and closes the popover.
    /// Selecting a title updates `selected_title_index`; if that title has chapters,
    /// the segment switches to `Chapters` and the popover stays open, otherwise it closes.
    pub fn go_to_selection(&mut self, row: usize) -> VlcResult<()> {
        if self.showing_chapters() {
            let chapter_count = self.active_chapters().len();
            if row >= chapter_count {
                return Err(VlcError::InvalidArg(format!(
                    "chapter row {row} out of range (count {chapter_count})"
                )));
            }
            self.selected_chapter_index = Some(row);
            self.close_popover();
            return Ok(());
        }

        if row >= self.titles.len() {
            return Err(VlcError::InvalidArg(format!(
                "title row {row} out of range (count {})",
                self.titles.len()
            )));
        }

        let has_chapters = self.titles[row].chapter_count() > 0;
        self.selected_title_index = Some(row);
        self.selected_chapter_index = if has_chapters { Some(0) } else { None };
        if has_chapters {
            self.selected_segment = PlaybackNavigationSegment::Chapters;
            self.sync_column_visibility();
            self.refresh_layout_state();
        } else {
            self.close_popover();
        }
        Ok(())
    }

    fn sync_column_visibility(&mut self) {
        self.columns[1].hidden = !self.showing_chapters();
    }

    fn refresh_layout_state(&mut self) {
        let has_titles = self.titles.len() > 1;
        let has_chapters = !self.active_chapters().is_empty();
        if !has_titles && !has_chapters {
            self.selector_hidden = true;
            self.close_popover();
            return;
        }

        self.selector_hidden = !has_titles || !has_chapters;
        if self.selector_hidden {
            self.selected_segment = if has_titles {
                PlaybackNavigationSegment::Titles
            } else {
                PlaybackNavigationSegment::Chapters
            };
        }
        self.sync_column_visibility();
    }
}

impl PlaybackSettingsPopoverController for VlcTitlesAndChaptersPopoverController {
    fn player_controller(&self) -> &PlayerControllerRef {
        self.base.player_controller()
    }

    fn popover_attachment(&self) -> Option<&PopoverAttachment> {
        self.base.popover_attachment()
    }

    fn is_popover_visible(&self) -> bool {
        self.base.is_popover_visible()
    }

    fn prepare_for_popover(&mut self, attachment: PopoverAttachment) -> VlcResult<()> {
        self.base.prepare_for_popover(attachment)?;
        self.refresh_layout_state();
        Ok(())
    }

    fn show_popover(&mut self, attachment: PopoverAttachment) -> VlcResult<()> {
        self.base.show_popover(attachment)?;
        self.refresh_layout_state();
        Ok(())
    }

    fn close_popover(&mut self) {
        self.base.close_popover();
    }

    fn refresh(&mut self) {
        self.base.refresh();
        self.refresh_layout_state();
    }

    fn delay_category(&self) -> EsCategory {
        self.base.delay_category()
    }
}

impl TableViewDataSource for VlcTitlesAndChaptersPopoverController {
    fn number_of_rows_in_table_view(&self) -> usize {
        if self.showing_chapters() {
            self.active_chapters().len()
        } else {
            self.titles.len()
        }
    }

    fn object_value_for_table_column(&self, column_id: &str, row: usize) -> Option<&str> {
        if !self.showing_chapters() {
            let title = self.titles.get(row)?;
            return match column_id {
                NAME_COLUMN_ID => Some(title.name.as_str()),
                _ => None,
            };
        }

        let chapter = self.active_chapters().get(row)?;
        match column_id {
            NAME_COLUMN_ID => Some(chapter.name.as_str()),
            DURATION_COLUMN_ID => Some(chapter.duration_string.as_str()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_titles() -> Vec<TitleEntry> {
        vec![
            TitleEntry::new(
                "Title 1 (05:00)",
                vlc_tick_from_sec(300),
                vec![
                    ChapterEntry::new("Prologue", "01:30", 0, vlc_tick_from_sec(90)),
                    ChapterEntry::new(
                        "Main Scene",
                        "03:30",
                        vlc_tick_from_sec(90),
                        vlc_tick_from_sec(210),
                    ),
                ],
            ),
            TitleEntry::new("Bonus Feature (02:00)", vlc_tick_from_sec(120), Vec::new()),
        ]
    }

    #[test]
    fn upstream_constants_and_nonnull_validation() {
        assert_eq!(
            UPSTREAM_HEADER_PATH,
            "modules/gui/macosx/windows/controlsbar/VLCTitlesAndChaptersPopoverController.h"
        );
        assert_eq!(
            UPSTREAM_SUPERCLASS_HEADER,
            "VLCPlaybackSettingsPopoverController.h"
        );
        assert_eq!(UPSTREAM_TABLE_DATASOURCE_PROTOCOL, "NSTableViewDataSource");

        assert!(matches!(
            PlayerControllerRef::new("  ", true),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            PopoverAttachment::new("", "anchor"),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn table_datasource_exposes_titles_and_chapters() {
        let player = PlayerControllerRef::new("main-player", true).expect("valid player ref");
        let mut controller =
            VlcTitlesAndChaptersPopoverController::init_with_player_controller(player);
        controller.set_titles(sample_titles(), Some(0), Some(1));

        assert!(controller.showing_chapters());
        assert!(!controller.is_selector_hidden());
        assert!(!controller.table_columns()[1].hidden);
        assert_eq!(controller.number_of_rows_in_table_view(), 2);
        assert_eq!(
            controller.object_value_for_table_column(NAME_COLUMN_ID, 0),
            Some("Prologue")
        );
        assert_eq!(
            controller.object_value_for_table_column(DURATION_COLUMN_ID, 1),
            Some("03:30")
        );
        assert_eq!(
            controller.object_value_for_table_column(NAME_COLUMN_ID, 9),
            None
        );

        controller.set_selected_segment(PlaybackNavigationSegment::Titles);
        assert!(!controller.showing_chapters());
        assert!(controller.table_columns()[1].hidden);
        assert_eq!(controller.number_of_rows_in_table_view(), 2);
        assert_eq!(
            controller.object_value_for_table_column(NAME_COLUMN_ID, 1),
            Some("Bonus Feature (02:00)")
        );
    }

    #[test]
    fn popover_lifecycle_and_empty_media_auto_closes() {
        let player = PlayerControllerRef::new("main-player", true).expect("valid player ref");
        let mut controller =
            VlcTitlesAndChaptersPopoverController::init_with_player_controller(player);
        let attachment =
            PopoverAttachment::new("titles-chapters-popover", "titles-button").expect("valid");

        controller
            .show_popover(attachment.clone())
            .expect("show succeeds");
        // With no titles or chapters, refresh closes the popover automatically.
        assert!(!controller.is_popover_visible());

        controller.set_titles(sample_titles(), Some(0), Some(0));
        controller
            .prepare_for_popover(attachment.clone())
            .expect("prepare succeeds");
        assert_eq!(controller.as_base().visibility(), PopoverVisibility::Prepared);

        controller.show_popover(attachment).expect("show succeeds");
        assert!(controller.is_popover_visible());
    }

    #[test]
    fn selection_transitions_and_bounds_checks() {
        let player = PlayerControllerRef::new("main-player", true).expect("valid player ref");
        let mut controller =
            VlcTitlesAndChaptersPopoverController::init_with_player_controller(player);
        controller.set_titles(sample_titles(), Some(1), None);
        let attachment =
            PopoverAttachment::new("titles-chapters-popover", "titles-button").expect("valid");
        controller.show_popover(attachment).expect("show succeeds");

        // Title 1 has 0 chapters, so refresh selects Titles segment with selector hidden.
        assert!(!controller.showing_chapters());
        assert!(controller.is_selector_hidden());

        // Selecting title 0 (which has chapters) switches to Chapters and keeps popover open.
        controller.go_to_selection(0).expect("valid title row");
        assert!(controller.showing_chapters());
        assert_eq!(controller.selected_title_index(), Some(0));
        assert!(controller.is_popover_visible());

        // Selecting chapter 1 updates chapter index and closes the popover.
        controller.go_to_selection(1).expect("valid chapter row");
        assert_eq!(controller.selected_chapter_index(), Some(1));
        assert!(!controller.is_popover_visible());

        assert!(matches!(
            controller.go_to_selection(99),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
