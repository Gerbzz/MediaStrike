//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/os_graphics.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/os_graphics.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with LGPL-2.1-or-later MediaStrike crate provenance.
//!
//! This module provides the OS-independent graphics abstraction (`OSGraphics`),
//! reference-counted graphics handle (`OSGraphicsPtr`), supporting skin/box/bitmap/window
//! traits (`SkinObject`, `SkinBox`, `GenericBitmapView`, `OSWindowTarget`), and a
//! self-contained pure-Rust BGRA software backing surface (`SoftwareGraphics`).

use std::cell::RefCell;
use std::rc::Rc;

use crate::prelude::*;

/// Minimum alpha threshold (strictly greater than zero) for a pixel to be considered visible.
pub const HIT_ALPHA_THRESHOLD: u8 = 0;

/// Unpacked `#RRGGBB` 24-bit color value (`uint32_t color` in upstream `OSGraphics`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct RgbColor(pub u32);

impl RgbColor {
    /// Construct from individual 8-bit red, green, and blue channels.
    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self(((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
    }

    /// Construct from an upstream `0x00RRGGBB` color integer.
    pub const fn from_u32(color: u32) -> Self {
        Self(color & 0x00FF_FFFF)
    }

    /// Red channel (`(color >> 16) & 0xff`).
    pub const fn red(self) -> u8 {
        ((self.0 >> 16) & 0xFF) as u8
    }

    /// Green channel (`(color >> 8) & 0xff`).
    pub const fn green(self) -> u8 {
        ((self.0 >> 8) & 0xFF) as u8
    }

    /// Blue channel (`color & 0xff`).
    pub const fn blue(self) -> u8 {
        (self.0 & 0xFF) as u8
    }

    /// Convert to an opaque `[B, G, R, A]` pixel matching VLC skins2's bitmap layout.
    pub const fn to_bgra(self) -> [u8; 4] {
        [self.blue(), self.green(), self.red(), 0xFF]
    }
}

/// Base trait mirroring upstream `SkinObject` (`modules/gui/skins2/src/skin_common.hpp`).
pub trait SkinObject {
    /// Opaque interface thread identifier corresponding to `intf_thread_t *getIntf() const`.
    fn intf_id(&self) -> usize {
        0
    }
}

/// Interface for rectangular objects mirroring upstream `Box` (`modules/gui/skins2/utils/position.hpp`).
pub trait SkinBox {
    /// Width of the rectangular object in pixels (`getWidth() const`).
    fn get_width(&self) -> i32;

    /// Height of the rectangular object in pixels (`getHeight() const`).
    fn get_height(&self) -> i32;
}

/// Read-only view of a bitmap mirroring upstream `GenericBitmap` (`generic_bitmap.hpp`).
///
/// Pixels are stored linearly in 4-byte `[B, G, R, A]` order.
pub trait GenericBitmapView: SkinBox {
    /// Linear pixel buffer in `[B, G, R, A]` byte order (`getData() const`).
    fn get_data(&self) -> &[u8];

    /// Number of animation frames in the bitmap (`getNbFrames() const`).
    fn get_nb_frames(&self) -> i32 {
        1
    }

    /// Frame rate in frames per second for animated bitmaps (`getFrameRate() const`).
    fn get_frame_rate(&self) -> i32 {
        0
    }

    /// Loop count for animated bitmaps (`getNbLoops() const`).
    fn get_nb_loops(&self) -> i32 {
        0
    }
}

/// Target window interface mirroring upstream `OSWindow` (`os_window.hpp`) for mask/blit operations.
pub trait OSWindowTarget {
    /// Apply a 1-bit-per-pixel visibility mask (`width x height`) to shape the window.
    fn apply_mask(&mut self, width: i32, height: i32, mask: &[bool]);

    /// Copy a BGRA region (`width x height` pixels, source `stride_bytes`) into the window at `(x_dest, y_dest)`.
    fn copy_bgra_region(
        &mut self,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        src_bgra: &[u8],
        src_stride_bytes: usize,
    );

    /// Mark a window rectangle as needing repaint (`invalidateRect`).
    fn invalidate_rect(&mut self, _x: i32, _y: i32, _w: i32, _h: i32) -> bool {
        true
    }
}

/// Parameters for `OSGraphics::clear`, matching upstream default arguments `(0, 0, -1, -1)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ClearParams {
    pub x_dest: i32,
    pub y_dest: i32,
    pub width: i32,
    pub height: i32,
}

impl Default for ClearParams {
    fn default() -> Self {
        Self {
            x_dest: 0,
            y_dest: 0,
            width: -1,
            height: -1,
        }
    }
}

/// Parameters for `OSGraphics::draw_graphics` and `OSGraphics::draw_bitmap`,
/// matching upstream default arguments `(0, 0, 0, 0, -1, -1)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct BlitParams {
    pub x_src: i32,
    pub y_src: i32,
    pub x_dest: i32,
    pub y_dest: i32,
    pub width: i32,
    pub height: i32,
}

