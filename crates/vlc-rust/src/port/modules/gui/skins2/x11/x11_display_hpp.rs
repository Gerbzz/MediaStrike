//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/x11/x11_display.hpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/x11/x11_display.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Encapsulates an X11 display connection, visual/pixel format shifts, EWMH
//! (Extended Window Manager Hints) atom capabilities, and pixel packing /
//! alpha-blending dispatch for 8, 15/16, and 24/32 bpp MSB/LSB framebuffers.

use std::collections::HashSet;

use crate::prelude::*;

/// Sentinel X11 `None` atom/resource identifier.
pub const X_NONE: u64 = 0;

/// EWMH atom name for supported hints (`_NET_SUPPORTED`).
pub const ATOM_NET_SUPPORTED: &str = "_NET_SUPPORTED";
/// EWMH atom name for window type (`_NET_WM_WINDOW_TYPE`).
pub const ATOM_NET_WM_WINDOW_TYPE: &str = "_NET_WM_WINDOW_TYPE";
/// EWMH atom name for normal window type (`_NET_WM_WINDOW_TYPE_NORMAL`).
pub const ATOM_NET_WM_WINDOW_TYPE_NORMAL: &str = "_NET_WM_WINDOW_TYPE_NORMAL";
/// EWMH atom name for utility window type (`_NET_WM_WINDOW_TYPE_UTILITY`).
pub const ATOM_NET_WM_WINDOW_TYPE_UTILITY: &str = "_NET_WM_WINDOW_TYPE_UTILITY";
/// EWMH atom name for window state (`_NET_WM_STATE`).
pub const ATOM_NET_WM_STATE: &str = "_NET_WM_STATE";
/// EWMH atom name for above-others state (`_NET_WM_STATE_ABOVE`).
pub const ATOM_NET_WM_STATE_ABOVE: &str = "_NET_WM_STATE_ABOVE";
/// EWMH atom name for fullscreen state (`_NET_WM_STATE_FULLSCREEN`).
pub const ATOM_NET_WM_STATE_FULLSCREEN: &str = "_NET_WM_STATE_FULLSCREEN";
/// EWMH atom name for stays-on-top state (`_NET_WM_STATE_STAYS_ON_TOP`).
pub const ATOM_NET_WM_STAYS_ON_TOP: &str = "_NET_WM_STATE_STAYS_ON_TOP";
/// EWMH atom name for window opacity (`_NET_WM_WINDOW_OPACITY`).
pub const ATOM_NET_WM_WINDOW_OPACITY: &str = "_NET_WM_WINDOW_OPACITY";
/// EWMH atom name for owning process ID (`_NET_WM_PID`).
pub const ATOM_NET_WM_PID: &str = "_NET_WM_PID";
/// EWMH atom name for desktop work area (`_NET_WORKAREA`).
pub const ATOM_NET_WORKAREA: &str = "_NET_WORKAREA";

/// X11 `Atom` identifier (`X_NONE` when unsupported).
pub type XAtom = u64;
/// X11 `Window` identifier.
pub type XWindow = u64;
/// X11 `Colormap` identifier.
pub type XColormap = u64;
/// Opaque handle representing an X11 `Display*`.
pub type XDisplayHandle = usize;
/// Opaque handle representing an X11 `Visual*`.
pub type XVisualHandle = usize;
/// Opaque handle representing an X11 `GC` (graphics context).
pub type XGcHandle = usize;

/// Byte order of X11 `XImage` pixel data (`ImageByteOrder`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum XByteOrder {
    /// Least-significant byte first (`LSBFirst`).
    #[default]
    LsbFirst,
    /// Most-significant byte first (`MSBFirst`).
    MsbFirst,
}

/// Visual color mask triple describing how R, G, and B channels map into a pixel.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct XVisualMasks {
    pub red_mask: u32,
    pub green_mask: u32,
    pub blue_mask: u32,
}

impl XVisualMasks {
    /// Standard 24/32-bit `XRGB8888` visual masks (`0x00FF0000`, `0x0000FF00`, `0x000000FF`).
    pub const XRGB8888: Self = Self {
        red_mask: 0x00FF_0000,
        green_mask: 0x0000_FF00,
        blue_mask: 0x0000_00FF,
    };

