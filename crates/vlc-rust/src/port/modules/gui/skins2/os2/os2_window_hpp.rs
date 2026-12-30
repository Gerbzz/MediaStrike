//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/os2/os2_window.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/os2/os2_window.hpp` (with behavioral semantics from
//!   `os2_window.cpp`, `../src/os_window.hpp`, `../src/generic_window.hpp`, and `vlc_window.h`)
//! - Copyright (C) 2003, 2013 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière, KO Myung-Hun
//! - License: GPL-2.0-or-later (skins2) / LGPL-2.1-or-later (`vlc_window.h`)

use std::cell::{Cell, RefCell};

use crate::prelude::*;

/// Null OS/2 Presentation Manager window handle (`NULLHANDLE`).
pub const NULL_HANDLE: Hwnd = Hwnd(0);

/// OS/2 special desktop parent handle (`HWND_DESKTOP`).
pub const HWND_DESKTOP: Hwnd = Hwnd(1);

/// OS/2 Z-order sentinel placing the window at the top (`HWND_TOP`).
pub const HWND_TOP: Hwnd = Hwnd(3);

/// OS/2 Z-order sentinel placing the window at the bottom (`HWND_BOTTOM`).
pub const HWND_BOTTOM: Hwnd = Hwnd(4);

/// OS/2 window style flag: clip child windows (`WS_CLIPCHILDREN`).
pub const WS_CLIPCHILDREN: u32 = 0x0001_0000;

/// OS/2 window style flag: clip sibling windows (`WS_CLIPSIBLINGS`).
pub const WS_CLIPSIBLINGS: u32 = 0x0002_0000;

/// OS/2 `WinSetWindowPos` flags (`SWP_*`).
pub const SWP_SIZE: u32 = 0x0001;
pub const SWP_MOVE: u32 = 0x0002;
pub const SWP_ZORDER: u32 = 0x0004;
pub const SWP_SHOW: u32 = 0x0008;
pub const SWP_HIDE: u32 = 0x0010;
pub const SWP_ACTIVATE: u32 = 0x0080;

/// Default window title used by OS/2 skins2 windows (`"VlC Media Player"`).
pub const OS2_WINDOW_TITLE: &str = "VlC Media Player";

/// Default window class registered by OS2Factory (`"SkinWindowClass"`).
pub const OS2_WINDOW_CLASS: &str = "SkinWindowClass";

/// Opaque OS/2 module handle (`HMODULE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct HModule(pub usize);

/// Opaque OS/2 window handle (`HWND`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Hwnd(pub usize);

impl Hwnd {
    /// Returns `true` if the handle is non-null (`!= NULLHANDLE`).
    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }
}

/// Window type mirroring `GenericWindow::WindowType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    #[default]
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

/// Window handle type mirroring `enum vlc_window_type` in `vlc_window.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcWindowType {
    #[default]
    Dummy = 0,
    Xid = 1,
    Hwnd = 2,
    NsObject = 3,
    AndroidNative = 4,
    Wayland = 5,
    Dcomp = 6,
    Kms = 7,
    Mmal = 8,
}

/// Constant mirroring `VLC_WINDOW_TYPE_HWND`.
pub const VLC_WINDOW_TYPE_HWND: VlcWindowType = VlcWindowType::Hwnd;

/// Capability flags mirroring `vlc_window_t::info`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowInfo {
    /// Whether double-click events are sent natively by the window backend.
    pub has_double_click: bool,
}

/// Native window handle union representation mirroring `vlc_window_t::handle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowNativeHandle {
    /// Win32 or OS/2 `HWND` (`handle.hwnd`).
    pub hwnd: Option<Hwnd>,
}

/// Minimal `vlc_window_t` projection modified by `OS2Window::setOSHandle`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub info: VlcWindowInfo,
    pub handle: VlcWindowNativeHandle,
}

/// Window rectangle in top-left screen/parent coordinates and OS/2 bottom-up coordinates.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WindowRect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

