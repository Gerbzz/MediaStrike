//! Pure-Rust port of `videolan/vlc` upstream file:
//! `modules/gui/macosx/views/VLCNoResultsLabel.h`
//!
//! Original copyright and license:
//! Copyright (C) 2024 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//! Licensed under the GNU General Public License v2.0 or later
//! (GPL-2.0-or-later) / compatible with MediaStrike's LGPL-2.1-or-later crate.
//!
//! `VLCNoResultsLabel.h` declares `VLCNoResultsLabel`, an `NSTextField`
//! subclass configured as a non-editable, non-selectable, unbordered label
//! displaying `"No results"` in the library section-header font.

use std::fmt;

use crate::prelude::*;

/// Default localized label text configured by `VLCNoResultsLabel`.
pub const DEFAULT_NO_RESULTS_TEXT: &str = "No results";

/// Point size of `NSFont.VLClibrarySectionHeaderFont` (`20.0 pt`).
pub const LIBRARY_SECTION_HEADER_FONT_SIZE: f64 = 20.0;

/// Two-dimensional point in Cocoa view coordinates (`NSPoint` / `CGPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    /// Creates a point at `(x, y)`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// The origin point `(0.0, 0.0)` (`NSZeroPoint`).
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    /// Returns `true` if both coordinates are finite numbers.
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// Two-dimensional extent in Cocoa view coordinates (`NSSize` / `CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    /// Creates a size with `width` and `height`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// The zero size `(0.0, 0.0)` (`NSZeroSize`).
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    /// Returns `true` if both dimensions are finite and non-negative.
    pub fn is_valid(self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 0.0
            && self.height >= 0.0
    }
}

/// Axis-aligned rectangle in Cocoa view coordinates (`NSRect` / `CGRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    /// Creates a rectangle from explicit components (`NSMakeRect`).
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }

    /// Creates a rectangle from `origin` and `size`.
    pub const fn from_parts(origin: NsPoint, size: NsSize) -> Self {
        Self { origin, size }
    }

    /// The zero rectangle (`NSZeroRect`).
    pub const ZERO: Self = Self {
        origin: NsPoint::ZERO,
        size: NsSize::ZERO,
    };

    /// Returns `true` if origin and size are finite and dimensions are non-negative.
    pub fn is_valid(self) -> bool {
        self.origin.is_finite() && self.size.is_valid()
    }

    /// Returns `true` if `point` lies within `[origin.x, origin.x + width)` and
    /// `[origin.y, origin.y + height)`.
    pub fn contains_point(self, point: NsPoint) -> bool {
        if !self.is_valid() || !point.is_finite() {
            return false;
        }
        point.x >= self.origin.x
            && point.x < self.origin.x + self.size.width
            && point.y >= self.origin.y
            && point.y < self.origin.y + self.size.height
    }
}

/// Typographic weight mirrored from `NSFontWeight`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsFontWeight {
    #[default]
    Regular,
    Medium,
    Semibold,
    Bold,
}

/// Font descriptor mirrored from AppKit's `NSFont`.
#[derive(Debug, Clone, PartialEq)]
pub struct NsFont {
    family: String,
    point_size: f64,
    weight: NsFontWeight,
}

impl NsFont {
    /// Creates a validated system font descriptor (`[NSFont systemFontOfSize:weight:]`).
    pub fn system_font(point_size: f64, weight: NsFontWeight) -> VlcResult<Self> {
        if !point_size.is_finite() || point_size <= 0.0 {
            return Err(VlcError::InvalidArg(
                "NsFont point_size must be finite and greater than zero".to_owned(),
            ));
        }
        Ok(Self {
            family: ".AppleSystemUIFont".to_owned(),
            point_size,
            weight,
        })
    }

    /// Returns the font matching `NSFont.VLClibrarySectionHeaderFont`
    /// (`20.0 pt`, `NSFontWeightBold`).
    pub fn vlc_library_section_header_font() -> Self {
        Self {
            family: ".AppleSystemUIFont".to_owned(),
            point_size: LIBRARY_SECTION_HEADER_FONT_SIZE,
            weight: NsFontWeight::Bold,
        }
    }

    /// Returns the font family name.
    pub fn family(&self) -> &str {
        &self.family
    }

    /// Returns the font point size.
    pub const fn point_size(&self) -> f64 {
        self.point_size
    }

    /// Returns the font weight.
    pub const fn weight(&self) -> NsFontWeight {
        self.weight
    }
}

impl Default for NsFont {
    fn default() -> Self {
        Self::vlc_library_section_header_font()
    }
}

/// Horizontal text alignment mirrored from `NSTextAlignment`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsTextAlignment {
    Left,
    Center,
    Right,
    Justified,
    #[default]
    Natural,
}

