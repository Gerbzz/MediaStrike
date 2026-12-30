//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/extensions/NSFont+VLCAdditions.h`
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/extensions/NSFont+VLCAdditions.h`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GPL-2.0-or-later (compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Declares the `NSFont (VLCAdditions)` category exposing standardized
//! typography class properties for the macOS media library UI.

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Default AppKit `NSFont.systemFontSize` in points.
pub const NS_FONT_SYSTEM_FONT_SIZE: f64 = 13.0;

/// Standard AppKit text style identifier for `NSFontTextStyleCaption1`.
pub const NS_FONT_TEXT_STYLE_CAPTION1: &str = "NSFontTextStyleCaption1";

/// Point size for `VLCLibraryPageTitleFont`.
pub const VLC_LIBRARY_PAGE_TITLE_FONT_SIZE: f64 = 24.0;

/// Point size for `VLClibrarySectionHeaderFont`.
pub const VLC_LIBRARY_SECTION_HEADER_FONT_SIZE: f64 = 20.0;

/// Point size for `VLCLibrarySubsectionHeaderFont`.
pub const VLC_LIBRARY_SUBSECTION_HEADER_FONT_SIZE: f64 = 17.0;

/// Point size for `VLCLibrarySubsectionSubheaderFont`.
pub const VLC_LIBRARY_SUBSECTION_SUBHEADER_FONT_SIZE: f64 = 15.0;

/// Point size for `VLCLibraryCompactSectionHeaderFont`.
pub const VLC_LIBRARY_COMPACT_SECTION_HEADER_FONT_SIZE: f64 = 18.0;

/// Point size for `VLCLibraryCompactSubsectionSubheaderFont` (`NSFont.systemFontSize`).
pub const VLC_LIBRARY_COMPACT_SUBSECTION_SUBHEADER_FONT_SIZE: f64 = NS_FONT_SYSTEM_FONT_SIZE;

/// Point size for `VLCLibrarySmallSubsectionSubheaderFont`.
pub const VLC_LIBRARY_SMALL_SUBSECTION_SUBHEADER_FONT_SIZE: f64 = 12.0;

/// Fallback point size for `VLCLibraryItemAnnotationFont` prior to macOS 11.0.
pub const VLC_LIBRARY_ITEM_ANNOTATION_FONT_SIZE: f64 = 10.0;

/// AppKit font weight scale (`NSFontWeight`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub enum NsFontWeight {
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

impl NsFontWeight {
    /// Returns the numeric AppKit `NSFontWeight` value in `[-0.8, 0.62]`.
    pub const fn as_f64(self) -> f64 {
        match self {
            Self::UltraLight => -0.8,
            Self::Thin => -0.6,
            Self::Light => -0.4,
            Self::Regular => 0.0,
            Self::Medium => 0.23,
            Self::Semibold => 0.3,
            Self::Bold => 0.4,
            Self::Heavy => 0.56,
            Self::Black => 0.62,
        }
    }
}

impl fmt::Display for NsFontWeight {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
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
        f.write_str(label)
    }
}

/// Enumerates all class properties declared on `@interface NSFont (VLCAdditions)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLibraryFontRole {
    PageTitle,
    SectionHeader,
    SubsectionHeader,
    SubsectionSubheader,
    CompactSectionHeader,
    CompactSubsectionSubheader,
    SmallSubsectionSubheader,
    ItemAnnotation,
}

impl VlcLibraryFontRole {
    /// All roles in upstream header declaration order.
    pub const ALL: [Self; 8] = [
        Self::PageTitle,
        Self::SectionHeader,
        Self::SubsectionHeader,
        Self::SubsectionSubheader,
        Self::CompactSectionHeader,
        Self::CompactSubsectionSubheader,
        Self::SmallSubsectionSubheader,
        Self::ItemAnnotation,
    ];

