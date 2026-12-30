//! Pure-Rust port of `modules/gui/minimal_macosx/VLCMinimalVoutWindow.h`
//! from `videolan/vlc` (~35 LOC).
//!
//! Upstream provenance:
//! - File: `modules/gui/minimal_macosx/VLCMinimalVoutWindow.h`
//! - Copyright (C) 2007-2017 VLC authors and VideoLAN
//! - Authors: Pierre d'Herbemont, Felix Paul Kühne
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

/// 2D point in Cocoa window coordinates (`NSPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    /// Creates a new `NsPoint`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Returns `true` when both coordinates are finite.
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// 2D extent in Cocoa window coordinates (`NSSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    /// Creates a new `NsSize`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Returns `true` when both dimensions are finite and non-negative.
    pub fn is_valid(self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 0.0
            && self.height >= 0.0
    }
}

/// Rectangle in Cocoa window coordinates (`NSRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    /// Creates a new `NsRect` from origin coordinates and dimensions.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }

    /// Returns `true` when origin is finite and size is finite and non-negative.
    pub fn is_valid(self) -> bool {
        self.origin.is_finite() && self.size.is_valid()
    }

    /// Computes the rectangle area (`width * height`), returning `0.0` if invalid.
    pub fn area(self) -> f64 {
        if self.is_valid() {
            self.size.width * self.size.height
        } else {
            0.0
        }
    }
}

/// Interface contract corresponding to `@interface VLCMinimalVoutWindow : NSWindow`.
pub trait MinimalVoutWindow {
    /// Initializes a window with the given content rectangle (`-initWithContentRect:`).
    fn init_with_content_rect(content_rect: NsRect) -> Self;

    /// Transitions the window into fullscreen mode (`-enterFullscreen`).
    fn enter_fullscreen(&mut self);

    /// Restores the window from fullscreen mode to its `initial_frame` (`-leaveFullscreen`).
    fn leave_fullscreen(&mut self);

    /// Returns the saved pre-fullscreen frame (`initialFrame`).
    fn initial_frame(&self) -> NsRect;

    /// Returns the active window frame.
    fn frame(&self) -> NsRect;

    /// Returns whether the window is currently in fullscreen mode.
    fn is_fullscreen(&self) -> bool;
}

/// Minimal macOS video-output window model (`VLCMinimalVoutWindow`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMinimalVoutWindow {
    /// Saved frame before entering fullscreen (`NSRect initialFrame`).
    pub initial_frame: NsRect,
    frame: NsRect,
    screen_frame: Option<NsRect>,
    fullscreen: bool,
}

impl VlcMinimalVoutWindow {
    /// Initializes a minimal vout window with `content_rect` (`- (id)initWithContentRect:(NSRect)contentRect`).
    pub fn init_with_content_rect(content_rect: NsRect) -> Self {
        Self {
            initial_frame: content_rect,
            frame: content_rect,
            screen_frame: None,
            fullscreen: false,
        }
    }

    /// Validating constructor equivalent to `init_with_content_rect`.
    pub fn try_init_with_content_rect(content_rect: NsRect) -> VlcResult<Self> {
        if !content_rect.is_valid() {
            return Err(VlcError::InvalidArg(
                "contentRect must have finite coordinates and non-negative size".to_string(),
            ));
        }
        Ok(Self::init_with_content_rect(content_rect))
    }

    /// Associates a target display frame used when entering fullscreen.
    pub fn set_screen_frame(&mut self, screen_frame: NsRect) -> VlcResult<()> {
        if !screen_frame.is_valid() {
            return Err(VlcError::InvalidArg(
                "screen_frame must have finite coordinates and non-negative size".to_string(),
            ));
        }
        self.screen_frame = Some(screen_frame);
        if self.fullscreen {
            self.frame = screen_frame;
        }
        Ok(())
    }

    /// Updates the current window frame while windowed (or updates the stored frame).
    pub fn set_frame(&mut self, frame: NsRect) -> VlcResult<()> {
        if !frame.is_valid() {
            return Err(VlcError::InvalidArg(
                "frame must have finite coordinates and non-negative size".to_string(),
            ));
        }
        self.frame = frame;
        if !self.fullscreen {
            self.initial_frame = frame;
        }
        Ok(())
    }

    /// Enters fullscreen mode (`- (void)enterFullscreen`), saving `initial_frame` first.
    ///
    /// Calling this while already fullscreen is idempotent and preserves the original
    /// pre-fullscreen `initial_frame`.
    pub fn enter_fullscreen(&mut self) {
        if !self.fullscreen {
            self.initial_frame = self.frame;
            self.fullscreen = true;
            if let Some(screen) = self.screen_frame {
                self.frame = screen;
            }
        }
    }

