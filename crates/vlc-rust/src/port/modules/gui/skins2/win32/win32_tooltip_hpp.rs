//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/win32/win32_tooltip.hpp`.
//!
//! Upstream source: `modules/gui/skins2/win32/win32_tooltip.hpp`
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//!
//! License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC provenance).

use std::collections::BTreeMap;

use crate::prelude::*;

/// Win32 module instance handle (`HINSTANCE`).
pub type HInstance = usize;
/// Win32 window handle (`HWND`).
pub type HWnd = usize;
/// Win32 GDI device context handle (`HDC`).
pub type HDc = usize;

/// Null window handle sentinel (`NULL` `HWND`).
pub const NULL_HWND: HWnd = 0;
/// Pseudo-handle placing the tooltip above all non-topmost windows (`HWND_TOPMOST`).
pub const HWND_TOPMOST: isize = -1;

/// Extended window style for floating tool windows (`WS_EX_TOOLWINDOW`).
pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
/// Pop-up window style (`WS_POPUP`).
pub const WS_POPUP: u32 = 0x8000_0000;
/// Disabled window style so tooltip does not intercept input (`WS_DISABLED`).
pub const WS_DISABLED: u32 = 0x0800_0000;
/// Default window position/size sentinel (`CW_USEDEFAULT`).
pub const CW_USEDEFAULT: i32 = 0x8000_0000_u32 as i32;

/// `SetWindowPos` flag preserving underlying window focus (`SWP_NOACTIVATE`).
pub const SWP_NOACTIVATE: u32 = 0x0010;
/// `SetWindowPos` flag showing the window (`SWP_SHOWWINDOW`).
pub const SWP_SHOWWINDOW: u32 = 0x0040;
/// `ShowWindow` command hiding the tooltip window (`SW_HIDE`).
pub const SW_HIDE: i32 = 0;
/// `BitBlt` raster-operation code for direct pixel copy (`SRCCOPY`).
pub const SRCCOPY: u32 = 0x00CC_0020;

/// Win32 window class name registered by the skins2 Win32 factory.
pub const SKIN_WINDOW_CLASS: &str = "SkinWindowClass";
/// Window title assigned to tooltip windows.
pub const TOOLTIP_WINDOW_NAME: &str = "tooltip";

/// Screen-space rectangle describing a tooltip window's position and dimensions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TooltipRect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl TooltipRect {
    /// Creates a new `TooltipRect`.
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }
}

/// Abstract OS graphics drawable surface (`OSGraphics`) passed to `OSTooltip::show`.
pub trait OsGraphics {
    /// Width of the graphics surface in pixels (`OSGraphics::getWidth()`).
    fn width(&self) -> i32;

    /// Height of the graphics surface in pixels (`OSGraphics::getHeight()`).
    fn height(&self) -> i32;

    /// Underlying Win32 device context handle (`Win32Graphics::getDC()`).
    fn hdc(&self) -> HDc;

    /// Optional raw RGBA/BGRA pixel backing for pure-Rust software blitting.
    fn pixels(&self) -> Option<&[u8]> {
        None
    }
}

/// In-memory `OsGraphics` implementation suitable for software rendering and tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitmapGraphics {
    width: i32,
    height: i32,
    hdc: HDc,
    pixels: Vec<u8>,
}

impl BitmapGraphics {
    /// Creates a new `BitmapGraphics` surface with zero-initialized RGBA pixels.
    pub fn new(width: i32, height: i32, hdc: HDc) -> Self {
        let byte_len = width.max(0) as usize * height.max(0) as usize * 4;
        Self {
            width,
            height,
            hdc,
            pixels: vec![0; byte_len],
        }
    }

    /// Creates a `BitmapGraphics` surface from an explicit pixel buffer.
    pub fn with_pixels(width: i32, height: i32, hdc: HDc, pixels: Vec<u8>) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "negative graphics dimensions: {width}x{height}"
            )));
        }
        let expected = width as usize * height as usize * 4;
        if pixels.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "pixel buffer length {} does not match {}x{}x4 ({expected})",
                pixels.len(),
                width,
                height
            )));
        }
        Ok(Self {
            width,
            height,
            hdc,
            pixels,
        })
    }
}

