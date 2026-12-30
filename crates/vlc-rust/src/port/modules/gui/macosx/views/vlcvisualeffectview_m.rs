//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCVisualEffectView.m`
//! (with public interface declarations from `modules/gui/macosx/views/VLCVisualEffectView.h`).
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//!
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.
//!
//! You should have received a copy of the GNU General Public License
//! along with this program; if not, write to the Free Software
//! Foundation, Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::fmt;

use crate::prelude::*;

/// Compile-time / SDK threshold corresponding to `__MAC_OS_X_VERSION_MAX_ALLOWED >= 260000`.
pub const MAC_OS_X_VERSION_MAX_ALLOWED_26_0: u32 = 260_000;

/// Default corner radius assigned by macOS `NSGlassEffectView` when initialized before
/// an explicit override is applied.
pub const DEFAULT_GLASS_CORNER_RADIUS: f64 = 16.0;

/// Semantic macOS version tuple used to evaluate `@available(macOS ...)` branches.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct MacOsVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl MacOsVersion {
    pub const V10_14: Self = Self::new(10, 14, 0);
    pub const V14_0: Self = Self::new(14, 0, 0);
    pub const V26_0: Self = Self::new(26, 0, 0);

    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self { major, minor, patch }
    }

    /// Returns `true` when `self >= required`, matching `@available(macOS X.Y.Z, *)`.
    pub const fn at_least(self, required: Self) -> bool {
        if self.major != required.major {
            return self.major > required.major;
        }
        if self.minor != required.minor {
            return self.minor > required.minor;
        }
        self.patch >= required.patch
    }
}

impl Default for MacOsVersion {
    fn default() -> Self {
        Self::V26_0
    }
}

/// Captures both the SDK max-allowed version and runtime OS version so callers can
/// deterministically exercise the macOS 26 glass path and pre-26 visual-effect fallbacks.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct MacOsRuntime {
    pub os_version: MacOsVersion,
    pub sdk_max_allowed: u32,
    pub default_glass_corner_radius: f64,
}

impl MacOsRuntime {
    pub const fn new(os_version: MacOsVersion, sdk_max_allowed: u32) -> Self {
        Self {
            os_version,
            sdk_max_allowed,
            default_glass_corner_radius: DEFAULT_GLASS_CORNER_RADIUS,
        }
    }

    /// Returns `true` when both the compile-time SDK check (`>= 260000`) and runtime
    /// `@available(macOS 26.0, *)` succeed.
    pub const fn supports_glass_effect(self) -> bool {
        self.sdk_max_allowed >= MAC_OS_X_VERSION_MAX_ALLOWED_26_0
            && self.os_version.at_least(MacOsVersion::V26_0)
    }
}

impl Default for MacOsRuntime {
    fn default() -> Self {
        Self::new(MacOsVersion::V26_0, MAC_OS_X_VERSION_MAX_ALLOWED_26_0)
    }
}

/// 2D point matching Cocoa `NSPoint` / `CGPoint`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size matching Cocoa `NSSize` / `CGSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Axis-aligned rectangle matching Cocoa `NSRect` / `CGRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub const ZERO: Self = Self {
        origin: Point::ZERO,
        size: Size::ZERO,
    };

    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    /// Equivalent to `NSView.bounds` (`origin = (0, 0)`, `size = frame.size`).
    pub const fn bounds_from_frame(self) -> Self {
        Self {
            origin: Point::ZERO,
            size: self.size,
        }
    }
}

/// Edge pinned when `applyConstraintsToFillSuperview` is invoked from `NSView+VLCAdditions`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FillConstraintEdge {
    Top,
    Bottom,
    Leading,
    Trailing,
}

impl FillConstraintEdge {
    pub const ALL: [Self; 4] = [
        Self::Top,
        Self::Bottom,
        Self::Leading,
        Self::Trailing,
    ];
}

/// Activated Auto Layout constraint pinning an edge to its superview.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SuperviewConstraint {
    pub edge: FillConstraintEdge,
    pub constant: i32,
    pub active: bool,
}

fn build_fill_superview_constraints() -> Vec<SuperviewConstraint> {
    FillConstraintEdge::ALL
        .iter()
        .copied()
        .map(|edge| SuperviewConstraint {
            edge,
            constant: 0,
            active: true,
        })
        .collect()
}

