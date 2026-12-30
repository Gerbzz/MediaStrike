//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/popup.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/src/popup.cpp` (with supporting contracts from
//!   `modules/gui/skins2/src/popup.hpp`, `os_popup.hpp`, `os_factory.hpp`,
//!   `window_manager.hpp`, `commands/cmd_generic.hpp`, and `events/evt_menu.hpp`)
//! - Copyright (C) 2003 the VideoLAN team
//! - Author: Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Warning message emitted when `Popup::handle_event` receives an invalid,
/// out-of-range, or separator item position.
pub const POPUP_PROBLEM_MSG: &str = "problem in the popup implementation";

static NEXT_POPUP_ID: AtomicU64 = AtomicU64::new(1);

/// Unique identifier for a [`Popup`] instance registered with [`WindowManager`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct PopupId(u64);

impl PopupId {
    /// Allocates a fresh unique [`PopupId`].
    pub fn next() -> Self {
        Self(NEXT_POPUP_ID.fetch_add(1, Ordering::Relaxed))
    }

    /// Returns the underlying numeric identifier.
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Lightweight skins2 interface handle used for warning diagnostics (`intf_thread_t`).
#[derive(Debug, Clone, Default)]
pub struct SkinIntf {
    warnings: Arc<Mutex<Vec<String>>>,
}

impl SkinIntf {
    /// Creates a new [`SkinIntf`] diagnostic sink.
    pub fn new() -> Self {
        Self::default()
    }

    /// Emits a warning message analogous to `msg_Warn(getIntf(), ...)`.
    pub fn msg_warn(&self, msg: impl Into<String>) {
        let mut guard = self.warnings.lock().unwrap_or_else(|e| e.into_inner());
        guard.push(msg.into());
    }

    /// Returns a snapshot of all recorded warning messages.
    pub fn warnings(&self) -> Vec<String> {
        let guard = self.warnings.lock().unwrap_or_else(|e| e.into_inner());
        guard.clone()
    }

    /// Clears recorded warning messages.
    pub fn clear_warnings(&self) {
        let mut guard = self.warnings.lock().unwrap_or_else(|e| e.into_inner());
        guard.clear();
    }
}

/// Base trait for skins2 commands (`CmdGeneric` in `commands/cmd_generic.hpp`).
pub trait CmdGeneric: Send {
    /// Executes the command action.
    fn execute(&mut self);

    /// Returns the command type identifier.
    fn get_type(&self) -> &str {
        ""
    }

    /// Checks whether this command may be removed during queue reduction.
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// Reference-counted handle matching `CmdGenericPtr` (`CountedPtr<CmdGeneric>`).
pub type CmdGenericPtr = Arc<Mutex<dyn CmdGeneric>>;

/// Menu selection event (`EvtMenu` in `events/evt_menu.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EvtMenu {
    item_id: i32,
}

impl EvtMenu {
    /// Creates a new menu event carrying the OS-assigned `item_id`.
    pub const fn new(item_id: i32) -> Self {
        Self { item_id }
    }

    /// Returns the selected menu item identifier (`EvtMenu::getItemId`).
    pub const fn get_item_id(&self) -> i32 {
        self.item_id
    }

    /// Returns the string representation (`EvtMenu::getAsString`).
    pub const fn get_as_string(&self) -> &'static str {
        "menu"
    }
}

/// OS-specific popup menu abstraction (`OSPopup` in `os_popup.hpp`).
pub trait OsPopup: Send {
    /// Shows the popup menu at the given absolute `(x_pos, y_pos)` coordinates.
    fn show(&mut self, x_pos: i32, y_pos: i32);

    /// Hides the popup menu.
    fn hide(&mut self);

    /// Inserts/appends a menu item with `label` at menu position `pos`.
    fn add_item(&mut self, label: &str, pos: i32);

    /// Inserts a separator item at menu position `pos`.
    fn add_separator(&mut self, pos: i32);

    /// Resolves a platform menu item `id` back to its menu position.
    fn get_pos_from_id(&self, id: i32) -> i32;
}

/// Factory creating OS-specific popup instances (`OSFactory::createOSPopup`).
pub trait OsFactory {
    /// Instantiates a new [`OsPopup`] backend.
    fn create_os_popup(&mut self, intf: &SkinIntf) -> Box<dyn OsPopup>;
}

/// Minimal window-manager tracking active popup ownership (`WindowManager`).
#[derive(Debug, Clone, Default)]
pub struct WindowManager {
    active_popup: Option<PopupId>,
}

