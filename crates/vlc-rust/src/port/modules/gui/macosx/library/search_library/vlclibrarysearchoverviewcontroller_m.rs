//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/search-library/VLCLibrarySearchOverviewController.m`.
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Upstream license: GNU General Public License as published by the Free Software Foundation,
//! either version 2 of the License, or (at your option) any later version (GPL-2.0-or-later).

use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};

use crate::prelude::*;

/// Notification name observed in `initWithLibraryWindow:` (`NSControlTextDidChangeNotification`).
pub const NS_CONTROL_TEXT_DID_CHANGE_NOTIFICATION: &str = "NSControlTextDidChangeNotification";

/// View mode segments matching `VLCLibraryViewModeSegment` in `VLCLibraryWindow.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(isize)]
pub enum VlcLibraryViewModeSegment {
    #[default]
    SmallestSentinel = -1,
    Grid = 0,
    List = 1,
    LargestSentinel = 2,
}

/// Toolbar display option flags matching `VLCLibraryWindowToolbarDisplayFlags`
/// in `VLCLibraryWindowToolbarDelegate.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcLibraryWindowToolbarDisplayFlags(u64);

impl VlcLibraryWindowToolbarDisplayFlags {
    pub const NONE: Self = Self(0);
    pub const NAVIGATION_BUTTONS: Self = Self(1 << 0);
    pub const TOGGLE_VIEW_MODE_SEGMENT_BUTTON: Self = Self(1 << 1);
    pub const SORT_ORDER_BUTTON: Self = Self(1 << 2);
    pub const LIBRARY_SEARCH_BAR: Self = Self(1 << 3);
    pub const CLEAR_HISTORY_BUTTON: Self = Self(1 << 4);
    pub const BACK_BUTTON: Self = Self(1 << 5);

    pub const fn from_bits(bits: u64) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u64 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }
}

impl BitOr for VlcLibraryWindowToolbarDisplayFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for VlcLibraryWindowToolbarDisplayFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for VlcLibraryWindowToolbarDisplayFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for VlcLibraryWindowToolbarDisplayFlags {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

/// Rust equivalent of `@protocol VLCLibraryDynamicToolbarFlagsCapable`.
pub trait VlcLibraryDynamicToolbarFlagsCapable {
    fn toolbar_display_flags(&self) -> VlcLibraryWindowToolbarDisplayFlags;
}

/// Rust equivalent of `@protocol VLCLibraryDynamicViewModeCapable`.
pub trait VlcLibraryDynamicViewModeCapable {
    fn view_mode(&self) -> VlcLibraryViewModeSegment;
    fn set_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment);
}

/// Interface representing `VLCLibrarySearchViewController` operations driven by
/// `VLCLibrarySearchOverviewController`.
pub trait VlcLibrarySearchView {
    fn present_in_container(&mut self, container_view_id: usize);
    fn dismiss_from_container(&mut self);
    fn search_for_string(&mut self, search_string: &str);
}

/// Subclass hook protocol for `VLCLibrarySearchOverviewController`.
///
/// Mirrors `-presentOverviewContent` and `-newSearchViewController` from
/// `VLCLibrarySearchOverviewController.h`.
pub trait VlcLibrarySearchOverviewDelegate<S: VlcLibrarySearchView> {
    /// Creates a new `VLCLibrarySearchViewController` bound to `library_window_id`.
    fn new_search_view_controller(&mut self, library_window_id: usize) -> S;

    /// Subclasses supply the overview content when the search field is empty.
    /// The base implementation raises `doesNotRecognizeSelector:_cmd` upstream,
    /// represented here as `Err(VlcError::Unsupported(...))`.
    fn present_overview_content(&mut self) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "VLCLibrarySearchOverviewController::present_overview_content must be implemented by a subclass"
                .to_string(),
        ))
    }
}

/// Host environment representing `VLCLibraryWindow`, its split view controller,
/// persistent preferences (`VLCLibraryWindowPersistentPreferences`), and superclass
/// media library segment disconnect hook.
pub trait VlcLibrarySearchOverviewHost {
    fn library_window_id(&self) -> usize;
    fn library_target_view_id(&self) -> usize;
    fn is_active_segment_controller(&self, controller_id: usize) -> bool;
    fn embedded_video_playback_active(&self) -> bool;
    fn search_field_string(&self) -> &str;
    fn matches_search_field_or_editor(&self, notification_object_id: usize) -> bool;
    fn set_library_content_underlaps_navigation_sidebar(&mut self, underlaps: bool);
    fn update_grid_vs_list_view_mode_segmented_control(&mut self);
    fn update_toolbar_display_flags(&mut self);
    fn search_library_view_mode(&self) -> VlcLibraryViewModeSegment;
    fn set_search_library_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment);
    fn super_disconnect(&mut self);
}

