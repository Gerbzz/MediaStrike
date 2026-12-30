//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/main/VLCApplication.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/main/VLCApplication.h` (MacOS X interface module)
//! - Copyright (C) 2002-2016 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later
//!
//! This module provides a safe, self-contained Rust representation of the
//! `VLCApplication` Cocoa application interface, its `intf_thread_t` handle,
//! and its unscaled application icon / winter-holiday theming properties.

#[allow(unused_imports)]
use crate::prelude::*;

use std::thread::{self, ThreadId};

/// Default asset name for the standard unscaled VLC application icon.
pub const VLC_APP_ICON_STANDARD_NAME: &str = "VLC";

/// Asset name for the winter-holidays (e.g. Christmas) unscaled VLC icon.
pub const VLC_APP_ICON_WINTER_HOLIDAYS_NAME: &str = "VLC-Xmas";

/// Forward-declared upstream `intf_thread_t` interface thread descriptor.
///
/// In upstream `VLCApplication.h`, `VLCApplication` holds a reference to
/// `intf_thread_t *` configured via `- (void)setIntf:(intf_thread_t *)intf`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntfThread {
    /// Unique identifier for the interface thread instance.
    pub id: u64,
    /// Human-readable module/interface name (e.g. `"macosx"`).
    pub name: String,
    /// Whether the interface thread is currently active.
    pub active: bool,
}

impl IntfThread {
    /// Creates a new active interface thread descriptor.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            active: true,
        }
    }

    /// Returns the interface thread identifier.
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Returns the interface module name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns whether the interface thread is marked active.
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Updates the active state of the interface thread.
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }
}

/// Visual theme variant selected for the application icon.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AppIconTheme {
    /// Default VLC application icon.
    #[default]
    Standard,
    /// Special winter-holidays icon variant (e.g. Christmas theming).
    WinterHolidays,
}

/// Pure-Rust representation of an unscaled `NSImage *` returned by
/// `VLCApplication.vlcAppIconImage`.
///
/// Contrary to `NSApplication.applicationIconImage`, this image is kept
/// unscaled so it remains suitable for high-resolution display contexts such as
/// the About window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcAppIconImage {
    /// Resource name of the icon image.
    pub resource_name: String,
    /// Theme variant represented by this icon.
    pub theme: AppIconTheme,
    /// Indicates whether the image preserves its full unscaled resolution.
    pub unscaled: bool,
}

impl VlcAppIconImage {
    /// Constructs the unscaled application icon matching `winter_holidays_theming`.
    pub fn for_theming(winter_holidays_theming: bool) -> Self {
        if winter_holidays_theming {
            Self {
                resource_name: VLC_APP_ICON_WINTER_HOLIDAYS_NAME.to_owned(),
                theme: AppIconTheme::WinterHolidays,
                unscaled: true,
            }
        } else {
            Self {
                resource_name: VLC_APP_ICON_STANDARD_NAME.to_owned(),
                theme: AppIconTheme::Standard,
                unscaled: true,
            }
        }
    }

    /// Returns the image resource name.
    pub fn resource_name(&self) -> &str {
        &self.resource_name
    }

    /// Returns the active icon theme.
    pub const fn theme(&self) -> AppIconTheme {
        self.theme
    }

    /// Returns `true` when the image is unscaled (suitable for the About window).
    pub const fn is_unscaled(&self) -> bool {
        self.unscaled
    }
}

/// Port of `@interface VLCApplication : NSApplication`.
///
/// Provides access to the unscaled `vlcAppIconImage`, the read-only
/// `winterHolidaysTheming` flag, and the `setIntf:` interface-thread binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcApplication {
    vlc_app_icon_image: VlcAppIconImage,
    winter_holidays_theming: bool,
    intf: Option<IntfThread>,
    main_thread_id: ThreadId,
}

impl Default for VlcApplication {
    fn default() -> Self {
        Self::new(false)
    }
}

