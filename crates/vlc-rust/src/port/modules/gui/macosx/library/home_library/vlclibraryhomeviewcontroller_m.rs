//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeViewController.m`
//! (and its companion interface `VLCLibraryHomeViewController.h`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later;
//!   compatible with VideoLAN LGPL-2.1-or-later / GPL-2.0-or-later tree).
//!
//! This module implements the controller logic for the macOS library Home view:
//! configuring scroll/content/safe-area insets, registering model & defaults
//! notifications (including long-load start/finish pairs), deciding between
//! the home stack view and the empty-library placeholder, and coordinating
//! container connections during long background loads.

#![allow(unused_imports)]

use std::collections::HashSet;

use crate::prelude::*;

/// Notification emitted when the library video media list is reset.
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET: &str = "VLCLibraryModelVideoMediaListReset";
/// Notification emitted when the library audio media list is reset.
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_LIST_RESET: &str = "VLCLibraryModelAudioMediaListReset";
/// Notification emitted when a video media item is deleted from the library.
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED: &str = "VLCLibraryModelVideoMediaItemDeleted";
/// Notification emitted when an audio media item is deleted from the library.
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_DELETED: &str = "VLCLibraryModelAudioMediaItemDeleted";
/// Notification emitted when all library model caches are dropped.
pub const VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED: &str = "VLCLibraryModelAllCachesDropped";

/// Suffix appended to a model notification name when a long operation starts
/// (`VLCLongNotificationNameStartSuffix` in `VLCLibraryModelChangeDelegate.m`).
pub const VLC_LONG_NOTIFICATION_NAME_START_SUFFIX: &str = "Loading";
/// Suffix appended to a model notification name when a long operation finishes
/// (`VLCLongNotificationNameFinishSuffix` in `VLCLibraryModelChangeDelegate.m`).
pub const VLC_LONG_NOTIFICATION_NAME_FINISH_SUFFIX: &str = "Finished";

/// Notification emitted when bookmarked locations change (`VLCLibrarySegment.m`).
pub const VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED: &str = "VLCLibraryBookmarkedLocationsChanged";
/// Standard user-defaults change notification (`NSUserDefaultsDidChangeNotification`).
pub const NS_USER_DEFAULTS_DID_CHANGE_NOTIFICATION: &str = "NSUserDefaultsDidChangeNotification";
/// User-defaults key storing bookmarked locations (`VLCLibrarySegment.m`).
pub const VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY: &str = "VLCLibraryBookmarkedLocations";

/// Base library model notifications observed by `VLCLibraryHomeViewController`.
pub const OBSERVED_LIBRARY_MODEL_NOTIFICATIONS: [&str; 5] = [
    VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET,
    VLC_LIBRARY_MODEL_AUDIO_MEDIA_LIST_RESET,
    VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED,
    VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_DELETED,
    VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED,
];

/// Fixed width constraint constant for the Home empty-state placeholder image.
pub const PLACEHOLDER_IMAGE_WIDTH: f64 = 182.0;
/// Fixed height constraint constant for the Home empty-state placeholder image.
pub const PLACEHOLDER_IMAGE_HEIGHT: f64 = 114.0;
/// Identifier corresponding to `NSImage.VLCPlaceholderVideoImage`.
pub const PLACEHOLDER_VIDEO_IMAGE_NAME: &str = "VLCPlaceholderVideoImage";
/// Localized empty-home placeholder message passed to `_NS(...)`.
pub const EMPTY_HOME_PLACEHOLDER_MESSAGE: &str =
    "Your media will appear here.\nGo to the Browse section to add media you love.";

/// Spacing constants mirrored from `VLCUIUnits`.
pub const UI_UNIT_MEDIUM_SPACING: f64 = 8.0;
pub const UI_UNIT_LARGE_SPACING: f64 = 16.0;
pub const UI_UNIT_CONTROLS_BAR_HEIGHT: f64 = 48.0;

