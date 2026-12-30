//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/macosx/macosx_graphics.hpp`
//! (and its Core Graphics / BGRA pixel-buffer interface implemented in `macosx_graphics.mm`).
//!
//! # Upstream Provenance
//! - Upstream path: `modules/gui/skins2/macosx/macosx_graphics.hpp`
//! - Copyright (C) 2026 the VideoLAN team
//! - Authors: Fletcher Holt, Felix Paul Kühne
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per VLC skins2 & `vlc-rust` crate provenance)

use crate::prelude::*;

/// Number of bytes per pixel in the macOS skins2 BGRA8 buffer.
pub const BYTES_PER_PIXEL: usize = 4;

/// Core Graphics bitmap-info flag matching `kCGImageAlphaFirst`.
pub const CG_IMAGE_ALPHA_FIRST: u32 = 4;

/// Core Graphics bitmap-info flag matching `kCGBitmapByteOrder32Little`.
pub const CG_BITMAP_BYTE_ORDER_32_LITTLE: u32 = 2 << 12;

/// Combined Core Graphics bitmap info for 32-bit little-endian BGRA pixels
/// (`kCGImageAlphaFirst | kCGBitmapByteOrder32Little`).
pub const CG_BITMAP_INFO_BGRA8: u32 = CG_IMAGE_ALPHA_FIRST | CG_BITMAP_BYTE_ORDER_32_LITTLE;

/// Pure-Rust representation of a cached `CGColorSpaceRef` (`CGColorSpaceCreateDeviceRGB`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ColorSpace {
    DeviceRgb,
}

impl Default for ColorSpace {
    fn default() -> Self {
        Self::DeviceRgb
    }
}

/// Pure-Rust snapshot mirroring a Core Graphics `CGImageRef` returned by `MacOSXGraphics::get_image`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CgImageRef {
    pub width: usize,
    pub height: usize,
    pub bits_per_component: usize,
    pub bits_per_pixel: usize,
    pub bytes_per_row: usize,
    pub color_space: ColorSpace,
    pub bitmap_info: u32,
    pub data: Vec<u8>,
}

/// Pure-Rust counterpart of `GenericBitmap` (`modules/gui/skins2/src/generic_bitmap.hpp`)
/// providing BGRA pixel data for `MacOSXGraphics::draw_bitmap`.
pub trait BitmapSource {
    /// Width of the bitmap in pixels.
    fn width(&self) -> i32;

    /// Height of the bitmap in pixels.
    fn height(&self) -> i32;

    /// Raw pixel buffer in `[B, G, R, A]` byte order, 4 bytes per pixel.
    fn data(&self) -> Option<&[u8]>;
}

/// Concrete in-memory BGRA bitmap implementing [`BitmapSource`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RawBitmap {
    width: i32,
    height: i32,
    data: Vec<u8>,
}

impl RawBitmap {
    /// Create a new BGRA bitmap of `width x height` pixels initialized to transparent black.
    pub fn new(width: i32, height: i32) -> VlcResult<Self> {
        let len = checked_buffer_len(width, height)?;
        Ok(Self {
            width,
            height,
            data: vec![0; len],
        })
    }

    /// Create a BGRA bitmap from an existing pixel buffer (`width * height * 4` bytes).
    pub fn from_bgra(width: i32, height: i32, data: Vec<u8>) -> VlcResult<Self> {
        let expected = checked_buffer_len(width, height)?;
        if data.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "bitmap buffer length {} does not match expected {}",
                data.len(),
                expected
            )));
        }
        Ok(Self {
            width,
            height,
            data,
        })
    }

    /// Mutable access to the underlying BGRA pixel buffer.
    pub fn data_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }
}

impl BitmapSource for RawBitmap {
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

/// Pure-Rust counterpart of `OSWindow` (`modules/gui/skins2/src/os_window.hpp`)
/// receiving window mask updates and blitted image regions.
pub trait WindowTarget {
    /// Attach or update the window's hit-test alpha mask from `graphics`.
    fn set_hit_test_graphics(&mut self, graphics: &MacOSXGraphics);

