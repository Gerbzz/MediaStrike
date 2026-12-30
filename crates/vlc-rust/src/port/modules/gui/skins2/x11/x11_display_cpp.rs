//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/x11/x11_display.cpp`
//! (and corresponding declarations from `modules/gui/skins2/x11/x11_display.hpp`).
//!
//! Upstream copyright and license provenance:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   compatible with `LGPL-2.1-or-later` / `GPL-2.0-or-later` MediaStrike VLC port.
//!
//! Encapsulates an X11 display connection, visual selection (8-bit `DirectColor`
//! with reverse-indexed 255-entry palette, or 15/16/24/32-bit `TrueColor`),
//! color mask bit-shift computation, pixel packing/blending across 8/16/32 bpp
//! MSB/LSB layouts, EWMH capability probing, and dummy taskbar parent window
//! lifecycle management.

use crate::prelude::*;
use std::collections::HashMap;

/// Sentinel for an unset X11 `Atom` or `Window` (`None` in Xlib).
pub const X11_NONE: u64 = 0;

/// Predefined X11 atom identifier `XA_ATOM`.
pub const XA_ATOM: Atom = 4;

/// Xlib `PropModeReplace` constant.
pub const PROP_MODE_REPLACE: u8 = 0;

/// Xlib `StructureNotifyMask` event mask bit.
pub const STRUCTURE_NOTIFY_MASK: u64 = 1 << 17;

/// XShape `ShapeBounding` kind.
pub const SHAPE_BOUNDING: i32 = 0;

/// XShape `ShapeSet` operation.
pub const SHAPE_SET: i32 = 0;

/// Motif WM hints flag for `decorations` (`MWM_HINTS_DECORATIONS`).
pub const MWM_HINTS_DECORATIONS: u64 = 1 << 1;

/// XWMHints flag for `icon_pixmap` (`IconPixmapHint`).
pub const ICON_PIXMAP_HINT: u64 = 1 << 2;

/// XWMHints flag for `icon_mask` (`IconMaskHint`).
pub const ICON_MASK_HINT: u64 = 1 << 5;

/// XColor component flags (`DoRed | DoGreen | DoBlue`).
pub const DO_RED: u8 = 1 << 0;
pub const DO_GREEN: u8 = 1 << 1;
pub const DO_BLUE: u8 = 1 << 2;

/// Maximum number of palette entries initialized in 8-bit `DirectColor` mode
/// (index 255 is reserved for black on X11).
pub const DIRECT_COLOR_PALETTE_LEN: usize = 255;

/// Maximum length passed to `XGetWindowProperty` when querying `_NET_SUPPORTED`.
pub const EWMH_MAX_PROPERTY_LEN: u64 = 16_384;

/// Default window title set on the skins2 main parent window.
pub const MAIN_WINDOW_TITLE: &str = "VLC Media Player";

/// Default `WM_CLASS` resource name (`res_name`).
pub const WM_CLASS_RES_NAME: &str = "vlc";

/// Default `WM_CLASS` resource class (`res_class`).
pub const WM_CLASS_RES_CLASS: &str = "Vlc";

/// Default icon XPM resource identifier (`share/icons/32x32/vlc.xpm`).
pub const VLC_ICON_XPM_ID: &str = "vlc.xpm";

/// X11 `Atom` handle.
pub type Atom = u64;

/// X11 `Window` handle.
pub type Window = u64;

/// X11 `Colormap` handle.
pub type Colormap = u64;

/// X11 `Pixmap` handle.
pub type Pixmap = u64;

/// X11 `GC` (graphics context) handle.
pub type Gc = u64;

/// X11 `Region` handle.
pub type Region = u64;

/// X11 `VisualID` handle.
pub type VisualId = u64;

/// X11 image byte order (`ImageByteOrder`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ByteOrder {
    #[default]
    LsbFirst,
    MsbFirst,
}

/// X11 visual class (`XVisualInfo::c_class`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VisualClass {
    StaticGray,
    GrayScale,
    StaticColor,
    PseudoColor,
    #[default]
    TrueColor,
    DirectColor,
}

/// Visual metadata returned by `XGetVisualInfo`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XVisualInfo {
    pub visual_id: VisualId,
    pub screen: i32,
    pub depth: u8,
    pub class: VisualClass,
    pub red_mask: u32,
    pub green_mask: u32,
    pub blue_mask: u32,
    pub colormap_size: i32,
    pub bits_per_rgb: i32,
}

impl Default for XVisualInfo {
    fn default() -> Self {
        Self {
            visual_id: 1,
            screen: 0,
            depth: 24,
            class: VisualClass::TrueColor,
            red_mask: 0x00FF_0000,
            green_mask: 0x0000_FF00,
            blue_mask: 0x0000_00FF,
            colormap_size: 256,
            bits_per_rgb: 8,
        }
    }
}

/// X11 colormap entry (`XColor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct XColor {
    pub pixel: u32,
    pub red: u16,
    pub green: u16,
    pub blue: u16,
    pub flags: u8,
    pub pad: u8,
}

/// Graphics context initialization values (`XGCValues`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct XGcValues {
    pub graphics_exposures: bool,
}

/// Window `WM_CLASS` hint (`XClassHint`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XClassHint {
    pub res_name: String,
    pub res_class: String,
}

/// Window manager hints (`XWMHints`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct XWmHints {
    pub flags: u64,
    pub icon_pixmap: Pixmap,
    pub icon_mask: Pixmap,
}

/// Motif window manager hints property payload (`_MOTIF_WM_HINTS`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MotifWmHints {
    pub flags: u64,
    pub functions: u64,
    pub decorations: u64,
    pub input_mode: i64,
    pub status: u64,
}

/// X11 window property payload stored via `XChangeProperty`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PropertyData {
    Atoms(Vec<Atom>),
    MotifHints(MotifWmHints),
    Raw32(Vec<u32>),
}

