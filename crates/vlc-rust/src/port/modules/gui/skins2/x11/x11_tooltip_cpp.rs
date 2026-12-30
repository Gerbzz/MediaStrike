//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/x11/x11_tooltip.cpp`
//! (and its companion declaration `modules/gui/skins2/x11/x11_tooltip.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Implements `X11Tooltip`, the X11 realization of skins2 `OSTooltip`:
//! - Creates a 1x1 `InputOutput` override-redirect window parented to the default root
//!   window, configuring the display colormap when running in 8bpp (`pixel_size == 1`) mode.
//! - On `show(left, top, text)`, resizes/moves the window to the text graphics bounds,
//!   maps and raises it (`XMapRaised`), re-applies `XMoveWindow` in case the window manager
//!   ignores the initial position, and copies the source pixmap via `XCopyArea`.
//! - On `hide()`, unmaps the window (`XUnmapWindow`).
//! - On drop (`~X11Tooltip`), destroys the X11 window (`XDestroyWindow`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// X11 `Window` resource identifier.
pub type Window = u64;

/// X11 `Drawable` resource identifier (a `Window` or `Pixmap`).
pub type Drawable = u64;

/// X11 `Pixmap` resource identifier.
pub type Pixmap = u64;

/// X11 `Colormap` resource identifier.
pub type Colormap = u64;

/// X11 graphics context (`GC`) resource identifier.
pub type Gc = u64;

/// X11 `VisualID` / `CopyFromParent` sentinel.
pub type VisualId = u64;

/// X11 `InputOutput` window class.
pub const INPUT_OUTPUT: u32 = 1;

/// X11 `InputOnly` window class.
pub const INPUT_ONLY: u32 = 2;

/// X11 `CopyFromParent` sentinel (`0`) for depth/visual.
pub const COPY_FROM_PARENT: u64 = 0;

/// X11 `CWOverrideRedirect` window attribute mask bit (`1 << 9`).
pub const CW_OVERRIDE_REDIRECT: u64 = 1 << 9;

/// Pixel byte size corresponding to 8bpp indexed color mode (`XPIXELSIZE == 1`).
pub const PIXEL_SIZE_8BPP: i32 = 1;

/// Subset of X11 `XSetWindowAttributes` used by `X11Tooltip`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct XSetWindowAttributes {
    pub override_redirect: bool,
}

/// Abstract graphics surface mirroring skins2 `OSGraphics` / `X11Graphics`.
pub trait OsGraphics {
    /// Width of the graphics surface in pixels (`getWidth()`).
    fn width(&self) -> i32;

    /// Height of the graphics surface in pixels (`getHeight()`).
    fn height(&self) -> i32;

    /// Underlying X11 `Drawable` (`((X11Graphics&)rText).getDrawable()`).
    fn drawable(&self) -> Drawable;
}

/// Pure-Rust representation of `X11Graphics` holding a backing `Pixmap` and dimensions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct X11Graphics {
    pixmap: Pixmap,
    width: i32,
    height: i32,
}

impl X11Graphics {
    /// Construct an `X11Graphics` descriptor from its X11 pixmap drawable and dimensions.
    pub const fn new(pixmap: Pixmap, width: i32, height: i32) -> Self {
        Self {
            pixmap,
            width,
            height,
        }
    }

    /// Return the underlying X11 `Pixmap` ID.
    pub const fn pixmap(&self) -> Pixmap {
        self.pixmap
    }
}

impl OsGraphics for X11Graphics {
    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }

    fn drawable(&self) -> Drawable {
        self.pixmap
    }
}

/// Base tooltip interface mirroring `OSTooltip` in `modules/gui/skins2/src/os_tooltip.hpp`.
pub trait OsTooltip {
    /// Show the tooltip at `(left, top)` displaying the rendered `text` graphics.
    fn show(&mut self, left: i32, top: i32, text: &dyn OsGraphics) -> VlcResult<()>;

    /// Hide the tooltip window.
    fn hide(&mut self) -> VlcResult<()>;
}

/// Abstraction over the X11 `X11Display` and Xlib window operations used by `X11Tooltip`.
pub trait X11TooltipBackend {
    /// Equivalent to `DefaultRootWindow(XDISPLAY)`.
    fn default_root_window(&self) -> Window;

