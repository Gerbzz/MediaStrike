//! Pure-Rust port of `modules/gui/macosx/library/search-library/VLCLibrarySearchOverviewController.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/search-library/VLCLibrarySearchOverviewController.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra `<developer@claudiocambra.com>`
//! - License: GPL-2.0-or-later (compatible with upstream VLC macOS interface module)
//!
//! Declares the `VLCLibrarySearchOverviewController` segment controller interface,
//! capability traits (`LibraryDynamicToolbarFlagsCapable`, `LibraryDynamicViewModeCapable`),
//! and scoped search overlay lifecycle contracts.

use std::fmt;

use crate::prelude::*;

/// Toolbar item visibility flags mirrored from `VLCLibraryWindowToolbarDisplayFlags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct LibraryWindowToolbarDisplayFlags(u32);

impl LibraryWindowToolbarDisplayFlags {
    pub const NONE: Self = Self(0);
    pub const NAVIGATION_BUTTONS: Self = Self(1 << 0);
    pub const TOGGLE_VIEW_MODE_SEGMENT_BUTTON: Self = Self(1 << 1);
    pub const SORT_ORDER_BUTTON: Self = Self(1 << 2);
    pub const LIBRARY_SEARCH_BAR: Self = Self(1 << 3);
    pub const CLEAR_HISTORY_BUTTON: Self = Self(1 << 4);
    pub const BACK_BUTTON: Self = Self(1 << 5);

    /// Creates flags from raw bitmask bits.
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Returns the underlying bitmask.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if all bits in `other` are set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Returns the bitwise union of two flag sets.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Inserts all flags from `other` into `self`.
    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    /// Removes all flags from `other` out of `self`.
    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }
}

/// View-mode segment selection mirrored from `VLCLibraryViewModeSegment`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum LibraryViewModeSegment {
    #[default]
    SmallestSentinel = -1,
    Grid = 0,
    List = 1,
    LargestSentinel = 2,
}

impl LibraryViewModeSegment {
    /// Returns `true` if the segment represents a concrete display mode (`Grid` or `List`).
    pub const fn is_valid_mode(self) -> bool {
        matches!(self, Self::Grid | Self::List)
    }
}

/// Capability for segment view controllers whose toolbar item visibility depends
/// on transient UI state (mirrored from `VLCLibraryDynamicToolbarFlagsCapable`).
pub trait LibraryDynamicToolbarFlagsCapable {
    fn toolbar_display_flags(&self) -> LibraryWindowToolbarDisplayFlags;
}

/// Capability for segment view controllers whose view mode depends on transient
/// UI state (mirrored from `VLCLibraryDynamicViewModeCapable`).
pub trait LibraryDynamicViewModeCapable {
    fn view_mode(&self) -> LibraryViewModeSegment;
    fn set_view_mode(&mut self, view_mode: LibraryViewModeSegment);
}

/// Subclass hook contract documented in `VLCLibrarySearchOverviewController.h`:
/// subclasses supply the overview content and may provide a scoped search controller.
pub trait LibrarySearchOverviewSubclass: fmt::Debug {
    /// Presents the underlying segment overview content when no search query is active.
    fn present_overview_content(&mut self) -> VlcResult<()>;

    /// Constructs a new scoped `LibrarySearchViewController`.
    fn new_search_view_controller(&self, scope_name: &str) -> LibrarySearchViewController {
        LibrarySearchViewController::new(scope_name)
    }
}

/// Forward-declared `@class VLCLibrarySearchViewController` representation managing
/// the scoped search overlay presentation state and current search query.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibrarySearchViewController {
    scope_name: String,
    presented_in_container: bool,
    active_query: String,
    presentation_count: usize,
}

impl LibrarySearchViewController {
    /// Creates a new search view controller bound to an optional scope label.
    pub fn new(scope_name: impl Into<String>) -> Self {
        Self {
            scope_name: scope_name.into(),
            presented_in_container: false,
            active_query: String::new(),
            presentation_count: 0,
        }
    }

    /// Returns the scope name associated with this search controller.
    pub fn scope_name(&self) -> &str {
        &self.scope_name
    }

    /// Returns `true` if the search controller is currently presented in a target container.
    pub fn is_presented(&self) -> bool {
        self.presented_in_container
    }

    /// Returns the most recently executed search query string.
    pub fn active_query(&self) -> &str {
        &self.active_query
    }

    /// Returns how many times `present_in_container` has been invoked.
    pub fn presentation_count(&self) -> usize {
        self.presentation_count
    }

    /// Presents the search overlay in the host target container.
    pub fn present_in_container(&mut self) {
        self.presented_in_container = true;
        self.presentation_count = self.presentation_count.saturating_add(1);
    }

