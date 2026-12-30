//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/win32/win32_window.cpp`
//! (with declarations from `modules/gui/skins2/win32/win32_window.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! Licensed under GPL-2.0-or-later (compatible with LGPL-2.1-or-later / GPL-2.0-or-later
//! MediaStrike VLC port guidelines).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use crate::prelude::*;

/// Fading / layered window color-key flag (`LWA_COLORKEY`).
pub const LWA_COLORKEY: u32 = 0x0000_0001;
/// Fading / layered window alpha flag (`LWA_ALPHA`).
pub const LWA_ALPHA: u32 = 0x0000_0002;

/// Extended window style enabling layered transparency (`WS_EX_LAYERED`).
pub const WS_EX_LAYERED: u32 = 0x0008_0000;
/// Extended window style for tool windows (`WS_EX_TOOLWINDOW`).
pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
/// Extended window style suppressing parent creation/destruction notifications (`WS_EX_NOPARENTNOTIFY`).
pub const WS_EX_NOPARENTNOTIFY: u32 = 0x0000_0004;
/// Extended window style forcing a top-level window onto the taskbar (`WS_EX_APPWINDOW`).
pub const WS_EX_APPWINDOW: u32 = 0x0004_0000;

/// Window style for a child window (`WS_CHILD`).
pub const WS_CHILD: u32 = 0x4000_0000;
/// Window style for a pop-up window (`WS_POPUP`).
pub const WS_POPUP: u32 = 0x8000_0000;
/// Window style excluding child window areas during parent drawing (`WS_CLIPCHILDREN`).
pub const WS_CLIPCHILDREN: u32 = 0x0200_0000;
/// Window style excluding sibling windows during drawing (`WS_CLIPSIBLINGS`).
pub const WS_CLIPSIBLINGS: u32 = 0x0400_0000;

/// `ShowWindow` command to hide a window (`SW_HIDE`).
pub const SW_HIDE: i32 = 0;
/// `ShowWindow` command to activate and display a window (`SW_SHOW`).
pub const SW_SHOW: i32 = 5;

/// `GetWindowLongPtr` / `SetWindowLongPtr` index for extended styles (`GWL_EXSTYLE`).
pub const GWL_EXSTYLE: i32 = -20;
/// `GetWindowLongPtr` / `SetWindowLongPtr` index for per-window user data (`GWLP_USERDATA`).
pub const GWLP_USERDATA: i32 = -21;

/// `SetWindowPos` flag retaining current size (`SWP_NOSIZE`).
pub const SWP_NOSIZE: u32 = 0x0001;
/// `SetWindowPos` flag retaining current position (`SWP_NOMOVE`).
pub const SWP_NOMOVE: u32 = 0x0002;

/// `SetWindowPos` z-order sentinel: top of z-order (`HWND_TOP`).
pub const HWND_TOP: isize = 0;
/// `SetWindowPos` z-order sentinel: bottom of z-order (`HWND_BOTTOM`).
pub const HWND_BOTTOM: isize = 1;
/// `SetWindowPos` z-order sentinel: above all non-topmost windows (`HWND_TOPMOST`).
pub const HWND_TOPMOST: isize = -1;
/// `SetWindowPos` z-order sentinel: above non-topmost windows, below topmost (`HWND_NOTOPMOST`).
pub const HWND_NOTOPMOST: isize = -2;

/// Default skins2 Win32 window title (`TEXT("VlC Media Player")` in upstream).
pub const VLC_WINDOW_NAME: &str = "VlC Media Player";
/// Default skins2 Win32 window class name (`TEXT("SkinWindowClass")` in upstream).
pub const VLC_WINDOW_CLASS: &str = "SkinWindowClass";

/// Opaque Win32 window handle (`HWND`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Win32Hwnd(pub usize);

impl Win32Hwnd {
    /// Null window handle sentinel.
    pub const NULL: Self = Self(0);

