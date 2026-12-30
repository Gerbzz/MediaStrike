//! Pure-Rust port of `modules/gui/macosx/library/media-source/VLCLibraryMediaSourceViewController.h`.
//!
//! Upstream file: `modules/gui/macosx/library/media-source/VLCLibraryMediaSourceViewController.h`
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Author: Claudio Cambra <developer@claudiocambra.com>
//! License: GPL-2.0-or-later / LGPL-2.1-or-later (see upstream COPYING / COPYING.LIB).

use std::fmt;

use crate::prelude::*;

/// Notification emitted when the media source base data source node changes.
pub const VLC_MEDIA_SOURCE_BASE_DATA_SOURCE_NODE_CHANGED: &str =
    "VLCMediaSourceBaseDataSourceNodeChanged";

/// Notification emitted when a media source data source node changes.
pub const VLC_MEDIA_SOURCE_DATA_SOURCE_NODE_CHANGED: &str =
    "VLCMediaSourceDataSourceNodeChanged";

/// Notification emitted when media source loading starts.
pub const VLC_MEDIA_SOURCE_DATA_SOURCE_LOADING_STARTED: &str =
    "VLCMediaSourceDataSourceLoadingStarted";

/// Notification emitted when media source loading ends.
pub const VLC_MEDIA_SOURCE_DATA_SOURCE_LOADING_ENDED: &str =
    "VLCMediaSourceDataSourceLoadingEnded";

/// Default placeholder string shown when no files are displayed.
pub const DEFAULT_BROWSE_PLACEHOLDER_TEXT: &str = "No files";

/// Default top safe-area inset for the path control container constraint.
pub const DEFAULT_PATH_CONTROL_TOP_INSET: f64 = 12.0;

/// Default horizontal spacing around the path control container.
pub const DEFAULT_SMALL_SPACING: f64 = 5.0;

/// Default table view row height for media source listings.
pub const DEFAULT_MEDIUM_TABLE_ROW_HEIGHT: f64 = 24.0;

/// Edge insets mirroring AppKit `NSEdgeInsets`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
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
}

/// Logical identifier for an AppKit view, control, or window outlet.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VlcViewHandle {
    pub id: u64,
    pub kind: &'static str,
    pub identifier: String,
}

impl VlcViewHandle {
    pub fn new(id: u64, kind: &'static str, identifier: impl Into<String>) -> Self {
        Self {
            id,
            kind,
            identifier: identifier.into(),
        }
    }
}

/// Scroll view configuration mirroring `NSScrollView` inset properties.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcScrollViewState {
    pub view: VlcViewHandle,
    pub automatically_adjusts_content_insets: bool,
    pub content_insets: VlcEdgeInsets,
    pub scroller_insets: VlcEdgeInsets,
}

impl VlcScrollViewState {
    pub fn new(view: VlcViewHandle) -> Self {
        Self {
            view,
            automatically_adjusts_content_insets: true,
            content_insets: VlcEdgeInsets::default(),
            scroller_insets: VlcEdgeInsets::default(),
        }
    }
}

/// Collection view configuration mirroring `VLCLibraryCollectionView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcCollectionViewState {
    pub view: VlcViewHandle,
    pub allows_multiple_selection: bool,
    pub item_width: f64,
    pub item_height: f64,
}

impl VlcCollectionViewState {
    pub fn new(view: VlcViewHandle) -> Self {
        Self {
            view,
            allows_multiple_selection: false,
            item_width: 214.0,
            item_height: 180.0,
        }
    }
}

/// Table view configuration mirroring `NSTableView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcTableViewState {
    pub view: VlcViewHandle,
    pub row_height: f64,
}

impl VlcTableViewState {
    pub fn new(view: VlcViewHandle) -> Self {
        Self {
            view,
            row_height: DEFAULT_MEDIUM_TABLE_ROW_HEIGHT,
        }
    }
}

