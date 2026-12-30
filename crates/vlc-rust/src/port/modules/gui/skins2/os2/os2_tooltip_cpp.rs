//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/os2/os2_tooltip.cpp`
//! (and companion header `modules/gui/skins2/os2/os2_tooltip.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2003, 2013 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière, KO Myung-Hun
//! - Licensed under GPL-2.0-or-later / crate license LGPL-2.1-or-later.
//!
//! Implements the OS/2 Presentation Manager tooltip window (`OS2Tooltip`)
//! for VLC's `skins2` interface: creating a disabled `"SkinWindowClass"`
//! standard window titled `"tooltip"` with `FCF_SHELLPOSITION`, inverting
//! top-down skin coordinates to OS/2 bottom-up coordinates on `show`,
//! blitting the rendered tooltip `OSGraphics` presentation space via
//! `GpiBitBlt` (`ROP_SRCCOPY`, `BBO_IGNORE`), hiding via `WinShowWindow`,
//! and destroying the window on `Drop`.

use std::collections::HashMap;

use crate::prelude::{VlcError, VlcResult};

/// Null OS/2 handle (`NULLHANDLE`).
pub const NULL_HANDLE: usize = 0;

/// Desktop window handle (`HWND_DESKTOP`).
pub const HWND_DESKTOP: Os2Hwnd = 1;

/// Topmost Z-order pseudo-handle (`HWND_TOP`).
pub const HWND_TOP: Os2Hwnd = 3;

/// Frame creation flag: shell-determined initial position (`FCF_SHELLPOSITION`).
pub const FCF_SHELLPOSITION: u32 = 0x0000_0004;

/// Window style: disabled window (`WS_DISABLED`).
pub const WS_DISABLED: u32 = 0x0400_0000;

/// Query parent window selector (`QW_PARENT`).
pub const QW_PARENT: i32 = 5;

/// `WinSetWindowPos` flag: resize window (`SWP_SIZE`).
pub const SWP_SIZE: u32 = 0x0001;

/// `WinSetWindowPos` flag: move window (`SWP_MOVE`).
pub const SWP_MOVE: u32 = 0x0002;

/// `WinSetWindowPos` flag: change Z-order (`SWP_ZORDER`).
pub const SWP_ZORDER: u32 = 0x0004;

/// `WinSetWindowPos` flag: show window (`SWP_SHOW`).
pub const SWP_SHOW: u32 = 0x0008;

/// `GpiBitBlt` raster operation: direct source copy (`ROP_SRCCOPY`).
pub const ROP_SRCCOPY: u32 = 0x00CC;

/// `GpiBitBlt` compression option: ignore eliminated pixels (`BBO_IGNORE`).
pub const BBO_IGNORE: u32 = 0x0000;

/// Registered OS/2 skins2 window class name.
pub const SKIN_WINDOW_CLASS: &str = "SkinWindowClass";

/// Default tooltip window title.
pub const TOOLTIP_WINDOW_TITLE: &str = "tooltip";

/// OS/2 window handle (`HWND`).
pub type Os2Hwnd = usize;

/// OS/2 presentation space handle (`HPS`).
pub type Os2Hps = usize;

/// OS/2 module handle (`HMODULE`).
pub type Os2Hmodule = usize;

/// OS/2 inclusive-exclusive rectangle (`RECTL`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Os2Rectl {
    pub x_left: i32,
    pub y_bottom: i32,
    pub x_right: i32,
    pub y_top: i32,
}

/// OS/2 2D integer point (`POINTL`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Os2Pointl {
    pub x: i32,
    pub y: i32,
}

/// Pure-Rust representation of `OS2Graphics` needed by `OS2Tooltip::show`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Os2Graphics {
    ps: Os2Hps,
    width: i32,
    height: i32,
}

impl Os2Graphics {
    /// Creates a graphics surface backed by an OS/2 presentation space.
    pub const fn new(ps: Os2Hps, width: i32, height: i32) -> Self {
        Self { ps, width, height }
    }

