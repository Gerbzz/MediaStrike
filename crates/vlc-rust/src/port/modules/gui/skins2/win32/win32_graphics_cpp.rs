//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/win32/win32_graphics.cpp`
//! (and its paired declarations from `win32_graphics.hpp`, `os_graphics.hpp`,
//! `generic_bitmap.hpp`, and `utils/position.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/win32/win32_graphics.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later

#![allow(dead_code)]

use std::any::Any;
use std::cmp::{max, min};

use crate::prelude::*;

/// Alpha blend operation: source over destination (`AC_SRC_OVER`).
pub const AC_SRC_OVER: u8 = 0x00;

/// Alpha format flag: source bitmap has per-pixel premultiplied alpha (`AC_SRC_ALPHA`).
pub const AC_SRC_ALPHA: u8 = 0x01;

/// Uncompressed RGB bitmap compression (`BI_RGB`).
pub const BI_RGB: u32 = 0;

/// DIB color table contains literal RGB values (`DIB_RGB_COLORS`).
pub const DIB_RGB_COLORS: u32 = 0;

/// Raster operation code for direct source copy (`SRCCOPY`).
pub const SRCCOPY: u32 = 0x00CC_0020;

/// Solid pen style (`PS_SOLID`).
pub const PS_SOLID: i32 = 0;

/// Win32 `BITMAPINFOHEADER` equivalent used when creating a 32-bpp DIB section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BitmapInfoHeader {
    pub bi_size: u32,
    pub bi_width: i32,
    pub bi_height: i32,
    pub bi_planes: u16,
    pub bi_bit_count: u16,
    pub bi_compression: u32,
    pub bi_size_image: u32,
}

impl BitmapInfoHeader {
    /// Creates a top-down 32-bpp BGRA `BITMAPINFOHEADER` matching `drawBitmap`.
    pub const fn new_top_down_bgra(width: i32, height: i32) -> Self {
        let abs_w = if width > 0 { width as u32 } else { 0 };
        let abs_h = if height > 0 { height as u32 } else { 0 };
        Self {
            bi_size: 40,
            bi_width: width,
            bi_height: -height,
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: BI_RGB,
            bi_size_image: abs_w.saturating_mul(abs_h).saturating_mul(4),
        }
    }
}

/// Win32 `BLENDFUNCTION` equivalent controlling `AlphaBlend`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlendFunction {
    pub blend_op: u8,
    pub blend_flags: u8,
    pub source_constant_alpha: u8,
    pub alpha_format: u8,
}

impl Default for BlendFunction {
    fn default() -> Self {
        Self {
            blend_op: AC_SRC_OVER,
            blend_flags: 0,
            source_constant_alpha: 0xff,
            alpha_format: AC_SRC_ALPHA,
        }
    }
}

/// Rectangle helper mirroring `skins2`'s `class rect` from `utils/position.hpp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SkinsRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl SkinsRect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` if `inner` is fully included within `outer`.
    pub const fn is_included(inner: Self, outer: Self) -> bool {
        inner.x >= outer.x
            && inner.x + inner.width <= outer.x + outer.width
            && inner.y >= outer.y
            && inner.y + inner.height <= outer.y + outer.height
    }

    /// Returns `true` if `r1` and `r2` do not overlap.
    pub const fn are_disjunct(r2: Self, r1: Self) -> bool {
        r2.y + r2.height - 1 < r1.y
            || r2.y > r1.y + r1.height - 1
            || r2.x > r1.x + r1.width - 1
            || r2.x + r2.width - 1 < r1.x
    }

    /// Computes the intersection of `r1` and `r2`, matching `rect::intersect`.
    pub fn intersect(r1: Self, r2: Self) -> Option<Self> {
        if Self::are_disjunct(r1, r2) {
            return None;
        }
        let left = max(r1.x, r2.x);
        let right = min(r1.x + r1.width - 1, r2.x + r2.width - 1);
        let top = max(r1.y, r2.y);
        let bottom = min(r1.y + r1.height - 1, r2.y + r2.height - 1);
        let width = right - left + 1;
        let height = bottom - top + 1;
        if width > 0 && height > 0 {
            Some(Self::new(left, top, width, height))
        } else {
            None
        }
    }
}

