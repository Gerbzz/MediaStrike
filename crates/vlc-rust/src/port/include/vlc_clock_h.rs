//! Pure-Rust port of `videolan/vlc` `include/vlc_clock.h`.
//!
//! Upstream file: `include/vlc_clock.h` (`vlc_clock.h: clock API`)
//! Copyright (C) 2023 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).
//!
//! The publicly exposed VLC clock API is intentionally restrained to opaque
//! forward-declared types (`vlc_clock_main_t` and `vlc_clock_t`), keeping the
//! underlying clock implementation private while allowing stream output and
//! core modules to reference clock handles safely.

#[allow(unused_imports)]
use crate::prelude::*;
use std::marker::PhantomData;

/// Header guard constant mirroring `#define VLC_CLOCK_H 1` in `include/vlc_clock.h`.
pub const VLC_CLOCK_H: u32 = 1;

/// Opaque main VLC clock type (`vlc_clock_main_t`).
///
/// Mirrors `typedef struct vlc_clock_main_t vlc_clock_main_t;` from
/// `include/vlc_clock.h`. Private fields enforce strict opacity outside this
/// module, matching the incomplete C struct declaration.
#[derive(Debug, PartialEq, Eq)]
pub struct VlcClockMain {
    _opaque: PhantomData<()>,
}

/// C-compatible alias for [`VlcClockMain`] (`vlc_clock_main_t`).
pub type vlc_clock_main_t = VlcClockMain;

/// Opaque VLC clock instance type (`vlc_clock_t`).
///
/// Mirrors `typedef struct vlc_clock_t vlc_clock_t;` from
/// `include/vlc_clock.h`. Private fields enforce strict opacity outside this
/// module, matching the incomplete C struct declaration.
#[derive(Debug, PartialEq, Eq)]
pub struct VlcClock {
    _opaque: PhantomData<()>,
}

/// C-compatible alias for [`VlcClock`] (`vlc_clock_t`).
pub type vlc_clock_t = VlcClock;

impl VlcClockMain {
    /// Internal opaque constructor for verification within the clock header boundary.
    pub(crate) const fn new_opaque() -> Self {
        Self {
            _opaque: PhantomData,
        }
    }
}

impl VlcClock {
    /// Internal opaque constructor for verification within the clock header boundary.
    pub(crate) const fn new_opaque() -> Self {
        Self {
            _opaque: PhantomData,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_guard_constant_matches_upstream() {
        assert_eq!(VLC_CLOCK_H, 1);
    }

    #[test]
    fn opaque_clock_types_and_c_aliases_match() {
        let main_clock: vlc_clock_main_t = VlcClockMain::new_opaque();
        let es_clock: vlc_clock_t = VlcClock::new_opaque();

        assert_eq!(main_clock, VlcClockMain::new_opaque());
        assert_eq!(es_clock, VlcClock::new_opaque());
        assert_eq!(std::mem::size_of::<vlc_clock_main_t>(), std::mem::size_of::<VlcClockMain>());
        assert_eq!(std::mem::size_of::<vlc_clock_t>(), std::mem::size_of::<VlcClock>());
    }

    #[test]
    fn opaque_clock_types_support_debug_and_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<vlc_clock_main_t>();
        assert_send_sync::<vlc_clock_t>();

        let main_dbg = format!("{:?}", VlcClockMain::new_opaque());
        let clock_dbg = format!("{:?}", VlcClock::new_opaque());
        assert!(main_dbg.contains("VlcClockMain"));
        assert!(clock_dbg.contains("VlcClock"));
    }
}
