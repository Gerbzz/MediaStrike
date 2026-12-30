//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/x11/x11_window.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/x11/x11_window.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with upstream VLC GPL-2.0-or-later /
//!   LGPL-2.1-or-later dual-licensing provenance).

use std::cell::RefCell;

use crate::prelude::*;

/// Native X11 drawable/window identifier (`Window` from `<X11/Xlib.h>`).
pub type X11WindowId = u64;

/// Sentinel X11 window identifier equivalent to X11 `None` (`0`).
pub const X11_WINDOW_NONE: X11WindowId = 0;

/// Default X11 root window identifier when no external root ID is supplied.
pub const X11_DEFAULT_ROOT_WINDOW: X11WindowId = 1;

/// XDND protocol version registered when drag-and-drop is enabled (`XdndAware`).
pub const X11_XDND_VERSION: u8 = 5;

/// Motif window manager decorations hint flag (`MWM_HINTS_DECORATIONS`).
pub const MWM_HINTS_DECORATIONS: u32 = 2;

/// Window role classification matching `GenericWindow::WindowType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    #[default]
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

impl WindowType {
    /// Returns the human-readable window title suffix used for X11 `WM_NAME`.
    pub const fn title_suffix(self) -> &'static str {
        match self {
            Self::TopWindow => "TopWindow",
            Self::VoutWindow => "VoutWindow",
            Self::FullscreenWindow => "Fullscreen",
            Self::FscWindow => "FscWindow",
        }
    }

    /// Formats the full X11 window title (`"VLC (<type>)"`).
    pub fn window_title(self) -> String {
        format!("VLC ({})", self.title_suffix())
    }
}

/// Video window backend handle kind matching `enum vlc_window_type` in `<vlc_window.h>`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    #[default]
    Dummy,
    Xid,
    Hwnd,
    NsObject,
    Wayland,
}

/// Capability flags matching `vlc_window_t::info`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowInfo {
    pub has_double_click: bool,
}

/// Native window handle union representation matching `vlc_window_t::handle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowHandle {
    pub xid: X11WindowId,
}

/// Native display handle representation matching `vlc_window_t::display`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowDisplay {
    pub x11: Option<usize>,
}

/// Pure-Rust representation of `vlc_window_t` fields configured by `X11Window::setOSHandle`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub info: VlcWindowInfo,
    pub handle: VlcWindowHandle,
    pub display: VlcWindowDisplay,
}

/// Lightweight X11 display context mirroring `X11Display &m_rDisplay`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11DisplayContext {
    pub root_window: X11WindowId,
    pub main_window: X11WindowId,
    pub pixel_size_bytes: u8,
    pub has_net_wm_state_fullscreen: bool,
    pub has_net_wm_window_opacity: bool,
    pub has_net_wm_stays_on_top: bool,
    pub has_net_wm_state_above: bool,
}

impl Default for X11DisplayContext {
    fn default() -> Self {
        Self {
            root_window: X11_DEFAULT_ROOT_WINDOW,
            main_window: 2,
            pixel_size_bytes: 4,
            has_net_wm_state_fullscreen: true,
            has_net_wm_window_opacity: true,
            has_net_wm_stays_on_top: false,
            has_net_wm_state_above: true,
        }
    }
}

/// Drag-and-drop target metadata mirroring `X11DragDrop *m_pDropTarget`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11DragDropTarget {
    pub window: X11WindowId,
    pub play_on_drop: bool,
    pub xdnd_version: u8,
}

/// Rectangle invalidated on an X11 window surface.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct InvalidatedRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Window stacking order command recorded on X11 state transitions.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StackingOrder {
    Normal,
    Raised,
    Lowered,
}

/// Observable X11 window state updated by `&self` (`const` in C++) methods.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11WindowState {
    pub mapped: bool,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub opacity: u8,
    pub net_wm_window_opacity: Option<u32>,
    pub on_top: bool,
    pub fullscreen: bool,
    pub override_redirect: bool,
    pub stacking: StackingOrder,
    pub invalidated_rects: Vec<InvalidatedRect>,
}

impl Default for X11WindowState {
    fn default() -> Self {
        Self {
            mapped: false,
            left: -10,
            top: 0,
            width: 10,
            height: 10,
            opacity: u8::MAX,
            net_wm_window_opacity: None,
            on_top: false,
            fullscreen: false,
            override_redirect: false,
            stacking: StackingOrder::Normal,
            invalidated_rects: Vec::new(),
        }
    }
}