/// OS/2 `RECTL` rectangle with bottom-left origin (`xLeft`, `yBottom`, `xRight`, `yTop`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Rectl {
    pub x_left: i32,
    pub y_bottom: i32,
    pub x_right: i32,
    pub y_top: i32,
}

/// Z-order placement state tracked for the OS/2 frame window.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ZOrder {
    #[default]
    Normal,
    Top,
    Bottom,
}

/// Abstract OS window delegate interface mirroring `class OSWindow`.
pub trait OsWindow {
    /// Show the window.
    fn show(&self);

    /// Hide the window.
    fn hide(&self);

    /// Move and resize the window.
    fn move_resize(&self, left: i32, top: i32, width: i32, height: i32);

    /// Bring the window on top.
    fn raise(&self);

    /// Set the opacity of the window (`0` = transparent, `255` = opaque).
    fn set_opacity(&self, value: u8);

    /// Toggle the window on top.
    fn toggle_on_top(&self, on_top: bool);

    /// Configure the `vlc_window_t` OS handle and capabilities.
    fn set_os_handle(&self, wnd: &mut VlcWindow);

    /// Reparent the window and apply new geometry.
    fn reparent(&mut self, parent: &dyn OsWindow, x: i32, y: i32, w: i32, h: i32);

    /// Invalidate a rectangular region of the window surface.
    fn invalidate_rect(&self, x: i32, y: i32, w: i32, h: i32) -> bool;

    /// Return the underlying client/OS handle for reparenting and handle assignment.
    fn os_handle(&self) -> Hwnd;
}

/// Construction parameters mirroring `OS2Window::OS2Window(...)`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Os2WindowInit {
    /// Module instance handle (`HMODULE hInst`).
    pub h_inst: HModule,
    /// Legacy parent window handle parameter (`HWND hParentWindow`).
    pub h_parent_window: Hwnd,
    /// Owner/root window handle supplied by `OS2Factory::getParentWindow()`.
    pub factory_owner_window: Hwnd,
    /// Whether the window handles drag-and-drop events (`bool dragDrop`).
    pub drag_drop: bool,
    /// Whether dropped media starts playback immediately (`bool playOnDrop`).
    pub play_on_drop: bool,
    /// Optional parent `OS2Window` client handle (`OS2Window *pParentWindow`).
    pub parent_window: Option<Hwnd>,
    /// Optional main vout parent handle used for `WindowType::FscWindow`.
    pub vout_main_window: Option<Hwnd>,
    /// Semantic skins2 window type (`GenericWindow::WindowType_t`).
    pub window_type: WindowType,
    /// Allocated frame window handle (`m_hWnd`).
    pub frame_hwnd: Hwnd,
    /// Allocated client window handle (`m_hWndClient`).
    pub client_hwnd: Hwnd,
}

/// Internal runtime state reflecting OS/2 Presentation Manager window state.
#[derive(Debug, Clone, Eq, PartialEq)]
struct Os2WindowState {
    rect: WindowRect,
    parent_height: i32,
    visible: bool,
    activated: bool,
    z_order: ZOrder,
    opacity: u8,
    last_invalidated: Option<Rectl>,
    last_swp_flags: u32,
}

impl Default for Os2WindowState {
    fn default() -> Self {
        Self {
            rect: WindowRect::default(),
            parent_height: 0,
            visible: false,
            activated: false,
            z_order: ZOrder::Normal,
            opacity: u8::MAX,
            last_invalidated: None,
            last_swp_flags: 0,
        }
    }
}

