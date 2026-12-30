//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryWindowSplitViewController.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryWindowSplitViewController.m`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   alongside `videolan/vlc` `LGPL-2.1-or-later` / `GPL-2.0-or-later` licensing.
//!
//! Models `VLCLibraryPresentationView` and `VLCLibraryWindowSplitViewController`
//! in deterministic, platform-independent pure Rust without AppKit/Cocoa FFI.

#[allow(unused_imports)]
use crate::prelude::*;

/// Preferred thickness fraction for both the navigation sidebar and play queue sidebar.
/// Mirrors `VLCSidebarPreferredThicknessFraction`.
pub const VLC_SIDEBAR_PREFERRED_THICKNESS_FRACTION: f64 = 0.2;

/// Minimum width (in points) of the library navigation sidebar (`VLCUIUnits.libraryWindowNavSidebarMinWidth`).
pub const LIBRARY_WINDOW_NAV_SIDEBAR_MIN_WIDTH: f64 = 180.0;

/// Maximum width (in points) of the library navigation sidebar (`VLCUIUnits.libraryWindowNavSidebarMaxWidth`).
pub const LIBRARY_WINDOW_NAV_SIDEBAR_MAX_WIDTH: f64 = 300.0;

/// Maximum width (in points) of the play queue sidebar (`VLCUIUnits.libraryWindowPlayQueueSidebarMaxWidth`).
pub const LIBRARY_WINDOW_PLAY_QUEUE_SIDEBAR_MAX_WIDTH: f64 = 400.0;

/// Standard large spacing unit (in points) from `VLCUIUnits.largeSpacing`.
pub const VLC_UI_LARGE_SPACING: f64 = 16.0;

/// Horizontal inset applied to the bottom bar leading/trailing constraints (`VLCUIUnits.largeSpacing * 2`).
pub const BOTTOM_BAR_HORIZONTAL_INSET: f64 = VLC_UI_LARGE_SPACING * 2.0;

/// Notification name posted when the split view resizes its subviews.
pub const SPLIT_VIEW_DID_RESIZE_SUBVIEWS_NOTIFICATION: &str =
    "NSSplitViewDidResizeSubviewsNotification";

/// Semantic macOS version used to evaluate `@available(macOS ...)` branches deterministically.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct MacOsVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl MacOsVersion {
    /// Creates a new [`MacOsVersion`].
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Returns `true` when `self` is at least `major.minor.0`.
    pub const fn is_at_least(self, major: u32, minor: u32) -> bool {
        if self.major != major {
            self.major > major
        } else {
            self.minor >= minor
        }
    }
}

impl Default for MacOsVersion {
    fn default() -> Self {
        Self::new(26, 0, 0)
    }
}

/// 2D rectangle mirroring AppKit `NSRect` (`CGRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    /// Creates a rectangle at `(x, y)` with `(width, height)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Mirrors `NSMinX(rect)`.
    pub const fn min_x(self) -> f64 {
        self.x
    }

    /// Mirrors `NSWidth(rect)`.
    pub const fn width(self) -> f64 {
        self.width
    }

    /// Mirrors `NSEqualRects(a, b)`.
    pub fn equals(self, other: Self) -> bool {
        self.x == other.x
            && self.y == other.y
            && self.width == other.width
            && self.height == other.height
    }
}

/// Mirrors `NSControlStateValue`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ControlStateValue {
    #[default]
    Off = 0,
    On = 1,
    Mixed = -1,
}

impl ControlStateValue {
    /// Converts a visibility boolean into `On` (`true`) or `Off` (`false`).
    pub const fn from_bool(visible: bool) -> Self {
        if visible {
            Self::On
        } else {
            Self::Off
        }
    }
}

/// Mirrors `NSSplitViewItemCollapseBehavior`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SplitViewItemCollapseBehavior {
    #[default]
    Default,
    PreferResizingSiblingsWithFixedSplitView,
    PreferResizingSplitViewWithFixedSiblings,
    UseConstraints,
}

/// Identifies each pane managed by [`VlcLibraryWindowSplitViewController`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SplitViewPane {
    NavigationSidebar,
    LibraryContent,
    PlayQueueSidebar,
}