    /// Standard 16-bit `RGB565` visual masks (`0xF800`, `0x07E0`, `0x001F`).
    pub const RGB565: Self = Self {
        red_mask: 0x0000_F800,
        green_mask: 0x0000_07E0,
        blue_mask: 0x0000_001F,
    };

    /// Standard 15-bit `RGB555` visual masks (`0x7C00`, `0x03E0`, `0x001F`).
    pub const RGB555: Self = Self {
        red_mask: 0x0000_7C00,
        green_mask: 0x0000_03E0,
        blue_mask: 0x0000_001F,
    };

    /// Standard 8-bit `RGB332` visual masks (`0xE0`, `0x1C`, `0x03`).
    pub const RGB332: Self = Self {
        red_mask: 0x0000_00E0,
        green_mask: 0x0000_001C,
        blue_mask: 0x0000_0003,
    };
}

impl Default for XVisualMasks {
    fn default() -> Self {
        Self::XRGB8888
    }
}

/// Configuration used to construct an [`X11Display`] without a live X server.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11DisplayConfig {
    /// Display depth in bits per pixel (`8`, `15`, `16`, `24`, or `32`).
    pub depth: u8,
    /// Image byte order (`LSBFirst` or `MSBFirst`).
    pub byte_order: XByteOrder,
    /// Channel bitmasks from `XVisualInfo`.
    pub masks: XVisualMasks,
    /// Optional X11 `Display*` handle.
    pub display: XDisplayHandle,
    /// Optional X11 `Visual*` handle.
    pub visual: XVisualHandle,
    /// Optional X11 `GC` handle.
    pub gc: XGcHandle,
    /// Optional X11 `Colormap` ID.
    pub colormap: XColormap,
    /// Optional hidden main window ID (`m_mainWindow`).
    pub main_window: XWindow,
}

impl Default for X11DisplayConfig {
    fn default() -> Self {
        Self {
            depth: 32,
            byte_order: XByteOrder::LsbFirst,
            masks: XVisualMasks::XRGB8888,
            display: 0,
            visual: 0,
            gc: 0,
            colormap: X_NONE,
            main_window: X_NONE,
        }
    }
}

/// Function pointer type matching `X11Display::MakePixelFunc_t` for writing or
/// alpha-blending an RGBA pixel into a framebuffer slice.
pub type MakePixelFunc = fn(&X11Display, &mut [u8], u8, u8, u8, u8);

/// EWMH (Extended Window Manager Hints) atom table mirrored from `X11Display`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct EwmhAtoms {
    pub net_wm_supported: XAtom,
    pub net_wm_window_type: XAtom,
    pub net_wm_window_type_normal: XAtom,
    pub net_wm_window_type_utility: XAtom,
    pub net_wm_state: XAtom,
    pub net_wm_state_above: XAtom,
    pub net_wm_state_fullscreen: XAtom,
    pub net_wm_stays_on_top: XAtom,
    pub net_wm_window_opacity: XAtom,
    pub net_wm_pid: XAtom,
    pub net_workarea: XAtom,
}

/// Encapsulation of an X11 display, pixel format converter, and EWMH state.
///
/// Mirrors `X11Display` from `modules/gui/skins2/x11/x11_display.hpp`.
#[derive(Debug, Clone)]
pub struct X11Display {
    /// EWMH capability atoms (`m_net_wm_*`, `m_net_workarea`).
    pub ewmh: EwmhAtoms,
    /// Dummy parent window for the taskbar (`m_mainWindow`).
    main_window: XWindow,
    /// Opaque display handle (`m_pDisplay`).
    display: XDisplayHandle,
    /// Opaque visual handle (`m_pVisual`).
    visual: XVisualHandle,
    /// Bytes per pixel (`m_pixelSize`: 1, 2, or 4).
    pixel_size: i32,
    /// Graphics context handle (`m_gc`).
    gc: XGcHandle,
    /// Colormap identifier (`m_colormap`).
    colormap: XColormap,
    red_left_shift: i32,
    red_right_shift: i32,
    green_left_shift: i32,
    green_right_shift: i32,
    blue_left_shift: i32,
    blue_right_shift: i32,
    /// Selected `blendPixel*` implementation (`blendPixelImpl`).
    blend_pixel_impl: MakePixelFunc,
    /// Selected `putPixel*` implementation (`putPixelImpl`).
    put_pixel_impl: MakePixelFunc,
}