    /// Equivalent to `m_rDisplay.getPixelSize()` (`XPIXELSIZE`).
    fn pixel_size(&self) -> i32;

    /// Equivalent to `m_rDisplay.getGC()` (`XGC`).
    fn gc(&self) -> Gc;

    /// Equivalent to `m_rDisplay.getColormap()`.
    fn colormap(&self) -> Colormap;

    /// Equivalent to `XCreateWindow(...)`.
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
        visual: VisualId,
        valuemask: u64,
        attributes: &XSetWindowAttributes,
    ) -> VlcResult<Window>;

    /// Equivalent to `XSetWindowColormap(...)`.
    fn set_window_colormap(&mut self, window: Window, colormap: Colormap) -> VlcResult<()>;

    /// Equivalent to `XDestroyWindow(...)`.
    fn destroy_window(&mut self, window: Window) -> VlcResult<()>;

    /// Equivalent to `XMoveResizeWindow(...)`.
    fn move_resize_window(
        &mut self,
        window: Window,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    ) -> VlcResult<()>;

    /// Equivalent to `XMapRaised(...)`.
    fn map_raised(&mut self, window: Window) -> VlcResult<()>;

    /// Equivalent to `XMoveWindow(...)`.
    fn move_window(&mut self, window: Window, x: i32, y: i32) -> VlcResult<()>;

    /// Equivalent to `XCopyArea(...)`.
    #[allow(clippy::too_many_arguments)]
    fn copy_area(
        &mut self,
        src: Drawable,
        dest: Drawable,
        gc: Gc,
        src_x: i32,
        src_y: i32,
        width: u32,
        height: u32,
        dest_x: i32,
        dest_y: i32,
    ) -> VlcResult<()>;

    /// Equivalent to `XUnmapWindow(...)`.
    fn unmap_window(&mut self, window: Window) -> VlcResult<()>;
}

impl<T: X11TooltipBackend> X11TooltipBackend for Arc<Mutex<T>> {
    fn default_root_window(&self) -> Window {
        let guard = self.lock().unwrap_or_else(|e| e.into_inner());
        guard.default_root_window()
    }

    fn pixel_size(&self) -> i32 {
        let guard = self.lock().unwrap_or_else(|e| e.into_inner());
        guard.pixel_size()
    }

    fn gc(&self) -> Gc {
        let guard = self.lock().unwrap_or_else(|e| e.into_inner());
        guard.gc()
    }

    fn colormap(&self) -> Colormap {
        let guard = self.lock().unwrap_or_else(|e| e.into_inner());
        guard.colormap()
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
        visual: VisualId,
        valuemask: u64,
        attributes: &XSetWindowAttributes,
    ) -> VlcResult<Window> {
        let mut guard = self
            .lock()
            .map_err(|_| VlcError::Generic("X11 display lock poisoned".into()))?;
        guard.create_window(
            parent,
            x,
            y,
            width,
            height,
            border_width,
            depth,
            class,
            visual,
            valuemask,
            attributes,
        )
    }

    fn set_window_colormap(&mut self, window: Window, colormap: Colormap) -> VlcResult<()> {
        let mut guard = self
            .lock()
            .map_err(|_| VlcError::Generic("X11 display lock poisoned".into()))?;
        guard.set_window_colormap(window, colormap)
    }

    fn destroy_window(&mut self, window: Window) -> VlcResult<()> {
        let mut guard = self
            .lock()
            .map_err(|_| VlcError::Generic("X11 display lock poisoned".into()))?;
        guard.destroy_window(window)
    }

    fn move_resize_window(
        &mut self,
        window: Window,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    ) -> VlcResult<()> {
        let mut guard = self
            .lock()
            .map_err(|_| VlcError::Generic("X11 display lock poisoned".into()))?;
        guard.move_resize_window(window, x, y, width, height)
    }

    fn map_raised(&mut self, window: Window) -> VlcResult<()> {
        let mut guard = self
            .lock()
            .map_err(|_| VlcError::Generic("X11 display lock poisoned".into()))?;
        guard.map_raised(window)
    }

    fn move_window(&mut self, window: Window, x: i32, y: i32) -> VlcResult<()> {
        let mut guard = self
            .lock()
            .map_err(|_| VlcError::Generic("X11 display lock poisoned".into()))?;
        guard.move_window(window, x, y)
    }

