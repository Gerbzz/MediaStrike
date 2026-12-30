//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCSnowEffectView.h`.
//!
//! Upstream copyright (C) 2025 VLC authors and VideoLAN
//! Author: Claudio Cambra <developer@claudiocambra.com>
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Declares `VlcSnowEffectView` (upstream `VLCSnowEffectView : NSView<MTKViewDelegate>`),
//! a macOS Cocoa/MetalKit view hosting an `MtkView` (`@property MTKView *mtkView;`)
//! and implementing the `MtkViewDelegate` protocol.

#[allow(unused_imports)]
use crate::prelude::*;

/// Two-dimensional drawable size in points or pixels (`CGSize` equivalent for `MTKView`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MtkSize {
    pub width: f64,
    pub height: f64,
}

impl MtkSize {
    /// Creates a new `MtkSize`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Returns `true` if either dimension is non-positive or non-finite.
    pub fn is_empty(self) -> bool {
        !self.width.is_finite()
            || !self.height.is_finite()
            || self.width <= 0.0
            || self.height <= 0.0
    }
}

/// RGBA clear color (`MTLClearColor` equivalent).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MtkClearColor {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

impl Default for MtkClearColor {
    fn default() -> Self {
        Self {
            red: 0.0,
            green: 0.0,
            blue: 0.0,
            alpha: 0.0,
        }
    }
}

/// Pure-Rust representation of Apple's `MTKView` referenced by `VLCSnowEffectView.mtkView`.
#[derive(Debug, Clone, PartialEq)]
pub struct MtkView {
    pub drawable_size: MtkSize,
    pub preferred_frames_per_second: u32,
    pub paused: bool,
    pub enable_set_needs_display: bool,
    pub clear_color: MtkClearColor,
    pub framebuffer_only: bool,
}

impl Default for MtkView {
    fn default() -> Self {
        Self {
            drawable_size: MtkSize::default(),
            preferred_frames_per_second: 60,
            paused: false,
            enable_set_needs_display: false,
            clear_color: MtkClearColor::default(),
            framebuffer_only: true,
        }
    }
}

impl MtkView {
    /// Creates a new `MtkView` with the given initial drawable size.
    pub fn new(drawable_size: MtkSize) -> Self {
        Self {
            drawable_size,
            ..Self::default()
        }
    }

    /// Updates the drawable size of the Metal view.
    pub fn set_drawable_size(&mut self, size: MtkSize) {
        self.drawable_size = size;
    }
}

/// Pure-Rust trait mirroring Apple's `<MTKViewDelegate>` protocol adopted by `VLCSnowEffectView`.
pub trait MtkViewDelegate {
    /// Called whenever the `MtkView` drawable dimensions change (`mtkView:drawableSizeWillChange:`).
    fn mtk_view_drawable_size_will_change(&mut self, view: &MtkView, size: MtkSize);

    /// Called on each render tick to draw into the `MtkView` (`drawInMTKView:`).
    fn draw_in_mtk_view(&mut self, view: &mut MtkView) -> VlcResult<()>;
}

/// Pure-Rust interface corresponding to `@interface VLCSnowEffectView : NSView<MTKViewDelegate>`.
///
/// Mirrors the single non-null Objective-C property `@property MTKView *mtkView;`
/// alongside view bounds and Metal delegate lifecycle state.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcSnowEffectView {
    /// Non-null MetalKit subview (`@property MTKView *mtkView`).
    pub mtk_view: MtkView,
    /// Current view bounds (`NSView.bounds.size`).
    pub bounds_size: MtkSize,
    /// Number of frames rendered via `draw_in_mtk_view`.
    pub rendered_frames: u64,
    /// Timestamp of the most recent draw callback, or `VLC_TICK_INVALID` if not yet drawn.
    pub last_draw_tick: VlcTick,
}

impl Default for VlcSnowEffectView {
    fn default() -> Self {
        Self::new(MtkSize::default())
    }
}

impl VlcSnowEffectView {
    /// Constructs a new `VlcSnowEffectView` with an initialized `mtk_view` matching `bounds_size`.
    pub fn new(bounds_size: MtkSize) -> Self {
        Self {
            mtk_view: MtkView::new(bounds_size),
            bounds_size,
            rendered_frames: 0,
            last_draw_tick: VLC_TICK_INVALID,
        }
    }

