//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/os2/os2_loop.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/os2/os2_loop.hpp`
//! - Copyright (C) 2003, 2013 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière, KO Myung-Hun
//! - License: GPL-2.0-or-later (compatible with VLC skins2 upstream provenance;
//!   see also LGPL-2.1-or-later / GPL-2.0-or-later project headers).

use std::collections::{BTreeMap, VecDeque};
use std::fmt;

use crate::prelude::*;

/// OS/2 Presentation Manager window handle (`HWND`).
pub type HWND = usize;
/// OS/2 Presentation Manager unsigned 32-bit integer (`ULONG`).
pub type ULONG = u32;
/// OS/2 Presentation Manager message parameter (`MPARAM`).
pub type MPARAM = usize;
/// OS/2 Presentation Manager message result (`MRESULT`).
pub type MRESULT = usize;

/// Idiomatic Rust alias for [`HWND`].
pub type Hwnd = HWND;
/// Idiomatic Rust alias for [`ULONG`].
pub type Ulong = ULONG;
/// Idiomatic Rust alias for [`MPARAM`].
pub type Mparam = MPARAM;
/// Idiomatic Rust alias for [`MRESULT`].
pub type Mresult = MRESULT;

/// Extracts the low 16-bit half-word from an [`MPARAM`] (`SHORT1FROMMP`).
pub const fn short1_from_mp(mp: MPARAM) -> u16 {
    (mp & 0xFFFF) as u16
}

/// Extracts the high 16-bit half-word from an [`MPARAM`] (`SHORT2FROMMP`).
pub const fn short2_from_mp(mp: MPARAM) -> u16 {
    ((mp >> 16) & 0xFFFF) as u16
}

/// Packs two 16-bit half-words into an [`MPARAM`] (`MPFROM2SHORT`).
pub const fn mp_from_shorts(low: u16, high: u16) -> MPARAM {
    (low as usize) | ((high as usize) << 16)
}

/// Converts a 32-bit signed result into an [`MRESULT`] (`MRFROMLONG`).
pub const fn mr_from_long(val: i32) -> MRESULT {
    (val as u32) as MRESULT
}

/// Converts a boolean into an [`MRESULT`] (`MRFROMLONG(TRUE/FALSE)`).
pub const fn mr_from_bool(val: bool) -> MRESULT {
    if val { 1 } else { 0 }
}

/// Modifier mask: no modifier keys pressed (`EvtInput::kModNone`).
pub const MOD_NONE: i32 = 0;
/// Modifier mask: Alt key (`EvtInput::kModAlt` / `KEY_MODIFIER_ALT`).
pub const MOD_ALT: i32 = 0x0100_0000;
/// Modifier mask: Shift key (`EvtInput::kModShift` / `KEY_MODIFIER_SHIFT`).
pub const MOD_SHIFT: i32 = 0x0200_0000;
/// Modifier mask: Ctrl key (`EvtInput::kModCtrl` / `KEY_MODIFIER_CTRL`).
pub const MOD_CTRL: i32 = 0x0400_0000;
/// Modifier mask: Meta key (`EvtInput::kModMeta` / `KEY_MODIFIER_META`).
pub const MOD_META: i32 = 0x0800_0000;
/// Modifier mask: Command key (`EvtInput::kModCmd` / `KEY_MODIFIER_COMMAND`).
pub const MOD_CMD: i32 = 0x1000_0000;

/// OS/2 PM keyboard control flag: virtual key (`KC_VIRTUALKEY`).
pub const KC_VIRTUALKEY: u16 = 0x0002;
/// OS/2 PM keyboard control flag: Shift state (`KC_SHIFT`).
pub const KC_SHIFT: u16 = 0x0008;
/// OS/2 PM keyboard control flag: Ctrl state (`KC_CTRL`).
pub const KC_CTRL: u16 = 0x0010;
/// OS/2 PM keyboard control flag: Alt state (`KC_ALT`).
pub const KC_ALT: u16 = 0x0020;
/// OS/2 PM keyboard control flag: key release (`KC_KEYUP`).
pub const KC_KEYUP: u16 = 0x0040;

