//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCVisualEffectViewTest.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/tests/VLCVisualEffectViewTest.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! This module models and verifies the AppKit/macOS visual-effect view test
//! contracts from `VLCVisualEffectViewTest.m` in 100% safe, self-contained Rust:
//! - Platform effect selection (`NSGlassEffectView` on macOS 26+ when compiled
//!   with SDK >= 260000 vs `NSVisualEffectView` fallback on earlier versions).
//! - Content view hosting, Auto Layout constraint propagation, and zero-frame
//!   window resizing without layout ambiguity.
//! - Intrinsic fitting-size tracking from hosted label content.
//! - Configuration propagation (`material`, `blendingMode`, `cornerRadius`) to
//!   the active backing effect view/layer.

use crate::prelude::*;

/// Compile-time SDK threshold matching `__MAC_OS_X_VERSION_MAX_ALLOWED >= 260000`.
pub const MAC_OS_X_VERSION_26_0_SDK: u32 = 260_000;

/// Default accuracy tolerance used by `XCTAssertEqualWithAccuracy` in `VLCVisualEffectViewTest.m`.
pub const FITTING_SIZE_ACCURACY: f64 = 0.5;

/// Semantic macOS version tuple used to evaluate `@available(macOS ...)` branches.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct MacOsVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl MacOsVersion {
    pub const V10_13: Self = Self::new(10, 13, 0);
    pub const V10_14: Self = Self::new(10, 14, 0);
    pub const V14_0: Self = Self::new(14, 0, 0);
    pub const V26_0: Self = Self::new(26, 0, 0);

    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self { major, minor, patch }
    }

    pub const fn is_at_least(self, required: Self) -> bool {
        if self.major != required.major {
            return self.major > required.major;
        }
        if self.minor != required.minor {
            return self.minor > required.minor;
        }
        self.patch >= required.patch
    }
}

/// 2D point mirroring `NSPoint` / `CGPoint`.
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

/// 2D size mirroring `NSSize` / `CGSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const ZERO: Self = Self { width: 0.0, height: 0.0 };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Mirrors `NSEqualSizes`.
    pub fn approx_eq(self, other: Self, eps: f64) -> bool {
        (self.width - other.width).abs() <= eps && (self.height - other.height).abs() <= eps
    }
}

/// 2D rectangle mirroring `NSRect` / `CGRect`.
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

    /// Mirrors `NSEqualRects`.
    pub fn approx_eq(self, other: Self, eps: f64) -> bool {
        (self.origin.x - other.origin.x).abs() <= eps
            && (self.origin.y - other.origin.y).abs() <= eps
            && self.size.approx_eq(other.size, eps)
    }
}

/// Mirrors `NSVisualEffectMaterial` values exercised by `VLCVisualEffectViewTest.m`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VisualEffectMaterial {
    Sidebar,
    Popover,
    Menu,
    WindowBackground,
}

/// Mirrors `NSVisualEffectBlendingMode` values exercised by `VLCVisualEffectViewTest.m`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VisualEffectBlendingMode {
    BehindWindow,
    WithinWindow,
}

/// Mirrors AppKit `NSWindowStyleMask` flags used in the tests.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowStyleMask {
    Borderless,
    Titled,
}

/// Mirrors `NSBackingStoreType` used by `NSWindow`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BackingStoreType {
    Buffered,
}

/// Core Animation layer properties mirrored from `CALayer`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LayerState {
    pub corner_radius: f64,
    pub masks_to_bounds: bool,
}

/// Concrete backing view created by `VLCVisualEffectView`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum BackingEffect {
    Glass {
        corner_radius: f64,
        hosts_content_directly: bool,
    },
    VisualEffect {
        material: VisualEffectMaterial,
        blending_mode: VisualEffectBlendingMode,
        layer: LayerState,
        hosts_content_as_subview: bool,
    },
}

/// Simplified intrinsic sizing model for an `NSTextField` label filling `contentView`.
#[derive(Debug, Clone, PartialEq)]
pub struct TextFieldModel {
    pub text: String,
    pub font_size: f64,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub constrained_to_fill_superview: bool,
}

