//! Pure-Rust port of `videolan/vlc` `include/vlc_meta_fetcher.h`.
//!
//! Upstream provenance:
//! - File: `include/vlc_meta_fetcher.h`
//! - Copyright (C) 2009 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;
use std::ops::{BitAnd, BitOr};

use crate::prelude::*;

/// Bitmask constant matching C `FETCHER_SCOPE_LOCAL`.
pub const FETCHER_SCOPE_LOCAL: u32 = 0x01;
/// Bitmask constant matching C `FETCHER_SCOPE_NETWORK`.
pub const FETCHER_SCOPE_NETWORK: u32 = 0x02;
/// Bitmask constant matching C `FETCHER_SCOPE_ANY`.
pub const FETCHER_SCOPE_ANY: u32 = FETCHER_SCOPE_LOCAL | FETCHER_SCOPE_NETWORK;

/// Scope controlling where a metadata fetcher may look for metadata
/// (`enum meta_fetcher_scope_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MetaFetcherScope {
    /// Fetch metadata only from local sources (`FETCHER_SCOPE_LOCAL = 0x01`).
    Local = FETCHER_SCOPE_LOCAL,
    /// Fetch metadata only from network sources (`FETCHER_SCOPE_NETWORK = 0x02`).
    Network = FETCHER_SCOPE_NETWORK,
    /// Fetch metadata from both local and network sources (`FETCHER_SCOPE_ANY = 0x03`).
    #[default]
    Any = FETCHER_SCOPE_ANY,
}

/// C-style alias for [`MetaFetcherScope`].
#[allow(non_camel_case_types)]
pub type meta_fetcher_scope_t = MetaFetcherScope;

impl MetaFetcherScope {
    /// Returns the raw bitmask value of this scope.
    pub const fn bits(self) -> u32 {
        self as u32
    }

    /// Converts a raw bitmask into a [`MetaFetcherScope`].
    pub fn from_bits(bits: u32) -> VlcResult<Self> {
        match bits {
            FETCHER_SCOPE_LOCAL => Ok(Self::Local),
            FETCHER_SCOPE_NETWORK => Ok(Self::Network),
            FETCHER_SCOPE_ANY => Ok(Self::Any),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid meta_fetcher_scope_t bitmask: 0x{bits:02x}"
            ))),
        }
    }

    /// Returns `true` if `self` includes all scope flags in `other`.
    pub const fn contains(self, other: Self) -> bool {
        (self.bits() & other.bits()) == other.bits()
    }

    /// Returns `true` if local metadata lookup is permitted.
    pub const fn allows_local(self) -> bool {
        (self.bits() & FETCHER_SCOPE_LOCAL) != 0
    }

    /// Returns `true` if network metadata lookup is permitted.
    pub const fn allows_network(self) -> bool {
        (self.bits() & FETCHER_SCOPE_NETWORK) != 0
    }

    /// Combines two scopes via bitwise OR.
    pub const fn union(self, other: Self) -> Self {
        match self.bits() | other.bits() {
            FETCHER_SCOPE_LOCAL => Self::Local,
            FETCHER_SCOPE_NETWORK => Self::Network,
            _ => Self::Any,
        }
    }
}

impl BitOr for MetaFetcherScope {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        self.union(rhs)
    }
}

impl BitAnd for MetaFetcherScope {
    type Output = u32;

    fn bitand(self, rhs: Self) -> Self::Output {
        self.bits() & rhs.bits()
    }
}

impl TryFrom<u32> for MetaFetcherScope {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        Self::from_bits(value)
    }
}

impl fmt::Display for MetaFetcherScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Local => write!(f, "local"),
            Self::Network => write!(f, "network"),
            Self::Any => write!(f, "any"),
        }
    }
}

/// Self-contained VLC object header corresponding to `struct vlc_object_t obj`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MetaFetcherObject {
    /// Object type/module identifier.
    pub type_name: String,
    /// Whether detailed diagnostic logging is enabled.
    pub no_interact: bool,
}

impl MetaFetcherObject {
    /// Creates a new object header with the given type name.
    pub fn new(type_name: impl Into<String>) -> Self {
        Self {
            type_name: type_name.into(),
            no_interact: false,
        }
    }
}

/// Self-contained input item metadata target corresponding to `input_item_t *p_item`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MetaFetcherItem {
    /// Media URI or locator.
    pub uri: String,
    /// Human-readable item name.
    pub name: String,
    /// Item duration in VLC ticks (`VLC_TICK_INVALID` when unknown).
    pub duration: VlcTick,
    /// Attached metadata key-value store.
    pub meta: VlcMeta,
}

