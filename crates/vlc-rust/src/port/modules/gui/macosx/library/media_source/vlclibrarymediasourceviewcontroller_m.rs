//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/media-source/VLCLibraryMediaSourceViewController.m`
//! (with declarations from `VLCLibraryMediaSourceViewController.h`).
//!
//! Upstream copyright and license provenance:
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (GPL-2.0-or-later).

use crate::prelude::*;

/// Notification emitted when the base data source node changes.
pub const VLC_MEDIA_SOURCE_BASE_DATA_SOURCE_NODE_CHANGED: &str =
    "VLCMediaSourceBaseDataSourceNodeChanged";

/// Notification emitted when a child media source data source node changes.
pub const VLC_MEDIA_SOURCE_DATA_SOURCE_NODE_CHANGED: &str =
    "VLCMediaSourceDataSourceNodeChanged";

/// Notification emitted when media source loading begins.
pub const VLC_MEDIA_SOURCE_DATA_SOURCE_LOADING_STARTED: &str =
    "VLCMediaSourceDataSourceLoadingStarted";

/// Notification emitted when media source loading ends.
pub const VLC_MEDIA_SOURCE_DATA_SOURCE_LOADING_ENDED: &str =
    "VLCMediaSourceDataSourceLoadingEnded";

/// Localized placeholder text displayed when no media source items are present.
pub const BROWSE_PLACEHOLDER_TEXT: &str = "No files";

/// Spacing and sizing constants mirrored from `VLCUIUnits`.
pub const SMALL_SPACING: f64 = 4.0;
pub const MEDIUM_SPACING: f64 = 8.0;
pub const LARGE_SPACING: f64 = 16.0;
pub const MEDIUM_TABLE_VIEW_ROW_HEIGHT: f64 = 50.0;
pub const DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_WIDTH: f64 = 214.0;
pub const VIDEO_ITEM_COLLECTION_VIEW_IMAGE_VIEW_ASPECT_RATIO_MULTIPLIER: f64 = 10.0 / 16.0;
pub const MEDIA_ITEM_COLLECTION_VIEW_ITEM_FOOTER_TEXT_HEIGHT: f64 =
    SMALL_SPACING + 16.0 + SMALL_SPACING + 16.0 + SMALL_SPACING;

/// Returns `VLCUIUnits.defaultVideoItemCollectionViewItemSize`.
pub const fn default_video_item_collection_view_item_size() -> Size {
    let width = DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_WIDTH;
    let image_height = width * VIDEO_ITEM_COLLECTION_VIEW_IMAGE_VIEW_ASPECT_RATIO_MULTIPLIER;
    Size {
        width,
        height: image_height + MEDIA_ITEM_COLLECTION_VIEW_ITEM_FOOTER_TEXT_HEIGHT,
    }
}

/// Segment types mirrored from `VLCLibrarySegmentType` in `VLCLibrarySegment.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(isize)]
pub enum VlcLibrarySegmentType {
    LowSentinel = -1,
    Home = 0,
    Favorites = 1,
    Header = 2,
    Video = 3,
    ShowsVideoSub = 4,
    MoviesVideoSub = 5,
    Music = 6,
    ArtistsMusicSub = 7,
    AlbumsMusicSub = 8,
    SongsMusicSub = 9,
    GenresMusicSub = 10,
    Playlists = 11,
    PlaylistsMusicOnlySub = 12,
    PlaylistsVideoOnlySub = 13,
    Browse = 16,
    BrowseBookmarkedLocationSub = 17,
    Streams = 18,
    History = 19,
    Search = 20,
    HighSentinel = 21,
}

/// Media source browsing mode mirrored from `VLCMediaSourceMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaSourceMode {
    #[default]
    Lan,
    Internet,
}

/// 2D size (`NSSize` / `CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

/// Edge insets (`NSEdgeInsets`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct EdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl EdgeInsets {
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }
}

/// Text alignment mirrored from `NSTextAlignment`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TextAlignment {
    #[default]
    Natural,
    Left,
    Center,
    Right,
    Justified,
}

/// Auto Layout constraint relation (`NSLayoutRelation`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LayoutRelation {
    Equal,
    GreaterThanOrEqual,
    LessThanOrEqual,
}

/// Auto Layout anchor attribute.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LayoutAttribute {
    Leading,
    Trailing,
    Top,
    Bottom,
    CenterX,
    CenterY,
}

/// Logical identifier for views participating in Auto Layout constraints.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ViewRole {
    MediaSourceView,
    BrowsePlaceholderLabel,
    LoadingOverlayView,
    PathControlVisualEffectView,
    PathControlGlassEffectView,
    PathControlContainer,
    HomeButton,
    PathControl,
}

