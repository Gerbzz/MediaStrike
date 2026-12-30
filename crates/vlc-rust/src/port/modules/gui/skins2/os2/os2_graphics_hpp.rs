//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/os2/os2_graphics.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/os2/os2_graphics.hpp` (and matching behavior from
//!   `modules/gui/skins2/os2/os2_graphics.cpp`)
//! - Copyright (C) 2003, 2013 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière, KO Myung-Hun
//! - License: GPL-2.0-or-later (compatible with LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Provides the OS/2 Presentation Manager graphics surface (`Os2Graphics`),
//! region/mask management (`Os2Region`), OS/2 coordinate inversion helpers,
//! boundary clipping, and the abstract `OsGraphics`, `OsWindow`, and
//! `GenericBitmap` interfaces used by skins2.

use std::sync::atomic::{AtomicU32, Ordering};

use crate::prelude::*;

/// OS/2 device context handle (`HDC`).
pub type Hdc = u32;
/// OS/2 presentation space handle (`HPS`).
pub type Hps = u32;
/// OS/2 bitmap handle (`HBITMAP`).
pub type Hbitmap = u32;
/// OS/2 region handle (`HRGN`).
pub type Hrgn = u32;
/// OS/2 window handle (`HWND`).
pub type Hwnd = u32;

/// Null OS/2 handle (`NULLHANDLE`).
pub const NULLHANDLE: u32 = 0;

/// Point-in-region return codes (`PRGN_*`).
pub const PRGN_ERROR: i32 = -1;
pub const PRGN_OUTSIDE: i32 = 0;
pub const PRGN_INSIDE: i32 = 1;

/// Region combination modes (`CRGN_*`).
pub const CRGN_OR: u32 = 1;
pub const CRGN_COPY: u32 = 2;
pub const CRGN_XOR: u32 = 3;
pub const CRGN_AND: u32 = 4;
pub const CRGN_DIFF: u32 = 5;

static NEXT_OS2_HANDLE: AtomicU32 = AtomicU32::new(1);

fn alloc_handle() -> u32 {
    let h = NEXT_OS2_HANDLE.fetch_add(1, Ordering::Relaxed);
    if h == NULLHANDLE {
        NEXT_OS2_HANDLE.fetch_add(1, Ordering::Relaxed)
    } else {
        h
    }
}

/// OS/2 `POINTL` structure.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Os2Point {
    pub x: i32,
    pub y: i32,
}

impl Os2Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// OS/2 `RECTL` structure (bottom-up coordinates: `x_left`/`y_bottom` inclusive,
/// `x_right`/`y_top` exclusive).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Os2Rect {
    pub x_left: i32,
    pub y_bottom: i32,
    pub x_right: i32,
    pub y_top: i32,
}

impl Os2Rect {
    pub const fn new(x_left: i32, y_bottom: i32, x_right: i32, y_top: i32) -> Self {
        Self {
            x_left,
            y_bottom,
            x_right,
            y_top,
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.x_right <= self.x_left || self.y_top <= self.y_bottom
    }

    pub const fn contains_point(&self, pt: Os2Point) -> bool {
        pt.x >= self.x_left
            && pt.x < self.x_right
            && pt.y >= self.y_bottom
            && pt.y < self.y_top
    }

    pub fn intersect(&self, other: &Self) -> Option<Self> {
        let x_left = self.x_left.max(other.x_left);
        let y_bottom = self.y_bottom.max(other.y_bottom);
        let x_right = self.x_right.min(other.x_right);
        let y_top = self.y_top.min(other.y_top);
        let res = Self::new(x_left, y_bottom, x_right, y_top);
        if res.is_empty() { None } else { Some(res) }
    }

    pub fn offset(&mut self, dx: i32, dy: i32) {
        self.x_left = self.x_left.saturating_add(dx);
        self.x_right = self.x_right.saturating_add(dx);
        self.y_bottom = self.y_bottom.saturating_add(dy);
        self.y_top = self.y_top.saturating_add(dy);
    }
}

/// Top-down rectangle matching skins2 `rect` (`position.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SkinRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl SkinRect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn intersect(a: Self, b: Self) -> Option<Self> {
        if a.width <= 0 || a.height <= 0 || b.width <= 0 || b.height <= 0 {
            return None;
        }
        let x1 = a.x.max(b.x);
        let y1 = a.y.max(b.y);
        let x2 = a.x.saturating_add(a.width).min(b.x.saturating_add(b.width));
        let y2 = a.y.saturating_add(a.height).min(b.y.saturating_add(b.height));
        if x2 > x1 && y2 > y1 {
            Some(Self::new(x1, y1, x2 - x1, y2 - y1))
        } else {
            None
        }
    }
}