/// CALayer properties mutated by `VLCVisualEffectView`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LayerState {
    pub corner_radius: f64,
    pub masks_to_bounds: bool,
}

/// State of an `NSView` node managed by `VLCVisualEffectView` (such as `contentView`).
#[derive(Debug, Clone, PartialEq)]
pub struct ViewNodeState {
    pub frame: Rect,
    pub bounds: Rect,
    pub wants_layer: bool,
    pub layer: LayerState,
    pub clips_to_bounds: Option<bool>,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub superview_constraints: Vec<SuperviewConstraint>,
}

impl ViewNodeState {
    pub fn with_frame(frame: Rect) -> Self {
        Self {
            frame,
            bounds: frame.bounds_from_frame(),
            wants_layer: false,
            layer: LayerState::default(),
            clips_to_bounds: None,
            translates_autoresizing_mask_into_constraints: true,
            superview_constraints: Vec::new(),
        }
    }

    /// Equivalent to `[view applyConstraintsToFillSuperview]`.
    pub fn apply_constraints_to_fill_superview(&mut self) {
        self.superview_constraints = build_fill_superview_constraints();
    }
}

/// AppKit `NSVisualEffectMaterial` constants.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(isize)]
pub enum VisualEffectMaterial {
    AppearanceBased = 0,
    Light = 1,
    Dark = 2,
    Titlebar = 3,
    Selection = 4,
    Menu = 5,
    Popover = 6,
    Sidebar = 7,
    MediumLight = 8,
    UltraDark = 9,
    HeaderView = 10,
    Sheet = 11,
    WindowBackground = 12,
    HudWindow = 13,
    FullScreenUI = 17,
    ToolTip = 18,
    ContentBackground = 19,
    UnderWindowBackground = 21,
    UnderPageBackground = 22,
}

impl fmt::Display for VisualEffectMaterial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::AppearanceBased => "appearanceBased",
            Self::Light => "light",
            Self::Dark => "dark",
            Self::Titlebar => "titlebar",
            Self::Selection => "selection",
            Self::Menu => "menu",
            Self::Popover => "popover",
            Self::Sidebar => "sidebar",
            Self::MediumLight => "mediumLight",
            Self::UltraDark => "ultraDark",
            Self::HeaderView => "headerView",
            Self::Sheet => "sheet",
            Self::WindowBackground => "windowBackground",
            Self::HudWindow => "hudWindow",
            Self::FullScreenUI => "fullScreenUI",
            Self::ToolTip => "toolTip",
            Self::ContentBackground => "contentBackground",
            Self::UnderWindowBackground => "underWindowBackground",
            Self::UnderPageBackground => "underPageBackground",
        };
        f.write_str(name)
    }
}

/// AppKit `NSVisualEffectBlendingMode` constants.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(isize)]
pub enum VisualEffectBlendingMode {
    BehindWindow = 0,
    #[default]
    WithinWindow = 1,
}

impl fmt::Display for VisualEffectBlendingMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BehindWindow => f.write_str("behindWindow"),
            Self::WithinWindow => f.write_str("withinWindow"),
        }
    }
}

/// State of the macOS 26+ `NSGlassEffectView` backing view.
#[derive(Debug, Clone, PartialEq)]
pub struct GlassEffectViewState {
    pub frame: Rect,
    pub corner_radius: f64,
    pub has_content_view: bool,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub superview_constraints: Vec<SuperviewConstraint>,
}

/// State of the fallback `NSVisualEffectView` backing view.
#[derive(Debug, Clone, PartialEq)]
pub struct VisualEffectViewState {
    pub frame: Rect,
    pub material: VisualEffectMaterial,
    pub blending_mode: VisualEffectBlendingMode,
    pub wants_layer: bool,
    pub layer: LayerState,
    pub has_content_view_subview: bool,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub superview_constraints: Vec<SuperviewConstraint>,
}

/// Backing effect view stored in the private `effectView` property.
#[derive(Debug, Clone, PartialEq)]
pub enum EffectViewBackend {
    Glass(GlassEffectViewState),
    VisualEffect(VisualEffectViewState),
}