/// Layout constraint descriptor mirroring `NSLayoutConstraint`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLayoutConstraint {
    pub first_view: VlcViewHandle,
    pub second_view: VlcViewHandle,
    pub constant: f64,
    pub active: bool,
}

/// Text label configuration mirroring `NSTextField` placeholder state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlaceholderLabelState {
    pub view: VlcViewHandle,
    pub string_value: String,
    pub draws_background: bool,
    pub hidden: bool,
}

impl VlcPlaceholderLabelState {
    pub fn new(view: VlcViewHandle, text: impl Into<String>) -> Self {
        Self {
            view,
            string_value: text.into(),
            draws_background: false,
            hidden: false,
        }
    }
}

/// Library segment type selecting local browse vs remote streams.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VlcLibrarySegmentType {
    #[default]
    Browse,
    Streams,
}

/// Media source mode mirroring `VLCMediaSourceMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VlcMediaSourceMode {
    #[default]
    Lan,
    Internet,
}

/// Display layout mode controlled by `gridVsListSegmentedControl`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VlcMediaSourcePresentationMode {
    #[default]
    Grid,
    List,
}

/// Loading overlay state mirroring `VLCLoadingOverlayView`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VlcLoadingOverlayState {
    pub present: bool,
    pub animating: bool,
    pub alpha_value: f64,
}

/// State mirroring `VLCMediaSourceBaseDataSource`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaSourceBaseDataSource {
    pub media_source_mode: VlcMediaSourceMode,
    pub collection_view: VlcViewHandle,
    pub collection_view_scroll_view: VlcViewHandle,
    pub home_button: VlcViewHandle,
    pub path_control: VlcViewHandle,
    pub path_control_container_view: VlcViewHandle,
    pub table_view: VlcViewHandle,
    pub table_view_scroll_view: VlcViewHandle,
    pub has_displayed_items: bool,
    pub current_mrl: Option<String>,
    pub reload_count: u64,
    pub views_configured: bool,
}

impl VlcMediaSourceBaseDataSource {
    /// Initializes views on the base data source.
    pub fn setup_views(&mut self) {
        self.views_configured = true;
    }

    /// Triggers a data source reload for the active `media_source_mode`.
    pub fn reload_views(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }

    /// Browses to a folder specified by its Media Resource Locator (`mrl`).
    pub fn browse_folder_by_mrl(&mut self, mrl: &str) -> VlcResult<()> {
        let trimmed = mrl.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg(
                "MRL passed to browse_folder_by_mrl must not be empty".to_string(),
            ));
        }
        self.current_mrl = Some(trimmed.to_string());
        self.has_displayed_items = true;
        self.reload_views();
        Ok(())
    }
}

/// Navigation stack state mirroring `VLCLibraryMediaSourceViewNavigationStack`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryMediaSourceViewNavigationStack {
    pub library_window_id: u64,
    pub history: Vec<String>,
    pub current_index: Option<usize>,
}

impl VlcLibraryMediaSourceViewNavigationStack {
    pub fn new(library_window_id: u64) -> Self {
        Self {
            library_window_id,
            history: Vec::new(),
            current_index: None,
        }
    }

    /// Records a visited MRL in the navigation stack, truncating forward history.
    pub fn push_mrl(&mut self, mrl: impl Into<String>) {
        let mrl = mrl.into();
        if let Some(idx) = self.current_index {
            if self.history.get(idx).map(String::as_str) == Some(mrl.as_str()) {
                return;
            }
            self.history.truncate(idx + 1);
        }
        self.history.push(mrl);
        self.current_index = Some(self.history.len() - 1);
    }

    /// Returns the currently active MRL on the stack, if any.
    pub fn current_mrl(&self) -> Option<&str> {
        self.current_index
            .and_then(|idx| self.history.get(idx))
            .map(String::as_str)
    }