impl WindowManager {
    /// Creates a new [`WindowManager`] with no active popup.
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks the given popup as active (`WindowManager::setActivePopup`).
    pub fn set_active_popup(&mut self, popup_id: PopupId) {
        self.active_popup = Some(popup_id);
    }

    /// Clears the active popup marker.
    pub fn clear_active_popup(&mut self) {
        self.active_popup = None;
    }

    /// Returns the currently active popup ID, if any (`WindowManager::getActivePopup`).
    pub const fn get_active_popup(&self) -> Option<PopupId> {
        self.active_popup
    }
}

/// Shared handle to [`WindowManager`].
pub type WindowManagerPtr = Arc<Mutex<WindowManager>>;

/// Entry stored inside [`MemoryOsPopup`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MemoryPopupEntry {
    Item { id: i32, label: String, pos: i32 },
    Separator { pos: i32 },
}

/// Deterministic in-memory [`OsPopup`] implementation for headless environments and tests.
#[derive(Debug)]
pub struct MemoryOsPopup {
    visible: bool,
    last_coords: Option<(i32, i32)>,
    next_id: i32,
    entries: BTreeMap<i32, MemoryPopupEntry>,
    id_to_pos: BTreeMap<i32, i32>,
}

impl Default for MemoryOsPopup {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryOsPopup {
    /// Creates an empty, hidden [`MemoryOsPopup`].
    pub fn new() -> Self {
        Self {
            visible: false,
            last_coords: None,
            next_id: 1,
            entries: BTreeMap::new(),
            id_to_pos: BTreeMap::new(),
        }
    }

    /// Returns `true` if the popup is currently shown.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Returns the coordinates passed to the most recent `show` call.
    pub const fn last_coords(&self) -> Option<(i32, i32)> {
        self.last_coords
    }

    /// Returns the OS-assigned item ID for a given menu position, if an item exists there.
    pub fn id_at_pos(&self, pos: i32) -> Option<i32> {
        match self.entries.get(&pos) {
            Some(MemoryPopupEntry::Item { id, .. }) => Some(*id),
            _ => None,
        }
    }

    /// Returns the entry map indexed by position.
    pub const fn entries(&self) -> &BTreeMap<i32, MemoryPopupEntry> {
        &self.entries
    }
}

impl OsPopup for MemoryOsPopup {
    fn show(&mut self, x_pos: i32, y_pos: i32) {
        self.visible = true;
        self.last_coords = Some((x_pos, y_pos));
    }

    fn hide(&mut self) {
        self.visible = false;
    }

    fn add_item(&mut self, label: &str, pos: i32) {
        if let Some(MemoryPopupEntry::Item { id: old_id, .. }) = self.entries.get(&pos) {
            self.id_to_pos.remove(old_id);
        }
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.id_to_pos.insert(id, pos);
        self.entries.insert(
            pos,
            MemoryPopupEntry::Item {
                id,
                label: label.to_owned(),
                pos,
            },
        );
    }

    fn add_separator(&mut self, pos: i32) {
        if let Some(MemoryPopupEntry::Item { id: old_id, .. }) = self.entries.get(&pos) {
            self.id_to_pos.remove(old_id);
        }
        self.entries.insert(pos, MemoryPopupEntry::Separator { pos });
    }

    fn get_pos_from_id(&self, id: i32) -> i32 {
        self.id_to_pos.get(&id).copied().unwrap_or(-1)
    }
}

/// [`OsFactory`] producing [`MemoryOsPopup`] instances.
#[derive(Debug, Default, Copy, Clone)]
pub struct MemoryOsFactory;

impl OsFactory for MemoryOsFactory {
    fn create_os_popup(&mut self, _intf: &SkinIntf) -> Box<dyn OsPopup> {
        Box::new(MemoryOsPopup::new())
    }
}

/// Skins2 popup menu controller (`Popup` in `modules/gui/skins2/src/popup.cpp`).
pub struct Popup {
    id: PopupId,
    intf: SkinIntf,
    os_popup: Box<dyn OsPopup>,
    window_manager: WindowManagerPtr,
    actions: BTreeMap<i32, Option<CmdGenericPtr>>,
}

impl Popup {
    /// Creates a new [`Popup`] using `os_factory` to allocate its [`OsPopup`] backend.
    pub fn new(
        intf: SkinIntf,
        window_manager: WindowManagerPtr,
        os_factory: &mut dyn OsFactory,
    ) -> Self {
        let os_popup = os_factory.create_os_popup(&intf);
        Self::with_os_popup(intf, window_manager, os_popup)
    }

