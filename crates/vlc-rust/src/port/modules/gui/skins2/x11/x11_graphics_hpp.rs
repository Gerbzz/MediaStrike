//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/x11/x11_graphics.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/x11/x11_graphics.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with LGPL-2.1-or-later MediaStrike crate provenance.
//!
//! Provides the X11-oriented implementation (`X11Graphics`) of the skins2
//! `OSGraphics` abstraction using safe, self-contained pure-Rust models of
//! X11 `Pixmap`, `Region`, `GC`, `Window`, and `X11Display`.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

/// Minimum alpha value (strictly greater than zero) required for a bitmap pixel
/// to be included in the X11 transparency `Region` mask (`a > 0`).
pub const HIT_ALPHA_THRESHOLD: u8 = 0;

/// Default X11 visual color depth in bits per pixel.
pub const X11_DEFAULT_DEPTH: u8 = 24;

/// Default X11 `ZPixmap` pixel stride in bytes.
pub const X11_DEFAULT_PIXEL_SIZE: usize = 4;

/// Opaque X11 `Drawable` identifier (`Pixmap` or `Window`).
pub type Drawable = u64;

/// Opaque X11 `Pixmap` identifier.
pub type Pixmap = u64;

/// Opaque X11 `Window` identifier.
pub type Window = u64;

/// Opaque X11 `GC` (graphics context) identifier.
pub type Gc = u64;

/// Opaque X11 `Region` handle alias (`Region`).
pub type Region = X11Region;

/// X11 `XRectangle` alias.
pub type XRectangle = Rect2i;

static NEXT_X11_XID: AtomicU64 = AtomicU64::new(1);

fn allocate_xid() -> u64 {
    NEXT_X11_XID.fetch_add(1, Ordering::Relaxed)
}

/// XShape combine operation (`ShapeSet`, `ShapeUnion`, `ShapeIntersect`, `ShapeSubtract`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum X11ShapeOp {
    /// Replace the window shape with the supplied region (`ShapeSet`).
    Set,
    /// Union the supplied region into the window shape (`ShapeUnion`).
    Union,
    /// Intersect the supplied region with the window shape (`ShapeIntersect`).
    Intersect,
    /// Subtract the supplied region from the window shape (`ShapeSubtract`).
    Subtract,
}

/// Axis-aligned integer rectangle mirroring `rect` in `modules/gui/skins2/utils/position.hpp`
/// and Xlib `XRectangle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Rect2i {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect2i {
    /// Construct a rectangle from origin `(x, y)` and size `(width, height)`.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Construct a rectangle from half-open coordinates `[left, right) x [top, bottom)`.
    pub fn from_ltrb(left: i32, top: i32, right: i32, bottom: i32) -> Option<Self> {
        let w = (right as i64) - (left as i64);
        let h = (bottom as i64) - (top as i64);
        if w <= 0 || h <= 0 {
            return None;
        }
        Some(Self {
            x: left,
            y: top,
            width: w.clamp(0, i32::MAX as i64) as i32,
            height: h.clamp(0, i32::MAX as i64) as i32,
        })
    }

    /// Exclusive right edge (`x + width`).
    #[inline]
    pub const fn right(self) -> i64 {
        (self.x as i64) + (self.width as i64)
    }

    /// Exclusive bottom edge (`y + height`).
    #[inline]
    pub const fn bottom(self) -> i64 {
        (self.y as i64) + (self.height as i64)
    }

    /// Whether `(px, py)` lies inside this rectangle.
    #[inline]
    pub const fn contains(self, px: i32, py: i32) -> bool {
        if self.width <= 0 || self.height <= 0 {
            return false;
        }
        let x = px as i64;
        let y = py as i64;
        x >= self.x as i64 && x < self.right() && y >= self.y as i64 && y < self.bottom()
    }

    /// Whether two rectangles are disjoint (`rect::areDisjunct`).
    pub const fn are_disjunct(a: Self, b: Self) -> bool {
        if a.width <= 0 || a.height <= 0 || b.width <= 0 || b.height <= 0 {
            return true;
        }
        b.bottom() - 1 < a.y as i64
            || b.y as i64 > a.bottom() - 1
            || b.x as i64 > a.right() - 1
            || b.right() - 1 < a.x as i64
    }

    /// Compute the intersection of two rectangles (`rect::intersect`).
    pub fn intersect(a: Self, b: Self) -> Option<Self> {
        if Self::are_disjunct(a, b) {
            return None;
        }
        let left = (a.x as i64).max(b.x as i64);
        let right = (a.right() - 1).min(b.right() - 1);
        let top = (a.y as i64).max(b.y as i64);
        let bottom = (a.bottom() - 1).min(b.bottom() - 1);
        let width = right - left + 1;
        let height = bottom - top + 1;
        if width <= 0 || height <= 0 {
            return None;
        }
        Some(Self {
            x: left.clamp(i32::MIN as i64, i32::MAX as i64) as i32,
            y: top.clamp(i32::MIN as i64, i32::MAX as i64) as i32,
            width: width.clamp(0, i32::MAX as i64) as i32,
            height: height.clamp(0, i32::MAX as i64) as i32,
        })
    }

    /// Subtract rectangle `b` from `self`, yielding 0..=4 disjoint rectangles.
    fn subtract(self, b: Self) -> Vec<Self> {
        let Some(inter) = Self::intersect(self, b) else {
            return if self.width > 0 && self.height > 0 {
                vec![self]
            } else {
                Vec::new()
            };
        };

        let ax1 = self.x;
        let ay1 = self.y;
        let ax2 = self.right() as i32;
        let ay2 = self.bottom() as i32;
        let ix1 = inter.x;
        let iy1 = inter.y;
        let ix2 = inter.right() as i32;
        let iy2 = inter.bottom() as i32;

        let mut out = Vec::with_capacity(4);
        if let Some(r) = Self::from_ltrb(ax1, ay1, ax2, iy1) {
            out.push(r);
        }
        if let Some(r) = Self::from_ltrb(ax1, iy2, ax2, ay2) {
            out.push(r);
        }
        if let Some(r) = Self::from_ltrb(ax1, iy1, ix1, iy2) {
            out.push(r);
        }
        if let Some(r) = Self::from_ltrb(ix2, iy1, ax2, iy2) {
            out.push(r);
        }
        out
    }
}

