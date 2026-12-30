//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/macosx/library/VLCLibraryWindowSplitViewController.h`
//!
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Upstream author: Claudio Cambra `<developer@claudiocambra.com>`
//!
//! Licensed under GPL-2.0-or-later (upstream macOS interface module) /
//! LGPL-2.1-or-later (MediaStrike `vlc-rust` crate provenance).

#[allow(unused_imports)]
use crate::prelude::*;

/// Preferred thickness fraction for both the navigation and play queue sidebars
/// (`VLCSidebarPreferredThicknessFraction` in the macOS split view controller).
pub const VLC_SIDEBAR_PREFERRED_THICKNESS_FRACTION: f64 = 0.2;

/// Role of an arranged pane inside `VLCLibraryWindowSplitViewController`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SplitViewPaneRole {
    /// Leading navigation sidebar (`navSidebarViewController`).
    NavigationSidebar,
    /// Center library content pane (`libraryTargetView` / presentation view).
    LibraryContent,
    /// Trailing play queue sidebar (`playQueueSidebarViewController`).
    PlayQueueSidebar,
}

/// Pure-Rust descriptor representing an `NSSplitViewItem` managed by
/// `VLCLibraryWindowSplitViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitViewItemState {
    /// Logical role of this split view item.
    pub role: SplitViewPaneRole,
    /// Whether the split view item is currently collapsed (`isCollapsed`).
    pub collapsed: bool,
    /// Whether the split view item is allowed to collapse (`canCollapse`).
    pub can_collapse: bool,
    /// Preferred thickness fraction (`preferredThicknessFraction`).
    pub preferred_thickness_fraction: Option<f64>,
    /// Minimum thickness in points (`minimumThickness`).
    pub minimum_thickness: Option<f64>,
    /// Maximum thickness in points (`maximumThickness`).
    pub maximum_thickness: Option<f64>,
    /// Whether the item allows full-height sidebar layout (`allowsFullHeightLayout`).
    pub allows_full_height_layout: bool,
}

impl SplitViewItemState {
    /// Creates a new [`SplitViewItemState`] with default AppKit sidebar/content flags.
    pub const fn new(role: SplitViewPaneRole) -> Self {
        Self {
            role,
            collapsed: false,
            can_collapse: true,
            preferred_thickness_fraction: None,
            minimum_thickness: None,
            maximum_thickness: None,
            allows_full_height_layout: false,
        }
    }
}

/// Pure-Rust forward declaration stub-free representation of
/// `@class VLCLibraryWindowNavigationSidebarViewController`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryWindowNavigationSidebarViewController {
    /// Identifier of the associated navigation sidebar view.
    pub view_identifier: String,
    /// Currently selected segment index, if any.
    pub selected_segment_index: Option<usize>,
}

impl VlcLibraryWindowNavigationSidebarViewController {
    /// Creates a new [`VlcLibraryWindowNavigationSidebarViewController`].
    pub fn new() -> Self {
        Self {
            view_identifier: "VLCLibraryWindowNavigationSidebarView".to_owned(),
            selected_segment_index: None,
        }
    }
}

/// Pure-Rust trait mirroring the `@interface VLCLibraryWindowSplitViewController`
/// header contract (`NS_ASSUME_NONNULL_BEGIN`).
pub trait LibraryWindowSplitViewController {
    /// Readonly `@property (readonly) VLCLibraryWindowNavigationSidebarViewController *navSidebarViewController`.
    fn nav_sidebar_view_controller(&self) -> &VlcLibraryWindowNavigationSidebarViewController;

    /// Getter for `@property (nonatomic) BOOL playQueueVisible`.
    fn play_queue_visible(&self) -> bool;

    /// Setter for `@property (nonatomic) BOOL playQueueVisible`.
    fn set_play_queue_visible(&mut self, visible: bool);

    /// Getter for `@property (nonatomic) BOOL mainVideoModeEnabled`.
    fn main_video_mode_enabled(&self) -> bool;

    /// Setter for `@property (nonatomic) BOOL mainVideoModeEnabled`.
    fn set_main_video_mode_enabled(&mut self, enabled: bool);

    /// Getter for `@property (nonatomic) BOOL libraryContentUnderlapsNavigationSidebar`.
    fn library_content_underlaps_navigation_sidebar(&self) -> bool;

