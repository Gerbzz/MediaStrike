//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/x11/x11_loop.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/x11/x11_loop.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::collections::{BTreeMap, VecDeque};

use crate::prelude::*;

/// X11 `KeySym` identifier (`unsigned long` in `<X11/Xlib.h>`).
pub type KeySym = u64;

/// Ordered map associating special (non-ASCII) X11 virtual key codes with
/// internal VLC key codes (`X11Loop::keymap_t`).
pub type KeyMap = BTreeMap<KeySym, i32>;

/// Default maximum interval between left-clicks for a double-click, in microseconds
/// (`X11Loop::m_dblClickDelay` = `400000` µs).
pub const DEFAULT_DBL_CLICK_DELAY_US: VlcTick = 400_000;

/// X11 `ShiftMask` modifier bit (`<X11/X.h>`).
pub const X11_SHIFT_MASK: u32 = 1 << 0;
/// X11 `ControlMask` modifier bit (`<X11/X.h>`).
pub const X11_CONTROL_MASK: u32 = 1 << 2;
/// X11 `Mod1Mask` (Alt) modifier bit (`<X11/X.h>`).
pub const X11_MOD1_MASK: u32 = 1 << 3;

/// VLC skins2 input modifier flags (`EvtInput::kMod*`).
pub const MOD_NONE: u32 = 0;
pub const MOD_ALT: u32 = 1;
pub const MOD_CTRL: u32 = 2;
pub const MOD_SHIFT: u32 = 4;

/// Standard X11 `XK_*` keysym constants used in `X11Loop`'s special key map.
pub mod x11_keysym {
    use super::KeySym;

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
    pub const XK_F12: KeySym = 0xffc9;
    pub const XK_F35: KeySym = 0xffe0;
    pub const XK_DELETE: KeySym = 0xffff;
}

/// VLC key code constants matching `<vlc_actions.h>` for `X11Loop::m_keymap`.
pub mod vlc_key {
    pub const KEY_MODIFIER_SHIFT: i32 = 0x0100_0000;
    pub const KEY_MODIFIER_ALT: i32 = 0x0200_0000;
    pub const KEY_MODIFIER_CTRL: i32 = 0x0400_0000;

    pub const KEY_LEFT: i32 = 0x0021_0000;
    pub const KEY_RIGHT: i32 = 0x0022_0000;
    pub const KEY_UP: i32 = 0x0023_0000;
    pub const KEY_DOWN: i32 = 0x0024_0000;
    pub const KEY_HOME: i32 = 0x0025_0000;
    pub const KEY_END: i32 = 0x0026_0000;
    pub const KEY_INSERT: i32 = 0x0027_0000;
    pub const KEY_DELETE: i32 = 0x0028_0000;
    pub const KEY_PAGEUP: i32 = 0x0029_0000;
    pub const KEY_PAGEDOWN: i32 = 0x002a_0000;
    pub const KEY_ENTER: i32 = 0x000d;
    pub const KEY_ESC: i32 = 0x001b;

    pub const fn key_f(n: i32) -> i32 {
        0x0030_0000 + (n << 16)
    }

    pub const KEY_F1: i32 = key_f(1);
    pub const KEY_F12: i32 = key_f(12);
}

/// Abstract main event loop interface (`OSLoop` in `../src/os_loop.hpp`).
pub trait OsLoop {
    /// Enter the main event loop.
    fn run(&mut self) -> VlcResult<()>;

    /// Signal the main event loop to exit.
    fn exit(&mut self);
}

/// Opaque interface thread handle corresponding to `intf_thread_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IntfThread {
    pub id: u64,
    pub quit_requested: bool,
}

impl IntfThread {
    pub const fn new(id: u64) -> Self {
        Self {
            id,
            quit_requested: false,
        }
    }
}

/// Forward-declared X11 display handle (`class X11Display`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct X11Display {
    pub main_window: u64,
    pub screen: i32,
}

impl X11Display {
    pub const fn new(main_window: u64, screen: i32) -> Self {
        Self {
            main_window,
            screen,
        }
    }
}

/// Forward-declared skins2 window descriptor (`class GenericWindow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericWindow {
    pub window_id: u64,
    pub title: String,
    pub destroyed: bool,
}

impl GenericWindow {
    pub fn new(window_id: u64, title: impl Into<String>) -> Self {
        Self {
            window_id,
            title: title.into(),
            destroyed: false,
        }
    }
}