/// OS/2 implementation of `OSWindow` mirroring `class OS2Window`.
#[derive(Debug)]
pub struct Os2Window {
    /// Module handle passed at construction (`hInst`).
    h_inst: HModule,
    /// Frame window handle (`m_hWnd`).
    h_wnd: Hwnd,
    /// Client window handle (`m_hWndClient`).
    h_wnd_client: Hwnd,
    /// Parent window handle (`m_hWnd_parent`).
    h_wnd_parent: Hwnd,
    /// Owner window handle set via `WinSetOwner` for top-level windows.
    owner_hwnd: Hwnd,
    /// Frame creation style flags (`WS_CLIPCHILDREN` / `WS_CLIPSIBLINGS`).
    window_style: u32,
    /// Indicates whether the window handles drag-and-drop events (`m_dragDrop`).
    drag_drop: bool,
    /// Indicates whether dropped media begins playback immediately (`playOnDrop`).
    play_on_drop: bool,
    /// Indicates whether the window is layered (`mutable bool m_isLayered`).
    is_layered: Cell<bool>,
    /// Parent window handle snapshot (`m_pParent`).
    parent_handle: Option<Hwnd>,
    /// Skins2 window type (`m_type`).
    window_type: WindowType,
    /// Interior-mutable PM state so `const` (`&self`) methods mirror C++ semantics.
    state: RefCell<Os2WindowState>,
}

impl Os2Window {
    /// Creates a new `Os2Window` following the constructor rules of `OS2Window`.
    pub fn new(init: Os2WindowInit) -> VlcResult<Self> {
        if !init.frame_hwnd.is_valid() || !init.client_hwnd.is_valid() {
            return Err(VlcError::InvalidArg(
                "OS2Window requires valid non-null frame and client handles".to_string(),
            ));
        }

        let (h_wnd_parent, owner_hwnd, window_style) = match init.window_type {
            WindowType::VoutWindow => {
                let parent = init.parent_window.filter(|h| h.is_valid()).ok_or_else(|| {
                    VlcError::InvalidArg(
                        "VoutWindow requires a valid parent OS2Window handle".to_string(),
                    )
                })?;
                (parent, NULL_HANDLE, WS_CLIPCHILDREN | WS_CLIPSIBLINGS)
            }
            WindowType::FullscreenWindow => (
                HWND_DESKTOP,
                init.factory_owner_window,
                WS_CLIPCHILDREN,
            ),
            WindowType::FscWindow => {
                let parent = init
                    .vout_main_window
                    .or(init.parent_window)
                    .filter(|h| h.is_valid())
                    .ok_or_else(|| {
                        VlcError::InvalidArg(
                            "FscWindow requires a valid vout main window handle".to_string(),
                        )
                    })?;
                (
                    HWND_DESKTOP,
                    parent,
                    WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                )
            }
            WindowType::TopWindow => (
                HWND_DESKTOP,
                init.factory_owner_window,
                WS_CLIPCHILDREN,
            ),
        };

        let _ = init.h_parent_window;

        Ok(Self {
            h_inst: init.h_inst,
            h_wnd: init.frame_hwnd,
            h_wnd_client: init.client_hwnd,
            h_wnd_parent,
            owner_hwnd,
            window_style,
            drag_drop: init.drag_drop,
            play_on_drop: init.play_on_drop,
            is_layered: Cell::new(false),
            parent_handle: init.parent_window,
            window_type: init.window_type,
            state: RefCell::new(Os2WindowState::default()),
        })
    }

    /// Converts top-left (`top`, `height`) into OS/2 bottom-up Y coordinate:
    /// `(parent_height - 1) - (top + height - 1)`.
    pub const fn invert_y(container_height: i32, top: i32, height: i32) -> i32 {
        (container_height - 1) - (top + height - 1)
    }

    /// Getter for the client window handle (`HWND getHandle() const { return m_hWndClient; }`).
    pub const fn get_handle(&self) -> Hwnd {
        self.h_wnd_client
    }

    /// Getter for the frame window handle (`m_hWnd`).
    pub const fn frame_handle(&self) -> Hwnd {
        self.h_wnd
    }

    /// Getter for the current parent window handle (`m_hWnd_parent`).
    pub const fn parent_handle(&self) -> Hwnd {
        self.h_wnd_parent
    }

    /// Getter for the owner window handle configured via `WinSetOwner`.
    pub const fn owner_handle(&self) -> Hwnd {
        self.owner_hwnd
    }

    /// Getter for the module handle (`HMODULE`).
    pub const fn module_handle(&self) -> HModule {
        self.h_inst
    }