/// Region combine operation mirroring Win32 `CombineRgn` modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RgnCombineMode {
    And,
    Or,
    Xor,
    Diff,
    Copy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RegionBand {
    top: i32,
    bottom: i32,
    /// Sorted, non-empty, non-adjacent half-open intervals `[start, end)`.
    spans: Vec<(i32, i32)>,
}

/// Pure-Rust Y-banded 2D region mirroring a Win32 `HRGN`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Region {
    bands: Vec<RegionBand>,
}

impl Region {
    /// Creates an empty region (`CreateRectRgn(0, 0, 0, 0)`).
    pub const fn empty() -> Self {
        Self { bands: Vec::new() }
    }

    /// Creates a rectangular region (`CreateRectRgn(left, top, right, bottom)`).
    pub fn from_rect(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        if left >= right || top >= bottom {
            return Self::empty();
        }
        Self {
            bands: vec![RegionBand {
                top,
                bottom,
                spans: vec![(left, right)],
            }],
        }
    }

    /// Returns `true` if the region contains no pixels.
    pub fn is_empty(&self) -> bool {
        self.bands.is_empty()
    }

    /// Translates the region in place (`OffsetRgn`).
    pub fn offset(&mut self, dx: i32, dy: i32) {
        if dx == 0 && dy == 0 {
            return;
        }
        for band in &mut self.bands {
            band.top = band.top.saturating_add(dy);
            band.bottom = band.bottom.saturating_add(dy);
            for span in &mut band.spans {
                span.0 = span.0.saturating_add(dx);
                span.1 = span.1.saturating_add(dx);
            }
        }
    }