    fn copy_area(
        &mut self,
        src: Drawable,
        dest: Drawable,
        gc: Gc,
        src_x: i32,
        src_y: i32,
        width: u32,
        height: u32,
        dest_x: i32,
        dest_y: i32,
    ) -> VlcResult<()> {
        let mut guard = self
            .lock()
            .map_err(|_| VlcError::Generic("X11 display lock poisoned".into()))?;
        guard.copy_area(src, dest, gc, src_x, src_y, width, height, dest_x, dest_y)
    }

    fn unmap_window(&mut self, window: Window) -> VlcResult<()> {
        let mut guard = self
            .lock()
            .map_err(|_| VlcError::Generic("X11 display lock poisoned".into()))?;
        guard.unmap_window(window)
    }
}

/// Recorded `XCopyArea` operation on an in-memory X11 window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopiedArea {
    pub src: Drawable,
    pub gc: Gc,
    pub src_x: i32,
    pub src_y: i32,
    pub width: u32,
    pub height: u32,
    pub dest_x: i32,
    pub dest_y: i32,
}

/// State of a window managed by `InMemoryX11TooltipDisplay`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X11WindowState {
    pub parent: Window,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub border_width: u32,
    pub depth: i32,
    pub class: u32,
    pub visual: VisualId,
    pub override_redirect: bool,
    pub colormap: Option<Colormap>,
    pub mapped: bool,
    pub raised_count: u64,
    pub last_copy: Option<CopiedArea>,
}

/// Chronological log entry for Xlib calls executed against `InMemoryX11TooltipDisplay`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum X11TooltipCall {
    CreateWindow {
        window: Window,
        parent: Window,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        border_width: u32,
        depth: i32,
        class: u32,
        visual: VisualId,
        valuemask: u64,
        override_redirect: bool,
    },
    SetWindowColormap {
        window: Window,
        colormap: Colormap,
    },
    DestroyWindow {
        window: Window,
    },
    MoveResizeWindow {
        window: Window,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    },
    MapRaised {
        window: Window,
    },
    MoveWindow {
        window: Window,
        x: i32,
        y: i32,
    },
    CopyArea {
        src: Drawable,
        dest: Drawable,
        gc: Gc,
        src_x: i32,
        src_y: i32,
        width: u32,
        height: u32,
        dest_x: i32,
        dest_y: i32,
    },
    UnmapWindow {
        window: Window,
    },
}

/// Pure-Rust in-memory X11 display backend for deterministic headless operation and testing.
#[derive(Debug, Clone)]
pub struct InMemoryX11TooltipDisplay {
    root_window: Window,
    pixel_size: i32,
    gc: Gc,
    colormap: Colormap,
    next_window_id: Window,
    windows: HashMap<Window, X11WindowState>,
    calls: Vec<X11TooltipCall>,
}

impl Default for InMemoryX11TooltipDisplay {
    fn default() -> Self {
        Self::new(1, 4, 10, 20)
    }
}

impl InMemoryX11TooltipDisplay {
    /// Create a new in-memory X11 display with explicit root window, pixel size, GC, and colormap.
    pub fn new(root_window: Window, pixel_size: i32, gc: Gc, colormap: Colormap) -> Self {
        Self {
            root_window,
            pixel_size,
            gc,
            colormap,
            next_window_id: root_window.saturating_add(1).max(2),
            windows: HashMap::new(),
            calls: Vec::new(),
        }
    }

    /// Inspect a live window's state by its X11 `Window` ID.
    pub fn window_state(&self, window: Window) -> Option<&X11WindowState> {
        self.windows.get(&window)
    }

    /// Number of currently live (un-destroyed) windows on this display.
    pub fn live_window_count(&self) -> usize {
        self.windows.len()
    }

    /// Chronological trace of Xlib calls recorded by this display.
    pub fn calls(&self) -> &[X11TooltipCall] {
        &self.calls
    }
}

impl X11TooltipBackend for InMemoryX11TooltipDisplay {
    fn default_root_window(&self) -> Window {
        self.root_window
    }

    fn pixel_size(&self) -> i32 {
        self.pixel_size
    }

    fn gc(&self) -> Gc {
        self.gc
    }

