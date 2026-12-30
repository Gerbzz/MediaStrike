//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/os2/os2_factory.cpp`
//! (and its class interface from `modules/gui/skins2/os2/os2_factory.hpp`).
//!
//! Upstream copyright and license provenance:
//! - Copyright (C) 2003, 2013 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière, KO Myung-Hun
//! - Licensed under GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC
//!   `modules/gui/skins2/os2/os2_factory.cpp` provenance).
//!
//! This module provides a self-contained, safe pure-Rust implementation of the
//! OS/2 Presentation Manager (PM) skins2 factory (`OS2Factory`), including:
//! - PM anchor-block (`HAB`), message queue (`HMQ`), and FPU control-word
//!   preservation around `WinCreateMsgQueue`
//! - VIO-to-PM process morphing (`MorphToPM`)
//! - Resource search path construction (`VLC_USERDATA_DIR`, `VLC_PKG_DATA_DIR`)
//! - Parent frame/client window creation, frame subclassing, and window
//!   procedure dispatch (`OS2FrameProc`, `OS2Proc`)
//! - Owned-window `SWP_MINIMIZE` / `SWP_RESTORE` propagation and taskbar
//!   switch-entry visibility toggling
//! - Screen metrics, work area, inverted-Y pointer coordinates, and system
//!   cursor mapping (`SPTR_*`)
//! - Recursive directory removal (`rmDir`)

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::prelude::*;

/// OS/2 Presentation Manager window handle (`HWND`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct Hwnd(pub usize);

/// OS/2 anchor-block handle (`HAB`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Hab(pub usize);

/// OS/2 message-queue handle (`HMQ`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Hmq(pub usize);

/// OS/2 module instance handle (`HMODULE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Hmodule(pub usize);

/// OS/2 Task List switch-entry handle (`HSWITCH`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct Hswitch(pub usize);

/// OS/2 mouse pointer handle (`HPOINTER`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Hpointer(pub usize);

/// OS/2 message parameter (`MPARAM`).
pub type Mparam = usize;

/// OS/2 message result (`MRESULT`).
pub type Mresult = isize;

/// Null handle sentinel (`NULLHANDLE`).
pub const NULLHANDLE: Hwnd = Hwnd(0);

/// Desktop window handle (`HWND_DESKTOP`).
pub const HWND_DESKTOP: Hwnd = Hwnd(1);

/// Z-order top sentinel (`HWND_TOP`).
pub const HWND_TOP: Hwnd = Hwnd(3);

/// OS/2 skins2 directory separator.
pub const OS2_DIR_SEP: &str = "\\";

/// Application window title, icon resource name, and PM class name.
pub const VLC_APP_NAME: &str = "VLC Media Player";
pub const VLC_ICON_NAME: &str = "VLC_ICON";
pub const VLC_WINDOW_CLASS: &str = "SkinWindowClass";

/// PM class style: redraw on resize (`CS_SIZEREDRAW`).
pub const CS_SIZEREDRAW: u32 = 0x0000_0004;

/// Frame creation flags (`FCF_*`).
pub const FCF_SYSMENU: u32 = 0x0000_0002;
pub const FCF_MINBUTTON: u32 = 0x0000_0010;
pub const FCF_TASKLIST: u32 = 0x0000_0040;
pub const FCF_ICON: u32 = 0x0000_4000;

/// Window messages (`WM_*`).
pub const WM_SYSCOMMAND: u32 = 0x0021;
pub const WM_ADJUSTWINDOWPOS: u32 = 0x0043;

/// System command identifiers (`SC_*`).
pub const SC_SIZE: u16 = 0x8000;
pub const SC_MOVE: u16 = 0x8001;
pub const SC_MINIMIZE: u16 = 0x8002;
pub const SC_MAXIMIZE: u16 = 0x8003;
pub const SC_CLOSE: u16 = 0x8004;
pub const SC_RESTORE: u16 = 0x8008;

/// `WinSetWindowPos` / `SWP` flags (`SWP_*`).
pub const SWP_SIZE: u32 = 0x0001;
pub const SWP_MOVE: u32 = 0x0002;
pub const SWP_ZORDER: u32 = 0x0004;
pub const SWP_SHOW: u32 = 0x0008;
pub const SWP_HIDE: u32 = 0x0010;
pub const SWP_ACTIVATE: u32 = 0x0080;
pub const SWP_MINIMIZE: u32 = 0x0400;
pub const SWP_RESTORE: u32 = 0x0800;

/// `WinQueryWindow` relation index (`QW_OWNER`).
pub const QW_OWNER: u32 = 4;

/// Switch-list visibility states (`SWL_*`).
pub const SWL_INVISIBLE: u8 = 0x00;
pub const SWL_VISIBLE: u8 = 0x04;

