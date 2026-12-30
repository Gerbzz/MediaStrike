//! Pure-Rust port of `modules/gui/macosx/library/search-library/VLCLibrarySearchViewController.h`.
//!
//! Upstream file: `videolan/vlc` `modules/gui/macosx/library/search-library/VLCLibrarySearchViewController.h`
//! Copyright (C) 2025 VLC authors and VideoLAN
//! Author: Claudio Cambra <developer@claudiocambra.com>
//!
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (GPL-2.0-or-later).

use crate::prelude::*;

/// Debounce delay before dispatching a library search query (150 ms).
pub const VLC_SEARCH_DEBOUNCE_TICK: VlcTick = vlc_tick_from_ms(150);

/// Default column identifier for the sectioned library search table view.
pub const VLC_LIBRARY_SEARCH_TABLE_COLUMN_ID: &str = "VLCSearchLibraryTableViewColumnIdentifier";

/// Status label prompt shown when no search query has been entered.
pub const VLC_SEARCH_PROMPT_TEXT: &str = "Search your library";

/// Status label message shown when a search query yields zero results.
pub const VLC_SEARCH_NO_RESULTS_TEXT: &str = "No results";

/// Default row height in points for the search results table view.
pub const VLC_SEARCH_MEDIUM_TABLE_ROW_HEIGHT: u32 = 44;

/// View mode segment matching `VLCLibraryViewModeSegment`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VLCLibraryViewModeSegment {
    #[default]
    SmallestSentinel,
    Grid,
    List,
}

/// Pure-Rust representation of `VLCLibraryWindow` state observed by the
/// search segment controller.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCLibraryWindow {
    pub id: u64,
    pub embedded_video_playback_active: bool,
    pub library_target_view_id: String,
    pub displayed_page_count: usize,
    pub overlay_presented: bool,
}

impl Default for VLCLibraryWindow {
    fn default() -> Self {
        Self {
            id: 1,
            embedded_video_playback_active: false,
            library_target_view_id: "VLCLibraryTargetView".to_owned(),
            displayed_page_count: 0,
            overlay_presented: false,
        }
    }
}

/// Pure-Rust representation of `VLCLibrarySearchProvider`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCLibrarySearchProvider {
    pub identifier: String,
    pub title: String,
}

impl VLCLibrarySearchProvider {
    pub fn new(identifier: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            title: title.into(),
        }
    }

    /// Returns the default set of library search providers.
    pub fn default_providers() -> Vec<Self> {
        vec![
            Self::new("media", "Media"),
            Self::new("audio", "Audio"),
            Self::new("video", "Video"),
        ]
    }
}

/// Pure-Rust representation of `VLCLibrarySearchDataSource`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCLibrarySearchDataSource {
    pub providers: Vec<VLCLibrarySearchProvider>,
    pub view_mode: VLCLibraryViewModeSegment,
    pub active_query: Option<String>,
    pub section_item_counts: Vec<usize>,
}

impl VLCLibrarySearchDataSource {
    pub fn init_with_providers(providers: Vec<VLCLibrarySearchProvider>) -> Self {
        Self {
            providers,
            view_mode: VLCLibraryViewModeSegment::SmallestSentinel,
            active_query: None,
            section_item_counts: Vec::new(),
        }
    }

    pub fn search_for_string(&mut self, search_string: &str) {
        if search_string.is_empty() {
            self.clear_search();
        } else {
            self.active_query = Some(search_string.to_owned());
        }
    }

    pub fn clear_search(&mut self) {
        self.active_query = None;
        self.section_item_counts.clear();
    }

    pub fn number_of_sections(&self) -> usize {
        self.section_item_counts.len()
    }

    pub fn number_of_items_in_section(&self, section: usize) -> usize {
        self.section_item_counts.get(section).copied().unwrap_or(0)
    }

    pub fn set_section_item_counts(&mut self, counts: Vec<usize>) {
        self.section_item_counts = counts;
    }
}