    /// Present a cropped region `(x_src, y_src, width, height)` of `image` at `(x_dest, y_dest)`.
    fn present_image(
        &mut self,
        image: &CgImageRef,
        x_src: i32,
        y_src: i32,
        width: i32,
        height: i32,
        x_dest: i32,
        y_dest: i32,
    );
}

/// Pure-Rust trait mirroring the `OSGraphics` abstract base class
/// (`modules/gui/skins2/src/os_graphics.hpp`).
pub trait OsGraphics {
    /// Clear the specified rectangle to transparent black (`width`/`height` == `-1` means full extent).
    fn clear(&mut self, x_dest: i32, y_dest: i32, width: i32, height: i32);

    /// Draw another graphics surface onto this one with source-over alpha blending.
    fn draw_graphics(
        &mut self,
        graphics: &MacOSXGraphics,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    );

    /// Render a `GenericBitmap` onto this surface (with optional alpha blending).
    fn draw_bitmap(
        &mut self,
        bitmap: &dyn BitmapSource,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        blend: bool,
    );

    /// Draw a filled opaque rectangle in `#RRGGBB` format.
    fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32);

    /// Draw an empty 1-pixel opaque rectangle outline in `#RRGGBB` format.
    fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32);

    /// Set the hit-test shape mask of `window` using this graphics surface's alpha channel.
    fn apply_mask_to_window(&self, window: &mut dyn WindowTarget);

    /// Copy a region of this graphics surface onto `window`.
    fn copy_to_window(
        &self,
        window: &mut dyn WindowTarget,
        x_src: i32,
        y_src: i32,
        width: i32,
        height: i32,
        x_dest: i32,
        y_dest: i32,
    );

    /// Return `true` if `(x, y)` is inside bounds and has non-zero alpha (`alpha > 0`).
    fn hit(&self, x: i32, y: i32) -> bool;

    /// Width of the graphics surface in pixels.
    fn get_width(&self) -> i32;

    /// Height of the graphics surface in pixels.
    fn get_height(&self) -> i32;
}

/// macOS implementation of `OSGraphics` using a Core Graphics compatible BGRA8 pixel buffer.
///
/// Direct port of `MacOSXGraphics` from `modules/gui/skins2/macosx/macosx_graphics.hpp`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MacOSXGraphics {
    /// Width of the graphics buffer in pixels (`m_width`).
    m_width: i32,
    /// Height of the graphics buffer in pixels (`m_height`).
    m_height: i32,
    /// Raw pixel data in `[B, G, R, A]` format (`m_pData`).
    m_data: Vec<u8>,
    /// Bytes per row (`m_bytesPerRow = width * 4`).
    m_bytes_per_row: usize,
    /// Cached Core Graphics color space (`m_colorSpace`).
    m_color_space: ColorSpace,
}

impl MacOSXGraphics {
    /// Construct a new `MacOSXGraphics` surface of `width x height` pixels, cleared to transparent.
    ///
    /// Mirrors `MacOSXGraphics::MacOSXGraphics( intf_thread_t *pIntf, int width, int height )`.
    pub fn new(width: i32, height: i32) -> VlcResult<Self> {
        let total_bytes = checked_buffer_len(width, height)?;
        let bytes_per_row = (width as usize).saturating_mul(BYTES_PER_PIXEL);
        Ok(Self {
            m_width: width,
            m_height: height,
            m_data: vec![0u8; total_bytes],
            m_bytes_per_row: bytes_per_row,
            m_color_space: ColorSpace::DeviceRgb,
        })
    }

