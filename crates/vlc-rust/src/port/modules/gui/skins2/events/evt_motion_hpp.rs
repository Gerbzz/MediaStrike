//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/events/evt_motion.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/events/evt_motion.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance)

use std::fmt;

use crate::prelude::*;

/// Mouse move event (`EvtMotion` in `modules/gui/skins2/events/evt_motion.hpp`).
///
/// Upstream `EvtMotion` inherits from `EvtInput` (which defaults `m_mod` to `kModNone = 0`
/// and inherits `EvtGeneric::getAsString()`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct EvtMotion {
    /// Coordinates of the mouse (absolute or relative).
    ///
    /// The coordinates are absolute when the event is sent to the `GenericWindow`,
    /// but are relative to the window when the event is forwarded to the controls.
    x_pos: i32,
    y_pos: i32,
    /// Modifier mask inherited from `EvtInput` (defaults to `K_MOD_NONE`).
    mod_mask: i32,
}

impl EvtMotion {
    /// Default modifier mask (`EvtInput::kModNone`).
    pub const K_MOD_NONE: i32 = 0;

    /// Canonical event string returned by `get_as_string()`.
    pub const EVENT_NAME: &'static str = "motion";

    /// Creates a new mouse motion event at `(x_pos, y_pos)` with no active modifiers.
    ///
    /// Mirrors `EvtMotion( intf_thread_t *pIntf, int xPos, int yPos )`.
    pub const fn new(x_pos: i32, y_pos: i32) -> Self {
        Self {
            x_pos,
            y_pos,
            mod_mask: Self::K_MOD_NONE,
        }
    }

    /// Returns the event type name as a `String` (`"motion"`).
    ///
    /// Mirrors `virtual const std::string getAsString() const`.
    pub fn get_as_string(&self) -> String {
        Self::EVENT_NAME.to_owned()
    }

    /// Returns the static event type name (`"motion"`).
    pub const fn as_str(&self) -> &'static str {
        Self::EVENT_NAME
    }

    /// Returns the horizontal mouse coordinate.
    ///
    /// Mirrors `int getXPos() const`.
    pub const fn get_x_pos(&self) -> i32 {
        self.x_pos
    }

    /// Returns the vertical mouse coordinate.
    ///
    /// Mirrors `int getYPos() const`.
    pub const fn get_y_pos(&self) -> i32 {
        self.y_pos
    }

    /// Returns the modifier mask inherited from `EvtInput::getMod()`.
    pub const fn get_mod(&self) -> i32 {
        self.mod_mask
    }

    /// Returns the `(x_pos, y_pos)` coordinate pair.
    pub const fn coords(&self) -> (i32, i32) {
        (self.x_pos, self.y_pos)
    }

    /// Translates absolute screen coordinates into window-relative coordinates
    /// by subtracting the window origin `(origin_x, origin_y)`.
    pub const fn to_relative(&self, origin_x: i32, origin_y: i32) -> Self {
        Self {
            x_pos: self.x_pos.saturating_sub(origin_x),
            y_pos: self.y_pos.saturating_sub(origin_y),
            mod_mask: self.mod_mask,
        }
    }

    /// Converts the motion coordinates into a `VlcValue::Coords`.
    pub const fn to_vlc_value(&self) -> VlcValue {
        VlcValue::Coords {
            x: self.x_pos,
            y: self.y_pos,
        }
    }
}

impl fmt::Display for EvtMotion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(Self::EVENT_NAME)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructs_and_exposes_getters() {
        let evt = EvtMotion::new(320, 240);
        assert_eq!(evt.get_x_pos(), 320);
        assert_eq!(evt.get_y_pos(), 240);
        assert_eq!(evt.coords(), (320, 240));
        assert_eq!(evt.get_mod(), EvtMotion::K_MOD_NONE);
        assert_eq!(evt.get_as_string(), "motion");
        assert_eq!(evt.as_str(), "motion");
        assert_eq!(evt.to_string(), "motion");
    }

    #[test]
    fn supports_negative_and_relative_coordinates() {
        let abs_evt = EvtMotion::new(-15, 480);
        assert_eq!(abs_evt.get_x_pos(), -15);
        assert_eq!(abs_evt.get_y_pos(), 480);

        let rel_evt = abs_evt.to_relative(10, 80);
        assert_eq!(rel_evt.get_x_pos(), -25);
        assert_eq!(rel_evt.get_y_pos(), 400);
        assert_eq!(rel_evt.get_as_string(), "motion");
    }

    #[test]
    fn converts_to_vlc_value_coords() {
        let evt = EvtMotion::new(1024, 768);
        assert_eq!(evt.to_vlc_value(), VlcValue::Coords { x: 1024, y: 768 });
    }
}