    /// Enters fullscreen mode targeting an explicit display frame.
    pub fn enter_fullscreen_on_screen(&mut self, screen_frame: NsRect) -> VlcResult<()> {
        if !screen_frame.is_valid() {
            return Err(VlcError::InvalidArg(
                "screen_frame must have finite coordinates and non-negative size".to_string(),
            ));
        }
        self.screen_frame = Some(screen_frame);
        if !self.fullscreen {
            self.initial_frame = self.frame;
            self.fullscreen = true;
        }
        self.frame = screen_frame;
        Ok(())
    }

    /// Leaves fullscreen mode (`- (void)leaveFullscreen`), restoring `initial_frame`.
    ///
    /// Calling this while not fullscreen is a no-op.
    pub fn leave_fullscreen(&mut self) {
        if self.fullscreen {
            self.frame = self.initial_frame;
            self.fullscreen = false;
        }
    }

    /// Returns the saved `initialFrame`.
    pub const fn initial_frame(&self) -> NsRect {
        self.initial_frame
    }

    /// Returns the current window frame.
    pub const fn frame(&self) -> NsRect {
        self.frame
    }

    /// Returns the configured fullscreen display frame, if any.
    pub const fn screen_frame(&self) -> Option<NsRect> {
        self.screen_frame
    }

    /// Returns `true` if the window is currently fullscreen.
    pub const fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }
}

impl MinimalVoutWindow for VlcMinimalVoutWindow {
    fn init_with_content_rect(content_rect: NsRect) -> Self {
        Self::init_with_content_rect(content_rect)
    }

    fn enter_fullscreen(&mut self) {
        self.enter_fullscreen();
    }

    fn leave_fullscreen(&mut self) {
        self.leave_fullscreen();
    }

    fn initial_frame(&self) -> NsRect {
        self.initial_frame()
    }

    fn frame(&self) -> NsRect {
        self.frame()
    }

    fn is_fullscreen(&self) -> bool {
        self.is_fullscreen()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_sets_initial_and_current_frame() {
        let rect = NsRect::new(100.0, 120.0, 1280.0, 720.0);
        let win = VlcMinimalVoutWindow::init_with_content_rect(rect);
        assert_eq!(win.initial_frame(), rect);
        assert_eq!(win.frame(), rect);
        assert!(!win.is_fullscreen());
        assert_eq!(win.screen_frame(), None);
        assert_eq!(rect.area(), 921_600.0);
    }

    #[test]
    fn fullscreen_roundtrip_preserves_and_restores_initial_frame() {
        let initial = NsRect::new(50.0, 60.0, 800.0, 600.0);
        let screen = NsRect::new(0.0, 0.0, 1920.0, 1080.0);
        let mut win = VlcMinimalVoutWindow::init_with_content_rect(initial);

        win.enter_fullscreen_on_screen(screen).expect("valid screen rect");
        assert!(win.is_fullscreen());
        assert_eq!(win.initial_frame(), initial);
        assert_eq!(win.frame(), screen);

        // Re-entering fullscreen must not overwrite initial_frame with the screen frame.
        win.enter_fullscreen();
        assert_eq!(win.initial_frame(), initial);

        win.leave_fullscreen();
        assert!(!win.is_fullscreen());
        assert_eq!(win.frame(), initial);
        assert_eq!(win.initial_frame(), initial);

        // Leaving while already windowed is a no-op.
        win.leave_fullscreen();
        assert!(!win.is_fullscreen());
        assert_eq!(win.frame(), initial);
    }

    #[test]
    fn invalid_rectangles_are_rejected() {
        let bad_size = NsRect::new(0.0, 0.0, -10.0, 100.0);
        assert!(!bad_size.is_valid());
        assert_eq!(bad_size.area(), 0.0);
        assert!(matches!(
            VlcMinimalVoutWindow::try_init_with_content_rect(bad_size),
            Err(VlcError::InvalidArg(_))
        ));

        let nan_origin = NsRect::new(f64::NAN, 0.0, 640.0, 480.0);
        let mut win = VlcMinimalVoutWindow::init_with_content_rect(NsRect::new(0.0, 0.0, 640.0, 480.0));
        assert!(matches!(
            win.set_screen_frame(nan_origin),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(win.set_frame(bad_size), Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn trait_interface_delegates_correctly() {
        let rect = NsRect::new(10.0, 20.0, 640.0, 360.0);
        let mut win = <VlcMinimalVoutWindow as MinimalVoutWindow>::init_with_content_rect(rect);
        assert!(!MinimalVoutWindow::is_fullscreen(&win));
        MinimalVoutWindow::enter_fullscreen(&mut win);
        assert!(MinimalVoutWindow::is_fullscreen(&win));
        assert_eq!(MinimalVoutWindow::initial_frame(&win), rect);
        MinimalVoutWindow::leave_fullscreen(&mut win);
        assert!(!MinimalVoutWindow::is_fullscreen(&win));
        assert_eq!(MinimalVoutWindow::frame(&win), rect);
    }
}