/// Declarative Auto Layout constraint (`NSLayoutConstraint`).
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutConstraint {
    pub first_view: ViewRole,
    pub first_attribute: LayoutAttribute,
    pub relation: LayoutRelation,
    pub second_view: ViewRole,
    pub second_attribute: LayoutAttribute,
    pub constant: f64,
    pub active: bool,
}

impl LayoutConstraint {
    pub const fn new(
        first_view: ViewRole,
        first_attribute: LayoutAttribute,
        relation: LayoutRelation,
        second_view: ViewRole,
        second_attribute: LayoutAttribute,
        constant: f64,
        active: bool,
    ) -> Self {
        Self {
            first_view,
            first_attribute,
            relation,
            second_view,
            second_attribute,
            constant,
            active,
        }
    }
}

/// Container backing the path control (`NSGlassEffectView` on macOS 26+, else `NSVisualEffectView`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PathControlContainerKind {
    VisualEffectView,
    GlassEffectView,
}

/// Loading overlay state mirrored from `VLCLoadingOverlayView`.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadingOverlayState {
    pub translates_autoresizing_mask_into_constraints: bool,
    pub wants_layer: bool,
    pub alpha_value: f64,
    pub indicator_animating: bool,
    pub filled_superview_constraints: bool,
}

impl Default for LoadingOverlayState {
    fn default() -> Self {
        Self {
            translates_autoresizing_mask_into_constraints: false,
            wants_layer: true,
            alpha_value: 0.0,
            indicator_animating: false,
            filled_superview_constraints: false,
        }
    }
}

/// Placeholder label state mirrored from `NSTextField` (`browsePlaceholderLabel`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceholderLabelState {
    pub text: String,
    pub font_name: &'static str,
    pub text_color_name: &'static str,
    pub alignment: TextAlignment,
    pub draws_background: bool,
    pub hidden: bool,
    pub in_superview: bool,
}

impl Default for PlaceholderLabelState {
    fn default() -> Self {
        Self {
            text: BROWSE_PLACEHOLDER_TEXT.to_string(),
            font_name: "VLClibrarySectionHeaderFont",
            text_color_name: "secondaryLabelColor",
            alignment: TextAlignment::Center,
            draws_background: false,
            hidden: false,
            in_superview: false,
        }
    }
}

/// Collection view configuration mirrored from `VLCLibraryCollectionView` + flow layout.
#[derive(Debug, Clone, PartialEq)]
pub struct CollectionViewState {
    pub allows_multiple_selection: bool,
    pub uses_standard_flow_layout: bool,
    pub item_size: Size,
}

impl Default for CollectionViewState {
    fn default() -> Self {
        Self {
            allows_multiple_selection: false,
            uses_standard_flow_layout: false,
            item_size: Size::default(),
        }
    }
}

/// Scroll view inset state mirrored from `NSScrollView`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScrollViewState {
    pub automatically_adjusts_content_insets: bool,
    pub content_insets: EdgeInsets,
    pub scroller_insets: EdgeInsets,
}

impl Default for ScrollViewState {
    fn default() -> Self {
        Self {
            automatically_adjusts_content_insets: true,
            content_insets: EdgeInsets::default(),
            scroller_insets: EdgeInsets::default(),
        }
    }
}

/// Table view configuration mirrored from `NSTableView`.
#[derive(Debug, Clone, PartialEq)]
pub struct TableViewState {
    pub row_height: f64,
}

impl Default for TableViewState {
    fn default() -> Self {
        Self { row_height: 0.0 }
    }
}

/// Glass effect view state when running on macOS 26.0+.
#[derive(Debug, Clone, PartialEq)]
pub struct GlassEffectViewState {
    pub frame_inherited_from_visual_effect: bool,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub in_superview: bool,
    pub content_view_children: Vec<ViewRole>,
}

/// Media source base data source state mirrored from `VLCMediaSourceBaseDataSource`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MediaSourceBaseDataSourceState {
    pub collection_view_bound: bool,
    pub collection_view_scroll_view_bound: bool,
    pub home_button_bound: bool,
    pub path_control_bound: bool,
    pub path_control_container_view: Option<PathControlContainerKind>,
    pub table_view_bound: bool,
    pub table_view_scroll_view_bound: bool,
    pub setup_views_called: bool,
    pub navigation_stack_attached: bool,
    pub media_source_mode: VlcMediaSourceMode,
    pub has_displayed_items: bool,
    pub reload_count: usize,
    pub browsed_mrls: Vec<String>,
}

