//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/x11/x11_loop.cpp`
//! (and accompanying declarations from `modules/gui/skins2/x11/x11_loop.hpp`).
//!
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>
//!          Olivier Teulière <ipkiss@via.ecp.fr>
//!
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (GPL-2.0-or-later) / compatible with VLC's
//! LGPL-2.1-or-later core primitives.

use std::collections::HashMap;

use crate::prelude::*;

/// Opaque X11 window identifier (`Window`).
pub type WindowId = u64;

/// Opaque X11 atom identifier (`Atom`).
pub type AtomId = u64;

/// X11 `None` atom sentinel.
pub const ATOM_NONE: AtomId = 0;

/// X11 keysym value (`KeySym`).
pub type KeySym = u32;

/// Maximum interval between clicks for a double-click, in microseconds (`400000`).
pub const DBL_CLICK_DELAY: VlcTick = 400_000;

/// X11 modifier mask for Shift (`ShiftMask`).
pub const X11_SHIFT_MASK: u32 = 1 << 0;
/// X11 modifier mask for Control (`ControlMask`).
pub const X11_CONTROL_MASK: u32 = 1 << 2;
/// X11 modifier mask for Alt / Mod1 (`Mod1Mask`).
pub const X11_MOD1_MASK: u32 = 1 << 3;

/// `EvtInput::kModNone`
pub const K_MOD_NONE: u32 = 0;
/// `EvtInput::kModAlt` (`KEY_MODIFIER_ALT`)
pub const K_MOD_ALT: u32 = 0x0100_0000;
/// `EvtInput::kModShift` (`KEY_MODIFIER_SHIFT`)
pub const K_MOD_SHIFT: u32 = 0x0200_0000;
/// `EvtInput::kModCtrl` (`KEY_MODIFIER_CTRL`)
pub const K_MOD_CTRL: u32 = 0x0400_0000;
/// `EvtInput::kModMeta` (`KEY_MODIFIER_META`)
pub const K_MOD_META: u32 = 0x0800_0000;
/// `EvtInput::kModCmd` (`KEY_MODIFIER_COMMAND`)
pub const K_MOD_CMD: u32 = 0x1000_0000;

/// X11 KeySym constants mapped in `X11Loop`.
pub const XK_RETURN: KeySym = 0xff0d;
pub const XK_ESCAPE: KeySym = 0xff1b;
pub const XK_HOME: KeySym = 0xff50;
pub const XK_LEFT: KeySym = 0xff51;
pub const XK_UP: KeySym = 0xff52;
pub const XK_RIGHT: KeySym = 0xff53;
pub const XK_DOWN: KeySym = 0xff54;
pub const XK_PRIOR: KeySym = 0xff55;
pub const XK_NEXT: KeySym = 0xff56;
pub const XK_END: KeySym = 0xff57;
pub const XK_INSERT: KeySym = 0xff63;
pub const XK_F1: KeySym = 0xffbe;
pub const XK_F35: KeySym = 0xffe0;
pub const XK_DELETE: KeySym = 0xffff;

/// Returns the X11 KeySym for function key `n` (`1..=35`).
pub const fn xk_fn(n: u32) -> KeySym {
    XK_F1 + (n - 1)
}

/// VLC key codes from `include/vlc_actions.h`.
pub const KEY_ENTER: u32 = 0x0D;
pub const KEY_ESC: u32 = 0x1B;
pub const KEY_LEFT: u32 = 0x0020_0000;
pub const KEY_RIGHT: u32 = 0x0021_0000;
pub const KEY_UP: u32 = 0x0022_0000;
pub const KEY_DOWN: u32 = 0x0023_0000;
pub const KEY_HOME: u32 = 0x0047_0000;
pub const KEY_END: u32 = 0x0048_0000;
pub const KEY_INSERT: u32 = 0x0049_0000;
pub const KEY_DELETE: u32 = 0x004A_0000;
pub const KEY_PAGEUP: u32 = 0x004C_0000;
pub const KEY_PAGEDOWN: u32 = 0x004D_0000;