    fn colormap(&self) -> Colormap {
        self.colormap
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
        visual: VisualId,
        valuemask: u64,
        attributes: &XSetWindowAttributes,
    ) -> VlcResult<Window> {
        if width == 0 || height == 0 {
            return Err(VlcError::InvalidArg(
                "XCreateWindow requires non-zero width and height".into(),
            ));
        }
        let window = self.next_window_id;
        self.next_window_id = self.next_window_id.saturating_add(1);
        let override_redirect =
            (valuemask & CW_OVERRIDE_REDIRECT) != 0 && attributes.override_redirect;
        self.windows.insert(
            window,
            X11WindowState {
                parent,
                x,
                y,
                width,
                height,
                border_width,
                depth,
                class,
                visual,
                override_redirect,
                colormap: None,
                mapped: false,
                raised_count: 0,
                last_copy: None,
            },
        );
        self.calls.push(X11TooltipCall::CreateWindow {
            window,
            parent,
            x,
            y,
            width,
            height,
            border_width,
            depth,
            class,
            visual,
            valuemask,
            override_redirect,
        });
        Ok(window)
    }

    fn set_window_colormap(&mut self, window: Window, colormap: Colormap) -> VlcResult<()> {
        let state = self
            .windows
            .get_mut(&window)
            .ok_or_else(|| VlcError::NotFound(format!("window {window} does not exist")))?;
        state.colormap = Some(colormap);
        self.calls
            .push(X11TooltipCall::SetWindowColormap { window, colormap });
        Ok(())
    }

    fn destroy_window(&mut self, window: Window) -> VlcResult<()> {
        if self.windows.remove(&window).is_none() {
            return Err(VlcError::NotFound(format!("window {window} does not exist")));
        }
        self.calls.push(X11TooltipCall::DestroyWindow { window });
        Ok(())
    }

    fn move_resize_window(
        &mut self,
        window: Window,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    ) -> VlcResult<()> {
        if width == 0 || height == 0 {
            return Err(VlcError::InvalidArg(
                "XMoveResizeWindow requires non-zero width and height".into(),
            ));
        }
        let state = self
            .windows
            .get_mut(&window)
            .ok_or_else(|| VlcError::NotFound(format!("window {window} does not exist")))?;
        state.x = x;
        state.y = y;
        state.width = width;
        state.height = height;
        self.calls.push(X11TooltipCall::MoveResizeWindow {
            window,
            x,
            y,
            width,
            height,
        });
        Ok(())
    }

    fn map_raised(&mut self, window: Window) -> VlcResult<()> {
        let state = self
            .windows
            .get_mut(&window)
            .ok_or_else(|| VlcError::NotFound(format!("window {window} does not exist")))?;
        state.mapped = true;
        state.raised_count = state.raised_count.saturating_add(1);
        self.calls.push(X11TooltipCall::MapRaised { window });
        Ok(())
    }

    fn move_window(&mut self, window: Window, x: i32, y: i32) -> VlcResult<()> {
        let state = self
            .windows
            .get_mut(&window)
            .ok_or_else(|| VlcError::NotFound(format!("window {window} does not exist")))?;
        state.x = x;
        state.y = y;
        self.calls.push(X11TooltipCall::MoveWindow { window, x, y });
        Ok(())
    }

    fn copy_area(
        &mut self,
        src: Drawable,
        dest: Drawable,
        gc: Gc,
        src_x: i32,
        src_y: i32,
        width: u32,
        height: u32,
        dest_x: i32,
        dest_y: i32,
    ) -> VlcResult<()> {
        let state = self
            .windows
            .get_mut(&dest)
            .ok_or_else(|| VlcError::NotFound(format!("destination window {dest} does not exist")))?;
        state.last_copy = Some(CopiedArea {
            src,
            gc,
            src_x,
            src_y,
            width,
            height,
            dest_x,
            dest_y,
        });
        self.calls.push(X11TooltipCall::CopyArea {
            src,
            dest,
            gc,
            src_x,
            src_y,
            width,
            height,
            dest_x,
            dest_y,
        });
        Ok(())
    }

    fn unmap_window(&mut self, window: Window) -> VlcResult<()> {
        let state = self
            .windows
            .get_mut(&window)
            .ok_or_else(|| VlcError::NotFound(format!("window {window} does not exist")))?;
        state.mapped = false;
        self.calls.push(X11TooltipCall::UnmapWindow { window });
        Ok(())
    }
}