    /// Getter for the frame creation style flags (`WS_*`).
    pub const fn window_style(&self) -> u32 {
        self.window_style
    }

    /// Returns whether drag-and-drop is enabled (`m_dragDrop`).
    pub const fn drag_drop(&self) -> bool {
        self.drag_drop
    }

    /// Returns whether play-on-drop is enabled (`playOnDrop`).
    pub const fn play_on_drop(&self) -> bool {
        self.play_on_drop
    }

    /// Returns whether the window is layered (`m_isLayered`).
    pub fn is_layered(&self) -> bool {
        self.is_layered.get()
    }

    /// Returns the skins2 window type (`m_type`).
    pub const fn window_type(&self) -> WindowType {
        self.window_type
    }

    /// Returns the parent `OS2Window` handle captured at construction, if any (`m_pParent`).
    pub const fn initial_parent(&self) -> Option<Hwnd> {
        self.parent_handle
    }

    /// Sets the reference container height used when converting top-down coordinates
    /// into OS/2 bottom-up coordinates during `move_resize`.
    pub fn set_parent_height(&self, parent_height: i32) {
        self.state.borrow_mut().parent_height = parent_height;
    }

    /// Returns the last logical window geometry.
    pub fn rect(&self) -> WindowRect {
        self.state.borrow().rect
    }

    /// Returns whether the window is currently visible.
    pub fn is_visible(&self) -> bool {
        self.state.borrow().visible
    }

    /// Returns whether the window is currently activated.
    pub fn is_activated(&self) -> bool {
        self.state.borrow().activated
    }

    /// Returns the stored opacity value (`255` = opaque; OS/2 does not alter layering).
    pub fn opacity(&self) -> u8 {
        self.state.borrow().opacity
    }

    /// Returns the current Z-order placement.
    pub fn z_order(&self) -> ZOrder {
        self.state.borrow().z_order
    }

    /// Returns the last invalidated OS/2 `RECTL` region, if any.
    pub fn last_invalidated_rect(&self) -> Option<Rectl> {
        self.state.borrow().last_invalidated
    }

    /// Returns the most recent `SWP_*` flags applied via `WinSetWindowPos`.
    pub fn last_swp_flags(&self) -> u32 {
        self.state.borrow().last_swp_flags
    }

    /// Show the window (`virtual void show() const`).
    pub fn show(&self) {
        let mut st = self.state.borrow_mut();
        match self.window_type {
            WindowType::VoutWindow => st.z_order = ZOrder::Bottom,
            WindowType::FullscreenWindow => st.z_order = ZOrder::Top,
            WindowType::TopWindow | WindowType::FscWindow => {}
        }
        st.visible = true;
        st.activated = true;
        st.last_swp_flags = SWP_SHOW | SWP_ACTIVATE;
    }

    /// Hide the window (`virtual void hide() const`).
    pub fn hide(&self) {
        let mut st = self.state.borrow_mut();
        st.visible = false;
        st.activated = false;
        st.last_swp_flags = SWP_HIDE;
    }

    /// Move and resize the window (`virtual void moveResize(int, int, int, int) const`).
    pub fn move_resize(&self, left: i32, top: i32, width: i32, height: i32) {
        let mut st = self.state.borrow_mut();
        st.rect = WindowRect {
            left,
            top,
            width,
            height,
        };
        st.last_swp_flags = SWP_MOVE | SWP_SIZE;
    }

    /// Computes the OS/2 bottom-up `y` coordinate for the current rectangle using `parent_height`.
    pub fn os2_bottom_y(&self) -> i32 {
        let st = self.state.borrow();
        Self::invert_y(st.parent_height, st.rect.top, st.rect.height)
    }

    /// Bring the window on top (`virtual void raise() const`).
    pub fn raise(&self) {
        let mut st = self.state.borrow_mut();
        st.z_order = ZOrder::Top;
        st.visible = true;
        st.last_swp_flags = SWP_ZORDER | SWP_SHOW;
    }

