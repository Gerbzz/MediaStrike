//! Pure-Rust port of `modules/gui/macosx/library/search-library/VLCLibrarySearchViewController.m`
//! (and its public interface `VLCLibrarySearchViewController.h`) from `videolan/vlc`.
//!
//! Copyright (C) 2025 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Upstream provenance: GPL-2.0-or-later / LGPL-2.1-or-later.
//! This file is a self-contained, safe pure-Rust port modeling the library search view
//! controller state machine, layout configuration, presentation lifecycle, status-label
//! logic, and debounced search dispatch.

#[allow(unused_imports)]
use crate::prelude::*;

/// Notification name emitted when `VLCLibrarySearchDataSource` finishes reloading.
pub const VLC_LIBRARY_SEARCH_DATA_SOURCE_DID_RELOAD_NOTIFICATION: &str =
    "VLCLibrarySearchDataSourceDidReloadNotification";

/// Table column identifier used in `setupTableView`.
pub const VLC_SEARCH_LIBRARY_TABLE_VIEW_COLUMN_IDENTIFIER: &str =
    "VLCSearchLibraryTableViewColumnIdentifier";

/// Collection view item and supplementary identifiers registered in `setupCollectionView`.
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCollectionViewItemIdentifier";
pub const VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER: &str =
    "VLCLibrarySupplementaryElementViewIdentifier";
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind";
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier";
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewKind";
pub const VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewKind";
pub const VLC_LIBRARY_TABLE_CELL_VIEW_IDENTIFIER: &str = "VLCLibraryTableCellViewIdentifier";

/// UI status and accessibility strings used by `VLCLibrarySearchViewController`.
pub const SEARCH_STATUS_PROMPT: &str = "Search your library";
pub const SEARCH_STATUS_NO_RESULTS: &str = "No results";
pub const SEARCH_FIELD_PLACEHOLDER: &str = "Search";
pub const SEARCH_FIELD_ACCESSIBILITY_LABEL: &str = "Search the library";

/// Search debounce delay (`0.15` seconds = `150 ms`) from `searchForString:`.
pub const SEARCH_DEBOUNCE_INTERVAL_SECS: f64 = 0.15;
pub const SEARCH_DEBOUNCE_INTERVAL_TICKS: VlcTick = vlc_tick_from_ms(150);

/// Layout metrics mirrored from `VLCUIUnits`.
pub const UI_LARGE_SPACING: f64 = 16.0;
pub const UI_MEDIUM_SPACING: f64 = 8.0;
pub const UI_SMALL_SPACING: f64 = 4.0;
pub const UI_COLLECTION_ITEM_SPACING: f64 = UI_LARGE_SPACING;
pub const UI_MEDIUM_TABLE_VIEW_ROW_HEIGHT: f64 = 50.0;
pub const UI_DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_WIDTH: f64 = 214.0;
pub const UI_MEDIA_ITEM_COLLECTION_VIEW_ITEM_FOOTER_TEXT_HEIGHT: f64 =
    UI_SMALL_SPACING + 16.0 + UI_SMALL_SPACING + 16.0 + UI_SMALL_SPACING;

/// View mode segments mirrored from `VLCLibraryViewModeSegment`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcLibraryViewModeSegment {
    #[default]
    SmallestSentinel = -1,
    Grid = 0,
    List = 1,
    LargestSentinel = 2,
}

/// Collection view item aspect ratios mirrored from `VLCLibraryCollectionViewItemAspectRatio`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryCollectionViewItemAspectRatio {
    #[default]
    DefaultItem = 0,
    VideoItem = 1,
}

/// Two-dimensional size (`NSSize` / `CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcSize {
    pub width: f64,
    pub height: f64,
}

impl VlcSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    pub const fn zero() -> Self {
        Self {
            width: 0.0,
            height: 0.0,
        }
    }
}

/// Edge insets (`NSEdgeInsets`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcEdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl VlcEdgeInsets {
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }

    pub const fn uniform(inset: f64) -> Self {
        Self {
            top: inset,
            left: inset,
            bottom: inset,
            right: inset,
        }
    }
}

/// Host container target for `presentInContainer:`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum PresentationContainerKind {
    LibraryTargetView,
    SearchResultsView,
    Custom(String),
}

/// Descriptor for a registered supplementary view in the collection view.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SupplementaryRegistration {
    pub kind: String,
    pub identifier: String,
    pub nib_name: Option<String>,
}