/// System value indices (`SV_*`).
pub const SV_CXSCREEN: u32 = 20;
pub const SV_CYSCREEN: u32 = 21;

/// System pointer resource IDs (`SPTR_*`).
pub const SPTR_ARROW: i32 = 1;
pub const SPTR_SIZENWSE: i32 = 6;
pub const SPTR_SIZENS: i32 = 7;
pub const SPTR_SIZEWE: i32 = 8;
pub const SPTR_SIZENESW: i32 = 9;

/// x87 FPU control-word bitmasks (`MCW_*`) used around `WinCreateMsgQueue`.
pub const MCW_EM: u32 = 0x003F;
pub const MCW_PC: u32 = 0x0300;
pub const MCW_RC: u32 = 0x0C00;
pub const MCW_IC: u32 = 0x1000;
pub const FPU_CW_RESTORE_MASK: u32 = MCW_EM | MCW_IC | MCW_RC | MCW_PC;

/// Process Info Block application types (`PIB_ULTYPE_*`).
pub const PIB_ULTYPE_VIO: u32 = 2;
pub const PIB_ULTYPE_PM: u32 = 3;

/// Extracts the low 16-bit signed/unsigned command from `MPARAM` (`SHORT1FROMMP`).
pub const fn short1_from_mp(mp: Mparam) -> u16 {
    (mp & 0xFFFF) as u16
}

/// Cursor types defined by `OSFactory::CursorType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CursorType {
    #[default]
    DefaultArrow,
    ResizeNS,
    ResizeWE,
    ResizeNWSE,
    ResizeNESW,
    NoCursor,
}

impl CursorType {
    /// Maps a skins2 cursor type to an OS/2 `SPTR_*` system pointer ID.
    pub const fn to_os2_sptr(self) -> i32 {
        match self {
            Self::DefaultArrow | Self::NoCursor => SPTR_ARROW,
            Self::ResizeNWSE => SPTR_SIZENWSE,
            Self::ResizeNS => SPTR_SIZENS,
            Self::ResizeWE => SPTR_SIZEWE,
            Self::ResizeNESW => SPTR_SIZENESW,
        }
    }
}

/// Window types defined by `GenericWindow::WindowType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    #[default]
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

/// Rectangle returned by `getWorkArea` (`SkinsRect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SkinsRect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl SkinsRect {
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }
}

/// OS/2 `POINTL` screen coordinate pair.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PointL {
    pub x: i32,
    pub y: i32,
}

/// OS/2 `SWP` window-positioning payload for `WM_ADJUSTWINDOWPOS`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Swp {
    pub fl: u32,
    pub cy: i32,
    pub cx: i32,
    pub y: i32,
    pub x: i32,
    pub hwnd_insert_behind: Hwnd,
    pub hwnd: Hwnd,
}

/// OS/2 `SWCNTRL` task-switch entry record.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SwCntrl {
    pub hwnd: Hwnd,
    pub uch_visibility: u8,
    pub title: String,
}

/// Minimal OS/2 Process Info Block (`PIB`) state for `MorphToPM`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ProcessInfoBlock {
    pub pib_ultype: u32,
}

/// Morphs a VIO console process (`pib_ultype == 2`) into a Presentation Manager
/// process (`pib_ultype == 3`), mirroring `MorphToPM()`.
pub fn morph_to_pm(pib: &mut ProcessInfoBlock) {
    if pib.pib_ultype == PIB_ULTYPE_VIO {
        pib.pib_ultype = PIB_ULTYPE_PM;
    }
}

/// Applies `_control87(saved_cw, mask)` semantics to an x87 FPU control word.
pub const fn apply_fpu_control_word(current_cw: u32, saved_cw: u32, mask: u32) -> u32 {
    (current_cw & !mask) | (saved_cw & mask)
}

/// Builds the OS/2 skins2 resource search path list matching `OS2Factory::init()`.
pub fn build_resource_paths(
    user_data_dir: Option<&str>,
    sys_pkg_data_dir: Option<&str>,
) -> Vec<String> {
    let mut paths = Vec::new();
    if let Some(datadir) = user_data_dir {
        paths.push(format!("{datadir}\\skins"));
    }
    if let Some(datadir) = sys_pkg_data_dir {
        paths.push(format!("{datadir}\\skins"));
        paths.push(format!("{datadir}\\skins2"));
        paths.push(format!("{datadir}\\share\\skins"));
        paths.push(format!("{datadir}\\share\\skins2"));
        paths.push(format!("{datadir}\\vlc\\skins"));
        paths.push(format!("{datadir}\\vlc\\skins2"));
    }
    paths
}

/// Identifier of the active frame window procedure installed on the parent frame.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FrameWindowProc {
    #[default]
    None,
    DefaultFrameProc,
    Os2FrameProc,
}