/// Line-breaking behavior mirrored from `NSLineBreakMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsLineBreakMode {
    #[default]
    ByWordWrapping,
    ByCharWrapping,
    ByClipping,
    ByTruncatingHead,
    ByTruncatingTail,
    ByTruncatingMiddle,
}

/// Behavioral contract mirrored from AppKit's `NSView`.
pub trait NsView {
    /// Returns the view's frame rectangle in its superview's coordinate system.
    fn frame(&self) -> NsRect;

    /// Sets the view's frame rectangle in its superview's coordinate system.
    fn set_frame(&mut self, frame: NsRect) -> VlcResult<()>;

    /// Returns the view's bounds rectangle in its own coordinate system.
    fn bounds(&self) -> NsRect;

    /// Returns whether the view uses a Core Animation backing layer (`wantsLayer`).
    fn wants_layer(&self) -> bool;

    /// Configures whether the view uses a Core Animation backing layer.
    fn set_wants_layer(&mut self, wants_layer: bool);

    /// Returns whether the view is hidden (`isHidden`).
    fn is_hidden(&self) -> bool;

    /// Sets whether the view is hidden.
    fn set_hidden(&mut self, hidden: bool);

    /// Returns whether the view needs redrawing (`needsDisplay`).
    fn needs_display(&self) -> bool;

    /// Marks the view as needing redrawing (`setNeedsDisplay:`).
    fn set_needs_display(&mut self, needs_display: bool);
}

/// Behavioral contract mirrored from AppKit's `NSTextField` (`NSView` subclass).
pub trait NsTextField: NsView {
    /// Returns the text field's string contents (`stringValue`).
    fn string_value(&self) -> &str;

    /// Sets the text field's string contents (`setStringValue:`).
    fn set_string_value(&mut self, value: impl Into<String>);

    /// Returns whether the text field allows user editing (`isEditable`).
    fn is_editable(&self) -> bool;

    /// Sets whether the text field allows user editing (`setEditable:`).
    fn set_editable(&mut self, editable: bool);

    /// Returns whether the text field allows text selection (`isSelectable`).
    fn is_selectable(&self) -> bool;

    /// Sets whether the text field allows text selection (`setSelectable:`).
    fn set_selectable(&mut self, selectable: bool);

    /// Returns whether the text field draws a bezeled frame (`isBezeled`).
    fn is_bezeled(&self) -> bool;

    /// Sets whether the text field draws a bezeled frame (`setBezeled:`).
    fn set_bezeled(&mut self, bezeled: bool);

    /// Returns whether the text field fills its background (`drawsBackground`).
    fn draws_background(&self) -> bool;

    /// Sets whether the text field fills its background (`setDrawsBackground:`).
    fn set_draws_background(&mut self, draws_background: bool);

    /// Returns the text field's font (`font`).
    fn font(&self) -> &NsFont;

    /// Sets the text field's font (`setFont:`).
    fn set_font(&mut self, font: NsFont);

    /// Returns the text field's alignment (`alignment`).
    fn alignment(&self) -> NsTextAlignment;

    /// Sets the text field's alignment (`setAlignment:`).
    fn set_alignment(&mut self, alignment: NsTextAlignment);

    /// Returns the text field's line-break mode (`lineBreakMode`).
    fn line_break_mode(&self) -> NsLineBreakMode;

    /// Sets the text field's line-break mode (`setLineBreakMode:`).
    fn set_line_break_mode(&mut self, mode: NsLineBreakMode);
}

/// Pure-Rust representation of `@interface VLCNoResultsLabel : NSTextField`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcNoResultsLabel {
    frame: NsRect,
    bounds: NsRect,
    wants_layer: bool,
    hidden: bool,
    needs_display: bool,
    alpha_value: f64,
    translates_autoresizing_mask_into_constraints: bool,
    tag: isize,
    editable: bool,
    selectable: bool,
    bezeled: bool,
    draws_background: bool,
    string_value: String,
    font: NsFont,
    alignment: NsTextAlignment,
    line_break_mode: NsLineBreakMode,
}

impl Default for VlcNoResultsLabel {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcNoResultsLabel {
    /// Designated initializer (`init`), applying `setup`.
    pub fn new() -> Self {
        let mut label = Self {
            frame: NsRect::ZERO,
            bounds: NsRect::ZERO,
            wants_layer: false,
            hidden: false,
            needs_display: false,
            alpha_value: 1.0,
            translates_autoresizing_mask_into_constraints: true,
            tag: 0,
            editable: true,
            selectable: true,
            bezeled: true,
            draws_background: true,
            string_value: String::new(),
            font: NsFont::default(),
            alignment: NsTextAlignment::Natural,
            line_break_mode: NsLineBreakMode::ByWordWrapping,
        };
        label.setup();
        label
    }

