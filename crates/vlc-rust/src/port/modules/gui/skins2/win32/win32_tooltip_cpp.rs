//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/win32/win32_tooltip.cpp`
//! (and its paired declaration `modules/gui/skins2/win32/win32_tooltip.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with VideoLAN LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Implements the Win32 tooltip window (`Win32Tooltip` / `OSTooltip`) used by the
//! `skins2` interface: creates a disabled topmost tool popup window without stealing
//! keyboard focus (`SWP_NOACTIVATE`), blits pre-rendered `OSGraphics` text into it
//! via `BitBlt(..., SRCCOPY)`, hides it with `SW_HIDE`, and destroys it on drop.

use std::cell::RefCell;
use std::rc::Rc;

use crate::prelude::*;

/// Upstream Win32 window class registered for skins2 windows.
pub const SKIN_WINDOW_CLASS: &str = "SkinWindowClass";

/// Upstream Win32 window title assigned to tooltip windows.
pub const TOOLTIP_WINDOW_TITLE: &str = "tooltip";

/// Win32 extended window style: tool window (does not appear in taskbar / Alt-Tab).
pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;

/// Win32 window style: pop-up window.
pub const WS_POPUP: u32 = 0x8000_0000;

/// Win32 window style: initially disabled (does not receive input focus).
pub const WS_DISABLED: u32 = 0x0800_0000;

/// Win32 default position/size sentinel (`CW_USEDEFAULT`).
pub const CW_USEDEFAULT: i32 = i32::MIN;

/// Win32 `SetWindowPos` Z-order sentinel for `HWND_TOPMOST` (`(HWND)-1`).
pub const HWND_TOPMOST: isize = -1;

/// Win32 `SetWindowPos` flag: do not activate the window (preserves underlying focus).
pub const SWP_NOACTIVATE: u32 = 0x0010;

/// Win32 `SetWindowPos` flag: display the window.
pub const SWP_SHOWWINDOW: u32 = 0x0040;

/// Win32 `ShowWindow` command: hide the window.
pub const SW_HIDE: i32 = 0;

/// Win32 `BitBlt` raster-operation code: direct source-to-destination copy (`SRCCOPY`).
pub const SRCCOPY: u32 = 0x00CC_0020;

/// Opaque Win32 application instance handle (`HINSTANCE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct HInstance(pub usize);