    /// Setter for `@property (nonatomic) BOOL libraryContentUnderlapsNavigationSidebar`.
    fn set_library_content_underlaps_navigation_sidebar(&mut self, underlaps: bool);

    /// Port of `- (IBAction)toggleNavigationSidebar:(id)sender`.
    fn toggle_navigation_sidebar(&mut self, sender: Option<&str>);

    /// Port of `- (IBAction)togglePlayQueueSidebar:(id)sender`.
    fn toggle_play_queue_sidebar(&mut self, sender: Option<&str>);
}

/// Pure-Rust port of `@interface VLCLibraryWindowSplitViewController : NSSplitViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryWindowSplitViewController {
    nav_sidebar_view_controller: VlcLibraryWindowNavigationSidebarViewController,
    nav_sidebar_item: SplitViewItemState,
    library_item: SplitViewItemState,
    play_queue_sidebar_item: SplitViewItemState,
    main_video_mode_enabled: bool,
    library_content_underlaps_navigation_sidebar: bool,
    prior_nav_sidebar_collapsed_state: bool,
    view_loaded: bool,
}

impl Default for VlcLibraryWindowSplitViewController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryWindowSplitViewController {
    /// Creates a new [`VlcLibraryWindowSplitViewController`] with upstream default
    /// split view items and layout flags.
    pub fn new() -> Self {
        let mut nav_sidebar_item = SplitViewItemState::new(SplitViewPaneRole::NavigationSidebar);
        nav_sidebar_item.preferred_thickness_fraction =
            Some(VLC_SIDEBAR_PREFERRED_THICKNESS_FRACTION);
        nav_sidebar_item.allows_full_height_layout = true;

        let mut library_item = SplitViewItemState::new(SplitViewPaneRole::LibraryContent);
        library_item.can_collapse = false;

        let mut play_queue_sidebar_item =
            SplitViewItemState::new(SplitViewPaneRole::PlayQueueSidebar);
        play_queue_sidebar_item.preferred_thickness_fraction =
            Some(VLC_SIDEBAR_PREFERRED_THICKNESS_FRACTION);
        play_queue_sidebar_item.can_collapse = true;

        Self {
            nav_sidebar_view_controller: VlcLibraryWindowNavigationSidebarViewController::new(),
            nav_sidebar_item,
            library_item,
            play_queue_sidebar_item,
            main_video_mode_enabled: false,
            library_content_underlaps_navigation_sidebar: false,
            prior_nav_sidebar_collapsed_state: false,
            view_loaded: false,
        }
    }

    /// Marks the controller's split view as loaded (`viewDidLoad`).
    pub fn view_did_load(&mut self) {
        self.view_loaded = true;
    }

    /// Returns whether `view_did_load` has been invoked.
    pub fn is_view_loaded(&self) -> bool {
        self.view_loaded
    }

    /// Returns a reference to the readonly navigation sidebar view controller.
    pub fn nav_sidebar_view_controller(&self) -> &VlcLibraryWindowNavigationSidebarViewController {
        &self.nav_sidebar_view_controller
    }

    /// Returns a mutable reference to the navigation sidebar view controller.
    pub fn nav_sidebar_view_controller_mut(
        &mut self,
    ) -> &mut VlcLibraryWindowNavigationSidebarViewController {
        &mut self.nav_sidebar_view_controller
    }

    /// Returns the navigation sidebar split item state.
    pub fn nav_sidebar_item(&self) -> &SplitViewItemState {
        &self.nav_sidebar_item
    }

    /// Returns the center library content split item state.
    pub fn library_item(&self) -> &SplitViewItemState {
        &self.library_item
    }

    /// Returns the play queue sidebar split item state.
    pub fn play_queue_sidebar_item(&self) -> &SplitViewItemState {
        &self.play_queue_sidebar_item
    }

    /// Returns whether the navigation sidebar is currently collapsed.
    pub fn is_nav_sidebar_collapsed(&self) -> bool {
        self.nav_sidebar_item.collapsed
    }

    /// Returns whether the play queue sidebar is visible (`!_playQueueSidebarItem.isCollapsed`).
    pub fn play_queue_visible(&self) -> bool {
        !self.play_queue_sidebar_item.collapsed
    }

    /// Sets play queue sidebar visibility (`_playQueueSidebarItem.animator.collapsed = !visible`).
    pub fn set_play_queue_visible(&mut self, visible: bool) {
        self.play_queue_sidebar_item.collapsed = !visible;
    }