    /// Returns `true` when this handle is null (`0`).
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Win32 pixel rectangle (`RECT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Win32Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Skins2 generic window classification (`GenericWindow::WindowType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    #[default]
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

/// Resolved Win32 `CreateWindowEx` creation parameters for a skins2 window.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WindowCreationSpec {
    pub ex_style: u32,
    pub style: u32,
    pub class_name: &'static str,
    pub window_name: &'static str,
    pub parent: Win32Hwnd,
    pub h_instance: usize,
}

/// Z-order placement state recorded by `SetWindowPos`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ZOrderState {
    #[default]
    Normal,
    Top,
    Bottom,
    Topmost,
    NotTopmost,
}

impl ZOrderState {
    /// Maps an `HWND_*` sentinel value into `ZOrderState`.
    pub const fn from_hwnd_insert_after(hwnd_insert_after: isize) -> Self {
        match hwnd_insert_after {
            HWND_BOTTOM => Self::Bottom,
            HWND_TOPMOST => Self::Topmost,
            HWND_NOTOPMOST => Self::NotTopmost,
            HWND_TOP => Self::Top,
            _ => Self::Normal,
        }
    }
}

/// Window handle type (`vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VlcWindowType {
    #[default]
    Invalid,
    Hwnd,
}

/// Descriptor populated by `Win32Window::set_os_handle` (`vlc_window_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowDescriptor {
    pub kind: VlcWindowType,
    pub has_double_click: bool,
    pub hwnd: Win32Hwnd,
}

/// State of an individual Win32 window managed inside `Win32FactoryState`.
#[derive(Debug, Clone, PartialEq)]
pub struct NativeWindowRecord {
    pub hwnd: Win32Hwnd,
    pub parent: Win32Hwnd,
    pub h_instance: usize,
    pub class_name: String,
    pub window_name: String,
    pub ex_style: u32,
    pub style: u32,
    pub user_data: usize,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub visible: bool,
    pub z_order: ZOrderState,
    pub opacity: u8,
    pub color_key: u32,
    pub layered_flags: u32,
    pub drag_drop_registered: bool,
    pub invalidated_rects: Vec<Win32Rect>,
    pub update_count: u32,
    pub repaint_count: u32,
}

/// Safe pure-Rust Win32 window manager/factory state mirroring `Win32Factory`
/// and `VoutManager` interactions in `win32_window.cpp`.
#[derive(Debug)]
pub struct Win32FactoryState {
    next_hwnd: usize,
    parent_window: Win32Hwnd,
    vout_main_window: Option<Win32Hwnd>,
    windows: HashMap<Win32Hwnd, NativeWindowRecord>,
    /// Mirrors `Win32Factory::m_windowMap`: maps `HWND` to `GenericWindow` ID (`None` for NULL).
    pub window_map: HashMap<Win32Hwnd, Option<usize>>,
    foreground_window: Option<Win32Hwnd>,
    /// Fault-injection switch to exercise the `!m_hWnd` error path deterministically.
    pub fail_next_create: bool,
    /// Fault-injection switch to exercise the `SetParent` failure path deterministically.
    pub fail_next_set_parent: bool,
}

impl Default for Win32FactoryState {
    fn default() -> Self {
        Self::new(Win32Hwnd(0x0001_0000))
    }
}

impl Win32FactoryState {
    /// Creates a new factory state with the root hidden owner window handle.
    pub fn new(parent_window: Win32Hwnd) -> Self {
        Self {
            next_hwnd: 0x0002_0000,
            parent_window,
            vout_main_window: None,
            windows: HashMap::new(),
            window_map: HashMap::new(),
            foreground_window: None,
            fail_next_create: false,
            fail_next_set_parent: false,
        }
    }

    /// Creates a shared reference-counted handle to `Win32FactoryState`.
    pub fn new_shared(parent_window: Win32Hwnd) -> Rc<RefCell<Self>> {
        Rc::new(RefCell::new(Self::new(parent_window)))
    }

    /// Returns the root owner window handle (`Win32Factory::getParentWindow`).
    pub const fn get_parent_window(&self) -> Win32Hwnd {
        self.parent_window
    }

    /// Sets the vout main window handle (`VoutManager::getVoutMainWindow()->getOSWindow()->getHandle()`).
    pub fn set_vout_main_window(&mut self, hwnd: Option<Win32Hwnd>) {
        self.vout_main_window = hwnd;
    }

    /// Returns the registered vout main window handle, if any.
    pub const fn vout_main_window(&self) -> Option<Win32Hwnd> {
        self.vout_main_window
    }