/// OS/2 PM message: quit event loop (`WM_QUIT`).
pub const WM_QUIT: ULONG = 0x002A;
/// OS/2 PM message: mouse pointer left window (`WM_MOUSELEAVE`).
pub const WM_MOUSELEAVE: ULONG = 0x041F;

/// VLC internal key code: unset (`KEY_UNSET`).
pub const KEY_UNSET: i32 = 0x0000_0000;
/// VLC internal key code: Enter (`KEY_ENTER`).
pub const KEY_ENTER: i32 = 0x0D;
/// VLC internal key code: Escape (`KEY_ESC`).
pub const KEY_ESC: i32 = 0x1B;
/// VLC internal key code: Left arrow (`KEY_LEFT`).
pub const KEY_LEFT: i32 = 0x0020_0000;
/// VLC internal key code: Right arrow (`KEY_RIGHT`).
pub const KEY_RIGHT: i32 = 0x0021_0000;
/// VLC internal key code: Up arrow (`KEY_UP`).
pub const KEY_UP: i32 = 0x0022_0000;
/// VLC internal key code: Down arrow (`KEY_DOWN`).
pub const KEY_DOWN: i32 = 0x0023_0000;
/// VLC internal key code helper for function keys (`KEY_F(n)`).
pub const fn key_f(n: i32) -> i32 {
    0x0023_0000 + (n << 16)
}
/// VLC internal key codes `KEY_F1`..`KEY_F12`.
pub const KEY_F1: i32 = key_f(1);
pub const KEY_F2: i32 = key_f(2);
pub const KEY_F3: i32 = key_f(3);
pub const KEY_F4: i32 = key_f(4);
pub const KEY_F5: i32 = key_f(5);
pub const KEY_F6: i32 = key_f(6);
pub const KEY_F7: i32 = key_f(7);
pub const KEY_F8: i32 = key_f(8);
pub const KEY_F9: i32 = key_f(9);
pub const KEY_F10: i32 = key_f(10);
pub const KEY_F11: i32 = key_f(11);
pub const KEY_F12: i32 = key_f(12);
/// VLC internal key code: Home (`KEY_HOME`).
pub const KEY_HOME: i32 = 0x0047_0000;
/// VLC internal key code: End (`KEY_END`).
pub const KEY_END: i32 = 0x0048_0000;
/// VLC internal key code: Insert (`KEY_INSERT`).
pub const KEY_INSERT: i32 = 0x0049_0000;
/// VLC internal key code: Delete (`KEY_DELETE`).
pub const KEY_DELETE: i32 = 0x004A_0000;
/// VLC internal key code: Page Up (`KEY_PAGEUP`).
pub const KEY_PAGEUP: i32 = 0x004C_0000;
/// VLC internal key code: Page Down (`KEY_PAGEDOWN`).
pub const KEY_PAGEDOWN: i32 = 0x004D_0000;

/// Abstract trait for the skins2 main event loop (`OSLoop` in `src/os_loop.hpp`).
pub trait OSLoop {
    /// Enter the main event loop (`virtual void run()`).
    fn run(&mut self);

    /// Exit the main event loop (`virtual void exit()`).
    fn exit(&mut self);
}

/// Forward-declared skins2 window descriptor (`class GenericWindow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericWindow {
    /// OS/2 PM window handle associated with this window.
    pub hwnd: HWND,
    /// Window width in pixels.
    pub width: i32,
    /// Window height in pixels.
    pub height: i32,
    /// Sequence of messages observed for this window.
    pub received_messages: Vec<Os2Message>,
}

impl GenericWindow {
    /// Creates a new `GenericWindow` descriptor for `hwnd`.
    pub fn new(hwnd: HWND, width: i32, height: i32) -> Self {
        Self {
            hwnd,
            width,
            height,
            received_messages: Vec::new(),
        }
    }

    /// Records a dispatched message on this window.
    pub fn record_message(&mut self, message: Os2Message) {
        self.received_messages.push(message);
    }
}

/// Queued OS/2 Presentation Manager message (`QMSG` payload).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub struct Os2Message {
    pub hwnd: HWND,
    pub msg: ULONG,
    pub mp1: MPARAM,
    pub mp2: MPARAM,
}

