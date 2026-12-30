//! Pure-Rust port of `videolan/vlc` `modules/gui/minimal_macosx/intf.h`.
//!
//! Original upstream header: `modules/gui/minimal_macosx/intf.h`
//! Copyright (C) 2002-2012 VLC authors and VideoLAN
//! Authors: Pierre d'Herbemont, Felix Paul Kühne
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// Description and status of the minimal macOS interface (`struct intf_sys_t`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct IntfSys {
    /// Placeholder state field matching upstream `int nothing_for_now`.
    pub nothing_for_now: i32,
}

impl IntfSys {
    /// Creates a new zero-initialized interface state descriptor.
    pub const fn new() -> Self {
        Self { nothing_for_now: 0 }
    }

    /// Creates an interface state descriptor with an explicit placeholder value.
    pub const fn with_placeholder(nothing_for_now: i32) -> Self {
        Self { nothing_for_now }
    }
}

/// C-compatible type alias matching upstream `struct intf_sys_t`.
#[allow(non_camel_case_types)]
pub type intf_sys_t = IntfSys;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_and_new_match() {
        let sys_new = IntfSys::new();
        let sys_default = IntfSys::default();
        assert_eq!(sys_new, sys_default);
        assert_eq!(sys_new.nothing_for_now, 0);
    }

    #[test]
    fn c_alias_and_placeholder_roundtrip() {
        let sys: intf_sys_t = IntfSys::with_placeholder(42);
        let copied = sys;
        assert_eq!(copied.nothing_for_now, 42);
        assert_eq!(sys, copied);
    }
}