/// Bit shifts derived from RGB color channel masks.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ColorShifts {
    pub red_left: u8,
    pub red_right: u8,
    pub green_left: u8,
    pub green_right: u8,
    pub blue_left: u8,
    pub blue_right: u8,
}

impl ColorShifts {
    /// Compute `(left_shift, right_shift)` from an X11 channel bit mask,
    /// matching `X11Display::getShifts`.
    pub fn shifts_from_mask(mut mask: u32) -> (u8, u8) {
        let mut left_shift: i32 = 0;
        while left_shift < 32 && (mask & 1) == 0 {
            mask >>= 1;
            left_shift += 1;
        }
        let mut right_shift: i32 = 8;
        while (mask & 1) != 0 {
            mask >>= 1;
            right_shift -= 1;
        }
        if right_shift < 0 {
            left_shift -= right_shift;
            right_shift = 0;
        }
        (left_shift as u8, right_shift as u8)
    }

    /// Derive RGB shift pairs from an `XVisualInfo`.
    pub fn from_visual(visual: &XVisualInfo) -> Self {
        let (red_left, red_right) = Self::shifts_from_mask(visual.red_mask);
        let (green_left, green_right) = Self::shifts_from_mask(visual.green_mask);
        let (blue_left, blue_right) = Self::shifts_from_mask(visual.blue_mask);
        Self {
            red_left,
            red_right,
            green_left,
            green_right,
            blue_left,
            blue_right,
        }
    }
}

/// Active pixel packing/blending strategy selected from depth & byte order.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PixelFormatImpl {
    Bpp8,
    Bpp16Msb,
    Bpp16Lsb,
    Bpp32Msb,
    Bpp32Lsb,
}

impl PixelFormatImpl {
    /// Number of bytes per pixel for this format (`m_pixelSize`).
    pub const fn pixel_size(self) -> usize {
        match self {
            Self::Bpp8 => 1,
            Self::Bpp16Msb | Self::Bpp16Lsb => 2,
            Self::Bpp32Msb | Self::Bpp32Lsb => 4,
        }
    }
}

/// Function signature matching `X11Display::MakePixelFunc_t`.
pub type MakePixelFn = fn(&X11Display, &mut [u8], u8, u8, u8, u8);

/// EWMH atoms discovered on the X11 root window during `testEWMH()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EwmhAtoms {
    pub net_wm_supported: Atom,
    pub net_wm_window_type: Atom,
    pub net_wm_window_type_normal: Atom,
    pub net_wm_window_type_utility: Atom,
    pub net_wm_state: Atom,
    pub net_wm_state_above: Atom,
    pub net_wm_state_fullscreen: Atom,
    pub net_wm_stays_on_top: Atom,
    pub net_wm_window_opacity: Atom,
    pub net_wm_pid: Atom,
    pub net_workarea: Atom,
}

/// Severity of diagnostic log entries emitted by `X11Display`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    Debug,
    Error,
}

/// Diagnostic message matching upstream `msg_Dbg` / `msg_Err` calls.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DisplayLogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Trait abstracting Xlib / XShape / Xpm calls for pure-Rust `X11Display`.
pub trait X11Backend {
    fn open_display(&mut self) -> bool;
    fn close_display(&mut self);
    fn shape_query_extension(&mut self) -> Option<(i32, i32)>;
    fn default_screen(&self) -> i32;
    fn default_depth(&self, screen: i32) -> u8;
    fn image_byte_order(&self) -> ByteOrder;
    fn default_root_window(&self) -> Window;
    fn get_visual_info(
        &self,
        screen: i32,
        depth: Option<u8>,
        class: VisualClass,
    ) -> Option<XVisualInfo>;
    fn create_colormap(&mut self, root: Window, screen: i32) -> Colormap;
    fn free_colormap(&mut self, colormap: Colormap);
    fn store_colors(&mut self, colormap: Colormap, colors: &[XColor]);
    fn create_gc(&mut self, drawable: Window, values: XGcValues) -> Gc;
    fn free_gc(&mut self, gc: Gc);
    fn create_window(
        &mut self,
        parent: Window,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    ) -> Window;
    fn destroy_window(&mut self, window: Window);
    fn set_class_hint(&mut self, window: Window, hint: XClassHint);
    fn intern_atom(&mut self, name: &str, only_if_exists: bool) -> Atom;
    fn set_wm_protocols(&mut self, window: Window, protocols: &[Atom]);
    fn change_property(
        &mut self,
        window: Window,
        property: Atom,
        prop_type: Atom,
        format: u8,
        mode: u8,
        data: PropertyData,
    );
    fn store_name(&mut self, window: Window, name: &str);
    fn create_pixmap_from_xpm(&mut self, xpm_id: &str) -> Result<(Pixmap, Pixmap), i32>;
    fn set_wm_hints(&mut self, window: Window, hints: XWmHints);
    fn select_input(&mut self, window: Window, event_mask: u64);
    fn create_region(&mut self) -> Region;
    fn shape_combine_region(
        &mut self,
        window: Window,
        kind: i32,
        x_off: i32,
        y_off: i32,
        region: Region,
        op: i32,
    );
    fn destroy_region(&mut self, region: Region);
    fn get_window_property_atoms(&self, window: Window, property: Atom) -> Option<Vec<Atom>>;
    fn map_window(&mut self, window: Window);
    fn move_window(&mut self, window: Window, x: i32, y: i32);
}

/// Recorded window state in [`VirtualX11Backend`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VirtualWindowState {
    pub parent: Window,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub mapped: bool,
    pub title: Option<String>,
    pub class_hint: Option<XClassHint>,
    pub wm_hints: Option<XWmHints>,
    pub wm_protocols: Vec<Atom>,
    pub event_mask: u64,
    pub properties: HashMap<Atom, (Atom, u8, PropertyData)>,
    pub shape_regions: Vec<(i32, i32, i32, Region, i32)>,
}

