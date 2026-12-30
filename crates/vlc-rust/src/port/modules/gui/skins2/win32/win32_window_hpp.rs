//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/win32/win32_window.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/win32/win32_window.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (with `vlc_window.h` definitions under LGPL-2.1-or-later)
//!
//! Defines [`Win32Window`], the Win32 implementation of [`OsWindow`] (`OSWindow`),
//! along with the self-contained window handle, window type, and `vlc_window_t`
//! binding contracts declared in `win32_window.hpp`.

use std::cell::Cell;

use crate::prelude::*;

/// Opaque Win32 window handle (`HWND`), represented safely without raw pointers.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Hwnd(pub usize);

impl Hwnd {
    /// Null window handle sentinel.
    pub const NULL: Self = Self(0);

    /// Returns `true` if this handle is non-null.
    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }
}

/// Opaque Win32 module instance handle (`HINSTANCE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Hinstance(pub usize);

impl Hinstance {
    /// Null instance handle sentinel.
    pub const NULL: Self = Self(0);
}

/// Opaque OLE drag-and-drop target identifier (`LPDROPTARGET`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DropTargetHandle(pub usize);

/// Skin window classification mirroring `GenericWindow::WindowType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    #[default]
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

/// Window stacking order / z-order state for Win32 windows.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Win32ZOrder {
    #[default]
    Normal,
    Top,
    Bottom,
    TopMost,
    NoTopMost,
}

/// Rectangle in window client coordinates (`RECT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowRect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl WindowRect {
    /// Creates a normalized window rectangle.
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    /// Right coordinate (`x + w`) as computed in `Win32Window::invalidateRect`.
    pub const fn right(self) -> i32 {
        self.left.saturating_add(self.width)
    }

    /// Bottom coordinate (`y + h`) as computed in `Win32Window::invalidateRect`.
    pub const fn bottom(self) -> i32 {
        self.top.saturating_add(self.height)
    }
}

/// Window handle type (`enum vlc_window_type` from `vlc_window.h`).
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

/// Window capability flags (`vlc_window_t::info`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcWindowInfo {
    pub has_double_click: bool,
}

/// Window native handle slot (`vlc_window_t::handle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowHandle {
    #[default]
    None,
    Hwnd(Hwnd),
    Xid(u32),
}

/// Minimal pure-Rust projection of `vlc_window_t` used by `Win32Window::setOSHandle`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindow {
    pub kind: VlcWindowType,
    pub info: VlcWindowInfo,
    pub handle: VlcWindowHandle,
}

impl VlcWindow {
    /// Creates a new uninitialized `VlcWindow` descriptor.
    pub const fn new() -> Self {
        Self {
            kind: VlcWindowType::Dummy,
            info: VlcWindowInfo {
                has_double_click: false,
            },
            handle: VlcWindowHandle::None,
        }
    }
}

/// OS-specific window delegate interface mirroring `OSWindow` (`os_window.hpp`).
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

    /// Toggle the window always-on-top state.
    fn toggle_on_top(&self, on_top: bool);

    /// Populate a `vlc_window_t` with this OS window handle and capabilities.
    fn set_os_handle(&self, wnd: &mut VlcWindow);

    /// Reparent the window under `parent` and update its geometry.
    fn reparent(&mut self, parent: &dyn OsWindow, x: i32, y: i32, w: i32, h: i32)
        -> VlcResult<()>;

    /// Invalidate a rectangular region of the window surface.
    fn invalidate_rect(&self, x: i32, y: i32, w: i32, h: i32) -> bool;

    /// Returns the underlying OS window handle when available.
    fn os_handle(&self) -> Hwnd;
}

