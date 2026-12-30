//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCLibraryCollectionViewSupplementaryElementView.h`
//!
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Upstream authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later / LGPL-2.1-or-later compatible MediaStrike port).

#![allow(dead_code)]

use crate::prelude::*;
use std::fmt;

/// Reuse identifier declared by `extern NSString *VLCLibrarySupplementaryElementViewIdentifier;`.
pub const VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER: &str =
    "VLCLibrarySupplementaryElementViewIdentifier";

/// Default header size returned by `+[VLCLibraryCollectionViewSupplementaryElementView defaultHeaderSize]`.
pub const DEFAULT_HEADER_SIZE: CgSize = CgSize {
    width: 100.0,
    height: 40.0,
};

/// Pure-Rust representation of CoreGraphics `CGPoint` / AppKit `NSPoint`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CgPoint {
    pub x: f64,
    pub y: f64,
}

impl CgPoint {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Pure-Rust representation of CoreGraphics `CGSize` / AppKit `NSSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CgSize {
    pub width: f64,
    pub height: f64,
}

impl CgSize {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    pub fn is_valid(self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 0.0
            && self.height >= 0.0
    }
}

/// Pure-Rust representation of CoreGraphics `CGRect` / AppKit `NSRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CgRect {
    pub origin: CgPoint,
    pub size: CgSize,
}

impl CgRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: CgPoint::new(x, y),
            size: CgSize::new(width, height),
        }
    }

    pub fn from_size(size: CgSize) -> Self {
        Self {
            origin: CgPoint::ZERO,
            size,
        }
    }
}

/// AppKit `NSLineBreakMode` subset used by `NSTextField` supplementary headers.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsLineBreakMode {
    ByWordWrapping,
    ByCharWrapping,
    ByClipping,
    ByTruncatingHead,
    #[default]
    ByTruncatingTail,
    ByTruncatingMiddle,
}

/// Interface contract for `VLCLibraryCollectionViewSupplementaryElementView : NSTextField`.
pub trait LibrarySupplementaryElementViewInterface {
    fn identifier() -> &'static str;
    fn default_header_size() -> CgSize;
    fn frame(&self) -> CgRect;
    fn title(&self) -> &str;
    fn set_title(&mut self, title: impl Into<String>);
}

/// Pure-Rust model of `VLCLibraryCollectionViewSupplementaryElementView` (`NSTextField` subclass).
///
/// Mirrors the header declaration (`VLCLibrarySupplementaryElementViewIdentifier` and
/// `defaultHeaderSize`) along with the `NSTextField` configuration contract for library
/// collection view section headers.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryCollectionViewSupplementaryElementView {
    pub frame: CgRect,
    pub string_value: String,
    pub font_name: String,
    pub text_color_role: String,
    pub editable: bool,
    pub selectable: bool,
    pub bordered: bool,
    pub uses_single_line_mode: bool,
    pub draws_background: bool,
    pub allows_default_tightening_for_truncation: bool,
    pub maximum_number_of_lines: usize,
    pub line_break_mode: NsLineBreakMode,
}

impl Default for VlcLibraryCollectionViewSupplementaryElementView {
    fn default() -> Self {
        Self::init_with_frame(CgRect::from_size(Self::DEFAULT_HEADER_SIZE))
    }
}

impl VlcLibraryCollectionViewSupplementaryElementView {
    /// Class-level default header dimensions (`CGSizeMake(100., 40.)`).
    pub const DEFAULT_HEADER_SIZE: CgSize = DEFAULT_HEADER_SIZE;

    /// Class-level reuse identifier string.
    pub const IDENTIFIER: &'static str = VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER;

    /// Equivalent to `+[VLCLibraryCollectionViewSupplementaryElementView defaultHeaderSize]`.
    pub const fn default_header_size() -> CgSize {
        Self::DEFAULT_HEADER_SIZE
    }

    /// Equivalent to `-[VLCLibraryCollectionViewSupplementaryElementView initWithFrame:]`.
    pub fn init_with_frame(frame: CgRect) -> Self {
        Self {
            frame,
            string_value: String::new(),
            font_name: String::from("VLClibrarySectionHeaderFont"),
            text_color_role: String::from("headerTextColor"),
            editable: false,
            selectable: false,
            bordered: false,
            uses_single_line_mode: false,
            draws_background: false,
            allows_default_tightening_for_truncation: true,
            maximum_number_of_lines: 1,
            line_break_mode: NsLineBreakMode::ByTruncatingTail,
        }
    }

