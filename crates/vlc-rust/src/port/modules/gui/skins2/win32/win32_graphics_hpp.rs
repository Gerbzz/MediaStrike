//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/win32/win32_graphics.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/win32/win32_graphics.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with LGPL-2.1-or-later MediaStrike crate provenance.
//!
//! Provides the Win32-oriented implementation (`Win32Graphics`) of the skins2
//! `OSGraphics` abstraction using pure-Rust, safe representations of Win32 GDI
//! device contexts (`Win32DeviceContext` / `Hdc`) and clipping/shape regions
//! (`Win32Region` / `Hrgn`).

use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

/// Win32 `BLENDFUNCTION` alpha format flag (`AC_SRC_ALPHA`).
pub const AC_SRC_ALPHA: u8 = 1;

/// Win32 `BLENDFUNCTION` blend operation (`AC_SRC_OVER`).
pub const AC_SRC_OVER: u8 = 0;

/// Win32 `BITMAPINFOHEADER` uncompressed RGB format (`BI_RGB`).
pub const BI_RGB: u32 = 0;

/// Minimum alpha value (strictly greater than zero) required for a bitmap pixel
/// to be included in the transparency mask (`a > 0`).
pub const HIT_ALPHA_THRESHOLD: u8 = 0;

/// Opaque Win32 device context identifier (`HDC`).
pub type Hdc = u64;

/// Opaque Win32 region handle alias (`HRGN`).
pub type Hrgn = Win32Region;

static NEXT_HDC_ID: AtomicU64 = AtomicU64::new(1);

fn allocate_hdc_id() -> Hdc {
    NEXT_HDC_ID.fetch_add(1, Ordering::Relaxed)
}

/// Region combination modes corresponding to Win32 `CombineRgn` (`RGN_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RgnCombineMode {
    /// Union of two regions (`RGN_OR`).
    Or,
    /// Intersection of two regions (`RGN_AND`).
    And,
    /// Difference `src1 \ src2` (`RGN_DIFF`).
    Diff,
    /// Exact copy of `src1` (`RGN_COPY`).
    Copy,
}

/// Axis-aligned integer rectangle mirroring `rect` in `modules/gui/skins2/utils/position.hpp`.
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

/// Pure-Rust representation of a Win32 `HRGN` pixel mask as a list of rectangles.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Win32Region {
    rects: Vec<Rect2i>,
}

impl Win32Region {
    /// Create an empty region (`CreateRectRgn(0, 0, 0, 0)`).
    pub const fn empty() -> Self {
        Self { rects: Vec::new() }
    }

    /// Create a rectangular region (`CreateRectRgn(left, top, right, bottom)`).
    pub fn from_rect(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        match Rect2i::from_ltrb(left, top, right, bottom) {
            Some(r) => Self { rects: vec![r] },
            None => Self::empty(),
        }
    }

    /// Returns `true` if the region contains no pixels.
    pub fn is_empty(&self) -> bool {
        self.rects.is_empty()
    }

    /// Read-only slice of constituent rectangles.
    pub fn rects(&self) -> &[Rect2i] {
        &self.rects
    }

    /// Translate the region by `(dx, dy)` (`OffsetRgn`).
    pub fn offset(&mut self, dx: i32, dy: i32) {
        for r in &mut self.rects {
            r.x = r.x.saturating_add(dx);
            r.y = r.y.saturating_add(dy);
        }
    }

    /// Test whether `(x, y)` falls inside the region (`PtInRegion`).
    pub fn pt_in_region(&self, x: i32, y: i32) -> bool {
        self.rects.iter().any(|r| r.contains(x, y))
    }