    /// Dismisses the search overlay from the host target container.
    pub fn dismiss_from_container(&mut self) {
        self.presented_in_container = false;
    }

    /// Executes a search for `query`.
    pub fn search_for_string(&mut self, query: impl Into<String>) {
        self.active_query = query.into();
    }
}

/// Summary of state changes produced by `present_overview`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OverviewPresentationOutcome {
    pub is_showing_search_overlay: bool,
    pub overlay_state_changed: bool,
    pub underlaps_navigation_sidebar: bool,
}

/// Pure-Rust representation of `VLCLibrarySearchOverviewController`.
///
/// Coordinates switching between a subclass-supplied overview content view and
/// an active `LibrarySearchViewController` overlay based on the search query,
/// while dynamically reporting toolbar flags and view mode capability state.
#[derive(Debug)]
pub struct VlcLibrarySearchOverviewController {
    connected: bool,
    is_showing_search_overlay: bool,
    embedded_video_playback_active: bool,
    is_active_segment_controller: bool,
    library_content_underlaps_navigation_sidebar: bool,
    search_field_query: String,
    persistent_search_view_mode: LibraryViewModeSegment,
    scope_name: String,
    search_view_controller: Option<LibrarySearchViewController>,
    subclass: Option<Box<dyn LibrarySearchOverviewSubclass>>,
}

/// Objective-C name alias matching `VLCLibrarySearchOverviewController`.
#[allow(non_camel_case_types)]
pub type VLCLibrarySearchOverviewController = VlcLibrarySearchOverviewController;

impl Default for VlcLibrarySearchOverviewController {
    fn default() -> Self {
        Self::new("library")
    }
}

impl VlcLibrarySearchOverviewController {
    /// Creates a new `VlcLibrarySearchOverviewController` without a subclass content provider.
    pub fn new(scope_name: impl Into<String>) -> Self {
        Self {
            connected: false,
            is_showing_search_overlay: false,
            embedded_video_playback_active: false,
            is_active_segment_controller: true,
            library_content_underlaps_navigation_sidebar: true,
            search_field_query: String::new(),
            persistent_search_view_mode: LibraryViewModeSegment::Grid,
            scope_name: scope_name.into(),
            search_view_controller: None,
            subclass: None,
        }
    }

    /// Creates a new controller with a concrete subclass implementation.
    pub fn with_subclass(
        scope_name: impl Into<String>,
        subclass: Box<dyn LibrarySearchOverviewSubclass>,
    ) -> Self {
        let mut controller = Self::new(scope_name);
        controller.subclass = Some(subclass);
        controller
    }

    /// Installs or replaces the subclass content provider.
    pub fn set_subclass(&mut self, subclass: Box<dyn LibrarySearchOverviewSubclass>) {
        self.subclass = Some(subclass);
    }

    /// Mirrors `@property (readonly) BOOL connected` from
    /// `VLCLibraryAbstractMediaLibrarySegmentViewController`.
    pub fn connected(&self) -> bool {
        self.connected
    }

    /// Mirrors `- (void)connect`.
    pub fn connect(&mut self) {
        self.connected = true;
    }

    /// Mirrors `- (void)disconnect`: disconnects model observers and dismisses any active search.
    pub fn disconnect(&mut self) {
        self.connected = false;
        self.dismiss_search();
    }

    /// Mirrors `@property (readonly) BOOL isShowingSearchOverlay`.
    pub fn is_showing_search_overlay(&self) -> bool {
        self.is_showing_search_overlay
    }

    /// Returns whether the sidebar underlap flag is currently enabled.
    pub fn library_content_underlaps_navigation_sidebar(&self) -> bool {
        self.library_content_underlaps_navigation_sidebar
    }

    /// Updates whether the sidebar underlap flag is enabled.
    pub fn set_library_content_underlaps_navigation_sidebar(&mut self, underlaps: bool) {
        self.library_content_underlaps_navigation_sidebar = underlaps;
    }

    /// Updates whether this controller is currently the active segment controller.
    pub fn set_active_segment_controller(&mut self, active: bool) {
        self.is_active_segment_controller = active;
    }

    /// Updates whether embedded video playback is currently active.
    pub fn set_embedded_video_playback_active(&mut self, active: bool) {
        self.embedded_video_playback_active = active;
    }

    /// Sets the current search field text without triggering presentation.
    pub fn set_search_query(&mut self, query: impl Into<String>) {
        self.search_field_query = query.into();
    }

    /// Returns the current search field text.
    pub fn search_query(&self) -> &str {
        &self.search_field_query
    }

    /// Returns a reference to the lazily created search view controller, if any.
    pub fn search_view_controller(&self) -> Option<&LibrarySearchViewController> {
        self.search_view_controller.as_ref()
    }