/// Queued X11 event abstraction processed by `X11Loop::handle_x11_event`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum X11QueuedEvent {
    Expose {
        window: u64,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    Focus {
        window: u64,
        focused: bool,
    },
    Motion {
        window: u64,
        x: i32,
        y: i32,
    },
    Leave {
        window: u64,
    },
    ButtonPress {
        window: u64,
        button: u32,
        x: i32,
        y: i32,
        state: u32,
        time: VlcTick,
    },
    ButtonRelease {
        window: u64,
        button: u32,
        x: i32,
        y: i32,
        state: u32,
    },
    Key {
        window: u64,
        keysym: KeySym,
        pressed: bool,
        state: u32,
    },
    WmDeleteWindow {
        window: u64,
    },
    DestroyNotify {
        window: u64,
    },
}

/// Outcome of handling a single queued X11 event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandledEventOutcome {
    QuitRequested,
    WindowDestroyed(u64),
    Dispatched {
        window: u64,
        double_click: bool,
        vlc_key: Option<i32>,
        modifiers: u32,
    },
    Ignored,
}

/// Main event loop for X11 (`class X11Loop : public OSLoop`).
#[derive(Debug, Clone)]
pub struct X11Loop {
    /// Interface context (`intf_thread_t *`).
    pub intf: IntfThread,
    /// X11 Display (`X11Display &m_rDisplay`).
    pub display: X11Display,
    /// Flag set on exit (`bool m_exit`).
    exit_flag: bool,
    /// Date of the last left-click (`vlc_tick_t m_lastClickTime`).
    last_click_time: VlcTick,
    /// Coordinates of the last left-click (`m_lastClickPosX`, `m_lastClickPosY`).
    last_click_pos_x: i32,
    last_click_pos_y: i32,
    /// Maximum interval between clicks for a double-click in microseconds (`m_dblClickDelay`).
    dbl_click_delay: VlcTick,
    /// Map associating non-ASCII X11 virtual key codes with internal VLC key codes (`m_keymap`).
    keymap: KeyMap,
    /// Pending X11 events to drain in `run()` / `handle_x11_event()`.
    pending_events: VecDeque<X11QueuedEvent>,
    /// Last processed event outcomes for inspection.
    processed_count: usize,
}

impl X11Loop {
    /// Construct a new `X11Loop` (`X11Loop::X11Loop(intf_thread_t *pIntf, X11Display &rDisplay)`).
    pub fn new(intf: IntfThread, display: X11Display) -> Self {
        Self {
            intf,
            display,
            exit_flag: false,
            last_click_time: VLC_TICK_INVALID,
            last_click_pos_x: 0,
            last_click_pos_y: 0,
            dbl_click_delay: DEFAULT_DBL_CLICK_DELAY_US,
            keymap: Self::build_default_keymap(),
            pending_events: VecDeque::new(),
            processed_count: 0,
        }
    }