/// Anchor source for bottom bar horizontal layout constraints.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LayoutAnchorTarget {
    ViewLeading,
    ViewTrailing,
    SafeAreaLeading,
    SafeAreaTrailing,
}

/// Single horizontal layout constraint applied to `VLCBottomBarView`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct HorizontalLayoutConstraint {
    pub target: LayoutAnchorTarget,
    pub constant: f64,
}

/// Bottom bar constraint state activated by `constrainBottomBarToView:`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct BottomBarConstraints {
    pub translates_autoresizing_mask_into_constraints: bool,
    pub leading: HorizontalLayoutConstraint,
    pub trailing: HorizontalLayoutConstraint,
}

/// State of an AppKit `NSSplitViewItem` configured by the controller.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitViewItem {
    pub pane: SplitViewPane,
    pub preferred_thickness_fraction: Option<f64>,
    pub minimum_thickness: Option<f64>,
    pub maximum_thickness: Option<f64>,
    pub allows_full_height_layout: bool,
    pub automatically_adjusts_safe_area_insets: bool,
    pub can_collapse: bool,
    pub collapse_behavior: SplitViewItemCollapseBehavior,
    pub collapsed: bool,
    /// Tracks the last value written via `.animator.collapsed = ...` when animated transitions occur.
    pub last_animated_collapsed: Option<bool>,
}

impl SplitViewItem {
    /// Creates a new split view item for `pane`.
    pub const fn new(pane: SplitViewPane) -> Self {
        Self {
            pane,
            preferred_thickness_fraction: None,
            minimum_thickness: None,
            maximum_thickness: None,
            allows_full_height_layout: false,
            automatically_adjusts_safe_area_insets: false,
            can_collapse: false,
            collapse_behavior: SplitViewItemCollapseBehavior::Default,
            collapsed: false,
            last_animated_collapsed: None,
        }
    }

    /// Directly assigns `collapsed` (mirrors `_item.collapsed = value`).
    pub fn set_collapsed(&mut self, collapsed: bool) {
        self.collapsed = collapsed;
    }

    /// Assigns `collapsed` via the animator proxy (mirrors `_item.animator.collapsed = value`).
    pub fn set_collapsed_animated(&mut self, collapsed: bool) {
        self.collapsed = collapsed;
        self.last_animated_collapsed = Some(collapsed);
    }

    /// Validates configured min/max thickness bounds.
    pub fn validate(&self) -> VlcResult<()> {
        if let (Some(min), Some(max)) = (self.minimum_thickness, self.maximum_thickness) {
            if min > max {
                return Err(VlcError::InvalidArg(format!(
                    "split view item {:?} minimum thickness ({min}) exceeds maximum ({max})",
                    self.pane
                )));
            }
        }
        Ok(())
    }
}

/// Pure-Rust representation of `VLCLibraryPresentationView`.
///
/// Wraps the library target view on macOS 26+ so the content view can switch
/// cleanly between full-width sidebar underlap and safe-area-inset layout
/// without mutating the window's constraint graph.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryPresentationView {
    pub underlaps_navigation_sidebar: bool,
    pub bounds: Rect,
    pub safe_area_rect: Rect,
    pub content_view_frame: Rect,
    pub autoresizes_subviews: bool,
    pub content_translates_autoresizing_mask_into_constraints: bool,
    pub content_not_sizable: bool,
    pub content_clips_to_bounds: bool,
    pub needs_layout: bool,
}

impl VlcLibraryPresentationView {
    /// Mirrors `-[VLCLibraryPresentationView initWithContentView:]`.
    pub fn with_content_frame(content_frame: Rect) -> Self {
        Self {
            underlaps_navigation_sidebar: false,
            bounds: content_frame,
            safe_area_rect: content_frame,
            content_view_frame: content_frame,
            autoresizes_subviews: false,
            content_translates_autoresizing_mask_into_constraints: true,
            content_not_sizable: true,
            content_clips_to_bounds: true,
            needs_layout: false,
        }
    }

