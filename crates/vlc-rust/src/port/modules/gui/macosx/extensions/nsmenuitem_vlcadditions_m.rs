//! Pure-Rust port of `modules/gui/macosx/extensions/NSMenuItem+VLCAdditions.m`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Author: Serhii Bykov <esphynox@gmail.com>
//!
//! Upstream license: GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later
//! version (GPL-2.0-or-later).

use std::collections::HashMap;

use crate::prelude::VlcValue;

/// `NSUserDefaults` key controlling whether menu action SF Symbol images are applied.
pub const NS_MENU_ENABLE_ACTION_IMAGES_KEY: &str = "NSMenuEnableActionImages";

/// Minimum macOS version (`26.0.0`) required for `NSMenuItem` action images.
pub const MACOS_ACTION_IMAGES_MIN_VERSION: MacOsVersion = MacOsVersion::new(26, 0, 0);

/// Semantic macOS version triple used to evaluate `@available(macOS 26.0, *)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct MacOsVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl MacOsVersion {
    /// Creates a new `MacOsVersion`.
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Returns `true` if `self` satisfies `@available(macOS <min>, *)`.
    pub const fn is_at_least(self, min: Self) -> bool {
        if self.major != min.major {
            return self.major > min.major;
        }
        if self.minor != min.minor {
            return self.minor > min.minor;
        }
        self.patch >= min.patch
    }
}

/// Representation of an `NSImage` constructed via
/// `[NSImage imageWithSystemSymbolName:accessibilityDescription:]`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct SystemSymbolImage {
    pub symbol_name: String,
    pub accessibility_description: Option<String>,
}

impl SystemSymbolImage {
    /// Constructs a symbol image descriptor matching
    /// `[NSImage imageWithSystemSymbolName:symbolName accessibilityDescription:accessibilityDescription]`.
    pub fn with_system_symbol_name(
        symbol_name: impl Into<String>,
        accessibility_description: Option<String>,
    ) -> Self {
        Self {
            symbol_name: symbol_name.into(),
            accessibility_description,
        }
    }
}

/// Pure-Rust model of `NSUserDefaults.standardUserDefaults`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UserDefaults {
    entries: HashMap<String, VlcValue>,
}

impl UserDefaults {
    /// Creates an empty `UserDefaults` store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores a value for `key` (equivalent to `setObject:forKey:`).
    pub fn set(&mut self, key: impl Into<String>, value: VlcValue) {
        self.entries.insert(key.into(), value);
    }

    /// Removes `key` from defaults (equivalent to `removeObjectForKey:`).
    pub fn remove(&mut self, key: &str) -> Option<VlcValue> {
        self.entries.remove(key)
    }

    /// Retrieves the stored value for `key` (equivalent to `objectForKey:`).
    pub fn object_for_key(&self, key: &str) -> Option<&VlcValue> {
        self.entries.get(key)
    }

    /// Evaluates whether `NSMenuEnableActionImages` allows action images.
    ///
    /// Matches upstream:
    /// ```objc
    /// NSNumber * const enabled = [NSUserDefaults.standardUserDefaults objectForKey:@"NSMenuEnableActionImages"];
    /// if (enabled != nil && !enabled.boolValue) {
    ///     return;
    /// }
    /// ```
    /// When the key is absent (`nil`), action images remain enabled.
    pub fn action_images_enabled(&self) -> bool {
        match self.object_for_key(NS_MENU_ENABLE_ACTION_IMAGES_KEY) {
            None => true,
            Some(val) => vlc_value_as_bool(val),
        }
    }
}

fn vlc_value_as_bool(val: &VlcValue) -> bool {
    match val {
        VlcValue::Bool(b) => *b,
        VlcValue::Int(i) => *i != 0,
        VlcValue::Float(f) => *f != 0.0,
        VlcValue::String(s) => {
            let trimmed = s.trim();
            if trimmed.eq_ignore_ascii_case("yes") || trimmed.eq_ignore_ascii_case("true") {
                true
            } else if trimmed.eq_ignore_ascii_case("no") || trimmed.eq_ignore_ascii_case("false") {
                false
            } else {
                trimmed.parse::<i64>().is_ok_and(|n| n != 0)
            }
        }
        VlcValue::Coords { .. } | VlcValue::Void => false,
    }
}