/// Pure-Rust port of `VLCLibrarySearchOverviewController`.
///
/// Manages an optional search overlay (`VLCLibrarySearchViewController`) on top of a
/// subclass-provided overview, dynamically adjusting toolbar display flags and view mode
/// when a non-empty search query is active.
#[derive(Debug)]
pub struct VlcLibrarySearchOverviewController<S: VlcLibrarySearchView> {
    controller_id: usize,
    library_window_id: usize,
    observed_notifications: Vec<&'static str>,
    search_view_controller: Option<S>,
    is_showing_search_overlay: bool,
}

impl<S: VlcLibrarySearchView> VlcLibrarySearchOverviewController<S> {
    /// Mirrors `- (instancetype)initWithLibraryWindow:(VLCLibraryWindow *)libraryWindow`.
    pub fn init_with_library_window(controller_id: usize, library_window_id: usize) -> Self {
        Self {
            controller_id,
            library_window_id,
            observed_notifications: vec![NS_CONTROL_TEXT_DID_CHANGE_NOTIFICATION],
            search_view_controller: None,
            is_showing_search_overlay: false,
        }
    }

    pub fn controller_id(&self) -> usize {
        self.controller_id
    }

    pub fn library_window_id(&self) -> usize {
        self.library_window_id
    }

    pub fn observed_notifications(&self) -> &[&'static str] {
        &self.observed_notifications
    }

    pub fn is_showing_search_overlay(&self) -> bool {
        self.is_showing_search_overlay
    }

    pub fn search_view_controller(&self) -> Option<&S> {
        self.search_view_controller.as_ref()
    }

    pub fn search_view_controller_mut(&mut self) -> Option<&mut S> {
        self.search_view_controller.as_mut()
    }

    /// Mirrors `- (VLCLibrarySearchViewController *)newSearchViewController`.
    pub fn new_search_view_controller<D: VlcLibrarySearchOverviewDelegate<S>>(
        &self,
        delegate: &mut D,
    ) -> S {
        delegate.new_search_view_controller(self.library_window_id)
    }

    /// Mirrors `- (void)librarySearchFieldDidChange:(NSNotification *)notification`.
    pub fn library_search_field_did_change<
        H: VlcLibrarySearchOverviewHost,
        D: VlcLibrarySearchOverviewDelegate<S>,
    >(
        &mut self,
        notification_object_id: usize,
        host: &mut H,
        delegate: &mut D,
    ) -> VlcResult<()> {
        if !host.is_active_segment_controller(self.controller_id)
            || host.embedded_video_playback_active()
        {
            return Ok(());
        }

        if host.matches_search_field_or_editor(notification_object_id) {
            self.present_overview(host, delegate)?;
        }

        Ok(())
    }

    /// Mirrors `- (void)presentOverview`.
    pub fn present_overview<
        H: VlcLibrarySearchOverviewHost,
        D: VlcLibrarySearchOverviewDelegate<S>,
    >(
        &mut self,
        host: &mut H,
        delegate: &mut D,
    ) -> VlcResult<()> {
        let query = host.search_field_string().to_owned();
        let was_showing_search = self.is_showing_search_overlay;

        if !query.is_empty() {
            if self.search_view_controller.is_none() {
                let search_vc = self.new_search_view_controller(delegate);
                self.search_view_controller = Some(search_vc);
            }
            host.set_library_content_underlaps_navigation_sidebar(false);
            let target_view_id = host.library_target_view_id();
            if let Some(search_vc) = self.search_view_controller.as_mut() {
                search_vc.present_in_container(target_view_id);
                self.is_showing_search_overlay = true;
                search_vc.search_for_string(&query);
            }
        } else {
            self.dismiss_search();
            self.present_overview_content(delegate)?;
        }

        if was_showing_search != self.is_showing_search_overlay {
            host.update_grid_vs_list_view_mode_segmented_control();
            host.update_toolbar_display_flags();
        }

        Ok(())
    }

    /// Mirrors `- (void)presentOverviewContent`.
    pub fn present_overview_content<D: VlcLibrarySearchOverviewDelegate<S>>(
        &mut self,
        delegate: &mut D,
    ) -> VlcResult<()> {
        delegate.present_overview_content()
    }