/// Descriptor for a registered `GenericWindow` entry in `m_windowMap`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GenericWindowRef {
    pub id: usize,
    pub title: String,
    pub window_type: WindowType,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

/// Instantiated OS2 graphics surface (`OS2Graphics`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Os2Graphics {
    pub width: i32,
    pub height: i32,
}

/// Instantiated OS2 timer (`OS2Timer`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Os2Timer {
    pub command_name: String,
    pub parent_client: Hwnd,
}

/// Instantiated OS2 window (`OS2Window`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Os2Window {
    pub hwnd: Hwnd,
    pub window_id: usize,
    pub instance: Hmodule,
    pub parent_client: Hwnd,
    pub owner: Option<Hwnd>,
    pub drag_drop: bool,
    pub play_on_drop: bool,
    pub window_type: WindowType,
}

/// Instantiated OS2 tooltip (`OS2Tooltip`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Os2Tooltip {
    pub instance: Hmodule,
    pub parent_client: Hwnd,
}

/// Instantiated OS2 popup menu (`OS2Popup`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Os2Popup {
    pub target_window: Hwnd,
}

/// Singleton OS2 event loop handle (`OS2Loop`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Os2Loop {
    pub active: bool,
    pub dispatched_events: Vec<(Hwnd, u32, Mparam, Mparam)>,
}

impl Os2Loop {
    /// Mirrors `OS2Loop::processEvent(hwnd, msg, mp1, mp2)`.
    pub fn process_event(
        &mut self,
        hwnd: Hwnd,
        msg: u32,
        mp1: Mparam,
        mp2: Mparam,
    ) -> Mresult {
        self.dispatched_events.push((hwnd, msg, mp1, mp2));
        0
    }
}

/// Tracked window record inside the safe PM state model.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PmWindowRecord {
    pub hwnd: Hwnd,
    pub owner: Hwnd,
    pub class_name: String,
    pub title: String,
    pub flags: u32,
    pub visible: bool,
    pub minimized: bool,
    pub active: bool,
    pub frame_proc: FrameWindowProc,
    pub intf_attached: bool,
}

/// In-memory OS/2 Presentation Manager runtime state used by `Os2Factory` so
/// all window management, subclassing, pointer queries, and switch-entry
/// operations execute deterministically in pure Rust.
#[derive(Debug, Clone)]
pub struct Os2PmState {
    pub pib: ProcessInfoBlock,
    pub screen_width: i32,
    pub screen_height: i32,
    pub pointer_pos: PointL,
    pub fpu_cw: u32,
    pub fpu_cw_clobbered_by_msg_queue: u32,
    pub user_data_dir: Option<String>,
    pub sys_pkg_data_dir: Option<String>,
    pub registered_classes: Vec<String>,
    pub next_handle: usize,
    pub windows: BTreeMap<Hwnd, PmWindowRecord>,
    pub switch_entries: BTreeMap<Hswitch, SwCntrl>,
    pub current_pointer: Hpointer,
    pub tooltip_hidden_count: usize,
    pub quit_requested: bool,
    pub debug_logs: Vec<String>,
    pub error_logs: Vec<String>,
    pub set_window_pos_history: Vec<(Hwnd, Hwnd, u32)>,
    pub register_class_should_fail: bool,
    pub create_window_should_fail: bool,
    pub msg_queue_created: bool,
    pub hab_active: bool,
}

impl Default for Os2PmState {
    fn default() -> Self {
        Self {
            pib: ProcessInfoBlock {
                pib_ultype: PIB_ULTYPE_VIO,
            },
            screen_width: 1920,
            screen_height: 1080,
            pointer_pos: PointL { x: 0, y: 0 },
            fpu_cw: 0x037F,
            fpu_cw_clobbered_by_msg_queue: 0x0370,
            user_data_dir: None,
            sys_pkg_data_dir: None,
            registered_classes: Vec::new(),
            next_handle: 0x100,
            windows: BTreeMap::new(),
            switch_entries: BTreeMap::new(),
            current_pointer: Hpointer(0),
            tooltip_hidden_count: 0,
            quit_requested: false,
            debug_logs: Vec::new(),
            error_logs: Vec::new(),
            set_window_pos_history: Vec::new(),
            register_class_should_fail: false,
            create_window_should_fail: false,
            msg_queue_created: false,
            hab_active: false,
        }
    }
}

impl Os2PmState {
    fn alloc_hwnd(&mut self) -> Hwnd {
        let id = self.next_handle;
        self.next_handle += 1;
        Hwnd(id)
    }

