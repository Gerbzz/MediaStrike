//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/x11/x11_tooltip.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/x11/x11_tooltip.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream `videolan/vlc` tree)
//!
//! Defines [`X11Tooltip`], the X11 implementation of `OSTooltip` (`OsTooltip` trait),
//! binding a skins2 interface instance (`intf_thread_t`) and an X11 display backend
//! (`X11Display`) to an override-redirect tooltip `Window`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::prelude::*;

/// X11 `Window` resource identifier (`Window` in `<X11/Xlib.h>`).
pub type Window = u64;

/// X11 `Drawable` resource identifier (`Drawable` in `<X11/Xlib.h>`).
pub type Drawable = u64;

/// X11 `Colormap` resource identifier (`Colormap` in `<X11/Xlib.h>`).
pub type Colormap = u64;

/// X11 graphics context identifier (`GC` in `<X11/Xlib.h>`).
pub type Gc = u64;

/// Null X11 resource sentinel (`None` in `<X11/X.h>`).
pub const NONE_WINDOW: Window = 0;

/// Window class for standard input/output windows (`InputOutput` in `<X11/X.h>`).
pub const INPUT_OUTPUT: u32 = 1;

/// Sentinel inheriting visual/depth from parent (`CopyFromParent` in `<X11/X.h>`).
pub const COPY_FROM_PARENT: u64 = 0;

/// `XSetWindowAttributes` mask bit enabling `override_redirect` (`CWOverrideRedirect`).
pub const CW_OVERRIDE_REDIRECT: u64 = 1 << 9;

/// Subset of `XSetWindowAttributes` used when creating an X11 tooltip window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct X11WindowAttributes {
    /// Bypass the window manager when `true` (`attr.override_redirect = True`).
    pub override_redirect: bool,
}

/// Screen-space geometry of an X11 tooltip window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TooltipGeometry {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
}

impl TooltipGeometry {
    /// Creates a new [`TooltipGeometry`].
    pub const fn new(left: i32, top: i32, width: u32, height: u32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }
}

/// Abstract OS graphics surface (`OSGraphics`) passed to `OSTooltip::show`.
pub trait OsGraphics {
    /// Width of the graphics surface in pixels (`OSGraphics::getWidth()`).
    fn width(&self) -> i32;

    /// Height of the graphics surface in pixels (`OSGraphics::getHeight()`).
    fn height(&self) -> i32;

    /// Underlying X11 `Drawable` (`X11Graphics::getDrawable()`).
    fn drawable(&self) -> Drawable;

    /// Optional ARGB pixel buffer for software blitting in headless backends.
    fn pixels(&self) -> Option<&[u32]> {
        None
    }
}

/// In-memory [`OsGraphics`] implementation backed by an ARGB `u32` buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X11GraphicsSurface {
    width: i32,
    height: i32,
    drawable: Drawable,
    pixels: Vec<u32>,
}

impl X11GraphicsSurface {
    /// Allocates a zeroed graphics surface of `width` x `height` pixels.
    pub fn new(width: i32, height: i32, drawable: Drawable) -> VlcResult<Self> {
        let len = Self::checked_len(width, height)?;
        Ok(Self {
            width,
            height,
            drawable,
            pixels: vec![0; len],
        })
    }

    /// Wraps an explicit ARGB pixel buffer after validating dimensions.
    pub fn with_pixels(
        width: i32,
        height: i32,
        drawable: Drawable,
        pixels: Vec<u32>,
    ) -> VlcResult<Self> {
        let expected = Self::checked_len(width, height)?;
        if pixels.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "pixel buffer length {} does not match {}x{} ({expected})",
                pixels.len(),
                width,
                height
            )));
        }
        Ok(Self {
            width,
            height,
            drawable,
            pixels,
        })
    }

    fn checked_len(width: i32, height: i32) -> VlcResult<usize> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "graphics dimensions must be non-negative, got {width}x{height}"
            )));
        }
        let w = usize::try_from(width)
            .map_err(|_| VlcError::InvalidArg("width out of range".to_string()))?;
        let h = usize::try_from(height)
            .map_err(|_| VlcError::InvalidArg("height out of range".to_string()))?;
        w.checked_mul(h)
            .ok_or_else(|| VlcError::InvalidArg("graphics buffer size overflow".to_string()))
    }
}