    /// Returns the current foreground window handle, if set.
    pub const fn foreground_window(&self) -> Option<Win32Hwnd> {
        self.foreground_window
    }

    /// Looks up a live native window record by `HWND`.
    pub fn get_window(&self, hwnd: Win32Hwnd) -> Option<&NativeWindowRecord> {
        self.windows.get(&hwnd)
    }

    /// Resolves the `CreateWindowEx` style and parent handle for a `WindowType`.
    pub fn resolve_creation_spec(
        &self,
        window_type: WindowType,
        h_inst: usize,
        parent_window_hwnd: Option<Win32Hwnd>,
    ) -> VlcResult<WindowCreationSpec> {
        let (ex_style, style, parent) = match window_type {
            WindowType::VoutWindow => {
                let parent = parent_window_hwnd.ok_or_else(|| {
                    VlcError::InvalidArg(
                        "VoutWindow requires a non-null parent Win32Window".to_string(),
                    )
                })?;
                (
                    WS_EX_TOOLWINDOW | WS_EX_NOPARENTNOTIFY,
                    WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                    parent,
                )
            }
            WindowType::FullscreenWindow => {
                (WS_EX_APPWINDOW, WS_POPUP | WS_CLIPCHILDREN, Win32Hwnd::NULL)
            }
            WindowType::FscWindow => {
                let parent = self.vout_main_window.ok_or_else(|| {
                    VlcError::NoObj
                })?;
                (
                    WS_EX_APPWINDOW,
                    WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                    parent,
                )
            }
            WindowType::TopWindow => (
                0,
                WS_POPUP | WS_CLIPCHILDREN,
                self.parent_window,
            ),
        };

        Ok(WindowCreationSpec {
            ex_style,
            style,
            class_name: VLC_WINDOW_CLASS,
            window_name: VLC_WINDOW_NAME,
            parent,
            h_instance: h_inst,
        })
    }

    fn create_window_ex(&mut self, spec: &WindowCreationSpec) -> VlcResult<Win32Hwnd> {
        if self.fail_next_create {
            self.fail_next_create = false;
            return Err(VlcError::Generic("CreateWindow failed".to_string()));
        }

        let hwnd = Win32Hwnd(self.next_hwnd);
        self.next_hwnd = self.next_hwnd.saturating_add(1);

        let record = NativeWindowRecord {
            hwnd,
            parent: spec.parent,
            h_instance: spec.h_instance,
            class_name: spec.class_name.to_string(),
            window_name: spec.window_name.to_string(),
            ex_style: spec.ex_style,
            style: spec.style,
            user_data: 0,
            left: 0,
            top: 0,
            width: 0,
            height: 0,
            visible: false,
            z_order: ZOrderState::Normal,
            opacity: 255,
            color_key: 0,
            layered_flags: 0,
            drag_drop_registered: false,
            invalidated_rects: Vec::new(),
            update_count: 0,
            repaint_count: 0,
        };
        self.windows.insert(hwnd, record);
        Ok(hwnd)
    }
}

/// Win32 implementation of `OSWindow` (`Win32Window` in `win32_window.hpp` / `win32_window.cpp`).
#[derive(Debug)]
pub struct Win32Window {
    factory: Rc<RefCell<Win32FactoryState>>,
    intf_id: usize,
    generic_window_id: usize,
    h_wnd: Win32Hwnd,
    h_wnd_parent: Win32Hwnd,
    drag_drop: bool,
    drop_target_active: bool,
    is_layered: Cell<bool>,
    window_type: WindowType,
}