    /// Mirrors `-[VLCLibraryPresentationView setUnderlapsNavigationSidebar:]`.
    pub fn set_underlaps_navigation_sidebar(&mut self, underlaps: bool) {
        if self.underlaps_navigation_sidebar == underlaps {
            return;
        }
        self.underlaps_navigation_sidebar = underlaps;
        self.needs_layout = true;
    }

    /// Mirrors `-[VLCLibraryPresentationView layout]`.
    pub fn layout(&mut self, macos_version: MacOsVersion) {
        let mut frame = self.bounds;
        if macos_version.is_at_least(26, 0) && !self.underlaps_navigation_sidebar {
            frame.x = self.safe_area_rect.min_x();
            frame.width = self.safe_area_rect.width();
        }
        if !self.content_view_frame.equals(frame) {
            self.content_view_frame = frame;
        }
        self.needs_layout = false;
    }
}

/// Pure-Rust representation of `VLCLibraryWindowSplitViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryWindowSplitViewController {
    pub macos_version: MacOsVersion,
    pub split_view_wants_layer: bool,
    pub nav_sidebar_item: SplitViewItem,
    pub library_item: SplitViewItem,
    pub play_queue_sidebar_item: SplitViewItem,
    pub library_presentation_view: Option<VlcLibraryPresentationView>,
    pub prior_nav_sidebar_collapsed_state: bool,
    pub main_video_mode_enabled: bool,
    pub play_queue_main_video_mode_enabled: bool,
    pub library_content_underlaps_navigation_sidebar: bool,
    pub play_queue_toggle_state: ControlStateValue,
    pub video_play_queue_button_state: ControlStateValue,
    pub bottom_bar_constraints: Option<BottomBarConstraints>,
    pub observing_split_view_resize: bool,
    pub view_loaded: bool,
}

impl VlcLibraryWindowSplitViewController {
    /// Constructs a controller instance before `viewDidLoad` has run.
    pub fn new(macos_version: MacOsVersion) -> Self {
        Self {
            macos_version,
            split_view_wants_layer: false,
            nav_sidebar_item: SplitViewItem::new(SplitViewPane::NavigationSidebar),
            library_item: SplitViewItem::new(SplitViewPane::LibraryContent),
            play_queue_sidebar_item: SplitViewItem::new(SplitViewPane::PlayQueueSidebar),
            library_presentation_view: None,
            prior_nav_sidebar_collapsed_state: false,
            main_video_mode_enabled: false,
            play_queue_main_video_mode_enabled: false,
            library_content_underlaps_navigation_sidebar: false,
            play_queue_toggle_state: ControlStateValue::Off,
            video_play_queue_button_state: ControlStateValue::Off,
            bottom_bar_constraints: None,
            observing_split_view_resize: false,
            view_loaded: false,
        }
    }

    /// Mirrors `-[VLCLibraryWindowSplitViewController viewDidLoad]`.
    pub fn view_did_load(&mut self, target_view_frame: Rect) -> VlcResult<()> {
        self.split_view_wants_layer = true;

        self.nav_sidebar_item = SplitViewItem::new(SplitViewPane::NavigationSidebar);
        self.nav_sidebar_item.preferred_thickness_fraction =
            Some(VLC_SIDEBAR_PREFERRED_THICKNESS_FRACTION);
        self.nav_sidebar_item.minimum_thickness = Some(LIBRARY_WINDOW_NAV_SIDEBAR_MIN_WIDTH);
        self.nav_sidebar_item.maximum_thickness = Some(LIBRARY_WINDOW_NAV_SIDEBAR_MAX_WIDTH);
        if self.macos_version.is_at_least(11, 0) {
            self.nav_sidebar_item.allows_full_height_layout = true;
        }
        self.nav_sidebar_item.validate()?;

        self.library_item = SplitViewItem::new(SplitViewPane::LibraryContent);
        if self.macos_version.is_at_least(26, 0) {
            let mut presentation_view =
                VlcLibraryPresentationView::with_content_frame(target_view_frame);
            presentation_view.set_underlaps_navigation_sidebar(
                self.library_content_underlaps_navigation_sidebar,
            );
            // Set once on macOS 26+; presentation view controls actual underlap inset.
            self.library_item.automatically_adjusts_safe_area_insets = true;
            self.library_presentation_view = Some(presentation_view);
        } else {
            self.library_presentation_view = None;
        }

        self.play_queue_sidebar_item = SplitViewItem::new(SplitViewPane::PlayQueueSidebar);
        self.play_queue_sidebar_item.preferred_thickness_fraction =
            Some(VLC_SIDEBAR_PREFERRED_THICKNESS_FRACTION);
        self.play_queue_sidebar_item.maximum_thickness =
            Some(LIBRARY_WINDOW_PLAY_QUEUE_SIDEBAR_MAX_WIDTH);
        self.play_queue_sidebar_item.can_collapse = true;
        self.play_queue_sidebar_item.collapse_behavior =
            SplitViewItemCollapseBehavior::PreferResizingSiblingsWithFixedSplitView;
        self.play_queue_sidebar_item.validate()?;

        self.constrain_bottom_bar_to_view();
        self.observing_split_view_resize = true;
        self.update_play_queue_buttons();
        self.view_loaded = true;
        Ok(())
    }

