//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/NSFont+VLCAdditions.m`
//! (with declarations from `NSFont+VLCAdditions.h`).
//!
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//!
//! Upstream license: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! compatible with LGPL-2.1-or-later provenance in `videolan/vlc`.
//!
//! This module provides platform-independent, pure-Rust font descriptors matching
//! the `NSFont (VLCAdditions)` typography presets used by the macOS media library UI.

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Default AppKit `NSFont.systemFontSize` (13.0 pt on macOS).
pub const NS_SYSTEM_FONT_SIZE: f64 = 13.0;

/// Minimum macOS version at which `NSFontTextStyleCaption1` is preferred for item annotations.
pub const MACOS_11_0: MacOsVersion = MacOsVersion::new(11, 0, 0);

/// Semantic macOS version descriptor used to evaluate `@available(macOS 11.0, *)` branches.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct MacOsVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl MacOsVersion {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self { major, minor, patch }
    }

    pub const fn is_at_least(self, minimum: Self) -> bool {
        if self.major != minimum.major {
            return self.major > minimum.major;
        }
        if self.minor != minimum.minor {
            return self.minor > minimum.minor;
        }
        self.patch >= minimum.patch
    }
}

impl fmt::Display for MacOsVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Pure-Rust representation of AppKit `NSFontWeight`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub enum NSFontWeight {
    UltraLight,
    Thin,
    Light,
    #[default]
    Regular,
    Medium,
    Semibold,
    Bold,
    Heavy,
    Black,
}

impl NSFontWeight {
    /// Approximate AppKit normalized weight scalar in `[-0.8, 0.62]`.
    pub const fn appkit_weight(self) -> f64 {
        match self {
            Self::UltraLight => -0.80,
            Self::Thin => -0.60,
            Self::Light => -0.40,
            Self::Regular => 0.00,
            Self::Medium => 0.23,
            Self::Semibold => 0.30,
            Self::Bold => 0.40,
            Self::Heavy => 0.56,
            Self::Black => 0.62,
        }
    }

    /// Standard CSS/OpenType numeric weight (`100..=900`).
    pub const fn numeric_weight(self) -> u16 {
        match self {
            Self::UltraLight => 100,
            Self::Thin => 200,
            Self::Light => 300,
            Self::Regular => 400,
            Self::Medium => 500,
            Self::Semibold => 600,
            Self::Bold => 700,
            Self::Heavy => 800,
            Self::Black => 900,
        }
    }
}

impl fmt::Display for NSFontWeight {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::UltraLight => "UltraLight",
            Self::Thin => "Thin",
            Self::Light => "Light",
            Self::Regular => "Regular",
            Self::Medium => "Medium",
            Self::Semibold => "Semibold",
            Self::Bold => "Bold",
            Self::Heavy => "Heavy",
            Self::Black => "Black",
        };
        f.write_str(name)
    }
}

/// Pure-Rust representation of AppKit `NSFontTextStyle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NSFontTextStyle {
    LargeTitle,
    Title1,
    Title2,
    Title3,
    Headline,
    Subheadline,
    Body,
    Callout,
    Footnote,
    Caption1,
    Caption2,
}

impl NSFontTextStyle {
    /// Apple Human Interface Guidelines default macOS point size for this text style.
    pub const fn default_point_size(self) -> f64 {
        match self {
            Self::LargeTitle => 26.0,
            Self::Title1 => 22.0,
            Self::Title2 => 17.0,
            Self::Title3 => 15.0,
            Self::Headline => 13.0,
            Self::Subheadline => 11.0,
            Self::Body => 13.0,
            Self::Callout => 12.0,
            Self::Footnote => 10.0,
            Self::Caption1 => 10.0,
            Self::Caption2 => 10.0,
        }
    }

    /// Default AppKit weight associated with this text style.
    pub const fn default_weight(self) -> NSFontWeight {
        match self {
            Self::Headline => NSFontWeight::Bold,
            _ => NSFontWeight::Regular,
        }
    }

