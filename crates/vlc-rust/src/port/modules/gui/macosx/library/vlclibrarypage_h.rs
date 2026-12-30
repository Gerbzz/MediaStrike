//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCLibraryPage.h`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!   (compatible with MediaStrike's `LGPL-2.1-or-later` / `GPL-2.0-or-later` upstream provenance).
//!
//! Declares [`VlcLibraryPage`] (along with [`NsView`] and the [`LibraryPage`] trait),
//! mirroring the macOS library page container interface that pairs a strongly-held
//! [`NsView`] with a `shows_page_title` display flag while disallowing parameterless
//! initialization (`- (instancetype)init NS_UNAVAILABLE`).

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Minimal pure-Rust representation of AppKit's `NSView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsView {
    /// Optional AppKit user-interface identifier (`identifier`).
    pub identifier: Option<String>,
    /// Whether the view is currently hidden (`isHidden`).
    pub hidden: bool,
    /// Optional accessibility or debug label.
    pub label: Option<String>,
}

impl NsView {
    /// Creates a new visible [`NsView`] with an optional identifier.
    pub fn new(identifier: Option<impl Into<String>>) -> Self {
        Self {
            identifier: identifier.map(Into::into),
            hidden: false,
            label: None,
        }
    }

    /// Sets the view's `label` and returns `self`.
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the view's `hidden` state and returns `self`.
    pub fn with_hidden(mut self, hidden: bool) -> Self {
        self.hidden = hidden;
        self
    }

    /// Returns the optional view identifier (`identifier`).
    pub fn identifier(&self) -> Option<&str> {
        self.identifier.as_deref()
    }

    /// Returns whether the view is currently hidden (`isHidden`).
    pub const fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// Returns the optional accessibility or debug label.
    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }
}

/// Behavioral contract for `VLCLibraryPage` and its conforming page descriptors.
pub trait LibraryPage {
    /// Returns a strong reference to the page's root [`NsView`]
    /// (`@property (nonatomic, readonly, strong) NSView *view`).
    fn view(&self) -> &Arc<NsView>;

    /// Returns whether the library header should display a page title for this page
    /// (`@property (nonatomic, readonly) BOOL showsPageTitle`).
    fn shows_page_title(&self) -> bool;
}

/// Pure-Rust port of `@interface VLCLibraryPage : NSObject`.
///
/// Holds a strong reference (`Arc<NsView>`) to the page's content view and records
/// whether the hosting container should display the page title. Parameterless
/// initialization (`init`) is intentionally omitted, matching
/// `- (instancetype)init NS_UNAVAILABLE;`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryPage {
    view: Arc<NsView>,
    shows_page_title: bool,
}

/// Objective-C style type alias for [`VlcLibraryPage`].
pub type VLCLibraryPage = VlcLibraryPage;

impl VlcLibraryPage {
    /// Designated initializer mirroring
    /// `- (instancetype)initWithView:(NSView *)view showsPageTitle:(BOOL)showsPageTitle;`.
    pub fn init_with_view(view: Arc<NsView>, shows_page_title: bool) -> Self {
        Self {
            view,
            shows_page_title,
        }
    }

    /// Convenience alias for [`Self::init_with_view`].
    pub fn new(view: Arc<NsView>, shows_page_title: bool) -> Self {
        Self::init_with_view(view, shows_page_title)
    }

    /// Checked initializer enforcing `NS_ASSUME_NONNULL_BEGIN` for `view`.
    ///
    /// Returns [`VlcError::InvalidArg`] when `view` is `None`.
    pub fn try_init_with_view(view: Option<Arc<NsView>>, shows_page_title: bool) -> VlcResult<Self> {
        let view = view
            .ok_or_else(|| VlcError::InvalidArg("VLCLibraryPage view must not be nil".to_string()))?;
        Ok(Self::init_with_view(view, shows_page_title))
    }

    /// Returns a strong shared handle to the page's [`NsView`]
    /// (`@property (nonatomic, readonly, strong) NSView *view`).
    pub fn view(&self) -> &Arc<NsView> {
        &self.view
    }

    /// Returns a borrowed reference to the underlying [`NsView`].
    pub fn view_ref(&self) -> &NsView {
        self.view.as_ref()
    }

    /// Returns whether the page title should be displayed
    /// (`@property (nonatomic, readonly) BOOL showsPageTitle`).
    pub const fn shows_page_title(&self) -> bool {
        self.shows_page_title
    }
}

impl LibraryPage for VlcLibraryPage {
    fn view(&self) -> &Arc<NsView> {
        VlcLibraryPage::view(self)
    }

    fn shows_page_title(&self) -> bool {
        VlcLibraryPage::shows_page_title(self)
    }
}

impl fmt::Display for VlcLibraryPage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCLibraryPage(view={}, shows_page_title={})",
            self.view.identifier().unwrap_or("<unnamed>"),
            self.shows_page_title
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_with_view_retains_strong_view_and_flag() {
        let view = Arc::new(NsView::new(Some("libraryHomeView")).with_label("Home"));
        let page = VlcLibraryPage::init_with_view(Arc::clone(&view), true);

        assert!(Arc::ptr_eq(page.view(), &view));
        assert_eq!(Arc::strong_count(&view), 2);
        assert_eq!(page.view_ref().identifier(), Some("libraryHomeView"));
        assert_eq!(page.view_ref().label(), Some("Home"));
        assert!(!page.view_ref().is_hidden());
        assert!(page.shows_page_title());
        assert_eq!(
            page.to_string(),
            "VLCLibraryPage(view=libraryHomeView, shows_page_title=true)"
        );
    }

    #[test]
    fn shows_page_title_false_and_trait_dispatch() {
        let view = Arc::new(NsView::new(None::<&str>).with_hidden(true));
        let page = VLCLibraryPage::new(Arc::clone(&view), false);

        let iface: &dyn LibraryPage = &page;
        assert!(Arc::ptr_eq(iface.view(), &view));
        assert!(!iface.shows_page_title());
        assert!(iface.view().is_hidden());
        assert_eq!(
            page.to_string(),
            "VLCLibraryPage(view=<unnamed>, shows_page_title=false)"
        );
    }

    #[test]
    fn try_init_with_view_enforces_nonnull_contract() {
        let err = VlcLibraryPage::try_init_with_view(None, true)
            .expect_err("nil view must be rejected under NS_ASSUME_NONNULL_BEGIN");
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let view = Arc::new(NsView::new(Some("videoPage")));
        let page = VlcLibraryPage::try_init_with_view(Some(Arc::clone(&view)), false)
            .expect("non-nil view must succeed");
        assert!(Arc::ptr_eq(page.view(), &view));
        assert!(!page.shows_page_title());
    }
}
