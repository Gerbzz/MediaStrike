//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/events/evt_refresh.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/events/evt_refresh.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

use std::fmt;

/// Event name returned by [`EvtRefresh::get_as_string`].
pub const EVT_REFRESH_NAME: &str = "refresh";

/// Base trait mirroring `EvtGeneric` from `modules/gui/skins2/events/evt_generic.hpp`.
pub trait EvtGeneric {
    /// Returns the type identifier string of the event.
    fn get_as_string(&self) -> String;
}

/// Refresh window event (`EvtRefresh`).
///
/// Carries the coordinates and dimensions of the rectangular region to refresh.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct EvtRefresh {
    x_start: i32,
    y_start: i32,
    width: i32,
    height: i32,
}

impl EvtRefresh {
    /// Constructs a refresh event with the coordinates and size of the area to refresh.
    pub const fn new(x_start: i32, y_start: i32, width: i32, height: i32) -> Self {
        Self {
            x_start,
            y_start,
            width,
            height,
        }
    }

    /// Returns the type string of this event (`"refresh"`).
    pub fn get_as_string(&self) -> String {
        EVT_REFRESH_NAME.to_owned()
    }

    /// Returns the horizontal starting coordinate (`getXStart`).
    pub const fn x_start(&self) -> i32 {
        self.x_start
    }

    /// Returns the horizontal starting coordinate (`getXStart`).
    pub const fn get_x_start(&self) -> i32 {
        self.x_start
    }

    /// Returns the vertical starting coordinate (`getYStart`).
    pub const fn y_start(&self) -> i32 {
        self.y_start
    }

    /// Returns the vertical starting coordinate (`getYStart`).
    pub const fn get_y_start(&self) -> i32 {
        self.y_start
    }

    /// Returns the width of the refresh area (`getWidth`).
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Returns the width of the refresh area (`getWidth`).
    pub const fn get_width(&self) -> i32 {
        self.width
    }

    /// Returns the height of the refresh area (`getHeight`).
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Returns the height of the refresh area (`getHeight`).
    pub const fn get_height(&self) -> i32 {
        self.height
    }
}

impl EvtGeneric for EvtRefresh {
    fn get_as_string(&self) -> String {
        EvtRefresh::get_as_string(self)
    }
}

impl fmt::Display for EvtRefresh {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(EVT_REFRESH_NAME)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_and_getters() {
        let evt = EvtRefresh::new(10, 20, 640, 480);
        assert_eq!(evt.x_start(), 10);
        assert_eq!(evt.get_x_start(), 10);
        assert_eq!(evt.y_start(), 20);
        assert_eq!(evt.get_y_start(), 20);
        assert_eq!(evt.width(), 640);
        assert_eq!(evt.get_width(), 640);
        assert_eq!(evt.height(), 480);
        assert_eq!(evt.get_height(), 480);

        let negative = EvtRefresh::new(-15, -30, 0, -1);
        assert_eq!(negative.get_x_start(), -15);
        assert_eq!(negative.get_y_start(), -30);
        assert_eq!(negative.get_width(), 0);
        assert_eq!(negative.get_height(), -1);
    }

    #[test]
    fn event_string_and_generic_trait() {
        let evt = EvtRefresh::new(0, 0, 100, 50);
        assert_eq!(evt.get_as_string(), "refresh");
        assert_eq!(evt.to_string(), "refresh");

        let generic: &dyn EvtGeneric = &evt;
        assert_eq!(generic.get_as_string(), EVT_REFRESH_NAME);
    }

    #[test]
    fn value_semantics_and_default() {
        let a = EvtRefresh::default();
        assert_eq!(a, EvtRefresh::new(0, 0, 0, 0));

        let b = EvtRefresh::new(5, 10, 200, 100);
        let c = b;
        assert_eq!(b, c);
        assert_ne!(a, b);
    }
}
