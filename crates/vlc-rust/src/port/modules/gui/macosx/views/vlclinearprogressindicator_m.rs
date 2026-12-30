//! Pure-Rust port of `modules/gui/macosx/views/VLCLinearProgressIndicator.m`
//! from `videolan/vlc` (macOS X interface module).
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/views/VLCLinearProgressIndicator.m`
//! - Copyright (C) 2013, 2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne
//! - License: GPL-2.0-or-later (and compatible LGPL-2.1-or-later MediaStrike port)

#[allow(unused_imports)]
use crate::prelude::*;

/// `NSViewWidthSizable` autoresizing mask bit matching AppKit's `NSAutoresizingMaskOptions`.
pub const NS_VIEW_WIDTH_SIZABLE: u32 = 1 << 1;

/// RGBA color representation mirroring `NSColor` / `CGColor` values used by
/// `VLCLinearProgressIndicator`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct RgbaColor {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl RgbaColor {
    /// Creates a new RGBA color with components in `[0.0, 1.0]`.
    pub const fn new(r: f64, g: f64, b: f64, a: f64) -> Self {
        Self { r, g, b, a }
    }
}

/// `[NSColor VLClibraryProgressIndicatorBackgroundColor]`:
/// `[NSColor colorWithRed:37./255. green:41./255. blue:44./255. alpha:.8]`.
pub const VLC_LIBRARY_PROGRESS_INDICATOR_BACKGROUND_COLOR: RgbaColor =
    RgbaColor::new(37.0 / 255.0, 41.0 / 255.0, 44.0 / 255.0, 0.8);

/// `[NSColor VLCOrangeElementColor]` / fallback `[NSColor VLCAccentColor]`:
/// `[NSColor colorWithRed:1. green:.38 blue:.04 alpha:1.]`.
pub const VLC_ACCENT_COLOR: RgbaColor = RgbaColor::new(1.0, 0.38, 0.04, 1.0);

/// Geometry rectangle mirroring `NSRect` / `CGRect`.
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    /// Creates a new `Rect` from origin `(x, y)` and size `(width, height)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Layer-backing state mirroring `NSView.wantsLayer` and `CALayer.backgroundColor`.
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct LayerState {
    pub wants_layer: bool,
    pub background_color: Option<RgbaColor>,
}

/// Internal foreground bar subview (`_foregroundView`) owned by [`VlcLinearProgressIndicator`].
#[derive(Debug, Clone, PartialEq)]
pub struct ProgressForegroundView {
    pub frame: Rect,
    pub layer: LayerState,
    pub autoresizing_mask: u32,
    pub translates_autoresizing_mask_into_constraints: bool,
}

impl Default for ProgressForegroundView {
    fn default() -> Self {
        Self {
            frame: Rect::default(),
            layer: LayerState::default(),
            autoresizing_mask: 0,
            translates_autoresizing_mask_into_constraints: true,
        }
    }
}

/// Linear progress bar view mirroring `VLCLinearProgressIndicator` (`NSView` subclass).
///
/// Renders a layer-backed background track with a layer-backed `_foregroundView`
/// whose width scales proportionally to `progress` (clamped above at `1.0`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLinearProgressIndicator {
    frame: Rect,
    layer: LayerState,
    foreground_view: ProgressForegroundView,
    has_subview: bool,
    progress: f64,
}

impl Default for VlcLinearProgressIndicator {
    fn default() -> Self {
        Self::init_with_coder(Rect::default())
    }
}

impl VlcLinearProgressIndicator {
    /// Mirrors `-[VLCLinearProgressIndicator initWithFrame:]`.
    pub fn init_with_frame(frame_rect: Rect) -> Self {
        let mut indicator = Self {
            frame: frame_rect,
            layer: LayerState::default(),
            foreground_view: ProgressForegroundView::default(),
            has_subview: false,
            progress: 0.0,
        };
        indicator.setup_subviews();
        indicator
    }

    /// Convenience alias for [`Self::init_with_frame`].
    pub fn new(frame_rect: Rect) -> Self {
        Self::init_with_frame(frame_rect)
    }

    /// Mirrors `-[VLCLinearProgressIndicator initWithCoder:]`.
    pub fn init_with_coder(decoded_frame: Rect) -> Self {
        Self::init_with_frame(decoded_frame)
    }