/// In-memory pure-Rust X11 server model implementing [`X11Backend`] for
/// deterministic testing and headless execution.
#[derive(Debug, Clone)]
pub struct VirtualX11Backend {
    pub can_open: bool,
    pub is_open: bool,
    pub closed: bool,
    pub screen: i32,
    pub depth: u8,
    pub byte_order: ByteOrder,
    pub root_window: Window,
    pub visuals: Vec<XVisualInfo>,
    pub shape_extension: Option<(i32, i32)>,
    pub xpm_icon_error: Option<i32>,
    pub supported_ewmh_names: Vec<String>,
    pub atoms: HashMap<String, Atom>,
    pub next_atom: Atom,
    pub next_id: u64,
    pub windows: HashMap<Window, VirtualWindowState>,
    pub destroyed_windows: Vec<Window>,
    pub gcs: HashMap<Gc, XGcValues>,
    pub freed_gcs: Vec<Gc>,
    pub colormaps: HashMap<Colormap, Vec<XColor>>,
    pub freed_colormaps: Vec<Colormap>,
    pub active_regions: Vec<Region>,
    pub destroyed_regions: Vec<Region>,
}

impl Default for VirtualX11Backend {
    fn default() -> Self {
        let supported_ewmh_names: Vec<String> = [
            "_NET_WM_WINDOW_TYPE",
            "_NET_WM_WINDOW_TYPE_NORMAL",
            "_NET_WM_WINDOW_TYPE_UTILITY",
            "_NET_WM_STATE",
            "_NET_WM_STATE_FULLSCREEN",
            "_NET_WM_STATE_STAYS_ON_TOP",
            "_NET_WM_STATE_ABOVE",
            "_NET_WM_WINDOW_OPACITY",
            "_NET_WM_PID",
            "_NET_WORKAREA",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();

        let mut atoms = HashMap::new();
        atoms.insert("_NET_SUPPORTED".to_string(), 100);
        let mut next_atom: Atom = 101;
        for name in &supported_ewmh_names {
            atoms.insert(name.clone(), next_atom);
            next_atom += 1;
        }

        Self {
            can_open: true,
            is_open: false,
            closed: false,
            screen: 0,
            depth: 24,
            byte_order: ByteOrder::LsbFirst,
            root_window: 1,
            visuals: vec![XVisualInfo::default()],
            shape_extension: Some((1, 0)),
            xpm_icon_error: None,
            supported_ewmh_names,
            atoms,
            next_atom,
            next_id: 10,
            windows: HashMap::new(),
            destroyed_windows: Vec::new(),
            gcs: HashMap::new(),
            freed_gcs: Vec::new(),
            colormaps: HashMap::new(),
            freed_colormaps: Vec::new(),
            active_regions: Vec::new(),
            destroyed_regions: Vec::new(),
        }
    }
}

impl VirtualX11Backend {
    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
}

impl X11Backend for VirtualX11Backend {
    fn open_display(&mut self) -> bool {
        if self.can_open {
            self.is_open = true;
            true
        } else {
            false
        }
    }

    fn close_display(&mut self) {
        self.is_open = false;
        self.closed = true;
    }

    fn shape_query_extension(&mut self) -> Option<(i32, i32)> {
        self.shape_extension
    }

    fn default_screen(&self) -> i32 {
        self.screen
    }

    fn default_depth(&self, _screen: i32) -> u8 {
        self.depth
    }

    fn image_byte_order(&self) -> ByteOrder {
        self.byte_order
    }

    fn default_root_window(&self) -> Window {
        self.root_window
    }

    fn get_visual_info(
        &self,
        screen: i32,
        depth: Option<u8>,
        class: VisualClass,
    ) -> Option<XVisualInfo> {
        self.visuals
            .iter()
            .find(|v| {
                v.screen == screen
                    && v.class == class
                    && depth.map_or(true, |d| v.depth == d)
            })
            .cloned()
    }

    fn create_colormap(&mut self, _root: Window, _screen: i32) -> Colormap {
        let id = self.alloc_id();
        self.colormaps.insert(id, Vec::new());
        id
    }

    fn free_colormap(&mut self, colormap: Colormap) {
        self.colormaps.remove(&colormap);
        self.freed_colormaps.push(colormap);
    }

    fn store_colors(&mut self, colormap: Colormap, colors: &[XColor]) {
        self.colormaps.insert(colormap, colors.to_vec());
    }

    fn create_gc(&mut self, _drawable: Window, values: XGcValues) -> Gc {
        let id = self.alloc_id();
        self.gcs.insert(id, values);
        id
    }

    fn free_gc(&mut self, gc: Gc) {
        self.gcs.remove(&gc);
        self.freed_gcs.push(gc);
    }

    fn create_window(
        &mut self,
        parent: Window,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    ) -> Window {
        let id = self.alloc_id();
        self.windows.insert(
            id,
            VirtualWindowState {
                parent,
                x,
                y,
                width,
                height,
                ..VirtualWindowState::default()
            },
        );
        id
    }

    fn destroy_window(&mut self, window: Window) {
        self.windows.remove(&window);
        self.destroyed_windows.push(window);
    }

    fn set_class_hint(&mut self, window: Window, hint: XClassHint) {
        if let Some(win) = self.windows.get_mut(&window) {
            win.class_hint = Some(hint);
        }
    }

    fn intern_atom(&mut self, name: &str, only_if_exists: bool) -> Atom {
        if let Some(&atom) = self.atoms.get(name) {
            return atom;
        }
        if only_if_exists {
            return X11_NONE;
        }
        let atom = self.next_atom;
        self.next_atom += 1;
        self.atoms.insert(name.to_string(), atom);
        atom
    }

    fn set_wm_protocols(&mut self, window: Window, protocols: &[Atom]) {
        if let Some(win) = self.windows.get_mut(&window) {
            win.wm_protocols = protocols.to_vec();
        }
    }

    fn change_property(
        &mut self,
        window: Window,
        property: Atom,
        prop_type: Atom,
        format: u8,
        _mode: u8,
        data: PropertyData,
    ) {
        if let Some(win) = self.windows.get_mut(&window) {
            win.properties.insert(property, (prop_type, format, data));
        }
    }