impl Default for BlitParams {
    fn default() -> Self {
        Self {
            x_src: 0,
            y_src: 0,
            x_dest: 0,
            y_dest: 0,
            width: -1,
            height: -1,
        }
    }
}

/// OS-specific graphics surface interface (`class OSGraphics: public SkinObject, public Box`).
pub trait OSGraphics: SkinObject + SkinBox {
    /// Clear the graphics (`clear(xDest = 0, yDest = 0, width = -1, height = -1)`).
    ///
    /// Negative `width` or `height` values expand to the remaining surface extent from `(x_dest, y_dest)`.
    fn clear(&mut self, x_dest: i32, y_dest: i32, width: i32, height: i32);

    /// Clear the entire graphics surface using upstream default arguments `(0, 0, -1, -1)`.
    fn clear_all(&mut self) {
        self.clear(0, 0, -1, -1);
    }

    /// Draw another `OSGraphics` surface onto this one (`drawGraphics`).
    fn draw_graphics(
        &mut self,
        graphics: &dyn OSGraphics,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    );

    /// Render a bitmap onto this graphics surface (`drawBitmap`).
    ///
    /// When `blend` is `true`, source alpha is composited over the destination pixels.
    #[allow(clippy::too_many_arguments)]
    fn draw_bitmap(
        &mut self,
        bitmap: &dyn GenericBitmapView,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        blend: bool,
    );

    /// Draw a filled rectangle on the graphics (`color` is `#RRGGBB`).
    fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32);

    /// Draw an empty 1px-bordered rectangle on the graphics (`color` is `#RRGGBB`).
    fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32);

    /// Set the shape of a window with the visibility mask of this graphics (`applyMaskToWindow`).
    fn apply_mask_to_window(&mut self, window: &mut dyn OSWindowTarget);

    /// Copy a region of the graphics onto a window (`copyToWindow`).
    fn copy_to_window(
        &mut self,
        window: &mut dyn OSWindowTarget,
        x_src: i32,
        y_src: i32,
        width: i32,
        height: i32,
        x_dest: i32,
        y_dest: i32,
    );

    /// Tell whether the pixel at `(x, y)` is visible (`hit(x, y) const`).
    fn hit(&self, x: i32, y: i32) -> bool;

    /// Read-only access to the underlying `[B, G, R, A]` pixel buffer.
    fn pixels_bgra(&self) -> &[u8];

    /// Read the `[B, G, R, A]` pixel at `(x, y)` if inside surface bounds.
    fn pixel_at(&self, x: i32, y: i32) -> Option<[u8; 4]> {
        let off = pixel_byte_offset(self.get_width(), self.get_height(), x, y)?;
        let data = self.pixels_bgra();
        let slice = data.get(off..off + 4)?;
        Some([slice[0], slice[1], slice[2], slice[3]])
    }
}

/// Reference-counted pointer to an `OSGraphics` instance (`typedef CountedPtr<OSGraphics> OSGraphicsPtr;`).
pub type OSGraphicsPtr = Rc<RefCell<dyn OSGraphics>>;

/// Clipped blit coordinates computed from potentially negative offsets and `-1` extents.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ClippedBlit {
    pub x_src: i32,
    pub y_src: i32,
    pub x_dest: i32,
    pub y_dest: i32,
    pub width: i32,
    pub height: i32,
}

/// Clipped single-surface rectangle.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ClippedRect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

