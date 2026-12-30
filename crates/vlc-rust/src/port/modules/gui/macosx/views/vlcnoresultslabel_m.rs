//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCNoResultsLabel.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCNoResultsLabel.m` (and `VLCNoResultsLabel.h`)
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later

#[allow(unused_imports)]
use crate::prelude::*;

/// Untranslated English source string passed to `_NS("No results")` in `VLCNoResultsLabel.m`.
pub const NO_RESULTS_TEXT: &str = "No results";

/// Font size (in points) of `NSFont.VLClibrarySectionHeaderFont` (`NSFont+VLCAdditions.m`).
pub const LIBRARY_SECTION_HEADER_FONT_SIZE: f64 = 20.0;

/// Pure-Rust equivalent of AppKit's `_NS(s)` localization helper (`NSString+Helpers.h`).
///
/// Without a platform localization bundle loaded, returns the source string verbatim.
pub fn vlc_localized_string(source: &str) -> String {
    source.to_owned()
}

/// 2D point in Cocoa view coordinates (`NSPoint` / `CGPoint`).
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D extent in Cocoa view coordinates (`NSSize` / `CGSize`).
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Rectangle in Cocoa view coordinates (`NSRect` / `CGRect`).
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    pub const ZERO: Self = Self {
        origin: NsPoint::ZERO,
        size: NsSize::ZERO,
    };

    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }
}

/// Minimal representation of an AppKit archive decoder (`NSCoder`) for `initWithCoder:`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsCoder {
    pub allows_keyed_coding: bool,
}

impl NsCoder {
    pub const fn new(allows_keyed_coding: bool) -> Self {
        Self {
            allows_keyed_coding,
        }
    }
}

/// AppKit font weight (`NSFontWeight`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsFontWeight {
    #[default]
    Regular,
    Medium,
    Semibold,
    Bold,
}

/// Pure-Rust representation of `NSFont` for label styling.
#[derive(Debug, Clone, PartialEq)]
pub struct NsFont {
    pub point_size: f64,
    pub weight: NsFontWeight,
    pub family: &'static str,
}

impl Default for NsFont {
    fn default() -> Self {
        Self::system_font_of_size(13.0, NsFontWeight::Regular)
    }
}

impl NsFont {
    /// Creates a system font descriptor matching `[NSFont systemFontOfSize:weight:]`.
    pub const fn system_font_of_size(point_size: f64, weight: NsFontWeight) -> Self {
        Self {
            point_size,
            weight,
            family: ".AppleSystemUIFont",
        }
    }

    /// Ports `NSFont.VLClibrarySectionHeaderFont` (`[NSFont systemFontOfSize:20. weight:NSFontWeightBold]`).
    pub const fn vlc_library_section_header_font() -> Self {
        Self::system_font_of_size(LIBRARY_SECTION_HEADER_FONT_SIZE, NsFontWeight::Bold)
    }
}

/// Pure-Rust state model of macOS `VLCNoResultsLabel : NSTextField`.
///
/// Mirrors the initialization and `setup` configuration in `VLCNoResultsLabel.m`:
/// - `init`, `initWithCoder:`, and `initWithFrame:` all invoke `setup`.
/// - `setup` configures the label as non-editable, non-selectable, unbezeled,
///   transparent (`drawsBackground = NO`), with `stringValue = _NS("No results")`
///   and `font = NSFont.VLClibrarySectionHeaderFont`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcNoResultsLabel {
    frame: NsRect,
    editable: bool,
    selectable: bool,
    bezeled: bool,
    draws_background: bool,
    string_value: String,
    font: NsFont,
}

impl Default for VlcNoResultsLabel {
    fn default() -> Self {
        Self::init()
    }
}

impl VlcNoResultsLabel {
    /// Ports `- (instancetype)init`.
    pub fn init() -> Self {
        Self::init_with_frame(NsRect::ZERO)
    }

    /// Idiomatic Rust alias for `init()`.
    pub fn new() -> Self {
        Self::init()
    }

    /// Ports `- (instancetype)initWithCoder:(NSCoder *)coder`.
    pub fn init_with_coder(_coder: &NsCoder) -> Self {
        Self::init_with_frame(NsRect::ZERO)
    }