    /// Tests whether `(x, y)` lies inside the region (`PtInRegion`).
    pub fn contains(&self, x: i32, y: i32) -> bool {
        let Ok(band_idx) = self.bands.binary_search_by(|band| {
            if y < band.top {
                std::cmp::Ordering::Greater
            } else if y >= band.bottom {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Equal
            }
        }) else {
            return false;
        };

        let spans = &self.bands[band_idx].spans;
        spans
            .binary_search_by(|&(start, end)| {
                if x < start {
                    std::cmp::Ordering::Greater
                } else if x >= end {
                    std::cmp::Ordering::Less
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .is_ok()
    }

    /// Combines two regions according to `mode` (`CombineRgn`).
    pub fn combine(src1: &Self, src2: Option<&Self>, mode: RgnCombineMode) -> Self {
        match mode {
            RgnCombineMode::Copy => return src1.clone(),
            RgnCombineMode::And => {
                let Some(s2) = src2 else {
                    return Self::empty();
                };
                if src1.is_empty() || s2.is_empty() {
                    return Self::empty();
                }
                Self::combine_bands(src1, s2, mode)
            }
            RgnCombineMode::Or => {
                let Some(s2) = src2 else {
                    return src1.clone();
                };
                if src1.is_empty() {
                    return s2.clone();
                }
                if s2.is_empty() {
                    return src1.clone();
                }
                Self::combine_bands(src1, s2, mode)
            }
            RgnCombineMode::Diff => {
                let Some(s2) = src2 else {
                    return src1.clone();
                };
                if src1.is_empty() || s2.is_empty() {
                    return src1.clone();
                }
                Self::combine_bands(src1, s2, mode)
            }
            RgnCombineMode::Xor => {
                let Some(s2) = src2 else {
                    return src1.clone();
                };
                if src1.is_empty() {
                    return s2.clone();
                }
                if s2.is_empty() {
                    return src1.clone();
                }
                Self::combine_bands(src1, s2, mode)
            }
        }
    }

    /// Adds a 1-pixel-tall horizontal segment `[start, end)` at `line` (`addSegmentInRegion`).
    pub fn add_segment(&mut self, start: i32, end: i32, line: i32) {
        if start >= end {
            return;
        }
        let seg = Self::from_rect(start, line, end, line.saturating_add(1));
        *self = Self::combine(self, Some(&seg), RgnCombineMode::Or);
    }

    /// Returns all rectangles composing this region.
    pub fn rects(&self) -> Vec<SkinsRect> {
        let mut out = Vec::new();
        for band in &self.bands {
            let h = band.bottom - band.top;
            for &(start, end) in &band.spans {
                out.push(SkinsRect::new(start, band.top, end - start, h));
            }
        }
        out
    }

    fn spans_at_y(&self, y: i32) -> &[(i32, i32)] {
        match self.bands.binary_search_by(|band| {
            if y < band.top {
                std::cmp::Ordering::Greater
            } else if y >= band.bottom {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Equal
            }
        }) {
            Ok(idx) => &self.bands[idx].spans,
            Err(_) => &[],
        }
    }

    fn combine_bands(a: &Self, b: &Self, mode: RgnCombineMode) -> Self {
        let mut ys = Vec::with_capacity((a.bands.len() + b.bands.len()) * 2);
        for band in &a.bands {
            ys.push(band.top);
            ys.push(band.bottom);
        }
        for band in &b.bands {
            ys.push(band.top);
            ys.push(band.bottom);
        }
        ys.sort_unstable();
        ys.dedup();

        let mut bands: Vec<RegionBand> = Vec::new();
        for win in ys.windows(2) {
            let top = win[0];
            let bottom = win[1];
            if top >= bottom {
                continue;
            }
            let sa = a.spans_at_y(top);
            let sb = b.spans_at_y(top);
            let spans = combine_spans(sa, sb, mode);
            if spans.is_empty() {
                continue;
            }
            if let Some(last) = bands.last_mut()
                && last.bottom == top
                && last.spans == spans
            {
                last.bottom = bottom;
            } else {
                bands.push(RegionBand { top, bottom, spans });
            }
        }

        Self { bands }
    }
}

fn combine_spans(a: &[(i32, i32)], b: &[(i32, i32)], mode: RgnCombineMode) -> Vec<(i32, i32)> {
    let mut events = Vec::with_capacity((a.len() + b.len()) * 2);
    for &(s, e) in a {
        if s < e {
            events.push((s, 1i8, 0i8));
            events.push((e, -1i8, 0i8));
        }
    }
    for &(s, e) in b {
        if s < e {
            events.push((s, 0i8, 1i8));
            events.push((e, 0i8, -1i8));
        }
    }
    if events.is_empty() {
        return Vec::new();
    }
    events.sort_unstable_by_key(|&(x, _, _)| x);

    let mut result = Vec::new();
    let mut cov_a: i32 = 0;
    let mut cov_b: i32 = 0;
    let mut active_start: Option<i32> = None;

    let mut i = 0;
    while i < events.len() {
        let x = events[i].0;
        while i < events.len() && events[i].0 == x {
            cov_a += events[i].1 as i32;
            cov_b += events[i].2 as i32;
            i += 1;
        }
        let in_a = cov_a > 0;
        let in_b = cov_b > 0;
        let active = match mode {
            RgnCombineMode::And => in_a && in_b,
            RgnCombineMode::Or => in_a || in_b,
            RgnCombineMode::Diff => in_a && !in_b,
            RgnCombineMode::Xor => in_a ^ in_b,
            RgnCombineMode::Copy => in_a,
        };
        match (active_start, active) {
            (None, true) => active_start = Some(x),
            (Some(start), false) => {
                if start < x {
                    result.push((start, x));
                }
                active_start = None;
            }
            _ => {}
        }
    }

    result
}

/// Abstract bitmap source matching `GenericBitmap` in `generic_bitmap.hpp`.
///
/// Pixels are stored linearly in 4 bytes per pixel in `B, G, R, A` order.
pub trait GenericBitmap {
    fn width(&self) -> i32;
    fn height(&self) -> i32;
    fn data(&self) -> Option<&[u8]>;
}

/// In-memory BGRA bitmap implementation (`BitmapImpl`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitmapBuffer {
    width: i32,
    height: i32,
    data: Vec<u8>,
}

impl BitmapBuffer {
    /// Creates a zero-initialized BGRA bitmap of size `width x height`.
    pub fn new(width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "bitmap dimensions must be non-negative: {width}x{height}"
            )));
        }
        let len = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(4))
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            width,
            height,
            data: vec![0u8; len],
        })
    }

    /// Creates a bitmap from a pre-populated BGRA byte buffer.
    pub fn from_bgra(width: i32, height: i32, data: Vec<u8>) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "bitmap dimensions must be non-negative: {width}x{height}"
            )));
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(4))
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

/// Abstract OS window target matching `OSWindow` as used by `Win32Graphics`.
pub trait OsWindow {
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

/// Software representation of a `Win32Window` surface (`HWND`, client DC, and window region).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Win32WindowSurface {
    pub handle: usize,
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u32>,
    pub window_region: Option<Region>,
}

