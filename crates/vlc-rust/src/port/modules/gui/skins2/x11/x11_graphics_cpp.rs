//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/x11/x11_graphics.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/skins2/x11/x11_graphics.cpp` (and companion headers
//!   `x11_graphics.hpp`, `x11_display.hpp`, `x11_window.hpp`, `generic_bitmap.hpp`,
//!   and `utils/position.hpp`)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)
//!
//! This module provides a 100% self-contained safe Rust implementation of the
//! X11 skins2 graphics surface (`X11Graphics`), transparency mask region algebra
//! (`XRegion` / `XRectangle`), boundary clipping (`SkinRect`), pixel packing and
//! alpha blending (`X11Display`), bitmap blitting, and window mask/copy operations.

use crate::prelude::*;
use std::any::Any;

/// X11-style integer rectangle (`XRectangle` / `rect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct XRectangle {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl XRectangle {
    /// Creates a new rectangle.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` if the rectangle has non-positive width or height.
    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Returns `true` if `(px, py)` lies within `[x, x + width) x [y, y + height)`.
    pub const fn contains_point(self, px: i32, py: i32) -> bool {
        if self.is_empty() {
            return false;
        }
        let right = self.x.saturating_add(self.width);
        let bottom = self.y.saturating_add(self.height);
        px >= self.x && px < right && py >= self.y && py < bottom
    }

    /// Computes the exact intersection of two rectangles, returning `None` if empty.
    pub fn intersect(self, other: Self) -> Option<Self> {
        if self.is_empty() || other.is_empty() {
            return None;
        }
        let left = self.x.max(other.x);
        let top = self.y.max(other.y);
        let right = self
            .x
            .saturating_add(self.width)
            .min(other.x.saturating_add(other.width));
        let bottom = self
            .y
            .saturating_add(self.height)
            .min(other.y.saturating_add(other.height));
        let width = right.saturating_sub(left);
        let height = bottom.saturating_sub(top);
        if width > 0 && height > 0 {
            Some(Self::new(left, top, width, height))
        } else {
            None
        }
    }
}

/// Port of `rect` from `modules/gui/skins2/utils/position.hpp`, used by
/// `X11Graphics::checkBoundaries`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SkinRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl SkinRect {
    /// Creates a new `SkinRect`.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` if `rect2` is fully included in `rect1`.
    pub const fn is_included(rect2: Self, rect1: Self) -> bool {
        rect2.x >= rect1.x
            && rect2.x.saturating_add(rect2.width) <= rect1.x.saturating_add(rect1.width)
            && rect2.y >= rect1.y
            && rect2.y.saturating_add(rect2.height) <= rect1.y.saturating_add(rect1.height)
    }

    /// Returns `true` if `rect2` and `rect1` are completely disjoint.
    pub const fn are_disjunct(rect2: Self, rect1: Self) -> bool {
        rect2.y.saturating_add(rect2.height).saturating_sub(1) < rect1.y
            || rect2.y > rect1.y.saturating_add(rect1.height).saturating_sub(1)
            || rect2.x > rect1.x.saturating_add(rect1.width).saturating_sub(1)
            || rect2.x.saturating_add(rect2.width).saturating_sub(1) < rect1.x
    }

    /// Intersects `rect1` and `rect2`, mirroring `rect::intersect` from `position.hpp`.
    pub fn intersect(rect1: Self, rect2: Self) -> Option<Self> {
        if Self::are_disjunct(rect2, rect1) {
            return None;
        }
        let left = rect1.x.max(rect2.x);
        let right = rect1
            .x
            .saturating_add(rect1.width)
            .saturating_sub(1)
            .min(rect2.x.saturating_add(rect2.width).saturating_sub(1));
        let top = rect1.y.max(rect2.y);
        let bottom = rect1
            .y
            .saturating_add(rect1.height)
            .saturating_sub(1)
            .min(rect2.y.saturating_add(rect2.height).saturating_sub(1));
        let width = right.saturating_sub(left).saturating_add(1);
        let height = bottom.saturating_sub(top).saturating_add(1);
        if width > 0 && height > 0 {
            Some(Self::new(left, top, width, height))
        } else {
            None
        }
    }

    /// Computes the bounding union rectangle of `rect1` and `rect2`.
    pub fn join(rect1: Self, rect2: Self) -> Option<Self> {
        let left = rect1.x.min(rect2.x);
        let right = rect1
            .x
            .saturating_add(rect1.width)
            .saturating_sub(1)
            .max(rect2.x.saturating_add(rect2.width).saturating_sub(1));
        let top = rect1.y.min(rect2.y);
        let bottom = rect1
            .y
            .saturating_add(rect1.height)
            .saturating_sub(1)
            .max(rect2.y.saturating_add(rect2.height).saturating_sub(1));
        let width = right.saturating_sub(left).saturating_add(1);
        let height = bottom.saturating_sub(top).saturating_add(1);
        if width > 0 && height > 0 {
            Some(Self::new(left, top, width, height))
        } else {
            None
        }
    }
}

/// Pure-Rust model of an X11 `Region`, stored as a list of pairwise-disjoint
/// non-empty rectangles.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct XRegion {
    rects: Vec<XRectangle>,
}

impl XRegion {
    /// Creates an empty region (`XCreateRegion`).
    pub fn new() -> Self {
        Self { rects: Vec::new() }
    }

    /// Creates a region containing a single rectangle if non-empty.
    pub fn from_rect(rect: XRectangle) -> Self {
        let mut r = Self::new();
        if !rect.is_empty() {
            r.rects.push(rect);
        }
        r
    }

    /// Returns `true` when the region contains no pixels.
    pub fn is_empty(&self) -> bool {
        self.rects.is_empty()
    }

