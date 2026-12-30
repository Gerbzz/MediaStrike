//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/windows/video/VLCAspectRatioRetainingVideoWindow.h`.
//!
//! Upstream source: `modules/gui/macosx/windows/video/VLCAspectRatioRetainingVideoWindow.h`
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Author: Claudio Cambra <developer@claudiocambra.com>
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later;
//!          compatible with MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later provenance).
//!
//! Declares the pure-Rust equivalent of
//! `@interface VLCAspectRatioRetainingVideoWindow : VLCFullVideoViewWindow`,
//! exposing the `nativeVideoSize` property alongside the inherited
//! `VLCFullVideoViewWindow` interface from `VLCFullVideoViewWindow.h`.

use std::fmt;

use crate::prelude::*;

/// Minimal video window height (`VLCVideoWindowCommonMinimalHeight` from `VLCVideoWindowCommon.h`).
pub const VLC_VIDEO_WINDOW_COMMON_MINIMAL_HEIGHT: f64 = 70.0;

/// Pure-Rust representation of Cocoa `NSPoint` / `CGPoint`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    /// Creates an `NsPoint` at `(x, y)`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Returns `true` if both coordinates are finite numbers.
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// Pure-Rust representation of Cocoa `NSSize` / `CGSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    /// Zero size `(0.0, 0.0)` matching `NSZeroSize`.
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    /// Creates an `NsSize` with `width` and `height`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Returns `true` if both dimensions are finite and non-negative.
    pub fn is_valid(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width >= 0.0 && self.height >= 0.0
    }

    /// Returns `true` if both dimensions are finite and strictly positive.
    pub fn is_non_empty(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width > 0.0 && self.height > 0.0
    }

    /// Returns the width-to-height aspect ratio when both dimensions are finite and positive.
    pub fn aspect_ratio(self) -> Option<f64> {
        if self.is_non_empty() {
            Some(self.width / self.height)
        } else {
            None
        }
    }
}

/// Pure-Rust representation of Cocoa `NSRect` / `CGRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    /// Zero rect matching `NSZeroRect`.
    pub const ZERO: Self = Self {
        origin: NsPoint::new(0.0, 0.0),
        size: NsSize::ZERO,
    };

    /// Creates an `NsRect` from coordinates and dimensions (`NSMakeRect`).
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }
}

/// Pure-Rust representation of the superclass
/// `@interface VLCFullVideoViewWindow : VLCVideoWindowCommon`
/// imported from `VLCFullVideoViewWindow.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCFullVideoViewWindow {
    /// Current window frame (`NSWindow.frame`).
    pub frame: NsRect,
    /// Minimum window dimensions (`NSWindow.minSize`).
    pub min_size: NsSize,
    /// Visible frame of the active screen (`[[self screen] visibleFrame]`).
    pub screen_visible_frame: NsRect,
    /// Whether non-native or VLC fullscreen mode is active (`fullscreen`).
    pub fullscreen: bool,
    /// Whether macOS native fullscreen space is active (`isInNativeFullscreen`).
    pub is_in_native_fullscreen: bool,
    /// Whether a fullscreen enter/exit transition is in progress (`inFullscreenTransition`).
    pub in_fullscreen_transition: bool,
    /// Current Cocoa window level (`setWindowLevel:`).
    pub window_level: isize,
    /// Frame saved prior to entering fullscreen (`previousSavedFrame`).
    pub previous_saved_frame: NsRect,
    /// Whether the titlebar autohide timer is currently scheduled.
    pub titlebar_autohide_timer_active: bool,
    /// Whether the window titlebar is currently shown.
    pub titlebar_visible: bool,
    /// Whether video titlebar mode is enabled.
    pub video_title_bar_mode_enabled: bool,
}

impl Default for VLCFullVideoViewWindow {
    fn default() -> Self {
        Self {
            frame: NsRect::new(0.0, 0.0, 640.0, 360.0),
            min_size: NsSize::new(320.0, VLC_VIDEO_WINDOW_COMMON_MINIMAL_HEIGHT),
            screen_visible_frame: NsRect::new(0.0, 0.0, 1920.0, 1080.0),
            fullscreen: false,
            is_in_native_fullscreen: false,
            in_fullscreen_transition: false,
            window_level: 0,
            previous_saved_frame: NsRect::ZERO,
            titlebar_autohide_timer_active: false,
            titlebar_visible: true,
            video_title_bar_mode_enabled: false,
        }
    }
}