    /// Mirrors `WinSetWindowPos(hwnd, hwndInsertBehind, x, y, cx, cy, fl)`.
    pub fn set_window_pos(&mut self, hwnd: Hwnd, insert_behind: Hwnd, fl: u32) {
        self.set_window_pos_history.push((hwnd, insert_behind, fl));
        if let Some(win) = self.windows.get_mut(&hwnd) {
            if fl & SWP_HIDE != 0 {
                win.visible = false;
            }
            if fl & SWP_SHOW != 0 {
                win.visible = true;
            }
            if fl & SWP_ACTIVATE != 0 {
                win.active = true;
            }
            if fl & SWP_MINIMIZE != 0 {
                win.minimized = true;
            }
            if fl & SWP_RESTORE != 0 {
                win.minimized = false;
            }
        }
    }

    /// Registers an owned child/skin window in PM state for testing and event routing.
    pub fn register_owned_window(&mut self, owner: Hwnd, title: impl Into<String>) -> Hwnd {
        let hwnd = self.alloc_hwnd();
        self.windows.insert(
            hwnd,
            PmWindowRecord {
                hwnd,
                owner,
                class_name: VLC_WINDOW_CLASS.to_string(),
                title: title.into(),
                flags: 0,
                visible: true,
                minimized: false,
                active: false,
                frame_proc: FrameWindowProc::None,
                intf_attached: false,
            },
        );
        hwnd
    }
}

/// Pure-Rust port of `OS2Factory` (`modules/gui/skins2/os2/os2_factory.cpp`).
#[derive(Debug, Clone)]
pub struct Os2Factory {
    /// Map from PM window handle to `GenericWindow` (`m_windowMap`).
    pub window_map: BTreeMap<Hwnd, GenericWindowRef>,
    h_inst: Hmodule,
    hab: Hab,
    hmq: Hmq,
    h_parent_window: Hwnd,
    h_parent_client_window: Hwnd,
    old_frame_proc: FrameWindowProc,
    cursor_type: CursorType,
    dir_sep: String,
    resource_path: Vec<String>,
    os_loop: Option<Os2Loop>,
    /// Underlying PM state simulating the OS/2 desktop environment.
    pub pm: Os2PmState,
}

impl Default for Os2Factory {
    fn default() -> Self {
        Self::new()
    }
}

impl Os2Factory {
    /// Constructs an uninitialized `Os2Factory` (`OS2Factory::OS2Factory`).
    pub fn new() -> Self {
        Self {
            window_map: BTreeMap::new(),
            h_inst: Hmodule(0),
            hab: Hab(0),
            hmq: Hmq(0),
            h_parent_window: NULLHANDLE,
            h_parent_client_window: NULLHANDLE,
            old_frame_proc: FrameWindowProc::None,
            cursor_type: CursorType::DefaultArrow,
            dir_sep: OS2_DIR_SEP.to_string(),
            resource_path: Vec::new(),
            os_loop: None,
            pm: Os2PmState::default(),
        }
    }

    /// Initializes Presentation Manager, message queue, window class, parent
    /// frame/client windows, cursor, and resource paths (`OS2Factory::init`).
    pub fn init(&mut self) -> bool {
        morph_to_pm(&mut self.pm.pib);

        self.hab = Hab(1);
        self.pm.hab_active = true;

        // Save FPU CW before WinCreateMsgQueue, then restore masked bits.
        let saved_cw = self.pm.fpu_cw;
        self.pm.fpu_cw = self.pm.fpu_cw_clobbered_by_msg_queue;
        self.hmq = Hmq(1);
        self.pm.msg_queue_created = true;
        self.pm.fpu_cw = apply_fpu_control_word(self.pm.fpu_cw, saved_cw, FPU_CW_RESTORE_MASK);

        if self.pm.register_class_should_fail {
            self.pm
                .error_logs
                .push("cannot register window class".to_string());
            return false;
        }
        self.pm
            .registered_classes
            .push(VLC_WINDOW_CLASS.to_string());

        let fl_frame = FCF_SYSMENU | FCF_MINBUTTON | FCF_TASKLIST;
        if self.pm.create_window_should_fail {
            self.pm
                .error_logs
                .push("cannot create parent window".to_string());
            return false;
        }

        let frame_hwnd = self.pm.alloc_hwnd();
        let client_hwnd = self.pm.alloc_hwnd();
        self.h_parent_window = frame_hwnd;
        self.h_parent_client_window = client_hwnd;

        self.pm.windows.insert(
            frame_hwnd,
            PmWindowRecord {
                hwnd: frame_hwnd,
                owner: HWND_DESKTOP,
                class_name: VLC_WINDOW_CLASS.to_string(),
                title: VLC_APP_NAME.to_string(),
                flags: fl_frame,
                visible: false,
                minimized: false,
                active: false,
                frame_proc: FrameWindowProc::DefaultFrameProc,
                intf_attached: false,
            },
        );
        self.pm.windows.insert(
            client_hwnd,
            PmWindowRecord {
                hwnd: client_hwnd,
                owner: frame_hwnd,
                class_name: VLC_WINDOW_CLASS.to_string(),
                title: VLC_APP_NAME.to_string(),
                flags: CS_SIZEREDRAW,
                visible: false,
                minimized: false,
                active: false,
                frame_proc: FrameWindowProc::None,
                intf_attached: true,
            },
        );
        self.pm.switch_entries.insert(
            Hswitch(frame_hwnd.0),
            SwCntrl {
                hwnd: frame_hwnd,
                uch_visibility: SWL_VISIBLE,
                title: VLC_APP_NAME.to_string(),
            },
        );

        self.pm.set_window_pos(
            self.h_parent_window,
            HWND_TOP,
            SWP_ACTIVATE | SWP_ZORDER | SWP_MOVE | SWP_SIZE | SWP_SHOW,
        );

        self.change_cursor(CursorType::DefaultArrow);

        self.resource_path = build_resource_paths(
            self.pm.user_data_dir.as_deref(),
            self.pm.sys_pkg_data_dir.as_deref(),
        );

        true
    }

