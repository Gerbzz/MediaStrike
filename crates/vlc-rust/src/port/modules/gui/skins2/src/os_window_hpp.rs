//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/os_window.hpp`.
//!
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//!
//! Upstream license: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).
//!
//! Defines the `OsWindow` delegate trait (corresponding to `OSWindow : public SkinObject`)
//! used by `GenericWindow` in VLC's `skins2` interface, together with self-contained
//! window geometry, handle-binding, and state-tracking primitives.

use std::sync::Mutex;

use crate::prelude::*;

/// Fully transparent window opacity (`0` in `OSWindow::setOpacity`).
pub const OPACITY_TRANSPARENT: u8 = 0;

/// Fully opaque window opacity (`255` in `OSWindow::setOpacity`).
pub const OPACITY_OPAQUE: u8 = 255;

/// Base object for `skins2` components holding the owning interface identifier
/// (mirrors `SkinObject` / `intf_thread_t *m_pIntf` from `skin_common.hpp`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SkinObject {
    intf_id: u64,
}

impl SkinObject {
    /// Creates a new `SkinObject` bound to an interface instance identifier.
    pub const fn new(intf_id: u64) -> Self {
        Self { intf_id }
    }

    /// Returns the owning interface identifier (`SkinObject::getIntf()`).
    pub const fn intf_id(&self) -> u64 {
        self.intf_id
    }
}

/// Platform handle classification for a bound `vlc_window`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VlcWindowType {
    #[default]
    Unknown,
    Hwnd,
    Xid,
    WaylandSurface,
    NsObject,
    NativeHandle,
}

/// Safe pure-Rust representation of `struct vlc_window` handle attachment state
/// passed to `OSWindow::setOSHandle(struct vlc_window *pWnd)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcWindowHandle {
    pub window_id: u64,
    pub os_handle: Option<u64>,
    pub kind: VlcWindowType,
}

impl VlcWindowHandle {
    /// Creates an unbound `VlcWindowHandle` for the given logical window ID.
    pub const fn new(window_id: u64) -> Self {
        Self {
            window_id,
            os_handle: None,
            kind: VlcWindowType::Unknown,
        }
    }

    /// Attaches a non-zero OS-native handle to this `vlc_window` descriptor.
    pub fn attach_os_handle(&mut self, handle: u64, kind: VlcWindowType) -> VlcResult<()> {
        if handle == 0 {
            return Err(VlcError::InvalidArg(
                "OS window handle must be non-zero".to_string(),
            ));
        }
        self.os_handle = Some(handle);
        self.kind = kind;
        Ok(())
    }

    /// Returns the attached OS-native handle, if any.
    pub const fn os_handle(&self) -> Option<u64> {
        self.os_handle
    }
}

/// Rectangular window bounds `(left, top, width, height)` in screen or parent coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct WindowRect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl WindowRect {
    /// Constructs a validated `WindowRect`, rejecting negative dimensions.
    pub fn new(left: i32, top: i32, width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "window dimensions must be non-negative (got {width}x{height})"
            )));
        }
        Ok(Self {
            left,
            top,
            width,
            height,
        })
    }

    /// Constructs a `WindowRect` clamping negative dimensions to zero.
    pub const fn clamped(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width: if width < 0 { 0 } else { width },
            height: if height < 0 { 0 } else { height },
        }
    }

    /// Returns `true` if the rectangle has zero or negative area.
    pub const fn is_empty(&self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Returns `true` if `(x, y)` lies inside `[left, left + width) x [top, top + height)`.
    pub const fn contains_point(&self, x: i32, y: i32) -> bool {
        if self.is_empty() {
            return false;
        }
        let right = self.left.saturating_add(self.width);
        let bottom = self.top.saturating_add(self.height);
        x >= self.left && x < right && y >= self.top && y < bottom
    }

    /// Returns `true` if this rectangle overlaps `other`.
    pub const fn intersects(&self, other: &Self) -> bool {
        if self.is_empty() || other.is_empty() {
            return false;
        }
        let a_right = self.left.saturating_add(self.width);
        let a_bottom = self.top.saturating_add(self.height);
        let b_right = other.left.saturating_add(other.width);
        let b_bottom = other.top.saturating_add(other.height);
        self.left < b_right && a_right > other.left && self.top < b_bottom && a_bottom > other.top
    }
}

/// OS-specific delegate trait for `GenericWindow` (mirrors C++ `OSWindow`).
pub trait OsWindow {
    /// Returns the base `SkinObject` associated with this OS window.
    fn skin_object(&self) -> &SkinObject;

    /// Returns a unique identifier for this OS window instance (used for reparenting).
    fn window_id(&self) -> u64;

