//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCLoadingOverlayView.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCLoadingOverlayView.m` (and paired header `VLCLoadingOverlayView.h`)
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   matching upstream `modules/gui/macosx/views/VLCLoadingOverlayView.m`.

#[allow(unused_imports)]
use crate::prelude::*;

/// Default width of the centered spinning progress indicator (`NSMakeRect(0, 0, 48, 48)`).
pub const DEFAULT_INDICATOR_WIDTH: f64 = 48.0;

/// Default height of the centered spinning progress indicator (`NSMakeRect(0, 0, 48, 48)`).
pub const DEFAULT_INDICATOR_HEIGHT: f64 = 48.0;

/// Minimum macOS major version at which `centerXAnchor` binds to `safeAreaLayoutGuide.centerXAnchor`.
pub const SAFE_AREA_CENTER_X_MIN_MACOS_MAJOR: u32 = 26;

/// Minimum macOS minor version paired with [`SAFE_AREA_CENTER_X_MIN_MACOS_MAJOR`].
pub const SAFE_AREA_CENTER_X_MIN_MACOS_MINOR: u32 = 0;

/// 2D point mirroring AppKit `NSPoint`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size mirroring AppKit `NSSize`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Rectangle mirroring AppKit `NSRect` (`NSMakeRect`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    /// Constructs a rectangle equivalent to `NSMakeRect(x, y, width, height)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }

    pub const fn zero() -> Self {
        Self::new(0.0, 0.0, 0.0, 0.0)
    }
}

/// Visual effect blending mode mirroring AppKit `NSVisualEffectBlendingMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NsVisualEffectBlendingMode {
    #[default]
    BehindWindow,
    WithinWindow,
}

/// Visual effect material mirroring AppKit `NSVisualEffectMaterial`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NsVisualEffectMaterial {
    Titlebar,
    Selection,
    Menu,
    #[default]
    Popover,
    Sidebar,
    HeaderView,
    Sheet,
    WindowBackground,
    HudWindow,
    FullScreenUi,
    ToolTip,
    ContentBackground,
    UnderWindowBackground,
    UnderPageBackground,
}

/// Progress indicator visual style mirroring AppKit `NSProgressIndicatorStyle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NsProgressIndicatorStyle {
    #[default]
    Bar,
    Spinning,
}

/// Pure-Rust representation of AppKit `NSProgressIndicator`.
#[derive(Debug, Clone, PartialEq)]
pub struct NsProgressIndicator {
    pub frame: NsRect,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub indeterminate: bool,
    pub style: NsProgressIndicatorStyle,
}

impl NsProgressIndicator {
    /// Mirrors `[[NSProgressIndicator alloc] initWithFrame:frameRect]`.
    pub const fn init_with_frame(frame: NsRect) -> Self {
        Self {
            frame,
            translates_autoresizing_mask_into_constraints: true,
            indeterminate: false,
            style: NsProgressIndicatorStyle::Bar,
        }
    }
}

impl Default for NsProgressIndicator {
    fn default() -> Self {
        Self::init_with_frame(NsRect::zero())
    }
}

/// Minimal archive decoder placeholder mirroring `NSCoder` for `initWithCoder:`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NsCoder {
    pub allows_keyed_coding: bool,
}

impl NsCoder {
    pub const fn new(allows_keyed_coding: bool) -> Self {
        Self { allows_keyed_coding }
    }
}

/// Operating system version check mirroring `@available(macOS 26.0, *)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MacOsVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl MacOsVersion {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self { major, minor, patch }
    }

    pub const fn is_at_least(self, major: u32, minor: u32) -> bool {
        if self.major != major {
            self.major > major
        } else {
            self.minor >= minor
        }
    }
}

impl Default for MacOsVersion {
    fn default() -> Self {
        Self::new(SAFE_AREA_CENTER_X_MIN_MACOS_MAJOR, SAFE_AREA_CENTER_X_MIN_MACOS_MINOR, 0)
    }
}

/// Anchor target owner in Auto Layout constraints created by `setup`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayoutAnchorTarget {
    Indicator,
    OverlayView,
    SafeAreaLayoutGuide,
}

/// Auto Layout axis anchor kind (`centerXAnchor` / `centerYAnchor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayoutCenterAnchor {
    CenterX,
    CenterY,
}

