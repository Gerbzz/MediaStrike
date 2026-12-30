//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeViewController.h`
//!
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Upstream author: Claudio Cambra <developer@claudiocambra.com>
//! License: GPL-2.0-or-later (compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance).

use std::collections::HashSet;

use crate::prelude::*;

/// Fixed width (in points) of the home library placeholder image constraint.
pub const VLC_HOME_PLACEHOLDER_IMAGE_WIDTH: f64 = 182.0;

/// Fixed height (in points) of the home library placeholder image constraint.
pub const VLC_HOME_PLACEHOLDER_IMAGE_HEIGHT: f64 = 114.0;

/// Default localized message shown when the home library has no media or bookmarks.
pub const VLC_HOME_EMPTY_PLACEHOLDER_MESSAGE: &str =
    "Your media will appear here.\nGo to the Browse section to add media you love.";

/// Pure-Rust representation of AppKit edge insets (`NSEdgeInsets`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VlcEdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl VlcEdgeInsets {
    /// Creates edge insets matching `NSEdgeInsetsMake(top, left, bottom, right)`.
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }
}

/// Auto-layout constraint attribute modeled for placeholder view sizing (`NSLayoutAttribute`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VlcLayoutAttribute {
    Width,
    Height,
}

/// Pure-Rust representation of a fixed-constant `NSLayoutConstraint` specification.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VlcLayoutConstraintSpec {
    pub attribute: VlcLayoutAttribute,
    pub constant: f64,
}

impl VlcLayoutConstraintSpec {
    /// Creates a new layout constraint specification.
    pub const fn new(attribute: VlcLayoutAttribute, constant: f64) -> Self {
        Self {
            attribute,
            constant,
        }
    }
}

/// Pure-Rust trait mirroring `@protocol VLCMediaLibraryItemProtocol` forward-declared in
/// `VLCLibraryHomeViewController.h`.
pub trait VlcMediaLibraryItemProtocol {
    /// Unique media library identifier for this item.
    fn library_id(&self) -> i64;
    /// Primary display title for the library item.
    fn display_string(&self) -> &str;
    /// Optional metadata associated with this library item.
    fn meta(&self) -> &VlcMeta;
}

/// Lightweight view descriptor mirroring AppKit `NSView *` outlets.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcHomeViewRef {
    pub identifier: String,
    pub additional_safe_area_insets: VlcEdgeInsets,
    pub hidden: bool,
}

impl VlcHomeViewRef {
    /// Creates a named view reference.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            additional_safe_area_insets: VlcEdgeInsets::default(),
            hidden: false,
        }
    }
}

/// Lightweight scroll-view state mirroring `NSScrollView *homeLibraryStackViewScrollView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcHomeScrollViewState {
    pub identifier: String,
    pub automatically_adjusts_content_insets: bool,
    pub content_insets: VlcEdgeInsets,
    pub scroller_insets: VlcEdgeInsets,
    pub hidden: bool,
}

impl VlcHomeScrollViewState {
    /// Creates a named scroll-view state.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            automatically_adjusts_content_insets: true,
            content_insets: VlcEdgeInsets::default(),
            scroller_insets: VlcEdgeInsets::default(),
            hidden: true,
        }
    }
}

/// Lightweight stack-view state mirroring `NSStackView *homeLibraryStackView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcHomeStackViewState {
    pub identifier: String,
    pub arranged_subview_ids: Vec<String>,
}

impl VlcHomeStackViewState {
    /// Creates a named stack-view state.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            arranged_subview_ids: Vec::new(),
        }
    }
}

/// Pure-Rust representation of `@class VLCLibraryHomeViewStackViewController`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryHomeViewStackViewController {
    pub collections_stack_view_id: Option<String>,
    pub containers_connected: bool,
    pub reload_count: usize,
}

impl VlcLibraryHomeViewStackViewController {
    /// Creates a new stack view controller instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// Binds the weak `collectionsStackView` reference by identifier.
    pub fn set_collections_stack_view(&mut self, stack_view_id: impl Into<String>) {
        self.collections_stack_view_id = Some(stack_view_id.into());
    }

    /// Mirrors `- (void)reloadData`.
    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }

    /// Mirrors `- (void)connectContainers`.
    pub fn connect_containers(&mut self) {
        self.containers_connected = true;
    }

    /// Mirrors `- (void)disconnectContainers`.
    pub fn disconnect_containers(&mut self) {
        self.containers_connected = false;
    }
}

/// Which home presentation is currently active in the hosting `VLCLibraryWindow`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum VlcHomeViewPresentation {
    #[default]
    None,
    HomeLibraryPage {
        shows_page_title: bool,
    },
    Placeholder {
        message: String,
    },
}