/// Subtract `b` from `a`, returning the disjoint non-empty remainder rectangles.
fn rect_diff(a: Os2Rect, b: Os2Rect) -> Vec<Os2Rect> {
    if a.is_empty() {
        return Vec::new();
    }
    let Some(ix) = a.intersect(&b) else {
        return vec![a];
    };
    let mut out = Vec::with_capacity(4);
    if a.x_left < ix.x_left {
        out.push(Os2Rect::new(a.x_left, a.y_bottom, ix.x_left, a.y_top));
    }
    if ix.x_right < a.x_right {
        out.push(Os2Rect::new(ix.x_right, a.y_bottom, a.x_right, a.y_top));
    }
    if a.y_bottom < ix.y_bottom {
        out.push(Os2Rect::new(ix.x_left, a.y_bottom, ix.x_right, ix.y_bottom));
    }
    if ix.y_top < a.y_top {
        out.push(Os2Rect::new(ix.x_left, ix.y_top, ix.x_right, a.y_top));
    }
    out
}

/// Pure-Rust representation of an OS/2 GPI transparency mask region (`HRGN`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Os2Region {
    handle: Hrgn,
    rects: Vec<Os2Rect>,
}

impl Os2Region {
    /// Creates an empty region with a unique `HRGN` identifier.
    pub fn empty() -> Self {
        Self {
            handle: alloc_handle(),
            rects: Vec::new(),
        }
    }

    /// Creates a region initialized from a single `Os2Rect`.
    pub fn from_rect(rect: Os2Rect) -> Self {
        let mut r = Self::empty();
        if !rect.is_empty() {
            r.rects.push(rect);
        }
        r
    }

    pub fn handle(&self) -> Hrgn {
        self.handle
    }

    pub fn rects(&self) -> &[Os2Rect] {
        &self.rects
    }

    pub fn is_empty(&self) -> bool {
        self.rects.is_empty()
    }

    pub fn clear(&mut self) {
        self.rects.clear();
    }

    pub fn offset(&mut self, dx: i32, dy: i32) {
        for r in &mut self.rects {
            r.offset(dx, dy);
        }
    }

    pub fn contains_point(&self, pt: Os2Point) -> bool {
        self.rects.iter().any(|r| r.contains_point(pt))
    }

    /// Mirrors `GpiPtInRegion` return codes (`PRGN_INSIDE` / `PRGN_OUTSIDE`).
    pub fn pt_in_region(&self, pt: Os2Point) -> i32 {
        if self.contains_point(pt) {
            PRGN_INSIDE
        } else {
            PRGN_OUTSIDE
        }
    }

    /// Mirrors `GpiCombineRegion(hps, dest, src1, src2, mode)`.
    pub fn combine(src1: &Self, src2: Option<&Self>, mode: u32) -> Self {
        let mut dest = Self::empty();
        match mode {
            CRGN_COPY => {
                dest.rects = src1.rects.clone();
            }
            CRGN_OR => {
                dest.rects = src1.rects.clone();
                if let Some(s2) = src2 {
                    for &r in &s2.rects {
                        if !r.is_empty() {
                            dest.rects.push(r);
                        }
                    }
                }
            }
            CRGN_AND => {
                if let Some(s2) = src2 {
                    for a in &src1.rects {
                        for b in &s2.rects {
                            if let Some(ix) = a.intersect(b) {
                                dest.rects.push(ix);
                            }
                        }
                    }
                }
            }
            CRGN_DIFF => {
                let mut current = src1.rects.clone();
                if let Some(s2) = src2 {
                    for sub in &s2.rects {
                        let mut next = Vec::with_capacity(current.len());
                        for r in current {
                            next.extend(rect_diff(r, *sub));
                        }
                        current = next;
                    }
                }
                dest.rects = current;
            }
            CRGN_XOR => {
                let left_only = Self::combine(src1, src2, CRGN_DIFF);
                let right_only = match src2 {
                    Some(s2) => Self::combine(s2, Some(src1), CRGN_DIFF),
                    None => Self::empty(),
                };
                dest.rects = left_only.rects;
                dest.rects.extend(right_only.rects);
            }
            _ => {}
        }
        dest
    }
}