/// Pure-Rust representation of `NSEdgeInsets`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct EdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl EdgeInsets {
    pub const ZERO: Self = Self {
        top: 0.0,
        left: 0.0,
        bottom: 0.0,
        right: 0.0,
    };

    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }

    /// Mirrors `VLCUIUnits.libraryViewScrollViewContentInsets`.
    pub const fn library_view_scroll_view_content_insets(toolbar_height: f64) -> Self {
        let controls_bar_padding = UI_UNIT_LARGE_SPACING * 2.0;
        Self::new(
            UI_UNIT_MEDIUM_SPACING + toolbar_height,
            UI_UNIT_MEDIUM_SPACING,
            UI_UNIT_CONTROLS_BAR_HEIGHT + controls_bar_padding,
            UI_UNIT_MEDIUM_SPACING,
        )
    }

    /// Mirrors `VLCUIUnits.libraryViewScrollViewScrollerInsets`.
    pub const fn library_view_scroll_view_scroller_insets(toolbar_height: f64) -> Self {
        let content_insets = Self::library_view_scroll_view_content_insets(toolbar_height);
        Self::new(
            -content_insets.top + toolbar_height,
            -content_insets.left,
            -content_insets.bottom,
            -content_insets.right,
        )
    }
}

/// Auto Layout attribute mirrored from `NSLayoutAttribute`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LayoutAttribute {
    Width,
    Height,
    NotAnAttribute,
}

/// Auto Layout relation mirrored from `NSLayoutRelation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LayoutRelation {
    Equal,
    LessThanOrEqual,
    GreaterThanOrEqual,
}

/// Pure-Rust representation of `NSLayoutConstraint`.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutConstraint {
    pub first_item: String,
    pub first_attribute: LayoutAttribute,
    pub relation: LayoutRelation,
    pub second_item: Option<String>,
    pub second_attribute: LayoutAttribute,
    pub multiplier: f64,
    pub constant: f64,
}

impl LayoutConstraint {
    pub fn new(
        first_item: impl Into<String>,
        first_attribute: LayoutAttribute,
        relation: LayoutRelation,
        second_item: Option<String>,
        second_attribute: LayoutAttribute,
        multiplier: f64,
        constant: f64,
    ) -> Self {
        Self {
            first_item: first_item.into(),
            first_attribute,
            relation,
            second_item,
            second_attribute,
            multiplier,
            constant,
        }
    }
}

/// Library segment identifiers mirrored from `VLCLibrarySegmentType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(isize)]
pub enum LibrarySegmentType {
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

/// Selector target registered on `NSNotificationCenter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NotificationSelector {
    LibraryModelUpdated,
    LibraryModelLongLoadStarted,
    LibraryModelLongLoadFinished,
}

/// Registered notification observer entry.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct NotificationObserverEntry {
    pub notification_name: String,
    pub selector: NotificationSelector,
}

/// Pure-Rust representation of `VLCLibraryPage`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibraryPage {
    pub view_id: String,
    pub shows_page_title: bool,
}

impl LibraryPage {
    pub fn new(view_id: impl Into<String>, shows_page_title: bool) -> Self {
        Self {
            view_id: view_id.into(),
            shows_page_title,
        }
    }
}

/// Captured presentation details for `displayLibraryPlaceholderViewWithImage:usingConstraints:displayingMessage:`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceholderPresentation {
    pub image_name: String,
    pub constraints: Vec<LayoutConstraint>,
    pub message: String,
}

/// State for `VLCLibraryWindow.homeLibraryView`.
#[derive(Debug, Clone, PartialEq)]
pub struct HomeLibraryView {
    pub view_id: String,
    pub additional_safe_area_insets: EdgeInsets,
}

impl Default for HomeLibraryView {
    fn default() -> Self {
        Self {
            view_id: "homeLibraryView".to_owned(),
            additional_safe_area_insets: EdgeInsets::ZERO,
        }
    }
}

/// State for `VLCLibraryWindow.homeLibraryStackViewScrollView`.
#[derive(Debug, Clone, PartialEq)]
pub struct HomeLibraryScrollView {
    pub view_id: String,
    pub automatically_adjusts_content_insets: bool,
    pub content_insets: EdgeInsets,
    pub scroller_insets: EdgeInsets,
    pub hidden: bool,
}

impl Default for HomeLibraryScrollView {
    fn default() -> Self {
        Self {
            view_id: "homeLibraryStackViewScrollView".to_owned(),
            automatically_adjusts_content_insets: true,
            content_insets: EdgeInsets::ZERO,
            scroller_insets: EdgeInsets::ZERO,
            hidden: true,
        }
    }
}

/// State for `VLCLibraryWindow.homeLibraryStackView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeLibraryStackView {
    pub view_id: String,
}

