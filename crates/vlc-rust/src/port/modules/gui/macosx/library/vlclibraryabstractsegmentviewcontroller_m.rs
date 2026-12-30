//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryAbstractSegmentViewController.m`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/library/VLCLibraryAbstractSegmentViewController.m` (and `.h`)
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Author: Claudio Cambra `<developer@claudiocambra.com>`
//! - License: GPL-2.0-or-later

use std::sync::{Arc, Weak};

use crate::prelude::*;

/// Pure-Rust representation of an AppKit `NSView` node referenced by the macOS library UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsViewHandle {
    pub identifier: String,
    pub hidden: bool,
}

impl NsViewHandle {
    /// Creates a new visible view handle with the given identifier.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            hidden: false,
        }
    }
}

/// Pure-Rust representation of an AppKit `NSImageView` placeholder outlet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsImageViewHandle {
    pub view: NsViewHandle,
    pub image_name: Option<String>,
}

impl NsImageViewHandle {
    /// Creates a new image view handle with the given identifier and optional image name.
    pub fn new(identifier: impl Into<String>, image_name: Option<String>) -> Self {
        Self {
            view: NsViewHandle::new(identifier),
            image_name,
        }
    }
}

/// Pure-Rust representation of an AppKit `NSTextField` placeholder label outlet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsTextFieldHandle {
    pub view: NsViewHandle,
    pub string_value: String,
}

impl NsTextFieldHandle {
    /// Creates a new text field handle with the given identifier and initial text value.
    pub fn new(identifier: impl Into<String>, string_value: impl Into<String>) -> Self {
        Self {
            view: NsViewHandle::new(identifier),
            string_value: string_value.into(),
        }
    }
}

/// Pure-Rust model of `VLCLibraryWindow` outlets wired into segment view controllers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryWindow {
    pub library_target_view: Arc<NsViewHandle>,
    pub empty_library_view: Arc<NsViewHandle>,
    pub placeholder_image_view: Arc<NsImageViewHandle>,
    pub placeholder_label: Arc<NsTextFieldHandle>,
}

impl VlcLibraryWindow {
    /// Constructs a `VlcLibraryWindow` outlet bundle from its four child view references.
    pub fn new(
        library_target_view: Arc<NsViewHandle>,
        empty_library_view: Arc<NsViewHandle>,
        placeholder_image_view: Arc<NsImageViewHandle>,
        placeholder_label: Arc<NsTextFieldHandle>,
    ) -> Self {
        Self {
            library_target_view,
            empty_library_view,
            placeholder_image_view,
            placeholder_label,
        }
    }
}

impl Default for VlcLibraryWindow {
    fn default() -> Self {
        Self {
            library_target_view: Arc::new(NsViewHandle::new("libraryTargetView")),
            empty_library_view: Arc::new(NsViewHandle::new("emptyLibraryView")),
            placeholder_image_view: Arc::new(NsImageViewHandle::new("placeholderImageView", None)),
            placeholder_label: Arc::new(NsTextFieldHandle::new("placeholderLabel", "")),
        }
    }
}

/// Behavioral contract for macOS library segment view controllers.
pub trait LibrarySegmentViewController {
    /// Returns the toolbar section title associated with `view`, if any.
    fn toolbar_section_title_for_view(&self, view: Option<&NsViewHandle>) -> Option<String> {
        let _ = view;
        None
    }
}

/// Abstract base controller for macOS library segments (`VLCLibraryAbstractSegmentViewController`).
///
/// Mirrors the `@property (readonly, weak)` outlets from the Objective-C implementation by
/// storing [`Weak`] handles to the owning `VLCLibraryWindow` and its placeholder/target views.
#[derive(Debug, Clone)]
pub struct VlcLibraryAbstractSegmentViewController {
    library_window: Weak<VlcLibraryWindow>,
    library_target_view: Weak<NsViewHandle>,
    empty_library_view: Weak<NsViewHandle>,
    placeholder_image_view: Weak<NsImageViewHandle>,
    placeholder_label: Weak<NsTextFieldHandle>,
}

impl VlcLibraryAbstractSegmentViewController {
    /// Ports `-[VLCLibraryAbstractSegmentViewController initWithLibraryWindow:]`.
    ///
    /// Enforces the upstream `NSParameterAssert(libraryWindow)` precondition by returning
    /// `Err(VlcError::InvalidArg)` when `library_window` is `None`.
    pub fn init_with_library_window(library_window: Option<&Arc<VlcLibraryWindow>>) -> VlcResult<Self> {
        let window = library_window.ok_or_else(|| {
            VlcError::InvalidArg("libraryWindow must not be nil".to_owned())
        })?;
        Ok(Self::from_library_window(window))
    }