impl VLCFullVideoViewWindow {
    /// Creates a new `VLCFullVideoViewWindow` with default AppKit window state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `- (void)stopTitlebarAutohideTimer;` from `VLCFullVideoViewWindow.h`.
    pub fn stop_titlebar_autohide_timer(&mut self) {
        self.titlebar_autohide_timer_active = false;
    }

    /// Mirrors `- (void)startTitlebarAutohideTimer;` from `VLCFullVideoViewWindow.h`.
    pub fn start_titlebar_autohide_timer(&mut self) {
        self.titlebar_autohide_timer_active = true;
    }

    /// Mirrors `- (void)showTitleBar;` from `VLCFullVideoViewWindow.h`.
    pub fn show_title_bar(&mut self) {
        self.titlebar_visible = true;
    }

    /// Mirrors `- (void)hideTitleBar:(id)sender;` from `VLCFullVideoViewWindow.h`.
    pub fn hide_title_bar(&mut self) {
        self.titlebar_visible = false;
        self.titlebar_autohide_timer_active = false;
    }

    /// Mirrors `- (void)enableVideoTitleBarMode;` from `VLCFullVideoViewWindow.h`.
    pub fn enable_video_title_bar_mode(&mut self) {
        self.video_title_bar_mode_enabled = true;
    }

    /// Mirrors `- (void)disableVideoTitleBarMode;` from `VLCFullVideoViewWindow.h`.
    pub fn disable_video_title_bar_mode(&mut self) {
        self.video_title_bar_mode_enabled = false;
        self.titlebar_autohide_timer_active = false;
        self.titlebar_visible = true;
    }

    /// Returns `true` when any fullscreen state or transition is active.
    pub fn is_fullscreen_or_transitioning(&self) -> bool {
        self.is_in_native_fullscreen || self.fullscreen || self.in_fullscreen_transition
    }
}

/// Pure-Rust port of `@interface VLCAspectRatioRetainingVideoWindow : VLCFullVideoViewWindow`
/// declared in `modules/gui/macosx/windows/video/VLCAspectRatioRetainingVideoWindow.h`.
///
/// Extends `VLCFullVideoViewWindow` with `@property (nonatomic, readwrite, assign) NSSize nativeVideoSize`
/// for aspect-ratio-retaining video window sizing.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VLCAspectRatioRetainingVideoWindow {
    /// Inherited `VLCFullVideoViewWindow` base state.
    base: VLCFullVideoViewWindow,
    /// `@property (nonatomic, readwrite, assign) NSSize nativeVideoSize;`
    pub native_video_size: NsSize,
}

impl VLCAspectRatioRetainingVideoWindow {
    /// Constructs a new `VLCAspectRatioRetainingVideoWindow` with zero `native_video_size`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Constructs a `VLCAspectRatioRetainingVideoWindow` wrapping an existing `VLCFullVideoViewWindow`.
    pub fn with_base(base: VLCFullVideoViewWindow) -> Self {
        Self {
            base,
            native_video_size: NsSize::ZERO,
        }
    }

    /// Constructs a `VLCAspectRatioRetainingVideoWindow` with an initial `native_video_size`.
    pub fn with_native_video_size(native_video_size: NsSize) -> Self {
        Self {
            base: VLCFullVideoViewWindow::new(),
            native_video_size,
        }
    }

    /// Returns an immutable reference to the inherited `VLCFullVideoViewWindow` state.
    pub fn base(&self) -> &VLCFullVideoViewWindow {
        &self.base
    }

    /// Returns a mutable reference to the inherited `VLCFullVideoViewWindow` state.
    pub fn base_mut(&mut self) -> &mut VLCFullVideoViewWindow {
        &mut self.base
    }

    /// Getter for `@property (nonatomic, readwrite, assign) NSSize nativeVideoSize;`.
    pub fn native_video_size(&self) -> NsSize {
        self.native_video_size
    }

    /// Setter for `@property (nonatomic, readwrite, assign) NSSize nativeVideoSize;`.
    pub fn set_native_video_size(&mut self, size: NsSize) {
        self.native_video_size = size;
    }

    /// Validated setter for `nativeVideoSize`, rejecting negative or non-finite dimensions.
    pub fn set_native_video_size_checked(&mut self, size: NsSize) -> VlcResult<()> {
        if !size.is_valid() {
            return Err(VlcError::InvalidArg(format!(
                "nativeVideoSize must be finite and non-negative, got ({}, {})",
                size.width, size.height
            )));
        }
        self.native_video_size = size;
        Ok(())
    }