    /// Navigates backward if prior entries exist.
    pub fn navigate_back(&mut self) -> Option<&str> {
        let idx = self.current_index?;
        if idx == 0 {
            return None;
        }
        self.current_index = Some(idx - 1);
        self.current_mrl()
    }

    /// Navigates forward if forward entries exist.
    pub fn navigate_forward(&mut self) -> Option<&str> {
        let idx = self.current_index?;
        if idx + 1 >= self.history.len() {
            return None;
        }
        self.current_index = Some(idx + 1);
        self.current_mrl()
    }
}

/// Abstract base segment controller properties from `VLCLibraryAbstractSegmentViewController.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryAbstractSegmentViewState {
    pub library_window_id: u64,
    pub library_target_view: VlcViewHandle,
    pub empty_library_view: VlcViewHandle,
    pub placeholder_image_view: VlcViewHandle,
    pub placeholder_label: VlcViewHandle,
}

impl VlcLibraryAbstractSegmentViewState {
    /// Mirrors `-[VLCLibraryAbstractSegmentViewController toolbarSectionTitleForView:]`.
    pub fn toolbar_section_title_for_view(&self, view: Option<&VlcViewHandle>) -> Option<String> {
        view.map(|v| v.identifier.clone())
    }
}

/// Outlet bundle provided by `VLCLibraryWindow` during controller initialization.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryWindowContext {
    pub library_window_id: u64,
    pub library_target_view: VlcViewHandle,
    pub empty_library_view: VlcViewHandle,
    pub placeholder_image_view: VlcViewHandle,
    pub placeholder_label: VlcViewHandle,
    pub media_source_view: VlcViewHandle,
    pub media_source_table_view: VlcViewHandle,
    pub collection_view: VlcViewHandle,
    pub collection_view_scroll_view: VlcViewHandle,
    pub table_view: VlcViewHandle,
    pub table_view_scroll_view: VlcViewHandle,
    pub home_button: VlcViewHandle,
    pub path_control: VlcViewHandle,
    pub path_control_visual_effect_view: VlcViewHandle,
    pub grid_vs_list_segmented_control: VlcViewHandle,
    pub path_control_glass_effect_view: Option<VlcViewHandle>,
}

impl VlcLibraryWindowContext {
    /// Builds a deterministic test/default window context with distinct outlet IDs.
    pub fn with_default_outlets(library_window_id: u64) -> Self {
        Self {
            library_window_id,
            library_target_view: VlcViewHandle::new(1, "NSView", "libraryTargetView"),
            empty_library_view: VlcViewHandle::new(2, "NSView", "emptyLibraryView"),
            placeholder_image_view: VlcViewHandle::new(3, "NSImageView", "placeholderImageView"),
            placeholder_label: VlcViewHandle::new(4, "NSTextField", "placeholderLabel"),
            media_source_view: VlcViewHandle::new(5, "NSView", "mediaSourceView"),
            media_source_table_view: VlcViewHandle::new(6, "NSTableView", "mediaSourceTableView"),
            collection_view: VlcViewHandle::new(
                7,
                "VLCLibraryCollectionView",
                "mediaSourceCollectionView",
            ),
            collection_view_scroll_view: VlcViewHandle::new(
                8,
                "NSScrollView",
                "mediaSourceCollectionViewScrollView",
            ),
            table_view: VlcViewHandle::new(9, "NSTableView", "mediaSourceTableView"),
            table_view_scroll_view: VlcViewHandle::new(
                10,
                "NSScrollView",
                "mediaSourceTableViewScrollView",
            ),
            home_button: VlcViewHandle::new(11, "NSButton", "mediaSourceHomeButton"),
            path_control: VlcViewHandle::new(
                12,
                "VLCInputNodePathControl",
                "mediaSourcePathControl",
            ),
            path_control_visual_effect_view: VlcViewHandle::new(
                13,
                "NSVisualEffectView",
                "mediaSourcePathControlVisualEffectView",
            ),
            grid_vs_list_segmented_control: VlcViewHandle::new(
                14,
                "NSSegmentedControl",
                "gridVsListSegmentedControl",
            ),
            path_control_glass_effect_view: None,
        }
    }
}