/// X11 implementation of `OsTooltip` (`X11Tooltip` in `modules/gui/skins2/x11/x11_tooltip.cpp`).
#[derive(Debug)]
pub struct X11Tooltip<D: X11TooltipBackend> {
    display: D,
    wnd: Window,
}

impl<D: X11TooltipBackend> X11Tooltip<D> {
    /// Construct a new `X11Tooltip`, creating its override-redirect X11 window
    /// and assigning the display colormap when running at 8bpp (`XPIXELSIZE == 1`).
    pub fn new(mut display: D) -> VlcResult<Self> {
        let root = display.default_root_window();
        let attr = XSetWindowAttributes {
            // Bypass the window manager
            override_redirect: true,
        };

        // Create the window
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

        // Set the colormap for 8bpp mode
        if display.pixel_size() == PIXEL_SIZE_8BPP {
            let cmap = display.colormap();
            if let Err(err) = display.set_window_colormap(wnd, cmap) {
                let _ = display.destroy_window(wnd);
                return Err(err);
            }
        }

        Ok(Self { display, wnd })
    }

    /// Return the underlying X11 `Window` ID (`m_wnd`).
    pub const fn window(&self) -> Window {
        self.wnd
    }

    /// Borrow the display backend.
    pub const fn display(&self) -> &D {
        &self.display
    }

    /// Mutably borrow the display backend.
    pub fn display_mut(&mut self) -> &mut D {
        &mut self.display
    }

    /// Show the tooltip at `(left, top)` displaying `text` (`X11Tooltip::show`).
    pub fn show(&mut self, left: i32, top: i32, text: &dyn OsGraphics) -> VlcResult<()> {
        let src = text.drawable();
        let width_i32 = text.width();
        let height_i32 = text.height();
        if width_i32 <= 0 || height_i32 <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "tooltip graphics dimensions must be positive (got {width_i32}x{height_i32})"
            )));
        }
        let width = width_i32 as u32;
        let height = height_i32 as u32;

        self.display
            .move_resize_window(self.wnd, left, top, width, height)?;
        // Show the window
        self.display.map_raised(self.wnd)?;
        // Move it again if the window manager forgets the position
        self.display.move_window(self.wnd, left, top)?;
        let gc = self.display.gc();
        self.display
            .copy_area(src, self.wnd, gc, 0, 0, width, height, 0, 0)
    }

    /// Hide the tooltip by unmapping its X11 window (`X11Tooltip::hide`).
    pub fn hide(&mut self) -> VlcResult<()> {
        self.display.unmap_window(self.wnd)
    }
}

impl<D: X11TooltipBackend> OsTooltip for X11Tooltip<D> {
    fn show(&mut self, left: i32, top: i32, text: &dyn OsGraphics) -> VlcResult<()> {
        X11Tooltip::show(self, left, top, text)
    }

    fn hide(&mut self) -> VlcResult<()> {
        X11Tooltip::hide(self)
    }
}

