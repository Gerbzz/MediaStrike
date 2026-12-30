//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryNavigationEntry.m`
//! (and its companion interface `VLCLibraryNavigationEntry.h`) from `videolan/vlc`.
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later), or at your option under the GNU Lesser General Public License
//! as published by the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later).

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;
use std::sync::{Arc, Weak};

/// Lightweight pure-Rust representation of an AppKit `NSView` referenced by
/// [`VLCLibraryPage`], [`VlcViewController`], and [`VLCLibraryNavigationEntry::focus_view`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcView {
    pub identifier: String,
    pub accessibility_label: Option<String>,
}

impl VlcView {
    /// Creates a new view descriptor with the given `identifier`.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            accessibility_label: None,
        }
    }

    /// Creates a new view descriptor with `identifier` and `accessibility_label`.
    pub fn with_accessibility_label(
        identifier: impl Into<String>,
        accessibility_label: impl Into<String>,
    ) -> Self {
        Self {
            identifier: identifier.into(),
            accessibility_label: Some(accessibility_label.into()),
        }
    }
}

/// Pure-Rust representation of `VLCLibraryPage` (`VLCLibraryPage.h`),
/// holding a strong reference to its root `view` and `showsPageTitle` flag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCLibraryPage {
    view: Arc<VlcView>,
    shows_page_title: bool,
}

impl VLCLibraryPage {
    /// Mirrors `-[VLCLibraryPage initWithView:showsPageTitle:]`.
    pub fn init_with_view(view: Arc<VlcView>, shows_page_title: bool) -> Self {
        Self {
            view,
            shows_page_title,
        }
    }

    /// Returns the strong reference to the page's root view.
    pub fn view(&self) -> &Arc<VlcView> {
        &self.view
    }

    /// Returns whether the page displays a title header.
    pub const fn shows_page_title(&self) -> bool {
        self.shows_page_title
    }
}

/// Lightweight pure-Rust representation of `NSViewController` for
/// [`VLCLibraryNavigationEntry`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcViewController {
    pub identifier: String,
    pub title: Option<String>,
    pub view: Option<Arc<VlcView>>,
}

impl VlcViewController {
    /// Creates a view controller descriptor with `identifier`.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            title: None,
            view: None,
        }
    }

    /// Creates a view controller descriptor with `identifier`, `title`, and `view`.
    pub fn with_view(
        identifier: impl Into<String>,
        title: Option<String>,
        view: Option<Arc<VlcView>>,
    ) -> Self {
        Self {
            identifier: identifier.into(),
            title,
            view,
        }
    }
}

/// Pure-Rust port of `VLCLibraryNavigationEntry` (`NSObject` subclass).
///
/// In upstream `VLCLibraryNavigationEntry.m`, `@implementation VLCLibraryNavigationEntry`
/// relies on Objective-C synthesized `@property` accessors declared in
/// `VLCLibraryNavigationEntry.h`:
/// - `page`: strong reference to a [`VLCLibraryPage`]
/// - `overlay`: whether this navigation entry presents as an overlay (`BOOL`)
/// - `controller`: optional strong reference to an `NSViewController`
/// - `focusView`: optional weak reference to an `NSView` (`Weak<VlcView>`)
#[derive(Clone, Default)]
pub struct VLCLibraryNavigationEntry {
    page: Option<Arc<VLCLibraryPage>>,
    overlay: bool,
    controller: Option<Arc<VlcViewController>>,
    focus_view: Option<Weak<VlcView>>,
}

impl VLCLibraryNavigationEntry {
    /// Creates an empty navigation entry, mirroring `[[VLCLibraryNavigationEntry alloc] init]`.
    pub fn init() -> Self {
        Self::default()
    }

    /// Creates a navigation entry with a required strong `page` reference.
    pub fn new(page: Arc<VLCLibraryPage>) -> Self {
        Self {
            page: Some(page),
            overlay: false,
            controller: None,
            focus_view: None,
        }
    }

    /// Creates a fully populated navigation entry.
    pub fn with_details(
        page: Arc<VLCLibraryPage>,
        overlay: bool,
        controller: Option<Arc<VlcViewController>>,
        focus_view: Option<&Arc<VlcView>>,
    ) -> Self {
        Self {
            page: Some(page),
            overlay,
            controller,
            focus_view: focus_view.map(Arc::downgrade),
        }
    }

    /// Returns the strong `page` reference if assigned.
    pub fn page(&self) -> Option<&Arc<VLCLibraryPage>> {
        self.page.as_ref()
    }

    /// Returns the strong `page` reference or `VlcError::NoObj` if unassigned.
    pub fn require_page(&self) -> VlcResult<&Arc<VLCLibraryPage>> {
        self.page.as_ref().ok_or(VlcError::NoObj)
    }

    /// Sets the `page` property (`@property (nonatomic, strong) VLCLibraryPage *page`).
    pub fn set_page(&mut self, page: Arc<VLCLibraryPage>) {
        self.page = Some(page);
    }

    /// Clears the `page` property.
    pub fn clear_page(&mut self) {
        self.page = None;
    }