impl TextFieldModel {
    pub fn label_with_string(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            font_size: 13.0,
            translates_autoresizing_mask_into_constraints: true,
            constrained_to_fill_superview: false,
        }
    }

    /// Deterministic intrinsic content size proportional to font size and character count.
    pub fn intrinsic_content_size(&self) -> Size {
        let char_count = self.text.chars().count().max(1) as f64;
        let width = (char_count * self.font_size * 0.55).ceil();
        let height = (self.font_size * 1.25).ceil();
        Size::new(width, height)
    }
}

/// Hosted `contentView` state inside `VLCVisualEffectView`.
#[derive(Debug, Clone, PartialEq)]
pub struct ContentViewModel {
    pub bounds: Rect,
    pub frame_in_parent: Rect,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub has_ambiguous_layout: bool,
    pub attached_label: Option<TextFieldModel>,
}

/// Deterministic Rust model of `VLCVisualEffectView` (`modules/gui/macosx/views/VLCVisualEffectView.m`)
/// sufficient to execute every contract tested by `VLCVisualEffectViewTest.m`.
#[derive(Debug, Clone, PartialEq)]
pub struct VisualEffectViewModel {
    pub bounds: Rect,
    pub clips_to_bounds: bool,
    pub layer: LayerState,
    pub material: VisualEffectMaterial,
    pub blending_mode: VisualEffectBlendingMode,
    pub corner_radius: f64,
    pub uses_glass_effect: bool,
    pub background_frame: Rect,
    pub background_translates_autoresizing_mask: bool,
    pub backing_effect: BackingEffect,
    pub content_view: ContentViewModel,
}

impl VisualEffectViewModel {
    /// Mirrors `-[VLCVisualEffectView initWithFrame:]` and `setupView`.
    pub fn init_with_frame(
        frame: Rect,
        os_version: MacOsVersion,
        sdk_max_allowed: u32,
    ) -> Self {
        let bounds = Rect::new(0.0, 0.0, frame.size.width, frame.size.height);
        let default_material = if os_version.is_at_least(MacOsVersion::V10_14) {
            VisualEffectMaterial::Popover
        } else {
            VisualEffectMaterial::Sidebar
        };
        let default_blending = VisualEffectBlendingMode::WithinWindow;
        let clips_to_bounds = !os_version.is_at_least(MacOsVersion::V14_0);

        let use_glass = sdk_max_allowed >= MAC_OS_X_VERSION_26_0_SDK
            && os_version.is_at_least(MacOsVersion::V26_0);

        let (corner_radius, backing_effect) = if use_glass {
            let glass_default_radius = 10.0;
            (
                glass_default_radius,
                BackingEffect::Glass {
                    corner_radius: glass_default_radius,
                    hosts_content_directly: true,
                },
            )
        } else {
            (
                0.0,
                BackingEffect::VisualEffect {
                    material: default_material,
                    blending_mode: default_blending,
                    layer: LayerState {
                        corner_radius: 0.0,
                        masks_to_bounds: false,
                    },
                    hosts_content_as_subview: true,
                },
            )
        };

        Self {
            bounds,
            clips_to_bounds,
            layer: LayerState {
                corner_radius: 0.0,
                masks_to_bounds: false,
            },
            material: default_material,
            blending_mode: default_blending,
            corner_radius,
            uses_glass_effect: use_glass,
            background_frame: bounds,
            background_translates_autoresizing_mask: false,
            backing_effect,
            content_view: ContentViewModel {
                bounds,
                frame_in_parent: bounds,
                translates_autoresizing_mask_into_constraints: false,
                has_ambiguous_layout: false,
                attached_label: None,
            },
        }
    }

    /// Mirrors `-[VLCVisualEffectView setMaterial:]`.
    pub fn set_material(&mut self, material: VisualEffectMaterial) {
        self.material = material;
        if let BackingEffect::VisualEffect { material: m, .. } = &mut self.backing_effect {
            *m = material;
        }
    }

    /// Mirrors `-[VLCVisualEffectView setBlendingMode:]`.
    pub fn set_blending_mode(&mut self, blending_mode: VisualEffectBlendingMode) {
        self.blending_mode = blending_mode;
        if let BackingEffect::VisualEffect {
            blending_mode: b, ..
        } = &mut self.backing_effect
        {
            *b = blending_mode;
        }
    }