    /// Returns the disjoint rectangles forming this region.
    pub fn rects(&self) -> &[XRectangle] {
        &self.rects
    }

    /// Returns the tight bounding box of the region, if non-empty.
    pub fn bounds(&self) -> Option<XRectangle> {
        let mut iter = self.rects.iter();
        let first = *iter.next()?;
        let mut min_x = first.x;
        let mut min_y = first.y;
        let mut max_x = first.x.saturating_add(first.width);
        let mut max_y = first.y.saturating_add(first.height);
        for r in iter {
            min_x = min_x.min(r.x);
            min_y = min_y.min(r.y);
            max_x = max_x.max(r.x.saturating_add(r.width));
            max_y = max_y.max(r.y.saturating_add(r.height));
        }
        Some(XRectangle::new(
            min_x,
            min_y,
            max_x.saturating_sub(min_x),
            max_y.saturating_sub(min_y),
        ))
    }

    /// Checks whether `(x, y)` lies inside the region (`XPointInRegion`).
    pub fn contains_point(&self, x: i32, y: i32) -> bool {
        self.rects.iter().any(|r| r.contains_point(x, y))
    }

    /// Translates the region by `(dx, dy)` (`XOffsetRegion`).
    pub fn offset(&mut self, dx: i32, dy: i32) {
        for r in &mut self.rects {
            r.x = r.x.saturating_add(dx);
            r.y = r.y.saturating_add(dy);
        }
    }

    /// Returns a new region equal to `self ∪ rect` (`XUnionRectWithRegion`).
    pub fn union_rect(&self, rect: XRectangle) -> Self {
        if rect.is_empty() {
            return self.clone();
        }
        let mut out = self.subtract_rect(rect);
        out.rects.push(rect);
        out
    }

    /// Returns a new region equal to `self ∪ other` (`XUnionRegion`).
    pub fn union(&self, other: &Self) -> Self {
        let mut out = self.clone();
        for &r in &other.rects {
            out = out.union_rect(r);
        }
        out
    }

    /// Returns a new region equal to `self ∩ other` (`XIntersectRegion`).
    pub fn intersect(&self, other: &Self) -> Self {
        let mut rects = Vec::new();
        for &a in &self.rects {
            for &b in &other.rects {
                if let Some(inter) = a.intersect(b) {
                    rects.push(inter);
                }
            }
        }
        Self { rects }
    }

    /// Returns a new region equal to `self \ other` (`XSubtractRegion`).
    pub fn subtract(&self, other: &Self) -> Self {
        let mut out = self.clone();
        for &r in &other.rects {
            out = out.subtract_rect(r);
        }
        out
    }

    /// Subtracts a single rectangle from every rectangle in `self`, preserving
    /// pairwise disjointness.
    fn subtract_rect(&self, sub: XRectangle) -> Self {
        if sub.is_empty() || self.rects.is_empty() {
            return self.clone();
        }
        let mut out = Vec::with_capacity(self.rects.len());
        let bx0 = sub.x;
        let by0 = sub.y;
        let bx1 = sub.x.saturating_add(sub.width);
        let by1 = sub.y.saturating_add(sub.height);

        for &a in &self.rects {
            if a.intersect(sub).is_none() {
                out.push(a);
                continue;
            }
            let ax0 = a.x;
            let ay0 = a.y;
            let ax1 = a.x.saturating_add(a.width);
            let ay1 = a.y.saturating_add(a.height);

            // Top strip
            if by0 > ay0 {
                out.push(XRectangle::new(ax0, ay0, ax1 - ax0, by0 - ay0));
            }
            // Bottom strip
            if ay1 > by1 {
                out.push(XRectangle::new(ax0, by1, ax1 - ax0, ay1 - by1));
            }
            let mid_y0 = ay0.max(by0);
            let mid_y1 = ay1.min(by1);
            if mid_y1 > mid_y0 {
                // Left strip
                if bx0 > ax0 {
                    out.push(XRectangle::new(ax0, mid_y0, bx0 - ax0, mid_y1 - mid_y0));
                }
                // Right strip
                if ax1 > bx1 {
                    out.push(XRectangle::new(bx1, mid_y0, ax1 - bx1, mid_y1 - mid_y0));
                }
            }
        }
        Self { rects: out }
    }
}

/// Abstract bitmap interface mirroring `GenericBitmap` (`generic_bitmap.hpp`).
///
/// Pixel data is stored linearly in 4-byte `B, G, R, A` order, row-major.
pub trait GenericBitmap {
    /// Width of the bitmap in pixels.
    fn width(&self) -> i32;

    /// Height of the bitmap in pixels.
    fn height(&self) -> i32;

    /// Returns the raw `BGRA` pixel buffer (`4 * width * height` bytes), or `None`.
    fn data(&self) -> Option<&[u8]>;
}

/// In-memory `BGRA` bitmap implementation for skins2 rendering.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BitmapBuffer {
    width: i32,
    height: i32,
    data: Vec<u8>,
}

impl BitmapBuffer {
    /// Creates a new `BGRA` bitmap buffer, validating dimensions and buffer length.
    pub fn new(width: i32, height: i32, data: Vec<u8>) -> VlcResult<Self> {
        if width <= 0 || height <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid bitmap dimensions: {width}x{height}"
            )));
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or(VlcError::NoMem)?;
        if data.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "bitmap buffer length {} does not match expected {expected}",
                data.len()
            )));
        }
        Ok(Self {
            width,
            height,
            data,
        })
    }

    /// Creates a zero-initialized (fully transparent) `BGRA` bitmap buffer.
    pub fn empty(width: i32, height: i32) -> VlcResult<Self> {
        if width <= 0 || height <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid bitmap dimensions: {width}x{height}"
            )));
        }
        let len = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            width,
            height,
            data: vec![0; len],
        })
    }
}