impl Os2Message {
    /// Constructs a new OS/2 message tuple.
    pub const fn new(hwnd: HWND, msg: ULONG, mp1: MPARAM, mp2: MPARAM) -> Self {
        Self {
            hwnd,
            msg,
            mp1,
            mp2,
        }
    }
}

/// Minimal `intf_sys_t` storage for skins2 OS loop ownership (`pIntf->p_sys`).
#[derive(Debug, Default)]
pub struct IntfSys {
    /// Owned [`OS2Loop`] singleton for this interface thread (`p_osLoop`).
    pub p_os_loop: Option<Box<OS2Loop>>,
}

/// Minimal `intf_thread_t` handle mirroring upstream `pIntf` ownership.
#[derive(Debug)]
pub struct IntfThread {
    /// Unique interface identifier (`SkinObject` parent handle).
    pub id: usize,
    /// Private interface system state (`p_sys`).
    pub p_sys: IntfSys,
}

impl IntfThread {
    /// Creates a new interface thread handle with no active [`OS2Loop`].
    pub fn new(id: usize) -> Self {
        Self {
            id,
            p_sys: IntfSys::default(),
        }
    }
}

/// Main event loop for OS/2 (`class OS2Loop: public OSLoop`).
#[derive(Debug, Clone)]
pub struct OS2Loop {
    /// Associated skins2 interface identifier (`getIntf()`).
    intf_id: usize,
    /// Map associating special (non-ASCII) virtual key codes with internal
    /// VLC key codes (`std::map<int, int> virtKeyToVlcKey`).
    virt_key_to_vlc_key: BTreeMap<i32, i32>,
    /// Whether the event loop is currently executing `run()`.
    running: bool,
    /// Whether `exit()` (or `WM_QUIT`) has been signaled.
    exit_requested: bool,
    /// Pending OS/2 PM message queue drained by `run()`.
    queue: VecDeque<Os2Message>,
    /// Registered `GenericWindow` instances keyed by `HWND`.
    windows: BTreeMap<HWND, GenericWindow>,
    /// Total number of messages processed by `process_event`.
    processed_count: usize,
}

/// Idiomatic PascalCase alias for [`OS2Loop`].
pub type Os2Loop = OS2Loop;

impl OS2Loop {
    /// Get or lazily initialize the singleton instance of [`OS2Loop`]
    /// (`static OSLoop *instance( intf_thread_t *pIntf )`).
    pub fn instance(p_intf: &mut IntfThread) -> &mut Self {
        let intf_id = p_intf.id;
        p_intf
            .p_sys
            .p_os_loop
            .get_or_insert_with(|| Box::new(Self::new(intf_id)))
            .as_mut()
    }

    /// Destroy the singleton instance of [`OS2Loop`]
    /// (`static void destroy( intf_thread_t *pIntf )`).
    pub fn destroy(p_intf: &mut IntfThread) -> VlcResult<()> {
        if p_intf.p_sys.p_os_loop.take().is_some() {
            Ok(())
        } else {
            Err(VlcError::NoObj)
        }
    }

    /// Constructs a new `OS2Loop` bound to `intf_id` (`OS2Loop( intf_thread_t *pIntf )`).
    pub fn new(intf_id: usize) -> Self {
        Self {
            intf_id,
            virt_key_to_vlc_key: BTreeMap::new(),
            running: false,
            exit_requested: false,
            queue: VecDeque::new(),
            windows: BTreeMap::new(),
            processed_count: 0,
        }
    }

    /// Returns the associated interface identifier (`getIntf()`).
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Registers a `GenericWindow` for message dispatch.
    pub fn register_window(&mut self, window: GenericWindow) {
        self.windows.insert(window.hwnd, window);
    }

    /// Unregisters and returns a `GenericWindow` by handle.
    pub fn unregister_window(&mut self, hwnd: HWND) -> Option<GenericWindow> {
        self.windows.remove(&hwnd)
    }

    /// Returns a reference to a registered `GenericWindow`, if present.
    pub fn window(&self, hwnd: HWND) -> Option<&GenericWindow> {
        self.windows.get(&hwnd)
    }

    /// Enqueues an OS/2 message onto the loop's pending message queue.
    pub fn enqueue(&mut self, message: Os2Message) {
        self.queue.push_back(message);
    }

