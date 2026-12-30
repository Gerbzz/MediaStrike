//! Pure-Rust port of upstream `videolan/vlc` `modules/gui/skins2/os2/os2_graphics.cpp`
//! (and its paired declaration `modules/gui/skins2/os2/os2_graphics.hpp`).
//!
//! Upstream copyright and license provenance:
//! - Copyright (C) 2003, 2013 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière, KO Myung-Hun
//! - Licensed under the GNU General Public License, version 2 or later
//!   (`GPL-2.0-or-later`).
//!
//! In upstream VLC, `os2_graphics.cpp` (guarded by `OS2_SKINS`) implements
//! `OS2Graphics`, the OS/2 Presentation Manager / GPI backend for `OSGraphics`:
//! 24-bit RGB/BGR memory device context and presentation space management,
//! bottom-up OS/2 coordinate inversion, scanline-based 1-bit alpha region mask
//! construction (`HRGN`), masked bitmap and graphics blitting, rectangle
//! drawing/filling, window copying, and hit-testing.

#[allow(unused_imports)]
use crate::prelude::*;

/// Upstream preprocessor guard name gating the OS/2 skins2 graphics backend.
pub const UPSTREAM_OS2_SKINS_GUARD: &str = "OS2_SKINS";

/// OS/2 `DevOpenDC` memory device context type (`OD_MEMORY`).
pub const OD_MEMORY: u32 = 8;
/// OS/2 `GpiCreatePS` page units in pels (`PU_PELS`).
pub const PU_PELS: u32 = 0x0008;
/// OS/2 `GpiCreatePS` default format (`GPIF_DEFAULT`).
pub const GPIF_DEFAULT: u32 = 0x0000;
/// OS/2 `GpiCreatePS` micro presentation space (`GPIT_MICRO`).
pub const GPIT_MICRO: u32 = 0x1000;
/// OS/2 `GpiCreatePS` associate DC (`GPIA_ASSOC`).
pub const GPIA_ASSOC: u32 = 0x4000;
/// OS/2 `GpiCreateLogColorTable` RGB mode (`LCOLF_RGB`).
pub const LCOLF_RGB: u32 = 3;

/// OS/2 `GpiCombineRegion` mode: logical OR / union (`CRGN_OR`).
pub const CRGN_OR: u32 = 1;
/// OS/2 `GpiCombineRegion` mode: copy source 1 (`CRGN_COPY`).
pub const CRGN_COPY: u32 = 2;
/// OS/2 `GpiCombineRegion` mode: logical AND / intersection (`CRGN_AND`).
pub const CRGN_AND: u32 = 4;
/// OS/2 `GpiCombineRegion` mode: difference `src1 - src2` (`CRGN_DIFF`).
pub const CRGN_DIFF: u32 = 5;

/// OS/2 `GpiBitBlt` raster operation: direct source copy (`ROP_SRCCOPY`).
pub const ROP_SRCCOPY: u32 = 0x00CC;
/// OS/2 `GpiBitBlt` compression option: ignore omitted bits (`BBO_IGNORE`).
pub const BBO_IGNORE: u32 = 2;
/// OS/2 `GpiPtInRegion` return value indicating point is inside region (`PRGN_INSIDE`).
pub const PRGN_INSIDE: i32 = 2;
/// OS/2 `GpiPtInRegion` return value indicating point is outside region (`PRGN_OUTSIDE`).
pub const PRGN_OUTSIDE: i32 = 1;

/// Safe handle representing upstream `intf_thread_t *pIntf`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct IntfThreadRef {
    pub id: usize,
}

impl IntfThreadRef {
    /// Creates an interface reference from an identifier.
    pub const fn new(id: usize) -> Self {
        Self { id }
    }
}

/// OS/2 GPI 2D integer point (`POINTL`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct PointL {
    pub x: i32,
    pub y: i32,
}

impl PointL {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// OS/2 GPI size structure (`SIZEL`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SizeL {
    pub cx: i32,
    pub cy: i32,
}

impl SizeL {
    pub const fn new(cx: i32, cy: i32) -> Self {
        Self { cx, cy }
    }
}

/// OS/2 GPI bottom-up rectangle (`RECTL`: `y_bottom` inclusive, `y_top` exclusive).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct RectL {
    pub x_left: i32,
    pub y_bottom: i32,
    pub x_right: i32,
    pub y_top: i32,
}

impl RectL {
    /// Creates a new `RectL`.
    pub const fn new(x_left: i32, y_bottom: i32, x_right: i32, y_top: i32) -> Self {
        Self {
            x_left,
            y_bottom,
            x_right,
            y_top,
        }
    }

    /// Empty rectangle `{0, 0, 0, 0}`.
    pub const EMPTY: Self = Self {
        x_left: 0,
        y_bottom: 0,
        x_right: 0,
        y_top: 0,
    };

    /// Returns `true` when the rectangle has zero or negative area.
    pub const fn is_empty(self) -> bool {
        self.x_left >= self.x_right || self.y_bottom >= self.y_top
    }

