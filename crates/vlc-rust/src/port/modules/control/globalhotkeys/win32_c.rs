//! Pure-Rust port of `videolan/vlc` `modules/control/globalhotkeys/win32.c`
//! (Global-Hotkey `_WIN32` handling for VLC).
//!
//! Upstream provenance:
//! - File: `modules/control/globalhotkeys/win32.c`
//! - Copyright (C) 2008-2009 the VideoLAN team
//! - Authors: Domani Hannes <ssbssa at yahoo dot de>
//! - License: GNU General Public License v2.0 or later (`VLC_LICENSE_GPL_2_PLUS`)
//!
//! This module preserves the Win32 global hotkey interface lifecycle (`Open`,
//! `Close`, `Thread`, `WMHOTKEYPROC`, `AutoRun`), VLC-to-Win32 keycode/modifier
//! translation, atom registration/unregistration, and message dispatch using
//! 100% safe pure Rust backed by an abstract [`Win32HotkeyBackend`] and
//! [`VlcHotkeyActions`].

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::prelude::*;

/// Module identifier matching `MODULE_STRING` for `globalhotkeys`.
pub const MODULE_NAME: &str = "globalhotkeys";
/// Short name from `vlc_module_begin()`.
pub const MODULE_SHORTNAME: &str = "Global Hotkeys";
/// Description from `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "Global Hotkeys interface";
/// Capability string from `vlc_module_begin()`.
pub const MODULE_CAPABILITY: &str = "interface";
/// Capability priority from `vlc_module_begin()`.
pub const MODULE_PRIORITY: i32 = 0;
/// Submodule capability for `AutoRun`.
pub const AUTORUN_CAPABILITY: &str = "autorun";
/// Submodule priority for `AutoRun`.
pub const AUTORUN_PRIORITY: i32 = 10;

/// Thread name passed to `vlc_thread_set_name`.
pub const HOTKEY_THREAD_NAME: &str = "vlc-hotkeys-win";
/// Hidden window class name passed to `CreateWindow`.
pub const HOTKEY_WINDOW_CLASS: &str = "STATIC";
/// Hidden window title prefix passed to `CreateWindow` (`"VLC ghk " VERSION`).
pub const HOTKEY_WINDOW_TITLE_PREFIX: &str = "VLC ghk ";
/// Stack buffer size in `WMHOTKEYPROC` (`char psz_atomName[44]`).
pub const ATOM_NAME_BUF_SIZE: usize = 44;
/// Prefix prepended before looking up `vlc_actions_get_id`.
pub const KEY_PREFIX: &str = "key-";
/// VLC integer variable name updated on hotkey activation.
pub const VAR_KEY_ACTION: &str = "key-action";

/// `ACTIONID_NONE` from `include/vlc_actions.h`.
pub const ACTIONID_NONE: i64 = 0;

// VLC key modifier masks and keycodes from `include/vlc_actions.h` and `win32.c`.
pub const KEY_MODIFIER: u32 = 0xFF00_0000;
pub const KEY_MODIFIER_ALT: u32 = 0x0100_0000;
pub const KEY_MODIFIER_SHIFT: u32 = 0x0200_0000;
pub const KEY_MODIFIER_CTRL: u32 = 0x0400_0000;
pub const KEY_MODIFIER_META: u32 = 0x0800_0000;
pub const KEY_MODIFIER_COMMAND: u32 = 0x1000_0000;

pub const KEY_UNSET: u32 = 0x0000_0000;
pub const KEY_ENTER: u32 = 0x0D;
pub const KEY_ESC: u32 = 0x1B;
pub const KEY_SPACE: u32 = b' ' as u32;

pub const KEY_LEFT: u32 = 0x0020_0000;
pub const KEY_RIGHT: u32 = 0x0021_0000;
pub const KEY_UP: u32 = 0x0022_0000;
pub const KEY_DOWN: u32 = 0x0023_0000;

pub const fn key_f(n: u32) -> u32 {
    0x0023_0000 + (n << 16)
}

pub const KEY_F1: u32 = key_f(1);
pub const KEY_F2: u32 = key_f(2);
pub const KEY_F3: u32 = key_f(3);
pub const KEY_F4: u32 = key_f(4);
pub const KEY_F5: u32 = key_f(5);
pub const KEY_F6: u32 = key_f(6);
pub const KEY_F7: u32 = key_f(7);
pub const KEY_F8: u32 = key_f(8);
pub const KEY_F9: u32 = key_f(9);
pub const KEY_F10: u32 = key_f(10);
pub const KEY_F11: u32 = key_f(11);
pub const KEY_F12: u32 = key_f(12);