impl Default for HomeLibraryStackView {
    fn default() -> Self {
        Self {
            view_id: "homeLibraryStackView".to_owned(),
        }
    }
}

/// Pure-Rust representation of `VLCLibraryHomeViewStackViewController` interactions.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HomeViewStackViewController {
    pub collections_stack_view_id: Option<String>,
    pub containers_connected: bool,
    pub reload_data_count: usize,
    pub connect_containers_count: usize,
    pub disconnect_containers_count: usize,
}

impl HomeViewStackViewController {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `[stackViewController reloadData]`.
    pub fn reload_data(&mut self) {
        self.reload_data_count += 1;
    }

    /// Mirrors `[stackViewController connectContainers]`.
    pub fn connect_containers(&mut self) {
        self.containers_connected = true;
        self.connect_containers_count += 1;
    }

    /// Mirrors `[stackViewController disconnectContainers]`.
    pub fn disconnect_containers(&mut self) {
        self.containers_connected = false;
        self.disconnect_containers_count += 1;
    }
}

/// Snapshot of `VLCLibraryModel` counts and `NSUserDefaults` bookmarked locations.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryContentModel {
    pub number_of_video_media: usize,
    pub number_of_audio_media: usize,
    pub bookmarked_locations: Vec<String>,
}

impl LibraryContentModel {
    pub fn new(
        number_of_video_media: usize,
        number_of_audio_media: usize,
        bookmarked_locations: Vec<String>,
    ) -> Self {
        Self {
            number_of_video_media,
            number_of_audio_media,
            bookmarked_locations,
        }
    }

    /// Returns `true` if any video media, audio media, or bookmarked location exists.
    pub fn has_home_content(&self) -> bool {
        self.number_of_video_media > 0
            || self.number_of_audio_media > 0
            || !self.bookmarked_locations.is_empty()
    }
}

/// Pure-Rust representation of `VLCLibraryWindow` state observed/mutated by
/// `VLCLibraryHomeViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryWindow {
    pub home_library_view: HomeLibraryView,
    pub home_library_stack_view_scroll_view: HomeLibraryScrollView,
    pub home_library_stack_view: HomeLibraryStackView,
    pub library_target_view_subviews: Vec<String>,
    pub empty_library_view_id: String,
    pub placeholder_image_view_id: String,
    pub library_segment_type: LibrarySegmentType,
    pub embedded_video_playback_active: bool,
    pub toolbar_safe_top_inset: f64,
    pub is_macos_26_or_later: bool,
    pub displayed_page: Option<LibraryPage>,
    pub displayed_placeholder: Option<PlaceholderPresentation>,
    pub loading_overlay_visible: bool,
    pub show_loading_overlay_count: usize,
    pub hide_loading_overlay_count: usize,
}

impl Default for LibraryWindow {
    fn default() -> Self {
        Self {
            home_library_view: HomeLibraryView::default(),
            home_library_stack_view_scroll_view: HomeLibraryScrollView::default(),
            home_library_stack_view: HomeLibraryStackView::default(),
            library_target_view_subviews: Vec::new(),
            empty_library_view_id: "emptyLibraryView".to_owned(),
            placeholder_image_view_id: "placeholderImageView".to_owned(),
            library_segment_type: LibrarySegmentType::Home,
            embedded_video_playback_active: false,
            toolbar_safe_top_inset: 0.0,
            is_macos_26_or_later: true,
            displayed_page: None,
            displayed_placeholder: None,
            loading_overlay_visible: false,
            show_loading_overlay_count: 0,
            hide_loading_overlay_count: 0,
        }
    }
}

impl LibraryWindow {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `[libraryWindow displayLibraryPlaceholderViewWithImage:usingConstraints:displayingMessage:]`.
    pub fn display_library_placeholder_view(
        &mut self,
        image_name: &str,
        constraints: &[LayoutConstraint],
        message: &str,
    ) {
        self.displayed_placeholder = Some(PlaceholderPresentation {
            image_name: image_name.to_owned(),
            constraints: constraints.to_vec(),
            message: message.to_owned(),
        });
        self.displayed_page = None;

        let home_id = &self.home_library_view.view_id;
        self.library_target_view_subviews.retain(|id| id != home_id);
        if !self
            .library_target_view_subviews
            .contains(&self.empty_library_view_id)
        {
            self.library_target_view_subviews
                .push(self.empty_library_view_id.clone());
        }
    }