    /// Returns `true` if `pt` lies inside `[x_left, x_right) x [y_bottom, y_top)`.
    pub const fn contains_point(self, pt: PointL) -> bool {
        pt.x >= self.x_left && pt.x < self.x_right && pt.y >= self.y_bottom && pt.y < self.y_top
    }

    /// Returns the intersection of two rectangles, or `None` if disjoint/empty.
    pub fn intersect(self, other: Self) -> Option<Self> {
        let x_left = self.x_left.max(other.x_left);
        let y_bottom = self.y_bottom.max(other.y_bottom);
        let x_right = self.x_right.min(other.x_right);
        let y_top = self.y_top.min(other.y_top);
        let r = Self::new(x_left, y_bottom, x_right, y_top);
        if r.is_empty() { None } else { Some(r) }
    }

    /// Shifts this rectangle by `(dx, dy)`.
    pub const fn offset(self, dx: i32, dy: i32) -> Self {
        Self {
            x_left: self.x_left.saturating_add(dx),
            y_bottom: self.y_bottom.saturating_add(dy),
            x_right: self.x_right.saturating_add(dx),
            y_top: self.y_top.saturating_add(dy),
        }
    }

    /// Splits `self` minus `cut` into up to 4 non-overlapping sub-rectangles.
    fn subtract(self, cut: Self) -> Vec<Self> {
        let Some(inter) = self.intersect(cut) else {
            return if self.is_empty() {
                Vec::new()
            } else {
                vec![self]
            };
        };

        let mut out = Vec::with_capacity(4);
        if self.x_left < inter.x_left {
            out.push(Self::new(
                self.x_left,
                self.y_bottom,
                inter.x_left,
                self.y_top,
            ));
        }
        if inter.x_right < self.x_right {
            out.push(Self::new(
                inter.x_right,
                self.y_bottom,
                self.x_right,
                self.y_top,
            ));
        }
        if self.y_bottom < inter.y_bottom {
            out.push(Self::new(
                inter.x_left,
                self.y_bottom,
                inter.x_right,
                inter.y_bottom,
            ));
        }
        if inter.y_top < self.y_top {
            out.push(Self::new(
                inter.x_left,
                inter.y_top,
                inter.x_right,
                self.y_top,
            ));
        }
        out
    }
}

/// OS/2 `BITMAPINFOHEADER` metadata used for 24-bpp DIB creation and scanlines.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct BitmapInfoHeader {
    pub cb_fix: u32,
    pub cx: i32,
    pub cy: i32,
    pub c_planes: u16,
    pub c_bit_count: u16,
}

impl BitmapInfoHeader {
    /// Standard size of OS/2 `BITMAPINFOHEADER` in bytes.
    pub const CB_FIX: u32 = 16;

    /// Constructs a 24-bit single-plane `BITMAPINFOHEADER`.
    pub const fn new_24bpp(width: i32, height: i32) -> Self {
        Self {
            cb_fix: Self::CB_FIX,
            cx: width,
            cy: height,
            c_planes: 1,
            c_bit_count: 24,
        }
    }

    /// Computes the 4-byte-aligned scanline stride in bytes, matching upstream:
    /// `((bmp.cBitCount * bmp.cx + 31) / 32) * bmp.cPlanes * 4`.
    pub fn row_stride_bytes(&self) -> usize {
        if self.cx <= 0 || self.c_planes == 0 || self.c_bit_count == 0 {
            return 0;
        }
        let bits = (self.c_bit_count as usize).saturating_mul(self.cx as usize);
        ((bits + 31) / 32)
            .saturating_mul(self.c_planes as usize)
            .saturating_mul(4)
    }
}

/// Skins2 top-down rectangle (`rect` from `modules/gui/skins2/utils/position.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

    /// Mirrors `rect::areDisjunct`.
    pub const fn are_disjunct(rect2: Self, rect1: Self) -> bool {
        if rect1.width <= 0 || rect1.height <= 0 || rect2.width <= 0 || rect2.height <= 0 {
            return true;
        }
        rect2.y + rect2.height - 1 < rect1.y
            || rect2.y > rect1.y + rect1.height - 1
            || rect2.x > rect1.x + rect1.width - 1
            || rect2.x + rect2.width - 1 < rect1.x
    }

    /// Mirrors `rect::intersect`.
    pub fn intersect(rect1: Self, rect2: Self) -> Option<Self> {
        if Self::are_disjunct(rect1, rect2) {
            return None;
        }
        let left = rect1.x.max(rect2.x);
        let right = (rect1.x + rect1.width - 1).min(rect2.x + rect2.width - 1);
        let top = rect1.y.max(rect2.y);
        let bottom = (rect1.y + rect1.height - 1).min(rect2.y + rect2.height - 1);
        let out = Self::new(left, top, right - left + 1, bottom - top + 1);
        if out.width > 0 && out.height > 0 {
            Some(out)
        } else {
            None
        }
    }
}