/// Pure-Rust representation of `VLCLibraryMediaSourceViewController`
/// (`VLCLibraryAbstractSegmentViewController` subclass).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryMediaSourceViewController {
    base: VlcLibraryAbstractSegmentViewState,
    media_source_view: VlcViewHandle,
    media_source_table_view: VlcTableViewState,
    collection_view: VlcCollectionViewState,
    collection_view_scroll_view: VlcScrollViewState,
    table_view: VlcTableViewState,
    table_view_scroll_view: VlcScrollViewState,
    home_button: VlcViewHandle,
    path_control: VlcViewHandle,
    path_control_visual_effect_view: VlcViewHandle,
    path_control_glass_effect_view: Option<VlcViewHandle>,
    grid_vs_list_segmented_control: VlcViewHandle,
    browse_placeholder_label: VlcPlaceholderLabelState,
    path_control_view_top_constraint_to_superview: VlcLayoutConstraint,
    base_data_source: VlcMediaSourceBaseDataSource,
    navigation_stack: VlcLibraryMediaSourceViewNavigationStack,
    loading_overlay: VlcLoadingOverlayState,
    active_segment: Option<VlcLibrarySegmentType>,
    presentation_mode: VlcMediaSourcePresentationMode,
    displayed_page_count: u64,
}

impl VlcLibraryMediaSourceViewController {
    /// Mirrors `-[VLCLibraryMediaSourceViewController initWithLibraryWindow:]`.
    pub fn init_with_library_window(window: VlcLibraryWindowContext) -> VlcResult<Self> {
        if window.library_window_id == 0 {
            return Err(VlcError::InvalidArg(
                "libraryWindow identifier must be non-zero".to_string(),
            ));
        }

        let base = VlcLibraryAbstractSegmentViewState {
            library_window_id: window.library_window_id,
            library_target_view: window.library_target_view,
            empty_library_view: window.empty_library_view,
            placeholder_image_view: window.placeholder_image_view,
            placeholder_label: window.placeholder_label,
        };

        let container_view = window
            .path_control_glass_effect_view
            .clone()
            .unwrap_or_else(|| window.path_control_visual_effect_view.clone());

        let path_control_constraint = VlcLayoutConstraint {
            first_view: container_view.clone(),
            second_view: window.media_source_view.clone(),
            constant: DEFAULT_PATH_CONTROL_TOP_INSET,
            active: true,
        };

        let mut base_data_source = VlcMediaSourceBaseDataSource {
            media_source_mode: VlcMediaSourceMode::Lan,
            collection_view: window.collection_view.clone(),
            collection_view_scroll_view: window.collection_view_scroll_view.clone(),
            home_button: window.home_button.clone(),
            path_control: window.path_control.clone(),
            path_control_container_view: container_view,
            table_view: window.table_view.clone(),
            table_view_scroll_view: window.table_view_scroll_view.clone(),
            has_displayed_items: false,
            current_mrl: None,
            reload_count: 0,
            views_configured: false,
        };
        base_data_source.setup_views();

        let navigation_stack =
            VlcLibraryMediaSourceViewNavigationStack::new(window.library_window_id);

        let mut collection_view = VlcCollectionViewState::new(window.collection_view);
        collection_view.allows_multiple_selection = true;

        let default_insets = VlcEdgeInsets::new(16.0, 16.0, 16.0, 16.0);
        let scroller_insets = VlcEdgeInsets::new(0.0, 0.0, 0.0, 0.0);

        let mut collection_view_scroll_view =
            VlcScrollViewState::new(window.collection_view_scroll_view);
        collection_view_scroll_view.automatically_adjusts_content_insets = false;
        collection_view_scroll_view.content_insets = default_insets;
        collection_view_scroll_view.scroller_insets = scroller_insets;

        let mut table_view_scroll_view = VlcScrollViewState::new(window.table_view_scroll_view);
        table_view_scroll_view.automatically_adjusts_content_insets = false;
        table_view_scroll_view.content_insets =
            VlcEdgeInsets::new(0.0, 0.0, default_insets.bottom, 0.0);
        table_view_scroll_view.scroller_insets =
            VlcEdgeInsets::new(0.0, 0.0, -default_insets.bottom, 0.0);

        let browse_placeholder_label = VlcPlaceholderLabelState::new(
            VlcViewHandle::new(
                window.library_window_id.saturating_mul(1000).saturating_add(1),
                "NSTextField",
                "browsePlaceholderLabel",
            ),
            DEFAULT_BROWSE_PLACEHOLDER_TEXT,
        );

        let mut controller = Self {
            base,
            media_source_view: window.media_source_view,
            media_source_table_view: VlcTableViewState::new(window.media_source_table_view),
            collection_view,
            collection_view_scroll_view,
            table_view: VlcTableViewState::new(window.table_view),
            table_view_scroll_view,
            home_button: window.home_button,
            path_control: window.path_control,
            path_control_visual_effect_view: window.path_control_visual_effect_view,
            path_control_glass_effect_view: window.path_control_glass_effect_view,
            grid_vs_list_segmented_control: window.grid_vs_list_segmented_control,
            browse_placeholder_label,
            path_control_view_top_constraint_to_superview: path_control_constraint,
            base_data_source,
            navigation_stack,
            loading_overlay: VlcLoadingOverlayState::default(),
            active_segment: None,
            presentation_mode: VlcMediaSourcePresentationMode::Grid,
            displayed_page_count: 0,
        };
        controller.update_placeholder_label();
        Ok(controller)
    }

