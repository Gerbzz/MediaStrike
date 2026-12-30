//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryWindowPlayQueueSidebarViewController.h`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryWindowPlayQueueSidebarViewController.h`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`);
//!   compatible with upstream VLC `LGPL-2.1-or-later` / `GPL-2.0-or-later` provenance.
//!
//! Declares the pure-Rust equivalent of `@class VLCLibraryWindow` (forward-declared
//! collaborator handle) and `@interface VLCLibraryWindowPlayQueueSidebarViewController`,
//! including initialization with a non-null library window and the mutable
//! `mainVideoModeEnabled` property.

use std::fmt;
use std::sync::{Arc, Weak};

use crate::prelude::*;

/// Pure-Rust handle for the forward-declared `@class VLCLibraryWindow`
/// referenced by [`VlcLibraryWindowPlayQueueSidebarViewController`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryWindow {
    /// Stable identifier for the library window instance.
    pub window_id: u64,
    /// Human-readable window title.
    pub title: String,
    /// Whether the library window currently has an active video presentation.
    pub video_active: bool,
}

impl Default for VlcLibraryWindow {
    fn default() -> Self {
        Self::new(0, "VLC Library")
    }
}

impl VlcLibraryWindow {
    /// Creates a new [`VlcLibraryWindow`] handle with the given identifier and title.
    pub fn new(window_id: u64, title: impl Into<String>) -> Self {
        Self {
            window_id,
            title: title.into(),
            video_active: false,
        }
    }

    /// Returns a builder-updated copy with `video_active` configured.
    pub fn with_video_active(mut self, video_active: bool) -> Self {
        self.video_active = video_active;
        self
    }
}

/// Trait capturing the public interface declared in
/// `VLCLibraryWindowPlayQueueSidebarViewController.h`.
pub trait VlcLibraryWindowPlayQueueSidebarViewControlling {
    /// Returns whether main video mode is enabled
    /// (`@property (nonatomic) BOOL mainVideoModeEnabled`).
    fn main_video_mode_enabled(&self) -> bool;

    /// Updates whether main video mode is enabled
    /// (`@property (nonatomic) BOOL mainVideoModeEnabled`).
    fn set_main_video_mode_enabled(&mut self, enabled: bool);

    /// Returns a strong reference to the owning [`VlcLibraryWindow`] if it is still alive.
    fn library_window(&self) -> Option<Arc<VlcLibraryWindow>>;
}

/// Safe pure-Rust port of
/// `@interface VLCLibraryWindowPlayQueueSidebarViewController : NSViewController`.
#[derive(Debug, Clone)]
pub struct VlcLibraryWindowPlayQueueSidebarViewController {
    library_window: Weak<VlcLibraryWindow>,
    main_video_mode_enabled: bool,
    view_loaded: bool,
}

impl VlcLibraryWindowPlayQueueSidebarViewController {
    /// Ports `- (instancetype)initWithLibraryWindow:(VLCLibraryWindow *)libraryWindow`.
    ///
    /// Retains a weak reference to `library_window` and initializes
    /// `main_video_mode_enabled` to `false`.
    pub fn init_with_library_window(library_window: &Arc<VlcLibraryWindow>) -> Self {
        Self {
            library_window: Arc::downgrade(library_window),
            main_video_mode_enabled: false,
            view_loaded: false,
        }
    }

    /// Checked initializer enforcing `NS_ASSUME_NONNULL_BEGIN` for `libraryWindow`.
    ///
    /// Returns [`VlcError::InvalidArg`] when `library_window` is `None`.
    pub fn try_init_with_library_window(
        library_window: Option<&Arc<VlcLibraryWindow>>,
    ) -> VlcResult<Self> {
        let window = library_window.ok_or_else(|| {
            VlcError::InvalidArg("libraryWindow must not be null".to_owned())
        })?;
        Ok(Self::init_with_library_window(window))
    }

    /// Convenience alias for [`Self::init_with_library_window`].
    pub fn new(library_window: &Arc<VlcLibraryWindow>) -> Self {
        Self::init_with_library_window(library_window)
    }