/// Abstract bitmap interface mirroring `GenericBitmap`.
pub trait GenericBitmap {
    fn width(&self) -> i32;
    fn height(&self) -> i32;
    /// Returns raw 32-bpp BGRA bytes (`4 * width * height`), or `None` if empty.
    fn data(&self) -> Option<&[u8]>;
}

/// Concrete in-memory BGRA bitmap buffer implementing `GenericBitmap`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BitmapBuffer {
    width: i32,
    height: i32,
    bgra: Vec<u8>,
}

impl BitmapBuffer {
    pub fn new(width: i32, height: i32, bgra: Vec<u8>) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(
                "bitmap dimensions must be non-negative".to_owned(),
            ));
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or_else(|| VlcError::InvalidArg("bitmap size overflow".to_owned()))?;
        if bgra.len() < expected {
            return Err(VlcError::InvalidArg(format!(
                "bitmap buffer too small: got {}, expected at least {expected}",
                bgra.len()
            )));
        }
        Ok(Self {
            width,
            height,
            bgra,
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
        if self.bgra.is_empty() {
            None
        } else {
            Some(&self.bgra)
        }
    }
}

/// Abstract OS window target mirroring `OSWindow`.
pub trait OsWindow {
    fn handle(&self) -> Hwnd;
    fn width(&self) -> i32;
    fn height(&self) -> i32;
    fn apply_mask(&mut self, _mask: &Os2Region) {}
    #[allow(clippy::too_many_arguments)]
    fn blit_bgr24(
        &mut self,
        _x_src: i32,
        _y_src: i32,
        _width: i32,
        _height: i32,
        _x_dest: i32,
        _y_dest: i32,
        _src_width: i32,
        _src_height: i32,
        _src_bgr24: &[u8],
    ) {
    }
}

/// Abstract graphics surface trait mirroring `OSGraphics` (`os_graphics.hpp`).
pub trait OsGraphics {
    /// Clear the graphics.
    fn clear(&mut self, x_dest: i32, y_dest: i32, width: i32, height: i32);

    /// Render a bitmap on this graphics.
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

    /// Draw another graphics on this one.
    #[allow(clippy::too_many_arguments)]
    fn draw_graphics(
        &mut self,
        graphics: &dyn OsGraphics,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    );

    /// Draw an empty rectangle on the graphics (`color` is `#RRGGBB`).
    fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32);

    /// Draw a filled rectangle on the graphics (`color` is `#RRGGBB`).
    fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32);

    /// Set the shape of a window with the mask of this graphics.
    fn apply_mask_to_window(&mut self, window: &mut dyn OsWindow);

    /// Copy the graphics on a window.
    #[allow(clippy::too_many_arguments)]
    fn copy_to_window(
        &mut self,
        window: &mut dyn OsWindow,
        x_src: i32,
        y_src: i32,
        width: i32,
        height: i32,
        x_dest: i32,
        y_dest: i32,
    );

    /// Tell whether the pixel at the given position is visible.
    fn hit(&self, x: i32, y: i32) -> bool;

    /// Width of the graphics surface.
    fn width(&self) -> i32;

    /// Height of the graphics surface.
    fn height(&self) -> i32;

    /// Downcast helper for same-backend `draw_graphics` blitting.
    fn as_os2_graphics(&self) -> Option<&Os2Graphics> {
        None
    }
}

/// OS/2 implementation of `OSGraphics` (`OS2Graphics` from `os2_graphics.hpp`).
#[derive(Debug, Clone)]
pub struct Os2Graphics {
    /// Size of the image (`m_width`, `m_height`).
    m_width: i32,
    m_height: i32,
    /// Device context handle (`m_hdc`).
    m_hdc: Hdc,
    /// Presentation space handle (`m_hps`).
    m_hps: Hps,
    /// Bitmap handle (`m_hbm`).
    m_hbm: Hbitmap,
    /// Transparency mask handle (`m_mask`).
    m_mask: Hrgn,
    /// Backed transparency region corresponding to `m_mask`.
    mask_region: Os2Region,
    /// Backed 24-bpp BGR pixel buffer (`3 * m_width * m_height`).
    pixels_bgr24: Vec<u8>,
}

