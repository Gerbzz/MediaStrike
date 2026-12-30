//! Pure-Rust port of `videolan/vlc` upstream file:
//! `modules/gui/macosx/views/VLCVisualEffectView.h`
//!
//! Original copyright and license:
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//! Licensed under the GNU General Public License v2.0 or later
//! (GPL-2.0-or-later) / compatible with MediaStrike's LGPL-2.1-or-later crate.
//!
//! `VLCVisualEffectView.h` declares `VLCVisualEffectView`, an `NSView` subclass
//! providing a glass background on macOS 26 and later with an `NSVisualEffectView`
//! fallback, exposing a read-only `contentView`, read-only `usesGlassEffect` flag,
//! fallback `material` / `blendingMode`, and `cornerRadius`.

use std::fmt;

use crate::prelude::*;

/// Compile-time SDK gate (`__MAC_OS_X_VERSION_MAX_ALLOWED >= 260000`) for `NSGlassEffectView`.
pub const MACOS_GLASS_MIN_SDK_VERSION: u32 = 260_000;

/// Default corner radius (`CGFloat`) when no explicit radius is set.
pub const DEFAULT_CORNER_RADIUS: f64 = 0.0;

/// Two-dimensional point in Cocoa view coordinates (`NSPoint` / `CGPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VisualEffectPoint {
    pub x: f64,
    pub y: f64,
}

impl VisualEffectPoint {
    /// Creates a point at `(x, y)`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// The origin point `(0.0, 0.0)` (`NSZeroPoint`).
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    /// Returns `true` when both coordinates are finite.
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// Two-dimensional extent in Cocoa view coordinates (`NSSize` / `CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VisualEffectSize {
    pub width: f64,
    pub height: f64,
}

impl VisualEffectSize {
    /// Creates a size with `width` and `height`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// The zero size `(0.0, 0.0)` (`NSZeroSize`).
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    /// Returns `true` when both dimensions are finite and non-negative.
    pub fn is_valid(self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 0.0
            && self.height >= 0.0
    }
}

/// Axis-aligned rectangle in Cocoa view coordinates (`NSRect` / `CGRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VisualEffectRect {
    pub origin: VisualEffectPoint,
    pub size: VisualEffectSize,
}

impl VisualEffectRect {
    /// Creates a rectangle from explicit components (`NSMakeRect`).
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: VisualEffectPoint::new(x, y),
            size: VisualEffectSize::new(width, height),
        }
    }

    /// Creates a rectangle from `origin` and `size`.
    pub const fn from_parts(origin: VisualEffectPoint, size: VisualEffectSize) -> Self {
        Self { origin, size }
    }

    /// The zero rectangle (`NSZeroRect`).
    pub const ZERO: Self = Self {
        origin: VisualEffectPoint::ZERO,
        size: VisualEffectSize::ZERO,
    };

    /// Returns `true` when origin and size are finite and dimensions are non-negative.
    pub fn is_valid(self) -> bool {
        self.origin.is_finite() && self.size.is_valid()
    }

    /// Returns the bounds rectangle anchored at `(0.0, 0.0)` with matching size.
    pub const fn as_bounds(self) -> Self {
        Self {
            origin: VisualEffectPoint::ZERO,
            size: self.size,
        }
    }
}

