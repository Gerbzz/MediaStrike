//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/Role.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/playlist/Role.hpp` (with behavior from `Role.cpp`)
//! - Copyright (C) 2019 VideoLabs, VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::cmp::Ordering;

use crate::prelude::*;

/// Role value defined by `adaptive::playlist::Role::Value` in `Role.hpp`.
///
/// The discriminant order matches the upstream C++ `enum class Value` declaration.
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

/// Alias preserving the upstream nested type name (`Role::Value`).
pub type Value = RoleValue;

/// Adaptive playlist track/adaptation-set role (`adaptive::playlist::Role`).
///
/// Ordering intentionally reverses `RoleValue` discriminant order to match
/// `Role::operator<(const Role &other) const { return value > other.value; }`,
/// so `Main` orders as the highest-priority role (`Subtitle < ... < Main`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Role {
    value: RoleValue,
}

impl Role {
    /// Constructs a `Role` with the given `RoleValue` (upstream `Role(Value = Value::Main)`).
    pub const fn new(value: RoleValue) -> Self {
        Self { value }
    }

    /// Returns the underlying `RoleValue`.
    pub const fn value(self) -> RoleValue {
        self.value
    }

    /// Returns `true` if this role is the default (`RoleValue::Main`).
    pub const fn is_default(self) -> bool {
        matches!(self.value, RoleValue::Main)
    }

    /// Returns `true` if a stream with this role is eligible for automatic selection.
    pub const fn auto_selectable(self) -> bool {
        matches!(
            self.value,
            RoleValue::Main | RoleValue::Alternate | RoleValue::Subtitle | RoleValue::Caption
        )
    }
}

impl Default for Role {
    fn default() -> Self {
        Self::new(RoleValue::Main)
    }
}

impl Ord for Role {
    fn cmp(&self, other: &Self) -> Ordering {
        other.value.cmp(&self.value)
    }
}

impl PartialOrd for Role {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl From<RoleValue> for Role {
    fn from(value: RoleValue) -> Self {
        Self::new(value)
    }
}

impl From<Role> for RoleValue {
    fn from(role: Role) -> Self {
        role.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_role_is_main() {
        let role = Role::default();
        assert_eq!(role, Role::new(RoleValue::Main));
        assert_eq!(role.value(), RoleValue::Main);
        assert!(role.is_default());

        assert!(!Role::new(RoleValue::Alternate).is_default());
        assert!(!Role::new(RoleValue::Subtitle).is_default());
    }

    #[test]
    fn role_ordering_matches_upstream_reversed_priority() {
        let main = Role::new(RoleValue::Main);
        let alt = Role::new(RoleValue::Alternate);
        let supp = Role::new(RoleValue::Supplementary);
        let comm = Role::new(RoleValue::Commentary);
        let dub = Role::new(RoleValue::Dub);
        let cap = Role::new(RoleValue::Caption);
        let sub = Role::new(RoleValue::Subtitle);

        assert!(sub < cap);
        assert!(cap < dub);
        assert!(dub < comm);
        assert!(comm < supp);
        assert!(supp < alt);
        assert!(alt < main);
        assert!(!(main < main));
        assert_eq!(main, Role::from(Value::Main));
    }

    #[test]
    fn auto_selectable_roles_match_upstream() {
        assert!(Role::new(RoleValue::Main).auto_selectable());
        assert!(Role::new(RoleValue::Alternate).auto_selectable());
        assert!(Role::new(RoleValue::Subtitle).auto_selectable());
        assert!(Role::new(RoleValue::Caption).auto_selectable());

        assert!(!Role::new(RoleValue::Supplementary).auto_selectable());
        assert!(!Role::new(RoleValue::Commentary).auto_selectable());
        assert!(!Role::new(RoleValue::Dub).auto_selectable());
    }
}