impl OsGraphics for X11GraphicsSurface {
    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }

    fn drawable(&self) -> Drawable {
        self.drawable
    }

    fn pixels(&self) -> Option<&[u32]> {
        Some(&self.pixels)
    }
}

/// Abstract tooltip interface mirroring `OSTooltip` (`modules/gui/skins2/src/os_tooltip.hpp`).
pub trait OsTooltip {
    /// Associated interface instance identifier (`SkinObject::getIntf()`).
    fn intf_id(&self) -> usize;

    /// Show the tooltip at `(left, top)` displaying `text` (`OSTooltip::show`).
    fn show(&mut self, left: i32, top: i32, text: &dyn OsGraphics);

    /// Hide the tooltip (`OSTooltip::hide`).
    fn hide(&mut self);
}

/// Safe X11 display backend abstracting `X11Display` (`m_rDisplay`) operations
/// required by [`X11Tooltip`].
pub trait X11DisplayBackend {
    /// Returns the default root window (`DefaultRootWindow(XDISPLAY)`).
    fn root_window(&self) -> Window;

    /// Returns the display pixel size in bytes (`XPIXELSIZE`, e.g. `1` for 8bpp, `4` for 32bpp).
    fn pixel_size(&self) -> u32;

    /// Returns the X11 colormap (`m_rDisplay.getColormap()`).
    fn colormap(&self) -> Colormap;

    /// Returns the default graphics context (`XGC`).
    fn gc(&self) -> Gc;

    /// Creates an X11 window (`XCreateWindow`).
    #[allow(clippy::too_many_arguments)]
    fn create_window(
        &mut self,
        parent: Window,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        border_width: u32,
        depth: i32,
        class: u32,
        visual: u64,
        value_mask: u64,
        attributes: &X11WindowAttributes,
    ) -> VlcResult<Window>;

    /// Assigns a colormap to `window` (`XSetWindowColormap`).
    fn set_window_colormap(&mut self, window: Window, colormap: Colormap);

    /// Destroys `window` (`XDestroyWindow`).
    fn destroy_window(&mut self, window: Window);

    /// Moves and resizes `window` (`XMoveResizeWindow`).
    fn move_resize_window(&mut self, window: Window, x: i32, y: i32, width: u32, height: u32);

    /// Maps `window` and raises it to the top of the stack (`XMapRaised`).
    fn map_raised(&mut self, window: Window);

    /// Moves `window` to `(x, y)` (`XMoveWindow`).
    fn move_window(&mut self, window: Window, x: i32, y: i32);

    /// Copies pixels from `src` drawable onto `dst` window (`XCopyArea`).
    #[allow(clippy::too_many_arguments)]
    fn copy_area(
        &mut self,
        src: Drawable,
        dst: Window,
        gc: Gc,
        src_x: i32,
        src_y: i32,
        width: u32,
        height: u32,
        dst_x: i32,
        dst_y: i32,
    );

    /// Unmaps `window` (`XUnmapWindow`).
    fn unmap_window(&mut self, window: Window);
}

impl<D: X11DisplayBackend> X11DisplayBackend for Rc<RefCell<D>> {
    fn root_window(&self) -> Window {
        self.borrow().root_window()
    }

    fn pixel_size(&self) -> u32 {
        self.borrow().pixel_size()
    }

    fn colormap(&self) -> Colormap {
        self.borrow().colormap()
    }

    fn gc(&self) -> Gc {
        self.borrow().gc()
    }

    fn create_window(
        &mut self,
        parent: Window,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        border_width: u32,
        depth: i32,
        class: u32,
        visual: u64,
        value_mask: u64,
        attributes: &X11WindowAttributes,
    ) -> VlcResult<Window> {
        self.borrow_mut().create_window(
            parent,
            x,
            y,
            width,
            height,
            border_width,
            depth,
            class,
            visual,
            value_mask,
            attributes,
        )
    }

    fn set_window_colormap(&mut self, window: Window, colormap: Colormap) {
        self.borrow_mut().set_window_colormap(window, colormap);
    }

    fn destroy_window(&mut self, window: Window) {
        self.borrow_mut().destroy_window(window);
    }