    /// Set the opacity of the window (`0` = transparent, `255` = opaque).
    ///
    /// Upstream OS/2 implementation notes that window opacity/layering is unsupported.
    pub fn set_opacity(&self, _value: u8) {
        self.is_layered.set(false);
    }

    /// Toggle the window on top (`virtual void toggleOnTop(bool onTop) const`).
    pub fn toggle_on_top(&self, on_top: bool) {
        let mut st = self.state.borrow_mut();
        if on_top {
            st.z_order = ZOrder::Top;
            st.last_swp_flags = SWP_ZORDER;
        } else {
            st.last_swp_flags = 0;
        }
    }

    /// Configure the `vlc_window_t` handle (`setOSHandle(vlc_window_t *pWnd) const`).
    pub fn set_os_handle(&self, wnd: &mut VlcWindow) {
        wnd.window_type = VLC_WINDOW_TYPE_HWND;
        wnd.info.has_double_click = true;
        wnd.handle.hwnd = Some(self.get_handle());
    }

    /// Reparent the window (`void reparent(OSWindow *parent, int x, int y, int w, int h)`).
    pub fn reparent(&mut self, parent: &dyn OsWindow, x: i32, y: i32, w: i32, h: i32) {
        let hwnd_parent = parent.os_handle();
        if hwnd_parent.is_valid() {
            self.h_wnd_parent = hwnd_parent;
            self.parent_handle = Some(hwnd_parent);
        }
        let mut st = self.state.borrow_mut();
        st.rect = WindowRect {
            left: x,
            top: y,
            width: w,
            height: h,
        };
        st.last_swp_flags = SWP_MOVE | SWP_SIZE;
    }

    /// Invalidate a window surface rectangle (`bool invalidateRect(int x, int y, int w, int h) const`).
    pub fn invalidate_rect(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        let mut st = self.state.borrow_mut();
        let inv_y = Self::invert_y(st.rect.height, y, h);
        st.last_invalidated = Some(Rectl {
            x_left: x,
            y_bottom: inv_y,
            x_right: x + w,
            y_top: inv_y + h,
        });
        true
    }
}

impl OsWindow for Os2Window {
    fn show(&self) {
        Os2Window::show(self);
    }

    fn hide(&self) {
        Os2Window::hide(self);
    }

    fn move_resize(&self, left: i32, top: i32, width: i32, height: i32) {
        Os2Window::move_resize(self, left, top, width, height);
    }

    fn raise(&self) {
        Os2Window::raise(self);
    }

    fn set_opacity(&self, value: u8) {
        Os2Window::set_opacity(self, value);
    }

    fn toggle_on_top(&self, on_top: bool) {
        Os2Window::toggle_on_top(self, on_top);
    }

    fn set_os_handle(&self, wnd: &mut VlcWindow) {
        Os2Window::set_os_handle(self, wnd);
    }

    fn reparent(&mut self, parent: &dyn OsWindow, x: i32, y: i32, w: i32, h: i32) {
        Os2Window::reparent(self, parent, x, y, w, h);
    }

    fn invalidate_rect(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        Os2Window::invalidate_rect(self, x, y, w, h)
    }

