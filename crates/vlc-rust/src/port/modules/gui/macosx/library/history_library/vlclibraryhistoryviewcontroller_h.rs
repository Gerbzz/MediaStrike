//! Pure-Rust port of `modules/gui/macosx/library/history-library/VLCLibraryHistoryViewController.h`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/history-library/VLCLibraryHistoryViewController.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later);
//!   compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later licensing.
//!
//! This module provides a pure-Rust interface and state machine mirroring
//! `VLCLibraryHistoryViewController`, its inherited segment-controller contract
//! from `VLCLibraryAbstractMediaLibrarySegmentViewController` and
//! `VLCLibraryAbstractSegmentViewController`, and its `presentHistoryView` entry point.

use crate::prelude::*;

/// Default width constraint (in points) for the history placeholder image view.
pub const VLC_HISTORY_PLACEHOLDER_WIDTH: f64 = 182.0;

/// Default height constraint (in points) for the history placeholder image view.
pub const VLC_HISTORY_PLACEHOLDER_HEIGHT: f64 = 114.0;

/// Default localized placeholder message when playback history is empty.
pub const VLC_HISTORY_EMPTY_PLACEHOLDER_MESSAGE: &str = "Your playback history will appear here.";

/// View mode selected for the history library segment (`VLCLibraryViewModeSegment`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryHistoryViewMode {
    #[default]
    Grid,
    List,
}

/// Active segment type in the enclosing library window (`VLCLibrarySegmentType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibrarySegmentKind {
    #[default]
    History,
    Other(u32),
}

/// Size constraints applied to the empty-state placeholder image view.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcPlaceholderSizeConstraints {
    pub width: f64,
    pub height: f64,
}

impl Default for VlcPlaceholderSizeConstraints {
    fn default() -> Self {
        Self {
            width: VLC_HISTORY_PLACEHOLDER_WIDTH,
            height: VLC_HISTORY_PLACEHOLDER_HEIGHT,
        }
    }
}

/// Section/item coordinates mirroring `NSIndexPath` for collection view selection.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct VlcHistoryIndexPath {
    pub section: usize,
    pub item: usize,
}

impl VlcHistoryIndexPath {
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Active view currently presented inside the library target view.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum VlcHistoryPresentedView {
    #[default]
    Hidden,
    CollectionView,
    TableView,
    NoResults,
    Placeholder {
        message: String,
        constraints: VlcPlaceholderSizeConstraints,
    },
}

/// Data source contract consumed by [`VlcLibraryHistoryViewController`].
///
/// Mirrors the subset of `VLCLibraryDataSource` / `VLCLibraryHistoryDataSource`
/// used by `VLCLibraryHistoryViewController`.
pub trait VlcHistoryViewDataSource {
    fn is_table_view_active(&self) -> bool;
    fn set_table_view_active(&mut self, active: bool);
    fn section_count(&self) -> usize;
    fn filter_string(&self) -> &str;
    fn reload_data(&mut self) -> VlcResult<()>;
    fn connect(&mut self) {}
    fn disconnect(&mut self) {}
}

/// Default in-memory data source state for [`VlcLibraryHistoryViewController`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryHistoryDataSourceState {
    pub table_view_active: bool,
    pub section_count: usize,
    pub filter_string: String,
    pub reload_count: u64,
    pub connected: bool,
}

impl VlcLibraryHistoryDataSourceState {
    pub fn new() -> Self {
        Self::default()
    }
}

impl VlcHistoryViewDataSource for VlcLibraryHistoryDataSourceState {
    fn is_table_view_active(&self) -> bool {
        self.table_view_active
    }

    fn set_table_view_active(&mut self, active: bool) {
        self.table_view_active = active;
    }

    fn section_count(&self) -> usize {
        self.section_count
    }

    fn filter_string(&self) -> &str {
        &self.filter_string
    }