    /// Clear the specified rectangle to transparent black (`[0, 0, 0, 0]`).
    /// Passing `width == -1` or `height == -1` defaults to the full surface width/height.
    pub fn clear(&mut self, mut x_dest: i32, mut y_dest: i32, mut width: i32, mut height: i32) {
        if width == -1 {
            width = self.m_width;
        }
        if height == -1 {
            height = self.m_height;
        }

        if x_dest < 0 {
            width = width.saturating_add(x_dest);
            x_dest = 0;
        }
        if y_dest < 0 {
            height = height.saturating_add(y_dest);
            y_dest = 0;
        }
        if (x_dest as i64) + (width as i64) > self.m_width as i64 {
            width = self.m_width.saturating_sub(x_dest);
        }
        if (y_dest as i64) + (height as i64) > self.m_height as i64 {
            height = self.m_height.saturating_sub(y_dest);
        }

        if width <= 0 || height <= 0 {
            return;
        }

        let x_start = x_dest as usize;
        let row_bytes = (width as usize) * BYTES_PER_PIXEL;
        for y in y_dest..(y_dest + height) {
            let start = (y as usize) * self.m_bytes_per_row + x_start * BYTES_PER_PIXEL;
            let end = start + row_bytes;
            self.m_data[start..end].fill(0);
        }
    }

    /// Draw another `MacOSXGraphics` surface onto this one with source-over alpha blending.
    pub fn draw_graphics(
        &mut self,
        src: &MacOSXGraphics,
        mut x_src: i32,
        mut y_src: i32,
        mut x_dest: i32,
        mut y_dest: i32,
        mut width: i32,
        mut height: i32,
    ) {
        let src_width = src.get_width();
        let src_height = src.get_height();

        if width == -1 {
            width = src_width;
        }
        if height == -1 {
            height = src_height;
        }

        if !self.check_boundaries(
            &mut x_src,
            &mut y_src,
            src_width,
            src_height,
            &mut x_dest,
            &mut y_dest,
            &mut width,
            &mut height,
        ) {
            return;
        }

        let src_data = src.get_data();
        self.blit_bgra(
            src_data,
            src.m_bytes_per_row,
            x_src,
            y_src,
            x_dest,
            y_dest,
            width,
            height,
            true,
        );
    }

    /// Render a [`BitmapSource`] onto this graphics surface.
    pub fn draw_bitmap(
        &mut self,
        bitmap: &dyn BitmapSource,
        mut x_src: i32,
        mut y_src: i32,
        mut x_dest: i32,
        mut y_dest: i32,
        mut width: i32,
        mut height: i32,
        blend: bool,
    ) {
        let src_width = bitmap.width();
        let src_height = bitmap.height();

        if width == -1 {
            width = src_width;
        }
        if height == -1 {
            height = src_height;
        }

        if !self.check_boundaries(
            &mut x_src,
            &mut y_src,
            src_width,
            src_height,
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
        let bmp_bytes_per_row = (src_width as usize).saturating_mul(BYTES_PER_PIXEL);
        let required_bytes = bmp_bytes_per_row.saturating_mul(src_height as usize);
        if bmp_data.len() < required_bytes {
            return;
        }

        self.blit_bgra(
            bmp_data,
            bmp_bytes_per_row,
            x_src,
            y_src,
            x_dest,
            y_dest,
            width,
            height,
            blend,
        );
    }

    /// Draw a filled opaque rectangle on the graphics surface (`color` is `#RRGGBB`).
    pub fn fill_rect(
        &mut self,
        mut left: i32,
        mut top: i32,
        mut width: i32,
        mut height: i32,
        color: u32,
    ) {
        if left < 0 {
            width = width.saturating_add(left);
            left = 0;
        }
        if top < 0 {
            height = height.saturating_add(top);
            top = 0;
        }
        if (left as i64) + (width as i64) > self.m_width as i64 {
            width = self.m_width.saturating_sub(left);
        }
        if (top as i64) + (height as i64) > self.m_height as i64 {
            height = self.m_height.saturating_sub(top);
        }

        if width <= 0 || height <= 0 {
            return;
        }

        let pixel = rgb_to_opaque_bgra(color);
        for y in top..(top + height) {
            for x in left..(left + width) {
                let offset = (y as usize) * self.m_bytes_per_row + (x as usize) * BYTES_PER_PIXEL;
                self.m_data[offset..offset + BYTES_PER_PIXEL].copy_from_slice(&pixel);
            }
        }
    }

    /// Draw an empty 1-pixel opaque rectangle outline on the graphics surface (`color` is `#RRGGBB`).
    pub fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        if width <= 0 || height <= 0 {
            return;
        }

        let pixel = rgb_to_opaque_bgra(color);
        let right = (left as i64) + (width as i64);
        let bottom = (top as i64) + (height as i64);

        let x_start = left.max(0);
        let x_end = right.min(self.m_width as i64) as i32;
        for x in x_start..x_end {
            if top >= 0 && top < self.m_height {
                self.write_pixel_unchecked(x, top, pixel);
            }
            let bottom_edge = bottom - 1;
            if bottom_edge >= 0 && bottom_edge < self.m_height as i64 {
                self.write_pixel_unchecked(x, bottom_edge as i32, pixel);
            }
        }

        let y_start = top.max(0);
        let y_end = bottom.min(self.m_height as i64) as i32;
        for y in y_start..y_end {
            if left >= 0 && left < self.m_width {
                self.write_pixel_unchecked(left, y, pixel);
            }
            let right_edge = right - 1;
            if right_edge >= 0 && right_edge < self.m_width as i64 {
                self.write_pixel_unchecked(right_edge as i32, y, pixel);
            }
        }
    }