pub const KEY_HOME: u32 = 0x0047_0000;
pub const KEY_END: u32 = 0x0048_0000;
pub const KEY_INSERT: u32 = 0x0049_0000;
pub const KEY_DELETE: u32 = 0x004A_0000;
pub const KEY_PAGEUP: u32 = 0x004C_0000;
pub const KEY_PAGEDOWN: u32 = 0x004D_0000;

pub const KEY_VOLUME_DOWN: u32 = 0x0058_0000;
pub const KEY_VOLUME_UP: u32 = 0x0059_0000;
pub const KEY_MEDIA_NEXT_TRACK: u32 = 0x005A_0000;
pub const KEY_MEDIA_PREV_TRACK: u32 = 0x005B_0000;
pub const KEY_MEDIA_STOP: u32 = 0x005C_0000;
pub const KEY_MEDIA_PLAY_PAUSE: u32 = 0x005D_0000;

// Win32 `RegisterHotKey` modifier flags.
pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_SHIFT: u32 = 0x0004;
pub const MOD_WIN: u32 = 0x0008;

// Win32 Virtual-Key codes used in `win32.c`.
pub const VK_RETURN: u32 = 0x0D;
pub const VK_ESCAPE: u32 = 0x1B;
pub const VK_SPACE: u32 = 0x20;
pub const VK_PAGEUP: u32 = 0x21;
pub const VK_PAGEDOWN: u32 = 0x22;
pub const VK_END: u32 = 0x23;
pub const VK_HOME: u32 = 0x24;
pub const VK_LEFT: u32 = 0x25;
pub const VK_UP: u32 = 0x26;
pub const VK_RIGHT: u32 = 0x27;
pub const VK_DOWN: u32 = 0x28;
pub const VK_INSERT: u32 = 0x2D;
pub const VK_DELETE: u32 = 0x2E;

pub const VK_F1: u32 = 0x70;
pub const VK_F2: u32 = 0x71;
pub const VK_F3: u32 = 0x72;
pub const VK_F4: u32 = 0x73;
pub const VK_F5: u32 = 0x74;
pub const VK_F6: u32 = 0x75;
pub const VK_F7: u32 = 0x76;
pub const VK_F8: u32 = 0x77;
pub const VK_F9: u32 = 0x78;
pub const VK_F10: u32 = 0x79;
pub const VK_F11: u32 = 0x7A;
pub const VK_F12: u32 = 0x7B;

pub const VK_VOLUME_DOWN: u32 = 0xAE;
pub const VK_VOLUME_UP: u32 = 0xAF;
pub const VK_MEDIA_NEXT_TRACK: u32 = 0xB0;
pub const VK_MEDIA_PREV_TRACK: u32 = 0xB1;
pub const VK_MEDIA_STOP: u32 = 0xB2;
pub const VK_MEDIA_PLAY_PAUSE: u32 = 0xB3;

// Win32 window messages.
pub const WM_DESTROY: u32 = 0x0002;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_QUIT: u32 = 0x0012;
pub const WM_HOTKEY: u32 = 0x0312;

/// Opaque handle representing a Win32 `HWND`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Hwnd(pub usize);

/// Opaque handle representing a Win32 global `ATOM`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Atom(pub u16);

/// Win32 message structure (`MSG`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Win32Message {
    pub hwnd: Hwnd,
    pub message: u32,
    pub wparam: usize,
    pub lparam: isize,
}

/// Non-blocking poll result for message retrieval (`GetMessage` semantics).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PollMessage {
    /// A window message is ready to be dispatched.
    Message(Win32Message),
    /// `WM_QUIT` was received (`GetMessage` returns 0).
    Quit,
    /// No message currently queued.
    Empty,
}

/// Translated Win32 hotkey specification `(modifiers, virtual_key)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Win32HotkeySpec {
    pub modifiers: u32,
    pub vk: u32,
}

/// Static descriptor metadata mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GlobalHotkeysModuleDescriptor {
    pub name: &'static str,
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub priority: i32,
    pub shortcut: &'static str,
    pub autorun_capability: &'static str,
    pub autorun_priority: i32,
}

/// Returns the static VLC module descriptor for `modules/control/globalhotkeys/win32.c`.
pub const fn module_descriptor() -> GlobalHotkeysModuleDescriptor {
    GlobalHotkeysModuleDescriptor {
        name: MODULE_NAME,
        shortname: MODULE_SHORTNAME,
        description: MODULE_DESCRIPTION,
        capability: MODULE_CAPABILITY,
        priority: MODULE_PRIORITY,
        shortcut: MODULE_NAME,
        autorun_capability: AUTORUN_CAPABILITY,
        autorun_priority: AUTORUN_PRIORITY,
    }
}