impl EffectViewBackend {
    pub fn translates_autoresizing_mask_into_constraints(&self) -> bool {
        match self {
            Self::Glass(v) => v.translates_autoresizing_mask_into_constraints,
            Self::VisualEffect(v) => v.translates_autoresizing_mask_into_constraints,
        }
    }

    pub fn superview_constraints(&self) -> &[SuperviewConstraint] {
        match self {
            Self::Glass(v) => &v.superview_constraints,
            Self::VisualEffect(v) => &v.superview_constraints,
        }
    }
}

/// How the `VLCVisualEffectView` instance was constructed.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InitOrigin {
    Frame,
    Coder,
}

/// A glass background on macOS 26 and later, with a visual-effect fallback.
///
/// Controls are added to `content_view`; its constraints determine this view's
/// fitting size. Mirrors `VLCVisualEffectView` in `VLCVisualEffectView.h`/`.m`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVisualEffectView {
    frame: Rect,
    bounds: Rect,
    wants_layer: bool,
    layer: LayerState,
    clips_to_bounds: Option<bool>,
    init_origin: InitOrigin,
    runtime: MacOsRuntime,
    content_view: ViewNodeState,
    uses_glass_effect: bool,
    material: VisualEffectMaterial,
    blending_mode: VisualEffectBlendingMode,
    corner_radius: f64,
    effect_view: EffectViewBackend,
}

impl VlcVisualEffectView {
    /// Mirrors `- (instancetype)initWithFrame:(NSRect)frameRect` using the default
    /// modern macOS runtime profile.
    pub fn init_with_frame(frame_rect: Rect) -> Self {
        Self::init_with_frame_for_runtime(frame_rect, MacOsRuntime::default())
    }

    /// Mirrors `- (instancetype)initWithFrame:(NSRect)frameRect` for a specific
    /// `MacOsRuntime` configuration.
    pub fn init_with_frame_for_runtime(frame_rect: Rect, runtime: MacOsRuntime) -> Self {
        Self::create_and_setup(frame_rect, InitOrigin::Frame, runtime)
    }

    /// Mirrors `- (instancetype)initWithCoder:(NSCoder *)coder`.
    pub fn init_with_coder(frame_rect: Rect, runtime: MacOsRuntime) -> Self {
        Self::create_and_setup(frame_rect, InitOrigin::Coder, runtime)
    }

    fn create_and_setup(frame_rect: Rect, init_origin: InitOrigin, runtime: MacOsRuntime) -> Self {
        let bounds = frame_rect.bounds_from_frame();
        let mut content_view = ViewNodeState::with_frame(bounds);
        content_view.translates_autoresizing_mask_into_constraints = false;

        let clips_to_bounds = if runtime.os_version.at_least(MacOsVersion::V14_0) {
            Some(false)
        } else {
            None
        };

        let material = if runtime.os_version.at_least(MacOsVersion::V10_14) {
            VisualEffectMaterial::Popover
        } else {
            VisualEffectMaterial::Sidebar
        };
        let blending_mode = VisualEffectBlendingMode::WithinWindow;

        let (effect_view, uses_glass_effect, corner_radius) = if runtime.supports_glass_effect() {
            let glass = GlassEffectViewState {
                frame: bounds,
                corner_radius: runtime.default_glass_corner_radius,
                has_content_view: true,
                translates_autoresizing_mask_into_constraints: false,
                superview_constraints: build_fill_superview_constraints(),
            };
            (
                EffectViewBackend::Glass(glass),
                true,
                runtime.default_glass_corner_radius,
            )
        } else {
            content_view.apply_constraints_to_fill_superview();
            let visual_effect = VisualEffectViewState {
                frame: bounds,
                material,
                blending_mode,
                wants_layer: true,
                layer: LayerState::default(),
                has_content_view_subview: true,
                translates_autoresizing_mask_into_constraints: false,
                superview_constraints: build_fill_superview_constraints(),
            };
            (EffectViewBackend::VisualEffect(visual_effect), false, 0.0)
        };

        Self {
            frame: frame_rect,
            bounds,
            wants_layer: true,
            layer: LayerState {
                corner_radius: 0.0,
                masks_to_bounds: false,
            },
            clips_to_bounds,
            init_origin,
            runtime,
            content_view,
            uses_glass_effect,
            material,
            blending_mode,
            corner_radius,
            effect_view,
        }
    }