/// `KEY_F(n)` macro from `include/vlc_actions.h`.
pub const fn key_f(n: u32) -> u32 {
    0x0023_0000 + (n << 16)
}

/// Mouse buttons corresponding to `EvtMouse::ButtonType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}

/// Mouse actions corresponding to `EvtMouse::ActionType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MouseAction {
    Down,
    Up,
    DblClick,
}

/// Scroll directions corresponding to `EvtScroll::Direction_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ScrollDirection {
    Up,
    Down,
}

/// Key action state corresponding to `EvtKey::ActionType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum KeyAction {
    Down,
    Up,
}

/// Dispatched skins2 window event (`EvtRefresh`, `EvtFocus`, `EvtMotion`,
/// `EvtLeave`, `EvtMouse`, `EvtScroll`, `EvtKey`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SkinEvent {
    Refresh {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    Focus {
        focused: bool,
    },
    Motion {
        x: i32,
        y: i32,
    },
    Leave,
    Mouse {
        x: i32,
        y: i32,
        button: MouseButton,
        action: MouseAction,
        mod_mask: u32,
    },
    Scroll {
        x: i32,
        y: i32,
        direction: ScrollDirection,
        mod_mask: u32,
    },
    Key {
        key: u32,
        action: KeyAction,
        mod_mask: u32,
    },
}

/// X11 event model covering every `XEvent` branch handled in `X11Loop::handleX11Event`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum X11Event {
    ClientMessage {
        window: WindowId,
        message_type: AtomId,
        data_l: [i64; 5],
    },
    Expose {
        window: WindowId,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    FocusIn {
        window: WindowId,
    },
    FocusOut {
        window: WindowId,
    },
    MotionNotify {
        window: WindowId,
    },
    LeaveNotify {
        window: WindowId,
    },
    ButtonPress {
        window: WindowId,
        x: i32,
        y: i32,
        button: u32,
        state: u32,
    },
    ButtonRelease {
        window: WindowId,
        x: i32,
        y: i32,
        button: u32,
        state: u32,
    },
    KeyPress {
        window: WindowId,
        keysym: KeySym,
        state: u32,
    },
    KeyRelease {
        window: WindowId,
        keysym: KeySym,
        state: u32,
    },
    SelectionNotify {
        requestor: WindowId,
        property: AtomId,
    },
    ReparentNotify {
        window: WindowId,
    },
    UnmapNotify {
        window: WindowId,
    },
    ConfigureNotify {
        window: WindowId,
    },
    DestroyNotify {
        window: WindowId,
    },
}

impl X11Event {
    /// Returns the X11 window associated with the event (`event.xany.window`).
    pub fn window(&self) -> WindowId {
        match *self {
            Self::ClientMessage { window, .. }
            | Self::Expose { window, .. }
            | Self::FocusIn { window }
            | Self::FocusOut { window }
            | Self::MotionNotify { window }
            | Self::LeaveNotify { window }
            | Self::ButtonPress { window, .. }
            | Self::ButtonRelease { window, .. }
            | Self::KeyPress { window, .. }
            | Self::KeyRelease { window, .. }
            | Self::ReparentNotify { window }
            | Self::UnmapNotify { window }
            | Self::ConfigureNotify { window }
            | Self::DestroyNotify { window } => window,
            Self::SelectionNotify { requestor, .. } => requestor,
        }
    }
}

/// Platform abstraction representing `X11Display`, `X11Factory`, `X11TimerLoop`,
/// `GenericWindow` dispatch, `X11DragDrop` dispatch, and VLC runtime hooks.
pub trait X11Platform {
    /// Number of pending X11 events (`XPending(XDISPLAY)`).
    fn pending_events(&self) -> usize;

    /// Pops the next X11 event (`XNextEvent(XDISPLAY, &event)`).
    fn next_event(&mut self) -> Option<X11Event>;

    /// Waits for and executes the next timer (`pTimerLoop->waitNextTimer()`).
    fn wait_next_timer(&mut self);

    /// Returns the dummy main window ID (`m_rDisplay.getMainWindow()`).
    fn main_window(&self) -> WindowId;

