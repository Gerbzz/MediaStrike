//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCLibraryNavigationEntry.h`
//!
//! Upstream copyright & license:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   aligned with VideoLAN's `LGPL-2.1-or-later` / `GPL-2.0-or-later` provenance.
//!
//! Declares `VLCLibraryNavigationEntry`, representing an entry on the macOS
//! library navigation stack (`VLCLibraryPage`, optional overlay flag, optional
//! `NSViewController`, and weak nullable focus `NSView`).

use std::sync::{Arc, Weak};

#[allow(unused_imports)]
use crate::prelude::*;

/// Pure-Rust descriptor for an AppKit `NSView` referenced by
/// [`VLCLibraryPage`] and [`VLCLibraryNavigationEntry`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsView {
    pub id: u64,
    pub identifier: String,
    pub hidden: bool,
}

impl NsView {
    /// Creates a new `NsView` descriptor with a numeric handle ID and identifier.
    pub fn new(id: u64, identifier: impl Into<String>) -> Self {
        Self {
            id,
            identifier: identifier.into(),
            hidden: false,
        }
    }

    /// Returns whether the view is currently hidden (`NSView.hidden`).
    pub const fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// Sets whether the view is hidden (`NSView.setHidden:`).
    pub fn set_hidden(&mut self, hidden: bool) {
        self.hidden = hidden;
    }
}

/// Pure-Rust descriptor for an AppKit `NSViewController` referenced by
/// `@property (nonatomic, strong, nullable) NSViewController *controller`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsViewController {
    pub identifier: String,
    pub title: Option<String>,
    pub view: Option<Arc<NsView>>,
}

impl NsViewController {
    /// Creates a new `NsViewController` descriptor with the given identifier.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            title: None,
            view: None,
        }
    }

    /// Creates a new `NsViewController` bound to a root view.
    pub fn with_view(identifier: impl Into<String>, view: Arc<NsView>) -> Self {
        Self {
            identifier: identifier.into(),
            title: None,
            view: Some(view),
        }
    }

    /// Sets the controller title (`NSViewController.title`) and returns `self`.
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Returns the controller's root view, if present (`NSViewController.view`).
    pub fn view(&self) -> Option<&Arc<NsView>> {
        self.view.as_ref()
    }
}

/// Pure-Rust representation of `@class VLCLibraryPage` referenced by
/// `@property (nonatomic, strong) VLCLibraryPage *page`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCLibraryPage {
    pub view: Arc<NsView>,
    pub shows_page_title: bool,
}

impl VLCLibraryPage {
    /// Initializes a library page with its view and title visibility flag
    /// (`- (instancetype)initWithView:(NSView *)view showsPageTitle:(BOOL)showsPageTitle`).
    pub fn new(view: Arc<NsView>, shows_page_title: bool) -> Self {
        Self {
            view,
            shows_page_title,
        }
    }

    /// Returns the view associated with this library page (`VLCLibraryPage.view`).
    pub fn view(&self) -> &Arc<NsView> {
        &self.view
    }

    /// Returns whether the page displays its title (`VLCLibraryPage.showsPageTitle`).
    pub const fn shows_page_title(&self) -> bool {
        self.shows_page_title
    }
}

/// Pure-Rust representation of `@interface VLCLibraryNavigationEntry : NSObject`
/// declared in `modules/gui/macosx/library/VLCLibraryNavigationEntry.h`.
#[derive(Debug, Clone, Default)]
pub struct VLCLibraryNavigationEntry {
    page: VLCLibraryPage,
    overlay: bool,
    controller: Option<NsViewController>,
    focus_view: Option<Weak<NsView>>,
}

impl PartialEq for VLCLibraryNavigationEntry {
    fn eq(&self, other: &Self) -> bool {
        let focus_eq = match (&self.focus_view, &other.focus_view) {
            (None, None) => true,
            (Some(lhs), Some(rhs)) => Weak::ptr_eq(lhs, rhs),
            _ => false,
        };
        self.page == other.page
            && self.overlay == other.overlay
            && self.controller == other.controller
            && focus_eq
    }
}

impl VLCLibraryNavigationEntry {
    /// Creates a navigation entry for a root or non-overlay library `page`
    /// with no controller and no focus view.
    pub fn new(page: VLCLibraryPage) -> Self {
        Self {
            page,
            overlay: false,
            controller: None,
            focus_view: None,
        }
    }

    /// Creates an overlay navigation entry (`overlay = YES`) for `page`.
    pub fn overlay_entry(page: VLCLibraryPage) -> Self {
        Self {
            page,
            overlay: true,
            controller: None,
            focus_view: None,
        }
    }

    /// Creates a detail navigation entry backed by a `controller` and its `page`.
    pub fn detail_entry(page: VLCLibraryPage, controller: NsViewController) -> Self {
        Self {
            page,
            overlay: false,
            controller: Some(controller),
            focus_view: None,
        }
    }

    /// Returns the strong `VLCLibraryPage` property (`@property (nonatomic, strong) VLCLibraryPage *page`).
    pub fn page(&self) -> &VLCLibraryPage {
        &self.page
    }

    /// Returns a mutable reference to the `VLCLibraryPage` property.
    pub fn page_mut(&mut self) -> &mut VLCLibraryPage {
        &mut self.page
    }

    /// Updates the `VLCLibraryPage` property (`setPage:`).
    pub fn set_page(&mut self, page: VLCLibraryPage) {
        self.page = page;
    }

    /// Returns whether this entry represents an overlay (`@property (nonatomic) BOOL overlay`).
    pub const fn overlay(&self) -> bool {
        self.overlay
    }

