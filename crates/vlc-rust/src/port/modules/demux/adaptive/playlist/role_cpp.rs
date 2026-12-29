//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/Role.cpp`
//! (with class/enum declarations from `modules/demux/adaptive/playlist/Role.hpp`).
//!
//! Upstream copyright and license provenance:
//! - Copyright (C) 2019 VideoLabs, VideoLAN and VLC Authors
//! - SPDX-License-Identifier: LGPL-2.1-or-later

#[allow(unused_imports)]
use crate::prelude::*;
use std::cmp::Ordering;

/// Media stream role classification (`adaptive::playlist::Role::Value`).
///
/// Discriminant order matches the C++ `enum class Value` declaration in
/// `Role.hpp`: `Main` (0) through `Subtitle` (6).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(u8)]
pub enum RoleValue {
    #[default]
    Main = 0,
    Alternate = 1,
    Supplementary = 2,
    Commentary = 3,
    Dub = 4,
    Caption = 5,
    Subtitle = 6,
}

/// Adaptive playlist track role (`adaptive::playlist::Role`).
///
/// Defaults to [`RoleValue::Main`]. Ordering mirrors C++ `Role::operator<`,
/// which reverses the underlying [`RoleValue`] discriminant order
/// (`self.value > other.value` => `self < other`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Role {
    value: RoleValue,
}

impl Role {
    /// Creates a new `Role` with the specified [`RoleValue`].
    ///
    /// Mirrors `Role::Role(Value r)`.
    pub const fn new(value: RoleValue) -> Self {
        Self { value }
    }

    /// Returns the underlying [`RoleValue`].
    pub const fn value(self) -> RoleValue {
        self.value
    }

    /// Returns `true` if this role is the default (`RoleValue::Main`).
    ///
    /// Mirrors `Role::isDefault() const`.
    pub const fn is_default(self) -> bool {
        matches!(self.value, RoleValue::Main)
    }

    /// Returns `true` if tracks with this role may be auto-selected.
    ///
    /// Mirrors `Role::autoSelectable() const`, which returns `true` for
    /// `Main`, `Alternate`, `Subtitle`, and `Caption`.
    pub const fn auto_selectable(self) -> bool {
        matches!(
            self.value,
            RoleValue::Main
                | RoleValue::Alternate
                | RoleValue::Subtitle
                | RoleValue::Caption
        )
    }
}

impl From<RoleValue> for Role {
    fn from(value: RoleValue) -> Self {
        Self::new(value)
    }
}

impl Ord for Role {
    /// Reversed comparison matching C++ `Role::operator<(const Role &other) const`
    /// (`return value > other.value;`).
    fn cmp(&self, other: &Self) -> Ordering {
        other.value.cmp(&self.value)
    }
}

impl PartialOrd for Role {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_main() {
        let role = Role::default();
        assert_eq!(role, Role::new(RoleValue::Main));
        assert_eq!(role.value(), RoleValue::Main);
        assert!(role.is_default());
        assert!(role.auto_selectable());
    }

    #[test]
    fn is_default_only_for_main() {
        let non_main = [
            RoleValue::Alternate,
            RoleValue::Supplementary,
            RoleValue::Commentary,
            RoleValue::Dub,
            RoleValue::Caption,
            RoleValue::Subtitle,
        ];
        for v in non_main {
            let role = Role::from(v);
            assert!(!role.is_default(), "{v:?} should not be default");
        }
    }

    #[test]
    fn auto_selectable_matches_upstream() {
        let selectable = [
            RoleValue::Main,
            RoleValue::Alternate,
            RoleValue::Subtitle,
            RoleValue::Caption,
        ];
        for v in selectable {
            assert!(Role::new(v).auto_selectable(), "{v:?} should be auto-selectable");
        }

        let non_selectable = [
            RoleValue::Supplementary,
            RoleValue::Commentary,
            RoleValue::Dub,
        ];
        for v in non_selectable {
            assert!(
                !Role::new(v).auto_selectable(),
                "{v:?} should not be auto-selectable"
            );
        }
    }

    #[test]
    fn ordering_is_reversed_discriminant_order() {
        let main = Role::new(RoleValue::Main);
        let alternate = Role::new(RoleValue::Alternate);
        let supplementary = Role::new(RoleValue::Supplementary);
        let commentary = Role::new(RoleValue::Commentary);
        let dub = Role::new(RoleValue::Dub);
        let caption = Role::new(RoleValue::Caption);
        let subtitle = Role::new(RoleValue::Subtitle);

        assert!(subtitle < caption);
        assert!(caption < dub);
        assert!(dub < commentary);
        assert!(commentary < supplementary);
        assert!(supplementary < alternate);
        assert!(alternate < main);
        assert_eq!(main.cmp(&Role::default()), Ordering::Equal);
    }
}