    /// Validates and constructs a supplementary header view with explicit frame bounds.
    pub fn try_init_with_frame(frame: CgRect) -> VlcResult<Self> {
        if !frame.origin.x.is_finite() || !frame.origin.y.is_finite() {
            return Err(VlcError::InvalidArg(
                "supplementary view origin coordinates must be finite".to_owned(),
            ));
        }
        if !frame.size.is_valid() {
            return Err(VlcError::InvalidArg(
                "supplementary view size must be finite and non-negative".to_owned(),
            ));
        }
        Ok(Self::init_with_frame(frame))
    }

    /// Updates the frame after validating finite, non-negative dimensions.
    pub fn set_frame(&mut self, frame: CgRect) -> VlcResult<()> {
        if !frame.origin.x.is_finite() || !frame.origin.y.is_finite() || !frame.size.is_valid() {
            return Err(VlcError::InvalidArg(
                "invalid frame for supplementary element view".to_owned(),
            ));
        }
        self.frame = frame;
        Ok(())
    }

    /// Computes a responsive header size preserving `defaultHeaderSize.height` for a given width.
    pub fn header_size_for_width(width: f64) -> VlcResult<CgSize> {
        if !width.is_finite() || width < 0.0 {
            return Err(VlcError::InvalidArg(
                "header width must be finite and non-negative".to_owned(),
            ));
        }
        Ok(CgSize::new(width, Self::DEFAULT_HEADER_SIZE.height))
    }
}

impl LibrarySupplementaryElementViewInterface
    for VlcLibraryCollectionViewSupplementaryElementView
{
    fn identifier() -> &'static str {
        Self::IDENTIFIER
    }

    fn default_header_size() -> CgSize {
        Self::default_header_size()
    }

    fn frame(&self) -> CgRect {
        self.frame
    }

    fn title(&self) -> &str {
        &self.string_value
    }

    fn set_title(&mut self, title: impl Into<String>) {
        self.string_value = title.into();
    }
}

impl fmt::Display for VlcLibraryCollectionViewSupplementaryElementView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}({:?}, {}x{})",
            Self::IDENTIFIER,
            self.string_value,
            self.frame.size.width,
            self.frame.size.height
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifier_and_default_header_size_match_upstream_contract() {
        assert_eq!(
            VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER,
            "VLCLibrarySupplementaryElementViewIdentifier"
        );
        assert_eq!(
            VlcLibraryCollectionViewSupplementaryElementView::identifier(),
            VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER
        );
        let size = VlcLibraryCollectionViewSupplementaryElementView::default_header_size();
        assert_eq!(size, CgSize::new(100.0, 40.0));
        assert!(size.is_valid());
    }

    #[test]
    fn init_with_frame_configures_non_editable_single_line_header() {
        let frame = CgRect::new(0.0, 0.0, 320.0, 40.0);
        let mut view = VlcLibraryCollectionViewSupplementaryElementView::init_with_frame(frame);

        assert_eq!(view.frame(), frame);
        assert!(!view.editable);
        assert!(!view.selectable);
        assert!(!view.bordered);
        assert!(!view.uses_single_line_mode);
        assert!(!view.draws_background);
        assert!(view.allows_default_tightening_for_truncation);
        assert_eq!(view.maximum_number_of_lines, 1);
        assert_eq!(view.line_break_mode, NsLineBreakMode::ByTruncatingTail);

        view.set_title("Albums");
        assert_eq!(view.title(), "Albums");
        assert_eq!(
            view.to_string(),
            "VLCLibrarySupplementaryElementViewIdentifier(\"Albums\", 320x40)"
        );
    }

    #[test]
    fn validation_rejects_negative_or_non_finite_geometry() {
        let invalid_neg = CgRect::new(0.0, 0.0, -10.0, 40.0);
        assert!(matches!(
            VlcLibraryCollectionViewSupplementaryElementView::try_init_with_frame(invalid_neg),
            Err(VlcError::InvalidArg(_))
        ));

        let invalid_nan = CgRect::new(f64::NAN, 0.0, 100.0, 40.0);
        assert!(matches!(
            VlcLibraryCollectionViewSupplementaryElementView::try_init_with_frame(invalid_nan),
            Err(VlcError::InvalidArg(_))
        ));

        let sized = VlcLibraryCollectionViewSupplementaryElementView::header_size_for_width(480.0)
            .expect("valid width");
        assert_eq!(sized, CgSize::new(480.0, 40.0));
        assert!(matches!(
            VlcLibraryCollectionViewSupplementaryElementView::header_size_for_width(-1.0),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