    /// Mirrors `[libraryWindow displayLibraryPage:]`.
    pub fn display_library_page(&mut self, page: LibraryPage) {
        let empty_id = &self.empty_library_view_id;
        self.library_target_view_subviews
            .retain(|id| id != empty_id);
        if !self.library_target_view_subviews.contains(&page.view_id) {
            self.library_target_view_subviews.push(page.view_id.clone());
        }
        self.displayed_placeholder = None;
        self.displayed_page = Some(page);
    }

    /// Mirrors `[libraryWindow showLoadingOverlay]`.
    pub fn show_loading_overlay(&mut self) {
        self.loading_overlay_visible = true;
        self.show_loading_overlay_count += 1;
    }

    /// Mirrors `[libraryWindow hideLoadingOverlay]`.
    pub fn hide_loading_overlay(&mut self) {
        self.loading_overlay_visible = false;
        self.hide_loading_overlay_count += 1;
    }
}

/// Outcome of presenting or updating the Home view.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum UpdateOutcome {
    DeferredToMainQueue,
    PresentedHomeLibrary,
    PresentedPlaceholder,
    Skipped,
}

/// Pure-Rust port of `VLCLibraryHomeViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCLibraryHomeViewController {
    library_window: LibraryWindow,
    stack_view_controller: HomeViewStackViewController,
    awaiting_presenting_library_item: Option<String>,
    ongoing_long_loading_notifications: HashSet<String>,
    internal_placeholder_image_view_size_constraints: Vec<LayoutConstraint>,
    notification_observers: Vec<NotificationObserverEntry>,
    connected: bool,
    pending_main_queue_notifications: Vec<String>,
}

pub type VlcLibraryHomeViewController = VLCLibraryHomeViewController;

impl VLCLibraryHomeViewController {
    /// Mirrors `- (instancetype)initWithLibraryWindow:(VLCLibraryWindow *)libraryWindow`.
    pub fn init_with_library_window(library_window: LibraryWindow) -> Self {
        let mut controller = Self {
            library_window,
            stack_view_controller: HomeViewStackViewController::new(),
            awaiting_presenting_library_item: None,
            ongoing_long_loading_notifications: HashSet::new(),
            internal_placeholder_image_view_size_constraints: Vec::new(),
            notification_observers: Vec::new(),
            connected: false,
            pending_main_queue_notifications: Vec::new(),
        };

        controller.setup_properties_from_library_window();
        controller.setup_grid_view_controller();
        controller.setup_home_placeholder_view();
        controller.setup_home_library_views();
        controller.register_notifications();

        controller
    }

    /// Mirrors `- (void)setupPropertiesFromLibraryWindow:(VLCLibraryWindow *)libraryWindow`.
    pub fn setup_properties_from_library_window(&mut self) {
        // Properties (`homeLibraryView`, `homeLibraryStackViewScrollView`, `homeLibraryStackView`)
        // are owned within `self.library_window` and exposed through accessors.
    }

    /// Mirrors `- (void)setupGridViewController`.
    pub fn setup_grid_view_controller(&mut self) {
        self.stack_view_controller = HomeViewStackViewController::new();
        self.stack_view_controller.collections_stack_view_id =
            Some(self.library_window.home_library_stack_view.view_id.clone());
    }

    /// Mirrors `- (void)setupHomePlaceholderView`.
    pub fn setup_home_placeholder_view(&mut self) {
        let placeholder_id = self.library_window.placeholder_image_view_id.clone();
        self.internal_placeholder_image_view_size_constraints = vec![
            LayoutConstraint::new(
                placeholder_id.clone(),
                LayoutAttribute::Width,
                LayoutRelation::Equal,
                None,
                LayoutAttribute::NotAnAttribute,
                0.0,
                PLACEHOLDER_IMAGE_WIDTH,
            ),
            LayoutConstraint::new(
                placeholder_id,
                LayoutAttribute::Height,
                LayoutRelation::Equal,
                None,
                LayoutAttribute::NotAnAttribute,
                0.0,
                PLACEHOLDER_IMAGE_HEIGHT,
            ),
        ];
    }