    /// Interns an X11 atom by name (`XInternAtom`).
    fn intern_atom(&mut self, name: &str, only_if_exists: bool) -> AtomId;

    /// Resolves an atom ID to its name (`XGetAtomName`).
    fn get_atom_name(&self, atom: AtomId) -> Option<String>;

    /// Signals VLC to quit (`libvlc_Quit`).
    fn quit_libvlc(&mut self);

    /// Returns `true` if `window` exists in `m_windowMap`.
    fn has_window(&self, window: WindowId) -> bool;

    /// Dispatches a translated skins2 event to `GenericWindow::processEvent`.
    fn process_window_event(&mut self, window: WindowId, event: &SkinEvent);

    /// Notifies `GenericWindow::onDestroyed` on `DestroyNotify`.
    fn on_window_destroyed(&mut self, window: WindowId);

    /// Queries the current mouse coordinates (`pFactory->getMousePos`).
    fn mouse_pos(&self) -> (i32, i32);

    /// Updates the current pointer window (`pFactory->setPointerWindow`).
    fn set_pointer_window(&mut self, window: WindowId);

    /// Returns current monotonic VLC tick (`vlc_tick_now()`).
    fn tick_now(&self) -> VlcTick;

    /// Returns `true` if `window` has an associated `X11DragDrop` in `m_dndMap`.
    fn has_dnd(&self, window: WindowId) -> bool;

    /// Dispatches `X11DragDrop::dndEnter`.
    fn dnd_enter(&mut self, window: WindowId, data: &[i64; 5]);

    /// Dispatches `X11DragDrop::dndPosition`.
    fn dnd_position(&mut self, window: WindowId, data: &[i64; 5]);

    /// Dispatches `X11DragDrop::dndLeave`.
    fn dnd_leave(&mut self, window: WindowId, data: &[i64; 5]);

    /// Dispatches `X11DragDrop::dndDrop`.
    fn dnd_drop(&mut self, window: WindowId, data: &[i64; 5]);

    /// Dispatches `X11DragDrop::dndSelectionNotify`.
    fn dnd_selection_notify(&mut self, window: WindowId);

    /// Emits a debug log message (`msg_Dbg`).
    fn log_debug(&mut self, msg: &str);

    /// Emits an error log message (`msg_Err`).
    fn log_error(&mut self, msg: &str);
}

/// Main event loop for X11 skins2 (`X11Loop`).
#[derive(Debug, Clone)]
pub struct X11Loop {
    exit: bool,
    last_click_time: VlcTick,
    last_click_pos_x: i32,
    last_click_pos_y: i32,
    dbl_click_delay: VlcTick,
    keymap: HashMap<KeySym, u32>,
}

impl Default for X11Loop {
    fn default() -> Self {
        Self::new()
    }
}

impl X11Loop {
    /// Creates a new `X11Loop` and initializes the X11-to-VLC keymap.
    pub fn new() -> Self {
        Self {
            exit: false,
            last_click_time: 0,
            last_click_pos_x: 0,
            last_click_pos_y: 0,
            dbl_click_delay: DBL_CLICK_DELAY,
            keymap: Self::build_keymap(),
        }
    }

    /// Builds the special-key mapping from X11 `KeySym` to VLC key codes.
    pub fn build_keymap() -> HashMap<KeySym, u32> {
        let mut map = HashMap::with_capacity(48);
        for n in 1..=35 {
            map.insert(xk_fn(n), key_f(n));
        }
        map.insert(XK_RETURN, KEY_ENTER);
        map.insert(XK_ESCAPE, KEY_ESC);
        map.insert(XK_LEFT, KEY_LEFT);
        map.insert(XK_RIGHT, KEY_RIGHT);
        map.insert(XK_UP, KEY_UP);
        map.insert(XK_DOWN, KEY_DOWN);
        map.insert(XK_HOME, KEY_HOME);
        map.insert(XK_END, KEY_END);
        map.insert(XK_PRIOR, KEY_PAGEUP);
        map.insert(XK_NEXT, KEY_PAGEDOWN);
        map.insert(XK_DELETE, KEY_DELETE);
        map.insert(XK_INSERT, KEY_INSERT);
        map
    }