/// Collection view and flow layout state initialized in `setupCollectionView`.
#[derive(Debug, Clone, PartialEq)]
pub struct CollectionViewConfig {
    pub header_reference_size: VlcSize,
    pub minimum_line_spacing: f64,
    pub minimum_interitem_spacing: f64,
    pub section_inset: VlcEdgeInsets,
    pub selectable: bool,
    pub allows_empty_selection: bool,
    pub allows_multiple_selection: bool,
    pub items_aspect_ratio: VlcLibraryCollectionViewItemAspectRatio,
    pub static_item_size: VlcSize,
    pub registered_item_identifiers: Vec<String>,
    pub registered_supplementary_views: Vec<SupplementaryRegistration>,
    pub content_insets: VlcEdgeInsets,
}

impl Default for CollectionViewConfig {
    fn default() -> Self {
        Self {
            header_reference_size: VlcSize::new(0.0, 40.0),
            minimum_line_spacing: UI_COLLECTION_ITEM_SPACING,
            minimum_interitem_spacing: UI_COLLECTION_ITEM_SPACING,
            section_inset: VlcEdgeInsets::uniform(UI_LARGE_SPACING),
            selectable: true,
            allows_empty_selection: true,
            allows_multiple_selection: true,
            items_aspect_ratio: VlcLibraryCollectionViewItemAspectRatio::DefaultItem,
            static_item_size: VlcSize::new(
                UI_DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_WIDTH,
                UI_DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_WIDTH
                    + UI_MEDIA_ITEM_COLLECTION_VIEW_ITEM_FOOTER_TEXT_HEIGHT,
            ),
            registered_item_identifiers: vec![VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER.to_string()],
            registered_supplementary_views: vec![
                SupplementaryRegistration {
                    kind: "NSCollectionElementKindSectionHeader".to_string(),
                    identifier: VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER.to_string(),
                    nib_name: None,
                },
                SupplementaryRegistration {
                    kind: VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
                        .to_string(),
                    identifier:
                        VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER
                            .to_string(),
                    nib_name: Some(
                        "VLCLibraryCollectionViewMediaItemSupplementaryDetailView".to_string(),
                    ),
                },
                SupplementaryRegistration {
                    kind:
                        VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND
                            .to_string(),
                    identifier:
                        VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND
                            .to_string(),
                    nib_name: Some(
                        "VLCLibraryCollectionViewMediaItemListSupplementaryDetailView".to_string(),
                    ),
                },
                SupplementaryRegistration {
                    kind: VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND
                        .to_string(),
                    identifier:
                        VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND
                            .to_string(),
                    nib_name: Some(
                        "VLCLibraryCollectionViewAudioGroupSupplementaryDetailView".to_string(),
                    ),
                },
            ],
            content_insets: VlcEdgeInsets::uniform(0.0),
        }
    }
}

/// Table view configuration initialized in `setupTableView`.
#[derive(Debug, Clone, PartialEq)]
pub struct TableViewConfig {
    pub has_header_view: bool,
    pub row_height: f64,
    pub allows_multiple_selection: bool,
    pub floats_group_rows: bool,
    pub column_identifiers: Vec<String>,
    pub registered_cell_identifiers: Vec<String>,
    pub content_insets: VlcEdgeInsets,
}

impl Default for TableViewConfig {
    fn default() -> Self {
        Self {
            has_header_view: false,
            row_height: UI_MEDIUM_TABLE_VIEW_ROW_HEIGHT,
            allows_multiple_selection: true,
            floats_group_rows: false,
            column_identifiers: vec![VLC_SEARCH_LIBRARY_TABLE_VIEW_COLUMN_IDENTIFIER.to_string()],
            registered_cell_identifiers: vec![VLC_LIBRARY_TABLE_CELL_VIEW_IDENTIFIER.to_string()],
            content_insets: VlcEdgeInsets::uniform(0.0),
        }
    }
}

/// Status label state initialized in `setupStatusLabel` and updated in `updatePresentationForQuery:`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct StatusLabelState {
    pub string_value: String,
    pub alignment_center: bool,
    pub hidden: bool,
}

impl Default for StatusLabelState {
    fn default() -> Self {
        Self {
            string_value: SEARCH_STATUS_PROMPT.to_string(),
            alignment_center: true,
            hidden: true,
        }
    }
}