    fn reload_data(&mut self) -> VlcResult<()> {
        self.reload_count = self.reload_count.saturating_add(1);
        Ok(())
    }

    fn connect(&mut self) {
        self.connected = true;
    }

    fn disconnect(&mut self) {
        self.connected = false;
    }
}

/// Interface contract matching `VLCLibraryHistoryViewController` and its
/// `VLCLibraryAbstractMediaLibrarySegmentViewController` superclass.
pub trait VlcLibraryHistoryViewControllerProtocol {
    fn is_connected(&self) -> bool;
    fn placeholder_image_view_size_constraints(&self) -> VlcPlaceholderSizeConstraints;
    fn connect(&mut self) -> VlcResult<()>;
    fn disconnect(&mut self);
    fn present_history_view(
        &mut self,
        view_mode: VlcLibraryHistoryViewMode,
    ) -> VlcResult<VlcHistoryPresentedView>;
}

/// Pure-Rust view controller state machine corresponding to `VLCLibraryHistoryViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHistoryViewController<D: VlcHistoryViewDataSource = VlcLibraryHistoryDataSourceState> {
    library_window_id: u64,
    active_segment: VlcLibrarySegmentKind,
    connected: bool,
    data_source: D,
    placeholder_constraints: VlcPlaceholderSizeConstraints,
    selected_table_row: Option<usize>,
    selected_collection_index_paths: Vec<VlcHistoryIndexPath>,
    last_scrolled_table_row: Option<usize>,
    last_scrolled_collection_index_path: Option<VlcHistoryIndexPath>,
    presented_view: VlcHistoryPresentedView,
}

impl<D: VlcHistoryViewDataSource> VlcLibraryHistoryViewController<D> {
    /// Initializes a new controller associated with `library_window_id`
    /// (`initWithLibraryWindow:`).
    pub fn with_library_window(library_window_id: u64, data_source: D) -> Self {
        Self {
            library_window_id,
            active_segment: VlcLibrarySegmentKind::History,
            connected: false,
            data_source,
            placeholder_constraints: VlcPlaceholderSizeConstraints::default(),
            selected_table_row: None,
            selected_collection_index_paths: Vec::new(),
            last_scrolled_table_row: None,
            last_scrolled_collection_index_path: None,
            presented_view: VlcHistoryPresentedView::Hidden,
        }
    }

    pub fn library_window_id(&self) -> u64 {
        self.library_window_id
    }

    pub fn active_segment(&self) -> VlcLibrarySegmentKind {
        self.active_segment
    }

    pub fn set_active_segment(&mut self, segment: VlcLibrarySegmentKind) {
        self.active_segment = segment;
    }

    pub fn data_source(&self) -> &D {
        &self.data_source
    }

    pub fn data_source_mut(&mut self) -> &mut D {
        &mut self.data_source
    }

    pub fn selected_table_row(&self) -> Option<usize> {
        self.selected_table_row
    }

    pub fn set_selected_table_row(&mut self, row: Option<usize>) {
        self.selected_table_row = row;
    }

    pub fn selected_collection_index_paths(&self) -> &[VlcHistoryIndexPath] {
        &self.selected_collection_index_paths
    }

    pub fn set_selected_collection_index_paths(&mut self, paths: Vec<VlcHistoryIndexPath>) {
        self.selected_collection_index_paths = paths;
    }

    pub fn last_scrolled_table_row(&self) -> Option<usize> {
        self.last_scrolled_table_row
    }

    pub fn last_scrolled_collection_index_path(&self) -> Option<VlcHistoryIndexPath> {
        self.last_scrolled_collection_index_path
    }

    pub fn presented_view(&self) -> &VlcHistoryPresentedView {
        &self.presented_view
    }