impl OsGraphics for BitmapGraphics {
    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }

    fn hdc(&self) -> HDc {
        self.hdc
    }

    fn pixels(&self) -> Option<&[u8]> {
        Some(&self.pixels)
    }
}

/// Base trait mirroring `OSTooltip` (`modules/gui/skins2/src/os_tooltip.hpp`).
pub trait OsTooltip {
    /// Returns the associated `intf_thread_t` identifier (`SkinObject::getIntf()`).
    fn intf_id(&self) -> u64;

    /// Displays the tooltip at `(left, top)` with the rendered `text` graphics.
    fn show(&mut self, left: i32, top: i32, text: &dyn OsGraphics);

    /// Hides the tooltip window.
    fn hide(&mut self);
}

/// Descriptor passed when creating a tooltip window via [`Win32TooltipHost::create_window`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateTooltipWindowParams {
    pub ex_style: u32,
    pub class_name: &'static str,
    pub window_name: &'static str,
    pub style: u32,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub parent: HWnd,
    pub instance: HInstance,
}

impl CreateTooltipWindowParams {
    /// Default parameters matching `Win32Tooltip::Win32Tooltip`.
    pub const fn for_tooltip(instance: HInstance, parent: HWnd) -> Self {
        Self {
            ex_style: WS_EX_TOOLWINDOW,
            class_name: SKIN_WINDOW_CLASS,
            window_name: TOOLTIP_WINDOW_NAME,
            style: WS_POPUP | WS_DISABLED,
            x: CW_USEDEFAULT,
            y: CW_USEDEFAULT,
            width: CW_USEDEFAULT,
            height: CW_USEDEFAULT,
            parent,
            instance,
        }
    }
}

/// Safe Win32 windowing/GDI host abstraction backing [`Win32Tooltip`].
pub trait Win32TooltipHost {
    /// Creates the native or simulated tooltip window and returns its `HWND`.
    fn create_window(&mut self, params: &CreateTooltipWindowParams) -> VlcResult<HWnd>;

    /// Destroys the window identified by `hwnd`.
    fn destroy_window(&mut self, hwnd: HWnd);

    /// Repositions, resizes, and updates z-order/visibility flags (`SetWindowPos`).
    fn set_window_pos(
        &mut self,
        hwnd: HWnd,
        insert_after: isize,
        left: i32,
        top: i32,
        width: i32,
        height: i32,
        flags: u32,
    );

    /// Copies the source graphics onto the tooltip window surface (`GetDC` + `BitBlt` + `ReleaseDC`).
    fn bit_blt(
        &mut self,
        hwnd: HWnd,
        width: i32,
        height: i32,
        src_dc: HDc,
        src_pixels: Option<&[u8]>,
        rop: u32,
    );

    /// Updates window visibility (`ShowWindow`).
    fn show_window(&mut self, hwnd: HWnd, cmd_show: i32);
}

/// Recorded state of a simulated Win32 tooltip window inside [`HeadlessTooltipHost`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadlessWindowState {
    pub hwnd: HWnd,
    pub params: CreateTooltipWindowParams,
    pub rect: TooltipRect,
    pub insert_after: isize,
    pub pos_flags: u32,
    pub visible: bool,
    pub last_src_dc: HDc,
    pub last_rop: u32,
    pub blit_count: u64,
    pub blitted_pixels: Vec<u8>,
}

/// Pure-Rust in-memory [`Win32TooltipHost`] tracking window lifecycle, geometry, and blits.
#[derive(Debug, Default)]
pub struct HeadlessTooltipHost {
    next_hwnd: HWnd,
    fail_create: bool,
    windows: BTreeMap<HWnd, HeadlessWindowState>,
    destroyed: Vec<HWnd>,
}

impl HeadlessTooltipHost {
    /// Creates an empty [`HeadlessTooltipHost`].
    pub fn new() -> Self {
        Self {
            next_hwnd: 1,
            fail_create: false,
            windows: BTreeMap::new(),
            destroyed: Vec::new(),
        }
    }