    /// Combine two regions according to `mode` (`CombineRgn`).
    pub fn combine(src1: &Self, src2: Option<&Self>, mode: RgnCombineMode) -> Self {
        match mode {
            RgnCombineMode::Copy => src1.clone(),
            RgnCombineMode::Or => {
                let mut combined = src1.clone();
                if let Some(other) = src2 {
                    for &r in &other.rects {
                        combined.push_rect_coalesced(r);
                    }
                }
                combined
            }
            RgnCombineMode::And => {
                let Some(other) = src2 else {
                    return Self::empty();
                };
                let mut rects = Vec::new();
                for &a in &src1.rects {
                    for &b in &other.rects {
                        if let Some(inter) = Rect2i::intersect(a, b) {
                            rects.push(inter);
                        }
                    }
                }
                Self { rects }
            }
            RgnCombineMode::Diff => {
                let Some(other) = src2 else {
                    return src1.clone();
                };
                let mut current = src1.rects.clone();
                for &sub in &other.rects {
                    let mut next = Vec::with_capacity(current.len());
                    for r in current {
                        next.extend(r.subtract(sub));
                    }
                    current = next;
                }
                Self { rects: current }
            }
        }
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

/// Pure-Rust representation of a Win32 GDI memory device context (`HDC`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Win32DeviceContext {
    handle: Hdc,
    width: i32,
    height: i32,
    /// Linear pixel storage in `[B, G, R, A]` byte order.
    pixels: Vec<u8>,
    /// Active clipping region selected via `SelectClipRgn`.
    clip_region: Option<Win32Region>,
}

impl Win32DeviceContext {
    /// Allocate a new compatible memory DC of `width x height` pixels.
    pub fn try_new(width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "Win32DeviceContext dimensions must be non-negative: {width}x{height}"
            )));
        }
        let byte_len = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or(VlcError::NoMem)?;

        Ok(Self {
            handle: allocate_hdc_id(),
            width,
            height,
            pixels: vec![0; byte_len],
            clip_region: None,
        })
    }

    /// Opaque Win32 `HDC` identifier.
    pub const fn handle(&self) -> Hdc {
        self.handle
    }

    /// Width of the selected compatible bitmap in pixels.
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Height of the selected compatible bitmap in pixels.
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Read-only access to the `[B, G, R, A]` backing buffer.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Mutable access to the `[B, G, R, A]` backing buffer.
    pub fn pixels_mut(&mut self) -> &mut [u8] {
        &mut self.pixels
    }

    /// Currently selected clip region (`SelectClipRgn`), if any.
    pub fn clip_region(&self) -> Option<&Win32Region> {
        self.clip_region.as_ref()
    }

    /// Select a clipping region onto this DC (`SelectClipRgn`).
    pub fn select_clip_rgn(&mut self, region: Option<Win32Region>) {
        self.clip_region = region;
    }

    /// Read the `[B, G, R, A]` pixel at `(x, y)` if inside bounds.
    pub fn pixel_at(&self, x: i32, y: i32) -> Option<[u8; 4]> {
        let off = pixel_offset(self.width, self.height, x, y)?;
        let s = self.pixels.get(off..off + 4)?;
        Some([s[0], s[1], s[2], s[3]])
    }

    /// Write a `[B, G, R, A]` pixel at `(x, y)` if in bounds and inside the clip region.
    fn write_pixel_clipped(&mut self, x: i32, y: i32, bgra: [u8; 4]) {
        if let Some(clip) = &self.clip_region {
            if !clip.pt_in_region(x, y) {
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

/// Concrete `[B, G, R, A]` bitmap for standalone or test usage.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Win32BitmapBuffer {
    width: i32,
    height: i32,
    data: Vec<u8>,
}

impl Win32BitmapBuffer {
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

impl GenericBitmap for Win32BitmapBuffer {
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

/// Abstract window target corresponding to `OSWindow` / `Win32Window` (`os_window.hpp`).
pub trait OsWindow {
    /// Apply a copied region mask to the window (`SetWindowRgn`).
    fn set_window_rgn(&mut self, region: Win32Region, redraw: bool);

    /// Copy pixels from a source `Win32DeviceContext` onto the window (`BitBlt`).
    fn bit_blt(
        &mut self,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        src_dc: &Win32DeviceContext,
        x_src: i32,
        y_src: i32,
    );
}

/// In-memory `OsWindow` implementation capturing `SetWindowRgn` and `BitBlt` operations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Win32WindowSurface {
    width: i32,
    height: i32,
    pixels: Vec<u8>,
    window_region: Win32Region,
    redraw_count: u64,
}

impl Win32WindowSurface {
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
            width,
            height,
            pixels: vec![0; len],
            window_region: Win32Region::empty(),
            redraw_count: 0,
        })
    }

    /// Current region applied via `set_window_rgn`.
    pub fn window_region(&self) -> &Win32Region {
        &self.window_region
    }

    /// Number of times `set_window_rgn(..., true)` was invoked.
    pub const fn redraw_count(&self) -> u64 {
        self.redraw_count
    }

    /// Read a `[B, G, R, A]` pixel at `(x, y)` from the window backing surface.
    pub fn pixel_at(&self, x: i32, y: i32) -> Option<[u8; 4]> {
        let off = pixel_offset(self.width, self.height, x, y)?;
        let s = self.pixels.get(off..off + 4)?;
        Some([s[0], s[1], s[2], s[3]])
    }
}