/// Pure-Rust representation of an X11 `Region` pixel mask as a list of rectangles.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct X11Region {
    rects: Vec<Rect2i>,
}

impl X11Region {
    /// Create an empty region (`XCreateRegion`).
    pub const fn empty() -> Self {
        Self { rects: Vec::new() }
    }

    /// Create a region containing a single rectangle if non-empty.
    pub fn from_rect(x: i32, y: i32, width: i32, height: i32) -> Self {
        if width <= 0 || height <= 0 {
            Self::empty()
        } else {
            Self {
                rects: vec![Rect2i::new(x, y, width, height)],
            }
        }
    }

    /// Returns `true` if the region contains no pixels (`XEmptyRegion`).
    pub fn is_empty(&self) -> bool {
        self.rects.is_empty()
    }

    /// Read-only slice of constituent rectangles.
    pub fn rects(&self) -> &[Rect2i] {
        &self.rects
    }

    /// Translate the region by `(dx, dy)` (`XOffsetRegion`).
    pub fn offset(&mut self, dx: i32, dy: i32) {
        for r in &mut self.rects {
            r.x = r.x.saturating_add(dx);
            r.y = r.y.saturating_add(dy);
        }
    }

    /// Test whether `(x, y)` lies inside the region (`XPointInRegion`).
    pub fn point_in_region(&self, x: i32, y: i32) -> bool {
        self.rects.iter().any(|r| r.contains(x, y))
    }

    /// Return `self ∪ rect` (`XUnionRectWithRegion`).
    pub fn union_rect(&self, rect: Rect2i) -> Self {
        let mut out = self.clone();
        out.push_rect_coalesced(rect);
        out
    }

    /// Return `self ∪ other` (`XUnionRegion`).
    pub fn union(&self, other: &Self) -> Self {
        let mut out = self.clone();
        for &r in &other.rects {
            out.push_rect_coalesced(r);
        }
        out
    }

    /// Return `self ∩ other` (`XIntersectRegion`).
    pub fn intersect(&self, other: &Self) -> Self {
        let mut rects = Vec::new();
        for &a in &self.rects {
            for &b in &other.rects {
                if let Some(inter) = Rect2i::intersect(a, b) {
                    rects.push(inter);
                }
            }
        }
        Self { rects }
    }

    /// Return `self \ other` (`XSubtractRegion`).
    pub fn subtract(&self, other: &Self) -> Self {
        let mut current = self.rects.clone();
        for &sub in &other.rects {
            let mut next = Vec::with_capacity(current.len());
            for r in current {
                next.extend(r.subtract(sub));
            }
            current = next;
        }
        Self { rects: current }
    }

    /// Add a rectangle while coalescing immediately adjacent horizontal spans on the same row.
    fn push_rect_coalesced(&mut self, rect: Rect2i) {
        if rect.width <= 0 || rect.height <= 0 {
            return;
        }
        if let Some(last) = self.rects.last_mut() {
            if last.y == rect.y
                && last.height == rect.height
                && last.right() == rect.x as i64
            {
                let new_w = (last.width as i64) + (rect.width as i64);
                if new_w <= i32::MAX as i64 {
                    last.width = new_w as i32;
                    return;
                }
            }
        }
        self.rects.push(rect);
    }
}

/// Pure-Rust encapsulation of X11 display parameters (`class X11Display` in `x11_display.hpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11Display {
    intf_id: usize,
    depth: u8,
    pixel_size: usize,
    red_mask: u32,
    green_mask: u32,
    blue_mask: u32,
    red_left_shift: u32,
    red_right_shift: u32,
    green_left_shift: u32,
    green_right_shift: u32,
    blue_left_shift: u32,
    blue_right_shift: u32,
}

impl X11Display {
    /// Create a default 24-bit TrueColor `X11Display` (`0x00FF0000` / `0x0000FF00` / `0x000000FF`).
    pub fn new(intf_id: usize) -> Self {
        Self::with_masks(
            intf_id,
            X11_DEFAULT_DEPTH,
            X11_DEFAULT_PIXEL_SIZE,
            0x00FF_0000,
            0x0000_FF00,
            0x0000_00FF,
        )
    }

    /// Create an `X11Display` with explicit visual depth, pixel size, and RGB channel masks.
    pub fn try_new(
        intf_id: usize,
        depth: u8,
        pixel_size: usize,
        red_mask: u32,
        green_mask: u32,
        blue_mask: u32,
    ) -> VlcResult<Self> {
        if pixel_size == 0 || pixel_size > 4 {
            return Err(VlcError::InvalidArg(format!(
                "X11Display pixel_size must be 1..=4, got {pixel_size}"
            )));
        }
        if depth == 0 || depth > 32 {
            return Err(VlcError::InvalidArg(format!(
                "X11Display depth must be 1..=32, got {depth}"
            )));
        }
        Ok(Self::with_masks(
            intf_id, depth, pixel_size, red_mask, green_mask, blue_mask,
        ))
    }

    const fn with_masks(
        intf_id: usize,
        depth: u8,
        pixel_size: usize,
        red_mask: u32,
        green_mask: u32,
        blue_mask: u32,
    ) -> Self {
        let (red_left_shift, red_right_shift) = Self::get_shifts(red_mask);
        let (green_left_shift, green_right_shift) = Self::get_shifts(green_mask);
        let (blue_left_shift, blue_right_shift) = Self::get_shifts(blue_mask);
        Self {
            intf_id,
            depth,
            pixel_size,
            red_mask,
            green_mask,
            blue_mask,
            red_left_shift,
            red_right_shift,
            green_left_shift,
            green_right_shift,
            blue_left_shift,
            blue_right_shift,
        }
    }