impl Default for X11Display {
    fn default() -> Self {
        Self::new(X11DisplayConfig::default()).expect("default 32bpp X11DisplayConfig is valid")
    }
}

impl X11Display {
    /// Creates a configured `X11Display` instance for the given depth, byte order,
    /// and visual channel masks.
    ///
    /// Mirrors the visual/depth selection in `X11Display::X11Display`.
    pub fn new(config: X11DisplayConfig) -> VlcResult<Self> {
        let (pixel_size, blend_pixel_impl, put_pixel_impl): (i32, MakePixelFunc, MakePixelFunc) =
            match config.depth {
                8 => (1, Self::blend_pixel8, Self::put_pixel8),
                15 | 16 => match config.byte_order {
                    XByteOrder::MsbFirst => (2, Self::blend_pixel16_msb, Self::put_pixel16_msb),
                    XByteOrder::LsbFirst => (2, Self::blend_pixel16_lsb, Self::put_pixel16_lsb),
                },
                24 | 32 => match config.byte_order {
                    XByteOrder::MsbFirst => (4, Self::blend_pixel32_msb, Self::put_pixel32_msb),
                    XByteOrder::LsbFirst => (4, Self::blend_pixel32_lsb, Self::put_pixel32_lsb),
                },
                unsupported => {
                    return Err(VlcError::Unsupported(format!(
                        "unsupported X11 color depth: {unsupported} bpp"
                    )));
                }
            };

        let (red_left_shift, red_right_shift) = Self::get_shifts(config.masks.red_mask);
        let (green_left_shift, green_right_shift) = Self::get_shifts(config.masks.green_mask);
        let (blue_left_shift, blue_right_shift) = Self::get_shifts(config.masks.blue_mask);

        Ok(Self {
            ewmh: EwmhAtoms::default(),
            main_window: config.main_window,
            display: config.display,
            visual: config.visual,
            pixel_size,
            gc: config.gc,
            colormap: config.colormap,
            red_left_shift,
            red_right_shift,
            green_left_shift,
            green_right_shift,
            blue_left_shift,
            blue_right_shift,
            blend_pixel_impl,
            put_pixel_impl,
        })
    }

    /// Returns the X11 display handle (`getDisplay()` / `XDISPLAY`).
    pub const fn get_display(&self) -> XDisplayHandle {
        self.display
    }

    /// Returns the X11 visual handle (`getVisual()` / `XVISUAL`).
    pub const fn get_visual(&self) -> XVisualHandle {
        self.visual
    }

    /// Returns the pixel size in bytes (`getPixelSize()` / `XPIXELSIZE`).
    pub const fn get_pixel_size(&self) -> i32 {
        self.pixel_size
    }

    /// Returns the graphics context handle (`getGC()` / `XGC`).
    pub const fn get_gc(&self) -> XGcHandle {
        self.gc
    }

    /// Returns the X11 colormap identifier (`getColormap()`).
    pub const fn get_colormap(&self) -> XColormap {
        self.colormap
    }

    /// Returns the function pointer for the active `blendPixel*` implementation (`getBlendPixel()`).
    pub const fn get_blend_pixel(&self) -> MakePixelFunc {
        self.blend_pixel_impl
    }

    /// Returns the function pointer for the active `putPixel*` implementation (`getPutPixel()`).
    pub const fn get_put_pixel(&self) -> MakePixelFunc {
        self.put_pixel_impl
    }

    /// Returns the packed pixel value corresponding to the given RGB colors (`getPixelValue()`).
    ///
    /// For 8 bpp (`pixel_size == 1`), applies the inverse palette index mapping `255 - value`
    /// matching upstream `X11Display::getPixelValue`.
    pub fn get_pixel_value(&self, r: u8, g: u8, b: u8) -> u64 {
        let value = u64::from(self.put_pixel_u32(r, g, b));
        if self.pixel_size == 1 {
            255u64.wrapping_sub(value)
        } else {
            value
        }
    }

