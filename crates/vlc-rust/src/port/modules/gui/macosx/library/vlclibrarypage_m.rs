//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryPage.m`
//! (and its interface declaration in `modules/gui/macosx/library/VLCLibraryPage.h`).
//!
//! Upstream provenance:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   compatible with VLC's `LGPL-2.1-or-later` / `GPL-2.0-or-later` licensing.
//!
//! `VLCLibraryPage` is an immutable descriptor pairing a library page `NSView`
//! with a boolean flag (`showsPageTitle`) indicating whether the enclosing
//! library window should display the page title header.

use crate::prelude::*;

/// Pure-Rust representation of an AppKit `NSView` hosted by [`VLCLibraryPage`].
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct NSView {
    identifier: Option<String>,
    tag: isize,
    hidden: bool,
}

impl NSView {
    /// Creates a new `NSView` with no identifier, tag `0`, and `hidden = false`.
    pub const fn new() -> Self {
        Self {
            identifier: None,
            tag: 0,
            hidden: false,
        }
    }

    /// Creates a new `NSView` with an interface-builder / accessibility identifier.
    pub fn with_identifier(identifier: impl Into<String>) -> Self {
        Self {
            identifier: Some(identifier.into()),
            tag: 0,
            hidden: false,
        }
    }

    /// Returns the view's optional identifier.
    pub fn identifier(&self) -> Option<&str> {
        self.identifier.as_deref()
    }

    /// Sets or clears the view's identifier.
    pub fn set_identifier(&mut self, identifier: Option<String>) {
        self.identifier = identifier;
    }

    /// Returns the view's integer tag.
    pub const fn tag(&self) -> isize {
        self.tag
    }

    /// Sets the view's integer tag.
    pub fn set_tag(&mut self, tag: isize) {
        self.tag = tag;
    }

    /// Returns whether the view is hidden.
    pub const fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// Sets whether the view is hidden.
    pub fn set_hidden(&mut self, hidden: bool) {
        self.hidden = hidden;
    }
}

/// Pure-Rust port of `VLCLibraryPage`.
///
/// Mirrors `@interface VLCLibraryPage : NSObject` from `VLCLibraryPage.h` and
/// `VLCLibraryPage.m`:
/// - `view`: readonly strong reference to the page's root view.
/// - `shows_page_title`: readonly boolean controlling page-title visibility.
/// - `Default` is intentionally not implemented, matching `- (instancetype)init NS_UNAVAILABLE;`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VLCLibraryPage<V = NSView> {
    view: V,
    shows_page_title: bool,
}

impl<V> VLCLibraryPage<V> {
    /// Designated initializer matching `-[VLCLibraryPage initWithView:showsPageTitle:]`.
    pub const fn init_with_view(view: V, shows_page_title: bool) -> Self {
        Self {
            view,
            shows_page_title,
        }
    }

    /// Idiomatic Rust alias for [`Self::init_with_view`].
    pub const fn new(view: V, shows_page_title: bool) -> Self {
        Self::init_with_view(view, shows_page_title)
    }

    /// Fallible constructor enforcing the non-null `NSView *` precondition from
    /// `NS_ASSUME_NONNULL_BEGIN` in `VLCLibraryPage.h`.
    pub fn try_init_with_view(view: Option<V>, shows_page_title: bool) -> VlcResult<Self> {
        match view {
            Some(view) => Ok(Self::init_with_view(view, shows_page_title)),
            None => Err(VlcError::InvalidArg(
                "VLCLibraryPage requires a non-null view".to_owned(),
            )),
        }
    }

    /// Returns a reference to the page's view (`@property (nonatomic, readonly, strong) NSView *view`).
    pub const fn view(&self) -> &V {
        &self.view
    }

    /// Returns whether the page displays its title (`@property (nonatomic, readonly) BOOL showsPageTitle`).
    pub const fn shows_page_title(&self) -> bool {
        self.shows_page_title
    }

    /// Consumes the page and returns the underlying view.
    pub fn into_view(self) -> V {
        self.view
    }
}

impl<V> AsRef<V> for VLCLibraryPage<V> {
    fn as_ref(&self) -> &V {
        &self.view
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_with_view_stores_view_and_shows_page_title() {
        let mut view = NSView::with_identifier("VLCLibraryHomeView");
        view.set_tag(42);
        view.set_hidden(false);

        let page_with_title = VLCLibraryPage::init_with_view(view.clone(), true);
        assert_eq!(page_with_title.view(), &view);
        assert_eq!(
            page_with_title.view().identifier(),
            Some("VLCLibraryHomeView")
        );
        assert_eq!(page_with_title.view().tag(), 42);
        assert!(!page_with_title.view().is_hidden());
        assert!(page_with_title.shows_page_title());

        let page_without_title = VLCLibraryPage::new(view.clone(), false);
        assert_eq!(page_without_title.as_ref(), &view);
        assert!(!page_without_title.shows_page_title());
        assert_eq!(page_without_title.into_view(), view);
    }

    #[test]
    fn try_init_with_view_rejects_none_and_accepts_some() {
        let err = VLCLibraryPage::<NSView>::try_init_with_view(None, true)
            .expect_err("null view must return InvalidArg");
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let view = NSView::with_identifier("VLCLibraryVideoView");
        let page = VLCLibraryPage::try_init_with_view(Some(view.clone()), false)
            .expect("non-null view must succeed");
        assert_eq!(page.view(), &view);
        assert!(!page.shows_page_title());
    }

    #[test]
    fn nsview_state_mutators_work() {
        let mut view = NSView::new();
        assert_eq!(view.identifier(), None);
        assert_eq!(view.tag(), 0);
        assert!(!view.is_hidden());

        view.set_identifier(Some("CustomPageView".to_owned()));
        view.set_tag(-7);
        view.set_hidden(true);

        assert_eq!(view.identifier(), Some("CustomPageView"));
        assert_eq!(view.tag(), -7);
        assert!(view.is_hidden());
    }
}