    /// Returns the ordered split view items `[navSidebarItem, libraryItem, playQueueSidebarItem]`.
    pub fn split_view_items(&self) -> [&SplitViewItem; 3] {
        [
            &self.nav_sidebar_item,
            &self.library_item,
            &self.play_queue_sidebar_item,
        ]
    }

    /// Mirrors `-[VLCLibraryWindowSplitViewController constrainBottomBarToView:]`.
    pub fn constrain_bottom_bar_to_view(&mut self) {
        let (leading_target, trailing_target) = if self.macos_version.is_at_least(26, 0) {
            (
                LayoutAnchorTarget::SafeAreaLeading,
                LayoutAnchorTarget::SafeAreaTrailing,
            )
        } else {
            (
                LayoutAnchorTarget::ViewLeading,
                LayoutAnchorTarget::ViewTrailing,
            )
        };

        self.bottom_bar_constraints = Some(BottomBarConstraints {
            translates_autoresizing_mask_into_constraints: false,
            leading: HorizontalLayoutConstraint {
                target: leading_target,
                constant: BOTTOM_BAR_HORIZONTAL_INSET,
            },
            trailing: HorizontalLayoutConstraint {
                target: trailing_target,
                constant: -BOTTOM_BAR_HORIZONTAL_INSET,
            },
        });
    }

    /// Mirrors `-[VLCLibraryWindowSplitViewController setLibraryContentUnderlapsNavigationSidebar:]`.
    pub fn set_library_content_underlaps_navigation_sidebar(&mut self, underlaps: bool) {
        self.library_content_underlaps_navigation_sidebar = underlaps;
        if let Some(ref mut presentation_view) = self.library_presentation_view {
            presentation_view.set_underlaps_navigation_sidebar(underlaps);
        }
    }

    /// Mirrors `-[VLCLibraryWindowSplitViewController splitViewLayoutChanged:]`.
    pub fn split_view_layout_changed(&mut self) {
        if let Some(ref mut presentation_view) = self.library_presentation_view {
            presentation_view.needs_layout = true;
        }
        self.update_play_queue_buttons();
    }

    /// Mirrors `-[VLCLibraryWindowSplitViewController updatePlayQueueButtons]`.
    pub fn update_play_queue_buttons(&mut self) {
        let state = ControlStateValue::from_bool(self.play_queue_visible());
        self.play_queue_toggle_state = state;
        self.video_play_queue_button_state = state;
    }

    /// Mirrors `-[VLCLibraryWindowSplitViewController toggleNavigationSidebar:]`.
    pub fn toggle_navigation_sidebar(&mut self) {
        if !self.main_video_mode_enabled {
            let next = !self.nav_sidebar_item.collapsed;
            self.nav_sidebar_item.set_collapsed_animated(next);
        }
    }

    /// Mirrors `-[VLCLibraryWindowSplitViewController playQueueVisible]`.
    pub const fn play_queue_visible(&self) -> bool {
        !self.play_queue_sidebar_item.collapsed
    }