    /// Calculate `(left_shift, right_shift)` from a channel bitmask (`X11Display::getShifts`).
    pub const fn get_shifts(mask: u32) -> (u32, u32) {
        if mask == 0 {
            return (0, 8);
        }
        let left_shift = mask.trailing_zeros();
        let width = (mask >> left_shift).count_ones();
        let right_shift = 8u32.saturating_sub(width);
        (left_shift, right_shift)
    }

    /// Associated `intf_thread_t` identifier (`getIntf()`).
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Visual color depth in bits per pixel (`DefaultDepth`).
    pub const fn get_depth(&self) -> u8 {
        self.depth
    }

    /// Pixel byte size (`getPixelSize()`).
    pub const fn get_pixel_size(&self) -> usize {
        self.pixel_size
    }

    /// Red channel bitmask.
    pub const fn red_mask(&self) -> u32 {
        self.red_mask
    }

    /// Green channel bitmask.
    pub const fn green_mask(&self) -> u32 {
        self.green_mask
    }

    /// Blue channel bitmask.
    pub const fn blue_mask(&self) -> u32 {
        self.blue_mask
    }

    /// Pack `(r, g, b)` into a display pixel value (`X11Display::getPixelValue`).
    pub const fn get_pixel_value(&self, r: u8, g: u8, b: u8) -> u32 {
        let rv = ((r as u32) >> self.red_right_shift) << self.red_left_shift;
        let gv = ((g as u32) >> self.green_right_shift) << self.green_left_shift;
        let bv = ((b as u32) >> self.blue_right_shift) << self.blue_left_shift;
        (rv & self.red_mask) | (gv & self.green_mask) | (bv & self.blue_mask)
    }

    /// Convert a `#RRGGBB` color integer into `[B, G, R, 0xFF]`.
    #[inline]
    pub const fn rgb_to_bgra(color: u32) -> [u8; 4] {
        let r = ((color >> 16) & 0xFF) as u8;
        let g = ((color >> 8) & 0xFF) as u8;
        let b = (color & 0xFF) as u8;
        [b, g, r, 0xFF]
    }

    /// Blend premultiplied source `(r, g, b, a)` over destination `dst` (`[B, G, R, A]`)
    /// matching `X11Display::blendPixel`.
    #[inline]
    pub fn blend_pixel_bgra(dst: [u8; 4], r: u8, g: u8, b: u8, a: u8) -> [u8; 4] {
        if a == 255 {
            return [b, g, r, 255];
        }
        if a == 0 {
            return dst;
        }
        let inv = (255 - a) as u16;
        let out_b = (b as u16 + (dst[0] as u16 * inv) / 255).min(255) as u8;
        let out_g = (g as u16 + (dst[1] as u16 * inv) / 255).min(255) as u8;
        let out_r = (r as u16 + (dst[2] as u16 * inv) / 255).min(255) as u8;
        let out_a = (a as u16 + (dst[3] as u16 * inv) / 255).min(255) as u8;
        [out_b, out_g, out_r, out_a]
    }
}

/// Pure-Rust representation of an X11 graphics context (`GC`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11Gc {
    id: Gc,
    foreground: u32,
    graphics_exposures: bool,
    clip_region: Option<X11Region>,
}

impl X11Gc {
    /// Create a graphics context (`XCreateGC`).
    pub fn new(graphics_exposures: bool) -> Self {
        Self {
            id: allocate_xid(),
            foreground: 0,
            graphics_exposures,
            clip_region: None,
        }
    }

    /// Opaque X11 `GC` identifier.
    pub const fn id(&self) -> Gc {
        self.id
    }

    /// Whether `GraphicsExpose` events are enabled.
    pub const fn graphics_exposures(&self) -> bool {
        self.graphics_exposures
    }

    /// Current foreground pixel value (`XChangeGC(..., GCForeground, ...)`).
    pub const fn foreground(&self) -> u32 {
        self.foreground
    }

    /// Set the foreground pixel value (`XChangeGC`).
    pub fn set_foreground(&mut self, foreground: u32) {
        self.foreground = foreground;
    }

    /// Active clip region (`XSetRegion`), if set.
    pub fn clip_region(&self) -> Option<&X11Region> {
        self.clip_region.as_ref()
    }

    /// Set the clip region (`XSetRegion`).
    pub fn set_region(&mut self, region: Option<X11Region>) {
        self.clip_region = region;
    }
}

/// Pure-Rust representation of an X11 server-side `Pixmap` (`XCreatePixmap`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11Pixmap {
    id: Pixmap,
    width: i32,
    height: i32,
    depth: u8,
    /// Linear pixel storage in `[B, G, R, A]` byte order.
    pixels: Vec<u8>,
}

impl X11Pixmap {
    /// Allocate a `width x height` pixmap (`XCreatePixmap`).
    ///
    /// Mirroring `X11Graphics::X11Graphics`, zero dimensions are clamped to `1x1`
    /// for the backing pixmap to avoid an X11 `BadValue` error.
    pub fn try_new(width: i32, height: i32, depth: u8) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "X11Pixmap dimensions must be non-negative: {width}x{height}"
            )));
        }
        let (alloc_w, alloc_h) = if width == 0 || height == 0 {
            (1, 1)
        } else {
            (width, height)
        };
        let byte_len = (alloc_w as usize)
            .checked_mul(alloc_h as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or(VlcError::NoMem)?;

        Ok(Self {
            id: allocate_xid(),
            width: alloc_w,
            height: alloc_h,
            depth,
            pixels: vec![0; byte_len],
        })
    }

    /// Opaque X11 `Pixmap` identifier (`getDrawable()`).
    pub const fn id(&self) -> Pixmap {
        self.id
    }

    /// Allocated pixmap width in pixels.
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Allocated pixmap height in pixels.
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Visual depth in bits per pixel.
    pub const fn depth(&self) -> u8 {
        self.depth
    }

    /// Read-only access to the `[B, G, R, A]` backing buffer.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Read `[B, G, R, A]` at `(x, y)` if within bounds.
    pub fn pixel_at(&self, x: i32, y: i32) -> Option<[u8; 4]> {
        let off = pixel_offset(self.width, self.height, x, y)?;
        let s = self.pixels.get(off..off + 4)?;
        Some([s[0], s[1], s[2], s[3]])
    }

    /// Write `[B, G, R, A]` at `(x, y)` if within bounds and inside `clip` (when provided).
    fn write_pixel_clipped(&mut self, x: i32, y: i32, bgra: [u8; 4], clip: Option<&X11Region>) {
        if let Some(region) = clip {
            if !region.point_in_region(x, y) {
                return;
            }
        }
        if let Some(off) = pixel_offset(self.width, self.height, x, y) {
            self.pixels[off..off + 4].copy_from_slice(&bgra);
        }
    }
}