impl OsWindow for Win32WindowSurface {
    fn set_window_rgn(&mut self, region: Win32Region, redraw: bool) {
        self.window_region = region;
        if redraw {
            self.redraw_count += 1;
        }
    }

    fn bit_blt(
        &mut self,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        src_dc: &Win32DeviceContext,
        x_src: i32,
        y_src: i32,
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
                let Some(px) = src_dc.pixel_at(sx, sy) else {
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

    /// Draw another `Win32Graphics` onto this one (`drawGraphics`).
    #[allow(clippy::too_many_arguments)]
    fn draw_graphics(
        &mut self,
        graphics: &Win32Graphics,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    );

    /// Draw an empty 1px-bordered rectangle (`color` is `#RRGGBB`).
    fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32);

    /// Draw a filled rectangle (`color` is `#RRGGBB`).
    fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32);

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

/// Win32 implementation of `OSGraphics` (`class Win32Graphics: public OSGraphics`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Win32Graphics {
    /// Interface thread identifier (`intf_thread_t *pIntf`).
    intf_id: usize,
    /// Width of the image (`m_width`).
    width: i32,
    /// Height of the image (`m_height`).
    height: i32,
    /// Device context (`m_hDC`).
    dc: Win32DeviceContext,
    /// Transparency mask (`m_mask`).
    mask: Win32Region,
}

impl Win32Graphics {
    /// Construct a `Win32Graphics` surface (`Win32Graphics(intf_thread_t *pIntf, int width, int height)`).
    pub fn try_new(intf_id: usize, width: i32, height: i32) -> VlcResult<Self> {
        let dc = Win32DeviceContext::try_new(width, height)?;
        Ok(Self {
            intf_id,
            width,
            height,
            dc,
            mask: Win32Region::empty(),
        })
    }

    /// Construct a `Win32Graphics` surface, clamping negative dimensions to `0`.
    pub fn new(intf_id: usize, width: i32, height: i32) -> VlcResult<Self> {
        Self::try_new(intf_id, width.max(0), height.max(0))
    }

    /// Associated `intf_thread_t` identifier (`getIntf()`).
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Get the width (`getWidth() const`).
    pub const fn get_width(&self) -> i32 {
        self.width
    }

    /// Get the height (`getHeight() const`).
    pub const fn get_height(&self) -> i32 {
        self.height
    }

    /// Get the device context handle (`getDC() const`).
    pub const fn get_dc_handle(&self) -> Hdc {
        self.dc.handle()
    }

    /// Get a reference to the backing device context.
    pub const fn get_dc(&self) -> &Win32DeviceContext {
        &self.dc
    }

    /// Get the transparency mask (`getMask() const`).
    pub const fn get_mask(&self) -> &Win32Region {
        &self.mask
    }

    /// Clear the entire graphics surface using upstream default arguments `(0, 0, -1, -1)`.
    pub fn clear_all(&mut self) {
        self.clear(0, 0, -1, -1);
    }