impl Os2Graphics {
    /// Creates a new OS/2 graphics surface with dimensions `(width, height)`.
    pub fn new(width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(
                "OS2Graphics dimensions must be non-negative".to_owned(),
            ));
        }
        let buf_len = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(3))
            .ok_or_else(|| VlcError::InvalidArg("OS2Graphics buffer size overflow".to_owned()))?;
        let mask_region = Os2Region::empty();
        let m_mask = mask_region.handle();
        Ok(Self {
            m_width: width,
            m_height: height,
            m_hdc: alloc_handle(),
            m_hps: alloc_handle(),
            m_hbm: alloc_handle(),
            m_mask,
            mask_region,
            pixels_bgr24: vec![0u8; buf_len],
        })
    }

    /// Clear the graphics (`clear(0, 0, -1, -1)` clears the entire mask).
    pub fn clear(&mut self, x_dest: i32, y_dest: i32, width: i32, height: i32) {
        if width <= 0 || height <= 0 {
            self.mask_region = Os2Region::empty();
            self.m_mask = self.mask_region.handle();
        } else {
            let rcl = Os2Rect::new(
                x_dest,
                self.invert_rect_y(y_dest.saturating_add(height)),
                x_dest.saturating_add(width),
                self.invert_rect_y(y_dest),
            );
            let sub = Os2Region::from_rect(rcl);
            self.mask_region = Os2Region::combine(&self.mask_region, Some(&sub), CRGN_DIFF);
            self.m_mask = self.mask_region.handle();
        }
    }

    /// Render a bitmap on this graphics.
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
        _blend: bool,
    ) {
        let src_w = bitmap.width();
        let src_h = bitmap.height();
        if !Self::check_boundaries(0, 0, src_w, src_h, &mut x_src, &mut y_src, &mut width, &mut height)
        {
            return;
        }
        if !Self::check_boundaries(
            0,
            0,
            self.m_width,
            self.m_height,
            &mut x_dest,
            &mut y_dest,
            &mut width,
            &mut height,
        ) {
            return;
        }
        let Some(bmp_data) = bitmap.data() else {
            return;
        };

        let mut local_mask = Os2Region::empty();
        for y in 0..height {
            let sy = y_src + y;
            let dy = y_dest + y;
            if sy < 0 || sy >= src_h || dy < 0 || dy >= self.m_height {
                continue;
            }
            let mut was_visible = false;
            let mut visible_segment_start = 0;

            for x in 0..width {
                let sx = x_src + x;
                let dx = x_dest + x;
                if sx < 0 || sx >= src_w {
                    if was_visible {
                        self.add_segment_in_region(
                            &mut local_mask,
                            visible_segment_start,
                            x,
                            y,
                            height,
                        );
                        was_visible = false;
                    }
                    continue;
                }
                let src_idx = ((sy as usize) * (src_w as usize) + (sx as usize)) * 4;
                if src_idx + 3 >= bmp_data.len() {
                    break;
                }
                let b = bmp_data[src_idx];
                let g = bmp_data[src_idx + 1];
                let r = bmp_data[src_idx + 2];
                let a = bmp_data[src_idx + 3];

                if a > 0 {
                    if dx >= 0 && dx < self.m_width {
                        self.set_pixel_bgr(dx, dy, b, g, r);
                    }
                    if !was_visible {
                        visible_segment_start = x;
                    }
                    was_visible = true;
                } else {
                    if was_visible {
                        self.add_segment_in_region(
                            &mut local_mask,
                            visible_segment_start,
                            x,
                            y,
                            height,
                        );
                    }
                    was_visible = false;
                }
            }
            if was_visible {
                self.add_segment_in_region(
                    &mut local_mask,
                    visible_segment_start,
                    width,
                    y,
                    height,
                );
            }
        }

        let dy_offset = self.invert_rect_y(y_dest + height);
        local_mask.offset(x_dest, dy_offset);
        self.mask_region = Os2Region::combine(&self.mask_region, Some(&local_mask), CRGN_OR);
        self.m_mask = self.mask_region.handle();
    }

    /// Draw another `Os2Graphics` (via `OsGraphics`) onto this one.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_graphics(
        &mut self,
        graphics: &dyn OsGraphics,
        mut x_src: i32,
        mut y_src: i32,
        mut x_dest: i32,
        mut y_dest: i32,
        mut width: i32,
        mut height: i32,
    ) {
        let Some(src_gfx) = graphics.as_os2_graphics() else {
            return;
        };
        if std::ptr::eq(self as *const Self, src_gfx as *const Self) {
            return;
        }
        let src_w = src_gfx.get_width();
        let src_h = src_gfx.get_height();
        if !Self::check_boundaries(0, 0, src_w, src_h, &mut x_src, &mut y_src, &mut width, &mut height)
        {
            return;
        }
        if !Self::check_boundaries(
            0,
            0,
            self.m_width,
            self.m_height,
            &mut x_dest,
            &mut y_dest,
            &mut width,
            &mut height,
        ) {
            return;
        }

        let src_rcl = Os2Rect::new(
            x_src,
            Self::invert_rect_y_with_height(y_src + height, src_h),
            x_src + width,
            Self::invert_rect_y_with_height(y_src, src_h),
        );
        let mut mask = Os2Region::from_rect(src_rcl);
        mask = Os2Region::combine(&src_gfx.mask_region, Some(&mask), CRGN_AND);

        let dx_offset = x_dest - x_src;
        let dy_offset =
            self.invert_rect_y(y_dest + height) - Self::invert_rect_y_with_height(y_src + height, src_h);
        mask.offset(dx_offset, dy_offset);

        for y in 0..height {
            let sy = y_src + y;
            let dy = y_dest + y;
            if sy < 0 || sy >= src_h || dy < 0 || dy >= self.m_height {
                continue;
            }
            for x in 0..width {
                let sx = x_src + x;
                let dx = x_dest + x;
                if sx < 0 || sx >= src_w || dx < 0 || dx >= self.m_width {
                    continue;
                }
                if src_gfx.hit(sx, sy) {
                    let idx = ((sy as usize) * (src_w as usize) + (sx as usize)) * 3;
                    if idx + 2 < src_gfx.pixels_bgr24.len() {
                        let b = src_gfx.pixels_bgr24[idx];
                        let g = src_gfx.pixels_bgr24[idx + 1];
                        let r = src_gfx.pixels_bgr24[idx + 2];
                        self.set_pixel_bgr(dx, dy, b, g, r);
                    }
                }
            }
        }

        self.mask_region = Os2Region::combine(&mask, Some(&self.mask_region), CRGN_OR);
        self.m_mask = self.mask_region.handle();
    }

    /// Draw an empty rectangle on the graphics (`color` is `#RRGGBB`).
    pub fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        if width <= 0 || height <= 0 {
            return;
        }
        let bottom = self.invert_rect_y(top.saturating_add(height));
        let l1 = Os2Region::from_rect(Os2Rect::new(
            left,
            bottom,
            left.saturating_add(width),
            bottom.saturating_add(1),
        ));
        let l2 = Os2Region::from_rect(Os2Rect::new(
            left.saturating_add(width - 1),
            bottom,
            left.saturating_add(width),
            bottom.saturating_add(height),
        ));
        let l3 = Os2Region::from_rect(Os2Rect::new(
            left,
            bottom.saturating_add(height - 1),
            left.saturating_add(width),
            bottom.saturating_add(height),
        ));
        let l4 = Os2Region::from_rect(Os2Rect::new(
            left,
            bottom,
            left.saturating_add(1),
            bottom.saturating_add(height),
        ));

        self.mask_region = Os2Region::combine(&self.mask_region, Some(&l1), CRGN_OR);
        self.mask_region = Os2Region::combine(&self.mask_region, Some(&l2), CRGN_OR);
        self.mask_region = Os2Region::combine(&self.mask_region, Some(&l3), CRGN_OR);
        self.mask_region = Os2Region::combine(&self.mask_region, Some(&l4), CRGN_OR);
        self.m_mask = self.mask_region.handle();

        let (b, g, r) = Self::unpack_rgb(color);
        let right = left.saturating_add(width - 1);
        let bottom_td = top.saturating_add(height - 1);
        for x in left..=right {
            self.set_pixel_bgr_if_in_bounds(x, top, b, g, r);
            self.set_pixel_bgr_if_in_bounds(x, bottom_td, b, g, r);
        }
        for y in top..=bottom_td {
            self.set_pixel_bgr_if_in_bounds(left, y, b, g, r);
            self.set_pixel_bgr_if_in_bounds(right, y, b, g, r);
        }
    }

    /// Draw a filled rectangle on the graphics (`color` is `#RRGGBB`).
    pub fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        if width <= 0 || height <= 0 {
            return;
        }
        let bottom = self.invert_rect_y(top.saturating_add(height));
        let rcl = Os2Rect::new(
            left,
            bottom,
            left.saturating_add(width),
            bottom.saturating_add(height),
        );
        let new_mask = Os2Region::from_rect(rcl);
        self.mask_region = Os2Region::combine(&self.mask_region, Some(&new_mask), CRGN_OR);
        self.m_mask = self.mask_region.handle();

        let (b, g, r) = Self::unpack_rgb(color);
        let x_start = left.max(0);
        let y_start = top.max(0);
        let x_end = left.saturating_add(width).min(self.m_width);
        let y_end = top.saturating_add(height).min(self.m_height);
        for y in y_start..y_end {
            for x in x_start..x_end {
                self.set_pixel_bgr(x, y, b, g, r);
            }
        }
    }

    /// Set the shape of a window with the mask of this graphics.
    pub fn apply_mask_to_window(&mut self, window: &mut dyn OsWindow) {
        let mask_copy = Os2Region::combine(&self.mask_region, None, CRGN_COPY);
        window.apply_mask(&mask_copy);
    }

    /// Copy the graphics on a window.
    #[allow(clippy::too_many_arguments)]
    pub fn copy_to_window(
        &mut self,
        window: &mut dyn OsWindow,
        x_src: i32,
        y_src: i32,
        width: i32,
        height: i32,
        x_dest: i32,
        y_dest: i32,
    ) {
        window.blit_bgr24(
            x_src,
            y_src,
            width,
            height,
            x_dest,
            y_dest,
            self.m_width,
            self.m_height,
            &self.pixels_bgr24,
        );
    }

    /// Tell whether the pixel at the given position is visible.
    pub fn hit(&self, x: i32, y: i32) -> bool {
        let ptl = Os2Point::new(x, self.invert_point_y(y));
        self.mask_region.pt_in_region(ptl) == PRGN_INSIDE
    }

    /// Getters for the size (`getWidth`, `getHeight`).
    pub const fn get_width(&self) -> i32 {
        self.m_width
    }

    pub const fn get_height(&self) -> i32 {
        self.m_height
    }

    /// Get the presentation space handle (`getPS`).
    pub const fn get_ps(&self) -> Hps {
        self.m_hps
    }

    /// Get the device context handle (`m_hdc`).
    pub const fn get_hdc(&self) -> Hdc {
        self.m_hdc
    }

    /// Get the bitmap handle (`m_hbm`).
    pub const fn get_hbm(&self) -> Hbitmap {
        self.m_hbm
    }

    /// Get the mask handle (`getMask`).
    pub const fn get_mask(&self) -> Hrgn {
        self.m_mask
    }

    /// Returns the backed transparency mask region.
    pub fn mask_region(&self) -> &Os2Region {
        &self.mask_region
    }

    /// Returns the `#RRGGBB` pixel color at `(x, y)` if in bounds.
    pub fn pixel_rgb(&self, x: i32, y: i32) -> Option<u32> {
        if x < 0 || y < 0 || x >= self.m_width || y >= self.m_height {
            return None;
        }
        let idx = ((y as usize) * (self.m_width as usize) + (x as usize)) * 3;
        let b = self.pixels_bgr24[idx] as u32;
        let g = self.pixels_bgr24[idx + 1] as u32;
        let r = self.pixels_bgr24[idx + 2] as u32;
        Some((r << 16) | (g << 8) | b)
    }

    /// Add a segment in a region (`addSegmentInRegion`).
    pub fn add_segment_in_region(
        &self,
        mask: &mut Os2Region,
        start: i32,
        end: i32,
        line: i32,
        height: i32,
    ) {
        let rcl = Os2Rect::new(
            start,
            Self::invert_rect_y_with_height(line + 1, height),
            end,
            Self::invert_rect_y_with_height(line, height),
        );
        let buffer = Os2Region::from_rect(rcl);
        *mask = Os2Region::combine(&buffer, Some(mask), CRGN_OR);
    }

    /// Check and clip boundaries for graphics and bitmaps (`checkBoundaries`).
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

    /// Invert Y of a point against the given height (`invertPointY(int y, int height)`).
    pub const fn invert_point_y_with_height(y: i32, height: i32) -> i32 {
        (height - 1) - y
    }

    /// Invert Y of a point against `m_height` (`invertPointY(int y)`).
    pub const fn invert_point_y(&self, y: i32) -> i32 {
        (self.m_height - 1) - y
    }

    /// Invert Y of a rectangle against the given height (`invertRectY(int y, int height)`).
    ///
    /// Bottom is inclusive, top is exclusive: short for `(height - 1) - (y - 1)`.
    pub const fn invert_rect_y_with_height(y: i32, height: i32) -> i32 {
        height - y
    }

    /// Invert Y of a rectangle against `m_height` (`invertRectY(int y)`).
    ///
    /// Bottom is inclusive, top is exclusive: short for `(m_height - 1) - (y - 1)`.
    pub const fn invert_rect_y(&self, y: i32) -> i32 {
        self.m_height - y
    }

    const fn unpack_rgb(color: u32) -> (u8, u8, u8) {
        let r = ((color >> 16) & 0xff) as u8;
        let g = ((color >> 8) & 0xff) as u8;
        let b = (color & 0xff) as u8;
        (b, g, r)
    }

    fn set_pixel_bgr(&mut self, x: i32, y: i32, b: u8, g: u8, r: u8) {
        let idx = ((y as usize) * (self.m_width as usize) + (x as usize)) * 3;
        self.pixels_bgr24[idx] = b;
        self.pixels_bgr24[idx + 1] = g;
        self.pixels_bgr24[idx + 2] = r;
    }

    fn set_pixel_bgr_if_in_bounds(&mut self, x: i32, y: i32, b: u8, g: u8, r: u8) {
        if x >= 0 && y >= 0 && x < self.m_width && y < self.m_height {
            self.set_pixel_bgr(x, y, b, g, r);
        }
    }
}