impl MediaSourceBaseDataSourceState {
    pub fn setup_views(&mut self) {
        self.setup_views_called = true;
    }

    pub fn reload_views(&mut self) {
        self.reload_count += 1;
    }

    pub fn browse_folder_by_mrl(&mut self, mrl: &str) -> VlcResult<()> {
        if mrl.is_empty() {
            return Err(VlcError::InvalidArg("MRL must not be empty".to_string()));
        }
        self.browsed_mrls.push(mrl.to_string());
        Ok(())
    }
}

/// Navigation stack state mirrored from `VLCLibraryMediaSourceViewNavigationStack`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NavigationStackState {
    pub library_window_id: Option<u64>,
    pub base_data_source_attached: bool,
}

/// Library page descriptor passed to `VLCLibraryWindow.displayLibraryPage:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryPage {
    pub view: ViewRole,
    pub shows_page_title: bool,
}

/// Window context supplying view references and platform layout metrics.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryWindowContext {
    pub window_id: u64,
    pub macos_26_glass_available: bool,
    pub content_safe_top_inset: f64,
    pub default_scroll_view_content_insets: EdgeInsets,
    pub default_scroll_view_scroller_insets: EdgeInsets,
    pub displayed_pages: Vec<LibraryPage>,
}

impl Default for LibraryWindowContext {
    fn default() -> Self {
        Self {
            window_id: 1,
            macos_26_glass_available: false,
            content_safe_top_inset: 52.0,
            default_scroll_view_content_insets: EdgeInsets::new(
                MEDIUM_SPACING + 52.0,
                MEDIUM_SPACING,
                LARGE_SPACING * 2.0 + 48.0,
                MEDIUM_SPACING,
            ),
            default_scroll_view_scroller_insets: EdgeInsets::new(
                MEDIUM_SPACING + 52.0,
                0.0,
                0.0,
                0.0,
            ),
            displayed_pages: Vec::new(),
        }
    }
}

/// Notification observer target method selector.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ObserverSelector {
    UpdatePlaceholderLabel,
    MediaSourceLoadingStarted,
    MediaSourceLoadingEnded,
}

/// Registered notification center observer entry.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NotificationObserver {
    pub name: &'static str,
    pub selector: ObserverSelector,
}

/// Pure-Rust representation of `VLCLibraryMediaSourceViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryMediaSourceViewController {
    pub library_window: LibraryWindowContext,
    pub media_source_view_subviews: Vec<ViewRole>,
    pub media_source_view_constraints: Vec<LayoutConstraint>,
    pub media_source_table_view: TableViewState,
    pub collection_view: CollectionViewState,
    pub collection_view_scroll_view: ScrollViewState,
    pub table_view: TableViewState,
    pub table_view_scroll_view: ScrollViewState,
    pub browse_placeholder_label: PlaceholderLabelState,
    pub path_control_translates_autoresizing: bool,
    pub home_button_translates_autoresizing: bool,
    pub path_control_glass_effect_view: Option<GlassEffectViewState>,
    pub path_control_view_top_constraint_to_superview: Option<LayoutConstraint>,
    pub activated_constraints: Vec<LayoutConstraint>,
    pub base_data_source: MediaSourceBaseDataSourceState,
    pub navigation_stack: NavigationStackState,
    pub observers: Vec<NotificationObserver>,
    pub loading_overlay_view: Option<LoadingOverlayState>,
}