    /// Mirrors `librarySearchFieldDidChange:`: ignores notifications unless this
    /// controller is the active segment controller and embedded video playback is inactive.
    pub fn library_search_field_did_change(
        &mut self,
        new_query: impl Into<String>,
    ) -> VlcResult<Option<OverviewPresentationOutcome>> {
        if !self.is_active_segment_controller || self.embedded_video_playback_active {
            return Ok(None);
        }
        self.search_field_query = new_query.into();
        self.present_overview().map(Some)
    }

    /// Mirrors `- (void)presentOverview`.
    ///
    /// When `search_field_query` is non-empty, lazily creates the scoped
    /// `LibrarySearchViewController`, disables navigation sidebar underlap,
    /// presents the search overlay, and dispatches the query. Otherwise,
    /// dismisses the search overlay and delegates to `present_overview_content`.
    pub fn present_overview(&mut self) -> VlcResult<OverviewPresentationOutcome> {
        let was_showing_search = self.is_showing_search_overlay;

        if !self.search_field_query.is_empty() {
            if self.search_view_controller.is_none() {
                self.search_view_controller = Some(self.new_search_view_controller());
            }
            self.library_content_underlaps_navigation_sidebar = false;
            let query = self.search_field_query.clone();
            if let Some(search_vc) = self.search_view_controller.as_mut() {
                search_vc.present_in_container();
                search_vc.search_for_string(query);
            }
            self.is_showing_search_overlay = true;
        } else {
            self.dismiss_search();
            self.present_overview_content()?;
        }

        Ok(OverviewPresentationOutcome {
            is_showing_search_overlay: self.is_showing_search_overlay,
            overlay_state_changed: was_showing_search != self.is_showing_search_overlay,
            underlaps_navigation_sidebar: self.library_content_underlaps_navigation_sidebar,
        })
    }

    /// Mirrors `- (void)dismissSearch`.
    pub fn dismiss_search(&mut self) {
        if let Some(search_vc) = self.search_view_controller.as_mut() {
            search_vc.dismiss_from_container();
        }
        self.is_showing_search_overlay = false;
    }

    /// Mirrors `- (void)presentOverviewContent` (subclass responsibility).
    ///
    /// Returns `VlcError::Unsupported` if no subclass provider was installed,
    /// corresponding to Objective-C's `doesNotRecognizeSelector:`.
    pub fn present_overview_content(&mut self) -> VlcResult<()> {
        match self.subclass.as_mut() {
            Some(subclass) => subclass.present_overview_content(),
            None => Err(VlcError::Unsupported(
                "present_overview_content must be implemented by a subclass".to_owned(),
            )),
        }
    }

    /// Mirrors `- (VLCLibrarySearchViewController *)newSearchViewController`.
    pub fn new_search_view_controller(&self) -> LibrarySearchViewController {
        match self.subclass.as_ref() {
            Some(subclass) => subclass.new_search_view_controller(&self.scope_name),
            None => LibrarySearchViewController::new(&self.scope_name),
        }
    }
}

impl Drop for VlcLibrarySearchOverviewController {
    fn drop(&mut self) {
        if let Some(search_vc) = self.search_view_controller.as_mut() {
            search_vc.dismiss_from_container();
        }
    }
}

impl LibraryDynamicToolbarFlagsCapable for VlcLibrarySearchOverviewController {
    fn toolbar_display_flags(&self) -> LibraryWindowToolbarDisplayFlags {
        let mut flags = LibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR;
        if self.is_showing_search_overlay {
            flags.insert(LibraryWindowToolbarDisplayFlags::TOGGLE_VIEW_MODE_SEGMENT_BUTTON);
        }
        flags
    }
}

impl LibraryDynamicViewModeCapable for VlcLibrarySearchOverviewController {
    fn view_mode(&self) -> LibraryViewModeSegment {
        if self.is_showing_search_overlay {
            self.persistent_search_view_mode
        } else {
            LibraryViewModeSegment::SmallestSentinel
        }
    }