    /// Creates a [`Popup`] directly from an already-constructed [`OsPopup`] backend.
    pub fn with_os_popup(
        intf: SkinIntf,
        window_manager: WindowManagerPtr,
        os_popup: Box<dyn OsPopup>,
    ) -> Self {
        Self {
            id: PopupId::next(),
            intf,
            os_popup,
            window_manager,
            actions: BTreeMap::new(),
        }
    }

    /// Returns this popup's unique [`PopupId`].
    pub const fn id(&self) -> PopupId {
        self.id
    }

    /// Returns the associated [`SkinIntf`].
    pub const fn intf(&self) -> &SkinIntf {
        &self.intf
    }

    /// Returns a shared reference to the underlying [`OsPopup`].
    pub fn os_popup(&self) -> &dyn OsPopup {
        self.os_popup.as_ref()
    }

    /// Returns a mutable reference to the underlying [`OsPopup`].
    pub fn os_popup_mut(&mut self) -> &mut dyn OsPopup {
        self.os_popup.as_mut()
    }

    /// Returns the number of registered positions (items + separators) in `actions`.
    pub fn action_count(&self) -> usize {
        self.actions.len()
    }

    /// Shows the popup at `(x_pos, y_pos)` after registering it as the active
    /// popup on [`WindowManager`] (`Popup::show`).
    pub fn show(&mut self, x_pos: i32, y_pos: i32) {
        {
            let mut wm = self
                .window_manager
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            wm.set_active_popup(self.id);
        }
        self.os_popup.show(x_pos, y_pos);
    }

    /// Hides the popup (`Popup::hide`).
    pub fn hide(&mut self) {
        self.os_popup.hide();
    }

    /// Inserts a menu item with `label` and command `cmd` at `pos` (`Popup::addItem`).
    pub fn add_item(&mut self, label: &str, cmd: CmdGenericPtr, pos: i32) {
        self.os_popup.add_item(label, pos);
        self.actions.insert(pos, Some(cmd));
    }

    /// Inserts a separator at `pos` (`Popup::addSeparator`).
    pub fn add_separator(&mut self, pos: i32) {
        self.os_popup.add_separator(pos);
        self.actions.insert(pos, None);
    }

    /// Handles a menu event (`Popup::handleEvent`), executing the mapped command
    /// or logging [`POPUP_PROBLEM_MSG`] via `SkinIntf::msg_warn`.
    pub fn handle_event(&mut self, event: &EvtMenu) {
        let _ = self.try_handle_event(event);
    }

    /// Fallible version of [`Popup::handle_event`] returning `Err` after logging
    /// [`POPUP_PROBLEM_MSG`] if the item ID does not resolve to an executable command.
    pub fn try_handle_event(&mut self, event: &EvtMenu) -> VlcResult<()> {
        let raw_pos = self.os_popup.get_pos_from_id(event.get_item_id());
        // Mirror C++ `unsigned int n = m_pOsPopup->getPosFromId(...)` and `n < m_actions.size()`.
        let n = (raw_pos as u32) as usize;
        if n < self.actions.len() {
            if let Some(Some(cmd)) = self.actions.get(&raw_pos) {
                let mut guard = cmd.lock().map_err(|_| {
                    VlcError::Generic("popup command mutex poisoned".to_owned())
                })?;
                guard.execute();
                return Ok(());
            }
        }
        self.intf.msg_warn(POPUP_PROBLEM_MSG);
        Err(VlcError::NotFound(POPUP_PROBLEM_MSG.to_owned()))
    }
}

/// Reference-counted popup handle matching `PopupPtr` (`CountedPtr<Popup>`).
pub type PopupPtr = Arc<Mutex<Popup>>;

#[cfg(test)]
mod tests {
    use super::*;

    struct CounterCmd {
        name: &'static str,
        count: Arc<Mutex<u32>>,
    }

    impl CmdGeneric for CounterCmd {
        fn execute(&mut self) {
            let mut g = self.count.lock().unwrap_or_else(|e| e.into_inner());
            *g += 1;
        }

        fn get_type(&self) -> &str {
            self.name
        }
    }

    struct SharedOsPopup(Arc<Mutex<MemoryOsPopup>>);

    impl OsPopup for SharedOsPopup {
        fn show(&mut self, x_pos: i32, y_pos: i32) {
            self.0.lock().unwrap().show(x_pos, y_pos);
        }

        fn hide(&mut self) {
            self.0.lock().unwrap().hide();
        }

        fn add_item(&mut self, label: &str, pos: i32) {
            self.0.lock().unwrap().add_item(label, pos);
        }