    fn store_name(&mut self, window: Window, name: &str) {
        if let Some(win) = self.windows.get_mut(&window) {
            win.title = Some(name.to_string());
        }
    }

    fn create_pixmap_from_xpm(&mut self, _xpm_id: &str) -> Result<(Pixmap, Pixmap), i32> {
        if let Some(err) = self.xpm_icon_error {
            return Err(err);
        }
        let icon = self.alloc_id();
        let mask = self.alloc_id();
        Ok((icon, mask))
    }

    fn set_wm_hints(&mut self, window: Window, hints: XWmHints) {
        if let Some(win) = self.windows.get_mut(&window) {
            win.wm_hints = Some(hints);
        }
    }

    fn select_input(&mut self, window: Window, event_mask: u64) {
        if let Some(win) = self.windows.get_mut(&window) {
            win.event_mask = event_mask;
        }
    }

    fn create_region(&mut self) -> Region {
        let id = self.alloc_id();
        self.active_regions.push(id);
        id
    }

    fn shape_combine_region(
        &mut self,
        window: Window,
        kind: i32,
        x_off: i32,
        y_off: i32,
        region: Region,
        op: i32,
    ) {
        if let Some(win) = self.windows.get_mut(&window) {
            win.shape_regions.push((kind, x_off, y_off, region, op));
        }
    }

    fn destroy_region(&mut self, region: Region) {
        self.active_regions.retain(|&r| r != region);
        self.destroyed_regions.push(region);
    }

    fn get_window_property_atoms(&self, window: Window, property: Atom) -> Option<Vec<Atom>> {
        if window != self.root_window {
            return None;
        }
        let net_supported = self.atoms.get("_NET_SUPPORTED").copied()?;
        if property != net_supported {
            return None;
        }
        let list: Vec<Atom> = self
            .supported_ewmh_names
            .iter()
            .filter_map(|name| self.atoms.get(name).copied())
            .collect();
        if list.is_empty() { None } else { Some(list) }
    }

    fn map_window(&mut self, window: Window) {
        if let Some(win) = self.windows.get_mut(&window) {
            win.mapped = true;
        }
    }