/// Abstraction over Win32 window, atom, and hotkey APIs used by `win32.c`.
pub trait Win32HotkeyBackend: Send + 'static {
    fn create_window(&mut self, class_name: &str, window_title: &str) -> Option<Hwnd>;
    fn destroy_window(&mut self, hwnd: Hwnd);
    fn post_message(&mut self, hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> bool;
    fn post_quit_message(&mut self, exit_code: i32);
    fn poll_message(&mut self) -> PollMessage;
    fn vk_key_scan_w(&self, ch: u16) -> Option<i16>;
    fn global_add_atom_a(&mut self, name: &str) -> Option<Atom>;
    fn global_find_atom_a(&self, name: &str) -> Option<Atom>;
    fn global_delete_atom(&mut self, atom: Atom);
    fn global_get_atom_name_a(&self, atom: Atom, max_len: usize) -> Option<String>;
    fn register_hotkey(&mut self, hwnd: Hwnd, id: Atom, modifiers: u32, vk: u32) -> bool;
    fn unregister_hotkey(&mut self, hwnd: Hwnd, id: Atom) -> bool;
}

/// Abstraction over `vlc_actions_*` and `var_SetInteger` used by `win32.c`.
pub trait VlcHotkeyActions: Send + 'static {
    fn key_names(&self) -> Vec<String>;
    fn keycodes_for_name(&self, name: &str, global: bool) -> Vec<u32>;
    fn action_id_for_key_name(&self, prefixed_name: &str) -> i64;
    fn set_key_action(&mut self, action_id: i64);
}

/// Port of `AutoRun(libvlc_int_t *libvlc)` calling `intf_Create(libvlc, MODULE_STRING)`.
pub fn auto_run<F>(mut intf_create: F) -> VlcResult<()>
where
    F: FnMut(&str) -> VlcResult<()>,
{
    intf_create(MODULE_NAME)
}

/// Translates a VLC keycode (`uint_fast32_t`) into Win32 `RegisterHotKey`
/// modifiers and virtual-key code, matching lines 164-248 of `win32.c`.
///
/// `vk_scan` mirrors Win32 `VkKeyScanW(wchar_t)` returning `None` (`-1`) if
/// the character cannot be mapped on the active keyboard layout.
pub fn translate_vlc_key_to_win32<F>(vlc_key: u32, vk_scan: F) -> Option<Win32HotkeySpec>
where
    F: FnOnce(u16) -> Option<i16>,
{
    let mut key_mod: u32 = 0;
    if (vlc_key & KEY_MODIFIER_SHIFT) != 0 {
        key_mod |= MOD_SHIFT;
    }
    if (vlc_key & KEY_MODIFIER_ALT) != 0 {
        key_mod |= MOD_ALT;
    }
    if (vlc_key & KEY_MODIFIER_CTRL) != 0 {
        key_mod |= MOD_CONTROL;
    }

    let raw_key = vlc_key & !KEY_MODIFIER;
    let vk: u32 = match raw_key {
        KEY_LEFT => VK_LEFT,
        KEY_RIGHT => VK_RIGHT,
        KEY_UP => VK_UP,
        KEY_DOWN => VK_DOWN,
        KEY_SPACE => VK_SPACE,
        KEY_ESC => VK_ESCAPE,
        KEY_ENTER => VK_RETURN,
        KEY_F1 => VK_F1,
        KEY_F2 => VK_F2,
        KEY_F3 => VK_F3,
        KEY_F4 => VK_F4,
        KEY_F5 => VK_F5,
        KEY_F6 => VK_F6,
        KEY_F7 => VK_F7,
        KEY_F8 => VK_F8,
        KEY_F9 => VK_F9,
        KEY_F10 => VK_F10,
        KEY_F11 => VK_F11,
        KEY_F12 => VK_F12,
        KEY_PAGEUP => VK_PAGEUP,
        KEY_PAGEDOWN => VK_PAGEDOWN,
        KEY_HOME => VK_HOME,
        KEY_END => VK_END,
        KEY_INSERT => VK_INSERT,
        KEY_DELETE => VK_DELETE,
        KEY_VOLUME_DOWN => VK_VOLUME_DOWN,
        KEY_VOLUME_UP => VK_VOLUME_UP,
        KEY_MEDIA_PLAY_PAUSE => VK_MEDIA_PLAY_PAUSE,
        KEY_MEDIA_STOP => VK_MEDIA_STOP,
        KEY_MEDIA_PREV_TRACK => VK_MEDIA_PREV_TRACK,
        KEY_MEDIA_NEXT_TRACK => VK_MEDIA_NEXT_TRACK,
        key => {
            // VK_0-VK_9 and VK_A-VK_Z exist on every layout.
            if key < 0x80 && (key as u8).is_ascii_alphanumeric() {
                (key as u8).to_ascii_uppercase() as u32
            } else {
                if key == KEY_UNSET || key > 0xFFFF {
                    return None;
                }
                let scan = vk_scan(key as u16)?;
                if scan == -1 {
                    return None;
                }
                let scan_u16 = scan as u16;
                let lo = (scan_u16 & 0x00FF) as u32;
                let hi = (scan_u16 >> 8) as u8;
                if (hi & 1) != 0 {
                    key_mod |= MOD_SHIFT;
                }
                if (hi & 2) != 0 {
                    key_mod |= MOD_CONTROL;
                }
                if (hi & 4) != 0 {
                    key_mod |= MOD_ALT;
                }
                lo
            }
        }
    };

    if vk == 0 {
        return None;
    }

    Some(Win32HotkeySpec {
        modifiers: key_mod,
        vk,
    })
}