impl GenericBitmap for BitmapBuffer {
    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }

    fn data(&self) -> Option<&[u8]> {
        Some(&self.data)
    }
}

/// Abstract window target mirroring `OSWindow` / `X11Window` interactions used
/// by `X11Graphics::applyMaskToWindow` and `X11Graphics::copyToWindow`.
pub trait OSWindow {
    /// Returns the X11 drawable ID (`Window`) for this window.
    fn drawable_id(&self) -> u64;

    /// Resizes the window (`XResizeWindow`).
    fn resize(&mut self, width: i32, height: i32);

    /// Sets the window bounding shape region (`XShapeCombineRegion(..., ShapeBounding, ..., ShapeSet)`).
    fn set_shape_region(&mut self, region: &XRegion);

    /// Receives pixels copied from a pixmap (`XCopyArea`).
    fn blit_from_pixmap(
        &mut self,
        pixmap: &X11Pixmap,
        x_src: i32,
        y_src: i32,
        width: i32,
        height: i32,
        x_dest: i32,
        y_dest: i32,
    );

    /// Downcast helper for RTTI-style `X11Window` access.
    fn as_any(&self) -> &dyn Any;

    /// Mutable downcast helper.
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

/// Pure-Rust representation of `X11Window` for skins2 rendering and testing.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11Window {
    drawable: u64,
    width: i32,
    height: i32,
    shape_region: XRegion,
    pixels: Vec<u8>,
    pixel_size: usize,
}

impl X11Window {
    /// Creates a new `X11Window` surface with the specified drawable ID and size.
    pub fn new(drawable: u64, width: i32, height: i32, pixel_size: usize) -> Self {
        let w = width.max(1) as usize;
        let h = height.max(1) as usize;
        let ps = pixel_size.clamp(1, 4);
        Self {
            drawable,
            width,
            height,
            shape_region: XRegion::new(),
            pixels: vec![0; w.saturating_mul(h).saturating_mul(ps)],
            pixel_size: ps,
        }
    }

    /// Returns the window's current width.
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Returns the window's current height.
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Returns the window's bounding shape region.
    pub fn shape_region(&self) -> &XRegion {
        &self.shape_region
    }

    /// Returns the window's backing pixel bytes.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
}

impl OSWindow for X11Window {
    fn drawable_id(&self) -> u64 {
        self.drawable
    }

    fn resize(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
        let w = width.max(1) as usize;
        let h = height.max(1) as usize;
        self.pixels
            .resize(w.saturating_mul(h).saturating_mul(self.pixel_size), 0);
    }

    fn set_shape_region(&mut self, region: &XRegion) {
        self.shape_region = region.clone();
    }

