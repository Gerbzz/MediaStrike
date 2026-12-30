//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/drawable.c`.
//!
//! Legacy monolithic LibVLC video window provider for embedding video into a
//! pre-existing Win32 `HWND` (`drawable-hwnd`), tracking busy `HWND`s globally
//! so multiple video tracks do not overlap on the same drawable, subclassing
//! `GWLP_WNDPROC` to intercept `WM_SIZE`, and forwarding client-rect updates
//! through an asynchronous resize compressor.
//!
//! Upstream provenance: `modules/video_output/win32/drawable.c` (~214 LOC),
//! Copyright (C) 2009 Rémi Denis-Courmont, licensed under LGPL-2.1-or-later
//! (and compatible with GPL-2.0-or-later).

use std::collections::HashMap;
use std::fmt;
use std::sync::Mutex;

use crate::prelude::*;

/// Module short name (`set_shortname("Drawable")`).
pub const MODULE_SHORTNAME: &str = "Drawable";
/// Module description (`set_description("Embedded window video")`).
pub const MODULE_DESCRIPTION: &str = "Embedded window video";
/// Module capability (`set_capability("vout window", 70)`).
pub const MODULE_CAPABILITY: &str = "vout window";
/// Module capability priority score.
pub const MODULE_SCORE: i32 = 70;
/// Module shortcut (`add_shortcut("embed-hwnd")`).
pub const MODULE_SHORTCUT: &str = "embed-hwnd";

/// Variable name for the target Win32 window handle (`add_integer("drawable-hwnd", 0, ...)`).
pub const VAR_DRAWABLE_HWND: &str = "drawable-hwnd";
/// Option label (`HWND_TEXT`).
pub const HWND_TEXT: &str = "Window handle (HWND)";
/// Option long help text (`HWND_LONGTEXT`).
pub const HWND_LONGTEXT: &str = "Video will be embedded in this pre-existing window. \
If zero, a new window will be created.";

/// Window property name used to attach `DrawableSys` metadata (`EMBED_HWND_CLASS`).
pub const EMBED_HWND_CLASS: &str = "VLC embedded HWND";

/// Win32 `WM_SIZE` message identifier.
pub const WM_SIZE: u32 = 0x0005;
/// Win32 `GWLP_WNDPROC` window-long index (`-4`).
pub const GWLP_WNDPROC: i32 = -4;

/// Sentinel window procedure identifier representing `WinVoutEventProc`.
pub const WIN_VOUT_EVENT_PROC_TOKEN: isize = -0x564C_4301;

/// Module descriptor mirroring `vlc_module_begin()` in `drawable.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawableModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
    pub option_name: &'static str,
    pub option_default: i64,
    pub option_text: &'static str,
    pub option_longtext: &'static str,
    pub option_volatile: bool,
}

impl Default for DrawableModuleDescriptor {
    fn default() -> Self {
        Self {
            shortname: MODULE_SHORTNAME,
            description: MODULE_DESCRIPTION,
            capability: MODULE_CAPABILITY,
            score: MODULE_SCORE,
            shortcut: MODULE_SHORTCUT,
            option_name: VAR_DRAWABLE_HWND,
            option_default: 0,
            option_text: HWND_TEXT,
            option_longtext: HWND_LONGTEXT,
            option_volatile: true,
        }
    }
}

/// Opaque Win32 `HWND` handle representation in safe Rust.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct Hwnd(pub usize);

impl Hwnd {
    /// Null window handle (`(HWND)0`).
    pub const NULL: Self = Self(0);

    /// Returns `true` if this handle is zero/null.
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

impl fmt::Debug for Hwnd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Hwnd(0x{:x})", self.0)
    }
}

impl fmt::Display for Hwnd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:x}", self.0)
    }
}

/// Win32 `RECT` structure (`left`, `top`, `right`, `bottom`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    /// Creates a new `Rect` from edge coordinates.
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }
}

/// Computes rectangle width (`RECTWidth(r)` = `(LONG)((r).right - (r).left)`).
pub const fn rect_width(r: Rect) -> i32 {
    r.right.saturating_sub(r.left)
}

