//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCBasicView.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCBasicView.m` (and `VLCBasicView.h`)
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <claudio.cambra@gmail.com>
//! - License: GPL-2.0-or-later

#[allow(unused_imports)]
use crate::prelude::*;

/// Semantic AppKit system colors referenced by macOS views (`NSColor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SystemColor {
    /// `[NSColor controlBackgroundColor]`
    ControlBackground,
}

/// Core Graphics RGBA color representation (`CGColor` / `CGColorRef`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CgColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
    pub semantic: Option<SystemColor>,
}

impl CgColor {
    /// Canonical default RGBA approximation of macOS `[NSColor controlBackgroundColor]`.
    pub const CONTROL_BACKGROUND: Self = Self {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
        semantic: Some(SystemColor::ControlBackground),
    };

    /// Creates an explicit RGBA color without a dynamic system color tag.
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self {
            r,
            g,
            b,
            a,
            semantic: None,
        }
    }

    /// Returns `[NSColor controlBackgroundColor].CGColor`.
    pub const fn control_background_color() -> Self {
        Self::CONTROL_BACKGROUND
    }
}

/// Core Animation layer backing an `NSView` (`CALayer`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CaLayer {
    pub background_color: Option<CgColor>,
}

impl CaLayer {
    /// Creates an empty backing layer with no explicit background color set.
    pub const fn new() -> Self {
        Self {
            background_color: None,
        }
    }
}

/// Pure-Rust state model of macOS `VLCBasicView : NSView`.
///
/// Mirrors the AppKit nib/layer lifecycle in `VLCBasicView.m`:
/// - `awakeFromNib` enables layer backing (`self.wantsLayer = YES`).
/// - `wantsUpdateLayer` opts into direct layer updates (`return YES`).
/// - `updateLayer` sets `self.layer.backgroundColor = [NSColor controlBackgroundColor].CGColor`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcBasicView {
    wants_layer: bool,
    layer: Option<CaLayer>,
}

impl VlcBasicView {
    /// Creates a new uninitialized `VLCBasicView` instance prior to `awakeFromNib`.
    pub const fn new() -> Self {
        Self {
            wants_layer: false,
            layer: None,
        }
    }

    /// Returns whether the view is configured to use a backing `CALayer` (`self.wantsLayer`).
    pub const fn wants_layer(&self) -> bool {
        self.wants_layer
    }

    /// Sets `self.wantsLayer`, creating or releasing the backing `CALayer` like AppKit `NSView`.
    pub fn set_wants_layer(&mut self, wants_layer: bool) {
        self.wants_layer = wants_layer;
        if wants_layer {
            if self.layer.is_none() {
                self.layer = Some(CaLayer::new());
            }
        } else {
            self.layer = None;
        }
    }

    /// Returns an immutable reference to the backing `CALayer` (`self.layer`), if present.
    pub fn layer(&self) -> Option<&CaLayer> {
        self.layer.as_ref()
    }

    /// Returns a mutable reference to the backing `CALayer` (`self.layer`), if present.
    pub fn layer_mut(&mut self) -> Option<&mut CaLayer> {
        self.layer.as_mut()
    }

    /// Ports `- (void)awakeFromNib`.
    ///
    /// Enables layer-backed rendering via `self.wantsLayer = YES`.
    pub fn awake_from_nib(&mut self) {
        self.set_wants_layer(true);
    }

    /// Ports `- (BOOL)wantsUpdateLayer`.
    ///
    /// Always returns `true` (`YES`) so AppKit invokes `updateLayer` instead of `drawRect:`.
    pub const fn wants_update_layer(&self) -> bool {
        true
    }

    /// Ports `- (void)updateLayer`.
    ///
    /// Updates `self.layer.backgroundColor` to `[NSColor controlBackgroundColor].CGColor`
    /// when a backing layer is present (matching Objective-C nil-messaging semantics otherwise).
    pub fn update_layer(&mut self) {
        if let Some(layer) = self.layer.as_mut() {
            layer.background_color = Some(CgColor::control_background_color());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_state_and_wants_update_layer() {
        let view = VlcBasicView::new();
        assert!(!view.wants_layer());
        assert!(view.layer().is_none());
        assert!(view.wants_update_layer());
    }

    #[test]
    fn awake_from_nib_enables_layer_and_update_layer_sets_control_background() {
        let mut view = VlcBasicView::new();
        view.awake_from_nib();

        assert!(view.wants_layer());
        assert_eq!(view.layer().and_then(|l| l.background_color), None);

        view.update_layer();
        assert_eq!(
            view.layer().and_then(|l| l.background_color),
            Some(CgColor::control_background_color())
        );
        assert_eq!(
            view.layer()
                .and_then(|l| l.background_color)
                .and_then(|c| c.semantic),
            Some(SystemColor::ControlBackground)
        );
    }

    #[test]
    fn update_layer_without_backing_layer_is_noop() {
        let mut view = VlcBasicView::new();
        view.update_layer();
        assert!(!view.wants_layer());
        assert!(view.layer().is_none());

        view.awake_from_nib();
        view.update_layer();
        assert!(view.layer().is_some());

        view.set_wants_layer(false);
        assert!(!view.wants_layer());
        assert!(view.layer().is_none());
    }
}
