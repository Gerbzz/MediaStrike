//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/VLCConnectToServerDialog.h`.
//!
//! Upstream header: `modules/gui/macosx/windows/VLCConnectToServerDialog.h`
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne <fkuehne -at- videolan.org>
//! License: GPL-2.0-or-later (upstream GNU General Public License v2 or later).
//!
//! Ported to safe pure Rust without Cocoa/AppKit FFI dependencies.

#[allow(unused_imports)]
use crate::prelude::*;

/// Interface contract mirroring `@interface VLCConnectToServerDialog : NSObject`.
pub trait ConnectToServerDialogProtocol {
    /// Mirrors `- (void)show;` on `VLCConnectToServerDialog`.
    fn show(&mut self);
}

/// Pure-Rust representation of `VLCConnectToServerDialog` (`NSObject` subclass).
///
/// Upstream `VLCConnectToServerDialog.h` exposes `- (void)show;` inside an
/// `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END` block to display the
/// macOS "Connect to Server" dialog window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct VLCConnectToServerDialog {
    visible: bool,
    show_count: u64,
}

/// Idiomatic Rust CamelCase alias for [`VLCConnectToServerDialog`].
pub type VlcConnectToServerDialog = VLCConnectToServerDialog;

impl VLCConnectToServerDialog {
    /// Creates a new, initially hidden `VLCConnectToServerDialog` instance.
    pub const fn new() -> Self {
        Self {
            visible: false,
            show_count: 0,
        }
    }

    /// Presents the "Connect to Server" dialog (`- (void)show;`).
    pub fn show(&mut self) {
        self.visible = true;
        self.show_count = self.show_count.saturating_add(1);
    }

    /// Hides the dialog window when dismissed.
    pub fn close(&mut self) {
        self.visible = false;
    }

    /// Returns whether the dialog is currently presented.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Returns how many times [`Self::show`] has been invoked.
    pub const fn show_count(&self) -> u64 {
        self.show_count
    }
}

impl ConnectToServerDialogProtocol for VLCConnectToServerDialog {
    fn show(&mut self) {
        VLCConnectToServerDialog::show(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_dialog_starts_hidden() {
        let dialog = VLCConnectToServerDialog::new();
        assert!(!dialog.is_visible());
        assert_eq!(dialog.show_count(), 0);
        assert_eq!(dialog, VlcConnectToServerDialog::default());
    }

    #[test]
    fn show_presents_dialog_and_tracks_count() {
        let mut dialog = VLCConnectToServerDialog::new();
        dialog.show();
        assert!(dialog.is_visible());
        assert_eq!(dialog.show_count(), 1);

        dialog.show();
        assert!(dialog.is_visible());
        assert_eq!(dialog.show_count(), 2);

        dialog.close();
        assert!(!dialog.is_visible());
        assert_eq!(dialog.show_count(), 2);
    }

    #[test]
    fn protocol_trait_dispatches_show() {
        let mut dialog = VlcConnectToServerDialog::new();
        let iface: &mut dyn ConnectToServerDialogProtocol = &mut dialog;
        iface.show();
        assert!(dialog.is_visible());
        assert_eq!(dialog.show_count(), 1);
    }
}