/// Snapshot of library model counts and bookmarks used to determine whether home content exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VlcHomeLibraryContentSummary {
    pub video_media_count: usize,
    pub audio_media_count: usize,
    pub bookmarked_locations_count: usize,
}

impl VlcHomeLibraryContentSummary {
    /// Returns `true` when any video, audio, or bookmarked location is available.
    pub const fn has_content(self) -> bool {
        self.video_media_count > 0
            || self.audio_media_count > 0
            || self.bookmarked_locations_count > 0
    }
}

/// Pure-Rust representation of `@class VLCLibraryWindow` outlets and display state
/// consumed by `VLCLibraryHomeViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryWindowState {
    pub home_library_view: Option<VlcHomeViewRef>,
    pub home_library_stack_view_scroll_view: Option<VlcHomeScrollViewState>,
    pub home_library_stack_view: Option<VlcHomeStackViewState>,
    pub default_scroll_content_insets: VlcEdgeInsets,
    pub default_scroller_insets: VlcEdgeInsets,
    pub is_home_segment_active: bool,
    pub embedded_video_playback_active: bool,
    pub loading_overlay_visible: bool,
    pub active_presentation: VlcHomeViewPresentation,
}

impl Default for VlcLibraryWindowState {
    fn default() -> Self {
        Self {
            home_library_view: Some(VlcHomeViewRef::new("homeLibraryView")),
            home_library_stack_view_scroll_view: Some(VlcHomeScrollViewState::new(
                "homeLibraryStackViewScrollView",
            )),
            home_library_stack_view: Some(VlcHomeStackViewState::new("homeLibraryStackView")),
            default_scroll_content_insets: VlcEdgeInsets::new(16.0, 24.0, 16.0, 24.0),
            default_scroller_insets: VlcEdgeInsets::new(0.0, 0.0, 0.0, 0.0),
            is_home_segment_active: true,
            embedded_video_playback_active: false,
            loading_overlay_visible: false,
            active_presentation: VlcHomeViewPresentation::None,
        }
    }
}

/// Pure-Rust port of `VLCLibraryHomeViewController`
/// (`@interface VLCLibraryHomeViewController : VLCLibraryAbstractMediaLibrarySegmentViewController`).
///
/// Coordinates the macOS library home view, its stack-view controller, and transitions
/// between the populated home library page and the empty-library placeholder view.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewController {
    library_window: VlcLibraryWindowState,
    home_library_view: Option<VlcHomeViewRef>,
    home_library_stack_view_scroll_view: Option<VlcHomeScrollViewState>,
    home_library_stack_view: Option<VlcHomeStackViewState>,
    stack_view_controller: VlcLibraryHomeViewStackViewController,
    placeholder_image_view_size_constraints: Vec<VlcLayoutConstraintSpec>,
    ongoing_long_loading_notifications: HashSet<String>,
    content_summary: VlcHomeLibraryContentSummary,
    connected: bool,
}

impl VlcLibraryHomeViewController {
    /// Initializes a `VlcLibraryHomeViewController` from the given `VlcLibraryWindowState`.
    ///
    /// Mirrors `- (instancetype)initWithLibraryWindow:(VLCLibraryWindow *)libraryWindow;`.
    pub fn init_with_library_window(library_window: VlcLibraryWindowState) -> VlcResult<Self> {
        let mut home_library_view = library_window.home_library_view.clone().ok_or_else(|| {
            VlcError::InvalidArg("libraryWindow.homeLibraryView must be present".to_string())
        })?;
        let mut home_library_stack_view_scroll_view = library_window
            .home_library_stack_view_scroll_view
            .clone()
            .ok_or_else(|| {
                VlcError::InvalidArg(
                    "libraryWindow.homeLibraryStackViewScrollView must be present".to_string(),
                )
            })?;
        let home_library_stack_view = library_window.home_library_stack_view.clone().ok_or_else(
            || {
                VlcError::InvalidArg(
                    "libraryWindow.homeLibraryStackView must be present".to_string(),
                )
            },
        )?;

        home_library_view.additional_safe_area_insets = VlcEdgeInsets::new(
            0.0,
            library_window.default_scroll_content_insets.left,
            0.0,
            library_window.default_scroll_content_insets.right,
        );

        home_library_stack_view_scroll_view.automatically_adjusts_content_insets = false;
        home_library_stack_view_scroll_view.content_insets =
            library_window.default_scroll_content_insets;
        home_library_stack_view_scroll_view.scroller_insets =
            library_window.default_scroller_insets;

        let mut stack_view_controller = VlcLibraryHomeViewStackViewController::new();
        stack_view_controller.set_collections_stack_view(home_library_stack_view.identifier.clone());

        let placeholder_image_view_size_constraints = vec![
            VlcLayoutConstraintSpec::new(
                VlcLayoutAttribute::Width,
                VLC_HOME_PLACEHOLDER_IMAGE_WIDTH,
            ),
            VlcLayoutConstraintSpec::new(
                VlcLayoutAttribute::Height,
                VLC_HOME_PLACEHOLDER_IMAGE_HEIGHT,
            ),
        ];

        Ok(Self {
            library_window,
            home_library_view: Some(home_library_view),
            home_library_stack_view_scroll_view: Some(home_library_stack_view_scroll_view),
            home_library_stack_view: Some(home_library_stack_view),
            stack_view_controller,
            placeholder_image_view_size_constraints,
            ongoing_long_loading_notifications: HashSet::new(),
            content_summary: VlcHomeLibraryContentSummary::default(),
            connected: false,
        })
    }