impl VlcLibraryMediaSourceViewController {
    /// Port of `-[VLCLibraryMediaSourceViewController initWithLibraryWindow:]`.
    pub fn init_with_library_window(library_window: LibraryWindowContext) -> VlcResult<Self> {
        if library_window.window_id == 0 {
            return Err(VlcError::InvalidArg(
                "libraryWindow must have a non-zero window_id".to_string(),
            ));
        }

        let mut controller = Self {
            library_window,
            media_source_view_subviews: vec![ViewRole::PathControlVisualEffectView],
            media_source_view_constraints: Vec::new(),
            media_source_table_view: TableViewState::default(),
            collection_view: CollectionViewState::default(),
            collection_view_scroll_view: ScrollViewState::default(),
            table_view: TableViewState::default(),
            table_view_scroll_view: ScrollViewState::default(),
            browse_placeholder_label: PlaceholderLabelState::default(),
            path_control_translates_autoresizing: true,
            home_button_translates_autoresizing: true,
            path_control_glass_effect_view: None,
            path_control_view_top_constraint_to_superview: None,
            activated_constraints: Vec::new(),
            base_data_source: MediaSourceBaseDataSourceState::default(),
            navigation_stack: NavigationStackState::default(),
            observers: Vec::new(),
            loading_overlay_view: None,
        };

        controller.setup_properties_from_library_window();
        controller.setup_path_control_view();
        controller.setup_base_data_source();
        controller.setup_collection_view();
        controller.setup_media_source_library_views();
        controller.setup_placeholder_label();

        controller.observers.extend([
            NotificationObserver {
                name: VLC_MEDIA_SOURCE_BASE_DATA_SOURCE_NODE_CHANGED,
                selector: ObserverSelector::UpdatePlaceholderLabel,
            },
            NotificationObserver {
                name: VLC_MEDIA_SOURCE_DATA_SOURCE_NODE_CHANGED,
                selector: ObserverSelector::UpdatePlaceholderLabel,
            },
            NotificationObserver {
                name: VLC_MEDIA_SOURCE_DATA_SOURCE_LOADING_STARTED,
                selector: ObserverSelector::MediaSourceLoadingStarted,
            },
            NotificationObserver {
                name: VLC_MEDIA_SOURCE_DATA_SOURCE_LOADING_ENDED,
                selector: ObserverSelector::MediaSourceLoadingEnded,
            },
        ]);

        Ok(controller)
    }

    /// Port of `-[VLCLibraryMediaSourceViewController dealloc]`.
    pub fn dealloc_controller(&mut self) {
        self.observers.clear();
        self.browse_placeholder_label.in_superview = false;
        self.remove_subview(ViewRole::BrowsePlaceholderLabel);

        if self.library_window.macos_26_glass_available {
            if let Some(glass) = self.path_control_glass_effect_view.as_mut() {
                glass.in_superview = false;
            }
            self.remove_subview(ViewRole::PathControlGlassEffectView);
        }
    }

    /// Port of `-[VLCLibraryMediaSourceViewController currentLoadingOverlayInMediaSourceView]`.
    ///
    /// The shared `mediaSourceView` is the source of truth for the active overlay.
    pub fn current_loading_overlay_in_media_source_view(&self) -> Option<&LoadingOverlayState> {
        if self
            .media_source_view_subviews
            .contains(&ViewRole::LoadingOverlayView)
        {
            self.loading_overlay_view.as_ref()
        } else {
            None
        }
    }

    /// Port of `-[VLCLibraryMediaSourceViewController setupPropertiesFromLibraryWindow:]`.
    pub fn setup_properties_from_library_window(&mut self) {
        // Binds mediaSourceView, table/collection views, scroll views, homeButton,
        // pathControl, pathControlVisualEffectView, and gridVsListSegmentedControl
        // from libraryWindow.
        if !self
            .media_source_view_subviews
            .contains(&ViewRole::PathControlVisualEffectView)
            && self.path_control_glass_effect_view.is_none()
        {
            self.media_source_view_subviews
                .push(ViewRole::PathControlVisualEffectView);
        }
    }

    /// Port of `-[VLCLibraryMediaSourceViewController setupBaseDataSource]`.
    pub fn setup_base_data_source(&mut self) {
        let container = self.path_control_container_view();
        self.base_data_source = MediaSourceBaseDataSourceState {
            collection_view_bound: true,
            collection_view_scroll_view_bound: true,
            home_button_bound: true,
            path_control_bound: true,
            path_control_container_view: Some(container),
            table_view_bound: true,
            table_view_scroll_view_bound: true,
            setup_views_called: false,
            navigation_stack_attached: false,
            media_source_mode: VlcMediaSourceMode::Lan,
            has_displayed_items: false,
            reload_count: 0,
            browsed_mrls: Vec::new(),
        };
        self.base_data_source.setup_views();

        self.navigation_stack = NavigationStackState {
            library_window_id: Some(self.library_window.window_id),
            base_data_source_attached: true,
        };
        self.base_data_source.navigation_stack_attached = true;
    }

    /// Port of `-[VLCLibraryMediaSourceViewController setupCollectionView]`.
    pub fn setup_collection_view(&mut self) {
        self.collection_view.allows_multiple_selection = true;
        self.collection_view.uses_standard_flow_layout = true;
        self.collection_view.item_size = default_video_item_collection_view_item_size();
    }