    /// Returns the source presentation space handle (`OS2Graphics::getPS()`).
    pub const fn get_ps(&self) -> Os2Hps {
        self.ps
    }

    /// Returns the graphic width in pixels (`OSGraphics::getWidth()`).
    pub const fn get_width(&self) -> i32 {
        self.width
    }

    /// Returns the graphic height in pixels (`OSGraphics::getHeight()`).
    pub const fn get_height(&self) -> i32 {
        self.height
    }
}

/// Recorded `GpiBitBlt` transfer parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Os2BitBltCall {
    pub target_ps: Os2Hps,
    pub source_ps: Os2Hps,
    pub points: [Os2Pointl; 3],
    pub rop: u32,
    pub options: u32,
}

/// OS/2 Presentation Manager windowing operations used by `Os2Tooltip`.
pub trait Os2WindowSystem {
    /// Equivalent to `WinCreateStdWindow`. Returns `(frame_hwnd, client_hwnd)`.
    #[allow(clippy::too_many_arguments)]
    fn win_create_std_window(
        &mut self,
        parent: Os2Hwnd,
        style: u32,
        frame_flags: u32,
        client_class: &str,
        title: &str,
        client_style: u32,
        h_inst: Os2Hmodule,
        resource_id: u32,
    ) -> (Os2Hwnd, Os2Hwnd);

    /// Equivalent to `WinDestroyWindow`.
    fn win_destroy_window(&mut self, hwnd: Os2Hwnd) -> bool;

    /// Equivalent to `WinQueryWindow`.
    fn win_query_window(&self, hwnd: Os2Hwnd, cmd: i32) -> Os2Hwnd;

    /// Equivalent to `WinQueryWindowRect`.
    fn win_query_window_rect(&self, hwnd: Os2Hwnd) -> Os2Rectl;

    /// Equivalent to `WinSetWindowPos`.
    #[allow(clippy::too_many_arguments)]
    fn win_set_window_pos(
        &mut self,
        hwnd: Os2Hwnd,
        insert_behind: Os2Hwnd,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> bool;

    /// Equivalent to `WinGetPS`.
    fn win_get_ps(&mut self, hwnd: Os2Hwnd) -> Os2Hps;

    /// Equivalent to `WinReleasePS`.
    fn win_release_ps(&mut self, hps: Os2Hps) -> bool;

    /// Equivalent to `GpiBitBlt` for 3 coordinate points (`target_bl`, `target_tr`, `source_bl`).
    fn gpi_bit_blt(
        &mut self,
        target_ps: Os2Hps,
        source_ps: Os2Hps,
        points: &[Os2Pointl; 3],
        rop: u32,
        options: u32,
    ) -> bool;

    /// Equivalent to `WinShowWindow`.
    fn win_show_window(&mut self, hwnd: Os2Hwnd, show: bool) -> bool;
}

/// Snapshot of a window managed by [`VirtualOs2WindowSystem`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualWindow {
    pub hwnd: Os2Hwnd,
    pub parent: Os2Hwnd,
    pub client_hwnd: Os2Hwnd,
    pub style: u32,
    pub frame_flags: u32,
    pub class_name: String,
    pub title: String,
    pub h_inst: Os2Hmodule,
    pub rect: Os2Rectl,
    pub z_order: Os2Hwnd,
    pub last_swp_flags: u32,
    pub visible: bool,
}

/// Deterministic in-memory OS/2 PM window system model for pure-Rust execution and testing.
#[derive(Debug, Clone)]
pub struct VirtualOs2WindowSystem {
    next_hwnd: Os2Hwnd,
    next_ps: Os2Hps,
    windows: HashMap<Os2Hwnd, VirtualWindow>,
    active_ps: HashMap<Os2Hps, Os2Hwnd>,
    blits: Vec<Os2BitBltCall>,
    destroyed_windows: Vec<Os2Hwnd>,
    fail_create: bool,
}