    /// Configures whether `create_window` simulates a Win32 creation failure.
    pub fn set_fail_create(&mut self, fail: bool) {
        self.fail_create = fail;
    }

    /// Looks up the live simulated window state for `hwnd`.
    pub fn window(&self, hwnd: HWnd) -> Option<&HeadlessWindowState> {
        self.windows.get(&hwnd)
    }

    /// Returns the list of window handles destroyed via `destroy_window`.
    pub fn destroyed_handles(&self) -> &[HWnd] {
        &self.destroyed
    }
}

impl Win32TooltipHost for HeadlessTooltipHost {
    fn create_window(&mut self, params: &CreateTooltipWindowParams) -> VlcResult<HWnd> {
        if self.fail_create {
            return Err(VlcError::Generic("createWindow failed".to_owned()));
        }
        let hwnd = self.next_hwnd.max(1);
        self.next_hwnd = hwnd.saturating_add(1);
        self.windows.insert(
            hwnd,
            HeadlessWindowState {
                hwnd,
                params: params.clone(),
                rect: TooltipRect::new(params.x, params.y, params.width, params.height),
                insert_after: 0,
                pos_flags: 0,
                visible: false,
                last_src_dc: 0,
                last_rop: 0,
                blit_count: 0,
                blitted_pixels: Vec::new(),
            },
        );
        Ok(hwnd)
    }

    fn destroy_window(&mut self, hwnd: HWnd) {
        if self.windows.remove(&hwnd).is_some() {
            self.destroyed.push(hwnd);
        }
    }

    fn set_window_pos(
        &mut self,
        hwnd: HWnd,
        insert_after: isize,
        left: i32,
        top: i32,
        width: i32,
        height: i32,
        flags: u32,
    ) {
        if let Some(win) = self.windows.get_mut(&hwnd) {
            win.insert_after = insert_after;
            win.rect = TooltipRect::new(left, top, width, height);
            win.pos_flags = flags;
            if (flags & SWP_SHOWWINDOW) != 0 {
                win.visible = true;
            }
        }
    }

    fn bit_blt(
        &mut self,
        hwnd: HWnd,
        _width: i32,
        _height: i32,
        src_dc: HDc,
        src_pixels: Option<&[u8]>,
        rop: u32,
    ) {
        if let Some(win) = self.windows.get_mut(&hwnd) {
            win.last_src_dc = src_dc;
            win.last_rop = rop;
            win.blit_count = win.blit_count.saturating_add(1);
            if let Some(pixels) = src_pixels {
                win.blitted_pixels.clear();
                win.blitted_pixels.extend_from_slice(pixels);
            }
        }
    }

    fn show_window(&mut self, hwnd: HWnd, cmd_show: i32) {
        if let Some(win) = self.windows.get_mut(&hwnd) {
            win.visible = cmd_show != SW_HIDE;
        }
    }
}

/// Win32 implementation of `OSTooltip` (`class Win32Tooltip: public OSTooltip`).
pub struct Win32Tooltip<H: Win32TooltipHost = HeadlessTooltipHost> {
    /// Owning interface identifier (`intf_thread_t *pIntf` in `OSTooltip`).
    intf_id: u64,
    /// Application instance handle (`HINSTANCE hInst`).
    h_inst: HInstance,
    /// Parent window handle (`HWND hParentWindow`).
    h_parent_window: HWnd,
    /// Tooltip window ID (`HWND m_hWnd`).
    h_wnd: HWnd,
    /// Cached visibility state of the tooltip window.
    visible: bool,
    /// Cached bounding rectangle from the most recent `show` call.
    rect: TooltipRect,
    /// Creation error if `create_window` failed (`NULL_HWND`).
    last_error: Option<VlcError>,
    /// Underlying Win32 host backend.
    host: H,
}

impl Win32Tooltip<HeadlessTooltipHost> {
    /// Constructs a `Win32Tooltip` backed by [`HeadlessTooltipHost`], matching
    /// `Win32Tooltip( intf_thread_t *pIntf, HINSTANCE hInst, HWND hParentWindow )`.
    pub fn new(intf_id: u64, h_inst: HInstance, h_parent_window: HWnd) -> Self {
        Self::with_host(intf_id, h_inst, h_parent_window, HeadlessTooltipHost::new())
    }
}