/// Search field state initialized in `setupSearchPage`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SearchFieldState {
    pub string_value: String,
    pub placeholder_string: String,
    pub accessibility_label: String,
    pub sends_search_string_immediately: bool,
    pub is_first_responder: bool,
}

impl Default for SearchFieldState {
    fn default() -> Self {
        Self {
            string_value: String::new(),
            placeholder_string: SEARCH_FIELD_PLACEHOLDER.to_string(),
            accessibility_label: SEARCH_FIELD_ACCESSIBILITY_LABEL.to_string(),
            sends_search_string_immediately: true,
            is_first_responder: false,
        }
    }
}

/// Provider entry backing `VLCLibrarySearchDataSource`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibrarySearchProviderSpec {
    pub display_title: String,
    pub results: Vec<String>,
}

impl VlcLibrarySearchProviderSpec {
    pub fn new(display_title: impl Into<String>) -> Self {
        Self {
            display_title: display_title.into(),
            results: Vec::new(),
        }
    }

    pub fn default_providers() -> Vec<Self> {
        vec![
            Self::new("Videos"),
            Self::new("Shows"),
            Self::new("Albums"),
            Self::new("Artists"),
            Self::new("Genres"),
            Self::new("Songs"),
        ]
    }

    pub fn search_for_string(&mut self, query: &str) {
        if query.is_empty() {
            self.results.clear();
        }
    }

    pub fn clear_search(&mut self) {
        self.results.clear();
    }
}

/// Pure-Rust representation of `VLCLibrarySearchDataSource` used by the controller.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibrarySearchDataSource {
    pub providers: Vec<VlcLibrarySearchProviderSpec>,
    pub view_mode: VlcLibraryViewModeSegment,
    pub searching: bool,
    pub active_query: Option<String>,
    pub search_dispatch_history: Vec<String>,
    pub clear_count: usize,
}

impl VlcLibrarySearchDataSource {
    pub fn new(providers: Vec<VlcLibrarySearchProviderSpec>) -> Self {
        Self {
            providers,
            view_mode: VlcLibraryViewModeSegment::SmallestSentinel,
            searching: false,
            active_query: None,
            search_dispatch_history: Vec::new(),
            clear_count: 0,
        }
    }

    pub fn number_of_sections(&self) -> usize {
        self.providers.len()
    }

    pub fn number_of_items_in_section(&self, section: usize) -> usize {
        self.providers
            .get(section)
            .map(|provider| provider.results.len())
            .unwrap_or(0)
    }

    pub fn set_section_results(&mut self, section: usize, results: Vec<String>) -> VlcResult<()> {
        let provider = self
            .providers
            .get_mut(section)
            .ok_or_else(|| VlcError::InvalidArg(format!("section {section} out of range")))?;
        provider.results = results;
        Ok(())
    }

    pub fn search_for_string(&mut self, query: &str) {
        self.searching = !query.is_empty();
        self.active_query = if query.is_empty() {
            None
        } else {
            Some(query.to_string())
        };
        if !query.is_empty() {
            self.search_dispatch_history.push(query.to_string());
        }
        for provider in &mut self.providers {
            provider.search_for_string(query);
        }
    }

    pub fn clear_search(&mut self) {
        self.searching = false;
        self.active_query = None;
        self.clear_count += 1;
        for provider in &mut self.providers {
            provider.clear_search();
        }
    }
}

/// Host window state observed and mutated by `VLCLibrarySearchViewController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibraryWindowContext {
    pub preferred_search_view_mode: VlcLibraryViewModeSegment,
    pub embedded_video_playback_active: bool,
    pub search_page_installed: bool,
    pub page_shows_title: bool,
    pub overlay_presented: bool,
    pub dismissed_overlay_count: usize,
    pub dismissed_containers_count: usize,
}

impl Default for LibraryWindowContext {
    fn default() -> Self {
        Self {
            preferred_search_view_mode: VlcLibraryViewModeSegment::Grid,
            embedded_video_playback_active: false,
            search_page_installed: false,
            page_shows_title: false,
            overlay_presented: false,
            dismissed_overlay_count: 0,
            dismissed_containers_count: 0,
        }
    }
}

impl LibraryWindowContext {
    pub fn display_library_page(&mut self, shows_page_title: bool) {
        self.search_page_installed = true;
        self.page_shows_title = shows_page_title;
    }

    pub fn present_library_overlay(&mut self) {
        self.overlay_presented = true;
    }