/// Normalize and clip a single rectangle against a surface of `(surf_w, surf_h)`.
///
/// When `allow_negative_extent` is `true`, negative `width` or `height` expands to the
/// remaining extent from `(left, top)` (mirroring `clear(..., width = -1, height = -1)`).
pub fn clip_surface_rect(
    surf_w: i32,
    surf_h: i32,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    allow_negative_extent: bool,
) -> Option<ClippedRect> {
    if surf_w <= 0 || surf_h <= 0 {
        return None;
    }

    let sw = surf_w as i64;
    let sh = surf_h as i64;
    let x0 = left as i64;
    let y0 = top as i64;

    let raw_w = if allow_negative_extent && width < 0 {
        sw - x0
    } else {
        width as i64
    };
    let raw_h = if allow_negative_extent && height < 0 {
        sh - y0
    } else {
        height as i64
    };

    if raw_w <= 0 || raw_h <= 0 {
        return None;
    }

    let x1 = x0.max(0);
    let y1 = y0.max(0);
    let x2 = (x0 + raw_w).min(sw);
    let y2 = (y0 + raw_h).min(sh);

    let cw = x2 - x1;
    let ch = y2 - y1;
    if cw <= 0 || ch <= 0 {
        return None;
    }

    Some(ClippedRect {
        left: x1 as i32,
        top: y1 as i32,
        width: cw as i32,
        height: ch as i32,
    })
}

/// Normalize and clip a source-to-destination blit rectangle.
///
/// Negative `width` or `height` values expand to the remaining source dimensions
/// (`src_w - x_src`, `src_h - y_src`).
#[allow(clippy::too_many_arguments)]
pub fn clip_blit_rects(
    src_w: i32,
    src_h: i32,
    dst_w: i32,
    dst_h: i32,
    x_src: i32,
    y_src: i32,
    x_dest: i32,
    y_dest: i32,
    width: i32,
    height: i32,
) -> Option<ClippedBlit> {
    if src_w <= 0 || src_h <= 0 || dst_w <= 0 || dst_h <= 0 {
        return None;
    }

    let mut sx = x_src as i64;
    let mut sy = y_src as i64;
    let mut dx = x_dest as i64;
    let mut dy = y_dest as i64;
    let mut w = if width < 0 {
        (src_w as i64) - sx
    } else {
        width as i64
    };
    let mut h = if height < 0 {
        (src_h as i64) - sy
    } else {
        height as i64
    };

    if w <= 0 || h <= 0 {
        return None;
    }

    if sx < 0 {
        let delta = -sx;
        sx = 0;
        dx += delta;
        w -= delta;
    }
    if sy < 0 {
        let delta = -sy;
        sy = 0;
        dy += delta;
        h -= delta;
    }
    if dx < 0 {
        let delta = -dx;
        dx = 0;
        sx += delta;
        w -= delta;
    }
    if dy < 0 {
        let delta = -dy;
        dy = 0;
        sy += delta;
        h -= delta;
    }

    let max_w_src = (src_w as i64) - sx;
    let max_w_dst = (dst_w as i64) - dx;
    w = w.min(max_w_src).min(max_w_dst);

    let max_h_src = (src_h as i64) - sy;
    let max_h_dst = (dst_h as i64) - dy;
    h = h.min(max_h_src).min(max_h_dst);

    if w <= 0 || h <= 0 {
        return None;
    }

    Some(ClippedBlit {
        x_src: sx as i32,
        y_src: sy as i32,
        x_dest: dx as i32,
        y_dest: dy as i32,
        width: w as i32,
        height: h as i32,
    })
}

/// Composite one `[B, G, R, A]` pixel `src` over `dst` using integer Porter-Duff source-over blending.
#[inline]
pub fn blend_bgra_pixel(dst: [u8; 4], src: [u8; 4]) -> [u8; 4] {
    let sa = src[3] as u32;
    if sa == 0 {
        return dst;
    }
    if sa == 255 {
        return src;
    }
    let inv = 255 - sa;
    let b = ((src[0] as u32 * sa + dst[0] as u32 * inv + 127) / 255) as u8;
    let g = ((src[1] as u32 * sa + dst[1] as u32 * inv + 127) / 255) as u8;
    let r = ((src[2] as u32 * sa + dst[2] as u32 * inv + 127) / 255) as u8;
    let a = (sa + (dst[3] as u32 * inv + 127) / 255).min(255) as u8;
    [b, g, r, a]
}

/// Software BGRA bitmap implementing `GenericBitmapView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SoftwareBitmap {
    width: i32,
    height: i32,
    nb_frames: i32,
    frame_rate: i32,
    nb_loops: i32,
    data: Vec<u8>,
}