/// Pure-Rust mirror of the `OSWindow` abstract delegate interface (`os_window.hpp`).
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

    /// Populate the VLC video output window handle.
    fn set_os_handle(&self, wnd: &mut VlcWindow);

    /// Reparent the window under `parent` (or the root window if `None`).
    fn reparent(&mut self, parent: Option<&Self>, x: i32, y: i32, w: i32, h: i32);

    /// Invalidate a rectangular region of the window surface.
    fn invalidate_rect(&self, x: i32, y: i32, w: i32, h: i32) -> bool;
}

/// X11 implementation of `OSWindow` (`class X11Window: public OSWindow`).
#[derive(Debug, Clone)]
pub struct X11Window {
    display: X11DisplayContext,
    wnd: X11WindowId,
    wnd_parent: X11WindowId,
    drag_drop: bool,
    drop_target: Option<X11DragDropTarget>,
    window_type: WindowType,
    transient_for: Option<X11WindowId>,
    title: String,
    motif_decorations: u32,
    state: RefCell<X11WindowState>,
}

impl X11Window {
    /// Constructs a new `X11Window`, validating parent and drawable invariants.
    ///
    /// Mirrors `X11Window::X11Window(intf_thread_t*, GenericWindow&, X11Display&,
    /// bool dragDrop, bool playOnDrop, X11Window *pParentWindow, WindowType_t)`.
    pub fn new(
        window_id: X11WindowId,
        display: X11DisplayContext,
        drag_drop: bool,
        play_on_drop: bool,
        parent_window: Option<&X11Window>,
        window_type: WindowType,
    ) -> VlcResult<Self> {
        if window_id == X11_WINDOW_NONE {
            return Err(VlcError::InvalidArg(
                "X11 window ID must be non-zero".to_string(),
            ));
        }

        let wnd_parent = match window_type {
            WindowType::VoutWindow => {
                let parent = parent_window.ok_or_else(|| {
                    VlcError::InvalidArg(
                        "VoutWindow requires a valid parent X11Window".to_string(),
                    )
                })?;
                parent.wnd
            }
            WindowType::FullscreenWindow | WindowType::FscWindow | WindowType::TopWindow => {
                display.root_window
            }
        };

        let override_redirect =
            window_type == WindowType::FullscreenWindow && !display.has_net_wm_state_fullscreen;

        let drop_target = if drag_drop {
            Some(X11DragDropTarget {
                window: window_id,
                play_on_drop,
                xdnd_version: X11_XDND_VERSION,
            })
        } else {
            None
        };

        let transient_for = match window_type {
            WindowType::FscWindow => parent_window.map(|p| p.wnd),
            _ => Some(display.main_window),
        };

        let state = X11WindowState {
            override_redirect,
            ..X11WindowState::default()
        };

        Ok(Self {
            display,
            wnd: window_id,
            wnd_parent,
            drag_drop,
            drop_target,
            window_type,
            transient_for,
            title: window_type.window_title(),
            motif_decorations: 0,
            state: RefCell::new(state),
        })
    }

    /// Show the window (`virtual void show() const`).
    pub fn show(&self) {
        let mut state = self.state.borrow_mut();
        match self.window_type {
            WindowType::VoutWindow => {
                state.stacking = StackingOrder::Lowered;
                state.mapped = true;
            }
            WindowType::FullscreenWindow => {
                state.stacking = StackingOrder::Raised;
                state.mapped = true;
                drop(state);
                self.set_fullscreen();
                self.toggle_on_top(true);
            }
            WindowType::FscWindow => {
                state.stacking = StackingOrder::Raised;
                state.mapped = true;
                drop(state);
                self.toggle_on_top(true);
            }
            WindowType::TopWindow => {
                state.stacking = StackingOrder::Raised;
                state.mapped = true;
            }
        }
    }

    /// Hide the window (`virtual void hide() const`).
    pub fn hide(&self) {
        self.state.borrow_mut().mapped = false;
    }

    /// Move and optionally resize the window (`virtual void moveResize(int, int, int, int) const`).
    pub fn move_resize(&self, left: i32, top: i32, width: i32, height: i32) {
        let mut state = self.state.borrow_mut();
        state.left = left;
        state.top = top;
        if width != 0 && height != 0 {
            state.width = width;
            state.height = height;
        }
    }

    /// Bring the window on top (`virtual void raise() const`).
    pub fn raise(&self) {
        self.state.borrow_mut().stacking = StackingOrder::Raised;
    }