    /// Returns `true` if `run()` is currently active.
    pub const fn is_running(&self) -> bool {
        self.running
    }

    /// Returns `true` if `exit()` or `WM_QUIT` was requested.
    pub const fn is_exit_requested(&self) -> bool {
        self.exit_requested
    }

    /// Returns the number of processed messages.
    pub const fn processed_count(&self) -> usize {
        self.processed_count
    }

    /// Returns an immutable reference to the virtual-key translation table.
    pub const fn virt_key_map(&self) -> &BTreeMap<i32, i32> {
        &self.virt_key_to_vlc_key
    }

    /// Returns a mutable reference to the virtual-key translation table.
    pub fn virt_key_map_mut(&mut self) -> &mut BTreeMap<i32, i32> {
        &mut self.virt_key_to_vlc_key
    }

    /// Inserts or updates a virtual key -> VLC key code mapping.
    pub fn map_virtual_key(&mut self, virt_key: i32, vlc_key: i32) {
        self.virt_key_to_vlc_key.insert(virt_key, vlc_key);
    }

    /// Looks up the VLC key code for a special OS/2 virtual key code.
    pub fn translate_virtual_key(&self, virt_key: i32) -> Option<i32> {
        self.virt_key_to_vlc_key.get(&virt_key).copied()
    }

    /// Enter the event loop (`virtual void run()`).
    ///
    /// Processes queued OS/2 messages until `exit()` is called, a `WM_QUIT`
    /// message is dispatched, or the bounded queue is drained.
    pub fn run(&mut self) {
        if self.exit_requested {
            self.running = false;
            return;
        }
        self.running = true;
        while !self.exit_requested {
            let Some(item) = self.queue.pop_front() else {
                break;
            };
            if item.msg == WM_QUIT {
                self.exit();
                break;
            }
            self.process_event(item.hwnd, item.msg, item.mp1, item.mp2);
        }
        self.running = false;
    }

    /// Exit the main loop (`virtual void exit()`).
    pub fn exit(&mut self) {
        self.exit_requested = true;
        self.running = false;
    }

    /// Resets the exit flag and clears any remaining queued messages so the loop
    /// can be restarted cleanly.
    pub fn reset_loop_state(&mut self) {
        self.exit_requested = false;
        self.running = false;
        self.queue.clear();
    }

    /// Window procedure callback (`processEvent( HWND, ULONG, MPARAM, MPARAM )`).
    pub fn process_event(
        &mut self,
        hwnd: HWND,
        msg: ULONG,
        mp1: MPARAM,
        mp2: MPARAM,
    ) -> MRESULT {
        self.processed_count += 1;
        if msg == WM_QUIT {
            self.exit();
            return 0;
        }

        let handled = if let Some(win) = self.windows.get_mut(&hwnd) {
            win.record_message(Os2Message::new(hwnd, msg, mp1, mp2));
            true
        } else {
            false
        };

        if msg == WM_MOUSELEAVE || handled {
            mr_from_bool(true)
        } else {
            0
        }
    }

    /// Upstream C++ method name alias for [`OS2Loop::process_event`].
    pub fn processEvent(
        &mut self,
        hwnd: HWND,
        msg: ULONG,
        mp1: MPARAM,
        mp2: MPARAM,
    ) -> MRESULT {
        self.process_event(hwnd, msg, mp1, mp2)
    }

    /// Helper function to find the modifier mask in an OS/2 message parameter
    /// (`int getMod( MPARAM mp ) const`).
    ///
    /// Inspects `SHORT2FROMMP(mp)` for `KC_CTRL` and `KC_SHIFT`, returning a
    /// bitmask of `MOD_CTRL` / `MOD_SHIFT` (or `MOD_NONE`).
    pub const fn get_mod(&self, mp: MPARAM) -> i32 {
        let flags = short2_from_mp(mp);
        let mut mod_mask = MOD_NONE;
        if (flags & KC_CTRL) != 0 {
            mod_mask |= MOD_CTRL;
        }
        if (flags & KC_SHIFT) != 0 {
            mod_mask |= MOD_SHIFT;
        }
        mod_mask
    }