/// Abstract read-only bitmap source corresponding to `GenericBitmap` (`generic_bitmap.hpp`).
pub trait GenericBitmap {
    /// Width of the bitmap in pixels (`getWidth() const`).
    fn get_width(&self) -> i32;

    /// Height of the bitmap in pixels (`getHeight() const`).
    fn get_height(&self) -> i32;

    /// Linear pixel buffer in `[B, G, R, A]` order (`getData() const`).
    /// Returns `None` when the bitmap has no allocated data (`NULL`).
    fn get_data(&self) -> Option<&[u8]>;
}

/// Concrete `[B, G, R, A]` bitmap buffer for standalone or test usage.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11BitmapBuffer {
    width: i32,
    height: i32,
    data: Vec<u8>,
}

impl X11BitmapBuffer {
    /// Construct a bitmap from an existing `[B, G, R, A]` buffer.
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
            data,
        })
    }
}

impl GenericBitmap for X11BitmapBuffer {
    fn get_width(&self) -> i32 {
        self.width
    }

    fn get_height(&self) -> i32 {
        self.height
    }

    fn get_data(&self) -> Option<&[u8]> {
        Some(&self.data)
    }
}

/// Abstract window target corresponding to `OSWindow` / `X11Window` (`os_window.hpp`).
pub trait OsWindow {
    /// Opaque X11 `Window` drawable ID (`getDrawable()`).
    fn get_drawable(&self) -> Window;

    /// Resize the window (`XResizeWindow`).
    fn resize_window(&mut self, width: i32, height: i32);

    /// Combine a region into the window bounding shape (`XShapeCombineRegion`).
    fn shape_combine_region(
        &mut self,
        op: X11ShapeOp,
        x_off: i32,
        y_off: i32,
        region: X11Region,
    );

    /// Copy pixels from a source `X11Pixmap` onto the window (`XCopyArea`).
    #[allow(clippy::too_many_arguments)]
    fn copy_area(
        &mut self,
        src: &X11Pixmap,
        x_src: i32,
        y_src: i32,
        width: i32,
        height: i32,
        x_dest: i32,
        y_dest: i32,
    );
}

/// In-memory `OsWindow` implementation capturing `XResizeWindow`,
/// `XShapeCombineRegion`, and `XCopyArea` operations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11WindowSurface {
    id: Window,
    width: i32,
    height: i32,
    pixels: Vec<u8>,
    shape_region: X11Region,
    resize_count: u64,
}

impl X11WindowSurface {
    /// Allocate an empty window backing surface of `width x height` pixels.
    pub fn try_new(width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "window dimensions must be non-negative: {width}x{height}"
            )));
        }
        let len = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            id: allocate_xid(),
            width,
            height,
            pixels: vec![0; len],
            shape_region: X11Region::empty(),
            resize_count: 0,
        })
    }

    /// Window width in pixels.
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Window height in pixels.
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Current bounding shape region applied via `XShapeCombineRegion`.
    pub fn shape_region(&self) -> &X11Region {
        &self.shape_region
    }

    /// Number of times `resize_window` was invoked.
    pub const fn resize_count(&self) -> u64 {
        self.resize_count
    }

    /// Read a `[B, G, R, A]` pixel at `(x, y)` from the window backing surface.
    pub fn pixel_at(&self, x: i32, y: i32) -> Option<[u8; 4]> {
        let off = pixel_offset(self.width, self.height, x, y)?;
        let s = self.pixels.get(off..off + 4)?;
        Some([s[0], s[1], s[2], s[3]])
    }
}

impl OsWindow for X11WindowSurface {
    fn get_drawable(&self) -> Window {
        self.id
    }

    fn resize_window(&mut self, width: i32, height: i32) {
        if width < 0 || height < 0 {
            return;
        }
        self.resize_count += 1;
        if width == self.width && height == self.height {
            return;
        }
        let Some(new_len) = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
        else {
            return;
        };
        let mut next = vec![0u8; new_len];
        let copy_w = self.width.min(width);
        let copy_h = self.height.min(height);
        for row in 0..copy_h {
            for col in 0..copy_w {
                if let Some(px) = self.pixel_at(col, row) {
                    if let Some(off) = pixel_offset(width, height, col, row) {
                        next[off..off + 4].copy_from_slice(&px);
                    }
                }
            }
        }
        self.width = width;
        self.height = height;
        self.pixels = next;
    }

    fn shape_combine_region(
        &mut self,
        op: X11ShapeOp,
        x_off: i32,
        y_off: i32,
        mut region: X11Region,
    ) {
        if x_off != 0 || y_off != 0 {
            region.offset(x_off, y_off);
        }
        self.shape_region = match op {
            X11ShapeOp::Set => region,
            X11ShapeOp::Union => self.shape_region.union(&region),
            X11ShapeOp::Intersect => self.shape_region.intersect(&region),
            X11ShapeOp::Subtract => self.shape_region.subtract(&region),
        };
    }

    fn copy_area(
        &mut self,
        src: &X11Pixmap,
        x_src: i32,
        y_src: i32,
        width: i32,
        height: i32,
        x_dest: i32,
        y_dest: i32,
    ) {
        if width <= 0 || height <= 0 {
            return;
        }
        for row in 0..height {
            let sy = y_src.saturating_add(row);
            let dy = y_dest.saturating_add(row);
            for col in 0..width {
                let sx = x_src.saturating_add(col);
                let dx = x_dest.saturating_add(col);
                let Some(px) = src.pixel_at(sx, sy) else {
                    continue;
                };
                if let Some(dst_off) = pixel_offset(self.width, self.height, dx, dy) {
                    self.pixels[dst_off..dst_off + 4].copy_from_slice(&px);
                }
            }
        }
    }
}