    /// Port of `-[VLCLibraryMediaSourceViewController setupMediaSourceLibraryViews]`.
    pub fn setup_media_source_library_views(&mut self) {
        self.media_source_table_view.row_height = MEDIUM_TABLE_VIEW_ROW_HEIGHT;
        self.table_view.row_height = MEDIUM_TABLE_VIEW_ROW_HEIGHT;

        let default_insets = self.library_window.default_scroll_view_content_insets;
        let scroller_insets = self.library_window.default_scroll_view_scroller_insets;

        self.collection_view_scroll_view
            .automatically_adjusts_content_insets = false;
        self.collection_view_scroll_view.content_insets = default_insets;
        self.collection_view_scroll_view.scroller_insets = scroller_insets;

        self.table_view_scroll_view
            .automatically_adjusts_content_insets = false;
        self.table_view_scroll_view.content_insets =
            EdgeInsets::new(0.0, 0.0, default_insets.bottom, 0.0);
        self.table_view_scroll_view.scroller_insets =
            EdgeInsets::new(0.0, 0.0, -default_insets.bottom, 0.0);
    }

    /// Port of `-[VLCLibraryMediaSourceViewController setupPlaceholderLabel]`.
    pub fn setup_placeholder_label(&mut self) {
        self.browse_placeholder_label = PlaceholderLabelState {
            text: BROWSE_PLACEHOLDER_TEXT.to_string(),
            font_name: "VLClibrarySectionHeaderFont",
            text_color_name: "secondaryLabelColor",
            alignment: TextAlignment::Center,
            draws_background: false,
            hidden: false,
            in_superview: true,
        };
        if !self
            .media_source_view_subviews
            .contains(&ViewRole::BrowsePlaceholderLabel)
        {
            self.media_source_view_subviews
                .push(ViewRole::BrowsePlaceholderLabel);
        }
        self.media_source_view_constraints.push(LayoutConstraint::new(
            ViewRole::BrowsePlaceholderLabel,
            LayoutAttribute::CenterX,
            LayoutRelation::Equal,
            ViewRole::MediaSourceView,
            LayoutAttribute::CenterX,
            0.0,
            true,
        ));
        self.media_source_view_constraints.push(LayoutConstraint::new(
            ViewRole::BrowsePlaceholderLabel,
            LayoutAttribute::CenterY,
            LayoutRelation::Equal,
            ViewRole::MediaSourceView,
            LayoutAttribute::CenterY,
            0.0,
            true,
        ));
        self.update_placeholder_label(None);
    }