    /// Returns the dummy main window ID (`getMainWindow()`).
    pub const fn get_main_window(&self) -> XWindow {
        self.main_window
    }

    /// Returns the computed `(red, green, blue)` `(left_shift, right_shift)` pairs.
    pub const fn color_shifts(&self) -> ((i32, i32), (i32, i32), (i32, i32)) {
        (
            (self.red_left_shift, self.red_right_shift),
            (self.green_left_shift, self.green_right_shift),
            (self.blue_left_shift, self.blue_right_shift),
        )
    }

    /// Evaluates EWMH capabilities against the root window's `_NET_SUPPORTED` atom list
    /// (`testEWMH()`).
    ///
    /// `intern` resolves an X11 atom name to its numeric [`XAtom`] (`X_NONE` if unavailable),
    /// and `supported_atoms` supplies the atoms advertised in `_NET_SUPPORTED`.
    pub fn test_ewmh<F>(&mut self, mut intern: F, supported_atoms: &[XAtom])
    where
        F: FnMut(&str) -> XAtom,
    {
        self.ewmh = EwmhAtoms::default();
        self.ewmh.net_wm_supported = intern(ATOM_NET_SUPPORTED);
        if self.ewmh.net_wm_supported == X_NONE || supported_atoms.is_empty() {
            return;
        }

        let supported: HashSet<XAtom> = supported_atoms.iter().copied().collect();
        let probe = |name: &str, intern_fn: &mut F| -> XAtom {
            let atom = intern_fn(name);
            if atom != X_NONE && supported.contains(&atom) {
                atom
            } else {
                X_NONE
            }
        };

        self.ewmh.net_wm_window_type = probe(ATOM_NET_WM_WINDOW_TYPE, &mut intern);
        self.ewmh.net_wm_window_type_normal = probe(ATOM_NET_WM_WINDOW_TYPE_NORMAL, &mut intern);
        self.ewmh.net_wm_window_type_utility = probe(ATOM_NET_WM_WINDOW_TYPE_UTILITY, &mut intern);

        self.ewmh.net_wm_state = probe(ATOM_NET_WM_STATE, &mut intern);
        self.ewmh.net_wm_state_fullscreen = probe(ATOM_NET_WM_STATE_FULLSCREEN, &mut intern);
        self.ewmh.net_wm_stays_on_top = probe(ATOM_NET_WM_STAYS_ON_TOP, &mut intern);
        self.ewmh.net_wm_state_above = probe(ATOM_NET_WM_STATE_ABOVE, &mut intern);

        self.ewmh.net_wm_window_opacity = probe(ATOM_NET_WM_WINDOW_OPACITY, &mut intern);
        self.ewmh.net_wm_pid = probe(ATOM_NET_WM_PID, &mut intern);
        self.ewmh.net_workarea = probe(ATOM_NET_WORKAREA, &mut intern);
    }

    /// Computes `(left_shift, right_shift)` from a 32-bit channel mask (`getShifts()`).
    pub const fn get_shifts(mut mask: u32) -> (i32, i32) {
        let mut left_shift = 0i32;
        while left_shift < 32 && (mask & 1) == 0 {
            mask >>= 1;
            left_shift += 1;
        }
        let mut right_shift = 8i32;
        while (mask & 1) != 0 {
            mask >>= 1;
            right_shift -= 1;
        }
        if right_shift < 0 {
            left_shift -= right_shift;
            right_shift = 0;
        }
        (left_shift, right_shift)
    }