impl SoftwareBitmap {
    /// Create a zero-initialized BGRA bitmap of `width x height` pixels.
    pub fn try_new(width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "bitmap dimensions must be non-negative: {width}x{height}"
            )));
        }
        let len = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            width,
            height,
            nb_frames: 1,
            frame_rate: 0,
            nb_loops: 0,
            data: vec![0; len],
        })
    }

    /// Create a BGRA bitmap from an existing `[B, G, R, A]` buffer.
    pub fn from_bgra(width: i32, height: i32, data: Vec<u8>) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "bitmap dimensions must be non-negative: {width}x{height}"
            )));
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or(VlcError::NoMem)?;
        if data.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "expected {expected} BGRA bytes for {width}x{height}, got {}",
                data.len()
            )));
        }
        Ok(Self {
            width,
            height,
            nb_frames: 1,
            frame_rate: 0,
            nb_loops: 0,
            data,
        })
    }

    /// Set a single `[B, G, R, A]` pixel if `(x, y)` is in bounds.
    pub fn set_pixel(&mut self, x: i32, y: i32, bgra: [u8; 4]) {
        if let Some(off) = pixel_byte_offset(self.width, self.height, x, y) {
            self.data[off..off + 4].copy_from_slice(&bgra);
        }
    }
}

impl SkinBox for SoftwareBitmap {
    fn get_width(&self) -> i32 {
        self.width
    }

    fn get_height(&self) -> i32 {
        self.height
    }
}

impl GenericBitmapView for SoftwareBitmap {
    fn get_data(&self) -> &[u8] {
        &self.data
    }

    fn get_nb_frames(&self) -> i32 {
        self.nb_frames
    }

    fn get_frame_rate(&self) -> i32 {
        self.frame_rate
    }

    fn get_nb_loops(&self) -> i32 {
        self.nb_loops
    }
}

/// Pure-Rust software implementation of `OSGraphics` backed by a linear `[B, G, R, A]` buffer.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SoftwareGraphics {
    intf_id: usize,
    width: i32,
    height: i32,
    data: Vec<u8>,
}