    /// Upstream C++ method name alias for [`OS2Loop::get_mod`].
    pub const fn getMod(&self, mp: MPARAM) -> i32 {
        self.get_mod(mp)
    }
}

impl Default for OS2Loop {
    fn default() -> Self {
        Self::new(0)
    }
}

impl OSLoop for OS2Loop {
    fn run(&mut self) {
        OS2Loop::run(self);
    }

    fn exit(&mut self) {
        OS2Loop::exit(self);
    }
}

impl fmt::Display for OS2Loop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "OS2Loop(intf={}, running={}, windows={}, queued={})",
            self.intf_id,
            self.running,
            self.windows.len(),
            self.queue.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_and_destroy_lifecycle() {
        let mut intf = IntfThread::new(42);
        assert!(matches!(OS2Loop::destroy(&mut intf), Err(VlcError::NoObj)));

        {
            let loop_ref = OS2Loop::instance(&mut intf);
            assert_eq!(loop_ref.intf_id(), 42);
            loop_ref.map_virtual_key(1, KEY_F1);
            assert_eq!(loop_ref.translate_virtual_key(1), Some(KEY_F1));
        }

        // Re-acquiring instance returns the same initialized state.
        let loop_ref = OS2Loop::instance(&mut intf);
        assert_eq!(loop_ref.translate_virtual_key(1), Some(KEY_F1));

        assert!(OS2Loop::destroy(&mut intf).is_ok());
        assert!(intf.p_sys.p_os_loop.is_none());
        assert!(matches!(OS2Loop::destroy(&mut intf), Err(VlcError::NoObj)));
    }

    #[test]
    fn get_mod_extracts_ctrl_and_shift_from_high_halfword() {
        let ev_loop = OS2Loop::new(1);

        assert_eq!(ev_loop.get_mod(0), MOD_NONE);
        assert_eq!(
            ev_loop.get_mod(mp_from_shorts(0x1234, KC_CTRL)),
            MOD_CTRL
        );
        assert_eq!(
            ev_loop.get_mod(mp_from_shorts(0x0000, KC_SHIFT)),
            MOD_SHIFT
        );
        assert_eq!(
            ev_loop.getMod(mp_from_shorts(0xFFFF, KC_CTRL | KC_SHIFT | KC_ALT)),
            MOD_CTRL | MOD_SHIFT
        );
    }

    #[test]
    fn run_processes_queued_messages_and_stops_on_wm_quit() {
        let mut ev_loop = OS2Loop::new(7);
        let hwnd: HWND = 0x1001;
        ev_loop.register_window(GenericWindow::new(hwnd, 640, 480));

        ev_loop.enqueue(Os2Message::new(hwnd, WM_MOUSELEAVE, 0, 0));
        ev_loop.enqueue(Os2Message::new(0, WM_QUIT, 0, 0));
        // Queued after WM_QUIT: must remain unprocessed when loop exits.
        ev_loop.enqueue(Os2Message::new(hwnd, WM_MOUSELEAVE, 1, 2));

        OSLoop::run(&mut ev_loop);

        assert!(!ev_loop.is_running());
        assert!(ev_loop.is_exit_requested());
        assert_eq!(ev_loop.processed_count(), 1);
        let win = ev_loop.window(hwnd).expect("window should remain registered");
        assert_eq!(win.received_messages.len(), 1);
        assert_eq!(win.received_messages[0].msg, WM_MOUSELEAVE);
    }

    #[test]
    fn process_event_returns_expected_mresult_for_known_and_unknown_windows() {
        let mut ev_loop = OS2Loop::new(9);
        let hwnd: HWND = 0x2002;
        ev_loop.register_window(GenericWindow::new(hwnd, 800, 600));

        assert_eq!(ev_loop.processEvent(hwnd, 0x0023, 0, 0), mr_from_bool(true));
        assert_eq!(ev_loop.processEvent(0xDEAD, 0x0023, 0, 0), 0);
        assert_eq!(
            ev_loop.process_event(0xDEAD, WM_MOUSELEAVE, 0, 0),
            mr_from_bool(true)
        );
        assert_eq!(ev_loop.processed_count(), 3);
    }
}