impl VlcApplication {
    /// Creates a new `VlcApplication` bound to the calling thread as its main thread.
    pub fn new(winter_holidays_theming: bool) -> Self {
        Self {
            vlc_app_icon_image: VlcAppIconImage::for_theming(winter_holidays_theming),
            winter_holidays_theming,
            intf: None,
            main_thread_id: thread::current().id(),
        }
    }

    /// Returns the current unscaled VLC App icon image (`vlcAppIconImage`).
    ///
    /// Upstream notes this is adjusted for occasions like Christmas and is not
    /// scaled down so it remains suitable for contexts like the About window.
    /// Callers must invoke this from the main thread; see
    /// [`Self::vlc_app_icon_image_checked`] for runtime thread verification.
    pub fn vlc_app_icon_image(&self) -> &VlcAppIconImage {
        &self.vlc_app_icon_image
    }

    /// Main-thread-checked variant of [`Self::vlc_app_icon_image`].
    ///
    /// Returns [`VlcError::Generic`] if called from a thread other than the
    /// main thread that initialized `VlcApplication`.
    pub fn vlc_app_icon_image_checked(&self) -> VlcResult<&VlcAppIconImage> {
        if thread::current().id() != self.main_thread_id {
            return Err(VlcError::Generic(
                "vlcAppIconImage must be called from the main thread only".to_owned(),
            ));
        }
        Ok(&self.vlc_app_icon_image)
    }

    /// Returns whether winter-holiday theming is enabled (`winterHolidaysTheming`).
    pub const fn winter_holidays_theming(&self) -> bool {
        self.winter_holidays_theming
    }

    /// Sets or clears the associated interface thread (`- (void)setIntf:(intf_thread_t *)intf`).
    pub fn set_intf(&mut self, intf: Option<IntfThread>) {
        self.intf = intf;
    }

    /// Returns the currently bound interface thread, if any.
    pub fn intf(&self) -> Option<&IntfThread> {
        self.intf.as_ref()
    }

    /// Returns the [`ThreadId`] considered the main thread for this application.
    pub const fn main_thread_id(&self) -> ThreadId {
        self.main_thread_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn default_application_uses_standard_unscaled_icon() {
        let app = VlcApplication::default();
        assert!(!app.winter_holidays_theming());
        assert!(app.intf().is_none());

        let icon = app.vlc_app_icon_image_checked().expect("called on main thread");
        assert_eq!(icon.resource_name(), VLC_APP_ICON_STANDARD_NAME);
        assert_eq!(icon.theme(), AppIconTheme::Standard);
        assert!(icon.is_unscaled());
    }

    #[test]
    fn winter_holidays_theming_selects_special_icon() {
        let app = VlcApplication::new(true);
        assert!(app.winter_holidays_theming());

        let icon = app.vlc_app_icon_image();
        assert_eq!(icon.resource_name(), VLC_APP_ICON_WINTER_HOLIDAYS_NAME);
        assert_eq!(icon.theme(), AppIconTheme::WinterHolidays);
        assert!(icon.is_unscaled());
    }

    #[test]
    fn set_intf_attaches_and_replaces_interface_thread() {
        let mut app = VlcApplication::default();
        let intf1 = IntfThread::new(1, "macosx");
        app.set_intf(Some(intf1.clone()));
        assert_eq!(app.intf(), Some(&intf1));
        assert_eq!(app.intf().map(IntfThread::id), Some(1));
        assert_eq!(app.intf().map(IntfThread::name), Some("macosx"));
        assert_eq!(app.intf().map(IntfThread::is_active), Some(true));

        let mut intf2 = IntfThread::new(2, "macosx-test");
        intf2.set_active(false);
        app.set_intf(Some(intf2.clone()));
        assert_eq!(app.intf(), Some(&intf2));
        assert_eq!(app.intf().map(IntfThread::is_active), Some(false));

        app.set_intf(None);
        assert!(app.intf().is_none());
    }

    #[test]
    fn vlc_app_icon_image_checked_rejects_background_thread() {
        let app = VlcApplication::new(false);
        let handle = thread::spawn(move || app.vlc_app_icon_image_checked().is_err());
        let rejected = handle.join().expect("worker thread completed");
        assert!(rejected);
    }
}
