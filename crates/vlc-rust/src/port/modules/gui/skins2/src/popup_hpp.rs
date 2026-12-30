//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/popup.hpp`
//! (and corresponding dispatch behavior from `popup.cpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/popup.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Author: Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (also compatible with VLC's LGPL-2.1-or-later / GPL-2.0-or-later dual licensing).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

static NEXT_POPUP_ID: AtomicU64 = AtomicU64::new(1);

/// Unique identifier for a [`Popup`] instance within a [`PopupWindowManager`].
pub type PopupId = u64;

/// Reference-counted handle mirroring upstream `typedef CountedPtr<Popup> PopupPtr;`.
pub type PopupPtr = Rc<RefCell<Popup>>;

/// Menu selection event mirroring `EvtMenu` from `modules/gui/skins2/events/evt_menu.hpp`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub struct EvtMenu {
    item_id: i32,
}

impl EvtMenu {
    /// Creates a new menu event for the given item identifier.
    pub const fn new(item_id: i32) -> Self {
        Self { item_id }
    }

    /// Returns the selected menu item identifier (`EvtMenu::getItemId`).
    pub const fn get_item_id(&self) -> i32 {
        self.item_id
    }

    /// Returns the event name string (`EvtMenu::getAsString`).
    pub const fn get_as_string(&self) -> &'static str {
        "menu"
    }
}

/// Command interface mirroring `CmdGeneric` from `modules/gui/skins2/commands/cmd_generic.hpp`.
pub trait CmdGeneric {
    /// Executes the command associated with a menu item.
    fn execute(&mut self);

    /// Returns the symbolic type name of the command.
    fn get_type(&self) -> &str {
        ""
    }

    /// Checks whether this command may be coalesced/removed during queue reduction.
    fn check_remove(&self) -> bool {
        true
    }
}

/// Convenience [`CmdGeneric`] wrapper backed by a closure.
pub struct ClosureCmd<F>
where
    F: FnMut(),
{
    cmd_type: String,
    func: F,
}

impl<F> ClosureCmd<F>
where
    F: FnMut(),
{
    /// Creates a new closure-backed command with an optional type tag.
    pub fn new(cmd_type: impl Into<String>, func: F) -> Self {
        Self {
            cmd_type: cmd_type.into(),
            func,
        }
    }
}

impl<F> CmdGeneric for ClosureCmd<F>
where
    F: FnMut(),
{
    fn execute(&mut self) {
        (self.func)();
    }

    fn get_type(&self) -> &str {
        &self.cmd_type
    }
}

/// Window manager notification interface mirroring `WindowManager::setActivePopup`.
pub trait PopupWindowManager {
    /// Notifies the window manager that `popup_id` is now the active popup menu.
    fn set_active_popup(&mut self, popup_id: PopupId);

    /// Returns the currently active popup identifier, if any.
    fn active_popup(&self) -> Option<PopupId> {
        None
    }
}

/// Default in-memory [`PopupWindowManager`] tracking the active popup identifier.
#[derive(Debug, Default, Clone, Copy, Eq, PartialEq)]
pub struct DefaultWindowManager {
    active_popup: Option<PopupId>,
}

impl DefaultWindowManager {
    /// Creates a new window manager with no active popup.
    pub const fn new() -> Self {
        Self { active_popup: None }
    }
}

impl PopupWindowManager for DefaultWindowManager {
    fn set_active_popup(&mut self, popup_id: PopupId) {
        self.active_popup = Some(popup_id);
    }

    fn active_popup(&self) -> Option<PopupId> {
        self.active_popup
    }
}

/// OS-specific popup menu backend mirroring `OSPopup` from `modules/gui/skins2/src/os_popup.hpp`.
pub trait OsPopup {
    /// Shows the popup menu at the given absolute `(x_pos, y_pos)` screen coordinates.
    fn show(&mut self, x_pos: i32, y_pos: i32);

    /// Hides the popup menu.
    fn hide(&mut self);

    /// Appends or inserts a menu item with `label` at position `pos`.
    fn add_item(&mut self, label: &str, pos: i32);