    /// Exact Objective-C property name declared in `NSFont+VLCAdditions.h`.
    pub const fn objc_property_name(self) -> &'static str {
        match self {
            Self::PageTitle => "VLCLibraryPageTitleFont",
            Self::SectionHeader => "VLClibrarySectionHeaderFont",
            Self::SubsectionHeader => "VLCLibrarySubsectionHeaderFont",
            Self::SubsectionSubheader => "VLCLibrarySubsectionSubheaderFont",
            Self::CompactSectionHeader => "VLCLibraryCompactSectionHeaderFont",
            Self::CompactSubsectionSubheader => "VLCLibraryCompactSubsectionSubheaderFont",
            Self::SmallSubsectionSubheader => "VLCLibrarySmallSubsectionSubheaderFont",
            Self::ItemAnnotation => "VLCLibraryItemAnnotationFont",
        }
    }

    /// Resolves the corresponding [`NsFont`] specification for this role.
    pub const fn font(self) -> NsFont {
        match self {
            Self::PageTitle => NsFont::vlc_library_page_title_font(),
            Self::SectionHeader => NsFont::vlc_library_section_header_font(),
            Self::SubsectionHeader => NsFont::vlc_library_subsection_header_font(),
            Self::SubsectionSubheader => NsFont::vlc_library_subsection_subheader_font(),
            Self::CompactSectionHeader => NsFont::vlc_library_compact_section_header_font(),
            Self::CompactSubsectionSubheader => {
                NsFont::vlc_library_compact_subsection_subheader_font()
            }
            Self::SmallSubsectionSubheader => {
                NsFont::vlc_library_small_subsection_subheader_font()
            }
            Self::ItemAnnotation => NsFont::vlc_library_item_annotation_font(),
        }
    }
}

/// Pure-Rust descriptor modeling an AppKit `NSFont` instance for VLC's macOS UI.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct NsFont {
    point_size: f64,
    weight: NsFontWeight,
    text_style: Option<&'static str>,
}

impl Default for NsFont {
    fn default() -> Self {
        Self::system_font_of_size(NS_FONT_SYSTEM_FONT_SIZE, NsFontWeight::Regular)
    }
}

impl NsFont {
    /// Mirrors `+[NSFont systemFontOfSize:weight:]`.
    pub const fn system_font_of_size(point_size: f64, weight: NsFontWeight) -> Self {
        Self {
            point_size,
            weight,
            text_style: None,
        }
    }

    /// Mirrors `+[NSFont preferredFontForTextStyle:options:]` with explicit fallback metrics.
    pub const fn preferred_font_for_text_style(
        text_style: &'static str,
        point_size: f64,
        weight: NsFontWeight,
    ) -> Self {
        Self {
            point_size,
            weight,
            text_style: Some(text_style),
        }
    }

    /// Returns the font size in points.
    pub const fn point_size(self) -> f64 {
        self.point_size
    }

    /// Returns the font weight.
    pub const fn weight(self) -> NsFontWeight {
        self.weight
    }

    /// Returns the semantic AppKit `NSFontTextStyle`, if any.
    pub const fn text_style(self) -> Option<&'static str> {
        self.text_style
    }

    /// Resolves a font from a [`VlcLibraryFontRole`].
    pub const fn for_library_role(role: VlcLibraryFontRole) -> Self {
        role.font()
    }

    /// Mirrors `@property (class, readonly) NSFont *VLCLibraryPageTitleFont`.
    pub const fn vlc_library_page_title_font() -> Self {
        Self::system_font_of_size(VLC_LIBRARY_PAGE_TITLE_FONT_SIZE, NsFontWeight::Bold)
    }

    /// Mirrors `@property (class, readonly) NSFont *VLClibrarySectionHeaderFont`.
    pub const fn vlc_library_section_header_font() -> Self {
        Self::system_font_of_size(VLC_LIBRARY_SECTION_HEADER_FONT_SIZE, NsFontWeight::Bold)
    }

    /// Mirrors `@property (class, readonly) NSFont *VLCLibrarySubsectionHeaderFont`.
    pub const fn vlc_library_subsection_header_font() -> Self {
        Self::system_font_of_size(
            VLC_LIBRARY_SUBSECTION_HEADER_FONT_SIZE,
            NsFontWeight::Semibold,
        )
    }

    /// Mirrors `@property (class, readonly) NSFont *VLCLibrarySubsectionSubheaderFont`.
    pub const fn vlc_library_subsection_subheader_font() -> Self {
        Self::system_font_of_size(
            VLC_LIBRARY_SUBSECTION_SUBHEADER_FONT_SIZE,
            NsFontWeight::Medium,
        )
    }

    /// Mirrors `@property (class, readonly) NSFont *VLCLibraryCompactSectionHeaderFont`.
    pub const fn vlc_library_compact_section_header_font() -> Self {
        Self::system_font_of_size(
            VLC_LIBRARY_COMPACT_SECTION_HEADER_FONT_SIZE,
            NsFontWeight::Bold,
        )
    }

    /// Mirrors `@property (class, readonly) NSFont *VLCLibraryCompactSubsectionSubheaderFont`.
    pub const fn vlc_library_compact_subsection_subheader_font() -> Self {
        Self::system_font_of_size(
            VLC_LIBRARY_COMPACT_SUBSECTION_SUBHEADER_FONT_SIZE,
            NsFontWeight::Medium,
        )
    }

    /// Mirrors `@property (class, readonly) NSFont *VLCLibrarySmallSubsectionSubheaderFont`.
    pub const fn vlc_library_small_subsection_subheader_font() -> Self {
        Self::system_font_of_size(
            VLC_LIBRARY_SMALL_SUBSECTION_SUBHEADER_FONT_SIZE,
            NsFontWeight::Medium,
        )
    }

    /// Mirrors `@property (class, readonly) NSFont *VLCLibraryItemAnnotationFont`.
    pub const fn vlc_library_item_annotation_font() -> Self {
        Self::preferred_font_for_text_style(
            NS_FONT_TEXT_STYLE_CAPTION1,
            VLC_LIBRARY_ITEM_ANNOTATION_FONT_SIZE,
            NsFontWeight::Regular,
        )
    }
}