    /// Mirrors `-[VLCLibraryMediaSourceViewController presentBrowseView]`.
    pub fn present_browse_view(&mut self) {
        self.present_media_source_view(VlcLibrarySegmentType::Browse);
    }

    /// Mirrors `-[VLCLibraryMediaSourceViewController presentStreamsView]`.
    pub fn present_streams_view(&mut self) {
        self.present_media_source_view(VlcLibrarySegmentType::Streams);
    }

    /// Mirrors `-[VLCLibraryMediaSourceViewController browseFolderByMrl:]`.
    pub fn browse_folder_by_mrl(&mut self, mrl: &str) -> VlcResult<()> {
        self.base_data_source.browse_folder_by_mrl(mrl)?;
        self.navigation_stack.push_mrl(mrl.trim());
        self.update_placeholder_label();
        Ok(())
    }

    /// Transitions the controller into either Browse (`LAN`) or Streams (`Internet`) mode.
    fn present_media_source_view(&mut self, view_segment: VlcLibrarySegmentType) {
        self.displayed_page_count = self.displayed_page_count.saturating_add(1);
        self.active_segment = Some(view_segment);

        let is_streams = view_segment != VlcLibrarySegmentType::Browse;
        if !is_streams {
            self.media_source_loading_ended();
        }

        self.base_data_source.media_source_mode = if is_streams {
            VlcMediaSourceMode::Internet
        } else {
            VlcMediaSourceMode::Lan
        };
        self.base_data_source.reload_views();
        self.update_placeholder_label();
    }

    /// Marks loading overlay active and hides the browse placeholder label.
    pub fn media_source_loading_started(&mut self) {
        self.loading_overlay = VlcLoadingOverlayState {
            present: true,
            animating: true,
            alpha_value: 1.0,
        };
        self.update_placeholder_label();
    }

    /// Clears the loading overlay and updates the browse placeholder label visibility.
    pub fn media_source_loading_ended(&mut self) {
        if !self.loading_overlay.present {
            return;
        }
        self.loading_overlay = VlcLoadingOverlayState {
            present: false,
            animating: false,
            alpha_value: 0.0,
        };
        self.update_placeholder_label();
    }