/// Endpoint of an equality Auto Layout constraint (`target.anchor == other.anchor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LayoutAnchorRef {
    pub target: LayoutAnchorTarget,
    pub anchor: LayoutCenterAnchor,
}

impl LayoutAnchorRef {
    pub const fn new(target: LayoutAnchorTarget, anchor: LayoutCenterAnchor) -> Self {
        Self { target, anchor }
    }
}

/// Pure-Rust representation of an Auto Layout `NSLayoutConstraint` equality relation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LayoutConstraint {
    pub first: LayoutAnchorRef,
    pub second: LayoutAnchorRef,
}

impl LayoutConstraint {
    pub const fn equal_to(first: LayoutAnchorRef, second: LayoutAnchorRef) -> Self {
        Self { first, second }
    }
}

/// Subview slot added to [`VlcLoadingOverlayView`] during `setup`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OverlaySubview {
    Indicator,
}

/// Translucent visual-effect loading overlay containing a centered spinning indicator.
///
/// Direct pure-Rust port of `VLCLoadingOverlayView : NSVisualEffectView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLoadingOverlayView {
    pub frame: NsRect,
    pub blending_mode: NsVisualEffectBlendingMode,
    pub material: NsVisualEffectMaterial,
    indicator: NsProgressIndicator,
    pub subviews: Vec<OverlaySubview>,
    pub constraints: Vec<LayoutConstraint>,
    pub macos_version: MacOsVersion,
}

impl VlcLoadingOverlayView {
    /// Equivalent to `-[VLCLoadingOverlayView init]`.
    pub fn init() -> Self {
        Self::init_with_frame(NsRect::zero())
    }

    /// Idiomatic Rust alias for [`VlcLoadingOverlayView::init`].
    pub fn new() -> Self {
        Self::init()
    }

    /// Equivalent to `-[VLCLoadingOverlayView initWithCoder:]`.
    pub fn init_with_coder(_coder: &NsCoder) -> Self {
        Self::init_with_frame(NsRect::zero())
    }

    /// Equivalent to `-[VLCLoadingOverlayView initWithFrame:]`.
    pub fn init_with_frame(frame_rect: NsRect) -> Self {
        Self::init_with_frame_for_macos(frame_rect, MacOsVersion::default())
    }

    /// Constructs the overlay with an explicit macOS deployment/runtime version for
    /// `@available(macOS 26.0, *)` safe-area centering selection.
    pub fn init_with_frame_for_macos(frame_rect: NsRect, macos_version: MacOsVersion) -> Self {
        let mut view = Self {
            frame: frame_rect,
            blending_mode: NsVisualEffectBlendingMode::BehindWindow,
            material: NsVisualEffectMaterial::WindowBackground,
            indicator: NsProgressIndicator::default(),
            subviews: Vec::new(),
            constraints: Vec::new(),
            macos_version,
        };
        view.setup();
        view
    }

    /// Read-only accessor matching `@property (readonly) NSProgressIndicator *indicator;`.
    pub fn indicator(&self) -> &NsProgressIndicator {
        &self.indicator
    }

    /// Equivalent to `-[VLCLoadingOverlayView setup]`.
    pub fn setup(&mut self) {
        self.blending_mode = NsVisualEffectBlendingMode::WithinWindow;
        self.material = NsVisualEffectMaterial::Popover;

        let mut indicator = NsProgressIndicator::init_with_frame(NsRect::new(
            0.0,
            0.0,
            DEFAULT_INDICATOR_WIDTH,
            DEFAULT_INDICATOR_HEIGHT,
        ));
        indicator.translates_autoresizing_mask_into_constraints = false;
        indicator.indeterminate = true;
        indicator.style = NsProgressIndicatorStyle::Spinning;
        self.indicator = indicator;

        self.subviews.clear();
        self.subviews.push(OverlaySubview::Indicator);

        let center_x_target = if self.macos_version.is_at_least(
            SAFE_AREA_CENTER_X_MIN_MACOS_MAJOR,
            SAFE_AREA_CENTER_X_MIN_MACOS_MINOR,
        ) {
            LayoutAnchorTarget::SafeAreaLayoutGuide
        } else {
            LayoutAnchorTarget::OverlayView
        };

        self.constraints.clear();
        self.constraints.push(LayoutConstraint::equal_to(
            LayoutAnchorRef::new(LayoutAnchorTarget::Indicator, LayoutCenterAnchor::CenterX),
            LayoutAnchorRef::new(center_x_target, LayoutCenterAnchor::CenterX),
        ));
        self.constraints.push(LayoutConstraint::equal_to(
            LayoutAnchorRef::new(LayoutAnchorTarget::Indicator, LayoutCenterAnchor::CenterY),
            LayoutAnchorRef::new(LayoutAnchorTarget::OverlayView, LayoutCenterAnchor::CenterY),
        ));
    }
}