    /// Mirrors `-[VLCVisualEffectView setCornerRadius:]`.
    pub fn set_corner_radius(&mut self, corner_radius: f64) {
        self.corner_radius = corner_radius;
        match &mut self.backing_effect {
            BackingEffect::Glass {
                corner_radius: r, ..
            } => {
                *r = corner_radius;
            }
            BackingEffect::VisualEffect { layer, .. } => {
                layer.corner_radius = corner_radius;
                layer.masks_to_bounds = true;
                self.layer.corner_radius = corner_radius;
            }
        }
    }

    /// Simulates `[window setContentSize:]` followed by `[view layoutSubtreeIfNeeded]`.
    pub fn resize_and_layout(&mut self, new_size: Size) {
        let new_bounds = Rect::new(0.0, 0.0, new_size.width, new_size.height);
        self.bounds = new_bounds;
        self.background_frame = new_bounds;
        self.content_view.bounds = new_bounds;
        self.content_view.frame_in_parent = new_bounds;
        self.content_view.has_ambiguous_layout = false;
    }

    /// Attaches a label to `contentView` with fill-superview constraints.
    pub fn add_constrained_label(&mut self, mut label: TextFieldModel) {
        label.translates_autoresizing_mask_into_constraints = false;
        label.constrained_to_fill_superview = true;
        self.content_view.attached_label = Some(label);
    }

    /// Updates the attached label's font size if present.
    pub fn set_label_font_size(&mut self, font_size: f64) -> VlcResult<()> {
        let label = self
            .content_view
            .attached_label
            .as_mut()
            .ok_or_else(|| VlcError::NoObj)?;
        label.font_size = font_size;
        Ok(())
    }

    /// Mirrors `NSView.fittingSize` driven by constrained `contentView` children.
    pub fn fitting_size(&self) -> Size {
        match &self.content_view.attached_label {
            Some(label) if label.constrained_to_fill_superview => label.intrinsic_content_size(),
            _ => self.bounds.size,
        }
    }

    /// Mirrors `[view.contentView convertRect:view.contentView.bounds toView:view]`.
    pub fn content_bounds_in_view(&self) -> Rect {
        self.content_view.frame_in_parent
    }
}

/// Minimal `NSWindow` test fixture mirroring `VLCVisualEffectViewTest.window`.
#[derive(Debug, Clone, PartialEq)]
pub struct TestWindow {
    pub content_rect: Rect,
    pub style_mask: WindowStyleMask,
    pub backing: BackingStoreType,
    pub released_when_closed: bool,
    pub is_open: bool,
    pub content_view: Option<VisualEffectViewModel>,
}

impl TestWindow {
    pub fn new(
        content_rect: Rect,
        style_mask: WindowStyleMask,
        backing: BackingStoreType,
    ) -> Self {
        Self {
            content_rect,
            style_mask,
            backing,
            released_when_closed: true,
            is_open: true,
            content_view: None,
        }
    }

    pub fn set_content_view(&mut self, mut view: VisualEffectViewModel) {
        view.resize_and_layout(self.content_rect.size);
        self.content_view = Some(view);
    }

    pub fn set_content_size(&mut self, size: Size) {
        self.content_rect.size = size;
        if let Some(view) = self.content_view.as_mut() {
            view.resize_and_layout(size);
        }
    }

    pub fn close(&mut self) {
        self.is_open = false;
    }
}

/// Direct Rust port of the `VLCVisualEffectViewTest` XCTestCase class.
#[derive(Debug, Clone, Default)]
pub struct VlcVisualEffectViewTestCase {
    pub window: Option<TestWindow>,
    pub shared_application_initialized: bool,
    pub is_main_thread: bool,
}

impl VlcVisualEffectViewTestCase {
    pub fn new(is_main_thread: bool) -> Self {
        Self {
            window: None,
            shared_application_initialized: false,
            is_main_thread,
        }
    }

    /// Mirrors `-[VLCVisualEffectViewTest setUp]`.
    pub fn set_up(&mut self) -> VlcResult<()> {
        if !self.is_main_thread {
            return Err(VlcError::Generic(
                "VLCVisualEffectViewTest must run on the main thread".to_owned(),
            ));
        }
        self.shared_application_initialized = true;
        Ok(())
    }