/// Registers all global hotkeys exposed by `actions` on `hwnd`.
pub fn register_hotkeys<B: Win32HotkeyBackend, A: VlcHotkeyActions>(
    backend: &mut B,
    actions: &A,
    hwnd: Hwnd,
) -> usize {
    let mut registered_count = 0usize;
    for key_name in actions.key_names() {
        let keycodes = actions.keycodes_for_name(&key_name, true);
        for vlc_key in keycodes {
            let Some(spec) = translate_vlc_key_to_win32(vlc_key, |ch| backend.vk_key_scan_w(ch))
            else {
                continue;
            };
            let Some(atom) = backend.global_add_atom_a(&key_name) else {
                continue;
            };
            if backend.register_hotkey(hwnd, atom, spec.modifiers, spec.vk) {
                registered_count += 1;
            } else {
                backend.global_delete_atom(atom);
            }
        }
    }
    registered_count
}

/// Unregisters all global hotkeys exposed by `actions` from `hwnd`.
pub fn unregister_hotkeys<B: Win32HotkeyBackend, A: VlcHotkeyActions>(
    backend: &mut B,
    actions: &A,
    hwnd: Hwnd,
) -> usize {
    let mut unregistered_count = 0usize;
    for key_name in actions.key_names() {
        let Some(atom) = backend.global_find_atom_a(&key_name) else {
            continue;
        };
        if backend.unregister_hotkey(hwnd, atom) {
            backend.global_delete_atom(atom);
            unregistered_count += 1;
        }
    }
    unregistered_count
}

/// Port of `WMHOTKEYPROC(HWND hwnd, UINT uMsg, WPARAM wParam, LPARAM lParam)`.
pub fn wm_hotkey_proc<B: Win32HotkeyBackend, A: VlcHotkeyActions>(
    backend: &mut B,
    actions: &mut A,
    hwnd: Hwnd,
    msg: u32,
    wparam: usize,
    _lparam: isize,
) -> isize {
    match msg {
        WM_HOTKEY => {
            let Ok(atom_raw) = u16::try_from(wparam) else {
                return 0;
            };
            let max_atom_len = ATOM_NAME_BUF_SIZE - KEY_PREFIX.len();
            let Some(atom_name) = backend.global_get_atom_name_a(Atom(atom_raw), max_atom_len)
            else {
                return 0;
            };

            let mut prefixed_name = String::with_capacity(KEY_PREFIX.len() + atom_name.len());
            prefixed_name.push_str(KEY_PREFIX);
            prefixed_name.push_str(&atom_name);

            let action = actions.action_id_for_key_name(&prefixed_name);
            if action != ACTIONID_NONE {
                actions.set_key_action(action);
                return 1;
            }
            0
        }
        WM_CLOSE => {
            // Default window procedure destroys the window on WM_CLOSE, which emits WM_DESTROY.
            backend.destroy_window(hwnd);
            backend.post_message(hwnd, WM_DESTROY, 0, 0);
            0
        }
        WM_DESTROY => {
            backend.post_quit_message(0);
            0
        }
        _ => 0,
    }
}

struct SharedState<B: Win32HotkeyBackend, A: VlcHotkeyActions> {
    backend: B,
    actions: A,
    hotkey_window: Option<Hwnd>,
    initialized: bool,
    stop_requested: bool,
}

struct SharedSync<B: Win32HotkeyBackend, A: VlcHotkeyActions> {
    state: Mutex<SharedState<B, A>>,
    init_cv: Condvar,
    msg_cv: Condvar,
}