    /// Returns whether main video mode is currently enabled.
    pub fn main_video_mode_enabled(&self) -> bool {
        self.main_video_mode_enabled
    }

    /// Enables or disables main video mode, preserving and restoring the
    /// navigation sidebar's prior collapsed state on exit.
    pub fn set_main_video_mode_enabled(&mut self, enabled: bool) {
        if self.main_video_mode_enabled == enabled {
            return;
        }
        if enabled {
            self.prior_nav_sidebar_collapsed_state = self.nav_sidebar_item.collapsed;
            self.nav_sidebar_item.collapsed = true;
        } else {
            self.nav_sidebar_item.collapsed = self.prior_nav_sidebar_collapsed_state;
        }
        self.main_video_mode_enabled = enabled;
    }

    /// Returns whether library content underlaps the navigation sidebar.
    pub fn library_content_underlaps_navigation_sidebar(&self) -> bool {
        self.library_content_underlaps_navigation_sidebar
    }

    /// Sets whether library content underlaps the navigation sidebar.
    pub fn set_library_content_underlaps_navigation_sidebar(&mut self, underlaps: bool) {
        self.library_content_underlaps_navigation_sidebar = underlaps;
    }

    /// Toggles the navigation sidebar when main video mode is not active.
    pub fn toggle_navigation_sidebar(&mut self, _sender: Option<&str>) {
        if !self.main_video_mode_enabled {
            self.nav_sidebar_item.collapsed = !self.nav_sidebar_item.collapsed;
        }
    }

    /// Toggles the play queue sidebar visibility.
    pub fn toggle_play_queue_sidebar(&mut self, _sender: Option<&str>) {
        let next_visible = !self.play_queue_visible();
        self.set_play_queue_visible(next_visible);
    }

    /// Mirrors `splitView:canCollapseSubview:` for the three managed panes.
    pub fn can_collapse_pane(&self, role: SplitViewPaneRole) -> bool {
        match role {
            SplitViewPaneRole::NavigationSidebar => !self.main_video_mode_enabled,
            SplitViewPaneRole::LibraryContent => self.library_item.can_collapse,
            SplitViewPaneRole::PlayQueueSidebar => self.play_queue_sidebar_item.can_collapse,
        }
    }

    /// Validates and sets the preferred thickness fraction for a sidebar pane.
    pub fn set_sidebar_thickness_fraction(
        &mut self,
        role: SplitViewPaneRole,
        fraction: f64,
    ) -> VlcResult<()> {
        if !fraction.is_finite() || fraction <= 0.0 || fraction >= 1.0 {
            return Err(VlcError::InvalidArg(format!(
                "sidebar thickness fraction must be in (0.0, 1.0), got {fraction}"
            )));
        }
        match role {
            SplitViewPaneRole::NavigationSidebar => {
                self.nav_sidebar_item.preferred_thickness_fraction = Some(fraction);
                Ok(())
            }
            SplitViewPaneRole::PlayQueueSidebar => {
                self.play_queue_sidebar_item.preferred_thickness_fraction = Some(fraction);
                Ok(())
            }
            SplitViewPaneRole::LibraryContent => Err(VlcError::InvalidArg(
                "library content pane does not use a sidebar thickness fraction".to_owned(),
            )),
        }
    }
}

impl LibraryWindowSplitViewController for VlcLibraryWindowSplitViewController {
    fn nav_sidebar_view_controller(&self) -> &VlcLibraryWindowNavigationSidebarViewController {
        VlcLibraryWindowSplitViewController::nav_sidebar_view_controller(self)
    }

    fn play_queue_visible(&self) -> bool {
        VlcLibraryWindowSplitViewController::play_queue_visible(self)
    }

    fn set_play_queue_visible(&mut self, visible: bool) {
        VlcLibraryWindowSplitViewController::set_play_queue_visible(self, visible);
    }

    fn main_video_mode_enabled(&self) -> bool {
        VlcLibraryWindowSplitViewController::main_video_mode_enabled(self)
    }

    fn set_main_video_mode_enabled(&mut self, enabled: bool) {
        VlcLibraryWindowSplitViewController::set_main_video_mode_enabled(self, enabled);
    }

    fn library_content_underlaps_navigation_sidebar(&self) -> bool {
        VlcLibraryWindowSplitViewController::library_content_underlaps_navigation_sidebar(self)
    }