/// Abstract OS-independent graphics interface (`OSGraphics` in `os_graphics.hpp`).
pub trait OsGraphics {
    /// Clear the graphics (`clear(xDest = 0, yDest = 0, width = -1, height = -1)`).
    fn clear(&mut self, x_dest: i32, y_dest: i32, width: i32, height: i32);

    /// Draw another `X11Graphics` onto this one (`drawGraphics`).
    #[allow(clippy::too_many_arguments)]
    fn draw_graphics(
        &mut self,
        graphics: &X11Graphics,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    );

    /// Render a bitmap onto this graphics surface (`drawBitmap`).
    #[allow(clippy::too_many_arguments)]
    fn draw_bitmap(
        &mut self,
        bitmap: &dyn GenericBitmap,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        blend: bool,
    );

    /// Draw a filled rectangle (`color` is `#RRGGBB`).
    fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32);

    /// Draw an empty 1px-bordered rectangle (`color` is `#RRGGBB`).
    fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32);

    /// Set the shape of a window with the mask of this graphics (`applyMaskToWindow`).
    fn apply_mask_to_window(&self, window: &mut dyn OsWindow);

    /// Copy the graphics onto a window (`copyToWindow`).
    #[allow(clippy::too_many_arguments)]
    fn copy_to_window(
        &self,
        window: &mut dyn OsWindow,
        x_src: i32,
        y_src: i32,
        width: i32,
        height: i32,
        x_dest: i32,
        y_dest: i32,
    );

    /// Tell whether the pixel at `(x, y)` is visible (`hit(x, y) const`).
    fn hit(&self, x: i32, y: i32) -> bool;

    /// Width of the graphics surface (`getWidth() const`).
    fn get_width(&self) -> i32;

    /// Height of the graphics surface (`getHeight() const`).
    fn get_height(&self) -> i32;
}

/// X11 implementation of `OSGraphics` (`class X11Graphics: public OSGraphics`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11Graphics {
    /// Interface thread identifier (`intf_thread_t *pIntf`).
    intf_id: usize,
    /// X11 display (`m_rDisplay`).
    display: X11Display,
    /// Width of the image (`m_width`).
    width: i32,
    /// Height of the image (`m_height`).
    height: i32,
    /// Pixmap (`m_pixmap`).
    pixmap: X11Pixmap,
    /// Transparency mask (`m_mask`).
    mask: X11Region,
    /// Graphics context (`m_gc`).
    gc: X11Gc,
}

impl X11Graphics {
    /// Construct an `X11Graphics` surface
    /// (`X11Graphics(intf_thread_t *pIntf, X11Display &rDisplay, int width, int height)`).
    pub fn try_new(
        intf_id: usize,
        display: X11Display,
        width: i32,
        height: i32,
    ) -> VlcResult<Self> {
        let pixmap = X11Pixmap::try_new(width, height, display.get_depth())?;
        Ok(Self {
            intf_id,
            display,
            width,
            height,
            pixmap,
            mask: X11Region::empty(),
            gc: X11Gc::new(false),
        })
    }

    /// Construct an `X11Graphics` surface, clamping negative dimensions to `0`.
    pub fn new(intf_id: usize, display: X11Display, width: i32, height: i32) -> VlcResult<Self> {
        Self::try_new(intf_id, display, width.max(0), height.max(0))
    }

    /// Associated `intf_thread_t` identifier (`getIntf()`).
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Associated X11 display (`m_rDisplay`).
    pub const fn display(&self) -> &X11Display {
        &self.display
    }

    /// Get the width (`getWidth() const { return m_width; }`).
    pub const fn get_width(&self) -> i32 {
        self.width
    }

    /// Get the height (`getHeight() const { return m_height; }`).
    pub const fn get_height(&self) -> i32 {
        self.height
    }

    /// Get the pixmap ID (`Pixmap getDrawable() const { return m_pixmap; }`).
    pub const fn get_drawable(&self) -> Pixmap {
        self.pixmap.id()
    }

    /// Read-only access to the backing `X11Pixmap`.
    pub const fn get_pixmap(&self) -> &X11Pixmap {
        &self.pixmap
    }

    /// Get the transparency mask (`Region getMask() const { return m_mask; }`).
    pub const fn get_mask(&self) -> &X11Region {
        &self.mask
    }

    /// Read-only access to the X11 graphics context (`m_gc`).
    pub const fn get_gc(&self) -> &X11Gc {
        &self.gc
    }

    /// Clear the entire graphics surface using upstream default arguments `(0, 0, -1, -1)`.
    pub fn clear_all(&mut self) {
        self.clear(0, 0, -1, -1);
    }

    /// Clear the graphics (`clear(int xDest = 0, int yDest = 0, int width = -1, int height = -1)`).
    pub fn clear(&mut self, x_dest: i32, y_dest: i32, width: i32, height: i32) {
        if width <= 0 || height <= 0 {
            self.mask = X11Region::empty();
        } else {
            let rect_rgn = X11Region::from_rect(x_dest, y_dest, width, height);
            self.mask = self.mask.subtract(&rect_rgn);
        }
    }