    /// Returns `true` when `native_video_size` has finite, strictly positive width and height.
    pub fn has_valid_native_video_size(&self) -> bool {
        self.native_video_size.is_non_empty()
    }

    /// Returns the aspect ratio (`width / height`) of `native_video_size`, if valid.
    pub fn native_aspect_ratio(&self) -> Option<f64> {
        self.native_video_size.aspect_ratio()
    }

    /// Computes a proposed window frame size constrained to `native_video_size`'s aspect ratio
    /// when `aspect_ratio_locked` is `true`, `native_video_size` is non-empty, and the window
    /// is not in fullscreen or transitioning.
    pub fn constrain_proposed_frame_size(
        &self,
        proposed_frame_size: NsSize,
        margins: NsSize,
        aspect_ratio_locked: bool,
    ) -> NsSize {
        if !aspect_ratio_locked
            || !self.has_valid_native_video_size()
            || self.base.is_fullscreen_or_transitioning()
        {
            return proposed_frame_size;
        }

        let constrained_height = (proposed_frame_size.width - margins.width)
            * self.native_video_size.height
            / self.native_video_size.width
            + margins.height;

        NsSize::new(proposed_frame_size.width, constrained_height)
    }
}

impl fmt::Display for VLCAspectRatioRetainingVideoWindow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCAspectRatioRetainingVideoWindow(native_video_size={}x{}, fullscreen={}, video_titlebar={})",
            self.native_video_size.width,
            self.native_video_size.height,
            self.base.is_fullscreen_or_transitioning(),
            self.base.video_title_bar_mode_enabled,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_and_native_video_size_property() {
        let mut window = VLCAspectRatioRetainingVideoWindow::new();
        assert_eq!(window.native_video_size(), NsSize::ZERO);
        assert!(!window.has_valid_native_video_size());
        assert_eq!(window.native_aspect_ratio(), None);

        let hd = NsSize::new(1920.0, 1080.0);
        window.set_native_video_size(hd);
        assert_eq!(window.native_video_size(), hd);
        assert!(window.has_valid_native_video_size());
        let ratio = window.native_aspect_ratio().expect("valid aspect ratio");
        assert!((ratio - (16.0 / 9.0)).abs() < 1e-12);
    }

    #[test]
    fn checked_setter_rejects_negative_and_non_finite_sizes() {
        let mut window = VLCAspectRatioRetainingVideoWindow::new();
        assert!(matches!(
            window.set_native_video_size_checked(NsSize::new(-1.0, 720.0)),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            window.set_native_video_size_checked(NsSize::new(f64::NAN, 720.0)),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(
            window.set_native_video_size_checked(NsSize::new(1280.0, 720.0)),
            Ok(())
        );
        assert_eq!(window.native_video_size(), NsSize::new(1280.0, 720.0));
    }

    #[test]
    fn inherited_full_video_view_window_titlebar_controls_work() {
        let mut window = VLCAspectRatioRetainingVideoWindow::new();
        window.base_mut().enable_video_title_bar_mode();
        window.base_mut().start_titlebar_autohide_timer();
        assert!(window.base().video_title_bar_mode_enabled);
        assert!(window.base().titlebar_autohide_timer_active);

        window.base_mut().hide_title_bar();
        assert!(!window.base().titlebar_visible);
        assert!(!window.base().titlebar_autohide_timer_active);

        window.base_mut().show_title_bar();
        assert!(window.base().titlebar_visible);

        window.base_mut().disable_video_title_bar_mode();
        assert!(!window.base().video_title_bar_mode_enabled);
    }

    #[test]
    fn constrain_proposed_frame_size_preserves_aspect_ratio_unless_unlocked_or_fullscreen() {
        let mut window =
            VLCAspectRatioRetainingVideoWindow::with_native_video_size(NsSize::new(1600.0, 900.0));
        let proposed = NsSize::new(800.0, 600.0);
        let margins = NsSize::new(0.0, 28.0);

        let locked = window.constrain_proposed_frame_size(proposed, margins, true);
        assert!((locked.width - 800.0).abs() < 1e-12);
        assert!((locked.height - 478.0).abs() < 1e-12);

        let unlocked = window.constrain_proposed_frame_size(proposed, margins, false);
        assert_eq!(unlocked, proposed);

        window.base_mut().fullscreen = true;
        let in_fullscreen = window.constrain_proposed_frame_size(proposed, margins, true);
        assert_eq!(in_fullscreen, proposed);
    }
}
