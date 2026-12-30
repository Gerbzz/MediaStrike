//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/os-integration/VLCClickerManager.h`.
//!
//! Original upstream header:
//! - File: `modules/gui/macosx/os-integration/VLCClickerManager.h`
//! - Copyright (C) 2011-2019 Felix Paul Kühne
//! - Authors: Felix Paul Kühne <fkuehne -at- videolan -dot- org>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Declares the `VLCClickerManager` Objective-C class interface (`NSObject`
//! subclass) for macOS media-key / clicker integration. The upstream header
//! contains only the forward interface declaration; its behavior is
//! implemented in `VLCClickerManager.m`.

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Pure-Rust representation of the upstream `VLCClickerManager` Objective-C
/// `@interface VLCClickerManager : NSObject` declaration.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VlcClickerManager;

/// Exact upstream symbol alias matching `VLCClickerManager` in
/// `modules/gui/macosx/os-integration/VLCClickerManager.h`.
#[allow(non_camel_case_types)]
pub type VLCClickerManager = VlcClickerManager;

impl VlcClickerManager {
    /// Creates a new `VlcClickerManager` instance (mirroring `[[VLCClickerManager alloc] init]`).
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl fmt::Display for VlcClickerManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("VLCClickerManager")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn new_and_default_match() {
        let a = VlcClickerManager::new();
        let b = VlcClickerManager::default();
        let c = VLCClickerManager::new();
        assert_eq!(a, b);
        assert_eq!(b, c);
    }

    #[test]
    fn copy_and_hash_consistency() {
        let a = VlcClickerManager::new();
        let b = a;
        let mut set = HashSet::new();
        set.insert(a);
        assert!(set.contains(&b));
        assert_eq!(set.len(), 1);
    }

    #[test]
    fn display_and_debug_output() {
        let mgr = VlcClickerManager::new();
        assert_eq!(mgr.to_string(), "VLCClickerManager");
        assert_eq!(format!("{mgr:?}"), "VlcClickerManager");
    }
}