/// Backdrop material modeled after AppKit's `NSVisualEffectMaterial`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VisualEffectMaterial {
    /// Material for a window's titlebar (`NSVisualEffectMaterialTitlebar`).
    Titlebar,
    /// Material used to indicate selection (`NSVisualEffectMaterialSelection`).
    Selection,
    /// Material for menus (`NSVisualEffectMaterialMenu`).
    Menu,
    /// Material for popovers (`NSVisualEffectMaterialPopover`).
    #[default]
    Popover,
    /// Material for sidebars (`NSVisualEffectMaterialSidebar`).
    Sidebar,
    /// Material for inline header views (`NSVisualEffectMaterialHeaderView`).
    HeaderView,
    /// Material for sheets (`NSVisualEffectMaterialSheet`).
    Sheet,
    /// Material for window backgrounds (`NSVisualEffectMaterialWindowBackground`).
    WindowBackground,
    /// Material for HUD windows (`NSVisualEffectMaterialHudWindow`).
    HudWindow,
    /// Material for full-screen overlays (`NSVisualEffectMaterialFullScreenUI`).
    FullScreenUI,
    /// Material for tooltips (`NSVisualEffectMaterialToolTip`).
    ToolTip,
    /// Material for content backgrounds (`NSVisualEffectMaterialContentBackground`).
    ContentBackground,
    /// Material behind a window's content (`NSVisualEffectMaterialUnderWindowBackground`).
    UnderWindowBackground,
    /// Material behind a page's content (`NSVisualEffectMaterialUnderPageBackground`).
    UnderPageBackground,
}

/// Blending behavior modeled after AppKit's `NSVisualEffectBlendingMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VisualEffectBlendingMode {
    /// Blends with contents behind the window (`NSVisualEffectBlendingModeBehindWindow`).
    BehindWindow,
    /// Blends with contents within the same window (`NSVisualEffectBlendingModeWithinWindow`).
    #[default]
    WithinWindow,
}

/// Core Animation layer properties mirrored from `NSView.layer` / `CALayer`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VisualEffectLayerState {
    pub wants_layer: bool,
    pub masks_to_bounds: bool,
    pub corner_radius: f64,
    pub clips_to_bounds: bool,
}

impl Default for VisualEffectLayerState {
    fn default() -> Self {
        Self {
            wants_layer: true,
            masks_to_bounds: false,
            corner_radius: DEFAULT_CORNER_RADIUS,
            clips_to_bounds: false,
        }
    }
}

/// Pure-Rust representation of the read-only `NSView *contentView` hosted inside
/// `VLCVisualEffectView`.
///
/// Controls added to `content_view` determine the container's fitting size via
/// Auto Layout constraints (`translatesAutoresizingMaskIntoConstraints = NO`).
#[derive(Debug, Clone, PartialEq)]
pub struct VisualEffectContentView {
    frame: VisualEffectRect,
    bounds: VisualEffectRect,
    translates_autoresizing_mask_into_constraints: bool,
    hidden: bool,
    subview_count: usize,
}

impl Default for VisualEffectContentView {
    fn default() -> Self {
        Self::with_frame(VisualEffectRect::ZERO)
    }
}

impl VisualEffectContentView {
    /// Creates a content view matching the given bounds rectangle with Auto Layout enabled.
    pub const fn with_frame(frame: VisualEffectRect) -> Self {
        Self {
            frame,
            bounds: frame.as_bounds(),
            translates_autoresizing_mask_into_constraints: false,
            hidden: false,
            subview_count: 0,
        }
    }

    /// Returns the content view's frame rectangle.
    pub const fn frame(&self) -> VisualEffectRect {
        self.frame
    }

    /// Updates the content view's frame and derived bounds after validation.
    pub fn set_frame(&mut self, frame: VisualEffectRect) -> VlcResult<()> {
        if !frame.is_valid() {
            return Err(VlcError::InvalidArg(
                "VisualEffectContentView frame must have finite origin and non-negative finite size"
                    .to_owned(),
            ));
        }
        self.frame = frame;
        self.bounds = frame.as_bounds();
        Ok(())
    }

    /// Returns the content view's bounds rectangle.
    pub const fn bounds(&self) -> VisualEffectRect {
        self.bounds
    }

    /// Returns `translatesAutoresizingMaskIntoConstraints` (defaults to `false`).
    pub const fn translates_autoresizing_mask_into_constraints(&self) -> bool {
        self.translates_autoresizing_mask_into_constraints
    }

    /// Sets `translatesAutoresizingMaskIntoConstraints`.
    pub fn set_translates_autoresizing_mask_into_constraints(&mut self, translates: bool) {
        self.translates_autoresizing_mask_into_constraints = translates;
    }