    /// Clear the graphics (`clear(int xDest = 0, int yDest = 0, int width = -1, int height = -1)`).
    pub fn clear(&mut self, x_dest: i32, y_dest: i32, width: i32, height: i32) {
        if width <= 0 || height <= 0 {
            self.mask = Win32Region::empty();
        } else {
            let rect_rgn = Win32Region::from_rect(
                x_dest,
                y_dest,
                x_dest.saturating_add(width),
                y_dest.saturating_add(height),
            );
            self.mask = Win32Region::combine(&self.mask, Some(&rect_rgn), RgnCombineMode::Diff);
        }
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
        _blend: bool,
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

        let mut bmp_mask = Win32Region::empty();
        for y in 0..height {
            let mut was_visible = false;
            let mut visible_segment_start = 0;
            for x in 0..width {
                let Some(off) = pixel_offset(bmp_w, bmp_h, x_src + x, y_src + y) else {
                    continue;
                };
                let a = bmp_data[off + 3];
                if a > HIT_ALPHA_THRESHOLD {
                    if !was_visible {
                        visible_segment_start = x;
                    }
                    was_visible = true;
                } else if was_visible {
                    Self::add_segment_in_region(&mut bmp_mask, visible_segment_start, x, y);
                    was_visible = false;
                }
            }
            if was_visible {
                Self::add_segment_in_region(&mut bmp_mask, visible_segment_start, width, y);
            }
        }

        bmp_mask.offset(x_dest, y_dest);
        self.dc.select_clip_rgn(Some(bmp_mask.clone()));

        for y in 0..height {
            for x in 0..width {
                let Some(src_off) = pixel_offset(bmp_w, bmp_h, x_src + x, y_src + y) else {
                    continue;
                };
                let src_px = [
                    bmp_data[src_off],
                    bmp_data[src_off + 1],
                    bmp_data[src_off + 2],
                    bmp_data[src_off + 3],
                ];
                let dx = x_dest + x;
                let dy = y_dest + y;
                let dst_px = self.dc.pixel_at(dx, dy).unwrap_or([0, 0, 0, 0]);
                let out = alpha_blend_bgra(dst_px, src_px);
                self.dc.write_pixel_clipped(dx, dy, out);
            }
        }

        self.mask = Win32Region::combine(&self.mask, Some(&bmp_mask), RgnCombineMode::Or);
    }

    /// Draw another `Win32Graphics` onto this one (`drawGraphics`).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_graphics(
        &mut self,
        graphics: &Win32Graphics,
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

        let rect_rgn = Win32Region::from_rect(
            x_src,
            y_src,
            x_src.saturating_add(width),
            y_src.saturating_add(height),
        );
        let mut mask =
            Win32Region::combine(graphics.get_mask(), Some(&rect_rgn), RgnCombineMode::And);
        mask.offset(x_dest - x_src, y_dest - y_src);

        self.dc.select_clip_rgn(Some(mask.clone()));
        for row in 0..height {
            for col in 0..width {
                if let Some(px) = graphics.dc.pixel_at(x_src + col, y_src + row) {
                    self.dc.write_pixel_clipped(x_dest + col, y_dest + row, px);
                }
            }
        }