/// Safe pure-Rust model of an OS/2 GPI region (`HRGN`), storing disjoint `RectL`s.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Os2Region {
    rects: Vec<RectL>,
}

impl Os2Region {
    /// Creates an empty region (`GpiCreateRegion` with `{0, 0, 0, 0}`).
    pub const fn empty() -> Self {
        Self { rects: Vec::new() }
    }

    /// Creates a region from a single `RectL` (`GpiCreateRegion(hps, 1, &rcl)`).
    pub fn from_rect(rect: RectL) -> Self {
        if rect.is_empty() {
            Self::empty()
        } else {
            Self { rects: vec![rect] }
        }
    }

    /// Returns the disjoint rectangles composing this region.
    pub fn rects(&self) -> &[RectL] {
        &self.rects
    }

    /// Returns `true` if the region contains no non-empty rectangles.
    pub fn is_empty(&self) -> bool {
        self.rects.is_empty()
    }

    /// Mirrors `GpiPtInRegion`: returns `PRGN_INSIDE` or `PRGN_OUTSIDE`.
    pub fn pt_in_region(&self, pt: PointL) -> i32 {
        if self.rects.iter().any(|r| r.contains_point(pt)) {
            PRGN_INSIDE
        } else {
            PRGN_OUTSIDE
        }
    }

    /// Mirrors `GpiOffsetRegion`.
    pub fn offset(&mut self, ptl: PointL) {
        for r in &mut self.rects {
            *r = r.offset(ptl.x, ptl.y);
        }
    }

    /// Mirrors `GpiCombineRegion` for `CRGN_OR`, `CRGN_AND`, `CRGN_DIFF`, `CRGN_COPY`.
    pub fn combine(src1: &Self, src2: Option<&Self>, mode: u32) -> VlcResult<Self> {
        match mode {
            CRGN_COPY => Ok(src1.clone()),
            CRGN_AND => {
                let s2 = src2.ok_or_else(|| {
                    VlcError::InvalidArg("CRGN_AND requires two source regions".to_owned())
                })?;
                let mut out = Vec::new();
                for &r1 in &src1.rects {
                    for &r2 in &s2.rects {
                        if let Some(inter) = r1.intersect(r2) {
                            out.push(inter);
                        }
                    }
                }
                Ok(Self { rects: out })
            }
            CRGN_DIFF => {
                let s2 = src2.ok_or_else(|| {
                    VlcError::InvalidArg("CRGN_DIFF requires two source regions".to_owned())
                })?;
                let mut current = src1.rects.clone();
                for &cut in &s2.rects {
                    let mut next = Vec::new();
                    for r in current {
                        next.extend(r.subtract(cut));
                    }
                    current = next;
                }
                Ok(Self { rects: current })
            }
            CRGN_OR => {
                let s2 = src2.ok_or_else(|| {
                    VlcError::InvalidArg("CRGN_OR requires two source regions".to_owned())
                })?;
                let diff = Self::combine(s2, Some(src1), CRGN_DIFF)?;
                let mut out = src1.rects.clone();
                out.extend(diff.rects);
                Ok(Self { rects: out })
            }
            _ => Err(VlcError::Unsupported(format!(
                "unsupported GpiCombineRegion mode: {mode}"
            ))),
        }
    }
}

/// Trait mirroring upstream `GenericBitmap` used by `OS2Graphics::drawBitmap`.
///
/// Pixel data is a linear BGRA buffer (4 bytes per pixel: `B, G, R, A`).
pub trait GenericBitmap {
    fn width(&self) -> i32;
    fn height(&self) -> i32;
    fn data(&self) -> Option<&[u8]>;
}

/// Concrete in-memory BGRA bitmap implementing `GenericBitmap`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BitmapData {
    width: i32,
    height: i32,
    bgra: Option<Vec<u8>>,
}

impl BitmapData {
    /// Creates a `BitmapData` backed by a 4-byte-per-pixel BGRA buffer.
    pub fn new(width: i32, height: i32, bgra: Vec<u8>) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(
                "bitmap dimensions must be non-negative".to_owned(),
            ));
        }
        let expected = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4);
        if bgra.len() < expected {
            return Err(VlcError::InvalidArg(format!(
                "BGRA buffer too small: got {}, expected at least {}",
                bgra.len(),
                expected
            )));
        }
        Ok(Self {
            width,
            height,
            bgra: Some(bgra),
        })
    }

    /// Creates a `BitmapData` with no backing pixel buffer (`getData() == NULL`).
    pub const fn empty(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            bgra: None,
        }
    }
}

impl GenericBitmap for BitmapData {
    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }

    fn data(&self) -> Option<&[u8]> {
        self.bgra.as_deref()
    }
}

/// Safe representation of an `OS2Window` target surface (`OSWindow` / `OS2Window`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Os2WindowSurface {
    pub hwnd: usize,
    pub width: i32,
    pub height: i32,
    /// 24-bpp BGR pixel buffer (`width * height * 3` bytes, top-down).
    pub pixels_bgr: Vec<u8>,
    /// Optional window clip region (note: `applyMaskToWindow` in upstream comments out `WinSetClipRegion`).
    pub clip_region: Option<Os2Region>,
}