impl Default for VlcLoadingOverlayView {
    fn default() -> Self {
        Self::init()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_configures_visual_effect_and_spinning_indicator() {
        let view = VlcLoadingOverlayView::init();
        assert_eq!(view.blending_mode, NsVisualEffectBlendingMode::WithinWindow);
        assert_eq!(view.material, NsVisualEffectMaterial::Popover);
        assert_eq!(view.subviews, vec![OverlaySubview::Indicator]);

        let indicator = view.indicator();
        assert_eq!(indicator.frame, NsRect::new(0.0, 0.0, 48.0, 48.0));
        assert!(!indicator.translates_autoresizing_mask_into_constraints);
        assert!(indicator.indeterminate);
        assert_eq!(indicator.style, NsProgressIndicatorStyle::Spinning);
    }

    #[test]
    fn init_with_coder_and_frame_both_run_setup() {
        let coder = NsCoder::new(true);
        let coded = VlcLoadingOverlayView::init_with_coder(&coder);
        assert_eq!(coded.frame, NsRect::zero());
        assert_eq!(coded.material, NsVisualEffectMaterial::Popover);
        assert_eq!(coded.constraints.len(), 2);

        let frame = NsRect::new(10.0, 20.0, 640.0, 360.0);
        let framed = VlcLoadingOverlayView::init_with_frame(frame);
        assert_eq!(framed.frame, frame);
        assert_eq!(framed.blending_mode, NsVisualEffectBlendingMode::WithinWindow);
        assert_eq!(framed.indicator().style, NsProgressIndicatorStyle::Spinning);
    }

    #[test]
    fn center_x_constraint_uses_safe_area_on_macos_26_and_view_center_earlier() {
        let legacy = VlcLoadingOverlayView::init_with_frame_for_macos(
            NsRect::zero(),
            MacOsVersion::new(15, 4, 0),
        );
        assert_eq!(
            legacy.constraints,
            vec![
                LayoutConstraint::equal_to(
                    LayoutAnchorRef::new(LayoutAnchorTarget::Indicator, LayoutCenterAnchor::CenterX),
                    LayoutAnchorRef::new(LayoutAnchorTarget::OverlayView, LayoutCenterAnchor::CenterX),
                ),
                LayoutConstraint::equal_to(
                    LayoutAnchorRef::new(LayoutAnchorTarget::Indicator, LayoutCenterAnchor::CenterY),
                    LayoutAnchorRef::new(LayoutAnchorTarget::OverlayView, LayoutCenterAnchor::CenterY),
                ),
            ]
        );

        let modern = VlcLoadingOverlayView::init_with_frame_for_macos(
            NsRect::zero(),
            MacOsVersion::new(26, 0, 0),
        );
        assert_eq!(
            modern.constraints[0],
            LayoutConstraint::equal_to(
                LayoutAnchorRef::new(LayoutAnchorTarget::Indicator, LayoutCenterAnchor::CenterX),
                LayoutAnchorRef::new(
                    LayoutAnchorTarget::SafeAreaLayoutGuide,
                    LayoutCenterAnchor::CenterX,
                ),
            )
        );
        assert_eq!(
            modern.constraints[1],
            LayoutConstraint::equal_to(
                LayoutAnchorRef::new(LayoutAnchorTarget::Indicator, LayoutCenterAnchor::CenterY),
                LayoutAnchorRef::new(LayoutAnchorTarget::OverlayView, LayoutCenterAnchor::CenterY),
            )
        );
    }

    #[test]
    fn setup_is_idempotent_without_duplicating_subviews_or_constraints() {
        let mut view = VlcLoadingOverlayView::new();
        view.setup();
        view.setup();
        assert_eq!(view.subviews.len(), 1);
        assert_eq!(view.constraints.len(), 2);
    }
}