    fn move_window(&mut self, window: Window, x: i32, y: i32) {
        if let Some(win) = self.windows.get_mut(&window) {
            win.x = x;
            win.y = y;
        }
    }
}

#[inline]
fn shl_u64(val: u64, shift: u8) -> u64 {
    val.checked_shl(shift as u32).unwrap_or(0)
}

#[inline]
fn shr_u64(val: u64, shift: u8) -> u64 {
    val.checked_shr(shift as u32).unwrap_or(0)
}

/// Pure-Rust port of VLC's `X11Display` (`modules/gui/skins2/x11/x11_display.cpp`).
pub struct X11Display {
    backend: Option<Box<dyn X11Backend>>,
    display_open: bool,
    main_window: Window,
    visual: Option<XVisualInfo>,
    pixel_size: usize,
    gc: Gc,
    colormap: Colormap,
    shifts: ColorShifts,
    pixel_format: Option<PixelFormatImpl>,
    ewmh: EwmhAtoms,
    logs: Vec<DisplayLogEntry>,
}

impl X11Display {
    /// Construct and initialize an `X11Display` using the supplied [`X11Backend`],
    /// mirroring `X11Display::X11Display(intf_thread_t *pIntf)`.
    pub fn new(mut backend: Box<dyn X11Backend>) -> Self {
        let mut display = Self {
            backend: None,
            display_open: false,
            main_window: X11_NONE,
            visual: None,
            pixel_size: 0,
            gc: X11_NONE,
            colormap: X11_NONE,
            shifts: ColorShifts::default(),
            pixel_format: None,
            ewmh: EwmhAtoms::default(),
            logs: Vec::new(),
        };

        if !backend.open_display() {
            display.log_dbg("Cannot open X display");
            display.backend = Some(backend);
            return display;
        }
        display.display_open = true;

        // Query the XShape extension (side effect in upstream).
        let _ = backend.shape_query_extension();

        let screen = backend.default_screen();
        let depth = backend.default_depth(screen);
        let order = backend.image_byte_order();
        let root = backend.default_root_window();

        match depth {
            8 => {
                if let Some(vinfo) = backend.get_visual_info(screen, None, VisualClass::DirectColor)
                {
                    let shifts = ColorShifts::from_visual(&vinfo);
                    let colormap = backend.create_colormap(root, screen);

                    let mut colors = Vec::with_capacity(DIRECT_COLOR_PALETTE_LEN);
                    for i in 0..DIRECT_COLOR_PALETTE_LEN {
                        // Reverse-indexed because color 255 is reserved for black.
                        colors.push(XColor {
                            pixel: (254 - i) as u32,
                            pad: 0,
                            flags: DO_RED | DO_GREEN | DO_BLUE,
                            red: shl_u64(
                                shr_u64(i as u64, shifts.red_left),
                                shifts.red_right + 8,
                            ) as u16,
                            green: shl_u64(
                                shr_u64(i as u64, shifts.green_left),
                                shifts.green_right + 8,
                            ) as u16,
                            blue: shl_u64(
                                shr_u64(i as u64, shifts.blue_left),
                                shifts.blue_right + 8,
                            ) as u16,
                        });
                    }
                    backend.store_colors(colormap, &colors);

                    display.visual = Some(vinfo);
                    display.shifts = shifts;
                    display.colormap = colormap;
                    display.pixel_format = Some(PixelFormatImpl::Bpp8);
                    display.pixel_size = 1;
                } else {
                    display.log_err("no DirectColor visual available");
                    display.display_open = false;
                }
            }
            15 | 16 | 24 | 32 => {
                if let Some(vinfo) =
                    backend.get_visual_info(screen, Some(depth), VisualClass::TrueColor)
                {
                    let shifts = ColorShifts::from_visual(&vinfo);
                    let format = if depth == 15 || depth == 16 {
                        match order {
                            ByteOrder::MsbFirst => PixelFormatImpl::Bpp16Msb,
                            ByteOrder::LsbFirst => PixelFormatImpl::Bpp16Lsb,
                        }
                    } else {
                        match order {
                            ByteOrder::MsbFirst => PixelFormatImpl::Bpp32Msb,
                            ByteOrder::LsbFirst => PixelFormatImpl::Bpp32Lsb,
                        }
                    };
                    display.visual = Some(vinfo);
                    display.shifts = shifts;
                    display.pixel_size = format.pixel_size();
                    display.pixel_format = Some(format);
                } else {
                    display.log_err(format!("No TrueColor visual for depth {depth}"));
                    display.display_open = false;
                }
            }
            _ => {
                display.log_err(format!("unsupported depth: {depth} bpp"));
                display.display_open = false;
            }
        }

        if display.display_open {
            // Create a graphics context that doesn't generate GraphicsExpose events.
            display.gc = backend.create_gc(
                root,
                XGcValues {
                    graphics_exposures: false,
                },
            );

            // Create a dummy parent window to have a single task in the task bar.
            let main_win = backend.create_window(root, 0, 0, 1, 1);
            display.main_window = main_win;

            // Initialize WM_CLASS.
            backend.set_class_hint(
                main_win,
                XClassHint {
                    res_name: WM_CLASS_RES_NAME.to_string(),
                    res_class: WM_CLASS_RES_CLASS.to_string(),
                },
            );

            // Receive WM_DELETE_WINDOW.
            let wm_delete = backend.intern_atom("WM_DELETE_WINDOW", false);
            backend.set_wm_protocols(main_win, &[wm_delete]);

            // Remove window manager decorations via _MOTIF_WM_HINTS.
            let hints_atom = backend.intern_atom("_MOTIF_WM_HINTS", false);
            let motif_hints = MotifWmHints {
                flags: MWM_HINTS_DECORATIONS,
                functions: 0,
                decorations: 0,
                input_mode: 0,
                status: 0,
            };
            backend.change_property(
                main_win,
                hints_atom,
                hints_atom,
                32,
                PROP_MODE_REPLACE,
                PropertyData::MotifHints(motif_hints),
            );

            // Change the window title.
            backend.store_name(main_win, MAIN_WINDOW_TITLE);

            // Add the VLC XPM icon.
            match backend.create_pixmap_from_xpm(VLC_ICON_XPM_ID) {
                Ok((icon_pixmap, shape_pixmap)) => {
                    backend.set_wm_hints(
                        main_win,
                        XWmHints {
                            flags: ICON_PIXMAP_HINT | ICON_MASK_HINT,
                            icon_pixmap,
                            icon_mask: shape_pixmap,
                        },
                    );
                }
                Err(err) => {
                    display.log_err(format!("icon failed to be loaded (err={err})"));
                }
            }

            // Receive map notify events.
            backend.select_input(main_win, STRUCTURE_NOTIFY_MASK);

            // Set an empty shape mask for the window.
            let mask = backend.create_region();
            backend.shape_combine_region(main_win, SHAPE_BOUNDING, 0, 0, mask, SHAPE_SET);
            backend.destroy_region(mask);

            // Test EWMH capabilities.
            display.backend = Some(backend);
            display.test_ewmh();
            let backend = display
                .backend
                .as_mut()
                .expect("backend must remain present after test_ewmh");

            // Try to avoid tiling window managers treating us like a normal window.
            if display.ewmh.net_wm_window_type != X11_NONE {
                backend.change_property(
                    main_win,
                    display.ewmh.net_wm_window_type,
                    XA_ATOM,
                    32,
                    PROP_MODE_REPLACE,
                    PropertyData::Atoms(vec![display.ewmh.net_wm_window_type_utility]),
                );
            }

            backend.map_window(main_win);

            // Move it outside the screen to avoid seeing it in workspace selector.
            backend.move_window(main_win, -10, -10);

            // Force _NET_WM_PID whatever the WM _NET_SUPPORTED says.
            display.ewmh.net_wm_pid = backend.intern_atom("_NET_WM_PID", false);
        } else {
            display.backend = Some(backend);
        }

        display
    }