    /// Mirrors `- (void)dismissSearch`.
    pub fn dismiss_search(&mut self) {
        if let Some(search_vc) = self.search_view_controller.as_mut() {
            search_vc.dismiss_from_container();
        }
        self.is_showing_search_overlay = false;
    }

    /// Mirrors `- (void)disconnect`.
    pub fn disconnect<H: VlcLibrarySearchOverviewHost>(&mut self, host: &mut H) {
        host.super_disconnect();
        self.dismiss_search();
    }

    /// Mirrors `- (VLCLibraryWindowToolbarDisplayFlags)toolbarDisplayFlags`.
    pub fn toolbar_display_flags(&self) -> VlcLibraryWindowToolbarDisplayFlags {
        let mut flags = VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR;
        if self.is_showing_search_overlay {
            flags |= VlcLibraryWindowToolbarDisplayFlags::TOGGLE_VIEW_MODE_SEGMENT_BUTTON;
        }
        flags
    }

    /// Mirrors `- (VLCLibraryViewModeSegment)viewMode`.
    pub fn view_mode<H: VlcLibrarySearchOverviewHost>(
        &self,
        host: &H,
    ) -> VlcLibraryViewModeSegment {
        if self.is_showing_search_overlay {
            host.search_library_view_mode()
        } else {
            VlcLibraryViewModeSegment::SmallestSentinel
        }
    }

    /// Mirrors `- (void)setViewMode:(VLCLibraryViewModeSegment)viewMode`.
    pub fn set_view_mode<H: VlcLibrarySearchOverviewHost>(
        &mut self,
        view_mode: VlcLibraryViewModeSegment,
        host: &mut H,
    ) {
        if self.is_showing_search_overlay {
            host.set_search_library_view_mode(view_mode);
            let target_view_id = host.library_target_view_id();
            if let Some(search_vc) = self.search_view_controller.as_mut() {
                search_vc.present_in_container(target_view_id);
            }
        }
    }
}

impl<S: VlcLibrarySearchView> Drop for VlcLibrarySearchOverviewController<S> {
    /// Mirrors `- (void)dealloc`.
    fn drop(&mut self) {
        if let Some(search_vc) = self.search_view_controller.as_mut() {
            search_vc.dismiss_from_container();
        }
    }
}

impl<S: VlcLibrarySearchView> VlcLibraryDynamicToolbarFlagsCapable
    for VlcLibrarySearchOverviewController<S>
{
    fn toolbar_display_flags(&self) -> VlcLibraryWindowToolbarDisplayFlags {
        VlcLibrarySearchOverviewController::toolbar_display_flags(self)
    }
}

/// Default in-memory `VLCLibrarySearchViewController` state tracker useful for
/// standalone hosts and unit verification.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcLibrarySearchViewState {
    pub library_window_id: usize,
    pub presented_container_id: Option<usize>,
    pub present_count: usize,
    pub dismiss_count: usize,
    pub last_query: Option<String>,
}

impl VlcLibrarySearchViewState {
    pub fn new(library_window_id: usize) -> Self {
        Self {
            library_window_id,
            presented_container_id: None,
            present_count: 0,
            dismiss_count: 0,
            last_query: None,
        }
    }
}

impl VlcLibrarySearchView for VlcLibrarySearchViewState {
    fn present_in_container(&mut self, container_view_id: usize) {
        self.presented_container_id = Some(container_view_id);
        self.present_count += 1;
    }

    fn dismiss_from_container(&mut self) {
        self.presented_container_id = None;
        self.dismiss_count += 1;
    }

