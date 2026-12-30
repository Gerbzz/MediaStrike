//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/extensions/NSAppearance+VLCAdditions.h`
//!
//! Upstream copyright & license:
//! Copyright (C) 2026 VLC authors and VideoLAN (Author: Serhii Bykov).
//! Licensed under the GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//! compatible with VLC's LGPL-2.1-or-later / GPL-2.0-or-later licensing.

#[allow(unused_imports)]
use crate::prelude::*;

/// Standard AppKit `NSAppearanceName` identifier for the light Aqua appearance.
pub const NS_APPEARANCE_NAME_AQUA: &str = "NSAppearanceNameAqua";

/// Standard AppKit `NSAppearanceName` identifier for the dark Aqua appearance (macOS 10.14+).
pub const NS_APPEARANCE_NAME_DARK_AQUA: &str = "NSAppearanceNameDarkAqua";

/// Standard AppKit `NSAppearanceName` identifier for the vibrant light appearance.
pub const NS_APPEARANCE_NAME_VIBRANT_LIGHT: &str = "NSAppearanceNameVibrantLight";

/// Standard AppKit `NSAppearanceName` identifier for the vibrant dark appearance.
pub const NS_APPEARANCE_NAME_VIBRANT_DARK: &str = "NSAppearanceNameVibrantDark";

/// Rust trait interface mirroring `@interface NSAppearance (VLCAdditions)`.
///
/// Upstream Objective-C declaration:
/// ```objc
/// @interface NSAppearance (VLCAdditions)
/// @property (readonly) BOOL shouldShowDarkAppearance;
/// @end
/// ```
pub trait NsAppearanceVlcAdditions {
    /// Returns `true` when the appearance represents a dark mode style
    /// (`shouldShowDarkAppearance`).
    fn should_show_dark_appearance(&self) -> bool;
}

/// Pure-Rust representation of AppKit's `NSAppearance` descriptor for
/// cross-platform interface state modeling.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NsAppearance {
    name: String,
}

impl Default for NsAppearance {
    fn default() -> Self {
        Self::aqua()
    }
}

impl NsAppearance {
    /// Creates an appearance descriptor from an `NSAppearanceName` string.
    pub fn named(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }

    /// Creates a standard light Aqua appearance (`NSAppearanceNameAqua`).
    pub fn aqua() -> Self {
        Self::named(NS_APPEARANCE_NAME_AQUA)
    }

    /// Creates a dark Aqua appearance (`NSAppearanceNameDarkAqua`).
    pub fn dark_aqua() -> Self {
        Self::named(NS_APPEARANCE_NAME_DARK_AQUA)
    }

    /// Creates a vibrant light appearance (`NSAppearanceNameVibrantLight`).
    pub fn vibrant_light() -> Self {
        Self::named(NS_APPEARANCE_NAME_VIBRANT_LIGHT)
    }

    /// Creates a vibrant dark appearance (`NSAppearanceNameVibrantDark`).
    pub fn vibrant_dark() -> Self {
        Self::named(NS_APPEARANCE_NAME_VIBRANT_DARK)
    }

    /// Returns the underlying `NSAppearanceName` identifier.
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl NsAppearanceVlcAdditions for NsAppearance {
    fn should_show_dark_appearance(&self) -> bool {
        matches!(
            self.name.as_str(),
            NS_APPEARANCE_NAME_DARK_AQUA | NS_APPEARANCE_NAME_VIBRANT_DARK
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_appearances_report_true() {
        assert!(NsAppearance::dark_aqua().should_show_dark_appearance());
        assert!(NsAppearance::vibrant_dark().should_show_dark_appearance());
    }

    #[test]
    fn light_and_unknown_appearances_report_false() {
        assert!(!NsAppearance::default().should_show_dark_appearance());
        assert!(!NsAppearance::aqua().should_show_dark_appearance());
        assert!(!NsAppearance::vibrant_light().should_show_dark_appearance());
        assert!(!NsAppearance::named("CustomAppearance").should_show_dark_appearance());
    }

    #[test]
    fn trait_object_dispatch_preserves_behavior() {
        let dark = NsAppearance::dark_aqua();
        let light = NsAppearance::aqua();
        let items: [&dyn NsAppearanceVlcAdditions; 2] = [&dark, &light];
        assert!(items[0].should_show_dark_appearance());
        assert!(!items[1].should_show_dark_appearance());
        assert_eq!(dark.name(), NS_APPEARANCE_NAME_DARK_AQUA);
    }
}
