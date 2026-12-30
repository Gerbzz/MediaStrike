//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCLibraryAbstractSegmentViewController.h`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!   (compatible with MediaStrike's `LGPL-2.1-or-later` / `GPL-2.0-or-later` upstream provenance).
//!
//! Declares [`VlcLibraryAbstractSegmentViewController`] (along with the supporting
//! [`VlcLibraryWindow`], [`NsView`], [`NsImageView`], and [`NsTextField`] abstractions
//! and [`LibrarySegmentViewControlling`] trait) mirroring the base macOS library segment
//! view controller interface.

use std::fmt;
use std::sync::{Arc, Weak};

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
}

/// Minimal pure-Rust representation of AppKit's `NSImageView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsImageView {
    /// Base view properties.
    pub view: NsView,
    /// Optional symbol or asset name of the displayed image (`image`).
    pub image_name: Option<String>,
    /// Optional image accessibility description.
    pub accessibility_description: Option<String>,
}

impl NsImageView {
    /// Creates a new [`NsImageView`] with an optional identifier and image name.
    pub fn new(
        identifier: Option<impl Into<String>>,
        image_name: Option<impl Into<String>>,
    ) -> Self {
        Self {
            view: NsView::new(identifier),
            image_name: image_name.map(Into::into),
            accessibility_description: None,
        }
    }
}

/// Minimal pure-Rust representation of AppKit's `NSTextField`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsTextField {
    /// Base view properties.
    pub view: NsView,
    /// Current text content (`stringValue`).
    pub string_value: String,
    /// Optional placeholder string (`placeholderString`).
    pub placeholder_string: Option<String>,
}

impl NsTextField {
    /// Creates a new [`NsTextField`] with an optional identifier and initial text.
    pub fn new(
        identifier: Option<impl Into<String>>,
        string_value: impl Into<String>,
    ) -> Self {
        Self {
            view: NsView::new(identifier),
            string_value: string_value.into(),
            placeholder_string: None,
        }
    }
}

/// Pure-Rust representation of the forward-declared `@class VLCLibraryWindow`,
/// exposing the library views wired into [`VlcLibraryAbstractSegmentViewController`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryWindow {
    /// Target container view where active library segment content is displayed.
    pub library_target_view: Arc<NsView>,
    /// Placeholder container view shown when the active library section is empty.
    pub empty_library_view: Arc<NsView>,
    /// Image view inside the empty-library placeholder.
    pub placeholder_image_view: Arc<NsImageView>,
    /// Text label inside the empty-library placeholder.
    pub placeholder_label: Arc<NsTextField>,
}

impl Default for VlcLibraryWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryWindow {
    /// Creates a [`VlcLibraryWindow`] populated with default placeholder and target views.
    pub fn new() -> Self {
        Self {
            library_target_view: Arc::new(NsView::new(Some("libraryTargetView"))),
            empty_library_view: Arc::new(NsView::new(Some("emptyLibraryView"))),
            placeholder_image_view: Arc::new(NsImageView::new(
                Some("placeholderImageView"),
                None::<String>,
            )),
            placeholder_label: Arc::new(NsTextField::new(Some("placeholderLabel"), "")),
        }
    }

    /// Creates a [`VlcLibraryWindow`] with explicit shared view references.
    pub fn with_views(
        library_target_view: Arc<NsView>,
        empty_library_view: Arc<NsView>,
        placeholder_image_view: Arc<NsImageView>,
        placeholder_label: Arc<NsTextField>,
    ) -> Self {
        Self {
            library_target_view,
            empty_library_view,
            placeholder_image_view,
            placeholder_label,
        }
    }
}

/// Behavioral contract for `VLCLibraryAbstractSegmentViewController` and its subclasses.
pub trait LibrarySegmentViewControlling {
    /// Returns the owning [`VlcLibraryWindow`] if it is still alive.
    fn library_window(&self) -> Option<Arc<VlcLibraryWindow>>;

    /// Returns the target container [`NsView`] if it is still alive.
    fn library_target_view(&self) -> Option<Arc<NsView>>;

    /// Returns the empty-library placeholder [`NsView`] if it is still alive.
    fn empty_library_view(&self) -> Option<Arc<NsView>>;

    /// Returns the placeholder [`NsImageView`] if it is still alive.
    fn placeholder_image_view(&self) -> Option<Arc<NsImageView>>;