    /// Port of `-[VLCLibraryMediaSourceViewController setupPathControlView]`.
    pub fn setup_path_control_view(&mut self) {
        let top_constant = self.library_window.content_safe_top_inset;

        if self.library_window.macos_26_glass_available {
            self.path_control_translates_autoresizing = false;
            self.remove_subview(ViewRole::PathControlVisualEffectView);
            if !self
                .media_source_view_subviews
                .contains(&ViewRole::PathControlGlassEffectView)
            {
                self.media_source_view_subviews
                    .push(ViewRole::PathControlGlassEffectView);
            }

            let top_constraint = LayoutConstraint::new(
                ViewRole::PathControlGlassEffectView,
                LayoutAttribute::Top,
                LayoutRelation::Equal,
                ViewRole::MediaSourceView,
                LayoutAttribute::Top,
                top_constant,
                true,
            );
            self.path_control_view_top_constraint_to_superview = Some(top_constraint);

            self.home_button_translates_autoresizing = false;
            self.activated_constraints.extend([
                LayoutConstraint::new(
                    ViewRole::PathControlGlassEffectView,
                    LayoutAttribute::Leading,
                    LayoutRelation::Equal,
                    ViewRole::MediaSourceView,
                    LayoutAttribute::Leading,
                    SMALL_SPACING,
                    true,
                ),
                LayoutConstraint::new(
                    ViewRole::PathControlGlassEffectView,
                    LayoutAttribute::Trailing,
                    LayoutRelation::Equal,
                    ViewRole::MediaSourceView,
                    LayoutAttribute::Trailing,
                    -SMALL_SPACING,
                    true,
                ),
                LayoutConstraint::new(
                    ViewRole::HomeButton,
                    LayoutAttribute::Leading,
                    LayoutRelation::Equal,
                    ViewRole::PathControlContainer,
                    LayoutAttribute::Leading,
                    SMALL_SPACING,
                    true,
                ),
                LayoutConstraint::new(
                    ViewRole::HomeButton,
                    LayoutAttribute::CenterY,
                    LayoutRelation::Equal,
                    ViewRole::PathControlContainer,
                    LayoutAttribute::CenterY,
                    0.0,
                    true,
                ),
                LayoutConstraint::new(
                    ViewRole::HomeButton,
                    LayoutAttribute::Top,
                    LayoutRelation::GreaterThanOrEqual,
                    ViewRole::PathControlContainer,
                    LayoutAttribute::Top,
                    SMALL_SPACING,
                    true,
                ),
                LayoutConstraint::new(
                    ViewRole::HomeButton,
                    LayoutAttribute::Bottom,
                    LayoutRelation::LessThanOrEqual,
                    ViewRole::PathControlContainer,
                    LayoutAttribute::Bottom,
                    -SMALL_SPACING,
                    true,
                ),
                LayoutConstraint::new(
                    ViewRole::PathControl,
                    LayoutAttribute::Leading,
                    LayoutRelation::Equal,
                    ViewRole::HomeButton,
                    LayoutAttribute::Trailing,
                    SMALL_SPACING,
                    true,
                ),
                LayoutConstraint::new(
                    ViewRole::PathControl,
                    LayoutAttribute::Trailing,
                    LayoutRelation::Equal,
                    ViewRole::PathControlContainer,
                    LayoutAttribute::Trailing,
                    -SMALL_SPACING,
                    true,
                ),
                LayoutConstraint::new(
                    ViewRole::PathControl,
                    LayoutAttribute::CenterY,
                    LayoutRelation::Equal,
                    ViewRole::PathControlContainer,
                    LayoutAttribute::CenterY,
                    0.0,
                    true,
                ),
                LayoutConstraint::new(
                    ViewRole::PathControl,
                    LayoutAttribute::Top,
                    LayoutRelation::GreaterThanOrEqual,
                    ViewRole::PathControlContainer,
                    LayoutAttribute::Top,
                    SMALL_SPACING,
                    true,
                ),
                LayoutConstraint::new(
                    ViewRole::PathControl,
                    LayoutAttribute::Bottom,
                    LayoutRelation::LessThanOrEqual,
                    ViewRole::PathControlContainer,
                    LayoutAttribute::Bottom,
                    -SMALL_SPACING,
                    true,
                ),
            ]);

            self.path_control_glass_effect_view = Some(GlassEffectViewState {
                frame_inherited_from_visual_effect: true,
                translates_autoresizing_mask_into_constraints: false,
                in_superview: true,
                content_view_children: vec![ViewRole::HomeButton, ViewRole::PathControl],
            });
        } else {
            self.path_control_view_top_constraint_to_superview = Some(LayoutConstraint::new(
                ViewRole::PathControlVisualEffectView,
                LayoutAttribute::Top,
                LayoutRelation::Equal,
                ViewRole::MediaSourceView,
                LayoutAttribute::Top,
                top_constant,
                true,
            ));
        }
    }

    /// Port of `-[VLCLibraryMediaSourceViewController updatePlaceholderLabel:]`.
    pub fn update_placeholder_label(&mut self, _notification: Option<&str>) {
        let overlay_present = self.current_loading_overlay_in_media_source_view().is_some();
        if !overlay_present {
            self.loading_overlay_view = None;
        }
        self.browse_placeholder_label.hidden =
            self.base_data_source.has_displayed_items || overlay_present;
    }

    /// Port of `-[VLCLibraryMediaSourceViewController prepareLoadingOverlay]`.
    pub fn prepare_loading_overlay(&mut self) {
        if self.current_loading_overlay_in_media_source_view().is_some() {
            return;
        }

        let overlay = LoadingOverlayState {
            translates_autoresizing_mask_into_constraints: false,
            wants_layer: true,
            alpha_value: 0.0,
            indicator_animating: true,
            filled_superview_constraints: true,
        };
        self.loading_overlay_view = Some(overlay);
        if !self
            .media_source_view_subviews
            .contains(&ViewRole::LoadingOverlayView)
        {
            self.media_source_view_subviews
                .push(ViewRole::LoadingOverlayView);
        }
    }

    /// Port of `-[VLCLibraryMediaSourceViewController mediaSourceLoadingStarted:]`.
    pub fn media_source_loading_started(&mut self, _notification: Option<&str>) {
        self.prepare_loading_overlay();
        if let Some(overlay) = self.loading_overlay_view.as_mut() {
            overlay.alpha_value = 1.0;
        }
        self.update_placeholder_label(None);
    }