    fn search_for_string(&mut self, search_string: &str) {
        self.last_query = Some(search_string.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    const SEARCH_FIELD_ID: usize = 101;
    const SEARCH_FIELD_EDITOR_ID: usize = 102;
    const OTHER_OBJECT_ID: usize = 999;

    struct MockHost {
        window_id: usize,
        target_view_id: usize,
        active_controller_id: usize,
        embedded_video: bool,
        query: String,
        underlaps_sidebar: bool,
        segmented_control_updates: usize,
        toolbar_flag_updates: usize,
        search_view_mode: VlcLibraryViewModeSegment,
        super_disconnected: bool,
    }

    impl MockHost {
        fn new() -> Self {
            Self {
                window_id: 1,
                target_view_id: 42,
                active_controller_id: 7,
                embedded_video: false,
                query: String::new(),
                underlaps_sidebar: true,
                segmented_control_updates: 0,
                toolbar_flag_updates: 0,
                search_view_mode: VlcLibraryViewModeSegment::Grid,
                super_disconnected: false,
            }
        }
    }

    impl VlcLibrarySearchOverviewHost for MockHost {
        fn library_window_id(&self) -> usize {
            self.window_id
        }

        fn library_target_view_id(&self) -> usize {
            self.target_view_id
        }

        fn is_active_segment_controller(&self, controller_id: usize) -> bool {
            self.active_controller_id == controller_id
        }

        fn embedded_video_playback_active(&self) -> bool {
            self.embedded_video
        }

        fn search_field_string(&self) -> &str {
            &self.query
        }

        fn matches_search_field_or_editor(&self, notification_object_id: usize) -> bool {
            notification_object_id == SEARCH_FIELD_ID
                || notification_object_id == SEARCH_FIELD_EDITOR_ID
        }

        fn set_library_content_underlaps_navigation_sidebar(&mut self, underlaps: bool) {
            self.underlaps_sidebar = underlaps;
        }

        fn update_grid_vs_list_view_mode_segmented_control(&mut self) {
            self.segmented_control_updates += 1;
        }

        fn update_toolbar_display_flags(&mut self) {
            self.toolbar_flag_updates += 1;
        }

        fn search_library_view_mode(&self) -> VlcLibraryViewModeSegment {
            self.search_view_mode
        }

        fn set_search_library_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment) {
            self.search_view_mode = view_mode;
        }

        fn super_disconnect(&mut self) {
            self.super_disconnected = true;
        }
    }

    struct TrackingSearchView {
        inner: VlcLibrarySearchViewState,
        dismissed_on_drop: Rc<Cell<usize>>,
    }

    impl VlcLibrarySearchView for TrackingSearchView {
        fn present_in_container(&mut self, container_view_id: usize) {
            self.inner.present_in_container(container_view_id);
        }

        fn dismiss_from_container(&mut self) {
            self.inner.dismiss_from_container();
            self.dismissed_on_drop.set(self.inner.dismiss_count);
        }

        fn search_for_string(&mut self, search_string: &str) {
            self.inner.search_for_string(search_string);
        }
    }

    struct MockDelegate {
        implements_overview: bool,
        overview_present_calls: usize,
        created_controllers: usize,
        dismiss_counter: Rc<Cell<usize>>,
    }

    impl MockDelegate {
        fn new(implements_overview: bool) -> Self {
            Self {
                implements_overview,
                overview_present_calls: 0,
                created_controllers: 0,
                dismiss_counter: Rc::new(Cell::new(0)),
            }
        }
    }

    impl VlcLibrarySearchOverviewDelegate<TrackingSearchView> for MockDelegate {
        fn new_search_view_controller(&mut self, library_window_id: usize) -> TrackingSearchView {
            self.created_controllers += 1;
            TrackingSearchView {
                inner: VlcLibrarySearchViewState::new(library_window_id),
                dismissed_on_drop: Rc::clone(&self.dismiss_counter),
            }
        }

        fn present_overview_content(&mut self) -> VlcResult<()> {
            if self.implements_overview {
                self.overview_present_calls += 1;
                Ok(())
            } else {
                Err(VlcError::Unsupported(
                    "presentOverviewContent unimplemented".to_string(),
                ))
            }
        }
    }

    #[test]
    fn present_overview_toggles_search_overlay_and_toolbar_flags() {
        let mut host = MockHost::new();
        let mut delegate = MockDelegate::new(true);
        let mut ctrl = VlcLibrarySearchOverviewController::init_with_library_window(7, 1);

        assert_eq!(
            ctrl.observed_notifications(),
            &[NS_CONTROL_TEXT_DID_CHANGE_NOTIFICATION]
        );
        assert!(!ctrl.is_showing_search_overlay());
        assert_eq!(
            ctrl.toolbar_display_flags(),
            VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR
        );
        assert_eq!(
            ctrl.view_mode(&host),
            VlcLibraryViewModeSegment::SmallestSentinel
        );

        host.query = "symphony".to_string();
        ctrl.present_overview(&mut host, &mut delegate).unwrap();

        assert!(ctrl.is_showing_search_overlay());
        assert!(!host.underlaps_sidebar);
        assert_eq!(delegate.created_controllers, 1);
        assert_eq!(host.segmented_control_updates, 1);
        assert_eq!(host.toolbar_flag_updates, 1);
        assert_eq!(
            ctrl.toolbar_display_flags(),
            VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR
                | VlcLibraryWindowToolbarDisplayFlags::TOGGLE_VIEW_MODE_SEGMENT_BUTTON
        );
        assert_eq!(ctrl.view_mode(&host), VlcLibraryViewModeSegment::Grid);

        let sv = ctrl.search_view_controller().unwrap();
        assert_eq!(sv.inner.presented_container_id, Some(42));
        assert_eq!(sv.inner.last_query.as_deref(), Some("symphony"));

        // Second non-empty query reuses the search controller without re-notifying toolbar transition.
        host.query = "sonata".to_string();
        ctrl.present_overview(&mut host, &mut delegate).unwrap();
        assert_eq!(delegate.created_controllers, 1);
        assert_eq!(host.segmented_control_updates, 1);
        assert_eq!(host.toolbar_flag_updates, 1);
        assert_eq!(
            ctrl.search_view_controller().unwrap().inner.last_query.as_deref(),
            Some("sonata")
        );

        // Clearing the query dismisses the overlay and presents the overview content.
        host.query.clear();
        ctrl.present_overview(&mut host, &mut delegate).unwrap();
        assert!(!ctrl.is_showing_search_overlay());
        assert_eq!(delegate.overview_present_calls, 1);
        assert_eq!(host.segmented_control_updates, 2);
        assert_eq!(host.toolbar_flag_updates, 2);
        assert_eq!(
            ctrl.search_view_controller().unwrap().inner.presented_container_id,
            None
        );
    }

    #[test]
    fn search_field_change_respects_active_segment_and_playback_guards() {
        let mut host = MockHost::new();
        let mut delegate = MockDelegate::new(true);
        let mut ctrl = VlcLibrarySearchOverviewController::init_with_library_window(7, 1);
        host.query = "mozart".to_string();

        // Wrong segment controller -> ignored.
        host.active_controller_id = 99;
        ctrl.library_search_field_did_change(SEARCH_FIELD_ID, &mut host, &mut delegate)
            .unwrap();
        assert!(!ctrl.is_showing_search_overlay());

        // Embedded video playback active -> ignored.
        host.active_controller_id = 7;
        host.embedded_video = true;
        ctrl.library_search_field_did_change(SEARCH_FIELD_ID, &mut host, &mut delegate)
            .unwrap();
        assert!(!ctrl.is_showing_search_overlay());

        // Unrelated notification object -> ignored.
        host.embedded_video = false;
        ctrl.library_search_field_did_change(OTHER_OBJECT_ID, &mut host, &mut delegate)
            .unwrap();
        assert!(!ctrl.is_showing_search_overlay());

        // Search field's currentEditor triggers overview update.
        ctrl.library_search_field_did_change(SEARCH_FIELD_EDITOR_ID, &mut host, &mut delegate)
            .unwrap();
        assert!(ctrl.is_showing_search_overlay());
        assert_eq!(
            ctrl.search_view_controller().unwrap().inner.last_query.as_deref(),
            Some("mozart")
        );
    }

    #[test]
    fn view_mode_disconnect_drop_and_unimplemented_overview_behavior() {
        let mut host = MockHost::new();
        let mut unimpl_delegate = MockDelegate::new(false);
        let mut ctrl = VlcLibrarySearchOverviewController::init_with_library_window(7, 1);

        // set_view_mode is a no-op when search overlay is not showing.
        ctrl.set_view_mode(VlcLibraryViewModeSegment::List, &mut host);
        assert_eq!(host.search_view_mode, VlcLibraryViewModeSegment::Grid);

        // Base presentOverviewContent returns Unsupported.
        let err = ctrl
            .present_overview(&mut host, &mut unimpl_delegate)
            .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        // Activate search overlay, update view mode, disconnect, and verify dealloc/drop dismissal.
        host.query = "bach".to_string();
        ctrl.present_overview(&mut host, &mut unimpl_delegate).unwrap();
        ctrl.set_view_mode(VlcLibraryViewModeSegment::List, &mut host);
        assert_eq!(ctrl.view_mode(&host), VlcLibraryViewModeSegment::List);
        assert_eq!(
            ctrl.search_view_controller().unwrap().inner.present_count,
            2
        );

        ctrl.disconnect(&mut host);
        assert!(host.super_disconnected);
        assert!(!ctrl.is_showing_search_overlay());
        assert_eq!(unimpl_delegate.dismiss_counter.get(), 1);

        drop(ctrl);
        assert_eq!(unimpl_delegate.dismiss_counter.get(), 2);
    }
}