impl<D: X11TooltipBackend> Drop for X11Tooltip<D> {
    fn drop(&mut self) {
        let _ = self.display.destroy_window(self.wnd);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_creates_override_redirect_window_and_destroys_on_drop() {
        let display = Arc::new(Mutex::new(InMemoryX11TooltipDisplay::new(1, 4, 77, 99)));
        let wnd;
        {
            let tooltip = X11Tooltip::new(Arc::clone(&display)).expect("tooltip creation");
            wnd = tooltip.window();

            let guard = display.lock().unwrap();
            assert_eq!(guard.live_window_count(), 1);
            let state = guard.window_state(wnd).expect("window exists");
            assert_eq!(state.parent, 1);
            assert_eq!((state.x, state.y, state.width, state.height), (0, 0, 1, 1));
            assert_eq!(state.border_width, 0);
            assert_eq!(state.depth, 0);
            assert_eq!(state.class, INPUT_OUTPUT);
            assert_eq!(state.visual, COPY_FROM_PARENT);
            assert!(state.override_redirect);
            assert_eq!(state.colormap, None);
            assert!(!state.mapped);
        }

        let guard = display.lock().unwrap();
        assert_eq!(guard.live_window_count(), 0);
        assert!(matches!(
            guard.calls(),
            [
                X11TooltipCall::CreateWindow {
                    override_redirect: true,
                    ..
                },
                X11TooltipCall::DestroyWindow { .. }
            ]
        ));
    }

    #[test]
    fn constructor_sets_colormap_in_8bpp_mode() {
        let display = Arc::new(Mutex::new(InMemoryX11TooltipDisplay::new(
            1,
            PIXEL_SIZE_8BPP,
            12,
            0x42,
        )));
        let tooltip = X11Tooltip::new(Arc::clone(&display)).expect("8bpp tooltip creation");
        let wnd = tooltip.window();

        let guard = display.lock().unwrap();
        let state = guard.window_state(wnd).expect("window exists");
        assert_eq!(state.colormap, Some(0x42));
        assert_eq!(
            guard.calls(),
            &[
                X11TooltipCall::CreateWindow {
                    window: wnd,
                    parent: 1,
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                    border_width: 0,
                    depth: 0,
                    class: INPUT_OUTPUT,
                    visual: COPY_FROM_PARENT,
                    valuemask: CW_OVERRIDE_REDIRECT,
                    override_redirect: true,
                },
                X11TooltipCall::SetWindowColormap {
                    window: wnd,
                    colormap: 0x42,
                },
            ]
        );
    }

    #[test]
    fn show_and_hide_follow_exact_x11_call_order() {
        let display = Arc::new(Mutex::new(InMemoryX11TooltipDisplay::new(1, 4, 55, 88)));
        let mut tooltip = X11Tooltip::new(Arc::clone(&display)).expect("tooltip creation");
        let wnd = tooltip.window();
        let text = X11Graphics::new(9001, 180, 28);

        OsTooltip::show(&mut tooltip, 120, 240, &text).expect("show tooltip");
        {
            let guard = display.lock().unwrap();
            let state = guard.window_state(wnd).expect("window exists");
            assert!(state.mapped);
            assert_eq!(state.raised_count, 1);
            assert_eq!(
                (state.x, state.y, state.width, state.height),
                (120, 240, 180, 28)
            );
            assert_eq!(
                state.last_copy,
                Some(CopiedArea {
                    src: 9001,
                    gc: 55,
                    src_x: 0,
                    src_y: 0,
                    width: 180,
                    height: 28,
                    dest_x: 0,
                    dest_y: 0,
                })
            );
            assert_eq!(
                &guard.calls()[1..],
                &[
                    X11TooltipCall::MoveResizeWindow {
                        window: wnd,
                        x: 120,
                        y: 240,
                        width: 180,
                        height: 28,
                    },
                    X11TooltipCall::MapRaised { window: wnd },
                    X11TooltipCall::MoveWindow {
                        window: wnd,
                        x: 120,
                        y: 240,
                    },
                    X11TooltipCall::CopyArea {
                        src: 9001,
                        dest: wnd,
                        gc: 55,
                        src_x: 0,
                        src_y: 0,
                        width: 180,
                        height: 28,
                        dest_x: 0,
                        dest_y: 0,
                    },
                ]
            );
        }

        OsTooltip::hide(&mut tooltip).expect("hide tooltip");
        let guard = display.lock().unwrap();
        let state = guard.window_state(wnd).expect("window exists");
        assert!(!state.mapped);
        assert_eq!(
            guard.calls().last(),
            Some(&X11TooltipCall::UnmapWindow { window: wnd })
        );
    }

    #[test]
    fn show_rejects_non_positive_dimensions() {
        let display = Arc::new(Mutex::new(InMemoryX11TooltipDisplay::default()));
        let mut tooltip = X11Tooltip::new(Arc::clone(&display)).expect("tooltip creation");
        let wnd = tooltip.window();

        let zero_width = X11Graphics::new(100, 0, 20);
        let err = tooltip
            .show(10, 20, &zero_width)
            .expect_err("zero width should fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let negative_height = X11Graphics::new(101, 50, -4);
        let err = tooltip
            .show(10, 20, &negative_height)
            .expect_err("negative height should fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let guard = display.lock().unwrap();
        let state = guard.window_state(wnd).expect("window exists");
        assert!(!state.mapped);
        assert_eq!(guard.calls().len(), 1);
    }
}