    /// Symbolic AppKit constant name.
    pub const fn symbol_name(self) -> &'static str {
        match self {
            Self::LargeTitle => "NSFontTextStyleLargeTitle",
            Self::Title1 => "NSFontTextStyleTitle1",
            Self::Title2 => "NSFontTextStyleTitle2",
            Self::Title3 => "NSFontTextStyleTitle3",
            Self::Headline => "NSFontTextStyleHeadline",
            Self::Subheadline => "NSFontTextStyleSubheadline",
            Self::Body => "NSFontTextStyleBody",
            Self::Callout => "NSFontTextStyleCallout",
            Self::Footnote => "NSFontTextStyleFootnote",
            Self::Caption1 => "NSFontTextStyleCaption1",
            Self::Caption2 => "NSFontTextStyleCaption2",
        }
    }
}

/// Enumerated typography roles exposed by `NSFont (VLCAdditions)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLibraryFontRole {
    PageTitle,
    SectionHeader,
    SubsectionHeader,
    SubsectionSubheader,
    ItemAnnotation,
    CompactSectionHeader,
    CompactSubsectionSubheader,
    SmallSubsectionSubheader,
}

/// Pure-Rust descriptor modeling an AppKit `NSFont` instance.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct NSFont {
    pub point_size: f64,
    pub weight: NSFontWeight,
    pub text_style: Option<NSFontTextStyle>,
    pub is_system_font: bool,
}

impl NSFont {
    /// Equivalent to `[NSFont systemFontOfSize:size weight:weight]`.
    pub const fn system_font_of_size(point_size: f64, weight: NSFontWeight) -> Self {
        Self {
            point_size,
            weight,
            text_style: None,
            is_system_font: true,
        }
    }

    /// Equivalent to `[NSFont preferredFontForTextStyle:style options:@{}]`.
    pub const fn preferred_font_for_text_style(style: NSFontTextStyle) -> Self {
        Self {
            point_size: style.default_point_size(),
            weight: style.default_weight(),
            text_style: Some(style),
            is_system_font: true,
        }
    }

    /// Equivalent to `NSFont.systemFontSize`.
    pub const fn system_font_size() -> f64 {
        NS_SYSTEM_FONT_SIZE
    }

    /// Resolves any `VlcLibraryFontRole` using the default modern macOS target (`>= 11.0`).
    pub const fn for_library_role(role: VlcLibraryFontRole) -> Self {
        match role {
            VlcLibraryFontRole::PageTitle => Self::vlc_library_page_title_font(),
            VlcLibraryFontRole::SectionHeader => Self::vlc_library_section_header_font(),
            VlcLibraryFontRole::SubsectionHeader => Self::vlc_library_subsection_header_font(),
            VlcLibraryFontRole::SubsectionSubheader => Self::vlc_library_subsection_subheader_font(),
            VlcLibraryFontRole::ItemAnnotation => Self::vlc_library_item_annotation_font(),
            VlcLibraryFontRole::CompactSectionHeader => Self::vlc_library_compact_section_header_font(),
            VlcLibraryFontRole::CompactSubsectionSubheader => {
                Self::vlc_library_compact_subsection_subheader_font()
            }
            VlcLibraryFontRole::SmallSubsectionSubheader => {
                Self::vlc_library_small_subsection_subheader_font()
            }
        }
    }

    /// `+ (NSFont *)VLCLibraryPageTitleFont` -> system font 24.0 pt, bold.
    pub const fn vlc_library_page_title_font() -> Self {
        Self::system_font_of_size(24.0, NSFontWeight::Bold)
    }

    /// `+ (NSFont *)VLClibrarySectionHeaderFont` -> system font 20.0 pt, bold.
    pub const fn vlc_library_section_header_font() -> Self {
        Self::system_font_of_size(20.0, NSFontWeight::Bold)
    }

    /// `+ (NSFont *)VLCLibrarySubsectionHeaderFont` -> system font 17.0 pt, semibold.
    pub const fn vlc_library_subsection_header_font() -> Self {
        Self::system_font_of_size(17.0, NSFontWeight::Semibold)
    }

    /// `+ (NSFont *)VLCLibrarySubsectionSubheaderFont` -> system font 15.0 pt, medium.
    pub const fn vlc_library_subsection_subheader_font() -> Self {
        Self::system_font_of_size(15.0, NSFontWeight::Medium)
    }