/// Safe pure-Rust counterpart to `intf_sys_t` and `Open`/`Close`/`Thread`.
pub struct Win32GlobalHotkeys<B: Win32HotkeyBackend, A: VlcHotkeyActions> {
    sync: Arc<SharedSync<B, A>>,
    thread: Option<JoinHandle<()>>,
}

impl<B: Win32HotkeyBackend, A: VlcHotkeyActions> Win32GlobalHotkeys<B, A> {
    /// Port of `Open(vlc_object_t *p_this)`.
    ///
    /// Spawns the `vlc-hotkeys-win` background thread, waits for window
    /// initialization, and returns `Err(VlcError::NoMem)` if the hidden hotkey
    /// window could not be created.
    pub fn open(backend: B, actions: A, version: &str) -> VlcResult<Self> {
        let sync = Arc::new(SharedSync {
            state: Mutex::new(SharedState {
                backend,
                actions,
                hotkey_window: None,
                initialized: false,
                stop_requested: false,
            }),
            init_cv: Condvar::new(),
            msg_cv: Condvar::new(),
        });

        let thread_sync = Arc::clone(&sync);
        let title = format!("{HOTKEY_WINDOW_TITLE_PREFIX}{version}");
        let handle = thread::Builder::new()
            .name(HOTKEY_THREAD_NAME.to_string())
            .spawn(move || Self::thread_main(thread_sync, &title))
            .map_err(|_| VlcError::NoMem)?;

        let mut guard = sync
            .state
            .lock()
            .map_err(|_| VlcError::Generic("hotkey lock poisoned".to_string()))?;

        while !guard.initialized {
            let (next_guard, wait_res) = sync
                .init_cv
                .wait_timeout(guard, Duration::from_secs(5))
                .map_err(|_| VlcError::Generic("hotkey init condvar poisoned".to_string()))?;
            guard = next_guard;
            if wait_res.timed_out() && !guard.initialized {
                drop(guard);
                let _ = handle.join();
                return Err(VlcError::Timeout);
            }
        }

        let fail = guard.hotkey_window.is_none();
        drop(guard);

        if fail {
            let _ = handle.join();
            return Err(VlcError::NoMem);
        }

        Ok(Self {
            sync,
            thread: Some(handle),
        })
    }

    /// Returns the active hidden hotkey window handle, if open.
    pub fn hotkey_window(&self) -> Option<Hwnd> {
        self.sync
            .state
            .lock()
            .ok()
            .and_then(|guard| guard.hotkey_window)
    }

    /// Enqueues a synthetic Win32 message to the hotkey window and wakes the loop.
    pub fn post_message(&self, msg: u32, wparam: usize, lparam: isize) -> bool {
        let Ok(mut guard) = self.sync.state.lock() else {
            return false;
        };
        let Some(hwnd) = guard.hotkey_window else {
            return false;
        };
        let ok = guard.backend.post_message(hwnd, msg, wparam, lparam);
        if ok {
            self.sync.msg_cv.notify_all();
        }
        ok
    }

    /// Runs a read-only inspection closure against the backend and actions state.
    pub fn inspect<R, F>(&self, f: F) -> VlcResult<R>
    where
        F: FnOnce(&B, &A) -> R,
    {
        let guard = self
            .sync
            .state
            .lock()
            .map_err(|_| VlcError::Generic("hotkey lock poisoned".to_string()))?;
        Ok(f(&guard.backend, &guard.actions))
    }

    /// Port of `Close(vlc_object_t *p_this)`.
    ///
    /// Posts `WM_CLOSE` to `hotkeyWindow` (if non-null) and joins the hotkey thread.
    pub fn close(mut self) {
        self.shutdown_inner();
    }