/// Pure-Rust representation of AppKit's `NSTextField` status label.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NSTextField {
    pub string_value: String,
    pub hidden: bool,
    pub centered: bool,
}

impl NSTextField {
    pub fn label_with_string(text: impl Into<String>) -> Self {
        Self {
            string_value: text.into(),
            hidden: false,
            centered: false,
        }
    }
}

/// Pure-Rust representation of AppKit's `NSScrollView`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NSScrollView {
    pub in_superview: bool,
    pub top_inset: u32,
}

/// Pure-Rust representation of AppKit's `NSView` container reference.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NSView {
    pub identifier: String,
}

impl NSView {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
        }
    }
}

/// Pure-Rust representation of `VLCLibraryCollectionView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCLibraryCollectionView {
    pub selectable: bool,
    pub allows_empty_selection: bool,
    pub allows_multiple_selection: bool,
}

impl Default for VLCLibraryCollectionView {
    fn default() -> Self {
        Self {
            selectable: true,
            allows_empty_selection: true,
            allows_multiple_selection: true,
        }
    }
}

/// Pure-Rust representation of `VLCLibraryTableView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCLibraryTableView {
    pub has_header_view: bool,
    pub row_height: u32,
    pub allows_multiple_selection: bool,
    pub floats_group_rows: bool,
    pub column_identifiers: Vec<String>,
}

impl Default for VLCLibraryTableView {
    fn default() -> Self {
        Self {
            has_header_view: false,
            row_height: VLC_SEARCH_MEDIUM_TABLE_ROW_HEIGHT,
            allows_multiple_selection: true,
            floats_group_rows: false,
            column_identifiers: vec![VLC_LIBRARY_SEARCH_TABLE_COLUMN_ID.to_owned()],
        }
    }
}

/// Pure-Rust port of `VLCLibrarySearchViewController` declared in
/// `VLCLibrarySearchViewController.h`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCLibrarySearchViewController {
    library_window: VLCLibraryWindow,
    data_source: VLCLibrarySearchDataSource,
    status_label: NSTextField,
    collection_view_scroll_view: NSScrollView,
    collection_view: VLCLibraryCollectionView,
    table_view_scroll_view: NSScrollView,
    table_view: VLCLibraryTableView,
    preferred_view_mode: VLCLibraryViewModeSegment,
    presentation_container: Option<NSView>,
    background_in_library_target: bool,
    search_page_installed: bool,
    search_field_focused: bool,
    current_query: Option<String>,
    pending_search_deadline: VlcTick,
}

impl VLCLibrarySearchViewController {
    /// Port of `-[VLCLibrarySearchViewController initWithLibraryWindow:]`.
    pub fn init_with_library_window(library_window: VLCLibraryWindow) -> Self {
        Self::init_with_library_window_and_providers(
            library_window,
            VLCLibrarySearchProvider::default_providers(),
        )
    }

    /// Port of `-[VLCLibrarySearchViewController initWithLibraryWindow:providers:]`.
    pub fn init_with_library_window_and_providers(
        library_window: VLCLibraryWindow,
        providers: Vec<VLCLibrarySearchProvider>,
    ) -> Self {
        let data_source = VLCLibrarySearchDataSource::init_with_providers(providers);
        let mut status_label = NSTextField::label_with_string(VLC_SEARCH_PROMPT_TEXT);
        status_label.centered = true;
        status_label.hidden = true;

        Self {
            library_window,
            data_source,
            status_label,
            collection_view_scroll_view: NSScrollView::default(),
            collection_view: VLCLibraryCollectionView::default(),
            table_view_scroll_view: NSScrollView::default(),
            table_view: VLCLibraryTableView::default(),
            preferred_view_mode: VLCLibraryViewModeSegment::Grid,
            presentation_container: None,
            background_in_library_target: false,
            search_page_installed: false,
            search_field_focused: false,
            current_query: None,
            pending_search_deadline: VLC_TICK_INVALID,
        }
    }