    /// Set the hit-test shape mask of `window` using this graphics surface.
    pub fn apply_mask_to_window(&self, window: &mut dyn WindowTarget) {
        window.set_hit_test_graphics(self);
    }

    /// Copy the specified region of this graphics surface onto `window`.
    pub fn copy_to_window(
        &self,
        window: &mut dyn WindowTarget,
        x_src: i32,
        y_src: i32,
        width: i32,
        height: i32,
        x_dest: i32,
        y_dest: i32,
    ) {
        let Some(image) = self.get_image() else {
            return;
        };
        window.present_image(&image, x_src, y_src, width, height, x_dest, y_dest);
    }

    /// Tell whether the pixel at `(x, y)` is visible (in bounds with non-zero alpha).
    pub fn hit(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.m_width || y >= self.m_height {
            return false;
        }
        let offset = (y as usize) * self.m_bytes_per_row + (x as usize) * BYTES_PER_PIXEL;
        self.m_data[offset + 3] > 0
    }

    /// Return the width of the graphics buffer in pixels.
    pub fn get_width(&self) -> i32 {
        self.m_width
    }

    /// Return the height of the graphics buffer in pixels.
    pub fn get_height(&self) -> i32 {
        self.m_height
    }

    /// Return the number of bytes per pixel row.
    pub fn get_bytes_per_row(&self) -> usize {
        self.m_bytes_per_row
    }

    /// Return read-only access to the raw BGRA pixel buffer.
    pub fn get_data(&self) -> &[u8] {
        &self.m_data
    }

    /// Return mutable access to the raw BGRA pixel buffer.
    pub fn get_data_mut(&mut self) -> &mut [u8] {
        &mut self.m_data
    }

    /// Return the cached Core Graphics color space.
    pub fn color_space(&self) -> ColorSpace {
        self.m_color_space
    }

    /// Build a Core Graphics-compatible image snapshot from the BGRA pixel buffer.
    ///
    /// Mirrors `MacOSXGraphics::getImage()`.
    pub fn get_image(&self) -> Option<CgImageRef> {
        if self.m_width <= 0 || self.m_height <= 0 {
            return None;
        }
        Some(CgImageRef {
            width: self.m_width as usize,
            height: self.m_height as usize,
            bits_per_component: 8,
            bits_per_pixel: 32,
            bytes_per_row: self.m_bytes_per_row,
            color_space: self.m_color_space,
            bitmap_info: CG_BITMAP_INFO_BGRA8,
            data: self.m_data.clone(),
        })
    }