    /// Returns whether the content view is hidden.
    pub const fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// Sets whether the content view is hidden.
    pub fn set_hidden(&mut self, hidden: bool) {
        self.hidden = hidden;
    }

    /// Returns the number of child controls registered in this content view.
    pub const fn subview_count(&self) -> usize {
        self.subview_count
    }

    /// Records adding a child control (`addSubview:`) to the content view.
    pub fn add_subview(&mut self) {
        self.subview_count = self.subview_count.saturating_add(1);
    }

    /// Records removing a child control from the content view.
    pub fn remove_subview(&mut self) {
        self.subview_count = self.subview_count.saturating_sub(1);
    }
}

/// Pure-Rust representation of `@interface VLCVisualEffectView : NSView`.
///
/// Uses a system glass effect on macOS 26+ (`uses_glass_effect == true`) or
/// falls back to an `NSVisualEffectView`-style backdrop configured via
/// `material` and `blending_mode`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVisualEffectView {
    frame: VisualEffectRect,
    bounds: VisualEffectRect,
    content_view: VisualEffectContentView,
    uses_glass_effect: bool,
    material: VisualEffectMaterial,
    blending_mode: VisualEffectBlendingMode,
    corner_radius: f64,
    layer: VisualEffectLayerState,
    fallback_layer: Option<VisualEffectLayerState>,
    effect_translates_autoresizing_mask_into_constraints: bool,
    needs_display: bool,
}

impl Default for VlcVisualEffectView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcVisualEffectView {
    /// Initializes a `VlcVisualEffectView` with zero frame using the visual-effect fallback.
    pub const fn new() -> Self {
        Self::init_internal(VisualEffectRect::ZERO, false)
    }

    /// Initializes a `VlcVisualEffectView` with a validated frame (`initWithFrame:`)
    /// using the visual-effect fallback (`uses_glass_effect = false`).
    pub fn with_frame(frame: VisualEffectRect) -> VlcResult<Self> {
        Self::with_frame_and_glass(frame, false)
    }

    /// Initializes a `VlcVisualEffectView` with a validated frame and explicit
    /// macOS 26+ glass effect mode (`uses_glass_effect`).
    pub fn with_frame_and_glass(
        frame: VisualEffectRect,
        uses_glass_effect: bool,
    ) -> VlcResult<Self> {
        if !frame.is_valid() {
            return Err(VlcError::InvalidArg(
                "VlcVisualEffectView frame must have finite origin and non-negative finite size"
                    .to_owned(),
            ));
        }
        Ok(Self::init_internal(frame, uses_glass_effect))
    }

    const fn init_internal(frame: VisualEffectRect, uses_glass_effect: bool) -> Self {
        let bounds = frame.as_bounds();
        let fallback_layer = if uses_glass_effect {
            None
        } else {
            Some(VisualEffectLayerState {
                wants_layer: true,
                masks_to_bounds: false,
                corner_radius: DEFAULT_CORNER_RADIUS,
                clips_to_bounds: false,
            })
        };
        Self {
            frame,
            bounds,
            content_view: VisualEffectContentView::with_frame(bounds),
            uses_glass_effect,
            material: VisualEffectMaterial::Popover,
            blending_mode: VisualEffectBlendingMode::WithinWindow,
            corner_radius: DEFAULT_CORNER_RADIUS,
            layer: VisualEffectLayerState {
                wants_layer: true,
                masks_to_bounds: false,
                corner_radius: DEFAULT_CORNER_RADIUS,
                clips_to_bounds: false,
            },
            fallback_layer,
            effect_translates_autoresizing_mask_into_constraints: false,
            needs_display: false,
        }
    }

    /// Returns the view's frame rectangle (`NSView.frame`).
    pub const fn frame(&self) -> VisualEffectRect {
        self.frame
    }