        self.mask = Win32Region::combine(&mask, Some(&self.mask), RgnCombineMode::Or);
    }

    /// Draw an empty rectangle on the graphics (`color` is `#RRGGBB`).
    pub fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        if width <= 0 || height <= 0 {
            return;
        }
        let right = left.saturating_add(width);
        let bottom = top.saturating_add(height);

        let l1 = Win32Region::from_rect(left, top, right, top.saturating_add(1));
        let l2 = Win32Region::from_rect(right.saturating_sub(1), top, right, bottom);
        let l3 = Win32Region::from_rect(left, bottom.saturating_sub(1), right, bottom);
        let l4 = Win32Region::from_rect(left, top, left.saturating_add(1), bottom);

        self.mask = Win32Region::combine(&self.mask, Some(&l1), RgnCombineMode::Or);
        self.mask = Win32Region::combine(&self.mask, Some(&l2), RgnCombineMode::Or);
        self.mask = Win32Region::combine(&self.mask, Some(&l3), RgnCombineMode::Or);
        self.mask = Win32Region::combine(&self.mask, Some(&l4), RgnCombineMode::Or);
        self.dc.select_clip_rgn(Some(self.mask.clone()));

        let bgra = rgb_to_bgra(color);
        for x in left..right {
            self.dc.write_pixel_clipped(x, top, bgra);
            self.dc
                .write_pixel_clipped(x, bottom.saturating_sub(1), bgra);
        }
        for y in top..bottom {
            self.dc.write_pixel_clipped(left, y, bgra);
            self.dc.write_pixel_clipped(right.saturating_sub(1), y, bgra);
        }
    }

    /// Draw a filled rectangle on the graphics (`color` is `#RRGGBB`).
    pub fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        if width <= 0 || height <= 0 {
            return;
        }
        let right = left.saturating_add(width);
        let bottom = top.saturating_add(height);
        let new_mask = Win32Region::from_rect(left, top, right, bottom);
        self.mask = Win32Region::combine(&self.mask, Some(&new_mask), RgnCombineMode::Or);
        self.dc.select_clip_rgn(Some(self.mask.clone()));

        let bgra = rgb_to_bgra(color);
        for y in top..bottom {
            for x in left..right {
                self.dc.write_pixel_clipped(x, y, bgra);
            }
        }
    }

    /// Set the shape of a window with the mask of this graphics (`applyMaskToWindow`).
    pub fn apply_mask_to_window(&self, window: &mut dyn OsWindow) {
        let mask_copy = Win32Region::combine(&self.mask, None, RgnCombineMode::Copy);
        window.set_window_rgn(mask_copy, true);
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
        window.bit_blt(x_dest, y_dest, width, height, &self.dc, x_src, y_src);
    }

    /// Tell whether the pixel at the given position is visible (`hit(int x, int y) const`).
    pub fn hit(&self, x: i32, y: i32) -> bool {
        self.mask.pt_in_region(x, y)
    }

    /// Add a horizontal visible segment `[start, end)` at row `line` into `mask`
    /// (`addSegmentInRegion(HRGN &rMask, int start, int end, int line)`).
    fn add_segment_in_region(mask: &mut Win32Region, start: i32, end: i32, line: i32) {
        let buffer = Win32Region::from_rect(start, line, end, line.saturating_add(1));
        *mask = Win32Region::combine(&buffer, Some(mask), RgnCombineMode::Or);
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

impl OsGraphics for Win32Graphics {
    fn clear(&mut self, x_dest: i32, y_dest: i32, width: i32, height: i32) {
        Win32Graphics::clear(self, x_dest, y_dest, width, height);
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
        Win32Graphics::draw_bitmap(self, bitmap, x_src, y_src, x_dest, y_dest, width, height, blend);
    }

    fn draw_graphics(
        &mut self,
        graphics: &Win32Graphics,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    ) {
        Win32Graphics::draw_graphics(self, graphics, x_src, y_src, x_dest, y_dest, width, height);
    }

    fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        Win32Graphics::draw_rect(self, left, top, width, height, color);
    }

    fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        Win32Graphics::fill_rect(self, left, top, width, height, color);
    }

    fn apply_mask_to_window(&self, window: &mut dyn OsWindow) {
        Win32Graphics::apply_mask_to_window(self, window);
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
        Win32Graphics::copy_to_window(self, window, x_src, y_src, width, height, x_dest, y_dest);
    }

    fn hit(&self, x: i32, y: i32) -> bool {
        Win32Graphics::hit(self, x, y)
    }

    fn get_width(&self) -> i32 {
        Win32Graphics::get_width(self)
    }

    fn get_height(&self) -> i32 {
        Win32Graphics::get_height(self)
    }
}