    /// Port of `-[VLCLibraryMediaSourceViewController mediaSourceLoadingEnded:]`.
    pub fn media_source_loading_ended(&mut self, _notification: Option<&str>) {
        if self.current_loading_overlay_in_media_source_view().is_none() {
            self.loading_overlay_view = None;
            return;
        }

        if let Some(overlay) = self.loading_overlay_view.as_mut() {
            // Animation begins from alphaValue = 1.0 and animates to 0.0,
            // then completionHandler removes the overlay and stops the indicator.
            overlay.alpha_value = 0.0;
            overlay.indicator_animating = false;
        }

        self.remove_subview(ViewRole::LoadingOverlayView);
        self.loading_overlay_view = None;
        self.update_placeholder_label(None);
    }

    /// Port of `-[VLCLibraryMediaSourceViewController pathControlContainerView]`.
    pub fn path_control_container_view(&self) -> PathControlContainerKind {
        if self.library_window.macos_26_glass_available {
            PathControlContainerKind::GlassEffectView
        } else {
            PathControlContainerKind::VisualEffectView
        }
    }

    /// Port of `-[VLCLibraryMediaSourceViewController presentBrowseView]`.
    pub fn present_browse_view(&mut self) {
        self.present_media_source_view(VlcLibrarySegmentType::Browse);
    }

    /// Port of `-[VLCLibraryMediaSourceViewController presentStreamsView]`.
    pub fn present_streams_view(&mut self) {
        self.present_media_source_view(VlcLibrarySegmentType::Streams);
    }

    /// Port of `-[VLCLibraryMediaSourceViewController presentMediaSourceView:]`.
    pub fn present_media_source_view(&mut self, view_segment: VlcLibrarySegmentType) {
        let page = LibraryPage {
            view: ViewRole::MediaSourceView,
            shows_page_title: false,
        };
        self.library_window.displayed_pages.push(page);

        let is_streams = view_segment != VlcLibrarySegmentType::Browse;
        if !is_streams {
            self.media_source_loading_ended(None);
        }

        self.base_data_source.media_source_mode = if is_streams {
            VlcMediaSourceMode::Internet
        } else {
            VlcMediaSourceMode::Lan
        };
        self.base_data_source.reload_views();
    }

    /// Port of `-[VLCLibraryMediaSourceViewController browseFolderByMrl:]`.
    pub fn browse_folder_by_mrl(&mut self, mrl: &str) -> VlcResult<()> {
        self.base_data_source.browse_folder_by_mrl(mrl)
    }

    /// Dispatches a posted notification name to any matching registered observer.
    pub fn handle_notification(&mut self, notification_name: &str) -> bool {
        let selector = self
            .observers
            .iter()
            .find(|obs| obs.name == notification_name)
            .map(|obs| obs.selector);

        match selector {
            Some(ObserverSelector::UpdatePlaceholderLabel) => {
                self.update_placeholder_label(Some(notification_name));
                true
            }
            Some(ObserverSelector::MediaSourceLoadingStarted) => {
                self.media_source_loading_started(Some(notification_name));
                true
            }
            Some(ObserverSelector::MediaSourceLoadingEnded) => {
                self.media_source_loading_ended(Some(notification_name));
                true
            }
            None => false,
        }
    }