    /// Mirrors `@property (readonly, weak) NSView *homeLibraryView`.
    pub fn home_library_view(&self) -> Option<&VlcHomeViewRef> {
        self.home_library_view.as_ref()
    }

    /// Mirrors `@property (readonly, weak) NSScrollView *homeLibraryStackViewScrollView`.
    pub fn home_library_stack_view_scroll_view(&self) -> Option<&VlcHomeScrollViewState> {
        self.home_library_stack_view_scroll_view.as_ref()
    }

    /// Mirrors `@property (readonly, weak) NSStackView *homeLibraryStackView`.
    pub fn home_library_stack_view(&self) -> Option<&VlcHomeStackViewState> {
        self.home_library_stack_view.as_ref()
    }

    /// Mirrors `@property (readonly) VLCLibraryHomeViewStackViewController *stackViewController`.
    pub fn stack_view_controller(&self) -> &VlcLibraryHomeViewStackViewController {
        &self.stack_view_controller
    }

    /// Mirrors inherited `@property (readonly, weak) VLCLibraryWindow *libraryWindow`.
    pub fn library_window(&self) -> &VlcLibraryWindowState {
        &self.library_window
    }

    /// Mirrors inherited `@property (readonly) BOOL connected`.
    pub fn connected(&self) -> bool {
        self.connected
    }

    /// Mirrors inherited `@property (readonly) NSArray<NSLayoutConstraint *> *placeholderImageViewSizeConstraints`.
    pub fn placeholder_image_view_size_constraints(&self) -> &[VlcLayoutConstraintSpec] {
        &self.placeholder_image_view_size_constraints
    }

    /// Returns `true` when video, audio, or bookmarked media is present for the home view.
    pub fn home_content_present(&self) -> bool {
        self.content_summary.has_content()
    }

    /// Updates the cached media/bookmark summary and optionally refreshes the view if
    /// the home segment is currently visible and no embedded video playback is active.
    pub fn update_content_summary(&mut self, summary: VlcHomeLibraryContentSummary) {
        self.content_summary = summary;
        let should_present_home = self.home_content_present();
        let home_library_view_present = matches!(
            self.library_window.active_presentation,
            VlcHomeViewPresentation::HomeLibraryPage { .. }
        );
        let empty_library_view_present = matches!(
            self.library_window.active_presentation,
            VlcHomeViewPresentation::Placeholder { .. }
        );
        let should_update_view = if should_present_home {
            !home_library_view_present
        } else {
            !empty_library_view_present
        };

        if self.library_window.is_home_segment_active
            && should_update_view
            && !self.library_window.embedded_video_playback_active
        {
            self.present_home_view();
        }
    }

    /// Presents either the populated home library view or the empty placeholder view.
    ///
    /// Mirrors `- (void)presentHomeView;`.
    pub fn present_home_view(&mut self) {
        if self.home_content_present() {
            self.present_home_library_view();
        } else {
            self.present_placeholder_home_library_view();
        }
    }

    fn present_home_library_view(&mut self) {
        self.library_window.active_presentation = VlcHomeViewPresentation::HomeLibraryPage {
            shows_page_title: false,
        };
        if let Some(scroll_view) = self.home_library_stack_view_scroll_view.as_mut() {
            scroll_view.hidden = false;
        }
        self.stack_view_controller.reload_data();
    }

    fn present_placeholder_home_library_view(&mut self) {
        self.library_window.active_presentation = VlcHomeViewPresentation::Placeholder {
            message: VLC_HOME_EMPTY_PLACEHOLDER_MESSAGE.to_string(),
        };
    }

    /// Mirrors inherited `- (void)connect`.
    pub fn connect(&mut self) {
        self.connected = true;
        self.stack_view_controller.connect_containers();
    }

    /// Mirrors inherited `- (void)disconnect`.
    pub fn disconnect(&mut self) {
        self.connected = false;
        self.stack_view_controller.disconnect_containers();
    }

