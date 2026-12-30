//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/NSWindow+VLCAdditions.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/extensions/NSWindow+VLCAdditions.m` (and `NSWindow+VLCAdditions.h`)
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later
//!
//! Provides the `NSWindow (Helpers)` / `NSWindow (VLCAdditions)` `titlebarHeight`
//! extension, which resolves the window's `NSWindowCloseButton` standard button,
//! accesses its `superview` (`titlebarView`), and returns `titlebarView.frame.size.height`.

use std::collections::HashMap;

use crate::prelude::{VlcError, VlcResult};

/// Cocoa floating-point coordinate type (`CGFloat` on 64-bit macOS).
pub type CgFloat = f64;

/// 2D point in AppKit coordinates (`NSPoint`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsPoint {
    pub x: CgFloat,
    pub y: CgFloat,
}

impl NsPoint {
    /// Creates a new `NsPoint`.
    pub const fn new(x: CgFloat, y: CgFloat) -> Self {
        Self { x, y }
    }
}

/// 2D size in AppKit coordinates (`NSSize`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsSize {
    pub width: CgFloat,
    pub height: CgFloat,
}

impl NsSize {
    /// Creates a new `NsSize`.
    pub const fn new(width: CgFloat, height: CgFloat) -> Self {
        Self { width, height }
    }
}

/// Rectangle in AppKit coordinates (`NSRect`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    /// Creates a new `NsRect` from origin coordinates and dimensions.
    pub const fn new(x: CgFloat, y: CgFloat, width: CgFloat, height: CgFloat) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }
}

/// Standard window button identifiers (`NSWindowButton`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NsWindowButton {
    /// `NSWindowCloseButton`
    CloseButton,
    /// `NSWindowMiniaturizeButton`
    MiniaturizeButton,
    /// `NSWindowZoomButton`
    ZoomButton,
    /// `NSWindowToolbarButton`
    ToolbarButton,
    /// `NSWindowDocumentIconButton`
    DocumentIconButton,
    /// `NSWindowDocumentVersionsButton`
    DocumentVersionsButton,
}

/// Minimal pure-Rust representation of an AppKit `NSView` with frame geometry
/// and an optional parent `superview`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NsView {
    pub frame: NsRect,
    pub superview: Option<Box<NsView>>,
}

impl NsView {
    /// Creates a standalone `NsView` with the given frame and no superview.
    pub const fn new(frame: NsRect) -> Self {
        Self {
            frame,
            superview: None,
        }
    }

    /// Creates an `NsView` attached to the given parent `superview`.
    pub fn with_superview(frame: NsRect, superview: NsView) -> Self {
        Self {
            frame,
            superview: Some(Box::new(superview)),
        }
    }
}

/// Minimal pure-Rust representation of an AppKit `NSWindow` holding its
/// standard window buttons.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NsWindow {
    pub frame: NsRect,
    standard_buttons: HashMap<NsWindowButton, NsView>,
}

impl NsWindow {
    /// Creates an empty `NsWindow` with the given frame.
    pub fn new(frame: NsRect) -> Self {
        Self {
            frame,
            standard_buttons: HashMap::new(),
        }
    }

    /// Convenience constructor that configures an `NsWindow` with a titlebar
    /// view of `height` hosting `NsWindowButton::CloseButton`.
    pub fn with_titlebar_height(frame: NsRect, height: CgFloat) -> Self {
        let mut window = Self::new(frame);
        let titlebar_view = NsView::new(NsRect::new(0.0, 0.0, frame.size.width, height));
        let close_button =
            NsView::with_superview(NsRect::new(7.0, 6.0, 12.0, 12.0), titlebar_view);
        window.set_standard_window_button(NsWindowButton::CloseButton, close_button);
        window
    }

    /// Mirrors `-[NSWindow standardWindowButton:]`.
    pub fn standard_window_button(&self, kind: NsWindowButton) -> Option<&NsView> {
        self.standard_buttons.get(&kind)
    }

    /// Registers or replaces a standard window button view on this window.
    pub fn set_standard_window_button(&mut self, kind: NsWindowButton, button: NsView) {
        self.standard_buttons.insert(kind, button);
    }

    /// Removes a standard window button view from this window.
    pub fn remove_standard_window_button(&mut self, kind: NsWindowButton) -> Option<NsView> {
        self.standard_buttons.remove(&kind)
    }

