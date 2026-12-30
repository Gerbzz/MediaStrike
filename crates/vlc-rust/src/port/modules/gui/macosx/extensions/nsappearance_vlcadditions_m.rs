//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/NSAppearance+VLCAdditions.m`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/extensions/NSAppearance+VLCAdditions.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Serhii Bykov <esphynox@gmail.com>
//! - License: GPL-2.0-or-later (compatible with upstream VLC GPL-2.0-or-later / LGPL-2.1-or-later)
//!
//! Provides the `NSAppearance (VLCAdditions)` extension determining whether an
//! appearance name corresponds to macOS Dark Mode (`NSAppearanceNameDarkAqua` or
//! `NSAppearanceNameVibrantDark`) on macOS 10.14+.

#[allow(unused_imports)]
use crate::prelude::*;

/// Standard AppKit light appearance name (`NSAppearanceNameAqua`).
pub const NS_APPEARANCE_NAME_AQUA: &str = "NSAppearanceNameAqua";

/// Standard AppKit dark appearance name introduced in macOS 10.14 (`NSAppearanceNameDarkAqua`).
pub const NS_APPEARANCE_NAME_DARK_AQUA: &str = "NSAppearanceNameDarkAqua";

/// Standard AppKit vibrant light appearance name (`NSAppearanceNameVibrantLight`).
pub const NS_APPEARANCE_NAME_VIBRANT_LIGHT: &str = "NSAppearanceNameVibrantLight";

/// Standard AppKit vibrant dark appearance name (`NSAppearanceNameVibrantDark`).
pub const NS_APPEARANCE_NAME_VIBRANT_DARK: &str = "NSAppearanceNameVibrantDark";

/// Minimum macOS version required for `NSAppearanceNameDarkAqua` (`@available(macOS 10.14, *)`).
pub const MACOS_10_14: MacOsVersion = MacOsVersion::new(10, 14, 0);

/// Semantic macOS version used to evaluate `@available(macOS 10.14, *)` guards.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct MacOsVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl MacOsVersion {
    /// Constructs a [`MacOsVersion`] from `(major, minor, patch)` components.
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self { major, minor, patch }
    }

    /// Returns `true` if `self` is greater than or equal to `minimum`.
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

impl Default for MacOsVersion {
    fn default() -> Self {
        MACOS_10_14
    }
}

/// Pure-Rust representation of AppKit's `NSAppearance` relevant to `VLCAdditions`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct NsAppearance {
    name: String,
}

impl NsAppearance {
    /// Creates an [`NsAppearance`] with the given `NSAppearanceName`.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }

    /// Returns the appearance name (`self.name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns `true` if this appearance should render dark UI on macOS 10.14+.
    ///
    /// Mirrors `-[NSAppearance(VLCAdditions) shouldShowDarkAppearance]`.
    pub fn should_show_dark_appearance(&self) -> bool {
        should_show_dark_appearance(&self.name, MACOS_10_14)
    }

    /// Returns `true` if this appearance should render dark UI on the given `os_version`.
    ///
    /// Mirrors the `@available(macOS 10.14, *)` guard in
    /// `-[NSAppearance(VLCAdditions) shouldShowDarkAppearance]`.
    pub fn should_show_dark_appearance_for_os(&self, os_version: MacOsVersion) -> bool {
        should_show_dark_appearance(&self.name, os_version)
    }
}

/// Trait modeling Objective-C category `NSAppearance (VLCAdditions)`.
pub trait NsAppearanceVlcAdditions {
    /// Returns `true` when the receiver represents a dark appearance.
    fn should_show_dark_appearance(&self) -> bool;

    /// Returns `true` when the receiver represents a dark appearance and
    /// `os_version` satisfies `@available(macOS 10.14, *)`.
    fn should_show_dark_appearance_for_os(&self, os_version: MacOsVersion) -> bool;
}

impl NsAppearanceVlcAdditions for NsAppearance {
    fn should_show_dark_appearance(&self) -> bool {
        NsAppearance::should_show_dark_appearance(self)
    }

    fn should_show_dark_appearance_for_os(&self, os_version: MacOsVersion) -> bool {
        NsAppearance::should_show_dark_appearance_for_os(self, os_version)
    }
}

/// Evaluates `-[NSAppearance(VLCAdditions) shouldShowDarkAppearance]` for an
/// appearance name string and macOS version.
pub fn should_show_dark_appearance(appearance_name: &str, os_version: MacOsVersion) -> bool {
    if !os_version.is_at_least(MACOS_10_14) {
        return false;
    }

    appearance_name == NS_APPEARANCE_NAME_DARK_AQUA
        || appearance_name == NS_APPEARANCE_NAME_VIBRANT_DARK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_appearances_detected_on_macos_10_14_and_newer() {
        let dark_aqua = NsAppearance::new(NS_APPEARANCE_NAME_DARK_AQUA);
        let vibrant_dark = NsAppearance::new(NS_APPEARANCE_NAME_VIBRANT_DARK);

        assert!(dark_aqua.should_show_dark_appearance());
        assert!(vibrant_dark.should_show_dark_appearance());
        assert!(NsAppearanceVlcAdditions::should_show_dark_appearance_for_os(
            &dark_aqua,
            MacOsVersion::new(14, 0, 0),
        ));
    }

    #[test]
    fn light_and_unknown_appearances_return_false() {
        let aqua = NsAppearance::new(NS_APPEARANCE_NAME_AQUA);
        let vibrant_light = NsAppearance::new(NS_APPEARANCE_NAME_VIBRANT_LIGHT);
        let empty = NsAppearance::new("");

        assert!(!aqua.should_show_dark_appearance());
        assert!(!vibrant_light.should_show_dark_appearance());
        assert!(!empty.should_show_dark_appearance());
        assert_eq!(aqua.name(), NS_APPEARANCE_NAME_AQUA);
    }

    #[test]
    fn pre_mojave_macos_versions_always_return_false() {
        let dark_aqua = NsAppearance::new(NS_APPEARANCE_NAME_DARK_AQUA);
        let vibrant_dark = NsAppearance::new(NS_APPEARANCE_NAME_VIBRANT_DARK);
        let high_sierra = MacOsVersion::new(10, 13, 6);

        assert!(!dark_aqua.should_show_dark_appearance_for_os(high_sierra));
        assert!(!vibrant_dark.should_show_dark_appearance_for_os(high_sierra));
        assert!(!should_show_dark_appearance(
            NS_APPEARANCE_NAME_DARK_AQUA,
            MacOsVersion::new(10, 13, 0),
        ));
        assert!(should_show_dark_appearance(
            NS_APPEARANCE_NAME_DARK_AQUA,
            MacOsVersion::new(10, 14, 0),
        ));
    }
}