    /// Initializes a `VlcNoResultsLabel` from an archive (`initWithCoder:`) and runs `setup`.
    pub fn with_coder() -> Self {
        Self::new()
    }

    /// Initializes a `VlcNoResultsLabel` with a validated frame (`initWithFrame:`)
    /// and runs `setup`.
    pub fn with_frame(frame: NsRect) -> VlcResult<Self> {
        let mut label = Self::new();
        label.set_frame(frame)?;
        label.setup();
        Ok(label)
    }

    /// Applies the upstream `VLCNoResultsLabel` visual and interaction defaults:
    /// non-editable, non-selectable, un-bezeled, transparent background, `"No results"`
    /// text, and `NSFont.VLClibrarySectionHeaderFont`.
    pub fn setup(&mut self) {
        self.editable = false;
        self.selectable = false;
        self.bezeled = false;
        self.draws_background = false;
        self.string_value = DEFAULT_NO_RESULTS_TEXT.to_owned();
        self.font = NsFont::vlc_library_section_header_font();
        self.needs_display = true;
    }

    /// Returns the view's opacity in `[0.0, 1.0]`.
    pub const fn alpha_value(&self) -> f64 {
        self.alpha_value
    }

    /// Sets the view's opacity, validating finiteness and clamping to `[0.0, 1.0]`.
    pub fn set_alpha_value(&mut self, alpha: f64) -> VlcResult<()> {
        if !alpha.is_finite() {
            return Err(VlcError::InvalidArg(
                "VlcNoResultsLabel alpha_value must be finite".to_owned(),
            ));
        }
        self.alpha_value = alpha.clamp(0.0, 1.0);
        self.needs_display = true;
        Ok(())
    }

    /// Returns `translatesAutoresizingMaskIntoConstraints`.
    pub const fn translates_autoresizing_mask_into_constraints(&self) -> bool {
        self.translates_autoresizing_mask_into_constraints
    }

    /// Sets `translatesAutoresizingMaskIntoConstraints`.
    pub fn set_translates_autoresizing_mask_into_constraints(&mut self, translates: bool) {
        self.translates_autoresizing_mask_into_constraints = translates;
    }

    /// Returns the integer tag associated with the control (`tag`).
    pub const fn tag(&self) -> isize {
        self.tag
    }

    /// Sets the integer tag associated with the control (`setTag:`).
    pub fn set_tag(&mut self, tag: isize) {
        self.tag = tag;
    }
}

impl NsView for VlcNoResultsLabel {
    fn frame(&self) -> NsRect {
        self.frame
    }

    fn set_frame(&mut self, frame: NsRect) -> VlcResult<()> {
        if !frame.is_valid() {
            return Err(VlcError::InvalidArg(
                "VlcNoResultsLabel frame must have finite origin and non-negative finite size"
                    .to_owned(),
            ));
        }
        self.frame = frame;
        self.bounds = NsRect::from_parts(NsPoint::ZERO, frame.size);
        self.needs_display = true;
        Ok(())
    }

    fn bounds(&self) -> NsRect {
        self.bounds
    }

    fn wants_layer(&self) -> bool {
        self.wants_layer
    }

    fn set_wants_layer(&mut self, wants_layer: bool) {
        self.wants_layer = wants_layer;
        self.needs_display = true;
    }

    fn is_hidden(&self) -> bool {
        self.hidden
    }

    fn set_hidden(&mut self, hidden: bool) {
        if self.hidden != hidden {
            self.hidden = hidden;
            self.needs_display = true;
        }
    }

    fn needs_display(&self) -> bool {
        self.needs_display
    }

    fn set_needs_display(&mut self, needs_display: bool) {
        self.needs_display = needs_display;
    }
}

impl NsTextField for VlcNoResultsLabel {
    fn string_value(&self) -> &str {
        &self.string_value
    }

    fn set_string_value(&mut self, value: impl Into<String>) {
        let next = value.into();
        if self.string_value != next {
            self.string_value = next;
            self.needs_display = true;
        }
    }

    fn is_editable(&self) -> bool {
        self.editable
    }

    fn set_editable(&mut self, editable: bool) {
        self.editable = editable;
    }

    fn is_selectable(&self) -> bool {
        self.selectable
    }

    fn set_selectable(&mut self, selectable: bool) {
        self.selectable = selectable;
    }

    fn is_bezeled(&self) -> bool {
        self.bezeled
    }