    /// Check and clip source/destination copy boundaries against source and target extents.
    ///
    /// Returns `true` when the resulting clipped rectangle has positive width and height.
    #[allow(clippy::too_many_arguments)]
    pub fn check_boundaries(
        &self,
        x_src: &mut i32,
        y_src: &mut i32,
        w_src: i32,
        h_src: i32,
        x_target: &mut i32,
        y_target: &mut i32,
        w_target: &mut i32,
        h_target: &mut i32,
    ) -> bool {
        if *x_src < 0 || *y_src < 0 || w_src <= 0 || h_src <= 0 {
            return false;
        }

        if (*x_src as i64) + (*w_target as i64) > w_src as i64 {
            *w_target = w_src.saturating_sub(*x_src);
        }
        if (*y_src as i64) + (*h_target as i64) > h_src as i64 {
            *h_target = h_src.saturating_sub(*y_src);
        }

        if *x_target < 0 {
            *w_target = w_target.saturating_add(*x_target);
            *x_src = x_src.saturating_sub(*x_target);
            *x_target = 0;
        }
        if *y_target < 0 {
            *h_target = h_target.saturating_add(*y_target);
            *y_src = y_src.saturating_sub(*y_target);
            *y_target = 0;
        }

        if (*x_target as i64) + (*w_target as i64) > self.m_width as i64 {
            *w_target = self.m_width.saturating_sub(*x_target);
        }
        if (*y_target as i64) + (*h_target as i64) > self.m_height as i64 {
            *h_target = self.m_height.saturating_sub(*y_target);
        }

        *w_target > 0 && *h_target > 0
    }

    #[allow(clippy::too_many_arguments)]
    fn blit_bgra(
        &mut self,
        src_data: &[u8],
        src_bytes_per_row: usize,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        blend: bool,
    ) {
        for y in 0..height {
            let sy = (y_src + y) as usize;
            let dy = (y_dest + y) as usize;
            for x in 0..width {
                let src_off = sy * src_bytes_per_row + ((x_src + x) as usize) * BYTES_PER_PIXEL;
                let dst_off = dy * self.m_bytes_per_row + ((x_dest + x) as usize) * BYTES_PER_PIXEL;

                let src_px = [
                    src_data[src_off],
                    src_data[src_off + 1],
                    src_data[src_off + 2],
                    src_data[src_off + 3],
                ];
                let dst_px = &mut self.m_data[dst_off..dst_off + BYTES_PER_PIXEL];

                if !blend || src_px[3] == 255 {
                    dst_px.copy_from_slice(&src_px);
                } else if src_px[3] > 0 {
                    blend_bgra_over(dst_px, src_px);
                }
            }
        }
    }

    #[inline]
    fn write_pixel_unchecked(&mut self, x: i32, y: i32, bgra: [u8; 4]) {
        let offset = (y as usize) * self.m_bytes_per_row + (x as usize) * BYTES_PER_PIXEL;
        self.m_data[offset..offset + BYTES_PER_PIXEL].copy_from_slice(&bgra);
    }
}

impl OsGraphics for MacOSXGraphics {
    fn clear(&mut self, x_dest: i32, y_dest: i32, width: i32, height: i32) {
        MacOSXGraphics::clear(self, x_dest, y_dest, width, height);
    }

    fn draw_graphics(
        &mut self,
        graphics: &MacOSXGraphics,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    ) {
        MacOSXGraphics::draw_graphics(self, graphics, x_src, y_src, x_dest, y_dest, width, height);
    }

    fn draw_bitmap(
        &mut self,
        bitmap: &dyn BitmapSource,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        blend: bool,
    ) {
        MacOSXGraphics::draw_bitmap(self, bitmap, x_src, y_src, x_dest, y_dest, width, height, blend);
    }

    fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        MacOSXGraphics::fill_rect(self, left, top, width, height, color);
    }

    fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        MacOSXGraphics::draw_rect(self, left, top, width, height, color);
    }

    fn apply_mask_to_window(&self, window: &mut dyn WindowTarget) {
        MacOSXGraphics::apply_mask_to_window(self, window);
    }

    fn copy_to_window(
        &self,
        window: &mut dyn WindowTarget,
        x_src: i32,
        y_src: i32,
        width: i32,
        height: i32,
        x_dest: i32,
        y_dest: i32,
    ) {
        MacOSXGraphics::copy_to_window(self, window, x_src, y_src, width, height, x_dest, y_dest);
    }

    fn hit(&self, x: i32, y: i32) -> bool {
        MacOSXGraphics::hit(self, x, y)
    }

    fn get_width(&self) -> i32 {
        MacOSXGraphics::get_width(self)
    }

    fn get_height(&self) -> i32 {
        MacOSXGraphics::get_height(self)
    }
}

fn checked_buffer_len(width: i32, height: i32) -> VlcResult<usize> {
    if width < 0 || height < 0 {
        return Err(VlcError::InvalidArg(format!(
            "negative graphics dimensions: {width}x{height}"
        )));
    }
    let w = width as u32;
    let h = height as u32;
    w.checked_mul(BYTES_PER_PIXEL as u32)
        .and_then(|row_bytes| row_bytes.checked_mul(h))
        .and_then(|bytes| usize::try_from(bytes).ok())
        .and_then(|bytes| (bytes <= isize::MAX as usize).then_some(bytes))
        .ok_or_else(|| {
            VlcError::InvalidArg(format!("graphics dimensions overflow: {width}x{height}"))
        })
}

#[inline]
const fn rgb_to_opaque_bgra(color: u32) -> [u8; 4] {
    let r = ((color >> 16) & 0xFF) as u8;
    let g = ((color >> 8) & 0xFF) as u8;
    let b = (color & 0xFF) as u8;
    [b, g, r, 255]
}