    /// Mirrors `-[VLCVisualEffectViewTest tearDown]`.
    pub fn tear_down(&mut self) {
        if let Some(mut win) = self.window.take() {
            win.close();
        }
    }

    /// Mirrors `-[VLCVisualEffectViewTest testSelectsPlatformEffectAndHostsContent]`.
    pub fn test_selects_platform_effect_and_hosts_content(
        &self,
        os_version: MacOsVersion,
        sdk_max_allowed: u32,
    ) -> VlcResult<()> {
        let view = VisualEffectViewModel::init_with_frame(Rect::ZERO, os_version, sdk_max_allowed);

        if view.content_view.translates_autoresizing_mask_into_constraints {
            return Err(VlcError::Generic(
                "contentView must disable translatesAutoresizingMaskIntoConstraints".to_owned(),
            ));
        }
        if view.blending_mode != VisualEffectBlendingMode::WithinWindow {
            return Err(VlcError::Generic(
                "default blendingMode must be WithinWindow".to_owned(),
            ));
        }

        let expected_material = if os_version.is_at_least(MacOsVersion::V10_14) {
            VisualEffectMaterial::Popover
        } else {
            VisualEffectMaterial::Sidebar
        };
        if view.material != expected_material {
            return Err(VlcError::Generic(format!(
                "expected default material {:?}, got {:?}",
                expected_material, view.material
            )));
        }

        let expect_glass = sdk_max_allowed >= MAC_OS_X_VERSION_26_0_SDK
            && os_version.is_at_least(MacOsVersion::V26_0);

        if expect_glass {
            if !view.uses_glass_effect {
                return Err(VlcError::Generic(
                    "expected usesGlassEffect == true on macOS 26+".to_owned(),
                ));
            }
            match view.backing_effect {
                BackingEffect::Glass {
                    corner_radius,
                    hosts_content_directly: true,
                } if (corner_radius - view.corner_radius).abs() <= 1e-9 => {}
                other => {
                    return Err(VlcError::Generic(format!(
                        "unexpected glass backing effect: {:?}",
                        other
                    )));
                }
            }
        } else {
            if view.uses_glass_effect {
                return Err(VlcError::Generic(
                    "expected usesGlassEffect == false prior to macOS 26".to_owned(),
                ));
            }
            match view.backing_effect {
                BackingEffect::VisualEffect {
                    material,
                    blending_mode,
                    hosts_content_as_subview: true,
                    ..
                } if material == view.material && blending_mode == view.blending_mode => {}
                other => {
                    return Err(VlcError::Generic(format!(
                        "unexpected visual-effect backing: {:?}",
                        other
                    )));
                }
            }
        }

        Ok(())
    }

    /// Mirrors `-[VLCVisualEffectViewTest testContentFillsViewAfterResizingFromZeroFrame]`.
    pub fn test_content_fills_view_after_resizing_from_zero_frame(
        &mut self,
        os_version: MacOsVersion,
        sdk_max_allowed: u32,
    ) -> VlcResult<()> {
        let view = VisualEffectViewModel::init_with_frame(Rect::ZERO, os_version, sdk_max_allowed);
        let mut window = TestWindow::new(
            Rect::new(0.0, 0.0, 640.0, 240.0),
            WindowStyleMask::Borderless,
            BackingStoreType::Buffered,
        );
        window.released_when_closed = false;
        window.set_content_view(view);
        self.window = Some(window);

        for size in [Size::new(640.0, 240.0), Size::new(320.0, 80.0)] {
            let win = self
                .window
                .as_mut()
                .ok_or(VlcError::NoObj)?;
            win.set_content_size(size);

            let hosted = win
                .content_view
                .as_ref()
                .ok_or(VlcError::NoObj)?;

            if !hosted.bounds.size.approx_eq(size, 1e-9) {
                return Err(VlcError::Generic(format!(
                    "expected view bounds {:?}, got {:?}",
                    size, hosted.bounds.size
                )));
            }
            if !hosted.background_frame.approx_eq(hosted.bounds, 1e-9) {
                return Err(VlcError::Generic(
                    "background view frame does not match view bounds".to_owned(),
                ));
            }
            if !hosted.content_bounds_in_view().approx_eq(hosted.bounds, 1e-9) {
                return Err(VlcError::Generic(
                    "contentView converted rect does not match view bounds".to_owned(),
                ));
            }
            if hosted.content_view.has_ambiguous_layout {
                return Err(VlcError::Generic(
                    "contentView must not have ambiguous layout".to_owned(),
                ));
            }
        }

        Ok(())
    }