    /// Mirrors `- (void)setupHomeLibraryViews`.
    pub fn setup_home_library_views(&mut self) {
        let toolbar_height = self.library_window.toolbar_safe_top_inset;
        let default_insets = EdgeInsets::library_view_scroll_view_content_insets(toolbar_height);
        let scroller_insets = EdgeInsets::library_view_scroll_view_scroller_insets(toolbar_height);

        if self.library_window.is_macos_26_or_later {
            // Preserve the Home gutters when the safe area starts at the sidebar edge.
            self.library_window
                .home_library_view
                .additional_safe_area_insets =
                EdgeInsets::new(0.0, default_insets.left, 0.0, default_insets.right);
        }

        let scroll_view = &mut self.library_window.home_library_stack_view_scroll_view;
        scroll_view.automatically_adjusts_content_insets = false;
        scroll_view.content_insets = default_insets;
        scroll_view.scroller_insets = scroller_insets;
    }

    fn register_notifications(&mut self) {
        for base_name in OBSERVED_LIBRARY_MODEL_NOTIFICATIONS {
            self.notification_observers.push(NotificationObserverEntry {
                notification_name: base_name.to_owned(),
                selector: NotificationSelector::LibraryModelUpdated,
            });

            let started = format!("{base_name}{VLC_LONG_NOTIFICATION_NAME_START_SUFFIX}");
            self.notification_observers.push(NotificationObserverEntry {
                notification_name: started,
                selector: NotificationSelector::LibraryModelLongLoadStarted,
            });

            let finished = format!("{base_name}{VLC_LONG_NOTIFICATION_NAME_FINISH_SUFFIX}");
            self.notification_observers.push(NotificationObserverEntry {
                notification_name: finished,
                selector: NotificationSelector::LibraryModelLongLoadFinished,
            });
        }

        self.notification_observers.push(NotificationObserverEntry {
            notification_name: VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED.to_owned(),
            selector: NotificationSelector::LibraryModelUpdated,
        });
        self.notification_observers.push(NotificationObserverEntry {
            notification_name: NS_USER_DEFAULTS_DID_CHANGE_NOTIFICATION.to_owned(),
            selector: NotificationSelector::LibraryModelUpdated,
        });
    }

    /// Mirrors `- (NSArray<NSLayoutConstraint *> *)placeholderImageViewSizeConstraints`.
    pub fn placeholder_image_view_size_constraints(&self) -> &[LayoutConstraint] {
        &self.internal_placeholder_image_view_size_constraints
    }

    /// Mirrors `- (BOOL)homeContentPresent`.
    pub fn home_content_present(&self, model: &LibraryContentModel) -> bool {
        model.has_home_content()
    }

    /// Mirrors `- (void)presentHomeView`.
    pub fn present_home_view(&mut self, model: &LibraryContentModel) -> UpdateOutcome {
        if self.home_content_present(model) {
            self.present_home_library_view();
            UpdateOutcome::PresentedHomeLibrary
        } else {
            self.present_placeholder_home_library_view();
            UpdateOutcome::PresentedPlaceholder
        }
    }

    /// Mirrors `- (void)presentPlaceholderHomeLibraryView`.
    pub fn present_placeholder_home_library_view(&mut self) {
        let constraints = self.internal_placeholder_image_view_size_constraints.clone();
        self.library_window.display_library_placeholder_view(
            PLACEHOLDER_VIDEO_IMAGE_NAME,
            &constraints,
            EMPTY_HOME_PLACEHOLDER_MESSAGE,
        );
    }

    /// Mirrors `- (void)presentHomeLibraryView`.
    pub fn present_home_library_view(&mut self) {
        let page = LibraryPage::new(self.library_window.home_library_view.view_id.clone(), false);
        self.library_window.display_library_page(page);
        self.library_window
            .home_library_stack_view_scroll_view
            .hidden = false;
        self.stack_view_controller.reload_data();
    }