    /// Infallible constructor when a non-null `Arc<VlcLibraryWindow>` reference is already held.
    pub fn from_library_window(library_window: &Arc<VlcLibraryWindow>) -> Self {
        Self {
            library_window: Arc::downgrade(library_window),
            library_target_view: Arc::downgrade(&library_window.library_target_view),
            empty_library_view: Arc::downgrade(&library_window.empty_library_view),
            placeholder_image_view: Arc::downgrade(&library_window.placeholder_image_view),
            placeholder_label: Arc::downgrade(&library_window.placeholder_label),
        }
    }

    /// Upgrades and returns the weak `libraryWindow` reference if still alive.
    pub fn library_window(&self) -> Option<Arc<VlcLibraryWindow>> {
        self.library_window.upgrade()
    }

    /// Upgrades and returns the weak `libraryTargetView` reference if still alive.
    pub fn library_target_view(&self) -> Option<Arc<NsViewHandle>> {
        self.library_target_view.upgrade()
    }

    /// Upgrades and returns the weak `emptyLibraryView` reference if still alive.
    pub fn empty_library_view(&self) -> Option<Arc<NsViewHandle>> {
        self.empty_library_view.upgrade()
    }

    /// Upgrades and returns the weak `placeholderImageView` reference if still alive.
    pub fn placeholder_image_view(&self) -> Option<Arc<NsImageViewHandle>> {
        self.placeholder_image_view.upgrade()
    }

    /// Upgrades and returns the weak `placeholderLabel` reference if still alive.
    pub fn placeholder_label(&self) -> Option<Arc<NsTextFieldHandle>> {
        self.placeholder_label.upgrade()
    }

    /// Ports `-[VLCLibraryAbstractSegmentViewController toolbarSectionTitleForView:]`.
    ///
    /// The abstract base implementation always returns `None` (`nil` in Objective-C); concrete
    /// subclasses override [`LibrarySegmentViewController::toolbar_section_title_for_view`].
    pub fn toolbar_section_title_for_view(&self, view: Option<&NsViewHandle>) -> Option<String> {
        let _ = view;
        None
    }
}

impl LibrarySegmentViewController for VlcLibraryAbstractSegmentViewController {
    fn toolbar_section_title_for_view(&self, view: Option<&NsViewHandle>) -> Option<String> {
        Self::toolbar_section_title_for_view(self, view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_rejects_nil_library_window() {
        let err = VlcLibraryAbstractSegmentViewController::init_with_library_window(None)
            .expect_err("None library window should fail NSParameterAssert check");
        assert_eq!(
            err,
            VlcError::InvalidArg("libraryWindow must not be nil".to_owned())
        );
    }

    #[test]
    fn init_binds_weak_outlets_from_library_window() {
        let window = Arc::new(VlcLibraryWindow::new(
            Arc::new(NsViewHandle::new("target")),
            Arc::new(NsViewHandle::new("empty")),
            Arc::new(NsImageViewHandle::new("img", Some("vlc".to_owned()))),
            Arc::new(NsTextFieldHandle::new("label", "No media")),
        ));

        let controller = VlcLibraryAbstractSegmentViewController::init_with_library_window(Some(&window))
            .expect("valid library window should initialize controller");

        assert_eq!(
            controller.library_target_view().as_deref().map(|v| v.identifier.as_str()),
            Some("target")
        );
        assert_eq!(
            controller.empty_library_view().as_deref().map(|v| v.identifier.as_str()),
            Some("empty")
        );
        assert_eq!(
            controller
                .placeholder_image_view()
                .as_deref()
                .and_then(|v| v.image_name.as_deref()),
            Some("vlc")
        );
        assert_eq!(
            controller.placeholder_label().as_deref().map(|v| v.string_value.as_str()),
            Some("No media")
        );
        assert!(controller.library_window().is_some());
    }

    #[test]
    fn weak_outlets_release_when_window_is_dropped() {
        let window = Arc::new(VlcLibraryWindow::default());
        let controller = VlcLibraryAbstractSegmentViewController::from_library_window(&window);
        drop(window);

        assert!(controller.library_window().is_none());
        assert!(controller.library_target_view().is_none());
        assert!(controller.empty_library_view().is_none());
        assert!(controller.placeholder_image_view().is_none());
        assert!(controller.placeholder_label().is_none());
    }

    #[test]
    fn toolbar_section_title_for_view_returns_none() {
        let window = Arc::new(VlcLibraryWindow::default());
        let controller = VlcLibraryAbstractSegmentViewController::from_library_window(&window);
        let sample_view = NsViewHandle::new("segmentView");

        assert_eq!(controller.toolbar_section_title_for_view(None), None);
        assert_eq!(
            controller.toolbar_section_title_for_view(Some(&sample_view)),
            None
        );
        assert_eq!(
            <VlcLibraryAbstractSegmentViewController as LibrarySegmentViewController>::toolbar_section_title_for_view(
                &controller,
                Some(&sample_view),
            ),
            None
        );
    }
}