impl HInstance {
    pub const NULL: Self = Self(0);

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Opaque Win32 window handle (`HWND`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Hwnd(pub usize);

impl Hwnd {
    pub const NULL: Self = Self(0);

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Opaque Win32 device context handle (`HDC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Hdc(pub usize);

impl Hdc {
    pub const NULL: Self = Self(0);

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Minimal representation of `intf_thread_t` diagnostics for `skins2` objects.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct IntfContext {
    pub id: u64,
    pub errors: Vec<String>,
}

impl IntfContext {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            errors: Vec::new(),
        }
    }

    /// Mirrors `msg_Err( getIntf(), ... )`.
    pub fn msg_err(&mut self, msg: impl Into<String>) {
        self.errors.push(msg.into());
    }
}

/// Pure-Rust representation of `OSGraphics` / `Win32Graphics` readable by `Win32Tooltip::show`.
pub trait OsGraphics {
    /// Width of the graphics surface in pixels (`getWidth()`).
    fn width(&self) -> i32;

    /// Height of the graphics surface in pixels (`getHeight()`).
    fn height(&self) -> i32;

    /// Source device context handle (`Win32Graphics::getDC()`).
    fn dc(&self) -> Hdc;

    /// Optional packed 32-bit BGRA/ARGB pixel buffer (`width * height` pixels) for software blits.
    fn pixels(&self) -> Option<&[u32]> {
        None
    }
}

/// In-memory `Win32Graphics`-compatible surface holding rendered tooltip text pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Win32GraphicsSurface {
    width: i32,
    height: i32,
    dc: Hdc,
    pixels: Vec<u32>,
}

impl Win32GraphicsSurface {
    /// Creates a new graphics surface filled with `0` (transparent black).
    pub fn new(dc: Hdc, width: i32, height: i32) -> Self {
        let len = if width > 0 && height > 0 {
            (width as usize).saturating_mul(height as usize)
        } else {
            0
        };
        Self {
            width,
            height,
            dc,
            pixels: vec![0; len],
        }
    }

    /// Creates a surface pre-populated with `pixels` (expected length `width * height`).
    pub fn with_pixels(dc: Hdc, width: i32, height: i32, pixels: Vec<u32>) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(
                "graphics dimensions must be non-negative".to_string(),
            ));
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .ok_or(VlcError::NoMem)?;
        if pixels.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "expected {expected} pixels for {width}x{height}, got {}",
                pixels.len()
            )));
        }
        Ok(Self {
            width,
            height,
            dc,
            pixels,
        })
    }

    pub fn set_pixel(&mut self, x: i32, y: i32, color: u32) -> bool {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return false;
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        self.pixels[idx] = color;
        true
    }
}

impl OsGraphics for Win32GraphicsSurface {
    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }

    fn dc(&self) -> Hdc {
        self.dc
    }

    fn pixels(&self) -> Option<&[u32]> {
        Some(&self.pixels)
    }
}

/// Abstract Win32 windowing & GDI operations invoked by `Win32Tooltip`.
pub trait Win32TooltipBackend {
    /// Mirrors `CreateWindowEx`. Returns `Hwnd::NULL` on failure.
    #[allow(clippy::too_many_arguments)]
    fn create_window_ex(
        &mut self,
        ex_style: u32,
        class_name: &str,
        window_name: &str,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: Hwnd,
        menu: usize,
        instance: HInstance,
    ) -> Hwnd;

    /// Mirrors `DestroyWindow`.
    fn destroy_window(&mut self, hwnd: Hwnd) -> bool;

    /// Mirrors `SetWindowPos`.
    #[allow(clippy::too_many_arguments)]
    fn set_window_pos(
        &mut self,
        hwnd: Hwnd,
        insert_after: isize,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> bool;

    /// Mirrors `GetDC`.
    fn get_dc(&mut self, hwnd: Hwnd) -> Hdc;

    /// Mirrors `BitBlt`.
    #[allow(clippy::too_many_arguments)]
    fn bit_blt(
        &mut self,
        dst_dc: Hdc,
        x_dst: i32,
        y_dst: i32,
        width: i32,
        height: i32,
        src: &dyn OsGraphics,
        x_src: i32,
        y_src: i32,
        rop: u32,
    ) -> bool;

    /// Mirrors `ReleaseDC`.
    fn release_dc(&mut self, hwnd: Hwnd, hdc: Hdc) -> bool;

    /// Mirrors `ShowWindow`.
    fn show_window(&mut self, hwnd: Hwnd, cmd_show: i32) -> bool;
}

/// Captured state of a Win32 tooltip window managed by `InMemoryWin32Backend`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Win32WindowRecord {
    pub hwnd: Hwnd,
    pub ex_style: u32,
    pub class_name: String,
    pub window_name: String,
    pub style: u32,
    pub parent: Hwnd,
    pub instance: HInstance,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub insert_after: isize,
    pub visible: bool,
    pub activated: bool,
    pub destroyed: bool,
    pub active_dc: Option<Hdc>,
    pub blitted_pixels: Vec<u32>,
    pub last_rop: Option<u32>,
}

/// Deterministic in-memory Win32 backend for safe headless execution and testing.
#[derive(Debug, Clone)]
pub struct InMemoryWin32Backend {
    next_hwnd: usize,
    next_dc: usize,
    pub fail_create: bool,
    pub windows: Vec<Win32WindowRecord>,
}

impl Default for InMemoryWin32Backend {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryWin32Backend {
    pub fn new() -> Self {
        Self {
            next_hwnd: 0x1000,
            next_dc: 0x2000,
            fail_create: false,
            windows: Vec::new(),
        }
    }

    pub fn window(&self, hwnd: Hwnd) -> Option<&Win32WindowRecord> {
        self.windows.iter().find(|w| w.hwnd == hwnd)
    }

    fn window_mut(&mut self, hwnd: Hwnd) -> Option<&mut Win32WindowRecord> {
        self.windows.iter_mut().find(|w| w.hwnd == hwnd)
    }

    fn window_by_active_dc_mut(&mut self, hdc: Hdc) -> Option<&mut Win32WindowRecord> {
        self.windows
            .iter_mut()
            .find(|w| !w.destroyed && w.active_dc == Some(hdc))
    }
}

impl Win32TooltipBackend for InMemoryWin32Backend {
    fn create_window_ex(
        &mut self,
        ex_style: u32,
        class_name: &str,
        window_name: &str,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: Hwnd,
        _menu: usize,
        instance: HInstance,
    ) -> Hwnd {
        if self.fail_create {
            return Hwnd::NULL;
        }
        let hwnd = Hwnd(self.next_hwnd);
        self.next_hwnd = self.next_hwnd.saturating_add(1);
        self.windows.push(Win32WindowRecord {
            hwnd,
            ex_style,
            class_name: class_name.to_string(),
            window_name: window_name.to_string(),
            style,
            parent,
            instance,
            left: x,
            top: y,
            width,
            height,
            insert_after: 0,
            visible: false,
            activated: false,
            destroyed: false,
            active_dc: None,
            blitted_pixels: Vec::new(),
            last_rop: None,
        });
        hwnd
    }

    fn destroy_window(&mut self, hwnd: Hwnd) -> bool {
        if hwnd.is_null() {
            return false;
        }
        if let Some(win) = self.window_mut(hwnd) {
            if win.destroyed {
                return false;
            }
            win.destroyed = true;
            win.visible = false;
            win.active_dc = None;
            true
        } else {
            false
        }
    }

    fn set_window_pos(
        &mut self,
        hwnd: Hwnd,
        insert_after: isize,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> bool {
        if hwnd.is_null() {
            return false;
        }
        let Some(win) = self.window_mut(hwnd) else {
            return false;
        };
        if win.destroyed {
            return false;
        }
        win.insert_after = insert_after;
        win.left = x;
        win.top = y;
        win.width = cx;
        win.height = cy;
        if (flags & SWP_SHOWWINDOW) != 0 {
            win.visible = true;
        }
        if (flags & SWP_NOACTIVATE) == 0 {
            win.activated = true;
        }
        true
    }

    fn get_dc(&mut self, hwnd: Hwnd) -> Hdc {
        if hwnd.is_null() {
            return Hdc::NULL;
        }
        let dc = Hdc(self.next_dc);
        self.next_dc = self.next_dc.saturating_add(1);
        let Some(win) = self.window_mut(hwnd) else {
            return Hdc::NULL;
        };
        if win.destroyed {
            return Hdc::NULL;
        }
        win.active_dc = Some(dc);
        dc
    }

    fn bit_blt(
        &mut self,
        dst_dc: Hdc,
        x_dst: i32,
        y_dst: i32,
        width: i32,
        height: i32,
        src: &dyn OsGraphics,
        x_src: i32,
        y_src: i32,
        rop: u32,
    ) -> bool {
        if dst_dc.is_null() || src.dc().is_null() || width <= 0 || height <= 0 {
            return false;
        }
        let Some(win) = self.window_by_active_dc_mut(dst_dc) else {
            return false;
        };
        win.last_rop = Some(rop);
        let dst_w = width as usize;
        let dst_h = height as usize;
        let total = match dst_w.checked_mul(dst_h) {
            Some(n) => n,
            None => return false,
        };
        win.blitted_pixels = vec![0; total];

        if let Some(src_pixels) = src.pixels() {
            let src_w = src.width().max(0) as usize;
            let src_h = src.height().max(0) as usize;
            for row in 0..dst_h {
                let sy = y_src.saturating_add(row as i32);
                let dy = y_dst.saturating_add(row as i32);
                if sy < 0 || dy < 0 || (sy as usize) >= src_h || (dy as usize) >= dst_h {
                    continue;
                }
                for col in 0..dst_w {
                    let sx = x_src.saturating_add(col as i32);
                    let dx = x_dst.saturating_add(col as i32);
                    if sx < 0 || dx < 0 || (sx as usize) >= src_w || (dx as usize) >= dst_w {
                        continue;
                    }
                    let src_idx = (sy as usize) * src_w + (sx as usize);
                    let dst_idx = (dy as usize) * dst_w + (dx as usize);
                    if let (Some(&px), Some(slot)) =
                        (src_pixels.get(src_idx), win.blitted_pixels.get_mut(dst_idx))
                    {
                        *slot = px;
                    }
                }
            }
        }
        true
    }

    fn release_dc(&mut self, hwnd: Hwnd, hdc: Hdc) -> bool {
        if hwnd.is_null() || hdc.is_null() {
            return false;
        }
        if let Some(win) = self.window_mut(hwnd) {
            if win.active_dc == Some(hdc) {
                win.active_dc = None;
                return true;
            }
        }
        false
    }

    fn show_window(&mut self, hwnd: Hwnd, cmd_show: i32) -> bool {
        if hwnd.is_null() {
            return false;
        }
        if let Some(win) = self.window_mut(hwnd) {
            if win.destroyed {
                return false;
            }
            let was_visible = win.visible;
            win.visible = cmd_show != SW_HIDE;
            was_visible
        } else {
            false
        }
    }
}

/// Pure-Rust base trait mirroring `OSTooltip` (`modules/gui/skins2/src/os_tooltip.hpp`).
pub trait OsTooltip {
    /// Show the tooltip at `(left, top)` with the rendered `text` graphics.
    fn show(&mut self, left: i32, top: i32, text: &dyn OsGraphics);

    /// Hide the tooltip window.
    fn hide(&mut self);
}

/// Win32 implementation of `OSTooltip` (`Win32Tooltip` in `win32_tooltip.cpp`).
pub struct Win32Tooltip<B: Win32TooltipBackend = InMemoryWin32Backend> {
    intf: IntfContext,
    hwnd: Hwnd,
    backend: Rc<RefCell<B>>,
}

impl Win32Tooltip<InMemoryWin32Backend> {
    /// Convenience constructor using a fresh `InMemoryWin32Backend`.
    pub fn with_memory_backend(
        intf: IntfContext,
        h_inst: HInstance,
        h_parent_window: Hwnd,
    ) -> Self {
        let backend = Rc::new(RefCell::new(InMemoryWin32Backend::new()));
        Self::new(intf, h_inst, h_parent_window, backend)
    }
}

impl<B: Win32TooltipBackend> Win32Tooltip<B> {
    /// Creates a Win32 tooltip window matching `Win32Tooltip::Win32Tooltip(...)`.
    ///
    /// If `CreateWindowEx` returns a null `HWND`, logs `"createWindow failed"` to
    /// `intf` (matching upstream `msg_Err( getIntf(), "createWindow failed" )`).
    pub fn new(
        mut intf: IntfContext,
        h_inst: HInstance,
        h_parent_window: Hwnd,
        backend: Rc<RefCell<B>>,
    ) -> Self {
        let hwnd = backend.borrow_mut().create_window_ex(
            WS_EX_TOOLWINDOW,
            SKIN_WINDOW_CLASS,
            TOOLTIP_WINDOW_TITLE,
            WS_POPUP | WS_DISABLED,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            h_parent_window,
            0,
            h_inst,
        );

        if hwnd.is_null() {
            intf.msg_err("createWindow failed");
        }

        Self {
            intf,
            hwnd,
            backend,
        }
    }

    /// Fallible Rust constructor that returns `VlcError::Generic("createWindow failed")`
    /// if window creation yields a null `HWND`.
    pub fn try_new(
        intf: IntfContext,
        h_inst: HInstance,
        h_parent_window: Hwnd,
        backend: Rc<RefCell<B>>,
    ) -> VlcResult<Self> {
        let tooltip = Self::new(intf, h_inst, h_parent_window, backend);
        if tooltip.hwnd.is_null() {
            Err(VlcError::Generic("createWindow failed".to_string()))
        } else {
            Ok(tooltip)
        }
    }

    /// Returns the underlying `HWND` (`m_hWnd`).
    pub fn hwnd(&self) -> Hwnd {
        self.hwnd
    }

    /// Returns the associated interface context (diagnostic log / ID).
    pub fn intf(&self) -> &IntfContext {
        &self.intf
    }

    /// Returns a shared handle to the backend.
    pub fn backend(&self) -> &Rc<RefCell<B>> {
        &self.backend
    }
}

impl<B: Win32TooltipBackend> OsTooltip for Win32Tooltip<B> {
    /// Show the tooltip at `(left, top)` and blit `text` onto the window DC.
    ///
    /// Mirrors `Win32Tooltip::show( int left, int top, OSGraphics &rText )`:
    /// - Sets the window topmost, resizes it to `(width, height)`, and shows it with
    ///   `SWP_NOACTIVATE | SWP_SHOWWINDOW` so the underlying window retains keyboard focus.
    /// - Acquires the window DC (`GetDC`), copies the source graphics (`BitBlt(..., SRCCOPY)`),
    ///   and releases the DC (`ReleaseDC`).
    fn show(&mut self, left: i32, top: i32, text: &dyn OsGraphics) {
        let src_dc = text.dc();
        let width = text.width();
        let height = text.height();

        let mut backend = self.backend.borrow_mut();

        // Set the window on top, resize it, and show it.
        // SWP_NOACTIVATE is needed to make sure the underlying window
        // keeps the keyboard focus ( keys + mouse_wheel ).
        backend.set_window_pos(
            self.hwnd,
            HWND_TOPMOST,
            left,
            top,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );

        let wnd_dc = backend.get_dc(self.hwnd);
        let _ = src_dc;
        backend.bit_blt(wnd_dc, 0, 0, width, height, text, 0, 0, SRCCOPY);
        backend.release_dc(self.hwnd, wnd_dc);
    }

    /// Hide the tooltip window (`ShowWindow( m_hWnd, SW_HIDE )`).
    fn hide(&mut self) {
        self.backend.borrow_mut().show_window(self.hwnd, SW_HIDE);
    }
}

impl<B: Win32TooltipBackend> Drop for Win32Tooltip<B> {
    /// Mirrors `Win32Tooltip::~Win32Tooltip()`: destroys `m_hWnd` if non-null.
    fn drop(&mut self) {
        if !self.hwnd.is_null() {
            self.backend.borrow_mut().destroy_window(self.hwnd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_and_destroys_tooltip_window_with_expected_win32_flags() {
        let backend = Rc::new(RefCell::new(InMemoryWin32Backend::new()));
        let parent = Hwnd(42);
        let inst = HInstance(7);

        let hwnd = {
            let tooltip = Win32Tooltip::try_new(
                IntfContext::new(1),
                inst,
                parent,
                Rc::clone(&backend),
            )
            .expect("window creation should succeed");
            assert!(!tooltip.hwnd().is_null());
            assert!(tooltip.intf().errors.is_empty());

            let b = backend.borrow();
            let rec = b.window(tooltip.hwnd()).expect("window record must exist");
            assert_eq!(rec.ex_style, WS_EX_TOOLWINDOW);
            assert_eq!(rec.class_name, SKIN_WINDOW_CLASS);
            assert_eq!(rec.window_name, TOOLTIP_WINDOW_TITLE);
            assert_eq!(rec.style, WS_POPUP | WS_DISABLED);
            assert_eq!(rec.left, CW_USEDEFAULT);
            assert_eq!(rec.top, CW_USEDEFAULT);
            assert_eq!(rec.width, CW_USEDEFAULT);
            assert_eq!(rec.height, CW_USEDEFAULT);
            assert_eq!(rec.parent, parent);
            assert_eq!(rec.instance, inst);
            assert!(!rec.destroyed);
            tooltip.hwnd()
        };

        let b = backend.borrow();
        let rec = b.window(hwnd).expect("window record remains inspectable");
        assert!(rec.destroyed);
        assert!(!rec.visible);
    }

    #[test]
    fn failed_create_logs_error_and_skips_destroy_on_drop() {
        let backend = Rc::new(RefCell::new(InMemoryWin32Backend::new()));
        backend.borrow_mut().fail_create = true;

        {
            let tooltip = Win32Tooltip::new(
                IntfContext::new(2),
                HInstance(1),
                Hwnd(2),
                Rc::clone(&backend),
            );
            assert!(tooltip.hwnd().is_null());
            assert_eq!(tooltip.intf().errors, vec!["createWindow failed".to_string()]);
        }

        assert!(backend.borrow().windows.is_empty());

        let err = Win32Tooltip::try_new(
            IntfContext::new(3),
            HInstance(1),
            Hwnd(2),
            Rc::clone(&backend),
        )
        .err()
        .expect("try_new must fail when CreateWindowEx returns NULL");
        assert_eq!(err, VlcError::Generic("createWindow failed".to_string()));
    }

    #[test]
    fn show_blits_graphics_topmost_without_activating_and_hide_hides_window() {
        let backend = Rc::new(RefCell::new(InMemoryWin32Backend::new()));
        let mut tooltip = Win32Tooltip::try_new(
            IntfContext::new(4),
            HInstance(10),
            Hwnd(20),
            Rc::clone(&backend),
        )
        .unwrap();

        let pixels = vec![0xFF11_2233, 0xFF44_5566, 0xFF77_8899, 0xFFAA_BBCC];
        let surface = Win32GraphicsSurface::with_pixels(Hdc(99), 2, 2, pixels.clone()).unwrap();

        tooltip.show(120, 240, &surface);
        {
            let b = backend.borrow();
            let rec = b.window(tooltip.hwnd()).unwrap();
            assert!(rec.visible);
            assert!(!rec.activated);
            assert_eq!(rec.insert_after, HWND_TOPMOST);
            assert_eq!((rec.left, rec.top, rec.width, rec.height), (120, 240, 2, 2));
            assert_eq!(rec.last_rop, Some(SRCCOPY));
            assert_eq!(rec.blitted_pixels, pixels);
            assert_eq!(rec.active_dc, None);
        }

        tooltip.hide();
        {
            let b = backend.borrow();
            let rec = b.window(tooltip.hwnd()).unwrap();
            assert!(!rec.visible);
        }
    }
}