impl Default for VirtualOs2WindowSystem {
    fn default() -> Self {
        Self::new(Os2Rectl {
            x_left: 0,
            y_bottom: 0,
            x_right: 1920,
            y_top: 1080,
        })
    }
}

impl VirtualOs2WindowSystem {
    /// Creates an in-memory OS/2 window system with the given `HWND_DESKTOP` bounds.
    pub fn new(desktop_rect: Os2Rectl) -> Self {
        let mut windows = HashMap::new();
        windows.insert(
            HWND_DESKTOP,
            VirtualWindow {
                hwnd: HWND_DESKTOP,
                parent: NULL_HANDLE,
                client_hwnd: NULL_HANDLE,
                style: 0,
                frame_flags: 0,
                class_name: "Desktop".to_owned(),
                title: String::new(),
                h_inst: 0,
                rect: desktop_rect,
                z_order: HWND_TOP,
                last_swp_flags: 0,
                visible: true,
            },
        );
        Self {
            next_hwnd: 100,
            next_ps: 1000,
            windows,
            active_ps: HashMap::new(),
            blits: Vec::new(),
            destroyed_windows: Vec::new(),
            fail_create: false,
        }
    }

    /// Configures whether `win_create_std_window` simulates a window creation failure.
    pub fn set_fail_create(&mut self, fail: bool) {
        self.fail_create = fail;
    }

    /// Returns the recorded state for `hwnd`, if still alive.
    pub fn window(&self, hwnd: Os2Hwnd) -> Option<&VirtualWindow> {
        self.windows.get(&hwnd)
    }

    /// Returns all recorded `GpiBitBlt` calls.
    pub fn blits(&self) -> &[Os2BitBltCall] {
        &self.blits
    }

    /// Returns all destroyed window handles in destruction order.
    pub fn destroyed_windows(&self) -> &[Os2Hwnd] {
        &self.destroyed_windows
    }

    /// Returns the number of currently unreleased presentation spaces.
    pub fn active_ps_count(&self) -> usize {
        self.active_ps.len()
    }
}

impl Os2WindowSystem for VirtualOs2WindowSystem {
    fn win_create_std_window(
        &mut self,
        parent: Os2Hwnd,
        style: u32,
        frame_flags: u32,
        client_class: &str,
        title: &str,
        _client_style: u32,
        h_inst: Os2Hmodule,
        _resource_id: u32,
    ) -> (Os2Hwnd, Os2Hwnd) {
        if self.fail_create {
            return (NULL_HANDLE, NULL_HANDLE);
        }

        let frame_hwnd = self.next_hwnd;
        let client_hwnd = self.next_hwnd + 1;
        self.next_hwnd += 2;

        self.windows.insert(
            frame_hwnd,
            VirtualWindow {
                hwnd: frame_hwnd,
                parent,
                client_hwnd,
                style,
                frame_flags,
                class_name: client_class.to_owned(),
                title: title.to_owned(),
                h_inst,
                rect: Os2Rectl::default(),
                z_order: HWND_TOP,
                last_swp_flags: 0,
                visible: false,
            },
        );
        (frame_hwnd, client_hwnd)
    }

    fn win_destroy_window(&mut self, hwnd: Os2Hwnd) -> bool {
        if self.windows.remove(&hwnd).is_some() {
            self.destroyed_windows.push(hwnd);
            true
        } else {
            false
        }
    }

    fn win_query_window(&self, hwnd: Os2Hwnd, cmd: i32) -> Os2Hwnd {
        if cmd == QW_PARENT {
            self.windows
                .get(&hwnd)
                .map(|w| w.parent)
                .unwrap_or(NULL_HANDLE)
        } else {
            NULL_HANDLE
        }
    }