impl Win32Window {
    /// Creates and registers a new Win32 skin window (`Win32Window::Win32Window`).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        factory: Rc<RefCell<Win32FactoryState>>,
        intf_id: usize,
        generic_window_id: usize,
        h_inst: usize,
        _h_parent_window: Win32Hwnd,
        drag_drop: bool,
        parent_window: Option<&Win32Window>,
        window_type: WindowType,
    ) -> VlcResult<Self> {
        let parent_hwnd_arg = parent_window.map(|w| w.get_handle());

        let (h_wnd, h_wnd_parent, drop_target_active) = {
            let mut state = factory.borrow_mut();
            let spec = state.resolve_creation_spec(window_type, h_inst, parent_hwnd_arg)?;
            let hwnd = state.create_window_ex(&spec)?;

            if let Some(rec) = state.windows.get_mut(&hwnd) {
                rec.user_data = intf_id;
                if drag_drop {
                    rec.drag_drop_registered = true;
                }
            }
            state.window_map.insert(hwnd, Some(generic_window_id));

            (hwnd, spec.parent, drag_drop)
        };

        Ok(Self {
            factory,
            intf_id,
            generic_window_id,
            h_wnd,
            h_wnd_parent,
            drag_drop,
            drop_target_active,
            is_layered: Cell::new(false),
            window_type,
        })
    }

    /// Returns the native window handle (`Win32Window::getHandle`).
    pub const fn get_handle(&self) -> Win32Hwnd {
        self.h_wnd
    }

    /// Returns the recorded parent window handle (`m_hWnd_parent`).
    pub const fn get_parent_handle(&self) -> Win32Hwnd {
        self.h_wnd_parent
    }

    /// Returns the window type (`m_type`).
    pub const fn window_type(&self) -> WindowType {
        self.window_type
    }

    /// Returns the associated interface thread identifier (`getIntf()`).
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Returns the associated generic window identifier (`GenericWindow`).
    pub const fn generic_window_id(&self) -> usize {
        self.generic_window_id
    }

    /// Returns whether layered mode (`WS_EX_LAYERED`) has been enabled (`m_isLayered`).
    pub fn is_layered(&self) -> bool {
        self.is_layered.get()
    }

    /// Reparents and moves/resizes the window (`Win32Window::reparent`).
    pub fn reparent(
        &mut self,
        parent: &Win32Window,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> VlcResult<()> {
        let new_parent = parent.get_handle();
        let mut state = self.factory.borrow_mut();

        if state.fail_next_set_parent {
            state.fail_next_set_parent = false;
            return Err(VlcError::Generic("SetParent failed".to_string()));
        }

        let rec = state.windows.get_mut(&self.h_wnd).ok_or(VlcError::NoObj)?;
        rec.parent = new_parent;
        rec.left = x;
        rec.top = y;
        rec.width = w;
        rec.height = h;
        rec.repaint_count = rec.repaint_count.saturating_add(1);
        self.h_wnd_parent = new_parent;
        Ok(())
    }

    /// Marks the given rectangle invalid and triggers an immediate update (`Win32Window::invalidateRect`).
    pub fn invalidate_rect(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        let rect = Win32Rect {
            left: x,
            top: y,
            right: x.saturating_add(w),
            bottom: y.saturating_add(h),
        };
        let mut state = self.factory.borrow_mut();
        if let Some(rec) = state.windows.get_mut(&self.h_wnd) {
            rec.invalidated_rects.push(rect);
            rec.update_count = rec.update_count.saturating_add(1);
            true
        } else {
            false
        }
    }

    /// Shows the window with type-specific z-order placement (`Win32Window::show`).
    pub fn show(&self) {
        let mut state = self.factory.borrow_mut();
        if let Some(rec) = state.windows.get_mut(&self.h_wnd) {
            if self.window_type == WindowType::VoutWindow {
                rec.z_order = ZOrderState::from_hwnd_insert_after(HWND_BOTTOM);
            } else if self.window_type == WindowType::FullscreenWindow {
                rec.z_order = ZOrderState::from_hwnd_insert_after(HWND_TOPMOST);
            }
            rec.visible = true;
        }
    }

    /// Hides the window (`Win32Window::hide`).
    pub fn hide(&self) {
        let mut state = self.factory.borrow_mut();
        if let Some(rec) = state.windows.get_mut(&self.h_wnd) {
            rec.visible = false;
        }
    }

    /// Moves and resizes the window (`Win32Window::moveResize`).
    pub fn move_resize(&self, left: i32, top: i32, width: i32, height: i32) {
        let mut state = self.factory.borrow_mut();
        if let Some(rec) = state.windows.get_mut(&self.h_wnd) {
            rec.left = left;
            rec.top = top;
            rec.width = width;
            rec.height = height;
            rec.repaint_count = rec.repaint_count.saturating_add(1);
        }
    }

    /// Raises the window to the foreground (`Win32Window::raise`).
    pub fn raise(&self) {
        let mut state = self.factory.borrow_mut();
        if state.windows.contains_key(&self.h_wnd) {
            state.foreground_window = Some(self.h_wnd);
        }
    }

    /// Sets the window opacity in `0..=255`, enabling `WS_EX_LAYERED` lazily (`Win32Window::setOpacity`).
    pub fn set_opacity(&self, value: u8) {
        let mut state = self.factory.borrow_mut();
        if let Some(rec) = state.windows.get_mut(&self.h_wnd) {
            if !self.is_layered.get() {
                rec.ex_style |= WS_EX_LAYERED;
                self.is_layered.set(true);
            }
            rec.color_key = 0;
            rec.opacity = value;
            rec.layered_flags = LWA_ALPHA;
        }
    }

    /// Toggles topmost z-order placement (`Win32Window::toggleOnTop`).
    pub fn toggle_on_top(&self, on_top: bool) {
        let insert_after = if on_top { HWND_TOPMOST } else { HWND_NOTOPMOST };
        let mut state = self.factory.borrow_mut();
        if let Some(rec) = state.windows.get_mut(&self.h_wnd) {
            rec.z_order = ZOrderState::from_hwnd_insert_after(insert_after);
        }
    }

    /// Populates a `vlc_window_t` descriptor with this window's `HWND` (`Win32Window::setOSHandle`).
    pub fn set_os_handle(&self, wnd: &mut VlcWindowDescriptor) {
        wnd.kind = VlcWindowType::Hwnd;
        wnd.has_double_click = true;
        wnd.hwnd = self.h_wnd;
    }
}