    /// Translates an X11 `KeySym` to a VLC key code.
    pub fn keysym_to_vlc_key(&self, keysym: KeySym) -> u32 {
        self.keymap.get(&keysym).copied().unwrap_or(keysym)
    }

    /// Translates an X11 modifier state bitmask to `EvtInput` modifier flags.
    pub const fn x11_mod_to_mod(state: u32) -> u32 {
        let mut mod_mask = K_MOD_NONE;
        if (state & X11_MOD1_MASK) != 0 {
            mod_mask |= K_MOD_ALT;
        }
        if (state & X11_CONTROL_MASK) != 0 {
            mod_mask |= K_MOD_CTRL;
        }
        if (state & X11_SHIFT_MASK) != 0 {
            mod_mask |= K_MOD_SHIFT;
        }
        mod_mask
    }

    /// Returns whether the loop has been signaled to exit.
    pub const fn is_exiting(&self) -> bool {
        self.exit
    }

    /// Signals the main loop to exit (`X11Loop::exit`).
    pub fn exit(&mut self) {
        self.exit = true;
    }

    /// Runs the main X11 event and timer loop (`X11Loop::run`).
    pub fn run(&mut self, platform: &mut impl X11Platform) {
        while !self.exit {
            let mut n_pending = platform.pending_events();
            while !self.exit && n_pending > 0 {
                self.handle_x11_event(platform);
                n_pending = platform.pending_events();
            }

            if !self.exit {
                platform.wait_next_timer();
            }
        }
    }

    /// Reads and dispatches the next X11 event (`X11Loop::handleX11Event`).
    ///
    /// Returns `true` if an event was dequeued, or `false` if none was available.
    pub fn handle_x11_event(&mut self, platform: &mut impl X11Platform) -> bool {
        let Some(event) = platform.next_event() else {
            return false;
        };

        let win = event.window();
        if win == platform.main_window() {
            if let X11Event::ClientMessage {
                message_type,
                data_l,
                ..
            } = event
            {
                let wm_protocols = platform.intern_atom("WM_PROTOCOLS", false);
                let wm_delete = platform.intern_atom("WM_DELETE_WINDOW", false);
                if message_type == wm_protocols && (data_l[0] as AtomId) == wm_delete {
                    platform.log_debug("Received WM_DELETE_WINDOW message");
                    platform.quit_libvlc();
                }
            }
            return true;
        }

        if !platform.has_window(win) {
            return true;
        }

        match event {
            X11Event::Expose {
                x,
                y,
                width,
                height,
                ..
            } => {
                platform.process_window_event(
                    win,
                    &SkinEvent::Refresh {
                        x,
                        y,
                        width,
                        height,
                    },
                );
            }
            X11Event::FocusIn { .. } => {
                platform.process_window_event(win, &SkinEvent::Focus { focused: true });
            }
            X11Event::FocusOut { .. } => {
                platform.process_window_event(win, &SkinEvent::Focus { focused: false });
            }
            X11Event::MotionNotify { .. } => {
                // Don't trust the position in the event; query current coordinates.
                let (x, y) = platform.mouse_pos();
                platform.set_pointer_window(win);
                platform.process_window_event(win, &SkinEvent::Motion { x, y });
            }
            X11Event::LeaveNotify { .. } => {
                platform.process_window_event(win, &SkinEvent::Leave);
            }
            X11Event::ButtonPress {
                x,
                y,
                button,
                state,
                ..
            } => {
                self.dispatch_button_event(platform, win, x, y, button, state, true);
            }
            X11Event::ButtonRelease {
                x,
                y,
                button,
                state,
                ..
            } => {
                self.dispatch_button_event(platform, win, x, y, button, state, false);
            }
            X11Event::KeyPress { keysym, state, .. } => {
                let key = self.keysym_to_vlc_key(keysym);
                let mod_mask = Self::x11_mod_to_mod(state);
                platform.process_window_event(
                    win,
                    &SkinEvent::Key {
                        key,
                        action: KeyAction::Down,
                        mod_mask,
                    },
                );
            }
            X11Event::KeyRelease { keysym, state, .. } => {
                let key = self.keysym_to_vlc_key(keysym);
                let mod_mask = Self::x11_mod_to_mod(state);
                platform.process_window_event(
                    win,
                    &SkinEvent::Key {
                        key,
                        action: KeyAction::Up,
                        mod_mask,
                    },
                );
            }
            X11Event::ClientMessage {
                message_type,
                data_l,
                ..
            } => {
                let Some(type_name) = platform.get_atom_name(message_type) else {
                    return true;
                };
                if !platform.has_dnd(win) {
                    platform.log_error("no associated D&D object");
                    return true;
                }
                match type_name.as_str() {
                    "XdndEnter" => platform.dnd_enter(win, &data_l),
                    "XdndPosition" => platform.dnd_position(win, &data_l),
                    "XdndLeave" => platform.dnd_leave(win, &data_l),
                    "XdndDrop" => platform.dnd_drop(win, &data_l),
                    _ => {}
                }
            }
            X11Event::SelectionNotify {
                requestor,
                property,
            } => {
                if property == ATOM_NONE {
                    platform.log_error("Conversion failed for Drag&Drop");
                    return true;
                }
                if !platform.has_dnd(requestor) {
                    platform.log_error("no associated D&D object");
                    return true;
                }
                platform.dnd_selection_notify(requestor);
            }
            X11Event::ReparentNotify { .. }
            | X11Event::UnmapNotify { .. }
            | X11Event::ConfigureNotify { .. } => {}
            X11Event::DestroyNotify { .. } => {
                platform.on_window_destroyed(win);
            }
        }

        true
    }