    /// Creates a separator entry at position `pos`.
    fn add_separator(&mut self, pos: i32);

    /// Returns the menu position corresponding to `id`, or `-1` if not found.
    fn get_pos_from_id(&self, id: i32) -> i32;
}

/// Entry stored by [`DefaultOsPopup`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum OsPopupEntry {
    Item { id: i32, pos: i32, label: String },
    Separator { pos: i32 },
}

/// In-memory pure-Rust [`OsPopup`] implementation preserving menu layout,
/// item-ID mapping, visibility state, and screen coordinates.
#[derive(Debug, Default, Clone)]
pub struct DefaultOsPopup {
    visible: bool,
    position: Option<(i32, i32)>,
    entries: BTreeMap<i32, OsPopupEntry>,
    id_to_pos: BTreeMap<i32, i32>,
    next_item_id: i32,
}

impl DefaultOsPopup {
    /// Creates a new hidden [`DefaultOsPopup`].
    pub const fn new() -> Self {
        Self {
            visible: false,
            position: None,
            entries: BTreeMap::new(),
            id_to_pos: BTreeMap::new(),
            next_item_id: 1,
        }
    }

    /// Returns whether the OS popup is currently visible.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Returns the last `(x, y)` coordinates passed to `show`, if any.
    pub const fn last_position(&self) -> Option<(i32, i32)> {
        self.position
    }

    /// Returns the ordered entries by position.
    pub const fn entries(&self) -> &BTreeMap<i32, OsPopupEntry> {
        &self.entries
    }
}

impl OsPopup for DefaultOsPopup {
    fn show(&mut self, x_pos: i32, y_pos: i32) {
        self.position = Some((x_pos, y_pos));
        self.visible = true;
    }

    fn hide(&mut self) {
        self.visible = false;
    }

    fn add_item(&mut self, label: &str, pos: i32) {
        // Remove any stale ID previously mapped to `pos`.
        if let Some(OsPopupEntry::Item { id, .. }) = self.entries.get(&pos) {
            self.id_to_pos.remove(id);
        }
        let id = self.next_item_id;
        self.next_item_id = self.next_item_id.saturating_add(1);
        self.id_to_pos.insert(id, pos);
        self.entries.insert(
            pos,
            OsPopupEntry::Item {
                id,
                pos,
                label: label.to_owned(),
            },
        );
    }

    fn add_separator(&mut self, pos: i32) {
        if let Some(OsPopupEntry::Item { id, .. }) = self.entries.get(&pos) {
            self.id_to_pos.remove(id);
        }
        self.entries.insert(pos, OsPopupEntry::Separator { pos });
    }

    fn get_pos_from_id(&self, id: i32) -> i32 {
        self.id_to_pos.get(&id).copied().unwrap_or(-1)
    }
}

/// Class handling a skins2 popup menu (`Popup` in `modules/gui/skins2/src/popup.hpp`).
pub struct Popup {
    /// Unique identifier for registering as the active popup in `window_manager`.
    id: PopupId,
    /// OS-specific implementation (`m_pOsPopup`).
    os_popup: Box<dyn OsPopup>,
    /// Window manager (`m_rWindowManager`).
    window_manager: Rc<RefCell<dyn PopupWindowManager>>,
    /// Actions for the menu items, indexed by position (`m_actions`).
    /// `None` represents a separator entry.
    actions: BTreeMap<i32, Option<Box<dyn CmdGeneric>>>,
}

impl Popup {
    /// Creates a new [`Popup`] bound to an [`OsPopup`] backend and [`PopupWindowManager`].
    pub fn new(
        os_popup: Box<dyn OsPopup>,
        window_manager: Rc<RefCell<dyn PopupWindowManager>>,
    ) -> Self {
        let id = NEXT_POPUP_ID.fetch_add(1, Ordering::Relaxed);
        Self {
            id,
            os_popup,
            window_manager,
            actions: BTreeMap::new(),
        }
    }