    /// `+ (NSFont *)VLCLibraryItemAnnotationFont` on macOS >= 11.0 (`NSFontTextStyleCaption1`).
    pub const fn vlc_library_item_annotation_font() -> Self {
        Self::vlc_library_item_annotation_font_for_macos(MACOS_11_0)
    }

    /// `+ (NSFont *)VLCLibraryItemAnnotationFont` parameterized by macOS deployment/runtime version.
    ///
    /// On macOS 11.0+, returns `preferredFontForTextStyle(NSFontTextStyle::Caption1)`.
    /// On earlier macOS versions, falls back to system font 10.0 pt, regular.
    pub const fn vlc_library_item_annotation_font_for_macos(version: MacOsVersion) -> Self {
        if version.is_at_least(MACOS_11_0) {
            Self::preferred_font_for_text_style(NSFontTextStyle::Caption1)
        } else {
            Self::system_font_of_size(10.0, NSFontWeight::Regular)
        }
    }

    /// `+ (NSFont *)VLCLibraryCompactSectionHeaderFont` -> system font 18.0 pt, bold.
    pub const fn vlc_library_compact_section_header_font() -> Self {
        Self::system_font_of_size(18.0, NSFontWeight::Bold)
    }

    /// `+ (NSFont *)VLCLibraryCompactSubsectionSubheaderFont` -> system font `systemFontSize`, medium.
    pub const fn vlc_library_compact_subsection_subheader_font() -> Self {
        Self::system_font_of_size(Self::system_font_size(), NSFontWeight::Medium)
    }

    /// `+ (NSFont *)VLCLibrarySmallSubsectionSubheaderFont` -> system font 12.0 pt, medium.
    pub const fn vlc_library_small_subsection_subheader_font() -> Self {
        Self::system_font_of_size(12.0, NSFontWeight::Medium)
    }

    /// Exact Objective-C selector alias for `+VLCLibraryPageTitleFont`.
    #[allow(non_snake_case)]
    pub const fn VLCLibraryPageTitleFont() -> Self {
        Self::vlc_library_page_title_font()
    }

    /// Exact Objective-C selector alias for `+VLClibrarySectionHeaderFont` (preserving upstream casing).
    #[allow(non_snake_case)]
    pub const fn VLClibrarySectionHeaderFont() -> Self {
        Self::vlc_library_section_header_font()
    }

    /// Exact Objective-C selector alias for `+VLCLibrarySubsectionHeaderFont`.
    #[allow(non_snake_case)]
    pub const fn VLCLibrarySubsectionHeaderFont() -> Self {
        Self::vlc_library_subsection_header_font()
    }

    /// Exact Objective-C selector alias for `+VLCLibrarySubsectionSubheaderFont`.
    #[allow(non_snake_case)]
    pub const fn VLCLibrarySubsectionSubheaderFont() -> Self {
        Self::vlc_library_subsection_subheader_font()
    }

    /// Exact Objective-C selector alias for `+VLCLibraryItemAnnotationFont`.
    #[allow(non_snake_case)]
    pub const fn VLCLibraryItemAnnotationFont() -> Self {
        Self::vlc_library_item_annotation_font()
    }

    /// Exact Objective-C selector alias for `+VLCLibraryCompactSectionHeaderFont`.
    #[allow(non_snake_case)]
    pub const fn VLCLibraryCompactSectionHeaderFont() -> Self {
        Self::vlc_library_compact_section_header_font()
    }

    /// Exact Objective-C selector alias for `+VLCLibraryCompactSubsectionSubheaderFont`.
    #[allow(non_snake_case)]
    pub const fn VLCLibraryCompactSubsectionSubheaderFont() -> Self {
        Self::vlc_library_compact_subsection_subheader_font()
    }

    /// Exact Objective-C selector alias for `+VLCLibrarySmallSubsectionSubheaderFont`.
    #[allow(non_snake_case)]
    pub const fn VLCLibrarySmallSubsectionSubheaderFont() -> Self {
        Self::vlc_library_small_subsection_subheader_font()
    }
}