impl MetaFetcherItem {
    /// Creates a new item target with the given URI and name.
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Metadata fetcher instance (`typedef struct meta_fetcher_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaFetcher {
    /// Embedded VLC object header (`struct vlc_object_t obj`).
    pub obj: MetaFetcherObject,
    /// Target input item (`input_item_t *p_item`).
    pub p_item: Option<MetaFetcherItem>,
    /// Allowed fetch scope (`meta_fetcher_scope_t e_scope`).
    pub e_scope: MetaFetcherScope,
}

/// C-style alias for [`MetaFetcher`].
#[allow(non_camel_case_types)]
pub type meta_fetcher_t = MetaFetcher;

impl Default for MetaFetcher {
    fn default() -> Self {
        Self {
            obj: MetaFetcherObject::new("meta fetcher"),
            p_item: None,
            e_scope: MetaFetcherScope::Any,
        }
    }
}

impl MetaFetcher {
    /// Creates a new `MetaFetcher` with the specified scope and no item attached.
    pub fn new(scope: MetaFetcherScope) -> Self {
        Self {
            obj: MetaFetcherObject::new("meta fetcher"),
            p_item: None,
            e_scope: scope,
        }
    }

    /// Creates a new `MetaFetcher` bound to an input item and scope.
    pub fn with_item(item: MetaFetcherItem, scope: MetaFetcherScope) -> Self {
        Self {
            obj: MetaFetcherObject::new("meta fetcher"),
            p_item: Some(item),
            e_scope: scope,
        }
    }

    /// Returns the active fetcher scope.
    pub const fn scope(&self) -> MetaFetcherScope {
        self.e_scope
    }

    /// Updates the fetcher scope.
    pub fn set_scope(&mut self, scope: MetaFetcherScope) {
        self.e_scope = scope;
    }

    /// Returns `true` if local fetching is enabled by `e_scope`.
    pub const fn allows_local(&self) -> bool {
        self.e_scope.allows_local()
    }

    /// Returns `true` if network fetching is enabled by `e_scope`.
    pub const fn allows_network(&self) -> bool {
        self.e_scope.allows_network()
    }

    /// Returns a shared reference to the attached item, or `VlcError::NoObj` if absent.
    pub fn item(&self) -> VlcResult<&MetaFetcherItem> {
        self.p_item.as_ref().ok_or(VlcError::NoObj)
    }

    /// Returns a mutable reference to the attached item, or `VlcError::NoObj` if absent.
    pub fn item_mut(&mut self) -> VlcResult<&mut MetaFetcherItem> {
        self.p_item.as_mut().ok_or(VlcError::NoObj)
    }

    /// Attaches or replaces the target input item and returns the previous one if any.
    pub fn replace_item(&mut self, item: Option<MetaFetcherItem>) -> Option<MetaFetcherItem> {
        std::mem::replace(&mut self.p_item, item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_constants_and_bitflags_match_upstream() {
        assert_eq!(FETCHER_SCOPE_LOCAL, 0x01);
        assert_eq!(FETCHER_SCOPE_NETWORK, 0x02);
        assert_eq!(FETCHER_SCOPE_ANY, 0x03);

        assert_eq!(MetaFetcherScope::Local.bits(), 0x01);
        assert_eq!(MetaFetcherScope::Network.bits(), 0x02);
        assert_eq!(MetaFetcherScope::Any.bits(), 0x03);

        assert_eq!(
            MetaFetcherScope::Local | MetaFetcherScope::Network,
            MetaFetcherScope::Any
        );
        assert_eq!(
            MetaFetcherScope::Any & MetaFetcherScope::Local,
            FETCHER_SCOPE_LOCAL
        );
        assert!(MetaFetcherScope::Any.contains(MetaFetcherScope::Local));
        assert!(MetaFetcherScope::Any.contains(MetaFetcherScope::Network));
        assert!(!MetaFetcherScope::Local.contains(MetaFetcherScope::Network));
    }

    #[test]
    fn scope_from_bits_validates_inputs() {
        assert_eq!(MetaFetcherScope::from_bits(0x01), Ok(MetaFetcherScope::Local));
        assert_eq!(
            MetaFetcherScope::try_from(0x02),
            Ok(MetaFetcherScope::Network)
        );
        assert_eq!(MetaFetcherScope::from_bits(0x03), Ok(MetaFetcherScope::Any));

        assert!(matches!(
            MetaFetcherScope::from_bits(0x00),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            MetaFetcherScope::from_bits(0x04),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn fetcher_manages_item_and_scope() {
        let mut fetcher = MetaFetcher::new(MetaFetcherScope::Local);
        assert_eq!(fetcher.obj.type_name, "meta fetcher");
        assert!(fetcher.allows_local());
        assert!(!fetcher.allows_network());
        assert_eq!(fetcher.item(), Err(VlcError::NoObj));

        let mut item = MetaFetcherItem::new("file:///music/track.flac", "Track 1");
        item.duration = vlc_tick_from_sec(180);
        item.meta.set("Artist", "Sample Artist");

        assert!(fetcher.replace_item(Some(item)).is_none());
        fetcher.set_scope(MetaFetcherScope::Any);
        assert!(fetcher.allows_local());
        assert!(fetcher.allows_network());

        let attached = fetcher.item_mut().expect("item should be attached");
        assert_eq!(attached.meta.get("Artist"), Some("Sample Artist"));
        attached.meta.set("Title", "Sample Title");

        let read_back = fetcher.item().expect("item should still be attached");
        assert_eq!(read_back.meta.get("Title"), Some("Sample Title"));
        assert_eq!(sec_from_vlc_tick(read_back.duration), 180);
    }
}