    /// Construct a standalone `X11Display` for pure pixel-packing/blending use
    /// with explicit shifts, depth, and byte order.
    pub fn from_pixel_params(
        depth: u8,
        byte_order: ByteOrder,
        shifts: ColorShifts,
    ) -> VlcResult<Self> {
        let format = match depth {
            8 => PixelFormatImpl::Bpp8,
            15 | 16 => match byte_order {
                ByteOrder::MsbFirst => PixelFormatImpl::Bpp16Msb,
                ByteOrder::LsbFirst => PixelFormatImpl::Bpp16Lsb,
            },
            24 | 32 => match byte_order {
                ByteOrder::MsbFirst => PixelFormatImpl::Bpp32Msb,
                ByteOrder::LsbFirst => PixelFormatImpl::Bpp32Lsb,
            },
            _ => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported depth: {depth} bpp"
                )));
            }
        };

        Ok(Self {
            backend: None,
            display_open: false,
            main_window: X11_NONE,
            visual: None,
            pixel_size: format.pixel_size(),
            gc: X11_NONE,
            colormap: X11_NONE,
            shifts,
            pixel_format: Some(format),
            ewmh: EwmhAtoms::default(),
            logs: Vec::new(),
        })
    }

    /// Probe `_NET_SUPPORTED` on the root window and populate [`EwmhAtoms`],
    /// matching `X11Display::testEWMH()`.
    pub fn test_ewmh(&mut self) {
        let Some(mut backend) = self.backend.take() else {
            return;
        };

        let net_supported = backend.intern_atom("_NET_SUPPORTED", false);
        self.ewmh.net_wm_supported = net_supported;
        self.log_dbg(format!(
            "EWMH: supported {}",
            if net_supported != X11_NONE { 1 } else { 0 }
        ));

        if net_supported != X11_NONE {
            let root = backend.default_root_window();
            if let Some(supported_atoms) = backend.get_window_property_atoms(root, net_supported) {
                if !supported_atoms.is_empty() {
                    let logs = &mut self.logs;
                    let mut probe = |name: &str| -> Atom {
                        let atom = backend.intern_atom(name, false);
                        if supported_atoms.contains(&atom) {
                            logs.push(DisplayLogEntry {
                                level: LogLevel::Debug,
                                message: format!("{name} support: yes"),
                            });
                            atom
                        } else {
                            logs.push(DisplayLogEntry {
                                level: LogLevel::Debug,
                                message: format!("{name} support: no"),
                            });
                            X11_NONE
                        }
                    };

                    self.ewmh.net_wm_window_type = probe("_NET_WM_WINDOW_TYPE");
                    self.ewmh.net_wm_window_type_normal = probe("_NET_WM_WINDOW_TYPE_NORMAL");
                    self.ewmh.net_wm_window_type_utility = probe("_NET_WM_WINDOW_TYPE_UTILITY");

                    self.ewmh.net_wm_state = probe("_NET_WM_STATE");
                    self.ewmh.net_wm_state_fullscreen = probe("_NET_WM_STATE_FULLSCREEN");
                    self.ewmh.net_wm_stays_on_top = probe("_NET_WM_STATE_STAYS_ON_TOP");
                    self.ewmh.net_wm_state_above = probe("_NET_WM_STATE_ABOVE");

                    self.ewmh.net_wm_window_opacity = probe("_NET_WM_WINDOW_OPACITY");

                    self.ewmh.net_wm_pid = probe("_NET_WM_PID");
                    self.ewmh.net_workarea = probe("_NET_WORKAREA");
                }
            }
        }

        self.backend = Some(backend);
    }

    /// Release X11 resources (`XDestroyWindow`, `XFreeGC`, `XFreeColormap`,
    /// `XCloseDisplay`), matching `X11Display::~X11Display()`.
    pub fn close(&mut self) {
        if let Some(mut backend) = self.backend.take() {
            if self.main_window != X11_NONE {
                backend.destroy_window(self.main_window);
                self.main_window = X11_NONE;
            }
            if self.gc != X11_NONE {
                backend.free_gc(self.gc);
                self.gc = X11_NONE;
            }
            if self.colormap != X11_NONE {
                backend.free_colormap(self.colormap);
                self.colormap = X11_NONE;
            }
            if self.display_open {
                backend.close_display();
                self.display_open = false;
            }
            self.backend = Some(backend);
        }
    }

    /// Whether the X11 display connection is open (`getDisplay() != NULL`).
    pub fn is_display_open(&self) -> bool {
        self.display_open
    }

    /// Selected visual info (`getVisual()`).
    pub fn visual(&self) -> Option<&XVisualInfo> {
        self.visual.as_ref()
    }

    /// Pixel size in bytes (`getPixelSize()`).
    pub fn pixel_size(&self) -> usize {
        self.pixel_size
    }

    /// Graphics context handle (`getGC()`).
    pub fn gc(&self) -> Gc {
        self.gc
    }

    /// Colormap handle (`getColormap()`).
    pub fn colormap(&self) -> Colormap {
        self.colormap
    }

    /// Dummy main window handle (`getMainWindow()`).
    pub fn main_window(&self) -> Window {
        self.main_window
    }

    /// Computed color bit shifts.
    pub fn shifts(&self) -> ColorShifts {
        self.shifts
    }

    /// Active pixel format variant.
    pub fn pixel_format(&self) -> Option<PixelFormatImpl> {
        self.pixel_format
    }

    /// Discovered EWMH atoms.
    pub fn ewmh(&self) -> &EwmhAtoms {
        &self.ewmh
    }

    /// Read-only access to diagnostic log messages.
    pub fn logs(&self) -> &[DisplayLogEntry] {
        &self.logs
    }

    /// Read-only access to the underlying backend (if attached).
    pub fn backend(&self) -> Option<&dyn X11Backend> {
        self.backend.as_deref()
    }

    /// Mutable access to the underlying backend (if attached).
    pub fn backend_mut(&mut self) -> Option<&mut (dyn X11Backend + 'static)> {
        self.backend.as_deref_mut()
    }

    /// Return the selected `blendPixel` function pointer (`getBlendPixel()`).
    pub fn get_blend_pixel(&self) -> Option<MakePixelFn> {
        match self.pixel_format? {
            PixelFormatImpl::Bpp8 => Some(Self::blend_pixel8),
            PixelFormatImpl::Bpp16Msb => Some(Self::blend_pixel16_msb),
            PixelFormatImpl::Bpp16Lsb => Some(Self::blend_pixel16_lsb),
            PixelFormatImpl::Bpp32Msb => Some(Self::blend_pixel32_msb),
            PixelFormatImpl::Bpp32Lsb => Some(Self::blend_pixel32_lsb),
        }
    }

    /// Return the selected `putPixel` function pointer (`getPutPixel()`).
    pub fn get_put_pixel(&self) -> Option<MakePixelFn> {
        match self.pixel_format? {
            PixelFormatImpl::Bpp8 => Some(Self::put_pixel8),
            PixelFormatImpl::Bpp16Msb => Some(Self::put_pixel16_msb),
            PixelFormatImpl::Bpp16Lsb => Some(Self::put_pixel16_lsb),
            PixelFormatImpl::Bpp32Msb => Some(Self::put_pixel32_msb),
            PixelFormatImpl::Bpp32Lsb => Some(Self::put_pixel32_lsb),
        }
    }

    /// Blend `(r, g, b, a)` into `pixel` using the configured pixel format.
    pub fn blend_pixel(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, a: u8) -> VlcResult<()> {
        let f = self
            .get_blend_pixel()
            .ok_or_else(|| VlcError::Unsupported("no pixel format initialized".to_string()))?;
        let needed = self.pixel_size;
        if pixel.len() < needed {
            return Err(VlcError::InvalidArg(format!(
                "pixel buffer too small: need {needed} bytes, got {}",
                pixel.len()
            )));
        }
        f(self, pixel, r, g, b, a);
        Ok(())
    }

    /// Write `(r, g, b)` into `pixel` using the configured pixel format.
    pub fn put_pixel(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, a: u8) -> VlcResult<()> {
        let f = self
            .get_put_pixel()
            .ok_or_else(|| VlcError::Unsupported("no pixel format initialized".to_string()))?;
        let needed = self.pixel_size;
        if pixel.len() < needed {
            return Err(VlcError::InvalidArg(format!(
                "pixel buffer too small: need {needed} bytes, got {}",
                pixel.len()
            )));
        }
        f(self, pixel, r, g, b, a);
        Ok(())
    }

    /// Get the encoded X11 pixel value for `(r, g, b)`, matching
    /// `X11Display::getPixelValue`.
    pub fn get_pixel_value(&self, r: u8, g: u8, b: u8) -> u64 {
        let value = self.put_pixel_raw(r, g, b);
        if self.pixel_size == 1 {
            255u64.wrapping_sub(value) & 0xFF
        } else {
            value
        }
    }

    /// Core template `putPixel<type>(r, g, b)` logic operating on `u64`.
    #[inline]
    pub fn put_pixel_raw(&self, r: u8, g: u8, b: u8) -> u64 {
        shl_u64(shr_u64(r as u64, self.shifts.red_right), self.shifts.red_left)
            | shl_u64(
                shr_u64(g as u64, self.shifts.green_right),
                self.shifts.green_left,
            )
            | shl_u64(
                shr_u64(b as u64, self.shifts.blue_right),
                self.shifts.blue_left,
            )
    }

    /// Core template `blendPixel<type>(v, r, g, b, a)` logic operating on `u64`.
    #[inline]
    pub fn blend_pixel_raw(&self, v: u64, r: u8, g: u8, b: u8, a: u8) -> u64 {
        let inv_a = (255 - a as u16) as u16;
        let temp_r = shl_u64(shr_u64(v, self.shifts.red_left), self.shifts.red_right) as u8;
        let red = r.wrapping_add(((temp_r as u16 * inv_a) / 255) as u8);
        let temp_g = shl_u64(shr_u64(v, self.shifts.green_left), self.shifts.green_right) as u8;
        let green = g.wrapping_add(((temp_g as u16 * inv_a) / 255) as u8);
        let temp_b = shl_u64(shr_u64(v, self.shifts.blue_left), self.shifts.blue_right) as u8;
        let blue = b.wrapping_add(((temp_b as u16 * inv_a) / 255) as u8);
        self.put_pixel_raw(red, green, blue)
    }

    /// 8 bpp version of `blendPixel`.
    pub fn blend_pixel8(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, a: u8) {
        let blended = self.blend_pixel_raw((255 - pixel[0]) as u64, r, g, b, a) as u8;
        pixel[0] = 255u8.wrapping_sub(blended);
    }

    /// 16 bpp MSB-first version of `blendPixel`.
    pub fn blend_pixel16_msb(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, a: u8) {
        let value = u16::from_be_bytes([pixel[0], pixel[1]]) as u64;
        let out = self.blend_pixel_raw(value, r, g, b, a) as u16;
        let bytes = out.to_be_bytes();
        pixel[0] = bytes[0];
        pixel[1] = bytes[1];
    }

    /// 16 bpp LSB-first version of `blendPixel`.
    pub fn blend_pixel16_lsb(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, a: u8) {
        let value = u16::from_le_bytes([pixel[0], pixel[1]]) as u64;
        let out = self.blend_pixel_raw(value, r, g, b, a) as u16;
        let bytes = out.to_le_bytes();
        pixel[0] = bytes[0];
        pixel[1] = bytes[1];
    }

    /// 24/32 bpp MSB-first version of `blendPixel`.
    pub fn blend_pixel32_msb(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, a: u8) {
        let value = u32::from_be_bytes([pixel[0], pixel[1], pixel[2], pixel[3]]) as u64;
        let out = self.blend_pixel_raw(value, r, g, b, a) as u32;
        let bytes = out.to_be_bytes();
        pixel[..4].copy_from_slice(&bytes);
    }

    /// 24/32 bpp LSB-first version of `blendPixel`.
    pub fn blend_pixel32_lsb(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, a: u8) {
        let value = u32::from_le_bytes([pixel[0], pixel[1], pixel[2], pixel[3]]) as u64;
        let out = self.blend_pixel_raw(value, r, g, b, a) as u32;
        let bytes = out.to_le_bytes();
        pixel[..4].copy_from_slice(&bytes);
    }

    /// 8 bpp version of `putPixel`.
    pub fn put_pixel8(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, _a: u8) {
        pixel[0] = 255u8.wrapping_sub(self.put_pixel_raw(r, g, b) as u8);
    }

    /// 16 bpp MSB-first version of `putPixel`.
    pub fn put_pixel16_msb(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, _a: u8) {
        let out = self.put_pixel_raw(r, g, b) as u16;
        let bytes = out.to_be_bytes();
        pixel[0] = bytes[0];
        pixel[1] = bytes[1];
    }

    /// 16 bpp LSB-first version of `putPixel`.
    pub fn put_pixel16_lsb(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, _a: u8) {
        let out = self.put_pixel_raw(r, g, b) as u16;
        let bytes = out.to_le_bytes();
        pixel[0] = bytes[0];
        pixel[1] = bytes[1];
    }

    /// 24/32 bpp MSB-first version of `putPixel`.
    pub fn put_pixel32_msb(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, _a: u8) {
        let out = self.put_pixel_raw(r, g, b) as u32;
        let bytes = out.to_be_bytes();
        pixel[..4].copy_from_slice(&bytes);
    }

    /// 24/32 bpp LSB-first version of `putPixel`.
    pub fn put_pixel32_lsb(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, _a: u8) {
        let out = self.put_pixel_raw(r, g, b) as u32;
        let bytes = out.to_le_bytes();
        pixel[..4].copy_from_slice(&bytes);
    }

    fn log_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(DisplayLogEntry {
            level: LogLevel::Debug,
            message: msg.into(),
        });
    }

    fn log_err(&mut self, msg: impl Into<String>) {
        self.logs.push(DisplayLogEntry {
            level: LogLevel::Error,
            message: msg.into(),
        });
    }
}