    /// Mirrors `- (void)libraryModelUpdated:(NSNotification *)aNotification`.
    ///
    /// Returns `Err(VlcError::InvalidArg)` when `notification_name` is empty
    /// (preserving `NSParameterAssert(aNotification)`), defers to the main-queue
    /// buffer when `!is_main_thread`, and updates the Home view if the Home
    /// segment is active, the displayed view state is stale, and embedded video
    /// playback is inactive.
    pub fn library_model_updated(
        &mut self,
        notification_name: &str,
        is_main_thread: bool,
        model: &LibraryContentModel,
    ) -> VlcResult<UpdateOutcome> {
        if notification_name.is_empty() {
            return Err(VlcError::InvalidArg(
                "notification_name must not be empty".to_owned(),
            ));
        }

        if !is_main_thread {
            self.pending_main_queue_notifications
                .push(notification_name.to_owned());
            return Ok(UpdateOutcome::DeferredToMainQueue);
        }

        let should_present_home = self.home_content_present(model);
        let target_subviews = &self.library_window.library_target_view_subviews;
        let empty_library_view_present =
            target_subviews.contains(&self.library_window.empty_library_view_id);
        let home_library_view_present =
            target_subviews.contains(&self.library_window.home_library_view.view_id);
        let should_update_view = if should_present_home {
            !home_library_view_present
        } else {
            !empty_library_view_present
        };

        if self.library_window.library_segment_type == LibrarySegmentType::Home
            && should_update_view
            && !self.library_window.embedded_video_playback_active
        {
            Ok(self.present_home_view(model))
        } else {
            Ok(UpdateOutcome::Skipped)
        }
    }

    /// Drains any notifications queued from background threads and executes them
    /// on the main thread.
    pub fn flush_main_queue(&mut self, model: &LibraryContentModel) -> VlcResult<Vec<UpdateOutcome>> {
        let pending = std::mem::take(&mut self.pending_main_queue_notifications);
        let mut outcomes = Vec::with_capacity(pending.len());
        for name in pending {
            outcomes.push(self.library_model_updated(&name, true, model)?);
        }
        Ok(outcomes)
    }

    /// Mirrors `- (void)libraryModelLongLoadStarted:(NSNotification *)notification`.
    ///
    /// Returns `true` if `notification_name` was not already active and the
    /// loading overlay was triggered.
    pub fn library_model_long_load_started(&mut self, notification_name: &str) -> bool {
        if self
            .ongoing_long_loading_notifications
            .contains(notification_name)
        {
            return false;
        }

        self.ongoing_long_loading_notifications
            .insert(notification_name.to_owned());
        if self.connected {
            self.stack_view_controller.disconnect_containers();
        }
        self.library_window.show_loading_overlay();
        true
    }

    /// Mirrors `- (void)libraryModelLongLoadFinished:(NSNotification *)notification`.
    ///
    /// Returns `true` if no ongoing long-load notifications remain and the
    /// loading overlay was hidden.
    pub fn library_model_long_load_finished(&mut self, notification_name: &str) -> bool {
        self.ongoing_long_loading_notifications
            .remove(notification_name);
        if !self.ongoing_long_loading_notifications.is_empty() {
            return false;
        }
        if self.connected {
            self.stack_view_controller.connect_containers();
        }
        self.library_window.hide_loading_overlay();
        true
    }

    /// Mirrors `- (void)connect`.
    ///
    /// Connects the stack view controller's containers and marks the controller
    /// logically connected so long-load handlers can suspend/restore them.
    pub fn connect(&mut self) {
        self.stack_view_controller.connect_containers();
        self.connected = true;
    }

    /// Mirrors `- (void)disconnect`.
    ///
    /// Disconnects the stack view controller's containers and marks the
    /// controller logically disconnected.
    pub fn disconnect(&mut self) {
        self.stack_view_controller.disconnect_containers();
        self.connected = false;
    }

    pub fn home_library_view(&self) -> &HomeLibraryView {
        &self.library_window.home_library_view
    }

    pub fn home_library_stack_view_scroll_view(&self) -> &HomeLibraryScrollView {
        &self.library_window.home_library_stack_view_scroll_view
    }

    pub fn home_library_stack_view(&self) -> &HomeLibraryStackView {
        &self.library_window.home_library_stack_view
    }

    pub fn stack_view_controller(&self) -> &HomeViewStackViewController {
        &self.stack_view_controller
    }

    pub fn library_window(&self) -> &LibraryWindow {
        &self.library_window
    }

    pub fn library_window_mut(&mut self) -> &mut LibraryWindow {
        &mut self.library_window
    }

    pub fn notification_observers(&self) -> &[NotificationObserverEntry] {
        &self.notification_observers
    }

    pub fn ongoing_long_loading_notifications(&self) -> &HashSet<String> {
        &self.ongoing_long_loading_notifications
    }

    pub fn pending_main_queue_notifications(&self) -> &[String] {
        &self.pending_main_queue_notifications
    }