    fn blit_from_pixmap(
        &mut self,
        pixmap: &X11Pixmap,
        x_src: i32,
        y_src: i32,
        width: i32,
        height: i32,
        x_dest: i32,
        y_dest: i32,
    ) {
        if width <= 0 || height <= 0 || self.pixel_size != pixmap.pixel_size {
            return;
        }
        let win_w = self.width.max(1);
        let win_h = self.height.max(1);
        let pix_w = pixmap.width;
        let pix_h = pixmap.height;

        for row in 0..height {
            let sy = y_src.saturating_add(row);
            let dy = y_dest.saturating_add(row);
            if sy < 0 || sy >= pix_h || dy < 0 || dy >= win_h {
                continue;
            }
            for col in 0..width {
                let sx = x_src.saturating_add(col);
                let dx = x_dest.saturating_add(col);
                if sx < 0 || sx >= pix_w || dx < 0 || dx >= win_w {
                    continue;
                }
                let src_idx = ((sy as usize) * (pix_w as usize) + (sx as usize)) * self.pixel_size;
                let dst_idx = ((dy as usize) * (win_w as usize) + (dx as usize)) * self.pixel_size;
                self.pixels[dst_idx..dst_idx + self.pixel_size]
                    .copy_from_slice(&pixmap.data[src_idx..src_idx + self.pixel_size]);
            }
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Pure-Rust representation of `X11Display` pixel format, color shifts, and
/// `putPixel` / `blendPixel` operations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11Display {
    pub depth: u8,
    pub pixel_size: usize,
    pub msb_first: bool,
    pub bitmap_pad_bits: usize,
    pub red_left_shift: i32,
    pub red_right_shift: i32,
    pub green_left_shift: i32,
    pub green_right_shift: i32,
    pub blue_left_shift: i32,
    pub blue_right_shift: i32,
    next_drawable_id: u64,
}

impl Default for X11Display {
    fn default() -> Self {
        Self::default_32bpp()
    }
}

impl X11Display {
    /// Standard 24/32-bit LSB-first TrueColor display (`0x00RRGGBB` / BGRA in memory).
    pub fn default_32bpp() -> Self {
        let (r_l, r_r) = Self::get_shifts(0x00FF_0000);
        let (g_l, g_r) = Self::get_shifts(0x0000_FF00);
        let (b_l, b_r) = Self::get_shifts(0x0000_00FF);
        Self {
            depth: 24,
            pixel_size: 4,
            msb_first: false,
            bitmap_pad_bits: 32,
            red_left_shift: r_l,
            red_right_shift: r_r,
            green_left_shift: g_l,
            green_right_shift: g_r,
            blue_left_shift: b_l,
            blue_right_shift: b_r,
            next_drawable_id: 1,
        }
    }

    /// Creates an `X11Display` from X visual depth, byte order, and color masks.
    pub fn new(
        depth: u8,
        msb_first: bool,
        red_mask: u32,
        green_mask: u32,
        blue_mask: u32,
    ) -> VlcResult<Self> {
        let pixel_size = match depth {
            8 => 1,
            15 | 16 => 2,
            24 | 32 => 4,
            _ => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported X11 depth: {depth} bpp"
                )));
            }
        };
        let (red_left_shift, red_right_shift) = Self::get_shifts(red_mask);
        let (green_left_shift, green_right_shift) = Self::get_shifts(green_mask);
        let (blue_left_shift, blue_right_shift) = Self::get_shifts(blue_mask);
        Ok(Self {
            depth,
            pixel_size,
            msb_first,
            bitmap_pad_bits: 32,
            red_left_shift,
            red_right_shift,
            green_left_shift,
            green_right_shift,
            blue_left_shift,
            blue_right_shift,
            next_drawable_id: 1,
        })
    }

    /// Allocates a unique drawable/pixmap ID.
    pub fn alloc_drawable_id(&mut self) -> u64 {
        let id = self.next_drawable_id;
        self.next_drawable_id = self.next_drawable_id.saturating_add(1);
        id
    }

    /// Computes left/right bit shifts from a visual color mask (`X11Display::getShifts`).
    pub fn get_shifts(mut mask: u32) -> (i32, i32) {
        if mask == 0 {
            return (0, 8);
        }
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

    #[inline]
    fn pack_pixel(&self, r: u8, g: u8, b: u8) -> u32 {
        let rc = ((r as u32) >> (self.red_right_shift.max(0) as u32))
            .wrapping_shl(self.red_left_shift.max(0) as u32);
        let gc = ((g as u32) >> (self.green_right_shift.max(0) as u32))
            .wrapping_shl(self.green_left_shift.max(0) as u32);
        let bc = ((b as u32) >> (self.blue_right_shift.max(0) as u32))
            .wrapping_shl(self.blue_left_shift.max(0) as u32);
        rc | gc | bc
    }

    #[inline]
    fn blend_value(&self, v: u32, r: u8, g: u8, b: u8, a: u8) -> u32 {
        let inv_a = (255u16).saturating_sub(a as u16);

        let cur_r = ((v >> (self.red_left_shift.max(0) as u32))
            << (self.red_right_shift.max(0) as u32)) as u8 as u16;
        let red = (r as u16).wrapping_add((cur_r * inv_a) / 255) as u8;

        let cur_g = ((v >> (self.green_left_shift.max(0) as u32))
            << (self.green_right_shift.max(0) as u32)) as u8 as u16;
        let green = (g as u16).wrapping_add((cur_g * inv_a) / 255) as u8;

        let cur_b = ((v >> (self.blue_left_shift.max(0) as u32))
            << (self.blue_right_shift.max(0) as u32)) as u8 as u16;
        let blue = (b as u16).wrapping_add((cur_b * inv_a) / 255) as u8;

        self.pack_pixel(red, green, blue)
    }

    /// Returns the native pixel value for `(r, g, b)` (`X11Display::getPixelValue`).
    pub fn get_pixel_value(&self, r: u8, g: u8, b: u8) -> u32 {
        let value = self.pack_pixel(r, g, b);
        if self.pixel_size == 1 {
            255u32.wrapping_sub(value)
        } else {
            value
        }
    }

    /// Encodes a pixel value into `dst[..self.pixel_size]`.
    pub fn write_pixel_value(&self, dst: &mut [u8], value: u32) {
        match self.pixel_size {
            1 => dst[0] = value as u8,
            2 => {
                if self.msb_first {
                    dst[0] = (value >> 8) as u8;
                    dst[1] = value as u8;
                } else {
                    dst[0] = value as u8;
                    dst[1] = (value >> 8) as u8;
                }
            }
            4 => {
                if self.msb_first {
                    dst[0] = (value >> 24) as u8;
                    dst[1] = (value >> 16) as u8;
                    dst[2] = (value >> 8) as u8;
                    dst[3] = value as u8;
                } else {
                    dst[0] = value as u8;
                    dst[1] = (value >> 8) as u8;
                    dst[2] = (value >> 16) as u8;
                    dst[3] = (value >> 24) as u8;
                }
            }
            _ => {}
        }
    }

    /// Decodes a pixel value from `src[..self.pixel_size]`.
    pub fn read_pixel_value(&self, src: &[u8]) -> u32 {
        match self.pixel_size {
            1 => src[0] as u32,
            2 => {
                if self.msb_first {
                    ((src[0] as u32) << 8) | (src[1] as u32)
                } else {
                    (src[0] as u32) | ((src[1] as u32) << 8)
                }
            }
            4 => {
                if self.msb_first {
                    ((src[0] as u32) << 24)
                        | ((src[1] as u32) << 16)
                        | ((src[2] as u32) << 8)
                        | (src[3] as u32)
                } else {
                    (src[0] as u32)
                        | ((src[1] as u32) << 8)
                        | ((src[2] as u32) << 16)
                        | ((src[3] as u32) << 24)
                }
            }
            _ => 0,
        }
    }

    /// Writes `(r, g, b)` directly into `dst` (`putPixel`).
    pub fn put_pixel(&self, dst: &mut [u8], r: u8, g: u8, b: u8, _a: u8) {
        let value = self.get_pixel_value(r, g, b);
        self.write_pixel_value(dst, value);
    }

    /// Alpha-blends `(r, g, b, a)` over the existing pixel in `dst` (`blendPixel`).
    pub fn blend_pixel(&self, dst: &mut [u8], r: u8, g: u8, b: u8, a: u8) {
        let cur = self.read_pixel_value(dst);
        if self.pixel_size == 1 {
            let inv = 255u32.saturating_sub(cur & 0xFF);
            let blended = self.blend_value(inv, r, g, b, a);
            dst[0] = 255u8.wrapping_sub(blended as u8);
        } else {
            let blended = self.blend_value(cur, r, g, b, a);
            self.write_pixel_value(dst, blended);
        }
    }
}