impl SoftwareGraphics {
    /// Allocate a transparent BGRA graphics surface of `width x height`.
    pub fn try_new(intf_id: usize, width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "graphics dimensions must be non-negative: {width}x{height}"
            )));
        }
        let len = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            intf_id,
            width,
            height,
            data: vec![0; len],
        })
    }

    /// Construct a surface wrapped in `OSGraphicsPtr` (`Rc<RefCell<dyn OSGraphics>>`).
    pub fn new_ptr(intf_id: usize, width: i32, height: i32) -> VlcResult<OSGraphicsPtr> {
        Ok(Rc::new(RefCell::new(Self::try_new(intf_id, width, height)?)))
    }

    #[inline]
    fn put_pixel_unchecked(&mut self, x: i32, y: i32, bgra: [u8; 4]) {
        if let Some(off) = pixel_byte_offset(self.width, self.height, x, y) {
            self.data[off..off + 4].copy_from_slice(&bgra);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn blit_from_slice(
        &mut self,
        src_data: &[u8],
        src_w: i32,
        src_h: i32,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        blend: bool,
    ) {
        let Some(clip) = clip_blit_rects(
            src_w, src_h, self.width, self.height, x_src, y_src, x_dest, y_dest, width, height,
        ) else {
            return;
        };

        let expected_src = (src_w as usize).saturating_mul(src_h as usize).saturating_mul(4);
        if src_data.len() < expected_src {
            return;
        }

        for row in 0..clip.height {
            let sy = clip.y_src + row;
            let dy = clip.y_dest + row;
            let Some(src_row_start) = pixel_byte_offset(src_w, src_h, clip.x_src, sy) else {
                continue;
            };
            let Some(dst_row_start) = pixel_byte_offset(self.width, self.height, clip.x_dest, dy)
            else {
                continue;
            };
            let row_bytes = (clip.width as usize) * 4;
            if !blend {
                self.data[dst_row_start..dst_row_start + row_bytes]
                    .copy_from_slice(&src_data[src_row_start..src_row_start + row_bytes]);
            } else {
                for col in 0..clip.width as usize {
                    let s = src_row_start + col * 4;
                    let d = dst_row_start + col * 4;
                    let dst_px = [
                        self.data[d],
                        self.data[d + 1],
                        self.data[d + 2],
                        self.data[d + 3],
                    ];
                    let src_px = [
                        src_data[s],
                        src_data[s + 1],
                        src_data[s + 2],
                        src_data[s + 3],
                    ];
                    let out = blend_bgra_pixel(dst_px, src_px);
                    self.data[d..d + 4].copy_from_slice(&out);
                }
            }
        }
    }
}

impl SkinObject for SoftwareGraphics {
    fn intf_id(&self) -> usize {
        self.intf_id
    }
}

impl SkinBox for SoftwareGraphics {
    fn get_width(&self) -> i32 {
        self.width
    }

    fn get_height(&self) -> i32 {
        self.height
    }
}

impl OSGraphics for SoftwareGraphics {
    fn clear(&mut self, x_dest: i32, y_dest: i32, width: i32, height: i32) {
        let Some(rect) =
            clip_surface_rect(self.width, self.height, x_dest, y_dest, width, height, true)
        else {
            return;
        };
        let row_bytes = (rect.width as usize) * 4;
        for row in 0..rect.height {
            if let Some(off) = pixel_byte_offset(self.width, self.height, rect.left, rect.top + row)
            {
                self.data[off..off + row_bytes].fill(0);
            }
        }
    }

    fn draw_graphics(
        &mut self,
        graphics: &dyn OSGraphics,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    ) {
        self.blit_from_slice(
            graphics.pixels_bgra(),
            graphics.get_width(),
            graphics.get_height(),
            x_src,
            y_src,
            x_dest,
            y_dest,
            width,
            height,
            false,
        );
    }

    fn draw_bitmap(
        &mut self,
        bitmap: &dyn GenericBitmapView,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        blend: bool,
    ) {
        self.blit_from_slice(
            bitmap.get_data(),
            bitmap.get_width(),
            bitmap.get_height(),
            x_src,
            y_src,
            x_dest,
            y_dest,
            width,
            height,
            blend,
        );
    }

    fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        let Some(rect) =
            clip_surface_rect(self.width, self.height, left, top, width, height, false)
        else {
            return;
        };
        let bgra = RgbColor::from_u32(color).to_bgra();
        for row in 0..rect.height {
            let y = rect.top + row;
            for col in 0..rect.width {
                self.put_pixel_unchecked(rect.left + col, y, bgra);
            }
        }
    }

    fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        if width <= 0 || height <= 0 || self.width <= 0 || self.height <= 0 {
            return;
        }
        let bgra = RgbColor::from_u32(color).to_bgra();
        let right = (left as i64) + (width as i64) - 1;
        let bottom = (top as i64) + (height as i64) - 1;

        let x_start = (left as i64).max(0);
        let x_end = right.min((self.width as i64) - 1);
        if x_start <= x_end {
            if top >= 0 && top < self.height {
                for x in x_start..=x_end {
                    self.put_pixel_unchecked(x as i32, top, bgra);
                }
            }
            if bottom >= 0 && bottom < self.height as i64 && bottom != top as i64 {
                for x in x_start..=x_end {
                    self.put_pixel_unchecked(x as i32, bottom as i32, bgra);
                }
            }
        }

        let y_start = (top as i64).max(0);
        let y_end = bottom.min((self.height as i64) - 1);
        if y_start <= y_end {
            if left >= 0 && left < self.width {
                for y in y_start..=y_end {
                    self.put_pixel_unchecked(left, y as i32, bgra);
                }
            }
            if right >= 0 && right < self.width as i64 && right != left as i64 {
                for y in y_start..=y_end {
                    self.put_pixel_unchecked(right as i32, y as i32, bgra);
                }
            }
        }
    }

    fn apply_mask_to_window(&mut self, window: &mut dyn OSWindowTarget) {
        let mut mask = Vec::with_capacity((self.width as usize).saturating_mul(self.height as usize));
        for px in self.data.chunks_exact(4) {
            mask.push(px[3] > HIT_ALPHA_THRESHOLD);
        }
        window.apply_mask(self.width, self.height, &mask);
    }

    fn copy_to_window(
        &mut self,
        window: &mut dyn OSWindowTarget,
        x_src: i32,
        y_src: i32,
        width: i32,
        height: i32,
        x_dest: i32,
        y_dest: i32,
    ) {
        let Some(src_rect) =
            clip_surface_rect(self.width, self.height, x_src, y_src, width, height, false)
        else {
            return;
        };
        let dx = ((x_dest as i64) + (src_rect.left as i64) - (x_src as i64))
            .clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        let dy = ((y_dest as i64) + (src_rect.top as i64) - (y_src as i64))
            .clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        let stride = (self.width as usize) * 4;
        if let Some(off) = pixel_byte_offset(self.width, self.height, src_rect.left, src_rect.top) {
            window.copy_bgra_region(
                dx,
                dy,
                src_rect.width,
                src_rect.height,
                &self.data[off..],
                stride,
            );
        }
    }

    fn hit(&self, x: i32, y: i32) -> bool {
        self.pixel_at(x, y)
            .is_some_and(|px| px[3] > HIT_ALPHA_THRESHOLD)
    }

    fn pixels_bgra(&self) -> &[u8] {
        &self.data
    }
}