    /// Updates the view's frame and synchronizes `bounds` and `content_view` bounds.
    pub fn set_frame(&mut self, frame: VisualEffectRect) -> VlcResult<()> {
        if !frame.is_valid() {
            return Err(VlcError::InvalidArg(
                "VlcVisualEffectView frame must have finite origin and non-negative finite size"
                    .to_owned(),
            ));
        }
        self.frame = frame;
        self.bounds = frame.as_bounds();
        self.content_view.set_frame(self.bounds)?;
        self.needs_display = true;
        Ok(())
    }

    /// Returns the view's bounds rectangle (`NSView.bounds`).
    pub const fn bounds(&self) -> VisualEffectRect {
        self.bounds
    }

    /// Read-only accessor matching `@property (readonly) NSView *contentView;`.
    pub const fn content_view(&self) -> &VisualEffectContentView {
        &self.content_view
    }

    /// Mutable accessor allowing callers to attach controls to `contentView`.
    pub fn content_view_mut(&mut self) -> &mut VisualEffectContentView {
        &mut self.content_view
    }

    /// Read-only accessor matching `@property (readonly) BOOL usesGlassEffect;`.
    pub const fn uses_glass_effect(&self) -> bool {
        self.uses_glass_effect
    }

    /// Returns the configured visual-effect fallback material
    /// (`@property (nonatomic) NSVisualEffectMaterial material;`).
    pub const fn material(&self) -> VisualEffectMaterial {
        self.material
    }

    /// Sets the fallback `NSVisualEffectMaterial` (`setMaterial:`).
    ///
    /// When `uses_glass_effect` is `true`, the glass view uses the system material
    /// while storing this value for fallback symmetry.
    pub fn set_material(&mut self, material: VisualEffectMaterial) {
        if self.material != material {
            self.material = material;
            self.needs_display = true;
        }
    }

    /// Returns the configured visual-effect fallback blending mode
    /// (`@property (nonatomic) NSVisualEffectBlendingMode blendingMode;`).
    pub const fn blending_mode(&self) -> VisualEffectBlendingMode {
        self.blending_mode
    }

    /// Sets the fallback `NSVisualEffectBlendingMode` (`setBlendingMode:`).
    pub fn set_blending_mode(&mut self, blending_mode: VisualEffectBlendingMode) {
        if self.blending_mode != blending_mode {
            self.blending_mode = blending_mode;
            self.needs_display = true;
        }
    }

    /// Returns the configured corner radius in points (`@property (nonatomic) CGFloat cornerRadius;`).
    pub const fn corner_radius(&self) -> f64 {
        self.corner_radius
    }

    /// Updates `cornerRadius` (`setCornerRadius:`), propagating to the glass view or
    /// the fallback `NSVisualEffectView` layer and root layer.
    pub fn set_corner_radius(&mut self, corner_radius: f64) -> VlcResult<()> {
        if !corner_radius.is_finite() || corner_radius < 0.0 {
            return Err(VlcError::InvalidArg(
                "VlcVisualEffectView corner_radius must be finite and non-negative".to_owned(),
            ));
        }
        self.corner_radius = corner_radius;
        if !self.uses_glass_effect {
            self.layer.corner_radius = corner_radius;
            if let Some(ref mut fallback) = self.fallback_layer {
                fallback.corner_radius = corner_radius;
                fallback.masks_to_bounds = true;
            }
        }
        self.needs_display = true;
        Ok(())
    }

    /// Returns the root backing layer state (`self.layer`).
    pub const fn layer(&self) -> &VisualEffectLayerState {
        &self.layer
    }

    /// Returns the fallback `NSVisualEffectView` backing layer state when `uses_glass_effect` is `false`.
    pub const fn fallback_layer(&self) -> Option<&VisualEffectLayerState> {
        self.fallback_layer.as_ref()
    }

    /// Returns `effectView.translatesAutoresizingMaskIntoConstraints`.
    pub const fn effect_translates_autoresizing_mask_into_constraints(&self) -> bool {
        self.effect_translates_autoresizing_mask_into_constraints
    }

    /// Returns whether the view needs redrawing (`needsDisplay`).
    pub const fn needs_display(&self) -> bool {
        self.needs_display
    }