    /// Mirrors `-[NSWindow(Helpers) titlebarHeight]`:
    /// resolves `[self standardWindowButton:NSWindowCloseButton].superview`
    /// and returns `titlebarView.frame.size.height` (`0.0` on nil).
    pub fn titlebar_height(&self) -> CgFloat {
        <Self as NsWindowVlcAdditions>::titlebar_height(self)
    }

    /// Checked variant of [`Self::titlebar_height`] returning `VlcError::NoObj`
    /// if either `CloseButton` or its `superview` (`titlebarView`) is absent.
    pub fn try_titlebar_height(&self) -> VlcResult<CgFloat> {
        let close_button = self
            .standard_window_button(NsWindowButton::CloseButton)
            .ok_or(VlcError::NoObj)?;
        let titlebar_view = close_button.superview.as_deref().ok_or(VlcError::NoObj)?;
        Ok(titlebar_view.frame.size.height)
    }
}

/// Pure-Rust trait corresponding to the Objective-C category
/// `@interface NSWindow (VLCAdditions)` / `@implementation NSWindow (Helpers)`.
pub trait NsWindowVlcAdditions {
    /// Returns the height of the window's titlebar view obtained via the
    /// `NSWindowCloseButton`'s `superview`, or `0.0` if unavailable.
    fn titlebar_height(&self) -> CgFloat;
}

impl NsWindowVlcAdditions for NsWindow {
    fn titlebar_height(&self) -> CgFloat {
        self.standard_window_button(NsWindowButton::CloseButton)
            .and_then(|button| button.superview.as_deref())
            .map(|titlebar_view| titlebar_view.frame.size.height)
            .unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titlebar_height_reads_close_button_superview_height() {
        let mut window = NsWindow::new(NsRect::new(0.0, 0.0, 1280.0, 720.0));
        let titlebar_view = NsView::new(NsRect::new(0.0, 692.0, 1280.0, 28.0));
        let close_button =
            NsView::with_superview(NsRect::new(8.0, 8.0, 12.0, 12.0), titlebar_view);
        window.set_standard_window_button(NsWindowButton::CloseButton, close_button);

        // Ensure another standard button with a different superview height is ignored.
        let other_superview = NsView::new(NsRect::new(0.0, 0.0, 100.0, 64.0));
        window.set_standard_window_button(
            NsWindowButton::ZoomButton,
            NsView::with_superview(NsRect::new(48.0, 8.0, 12.0, 12.0), other_superview),
        );

        assert_eq!(window.titlebar_height(), 28.0);
        assert_eq!(
            <NsWindow as NsWindowVlcAdditions>::titlebar_height(&window),
            28.0
        );
        assert_eq!(window.try_titlebar_height(), Ok(28.0));
    }

    #[test]
    fn titlebar_height_returns_zero_when_close_button_missing() {
        let mut window = NsWindow::new(NsRect::new(0.0, 0.0, 800.0, 600.0));
        let other_superview = NsView::new(NsRect::new(0.0, 0.0, 800.0, 40.0));
        window.set_standard_window_button(
            NsWindowButton::MiniaturizeButton,
            NsView::with_superview(NsRect::new(28.0, 8.0, 12.0, 12.0), other_superview),
        );

        assert_eq!(window.titlebar_height(), 0.0);
        assert_eq!(window.try_titlebar_height(), Err(VlcError::NoObj));
    }

    #[test]
    fn titlebar_height_returns_zero_when_superview_missing() {
        let mut window = NsWindow::new(NsRect::new(0.0, 0.0, 800.0, 600.0));
        window.set_standard_window_button(
            NsWindowButton::CloseButton,
            NsView::new(NsRect::new(8.0, 8.0, 12.0, 12.0)),
        );

        assert_eq!(window.titlebar_height(), 0.0);
        assert_eq!(window.try_titlebar_height(), Err(VlcError::NoObj));
    }

    #[test]
    fn with_titlebar_height_helper_and_updates() {
        let frame = NsRect::new(100.0, 100.0, 1024.0, 640.0);
        let mut window = NsWindow::with_titlebar_height(frame, 38.0);
        assert_eq!(window.titlebar_height(), 38.0);

        let updated_titlebar = NsView::new(NsRect::new(0.0, 0.0, 1024.0, 52.0));
        window.set_standard_window_button(
            NsWindowButton::CloseButton,
            NsView::with_superview(NsRect::new(10.0, 18.0, 12.0, 12.0), updated_titlebar),
        );
        assert_eq!(window.titlebar_height(), 52.0);

        assert!(window.remove_standard_window_button(NsWindowButton::CloseButton).is_some());
        assert_eq!(window.titlebar_height(), 0.0);
    }
}