    fn move_resize_window(&mut self, window: Window, x: i32, y: i32, width: u32, height: u32) {
        self.borrow_mut()
            .move_resize_window(window, x, y, width, height);
    }

    fn map_raised(&mut self, window: Window) {
        self.borrow_mut().map_raised(window);
    }

    fn move_window(&mut self, window: Window, x: i32, y: i32) {
        self.borrow_mut().move_window(window, x, y);
    }

    fn copy_area(
        &mut self,
        src: Drawable,
        dst: Window,
        gc: Gc,
        src_x: i32,
        src_y: i32,
        width: u32,
        height: u32,
        dst_x: i32,
        dst_y: i32,
    ) {
        self.borrow_mut()
            .copy_area(src, dst, gc, src_x, src_y, width, height, dst_x, dst_y);
    }

    fn unmap_window(&mut self, window: Window) {
        self.borrow_mut().unmap_window(window);
    }
}

/// Recorded state of an X11 window inside [`X11DisplayState`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X11WindowRecord {
    pub id: Window,
    pub parent: Window,
    pub geometry: TooltipGeometry,
    pub class: u32,
    pub value_mask: u64,
    pub attributes: X11WindowAttributes,
    pub colormap: Option<Colormap>,
    pub mapped: bool,
    pub raise_count: u64,
    pub last_copy_src: Option<Drawable>,
    pub last_copy_gc: Option<Gc>,
    pub copy_count: u64,
}

/// Pure-Rust headless [`X11DisplayBackend`] tracking created, mapped, and destroyed windows.
#[derive(Debug, Clone)]
pub struct X11DisplayState {
    root_window: Window,
    pixel_size: u32,
    colormap: Colormap,
    gc: Gc,
    next_window_id: Window,
    fail_create: bool,
    windows: BTreeMap<Window, X11WindowRecord>,
    destroyed_windows: Vec<Window>,
}

impl Default for X11DisplayState {
    fn default() -> Self {
        Self::new(1, 4, 0x100, 0x200)
    }
}

impl X11DisplayState {
    /// Creates a new headless X11 display backend.
    pub fn new(root_window: Window, pixel_size: u32, colormap: Colormap, gc: Gc) -> Self {
        Self {
            root_window,
            pixel_size,
            colormap,
            gc,
            next_window_id: root_window.saturating_add(1).max(2),
            fail_create: false,
            windows: BTreeMap::new(),
            destroyed_windows: Vec::new(),
        }
    }

    /// Simulates an `XCreateWindow` failure when `fail` is `true`.
    pub fn set_fail_create(&mut self, fail: bool) {
        self.fail_create = fail;
    }

    /// Returns the live window record for `window`, if present.
    pub fn window(&self, window: Window) -> Option<&X11WindowRecord> {
        self.windows.get(&window)
    }

    /// Returns the IDs of all windows destroyed via `destroy_window`.
    pub fn destroyed_windows(&self) -> &[Window] {
        &self.destroyed_windows
    }
}

impl X11DisplayBackend for X11DisplayState {
    fn root_window(&self) -> Window {
        self.root_window
    }

    fn pixel_size(&self) -> u32 {
        self.pixel_size
    }

    fn colormap(&self) -> Colormap {
        self.colormap
    }

    fn gc(&self) -> Gc {
        self.gc
    }

    fn create_window(
        &mut self,
        parent: Window,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        _border_width: u32,
        _depth: i32,
        class: u32,
        _visual: u64,
        value_mask: u64,
        attributes: &X11WindowAttributes,
    ) -> VlcResult<Window> {
        if self.fail_create {
            return Err(VlcError::Generic("XCreateWindow failed".to_owned()));
        }
        let id = self.next_window_id.max(1);
        self.next_window_id = id.saturating_add(1);
        self.windows.insert(
            id,
            X11WindowRecord {
                id,
                parent,
                geometry: TooltipGeometry::new(x, y, width, height),
                class,
                value_mask,
                attributes: *attributes,
                colormap: None,
                mapped: false,
                raise_count: 0,
                last_copy_src: None,
                last_copy_gc: None,
                copy_count: 0,
            },
        );
        Ok(id)
    }

    fn set_window_colormap(&mut self, window: Window, colormap: Colormap) {
        if let Some(rec) = self.windows.get_mut(&window) {
            rec.colormap = Some(colormap);
        }
    }