/// Off-screen X11 pixmap buffer (`Pixmap`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11Pixmap {
    pub id: u64,
    pub width: i32,
    pub height: i32,
    pub depth: u8,
    pub pixel_size: usize,
    pub data: Vec<u8>,
}

impl X11Pixmap {
    /// Creates a zero-initialized pixmap of size `width x height`.
    pub fn new(id: u64, width: i32, height: i32, depth: u8, pixel_size: usize) -> Self {
        let w = width.max(1) as usize;
        let h = height.max(1) as usize;
        let ps = pixel_size.clamp(1, 4);
        Self {
            id,
            width: width.max(1),
            height: height.max(1),
            depth,
            pixel_size: ps,
            data: vec![0; w.saturating_mul(h).saturating_mul(ps)],
        }
    }

    #[inline]
    fn pixel_offset(&self, x: i32, y: i32) -> Option<usize> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        Some(((y as usize) * (self.width as usize) + (x as usize)) * self.pixel_size)
    }
}

/// Graphics Context state (`GC` / `XGCValues`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11Gc {
    pub graphics_exposures: bool,
    pub foreground: u32,
    pub clip_mask: XRegion,
}

impl Default for X11Gc {
    fn default() -> Self {
        Self {
            graphics_exposures: false,
            foreground: 0,
            clip_mask: XRegion::new(),
        }
    }
}

/// Abstract OS graphics surface (`OSGraphics` from `os_graphics.hpp`).
pub trait OSGraphics {
    /// Clears the entire graphics or the given rectangle from the transparency mask.
    fn clear(&mut self, x_dest: i32, y_dest: i32, width: i32, height: i32);

    /// Draws another graphics surface onto this one.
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

    /// Renders a `GenericBitmap` onto this graphics surface.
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

    /// Draws a filled `#RRGGBB` rectangle on the graphics surface.
    fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32);

    /// Draws an empty `#RRGGBB` rectangle outline on the graphics surface.
    fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32);

    /// Applies this graphics surface's mask to the target window.
    fn apply_mask_to_window(&self, window: &mut dyn OSWindow);

    /// Copies pixels from this graphics surface to the target window.
    fn copy_to_window(
        &self,
        window: &mut dyn OSWindow,
        x_src: i32,
        y_src: i32,
        width: i32,
        height: i32,
        x_dest: i32,
        y_dest: i32,
    );

    /// Returns `true` if the pixel at `(x, y)` is visible (in the mask).
    fn hit(&self, x: i32, y: i32) -> bool;

    /// Width of the graphics surface.
    fn width(&self) -> i32;

    /// Height of the graphics surface.
    fn height(&self) -> i32;

    /// Downcast helper.
    fn as_any(&self) -> &dyn Any;
}

/// X11 implementation of `OSGraphics` (`X11Graphics` in `x11_graphics.cpp`).
#[derive(Debug, Clone)]
pub struct X11Graphics {
    display: X11Display,
    width: i32,
    height: i32,
    pixmap: X11Pixmap,
    mask: XRegion,
    gc: X11Gc,
    diagnostics: Vec<String>,
}

impl X11Graphics {
    /// Creates a new `X11Graphics` surface (`X11Graphics::X11Graphics`).
    ///
    /// Mirrors the upstream X11 guard: if `width == 0 || height == 0`, the
    /// underlying pixmap is allocated at `1x1` and an error diagnostic is logged
    /// while preserving the configured `width` and `height` fields.
    pub fn new(mut display: X11Display, width: i32, height: i32) -> Self {
        let mut diagnostics = Vec::new();
        let (pix_w, pix_h) = if width <= 0 || height <= 0 {
            diagnostics.push("invalid image size (null width or height)".to_string());
            (1, 1)
        } else {
            (width, height)
        };

        let pixmap_id = display.alloc_drawable_id();
        let pixmap = X11Pixmap::new(pixmap_id, pix_w, pix_h, display.depth, display.pixel_size);
        let mask = XRegion::new();
        let gc = X11Gc {
            graphics_exposures: false,
            foreground: 0,
            clip_mask: XRegion::new(),
        };

        Self {
            display,
            width,
            height,
            pixmap,
            mask,
            gc,
            diagnostics,
        }
    }

    /// Returns the pixmap drawable ID (`X11Graphics::getDrawable`).
    pub const fn drawable(&self) -> u64 {
        self.pixmap.id
    }

    /// Returns a reference to the backing pixmap.
    pub const fn pixmap(&self) -> &X11Pixmap {
        &self.pixmap
    }

    /// Returns the transparency mask (`X11Graphics::getMask`).
    pub const fn mask(&self) -> &XRegion {
        &self.mask
    }

    /// Returns the graphics context state.
    pub const fn gc(&self) -> &X11Gc {
        &self.gc
    }

    /// Returns the associated display configuration.
    pub const fn display(&self) -> &X11Display {
        &self.display
    }

    /// Returns diagnostic log messages recorded during graphics operations.
    pub fn diagnostics(&self) -> &[String] {
        &self.diagnostics
    }

    /// Clears all recorded diagnostic messages.
    pub fn clear_diagnostics(&mut self) {
        self.diagnostics.clear();
    }

    /// Clears the transparency mask, either completely (`width <= 0 || height <= 0`)
    /// or by subtracting `[x_dest, x_dest + width) x [y_dest, y_dest + height)`.
    pub fn clear(&mut self, x_dest: i32, y_dest: i32, width: i32, height: i32) {
        if width <= 0 || height <= 0 {
            self.mask = XRegion::new();
        } else {
            let rect = XRectangle::new(x_dest, y_dest, width, height);
            let reg_mask = XRegion::from_rect(rect);
            self.mask = self.mask.subtract(&reg_mask);
        }
    }