    /// Show the window (`OSWindow::show`).
    fn show(&self);

    /// Hide the window (`OSWindow::hide`).
    fn hide(&self);

    /// Move and resize the window (`OSWindow::moveResize`).
    fn move_resize(&self, left: i32, top: i32, width: i32, height: i32);

    /// Bring the window on top (`OSWindow::raise`).
    fn raise(&self);

    /// Set the opacity of the window (`0` = transparent, `255` = opaque) (`OSWindow::setOpacity`).
    fn set_opacity(&self, value: u8);

    /// Toggle the window always-on-top state (`OSWindow::toggleOnTop`).
    fn toggle_on_top(&self, on_top: bool);

    /// Populate the OS handle on a `vlc_window` descriptor (`OSWindow::setOSHandle`).
    fn set_os_handle(&self, wnd: &mut VlcWindowHandle);

    /// Reparent the window under `window` (or detach if `None`) at `(x, y, w, h)`
    /// (`OSWindow::reparent`).
    fn reparent(&mut self, window: Option<&dyn OsWindow>, x: i32, y: i32, w: i32, h: i32);

    /// Tell the OS that the given rectangle needs repainting (`OSWindow::invalidateRect`).
    /// Returns `true` when the region was accepted for invalidation.
    fn invalidate_rect(&self, x: i32, y: i32, w: i32, h: i32) -> bool;
}

/// Immutable snapshot of an `OsWindowState` instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsWindowSnapshot {
    pub window_id: u64,
    pub intf_id: u64,
    pub os_handle: u64,
    pub handle_kind: VlcWindowType,
    pub visible: bool,
    pub rect: WindowRect,
    pub opacity: u8,
    pub on_top: bool,
    pub raise_seq: u64,
    pub parent_id: Option<u64>,
    pub dirty_count: usize,
}

#[derive(Debug)]
struct OsWindowInner {
    visible: bool,
    rect: WindowRect,
    opacity: u8,
    on_top: bool,
    raise_seq: u64,
    parent_id: Option<u64>,
    dirty_rects: Vec<WindowRect>,
}

/// Stateful pure-Rust implementation of the `OsWindow` delegate contract.
///
/// Tracks visibility, geometry, z-order raises, opacity, always-on-top state,
/// parent-child hierarchy, OS handle binding, and pending invalidation rects.
#[derive(Debug)]
pub struct OsWindowState {
    skin: SkinObject,
    id: u64,
    os_handle: u64,
    handle_kind: VlcWindowType,
    inner: Mutex<OsWindowInner>,
}

impl OsWindowState {
    /// Creates a new hidden, fully opaque `OsWindowState` with the given IDs and handle.
    pub fn new(
        intf_id: u64,
        window_id: u64,
        os_handle: u64,
        handle_kind: VlcWindowType,
    ) -> VlcResult<Self> {
        if os_handle == 0 {
            return Err(VlcError::InvalidArg(
                "os_handle must be non-zero".to_string(),
            ));
        }
        Ok(Self {
            skin: SkinObject::new(intf_id),
            id: window_id,
            os_handle,
            handle_kind,
            inner: Mutex::new(OsWindowInner {
                visible: false,
                rect: WindowRect::default(),
                opacity: OPACITY_OPAQUE,
                on_top: false,
                raise_seq: 0,
                parent_id: None,
                dirty_rects: Vec::new(),
            }),
        })
    }

    /// Returns a point-in-time snapshot of the window state.
    pub fn snapshot(&self) -> OsWindowSnapshot {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        OsWindowSnapshot {
            window_id: self.id,
            intf_id: self.skin.intf_id(),
            os_handle: self.os_handle,
            handle_kind: self.handle_kind,
            visible: guard.visible,
            rect: guard.rect,
            opacity: guard.opacity,
            on_top: guard.on_top,
            raise_seq: guard.raise_seq,
            parent_id: guard.parent_id,
            dirty_count: guard.dirty_rects.len(),
        }
    }

    /// Drains and returns all queued invalidation rectangles in submission order.
    pub fn take_dirty_rects(&self) -> Vec<WindowRect> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        std::mem::take(&mut guard.dirty_rects)
    }
}

impl OsWindow for OsWindowState {
    fn skin_object(&self) -> &SkinObject {
        &self.skin
    }

    fn window_id(&self) -> u64 {
        self.id
    }

    fn show(&self) {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.visible = true;
    }

    fn hide(&self) {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.visible = false;
    }

    fn move_resize(&self, left: i32, top: i32, width: i32, height: i32) {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.rect = WindowRect::clamped(left, top, width, height);
    }

