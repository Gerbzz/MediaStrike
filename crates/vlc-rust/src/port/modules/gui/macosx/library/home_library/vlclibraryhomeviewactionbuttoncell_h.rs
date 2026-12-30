//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeViewActionButtonCell.h`
//!
//! Original header:
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Declares the pure-Rust equivalent of the macOS `VLCLibraryHomeViewActionButtonCell`
//! (`@interface VLCLibraryHomeViewActionButtonCell : NSButtonCell`) interface, along with
//! the foundational Cocoa geometry and `NSButtonCell` state abstractions imported from
//! `<Cocoa/Cocoa.h>`.

use crate::prelude::*;

/// Pure-Rust representation of AppKit's `NSPoint` (`CGPoint`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    /// Zero point `(0.0, 0.0)` matching `NSZeroPoint`.
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    /// Creates a new point `(x, y)` matching `NSMakePoint`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Pure-Rust representation of AppKit's `NSSize` (`CGSize`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    /// Zero size `(0.0, 0.0)` matching `NSZeroSize`.
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    /// Creates a new size `(width, height)` matching `NSMakeSize`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Creates a validated non-negative, finite `NsSize`.
    pub fn try_new(width: f64, height: f64) -> VlcResult<Self> {
        if !width.is_finite() || !height.is_finite() || width < 0.0 || height < 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "NSSize dimensions must be finite and non-negative, got ({width}, {height})"
            )));
        }
        Ok(Self { width, height })
    }

    /// Returns `true` when either dimension is zero or negative.
    pub fn is_empty(&self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}

/// Pure-Rust representation of AppKit's `NSRect` (`CGRect`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    /// Zero rectangle matching `NSZeroRect`.
    pub const ZERO: Self = Self {
        origin: NsPoint::ZERO,
        size: NsSize::ZERO,
    };

    /// Creates a new rectangle matching `NSMakeRect(x, y, width, height)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }

    /// Creates a validated rectangle whose dimensions are finite and non-negative.
    pub fn try_new(x: f64, y: f64, width: f64, height: f64) -> VlcResult<Self> {
        if !x.is_finite() || !y.is_finite() {
            return Err(VlcError::InvalidArg(format!(
                "NSRect origin must be finite, got ({x}, {y})"
            )));
        }
        let size = NsSize::try_new(width, height)?;
        Ok(Self {
            origin: NsPoint::new(x, y),
            size,
        })
    }

    /// Returns `NSMinX(self)`.
    pub const fn min_x(&self) -> f64 {
        self.origin.x
    }

    /// Returns `NSMidX(self)`.
    pub fn mid_x(&self) -> f64 {
        self.origin.x + self.size.width * 0.5
    }

    /// Returns `NSMaxX(self)`.
    pub fn max_x(&self) -> f64 {
        self.origin.x + self.size.width
    }

    /// Returns `NSMinY(self)`.
    pub const fn min_y(&self) -> f64 {
        self.origin.y
    }

    /// Returns `NSMidY(self)`.
    pub fn mid_y(&self) -> f64 {
        self.origin.y + self.size.height * 0.5
    }

    /// Returns `NSMaxY(self)`.
    pub fn max_y(&self) -> f64 {
        self.origin.y + self.size.height
    }

    /// Returns `NSWidth(self)`.
    pub const fn width(&self) -> f64 {
        self.size.width
    }

    /// Returns `NSHeight(self)`.
    pub const fn height(&self) -> f64 {
        self.size.height
    }

    /// Returns `true` matching `NSIsEmptyRect(self)`.
    pub fn is_empty(&self) -> bool {
        self.size.is_empty()
    }

    /// Returns a rectangle inset by `(dx, dy)` matching `NSInsetRect(self, dx, dy)`.
    pub fn inset(&self, dx: f64, dy: f64) -> Self {
        Self::new(
            self.origin.x + dx,
            self.origin.y + dy,
            (self.size.width - 2.0 * dx).max(0.0),
            (self.size.height - 2.0 * dy).max(0.0),
        )
    }
}

/// Pure-Rust representation of AppKit's `NSUserInterfaceLayoutDirection`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NsUserInterfaceLayoutDirection {
    #[default]
    LeftToRight,
    RightToLeft,
}

/// Pure-Rust representation of AppKit's `NSControlStateValue`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NsControlStateValue {
    Mixed = -1,
    #[default]
    Off = 0,
    On = 1,
}

/// Lightweight pure-Rust representation of an AppKit `NSImage` held by an `NSButtonCell`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcButtonImage {
    /// Logical point dimensions of the image (`image.size`).
    pub size: NsSize,
    /// Optional symbolic or asset name (e.g. SF Symbol or bundle resource name).
    pub name: Option<String>,
    /// Whether the image is treated as a template image for tinting.
    pub is_template: bool,
}