/// Pure-Rust model of `NSMenuItem` state mutated by `NSMenuItem (VLCAdditions)`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MenuItem {
    pub image: Option<SystemSymbolImage>,
}

impl MenuItem {
    /// Creates a `MenuItem` with no image set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the currently assigned image, if any.
    pub fn image(&self) -> Option<&SystemSymbolImage> {
        self.image.as_ref()
    }
}

/// Returns `true` when both the macOS 26.0 availability check and the
/// `NSMenuEnableActionImages` user-defaults check permit assigning an action image.
pub fn should_set_action_image(os_version: MacOsVersion, defaults: &UserDefaults) -> bool {
    os_version.is_at_least(MACOS_ACTION_IMAGES_MIN_VERSION) && defaults.action_images_enabled()
}

/// Pure-Rust counterpart of Objective-C category `NSMenuItem (VLCAdditions)`.
pub trait VlcMenuItemAdditions {
    /// Sets the menu item's image to the given SF Symbol name on macOS 26.0+
    /// unless the user opted out via `NSMenuEnableActionImages = NO`.
    ///
    /// Returns `true` if the image was updated, or `false` if this call was a no-op.
    fn vlc_set_action_image_with_system_symbol_name(
        &mut self,
        symbol_name: &str,
        os_version: MacOsVersion,
        defaults: &UserDefaults,
    ) -> bool;
}

impl VlcMenuItemAdditions for MenuItem {
    fn vlc_set_action_image_with_system_symbol_name(
        &mut self,
        symbol_name: &str,
        os_version: MacOsVersion,
        defaults: &UserDefaults,
    ) -> bool {
        if !should_set_action_image(os_version, defaults) {
            return false;
        }
        self.image = Some(SystemSymbolImage::with_system_symbol_name(symbol_name, None));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_symbol_image_on_macos_26_when_default_unset() {
        let mut item = MenuItem::new();
        let defaults = UserDefaults::new();
        let applied = item.vlc_set_action_image_with_system_symbol_name(
            "play.fill",
            MacOsVersion::new(26, 0, 0),
            &defaults,
        );

        assert!(applied);
        assert_eq!(
            item.image(),
            Some(&SystemSymbolImage {
                symbol_name: "play.fill".to_string(),
                accessibility_description: None,
            })
        );
    }

    #[test]
    fn noop_before_macos_26_preserves_existing_image() {
        let existing = SystemSymbolImage::with_system_symbol_name("custom.existing", None);
        let mut item = MenuItem {
            image: Some(existing.clone()),
        };
        let defaults = UserDefaults::new();

        let applied = item.vlc_set_action_image_with_system_symbol_name(
            "pause.fill",
            MacOsVersion::new(25, 9, 9),
            &defaults,
        );

        assert!(!applied);
        assert_eq!(item.image(), Some(&existing));
    }

    #[test]
    fn noop_when_user_defaults_disables_action_images() {
        let mut item = MenuItem::new();
        let mut defaults = UserDefaults::new();
        defaults.set(NS_MENU_ENABLE_ACTION_IMAGES_KEY, VlcValue::Bool(false));

        let applied = item.vlc_set_action_image_with_system_symbol_name(
            "stop.fill",
            MacOsVersion::new(26, 1, 0),
            &defaults,
        );

        assert!(!applied);
        assert_eq!(item.image(), None);

        defaults.set(NS_MENU_ENABLE_ACTION_IMAGES_KEY, VlcValue::Int(0));
        assert!(!should_set_action_image(MacOsVersion::new(26, 0, 0), &defaults));

        defaults.set(NS_MENU_ENABLE_ACTION_IMAGES_KEY, VlcValue::Bool(true));
        let applied_enabled = item.vlc_set_action_image_with_system_symbol_name(
            "stop.fill",
            MacOsVersion::new(26, 1, 0),
            &defaults,
        );
        assert!(applied_enabled);
        assert_eq!(
            item.image().map(|img| img.symbol_name.as_str()),
            Some("stop.fill")
        );
    }
}