    /// Destroys parent window, message queue, and anchor block (`OS2Factory::~OS2Factory`).
    pub fn destroy(&mut self) {
        if self.h_parent_window != NULLHANDLE {
            self.pm.windows.remove(&self.h_parent_window);
            self.pm.windows.remove(&self.h_parent_client_window);
            self.pm
                .switch_entries
                .remove(&Hswitch(self.h_parent_window.0));
            self.h_parent_window = NULLHANDLE;
            self.h_parent_client_window = NULLHANDLE;
        }
        if self.hmq.0 != 0 {
            self.pm.msg_queue_created = false;
            self.hmq = Hmq(0);
        }
        if self.hab.0 != 0 {
            self.pm.hab_active = false;
            self.hab = Hab(0);
        }
    }

    /// Handles subclassed parent frame messages (`OS2Factory::OS2FrameProc`).
    pub fn os2_frame_proc(
        &mut self,
        hwnd: Hwnd,
        msg: u32,
        mp1: Mparam,
        _mp2: Mparam,
        swp_arg: Option<&Swp>,
    ) -> Mresult {
        if msg == WM_ADJUSTWINDOWPOS {
            if let Some(pswp) = swp_arg {
                let propagate_flags = pswp.fl & (SWP_MINIMIZE | SWP_RESTORE);
                if propagate_flags != 0 {
                    let owned_hwnds: Vec<Hwnd> = self
                        .pm
                        .windows
                        .values()
                        .filter(|w| w.owner == self.h_parent_client_window)
                        .map(|w| w.hwnd)
                        .collect();
                    for hwnd_next in owned_hwnds {
                        self.pm
                            .set_window_pos(hwnd_next, NULLHANDLE, propagate_flags);
                    }
                }
            }
        } else if msg == WM_SYSCOMMAND {
            let cmd = short1_from_mp(mp1);
            if cmd == SC_CLOSE {
                self.pm.quit_requested = true;
                return 0;
            } else if cmd == SC_MINIMIZE {
                self.minimize();
                return 0;
            } else if cmd == SC_RESTORE {
                self.restore();
                return 0;
            } else {
                self.pm
                    .debug_logs
                    .push(format!("WM_SYSCOMMAND {}", cmd as i32));
            }
        }

        // Delegate to m_pfnwpOldFrameProc(hwnd, msg, mp1, mp2).
        let _ = hwnd;
        0
    }

    /// Handles client/skin window messages (`OS2Factory::OS2Proc`).
    pub fn os2_proc(
        &mut self,
        hwnd: Hwnd,
        msg: u32,
        mp1: Mparam,
        mp2: Mparam,
    ) -> Mresult {
        if self.hab.0 == 0 {
            return 0;
        }

        if self.old_frame_proc == FrameWindowProc::None && self.h_parent_window != NULLHANDLE {
            if let Some(parent) = self.pm.windows.get_mut(&self.h_parent_window) {
                parent.intf_attached = true;
                self.old_frame_proc = parent.frame_proc;
                parent.frame_proc = FrameWindowProc::Os2FrameProc;
            }
        }

        if hwnd != self.get_parent_window() && self.window_map.contains_key(&hwnd) {
            let loop_ref = self.get_os_loop();
            return loop_ref.process_event(hwnd, msg, mp1, mp2);
        }

        0
    }

    /// Instantiates an `Os2Graphics` object (`OS2Factory::createOSGraphics`).
    pub fn create_os_graphics(&self, width: i32, height: i32) -> Os2Graphics {
        Os2Graphics { width, height }
    }