    /// Read-only property `dataSource`.
    pub fn data_source(&self) -> &VLCLibrarySearchDataSource {
        &self.data_source
    }

    /// Mutable access to `dataSource` for updating search results or reloading.
    pub fn data_source_mut(&mut self) -> &mut VLCLibrarySearchDataSource {
        &mut self.data_source
    }

    /// Read-only property `statusLabel`.
    pub fn status_label(&self) -> &NSTextField {
        &self.status_label
    }

    /// Read-only property `collectionViewScrollView`.
    pub fn collection_view_scroll_view(&self) -> &NSScrollView {
        &self.collection_view_scroll_view
    }

    /// Read-only property `collectionView`.
    pub fn collection_view(&self) -> &VLCLibraryCollectionView {
        &self.collection_view
    }

    /// Read-only property `tableViewScrollView`.
    pub fn table_view_scroll_view(&self) -> &NSScrollView {
        &self.table_view_scroll_view
    }

    /// Read-only property `tableView`.
    pub fn table_view(&self) -> &VLCLibraryTableView {
        &self.table_view
    }

    /// Returns the currently associated `VLCLibraryWindow`.
    pub fn library_window(&self) -> &VLCLibraryWindow {
        &self.library_window
    }

    /// Returns the current presentation container, if any.
    pub fn presentation_container(&self) -> Option<&NSView> {
        self.presentation_container.as_ref()
    }

    /// Returns the current search query string, if any.
    pub fn current_query(&self) -> Option<&str> {
        self.current_query.as_deref()
    }

    /// Returns whether the search field currently has responder focus.
    pub fn is_search_field_focused(&self) -> bool {
        self.search_field_focused
    }

    /// Sets the preferred view mode segment (`Grid` or `List`) used when presenting.
    pub fn set_preferred_view_mode(&mut self, view_mode: VLCLibraryViewModeSegment) {
        self.preferred_view_mode = view_mode;
    }

    /// Port of `-[VLCLibrarySearchViewController presentSearchView]`.
    pub fn present_search_view(&mut self) {
        let install_page = !self.search_page_installed;
        if install_page {
            self.search_page_installed = true;
            self.library_window.displayed_page_count += 1;
        }
        let search_results_container = NSView::new("VLCSearchResultsView");
        let _ = self.present_in_container(search_results_container);
        if install_page && !self.library_window.embedded_video_playback_active {
            self.focus_search_field();
        }
    }

    /// Port of `-[VLCLibrarySearchViewController focusSearchField]`.
    pub fn focus_search_field(&mut self) {
        if self.search_page_installed {
            self.search_field_focused = true;
        }
    }

    /// Port of `-[VLCLibrarySearchViewController presentInContainer:]`.
    pub fn present_in_container(&mut self, container: NSView) -> VlcResult<()> {
        if container.identifier.is_empty() {
            return Err(VlcError::InvalidArg(
                "presentation container identifier must not be empty".to_owned(),
            ));
        }

        let view_mode = self.preferred_view_mode;
        let already_presented = self
            .presentation_container
            .as_ref()
            .is_some_and(|existing| existing == &container);
        if already_presented && self.data_source.view_mode == view_mode {
            return Ok(());
        }

        if !already_presented {
            if self.background_in_library_target {
                self.library_window.overlay_presented = false;
                self.background_in_library_target = false;
            }
            if container.identifier == self.library_window.library_target_view_id {
                self.library_window.overlay_presented = true;
                self.background_in_library_target = true;
            }
        }

        if self.data_source.view_mode != view_mode {
            match view_mode {
                VLCLibraryViewModeSegment::Grid => {
                    self.table_view_scroll_view.in_superview = false;
                    self.collection_view_scroll_view.in_superview = true;
                }
                VLCLibraryViewModeSegment::List => {
                    self.collection_view_scroll_view.in_superview = false;
                    self.table_view_scroll_view.in_superview = true;
                }
                VLCLibraryViewModeSegment::SmallestSentinel => {}
            }
            self.data_source.view_mode = view_mode;
        }

        self.presentation_container = Some(container);
        let query = self.current_query.clone().unwrap_or_default();
        self.update_presentation_for_query(&query);
        Ok(())
    }