/// Rust trait interface mirroring `@interface NSFont (VLCAdditions)`.
///
/// Upstream Objective-C declaration:
/// ```objc
/// @interface NSFont (VLCAdditions)
/// @property (class, readonly) NSFont *VLCLibraryPageTitleFont;
/// @property (class, readonly) NSFont *VLClibrarySectionHeaderFont;
/// @property (class, readonly) NSFont *VLCLibrarySubsectionHeaderFont;
/// @property (class, readonly) NSFont *VLCLibrarySubsectionSubheaderFont;
/// @property (class, readonly) NSFont *VLCLibraryCompactSectionHeaderFont;
/// @property (class, readonly) NSFont *VLCLibraryCompactSubsectionSubheaderFont;
/// @property (class, readonly) NSFont *VLCLibrarySmallSubsectionSubheaderFont;
/// @property (class, readonly) NSFont *VLCLibraryItemAnnotationFont;
/// @end
/// ```
pub trait NsFontVlcAdditions: Sized {
    /// Returns the page title font (`VLCLibraryPageTitleFont`).
    fn vlc_library_page_title_font() -> Self;
    /// Returns the section header font (`VLClibrarySectionHeaderFont`).
    fn vlc_library_section_header_font() -> Self;
    /// Returns the subsection header font (`VLCLibrarySubsectionHeaderFont`).
    fn vlc_library_subsection_header_font() -> Self;
    /// Returns the subsection subheader font (`VLCLibrarySubsectionSubheaderFont`).
    fn vlc_library_subsection_subheader_font() -> Self;
    /// Returns the compact section header font (`VLCLibraryCompactSectionHeaderFont`).
    fn vlc_library_compact_section_header_font() -> Self;
    /// Returns the compact subsection subheader font (`VLCLibraryCompactSubsectionSubheaderFont`).
    fn vlc_library_compact_subsection_subheader_font() -> Self;
    /// Returns the small subsection subheader font (`VLCLibrarySmallSubsectionSubheaderFont`).
    fn vlc_library_small_subsection_subheader_font() -> Self;
    /// Returns the item annotation font (`VLCLibraryItemAnnotationFont`).
    fn vlc_library_item_annotation_font() -> Self;
}

impl NsFontVlcAdditions for NsFont {
    fn vlc_library_page_title_font() -> Self {
        Self::vlc_library_page_title_font()
    }

    fn vlc_library_section_header_font() -> Self {
        Self::vlc_library_section_header_font()
    }

    fn vlc_library_subsection_header_font() -> Self {
        Self::vlc_library_subsection_header_font()
    }

    fn vlc_library_subsection_subheader_font() -> Self {
        Self::vlc_library_subsection_subheader_font()
    }

    fn vlc_library_compact_section_header_font() -> Self {
        Self::vlc_library_compact_section_header_font()
    }

    fn vlc_library_compact_subsection_subheader_font() -> Self {
        Self::vlc_library_compact_subsection_subheader_font()
    }

    fn vlc_library_small_subsection_subheader_font() -> Self {
        Self::vlc_library_small_subsection_subheader_font()
    }