impl<H: Win32TooltipHost> Win32Tooltip<H> {
    /// Constructs a `Win32Tooltip` with an explicit [`Win32TooltipHost`] implementation.
    pub fn with_host(
        intf_id: u64,
        h_inst: HInstance,
        h_parent_window: HWnd,
        mut host: H,
    ) -> Self {
        let params = CreateTooltipWindowParams::for_tooltip(h_inst, h_parent_window);
        let (h_wnd, last_error) = match host.create_window(&params) {
            Ok(hwnd) if hwnd != NULL_HWND => (hwnd, None),
            Ok(_) => (
                NULL_HWND,
                Some(VlcError::Generic("createWindow failed".to_owned())),
            ),
            Err(err) => (NULL_HWND, Some(err)),
        };

        Self {
            intf_id,
            h_inst,
            h_parent_window,
            h_wnd,
            visible: false,
            rect: TooltipRect::new(
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
            ),
            last_error,
            host,
        }
    }

    /// Returns the Win32 tooltip window handle (`m_hWnd`).
    pub const fn hwnd(&self) -> HWnd {
        self.h_wnd
    }

    /// Returns `true` if the tooltip window handle was successfully created.
    pub const fn is_valid(&self) -> bool {
        self.h_wnd != NULL_HWND
    }

    /// Returns the `HINSTANCE` used to create the tooltip window.
    pub const fn h_inst(&self) -> HInstance {
        self.h_inst
    }

    /// Returns the parent `HWND` supplied to the constructor.
    pub const fn h_parent_window(&self) -> HWnd {
        self.h_parent_window
    }

    /// Returns whether the tooltip is currently shown.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Returns the current tooltip bounding rectangle.
    pub const fn rect(&self) -> TooltipRect {
        self.rect
    }

    /// Returns any error captured during window creation (`createWindow failed`).
    pub const fn last_error(&self) -> Option<&VlcError> {
        self.last_error.as_ref()
    }

    /// Returns a shared reference to the underlying [`Win32TooltipHost`].
    pub const fn host(&self) -> &H {
        &self.host
    }

    /// Returns a mutable reference to the underlying [`Win32TooltipHost`].
    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }
}

impl<H: Win32TooltipHost> OsTooltip for Win32Tooltip<H> {
    fn intf_id(&self) -> u64 {
        self.intf_id
    }