    /// Generates the 255-entry inverse 8 bpp DirectColor palette used when `depth == 8`.
    ///
    /// Mirrors the `XColor pColors[255]` setup in `X11Display::X11Display`, returning
    /// `(pixel_index, red_16, green_16, blue_16)` tuples for indices `0..255`.
    pub fn build_8bpp_palette(&self) -> Vec<(u8, u16, u16, u16)> {
        let mut palette = Vec::with_capacity(255);
        for i in 0u16..255 {
            let pixel = (254 - i) as u8;
            let red = (Self::shl_u32(
                Self::shr_u32(u32::from(i), self.red_left_shift),
                self.red_right_shift + 8,
            )) as u16;
            let green = (Self::shl_u32(
                Self::shr_u32(u32::from(i), self.green_left_shift),
                self.green_right_shift + 8,
            )) as u16;
            let blue = (Self::shl_u32(
                Self::shr_u32(u32::from(i), self.blue_left_shift),
                self.blue_right_shift + 8,
            )) as u16;
            palette.push((pixel, red, green, blue));
        }
        palette
    }

    #[inline]
    const fn shr_u32(val: u32, shift: i32) -> u32 {
        if shift < 0 || shift >= 32 {
            0
        } else {
            val >> (shift as u32)
        }
    }

    #[inline]
    const fn shl_u32(val: u32, shift: i32) -> u32 {
        if shift < 0 || shift >= 32 {
            0
        } else {
            val << (shift as u32)
        }
    }

    /// Packs 8-bit RGB channels into a native pixel value (`putPixel<type>`).
    #[inline]
    fn put_pixel_u32(&self, r: u8, g: u8, b: u8) -> u32 {
        Self::shl_u32(
            Self::shr_u32(u32::from(r), self.red_right_shift),
            self.red_left_shift,
        ) | Self::shl_u32(
            Self::shr_u32(u32::from(g), self.green_right_shift),
            self.green_left_shift,
        ) | Self::shl_u32(
            Self::shr_u32(u32::from(b), self.blue_right_shift),
            self.blue_left_shift,
        )
    }

    /// Alpha-blends premultiplied `(r, g, b, a)` over an existing packed pixel `v`
    /// (`blendPixel<type>`).
    #[inline]
    fn blend_pixel_u32(&self, v: u32, r: u8, g: u8, b: u8, a: u8) -> u32 {
        let inv_a = 255u16 - u16::from(a);

        let bg_r = (Self::shl_u32(Self::shr_u32(v, self.red_left_shift), self.red_right_shift)
            & 0xFF) as u16;
        let red = (u16::from(r) + (bg_r * inv_a) / 255) as u8;

        let bg_g = (Self::shl_u32(
            Self::shr_u32(v, self.green_left_shift),
            self.green_right_shift,
        ) & 0xFF) as u16;
        let green = (u16::from(g) + (bg_g * inv_a) / 255) as u8;

        let bg_b = (Self::shl_u32(
            Self::shr_u32(v, self.blue_left_shift),
            self.blue_right_shift,
        ) & 0xFF) as u16;
        let blue = (u16::from(b) + (bg_b * inv_a) / 255) as u8;

        self.put_pixel_u32(red, green, blue)
    }

    /// 8 bpp version of `blendPixel` (`blendPixel8`).
    pub fn blend_pixel8(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, a: u8) {
        if let Some(p) = pixel.first_mut() {
            let fg_bg = u32::from(255u8.wrapping_sub(*p));
            let blended = self.blend_pixel_u32(fg_bg, r, g, b, a) as u8;
            *p = 255u8.wrapping_sub(blended);
        }
    }

    /// 16 bpp MSB-first version of `blendPixel` (`blendPixel16MSB`).
    pub fn blend_pixel16_msb(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, a: u8) {
        if pixel.len() < 2 {
            return;
        }
        let value = u16::from_be_bytes([pixel[0], pixel[1]]);
        let blended = self.blend_pixel_u32(u32::from(value), r, g, b, a) as u16;
        let bytes = blended.to_be_bytes();
        pixel[0] = bytes[0];
        pixel[1] = bytes[1];
    }

    /// 16 bpp LSB-first version of `blendPixel` (`blendPixel16LSB`).
    pub fn blend_pixel16_lsb(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, a: u8) {
        if pixel.len() < 2 {
            return;
        }
        let value = u16::from_le_bytes([pixel[0], pixel[1]]);
        let blended = self.blend_pixel_u32(u32::from(value), r, g, b, a) as u16;
        let bytes = blended.to_le_bytes();
        pixel[0] = bytes[0];
        pixel[1] = bytes[1];
    }