    /// Returns the singleton `Os2Loop` instance (`OS2Factory::getOSLoop`).
    pub fn get_os_loop(&mut self) -> &mut Os2Loop {
        if self.os_loop.is_none() {
            self.os_loop = Some(Os2Loop {
                active: true,
                dispatched_events: Vec::new(),
            });
        }
        self.os_loop
            .as_mut()
            .expect("os_loop initialized immediately above")
    }

    /// Destroys the singleton `Os2Loop` instance (`OS2Factory::destroyOSLoop`).
    pub fn destroy_os_loop(&mut self) {
        self.os_loop = None;
    }

    /// Hides any active tooltip and minimizes the parent window (`OS2Factory::minimize`).
    pub fn minimize(&mut self) {
        self.pm.tooltip_hidden_count += 1;
        self.pm
            .set_window_pos(self.h_parent_window, NULLHANDLE, SWP_MINIMIZE);
    }

    /// Restores the parent window (`OS2Factory::restore`).
    pub fn restore(&mut self) {
        self.pm
            .set_window_pos(self.h_parent_window, NULLHANDLE, SWP_RESTORE);
    }

    /// System tray integration stub in upstream (`OS2Factory::addInTray` — `// TODO`).
    pub fn add_in_tray(&mut self) {}

    /// System tray removal stub in upstream (`OS2Factory::removeFromTray` — `// TODO`).
    pub fn remove_from_tray(&mut self) {}

    /// Shows the parent window entry in the OS/2 Task List (`OS2Factory::addInTaskBar`).
    pub fn add_in_task_bar(&mut self) {
        self.set_taskbar_visibility(SWL_VISIBLE);
    }

    /// Hides the parent window entry from the OS/2 Task List (`OS2Factory::removeFromTaskBar`).
    pub fn remove_from_task_bar(&mut self) {
        self.set_taskbar_visibility(SWL_INVISIBLE);
    }

    fn set_taskbar_visibility(&mut self, visibility: u8) {
        self.pm
            .set_window_pos(self.h_parent_window, NULLHANDLE, SWP_HIDE);

        let hswitch = Hswitch(self.h_parent_window.0);
        if let Some(swctl) = self.pm.switch_entries.get_mut(&hswitch) {
            swctl.uch_visibility = visibility;
        }

        self.pm.set_window_pos(
            self.h_parent_window,
            NULLHANDLE,
            SWP_ACTIVATE | SWP_SHOW,
        );
    }

    /// Instantiates an `Os2Timer` (`OS2Factory::createOSTimer`).
    pub fn create_os_timer(&self, command_name: impl Into<String>) -> Os2Timer {
        Os2Timer {
            command_name: command_name.into(),
            parent_client: self.h_parent_client_window,
        }
    }

    /// Instantiates an `Os2Window` and registers it in `window_map` (`OS2Factory::createOSWindow`).
    pub fn create_os_window(
        &mut self,
        window: GenericWindowRef,
        drag_drop: bool,
        play_on_drop: bool,
        parent: Option<Hwnd>,
        window_type: WindowType,
    ) -> Os2Window {
        let hwnd = self
            .pm
            .register_owned_window(self.h_parent_client_window, window.title.clone());
        self.window_map.insert(hwnd, window.clone());
        Os2Window {
            hwnd,
            window_id: window.id,
            instance: self.h_inst,
            parent_client: self.h_parent_client_window,
            owner: parent,
            drag_drop,
            play_on_drop,
            window_type,
        }
    }

    /// Instantiates an `Os2Tooltip` (`OS2Factory::createOSTooltip`).
    pub fn create_os_tooltip(&self) -> Os2Tooltip {
        Os2Tooltip {
            instance: self.h_inst,
            parent_client: self.h_parent_client_window,
        }
    }

    /// Instantiates an `Os2Popup` bound to the first created window (`OS2Factory::createOSPopup`).
    pub fn create_os_popup(&mut self) -> VlcResult<Os2Popup> {
        let Some((&first_hwnd, _)) = self.window_map.iter().next() else {
            let msg = "no window has been created before the popup!";
            self.pm.error_logs.push(msg.to_string());
            return Err(VlcError::NoObj);
        };
        Ok(Os2Popup {
            target_window: first_hwnd,
        })
    }

    /// Returns the directory separator (`OS2Factory::getDirSeparator`).
    pub fn get_dir_separator(&self) -> &str {
        &self.dir_sep
    }

    /// Returns the skins resource search path list (`OS2Factory::getResourcePath`).
    pub fn get_resource_path(&self) -> &[String] {
        &self.resource_path
    }

    /// Queries desktop screen width (`SV_CXSCREEN`).
    pub fn get_screen_width(&self) -> i32 {
        self.pm.screen_width
    }

    /// Queries desktop screen height (`SV_CYSCREEN`).
    pub fn get_screen_height(&self) -> i32 {
        self.pm.screen_height
    }