/// Computes rectangle height (`RECTHeight(r)` = `(LONG)((r).bottom - (r).top)`).
pub const fn rect_height(r: Rect) -> i32 {
    r.bottom.saturating_sub(r.top)
}

/// Window type enumeration (`enum vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    #[default]
    None,
    Hwnd,
}

/// Asynchronous resize compressor state mirroring `vlc_wasync_resize_compressor_t`
/// from `modules/video_output/wasync_resize_compressor.h`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WasyncResizeCompressor {
    pub requested_width: u32,
    pub requested_height: u32,
    pub current_width: u32,
    pub current_height: u32,
    pub resizing: bool,
    pub armed: bool,
    pub initialized: bool,
}

impl WasyncResizeCompressor {
    /// Initializes the resize compressor (`vlc_wasync_resize_compressor_init`).
    pub fn init(&mut self) -> VlcResult<()> {
        self.requested_width = 0;
        self.requested_height = 0;
        self.current_width = 0;
        self.current_height = 0;
        self.resizing = false;
        self.armed = false;
        self.initialized = true;
        Ok(())
    }

    /// Destroys the resize compressor (`vlc_wasync_resize_compressor_destroy`).
    pub fn destroy(&mut self) {
        self.armed = false;
        self.resizing = false;
        self.initialized = false;
    }

    /// Disarms pending timer delivery (`vlc_wasync_resize_compressor_dropOrWait`).
    pub fn drop_or_wait(&mut self) {
        self.armed = false;
    }

    /// Queues a new target size (`vlc_wasync_resize_compressor_reportSize`).
    pub fn report_size(&mut self, width: u32, height: u32) {
        self.requested_width = width;
        self.requested_height = height;
        if !self.resizing {
            self.armed = true;
            self.resizing = true;
        }
    }

    /// Flushes compressed resize requests (`wasync_resize_compressor_callback`),
    /// emitting deduplicated `(width, height)` pairs to `sink`.
    pub fn flush_pending<F>(&mut self, mut sink: F)
    where
        F: FnMut(u32, u32),
    {
        self.armed = false;
        while self.requested_width != self.current_width
            || self.requested_height != self.current_height
        {
            let w = self.requested_width;
            let h = self.requested_height;
            sink(w, h);
            self.current_width = w;
            self.current_height = h;
        }
        self.resizing = false;
    }
}

/// Thread-safe registry of currently busy drawables (`serializer` + `used` list in `drawable.c`).
#[derive(Debug, Default)]
pub struct DrawableRegistry {
    used: Mutex<Vec<Hwnd>>,
}

impl DrawableRegistry {
    /// Creates an empty `DrawableRegistry`.
    pub const fn new() -> Self {
        Self {
            used: Mutex::new(Vec::new()),
        }
    }

    /// Attempts to reserve `val` if not already in `used`.
    ///
    /// Mirrors the `vlc_mutex_lock(&serializer)` check-and-append sequence in `Open`.
    pub fn acquire(&self, val: Hwnd) -> VlcResult<()> {
        if val.is_null() {
            return Err(VlcError::Generic("drawable-hwnd is zero".to_owned()));
        }
        let mut guard = self.used.lock().unwrap_or_else(|e| e.into_inner());
        if guard.contains(&val) {
            return Err(VlcError::Generic(format!("HWND {val} is busy")));
        }
        guard.push(val);
        Ok(())
    }

    /// Removes `val` from `used` (`RemoveDrawable`).
    ///
    /// Returns `true` if `val` was present and removed, preserving the relative
    /// order of remaining entries (or clearing completely when the last entry is removed).
    pub fn release(&self, val: Hwnd) -> bool {
        let mut guard = self.used.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(pos) = guard.iter().position(|&h| h == val) {
            guard.remove(pos);
            true
        } else {
            false
        }
    }