impl Os2WindowSurface {
    /// Creates an `Os2WindowSurface` with the given handle (`HWND`) and size.
    pub fn new(hwnd: usize, width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(
                "window dimensions must be non-negative".to_owned(),
            ));
        }
        let len = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(3);
        Ok(Self {
            hwnd,
            width,
            height,
            pixels_bgr: vec![0; len],
            clip_region: None,
        })
    }

    /// Mirrors `OS2Window::getHandle()`.
    pub const fn handle(&self) -> usize {
        self.hwnd
    }

    /// Mirrors `WinQueryWindowRect(hWnd, &rcl)` (`{ 0, 0, width, height }`).
    pub const fn query_window_rect(&self) -> RectL {
        RectL::new(0, 0, self.width, self.height)
    }

    /// Reads the BGR triplet at top-down `(x, y)` if inside bounds.
    pub fn pixel_bgr(&self, x: i32, y: i32) -> Option<[u8; 3]> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 3;
        Some([
            self.pixels_bgr[idx],
            self.pixels_bgr[idx + 1],
            self.pixels_bgr[idx + 2],
        ])
    }
}

/// OS/2 implementation of `OSGraphics` (`OS2Graphics` in `os2_graphics.cpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Os2Graphics {
    intf: Option<IntfThreadRef>,
    width: i32,
    height: i32,
    /// Simulated memory DC (`m_hdc`), presentation space (`m_hps`), bitmap (`m_hbm`).
    hdc: usize,
    hps: usize,
    hbm: usize,
    color_table_mode: u32,
    ps_flags: u32,
    /// Transparency mask (`m_mask`) in OS/2 bottom-up `RECTL` coordinates.
    mask: Os2Region,
    /// 24-bpp BGR pixel buffer (`width * height * 3` bytes, top-down logical rows).
    pixels_bgr: Vec<u8>,
    /// Diagnostic messages emitted via `msg_Err(getIntf(), ...)` in upstream.
    error_log: Vec<String>,
}

/// Exact upstream C++ class name alias for `Os2Graphics`.
#[allow(non_camel_case_types)]
pub type OS2Graphics = Os2Graphics;