/// Pure-Rust software window surface implementing `OSWindowTarget` for offscreen verification.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SoftwareWindowSurface {
    pub width: i32,
    pub height: i32,
    pub mask: Vec<bool>,
    pub pixels: Vec<u8>,
    pub invalidated: Vec<ClippedRect>,
}

impl SoftwareWindowSurface {
    /// Allocate a window backing surface of `width x height`.
    pub fn try_new(width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "window dimensions must be non-negative: {width}x{height}"
            )));
        }
        let px_count = (width as usize)
            .checked_mul(height as usize)
            .ok_or(VlcError::NoMem)?;
        let bytes = px_count.checked_mul(4).ok_or(VlcError::NoMem)?;
        Ok(Self {
            width,
            height,
            mask: vec![true; px_count],
            pixels: vec![0; bytes],
            invalidated: Vec::new(),
        })
    }
}

impl OSWindowTarget for SoftwareWindowSurface {
    fn apply_mask(&mut self, width: i32, height: i32, mask: &[bool]) {
        if width <= 0 || height <= 0 || self.width <= 0 || self.height <= 0 {
            return;
        }
        let copy_w = width.min(self.width);
        let copy_h = height.min(self.height);
        for y in 0..copy_h {
            for x in 0..copy_w {
                let s_idx = (y as usize) * (width as usize) + (x as usize);
                let d_idx = (y as usize) * (self.width as usize) + (x as usize);
                if let (Some(&bit), Some(dst)) = (mask.get(s_idx), self.mask.get_mut(d_idx)) {
                    *dst = bit;
                }
            }
        }
    }

    fn copy_bgra_region(
        &mut self,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        src_bgra: &[u8],
        src_stride_bytes: usize,
    ) {
        if width <= 0 || height <= 0 || self.width <= 0 || self.height <= 0 {
            return;
        }
        for row in 0..height {
            let dy = y_dest + row;
            if dy < 0 || dy >= self.height {
                continue;
            }
            let src_row_off = (row as usize).saturating_mul(src_stride_bytes);
            for col in 0..width {
                let dx = x_dest + col;
                if dx < 0 || dx >= self.width {
                    continue;
                }
                let s_off = src_row_off + (col as usize) * 4;
                if s_off + 4 > src_bgra.len() {
                    continue;
                }
                if let Some(d_off) = pixel_byte_offset(self.width, self.height, dx, dy) {
                    self.pixels[d_off..d_off + 4].copy_from_slice(&src_bgra[s_off..s_off + 4]);
                }
            }
        }
    }

    fn invalidate_rect(&mut self, x: i32, y: i32, w: i32, h: i32) -> bool {
        if let Some(rect) = clip_surface_rect(self.width, self.height, x, y, w, h, false) {
            self.invalidated.push(rect);
            true
        } else {
            false
        }
    }
}