    fn show(&mut self, left: i32, top: i32, text: &dyn OsGraphics) {
        if self.h_wnd == NULL_HWND {
            return;
        }
        let width = text.width().max(0);
        let height = text.height().max(0);
        let src_dc = text.hdc();

        self.host.set_window_pos(
            self.h_wnd,
            HWND_TOPMOST,
            left,
            top,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        self.host
            .bit_blt(self.h_wnd, width, height, src_dc, text.pixels(), SRCCOPY);

        self.rect = TooltipRect::new(left, top, width, height);
        self.visible = true;
    }

    fn hide(&mut self) {
        if self.h_wnd == NULL_HWND {
            return;
        }
        self.host.show_window(self.h_wnd, SW_HIDE);
        self.visible = false;
    }
}

impl<H: Win32TooltipHost> Drop for Win32Tooltip<H> {
    fn drop(&mut self) {
        if self.h_wnd != NULL_HWND {
            self.host.destroy_window(self.h_wnd);
            self.h_wnd = NULL_HWND;
            self.visible = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_creates_toolwindow_and_drop_destroys_it() {
        let tooltip = Win32Tooltip::new(101, 0x4000_0000, 0x0010_0020);
        assert!(tooltip.is_valid());
        assert_eq!(tooltip.intf_id(), 101);
        assert_eq!(tooltip.h_inst(), 0x4000_0000);
        assert_eq!(tooltip.h_parent_window(), 0x0010_0020);
        assert!(!tooltip.is_visible());
        assert!(tooltip.last_error().is_none());

        let hwnd = tooltip.hwnd();
        let state = tooltip
            .host()
            .window(hwnd)
            .expect("headless host should retain created window");
        assert_eq!(state.params.ex_style, WS_EX_TOOLWINDOW);
        assert_eq!(state.params.style, WS_POPUP | WS_DISABLED);
        assert_eq!(state.params.class_name, SKIN_WINDOW_CLASS);
        assert_eq!(state.params.window_name, TOOLTIP_WINDOW_NAME);
        assert_eq!(state.params.parent, 0x0010_0020);
    }

    #[test]
    fn show_and_hide_update_window_pos_blits_and_visibility() {
        let mut tooltip = Win32Tooltip::new(7, 0x1000, 0x2000);
        let pixels = vec![0xAA; 4 * 2 * 4];
        let gfx = BitmapGraphics::with_pixels(4, 2, 0x99, pixels.clone())
            .expect("valid 4x2 RGBA surface");

        tooltip.show(120, 45, &gfx);
        assert!(tooltip.is_visible());
        assert_eq!(tooltip.rect(), TooltipRect::new(120, 45, 4, 2));

        let hwnd = tooltip.hwnd();
        let state = tooltip.host().window(hwnd).expect("window exists");
        assert!(state.visible);
        assert_eq!(state.insert_after, HWND_TOPMOST);
        assert_eq!(state.pos_flags, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        assert_eq!(state.rect, TooltipRect::new(120, 45, 4, 2));
        assert_eq!(state.last_src_dc, 0x99);
        assert_eq!(state.last_rop, SRCCOPY);
        assert_eq!(state.blit_count, 1);
        assert_eq!(state.blitted_pixels, pixels);

        tooltip.hide();
        assert!(!tooltip.is_visible());
        assert!(!tooltip.host().window(hwnd).expect("window exists").visible);
    }

    #[test]
    fn creation_failure_leaves_null_hwnd_and_noops_show_hide() {
        let mut host = HeadlessTooltipHost::new();
        host.set_fail_create(true);

        let mut tooltip = Win32Tooltip::with_host(5, 0x1000, 0x2000, host);
        assert!(!tooltip.is_valid());
        assert_eq!(tooltip.hwnd(), NULL_HWND);
        assert_eq!(
            tooltip.last_error(),
            Some(&VlcError::Generic("createWindow failed".to_owned()))
        );

        let gfx = BitmapGraphics::new(8, 8, 0x11);
        tooltip.show(10, 20, &gfx);
        assert!(!tooltip.is_visible());
        tooltip.hide();
        assert!(!tooltip.is_visible());
        assert!(tooltip.host().destroyed_handles().is_empty());
    }

    #[test]
    fn drop_invokes_destroy_window_on_valid_handle() {
        struct SharedDestroyTracker<'a> {
            destroyed: &'a mut Vec<HWnd>,
        }

        impl Win32TooltipHost for SharedDestroyTracker<'_> {
            fn create_window(&mut self, _params: &CreateTooltipWindowParams) -> VlcResult<HWnd> {
                Ok(77)
            }

            fn destroy_window(&mut self, hwnd: HWnd) {
                self.destroyed.push(hwnd);
            }

            fn set_window_pos(
                &mut self,
                _hwnd: HWnd,
                _insert_after: isize,
                _left: i32,
                _top: i32,
                _width: i32,
                _height: i32,
                _flags: u32,
            ) {
            }

            fn bit_blt(
                &mut self,
                _hwnd: HWnd,
                _width: i32,
                _height: i32,
                _src_dc: HDc,
                _src_pixels: Option<&[u8]>,
                _rop: u32,
            ) {
            }

            fn show_window(&mut self, _hwnd: HWnd, _cmd_show: i32) {}
        }

        let mut destroyed = Vec::new();
        {
            let tooltip =
                Win32Tooltip::with_host(1, 0x10, 0x20, SharedDestroyTracker { destroyed: &mut destroyed });
            assert_eq!(tooltip.hwnd(), 77);
        }
        assert_eq!(destroyed, vec![77]);
    }
}