    fn win_query_window_rect(&self, hwnd: Os2Hwnd) -> Os2Rectl {
        self.windows.get(&hwnd).map(|w| w.rect).unwrap_or_default()
    }

    fn win_set_window_pos(
        &mut self,
        hwnd: Os2Hwnd,
        insert_behind: Os2Hwnd,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> bool {
        let Some(win) = self.windows.get_mut(&hwnd) else {
            return false;
        };
        if (flags & SWP_ZORDER) != 0 {
            win.z_order = insert_behind;
        }
        if (flags & SWP_MOVE) != 0 {
            let width = win.rect.x_right - win.rect.x_left;
            let height = win.rect.y_top - win.rect.y_bottom;
            win.rect.x_left = x;
            win.rect.y_bottom = y;
            win.rect.x_right = x.saturating_add(width);
            win.rect.y_top = y.saturating_add(height);
        }
        if (flags & SWP_SIZE) != 0 {
            win.rect.x_right = win.rect.x_left.saturating_add(cx);
            win.rect.y_top = win.rect.y_bottom.saturating_add(cy);
        }
        if (flags & SWP_SHOW) != 0 {
            win.visible = true;
        }
        win.last_swp_flags = flags;
        true
    }

    fn win_get_ps(&mut self, hwnd: Os2Hwnd) -> Os2Hps {
        if !self.windows.contains_key(&hwnd) {
            return NULL_HANDLE;
        }
        let ps = self.next_ps;
        self.next_ps += 1;
        self.active_ps.insert(ps, hwnd);
        ps
    }

    fn win_release_ps(&mut self, hps: Os2Hps) -> bool {
        self.active_ps.remove(&hps).is_some()
    }

    fn gpi_bit_blt(
        &mut self,
        target_ps: Os2Hps,
        source_ps: Os2Hps,
        points: &[Os2Pointl; 3],
        rop: u32,
        options: u32,
    ) -> bool {
        if !self.active_ps.contains_key(&target_ps) {
            return false;
        }
        self.blits.push(Os2BitBltCall {
            target_ps,
            source_ps,
            points: *points,
            rop,
            options,
        });
        true
    }

    fn win_show_window(&mut self, hwnd: Os2Hwnd, show: bool) -> bool {
        let Some(win) = self.windows.get_mut(&hwnd) else {
            return false;
        };
        win.visible = show;
        true
    }
}

/// Converts a top-down skin Y coordinate + height into an OS/2 bottom-up Y coordinate.
///
/// Mirrors the exact upstream expression:
/// `int bottom = ( rclParent.yTop - 1 ) - ( top + height - 1 );`
pub const fn compute_os2_bottom(parent_y_top: i32, top: i32, height: i32) -> i32 {
    parent_y_top
        .saturating_sub(1)
        .saturating_sub(top.saturating_add(height).saturating_sub(1))
}

/// OS/2 implementation of `OSTooltip` (`OS2Tooltip`).
///
/// Creates a disabled `"SkinWindowClass"` frame window titled `"tooltip"`,
/// positions and blits tooltip graphics on `show`, hides on `hide`, and
/// destroys the OS/2 window in `Drop`.
#[derive(Debug)]
pub struct Os2Tooltip<S: Os2WindowSystem = VirtualOs2WindowSystem> {
    hwnd: Os2Hwnd,
    hwnd_client: Os2Hwnd,
    parent_window: Os2Hwnd,
    h_inst: Os2Hmodule,
    system: S,
    last_error: Option<String>,
}

impl Os2Tooltip<VirtualOs2WindowSystem> {
    /// Creates an `Os2Tooltip` backed by the default [`VirtualOs2WindowSystem`].
    pub fn new(h_inst: Os2Hmodule, parent_window: Os2Hwnd) -> Self {
        Self::with_system(VirtualOs2WindowSystem::default(), h_inst, parent_window)
    }
}

impl<S: Os2WindowSystem> Os2Tooltip<S> {
    /// Constructs an `Os2Tooltip` using the supplied [`Os2WindowSystem`].
    ///
    /// Mirrors `OS2Tooltip::OS2Tooltip( intf_thread_t *, HMODULE, HWND )`:
    /// if `WinCreateStdWindow` fails (`m_hWnd == 0`), records `"createWindow failed"`
    /// in `last_error` without panicking.
    pub fn with_system(mut system: S, h_inst: Os2Hmodule, parent_window: Os2Hwnd) -> Self {
        let fl_frame = FCF_SHELLPOSITION;
        let (hwnd, hwnd_client) = system.win_create_std_window(
            HWND_DESKTOP,
            WS_DISABLED,
            fl_frame,
            SKIN_WINDOW_CLASS,
            TOOLTIP_WINDOW_TITLE,
            0,
            h_inst,
            0,
        );
        let last_error = if hwnd == NULL_HANDLE {
            Some("createWindow failed".to_owned())
        } else {
            None
        };

        Self {
            hwnd,
            hwnd_client,
            parent_window,
            h_inst,
            system,
            last_error,
        }
    }