    fn set_library_content_underlaps_navigation_sidebar(&mut self, underlaps: bool) {
        VlcLibraryWindowSplitViewController::set_library_content_underlaps_navigation_sidebar(
            self, underlaps,
        );
    }

    fn toggle_navigation_sidebar(&mut self, sender: Option<&str>) {
        VlcLibraryWindowSplitViewController::toggle_navigation_sidebar(self, sender);
    }

    fn toggle_play_queue_sidebar(&mut self, sender: Option<&str>) {
        VlcLibraryWindowSplitViewController::toggle_play_queue_sidebar(self, sender);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_initialization_matches_header_contract() {
        let controller = VlcLibraryWindowSplitViewController::new();
        assert!(!controller.is_view_loaded());
        assert!(controller.play_queue_visible());
        assert!(!controller.main_video_mode_enabled());
        assert!(!controller.library_content_underlaps_navigation_sidebar());
        assert!(!controller.is_nav_sidebar_collapsed());
        assert_eq!(
            controller.nav_sidebar_item().preferred_thickness_fraction,
            Some(VLC_SIDEBAR_PREFERRED_THICKNESS_FRACTION)
        );
        assert_eq!(
            controller.play_queue_sidebar_item().preferred_thickness_fraction,
            Some(VLC_SIDEBAR_PREFERRED_THICKNESS_FRACTION)
        );
        assert_eq!(
            controller.nav_sidebar_view_controller().view_identifier,
            "VLCLibraryWindowNavigationSidebarView"
        );
    }

    #[test]
    fn toggle_play_queue_and_underlap_properties_update_state() {
        let mut controller = VlcLibraryWindowSplitViewController::new();
        let iface: &mut dyn LibraryWindowSplitViewController = &mut controller;

        assert!(iface.play_queue_visible());
        iface.toggle_play_queue_sidebar(Some("toolbarButton"));
        assert!(!iface.play_queue_visible());

        iface.set_play_queue_visible(true);
        assert!(iface.play_queue_visible());

        iface.set_library_content_underlaps_navigation_sidebar(true);
        assert!(iface.library_content_underlaps_navigation_sidebar());
    }

    #[test]
    fn main_video_mode_collapses_and_restores_navigation_sidebar() {
        let mut controller = VlcLibraryWindowSplitViewController::new();

        // Start with navigation sidebar collapsed manually.
        controller.toggle_navigation_sidebar(None);
        assert!(controller.is_nav_sidebar_collapsed());

        // Entering main video mode forces collapse and blocks toggling.
        controller.set_main_video_mode_enabled(true);
        assert!(controller.main_video_mode_enabled());
        assert!(controller.is_nav_sidebar_collapsed());
        assert!(!controller.can_collapse_pane(SplitViewPaneRole::NavigationSidebar));

        controller.toggle_navigation_sidebar(None);
        assert!(controller.is_nav_sidebar_collapsed());

        // Leaving main video mode restores prior collapsed state (collapsed == true).
        controller.set_main_video_mode_enabled(false);
        assert!(!controller.main_video_mode_enabled());
        assert!(controller.is_nav_sidebar_collapsed());
        assert!(controller.can_collapse_pane(SplitViewPaneRole::NavigationSidebar));

        // Expand, enter main video mode, then leave: should restore expanded state.
        controller.toggle_navigation_sidebar(None);
        assert!(!controller.is_nav_sidebar_collapsed());
        controller.set_main_video_mode_enabled(true);
        assert!(controller.is_nav_sidebar_collapsed());
        controller.set_main_video_mode_enabled(false);
        assert!(!controller.is_nav_sidebar_collapsed());
    }

    #[test]
    fn thickness_fraction_validation_rejects_out_of_range_values() {
        let mut controller = VlcLibraryWindowSplitViewController::new();
        assert!(controller
            .set_sidebar_thickness_fraction(SplitViewPaneRole::NavigationSidebar, 0.25)
            .is_ok());
        assert_eq!(
            controller.nav_sidebar_item().preferred_thickness_fraction,
            Some(0.25)
        );

        assert!(matches!(
            controller.set_sidebar_thickness_fraction(SplitViewPaneRole::PlayQueueSidebar, 0.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            controller.set_sidebar_thickness_fraction(SplitViewPaneRole::PlayQueueSidebar, 1.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            controller
                .set_sidebar_thickness_fraction(SplitViewPaneRole::LibraryContent, 0.5),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