    /// Get or create the singleton `X11Loop` instance in `slot` (`X11Loop::instance`).
    pub fn instance<'a>(
        slot: &'a mut Option<Box<Self>>,
        intf: IntfThread,
        display: X11Display,
    ) -> &'a mut Self {
        slot.get_or_insert_with(|| Box::new(Self::new(intf, display)))
    }

    /// Destroy the singleton `X11Loop` instance in `slot` (`X11Loop::destroy`).
    pub fn destroy(slot: &mut Option<Box<Self>>) {
        *slot = None;
    }

    /// Build the default X11 `KeySym` -> VLC key code map (`X11Loop::m_keymap`).
    pub fn build_default_keymap() -> KeyMap {
        let mut map = KeyMap::new();
        for n in 1..=35 {
            let xk = x11_keysym::XK_F1 + u64::from((n - 1) as u32);
            map.insert(xk, vlc_key::key_f(n));
        }
        map.insert(x11_keysym::XK_RETURN, vlc_key::KEY_ENTER);
        map.insert(x11_keysym::XK_ESCAPE, vlc_key::KEY_ESC);
        map.insert(x11_keysym::XK_LEFT, vlc_key::KEY_LEFT);
        map.insert(x11_keysym::XK_RIGHT, vlc_key::KEY_RIGHT);
        map.insert(x11_keysym::XK_UP, vlc_key::KEY_UP);
        map.insert(x11_keysym::XK_DOWN, vlc_key::KEY_DOWN);
        map.insert(x11_keysym::XK_HOME, vlc_key::KEY_HOME);
        map.insert(x11_keysym::XK_END, vlc_key::KEY_END);
        map.insert(x11_keysym::XK_PRIOR, vlc_key::KEY_PAGEUP);
        map.insert(x11_keysym::XK_NEXT, vlc_key::KEY_PAGEDOWN);
        map.insert(x11_keysym::XK_DELETE, vlc_key::KEY_DELETE);
        map.insert(x11_keysym::XK_INSERT, vlc_key::KEY_INSERT);
        map
    }

    /// Translate X11 `KeySym`s to VLC key codes (`X11Loop::keysymToVlcKey`).
    ///
    /// Mirrors upstream inline logic: returns mapped key if present in `keymap`,
    /// otherwise returns `keysym` directly as `i32`.
    pub fn keysym_to_vlc_key_in(keymap: &KeyMap, keysym: KeySym) -> i32 {
        keymap
            .get(&keysym)
            .copied()
            .unwrap_or_else(|| i32::try_from(keysym).unwrap_or(i32::MAX))
    }

    /// Translate an X11 `KeySym` using this loop's keymap.
    pub fn keysym_to_vlc_key(&self, keysym: KeySym) -> i32 {
        Self::keysym_to_vlc_key_in(&self.keymap, keysym)
    }

    /// Translate X11 modifier state mask to VLC skins2 modifier flags (`X11Loop::X11ModToMod`).
    pub const fn x11_mod_to_mod(state: u32) -> u32 {
        let mut mod_flags = MOD_NONE;
        if (state & X11_MOD1_MASK) != 0 {
            mod_flags |= MOD_ALT;
        }
        if (state & X11_CONTROL_MASK) != 0 {
            mod_flags |= MOD_CTRL;
        }
        if (state & X11_SHIFT_MASK) != 0 {
            mod_flags |= MOD_SHIFT;
        }
        mod_flags
    }

    /// Whether `exit()` has been called.
    pub const fn is_exiting(&self) -> bool {
        self.exit_flag
    }

    /// Configured double-click interval in microseconds.
    pub const fn dbl_click_delay(&self) -> VlcTick {
        self.dbl_click_delay
    }

    /// Override double-click interval in microseconds.
    pub fn set_dbl_click_delay(&mut self, delay_us: VlcTick) -> VlcResult<()> {
        if delay_us <= 0 {
            return Err(VlcError::InvalidArg(
                "double-click delay must be positive".to_string(),
            ));
        }
        self.dbl_click_delay = delay_us;
        Ok(())
    }

    /// Number of queued X11 events currently pending.
    pub fn pending_len(&self) -> usize {
        self.pending_events.len()
    }

    /// Total number of events processed by `handle_x11_event`.
    pub const fn processed_count(&self) -> usize {
        self.processed_count
    }

    /// Enqueue an X11 event for processing.
    pub fn push_event(&mut self, event: X11QueuedEvent) {
        self.pending_events.push_back(event);
    }

    /// Record a left mouse button press and return `true` if it constitutes a double-click.
    pub fn record_left_click(&mut self, time: VlcTick, x: i32, y: i32) -> bool {
        let elapsed = time.saturating_sub(self.last_click_time);
        if self.last_click_time != VLC_TICK_INVALID
            && elapsed >= 0
            && elapsed < self.dbl_click_delay
            && x == self.last_click_pos_x
            && y == self.last_click_pos_y
        {
            self.last_click_time = VLC_TICK_INVALID;
            true
        } else {
            self.last_click_time = time;
            self.last_click_pos_x = x;
            self.last_click_pos_y = y;
            false
        }
    }

    /// Handle the next X11 event in the queue (`X11Loop::handleX11Event`).
    pub fn handle_x11_event(&mut self) -> Option<HandledEventOutcome> {
        let event = self.pending_events.pop_front()?;
        self.processed_count += 1;

        let outcome = match event {
            X11QueuedEvent::WmDeleteWindow { window }
                if window == self.display.main_window =>
            {
                self.intf.quit_requested = true;
                self.exit_flag = true;
                HandledEventOutcome::QuitRequested
            }
            X11QueuedEvent::WmDeleteWindow { .. } => HandledEventOutcome::Ignored,
            X11QueuedEvent::DestroyNotify { window } => {
                HandledEventOutcome::WindowDestroyed(window)
            }
            X11QueuedEvent::ButtonPress {
                window,
                button,
                x,
                y,
                state,
                time,
            } => {
                let double_click = if button == 1 {
                    self.record_left_click(time, x, y)
                } else {
                    false
                };
                HandledEventOutcome::Dispatched {
                    window,
                    double_click,
                    vlc_key: None,
                    modifiers: Self::x11_mod_to_mod(state),
                }
            }
            X11QueuedEvent::ButtonRelease { window, state, .. } => {
                HandledEventOutcome::Dispatched {
                    window,
                    double_click: false,
                    vlc_key: None,
                    modifiers: Self::x11_mod_to_mod(state),
                }
            }
            X11QueuedEvent::Key {
                window,
                keysym,
                state,
                ..
            } => HandledEventOutcome::Dispatched {
                window,
                double_click: false,
                vlc_key: Some(self.keysym_to_vlc_key(keysym)),
                modifiers: Self::x11_mod_to_mod(state),
            },
            X11QueuedEvent::Expose { window, .. }
            | X11QueuedEvent::Focus { window, .. }
            | X11QueuedEvent::Motion { window, .. }
            | X11QueuedEvent::Leave { window } => HandledEventOutcome::Dispatched {
                window,
                double_click: false,
                vlc_key: None,
                modifiers: MOD_NONE,
            },
        };

        Some(outcome)
    }
}