    /// Returns a snapshot of currently busy drawables.
    pub fn snapshot(&self) -> Vec<Hwnd> {
        self.used.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// Global serializer registry matching `static vlc_mutex_t serializer` / `static HWND *used`.
static GLOBAL_DRAWABLES: DrawableRegistry = DrawableRegistry::new();

/// Removes a drawable from the global busy list (`RemoveDrawable`).
pub fn remove_drawable(val: Hwnd) -> bool {
    GLOBAL_DRAWABLES.release(val)
}

/// Safe abstraction over the Win32 API calls used by `drawable.c`.
pub trait Win32WindowHost {
    /// Reads the client area rectangle (`GetClientRect`).
    fn get_client_rect(&self, hwnd: Hwnd) -> Rect;
    /// Reads a window-long pointer value (`GetWindowLongPtr`).
    fn get_window_long_ptr(&self, hwnd: Hwnd, index: i32) -> isize;
    /// Writes a window-long pointer value (`SetWindowLongPtr`), returning the previous value.
    fn set_window_long_ptr(&mut self, hwnd: Hwnd, index: i32, new_value: isize) -> isize;
    /// Attaches a named property token (`SetProp`).
    fn set_prop(&mut self, hwnd: Hwnd, name: &str, data: usize) -> bool;
    /// Retrieves a named property token (`GetProp`).
    fn get_prop(&self, hwnd: Hwnd, name: &str) -> Option<usize>;
    /// Removes a named property token (`RemoveProp`).
    fn remove_prop(&mut self, hwnd: Hwnd, name: &str) -> Option<usize>;
    /// Invokes the previous window procedure (`CallWindowProc`).
    fn call_window_proc(
        &mut self,
        prev_proc: isize,
        hwnd: Hwnd,
        message: u32,
        w_param: usize,
        l_param: isize,
    ) -> isize;
}

/// Pure-Rust in-memory simulation of Win32 window state for deterministic execution and tests.
#[derive(Debug, Clone, Default)]
pub struct SimulatedWin32Host {
    windows: HashMap<Hwnd, SimulatedWindowState>,
    /// Log of `(prev_proc, hwnd, message, w_param, l_param)` forwarded to `CallWindowProc`.
    pub forwarded_calls: Vec<(isize, Hwnd, u32, usize, isize)>,
    /// Return value returned by `call_window_proc`.
    pub default_proc_result: isize,
}

#[derive(Debug, Clone, Default)]
struct SimulatedWindowState {
    client_rect: Rect,
    window_longs: HashMap<i32, isize>,
    props: HashMap<String, usize>,
}

impl SimulatedWin32Host {
    /// Creates an empty simulated Win32 host.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers or updates a simulated window's client rectangle and initial `GWLP_WNDPROC`.
    pub fn insert_window(&mut self, hwnd: Hwnd, client_rect: Rect, initial_wndproc: isize) {
        let mut window_longs = HashMap::new();
        window_longs.insert(GWLP_WNDPROC, initial_wndproc);
        self.windows.insert(
            hwnd,
            SimulatedWindowState {
                client_rect,
                window_longs,
                props: HashMap::new(),
            },
        );
    }

    /// Updates the client rectangle of a registered simulated window.
    pub fn set_client_rect(&mut self, hwnd: Hwnd, client_rect: Rect) {
        if let Some(win) = self.windows.get_mut(&hwnd) {
            win.client_rect = client_rect;
        }
    }
}

impl Win32WindowHost for SimulatedWin32Host {
    fn get_client_rect(&self, hwnd: Hwnd) -> Rect {
        self.windows
            .get(&hwnd)
            .map(|w| w.client_rect)
            .unwrap_or_default()
    }

    fn get_window_long_ptr(&self, hwnd: Hwnd, index: i32) -> isize {
        self.windows
            .get(&hwnd)
            .and_then(|w| w.window_longs.get(&index).copied())
            .unwrap_or(0)
    }

    fn set_window_long_ptr(&mut self, hwnd: Hwnd, index: i32, new_value: isize) -> isize {
        let win = self.windows.entry(hwnd).or_default();
        win.window_longs.insert(index, new_value).unwrap_or(0)
    }

    fn set_prop(&mut self, hwnd: Hwnd, name: &str, data: usize) -> bool {
        let win = self.windows.entry(hwnd).or_default();
        win.props.insert(name.to_owned(), data);
        true
    }

    fn get_prop(&self, hwnd: Hwnd, name: &str) -> Option<usize> {
        self.windows
            .get(&hwnd)
            .and_then(|w| w.props.get(name).copied())
    }

    fn remove_prop(&mut self, hwnd: Hwnd, name: &str) -> Option<usize> {
        self.windows
            .get_mut(&hwnd)
            .and_then(|w| w.props.remove(name))
    }

    fn call_window_proc(
        &mut self,
        prev_proc: isize,
        hwnd: Hwnd,
        message: u32,
        w_param: usize,
        l_param: isize,
    ) -> isize {
        self.forwarded_calls
            .push((prev_proc, hwnd, message, w_param, l_param));
        self.default_proc_result
    }
}

/// Private state for an embedded HWND window (`struct drawable_sys`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawableSys {
    pub embed_hwnd: Hwnd,
    pub rect_parent: Rect,
    pub prev_proc: isize,
    pub compressor: WasyncResizeCompressor,
}

/// Pure-Rust representation of `vlc_window_t` for the `drawable` provider.
#[derive(Debug, Clone, Default)]
pub struct VlcWindow {
    pub vars: HashMap<String, VlcValue>,
    pub window_type: VlcWindowType,
    pub handle_hwnd: Hwnd,
    pub sys: Option<DrawableSys>,
    pub reported_sizes: Vec<(u32, u32)>,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
    pub open: bool,
}

impl VlcWindow {
    /// Creates a new `VlcWindow` with optional `"drawable-hwnd"` variable.
    pub fn new(drawable_hwnd: i64) -> Self {
        let mut vars = HashMap::new();
        vars.insert(VAR_DRAWABLE_HWND.to_owned(), VlcValue::Int(drawable_hwnd));
        Self {
            vars,
            ..Self::default()
        }
    }