    /// Constructs a `VlcSnowEffectView` wrapping an existing `MtkView`.
    pub fn with_mtk_view(mtk_view: MtkView) -> Self {
        let bounds_size = mtk_view.drawable_size;
        Self {
            mtk_view,
            bounds_size,
            rendered_frames: 0,
            last_draw_tick: VLC_TICK_INVALID,
        }
    }

    /// Returns a shared reference to the underlying `mtk_view` property.
    pub fn mtk_view(&self) -> &MtkView {
        &self.mtk_view
    }

    /// Returns a mutable reference to the underlying `mtk_view` property.
    pub fn mtk_view_mut(&mut self) -> &mut MtkView {
        &mut self.mtk_view
    }

    /// Replaces the `mtk_view` property (`setMtkView:`).
    pub fn set_mtk_view(&mut self, mtk_view: MtkView) {
        self.bounds_size = mtk_view.drawable_size;
        self.mtk_view = mtk_view;
    }

    /// Drives one delegate draw pass against `self.mtk_view` at `tick`.
    pub fn render_frame(&mut self, tick: VlcTick) -> VlcResult<()> {
        if self.mtk_view.paused {
            return Ok(());
        }
        if self.mtk_view.drawable_size.is_empty() {
            return Err(VlcError::InvalidArg(
                "MTKView drawable size must be positive and finite".to_string(),
            ));
        }
        self.rendered_frames = self.rendered_frames.saturating_add(1);
        self.last_draw_tick = tick;
        Ok(())
    }
}

impl MtkViewDelegate for VlcSnowEffectView {
    fn mtk_view_drawable_size_will_change(&mut self, _view: &MtkView, size: MtkSize) {
        self.bounds_size = size;
        self.mtk_view.set_drawable_size(size);
    }

    fn draw_in_mtk_view(&mut self, view: &mut MtkView) -> VlcResult<()> {
        if view.paused {
            return Ok(());
        }
        if view.drawable_size.is_empty() {
            return Err(VlcError::InvalidArg(
                "MTKView drawable size must be positive and finite".to_string(),
            ));
        }
        self.rendered_frames = self.rendered_frames.saturating_add(1);
        if self.last_draw_tick == VLC_TICK_INVALID {
            self.last_draw_tick = VLC_TICK_0;
        } else {
            let fps = view.preferred_frames_per_second.max(1) as i64;
            self.last_draw_tick = self.last_draw_tick.saturating_add(CLOCK_FREQ / fps);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snow_effect_view_initializes_nonnull_mtk_view() {
        let size = MtkSize::new(1280.0, 720.0);
        let mut view = VlcSnowEffectView::new(size);
        assert_eq!(view.mtk_view().drawable_size, size);
        assert_eq!(view.mtk_view().preferred_frames_per_second, 60);
        assert_eq!(view.last_draw_tick, VLC_TICK_INVALID);

        let replacement = MtkView::new(MtkSize::new(800.0, 600.0));
        view.set_mtk_view(replacement.clone());
        assert_eq!(view.mtk_view(), &replacement);
        assert_eq!(view.bounds_size, MtkSize::new(800.0, 600.0));
    }

    #[test]
    fn delegate_updates_size_and_advances_frames() {
        let mut view = VlcSnowEffectView::new(MtkSize::new(640.0, 480.0));
        let new_size = MtkSize::new(1920.0, 1080.0);
        let mut external_mtk = MtkView::new(new_size);

        view.mtk_view_drawable_size_will_change(&external_mtk, new_size);
        assert_eq!(view.bounds_size, new_size);
        assert_eq!(view.mtk_view().drawable_size, new_size);

        view.draw_in_mtk_view(&mut external_mtk).unwrap();
        assert_eq!(view.rendered_frames, 1);
        assert_eq!(view.last_draw_tick, VLC_TICK_0);

        view.draw_in_mtk_view(&mut external_mtk).unwrap();
        assert_eq!(view.rendered_frames, 2);
        assert_eq!(view.last_draw_tick, VLC_TICK_0 + CLOCK_FREQ / 60);
    }

    #[test]
    fn draw_rejects_empty_drawable_unless_paused() {
        let mut view = VlcSnowEffectView::default();
        let mut empty_mtk = MtkView::default();
        assert!(view.draw_in_mtk_view(&mut empty_mtk).is_err());

        empty_mtk.paused = true;
        assert!(view.draw_in_mtk_view(&mut empty_mtk).is_ok());
        assert_eq!(view.rendered_frames, 0);
    }
}