impl Win32WindowSurface {
    pub fn new(handle: usize, width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "window dimensions must be non-negative: {width}x{height}"
            )));
        }
        let len = (width as usize)
            .checked_mul(height as usize)
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            handle,
            width,
            height,
            pixels: vec![0u32; len],
            window_region: None,
        })
    }

    /// Reads the `0xAARRGGBB` pixel at `(x, y)` if in bounds.
    pub fn pixel(&self, x: i32, y: i32) -> Option<u32> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        Some(self.pixels[y as usize * self.width as usize + x as usize])
    }
}

impl OsWindow for Win32WindowSurface {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Abstract OS graphics surface matching `OSGraphics` in `os_graphics.hpp`.
pub trait OsGraphics {
    fn as_any(&self) -> &dyn Any;
    fn width(&self) -> i32;
    fn height(&self) -> i32;
    fn clear(&mut self, x_dest: i32, y_dest: i32, width: i32, height: i32);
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
    fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32);
    fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32);
    fn apply_mask_to_window(&self, window: &mut dyn OsWindow);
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
    fn hit(&self, x: i32, y: i32) -> bool;
}

/// Software GDI device-context buffer backing `Win32Graphics` (`m_hDC`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Win32DeviceContext {
    width: i32,
    height: i32,
    /// Pixels packed as `(a << 24) | (r << 16) | (g << 8) | b`.
    pixels: Vec<u32>,
    clip_region: Option<Region>,
}

impl Win32DeviceContext {
    pub fn new(width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "DC dimensions must be non-negative: {width}x{height}"
            )));
        }
        let len = (width as usize)
            .checked_mul(height as usize)
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            width,
            height,
            pixels: vec![0u32; len],
            clip_region: None,
        })
    }

    pub const fn width(&self) -> i32 {
        self.width
    }

    pub const fn height(&self) -> i32 {
        self.height
    }

    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }

    pub fn select_clip_rgn(&mut self, region: Option<Region>) {
        self.clip_region = region;
    }

    pub fn pixel(&self, x: i32, y: i32) -> Option<u32> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        Some(self.pixels[y as usize * self.width as usize + x as usize])
    }

    fn is_clipped_in(&self, x: i32, y: i32) -> bool {
        match &self.clip_region {
            Some(rgn) => rgn.contains(x, y),
            None => true,
        }
    }

    fn set_pixel_clipped(&mut self, x: i32, y: i32, argb: u32) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        if self.is_clipped_in(x, y) {
            self.pixels[y as usize * self.width as usize + x as usize] = argb;
        }
    }
}

/// Win32 implementation of `OSGraphics` (`Win32Graphics` in `win32_graphics.cpp`).
#[derive(Debug, Clone)]
pub struct Win32Graphics {
    width: i32,
    height: i32,
    dc: Win32DeviceContext,
    mask: Region,
    errors: Vec<String>,
}

impl Win32Graphics {
    /// Constructs a new `Win32Graphics` surface of `width x height` pixels
    /// with an initially empty transparency mask.
    pub fn new(width: i32, height: i32) -> VlcResult<Self> {
        let dc = Win32DeviceContext::new(width, height)?;
        Ok(Self {
            width,
            height,
            dc,
            mask: Region::empty(),
            errors: Vec::new(),
        })
    }

    /// Returns the surface width in pixels.
    pub const fn get_width(&self) -> i32 {
        self.width
    }

    /// Returns the surface height in pixels.
    pub const fn get_height(&self) -> i32 {
        self.height
    }

    /// Returns the underlying device context (`getDC`).
    pub const fn get_dc(&self) -> &Win32DeviceContext {
        &self.dc
    }

    /// Returns the transparency mask region (`getMask`).
    pub const fn get_mask(&self) -> &Region {
        &self.mask
    }

    /// Returns recorded error diagnostics (mirroring `msg_Err` calls).
    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    /// Clears the transparency mask completely when `width <= 0 || height <= 0`,
    /// or subtracts `[x_dest, x_dest + width) x [y_dest, y_dest + height)`.
    pub fn clear(&mut self, x_dest: i32, y_dest: i32, width: i32, height: i32) {
        if width <= 0 || height <= 0 {
            self.mask = Region::empty();
        } else {
            let rect_mask = Region::from_rect(
                x_dest,
                y_dest,
                x_dest.saturating_add(width),
                y_dest.saturating_add(height),
            );
            self.mask = Region::combine(&self.mask, Some(&rect_mask), RgnCombineMode::Diff);
        }
    }