    /// Tracks the start of a long-running library load notification, disconnecting containers
    /// and showing the window loading overlay when the first long load begins.
    pub fn handle_long_load_started(&mut self, notification_name: &str) {
        if !self
            .ongoing_long_loading_notifications
            .insert(notification_name.to_string())
        {
            return;
        }
        if self.connected {
            self.stack_view_controller.disconnect_containers();
        }
        self.library_window.loading_overlay_visible = true;
    }

    /// Tracks the completion of a long-running library load notification, reconnecting
    /// containers and hiding the loading overlay once all pending loads finish.
    pub fn handle_long_load_finished(&mut self, notification_name: &str) {
        self.ongoing_long_loading_notifications
            .remove(notification_name);
        if !self.ongoing_long_loading_notifications.is_empty() {
            return;
        }
        if self.connected {
            self.stack_view_controller.connect_containers();
        }
        self.library_window.loading_overlay_visible = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_with_library_window_configures_outlets_and_constraints() {
        let window = VlcLibraryWindowState::default();
        let controller = VlcLibraryHomeViewController::init_with_library_window(window)
            .expect("default library window should initialize controller");

        let view = controller
            .home_library_view()
            .expect("homeLibraryView outlet should be populated");
        assert_eq!(view.additional_safe_area_insets.left, 24.0);
        assert_eq!(view.additional_safe_area_insets.right, 24.0);

        let scroll_view = controller
            .home_library_stack_view_scroll_view()
            .expect("scroll view outlet should be populated");
        assert!(!scroll_view.automatically_adjusts_content_insets);
        assert_eq!(
            scroll_view.content_insets,
            VlcEdgeInsets::new(16.0, 24.0, 16.0, 24.0)
        );

        assert_eq!(
            controller.stack_view_controller().collections_stack_view_id.as_deref(),
            Some("homeLibraryStackView")
        );
        assert_eq!(
            controller.placeholder_image_view_size_constraints(),
            &[
                VlcLayoutConstraintSpec::new(VlcLayoutAttribute::Width, 182.0),
                VlcLayoutConstraintSpec::new(VlcLayoutAttribute::Height, 114.0),
            ]
        );
    }

    #[test]
    fn init_rejects_missing_required_window_outlets() {
        let mut window = VlcLibraryWindowState::default();
        window.home_library_stack_view = None;

        let err = VlcLibraryHomeViewController::init_with_library_window(window)
            .expect_err("missing stack view outlet must fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn present_home_view_switches_between_placeholder_and_home_page() {
        let mut controller =
            VlcLibraryHomeViewController::init_with_library_window(VlcLibraryWindowState::default())
                .expect("init should succeed");

        controller.present_home_view();
        assert_eq!(
            controller.library_window().active_presentation,
            VlcHomeViewPresentation::Placeholder {
                message: VLC_HOME_EMPTY_PLACEHOLDER_MESSAGE.to_string(),
            }
        );
        assert_eq!(controller.stack_view_controller().reload_count, 0);

        controller.update_content_summary(VlcHomeLibraryContentSummary {
            video_media_count: 3,
            audio_media_count: 0,
            bookmarked_locations_count: 0,
        });
        assert_eq!(
            controller.library_window().active_presentation,
            VlcHomeViewPresentation::HomeLibraryPage {
                shows_page_title: false,
            }
        );
        assert_eq!(controller.stack_view_controller().reload_count, 1);
        assert!(
            !controller
                .home_library_stack_view_scroll_view()
                .expect("scroll view exists")
                .hidden
        );
    }

    #[test]
    fn long_loading_notifications_manage_overlay_and_container_connections() {
        let mut controller =
            VlcLibraryHomeViewController::init_with_library_window(VlcLibraryWindowState::default())
                .expect("init should succeed");
        controller.connect();
        assert!(controller.connected());
        assert!(controller.stack_view_controller().containers_connected);

        controller.handle_long_load_started("VLCLibraryModelVideoMediaListResetStarted");
        controller.handle_long_load_started("VLCLibraryModelAudioMediaListResetStarted");
        assert!(controller.library_window().loading_overlay_visible);
        assert!(!controller.stack_view_controller().containers_connected);

        controller.handle_long_load_finished("VLCLibraryModelVideoMediaListResetStarted");
        assert!(controller.library_window().loading_overlay_visible);
        assert!(!controller.stack_view_controller().containers_connected);

        controller.handle_long_load_finished("VLCLibraryModelAudioMediaListResetStarted");
        assert!(!controller.library_window().loading_overlay_visible);
        assert!(controller.stack_view_controller().containers_connected);

        controller.disconnect();
        assert!(!controller.connected());
        assert!(!controller.stack_view_controller().containers_connected);
    }
}