    /// Creates a new [`Popup`] wrapped in a reference-counted [`PopupPtr`].
    pub fn new_ptr(
        os_popup: Box<dyn OsPopup>,
        window_manager: Rc<RefCell<dyn PopupWindowManager>>,
    ) -> PopupPtr {
        Rc::new(RefCell::new(Self::new(os_popup, window_manager)))
    }

    /// Returns this popup's unique identifier.
    pub const fn id(&self) -> PopupId {
        self.id
    }

    /// Shows the popup menu at `(x_pos, y_pos)` and notifies the window manager.
    pub fn show(&mut self, x_pos: i32, y_pos: i32) {
        self.window_manager.borrow_mut().set_active_popup(self.id);
        self.os_popup.show(x_pos, y_pos);
    }

    /// Hides the popup menu.
    pub fn hide(&mut self) {
        self.os_popup.hide();
    }

    /// Inserts a new menu item with `label` and command `cmd` at `pos`.
    pub fn add_item(&mut self, label: &str, cmd: Box<dyn CmdGeneric>, pos: i32) {
        self.os_popup.add_item(label, pos);
        self.actions.insert(pos, Some(cmd));
    }

    /// Creates a dummy separator menu item at `pos` to separate sections.
    pub fn add_separator(&mut self, pos: i32) {
        self.os_popup.add_separator(pos);
        self.actions.insert(pos, None);
    }

    /// Executes the action corresponding to the chosen menu item in `event`.
    ///
    /// Mirrors `Popup::handleEvent(const EvtMenu &)` from `popup.cpp`:
    /// resolves the item ID via `OsPopup::get_pos_from_id`, verifies the position
    /// is within `actions` and maps to an active command (not a separator),
    /// and executes it. Returns `Err(VlcError::InvalidArg(_))` if the menu
    /// mapping is invalid.
    pub fn handle_event(&mut self, event: &EvtMenu) -> VlcResult<()> {
        let pos = self.os_popup.get_pos_from_id(event.get_item_id());
        if pos < 0 {
            return Err(VlcError::InvalidArg(format!(
                "problem in the popup implementation: item id {} resolved to invalid position {}",
                event.get_item_id(),
                pos
            )));
        }

        match self.actions.get_mut(&pos) {
            Some(Some(cmd)) => {
                cmd.execute();
                Ok(())
            }
            _ => Err(VlcError::InvalidArg(format!(
                "problem in the popup implementation: no command at position {}",
                pos
            ))),
        }
    }

    /// Returns the number of registered menu entries (items + separators).
    pub fn action_count(&self) -> usize {
        self.actions.len()
    }