    fn destroy_window(&mut self, window: Window) {
        if self.windows.remove(&window).is_some() {
            self.destroyed_windows.push(window);
        }
    }

    fn move_resize_window(&mut self, window: Window, x: i32, y: i32, width: u32, height: u32) {
        if let Some(rec) = self.windows.get_mut(&window) {
            rec.geometry = TooltipGeometry::new(x, y, width, height);
        }
    }

    fn map_raised(&mut self, window: Window) {
        if let Some(rec) = self.windows.get_mut(&window) {
            rec.mapped = true;
            rec.raise_count = rec.raise_count.saturating_add(1);
        }
    }

    fn move_window(&mut self, window: Window, x: i32, y: i32) {
        if let Some(rec) = self.windows.get_mut(&window) {
            rec.geometry.left = x;
            rec.geometry.top = y;
        }
    }

    fn copy_area(
        &mut self,
        src: Drawable,
        dst: Window,
        gc: Gc,
        _src_x: i32,
        _src_y: i32,
        _width: u32,
        _height: u32,
        _dst_x: i32,
        _dst_y: i32,
    ) {
        if let Some(rec) = self.windows.get_mut(&dst) {
            rec.last_copy_src = Some(src);
            rec.last_copy_gc = Some(gc);
            rec.copy_count = rec.copy_count.saturating_add(1);
        }
    }

    fn unmap_window(&mut self, window: Window) {
        if let Some(rec) = self.windows.get_mut(&window) {
            rec.mapped = false;
        }
    }
}

/// X11 implementation of `OSTooltip` (`class X11Tooltip : public OSTooltip`).
///
/// Mirrors the C++ declaration in `modules/gui/skins2/x11/x11_tooltip.hpp`:
/// - Stores the interface ID (`pIntf`), X11 display handle (`m_rDisplay`), and
///   override-redirect tooltip window ID (`m_wnd`).
/// - Creates the tooltip window on construction, setting the display colormap
///   when running in 8bpp palette mode (`XPIXELSIZE == 1`).
/// - Destroys `m_wnd` on [`Drop`] (`~X11Tooltip`).
#[derive(Debug)]
pub struct X11Tooltip<D: X11DisplayBackend = X11DisplayState> {
    intf_id: usize,
    display: D,
    wnd: Window,
    destroyed: bool,
}

impl<D: X11DisplayBackend> X11Tooltip<D> {
    /// Constructs a new [`X11Tooltip`] (`X11Tooltip::X11Tooltip(intf_thread_t *pIntf, X11Display &rDisplay)`).
    pub fn new(intf_id: usize, mut display: D) -> VlcResult<Self> {
        let root = display.root_window();
        let attr = X11WindowAttributes {
            override_redirect: true,
        };
        let wnd = display.create_window(
            root,
            0,
            0,
            1,
            1,
            0,
            0,
            INPUT_OUTPUT,
            COPY_FROM_PARENT,
            CW_OVERRIDE_REDIRECT,
            &attr,
        )?;
        if display.pixel_size() == 1 {
            let cmap = display.colormap();
            display.set_window_colormap(wnd, cmap);
        }
        Ok(Self {
            intf_id,
            display,
            wnd,
            destroyed: false,
        })
    }

    /// Returns the underlying X11 window identifier (`m_wnd`).
    pub const fn window(&self) -> Window {
        self.wnd
    }

    /// Returns the associated VLC interface identifier (`SkinObject::getIntf()`).
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Returns a shared reference to the underlying X11 display (`m_rDisplay`).
    pub const fn display(&self) -> &D {
        &self.display
    }

    /// Returns a mutable reference to the underlying X11 display (`m_rDisplay`).
    pub fn display_mut(&mut self) -> &mut D {
        &mut self.display
    }

    /// Show the tooltip at `(left, top)` with rendered `text` graphics (`X11Tooltip::show`).
    pub fn show(&mut self, left: i32, top: i32, text: &dyn OsGraphics) {
        if self.destroyed || self.wnd == NONE_WINDOW {
            return;
        }
        let src = text.drawable();
        let width = u32::try_from(text.width().max(0)).unwrap_or(0);
        let height = u32::try_from(text.height().max(0)).unwrap_or(0);
        let gc = self.display.gc();

        self.display
            .move_resize_window(self.wnd, left, top, width, height);
        self.display.map_raised(self.wnd);
        self.display.move_window(self.wnd, left, top);
        self.display
            .copy_area(src, self.wnd, gc, 0, 0, width, height, 0, 0);
    }

