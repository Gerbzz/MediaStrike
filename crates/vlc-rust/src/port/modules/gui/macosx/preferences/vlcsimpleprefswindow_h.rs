//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/preferences/VLCSimplePrefsWindow.h`.
//!
//! Upstream copyright & license:
//! Copyright (C) 2008-2014 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne <fkuehne at videolan dot org>
//! License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//! compatible with VLC's LGPL-2.1-or-later / GPL-2.0-or-later provenance.
//!
//! Declares the pure-Rust equivalents of:
//! - `@interface VLCSimplePrefsWindow : NSWindow`
//! - `@interface VLCSimplePrefsClipView : NSClipView`

use crate::prelude::*;

/// Default title applied to VLC's macOS Simple Preferences window.
pub const SIMPLE_PREFS_DEFAULT_TITLE: &str = "Preferences";

/// Default width (in Cocoa points) of the Simple Preferences window.
pub const SIMPLE_PREFS_DEFAULT_WIDTH: f64 = 640.0;

/// Default height (in Cocoa points) of the Simple Preferences window.
pub const SIMPLE_PREFS_DEFAULT_HEIGHT: f64 = 480.0;

/// Pure-Rust representation of a Cocoa 2D point (`NSPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PrefsPoint {
    pub x: f64,
    pub y: f64,
}

impl PrefsPoint {
    /// Creates a new `PrefsPoint` at `(x, y)`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Validates that both coordinates are finite floating-point values.
    pub fn validate(self) -> VlcResult<Self> {
        if !self.x.is_finite() || !self.y.is_finite() {
            return Err(VlcError::InvalidArg(format!(
                "point coordinates must be finite, got ({}, {})",
                self.x, self.y
            )));
        }
        Ok(self)
    }
}

/// Pure-Rust representation of a Cocoa 2D size (`NSSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PrefsSize {
    pub width: f64,
    pub height: f64,
}

impl PrefsSize {
    /// Creates a new `PrefsSize` with `width` and `height`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Validates that both dimensions are finite and non-negative.
    pub fn try_new(width: f64, height: f64) -> VlcResult<Self> {
        if !width.is_finite() || !height.is_finite() || width < 0.0 || height < 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "size dimensions must be finite and non-negative, got ({width}, {height})"
            )));
        }
        Ok(Self { width, height })
    }
}

/// Pure-Rust representation of a Cocoa rectangle (`NSRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PrefsRect {
    pub origin: PrefsPoint,
    pub size: PrefsSize,
}

impl PrefsRect {
    /// Creates a new `PrefsRect` from `(x, y, width, height)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: PrefsPoint::new(x, y),
            size: PrefsSize::new(width, height),
        }
    }

    /// Validates and constructs a `PrefsRect` with finite origin and non-negative size.
    pub fn try_new(x: f64, y: f64, width: f64, height: f64) -> VlcResult<Self> {
        let origin = PrefsPoint::new(x, y).validate()?;
        let size = PrefsSize::try_new(width, height)?;
        Ok(Self { origin, size })
    }
}

/// Interface mirroring AppKit `NSWindow` responder behavior overridden by
/// `@interface VLCSimplePrefsWindow : NSWindow`.
pub trait NsWindowSubclass {
    /// Returns whether the window accepts first responder status (`-acceptsFirstResponder`).
    fn accepts_first_responder(&self) -> bool;

    /// Returns the current window frame in screen coordinates.
    fn frame(&self) -> PrefsRect;

    /// Returns `true` when the window is currently visible on screen.
    fn is_visible(&self) -> bool;
}

/// Interface mirroring AppKit `NSClipView` coordinate-system behavior overridden by
/// `@interface VLCSimplePrefsClipView : NSClipView`.
pub trait NsClipViewSubclass {
    /// Returns whether the clip view uses a flipped (top-left origin) coordinate system
    /// (`-isFlipped`).
    fn is_flipped(&self) -> bool;

    /// Returns the visible bounds rectangle of the clip view.
    fn bounds(&self) -> PrefsRect;
}

/// Pure-Rust port of `@interface VLCSimplePrefsWindow : NSWindow` declared in
/// `modules/gui/macosx/preferences/VLCSimplePrefsWindow.h`.
///
/// Represents the macOS Simple Preferences window subclass, which accepts first responder
/// status (`acceptsFirstResponder -> YES`) so key and responder events route directly to
/// the preferences window.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCSimplePrefsWindow {
    title: String,
    frame: PrefsRect,
    visible: bool,
    key_window: bool,
}

impl VLCSimplePrefsWindow {
    /// Whether `VLCSimplePrefsWindow` accepts first responder status (`YES`).
    pub const ACCEPTS_FIRST_RESPONDER: bool = true;