    /// Renders `bitmap` onto this graphics surface with per-pixel alpha and
    /// mask accumulation, mirroring `Win32Graphics::drawBitmap`.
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
            bitmap.width(),
            bitmap.height(),
            &mut x_src,
            &mut y_src,
            &mut width,
            &mut height,
        ) {
            self.errors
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
            self.errors
                .push("out of reach destination! pls, debug your skin".to_string());
            return;
        }

        let Some(bmp_data) = bitmap.data() else {
            return;
        };

        let bmp_w = bitmap.width() as usize;
        let w = width as usize;
        let h = height as usize;
        let _bmp_info = BitmapInfoHeader::new_top_down_bgra(width, height);

        let mut dib_pixels = vec![0u32; w * h];
        let mut mask = Region::empty();

        for y in 0..h {
            let mut was_visible = false;
            let mut visible_segment_start = 0i32;
            let src_row = (y_src as usize + y) * bmp_w;

            for x in 0..w {
                let idx = (src_row + x_src as usize + x) * 4;
                if idx + 3 >= bmp_data.len() {
                    self.errors
                        .push("bitmap buffer shorter than declared dimensions".to_string());
                    return;
                }
                let b = bmp_data[idx];
                let g = bmp_data[idx + 1];
                let r = bmp_data[idx + 2];
                let a = bmp_data[idx + 3];

                dib_pixels[x + y * w] =
                    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);

                if a > 0 {
                    if !was_visible {
                        visible_segment_start = x as i32;
                    }
                    was_visible = true;
                } else if was_visible {
                    Self::add_segment_in_region(&mut mask, visible_segment_start, x as i32, y as i32);
                    was_visible = false;
                }
            }
            if was_visible {
                Self::add_segment_in_region(&mut mask, visible_segment_start, width, y as i32);
            }
        }

        mask.offset(x_dest, y_dest);
        self.dc.select_clip_rgn(Some(mask.clone()));

        let bf = BlendFunction::default();
        if !self.alpha_blend_from_dib(x_dest, y_dest, width, height, &dib_pixels, bf) {
            self.errors.push("AlphaBlend() failed".to_string());
        }

        self.mask = Region::combine(&self.mask, Some(&mask), RgnCombineMode::Or);
    }

    /// Copies a region from another `Win32Graphics` onto this surface,
    /// mirroring `Win32Graphics::drawGraphics`.
    pub fn draw_graphics_impl(
        &mut self,
        src: &Win32Graphics,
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
            src.get_width(),
            src.get_height(),
            &mut x_src,
            &mut y_src,
            &mut width,
            &mut height,
        ) {
            self.errors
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
            self.errors
                .push("out of reach destination! pls, debug your skin".to_string());
            return;
        }

        let mut mask = Region::from_rect(
            x_src,
            y_src,
            x_src.saturating_add(width),
            y_src.saturating_add(height),
        );
        mask = Region::combine(src.get_mask(), Some(&mask), RgnCombineMode::And);
        mask.offset(x_dest - x_src, y_dest - y_src);

        self.dc.select_clip_rgn(Some(mask.clone()));
        self.bit_blt_from_dc(x_dest, y_dest, width, height, src.get_dc(), x_src, y_src);

        self.mask = Region::combine(&mask, Some(&self.mask), RgnCombineMode::Or);
    }

    /// Draws a filled opaque rectangle (`color` is `#RRGGBB`), updating `m_mask`.
    pub fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        let new_mask = Region::from_rect(
            left,
            top,
            left.saturating_add(width),
            top.saturating_add(height),
        );
        self.mask = Region::combine(&self.mask, Some(&new_mask), RgnCombineMode::Or);
        self.dc.select_clip_rgn(Some(self.mask.clone()));

        if width <= 0 || height <= 0 {
            return;
        }

        let argb = rgb_color_to_opaque_argb(color);
        let x0 = max(0, left);
        let y0 = max(0, top);
        let x1 = min(self.width, left.saturating_add(width));
        let y1 = min(self.height, top.saturating_add(height));
        for y in y0..y1 {
            for x in x0..x1 {
                self.dc.set_pixel_clipped(x, y, argb);
            }
        }
    }

    /// Draws an empty 1-pixel rectangle outline (`color` is `#RRGGBB`), updating `m_mask`.
    pub fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        if width <= 0 || height <= 0 {
            return;
        }
        let right = left.saturating_add(width);
        let bottom = top.saturating_add(height);

        let l1 = Region::from_rect(left, top, right, top.saturating_add(1));
        let l2 = Region::from_rect(right.saturating_sub(1), top, right, bottom);
        let l3 = Region::from_rect(left, bottom.saturating_sub(1), right, bottom);
        let l4 = Region::from_rect(left, top, left.saturating_add(1), bottom);

        self.mask = Region::combine(&self.mask, Some(&l1), RgnCombineMode::Or);
        self.mask = Region::combine(&self.mask, Some(&l2), RgnCombineMode::Or);
        self.mask = Region::combine(&self.mask, Some(&l3), RgnCombineMode::Or);
        self.mask = Region::combine(&self.mask, Some(&l4), RgnCombineMode::Or);
        self.dc.select_clip_rgn(Some(self.mask.clone()));

        let argb = rgb_color_to_opaque_argb(color);
        let right_edge = right.saturating_sub(1);
        let bottom_edge = bottom.saturating_sub(1);

        for x in left..=right_edge {
            self.dc.set_pixel_clipped(x, top, argb);
            self.dc.set_pixel_clipped(x, bottom_edge, argb);
        }
        for y in top..=bottom_edge {
            self.dc.set_pixel_clipped(left, y, argb);
            self.dc.set_pixel_clipped(right_edge, y, argb);
        }
    }

    /// Copies the transparency mask onto `window` (`SetWindowRgn`).
    pub fn apply_mask_to_window(&self, window: &mut dyn OsWindow) {
        let Some(win) = window.as_any_mut().downcast_mut::<Win32WindowSurface>() else {
            return;
        };
        let mask_copy = Region::combine(&self.mask, None, RgnCombineMode::Copy);
        win.window_region = Some(mask_copy);
    }

    /// Copies `[x_src, x_src + width) x [y_src, y_src + height)` from this
    /// graphics DC onto `window` at `(x_dest, y_dest)` (`BitBlt` with `SRCCOPY`).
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
        let Some(win) = window.as_any_mut().downcast_mut::<Win32WindowSurface>() else {
            return;
        };
        if width <= 0 || height <= 0 {
            return;
        }
        for dy in 0..height {
            for dx in 0..width {
                let sx = x_src.saturating_add(dx);
                let sy = y_src.saturating_add(dy);
                let tx = x_dest.saturating_add(dx);
                let ty = y_dest.saturating_add(dy);
                if tx < 0 || ty < 0 || tx >= win.width || ty >= win.height {
                    continue;
                }
                if let Some(px) = self.dc.pixel(sx, sy) {
                    win.pixels[ty as usize * win.width as usize + tx as usize] = px;
                }
            }
        }
    }

    /// Returns `true` if `(x, y)` is visible in the transparency mask (`PtInRegion`).
    pub fn hit(&self, x: i32, y: i32) -> bool {
        self.mask.contains(x, y)
    }

    /// Adds a horizontal visible segment `[start, end)` at row `line` into `mask`.
    pub fn add_segment_in_region(mask: &mut Region, start: i32, end: i32, line: i32) {
        mask.add_segment(start, end, line);
    }

    /// Clamps `x_target, y_target, w_target, h_target` against the source box
    /// `(x_src, y_src, w_src, h_src)` (`Win32Graphics::checkBoundaries`).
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

        let src_region = SkinsRect::new(x_src, y_src, w_src, h_src);
        let target_region = SkinsRect::new(*x_target, *y_target, *w_target, *h_target);
        if let Some(inter) = SkinsRect::intersect(src_region, target_region) {
            *x_target = inter.x;
            *y_target = inter.y;
            *w_target = inter.width;
            *h_target = inter.height;
            true
        } else {
            false
        }
    }

    fn alpha_blend_from_dib(
        &mut self,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        dib: &[u32],
        bf: BlendFunction,
    ) -> bool {
        if bf.blend_op != AC_SRC_OVER || width <= 0 || height <= 0 {
            return false;
        }
        let w = width as usize;
        let h = height as usize;
        if dib.len() < w * h {
            return false;
        }

        let sca = bf.source_constant_alpha as u32;
        let use_src_alpha = (bf.alpha_format & AC_SRC_ALPHA) != 0;

        for y in 0..h {
            let dy = y_dest + y as i32;
            for x in 0..w {
                let dx = x_dest + x as i32;
                let src = dib[y * w + x];
                let dst = self.dc.pixel(dx, dy).unwrap_or(0);
                let blended = blend_argb_pixel(src, dst, sca, use_src_alpha);
                self.dc.set_pixel_clipped(dx, dy, blended);
            }
        }
        true
    }

    fn bit_blt_from_dc(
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
        for dy in 0..height {
            for dx in 0..width {
                if let Some(px) = src_dc.pixel(x_src + dx, y_src + dy) {
                    self.dc.set_pixel_clipped(x_dest + dx, y_dest + dy, px);
                }
            }
        }
    }
}