impl OsGraphics for Os2Graphics {
    fn clear(&mut self, x_dest: i32, y_dest: i32, width: i32, height: i32) {
        Os2Graphics::clear(self, x_dest, y_dest, width, height);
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
        Os2Graphics::draw_bitmap(self, bitmap, x_src, y_src, x_dest, y_dest, width, height, blend);
    }

    fn draw_graphics(
        &mut self,
        graphics: &dyn OsGraphics,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    ) {
        Os2Graphics::draw_graphics(self, graphics, x_src, y_src, x_dest, y_dest, width, height);
    }

    fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        Os2Graphics::draw_rect(self, left, top, width, height, color);
    }

    fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        Os2Graphics::fill_rect(self, left, top, width, height, color);
    }

    fn apply_mask_to_window(&mut self, window: &mut dyn OsWindow) {
        Os2Graphics::apply_mask_to_window(self, window);
    }

    fn copy_to_window(
        &mut self,
        window: &mut dyn OsWindow,
        x_src: i32,
        y_src: i32,
        width: i32,
        height: i32,
        x_dest: i32,
        y_dest: i32,
    ) {
        Os2Graphics::copy_to_window(self, window, x_src, y_src, width, height, x_dest, y_dest);
    }

    fn hit(&self, x: i32, y: i32) -> bool {
        Os2Graphics::hit(self, x, y)
    }

    fn width(&self) -> i32 {
        self.get_width()
    }

    fn height(&self) -> i32 {
        self.get_height()
    }

    fn as_os2_graphics(&self) -> Option<&Os2Graphics> {
        Some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockWindow {
        hwnd: Hwnd,
        w: i32,
        h: i32,
        last_mask: Option<Os2Region>,
        last_blit: Option<(i32, i32, i32, i32, i32, i32, usize)>,
    }

    impl OsWindow for MockWindow {
        fn handle(&self) -> Hwnd {
            self.hwnd
        }
        fn width(&self) -> i32 {
            self.w
        }
        fn height(&self) -> i32 {
            self.h
        }
        fn apply_mask(&mut self, mask: &Os2Region) {
            self.last_mask = Some(mask.clone());
        }
        fn blit_bgr24(
            &mut self,
            x_src: i32,
            y_src: i32,
            width: i32,
            height: i32,
            x_dest: i32,
            y_dest: i32,
            _src_width: i32,
            _src_height: i32,
            src_bgr24: &[u8],
        ) {
            self.last_blit = Some((x_src, y_src, width, height, x_dest, y_dest, src_bgr24.len()));
        }
    }

    #[test]
    fn test_y_inversions_and_boundaries() {
        let gfx = Os2Graphics::new(10, 8).unwrap();
        assert_eq!(gfx.invert_point_y(0), 7);
        assert_eq!(gfx.invert_point_y(7), 0);
        assert_eq!(Os2Graphics::invert_point_y_with_height(2, 5), 2);
        assert_eq!(gfx.invert_rect_y(0), 8);
        assert_eq!(gfx.invert_rect_y(8), 0);
        assert_eq!(Os2Graphics::invert_rect_y_with_height(3, 10), 7);

        let mut xt = 4;
        let mut yt = 2;
        let mut wt = -1;
        let mut ht = -1;
        assert!(Os2Graphics::check_boundaries(
            0, 0, 10, 8, &mut xt, &mut yt, &mut wt, &mut ht
        ));
        assert_eq!((xt, yt, wt, ht), (4, 2, 6, 6));

        let mut out_x = 12;
        let mut out_y = 0;
        let mut out_w = 4;
        let mut out_h = 4;
        assert!(!Os2Graphics::check_boundaries(
            0, 0, 10, 8, &mut out_x, &mut out_y, &mut out_w, &mut out_h
        ));
    }

    #[test]
    fn test_fill_draw_rect_and_clear() {
        let mut gfx = Os2Graphics::new(10, 10).unwrap();
        gfx.fill_rect(2, 2, 4, 4, 0x11_22_33);
        assert!(gfx.hit(2, 2));
        assert!(gfx.hit(5, 5));
        assert!(!gfx.hit(1, 2));
        assert_eq!(gfx.pixel_rgb(3, 4), Some(0x11_22_33));

        // Punch a 2x2 hole in the center of the filled rect
        gfx.clear(3, 3, 2, 2);
        assert!(gfx.hit(2, 2));
        assert!(!gfx.hit(3, 3));
        assert!(!gfx.hit(4, 4));
        assert!(gfx.hit(5, 5));

        // Full clear
        gfx.clear(0, 0, -1, -1);
        assert!(!gfx.hit(2, 2));

        // Hollow rectangle
        gfx.draw_rect(1, 1, 5, 4, 0xAA_BB_CC);
        assert!(gfx.hit(1, 1));
        assert!(gfx.hit(5, 4));
        assert!(!gfx.hit(3, 2));
        assert_eq!(gfx.pixel_rgb(1, 1), Some(0xAA_BB_CC));
    }

    #[test]
    fn test_draw_bitmap_alpha_mask() {
        // 3x2 BGRA bitmap: row 0 = [opaque, transparent, opaque], row 1 = [transparent, opaque, opaque]
        let bgra = vec![
            0x01, 0x02, 0x03, 0xff, // (0,0) visible
            0x00, 0x00, 0x00, 0x00, // (1,0) transparent
            0x10, 0x20, 0x30, 0x80, // (2,0) visible
            0x00, 0x00, 0x00, 0x00, // (0,1) transparent
            0x40, 0x50, 0x60, 0xff, // (1,1) visible
            0x70, 0x80, 0x90, 0xff, // (2,1) visible
        ];
        let bmp = BitmapBuffer::new(3, 2, bgra).unwrap();
        let mut gfx = Os2Graphics::new(8, 8).unwrap();
        gfx.draw_bitmap(&bmp, 0, 0, 2, 3, -1, -1, false);

        assert!(gfx.hit(2, 3));
        assert!(!gfx.hit(3, 3));
        assert!(gfx.hit(4, 3));
        assert!(!gfx.hit(2, 4));
        assert!(gfx.hit(3, 4));
        assert!(gfx.hit(4, 4));
        assert_eq!(gfx.pixel_rgb(2, 3), Some(0x03_02_01));
        assert_eq!(gfx.pixel_rgb(4, 4), Some(0x90_80_70));
    }

    #[test]
    fn test_draw_graphics_and_window_handoff() {
        let mut src = Os2Graphics::new(6, 6).unwrap();
        src.fill_rect(1, 1, 3, 3, 0xFE_DC_BA);
        src.clear(2, 2, 1, 1);

        let mut dst = Os2Graphics::new(8, 8).unwrap();
        dst.draw_graphics(&src, 1, 1, 4, 2, 3, 3);

        assert!(dst.hit(4, 2));
        assert!(!dst.hit(5, 3));
        assert!(dst.hit(6, 4));
        assert_eq!(dst.pixel_rgb(4, 2), Some(0xFE_DC_BA));

        let mut win = MockWindow {
            hwnd: 42,
            w: 8,
            h: 8,
            ..Default::default()
        };
        dst.apply_mask_to_window(&mut win);
        dst.copy_to_window(&mut win, 4, 2, 3, 3, 0, 0);

        let applied = win.last_mask.expect("mask applied");
        assert!(applied.contains_point(Os2Point::new(4, dst.invert_point_y(2))));
        assert!(!applied.contains_point(Os2Point::new(5, dst.invert_point_y(3))));
        assert_eq!(win.last_blit, Some((4, 2, 3, 3, 0, 0, 8 * 8 * 3)));
    }
}