    /// Returns monitor origin and dimensions for a window (`OS2Factory::getMonitorInfo`).
    pub fn get_monitor_info_for_window(&self, _window: Option<&Os2Window>) -> (i32, i32, i32, i32) {
        (0, 0, self.get_screen_width(), self.get_screen_height())
    }

    /// Returns monitor origin and dimensions for a screen index (`OS2Factory::getMonitorInfo`).
    pub fn get_monitor_info_for_screen(&self, _num_screen: i32) -> (i32, i32, i32, i32) {
        (0, 0, self.get_screen_width(), self.get_screen_height())
    }

    /// Returns the desktop work area (`OS2Factory::getWorkArea`).
    pub fn get_work_area(&self, _window: Option<&GenericWindowRef>) -> SkinsRect {
        SkinsRect::new(0, 0, self.get_screen_width(), self.get_screen_height())
    }

    /// Queries pointer position and converts OS/2 bottom-left Y to top-left Y
    /// (`OS2Factory::getMousePos`).
    pub fn get_mouse_pos(&self) -> (i32, i32) {
        let ptl = self.pm.pointer_pos;
        let x_pos = ptl.x;
        let y_pos = (self.get_screen_height() - 1) - ptl.y;
        (x_pos, y_pos)
    }

    /// Updates the desktop mouse pointer and records `cursor_type` (`OS2Factory::changeCursor`).
    pub fn change_cursor(&mut self, cursor_type: CursorType) {
        let sptr_id = cursor_type.to_os2_sptr();
        self.pm.current_pointer = Hpointer(sptr_id as usize);
        self.cursor_type = cursor_type;
    }

    /// Returns the current cursor type (`OS2Factory::getCursorType`).
    pub fn get_cursor_type(&self) -> CursorType {
        self.cursor_type
    }

    /// Returns the parent client window handle (`OS2Factory::getParentWindow`).
    pub fn get_parent_window(&self) -> Hwnd {
        self.h_parent_client_window
    }

    /// Returns the parent frame window handle.
    pub fn get_parent_frame_window(&self) -> Hwnd {
        self.h_parent_window
    }

    /// Returns the saved original frame procedure before subclassing.
    pub fn get_old_frame_proc(&self) -> FrameWindowProc {
        self.old_frame_proc
    }

    /// Recursively deletes a directory and all its contents (`OS2Factory::rmDir`).
    pub fn rm_dir(&self, path: impl AsRef<Path>) -> VlcResult<()> {
        rm_dir_recursive(path.as_ref())
    }
}

impl Drop for Os2Factory {
    fn drop(&mut self) {
        self.destroy();
    }
}