    /// Creates a new `VLCSimplePrefsWindow` with default title and dimensions.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new `VLCSimplePrefsWindow` with an explicit title and frame.
    pub fn with_title_and_frame(title: impl Into<String>, frame: PrefsRect) -> VlcResult<Self> {
        let validated =
            PrefsRect::try_new(frame.origin.x, frame.origin.y, frame.size.width, frame.size.height)?;
        Ok(Self {
            title: title.into(),
            frame: validated,
            visible: false,
            key_window: false,
        })
    }

    /// Returns the window title.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Updates the window title.
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    /// Sets the window frame after validating finite coordinates and non-negative size.
    pub fn set_frame(&mut self, frame: PrefsRect) -> VlcResult<()> {
        self.frame =
            PrefsRect::try_new(frame.origin.x, frame.origin.y, frame.size.width, frame.size.height)?;
        Ok(())
    }

    /// Shows the window and promotes it to key window status (`makeKeyAndOrderFront:`).
    pub fn make_key_and_order_front(&mut self) {
        self.visible = true;
        self.key_window = true;
    }

    /// Closes the window and resigns key window status (`close`).
    pub fn close(&mut self) {
        self.visible = false;
        self.key_window = false;
    }

    /// Returns `true` if this window is currently the key window.
    pub fn is_key_window(&self) -> bool {
        self.key_window
    }

    /// Mirrors `- (BOOL)acceptsFirstResponder` on `VLCSimplePrefsWindow` (always `true`).
    pub const fn accepts_first_responder_const(&self) -> bool {
        Self::ACCEPTS_FIRST_RESPONDER
    }
}

impl Default for VLCSimplePrefsWindow {
    fn default() -> Self {
        Self {
            title: SIMPLE_PREFS_DEFAULT_TITLE.to_string(),
            frame: PrefsRect::new(0.0, 0.0, SIMPLE_PREFS_DEFAULT_WIDTH, SIMPLE_PREFS_DEFAULT_HEIGHT),
            visible: false,
            key_window: false,
        }
    }
}

impl NsWindowSubclass for VLCSimplePrefsWindow {
    fn accepts_first_responder(&self) -> bool {
        self.accepts_first_responder_const()
    }

    fn frame(&self) -> PrefsRect {
        self.frame
    }

    fn is_visible(&self) -> bool {
        self.visible
    }
}

/// Pure-Rust port of `@interface VLCSimplePrefsClipView : NSClipView` declared in
/// `modules/gui/macosx/preferences/VLCSimplePrefsWindow.h`.
///
/// Represents the flipped `NSClipView` subclass (`isFlipped -> YES`) used by the
/// Simple Preferences scroll container so preference panes anchor at the top-left origin.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCSimplePrefsClipView {
    bounds: PrefsRect,
    document_size: PrefsSize,
}

impl VLCSimplePrefsClipView {
    /// Whether `VLCSimplePrefsClipView` uses flipped (top-left origin) coordinates (`YES`).
    pub const IS_FLIPPED: bool = true;

    /// Creates a new `VLCSimplePrefsClipView` with default bounds.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a `VLCSimplePrefsClipView` with explicit viewport and document sizes.
    pub fn with_sizes(viewport: PrefsSize, document_size: PrefsSize) -> VlcResult<Self> {
        let valid_viewport = PrefsSize::try_new(viewport.width, viewport.height)?;
        let valid_doc = PrefsSize::try_new(document_size.width, document_size.height)?;
        Ok(Self {
            bounds: PrefsRect {
                origin: PrefsPoint::new(0.0, 0.0),
                size: valid_viewport,
            },
            document_size: valid_doc,
        })
    }

    /// Returns the full document size hosted inside the clip view.
    pub fn document_size(&self) -> PrefsSize {
        self.document_size
    }

    /// Updates the hosted document size and re-clamps the current scroll offset.
    pub fn set_document_size(&mut self, size: PrefsSize) -> VlcResult<()> {
        self.document_size = PrefsSize::try_new(size.width, size.height)?;
        let clamped = self.clamp_scroll_point(self.bounds.origin);
        self.bounds.origin = clamped;
        Ok(())
    }

    /// Updates the visible viewport size and re-clamps the current scroll offset.
    pub fn set_viewport_size(&mut self, size: PrefsSize) -> VlcResult<()> {
        self.bounds.size = PrefsSize::try_new(size.width, size.height)?;
        let clamped = self.clamp_scroll_point(self.bounds.origin);
        self.bounds.origin = clamped;
        Ok(())
    }