    /// Strict constructor returning `Err` if window creation fails.
    pub fn try_with_system(
        system: S,
        h_inst: Os2Hmodule,
        parent_window: Os2Hwnd,
    ) -> VlcResult<Self> {
        let tooltip = Self::with_system(system, h_inst, parent_window);
        if let Some(err) = &tooltip.last_error {
            return Err(VlcError::Generic(err.clone()));
        }
        Ok(tooltip)
    }

    /// Shows the tooltip at top-down `(left, top)` with rendered `text` graphics.
    ///
    /// Mirrors `OS2Tooltip::show( int left, int top, OSGraphics &rText )`.
    pub fn show(&mut self, left: i32, top: i32, text: &Os2Graphics) -> VlcResult<()> {
        if self.hwnd == NULL_HANDLE {
            return Err(VlcError::NoObj);
        }

        let hps_src = text.get_ps();
        let width = text.get_width();
        let height = text.get_height();

        let parent = self.system.win_query_window(self.hwnd, QW_PARENT);
        let rcl_parent = self.system.win_query_window_rect(parent);
        let bottom = compute_os2_bottom(rcl_parent.y_top, top, height);

        if !self.system.win_set_window_pos(
            self.hwnd,
            HWND_TOP,
            left,
            bottom,
            width,
            height,
            SWP_ZORDER | SWP_MOVE | SWP_SIZE | SWP_SHOW,
        ) {
            return Err(VlcError::Generic("WinSetWindowPos failed".to_owned()));
        }

        let hps = self.system.win_get_ps(self.hwnd);
        if hps == NULL_HANDLE {
            return Err(VlcError::Generic("WinGetPS failed".to_owned()));
        }

        let aptl = [
            Os2Pointl { x: 0, y: 0 },
            Os2Pointl {
                x: width,
                y: height,
            },
            Os2Pointl { x: 0, y: 0 },
        ];
        let blt_ok = self
            .system
            .gpi_bit_blt(hps, hps_src, &aptl, ROP_SRCCOPY, BBO_IGNORE);
        let release_ok = self.system.win_release_ps(hps);

        if !blt_ok {
            return Err(VlcError::Generic("GpiBitBlt failed".to_owned()));
        }
        if !release_ok {
            return Err(VlcError::Generic("WinReleasePS failed".to_owned()));
        }
        Ok(())
    }

    /// Hides the tooltip window (`OS2Tooltip::hide()`).
    pub fn hide(&mut self) -> VlcResult<()> {
        if self.hwnd == NULL_HANDLE {
            return Err(VlcError::NoObj);
        }
        if !self.system.win_show_window(self.hwnd, false) {
            return Err(VlcError::Generic("WinShowWindow failed".to_owned()));
        }
        Ok(())
    }