    /// Draws another `X11Graphics` surface onto `self` (`X11Graphics::drawGraphics`).
    pub fn draw_x11_graphics(
        &mut self,
        src: &X11Graphics,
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
            src.width,
            src.height,
            &mut x_src,
            &mut y_src,
            &mut width,
            &mut height,
        ) {
            self.diagnostics
                .push("nothing to draw from graphics source".to_string());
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
            self.diagnostics
                .push("out of reach destination! pls, debug your skin".to_string());
            return;
        }

        let clip_mask = XRegion::from_rect(XRectangle::new(x_src, y_src, width, height));
        let mut mask = src.mask.intersect(&clip_mask);
        mask.offset(x_dest - x_src, y_dest - y_src);

        self.gc.clip_mask = mask.clone();
        self.copy_pixmap_area(
            &src.pixmap,
            x_src,
            y_src,
            width,
            height,
            x_dest,
            y_dest,
            &mask,
        );

        self.mask = self.mask.union(&mask);
    }

    /// Renders a `GenericBitmap` onto `self` (`X11Graphics::drawBitmap`).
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
        let bmp_w = bitmap.width();
        let bmp_h = bitmap.height();

        if !Self::check_boundaries(
            0,
            0,
            bmp_w,
            bmp_h,
            &mut x_src,
            &mut y_src,
            &mut width,
            &mut height,
        ) {
            self.diagnostics
                .push("empty source! pls, debug your skin".to_string());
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
            self.diagnostics
                .push("out of reach destination! pls, debug your skin".to_string());
            return;
        }

        let Some(bmp_data) = bitmap.data() else {
            return;
        };

        let ps = self.display.pixel_size;
        let pad = (self.display.bitmap_pad_bits >> 3).max(1);
        let row_bytes = (width as usize).saturating_mul(ps);
        let shift = (pad - (row_bytes % pad)) % pad;
        let stride = row_bytes.saturating_add(shift);

        let mut image_data = vec![0u8; stride.saturating_mul(height as usize)];
        // Snapshot destination pixels (`XGetImage`).
        for y in 0..height {
            for x in 0..width {
                let dst_off = (y as usize) * stride + (x as usize) * ps;
                if let Some(src_off) = self.pixmap.pixel_offset(x_dest + x, y_dest + y) {
                    image_data[dst_off..dst_off + ps]
                        .copy_from_slice(&self.pixmap.data[src_off..src_off + ps]);
                }
            }
        }

        let mut mask = XRegion::new();
        let mut bmp_idx = 4usize * ((y_src as usize) * (bmp_w as usize));
        let mut img_idx = 0usize;

        for y in 0..height {
            bmp_idx += 4 * (x_src as usize);
            let mut was_visible = false;
            let mut visible_segment_start = 0i32;

            for x in 0..width {
                if bmp_idx + 4 > bmp_data.len() || img_idx + ps > image_data.len() {
                    break;
                }
                let b = bmp_data[bmp_idx];
                let g = bmp_data[bmp_idx + 1];
                let r = bmp_data[bmp_idx + 2];
                let a = bmp_data[bmp_idx + 3];
                bmp_idx += 4;

                if blend {
                    self.display
                        .blend_pixel(&mut image_data[img_idx..img_idx + ps], r, g, b, a);
                } else {
                    self.display
                        .put_pixel(&mut image_data[img_idx..img_idx + ps], r, g, b, a);
                }
                img_idx += ps;

                if a > 0 {
                    if !was_visible {
                        visible_segment_start = x;
                    }
                    was_visible = true;
                } else {
                    if was_visible {
                        Self::add_h_segment_in_region(&mut mask, visible_segment_start, x, y);
                    }
                    was_visible = false;
                }
            }

            if was_visible {
                Self::add_h_segment_in_region(&mut mask, visible_segment_start, width, y);
            }

            img_idx += shift;
            bmp_idx += 4 * ((bmp_w - width - x_src).max(0) as usize);
        }

        mask.offset(x_dest, y_dest);
        self.gc.clip_mask = mask.clone();

        // Put the image onto the pixmap clipped by `mask` (`XPutImage`).
        for y in 0..height {
            for x in 0..width {
                let px = x_dest + x;
                let py = y_dest + y;
                if !mask.contains_point(px, py) {
                    continue;
                }
                let src_off = (y as usize) * stride + (x as usize) * ps;
                if let Some(dst_off) = self.pixmap.pixel_offset(px, py) {
                    self.pixmap.data[dst_off..dst_off + ps]
                        .copy_from_slice(&image_data[src_off..src_off + ps]);
                }
            }
        }

        self.mask = mask.union(&self.mask);
    }

    /// Draws a filled `#RRGGBB` rectangle (`X11Graphics::fillRect`).
    pub fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        let rect = XRectangle::new(left, top, width, height);
        self.mask = self.mask.union_rect(rect);

        let fg = self.display.get_pixel_value(
            ((color >> 16) & 0xFF) as u8,
            ((color >> 8) & 0xFF) as u8,
            (color & 0xFF) as u8,
        );
        self.gc.foreground = fg;
        self.gc.clip_mask = self.mask.clone();

        if width <= 0 || height <= 0 {
            return;
        }
        for y in top..top.saturating_add(height) {
            for x in left..left.saturating_add(width) {
                if !self.mask.contains_point(x, y) {
                    continue;
                }
                if let Some(off) = self.pixmap.pixel_offset(x, y) {
                    self.display.write_pixel_value(
                        &mut self.pixmap.data[off..off + self.display.pixel_size],
                        fg,
                    );
                }
            }
        }
    }

    /// Draws an empty `#RRGGBB` rectangle outline (`X11Graphics::drawRect`).
    pub fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        Self::add_h_segment_in_region(&mut self.mask, left, left.saturating_add(width), top);
        Self::add_h_segment_in_region(
            &mut self.mask,
            left,
            left.saturating_add(width),
            top.saturating_add(height),
        );
        Self::add_v_segment_in_region(&mut self.mask, top, top.saturating_add(height), left);
        Self::add_v_segment_in_region(
            &mut self.mask,
            top,
            top.saturating_add(height),
            left.saturating_add(width),
        );

        let fg = self.display.get_pixel_value(
            ((color >> 16) & 0xFF) as u8,
            ((color >> 8) & 0xFF) as u8,
            (color & 0xFF) as u8,
        );
        self.gc.foreground = fg;
        self.gc.clip_mask = self.mask.clone();

        // XDrawRectangle(..., left, top, width - 1, height - 1)
        if width < 1 || height < 1 {
            return;
        }
        let x0 = left;
        let y0 = top;
        let x1 = left.saturating_add(width - 1);
        let y1 = top.saturating_add(height - 1);

        for x in x0..=x1 {
            self.plot_gc_pixel(x, y0, fg);
            self.plot_gc_pixel(x, y1, fg);
        }
        for y in y0..=y1 {
            self.plot_gc_pixel(x0, y, fg);
            self.plot_gc_pixel(x1, y, fg);
        }
    }

    /// Applies the graphics mask to `window` (`X11Graphics::applyMaskToWindow`).
    pub fn apply_mask_to_window(&self, window: &mut dyn OSWindow) {
        window.resize(self.width, self.height);
        window.set_shape_region(&self.mask);
    }

    /// Copies the pixmap region onto `window` (`X11Graphics::copyToWindow`).
    #[allow(clippy::too_many_arguments)]
    pub fn copy_to_window(
        &self,
        window: &mut dyn OSWindow,
        x_src: i32,
        y_src: i32,
        width: i32,
        height: i32,
        x_dest: i32,
        y_dest: i32,
    ) {
        window.blit_from_pixmap(&self.pixmap, x_src, y_src, width, height, x_dest, y_dest);
    }

    /// Returns `true` if `(x, y)` lies inside the transparency mask (`X11Graphics::hit`).
    pub fn hit(&self, x: i32, y: i32) -> bool {
        self.mask.contains_point(x, y)
    }

    /// Adds a 1-pixel tall horizontal segment `[x_start, x_end) x {y}` to `mask`
    /// (`X11Graphics::addHSegmentInRegion`).
    pub fn add_h_segment_in_region(mask: &mut XRegion, x_start: i32, x_end: i32, y: i32) {
        let rect = XRectangle::new(x_start, y, x_end.saturating_sub(x_start), 1);
        *mask = mask.union_rect(rect);
    }

    /// Adds a 1-pixel wide vertical segment `{x} x [y_start, y_end)` to `mask`
    /// (`X11Graphics::addVSegmentInRegion`).
    pub fn add_v_segment_in_region(mask: &mut XRegion, y_start: i32, y_end: i32, x: i32) {
        let rect = XRectangle::new(x, y_start, 1, y_end.saturating_sub(y_start));
        *mask = mask.union_rect(rect);
    }

    /// Clips target bounds against source bounds (`X11Graphics::checkBoundaries`).
    #[allow(clippy::too_many_arguments)]
    pub fn check_boundaries(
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

        let src_region = SkinRect::new(x_src, y_src, w_src, h_src);
        let target_region = SkinRect::new(*x_target, *y_target, *w_target, *h_target);
        if let Some(inter) = SkinRect::intersect(src_region, target_region) {
            *x_target = inter.x;
            *y_target = inter.y;
            *w_target = inter.width;
            *h_target = inter.height;
            true
        } else {
            false
        }
    }

    #[inline]
    fn plot_gc_pixel(&mut self, x: i32, y: i32, fg: u32) {
        if !self.gc.clip_mask.contains_point(x, y) {
            return;
        }
        if let Some(off) = self.pixmap.pixel_offset(x, y) {
            self.display.write_pixel_value(
                &mut self.pixmap.data[off..off + self.display.pixel_size],
                fg,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn copy_pixmap_area(
        &mut self,
        src: &X11Pixmap,
        x_src: i32,
        y_src: i32,
        width: i32,
        height: i32,
        x_dest: i32,
        y_dest: i32,
        clip: &XRegion,
    ) {
        let ps = self.display.pixel_size;
        if src.pixel_size != ps {
            return;
        }
        for row in 0..height {
            for col in 0..width {
                let sx = x_src + col;
                let sy = y_src + row;
                let dx = x_dest + col;
                let dy = y_dest + row;
                if !clip.contains_point(dx, dy) {
                    continue;
                }
                if let (Some(src_off), Some(dst_off)) =
                    (src.pixel_offset(sx, sy), self.pixmap.pixel_offset(dx, dy))
                {
                    self.pixmap.data[dst_off..dst_off + ps]
                        .copy_from_slice(&src.data[src_off..src_off + ps]);
                }
            }
        }
    }
}

impl OSGraphics for X11Graphics {
    fn clear(&mut self, x_dest: i32, y_dest: i32, width: i32, height: i32) {
        X11Graphics::clear(self, x_dest, y_dest, width, height);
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
        if let Some(src) = graphics.as_any().downcast_ref::<X11Graphics>() {
            self.draw_x11_graphics(src, x_src, y_src, x_dest, y_dest, width, height);
        } else {
            self.diagnostics
                .push("incompatible OSGraphics source (expected X11Graphics)".to_string());
        }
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
        X11Graphics::draw_bitmap(
            self, bitmap, x_src, y_src, x_dest, y_dest, width, height, blend,
        );
    }

    fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        X11Graphics::fill_rect(self, left, top, width, height, color);
    }

    fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        X11Graphics::draw_rect(self, left, top, width, height, color);
    }

    fn apply_mask_to_window(&self, window: &mut dyn OSWindow) {
        X11Graphics::apply_mask_to_window(self, window);
    }

    fn copy_to_window(
        &self,
        window: &mut dyn OSWindow,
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

    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_boundaries_clips_and_defaults_dimensions() {
        let mut x = -2;
        let mut y = 3;
        let mut w = -1;
        let mut h = 5;
        assert!(X11Graphics::check_boundaries(
            0, 0, 10, 10, &mut x, &mut y, &mut w, &mut h
        ));
        assert_eq!((x, y, w, h), (0, 3, 8, 5));

        let mut ox = 20;
        let mut oy = 20;
        let mut ow = 4;
        let mut oh = 4;
        assert!(!X11Graphics::check_boundaries(
            0, 0, 10, 10, &mut ox, &mut oy, &mut ow, &mut oh
        ));
    }

    #[test]
    fn region_operations_and_clear_update_hit_mask() {
        let mut gfx = X11Graphics::new(X11Display::default_32bpp(), 16, 16);
        assert!(!gfx.hit(4, 4));

        gfx.fill_rect(2, 2, 6, 6, 0x00FF_8800);
        assert!(gfx.hit(2, 2));
        assert!(gfx.hit(7, 7));
        assert!(!gfx.hit(8, 8));

        // Partial clear subtracts the inner rectangle from the mask.
        gfx.clear(4, 4, 2, 2);
        assert!(gfx.hit(2, 2));
        assert!(!gfx.hit(4, 4));
        assert!(!gfx.hit(5, 5));
        assert!(gfx.hit(6, 6));

        // Non-positive width/height clears the entire transparency mask.
        gfx.clear(0, 0, -1, -1);
        assert!(!gfx.hit(2, 2));
        assert!(gfx.mask().is_empty());
    }

    #[test]
    fn draw_bitmap_builds_transparency_segments_and_blends() {
        // 4x2 BGRA bitmap:
        // Row 0: [opaque blue, transparent, opaque green, opaque red]
        // Row 1: [transparent, opaque half-alpha white, transparent, transparent]
        let bmp_data = vec![
            // Row 0
            0xFF, 0x00, 0x00, 0xFF, // (0,0) blue
            0x11, 0x22, 0x33, 0x00, // (1,0) transparent
            0x00, 0xFF, 0x00, 0xFF, // (2,0) green
            0x00, 0x00, 0xFF, 0xFF, // (3,0) red
            // Row 1
            0x00, 0x00, 0x00, 0x00, // (0,1) transparent
            0x80, 0x80, 0x80, 0x80, // (1,1) translucent
            0x00, 0x00, 0x00, 0x00, // (2,1) transparent
            0x00, 0x00, 0x00, 0x00, // (3,1) transparent
        ];
        let bmp = BitmapBuffer::new(4, 2, bmp_data).expect("valid bitmap");

        let mut gfx = X11Graphics::new(X11Display::default_32bpp(), 10, 10);
        gfx.fill_rect(3, 3, 4, 2, 0x0000_0000);
        gfx.clear(3, 3, 4, 2);
        gfx.draw_bitmap(&bmp, 0, 0, 3, 3, -1, -1, true);

        // Verify transparency mask translated by (3, 3).
        assert!(gfx.hit(3, 3));
        assert!(!gfx.hit(4, 3));
        assert!(gfx.hit(5, 3));
        assert!(gfx.hit(6, 3));
        assert!(!gfx.hit(3, 4));
        assert!(gfx.hit(4, 4));
        assert!(!gfx.hit(5, 4));

        // Verify pixel value at (3, 3) is 0x000000FF (blue in 32bpp LSB).
        let off = (3 * 10 + 3) * 4;
        assert_eq!(gfx.pixmap().data[off..off + 4], [0xFF, 0x00, 0x00, 0x00]);
    }

    #[test]
    fn draw_graphics_and_window_mask_copy() {
        let mut src = X11Graphics::new(X11Display::default_32bpp(), 8, 8);
        src.draw_rect(1, 1, 5, 5, 0x0012_3456);
        assert!(src.hit(1, 1));
        assert!(!src.hit(3, 3));

        let mut dst = X11Graphics::new(X11Display::default_32bpp(), 12, 12);
        dst.draw_x11_graphics(&src, 0, 0, 2, 2, 8, 8);
        assert!(dst.hit(3, 3));
        assert!(!dst.hit(5, 5));

        let mut win = X11Window::new(42, 4, 4, 4);
        dst.apply_mask_to_window(&mut win);
        assert_eq!((win.width(), win.height()), (12, 12));
        assert!(win.shape_region().contains_point(3, 3));

        dst.copy_to_window(&mut win, 2, 2, 6, 6, 0, 0);
        // Pixel (1, 1) of `dst` copied from `src(1,1)` at `dst(3,3)` -> `win(1,1)`.
        let win_off = (1 * 12 + 1) * 4;
        assert_eq!(win.pixels()[win_off..win_off + 4], [0x56, 0x34, 0x12, 0x00]);
    }

    #[test]
    fn zero_dimension_constructor_records_diagnostic_and_uses_1x1_pixmap() {
        let gfx = X11Graphics::new(X11Display::default_32bpp(), 0, 10);
        assert_eq!(gfx.width(), 0);
        assert_eq!(gfx.height(), 10);
        assert_eq!((gfx.pixmap().width, gfx.pixmap().height), (1, 1));
        assert_eq!(
            gfx.diagnostics(),
            &["invalid image size (null width or height)".to_string()]
        );
    }
}