impl Os2Graphics {
    /// Mirrors `OS2Graphics::OS2Graphics(intf_thread_t *pIntf, int width, int height)`.
    ///
    /// Opens an `OD_MEMORY` DC, creates a `PU_PELS | GPIF_DEFAULT | GPIT_MICRO | GPIA_ASSOC`
    /// presentation space, sets `LCOLF_RGB` color table mode, allocates a 24-bpp bitmap,
    /// and initializes an empty `m_mask` region.
    pub fn new(intf: Option<IntfThreadRef>, width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "OS2Graphics requires non-negative dimensions, got {width}x{height}"
            )));
        }
        let len = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(3);
        Ok(Self {
            intf,
            width,
            height,
            hdc: 1,
            hps: 1,
            hbm: 1,
            color_table_mode: LCOLF_RGB,
            ps_flags: PU_PELS | GPIF_DEFAULT | GPIT_MICRO | GPIA_ASSOC,
            mask: Os2Region::empty(),
            pixels_bgr: vec![0; len],
            error_log: Vec::new(),
        })
    }

    /// Returns the associated `intf_thread_t` reference (`getIntf()`).
    pub const fn intf(&self) -> Option<IntfThreadRef> {
        self.intf
    }

    /// Mirrors `OS2Graphics::getWidth()`.
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Mirrors `OS2Graphics::getHeight()`.
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Mirrors `OS2Graphics::getPS()`.
    pub const fn ps(&self) -> usize {
        self.hps
    }

    /// Returns the simulated `HDC` (`m_hdc`) and `HBITMAP` (`m_hbm`) handles.
    pub const fn dc_and_bitmap(&self) -> (usize, usize) {
        (self.hdc, self.hbm)
    }

    /// Returns the configured presentation space flags and color table mode.
    pub const fn ps_config(&self) -> (u32, u32) {
        (self.ps_flags, self.color_table_mode)
    }

    /// Mirrors `OS2Graphics::getMask()`.
    pub const fn mask(&self) -> &Os2Region {
        &self.mask
    }

    /// Returns recorded `msg_Err` diagnostics.
    pub fn error_log(&self) -> &[String] {
        &self.error_log
    }

    /// Reads the BGR pixel at top-down `(x, y)` if inside bounds.
    pub fn pixel_bgr(&self, x: i32, y: i32) -> Option<[u8; 3]> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 3;
        Some([
            self.pixels_bgr[idx],
            self.pixels_bgr[idx + 1],
            self.pixels_bgr[idx + 2],
        ])
    }

    /// Mirrors `invertPointY(int y, int height)`.
    pub const fn invert_point_y_for(y: i32, height: i32) -> i32 {
        (height - 1) - y
    }

    /// Mirrors `invertPointY(int y)` against `self.height`.
    pub const fn invert_point_y(&self, y: i32) -> i32 {
        Self::invert_point_y_for(y, self.height)
    }

    /// Mirrors `invertRectY(int y, int height)`.
    pub const fn invert_rect_y_for(y: i32, height: i32) -> i32 {
        height - y
    }

    /// Mirrors `invertRectY(int y)` against `self.height`.
    pub const fn invert_rect_y(&self, y: i32) -> i32 {
        Self::invert_rect_y_for(y, self.height)
    }

    /// Mirrors `OS2Graphics::checkBoundaries`.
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

    /// Mirrors `OS2Graphics::addSegmentInRegion`.
    pub fn add_segment_in_region(
        mask: &mut Os2Region,
        start: i32,
        end: i32,
        line: i32,
        height: i32,
    ) -> VlcResult<()> {
        let rcl = RectL::new(
            start,
            Self::invert_rect_y_for(line + 1, height),
            end,
            Self::invert_rect_y_for(line, height),
        );
        let buffer = Os2Region::from_rect(rcl);
        *mask = Os2Region::combine(&buffer, Some(mask), CRGN_OR)?;
        Ok(())
    }

    /// Mirrors `OS2Graphics::clear(int xDest, int yDest, int width, int height)`.
    pub fn clear(&mut self, x_dest: i32, y_dest: i32, width: i32, height: i32) -> VlcResult<()> {
        if width <= 0 || height <= 0 {
            self.mask = Os2Region::empty();
        } else {
            let rcl = RectL::new(
                x_dest,
                self.invert_rect_y(y_dest + height),
                x_dest + width,
                self.invert_rect_y(y_dest),
            );
            let region = Os2Region::from_rect(rcl);
            self.mask = Os2Region::combine(&self.mask, Some(&region), CRGN_DIFF)?;
        }
        Ok(())
    }

    /// Mirrors `OS2Graphics::drawBitmap`.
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
    ) -> VlcResult<()> {
        if !Self::check_boundaries(
            0,
            0,
            bitmap.width(),
            bitmap.height(),
            &mut x_src,
            &mut y_src,
            &mut width,
            &mut height,
        ) {
            self.error_log
                .push("empty source! pls, debug your skin".to_owned());
            return Ok(());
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
            self.error_log
                .push("out of reach destination! pls, debug your skin".to_owned());
            return Ok(());
        }

        let Some(bmp_data) = bitmap.data() else {
            return Ok(());
        };

        let bmp_w = bitmap.width() as usize;
        let bmp_header = BitmapInfoHeader::new_24bpp(width, height);
        let row_stride = bmp_header.row_stride_bytes();
        let mut temp_bgr = vec![0u8; (height as usize).saturating_mul(row_stride)];
        let mut mask = Os2Region::empty();

        for y in 0..height {
            let mut was_visible = false;
            let mut visible_segment_start = 0;
            let src_row_base = ((y_src + y) as usize) * bmp_w * 4;
            let dst_row_base = (y as usize) * row_stride;

            for x in 0..width {
                let src_idx = src_row_base + ((x_src + x) as usize) * 4;
                if src_idx + 3 >= bmp_data.len() {
                    return Err(VlcError::InvalidArg(
                        "bitmap BGRA buffer truncated during drawBitmap".to_owned(),
                    ));
                }
                let b = bmp_data[src_idx];
                let g = bmp_data[src_idx + 1];
                let r = bmp_data[src_idx + 2];
                let a = bmp_data[src_idx + 3];

                let dst_idx = dst_row_base + (x as usize) * 3;
                temp_bgr[dst_idx] = b;
                temp_bgr[dst_idx + 1] = g;
                temp_bgr[dst_idx + 2] = r;

                if a > 0 {
                    if !was_visible {
                        visible_segment_start = x;
                    }
                    was_visible = true;
                } else {
                    if was_visible {
                        Self::add_segment_in_region(
                            &mut mask,
                            visible_segment_start,
                            x,
                            y,
                            height,
                        )?;
                    }
                    was_visible = false;
                }
            }

            if was_visible {
                Self::add_segment_in_region(&mut mask, visible_segment_start, width, y, height)?;
            }
        }

        // Apply the mask to the internal DC and blit visible pixels (`ROP_SRCCOPY`).
        let ptl = PointL::new(x_dest, self.invert_rect_y(y_dest + height));
        mask.offset(ptl);

        self.blit_masked_24bpp(
            &temp_bgr,
            row_stride,
            0,
            0,
            x_dest,
            y_dest,
            width,
            height,
            &mask,
        );

        // Add the bitmap mask to the global graphics mask.
        self.mask = Os2Region::combine(&self.mask, Some(&mask), CRGN_OR)?;
        Ok(())
    }

    /// Mirrors `OS2Graphics::drawGraphics`.
    pub fn draw_graphics(
        &mut self,
        graphics: &Os2Graphics,
        mut x_src: i32,
        mut y_src: i32,
        mut x_dest: i32,
        mut y_dest: i32,
        mut width: i32,
        mut height: i32,
    ) -> VlcResult<()> {
        if !Self::check_boundaries(
            0,
            0,
            graphics.width(),
            graphics.height(),
            &mut x_src,
            &mut y_src,
            &mut width,
            &mut height,
        ) {
            self.error_log
                .push("nothing to draw from graphics source".to_owned());
            return Ok(());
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
            self.error_log
                .push("out of reach destination! pls, debug your skin".to_owned());
            return Ok(());
        }

        let h = graphics.height();
        let rcl = RectL::new(
            x_src,
            Self::invert_rect_y_for(y_src + height, h),
            x_src + width,
            Self::invert_rect_y_for(y_src, h),
        );
        let mut mask = Os2Region::combine(graphics.mask(), Some(&Os2Region::from_rect(rcl)), CRGN_AND)?;

        let ptl = PointL::new(
            x_dest - x_src,
            self.invert_rect_y(y_dest + height) - Self::invert_rect_y_for(y_src + height, h),
        );
        mask.offset(ptl);

        let src_stride = (graphics.width() as usize).saturating_mul(3);
        self.blit_masked_24bpp(
            &graphics.pixels_bgr,
            src_stride,
            x_src,
            y_src,
            x_dest,
            y_dest,
            width,
            height,
            &mask,
        );

        self.mask = Os2Region::combine(&mask, Some(&self.mask), CRGN_OR)?;
        Ok(())
    }

    /// Mirrors `OS2Graphics::fillRect(int left, int top, int width, int height, uint32_t color)`.
    pub fn fill_rect(
        &mut self,
        left: i32,
        top: i32,
        width: i32,
        height: i32,
        color: u32,
    ) -> VlcResult<()> {
        if width <= 0 || height <= 0 {
            return Ok(());
        }
        let bottom = self.invert_rect_y(top + height);
        let rcl = RectL::new(left, bottom, left + width, bottom + height);
        let new_mask = Os2Region::from_rect(rcl);
        self.mask = Os2Region::combine(&self.mask, Some(&new_mask), CRGN_OR)?;

        let bgr = rgb_u32_to_bgr(color);
        for y in top..(top + height) {
            for x in left..(left + width) {
                self.set_pixel_if_masked(x, y, bgr);
            }
        }
        Ok(())
    }

    /// Mirrors `OS2Graphics::drawRect(int left, int top, int width, int height, uint32_t color)`.
    pub fn draw_rect(
        &mut self,
        left: i32,
        top: i32,
        width: i32,
        height: i32,
        color: u32,
    ) -> VlcResult<()> {
        if width <= 0 || height <= 0 {
            return Ok(());
        }
        let bottom = self.invert_rect_y(top + height);
        let l1 = Os2Region::from_rect(RectL::new(left, bottom, left + width, bottom + 1));
        let l2 = Os2Region::from_rect(RectL::new(
            left + width - 1,
            bottom,
            left + width,
            bottom + height,
        ));
        let l3 = Os2Region::from_rect(RectL::new(
            left,
            bottom + height - 1,
            left + width,
            bottom + height,
        ));
        let l4 = Os2Region::from_rect(RectL::new(left, bottom, left + 1, bottom + height));

        for edge in [&l1, &l2, &l3, &l4] {
            self.mask = Os2Region::combine(&self.mask, Some(edge), CRGN_OR)?;
        }

        let bgr = rgb_u32_to_bgr(color);
        // Top & bottom edges
        for x in left..(left + width) {
            self.set_pixel_if_masked(x, top, bgr);
            self.set_pixel_if_masked(x, top + height - 1, bgr);
        }
        // Left & right edges
        for y in top..(top + height) {
            self.set_pixel_if_masked(left, y, bgr);
            self.set_pixel_if_masked(left + width - 1, y, bgr);
        }
        Ok(())
    }

    /// Mirrors `OS2Graphics::applyMaskToWindow(OSWindow &rWindow)`.
    ///
    /// Note: upstream copies `m_mask` via `GpiCombineRegion(..., CRGN_COPY)`, leaves
    /// `WinSetClipRegion(hWnd, mask)` commented out, and destroys the temporary copy.
    /// Returns the copied region for inspection while preserving upstream behavior.
    pub fn apply_mask_to_window(&self, _window: &mut Os2WindowSurface) -> VlcResult<Os2Region> {
        Os2Region::combine(&self.mask, None, CRGN_COPY)
    }

    /// Mirrors `OS2Graphics::copyToWindow`.
    pub fn copy_to_window(
        &self,
        window: &mut Os2WindowSurface,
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
        let _rcl = window.query_window_rect();
        for dy in 0..height {
            let sy = y_src + dy;
            let wy = y_dest + dy;
            if sy < 0 || sy >= self.height || wy < 0 || wy >= window.height {
                continue;
            }
            for dx in 0..width {
                let sx = x_src + dx;
                let wx = x_dest + dx;
                if sx < 0 || sx >= self.width || wx < 0 || wx >= window.width {
                    continue;
                }
                let s_idx = ((sy as usize) * (self.width as usize) + (sx as usize)) * 3;
                let w_idx = ((wy as usize) * (window.width as usize) + (wx as usize)) * 3;
                window.pixels_bgr[w_idx] = self.pixels_bgr[s_idx];
                window.pixels_bgr[w_idx + 1] = self.pixels_bgr[s_idx + 1];
                window.pixels_bgr[w_idx + 2] = self.pixels_bgr[s_idx + 2];
            }
        }
    }

    /// Mirrors `OS2Graphics::hit(int x, int y) const`.
    pub fn hit(&self, x: i32, y: i32) -> bool {
        let ptl = PointL::new(x, self.invert_point_y(y));
        self.mask.pt_in_region(ptl) == PRGN_INSIDE
    }

    fn set_pixel_if_masked(&mut self, x: i32, y: i32, bgr: [u8; 3]) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        if !self.hit(x, y) {
            return;
        }
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 3;
        self.pixels_bgr[idx] = bgr[0];
        self.pixels_bgr[idx + 1] = bgr[1];
        self.pixels_bgr[idx + 2] = bgr[2];
    }

    #[allow(clippy::too_many_arguments)]
    fn blit_masked_24bpp(
        &mut self,
        src_bgr: &[u8],
        src_stride: usize,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        clip_mask: &Os2Region,
    ) {
        for dy in 0..height {
            let sy = y_src + dy;
            let ty = y_dest + dy;
            if sy < 0 || ty < 0 || ty >= self.height {
                continue;
            }
            let src_row = (sy as usize).saturating_mul(src_stride);
            for dx in 0..width {
                let sx = x_src + dx;
                let tx = x_dest + dx;
                if sx < 0 || tx < 0 || tx >= self.width {
                    continue;
                }
                let ptl = PointL::new(tx, self.invert_point_y(ty));
                if clip_mask.pt_in_region(ptl) != PRGN_INSIDE {
                    continue;
                }
                let s_idx = src_row + (sx as usize) * 3;
                if s_idx + 2 >= src_bgr.len() {
                    continue;
                }
                let d_idx = ((ty as usize) * (self.width as usize) + (tx as usize)) * 3;
                self.pixels_bgr[d_idx] = src_bgr[s_idx];
                self.pixels_bgr[d_idx + 1] = src_bgr[s_idx + 1];
                self.pixels_bgr[d_idx + 2] = src_bgr[s_idx + 2];
            }
        }
    }
}