    /// Returns whether an action (rather than a separator or nothing) is registered at `pos`.
    pub fn has_action_at(&self, pos: i32) -> bool {
        matches!(self.actions.get(&pos), Some(Some(_)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[derive(Default)]
    struct SharedOsPopup {
        inner: Rc<RefCell<DefaultOsPopup>>,
    }

    impl SharedOsPopup {
        fn new() -> (Self, Rc<RefCell<DefaultOsPopup>>) {
            let inner = Rc::new(RefCell::new(DefaultOsPopup::new()));
            (
                Self {
                    inner: Rc::clone(&inner),
                },
                inner,
            )
        }
    }

    impl OsPopup for SharedOsPopup {
        fn show(&mut self, x_pos: i32, y_pos: i32) {
            self.inner.borrow_mut().show(x_pos, y_pos);
        }

        fn hide(&mut self) {
            self.inner.borrow_mut().hide();
        }

        fn add_item(&mut self, label: &str, pos: i32) {
            self.inner.borrow_mut().add_item(label, pos);
        }

        fn add_separator(&mut self, pos: i32) {
            self.inner.borrow_mut().add_separator(pos);
        }

        fn get_pos_from_id(&self, id: i32) -> i32 {
            self.inner.borrow().get_pos_from_id(id)
        }
    }

    #[test]
    fn show_and_hide_update_window_manager_and_os_popup() {
        let (os_popup, os_state) = SharedOsPopup::new();
        let wm = Rc::new(RefCell::new(DefaultWindowManager::new()));
        let wm_trait: Rc<RefCell<dyn PopupWindowManager>> = wm.clone();
        let mut popup = Popup::new(Box::new(os_popup), wm_trait);

        assert_eq!(wm.borrow().active_popup(), None);
        assert!(!os_state.borrow().is_visible());

        popup.show(120, 240);
        assert_eq!(wm.borrow().active_popup(), Some(popup.id()));
        assert!(os_state.borrow().is_visible());
        assert_eq!(os_state.borrow().last_position(), Some((120, 240)));

        popup.hide();
        assert!(!os_state.borrow().is_visible());
    }

    #[test]
    fn add_item_separator_and_handle_event_dispatch() {
        let (os_popup, os_state) = SharedOsPopup::new();
        let wm: Rc<RefCell<dyn PopupWindowManager>> =
            Rc::new(RefCell::new(DefaultWindowManager::new()));
        let popup_ptr = Popup::new_ptr(Box::new(os_popup), wm);

        let play_hits = Rc::new(Cell::new(0u32));
        let quit_hits = Rc::new(Cell::new(0u32));

        {
            let mut popup = popup_ptr.borrow_mut();
            let play_flag = Rc::clone(&play_hits);
            popup.add_item(
                "Play",
                Box::new(ClosureCmd::new("CmdPlay", move || {
                    play_flag.set(play_flag.get() + 1);
                })),
                0,
            );
            popup.add_separator(1);
            let quit_flag = Rc::clone(&quit_hits);
            popup.add_item(
                "Quit",
                Box::new(ClosureCmd::new("CmdQuit", move || {
                    quit_flag.set(quit_flag.get() + 1);
                })),
                2,
            );

            assert_eq!(popup.action_count(), 3);
            assert!(popup.has_action_at(0));
            assert!(!popup.has_action_at(1));
            assert!(popup.has_action_at(2));
        }

        let (play_id, quit_id) = {
            let state = os_state.borrow();
            let p_id = match state.entries().get(&0) {
                Some(OsPopupEntry::Item { id, .. }) => *id,
                _ => panic!("expected item at pos 0"),
            };
            let q_id = match state.entries().get(&2) {
                Some(OsPopupEntry::Item { id, .. }) => *id,
                _ => panic!("expected item at pos 2"),
            };
            (p_id, q_id)
        };

        let ev_play = EvtMenu::new(play_id);
        assert_eq!(ev_play.get_as_string(), "menu");
        popup_ptr.borrow_mut().handle_event(&ev_play).unwrap();
        popup_ptr
            .borrow_mut()
            .handle_event(&EvtMenu::new(quit_id))
            .unwrap();

        assert_eq!(play_hits.get(), 1);
        assert_eq!(quit_hits.get(), 1);
    }

    #[test]
    fn handle_event_rejects_unknown_id_and_overwritten_separator() {
        let (os_popup, os_state) = SharedOsPopup::new();
        let wm: Rc<RefCell<dyn PopupWindowManager>> =
            Rc::new(RefCell::new(DefaultWindowManager::new()));
        let mut popup = Popup::new(Box::new(os_popup), wm);

        let hits = Rc::new(Cell::new(0u32));
        let hits_clone = Rc::clone(&hits);
        popup.add_item(
            "Temporary",
            Box::new(ClosureCmd::new("CmdTemp", move || {
                hits_clone.set(hits_clone.get() + 1);
            })),
            0,
        );

        let old_id = match os_state.borrow().entries().get(&0) {
            Some(OsPopupEntry::Item { id, .. }) => *id,
            _ => panic!("expected item at pos 0"),
        };

        // Replace position 0 with a separator: old_id must be unmapped and pos 0 has no action.
        popup.add_separator(0);
        assert!(!popup.has_action_at(0));

        let err_old = popup.handle_event(&EvtMenu::new(old_id));
        assert!(matches!(err_old, Err(VlcError::InvalidArg(_))));

        let err_unknown = popup.handle_event(&EvtMenu::new(9999));
        assert!(matches!(err_unknown, Err(VlcError::InvalidArg(_))));
        assert_eq!(hits.get(), 0);
    }
}