    /// Ports `- (instancetype)initWithFrame:(NSRect)frameRect`.
    pub fn init_with_frame(frame_rect: NsRect) -> Self {
        let mut label = Self {
            frame: frame_rect,
            editable: true,
            selectable: true,
            bezeled: true,
            draws_background: true,
            string_value: String::new(),
            font: NsFont::default(),
        };
        label.setup();
        label
    }

    /// Ports `- (void)setup`.
    ///
    /// Configures `VLCNoResultsLabel` as a borderless, transparent, read-only
    /// "No results" label using `NSFont.VLClibrarySectionHeaderFont`.
    pub fn setup(&mut self) {
        self.editable = false;
        self.selectable = false;
        self.bezeled = false;
        self.draws_background = false;
        self.string_value = vlc_localized_string(NO_RESULTS_TEXT);
        self.font = NsFont::vlc_library_section_header_font();
    }

    pub const fn frame(&self) -> NsRect {
        self.frame
    }

    pub fn set_frame(&mut self, frame: NsRect) {
        self.frame = frame;
    }

    pub const fn is_editable(&self) -> bool {
        self.editable
    }

    pub fn set_editable(&mut self, editable: bool) {
        self.editable = editable;
    }

    pub const fn is_selectable(&self) -> bool {
        self.selectable
    }

    pub fn set_selectable(&mut self, selectable: bool) {
        self.selectable = selectable;
    }

    pub const fn is_bezeled(&self) -> bool {
        self.bezeled
    }

    pub fn set_bezeled(&mut self, bezeled: bool) {
        self.bezeled = bezeled;
    }

    pub const fn draws_background(&self) -> bool {
        self.draws_background
    }

    pub fn set_draws_background(&mut self, draws_background: bool) {
        self.draws_background = draws_background;
    }

    pub fn string_value(&self) -> &str {
        &self.string_value
    }

    pub fn set_string_value(&mut self, value: impl Into<String>) {
        self.string_value = value.into();
    }

    pub const fn font(&self) -> &NsFont {
        &self.font
    }

    pub fn set_font(&mut self, font: NsFont) {
        self.font = font;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_configures_expected_label_defaults() {
        let label = VlcNoResultsLabel::init();
        assert_eq!(label.frame(), NsRect::ZERO);
        assert!(!label.is_editable());
        assert!(!label.is_selectable());
        assert!(!label.is_bezeled());
        assert!(!label.draws_background());
        assert_eq!(label.string_value(), "No results");
        assert_eq!(
            label.font(),
            &NsFont::system_font_of_size(20.0, NsFontWeight::Bold)
        );
    }

    #[test]
    fn init_with_frame_preserves_geometry_and_runs_setup() {
        let frame = NsRect::new(12.0, 24.0, 240.0, 32.0);
        let label = VlcNoResultsLabel::init_with_frame(frame);
        assert_eq!(label.frame(), frame);
        assert!(!label.is_editable());
        assert!(!label.is_selectable());
        assert!(!label.is_bezeled());
        assert!(!label.draws_background());
        assert_eq!(label.string_value(), NO_RESULTS_TEXT);
        assert_eq!(label.font(), &NsFont::vlc_library_section_header_font());
    }

    #[test]
    fn init_with_coder_runs_setup() {
        let coder = NsCoder::new(true);
        let label = VlcNoResultsLabel::init_with_coder(&coder);
        assert_eq!(label, VlcNoResultsLabel::new());
    }

    #[test]
    fn setup_restores_defaults_after_mutation() {
        let mut label = VlcNoResultsLabel::default();
        label.set_editable(true);
        label.set_selectable(true);
        label.set_bezeled(true);
        label.set_draws_background(true);
        label.set_string_value("Custom");
        label.set_font(NsFont::system_font_of_size(12.0, NsFontWeight::Regular));

        label.setup();

        assert!(!label.is_editable());
        assert!(!label.is_selectable());
        assert!(!label.is_bezeled());
        assert!(!label.draws_background());
        assert_eq!(label.string_value(), "No results");
        assert_eq!(label.font(), &NsFont::vlc_library_section_header_font());
    }
}