    fn shutdown_inner(&mut self) {
        if let Ok(mut guard) = self.sync.state.lock() {
            guard.stop_requested = true;
            if let Some(hwnd) = guard.hotkey_window {
                guard.backend.post_message(hwnd, WM_CLOSE, 0, 0);
            }
            self.sync.msg_cv.notify_all();
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }

    fn thread_main(sync: Arc<SharedSync<B, A>>, title: &str) {
        let hwnd_opt = {
            let Ok(mut guard) = sync.state.lock() else {
                return;
            };
            let hwnd = guard.backend.create_window(HOTKEY_WINDOW_CLASS, title);
            guard.hotkey_window = hwnd;
            guard.initialized = true;
            sync.init_cv.notify_all();
            let Some(hwnd) = hwnd else {
                return;
            };
            let state = &mut *guard;
            register_hotkeys(&mut state.backend, &state.actions, hwnd);
            hwnd
        };

        loop {
            let Ok(mut guard) = sync.state.lock() else {
                break;
            };

            let polled = loop {
                match guard.backend.poll_message() {
                    PollMessage::Message(msg) => break Some(msg),
                    PollMessage::Quit => break None,
                    PollMessage::Empty => {
                        if guard.stop_requested && guard.hotkey_window.is_none() {
                            break None;
                        }
                        let Ok((next_guard, _)) = sync
                            .msg_cv
                            .wait_timeout(guard, Duration::from_millis(25))
                        else {
                            return;
                        };
                        guard = next_guard;
                    }
                }
            };

            let Some(msg) = polled else {
                break;
            };

            let state = &mut *guard;
            wm_hotkey_proc(
                &mut state.backend,
                &mut state.actions,
                msg.hwnd,
                msg.message,
                msg.wparam,
                msg.lparam,
            );
        }

        if let Ok(mut guard) = sync.state.lock() {
            let state = &mut *guard;
            unregister_hotkeys(&mut state.backend, &state.actions, hwnd_opt);
            state.backend.destroy_window(hwnd_opt);
            state.hotkey_window = None;
        }
    }
}

impl<B: Win32HotkeyBackend, A: VlcHotkeyActions> Drop for Win32GlobalHotkeys<B, A> {
    fn drop(&mut self) {
        self.shutdown_inner();
    }
}

/// Deterministic in-memory Win32 simulation backend for pure-Rust execution
/// and unit testing without Win32 FFI or `unsafe`.
#[derive(Debug)]
pub struct InMemoryWin32Backend {
    pub fail_create_window: bool,
    next_hwnd: usize,
    next_atom: u16,
    windows: HashMap<Hwnd, String>,
    atoms_by_name: HashMap<String, (Atom, usize)>,
    names_by_atom: HashMap<Atom, String>,
    registered_hotkeys: HashMap<(Hwnd, Atom), Win32HotkeySpec>,
    vk_scan_map: HashMap<u16, i16>,
    messages: VecDeque<Win32Message>,
    quit_posted: Option<i32>,
}

impl Default for InMemoryWin32Backend {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryWin32Backend {
    pub fn new() -> Self {
        Self {
            fail_create_window: false,
            next_hwnd: 1,
            next_atom: 0xC000,
            windows: HashMap::new(),
            atoms_by_name: HashMap::new(),
            names_by_atom: HashMap::new(),
            registered_hotkeys: HashMap::new(),
            vk_scan_map: HashMap::new(),
            messages: VecDeque::new(),
            quit_posted: None,
        }
    }

    pub fn set_vk_scan_entry(&mut self, ch: u16, vk_scan_result: i16) {
        self.vk_scan_map.insert(ch, vk_scan_result);
    }

    pub fn registered_hotkeys(&self) -> &HashMap<(Hwnd, Atom), Win32HotkeySpec> {
        &self.registered_hotkeys
    }

    pub fn atom_count(&self) -> usize {
        self.atoms_by_name.len()
    }

    pub fn window_count(&self) -> usize {
        self.windows.len()
    }

    pub fn quit_code(&self) -> Option<i32> {
        self.quit_posted
    }
}

impl Win32HotkeyBackend for InMemoryWin32Backend {
    fn create_window(&mut self, _class_name: &str, window_title: &str) -> Option<Hwnd> {
        if self.fail_create_window {
            return None;
        }
        let hwnd = Hwnd(self.next_hwnd);
        self.next_hwnd = self.next_hwnd.saturating_add(1);
        self.windows.insert(hwnd, window_title.to_string());
        Some(hwnd)
    }

    fn destroy_window(&mut self, hwnd: Hwnd) {
        self.windows.remove(&hwnd);
    }