    /// Recomputes `browsePlaceholderLabel.hidden = hasDisplayedItems || overlayPresent`.
    pub fn update_placeholder_label(&mut self) {
        self.browse_placeholder_label.hidden =
            self.base_data_source.has_displayed_items || self.loading_overlay.present;
    }

    /// Updates whether displayed items exist and refreshes placeholder visibility.
    pub fn set_has_displayed_items(&mut self, has_items: bool) {
        self.base_data_source.has_displayed_items = has_items;
        self.update_placeholder_label();
    }

    /// Switches between grid and list presentation modes.
    pub fn set_presentation_mode(&mut self, mode: VlcMediaSourcePresentationMode) {
        self.presentation_mode = mode;
    }

    // --- Inherited VLCLibraryAbstractSegmentViewController read-only accessors ---

    pub fn base_state(&self) -> &VlcLibraryAbstractSegmentViewState {
        &self.base
    }

    pub fn library_window_id(&self) -> u64 {
        self.base.library_window_id
    }

    // --- Declared @property read-only accessors from VLCLibraryMediaSourceViewController.h ---

    pub fn media_source_view(&self) -> &VlcViewHandle {
        &self.media_source_view
    }

    pub fn media_source_table_view(&self) -> &VlcTableViewState {
        &self.media_source_table_view
    }

    pub fn collection_view(&self) -> &VlcCollectionViewState {
        &self.collection_view
    }

    pub fn collection_view_scroll_view(&self) -> &VlcScrollViewState {
        &self.collection_view_scroll_view
    }

    pub fn table_view(&self) -> &VlcTableViewState {
        &self.table_view
    }

    pub fn table_view_scroll_view(&self) -> &VlcScrollViewState {
        &self.table_view_scroll_view
    }

    pub fn home_button(&self) -> &VlcViewHandle {
        &self.home_button
    }

    pub fn path_control(&self) -> &VlcViewHandle {
        &self.path_control
    }

    pub fn path_control_visual_effect_view(&self) -> &VlcViewHandle {
        &self.path_control_visual_effect_view
    }

    pub fn grid_vs_list_segmented_control(&self) -> &VlcViewHandle {
        &self.grid_vs_list_segmented_control
    }

    pub fn browse_placeholder_label(&self) -> &VlcPlaceholderLabelState {
        &self.browse_placeholder_label
    }

    pub fn path_control_view_top_constraint_to_superview(&self) -> &VlcLayoutConstraint {
        &self.path_control_view_top_constraint_to_superview
    }

    pub fn base_data_source(&self) -> &VlcMediaSourceBaseDataSource {
        &self.base_data_source
    }

    pub fn navigation_stack(&self) -> &VlcLibraryMediaSourceViewNavigationStack {
        &self.navigation_stack
    }

    pub fn path_control_container_view(&self) -> &VlcViewHandle {
        self.path_control_glass_effect_view
            .as_ref()
            .unwrap_or(&self.path_control_visual_effect_view)
    }

    pub fn loading_overlay(&self) -> &VlcLoadingOverlayState {
        &self.loading_overlay
    }

    pub fn active_segment(&self) -> Option<VlcLibrarySegmentType> {
        self.active_segment
    }

    pub fn presentation_mode(&self) -> VlcMediaSourcePresentationMode {
        self.presentation_mode
    }

    pub fn displayed_page_count(&self) -> u64 {
        self.displayed_page_count
    }
}