impl OsLoop for X11Loop {
    /// Drain all currently pending events while `!m_exit` (`X11Loop::run`).
    fn run(&mut self) -> VlcResult<()> {
        while !self.exit_flag && !self.pending_events.is_empty() {
            let _ = self.handle_x11_event();
        }
        Ok(())
    }

    /// Set exit flag (`X11Loop::exit`).
    fn exit(&mut self) {
        self.exit_flag = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn singleton_lifecycle_and_exit_flag() {
        let mut slot: Option<Box<X11Loop>> = None;
        let lp = X11Loop::instance(&mut slot, IntfThread::new(1), X11Display::new(100, 0));
        assert!(!lp.is_exiting());
        assert_eq!(lp.dbl_click_delay(), DEFAULT_DBL_CLICK_DELAY_US);

        lp.exit();
        assert!(lp.is_exiting());

        X11Loop::destroy(&mut slot);
        assert!(slot.is_none());
    }

    #[test]
    fn keysym_mapping_and_fallback() {
        let lp = X11Loop::new(IntfThread::new(1), X11Display::new(10, 0));
        assert_eq!(lp.keysym_to_vlc_key(x11_keysym::XK_F1), vlc_key::KEY_F1);
        assert_eq!(lp.keysym_to_vlc_key(x11_keysym::XK_F12), vlc_key::KEY_F12);
        assert_eq!(
            lp.keysym_to_vlc_key(x11_keysym::XK_RETURN),
            vlc_key::KEY_ENTER
        );
        assert_eq!(lp.keysym_to_vlc_key(x11_keysym::XK_ESCAPE), vlc_key::KEY_ESC);
        assert_eq!(lp.keysym_to_vlc_key(b'a' as KeySym), b'a' as i32);
    }

    #[test]
    fn x11_modifiers_translate_correctly() {
        assert_eq!(X11Loop::x11_mod_to_mod(0), MOD_NONE);
        assert_eq!(
            X11Loop::x11_mod_to_mod(X11_SHIFT_MASK | X11_CONTROL_MASK | X11_MOD1_MASK),
            MOD_SHIFT | MOD_CTRL | MOD_ALT
        );
    }

    #[test]
    fn double_click_detection_respects_delay_and_position() {
        let mut lp = X11Loop::new(IntfThread::new(1), X11Display::new(10, 0));
        assert!(!lp.record_left_click(1_000_000, 50, 60));
        // Within 400_000 us at same position -> double click
        assert!(lp.record_left_click(1_250_000, 50, 60));
        // Third click starts a fresh sequence
        assert!(!lp.record_left_click(1_300_000, 50, 60));
        // Different coordinates -> not a double click
        assert!(!lp.record_left_click(1_350_000, 51, 60));
    }

    #[test]
    fn run_processes_events_until_wm_delete() {
        let mut lp = X11Loop::new(IntfThread::new(42), X11Display::new(999, 0));
        lp.push_event(X11QueuedEvent::Key {
            window: 1000,
            keysym: x11_keysym::XK_LEFT,
            pressed: true,
            state: X11_CONTROL_MASK,
        });
        lp.push_event(X11QueuedEvent::WmDeleteWindow { window: 999 });
        lp.push_event(X11QueuedEvent::Expose {
            window: 1000,
            x: 0,
            y: 0,
            width: 10,
            height: 10,
        });

        lp.run().expect("run succeeds");
        assert!(lp.is_exiting());
        assert!(lp.intf.quit_requested);
        assert_eq!(lp.processed_count(), 2);
        assert_eq!(lp.pending_len(), 1);
    }
}
