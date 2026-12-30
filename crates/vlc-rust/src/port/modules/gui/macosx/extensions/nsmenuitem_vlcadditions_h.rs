//! Pure-Rust port of `modules/gui/macosx/extensions/NSMenuItem+VLCAdditions.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/extensions/NSMenuItem+VLCAdditions.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Serhii Bykov <esphynox@gmail.com>
//! - License: GPL-2.0-or-later

#[allow(unused_imports)]
use crate::prelude::*;

/// Minimum macOS major version where menu item action SF Symbol images are applied.
pub const MACOS_ACTION_IMAGES_MIN_MAJOR_VERSION: u32 = 26;

/// `NSUserDefaults` key controlling menu item action images (`defaults write -g NSMenuEnableActionImages -bool NO`).
pub const NS_MENU_ENABLE_ACTION_IMAGES_DEFAULTS_KEY: &str = "NSMenuEnableActionImages";

/// Pure-Rust representation of an `NSImage` constructed from an SF Symbol name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SystemSymbolImage {
    pub symbol_name: String,
    pub accessibility_description: Option<String>,
}

impl SystemSymbolImage {
    /// Creates an SF Symbol image with no explicit accessibility description (`accessibilityDescription:nil`).
    pub fn new(symbol_name: impl Into<String>) -> Self {
        Self {
            symbol_name: symbol_name.into(),
            accessibility_description: None,
        }
    }

    /// Creates an SF Symbol image with an optional accessibility description.
    pub fn with_accessibility_description(
        symbol_name: impl Into<String>,
        accessibility_description: Option<String>,
    ) -> Self {
        Self {
            symbol_name: symbol_name.into(),
            accessibility_description,
        }
    }
}

/// Platform availability and user-defaults policy governing `vlc_setActionImageWithSystemSymbolName:`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub struct ActionImagePolicy {
    /// Active macOS major version (`@available(macOS 26.0, *)`).
    pub macos_major_version: u32,
    /// Optional boolean override from `NSMenuEnableActionImages` (`None` means unset / enabled by default).
    pub enable_action_images: Option<bool>,
}

impl Default for ActionImagePolicy {
    fn default() -> Self {
        Self {
            macos_major_version: MACOS_ACTION_IMAGES_MIN_MAJOR_VERSION,
            enable_action_images: None,
        }
    }
}

impl ActionImagePolicy {
    /// Creates a policy for a given macOS major version and `NSMenuEnableActionImages` preference state.
    pub const fn new(macos_major_version: u32, enable_action_images: Option<bool>) -> Self {
        Self {
            macos_major_version,
            enable_action_images,
        }
    }

    /// Reads `NSMenuEnableActionImages` from a `VlcMeta` defaults dictionary.
    pub fn from_defaults(macos_major_version: u32, defaults: &VlcMeta) -> VlcResult<Self> {
        let enable_action_images = match defaults.get(NS_MENU_ENABLE_ACTION_IMAGES_DEFAULTS_KEY) {
            None => None,
            Some(raw) => Some(parse_defaults_bool(raw)?),
        };
        Ok(Self {
            macos_major_version,
            enable_action_images,
        })
    }

    /// Returns `true` when macOS is at least version 26 and the user has not opted out.
    pub const fn is_enabled(&self) -> bool {
        self.macos_major_version >= MACOS_ACTION_IMAGES_MIN_MAJOR_VERSION
            && !matches!(self.enable_action_images, Some(false))
    }
}

fn parse_defaults_bool(raw: &str) -> VlcResult<bool> {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("yes")
        || trimmed.eq_ignore_ascii_case("true")
        || trimmed == "1"
    {
        Ok(true)
    } else if trimmed.eq_ignore_ascii_case("no")
        || trimmed.eq_ignore_ascii_case("false")
        || trimmed == "0"
    {
        Ok(false)
    } else {
        Err(VlcError::BadVar)
    }
}

/// Pure-Rust representation of `NSMenuItem` for the `VLCAdditions` category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsMenuItem {
    pub title: String,
    pub image: Option<SystemSymbolImage>,
    pub action_image_policy: ActionImagePolicy,
}