    /// Draw another `X11Graphics` onto this one (`drawGraphics`).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_graphics(
        &mut self,
        graphics: &X11Graphics,
        mut x_src: i32,
        mut y_src: i32,
        mut x_dest: i32,
        mut y_dest: i32,
        mut width: i32,
        mut height: i32,
    ) {
        if !Self::check_boundaries(
            0,
            0,
            graphics.get_width(),
            graphics.get_height(),
            &mut x_src,
            &mut y_src,
            &mut width,
            &mut height,
        ) {
            return;
        }

        if !Self::check_boundaries(
            0,
            0,
            self.width,
            self.height,
            &mut x_dest,
            &mut y_dest,
            &mut width,
            &mut height,
        ) {
            return;
        }

        let clip_mask = X11Region::from_rect(x_src, y_src, width, height);
        let mut mask = graphics.get_mask().intersect(&clip_mask);
        mask.offset(x_dest - x_src, y_dest - y_src);

        self.gc.set_region(Some(mask.clone()));
        let clip = self.gc.clip_region().cloned();
        for row in 0..height {
            for col in 0..width {
                if let Some(px) = graphics.pixmap.pixel_at(x_src + col, y_src + row) {
                    self.pixmap
                        .write_pixel_clipped(x_dest + col, y_dest + row, px, clip.as_ref());
                }
            }
        }

        self.mask = self.mask.union(&mask);
    }

    /// Render a bitmap on this graphics (`drawBitmap`).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_bitmap(
        &mut self,
        bitmap: &dyn GenericBitmap,
        mut x_src: i32,
        mut y_src: i32,
        mut x_dest: i32,
        mut y_dest: i32,
        mut width: i32,
        mut height: i32,
        blend: bool,
    ) {
        if !Self::check_boundaries(
            0,
            0,
            bitmap.get_width(),
            bitmap.get_height(),
            &mut x_src,
            &mut y_src,
            &mut width,
            &mut height,
        ) {
            return;
        }

        if !Self::check_boundaries(
            0,
            0,
            self.width,
            self.height,
            &mut x_dest,
            &mut y_dest,
            &mut width,
            &mut height,
        ) {
            return;
        }

        let Some(bmp_data) = bitmap.get_data() else {
            return;
        };
        let bmp_w = bitmap.get_width();
        let bmp_h = bitmap.get_height();
        let expected_len = (bmp_w as usize)
            .saturating_mul(bmp_h as usize)
            .saturating_mul(4);
        if bmp_data.len() < expected_len {
            return;
        }

        let mut bmp_mask = X11Region::empty();
        let mut staged = Vec::with_capacity((width as usize).saturating_mul(height as usize));

        for y in 0..height {
            let mut was_visible = false;
            let mut visible_segment_start = 0;
            for x in 0..width {
                let Some(off) = pixel_offset(bmp_w, bmp_h, x_src + x, y_src + y) else {
                    staged.push([0, 0, 0, 0]);
                    continue;
                };
                let b = bmp_data[off];
                let g = bmp_data[off + 1];
                let r = bmp_data[off + 2];
                let a = bmp_data[off + 3];

                let dx = x_dest + x;
                let dy = y_dest + y;
                let out_px = if blend {
                    let dst_px = self.pixmap.pixel_at(dx, dy).unwrap_or([0, 0, 0, 0]);
                    X11Display::blend_pixel_bgra(dst_px, r, g, b, a)
                } else {
                    [b, g, r, a]
                };
                staged.push(out_px);

                if a > HIT_ALPHA_THRESHOLD {
                    if !was_visible {
                        visible_segment_start = x;
                    }
                    was_visible = true;
                } else if was_visible {
                    Self::add_h_segment_in_region(&mut bmp_mask, visible_segment_start, x, y);
                    was_visible = false;
                }
            }
            if was_visible {
                Self::add_h_segment_in_region(&mut bmp_mask, visible_segment_start, width, y);
            }
        }

        bmp_mask.offset(x_dest, y_dest);
        self.gc.set_region(Some(bmp_mask.clone()));
        let clip = self.gc.clip_region().cloned();

        let row_w = width as usize;
        for y in 0..height {
            for x in 0..width {
                let px = staged[y as usize * row_w + x as usize];
                self.pixmap
                    .write_pixel_clipped(x_dest + x, y_dest + y, px, clip.as_ref());
            }
        }

        self.mask = bmp_mask.union(&self.mask);
    }

    /// Draw a filled rectangle on the graphics (`color` is `#RRGGBB`).
    pub fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        if width <= 0 || height <= 0 {
            return;
        }
        let rect = Rect2i::new(left, top, width, height);
        self.mask = self.mask.union_rect(rect);

        let bgra = X11Display::rgb_to_bgra(color);
        let fg = self.display.get_pixel_value(bgra[2], bgra[1], bgra[0]);
        self.gc.set_foreground(fg);
        self.gc.set_region(Some(self.mask.clone()));
        let clip = self.gc.clip_region().cloned();

        let right = left.saturating_add(width);
        let bottom = top.saturating_add(height);
        for y in top..bottom {
            for x in left..right {
                self.pixmap.write_pixel_clipped(x, y, bgra, clip.as_ref());
            }
        }
    }

    /// Draw an empty rectangle on the graphics (`color` is `#RRGGBB`).
    pub fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        if width <= 0 || height <= 0 {
            return;
        }
        let right = left.saturating_add(width);
        let bottom = top.saturating_add(height);
        let last_x = right.saturating_sub(1);
        let last_y = bottom.saturating_sub(1);

        Self::add_h_segment_in_region(&mut self.mask, left, right, top);
        if height > 1 {
            Self::add_h_segment_in_region(&mut self.mask, left, right, last_y);
        }
        Self::add_v_segment_in_region(&mut self.mask, top, bottom, left);
        if width > 1 {
            Self::add_v_segment_in_region(&mut self.mask, top, bottom, last_x);
        }

        let bgra = X11Display::rgb_to_bgra(color);
        let fg = self.display.get_pixel_value(bgra[2], bgra[1], bgra[0]);
        self.gc.set_foreground(fg);
        self.gc.set_region(Some(self.mask.clone()));
        let clip = self.gc.clip_region().cloned();

        for x in left..right {
            self.pixmap.write_pixel_clipped(x, top, bgra, clip.as_ref());
            self.pixmap
                .write_pixel_clipped(x, last_y, bgra, clip.as_ref());
        }
        for y in top..bottom {
            self.pixmap
                .write_pixel_clipped(left, y, bgra, clip.as_ref());
            self.pixmap
                .write_pixel_clipped(last_x, y, bgra, clip.as_ref());
        }
    }

    /// Set the shape of a window with the mask of this graphics (`applyMaskToWindow`).
    pub fn apply_mask_to_window(&self, window: &mut dyn OsWindow) {
        window.resize_window(self.width, self.height);
        window.shape_combine_region(X11ShapeOp::Set, 0, 0, self.mask.clone());
    }

    /// Copy the graphics onto a window (`copyToWindow`).
    #[allow(clippy::too_many_arguments)]
    pub fn copy_to_window(
        &self,
        window: &mut dyn OsWindow,
        x_src: i32,
        y_src: i32,
        width: i32,
        height: i32,
        x_dest: i32,
        y_dest: i32,
    ) {
        window.copy_area(
            &self.pixmap,
            x_src,
            y_src,
            width,
            height,
            x_dest,
            y_dest,
        );
    }

    /// Tell whether the pixel at the given position is visible (`hit(int x, int y) const`).
    pub fn hit(&self, x: i32, y: i32) -> bool {
        self.mask.point_in_region(x, y)
    }

    /// Add a horizontal visible segment `[x_start, x_end)` at row `y` into `mask`
    /// (`addHSegmentInRegion(Region &rMask, int xStart, int xEnd, int y)`).
    fn add_h_segment_in_region(mask: &mut X11Region, x_start: i32, x_end: i32, y: i32) {
        let width = x_end.saturating_sub(x_start);
        if width <= 0 {
            return;
        }
        *mask = mask.union_rect(Rect2i::new(x_start, y, width, 1));
    }

    /// Add a vertical visible segment `[y_start, y_end)` at column `x` into `mask`
    /// (`addVSegmentInRegion(Region &rMask, int yStart, int yEnd, int x)`).
    fn add_v_segment_in_region(mask: &mut X11Region, y_start: i32, y_end: i32, x: i32) {
        let height = y_end.saturating_sub(y_start);
        if height <= 0 {
            return;
        }
        *mask = mask.union_rect(Rect2i::new(x, y_start, 1, height));
    }

    /// Check and clip target coordinates against source bounds
    /// (`checkBoundaries(int x_src, int y_src, int w_src, int h_src, int& x_target, int& y_target, int& w_target, int& h_target)`).
    #[allow(clippy::too_many_arguments)]
    fn check_boundaries(
        x_src: i32,
        y_src: i32,
        w_src: i32,
        h_src: i32,
        x_target: &mut i32,
        y_target: &mut i32,
        w_target: &mut i32,
        h_target: &mut i32,
    ) -> bool {
        *w_target = if *w_target > 0 { *w_target } else { w_src };
        *h_target = if *h_target > 0 { *h_target } else { h_src };

        let src_region = Rect2i::new(x_src, y_src, w_src, h_src);
        let target_region = Rect2i::new(*x_target, *y_target, *w_target, *h_target);
        if let Some(inter) = Rect2i::intersect(src_region, target_region) {
            *x_target = inter.x;
            *y_target = inter.y;
            *w_target = inter.width;
            *h_target = inter.height;
            true
        } else {
            false
        }
    }
}