impl Drop for X11Display {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_shifts_rgb888_and_rgb565() {
        assert_eq!(ColorShifts::shifts_from_mask(0x00FF_0000), (16, 0));
        assert_eq!(ColorShifts::shifts_from_mask(0x0000_FF00), (8, 0));
        assert_eq!(ColorShifts::shifts_from_mask(0x0000_00FF), (0, 0));

        // RGB565
        assert_eq!(ColorShifts::shifts_from_mask(0xF800), (11, 3));
        assert_eq!(ColorShifts::shifts_from_mask(0x07E0), (5, 2));
        assert_eq!(ColorShifts::shifts_from_mask(0x001F), (0, 3));

        // > 8-bit mask clamps right_shift to 0 and advances left_shift.
        assert_eq!(ColorShifts::shifts_from_mask(0x3FF0_0000), (22, 0));
    }

    #[test]
    fn pixel_put_and_blend_16_and_32_endianness() {
        let shifts_565 = ColorShifts {
            red_left: 11,
            red_right: 3,
            green_left: 5,
            green_right: 2,
            blue_left: 0,
            blue_right: 3,
        };
        let d16_lsb =
            X11Display::from_pixel_params(16, ByteOrder::LsbFirst, shifts_565).expect("16bpp LSB");
        let mut buf16 = [0u8; 2];
        d16_lsb.put_pixel(&mut buf16, 255, 255, 255, 255).unwrap();
        assert_eq!(buf16, [0xFF, 0xFF]);

        let d16_msb =
            X11Display::from_pixel_params(16, ByteOrder::MsbFirst, shifts_565).expect("16bpp MSB");
        d16_msb.put_pixel(&mut buf16, 248, 0, 0, 255).unwrap();
        assert_eq!(u16::from_be_bytes(buf16), 0xF800);

        let shifts_888 = ColorShifts::from_visual(&XVisualInfo::default());
        let d32_lsb =
            X11Display::from_pixel_params(32, ByteOrder::LsbFirst, shifts_888).expect("32bpp LSB");
        let mut buf32 = [0x20, 0x40, 0x80, 0x00]; // B=32, G=64, R=128
        d32_lsb.blend_pixel(&mut buf32, 100, 50, 25, 128).unwrap();
        assert_eq!(buf32, [40, 81, 163, 0]);
        assert_eq!(d32_lsb.get_pixel_value(163, 81, 40), 0x00A3_5128);
    }