/// Non-premultiplied source-over alpha blend matching `macosx_graphics.mm`.
#[inline]
fn blend_bgra_over(dst: &mut [u8], src: [u8; 4]) {
    let sa = src[3] as u32;
    let da = dst[3] as u32;
    let inv_sa = 255 - sa;
    let out_alpha = sa + (da * inv_sa) / 255;

    if out_alpha > 0 {
        for c in 0..3 {
            let num = (src[c] as u32) * sa + (dst[c] as u32) * da * inv_sa / 255;
            dst[c] = (num / out_alpha).min(255) as u8;
        }
        dst[3] = out_alpha as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockWindow {
        mask_hits: usize,
        presented_rects: Vec<(i32, i32, i32, i32, i32, i32, usize, usize)>,
    }

    impl MockWindow {
        fn new() -> Self {
            Self {
                mask_hits: 0,
                presented_rects: Vec::new(),
            }
        }
    }

    impl WindowTarget for MockWindow {
        fn set_hit_test_graphics(&mut self, graphics: &MacOSXGraphics) {
            let mut count = 0;
            for y in 0..graphics.get_height() {
                for x in 0..graphics.get_width() {
                    if graphics.hit(x, y) {
                        count += 1;
                    }
                }
            }
            self.mask_hits = count;
        }

        fn present_image(
            &mut self,
            image: &CgImageRef,
            x_src: i32,
            y_src: i32,
            width: i32,
            height: i32,
            x_dest: i32,
            y_dest: i32,
        ) {
            self.presented_rects.push((
                x_src,
                y_src,
                width,
                height,
                x_dest,
                y_dest,
                image.width,
                image.height,
            ));
        }
    }

    #[test]
    fn fill_draw_clear_and_hit_testing() {
        let mut gfx = MacOSXGraphics::new(8, 8).expect("valid dimensions");
        assert_eq!(gfx.get_width(), 8);
        assert_eq!(gfx.get_height(), 8);
        assert_eq!(gfx.get_bytes_per_row(), 32);
        assert!(!gfx.hit(2, 2));

        // Fill clipped rectangle with #112233 -> BGRA [0x33, 0x22, 0x11, 0xFF].
        gfx.fill_rect(-1, 1, 4, 3, 0x11_22_33);
        assert!(!gfx.hit(-1, 1));
        assert!(gfx.hit(0, 1));
        assert!(gfx.hit(2, 3));
        assert!(!gfx.hit(3, 1));
        let px_off = 1 * gfx.get_bytes_per_row() + 2 * 4;
        assert_eq!(&gfx.get_data()[px_off..px_off + 4], &[0x33, 0x22, 0x11, 0xFF]);

        // Draw an outline at (4, 4, 3, 3) with #AABBCC; center (5, 5) stays transparent.
        gfx.draw_rect(4, 4, 3, 3, 0xAA_BB_CC);
        assert!(gfx.hit(4, 4));
        assert!(gfx.hit(6, 6));
        assert!(!gfx.hit(5, 5));

        // Clear partial region and verify hit test drops to false.
        gfx.clear(0, 1, 2, 2);
        assert!(!gfx.hit(0, 1));
        assert!(!gfx.hit(1, 2));
        assert!(gfx.hit(2, 2));
    }

    #[test]
    fn boundary_clipping_and_alpha_blending() {
        let mut dst = MacOSXGraphics::new(6, 6).expect("valid dst");
        dst.fill_rect(0, 0, 6, 6, 0x00_00_FF); // Opaque blue background

        // 4x4 semi-transparent red bitmap (alpha = 128).
        let mut bmp_bytes = Vec::with_capacity(4 * 4 * 4);
        for _ in 0..16 {
            bmp_bytes.extend_from_slice(&[0x00, 0x00, 0xFF, 128]); // BGRA
        }
        let bmp = RawBitmap::from_bgra(4, 4, bmp_bytes).expect("valid bitmap");

        // Blit partially off the top-left edge so check_boundaries advances source origin.
        dst.draw_bitmap(&bmp, 0, 0, -2, -1, -1, -1, true);
        let off = 0; // Pixel (0, 0) received blended red over blue
        let px = &dst.get_data()[off..off + 4];
        assert_eq!(px[3], 255);
        assert!(px[2] > 120 && px[0] > 120);
        // Pixel (2, 0) is outside clipped 2x3 destination footprint, remains pure blue.
        let untouched = &dst.get_data()[2 * 4..2 * 4 + 4];
        assert_eq!(untouched, &[255, 0, 0, 255]);
    }

    #[test]
    fn draw_graphics_window_handoff_and_cg_image() {
        let mut src = MacOSXGraphics::new(4, 4).expect("valid src");
        src.fill_rect(1, 1, 2, 2, 0xFF_80_00);

        let mut dst = MacOSXGraphics::new(4, 4).expect("valid dst");
        dst.draw_graphics(&src, 0, 0, 0, 0, -1, -1);

        let img = dst.get_image().expect("non-empty image");
        assert_eq!(img.width, 4);
        assert_eq!(img.height, 4);
        assert_eq!(img.bits_per_component, 8);
        assert_eq!(img.bits_per_pixel, 32);
        assert_eq!(img.bitmap_info, CG_BITMAP_INFO_BGRA8);
        assert_eq!(img.color_space, ColorSpace::DeviceRgb);

        let mut win = MockWindow::new();
        dst.apply_mask_to_window(&mut win);
        assert_eq!(win.mask_hits, 4);

        dst.copy_to_window(&mut win, 1, 1, 2, 2, 10, 20);
        assert_eq!(win.presented_rects, vec![(1, 1, 2, 2, 10, 20, 4, 4)]);
    }

    #[test]
    fn invalid_dimensions_and_boundary_edge_cases() {
        assert!(MacOSXGraphics::new(-1, 4).is_err());
        assert!(MacOSXGraphics::new(4, -1).is_err());
        assert!(MacOSXGraphics::new(i32::MAX, 2).is_err());

        let zero = MacOSXGraphics::new(0, 4).expect("zero width allowed");
        assert!(zero.get_image().is_none());

        let gfx = MacOSXGraphics::new(4, 4).expect("valid");
        let (mut xs, mut ys, mut xt, mut yt, mut wt, mut ht) = (-1, 0, 0, 0, 2, 2);
        assert!(!gfx.check_boundaries(&mut xs, &mut ys, 4, 4, &mut xt, &mut yt, &mut wt, &mut ht));
    }
}