    /// Port of `-[VLCLibrarySearchViewController dismissFromContainer]`.
    pub fn dismiss_from_container(&mut self) {
        let Some(container) = self.presentation_container.take() else {
            return;
        };
        if container.identifier == self.library_window.library_target_view_id {
            self.library_window.overlay_presented = false;
            self.background_in_library_target = false;
        }
        self.search_field_focused = false;
        self.clear_search();
    }

    /// Port of `-[VLCLibrarySearchViewController searchForString:]` with
    /// deterministic debounce scheduling using `VlcTick`.
    pub fn search_for_string(&mut self, search_string: &str, now_tick: VlcTick) {
        if search_string.is_empty() {
            self.clear_search();
            return;
        }
        if self.current_query.as_deref() == Some(search_string) {
            return;
        }
        self.current_query = Some(search_string.to_owned());
        self.update_presentation_for_query(search_string);
        let base_tick = if now_tick == VLC_TICK_INVALID {
            VLC_TICK_0
        } else {
            now_tick
        };
        self.pending_search_deadline = base_tick.saturating_add(VLC_SEARCH_DEBOUNCE_TICK);
    }

    /// Executes the debounced search against `dataSource` once `now_tick` reaches
    /// `pending_search_deadline`. Returns `true` if the search was dispatched.
    pub fn flush_pending_search(&mut self, now_tick: VlcTick) -> bool {
        if self.pending_search_deadline == VLC_TICK_INVALID
            || now_tick < self.pending_search_deadline
        {
            return false;
        }
        self.pending_search_deadline = VLC_TICK_INVALID;
        let Some(query) = self.current_query.clone() else {
            return false;
        };
        if query.is_empty() {
            return false;
        }
        self.data_source.search_for_string(&query);
        self.update_presentation_for_query(&query);
        true
    }

    /// Refreshes status label presentation after `dataSource` reloads.
    pub fn notify_data_source_reloaded(&mut self) {
        let query = self.current_query.clone().unwrap_or_default();
        self.update_presentation_for_query(&query);
    }

    /// Port of `-[VLCLibrarySearchViewController clearSearch]`.
    pub fn clear_search(&mut self) {
        self.pending_search_deadline = VLC_TICK_INVALID;
        self.current_query = None;
        self.data_source.clear_search();
        self.update_presentation_for_query("");
    }

    fn has_any_results(&self) -> bool {
        (0..self.data_source.number_of_sections())
            .any(|section| self.data_source.number_of_items_in_section(section) > 0)
    }