    /// Reads an integer variable (`var_InheritInteger`), returning `0` if absent or non-int.
    pub fn var_inherit_integer(&self, name: &str) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => *v,
            _ => 0,
        }
    }

    /// Flushes any compressed pending resize notifications into `self.reported_sizes`.
    pub fn flush_resize_events(&mut self) {
        if let Some(sys) = self.sys.as_mut() {
            let reported = &mut self.reported_sizes;
            sys.compressor.flush_pending(|w, h| reported.push((w, h)));
        }
    }
}

/// Subclassed window procedure mirroring `WinVoutEventProc`.
///
/// Looks up `EMBED_HWND_CLASS` property (verifying attachment), chains to `prev_proc`
/// via `CallWindowProc`, and on `WM_SIZE` checks whether `RECTWidth` or `RECTHeight`
/// of `GetClientRect` changed compared to `sys.rect_parent`, reporting the new size
/// to `sys.compressor` when changed.
pub fn win_vout_event_proc<H: Win32WindowHost>(
    wnd: &mut VlcWindow,
    host: &mut H,
    hwnd: Hwnd,
    message: u32,
    w_param: usize,
    l_param: isize,
) -> isize {
    let prop_token = host.get_prop(hwnd, EMBED_HWND_CLASS);
    let Some(sys) = wnd.sys.as_mut() else {
        return 0;
    };
    if prop_token != Some(sys.embed_hwnd.0) {
        return host.call_window_proc(sys.prev_proc, hwnd, message, w_param, l_param);
    }

    let res = host.call_window_proc(sys.prev_proc, hwnd, message, w_param, l_param);
    if message == WM_SIZE {
        let client_rect = host.get_client_rect(hwnd);
        if rect_width(sys.rect_parent) != rect_width(client_rect)
            || rect_height(sys.rect_parent) != rect_height(client_rect)
        {
            sys.rect_parent = client_rect;
            let width = rect_width(sys.rect_parent).max(0) as u32;
            let height = rect_height(sys.rect_parent).max(0) as u32;
            sys.compressor.report_size(width, height);
        }
    }
    res
}