impl OsGraphics for Win32Graphics {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }

    fn clear(&mut self, x_dest: i32, y_dest: i32, width: i32, height: i32) {
        Win32Graphics::clear(self, x_dest, y_dest, width, height);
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
        if let Some(win32_src) = graphics.as_any().downcast_ref::<Win32Graphics>() {
            self.draw_graphics_impl(win32_src, x_src, y_src, x_dest, y_dest, width, height);
        } else {
            self.errors
                .push("draw_graphics requires a Win32Graphics source".to_string());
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
        Win32Graphics::draw_bitmap(
            self, bitmap, x_src, y_src, x_dest, y_dest, width, height, blend,
        );
    }

    fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        Win32Graphics::fill_rect(self, left, top, width, height, color);
    }

    fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        Win32Graphics::draw_rect(self, left, top, width, height, color);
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
}

#[inline]
const fn rgb_color_to_opaque_argb(color: u32) -> u32 {
    let red = (color & 0x00ff_0000) >> 16;
    let green = (color & 0x0000_ff00) >> 8;
    let blue = color & 0x0000_00ff;
    (0xff << 24) | (red << 16) | (green << 8) | blue
}

#[inline]
fn blend_argb_pixel(src: u32, dst: u32, sca: u32, use_src_alpha: bool) -> u32 {
    let sa = (src >> 24) & 0xff;
    let sr = (src >> 16) & 0xff;
    let sg = (src >> 8) & 0xff;
    let sb = src & 0xff;

    let da = (dst >> 24) & 0xff;
    let dr = (dst >> 16) & 0xff;
    let dg = (dst >> 8) & 0xff;
    let db = dst & 0xff;

    if use_src_alpha {
        let src_a = (sa * sca) / 255;
        let inv_a = 255 - src_a;
        let out_a = min(255, src_a + (da * inv_a) / 255);
        let out_r = min(255, (sr * sca) / 255 + (dr * inv_a) / 255);
        let out_g = min(255, (sg * sca) / 255 + (dg * inv_a) / 255);
        let out_b = min(255, (sb * sca) / 255 + (db * inv_a) / 255);
        (out_a << 24) | (out_r << 16) | (out_g << 8) | out_b
    } else {
        let inv_a = 255 - sca;
        let out_a = min(255, (sa * sca + da * inv_a) / 255);
        let out_r = min(255, (sr * sca + dr * inv_a) / 255);
        let out_g = min(255, (sg * sca + dg * inv_a) / 255);
        let out_b = min(255, (sb * sca + db * inv_a) / 255);
        (out_a << 24) | (out_r << 16) | (out_g << 8) | out_b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_boundaries_clips_and_substitutes_defaults() {
        let mut x = 2;
        let mut y = -3;
        let mut w = -1;
        let mut h = 10;
        let ok = Win32Graphics::check_boundaries(0, 0, 8, 6, &mut x, &mut y, &mut w, &mut h);
        assert!(ok);
        assert_eq!((x, y, w, h), (2, 0, 6, 6));

        let mut ox = 20;
        let mut oy = 0;
        let mut ow = 4;
        let mut oh = 4;
        assert!(!Win32Graphics::check_boundaries(
            0, 0, 8, 6, &mut ox, &mut oy, &mut ow, &mut oh
        ));
    }

    #[test]
    fn draw_bitmap_builds_transparency_mask_and_blends_bgra() {
        // 3x2 bitmap in BGRA: row 0 = [opaque red, transparent, opaque blue]
        //                     row 1 = [transparent, semi-alpha green (a=128), transparent]
        let bgra = vec![
            0x00, 0x00, 0xff, 0xff, // (0,0) red, a=255
            0x00, 0x00, 0x00, 0x00, // (1,0) transparent
            0xff, 0x00, 0x00, 0xff, // (2,0) blue, a=255
            0x00, 0x00, 0x00, 0x00, // (0,1) transparent
            0x00, 0x80, 0x00, 0x80, // (1,1) premultiplied green, a=128
            0x00, 0x00, 0x00, 0x00, // (2,1) transparent
        ];
        let bmp = BitmapBuffer::from_bgra(3, 2, bgra).expect("valid bitmap");

        let mut gfx = Win32Graphics::new(10, 10).expect("valid graphics");
        gfx.fill_rect(2, 3, 3, 2, 0x40_40_40);
        gfx.clear(2, 3, 3, 2);
        assert!(!gfx.hit(2, 3));

        gfx.draw_bitmap(&bmp, 0, 0, 2, 3, -1, -1, true);
        assert!(gfx.errors().is_empty());

        // Hit-test mask reflects alpha > 0 pixels offset to (2, 3).
        assert!(gfx.hit(2, 3));
        assert!(!gfx.hit(3, 3));
        assert!(gfx.hit(4, 3));
        assert!(!gfx.hit(2, 4));
        assert!(gfx.hit(3, 4));
        assert!(!gfx.hit(4, 4));

        assert_eq!(gfx.get_dc().pixel(2, 3), Some(0xff_ff_00_00));
        assert_eq!(gfx.get_dc().pixel(4, 3), Some(0xff_00_00_ff));
        // Transparent pixel (3, 3) was clipped out and kept previous fill color.
        assert_eq!(gfx.get_dc().pixel(3, 3), Some(0xff_40_40_40));
    }

    #[test]
    fn draw_rect_and_clear_update_mask_and_pixels() {
        let mut gfx = Win32Graphics::new(8, 8).expect("valid graphics");
        gfx.draw_rect(1, 1, 4, 4, 0x12_34_56);

        assert!(gfx.hit(1, 1));
        assert!(gfx.hit(4, 4));
        assert!(!gfx.hit(2, 2));
        assert_eq!(gfx.get_dc().pixel(1, 1), Some(0xff_12_34_56));
        assert_eq!(gfx.get_dc().pixel(4, 1), Some(0xff_12_34_56));
        assert_eq!(gfx.get_dc().pixel(2, 2), Some(0x00_00_00_00));

        // Partial clear removes the top-left corner from the mask.
        gfx.clear(1, 1, 2, 2);
        assert!(!gfx.hit(1, 1));
        assert!(gfx.hit(4, 4));

        // Full clear (width <= 0) wipes the entire mask.
        gfx.clear(0, 0, -1, -1);
        assert!(!gfx.hit(4, 4));
    }

    #[test]
    fn draw_graphics_and_window_handoff_preserve_mask_and_pixels() {
        let mut src = Win32Graphics::new(6, 6).expect("valid src");
        src.fill_rect(1, 1, 3, 3, 0xaa_bb_cc);
        src.clear(2, 2, 1, 1);

        let mut dst = Win32Graphics::new(10, 10).expect("valid dst");
        dst.draw_graphics_impl(&src, 1, 1, 4, 5, 3, 3);
        assert!(dst.errors().is_empty());

        assert!(dst.hit(4, 5));
        assert!(!dst.hit(5, 6));
        assert!(dst.hit(6, 7));
        assert_eq!(dst.get_dc().pixel(4, 5), Some(0xff_aa_bb_cc));

        let mut win = Win32WindowSurface::new(42, 10, 10).expect("valid window");
        dst.apply_mask_to_window(&mut win);
        dst.copy_to_window(&mut win, 4, 5, 3, 3, 1, 2);

        let win_rgn = win.window_region.as_ref().expect("window region applied");
        assert!(win_rgn.contains(4, 5));
        assert!(!win_rgn.contains(5, 6));
        assert_eq!(win.pixel(1, 2), Some(0xff_aa_bb_cc));
    }
}