    pub fn dismiss_library_overlay(&mut self) {
        self.overlay_presented = false;
        self.dismissed_overlay_count += 1;
    }

    pub fn dismiss_library_containers(&mut self) {
        self.dismissed_containers_count += 1;
    }
}

/// Debounce timer state mirroring `NSTimer` (`0.15s` non-repeating) in `searchForString:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SearchDebounceTimer {
    pub active: bool,
    pub interval_ticks: VlcTick,
    pub generation: u64,
    pub invalidated_count: u64,
}

impl SearchDebounceTimer {
    pub fn schedule(&mut self) {
        if self.active {
            self.invalidated_count += 1;
        }
        self.active = true;
        self.interval_ticks = SEARCH_DEBOUNCE_INTERVAL_TICKS;
        self.generation += 1;
    }

    pub fn invalidate(&mut self) {
        if self.active {
            self.invalidated_count += 1;
        }
        self.active = false;
    }
}

/// Pure-Rust port of `VLCLibrarySearchViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibrarySearchViewController {
    pub library_window: LibraryWindowContext,
    pub data_source: VlcLibrarySearchDataSource,
    pub status_label: StatusLabelState,
    pub collection_view: CollectionViewConfig,
    pub table_view: TableViewConfig,
    pub search_page_created: bool,
    pub search_field: SearchFieldState,
    pub presentation_container: Option<PresentationContainerKind>,
    pub current_query: Option<String>,
    pub background_view_superview: Option<PresentationContainerKind>,
    pub active_scroll_view: Option<VlcLibraryViewModeSegment>,
    pub search_debounce_timer: SearchDebounceTimer,
}

impl VlcLibrarySearchViewController {
    /// Mirrors `-[VLCLibrarySearchViewController initWithLibraryWindow:]`.
    pub fn new(library_window: LibraryWindowContext) -> Self {
        Self::with_providers(
            library_window,
            VlcLibrarySearchProviderSpec::default_providers(),
        )
    }

    /// Mirrors `-[VLCLibrarySearchViewController initWithLibraryWindow:providers:]`.
    pub fn with_providers(
        library_window: LibraryWindowContext,
        providers: Vec<VlcLibrarySearchProviderSpec>,
    ) -> Self {
        let mut controller = Self {
            library_window,
            data_source: VlcLibrarySearchDataSource::new(providers),
            status_label: StatusLabelState::default(),
            collection_view: CollectionViewConfig::default(),
            table_view: TableViewConfig::default(),
            search_page_created: false,
            search_field: SearchFieldState::default(),
            presentation_container: None,
            current_query: None,
            background_view_superview: None,
            active_scroll_view: None,
            search_debounce_timer: SearchDebounceTimer::default(),
        };
        controller.data_source.view_mode = VlcLibraryViewModeSegment::SmallestSentinel;
        controller.setup_background_view();
        controller.setup_status_label();
        controller.setup_collection_view();
        controller.setup_table_view();
        controller
    }

    /// Mirrors `-[VLCLibrarySearchViewController dataSourceDidReload:]`.
    pub fn data_source_did_reload(&mut self) {
        let query = self.current_query.clone().unwrap_or_default();
        self.update_presentation_for_query(&query);
    }

    fn setup_background_view(&mut self) {
        self.background_view_superview = None;
    }

    fn setup_status_label(&mut self) {
        self.status_label = StatusLabelState {
            string_value: SEARCH_STATUS_PROMPT.to_string(),
            alignment_center: true,
            hidden: true,
        };
    }

    fn setup_collection_view(&mut self) {
        self.collection_view = CollectionViewConfig::default();
    }

    fn setup_table_view(&mut self) {
        self.table_view = TableViewConfig::default();
    }

    fn setup_search_page(&mut self) {
        self.search_page_created = true;
        self.search_field = SearchFieldState::default();
        self.collection_view.content_insets.top = UI_MEDIUM_SPACING;
        self.table_view.content_insets.top = UI_MEDIUM_SPACING;
    }

    /// Mirrors `-[VLCLibrarySearchViewController presentSearchView]`.
    pub fn present_search_view(&mut self) -> VlcResult<()> {
        if !self.search_page_created {
            self.setup_search_page();
        }

        let install_page = !self.library_window.search_page_installed;
        if install_page {
            self.library_window.display_library_page(false);
        }

        self.present_in_container(PresentationContainerKind::SearchResultsView)?;

        if install_page && !self.library_window.embedded_video_playback_active {
            self.focus_search_field();
        }
        Ok(())
    }