    fn remove_subview(&mut self, role: ViewRole) {
        self.media_source_view_subviews.retain(|&v| v != role);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialization_configures_views_insets_and_observers() {
        let ctx = LibraryWindowContext::default();
        let ctrl = VlcLibraryMediaSourceViewController::init_with_library_window(ctx)
            .expect("valid library window context should initialize");

        assert!(ctrl.collection_view.allows_multiple_selection);
        assert!(ctrl.collection_view.uses_standard_flow_layout);
        let expected_item = default_video_item_collection_view_item_size();
        assert!((ctrl.collection_view.item_size.width - 214.0).abs() < 1e-9);
        assert!((ctrl.collection_view.item_size.height - expected_item.height).abs() < 1e-9);
        assert!((ctrl.media_source_table_view.row_height - 50.0).abs() < 1e-9);
        assert!(!ctrl.collection_view_scroll_view.automatically_adjusts_content_insets);
        assert!(!ctrl.table_view_scroll_view.automatically_adjusts_content_insets);
        assert_eq!(
            ctrl.table_view_scroll_view.content_insets,
            EdgeInsets::new(0.0, 0.0, ctrl.library_window.default_scroll_view_content_insets.bottom, 0.0)
        );
        assert_eq!(
            ctrl.table_view_scroll_view.scroller_insets,
            EdgeInsets::new(0.0, 0.0, -ctrl.library_window.default_scroll_view_content_insets.bottom, 0.0)
        );
        assert_eq!(ctrl.browse_placeholder_label.text, "No files");
        assert!(!ctrl.browse_placeholder_label.hidden);
        assert_eq!(ctrl.observers.len(), 4);
        assert_eq!(
            ctrl.path_control_container_view(),
            PathControlContainerKind::VisualEffectView
        );
    }

    #[test]
    fn loading_overlay_lifecycle_updates_placeholder_visibility() {
        let mut ctrl =
            VlcLibraryMediaSourceViewController::init_with_library_window(LibraryWindowContext::default())
                .unwrap();

        assert!(!ctrl.browse_placeholder_label.hidden);
        assert!(ctrl.current_loading_overlay_in_media_source_view().is_none());

        assert!(ctrl.handle_notification(VLC_MEDIA_SOURCE_DATA_SOURCE_LOADING_STARTED));
        let overlay = ctrl
            .current_loading_overlay_in_media_source_view()
            .expect("loading overlay should be present");
        assert!((overlay.alpha_value - 1.0).abs() < 1e-9);
        assert!(overlay.indicator_animating);
        assert!(ctrl.browse_placeholder_label.hidden);

        // Calling prepare again must not duplicate the overlay subview.
        ctrl.prepare_loading_overlay();
        let overlay_count = ctrl
            .media_source_view_subviews
            .iter()
            .filter(|&&r| r == ViewRole::LoadingOverlayView)
            .count();
        assert_eq!(overlay_count, 1);

        assert!(ctrl.handle_notification(VLC_MEDIA_SOURCE_DATA_SOURCE_LOADING_ENDED));
        assert!(ctrl.current_loading_overlay_in_media_source_view().is_none());
        assert!(!ctrl.browse_placeholder_label.hidden);

        ctrl.base_data_source.has_displayed_items = true;
        assert!(ctrl.handle_notification(VLC_MEDIA_SOURCE_BASE_DATA_SOURCE_NODE_CHANGED));
        assert!(ctrl.browse_placeholder_label.hidden);
    }

    #[test]
    fn present_views_and_browse_mrl_update_mode_and_overlay() {
        let mut ctrl =
            VlcLibraryMediaSourceViewController::init_with_library_window(LibraryWindowContext::default())
                .unwrap();

        ctrl.media_source_loading_started(None);
        assert!(ctrl.current_loading_overlay_in_media_source_view().is_some());

        ctrl.present_streams_view();
        assert_eq!(ctrl.base_data_source.media_source_mode, VlcMediaSourceMode::Internet);
        assert_eq!(ctrl.base_data_source.reload_count, 1);
        // Switching to streams does not dismiss the loading overlay.
        assert!(ctrl.current_loading_overlay_in_media_source_view().is_some());

        ctrl.present_browse_view();
        assert_eq!(ctrl.base_data_source.media_source_mode, VlcMediaSourceMode::Lan);
        assert_eq!(ctrl.base_data_source.reload_count, 2);
        // Switching to browse dismisses any lingering loading overlay.
        assert!(ctrl.current_loading_overlay_in_media_source_view().is_none());
        assert_eq!(ctrl.library_window.displayed_pages.len(), 2);
        assert!(!ctrl.library_window.displayed_pages[0].shows_page_title);

        ctrl.browse_folder_by_mrl("smb://nas.local/media").unwrap();
        assert_eq!(
            ctrl.base_data_source.browsed_mrls,
            vec!["smb://nas.local/media".to_string()]
        );
        assert!(ctrl.browse_folder_by_mrl("").is_err());
    }

    #[test]
    fn macos_26_glass_path_control_and_dealloc_cleanup() {
        let ctx = LibraryWindowContext {
            macos_26_glass_available: true,
            ..LibraryWindowContext::default()
        };
        let mut ctrl = VlcLibraryMediaSourceViewController::init_with_library_window(ctx).unwrap();

        assert_eq!(
            ctrl.path_control_container_view(),
            PathControlContainerKind::GlassEffectView
        );
        assert!(!ctrl.media_source_view_subviews.contains(&ViewRole::PathControlVisualEffectView));
        assert!(ctrl.media_source_view_subviews.contains(&ViewRole::PathControlGlassEffectView));
        assert!(!ctrl.path_control_translates_autoresizing);
        assert!(!ctrl.home_button_translates_autoresizing);
        assert_eq!(ctrl.activated_constraints.len(), 11);

        ctrl.dealloc_controller();
        assert!(ctrl.observers.is_empty());
        assert!(!ctrl.browse_placeholder_label.in_superview);
        assert!(!ctrl.media_source_view_subviews.contains(&ViewRole::PathControlGlassEffectView));
        assert!(!ctrl.handle_notification(VLC_MEDIA_SOURCE_DATA_SOURCE_LOADING_STARTED));
    }
}