    /// Returns the frame window handle (`m_hWnd`).
    pub const fn hwnd(&self) -> Os2Hwnd {
        self.hwnd
    }

    /// Returns the client window handle (`m_hWndClient`).
    pub const fn hwnd_client(&self) -> Os2Hwnd {
        self.hwnd_client
    }

    /// Returns the parent window handle passed at construction.
    pub const fn parent_window(&self) -> Os2Hwnd {
        self.parent_window
    }

    /// Returns the module handle passed at construction.
    pub const fn h_inst(&self) -> Os2Hmodule {
        self.h_inst
    }

    /// Returns any error message recorded during window creation.
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Returns a shared reference to the underlying window system.
    pub const fn system(&self) -> &S {
        &self.system
    }

    /// Returns a mutable reference to the underlying window system.
    pub const fn system_mut(&mut self) -> &mut S {
        &mut self.system
    }
}

impl<S: Os2WindowSystem> Drop for Os2Tooltip<S> {
    /// Mirrors `OS2Tooltip::~OS2Tooltip()`: destroys `m_hWnd` if non-null.
    fn drop(&mut self) {
        if self.hwnd != NULL_HANDLE {
            self.system.win_destroy_window(self.hwnd);
            self.hwnd = NULL_HANDLE;
            self.hwnd_client = NULL_HANDLE;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    #[derive(Clone)]
    struct SharedSystem(Rc<RefCell<VirtualOs2WindowSystem>>);

    impl Os2WindowSystem for SharedSystem {
        fn win_create_std_window(
            &mut self,
            parent: Os2Hwnd,
            style: u32,
            frame_flags: u32,
            client_class: &str,
            title: &str,
            client_style: u32,
            h_inst: Os2Hmodule,
            resource_id: u32,
        ) -> (Os2Hwnd, Os2Hwnd) {
            self.0.borrow_mut().win_create_std_window(
                parent,
                style,
                frame_flags,
                client_class,
                title,
                client_style,
                h_inst,
                resource_id,
            )
        }

        fn win_destroy_window(&mut self, hwnd: Os2Hwnd) -> bool {
            self.0.borrow_mut().win_destroy_window(hwnd)
        }

        fn win_query_window(&self, hwnd: Os2Hwnd, cmd: i32) -> Os2Hwnd {
            self.0.borrow().win_query_window(hwnd, cmd)
        }

        fn win_query_window_rect(&self, hwnd: Os2Hwnd) -> Os2Rectl {
            self.0.borrow().win_query_window_rect(hwnd)
        }

        fn win_set_window_pos(
            &mut self,
            hwnd: Os2Hwnd,
            insert_behind: Os2Hwnd,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> bool {
            self.0
                .borrow_mut()
                .win_set_window_pos(hwnd, insert_behind, x, y, cx, cy, flags)
        }

        fn win_get_ps(&mut self, hwnd: Os2Hwnd) -> Os2Hps {
            self.0.borrow_mut().win_get_ps(hwnd)
        }

        fn win_release_ps(&mut self, hps: Os2Hps) -> bool {
            self.0.borrow_mut().win_release_ps(hps)
        }

        fn gpi_bit_blt(
            &mut self,
            target_ps: Os2Hps,
            source_ps: Os2Hps,
            points: &[Os2Pointl; 3],
            rop: u32,
            options: u32,
        ) -> bool {
            self.0
                .borrow_mut()
                .gpi_bit_blt(target_ps, source_ps, points, rop, options)
        }

        fn win_show_window(&mut self, hwnd: Os2Hwnd, show: bool) -> bool {
            self.0.borrow_mut().win_show_window(hwnd, show)
        }
    }

    #[test]
    fn creates_tooltip_window_and_destroys_on_drop() {
        let shared = Rc::new(RefCell::new(VirtualOs2WindowSystem::default()));
        let hwnd;
        {
            let tooltip = Os2Tooltip::with_system(SharedSystem(Rc::clone(&shared)), 42, 77);
            hwnd = tooltip.hwnd();
            assert_ne!(hwnd, NULL_HANDLE);
            assert_ne!(tooltip.hwnd_client(), NULL_HANDLE);
            assert_eq!(tooltip.h_inst(), 42);
            assert_eq!(tooltip.parent_window(), 77);
            assert_eq!(tooltip.last_error(), None);

            let sys = shared.borrow();
            let win = sys.window(hwnd).expect("window should exist");
            assert_eq!(win.parent, HWND_DESKTOP);
            assert_eq!(win.style, WS_DISABLED);
            assert_eq!(win.frame_flags, FCF_SHELLPOSITION);
            assert_eq!(win.class_name, SKIN_WINDOW_CLASS);
            assert_eq!(win.title, TOOLTIP_WINDOW_TITLE);
            assert!(!win.visible);
        }

        let sys = shared.borrow();
        assert!(sys.window(hwnd).is_none());
        assert_eq!(sys.destroyed_windows(), &[hwnd]);
    }

    #[test]
    fn create_window_failure_reports_error_and_guards_operations() {
        let mut sys = VirtualOs2WindowSystem::default();
        sys.set_fail_create(true);

        let err = Os2Tooltip::try_with_system(sys.clone(), 1, 2).unwrap_err();
        assert_eq!(err, VlcError::Generic("createWindow failed".to_owned()));

        let mut tooltip = Os2Tooltip::with_system(sys, 1, 2);
        assert_eq!(tooltip.hwnd(), NULL_HANDLE);
        assert_eq!(tooltip.last_error(), Some("createWindow failed"));
        assert_eq!(
            tooltip.show(0, 0, &Os2Graphics::new(5, 10, 10)),
            Err(VlcError::NoObj)
        );
        assert_eq!(tooltip.hide(), Err(VlcError::NoObj));
    }

    #[test]
    fn show_inverts_y_coordinate_positions_window_and_bitblts() {
        assert_eq!(compute_os2_bottom(1080, 40, 32), 1008);

        let mut tooltip = Os2Tooltip::new(1, 2);
        let hwnd = tooltip.hwnd();
        let gfx = Os2Graphics::new(777, 200, 32);

        tooltip.show(120, 40, &gfx).expect("show should succeed");

        let win = tooltip.system().window(hwnd).expect("window should exist");
        assert!(win.visible);
        assert_eq!(win.z_order, HWND_TOP);
        assert_eq!(
            win.last_swp_flags,
            SWP_ZORDER | SWP_MOVE | SWP_SIZE | SWP_SHOW
        );
        assert_eq!(
            win.rect,
            Os2Rectl {
                x_left: 120,
                y_bottom: 1008,
                x_right: 320,
                y_top: 1040,
            }
        );

        assert_eq!(tooltip.system().active_ps_count(), 0);
        assert_eq!(tooltip.system().blits().len(), 1);
        let blt = &tooltip.system().blits()[0];
        assert_eq!(blt.source_ps, 777);
        assert_eq!(
            blt.points,
            [
                Os2Pointl { x: 0, y: 0 },
                Os2Pointl { x: 200, y: 32 },
                Os2Pointl { x: 0, y: 0 },
            ]
        );
        assert_eq!(blt.rop, ROP_SRCCOPY);
        assert_eq!(blt.options, BBO_IGNORE);
    }

    #[test]
    fn hide_clears_visibility() {
        let mut tooltip = Os2Tooltip::new(1, 2);
        let hwnd = tooltip.hwnd();
        let gfx = Os2Graphics::new(11, 80, 20);

        tooltip.show(10, 20, &gfx).expect("show should succeed");
        assert!(tooltip.system().window(hwnd).unwrap().visible);

        tooltip.hide().expect("hide should succeed");
        assert!(!tooltip.system().window(hwnd).unwrap().visible);
    }
}