    /// Mirrors `-[VLCVisualEffectViewTest testFittingSizeFollowsContent]`.
    pub fn test_fitting_size_follows_content(
        &self,
        os_version: MacOsVersion,
        sdk_max_allowed: u32,
    ) -> VlcResult<()> {
        let mut view =
            VisualEffectViewModel::init_with_frame(Rect::ZERO, os_version, sdk_max_allowed);
        let mut label = TextFieldModel::label_with_string("A content-sized effect view");
        label.font_size = 18.0;
        view.add_constrained_label(label);

        let intrinsic_18 = view
            .content_view
            .attached_label
            .as_ref()
            .ok_or(VlcError::NoObj)?
            .intrinsic_content_size();
        let original_size = view.fitting_size();
        if !original_size.approx_eq(intrinsic_18, FITTING_SIZE_ACCURACY) {
            return Err(VlcError::Generic(
                "fittingSize does not match label intrinsicContentSize at 18pt".to_owned(),
            ));
        }

        view.set_label_font_size(36.0)?;
        let intrinsic_36 = view
            .content_view
            .attached_label
            .as_ref()
            .ok_or(VlcError::NoObj)?
            .intrinsic_content_size();
        let enlarged_size = view.fitting_size();

        if enlarged_size.height <= original_size.height || enlarged_size.width <= original_size.width
        {
            return Err(VlcError::Generic(
                "fittingSize did not grow when label font size increased".to_owned(),
            ));
        }
        if (enlarged_size.height - intrinsic_36.height).abs() > FITTING_SIZE_ACCURACY {
            return Err(VlcError::Generic(
                "fittingSize height does not match label intrinsicContentSize at 36pt".to_owned(),
            ));
        }

        Ok(())
    }

    /// Mirrors `-[VLCVisualEffectViewTest testConfigurationReachesBackingEffect]`.
    pub fn test_configuration_reaches_backing_effect(
        &self,
        os_version: MacOsVersion,
        sdk_max_allowed: u32,
    ) -> VlcResult<()> {
        let mut view =
            VisualEffectViewModel::init_with_frame(Rect::ZERO, os_version, sdk_max_allowed);
        let material = VisualEffectMaterial::Sidebar;
        view.set_material(material);
        view.set_blending_mode(VisualEffectBlendingMode::BehindWindow);
        view.set_corner_radius(12.0);

        if view.material != material {
            return Err(VlcError::Generic("material setter did not persist".to_owned()));
        }
        if view.blending_mode != VisualEffectBlendingMode::BehindWindow {
            return Err(VlcError::Generic(
                "blendingMode setter did not persist".to_owned(),
            ));
        }
        if (view.corner_radius - 12.0).abs() > 1e-9 {
            return Err(VlcError::Generic(
                "cornerRadius setter did not persist".to_owned(),
            ));
        }

        let expect_glass = sdk_max_allowed >= MAC_OS_X_VERSION_26_0_SDK
            && os_version.is_at_least(MacOsVersion::V26_0);

        if expect_glass {
            match view.backing_effect {
                BackingEffect::Glass { corner_radius, .. }
                    if (corner_radius - 12.0).abs() <= 1e-9 => {}
                other => {
                    return Err(VlcError::Generic(format!(
                        "expected glass cornerRadius 12, got {:?}",
                        other
                    )));
                }
            }
            view.set_corner_radius(0.0);
            match view.backing_effect {
                BackingEffect::Glass { corner_radius, .. } if corner_radius.abs() <= 1e-9 => {}
                other => {
                    return Err(VlcError::Generic(format!(
                        "expected glass cornerRadius 0, got {:?}",
                        other
                    )));
                }
            }
        } else {
            match view.backing_effect {
                BackingEffect::VisualEffect {
                    material: m,
                    blending_mode: b,
                    layer,
                    ..
                } if m == material
                    && b == VisualEffectBlendingMode::BehindWindow
                    && (layer.corner_radius - 12.0).abs() <= 1e-9
                    && layer.masks_to_bounds => {}
                other => {
                    return Err(VlcError::Generic(format!(
                        "expected visual-effect backing config to match, got {:?}",
                        other
                    )));
                }
            }
            view.set_corner_radius(0.0);
            match view.backing_effect {
                BackingEffect::VisualEffect { layer, .. } if layer.corner_radius.abs() <= 1e-9 => {}
                other => {
                    return Err(VlcError::Generic(format!(
                        "expected visual-effect layer cornerRadius 0, got {:?}",
                        other
                    )));
                }
            }
        }

        Ok(())
    }