    /// Sets whether the view needs redrawing (`setNeedsDisplay:`).
    pub fn set_needs_display(&mut self, needs_display: bool) {
        self.needs_display = needs_display;
    }
}

impl fmt::Display for VlcVisualEffectView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VlcVisualEffectView(frame=({}, {}, {}x{}), glass={}, material={:?}, blending={:?}, radius={})",
            self.frame.origin.x,
            self.frame.origin.y,
            self.frame.size.width,
            self.frame.size.height,
            self.uses_glass_effect,
            self.material,
            self.blending_mode,
            self.corner_radius
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_initializes_with_fallback_visual_effect_contract() {
        let view = VlcVisualEffectView::default();
        assert!(!view.uses_glass_effect());
        assert_eq!(view.material(), VisualEffectMaterial::Popover);
        assert_eq!(view.blending_mode(), VisualEffectBlendingMode::WithinWindow);
        assert_eq!(view.corner_radius(), DEFAULT_CORNER_RADIUS);
        assert!(!view.content_view().translates_autoresizing_mask_into_constraints());
        assert!(!view.effect_translates_autoresizing_mask_into_constraints());
        assert!(view.layer().wants_layer);
        assert!(!view.layer().masks_to_bounds);
        assert!(!view.layer().clips_to_bounds);
        assert!(view.fallback_layer().is_some());
    }

    #[test]
    fn fallback_corner_radius_updates_root_and_fallback_layers() {
        let frame = VisualEffectRect::new(10.0, 20.0, 320.0, 180.0);
        let mut view = VlcVisualEffectView::with_frame(frame).expect("valid frame");
        assert_eq!(view.content_view().bounds(), VisualEffectRect::new(0.0, 0.0, 320.0, 180.0));

        view.set_material(VisualEffectMaterial::Sidebar);
        view.set_blending_mode(VisualEffectBlendingMode::BehindWindow);
        view.set_corner_radius(12.0).expect("valid corner radius");

        assert_eq!(view.material(), VisualEffectMaterial::Sidebar);
        assert_eq!(view.blending_mode(), VisualEffectBlendingMode::BehindWindow);
        assert_eq!(view.corner_radius(), 12.0);
        assert_eq!(view.layer().corner_radius, 12.0);

        let fallback = view.fallback_layer().expect("fallback layer present");
        assert_eq!(fallback.corner_radius, 12.0);
        assert!(fallback.masks_to_bounds);
        assert!(view.needs_display());
    }

    #[test]
    fn glass_effect_mode_omits_fallback_layer_and_preserves_radius() {
        let frame = VisualEffectRect::new(0.0, 0.0, 480.0, 300.0);
        let mut view = VlcVisualEffectView::with_frame_and_glass(frame, true).expect("valid frame");
        assert!(view.uses_glass_effect());
        assert!(view.fallback_layer().is_none());

        view.set_corner_radius(16.0).expect("valid corner radius");
        assert_eq!(view.corner_radius(), 16.0);
        assert_eq!(view.layer().corner_radius, DEFAULT_CORNER_RADIUS);
        assert!(!view.layer().masks_to_bounds);

        view.content_view_mut().add_subview();
        assert_eq!(view.content_view().subview_count(), 1);
    }

    #[test]
    fn rejects_invalid_frames_and_negative_or_non_finite_corner_radius() {
        assert!(matches!(
            VlcVisualEffectView::with_frame(VisualEffectRect::new(0.0, 0.0, -1.0, 100.0)),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VlcVisualEffectView::with_frame(VisualEffectRect::new(f64::NAN, 0.0, 10.0, 10.0)),
            Err(VlcError::InvalidArg(_))
        ));

        let mut view = VlcVisualEffectView::new();
        assert!(matches!(
            view.set_corner_radius(-2.5),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            view.set_corner_radius(f64::INFINITY),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            view.set_corner_radius(f64::NAN),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(view.corner_radius(), DEFAULT_CORNER_RADIUS);
    }
}