    /// Mirrors `-[VLCLibrarySearchViewController focusSearchField]`.
    pub fn focus_search_field(&mut self) {
        self.search_field.is_first_responder = true;
    }

    /// Mirrors `-[VLCLibrarySearchViewController presentInContainer:]`.
    pub fn present_in_container(&mut self, container: PresentationContainerKind) -> VlcResult<()> {
        let view_mode = self.library_window.preferred_search_view_mode;
        let already_presented = self.background_view_superview.as_ref() == Some(&container);
        if already_presented && self.data_source.view_mode == view_mode {
            return Ok(());
        }

        if !already_presented {
            if self.background_view_superview.as_ref()
                == Some(&PresentationContainerKind::LibraryTargetView)
            {
                self.library_window.dismiss_library_overlay();
            }
            self.background_view_superview = None;

            if container == PresentationContainerKind::LibraryTargetView {
                self.library_window.present_library_overlay();
            }
            self.background_view_superview = Some(container.clone());
        }

        if self.data_source.view_mode != view_mode {
            match view_mode {
                VlcLibraryViewModeSegment::Grid => {
                    self.active_scroll_view = Some(VlcLibraryViewModeSegment::Grid);
                }
                VlcLibraryViewModeSegment::List => {
                    self.active_scroll_view = Some(VlcLibraryViewModeSegment::List);
                }
                VlcLibraryViewModeSegment::SmallestSentinel
                | VlcLibraryViewModeSegment::LargestSentinel => {
                    return Err(VlcError::InvalidArg(
                        "preferred search view mode must be Grid or List".to_string(),
                    ));
                }
            }
            self.data_source.view_mode = view_mode;
        }

        self.presentation_container = Some(container);
        let query = self.current_query.clone().unwrap_or_default();
        self.update_presentation_for_query(&query);
        Ok(())
    }

    /// Mirrors `-[VLCLibrarySearchViewController dismissFromContainer]`.
    pub fn dismiss_from_container(&mut self) {
        let Some(container) = self.presentation_container.take() else {
            return;
        };

        if container == PresentationContainerKind::LibraryTargetView {
            self.library_window.dismiss_library_overlay();
        } else {
            self.library_window.dismiss_library_containers();
        }

        self.background_view_superview = None;
        self.clear_search();
    }

    /// Mirrors `-[VLCLibrarySearchViewController updatePresentationForQuery:]`.
    pub fn update_presentation_for_query(&mut self, query: &str) {
        if self.presentation_container.is_none() {
            return;
        }

        let has_search_text = !query.is_empty();
        let has_results = has_search_text && self.has_any_results();

        self.status_label.hidden = has_results;
        if !self.status_label.hidden {
            self.status_label.string_value = if has_search_text {
                SEARCH_STATUS_NO_RESULTS.to_string()
            } else {
                SEARCH_STATUS_PROMPT.to_string()
            };
        }
    }

    /// Mirrors `-[VLCLibrarySearchViewController hasAnyResults]`.
    pub fn has_any_results(&self) -> bool {
        let section_count = self.data_source.number_of_sections();
        (0..section_count).any(|section| self.data_source.number_of_items_in_section(section) > 0)
    }

    /// Mirrors `-[VLCLibrarySearchViewController searchFieldChanged:]`.
    pub fn search_field_changed(&mut self, value: &str) {
        self.search_field.string_value = value.to_string();
        self.search_for_string(value);
    }

    /// Mirrors `-[VLCLibrarySearchViewController searchForString:]`.
    pub fn search_for_string(&mut self, search_string: &str) {
        if search_string.is_empty() {
            self.clear_search();
            return;
        }
        if self.current_query.as_deref() == Some(search_string) {
            return;
        }

        self.library_window.dismiss_library_containers();

        self.current_query = Some(search_string.to_string());
        self.update_presentation_for_query(search_string);

        self.search_debounce_timer.schedule();
    }

    /// Mirrors `-[VLCLibrarySearchViewController performPendingSearch]`.
    pub fn perform_pending_search(&mut self) {
        self.search_debounce_timer.active = false;
        let Some(query) = self.current_query.as_deref() else {
            return;
        };
        if query.is_empty() {
            return;
        }
        self.data_source.search_for_string(query);
    }