/// Win32 implementation of [`OsWindow`] (`class Win32Window : public OSWindow`).
#[derive(Debug)]
pub struct Win32Window {
    /// Window handle (`m_hWnd`).
    hwnd: Hwnd,
    /// Window parent's handle (`m_hWnd_parent`).
    hwnd_parent: Hwnd,
    /// Owning Win32 instance handle (`hInst`).
    instance: Hinstance,
    /// Indicates whether the window handles drag&drop events (`m_dragDrop`).
    drag_drop: bool,
    /// Drop target handle (`m_pDropTarget`).
    drop_target: Option<DropTargetHandle>,
    /// Indicates whether the window is layered (`mutable bool m_isLayered`).
    is_layered: Cell<bool>,
    /// Skin window type (`m_type`).
    window_type: WindowType,
    /// Current visibility state.
    visible: Cell<bool>,
    /// Current bounding geometry in parent/screen coordinates.
    bounds: Cell<WindowRect>,
    /// Current window opacity (`0..=255`, default `255` opaque).
    opacity: Cell<u8>,
    /// Whether always-on-top (`HWND_TOPMOST`) is active.
    on_top: Cell<bool>,
    /// Most recent z-order placement applied to the window.
    z_order: Cell<Win32ZOrder>,
    /// Most recent invalidated region (if any).
    last_invalidated: Cell<Option<WindowRect>>,
    /// Number of raise/foreground requests recorded.
    raise_count: Cell<u32>,
}

impl Win32Window {
    /// Constructs a [`Win32Window`] mirroring the C++ constructor parameters:
    /// `(pIntf, rWindow, hInst, hParentWindow, dragDrop, pParentWindow, type)`.
    ///
    /// Note: The `GenericWindow` and `intf_thread_t` bindings are represented
    /// via explicit `hwnd` / `parent_window` handles so this type remains pure
    /// and self-contained.
    pub fn new(
        hwnd: Hwnd,
        instance: Hinstance,
        parent_window_handle: Hwnd,
        drag_drop: bool,
        parent_window: Option<&Win32Window>,
        window_type: WindowType,
    ) -> VlcResult<Self> {
        if !hwnd.is_valid() {
            return Err(VlcError::InvalidArg(
                "Win32Window requires a non-null HWND".to_owned(),
            ));
        }

        let resolved_parent = match window_type {
            WindowType::VoutWindow | WindowType::FscWindow => parent_window
                .map(Win32Window::get_handle)
                .filter(|h| h.is_valid())
                .unwrap_or(parent_window_handle),
            WindowType::TopWindow => parent_window
                .map(Win32Window::get_handle)
                .filter(|h| h.is_valid())
                .unwrap_or(parent_window_handle),
            WindowType::FullscreenWindow => Hwnd::NULL,
        };

        let drop_target = if drag_drop {
            Some(DropTargetHandle(hwnd.0))
        } else {
            None
        };

        Ok(Self {
            hwnd,
            hwnd_parent: resolved_parent,
            instance,
            drag_drop,
            drop_target,
            is_layered: Cell::new(false),
            window_type,
            visible: Cell::new(false),
            bounds: Cell::new(WindowRect::default()),
            opacity: Cell::new(u8::MAX),
            on_top: Cell::new(false),
            z_order: Cell::new(Win32ZOrder::Normal),
            last_invalidated: Cell::new(None),
            raise_count: Cell::new(0),
        })
    }

    /// Show the window (`Win32Window::show`).
    pub fn show(&self) {
        match self.window_type {
            WindowType::VoutWindow => self.z_order.set(Win32ZOrder::Bottom),
            WindowType::FullscreenWindow => {
                self.on_top.set(true);
                self.z_order.set(Win32ZOrder::TopMost);
            }
            WindowType::TopWindow | WindowType::FscWindow => {}
        }
        self.visible.set(true);
    }

    /// Hide the window (`Win32Window::hide`).
    pub fn hide(&self) {
        self.visible.set(false);
    }

    /// Move and resize the window (`Win32Window::moveResize`).
    pub fn move_resize(&self, left: i32, top: i32, width: i32, height: i32) {
        self.bounds.set(WindowRect::new(left, top, width, height));
    }

    /// Bring the window on top (`Win32Window::raise`).
    pub fn raise(&self) {
        self.z_order.set(Win32ZOrder::Top);
        self.raise_count.set(self.raise_count.get().saturating_add(1));
    }

    /// Set the opacity of the window (`0` = transparent, `255` = opaque) (`Win32Window::setOpacity`).
    pub fn set_opacity(&self, value: u8) {
        if !self.is_layered.get() {
            self.is_layered.set(true);
        }
        self.opacity.set(value);
    }

    /// Toggle the window on top (`Win32Window::toggleOnTop`).
    pub fn toggle_on_top(&self, on_top: bool) {
        self.on_top.set(on_top);
        self.z_order.set(if on_top {
            Win32ZOrder::TopMost
        } else {
            Win32ZOrder::NoTopMost
        });
    }