impl OsGraphics for X11Graphics {
    fn clear(&mut self, x_dest: i32, y_dest: i32, width: i32, height: i32) {
        X11Graphics::clear(self, x_dest, y_dest, width, height);
    }

    fn draw_graphics(
        &mut self,
        graphics: &X11Graphics,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    ) {
        X11Graphics::draw_graphics(self, graphics, x_src, y_src, x_dest, y_dest, width, height);
    }

    fn draw_bitmap(
        &mut self,
        bitmap: &dyn GenericBitmap,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        blend: bool,
    ) {
        X11Graphics::draw_bitmap(self, bitmap, x_src, y_src, x_dest, y_dest, width, height, blend);
    }

    fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        X11Graphics::fill_rect(self, left, top, width, height, color);
    }

    fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        X11Graphics::draw_rect(self, left, top, width, height, color);
    }

    fn apply_mask_to_window(&self, window: &mut dyn OsWindow) {
        X11Graphics::apply_mask_to_window(self, window);
    }

    fn copy_to_window(
        &self,
        window: &mut dyn OsWindow,
        x_src: i32,
        y_src: i32,
        width: i32,
        height: i32,
        x_dest: i32,
        y_dest: i32,
    ) {
        X11Graphics::copy_to_window(self, window, x_src, y_src, width, height, x_dest, y_dest);
    }

    fn hit(&self, x: i32, y: i32) -> bool {
        X11Graphics::hit(self, x, y)
    }

    fn get_width(&self) -> i32 {
        X11Graphics::get_width(self)
    }

    fn get_height(&self) -> i32 {
        X11Graphics::get_height(self)
    }
}