    /// Mirrors `-[VLCLibraryWindowSplitViewController setPlayQueueVisible:]`.
    pub fn set_play_queue_visible(&mut self, visible: bool) {
        self.play_queue_sidebar_item.set_collapsed_animated(!visible);
    }

    /// Mirrors `-[VLCLibraryWindowSplitViewController togglePlayQueueSidebar:]`.
    pub fn toggle_play_queue_sidebar(&mut self) {
        self.set_play_queue_visible(!self.play_queue_visible());
    }

    /// Mirrors `-[VLCLibraryWindowSplitViewController setMainVideoModeEnabled:]`.
    pub fn set_main_video_mode_enabled(&mut self, main_video_mode_enabled: bool) {
        if self.main_video_mode_enabled == main_video_mode_enabled {
            return;
        } else if main_video_mode_enabled {
            self.prior_nav_sidebar_collapsed_state = self.nav_sidebar_item.collapsed;
            self.nav_sidebar_item.set_collapsed(true);
        } else {
            self.nav_sidebar_item
                .set_collapsed(self.prior_nav_sidebar_collapsed_state);
        }

        self.main_video_mode_enabled = main_video_mode_enabled;
        self.play_queue_main_video_mode_enabled = main_video_mode_enabled;
    }

    /// Mirrors `-[VLCLibraryWindowSplitViewController splitView:canCollapseSubview:]`.
    pub const fn can_collapse_subview(
        &self,
        subview: SplitViewPane,
        super_can_collapse: bool,
    ) -> bool {
        !matches!(subview, SplitViewPane::NavigationSidebar)
            || !self.main_video_mode_enabled
            || super_can_collapse
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_did_load_configures_items_and_macos26_presentation_view() {
        let mut controller = VlcLibraryWindowSplitViewController::new(MacOsVersion::new(26, 0, 0));
        controller.library_content_underlaps_navigation_sidebar = true;
        let frame = Rect::new(0.0, 0.0, 1280.0, 720.0);

        controller.view_did_load(frame).expect("viewDidLoad should succeed");

        assert!(controller.view_loaded);
        assert!(controller.split_view_wants_layer);
        assert!(controller.observing_split_view_resize);
        assert_eq!(
            controller.nav_sidebar_item.preferred_thickness_fraction,
            Some(0.2)
        );
        assert_eq!(controller.nav_sidebar_item.minimum_thickness, Some(180.0));
        assert_eq!(controller.nav_sidebar_item.maximum_thickness, Some(300.0));
        assert!(controller.nav_sidebar_item.allows_full_height_layout);
        assert!(controller.library_item.automatically_adjusts_safe_area_insets);
        assert_eq!(
            controller.play_queue_sidebar_item.maximum_thickness,
            Some(400.0)
        );
        assert!(controller.play_queue_sidebar_item.can_collapse);
        assert_eq!(
            controller.play_queue_sidebar_item.collapse_behavior,
            SplitViewItemCollapseBehavior::PreferResizingSiblingsWithFixedSplitView
        );
        assert_eq!(controller.play_queue_toggle_state, ControlStateValue::On);
        assert_eq!(
            controller.video_play_queue_button_state,
            ControlStateValue::On
        );

        let constraints = controller
            .bottom_bar_constraints
            .expect("bottom bar constraints should be installed");
        assert!(!constraints.translates_autoresizing_mask_into_constraints);
        assert_eq!(constraints.leading.target, LayoutAnchorTarget::SafeAreaLeading);
        assert_eq!(constraints.leading.constant, 32.0);
        assert_eq!(
            constraints.trailing.target,
            LayoutAnchorTarget::SafeAreaTrailing
        );
        assert_eq!(constraints.trailing.constant, -32.0);

        let pv = controller
            .library_presentation_view
            .as_ref()
            .expect("presentation view should exist on macOS 26+");
        assert!(pv.underlaps_navigation_sidebar);
        assert!(!pv.autoresizes_subviews);
        assert!(pv.content_translates_autoresizing_mask_into_constraints);
        assert!(pv.content_not_sizable);
        assert!(pv.content_clips_to_bounds);
    }

    #[test]
    fn presentation_view_layout_respects_underlap_and_safe_area_on_macos26() {
        let mut pv =
            VlcLibraryPresentationView::with_content_frame(Rect::new(0.0, 0.0, 1000.0, 600.0));
        pv.safe_area_rect = Rect::new(220.0, 0.0, 780.0, 600.0);

        // When underlapsNavigationSidebar == false, content is inset to safeAreaRect x/width.
        pv.layout(MacOsVersion::new(26, 0, 0));
        assert_eq!(
            pv.content_view_frame,
            Rect::new(220.0, 0.0, 780.0, 600.0)
        );
        assert!(!pv.needs_layout);

        // Toggling underlap marks needs_layout and expands back to full bounds.
        pv.set_underlaps_navigation_sidebar(true);
        assert!(pv.needs_layout);
        pv.layout(MacOsVersion::new(26, 0, 0));
        assert_eq!(pv.content_view_frame, Rect::new(0.0, 0.0, 1000.0, 600.0));
        assert!(!pv.needs_layout);
    }

    #[test]
    fn main_video_mode_preserves_and_restores_nav_sidebar_state() {
        let mut controller = VlcLibraryWindowSplitViewController::new(MacOsVersion::new(14, 0, 0));
        controller
            .view_did_load(Rect::new(0.0, 0.0, 1024.0, 640.0))
            .expect("viewDidLoad should succeed");
        assert!(controller.library_presentation_view.is_none());
        assert_eq!(
            controller
                .bottom_bar_constraints
                .expect("constraints")
                .leading
                .target,
            LayoutAnchorTarget::ViewLeading
        );

        // Collapse nav sidebar prior to entering video mode.
        controller.toggle_navigation_sidebar();
        assert!(controller.nav_sidebar_item.collapsed);

        // Enter main video mode: forces collapse and blocks toggling.
        controller.set_main_video_mode_enabled(true);
        assert!(controller.main_video_mode_enabled);
        assert!(controller.play_queue_main_video_mode_enabled);
        assert!(controller.prior_nav_sidebar_collapsed_state);
        assert!(controller.nav_sidebar_item.collapsed);
        assert!(!controller.can_collapse_subview(SplitViewPane::NavigationSidebar, false));
        assert!(controller.can_collapse_subview(SplitViewPane::NavigationSidebar, true));
        assert!(controller.can_collapse_subview(SplitViewPane::PlayQueueSidebar, false));

        controller.toggle_navigation_sidebar();
        assert!(controller.nav_sidebar_item.collapsed);

        // Exit main video mode: restores prior collapsed state (`true`).
        controller.set_main_video_mode_enabled(false);
        assert!(!controller.main_video_mode_enabled);
        assert!(!controller.play_queue_main_video_mode_enabled);
        assert!(controller.nav_sidebar_item.collapsed);

        // Toggle now expands the nav sidebar again.
        controller.toggle_navigation_sidebar();
        assert!(!controller.nav_sidebar_item.collapsed);
    }

    #[test]
    fn play_queue_visibility_and_resize_notification_sync_buttons() {
        let mut controller = VlcLibraryWindowSplitViewController::new(MacOsVersion::new(26, 0, 0));
        controller
            .view_did_load(Rect::new(0.0, 0.0, 1200.0, 800.0))
            .expect("viewDidLoad should succeed");

        assert!(controller.play_queue_visible());
        controller.toggle_play_queue_sidebar();
        assert!(!controller.play_queue_visible());

        controller.split_view_layout_changed();
        assert_eq!(controller.play_queue_toggle_state, ControlStateValue::Off);
        assert_eq!(
            controller.video_play_queue_button_state,
            ControlStateValue::Off
        );
        assert!(
            controller
                .library_presentation_view
                .as_ref()
                .expect("presentation view")
                .needs_layout
        );

        controller.set_play_queue_visible(true);
        controller.update_play_queue_buttons();
        assert_eq!(controller.play_queue_toggle_state, ControlStateValue::On);
        assert_eq!(
            controller.video_play_queue_button_state,
            ControlStateValue::On
        );
    }
}