    /// Mirrors `-[VLCLinearProgressIndicator setupSubviews]`.
    pub fn setup_subviews(&mut self) {
        self.layer.wants_layer = true;
        self.layer.background_color = Some(VLC_LIBRARY_PROGRESS_INDICATOR_BACKGROUND_COLOR);

        let mut fg_frame = self.frame;
        fg_frame.width = 0.0;

        self.foreground_view = ProgressForegroundView {
            frame: fg_frame,
            layer: LayerState {
                wants_layer: true,
                background_color: Some(VLC_ACCENT_COLOR),
            },
            autoresizing_mask: NS_VIEW_WIDTH_SIZABLE,
            translates_autoresizing_mask_into_constraints: false,
        };
        self.has_subview = true;
    }

    /// Mirrors `-[VLCLinearProgressIndicator setProgress:]`.
    ///
    /// Clamps values greater than `1.0` down to `1.0` and updates `_foregroundView.frame`
    /// width to `self.frame.width * progress`.
    pub fn set_progress(&mut self, mut progress: f64) {
        if progress > 1.0 {
            progress = 1.0;
        }

        let mut rect = self.frame;
        rect.width *= progress;
        self.foreground_view.frame = rect;
        self.progress = progress;
    }

    /// Returns the current progress value (`@property (nonatomic) CGFloat progress`).
    pub const fn progress(&self) -> f64 {
        self.progress
    }

    /// Returns the indicator's outer frame (`self.frame`).
    pub const fn frame(&self) -> Rect {
        self.frame
    }

    /// Returns the foreground fill view's frame (`_foregroundView.frame`).
    pub const fn foreground_frame(&self) -> Rect {
        self.foreground_view.frame
    }

    /// Returns the indicator's layer state (`self.layer`).
    pub const fn layer(&self) -> &LayerState {
        &self.layer
    }

    /// Returns the foreground subview (`_foregroundView`).
    pub const fn foreground_view(&self) -> &ProgressForegroundView {
        &self.foreground_view
    }

    /// Returns whether `setup_subviews` attached `_foregroundView`.
    pub const fn has_foreground_subview(&self) -> bool {
        self.has_subview
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_with_frame_configures_layers_and_zero_width_foreground() {
        let frame = Rect::new(10.0, 20.0, 200.0, 4.0);
        let indicator = VlcLinearProgressIndicator::init_with_frame(frame);

        assert!(indicator.has_foreground_subview());
        assert!(indicator.layer().wants_layer);
        assert_eq!(
            indicator.layer().background_color,
            Some(VLC_LIBRARY_PROGRESS_INDICATOR_BACKGROUND_COLOR)
        );
        assert_eq!(indicator.progress(), 0.0);

        let fg = indicator.foreground_view();
        assert!(fg.layer.wants_layer);
        assert_eq!(fg.layer.background_color, Some(VLC_ACCENT_COLOR));
        assert_eq!(fg.autoresizing_mask, NS_VIEW_WIDTH_SIZABLE);
        assert!(!fg.translates_autoresizing_mask_into_constraints);
        assert_eq!(fg.frame, Rect::new(10.0, 20.0, 0.0, 4.0));
    }

    #[test]
    fn set_progress_scales_foreground_width_proportionally() {
        let mut indicator = VlcLinearProgressIndicator::new(Rect::new(0.0, 0.0, 160.0, 6.0));
        indicator.set_progress(0.375);

        assert_eq!(indicator.progress(), 0.375);
        assert_eq!(
            indicator.foreground_frame(),
            Rect::new(0.0, 0.0, 60.0, 6.0)
        );
    }

    #[test]
    fn set_progress_clamps_values_above_one() {
        let mut indicator = VlcLinearProgressIndicator::init_with_frame(Rect::new(4.0, 8.0, 120.0, 2.0));
        indicator.set_progress(1.75);

        assert_eq!(indicator.progress(), 1.0);
        assert_eq!(
            indicator.foreground_frame(),
            Rect::new(4.0, 8.0, 120.0, 2.0)
        );
    }

    #[test]
    fn init_with_coder_runs_subview_setup() {
        let indicator = VlcLinearProgressIndicator::init_with_coder(Rect::new(0.0, 0.0, 80.0, 3.0));
        assert!(indicator.has_foreground_subview());
        assert_eq!(indicator.foreground_frame(), Rect::new(0.0, 0.0, 0.0, 3.0));
    }
}