/// Converts a `#RRGGBB` `u32` color to `[B, G, R]`.
const fn rgb_u32_to_bgr(color: u32) -> [u8; 3] {
    let r = ((color >> 16) & 0xFF) as u8;
    let g = ((color >> 8) & 0xFF) as u8;
    let b = (color & 0xFF) as u8;
    [b, g, r]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os2_coordinate_inversion_and_bitmap_stride() {
        let gfx = OS2Graphics::new(Some(IntfThreadRef::new(1)), 10, 8).unwrap();
        assert_eq!(gfx.invert_point_y(0), 7);
        assert_eq!(gfx.invert_point_y(7), 0);
        assert_eq!(gfx.invert_rect_y(0), 8);
        assert_eq!(gfx.invert_rect_y(8), 0);
        assert_eq!(gfx.ps_config(), (PU_PELS | GPIF_DEFAULT | GPIT_MICRO | GPIA_ASSOC, LCOLF_RGB));

        // 1px wide 24bpp row aligns to 4 bytes; 5px (15 bytes) aligns to 16 bytes.
        assert_eq!(BitmapInfoHeader::new_24bpp(1, 1).row_stride_bytes(), 4);
        assert_eq!(BitmapInfoHeader::new_24bpp(5, 1).row_stride_bytes(), 16);
    }

    #[test]
    fn draw_bitmap_builds_alpha_mask_and_blits_visible_pixels() {
        // 4x2 BGRA bitmap:
        // row 0: [opaque red, transparent, opaque green, opaque blue]
        // row 1: [transparent, opaque white, transparent, transparent]
        let bgra = vec![
            0x00, 0x00, 0xFF, 0xFF, // (0,0) red, a=255
            0x11, 0x22, 0x33, 0x00, // (1,0) transparent
            0x00, 0xFF, 0x00, 0x80, // (2,0) green, a=128
            0xFF, 0x00, 0x00, 0xFF, // (3,0) blue, a=255
            0x44, 0x55, 0x66, 0x00, // (0,1) transparent
            0xFF, 0xFF, 0xFF, 0xFF, // (1,1) white, a=255
            0x77, 0x88, 0x99, 0x00, // (2,1) transparent
            0xAA, 0xBB, 0xCC, 0x00, // (3,1) transparent
        ];
        let bmp = BitmapData::new(4, 2, bgra).unwrap();
        let mut gfx = Os2Graphics::new(None, 8, 6).unwrap();

        gfx.draw_bitmap(&bmp, 0, 0, 2, 1, -1, -1, false).unwrap();

        assert!(gfx.hit(2, 1));
        assert!(!gfx.hit(3, 1));
        assert!(gfx.hit(4, 1));
        assert!(gfx.hit(5, 1));
        assert!(!gfx.hit(2, 2));
        assert!(gfx.hit(3, 2));
        assert!(!gfx.hit(4, 2));

        assert_eq!(gfx.pixel_bgr(2, 1), Some([0x00, 0x00, 0xFF]));
        assert_eq!(gfx.pixel_bgr(3, 1), Some([0x00, 0x00, 0x00]));
        assert_eq!(gfx.pixel_bgr(4, 1), Some([0x00, 0xFF, 0x00]));
        assert_eq!(gfx.pixel_bgr(5, 1), Some([0xFF, 0x00, 0x00]));
        assert_eq!(gfx.pixel_bgr(3, 2), Some([0xFF, 0xFF, 0xFF]));
    }

    #[test]
    fn fill_rect_draw_rect_clear_and_hit_test() {
        let mut gfx = Os2Graphics::new(None, 10, 10).unwrap();

        gfx.fill_rect(1, 2, 4, 3, 0x12_34_56).unwrap();
        assert!(gfx.hit(1, 2));
        assert!(gfx.hit(4, 4));
        assert!(!gfx.hit(5, 4));
        assert!(!gfx.hit(1, 5));
        assert_eq!(gfx.pixel_bgr(2, 3), Some([0x56, 0x34, 0x12]));

        // Clear a sub-rectangle out of the mask
        gfx.clear(2, 3, 2, 1).unwrap();
        assert!(!gfx.hit(2, 3));
        assert!(!gfx.hit(3, 3));
        assert!(gfx.hit(1, 3));
        assert!(gfx.hit(4, 3));

        // Hollow rectangle updates border mask and pixels
        gfx.draw_rect(6, 6, 3, 3, 0xAB_CD_EF).unwrap();
        assert!(gfx.hit(6, 6));
        assert!(gfx.hit(8, 8));
        assert!(!gfx.hit(7, 7));
        assert_eq!(gfx.pixel_bgr(6, 6), Some([0xEF, 0xCD, 0xAB]));
        assert_eq!(gfx.pixel_bgr(7, 7), Some([0x00, 0x00, 0x00]));

        // Full clear resets entire mask
        gfx.clear(0, 0, -1, -1).unwrap();
        assert!(gfx.mask().is_empty());
        assert!(!gfx.hit(6, 6));
    }

    #[test]
    fn draw_graphics_and_copy_to_window() {
        let mut src = Os2Graphics::new(None, 6, 6).unwrap();
        src.fill_rect(1, 1, 3, 3, 0xFF_80_40).unwrap();
        src.clear(2, 2, 1, 1).unwrap();

        let mut dst = Os2Graphics::new(None, 10, 10).unwrap();
        dst.draw_graphics(&src, 1, 1, 4, 5, 3, 3).unwrap();

        assert!(dst.hit(4, 5));
        assert!(!dst.hit(5, 6));
        assert!(dst.hit(6, 7));
        assert_eq!(dst.pixel_bgr(4, 5), Some([0x40, 0x80, 0xFF]));
        assert_eq!(dst.pixel_bgr(5, 6), Some([0x00, 0x00, 0x00]));

        let mut win = Os2WindowSurface::new(99, 12, 12).unwrap();
        let copied_mask = dst.apply_mask_to_window(&mut win).unwrap();
        assert_eq!(&copied_mask, dst.mask());

        dst.copy_to_window(&mut win, 4, 5, 3, 3, 1, 2);
        assert_eq!(win.pixel_bgr(1, 2), Some([0x40, 0x80, 0xFF]));
        assert_eq!(win.pixel_bgr(2, 3), Some([0x00, 0x00, 0x00]));
        assert_eq!(win.pixel_bgr(3, 4), Some([0x40, 0x80, 0xFF]));
    }

    #[test]
    fn check_boundaries_clips_and_logs_invalid_regions() {
        let mut gfx = Os2Graphics::new(None, 4, 4).unwrap();
        let empty = BitmapData::empty(2, 2);

        // Out-of-bounds source logs error and returns cleanly
        gfx.draw_bitmap(&empty, 5, 5, 0, 0, 2, 2, false).unwrap();
        assert_eq!(
            gfx.error_log().last().map(String::as_str),
            Some("empty source! pls, debug your skin")
        );

        // Out-of-bounds destination logs error and returns cleanly
        gfx.draw_bitmap(&empty, 0, 0, 10, 10, 2, 2, false).unwrap();
        assert_eq!(
            gfx.error_log().last().map(String::as_str),
            Some("out of reach destination! pls, debug your skin")
        );
    }
}