    fn raise(&self) {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.raise_seq = guard.raise_seq.saturating_add(1);
    }

    fn set_opacity(&self, value: u8) {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.opacity = value;
    }

    fn toggle_on_top(&self, on_top: bool) {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.on_top = on_top;
    }

    fn set_os_handle(&self, wnd: &mut VlcWindowHandle) {
        let _ = wnd.attach_os_handle(self.os_handle, self.handle_kind);
    }

    fn reparent(&mut self, window: Option<&dyn OsWindow>, x: i32, y: i32, w: i32, h: i32) {
        let parent_id = window.map(OsWindow::window_id);
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.parent_id = parent_id;
        guard.rect = WindowRect::clamped(x, y, w, h);
    }

    fn invalidate_rect(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        if w <= 0 || h <= 0 {
            return false;
        }
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.dirty_rects.push(WindowRect {
            left: x,
            top: y,
            width: w,
            height: h,
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visibility_opacity_raise_and_on_top_transitions() {
        let win = OsWindowState::new(7, 100, 0xCAFE, VlcWindowType::Xid).unwrap();
        let initial = win.snapshot();
        assert!(!initial.visible);
        assert_eq!(initial.opacity, OPACITY_OPAQUE);
        assert!(!initial.on_top);
        assert_eq!(initial.raise_seq, 0);

        win.show();
        win.set_opacity(128);
        win.toggle_on_top(true);
        win.raise();
        win.raise();

        let shown = win.snapshot();
        assert!(shown.visible);
        assert_eq!(shown.opacity, 128);
        assert!(shown.on_top);
        assert_eq!(shown.raise_seq, 2);

        win.hide();
        win.set_opacity(OPACITY_TRANSPARENT);
        win.toggle_on_top(false);
        let hidden = win.snapshot();
        assert!(!hidden.visible);
        assert_eq!(hidden.opacity, 0);
        assert!(!hidden.on_top);
    }

    #[test]
    fn move_resize_and_reparent_update_hierarchy_and_bounds() {
        let parent = OsWindowState::new(1, 10, 0x1111, VlcWindowType::Hwnd).unwrap();
        let mut child = OsWindowState::new(1, 20, 0x2222, VlcWindowType::Hwnd).unwrap();

        child.move_resize(15, 25, -40, 300);
        assert_eq!(
            child.snapshot().rect,
            WindowRect {
                left: 15,
                top: 25,
                width: 0,
                height: 300,
            }
        );

        child.reparent(Some(&parent), 4, 8, 640, 480);
        let snap = child.snapshot();
        assert_eq!(snap.parent_id, Some(10));
        assert_eq!(
            snap.rect,
            WindowRect {
                left: 4,
                top: 8,
                width: 640,
                height: 480,
            }
        );

        child.reparent(None, 0, 0, 800, 600);
        let detached = child.snapshot();
        assert_eq!(detached.parent_id, None);
        assert_eq!(detached.rect.width, 800);
        assert_eq!(detached.rect.height, 600);
    }

    #[test]
    fn invalidate_rect_and_rect_geometry_helpers() {
        let win = OsWindowState::new(2, 30, 0x3333, VlcWindowType::WaylandSurface).unwrap();

        assert!(!win.invalidate_rect(0, 0, 0, 10));
        assert!(!win.invalidate_rect(0, 0, 10, -5));
        assert!(win.invalidate_rect(10, 20, 100, 50));
        assert!(win.invalidate_rect(50, 40, 80, 30));

        let dirty = win.take_dirty_rects();
        assert_eq!(dirty.len(), 2);
        assert!(dirty[0].intersects(&dirty[1]));
        assert!(dirty[0].contains_point(10, 20));
        assert!(!dirty[0].contains_point(110, 70));
        assert!(win.take_dirty_rects().is_empty());

        assert!(WindowRect::new(0, 0, -1, 10).is_err());
    }

    #[test]
    fn os_handle_binding_and_skin_object_metadata() {
        assert!(OsWindowState::new(1, 1, 0, VlcWindowType::NativeHandle).is_err());

        let win = OsWindowState::new(42, 99, 0xDEAD_BEEF, VlcWindowType::NsObject).unwrap();
        assert_eq!(win.skin_object().intf_id(), 42);
        assert_eq!(win.window_id(), 99);

        let mut handle = VlcWindowHandle::new(99);
        assert_eq!(handle.os_handle(), None);
        assert!(handle.attach_os_handle(0, VlcWindowType::NsObject).is_err());

        win.set_os_handle(&mut handle);
        assert_eq!(handle.os_handle(), Some(0xDEAD_BEEF));
        assert_eq!(handle.kind, VlcWindowType::NsObject);
    }
}
