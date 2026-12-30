//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/preferences/VLCSimplePrefsWindow.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/preferences/VLCSimplePrefsWindow.m`
//! - Copyright (C) 2008-2014 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne `<fkuehne at videolan dot org>`
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   LGPL-2.1-or-later compatible VideoLAN project source.

#[allow(unused_imports)]
use crate::prelude::*;

/// Pure-Rust representation of `VLCSimplePrefsWindow` (`NSWindow` subclass).
///
/// Upstream overrides `- (BOOL)acceptsFirstResponder` to return `YES` so the
/// Simple Preferences window can become the first responder for keyboard and
/// responder-chain events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VLCSimplePrefsWindow {
    first_responder: bool,
}

/// Idiomatic Rust case alias for [`VLCSimplePrefsWindow`].
pub type VlcSimplePrefsWindow = VLCSimplePrefsWindow;

impl VLCSimplePrefsWindow {
    /// Upstream constant return value of `-[VLCSimplePrefsWindow acceptsFirstResponder]`.
    pub const ACCEPTS_FIRST_RESPONDER: bool = true;

    /// Creates a new [`VLCSimplePrefsWindow`] instance.
    pub const fn new() -> Self {
        Self {
            first_responder: false,
        }
    }

    /// Mirrors `-[VLCSimplePrefsWindow acceptsFirstResponder]`.
    ///
    /// Always returns `true` (`YES`).
    pub const fn accepts_first_responder(&self) -> bool {
        Self::ACCEPTS_FIRST_RESPONDER
    }

    /// Attempts to make this window the first responder.
    ///
    /// Succeeds whenever [`Self::accepts_first_responder`] returns `true`.
    pub fn become_first_responder(&mut self) -> bool {
        if self.accepts_first_responder() {
            self.first_responder = true;
            true
        } else {
            false
        }
    }

    /// Resigns first-responder status on this window.
    pub fn resign_first_responder(&mut self) -> bool {
        self.first_responder = false;
        true
    }

    /// Returns `true` if this window currently holds first-responder status.
    pub const fn is_first_responder(&self) -> bool {
        self.first_responder
    }
}

/// Pure-Rust representation of `VLCSimplePrefsClipView` (`NSClipView` subclass).
///
/// Upstream overrides `- (BOOL)isFlipped` to return `YES` so the clip view's
/// coordinate origin is at the top-left corner and content scrolls from top to
/// bottom rather than Cocoa's default bottom-left origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VLCSimplePrefsClipView {
    _private: (),
}

/// Idiomatic Rust case alias for [`VLCSimplePrefsClipView`].
pub type VlcSimplePrefsClipView = VLCSimplePrefsClipView;

impl VLCSimplePrefsClipView {
    /// Upstream constant return value of `-[VLCSimplePrefsClipView isFlipped]`.
    pub const IS_FLIPPED: bool = true;

    /// Creates a new [`VLCSimplePrefsClipView`] instance.
    pub const fn new() -> Self {
        Self { _private: () }
    }

    /// Mirrors `-[VLCSimplePrefsClipView isFlipped]`.
    ///
    /// Always returns `true` (`YES`), indicating a top-left flipped coordinate system.
    pub const fn is_flipped(&self) -> bool {
        Self::IS_FLIPPED
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_prefs_window_accepts_first_responder() {
        let mut window = VLCSimplePrefsWindow::new();
        assert!(VLCSimplePrefsWindow::ACCEPTS_FIRST_RESPONDER);
        assert!(window.accepts_first_responder());
        assert!(!window.is_first_responder());

        assert!(window.become_first_responder());
        assert!(window.is_first_responder());

        assert!(window.resign_first_responder());
        assert!(!window.is_first_responder());
    }

    #[test]
    fn simple_prefs_clip_view_is_flipped() {
        let clip_view = VLCSimplePrefsClipView::new();
        assert!(VLCSimplePrefsClipView::IS_FLIPPED);
        assert!(clip_view.is_flipped());
        assert_eq!(clip_view, VLCSimplePrefsClipView::default());
    }

    #[test]
    fn type_aliases_match_primary_structs() {
        let win: VlcSimplePrefsWindow = VLCSimplePrefsWindow::default();
        let clip: VlcSimplePrefsClipView = VLCSimplePrefsClipView::default();
        assert!(win.accepts_first_responder());
        assert!(clip.is_flipped());
    }
}