impl VlcButtonImage {
    /// Creates a new image descriptor with the given logical size.
    pub fn new(size: NsSize) -> Self {
        Self {
            size,
            name: None,
            is_template: true,
        }
    }

    /// Creates a named template image descriptor with validated dimensions.
    pub fn try_named(name: impl Into<String>, width: f64, height: f64) -> VlcResult<Self> {
        let size = NsSize::try_new(width, height)?;
        Ok(Self {
            size,
            name: Some(name.into()),
            is_template: true,
        })
    }
}

/// Pure-Rust interface contract mirroring AppKit's `NSButtonCell` (`NSCell` subclass)
/// inherited by `VLCLibraryHomeViewActionButtonCell`.
pub trait NsButtonCell {
    /// Returns the cell's title string (`cell.title`).
    fn title(&self) -> &str;

    /// Sets the cell's title string (`cell.title = ...`).
    fn set_title(&mut self, title: impl Into<String>);

    /// Returns the cell's optional icon image (`cell.image`).
    fn image(&self) -> Option<&VlcButtonImage>;

    /// Sets or clears the cell's icon image (`cell.image = ...`).
    fn set_image(&mut self, image: Option<VlcButtonImage>);

    /// Returns whether the cell is enabled (`cell.isEnabled`).
    fn is_enabled(&self) -> bool;

    /// Sets whether the cell is enabled (`cell.enabled = ...`).
    fn set_enabled(&mut self, enabled: bool);

    /// Returns whether the cell is currently highlighted/pressed (`cell.isHighlighted`).
    fn is_highlighted(&self) -> bool;

    /// Sets whether the cell is currently highlighted/pressed (`cell.highlighted = ...`).
    fn set_highlighted(&mut self, highlighted: bool);

    /// Returns the control state value (`cell.state`).
    fn state(&self) -> NsControlStateValue;

    /// Sets the control state value (`cell.state = ...`).
    fn set_state(&mut self, state: NsControlStateValue);

    /// Returns the layout direction (`cell.userInterfaceLayoutDirection`).
    fn user_interface_layout_direction(&self) -> NsUserInterfaceLayoutDirection;

    /// Sets the layout direction (`cell.userInterfaceLayoutDirection = ...`).
    fn set_user_interface_layout_direction(&mut self, direction: NsUserInterfaceLayoutDirection);

    /// Returns whether the owning control view uses flipped coordinates (`controlView.isFlipped`).
    fn is_control_view_flipped(&self) -> bool;

    /// Sets whether the owning control view uses flipped coordinates.
    fn set_control_view_flipped(&mut self, flipped: bool);

    /// Returns the rectangle for drawing the cell's image within `bounds`
    /// (`- (NSRect)imageRectForBounds:(NSRect)bounds`).
    fn image_rect_for_bounds(&self, bounds: NsRect) -> NsRect {
        if self.image().is_none() || bounds.is_empty() {
            NsRect::ZERO
        } else {
            bounds
        }
    }

    /// Returns the rectangle for drawing the cell's title within `bounds`
    /// (`- (NSRect)titleRectForBounds:(NSRect)bounds`).
    fn title_rect_for_bounds(&self, bounds: NsRect) -> NsRect {
        if self.title().is_empty() || bounds.is_empty() {
            NsRect::ZERO
        } else {
            bounds
        }
    }
}

/// Pure-Rust port of `VLCLibraryHomeViewActionButtonCell` (`NSButtonCell` subclass).
///
/// Declared in `VLCLibraryHomeViewActionButtonCell.h` as a specialized `NSButtonCell`
/// for home-library action buttons. The header introduces no additional Objective-C
/// properties or methods beyond `NSButtonCell`; concrete layout, tinting, and bezel
/// drawing behavior live in the corresponding implementation module.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewActionButtonCell {
    title: String,
    image: Option<VlcButtonImage>,
    enabled: bool,
    highlighted: bool,
    state: NsControlStateValue,
    user_interface_layout_direction: NsUserInterfaceLayoutDirection,
    control_view_flipped: bool,
}

impl Default for VlcLibraryHomeViewActionButtonCell {
    fn default() -> Self {
        Self {
            title: String::new(),
            image: None,
            enabled: true,
            highlighted: false,
            state: NsControlStateValue::Off,
            user_interface_layout_direction: NsUserInterfaceLayoutDirection::LeftToRight,
            control_view_flipped: false,
        }
    }
}

impl VlcLibraryHomeViewActionButtonCell {
    /// Creates a new enabled, unhighlighted `VlcLibraryHomeViewActionButtonCell`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new cell initialized with a title string.
    pub fn with_title(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    /// Creates a new cell initialized with both a title and an image.
    pub fn with_title_and_image(title: impl Into<String>, image: VlcButtonImage) -> Self {
        Self {
            title: title.into(),
            image: Some(image),
            ..Self::default()
        }
    }

    /// Returns `true` when the button cell should render its pressed state
    /// (`self.isEnabled && self.isHighlighted`).
    pub const fn is_pressed(&self) -> bool {
        self.enabled && self.highlighted
    }
}

impl NsButtonCell for VlcLibraryHomeViewActionButtonCell {
    fn title(&self) -> &str {
        &self.title
    }

    fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    fn image(&self) -> Option<&VlcButtonImage> {
        self.image.as_ref()
    }

    fn set_image(&mut self, image: Option<VlcButtonImage>) {
        self.image = image;
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn is_highlighted(&self) -> bool {
        self.highlighted
    }

    fn set_highlighted(&mut self, highlighted: bool) {
        self.highlighted = highlighted;
    }

    fn state(&self) -> NsControlStateValue {
        self.state
    }

    fn set_state(&mut self, state: NsControlStateValue) {
        self.state = state;
    }

    fn user_interface_layout_direction(&self) -> NsUserInterfaceLayoutDirection {
        self.user_interface_layout_direction
    }

    fn set_user_interface_layout_direction(&mut self, direction: NsUserInterfaceLayoutDirection) {
        self.user_interface_layout_direction = direction;
    }

    fn is_control_view_flipped(&self) -> bool {
        self.control_view_flipped
    }

    fn set_control_view_flipped(&mut self, flipped: bool) {
        self.control_view_flipped = flipped;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_cell_state_matches_nsbuttoncell_expectations() {
        let cell = VlcLibraryHomeViewActionButtonCell::new();
        assert_eq!(cell.title(), "");
        assert!(cell.image().is_none());
        assert!(cell.is_enabled());
        assert!(!cell.is_highlighted());
        assert!(!cell.is_pressed());
        assert_eq!(cell.state(), NsControlStateValue::Off);
        assert_eq!(
            cell.user_interface_layout_direction(),
            NsUserInterfaceLayoutDirection::LeftToRight
        );
        assert!(!cell.is_control_view_flipped());
    }

    #[test]
    fn pressed_state_requires_both_enabled_and_highlighted() {
        let mut cell = VlcLibraryHomeViewActionButtonCell::with_title("Add Media");
        assert!(!cell.is_pressed());

        cell.set_highlighted(true);
        assert!(cell.is_pressed());

        cell.set_enabled(false);
        assert!(!cell.is_pressed());

        cell.set_enabled(true);
        assert!(cell.is_pressed());
    }

    #[test]
    fn geometry_validation_and_inset_behave_deterministically() {
        assert!(NsSize::try_new(-1.0, 10.0).is_err());
        assert!(NsSize::try_new(f64::NAN, 10.0).is_err());
        assert!(NsRect::try_new(f64::INFINITY, 0.0, 10.0, 10.0).is_err());

        let rect = NsRect::try_new(10.0, 20.0, 100.0, 40.0).expect("valid rect");
        assert_eq!(rect.min_x(), 10.0);
        assert_eq!(rect.mid_x(), 60.0);
        assert_eq!(rect.max_x(), 110.0);
        assert_eq!(rect.min_y(), 20.0);
        assert_eq!(rect.mid_y(), 40.0);
        assert_eq!(rect.max_y(), 60.0);
        assert!(!rect.is_empty());

        let inset = rect.inset(4.0, 5.0);
        assert_eq!(inset, NsRect::new(14.0, 25.0, 92.0, 30.0));

        let collapsed = rect.inset(60.0, 30.0);
        assert!(collapsed.is_empty());
        assert_eq!(collapsed.width(), 0.0);
        assert_eq!(collapsed.height(), 0.0);
    }

    #[test]
    fn image_and_title_rect_contracts_handle_empty_and_populated_cells() {
        let bounds = NsRect::new(0.0, 0.0, 160.0, 48.0);
        let empty_cell = VlcLibraryHomeViewActionButtonCell::new();
        assert_eq!(empty_cell.image_rect_for_bounds(bounds), NsRect::ZERO);
        assert_eq!(empty_cell.title_rect_for_bounds(bounds), NsRect::ZERO);

        let icon = VlcButtonImage::try_named("plus.circle", 24.0, 24.0).expect("valid icon");
        let mut populated =
            VlcLibraryHomeViewActionButtonCell::with_title_and_image("Open Folder", icon);
        populated.set_user_interface_layout_direction(NsUserInterfaceLayoutDirection::RightToLeft);
        populated.set_control_view_flipped(true);
        populated.set_state(NsControlStateValue::On);

        assert_eq!(populated.image_rect_for_bounds(bounds), bounds);
        assert_eq!(populated.title_rect_for_bounds(bounds), bounds);
        assert_eq!(populated.image_rect_for_bounds(NsRect::ZERO), NsRect::ZERO);
        assert_eq!(populated.title_rect_for_bounds(NsRect::ZERO), NsRect::ZERO);
        assert_eq!(populated.state(), NsControlStateValue::On);
        assert!(populated.is_control_view_flipped());
    }
}
