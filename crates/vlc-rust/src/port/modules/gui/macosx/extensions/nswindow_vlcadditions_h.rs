//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/extensions/NSWindow+VLCAdditions.h`
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - Licensed under the GNU General Public License as published by the Free
//!   Software Foundation; either version 2 of the License, or (at your option)
//!   any later version (GPL-2.0-or-later).

use crate::prelude::*;

/// macOS 64-bit floating-point scalar matching AppKit/CoreGraphics `CGFloat`.
pub type CgFloat = f64;

/// 2D point matching AppKit `NSPoint` / `CGPoint`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsPoint {
    pub x: CgFloat,
    pub y: CgFloat,
}

impl NsPoint {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: CgFloat, y: CgFloat) -> Self {
        Self { x, y }
    }
}

/// 2D size matching AppKit `NSSize` / `CGSize`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsSize {
    pub width: CgFloat,
    pub height: CgFloat,
}

impl NsSize {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: CgFloat, height: CgFloat) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle matching AppKit `NSRect` / `CGRect`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    pub const ZERO: Self = Self {
        origin: NsPoint::ZERO,
        size: NsSize::ZERO,
    };

    pub const fn new(x: CgFloat, y: CgFloat, width: CgFloat, height: CgFloat) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }
}

/// Standard `NSWindowButton` identifiers queried on `NSWindow`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NsWindowButton {
    Close,
    Miniaturize,
    Zoom,
    Toolbar,
    DocumentIcon,
    DocumentVersions,
}

/// Lightweight view hierarchy representation for `NSWindow` titlebar queries.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsViewFrame {
    pub frame: NsRect,
}

impl NsViewFrame {
    pub const fn new(frame: NsRect) -> Self {
        Self { frame }
    }
}

/// Rust trait equivalent of `@interface NSWindow (VLCAdditions)`.
///
/// Upstream declares:
/// `@property (readonly) CGFloat titlebarHeight;`
pub trait NsWindowVlcAdditions {
    /// Returns the height of the window's titlebar view in points (`CGFloat`).
    fn titlebar_height(&self) -> CgFloat;

    /// Checked accessor returning an explicit error when the titlebar view is
    /// missing or contains invalid geometry.
    fn titlebar_height_checked(&self) -> VlcResult<CgFloat> {
        let height = self.titlebar_height();
        if !height.is_finite() || height < 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid titlebar height: {height}"
            )));
        }
        Ok(height)
    }
}

/// Pure-Rust `NSWindow` layout descriptor modeling the titlebar container view
/// holding `NSWindowCloseButton` (`[self standardWindowButton:NSWindowCloseButton].superview`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NsWindow {
    pub frame: NsRect,
    pub close_button_superview: Option<NsViewFrame>,
}

impl NsWindow {
    /// Creates an `NsWindow` with a full frame and optional titlebar superview.
    pub const fn new(frame: NsRect, close_button_superview: Option<NsViewFrame>) -> Self {
        Self {
            frame,
            close_button_superview,
        }
    }

    /// Creates an `NsWindow` whose titlebar superview has the given height.
    pub const fn with_titlebar_height(frame: NsRect, titlebar_height: CgFloat) -> Self {
        let titlebar_rect = NsRect::new(
            0.0,
            frame.size.height - titlebar_height,
            frame.size.width,
            titlebar_height,
        );
        Self {
            frame,
            close_button_superview: Some(NsViewFrame::new(titlebar_rect)),
        }
    }

    /// Queries the superview frame of a standard window button.
    pub const fn standard_button_superview(&self, button: NsWindowButton) -> Option<NsViewFrame> {
        match button {
            NsWindowButton::Close => self.close_button_superview,
            _ => None,
        }
    }

    /// Strict checked variant that distinguishes an absent titlebar view
    /// (`VlcError::NotFound`) from invalid non-finite/negative dimensions.
    pub fn try_titlebar_height(&self) -> VlcResult<CgFloat> {
        let view = self.standard_button_superview(NsWindowButton::Close).ok_or_else(|| {
            VlcError::NotFound("NSWindowCloseButton superview not present".to_string())
        })?;
        let height = view.frame.size.height;
        if !height.is_finite() || height < 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid titlebar height: {height}"
            )));
        }
        Ok(height)
    }
}

impl NsWindowVlcAdditions for NsWindow {
    /// Matches Objective-C nil-messaging semantics when `titlebarView` is absent
    /// (returns `0.0`), or `titlebarView.frame.size.height` when present.
    fn titlebar_height(&self) -> CgFloat {
        self.standard_button_superview(NsWindowButton::Close)
            .map(|view| view.frame.size.height)
            .unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titlebar_height_returns_superview_height_when_present() {
        let window = NsWindow::with_titlebar_height(NsRect::new(0.0, 0.0, 1280.0, 720.0), 28.0);
        assert_eq!(window.titlebar_height(), 28.0);
        assert_eq!(window.titlebar_height_checked().unwrap(), 28.0);
        assert_eq!(window.try_titlebar_height().unwrap(), 28.0);
    }

    #[test]
    fn titlebar_height_defaults_to_zero_without_close_button_superview() {
        let window = NsWindow::new(NsRect::new(0.0, 0.0, 800.0, 600.0), None);
        assert_eq!(window.titlebar_height(), 0.0);
        assert_eq!(window.titlebar_height_checked().unwrap(), 0.0);
        assert!(matches!(window.try_titlebar_height(), Err(VlcError::NotFound(_))));
    }

    #[test]
    fn invalid_titlebar_height_is_rejected_by_checked_methods() {
        let negative_window =
            NsWindow::with_titlebar_height(NsRect::new(0.0, 0.0, 640.0, 480.0), -12.0);
        assert!(matches!(
            negative_window.titlebar_height_checked(),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            negative_window.try_titlebar_height(),
            Err(VlcError::InvalidArg(_))
        ));

        let nan_window = NsWindow::with_titlebar_height(NsRect::new(0.0, 0.0, 640.0, 480.0), f64::NAN);
        assert!(matches!(
            nan_window.titlebar_height_checked(),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn standard_button_superview_only_resolves_close_button() {
        let window = NsWindow::with_titlebar_height(NsRect::new(10.0, 20.0, 1000.0, 500.0), 38.0);
        let close_view = window.standard_button_superview(NsWindowButton::Close);
        assert!(close_view.is_some());
        assert_eq!(close_view.unwrap().frame.size.width, 1000.0);
        assert_eq!(window.standard_button_superview(NsWindowButton::Zoom), None);
    }
}