    /// Returns the placeholder [`NsTextField`] if it is still alive.
    fn placeholder_label(&self) -> Option<Arc<NsTextField>>;

    /// Returns the toolbar section title associated with `view`, if any
    /// (`- (nullable NSString *)toolbarSectionTitleForView:(nullable NSView *)view`).
    ///
    /// The abstract base implementation returns `None`.
    fn toolbar_section_title_for_view(&self, _view: Option<&NsView>) -> Option<String> {
        None
    }
}

/// Safe pure-Rust port of `@interface VLCLibraryAbstractSegmentViewController : NSObject`.
///
/// Stores weak references (`@property (readonly, weak)`) to the owning
/// [`VlcLibraryWindow`] and its library target/placeholder views.
#[derive(Debug, Clone, Default)]
pub struct VlcLibraryAbstractSegmentViewController {
    library_window: Weak<VlcLibraryWindow>,
    library_target_view: Weak<NsView>,
    empty_library_view: Weak<NsView>,
    placeholder_image_view: Weak<NsImageView>,
    placeholder_label: Weak<NsTextField>,
}

impl VlcLibraryAbstractSegmentViewController {
    /// Initializes a [`VlcLibraryAbstractSegmentViewController`] from a non-null
    /// [`VlcLibraryWindow`] (`- (instancetype)initWithLibraryWindow:(VLCLibraryWindow *)libraryWindow`).
    pub fn init_with_library_window(library_window: &Arc<VlcLibraryWindow>) -> Self {
        Self {
            library_window: Arc::downgrade(library_window),
            library_target_view: Arc::downgrade(&library_window.library_target_view),
            empty_library_view: Arc::downgrade(&library_window.empty_library_view),
            placeholder_image_view: Arc::downgrade(&library_window.placeholder_image_view),
            placeholder_label: Arc::downgrade(&library_window.placeholder_label),
        }
    }

    /// Checked initializer mirroring `NSParameterAssert(libraryWindow)` in
    /// `VLCLibraryAbstractSegmentViewController.m`.
    ///
    /// Returns [`VlcError::InvalidArg`] if `library_window` is `None`.
    pub fn try_init_with_library_window(
        library_window: Option<&Arc<VlcLibraryWindow>>,
    ) -> VlcResult<Self> {
        let window = library_window.ok_or_else(|| {
            VlcError::InvalidArg("libraryWindow must not be nil".to_string())
        })?;
        Ok(Self::init_with_library_window(window))
    }

    /// Convenience alias for [`Self::init_with_library_window`].
    pub fn new(library_window: &Arc<VlcLibraryWindow>) -> Self {
        Self::init_with_library_window(library_window)
    }

    /// Returns the weakly held [`VlcLibraryWindow`] (`@property (readonly, weak) VLCLibraryWindow *libraryWindow`).
    pub fn library_window(&self) -> Option<Arc<VlcLibraryWindow>> {
        self.library_window.upgrade()
    }

    /// Returns the weakly held library target view (`@property (readonly, weak) NSView *libraryTargetView`).
    pub fn library_target_view(&self) -> Option<Arc<NsView>> {
        self.library_target_view.upgrade()
    }

    /// Returns the weakly held empty-library view (`@property (readonly, weak) NSView *emptyLibraryView`).
    pub fn empty_library_view(&self) -> Option<Arc<NsView>> {
        self.empty_library_view.upgrade()
    }

    /// Returns the weakly held placeholder image view (`@property (readonly, weak) NSImageView *placeholderImageView`).
    pub fn placeholder_image_view(&self) -> Option<Arc<NsImageView>> {
        self.placeholder_image_view.upgrade()
    }

    /// Returns the weakly held placeholder label (`@property (readonly, weak) NSTextField *placeholderLabel`).
    pub fn placeholder_label(&self) -> Option<Arc<NsTextField>> {
        self.placeholder_label.upgrade()
    }

    /// Returns the toolbar section title for `view`, if applicable
    /// (`- (nullable NSString *)toolbarSectionTitleForView:(nullable NSView *)view`).
    ///
    /// The abstract base controller always returns `None`; concrete segment view
    /// controllers override this via [`LibrarySegmentViewControlling`].
    pub fn toolbar_section_title_for_view(&self, _view: Option<&NsView>) -> Option<String> {
        None
    }
}