    /// 24/32 bpp MSB-first version of `blendPixel` (`blendPixel32MSB`).
    pub fn blend_pixel32_msb(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, a: u8) {
        if pixel.len() < 4 {
            return;
        }
        let value = u32::from_be_bytes([pixel[0], pixel[1], pixel[2], pixel[3]]);
        let blended = self.blend_pixel_u32(value, r, g, b, a);
        pixel[..4].copy_from_slice(&blended.to_be_bytes());
    }

    /// 24/32 bpp LSB-first version of `blendPixel` (`blendPixel32LSB`).
    pub fn blend_pixel32_lsb(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, a: u8) {
        if pixel.len() < 4 {
            return;
        }
        let value = u32::from_le_bytes([pixel[0], pixel[1], pixel[2], pixel[3]]);
        let blended = self.blend_pixel_u32(value, r, g, b, a);
        pixel[..4].copy_from_slice(&blended.to_le_bytes());
    }

    /// 8 bpp version of `putPixel` (`putPixel8`).
    pub fn put_pixel8(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, _a: u8) {
        if let Some(p) = pixel.first_mut() {
            *p = 255u8.wrapping_sub(self.put_pixel_u32(r, g, b) as u8);
        }
    }

    /// 16 bpp MSB-first version of `putPixel` (`putPixel16MSB`).
    pub fn put_pixel16_msb(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, _a: u8) {
        if pixel.len() < 2 {
            return;
        }
        let value = self.put_pixel_u32(r, g, b) as u16;
        pixel[..2].copy_from_slice(&value.to_be_bytes());
    }

    /// 16 bpp LSB-first version of `putPixel` (`putPixel16LSB`).
    pub fn put_pixel16_lsb(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, _a: u8) {
        if pixel.len() < 2 {
            return;
        }
        let value = self.put_pixel_u32(r, g, b) as u16;
        pixel[..2].copy_from_slice(&value.to_le_bytes());
    }

    /// 24/32 bpp MSB-first version of `putPixel` (`putPixel32MSB`).
    pub fn put_pixel32_msb(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, _a: u8) {
        if pixel.len() < 4 {
            return;
        }
        let value = self.put_pixel_u32(r, g, b);
        pixel[..4].copy_from_slice(&value.to_be_bytes());
    }