    /// Set the window handler (`Win32Window::setOSHandle`).
    pub fn set_os_handle(&self, wnd: &mut VlcWindow) {
        wnd.kind = VlcWindowType::Hwnd;
        wnd.info.has_double_click = true;
        wnd.handle = VlcWindowHandle::Hwnd(self.hwnd);
    }

    /// Getter for the window handle (`Win32Window::getHandle`).
    pub const fn get_handle(&self) -> Hwnd {
        self.hwnd
    }

    /// Reparent the window (`Win32Window::reparent`).
    pub fn reparent(
        &mut self,
        parent: &dyn OsWindow,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> VlcResult<()> {
        let parent_hwnd = parent.os_handle();
        if !parent_hwnd.is_valid() {
            return Err(VlcError::InvalidArg(
                "Win32Window::reparent requires a valid parent HWND".to_owned(),
            ));
        }
        self.hwnd_parent = parent_hwnd;
        self.bounds.set(WindowRect::new(x, y, w, h));
        Ok(())
    }

    /// Invalidate a window surface rectangle (`Win32Window::invalidateRect`).
    pub fn invalidate_rect(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        if !self.hwnd.is_valid() {
            return false;
        }
        self.last_invalidated.set(Some(WindowRect::new(x, y, w, h)));
        true
    }

    /// Returns the parent window handle (`m_hWnd_parent`).
    pub const fn parent_handle(&self) -> Hwnd {
        self.hwnd_parent
    }

    /// Returns the module instance handle.
    pub const fn instance(&self) -> Hinstance {
        self.instance
    }

    /// Returns whether drag & drop is enabled (`m_dragDrop`).
    pub const fn drag_drop(&self) -> bool {
        self.drag_drop
    }

    /// Returns the drop target handle (`m_pDropTarget`) when drag & drop is enabled.
    pub const fn drop_target(&self) -> Option<DropTargetHandle> {
        self.drop_target
    }

    /// Returns whether the window has been marked layered (`m_isLayered`).
    pub fn is_layered(&self) -> bool {
        self.is_layered.get()
    }

    /// Returns the skin window type (`m_type`).
    pub const fn window_type(&self) -> WindowType {
        self.window_type
    }

    /// Returns `true` if the window is currently shown.
    pub fn is_visible(&self) -> bool {
        self.visible.get()
    }

    /// Returns the current bounds rectangle.
    pub fn bounds(&self) -> WindowRect {
        self.bounds.get()
    }

    /// Returns the current opacity (`0..=255`).
    pub fn opacity(&self) -> u8 {
        self.opacity.get()
    }

    /// Returns `true` if always-on-top is enabled.
    pub fn is_on_top(&self) -> bool {
        self.on_top.get()
    }

    /// Returns the most recently applied z-order.
    pub fn z_order(&self) -> Win32ZOrder {
        self.z_order.get()
    }

    /// Returns the last invalidated surface rectangle, if any.
    pub fn last_invalidated_rect(&self) -> Option<WindowRect> {
        self.last_invalidated.get()
    }

    /// Returns the number of `raise` calls observed.
    pub fn raise_count(&self) -> u32 {
        self.raise_count.get()
    }
}

impl OsWindow for Win32Window {
    fn show(&self) {
        Win32Window::show(self);
    }

    fn hide(&self) {
        Win32Window::hide(self);
    }

    fn move_resize(&self, left: i32, top: i32, width: i32, height: i32) {
        Win32Window::move_resize(self, left, top, width, height);
    }

    fn raise(&self) {
        Win32Window::raise(self);
    }

    fn set_opacity(&self, value: u8) {
        Win32Window::set_opacity(self, value);
    }

    fn toggle_on_top(&self, on_top: bool) {
        Win32Window::toggle_on_top(self, on_top);
    }

    fn set_os_handle(&self, wnd: &mut VlcWindow) {
        Win32Window::set_os_handle(self, wnd);
    }