impl Default for NsMenuItem {
    fn default() -> Self {
        Self {
            title: String::new(),
            image: None,
            action_image_policy: ActionImagePolicy::default(),
        }
    }
}

impl NsMenuItem {
    /// Creates a menu item with the given title and default action-image policy.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            image: None,
            action_image_policy: ActionImagePolicy::default(),
        }
    }

    /// Creates a menu item with an explicit `ActionImagePolicy`.
    pub fn with_policy(title: impl Into<String>, action_image_policy: ActionImagePolicy) -> Self {
        Self {
            title: title.into(),
            image: None,
            action_image_policy,
        }
    }

    /// Returns the menu item's current image, if set.
    pub fn image(&self) -> Option<&SystemSymbolImage> {
        self.image.as_ref()
    }
}

/// Rust counterpart of `@interface NSMenuItem (VLCAdditions)`.
pub trait NsMenuItemVlcAdditions {
    /// Sets the receiver's image to the given SF Symbol to match macOS 26 system behaviour.
    ///
    /// This is a no-op before macOS 26, and when the user opted out via
    /// `defaults write -g NSMenuEnableActionImages -bool NO`, leaving the menu item without an image.
    fn vlc_set_action_image_with_system_symbol_name(&mut self, symbol_name: &str);

    /// Sets the receiver's image to the given SF Symbol evaluated against an explicit policy.
    fn vlc_set_action_image_with_system_symbol_name_with_policy(
        &mut self,
        symbol_name: &str,
        policy: &ActionImagePolicy,
    );
}

impl NsMenuItemVlcAdditions for NsMenuItem {
    fn vlc_set_action_image_with_system_symbol_name(&mut self, symbol_name: &str) {
        let policy = self.action_image_policy;
        self.vlc_set_action_image_with_system_symbol_name_with_policy(symbol_name, &policy);
    }

    fn vlc_set_action_image_with_system_symbol_name_with_policy(
        &mut self,
        symbol_name: &str,
        policy: &ActionImagePolicy,
    ) {
        if !policy.is_enabled() {
            return;
        }
        self.image = Some(SystemSymbolImage::new(symbol_name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_action_image_on_macos_26_by_default() {
        let mut item = NsMenuItem::new("Play");
        item.vlc_set_action_image_with_system_symbol_name("play.fill");
        assert_eq!(
            item.image(),
            Some(&SystemSymbolImage::new("play.fill"))
        );
    }

    #[test]
    fn noop_before_macos_26() {
        let mut item = NsMenuItem::with_policy("Play", ActionImagePolicy::new(15, None));
        item.vlc_set_action_image_with_system_symbol_name("play.fill");
        assert_eq!(item.image(), None);
    }

    #[test]
    fn noop_when_user_opted_out_via_defaults() {
        let mut defaults = VlcMeta::new();
        defaults.set(NS_MENU_ENABLE_ACTION_IMAGES_DEFAULTS_KEY, "NO");
        let policy = ActionImagePolicy::from_defaults(26, &defaults).unwrap();
        let mut item = NsMenuItem::with_policy("Pause", policy);
        item.vlc_set_action_image_with_system_symbol_name("pause.fill");
        assert_eq!(item.image(), None);
    }

    #[test]
    fn explicit_yes_and_invalid_defaults_handling() {
        let mut defaults = VlcMeta::new();
        defaults.set(NS_MENU_ENABLE_ACTION_IMAGES_DEFAULTS_KEY, "YES");
        let policy = ActionImagePolicy::from_defaults(26, &defaults).unwrap();
        assert!(policy.is_enabled());

        let mut bad_defaults = VlcMeta::new();
        bad_defaults.set(NS_MENU_ENABLE_ACTION_IMAGES_DEFAULTS_KEY, "maybe");
        assert_eq!(
            ActionImagePolicy::from_defaults(26, &bad_defaults),
            Err(VlcError::BadVar)
        );
    }
}