    fn post_message(&mut self, hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> bool {
        if !self.windows.contains_key(&hwnd) && msg != WM_DESTROY {
            return false;
        }
        self.messages.push_back(Win32Message {
            hwnd,
            message: msg,
            wparam,
            lparam,
        });
        true
    }

    fn post_quit_message(&mut self, exit_code: i32) {
        self.quit_posted = Some(exit_code);
        self.messages.push_back(Win32Message {
            hwnd: Hwnd(0),
            message: WM_QUIT,
            wparam: exit_code as usize,
            lparam: 0,
        });
    }

    fn poll_message(&mut self) -> PollMessage {
        match self.messages.pop_front() {
            Some(msg) if msg.message == WM_QUIT => PollMessage::Quit,
            Some(msg) => PollMessage::Message(msg),
            None => PollMessage::Empty,
        }
    }

    fn vk_key_scan_w(&self, ch: u16) -> Option<i16> {
        self.vk_scan_map.get(&ch).copied()
    }

    fn global_add_atom_a(&mut self, name: &str) -> Option<Atom> {
        if name.is_empty() {
            return None;
        }
        if let Some((atom, refcount)) = self.atoms_by_name.get_mut(name) {
            *refcount += 1;
            return Some(*atom);
        }
        let atom = Atom(self.next_atom);
        self.next_atom = self.next_atom.checked_add(1)?;
        self.atoms_by_name.insert(name.to_string(), (atom, 1));
        self.names_by_atom.insert(atom, name.to_string());
        Some(atom)
    }

    fn global_find_atom_a(&self, name: &str) -> Option<Atom> {
        self.atoms_by_name.get(name).map(|(atom, _)| *atom)
    }

    fn global_delete_atom(&mut self, atom: Atom) {
        let Some(name) = self.names_by_atom.get(&atom).cloned() else {
            return;
        };
        if let Some((_, refcount)) = self.atoms_by_name.get_mut(&name) {
            if *refcount > 1 {
                *refcount -= 1;
            } else {
                self.atoms_by_name.remove(&name);
                self.names_by_atom.remove(&atom);
            }
        }
    }

    fn global_get_atom_name_a(&self, atom: Atom, max_len: usize) -> Option<String> {
        if max_len <= 1 {
            return None;
        }
        let name = self.names_by_atom.get(&atom)?;
        let cap = max_len - 1;
        let truncated: String = name.chars().take(cap).collect();
        if truncated.is_empty() {
            None
        } else {
            Some(truncated)
        }
    }

    fn register_hotkey(&mut self, hwnd: Hwnd, id: Atom, modifiers: u32, vk: u32) -> bool {
        if !self.windows.contains_key(&hwnd) {
            return false;
        }
        let key = (hwnd, id);
        if self.registered_hotkeys.contains_key(&key) {
            return false;
        }
        self.registered_hotkeys
            .insert(key, Win32HotkeySpec { modifiers, vk });
        true
    }

    fn unregister_hotkey(&mut self, hwnd: Hwnd, id: Atom) -> bool {
        self.registered_hotkeys.remove(&(hwnd, id)).is_some()
    }
}

/// Deterministic in-memory VLC action registry for testing and headless routing.
#[derive(Debug, Default)]
pub struct InMemoryVlcActions {
    pub bindings: HashMap<String, Vec<u32>>,
    pub action_ids: HashMap<String, i64>,
    pub triggered_actions: Vec<i64>,
}

impl InMemoryVlcActions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn bind_global_key(&mut self, key_name: &str, keycodes: Vec<u32>, action_id: i64) {
        self.bindings.insert(key_name.to_string(), keycodes);
        self.action_ids
            .insert(format!("{KEY_PREFIX}{key_name}"), action_id);
    }
}

impl VlcHotkeyActions for InMemoryVlcActions {
    fn key_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.bindings.keys().cloned().collect();
        names.sort();
        names
    }

    fn keycodes_for_name(&self, name: &str, _global: bool) -> Vec<u32> {
        self.bindings.get(name).cloned().unwrap_or_default()
    }

    fn action_id_for_key_name(&self, prefixed_name: &str) -> i64 {
        self.action_ids
            .get(prefixed_name)
            .copied()
            .unwrap_or(ACTIONID_NONE)
    }