    /// Scrolls the clip view to `point`, clamping within valid document bounds.
    pub fn scroll_to_point(&mut self, point: PrefsPoint) -> VlcResult<PrefsPoint> {
        let valid = point.validate()?;
        let clamped = self.clamp_scroll_point(valid);
        self.bounds.origin = clamped;
        Ok(clamped)
    }

    /// Scrolls back to the top-left origin `(0.0, 0.0)` in flipped coordinates.
    pub fn scroll_to_top(&mut self) {
        self.bounds.origin = PrefsPoint::new(0.0, 0.0);
    }

    /// Mirrors `- (BOOL)isFlipped` on `VLCSimplePrefsClipView` (always `true`).
    pub const fn is_flipped_const(&self) -> bool {
        Self::IS_FLIPPED
    }

    fn clamp_scroll_point(&self, point: PrefsPoint) -> PrefsPoint {
        let max_x = (self.document_size.width - self.bounds.size.width).max(0.0);
        let max_y = (self.document_size.height - self.bounds.size.height).max(0.0);
        PrefsPoint::new(point.x.clamp(0.0, max_x), point.y.clamp(0.0, max_y))
    }
}

impl Default for VLCSimplePrefsClipView {
    fn default() -> Self {
        let default_size =
            PrefsSize::new(SIMPLE_PREFS_DEFAULT_WIDTH, SIMPLE_PREFS_DEFAULT_HEIGHT);
        Self {
            bounds: PrefsRect {
                origin: PrefsPoint::new(0.0, 0.0),
                size: default_size,
            },
            document_size: default_size,
        }
    }
}

impl NsClipViewSubclass for VLCSimplePrefsClipView {
    fn is_flipped(&self) -> bool {
        self.is_flipped_const()
    }

    fn bounds(&self) -> PrefsRect {
        self.bounds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_prefs_window_accepts_first_responder_and_manages_lifecycle() {
        let mut window = VLCSimplePrefsWindow::new();
        assert!(window.accepts_first_responder());
        assert!(VLCSimplePrefsWindow::ACCEPTS_FIRST_RESPONDER);
        assert_eq!(window.title(), SIMPLE_PREFS_DEFAULT_TITLE);
        assert!(!window.is_visible());
        assert!(!window.is_key_window());

        window.set_title("VLC Preferences");
        window.make_key_and_order_front();
        assert_eq!(window.title(), "VLC Preferences");
        assert!(window.is_visible());
        assert!(window.is_key_window());

        window.close();
        assert!(!window.is_visible());
        assert!(!window.is_key_window());
    }

    #[test]
    fn simple_prefs_clip_view_is_flipped_and_clamps_scroll_bounds() {
        let mut clip_view = VLCSimplePrefsClipView::with_sizes(
            PrefsSize::new(640.0, 480.0),
            PrefsSize::new(640.0, 960.0),
        )
        .expect("valid clip view sizes");

        assert!(clip_view.is_flipped());
        assert!(VLCSimplePrefsClipView::IS_FLIPPED);
        assert_eq!(clip_view.bounds().origin, PrefsPoint::new(0.0, 0.0));

        let clamped = clip_view
            .scroll_to_point(PrefsPoint::new(50.0, 700.0))
            .expect("finite point");
        assert_eq!(clamped, PrefsPoint::new(0.0, 480.0));
        assert_eq!(clip_view.bounds().origin, PrefsPoint::new(0.0, 480.0));

        clip_view.scroll_to_top();
        assert_eq!(clip_view.bounds().origin, PrefsPoint::new(0.0, 0.0));
    }

    #[test]
    fn validation_rejects_non_finite_and_negative_geometry() {
        assert!(matches!(
            PrefsRect::try_new(0.0, 0.0, -10.0, 100.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            PrefsPoint::new(f64::NAN, 0.0).validate(),
            Err(VlcError::InvalidArg(_))
        ));

        let mut clip_view = VLCSimplePrefsClipView::new();
        assert!(matches!(
            clip_view.set_document_size(PrefsSize::new(100.0, -1.0)),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            clip_view.scroll_to_point(PrefsPoint::new(0.0, f64::INFINITY)),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn trait_dispatch_preserves_window_and_clip_view_contracts() {
        let window = VLCSimplePrefsWindow::new();
        let clip_view = VLCSimplePrefsClipView::new();

        let window_ref: &dyn NsWindowSubclass = &window;
        let clip_ref: &dyn NsClipViewSubclass = &clip_view;

        assert!(window_ref.accepts_first_responder());
        assert_eq!(window_ref.frame().size.width, SIMPLE_PREFS_DEFAULT_WIDTH);
        assert!(!window_ref.is_visible());

        assert!(clip_ref.is_flipped());
        assert_eq!(clip_ref.bounds().size.height, SIMPLE_PREFS_DEFAULT_HEIGHT);
    }
}