    fn set_bezeled(&mut self, bezeled: bool) {
        if self.bezeled != bezeled {
            self.bezeled = bezeled;
            self.needs_display = true;
        }
    }

    fn draws_background(&self) -> bool {
        self.draws_background
    }

    fn set_draws_background(&mut self, draws_background: bool) {
        if self.draws_background != draws_background {
            self.draws_background = draws_background;
            self.needs_display = true;
        }
    }

    fn font(&self) -> &NsFont {
        &self.font
    }

    fn set_font(&mut self, font: NsFont) {
        if self.font != font {
            self.font = font;
            self.needs_display = true;
        }
    }

    fn alignment(&self) -> NsTextAlignment {
        self.alignment
    }

    fn set_alignment(&mut self, alignment: NsTextAlignment) {
        if self.alignment != alignment {
            self.alignment = alignment;
            self.needs_display = true;
        }
    }

    fn line_break_mode(&self) -> NsLineBreakMode {
        self.line_break_mode
    }

    fn set_line_break_mode(&mut self, mode: NsLineBreakMode) {
        if self.line_break_mode != mode {
            self.line_break_mode = mode;
            self.needs_display = true;
        }
    }
}

impl fmt::Display for VlcNoResultsLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VlcNoResultsLabel(text={:?}, font={}pt, editable={}, selectable={}, bezeled={}, draws_background={})",
            self.string_value,
            self.font.point_size(),
            self.editable,
            self.selectable,
            self.bezeled,
            self.draws_background
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_and_new_configure_non_editable_label_defaults() {
        let label = VlcNoResultsLabel::new();
        assert_eq!(label.string_value(), DEFAULT_NO_RESULTS_TEXT);
        assert!(!label.is_editable());
        assert!(!label.is_selectable());
        assert!(!label.is_bezeled());
        assert!(!label.draws_background());
        assert_eq!(label.font().point_size(), LIBRARY_SECTION_HEADER_FONT_SIZE);
        assert_eq!(label.font().weight(), NsFontWeight::Bold);
        assert_eq!(label, VlcNoResultsLabel::with_coder());
        assert_eq!(label, VlcNoResultsLabel::default());
    }

    #[test]
    fn with_frame_validates_geometry_and_sets_bounds() {
        let frame = NsRect::new(16.0, 24.0, 240.0, 32.0);
        let mut label = VlcNoResultsLabel::with_frame(frame).expect("valid frame");
        assert_eq!(label.frame(), frame);
        assert_eq!(label.bounds(), NsRect::new(0.0, 0.0, 240.0, 32.0));
        assert!(label.needs_display());
        assert!(label.frame().contains_point(NsPoint::new(16.0, 24.0)));
        assert!(!label.frame().contains_point(NsPoint::new(256.0, 24.0)));

        label.set_needs_display(false);
        label.set_hidden(true);
        assert!(label.is_hidden());
        assert!(label.needs_display());
    }

    #[test]
    fn text_field_mutators_update_state_and_display_flag() {
        let mut label = VlcNoResultsLabel::new();
        label.set_needs_display(false);

        label.set_string_value("Nothing matched");
        assert_eq!(label.string_value(), "Nothing matched");
        assert!(label.needs_display());

        label.set_needs_display(false);
        label.set_alignment(NsTextAlignment::Center);
        assert_eq!(label.alignment(), NsTextAlignment::Center);
        assert!(label.needs_display());

        let custom_font =
            NsFont::system_font(15.0, NsFontWeight::Medium).expect("valid system font");
        label.set_font(custom_font.clone());
        assert_eq!(label.font(), &custom_font);

        label.setup();
        assert_eq!(label.string_value(), DEFAULT_NO_RESULTS_TEXT);
        assert_eq!(label.font().point_size(), LIBRARY_SECTION_HEADER_FONT_SIZE);
    }

    #[test]
    fn invalid_geometry_alpha_and_font_size_return_errors() {
        let bad_frame = NsRect::new(0.0, 0.0, -5.0, 20.0);
        assert!(matches!(
            VlcNoResultsLabel::with_frame(bad_frame),
            Err(VlcError::InvalidArg(_))
        ));

        let mut label = VlcNoResultsLabel::new();
        assert!(matches!(
            label.set_alpha_value(f64::INFINITY),
            Err(VlcError::InvalidArg(_))
        ));
        label.set_alpha_value(1.5).expect("clamps to 1.0");
        assert_eq!(label.alpha_value(), 1.0);
        label.set_alpha_value(-0.5).expect("clamps to 0.0");
        assert_eq!(label.alpha_value(), 0.0);

        assert!(matches!(
            NsFont::system_font(0.0, NsFontWeight::Regular),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
