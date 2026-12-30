//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCRoundedCornerTextField.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCRoundedCornerTextField.m` (and `VLCRoundedCornerTextField.h`)
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GPL-2.0-or-later

#[allow(unused_imports)]
use crate::prelude::*;

/// Light corner radius (`VLCRoundedCornerTextFieldLightCornerRadius = 3.`).
pub const VLC_ROUNDED_CORNER_TEXT_FIELD_LIGHT_CORNER_RADIUS: f64 = 3.0;

/// Strong corner radius (`VLCRoundedCornerTextFieldStrongCornerRadius = 10.`).
pub const VLC_ROUNDED_CORNER_TEXT_FIELD_STRONG_CORNER_RADIUS: f64 = 10.0;

/// 2D point in AppKit coordinates (`NSPoint` / `CGPoint`).
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

/// 2D size in AppKit coordinates (`NSSize` / `CGSize`).
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

/// Rectangle in AppKit coordinates (`NSRect` / `CGRect`).
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    /// Creates an `NsRect` from origin coordinates and dimensions (`NSMakeRect`).
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint { x, y },
            size: NsSize { width, height },
        }
    }
}

/// Text alignment modes mirroring AppKit `NSTextAlignment`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsTextAlignment {
    #[default]
    Natural,
    Left,
    Right,
    Center,
    Justified,
}

/// Core Graphics RGBA color representation (`CGColor` / `CGColorRef`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CgColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl CgColor {
    /// Creates an RGBA `CGColor`.
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }
}

/// AppKit color value (`NSColor`), including VLC additions used by `VLCRoundedCornerTextField`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct NsColor {
    pub cg_color: CgColor,
}

impl NsColor {
    /// Creates an `NsColor` with calibrated/device RGBA components.
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self {
            cg_color: CgColor::rgba(r, g, b, a),
        }
    }

    /// Returns `[NSColor whiteColor]`.
    pub const fn white_color() -> Self {
        Self::rgba(1.0, 1.0, 1.0, 1.0)
    }

    /// Returns `[NSColor VLClibraryAnnotationColor]` (`[NSColor whiteColor]`).
    pub const fn vlc_library_annotation_color() -> Self {
        Self::white_color()
    }

    /// Returns `[NSColor VLClibraryAnnotationBackgroundColor]`
    /// (`[NSColor colorWithRed:0. green:0. blue:0. alpha:.2]`).
    pub const fn vlc_library_annotation_background_color() -> Self {
        Self::rgba(0.0, 0.0, 0.0, 0.2)
    }

    /// Converts this `NSColor` to its underlying `CGColor` (`self.CGColor`).
    pub const fn cg_color(self) -> CgColor {
        self.cg_color
    }
}

/// Font weight mirroring AppKit `NSFontWeight`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsFontWeight {
    #[default]
    Regular,
    Medium,
    Semibold,
    Bold,
}

/// AppKit font descriptor (`NSFont`), including `NSFont+VLCAdditions` annotation font.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct NsFont {
    pub size: f64,
    pub weight: NsFontWeight,
    pub text_style: Option<&'static str>,
}

impl NsFont {
    /// Returns `[NSFont VLCLibraryItemAnnotationFont]`
    /// (`NSFontTextStyleCaption1` on macOS 11+, falling back to 10 pt regular system font).
    pub const fn vlc_library_item_annotation_font() -> Self {
        Self {
            size: 10.0,
            weight: NsFontWeight::Regular,
            text_style: Some("NSFontTextStyleCaption1"),
        }
    }
}

/// Core Animation layer backing an `NSTextField` (`CALayer`).
#[derive(Debug, Clone, PartialEq)]
pub struct CaLayer {
    pub corner_radius: f64,
    pub masks_to_bounds: bool,
    pub background_color: Option<CgColor>,
}

impl Default for CaLayer {
    fn default() -> Self {
        Self::new()
    }
}

impl CaLayer {
    /// Creates an empty backing `CALayer` with default zero corner radius.
    pub const fn new() -> Self {
        Self {
            corner_radius: 0.0,
            masks_to_bounds: false,
            background_color: None,
        }
    }
}