    /// Re-runs `- (void)setupView` on an existing instance, preserving `frame` and `runtime`.
    pub fn setup_view(&mut self) {
        *self = Self::create_and_setup(self.frame, self.init_origin, self.runtime);
    }

    pub fn frame(&self) -> Rect {
        self.frame
    }

    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    pub fn wants_layer(&self) -> bool {
        self.wants_layer
    }

    pub fn layer(&self) -> &LayerState {
        &self.layer
    }

    pub fn clips_to_bounds(&self) -> Option<bool> {
        self.clips_to_bounds
    }

    pub fn init_origin(&self) -> InitOrigin {
        self.init_origin
    }

    pub fn content_view(&self) -> &ViewNodeState {
        &self.content_view
    }

    pub fn uses_glass_effect(&self) -> bool {
        self.uses_glass_effect
    }

    pub fn material(&self) -> VisualEffectMaterial {
        self.material
    }

    /// Mirrors `- (void)setMaterial:(NSVisualEffectMaterial)material`.
    pub fn set_material(&mut self, material: VisualEffectMaterial) {
        self.material = material;
        if let EffectViewBackend::VisualEffect(ref mut visual_effect) = self.effect_view {
            visual_effect.material = material;
        }
    }

    pub fn blending_mode(&self) -> VisualEffectBlendingMode {
        self.blending_mode
    }

    /// Mirrors `- (void)setBlendingMode:(NSVisualEffectBlendingMode)blendingMode`.
    pub fn set_blending_mode(&mut self, blending_mode: VisualEffectBlendingMode) {
        self.blending_mode = blending_mode;
        if let EffectViewBackend::VisualEffect(ref mut visual_effect) = self.effect_view {
            visual_effect.blending_mode = blending_mode;
        }
    }

    pub fn corner_radius(&self) -> f64 {
        self.corner_radius
    }

    /// Mirrors `- (void)setCornerRadius:(CGFloat)cornerRadius`.
    pub fn set_corner_radius(&mut self, corner_radius: f64) {
        self.corner_radius = corner_radius;
        match self.effect_view {
            EffectViewBackend::Glass(ref mut glass) => {
                glass.corner_radius = corner_radius;
            }
            EffectViewBackend::VisualEffect(ref mut visual_effect) => {
                visual_effect.layer.corner_radius = corner_radius;
                visual_effect.layer.masks_to_bounds = true;
                self.layer.corner_radius = corner_radius;
            }
        }
    }