    /// Recomputes the currently presented subview based on connection status,
    /// active library segment, section count, and active search filter.
    pub fn update_presented_view(&mut self) -> &VlcHistoryPresentedView {
        if !self.connected || self.active_segment != VlcLibrarySegmentKind::History {
            self.presented_view = VlcHistoryPresentedView::Hidden;
            return &self.presented_view;
        }

        if self.data_source.section_count() > 0 {
            self.presented_view = if self.data_source.is_table_view_active() {
                VlcHistoryPresentedView::TableView
            } else {
                VlcHistoryPresentedView::CollectionView
            };
        } else if !self.data_source.filter_string().is_empty() {
            self.presented_view = VlcHistoryPresentedView::NoResults;
        } else {
            self.presented_view = VlcHistoryPresentedView::Placeholder {
                message: VLC_HISTORY_EMPTY_PLACEHOLDER_MESSAGE.to_string(),
                constraints: self.placeholder_constraints,
            };
        }

        &self.presented_view
    }

    /// Handles calendar day, time zone, locale, or app-activation notifications
    /// (`calendarChanged:`). Returns `Ok(true)` if a reload was performed.
    pub fn handle_calendar_changed(&mut self) -> VlcResult<bool> {
        if self.connected && self.active_segment == VlcLibrarySegmentKind::History {
            self.data_source.reload_data()?;
            self.update_presented_view();
            Ok(true)
        } else {
            Ok(false)
        }
    }
}

impl Default for VlcLibraryHistoryViewController<VlcLibraryHistoryDataSourceState> {
    fn default() -> Self {
        Self::with_library_window(0, VlcLibraryHistoryDataSourceState::new())
    }
}