    fn update_presentation_for_query(&mut self, query: &str) {
        if self.presentation_container.is_none() {
            return;
        }
        let has_search_text = !query.is_empty();
        let has_results = has_search_text && self.has_any_results();
        self.status_label.hidden = has_results;
        if !self.status_label.hidden {
            self.status_label.string_value = if has_search_text {
                VLC_SEARCH_NO_RESULTS_TEXT.to_owned()
            } else {
                VLC_SEARCH_PROMPT_TEXT.to_owned()
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_sets_expected_defaults_and_views() {
        let controller =
            VLCLibrarySearchViewController::init_with_library_window(VLCLibraryWindow::default());

        assert_eq!(controller.data_source().providers.len(), 3);
        assert_eq!(
            controller.data_source().view_mode,
            VLCLibraryViewModeSegment::SmallestSentinel
        );
        assert_eq!(controller.status_label().string_value, VLC_SEARCH_PROMPT_TEXT);
        assert!(controller.status_label().hidden);
        assert!(controller.status_label().centered);
        assert!(controller.collection_view().allows_multiple_selection);
        assert_eq!(
            controller.table_view().column_identifiers,
            vec![VLC_LIBRARY_SEARCH_TABLE_COLUMN_ID]
        );
    }

    #[test]
    fn present_search_view_focuses_only_when_no_embedded_video() {
        let mut normal_controller =
            VLCLibrarySearchViewController::init_with_library_window(VLCLibraryWindow::default());
        normal_controller.present_search_view();
        assert_eq!(normal_controller.library_window().displayed_page_count, 1);
        assert!(normal_controller.is_search_field_focused());
        assert_eq!(
            normal_controller
                .presentation_container()
                .map(|c| c.identifier.as_str()),
            Some("VLCSearchResultsView")
        );

        let embedded_window = VLCLibraryWindow {
            embedded_video_playback_active: true,
            ..VLCLibraryWindow::default()
        };
        let mut embedded_controller =
            VLCLibrarySearchViewController::init_with_library_window(embedded_window);
        embedded_controller.present_search_view();
        assert!(!embedded_controller.is_search_field_focused());
    }

    #[test]
    fn present_in_container_switches_grid_and_list_modes_and_validates_container() {
        let mut controller =
            VLCLibrarySearchViewController::init_with_library_window(VLCLibraryWindow::default());

        assert!(matches!(
            controller.present_in_container(NSView::new("")),
            Err(VlcError::InvalidArg(_))
        ));

        let target = NSView::new(controller.library_window().library_target_view_id.clone());
        controller.present_in_container(target.clone()).unwrap();
        assert!(controller.library_window().overlay_presented);
        assert!(controller.collection_view_scroll_view().in_superview);
        assert!(!controller.table_view_scroll_view().in_superview);

        controller.set_preferred_view_mode(VLCLibraryViewModeSegment::List);
        controller.present_in_container(target).unwrap();
        assert!(!controller.collection_view_scroll_view().in_superview);
        assert!(controller.table_view_scroll_view().in_superview);
        assert_eq!(
            controller.data_source().view_mode,
            VLCLibraryViewModeSegment::List
        );
    }

    #[test]
    fn search_debounce_results_and_clear_lifecycle() {
        let mut controller =
            VLCLibrarySearchViewController::init_with_library_window(VLCLibraryWindow::default());
        controller.present_search_view();

        assert!(!controller.status_label().hidden);
        assert_eq!(controller.status_label().string_value, VLC_SEARCH_PROMPT_TEXT);

        let t0 = vlc_tick_from_ms(1_000);
        controller.search_for_string("mozart", t0);
        assert_eq!(controller.current_query(), Some("mozart"));
        assert!(!controller.status_label().hidden);
        assert_eq!(
            controller.status_label().string_value,
            VLC_SEARCH_NO_RESULTS_TEXT
        );

        assert!(!controller.flush_pending_search(t0 + vlc_tick_from_ms(100)));
        assert!(controller.flush_pending_search(t0 + VLC_SEARCH_DEBOUNCE_TICK));
        assert_eq!(
            controller.data_source().active_query.as_deref(),
            Some("mozart")
        );

        controller.data_source_mut().set_section_item_counts(vec![0, 4]);
        controller.notify_data_source_reloaded();
        assert!(controller.status_label().hidden);

        controller.clear_search();
        assert_eq!(controller.current_query(), None);
        assert_eq!(controller.data_source().active_query, None);
        assert!(!controller.status_label().hidden);
        assert_eq!(controller.status_label().string_value, VLC_SEARCH_PROMPT_TEXT);
    }

    #[test]
    fn dismiss_from_container_removes_overlay_and_clears_query() {
        let mut controller =
            VLCLibrarySearchViewController::init_with_library_window(VLCLibraryWindow::default());
        let target = NSView::new(controller.library_window().library_target_view_id.clone());
        controller.present_in_container(target).unwrap();
        controller.search_for_string("symphony", VLC_TICK_0);
        assert!(controller.library_window().overlay_presented);

        controller.dismiss_from_container();
        assert!(!controller.library_window().overlay_presented);
        assert!(controller.presentation_container().is_none());
        assert_eq!(controller.current_query(), None);
    }
}