    /// Checked variant validating that `corner_radius` is finite and non-negative.
    pub fn try_set_corner_radius(&mut self, corner_radius: f64) -> VlcResult<()> {
        if !corner_radius.is_finite() || corner_radius < 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "corner_radius must be finite and non-negative, got {corner_radius}"
            )));
        }
        self.set_corner_radius(corner_radius);
        Ok(())
    }

    pub fn effect_view(&self) -> &EffectViewBackend {
        &self.effect_view
    }

    /// Mirrors `@property (readonly, nullable) NSVisualEffectView *visualEffectView`.
    pub fn visual_effect_view(&self) -> Option<&VisualEffectViewState> {
        match &self.effect_view {
            EffectViewBackend::VisualEffect(view) => Some(view),
            EffectViewBackend::Glass(_) => None,
        }
    }

    /// Returns the backing `NSGlassEffectView` state when `uses_glass_effect()` is `true`.
    pub fn glass_effect_view(&self) -> Option<&GlassEffectViewState> {
        match &self.effect_view {
            EffectViewBackend::Glass(view) => Some(view),
            EffectViewBackend::VisualEffect(_) => None,
        }
    }

    /// Exports diagnostic state into `VlcMeta` for inspector / telemetry integration.
    pub fn to_meta(&self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        meta.set(
            "backend",
            if self.uses_glass_effect {
                "NSGlassEffectView"
            } else {
                "NSVisualEffectView"
            },
        );
        meta.set("material", self.material.to_string());
        meta.set("blendingMode", self.blending_mode.to_string());
        meta.set("cornerRadius", format!("{:.2}", self.corner_radius));
        meta
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_effect_used_on_macos_26_with_matching_sdk() {
        let frame = Rect::new(10.0, 20.0, 320.0, 180.0);
        let view = VlcVisualEffectView::init_with_frame(frame);

        assert!(view.uses_glass_effect());
        assert!(view.visual_effect_view().is_none());
        let glass = view.glass_effect_view().expect("expected glass backend");
        assert!(glass.has_content_view);
        assert_eq!(glass.frame, Rect::new(0.0, 0.0, 320.0, 180.0));
        assert_eq!(view.corner_radius(), DEFAULT_GLASS_CORNER_RADIUS);
        assert_eq!(view.clips_to_bounds(), Some(false));
        assert!(!view.layer().masks_to_bounds);
        assert_eq!(view.material(), VisualEffectMaterial::Popover);
        assert_eq!(view.blending_mode(), VisualEffectBlendingMode::WithinWindow);
        assert_eq!(view.effect_view().superview_constraints().len(), 4);
        assert!(!view.content_view().translates_autoresizing_mask_into_constraints);
    }

    #[test]
    fn visual_effect_fallback_and_legacy_material_selection() {
        let frame = Rect::new(0.0, 0.0, 200.0, 100.0);

        let sonoma = MacOsRuntime::new(MacOsVersion::new(14, 5, 0), MAC_OS_X_VERSION_MAX_ALLOWED_26_0);
        let mut view = VlcVisualEffectView::init_with_coder(frame, sonoma);
        assert!(!view.uses_glass_effect());
        assert_eq!(view.init_origin(), InitOrigin::Coder);
        assert_eq!(view.clips_to_bounds(), Some(false));
        assert_eq!(view.material(), VisualEffectMaterial::Popover);
        assert_eq!(view.content_view().superview_constraints.len(), 4);

        view.set_material(VisualEffectMaterial::HudWindow);
        view.set_blending_mode(VisualEffectBlendingMode::BehindWindow);
        let vev = view.visual_effect_view().expect("expected visual effect backend");
        assert_eq!(vev.material, VisualEffectMaterial::HudWindow);
        assert_eq!(vev.blending_mode, VisualEffectBlendingMode::BehindWindow);
        assert!(vev.wants_layer);

        let high_sierra = MacOsRuntime::new(MacOsVersion::new(10, 13, 6), 101_306);
        let legacy = VlcVisualEffectView::init_with_frame_for_runtime(frame, high_sierra);
        assert_eq!(legacy.material(), VisualEffectMaterial::Sidebar);
        assert_eq!(legacy.clips_to_bounds(), None);
    }

    #[test]
    fn corner_radius_updates_glass_vs_visual_effect_layers() {
        let frame = Rect::new(0.0, 0.0, 400.0, 240.0);

        let mut glass_view = VlcVisualEffectView::init_with_frame(frame);
        glass_view.set_corner_radius(12.5);
        assert_eq!(glass_view.corner_radius(), 12.5);
        assert_eq!(glass_view.glass_effect_view().unwrap().corner_radius, 12.5);
        assert_eq!(glass_view.layer().corner_radius, 0.0);
        assert!(!glass_view.layer().masks_to_bounds);

        let fallback_rt = MacOsRuntime::new(MacOsVersion::new(15, 2, 0), MAC_OS_X_VERSION_MAX_ALLOWED_26_0);
        let mut fallback_view = VlcVisualEffectView::init_with_frame_for_runtime(frame, fallback_rt);
        fallback_view.try_set_corner_radius(8.0).unwrap();
        assert_eq!(fallback_view.corner_radius(), 8.0);
        assert_eq!(fallback_view.layer().corner_radius, 8.0);
        let vev = fallback_view.visual_effect_view().unwrap();
        assert_eq!(vev.layer.corner_radius, 8.0);
        assert!(vev.layer.masks_to_bounds);

        assert!(matches!(
            fallback_view.try_set_corner_radius(-1.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(
            fallback_view.to_meta().get("backend"),
            Some("NSVisualEffectView")
        );
    }
}