/// Pure-Rust state model of macOS `VLCRoundedCornerTextField : NSTextField`.
///
/// Mirrors the initialization, appearance setup, background color update, and
/// `useStrongRounding` corner-radius switching in `VLCRoundedCornerTextField.m`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcRoundedCornerTextField {
    frame: NsRect,
    draws_background: bool,
    wants_layer: bool,
    layer: Option<CaLayer>,
    font: Option<NsFont>,
    text_color: Option<NsColor>,
    alignment: NsTextAlignment,
    bezeled: bool,
    editable: bool,
    use_strong_rounding: bool,
}

impl Default for VlcRoundedCornerTextField {
    fn default() -> Self {
        Self::init()
    }
}

impl VlcRoundedCornerTextField {
    /// Ports `- (instancetype)init`.
    pub fn init() -> Self {
        Self::init_with_frame(NsRect::default())
    }

    /// Ports `- (instancetype)initWithCoder:(NSCoder *)coder`.
    pub fn init_with_coder() -> Self {
        Self::init_with_frame(NsRect::default())
    }

    /// Ports `- (instancetype)initWithFrame:(NSRect)frameRect`.
    pub fn init_with_frame(frame_rect: NsRect) -> Self {
        let mut field = Self {
            frame: frame_rect,
            draws_background: true,
            wants_layer: false,
            layer: None,
            font: None,
            text_color: None,
            alignment: NsTextAlignment::Natural,
            bezeled: true,
            editable: true,
            use_strong_rounding: false,
        };
        field.setup_custom_appearance();
        field
    }

    /// Ports `- (void)setupCustomAppearance`.
    ///
    /// Configures the non-editable, non-bezeled layer-backed badge appearance with
    /// `VLCRoundedCornerTextFieldLightCornerRadius`, `masksToBounds = YES`,
    /// `VLClibraryAnnotationBackgroundColor`, `VLCLibraryItemAnnotationFont`,
    /// `VLClibraryAnnotationColor`, and centered text alignment.
    pub fn setup_custom_appearance(&mut self) {
        self.draws_background = false;
        self.set_wants_layer(true);
        if let Some(layer) = self.layer.as_mut() {
            layer.corner_radius = VLC_ROUNDED_CORNER_TEXT_FIELD_LIGHT_CORNER_RADIUS;
            layer.masks_to_bounds = true;
            layer.background_color =
                Some(NsColor::vlc_library_annotation_background_color().cg_color());
        }
        self.font = Some(NsFont::vlc_library_item_annotation_font());
        self.text_color = Some(NsColor::vlc_library_annotation_color());
        self.alignment = NsTextAlignment::Center;
        self.bezeled = false;
        self.editable = false;
    }

    /// Ports `- (void)setBackgroundColor:(NSColor *)backgroundColor`.
    ///
    /// Updates `self.layer.backgroundColor` to `backgroundColor.CGColor` when
    /// a backing layer exists.
    pub fn set_background_color(&mut self, background_color: NsColor) {
        if let Some(layer) = self.layer.as_mut() {
            layer.background_color = Some(background_color.cg_color());
        }
    }

    /// Ports `- (void)setUseStrongRounding:(BOOL)useStrongRounding`.
    ///
    /// Switches `self.layer.cornerRadius` between
    /// `VLCRoundedCornerTextFieldStrongCornerRadius` (`10.0`) and
    /// `VLCRoundedCornerTextFieldLightCornerRadius` (`3.0`).
    pub fn set_use_strong_rounding(&mut self, use_strong_rounding: bool) {
        self.use_strong_rounding = use_strong_rounding;
        if let Some(layer) = self.layer.as_mut() {
            layer.corner_radius = if self.use_strong_rounding {
                VLC_ROUNDED_CORNER_TEXT_FIELD_STRONG_CORNER_RADIUS
            } else {
                VLC_ROUNDED_CORNER_TEXT_FIELD_LIGHT_CORNER_RADIUS
            };
        }
    }

    /// Sets `self.wantsLayer`, allocating or clearing the backing `CaLayer`.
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

    /// Returns the view frame (`self.frame`).
    pub const fn frame(&self) -> NsRect {
        self.frame
    }

    /// Returns whether `NSTextField` draws its own background (`self.drawsBackground`).
    pub const fn draws_background(&self) -> bool {
        self.draws_background
    }

    /// Returns whether the view is layer-backed (`self.wantsLayer`).
    pub const fn wants_layer(&self) -> bool {
        self.wants_layer
    }