    /// 24/32 bpp LSB-first version of `putPixel` (`putPixel32LSB`).
    pub fn put_pixel32_lsb(&self, pixel: &mut [u8], r: u8, g: u8, b: u8, _a: u8) {
        if pixel.len() < 4 {
            return;
        }
        let value = self.put_pixel_u32(r, g, b);
        pixel[..4].copy_from_slice(&value.to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_shifts_matches_standard_masks() {
        assert_eq!(X11Display::get_shifts(0x00FF_0000), (16, 0));
        assert_eq!(X11Display::get_shifts(0x0000_FF00), (8, 0));
        assert_eq!(X11Display::get_shifts(0x0000_00FF), (0, 0));

        // RGB565
        assert_eq!(X11Display::get_shifts(0xF800), (11, 3));
        assert_eq!(X11Display::get_shifts(0x07E0), (5, 2));
        assert_eq!(X11Display::get_shifts(0x001F), (0, 3));

        // >8-bit mask clamps right shift to 0 and advances left shift
        assert_eq!(X11Display::get_shifts(0x03FF), (2, 0));
        // Zero mask stays safe
        assert_eq!(X11Display::get_shifts(0), (32, 8));
    }

    #[test]
    fn put_and_blend_32bpp_lsb_and_msb() {
        let lsb = X11Display::new(X11DisplayConfig {
            depth: 32,
            byte_order: XByteOrder::LsbFirst,
            masks: XVisualMasks::XRGB8888,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(lsb.get_pixel_size(), 4);
        assert_eq!(lsb.get_pixel_value(0x12, 0x34, 0x56), 0x0012_3456);

        let mut buf = [0u8; 4];
        (lsb.get_put_pixel())(&lsb, &mut buf, 0x80, 0x40, 0x20, 0xFF);
        assert_eq!(buf, [0x20, 0x40, 0x80, 0x00]);

        // Blend premultiplied foreground (r=64, g=0, b=0, a=128) over (128, 64, 32).
        // inv_a = 127 => bg contribution = (bg * 127) / 255.
        (lsb.get_blend_pixel())(&lsb, &mut buf, 64, 0, 0, 128);
        assert_eq!(buf[2], 64 + ((128u16 * 127) / 255) as u8);
        assert_eq!(buf[1], ((64u16 * 127) / 255) as u8);
        assert_eq!(buf[0], ((32u16 * 127) / 255) as u8);

        let msb = X11Display::new(X11DisplayConfig {
            depth: 24,
            byte_order: XByteOrder::MsbFirst,
            masks: XVisualMasks::XRGB8888,
            ..Default::default()
        })
        .unwrap();
        let mut msb_buf = [0u8; 4];
        (msb.get_put_pixel())(&msb, &mut msb_buf, 0x11, 0x22, 0x33, 0xFF);
        assert_eq!(msb_buf, [0x00, 0x11, 0x22, 0x33]);
    }

    #[test]
    fn put_16bpp_and_8bpp_and_unsupported_depth() {
        let rgb565 = X11Display::new(X11DisplayConfig {
            depth: 16,
            byte_order: XByteOrder::LsbFirst,
            masks: XVisualMasks::RGB565,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(rgb565.get_pixel_size(), 2);
        let mut px16 = [0u8; 2];
        (rgb565.get_put_pixel())(&rgb565, &mut px16, 0xFF, 0x00, 0xFF, 0xFF);
        assert_eq!(u16::from_le_bytes(px16), 0xF81F);

        let depth8 = X11Display::new(X11DisplayConfig {
            depth: 8,
            byte_order: XByteOrder::LsbFirst,
            masks: XVisualMasks::RGB332,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(depth8.get_pixel_size(), 1);
        assert_eq!(depth8.get_pixel_value(0xFF, 0xFF, 0xFF), 0);
        let mut px8 = [0u8; 1];
        (depth8.get_put_pixel())(&depth8, &mut px8, 0, 0, 0, 0);
        assert_eq!(px8[0], 255);
        assert_eq!(depth8.build_8bpp_palette().len(), 255);

        let err = X11Display::new(X11DisplayConfig {
            depth: 12,
            ..Default::default()
        })
        .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
    }

    #[test]
    fn test_ewmh_probes_supported_and_missing_atoms() {
        let mut disp = X11Display::default();
        let intern = |name: &str| -> XAtom {
            match name {
                ATOM_NET_SUPPORTED => 1,
                ATOM_NET_WM_WINDOW_TYPE => 2,
                ATOM_NET_WM_WINDOW_TYPE_NORMAL => 3,
                ATOM_NET_WM_WINDOW_TYPE_UTILITY => 4,
                ATOM_NET_WM_STATE => 5,
                ATOM_NET_WM_STATE_FULLSCREEN => 6,
                ATOM_NET_WM_STAYS_ON_TOP => 7,
                ATOM_NET_WM_STATE_ABOVE => 8,
                ATOM_NET_WM_WINDOW_OPACITY => 9,
                ATOM_NET_WM_PID => 10,
                ATOM_NET_WORKAREA => 11,
                _ => X_NONE,
            }
        };

        disp.test_ewmh(intern, &[2, 4, 5, 6, 8, 11]);
        assert_eq!(disp.ewmh.net_wm_supported, 1);
        assert_eq!(disp.ewmh.net_wm_window_type, 2);
        assert_eq!(disp.ewmh.net_wm_window_type_normal, X_NONE);
        assert_eq!(disp.ewmh.net_wm_window_type_utility, 4);
        assert_eq!(disp.ewmh.net_wm_state, 5);
        assert_eq!(disp.ewmh.net_wm_state_fullscreen, 6);
        assert_eq!(disp.ewmh.net_wm_stays_on_top, X_NONE);
        assert_eq!(disp.ewmh.net_wm_state_above, 8);
        assert_eq!(disp.ewmh.net_wm_window_opacity, X_NONE);
        assert_eq!(disp.ewmh.net_wm_pid, X_NONE);
        assert_eq!(disp.ewmh.net_workarea, 11);
    }
}
