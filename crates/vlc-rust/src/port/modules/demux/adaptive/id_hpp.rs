//! Pure-Rust port of `videolan/vlc` (`modules/demux/adaptive/ID.hpp`).
//!
//! Copyright (C) 2015 - VideoLAN and VLC authors
//!
//! Upstream provenance: LGPL-2.1-or-later (as published by the Free Software
//! Foundation, version 2.1 or any later version).

use std::cmp::Ordering;
use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering as AtomicOrdering};

use crate::prelude::*;

/// Global monotonic counter backing [`SrcID::make`], matching `SrcID::next`.
static NEXT_SRC_ID: AtomicU32 = AtomicU32::new(0);

/// Identifier for adaptive streaming manifest elements (`adaptive::ID`).
///
/// Mirrors upstream semantics from `modules/demux/adaptive/ID.hpp` and
/// `ID.cpp`:
/// - Numeric IDs are formatted as `"default_id#<n>"`.
/// - An empty string represents an invalid ID (`!is_valid()`).
/// - Equality (`PartialEq`) requires both IDs to be non-empty and identical.
#[derive(Debug, Clone)]
pub struct ID {
    id: String,
}

impl ID {
    /// Creates an `ID` from a string slice or owned `String`.
    pub fn from_string(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }

    /// Creates a numeric default `ID` formatted as `"default_id#<id>"`.
    pub fn from_u64(id: u64) -> Self {
        Self {
            id: format!("default_id#{id}"),
        }
    }

    /// Creates an empty (invalid) `ID`.
    pub const fn empty() -> Self {
        Self { id: String::new() }
    }

    /// Returns the string representation of this `ID`.
    pub fn as_str(&self) -> &str {
        &self.id
    }

    /// Returns an owned copy of the identifier string (`ID::str()`).
    pub fn str(&self) -> String {
        self.id.clone()
    }

    /// Returns `true` if this `ID` is non-empty (`ID::isValid()`).
    pub fn is_valid(&self) -> bool {
        !self.id.is_empty()
    }

    /// Lexicographical comparison matching `ID::operator<`.
    pub fn cmp_lex(&self, other: &Self) -> Ordering {
        self.id.cmp(&other.id)
    }
}

impl Default for ID {
    /// Matches C++ `ID(uint64_t = 0)` -> `"default_id#0"`.
    fn default() -> Self {
        Self::from_u64(0)
    }
}

impl PartialEq for ID {
    /// Matches upstream `ID::operator==`: `(!id.empty() && id == other.id)`.
    fn eq(&self, other: &Self) -> bool {
        !self.id.is_empty() && self.id == other.id
    }
}

impl PartialOrd for ID {
    /// Matches upstream `ID::operator<`: lexicographical string comparison.
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp_lex(other))
    }
}

impl From<String> for ID {
    fn from(value: String) -> Self {
        Self::from_string(value)
    }
}

impl From<&str> for ID {
    fn from(value: &str) -> Self {
        Self::from_string(value)
    }
}

impl From<u64> for ID {
    fn from(value: u64) -> Self {
        Self::from_u64(value)
    }
}

impl fmt::Display for ID {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.id)
    }
}

/// Unique source stream identifier (`adaptive::SrcID`).
///
/// Generated monotonically via [`SrcID::make`], with `0` reserved for
/// [`SrcID::dummy`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct SrcID {
    id: u32,
}

impl SrcID {
    /// Allocates a new unique `SrcID` (`SrcID::make()`).
    ///
    /// Thread-safe equivalent of `SrcID(++SrcID::next)`.
    pub fn make() -> Self {
        let next = NEXT_SRC_ID
            .fetch_add(1, AtomicOrdering::Relaxed)
            .wrapping_add(1);
        Self { id: next }
    }

    /// Returns the sentinel dummy `SrcID` (`SrcID::dummy()`, value `0`).
    pub const fn dummy() -> Self {
        Self { id: 0 }
    }

    /// Returns the raw numeric identifier.
    pub const fn value(self) -> u32 {
        self.id
    }
}

impl Default for SrcID {
    fn default() -> Self {
        Self::dummy()
    }
}

impl fmt::Display for SrcID {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.id)
    }
}

/// Trait interface for types carrying an adaptive [`ID`] (`adaptive::Unique`).
pub trait UniqueId {
    /// Returns a reference to the element's [`ID`].
    fn get_id(&self) -> &ID;

    /// Assigns a new [`ID`] to the element.
    fn set_id(&mut self, id: ID);
}

/// Mixin / base struct holding an adaptive [`ID`] (`adaptive::Unique`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Unique {
    id: ID,
}

impl Unique {
    /// Constructs a `Unique` wrapper with the given [`ID`].
    pub fn new(id: ID) -> Self {
        Self { id }
    }

    /// Returns a reference to the stored [`ID`] (`Unique::getID()`).
    pub fn get_id(&self) -> &ID {
        &self.id
    }

    /// Sets the stored [`ID`] (`Unique::setID()`).
    pub fn set_id(&mut self, id: ID) {
        self.id = id;
    }
}

impl UniqueId for Unique {
    fn get_id(&self) -> &ID {
        Unique::get_id(self)
    }

    fn set_id(&mut self, id: ID) {
        Unique::set_id(self, id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_default_numeric_and_string_validity() {
        let def = ID::default();
        assert!(def.is_valid());
        assert_eq!(def.as_str(), "default_id#0");
        assert_eq!(def.str(), "default_id#0");

        let num = ID::from_u64(42);
        assert!(num.is_valid());
        assert_eq!(num.as_str(), "default_id#42");
        assert!(def < num);

        let named = ID::from("video_1080p");
        assert!(named.is_valid());
        assert_eq!(named, ID::from_string("video_1080p"));
    }

    #[test]
    fn empty_id_is_invalid_and_never_equal() {
        let empty_a = ID::empty();
        let empty_b = ID::from("");
        assert!(!empty_a.is_valid());
        assert!(!empty_b.is_valid());
        // Upstream ID::operator== returns false when id is empty.
        assert_ne!(empty_a, empty_b);
        assert_ne!(empty_a, empty_a);
    }

    #[test]
    fn src_id_dummy_and_monotonic_make() {
        let dummy = SrcID::dummy();
        assert_eq!(dummy.value(), 0);
        assert_eq!(SrcID::default(), dummy);

        let first = SrcID::make();
        let second = SrcID::make();
        assert_ne!(first, dummy);
        assert_ne!(second, dummy);
        assert_ne!(first, second);
        assert!(first < second);
    }

    #[test]
    fn unique_get_and_set_id() {
        let mut u = Unique::default();
        assert_eq!(u.get_id().as_str(), "default_id#0");

        u.set_id(ID::from("rep-audio-en"));
        assert_eq!(u.get_id(), &ID::from("rep-audio-en"));

        let via_trait: &dyn UniqueId = &u;
        assert_eq!(via_trait.get_id().as_str(), "rep-audio-en");
    }
}