/// Convert `#RRGGBB` color integer into `[B, G, R, 0xFF]`.
#[inline]
const fn rgb_to_bgra(color: u32) -> [u8; 4] {
    let r = ((color & 0x00FF_0000) >> 16) as u8;
    let g = ((color & 0x0000_FF00) >> 8) as u8;
    let b = (color & 0x0000_00FF) as u8;
    [b, g, r, 0xFF]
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

/// Composite `src` over `dst` (`[B, G, R, A]`) using integer source-over alpha blending.
#[inline]
fn alpha_blend_bgra(dst: [u8; 4], src: [u8; 4]) -> [u8; 4] {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_rect_draw_rect_and_clear_mask() {
        let mut gfx = Win32Graphics::try_new(7, 16, 16).expect("valid surface");
        assert_eq!(gfx.get_width(), 16);
        assert_eq!(gfx.get_height(), 16);
        assert!(gfx.get_dc_handle() > 0);
        assert!(!gfx.hit(4, 4));

        gfx.fill_rect(2, 2, 8, 8, 0x11_22_33);
        assert!(gfx.hit(2, 2));
        assert!(gfx.hit(9, 9));
        assert!(!gfx.hit(10, 10));
        assert_eq!(gfx.get_dc().pixel_at(5, 5), Some([0x33, 0x22, 0x11, 0xFF]));

        gfx.clear(4, 4, 4, 4);
        assert!(!gfx.hit(5, 5));
        assert!(gfx.hit(2, 2));
        assert!(gfx.hit(9, 9));

        gfx.clear_all();
        assert!(!gfx.hit(2, 2));

        gfx.draw_rect(1, 1, 5, 5, 0xAA_BB_CC);
        assert!(gfx.hit(1, 1));
        assert!(gfx.hit(5, 5));
        assert!(!gfx.hit(3, 3));
        assert_eq!(gfx.get_dc().pixel_at(1, 1), Some([0xCC, 0xBB, 0xAA, 0xFF]));
    }

    #[test]
    fn draw_bitmap_builds_alpha_mask_and_blits_to_window() {
        // 3x2 bitmap: row 0 has [transparent, opaque, opaque]; row 1 has [opaque, transparent, opaque].
        let bmp = Win32BitmapBuffer::from_bgra(
            3,
            2,
            vec![
                0, 0, 0, 0, // (0,0) transparent
                10, 20, 30, 255, // (1,0) opaque
                40, 50, 60, 255, // (2,0) opaque
                70, 80, 90, 255, // (0,1) opaque
                0, 0, 0, 0, // (1,1) transparent
                100, 110, 120, 128, // (2,1) semi-transparent
            ],
        )
        .expect("valid bitmap");

        let mut gfx = Win32Graphics::try_new(1, 10, 10).expect("valid surface");
        gfx.draw_bitmap(&bmp, 0, 0, 2, 3, -1, -1, true);

        assert!(!gfx.hit(2, 3));
        assert!(gfx.hit(3, 3));
        assert!(gfx.hit(4, 3));
        assert!(gfx.hit(2, 4));
        assert!(!gfx.hit(3, 4));
        assert!(gfx.hit(4, 4));

        let mut win = Win32WindowSurface::try_new(10, 10).expect("valid window");
        gfx.apply_mask_to_window(&mut win);
        assert_eq!(win.redraw_count(), 1);
        assert!(win.window_region().pt_in_region(3, 3));
        assert!(!win.window_region().pt_in_region(2, 3));

        gfx.copy_to_window(&mut win, 2, 3, 3, 2, 1, 1);
        assert_eq!(win.pixel_at(2, 1), Some([10, 20, 30, 255]));
        assert_eq!(win.pixel_at(1, 2), Some([70, 80, 90, 255]));
    }

    #[test]
    fn draw_graphics_respects_source_mask_and_boundary_clipping() {
        let mut src = Win32Graphics::try_new(0, 6, 6).expect("src");
        src.fill_rect(1, 1, 3, 3, 0xFF_00_80);

        let mut dst = Win32Graphics::try_new(0, 8, 8).expect("dst");
        dst.draw_graphics(&src, 0, 0, 4, 4, 6, 6);

        // Source mask pixel (1,1) maps to (5,5) in dst; (0,0) was transparent.
        assert!(!dst.hit(4, 4));
        assert!(dst.hit(5, 5));
        assert!(dst.hit(7, 7));
        assert!(!dst.hit(8, 8));
        assert_eq!(dst.get_dc().pixel_at(5, 5), Some([0x80, 0x00, 0xFF, 0xFF]));

        // check_boundaries expands -1 extents and rejects disjoint regions.
        let mut xt = -2;
        let mut yt = 1;
        let mut wt = -1;
        let mut ht = 3;
        assert!(Win32Graphics::check_boundaries(
            0, 0, 6, 6, &mut xt, &mut yt, &mut wt, &mut ht
        ));
        assert_eq!((xt, yt, wt, ht), (0, 1, 4, 3));

        let mut dx = 20;
        let mut dy = 20;
        let mut dw = 4;
        let mut dh = 4;
        assert!(!Win32Graphics::check_boundaries(
            0, 0, 6, 6, &mut dx, &mut dy, &mut dw, &mut dh
        ));
    }

    #[test]
    fn invalid_dimensions_return_error() {
        assert!(Win32Graphics::try_new(0, -1, 10).is_err());
        assert!(Win32Graphics::try_new(0, 10, -5).is_err());
        assert!(Win32BitmapBuffer::from_bgra(2, 2, vec![0; 4]).is_err());
    }
}