    #[test]
    fn direct_color_8bpp_reverse_palette_and_pixel_ops() {
        let mut server = VirtualX11Backend {
            depth: 8,
            visuals: vec![XVisualInfo {
                visual_id: 2,
                screen: 0,
                depth: 8,
                class: VisualClass::DirectColor,
                red_mask: 0xE0,
                green_mask: 0x1C,
                blue_mask: 0x03,
                colormap_size: 255,
                bits_per_rgb: 8,
            }],
            ..VirtualX11Backend::default()
        };
        server.supported_ewmh_names.clear();

        let display = X11Display::new(Box::new(server));
        assert!(display.is_display_open());
        assert_eq!(display.pixel_size(), 1);
        assert_eq!(display.pixel_format(), Some(PixelFormatImpl::Bpp8));
        assert_ne!(display.colormap(), X11_NONE);

        let mut p = [0u8; 1];
        display.put_pixel(&mut p, 0, 0, 0, 255).unwrap();
        assert_eq!(p[0], 255);
        assert_eq!(display.get_pixel_value(0, 0, 0), 255);
        assert_eq!(display.get_pixel_value(255, 255, 255), 0);
    }

    #[test]
    fn initialization_sets_ewmh_window_hints_and_cleans_up_on_close() {
        let server = VirtualX11Backend::default();
        let mut display = X11Display::new(Box::new(server));

        assert!(display.is_display_open());
        assert_eq!(display.pixel_size(), 4);
        assert_ne!(display.main_window(), X11_NONE);
        assert_ne!(display.gc(), X11_NONE);
        assert_ne!(display.ewmh().net_wm_window_type, X11_NONE);
        assert_ne!(display.ewmh().net_wm_pid, X11_NONE);

        let win_id = display.main_window();
        let gc_id = display.gc();
        let back = display
            .backend()
            .expect("backend attached")
            .get_window_property_atoms(1, display.ewmh().net_wm_supported);
        assert!(back.is_some());

        let custom_atom = display
            .backend_mut()
            .expect("mutable backend attached")
            .intern_atom("_VLC_SKINS2_TEST_ATOM", false);
        assert_ne!(custom_atom, X11_NONE);

        display.close();
        assert!(!display.is_display_open());
        assert_eq!(display.main_window(), X11_NONE);
        assert_eq!(display.gc(), X11_NONE);
        assert_ne!(win_id, X11_NONE);
        assert_ne!(gc_id, X11_NONE);
    }

    #[test]
    fn unsupported_depth_fails_cleanly() {
        let server = VirtualX11Backend {
            depth: 12,
            ..VirtualX11Backend::default()
        };
        let display = X11Display::new(Box::new(server));
        assert!(!display.is_display_open());
        assert_eq!(display.main_window(), X11_NONE);
        assert!(
            display
                .logs()
                .iter()
                .any(|e| e.level == LogLevel::Error && e.message.contains("unsupported depth: 12 bpp"))
        );
        assert!(X11Display::from_pixel_params(12, ByteOrder::LsbFirst, ColorShifts::default()).is_err());
    }
}