    /// Sets whether this entry represents an overlay (`setOverlay:`).
    pub fn set_overlay(&mut self, overlay: bool) {
        self.overlay = overlay;
    }

    /// Returns the optional `NSViewController` (`@property (nonatomic, strong, nullable) NSViewController *controller`).
    pub fn controller(&self) -> Option<&NsViewController> {
        self.controller.as_ref()
    }

    /// Sets or clears the optional `NSViewController` (`setController:`).
    pub fn set_controller(&mut self, controller: Option<NsViewController>) {
        self.controller = controller;
    }

    /// Returns `true` when `controller` is `None`, matching navigation stack origin-entry detection.
    pub const fn is_origin_entry(&self) -> bool {
        self.controller.is_none()
    }

    /// Upgrades and returns the weak, nullable focus view if it is still alive
    /// (`@property (nonatomic, weak, nullable) NSView *focusView`).
    pub fn focus_view(&self) -> Option<Arc<NsView>> {
        self.focus_view.as_ref().and_then(Weak::upgrade)
    }

    /// Returns `true` if a weak focus view is set and still alive.
    pub fn has_focus_view(&self) -> bool {
        self.focus_view().is_some()
    }

    /// Sets or clears the weak `focusView` reference (`setFocusView:`).
    pub fn set_focus_view(&mut self, focus_view: Option<&Arc<NsView>>) {
        self.focus_view = focus_view.map(Arc::downgrade);
    }

    /// Clears the weak `focusView` reference (`entry.focusView = nil`).
    pub fn clear_focus_view(&mut self) {
        self.focus_view = None;
    }
}

/// Idiomatic Rust camel-case alias for [`VLCLibraryNavigationEntry`].
pub type VlcLibraryNavigationEntry = VLCLibraryNavigationEntry;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_and_new_entry_initialize_expected_properties() {
        let default_entry = VLCLibraryNavigationEntry::default();
        assert!(!default_entry.overlay());
        assert!(default_entry.controller().is_none());
        assert!(default_entry.focus_view().is_none());
        assert!(default_entry.is_origin_entry());

        let view = Arc::new(NsView::new(1, "LibraryHomeView"));
        let page = VLCLibraryPage::new(Arc::clone(&view), true);
        let entry = VLCLibraryNavigationEntry::new(page);

        assert_eq!(entry.page().view().id, 1);
        assert_eq!(entry.page().view().identifier, "LibraryHomeView");
        assert!(entry.page().shows_page_title());
        assert!(!entry.overlay());
        assert!(entry.controller().is_none());
        assert!(entry.is_origin_entry());
        assert!(!entry.has_focus_view());
    }

    #[test]
    fn overlay_and_detail_constructors_set_roles() {
        let overlay_view = Arc::new(NsView::new(2, "LoadingOverlay"));
        let overlay_page = VLCLibraryPage::new(overlay_view, false);
        let overlay = VLCLibraryNavigationEntry::overlay_entry(overlay_page);

        assert!(overlay.overlay());
        assert!(overlay.is_origin_entry());
        assert!(!overlay.page().shows_page_title());

        let detail_view = Arc::new(NsView::new(3, "AlbumDetailView"));
        let controller =
            NsViewController::with_view("VLCAlbumDetailViewController", Arc::clone(&detail_view))
                .with_title("Album");
        let detail_page = VLCLibraryPage::new(detail_view, true);
        let detail = VLCLibraryNavigationEntry::detail_entry(detail_page, controller);

        assert!(!detail.overlay());
        assert!(!detail.is_origin_entry());
        let attached = detail.controller().expect("detail entry has controller");
        assert_eq!(attached.identifier, "VLCAlbumDetailViewController");
        assert_eq!(attached.title.as_deref(), Some("Album"));
        assert_eq!(attached.view().map(|v| v.id), Some(3));
    }

    #[test]
    fn weak_focus_view_zeros_when_target_view_is_dropped() {
        let page_view = Arc::new(NsView::new(10, "RootCollectionView"));
        let mut entry = VLCLibraryNavigationEntry::new(VLCLibraryPage::new(page_view, false));

        let focus_target = Arc::new(NsView::new(11, "FocusedItemView"));
        entry.set_focus_view(Some(&focus_target));

        assert!(entry.has_focus_view());
        assert_eq!(entry.focus_view().map(|v| v.id), Some(11));

        drop(focus_target);

        assert!(!entry.has_focus_view());
        assert!(entry.focus_view().is_none());
    }

    #[test]
    fn mutating_properties_updates_state_and_equality() {
        let initial_page = VLCLibraryPage::new(Arc::new(NsView::new(20, "Initial")), false);
        let mut entry_a = VLCLibraryNavigationEntry::new(initial_page.clone());
        let mut entry_b = VLCLibraryNavigationEntry::new(initial_page);
        assert_eq!(entry_a, entry_b);

        let updated_page = VLCLibraryPage::new(Arc::new(NsView::new(21, "Updated")), true);
        let controller = NsViewController::new("ArtistViewController");
        let focus = Arc::new(NsView::new(22, "RowFocus"));

        entry_a.set_page(updated_page.clone());
        entry_a.set_overlay(true);
        entry_a.set_controller(Some(controller.clone()));
        entry_a.set_focus_view(Some(&focus));
        assert_ne!(entry_a, entry_b);

        entry_b.set_page(updated_page);
        entry_b.set_overlay(true);
        entry_b.set_controller(Some(controller));
        entry_b.set_focus_view(Some(&focus));
        assert_eq!(entry_a, entry_b);

        entry_a.clear_focus_view();
        assert_ne!(entry_a, entry_b);
        assert!(!entry_a.has_focus_view());
    }
}