    #[allow(clippy::too_many_arguments)]
    fn dispatch_button_event(
        &mut self,
        platform: &mut impl X11Platform,
        win: WindowId,
        x: i32,
        y: i32,
        button: u32,
        state: u32,
        is_press: bool,
    ) {
        let mut action = if is_press {
            MouseAction::Down
        } else {
            MouseAction::Up
        };
        let mod_mask = Self::x11_mod_to_mod(state);

        // Check for double clicks on left mouse button press.
        if is_press && button == 1 {
            let time = platform.tick_now();
            let (mx, my) = platform.mouse_pos();
            if time.saturating_sub(self.last_click_time) < self.dbl_click_delay
                && mx == self.last_click_pos_x
                && my == self.last_click_pos_y
            {
                self.last_click_time = 0;
                action = MouseAction::DblClick;
            } else {
                self.last_click_time = time;
                self.last_click_pos_x = mx;
                self.last_click_pos_y = my;
            }
        }

        match button {
            1 => platform.process_window_event(
                win,
                &SkinEvent::Mouse {
                    x,
                    y,
                    button: MouseButton::Left,
                    action,
                    mod_mask,
                },
            ),
            2 => platform.process_window_event(
                win,
                &SkinEvent::Mouse {
                    x,
                    y,
                    button: MouseButton::Middle,
                    action,
                    mod_mask,
                },
            ),
            3 => platform.process_window_event(
                win,
                &SkinEvent::Mouse {
                    x,
                    y,
                    button: MouseButton::Right,
                    action,
                    mod_mask,
                },
            ),
            4 if is_press => platform.process_window_event(
                win,
                &SkinEvent::Scroll {
                    x,
                    y,
                    direction: ScrollDirection::Up,
                    mod_mask,
                },
            ),
            5 if is_press => platform.process_window_event(
                win,
                &SkinEvent::Scroll {
                    x,
                    y,
                    direction: ScrollDirection::Down,
                    mod_mask,
                },
            ),
            _ => {}
        }
    }
}

/// Singleton lifecycle holder mirroring `X11Loop::instance` / `X11Loop::destroy`.
#[derive(Debug, Default)]
pub struct X11LoopManager {
    instance: Option<X11Loop>,
}