    fn set_view_mode(&mut self, view_mode: LibraryViewModeSegment) {
        if self.is_showing_search_overlay {
            self.persistent_search_view_mode = view_mode;
            if let Some(search_vc) = self.search_view_controller.as_mut() {
                search_vc.present_in_container();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Debug, Default)]
    struct MockOverviewSubclass {
        present_calls: Arc<Mutex<usize>>,
        custom_scope_suffix: &'static str,
    }

    impl LibrarySearchOverviewSubclass for MockOverviewSubclass {
        fn present_overview_content(&mut self) -> VlcResult<()> {
            if let Ok(mut guard) = self.present_calls.lock() {
                *guard += 1;
            }
            Ok(())
        }

        fn new_search_view_controller(&self, scope_name: &str) -> LibrarySearchViewController {
            LibrarySearchViewController::new(format!("{scope_name}{}", self.custom_scope_suffix))
        }
    }

    #[test]
    fn base_present_overview_content_requires_subclass() {
        let mut controller = VLCLibrarySearchOverviewController::new("home");
        let err = controller.present_overview_content().unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
        assert!(!controller.is_showing_search_overlay());
    }

    #[test]
    fn search_overlay_lifecycle_updates_toolbar_and_view_mode() {
        let present_calls = Arc::new(Mutex::new(0));
        let subclass = Box::new(MockOverviewSubclass {
            present_calls: Arc::clone(&present_calls),
            custom_scope_suffix: ":scoped",
        });
        let mut controller = VlcLibrarySearchOverviewController::with_subclass("music", subclass);
        controller.connect();
        assert!(controller.connected());

        // Initially not showing overlay: only search bar flag, sentinel view mode.
        assert_eq!(
            controller.toolbar_display_flags(),
            LibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR
        );
        assert_eq!(controller.view_mode(), LibraryViewModeSegment::SmallestSentinel);

        // Non-empty query activates overlay, disables underlap, and exposes view mode toggle.
        let outcome = controller
            .library_search_field_did_change("beethoven")
            .expect("search update should succeed")
            .expect("active controller should process search change");
        assert!(outcome.is_showing_search_overlay);
        assert!(outcome.overlay_state_changed);
        assert!(!outcome.underlaps_navigation_sidebar);
        assert!(controller.is_showing_search_overlay());

        let search_vc = controller.search_view_controller().expect("lazily created");
        assert!(search_vc.is_presented());
        assert_eq!(search_vc.scope_name(), "music:scoped");
        assert_eq!(search_vc.active_query(), "beethoven");
        assert_eq!(search_vc.presentation_count(), 1);

        let expected_flags = LibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR
            .union(LibraryWindowToolbarDisplayFlags::TOGGLE_VIEW_MODE_SEGMENT_BUTTON);
        assert_eq!(controller.toolbar_display_flags(), expected_flags);

        // Setting view mode while overlay is active persists and re-presents search container.
        controller.set_view_mode(LibraryViewModeSegment::List);
        assert_eq!(controller.view_mode(), LibraryViewModeSegment::List);
        assert_eq!(controller.search_view_controller().unwrap().presentation_count(), 2);

        // Clearing query dismisses search and invokes subclass overview content.
        let clear_outcome = controller
            .library_search_field_did_change("")
            .expect("clear query should succeed")
            .expect("active controller should process clear");
        assert!(!clear_outcome.is_showing_search_overlay);
        assert!(clear_outcome.overlay_state_changed);
        assert!(!controller.is_showing_search_overlay());
        assert!(!controller.search_view_controller().unwrap().is_presented());
        assert_eq!(*present_calls.lock().unwrap(), 1);
    }

    #[test]
    fn inactive_or_embedded_video_ignores_search_notifications_and_disconnect_dismisses() {
        let present_calls = Arc::new(Mutex::new(0));
        let subclass = Box::new(MockOverviewSubclass {
            present_calls: Arc::clone(&present_calls),
            custom_scope_suffix: "",
        });
        let mut controller = VlcLibrarySearchOverviewController::with_subclass("video", subclass);

        controller.set_embedded_video_playback_active(true);
        assert_eq!(controller.library_search_field_did_change("test").unwrap(), None);
        assert!(!controller.is_showing_search_overlay());

        controller.set_embedded_video_playback_active(false);
        controller.set_active_segment_controller(false);
        assert_eq!(controller.library_search_field_did_change("test").unwrap(), None);

        controller.set_active_segment_controller(true);
        controller.connect();
        controller.library_search_field_did_change("jazz").unwrap();
        assert!(controller.is_showing_search_overlay());

        controller.disconnect();
        assert!(!controller.connected());
        assert!(!controller.is_showing_search_overlay());
        assert!(!controller.search_view_controller().unwrap().is_presented());
    }

    #[test]
    fn toolbar_flags_bit_operations() {
        let mut flags = LibraryWindowToolbarDisplayFlags::NONE;
        flags.insert(LibraryWindowToolbarDisplayFlags::NAVIGATION_BUTTONS);
        flags.insert(LibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR);
        assert!(flags.contains(LibraryWindowToolbarDisplayFlags::NAVIGATION_BUTTONS));
        assert!(flags.contains(LibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR));
        assert!(!flags.contains(LibraryWindowToolbarDisplayFlags::SORT_ORDER_BUTTON));

        flags.remove(LibraryWindowToolbarDisplayFlags::NAVIGATION_BUTTONS);
        assert!(!flags.contains(LibraryWindowToolbarDisplayFlags::NAVIGATION_BUTTONS));
        assert_eq!(flags, LibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR);
    }
}