/// Opens the drawable window provider against the global busy-HWND registry (`Open`).
pub fn open_drawable<H: Win32WindowHost>(wnd: &mut VlcWindow, host: &mut H) -> VlcResult<()> {
    open_drawable_with_registry(wnd, host, &GLOBAL_DRAWABLES)
}

/// Opens the drawable window provider against a specific `DrawableRegistry` (`Open`).
pub fn open_drawable_with_registry<H: Win32WindowHost>(
    wnd: &mut VlcWindow,
    host: &mut H,
    registry: &DrawableRegistry,
) -> VlcResult<()> {
    let drawable = wnd.var_inherit_integer(VAR_DRAWABLE_HWND) as usize;
    if drawable == 0 {
        return Err(VlcError::Generic("drawable-hwnd is zero".to_owned()));
    }
    let val = Hwnd(drawable);

    if let Err(err) = registry.acquire(val) {
        wnd.warnings.push(format!("HWND {val} is busy"));
        return Err(err);
    }

    let mut compressor = WasyncResizeCompressor::default();
    if let Err(err) = compressor.init() {
        wnd.errors
            .push("Failed to init async resize compressor".to_owned());
        registry.release(val);
        return Err(err);
    }

    let rect_parent = host.get_client_rect(val);
    let init_w = rect_width(rect_parent).max(0) as u32;
    let init_h = rect_height(rect_parent).max(0) as u32;
    compressor.report_size(init_w, init_h);

    let prev_proc = host.get_window_long_ptr(val, GWLP_WNDPROC);
    host.set_prop(val, EMBED_HWND_CLASS, val.0);
    host.set_window_long_ptr(val, GWLP_WNDPROC, WIN_VOUT_EVENT_PROC_TOKEN);

    wnd.window_type = VlcWindowType::Hwnd;
    wnd.handle_hwnd = val;
    wnd.sys = Some(DrawableSys {
        embed_hwnd: val,
        rect_parent,
        prev_proc,
        compressor,
    });
    wnd.open = true;
    Ok(())
}

/// Closes and detaches the drawable window provider against the global registry (`Close`).
pub fn close_drawable<H: Win32WindowHost>(wnd: &mut VlcWindow, host: &mut H) {
    close_drawable_with_registry(wnd, host, &GLOBAL_DRAWABLES);
}