impl X11LoopManager {
    /// Creates an empty loop manager.
    pub const fn new() -> Self {
        Self { instance: None }
    }

    /// Returns the singleton `X11Loop`, creating it if absent (`X11Loop::instance`).
    pub fn instance(&mut self) -> &mut X11Loop {
        self.instance.get_or_insert_with(X11Loop::new)
    }

    /// Destroys the singleton `X11Loop` (`X11Loop::destroy`).
    pub fn destroy(&mut self) {
        self.instance = None;
    }

    /// Returns whether an `X11Loop` instance currently exists.
    pub const fn has_instance(&self) -> bool {
        self.instance.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashSet, VecDeque};

    struct MockX11Platform {
        main_win: WindowId,
        windows: HashSet<WindowId>,
        dnd_windows: HashSet<WindowId>,
        atoms: HashMap<String, AtomId>,
        atom_names: HashMap<AtomId, String>,
        next_atom: AtomId,
        queue: VecDeque<X11Event>,
        mouse: (i32, i32),
        pointer_window: Option<WindowId>,
        now: VlcTick,
        quit_called: bool,
        timer_waits: usize,
        dispatched: Vec<(WindowId, SkinEvent)>,
        destroyed: Vec<WindowId>,
        dnd_calls: Vec<(&'static str, WindowId, [i64; 5])>,
        debug_logs: Vec<String>,
        error_logs: Vec<String>,
    }

    impl MockX11Platform {
        fn new(main_win: WindowId) -> Self {
            Self {
                main_win,
                windows: HashSet::new(),
                dnd_windows: HashSet::new(),
                atoms: HashMap::new(),
                atom_names: HashMap::new(),
                next_atom: 1,
                queue: VecDeque::new(),
                mouse: (0, 0),
                pointer_window: None,
                now: 1_000_000,
                quit_called: false,
                timer_waits: 0,
                dispatched: Vec::new(),
                destroyed: Vec::new(),
                dnd_calls: Vec::new(),
                debug_logs: Vec::new(),
                error_logs: Vec::new(),
            }
        }

        fn register_atom(&mut self, name: &str) -> AtomId {
            if let Some(&id) = self.atoms.get(name) {
                return id;
            }
            let id = self.next_atom;
            self.next_atom += 1;
            self.atoms.insert(name.to_string(), id);
            self.atom_names.insert(id, name.to_string());
            id
        }
    }

    impl X11Platform for MockX11Platform {
        fn pending_events(&self) -> usize {
            self.queue.len()
        }

        fn next_event(&mut self) -> Option<X11Event> {
            self.queue.pop_front()
        }

        fn wait_next_timer(&mut self) {
            self.timer_waits += 1;
        }

        fn main_window(&self) -> WindowId {
            self.main_win
        }

        fn intern_atom(&mut self, name: &str, only_if_exists: bool) -> AtomId {
            if let Some(&id) = self.atoms.get(name) {
                return id;
            }
            if only_if_exists {
                ATOM_NONE
            } else {
                self.register_atom(name)
            }
        }

        fn get_atom_name(&self, atom: AtomId) -> Option<String> {
            self.atom_names.get(&atom).cloned()
        }

        fn quit_libvlc(&mut self) {
            self.quit_called = true;
        }

        fn has_window(&self, window: WindowId) -> bool {
            self.windows.contains(&window)
        }

        fn process_window_event(&mut self, window: WindowId, event: &SkinEvent) {
            self.dispatched.push((window, event.clone()));
        }

        fn on_window_destroyed(&mut self, window: WindowId) {
            self.destroyed.push(window);
        }

        fn mouse_pos(&self) -> (i32, i32) {
            self.mouse
        }

        fn set_pointer_window(&mut self, window: WindowId) {
            self.pointer_window = Some(window);
        }

        fn tick_now(&self) -> VlcTick {
            self.now
        }

        fn has_dnd(&self, window: WindowId) -> bool {
            self.dnd_windows.contains(&window)
        }

        fn dnd_enter(&mut self, window: WindowId, data: &[i64; 5]) {
            self.dnd_calls.push(("enter", window, *data));
        }