/// Trait mirror of the Objective-C `@interface NSFont (VLCAdditions)` category.
pub trait VLCAdditions {
    fn page_title_font() -> Self;
    fn section_header_font() -> Self;
    fn subsection_header_font() -> Self;
    fn subsection_subheader_font() -> Self;
    fn item_annotation_font() -> Self;
    fn compact_section_header_font() -> Self;
    fn compact_subsection_subheader_font() -> Self;
    fn small_subsection_subheader_font() -> Self;
}

impl VLCAdditions for NSFont {
    fn page_title_font() -> Self {
        Self::vlc_library_page_title_font()
    }

    fn section_header_font() -> Self {
        Self::vlc_library_section_header_font()
    }

    fn subsection_header_font() -> Self {
        Self::vlc_library_subsection_header_font()
    }

    fn subsection_subheader_font() -> Self {
        Self::vlc_library_subsection_subheader_font()
    }

    fn item_annotation_font() -> Self {
        Self::vlc_library_item_annotation_font()
    }

    fn compact_section_header_font() -> Self {
        Self::vlc_library_compact_section_header_font()
    }

    fn compact_subsection_subheader_font() -> Self {
        Self::vlc_library_compact_subsection_subheader_font()
    }

    fn small_subsection_subheader_font() -> Self {
        Self::vlc_library_small_subsection_subheader_font()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_heading_fonts_match_upstream_sizes_and_weights() {
        let page_title = NSFont::VLCLibraryPageTitleFont();
        assert_eq!(page_title.point_size, 24.0);
        assert_eq!(page_title.weight, NSFontWeight::Bold);
        assert!(page_title.is_system_font);

        let section = NSFont::VLClibrarySectionHeaderFont();
        assert_eq!(section.point_size, 20.0);
        assert_eq!(section.weight, NSFontWeight::Bold);

        let subsection = NSFont::VLCLibrarySubsectionHeaderFont();
        assert_eq!(subsection.point_size, 17.0);
        assert_eq!(subsection.weight, NSFontWeight::Semibold);

        let subheader = NSFont::VLCLibrarySubsectionSubheaderFont();
        assert_eq!(subheader.point_size, 15.0);
        assert_eq!(subheader.weight, NSFontWeight::Medium);
    }

    #[test]
    fn compact_and_small_fonts_match_upstream_definitions() {
        let compact_header = NSFont::VLCLibraryCompactSectionHeaderFont();
        assert_eq!(compact_header.point_size, 18.0);
        assert_eq!(compact_header.weight, NSFontWeight::Bold);

        let compact_subheader = NSFont::VLCLibraryCompactSubsectionSubheaderFont();
        assert_eq!(compact_subheader.point_size, NSFont::system_font_size());
        assert_eq!(compact_subheader.weight, NSFontWeight::Medium);

        let small_subheader = NSFont::VLCLibrarySmallSubsectionSubheaderFont();
        assert_eq!(small_subheader.point_size, 12.0);
        assert_eq!(small_subheader.weight, NSFontWeight::Medium);
    }

    #[test]
    fn item_annotation_font_respects_macos_availability_branch() {
        let modern = NSFont::vlc_library_item_annotation_font_for_macos(MacOsVersion::new(11, 0, 0));
        assert_eq!(modern.text_style, Some(NSFontTextStyle::Caption1));
        assert_eq!(modern.weight, NSFontWeight::Regular);
        assert_eq!(modern, NSFont::VLCLibraryItemAnnotationFont());

        let legacy = NSFont::vlc_library_item_annotation_font_for_macos(MacOsVersion::new(10, 15, 7));
        assert_eq!(legacy.text_style, None);
        assert_eq!(legacy.point_size, 10.0);
        assert_eq!(legacy.weight, NSFontWeight::Regular);
    }

    #[test]
    fn role_lookup_and_trait_methods_are_consistent() {
        assert_eq!(
            NSFont::for_library_role(VlcLibraryFontRole::PageTitle),
            <NSFont as VLCAdditions>::page_title_font()
        );
        assert_eq!(
            NSFont::for_library_role(VlcLibraryFontRole::CompactSectionHeader),
            <NSFont as VLCAdditions>::compact_section_header_font()
        );
        assert_eq!(NSFontWeight::Bold.numeric_weight(), 700);
        assert_eq!(NSFontTextStyle::Caption1.symbol_name(), "NSFontTextStyleCaption1");
    }
}