    /// Set the opacity of the window (`0` = transparent, `255` = opaque).
    pub fn set_opacity(&self, value: u8) {
        if !self.display.has_net_wm_window_opacity {
            return;
        }
        let mut state = self.state.borrow_mut();
        state.opacity = value;
        if value == u8::MAX {
            state.net_wm_window_opacity = None;
        } else {
            let scaled = u32::from(value) * (u32::MAX / u32::from(u8::MAX));
            state.net_wm_window_opacity = Some(scaled);
        }
    }

    /// Toggle the window on top (`virtual void toggleOnTop(bool onTop) const`).
    pub fn toggle_on_top(&self, on_top: bool) {
        if self.display.has_net_wm_stays_on_top || self.display.has_net_wm_state_above {
            self.state.borrow_mut().on_top = on_top;
        }
    }

    /// Get the X11 window ID (`Window getDrawable() const { return m_wnd; }`).
    pub const fn get_drawable(&self) -> X11WindowId {
        self.wnd
    }

    /// Set the VLC video window handler (`void setOSHandle(vlc_window_t *pWnd) const`).
    pub fn set_os_handle(&self, wnd: &mut VlcWindow) {
        wnd.window_type = VlcWindowType::Xid;
        wnd.info.has_double_click = true;
        wnd.handle.xid = self.wnd;
        wnd.display.x11 = None;
    }

    /// Reparent the window (`void reparent(OSWindow *parent, int x, int y, int w, int h)`).
    pub fn reparent(&mut self, parent: Option<&X11Window>, x: i32, y: i32, w: i32, h: i32) {
        let new_parent = parent.map_or(self.display.root_window, |p| p.wnd);
        self.wnd_parent = new_parent;
        let mut state = self.state.borrow_mut();
        state.left = x;
        state.top = y;
        if w != 0 && h != 0 {
            state.width = w;
            state.height = h;
        }
    }

    /// Invalidate a window surface rectangle (`bool invalidateRect(int x, int y, int w, int h) const`).
    pub fn invalidate_rect(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        self.state.borrow_mut().invalidated_rects.push(InvalidatedRect {
            x,
            y,
            width: w,
            height: h,
        });
        true
    }

    /// Request EWMH fullscreen state (`void setFullscreen() const`).
    pub fn set_fullscreen(&self) {
        if self.display.has_net_wm_state_fullscreen {
            self.state.borrow_mut().fullscreen = true;
        }
    }

    /// Returns the current parent X11 window ID (`m_wnd_parent`).
    pub const fn parent_drawable(&self) -> X11WindowId {
        self.wnd_parent
    }

    /// Returns whether drag-and-drop handling is enabled (`m_dragDrop`).
    pub const fn drag_drop_enabled(&self) -> bool {
        self.drag_drop
    }

    /// Returns the configured drop target (`m_pDropTarget`), if drag-and-drop is enabled.
    pub const fn drop_target(&self) -> Option<&X11DragDropTarget> {
        self.drop_target.as_ref()
    }

    /// Returns the window role classification (`m_type`).
    pub const fn window_type(&self) -> WindowType {
        self.window_type
    }

    /// Returns the display context (`m_rDisplay`).
    pub const fn display(&self) -> &X11DisplayContext {
        &self.display
    }

    /// Returns the `WM_TRANSIENT_FOR` target window ID.
    pub const fn transient_for(&self) -> Option<X11WindowId> {
        self.transient_for
    }

    /// Returns the formatted X11 window title (`WM_NAME`).
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns the Motif decorations hint value (`0` for borderless skins2 windows).
    pub const fn motif_decorations(&self) -> u32 {
        self.motif_decorations
    }

    /// Returns a snapshot of the current modeled X11 window state.
    pub fn state(&self) -> X11WindowState {
        self.state.borrow().clone()
    }
}

impl OsWindow for X11Window {
    fn show(&self) {
        X11Window::show(self);
    }

    fn hide(&self) {
        X11Window::hide(self);
    }

    fn move_resize(&self, left: i32, top: i32, width: i32, height: i32) {
        X11Window::move_resize(self, left, top, width, height);
    }

    fn raise(&self) {
        X11Window::raise(self);
    }

    fn set_opacity(&self, value: u8) {
        X11Window::set_opacity(self, value);
    }

    fn toggle_on_top(&self, on_top: bool) {
        X11Window::toggle_on_top(self, on_top);
    }

    fn set_os_handle(&self, wnd: &mut VlcWindow) {
        X11Window::set_os_handle(self, wnd);
    }