    fn os_handle(&self) -> Hwnd {
        self.get_handle()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_top_window(frame: usize, client: usize) -> Os2Window {
        Os2Window::new(Os2WindowInit {
            h_inst: HModule(1),
            h_parent_window: NULL_HANDLE,
            factory_owner_window: Hwnd(99),
            drag_drop: true,
            play_on_drop: false,
            parent_window: None,
            vout_main_window: None,
            window_type: WindowType::TopWindow,
            frame_hwnd: Hwnd(frame),
            client_hwnd: Hwnd(client),
        })
        .expect("TopWindow construction should succeed")
    }

    #[test]
    fn test_window_type_creation_rules() {
        let top = make_top_window(10, 11);
        assert_eq!(top.parent_handle(), HWND_DESKTOP);
        assert_eq!(top.owner_handle(), Hwnd(99));
        assert_eq!(top.window_style(), WS_CLIPCHILDREN);
        assert_eq!(top.get_handle(), Hwnd(11));

        let vout = Os2Window::new(Os2WindowInit {
            h_inst: HModule(1),
            h_parent_window: NULL_HANDLE,
            factory_owner_window: Hwnd(99),
            drag_drop: false,
            play_on_drop: false,
            parent_window: Some(top.get_handle()),
            vout_main_window: None,
            window_type: WindowType::VoutWindow,
            frame_hwnd: Hwnd(20),
            client_hwnd: Hwnd(21),
        })
        .expect("VoutWindow with parent should succeed");

        assert_eq!(vout.parent_handle(), Hwnd(11));
        assert_eq!(vout.owner_handle(), NULL_HANDLE);
        assert_eq!(vout.window_style(), WS_CLIPCHILDREN | WS_CLIPSIBLINGS);

        let err = Os2Window::new(Os2WindowInit {
            h_inst: HModule(1),
            h_parent_window: NULL_HANDLE,
            factory_owner_window: Hwnd(99),
            drag_drop: false,
            play_on_drop: false,
            parent_window: None,
            vout_main_window: None,
            window_type: WindowType::VoutWindow,
            frame_hwnd: Hwnd(30),
            client_hwnd: Hwnd(31),
        });
        assert!(matches!(err, Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn test_set_os_handle_configures_hwnd() {
        let win = make_top_window(100, 200);
        let mut vlc_wnd = VlcWindow::default();

        win.set_os_handle(&mut vlc_wnd);

        assert_eq!(vlc_wnd.window_type, VLC_WINDOW_TYPE_HWND);
        assert!(vlc_wnd.info.has_double_click);
        assert_eq!(vlc_wnd.handle.hwnd, Some(Hwnd(200)));
    }

    #[test]
    fn test_coordinate_inversion_move_resize_and_invalidate() {
        let mut child = make_top_window(50, 51);
        let new_parent = make_top_window(60, 61);

        child.set_parent_height(480);
        child.move_resize(10, 20, 100, 50);
        assert_eq!(child.os2_bottom_y(), 410);

        assert!(child.invalidate_rect(5, 10, 20, 15));
        assert_eq!(
            child.last_invalidated_rect(),
            Some(Rectl {
                x_left: 5,
                y_bottom: 25,
                x_right: 25,
                y_top: 40,
            })
        );

        child.reparent(&new_parent, 0, 0, 320, 240);
        assert_eq!(child.parent_handle(), Hwnd(61));
        assert_eq!(
            child.rect(),
            WindowRect {
                left: 0,
                top: 0,
                width: 320,
                height: 240,
            }
        );
    }

    #[test]
    fn test_visibility_zorder_and_opacity() {
        let top = make_top_window(10, 11);
        let vout = Os2Window::new(Os2WindowInit {
            h_inst: HModule(1),
            h_parent_window: NULL_HANDLE,
            factory_owner_window: Hwnd(99),
            drag_drop: false,
            play_on_drop: false,
            parent_window: Some(top.get_handle()),
            vout_main_window: None,
            window_type: WindowType::VoutWindow,
            frame_hwnd: Hwnd(20),
            client_hwnd: Hwnd(21),
        })
        .unwrap();

        vout.show();
        assert!(vout.is_visible());
        assert!(vout.is_activated());
        assert_eq!(vout.z_order(), ZOrder::Bottom);
        assert_eq!(vout.last_swp_flags(), SWP_SHOW | SWP_ACTIVATE);

        vout.raise();
        assert_eq!(vout.z_order(), ZOrder::Top);
        assert_eq!(vout.last_swp_flags(), SWP_ZORDER | SWP_SHOW);

        vout.hide();
        assert!(!vout.is_visible());
        assert!(!vout.is_activated());
        assert_eq!(vout.last_swp_flags(), SWP_HIDE);

        vout.toggle_on_top(true);
        assert_eq!(vout.z_order(), ZOrder::Top);
        assert_eq!(vout.last_swp_flags(), SWP_ZORDER);

        vout.set_opacity(128);
        assert!(!vout.is_layered());
        assert_eq!(vout.opacity(), u8::MAX);
    }
}