    fn vlc_library_item_annotation_font() -> Self {
        Self::vlc_library_item_annotation_font()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_font_sizes_and_weights_match_upstream() {
        let page = <NsFont as NsFontVlcAdditions>::vlc_library_page_title_font();
        assert_eq!(page.point_size(), 24.0);
        assert_eq!(page.weight(), NsFontWeight::Bold);
        assert_eq!(page.text_style(), None);

        let section = <NsFont as NsFontVlcAdditions>::vlc_library_section_header_font();
        assert_eq!(section.point_size(), 20.0);
        assert_eq!(section.weight(), NsFontWeight::Bold);

        let sub = <NsFont as NsFontVlcAdditions>::vlc_library_subsection_header_font();
        assert_eq!(sub.point_size(), 17.0);
        assert_eq!(sub.weight(), NsFontWeight::Semibold);

        let sub_sub = <NsFont as NsFontVlcAdditions>::vlc_library_subsection_subheader_font();
        assert_eq!(sub_sub.point_size(), 15.0);
        assert_eq!(sub_sub.weight(), NsFontWeight::Medium);

        let compact_sec =
            <NsFont as NsFontVlcAdditions>::vlc_library_compact_section_header_font();
        assert_eq!(compact_sec.point_size(), 18.0);
        assert_eq!(compact_sec.weight(), NsFontWeight::Bold);

        let compact_sub =
            <NsFont as NsFontVlcAdditions>::vlc_library_compact_subsection_subheader_font();
        assert_eq!(compact_sub.point_size(), NS_FONT_SYSTEM_FONT_SIZE);
        assert_eq!(compact_sub.weight(), NsFontWeight::Medium);

        let small_sub =
            <NsFont as NsFontVlcAdditions>::vlc_library_small_subsection_subheader_font();
        assert_eq!(small_sub.point_size(), 12.0);
        assert_eq!(small_sub.weight(), NsFontWeight::Medium);

        let annotation = <NsFont as NsFontVlcAdditions>::vlc_library_item_annotation_font();
        assert_eq!(annotation.point_size(), 10.0);
        assert_eq!(annotation.weight(), NsFontWeight::Regular);
        assert_eq!(annotation.text_style(), Some(NS_FONT_TEXT_STYLE_CAPTION1));
    }

    #[test]
    fn roles_preserve_upstream_property_names_and_hierarchy() {
        assert_eq!(
            VlcLibraryFontRole::SectionHeader.objc_property_name(),
            "VLClibrarySectionHeaderFont"
        );
        assert_eq!(VlcLibraryFontRole::ALL.len(), 8);

        for role in VlcLibraryFontRole::ALL {
            assert_eq!(NsFont::for_library_role(role), role.font());
        }

        assert!(
            NsFont::vlc_library_page_title_font().point_size()
                > NsFont::vlc_library_section_header_font().point_size()
        );
        assert!(
            NsFont::vlc_library_section_header_font().point_size()
                > NsFont::vlc_library_compact_section_header_font().point_size()
        );
        assert!(
            NsFont::vlc_library_compact_section_header_font().point_size()
                > NsFont::vlc_library_subsection_header_font().point_size()
        );
        assert!(
            NsFont::vlc_library_subsection_header_font().point_size()
                > NsFont::vlc_library_subsection_subheader_font().point_size()
        );
        assert!(
            NsFont::vlc_library_subsection_subheader_font().point_size()
                > NsFont::vlc_library_compact_subsection_subheader_font().point_size()
        );
        assert!(
            NsFont::vlc_library_compact_subsection_subheader_font().point_size()
                > NsFont::vlc_library_small_subsection_subheader_font().point_size()
        );
        assert!(
            NsFont::vlc_library_small_subsection_subheader_font().point_size()
                > NsFont::vlc_library_item_annotation_font().point_size()
        );
    }

    #[test]
    fn font_weight_ordering_and_defaults_are_consistent() {
        assert!(NsFontWeight::Regular < NsFontWeight::Medium);
        assert!(NsFontWeight::Medium < NsFontWeight::Semibold);
        assert!(NsFontWeight::Semibold < NsFontWeight::Bold);
        assert!(NsFontWeight::Regular.as_f64() < NsFontWeight::Bold.as_f64());
        assert_eq!(NsFontWeight::default(), NsFontWeight::Regular);
        assert_eq!(NsFontWeight::Semibold.to_string(), "Semibold");

        let default_font = NsFont::default();
        assert_eq!(default_font.point_size(), NS_FONT_SYSTEM_FONT_SIZE);
        assert_eq!(default_font.weight(), NsFontWeight::Regular);
        assert_eq!(default_font.text_style(), None);
    }
}
