//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/macosx/library/video-library/VLCLibraryVideoViewController.h`
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/library/video-library/VLCLibraryVideoViewController.h`
//! - Copyright (C) 2022 VLC authors and VideoLAN (Claudio Cambra)
//! - License: GPL-2.0-or-later (compatible with MediaStrike / `videolan/vlc`
//!   LGPL-2.1-or-later and GPL-2.0-or-later dual/module licensing).
//!
//! Self-contained Rust interface & state model for `VLCLibraryVideoViewController`,
//! its view outlets, segment data sources, and `VLCLibraryItemPresentingCapable`
//! contract.

use std::fmt;

use crate::prelude::*;

/// Placeholder width constraint constant (182 pt) used by the video library placeholder view.
pub const VIDEO_PLACEHOLDER_IMAGE_WIDTH: f64 = 182.0;
/// Placeholder height constraint constant (114 pt) used by the video library placeholder view.
pub const VIDEO_PLACEHOLDER_IMAGE_HEIGHT: f64 = 114.0;
/// Default placeholder message displayed when the video library is empty.
pub const VIDEO_PLACEHOLDER_MESSAGE: &str =
    "Your videos will appear here.\nGo to the Browse section to add videos you love.";

/// Logical identifier for an AppKit `NSView` outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsView {
    pub identifier: String,
    pub hidden: bool,
}

impl NsView {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            hidden: false,
        }
    }
}

/// Edge insets mirroring `NSEdgeInsets`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsEdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

/// Logical representation of an AppKit `NSScrollView` outlet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NsScrollView {
    pub identifier: String,
    pub hidden: bool,
    pub automatically_adjusts_content_insets: bool,
    pub content_insets: NsEdgeInsets,
    pub scroller_insets: NsEdgeInsets,
}

impl NsScrollView {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            hidden: false,
            automatically_adjusts_content_insets: false,
            content_insets: NsEdgeInsets::default(),
            scroller_insets: NsEdgeInsets::default(),
        }
    }
}

/// Logical representation of an AppKit `NSSplitView` outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsSplitView {
    pub identifier: String,
    pub hidden: bool,
}

impl NsSplitView {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            hidden: false,
        }
    }
}

/// Logical representation of an AppKit `NSTableView` outlet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NsTableView {
    pub identifier: String,
    pub hidden: bool,
    pub floats_group_rows: bool,
    pub row_height: f64,
    pub registered_cell_identifiers: Vec<String>,
    pub selected_rows: Vec<usize>,
    pub last_scrolled_row: Option<usize>,
}

impl NsTableView {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            hidden: false,
            floats_group_rows: false,
            row_height: 0.0,
            registered_cell_identifiers: Vec::new(),
            selected_rows: Vec::new(),
            last_scrolled_row: None,
        }
    }

    pub fn register_identifier(&mut self, cell_id: impl Into<String>) {
        let id = cell_id.into();
        if !self.registered_cell_identifiers.contains(&id) {
            self.registered_cell_identifiers.push(id);
        }
    }

    pub fn select_row(&mut self, row: usize) {
        self.selected_rows.clear();
        self.selected_rows.push(row);
        self.last_scrolled_row = Some(row);
    }
}

/// Index path identifying a collection item `(section, item)`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct LibraryIndexPath {
    pub section: usize,
    pub item: usize,
}

impl LibraryIndexPath {
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Forward-declared `VLCLibraryCollectionView` state model.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VLCLibraryCollectionView {
    pub identifier: String,
    pub hidden: bool,
    pub header_reference_size: (f64, f64),
    pub minimum_line_spacing: f64,
    pub minimum_interitem_spacing: f64,
    pub section_inset: NsEdgeInsets,
    pub registered_item_identifiers: Vec<String>,
    pub selected_index_paths: Vec<LibraryIndexPath>,
    pub last_scrolled_index_paths: Vec<LibraryIndexPath>,
}

impl VLCLibraryCollectionView {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            hidden: false,
            header_reference_size: (0.0, 0.0),
            minimum_line_spacing: 0.0,
            minimum_interitem_spacing: 0.0,
            section_inset: NsEdgeInsets::default(),
            registered_item_identifiers: Vec::new(),
            selected_index_paths: Vec::new(),
            last_scrolled_index_paths: Vec::new(),
        }
    }

    pub fn select_and_scroll_to(&mut self, index_path: LibraryIndexPath) {
        self.selected_index_paths.clear();
        self.selected_index_paths.push(index_path);
        self.last_scrolled_index_paths = vec![index_path];
    }
}

/// Segment types handled by `VLCLibraryVideoViewController`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum VlcLibrarySegmentType {
    #[default]
    Video,
    Shows,
    Movies,
    Other,
}

/// Display mode segment (`VLCLibraryViewModeSegment`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum VlcLibraryViewModeSegment {
    #[default]
    Grid,
    List,
}

/// Protocol equivalent of `@protocol VLCMediaLibraryItemProtocol`.
pub trait VLCMediaLibraryItemProtocol {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
    fn duration(&self) -> VlcTick;
}

/// Protocol equivalent of `@protocol VLCLibraryItemPresentingCapable`.
pub trait VLCLibraryItemPresentingCapable {
    fn present_library_item(&mut self, library_item: &dyn VLCMediaLibraryItemProtocol);
}

/// Lightweight library item snapshot implementing `VLCMediaLibraryItemProtocol`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryItem {
    pub id: i64,
    pub title: String,
    pub duration: VlcTick,
}

impl VlcMediaLibraryItem {
    pub fn new(id: i64, title: impl Into<String>, duration: VlcTick) -> Self {
        Self {
            id,
            title: title.into(),
            duration,
        }
    }
}

impl VLCMediaLibraryItemProtocol for VlcMediaLibraryItem {
    fn library_id(&self) -> i64 {
        self.id
    }

    fn display_string(&self) -> &str {
        &self.title
    }

    fn duration(&self) -> VlcTick {
        self.duration
    }
}

/// Active presentation target inside `VLCLibraryWindow`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum VlcLibraryPresentationState {
    #[default]
    None,
    LibraryPage,
    Placeholder(String),
    NoResults,
}

/// Forward-declared `VLCLibraryWindow` holding view outlets and presentation state.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCLibraryWindow {
    pub video_library_view: NsView,
    pub video_library_collection_view_scroll_view: NsScrollView,
    pub video_library_collection_view: VLCLibraryCollectionView,
    pub video_library_split_view: NsSplitView,
    pub video_library_groups_table_view_scroll_view: NsScrollView,
    pub video_library_groups_table_view: NsTableView,
    pub video_library_group_selection_table_view_scroll_view: NsScrollView,
    pub video_library_group_selection_table_view: NsTableView,
    pub library_segment_type: VlcLibrarySegmentType,
    pub video_library_view_mode: VlcLibraryViewModeSegment,
    pub shows_library_view_mode: VlcLibraryViewModeSegment,
    pub movies_library_view_mode: VlcLibraryViewModeSegment,
    pub embedded_video_playback_active: bool,
    pub loading_overlay_visible: bool,
    pub presentation_state: VlcLibraryPresentationState,
    pub video_media_ids: Vec<i64>,
    pub show_ids: Vec<i64>,
    pub movie_ids: Vec<i64>,
    pub filter_string: String,
}

impl Default for VLCLibraryWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCLibraryWindow {
    pub fn new() -> Self {
        Self {
            video_library_view: NsView::new("videoLibraryView"),
            video_library_collection_view_scroll_view: NsScrollView::new(
                "videoLibraryCollectionViewScrollView",
            ),
            video_library_collection_view: VLCLibraryCollectionView::new(
                "videoLibraryCollectionView",
            ),
            video_library_split_view: NsSplitView::new("videoLibrarySplitView"),
            video_library_groups_table_view_scroll_view: NsScrollView::new(
                "videoLibraryGroupsTableViewScrollView",
            ),
            video_library_groups_table_view: NsTableView::new("videoLibraryGroupsTableView"),
            video_library_group_selection_table_view_scroll_view: NsScrollView::new(
                "videoLibraryGroupSelectionTableViewScrollView",
            ),
            video_library_group_selection_table_view: NsTableView::new(
                "videoLibraryGroupSelectionTableView",
            ),
            library_segment_type: VlcLibrarySegmentType::Video,
            video_library_view_mode: VlcLibraryViewModeSegment::Grid,
            shows_library_view_mode: VlcLibraryViewModeSegment::Grid,
            movies_library_view_mode: VlcLibraryViewModeSegment::Grid,
            embedded_video_playback_active: false,
            loading_overlay_visible: false,
            presentation_state: VlcLibraryPresentationState::None,
            video_media_ids: Vec::new(),
            show_ids: Vec::new(),
            movie_ids: Vec::new(),
            filter_string: String::new(),
        }
    }

    pub fn display_no_results_message(&mut self) {
        self.presentation_state = VlcLibraryPresentationState::NoResults;
    }

    pub fn display_placeholder(&mut self, message: impl Into<String>) {
        self.presentation_state = VlcLibraryPresentationState::Placeholder(message.into());
    }

    pub fn display_library_page(&mut self) {
        self.presentation_state = VlcLibraryPresentationState::LibraryPage;
    }

    pub fn show_loading_overlay(&mut self) {
        self.loading_overlay_visible = true;
    }

    pub fn hide_loading_overlay(&mut self) {
        self.loading_overlay_visible = false;
    }
}

/// Forward-declared `VLCLibraryVideoDataSource`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCLibraryVideoDataSource {
    pub connected: bool,
    pub reload_count: usize,
    pub item_ids: Vec<i64>,
}

impl VLCLibraryVideoDataSource {
    pub fn new(item_ids: Vec<i64>) -> Self {
        Self {
            connected: true,
            reload_count: 0,
            item_ids,
        }
    }

    pub fn connect(&mut self) {
        self.connected = true;
    }

    pub fn disconnect(&mut self) {
        self.connected = false;
    }

    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }

    pub fn index_path_for_library_item(&self, item_id: i64) -> Option<LibraryIndexPath> {
        self.item_ids
            .iter()
            .position(|&id| id == item_id)
            .map(|idx| LibraryIndexPath::new(0, idx))
    }

    pub fn row_for_library_item(&self, item_id: i64) -> Option<usize> {
        self.item_ids.iter().position(|&id| id == item_id)
    }
}

/// Forward-declared `VLCLibraryShowsDataSource`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCLibraryShowsDataSource {
    pub connected: bool,
    pub reload_count: usize,
    pub show_ids: Vec<i64>,
}

impl VLCLibraryShowsDataSource {
    pub fn new(show_ids: Vec<i64>) -> Self {
        Self {
            connected: true,
            reload_count: 0,
            show_ids,
        }
    }

    pub fn connect(&mut self) {
        self.connected = true;
    }

    pub fn disconnect(&mut self) {
        self.connected = false;
    }

    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }
}

/// Forward-declared `VLCLibraryMoviesDataSource`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCLibraryMoviesDataSource {
    pub connected: bool,
    pub reload_count: usize,
    pub movie_ids: Vec<i64>,
}

impl VLCLibraryMoviesDataSource {
    pub fn new(movie_ids: Vec<i64>) -> Self {
        Self {
            connected: true,
            reload_count: 0,
            movie_ids,
        }
    }

    pub fn connect(&mut self) {
        self.connected = true;
    }

    pub fn disconnect(&mut self) {
        self.connected = false;
    }

    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }
}

/// Active data source tag returned by `current_data_source_kind`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum VlcActiveVideoDataSource {
    Video,
    Shows,
    Movies,
}

/// Controller for the video library views (`VLCLibraryVideoViewController`).
///
/// Mirrors the interface declared in
/// `modules/gui/macosx/library/video-library/VLCLibraryVideoViewController.h`,
/// inheriting the segment controller contract from
/// `VLCLibraryAbstractMediaLibrarySegmentViewController` and conforming to
/// `VLCLibraryItemPresentingCapable`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCLibraryVideoViewController {
    library_window: VLCLibraryWindow,
    connected: bool,
    library_video_data_source: Option<VLCLibraryVideoDataSource>,
    library_shows_data_source: Option<VLCLibraryShowsDataSource>,
    library_movies_data_source: Option<VLCLibraryMoviesDataSource>,
    awaiting_presenting_library_item_id: Option<i64>,
}

impl fmt::Display for VLCLibraryVideoViewController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCLibraryVideoViewController(segment={:?}, connected={})",
            self.library_window.library_segment_type, self.connected
        )
    }
}

impl VLCLibraryVideoViewController {
    /// `- (instancetype)initWithLibraryWindow:(VLCLibraryWindow *)libraryWindow;`
    pub fn init_with_library_window(mut library_window: VLCLibraryWindow) -> Self {
        library_window
            .video_library_group_selection_table_view
            .floats_group_rows = false;
        library_window
            .video_library_group_selection_table_view
            .register_identifier("VLCVideoLibraryTableViewCellIdentifier");
        library_window
            .video_library_groups_table_view
            .register_identifier("VLCVideoLibraryTableViewCellIdentifier");

        Self {
            library_window,
            connected: false,
            library_video_data_source: None,
            library_shows_data_source: None,
            library_movies_data_source: None,
            awaiting_presenting_library_item_id: None,
        }
    }

    // --- Inherited VLCLibraryAbstractMediaLibrarySegmentViewController surface ---

    pub fn connected(&self) -> bool {
        self.connected
    }

    pub fn connect(&mut self) {
        self.connected = true;
        match self.current_data_source_kind() {
            Some(VlcActiveVideoDataSource::Video) => {
                if let Some(ds) = self.library_video_data_source.as_mut() {
                    ds.connect();
                }
            }
            Some(VlcActiveVideoDataSource::Shows) => {
                if let Some(ds) = self.library_shows_data_source.as_mut() {
                    ds.connect();
                }
            }
            Some(VlcActiveVideoDataSource::Movies) => {
                if let Some(ds) = self.library_movies_data_source.as_mut() {
                    ds.connect();
                }
            }
            None => {}
        }
    }

    pub fn disconnect(&mut self) {
        self.connected = false;
        if let Some(ds) = self.library_video_data_source.as_mut() {
            ds.disconnect();
        }
        if let Some(ds) = self.library_shows_data_source.as_mut() {
            ds.disconnect();
        }
        if let Some(ds) = self.library_movies_data_source.as_mut() {
            ds.disconnect();
        }
    }

    pub fn placeholder_image_view_size_constraints(&self) -> (f64, f64) {
        (VIDEO_PLACEHOLDER_IMAGE_WIDTH, VIDEO_PLACEHOLDER_IMAGE_HEIGHT)
    }

    pub fn current_data_source_kind(&self) -> Option<VlcActiveVideoDataSource> {
        match self.library_window.library_segment_type {
            VlcLibrarySegmentType::Video => {
                self.library_video_data_source.as_ref().map(|_| VlcActiveVideoDataSource::Video)
            }
            VlcLibrarySegmentType::Shows => {
                self.library_shows_data_source.as_ref().map(|_| VlcActiveVideoDataSource::Shows)
            }
            VlcLibrarySegmentType::Movies => {
                self.library_movies_data_source.as_ref().map(|_| VlcActiveVideoDataSource::Movies)
            }
            VlcLibrarySegmentType::Other => None,
        }
    }

    // --- Read-only properties declared in VLCLibraryVideoViewController.h ---

    pub fn video_library_view(&self) -> &NsView {
        &self.library_window.video_library_view
    }

    pub fn video_library_collection_view_scroll_view(&self) -> &NsScrollView {
        &self.library_window.video_library_collection_view_scroll_view
    }

    pub fn video_library_collection_view(&self) -> &VLCLibraryCollectionView {
        &self.library_window.video_library_collection_view
    }

    pub fn video_library_split_view(&self) -> &NsSplitView {
        &self.library_window.video_library_split_view
    }

    pub fn video_library_groups_table_view_scroll_view(&self) -> &NsScrollView {
        &self.library_window.video_library_groups_table_view_scroll_view
    }

    pub fn video_library_groups_table_view(&self) -> &NsTableView {
        &self.library_window.video_library_groups_table_view
    }

    pub fn video_library_group_selection_table_view_scroll_view(&self) -> &NsScrollView {
        &self
            .library_window
            .video_library_group_selection_table_view_scroll_view
    }

    pub fn video_library_group_selection_table_view(&self) -> &NsTableView {
        &self.library_window.video_library_group_selection_table_view
    }

    pub fn library_video_data_source(&self) -> Option<&VLCLibraryVideoDataSource> {
        self.library_video_data_source.as_ref()
    }

    pub fn library_shows_data_source(&self) -> Option<&VLCLibraryShowsDataSource> {
        self.library_shows_data_source.as_ref()
    }

    pub fn library_movies_data_source(&self) -> Option<&VLCLibraryMoviesDataSource> {
        self.library_movies_data_source.as_ref()
    }

    pub fn library_window(&self) -> &VLCLibraryWindow {
        &self.library_window
    }

    pub fn library_window_mut(&mut self) -> &mut VLCLibraryWindow {
        &mut self.library_window
    }

    // --- Presentation methods declared in VLCLibraryVideoViewController.h ---

    /// `- (void)presentVideoView;`
    pub fn present_video_view(&mut self) {
        self.library_window.library_segment_type = VlcLibrarySegmentType::Video;
        self.teardown_shows_data_source();
        self.teardown_movies_data_source();

        if self.library_video_data_source.is_none() {
            self.library_video_data_source = Some(VLCLibraryVideoDataSource::new(
                self.library_window.video_media_ids.clone(),
            ));
        }

        if let Some(ds) = self.library_video_data_source.as_mut() {
            ds.item_ids = self.library_window.video_media_ids.clone();
            ds.reload_data();
        }

        if !self.library_window.video_media_ids.is_empty() {
            let mode = self.library_window.video_library_view_mode;
            self.apply_view_mode(mode, false);
        } else if !self.library_window.filter_string.is_empty() {
            self.library_window.display_no_results_message();
        } else {
            self.library_window
                .display_placeholder(VIDEO_PLACEHOLDER_MESSAGE);
        }
    }

    /// `- (void)presentShowsView;`
    pub fn present_shows_view(&mut self) {
        self.library_window.library_segment_type = VlcLibrarySegmentType::Shows;
        self.teardown_video_data_source();
        self.teardown_movies_data_source();

        if self.library_shows_data_source.is_none() {
            self.library_shows_data_source = Some(VLCLibraryShowsDataSource::new(
                self.library_window.show_ids.clone(),
            ));
        }

        self.library_window
            .video_library_collection_view
            .header_reference_size = (0.0, 0.0);

        if let Some(ds) = self.library_shows_data_source.as_mut() {
            ds.show_ids = self.library_window.show_ids.clone();
            ds.reload_data();
        }

        if !self.library_window.show_ids.is_empty() {
            let mode = self.library_window.shows_library_view_mode;
            self.apply_view_mode(mode, true);
        } else if !self.library_window.filter_string.is_empty() {
            self.library_window.display_no_results_message();
        } else {
            self.library_window
                .display_placeholder(VIDEO_PLACEHOLDER_MESSAGE);
        }
    }

    /// `- (void)presentMoviesView;`
    pub fn present_movies_view(&mut self) {
        self.library_window.library_segment_type = VlcLibrarySegmentType::Movies;
        self.teardown_video_data_source();
        self.teardown_shows_data_source();

        if self.library_movies_data_source.is_none() {
            self.library_movies_data_source = Some(VLCLibraryMoviesDataSource::new(
                self.library_window.movie_ids.clone(),
            ));
        }

        if let Some(ds) = self.library_movies_data_source.as_mut() {
            ds.movie_ids = self.library_window.movie_ids.clone();
            ds.reload_data();
        }

        if !self.library_window.movie_ids.is_empty() {
            let mode = self.library_window.movies_library_view_mode;
            self.apply_view_mode(mode, false);
        } else if !self.library_window.filter_string.is_empty() {
            self.library_window.display_no_results_message();
        } else {
            self.library_window
                .display_placeholder(VIDEO_PLACEHOLDER_MESSAGE);
        }
    }

    /// `- (void)presentLibraryItem:(id<VLCMediaLibraryItemProtocol>)libraryItem;`
    pub fn present_library_item_opt(
        &mut self,
        library_item: Option<&dyn VLCMediaLibraryItemProtocol>,
    ) {
        let Some(item) = library_item else {
            return;
        };
        self.awaiting_presenting_library_item_id = Some(item.library_id());
    }

    /// Completes pending item presentation once the video data source finishes updating.
    pub fn complete_pending_library_item_presentation(&mut self) -> VlcResult<bool> {
        let Some(item_id) = self.awaiting_presenting_library_item_id.take() else {
            return Ok(false);
        };
        let Some(ds) = self.library_video_data_source.as_ref() else {
            return Err(VlcError::NoObj);
        };

        match self.library_window.video_library_view_mode {
            VlcLibraryViewModeSegment::Grid => {
                if let Some(index_path) = ds.index_path_for_library_item(item_id) {
                    self.library_window
                        .video_library_collection_view
                        .select_and_scroll_to(index_path);
                    return Ok(true);
                }
            }
            VlcLibraryViewModeSegment::List => {
                if let Some(row) = ds.row_for_library_item(item_id) {
                    self.library_window
                        .video_library_group_selection_table_view
                        .select_row(row);
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    pub fn awaiting_presenting_library_item_id(&self) -> Option<i64> {
        self.awaiting_presenting_library_item_id
    }

    fn apply_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment, is_shows_segment: bool) {
        self.library_window.display_library_page();
        match view_mode {
            VlcLibraryViewModeSegment::Grid => {
                self.library_window.video_library_split_view.hidden = true;
                self.library_window
                    .video_library_collection_view_scroll_view
                    .hidden = false;
            }
            VlcLibraryViewModeSegment::List => {
                self.library_window
                    .video_library_collection_view_scroll_view
                    .hidden = true;
                self.library_window.video_library_split_view.hidden = false;
                self.library_window
                    .video_library_groups_table_view_scroll_view
                    .hidden = !is_shows_segment;
            }
        }
    }

    fn teardown_video_data_source(&mut self) {
        if let Some(ds) = self.library_video_data_source.as_mut() {
            ds.disconnect();
        }
        self.library_video_data_source = None;
    }

    fn teardown_shows_data_source(&mut self) {
        if let Some(ds) = self.library_shows_data_source.as_mut() {
            ds.disconnect();
        }
        self.library_shows_data_source = None;
    }

    fn teardown_movies_data_source(&mut self) {
        if let Some(ds) = self.library_movies_data_source.as_mut() {
            ds.disconnect();
        }
        self.library_movies_data_source = None;
    }
}

impl VLCLibraryItemPresentingCapable for VLCLibraryVideoViewController {
    fn present_library_item(&mut self, library_item: &dyn VLCMediaLibraryItemProtocol) {
        self.present_library_item_opt(Some(library_item));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_sets_expected_defaults_and_outlets() {
        let window = VLCLibraryWindow::new();
        let ctrl = VLCLibraryVideoViewController::init_with_library_window(window);

        assert!(!ctrl.connected());
        assert!(ctrl.library_video_data_source().is_none());
        assert!(ctrl.library_shows_data_source().is_none());
        assert!(ctrl.library_movies_data_source().is_none());
        assert!(!ctrl.video_library_group_selection_table_view().floats_group_rows);
        assert_eq!(
            ctrl.placeholder_image_view_size_constraints(),
            (VIDEO_PLACEHOLDER_IMAGE_WIDTH, VIDEO_PLACEHOLDER_IMAGE_HEIGHT)
        );
    }

    #[test]
    fn switching_between_video_shows_and_movies_tears_down_inactive_sources() {
        let mut window = VLCLibraryWindow::new();
        window.video_media_ids = vec![10, 20];
        window.show_ids = vec![100];
        window.movie_ids = vec![200, 201];
        window.shows_library_view_mode = VlcLibraryViewModeSegment::List;
        window.movies_library_view_mode = VlcLibraryViewModeSegment::List;

        let mut ctrl = VLCLibraryVideoViewController::init_with_library_window(window);

        ctrl.present_video_view();
        assert!(ctrl.library_video_data_source().is_some());
        assert!(ctrl.library_shows_data_source().is_none());
        assert!(ctrl.library_movies_data_source().is_none());
        assert!(ctrl.video_library_split_view().hidden);
        assert!(!ctrl.video_library_collection_view_scroll_view().hidden);

        ctrl.present_shows_view();
        assert!(ctrl.library_video_data_source().is_none());
        assert!(ctrl.library_shows_data_source().is_some());
        assert!(!ctrl.video_library_split_view().hidden);
        assert!(!ctrl.video_library_groups_table_view_scroll_view().hidden);

        ctrl.present_movies_view();
        assert!(ctrl.library_shows_data_source().is_none());
        assert!(ctrl.library_movies_data_source().is_some());
        assert!(!ctrl.video_library_split_view().hidden);
        assert!(ctrl.video_library_groups_table_view_scroll_view().hidden);
    }

    #[test]
    fn empty_library_displays_placeholder_or_no_results() {
        let mut window = VLCLibraryWindow::new();
        let mut ctrl = VLCLibraryVideoViewController::init_with_library_window(window.clone());
        ctrl.present_video_view();
        assert_eq!(
            ctrl.library_window().presentation_state,
            VlcLibraryPresentationState::Placeholder(VIDEO_PLACEHOLDER_MESSAGE.to_string())
        );

        window.filter_string = "missing".to_string();
        let mut filtered_ctrl = VLCLibraryVideoViewController::init_with_library_window(window);
        filtered_ctrl.present_movies_view();
        assert_eq!(
            filtered_ctrl.library_window().presentation_state,
            VlcLibraryPresentationState::NoResults
        );
    }

    #[test]
    fn present_library_item_selects_in_grid_and_list_modes() {
        let mut window = VLCLibraryWindow::new();
        window.video_media_ids = vec![7, 42, 99];
        let mut ctrl = VLCLibraryVideoViewController::init_with_library_window(window);
        ctrl.present_video_view();

        let item = VlcMediaLibraryItem::new(42, "Demo Video", vlc_tick_from_sec(120));
        ctrl.present_library_item(&item);
        assert_eq!(ctrl.awaiting_presenting_library_item_id(), Some(42));
        assert_eq!(ctrl.complete_pending_library_item_presentation(), Ok(true));
        assert_eq!(
            ctrl.video_library_collection_view().selected_index_paths,
            vec![LibraryIndexPath::new(0, 1)]
        );

        ctrl.library_window_mut().video_library_view_mode = VlcLibraryViewModeSegment::List;
        ctrl.present_library_item(&item);
        assert_eq!(ctrl.complete_pending_library_item_presentation(), Ok(true));
        assert_eq!(
            ctrl.video_library_group_selection_table_view().selected_rows,
            vec![1]
        );
    }
}
