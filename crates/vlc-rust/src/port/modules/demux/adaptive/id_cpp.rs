//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/ID.cpp`
//! (and its paired declaration `modules/demux/adaptive/ID.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2015 - VideoLAN and VLC authors
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).

#[allow(unused_imports)]
use crate::prelude::*;
use std::cmp::Ordering;
use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering as AtomicOrdering};

/// Adaptive stream / element identifier (`adaptive::ID`).
///
/// Mirrors the C++ `ID` semantics:
/// - Constructing from a string stores the string verbatim.
/// - Constructing from a `u64` formats `"default_id#<n>"` in the `"C"` locale.
/// - Empty identifiers are invalid (`is_valid() == false`) and never compare
///   equal to any identifier, including another empty `Id`.
#[derive(Debug, Clone)]
pub struct Id {
    id: String,
}

impl Id {
    /// Creates an `Id` from a string (`ID::ID(const std::string &id_)`).
    pub fn from_string(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }

    /// Creates an `Id` from an unsigned integer (`ID::ID(uint64_t id_)`),
    /// formatted as `"default_id#<n>"`.
    pub fn from_u64(id: u64) -> Self {
        Self {
            id: format!("default_id#{id}"),
        }
    }

    /// Returns `true` when the identifier is non-empty (`ID::isValid()`).
    pub fn is_valid(&self) -> bool {
        !self.id.is_empty()
    }

    /// Returns a cloned `String` of the underlying identifier (`ID::str()`).
    pub fn str(&self) -> String {
        self.id.clone()
    }

    /// Borrows the underlying identifier string slice.
    pub fn as_str(&self) -> &str {
        &self.id
    }

    /// Consumes `self` and returns the underlying `String`.
    pub fn into_string(self) -> String {
        self.id
    }

    /// Lexicographical comparison matching `ID::operator<` (`id.compare(other.id)`).
    pub fn compare(&self, other: &Self) -> Ordering {
        self.id.cmp(&other.id)
    }
}

impl Default for Id {
    /// Matches C++ `ID(uint64_t = 0)` default constructor (`"default_id#0"`).
    fn default() -> Self {
        Self::from_u64(0)
    }
}

impl From<String> for Id {
    fn from(value: String) -> Self {
        Self::from_string(value)
    }
}

impl From<&str> for Id {
    fn from(value: &str) -> Self {
        Self::from_string(value)
    }
}

impl From<u64> for Id {
    fn from(value: u64) -> Self {
        Self::from_u64(value)
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.id)
    }
}

impl PartialEq for Id {
    /// Matches `ID::operator==`: empty IDs are never equal (`!id.empty() && id == other.id`).
    fn eq(&self, other: &Self) -> bool {
        !self.id.is_empty() && self.id == other.id
    }
}

impl PartialOrd for Id {
    /// Matches `ID::operator<` (`id.compare(other.id) < 0`).
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.id.cmp(&other.id))
    }
}

/// Global atomic counter backing `SrcId::make()` (`unsigned SrcID::next = 0;`).
static SRC_ID_NEXT: AtomicU32 = AtomicU32::new(0);

/// Monotonically allocated source identifier (`adaptive::SrcID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct SrcId {
    id: u32,
}

impl SrcId {
    /// Allocates a new unique `SrcId` by pre-incrementing the counter (`SrcID::make()`).
    pub fn make() -> Self {
        let next = SRC_ID_NEXT
            .fetch_add(1, AtomicOrdering::Relaxed)
            .wrapping_add(1);
        Self { id: next }
    }

    /// Returns the dummy/sentinel `SrcId(0)` (`SrcID::dummy()`).
    pub const fn dummy() -> Self {
        Self { id: 0 }
    }

    /// Returns the raw numeric identifier value.
    pub const fn raw(self) -> u32 {
        self.id
    }
}

impl Default for SrcId {
    fn default() -> Self {
        Self::dummy()
    }
}

/// Trait for adaptive objects that carry an `Id` (`adaptive::Unique`).
pub trait UniqueId {
    fn get_id(&self) -> &Id;
    fn set_id(&mut self, id: Id);
}

/// Base/mixin struct storing an `Id` (`adaptive::Unique`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Unique {
    id: Id,
}

impl Unique {
    /// Creates a new `Unique` initialized with the default `Id` (`"default_id#0"`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new `Unique` with the given `Id`.
    pub fn with_id(id: Id) -> Self {
        Self { id }
    }

    /// Returns a reference to the stored `Id` (`Unique::getID()`).
    pub fn get_id(&self) -> &Id {
        &self.id
    }

    /// Replaces the stored `Id` (`Unique::setID()`).
    pub fn set_id(&mut self, id: Id) {
        self.id = id;
    }
}

impl UniqueId for Unique {
    fn get_id(&self) -> &Id {
        self.get_id()
    }

    fn set_id(&mut self, id: Id) {
        self.set_id(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_constructors_and_validity() {
        let default_id = Id::default();
        assert!(default_id.is_valid());
        assert_eq!(default_id.str(), "default_id#0");
        assert_eq!(default_id.as_str(), "default_id#0");

        let num_id = Id::from_u64(42);
        assert!(num_id.is_valid());
        assert_eq!(num_id.to_string(), "default_id#42");

        let named = Id::from_string("video-rep-1");
        assert!(named.is_valid());
        assert_eq!(named.into_string(), "video-rep-1");

        let empty = Id::from_string("");
        assert!(!empty.is_valid());
    }

    #[test]
    fn id_equality_and_ordering_match_cpp() {
        let empty_a = Id::from_string("");
        let empty_b = Id::from_string("");
        assert_ne!(empty_a, empty_b);
        assert_eq!(empty_a.compare(&empty_b), Ordering::Equal);

        let a1 = Id::from_string("rep_a");
        let a2 = Id::from("rep_a");
        let b = Id::from("rep_b");
        assert_eq!(a1, a2);
        assert_ne!(a1, b);
        assert!(a1 < b);
        assert!(empty_a < a1);
    }

    #[test]
    fn src_id_make_and_dummy() {
        let dummy = SrcId::dummy();
        assert_eq!(dummy, SrcId::default());
        assert_eq!(dummy.raw(), 0);

        let first = SrcId::make();
        let second = SrcId::make();
        assert_ne!(first, dummy);
        assert_ne!(second, dummy);
        assert_ne!(first, second);
        assert_ne!(first.raw(), 0);
        assert_ne!(second.raw(), 0);
    }

    #[test]
    fn unique_get_and_set_id() {
        let mut obj = Unique::new();
        assert_eq!(obj.get_id(), &Id::from_u64(0));

        let custom = Id::from_string("adapt-set-3");
        obj.set_id(custom.clone());
        assert_eq!(obj.get_id(), &custom);
        assert_eq!(UniqueId::get_id(&obj), &custom);

        UniqueId::set_id(&mut obj, Id::from_u64(7));
        assert_eq!(obj.get_id().as_str(), "default_id#7");
    }
}