    /// Returns whether main video mode is enabled
    /// (`@property (nonatomic) BOOL mainVideoModeEnabled`).
    pub fn main_video_mode_enabled(&self) -> bool {
        self.main_video_mode_enabled
    }

    /// Sets whether main video mode is enabled
    /// (`@property (nonatomic) BOOL mainVideoModeEnabled`).
    pub fn set_main_video_mode_enabled(&mut self, enabled: bool) {
        self.main_video_mode_enabled = enabled;
    }

    /// Returns a strong handle to the owning [`VlcLibraryWindow`] if still alive.
    pub fn library_window(&self) -> Option<Arc<VlcLibraryWindow>> {
        self.library_window.upgrade()
    }

    /// Returns whether the underlying `NSViewController` view has been loaded.
    pub fn is_view_loaded(&self) -> bool {
        self.view_loaded
    }

    /// Marks the underlying `NSViewController` view as loaded or unloaded.
    pub fn set_view_loaded(&mut self, loaded: bool) {
        self.view_loaded = loaded;
    }
}

impl VlcLibraryWindowPlayQueueSidebarViewControlling
    for VlcLibraryWindowPlayQueueSidebarViewController
{
    fn main_video_mode_enabled(&self) -> bool {
        Self::main_video_mode_enabled(self)
    }

    fn set_main_video_mode_enabled(&mut self, enabled: bool) {
        Self::set_main_video_mode_enabled(self, enabled)
    }

    fn library_window(&self) -> Option<Arc<VlcLibraryWindow>> {
        Self::library_window(self)
    }
}

impl fmt::Display for VlcLibraryWindowPlayQueueSidebarViewController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VlcLibraryWindowPlayQueueSidebarViewController(has_window={}, main_video_mode_enabled={}, view_loaded={})",
            self.library_window.strong_count() > 0,
            self.main_video_mode_enabled,
            self.view_loaded,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_with_library_window_sets_defaults_and_rejects_none() {
        let err = VlcLibraryWindowPlayQueueSidebarViewController::try_init_with_library_window(None)
            .expect_err("null libraryWindow must be rejected");
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let window = Arc::new(VlcLibraryWindow::new(42, "Media Library"));
        let controller = VlcLibraryWindowPlayQueueSidebarViewController::try_init_with_library_window(
            Some(&window),
        )
        .expect("valid libraryWindow must initialize");

        assert!(!controller.main_video_mode_enabled());
        assert!(!controller.is_view_loaded());
        let upgraded = controller.library_window().expect("window should be alive");
        assert!(Arc::ptr_eq(&upgraded, &window));
        assert_eq!(upgraded.window_id, 42);
        assert_eq!(upgraded.title, "Media Library");
    }

    #[test]
    fn main_video_mode_enabled_toggles_via_struct_and_trait() {
        let window = Arc::new(VlcLibraryWindow::default().with_video_active(true));
        let mut controller = VlcLibraryWindowPlayQueueSidebarViewController::new(&window);

        assert!(!controller.main_video_mode_enabled());
        controller.set_main_video_mode_enabled(true);
        assert!(controller.main_video_mode_enabled());

        let iface: &mut dyn VlcLibraryWindowPlayQueueSidebarViewControlling = &mut controller;
        assert!(iface.main_video_mode_enabled());
        iface.set_main_video_mode_enabled(false);
        assert!(!iface.main_video_mode_enabled());
        assert!(iface.library_window().is_some_and(|w| w.video_active));
    }

    #[test]
    fn weak_library_window_clears_on_drop_and_display_reflects_state() {
        let window = Arc::new(VlcLibraryWindow::new(7, "Play Queue Host"));
        let mut controller =
            VlcLibraryWindowPlayQueueSidebarViewController::init_with_library_window(&window);
        controller.set_main_video_mode_enabled(true);
        controller.set_view_loaded(true);

        assert_eq!(
            controller.to_string(),
            "VlcLibraryWindowPlayQueueSidebarViewController(has_window=true, main_video_mode_enabled=true, view_loaded=true)"
        );

        drop(window);

        assert!(controller.library_window().is_none());
        assert_eq!(
            controller.to_string(),
            "VlcLibraryWindowPlayQueueSidebarViewController(has_window=false, main_video_mode_enabled=true, view_loaded=true)"
        );
    }
}