impl LibrarySegmentViewControlling for VlcLibraryAbstractSegmentViewController {
    fn library_window(&self) -> Option<Arc<VlcLibraryWindow>> {
        VlcLibraryAbstractSegmentViewController::library_window(self)
    }

    fn library_target_view(&self) -> Option<Arc<NsView>> {
        VlcLibraryAbstractSegmentViewController::library_target_view(self)
    }

    fn empty_library_view(&self) -> Option<Arc<NsView>> {
        VlcLibraryAbstractSegmentViewController::empty_library_view(self)
    }

    fn placeholder_image_view(&self) -> Option<Arc<NsImageView>> {
        VlcLibraryAbstractSegmentViewController::placeholder_image_view(self)
    }

    fn placeholder_label(&self) -> Option<Arc<NsTextField>> {
        VlcLibraryAbstractSegmentViewController::placeholder_label(self)
    }

    fn toolbar_section_title_for_view(&self, view: Option<&NsView>) -> Option<String> {
        VlcLibraryAbstractSegmentViewController::toolbar_section_title_for_view(self, view)
    }
}

impl fmt::Display for VlcLibraryAbstractSegmentViewController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VlcLibraryAbstractSegmentViewController(has_window={})",
            self.library_window.strong_count() > 0
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_with_library_window_wires_all_weak_properties() {
        let target = Arc::new(NsView::new(Some("target")).with_label("Library Target"));
        let empty = Arc::new(NsView::new(Some("empty")).with_hidden(true));
        let image = Arc::new(NsImageView::new(Some("img"), Some("music.note")));
        let label = Arc::new(NsTextField::new(Some("lbl"), "No Media"));

        let window = Arc::new(VlcLibraryWindow::with_views(
            Arc::clone(&target),
            Arc::clone(&empty),
            Arc::clone(&image),
            Arc::clone(&label),
        ));

        let controller = VlcLibraryAbstractSegmentViewController::init_with_library_window(&window);

        assert!(Arc::ptr_eq(
            &controller.library_window().expect("window alive"),
            &window
        ));
        assert!(Arc::ptr_eq(
            &controller.library_target_view().expect("target alive"),
            &target
        ));
        assert!(Arc::ptr_eq(
            &controller.empty_library_view().expect("empty alive"),
            &empty
        ));
        assert!(Arc::ptr_eq(
            &controller.placeholder_image_view().expect("image alive"),
            &image
        ));
        assert!(Arc::ptr_eq(
            &controller.placeholder_label().expect("label alive"),
            &label
        ));
        assert_eq!(
            controller.to_string(),
            "VlcLibraryAbstractSegmentViewController(has_window=true)"
        );
    }

    #[test]
    fn weak_properties_clear_when_library_window_is_dropped() {
        let window = Arc::new(VlcLibraryWindow::new());
        let controller = VlcLibraryAbstractSegmentViewController::new(&window);

        assert!(controller.library_window().is_some());
        assert!(controller.library_target_view().is_some());

        drop(window);

        assert!(controller.library_window().is_none());
        assert!(controller.library_target_view().is_none());
        assert!(controller.empty_library_view().is_none());
        assert!(controller.placeholder_image_view().is_none());
        assert!(controller.placeholder_label().is_none());
        assert_eq!(
            controller.to_string(),
            "VlcLibraryAbstractSegmentViewController(has_window=false)"
        );
    }

    #[test]
    fn try_init_rejects_none_and_toolbar_section_title_defaults_to_none() {
        let err = VlcLibraryAbstractSegmentViewController::try_init_with_library_window(None)
            .expect_err("nil libraryWindow must fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let window = Arc::new(VlcLibraryWindow::new());
        let controller =
            VlcLibraryAbstractSegmentViewController::try_init_with_library_window(Some(&window))
                .expect("valid libraryWindow must succeed");

        let sample_view = NsView::new(Some("segmentView"));
        assert_eq!(controller.toolbar_section_title_for_view(None), None);
        assert_eq!(
            controller.toolbar_section_title_for_view(Some(&sample_view)),
            None
        );

        let trait_ref: &dyn LibrarySegmentViewControlling = &controller;
        assert_eq!(trait_ref.toolbar_section_title_for_view(Some(&sample_view)), None);
        assert_eq!(
            trait_ref
                .placeholder_label()
                .and_then(|l| l.view.identifier.clone())
                .as_deref(),
            Some("placeholderLabel")
        );
    }
}