#[inline]
fn pixel_byte_offset(width: i32, height: i32, x: i32, y: i32) -> Option<usize> {
    if x < 0 || y < 0 || x >= width || y >= height || width <= 0 || height <= 0 {
        return None;
    }
    let idx = (y as usize)
        .checked_mul(width as usize)?
        .checked_add(x as usize)?;
    idx.checked_mul(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_draw_rect_clear_and_hit_testing() {
        let mut gfx = SoftwareGraphics::try_new(42, 8, 6).expect("valid surface");
        assert_eq!(gfx.intf_id(), 42);
        assert_eq!(gfx.get_width(), 8);
        assert_eq!(gfx.get_height(), 6);
        assert!(!gfx.hit(2, 2));

        // Fill 4x3 region with #123456 -> BGRA [0x56, 0x34, 0x12, 0xFF]
        gfx.fill_rect(1, 1, 4, 3, 0x0012_3456);
        assert!(gfx.hit(1, 1));
        assert!(gfx.hit(4, 3));
        assert!(!gfx.hit(5, 3));
        assert_eq!(gfx.pixel_at(2, 2), Some([0x56, 0x34, 0x12, 0xFF]));

        // Clear a sub-region using negative width/height default semantics from (3, 2)
        gfx.clear(3, 2, -1, -1);
        assert!(!gfx.hit(3, 2));
        assert!(!gfx.hit(4, 3));
        assert!(gfx.hit(2, 2));

        // Draw empty border rectangle clipped partially outside left edge
        gfx.draw_rect(-1, 0, 4, 4, 0x00FF_0080);
        assert_eq!(gfx.pixel_at(0, 0), Some([0x80, 0x00, 0xFF, 0xFF]));
        assert_eq!(gfx.pixel_at(2, 3), Some([0x80, 0x00, 0xFF, 0xFF]));
        // Interior pixel (1, 2) remains from previous fill_rect
        assert_eq!(gfx.pixel_at(1, 2), Some([0x56, 0x34, 0x12, 0xFF]));
    }

    #[test]
    fn draw_bitmap_blending_and_draw_graphics_clipping() {
        let mut dst = SoftwareGraphics::try_new(1, 6, 6).expect("dst");
        dst.fill_rect(0, 0, 6, 6, 0x0000_00C8); // B=200, G=0, R=0, A=255

        let mut bmp = SoftwareBitmap::try_new(4, 4).expect("bmp");
        // Semi-transparent red pixel (alpha ~ 50%: 128) at (1, 1)
        bmp.set_pixel(1, 1, [0, 0, 255, 128]);
        // Fully transparent pixel at (0, 0)
        bmp.set_pixel(0, 0, [255, 255, 255, 0]);

        dst.draw_bitmap(&bmp, 0, 0, 2, 2, -1, -1, true);
        // (2, 2) received transparent source pixel -> unchanged
        assert_eq!(dst.pixel_at(2, 2), Some([200, 0, 0, 255]));
        // (3, 3) blended source [0,0,255,128] over [200,0,0,255]
        let blended = dst.pixel_at(3, 3).expect("in bounds");
        assert_eq!(blended[3], 255);
        assert!(blended[2] > 120 && blended[2] < 135);
        assert!(blended[0] > 95 && blended[0] < 105);

        // Copy via draw_graphics into a new counted pointer surface with negative x_src
        let ptr: OSGraphicsPtr = SoftwareGraphics::new_ptr(1, 4, 4).expect("ptr");
        ptr.borrow_mut().draw_graphics(&dst, -1, 1, 0, 0, 4, 4);
        assert!(!ptr.borrow().hit(0, 0));
        assert!(ptr.borrow().hit(1, 0));
        assert_eq!(ptr.borrow().pixel_at(1, 0), Some([200, 0, 0, 255]));
    }

    #[test]
    fn window_mask_and_copy_to_window() {
        let mut gfx = SoftwareGraphics::try_new(7, 4, 4).expect("gfx");
        gfx.fill_rect(1, 1, 2, 2, 0x00AA_BBCC);

        let mut win = SoftwareWindowSurface::try_new(4, 4).expect("win");
        gfx.apply_mask_to_window(&mut win);
        // (0,0) transparent -> false; (1,1) opaque -> true
        assert!(!win.mask[0]);
        assert!(win.mask[1 * 4 + 1]);
        assert!(win.mask[2 * 4 + 2]);
        assert!(!win.mask[3 * 4 + 3]);

        gfx.copy_to_window(&mut win, 1, 1, 2, 2, 0, 0);
        // Copied (1,1) -> window (0,0)
        assert_eq!(&win.pixels[0..4], &[0xCC, 0xBB, 0xAA, 0xFF]);
    }

    #[test]
    fn invalid_dimensions_return_vlc_error() {
        assert!(matches!(
            SoftwareGraphics::try_new(0, -1, 10),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            SoftwareBitmap::from_bgra(2, 2, vec![0; 8]),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