/// Compute the byte offset of pixel `(x, y)` in a `width x height` BGRA buffer.
#[inline]
fn pixel_offset(width: i32, height: i32, x: i32, y: i32) -> Option<usize> {
    if x < 0 || y < 0 || x >= width || y >= height {
        return None;
    }
    let idx = (y as usize).checked_mul(width as usize)?.checked_add(x as usize)?;
    idx.checked_mul(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_rect_draw_rect_clear_and_zero_dim_pixmap() {
        let disp = X11Display::new(42);
        let zero_gfx = X11Graphics::try_new(42, disp.clone(), 0, 0).expect("0x0 clamped to 1x1");
        assert_eq!(zero_gfx.get_width(), 0);
        assert_eq!(zero_gfx.get_height(), 0);
        assert_eq!(zero_gfx.get_pixmap().width(), 1);
        assert_eq!(zero_gfx.get_pixmap().height(), 1);
        assert!(zero_gfx.get_drawable() > 0);
        assert!(!zero_gfx.get_gc().graphics_exposures());

        let mut gfx = X11Graphics::try_new(42, disp, 16, 16).expect("valid surface");
        assert!(!gfx.hit(4, 4));

        gfx.fill_rect(2, 2, 8, 8, 0x11_22_33);
        assert!(gfx.hit(2, 2));
        assert!(gfx.hit(9, 9));
        assert!(!gfx.hit(10, 10));
        assert_eq!(gfx.get_gc().foreground(), 0x0011_2233);
        assert_eq!(gfx.get_pixmap().pixel_at(5, 5), Some([0x33, 0x22, 0x11, 0xFF]));

        gfx.clear(4, 4, 4, 4);
        assert!(!gfx.hit(5, 5));
        assert!(gfx.hit(2, 2));
        assert!(gfx.hit(9, 9));

        gfx.clear_all();
        assert!(gfx.get_mask().is_empty());
        assert!(!gfx.hit(2, 2));

        gfx.draw_rect(1, 1, 5, 5, 0xAA_BB_CC);
        assert!(gfx.hit(1, 1));
        assert!(gfx.hit(5, 5));
        assert!(!gfx.hit(3, 3));
        assert_eq!(gfx.get_pixmap().pixel_at(1, 1), Some([0xCC, 0xBB, 0xAA, 0xFF]));
    }

    #[test]
    fn draw_bitmap_builds_mask_blends_and_copies_to_window() {
        let bmp = X11BitmapBuffer::from_bgra(
            3,
            2,
            vec![
                0, 0, 0, 0, // (0,0) transparent
                10, 20, 30, 255, // (1,0) opaque
                40, 50, 60, 255, // (2,0) opaque
                70, 80, 90, 255, // (0,1) opaque
                0, 0, 0, 0, // (1,1) transparent
                50, 60, 70, 128, // (2,1) semi-transparent
            ],
        )
        .expect("valid bitmap");

        let disp = X11Display::new(1);
        let mut gfx = X11Graphics::try_new(1, disp, 10, 10).expect("valid surface");
        gfx.fill_rect(2, 3, 3, 2, 0x40_40_40);
        gfx.clear_all();
        gfx.draw_bitmap(&bmp, 0, 0, 2, 3, -1, -1, true);

        // Transparent pixels remain excluded from the region mask and preserve background.
        assert!(!gfx.hit(2, 3));
        assert!(gfx.hit(3, 3));
        assert!(gfx.hit(4, 3));
        assert!(gfx.hit(2, 4));
        assert!(!gfx.hit(3, 4));
        assert!(gfx.hit(4, 4));
        assert_eq!(gfx.get_pixmap().pixel_at(2, 3), Some([0x40, 0x40, 0x40, 0xFF]));
        assert_eq!(gfx.get_pixmap().pixel_at(3, 3), Some([10, 20, 30, 255]));

        // Premultiplied blend at (4,4): channel + (0x40 * (255 - 128)) / 255 = channel + 31.
        assert_eq!(gfx.get_pixmap().pixel_at(4, 4), Some([81, 91, 101, 255]));

        let mut win = X11WindowSurface::try_new(4, 4).expect("valid window");
        gfx.apply_mask_to_window(&mut win);
        assert_eq!(win.resize_count(), 1);
        assert_eq!(win.width(), 10);
        assert_eq!(win.height(), 10);
        assert!(win.shape_region().point_in_region(3, 3));
        assert!(!win.shape_region().point_in_region(2, 3));

        gfx.copy_to_window(&mut win, 2, 3, 3, 2, 1, 1);
        assert_eq!(win.pixel_at(2, 1), Some([10, 20, 30, 255]));
        assert_eq!(win.pixel_at(1, 2), Some([70, 80, 90, 255]));
    }

    #[test]
    fn draw_graphics_respects_source_mask_and_boundary_clipping() {
        let disp = X11Display::new(0);
        let mut src = X11Graphics::try_new(0, disp.clone(), 6, 6).expect("src");
        src.fill_rect(1, 1, 3, 3, 0xFF_00_80);

        let mut dst = X11Graphics::try_new(0, disp, 8, 8).expect("dst");
        dst.draw_graphics(&src, 0, 0, 4, 4, 6, 6);

        assert!(!dst.hit(4, 4));
        assert!(dst.hit(5, 5));
        assert!(dst.hit(7, 7));
        assert!(!dst.hit(8, 8));
        assert_eq!(dst.get_pixmap().pixel_at(5, 5), Some([0x80, 0x00, 0xFF, 0xFF]));

        let mut xt = -2;
        let mut yt = 1;
        let mut wt = -1;
        let mut ht = 3;
        assert!(X11Graphics::check_boundaries(
            0, 0, 6, 6, &mut xt, &mut yt, &mut wt, &mut ht
        ));
        assert_eq!((xt, yt, wt, ht), (0, 1, 4, 3));

        let mut dx = 20;
        let mut dy = 20;
        let mut dw = 4;
        let mut dh = 4;
        assert!(!X11Graphics::check_boundaries(
            0, 0, 6, 6, &mut dx, &mut dy, &mut dw, &mut dh
        ));
    }

    #[test]
    fn display_shifts_region_ops_and_invalid_args() {
        assert_eq!(X11Display::get_shifts(0x00FF_0000), (16, 0));
        assert_eq!(X11Display::get_shifts(0x0000_F800), (11, 3));
        assert_eq!(X11Display::get_shifts(0x0000_07E0), (5, 2));
        assert_eq!(X11Display::get_shifts(0x0000_001F), (0, 3));

        let disp16 = X11Display::try_new(0, 16, 2, 0xF800, 0x07E0, 0x001F).expect("16bpp");
        assert_eq!(disp16.get_pixel_value(0xFF, 0xFF, 0xFF), 0xFFFF);
        assert_eq!(disp16.get_pixel_size(), 2);

        let r1 = X11Region::from_rect(0, 0, 4, 4);
        let r2 = X11Region::from_rect(2, 2, 4, 4);
        let inter = r1.intersect(&r2);
        assert!(inter.point_in_region(2, 2));
        assert!(inter.point_in_region(3, 3));
        assert!(!inter.point_in_region(1, 1));
        assert!(!inter.point_in_region(4, 4));

        assert!(X11Graphics::try_new(0, X11Display::new(0), -1, 10).is_err());
        assert!(X11Display::try_new(0, 24, 0, 0, 0, 0).is_err());
        assert!(X11BitmapBuffer::from_bgra(2, 2, vec![0; 4]).is_err());
    }
}