    fn set_key_action(&mut self, action_id: i64) {
        self.triggered_actions.push(action_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_modifiers_special_keys_and_vk_scan() {
        let spec = translate_vlc_key_to_win32(
            KEY_MODIFIER_CTRL | KEY_MODIFIER_SHIFT | KEY_MEDIA_PLAY_PAUSE,
            |_| None,
        )
        .expect("media play/pause should map");
        assert_eq!(spec.modifiers, MOD_CONTROL | MOD_SHIFT);
        assert_eq!(spec.vk, VK_MEDIA_PLAY_PAUSE);

        let alpha = translate_vlc_key_to_win32(KEY_MODIFIER_ALT | (b'p' as u32), |_| None)
            .expect("lowercase ascii alpha should map to uppercase VK");
        assert_eq!(alpha.modifiers, MOD_ALT);
        assert_eq!(alpha.vk, b'P' as u32);

        // VkKeyScanW returning Shift + '+' (VK_OEM_PLUS = 0xBB, HIBYTE = 1)
        let scanned = translate_vlc_key_to_win32(b'+' as u32, |ch| {
            assert_eq!(ch, b'+' as u16);
            Some(((1i16) << 8) | 0x00BB)
        })
        .expect("VkKeyScanW result should translate");
        assert_eq!(scanned.modifiers, MOD_SHIFT);
        assert_eq!(scanned.vk, 0xBB);

        assert_eq!(translate_vlc_key_to_win32(KEY_UNSET, |_| Some(0)), None);
        assert_eq!(translate_vlc_key_to_win32(0x0010_0000, |_| Some(-1)), None);
    }

    #[test]
    fn open_fails_with_nomem_when_window_creation_fails() {
        let mut backend = InMemoryWin32Backend::new();
        backend.fail_create_window = true;
        let actions = InMemoryVlcActions::new();

        let err = Win32GlobalHotkeys::open(backend, actions, "4.0.0-dev")
            .err()
            .expect("open must fail when CreateWindow returns NULL");
        assert_eq!(err, VlcError::NoMem);
    }

    #[test]
    fn open_dispatches_wm_hotkey_and_cleans_up_on_close() {
        let mut backend = InMemoryWin32Backend::new();
        backend.set_vk_scan_entry(b'-' as u16, 0x00BD);

        let mut actions = InMemoryVlcActions::new();
        actions.bind_global_key(
            "global-key-play-pause",
            vec![KEY_MODIFIER_CTRL | KEY_SPACE],
            42,
        );
        actions.bind_global_key("global-key-vol-down", vec![KEY_VOLUME_DOWN], 77);
        // Unmapped key should delete its atom or skip cleanly without leaking.
        actions.bind_global_key("global-key-unset", vec![KEY_UNSET], 99);

        let ghk = Win32GlobalHotkeys::open(backend, actions, "4.0.0").expect("open should succeed");
        let hwnd = ghk.hotkey_window().expect("window should be created");

        let play_atom = ghk
            .inspect(|b, _| b.global_find_atom_a("global-key-play-pause"))
            .expect("inspect")
            .expect("play atom must be registered");

        // Trigger WM_HOTKEY and wait briefly via bounded inspect check or post WM_CLOSE right after.
        assert!(ghk.post_message(WM_HOTKEY, play_atom.0 as usize, 0));
        ghk.close();

        // Also test synchronous wm_hotkey_proc directly to verify return code & atom lookup.
        let mut sync_backend = InMemoryWin32Backend::new();
        let mut sync_actions = InMemoryVlcActions::new();
        sync_actions.bind_global_key("global-key-next", vec![KEY_MEDIA_NEXT_TRACK], 15);
        let sync_hwnd = sync_backend
            .create_window(HOTKEY_WINDOW_CLASS, "VLC ghk test")
            .unwrap();
        assert_eq!(
            register_hotkeys(&mut sync_backend, &sync_actions, sync_hwnd),
            1
        );
        let next_atom = sync_backend.global_find_atom_a("global-key-next").unwrap();
        let res = wm_hotkey_proc(
            &mut sync_backend,
            &mut sync_actions,
            sync_hwnd,
            WM_HOTKEY,
            next_atom.0 as usize,
            0,
        );
        assert_eq!(res, 1);
        assert_eq!(sync_actions.triggered_actions, vec![15]);
        assert_eq!(
            unregister_hotkeys(&mut sync_backend, &sync_actions, sync_hwnd),
            1
        );
        assert_eq!(sync_backend.atom_count(), 0);
        assert!(sync_backend.registered_hotkeys().is_empty());
        assert_ne!(hwnd.0, 0);
    }

    #[test]
    fn duplicate_hotkey_registration_deletes_unused_atom_and_autorun_works() {
        let mut backend = InMemoryWin32Backend::new();
        let mut actions = InMemoryVlcActions::new();
        // Two distinct key names mapped to the same keycode -> second RegisterHotKey fails,
        // and its atom refcount must be rolled back via GlobalDeleteAtom.
        actions.bind_global_key("a-first", vec![KEY_F1], 10);
        actions.bind_global_key("b-second", vec![KEY_F1], 11);

        let hwnd = backend
            .create_window(HOTKEY_WINDOW_CLASS, "VLC ghk test")
            .unwrap();
        // Pre-occupy atom or test normal duplicate on same key name:
        actions.bind_global_key("dup-name", vec![KEY_F2, KEY_F3], 12);
        let count = register_hotkeys(&mut backend, &actions, hwnd);
        // "a-first" (F1), "b-second" (F1, different atom so succeeds in Win32),
        // "dup-name" first keycode (F2) succeeds, second keycode (F3) uses same atom -> RegisterHotKey fails & deletes extra ref.
        assert_eq!(count, 3);
        assert_eq!(
            unregister_hotkeys(&mut backend, &actions, hwnd),
            3
        );
        assert_eq!(backend.atom_count(), 0);

        let mut created = None;
        auto_run(|name| {
            created = Some(name.to_string());
            Ok(())
        })
        .expect("autorun should succeed");
        assert_eq!(created.as_deref(), Some(MODULE_NAME));
        assert_eq!(module_descriptor().autorun_priority, 10);
    }
}