    pub fn connected(&self) -> bool {
        self.connected
    }

    pub fn set_connected(&mut self, connected: bool) {
        self.connected = connected;
    }

    pub fn awaiting_presenting_library_item(&self) -> Option<&str> {
        self.awaiting_presenting_library_item.as_deref()
    }

    pub fn set_awaiting_presenting_library_item(&mut self, item: Option<String>) {
        self.awaiting_presenting_library_item = item;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_init_registers_notifications_constraints_and_insets() {
        let mut window = LibraryWindow::new();
        window.toolbar_safe_top_inset = 20.0;
        window.is_macos_26_or_later = true;

        let ctrl = VLCLibraryHomeViewController::init_with_library_window(window);

        // 5 model notifications * 3 (base + Loading + Finished) + 2 extra = 17 observers.
        assert_eq!(ctrl.notification_observers().len(), 17);
        assert!(ctrl.notification_observers().contains(&NotificationObserverEntry {
            notification_name: "VLCLibraryModelVideoMediaListResetLoading".to_owned(),
            selector: NotificationSelector::LibraryModelLongLoadStarted,
        }));
        assert!(ctrl.notification_observers().contains(&NotificationObserverEntry {
            notification_name: "VLCLibraryModelAllCachesDroppedFinished".to_owned(),
            selector: NotificationSelector::LibraryModelLongLoadFinished,
        }));
        assert!(ctrl.notification_observers().contains(&NotificationObserverEntry {
            notification_name: NS_USER_DEFAULTS_DID_CHANGE_NOTIFICATION.to_owned(),
            selector: NotificationSelector::LibraryModelUpdated,
        }));

        let constraints = ctrl.placeholder_image_view_size_constraints();
        assert_eq!(constraints.len(), 2);
        assert_eq!(constraints[0].first_attribute, LayoutAttribute::Width);
        assert_eq!(constraints[0].constant, 182.0);
        assert_eq!(constraints[1].first_attribute, LayoutAttribute::Height);
        assert_eq!(constraints[1].constant, 114.0);

        let scroll = ctrl.home_library_stack_view_scroll_view();
        assert!(!scroll.automatically_adjusts_content_insets);
        assert_eq!(scroll.content_insets, EdgeInsets::new(28.0, 8.0, 80.0, 8.0));
        assert_eq!(scroll.scroller_insets, EdgeInsets::new(-8.0, -8.0, -80.0, -8.0));
        assert_eq!(
            ctrl.home_library_view().additional_safe_area_insets,
            EdgeInsets::new(0.0, 8.0, 0.0, 8.0)
        );
        assert_eq!(
            ctrl.stack_view_controller().collections_stack_view_id.as_deref(),
            Some("homeLibraryStackView")
        );
    }

    #[test]
    fn test_home_content_present_and_view_presentation() {
        let mut ctrl = VLCLibraryHomeViewController::init_with_library_window(LibraryWindow::new());

        let empty_model = LibraryContentModel::default();
        assert!(!ctrl.home_content_present(&empty_model));
        assert_eq!(
            ctrl.present_home_view(&empty_model),
            UpdateOutcome::PresentedPlaceholder
        );
        let placeholder = ctrl
            .library_window()
            .displayed_placeholder
            .as_ref()
            .expect("placeholder should be presented");
        assert_eq!(placeholder.image_name, PLACEHOLDER_VIDEO_IMAGE_NAME);
        assert_eq!(placeholder.message, EMPTY_HOME_PLACEHOLDER_MESSAGE);
        assert_eq!(placeholder.constraints.len(), 2);

        let bookmarked_model = LibraryContentModel::new(0, 0, vec!["file:///Music".to_owned()]);
        assert!(ctrl.home_content_present(&bookmarked_model));
        assert_eq!(
            ctrl.present_home_view(&bookmarked_model),
            UpdateOutcome::PresentedHomeLibrary
        );
        let page = ctrl
            .library_window()
            .displayed_page
            .as_ref()
            .expect("home page should be presented");
        assert_eq!(page.view_id, "homeLibraryView");
        assert!(!page.shows_page_title);
        assert!(!ctrl.home_library_stack_view_scroll_view().hidden);
        assert_eq!(ctrl.stack_view_controller().reload_data_count, 1);
    }

    #[test]
    fn test_library_model_updated_threading_and_guards() {
        let mut ctrl = VLCLibraryHomeViewController::init_with_library_window(LibraryWindow::new());
        let empty = LibraryContentModel::default();
        let populated = LibraryContentModel::new(3, 0, Vec::new());

        assert!(matches!(
            ctrl.library_model_updated("", true, &empty),
            Err(VlcError::InvalidArg(_))
        ));

        // Background thread defers to main queue.
        assert_eq!(
            ctrl.library_model_updated(VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET, false, &populated)
                .unwrap(),
            UpdateOutcome::DeferredToMainQueue
        );
        assert_eq!(ctrl.pending_main_queue_notifications().len(), 1);

        let outcomes = ctrl.flush_main_queue(&populated).unwrap();
        assert_eq!(outcomes, vec![UpdateOutcome::PresentedHomeLibrary]);

        // Already displaying homeLibraryView -> skipped.
        assert_eq!(
            ctrl.library_model_updated(VLC_LIBRARY_MODEL_AUDIO_MEDIA_LIST_RESET, true, &populated)
                .unwrap(),
            UpdateOutcome::Skipped
        );

        // Embedded playback active -> skipped even when content becomes empty.
        ctrl.library_window_mut().embedded_video_playback_active = true;
        assert_eq!(
            ctrl.library_model_updated(VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED, true, &empty)
                .unwrap(),
            UpdateOutcome::Skipped
        );

        // Different segment -> skipped; switching back to Home transitions to placeholder.
        ctrl.library_window_mut().embedded_video_playback_active = false;
        ctrl.library_window_mut().library_segment_type = LibrarySegmentType::Video;
        assert_eq!(
            ctrl.library_model_updated(VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED, true, &empty)
                .unwrap(),
            UpdateOutcome::Skipped
        );

        ctrl.library_window_mut().library_segment_type = LibrarySegmentType::Home;
        assert_eq!(
            ctrl.library_model_updated(VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED, true, &empty)
                .unwrap(),
            UpdateOutcome::PresentedPlaceholder
        );
    }

    #[test]
    fn test_long_load_lifecycle_and_connect_disconnect() {
        let mut ctrl = VLCLibraryHomeViewController::init_with_library_window(LibraryWindow::new());
        ctrl.connect();
        assert!(ctrl.connected());
        assert!(ctrl.stack_view_controller().containers_connected);
        assert_eq!(ctrl.stack_view_controller().connect_containers_count, 1);

        let load_a = "VLCLibraryModelVideoMediaListResetLoading";
        let finish_a = "VLCLibraryModelVideoMediaListResetLoading";
        let load_b = "VLCLibraryModelAudioMediaListResetLoading";

        assert!(ctrl.library_model_long_load_started(load_a));
        // Duplicate start notification is ignored.
        assert!(!ctrl.library_model_long_load_started(load_a));
        assert!(ctrl.library_window().loading_overlay_visible);
        assert_eq!(ctrl.library_window().show_loading_overlay_count, 1);
        assert!(!ctrl.stack_view_controller().containers_connected);
        assert_eq!(ctrl.stack_view_controller().disconnect_containers_count, 1);

        assert!(ctrl.library_model_long_load_started(load_b));
        assert_eq!(ctrl.ongoing_long_loading_notifications().len(), 2);
        assert_eq!(ctrl.library_window().show_loading_overlay_count, 2);
        assert_eq!(ctrl.stack_view_controller().disconnect_containers_count, 2);

        // Finishing A while B is still active keeps overlay visible.
        assert!(!ctrl.library_model_long_load_finished(finish_a));
        assert!(ctrl.library_window().loading_overlay_visible);
        assert_eq!(ctrl.library_window().hide_loading_overlay_count, 0);

        // Finishing B restores containers and hides overlay.
        assert!(ctrl.library_model_long_load_finished(load_b));
        assert!(!ctrl.library_window().loading_overlay_visible);
        assert_eq!(ctrl.library_window().hide_loading_overlay_count, 1);
        assert!(ctrl.stack_view_controller().containers_connected);
        assert_eq!(ctrl.stack_view_controller().connect_containers_count, 2);

        ctrl.disconnect();
        assert!(!ctrl.connected());
        assert!(!ctrl.stack_view_controller().containers_connected);
        assert_eq!(ctrl.stack_view_controller().disconnect_containers_count, 3);
    }
}