impl fmt::Display for VlcLibraryMediaSourceViewController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCLibraryMediaSourceViewController(window={}, segment={:?}, mode={:?})",
            self.base.library_window_id,
            self.active_segment,
            self.base_data_source.media_source_mode
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_validates_window_and_configures_views() {
        assert!(matches!(
            VlcLibraryMediaSourceViewController::init_with_library_window(
                VlcLibraryWindowContext::with_default_outlets(0)
            ),
            Err(VlcError::InvalidArg(_))
        ));

        let ctx = VlcLibraryWindowContext::with_default_outlets(42);
        let controller = VlcLibraryMediaSourceViewController::init_with_library_window(ctx)
            .expect("valid window id should initialize controller");

        assert_eq!(controller.library_window_id(), 42);
        assert!(controller.collection_view().allows_multiple_selection);
        assert!(controller.base_data_source().views_configured);
        assert_eq!(
            controller.browse_placeholder_label().string_value,
            DEFAULT_BROWSE_PLACEHOLDER_TEXT
        );
        assert!(!controller.browse_placeholder_label().hidden);
        assert!(controller.path_control_view_top_constraint_to_superview().active);
    }

    #[test]
    fn present_browse_and_streams_switch_modes_and_overlay() {
        let ctx = VlcLibraryWindowContext::with_default_outlets(7);
        let mut controller =
            VlcLibraryMediaSourceViewController::init_with_library_window(ctx).unwrap();

        controller.media_source_loading_started();
        assert!(controller.loading_overlay().present);
        assert!(controller.browse_placeholder_label().hidden);

        controller.present_streams_view();
        assert_eq!(controller.active_segment(), Some(VlcLibrarySegmentType::Streams));
        assert_eq!(
            controller.base_data_source().media_source_mode,
            VlcMediaSourceMode::Internet
        );
        assert!(controller.loading_overlay().present);
        assert_eq!(controller.base_data_source().reload_count, 1);

        controller.present_browse_view();
        assert_eq!(controller.active_segment(), Some(VlcLibrarySegmentType::Browse));
        assert_eq!(
            controller.base_data_source().media_source_mode,
            VlcMediaSourceMode::Lan
        );
        assert!(!controller.loading_overlay().present);
        assert!(!controller.browse_placeholder_label().hidden);
        assert_eq!(controller.base_data_source().reload_count, 2);
        assert_eq!(controller.displayed_page_count(), 2);
    }

    #[test]
    fn browse_folder_by_mrl_updates_stack_and_rejects_empty() {
        let ctx = VlcLibraryWindowContext::with_default_outlets(9);
        let mut controller =
            VlcLibraryMediaSourceViewController::init_with_library_window(ctx).unwrap();

        assert!(matches!(
            controller.browse_folder_by_mrl("   "),
            Err(VlcError::InvalidArg(_))
        ));

        controller
            .browse_folder_by_mrl("smb://nas.local/media")
            .unwrap();
        assert_eq!(
            controller.base_data_source().current_mrl.as_deref(),
            Some("smb://nas.local/media")
        );
        assert_eq!(
            controller.navigation_stack().current_mrl(),
            Some("smb://nas.local/media")
        );
        assert!(controller.browse_placeholder_label().hidden);

        controller
            .browse_folder_by_mrl("smb://nas.local/media/movies")
            .unwrap();
        assert_eq!(
            controller.navigation_stack().history,
            vec![
                "smb://nas.local/media".to_string(),
                "smb://nas.local/media/movies".to_string(),
            ]
        );
    }

    #[test]
    fn path_control_container_prefers_glass_effect_when_present() {
        let mut ctx = VlcLibraryWindowContext::with_default_outlets(11);
        let controller_legacy =
            VlcLibraryMediaSourceViewController::init_with_library_window(ctx.clone()).unwrap();
        assert_eq!(
            controller_legacy.path_control_container_view().identifier,
            "mediaSourcePathControlVisualEffectView"
        );

        ctx.path_control_glass_effect_view = Some(VlcViewHandle::new(
            99,
            "NSGlassEffectView",
            "pathControlGlassEffectView",
        ));
        let controller_modern =
            VlcLibraryMediaSourceViewController::init_with_library_window(ctx).unwrap();
        assert_eq!(
            controller_modern.path_control_container_view().identifier,
            "pathControlGlassEffectView"
        );
    }
}