    /// Returns an immutable reference to `self.layer`.
    pub fn layer(&self) -> Option<&CaLayer> {
        self.layer.as_ref()
    }

    /// Returns a mutable reference to `self.layer`.
    pub fn layer_mut(&mut self) -> Option<&mut CaLayer> {
        self.layer.as_mut()
    }

    /// Returns the configured `NSFont` (`self.font`).
    pub const fn font(&self) -> Option<NsFont> {
        self.font
    }

    /// Returns the configured text color (`self.textColor`).
    pub const fn text_color(&self) -> Option<NsColor> {
        self.text_color
    }

    /// Returns the configured text alignment (`self.alignment`).
    pub const fn alignment(&self) -> NsTextAlignment {
        self.alignment
    }

    /// Returns whether the text field draws a bezel (`self.bezeled`).
    pub const fn is_bezeled(&self) -> bool {
        self.bezeled
    }

    /// Returns whether the text field is editable (`self.editable`).
    pub const fn is_editable(&self) -> bool {
        self.editable
    }

    /// Returns `self.useStrongRounding`.
    pub const fn use_strong_rounding(&self) -> bool {
        self.use_strong_rounding
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initializers_configure_custom_appearance_and_constants() {
        assert_eq!(VLC_ROUNDED_CORNER_TEXT_FIELD_LIGHT_CORNER_RADIUS, 3.0);
        assert_eq!(VLC_ROUNDED_CORNER_TEXT_FIELD_STRONG_CORNER_RADIUS, 10.0);

        let frame = NsRect::new(12.0, 24.0, 120.0, 22.0);
        let from_frame = VlcRoundedCornerTextField::init_with_frame(frame);
        let from_init = VlcRoundedCornerTextField::init();
        let from_coder = VlcRoundedCornerTextField::init_with_coder();

        assert_eq!(from_frame.frame(), frame);
        assert_eq!(from_init, from_coder);

        for field in [&from_frame, &from_init, &from_coder] {
            assert!(!field.draws_background());
            assert!(field.wants_layer());
            assert_eq!(
                field.font(),
                Some(NsFont::vlc_library_item_annotation_font())
            );
            assert_eq!(
                field.text_color(),
                Some(NsColor::vlc_library_annotation_color())
            );
            assert_eq!(field.alignment(), NsTextAlignment::Center);
            assert!(!field.is_bezeled());
            assert!(!field.is_editable());
            assert!(!field.use_strong_rounding());

            let layer = field.layer().expect("layer must be created");
            assert_eq!(
                layer.corner_radius,
                VLC_ROUNDED_CORNER_TEXT_FIELD_LIGHT_CORNER_RADIUS
            );
            assert!(layer.masks_to_bounds);
            assert_eq!(
                layer.background_color,
                Some(NsColor::vlc_library_annotation_background_color().cg_color())
            );
        }
    }

    #[test]
    fn set_use_strong_rounding_toggles_corner_radius() {
        let mut field = VlcRoundedCornerTextField::init();
        assert_eq!(
            field.layer().map(|l| l.corner_radius),
            Some(VLC_ROUNDED_CORNER_TEXT_FIELD_LIGHT_CORNER_RADIUS)
        );

        field.set_use_strong_rounding(true);
        assert!(field.use_strong_rounding());
        assert_eq!(
            field.layer().map(|l| l.corner_radius),
            Some(VLC_ROUNDED_CORNER_TEXT_FIELD_STRONG_CORNER_RADIUS)
        );

        field.set_use_strong_rounding(false);
        assert!(!field.use_strong_rounding());
        assert_eq!(
            field.layer().map(|l| l.corner_radius),
            Some(VLC_ROUNDED_CORNER_TEXT_FIELD_LIGHT_CORNER_RADIUS)
        );
    }

    #[test]
    fn set_background_color_updates_layer_and_handles_missing_layer() {
        let mut field = VlcRoundedCornerTextField::init();
        let orange = NsColor::rgba(1.0, 0.38, 0.04, 1.0);
        field.set_background_color(orange);
        assert_eq!(
            field.layer().and_then(|l| l.background_color),
            Some(orange.cg_color())
        );

        field.set_wants_layer(false);
        assert!(field.layer().is_none());
        field.set_background_color(NsColor::white_color());
        field.set_use_strong_rounding(true);
        assert!(field.use_strong_rounding());
        assert!(field.layer().is_none());
    }
}
