//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/events/evt_menu.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/events/evt_menu.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance)

use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// Canonical string identifier returned by `EvtMenu::get_as_string()`.
pub const EVT_MENU_STRING: &str = "menu";

/// Base trait mirroring `EvtGeneric` from `modules/gui/skins2/events/evt_generic.hpp`.
pub trait EvtGeneric {
    /// Return the type name of the event.
    fn get_as_string(&self) -> String;
}

/// Skins2 menu selection event (`EvtMenu`).
///
/// Mirrors `class EvtMenu : public EvtGeneric` from `evt_menu.hpp`, carrying
/// the selected menu `item_id` (`m_itemId`) and optional interface identifier
/// (`pIntf` in upstream C++).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct EvtMenu {
    /// Optional opaque interface identifier corresponding to `intf_thread_t *pIntf`.
    intf_id: Option<usize>,
    /// Selected menu item identifier (`m_itemId`).
    item_id: i32,
}

impl EvtMenu {
    /// Create a new `EvtMenu` for the given `item_id`.
    pub const fn new(item_id: i32) -> Self {
        Self {
            intf_id: None,
            item_id,
        }
    }

    /// Create a new `EvtMenu` bound to an interface identifier (`pIntf`) and `item_id`.
    pub const fn with_intf(intf_id: usize, item_id: i32) -> Self {
        Self {
            intf_id: Some(intf_id),
            item_id,
        }
    }

    /// Return the event type name (`"menu"`), matching `EvtMenu::getAsString()`.
    pub fn get_as_string(&self) -> String {
        EVT_MENU_STRING.to_string()
    }

    /// Return the static event type name (`"menu"`).
    pub const fn as_str(&self) -> &'static str {
        EVT_MENU_STRING
    }

    /// Return the selected menu item identifier, matching `EvtMenu::getItemId()`.
    pub const fn get_item_id(&self) -> i32 {
        self.item_id
    }

    /// Idiomatic Rust alias for [`Self::get_item_id`].
    pub const fn item_id(&self) -> i32 {
        self.item_id
    }

    /// Return the optional interface identifier if provided.
    pub const fn intf_id(&self) -> Option<usize> {
        self.intf_id
    }

    /// Convert the carried menu item identifier into a `VlcValue::Int`.
    pub fn to_vlc_value(&self) -> VlcValue {
        VlcValue::Int(i64::from(self.item_id))
    }
}

impl EvtGeneric for EvtMenu {
    fn get_as_string(&self) -> String {
        EvtMenu::get_as_string(self)
    }
}

impl fmt::Display for EvtMenu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(EVT_MENU_STRING)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_event_string_and_item_id() {
        let evt = EvtMenu::new(42);
        assert_eq!(evt.get_item_id(), 42);
        assert_eq!(evt.item_id(), 42);
        assert_eq!(evt.intf_id(), None);
        assert_eq!(evt.as_str(), "menu");
        assert_eq!(evt.get_as_string(), "menu");
        assert_eq!(evt.to_string(), "menu");
    }

    #[test]
    fn menu_event_with_intf_and_trait_dispatch() {
        let evt = EvtMenu::with_intf(7, -1);
        assert_eq!(evt.intf_id(), Some(7));
        assert_eq!(evt.get_item_id(), -1);
        let generic: &dyn EvtGeneric = &evt;
        assert_eq!(generic.get_as_string(), EVT_MENU_STRING);
        assert_eq!(evt.to_vlc_value(), VlcValue::Int(-1));
    }

    #[test]
    fn menu_event_default_and_equality() {
        let default_evt = EvtMenu::default();
        assert_eq!(default_evt, EvtMenu::new(0));
        assert_ne!(EvtMenu::new(1), EvtMenu::new(2));
        assert_ne!(EvtMenu::new(1), EvtMenu::with_intf(1, 1));
    }
}