    /// Mirrors `-[VLCLibrarySearchViewController clearSearch]`.
    pub fn clear_search(&mut self) {
        if self.presentation_container.is_some() {
            self.library_window.dismiss_library_containers();
        }

        self.search_debounce_timer.invalidate();
        self.current_query = None;
        self.data_source.clear_search();
        self.update_presentation_for_query("");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialization_sets_sentinel_view_mode_and_ui_defaults() {
        let controller = VlcLibrarySearchViewController::new(LibraryWindowContext::default());
        assert_eq!(
            controller.data_source.view_mode,
            VlcLibraryViewModeSegment::SmallestSentinel
        );
        assert!(controller.status_label.hidden);
        assert_eq!(controller.status_label.string_value, SEARCH_STATUS_PROMPT);
        assert_eq!(
            controller.table_view.row_height,
            UI_MEDIUM_TABLE_VIEW_ROW_HEIGHT
        );
        assert_eq!(
            controller.collection_view.static_item_size,
            VlcSize::new(214.0, 258.0)
        );
        assert_eq!(SEARCH_DEBOUNCE_INTERVAL_TICKS, 150_000);
    }

    #[test]
    fn present_search_view_installs_page_and_focuses_when_not_playing_video() {
        let mut controller = VlcLibrarySearchViewController::new(LibraryWindowContext::default());
        controller.present_search_view().expect("present succeeds");

        assert!(controller.search_page_created);
        assert!(controller.library_window.search_page_installed);
        assert!(!controller.library_window.page_shows_title);
        assert!(controller.search_field.is_first_responder);
        assert_eq!(
            controller.presentation_container,
            Some(PresentationContainerKind::SearchResultsView)
        );
        assert_eq!(
            controller.data_source.view_mode,
            VlcLibraryViewModeSegment::Grid
        );
        assert!(!controller.status_label.hidden);
        assert_eq!(controller.status_label.string_value, SEARCH_STATUS_PROMPT);
        assert_eq!(controller.collection_view.content_insets.top, 8.0);
        assert_eq!(controller.table_view.content_insets.top, 8.0);
    }

    #[test]
    fn search_debounce_deduplicates_queries_and_updates_status_on_reload() {
        let mut controller = VlcLibrarySearchViewController::new(LibraryWindowContext::default());
        controller.present_search_view().expect("present succeeds");

        controller.search_field_changed("bach");
        assert_eq!(controller.current_query.as_deref(), Some("bach"));
        assert!(controller.search_debounce_timer.active);
        assert_eq!(controller.search_debounce_timer.generation, 1);
        assert!(!controller.status_label.hidden);
        assert_eq!(
            controller.status_label.string_value,
            SEARCH_STATUS_NO_RESULTS
        );

        // Identical query does not reschedule or dismiss containers again.
        let dismissed_before = controller.library_window.dismissed_containers_count;
        controller.search_for_string("bach");
        assert_eq!(controller.search_debounce_timer.generation, 1);
        assert_eq!(
            controller.library_window.dismissed_containers_count,
            dismissed_before
        );

        // Firing pending search dispatches to data source; reload with results hides status label.
        controller.perform_pending_search();
        assert!(!controller.search_debounce_timer.active);
        assert_eq!(
            controller.data_source.search_dispatch_history,
            vec!["bach".to_string()]
        );

        controller
            .data_source
            .set_section_results(2, vec!["Brandenburg Concerto".to_string()])
            .expect("valid section");
        controller.data_source_did_reload();
        assert!(controller.status_label.hidden);
    }

    #[test]
    fn dismiss_and_container_switching_preserve_overlay_lifecycle() {
        let mut window = LibraryWindowContext::default();
        window.preferred_search_view_mode = VlcLibraryViewModeSegment::List;
        let mut controller = VlcLibrarySearchViewController::new(window);

        controller
            .present_in_container(PresentationContainerKind::LibraryTargetView)
            .expect("overlay present succeeds");
        assert!(controller.library_window.overlay_presented);
        assert_eq!(
            controller.active_scroll_view,
            Some(VlcLibraryViewModeSegment::List)
        );

        controller.search_for_string("jazz");
        controller.dismiss_from_container();

        assert!(!controller.library_window.overlay_presented);
        assert_eq!(controller.library_window.dismissed_overlay_count, 1);
        assert!(controller.presentation_container.is_none());
        assert!(controller.current_query.is_none());
        assert!(!controller.search_debounce_timer.active);
        assert_eq!(controller.data_source.clear_count, 1);
    }
}