/// Closes and detaches the drawable window provider against a specific `DrawableRegistry` (`Close`).
pub fn close_drawable_with_registry<H: Win32WindowHost>(
    wnd: &mut VlcWindow,
    host: &mut H,
    registry: &DrawableRegistry,
) {
    let Some(mut sys) = wnd.sys.take() else {
        return;
    };

    // Do not use our callback anymore.
    host.set_window_long_ptr(sys.embed_hwnd, GWLP_WNDPROC, sys.prev_proc);
    host.remove_prop(sys.embed_hwnd, EMBED_HWND_CLASS);

    sys.compressor.destroy();
    registry.release(sys.embed_hwnd);

    wnd.open = false;
    wnd.handle_hwnd = Hwnd::NULL;
    wnd.window_type = VlcWindowType::None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptor_and_rect_helpers_match_upstream() {
        let desc = DrawableModuleDescriptor::default();
        assert_eq!(desc.shortname, "Drawable");
        assert_eq!(desc.capability, "vout window");
        assert_eq!(desc.score, 70);
        assert_eq!(desc.shortcut, "embed-hwnd");
        assert_eq!(desc.option_name, "drawable-hwnd");
        assert_eq!(desc.option_default, 0);
        assert!(desc.option_volatile);

        let rect = Rect::new(10, 20, 1290, 740);
        assert_eq!(rect_width(rect), 1280);
        assert_eq!(rect_height(rect), 720);
    }

    #[test]
    fn open_rejects_zero_and_busy_hwnd_and_allows_reacquire_after_close() {
        let registry = DrawableRegistry::new();
        let mut host = SimulatedWin32Host::new();

        let mut zero_wnd = VlcWindow::new(0);
        assert!(open_drawable_with_registry(&mut zero_wnd, &mut host, &registry).is_err());

        let hwnd = Hwnd(0x0012_3456);
        host.insert_window(hwnd, Rect::new(0, 0, 640, 480), 0x1111);

        let mut wnd1 = VlcWindow::new(hwnd.0 as i64);
        open_drawable_with_registry(&mut wnd1, &mut host, &registry).unwrap();
        assert_eq!(wnd1.window_type, VlcWindowType::Hwnd);
        assert_eq!(wnd1.handle_hwnd, hwnd);
        assert_eq!(
            host.get_window_long_ptr(hwnd, GWLP_WNDPROC),
            WIN_VOUT_EVENT_PROC_TOKEN
        );
        assert_eq!(host.get_prop(hwnd, EMBED_HWND_CLASS), Some(hwnd.0));

        // Second window targeting the same HWND must be rejected as busy.
        let mut wnd2 = VlcWindow::new(hwnd.0 as i64);
        let busy_err = open_drawable_with_registry(&mut wnd2, &mut host, &registry).unwrap_err();
        assert!(matches!(busy_err, VlcError::Generic(_)));
        assert_eq!(wnd2.warnings.len(), 1);
        assert!(wnd2.warnings[0].contains("is busy"));

        // Closing restores previous WNDPROC, removes property, and releases the HWND.
        close_drawable_with_registry(&mut wnd1, &mut host, &registry);
        assert!(!wnd1.open);
        assert_eq!(host.get_window_long_ptr(hwnd, GWLP_WNDPROC), 0x1111);
        assert_eq!(host.get_prop(hwnd, EMBED_HWND_CLASS), None);
        assert!(registry.snapshot().is_empty());

        // Now wnd2 can open the released HWND cleanly.
        open_drawable_with_registry(&mut wnd2, &mut host, &registry).unwrap();
        close_drawable_with_registry(&mut wnd2, &mut host, &registry);
    }

    #[test]
    fn wm_size_forwards_wndproc_and_compresses_only_changed_dimensions() {
        let registry = DrawableRegistry::new();
        let mut host = SimulatedWin32Host::new();
        host.default_proc_result = 42;

        let hwnd = Hwnd(0x00AA_BBCC);
        host.insert_window(hwnd, Rect::new(0, 0, 800, 600), 0x2222);

        let mut wnd = VlcWindow::new(hwnd.0 as i64);
        open_drawable_with_registry(&mut wnd, &mut host, &registry).unwrap();
        wnd.flush_resize_events();
        assert_eq!(wnd.reported_sizes, vec![(800, 600)]);

        // Same size (just shifted origin) should not trigger another resize report.
        host.set_client_rect(hwnd, Rect::new(10, 10, 810, 610));
        let res = win_vout_event_proc(&mut wnd, &mut host, hwnd, WM_SIZE, 0, 0);
        assert_eq!(res, 42);
        wnd.flush_resize_events();
        assert_eq!(wnd.reported_sizes, vec![(800, 600)]);

        // Multiple rapid resizes before flush compress to the latest requested size.
        host.set_client_rect(hwnd, Rect::new(0, 0, 1024, 768));
        win_vout_event_proc(&mut wnd, &mut host, hwnd, WM_SIZE, 0, 0);
        host.set_client_rect(hwnd, Rect::new(0, 0, 1920, 1080));
        win_vout_event_proc(&mut wnd, &mut host, hwnd, WM_SIZE, 0, 0);

        wnd.flush_resize_events();
        assert_eq!(wnd.reported_sizes, vec![(800, 600), (1920, 1080)]);
        assert_eq!(host.forwarded_calls.len(), 3);
        assert_eq!(host.forwarded_calls[0].0, 0x2222);

        close_drawable_with_registry(&mut wnd, &mut host, &registry);
    }
}