        fn dnd_position(&mut self, window: WindowId, data: &[i64; 5]) {
            self.dnd_calls.push(("position", window, *data));
        }

        fn dnd_leave(&mut self, window: WindowId, data: &[i64; 5]) {
            self.dnd_calls.push(("leave", window, *data));
        }

        fn dnd_drop(&mut self, window: WindowId, data: &[i64; 5]) {
            self.dnd_calls.push(("drop", window, *data));
        }

        fn dnd_selection_notify(&mut self, window: WindowId) {
            self.dnd_calls.push(("selection", window, [0; 5]));
        }

        fn log_debug(&mut self, msg: &str) {
            self.debug_logs.push(msg.to_string());
        }

        fn log_error(&mut self, msg: &str) {
            self.error_logs.push(msg.to_string());
        }
    }

    #[test]
    fn keymap_and_modifiers_match_vlc() {
        let loop_obj = X11Loop::new();
        assert_eq!(loop_obj.keysym_to_vlc_key(XK_F1), key_f(1));
        assert_eq!(loop_obj.keysym_to_vlc_key(XK_F35), key_f(35));
        assert_eq!(loop_obj.keysym_to_vlc_key(XK_RETURN), KEY_ENTER);
        assert_eq!(loop_obj.keysym_to_vlc_key(XK_ESCAPE), KEY_ESC);
        assert_eq!(loop_obj.keysym_to_vlc_key(XK_PRIOR), KEY_PAGEUP);
        assert_eq!(loop_obj.keysym_to_vlc_key(XK_NEXT), KEY_PAGEDOWN);
        assert_eq!(loop_obj.keysym_to_vlc_key(XK_DELETE), KEY_DELETE);
        assert_eq!(loop_obj.keysym_to_vlc_key(XK_INSERT), KEY_INSERT);
        // Unmapped keysyms (e.g. ASCII 'a') pass through unchanged.
        assert_eq!(loop_obj.keysym_to_vlc_key(b'a' as u32), b'a' as u32);

        assert_eq!(X11Loop::x11_mod_to_mod(0), K_MOD_NONE);
        assert_eq!(
            X11Loop::x11_mod_to_mod(X11_MOD1_MASK | X11_CONTROL_MASK | X11_SHIFT_MASK),
            K_MOD_ALT | K_MOD_CTRL | K_MOD_SHIFT
        );
    }

    #[test]
    fn double_click_and_scroll_dispatch() {
        let mut loop_obj = X11Loop::new();
        let mut plat = MockX11Platform::new(1);
        plat.windows.insert(10);
        plat.mouse = (120, 240);

        // First left click at t = 1_000_000 -> Down
        plat.queue.push_back(X11Event::ButtonPress {
            window: 10,
            x: 12,
            y: 24,
            button: 1,
            state: X11_SHIFT_MASK,
        });
        assert!(loop_obj.handle_x11_event(&mut plat));

        // Second left click 200ms later at same pos -> DblClick
        plat.now += 200_000;
        plat.queue.push_back(X11Event::ButtonPress {
            window: 10,
            x: 12,
            y: 24,
            button: 1,
            state: 0,
        });
        assert!(loop_obj.handle_x11_event(&mut plat));

        // Third left click immediately at same pos -> Down (reset after dblclick)
        plat.now += 50_000;
        plat.queue.push_back(X11Event::ButtonPress {
            window: 10,
            x: 12,
            y: 24,
            button: 1,
            state: 0,
        });
        assert!(loop_obj.handle_x11_event(&mut plat));

        // Scroll up on press dispatches, scroll up on release does not.
        plat.queue.push_back(X11Event::ButtonPress {
            window: 10,
            x: 5,
            y: 6,
            button: 4,
            state: X11_CONTROL_MASK,
        });
        plat.queue.push_back(X11Event::ButtonRelease {
            window: 10,
            x: 5,
            y: 6,
            button: 4,
            state: 0,
        });
        assert!(loop_obj.handle_x11_event(&mut plat));
        assert!(loop_obj.handle_x11_event(&mut plat));

        assert_eq!(
            plat.dispatched,
            vec![
                (
                    10,
                    SkinEvent::Mouse {
                        x: 12,
                        y: 24,
                        button: MouseButton::Left,
                        action: MouseAction::Down,
                        mod_mask: K_MOD_SHIFT,
                    }
                ),
                (
                    10,
                    SkinEvent::Mouse {
                        x: 12,
                        y: 24,
                        button: MouseButton::Left,
                        action: MouseAction::DblClick,
                        mod_mask: K_MOD_NONE,
                    }
                ),
                (
                    10,
                    SkinEvent::Mouse {
                        x: 12,
                        y: 24,
                        button: MouseButton::Left,
                        action: MouseAction::Down,
                        mod_mask: K_MOD_NONE,
                    }
                ),
                (
                    10,
                    SkinEvent::Scroll {
                        x: 5,
                        y: 6,
                        direction: ScrollDirection::Up,
                        mod_mask: K_MOD_CTRL,
                    }
                ),
            ]
        );
    }