impl Drop for Win32Window {
    fn drop(&mut self) {
        let mut state = self.factory.borrow_mut();
        state.window_map.insert(self.h_wnd, None);

        if !self.h_wnd.is_null() {
            if self.drag_drop && self.drop_target_active {
                if let Some(rec) = state.windows.get_mut(&self.h_wnd) {
                    rec.drag_drop_registered = false;
                }
                self.drop_target_active = false;
            }
            if state.foreground_window == Some(self.h_wnd) {
                state.foreground_window = None;
            }
            state.windows.remove(&self.h_wnd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creation_styles_and_drop_cleanup() {
        let owner = Win32Hwnd(0x1000);
        let factory = Win32FactoryState::new_shared(owner);

        let top_hwnd = {
            let top = Win32Window::new(
                Rc::clone(&factory),
                42,
                101,
                0xABCD,
                Win32Hwnd::NULL,
                true,
                None,
                WindowType::TopWindow,
            )
            .expect("TopWindow creation succeeds");

            let hwnd = top.get_handle();
            assert!(!hwnd.is_null());
            assert_eq!(top.get_parent_handle(), owner);

            let state = factory.borrow();
            let rec = state.get_window(hwnd).expect("window exists");
            assert_eq!(rec.ex_style, 0);
            assert_eq!(rec.style, WS_POPUP | WS_CLIPCHILDREN);
            assert_eq!(rec.window_name, VLC_WINDOW_NAME);
            assert_eq!(rec.class_name, VLC_WINDOW_CLASS);
            assert_eq!(rec.user_data, 42);
            assert!(rec.drag_drop_registered);
            assert_eq!(state.window_map.get(&hwnd), Some(&Some(101)));

            let mut desc = VlcWindowDescriptor::default();
            top.set_os_handle(&mut desc);
            assert_eq!(desc.kind, VlcWindowType::Hwnd);
            assert!(desc.has_double_click);
            assert_eq!(desc.hwnd, hwnd);

            hwnd
        };

        let state = factory.borrow();
        assert!(state.get_window(top_hwnd).is_none());
        assert_eq!(state.window_map.get(&top_hwnd), Some(&None));
    }

    #[test]
    fn vout_and_fsc_window_hierarchy() {
        let factory = Win32FactoryState::new_shared(Win32Hwnd(0x1000));

        let parent = Win32Window::new(
            Rc::clone(&factory),
            1,
            10,
            0x2000,
            Win32Hwnd::NULL,
            false,
            None,
            WindowType::TopWindow,
        )
        .unwrap();

        let vout = Win32Window::new(
            Rc::clone(&factory),
            1,
            11,
            0x2000,
            Win32Hwnd::NULL,
            false,
            Some(&parent),
            WindowType::VoutWindow,
        )
        .unwrap();

        assert_eq!(vout.get_parent_handle(), parent.get_handle());
        vout.show();
        {
            let state = factory.borrow();
            let rec = state.get_window(vout.get_handle()).unwrap();
            assert_eq!(rec.ex_style, WS_EX_TOOLWINDOW | WS_EX_NOPARENTNOTIFY);
            assert_eq!(rec.style, WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS);
            assert!(rec.visible);
            assert_eq!(rec.z_order, ZOrderState::Bottom);
        }

        factory.borrow_mut().set_vout_main_window(Some(vout.get_handle()));
        let fsc = Win32Window::new(
            Rc::clone(&factory),
            1,
            12,
            0x2000,
            Win32Hwnd::NULL,
            false,
            None,
            WindowType::FscWindow,
        )
        .unwrap();
        assert_eq!(fsc.get_parent_handle(), vout.get_handle());
        let state = factory.borrow();
        let fsc_rec = state.get_window(fsc.get_handle()).unwrap();
        assert_eq!(fsc_rec.ex_style, WS_EX_APPWINDOW);
        assert_eq!(fsc_rec.style, WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS);
    }

    #[test]
    fn opacity_zorder_reparent_and_invalidation() {
        let factory = Win32FactoryState::new_shared(Win32Hwnd(0x1000));
        let w1 = Win32Window::new(
            Rc::clone(&factory),
            7,
            20,
            1,
            Win32Hwnd::NULL,
            false,
            None,
            WindowType::FullscreenWindow,
        )
        .unwrap();
        let mut w2 = Win32Window::new(
            Rc::clone(&factory),
            7,
            21,
            1,
            Win32Hwnd::NULL,
            false,
            None,
            WindowType::TopWindow,
        )
        .unwrap();

        w1.show();
        w1.set_opacity(180);
        assert!(w1.is_layered());
        w1.set_opacity(255);
        w1.toggle_on_top(false);
        w1.raise();
        w1.hide();

        {
            let state = factory.borrow();
            let rec = state.get_window(w1.get_handle()).unwrap();
            assert_eq!(rec.ex_style & WS_EX_LAYERED, WS_EX_LAYERED);
            assert_eq!(rec.opacity, 255);
            assert_eq!(rec.layered_flags, LWA_ALPHA);
            assert_eq!(rec.z_order, ZOrderState::NotTopmost);
            assert!(!rec.visible);
            assert_eq!(state.foreground_window(), Some(w1.get_handle()));
        }

        w2.reparent(&w1, 10, 20, 640, 480).unwrap();
        assert_eq!(w2.get_parent_handle(), w1.get_handle());
        assert!(w2.invalidate_rect(5, 6, 100, 50));

        let state = factory.borrow();
        let rec2 = state.get_window(w2.get_handle()).unwrap();
        assert_eq!((rec2.left, rec2.top, rec2.width, rec2.height), (10, 20, 640, 480));
        assert_eq!(
            rec2.invalidated_rects,
            vec![Win32Rect {
                left: 5,
                top: 6,
                right: 105,
                bottom: 56,
            }]
        );
        assert_eq!(rec2.update_count, 1);
    }

    #[test]
    fn error_paths_are_reported() {
        let factory = Win32FactoryState::new_shared(Win32Hwnd(0x1000));
        factory.borrow_mut().fail_next_create = true;

        let err = Win32Window::new(
            Rc::clone(&factory),
            1,
            99,
            1,
            Win32Hwnd::NULL,
            false,
            None,
            WindowType::TopWindow,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));

        let missing_parent = Win32Window::new(
            Rc::clone(&factory),
            1,
            100,
            1,
            Win32Hwnd::NULL,
            false,
            None,
            WindowType::VoutWindow,
        )
        .unwrap_err();
        assert!(matches!(missing_parent, VlcError::InvalidArg(_)));
    }
}