    fn reparent(&mut self, parent: Option<&Self>, x: i32, y: i32, w: i32, h: i32) {
        X11Window::reparent(self, parent, x, y, w, h);
    }

    fn invalidate_rect(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        X11Window::invalidate_rect(self, x, y, w, h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_validates_id_and_vout_parent() {
        let display = X11DisplayContext::default();

        let err_id = X11Window::new(
            X11_WINDOW_NONE,
            display.clone(),
            false,
            false,
            None,
            WindowType::TopWindow,
        );
        assert!(matches!(err_id, Err(VlcError::InvalidArg(_))));

        let err_vout = X11Window::new(
            100,
            display.clone(),
            false,
            false,
            None,
            WindowType::VoutWindow,
        );
        assert!(matches!(err_vout, Err(VlcError::InvalidArg(_))));

        let top = X11Window::new(101, display.clone(), true, true, None, WindowType::TopWindow)
            .expect("top window should construct");
        assert_eq!(top.get_drawable(), 101);
        assert_eq!(top.parent_drawable(), display.root_window);
        assert_eq!(top.title(), "VLC (TopWindow)");
        assert!(top.drag_drop_enabled());
        assert_eq!(
            top.drop_target(),
            Some(&X11DragDropTarget {
                window: 101,
                play_on_drop: true,
                xdnd_version: X11_XDND_VERSION,
            })
        );

        let vout = X11Window::new(
            102,
            display,
            false,
            false,
            Some(&top),
            WindowType::VoutWindow,
        )
        .expect("vout window with parent should construct");
        assert_eq!(vout.parent_drawable(), 101);
        assert_eq!(vout.title(), "VLC (VoutWindow)");
    }

    #[test]
    fn set_os_handle_configures_xid_and_double_click() {
        let display = X11DisplayContext::default();
        let win = X11Window::new(42, display, false, false, None, WindowType::TopWindow)
            .expect("window should construct");

        let mut vlc_wnd = VlcWindow {
            display: VlcWindowDisplay { x11: Some(0xDEAD) },
            ..VlcWindow::default()
        };
        win.set_os_handle(&mut vlc_wnd);

        assert_eq!(vlc_wnd.window_type, VlcWindowType::Xid);
        assert!(vlc_wnd.info.has_double_click);
        assert_eq!(vlc_wnd.handle.xid, 42);
        assert_eq!(vlc_wnd.display.x11, None);
    }

    #[test]
    fn show_hide_move_resize_and_reparent_transitions() {
        let display = X11DisplayContext::default();
        let parent = X11Window::new(10, display.clone(), false, false, None, WindowType::TopWindow)
            .expect("parent window");
        let mut child = X11Window::new(
            20,
            display.clone(),
            false,
            false,
            None,
            WindowType::FullscreenWindow,
        )
        .expect("fullscreen window");

        child.show();
        let s = child.state();
        assert!(s.mapped);
        assert!(s.fullscreen);
        assert!(s.on_top);
        assert_eq!(s.stacking, StackingOrder::Raised);

        child.move_resize(100, 200, 800, 600);
        child.move_resize(150, 250, 0, 0);
        let s = child.state();
        assert_eq!((s.left, s.top, s.width, s.height), (150, 250, 800, 600));

        child.reparent(Some(&parent), 5, 10, 320, 240);
        assert_eq!(child.parent_drawable(), 10);
        let s = child.state();
        assert_eq!((s.left, s.top, s.width, s.height), (5, 10, 320, 240));

        child.reparent(None, 0, 0, 0, 0);
        assert_eq!(child.parent_drawable(), display.root_window);
        assert!(child.invalidate_rect(1, 2, 30, 40));
        assert_eq!(
            child.state().invalidated_rects,
            vec![InvalidatedRect {
                x: 1,
                y: 2,
                width: 30,
                height: 40,
            }]
        );

        child.hide();
        assert!(!child.state().mapped);
    }

    #[test]
    fn opacity_scaling_and_opaque_property_removal() {
        let display = X11DisplayContext::default();
        let win = X11Window::new(77, display, false, false, None, WindowType::TopWindow)
            .expect("window");

        win.set_opacity(128);
        let s = win.state();
        assert_eq!(s.opacity, 128);
        assert_eq!(s.net_wm_window_opacity, Some(128 * (u32::MAX / 255)));

        win.set_opacity(255);
        let s = win.state();
        assert_eq!(s.opacity, 255);
        assert_eq!(s.net_wm_window_opacity, None);
    }
}