    #[test]
    fn wm_delete_and_window_events() {
        let mut loop_obj = X11Loop::new();
        let mut plat = MockX11Platform::new(1);
        let wm_proto = plat.register_atom("WM_PROTOCOLS");
        let wm_del = plat.register_atom("WM_DELETE_WINDOW");
        plat.windows.insert(20);
        plat.mouse = (77, 88);

        plat.queue.push_back(X11Event::ClientMessage {
            window: 1,
            message_type: wm_proto,
            data_l: [wm_del as i64, 0, 0, 0, 0],
        });
        plat.queue.push_back(X11Event::MotionNotify { window: 20 });
        plat.queue.push_back(X11Event::DestroyNotify { window: 20 });
        // Unknown window should be ignored.
        plat.queue.push_back(X11Event::FocusIn { window: 999 });

        while loop_obj.handle_x11_event(&mut plat) {}

        assert!(plat.quit_called);
        assert_eq!(plat.debug_logs, vec!["Received WM_DELETE_WINDOW message"]);
        assert_eq!(plat.pointer_window, Some(20));
        assert_eq!(plat.dispatched, vec![(20, SkinEvent::Motion { x: 77, y: 88 })]);
        assert_eq!(plat.destroyed, vec![20]);
    }

    #[test]
    fn dnd_and_singleton_lifecycle() {
        let mut mgr = X11LoopManager::new();
        assert!(!mgr.has_instance());
        let _ = mgr.instance();
        assert!(mgr.has_instance());
        let loop_obj = mgr.instance();

        let mut plat = MockX11Platform::new(1);
        plat.windows.insert(30);
        plat.dnd_windows.insert(30);
        let enter_atom = plat.register_atom("XdndEnter");
        let drop_atom = plat.register_atom("XdndDrop");

        plat.queue.push_back(X11Event::ClientMessage {
            window: 30,
            message_type: enter_atom,
            data_l: [1, 2, 3, 4, 5],
        });
        plat.queue.push_back(X11Event::ClientMessage {
            window: 30,
            message_type: drop_atom,
            data_l: [9, 8, 7, 6, 5],
        });
        plat.queue.push_back(X11Event::SelectionNotify {
            requestor: 30,
            property: 42,
        });
        plat.queue.push_back(X11Event::SelectionNotify {
            requestor: 30,
            property: ATOM_NONE,
        });

        while loop_obj.handle_x11_event(&mut plat) {}

        assert_eq!(
            plat.dnd_calls,
            vec![
                ("enter", 30, [1, 2, 3, 4, 5]),
                ("drop", 30, [9, 8, 7, 6, 5]),
                ("selection", 30, [0; 5]),
            ]
        );
        assert_eq!(plat.error_logs, vec!["Conversion failed for Drag&Drop"]);

        loop_obj.exit();
        assert!(loop_obj.is_exiting());
        loop_obj.run(&mut plat);
        assert_eq!(plat.timer_waits, 0);

        mgr.destroy();
        assert!(!mgr.has_instance());
    }
}