/// Recursively deletes `path` and everything it contains, mirroring
/// `OS2Factory::rmDir(const std::string &rPath)`.
pub fn rm_dir_recursive(path: &Path) -> VlcResult<()> {
    let Ok(entries) = fs::read_dir(path) else {
        return Ok(());
    };

    for entry_res in entries {
        let entry = entry_res.map_err(|e| VlcError::Io(e.to_string()))?;
        let name = entry.file_name();
        if name == "." || name == ".." {
            continue;
        }
        let child_path = entry.path();
        let meta = fs::symlink_metadata(&child_path).map_err(|e| VlcError::Io(e.to_string()))?;
        if meta.is_dir() {
            rm_dir_recursive(&child_path)?;
        } else {
            fs::remove_file(&child_path).map_err(|e| VlcError::Io(e.to_string()))?;
        }
    }

    fs::remove_dir(path).map_err(|e| VlcError::Io(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn init_morphs_pm_restores_fpu_and_builds_resource_paths() {
        let mut factory = Os2Factory::new();
        factory.pm.fpu_cw = 0x037F;
        factory.pm.fpu_cw_clobbered_by_msg_queue = 0x0000;
        factory.pm.user_data_dir = Some("C:\\Users\\vlc".to_string());
        factory.pm.sys_pkg_data_dir = Some("C:\\VLC".to_string());

        assert!(factory.init());
        assert_eq!(factory.pm.pib.pib_ultype, PIB_ULTYPE_PM);
        // Masked bits (EM | IC | RC | PC) must match original 0x037F.
        assert_eq!(factory.pm.fpu_cw & FPU_CW_RESTORE_MASK, 0x037F & FPU_CW_RESTORE_MASK);
        assert_eq!(factory.get_dir_separator(), "\\");
        assert_eq!(
            factory.get_resource_path(),
            &[
                "C:\\Users\\vlc\\skins",
                "C:\\VLC\\skins",
                "C:\\VLC\\skins2",
                "C:\\VLC\\share\\skins",
                "C:\\VLC\\share\\skins2",
                "C:\\VLC\\vlc\\skins",
                "C:\\VLC\\vlc\\skins2",
            ]
        );
        assert_eq!(factory.get_cursor_type(), CursorType::DefaultArrow);
        assert_ne!(factory.get_parent_window(), NULLHANDLE);
    }

    #[test]
    fn frame_proc_propagates_minimize_restore_and_handles_syscommands() {
        let mut factory = Os2Factory::new();
        assert!(factory.init());

        let child = factory.create_os_window(
            GenericWindowRef {
                id: 1,
                title: "Main".to_string(),
                window_type: WindowType::TopWindow,
                left: 0,
                top: 0,
                width: 320,
                height: 240,
            },
            true,
            false,
            None,
            WindowType::TopWindow,
        );

        // First OS2Proc call subclasses parent frame window and dispatches child event.
        factory.os2_proc(child.hwnd, 0x9999, 10, 20);
        assert_eq!(factory.get_old_frame_proc(), FrameWindowProc::DefaultFrameProc);
        assert_eq!(
            factory.pm.windows[&factory.get_parent_frame_window()].frame_proc,
            FrameWindowProc::Os2FrameProc
        );
        assert_eq!(
            factory.get_os_loop().dispatched_events,
            vec![(child.hwnd, 0x9999, 10, 20)]
        );

        // WM_ADJUSTWINDOWPOS propagates SWP_MINIMIZE to owned child windows.
        let swp = Swp {
            fl: SWP_MINIMIZE | SWP_MOVE,
            ..Swp::default()
        };
        factory.os2_frame_proc(
            factory.get_parent_frame_window(),
            WM_ADJUSTWINDOWPOS,
            0,
            0,
            Some(&swp),
        );
        assert!(factory.pm.windows[&child.hwnd].minimized);

        // WM_SYSCOMMAND SC_RESTORE / SC_MINIMIZE / SC_CLOSE
        factory.os2_frame_proc(
            factory.get_parent_frame_window(),
            WM_SYSCOMMAND,
            SC_MINIMIZE as Mparam,
            0,
            None,
        );
        assert_eq!(factory.pm.tooltip_hidden_count, 1);
        assert!(factory.pm.windows[&factory.get_parent_frame_window()].minimized);

        factory.os2_frame_proc(
            factory.get_parent_frame_window(),
            WM_SYSCOMMAND,
            SC_RESTORE as Mparam,
            0,
            None,
        );
        assert!(!factory.pm.windows[&factory.get_parent_frame_window()].minimized);

        factory.os2_frame_proc(
            factory.get_parent_frame_window(),
            WM_SYSCOMMAND,
            SC_CLOSE as Mparam,
            0,
            None,
        );
        assert!(factory.pm.quit_requested);
    }

    #[test]
    fn mouse_coords_invert_y_cursor_maps_and_taskbar_visibility_toggles() {
        let mut factory = Os2Factory::new();
        factory.pm.screen_width = 1280;
        factory.pm.screen_height = 720;
        factory.pm.pointer_pos = PointL { x: 100, y: 19 };
        assert!(factory.init());

        assert_eq!(factory.get_mouse_pos(), (100, 700));
        assert_eq!(factory.get_work_area(None), SkinsRect::new(0, 0, 1280, 720));
        assert_eq!(factory.get_monitor_info_for_screen(0), (0, 0, 1280, 720));

        factory.change_cursor(CursorType::ResizeNWSE);
        assert_eq!(factory.get_cursor_type(), CursorType::ResizeNWSE);
        assert_eq!(factory.pm.current_pointer, Hpointer(SPTR_SIZENWSE as usize));

        factory.remove_from_task_bar();
        let sw_key = Hswitch(factory.get_parent_frame_window().0);
        assert_eq!(factory.pm.switch_entries[&sw_key].uch_visibility, SWL_INVISIBLE);
        assert!(factory.pm.windows[&factory.get_parent_frame_window()].visible);

        factory.add_in_task_bar();
        assert_eq!(factory.pm.switch_entries[&sw_key].uch_visibility, SWL_VISIBLE);

        // Popup creation fails cleanly when no window has been created yet.
        assert_eq!(factory.create_os_popup(), Err(VlcError::NoObj));
    }

    #[test]
    fn rm_dir_deletes_nested_tree_safely() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!("vlc_os2_factory_test_{unique}"));
        let nested = root.join("sub").join("deep");
        fs::create_dir_all(&nested).expect("create test directory tree");
        fs::write(root.join("a.txt"), b"alpha").expect("write root file");
        fs::write(nested.join("b.txt"), b"beta").expect("write nested file");

        let factory = Os2Factory::new();
        factory.rm_dir(&root).expect("rm_dir succeeds");
        assert!(!root.exists());
        // Missing directory is a benign no-op, matching `if (!dir) return;`.
        factory.rm_dir(&root).expect("rm_dir on missing dir is ok");
    }
}