impl<D: VlcHistoryViewDataSource> VlcLibraryHistoryViewControllerProtocol
    for VlcLibraryHistoryViewController<D>
{
    fn is_connected(&self) -> bool {
        self.connected
    }

    fn placeholder_image_view_size_constraints(&self) -> VlcPlaceholderSizeConstraints {
        self.placeholder_constraints
    }

    fn connect(&mut self) -> VlcResult<()> {
        self.connected = true;
        self.data_source.connect();
        self.update_presented_view();
        Ok(())
    }

    fn disconnect(&mut self) {
        self.connected = false;
        self.data_source.disconnect();
        self.presented_view = VlcHistoryPresentedView::Hidden;
    }

    fn present_history_view(
        &mut self,
        view_mode: VlcLibraryHistoryViewMode,
    ) -> VlcResult<VlcHistoryPresentedView> {
        let table_view_active = view_mode == VlcLibraryHistoryViewMode::List;
        let mode_changed = self.data_source.is_table_view_active() != table_view_active;
        self.data_source.set_table_view_active(table_view_active);
        self.data_source.reload_data()?;
        let presented = self.update_presented_view().clone();

        if mode_changed {
            if table_view_active {
                if let Some(row) = self.selected_table_row {
                    self.last_scrolled_table_row = Some(row);
                }
            } else if let Some(&first_selection) = self.selected_collection_index_paths.iter().min() {
                self.last_scrolled_collection_index_path = Some(first_selection);
            }
        }

        Ok(presented)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_constraints_and_connection_lifecycle() {
        let mut controller = VlcLibraryHistoryViewController::default();
        assert!(!controller.is_connected());
        assert_eq!(
            controller.placeholder_image_view_size_constraints(),
            VlcPlaceholderSizeConstraints {
                width: 182.0,
                height: 114.0,
            }
        );
        assert_eq!(controller.presented_view(), &VlcHistoryPresentedView::Hidden);

        controller.connect().expect("connect should succeed");
        assert!(controller.is_connected());
        assert!(controller.data_source().connected);
        assert_eq!(
            controller.presented_view(),
            &VlcHistoryPresentedView::Placeholder {
                message: VLC_HISTORY_EMPTY_PLACEHOLDER_MESSAGE.to_string(),
                constraints: VlcPlaceholderSizeConstraints::default(),
            }
        );

        controller.disconnect();
        assert!(!controller.is_connected());
        assert!(!controller.data_source().connected);
        assert_eq!(controller.presented_view(), &VlcHistoryPresentedView::Hidden);
    }

    #[test]
    fn present_history_view_handles_empty_and_filtered_states() {
        let mut controller = VlcLibraryHistoryViewController::with_library_window(
            42,
            VlcLibraryHistoryDataSourceState::new(),
        );
        controller.connect().expect("connect should succeed");

        let empty_view = controller
            .present_history_view(VlcLibraryHistoryViewMode::Grid)
            .expect("present_history_view should succeed");
        assert_eq!(
            empty_view,
            VlcHistoryPresentedView::Placeholder {
                message: VLC_HISTORY_EMPTY_PLACEHOLDER_MESSAGE.to_string(),
                constraints: VlcPlaceholderSizeConstraints::default(),
            }
        );
        assert_eq!(controller.data_source().reload_count, 1);

        controller.data_source_mut().filter_string = "symphony".to_string();
        let filtered_view = controller
            .present_history_view(VlcLibraryHistoryViewMode::Grid)
            .expect("present_history_view should succeed");
        assert_eq!(filtered_view, VlcHistoryPresentedView::NoResults);
        assert_eq!(controller.data_source().reload_count, 2);
    }

    #[test]
    fn present_history_view_switches_modes_and_scrolls_to_selection() {
        let mut ds = VlcLibraryHistoryDataSourceState::new();
        ds.section_count = 2;
        let mut controller = VlcLibraryHistoryViewController::with_library_window(7, ds);
        controller.connect().expect("connect should succeed");
        controller.set_selected_table_row(Some(3));
        controller.set_selected_collection_index_paths(vec![
            VlcHistoryIndexPath::new(1, 2),
            VlcHistoryIndexPath::new(0, 4),
        ]);

        let list_view = controller
            .present_history_view(VlcLibraryHistoryViewMode::List)
            .expect("switching to list mode should succeed");
        assert_eq!(list_view, VlcHistoryPresentedView::TableView);
        assert!(controller.data_source().is_table_view_active());
        assert_eq!(controller.last_scrolled_table_row(), Some(3));
        assert_eq!(controller.last_scrolled_collection_index_path(), None);

        let grid_view = controller
            .present_history_view(VlcLibraryHistoryViewMode::Grid)
            .expect("switching to grid mode should succeed");
        assert_eq!(grid_view, VlcHistoryPresentedView::CollectionView);
        assert!(!controller.data_source().is_table_view_active());
        assert_eq!(
            controller.last_scrolled_collection_index_path(),
            Some(VlcHistoryIndexPath::new(0, 4))
        );
    }

    #[test]
    fn inactive_segment_or_disconnected_skips_presentation_and_calendar_reload() {
        let mut ds = VlcLibraryHistoryDataSourceState::new();
        ds.section_count = 1;
        let mut controller = VlcLibraryHistoryViewController::with_library_window(1, ds);

        assert!(!controller
            .handle_calendar_changed()
            .expect("calendar check when disconnected should succeed"));
        assert_eq!(controller.data_source().reload_count, 0);

        controller.connect().expect("connect should succeed");
        controller.set_active_segment(VlcLibrarySegmentKind::Other(99));
        let hidden = controller
            .present_history_view(VlcLibraryHistoryViewMode::List)
            .expect("present on non-history segment should succeed");
        assert_eq!(hidden, VlcHistoryPresentedView::Hidden);
        assert!(!controller
            .handle_calendar_changed()
            .expect("calendar check on non-history segment should succeed"));
        assert_eq!(controller.data_source().reload_count, 1);

        controller.set_active_segment(VlcLibrarySegmentKind::History);
        assert!(controller
            .handle_calendar_changed()
            .expect("calendar check on active history segment should succeed"));
        assert_eq!(controller.data_source().reload_count, 2);
        assert_eq!(
            controller.presented_view(),
            &VlcHistoryPresentedView::TableView
        );
    }
}