    /// Runs the full `VLCVisualEffectViewTest` suite with `setUp` / `tearDown` wrapping.
    pub fn run_all(
        &mut self,
        os_version: MacOsVersion,
        sdk_max_allowed: u32,
    ) -> VlcResult<()> {
        self.set_up()?;
        let res = (|| {
            self.test_selects_platform_effect_and_hosts_content(os_version, sdk_max_allowed)?;
            self.test_content_fills_view_after_resizing_from_zero_frame(
                os_version,
                sdk_max_allowed,
            )?;
            self.test_fitting_size_follows_content(os_version, sdk_max_allowed)?;
            self.test_configuration_reaches_backing_effect(os_version, sdk_max_allowed)?;
            Ok(())
        })();
        self.tear_down();
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_effect_selection_across_macos_tiers() {
        let suite = VlcVisualEffectViewTestCase::new(true);

        // macOS 10.13 pre-10.14 fallback uses Sidebar material & NSVisualEffectView.
        assert!(suite
            .test_selects_platform_effect_and_hosts_content(MacOsVersion::V10_13, 150_000)
            .is_ok());
        // macOS 14.0 uses Popover material & NSVisualEffectView.
        assert!(suite
            .test_selects_platform_effect_and_hosts_content(MacOsVersion::V14_0, 150_000)
            .is_ok());
        // macOS 26.0 with SDK >= 260000 selects NSGlassEffectView.
        assert!(suite
            .test_selects_platform_effect_and_hosts_content(
                MacOsVersion::V26_0,
                MAC_OS_X_VERSION_26_0_SDK
            )
            .is_ok());
        // macOS 26.0 built with older SDK (< 260000) falls back to NSVisualEffectView.
        assert!(suite
            .test_selects_platform_effect_and_hosts_content(MacOsVersion::V26_0, 150_000)
            .is_ok());
    }

    #[test]
    fn full_suite_passes_for_fallback_and_glass_backends() {
        let mut fallback_suite = VlcVisualEffectViewTestCase::new(true);
        assert!(fallback_suite
            .run_all(MacOsVersion::V14_0, 150_000)
            .is_ok());
        assert!(fallback_suite.window.is_none());

        let mut glass_suite = VlcVisualEffectViewTestCase::new(true);
        assert!(glass_suite
            .run_all(MacOsVersion::V26_0, MAC_OS_X_VERSION_26_0_SDK)
            .is_ok());
        assert!(glass_suite.window.is_none());
    }

    #[test]
    fn configuration_updates_reach_both_backing_types() {
        let suite = VlcVisualEffectViewTestCase::new(true);
        assert!(suite
            .test_configuration_reaches_backing_effect(MacOsVersion::V14_0, 150_000)
            .is_ok());
        assert!(suite
            .test_configuration_reaches_backing_effect(
                MacOsVersion::V26_0,
                MAC_OS_X_VERSION_26_0_SDK
            )
            .is_ok());
    }

    #[test]
    fn setup_requires_main_thread_and_fitting_size_tracks_font() {
        let mut off_main = VlcVisualEffectViewTestCase::new(false);
        assert!(off_main.set_up().is_err());

        let mut on_main = VlcVisualEffectViewTestCase::new(true);
        assert!(on_main.set_up().is_ok());
        assert!(on_main
            .test_fitting_size_follows_content(MacOsVersion::V14_0, 150_000)
            .is_ok());
    }
}