    /// Returns the `overlay` flag (`@property (nonatomic) BOOL overlay`).
    pub const fn overlay(&self) -> bool {
        self.overlay
    }

    /// Sets the `overlay` flag.
    pub fn set_overlay(&mut self, overlay: bool) {
        self.overlay = overlay;
    }

    /// Returns the optional strong `controller` reference
    /// (`@property (nonatomic, strong, nullable) NSViewController *controller`).
    pub fn controller(&self) -> Option<&Arc<VlcViewController>> {
        self.controller.as_ref()
    }

    /// Sets or clears the optional `controller` reference.
    pub fn set_controller(&mut self, controller: Option<Arc<VlcViewController>>) {
        self.controller = controller;
    }

    /// Upgrades and returns the weak `focusView` reference if it is set and still alive,
    /// mirroring `@property (nonatomic, weak, nullable) NSView *focusView`.
    pub fn focus_view(&self) -> Option<Arc<VlcView>> {
        self.focus_view.as_ref().and_then(Weak::upgrade)
    }

    /// Sets or clears the weak `focusView` reference without taking strong ownership.
    pub fn set_focus_view(&mut self, focus_view: Option<&Arc<VlcView>>) {
        self.focus_view = focus_view.map(Arc::downgrade);
    }

    /// Returns `true` when `focus_view` points to a still-live `VlcView`.
    pub fn has_live_focus_view(&self) -> bool {
        self.focus_view().is_some()
    }
}

impl fmt::Debug for VLCLibraryNavigationEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VLCLibraryNavigationEntry")
            .field("page", &self.page)
            .field("overlay", &self.overlay)
            .field("controller", &self.controller)
            .field("focus_view", &self.focus_view())
            .finish()
    }
}

impl PartialEq for VLCLibraryNavigationEntry {
    fn eq(&self, other: &Self) -> bool {
        self.page == other.page
            && self.overlay == other.overlay
            && self.controller == other.controller
            && self.focus_view() == other.focus_view()
    }
}

impl Eq for VLCLibraryNavigationEntry {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_init_has_empty_properties() {
        let entry = VLCLibraryNavigationEntry::init();

        assert!(entry.page().is_none());
        assert_eq!(entry.require_page(), Err(VlcError::NoObj));
        assert!(!entry.overlay());
        assert!(entry.controller().is_none());
        assert!(entry.focus_view().is_none());
        assert!(!entry.has_live_focus_view());
    }

    #[test]
    fn strong_page_and_controller_properties_roundtrip() {
        let page_view = Arc::new(VlcView::with_accessibility_label(
            "albumsCollectionView",
            "Albums",
        ));
        let page = Arc::new(VLCLibraryPage::init_with_view(Arc::clone(&page_view), true));
        let controller = Arc::new(VlcViewController::with_view(
            "VLCLibraryAudioViewController",
            Some("Music".to_owned()),
            Some(Arc::clone(&page_view)),
        ));

        let mut entry = VLCLibraryNavigationEntry::new(Arc::clone(&page));
        assert_eq!(entry.require_page(), Ok(&page));
        assert!(entry.page().expect("page present").shows_page_title());
        assert!(!entry.overlay());

        entry.set_overlay(true);
        entry.set_controller(Some(Arc::clone(&controller)));

        assert!(entry.overlay());
        assert_eq!(entry.controller(), Some(&controller));

        entry.clear_page();
        assert!(entry.page().is_none());
        entry.set_page(Arc::clone(&page));
        assert_eq!(entry.page(), Some(&page));
    }

    #[test]
    fn weak_focus_view_tracks_lifetime_like_objc_weak_property() {
        let page_view = Arc::new(VlcView::new("rootView"));
        let page = Arc::new(VLCLibraryPage::init_with_view(page_view, false));
        let focus = Arc::new(VlcView::new("searchField"));

        let mut entry = VLCLibraryNavigationEntry::with_details(
            Arc::clone(&page),
            false,
            None,
            Some(&focus),
        );

        assert!(entry.has_live_focus_view());
        assert_eq!(
            entry.focus_view().as_ref().map(|v| v.identifier.as_str()),
            Some("searchField")
        );

        drop(focus);

        assert!(!entry.has_live_focus_view());
        assert!(entry.focus_view().is_none());

        let new_focus = Arc::new(VlcView::new("playButton"));
        entry.set_focus_view(Some(&new_focus));
        assert_eq!(entry.focus_view(), Some(Arc::clone(&new_focus)));

        entry.set_focus_view(None);
        assert!(entry.focus_view().is_none());
    }

    #[test]
    fn equality_compares_resolved_properties() {
        let page = Arc::new(VLCLibraryPage::init_with_view(
            Arc::new(VlcView::new("homeView")),
            true,
        ));
        let focus = Arc::new(VlcView::new("sidebar"));

        let a = VLCLibraryNavigationEntry::with_details(
            Arc::clone(&page),
            true,
            None,
            Some(&focus),
        );
        let b = VLCLibraryNavigationEntry::with_details(
            Arc::clone(&page),
            true,
            None,
            Some(&focus),
        );
        assert_eq!(a, b);
    }
}