    fn reparent(
        &mut self,
        parent: &dyn OsWindow,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> VlcResult<()> {
        Win32Window::reparent(self, parent, x, y, w, h)
    }

    fn invalidate_rect(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        Win32Window::invalidate_rect(self, x, y, w, h)
    }

    fn os_handle(&self) -> Hwnd {
        self.get_handle()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn construct_and_set_os_handle_matches_vlc_window_contract() {
        let win = Win32Window::new(
            Hwnd(0x1234_ABCD),
            Hinstance(0x0040_0000),
            Hwnd(0x9999),
            true,
            None,
            WindowType::TopWindow,
        )
        .expect("valid HWND should succeed");

        assert_eq!(win.get_handle(), Hwnd(0x1234_ABCD));
        assert_eq!(win.parent_handle(), Hwnd(0x9999));
        assert!(win.drag_drop());
        assert_eq!(win.drop_target(), Some(DropTargetHandle(0x1234_ABCD)));
        assert!(!win.is_layered());

        let mut vlc_wnd = VlcWindow::new();
        win.set_os_handle(&mut vlc_wnd);
        assert_eq!(vlc_wnd.kind, VlcWindowType::Hwnd);
        assert!(vlc_wnd.info.has_double_click);
        assert_eq!(vlc_wnd.handle, VlcWindowHandle::Hwnd(Hwnd(0x1234_ABCD)));
    }

    #[test]
    fn null_hwnd_is_rejected_and_fullscreen_clears_parent() {
        let err = Win32Window::new(
            Hwnd::NULL,
            Hinstance::NULL,
            Hwnd(1),
            false,
            None,
            WindowType::TopWindow,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let parent = Win32Window::new(
            Hwnd(10),
            Hinstance(1),
            Hwnd::NULL,
            false,
            None,
            WindowType::TopWindow,
        )
        .unwrap();
        let fs = Win32Window::new(
            Hwnd(20),
            Hinstance(1),
            Hwnd(10),
            false,
            Some(&parent),
            WindowType::FullscreenWindow,
        )
        .unwrap();
        assert_eq!(fs.parent_handle(), Hwnd::NULL);
        fs.show();
        assert!(fs.is_visible());
        assert_eq!(fs.z_order(), Win32ZOrder::TopMost);
    }

    #[test]
    fn opacity_layering_visibility_and_zorder_transitions() {
        let win = Win32Window::new(
            Hwnd(42),
            Hinstance(1),
            Hwnd::NULL,
            false,
            None,
            WindowType::VoutWindow,
        )
        .unwrap();

        assert!(!win.is_layered());
        assert_eq!(win.opacity(), 255);
        win.set_opacity(128);
        assert!(win.is_layered());
        assert_eq!(win.opacity(), 128);

        win.show();
        assert!(win.is_visible());
        assert_eq!(win.z_order(), Win32ZOrder::Bottom);
        win.hide();
        assert!(!win.is_visible());

        win.toggle_on_top(true);
        assert!(win.is_on_top());
        assert_eq!(win.z_order(), Win32ZOrder::TopMost);
        win.toggle_on_top(false);
        assert!(!win.is_on_top());
        assert_eq!(win.z_order(), Win32ZOrder::NoTopMost);

        win.raise();
        assert_eq!(win.z_order(), Win32ZOrder::Top);
        assert_eq!(win.raise_count(), 1);
    }

    #[test]
    fn reparent_move_resize_and_invalidate_rect() {
        let parent_a = Win32Window::new(
            Hwnd(100),
            Hinstance(1),
            Hwnd::NULL,
            false,
            None,
            WindowType::TopWindow,
        )
        .unwrap();
        let parent_b = Win32Window::new(
            Hwnd(200),
            Hinstance(1),
            Hwnd::NULL,
            false,
            None,
            WindowType::TopWindow,
        )
        .unwrap();
        let mut child = Win32Window::new(
            Hwnd(101),
            Hinstance(1),
            Hwnd::NULL,
            false,
            Some(&parent_a),
            WindowType::VoutWindow,
        )
        .unwrap();

        assert_eq!(child.parent_handle(), Hwnd(100));
        child.move_resize(10, 20, 640, 480);
        assert_eq!(child.bounds(), WindowRect::new(10, 20, 640, 480));

        child.reparent(&parent_b, 0, 0, 1280, 720).unwrap();
        assert_eq!(child.parent_handle(), Hwnd(200));
        assert_eq!(child.bounds(), WindowRect::new(0, 0, 1280, 720));

        assert!(child.invalidate_rect(5, 10, 50, 60));
        let inv = child.last_invalidated_rect().unwrap();
        assert_eq!(inv.right(), 55);
        assert_eq!(inv.bottom(), 70);
    }
}