        fn add_separator(&mut self, pos: i32) {
            self.0.lock().unwrap().add_separator(pos);
        }

        fn get_pos_from_id(&self, id: i32) -> i32 {
            self.0.lock().unwrap().get_pos_from_id(id)
        }
    }

    #[test]
    fn show_sets_active_popup_and_hide_updates_os_popup() {
        let intf = SkinIntf::new();
        let wm = Arc::new(Mutex::new(WindowManager::new()));
        let os_state = Arc::new(Mutex::new(MemoryOsPopup::new()));
        let mut popup = Popup::with_os_popup(
            intf,
            Arc::clone(&wm),
            Box::new(SharedOsPopup(Arc::clone(&os_state))),
        );

        assert_eq!(wm.lock().unwrap().get_active_popup(), None);
        popup.show(120, 240);
        assert_eq!(wm.lock().unwrap().get_active_popup(), Some(popup.id()));
        {
            let guard = os_state.lock().unwrap();
            assert!(guard.is_visible());
            assert_eq!(guard.last_coords(), Some((120, 240)));
        }

        popup.hide();
        assert!(!os_state.lock().unwrap().is_visible());
    }

    #[test]
    fn add_item_and_handle_event_executes_command() {
        let intf = SkinIntf::new();
        let wm = Arc::new(Mutex::new(WindowManager::new()));
        let os_state = Arc::new(Mutex::new(MemoryOsPopup::new()));
        let mut popup = Popup::with_os_popup(
            intf.clone(),
            wm,
            Box::new(SharedOsPopup(Arc::clone(&os_state))),
        );

        let play_hits = Arc::new(Mutex::new(0));
        let stop_hits = Arc::new(Mutex::new(0));
        let play_cmd: CmdGenericPtr = Arc::new(Mutex::new(CounterCmd {
            name: "play",
            count: Arc::clone(&play_hits),
        }));
        let stop_cmd: CmdGenericPtr = Arc::new(Mutex::new(CounterCmd {
            name: "stop",
            count: Arc::clone(&stop_hits),
        }));

        popup.add_item("Play", play_cmd, 0);
        popup.add_separator(1);
        popup.add_item("Stop", stop_cmd, 2);
        assert_eq!(popup.action_count(), 3);

        let play_id = os_state.lock().unwrap().id_at_pos(0).unwrap();
        let stop_id = os_state.lock().unwrap().id_at_pos(2).unwrap();

        assert!(popup.try_handle_event(&EvtMenu::new(play_id)).is_ok());
        assert!(popup.try_handle_event(&EvtMenu::new(stop_id)).is_ok());
        assert_eq!(*play_hits.lock().unwrap(), 1);
        assert_eq!(*stop_hits.lock().unwrap(), 1);
        assert!(intf.warnings().is_empty());
    }

    #[test]
    fn invalid_id_and_separator_emit_warning() {
        let intf = SkinIntf::new();
        let wm = Arc::new(Mutex::new(WindowManager::new()));
        let mut factory = MemoryOsFactory;
        let mut popup = Popup::new(intf.clone(), wm, &mut factory);

        popup.add_separator(0);

        let err = popup.try_handle_event(&EvtMenu::new(999)).unwrap_err();
        assert_eq!(err, VlcError::NotFound(POPUP_PROBLEM_MSG.to_owned()));
        assert_eq!(intf.warnings(), vec![POPUP_PROBLEM_MSG.to_owned()]);

        // Also test via `handle_event` with an out-of-range id.
        popup.handle_event(&EvtMenu::new(-42));
        assert_eq!(intf.warnings().len(), 2);
    }

    #[test]
    fn negative_position_does_not_bypass_bounds_check() {
        let intf = SkinIntf::new();
        let wm = Arc::new(Mutex::new(WindowManager::new()));
        let mut factory = MemoryOsFactory;
        let mut popup = Popup::new(intf.clone(), wm, &mut factory);

        let hits = Arc::new(Mutex::new(0));
        let cmd: CmdGenericPtr = Arc::new(Mutex::new(CounterCmd {
            name: "neg",
            count: Arc::clone(&hits),
        }));

        // Even if an item is inserted at a negative key, C++'s unsigned cast
        // treats negative positions as >= m_actions.size() and warns.
        popup.add_item("Broken", cmd, -1);
        popup.handle_event(&EvtMenu::new(1));
        assert_eq!(*hits.lock().unwrap(), 0);
        assert_eq!(intf.warnings(), vec![POPUP_PROBLEM_MSG.to_owned()]);
    }
}