    /// Hide the tooltip (`X11Tooltip::hide`).
    pub fn hide(&mut self) {
        if self.destroyed || self.wnd == NONE_WINDOW {
            return;
        }
        self.display.unmap_window(self.wnd);
    }

    /// Explicitly destroys the underlying X11 window prior to [`Drop`].
    pub fn destroy(&mut self) {
        if !self.destroyed && self.wnd != NONE_WINDOW {
            self.display.destroy_window(self.wnd);
            self.destroyed = true;
        }
    }
}

impl<D: X11DisplayBackend> OsTooltip for X11Tooltip<D> {
    fn intf_id(&self) -> usize {
        self.intf_id
    }

    fn show(&mut self, left: i32, top: i32, text: &dyn OsGraphics) {
        Self::show(self, left, top, text);
    }

    fn hide(&mut self) {
        Self::hide(self);
    }
}

impl<D: X11DisplayBackend> Drop for X11Tooltip<D> {
    fn drop(&mut self) {
        self.destroy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltip_creation_configures_override_redirect_and_8bpp_colormap() {
        let display_32 = X11DisplayState::new(10, 4, 0x111, 0x222);
        let tip_32 = X11Tooltip::new(42, display_32).expect("32bpp tooltip creation");
        assert_eq!(tip_32.intf_id(), 42);
        let rec_32 = tip_32
            .display()
            .window(tip_32.window())
            .expect("window must exist");
        assert_eq!(rec_32.parent, 10);
        assert_eq!(rec_32.class, INPUT_OUTPUT);
        assert_eq!(rec_32.value_mask, CW_OVERRIDE_REDIRECT);
        assert!(rec_32.attributes.override_redirect);
        assert_eq!(rec_32.colormap, None);

        let display_8 = X11DisplayState::new(10, 1, 0x333, 0x444);
        let tip_8 = X11Tooltip::new(7, display_8).expect("8bpp tooltip creation");
        let rec_8 = tip_8
            .display()
            .window(tip_8.window())
            .expect("window must exist");
        assert_eq!(rec_8.colormap, Some(0x333));
    }

    #[test]
    fn tooltip_show_and_hide_update_geometry_mapping_and_blit() {
        let display = X11DisplayState::new(1, 4, 0x10, 0x20);
        let mut tooltip = X11Tooltip::new(1, display).expect("tooltip creation");
        let surface = X11GraphicsSurface::new(120, 24, 0xDEAD_BEEF).expect("graphics surface");

        OsTooltip::show(&mut tooltip, 150, 260, &surface);
        let wnd = tooltip.window();
        let rec = tooltip.display().window(wnd).expect("window exists");
        assert!(rec.mapped);
        assert_eq!(rec.raise_count, 1);
        assert_eq!(rec.geometry, TooltipGeometry::new(150, 260, 120, 24));
        assert_eq!(rec.last_copy_src, Some(0xDEAD_BEEF));
        assert_eq!(rec.last_copy_gc, Some(0x20));
        assert_eq!(rec.copy_count, 1);

        OsTooltip::hide(&mut tooltip);
        let rec = tooltip.display().window(wnd).expect("window exists");
        assert!(!rec.mapped);
    }

    #[test]
    fn tooltip_drop_destroys_window_and_propagates_create_failure() {
        let shared = Rc::new(RefCell::new(X11DisplayState::default()));
        let wnd = {
            let tooltip = X11Tooltip::new(99, Rc::clone(&shared)).expect("tooltip created");
            tooltip.window()
        };
        assert!(shared.borrow().window(wnd).is_none());
        assert_eq!(shared.borrow().destroyed_windows(), &[wnd]);

        shared.borrow_mut().set_fail_create(true);
        let err = X11Tooltip::new(99, Rc::clone(&shared)).expect_err("creation must fail");
        assert!(matches!(err, VlcError::Generic(_)));
    }
}
